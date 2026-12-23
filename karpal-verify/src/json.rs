// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::{collections::BTreeSet, rc::Rc, string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{collections::BTreeSet, rc::Rc, string::String, vec::Vec};

use core::{cell::Cell, cmp::Ordering};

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

/// Maximum number of simultaneously open JSON containers, including the root.
pub const JSON_MAX_DEPTH: usize = 64;

/// Why a line is not a single complete JSON diagnostic record.
///
/// The strict parser reports the first left-to-right error it encounters.
/// Structural validation completes before the semantic `NotDiagnostic`
/// classification is returned, so a malformed later field wins over a
/// non-string requested field. Duplicate keys are detected as soon as the
/// duplicate key is read, before its value is validated. Only an unclosed
/// record reports `Incomplete`; every other grammar violation reports
/// `Malformed` with a static reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonRecordError {
    /// The record ended before it closed (an unclosed object/array/string or
    /// an empty input).
    Incomplete,
    /// A structurally valid JSON value that is not a diagnostic object with a
    /// string requested field (for example a root array, primitive, or a
    /// non-string value for the requested field).
    NotDiagnostic,
    /// A key appears more than once in the same object, including
    /// escaped-equivalent spellings.
    Duplicate,
    /// Any other JSON grammar violation (bad number, invalid string/escape,
    /// non-JSON whitespace, BOM, trailing text, missing separator, invalid
    /// literal, trailing comma, ...).
    Malformed { reason: &'static str },
    /// Opening a container would make the number of simultaneously open
    /// containers exceed [`JSON_MAX_DEPTH`].
    DepthExceeded { depth: usize },
}

/// Actual key-comparison work for one JSON object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonObjectWork {
    /// Container depth of this object (root container is depth 1).
    pub depth: usize,
    /// Number of unique keys read for this object.
    pub key_count: usize,
    /// Actual `Eq`/`Ord` key comparisons invoked while processing the object.
    pub key_comparisons: usize,
}

impl JsonObjectWork {
    /// Conservative deterministic O(k log k) key-comparison bound:
    /// `4 * k * ceil(log2(k + 1)) + 8`.
    pub fn key_comparison_bound(&self) -> usize {
        key_comparison_bound(self.key_count)
    }

    pub fn within_bound(&self) -> bool {
        self.key_comparisons <= self.key_comparison_bound()
    }
}

/// Deterministic key comparison bound for `k` keys in one object.
///
/// Computes `ceil(log2(k + 1))` directly from the bit length of `k` without
/// adding one, so `key_count == usize::MAX` cannot overflow.
pub fn key_comparison_bound(key_count: usize) -> usize {
    let ceiling = if key_count == 0 {
        0
    } else {
        (usize::BITS - key_count.leading_zeros()) as usize
    };
    4usize
        .saturating_mul(key_count)
        .saturating_mul(ceiling)
        .saturating_add(8)
}

/// Work instrumentation collected while decoding one record.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JsonWorkReport {
    pub objects: Vec<JsonObjectWork>,
}

/// Streaming transcript-policy flags accumulated from the decoded string
/// values of one complete diagnostic record. Object keys are excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JsonTranscriptPolicy {
    /// A decoded string value contained an ASCII-case-insensitive `sorry`.
    pub admission: bool,
    /// A decoded string value contained `: error:` anywhere, or `error:` at the
    /// start of the value or after leading whitespace on one of its decoded
    /// lines.
    pub error_marker: bool,
}

impl JsonTranscriptPolicy {
    fn observe_value(&mut self, value: &str) {
        if !self.admission && ascii_contains_case_insensitive(value, b"sorry") {
            self.admission = true;
        }
        if !self.error_marker && decoded_value_has_error_marker(value) {
            self.error_marker = true;
        }
    }
}

