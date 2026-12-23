//! The `vanitty` command. `vanitty [folder] [-w] [-- command]` opens a tab (or
//! a window) in a folder. A running Vanitty takes the request over a local
//! socket; otherwise this process becomes the app.
//!
//! At startup call [`start`]; once the app runs, [`listen`] hands it the
//! launches of later `vanitty` runs.

use std::fmt;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;

use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, ListenerOptions, Name, Stream,
};
use serde::{Deserialize, Serialize};

pub const USAGE: &str = "\
Usage: vanitty [options] [folder] [-- command [args...]]

Opens a new tab in Vanitty, in the current folder or the one given.

  -w, --new-window   Open a new window instead of a tab
  -h, --help         Show this help
  -V, --version      Show the version

Examples:
  vanitty               New tab here
  vanitty ~/code        New tab in ~/code
  vanitty -w .          New window here
  vanitty -- htop       Run htop in a new tab
";

/// What to open: a tab in the focused window, or a window with `new_window`.
/// Sent between `vanitty` processes as one line of JSON.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Launch {
    pub cwd: Option<String>,
    /// Runs instead of the shell when set.
    pub command: Vec<String>,
    pub new_window: bool,
}

/// The parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    Help,
    Version,
    Open {
        /// As typed, relative to the current folder.
        folder: Option<String>,
        new_window: bool,
        command: Vec<String>,
    },
}

/// A command line that doesn't parse, or names a missing folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UsageError {}

fn usage(message: impl Into<String>) -> UsageError {
    UsageError(message.into())
}

/// Parses the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, UsageError> {
    let mut folder = None;
    let mut new_window = false;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--" => {
                let command: Vec<_> = args.collect();
                if command.is_empty() {
                    return Err(usage("expected a command after --"));
                }
                return Ok(Args::Open {
                    folder,
                    new_window,
                    command,
                });
            }
            "-h" | "--help" => return Ok(Args::Help),
            "-V" | "--version" => return Ok(Args::Version),
            "-w" | "--new-window" => new_window = true,
            // Old macOS versions pass a process serial number to apps.
            a if a.starts_with("-psn_") => {}
            a if a.starts_with('-') && a.len() > 1 => {
                return Err(usage(format!("unknown option {a}")));
            }
            _ if folder.is_some() => return Err(usage("expected one folder")),
            _ => folder = Some(arg),
        }
    }
    Ok(Args::Open {
        folder,
        new_window,
        command: Vec::new(),
    })
}

fn resolve(folder: &str, cwd: &Path) -> Result<String, UsageError> {
    let path = cwd.join(folder);
    if !path.is_dir() {
        return Err(usage(format!("{folder} is not a folder")));
    }
    let path = std::path::absolute(&path).unwrap_or(path);
    Ok(path.to_string_lossy().into_owned())
}

/// Was this started from a shell, rather than a desktop launcher? On Windows
/// this also attaches to the shell's console so `--help` can print.
fn from_terminal() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        // SAFETY: plain Win32 call with no pointers.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 }
    }
    #[cfg(not(windows))]
    {
        use std::io::IsTerminal;
        std::io::stdin().is_terminal() || std::io::stdout().is_terminal()
    }
}

fn detach_console() {
    #[cfg(windows)]
    // SAFETY: plain Win32 call with no pointers.
    unsafe {
        windows_sys::Win32::System::Console::FreeConsole();
    }
}

fn exit(code: i32, message: &str) -> ! {
    if code == 0 {
        print!("{message}");
        let _ = std::io::stdout().flush();
    } else {
        eprintln!("vanitty: {message}\nRun 'vanitty --help' for usage.");
    }
    std::process::exit(code)
}

/// Debug builds use their own socket so a dev build doesn't hand its
/// requests to an installed Vanitty.
fn socket_name(config_dir: &Path) -> io::Result<Name<'static>> {
    let suffix = if cfg!(debug_assertions) { "-dev" } else { "" };
    if cfg!(windows) {
        let user = std::env::var("USERNAME").unwrap_or_default();
        format!("vanitty-{user}{suffix}").to_ns_name::<GenericNamespaced>()
    } else {
        // A folder only this user can write to, so other users can't connect.
        let dir = dirs::runtime_dir().unwrap_or_else(|| config_dir.to_path_buf());
        let _ = std::fs::create_dir_all(&dir);
        file_name(&dir.join(format!("vanitty{suffix}.sock")))
    }
}

