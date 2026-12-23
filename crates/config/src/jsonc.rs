//! A small parser for JSON with comments and trailing commas (JSONC), which
//! can also read JavaScript object literals for importing a legacy `.hyper.js`.

use std::fmt;

use serde_json::{Map, Number, Value};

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

/// Parses JSONC: JSON plus `//` and `/* */` comments and trailing commas.
pub fn parse(text: &str) -> Result<Value, ParseError> {
    let mut parser = Parser::new(text, Mode::Jsonc);
    parser.skip_trivia();
    let value = parser.value("")?.unwrap_or(Value::Null);
    parser.skip_trivia();
    if parser.peek().is_some() {
        return Err(parser.error("unexpected text after the value"));
    }
    Ok(value)
}

/// The result of reading a JavaScript object literal.
#[derive(Debug, Clone, PartialEq)]
pub struct JsObject {
    pub value: Value,
    /// Dotted paths of entries that were code rather than plain data.
    pub skipped: Vec<String>,
}

/// Reads the object assigned to `module.exports` in a `CommonJS` module,
/// without running it. Entries that aren't plain data are skipped.
pub fn parse_module_exports(source: &str) -> Result<JsObject, ParseError> {
    let mut parser = Parser::new(source, Mode::Js);
    let Some(start) = parser.find_code("module.exports") else {
        return Err(parser.error("no `module.exports = {...}` found"));
    };
    parser.pos = start + "module.exports".len();
    parser.skip_trivia();
    if !parser.eat('=') {
        return Err(parser.error("expected `=` after module.exports"));
    }
    parser.skip_trivia();
    if parser.peek() != Some('{') {
        return Err(parser.error("module.exports isn't an object literal"));
    }
    let value = parser.value("")?.unwrap_or(Value::Null);
    Ok(JsObject {
        value,
        skipped: parser.skipped,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Jsonc,
    Js,
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
    mode: Mode,
    skipped: Vec<String>,
}

type Parsed = Result<Option<Value>, ParseError>;

impl<'a> Parser<'a> {
    fn new(text: &'a str, mode: Mode) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        Self {
            text,
            pos: 0,
            mode,
            skipped: Vec::new(),
        }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    fn error(&self, message: impl Into<String>) -> ParseError {
        let before = &self.text[..self.pos.min(self.text.len())];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        ParseError {
            line,
            column,
            message: message.into(),
        }
    }

    /// Skips whitespace and comments.
    fn skip_trivia(&mut self) {
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start();
            self.pos += rest.len() - trimmed.len();
            if trimmed.starts_with("//") {
                self.pos += trimmed.find('\n').unwrap_or(trimmed.len());
            } else if let Some(body) = trimmed.strip_prefix("/*") {
                self.pos += body.find("*/").map_or(trimmed.len(), |end| end + 4);
            } else {
                return;
            }
        }
    }

    /// Finds `needle` outside strings and comments, from the current position.
    fn find_code(&mut self, needle: &str) -> Option<usize> {
        while self.pos < self.text.len() {
            self.skip_trivia();
            if self.rest().starts_with(needle) {
                return Some(self.pos);
            }
            match self.peek()? {
                q @ ('"' | '\'' | '`') => {
                    self.pos += 1;
                    self.skip_string_body(q);
                }
                _ => {
                    self.bump();
                }
            }
        }
        None
    }

    /// One value. `Ok(None)` is JavaScript's `undefined`.
    fn value(&mut self, path: &str) -> Parsed {
        match self.peek() {
            Some('{') => self.object(path).map(Some),
            Some('[') => self.array(path).map(Some),
            Some('"') => self.string('"').map(|s| Some(Value::String(s))),
            Some(q @ ('\'' | '`')) if self.mode == Mode::Js => {
                self.string(q).map(|s| Some(Value::String(s)))
            }
            Some(c) if c == '-' || c == '+' || c == '.' || c.is_ascii_digit() => {
                self.number().map(Some)
            }
            Some(c) if is_ident_start(c) => {
                let start = self.pos;
                let word = self.ident();
                match word {
                    "true" => Ok(Some(Value::Bool(true))),
                    "false" => Ok(Some(Value::Bool(false))),
                    "null" => Ok(Some(Value::Null)),
                    "undefined" if self.mode == Mode::Js => Ok(None),
                    _ => {
                        self.pos = start;
                        Err(self.error(format!("unexpected `{word}`")))
                    }
                }
            }
            Some(c) => Err(self.error(format!("unexpected `{c}`"))),
            None => Err(self.error("unexpected end of file")),
        }
    }

    fn ident(&mut self) -> &'a str {
        let start = self.pos;
        while self.peek().is_some_and(is_ident_char) {
            self.bump();
        }
        &self.text[start..self.pos]
    }

    fn object(&mut self, path: &str) -> Result<Value, ParseError> {
        self.bump();
        let mut map = Map::new();
        loop {
            self.skip_trivia();
            if self.eat('}') {
                return Ok(Value::Object(map));
            }
            let entry_start = self.pos;
            let key = match self.key() {
                Ok(key) => key,
                Err(_) if self.mode == Mode::Js => {
                    self.pos = entry_start;
                    self.skip_entry()?;
                    self.skipped.push(join(path, "…"));
                    if self.end_of_entry('}')? {
                        return Ok(Value::Object(map));
                    }
                    continue;
                }
                Err(e) => return Err(e),
            };
            self.skip_trivia();
            if !self.eat(':') {
                if self.mode == Mode::Js {
                    // Shorthand properties and methods are code.
                    self.skip_entry()?;
                    self.skipped.push(join(path, &key));
                    if self.end_of_entry('}')? {
                        return Ok(Value::Object(map));
                    }
                    continue;
                }
                return Err(self.error("expected `:`"));
            }
            self.skip_trivia();
            let child = join(path, &key);
            if let Some(value) = self.item(&child)? {
                map.insert(key, value);
            }
            if self.end_of_entry('}')? {
                return Ok(Value::Object(map));
            }
        }
    }

    fn array(&mut self, path: &str) -> Result<Value, ParseError> {
        self.bump();
        let mut items = Vec::new();
        loop {
            self.skip_trivia();
            if self.eat(']') {
                return Ok(Value::Array(items));
            }
            let child = format!("{path}[{}]", items.len());
            if let Some(value) = self.item(&child)? {
                items.push(value);
            }
            if self.end_of_entry(']')? {
                return Ok(Value::Array(items));
            }
        }
    }

    /// A value inside an object or array. In JS mode, an expression is
    /// skipped and recorded rather than failing the whole file.
    fn item(&mut self, path: &str) -> Parsed {
        let start = self.pos;
        let skipped_before = self.skipped.len();
        let parsed = self.value(path);
        if self.mode == Mode::Jsonc {
            return parsed;
        }
        self.skip_trivia();
        let is_complete = matches!(self.peek(), Some(',' | '}' | ']'));
        match parsed {
            Ok(value) if is_complete => Ok(value),
            _ => {
                self.pos = start;
                self.skipped.truncate(skipped_before);
                self.skip_entry()?;
                self.skipped.push(path.to_owned());
                Ok(None)
            }
        }
    }

    /// After an entry: `,` (with an optional trailing comma) or the closer.
    /// Returns true when the closer was consumed.
    fn end_of_entry(&mut self, close: char) -> Result<bool, ParseError> {
        self.skip_trivia();
        if self.eat(',') {
            self.skip_trivia();
            return Ok(self.eat(close));
        }
        if self.eat(close) {
            return Ok(true);
        }
        Err(self.error(format!("expected `,` or `{close}`")))
    }

    /// Skips to the `,` or closing bracket that ends the current entry.
    fn skip_entry(&mut self) -> Result<(), ParseError> {
        let mut depth = 0usize;
        loop {
            self.skip_trivia();
            match self.peek() {
                None => return Err(self.error("unexpected end of file")),
                Some(',' | '}' | ']') if depth == 0 => return Ok(()),
                Some(q @ ('"' | '\'' | '`')) => {
                    self.bump();
                    self.skip_string_body(q);
                }
                Some(c) => {
                    self.bump();
                    match c {
                        '{' | '[' | '(' => depth += 1,
                        '}' | ']' | ')' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                }
            }
        }
    }

    fn skip_string_body(&mut self, quote: char) {
        while let Some(c) = self.bump() {
            if c == '\\' {
                self.bump();
            } else if c == quote {
                return;
            }
        }
    }

    fn key(&mut self) -> Result<String, ParseError> {
        match self.peek() {
            Some('"') => self.string('"'),
            Some('\'') if self.mode == Mode::Js => self.string('\''),
            Some(c) if self.mode == Mode::Js && is_ident_start(c) => Ok(self.ident().to_owned()),
            Some(c) if self.mode == Mode::Js && c.is_ascii_digit() => match self.number()? {
                Value::Number(n) => Ok(n.to_string()),
                _ => Err(self.error("bad key")),
            },
            _ => Err(self.error("expected a property name in double quotes")),
        }
    }

    fn string(&mut self, quote: char) -> Result<String, ParseError> {
        self.bump();
        let mut out = String::new();
        loop {
            let Some(c) = self.bump() else {
                return Err(self.error("unterminated string"));
            };
            match c {
                c if c == quote => return Ok(out),
                '\\' => self.escape(&mut out)?,
                '$' if quote == '`' && self.peek() == Some('{') => {
                    return Err(self.error("template literals with ${} are code"));
                }
                '\n' if quote != '`' => return Err(self.error("unterminated string")),
                c => out.push(c),
            }
        }
    }

    fn escape(&mut self, out: &mut String) -> Result<(), ParseError> {
        let Some(c) = self.bump() else {
            return Err(self.error("unterminated string"));
        };
        let simple = match c {
            'n' => Some('\n'),
            't' => Some('\t'),
            'r' => Some('\r'),
            'b' => Some('\u{8}'),
            'f' => Some('\u{c}'),
            '"' | '\\' | '/' => Some(c),
            _ => None,
        };
        if let Some(s) = simple {
            out.push(s);
            return Ok(());
        }
        match c {
            'u' => {
                let ch = self.unicode_escape()?;
                out.push(ch);
            }
            _ if self.mode == Mode::Jsonc => {
                return Err(self.error(format!("invalid escape `\\{c}`")));
            }
            'v' => out.push('\u{b}'),
            '0' => out.push('\0'),
            'x' => {
                let code = self.hex_digits(2)?;
                out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
            }
            '\n' => {}
            other => out.push(other),
        }
        Ok(())
    }

    fn hex_digits(&mut self, count: usize) -> Result<u32, ParseError> {
        let digits = self.rest().get(..count).unwrap_or("");
        let code = u32::from_str_radix(digits, 16).map_err(|_| self.error("bad hex escape"))?;
        self.pos += count;
        Ok(code)
    }

    fn unicode_escape(&mut self) -> Result<char, ParseError> {
        if self.mode == Mode::Js && self.eat('{') {
            let end = self
                .rest()
                .find('}')
                .ok_or_else(|| self.error("bad unicode escape"))?;
            let code = u32::from_str_radix(&self.rest()[..end], 16)
                .map_err(|_| self.error("bad unicode escape"))?;
            self.pos += end + 1;
            return char::from_u32(code).ok_or_else(|| self.error("bad unicode escape"));
        }
        let high = self.hex_digits(4)?;
        if (0xD800..0xDC00).contains(&high) && self.rest().starts_with("\\u") {
            self.pos += 2;
            let low = self.hex_digits(4)?;
            let code = 0x10000 + ((high - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF);
            return Ok(char::from_u32(code).unwrap_or('\u{fffd}'));
        }
        Ok(char::from_u32(high).unwrap_or('\u{fffd}'))
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.pos;
        if self.mode == Mode::Js {
            self.eat('+');
        }
        let is_negative = self.eat('-');
        if self.mode == Mode::Js && (self.rest().starts_with("0x") || self.rest().starts_with("0X"))
        {
            self.pos += 2;
            let digits_start = self.pos;
            while self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                self.bump();
            }
            let n = i64::from_str_radix(&self.text[digits_start..self.pos], 16)
                .map_err(|_| self.error("bad number"))?;
            return Ok(Value::from(if is_negative { -n } else { n }));
        }
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
        {
            self.bump();
        }
        let raw = self.text[start..self.pos].trim_start_matches('+');
        if let Ok(n) = raw.parse::<i64>() {
            return Ok(Value::from(n));
        }
        if let Ok(n) = raw.parse::<u64>() {
            return Ok(Value::from(n));
        }
        raw.parse::<f64>()
            .ok()
            .and_then(Number::from_f64)
            .map(Value::Number)
            .ok_or_else(|| {
                self.pos = start;
                self.error(format!("bad number `{raw}`"))
            })
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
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
    fn module_exports_literal() {
        let src = r#"
            // Hyper config
            'use strict';
            module.exports = {
              config: {
                fontSize: 14,
                fontFamily: 'Menlo, monospace',
                cursorColor: 'rgba(248,28,229,0.8)',
                shell: process.platform === 'win32' ? 'cmd.exe' : '',
                padding: `12px 14px`,
                bell: false,
                colors: { red: '#ff0000', green: `#${x}` },
                env: {},
                shellArgs: ['--login',],
                hexy: 0x10,
                gone: undefined,
                fn() { return 1; },
              },
              plugins: ["hyper-snazzy"],
              keymaps: { 'tab:new': 'ctrl+t', },
            };
        "#;
        let parsed = parse_module_exports(src).unwrap();
        assert_eq!(
            parsed.value,
            json!({
                "config": {
                    "fontSize": 14,
                    "fontFamily": "Menlo, monospace",
                    "cursorColor": "rgba(248,28,229,0.8)",
                    "padding": "12px 14px",
                    "bell": false,
                    "colors": {"red": "#ff0000"},
                    "env": {},
                    "shellArgs": ["--login"],
                    "hexy": 16,
                },
                "plugins": ["hyper-snazzy"],
                "keymaps": {"tab:new": "ctrl+t"},
            })
        );
        assert_eq!(
            parsed.skipped,
            vec!["config.shell", "config.colors.green", "config.fn"]
        );
    }

    #[test]
    fn module_exports_missing() {
        assert!(parse_module_exports("const x = 1;").is_err());
        assert!(parse_module_exports("// module.exports = {}\n").is_err());
    }
}
