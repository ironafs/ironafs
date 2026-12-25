// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `crates/ironafs-os/sites.json`, the machine-readable copy of ADR 0005's
//! closed list (point 6.7), and its own rules.
//!
//! The copy holds every row of the ADR's table. Its five text columns are
//! compared with the table in the ADR itself, cell for cell, so the copy
//! cannot drift from the decision unseen, and the table's own cells are
//! read as the row's clauses (`contract`): the statuses must cover
//! exactly the row's targets, and withheld and pending rows stay
//! approved-only. `check-os` binds the compiled code to the clauses
//! (`binding`). Each row has a status per
//! target, *approved* or *implemented*. ADR 0011 places the Linux ABI header
//! mirror in `approved_headers` before implementation and in `code.headers`
//! once any target is implemented. An implemented row records its module,
//! its extern blocks with their functions and `#[link]`, its `unsafe`
//! blocks, each with its kind and one operation, and its count of `unsafe
//! impl`s. `check-os` holds the code to exactly that.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::contract::{COLUMNS, Column, Contract};
use super::scan::ExternItem;
use super::{ALLOWLIST, MUSL_GNU};
use crate::Error;
use crate::json::{self, Value};

pub(crate) mod fixtures;
mod members;

#[cfg(test)]
pub(super) mod tests;

/// The ADR whose table the copy holds.
pub(crate) const ADR: &str = "docs/adr/0005-ironafs-os.md";

/// The heading of the section that holds the table.
const TABLE_SECTION: &str = "### 2. The closed list";

/// A row's state on one target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// In the ADR's table; no code may exist for it on this target.
    Approved,
    /// Its code exists on this target and must match the row exactly.
    Implemented,
}

/// The four things an `unsafe` block may hold (ADR 0005, point 6.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockKind {
    /// One foreign call, of a function the row declares.
    Call,
    /// One bounded read of memory a foreign call wrote.
    Read,
    /// One adoption of ownership from a raw value.
    Adopt,
    /// One volatile write of a zero byte.
    Write,
}

impl BlockKind {
    /// The kind of a block that calls `operation`, by the same lists the
    /// copy's own check reads: a write, a read, an adoption, else a call.
    pub(crate) fn of(operation: &str) -> Self {
        let callee = operation.rsplit("::").next().unwrap_or_default();
        if WRITES.contains(&operation) {
            Self::Write
        } else if READS.contains(&callee) {
            Self::Read
        } else if ADOPTIONS.contains(&callee) {
            Self::Adopt
        } else {
            Self::Call
        }
    }
}

/// Operations each kind other than a call may name.
const READS: &[&str] = &["read_unaligned"];
const ADOPTIONS: &[&str] = &["from_raw_fd", "from_raw_handle", "from_raw"];
/// The one write: `core`'s own volatile write, by its whole path, never a
/// same-named item elsewhere. That `core` here is the real crate is
/// `check-os`'s rule that no file of the crate names an item `core`.
const WRITES: &[&str] = &["core::ptr::write_volatile", "::core::ptr::write_volatile"];

/// One `unsafe` block of an implemented row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) kind: BlockKind,
    /// The path the block calls, as written: `abi::syscall`.
    pub(crate) operation: String,
    /// Its arguments, as `check-os` reads them: each argument's tokens
    /// joined by spaces. Recording them binds the call's shape, so a
    /// different argument count, or a different operand, is a mismatch.
    pub(crate) arguments: Vec<String>,
}

impl Block {
    /// The function or method the block calls: its path's last segment.
    pub(crate) fn callee(&self) -> &str {
        self.operation.rsplit("::").next().unwrap_or_default()
    }

    /// Whether the block is the one approved write: `core`'s volatile
    /// write, by its whole path, of zero (sheet 24).
    fn zero_write(&self) -> bool {
        self.kind == BlockKind::Write
            && WRITES.contains(&self.operation.as_str())
            && self.arguments.last().map(String::as_str) == Some("0")
    }
}

/// One extern block of an implemented row: its ABI string, its `#[link]`
/// arguments as `check-os` reads them, and its functions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExternBlock {
    pub(crate) abi: String,
    pub(crate) link: Option<String>,
    pub(crate) items: Vec<ExternItem>,
}

/// The code of an implemented row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Code {
    /// The module under `src/` that holds every site of the row: the file
    /// `<module>.rs` and the files under `<module>/`.
    pub(crate) module: String,
    /// The row's ordered Linux ABI headers once any target is implemented.
    pub(crate) headers: Vec<String>,
    /// The feature macros the ABI check defines before the headers.
    pub(crate) defines: Vec<String>,
    /// Constants the ABI check compares with a C expression rather than
    /// with a C name: (constant, expression), for macros such as
    /// `CMSG_LEN(sizeof(int))`.
    pub(crate) expressions: Vec<(String, String)>,
    /// Constants that must be asserted by their C names. For `SCM_PIDFD`,
    /// proved absence gives partial evidence on glibc 2.28 and withholds
    /// the approved-only musl row (ADR 0005, sheet 14).
    pub(crate) qualified: Vec<String>,
    pub(crate) extern_blocks: Vec<ExternBlock>,
    pub(crate) blocks: Vec<Block>,
    /// Each `unsafe impl`: its trait and self type, as written.
    pub(crate) impls: Vec<(String, String)>,
    /// The C facts the row's declaration files must state, by name, beside
    /// its functions: its structs, its constants and its type aliases (C
    /// typedefs). `check-abi` requires each among the declarations the
    /// target compiles, and each of those among these, so a fact moved out
    /// of the module, or added to it, cannot escape the record unseen.
    pub(crate) structs: Vec<String>,
    pub(crate) constants: Vec<String>,
    pub(crate) aliases: Vec<String>,
    /// The row's Miri stand-in (ADR 0005, point 6.5), if it has one: how
    /// many `unsafe fn`s it defines and its `unsafe` blocks, each a call as
    /// written with its arguments. `check-os` holds `stand_in.rs` to it.
    pub(crate) stand_in: Option<StandIn>,
}

