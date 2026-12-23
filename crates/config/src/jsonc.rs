//! JSON with comments and trailing commas (JSONC), as hand-edited files have.

use std::fmt;

use jsonc_parser::{ParseOptions, parse_to_serde_value};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Comments and trailing commas only; the rest of JSON5 stays an error.
const OPTIONS: ParseOptions = ParseOptions {
    allow_comments: true,
    allow_trailing_commas: true,
    allow_loose_object_property_names: false,
    allow_missing_commas: false,
    allow_single_quoted_strings: false,
    allow_hexadecimal_numbers: false,
    allow_unary_plus_numbers: false,
    allow_bare_decimal_point_numbers: false,
    allow_non_finite_numbers: false,
    allow_extended_string_escapes: false,
};

/// Where and why a file failed to parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for ParseError {}

impl From<jsonc_parser::errors::ParseError> for ParseError {
    fn from(error: jsonc_parser::errors::ParseError) -> Self {
        Self {
            line: error.line_display(),
            column: error.column_display(),
            message: error.kind().to_string(),
        }
    }
}

/// Parses JSONC: JSON plus `//` and `/* */` comments and trailing commas.
pub fn parse(text: &str) -> Result<Value, ParseError> {
    from_str(text)
}

/// Parses JSONC straight into a type.
pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, ParseError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Ok(parse_to_serde_value(text, &OPTIONS)?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn jsonc_comments_and_trailing_commas() {
        let text = r#"{
            // line comment
            "a": 1, /* block */ "b": [1, 2,],
            "c": "x // not a comment",
        }"#;
        assert_eq!(
            parse(text).unwrap(),
            json!({"a": 1, "b": [1, 2], "c": "x // not a comment"})
        );
    }

    #[test]
    fn jsonc_reports_line() {
        let err = parse("{\n  \"a\": 1,\n  \"b\" 2\n}").unwrap_err();
        assert_eq!(err.line, 3);
    }

    #[test]
    fn jsonc_rejects_js_syntax() {
        assert!(parse("{a: 1}").is_err());
        assert!(parse("{\"a\": 'x'}").is_err());
        assert!(parse("{} x").is_err());
    }

    #[test]
    fn jsonc_escapes() {
        assert_eq!(
            parse(r#""a\n\u00e9\ud83d\ude00""#).unwrap(),
            json!("a\né\u{1F600}")
        );
    }

    #[test]
    fn jsonc_rejects_broken_json() {
        assert!(parse("{\"a\": ,}").is_err());
        assert!(parse("[1 2]").is_err());
    }
}
