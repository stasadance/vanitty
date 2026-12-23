//! `latest.json`, which installed versions read to find updates. Versions
//! built on Tauri read it too, so names and fields can't change.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context as _, Result};
use serde::Serialize;

/// An installer the updater can use.
pub struct Package {
    before_version: &'static str,
    after_version: &'static str,
    /// Its keys in `latest.json`. Tauri looks for `os-arch-installer`, then
    /// `os-arch`.
    targets: &'static [&'static str],
}

impl Package {
    pub fn file_name(&self, version: &str) -> String {
        format!("{}{version}{}", self.before_version, self.after_version)
    }
}

pub const APP_IMAGE: Package = Package {
    before_version: "Vanitty_",
    after_version: "_amd64.AppImage",
    targets: &["linux-x86_64", "linux-x86_64-appimage"],
};

pub const MAC_APP: Package = Package {
    before_version: "Vanitty_",
    after_version: "_universal.app.tar.gz",
    targets: &[
        "darwin-aarch64",
        "darwin-x86_64",
        "darwin-universal",
        "darwin-aarch64-app",
        "darwin-x86_64-app",
        "darwin-universal-app",
    ],
};

/// The macOS disk image, which install.sh downloads.
pub fn disk_image(version: &str) -> String {
    format!("Vanitty_{version}_universal.dmg")
}

/// Every package of a release that installs updates. The disk image isn't one.
pub const PACKAGES: &[Package] = &[
    APP_IMAGE,
    Package {
        before_version: "Vanitty_",
        after_version: "_amd64.deb",
        targets: &["linux-x86_64-deb"],
    },
    Package {
        before_version: "Vanitty-",
        after_version: "-1.x86_64.rpm",
        targets: &["linux-x86_64-rpm"],
    },
    Package {
        before_version: "Vanitty_",
        after_version: "_x64-setup.exe",
        targets: &["windows-x86_64", "windows-x86_64-nsis"],
    },
    Package {
        before_version: "Vanitty_",
        after_version: "_x64_en-US.msi",
        targets: &["windows-x86_64-msi"],
    },
    MAC_APP,
];

#[derive(Serialize)]
struct Manifest<'a> {
    version: &'a str,
    notes: &'a str,
    pub_date: &'a str,
    platforms: BTreeMap<&'a str, Platform>,
}

#[derive(Serialize, Clone)]
struct Platform {
    signature: String,
    url: String,
}

/// Writes `latest.json` into `folder` from the `.sig` files there. `base_url`
/// is where the files will be downloaded from, `date` an RFC 3339 time.
pub fn write(folder: &Path, version: &str, base_url: &str, date: &str) -> Result<()> {
    let mut platforms = BTreeMap::new();
    for package in PACKAGES {
        let name = package.file_name(version);
        let signature = folder.join(format!("{name}.sig"));
        let platform = Platform {
            signature: std::fs::read_to_string(&signature)
                .with_context(|| format!("reading {}", signature.display()))?,
            url: format!("{}/{name}", base_url.trim_end_matches('/')),
        };
        platforms.extend(package.targets.iter().map(|&t| (t, platform.clone())));
    }
    let manifest = Manifest {
        version,
        notes: "See the assets below to download and install Vanitty.",
        pub_date: date,
        platforms,
    };
    let path = folder.join("latest.json");
    std::fs::write(&path, serde_json::to_string_pretty(&manifest)?)?;
    println!("Wrote {}", path.display());
    Ok(())
}
