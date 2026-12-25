// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A property of READDIR's reply over seeded random listings
//! (fuse-codec.md 10.2), from the request to the bytes for the device.

use ironafs_fuse::reply::{DirEntry, EncodeError, Kind, Listing};
use ironafs_fuse::request::{Header, Request};
use ironafs_fuse::session::Session;
use ironafs_test_support::{Property, Source};
use ironafs_vfs::Name;

use super::decode::{frame, readdir_body};
use super::decode_invariants::{SIZE_CAP, settle};

#[derive(Debug)]
struct Entry {
    ino: u64,
    next: u64,
    kind: Option<Kind>,
    name: Vec<u8>,
}

impl Entry {
    fn generate(source: &mut Source) -> Self {
        let len = source.pick(&[1..=16, 1..=255, 255..=255]).clone();
        let mut name = source.bytes(len);
        for byte in &mut name {
            // The two bytes a name cannot hold.
            if matches!(*byte, 0 | b'/') {
                *byte = b'x';
            }
        }
        if matches!(name.as_slice(), b"." | b"..") {
            name.push(b'x');
        }
        Self {
            ino: source.u64(),
            next: source.u64(),
            kind: *source.pick(&[
                None,
                Some(Kind::Directory),
                Some(Kind::File),
                Some(Kind::Symlink),
            ]),
            name,
        }
    }

    /// The record's `type` byte (fuse-codec.md 5.1, point 5).
    fn type_byte(&self) -> u32 {
        match self.kind {
            None => 0,
            Some(Kind::Directory) => 4,
            Some(Kind::File) => 8,
            Some(Kind::Symlink) => 10,
        }
    }

    /// The record's size: the 24 bytes before the name, the name, and the
    /// zero bytes up to a multiple of 8.
    fn record_size(&self) -> usize {
        let unpadded = 24 + self.name.len();
        unpadded + (8 - unpadded % 8) % 8
    }
}

/// The core's answer and the size a READDIR asked for.
#[derive(Debug)]
struct Answer {
    entries: Vec<Entry>,
    listing: Listing,
    size: usize,
}

impl Answer {
    fn generate(source: &mut Source) -> Self {
        let entries = source.vec_of(0..=12, Entry::generate);
        // The size of the first records, or one byte less or more; or any.
        let cut = source.usize_in(0..=entries.len());
        let whole: usize = entries.iter().take(cut).map(Entry::record_size).sum();
        let size = match source.usize_in(0..=4) {
            0 => whole,
            1 => whole.saturating_sub(1),
            2 => whole + 1,
            3 => source.usize_in(0..=4096),
            _ => source.usize_in(0..=usize::try_from(SIZE_CAP).unwrap()),
        };
        let listing = *source.pick(&[Listing::Ended, Listing::Continues]);
        let answer = Self {
            entries,
            listing,
            size,
        };
        source.mark_label(answer.case());
        answer
    }

    /// How many entries fit, taken in order up to the first that does not.
    fn fitting(&self) -> usize {
        let mut end = 0;
        self.entries
            .iter()
            .take_while(|entry| {
                end += entry.record_size();
                end <= self.size
            })
            .count()
    }

    fn case(&self) -> &'static str {
        match (self.fitting(), self.entries.len()) {
            (_, 0) if self.listing == Listing::Ended => "the end",
            (_, 0) => "no entries and no end",
            (0, _) => "the first does not fit",
            (fitting, all) if fitting < all => "stops part-way",
            _ => "every entry fits",
        }
    }
}

/// A READDIR of `size` bytes with unique 9.
fn readdir(size: usize) -> Vec<u8> {
    let header = Header {
        opcode: 28,
        unique: 9,
        nodeid: 0,
        uid: 0,
        gid: 0,
        pid: 0,
    };
    let size = u32::try_from(size).unwrap();
    frame(&header, 0, &readdir_body([0; 3], [size, 0, 0, 0]))
}

/// Takes `N` bytes off the front of `bytes`.
#[track_caller]
fn take<const N: usize>(bytes: &mut &[u8]) -> [u8; N] {
    let (first, rest) = bytes.split_first_chunk().unwrap();
    *bytes = rest;
    *first
}

#[test]
fn a_directory_reply_is_the_entries_that_fit_in_order() {
    Property::new("a directory reply is the entries that fit, in order")
        .cases(2048)
        .require_label("the end", 20)
        .require_label("no entries and no end", 20)
        .require_label("the first does not fit", 100)
        .require_label("stops part-way", 100)
        .require_label("every entry fits", 100)
        .check(Answer::generate, |answer| {
            let mut session = Session::new();
            settle(&mut session, 40);
            let request = readdir(answer.size);
            let Ok((_, Request::Readdir { reply, .. })) = session.decode(&request) else {
                panic!("readdir refused");
            };
            let names: Vec<Name> = answer
                .entries
                .iter()
                .map(|entry| Name::new(&entry.name).unwrap())
                .collect();
            let entries = answer
                .entries
                .iter()
                .zip(&names)
                .map(|(entry, name)| DirEntry {
                    ino: entry.ino,
                    next: entry.next,
                    kind: entry.kind,
                    name,
                });
            let result = reply.directory(entries, answer.listing);
            let fitting = answer.fitting();
            let at_end = answer.entries.is_empty() && answer.listing == Listing::Ended;
            if fitting == 0 && !at_end {
                assert_eq!(result.unwrap_err().error, EncodeError::DirectoryTooSmall);
                return;
            }
            let bytes = session.finish(result.unwrap()).unwrap();
            let mut rest = bytes.as_slice();
            assert_eq!(u32::from_le_bytes(take(&mut rest)) as usize, bytes.len());
            assert_eq!(take(&mut rest), [0; 4]); // error
            assert_eq!(u64::from_le_bytes(take(&mut rest)), 9);
            assert!(rest.len() <= answer.size);
            for entry in &answer.entries[..fitting] {
                let (mut record, after) = rest.split_at(entry.record_size());
                rest = after;
                assert_eq!(u64::from_le_bytes(take(&mut record)), entry.ino);
                assert_eq!(u64::from_le_bytes(take(&mut record)), entry.next);
                assert_eq!(
                    u32::from_le_bytes(take(&mut record)) as usize,
                    entry.name.len()
                );
                assert_eq!(u32::from_le_bytes(take(&mut record)), entry.type_byte());
                let (name, padding) = record.split_at(entry.name.len());
                assert_eq!(name, entry.name);
                assert!(padding.iter().all(|&byte| byte == 0), "{padding:?}");
            }
            assert!(rest.is_empty(), "{} bytes too many", rest.len());
        });
}
