// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `Disk` error's text is a fixed vocabulary, never a host's message
//! (seams and scheduling specification, 5.6, point 11 (c)), and which
//! plans are the root writer's (5.5, point 6).

use alloc::string::ToString;
use alloc::vec;

use super::{DiskError, DiskOp, Durability, Plan, PlanStep};
use crate::{RootFamily, RootRecord, RootReplace, RootTemp, StoreDir, StoreName, StorePath};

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

fn temp() -> RootTemp {
    RootTemp::new(RootFamily::Generation, [7; 16], 3)
}

fn replace() -> RootReplace {
    RootReplace::new(RootRecord::GenerationEvidenceB, [7; 16], 3)
}

#[test]
fn durable_root_replace_creates_renames_and_syncs_in_that_order() {
    let plan = Plan::durable_root_replace(replace(), vec![1, 2, 3]);
    assert_eq!(
        plan.steps,
        [
            PlanStep::CreateRoot {
                temp: temp(),
                bytes: vec![1, 2, 3],
            },
            PlanStep::RenameRoot(replace()),
            PlanStep::SyncRoot,
        ]
    );
    assert!(plan.is_at_root());
}

#[test]
fn durable_root_remove_syncs_the_root_in_the_same_plan() {
    let plan = Plan::durable_root_remove(temp());
    assert_eq!(
        plan.steps,
        [PlanStep::RemoveRoot(temp()), PlanStep::SyncRoot]
    );
}

#[test]
fn durable_create_dir_syncs_the_parent_in_the_same_plan() {
    let top = StoreDir::parse("clean").unwrap();
    let below = StoreDir::parse("clean/0f3a").unwrap();
    let deeper = StoreDir::parse("clean/0f3a/tmp").unwrap();
    assert_eq!(
        Plan::durable_create_dir(top.clone()).steps,
        [PlanStep::CreateDir(top.clone()), PlanStep::SyncRoot]
    );
    assert_eq!(
        Plan::durable_create_dir(below.clone()).steps,
        [PlanStep::CreateDir(below.clone()), PlanStep::SyncDir(top)]
    );
    assert_eq!(
        Plan::durable_create_dir(deeper.clone()).steps,
        [PlanStep::CreateDir(deeper), PlanStep::SyncDir(below)]
    );
}

#[test]
fn step_is_at_root_for_each_root_call_and_each_directory_in_the_root() {
    let top = StoreDir::parse("clean").unwrap();
    for step in [
        PlanStep::CreateRoot {
            temp: temp(),
            bytes: vec![],
        },
        PlanStep::RenameRoot(replace()),
        PlanStep::SyncRoot,
        PlanStep::RemoveRoot(temp()),
        PlanStep::CreateDir(top.clone()),
        PlanStep::RemoveDir(top),
    ] {
        assert!(step.is_at_root(), "{step:?}");
    }
}

#[test]
fn step_below_the_root_is_not_at_root() {
    let top = StoreDir::parse("clean").unwrap();
    let below = StoreDir::parse("clean/0f3a").unwrap();
    let name = StoreName::new("chunk").unwrap();
    let path = StorePath::new(top.clone(), name.clone());
    let steps = vec![
        PlanStep::Create {
            path: path.clone(),
            bytes: vec![],
            durability: Durability::Synced,
        },
        PlanStep::Rename {
            dir: top.clone(),
            from: name.clone(),
            to: name,
        },
        // The sync of a directory in the root covers changes inside that
        // directory, none in the root.
        PlanStep::SyncDir(top),
        PlanStep::Remove(path),
        PlanStep::CreateDir(below.clone()),
        PlanStep::RemoveDir(below),
    ];
    for step in &steps {
        assert!(!step.is_at_root(), "{step:?}");
    }
    assert!(!Plan { steps }.is_at_root());
    assert!(!Plan::default().is_at_root());
}

#[test]
fn plan_is_at_root_when_one_step_is() {
    let top = StoreDir::parse("clean").unwrap();
    let plan = Plan {
        steps: vec![PlanStep::SyncDir(top.clone()), PlanStep::CreateDir(top)],
    };
    assert!(plan.is_at_root());
}
