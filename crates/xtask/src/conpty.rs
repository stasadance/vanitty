//! The console host that ships with Vanitty on Windows. The one in Windows
//! drops sixel images, and Claude Code ignores Shift+Enter in it.
//!
//! `conpty.dll` belongs next to the program, which loads it if it's there. It
//! starts `x64\OpenConsole.exe`, or else the console host of Windows.

use std::path::Path;

use anyhow::{Context as _, Result, ensure};

use crate::package::exec;
use crate::tool::Tool;
use crate::version::root;

const PACKAGE: Tool = Tool {
    path: "target/tools/conpty-1.25.261218001.zip",
    url: "https://api.nuget.org/v3-flatcontainer/microsoft.windows.console.conpty/1.25.261218001/microsoft.windows.console.conpty.1.25.261218001.nupkg",
    sha256: "86e2d70f26646b6d717471d31d3c66651de9c2d96fd3e893a798e1682c9054ed",
};
const LICENSE: &str = "packaging/windows/LICENSE-OpenConsole.txt";
const UNPACKED: &str = "target/tools/conpty";
/// Paths in the package, and where they go.
const FILES: [(&str, &str); 2] = [
    ("runtimes/win-x64/native/conpty.dll", "conpty.dll"),
    (
        "build/native/runtimes/x64/OpenConsole.exe",
        "x64/OpenConsole.exe",
    ),
];

/// Puts the console host into the folder of a Windows program.
pub fn install(folder: &Path) -> Result<()> {
    ensure!(cfg!(windows), "the console host is only for Windows");
    PACKAGE.fetch()?;
    let unpacked = root().join(UNPACKED);
    std::fs::create_dir_all(&unpacked)?;
    // Windows' own tar reads zip files; the one of Git Bash doesn't.
    let system = std::env::var("SystemRoot").context("SystemRoot isn't set")?;
    let tar = format!("{system}\\System32\\tar.exe");
    let mut args = vec!["-xf", PACKAGE.path, "-C", UNPACKED];
    args.extend(FILES.map(|(from, _)| from));
    exec(&tar, &args)?;
    let files = FILES.map(|(from, to)| (unpacked.join(from), to));
    let license = (root().join(LICENSE), "LICENSE-OpenConsole.txt");
    for (from, to) in files.into_iter().chain([license]) {
        let to = root().join(folder).join(to);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, &to).with_context(|| format!("writing {}", to.display()))?;
    }
    Ok(())
}