fn ascii_contains_case_insensitive(haystack: &str, needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

fn ascii_starts_with_case_insensitive(text: &str, prefix: &[u8]) -> bool {
    text.as_bytes()
        .get(..prefix.len())
        .is_some_and(|window| window.eq_ignore_ascii_case(prefix))
}

fn decoded_value_has_error_marker(value: &str) -> bool {
    if ascii_contains_case_insensitive(value, b": error:") {
        return true;
    }
    value.split(['\n', '\r']).any(|line| {
        let trimmed = line.trim_start_matches(|ch: char| ch.is_whitespace());
        ascii_starts_with_case_insensitive(trimmed, b"error:")
    })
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

/// Decode the string value of `key` from a single complete JSON diagnostic
/// record using the strict top-level decoder. Missing keys, non-string values,
/// duplicate keys, malformed JSON and non-JSON whitespace all yield `None`.
pub fn decode_json_string_value(line: &str, key: &str) -> Option<String> {
    decode_top_level_string_field(line, key).ok().flatten()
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
/// The record must be exactly one complete JSON value with only JSON
/// whitespace (space, tab, CR, LF) before and after it. Keys must be unique in
/// every object at every depth; null escapes are compared by decoded value.
/// Top-level keys are the keys at depth 1 (nested objects never contribute
/// fields). When the requested key is present its value must be a JSON string
/// (decoded with the strict string grammar) or the record is
/// [`JsonRecordError::NotDiagnostic`], deferred until the whole document has
/// structurally validated. A missing key yields `Ok(None)` after the entire
/// object validates.
///
/// The parser is iterative and accepts at most [`JSON_MAX_DEPTH`] simultaneously
/// open containers including the root. The first left-to-right structural
/// error wins; duplicate keys are reported the moment the duplicate key is
/// read, before its value is parsed.
pub fn decode_top_level_string_field(
    record: &str,
    key: &str,
) -> Result<Option<String>, JsonRecordError> {
    decode_top_level_string_field_with_work(record, key).0
}

/// Decode a top-level string field and return the deterministic key-comparison
/// work report of the validated objects.
pub fn decode_top_level_string_field_with_work(
    record: &str,
    key: &str,
) -> (Result<Option<String>, JsonRecordError>, JsonWorkReport) {
    let mut parser = Parser::new(record);
    let result = parser
        .parse_record(&[key])
        .map(|mut values| values.pop().unwrap_or(None));
    (
        result,
        JsonWorkReport {
            objects: parser.work,
        },
    )
}

/// Decode selected top-level string fields and return the streaming
/// transcript-policy flags accumulated from every decoded string value only
/// after the complete record structure validates. Missing fields return
/// `Ok(None)`; non-string requested fields return `Err(NotDiagnostic)`.
#[cfg(any(feature = "std", test))]
pub(crate) fn decode_top_level_string_fields_with_policy(
    record: &str,
    keys: &[&str],
) -> Result<(Vec<Option<String>>, JsonTranscriptPolicy), JsonRecordError> {
    let mut parser = Parser::new(record);
    let values = parser.parse_record(keys)?;
    Ok((values, parser.policy))
}

fn malformed(reason: &'static str) -> JsonRecordError {
    JsonRecordError::Malformed { reason }
}

fn is_json_whitespace(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\r' | '\n')
}

struct CountedKey {
    text: String,
    comparisons: Rc<Cell<usize>>,
}

impl CountedKey {
    fn new(text: String, comparisons: Rc<Cell<usize>>) -> Self {
        Self { text, comparisons }
    }

    fn count(&self) {
        let current = self.comparisons.get();
        self.comparisons.set(current.saturating_add(1));
    }
}

impl PartialEq for CountedKey {
    fn eq(&self, other: &Self) -> bool {
        self.count();
        self.text == other.text
    }
}

impl Eq for CountedKey {}

impl PartialOrd for CountedKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CountedKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.count();
        self.text.cmp(&other.text)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArrayState {
    FirstOrEnd,
    Value,
    CommaOrEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ObjectState {
    FirstKeyOrEnd,
    Key,
    Colon,
    Value,
    CommaOrEnd,
}

enum Frame {
    Array {
        state: ArrayState,
    },
    Object {
        state: ObjectState,
        keys: BTreeSet<CountedKey>,
        comparisons: Rc<Cell<usize>>,
        depth: usize,
        is_root: bool,
        requested_index: Option<usize>,
    },
}

enum ValueStart {
    Scalar {
        is_string: bool,
        string_value: Option<String>,
    },
    Opened,
}

struct Parser<'a> {
    input: &'a str,
    pos: usize,
    work: Vec<JsonObjectWork>,
    policy: JsonTranscriptPolicy,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            work: Vec::new(),
            policy: JsonTranscriptPolicy::default(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn at_end(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(is_json_whitespace) {
            self.pos += 1;
        }
    }

    fn parse_record(
        &mut self,
        requested_keys: &[&str],
    ) -> Result<Vec<Option<String>>, JsonRecordError> {
        let mut stack: Vec<Frame> = Vec::new();
        let mut root_started = false;
        let mut root_done = false;
        let mut root_is_object = false;
        let mut requested_values: Vec<Option<String>> =
            (0..requested_keys.len()).map(|_| None).collect();
        let mut requested_non_string = false;

        loop {
            if root_done {
                self.skip_ws();
                if !self.at_end() {
                    return Err(malformed("trailing text"));
                }
                break;
            }
            if stack.is_empty() {
                if !root_started {
                    root_started = true;
                    match self.parse_value_start(&mut stack, true)? {
                        ValueStart::Scalar { .. } => {
                            root_is_object = false;
                            root_done = true;
                        }
                        ValueStart::Opened => {
                            root_is_object = matches!(stack.last(), Some(Frame::Object { .. }));
                        }
                    }
                    continue;
                }
                return Err(malformed("missing root value"));
            }

            let top = stack.len() - 1;
            match &stack[top] {
                Frame::Array { state } => match *state {
                    ArrayState::FirstOrEnd => {
                        self.skip_ws();
                        match self.peek() {
                            Some(']') => {
                                self.bump();
                                if self.close_container(&mut stack) {
                                    root_done = true;
                                }
                            }
                            Some(_) => set_array_state(&mut stack, top, ArrayState::Value),
                            None => return Err(JsonRecordError::Incomplete),
                        }
                    }
                    ArrayState::Value => match self.parse_value_start(&mut stack, false)? {
                        ValueStart::Scalar { .. } => {
                            set_array_state(&mut stack, top, ArrayState::CommaOrEnd);
                        }
                        ValueStart::Opened => {}
                    },
                    ArrayState::CommaOrEnd => {
                        self.skip_ws();
                        match self.peek() {
                            Some(',') => {
                                self.bump();
                                set_array_state(&mut stack, top, ArrayState::Value);
                            }
                            Some(']') => {
                                self.bump();
                                if self.close_container(&mut stack) {
                                    root_done = true;
                                }
                            }
                            Some(_) => return Err(malformed("missing separator")),
                            None => return Err(JsonRecordError::Incomplete),
                        }
                    }
                },
                Frame::Object {
                    state,
                    is_root,
                    requested_index,
                    ..
                } => {
                    let state = *state;
                    let is_root = *is_root;
                    let requested_index = *requested_index;
                    match state {
                        ObjectState::FirstKeyOrEnd => {
                            self.skip_ws();
                            match self.peek() {
                                Some('}') => {
                                    self.bump();
                                    if self.close_container(&mut stack) {
                                        root_done = true;
                                    }
                                }
                                Some('"') => {
                                    self.parse_object_key(&mut stack, requested_keys)?;
                                }
                                Some(_) => return Err(malformed("expected object key")),
                                None => return Err(JsonRecordError::Incomplete),
                            }
                        }
                        ObjectState::Key => {
                            self.skip_ws();
                            match self.peek() {
                                Some('"') => {
                                    self.parse_object_key(&mut stack, requested_keys)?;
                                }
                                Some(_) => return Err(malformed("expected object key")),
                                None => return Err(JsonRecordError::Incomplete),
                            }
                        }
                        ObjectState::Colon => {
                            self.skip_ws();
                            match self.peek() {
                                Some(':') => {
                                    self.bump();
                                    set_object_state(&mut stack, top, ObjectState::Value);
                                }
                                Some(_) => return Err(malformed("missing colon")),
                                None => return Err(JsonRecordError::Incomplete),
                            }
                        }
                        ObjectState::Value => {
                            let requested_here = is_root.then_some(requested_index).flatten();
                            match self.parse_value_start(&mut stack, false)? {
                                ValueStart::Scalar {
                                    is_string,
                                    string_value,
                                } => {
                                    if let Some(index) = requested_here {
                                        if is_string {
                                            requested_values[index] = string_value;
                                        } else {
                                            requested_non_string = true;
                                        }
                                    }
                                    set_object_state(&mut stack, top, ObjectState::CommaOrEnd);
                                    clear_object_requested(&mut stack, top);
                                }
                                ValueStart::Opened => {
                                    if requested_here.is_some() {
                                        requested_non_string = true;
                                    }
                                    clear_object_requested(&mut stack, top);
                                }
                            }
                        }
                        ObjectState::CommaOrEnd => {
                            self.skip_ws();
                            match self.peek() {
                                Some(',') => {
                                    self.bump();
                                    set_object_state(&mut stack, top, ObjectState::Key);
                                }
                                Some('}') => {
                                    self.bump();
                                    if self.close_container(&mut stack) {
                                        root_done = true;
                                    }
                                }
                                Some(_) => return Err(malformed("missing separator")),
                                None => return Err(JsonRecordError::Incomplete),
                            }
                        }
                    }
                }
            }
        }

        if !root_is_object || requested_non_string {
            return Err(JsonRecordError::NotDiagnostic);
        }
        Ok(requested_values)
    }

    fn parse_value_start(
        &mut self,
        stack: &mut Vec<Frame>,
        is_root: bool,
    ) -> Result<ValueStart, JsonRecordError> {
        self.skip_ws();
        let Some(ch) = self.peek() else {
            return Err(JsonRecordError::Incomplete);
        };
        match ch {
            '"' => {
                let value = self.parse_string()?;
                self.policy.observe_value(&value);
                Ok(ValueStart::Scalar {
                    is_string: true,
                    string_value: Some(value),
                })
            }
            't' => {
                self.parse_literal("true")?;
                Ok(ValueStart::Scalar {
                    is_string: false,
                    string_value: None,
                })
            }
            'f' => {
                self.parse_literal("false")?;
                Ok(ValueStart::Scalar {
                    is_string: false,
                    string_value: None,
                })
            }
            'n' => {
                self.parse_literal("null")?;
                Ok(ValueStart::Scalar {
                    is_string: false,
                    string_value: None,
                })
            }
            '-' | '0'..='9' => {
                self.parse_number()?;
                Ok(ValueStart::Scalar {
                    is_string: false,
                    string_value: None,
                })
            }
            '{' => {
                let depth = stack.len() + 1;
                if depth > JSON_MAX_DEPTH {
                    return Err(JsonRecordError::DepthExceeded { depth });
                }
                self.bump();
                stack.push(Frame::Object {
                    state: ObjectState::FirstKeyOrEnd,
                    keys: BTreeSet::new(),
                    comparisons: Rc::new(Cell::new(0)),
                    depth,
                    is_root,
                    requested_index: None,
                });
                Ok(ValueStart::Opened)
            }
            '[' => {
                let depth = stack.len() + 1;
                if depth > JSON_MAX_DEPTH {
                    return Err(JsonRecordError::DepthExceeded { depth });
                }
                self.bump();
                stack.push(Frame::Array {
                    state: ArrayState::FirstOrEnd,
                });
                Ok(ValueStart::Opened)
            }
            _ => Err(malformed("expected value")),
        }
    }

    fn parse_object_key(
        &mut self,
        stack: &mut [Frame],
        requested_keys: &[&str],
    ) -> Result<(), JsonRecordError> {
        self.skip_ws();
        if self.peek() != Some('"') {
            return Err(malformed("expected object key"));
        }
        let field = self.parse_string()?;
        let top = stack.len() - 1;
        if let Frame::Object {
            state,
            keys,
            comparisons,
            is_root,
            requested_index,
            ..
        } = &mut stack[top]
        {
            *requested_index = if *is_root {
                requested_keys.iter().position(|key| *key == field.as_str())
            } else {
                None
            };
            let key = CountedKey::new(field, Rc::clone(comparisons));
            if !keys.insert(key) {
                return Err(JsonRecordError::Duplicate);
            }
            *state = ObjectState::Colon;
        }
        Ok(())
    }

    fn close_container(&mut self, stack: &mut Vec<Frame>) -> bool {
        let frame = stack.pop().expect("container frame");
        if let Frame::Object {
            keys,
            comparisons,
            depth,
            ..
        } = frame
        {
            self.work.push(JsonObjectWork {
                depth,
                key_count: keys.len(),
                key_comparisons: comparisons.get(),
            });
        }
        if let Some(parent) = stack.last_mut() {
            match parent {
                Frame::Array { state } => *state = ArrayState::CommaOrEnd,
                Frame::Object {
                    state,
                    requested_index,
                    ..
                } => {
                    *state = ObjectState::CommaOrEnd;
                    *requested_index = None;
                }
            }
            false
        } else {
            true
        }
    }

    fn parse_literal(&mut self, word: &str) -> Result<(), JsonRecordError> {
        if !self.input[self.pos..].starts_with(word) {
            return Err(malformed("invalid literal"));
        }
        self.pos += word.len();
        match self.peek() {
            None => Ok(()),
            Some(ch) if is_json_whitespace(ch) || matches!(ch, ',' | ']' | '}') => Ok(()),
            Some(_) => Err(malformed("invalid literal")),
        }
    }

    fn parse_number(&mut self) -> Result<(), JsonRecordError> {
        if self.peek() == Some('-') {
            self.bump();
        }
        match self.peek() {
            Some('0') => {
                self.bump();
                if self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                    return Err(malformed("leading zero"));
                }
            }
            Some('1'..='9') => {
                self.bump();
                while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                    self.bump();
                }
            }
            _ => return Err(malformed("invalid number")),
        }
        if self.peek() == Some('.') {
            self.bump();
            if !self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                return Err(malformed("invalid fraction"));
            }
            while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                self.bump();
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.bump();
            if matches!(self.peek(), Some('+' | '-')) {
                self.bump();
            }
            if !self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                return Err(malformed("invalid exponent"));
            }
            while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                self.bump();
            }
        }
        match self.peek() {
            None => Ok(()),
            Some(ch) if is_json_whitespace(ch) || matches!(ch, ',' | ']' | '}') => Ok(()),
            Some(_) => Err(malformed("invalid number")),
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonRecordError> {
        if self.peek() != Some('"') {
            return Err(malformed("expected string"));
        }
        self.bump();
        let mut out = String::new();
        loop {
            let Some(ch) = self.bump() else {
                return Err(JsonRecordError::Incomplete);
            };
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let Some(escape) = self.bump() else {
                        return Err(JsonRecordError::Incomplete);
                    };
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
                            let high = self.parse_hex4()?;
                            let code_point = if (0xD800..=0xDBFF).contains(&high) {
                                match self.bump() {
                                    Some('\\') => {}
                                    None => return Err(JsonRecordError::Incomplete),
                                    Some(_) => return Err(malformed("invalid escape")),
                                }
                                match self.bump() {
                                    Some('u') => {}
                                    None => return Err(JsonRecordError::Incomplete),
                                    Some(_) => return Err(malformed("invalid escape")),
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(malformed("invalid surrogate"));
                                }
                                0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
                            } else if (0xDC00..=0xDFFF).contains(&high) {
                                return Err(malformed("unpaired surrogate"));
                            } else {
                                high
                            };
                            let Some(decoded) = char::from_u32(code_point) else {
                                return Err(malformed("invalid unicode"));
                            };
                            out.push(decoded);
                        }
                        _ => return Err(malformed("invalid escape")),
                    }
                }
                ch if (ch as u32) < 0x20 => {
                    return Err(malformed("control character"));
                }
                ch => out.push(ch),
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, JsonRecordError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let Some(ch) = self.bump() else {
                return Err(JsonRecordError::Incomplete);
            };
            if !ch.is_ascii_hexdigit() {
                return Err(malformed("invalid unicode escape"));
            }
            let digit = ch.to_digit(16).expect("ascii hex digit");
            value = (value << 4) | digit;
        }
        Ok(value)
    }
}

