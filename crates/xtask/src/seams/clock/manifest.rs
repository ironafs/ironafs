// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fail-closed TOML manifest scanner for Rule C (`clippy::disallowed_methods`
//! lint-table suppression checks across workspace and member `Cargo.toml`
//! files).
//!
//! Recognizes the plain lint-table forms used in this workspace (`[lints]` with
//! `workspace = true`, `[lints.rust]`, `[lints.clippy]`, `[workspace.lints]`,
//! `[workspace.lints.rust]`, `[workspace.lints.clippy]`, and single-level
//! simple keys). Any other TOML spelling that enters `lints` (table headers at
//! other depths, dotted keys, inline tables, quoted or escaped keys, or
//! unreadable TOML) fails closed with a message naming the plain form to write
//! instead.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::Violation;
use crate::metadata::Workspace;

const PLAIN_FORM_HINT: &str = "write only plain `[lints]` (`workspace = true`) or \
                               `[lints.<tool>]` / `[workspace.lints.<tool>]` tables with simple \
                               keys";

#[derive(Clone, Debug)]
struct KeyPart {
    raw: String,
    norm: String,
    escaped: bool,
}

#[derive(Debug)]
enum TomlValue {
    Str { text: String, escaped: bool },
    Bare(String),
    InlineTable(Vec<(usize, Vec<KeyPart>, Self)>),
    Other,
}

/// Scans one manifest (`Cargo.toml`) for any lint setting or unrecognized lint
/// form that could lift `clippy::disallowed_methods`.
pub(super) fn check(path: &Path, workspace: &Workspace, violations: &mut Vec<Violation>) {
    let shown = workspace.shown(path);
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            violations.push(Violation::DisallowedMethodsAllowance {
                file: shown,
                line: 1,
                detail: format!("cannot read manifest for lint check: {error}"),
            });
            return;
        }
    };
    let mut scanner = Scanner::new(&text);
    let mut current_table: Vec<KeyPart> = Vec::new();
    loop {
        scanner.skip_ws_and_comments();
        let Some(next) = scanner.rest.chars().next() else {
            break;
        };
        let entry_line = scanner.line;
        if next == '[' {
            match scanner.read_table_header() {
                Ok((is_array, header)) => {
                    check_table_header(&shown, entry_line, is_array, &header, violations);
                    current_table = header;
                }
                Err(reason) => {
                    violations.push(Violation::DisallowedMethodsAllowance {
                        file: shown,
                        line: entry_line,
                        detail: format!(
                            "unreadable manifest table header ({reason}); {PLAIN_FORM_HINT}"
                        ),
                    });
                    return;
                }
            }
            continue;
        }
        let key_path = match scanner.read_key_path() {
            Ok(path) => path,
            Err(reason) => {
                violations.push(Violation::DisallowedMethodsAllowance {
                    file: shown,
                    line: entry_line,
                    detail: format!("unreadable manifest key ({reason}); {PLAIN_FORM_HINT}"),
                });
                return;
            }
        };
        scanner.rest = scanner.rest.trim_start_matches([' ', '\t']);
        if !scanner.consume_prefix("=") {
            violations.push(Violation::DisallowedMethodsAllowance {
                file: shown,
                line: entry_line,
                detail: format!("expected `=` after manifest key; {PLAIN_FORM_HINT}"),
            });
            return;
        }
        scanner.rest = scanner.rest.trim_start_matches([' ', '\t']);
        let value = match scanner.read_value() {
            Ok(value) => value,
            Err(reason) => {
                violations.push(Violation::DisallowedMethodsAllowance {
                    file: shown,
                    line: entry_line,
                    detail: format!("unreadable manifest value ({reason}); {PLAIN_FORM_HINT}"),
                });
                return;
            }
        };
        let mut full_path = Vec::with_capacity(current_table.len() + key_path.len());
        full_path.extend(current_table.iter().cloned());
        full_path.extend(key_path);
        check_entry(&shown, entry_line, &full_path, &value, violations);
    }
}

