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
}
