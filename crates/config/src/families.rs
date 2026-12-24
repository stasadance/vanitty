//! CSS font family lists, as `fontFamily` stores them.

/// The families in a list such as `"Fira Code", Menlo, monospace`.
pub fn font_families(list: &str) -> Vec<String> {
    list.split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']).trim())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The opposite of [`font_families`]: names with spaces get quotes.
pub fn join_font_families<S: AsRef<str>>(families: &[S]) -> String {
    let quoted: Vec<String> = families
        .iter()
        .map(|name| match name.as_ref() {
            name if name.contains(' ') => format!("\"{name}\""),
            name => name.to_owned(),
        })
        .collect();
    quoted.join(", ")
}

/// The families of a list that `installed` has, as they're spelled there.
/// Generic ones such as `monospace` are never installed.
pub fn installed_families<'a>(
    list: &str,
    installed: &'a [String],
) -> impl Iterator<Item = &'a String> {
    font_families(list)
        .into_iter()
        .filter_map(|name| installed.iter().find(|i| i.eq_ignore_ascii_case(&name)))
}

/// The first family of a list that `installed` has, as it's spelled there.
pub fn first_family_installed(list: &str, installed: &[String]) -> Option<String> {
    installed_families(list, installed).next().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_round_trip() {
        let list = r#""FiraCode Nerd Font Mono", Menlo, 'DejaVu Sans Mono', monospace"#;
        let families = font_families(list);
        assert_eq!(families[2], "DejaVu Sans Mono");
        assert_eq!(font_families(&join_font_families(&families)), families);
        assert!(font_families(" , ").is_empty());
        let installed = ["Inter".to_owned(), "menlo".to_owned()];
        assert_eq!(
            first_family_installed(list, &installed).as_deref(),
            Some("menlo")
        );
        assert_eq!(first_family_installed("Nope", &installed), None);
    }
}
