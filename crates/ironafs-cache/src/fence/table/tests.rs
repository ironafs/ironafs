// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use alloc::rc::Rc;
use core::cell::Cell;
use core::sync::atomic::{AtomicU64, Ordering};

use ironafs_vfs::{ContextId, CredentialGeneration};

use super::{FenceError, FenceLimits, FenceTable, MAX_FENCE_BYTES, MIN_FENCE_BYTES, SLOT_BYTES};
use crate::fence::{
    ClockWatch, FenceTuple, PauseGeneration, Server, Stamp, Suspicion, VolumeEpoch,
};
use crate::identity::fixture::{CELL, context, file};
use crate::{CellIndex, ContextKey, FileId, Uniquifier, VolumeId};

/// A clock watch that reports each move the test makes, once.
#[derive(Debug)]
struct Watch(Rc<Cell<u32>>);

impl ClockWatch for Watch {
    fn moved(&mut self) -> bool {
        self.0.replace(0) > 0
    }
}

/// A pause generation no test raises.
static IDLE: AtomicU64 = AtomicU64::new(0);

/// A pause generation of 1.
static PAUSED: AtomicU64 = AtomicU64::new(1);

const SERVER: Server<'static> = Server {
    suspect_epoch: Stamp(1),
    pause: &IDLE,
};

/// [`SERVER`] after an advance.
const ADVANCED: Server<'static> = Server {
    suspect_epoch: Stamp(2),
    ..SERVER
};

/// [`SERVER`] after a pause of its socket.
const PAUSED_SERVER: Server<'static> = Server {
    pause: &PAUSED,
    ..SERVER
};

const ROOMY: usize = 64 * MIN_FENCE_BYTES;

const V1: VolumeId = VolumeId(1);
const V2: VolumeId = VolumeId(2);

fn table(bytes: usize) -> (FenceTable<Watch>, Rc<Cell<u32>>) {
    let moves = Rc::new(Cell::new(0));
    let table = FenceTable::new(FenceLimits { bytes }, Watch(Rc::clone(&moves))).unwrap();
    (table, moves)
}

fn only(change: impl FnOnce(&mut Suspicion)) -> Suspicion {
    let mut suspicion = Suspicion::default();
    change(&mut suspicion);
    suspicion
}

fn check(
    table: &mut FenceTable<Watch>,
    ctx: u64,
    target: FileId,
    recorded: &FenceTuple,
) -> Suspicion {
    table.check(context(ctx), target, SERVER, recorded)
}

/// The epoch the incarnation code writes for `ctx`'s view of `volume` in
/// these tests.
fn epoch_of(ctx: u64, volume: VolumeId) -> u64 {
    ctx * 1_000 + u64::from(volume.0)
}

/// Writes `ctx`'s epoch for `volume`, as an observation of its own does.
fn write(table: &mut FenceTable<Watch>, ctx: u64, volume: VolumeId, epoch: u64) {
    table
        .set_volume_epoch(context(ctx), CELL, volume, VolumeEpoch(epoch))
        .unwrap();
}

/// Records a tuple, after writing the context's epoch for the volume, as
/// the incarnation code does when it first sees the volume.
fn record(table: &mut FenceTable<Watch>, ctx: u64, target: FileId) -> FenceTuple {
    write(table, ctx, target.volume, epoch_of(ctx, target.volume));
    record_bare(table, ctx, target)
}

/// Records a tuple without writing an epoch.
fn record_bare(table: &mut FenceTable<Watch>, ctx: u64, target: FileId) -> FenceTuple {
    table.record(context(ctx), target, SERVER).unwrap()
}

#[test]
fn record_keeps_value_until_a_break() {
    let (mut table, _) = table(ROOMY);
    let ticket = record(&mut table, 1, file(V1, 1));
    let again = record(&mut table, 1, file(V1, 1));
    assert_eq!(ticket, again);
    assert!(check(&mut table, 1, file(V1, 1), &ticket).is_clear());
}