impl Code {
    /// The checked row-specific Linux includes for this proof target.
    pub(crate) fn headers_for(&self, target: &str) -> &[String] {
        if target.split('-').nth(2) == Some("linux") {
            &self.headers
        } else {
            &[]
        }
    }
}

/// What a row's Miri stand-in holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StandIn {
    pub(crate) functions: usize,
    /// Each block's call and arguments, as `(operation, arguments)`.
    pub(crate) blocks: Vec<(String, Vec<String>)>,
}

/// One row of the copy.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) number: String,
    pub(crate) id: String,
    /// Targets, foreign items, link, declarations, site counts: the ADR
    /// table's clauses, as written there (`contract`).
    pub(crate) columns: [String; 5],
    pub(crate) status: BTreeMap<String, Status>,
    /// The staged Linux ABI headers for a wholly approved row with a nonempty list.
    pub(crate) approved_headers: Option<Vec<String>>,
    pub(crate) code: Option<Code>,
}

impl Row {
    /// Whether any target is implemented.
    pub(crate) fn implemented(&self) -> bool {
        self.status
            .values()
            .any(|status| *status == Status::Implemented)
    }

    /// Whether the row is implemented on `target`.
    pub(crate) fn implemented_on(&self, target: &str) -> bool {
        self.status.get(target) == Some(&Status::Implemented)
    }
}

/// The whole copy.
#[derive(Clone, Debug)]
pub(crate) struct Inventory {
    pub(crate) rows: Vec<Row>,
}

/// One row of the ADR's table.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AdrRow {
    pub(crate) number: String,
    pub(crate) id: String,
    pub(crate) columns: [String; 5],
    headers: Result<Vec<String>, String>,
}

/// Reads the copy.
///
/// # Errors
///
/// Returns what is missing or malformed, naming the row.
pub(crate) fn parse(text: &str) -> Result<Inventory, Vec<String>> {
    let document =
        json::parse(text).map_err(|error| vec![format!("sites.json is not JSON: {error}")])?;
    let found = members::problems(&document);
    if !found.is_empty() {
        return Err(found);
    }
    let rows = document
        .get("rows")
        .and_then(Value::as_array)
        .ok_or_else(|| vec!["sites.json has no `rows` array".to_owned()])?;
    let rows = rows
        .iter()
        .enumerate()
        .map(|(index, row)| parse_row(row, index + 1).map_err(|problem| vec![problem]))
        .collect::<Result<Vec<_>, _>>()?;
    let mut identities = Identities::default();
    let mut found = Vec::new();
    for row in &rows {
        found.extend(
            identities
                .problems(&row.number, &row.id)
                .map(|problem| format!("sites.json row {} ({}): {problem}", row.number, row.id)),
        );
    }
    if !found.is_empty() {
        return Err(found);
    }
    Ok(Inventory { rows })
}

#[derive(Default)]
struct Identities {
    numbers: BTreeSet<String>,
    ids: BTreeSet<String>,
}

impl Identities {
    fn problems(&mut self, number: &str, id: &str) -> impl Iterator<Item = String> + use<> {
        let number = (!self.numbers.insert(number.to_owned()))
            .then(|| format!("duplicate row number {number}"));
        let id = (!self.ids.insert(id.to_owned())).then(|| format!("duplicate site id {id:?}"));
        number.into_iter().chain(id)
    }
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("`{key}` is missing or not a string"))
}

fn flag(value: &Value, key: &str) -> Result<bool, String> {
    match value.get(key) {
        Some(Value::Bool(flag)) => Ok(*flag),
        _ => Err(format!("`{key}` is missing or not true or false")),
    }
}

fn array<'a>(value: &'a Value, key: &str) -> Result<&'a [Value], String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("`{key}` is missing or not an array"))
}

fn parse_row(row: &Value, position: usize) -> Result<Row, String> {
    let (Some(Value::Number(number)), Some(id)) =
        (row.get("row"), row.get("id").and_then(Value::as_str))
    else {
        let reason = if matches!(row.get("row"), Some(Value::Number(_))) {
            "`id` is missing or not a string"
        } else {
            "`row` is missing or not a number"
        };
        return Err(format!("sites.json row {position}: {reason}"));
    };
    let site = format!("sites.json row {number} ({id})");
    let mut parsed =
        parse_row_fields(row, number, id).map_err(|reason| format!("{site}: {reason}"))?;
    if let Some(code) = row.get("code") {
        parsed.code = Some(match parse_code(code) {
            Ok(code) => code,
            Err(_) if !parsed.implemented() => {
                return Err(format!("{site} code: forbidden on a wholly approved row"));
            }
            Err(reason) => return Err(format!("{site}: {reason}")),
        });
    }
    Ok(parsed)
}

fn parse_row_fields(row: &Value, number: &str, id: &str) -> Result<Row, String> {
    let columns = [
        text(row, "targets")?.to_owned(),
        text(row, "foreign_item")?.to_owned(),
        text(row, "linked_from")?.to_owned(),
        text(row, "declared")?.to_owned(),
        text(row, "blocks")?.to_owned(),
    ];
    let mut status = BTreeMap::new();
    match row.get("status") {
        Some(Value::Object(members)) => {
            for (target, value) in members {
                let found = match value.as_str() {
                    Some("approved") => Status::Approved,
                    Some("implemented") => Status::Implemented,
                    _ => return Err(format!("status of {target} is not approved or implemented")),
                };
                status.insert(target.clone(), found);
            }
        }
        _ => return Err("`status` is missing or not an object".to_owned()),
    }
    let approved_headers = row
        .get("approved_headers")
        .map(|value| header_array(value, "approved_headers"))
        .transpose()?;
    Ok(Row {
        number: number.to_owned(),
        id: id.to_owned(),
        columns,
        status,
        approved_headers,
        code: None,
    })
}

fn header_array(value: &Value, field: &str) -> Result<Vec<String>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("`{field}` is not an array"))?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("`{field}` holds a non-string"))
        })
        .collect()
}