fn check_table_header(
    file: &Path,
    line_no: usize,
    is_array: bool,
    header: &[KeyPart],
    violations: &mut Vec<Violation>,
) {
    let touches_lints = header.iter().any(|part| part.norm == "lints")
        || header.first().is_some_and(|part| part.escaped)
        || (header.first().is_some_and(|part| part.norm == "workspace")
            && header.get(1).is_some_and(|part| part.escaped));
    if !touches_lints {
        return;
    }
    let names: Vec<&str> = header.iter().map(|part| part.norm.as_str()).collect();
    let standard = !is_array
        && header.iter().all(|part| !part.escaped)
        && matches!(
            names.as_slice(),
            ["lints"]
                | ["lints", "rust" | "clippy"]
                | ["workspace", "lints"]
                | ["workspace", "lints", "rust" | "clippy"]
        );
    if !standard {
        let rendered = render_path(header);
        violations.push(Violation::DisallowedMethodsAllowance {
            file: file.to_path_buf(),
            line: line_no,
            detail: format!("unsupported lint table `[{rendered}]`; {PLAIN_FORM_HINT}"),
        });
    }
}

fn check_entry(
    file: &Path,
    line_no: usize,
    full_path: &[KeyPart],
    value: &TomlValue,
    violations: &mut Vec<Violation>,
) {
    // Expand inline tables under `[workspace]` (e.g. `workspace = { lints = ... }`)
    // so every nested lint path is checked uniformly.
    if full_path.len() == 1
        && full_path
            .first()
            .is_some_and(|part| part.norm == "workspace")
        && let TomlValue::InlineTable(entries) = value
    {
        for (sub_line, sub_key, sub_val) in entries {
            let mut nested = full_path.to_vec();
            nested.extend(sub_key.iter().cloned());
            check_entry(file, *sub_line, &nested, sub_val, violations);
        }
        return;
    }
    let (is_workspace, rest) = match full_path {
        [first, ..] if first.escaped => {
            push_manifest(
                file,
                line_no,
                format!("escaped top-level key could name a lint table; {PLAIN_FORM_HINT}"),
                violations,
            );
            return;
        }
        [first, second, ..] if first.norm == "workspace" && second.escaped => {
            push_manifest(
                file,
                line_no,
                format!("escaped key under `[workspace]` could name `lints`; {PLAIN_FORM_HINT}"),
                violations,
            );
            return;
        }
        [first, second, rest @ ..] if first.norm == "workspace" && second.norm == "lints" => {
            (true, rest)
        }
        [first, rest @ ..] if first.norm == "lints" => (false, rest),
        other => {
            if other.iter().any(|part| part.norm == "lints") {
                push_manifest(
                    file,
                    line_no,
                    format!(
                        "unsupported lint key path `{}`; {PLAIN_FORM_HINT}",
                        render_path(other)
                    ),
                    violations,
                );
            }
            return;
        }
    };

    let prefix = if is_workspace {
        "workspace.lints"
    } else {
        "lints"
    };
    check_lint_rest(file, line_no, is_workspace, prefix, rest, value, violations);
}

fn check_lint_rest(
    file: &Path,
    line_no: usize,
    is_workspace: bool,
    prefix: &str,
    rest: &[KeyPart],
    value: &TomlValue,
    violations: &mut Vec<Violation>,
) {
    if rest.iter().any(|part| part.escaped) {
        push_manifest(
            file,
            line_no,
            format!(
                "escaped key under `[{prefix}]` (`{}`); {PLAIN_FORM_HINT}",
                render_path(rest)
            ),
            violations,
        );
        return;
    }

    match rest {
        [] => {
            if !is_workspace && is_workspace_true_inline_table(value) {
                return;
            }
            push_manifest(
                file,
                line_no,
                format!("unsupported inline lint configuration at `{prefix}`; {PLAIN_FORM_HINT}"),
                violations,
            );
        }
        [only] if !is_workspace && only.norm == "workspace" => {
            if matches!(value, TomlValue::Bare(text) if text == "true") {
                return;
            }
            push_manifest(
                file,
                line_no,
                format!("unsupported `[lints]` workspace setting; {PLAIN_FORM_HINT}"),
                violations,
            );
        }
        [tool] => {
            push_manifest(
                file,
                line_no,
                format!(
                    "unsupported inline or scalar tool lint entry `{prefix}.{}`; {PLAIN_FORM_HINT}",
                    tool.raw
                ),
                violations,
            );
        }
        [tool, lint_key] => {
            check_tool_lint_entry(file, line_no, prefix, tool, lint_key, value, violations);
        }
        [tool, ..] => {
            push_manifest(
                file,
                line_no,
                format!(
                    "unsupported dotted or subtable lint key `{}` under `[{prefix}.{}]` \
                     (could lift `disallowed_methods`); {PLAIN_FORM_HINT}",
                    render_path(rest.get(1..).unwrap_or_default()),
                    tool.norm
                ),
                violations,
            );
        }
    }
}

