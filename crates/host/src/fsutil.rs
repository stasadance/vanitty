//! File helpers shared by the stores.

use std::io;
use std::path::Path;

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

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::{Path, PathBuf};

    /// A scratch folder for one test, removed when dropped.
    pub struct Scratch {
        path: PathBuf,
        _dir: tempfile::TempDir,
    }

    impl Scratch {
        pub fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            // The system's own folder can be a link, as on macOS.
            let path = dunce::canonicalize(dir.path()).unwrap();
            Self { path, _dir: dir }
        }

        pub fn path(&self) -> &Path {
            &self.path
        }

        /// Creates a small shell script at `name`.
        pub fn file(&self, name: &str) -> PathBuf {
            let path = self.path.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "#!/bin/sh\necho hi\n").unwrap();
            path
        }

        pub fn dir(&self, name: &str) -> PathBuf {
            let path = self.path.join(name);
            std::fs::create_dir_all(&path).unwrap();
            path
        }
    }
}
