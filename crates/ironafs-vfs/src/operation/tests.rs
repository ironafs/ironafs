// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for what a read's result holds and shows.

use alloc::format;
use alloc::vec;

use super::{ReadData, Reply};
use crate::{Extensions, VfsError};

#[test]
fn read_data_holds_at_most_the_read_cap() {
    let mut extensions = Extensions::new();
    extensions.push(3, false, &[1]).unwrap();
    let data = ReadData::new(vec![7; 1_048_576], extensions.clone()).unwrap();
    assert_eq!(data.as_bytes().len(), 1_048_576);
    assert_eq!(data.extensions(), &extensions);
    assert_eq!(
        ReadData::new(vec![7; 1_048_577], extensions),
        Err(VfsError::Protocol)
    );
}

#[test]
fn read_data_debug_shows_the_length_and_no_byte() {
    let data = ReadData::new(vec![201, 202, 203], Extensions::new()).unwrap();
    let shown = "ReadData { len: 3, extensions: Extensions { items: [], bytes: 0 }, .. }";
    assert_eq!(format!("{data:?}"), shown);
    assert_eq!(format!("{:?}", Reply::Data(data)), format!("Data({shown})"));
}