#[test]
fn break_file_fences_every_context_holding_it() {
    let (mut table, _) = table(ROOMY);
    let first = record(&mut table, 1, file(V1, 1));
    let second = record(&mut table, 2, file(V1, 1));
    assert_eq!(table.break_file(&file(V1, 1)), 2);
    let object = only(|s| s.object = true);
    assert_eq!(check(&mut table, 1, file(V1, 1), &first), object);
    assert_eq!(check(&mut table, 2, file(V1, 1), &second), object);
}

#[test]
fn break_file_leaves_other_files() {
    let (mut table, _) = table(ROOMY);
    let broken = file(V1, 1);
    let others = [
        file(V1, 2),
        file(V2, 1),
        FileId {
            cell: CellIndex(2),
            ..broken
        },
        FileId {
            uniquifier: Uniquifier(2),
            ..broken
        },
    ];
    let tickets = others.map(|other| record_bare(&mut table, 1, other));
    record_bare(&mut table, 1, broken);
    assert_eq!(table.break_file(&broken), 1);
    for (other, ticket) in others.iter().zip(&tickets) {
        assert!(!check(&mut table, 1, *other, ticket).object, "{other:?}");
    }
}

#[test]
fn break_volume_fences_every_file_of_it_in_every_context() {
    let (mut table, _) = table(ROOMY);
    let a = record(&mut table, 1, file(V1, 1));
    let b = record(&mut table, 2, file(V1, 2));
    let other = record(&mut table, 1, file(V2, 1));
    assert_eq!(table.break_volume(CELL, V1), 2);
    let volume = only(|s| s.volume = true);
    assert_eq!(check(&mut table, 1, file(V1, 1), &a), volume);
    assert_eq!(check(&mut table, 2, file(V1, 2), &b), volume);
    assert!(check(&mut table, 1, file(V2, 1), &other).is_clear());
    // The same volume id in another cell is another volume.
    assert_eq!(table.break_volume(CellIndex(9), V2), 0);
    assert!(check(&mut table, 1, file(V2, 1), &other).is_clear());
}

#[test]
fn break_unknown_file_changes_nothing() {
    let (mut table, _) = table(ROOMY);
    let ticket = record(&mut table, 1, file(V1, 1));
    assert_eq!(table.break_file(&file(V1, 9)), 0);
    assert_eq!(table.break_volume(CELL, VolumeId(9)), 0);
    assert_eq!((table.objects(), table.volumes()), (1, 1));
    assert!(check(&mut table, 1, file(V1, 1), &ticket).is_clear());
}

#[test]
fn break_raises_a_fresh_value_each_time() {
    let (mut table, _) = table(ROOMY);
    record(&mut table, 1, file(V1, 1));
    table.break_file(&file(V1, 1));
    let between = record(&mut table, 1, file(V1, 1));
    table.break_file(&file(V1, 1));
    assert_eq!(
        check(&mut table, 1, file(V1, 1), &between),
        only(|s| s.object = true)
    );
}

#[test]
fn check_after_eviction_fails_object() {
    let (mut table, _) = table(MIN_FENCE_BYTES);
    let evicted = record(&mut table, 1, file(V1, 1));
    record(&mut table, 1, file(V1, 2));
    assert_eq!((table.objects(), table.volumes()), (1, 1));
    assert!(!table.holds_object(context(1), file(V1, 1)));
    let object = only(|s| s.object = true);
    assert_eq!(check(&mut table, 1, file(V1, 1), &evicted), object);
    // Made again, the record takes a value no earlier record held.
    record(&mut table, 1, file(V1, 1));
    assert_eq!(check(&mut table, 1, file(V1, 1), &evicted), object);
}

