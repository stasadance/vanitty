//! Minisign checks, in the form `tauri signer` writes: keys and signatures are
//! the base64 of the minisign text files.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::{PublicKey, Signature};
use semver::Version;

use super::UpdateError;

/// The key whose secret half signs the releases. Every installed Vanitty has
/// it built in, so changing it cuts them all off from updates.
pub const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDZFOTkxQkZFMUEwQzc2NzAKUldSd2Rnd2EvaHVaYnZ0c3ZRVmxxZ2dMZGNnRDJSeUdJNDhpNnZNbGdHRnBTZ04yV1ROamxUbmYK";

fn error(e: impl std::fmt::Display) -> UpdateError {
    UpdateError::Signature(e.to_string())
}

fn decode(base64: &str) -> Result<String, UpdateError> {
    let bytes = STANDARD.decode(base64.trim()).map_err(error)?;
    String::from_utf8(bytes).map_err(error)
}

/// Checks that `key` signed `data` as `version`. The signed comment names the
/// version, so an old package can't be passed off as a newer one.
pub fn verify(
    data: &[u8],
    signature: &str,
    key: &str,
    version: &Version,
) -> Result<(), UpdateError> {
    let key = PublicKey::decode(&decode(key)?).map_err(error)?;
    let signature = Signature::decode(&decode(signature)?).map_err(error)?;
    key.verify(data, &signature, false).map_err(error)?;
    // Only trustworthy now: `verify` covers the comment too.
    let signed = signature
        .trusted_comment()
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"))
        .ok_or_else(|| error("it doesn't name a version"))?;
    if Version::parse(signed.strip_prefix('v').unwrap_or(signed)).is_ok_and(|v| v == *version) {
        Ok(())
    } else {
        Err(error(format!("it is for {signed}, not {version}")))
    }
}
