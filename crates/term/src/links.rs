//! Finds what can be opened in a line of text. Whether a target may be
//! opened is decided where it is opened, not here.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// `http`, `https` or `mailto`.
    Web,
    Ssh,
    /// Something shaped like a path; it may not exist.
    Path,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub kind: LinkKind,
    /// The bytes of the line it covers.
    pub range: Range<usize>,
    pub target: String,
}

static URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b(?:https?://|mailto:|ssh://)[^\s"'`<>|{}\\^\p{Cc}]+"#).expect("valid")
});
/// Runs of characters that can make up a path.
static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[^\s"'`<>|()\[\]{}\p{Cc}]+"#).expect("valid"));
/// A trailing `:line` or `:line:col`, as compilers and grep print.
static LINE_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?::\d+){1,2}$").expect("valid"));
/// A bare file name with an extension.
static FILE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\w.-]*\w\.\w+$").expect("valid"));

const TRAILING: [char; 6] = ['.', ',', ';', ':', '!', '?'];

/// Every link in `line`, web and `ssh://` ones first.
pub fn find_links(line: &str) -> Vec<Link> {
    let mut links: Vec<Link> = URL
        .find_iter(line)
        .filter_map(|found| {
            let target = trim_url(found.as_str());
            let kind = kind_of(target)?;
            Some(Link {
                kind,
                range: found.start()..found.start() + target.len(),
                target: target.to_owned(),
            })
        })
        .collect();
    let paths = TOKEN.find_iter(line).filter_map(|token| {
        let shown = token.as_str().trim_end_matches(TRAILING);
        let path = path_in(shown)?;
        Some(Link {
            kind: LinkKind::Path,
            range: token.start()..token.start() + shown.len(),
            target: path.to_owned(),
        })
    });
    let paths: Vec<Link> = paths
        .filter(|path| {
            links
                .iter()
                .all(|url| url.range.end <= path.range.start || path.range.end <= url.range.start)
        })
        .collect();
    links.extend(paths);
    links
}

/// The kind of link a URL is, if Vanitty opens its scheme.
pub fn kind_of(url: &str) -> Option<LinkKind> {
    let (scheme, rest) = url.split_once(':')?;
    let is = |name: &str| scheme.eq_ignore_ascii_case(name) && !rest.is_empty() && rest != "//";
    if is("http") || is("https") || is("mailto") {
        Some(LinkKind::Web)
    } else if is("ssh") {
        Some(LinkKind::Ssh)
    } else {
        None
    }
}

/// Drops the sentence's punctuation from the end of a URL, and brackets it
/// doesn't open itself.
fn trim_url(url: &str) -> &str {
    let mut url = url;
    loop {
        let before = url;
        url = url.trim_end_matches(TRAILING);
        for (open, close) in [('(', ')'), ('[', ']')] {
            if url.ends_with(close) && url.matches(close).count() > url.matches(open).count() {
                url = &url[..url.len() - 1];
            }
        }
        if url == before {
            return url;
        }
    }
}

/// The path in a token: it has a separator, or is a name with an extension.
fn path_in(token: &str) -> Option<&str> {
    if token.contains("://") {
        return None;
    }
    let path = LINE_SUFFIX
        .find(token)
        .map_or(token, |suffix| &token[..suffix.start()]);
    let plain = !matches!(path, "" | "." | "..");
    let shaped = path == "~" || path.contains(['/', '\\']) || FILE_NAME.is_match(path);
    (plain && shaped).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(line: &str) -> Vec<(LinkKind, &str, String)> {
        find_links(line)
            .into_iter()
            .map(|link| (link.kind, &line[link.range], link.target))
            .collect()
    }

    fn web(line: &str) -> Vec<String> {
        find_links(line)
            .into_iter()
            .filter(|link| link.kind == LinkKind::Web)
            .map(|link| link.target)
            .collect()
    }

    #[test]
    fn web_links() {
        assert_eq!(web("see https://a.b/c?d=e#f."), ["https://a.b/c?d=e#f"]);
        assert_eq!(web("(HTTP://a.b/)"), ["HTTP://a.b/"]);
        assert_eq!(
            web("https://en.wikipedia.org/wiki/Rust_(film), ok"),
            ["https://en.wikipedia.org/wiki/Rust_(film)"]
        );
        assert_eq!(web("[x](https://a.b/c)."), ["https://a.b/c"]);
        assert_eq!(web("<mailto:a@b.c>"), ["mailto:a@b.c"]);
        assert_eq!(web("https:// file:///etc javascript:x"), [""; 0]);
        assert_eq!(
            web("'https://a.b' \"https://c.d\""),
            ["https://a.b", "https://c.d"]
        );
    }

    #[test]
    fn ssh_links() {
        assert_eq!(
            found("ssh://me@host:22/, xssh://no"),
            [(
                LinkKind::Ssh,
                "ssh://me@host:22/",
                "ssh://me@host:22/".to_owned()
            )]
        );
    }

    #[test]
    fn paths_with_and_without_positions() {
        let path = |shown, target: &str| (LinkKind::Path, shown, target.to_owned());
        assert_eq!(
            found("error: src/main.rs:12:5: oops"),
            [path("src/main.rs:12:5", "src/main.rs")]
        );
        assert_eq!(
            found("in ~/a, (./b) and Cargo.toml."),
            [
                path("~/a", "~/a"),
                path("./b", "./b"),
                path("Cargo.toml", "Cargo.toml")
            ]
        );
        assert_eq!(found(". .. word 12:30 --flag"), []);
        assert_eq!(found("https://a.b/c.txt").len(), 1);
    }
}