#[test]
fn eviction_takes_the_oldest_value_and_never_a_record_in_use() {
    let (mut table, _) = table(3 * SLOT_BYTES);
    let old = record(&mut table, 1, file(V1, 1));
    let young = record(&mut table, 1, file(V1, 2));
    // A break gives file 1 a newer value than file 2's.
    table.break_file(&file(V1, 1));
    let renewed = record(&mut table, 1, file(V1, 1));
    // The volume record is the oldest, but this recording uses it.
    record(&mut table, 1, file(V1, 3));
    assert!(table.holds_volume(context(1), CELL, V1));
    assert!(!table.holds_object(context(1), file(V1, 2)));
    assert_eq!(
        check(&mut table, 1, file(V1, 2), &young),
        only(|s| s.object = true)
    );
    assert!(check(&mut table, 1, file(V1, 1), &renewed).is_clear());
    assert_eq!(
        check(&mut table, 1, file(V1, 1), &old),
        only(|s| s.object = true)
    );
}

#[test]
fn records_stay_within_the_byte_budget() {
    let budget = 3 * MIN_FENCE_BYTES;
    let (mut table, _) = table(budget);
    // What the table reserved at the start is what it holds throughout.
    let reserved = table.bytes();
    let capacities = (
        table.records.capacity(),
        table.objects.capacity(),
        table.volumes.capacity(),
    );
    assert_eq!(table.capacity(), budget / SLOT_BYTES);
    for ctx in 1..=4 {
        for volume in 1..=4 {
            for vnode in 1..=4 {
                record(&mut table, ctx, file(VolumeId(volume), vnode));
                assert!(table.bytes() <= budget);
                assert_eq!(table.bytes(), reserved);
                assert!(table.objects() + table.volumes() <= table.capacity());
                assert_eq!(
                    (
                        table.records.capacity(),
                        table.objects.capacity(),
                        table.volumes.capacity()
                    ),
                    capacities
                );
            }
        }
    }
    assert!(table.objects() >= 1 && table.volumes() >= 1);
}

#[test]
fn record_within_budget_evicts_nothing() {
    let (mut table, _) = table(2 * MIN_FENCE_BYTES);
    let a = record(&mut table, 1, file(V1, 1));
    let b = record(&mut table, 2, file(V1, 1));
    assert_eq!((table.objects(), table.volumes()), (2, 2));
    assert!(check(&mut table, 1, file(V1, 1), &a).is_clear());
    assert!(check(&mut table, 2, file(V1, 1), &b).is_clear());
}

#[test]
fn volume_records_are_evicted_too() {
    let (mut table, _) = table(MIN_FENCE_BYTES);
    let first = record(&mut table, 1, file(V1, 1));
    record(&mut table, 1, file(V2, 1));
    assert_eq!((table.objects(), table.volumes()), (1, 1));
    assert_eq!(
        check(&mut table, 1, file(V1, 1), &first),
        only(|s| {
            s.object = true;
            s.volume = true;
            s.volume_epoch = true;
        })
    );
}

#[test]
fn exhausted_table_fails_every_check_and_refuses_records() {
    let (mut table, _) = table(ROOMY);
    let ticket = record(&mut table, 1, file(V1, 1));
    table.next = Some(u64::MAX);
    // The last value is taken; the next raise finds none.
    assert_eq!(table.break_file(&file(V1, 1)), 1);
    assert!(!table.is_exhausted());
    let last = record(&mut table, 1, file(V1, 1));
    assert_eq!(table.break_volume(CELL, V1), 1);
    assert!(table.is_exhausted());
    let both = only(|s| {
        s.object = true;
        s.volume = true;
    });
    assert_eq!(check(&mut table, 1, file(V1, 1), &last), both);
    assert_eq!(check(&mut table, 1, file(V1, 1), &ticket), both);
    assert_eq!(
        table.record(context(1), file(V1, 1), SERVER),
        Err(FenceError::Exhausted)
    );
    assert_eq!(
        table.record(context(3), file(VolumeId(5), 5), SERVER),
        Err(FenceError::Exhausted)
    );
}

