// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{string::String, vec::Vec};

/// Escape `s` for the inside of a JSON string: `"` → `\"`, `\` → `\\`, and every
/// control character U+0000..=U+001F escaped (`\b`, `\f`, `\n`, `\r`, `\t` as
/// short forms, every other as `\u00xx`). All other characters pass through.
pub fn escape_string(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) <= 0x1f => {
                let value = c as u32 as u8;
                out.push_str("\\u00");
                out.push(HEX[(value >> 4) as usize] as char);
                out.push(HEX[(value & 0x0f) as usize] as char);
            }
            c => out.push(c),
        }
    }
    out
}

/// `"…"` — `escape_string` with the delimiting quotes.
pub fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    out.push_str(&escape_string(s));
    out.push('"');
    out
}

/// Why a line is not a single complete JSON diagnostic record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonRecordError {
    /// The text is not exactly one complete JSON object (an unclosed object,
    /// a stray token before it, or trailing non-whitespace after it).
    Incomplete,
    /// The requested top-level key holds a non-string value (nested object,
    /// array, number, boolean or null), so the record is not a string-field
    /// diagnostic.
    NotDiagnostic,
    /// A top-level key appears more than once.
    Duplicate,
}

/// Decode a complete JSON string literal (`"…"`) using the same escape rules
/// as [`decode_json_string_value`]. Any trailing characters after the closing
/// quote, an unclosed string, or an invalid escape yields `None`.
pub fn decode_quoted_string(literal: &str) -> Option<String> {
    let mut chars = literal.chars().peekable();
    if chars.next()? != '"' {
        return None;
    }
    let decoded = decode_string_body(&mut chars)?;
    if chars.next().is_some() {
        return None;
    }
    Some(decoded)
}

/// Decode the string value of `key` from a single JSON diagnostic record.
///
/// This is a decoder for diagnostic records, not a general JSON parser: it
/// locates `"key"` followed by whitespace and `:`, then a JSON string value,
/// and decodes the JSON escapes `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`,
/// `\t`, and `\uXXXX` (combining UTF-16 surrogate pairs). An unpaired
/// surrogate, an invalid escape, or a non-string/missing value yields `None`.
pub fn decode_json_string_value(line: &str, key: &str) -> Option<String> {
    let needle = string(key);
    let key_start = line.find(&needle)?;
    let mut rest = line[key_start + needle.len()..].chars().peekable();

    while rest.peek().is_some_and(|c| c.is_whitespace()) {
        rest.next();
    }
    if rest.next()? != ':' {
        return None;
    }
    while rest.peek().is_some_and(|c| c.is_whitespace()) {
        rest.next();
    }
    if rest.next()? != '"' {
        return None;
    }
    decode_string_body(&mut rest)
}

/// Decode the body of a JSON string, assuming the opening quote was consumed.
fn decode_string_body(
    chars: &mut core::iter::Peekable<impl Iterator<Item = char>>,
) -> Option<String> {
    let mut out = String::new();
    loop {
        let ch = chars.next()?;
        match ch {
            '"' => return Some(out),
            '\\' => {
                let escape = chars.next()?;
                match escape {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{08}'),
                    'f' => out.push('\u{0c}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let high = read_hex4(chars)?;
                        let code_point = if (0xD800..=0xDBFF).contains(&high) {
                            if chars.next()? != '\\' || chars.next()? != 'u' {
                                return None;
                            }
                            let low = read_hex4(chars)?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return None;
                            }
                            0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
                        } else if (0xDC00..=0xDFFF).contains(&high) {
                            return None;
                        } else {
                            high
                        };
                        out.push(char::from_u32(code_point)?);
                    }
                    _ => return None,
                }
            }
            c if (c as u32) < 0x20 => return None,
            c => out.push(c),
        }
    }
}