fn check_tool_lint_entry(
    file: &Path,
    line_no: usize,
    prefix: &str,
    tool: &KeyPart,
    lint_key: &KeyPart,
    value: &TomlValue,
    violations: &mut Vec<Violation>,
) {
    let table = format!("{prefix}.{}", tool.norm);
    if !matches!(tool.norm.as_str(), "clippy" | "rust") {
        push_manifest(
            file,
            line_no,
            format!("unsupported lint tool table `[{table}]`; {PLAIN_FORM_HINT}"),
            violations,
        );
        return;
    }
    if is_lifting_lint(&tool.norm, &lint_key.norm) {
        if !is_non_lifting_value(value) {
            push_manifest(
                file,
                line_no,
                format!(
                    "lint table `[{table}]` sets `{}` in a lifting or unrecognized form; \
                     set it to `\"warn\"`, `\"deny\"` or `\"forbid\"`, or remove it",
                    lint_key.raw
                ),
                violations,
            );
        }
        return;
    }
    if let TomlValue::InlineTable(entries) = value
        && !is_simple_lint_inline_table(entries)
    {
        push_manifest(
            file,
            line_no,
            format!(
                "unrecognized inline table for `{}` in `[{table}]`; {PLAIN_FORM_HINT}",
                lint_key.raw
            ),
            violations,
        );
    }
}

fn is_lifting_lint(tool: &str, norm_key: &str) -> bool {
    match tool {
        "clippy" => matches!(
            norm_key,
            "disallowed_methods" | "style" | "all" | "warnings" | "clippy"
        ),
        "rust" => matches!(norm_key, "warnings" | "disallowed_methods"),
        _ => true,
    }
}

fn is_workspace_true_inline_table(value: &TomlValue) -> bool {
    let TomlValue::InlineTable(entries) = value else {
        return false;
    };
    let [(_, key, val)] = entries.as_slice() else {
        return false;
    };
    let [part] = key.as_slice() else {
        return false;
    };
    !part.escaped && part.norm == "workspace" && matches!(val, TomlValue::Bare(t) if t == "true")
}

fn is_non_lifting_level_str(value: &TomlValue) -> bool {
    matches!(
        value,
        TomlValue::Str {
            text,
            escaped: false
        } if matches!(text.as_str(), "warn" | "deny" | "forbid")
    )
}

