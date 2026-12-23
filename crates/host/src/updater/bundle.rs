//! Replacing `Vanitty.app` with the one in an `.app.tar.gz`.

use std::io;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;

use crate::elevate::{run_as_admin, sh_quote};
use crate::fsutil::is_writable_dir;

/// Unpacks `archive` into `dir` and returns the one app in it.
fn unpack(archive: &[u8], dir: &Path) -> io::Result<PathBuf> {
    tar::Archive::new(GzDecoder::new(archive)).unpack(dir)?;
    let mut apps = std::fs::read_dir(dir)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<io::Result<Vec<_>>>()?;
    match (apps.pop(), apps.is_empty()) {
        (Some(app), true) if app.join("Contents/MacOS").is_dir() => Ok(app),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The archive doesn't hold one app.",
        )),
    }
}

/// Moves `staged` to `app`, and puts the old app back if that fails.
fn swap(app: &Path, staged: &Path, backup: &Path) -> io::Result<()> {
    std::fs::rename(app, backup)?;
    std::fs::rename(staged, app).inspect_err(|_| {
        let _ = std::fs::rename(backup, app);
    })
}

/// [`swap`] as a shell command, for folders only an administrator can change.
fn swap_command(app: &Path, staged: &Path, backup: &Path) -> String {
    let [app, staged, backup] = [app, staged, backup].map(sh_quote);
    format!(
        "mv -f {app} {backup} && {{ mv -f {staged} {app} || {{ rm -rf {app}; mv -f {backup} {app}; exit 1; }}; }}"
    )
}

/// Can `app` be replaced without a password?
pub(super) fn is_writable(app: &Path) -> bool {
    app.parent().is_some_and(is_writable_dir) && is_writable_dir(app)
}

/// Replaces `app`, asking for an admin password when its folder needs one.
pub(super) fn install(archive: &[u8], app: &Path) -> io::Result<()> {
    let writable = is_writable(app);
    let mut staging = tempfile::Builder::new();
    staging.prefix(".vanitty-update-");
    // Renames only work within a volume, so stage next to the app.
    let staging = match app.parent() {
        Some(parent) if writable => staging.tempdir_in(parent)?,
        _ => staging.tempdir()?,
    };
    let unpacked = staging.path().join("new");
    std::fs::create_dir(&unpacked)?;
    let staged = unpack(archive, &unpacked)?;
    let backup = staging.path().join("old.app");
    let moved = if writable {
        swap(app, &staged, &backup)
    } else {
        run_as_admin(&swap_command(app, &staged, &backup))
    };
    if moved.is_err() && !app.exists() && backup.exists() {
        // The old app is only left in the staging folder, so keep that.
        let kept = staging.keep();
        return Err(io::Error::other(format!(
            "The previous version is in {}.",
            kept.display()
        )));
    }
    moved
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::fsutil::test_support::Scratch;

    fn archive(entries: &[(&str, &str)]) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (path, text) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(text.len() as u64);
            header.set_mode(0o755);
            tar.append_data(&mut header, path, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn installed(s: &Scratch) -> PathBuf {
        s.file("Vanitty.app/Contents/MacOS/vanitty");
        s.file("Vanitty.app/Contents/old-file");
        s.path().join("Vanitty.app")
    }

    fn leftovers(s: &Scratch) -> usize {
        std::fs::read_dir(s.path()).unwrap().count() - 1
    }

    #[test]
    fn replaces_the_app() {
        let s = Scratch::new("bundle");
        let app = installed(&s);
        let new = archive(&[("Vanitty.app/Contents/MacOS/vanitty", "new")]);
        install(&new, &app).unwrap();
        let exe = app.join("Contents/MacOS/vanitty");
        assert_eq!(std::fs::read_to_string(exe).unwrap(), "new");
        assert!(!app.join("Contents/old-file").exists());
        assert_eq!(leftovers(&s), 0);
    }

    #[test]
    fn keeps_the_app_when_the_archive_is_wrong() {
        let s = Scratch::new("bundle-bad");
        let app = installed(&s);
        for bad in [
            archive(&[("README", "hi")]),
            archive(&[("A.app/Contents/MacOS/a", ""), ("B.app/x", "")]),
            b"\x1f\x8bnot gzip".to_vec(),
        ] {
            assert!(install(&bad, &app).is_err());
            assert!(app.join("Contents/old-file").exists());
            assert_eq!(leftovers(&s), 0);
        }
    }

    #[test]
    fn swap_command_swaps_and_restores() {
        let s = Scratch::new("bundle 'admin'");
        let app = installed(&s);
        let run = |staged: &Path, backup: &str| {
            std::process::Command::new("sh")
                .args(["-c", &swap_command(&app, staged, &s.path().join(backup))])
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap()
                .success()
        };
        assert!(!run(&s.path().join("missing.app"), "b1"));
        assert!(app.join("Contents/old-file").exists());
        let staged = s.dir("new.app");
        assert!(run(&staged, "b2"));
        assert!(!app.join("Contents").exists());
        assert!(s.path().join("b2/Contents/old-file").exists());
    }
}