#[test]
fn record_refused_changes_nothing_but_the_latch() {
    let (mut table, _) = table(MIN_FENCE_BYTES);
    let held = record(&mut table, 1, file(V1, 1));
    // One value left; a recording in a new volume needs two, and would
    // evict both records held.
    table.next = Some(u64::MAX);
    let bytes = table.bytes();
    assert_eq!(
        table.record(context(2), file(V2, 1), SERVER),
        Err(FenceError::Exhausted)
    );
    assert_eq!(
        (table.objects(), table.volumes(), table.bytes()),
        (1, 1, bytes)
    );
    assert!(table.holds_object(context(1), file(V1, 1)));
    assert!(table.holds_volume(context(1), CELL, V1));
    assert_eq!(table.next, Some(u64::MAX));
    // The latch fails every check.
    assert!(table.is_exhausted());
    assert!(!check(&mut table, 1, file(V1, 1), &held).is_clear());
}

#[test]
fn record_refuses_when_the_resume_generation_is_exhausted() {
    let (mut table, moves) = table(ROOMY);
    let ticket = record(&mut table, 1, file(V1, 1));
    table.resume = Some(u64::MAX);
    moves.set(1);
    assert_eq!(
        table.record(context(2), file(V2, 1), SERVER),
        Err(FenceError::Exhausted)
    );
    assert!(table.is_exhausted());
    assert_eq!((table.objects(), table.volumes()), (1, 1));
    assert_eq!(
        check(&mut table, 1, file(V1, 1), &ticket),
        only(|s| s.resume = true)
    );
}

#[test]
fn check_compares_the_server_values() {
    let (mut table, _) = table(ROOMY);
    let ticket = record(&mut table, 1, file(V1, 1));
    assert_eq!(
        table.check(context(1), file(V1, 1), ADVANCED, &ticket),
        only(|s| s.suspect_epoch = true)
    );
    assert_eq!(
        table.check(context(1), file(V1, 1), PAUSED_SERVER, &ticket),
        only(|s| s.pause = true)
    );
}

#[test]
fn check_raises_the_resume_generation_once_per_move() {
    let (mut table, moves) = table(ROOMY);
    let ticket = record(&mut table, 1, file(V1, 1));
    moves.set(3);
    assert_eq!(
        check(&mut table, 1, file(V1, 1), &ticket),
        only(|s| s.resume = true)
    );
    let after = record(&mut table, 1, file(V1, 1));
    assert!(check(&mut table, 1, file(V1, 1), &after).is_clear());
    assert_eq!(after.server.resume, Stamp(ticket.server.resume.get() + 1));
}

#[test]
fn record_consults_the_clocks_first() {
    let (mut table, moves) = table(ROOMY);
    let before = record(&mut table, 1, file(V1, 1));
    moves.set(1);
    let after = record(&mut table, 1, file(V1, 2));
    assert!(check(&mut table, 1, file(V1, 2), &after).is_clear());
    assert_eq!(
        check(&mut table, 1, file(V1, 1), &before),
        only(|s| s.resume = true)
    );
}

#[test]
fn check_of_another_context_never_matches() {
    let (mut table, _) = table(ROOMY);
    let ticket = record(&mut table, 1, file(V1, 1));
    record(&mut table, 2, file(V1, 1));
    assert!(!check(&mut table, 2, file(V1, 1), &ticket).is_clear());
    assert!(!check(&mut table, 3, file(V1, 1), &ticket).is_clear());
}

#[test]
fn a_changed_volume_epoch_fails_tuples_recorded_under_the_old_one() {
    let (mut table, _) = table(ROOMY);
    write(&mut table, 1, V1, 10);
    let ticket = record_bare(&mut table, 1, file(V1, 1));
    assert_eq!(ticket.volume_epoch, Some(VolumeEpoch(10)));
    assert!(check(&mut table, 1, file(V1, 1), &ticket).is_clear());
    write(&mut table, 1, V1, 11);
    assert_eq!(
        check(&mut table, 1, file(V1, 1), &ticket),
        only(|s| s.volume_epoch = true)
    );
    // Another context's epoch is its own.
    write(&mut table, 2, V1, 12);
    let fresh = record_bare(&mut table, 1, file(V1, 1));
    assert!(check(&mut table, 1, file(V1, 1), &fresh).is_clear());
}

