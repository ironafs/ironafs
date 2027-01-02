// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole-object AFS directory decoding and exact byte lookup.

use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;
use core::ops::Range;

use crate::{FileId, Uniquifier, Vnode};

mod error;
pub(crate) mod layout;

#[cfg(test)]
mod tests;

pub use error::{DirError, DirErrorKind, DirLocation};

use self::layout::{
    BUCKETS, COUNT_OFFSET, HEADER_RECORDS, HEADS_OFFSET, LINK_WIDTH, NAME_MAX, NAME_OFFSET,
    NEXT_OFFSET, OBJECT_MAX, PAGE_SIZE, PAGES_MAX, RECORD_SIZE, RECORDS_MAX, RECORDS_PER_PAGE, TAG,
    TAG_OFFSET, UNIQUE_OFFSET, VNODE_OFFSET, valid_object_length,
};

/// The total requested octets for the three reservations at the object cap.
/// Used by the integration tests and directory fuzz target.
pub const BUDGET: usize = RECORDS_MAX * (size_of::<Record>() + size_of::<usize>()) + OBJECT_MAX;

/// Work counted during one decode, including one that fails.
/// Used by the integration tests and directory fuzz target.
#[derive(Debug, Default)]
pub struct DecodeTrace {
    /// Cumulative octets requested from the allocator.
    pub requested_bytes: usize,
    /// Links checked, excluding the end-of-chain sentinel.
    pub record_steps: usize,
    /// Octets examined while searching for name terminators, including the terminators found.
    pub name_octets: usize,
}

/// One validated directory entry.
/// `Debug` leaves out the name, which can be private.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DirectoryEntry<'a> {
    /// The name, exactly as received, before its terminator.
    pub name: &'a [u8],
    /// The target in the directory's volume.
    pub id: FileId,
}

impl fmt::Debug for DirectoryEntry<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DirectoryEntry")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// A complete directory whose listing and lookup share the same entries.
/// `Debug` gives the number of entries and no name.
#[derive(PartialEq, Eq)]
pub struct Directory {
    records: Vec<Record>,
    names: Vec<u8>,
    by_name: Vec<usize>,
}

impl fmt::Debug for Directory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Directory")
            .field("entries", &self.by_name.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Record {
    Free,
    Continuation,
    Start(Entry),
}

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    name: Range<usize>,
    id: FileId,
}

impl Directory {
    /// Validates the whole object. The caller supplies the directory id
    /// and establishes whether it is a volume root.
    ///
    /// # Errors
    ///
    /// Returns the first failed check in header order and then bucket
    /// and chain order. A failure yields no directory.
    ///
    /// ```
    /// use ironafs_proto::directory::{DirErrorKind, Directory};
    /// use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};
    ///
    /// let own = FileId { volume: VolumeId(1), vnode: Vnode(1), uniquifier: Uniquifier(1) };
    /// assert_eq!(Directory::decode(&[], own, true).unwrap_err().kind, DirErrorKind::BadLength);
    /// ```
    pub fn decode(bytes: &[u8], own: FileId, is_volume_root: bool) -> Result<Self, DirError> {
        Self::decode_traced(bytes, own, is_volume_root, &mut DecodeTrace::default())
    }

    /// Decodes while recording work for the integration tests and fuzz target.
    ///
    /// # Errors
    ///
    /// The same checks and ordering as [`Self::decode`].
    pub fn decode_traced(
        bytes: &[u8],
        own: FileId,
        is_volume_root: bool,
        trace: &mut DecodeTrace,
    ) -> Result<Self, DirError> {
        *trace = DecodeTrace::default();
        decode_with_budget(bytes, own, is_volume_root, BUDGET, trace)
    }