fn file_name(path: &Path) -> io::Result<Name<'static>> {
    path.to_path_buf().to_fs_name::<GenericFilePath>()
}

/// Hands the launch to a running Vanitty. False when none is running.
pub fn send(config_dir: &Path, launch: &Launch) -> bool {
    socket_name(config_dir).is_ok_and(|name| send_to(name, launch))
}

fn send_to(name: Name<'_>, launch: &Launch) -> bool {
    let Ok(stream) = Stream::connect(name) else {
        return false;
    };
    let mut stream = BufReader::new(stream);
    let mut line = serde_json::to_string(launch).unwrap_or_default();
    line.push('\n');
    let mut ack = String::new();
    stream.get_mut().write_all(line.as_bytes()).is_ok() && stream.read_line(&mut ack).is_ok()
}

/// Starts the app in the background so the shell gets its prompt back.
#[cfg(unix)]
fn spawn_detached(launch: &Launch) -> bool {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    // An AppImage's files go away once its runtime exits, so start the
    // AppImage itself rather than the binary inside it.
    let Some(exe) = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
    else {
        return false;
    };
    let mut cmd = Command::new(exe);
    cmd.args(&launch.cwd);
    if !launch.command.is_empty() {
        cmd.arg("--").args(&launch.command);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .is_ok()
}

/// Handles the command line: prints help or the version and exits, exits
/// when a running Vanitty took the request, and from a shell restarts in the
/// background so the shell gets its prompt back. Otherwise returns what the
/// first window should open, None for the usual new window.
pub fn start(config_dir: &Path) -> Option<Launch> {
    let terminal = from_terminal();
    let (folder, new_window, command) = match parse(std::env::args().skip(1)) {
        Ok(Args::Help) => exit(0, USAGE),
        Ok(Args::Version) => exit(0, &format!("vanitty {}\n", env!("CARGO_PKG_VERSION"))),
        Ok(Args::Open {
            folder,
            new_window,
            command,
        }) => (folder, new_window, command),
        Err(e) => exit(2, &e.0),
    };
    detach_console();

    let here = std::env::current_dir().unwrap_or_default();
    let cwd = match folder {
        Some(f) => Some(resolve(&f, &here).unwrap_or_else(|e| exit(2, &e.0))),
        // From a shell, "here" is the shell's folder. A launcher's folder is
        // arbitrary (/ or the install folder), so let the settings decide.
        None if terminal => Some(here.to_string_lossy().into_owned()),
        None => None,
    };
    let launch = Launch {
        // Launching the app again from a menu or dock opens another window,
        // as it did before Vanitty was single-instance.
        new_window: new_window || (cwd.is_none() && command.is_empty()),
        cwd,
        command,
    };

    if send(config_dir, &launch) {
        std::process::exit(0);
    }
    #[cfg(unix)]
    if terminal && !cfg!(debug_assertions) && spawn_detached(&launch) {
        std::process::exit(0);
    }
    (launch.cwd.is_some() || !launch.command.is_empty()).then_some(launch)
}

/// Takes launch requests from later `vanitty` runs on a background thread,
/// calling `on_launch` (on that thread) for each. Fails when the socket
/// can't be created, such as when its folder isn't writable.
pub fn listen(
    config_dir: &Path,
    on_launch: impl FnMut(Launch) + Send + 'static,
) -> io::Result<JoinHandle<()>> {
    listen_on(socket_name(config_dir)?, on_launch)
}

/// [`listen`], with the launches sent to the returned channel.
pub fn listen_channel(config_dir: &Path) -> io::Result<mpsc::Receiver<Launch>> {
    let (tx, rx) = mpsc::channel();
    listen(config_dir, move |launch| {
        let _ = tx.send(launch);
    })?;
    Ok(rx)
}

fn listen_on(
    name: Name<'static>,
    mut on_launch: impl FnMut(Launch) + Send + 'static,
) -> io::Result<JoinHandle<()>> {
    let options = ListenerOptions::new().name(name).try_overwrite(true);
    #[cfg(unix)]
    let options = {
        use interprocess::os::unix::local_socket::ListenerOptionsExt;
        options.mode(0o600)
    };
    let listener = options.create_sync()?;
    Ok(std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = BufReader::new(stream);
            let mut line = String::new();
            if stream.read_line(&mut line).is_err() {
                continue;
            }
            let _ = stream.get_mut().write_all(b"ok\n");
            if let Ok(launch) = serde_json::from_str::<Launch>(&line) {
                on_launch(launch);
            }
        }
    }))
}

