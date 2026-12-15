// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The closed source predicates of ADR 0005, sheets 1 and 24.

use std::collections::BTreeSet;
use std::path::Path;

use super::CrateFile;
use super::binding::Observed;
use super::contract::{Clause, Column, Contract};
use super::grammar::{self, Attr, Item, Kind, Span, Vis};
use super::operand::{self, Call, Local, Reader, Record, Type};
use super::resolve::{COMPILER_FENCE, Resolved};
use super::scan::{SiteKind, plain_path};
use crate::rust_source::{
    Token, TokenKind, closing, ident, integer_literal, tokens_with_strings, use_items,
};

const CLOCK: &str = "clock_private_site";
const WIPE: &str = "wipe_exclusive_slice_and_order";
const OUTPUT: &str =
    "output operand is not an exclusive borrow of a zero-initialized local timespec";
const CLOCK_ID: &str = "read must select the ABI clock id from OsClock";
const CLOCK_STATUS: &str =
    "clock status must be checked immediately and capture errno on every nonzero result";
const CLOCK_FIELDS: &str = "clock output must be forwarded as seconds then nanoseconds";
const CLOCK_EXPORT: &str = "read_clock must be the exported linux_clock::read_clock";
const CLOCK_WRAPPER: &str = "read_clock must forward the read result to nanos";
const NANOS: &str = "nanos must reject invalid fields and check arithmetic";
const HELPER_USE: &str = "private helper has an additional or unresolved production use";
const WIPE_EXPORT: &str = "wipe must be the exported mem_wipe::wipe";
const WIPE_FENCE: &str = "the sole SeqCst compiler fence must follow the slice loop";
const WIPE_HELPER: &str =
    "the wipe helper must write zero directly through its exclusive byte reference";

/// A single selection governs both enforcement and gap reporting.
pub(super) fn enforces(clause: &Clause) -> bool {
    clause.name == "source_proof" && matches!(clause.name_at(0), Some(CLOCK | WIPE))
}

/// The two closed predicates require every operand clause on their row
/// to have a checker.
pub(super) fn requires_operands(clauses: &[&Clause]) -> bool {
    clauses.iter().any(|clause| enforces(clause))
}

/// Source proofs follow structural and operand binding, so faults already
/// refused there keep their diagnostics.
pub(super) fn problems(
    contract: &Contract,
    target: &str,
    reader: &Reader<'_, '_>,
    sites: &[Observed<'_>],
    records: &[Record],
) -> Vec<String> {
    let clauses = contract.on(Column::Foreign, target);
    let mut found = Vec::new();
    for clause in clauses.iter().copied().filter(|clause| enforces(clause)) {
        let result = match clause.name_at(0) {
            Some(CLOCK) => clock(reader, sites),
            Some(WIPE) => wipe(reader, sites, records),
            _ => continue,
        };
        if let Err(reason) = result {
            found.push(format!("{clause} failed: {reason}"));
        }
    }
    if requires_operands(&clauses) {
        for clause in clauses {
            if matches!(clause.name.as_str(), "arg" | "pointee" | "operand_type")
                && !operand::enforces(contract, target, clause)
            {
                found.push(format!("has no operand checker for `{clause}`"));
            }
        }
    }
    found
}

/// Compare a complete span with the admitted tokens. The lexer retains
/// the boundaries of tokens and marks literals even when it drops them.
fn matches(file: &CrateFile, (start, end): Span, shape: &str) -> bool {
    let Some(source) = file.tokens.get(start..end) else {
        return false;
    };
    !file
        .tokens
        .get(end)
        .is_some_and(|token| token.after_literal)
        && tokens_with_strings(shape).is_ok_and(|pattern| {
            source
                .iter()
                .map(token_shape)
                .eq(pattern.iter().map(token_shape))
        })
}

fn token_shape(token: &Token) -> (&TokenKind, bool, bool) {
    (&token.kind, token.raw, token.after_literal)
}

fn definition<'a>(
    reader: &'a Reader<'_, '_>,
    from: &CrateFile,
    path: &str,
) -> Option<(Resolved, &'a CrateFile, &'a Item)> {
    let resolved = reader.modules.resolve(path, &from.path).ok()?;
    let (file, item) = reader.declaration(&resolved)?;
    Some((resolved, file, item))
}

