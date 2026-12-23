//! Packing the `AppImage`. cargo-packager prepares its folder, but packs it
//! with an old launcher that needs libfuse2, which current distributions don't
//! install. Released versions never needed it, so an update must not either.

use anyhow::{Result, ensure};
use sha2::{Digest as _, Sha256};

use crate::package::exec;
use crate::version::root;

struct Tool {
    path: &'static str,
    url: &'static str,
    sha256: &'static str,
}

const APPIMAGETOOL: Tool = Tool {
    path: "target/tools/appimagetool",
    url: "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage",
    sha256: "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0",
};
/// The launcher at the start of the file. It's static.
const RUNTIME: Tool = Tool {
    path: "target/tools/appimage-runtime",
    url: "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64",
    sha256: "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d",
};

impl Tool {
    fn is_intact(&self) -> bool {
        std::fs::read(root().join(self.path))
            .is_ok_and(|bytes| hex::encode(Sha256::digest(bytes)) == self.sha256)
    }

    fn fetch(&self) -> Result<()> {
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
        exec("chmod", &["+x", self.path])
    }
}

/// Packs `app_dir` into the file `out`. Paths are from the repository's root.
pub fn pack(app_dir: &str, out: &str) -> Result<()> {
    APPIMAGETOOL.fetch()?;
    RUNTIME.fetch()?;
    exec(
        &root().join(APPIMAGETOOL.path).to_string_lossy(),
        &[
            // The tool is an AppImage too, and CI has no FUSE.
            "--appimage-extract-and-run",
            "--no-appstream",
            "--runtime-file",
            RUNTIME.path,
            app_dir,
            out,
        ],
    )
}