/// Where the macOS menu item installs the command. On PATH by default.
#[cfg(target_os = "macos")]
const MAC_COMMAND: &str = "/usr/local/bin/vanitty";

/// Installs a `vanitty` script that runs this app's binary, asking for an
/// admin password when /usr/local/bin isn't writable, and returns where it
/// went. Linux packages and the Windows installer put the command on PATH
/// themselves, so elsewhere this fails with `Unsupported`.
pub fn install_command() -> io::Result<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;

        let exe = std::env::current_exe()?;
        let quoted = exe.to_string_lossy().replace('\'', r"'\''");
        let script = format!("#!/bin/sh\nexec '{quoted}' \"$@\"\n");
        let tmp = std::env::temp_dir().join("vanitty-command");
        std::fs::write(&tmp, script)?;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
        let copied = std::fs::copy(&tmp, MAC_COMMAND).is_ok();
        if !copied {
            let shell = format!(
                "mkdir -p /usr/local/bin && cp '{}' {MAC_COMMAND} && chmod 755 {MAC_COMMAND}",
                tmp.to_string_lossy().replace('\'', r"'\''")
            );
            let apple = format!(
                "do shell script \"{}\" with administrator privileges",
                shell.replace('\\', r"\\").replace('"', r#"\""#)
            );
            let ok = std::process::Command::new("osascript")
                .args(["-e", &apple])
                .status()
                .is_ok_and(|s| s.success());
            if !ok {
                let _ = std::fs::remove_file(&tmp);
                return Err(io::Error::other(format!("Couldn't install {MAC_COMMAND}")));
            }
        }
        let _ = std::fs::remove_file(&tmp);
        Ok(MAC_COMMAND.into())
    }
    #[cfg(not(target_os = "macos"))]
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Vanitty's installer already puts the vanitty command on PATH.",
    ))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn args(list: &[&str]) -> Result<Args, UsageError> {
        parse(list.iter().map(|&s| s.to_owned()))
    }

    fn open(folder: Option<&str>, new_window: bool, command: &[&str]) -> Args {
        Args::Open {
            folder: folder.map(String::from),
            new_window,
            command: command.iter().map(|&s| s.to_owned()).collect(),
        }
    }

    #[test]
    fn parses_folders_windows_and_commands() {
        assert_eq!(args(&[]), Ok(open(None, false, &[])));
        assert_eq!(args(&["src"]), Ok(open(Some("src"), false, &[])));
        assert_eq!(args(&["-w", "."]), Ok(open(Some("."), true, &[])));
        assert_eq!(
            args(&["--new-window", "--", "ls", "-la", "--", "x"]),
            Ok(open(None, true, &["ls", "-la", "--", "x"]))
        );
        assert_eq!(args(&["-psn_0_1234"]), Ok(open(None, false, &[])));
        assert_eq!(args(&["a", "-h"]), Ok(Args::Help));
        assert_eq!(args(&["-V"]), Ok(Args::Version));
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(args(&["-x"]).is_err());
        assert!(args(&["a", "b"]).is_err());
        assert!(args(&["--"]).is_err());
    }

    #[test]
    fn resolves_folders() {
        let here = std::env::temp_dir();
        assert_eq!(
            resolve(".", &here).map(PathBuf::from),
            Ok(std::path::absolute(here.join(".")).unwrap())
        );
        assert!(resolve("does-not-exist-here", &here).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn running_instance_takes_launches() {
        let s = crate::fsutil::test_support::Scratch::new("cli-socket");
        let socket = s.path().join("test.sock");
        let rx = {
            let (tx, rx) = mpsc::channel();
            listen_on(file_name(&socket).unwrap(), move |l| {
                let _ = tx.send(l);
            })
            .unwrap();
            rx
        };
        let launch = Launch {
            cwd: Some("/tmp".into()),
            command: vec!["htop".into()],
            new_window: true,
        };
        assert!(send_to(file_name(&socket).unwrap(), &launch));
        assert_eq!(
            rx.recv_timeout(std::time::Duration::from_secs(5)),
            Ok(launch)
        );
        assert!(!send_to(
            file_name(&s.path().join("nobody.sock")).unwrap(),
            &Launch::default()
        ));
    }
}
