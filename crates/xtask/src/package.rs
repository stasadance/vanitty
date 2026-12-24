//! Builds this system's installers, named like in every earlier release: the
//! install scripts and the updater find them by name.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, ensure};

use crate::version::root;
use crate::{appimage, manifest};

/// Where the installers go, from the repository's root.
const OUT: &str = "target/packages";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNIVERSAL: &str = "universal-apple-darwin";
const MAC_TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];

pub(crate) fn exec(program: &str, args: &[&str]) -> Result<()> {
    println!("> {program} {}", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(root())
        // cargo-packager keeps its tools here on Linux.
        .env("XDG_CACHE_HOME", root().join(appimage::PACKAGER_CACHE))
        .status()
        .with_context(|| format!("running {program}"))?;
    ensure!(status.success(), "{program} failed ({status})");
    Ok(())
}

/// Builds the program, and returns the folder it's in.
fn build() -> Result<PathBuf> {
    const BUILD: [&str; 5] = ["build", "--release", "--locked", "--package", "vanitty"];
    let target = root().join("target");
    if !cfg!(target_os = "macos") {
        exec("cargo", &BUILD)?;
        return Ok(target.join("release"));
    }
    for triple in MAC_TARGETS {
        exec("cargo", &[&BUILD[..], &["--target", triple]].concat())?;
    }
    let out = target.join(UNIVERSAL).join("release");
    std::fs::create_dir_all(&out)?;
    exec(
        "lipo",
        &[
            "-create",
            "-output",
            "target/universal-apple-darwin/release/vanitty",
            "target/aarch64-apple-darwin/release/vanitty",
            "target/x86_64-apple-darwin/release/vanitty",
        ],
    )?;
    Ok(out)
}

/// The release name of an installer cargo-packager or cargo-generate-rpm made,
/// or None for other files. They name some after the program, in lower case.
fn release_name(made: &str) -> Option<String> {
    let rest = made
        .strip_prefix("vanitty")
        .or_else(|| made.strip_prefix("Vanitty"))?;
    [
        "_amd64.deb",
        ".x86_64.rpm",
        "-setup.exe",
        "_en-US.msi",
        "_universal.dmg",
    ]
    .iter()
    .any(|end| rest.ends_with(end))
    .then(|| format!("Vanitty{rest}"))
}

/// Leaves only the installers in `out`, under their release names.
fn tidy(out: &Path) -> Result<()> {
    for entry in std::fs::read_dir(out)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if manifest::PACKAGES
            .iter()
            .any(|p| p.file_name(VERSION) == name)
        {
            // Already right.
        } else if let Some(name) = release_name(name) {
            std::fs::rename(&path, out.join(name))?;
        } else if path.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn packager(built: &Path, formats: &str, more: &[&str]) -> Result<()> {
    let binaries = built.to_string_lossy();
    let args = [
        "packager",
        "--release",
        "--packages",
        "vanitty",
        "--binaries-dir",
        &binaries,
        "--out-dir",
        OUT,
        "--formats",
        formats,
    ];
    exec("cargo", &[&args[..], more].concat())
}

fn package_mac(built: &Path) -> Result<()> {
    packager(built, "app,dmg", &["--target", UNIVERSAL])?;
    // What the updater installs. `--no-mac-metadata` keeps `._` files out.
    let archive = format!("{OUT}/{}", manifest::MAC_APP.file_name(VERSION));
    exec(
        "tar",
        &[
            "--no-mac-metadata",
            "-czf",
            &archive,
            "-C",
            OUT,
            "Vanitty.app",
        ],
    )
}

fn package_linux(built: &Path) -> Result<()> {
    appimage::fetch_packager_tools()?;
    packager(built, "deb,appimage", &[])?;
    let app_dir = format!("{OUT}/.cargo-packager/appimage/vanitty.AppDir");
    let app_image = format!("{OUT}/{}", manifest::APP_IMAGE.file_name(VERSION));
    appimage::pack(&app_dir, &app_image)?;
    exec(
        "cargo",
        &[
            "generate-rpm",
            "--package",
            "crates/app",
            "--output",
            &format!("{OUT}/"),
        ],
    )
}

pub fn run() -> Result<()> {
    let out = root().join(OUT);
    // Leftovers of another version would end up in the release.
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    std::fs::create_dir_all(&out)?;
    let built = build()?;
    if cfg!(target_os = "macos") {
        package_mac(&built)?;
    } else if cfg!(windows) {
        packager(&built, "nsis,wix", &[])?;
    } else {
        package_linux(&built)?;
    }
    tidy(&out)?;
    for entry in std::fs::read_dir(&out)? {
        println!("Made {}", entry?.path().display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_the_updater() {
        let known: Vec<_> = manifest::PACKAGES
            .iter()
            .map(|p| p.file_name("26.12.4"))
            .collect();
        for made in [
            "vanitty_26.12.4_amd64.deb",
            "vanitty-26.12.4-1.x86_64.rpm",
            "vanitty_26.12.4_x64-setup.exe",
            "vanitty_26.12.4_x64_en-US.msi",
        ] {
            assert!(known.contains(&release_name(made).unwrap()), "{made}");
        }
        assert_eq!(
            release_name("Vanitty_26.12.4_universal.dmg"),
            Some(manifest::disk_image("26.12.4"))
        );
        for other in ["vanitty", "vanitty_26.12.4_x86_64.AppImage", "Vanitty.app"] {
            assert_eq!(release_name(other), None);
        }
    }
}
