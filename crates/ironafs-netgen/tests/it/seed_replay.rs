// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through the fuzz target's checks.
//! The seeds are in little-endian order, the order of every host that
//! replays them.

use std::fs;
use std::path::Path;

use ironafs_netgen::{Cause, Change, Loss, Move};

use super::decode_invariants::{INPUT_CAP, Outcome, check_input};

/// Reads a seed and checks its size, then replays it.
#[track_caller]
fn replay(name: &str, size: usize) -> Option<[Outcome; 4]> {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-netgen_received");
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), size, "{name}");
    check_input(&input)
}

fn causes(outcome: &Outcome) -> Vec<Cause> {
    outcome
        .told
        .iter()
        .filter_map(|change| match change {
            Move::To(_, cause) => Some(*cause),
            Move::Stopped => None,
        })
        .collect()
}

#[test]
fn replay_of_the_changes_moves_an_idle_source_once_each() {
    let [idle, barrier, links, addresses] = replay("changes", 172).unwrap();
    let changes = [
        Cause::Changed(Change::Link),
        Cause::Changed(Change::Address),
        Cause::Changed(Change::Address),
        Cause::Changed(Change::Route),
        Cause::Changed(Change::Rule),
    ];
    assert_eq!(causes(&idle), changes);
    assert_eq!(idle.readable, Some(6));
    assert_eq!(causes(&barrier), changes);
    assert!(barrier.waiting && links.waiting && addresses.waiting);
}

#[test]
fn replay_of_the_acknowledgement_publishes_only_at_the_barrier() {
    let [idle, barrier, links, addresses] = replay("barrier-acknowledged", 36).unwrap();
    assert_eq!(causes(&barrier), [Cause::Snapshot]);
    assert_eq!(barrier.readable, Some(3));
    for other in [idle, links, addresses] {
        assert_eq!(causes(&other), []);
    }
}

#[test]
fn replay_of_the_answers_ends_the_dump_they_answer() {
    let [_, _, links, addresses] = replay("link-dump", 60).unwrap();
    assert!(!links.waiting && addresses.waiting);
    let [_, _, links, addresses] = replay("address-dump", 52).unwrap();
    assert!(links.waiting && !addresses.waiting);
    let [_, _, links, _] = replay("link-dump-interrupted", 60).unwrap();
    assert_eq!(causes(&links), [Cause::Lost(Loss::Interrupted)]);
}

#[test]
fn replay_of_an_attribute_past_its_message_is_a_loss_everywhere() {
    for outcome in replay("attribute-past-message", 40).unwrap() {
        assert_eq!(causes(&outcome), [Cause::Lost(Loss::Malformed)]);
    }
}

#[test]
fn replay_at_the_cap_is_read_and_over_it_is_skipped() {
    let [idle, ..] = replay("route-at-cap", INPUT_CAP).unwrap();
    assert_eq!(causes(&idle), [Cause::Changed(Change::Route)]);
    assert_eq!(replay("route-over-cap", INPUT_CAP + 1), None);
}