fn parse_code(code: &Value) -> Result<Code, String> {
    let extern_blocks = parse_extern_blocks(code)?;
    let blocks = array(code, "blocks")?
        .iter()
        .map(|block| {
            let kind = match text(block, "kind")? {
                "call" => BlockKind::Call,
                "read" => BlockKind::Read,
                "adopt" => BlockKind::Adopt,
                "write" => BlockKind::Write,
                other => {
                    return Err(format!(
                        "block kind `{other}` is not call, read, adopt or write"
                    ));
                }
            };
            let arguments = array(block, "arguments")?
                .iter()
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_owned)
                        .ok_or("`arguments` holds a non-string".to_owned())
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(Block {
                kind,
                operation: text(block, "operation")?.to_owned(),
                arguments,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let impls = parse_impls(code)?;
    let facts = code.get("c_facts").ok_or("`c_facts` is missing")?;
    let names = |key: &str| -> Result<Vec<String>, String> {
        array(facts, key)?
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map(str::to_owned)
                    .ok_or(format!("`c_facts.{key}` holds a non-string"))
            })
            .collect()
    };
    let stand_in = parse_stand_in(code)?;
    let constants = names("constants")?;
    let expressions = expressions(code)?;
    Ok(Code {
        module: text(code, "module")?.to_owned(),
        headers: header_array(
            code.get("headers").ok_or("`code.headers` is missing")?,
            "code.headers",
        )?,
        defines: defines(code)?,
        qualified: qualified(code, &constants, &expressions)?,
        expressions,
        extern_blocks,
        blocks,
        impls,
        structs: names("structs")?,
        constants,
        aliases: names("aliases")?,
        stand_in,
    })
}

/// The extern blocks of an implemented row's code.
fn parse_extern_blocks(code: &Value) -> Result<Vec<ExternBlock>, String> {
    array(code, "extern_blocks")?
        .iter()
        .map(|block| {
            let link = match block.get("link") {
                Some(Value::Null) => None,
                Some(Value::String(link)) => Some(link.clone()),
                _ => return Err("an extern block's `link` is missing".to_owned()),
            };
            let items = array(block, "items")?
                .iter()
                .map(|item| {
                    Ok(ExternItem {
                        name: text(item, "name")?.to_owned(),
                        safe: flag(item, "safe")?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(ExternBlock {
                abi: text(block, "abi")?.to_owned(),
                link,
                items,
            })
        })
        .collect()
}

/// The `unsafe impl`s of an implemented row's code, each a trait and a
/// self type.
fn parse_impls(code: &Value) -> Result<Vec<(String, String)>, String> {
    array(code, "impls")?
        .iter()
        .map(|implementation| {
            Ok((
                text(implementation, "trait")?.to_owned(),
                text(implementation, "type")?.to_owned(),
            ))
        })
        .collect()
}

/// The feature macros a row's ABI check defines (`defines`, optional):
/// only those of `FEATURE_MACROS`, since each is written into the C file.
fn defines(code: &Value) -> Result<Vec<String>, String> {
    let Some(defines) = code.get("defines") else {
        return Ok(Vec::new());
    };
    defines
        .as_array()
        .ok_or("`defines` is not an array")?
        .iter()
        .map(|value| match value.as_str() {
            Some(name) if FEATURE_MACROS.contains(&name) => Ok(name.to_owned()),
            _ => Err(format!(
                "`defines` holds {value:?}, which is not a feature macro the ABI check accepts \
                 ({})",
                FEATURE_MACROS.join(", ")
            )),
        })
        .collect()
}

/// The constants a target's headers may not name (`qualified`, optional):
/// each one of the row's recorded constants, and none mapped to an
/// expression, so `check-abi` compares each with its C name, the name the
/// probe found.
fn qualified(
    code: &Value,
    constants: &[String],
    expressions: &[(String, String)],
) -> Result<Vec<String>, String> {
    let Some(qualified) = code.get("qualified") else {
        return Ok(Vec::new());
    };
    qualified
        .as_array()
        .ok_or("`qualified` is not an array")?
        .iter()
        .map(|value| match value.as_str() {
            Some(name) if expressions.iter().any(|(mapped, _)| mapped == name) => Err(format!(
                "`qualified` holds {name:?}, which `expressions` maps to a C expression: a \
                 qualified constant is compared with its own C name"
            )),
            Some(name) if constants.iter().any(|constant| constant == name) => Ok(name.to_owned()),
            _ => Err(format!(
                "`qualified` holds {value:?}, which is not one of the row's constants"
            )),
        })
        .collect()
}

/// The C expressions a row's ABI check compares constants with
/// (`expressions`, optional): an object from a constant's name to an
/// expression `well_formed` accepts, since each is written into the C
/// file, naming at least one C name: a literal alone (`4`) would compare
/// the constant with itself and prove nothing.
fn expressions(code: &Value) -> Result<Vec<(String, String)>, String> {
    let Some(expressions) = code.get("expressions") else {
        return Ok(Vec::new());
    };
    let Value::Object(members) = expressions else {
        return Err("`expressions` is not an object".to_owned());
    };
    members
        .iter()
        .map(|(name, value)| {
            let name_ok = !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
            let expression = value.as_str().unwrap_or_default();
            let names_c = expression
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .any(|word| word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'));
            let expression_ok = names_c && well_formed(expression);
            if name_ok && expression_ok {
                Ok((name.clone(), expression.to_owned()))
            } else {
                Err(format!(
                    "`expressions` maps {name:?} to {value:?}: a constant's name must map to an \
                     expression of names, numbers, spaces, `*`, `+` and balanced parentheses \
                     that names at least one C name"
                ))
            }
        })
        .collect()
}

/// Whether `expression` may stand in the ABI check's `(<expression>) ==
/// <value>`: names, numbers, spaces, `*` and `+`, and parentheses that
/// balance and never close more than they opened, so the expression cannot
/// leave its own parentheses. No quote, `#`, `;`, `/`, comma, comparison
/// or line break can appear, so nothing can end the assertion it stands in.
fn well_formed(expression: &str) -> bool {
    if expression.trim().is_empty() {
        return false;
    }
    let mut depth = 0_usize;
    for byte in expression.bytes() {
        match byte {
            b'(' => depth += 1,
            b')' => match depth.checked_sub(1) {
                Some(less) => depth = less,
                None => return false,
            },
            b'*' | b'+' | b' ' | b'_' => {}
            other if other.is_ascii_alphanumeric() => {}
            _ => return false,
        }
    }
    depth == 0
}

/// The feature macros a row may ask the ABI check to define.
const FEATURE_MACROS: &[&str] = &["_GNU_SOURCE"];

/// A row's recorded Miri stand-in, if any.
fn parse_stand_in(code: &Value) -> Result<Option<StandIn>, String> {
    let stand_in = match code.get("stand_in") {
        None | Some(Value::Null) => return Ok(None),
        Some(stand_in) => stand_in,
    };
    let functions = match stand_in.get("functions") {
        Some(Value::Number(number)) => number
            .parse()
            .map_err(|_| "`stand_in.functions` is not a count".to_owned())?,
        _ => return Err("`stand_in.functions` is missing".to_owned()),
    };
    let blocks = array(stand_in, "blocks")?
        .iter()
        .map(|block| {
            let arguments = array(block, "arguments")?
                .iter()
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_owned)
                        .ok_or("a non-string argument".to_owned())
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((text(block, "operation")?.to_owned(), arguments))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Some(StandIn { functions, blocks }))
}

/// The five clause cells of row `id` of the ADR in the repository at
/// `root`, or `None` if the ADR has no such row.
///
/// # Errors
///
/// Returns an error if the ADR cannot be read, its table is missing or
/// empty, or any table row is malformed.
pub(crate) fn adr_row_cells(root: &Path, id: &str) -> Result<Option<[String; 5]>, Error> {
    let path = root.join(ADR);
    let adr = std::fs::read_to_string(&path).map_err(Error::path_io("read ADR", &path))?;
    let rows = adr_rows(&adr).map_err(|found| Error::rules(super::CHECK, &found))?;
    if rows.is_empty() {
        return Err(Error::rule(super::CHECK, no_table()));
    }
    Ok(rows
        .into_iter()
        .find(|row| row.id == id)
        .map(|row| row.columns))
}

fn no_table() -> String {
    format!("{ADR} has no table under \"{TABLE_SECTION}\"")
}

/// Read the closed list in order, requiring its source and display to agree.
///
/// # Errors
///
/// Requires exactly one canonical section heading. Returns findings in
/// source order, or a missing table error if the heading is absent. No
/// caller can mistake a partial table for the list.
pub(crate) fn adr_rows(text: &str) -> Result<Vec<AdrRow>, Vec<String>> {
    const OUTSIDE: &str = "pipe outside the closed-list table";
    // `lines` already handles LF and CRLF. A remaining CR also ends a line.
    let physical = text.lines().flat_map(|line| line.split('\r'));
    let mut lines = (1_usize..).zip(physical).peekable();
    reject_controls(lines.clone())?;
    let mut rows = Vec::new();
    let mut identities = Identities::default();
    let mut found = Vec::new();
    let mut section = Section::Before;
    let mut saw_pipe = false;
    let mut body = false;
    let mut blank = false;
    let mut prose_prefix = true;
    while let Some((number, line)) = lines.next() {
        let problem = |reason: &str| malformed_row(number, reason);
        let after_blank = blank;
        blank = line.trim_matches([' ', '\t']).is_empty();
        let heading = match adr_heading(line, section) {
            Ok(heading) => heading,
            Err(reason) => {
                found.push(problem(reason));
                prose_prefix = false;
                continue;
            }
        };
        if let Some(reason) = inline_refusal(line, number, section, body, &mut prose_prefix) {
            found.push(problem(reason));
            continue;
        }
        if line == TABLE_SECTION {
            if section == Section::Before {
                section = Section::Inside;
            } else {
                found.push(problem("duplicate closed-list heading"));
            }
            body = false;
            continue;
        }
        if section != Section::Inside {
            continue;
        }
        if blank || heading.is_some() {
            body = false;
            if heading.is_some_and(|level| level <= 3) {
                section = Section::After;
            }
            continue;
        }
        let candidate = !body;
        if candidate {
            if !pipe_outside_span(line) {
                if table_separator(line) {
                    found.push(problem("table separator outside the closed-list table"));
                }
                continue;
            }
            // Only the first exposed pipe has a chance to open the table.
            let first = !saw_pipe;
            saw_pipe = true;
            if !first || !line.starts_with('|') {
                found.push(problem(OUTSIDE));
                continue;
            }
            if let Some(&(next_number, next)) = lines.peek()
                && next.starts_with('|')
            {
                body = true;
                if table_heading(line) && split_cells(next) == ["---"; 8] {
                    found.extend(table_start_findings(
                        (number, line),
                        (next_number, next),
                        after_blank,
                    ));
                    lines.next();
                    continue;
                }
            }
        }
        match adr_row(line) {
            // Preserve a damaged header's specific row error, but a
            // well-formed data row cannot substitute for a header.
            Ok(_) if candidate => {
                body = false;
                found.push(problem(OUTSIDE));
            }
            Ok(row) => {
                found.extend(
                    identities
                        .problems(&row.number, &row.id)
                        .map(|reason| problem(&reason)),
                );
                rows.push(row);
            }
            Err(reason) => found.push(problem(&reason)),
        }
    }
    if section == Section::Before && found.is_empty() {
        return Err(vec![no_table()]);
    }
    if found.is_empty() {
        Ok(rows)
    } else {
        Err(found)
    }
}

/// Find control-byte refusals before interpreting any document structure.
fn reject_controls<'a>(lines: impl Iterator<Item = (usize, &'a str)>) -> Result<(), Vec<String>> {
    let found: Vec<_> = lines
        .filter(|&(number, line)| {
            line.contains('\0') || (number == 1 && line.starts_with('\u{feff}'))
        })
        .map(|(number, _)| malformed_row(number, "unsupported control in ADR 0005"))
        .collect();
    if found.is_empty() { Ok(()) } else { Err(found) }
}

/// An otherwise canonical pair still needs a blank and ASCII-space padding.
fn table_start_findings(
    (number, header): (usize, &str),
    (next_number, separator): (usize, &str),
    after_blank: bool,
) -> impl Iterator<Item = String> {
    let header_reason = if cell_whitespace(header) {
        Some(CELL_WHITESPACE)
    } else {
        (!after_blank).then_some("closed-list table header must follow a blank line")
    };
    [
        header_reason.map(|reason| malformed_row(number, reason)),
        cell_whitespace(separator).then(|| malformed_row(next_number, CELL_WHITESPACE)),
    ]
    .into_iter()
    .flatten()
}

fn malformed_row(number: usize, reason: &str) -> String {
    format!("{ADR}:{number}: malformed table row: {reason}")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Before,
    Inside,
    After,
}

/// Possible Markdown block starts at the margin and inside containers.
fn structural_starts(line: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(line), |start| {
        let unindented = start.trim_start_matches([' ', '\t']);
        if unindented.len() < start.len() {
            return Some(unindented);
        }
        if let Some(rest) = start.strip_prefix('>') {
            return Some(rest);
        }
        let digits_removed = start.trim_start_matches(|ch: char| ch.is_ascii_digit());
        let rest = if digits_removed.len() < start.len() {
            digits_removed.strip_prefix(['.', ')'])?
        } else {
            start.strip_prefix(['-', '+', '*'])?
        };
        (rest.is_empty() || rest.starts_with([' ', '\t'])).then_some(rest)
    })
}

/// Check possible block forms before deciding whether an ATX starts a section.
fn adr_heading(line: &str, section: Section) -> Result<Option<usize>, &'static str> {
    let reserved = TABLE_SECTION.trim_start_matches('#').trim_start();
    for start in structural_starts(line.trim_end_matches([' ', '\t'])) {
        if crate::trailers::in_fenced_code(&mut None, start) {
            return Err(match section {
                Section::Before => "fenced block before the closed-list section",
                Section::Inside => "fenced block in the closed-list section",
                Section::After => "fenced block after the closed-list section",
            });
        }
        if matches!(start.as_bytes().first(), Some(b'=' | b'-'))
            && (start.trim_start_matches('=').is_empty()
                || start.trim_start_matches('-').is_empty())
        {
            return Err("Setext heading syntax in ADR 0005");
        }
        if let Some((level, title)) = crate::reuse_report::atx_heading(start) {
            let visible = heading_title(title);
            let has_reserved_title = title == reserved
                || visible.as_ref().is_some_and(|text| {
                    text.split_ascii_whitespace()
                        .eq(reserved.split_ascii_whitespace())
                });
            if has_reserved_title && line != TABLE_SECTION {
                return Err("non-canonical closed-list heading");
            }
            let source_title = line.trim_start_matches('#').strip_prefix(' ');
            if !line.starts_with('#') || source_title != Some(title) || visible.is_none() {
                return Err("unsupported ATX heading syntax in ADR 0005");
            }
            return Ok(Some(level));
        }
    }
    Ok(None)
}

/// Decode the restricted ATX title grammar for the reserved-title check.
fn heading_title(title: &str) -> Option<String> {
    if title.is_empty() || title.contains("``") {
        return None;
    }
    let mut visible = String::new();
    let mut code = false;
    for part in title.split('`') {
        let valid = if code {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        } else {
            part.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b',' | b':' | b'.' | b'-')
            })
        };
        if !valid {
            return None;
        }
        visible.push_str(part);
        code = !code;
    }
    code.then_some(visible)
}

