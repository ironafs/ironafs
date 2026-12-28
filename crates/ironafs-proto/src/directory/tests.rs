// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the private reservation routines.

use super::{
    COUNT_OFFSET, DecodeTrace, DirError, DirErrorKind, DirLocation, FileId, HEADS_OFFSET,
    PAGE_SIZE, TAG, TAG_OFFSET, Uniquifier, Vnode, decode_with_budget, reserve,
};
use crate::ids::VolumeId;

#[test]
fn reserve_rejects_cumulative_budget_and_overflow() {
    let mut trace = DecodeTrace::default();
    let error = Err(DirError::new(DirErrorKind::BudgetExceeded, None));
    assert_eq!(reserve::<u8>(2, 3, &mut trace).unwrap().len(), 0);
    assert_eq!(reserve::<u8>(2, 3, &mut trace), error);
    assert_eq!(
        reserve::<u16>(usize::MAX / 2 + 1, usize::MAX, &mut trace),
        Err(DirError::new(DirErrorKind::BudgetExceeded, None))
    );
    assert_eq!(reserve::<u8>(usize::MAX, usize::MAX, &mut trace), error);
    assert_eq!(trace.requested_bytes, 2);
}

#[test]
fn reserve_reports_allocation_refusal() {
    let mut trace = DecodeTrace::default();
    assert_eq!(
        reserve::<u8>(usize::MAX, usize::MAX, &mut trace),
        Err(DirError::new(DirErrorKind::AllocationFailed, None))
    );
    assert_eq!(trace.requested_bytes, usize::MAX);
}

#[test]
fn decode_checks_headers_then_budget_then_links() {
    let own = FileId {
        volume: VolumeId(1),
        vnode: Vnode(1),
        uniquifier: Uniquifier(1),
    };
    let mut trace = DecodeTrace::default();
    let mut bytes = alloc::vec![0; PAGE_SIZE];
    assert_eq!(
        decode_with_budget(&bytes, own, true, 0, &mut trace),
        Err(DirError::new(
            DirErrorKind::BadTag,
            Some(DirLocation::Page(0))
        ))
    );
    assert_eq!(trace.requested_bytes, 0);
    bytes[COUNT_OFFSET..COUNT_OFFSET + 2].copy_from_slice(&1_u16.to_be_bytes());
    bytes[TAG_OFFSET..TAG_OFFSET + 2].copy_from_slice(&TAG.to_be_bytes());
    bytes[HEADS_OFFSET..HEADS_OFFSET + 2].copy_from_slice(&u16::MAX.to_be_bytes());
    assert_eq!(
        decode_with_budget(&bytes, own, true, 0, &mut trace),
        Err(DirError::new(DirErrorKind::BudgetExceeded, None))
    );
    assert_eq!(trace.requested_bytes, 0);
    assert_eq!(trace.record_steps, 0);
}
