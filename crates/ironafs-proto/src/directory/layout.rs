// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Directory page and record layout and reader limits.

/// The number of octets in a page.
pub(super) const PAGE_SIZE: usize = 2048;

/// Whether the length describes one or more whole pages within the object cap.
pub(crate) fn valid_object_length(length: u64) -> bool {
    (PAGE_SIZE as u64..=OBJECT_MAX as u64).contains(&length)
        && length.is_multiple_of(PAGE_SIZE as u64)
}

/// The number of octets in a record.
pub(super) const RECORD_SIZE: usize = 32;
/// The number of records in a page.
pub(super) const RECORDS_PER_PAGE: usize = 64;
/// The number of directory header records after the page header.
pub(super) const HEADER_RECORDS: usize = 12;
/// The number of bucket heads in the directory header.
pub(super) const BUCKETS: usize = 128;
/// The object offset of the first bucket head.
pub(super) const HEADS_OFFSET: usize = 160;
/// The page offset of the count.
pub(super) const COUNT_OFFSET: usize = 0;
/// The page offset of the tag.
pub(super) const TAG_OFFSET: usize = 2;
/// The required page tag.
pub(super) const TAG: u16 = 1234;
/// The entry record offset of the next link.
pub(super) const NEXT_OFFSET: usize = 2;
/// The entry record offset of the vnode.
pub(super) const VNODE_OFFSET: usize = 4;
/// The entry record offset of the uniquifier.
pub(super) const UNIQUE_OFFSET: usize = 8;
/// The entry record offset of the first name octet.
pub(super) const NAME_OFFSET: usize = 12;
/// The maximum number of pages the decoder accepts.
pub(super) const PAGES_MAX: usize = 25;
/// The maximum object size in octets.
pub(crate) const OBJECT_MAX: usize = PAGES_MAX * PAGE_SIZE;
/// The maximum number of records in an admitted object.
pub(super) const RECORDS_MAX: usize = PAGES_MAX * RECORDS_PER_PAGE;
/// The maximum name length before its terminator.
pub(super) const NAME_MAX: usize = 255;

pub(super) const LINK_WIDTH: usize = size_of::<u16>();
const ID_WIDTH: usize = size_of::<u32>();

const _: () = {
    assert!(RECORD_SIZE > 0 && RECORDS_PER_PAGE > 0 && PAGES_MAX > 0 && BUCKETS > 0);
    assert!(PAGE_SIZE == RECORDS_PER_PAGE * RECORD_SIZE);
    assert!(COUNT_OFFSET + LINK_WIDTH <= RECORD_SIZE && TAG_OFFSET + LINK_WIDTH <= RECORD_SIZE);
    assert!(NEXT_OFFSET + LINK_WIDTH <= RECORD_SIZE);
    assert!(VNODE_OFFSET + ID_WIDTH <= RECORD_SIZE && UNIQUE_OFFSET + ID_WIDTH <= RECORD_SIZE);
    assert!(NAME_OFFSET < RECORD_SIZE);
    assert!(1 + HEADER_RECORDS < RECORDS_PER_PAGE);
    assert!(HEADS_OFFSET + BUCKETS * LINK_WIDTH <= (1 + HEADER_RECORDS) * RECORD_SIZE);
    assert!(RECORDS_MAX <= 65_536);
};