    /// Lists entries in order of their first record.
    pub fn entries(&self) -> impl Iterator<Item = DirectoryEntry<'_>> {
        self.records.iter().filter_map(|slot| self.entry(slot))
    }

    /// Lists entries in record order, including dots, with each name's octet
    /// offset in the original directory object.
    ///
    /// # Errors
    ///
    /// An item reports `IndexOutOfRange` if its name or offset cannot be represented.
    pub fn indexed_entries(
        &self,
    ) -> impl Iterator<Item = Result<(DirectoryEntry<'_>, u32), DirError>> {
        self.records
            .iter()
            .enumerate()
            .filter(|(_, slot)| matches!(slot, Record::Start(_)))
            .map(|(record, slot)| {
                self.entry(slot)
                    .zip(name_offset(record).and_then(|offset| u32::try_from(offset).ok()))
                    .ok_or(DirError::new(
                        DirErrorKind::IndexOutOfRange,
                        Some(DirLocation::Record(record)),
                    ))
            })
    }

    /// Counts the whole enumeration, including dot entries when present.
    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.by_name.len()
    }

    /// Looks up one raw name.
    ///
    /// # Errors
    ///
    /// An empty name, a zero octet, or a slash, checked in that order.
    pub fn lookup(&self, name: &[u8]) -> Result<Option<DirectoryEntry<'_>>, DirError> {
        check_name(name, None)?;
        Ok(self
            .find(name)
            .ok()
            .and_then(|position| self.by_name.get(position))
            .and_then(|&record| self.record_entry(record)))
    }

    fn entry(&self, slot: &Record) -> Option<DirectoryEntry<'_>> {
        let Record::Start(entry) = slot else {
            return None;
        };
        Some(DirectoryEntry {
            name: self.names.get(entry.name.clone())?,
            id: entry.id,
        })
    }

    fn record_entry(&self, record: usize) -> Option<DirectoryEntry<'_>> {
        self.entry(self.records.get(record)?)
    }

    fn find(&self, name: &[u8]) -> Result<usize, usize> {
        self.by_name.binary_search_by(|&record| {
            self.record_entry(record)
                .map_or(Ordering::Less, |entry| compare_names(entry.name, name))
        })
    }
}

/// Orders complete raw directory names for an exact match.
#[must_use]
pub fn compare_names(candidate: &[u8], requested: &[u8]) -> Ordering {
    candidate.cmp(requested)
}

fn decode_with_budget(
    bytes: &[u8],
    own: FileId,
    is_volume_root: bool,
    budget: usize,
    trace: &mut DecodeTrace,
) -> Result<Directory, DirError> {
    let records_present = check_headers(bytes)?;
    let mut records = reserve(records_present, budget, trace)?;
    let names = reserve(bytes.len(), budget, trace)?;
    let by_name = reserve(records_present, budget, trace)?;
    records.resize_with(records_present, || Record::Free);

    let mut reader = Reader {
        bytes,
        own,
        is_volume_root,
        trace,
        directory: Directory {
            records,
            names,
            by_name,
        },
    };
    for bucket in 0..BUCKETS {
        let mut link = bucket
            .checked_mul(LINK_WIDTH)
            .and_then(|offset| HEADS_OFFSET.checked_add(offset))
            .ok_or(DirError::new(DirErrorKind::BadLength, None))?;
        let error = DirError::new(
            DirErrorKind::IndexOutOfRange,
            Some(DirLocation::Offset(link)),
        );
        let mut record = usize::from(u16::from_be_bytes(read(bytes, link).ok_or(error)?));
        while record != 0 {
            (link, record) = reader.read_entry(bucket, record, link)?;
        }
    }
    Ok(reader.directory)
}

fn reserve<T>(count: usize, budget: usize, trace: &mut DecodeTrace) -> Result<Vec<T>, DirError> {
    let error = DirError::new(DirErrorKind::BudgetExceeded, None);
    let bytes = count.checked_mul(size_of::<T>()).ok_or(error)?;
    trace.requested_bytes = trace
        .requested_bytes
        .checked_add(bytes)
        .filter(|&total| total <= budget)
        .ok_or(error)?;
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(count)
        .map_err(|_| DirError::new(DirErrorKind::AllocationFailed, None))?;
    Ok(buffer)
}

fn read<const N: usize>(bytes: &[u8], offset: usize) -> Option<[u8; N]> {
    Some(*bytes.get(offset..)?.first_chunk::<N>()?)
}

