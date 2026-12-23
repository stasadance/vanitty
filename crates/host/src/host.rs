//! Launching things outside Vanitty: shells, the browser and the editor for
//! config files. Each one gets the user's own environment, not the one the
//! `AppImage` launcher sets up for Vanitty.

use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use dunce::canonicalize;
use url::Url;

/// Why a link or path clicked in a terminal didn't open.
#[derive(Debug)]
pub enum OpenError {
    /// Only `http`, `https` and `mailto` links open.
    SchemeNotAllowed { url: String },
    /// The path doesn't exist or can't be read.
    Path { path: PathBuf, source: io::Error },
    /// No program could open it.
    Launch(io::Error),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SchemeNotAllowed { url } => write!(
                f,
                "Not opening {url}: only web and mail links open from the terminal."
            ),
            Self::Path { path, source } => write!(f, "Can't open {}: {source}", path.display()),
            Self::Launch(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for OpenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::SchemeNotAllowed { .. } => None,
            Self::Path { source, .. } | Self::Launch(source) => Some(source),
        }
    }
}

/// The environment changes every program Vanitty starts needs: `Some` sets a
/// variable, `None` removes it. Empty unless Vanitty runs as an `AppImage`.
pub fn env_fixes() -> Vec<(String, Option<String>)> {
    match std::env::var("APPDIR") {
        Ok(appdir) if !appdir.is_empty() => {
            // One that isn't UTF-8 can't hold the mount's path.
            let vars = std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)));
            appimage_env(&appdir, vars)
        }
        _ => Vec::new(),
    }
}

fn host_command(program: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::new(program);
    let fixes = env_fixes();
    if !fixes.is_empty() {
        // The AppImage launcher runs Vanitty from inside its mount, which
        // disappears when Vanitty quits.
        if let Some(home) = std::env::home_dir() {
            cmd.current_dir(home);
        }
    }
    for (key, value) in fixes {
        match value {
            Some(v) => cmd.env(key, v),
            None => cmd.env_remove(key),
        };
    }
    cmd
}

/// Starts `cmd` without tying it to Vanitty's terminal or lifetime. A thread
/// reaps it so it doesn't linger as a zombie.
pub(crate) fn spawn_detached(mut cmd: Command) -> io::Result<()> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Starts `program` once this process has quit, or after ten seconds. Until
/// then the running Vanitty would take the new one's launch over its socket.
/// The new process gets the user's own environment, since an `AppImage`'s
/// points into this instance's mount.
#[cfg(unix)]
pub(crate) fn relaunch_after_quit(program: &Path) -> io::Result<()> {
    use std::os::unix::process::CommandExt;

    const WAIT: &str = "i=0; while kill -0 \"$1\" 2>/dev/null && [ $i -lt 100 ]; \
        do sleep 0.1; i=$((i+1)); done; exec \"$2\"";
    let mut cmd = host_command("/bin/sh");
    cmd.args(["-c", WAIT, "sh", &std::process::id().to_string()])
        .arg(program)
        .process_group(0);
    spawn_detached(cmd)
}

