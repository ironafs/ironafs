// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A small JSON reader with role-specific limits for untrusted input.

use std::collections::BTreeSet;
use std::fmt;

#[cfg(test)]
mod tests;

/// Deepest nesting of arrays and objects accepted.
const MAX_DEPTH: usize = 64;

/// A parsed JSON value. Numbers keep their text: no caller needs arithmetic.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

/// Where and why the input is not JSON.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ParseError {
    offset: usize,
    reason: &'static str,
}

impl ParseError {
    /// Byte offset of the error, possibly at end of input.
    pub(crate) const fn offset(&self) -> usize {
        self.offset
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at byte {}", self.reason, self.offset())
    }
}

impl Value {
    /// The member named `key`, if this is an object that has one.
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Self::Object(members) => members
                .iter()
                .find_map(|(name, value)| (name == key).then_some(value)),
            _ => None,
        }
    }

    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    pub(crate) fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }
}

/// The pinned budgets for an untrusted JSON document.
#[derive(Clone, Copy)]
pub(crate) enum Role {
    Handoff,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the transport adapter uses this role")
    )]
    ChatCompletions,
    ReadBack,
    Lineage,
}

impl Role {
    /// Maximum decoded bytes for this role.
    pub(crate) const fn byte_cap(self) -> usize {
        match self {
            Self::Handoff | Self::ReadBack => 2 * 1024 * 1024,
            Self::Lineage => 256 * 1024,
            Self::ChatCompletions => 8 * 1024 * 1024,
        }
    }
}

/// Parses one trusted JSON document.
///
/// # Errors
///
/// Returns the offset and reason of the first thing that is not JSON.
pub(crate) fn parse(text: &str) -> Result<Value, ParseError> {
    parse_document(
        text,
        usize::MAX,
        usize::MAX,
        MAX_DEPTH,
        &mut Usage::default(),
    )
}

/// Parses a byte-bounded document, charging nodes, members and container depth
/// before reading their contents.
///
/// # Errors
///
/// Returns the first syntax or limit error with its byte offset.
pub(crate) fn parse_limited(bytes: &[u8], role: Role) -> Result<Value, ParseError> {
    parse_limited_traced(bytes, role, &mut Usage::default())
}

/// The parser's charged nodes, charged members and deepest entered container.
#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct Usage {
    pub(crate) nodes: usize,
    pub(crate) members: usize,
    pub(crate) depth: usize,
}

/// Parses with accounting for this call, including work before a refusal.
///
/// # Errors
///
/// Returns the first syntax or limit error with its byte offset.
pub(crate) fn parse_limited_traced(
    bytes: &[u8],
    role: Role,
    usage: &mut Usage,
) -> Result<Value, ParseError> {
    *usage = Usage::default();
    let cap = role.byte_cap();
    let (nodes, members, depth) = match role {
        Role::Handoff => (512, 160, 3),
        Role::ChatCompletions => (2048, 512, 8),
        Role::ReadBack => (65_536, 16_384, 16),
        Role::Lineage => (8192, 4096, 4),
    };
    if bytes.len() > cap {
        return Err(ParseError {
            offset: cap,
            reason: "document byte limit",
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|error| ParseError {
        offset: error.valid_up_to(),
        reason: "invalid UTF-8",
    })?;
    parse_document(text, nodes, members, depth, usage)
}

fn parse_document(
    text: &str,
    nodes: usize,
    members: usize,
    max_depth: usize,
    usage: &mut Usage,
) -> Result<Value, ParseError> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        offset: 0,
        nodes,
        members,
        max_depth,
        depth: 0,
    };
    let result = parser.document();
    *usage = Usage {
        nodes: nodes - parser.nodes,
        members: members - parser.members,
        depth: parser.depth,
    };
    result
}

struct Parser<'a> {
    bytes: &'a [u8],
    offset: usize,
    nodes: usize,
    members: usize,
    max_depth: usize,
    depth: usize,
}

/// Why a JSON value cannot supply unique object members.
pub(crate) enum ObjectError {
    NotObject,
    Duplicate,
}

/// Object members whose decoded keys are unique.
pub(crate) struct UniqueMembers<'a>(&'a [(String, Value)]);

impl<'a> UniqueMembers<'a> {
    /// Borrows the checked entries in wire order.
    pub(crate) const fn entries(&self) -> &'a [(String, Value)] {
        self.0
    }
}

/// Borrows an object after rejecting any duplicate decoded key.
///
/// # Errors
///
/// Returns an error for a non-object or a duplicate key.
pub(crate) fn unique_members(value: &Value) -> Result<UniqueMembers<'_>, ObjectError> {
    let Value::Object(members) = value else {
        return Err(ObjectError::NotObject);
    };
    let mut names = BTreeSet::new();
    if members.iter().any(|(key, _)| !names.insert(key)) {
        return Err(ObjectError::Duplicate);
    }
    Ok(UniqueMembers(members))
}

/// Checks the complete key set of previously checked unique members.
pub(crate) fn exact_keys(members: &UniqueMembers<'_>, keys: &[&str]) -> bool {
    let members = members.entries();
    members.len() == keys.len() && members.iter().all(|(key, _)| keys.contains(&key.as_str()))
}