/// Decode a top-level string field from a complete JSON object record.
///
/// The record must be exactly one JSON object with only whitespace before and
/// after it. Top-level keys are the keys at depth 1 (nested objects never
/// contribute fields); a duplicate top-level key is [`JsonRecordError::Duplicate`].
/// When the requested key is present its value must be a JSON string (decoded
/// with the same escapes as [`decode_json_string_value`]) or the record is
/// [`JsonRecordError::NotDiagnostic`]. A missing key yields `Ok(None)`.
pub fn decode_top_level_string_field(
    record: &str,
    key: &str,
) -> Result<Option<String>, JsonRecordError> {
    let mut cursor = JsonCursor::new(record);
    cursor.skip_whitespace();
    if cursor.bump() != Some('{') {
        return Err(JsonRecordError::Incomplete);
    }
    let mut seen_keys: Vec<String> = Vec::new();
    let mut found = None;
    cursor.skip_whitespace();
    if cursor.peek() == Some('}') {
        cursor.bump();
        cursor.skip_whitespace();
        return if cursor.at_end() {
            Ok(None)
        } else {
            Err(JsonRecordError::Incomplete)
        };
    }
    loop {
        cursor.skip_whitespace();
        if cursor.peek() != Some('"') {
            return Err(JsonRecordError::Incomplete);
        }
        let field = cursor.parse_string()?;
        if seen_keys.iter().any(|seen| seen == &field) {
            return Err(JsonRecordError::Duplicate);
        }
        seen_keys.push(field.clone());
        cursor.skip_whitespace();
        if cursor.bump() != Some(':') {
            return Err(JsonRecordError::Incomplete);
        }
        cursor.skip_whitespace();
        if field == key {
            if cursor.peek() == Some('"') {
                found = Some(cursor.parse_string()?);
            } else {
                return Err(JsonRecordError::NotDiagnostic);
            }
        } else {
            cursor.skip_value()?;
        }
        cursor.skip_whitespace();
        match cursor.bump() {
            Some(',') => continue,
            Some('}') => break,
            _ => return Err(JsonRecordError::Incomplete),
        }
    }
    cursor.skip_whitespace();
    if !cursor.at_end() {
        return Err(JsonRecordError::Incomplete);
    }
    Ok(found)
}

struct JsonCursor {
    chars: Vec<char>,
    pos: usize,
}

