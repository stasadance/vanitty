//! File helpers shared by the stores.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// Writes `bytes` next to `path`, then renames it into place, so a crash
/// mid-write can't leave a broken file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = OsString::from(path.as_os_str());
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Creates `dir` and its parents. On Unix only the user may open it.
pub(crate) fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

/// Can files be created in `dir`? Tries it, since permission bits don't tell
/// the whole story on any OS.
pub(crate) fn is_writable_dir(dir: &Path) -> bool {
    tempfile::tempfile_in(dir).is_ok()
}

/// The absolute path with symlinks resolved. On Windows without the `\\?\`
/// prefix, which editors and Explorer don't all accept.
pub(crate) fn real_path(path: &Path) -> io::Result<PathBuf> {
    let path = std::fs::canonicalize(path)?;
    if cfg!(windows) {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\").filter(|r| r.get(1..2) == Some(":")) {
            return Ok(PathBuf::from(rest));
        }
    }
    Ok(path)
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::{Path, PathBuf};

    /// A scratch folder for one test, removed when dropped.
    pub struct Scratch(pub PathBuf);

    impl Scratch {
        pub fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("vanitty-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(super::real_path(&dir).unwrap())
        }

        pub fn path(&self) -> &Path {
            &self.0
        }

        /// Creates a small shell script at `name`.
        pub fn file(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "#!/bin/sh\necho hi\n").unwrap();
            path
        }

        pub fn dir(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::create_dir_all(&path).unwrap();
            path
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::Scratch;
    use super::*;

    #[test]
    fn writes_atomically() {
        let s = Scratch::new("atomic");
        let file = s.path().join("nested/x.json");
        write_atomic(&file, b"one").unwrap();
        write_atomic(&file, b"two").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"two");
        assert!(!s.path().join("nested/x.json.tmp").exists());
    }
}
