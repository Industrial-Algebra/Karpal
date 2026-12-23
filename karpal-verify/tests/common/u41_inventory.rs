// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! U41 source inventory scanner: brace-aware lexical scopes, body-bearing
//! helper propagation, construction and execution sites. Included only by the
//! discipline controls test file.

#![allow(dead_code)]

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RawSite {
    pub file: String,
    pub scope: String,
    pub line: usize,
    pub offset: usize,
}

#[derive(Debug, Clone)]
pub struct FunctionInfo {
    pub name: String,
    pub qualname: String,
    pub params: Vec<String>,
    pub start: usize,
    pub end: usize,
    pub body_start: usize,
}

#[derive(Debug, Clone)]
struct StringLiteral {
    start: usize,
    end: usize,
    content: String,
}

struct ScannedSource<'a> {
    source: &'a str,
    literals: Vec<StringLiteral>,
    code_mask: Vec<bool>,
    line_starts: Vec<usize>,
}

fn line_of(line_starts: &[usize], offset: usize) -> usize {
    match line_starts.binary_search(&offset) {
        Ok(index) => index + 1,
        Err(index) => index,
    }
}

fn decode_escape(bytes: &[u8], i: &mut usize, out: &mut String) {
    if *i + 1 >= bytes.len() {
        *i += 1;
        return;
    }
    let escaped = bytes[*i + 1];
    match escaped {
        b'n' => {
            out.push('\n');
            *i += 2;
        }
        b'r' => {
            out.push('\r');
            *i += 2;
        }
        b't' => {
            out.push('\t');
            *i += 2;
        }
        b'0' => {
            out.push('\0');
            *i += 2;
        }
        b'\\' => {
            out.push('\\');
            *i += 2;
        }
        b'"' => {
            out.push('"');
            *i += 2;
        }
        b'\'' => {
            out.push('\'');
            *i += 2;
        }
        b'x' if *i + 3 < bytes.len() => {
            let hex = &bytes[*i + 2..*i + 4];
            if let Ok(text) = std::str::from_utf8(hex)
                && let Ok(value) = u8::from_str_radix(text, 16)
            {
                out.push(value as char);
                *i += 4;
                return;
            }
            out.push('x');
            *i += 2;
        }
        b'u' if *i + 2 < bytes.len() && bytes[*i + 2] == b'{' => {
            if let Some(relative) = bytes[*i + 3..].iter().position(|byte| *byte == b'}') {
                let end = *i + 3 + relative;
                if let Ok(text) = std::str::from_utf8(&bytes[*i + 3..end])
                    && let Ok(value) = u32::from_str_radix(text, 16)
                    && let Some(ch) = char::from_u32(value)
                {
                    out.push(ch);
                    *i = end + 1;
                    return;
                }
            }
            out.push('u');
            *i += 2;
        }
        _ => {
            out.push(escaped as char);
            *i += 2;
        }
    }
}

fn scan_source(source: &str) -> ScannedSource<'_> {
    let bytes = source.as_bytes();
    let mut literals = Vec::new();
    let mut code_mask = vec![true; bytes.len()];
    let mut line_starts = vec![0usize];
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            line_starts.push(index + 1);
        }
    }
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"//") {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            for mask in &mut code_mask[start..i] {
                *mask = false;
            }
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            let start = i;
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            for mask in &mut code_mask[start..i.min(bytes.len())] {
                *mask = false;
            }
            continue;
        }
        let raw_prefix = if bytes[i] == b'r' {
            Some(i + 1)
        } else if bytes[i] == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'r' {
            Some(i + 2)
        } else {
            None
        };
        if let Some(mut k) = raw_prefix {
            let mut hashes = 0usize;
            while k < bytes.len() && bytes[k] == b'#' {
                hashes += 1;
                k += 1;
            }
            if k < bytes.len() && bytes[k] == b'"' {
                let start = i;
                let content_start = k + 1;
                let mut j = content_start;
                let mut found_end = None;
                while j < bytes.len() {
                    if bytes[j] == b'"' {
                        let mut closing = 0usize;
                        while closing < hashes
                            && j + 1 + closing < bytes.len()
                            && bytes[j + 1 + closing] == b'#'
                        {
                            closing += 1;
                        }
                        if closing == hashes {
                            found_end = Some(j + 1 + hashes);
                            break;
                        }
                    }
                    j += 1;
                }
                let end = found_end.unwrap_or(bytes.len());
                let content_end = if found_end.is_some() {
                    end - 1 - hashes
                } else {
                    bytes.len()
                };
                let content = source[content_start..content_end.max(content_start)].to_string();
                literals.push(StringLiteral {
                    start,
                    end,
                    content,
                });
                for mask in &mut code_mask[start..end] {
                    *mask = false;
                }
                i = end;
                continue;
            }
        }
        let normal_prefix = if bytes[i] == b'"' {
            Some(i + 1)
        } else if bytes[i] == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'"' {
            Some(i + 2)
        } else {
            None
        };
        if let Some(mut j) = normal_prefix {
            let start = i;
            let mut content = String::new();
            let mut end = bytes.len();
            while j < bytes.len() {
                if bytes[j] == b'\\' {
                    let mut cursor = j;
                    decode_escape(bytes, &mut cursor, &mut content);
                    j = cursor;
                    continue;
                }
                if bytes[j] == b'"' {
                    end = j + 1;
                    break;
                }
                if let Some(ch) = source[j..].chars().next() {
                    content.push(ch);
                    j += ch.len_utf8();
                } else {
                    j += 1;
                }
            }
            literals.push(StringLiteral {
                start,
                end,
                content,
            });
            for mask in &mut code_mask[start..end] {
                *mask = false;
            }
            i = end;
            continue;
        }
        if bytes[i] == b'\'' {
            let start = i;
            if i + 1 < bytes.len() && bytes[i + 1] != b'\\' && bytes[i + 1] != b'\'' {
                if i + 2 < bytes.len() && bytes[i + 2] == b'\'' {
                    for mask in &mut code_mask[start..i + 3] {
                        *mask = false;
                    }
                    i += 3;
                    continue;
                }
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < bytes.len() {
                if bytes[j] == b'\\' {
                    j += 2;
                    continue;
                }
                if bytes[j] == b'\'' {
                    j += 1;
                    break;
                }
                j += 1;
            }
            for mask in &mut code_mask[start..j.min(bytes.len())] {
                *mask = false;
            }
            i = j;
            continue;
        }
        i += 1;
    }
    ScannedSource {
        source,
        literals,
        code_mask,
        line_starts,
    }
}

