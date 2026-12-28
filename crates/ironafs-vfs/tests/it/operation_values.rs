// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The values a layer builds from its system's numbers, each against an
//! independent statement of its cap, on random inputs around the cap.

use ironafs_test_support::{Property, Source};
use ironafs_vfs::{ByteRange, LinkTarget, LinkTargetError, ListingBudget, Mode, VfsError};

/// A number near one of `edges`, or any number.
fn near(source: &mut Source, edges: &[u64]) -> u64 {
    if source.bool() {
        let edge = *source.pick(edges);
        let step = source.u64_in(0..=4);
        if source.bool() {
            edge.wrapping_add(step)
        } else {
            edge.wrapping_sub(step)
        }
    } else {
        source.u64()
    }
}

#[test]
fn byte_range_accepts_exactly_the_ranges_within_the_caps() {
    let edges = [0, 1 << 20, 1 << 32, 1 << 63, u64::MAX];
    Property::new("read ranges around the caps").check(
        |source: &mut Source| (near(source, &edges), near(source, &edges)),
        |(offset, length)| {
            // In 128 bits the sum cannot overflow.
            let within =
                *length <= 1_048_576 && u128::from(*offset) + u128::from(*length) < (1_u128 << 63);
            match ByteRange::new(*offset, *length) {
                Ok(range) => {
                    assert!(within);
                    assert_eq!(range.offset(), *offset);
                    assert_eq!(u64::from(range.length()), *length);
                }
                Err(error) => {
                    assert!(!within);
                    assert_eq!(error, VfsError::OutOfRange);
                }
            }
        },
    );
}

#[test]
fn listing_budget_accepts_exactly_the_values_within_its_cap() {
    let edges = [0, 1 << 20, 1 << 32];
    Property::new("budgets around the cap").check(
        |source: &mut Source| near(source, &edges),
        |value| {
            let budget = ListingBudget::new(*value).map(|budget| u64::from(budget.bytes()));
            if *value <= 1_048_576 {
                assert_eq!(budget, Ok(*value));
            } else {
                assert_eq!(budget, Err(VfsError::OutOfRange));
            }
        },
    );
}

#[test]
fn mode_accepts_exactly_the_values_within_its_cap() {
    Property::new("modes of any width").check(
        |source: &mut Source| {
            // Every width is as likely, so that small values are too.
            let width = source.u64_in(0..=32);
            source.u64_in(0..=(1 << width) - 1)
        },
        |value| {
            let bits = u32::try_from(*value).unwrap();
            let mode = Mode::new(bits).map(|mode| u32::from(mode.bits()));
            if bits <= 0o7777 {
                assert_eq!(mode, Ok(bits));
            } else {
                assert_eq!(mode, Err(VfsError::OutOfRange));
            }
        },
    );
}

#[test]
fn link_target_accepts_exactly_the_bytes_within_its_cap_without_a_nul() {
    Property::new("link targets around the length cap").check(
        |source: &mut Source| {
            let length = if source.bool() {
                *source.pick(&[0, 1, 4094, 4095, 4096])
            } else {
                source.usize_in(0..=4100)
            };
            let mut bytes: Vec<u8> = source
                .bulk_bytes(length..=length)
                .into_iter()
                .map(|byte| if byte == 0 { b'x' } else { byte })
                .collect();
            if !bytes.is_empty() && source.bool() {
                let at = source.usize_in(0..=bytes.len() - 1);
                bytes[at] = 0;
            }
            bytes
        },
        |bytes| {
            let expected = match bytes.len() {
                0 => Err(LinkTargetError::Empty),
                4096.. => Err(LinkTargetError::TooLong),
                _ if bytes.contains(&0) => Err(LinkTargetError::Nul),
                _ => Ok(&bytes[..]),
            };
            let target = LinkTarget::new(bytes);
            assert_eq!(
                target.as_ref().map(LinkTarget::as_bytes),
                expected.as_ref().copied()
            );
        },
    );
}