/// Only the Windows installers can replace a running program, and they start
/// the new one too.
#[cfg(not(unix))]
pub(crate) fn relaunch_after_quit(_program: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Opens a URL or file with the system default app. Only for targets Vanitty
/// chose itself; links from terminal output go through [`open_url`] and
/// [`open_path`].
pub fn open(target: &str) -> io::Result<()> {
    if cfg!(target_os = "linux") && !env_fixes().is_empty() {
        let mut last_err = None;
        for cmd in open::commands(target) {
            let mut fixed = host_command(cmd.get_program());
            fixed.args(cmd.get_args());
            match spawn_detached(fixed) {
                Ok(()) => return Ok(()),
                Err(e) => last_err = Some(e),
            }
        }
        return Err(last_err
            .unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no way to open it")));
    }
    open::that_detached(target)
}

/// Opens a file in VS Code or a similar code editor when one is installed,
/// otherwise with the system default app for its type.
pub fn open_in_editor(path: &Path) -> io::Result<()> {
    if open_with_code_editor(path) {
        return Ok(());
    }
    open(&path.to_string_lossy())
}

/// Command-line launchers of VS Code and its relatives, in order of preference.
#[cfg(not(any(target_os = "macos", windows)))]
const EDITORS: &[&str] = &[
    "code",
    "code-insiders",
    "codium",
    "cursor",
    "zed",
    "zeditor",
];

#[cfg(not(any(target_os = "macos", windows)))]
fn open_with_code_editor(path: &Path) -> bool {
    // Search the PATH the user's shell would see, not the AppImage's.
    let path_var = env_fixes()
        .into_iter()
        .find(|(k, _)| k == "PATH")
        .map_or_else(|| std::env::var("PATH").ok(), |(_, v)| v)
        .unwrap_or_default();
    EDITORS.iter().any(|name| {
        std::env::split_paths(&path_var)
            .map(|dir| dir.join(name))
            .find(|bin| bin.is_file())
            .is_some_and(|bin| {
                let mut cmd = host_command(bin);
                cmd.arg(path);
                spawn_detached(cmd).is_ok()
            })
    })
}

/// Bundle ids of VS Code and its relatives. Apps started from Finder don't get
/// the shell's PATH, so `open -b` finds them instead of their CLI.
#[cfg(target_os = "macos")]
const EDITORS: &[&str] = &[
    "com.microsoft.VSCode",
    "com.microsoft.VSCodeInsiders",
    "com.vscodium",
    "com.todesktop.230313mzl4w4u92",
    "dev.zed.Zed",
];

#[cfg(target_os = "macos")]
fn open_with_code_editor(path: &Path) -> bool {
    EDITORS.iter().any(|id| {
        Command::new("open")
            .args(["-b", id])
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

/// Default install locations of VS Code and its relatives.
#[cfg(windows)]
fn open_with_code_editor(path: &Path) -> bool {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let candidates = [
        local
            .as_ref()
            .map(|d| d.join(r"Programs\Microsoft VS Code\Code.exe")),
        program_files
            .as_ref()
            .map(|d| d.join(r"Microsoft VS Code\Code.exe")),
        local
            .as_ref()
            .map(|d| d.join(r"Programs\Microsoft VS Code Insiders\Code - Insiders.exe")),
        local
            .as_ref()
            .map(|d| d.join(r"Programs\VSCodium\VSCodium.exe")),
        program_files
            .as_ref()
            .map(|d| d.join(r"VSCodium\VSCodium.exe")),
        local
            .as_ref()
            .map(|d| d.join(r"Programs\cursor\Cursor.exe")),
        local.as_ref().map(|d| d.join(r"Programs\Zed\Zed.exe")),
    ];
    candidates
        .into_iter()
        .flatten()
        .filter(|exe| exe.is_file())
        .any(|exe| {
            let mut cmd = Command::new(exe);
            cmd.arg(path);
            spawn_detached(cmd).is_ok()
        })
}

/// Whether `url` is of a kind that opens in the browser or mail app.
pub fn is_web_url(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        ["http", "https", "mailto"]
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
    })
}

/// The path of a `file://` URL, taking any host for this one, as `ls
/// --hyperlink` prints its name. None when it isn't a path of this system.
pub fn file_url_path(url: &str) -> Option<PathBuf> {
    let mut url = Url::parse(url).ok().filter(|url| url.scheme() == "file")?;
    url.set_host(Some("localhost")).ok()?;
    url.to_file_path().ok()
}

/// Opens a link clicked in a terminal: web and mail links only.
pub fn open_url(url: &str) -> Result<(), OpenError> {
    if !is_web_url(url) {
        return Err(OpenError::SchemeNotAllowed {
            url: url.to_owned(),
        });
    }
    open(url).map_err(OpenError::Launch)
}

/// Resolves paths printed in a terminal against the shell's directory (else
/// the home directory), with `~` for home. Each comes back absolute if it
/// exists and isn't a system folder, else `None`. Touches the disk, so call
/// it off the UI thread, but never the network: see [`names_server`].
pub fn path_links<S: AsRef<str>>(cwd: Option<&Path>, paths: &[S]) -> Vec<Option<PathBuf>> {
    let home = std::env::home_dir().unwrap_or_default();
    let base = cwd.map_or_else(|| home.clone(), Path::to_path_buf);
    let system = SYSTEM_FOLDERS.get_or_init(system_folders);
    paths
        .iter()
        .map(|p| {
            let path = resolve(&base, &home, p.as_ref())?;
            let real = canonicalize(&path).ok()?;
            (!is_system_folder(&real, system)).then_some(path)
        })
        .collect()
}

static SYSTEM_FOLDERS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();

/// Folders that belong to the OS, like `/`, `/usr` or `C:\Windows`. They show
/// up everywhere in terminal output, so they aren't links. Files and folders
/// inside them still are.
fn system_folders() -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = if cfg!(windows) {
        [
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
        ]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .flat_map(|dir| {
            let system32 = dir.join("System32");
            [dir, system32]
        })
        .chain(std::env::var_os("SystemDrive").map(|drive| PathBuf::from(drive).join("Users")))
        .collect()
    } else {
        [
            "/bin",
            "/boot",
            "/dev",
            "/etc",
            "/home",
            "/lib",
            "/lib32",
            "/lib64",
            "/libx32",
            "/media",
            "/mnt",
            "/opt",
            "/proc",
            "/root",
            "/run",
            "/sbin",
            "/srv",
            "/sys",
            "/tmp",
            "/usr",
            "/usr/bin",
            "/usr/include",
            "/usr/lib",
            "/usr/lib64",
            "/usr/libexec",
            "/usr/local",
            "/usr/local/bin",
            "/usr/local/lib",
            "/usr/sbin",
            "/usr/share",
            "/var",
            "/var/lib",
            "/var/log",
            "/var/tmp",
            "/nix",
            "/nix/store",
            "/snap",
            "/Applications",
            "/Library",
            "/System",
            "/Users",
            "/Volumes",
            "/cores",
            "/private",
            "/private/etc",
            "/private/tmp",
            "/private/var",
            "/opt/homebrew",
        ]
        .iter()
        .map(PathBuf::from)
        .collect()
    };
    // Canonical forms too, so `/etc` matches `/private/etc` on macOS.
    let canonical: Vec<PathBuf> = list.iter().filter_map(|p| canonicalize(p).ok()).collect();
    list.extend(canonical);
    list
}

/// Whether `path` (already canonical) is a drive or filesystem root, or one of
/// `system`. Case-insensitive on Windows and macOS, whose filesystems are.
fn is_system_folder(path: &Path, system: &[PathBuf]) -> bool {
    if path.parent().is_none() {
        return true;
    }
    let fold = |p: &Path| {
        let s = p.to_string_lossy().trim_end_matches(['/', '\\']).to_owned();
        if cfg!(any(windows, target_os = "macos")) {
            s.to_lowercase()
        } else {
            s
        }
    };
    let path = fold(path);
    system.iter().any(|dir| fold(dir) == path)
}

fn resolve(base: &Path, home: &Path, path: &str) -> Option<PathBuf> {
    if path == "~" {
        return Some(home.to_path_buf());
    }
    let (base, path) = match path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
        Some(rest) => (home, rest),
        None => (base, path),
    };
    let refused = cfg!(windows) && names_server(path);
    (!refused).then(|| base.join(path))
}

/// Whether Windows takes `path` for one on another computer (`\\\\host\\share`,
/// with either slash) or for a device. Just looking at one signs in there,
/// which gives the user's password hash away.
fn names_server(path: &str) -> bool {
    let mut chars = path.chars();
    let is_slash = |c: Option<char>| matches!(c, Some('/' | '\\'));
    // `\\??\\` is another way to write `\\\\?\\`.
    is_slash(chars.next()) && matches!(chars.next(), Some('/' | '\\' | '?'))
}

/// What a click on a path in the terminal opens.
#[derive(Debug, PartialEq)]
enum PathTarget {
    /// A file, opened in a code editor.
    Editor(PathBuf),
    /// A folder, opened in the file manager.
    Folder(PathBuf),
}

/// Files only ever go to a code editor and folders to the file manager, so a
/// click can't run anything. The system default app for a file can be an
/// interpreter (a `.sh` with Git Bash or a `.py` on Windows), and opening a
/// bundle folder like `Foo.app` on macOS launches it. Symlinks are resolved
/// first, so a harmless-looking name can't point at a bundle.
fn path_target(path: &Path, bundles_launch: bool) -> io::Result<PathTarget> {
    let path = canonicalize(path)?;
    if std::fs::metadata(&path)?.is_dir() {
        Ok(PathTarget::Folder(safe_folder(&path, bundles_launch)))
    } else {
        Ok(PathTarget::Editor(path))
    }
}

/// `dir`, or on macOS the nearest folder above it that isn't a bundle.
fn safe_folder(dir: &Path, bundles_launch: bool) -> PathBuf {
    let mut dir = dir;
    if bundles_launch {
        while dir.extension().is_some() {
            match dir.parent() {
                Some(parent) => dir = parent,
                None => break,
            }
        }
    }
    dir.to_path_buf()
}

/// Opens a file or folder clicked in a terminal. Files open in a code editor;
/// without one, their folder opens instead. Nothing is ever run.
pub fn open_path(path: &Path) -> Result<(), OpenError> {
    let bundles_launch = cfg!(target_os = "macos");
    let target = path_target(path, bundles_launch).map_err(|source| OpenError::Path {
        path: path.to_path_buf(),
        source,
    })?;
    let folder = match target {
        PathTarget::Folder(dir) => dir,
        PathTarget::Editor(file) => {
            if open_with_code_editor(&file) {
                return Ok(());
            }
            safe_folder(file.parent().unwrap_or(&file), bundles_launch)
        }
    };
    open(&folder.to_string_lossy()).map_err(OpenError::Launch)
}

/// Variables the `AppImage` runtime and its launch scripts set for Vanitty
/// itself. Shells must not inherit them.
const APPIMAGE_VARS: &[&str] = &["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GTK_THEME"];

/// When running as an `AppImage`, the launcher points `LD_LIBRARY_PATH`, `PATH`,
/// `XDG_DATA_DIRS`, the GTK and GIO module paths and more at the bundled
/// libraries. A shell that inherits them makes system programs load those
/// older libraries and fail with symbol lookup errors. Returns the changes
/// that restore the user's own environment: entries under `appdir` are
/// dropped from list variables, and variables left empty are removed.
///
/// Entries under other mounts of the same `AppImage` go too: earlier versions
/// restarted after an update with their own environment, so the new instance
/// can carry the old one's paths.
fn appimage_env(
    appdir: &str,
    vars: impl Iterator<Item = (String, String)>,
) -> Vec<(String, Option<String>)> {
    let appdir = appdir.trim_end_matches('/');
    // The runtime mounts at `<tmp>/.mount_`, then up to six characters of the
    // file name, then six random ones.
    let mount = appdir
        .rsplit_once("/.mount_")
        .filter(|(_, name)| name.len() > 6 && !name.contains('/'))
        .and_then(|_| appdir.get(..appdir.len() - 6));
    let bundled = |p: &str| p.starts_with(appdir) || mount.is_some_and(|m| p.starts_with(m));
    let mut changes = Vec::new();
    for (key, value) in vars {
        if APPIMAGE_VARS.contains(&key.as_str()) {
            changes.push((key, None));
            continue;
        }
        if !value.split(':').any(bundled) {
            continue;
        }
        let kept: Vec<&str> = value
            .split(':')
            .filter(|p| !p.is_empty() && !bundled(p))
            .collect();
        changes.push((key, (!kept.is_empty()).then(|| kept.join(":"))));
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::Scratch;

    #[test]
    fn only_web_and_mail_links_open() {
        for url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ssh://host",
            "vscode://file/x",
            "smb://share",
            "/usr/bin/xterm",
            "",
        ] {
            assert!(
                matches!(open_url(url), Err(OpenError::SchemeNotAllowed { .. })),
                "{url:?}"
            );
        }
    }

    #[test]
    fn resolves_terminal_paths() {
        let base = Path::new("/work/project");
        let home = Path::new("/home/me");
        assert_eq!(
            resolve(base, home, "src/main.rs"),
            Some(PathBuf::from("/work/project/src/main.rs"))
        );
        assert_eq!(
            resolve(base, home, "../other"),
            Some(PathBuf::from("/work/project/../other"))
        );
        assert_eq!(
            resolve(base, home, "/etc/hosts"),
            Some(PathBuf::from("/etc/hosts"))
        );
        assert_eq!(
            resolve(base, home, "~/notes.md"),
            Some(PathBuf::from("/home/me/notes.md"))
        );
        assert_eq!(resolve(base, home, "~"), Some(PathBuf::from("/home/me")));
    }

    #[test]
    fn paths_on_servers_are_told_apart() {
        for path in [
            r"\\host\share",
            "//host/share/x",
            r"/\host\share",
            r"\/host/share",
            r"\\?\UNC\host\share",
            r"\\.\pipe\x",
            r"\??\UNC\host\share",
        ] {
            assert!(names_server(path), "{path}");
        }
        for path in [
            "",
            "/",
            r"\",
            "/usr/bin",
            r"\Windows",
            "a//b",
            r"C:\\x",
            "~//x",
        ] {
            assert!(!names_server(path), "{path}");
        }
        let home = Path::new("/home/me");
        // `~//host/x` would otherwise be `//host/x` once `~/` is cut off.
        for path in ["//host/share", "~///host/share", r"~\\\host\share"] {
            assert_eq!(resolve(home, home, path).is_none(), cfg!(windows), "{path}");
        }
    }

    #[test]
    fn file_urls_become_paths() {
        let path = |url| file_url_path(url).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(path("https://a/b"), None);
        assert_eq!(path("mailto:a@b.c"), None);
        #[cfg(unix)]
        {
            assert_eq!(path("file://host/a%20b/c").as_deref(), Some("/a b/c"));
            assert_eq!(path("file:///x%zz").as_deref(), Some("/x%zz"));
        }
        #[cfg(windows)]
        {
            assert_eq!(path("file:///C:/a%20b/c").as_deref(), Some(r"C:\a b\c"));
            assert_eq!(path("file://host/C:/x").as_deref(), Some(r"C:\x"));
            assert_eq!(path("file://host/share/x"), None);
            assert_eq!(path("file:////host/share/x"), None);
        }
    }

    #[test]
    fn system_folders_are_not_links() {
        let system = [PathBuf::from("/usr"), PathBuf::from("/etc")];
        assert!(is_system_folder(Path::new("/"), &system));
        assert!(is_system_folder(Path::new("/usr"), &system));
        assert!(is_system_folder(Path::new("/usr/"), &system));
        assert!(!is_system_folder(Path::new("/usr/share/doc"), &system));
        assert!(!is_system_folder(Path::new("/etc/hosts"), &system));
        assert!(!is_system_folder(Path::new("/work/project"), &system));
    }

    #[cfg(unix)]
    #[test]
    fn path_links_skip_system_folders() {
        let s = Scratch::new();
        s.file("a.txt");
        let links = path_links(Some(s.path()), &["/", "/usr", "a.txt", "missing.txt"]);
        assert_eq!(links[0], None);
        assert_eq!(links[1], None);
        assert!(links[2].is_some());
        assert_eq!(links[3], None);
    }

    fn vars(list: &[(&str, &str)]) -> impl Iterator<Item = (String, String)> {
        list.iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn files_only_go_to_the_editor() {
        let s = Scratch::new();
        // Scripts, programs and installers would run with their default app.
        for name in [
            "notes.txt",
            "deploy.sh",
            "build",
            "script.py",
            "Setup.exe",
            "run.bat",
            "x.ps1",
            "tool.command",
            "app.desktop",
            "App.AppImage",
            "shortcut.lnk",
        ] {
            let file = s.file(name);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            for bundles_launch in [false, true] {
                assert_eq!(
                    path_target(&file, bundles_launch).unwrap(),
                    PathTarget::Editor(file.clone()),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn folders_go_to_the_file_manager() {
        let s = Scratch::new();
        let plain = s.dir("project");
        assert_eq!(
            path_target(&plain, true).unwrap(),
            PathTarget::Folder(plain)
        );
        let dotted = s.dir("my.project");
        assert_eq!(
            path_target(&dotted, false).unwrap(),
            PathTarget::Folder(dotted.clone())
        );
    }

    #[test]
    fn bundles_are_never_opened() {
        let s = Scratch::new();
        let app = s.dir("Apps/Foo.app");
        let apps = s.path().join("Apps");
        // Opening Foo.app on macOS would launch it; its folder opens instead.
        assert_eq!(
            path_target(&app, true).unwrap(),
            PathTarget::Folder(apps.clone())
        );
        let nested = s.dir("Apps/Foo.app/Contents/Plugins/Bar.plugin");
        assert_eq!(
            path_target(&nested, true).unwrap(),
            PathTarget::Folder(s.path().join("Apps/Foo.app/Contents/Plugins"))
        );
        // A file's fallback folder skips the bundle it sits in.
        let plist = s.file("Apps/Foo.app/Info.plist");
        assert_eq!(safe_folder(plist.parent().unwrap(), true), apps);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_resolved_first() {
        let s = Scratch::new();
        let app = s.dir("Apps/Foo.app");
        let script = s.file("deploy.sh");
        let to_app = s.path().join("notes");
        let to_script = s.path().join("readme");
        std::os::unix::fs::symlink(&app, &to_app).unwrap();
        std::os::unix::fs::symlink(&script, &to_script).unwrap();
        assert_eq!(
            path_target(&to_app, true).unwrap(),
            PathTarget::Folder(s.path().join("Apps"))
        );
        assert_eq!(
            path_target(&to_script, true).unwrap(),
            PathTarget::Editor(script)
        );
    }

    #[test]
    fn missing_paths_fail() {
        let s = Scratch::new();
        assert!(path_target(&s.path().join("nope.txt"), false).is_err());
    }

    #[test]
    fn strips_appimage_paths() {
        let app = "/tmp/.mount_VanittXYZ";
        let changes = appimage_env(
            app,
            vars(&[
                (
                    "LD_LIBRARY_PATH",
                    "/tmp/.mount_VanittXYZ/usr/lib/:/tmp/.mount_VanittXYZ/lib/:",
                ),
                (
                    "PATH",
                    "/tmp/.mount_VanittXYZ/usr/bin/:/usr/local/bin:/usr/bin",
                ),
                (
                    "XDG_DATA_DIRS",
                    "/tmp/.mount_VanittXYZ/usr/share:/usr/share:/usr/local/share",
                ),
                (
                    "GIO_MODULE_DIR",
                    "/tmp/.mount_VanittXYZ//usr/lib/gio/modules",
                ),
                ("APPDIR", app),
                ("GTK_THEME", "Adwaita:dark"),
                ("HOME", "/home/stas"),
            ]),
        );
        let get = |k: &str| {
            changes
                .iter()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(get("LD_LIBRARY_PATH"), Some(None));
        assert_eq!(get("PATH"), Some(Some("/usr/local/bin:/usr/bin".into())));
        assert_eq!(
            get("XDG_DATA_DIRS"),
            Some(Some("/usr/share:/usr/local/share".into()))
        );
        assert_eq!(get("GIO_MODULE_DIR"), Some(None));
        assert_eq!(get("APPDIR"), Some(None));
        assert_eq!(get("GTK_THEME"), Some(None));
        assert_eq!(get("HOME"), None);
    }

    #[test]
    fn strips_paths_of_earlier_mounts() {
        let changes = appimage_env(
            "/tmp/.mount_VanittNEW123",
            vars(&[
                (
                    "LD_LIBRARY_PATH",
                    "/tmp/.mount_VanittNEW123/usr/lib/:/tmp/.mount_VanittOLD456/usr/lib/:",
                ),
                (
                    "XDG_DATA_DIRS",
                    "/tmp/.mount_VanittOLD456/usr/share:/tmp/.mount_OtherA1b2c3/share:/usr/share",
                ),
            ]),
        );
        assert_eq!(
            changes,
            vec![
                ("LD_LIBRARY_PATH".into(), None),
                (
                    "XDG_DATA_DIRS".into(),
                    Some("/tmp/.mount_OtherA1b2c3/share:/usr/share".into())
                ),
            ]
        );
    }
}
