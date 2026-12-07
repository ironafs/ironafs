// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A line reader for the literal workflow YAML subset.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

#[cfg(test)]
mod tests;

pub(super) const MAX_BYTES: usize = 128 * 1024;
const MAX_DEPTH: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Node {
    Null,
    Scalar(String),
    Map(BTreeMap<String, Self>),
    Seq(Vec<Self>),
}

impl Node {
    pub(super) fn get(&self, key: &str) -> Option<&Self> {
        self.map()?.get(key)
    }

    pub(super) fn map(&self) -> Option<&BTreeMap<String, Self>> {
        match self {
            Self::Map(map) => Some(map),
            _ => None,
        }
    }

    pub(super) fn seq(&self) -> Option<&[Self]> {
        match self {
            Self::Seq(items) => Some(items),
            _ => None,
        }
    }

    pub(super) fn scalar(&self) -> Option<&str> {
        match self {
            Self::Scalar(value) => Some(value),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ParseError {
    line: usize,
    reason: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.reason)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Root,
    Jobs,
    Job,
    Steps,
    Other,
}

impl Place {
    fn child(self, key: &str) -> Self {
        match (self, key) {
            (Self::Root, "jobs") => Self::Jobs,
            (Self::Jobs, _) => Self::Job,
            (Self::Job, "steps") => Self::Steps,
            _ => Self::Other,
        }
    }
}

const ANCHOR: &str = "&install-nextest";
const ALIAS: &str = "*install-nextest";

pub(super) struct Document {
    pub(super) root: Node,
    /// Line range of the parsed top-level event key and its options.
    pub(super) trigger: Option<Range<usize>>,
}

pub(super) fn parse(text: &str) -> Result<Node, ParseError> {
    read(text).map(|document| document.root)
}

/// Reads one indentation-delimited mapping. Only the install step can
/// carry an anchor. Its two later aliases expand to independent step nodes.
pub(super) fn read(text: &str) -> Result<Document, ParseError> {
    if text.len() > MAX_BYTES || text.bytes().any(|byte| byte < b' ' && byte != b'\n') {
        return Err(ParseError {
            line: 1,
            reason: "unparsed yaml: size limit or control character",
        });
    }
    let mut parser = Parser {
        lines: text.lines().collect(),
        at: 0,
        anchor: None,
        defining_anchor: false,
        aliases: 0,
        trigger: None,
    };
    if parser.peek().is_none() {
        return Err(parser.error("empty workflow"));
    }
    let root = parser.mapping(0, Place::Root)?;
    if parser.peek().is_some() || root.map().is_none_or(BTreeMap::is_empty) {
        return Err(parser.error("unparsed yaml: expected one mapping"));
    }
    Ok(Document {
        root,
        trigger: parser.trigger,
    })
}

struct Parser<'a> {
    lines: Vec<&'a str>,
    at: usize,
    anchor: Option<Node>,
    defining_anchor: bool,
    aliases: usize,
    trigger: Option<Range<usize>>,
}

impl<'a> Parser<'a> {
    fn error(&self, reason: &'static str) -> ParseError {
        ParseError {
            line: self.at + 1,
            reason,
        }
    }

    fn peek(&mut self) -> Option<(usize, &'a str)> {
        while let Some(line) = self.lines.get(self.at).copied() {
            let content = line.trim_start_matches(' ');
            if !content.is_empty() && !content.starts_with('#') {
                return Some((line.len() - content.len(), content));
            }
            self.at += 1;
        }
        None
    }

    fn mapping(&mut self, indent: usize, place: Place) -> Result<Node, ParseError> {
        let mut map = BTreeMap::new();
        while let Some((actual, text)) = self.peek() {
            if actual != indent || is_item(text) {
                break;
            }
            self.entry(indent, place, text, &mut map)?;
        }
        Ok(Node::Map(map))
    }

    fn entry(
        &mut self,
        indent: usize,
        place: Place,
        text: &str,
        map: &mut BTreeMap<String, Node>,
    ) -> Result<(), ParseError> {
        let (key, value) = pair(without_comment(text))
            .ok_or_else(|| self.error("unparsed yaml: expected a mapping entry"))?;
        let key = self.key(key)?;
        if map.contains_key(key.as_str()) {
            return Err(self.error("duplicate key"));
        }
        let start = self.at;
        self.at += 1;
        let node = self.value(indent, place.child(&key), value)?;
        if place == Place::Root && key == "on" {
            self.trigger = Some(start..self.at);
        }
        map.insert(key, node);
        Ok(())
    }

