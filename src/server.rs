use crate::{
    audio::{self, Profile},
    config::Config,
    hardware::{self, Cat},
    jitter::Jitter,
    wire::*,
    *,
};
use crossbeam_queue::ArrayQueue;
use std::{
    net::SocketAddr,
    sync::{
        atomic::Ordering,
        mpsc::{sync_channel, Receiver, SyncSender},
        Arc,
    },
    thread,
};

use mio::{net::UdpSocket, Events, Interest, Poll, Token, Waker};
// Request finer scheduler resolution only while streaming. Pair the
// request with timeEndPeriod on disconnect, errors and service restart.
#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
    fn timeEndPeriod(ms: u32) -> u32;
}
#[cfg(windows)]
struct Resolution(bool);
#[cfg(windows)]
impl Resolution {
    fn set(&mut self, active: bool) {
        if active == self.0 {
            return;
        }
        // Both multimedia timer calls take a millisecond count and no pointers.
        unsafe {
            if active {
                self.0 = timeBeginPeriod(1) == 0;
            } else {
                timeEndPeriod(1);
                self.0 = false;
            }
        }
    }
}
#[cfg(windows)]
impl Drop for Resolution {
    fn drop(&mut self) {
        self.set(false);
    }
}

const IDLE: Duration = Duration::from_secs(15);
struct Session {
    id: u32,
    addr: [Option<SocketAddr>; 4],
    last: Instant,
    lease: Option<ptt::Lease>,
    profile: Profile,
    cat_seq: u16,
    audio_seq: u16,
    input: cat_input::Input,
    jitter: Jitter,
    next_audio: Instant,
    audio_health: Instant,
    starved: bool,
    name: String,
    local: usize,

    cursor: u64,
    ptt: crate::ptt::Ptt,
    delayed: Vec<(Instant, u16, u16)>,
}
impl Default for Session {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            id: 0,
            addr: [None; 4],
            last: now,
            lease: None,
            profile: Profile(1, 2, 16000, 2000, 1000),
            cat_seq: 1,
            audio_seq: 1,
            input: Default::default(),
            jitter: Jitter::default(),
            next_audio: now,
            audio_health: now + Duration::from_millis(250),
            starved: false,
            name: String::new(),
            local: 0,