#[test]
fn a_volume_epoch_evicted_fails_tuples_recorded_under_it() {
    let (mut table, _) = table(MIN_FENCE_BYTES);
    write(&mut table, 1, V1, 10);
    let ticket = record_bare(&mut table, 1, file(V1, 1));
    record_bare(&mut table, 1, file(V2, 1));
    assert!(!table.holds_volume(context(1), CELL, V1));
    // Made again, with the same epoch written back: the counter still
    // fails the old tuple.
    record_bare(&mut table, 1, file(V1, 1));
    write(&mut table, 1, V1, 10);
    assert_eq!(
        check(&mut table, 1, file(V1, 1), &ticket),
        only(|s| {
            s.object = true;
            s.volume = true;
        })
    );
}

#[test]
fn a_tuple_recorded_with_no_epoch_never_passes_the_check() {
    // The epoch is written after the call was sent: by another observation
    // and then by the reply's own, which replaces it or confirms it; or by
    // the reply's own alone.
    for writes in [&[10, 11][..], &[10, 10], &[10]] {
        let (mut table, _) = table(ROOMY);
        let ticket = record_bare(&mut table, 1, file(V1, 1));
        assert_eq!(ticket.volume_epoch(), None);
        let unset = only(|s| s.volume_epoch = true);
        assert_eq!(check(&mut table, 1, file(V1, 1), &ticket), unset);
        for &epoch in writes {
            write(&mut table, 1, V1, epoch);
            assert_eq!(check(&mut table, 1, file(V1, 1), &ticket), unset);
        }
        // The write stands, and the retry records it.
        let retry = record_bare(&mut table, 1, file(V1, 1));
        let last = writes.last().map(|&epoch| VolumeEpoch(epoch));
        assert_eq!(retry.volume_epoch(), last);
        assert!(check(&mut table, 1, file(V1, 1), &retry).is_clear());
    }
}

#[test]
fn a_copy_written_back_is_recorded_and_fails_no_other_tuple() {
    let (mut table, _) = table(4 * SLOT_BYTES);
    write(&mut table, 1, V1, 10);
    // Written again while it is held: the same epoch changes nothing.
    let held = record_bare(&mut table, 1, file(V1, 1));
    write(&mut table, 1, V1, 10);
    assert!(check(&mut table, 1, file(V1, 1), &held).is_clear());
    // Evicted, then written back before the next call is recorded.
    record_bare(&mut table, 1, file(V2, 1));
    let other = record(&mut table, 1, file(V2, 2));
    assert!(!table.holds_volume(context(1), CELL, V1));
    write(&mut table, 1, V1, 10);
    let next = record_bare(&mut table, 1, file(V1, 1));
    assert!(check(&mut table, 1, file(V1, 1), &next).is_clear());
    assert!(check(&mut table, 1, file(V2, 2), &other).is_clear());
}

