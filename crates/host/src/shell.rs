//! How a terminal's shell starts: which shell, its args, its environment and
//! folder, and where a running shell is now. The PTY itself lives elsewhere.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The user's shell: `$SHELL` (else `/bin/sh`), or `%COMSPEC%` (else
/// `powershell.exe`) on Windows.
pub fn default_shell() -> String {
    #[cfg(windows)]
    {
        std::env::var("COMSPEC").unwrap_or_else(|_| "powershell.exe".into())
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into())
    }
}

/// Whether `program` is a shell on this machine, rather than something like
/// `ssh`. Shells it doesn't know count as other programs.
pub fn is_shell(program: &str) -> bool {
    const SHELLS: &[&str] = &[
        "ash",
        "bash",
        "cmd",
        "csh",
        "dash",
        "elvish",
        "fish",
        "ksh",
        "mksh",
        "nu",
        "powershell",
        "pwsh",
        "sh",
        "tcsh",
        "xonsh",
        "zsh",
    ];
    let name = program.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = name.to_ascii_lowercase();
    SHELLS.contains(&name.strip_suffix(".exe").unwrap_or(&name))
}

/// Args for a shell with none configured: a login shell outside Windows.
pub fn default_args() -> Vec<String> {
    if cfg!(windows) {
        Vec::new()
    } else {
        vec!["--login".into()]
    }
}

/// `path` as one `sh` word, whatever characters it holds.
#[cfg(unix)]
pub fn quote_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    // Only a NUL can't be quoted, which paths don't have.
    shlex::try_quote(&path).map_or_else(|_| String::new(), Into::into)
}

/// What a new terminal asks for. Empty fields mean the defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellOptions {
    pub shell: Option<String>,
    pub args: Option<Vec<String>>,
    pub cwd: Option<String>,
    /// Extra variables from the profile, set after Vanitty's own.
    pub env: BTreeMap<String, String>,
    /// The pane this shell runs in, so bash can keep that pane's history.
    pub pane: Option<String>,
}

/// Everything needed to spawn the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellCommand {
    pub program: String,
    pub args: Vec<String>,
    /// Changes to the inherited environment: `Some` sets a variable, `None`
    /// removes it.
    pub env: BTreeMap<String, Option<String>>,
    /// The folder to start in; None keeps the current one.
    pub cwd: Option<PathBuf>,
}

