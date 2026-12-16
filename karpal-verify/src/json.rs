// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::string::String;
#[cfg(feature = "std")]
use std::string::String;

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

    let mut out = String::new();
    loop {
        let ch = rest.next()?;
        match ch {
            '"' => return Some(out),
            '\\' => {
                let escape = rest.next()?;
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
                        let high = read_hex4(&mut rest)?;
                        let code_point = if (0xD800..=0xDBFF).contains(&high) {
                            if rest.next()? != '\\' || rest.next()? != 'u' {
                                return None;
                            }
                            let low = read_hex4(&mut rest)?;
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