fn name_offset(record: usize) -> Option<usize> {
    record.checked_mul(RECORD_SIZE)?.checked_add(NAME_OFFSET)
}

fn check_headers(bytes: &[u8]) -> Result<usize, DirError> {
    let bad_length = DirError::new(DirErrorKind::BadLength, None);
    if !valid_object_length(bytes.len() as u64) {
        return Err(bad_length);
    }
    let pages = bytes.len() / PAGE_SIZE;
    for (page, data) in bytes.as_chunks::<PAGE_SIZE>().0.iter().enumerate() {
        let location = Some(DirLocation::Page(page));
        let bad_tag = DirError::new(DirErrorKind::BadTag, location);
        if u16::from_be_bytes(read(data, TAG_OFFSET).ok_or(bad_tag)?) != TAG {
            return Err(bad_tag);
        }
        if page == 0 {
            let mismatch = DirError::new(DirErrorKind::PageCountMismatch, location);
            let count = usize::from(u16::from_be_bytes(
                read(data, COUNT_OFFSET).ok_or(mismatch)?,
            ));
            if count == 0 {
                return Err(DirError::new(DirErrorKind::LegacyFormat, location));
            }
            if count > PAGES_MAX || count != pages {
                return Err(mismatch);
            }
        }
    }
    pages.checked_mul(RECORDS_PER_PAGE).ok_or(bad_length)
}

struct Reader<'a, 't> {
    bytes: &'a [u8],
    own: FileId,
    is_volume_root: bool,
    trace: &'t mut DecodeTrace,
    directory: Directory,
}