/// Bind the site's file to the wrapper named by the crate's public export.
fn exported_wrapper<'a>(
    reader: &'a Reader<'_, '_>,
    file: &CrateFile,
    module: &str,
    name: &str,
    gate: &str,
) -> Option<&'a Item> {
    if file.path != Path::new(&format!("src/{module}.rs")) {
        return None;
    }
    let canonical = format!("crate::{module}::{name}");
    let (resolved, defining, wrapper) = definition(reader, file, &canonical)?;
    let root = reader.source(Path::new("src/lib.rs"))?;
    let items = &root.scan.facts.parsed.items;
    let declared = format!("{gate} mod {module};");
    let exported = format!("{gate} pub use {module}::{name};");
    (resolved.path == canonical
        && defining.path == file.path
        && items
            .iter()
            .any(|item| matches(root, (item.start, item.end), &declared))
        && items
            .iter()
            .any(|item| matches(root, (item.start, item.end), &exported)))
    .then_some(wrapper)
}

fn site<'a>(
    reader: &'a Reader<'_, '_>,
    sites: &[Observed<'a>],
    operation: &str,
) -> Option<Call<'a>> {
    let mut blocks = sites
        .iter()
        .filter(|site| matches!(&site.site.kind, SiteKind::Block { .. }));
    let site = blocks.next()?;
    if blocks.next().is_some() {
        return None;
    }
    let file = reader.source(site.file)?;
    let span = site.site.call.as_ref()?;
    let (path, _) = plain_path(&file.tokens, span.callee.0)?;
    if !reader.path_is(file, &path, operation) {
        return None;
    }
    Call::read(
        file,
        operand::enclosing(file, site.site.at)?,
        site.site.at,
        span,
    )
}

fn body(file: &CrateFile, function: &Item, visibility: &Vis, signature: &str) -> Option<Span> {
    let (open, close) = function.body?;
    (operand::plain_function(file, function)
        && &function.vis == visibility
        && matches(file, (function.keyword, open), signature))
    .then_some((open + 1, close))
}

fn check_use(
    reader: &Reader<'_, '_>,
    file: &CrateFile,
    callee: usize,
    helper: &Resolved,
) -> Result<(), &'static str> {
    reader
        .helper_uses(
            file,
            &BTreeSet::from([callee]),
            helper,
            HELPER_USE,
            HELPER_USE,
        )
        .map_err(|_| HELPER_USE)
}

