// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recorded-text check for the direct mount's local pause exception (seams and
//! scheduling specification, 5.3, point 2, and 5.7a, point 3).
//!
//! Compares three recorded Rust pieces token for token with exact spellings
//! against `crates/ironafs-client/src/owner/idle_wait.rs` (comments and layout
//! do not count): `short_pause` (from its visibility or `fn` to its closing
//! brace), `PauseOutcome` (whole), and the pause statement in
//! `Owner::idle_step`. Requires `short_pause` and `PauseOutcome` each once at
//! the top level of that module file with no visibility in front, the pause
//! statement once directly in `Owner::idle_step` inside an inherent top-level
//! `impl ... Owner` (not in a closure, macro or nested function), and no other
//! appearance of `short_pause` in non-test `ironafs-client` source. Attributes
//! before `short_pause` stay with the allowance check.
//!
//! Whether and when the pause runs is held by the owner's tests, not here.
//! Limits that remain with review: what the names used in the recorded text
//! mean elsewhere (`interval`, `Unraised`, `Idle`, an import that renames
//! `Deadline`, and the constants' values), and macros defined elsewhere.

use std::cmp::Ordering;
use std::path::Path;

use super::{
    Found, Sampling, SourceFile, Violation, definitions, depth, inherent_impl_spans, keyword,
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
         const {{ assert!(PAUSE.as_nanos() > 0); }}\n\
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
            f,
            PIECE_FUNCTION,
            item_start(&f.tokens, d.at),
            d.body.1,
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
            [(f, s, e)] => compare_recorded(f, PIECE_OUTCOME, *s, *e, PAUSE_OUTCOME, violations),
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
    let Ok((_, want)) = rust_source::spelled_tokens(CALL) else {
        return None;
    };
    let call_len = want.len();
    let mut idle_step_site = None;
    let mut first_pause = None;
    let mut first_match = None;
    for &file in module_files {
        let impls = inherent_impl_spans(&file.tokens, CALLER_TYPE);
        for found in definitions(&file.tokens, CALLER_METHOD) {
            if depth(&file.tokens, found.at) != 1
                || !impls.iter().any(|&(o, c)| o < found.at && found.at < c)
            {
                continue;
            }
            idle_step_site.get_or_insert((&file.path, line(&file.tokens, found.at)));
            first_pause = first_pause.or_else(|| {
                (found.body.0 + 1..found.body.1)
                    .find(|&i| ident(file.tokens.get(i)) == Some(FUNCTION.name()))
                    .map(|pos| (file, pos))
            });
            let mut at = found.body.0 + 1;
            while at < found.body.1 {
                let end = at + call_len;
                let exact = matches!(punct(file.tokens.get(at - 1)), Some('{' | '}' | ';'))
                    && end <= found.body.1
                    && is_punct(&file.tokens, end - 1, '}')
                    && keyword(&file.tokens, end) != Some("else")
                    && !is_punct(&file.tokens, end, '.')
                    && spelled_slice(file, at, end - 1).is_some_and(|(_, got)| got == want);
                if exact {
                    first_match.get_or_insert((file.path.as_path(), at, end));
                    at = end;
                    continue;
                }
                at = match punct(file.tokens.get(at)) {
                    Some('(' | '[' | '{') => {
                        closing(&file.tokens, at).map_or(found.body.1, |c| c + 1)
                    }
                    _ => at + 1,
                };
            }
        }
    }
    if first_match.is_some() {
        return first_match;
    }
    if let Some((file, at)) = first_pause {
        push(
            violations,
            &file.path,
            line(&file.tokens, at),
            Reason::Differs(PIECE_CALL),
        );
        return Some((file.path.as_path(), at, at + 1));
    }
    let (path, at_line) = idle_step_site.unwrap_or((&first.path, 1));
    push(violations, path, at_line, Reason::MissingCall);
    None
}

fn spelled_slice(file: &SourceFile, start: usize, end: usize) -> Option<(Vec<Token>, Vec<String>)> {
    let from = file.tokens.get(start)?.start;
    let to = file.tokens.get(end)?.start.checked_add(1)?;
    let text: String = file.chars.get(from..to)?.iter().collect();
    rust_source::spelled_tokens(&text).ok()
}

fn compare_recorded(
    file: &SourceFile,
    piece: &'static str,
    start: usize,
    end: usize,
    recorded: &str,
    violations: &mut Vec<Violation>,
) {
    let base = line(&file.tokens, start).max(1);
    let at_line = match (
        spelled_slice(file, start, end),
        rust_source::spelled_tokens(recorded).ok(),
    ) {
        (Some((toks, got)), Some((_, want))) => got
            .iter()
            .zip(&want)
            .position(|(a, b)| a != b)
            .and_then(|i| toks.get(i))
            .or_else(|| match got.len().cmp(&want.len()) {
                Ordering::Greater => toks.get(want.len()),
                Ordering::Less => toks.last(),
                Ordering::Equal => None,
            })
            .map(|t| base + t.line - 1),
        _ => Some(base),
    };
    if let Some(at_line) = at_line {
        push(violations, &file.path, at_line, Reason::Differs(piece));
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
