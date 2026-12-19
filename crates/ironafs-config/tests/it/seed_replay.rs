// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through their fuzz targets' checks.

use std::fs;
use std::path::Path;

use ironafs_config::{CellName, CellNameError, Document, SyntaxError, SyntaxErrorKind};

use super::cell_name_invariants;
use super::invariants::check_input;
use super::syntax::comments;

/// Reads a named seed from its target's tracked corpus.
#[track_caller]
fn read_seed(target: &str, name: &str) -> Vec<u8> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/seeds")
        .join(target);
    fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{target}/{name}: {error}"))
}

/// Reads the named syntax seed from the tracked corpus and checks it.
///
/// # Panics
///
/// Panics if the seed cannot be read or the parser violates an invariant.
#[track_caller]
fn replay_seed(name: &str) {
    let _ = check_input(&read_seed("ironafs-config_syntax", name));
}

/// Checks the file-cap fixture's bytes, then replays it through the syntax checks.
#[track_caller]
fn replay_file_cap_seed(name: &str, size: usize) -> Result<Document, SyntaxError> {
    check_input(&file_cap_seed("ironafs-config_syntax", name, size))
}

/// Replays a raw cell name through the constructor's checks.
#[track_caller]
fn replay_cell_name_seed(name: &str, size: usize) -> Result<CellName, CellNameError> {
    let input = read_seed("ironafs-config_cell_name", name);
    assert_eq!(input.len(), size, "{name}");
    assert!(input.ends_with(b"."), "{name}: missing final dot");
    cell_name_invariants::check_input(&input).unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn replay_cell_name_accepts_254_bytes_with_final_dot() {
    let label = "a".repeat(63);
    let canonical = format!("{label}.{label}.{label}.{}", "a".repeat(61));
    assert_eq!(
        replay_cell_name_seed("name-at-cap-with-final-dot", 254)
            .as_ref()
            .map(CellName::as_str),
        Ok(canonical.as_str())
    );
}

#[test]
fn replay_cell_name_refuses_255_bytes_with_final_dot() {
    assert_eq!(
        replay_cell_name_seed("name-over-cap-with-final-dot", 255),
        Err(CellNameError::TooLong { offset: 253 })
    );
}

#[test]
fn replay_syntax_accepts_262144_bytes_of_comments() {
    assert_eq!(
        replay_file_cap_seed("file-at-cap", 262_144)
            .map(|document| (document.tables().count(), document.entries().count())),
        Ok((0, 0))
    );
}

#[test]
fn replay_syntax_refuses_262145_bytes_without_a_position() {
    assert_eq!(
        replay_file_cap_seed("file-over-cap", 262_145)
            .map_err(|error| (error.kind(), error.position())),
        Err((SyntaxErrorKind::FileTooLarge, None))
    );
}

#[test]
fn replay_accepted() {
    replay_seed("accepted");
}

#[test]
fn replay_bidi_control() {
    replay_seed("bidi-control");
}

#[test]
fn replay_empty() {
    replay_seed("empty");
}

#[test]
fn replay_float() {
    replay_seed("float");
}

#[test]
fn replay_line_at_cap() {
    replay_seed("line-at-cap");
}

#[test]
fn replay_line_over_cap() {
    replay_seed("line-over-cap");
}

#[test]
fn replay_not_a_table() {
    replay_seed("not-a-table");
}

#[test]
fn replay_too_deep() {
    replay_seed("too-deep");
}

/// Checks the byte length and comment layout shared by the boundary seeds.
#[track_caller]
fn file_cap_seed(target: &str, name: &str, size: usize) -> Vec<u8> {
    let input = read_seed(target, name);
    assert_eq!(input.len(), size, "{target}/{name}");
    assert!(
        input == comments(size, 64),
        "{target}/{name}: different comment bytes"
    );
    input
}

#[test]
fn replay_local_file_cap_seeds() {
    use super::schema_invariants::check_local;
    use ironafs_config::{SchemaErrorKind, SyntaxReason};
    let target = "ironafs-config_local";
    let input = file_cap_seed(target, "file-at-cap", 262_144);
    assert_eq!(check_local(&input).unwrap().settings().len(), 0);
    let input = file_cap_seed(target, "file-over-cap", 262_145);
    let refused = check_local(&input).unwrap_err();
    assert_eq!(
        refused.first().kind(),
        &SchemaErrorKind::Syntax(SyntaxReason::FileTooLarge)
    );
    assert_eq!(refused.first().position(), None);
}

#[test]
fn replay_policy_source_file_cap_seeds() {
    use super::schema_invariants::check_policy;
    use ironafs_config::{SchemaErrorKind, SyntaxReason};
    let target = "ironafs-config_policy_source";
    let input = file_cap_seed(target, "file-at-cap", 262_144);
    assert_eq!(check_policy(&input).values().unwrap().settings().len(), 0);
    let input = file_cap_seed(target, "file-over-cap", 262_145);
    let refused = check_policy(&input);
    let refusal = refused.values().unwrap_err();
    assert_eq!(
        refusal.kind(),
        &SchemaErrorKind::Syntax(SyntaxReason::FileTooLarge)
    );
    assert_eq!(refusal.position(), None);
}
