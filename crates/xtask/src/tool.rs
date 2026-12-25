//! Files downloaded for packaging, pinned by checksum.

use anyhow::{Result, ensure};
use sha2::{Digest as _, Sha256};

use crate::package::exec;
use crate::version::root;

pub struct Tool {
    /// Where it goes, from the repository's root.
    pub path: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
}

impl Tool {
    fn is_intact(&self) -> bool {
        std::fs::read(root().join(self.path))
            .is_ok_and(|bytes| hex::encode(Sha256::digest(bytes)) == self.sha256)
    }

    pub fn fetch(&self) -> Result<()> {
        if self.is_intact() {
            return Ok(());
        }
        exec(
            "curl",
            &[
                "-fsSL",
                "--retry",
                "3",
                "--create-dirs",
                "-o",
                self.path,
                self.url,
            ],
        )?;
        ensure!(self.is_intact(), "{} has another checksum", self.url);
        if cfg!(unix) {
            exec("chmod", &["755", self.path])?;
        }
        Ok(())
    }
}
