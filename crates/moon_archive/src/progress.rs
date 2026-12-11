//! How far an extraction is: bytes done of a total, reported as they go.

use std::io::{self, Read, Seek, SeekFrom};

/// Called with `(done, total)` bytes. Zip and rar count bytes written, 7z (one solid stream)
/// bytes of the archive read; either way `done` reaches `total` at the end.
pub type Progress<'a> = &'a (dyn Fn(u64, u64) + Sync);

/// A reader that reports how far into the file it has read.
pub(crate) struct Counting<'a, R> {
    pub inner: R,
    pub total: u64,
    pub progress: Progress<'a>,
    at: u64,
}

impl<'a, R> Counting<'a, R> {
    pub(crate) const fn new(inner: R, total: u64, progress: Progress<'a>) -> Self {
        Self { inner, total, progress, at: 0 }
    }
}

impl<R: Read> Read for Counting<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.at += n as u64;
        (self.progress)(self.at.min(self.total), self.total);
        Ok(n)
    }
}

impl<R: Seek> Seek for Counting<'_, R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.at = self.inner.seek(pos)?;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn reports_the_position_read_to() {
        let seen = Mutex::new(Vec::new());
        let report = |done, total| seen.lock().unwrap().push((done, total));
        let mut reader = Counting::new(io::Cursor::new(vec![0u8; 10]), 10, &report);
        let mut buf = [0u8; 4];
        reader.read_exact(&mut buf).unwrap();
        reader.seek(SeekFrom::Start(8)).unwrap();
        reader.read_exact(&mut buf[..2]).unwrap();
        assert_eq!(*seen.lock().unwrap(), [(4, 10), (10, 10)]);
    }
}
