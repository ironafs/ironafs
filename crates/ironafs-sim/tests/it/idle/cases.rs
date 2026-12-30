// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Contract cases and bounded script replay.

use super::{
    Event, MS, ResultCode,
    owner::{Owner, Work},
    wire,
};

mod lifecycle;
mod packets;
mod turn;

const SEED: u64 = 66;
pub(super) fn case() {
    eprintln!("idle simulator seed {SEED}");
}

fn start(seed: u64) -> Owner {
    let mut owner = Owner::new(seed);
    owner.turn();
    owner
}

#[track_caller]
fn handed(owner: &mut Owner) {
    owner.begin(Work::Read, false);
    owner.turn();
    assert!(owner.events.contains(&Event::Handed(owner.request_id())));
}

#[track_caller]
fn stage(owner: &mut Owner) {
    owner.wire.reply();
    owner.turn();
    assert!(owner.staged().is_some(), "{:?}", owner.events);
}

fn staged() -> Owner {
    let mut owner = start(SEED);
    handed(&mut owner);
    stage(&mut owner);
    owner
}

#[track_caller]
fn eligible() -> Owner {
    let mut owner = staged();
    expect_claim(&mut owner, ResultCode::Value(0));
    owner
}

#[track_caller]
fn expect_claim(owner: &mut Owner, result: ResultCode) {
    let id = owner.request_id();
    owner.claim();
    assert_eq!(owner.wire.verdict(), Ok(vec![]), "independent checker");
    expect_write(owner, id, result);
}

#[track_caller]
fn expect_write(owner: &Owner, id: u64, result: ResultCode) {
    assert_eq!(
        owner.events.last(),
        Some(&Event::Write(id, result)),
        "{:?}",
        owner.events
    );
}

fn waits(events: &[Event]) -> impl Iterator<Item = Event> + '_ {
    events
        .iter()
        .copied()
        .filter(|event| matches!(event, Event::Wait(..)))
}

fn replies(events: &[Event]) -> Vec<(usize, bool)> {
    events
        .iter()
        .filter_map(|event| match *event {
            Event::ReplyAttempt(len, accepted) => Some((len, accepted)),
            _ => None,
        })
        .collect()
}

#[track_caller]
fn position(events: &[Event], event: Event) -> usize {
    events
        .iter()
        .position(|seen| *seen == event)
        .unwrap_or_else(|| panic!("{event:?} missing in {events:?}"))
}
