//! Replacing files safely.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// Who may read a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// As before, or as the system does it for new files.
    Keep,
    /// Only the user, on Unix.
    Private,
}

/// Replaces `path` in one step, so a crash midway leaves the old contents.
/// A link stays a link: the file it points at is replaced. Missing folders
/// are created.
pub fn write_atomic(path: &Path, bytes: &[u8], access: Access) -> io::Result<()> {
    let file = link_target(path)?;
    let dir = file.parent().ok_or(io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(dir)?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(".vanitty-").suffix(".tmp");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        // The user's umask applies to this.
        let mode = if access == Access::Private {
            0o600
        } else {
            0o666
        };
        builder.permissions(std::fs::Permissions::from_mode(mode));
    }
    let mut temp = builder.tempfile_in(dir)?;
    temp.write_all(bytes)?;
    if access == Access::Keep
        && let Ok(old) = std::fs::metadata(&file)
    {
        temp.as_file().set_permissions(old.permissions())?;
    }
    temp.as_file().sync_all()?;
    temp.persist(file).map(drop).map_err(|error| error.error)
}

/// Follows links, also ones to a file that doesn't exist yet.
fn link_target(path: &Path) -> io::Result<PathBuf> {
    const MOST_LINKS: usize = 40;
    let mut path = path.to_path_buf();
    for _ in 0..MOST_LINKS {
        let Ok(target) = std::fs::read_link(&path) else {
            return Ok(path);
        };
        path = match path.parent() {
            Some(dir) => dir.join(target),
            None => target,
        };
    }
    Err(io::Error::other("too many links"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_files_and_leaves_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("nested/x.json");
        write_atomic(&file, b"one", Access::Keep).unwrap();
        write_atomic(&file, b"two", Access::Keep).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"two");
        let entries = std::fs::read_dir(file.parent().unwrap()).unwrap();
        assert_eq!(entries.count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn links_stay_links() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        std::fs::create_dir(at("dotfiles")).unwrap();
        std::fs::write(at("dotfiles/a"), "old").unwrap();
        // Through a second link, and to a file that isn't there yet.
        symlink("dotfiles/a", at("middle")).unwrap();
        symlink(at("middle"), at("a")).unwrap();
        symlink("dotfiles/b", at("b")).unwrap();
        for name in ["a", "b"] {
            write_atomic(&at(name), b"new", Access::Keep).unwrap();
            assert!(at(name).is_symlink());
            assert_eq!(std::fs::read(at("dotfiles").join(name)).unwrap(), b"new");
        }
        symlink("loop", at("loop")).unwrap();
        assert!(write_atomic(&at("loop"), b"", Access::Keep).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn keeps_permissions_or_makes_files_private() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x");
        std::fs::write(&file, "old").unwrap();
        let set = |mode| std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode));
        let mode = || std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        set(0o755).unwrap();
        write_atomic(&file, b"new", Access::Keep).unwrap();
        assert_eq!(mode(), 0o755);
        write_atomic(&file, b"new", Access::Private).unwrap();
        assert_eq!(mode(), 0o600);
    }
}