    fn key(&self, key: &str) -> Result<String, ParseError> {
        let key = literal(key).ok_or_else(|| self.error("unparsed yaml: invalid mapping key"))?;
        if key == "<<" {
            return Err(self.error("merge key"));
        }
        if key.is_empty()
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(self.error("unparsed yaml: invalid mapping key"));
        }
        Ok(key)
    }

    fn value(&mut self, indent: usize, place: Place, value: &str) -> Result<Node, ParseError> {
        if indent / 2 >= MAX_DEPTH {
            return Err(self.error("unparsed yaml: nesting too deep"));
        }
        match value {
            "" => match self.peek() {
                Some((next, text)) if next == indent + 2 && is_item(text) => {
                    self.sequence(next, place)
                }
                Some((next, _)) if next == indent + 2 => self.mapping(next, place),
                Some((next, _)) if next > indent => {
                    Err(self.error("unparsed yaml: unexpected indentation"))
                }
                _ => Ok(Node::Null),
            },
            "|" | "|-" | ">" | ">-" => self.block(indent, value),
            _ => self.inline(value),
        }
    }

    fn sequence(&mut self, indent: usize, place: Place) -> Result<Node, ParseError> {
        let mut items = Vec::new();
        while let Some((actual, text)) = self.peek() {
            if actual != indent || !is_item(text) {
                break;
            }
            let item = without_comment(text)
                .strip_prefix('-')
                .unwrap_or_default()
                .trim_start_matches(' ');
            let node = match item.as_bytes().first() {
                Some(b'*') => {
                    let aliases = self.alias(item, place)?;
                    self.at += 1;
                    aliases
                }
                Some(b'&') => self.anchor(item, indent, place)?,
                _ if pair(item).is_some() => self.sequence_mapping(indent, item)?,
                _ => {
                    self.at += 1;
                    self.value(indent, Place::Other, item)?
                }
            };
            items.push(node);
        }
        Ok(Node::Seq(items))
    }

    fn sequence_mapping(&mut self, indent: usize, item: &str) -> Result<Node, ParseError> {
        let mut map = BTreeMap::new();
        self.entry(indent + 2, Place::Other, item, &mut map)?;
        while let Some((next, text)) = self.peek() {
            if next != indent + 2 || is_item(text) {
                break;
            }
            self.entry(next, Place::Other, text, &mut map)?;
        }
        Ok(Node::Map(map))
    }

    fn anchor(&mut self, item: &str, indent: usize, place: Place) -> Result<Node, ParseError> {
        if item != ANCHOR {
            return Err(self.error("unknown anchor"));
        }
        if self.anchor.is_some() || self.defining_anchor {
            return Err(self.error("redeclared anchor"));
        }
        if place != Place::Steps {
            return Err(self.error("misplaced anchor"));
        }
        self.at += 1;
        self.defining_anchor = true;
        let node = self.mapping(indent + 2, Place::Other)?;
        self.defining_anchor = false;
        if node.map().is_none_or(|map| map.len() != 2)
            || node.get("name").and_then(Node::scalar) != Some("Install cargo-nextest")
            || node.get("run").and_then(Node::scalar).is_none()
        {
            return Err(self.error("install-nextest anchor must hold its name and run step"));
        }
        self.anchor = Some(node.clone());
        Ok(node)
    }

    fn alias(&mut self, item: &str, place: Place) -> Result<Node, ParseError> {
        if item != ALIAS {
            return Err(self.error("unknown alias"));
        }
        if self.defining_anchor || (place == Place::Steps && self.anchor.is_none()) {
            return Err(self.error("forward or recursive alias"));
        }
        if place != Place::Steps {
            return Err(self.error("misplaced alias"));
        }
        if self.aliases == 2 {
            return Err(self.error("too many install-nextest aliases"));
        }
        self.aliases += 1;
        self.anchor
            .clone()
            .ok_or_else(|| self.error("forward or recursive alias"))
    }