/// A potential GFM delimiter even when it has no exposed pipe.
fn table_separator(line: &str) -> bool {
    let delimiter = line
        .rsplit(|ch: char| !matches!(ch, '-' | ':' | ' ' | '\t' | '|'))
        .next()
        .unwrap_or_default();
    let Some(last_hyphen) = delimiter.rfind('-') else {
        return false;
    };
    // A structural start must be in the delimiter suffix and keep a hyphen.
    let widths = (delimiter.len() - last_hyphen)..=delimiter.len();
    structural_starts(line).any(|start| widths.contains(&start.len()))
}

const LINK_REFERENCE_SYNTAX: &str = "link reference definition syntax in ADR 0005";

fn inline_refusal(
    line: &str,
    number: usize,
    section: Section,
    body: bool,
    prose_prefix: &mut bool,
) -> Option<&'static str> {
    if line.trim_matches([' ', '\t']).is_empty() {
        *prose_prefix = true;
        return None;
    }
    if section == Section::Inside && html_table_tag(line) {
        *prose_prefix = false;
        return Some("HTML table tag in the closed-list section");
    }
    if spdx_prologue(line, number) {
        *prose_prefix = false;
        return line.contains("]:").then_some(LINK_REFERENCE_SYNTAX);
    }
    if body && line.starts_with('|') {
        *prose_prefix = false;
        literal_inline_refusal(line).and_then(|_| {
            line.split('|')
                .find_map(|cell| inline_span_refusal(cell, &mut true))
        })
    } else {
        inline_span_refusal(line, prose_prefix)
    }
}

