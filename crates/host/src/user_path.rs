//! Vanitty's folder on Windows' PATH, so shells find the `vanitty` command.

#[cfg(windows)]
use std::path::Path;

fn same_folder(a: &str, b: &str) -> bool {
    let trim = |s: &str| {
        s.trim()
            .trim_matches('"')
            .trim_end_matches('\\')
            .to_lowercase()
    };
    trim(a) == trim(b)
}

/// `path` with `folder` at its end. None when it's already there.
fn with(path: &str, folder: &str) -> Option<String> {
    if path.split(';').any(|entry| same_folder(entry, folder)) {
        return None;
    }
    let path = path.trim_end_matches(';');
    let separator = if path.is_empty() { "" } else { ";" };
    Some(format!("{path}{separator}{folder}"))
}

/// `path` without `folder`. None when it isn't there.
fn without(path: &str, folder: &str) -> Option<String> {
    let all: Vec<_> = path.split(';').collect();
    let kept: Vec<_> = all
        .iter()
        .copied()
        .filter(|entry| !same_folder(entry, folder))
        .collect();
    (kept.len() < all.len()).then(|| kept.join(";"))
}

/// The PATH for a shell in Vanitty, when the one it would inherit lacks
/// `program`'s folder. Vanitty can have started with a PATH from before it was
/// installed: the setup passes its own on, and so does each update.
#[cfg(windows)]
pub(crate) fn for_shell(path: &str, program: &Path) -> Option<String> {
    with(path, program.parent()?.to_str()?)
}

/// Adds this program's folder to the user's PATH in the registry, or takes it
/// off. The setup runs this, since its own strings are too short for a long
/// PATH. It also tells Windows about the change.
#[cfg(windows)]
pub(crate) fn change(add: bool) -> std::io::Result<()> {
    use std::io;

    use windows_registry::{CURRENT_USER, Type};

    /// `ERROR_FILE_NOT_FOUND` as Windows' registry functions give it.
    const NOT_FOUND: i32 = 0x8007_0002_u32.cast_signed();

    let program = std::env::current_exe()?;
    let folder = program
        .parent()
        .and_then(Path::to_str)
        .ok_or(io::ErrorKind::InvalidFilename)?;
    let key = CURRENT_USER.create("Environment")?;
    // Only a missing PATH counts as empty. One that can't be read stays as it is.
    let (path, kind) = match key.get_type("Path") {
        Ok(kind) => (key.get_string("Path")?, kind),
        Err(e) if e.code().0 == NOT_FOUND => (String::new(), Type::ExpandString),
        Err(e) => return Err(e.into()),
    };
    let edit = if add { with } else { without };
    let Some(path) = edit(&path, folder) else {
        return Ok(());
    };
    if kind == Type::String {
        key.set_string("Path", path)?;
    } else {
        key.set_expand_string("Path", path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"C:\Users\me\AppData\Local\Vanitty";

    #[test]
    fn adds_the_folder_once() {
        assert_eq!(with("", FOLDER).as_deref(), Some(FOLDER));
        for path in [r"%USERPROFILE%\bin", r"%USERPROFILE%\bin;"] {
            assert_eq!(
                with(path, FOLDER),
                Some(format!(r"%USERPROFILE%\bin;{FOLDER}"))
            );
        }
        let long = r"C:\some\tool;".repeat(400);
        assert_eq!(with(&long, FOLDER), Some(format!("{long}{FOLDER}")));
        for there in [
            FOLDER.to_owned(),
            format!(r"C:\a;{}\;C:\b", FOLDER.to_uppercase()),
            format!("\"{FOLDER}\";C:\\b"),
        ] {
            assert_eq!(with(&there, FOLDER), None);
        }
    }

    #[test]
    fn removes_only_the_folder() {
        assert_eq!(
            without(&format!(r"C:\a;{FOLDER}\;{FOLDER}2;;C:\b"), FOLDER),
            Some(format!(r"C:\a;{FOLDER}2;;C:\b"))
        );
        assert_eq!(without(FOLDER, FOLDER).as_deref(), Some(""));
        assert_eq!(without(r"C:\a", FOLDER), None);
    }

    #[cfg(windows)]
    #[test]
    fn shells_get_the_programs_folder() {
        let program = Path::new(r"C:\Vanitty\vanitty.exe");
        assert_eq!(
            for_shell(r"C:\a", program).as_deref(),
            Some(r"C:\a;C:\Vanitty")
        );
        assert_eq!(for_shell(r"C:\vanitty;C:\a", program), None);
    }
}
