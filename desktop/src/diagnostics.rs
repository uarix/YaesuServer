use super::*;
use std::time::Instant;
struct Job {
    kind: &'static str,
    name: String,
    baud: String,
}
pub(super) struct Plan(Vec<Job>);
pub(super) fn bind(p: &Panel) -> mpsc::Receiver<Plan> {
    let (tx, rx) = mpsc::channel();
    let weak = p.as_weak();
    p.on_test_devices(move || {
        let Some(p) = weak.upgrade() else { return };
        let [cat, input, output, hub] = choices(&p);
        let scope = p.get_scope_idx();
        if scope == 2 && (hub == "-" || hub.eq_ignore_ascii_case(&cat)) {
            p.set_error(tr(71).into());
            return;
        }
        let mut jobs = vec![];
        let mut labels = vec![];
        let mut add = |id, kind, name: String| {
            if name != "-" {
                labels.push(format!("{}   {}", tr(id), name).into());
                jobs.push(Job {
                    kind,
                    name,
                    baud: p.get_baud().to_string(),
                });
            }
        };
        add(4, "cat", cat);
        add(6, "input", input);
        add(7, "output", output);
        match scope {
            1 => add(11, "ft710", String::new()),
            2 => add(69, "hub", hub),
            _ => (),
        }
        if jobs.is_empty() {
            p.set_error(tr(80).into());
            return;
        }
        p.set_error("".into());
        p.set_outcomes(model(vec![tr(82).into(); jobs.len()]));
        p.set_tested(model(labels));
        p.set_testing(true);
        p.set_report(true);
        let _ = tx.send(Plan(jobs));
    });
    rx
}
fn probe(j: Job) -> io::Result<String> {
    let mut child = command()
        .args(["_check", j.kind, &j.name, &j.baud])
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let now = Instant::now();
    loop {
        if child.try_wait()?.is_some() {
            let out = child.wait_with_output()?;
            if out.status.success() {
                return Ok(tr(74).into());
            }
            let error = String::from_utf8_lossy(&out.stderr);
            return Ok(error
                .lines()
                .last()
                .filter(|s| !s.is_empty())
                .map(String::from)
                .unwrap_or_else(|| out.status.to_string()));
        }
        if now.elapsed() > Duration::from_secs(7) {
            let _ = child.kill();
            child.wait()?;
            return Ok(tr(75).into());
        }
        thread::sleep(Duration::from_millis(30));
    }
}
#[derive(Default)]
pub(super) struct Session {
    pending: Option<Plan>,
    pub released: bool,
    results: Option<mpsc::Receiver<(usize, String)>>,
    rows: Vec<SharedString>,
}
impl Session {
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.results.is_some() || self.released
    }
    pub fn begin(
        &mut self,
        p: &Panel,
        plan: Plan,
        stdin: Option<&mut std::process::ChildStdin>,
        starting: bool,
    ) {
        if starting {
            self.refuse(p);
            p.set_error(tr(32).into());
            return;
        }
        if let Some(pipe) = stdin {
            if writeln!(pipe, "check").is_err() {
                self.refuse(p);
                return;
            }
        }
        self.pending = Some(plan);
    }
    pub fn refuse(&mut self, p: &Panel) {
        self.pending = None;
        p.set_testing(false);
        p.set_report(false);
        p.set_error(tr(76).into());
    }
    // Called only once the service has released all exclusive handles.
    pub fn poll(&mut self, p: &Panel) -> bool {
        if let Some(Plan(jobs)) = self.pending.take() {
            let (tx, rx) = mpsc::channel();
            self.rows = vec![tr(73).into(); jobs.len()];
            p.set_outcomes(model(self.rows.clone()));
            for (i, j) in jobs.into_iter().enumerate() {
                let tx = tx.clone();
                thread::spawn(move || {
                    let _ = tx.send((i, probe(j).unwrap_or_else(|e| e.to_string())));
                });
            }
            self.results = Some(rx);
        }
        if let Some(rx) = &self.results {
            loop {
                match rx.try_recv() {
                    Ok((i, s)) => {
                        self.rows[i] = s.into();
                        p.set_outcomes(model(self.rows.clone()));
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.results = None;
                        p.set_testing(false);
                        return std::mem::take(&mut self.released);
                    }
                }
            }
        }
        false
    }
}