            cursor: 0,
            ptt: Default::default(),
            delayed: vec![],
        }
    }
}
type Login = (usize, SocketAddr, String, Vec<u8>);
type Answer = (usize, SocketAddr, String, bool);
struct Server<'a> {
    clients: std::collections::HashMap<u32, Session>,
    owner: Option<u32>,
    local: usize,
    auth: SyncSender<Login>,
    answers: Receiver<Answer>,
    next_scope: Instant,
    last_span: Option<u8>,

    cfg: Config,
    publish: bool,
    sockets: Vec<UdpSocket>,
    log: &'a mut Log,
    session: Session,
    cat: Option<SyncSender<Cat>>,
    links: Receiver<Option<SyncSender<Cat>>>,
    frequency: Vec<u8>,
    serial: Receiver<Vec<u8>>,
    model_size: Option<usize>,
    memory_size: Arc<std::sync::atomic::AtomicUsize>,
    frames: hardware::Frame,
    history: audio::History,
    packet: Vec<u8>,
    pcm: Vec<u8>,
    ids: Vec<u32>,
    destinations: Vec<(usize, SocketAddr, u16)>,
    cat_body: Vec<u8>,
    mic: audio::Q,
    speaker: audio::Q,
    output: Option<ptt::Output>,
    rx: [u64; 4],
    tx: [u64; 4],
    invalid: u64,
}
impl Server<'_> {
    fn send(&mut self, ch: usize, to: SocketAddr, dev: u16, mid: u16, body: &[u8]) -> Res {
        encode_into(&mut self.packet, dev, mid | 0x80, body)?;
        let copies = if ch == 2 && mid == DATA { 2 } else { 1 };
        for _ in 0..copies {
            match self.sockets[self.local + ch].send_to(&self.packet, to) {
                Ok(_) => self.tx[ch] += 1,
                Err(e) => self.log.info(&format!("UDP send {ch} {to} {e}"))?,
            }
        }
        if self.log.1 && (mid != DATA || ch < 2) {
            self.log.debug(&format!(
                "UDP TX ch={ch} dev={dev} mid={:x} size={}",
                mid | 0x80,
                body.len()
            ))?
        }
        Ok(())
    }
    fn status(&self) {
        let n = self.clients.len();
        let line = if let Some(owner) = self.owner.and_then(|id| self.clients.get(&id)) {
            format!("@tx {n} · {}", owner.name)
        } else if n == 0 {
            "@idle".to_owned()
        } else {
            format!("@online {n}")
        };
        eprintln!("{line}");
        if self.publish {
            if let Err(e) = state::publish(&line) {
                eprintln!("status IPC: {e}");
            }
        }
    }
    fn release(&mut self) -> Res {
        if self.owner == Some(self.session.id) {
            if let Some(key) = self.session.lease.take() {
                key.cancel();
            }
            self.owner = None;
            while self.speaker.pop().is_some() {}
            self.log
                .info(&format!("TX release user={}", self.session.name))?;
        }
        self.session.ptt = Default::default();
        self.session.jitter = Jitter::default();
        Ok(())
    }
    fn reset(&mut self) -> Res {
        self.release()?;
        self.log
            .info(&format!("session ended user={}", self.session.name))?;
        self.session.id = 0;
        Ok(())
    }
    fn login(&mut self, (local, from, user, ok): Answer) -> Res {
        self.local = local;
        let mut reply = [0; 14];
        let existing = self
            .clients
            .values()
            .find(|s| s.local == local && s.addr[0] == Some(from))
            .map(|s| (s.id, s.name == user));
        if ok && existing.is_none_or(|(_, same)| same) {
            // A duplicate LOGIN before channel setup can reuse the response.
            // A new login after setup must not inherit channel addresses or PTT.
            let reuse = existing.filter(|(id, _)| {
                self.clients[id].addr[1..].iter().all(Option::is_none) && self.owner != Some(*id)
            });
            let id = if let Some((id, _)) = reuse {
                id
            } else {
                if let Some((old, _)) = existing {
                    self.checkout(old, Server::reset)?;
                    self.local = local;
                }
                let id = loop {
                    let mut r = [0; 4];
                    getrandom::getrandom(&mut r).map_err(|e| e.to_string())?;
                    let id = long(&r) & 0x7fffffff;
                    if id != 0 && !self.clients.contains_key(&id) {
                        break id;
                    }
                };
                self.clients.insert(
                    id,
                    Session {
                        id,
                        local,
                        name: user.clone(),
                        addr: [Some(from), None, None, None],
                        ..Default::default()
                    },
                );
                id
            };
            reply[..4].copy_from_slice(&id.to_le_bytes());
            self.log
                .info(&format!("login accepted {from} user={user}"))?;
            self.status()
        } else {
            reply[4] = 1;
            self.log.info(&format!("login rejected {from}"))?
        }
        self.send(0, from, 0, LOGIN, &reply)
    }
    fn checkout(&mut self, id: u32, f: impl FnOnce(&mut Self) -> Res) -> Res {
        let Some(mut session) = self.clients.remove(&id) else {
            return Ok(());
        };
        let before = self.owner;
        self.local = session.local;
        std::mem::swap(&mut self.session, &mut session);
        let r = f(self);
        std::mem::swap(&mut self.session, &mut session);
        let ended = session.id == 0;
        if !ended {
            self.clients.insert(id, session);
        }
        if ended || before != self.owner {
            self.status()
        }
        r
    }
    fn receive(&mut self, ch: usize, from: SocketAddr, raw: &mut [u8]) -> Res {
        let Some((dev, mid, b)) = decode(raw) else {
            self.invalid += 1;
            return Ok(());
        };
        self.rx[ch] += 1;
        if self.log.1 && (ch != 2 || mid != DATA) {
            self.log.debug(&format!(
                "UDP RX {from} ch={ch} dev={dev} mid={mid:x} size={}",
                b.len()
            ))?
        }
        if ch != 0 && dev != DEV[ch] {
            self.invalid += 1;
            return Ok(());
        }
        if ch == 0 && dev == 0 && mid == LOGIN {
            if b.len() != 68 {
                return Ok(());
            }
            let field = |v: &[u8]| v.split(|c| *c == 0).next().unwrap_or_default().to_vec();
            let user = String::from_utf8(field(&b[2..35])).unwrap_or_default();
            let _ = self
                .auth
                .try_send((self.local, from, user, field(&b[35..])));
            return Ok(());
        }
        if mid == HEALTH && ch == 0 && dev == 0 && (b.is_empty() || b == [0; 4]) {
            return self.send(0, from, 0, HEALTH, &[0]);
        }
        let offset = usize::from(mid == LOGOUT);
        if b.len() < offset + 4 {
            self.invalid += 1;
            return Ok(());
        }
        let mut id = long(&b[offset..]);
        if ch == 2 && mid == HEALTH && !self.clients.contains_key(&id) {
            if let Some(s) = self
                .clients
                .values()
                .find(|s| s.local == self.local && s.addr[2] == Some(from))
            {
                id = s.id
            }
        }
        if !self.clients.get(&id).is_some_and(|s| {
            s.local == self.local
                && s.addr[0].is_some_and(|a| a.ip() == from.ip() && (ch != 0 || a == from))
        }) {
            self.invalid += 1;
            return Ok(());
        }
        self.checkout(id, |server| server.handle(ch, from, dev, mid, b))
    }
    fn handle(&mut self, ch: usize, from: SocketAddr, dev: u16, mid: u16, b: &[u8]) -> Res {
        if dev == 1 && (ch == 0 && mid == OPEN || ch == 1 && mid == RATE) {
            if let Some(baud) = cat_rate(mid, b) {
                // YaesuView treats the probe as activity only. The UART is shared.
                self.log
                    .debug(&format!("CAT probe={baud} fixed={}", self.cfg.baud))?;
            }
        }
        let s = &mut self.session;
        s.last = Instant::now();
        match (ch, mid) {
            (0, LOGOUT) => {
                let id = s.id;
                self.reset()?;
                self.send(0, from, 0, LOGOUT, &id.to_le_bytes())?
            }
            (0, OPEN | HEALTH) => {
                if s.delayed.len() < 16 && !s.delayed.iter().any(|&(_, d, m)| d == dev && m == mid)
                {
                    s.delayed.push((
                        Instant::now() + Duration::from_millis(if mid == OPEN { 50 } else { 20 }),
                        dev,
                        mid,
                    ))
                }
            }
            (_, CLOSE) => {
                if let Some(i) = DEV.iter().position(|d| *d == dev && dev != 0) {
                    s.addr[i] = None;
                    if i == 1 || i == 2 {
                        self.release()?;
                    }
                }
                self.send(ch, from, dev, CLOSE, &[0; 4])?
            }
            (0, DATA) if b.len() >= 8 => {
                if b.len() >= 16 && word(&b[4..]) == 1 && word(&b[10..]) as usize == b.len() - 16 {
                    if let Some(size) = cat_frames::memory_size(&b[16..]) {
                        if *self.model_size.get_or_insert(size) == size {
                            self.memory_size.store(size, Ordering::Relaxed);
                        } else {
                            self.log
                                .info("conflicting radio model, keeping current E8/E9 length")?;
                        }
                    }
                }
                let text: &[u8] =
                    if word(&b[4..]) == 0 && b[8..].windows(7).any(|x| x == b"putfile") {
                        b"Ready"
                    } else {
                        b"Receive"
                    };
                let mut reply = [0; 264];
                reply[..4].copy_from_slice(&s.id.to_le_bytes());
                reply[8..8 + text.len()].copy_from_slice(text);
                self.send(0, from, 0, DATA, &reply)?
            }
            (1..=3, CONNECT) => {
                if ch == 2 && s.addr[2].is_none() {
                    s.input.reset();
                    s.cursor = self.history.end;
                }
                s.addr[ch] = Some(from);
                self.log.info(&format!("channel {dev} connected {from}"))?;
                self.send(ch, from, dev, CONNECT, &[0; 4])?
            }
            (_, HEALTH) => self.send(ch, from, dev, HEALTH, &[0])?,
            (1, RATE) => {}
            (1, DATA) if b.len() > 8 && b.len() <= 16392 => {
                s.addr[1] = Some(from);
                let id = word(&b[4..]);
                let bytes = &b[8..];
                let mut input = std::mem::take(&mut s.input);
                if input.accept(id, bytes, s.last) {
                    let mut result = Ok(());
                    if !input.split(bytes, self.memory_size.load(Ordering::Relaxed), |cmd| {
                        if result.is_ok() {
                            result = self.command(cmd);
                        }
                    }) {
                        self.invalid += 1;
                    }
                    result?;
                }
                self.session.input = input;
            }
            (2, DATA) => {
                let a = &b[4..];
                let Some(mut p) = Profile::parse(a) else {
                    self.invalid += 1;
                    return Ok(());
                };
                p.3 = if p.3 == 0 {
                    2000
                } else {
                    p.3.clamp(300, 10000)
                };
                p.4 = if p.4 == 0 {
                    1000
                } else {
                    p.4.clamp(300, 10000)
                };
                s.addr[2] = Some(from);
                if s.profile != p {
                    s.profile = p;
                    s.jitter = Jitter::default();
                    self.log.info(&format!("audio profile {p:?}"))?
                }
                if a.len() > 24 && s.ptt.active && s.jitter.insert(a, s.last) {
                    if let Some(key) = &s.lease {
                        key.valid(s.last, true);
                    }
                }
            }
            _ => self.invalid += 1,
        }
        Ok(())
    }
    fn command(&mut self, cmd: Vec<u8>) -> Res {
        let id = self.session.id;
        if cmd.starts_with(b"E9") && self.owner.is_some() {
            return self.log.info("memory write refused during TX");
        }
        if cmd.eq_ignore_ascii_case(b"PS0;") {
            if self.owner.is_some_and(|owner| owner != id) {
                return self.log.info("power off refused during TX");
            }
            self.release()?;
        }
        let tx = cmd.eq_ignore_ascii_case(b"TX1;");
        let rx = cmd.eq_ignore_ascii_case(b"TX0;");
        if tx || rx {
            if self.owner.is_some_and(|owner| owner != id) {
                self.log
                    .info(&format!("TX busy user={}", self.session.name))?;
                return self.cat_reply(b"TX1;");
            }
        } else if cmd.len() > 3 && cmd[..2].eq_ignore_ascii_case(b"TX") {
            return Ok(());
        }
        let cmd = if tx {
            b"TX1;".to_vec()
        } else if rx {
            b"TX0;".to_vec()
        } else {
            cmd
        };
        let key = if tx && self.owner.is_none() {
            let Some(key) = ptt::Lease::guarded(Instant::now(), self.output.clone()) else {
                self.cat_reply(b"TX0;")?;
                return self.log.info("TX refused: output unavailable");
            };
            Some(key)
        } else {
            None
        };
        if rx && self.owner == Some(id) {
            self.release()?;
        } else if !self.cfg.sim && (!tx || key.is_some()) {
            let message = match &key {
                Some(k) => Cat::Key(k.clone()),
                None => Cat::Write(cmd.clone()),
            };
            if self
                .cat
                .as_ref()
                .is_none_or(|q| q.try_send(message).is_err())
            {
                self.log.info("CAT unavailable")?;
                return Ok(());
            }
        }
        if let Some(key) = key {
            self.session.lease = Some(key);
            self.owner = Some(id);
            self.session.ptt.active = true;
            self.log
                .info(&format!("TX start user={}", self.session.name))?;
        }
        if self.cfg.sim {
            if cmd.starts_with(b"FA")
                && cmd.len() == 12
                && cmd[2..11].iter().all(u8::is_ascii_digit)
            {
                self.frequency.clone_from(&cmd);
            }
            let response = if cmd == b"AI;" {
                b"AI0;".to_vec()
            } else if cmd == b"FA;" {
                self.frequency.clone()
            } else if cmd == b"TX;" {
                if self.owner.is_some() {
                    b"TX1;".to_vec()
                } else {
                    b"TX0;".to_vec()
                }
            } else {
                cmd
            };
            self.cat_reply(&response)?;
            self.broadcast(&response)?;
        }
        Ok(())
    }
    fn broadcast(&mut self, data: &[u8]) -> Res {
        // RemoteShare.CatRead dequeues a single item per call. Never re-split a reply.
        let mut recipients = std::mem::take(&mut self.destinations);
        for s in self.clients.values_mut() {
            let Some(to) = s.addr[1] else { continue };
            if s.addr[2].is_none() && data.len() > 256 {
                continue;
            }
            recipients.push((s.local, to, s.cat_seq));
            s.cat_seq = s.cat_seq.wrapping_add(1);
        }
        let mut body = std::mem::take(&mut self.cat_body);
        body.clear();
        body.extend([0; 4]);
        body.extend_from_slice(data);
        let prev = self.local;
        for (local, to, seq) in recipients.drain(..) {
            self.local = local;
            body[..2].copy_from_slice(&seq.to_le_bytes());
            self.send(1, to, 1, DATA, &body)?;
        }
        self.local = prev;
        self.cat_body = body;
        self.destinations = recipients;
        Ok(())
    }
    fn cat_reply(&mut self, bytes: &[u8]) -> Res {
        if let Some(to) = self.session.addr[1] {
            let mut body = Vec::with_capacity(4 + bytes.len());
            body.extend(self.session.cat_seq.to_le_bytes());
            body.extend([0; 2]);
            body.extend(bytes);
            self.session.cat_seq = self.session.cat_seq.wrapping_add(1);
            self.send(1, to, 1, DATA, &body)?
        }
        Ok(())
    }
    fn tick(&mut self) -> Res {
        let now = Instant::now();
        while let Ok(link) = self.links.try_recv() {
            self.cat = link;
            if self.cat.is_none() {
                if let Some(id) = self.owner {
                    self.checkout(id, Server::release)?;
                }
            }
        }
        while let Ok(reply) = self.answers.try_recv() {
            self.login(reply)?
        }
        for _ in 0..512 {
            if let Ok(b) = self.serial.try_recv() {
                self.broadcast(&b)?;
            } else {
                break;
            }
        }
        if self.clients.is_empty() || !self.clients.values().any(|s| s.addr[2].is_some()) {
            while self.mic.pop().is_some() {}
            if self.clients.is_empty() {
                return Ok(());
            }
        } else if !self.cfg.sim {
            while self.mic.len() > 4800 {
                self.mic.pop();
            }
            while let Some(frame) = self.mic.pop() {
                self.history.push(frame);
            }
        }
        let frame = if now >= self.next_scope && self.clients.values().any(|s| s.addr[3].is_some())
        {
            // RemoteShare only accepts full frames and initializes its empty buffer to FF.
            let frame = if matches!(self.cfg.scope, Scope::Off) {
                Some([0xff; scope::SIZE])
            } else if self.cfg.sim {
                Some(scope::synthetic())
            } else {
                self.frames.pop()
            };
            if self.log.1 && !self.cfg.sim && matches!(self.cfg.scope, Scope::Ft710) {
                if let Some(raw) = frame.as_ref() {
                    // YaesuView yaesu_scope_data.data[32] after 1700 waterfall + 1200 audio bytes.
                    let span = raw[2900 + 32];
                    if self.last_span.replace(span) != Some(span) {
                        self.log.debug(&format!("scope FT710 span_raw={span}"))?;
                    }
                }
            }
            if frame.is_some() {
                let period = Duration::from_millis(if matches!(self.cfg.scope, Scope::Off) {
                    300
                } else {
                    20
                });
                self.next_scope = if !self.cfg.sim || now - self.next_scope >= period {
                    now + period
                } else {
                    self.next_scope + period
                };
            }
            frame
        } else {
            None
        };
        let mut ids = std::mem::take(&mut self.ids);
        ids.extend(self.clients.keys().copied());
        for id in ids.drain(..) {
            self.checkout(id, |server| server.tick_client(now, frame.as_ref()))?;
        }
        self.ids = ids;
        Ok(())
    }
    fn tick_client(&mut self, now: Instant, frame: Option<&[u8; 4096]>) -> Res {
        if self.owner == Some(self.session.id)
            && self
                .session
                .lease
                .as_ref()
                .is_none_or(|key| !key.valid(now, false))
        {
            self.release()?;
            self.log
                .info("TX watchdog: output disconnected or no fresh audio for 500 ms")?;
            if self.cfg.sim {
                self.cat_reply(b"TX0;")?;
                self.broadcast(b"TX0;")?;
            }
        }
        if self.session.last.elapsed() > IDLE {
            self.log.info("session timeout")?;
            return self.reset();
        }
        while let Some(i) = self.session.delayed.iter().position(|x| x.0 <= now) {
            let (_, dev, mid) = self.session.delayed.swap_remove(i);
            self.send(
                0,
                self.session.addr[0].unwrap(),
                dev,
                mid,
                if mid == OPEN { &[0; 4] } else { &[0] },
            )?
        }
        let s = &mut self.session;
        if let Some(to) = s.addr[2] {
            let p = s.profile;
            if s.ptt.active {
                s.jitter.tick(now, p, &self.speaker)
            }
            if now >= s.next_audio
                && (self.cfg.sim
                    || (self.cfg.input != "-"
                        && self.history.available(&mut s.cursor, p) >= p.ms() * 48))
            {
                let period = Duration::from_millis(p.ms() as u64);
                s.next_audio = if now - s.next_audio > period * 3 {
                    now + period
                } else {
                    s.next_audio + period
                };
                let mut data = std::mem::take(&mut self.pcm);
                if self.cfg.sim {
                    let mut n = 0;
                    p.encode(s.audio_seq, &mut data, || {
                        let v = 0.05 * (n as f32 * std::f32::consts::TAU / 48.).sin();
                        n += 1;
                        [v; 2]
                    });
                } else {
                    p.encode(s.audio_seq, &mut data, || self.history.read(&mut s.cursor));
                }
                s.audio_seq = s.audio_seq.wrapping_add(1);
                s.audio_health = now + Duration::from_millis(250);
                if s.starved {
                    s.starved = false;
                    self.log.debug("audio capture resumed")?;
                }
                self.send(2, to, 2, DATA, &data)?;
                self.pcm = data;
            } else if now >= s.audio_health {
                // SCU-LAN10 checks packet receipt every second even while PS0 is active.
                // Do not advance PCM sequence numbers or refresh the TX lease.
                s.audio_health = now + Duration::from_millis(250);
                if !s.starved {
                    s.starved = true;
                    s.cursor = self.history.end;
                    self.log.debug("audio capture idle, sending HEALTH")?;
                }
                self.send(2, to, 2, HEALTH, &[0])?
            }
        }
        if let (Some(to), Some(b)) = (self.session.addr[3], frame) {
            self.send(3, to, 6, DATA, b)?
        }
        Ok(())
    }
    fn wait_time(&self, now: Instant) -> Duration {
        let mut due = now + Duration::from_millis(100);
        for s in self.clients.values() {
            for &(t, _, _) in &s.delayed {
                due = due.min(t);
            }
            if s.addr[2].is_some() {
                due = due.min(s.audio_health);
                if self.cfg.sim || self.cfg.input != "-" {
                    // If capture is starved, wait for the next callback interval.
                    let period = Duration::from_millis(s.profile.ms() as u64);
                    let available = self.history.end.saturating_sub(s.cursor);
                    due = due.min(
                        if self.cfg.sim
                            || available >= s.profile.ms() as u64 * 48
                            || s.next_audio > now
                        {
                            s.next_audio
                        } else {
                            now + period / 2
                        },
                    );
                }
            }
            if s.ptt.active {
                due = due.min(now + Duration::from_millis(5));
            }
            if s.addr[3].is_some() {
                due = due.min(if self.next_scope > now {
                    self.next_scope
                } else {
                    now + Duration::from_millis(5)
                });
            }
        }
        due.saturating_duration_since(now)
    }
    fn run(&mut self, default: bool, mut reactor: Poll) -> Res {
        let mut events = Events::with_capacity(128);
        let mut ready = vec![false; self.sockets.len()];
        let mut backlog = false;
        #[cfg(windows)]
        let mut resolution = Resolution(false);
        let mut poll = Instant::now();
        let mut buf = [0u8; 65536];
        let mut report = Instant::now();
        while !hardware::stopped() {
            if poll.elapsed() >= Duration::from_millis(300) {
                poll = Instant::now();
                #[cfg(windows)]
                if state::installer_exit() {
                    break;
                }
                if default && state::pending() {
                    if self.owner.is_some() {
                        state::refuse()?
                    } else {
                        state::RESTART.store(true, Ordering::Relaxed);
                        break;
                    }
                }
            }
            if CHECK.swap(false, std::sync::atomic::Ordering::Acquire) {
                if self.clients.is_empty() && self.owner.is_none() {
                    eprintln!("@paused");
                    break;
                }
                eprintln!("@busy");
            }
            #[cfg(windows)]
            resolution.set(self.clients.values().any(|s| {
                s.ptt.active
                    || (s.addr[2].is_some() && (self.cfg.sim || self.cfg.input != "-"))
                    || (s.addr[3].is_some() && !matches!(self.cfg.scope, Scope::Off))
            }));
            let wait = if backlog {
                Duration::ZERO
            } else {
                self.wait_time(Instant::now())
            };
            match reactor.poll(&mut events, Some(wait)) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            }
            for e in &events {
                if let Some(r) = ready.get_mut(e.token().0) {
                    *r = true
                }
            }
            backlog = false;
            for (i, pending) in ready.iter_mut().enumerate() {
                if !*pending {
                    continue;
                }
                self.local = i / 4 * 4;
                // Edge triggered sockets must be drained to WouldBlock. Keep the
                // readiness bit across bounded batches to give TX timers a turn.
                for _ in 0..32 {
                    match self.sockets[i].recv_from(&mut buf) {
                        Ok((n, a)) => self.receive(i % 4, a, &mut buf[..n])?,
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            *pending = false;
                            break;
                        }
                        Err(e) => {
                            self.log.info(&format!("udp {i} {e}"))?;
                            *pending = false;
                            break;
                        }
                    }
                }
                backlog |= *pending;
            }
            self.tick()?;
            if report.elapsed().as_secs() >= 5 {
                self.log.debug(&format!(
                    "clients={} rx={:?} tx={:?} invalid={} playback={}",
                    self.clients.len(),
                    self.rx,
                    self.tx,
                    self.invalid,
                    self.speaker.len()
                ))?;
                for s in self.clients.values() {
                    self.log.debug(&format!(
                        "user={} TX={} duplicate={} lost={}",
                        s.name, s.ptt.active, s.jitter.duplicates, s.jitter.lost
                    ))?;
                }
                report = Instant::now();
            }
        }
        Ok(())
    }
}
pub fn serve(cfg: Config, log: &mut Log, path: &str, default: bool) -> Res {
    let reactor = Poll::new()?;
    let wake = Arc::new(Waker::new(reactor.registry(), Token(usize::MAX))?);
    let mut sockets = vec![];
    for ip in &cfg.ips {
        for port in cfg.ports {
            let mut sock = UdpSocket::bind(SocketAddr::from((*ip, port)))
                .map_err(|e| format!("UDP {ip}:{port} {e}"))?;
            reactor
                .registry()
                .register(&mut sock, Token(sockets.len()), Interest::READABLE)?;
            sockets.push(sock);
        }
    }

    log.info(&format!("UDP {:?} {:?} Ctrl+C", cfg.ips, cfg.ports))?;
    let (auth, requests) = sync_channel::<Login>(16);
    let (results, answers) = sync_channel::<Answer>(16);
    let users = cfg.users.clone();
    let auth_wake = wake.clone();
    thread::spawn(move || {
        use argon2::{Argon2, PasswordHash, PasswordVerifier};
        while let Ok((local, addr, user, mut pass)) = requests.recv() {
            let ok = users
                .get(&user)
                .and_then(|h| PasswordHash::new(h).ok())
                .is_some_and(|h| Argon2::default().verify_password(&pass, &h).is_ok());
            pass.fill(0);
            if results.send((local, addr, user, ok)).is_err() {
                break;
            }
            let _ = auth_wake.wake();
        }
    });
    let (commands, links) = std::sync::mpsc::channel();
    let (responses, serial) = sync_channel(512);
    let memory_size = Arc::new(std::sync::atomic::AtomicUsize::new(10674));
    let mic = audio::queue();
    let speaker = audio::queue();
    let frames = Arc::new(ArrayQueue::new(1));
    let output = (!cfg.sim && cfg.output != "-").then(ptt::Output::default);
    let mut workers = vec![];
    if !cfg.sim {
        workers.extend(audio::start(
            cfg.input.clone(),
            true,
            mic.clone(),
            log.copy()?,
            None,
        ));
        workers.extend(audio::start(
            cfg.output.clone(),
            false,
            speaker.clone(),
            log.copy()?,
            output.clone(),
        ));
        if cfg.cat != "-" {
            workers.push(hardware::serial(
                cfg.cat.clone(),
                cfg.baud,
                commands,
                responses,
                memory_size.clone(),
                log.copy()?,
                wake.clone(),
            ))
        }
        match &cfg.scope {
            Scope::Off => (),
            Scope::Ft710 => workers.push(hardware::scope_worker(
                path.into(),
                frames.clone(),
                log.copy()?,
            )),
            Scope::Hub(port) => workers.push(hub::start(port.clone(), frames.clone(), log.copy()?)),
        }
    }
    let mut server = Server {
        clients: Default::default(),
        owner: None,
        local: 0,
        auth,
        answers,
        next_scope: Instant::now(),
        last_span: None,
        cfg,
        publish: default,
        sockets,
        log,
        session: Session::default(),
        cat: None,
        links,
        frequency: b"FA014074000;".to_vec(),
        serial,
        model_size: None,
        memory_size,
        frames,
        history: audio::History::new(),
        packet: vec![],
        pcm: vec![],
        ids: vec![],
        destinations: vec![],
        cat_body: vec![],
        mic,
        speaker,
        output,
        rx: [0; 4],
        tx: [0; 4],
        invalid: 0,
    };
    server.status();
    let result = server.run(default, reactor);
    if let Some(id) = server.owner {
        let _ = server.checkout(id, Server::reset);
    }
    if default {
        let _ = std::fs::remove_file("service.status");
    }
    hardware::STOP.store(true, Ordering::Relaxed);
    for w in workers {
        let _ = w.join();
    }
    result
}

fn cat_rate(mid: u16, body: &[u8]) -> Option<u32> {
    let baud = match (mid, body.len()) {
        (OPEN, 10) => long(&body[6..]),
        (RATE, 8) => long(&body[4..]),
        _ => return None,
    };
    matches!(baud, 115200 | 38400 | 19200 | 9600 | 4800).then_some(baud)
}

#[test]
fn cat_negotiation_rates() {
    for baud in [115200u32, 38400, 19200, 9600, 4800] {
        for (mid, prefix) in [(OPEN, 6), (RATE, 4)] {
            let mut body = vec![1; prefix];
            body.extend(baud.to_le_bytes());
            assert_eq!(cat_rate(mid, &body), Some(baud));
            body.pop();
            assert_eq!(cat_rate(mid, &body), None);
        }
    }
    assert_eq!(cat_rate(RATE, &[0; 8]), None);
}
