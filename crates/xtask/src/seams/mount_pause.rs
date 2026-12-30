// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recorded-text check for the direct mount's local pause exception (seams and
//! scheduling specification, 5.3, point 2, and 5.7a, point 3).
//!
//! Compares three recorded Rust pieces token for token against
//! `crates/ironafs-client/src/owner/idle_wait.rs` (comments and layout do not
//! count): `short_pause` (from its visibility or `fn` to its closing brace),
//! `PauseOutcome` (whole), and the pause statement in `Owner::idle_step`.
//! Requires `short_pause` and `PauseOutcome` each once at the top level of that
//! module file with no visibility in front, the pause statement once directly
//! in `Owner::idle_step` inside an inherent top-level `impl ... Owner` (not in
//! a closure, macro or nested function), and no other appearance of
//! `short_pause` in non-test `ironafs-client` source. Attributes before
//! `short_pause` stay with the allowance check.
//!
//! Limits that remain with review: what the names used in the recorded text
//! mean elsewhere (`interval`, `Unraised`, `Idle`, an import that renames
//! `Deadline`, and the constants' values), and macros defined elsewhere.

use std::cmp::Ordering;
use std::path::Path;

use super::{
    Found, Sampling, SourceFile, Violation, attribute_end, definitions, depth, inherent_impl_spans,
    keyword, starts_item,
};
use crate::rust_source::{self, Token, closing, ident, is_punct, line, punct};

/// The direct mount's local pause function.
pub(super) const FUNCTION: Sampling = Sampling {
    krate: "ironafs-client",
    path: "ironafs_client::owner::idle_wait::short_pause",
};

const CALLER_TYPE: &str = "Owner";
const CALLER_METHOD: &str = "idle_step";

pub(super) const PIECE_FUNCTION: &str = "short_pause";
pub(super) const PIECE_OUTCOME: &str = "PauseOutcome";
pub(super) const PIECE_CALL: &str = "Owner::idle_step pause call";
pub(super) const ALLOWANCE_ATTR: &str = "#[expect(clippy::disallowed_methods, reason = \"rule 7: the mount pause owns its fresh sample and deadline\")]";

/// Recorded text of `short_pause`, from its visibility or `fn` to its closing brace.
pub(super) const SHORT_PAUSE: &str = r"fn short_pause(
    clock: &dyn Clock,
    idle: &Idle,
    limit: Option<&SendLimit<'_>>,
    due: Due,
) -> PauseOutcome {
    let sample = clock.sample();
    if let Some(limit) = limit
        && let Err(reason) = limit.check_boot_at(sample.ok().map(|now| (now.boot, now.doubt.boot)))
    {
        return PauseOutcome::Cutoff(reason);
    }
    let Ok(now) = sample else {
        return PauseOutcome::ClockFailed;
    };
    let (kind, left) = interval(now, due, idle.next_receive, PAUSE);
    if now.doubt != idle.doubt
        || now.episodes != idle.episodes
        || idle.gap(now.boot)
        || idle.receive_due(now.boot)
        || left.is_zero()
    {
        return PauseOutcome::Turn;
    }
    if idle.stopped().is_some() {
        return PauseOutcome::Stopped;
    }
    let deadline = if kind == ClockKind::Boot {
        Deadline::boot_after(&now, &now, left)
    } else {
        Deadline::awake_after(&now, &now, left)
    };
    let Ok(deadline) = deadline else {
        return PauseOutcome::ClockFailed;
    };
    match clock.wait(&Unraised, &deadline, idle.watch.as_ref()) {
        Waited::Cancelled => PauseOutcome::Stopped,
        Waited::ClockFailed => PauseOutcome::ClockFailed,
        Waited::DeadlinePassed | Waited::Signalled => PauseOutcome::Turn,
    }
}";

/// Recorded text of `PauseOutcome`.
pub(super) const PAUSE_OUTCOME: &str = r"enum PauseOutcome {
    Turn,
    Stopped,
    ClockFailed,
    Cutoff(SendCutoff),
}";

/// Recorded text of the pause statement in `Owner::idle_step`.
pub(super) const CALL: &str = r"if pause && let Some(idle) = &self.idle {
    let outcome = short_pause(self.clock, idle, self.send_limit.as_ref(), self.due());
    if let PauseOutcome::Cutoff(reason) = outcome {
        self.stop(reason);
    }
    if outcome == PauseOutcome::ClockFailed || self.sample_clock().is_err() {
        self.fault();
    }
    self.stop_work();
}";