fn set_array_state(stack: &mut [Frame], top: usize, state: ArrayState) {
    if let Frame::Array { state: current } = &mut stack[top] {
        *current = state;
    }
}

fn set_object_state(stack: &mut [Frame], top: usize, state: ObjectState) {
    if let Frame::Object { state: current, .. } = &mut stack[top] {
        *current = state;
    }
}

fn clear_object_requested(stack: &mut [Frame], top: usize) {
    if let Frame::Object {
        requested_index, ..
    } = &mut stack[top]
    {
        *requested_index = None;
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
    #[cfg(not(feature = "std"))]
    use alloc::format;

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
    fn strict_parser_counts_actual_key_comparisons_within_bound() {
        let mut record = String::from(r#"{"severity":"info","message":"ok""#);
        for index in 0..128 {
            record.push_str(&format!(r#","k{index}":{index}"#));
        }
        record.push('}');
        let (decoded, work) = decode_top_level_string_field_with_work(&record, "severity");
        assert_eq!(decoded, Ok(Some("info".into())));
        assert_eq!(work.objects.len(), 1);
        let object = work.objects[0];
        assert_eq!(object.depth, 1);
        assert_eq!(object.key_count, 130);
        assert!(object.key_comparisons > 0);
        assert!(object.within_bound(), "{object:?}");
        assert!(object.key_comparisons <= key_comparison_bound(object.key_count));
    }

    #[test]
    fn key_comparison_bound_handles_usize_max_without_overflow() {
        assert_eq!(key_comparison_bound(usize::MAX), usize::MAX);
        let object = JsonObjectWork {
            depth: 1,
            key_count: usize::MAX,
            key_comparisons: usize::MAX,
        };
        assert!(object.within_bound());
    }

    #[test]
    fn strict_parser_rejects_malformed_numbers_whitespace_and_duplicates() {
        assert!(matches!(
            decode_top_level_string_field(r#"{"severity":"info","n":-}"#, "severity"),
            Err(JsonRecordError::Malformed { .. })
        ));
        assert!(matches!(
            decode_top_level_string_field("\u{00a0}{\"severity\":\"info\"}", "severity"),
            Err(JsonRecordError::Malformed { .. })
        ));
        assert_eq!(
            decode_top_level_string_field(
                r#"{"severity":"info","\u0073everity":"error"}"#,
                "severity"
            ),
            Err(JsonRecordError::Duplicate)
        );
        assert_eq!(
            decode_top_level_string_field("[]", "severity"),
            Err(JsonRecordError::NotDiagnostic)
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

    #[test]
    fn streaming_policy_observes_values_not_keys_and_decodes_escapes() {
        let (values, policy) = decode_top_level_string_fields_with_policy(
            r#"{"severity":"info","message":"ok","sorry":"benign","error:":"benign"}"#,
            &["severity"],
        )
        .expect("valid record");
        assert_eq!(values[0].as_deref(), Some("info"));
        assert_eq!(policy, JsonTranscriptPolicy::default());

        let (_, policy) = decode_top_level_string_fields_with_policy(
            r#"{"severity":"warning","message":"ok","data":{"note":"\u0073orry"}}"#,
            &["severity"],
        )
        .expect("valid nested record");
        assert!(policy.admission);
        assert!(!policy.error_marker);

        let (_, policy) = decode_top_level_string_fields_with_policy(
            r#"{"severity":"warning","message":"ok\n  ERROR: failed"}"#,
            &["severity"],
        )
        .expect("valid multiline record");
        assert!(!policy.admission);
        assert!(policy.error_marker);

        let (values, policy) = decode_top_level_string_fields_with_policy(
            r#"{"severity":"info","message":"prefix: ERROR: suffix","aux":"sorry"}"#,
            &["severity", "message"],
        )
        .expect("valid two-field record");
        assert_eq!(values[0].as_deref(), Some("info"));
        assert_eq!(values[1].as_deref(), Some("prefix: ERROR: suffix"));
        assert!(policy.admission);
        assert!(policy.error_marker);
    }

    #[test]
    fn streaming_policy_is_not_returned_for_malformed_records() {
        assert!(matches!(
            decode_top_level_string_fields_with_policy(
                r#"{"severity":"info","message":"sorry","bad":-}"#,
                &["severity"]
            ),
            Err(JsonRecordError::Malformed { .. })
        ));
        assert!(matches!(
            decode_top_level_string_fields_with_policy(
                r#"[{"severity":"info","message":"error: sorry"}]"#,
                &["severity"]
            ),
            Err(JsonRecordError::NotDiagnostic)
        ));
    }

    #[test]
    fn generic_missing_and_non_string_field_semantics_are_preserved() {
        assert_eq!(
            decode_top_level_string_field(r#"{"severity":"info"}"#, "message"),
            Ok(None)
        );
        assert_eq!(
            decode_top_level_string_field(r#"{"severity":"info","message":"ok"}"#, "absent"),
            Ok(None)
        );
        assert_eq!(
            decode_top_level_string_field(r#"{"severity":false}"#, "severity"),
            Err(JsonRecordError::NotDiagnostic)
        );
    }
}
