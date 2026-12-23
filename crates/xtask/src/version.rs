//! Stamps a release version into the workspace. The version in the repository
//! is a placeholder; the Release workflow runs this before building.

use std::fmt::Write as _;
use std::path::PathBuf;

use anyhow::{Context as _, Result, ensure};

/// The repository's root folder.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Sets the first `version = "…"` after the `section` line.
fn stamp_manifest(text: &str, version: &str) -> Option<String> {
    let start = text.find("[workspace.package]")?;
    let line = start + text[start..].find("\nversion = \"")? + 1;
    let end = line + text[line..].find('\n')?;
    let stamped = format!("version = \"{version}\"");
    Some(format!("{}{stamped}{}", &text[..line], &text[end..]))
}

/// Sets the version of this workspace's packages, which are the ones without
/// a `source`, so `--locked` still accepts the lockfile.
fn stamp_lock(text: &str, version: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, package) in text.split("[[package]]").enumerate() {
        if i > 0 {
            out.push_str("[[package]]");
        }
        let local = i > 0 && !package.contains("\nsource = ");
        for line in package.split_inclusive('\n') {
            if local && line.starts_with("version = ") {
                let _ = writeln!(out, "version = \"{version}\"");
            } else {
                out.push_str(line);
            }
        }
    }
    out
}

pub fn set(version: &str) -> Result<()> {
    let parsed = semver::Version::parse(version).context("expected a version like 26.12.4")?;
    ensure!(
        parsed.pre.is_empty() && parsed.build.is_empty(),
        "expected a version like 26.12.4"
    );
    let manifest = root().join("Cargo.toml");
    let text = stamp_manifest(&std::fs::read_to_string(&manifest)?, version)
        .context("Cargo.toml has no workspace version")?;
    std::fs::write(manifest, text)?;
    let lock = root().join("Cargo.lock");
    let text = stamp_lock(&std::fs::read_to_string(&lock)?, version);
    std::fs::write(lock, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_only_the_workspace() {
        let toml = "[workspace]\nx = 1\n\n[workspace.package]\nedition = \"2024\"\nversion = \"1.0.0\"\n\n[a]\nversion = \"2\"\n";
        assert_eq!(
            stamp_manifest(toml, "26.12.4").unwrap(),
            toml.replace("1.0.0", "26.12.4")
        );
        let lock = "version = 4\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry\"\n\n[[package]]\nname = \"vanitty\"\nversion = \"26.12.0\"\n";
        assert_eq!(
            stamp_lock(lock, "26.12.4"),
            lock.replace("26.12.0", "26.12.4")
        );
    }
}
