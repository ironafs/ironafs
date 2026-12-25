// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through the two fuzz targets' checks,
//! each with its exact result.

use std::fs;
use std::mem::discriminant;
use std::path::Path;

use super::{revents, sender};
use crate::route::{Ready, RouteError};

/// Every seed of `target`, by name, with what `check` returned for it.
#[track_caller]
fn replay<T>(target: &str, check: fn(&[u8]) -> T) -> Vec<(String, T)> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/seeds")
        .join(target);
    let mut seeds: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let input = fs::read(entry.path()).unwrap();
            (entry.file_name().into_string().unwrap(), check(&input))
        })
        .collect();
    seeds.sort_by(|(one, _), (other, _)| one.cmp(other));
    seeds
}

#[test]
fn replay_every_seed_of_the_wait_s_validator() {
    let ready = Ready::default();
    let expected = [
        (
            "both-ready",
            Ok(Ready {
                readable: true,
                woken: true,
                ..ready
            }),
        ),
        ("count-disagrees", Err((2, 1, 0))),
        (
            "error-and-hangup",
            Ok(Ready {
                error: true,
                hangup: true,
                ..ready
            }),
        ),
        ("error-on-wake", Err((1, 0, 8))),
        ("invalid-on-socket", Err((1, 32, 0))),
        ("invalid-on-wake", Err((1, 0, 32))),
        ("nothing-reported", Err((1, 0, 0))),
        // Bits 3 to 6: the readable bit is 8.
        (
            "picked-bits",
            Ok(Ready {
                readable: true,
                ..ready
            }),
        ),
        (
            "readable",
            Ok(Ready {
                readable: true,
                ..ready
            }),
        ),
        ("unnamed-bit", Err((1, 4, 0))),
        (
            "woken",
            Ok(Ready {
                woken: true,
                ..ready
            }),
        ),
    ]
    .map(|(name, outcome)| (name.to_owned(), outcome));
    assert_eq!(replay("ironafs-os_revents", revents::check_input), expected);
}

#[test]
fn replay_every_seed_of_the_sender_check() {
    let no_sender = Err(discriminant(&RouteError::BadSender));
    let truncated = Err(discriminant(&RouteError::Truncated));
    let expected = [
        ("empty", Err(discriminant(&RouteError::Empty))),
        ("kernel", Ok(100)),
        ("long-address", no_sender),
        ("longer-than-buffer", truncated),
        ("other-port", Err(discriminant(&RouteError::NotKernel(0)))),
        ("picked-rules", Ok(100)),
        ("short-address", no_sender),
        ("truncated", truncated),
        ("wrong-family", no_sender),
    ]
    .map(|(name, outcome)| (name.to_owned(), outcome));
    assert_eq!(replay("ironafs-os_sender", sender::check_input), expected);
}
