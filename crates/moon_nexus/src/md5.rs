//! The MD5 of a file, as Nexus lists it for every uploaded file: what identifies an archive
//! downloaded by hand.

use std::{io::Read as _, path::Path};

use md5::{Digest as _, Md5};

use crate::{Error, Result};

/// The MD5 of the file at `path`, lowercase hex. Read in blocks: archives are often
/// gigabytes.
///
/// # Errors
/// When the file cannot be read.
pub fn md5_file(path: &Path) -> Result<String> {
    let io = |e: std::io::Error| Error::Io(format!("{}: {e}", path.display()));
    let mut file = std::fs::File::open(path).map_err(io)?;
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).map_err(io)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_of_a_known_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, "abc").unwrap();
        assert_eq!(md5_file(&path).unwrap(), "900150983cd24fb0d6963f7d28e17f72");
    }
}