fn is_ident_start(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphabetic()
}

fn is_ident_char(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric()
}

fn find_call_arg_ranges(
    scanned: &ScannedSource<'_>,
    open_paren: usize,
) -> Option<Vec<(usize, usize)>> {
    let bytes = scanned.source.as_bytes();
    let mut depth = 0usize;
    let mut arg_start = open_paren + 1;
    let mut ranges = Vec::new();
    let mut i = open_paren;
    while i < bytes.len() {
        if let Some(literal) = scanned.literals.iter().find(|literal| literal.start == i) {
            i = literal.end;
            continue;
        }
        if !scanned.code_mask[i] {
            i += 1;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    ranges.push((arg_start, i));
                    return Some(ranges);
                }
            }
            b',' if depth == 1 => {
                ranges.push((arg_start, i));
                arg_start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn literal_inside(scanned: &ScannedSource<'_>, start: usize, end: usize) -> Option<usize> {
    scanned
        .literals
        .iter()
        .find(|literal| literal.start >= start && literal.end <= end)
        .map(|literal| literal.start)
}

fn skip_method_into(source: &str, mut pos: usize, code_mask: &[bool]) -> usize {
    loop {
        while pos < source.len()
            && code_mask.get(pos).copied().unwrap_or(false)
            && source.as_bytes()[pos].is_ascii_whitespace()
        {
            pos += 1;
        }
        if source[pos..].starts_with(".into()") {
            pos += ".into()".len();
            continue;
        }
        return pos;
    }
}

fn find_call_close(scanned: &ScannedSource<'_>, open_paren: usize) -> Option<usize> {
    let bytes = scanned.source.as_bytes();
    let mut depth = 0usize;
    let mut i = open_paren;
    while i < bytes.len() {
        if let Some(literal) = scanned.literals.iter().find(|literal| literal.start == i) {
            i = literal.end;
            continue;
        }
        if !scanned.code_mask[i] {
            i += 1;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn expression_until_separator(scanned: &ScannedSource<'_>, start: usize) -> (usize, usize) {
    let bytes = scanned.source.as_bytes();
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        if let Some(literal) = scanned.literals.iter().find(|literal| literal.start == i) {
            i = literal.end;
            continue;
        }
        if !scanned.code_mask[i] {
            i += 1;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                if depth == 0 {
                    return (start, i);
                }
                depth -= 1;
            }
            b',' if depth == 0 => return (start, i),
            _ => {}
        }
        i += 1;
    }
    (start, i)
}

// ---------------------------------------------------------------------------
// Brace-aware lexical scopes and body-bearing helper dataflow
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct ItemScope {
    name: String,
    start: usize,
    end: usize,
}

fn read_ident(bytes: &[u8], mut i: usize) -> (String, usize) {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < bytes.len() && is_ident_start(bytes[i]) {
        i += 1;
        while i < bytes.len() && is_ident_char(bytes[i]) {
            i += 1;
        }
        return (String::from_utf8_lossy(&bytes[start..i]).into_owned(), i);
    }
    (String::new(), i)
}

fn skip_code_ws(bytes: &[u8], code_mask: &[bool], mut i: usize) -> usize {
    while i < bytes.len()
        && (!code_mask.get(i).copied().unwrap_or(false) || bytes[i].is_ascii_whitespace())
    {
        i += 1;
    }
    i
}

#[derive(Clone)]
enum FrameKind {
    Function(usize),
    Impl(String),
    Other,
}

struct Frame {
    kind: FrameKind,
    open: usize,
}

fn parse_param_names(scanned: &ScannedSource<'_>, open: usize) -> Vec<String> {
    let mut names = Vec::new();
    let Some(close) = find_call_close(scanned, open) else {
        return names;
    };
    let Some(ranges) = find_call_arg_ranges(scanned, open) else {
        return names;
    };
    let _ = close;
    for (a, b) in ranges {
        let part = &scanned.source[a..b];
        if part.trim().is_empty() {
            continue;
        }
        if let Some(colon) = part.find(':') {
            let before = &part[..colon];
            let mut last = String::new();
            let bytes = before.as_bytes();
            let mut i = 0usize;
            while i < bytes.len() {
                if is_ident_start(bytes[i]) {
                    let start = i;
                    i += 1;
                    while i < bytes.len() && is_ident_char(bytes[i]) {
                        i += 1;
                    }
                    last = before[start..i].to_string();
                } else {
                    i += 1;
                }
            }
            if !last.is_empty() && last != "mut" {
                names.push(last);
            }
        }
    }
    names
}

fn parse_functions(
    source: &str,
    scanned: &ScannedSource<'_>,
) -> (Vec<FunctionInfo>, Vec<ItemScope>) {
    let bytes = source.as_bytes();
    let mut functions: Vec<FunctionInfo> = Vec::new();
    let mut items: Vec<ItemScope> = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    let mut pending_fn: Option<usize> = None;
    let mut pending_fn_brace: Option<usize> = None;
    let mut pending_impl: Option<(String, usize)> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        if !scanned.code_mask[i] {
            i += 1;
            continue;
        }
        let b = bytes[i];
        if is_ident_start(b) {
            let start = i;
            i += 1;
            while i < bytes.len() && scanned.code_mask[i] && is_ident_char(bytes[i]) {
                i += 1;
            }
            let word = &source[start..i];
            if word == "fn" {
                let (name, after_name) = read_ident(bytes, i);
                if !name.is_empty() {
                    // Find the next top-level '{' or ';' after the signature.
                    let mut j = after_name;
                    let mut paren = 0i32;
                    let mut bracket = 0i32;
                    let mut brace_at = None;
                    while j < bytes.len() {
                        if !scanned.code_mask[j] {
                            j += 1;
                            continue;
                        }
                        match bytes[j] {
                            b'(' => paren += 1,
                            b')' => paren -= 1,
                            b'[' => bracket += 1,
                            b']' => bracket -= 1,
                            b'{' if paren == 0 && bracket == 0 => {
                                brace_at = Some(j);
                                break;
                            }
                            b';' if paren == 0 && bracket == 0 => {
                                break;
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                    if let Some(brace) = brace_at {
                        let params = if let Some(paren_rel) = source[after_name..brace].find('(') {
                            parse_param_names(scanned, after_name + paren_rel)
                        } else {
                            Vec::new()
                        };
                        let impl_type = stack.iter().rev().find_map(|frame| match &frame.kind {
                            FrameKind::Impl(name) => Some(name.clone()),
                            _ => None,
                        });
                        let qualname = match impl_type {
                            Some(kind) => format!("{kind}::{name}"),
                            None => name.clone(),
                        };
                        let idx = functions.len();
                        functions.push(FunctionInfo {
                            name,
                            qualname,
                            params,
                            start,
                            end: bytes.len(),
                            body_start: brace,
                        });
                        pending_fn = Some(idx);
                        pending_fn_brace = Some(brace);
                    }
                }
                continue;
            }
            if word == "impl" {
                let mut j = i;
                let mut last_ident = String::new();
                let mut brace_at = None;
                while j < bytes.len() {
                    if !scanned.code_mask[j] {
                        j += 1;
                        continue;
                    }
                    match bytes[j] {
                        b'{' => {
                            brace_at = Some(j);
                            break;
                        }
                        b';' => break,
                        _ if is_ident_start(bytes[j]) => {
                            let (ident, next) = read_ident(bytes, j);
                            if !ident.is_empty() && ident != "for" && ident != "where" {
                                last_ident = ident;
                            }
                            j = next;
                            continue;
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if let Some(brace) = brace_at {
                    let name = if last_ident.is_empty() {
                        "Impl".to_string()
                    } else {
                        last_ident
                    };
                    pending_impl = Some((name, brace));
                }
                continue;
            }
            if word == "const" || word == "static" {
                let (name, after_name) = read_ident(bytes, i);
                if !name.is_empty() {
                    let mut j = after_name;
                    let mut paren = 0i32;
                    let mut brace = 0i32;
                    let mut end = None;
                    while j < bytes.len() {
                        if !scanned.code_mask[j] {
                            j += 1;
                            continue;
                        }
                        match bytes[j] {
                            b'(' => paren += 1,
                            b')' => paren -= 1,
                            b'{' => brace += 1,
                            b'}' => brace -= 1,
                            b';' if paren == 0 && brace == 0 => {
                                end = Some(j);
                                break;
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                    if let Some(e) = end {
                        items.push(ItemScope {
                            name: format!("{word} {name}"),
                            start,
                            end: e,
                        });
                    }
                }
                continue;
            }
            continue;
        }
        if b == b'{' {
            let kind = if pending_fn_brace == Some(i) {
                let idx = pending_fn.take().expect("pending function");
                pending_fn_brace = None;
                FrameKind::Function(idx)
            } else if let Some((name, brace)) = pending_impl.clone() {
                if brace == i {
                    pending_impl = None;
                    FrameKind::Impl(name)
                } else {
                    FrameKind::Other
                }
            } else {
                FrameKind::Other
            };
            stack.push(Frame { kind, open: i });
            i += 1;
            continue;
        }
        if b == b'}' {
            if let Some(frame) = stack.pop() {
                if let FrameKind::Function(idx) = frame.kind {
                    functions[idx].end = i;
                }
                let _ = frame.open;
            }
            i += 1;
            continue;
        }
        i += 1;
    }
    (functions, items)
}

fn scope_for(functions: &[FunctionInfo], items: &[ItemScope], offset: usize) -> String {
    let mut best: Option<&FunctionInfo> = None;
    for func in functions {
        if offset >= func.start && offset <= func.end {
            if best.is_none_or(|current| (func.end - func.start) < (current.end - current.start)) {
                best = Some(func);
            }
        }
    }
    if let Some(func) = best {
        return func.qualname.clone();
    }
    let mut best_item: Option<&ItemScope> = None;
    for item in items {
        if offset >= item.start && offset <= item.end {
            if best_item
                .is_none_or(|current| (item.end - item.start) < (current.end - current.start))
            {
                best_item = Some(item);
            }
        }
    }
    if let Some(item) = best_item {
        return item.name.clone();
    }
    "<module>".to_string()
}

fn identifiers_in(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if is_ident_start(bytes[i]) {
            let start = i;
            i += 1;
            while i < bytes.len() && is_ident_char(bytes[i]) {
                i += 1;
            }
            out.push(text[start..i].to_string());
        } else {
            i += 1;
        }
    }
    out
}

/// Calls in a byte range: (name, open_paren).
fn calls_in(scanned: &ScannedSource<'_>, start: usize, end: usize) -> Vec<(String, usize)> {
    let bytes = scanned.source.as_bytes();
    let mut out = Vec::new();
    let mut i = start;
    while i < end && i < bytes.len() {
        if !scanned.code_mask[i] {
            i += 1;
            continue;
        }
        if !is_ident_start(bytes[i]) {
            i += 1;
            continue;
        }
        let word_start = i;
        i += 1;
        while i < bytes.len() && scanned.code_mask[i] && is_ident_char(bytes[i]) {
            i += 1;
        }
        let word = &scanned.source[word_start..i];
        // Skip paths and method names after ':' or '.'.
        let mut before = word_start;
        while before > start
            && scanned.code_mask[before - 1]
            && bytes[before - 1].is_ascii_whitespace()
        {
            before -= 1;
        }
        if before > start && (bytes[before - 1] == b':' || bytes[before - 1] == b'.') {
            continue;
        }
        let mut j = i;
        while j < end && (!scanned.code_mask[j] || bytes[j].is_ascii_whitespace()) {
            j += 1;
        }
        if j < end && bytes[j] == b'!' {
            continue; // macro
        }
        if j < end && bytes[j] == b'(' {
            if !preceded_by_fn(scanned.source, scanned, word_start) {
                out.push((word.to_string(), j));
            }
        }
    }
    out
}

fn preceded_by_fn(source: &str, scanned: &ScannedSource<'_>, start: usize) -> bool {
    let bytes = source.as_bytes();
    let mut k = start;
    while k > 0 && (!scanned.code_mask[k - 1] || bytes[k - 1].is_ascii_whitespace()) {
        k -= 1;
    }
    let end = k;
    while k > 0 && scanned.code_mask[k - 1] && is_ident_char(bytes[k - 1]) {
        k -= 1;
    }
    k < end && &source[k..end] == "fn"
}

type CallArgs = (String, usize, Vec<(usize, usize)>);

fn literal_ranges_in_calls(scanned: &ScannedSource<'_>) -> Vec<CallArgs> {
    let mut out = Vec::new();
    let bytes = scanned.source.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !scanned.code_mask[i] || !is_ident_start(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len() && scanned.code_mask[i] && is_ident_char(bytes[i]) {
            i += 1;
        }
        let name = &scanned.source[start..i];
        let mut j = i;
        while j < bytes.len() && scanned.code_mask[j] && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b'(' {
            continue;
        }
        if preceded_by_fn(scanned.source, scanned, start) {
            continue;
        }
        if let Some(ranges) = find_call_arg_ranges(scanned, j) {
            out.push((name.to_string(), start, ranges));
        }
        i = j + 1;
    }
    out
}

fn direct_closure_params(
    scanned: &ScannedSource<'_>,
    source: &str,
) -> HashMap<String, HashSet<usize>> {
    let marker_a = {
        let mut v = String::from("#");
        v.push('!');
        v.push_str("/bin/sh");
        v
    };
    let bytes = source.as_bytes();
    let mut map: HashMap<String, HashSet<usize>> = HashMap::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if !scanned.code_mask[i] || !is_ident_start(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len() && scanned.code_mask[i] && is_ident_char(bytes[i]) {
            i += 1;
        }
        if &source[start..i] != "let" {
            continue;
        }
        let (name, after_name) = read_ident(bytes, i);
        if name.is_empty() {
            continue;
        }
        let mut j = skip_code_ws(bytes, &scanned.code_mask, after_name);
        if j < bytes.len() && bytes[j] == b':' {
            // skip type annotation until '='
            while j < bytes.len() && !(scanned.code_mask[j] && bytes[j] == b'=') {
                j += 1;
            }
        }
        if j >= bytes.len() || bytes[j] != b'=' {
            continue;
        }
        j = skip_code_ws(bytes, &scanned.code_mask, j + 1);
        if j < bytes.len() && bytes[j..].starts_with(b"move") {
            j = skip_code_ws(bytes, &scanned.code_mask, j + 4);
        }
        if j >= bytes.len() || bytes[j] != b'|' {
            continue;
        }
        let param_start = j + 1;
        let mut k = param_start;
        while k < bytes.len() && !(scanned.code_mask[k] && bytes[k] == b'|') {
            k += 1;
        }
        if k >= bytes.len() {
            continue;
        }
        let mut params: Vec<String> = Vec::new();
        for piece in source[param_start..k].split(',') {
            let head = piece.split(':').next().unwrap_or("").trim();
            let ids = identifiers_in(head);
            if let Some(last) = ids.last() {
                if last != "mut" {
                    params.push(last.clone());
                }
            }
        }
        let body_start = skip_code_ws(bytes, &scanned.code_mask, k + 1);
        let mut body_end = body_start;
        if body_start < bytes.len() && bytes[body_start] == b'{' {
            let mut depth = 0i32;
            body_end = body_start;
            while body_end < bytes.len() {
                if scanned.code_mask[body_end] {
                    match bytes[body_end] {
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                body_end += 1;
            }
        } else {
            while body_end < bytes.len()
                && !(scanned.code_mask[body_end] && bytes[body_end] == b';')
            {
                body_end += 1;
            }
        }
        for (idx, param) in params.iter().enumerate() {
            let needle = format!("{{{param}}}");
            let hit = scanned.literals.iter().any(|literal| {
                literal.start >= body_start
                    && literal.start <= body_end
                    && literal.content.contains(&needle)
                    && literal.content.contains(&marker_a)
            });
            if hit {
                map.entry(name.clone()).or_default().insert(idx);
            }
        }
        i = k + 1;
    }
    map
}

fn direct_body_params(
    scanned: &ScannedSource<'_>,
    functions: &[FunctionInfo],
) -> HashMap<String, HashSet<usize>> {
    let marker_a = {
        let mut v = String::from("#");
        v.push('!');
        v.push_str("/bin/sh");
        v
    };
    let marker_b = {
        let mut v = String::from("#");
        v.push('!');
        v.push_str("/usr/bin/env python3");
        v
    };
    let mut map: HashMap<String, HashSet<usize>> = HashMap::new();
    for func in functions {
        for (idx, param) in func.params.iter().enumerate() {
            let needle = format!("{{{param}}}");
            let mut hit = false;
            for literal in &scanned.literals {
                if literal.start >= func.body_start
                    && literal.start <= func.end
                    && (literal.content.contains(&needle)
                        || literal.content.contains(&format!("{{{param}:}}")))
                    && (literal.content.contains(&marker_a) || literal.content.contains(&marker_b))
                {
                    hit = true;
                    break;
                }
            }
            if hit {
                map.entry(func.name.clone()).or_default().insert(idx);
            }
        }
    }
    map
}

fn propagate_body_params(
    sources: &[(&PathBuf, String, ScannedSource<'_>, Vec<FunctionInfo>)],
    mut map: HashMap<String, HashSet<usize>>,
) -> HashMap<String, HashSet<usize>> {
    loop {
        let mut changed = false;
        for (_path, _source, scanned, functions) in sources {
            for func in functions {
                let calls = calls_in(scanned, func.body_start, func.end);
                for (name, open) in calls {
                    let Some(indices) = map.get(&name).cloned() else {
                        continue;
                    };
                    let Some(ranges) = find_call_arg_ranges(scanned, open) else {
                        continue;
                    };
                    for idx in indices {
                        if idx >= ranges.len() {
                            continue;
                        }
                        let (a, b) = ranges[idx];
                        let ids = identifiers_in(&scanned.source[a..b]);
                        for ident in ids {
                            if let Some(pos) = func.params.iter().position(|p| *p == ident) {
                                let set = map.entry(func.name.clone()).or_default();
                                if set.insert(pos) {
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    map
}

fn looks_like_script_literal(content: &str) -> bool {
    let text = content.trim_start();
    if text.starts_with("#!") {
        return true;
    }
    let markers = [
        "exit 0",
        "exit $?",
        "exit 43",
        "exit 97",
        "printf ",
        "echo ",
        "cat \"$1\"",
        "cat \"$3\"",
        "touch ",
        "mkdir ",
        "cp \"",
        "grep ",
        "sed ",
        "fx() {",
        "while ",
        "if [ ",
        "case \"$1\"",
        "\nfi\n",
        "sys.exit(",
        "root=${0%/*}",
        "for f in",
    ];
    markers.iter().any(|marker| content.contains(marker))
}

fn binding_expr_range(
    scanned: &ScannedSource<'_>,
    ident: &str,
    before: usize,
    search_start: usize,
) -> Vec<(usize, usize)> {
    let source = scanned.source;
    let bytes = source.as_bytes();
    let mut results = Vec::new();
    let mut i = search_start;
    while i < before && i < bytes.len() {
        if !scanned.code_mask[i] || !is_ident_start(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len() && scanned.code_mask[i] && is_ident_char(bytes[i]) {
            i += 1;
        }
        let word = &source[start..i];
        if word == "let" || word == "const" || word == "static" {
            let (name, mut after) = read_ident(bytes, i);
            // Handle `let mut ident` or pattern bindings.
            let mut bound = name;
            if bound == "mut" {
                let (next, after_mut) = read_ident(bytes, after);
                bound = next;
                after = after_mut;
            }
            if bound == ident
                || identifiers_in(&source[start..after.min(before)])
                    .iter()
                    .any(|id| id == ident)
            {
                // Only treat as binding when this statement actually binds
                // the requested identifier before '='.
                let mut eq = after;
                let mut depth = 0i32;
                while eq < before && eq < bytes.len() {
                    if !scanned.code_mask[eq] {
                        eq += 1;
                        continue;
                    }
                    match bytes[eq] {
                        b'(' | b'[' | b'{' => depth += 1,
                        b')' | b']' | b'}' => depth -= 1,
                        b'=' if depth == 0 && bytes.get(eq + 1) != Some(&b'=') => break,
                        b';' if depth == 0 => break,
                        _ => {}
                    }
                    eq += 1;
                }
                if eq < before && bytes[eq] == b'=' {
                    let expr_start = eq + 1;
                    let mut end = expr_start;
                    let mut depth = 0i32;
                    while end < before && end < bytes.len() {
                        if !scanned.code_mask[end] {
                            end += 1;
                            continue;
                        }
                        match bytes[end] {
                            b'(' | b'[' | b'{' => depth += 1,
                            b')' | b']' | b'}' => depth -= 1,
                            b';' if depth == 0 => break,
                            _ => {}
                        }
                        end += 1;
                    }
                    // Confirm the pattern before '=' mentions ident.
                    let lhs = &source[start..eq];
                    if lhs.contains(ident)
                        && identifiers_in(&source[start..eq])
                            .iter()
                            .any(|id| id == ident)
                    {
                        results.push((expr_start, end));
                    }
                }
            }
        }
        i += 1;
    }
    results
}

fn for_loop_array_range(
    scanned: &ScannedSource<'_>,
    ident: &str,
    before: usize,
    search_start: usize,
) -> Option<(usize, usize)> {
    let source = scanned.source;
    let bytes = source.as_bytes();
    let mut candidates = Vec::new();
    let mut i = search_start;
    while i < before && i < bytes.len() {
        if !scanned.code_mask[i] || !is_ident_start(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len() && scanned.code_mask[i] && is_ident_char(bytes[i]) {
            i += 1;
        }
        if &source[start..i] == "for" {
            let mut j = i;
            let mut in_pos = None;
            while j < before {
                if !scanned.code_mask[j] {
                    j += 1;
                    continue;
                }
                if is_ident_start(bytes[j]) {
                    let id_start = j;
                    j += 1;
                    while j < bytes.len() && scanned.code_mask[j] && is_ident_char(bytes[j]) {
                        j += 1;
                    }
                    if &source[id_start..j] == "in" {
                        in_pos = Some(j);
                        break;
                    }
                    continue;
                }
                j += 1;
            }
            if let Some(in_end) = in_pos {
                let pattern = &source[i..in_end];
                if identifiers_in(pattern).iter().any(|id| id == ident) {
                    let mut k = in_end;
                    while k < before && !(scanned.code_mask[k] && bytes[k] == b'[') {
                        k += 1;
                    }
                    if k < before {
                        let mut depth = 0i32;
                        let mut m = k;
                        while m < before {
                            if !scanned.code_mask[m] {
                                m += 1;
                                continue;
                            }
                            match bytes[m] {
                                b'[' => depth += 1,
                                b']' => {
                                    depth -= 1;
                                    if depth == 0 {
                                        candidates.push((k, m));
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            m += 1;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    candidates.last().copied()
}

#[allow(clippy::too_many_arguments)]
fn resolve_body_literals(
    _source: &str,
    scanned: &ScannedSource<'_>,
    functions: &[FunctionInfo],
    expr_start: usize,
    expr_end: usize,
    before: usize,
    call_offset: usize,
    depth: usize,
    out: &mut Vec<usize>,
) {
    if depth > 6 {
        return;
    }
    let text = scanned.source[expr_start..expr_end].trim();
    if text.is_empty() {
        return;
    }
    let literals_inside: Vec<&StringLiteral> = scanned
        .literals
        .iter()
        .filter(|literal| literal.start >= expr_start && literal.end <= expr_end)
        .collect();
    if !literals_inside.is_empty() {
        for literal in literals_inside {
            if looks_like_script_literal(&literal.content) {
                out.push(literal.start);
            }
        }
        return;
    }
    let mut ident = text
        .trim_start_matches('&')
        .trim()
        .trim_end_matches(".as_str()")
        .trim_end_matches(".to_string()")
        .trim_end_matches(".to_owned()")
        .trim();
    if ident.starts_with('(') && ident.ends_with(')') {
        ident = ident[1..ident.len() - 1].trim();
    }
    if ident.is_empty() || !ident.bytes().all(is_ident_char) || !is_ident_start(ident.as_bytes()[0])
    {
        return;
    }
    let fn_start = functions
        .iter()
        .find(|f| call_offset >= f.start && call_offset <= f.end)
        .map(|f| f.start)
        .unwrap_or(0);
    let mut bindings = binding_expr_range(scanned, ident, before.max(expr_start), fn_start);
    if bindings.is_empty() {
        bindings = binding_expr_range(scanned, ident, before.max(expr_start), 0);
    }
    if let Some((b_start, b_end)) = bindings.last().copied() {
        resolve_body_literals(
            _source,
            scanned,
            functions,
            b_start,
            b_end,
            b_start,
            b_start,
            depth + 1,
            out,
        );
        return;
    }
    if let Some((a_start, a_end)) =
        for_loop_array_range(scanned, ident, before.max(expr_start), fn_start)
    {
        for literal in &scanned.literals {
            if literal.start >= a_start
                && literal.end <= a_end
                && looks_like_script_literal(&literal.content)
            {
                out.push(literal.start);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_file_sites(
    file_id: usize,
    file: &Path,
    source: &str,
    scanned: &ScannedSource<'_>,
    functions: &[FunctionInfo],
    items: &[ItemScope],
    body_params: &HashMap<(usize, String), HashSet<usize>>,
    out: &mut BTreeMap<(String, String, usize, usize), RawSite>,
) {
    let relative = file.display().to_string();
    let mut counted: HashSet<usize> = HashSet::new();
    let marker_a = {
        let mut v = String::from("#");
        v.push('!');
        v.push_str("/bin/sh");
        v
    };
    let marker_b = {
        let mut v = String::from("#");
        v.push('!');
        v.push_str("/usr/bin/env python3");
        v
    };
    let add = |offset: usize, out: &mut BTreeMap<(String, String, usize, usize), RawSite>| {
        let line = line_of(&scanned.line_starts, offset);
        let scope = scope_for(functions, items, offset);
        let site = RawSite {
            file: relative.clone(),
            scope,
            line,
            offset,
        };
        out.entry((
            site.file.clone(),
            site.scope.clone(),
            site.line,
            site.offset,
        ))
        .or_insert(site);
    };

    // Direct shebang literals anywhere (construction templates).
    for literal in &scanned.literals {
        if literal.content.contains(&marker_a) || literal.content.contains(&marker_b) {
            if counted.insert(literal.start) {
                add(literal.start, out);
            }
        }
    }

    // concat!/format!/include_str! macro construction sites.
    let bytes = source.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !scanned.code_mask[i] || !is_ident_start(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len() && scanned.code_mask[i] && is_ident_char(bytes[i]) {
            i += 1;
        }
        let name = &source[start..i];
        if name != "concat" && name != "format" && name != "include_str" {
            continue;
        }
        let mut j = i;
        while j < bytes.len() && scanned.code_mask[j] && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b'!' {
            continue;
        }
        j += 1;
        while j < bytes.len() && scanned.code_mask[j] && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b'(' {
            continue;
        }
        let open = j;
        let Some(close) = find_call_close(scanned, open) else {
            continue;
        };
        let inner_literals: Vec<&StringLiteral> = scanned
            .literals
            .iter()
            .filter(|literal| literal.start > open && literal.end <= close)
            .collect();
        if name == "include_str" {
            if let Some(literal) = inner_literals.first() {
                let rel = Path::new(&literal.content);
                let resolved = if rel.is_absolute() {
                    rel.to_path_buf()
                } else {
                    file.parent().unwrap_or(Path::new(".")).join(rel)
                };
                if let Ok(content) = fs::read_to_string(&resolved) {
                    let trimmed = content.trim_start();
                    let is_script = trimmed.starts_with("#!")
                        || resolved.extension().is_some_and(|ext| ext == "sh");
                    if is_script {
                        if counted.insert(start) {
                            add(start, out);
                        }
                        for literal in &inner_literals {
                            counted.insert(literal.start);
                        }
                    }
                }
            }
            i = close + 1;
            continue;
        }
        let combined: String = inner_literals
            .iter()
            .map(|literal| literal.content.as_str())
            .collect::<Vec<_>>()
            .join("");
        let any_inner_has_marker = inner_literals.iter().any(|literal| {
            literal.content.contains(&marker_a) || literal.content.contains(&marker_b)
        });
        if (combined.contains(&marker_a) || combined.contains(&marker_b))
            && !any_inner_has_marker
            && counted.insert(start)
        {
            add(start, out);
            for literal in &inner_literals {
                counted.insert(literal.start);
            }
        }
        i = close + 1;
    }

    // Calls to body-bearing functions (including forwarded helper arguments).
    for (name, call_start, ranges) in literal_ranges_in_calls(scanned) {
        let Some(indices) = body_params.get(&(file_id, name.clone())) else {
            continue;
        };
        if indices.is_empty() {
            continue;
        }
        for idx in indices {
            if *idx >= ranges.len() {
                continue;
            }
            let (a, b) = ranges[*idx];
            let mut resolved = Vec::new();
            resolve_body_literals(
                source,
                scanned,
                functions,
                a,
                b,
                call_start,
                call_start,
                0,
                &mut resolved,
            );
            for start in resolved {
                if counted.insert(start) {
                    add(start, out);
                }
            }
        }
    }

    // Inline `-c` execution bodies.
    let dash_c = {
        let mut v = String::from("-");
        v.push('c');
        v
    };
    for literal in &scanned.literals {
        if literal.content != dash_c {
            continue;
        }
        let mut pos = skip_method_into(source, literal.end, &scanned.code_mask);
        if pos < bytes.len() && bytes[pos] == b',' {
            pos += 1;
            let (expr_start, expr_end) = expression_until_separator(scanned, pos);
            let mut resolved = Vec::new();
            resolve_body_literals(
                source,
                scanned,
                functions,
                expr_start,
                expr_end,
                literal.start,
                literal.start,
                0,
                &mut resolved,
            );
            for start in resolved {
                if counted.insert(start) {
                    add(start, out);
                }
            }
        } else if pos < bytes.len() && bytes[pos] == b')' {
            let mut after = pos + 1;
            while after < bytes.len()
                && scanned.code_mask[after]
                && bytes[after].is_ascii_whitespace()
            {
                after += 1;
            }
            if source[after..].starts_with(".arg(") {
                let open = after + ".arg".len();
                if let Some(ranges) = find_call_arg_ranges(scanned, open) {
                    if let Some((arg_start, arg_end)) = ranges.first() {
                        let mut resolved = Vec::new();
                        resolve_body_literals(
                            source,
                            scanned,
                            functions,
                            *arg_start,
                            *arg_end,
                            literal.start,
                            literal.start,
                            0,
                            &mut resolved,
                        );
                        for start in resolved {
                            if counted.insert(start) {
                                add(start, out);
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|error| panic!("read {}: {error}", dir.display()));
    let mut paths: Vec<_> = entries
        .map(|entry| entry.expect("dir entry").path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            source_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

pub fn is_excluded_source(path: &Path) -> bool {
    let text = path.display().to_string();
    text.ends_with("tests/fixture_discipline.rs")
        || text.contains("/tests/common/sh/")
        || text.ends_with("tests/common/u41_inventory.rs")
}

pub fn scan_sources(root: &Path) -> Vec<RawSite> {
    let mut files = Vec::new();
    source_files(&root.join("tests"), &mut files);
    source_files(&root.join("src"), &mut files);
    files.retain(|path| !is_excluded_source(path));
    files.sort();
    let raw: Vec<(PathBuf, String)> = files
        .into_iter()
        .map(|path| {
            let source = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
            (path, source)
        })
        .collect();
    let scanned_all: Vec<ScannedSource<'_>> = raw
        .iter()
        .map(|(_path, source)| scan_source(source))
        .collect();
    let functions_all: Vec<(Vec<FunctionInfo>, Vec<ItemScope>)> = raw
        .iter()
        .zip(scanned_all.iter())
        .map(|((_path, source), scanned)| parse_functions(source, scanned))
        .collect();
    let mut body_params: HashMap<(usize, String), HashSet<usize>> = HashMap::new();
    for index in 0..raw.len() {
        let (functions, _items) = &functions_all[index];
        let direct = direct_body_params(&scanned_all[index], functions);
        for (name, set) in direct {
            body_params.entry((index, name)).or_default().extend(set);
        }
        let closure_direct = direct_closure_params(&scanned_all[index], &raw[index].1);
        for (name, set) in closure_direct {
            body_params.entry((index, name)).or_default().extend(set);
        }
    }
    // Propagate body-bearing params through forwarding helpers until fixed.
    loop {
        let mut changed = false;
        for index in 0..raw.len() {
            let scanned = &scanned_all[index];
            let (functions, _items) = &functions_all[index];
            for func in functions {
                let calls = calls_in(scanned, func.body_start, func.end);
                for (name, open) in calls {
                    let Some(indices) = body_params.get(&(index, name.clone())).cloned() else {
                        continue;
                    };
                    let Some(ranges) = find_call_arg_ranges(scanned, open) else {
                        continue;
                    };
                    for idx in indices {
                        if idx >= ranges.len() {
                            continue;
                        }
                        let (a, b) = ranges[idx];
                        let ids = identifiers_in(&scanned.source[a..b]);
                        let mut check_ids = ids.clone();
                        for ident in ids {
                            let bindings = binding_expr_range(scanned, &ident, open, func.start);
                            if let Some((bs, be)) = bindings.last().copied() {
                                check_ids.extend(identifiers_in(&scanned.source[bs..be]));
                            }
                        }
                        for ident in check_ids {
                            if let Some(pos) = func.params.iter().position(|p| *p == ident) {
                                let set =
                                    body_params.entry((index, func.name.clone())).or_default();
                                if set.insert(pos) {
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut sites: BTreeMap<(String, String, usize, usize), RawSite> = BTreeMap::new();
    for index in 0..raw.len() {
        let (path, source) = &raw[index];
        let scanned = &scanned_all[index];
        let (functions, items) = &functions_all[index];
        collect_file_sites_with_root(
            index,
            root,
            path,
            source,
            scanned,
            functions,
            items,
            &body_params,
            &mut sites,
        );
    }
    sites.into_values().collect()
}

#[allow(clippy::too_many_arguments)]
fn collect_file_sites_with_root(
    file_id: usize,
    root: &Path,
    file: &Path,
    source: &str,
    scanned: &ScannedSource<'_>,
    functions: &[FunctionInfo],
    items: &[ItemScope],
    body_params: &HashMap<(usize, String), HashSet<usize>>,
    out: &mut BTreeMap<(String, String, usize, usize), RawSite>,
) {
    let mut temp = BTreeMap::new();
    collect_file_sites(
        file_id,
        file,
        source,
        scanned,
        functions,
        items,
        body_params,
        &mut temp,
    );
    for (_key, mut site) in temp {
        site.file = file
            .strip_prefix(root)
            .unwrap_or(file)
            .display()
            .to_string();
        out.entry((
            site.file.clone(),
            site.scope.clone(),
            site.line,
            site.offset,
        ))
        .or_insert(site);
    }
}

pub fn legacy_tool_call_sites(root: &Path) -> Vec<(String, String, usize)> {
    let mut files = Vec::new();
    source_files(&root.join("tests"), &mut files);
    files.retain(|path| !is_excluded_source(path));
    let mut keys = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("read {}: {error}", file.display()));
        let scanned = scan_source(&source);
        let (functions, items) = parse_functions(&source, &scanned);
        let relative = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        let mut per_scope: BTreeMap<String, usize> = BTreeMap::new();
        let bytes = source.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if !scanned.code_mask[i] || !is_ident_start(bytes[i]) {
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            while i < bytes.len() && scanned.code_mask[i] && is_ident_char(bytes[i]) {
                i += 1;
            }
            if &source[start..i] != "legacy_tool" {
                continue;
            }
            let mut j = i;
            while j < bytes.len() && (!scanned.code_mask[j] || bytes[j].is_ascii_whitespace()) {
                j += 1;
            }
            if j >= bytes.len() || bytes[j] != b'(' {
                continue;
            }
            if preceded_by_fn(&source, &scanned, start) {
                continue;
            }
            let scope = scope_for(&functions, &items, start);
            let ordinal = per_scope.entry(scope.clone()).or_insert(0);
            *ordinal += 1;
            keys.push((relative.clone(), scope, *ordinal));
        }
    }
    keys.sort();
    keys
}
