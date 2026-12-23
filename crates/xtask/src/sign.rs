//! Signs installers the way `tauri signer` does, so Vanitty versions built on
//! Tauri accept them too.

use std::io::Cursor;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, ensure};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use minisign::{SecretKey, SecretKeyBox};
use vanitty_host::updater::signature;

use crate::manifest;

/// The release key: the base64 of a minisign key file, and its password. The
/// variables keep Tauri's names, which the repository's secrets have.
pub fn key_from_env() -> Result<SecretKey> {
    let key = std::env::var("TAURI_SIGNING_PRIVATE_KEY")
        .context("TAURI_SIGNING_PRIVATE_KEY is not set")?;
    let password = std::env::var("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").unwrap_or_default();
    let text = String::from_utf8(STANDARD.decode(key.trim())?)?;
    SecretKeyBox::from_string(&text)?
        .into_secret_key(Some(password))
        .context("the signing key's password is wrong")
}

/// The `.sig` text for `data`: the base64 of a minisign signature whose signed
/// comment names the file and version.
pub fn signature_of(data: &[u8], file: &str, version: &str, key: &SecretKey) -> Result<String> {
    let time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let signed = minisign::sign(
        None,
        key,
        Cursor::new(data),
        Some(&format!("timestamp:{time}\tfile:{file}\tversion:{version}")),
        Some("signature from vanitty release key"),
    )?;
    Ok(STANDARD.encode(signed.into_string()))
}

/// Writes a `.sig` next to every package the updater installs, and checks each
/// against the public key built into the app.
pub fn sign_folder(folder: &Path, version: &str, key: &SecretKey) -> Result<()> {
    let number = semver::Version::parse(version)?;
    let disk_image = manifest::disk_image(version);
    ensure!(
        folder.join(&disk_image).is_file(),
        "{disk_image} is missing"
    );
    for package in manifest::PACKAGES {
        let name = package.file_name(version);
        let path = folder.join(&name);
        let data = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        let text = signature_of(&data, &name, version, key)?;
        let check = signature::verify(&data, &text, signature::PUBLIC_KEY, &number);
        ensure!(
            check.is_ok(),
            "{name}: installed versions would refuse this signature: wrong signing key?"
        );
        std::fs::write(folder.join(format!("{name}.sig")), text)?;
        println!("Signed {name}");
    }
    Ok(())
}
