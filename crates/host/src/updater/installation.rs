//! How this copy of Vanitty was installed, and installing over it. Everything
//! compiles on every OS so it can be tested on any of them.

use std::ffi::OsString;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use semver::Version;

use crate::fsutil::is_writable_dir;

/// The program and package name on Linux.
const NAME: &str = "vanitty";

/// An installed release package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installation {
    /// The macOS app bundle, by its path.
    App(PathBuf),
    AppImage(PathBuf),
    /// Linux packages, by the path of the program.
    Deb(PathBuf),
    Rpm(PathBuf),
    /// The Windows setup `.exe`.
    Nsis,
    Msi,
}

impl Installation {
    /// None when no release package installed the running program.
    pub(super) fn detect() -> Option<Self> {
        let exe = std::env::current_exe().ok()?;
        if cfg!(target_os = "macos") {
            mac_app(&exe)
        } else if cfg!(windows) {
            windows_installer(exe.parent()?)
        } else {
            app_image(
                &exe,
                std::env::var_os("APPIMAGE"),
                std::env::var_os("APPDIR"),
            )
            .or_else(|| linux_package(&exe))
        }
    }

    /// The package's name in `latest.json`.
    pub(super) fn target(&self) -> String {
        let (os, kind) = match self {
            Self::App(_) => ("darwin", "app"),
            Self::AppImage(_) => ("linux", "appimage"),
            Self::Deb(_) => ("linux", "deb"),
            Self::Rpm(_) => ("linux", "rpm"),
            Self::Nsis => ("windows", "nsis"),
            Self::Msi => ("windows", "msi"),
        };
        format!("{os}-{}-{kind}", std::env::consts::ARCH)
    }

    /// Whether `package` starts like the kind this installation needs.
    pub(super) fn accepts(&self, package: &[u8]) -> bool {
        package.starts_with(match self {
            Self::App(_) => b"\x1f\x8b",
            Self::AppImage(_) => b"\x7fELF",
            Self::Deb(_) => b"!<arch>\ndebian",
            Self::Rpm(_) => b"\xed\xab\xee\xdb",
            Self::Nsis => b"MZ",
            Self::Msi => b"\xd0\xcf\x11\xe0",
        })
    }

    /// Can an update install without a password or a window?
    pub(super) fn installs_silently(&self) -> bool {
        match self {
            #[cfg(target_os = "macos")]
            Self::App(app) => super::bundle::is_writable(app),
            Self::AppImage(file) => file.parent().is_some_and(is_writable_dir),
            _ => false,
        }
    }

    pub(super) fn install(&self, package: &[u8], version: &Version) -> io::Result<()> {
        match self {
            #[cfg(target_os = "macos")]
            Self::App(app) => super::bundle::install(package, app),
            #[cfg(not(target_os = "macos"))]
            Self::App(_) => Err(io::ErrorKind::Unsupported.into()),
            Self::AppImage(file) => replace_file(file, package),
            Self::Deb(_) => install_linux_package(package, "deb", deb_command),
            Self::Rpm(_) => install_linux_package(package, "rpm", rpm_command),
            Self::Nsis | Self::Msi => self.start_windows_installer(package, version),
        }
    }

    /// The program to start after an update. None for the Windows installers,
    /// which start it themselves.
    pub(super) fn program(&self) -> Option<PathBuf> {
        match self {
            Self::App(app) => Some(app.join("Contents/MacOS").join(NAME)),
            Self::AppImage(program) | Self::Deb(program) | Self::Rpm(program) => {
                Some(program.clone())
            }
            Self::Nsis | Self::Msi => None,
        }
    }

    fn start_windows_installer(&self, package: &[u8], version: &Version) -> io::Result<()> {
        let extension = if *self == Self::Msi { "msi" } else { "exe" };
        // Left behind on purpose: the installer runs from it after Vanitty quits.
        let dir = tempfile::Builder::new()
            .prefix("vanitty-update-")
            .tempdir()?
            .keep();
        let file = dir.join(format!("Vanitty-{version}-setup.{extension}"));
        std::fs::write(&file, package)?;
        let (program, args) = self.windows_command(&file);
        Command::new(program).args(args).spawn().map(drop)
    }

    /// The installer command line: show only progress, and start Vanitty when
    /// done. packaging/windows handles these switches.
    fn windows_command(&self, file: &Path) -> (PathBuf, Vec<OsString>) {
        if *self != Self::Msi {
            let args = ["/P", "/UPDATE", "/R"].map(OsString::from);
            return (file.to_path_buf(), args.into());
        }
        let msiexec = std::env::var_os("SystemRoot").map_or_else(
            || PathBuf::from("msiexec.exe"),
            |root| PathBuf::from(root).join("System32").join("msiexec.exe"),
        );
        let args = vec![
            "/i".into(),
            file.as_os_str().to_owned(),
            "/passive".into(),
            "/promptrestart".into(),
            "AUTOLAUNCHAPP=True".into(),
        ];
        (msiexec, args)
    }
}

/// The bundle around `<bundle>.app/Contents/MacOS/vanitty`.
fn mac_app(exe: &Path) -> Option<Installation> {
    let contents = exe.parent().filter(|dir| dir.ends_with("Contents/MacOS"))?;
    let app = contents.ancestors().nth(2)?;
    (app.extension()? == "app").then(|| Installation::App(app.to_path_buf()))
}

/// The installers leave an uninstaller of their own kind next to the program.
fn windows_installer(dir: &Path) -> Option<Installation> {
    if dir.join("uninstall.exe").is_file() {
        Some(Installation::Nsis)
    } else {
        dir.join("Uninstall Vanitty.lnk")
            .is_file()
            .then_some(Installation::Msi)
    }
}

