//! File helpers shared by the stores.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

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

/// Finds a program in the absolute folders of `path`, a `PATH` value.
/// Relative ones depend on the current folder, where anything can be.
pub(crate) fn find_program(name: &str, path: impl AsRef<OsStr>) -> Option<PathBuf> {
    let dirs = std::env::split_paths(&path).filter(|dir| dir.is_absolute());
    let dirs = std::env::join_paths(dirs).ok()?;
    which::which_in_global(name, Some(dirs)).ok()?.next()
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
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        }

        pub fn dir(&self, name: &str) -> PathBuf {
            let path = self.path.join(name);
            std::fs::create_dir_all(&path).unwrap();
            path
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_programs_only_in_absolute_folders() {
        let s = test_support::Scratch::new();
        let name = if cfg!(windows) { "tool.exe" } else { "tool" };
        let tool = s.file(&format!("bin/{name}"));
        let find = |dirs: &[&Path]| find_program(name, std::env::join_paths(dirs).unwrap());
        let here = std::env::current_dir().unwrap();
        // The scratch folder as a relative path that does lead there.
        let up: PathBuf = here.components().skip(1).map(|_| "..").collect();
        let relative = up.join(s.path().join("bin").strip_prefix("/").unwrap_or(s.path()));
        assert!(cfg!(windows) || relative.join(name).is_file());
        assert_eq!(find(&[&relative, Path::new(".")]), None);
        assert_eq!(find(&[&relative, &s.path().join("bin")]), Some(tool));
        assert_eq!(find(&[]), None);
    }
}
