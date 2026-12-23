//! Per-pane shell history. Bash starts with Vanitty's startup file, which
//! loads the user's usual ones and also keeps each pane's commands in
//! `<config>/history/<pane>`, so a restored pane brings back what ran in it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::fsutil::create_private_dir;

const BASH: &str = include_str!("history.bash");

fn dir(config_dir: &Path) -> PathBuf {
    config_dir.join("history")
}

fn script_path(config_dir: &Path) -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| config_dir.join("cache"))
        .join("vanitty")
        .join("bash-init.sh")
}

/// Whether `pane` can name a history file: 1 to 64 ASCII letters, digits,
/// `-` or `_`.
pub fn is_valid_pane_id(pane: &str) -> bool {
    !pane.is_empty()
        && pane.len() <= 64
        && pane
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The args and env vars that start bash with Vanitty's startup file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bash {
    /// Replace the shell's args with these.
    pub args: Vec<String>,
    /// Set these on top of the shell's environment.
    pub env: Vec<(&'static str, String)>,
}

/// How to start `shell` with `args` so it keeps `pane`'s history. None when
/// it isn't bash started the usual way (no args, or only `--login`/`-l`), on
/// Windows, or when the startup file can't be written.
pub fn bash(config_dir: &Path, shell: &str, args: &[String], pane: &str) -> Option<Bash> {
    if cfg!(windows) || !is_valid_pane_id(pane) || Path::new(shell).file_name()? != "bash" {
        return None;
    }
    let login = match args {
        [] => false,
        [a] if a == "--login" || a == "-l" => true,
        _ => return None,
    };
    let dir = dir(config_dir);
    create_private_dir(&dir).ok()?;
    let script = script_path(config_dir);
    if std::fs::read_to_string(&script).ok().as_deref() != Some(BASH) {
        std::fs::create_dir_all(script.parent()?).ok()?;
        std::fs::write(&script, BASH).ok()?;
    }
    let mut env = vec![(
        "VANITTY_HISTORY",
        dir.join(pane).to_string_lossy().into_owned(),
    )];
    if login {
        env.push(("VANITTY_LOGIN", "1".into()));
    }
    Some(Bash {
        args: vec!["--init-file".into(), script.to_string_lossy().into_owned()],
        env,
    })
}

/// Deletes the history of panes not in `keep`, the panes no saved session
/// can reopen.
pub fn prune<S: std::hash::BuildHasher>(config_dir: &Path, keep: &HashSet<&str, S>) {
    let Ok(entries) = std::fs::read_dir(dir(config_dir)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_str().is_some_and(|n| !keep.contains(n)) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::Scratch;

    #[test]
    fn only_plain_pane_ids() {
        assert!(is_valid_pane_id("s1abc2"));
        assert!(!is_valid_pane_id(""));
        assert!(!is_valid_pane_id("../x"));
        assert!(!is_valid_pane_id("a/b"));
        assert!(!is_valid_pane_id(&"a".repeat(65)));
    }

    #[test]
    fn only_bash_started_the_usual_way() {
        let config = Path::new("/nonexistent/vanitty-config");
        let login = ["--login".to_string()];
        assert!(bash(config, "/bin/zsh", &login, "s1").is_none());
        assert!(bash(config, "/bin/bash", &["-c".into(), "ls".into()], "s1").is_none());
        assert!(bash(config, "/bin/bash", &login, "../s1").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn bash_gets_the_pane_history_file() {
        let s = Scratch::new("history-bash");
        let b = bash(s.path(), "/bin/bash", &["-l".into()], "s1").unwrap();
        assert_eq!(b.args[0], "--init-file");
        assert_eq!(
            b.env,
            [
                (
                    "VANITTY_HISTORY",
                    s.path().join("history/s1").to_string_lossy().into_owned()
                ),
                ("VANITTY_LOGIN", "1".into()),
            ]
        );
        assert_eq!(std::fs::read_to_string(&b.args[1]).unwrap(), BASH);
    }

    #[test]
    fn prunes_panes_not_kept() {
        let s = Scratch::new("history-prune");
        let dir = dir(s.path());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("keep"), "").unwrap();
        std::fs::write(dir.join("drop"), "").unwrap();
        prune(s.path(), &HashSet::from(["keep"]));
        assert!(dir.join("keep").exists());
        assert!(!dir.join("drop").exists());
    }
}