    fn inline(&mut self, value: &str) -> Result<Node, ParseError> {
        match value.as_bytes().first() {
            Some(b'*') => return self.alias(value, Place::Other),
            Some(b'&') => return Err(self.error("misplaced anchor")),
            Some(b'!') => return Err(self.error("yaml tag")),
            _ => {}
        }
        if value == "{}" {
            return Ok(Node::Map(BTreeMap::new()));
        }
        if let Some(list) = value
            .strip_prefix('[')
            .and_then(|text| text.strip_suffix(']'))
        {
            if list.trim().is_empty() {
                return Ok(Node::Seq(Vec::new()));
            }
            let items = list
                .split(',')
                .map(|item| {
                    let item = item.trim();
                    literal(item)
                        .map(Node::Scalar)
                        .ok_or_else(|| self.error("unparsed yaml: invalid literal sequence item"))
                })
                .collect::<Result<_, _>>()?;
            return Ok(Node::Seq(items));
        }
        literal(value)
            .map(Node::Scalar)
            .ok_or_else(|| self.error("unparsed yaml: expected a literal"))
    }

    fn block(&mut self, indent: usize, style: &str) -> Result<Node, ParseError> {
        let start = self.at;
        let width = self
            .lines
            .iter()
            .skip(start)
            .find(|line| !line.trim().is_empty())
            .map_or(indent + 2, |line| {
                line.len() - line.trim_start_matches(' ').len()
            });
        let mut lines = Vec::new();
        while let Some(line) = self.lines.get(self.at).copied() {
            if line.trim().is_empty() {
                lines.push("");
            } else if line.len() - line.trim_start_matches(' ').len() <= indent {
                break;
            } else if width > indent
                && line
                    .get(..width)
                    .is_some_and(|prefix| prefix.bytes().all(|byte| byte == b' '))
            {
                lines.push(line.get(width..).unwrap_or_default());
            } else {
                return Err(self.error("unparsed yaml: invalid block indentation"));
            }
            self.at += 1;
        }
        while lines.last() == Some(&"") {
            lines.pop();
        }
        let mut text = String::new();
        let mut previous: Option<&str> = None;
        for line in lines {
            if let Some(before) = previous {
                let folded = style.starts_with('>')
                    && !before.is_empty()
                    && !line.is_empty()
                    && !before.starts_with(' ')
                    && !line.starts_with(' ');
                text.push(if folded { ' ' } else { '\n' });
            }
            text.push_str(line);
            previous = Some(line);
        }
        if previous.is_some() && !style.ends_with('-') {
            text.push('\n');
        }
        Ok(Node::Scalar(text))
    }
}

fn is_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

fn pair(text: &str) -> Option<(&str, &str)> {
    let (key, rest) = text.split_once(':')?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| (key.trim_end(), rest.trim_start()))
}

fn without_comment(text: &str) -> &str {
    // Strip the suffix only outside quoted YAML and expression strings.
    let mut quote = None;
    let mut escaped = false;
    let mut whitespace = true;
    for (at, ch) in text.char_indices() {
        match (quote, ch) {
            (Some('"'), '\\') => escaped = !escaped,
            (Some(mark), end) if mark == end && !escaped => quote = None,
            (None, '#') if whitespace => return text.get(..at).unwrap_or_default().trim_end(),
            (None, '"' | '\'') if whitespace => quote = Some(ch),
            _ => escaped = false,
        }
        whitespace = ch == ' ';
    }
    text.trim_end()
}

fn literal(text: &str) -> Option<String> {
    if let Some(quoted) = text
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        let mut chars = quoted.chars().peekable();
        let mut decoded = String::new();
        while let Some(ch) = chars.next() {
            if ch == '\'' && chars.next_if_eq(&'\'').is_none() {
                return None;
            }
            decoded.push(ch);
        }
        return Some(decoded);
    }
    if text.starts_with('"') {
        return crate::json::parse(text).ok()?.as_str().map(str::to_owned);
    }
    let first = text.as_bytes().first().copied()?;
    if matches!(
        first,
        b'!' | b'&' | b'*' | b'[' | b']' | b'{' | b'}' | b'\'' | b'|' | b'>' | b'%' | b'@' | b'`'
    ) || text == "---"
        || text == "..."
        || is_item(text)
        || text.contains(": ")
        || text.ends_with(':')
    {
        return None;
    }
    Some(text.to_owned())
}
