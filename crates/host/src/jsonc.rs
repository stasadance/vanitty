//! JSON with comments and trailing commas, as hand-edited config files have.

use serde::de::DeserializeOwned;

/// Parses `text` after removing `//` and `/* */` comments and commas before
/// `]` or `}`, outside strings.
pub(crate) fn from_str<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    serde_json::from_str(&strip(text))
}

fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    // Where a comma was written, so it can go if `]` or `}` comes next.
    let mut comma: Option<usize> = None;
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                comma = None;
                out.push(c);
                while let Some(c) = chars.next() {
                    out.push(c);
                    match c {
                        '\\' => out.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push(c);
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut star = false;
                for c in chars.by_ref() {
                    if star && c == '/' {
                        break;
                    }
                    star = c == '*';
                }
                out.push(' ');
            }
            ',' => {
                comma = Some(out.len());
                out.push(c);
            }
            ']' | '}' => {
                if let Some(at) = comma.take() {
                    out.replace_range(at..=at, " ");
                }
                out.push(c);
            }
            c if c.is_whitespace() => out.push(c),
            c => {
                comma = None;
                out.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    #[test]
    fn allows_comments_and_trailing_commas() {
        let text = r#"{
            // a comment
            "a": [1, 2, /* inline */ 3,],
            "b": "not // a comment, /* nor this */",
            "c": "quote \" and comma ,]",
        }"#;
        let value: Value = super::from_str(text).unwrap();
        assert_eq!(
            value,
            json!({"a": [1, 2, 3], "b": "not // a comment, /* nor this */", "c": "quote \" and comma ,]"})
        );
    }

    #[test]
    fn still_rejects_broken_json() {
        assert!(super::from_str::<Value>("{\"a\": ,}").is_err());
        assert!(super::from_str::<Value>("[1 2]").is_err());
    }
}