#[test]
fn a_never_cached_reply_is_fenced_on_every_value() {
    let (mut table, moves) = table(ROOMY);
    let target = file(V1, 1);
    let uncached = |table: &mut FenceTable<Watch>, server, recorded| {
        table.check_uncached(context(1), target, server, recorded)
    };
    // No copy, as for an anonymous read and an unrecorded volume.
    let bare = record_bare(&mut table, 1, target);
    assert!(!check(&mut table, 1, target, &bare).is_clear());
    assert!(uncached(&mut table, SERVER, &bare));
    // A first epoch fails it, and so does another one.
    write(&mut table, 1, V1, 76);
    assert!(!uncached(&mut table, SERVER, &bare));
    let ticket = record_bare(&mut table, 1, target);
    assert!(uncached(&mut table, SERVER, &ticket));
    write(&mut table, 1, V1, 77);
    assert!(!uncached(&mut table, SERVER, &ticket));
    // So does each of the other five values.
    let ticket = record_bare(&mut table, 1, target);
    assert!(uncached(&mut table, SERVER, &ticket));
    assert!(!uncached(&mut table, ADVANCED, &ticket));
    assert!(!uncached(&mut table, PAUSED_SERVER, &ticket));
    table.break_file(&target);
    assert!(!uncached(&mut table, SERVER, &ticket));
    let ticket = record_bare(&mut table, 1, target);
    table.break_volume(CELL, V1);
    assert!(!uncached(&mut table, SERVER, &ticket));
    let ticket = record_bare(&mut table, 1, target);
    moves.set(1);
    assert!(!uncached(&mut table, SERVER, &ticket));
}

#[test]
fn a_volume_record_removed_fails_every_tuple_recorded_under_it_for_good() {
    let (mut table, _) = table(ROOMY);
    let target = file(V1, 1);
    let bare = record_bare(&mut table, 1, target);
    write(&mut table, 1, V1, 10);
    let ticket = record_bare(&mut table, 1, target);
    write(&mut table, 2, V1, 20);
    let others = record_bare(&mut table, 2, target);
    assert!(table.remove_volume(context(1), CELL, V1));
    assert!(!table.holds_volume(context(1), CELL, V1));
    assert!(!table.remove_volume(context(1), CELL, V1));
    // Now, with a record made again without an epoch, and with the same
    // epoch written back: neither comes to pass, kept or not.
    for step in 0..3 {
        match step {
            0 => {}
            1 => assert_eq!(record_bare(&mut table, 1, target).volume_epoch(), None),
            _ => write(&mut table, 1, V1, 10),
        }
        for old in [&bare, &ticket] {
            assert!(check(&mut table, 1, target, old).volume, "step {step}");
            assert!(!table.check_uncached(context(1), target, SERVER, old));
        }
    }
    // Another context's record of the volume is its own.
    assert!(check(&mut table, 2, target, &others).is_clear());
}

#[test]
fn the_last_counter_value_is_given_out() {
    // One record is needed, then an epoch's, then two.
    for (needed, next) in [(1, u64::MAX), (0, u64::MAX), (2, u64::MAX - 1)] {
        let (mut table, _) = table(ROOMY);
        if needed == 1 {
            record_bare(&mut table, 1, file(V1, 1));
        }
        table.next = Some(next);
        let ticket = if needed == 0 {
            write(&mut table, 1, V1, 10);
            None
        } else {
            Some(record_bare(&mut table, 1, file(V1, 2)))
        };
        assert_eq!(table.next, None);
        assert!(!table.is_exhausted());
        if let Some(ticket) = ticket {
            assert!(table.check_uncached(context(1), file(V1, 2), SERVER, &ticket));
        }
        // One value fewer is not enough.
        let refused = table.record(context(3), file(V2, 1), SERVER);
        assert_eq!(refused, Err(FenceError::Exhausted));
    }
    let (mut table, _) = table(ROOMY);
    table.next = Some(u64::MAX);
    let refused = table.record(context(1), file(V1, 1), SERVER);
    assert_eq!(refused, Err(FenceError::Exhausted));
}

#[test]
fn a_break_reaches_the_least_context_key() {
    let (mut table, _) = table(ROOMY);
    let least = ContextKey {
        id: ContextId(0),
        generation: CredentialGeneration(0),
    };
    let record = |table: &mut FenceTable<Watch>| table.record(least, file(V1, 1), SERVER).unwrap();
    table
        .set_volume_epoch(least, CELL, V1, VolumeEpoch(10))
        .unwrap();
    let ticket = record(&mut table);
    assert_eq!(table.break_file(&file(V1, 1)), 1);
    let broken = table.check(least, file(V1, 1), SERVER, &ticket);
    assert_eq!(broken, only(|s| s.object = true));
    let ticket = record(&mut table);
    assert_eq!(table.break_volume(CELL, V1), 1);
    let broken = table.check(least, file(V1, 1), SERVER, &ticket);
    assert_eq!(broken, only(|s| s.volume = true));
}