/// Only the two positional SPDX comments can contain raw HTML.
fn spdx_prologue(line: &str, number: usize) -> bool {
    let marker = match number {
        1 => "FileCopyrightText: ",
        2 => "License-Identifier: ",
        _ => return false,
    };
    line.strip_prefix("<!-- SPDX-")
        .and_then(|rest| rest.strip_prefix(marker))
        .and_then(|rest| rest.strip_suffix(" -->"))
        .is_some_and(|payload| {
            !payload.is_empty() && printable_ascii(payload) && !payload.contains("--")
        })
}

fn printable_ascii(text: &str) -> bool {
    text.bytes().all(|byte| matches!(byte, b' '..=b'~'))
}

/// Recognise comparisons and complete literal header names without inline context.
fn literal_angles(mut text: &str) -> bool {
    while let Some((_, tail)) = text.split_once('<') {
        if !tail.is_empty() && !tail.starts_with([' ', '\t', '=']) {
            let header = tail
                .find(['<', '>'])
                .and_then(|end| tail.split_at_checked(end))
                .is_some_and(|(name, end)| end.starts_with('>') && valid_header_name(name));
            if !header {
                return false;
            }
        }
        text = tail;
    }
    true
}

fn bare_autolink(text: &str) -> bool {
    text.contains('@')
        || text.contains("://")
        || text
            .as_bytes()
            .windows(4)
            .any(|bytes| bytes.eq_ignore_ascii_case(b"www."))
}

