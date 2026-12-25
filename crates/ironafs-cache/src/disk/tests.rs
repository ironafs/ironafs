// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `Disk` error's text is a fixed vocabulary, never a host's message
//! (seams and scheduling specification, 5.6, point 11 (c)), and every plan
//! at the root ends in the sync that covers it (5.5, point 6).

use alloc::string::ToString;
use alloc::vec;

use super::{DiskError, DiskOp, RootPlan, RootStep};
use crate::{RootFamily, RootRecord, RootReplace, RootTemp};

// Generate the sweep and the exhaustive match from the same rows.
macro_rules! table {
    (errors { $($error:ident => $message:literal,)* }
     operations { $($op:ident => $io_message:literal,)* }) => {
        const OPS: &[DiskOp] = &[$(DiskOp::$op),*];
        const ALL: &[DiskError] = &[
            $(DiskError::$error,)*
            $(DiskError::Io { op: DiskOp::$op },)*
        ];

        fn expected_message(error: DiskError) -> &'static str {
            match error {
                $(DiskError::$error => $message,)*
                $(DiskError::Io { op: DiskOp::$op } => $io_message,)*
            }
        }
    };
}

table! {
    errors {
        NotFound => "not found",
        Exists => "already exists",
        NoSpace => "no space left",
        TooLarge => "too large",
        IsLink => "a path component is a link",
        IsDir => "is a directory",
        NotEmpty => "directory not empty",
    }
    operations {
        Read => "read failed",
        Create => "create failed",
        Write => "write failed",
        Sync => "sync failed",
        CreateDir => "create-dir failed",
        Rename => "rename failed",
        SyncDir => "sync-dir failed",
        Remove => "remove failed",
        RemoveDir => "remove-dir failed",
        List => "list failed",
        Space => "space failed",
    }
}

#[test]
fn disk_error_messages_are_fixed() {
    for &error in ALL {
        assert_eq!(error.to_string(), expected_message(error), "{error:?}");
    }
}

#[test]
fn disk_error_messages_are_lowercase_without_a_trailing_period() {
    for error in ALL {
        let message = error.to_string();
        assert!(!message.is_empty(), "{error:?}");
        assert_eq!(message, message.to_lowercase(), "{error:?}");
        assert!(!message.ends_with('.'), "{error:?}");
    }
}

#[test]
fn disk_error_messages_are_distinct() {
    for (index, error) in ALL.iter().enumerate() {
        for other in ALL.iter().skip(index + 1) {
            assert_ne!(error.to_string(), other.to_string(), "{error:?} {other:?}");
        }
    }
}

#[test]
fn disk_op_names_are_distinct() {
    let mut names: alloc::vec::Vec<&str> = OPS.iter().map(|op| op.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), OPS.len());
}

#[test]
fn durable_replace_creates_renames_and_syncs_in_that_order() {
    let replace = RootReplace::new(RootRecord::GenerationEvidenceB, [7; 16], 3);
    let plan = RootPlan::durable_replace(replace, vec![1, 2, 3]);
    assert_eq!(
        plan.steps(),
        [
            RootStep::Create {
                temp: RootTemp::new(RootFamily::Generation, [7; 16], 3),
                bytes: vec![1, 2, 3],
            },
            RootStep::Rename(replace),
            RootStep::Sync,
        ]
    );
}

#[test]
fn durable_remove_syncs_the_root_in_the_same_plan() {
    let temp = RootTemp::new(RootFamily::Generation, [7; 16], 3);
    assert_eq!(
        RootPlan::durable_remove(temp).steps(),
        [RootStep::Remove(temp), RootStep::Sync]
    );
}