impl Parser<'_> {
    fn document(&mut self) -> Result<Value, ParseError> {
        let value = self.value(0)?;
        self.skip_whitespace();
        if self.peek().is_some() {
            return Err(self.error("trailing characters"));
        }
        Ok(value)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.offset).copied()
    }

    fn error(&self, reason: &'static str) -> ParseError {
        ParseError {
            offset: self.offset,
            reason,
        }
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.offset += 1;
        }
    }

    fn expect(&mut self, byte: u8, reason: &'static str) -> Result<(), ParseError> {
        self.skip_whitespace();
        if self.peek() == Some(byte) {
            self.offset += 1;
            Ok(())
        } else {
            Err(self.error(reason))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, ParseError> {
        self.skip_whitespace();
        self.nodes = self
            .nodes
            .checked_sub(1)
            .ok_or_else(|| self.error("value node limit"))?;
        match self.peek() {
            Some(b'{' | b'[') if depth >= self.max_depth => Err(self.error("nesting too deep")),
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"') => self.string().map(Value::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => self.literal(),
        }
    }

    fn literal(&mut self) -> Result<Value, ParseError> {
        for (word, value) in [
            (&b"null"[..], Value::Null),
            (b"true", Value::Bool(true)),
            (b"false", Value::Bool(false)),
        ] {
            if self
                .bytes
                .get(self.offset..)
                .is_some_and(|rest| rest.starts_with(word))
            {
                self.offset += word.len();
                return Ok(value);
            }
        }
        Err(self.error("expected a value"))
    }

    fn object(&mut self, depth: usize) -> Result<Value, ParseError> {
        self.depth = self.depth.max(depth);
        self.offset += 1;
        let mut members = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.offset += 1;
            return Ok(Value::Object(members));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.error("expected a string"));
            }
            self.members = self
                .members
                .checked_sub(1)
                .ok_or_else(|| self.error("object member limit"))?;
            let name = self.string()?;
            self.expect(b':', "expected ':'")?;
            members.push((name, self.value(depth)?));
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.offset += 1,
                Some(b'}') => {
                    self.offset += 1;
                    return Ok(Value::Object(members));
                }
                _ => return Err(self.error("expected ',' or '}'")),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, ParseError> {
        self.depth = self.depth.max(depth);
        self.offset += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.offset += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value(depth)?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.offset += 1,
                Some(b']') => {
                    self.offset += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.error("expected ',' or ']'")),
            }
        }
    }

    fn digits(&mut self) -> Result<(), ParseError> {
        if !matches!(self.peek(), Some(b'0'..=b'9')) {
            return Err(self.error("expected a digit"));
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.offset += 1;
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.offset;
        if self.peek() == Some(b'-') {
            self.offset += 1;
        }
        if self.peek() == Some(b'0') {
            self.offset += 1;
        } else {
            self.digits()?;
        }
        if self.peek() == Some(b'.') {
            self.offset += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.offset += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.offset += 1;
            }
            self.digits()?;
        }
        let text = self
            .bytes
            .get(start..self.offset)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .ok_or_else(|| self.error("expected a digit"))?;
        Ok(Value::Number(text.to_owned()))
    }

    fn hex4(&mut self) -> Result<u32, ParseError> {
        let mut code = 0;
        for _ in 0..4 {
            let digit = self
                .peek()
                .and_then(|byte| char::from(byte).to_digit(16))
                .ok_or_else(|| self.error("invalid escape"))?;
            self.offset += 1;
            code = code * 16 + digit;
        }
        Ok(code)
    }

    fn escape(&mut self, text: &mut String) -> Result<(), ParseError> {
        let decoded = match self.peek() {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                self.offset += 1;
                let high = self.hex4()?;
                let code = if (0xd800..0xdc00).contains(&high) {
                    if self.bytes.get(self.offset..self.offset + 2) != Some(b"\\u") {
                        return Err(self.error("unpaired surrogate"));
                    }
                    self.offset += 2;
                    let low = self.hex4()?;
                    if !(0xdc00..0xe000).contains(&low) {
                        return Err(self.error("unpaired surrogate"));
                    }
                    0x1_0000 + ((high - 0xd800) << 10) + (low - 0xdc00)
                } else {
                    high
                };
                let decoded =
                    char::from_u32(code).ok_or_else(|| self.error("unpaired surrogate"))?;
                text.push(decoded);
                return Ok(());
            }
            _ => return Err(self.error("invalid escape")),
        };
        self.offset += 1;
        text.push(decoded);
        Ok(())
    }

    fn string(&mut self) -> Result<String, ParseError> {
        self.offset += 1;
        let mut text = String::new();
        loop {
            let run_start = self.offset;
            while matches!(self.peek(), Some(byte) if byte != b'"' && byte != b'\\' && byte >= 0x20)
            {
                self.offset += 1;
            }
            // The input is a `str` and the run stops only at ASCII bytes, so
            // the run is whole characters.
            let run = self
                .bytes
                .get(run_start..self.offset)
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .ok_or_else(|| self.error("invalid UTF-8"))?;
            text.push_str(run);
            match self.peek() {
                Some(b'"') => {
                    self.offset += 1;
                    return Ok(text);
                }
                Some(b'\\') => {
                    self.offset += 1;
                    self.escape(&mut text)?;
                }
                Some(_) => return Err(self.error("control character in string")),
                None => return Err(self.error("unterminated string")),
            }
        }
    }
}