/// Minimal `idle_wait.rs` built from the recorded pieces, for controls and fixtures.
pub(super) fn control_source() -> String {
    format!(
        "impl<D: Datagram> Owner<'_, D> {{\n\
         pub fn idle_step(&mut self, device_no_progress: bool) -> IdleStep {{\n\
         {CALL}\n\
         self.idle_outcome()\n\
         }}\n\
         }}\n\
         {PAUSE_OUTCOME}\n\
         {ALLOWANCE_ATTR}\n\
         {SHORT_PAUSE}\n"
    )
}

/// Why a mount-pause rule failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    Differs(&'static str),
    MissingOutcome,
    DuplicateOutcome,
    MissingCall,
    ExtraUse,
}

/// Checks the recorded pieces and surrounding structural rules across `files`.
pub(super) fn check(files: &[&SourceFile], violations: &mut Vec<Violation>) {
    let client_files: Vec<&SourceFile> = files
        .iter()
        .copied()
        .filter(|file| file.krate == FUNCTION.krate)
        .collect();
    if client_files.is_empty() {
        return;
    }
    let module_files: Vec<&SourceFile> = client_files
        .iter()
        .copied()
        .filter(|file| FUNCTION.in_module_file(file))
        .collect();
    let defs: Vec<(&SourceFile, Found)> = module_files
        .iter()
        .flat_map(|&f| FUNCTION.definitions(f).into_iter().map(move |d| (f, d)))
        .collect();
    match defs.as_slice() {
        [] => violations.push(Violation::Missing {
            path: FUNCTION.path,
        }),
        [(f, d)] => compare_recorded(
            &f.path,
            PIECE_FUNCTION,
            f.tokens
                .get(item_start(&f.tokens, d.at)..=d.body.1)
                .unwrap_or_default(),
            SHORT_PAUSE,
            violations,
        ),
        _ => violations.push(Violation::Duplicate {
            path: FUNCTION.path,
        }),
    }

    let approved_call = module_files.first().and_then(|&first| {
        let outcomes: Vec<_> = module_files
            .iter()
            .flat_map(|&f| {
                top_level_enums(&f.tokens, PIECE_OUTCOME)
                    .into_iter()
                    .map(move |(s, e)| (f, s, e))
            })
            .collect();
        match outcomes.as_slice() {
            [] => push(violations, &first.path, 1, Reason::MissingOutcome),
            [(f, s, e)] => compare_recorded(
                &f.path,
                PIECE_OUTCOME,
                f.tokens.get(*s..=*e).unwrap_or_default(),
                PAUSE_OUTCOME,
                violations,
            ),
            [_, (f, s, _), ..] => push(
                violations,
                &f.path,
                line(&f.tokens, *s),
                Reason::DuplicateOutcome,
            ),
        }
        check_call(&module_files, first, violations)
    });

    for file in &client_files {
        for (at, token) in file.tokens.iter().enumerate() {
            if ident(Some(token)) != Some(FUNCTION.name()) {
                continue;
            }
            let in_def = defs
                .iter()
                .any(|(f, d)| f.path == file.path && d.at <= at && at <= d.body.1);
            let in_call = approved_call
                .is_some_and(|(p, s, e)| p == file.path.as_path() && s <= at && at < e);
            if !in_def && !in_call {
                push(violations, &file.path, token.line, Reason::ExtraUse);
            }
        }
    }
}

fn push(violations: &mut Vec<Violation>, file: &Path, at_line: usize, reason: Reason) {
    violations.push(Violation::MountPause {
        file: file.to_path_buf(),
        line: at_line,
        reason,
    });
}

