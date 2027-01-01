// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Boundary reservations with live prefixes and irreversible id exhaustion.

use super::*;

mod model;
use crate::mount_tables::tests::file;

impl Chains {
    pub(in crate::mount_tables) fn test_last_id(&self) -> u64 {
        self.last_id
    }
}

fn edge(index: u32) -> Edge {
    Edge::new(file(1), b"point", file(index), VolumeSlot::Second, file(1)).unwrap()
}

#[test]
fn records_and_bytes_refuse_one_past_and_recover_after_last_user() {
    let mut chains = Chains::default();
    let mut growth = 0;
    let mut index_growth = 0;
    for index in 1..u32::try_from(MAX_RECORDS).unwrap() {
        let before = chains.records.capacity();
        let index_before = chains.by_edge.capacity();
        let update = chains.reserve_edge(ChainId::EMPTY, &edge(index)).unwrap();
        growth += usize::from(chains.records.capacity() != before);
        index_growth += usize::from(chains.by_edge.capacity() != index_before);
        assert!(chains.records.capacity() <= MAX_RECORDS);
        assert!(chains.by_edge.capacity() <= MAX_RECORDS);
        assert!(index_growth <= 17, "edge index grew {index_growth} times");
        assert!(
            chains.records.capacity() * size_of::<(ChainId, Record)>()
                + chains.by_edge.capacity() * size_of::<ChainId>()
                <= 32 * 1024 * 1024
        );
        assert!(
            growth <= 17,
            "record storage grew {growth} times at slot {index}"
        );
        let id = update.id;
        chains.record_edge(update);
        chains.add_user(id);
    }
    let update = chains.reserve_edge(ChainId(1), &edge(100_000)).unwrap();
    let last = update.id;
    chains.reserve_users(last, Some(&update), true).unwrap();
    chains.record_edge(update);
    chains.add_user(last);
    assert_eq!(chains.records.len(), 65_536);
    assert_eq!(MAX_RECORDS * 512, 32 * 1024 * 1024);
    assert!(chains.records.len() * SLOT_BYTES <= 32 * 1024 * 1024);
    assert_eq!(
        chains.reserve_edge(ChainId(1), &edge(100_001)).err(),
        Some(VfsError::Busy)
    );
    assert_eq!(chains.full, 1);
    let replay = chains.replay(last).unwrap();
    assert_eq!(replay.len(), 2);
    assert_eq!(replay.capacity(), MAX_DEPTH);
    assert_eq!(chains.replay(ChainId::EMPTY).unwrap().capacity(), 0);
    chains.drop_user(last);
    let retry = chains.reserve_edge(ChainId(1), &edge(100_001)).unwrap();
    assert!(retry.id > last);
    chains.record_edge(retry);
    chains.add_user(ChainId(chains.last_id));
    assert_eq!(chains.records.len(), MAX_RECORDS);
}

#[test]
fn user_reservations_include_a_new_prefix_and_recover_on_release() {
    let mut chains = Chains::default();
    let update = chains.reserve_edge(ChainId::EMPTY, &edge(2)).unwrap();
    let prefix = update.id;
    chains.record_edge(update);
    for _ in 0..132_094 {
        chains.add_user(prefix);
    }
    let update = chains.reserve_edge(prefix, &edge(3)).unwrap();
    let child = update.id;
    chains.reserve_users(child, Some(&update), true).unwrap();
    chains.record_edge(update);
    chains.add_user(child);
    assert_eq!(chains.users, 132_096);
    assert_eq!(chains.reserve_users(child, None, true), Err(VfsError::Busy));
    assert_eq!(
        chains.reserve_edge(prefix, &edge(4)).err(),
        Some(VfsError::Busy)
    );
    assert_eq!(chains.full, 2);
    chains.drop_user(child);
    assert_eq!(chains.users, 132_094);
    let retry = chains.reserve_edge(prefix, &edge(4)).unwrap();
    chains.reserve_users(retry.id, Some(&retry), true).unwrap();
    // Abandoning the reservation must leave both users available.
    let _ = retry;
    assert_eq!(chains.users, 132_094);
    let retry = chains.reserve_edge(prefix, &edge(4)).unwrap();
    let id = retry.id;
    chains.record_edge(retry);
    chains.add_user(id);
    assert_eq!(chains.users, 132_096);
}

#[test]
fn chain_ids_never_wrap_or_return_after_abandonment_or_release() {
    let mut chains = Chains {
        last_id: u64::MAX - 2,
        ..Chains::default()
    };
    let target = edge(2);
    // Drop the reservation without recording the edge.
    let abandoned = chains.reserve_edge(ChainId::EMPTY, &target).unwrap().id;
    assert_eq!(abandoned, ChainId(u64::MAX - 1));
    assert_eq!(chains.replay(abandoned), Err(VfsError::Stale));
    assert_eq!(chains.by_edge, []);

    let update = chains.reserve_edge(ChainId::EMPTY, &target).unwrap();
    assert_eq!(update.id, ChainId(u64::MAX));
    chains.record_edge(update);
    chains.add_user(ChainId(u64::MAX));
    assert_eq!(
        chains.reserve_edge(ChainId::EMPTY, &edge(3)).err(),
        Some(VfsError::Busy)
    );
    // An existing record needs no new id, even at the high-water mark.
    assert_eq!(
        chains.reserve_edge(ChainId::EMPTY, &target).unwrap().id,
        ChainId(u64::MAX)
    );
    chains.drop_user(ChainId(u64::MAX));
    assert_eq!(
        chains.reserve_edge(ChainId::EMPTY, &target).err(),
        Some(VfsError::Busy)
    );
    assert_eq!(chains.full, 2);
}

#[test]
fn live_chain_key_distinguishes_component_and_recorded_root() {
    for changed_root in [false, true] {
        let mut chains = Chains::default();
        let first = edge(2);
        let mut second = if changed_root {
            first
        } else {
            Edge::new(
                first.holder,
                b"alias",
                first.point,
                first.target,
                first.root,
            )
            .unwrap()
        };
        if changed_root {
            second.root.volume.0 += 1;
        }
        let update = chains.reserve_edge(ChainId::EMPTY, &first).unwrap();
        let old = update.id;
        chains.record_edge(update);
        chains.add_user(old);
        assert_eq!(chains.reserve_edge(ChainId::EMPTY, &first).unwrap().id, old);
        let update = chains.reserve_edge(ChainId::EMPTY, &second).unwrap();
        let new = update.id;
        assert_ne!(old, new);
        chains.record_edge(update);
        chains.add_user(new);
        assert_eq!(chains.replay(old).unwrap(), [first]);
        assert_eq!(chains.replay(new).unwrap(), [second]);
        chains.drop_user(old);
        assert_eq!(chains.replay(old), Err(VfsError::Stale));
        assert_eq!(chains.replay(new).unwrap(), [second]);
        chains.drop_user(new);
        assert_eq!(chains.records.len(), 0);
        assert_eq!(chains.users, 0);
    }
}