/// Check text left to right and carry the validity of the prose prefix
/// from the last blank. Only proved code spans can protect HTML or `]:`.
fn inline_span_refusal(line: &str, prefix: &mut bool) -> Option<&'static str> {
    if !*prefix {
        return literal_inline_refusal(line);
    }
    // Cache each run's nearest equal-length closer in one right-to-left pass.
    let mut runs = Vec::new();
    let mut next = BTreeMap::new();
    let mut head = line;
    while let Some((before, _)) = head.rsplit_once('`') {
        head = before.trim_end_matches('`');
        let open = head.len();
        let end = before.len() + 1;
        let close = next.insert(end - open, (open, end));
        runs.push((open, end, close));
    }

    let mut cursor = 0;
    while let Some((open, end, close)) = runs.pop() {
        let Some(plain) = line.get(cursor..open) else {
            return literal_inline_refusal(line);
        };
        let paired =
            close.and_then(|(closing, stop)| line.get(end..closing).map(|span| (span, stop)));
        if let Some((span, stop)) = paired
            && certified_plain(plain)
            && !plain.ends_with('<')
            && !span.contains('|')
        {
            cursor = stop;
            while runs.last().is_some_and(|&(start, _, _)| start < stop) {
                runs.pop();
            }
        } else {
            *prefix = false;
            return literal_inline_refusal(line.get(cursor..).unwrap_or(line));
        }
    }
    let tail = line.get(cursor..).unwrap_or(line);
    *prefix = certified_plain(tail);
    literal_inline_refusal(tail)
}

fn literal_inline_refusal(text: &str) -> Option<&'static str> {
    if text.contains("]:") {
        Some(LINK_REFERENCE_SYNTAX)
    } else {
        (!literal_angles(text)).then_some("raw HTML or unproved code span in ADR 0005")
    }
}

fn certified_plain(text: &str) -> bool {
    !text.contains(['[', ']', '\\', '|']) && !bare_autolink(text) && literal_angles(text)
}

/// Check the raw line. HTML and autolinks can consume backticks that
/// would otherwise appear to enclose the tag in a code span.
fn html_table_tag(line: &str) -> bool {
    let boundary = |c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>');
    // Keep a following '<' so it cannot look like the end of the line.
    line.split_inclusive('<').skip(1).any(|rest| {
        let name = rest.split_once(boundary).map_or(rest, |(name, _)| name);
        ["table", "tr", "td", "th", "thead", "tbody"]
            .iter()
            .any(|tag| name.eq_ignore_ascii_case(tag))
    })
}

/// Only a complete code span on this line can protect a pipe. Work from
/// the right so an unmatched opener never needs a rescan of the suffix.
fn pipe_outside_span(mut line: &str) -> bool {
    if !line.contains('|') {
        return false;
    }
    // For each run length, remember whether a pipe is exposed *after*
    // the nearest possible closer. A match skips everything up to it.
    let mut after = BTreeMap::new();
    let mut exposed = false;
    while let Some((head, tail)) = line.rsplit_once('`') {
        let plain = exposed || tail.contains('|');
        line = head.trim_end_matches('`');
        // The split consumed one tick. A backslash can escape the first
        // tick of an opener, but is literal inside a span.
        let extra = head.len().abs_diff(line.len());
        let opener = if ends_with_escape(line) {
            extra.checked_sub(1)
        } else {
            Some(extra)
        };
        exposed = opener
            .and_then(|key| after.get(&key).copied())
            .unwrap_or(plain);
        after.insert(extra, plain);
    }
    exposed || line.contains('|')
}

fn table_heading(line: &str) -> bool {
    let headings = ["#", "Site id"]
        .into_iter()
        .chain(COLUMNS.map(Column::heading))
        .chain(["Linux ABI headers"]);
    split_cells(line).iter().map(String::as_str).eq(headings)
}

fn adr_row(line: &str) -> Result<AdrRow, String> {
    let Some(rest) = line.strip_prefix('|') else {
        return Err(if strip_closing_pipe(line).is_some() {
            "missing opening pipe"
        } else {
            "missing opening and closing pipes"
        }
        .to_owned());
    };
    if strip_closing_pipe(rest).is_none() {
        return Err("missing closing pipe".to_owned());
    }
    let unsupported_whitespace = cell_whitespace(line);
    let [
        number,
        id,
        targets,
        foreign,
        linked,
        declared,
        blocks,
        headers,
    ]: [String; 8] = split_cells(line)
        .try_into()
        .map_err(|cells: Vec<String>| format!("expected 8 cells, found {}", cells.len()))?;
    if number.is_empty() {
        return Err("empty row number".to_owned());
    }
    if !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("row number must contain only ASCII digits".to_owned());
    }
    if id.is_empty() {
        return Err("empty site id cell".to_owned());
    }
    let Some(rest) = id.strip_prefix('`') else {
        return Err(if id.ends_with('`') {
            "site id missing opening backtick"
        } else {
            "site id missing both backticks"
        }
        .to_owned());
    };
    let id = rest
        .strip_suffix('`')
        .ok_or("site id missing closing backtick")?;
    if id.trim().is_empty() {
        return Err("empty site id between backticks".to_owned());
    }
    if line
        .match_indices('|')
        .any(|(at, _)| line.get(..at).is_some_and(ends_with_escape))
    {
        return Err("escaped pipe in the closed-list table".to_owned());
    }
    if unsupported_whitespace {
        return Err(CELL_WHITESPACE.to_owned());
    }
    let columns = [targets, foreign, linked, declared, blocks];
    if !id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        || !columns
            .iter()
            .chain([&headers])
            .all(|cell| stable_cell(cell))
    {
        return Err("cell syntax can change when rendered".to_owned());
    }
    Ok(AdrRow {
        number,
        id: id.to_owned(),
        columns,
        headers: parse_headers_cell(&headers),
    })
}