impl<'a> Reader<'a, '_> {
    fn read_entry(
        &mut self,
        bucket: usize,
        record: usize,
        link: usize,
    ) -> Result<(usize, usize), DirError> {
        let link_location = Some(DirLocation::Offset(link));
        let index_error = DirError::new(DirErrorKind::IndexOutOfRange, link_location);
        self.trace.record_steps = self.trace.record_steps.checked_add(1).ok_or(index_error)?;
        let slot = self.directory.records.get(record).ok_or(index_error)?;
        let page = record / RECORDS_PER_PAGE;
        let slot_in_page = record % RECORDS_PER_PAGE;
        if slot_in_page == 0 || (page == 0 && slot_in_page <= HEADER_RECORDS) {
            return Err(DirError::new(DirErrorKind::IndexIntoHeader, link_location));
        }
        let location = Some(DirLocation::Record(record));
        let overlap = DirError::new(DirErrorKind::SpanOverlap, location);
        match slot {
            Record::Start(_) => {
                return Err(DirError::new(DirErrorKind::RecordReused, link_location));
            }
            Record::Continuation => return Err(overlap),
            Record::Free => {}
        }

        let offset = record.checked_mul(RECORD_SIZE).ok_or(index_error)?;
        let next = offset.checked_add(NEXT_OFFSET).ok_or(index_error)?;
        let next_record = usize::from(u16::from_be_bytes(
            read(self.bytes, next).ok_or(index_error)?,
        ));
        let vnode = offset
            .checked_add(VNODE_OFFSET)
            .and_then(|offset| read(self.bytes, offset));
        let unique = offset
            .checked_add(UNIQUE_OFFSET)
            .and_then(|offset| read(self.bytes, offset));
        let id = FileId {
            volume: self.own.volume,
            vnode: Vnode(u32::from_be_bytes(vnode.ok_or(index_error)?)),
            uniquifier: Uniquifier(u32::from_be_bytes(unique.ok_or(index_error)?)),
        };
        let name = self.read_name(record, page, overlap)?;
        check_name(name, location)?;

        if name_bucket(name) != Some(bucket) {
            return Err(DirError::new(DirErrorKind::WrongBucket, location));
        }
        let Err(position) = self.directory.find(name) else {
            return Err(DirError::new(DirErrorKind::DuplicateName, location));
        };
        if name == b"." {
            if id != self.own {
                return Err(DirError::new(DirErrorKind::DotWrong, location));
            }
        } else if id == self.own && !(name == b".." && self.is_volume_root) {
            return Err(DirError::new(DirErrorKind::SelfEntry, location));
        }

        // Admitted spans are disjoint, so the copied names fit the object-sized buffer.
        let start = self.directory.names.len();
        self.directory.names.extend_from_slice(name);
        let name = start..self.directory.names.len();
        let slot = self.directory.records.get_mut(record).ok_or(index_error)?;
        *slot = Record::Start(Entry { name, id });
        // The insertion point comes from the search, and each start adds one index.
        self.directory.by_name.insert(position, record);
        Ok((next, next_record))
    }

    fn read_name(
        &mut self,
        record: usize,
        page: usize,
        overlap: DirError,
    ) -> Result<&'a [u8], DirError> {
        let error = DirError::new(DirErrorKind::NameUnterminated, overlap.location);
        let start = name_offset(record).ok_or(error)?;
        let page_end = page
            .checked_add(1)
            .and_then(|end| end.checked_mul(PAGE_SIZE))
            .filter(|&end| end <= self.bytes.len())
            .ok_or(error)?;
        let end = start.checked_add(NAME_MAX + 1).ok_or(error)?.min(page_end);
        let mut cursor = start;
        while cursor < end {
            if cursor != start {
                let slot = self
                    .directory
                    .records
                    .get_mut(cursor / RECORD_SIZE)
                    .ok_or(error)?;
                if *slot != Record::Free {
                    return Err(overlap);
                }
                *slot = Record::Continuation;
            }
            let record_end = (cursor / RECORD_SIZE)
                .checked_add(1)
                .and_then(|end| end.checked_mul(RECORD_SIZE))
                .ok_or(error)?;
            let chunk_end = record_end.min(end);
            let chunk = self.bytes.get(cursor..chunk_end).ok_or(error)?;
            let zero = chunk.iter().position(|&byte| byte == 0);
            let scanned = zero
                .map_or(Some(chunk.len()), |position| position.checked_add(1))
                .ok_or(error)?;
            self.trace.name_octets = self.trace.name_octets.checked_add(scanned).ok_or(error)?;
            if let Some(zero) = zero {
                let terminator = cursor.checked_add(zero).ok_or(error)?;
                // Q1 holds spans whose terminator is at the page boundary.
                if terminator.checked_add(1) == Some(page_end) {
                    return Err(error);
                }
                return self.bytes.get(start..terminator).ok_or(error);
            }
            cursor = chunk_end;
        }
        Err(error)
    }
}

fn check_name(name: &[u8], location: Option<DirLocation>) -> Result<(), DirError> {
    let kind = if name.is_empty() {
        DirErrorKind::NameEmpty
    } else if location.is_none() && name.contains(&0) {
        DirErrorKind::NameHasZero
    } else if name.contains(&b'/') {
        DirErrorKind::NameHasSlash
    } else {
        return Ok(());
    };
    Err(DirError::new(kind, location))
}

fn name_bucket(name: &[u8]) -> Option<usize> {
    let mut unsigned = 0_u32;
    let mut signed = 0_u32;
    for &octet in name {
        let value = u32::from(octet);
        let signed_value = value.wrapping_sub(if octet.is_ascii() { 0 } else { 256 });
        unsigned = unsigned.wrapping_mul(173).wrapping_add(value);
        signed = signed.wrapping_mul(173).wrapping_add(signed_value);
    }
    let bucket = hash_bucket(unsigned)?;
    (hash_bucket(signed) == Some(bucket)).then_some(bucket)
}

fn hash_bucket(hash: u32) -> Option<usize> {
    let modulus = u32::try_from(BUCKETS).ok()?;
    let remainder = hash % modulus;
    let bucket = if hash < (1 << 31) || remainder == 0 {
        remainder
    } else {
        modulus.checked_sub(remainder)?
    };
    usize::try_from(bucket)
        .ok()
        .filter(|&bucket| bucket < BUCKETS)
}
