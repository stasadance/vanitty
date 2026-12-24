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

/// The cache folder cargo-packager gets. It only downloads the tools that
/// aren't there yet.
pub const PACKAGER_CACHE: &str = "target/tools/cache";
/// cargo-packager downloads this without the right for everyone to run it,
/// which the packed app would then lack too.
const APP_RUN: Tool = Tool {
    path: "target/tools/cache/.cargo-packager/AppImage/AppRun-x86_64",
    url: "https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64",
    sha256: "f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f",
};
/// cargo-packager downloads the newest one, which can change on any day.
const PLUGIN: Tool = Tool {
    path: "target/tools/cache/.cargo-packager/AppImage/linuxdeploy-plugin-appimage.AppImage",
    url: "https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/1-alpha-20250213-1/linuxdeploy-plugin-appimage-x86_64.AppImage",
    sha256: "992d502a248e14ab185448ddf6f6e7d25558cb84d4623c354c3af350c25fccb3",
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
        exec("chmod", &["755", self.path])
    }
}

/// Puts the tools cargo-packager prepares the folder with in its cache.
pub fn fetch_packager_tools() -> Result<()> {
    APP_RUN.fetch()?;
    PLUGIN.fetch()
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
