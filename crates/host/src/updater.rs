//! Updates from GitHub releases. [`Updater::check`] downloads a newer version
//! and checks its signature; nothing changes until [`Update::install`] or
//! [`Update::install_on_quit`]. All of it blocks, so call it off the UI thread.
//!
//! `latest.json`, the signatures and the package formats are the ones Tauri's
//! updater reads, so Vanitty versions built on Tauri update into this one.

#[cfg(any(target_os = "macos", all(test, unix)))]
mod bundle;
mod installation;
pub mod signature;

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::time::Duration;

use semver::Version;
use serde::Deserialize;
use ureq::tls::{RootCerts, TlsConfig};

pub use installation::Installation;
#[cfg(unix)]
pub(crate) use installation::running_app_image;

use crate::host::relaunch_after_quit;

const MANIFEST_URL: &str =
    "https://github.com/stasadance/vanitty/releases/latest/download/latest.json";
/// Far above any release, so a broken server can't fill the memory.
const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

#[derive(Debug)]
pub enum UpdateError {
    /// The manifest or package couldn't be fetched.
    Download(ureq::Error),
    /// `latest.json` holds something unexpected.
    Manifest(String),
    /// The package isn't signed by Vanitty's release key for this version.
    Signature(String),
    /// The package isn't the kind this installation needs.
    WrongFormat,
    Install(io::Error),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Download(e) => write!(f, "Couldn't download the update: {e}"),
            Self::Manifest(e) => write!(f, "The update information is broken: {e}"),
            Self::Signature(e) => write!(f, "The update's signature is not valid: {e}"),
            Self::WrongFormat => f.write_str("The update is not a package for this installation."),
            Self::Install(e) => write!(f, "Couldn't install the update: {e}"),
        }
    }
}

impl std::error::Error for UpdateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Download(e) => Some(e),
            Self::Install(e) => Some(e),
            Self::Manifest(_) | Self::Signature(_) | Self::WrongFormat => None,
        }
    }
}

impl From<ureq::Error> for UpdateError {
    fn from(e: ureq::Error) -> Self {
        Self::Download(e)
    }
}

/// `latest.json` of a release.
#[derive(Deserialize)]
struct Manifest {
    version: String,
    platforms: HashMap<String, Package>,
}

#[derive(Deserialize)]
struct Package {
    /// The base64 of a minisign `.sig` file.
    signature: String,
    url: String,
}

/// Reads `26.12.4` or `v26.12.4`.
fn parse_version(version: &str) -> Result<Version, semver::Error> {
    Version::parse(version.strip_prefix('v').unwrap_or(version))
}

/// Finds updates for the running Vanitty.
#[derive(Debug, Clone)]
pub struct Updater {
    manifest_url: String,
    public_key: String,
    current: Version,
    installation: Installation,
    https_only: bool,
}

impl Updater {
    /// None when this copy can't update itself: debug builds, `cargo install`
    /// and distribution packages such as the Arch one.
    pub fn new() -> Option<Self> {
        if cfg!(debug_assertions) {
            return None;
        }
        Some(Self {
            manifest_url: MANIFEST_URL.into(),
            public_key: signature::PUBLIC_KEY.into(),
            current: Version::parse(env!("CARGO_PKG_VERSION")).ok()?,
            installation: Installation::detect()?,
            https_only: true,
        })
    }

    /// Downloads and verifies the latest release if it's newer than this one.
    pub fn check(&self) -> Result<Option<Update>, UpdateError> {
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(self.https_only)
            .user_agent(concat!("vanitty/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_mins(30)))
            .build()
            .into();
        let manifest: Manifest = agent
            .get(&self.manifest_url)
            .call()?
            .body_mut()
            .read_json()?;
        let Some((version, package)) = self.pick(&manifest)? else {
            return Ok(None);
        };
        let bytes = agent
            .get(&package.url)
            .header("Accept", "application/octet-stream")
            .call()?
            .body_mut()
            .with_config()
            .limit(MAX_PACKAGE)
            .read_to_vec()?;
        signature::verify(&bytes, &package.signature, &self.public_key, &version)?;
        if !self.installation.accepts(&bytes) {
            return Err(UpdateError::WrongFormat);
        }
        Ok(Some(Update {
            version,
            bytes,
            installation: self.installation.clone(),
        }))
    }

    /// The version and package to update to. None unless it's newer, so an old
    /// manifest can't bring back an old version.
    fn pick<'a>(
        &self,
        manifest: &'a Manifest,
    ) -> Result<Option<(Version, &'a Package)>, UpdateError> {
        let version = parse_version(&manifest.version)
            .map_err(|e| UpdateError::Manifest(format!("version {:?}: {e}", manifest.version)))?;
        if version <= self.current {
            return Ok(None);
        }
        let target = self.installation.target();
        let package = manifest
            .platforms
            .get(&target)
            .ok_or_else(|| UpdateError::Manifest(format!("no package for {target}")))?;
        Ok(Some((version, package)))
    }
}

/// A downloaded and verified newer version.
pub struct Update {
    version: Version,
    bytes: Vec<u8>,
    installation: Installation,
}

impl Update {
    /// Such as `26.12.4`.
    pub fn version(&self) -> String {
        self.version.to_string()
    }

    /// Installs the update and has the new version start once Vanitty quits,
    /// so quit right after this returns. On Windows the installer does the
    /// work and would close Vanitty itself.
    pub fn install(&self) -> Result<(), UpdateError> {
        self.installation
            .install(&self.bytes, &self.version)
            .and_then(|()| match self.installation.program() {
                Some(program) => relaunch_after_quit(&program),
                None => Ok(()),
            })
            .map_err(UpdateError::Install)
    }

    /// Installs the update while Vanitty quits, where that needs no password
    /// or window (macOS and `AppImage`). Otherwise does nothing: the next
    /// start finds the update again.
    pub fn install_on_quit(&self) -> Result<(), UpdateError> {
        if !self.installation.installs_silently() {
            return Ok(());
        }
        self.installation
            .install(&self.bytes, &self.version)
            .map_err(UpdateError::Install)
    }
}

#[cfg(test)]
mod tests;