#[test]
fn a_keepalive_without_a_resume_generation_or_a_suspect_epoch_fails() {
    let (mut table, _) = table(ROOMY);
    let ticket = table.record_server(SERVER).unwrap();
    let exhausted = Server {
        suspect_epoch: Stamp::NONE,
        ..SERVER
    };
    assert!(!table.check_server(exhausted, &ticket));
    assert!(table.check_server(SERVER, &ticket));
    table.resume = None;
    assert!(!table.check_server(SERVER, &ticket));
    assert_eq!(table.record_server(SERVER), Err(FenceError::Exhausted));
}

#[test]
fn set_volume_epoch_refused_changes_nothing_but_the_latch() {
    let (mut table, _) = table(MIN_FENCE_BYTES);
    record_bare(&mut table, 1, file(V1, 1));
    table.next = None;
    // A present record's epoch needs no value; an absent record does.
    write(&mut table, 1, V1, 9);
    assert!(!table.is_exhausted());
    assert_eq!(
        table.set_volume_epoch(context(1), CELL, V2, VolumeEpoch(10)),
        Err(FenceError::Exhausted)
    );
    assert!(table.is_exhausted());
    assert!(table.holds_volume(context(1), CELL, V1));
    assert!(table.holds_object(context(1), file(V1, 1)));
    assert_eq!(table.volumes(), 1);
}

#[test]
fn an_exhausted_table_takes_no_epoch() {
    // Out of counter values, then out of resume generations.
    let exhaust: [fn(&mut FenceTable<Watch>); 2] =
        [|table| table.exhausted = true, |table| table.resume = None];
    for exhaust in exhaust {
        let (mut table, _) = table(MIN_FENCE_BYTES);
        record_bare(&mut table, 1, file(V1, 1));
        exhaust(&mut table);
        assert!(table.is_exhausted());
        for volume in [V1, V2] {
            assert_eq!(
                table.set_volume_epoch(context(1), CELL, volume, VolumeEpoch(10)),
                Err(FenceError::Exhausted)
            );
        }
        assert!(table.holds_volume(context(1), CELL, V1));
        assert!(table.holds_object(context(1), file(V1, 1)));
    }
}

#[test]
fn a_server_without_a_suspect_epoch_is_refused() {
    let (mut table, _) = table(MIN_FENCE_BYTES);
    let held = record(&mut table, 1, file(V1, 1));
    let next = table.next;
    let exhausted = Server {
        suspect_epoch: Stamp::NONE,
        ..SERVER
    };
    assert_eq!(
        table.record(context(1), file(V2, 1), exhausted),
        Err(FenceError::Exhausted)
    );
    assert_eq!(table.record_server(exhausted), Err(FenceError::Exhausted));
    // It evicted nothing, took no value and exhausted no other server.
    assert_eq!(table.next, next);
    assert!(!table.is_exhausted());
    assert!(check(&mut table, 1, file(V1, 1), &held).is_clear());
}

#[test]
fn a_keepalive_is_fenced_on_the_servers_three_values() {
    let (mut table, moves) = table(MIN_FENCE_BYTES);
    let held = record(&mut table, 1, file(V1, 1));
    let next = table.next;
    let ticket = table.record_server(SERVER).unwrap();
    // It makes and evicts no record, and no break fails it.
    assert!(check(&mut table, 1, file(V1, 1), &held).is_clear());
    assert_eq!(table.next, next);
    table.break_file(&file(V1, 1));
    table.break_volume(CELL, V1);
    assert!(table.check_server(SERVER, &ticket));
    assert!(!table.check_server(ADVANCED, &ticket));
    assert!(!table.check_server(PAUSED_SERVER, &ticket));
    // The check itself compares the clocks, and so does the recording.
    moves.set(1);
    assert!(!table.check_server(SERVER, &ticket));
    let ticket = table.record_server(SERVER).unwrap();
    moves.set(1);
    let after = table.record_server(SERVER).unwrap();
    assert!(!table.check_server(SERVER, &ticket));
    assert!(table.check_server(SERVER, &after));
    table.exhausted = true;
    assert!(!table.check_server(SERVER, &after));
    assert_eq!(table.record_server(SERVER), Err(FenceError::Exhausted));
}

