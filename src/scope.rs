pub const SIZE: usize = 4096;
const END: [u8; 16] = [
    255, 1, 238, 1, 255, 1, 238, 1, 255, 1, 238, 1, 255, 1, 238, 1,
];
pub struct Frames {
    buf: [u8; SIZE * 3],
    n: usize,
    locked: bool,
    pub losses: u64,
    pub count: u64,
}
impl Frames {
    pub fn new() -> Self {
        Self {
            buf: [0; SIZE * 3],
            n: 0,
            locked: false,
            losses: 0,
            count: 0,
        }
    }
    pub fn push(&mut self, input: &[u8], mut emit: impl FnMut(&[u8; SIZE])) {
        for part in input.chunks(2 * SIZE) {
            self.buf[self.n..self.n + part.len()].copy_from_slice(part);
            self.n += part.len();
            let mut start = 0;
            while self.n - start >= SIZE {
                let end = start + SIZE;
                if self.buf[end - 16..end] == END {
                    emit(self.buf[start..end].try_into().unwrap());
                    self.locked = true;
                    self.count += 1;
                    start = end;
                } else {
                    if self.locked {
                        self.losses += 1;
                        self.locked = false;
                    }
                    start += 1;
                }
            }
            self.buf.copy_within(start..self.n, 0);
            self.n -= start;
        }
    }
}
// Decoded RemoteShare MID_DATA_ANS, before transport encoding.
pub fn packet(frame: &[u8; SIZE]) -> [u8; SIZE + 6] {
    let mut out = [0; SIZE + 6];
    out[..6].copy_from_slice(&[6, 0, 0x85, 1, 0, 16]);
    out[6..].copy_from_slice(frame);
    out
}
pub fn synthetic() -> [u8; SIZE] {
    let mut b = [0; SIZE];
    b[SIZE - 16..].copy_from_slice(&END);
    b
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offsets() {
        let f = synthetic();
        for offset in 0..SIZE {
            let mut p = Frames::new();
            p.push(&f[offset..], |_| {});
            p.push(&f, |x| assert_eq!(x, &f));
            assert_eq!(p.count, if offset == 0 { 2 } else { 1 });
        }
    }
    #[test]
    fn lost_sync() {
        let mut p = Frames::new();
        let f = synthetic();
        p.push(&f, |_| {});
        p.push(&[0; SIZE], |_| panic!());
        p.push(&f, |_| {});
        assert_eq!((p.count, p.losses), (2, 1));
    }
    #[test]
    fn header() {
        let f = synthetic();
        let b = packet(&f);
        assert_eq!(b.len(), 4102);
        assert_eq!(&b[..6], &[6, 0, 133, 1, 0, 16]);
        assert_eq!(&b[6..], &f);
    }
}
