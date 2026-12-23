//! Finds what can be opened in a line of text. Whether a target may be
//! opened is decided where it is opened, not here.

use std::ops::Range;
use std::sync::LazyLock;

use linkify::LinkFinder;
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

const MAILTO: &str = "mailto:";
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
    let mut finder = LinkFinder::new();
    finder.email_domain_must_have_dot(false);
    let mut links: Vec<Link> = finder
        .links(line)
        .filter_map(|found| {
            let mut start = found.start();
            if *found.kind() == linkify::LinkKind::Email {
                // A bare address isn't a link: `user@host` is mostly SSH's.
                start = start.checked_sub(MAILTO.len())?;
                let scheme = line.get(start..found.start())?;
                scheme.eq_ignore_ascii_case(MAILTO).then_some(())?;
            }
            let target = &line[start..found.end()];
            Some(Link {
                kind: kind_of(target)?,
                range: start..found.end(),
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
        assert_eq!(web("see https://a.bc/c?d=e#f."), ["https://a.bc/c?d=e#f"]);
        assert_eq!(web("(HTTP://a.bc/)"), ["HTTP://a.bc/"]);
        assert_eq!(
            web("https://en.wikipedia.org/wiki/Rust_(film), ok"),
            ["https://en.wikipedia.org/wiki/Rust_(film)"]
        );
        assert_eq!(web("[x](https://a.bc/c)."), ["https://a.bc/c"]);
        assert_eq!(web("<mailto:a@b.cd>"), ["mailto:a@b.cd"]);
        assert_eq!(web("https:// file:///etc javascript:x"), [""; 0]);
        assert_eq!(
            web("'https://a.bc' \"https://c.de\""),
            ["https://a.bc", "https://c.de"]
        );
    }

    #[test]
    fn hosts_without_dots_and_addresses() {
        for url in [
            "http://localhost:3000",
            "http://127.0.0.1:8080/x",
            "http://[::1]:3000/",
            "https://build-1/log?id=2",
            "https://例え.jp/道",
        ] {
            assert_eq!(web(&format!("at {url}, ok")), [url]);
        }
        assert_eq!(web("me@host.com a.com"), [""; 0]);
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
        assert_eq!(found("https://a.bc/c.txt").len(), 1);
    }
}