impl JsonCursor {
    fn new(record: &str) -> Self {
        Self {
            chars: record.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn skip_whitespace(&mut self) {
        while self.peek().is_some_and(|c| c.is_whitespace()) {
            self.pos += 1;
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonRecordError> {
        if self.peek() != Some('"') {
            return Err(JsonRecordError::Incomplete);
        }
        let start = self.pos;
        let mut escaped = false;
        let mut index = self.pos + 1;
        while index < self.chars.len() {
            let ch = self.chars[index];
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                let literal: String = self.chars[start..=index].iter().collect();
                let decoded = decode_quoted_string(&literal).ok_or(JsonRecordError::Incomplete)?;
                self.pos = index + 1;
                return Ok(decoded);
            }
            index += 1;
        }
        Err(JsonRecordError::Incomplete)
    }

    fn skip_value(&mut self) -> Result<(), JsonRecordError> {
        self.skip_whitespace();
        match self.peek() {
            Some('"') => {
                self.parse_string()?;
                Ok(())
            }
            Some('{') => self.skip_object(),
            Some('[') => self.skip_array(),
            Some('t') => self.skip_word("true"),
            Some('f') => self.skip_word("false"),
            Some('n') => self.skip_word("null"),
            Some('-' | '0'..='9') => self.skip_number(),
            _ => Err(JsonRecordError::Incomplete),
        }
    }

    fn skip_word(&mut self, word: &str) -> Result<(), JsonRecordError> {
        for expected in word.chars() {
            if self.bump() != Some(expected) {
                return Err(JsonRecordError::Incomplete);
            }
        }
        Ok(())
    }

    fn skip_number(&mut self) -> Result<(), JsonRecordError> {
        let start = self.pos;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E'))
        {
            self.pos += 1;
        }
        if self.pos == start {
            Err(JsonRecordError::Incomplete)
        } else {
            Ok(())
        }
    }

    fn skip_object(&mut self) -> Result<(), JsonRecordError> {
        if self.bump() != Some('{') {
            return Err(JsonRecordError::Incomplete);
        }
        self.skip_whitespace();
        if self.peek() == Some('}') {
            self.bump();
            return Ok(());
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some('"') {
                return Err(JsonRecordError::Incomplete);
            }
            self.parse_string()?;
            self.skip_whitespace();
            if self.bump() != Some(':') {
                return Err(JsonRecordError::Incomplete);
            }
            self.skip_value()?;
            self.skip_whitespace();
            match self.bump() {
                Some(',') => continue,
                Some('}') => return Ok(()),
                _ => return Err(JsonRecordError::Incomplete),
            }
        }
    }

    fn skip_array(&mut self) -> Result<(), JsonRecordError> {
        if self.bump() != Some('[') {
            return Err(JsonRecordError::Incomplete);
        }
        self.skip_whitespace();
        if self.peek() == Some(']') {
            self.bump();
            return Ok(());
        }
        loop {
            self.skip_value()?;
            self.skip_whitespace();
            match self.bump() {
                Some(',') => continue,
                Some(']') => return Ok(()),
                _ => return Err(JsonRecordError::Incomplete),
            }
        }
    }
}

fn read_hex4(chars: &mut impl Iterator<Item = char>) -> Option<u32> {
    let mut value = 0u32;
    for _ in 0..4 {
        let digit = chars.next()?.to_digit(16)?;
        value = (value << 4) | digit;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_quote_backslash_and_slash_is_kept() {
        assert_eq!(escape_string("a\"b\\c/d"), r#"a\"b\\c/d"#);
    }

    #[test]
    fn every_control_character_is_escaped_and_none_survives_raw() {
        for c in 0u8..=0x1f {
            let mut raw = String::new();
            raw.push(c as char);
            let escaped = escape_string(&raw);
            assert!(
                !escaped.chars().any(|ch| (ch as u32) <= 0x1f),
                "control character {c:#04x} survived raw in {escaped:?}"
            );
            assert!(
                escaped.starts_with('\\'),
                "control character {c:#04x} was not escaped: {escaped:?}"
            );
        }
    }

    #[test]
    fn non_ascii_passes_through() {
        assert_eq!(escape_string("αβ→"), "αβ→");
    }

    #[test]
    fn decodes_escapes() {
        let line = r#"{"k":"a\"b\\c\nd\u0041\/\b\f\r\t"}"#;
        assert_eq!(
            decode_json_string_value(line, "k").as_deref(),
            Some("a\"b\\c\ndA/\u{08}\u{0c}\r\t")
        );
    }

    #[test]
    fn decodes_a_surrogate_pair_to_one_scalar() {
        let line = r#"{"message":"\uD83D\uDE00"}"#;
        assert_eq!(
            decode_json_string_value(line, "message").as_deref(),
            Some("\u{1f600}")
        );
    }

    #[test]
    fn rejects_unpaired_surrogates_invalid_escapes_missing_keys_and_tolerates_whitespace() {
        assert_eq!(decode_json_string_value(r#"{"k":"\uD83D"}"#, "k"), None);
        assert_eq!(decode_json_string_value(r#"{"k":"\uDE00"}"#, "k"), None);
        assert_eq!(decode_json_string_value(r#"{"k":"\uD83Dx"}"#, "k"), None);
        assert_eq!(decode_json_string_value(r#"{"k":"\q"}"#, "k"), None);
        assert_eq!(decode_json_string_value(r#"{"k":"\uZZZZ"}"#, "k"), None);
        assert_eq!(decode_json_string_value(r#"{"other":"v"}"#, "k"), None);
        assert_eq!(
            decode_json_string_value(r#"{ "k" : "v" }"#, "k").as_deref(),
            Some("v")
        );
    }
}