#[test]
fn a_credential_change_fails_the_fence() {
    let (mut table, _) = table(ROOMY);
    let ticket = record(&mut table, 1, file(V1, 1));
    let renewed = ContextKey {
        generation: CredentialGeneration(2),
        ..context(1)
    };
    let fresh = table.record(renewed, file(V1, 1), SERVER).unwrap();
    // The new generation has records of its own, and no epoch yet.
    assert_eq!((table.objects(), table.volumes()), (2, 2));
    assert_eq!(fresh.volume_epoch(), None);
    assert_eq!(
        table.check(renewed, file(V1, 1), SERVER, &ticket),
        only(|s| {
            s.object = true;
            s.volume = true;
            s.volume_epoch = true;
        })
    );
}

#[test]
fn new_rejects_limits_out_of_range() {
    for bytes in [0, MIN_FENCE_BYTES - 1, MAX_FENCE_BYTES + 1] {
        let watch = Watch(Rc::new(Cell::new(0)));
        assert_eq!(
            FenceTable::new(FenceLimits { bytes }, watch).map(|_| ()),
            Err(FenceError::InvalidLimits)
        );
    }
    for bytes in [MIN_FENCE_BYTES, MAX_FENCE_BYTES] {
        let watch = Watch(Rc::new(Cell::new(0)));
        assert!(FenceTable::new(FenceLimits { bytes }, watch).is_ok());
    }
}

/// A clock watch whose read races the driver: while armed, the pause
/// generation rises during the clock comparison, which finds no move.
struct Racing {
    pause: Rc<AtomicU64>,
    armed: Rc<Cell<bool>>,
}

impl ClockWatch for Racing {
    fn moved(&mut self) -> bool {
        if self.armed.get() {
            self.pause.fetch_add(1, Ordering::SeqCst);
        }
        false
    }
}

#[test]
fn record_and_check_load_the_pause_generation_after_the_clocks() {
    let pause = Rc::new(AtomicU64::new(0));
    let armed = Rc::new(Cell::new(false));
    let watch = Racing {
        pause: Rc::clone(&pause),
        armed: Rc::clone(&armed),
    };
    let mut table = FenceTable::new(FenceLimits { bytes: ROOMY }, watch).unwrap();
    let server = Server {
        suspect_epoch: Stamp(1),
        pause: &pause,
    };
    table
        .set_volume_epoch(context(1), CELL, V1, VolumeEpoch(10))
        .unwrap();
    let steady = table.record(context(1), file(V1, 1), server).unwrap();
    assert_eq!(steady.server.pause, PauseGeneration(0));
    // The driver raises the pause generation while the check compares the
    // clocks: the check sees the raise.
    armed.set(true);
    assert_eq!(
        table.check(context(1), file(V1, 1), server, &steady),
        only(|s| s.pause = true)
    );
    // And a recording made during a raise records the raised value.
    let raced = table.record(context(1), file(V1, 2), server).unwrap();
    assert_eq!(raced.server.pause, PauseGeneration(2));
    // The same for a keepalive.
    let raced = table.record_server(server).unwrap();
    assert_eq!(raced.pause, PauseGeneration(3));
    assert!(!table.check_server(server, &raced));
    armed.set(false);
    let steady = table.record_server(server).unwrap();
    assert!(table.check_server(server, &steady));
}
