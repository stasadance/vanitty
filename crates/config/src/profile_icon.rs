//! Nerd Font icons for profiles in the new tab menu.

use crate::settings::Profile;

/// Glyphs from the bundled `FiraCode` Nerd Font, by preset name.
pub const PROFILE_ICONS: &[(&str, &str)] = &[
    ("terminal", "\u{EA85}"),
    ("bash", "\u{EBCA}"),
    ("zsh", "\u{E6B9}"),
    ("fish", "\u{EE41}"),
    ("powershell", "\u{F0A0A}"),
    ("cmd", "\u{EBC4}"),
    ("git-bash", "\u{EC71}"),
    ("linux", "\u{EBC6}"),
    ("ubuntu", "\u{EBC9}"),
    ("debian", "\u{EBC5}"),
    ("arch", "\u{F303}"),
    ("fedora", "\u{F30A}"),
    ("alpine", "\u{F300}"),
    ("opensuse", "\u{F314}"),
];

fn preset(name: &str) -> Option<&'static str> {
    PROFILE_ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, g)| *g)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `needle` starting at a word boundary (`\bneedle`).
fn word_start(text: &str, needle: &str) -> bool {
    text.match_indices(needle)
        .any(|(i, _)| !text[..i].chars().next_back().is_some_and(is_word))
}

/// `\bcmd(\.exe)?$|command prompt`.
fn is_cmd(text: &str) -> bool {
    let name = text.strip_suffix(".exe").unwrap_or(text);
    name.strip_suffix("cmd")
        .is_some_and(|before| !before.chars().next_back().is_some_and(is_word))
        || text.contains("command prompt")
}

/// Tried in order against the profile name and shell.
type Matcher = fn(&str) -> bool;

const MATCHES: &[(Matcher, &str)] = &[
    (|t| t.contains("git bash"), "git-bash"),
    (|t| t.contains("ubuntu"), "ubuntu"),
    (|t| t.contains("debian"), "debian"),
    (|t| word_start(t, "arch"), "arch"),
    (|t| t.contains("fedora"), "fedora"),
    (|t| t.contains("alpine"), "alpine"),
    (|t| t.contains("suse"), "opensuse"),
    (|t| t.contains("wsl"), "linux"),
    (
        |t| t.contains("pwsh") || t.contains("powershell"),
        "powershell",
    ),
    (is_cmd, "cmd"),
    (|t| t.contains("zsh"), "zsh"),
    (|t| t.contains("fish"), "fish"),
    (|t| t.contains("bash"), "bash"),
];

/// The profile's `icon` (a preset name or any glyph), else one guessed from
/// its name and shell.
pub fn profile_icon(profile: &Profile) -> &str {
    if let Some(icon) = profile.icon.as_deref().filter(|i| !i.is_empty()) {
        return preset(icon).unwrap_or(icon);
    }
    let shell = profile
        .config
        .shell
        .as_deref()
        .and_then(|s| s.rsplit(['/', '\\']).next())
        .unwrap_or("")
        .to_lowercase();
    let name = profile.name.to_lowercase();
    let found = MATCHES
        .iter()
        .find(|(test, _)| test(&name) || test(&shell))
        .map_or("terminal", |(_, icon)| *icon);
    preset(found).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(name: &str, shell: Option<&str>) -> String {
        let mut p = Profile::named(name);
        p.config.shell = shell.map(str::to_owned);
        profile_icon(&p).to_owned()
    }

    #[test]
    fn guesses() {
        let glyph = |n| preset(n).unwrap().to_owned();
        assert_eq!(icon("System shell", None), glyph("terminal"));
        assert_eq!(icon("x", Some("/usr/bin/zsh")), glyph("zsh"));
        assert_eq!(
            icon("Git Bash", Some("C:\\git\\bin\\bash.exe")),
            glyph("git-bash")
        );
        assert_eq!(icon("Command Prompt", None), glyph("cmd"));
        assert_eq!(icon("x", Some("C:\\Windows\\cmd.exe")), glyph("cmd"));
        assert_eq!(icon("Arch", None), glyph("arch"));
        assert_eq!(icon("search", None), glyph("terminal"));
        assert_eq!(icon("PowerShell", Some("pwsh.exe")), glyph("powershell"));
    }

    #[test]
    fn explicit_icon() {
        let mut p = Profile::named("x");
        p.icon = Some("fish".into());
        assert_eq!(profile_icon(&p), preset("fish").unwrap());
        p.icon = Some("★".into());
        assert_eq!(profile_icon(&p), "★");
    }
}
