//! Builds this system's installers, named like in every earlier release: the
//! install scripts and the updater find them by name.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, ensure};

use crate::version::root;

const UNIVERSAL: &str = "universal-apple-darwin";
const MAC_TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];

fn exec(program: &str, args: &[&str]) -> Result<()> {
    println!("> {program} {}", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(root())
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

/// The release name of a file cargo-packager made, or None for other files.
fn release_name(made: &str) -> Option<String> {
    let rest = made
        .strip_prefix("vanitty_")
        .or_else(|| made.strip_prefix("Vanitty_"))?;
    let rest = rest.replace("_x86_64.AppImage", "_amd64.AppImage");
    let wanted = [
        ".AppImage",
        ".deb",
        "-setup.exe",
        "_en-US.msi",
        "_universal.dmg",
    ];
    wanted
        .iter()
        .any(|end| rest.ends_with(end))
        .then(|| format!("Vanitty_{rest}"))
}

/// Moves the installers cargo-packager left among the build files to `out`.
fn collect(built: &Path, out: &Path) -> Result<()> {
    for entry in std::fs::read_dir(built)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if let Some(name) = release_name(name) {
            std::fs::rename(&path, out.join(name))?;
        }
    }
    Ok(())
}

pub fn run() -> Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let out = root().join("target/packages");
    // Leftovers of another version would end up in the release.
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    std::fs::create_dir_all(&out)?;
    let built = build()?;

    let mut packager = vec![
        "packager",
        "--release",
        "--packages",
        "vanitty",
        "--formats",
    ];
    if cfg!(target_os = "macos") {
        packager.extend(["app,dmg", "--target", UNIVERSAL]);
    } else if cfg!(windows) {
        packager.push("nsis,wix");
    } else {
        packager.push("deb,appimage");
    }
    exec("cargo", &packager)?;
    collect(&built, &out)?;

    if cfg!(target_os = "macos") {
        // What the updater installs. `--no-mac-metadata` keeps `._` files out.
        let archive = format!("target/packages/Vanitty_{version}_universal.app.tar.gz");
        let folder = built.to_string_lossy();
        exec(
            "tar",
            &[
                "--no-mac-metadata",
                "-czf",
                &archive,
                "-C",
                &folder,
                "Vanitty.app",
            ],
        )?;
    } else if cfg!(target_os = "linux") {
        exec(
            "cargo",
            &[
                "generate-rpm",
                "--package",
                "crates/app",
                "--output",
                "target/packages",
            ],
        )?;
        let arch = std::env::consts::ARCH;
        std::fs::rename(
            out.join(format!("vanitty-{version}-1.{arch}.rpm")),
            out.join(format!("Vanitty-{version}-1.{arch}.rpm")),
        )?;
    }
    for entry in std::fs::read_dir(&out)? {
        println!("Made {}", entry?.path().display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest;

    #[test]
    fn names_match_the_updater() {
        let known: Vec<_> = manifest::PACKAGES
            .iter()
            .map(|p| p.file_name("26.12.4"))
            .collect();
        for made in [
            "vanitty_26.12.4_amd64.deb",
            "vanitty_26.12.4_x86_64.AppImage",
            "vanitty_26.12.4_x64-setup.exe",
            "vanitty_26.12.4_x64_en-US.msi",
        ] {
            assert!(known.contains(&release_name(made).unwrap()), "{made}");
        }
        assert_eq!(
            release_name("Vanitty_26.12.4_universal.dmg").as_deref(),
            Some("Vanitty_26.12.4_universal.dmg")
        );
        for other in ["vanitty", "vanitty.exe", "vanitty.pdb", "vanitty_term.d"] {
            assert_eq!(release_name(other), None);
        }
    }
}
