// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cell-name rule's invariants (`docs/specs/config-syntax.md`, section
//! 5.7), shared by the property tests, seed replay and fuzz target.

use ironafs_config::{CellName, CellNameError};

/// Checks determinism, canonical form, spelling equivalence and refusal
/// offsets, returning the constructor's outcome when its invariants hold.
///
/// # Errors
/// Returns a description of any broken invariant.
pub(super) fn check_input(input: &[u8]) -> Result<Result<CellName, CellNameError>, String> {
    let first = CellName::new(input);
    if CellName::new(input) != first {
        return Err("the same input gave another result".to_string());
    }

    let flipped: Vec<_> = input
        .iter()
        .map(|byte| {
            if byte.is_ascii_lowercase() {
                byte.to_ascii_uppercase()
            } else {
                byte.to_ascii_lowercase()
            }
        })
        .collect();
    if CellName::new(&flipped) != first {
        return Err("flipping ASCII case gave another result".to_string());
    }

    match &first {
        Ok(name) => {
            has_rule_shape(name.as_str())?;
            let canonical = name.as_str().as_bytes();
            let body = input.strip_suffix(b".");
            if canonical != body.unwrap_or(input).to_ascii_lowercase() {
                return Err(format!("stored {:?}", name.as_str()));
            }
            if CellName::new(canonical).as_ref() != Ok(name) {
                return Err("the canonical form gave another result".to_string());
            }
            let alternate = if let Some(without_dot) = body {
                CellName::new(without_dot)
            } else {
                let mut with_dot = input.to_vec();
                with_dot.push(b'.');
                CellName::new(&with_dot)
            };
            if alternate.as_ref() != Ok(name) {
                return Err("changing one final dot gave another result".to_string());
            }
        }
        Err(error) => check_refusal(input, *error)?,
    }
    Ok(first)
}

/// The rule's shape, checked directly on a constructed name.
fn has_rule_shape(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 253 {
        return Err(format!("length {}", name.len()));
    }
    for label in name.split('.') {
        let bytes = label.as_bytes();
        if bytes.is_empty() || bytes.len() > 63 {
            return Err(format!("label {label:?}"));
        }
        if bytes.first() == Some(&b'-') || bytes.last() == Some(&b'-') {
            return Err(format!("edge hyphen in {label:?}"));
        }
        if !bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
        {
            return Err(format!("octet in {label:?}"));
        }
    }
    Ok(())
}

/// A refusal's byte offset is inside the input, or zero for empty input.
fn check_refusal(input: &[u8], error: CellNameError) -> Result<(), String> {
    let (CellNameError::Empty { offset }
    | CellNameError::TwoFinalDots { offset }
    | CellNameError::TooLong { offset }
    | CellNameError::EmptyLabel { offset }
    | CellNameError::LabelTooLong { offset }
    | CellNameError::Underscore { offset }
    | CellNameError::NotAscii { offset }
    | CellNameError::InvalidOctet { offset, .. }
    | CellNameError::HyphenAtLabelEdge { offset }) = error
    else {
        return Err(format!("unrecognised cell-name refusal: {error:?}"));
    };
    if offset >= input.len().max(1) {
        return Err(format!("offset {offset} outside {} bytes", input.len()));
    }
    Ok(())
}
