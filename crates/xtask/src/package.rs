//! Builds this system's installers, named like in every earlier release: the
//! install scripts and the updater find them by name.

use std::path::Path;
use std::process::Command;

use anyhow::{Context as _, Result, ensure};

use crate::version::root;
use crate::{appimage, conpty, manifest};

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

/// Builds the program where cargo-packager looks for it.
fn build(profile: &str) -> Result<()> {
    let build = [
        "build",
        "--profile",
        profile,
        "--locked",
        "--package",
        "vanitty",
    ];
    if !cfg!(target_os = "macos") {
        return exec("cargo", &build);
    }
    for triple in MAC_TARGETS {
        exec("cargo", &[&build[..], &["--target", triple]].concat())?;
    }
    std::fs::create_dir_all(root().join("target").join(UNIVERSAL).join(profile))?;
    let program = |target: &str| format!("target/{target}/{profile}/vanitty");
    let mut args = vec!["-create".into(), "-output".into(), program(UNIVERSAL)];
    args.extend(MAC_TARGETS.map(program));
    exec("lipo", &args.iter().map(String::as_str).collect::<Vec<_>>())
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

fn packager(profile: &str, formats: &str, more: &[&str]) -> Result<()> {
    let args = [
        "packager",
        // Without it, failures don't say what went wrong.
        "--verbose",
        "--profile",
        profile,
        "--packages",
        "vanitty",
        "--out-dir",
        OUT,
        "--formats",
        formats,
    ];
    exec("cargo", &[&args[..], more].concat())
}

fn package_mac(profile: &str) -> Result<()> {
    packager(profile, "app,dmg", &["--target", UNIVERSAL])?;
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

fn package_linux(profile: &str) -> Result<()> {
    appimage::fetch_packager_tools()?;
    packager(profile, "deb,appimage", &[])?;
    let app_dir = format!("{OUT}/.cargo-packager/appimage/vanitty.AppDir");
    let app_image = format!("{OUT}/{}", manifest::APP_IMAGE.file_name(VERSION));
    appimage::pack(&app_dir, &app_image)?;
    exec(
        "cargo",
        &[
            "generate-rpm",
            "--package",
            "crates/app",
            "--profile",
            profile,
            "--output",
            &format!("{OUT}/"),
        ],
    )
}

/// Packages the program built with a Cargo profile, such as `release`.
pub fn run(profile: &str) -> Result<()> {
    let out = root().join(OUT);
    // Leftovers of another version would end up in the release.
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    std::fs::create_dir_all(&out)?;
    build(profile)?;
    if cfg!(target_os = "macos") {
        package_mac(profile)?;
    } else if cfg!(windows) {
        // The installers take it from next to the program.
        conpty::install(&Path::new("target").join(profile))?;
        packager(profile, "nsis,wix", &[])?;
    } else {
        package_linux(profile)?;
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