fn check_call<'a>(
    module_files: &[&'a SourceFile],
    first: &'a SourceFile,
    violations: &mut Vec<Violation>,
) -> Option<(&'a Path, usize, usize)> {
    let mut idle_step_site = None;
    let mut stmts = Vec::new();
    for &file in module_files {
        let impls = inherent_impl_spans(&file.tokens, CALLER_TYPE);
        for found in definitions(&file.tokens, CALLER_METHOD) {
            if depth(&file.tokens, found.at) != 1
                || !impls.iter().any(|&(o, c)| o < found.at && found.at < c)
            {
                continue;
            }
            idle_step_site.get_or_insert((&file.path, line(&file.tokens, found.at)));
            let mut at = found.body.0 + 1;
            while at < found.body.1 {
                if is_punct(&file.tokens, at, ';') {
                    at += 1;
                    continue;
                }
                let end = next_statement(&file.tokens, at, found.body.1);
                if (at..end).any(|i| ident(file.tokens.get(i)) == Some(FUNCTION.name())) {
                    stmts.push((file, at, end));
                }
                at = end.max(at + 1);
            }
        }
    }
    let Some(&(f, s, e)) = stmts.first() else {
        let (path, at_line) = idle_step_site.unwrap_or((&first.path, 1));
        push(violations, path, at_line, Reason::MissingCall);
        return None;
    };
    if stmts.len() > 1
        && let Ok(want) = rust_source::tokens(CALL)
        && let Some(&(ef, es, ee)) = stmts.iter().find(|&&(mf, ms, me)| {
            first_diff_line(mf.tokens.get(ms..me).unwrap_or_default(), &want).is_none()
        })
    {
        return Some((ef.path.as_path(), es, ee));
    }
    compare_recorded(
        &f.path,
        PIECE_CALL,
        f.tokens.get(s..e).unwrap_or_default(),
        CALL,
        violations,
    );
    Some((f.path.as_path(), s, e))
}

fn compare_recorded(
    file: &Path,
    piece: &'static str,
    actual: &[Token],
    recorded: &str,
    violations: &mut Vec<Violation>,
) {
    let at_line = match rust_source::tokens(recorded) {
        Ok(expected) => first_diff_line(actual, &expected),
        Err(_) => Some(actual.first().map_or(1, |token| token.line)),
    };
    if let Some(at_line) = at_line {
        push(violations, file, at_line, Reason::Differs(piece));
    }
}

fn first_diff_line(actual: &[Token], expected: &[Token]) -> Option<usize> {
    for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
        if got.kind != want.kind
            || got.raw != want.raw
            || (index > 0 && got.after_literal != want.after_literal)
        {
            return Some(got.line);
        }
    }
    match actual.len().cmp(&expected.len()) {
        Ordering::Greater => actual.get(expected.len()).map(|token| token.line),
        Ordering::Less => actual.last().map(|token| token.line),
        Ordering::Equal => None,
    }
}

/// Walks back from an item's keyword over item qualifiers and any visibility.
fn item_start(tokens: &[Token], mut start: usize) -> usize {
    while start > 0
        && matches!(
            keyword(tokens, start - 1),
            Some("const" | "async" | "unsafe" | "extern")
        )
    {
        start -= 1;
    }
    if start > 0 && is_punct(tokens, start - 1, ')') {
        if let Some(open) = rust_source::opening(tokens, start - 1)
            && open > 0
            && keyword(tokens, open - 1) == Some("pub")
        {
            return open - 1;
        }
    } else if start > 0 && keyword(tokens, start - 1) == Some("pub") {
        return start - 1;
    }
    start
}

fn top_level_enums(tokens: &[Token], name: &str) -> Vec<(usize, usize)> {
    (0..tokens.len())
        .filter_map(|at| {
            let matches = keyword(tokens, at) == Some("enum")
                && ident(tokens.get(at + 1)) == Some(name)
                && depth(tokens, at) == 0;
            let open = matches
                .then(|| rust_source::type_stop(tokens, at + 2, tokens.len(), &['{']))
                .flatten()?;
            Some((item_start(tokens, at), closing(tokens, open)?))
        })
        .collect()
}

/// End of the direct statement starting at `start` inside a block closing at `close`.
fn next_statement(tokens: &[Token], start: usize, close: usize) -> usize {
    let mut at = start;
    while let Some(next) = attribute_end(tokens, at) {
        at = next.min(close);
    }
    let is_let = keyword(tokens, at) == Some("let");
    let block_led = starts_item(tokens, at)
        || is_punct(tokens, at, '{')
        || matches!(
            keyword(tokens, at),
            Some("if" | "match" | "loop" | "while" | "for" | "unsafe" | "async")
        );
    while at < close {
        match punct(tokens.get(at)) {
            Some(';') => return at + 1,
            Some('(' | '[') => at = closing(tokens, at).map_or(close, |c| (c + 1).min(close)),
            Some('{') => {
                let after = closing(tokens, at).map_or(close, |c| (c + 1).min(close));
                let braced_macro = !is_let && at > start && is_punct(tokens, at - 1, '!');
                if (block_led || braced_macro)
                    && !is_punct(tokens, after, '=')
                    && keyword(tokens, after) != Some("in")
                {
                    if keyword(tokens, after) == Some("else") {
                        at = after + 1;
                        continue;
                    }
                    if !is_punct(tokens, after, '.') {
                        return after;
                    }
                }
                at = after;
            }
            _ => at += 1,
        }
    }
    close
}
