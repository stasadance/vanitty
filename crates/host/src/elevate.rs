//! Running a shell command as an administrator on macOS.

use std::io;

fn apple_script(shell: &str) -> String {
    format!(
        "do shell script \"{}\" with administrator privileges",
        shell.replace('\\', r"\\").replace('"', r#"\""#)
    )
}

/// Runs `shell` with `sh` as root, after macOS asks for an admin password.
pub(crate) fn run_as_admin(shell: &str) -> io::Result<()> {
    let status = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &apple_script(shell)])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "The administrator password wasn't given.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_for_apple_script() {
        assert_eq!(
            apple_script(r#"echo "a\b""#),
            r#"do shell script "echo \"a\\b\"" with administrator privileges"#
        );
    }
}