const CELL_WHITESPACE: &str = "unsupported cell whitespace in the closed-list table";

/// Check the source bytes, since the splitter trims each field.
fn cell_whitespace(line: &str) -> bool {
    line.chars()
        .any(|ch| ch.is_control() || (ch.is_whitespace() && ch != ' '))
}

/// Single-backtick spans and their separators must retain their text in HTML.
fn stable_cell(cell: &str) -> bool {
    let stable_plain = |plain: &str| {
        plain.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b' ' | b',' | b'.' | b'/' | b':' | b'(' | b')' | b'-')
        }) && !plain.contains("  ")
            && !bare_autolink(plain)
    };
    let mut parts = cell.split('`').peekable();
    if !parts.next().is_some_and(stable_plain) {
        return false;
    }
    while let Some(code) = parts.next() {
        if code.is_empty()
            || !printable_ascii(code)
            || code.starts_with(' ')
            || code.ends_with(' ')
            || code.contains("  ")
        {
            return false;
        }
        let Some(plain) = parts.next() else {
            return false;
        };
        if !stable_plain(plain) || (plain.is_empty() && parts.peek().is_some()) {
            return false;
        }
    }
    true
}

fn parse_headers_cell(cell: &str) -> Result<Vec<String>, String> {
    if cell == "`none`" {
        return Ok(Vec::new());
    }
    let headers = cell
        .split(", ")
        .map(|span| {
            span.strip_prefix('`')
                .and_then(|name| name.strip_suffix('`'))
                .map(str::to_owned)
                .ok_or_else(|| format!("expected a code span, found {span:?}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    validate_headers(&headers)?;
    Ok(headers)
}

fn validate_headers(headers: &[String]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for header in headers {
        if !valid_header_name(header) {
            return Err(format!("invalid header name {header:?}"));
        }
        if !seen.insert(header) {
            return Err(format!("duplicate header {header:?}"));
        }
    }
    Ok(())
}

fn valid_header_name(header: &str) -> bool {
    std::path::Path::new(header)
        .extension()
        .is_some_and(|ext| ext == "h")
        && header.split('/').all(|component| {
            let mut bytes = component.bytes();
            bytes
                .next()
                .is_some_and(|first| first.is_ascii_alphanumeric() || first == b'_')
                && bytes
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
        })
}

/// An odd run of backslashes escapes the final pipe into the last cell.
pub(crate) fn strip_closing_pipe(text: &str) -> Option<&str> {
    let inner = text.strip_suffix('|')?;
    (!ends_with_escape(inner)).then_some(inner)
}

fn ends_with_escape(text: &str) -> bool {
    let slashes = text.bytes().rev().take_while(|&byte| byte == b'\\').count();
    !slashes.is_multiple_of(2)
}

/// The trimmed cells of a Markdown table line, or nothing if it is not one.
pub(crate) fn split_cells(line: &str) -> Vec<String> {
    let Some(inner) = line
        .strip_prefix('|')
        .and_then(|rest| rest.strip_suffix('|'))
    else {
        return Vec::new();
    };
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut escaped = false;
    for character in inner.chars() {
        if character == '|' && !escaped {
            cells.push(cell.trim().to_owned());
            cell.clear();
        } else {
            cell.push(character);
        }
        escaped = character == '\\' && !escaped;
    }
    cells.push(cell.trim().to_owned());
    cells
}

/// The copy's departures from the ADR's table and from its own rules.
pub(crate) fn problems(inventory: &Inventory, adr: &str) -> Vec<String> {
    let mut found = match adr_rows(adr) {
        Ok(table) => table_problems(inventory, &table),
        Err(problems) => problems,
    };
    for row in &inventory.rows {
        found.extend(row_problems(row));
    }
    found
}

fn table_problems(inventory: &Inventory, table: &[AdrRow]) -> Vec<String> {
    let mut found = Vec::new();
    if table.is_empty() {
        found.push(no_table());
    }
    if table.len() != inventory.rows.len() {
        found.push(format!(
            "sites.json has {} rows and the ADR's table {}: the copy holds every row",
            inventory.rows.len(),
            table.len()
        ));
    }
    for (index, adr_row) in table.iter().enumerate() {
        let row = inventory.rows.get(index);
        let same_row = row.filter(|row| row.number == adr_row.number && row.id == adr_row.id);
        if let Some(row) = row
            && (same_row.is_none() || row.columns != adr_row.columns)
        {
            found.push(format!(
                "sites.json row {} ({}) differs from the ADR's row {} ({}): the copy keeps the \
                 table's text as written",
                row.number, row.id, adr_row.number, adr_row.id
            ));
        }
        let site = format!("row {} ({})", adr_row.number, adr_row.id);
        // The table governs: its own cells are read, and the copy's are
        // held equal to them above.
        let contract = match Contract::read(&adr_row.columns) {
            Ok(contract) => Some(contract),
            Err(problems) => {
                found.extend(
                    problems
                        .into_iter()
                        .map(|problem| format!("ADR {site} {problem}")),
                );
                None
            }
        };
        found.extend(header_problems(same_row, adr_row, contract.as_ref()));
        if let (Some(row), Some(contract)) = (same_row, &contract) {
            found.extend(contract_problems(row, contract));
        }
    }
    found
}

fn header_problems(
    row: Option<&Row>,
    adr_row: &AdrRow,
    contract: Option<&Contract>,
) -> Vec<String> {
    let mut found = Vec::new();
    let site = format!("row {} ({})", adr_row.number, adr_row.id);
    let approved = match &adr_row.headers {
        Ok(approved) => approved,
        Err(problem) => {
            found.push(format!("ADR {site} Linux ABI headers: {problem}"));
            return found;
        }
    };
    let ineligible = contract.is_some_and(|contract| !contract.declares_on_linux());
    if !approved.is_empty() && ineligible {
        found.push(format!(
            "ADR {site} Linux ABI headers: expected `none` for a row without a Linux foreign item"
        ));
    }
    let Some(row) = row else { return found };
    let (field, mirror) = if row.implemented() {
        (
            "code.headers",
            row.code.as_ref().map(|code| code.headers.as_slice()),
        )
    } else {
        ("approved_headers", row.approved_headers.as_deref())
    };
    if !row.implemented() && approved.is_empty() && mirror.is_some() {
        found.push(format!(
            "sites.json {site} approved_headers: forbidden when the ADR's Linux ABI headers say `none`"
        ));
    }
    let mirror = mirror.unwrap_or_default();
    if validate_headers(mirror).is_ok() && approved != mirror {
        found.push(format!(
            "sites.json {site} {field} differs from the ADR's Linux ABI headers: \
             expected {approved:?}, found {mirror:?}"
        ));
    }
    found
}

/// How a row's statuses depart from its clauses: one status for each
/// triple of its domain and none outside it, approved-only where the row
/// withholds a triple, and no implementation while a prerequisite is
/// pending (point 2).
fn contract_problems(row: &Row, contract: &Contract) -> Vec<String> {
    let mut found = Vec::new();
    let id = &row.id;
    let domain = contract.domain();
    for target in &domain {
        if !row.status.contains_key(*target) {
            found.push(format!(
                "{id}: no status for {target}, which the ADR's row covers"
            ));
        }
    }
    for (target, status) in &row.status {
        if !domain.contains(target.as_str()) {
            found.push(format!(
                "{id}: a status for {target}, which the ADR's row does not cover"
            ));
            continue;
        }
        if *status != Status::Implemented {
            continue;
        }
        if let Some(sheet) = contract.withheld_by(target) {
            found.push(format!(
                "{id}: implemented on {target}, which the ADR's row withholds under {sheet}"
            ));
        }
        for prerequisite in contract.pending(target) {
            found.push(format!(
                "{id}: implemented on {target}, but `pending({prerequisite})` leaves a \
                 prerequisite open, so it cannot be implemented until a change settles it \
                 (points 2 and 6.7)"
            ));
        }
    }
    if withheld_on_musl(row)
        && MUSL_GNU
            .iter()
            .any(|(musl, _)| contract.withheld_by(musl).is_none())
    {
        found.push(format!(
            "{id}: implemented on glibc and only approved on musl, but the ADR's row withholds \
             nothing on musl"
        ));
    }
    found
}

/// Whether a row is withheld on musl (ADR 0005, sheet 14): it has
/// qualified constants, and is implemented on each glibc target and only
/// approved on each musl one. The crate root's glibc-only gate then leaves
/// its module out of a musl build (`check-os` holds the two equal).
pub(crate) fn withheld_on_musl(row: &Row) -> bool {
    row.code
        .as_ref()
        .is_some_and(|code| !code.qualified.is_empty())
        && MUSL_GNU.iter().all(|(musl, gnu)| {
            row.status.get(*gnu) == Some(&Status::Implemented)
                && row.status.get(*musl) == Some(&Status::Approved)
        })
}

/// One row's departures from the copy's rules.
fn row_problems(row: &Row) -> Vec<String> {
    let mut found = Vec::new();
    let id = &row.id;
    for target in row.status.keys() {
        if !ALLOWLIST.contains(&target.as_str()) {
            found.push(format!(
                "{id}: {target} is not a target of ADR 0005, point 5.3"
            ));
        }
    }
    for (musl, gnu) in MUSL_GNU {
        if row.status.get(musl) != row.status.get(gnu) && !withheld_on_musl(row) {
            found.push(format!(
                "{id}: {musl} and {gnu} differ; a musl build compiles the glibc build's code, \
                 unless the row is implemented on glibc and only approved on musl because its \
                 qualified constants withhold it there"
            ));
        }
    }
    let implemented = row.implemented();
    match (&row.code, implemented) {
        (None, true) => found.push(format!("{id}: implemented, but its code is not recorded")),
        (Some(_), false) => found.push(format!(
            "{id}: code is recorded, but it is implemented nowhere"
        )),
        _ => {}
    }
    let site = format!("sites.json row {} ({id})", row.number);
    if let Some(headers) = &row.approved_headers {
        if implemented {
            found.push(format!(
                "{site} approved_headers: forbidden when any target is implemented"
            ));
        }
        if headers.is_empty() {
            found.push(format!(
                "{site} approved_headers: expected a nonempty array"
            ));
        }
        if let Err(reason) = validate_headers(headers) {
            found.push(format!("{site} approved_headers: {reason}"));
        }
    }
    if let Some(code) = &row.code {
        if let Err(reason) = validate_headers(&code.headers) {
            found.push(format!("{site} code.headers: {reason}"));
        }
        let declared = |name: &str| {
            code.extern_blocks
                .iter()
                .flat_map(|block| &block.items)
                .any(|item| item.name == name)
        };
        for block in &code.blocks {
            let callee = block.callee();
            let fits = match block.kind {
                BlockKind::Call => declared(callee),
                BlockKind::Read => READS.contains(&callee),
                BlockKind::Adopt => ADOPTIONS.contains(&callee),
                BlockKind::Write => block.zero_write(),
            };
            if !fits {
                found.push(format!(
                    "{id}: a {:?} block cannot hold `{}({})`",
                    block.kind,
                    block.operation,
                    block.arguments.join(", ")
                ));
            }
        }
    }
    found
}