/// The variables alone don't count: a program started from another `AppImage`
/// inherits them.
fn app_image(exe: &Path, file: Option<OsString>, mount: Option<OsString>) -> Option<Installation> {
    let mount = mount.filter(|dir| !dir.is_empty())?;
    exe.starts_with(mount)
        .then_some(Installation::AppImage(PathBuf::from(file?)))
}

fn linux_package(exe: &Path) -> Option<Installation> {
    let owns = |program: &str, args: &[&str]| {
        Command::new(program)
            .args(args)
            .arg(exe)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .and_then(|out| String::from_utf8(out.stdout).ok())
    };
    if owns("dpkg-query", &["--search"]).is_some_and(|out| owned_by_deb(&out)) {
        Some(Installation::Deb(exe.to_path_buf()))
    } else if owns("rpm", &["-qf", "--queryformat", "%{NAME}"]).is_some_and(|out| out == NAME) {
        Some(Installation::Rpm(exe.to_path_buf()))
    } else {
        None
    }
}

/// `dpkg-query --search` prints `package: path`, or `package:arch: path`.
fn owned_by_deb(output: &str) -> bool {
    output
        .lines()
        .any(|line| line.split(':').next() == Some(NAME))
}

/// Replaces `file`, keeping its permissions. The running `AppImage` keeps the
/// old one mounted, and a crash midway leaves it in place.
fn replace_file(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = file.parent().ok_or(io::ErrorKind::NotFound)?;
    let permissions = std::fs::metadata(file)?.permissions();
    let mut new = tempfile::Builder::new()
        .prefix(".vanitty-update-")
        .tempfile_in(dir)?;
    new.write_all(bytes)?;
    new.as_file().set_permissions(permissions)?;
    new.as_file().sync_all()?;
    new.persist(file).map(drop).map_err(|e| e.error)
}

/// apt also installs what a new version depends on, which dpkg doesn't.
fn deb_command(has_apt: bool) -> &'static [&'static str] {
    if has_apt {
        &["/usr/bin/apt-get", "install", "-y"]
    } else {
        &["/usr/bin/dpkg", "-i"]
    }
}

fn rpm_command(_: bool) -> &'static [&'static str] {
    &["/usr/bin/rpm", "-U"]
}

/// Installs a package as root. Polkit asks for the password.
fn install_linux_package(
    package: &[u8],
    extension: &str,
    command: fn(has_apt: bool) -> &'static [&'static str],
) -> io::Result<()> {
    let dir = tempfile::Builder::new()
        .prefix("vanitty-update-")
        .tempdir()?;
    let file = dir.path().join(format!("vanitty.{extension}"));
    std::fs::write(&file, package)?;
    let status = Command::new("pkexec")
        .args(command(Path::new("/usr/bin/apt-get").is_file()))
        .arg(&file)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "The package manager failed ({status})."
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::Scratch;

    #[test]
    fn finds_mac_bundles() {
        assert_eq!(
            mac_app(Path::new(
                "/Applications/Vanitty.app/Contents/MacOS/vanitty"
            )),
            Some(Installation::App("/Applications/Vanitty.app".into()))
        );
        assert_eq!(mac_app(Path::new("/Users/me/.cargo/bin/vanitty")), None);
        assert_eq!(mac_app(Path::new("/x/Contents/MacOS/vanitty")), None);
    }

    #[test]
    fn finds_windows_installers() {
        let s = Scratch::new("installers");
        assert_eq!(windows_installer(s.path()), None);
        s.file("Uninstall Vanitty.lnk");
        assert_eq!(windows_installer(s.path()), Some(Installation::Msi));
        s.file("uninstall.exe");
        assert_eq!(windows_installer(s.path()), Some(Installation::Nsis));
    }

    #[test]
    fn finds_app_images_by_their_own_mount() {
        let file = Some(OsString::from("/home/me/Vanitty.AppImage"));
        let mount = Some(OsString::from("/tmp/.mount_VanABC"));
        let inside = Path::new("/tmp/.mount_VanABC/usr/bin/vanitty");
        assert_eq!(
            app_image(inside, file.clone(), mount.clone()),
            Some(Installation::AppImage("/home/me/Vanitty.AppImage".into()))
        );
        let other = Path::new("/usr/bin/vanitty");
        assert_eq!(app_image(other, file.clone(), mount), None);
        assert_eq!(app_image(other, file, Some(OsString::new())), None);
        assert_eq!(app_image(inside, None, None), None);
    }

    #[test]
    fn reads_dpkg_output() {
        assert!(owned_by_deb("vanitty: /usr/bin/vanitty\n"));
        assert!(owned_by_deb("vanitty:amd64: /usr/bin/vanitty\n"));
        assert!(!owned_by_deb("vanitty-git: /usr/bin/vanitty\n"));
        assert!(!owned_by_deb(""));
    }

    #[test]
    fn replaces_files_with_their_permissions() {
        let s = Scratch::new("replace");
        let file = s.file("Vanitty.AppImage");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let before = std::fs::metadata(&file).unwrap().permissions();
        replace_file(&file, b"\x7fELF new").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"\x7fELF new");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions(), before);
        assert_eq!(std::fs::read_dir(s.path()).unwrap().count(), 1);
        assert!(replace_file(&s.path().join("gone"), b"").is_err());
    }

    #[test]
    fn windows_installers_get_their_switches() {
        let file = Path::new("setup");
        let (program, args) = Installation::Nsis.windows_command(file);
        assert_eq!(program, file);
        assert_eq!(args, ["/P", "/UPDATE", "/R"]);
        let (program, args) = Installation::Msi.windows_command(file);
        assert!(program.ends_with("msiexec.exe"));
        assert_eq!(args[..2], ["/i", "setup"]);
        assert_eq!(args[4], "AUTOLAUNCHAPP=True");
    }
}