fn clock(reader: &Reader<'_, '_>, sites: &[Observed<'_>]) -> Result<(), &'static str> {
    let call = site(
        reader,
        sites,
        "crate::linux_clock::abi::foreign::clock_gettime",
    )
    .ok_or(OUTPUT)?;
    let file = call.file;
    let wrapper = exported_wrapper(
        reader,
        file,
        "linux_clock",
        "read_clock",
        r#"#[cfg(target_os = "linux")]"#,
    )
    .ok_or(CLOCK_EXPORT)?;
    let (start, close) = body(
        file,
        call.function,
        &Vis::Private,
        "fn read(clock: OsClock) -> io::Result<(core::ffi::c_int, (i64, i64))>",
    )
    .ok_or(CLOCK_ID)?;
    let [select, object, pointer] = call.before.as_slice() else {
        return Err(OUTPUT);
    };
    if select.0 != start
        || !matches(
            file,
            *select,
            "
            let id: core::ffi::c_int = match clock {
                OsClock::Boot => CLOCK_BOOTTIME,
                OsClock::Awake => CLOCK_MONOTONIC,
            };
        ",
        )
        || !reader.path_is(file, "OsClock::Boot", "crate::clock::OsClock::Boot")
        || !reader.path_is(file, "OsClock::Awake", "crate::clock::OsClock::Awake")
        || !reader.path_is(
            file,
            "CLOCK_BOOTTIME",
            "crate::linux_clock::abi::CLOCK_BOOTTIME",
        )
        || !reader.path_is(
            file,
            "CLOCK_MONOTONIC",
            "crate::linux_clock::abi::CLOCK_MONOTONIC",
        )
    {
        return Err(CLOCK_ID);
    }
    if !clock_output(reader, &call, *object, *pointer)
        || select.1 != object.0
        || object.1 != pointer.0
    {
        return Err(OUTPUT);
    }
    let unsafe_at = call.span.callee.0 - 2;
    let status_head =
        operand::strip_attributes(&file.tokens, pointer.1, close).ok_or(CLOCK_STATUS)?;
    let status_end = call.span.end + 2;
    if !matches(file, (status_head, unsafe_at), "let status =")
        || !matches(file, (call.span.end, status_end), "};")
        || !reader.path_is(
            file,
            "io::Error::last_os_error",
            "std::io::Error::last_os_error",
        )
    {
        return Err(CLOCK_STATUS);
    }
    // The branch ends at the first outer closing brace, leaving the
    // successful tail to be checked as its own expression.
    let guard = grammar::first_at_depth(&file.tokens, status_end, close, &['{'])
        .and_then(|open| closing(&file.tokens, open))
        .ok_or(CLOCK_STATUS)?;
    if !matches(
        file,
        (status_end, guard + 1),
        "if status != 0 { return Err(io::Error::last_os_error()); }",
    ) {
        return Err(CLOCK_STATUS);
    }
    if !matches(
        file,
        (guard + 1, close),
        "Ok((id, (time.tv_sec, time.tv_nsec)))",
    ) {
        return Err(CLOCK_FIELDS);
    }
    clock_wrapper(reader, file, wrapper)
}

fn clock_output(reader: &Reader<'_, '_>, call: &Call<'_>, object: Span, pointer: Span) -> bool {
    let file = call.file;
    let [id, out] = call.span.arguments.as_slice() else {
        return false;
    };
    let Some(local) = Local::read(&file.tokens, pointer) else {
        return false;
    };
    let Some(timespec @ Type::Struct(_)) = reader.expected_type(file, "timespec") else {
        return false;
    };
    matches(
        file,
        object,
        "let mut time = timespec { tv_sec: 0, tv_nsec: 0, };",
    ) && reader.path_is(file, "timespec", "crate::linux_clock::abi::timespec")
        && matches(file, (pointer.0, local.ty.0), "let out:")
        && reader.read_type(file, local.ty, 0)
            == Some(Type::Pointer {
                mutable: true,
                to: Box::new(timespec),
            })
        && matches(file, local.init, "&raw mut time")
        && matches(file, *id, "id")
        && matches(file, *out, "out")
}

fn clock_wrapper(
    reader: &Reader<'_, '_>,
    file: &CrateFile,
    wrapper: &Item,
) -> Result<(), &'static str> {
    let (helper, _, _) = definition(reader, file, "read").ok_or(CLOCK_WRAPPER)?;
    let (start, end) = body(
        file,
        wrapper,
        &Vis::Pub,
        "fn read_clock(clock: OsClock) -> Result<u64, ClockError>",
    )
    .ok_or(CLOCK_WRAPPER)?;
    if !matches(
        file,
        (start, end),
        "
            let time = read(clock).map(|reading| {
                let (_, time) = reading;
                time
            });
            nanos(clock, time)
        ",
    ) {
        return Err(CLOCK_WRAPPER);
    }
    check_use(reader, file, start + 3, &helper)?;
    let (resolved, shared, nanos) = definition(reader, file, "nanos").ok_or(NANOS)?;
    if resolved.path == "crate::clock::nanos" && nanos_conversion(reader, shared, nanos) {
        Ok(())
    } else {
        Err(NANOS)
    }
}

fn nanos_conversion(reader: &Reader<'_, '_>, file: &CrateFile, function: &Item) -> bool {
    let Some(span) = body(
        file,
        function,
        &Vis::Crate,
        "fn nanos(clock: OsClock, read: io::Result<(i64, i64)>) -> Result<u64, ClockError>",
    ) else {
        return false;
    };
    let Some((_, _, scale)) = definition(reader, file, "NANOS_PER_SECOND") else {
        return false;
    };
    let Some((equals, end)) = scale.initializer else {
        return false;
    };
    let value = file
        .tokens
        .get(equals + 1)
        .filter(|token| !token.raw && !token.after_literal)
        .and_then(|token| integer_literal(ident(Some(token))?));
    // Shared files do not have the row import or attribute grammar. Close
    // the conversion's environment here, alongside its complete body.
    shared_clock_scope(reader, file)
        && scale.kind == Kind::Const
        && matches(
            file,
            (scale.keyword, equals + 1),
            "const NANOS_PER_SECOND: u64 =",
        )
        && equals + 2 == end
        && matches!(value, Some((1_000_000_000, _, None | Some("u64"))))
        && file
            .tokens
            .get(end)
            .is_some_and(|token| !token.after_literal)
        && matches(
            file,
            span,
            "
            let (seconds, nanos) = read.map_err(|error| ClockError::Failed { clock, error })?;
            let invalid = ClockError::Invalid { clock, seconds, nanos, };
            let Ok(whole) = u64::try_from(seconds) else { return Err(invalid); };
            let Ok(part) = u64::try_from(nanos) else { return Err(invalid); };
            if part >= NANOS_PER_SECOND { return Err(invalid); }
            whole.checked_mul(NANOS_PER_SECOND)
                .and_then(|total| total.checked_add(part))
                .ok_or(ClockError::Overflow { clock })
        ",
        )
}

fn shared_clock_scope(reader: &Reader<'_, '_>, file: &CrateFile) -> bool {
    let Some(root) = reader.source(Path::new("src/lib.rs")) else {
        return false;
    };
    let root_items = &root.scan.facts.parsed;
    let facts = &file.scan.facts;
    // The crate and the clock module keep the ordinary prelude. In
    // particular, a cfg attribute on the module can suppress it.
    file.path == Path::new("src/clock.rs")
        && root_items
            .inner
            .iter()
            .all(|attr| doc_attribute(root, *attr))
        && root_items
            .items
            .iter()
            .any(|item| matches(root, (item.start, item.end), "mod clock;"))
        && facts.parsed.unreadable.is_empty()
        && facts.parsed.inner.is_empty()
        && facts.parsed.items.iter().all(|item| clock_item(file, item))
        && use_items(&file.tokens).iter().all(|usage| {
            usage.depth == 0
                && ["std::io", "std::fmt", "std::error::Error"]
                    .iter()
                    .any(|path| matches(file, usage.tree, path))
        })
        && facts.imports.iter().any(|import| import.name == "io")
}

/// Admit only the clock module's own definitions and attributes. A macro
/// can introduce a binding that the scan's definition list cannot see.
fn clock_item(file: &CrateFile, item: &Item) -> bool {
    match (&item.kind, item.name.as_deref()) {
        (Kind::Use, _) => item.vis == Vis::Private && item.attrs.is_empty(),
        (Kind::Mod, Some("tests")) => {
            matches(file, (item.start, item.end), "#[cfg(test)] mod tests;")
        }
        (Kind::Const, Some("NANOS_PER_SECOND")) | (Kind::Fn, Some("nanos")) => {
            conversion_attributes(file, item)
        }
        (Kind::Enum, Some(name @ ("OsClock" | "ClockError"))) => {
            let derive = if name == "OsClock" {
                "derive(Clone, Copy, Debug, PartialEq, Eq)"
            } else {
                "derive(Debug)"
            };
            item.attrs.iter().all(|attr| {
                doc_attribute(file, *attr) || matches(file, (attr.open + 1, attr.close), derive)
            })
        }
        (Kind::Impl(_), _) => {
            item.attrs.iter().all(|attr| doc_attribute(file, *attr))
                && item.body.is_some_and(|(open, _)| {
                    [
                        "impl OsClock",
                        "impl PartialEq for ClockError",
                        "impl fmt::Display for ClockError",
                        "impl Error for ClockError",
                    ]
                    .iter()
                    .any(|header| matches(file, (item.keyword, open), header))
                })
        }
        _ => false,
    }
}

fn doc_attribute(file: &CrateFile, attr: Attr) -> bool {
    matches(file, (attr.open + 1, attr.open + 2), "doc")
}

fn conversion_attributes(file: &CrateFile, item: &Item) -> bool {
    item.attrs.iter().all(|attr| {
        let start = attr.open + 1;
        let Some(reason) = attr.close.checked_sub(3) else {
            return false;
        };
        doc_attribute(file, *attr)
            || matches(
                file,
                (start, reason),
                "cfg_attr(all(not(target_os = \"linux\"), not(test)), expect(dead_code, reason =",
            ) && matches!(
                file.tokens.get(reason).map(|token| &token.kind),
                Some(TokenKind::Str(_))
            ) && matches!(
                file.tokens.get(reason + 1..attr.close),
                Some([
                    Token {
                        kind: TokenKind::Punct(')'),
                        ..
                    },
                    Token {
                        kind: TokenKind::Punct(')'),
                        after_literal: false,
                        ..
                    },
                ])
            )
    })
}

fn wipe(
    reader: &Reader<'_, '_>,
    sites: &[Observed<'_>],
    records: &[Record],
) -> Result<(), &'static str> {
    let call = site(reader, sites, "core::ptr::write_volatile").ok_or(WIPE_HELPER)?;
    let file = call.file;
    let wrapper = exported_wrapper(reader, file, "mem_wipe", "wipe", "").ok_or(WIPE_EXPORT)?;
    let (start, close) =
        body(file, call.function, &Vis::Private, "fn zero(byte: &mut u8)").ok_or(WIPE_HELPER)?;
    let [pointer] = call.before.as_slice() else {
        return Err(WIPE_HELPER);
    };
    let Some(local) = Local::read(&file.tokens, *pointer) else {
        return Err(WIPE_HELPER);
    };
    let [address, value] = call.span.arguments.as_slice() else {
        return Err(WIPE_HELPER);
    };
    let head = operand::strip_attributes(&file.tokens, pointer.1, close).ok_or(WIPE_HELPER)?;
    if pointer.0 != start
        || !matches(file, (start, local.ty.0), "let byte:")
        || reader.read_type(file, local.ty, 0)
            != Some(Type::Pointer {
                mutable: true,
                to: Box::new(Type::Named("u8".to_owned())),
            })
        || !matches(file, local.init, "byte")
        || !matches(file, *address, "byte")
        || !(matches(file, *value, "0")
            || matches(file, *value, "0_u8")
            || matches(file, *value, "0u8"))
        || !matches(file, (head, call.span.callee.0 - 2), "let () =")
        || !matches(file, (call.span.end, close), "};")
    {
        return Err(WIPE_HELPER);
    }
    let (helper, _, _) = definition(reader, file, "zero").ok_or(WIPE_HELPER)?;
    let (start, end) =
        body(file, wrapper, &Vis::Pub, "fn wipe(buffer: &mut [u8])").ok_or(WIPE_FENCE)?;
    let fences = records
        .iter()
        .filter(|record| {
            record.subject.is_none()
                && record.operation.strip_prefix("safe_call ") == Some(COMPILER_FENCE)
        })
        .count();
    if fences != 1
        || !matches(
            file,
            (start, end),
            "
            for byte in buffer.iter_mut() { zero(byte); }
            compiler_fence(Ordering::SeqCst);
        ",
        )
        || !reader.path_is(file, "compiler_fence", COMPILER_FENCE)
        || !reader.path_is(
            file,
            "Ordering::SeqCst",
            "core::sync::atomic::Ordering::SeqCst",
        )
    {
        return Err(WIPE_FENCE);
    }
    let callee = grammar::first_at_depth(&file.tokens, start, end, &['{']).ok_or(WIPE_FENCE)? + 1;
    check_use(reader, file, callee, &helper)
}