/// Works out the shell, args, environment and folder for `options`. Bash
/// keeps per-pane history under `config_dir`.
pub fn shell_command(config_dir: &Path, options: &ShellOptions) -> ShellCommand {
    let program = options
        .shell
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(default_shell);
    let mut args = options.args.clone().unwrap_or_else(default_args);
    let mut history_env = Vec::new();
    if let Some(pane) = &options.pane
        && let Some(bash) = crate::history::bash(config_dir, &program, &args, pane)
    {
        args = bash.args;
        history_env = bash.env;
    }
    let mut env: BTreeMap<String, Option<String>> = crate::host::env_fixes().into_iter().collect();
    let set = |env: &mut BTreeMap<_, _>, k: &str, v: &str| {
        env.insert(k.to_owned(), Some(v.to_owned()));
    };
    set(&mut env, "TERM", "xterm-256color");
    set(&mut env, "COLORTERM", "truecolor");
    set(&mut env, "TERM_PROGRAM", "Vanitty");
    set(&mut env, "TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
    if std::env::var_os("LANG").is_none() {
        set(&mut env, "LANG", "en_US.UTF-8");
    }
    // Not when the profile has a PATH: Windows ignores the name's case.
    #[cfg(windows)]
    if !options.env.keys().any(|k| k.eq_ignore_ascii_case("PATH"))
        && let Ok(path) = std::env::var("PATH")
        && let Ok(exe) = std::env::current_exe()
        && let Some(path) = crate::user_path::for_shell(&path, &exe)
    {
        set(&mut env, "PATH", &path);
    }
    for (k, v) in &options.env {
        set(&mut env, k, v);
    }
    for (k, v) in &history_env {
        set(&mut env, k, v);
    }
    ShellCommand {
        program,
        args,
        env,
        cwd: resolve_cwd(options.cwd.as_deref()),
    }
}

/// `cwd` with a leading `~` expanded, if it is a folder; else the home folder.
pub fn resolve_cwd(cwd: Option<&str>) -> Option<PathBuf> {
    cwd.filter(|c| !c.is_empty())
        .map(|c| match c.strip_prefix('~') {
            Some(rest) => std::env::home_dir().map_or_else(
                || PathBuf::from(c),
                |h| h.join(rest.trim_start_matches(['/', '\\'])),
            ),
            None => PathBuf::from(c),
        })
        .filter(|p| p.is_dir())
        .or_else(std::env::home_dir)
}

/// The current folder of process `pid`, so new tabs and splits can open
/// where the shell is. None where the OS doesn't say (Windows).
#[cfg(target_os = "linux")]
pub fn process_cwd(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// The current folder of process `pid`, so new tabs and splits can open
/// where the shell is. None where the OS doesn't say (Windows).
// libproc's `pidcwd` is a stub that always fails on macOS, so ask the kernel
// directly.
#[cfg(target_os = "macos")]
pub fn process_cwd(pid: u32) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;

    // SAFETY: `proc_vnodepathinfo` is plain data, valid when zeroed.
    let mut info: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    let size = libc::c_int::try_from(std::mem::size_of_val(&info)).ok()?;
    let pid = libc::c_int::try_from(pid).ok()?;
    // SAFETY: `info` is a writable `proc_vnodepathinfo` of exactly `size` bytes.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            (&raw mut info).cast(),
            size,
        )
    };
    if written != size {
        return None;
    }
    let path: Vec<u8> = info
        .pvi_cdir
        .vip_path
        .as_flattened()
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c.cast_unsigned())
        .collect();
    (!path.is_empty()).then(|| std::ffi::OsString::from_vec(path).into())
}

/// The current folder of process `pid`, so new tabs and splits can open
/// where the shell is. None where the OS doesn't say (Windows).
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn process_cwd(_pid: u32) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_shells_from_other_programs() {
        for shell in [
            "bash",
            "/usr/local/bin/fish",
            r"C:\Program Files\PowerShell\7\pwsh.EXE",
        ] {
            assert!(is_shell(shell), "{shell}");
        }
        for other in ["ssh", "/usr/bin/ssh", "wsl.exe", "bash-helper", ""] {
            assert!(!is_shell(other), "{other}");
        }
    }

    #[test]
    fn sets_terminal_variables_and_profile_env() {
        let options = ShellOptions {
            shell: Some("/bin/zsh".into()),
            args: Some(vec!["-i".into()]),
            env: BTreeMap::from([("TERM".into(), "dumb".into()), ("A".into(), "b".into())]),
            ..ShellOptions::default()
        };
        let cmd = shell_command(Path::new("/nonexistent"), &options);
        assert_eq!(cmd.program, "/bin/zsh");
        assert_eq!(cmd.args, ["-i"]);
        assert_eq!(cmd.env["TERM"].as_deref(), Some("dumb"));
        assert_eq!(cmd.env["COLORTERM"].as_deref(), Some("truecolor"));
        assert_eq!(cmd.env["TERM_PROGRAM"].as_deref(), Some("Vanitty"));
        assert_eq!(cmd.env["A"].as_deref(), Some("b"));
    }

    #[test]
    fn empty_shell_means_the_default() {
        let options = ShellOptions {
            shell: Some(String::new()),
            ..ShellOptions::default()
        };
        let cmd = shell_command(Path::new("/nonexistent"), &options);
        assert_eq!(cmd.program, default_shell());
    }

    #[test]
    fn missing_folders_fall_back_to_home() {
        let home = std::env::home_dir();
        assert_eq!(resolve_cwd(None), home);
        assert_eq!(resolve_cwd(Some("/does/not/exist/here")), home);
        let tmp = std::env::temp_dir();
        assert_eq!(resolve_cwd(tmp.to_str()), Some(tmp));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reads_own_cwd() {
        assert_eq!(
            process_cwd(std::process::id()),
            std::env::current_dir().ok()
        );
    }
}