fn is_simple_lint_inline_table(entries: &[(usize, Vec<KeyPart>, TomlValue)]) -> bool {
    let mut seen = BTreeSet::new();
    for (_, key, val) in entries {
        let [part] = key.as_slice() else {
            return false;
        };
        if part.escaped || !seen.insert(part.norm.as_str()) {
            return false;
        }
        match part.norm.as_str() {
            "level" => {
                if !matches!(val, TomlValue::Str { escaped: false, .. }) {
                    return false;
                }
            }
            "priority" => {
                if !matches!(val, TomlValue::Bare(text) if text.parse::<i64>().is_ok()) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    seen.contains("level")
}

fn is_non_lifting_value(value: &TomlValue) -> bool {
    if is_non_lifting_level_str(value) {
        return true;
    }
    let TomlValue::InlineTable(entries) = value else {
        return false;
    };
    if !is_simple_lint_inline_table(entries) {
        return false;
    }
    entries.iter().any(|(_, key, val)| {
        key.first().is_some_and(|part| part.norm == "level") && is_non_lifting_level_str(val)
    })
}

fn render_path(parts: &[KeyPart]) -> String {
    parts
        .iter()
        .map(|part| part.raw.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

fn push_manifest(file: &Path, line: usize, detail: String, violations: &mut Vec<Violation>) {
    violations.push(Violation::DisallowedMethodsAllowance {
        file: file.to_path_buf(),
        line,
        detail,
    });
}

struct Scanner<'a> {
    rest: &'a str,
    line: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            rest: text.strip_prefix('\u{feff}').unwrap_or(text),
            line: 1,
        }
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.rest.chars().next()?;
        self.rest = self.rest.get(ch.len_utf8()..).unwrap_or("");
        if ch == '\n' {
            self.line += 1;
        }
        Some(ch)
    }

    fn consume_prefix(&mut self, prefix: &str) -> bool {
        if let Some(after) = self.rest.strip_prefix(prefix) {
            self.line += prefix.bytes().filter(|&b| b == b'\n').count();
            self.rest = after;
            true
        } else {
            false
        }
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            match self.rest.chars().next() {
                Some(' ' | '\t' | '\r' | '\n') => {
                    self.next_char();
                }
                Some('#') => {
                    while let Some(ch) = self.next_char() {
                        if ch == '\n' {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    fn read_table_header(&mut self) -> Result<(bool, Vec<KeyPart>), &'static str> {
        if !self.consume_prefix("[") {
            return Err("missing `[`");
        }
        let is_array = self.consume_prefix("[");
        self.rest = self.rest.trim_start_matches([' ', '\t']);
        let path = self.read_key_path()?;
        self.rest = self.rest.trim_start_matches([' ', '\t']);
        if !self.consume_prefix("]") {
            return Err("missing closing `]` in table header");
        }
        if is_array && !self.consume_prefix("]") {
            return Err("missing second closing `]` in array table header");
        }
        Ok((is_array, path))
    }

    fn read_key_path(&mut self) -> Result<Vec<KeyPart>, &'static str> {
        let mut parts = Vec::new();
        loop {
            self.rest = self.rest.trim_start_matches([' ', '\t']);
            parts.push(self.read_key_part()?);
            self.rest = self.rest.trim_start_matches([' ', '\t']);
            if !self.consume_prefix(".") {
                break;
            }
        }
        Ok(parts)
    }

    fn read_key_part(&mut self) -> Result<KeyPart, &'static str> {
        let is_bare = |ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-';
        match self.rest.chars().next() {
            Some('"') => {
                if self.rest.starts_with("\"\"\"") {
                    return Err("multi-line string used as key");
                }
                let (text, escaped) = self.read_basic_string()?;
                let norm = text.replace('-', "_");
                Ok(KeyPart {
                    raw: format!("\"{text}\""),
                    norm,
                    escaped,
                })
            }
            Some('\'') => {
                if self.rest.starts_with("'''") {
                    return Err("multi-line literal string used as key");
                }
                let text = self.read_literal_string()?;
                let norm = text.replace('-', "_");
                Ok(KeyPart {
                    raw: format!("'{text}'"),
                    norm,
                    escaped: false,
                })
            }
            Some(ch) if is_bare(ch) => {
                let mut raw = String::new();
                while let Some(next) = self.rest.chars().next().filter(|&c| is_bare(c)) {
                    raw.push(next);
                    self.next_char();
                }
                let norm = raw.replace('-', "_");
                Ok(KeyPart {
                    raw,
                    norm,
                    escaped: false,
                })
            }
            _ => Err("unexpected character in key"),
        }
    }

    fn read_basic_string(&mut self) -> Result<(String, bool), &'static str> {
        if !self.consume_prefix("\"") {
            return Err("missing opening `\"`");
        }
        let mut text = String::new();
        let mut escaped = false;
        while let Some(ch) = self.next_char() {
            match ch {
                '\\' => {
                    escaped = true;
                    if let Some(next) = self.next_char() {
                        text.push('\\');
                        text.push(next);
                    } else {
                        return Err("unterminated escape in string");
                    }
                }
                '"' => return Ok((text, escaped)),
                '\n' => return Err("newline in single-line string"),
                other => text.push(other),
            }
        }
        Err("unterminated string")
    }

    fn read_literal_string(&mut self) -> Result<String, &'static str> {
        if !self.consume_prefix("'") {
            return Err("missing opening `'`");
        }
        let mut text = String::new();
        while let Some(ch) = self.next_char() {
            match ch {
                '\'' => return Ok(text),
                '\n' => return Err("newline in single-line literal string"),
                other => text.push(other),
            }
        }
        Err("unterminated literal string")
    }

    fn skip_multiline_string(
        &mut self,
        delimiter: &str,
        quote: char,
        allow_escape: bool,
    ) -> Result<(), &'static str> {
        if !self.consume_prefix(delimiter) {
            return Err("missing multi-line string delimiter");
        }
        while !self.rest.is_empty() {
            if self.consume_prefix(delimiter) {
                while self.rest.starts_with(quote) {
                    self.next_char();
                }
                return Ok(());
            }
            match self.next_char() {
                Some('\\') if allow_escape => {
                    self.next_char().ok_or("unterminated escape")?;
                }
                Some(_) => {}
                None => break,
            }
        }
        Err("unterminated multi-line string")
    }

    fn read_value(&mut self) -> Result<TomlValue, &'static str> {
        match self.rest.chars().next() {
            Some('"') => {
                if self.rest.starts_with("\"\"\"") {
                    self.skip_multiline_string("\"\"\"", '"', true)?;
                    Ok(TomlValue::Other)
                } else {
                    let (text, escaped) = self.read_basic_string()?;
                    Ok(TomlValue::Str { text, escaped })
                }
            }
            Some('\'') => {
                if self.rest.starts_with("'''") {
                    self.skip_multiline_string("'''", '\'', false)?;
                    Ok(TomlValue::Other)
                } else {
                    let text = self.read_literal_string()?;
                    Ok(TomlValue::Str {
                        text,
                        escaped: false,
                    })
                }
            }
            Some('{') => self.read_inline_table(),
            Some('[') => {
                self.skip_array()?;
                Ok(TomlValue::Other)
            }
            Some(_) => {
                let mut text = String::new();
                while let Some(ch) = self.rest.chars().next() {
                    if matches!(ch, ' ' | '\t' | '\r' | '\n' | '#' | ',' | '}' | ']') {
                        break;
                    }
                    text.push(ch);
                    self.next_char();
                }
                if text.is_empty() {
                    Err("missing value")
                } else {
                    Ok(TomlValue::Bare(text))
                }
            }
            None => Err("unexpected end of file in value"),
        }
    }

    fn read_inline_table(&mut self) -> Result<TomlValue, &'static str> {
        if !self.consume_prefix("{") {
            return Err("missing `{`");
        }
        let mut entries = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.consume_prefix("}") {
                return Ok(TomlValue::InlineTable(entries));
            }
            let entry_line = self.line;
            let key = self.read_key_path()?;
            self.skip_ws_and_comments();
            if !self.consume_prefix("=") {
                return Err("expected `=` in inline table");
            }
            self.skip_ws_and_comments();
            let value = self.read_value()?;
            entries.push((entry_line, key, value));
            self.skip_ws_and_comments();
            if self.consume_prefix(",") {
                continue;
            }
            if self.consume_prefix("}") {
                return Ok(TomlValue::InlineTable(entries));
            }
            return Err("expected `,` or `}` in inline table");
        }
    }

    fn skip_array(&mut self) -> Result<(), &'static str> {
        if !self.consume_prefix("[") {
            return Err("missing `[`");
        }
        loop {
            self.skip_ws_and_comments();
            if self.consume_prefix("]") {
                return Ok(());
            }
            let _ = self.read_value()?;
            self.skip_ws_and_comments();
            if self.consume_prefix(",") {
                continue;
            }
            if self.consume_prefix("]") {
                return Ok(());
            }
            return Err("expected `,` or `]` in array");
        }
    }
}
