// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anonymous path reads with replies derived from the reduced wire fixtures.

use super::fixture::{Frames, data_body, endpoint, queue_body, status_body, wire_words};
use super::fixture::{VOLUME, suspect};
use super::{
    CALLS, ListingError, NoReplyCause, NotSentCause, Procedure, PublishError, Rc, STATUS_START,
    Script, Time, assert_request_bodies, cell, driver, inputs, names, packet, patch,
};
use crate::script::{Draw, owner_with_budget};
use ironafs_proto::{Error, ErrorKind, directory::DirErrorKind};
use ironafs_test_support::Flag;
use std::{sync::Arc, time::Duration};

mod identity;

const ROOT: [u32; 2] = [1, 1];
const CHILD: [u32; 2] = [4, 3];
const GRANDCHILD: [u32; 2] = [6, 4];
const ROOT_FILE: [u32; 2] = [2, 2];
const NESTED_FILE: [u32; 2] = [33, 89];
const NESTED: &[&[u8]] = &[b"mid.bin", b"big.bin", b"small.txt"];
const ROOT_PATH: &[&[u8]] = &[b"small.txt"];
const DIRECTORY_LENGTH: u32 = 2048;
const CHUNK: u32 = 262_144;

struct Exchange {
    request: Vec<u8>,
    reply: Vec<u8>,
}

struct Tree {
    root: Frames,
    fs: Vec<Exchange>,
}

impl Tree {
    fn new() -> Self {
        Self {
            root: Frames::new(0),
            fs: Vec::new(),
        }
    }

    fn root() -> Self {
        let mut tree = Self::new();
        tree.directory(ROOT, ROOT);
        tree
    }

    fn nested() -> Self {
        let mut tree = Self::root();
        tree.directory(CHILD, ROOT);
        tree.directory(GRANDCHILD, CHILD);
        tree
    }

    fn status(&mut self, id: [u32; 2], kind: u32, length: u32, masks: [u32; 2]) {
        let reply = status_body(&self.root, kind, length, masks);
        self.fs.push(Exchange {
            request: wire_words(&[132, VOLUME, id[0], id[1]]),
            reply,
        });
    }

    fn directory(&mut self, id: [u32; 2], parent: [u32; 2]) {
        self.status(id, 2, DIRECTORY_LENGTH, [9, 9]);
        let mut reply = self.root.replies[3].clone();
        // The root fixture has both dots at (1,1), followed by small, mid
        // and big. Keep the names and hash chains, changing identity only.
        for (record, target) in [(13, id), (14, parent)] {
            patch_entry(&mut reply, record, target);
        }
        if id != ROOT {
            patch_entry(&mut reply, 15, NESTED_FILE);
            patch_entry(&mut reply, 16, [8, 5]);
            if id == GRANDCHILD {
                patch_entry(&mut reply, 17, [10, 6]);
            }
        }
        reply[STATUS_START..].copy_from_slice(&self.fs.last().unwrap().reply);
        self.fs.push(Exchange {
            request: wire_words(&[65537, VOLUME, id[0], id[1], 0, 0, 0, 999_999_999]),
            reply,
        });
    }

    fn file(&mut self, id: [u32; 2], length: u32, counts: &[u32], masks: [u32; 2]) -> Vec<u8> {
        self.status(id, 1, length, masks);
        let status = self.fs.last().unwrap().reply.clone();
        let mut content = Vec::new();
        for (index, &count) in counts.iter().enumerate() {
            let offset = u32::try_from(index).unwrap() * CHUNK;
            content.extend(self.piece(id, offset, count, &status));
        }
        assert_eq!(content.len(), length as usize);
        content
    }

    fn piece(&mut self, id: [u32; 2], offset: u32, count: u32, status: &[u8]) -> Vec<u8> {
        self.span(id, offset, CHUNK, count, status)
    }

    fn span(
        &mut self,
        id: [u32; 2],
        offset: u32,
        wanted: u32,
        count: u32,
        status: &[u8],
    ) -> Vec<u8> {
        let payload = (offset..offset + count)
            .map(|position| ironafs_test_support::pattern_byte(u64::from(position)))
            .collect::<Vec<_>>();
        let reply = data_body(&payload, status);
        self.fs.push(Exchange {
            request: wire_words(&[65537, VOLUME, id[0], id[1], 0, offset, 0, wanted]),
            reply,
        });
        payload
    }

    fn queue_location(&self, script: &Script, connection_offset: u32, call_offset: u32) {
        for (step, call) in CALLS.into_iter().take(2).enumerate() {
            let (peer, service, connection) = endpoint(step);
            self.root.queue_from(
                script,
                step,
                call + call_offset,
                (peer, service, connection + connection_offset),
            );
        }
    }

    fn queue_fs(&self, script: &Script, index: usize, call: u32, connection_offset: u32) {
        let (peer, service, connection) = endpoint(2);
        queue_body(
            script,
            call,
            (peer, service, connection + connection_offset),
            &self.fs[index].reply,
        );
    }

    fn queue(&self, script: &Script, connection_offset: u32) {
        self.queue_location(script, connection_offset, 0);
        for index in 0..self.fs.len() {
            self.queue_fs(
                script,
                index,
                u32::try_from(index + 1).unwrap(),
                connection_offset,
            );
        }
    }

    #[track_caller]
    fn assert_sent(&self, script: &Script, steps: usize) {
        self.assert_calls(
            script,
            (0..self.fs.len()).map(|index| (index, u32::try_from(index + 1).unwrap())),
            steps,
        );
    }

    #[track_caller]
    fn assert_calls(
        &self,
        script: &Script,
        fs: impl IntoIterator<Item = (usize, u32)>,
        steps: usize,
    ) {
        let location = [0, 1]
            .into_iter()
            .map(|step| (step, CALLS[step], self.root.requests[step].as_slice()));
        let files = fs
            .into_iter()
            .map(|(index, call)| (2, call, self.fs[index].request.as_slice()));
        assert_request_bodies(script, location.chain(files).take(steps));
    }

    fn file_read(&self, path: &[&[u8]], limit: u64, sent: usize) -> Result<Vec<u8>, ListingError> {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        self.queue(&script, 0);
        let result = owner.read_file(
            &inputs(&time, &self.root, Arc::new(Flag::default())),
            path,
            limit,
        );
        self.assert_sent(&script, sent);
        result
    }
}

fn patch_entry(reply: &mut [u8], record: usize, [vnode, unique]: [u32; 2]) {
    patch(reply, 8 + 32 * record + 4, vnode);
    patch(reply, 8 + 32 * record + 8, unique);
}

#[test]
fn reads_root_and_nested_files_with_full_entry_identity() {
    for (mut tree, id, path) in [
        (Tree::root(), ROOT_FILE, ROOT_PATH),
        (Tree::nested(), NESTED_FILE, NESTED),
    ] {
        let content = tree.file(id, 40, &[40], [8, 8]);
        assert_eq!(tree.file_read(path, 40, 2 + tree.fs.len()), Ok(content));
    }
}

#[test]
fn lists_root_and_nested_directories_by_path() {
    for (mut tree, path, last) in [
        (Tree::root(), &[][..], 1),
        (Tree::nested(), &NESTED[..2], 5),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        // Only the final directory's current grant is used to publish names.
        patch(&mut tree.fs[last - 1].reply, 28, 8);
        tree.queue(&script, 0);
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        assert_eq!(owner.list_directory(&request, path), Ok(names()));
        tree.assert_sent(&script, 2 + tree.fs.len());
    }
}

#[test]
fn nested_listing_checks_ancestor_tickets_and_the_publication_drain() {
    let mut tree = Tree::root();
    tree.directory(CHILD, ROOT);
    for after_reply in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        let cancel = Arc::new(Flag::default());
        let request = inputs(&time, &tree.root, cancel.clone());
        let expected = if after_reply {
            tree.queue(&script, 0);
            script.before_read(script.unread() + 1, move || cancel.fire());
            PublishError::Refused(NotSentCause::Cancelled)
        } else {
            tree.queue_location(&script, 0, 0);
            tree.queue_fs(&script, 0, 1, 0);
            tree.queue_fs(&script, 1, 2, 0);
            script.read(suspect());
            tree.queue_fs(&script, 2, 3, 0);
            tree.queue_fs(&script, 2, 4, 0);
            tree.queue_fs(&script, 3, 5, 0);
            PublishError::Stale
        };
        assert_eq!(
            owner.list_directory(&request, &NESTED[..1]),
            Err(ListingError::Publish(expected)),
        );
        if after_reply {
            tree.assert_sent(&script, 6);
        } else {
            tree.assert_calls(&script, [(0, 1), (1, 2), (2, 3), (2, 4), (3, 5)], 7);
        }
        assert_eq!(script.unread(), 0);
    }
}

#[test]
fn empty_file_still_requires_a_data_exchange() {
    let mut tree = Tree::root();
    tree.file(ROOT_FILE, 0, &[0], [9, 9]);
    assert_eq!(tree.file_read(ROOT_PATH, 0, 6), Ok(vec![]));
}

#[test]
fn assembles_worked_fetch_lengths_over_many_packets() {
    for (length, counts) in [
        (262_145, &[262_144, 1][..]),
        (
            1_500_001,
            &[262_144, 262_144, 262_144, 262_144, 262_144, 189_281][..],
        ),
    ] {
        let mut tree = Tree::root();
        let content = tree.file(ROOT_FILE, length, counts, [0, 0]);
        assert_eq!(
            tree.file_read(ROOT_PATH, u64::from(length), 5 + counts.len()),
            Ok(content),
        );
    }
}

#[test]
fn invalid_path_components_and_depth_are_refused_unsent() {
    use ListingError::{
        DotComponent, DotDotComponent, EmptyComponent, NulInComponent, PathTooDeep,
        SlashInComponent,
    };
    let too_deep = [b"mid.bin".as_slice(); 33];
    let tree = Tree::new();
    for (path, expected) in [
        (&[b"".as_slice()][..], EmptyComponent),
        (&[b".".as_slice()][..], DotComponent),
        (&[b"..".as_slice()][..], DotDotComponent),
        (&[b"hidden/name".as_slice()][..], SlashInComponent),
        (
            &[b"mid.bin".as_slice(), b"hidden\0name"][..],
            NulInComponent,
        ),
        (&too_deep[..], PathTooDeep),
    ] {
        let result = tree.file_read(path, 0, 0);
        assert_eq!(result, Err(expected));
        let error = result.unwrap_err().to_string();
        assert!(!error.contains("hidden"));
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        assert_eq!(owner.list_directory(&request, path), Err(expected));
        tree.assert_sent(&script, 0);
    }
}

#[test]
fn a_component_longer_than_a_directory_name_is_absent() {
    // The decoder admits names of at most 255 octets. A longer lookup
    // cannot match, even when its prefix is an actual directory name.
    let mut component = [b'x'; 256];
    component[..9].copy_from_slice(b"small.txt");
    let tree = Tree::root();
    assert_eq!(
        tree.file_read(&[&component], 40, 4),
        Err(ListingError::NameAbsent),
    );
}

#[test]
fn path_refusals_send_only_the_calls_needed_to_decide() {
    use ListingError::{
        DirectoryExpected, FileExpected, FileTooLarge, LinkOrMount, NameAbsent, Plan,
    };
    let mut tree = Tree::root();
    assert_eq!(tree.file_read(&[b"absent"], 40, 4), Err(NameAbsent));
    assert_eq!(tree.file_read(&[], 40, 3), Err(FileExpected));
    tree.status(ROOT_FILE, 1, 40, [9, 9]);
    assert_eq!(
        tree.file_read(&[b"small.txt", b"other"], 40, 5),
        Err(DirectoryExpected)
    );
    assert_eq!(tree.file_read(ROOT_PATH, 39, 5), Err(FileTooLarge));
    // A limit above the caller-independent profile bound still cannot
    // make a 4 MiB + 1 file allocatable or send a data call.
    patch(&mut tree.fs[2].reply, 12, 4_194_305);
    assert_eq!(tree.file_read(ROOT_PATH, 4_194_304, 5), Err(FileTooLarge));
    assert_eq!(
        tree.file_read(ROOT_PATH, u64::MAX, 5),
        Err(Plan(Error {
            procedure: Procedure::FetchData64,
            kind: ErrorKind::RangeNotSupported,
            field: "object length",
        })),
    );
    patch(&mut tree.fs[2].reply, 4, 3);
    for length in [5, 13] {
        patch(&mut tree.fs[2].reply, 12, length);
        for path in [ROOT_PATH, &[b"small.txt".as_slice(), b"other"]] {
            assert_eq!(tree.file_read(path, u64::MAX, 5), Err(LinkOrMount));
        }
    }
}

#[test]
fn path_answers_require_publication_after_the_last_reply() {
    use ListingError::{
        Denied, DirectoryExpected, FileExpected, FileTooLarge, LinkOrMount, NameAbsent, Plan,
        Protocol, Undecided,
    };

    let root = Tree::root();
    let mut root_status = Tree::new();
    root_status.status(ROOT, 2, DIRECTORY_LENGTH, [9, 9]);
    let mut file = Tree::root();
    file.status(ROOT_FILE, 1, 40, [9, 9]);
    let mut link = Tree::root();
    link.status(ROOT_FILE, 3, 5, [9, 9]);
    let mut big = Tree::root();
    big.status(ROOT_FILE, 1, 4_194_305, [9, 9]);
    let mut bad_length = Tree::new();
    bad_length.status(ROOT, 2, 2049, [9, 9]);
    let mut wrong_kind = Tree::new();
    wrong_kind.status(ROOT, 1, 40, [9, 9]);
    let mut status_denied = Tree::new();
    status_denied.status(ROOT, 2, DIRECTORY_LENGTH, [0, 0]);
    let mut data_denied = Tree::root();
    patch(&mut data_denied.fs[1].reply, STATUS_START + 28, 0);
    patch(&mut data_denied.fs[1].reply, STATUS_START + 32, 0);
    let mut undecided = Tree::root();
    patch(&mut undecided.fs[1].reply, STATUS_START + 28, 0);
    let through_file = &[b"small.txt".as_slice(), b"other"];
    let bad_length_error = Plan(Error {
        procedure: Procedure::FetchData64,
        kind: ErrorKind::BadLength,
        field: "object length",
    });
    let status_denied_error = Denied(Procedure::FetchStatus);
    let data_denied_error = Denied(Procedure::FetchData64);

    for (tree, path, limit, answer) in [
        (&root, Some(&[b"absent".as_slice()][..]), None, NameAbsent),
        (&root_status, Some(&[][..]), Some(40), FileExpected),
        (&file, Some(ROOT_PATH), None, DirectoryExpected),
        (&file, Some(through_file), Some(40), DirectoryExpected),
        (&file, Some(ROOT_PATH), Some(39), FileTooLarge),
        (&link, Some(ROOT_PATH), None, LinkOrMount),
        (&link, Some(ROOT_PATH), Some(40), LinkOrMount),
        (
            &big,
            Some(ROOT_PATH),
            Some(u64::MAX),
            Plan(Error {
                procedure: Procedure::FetchData64,
                kind: ErrorKind::RangeNotSupported,
                field: "object length",
            }),
        ),
        (&bad_length, Some(&[][..]), None, bad_length_error),
        (&bad_length, None, None, bad_length_error),
        (
            &wrong_kind,
            None,
            None,
            Protocol(Error {
                procedure: Procedure::FetchStatus,
                kind: ErrorKind::FetchObjectMismatch,
                field: "kind",
            }),
        ),
        (
            &status_denied,
            Some(ROOT_PATH),
            Some(40),
            status_denied_error,
        ),
        (&data_denied, Some(ROOT_PATH), Some(40), data_denied_error),
        (&undecided, Some(ROOT_PATH), Some(40), Undecided),
        (&status_denied, None, None, status_denied_error),
        (&data_denied, None, None, data_denied_error),
        (&undecided, None, None, Undecided),
    ] {
        assert_path_answer_publication(tree, path, limit, answer);
    }
}

#[track_caller]
fn assert_path_answer_publication(
    tree: &Tree,
    path: Option<&[&[u8]]>,
    limit: Option<u64>,
    answer: ListingError,
) {
    for refusal in [
        Some(PublishError::Stale),
        Some(PublishError::Refused(NotSentCause::Cancelled)),
        Some(PublishError::Refused(NotSentCause::Deadline)),
        Some(PublishError::Refused(NotSentCause::ClockFailed)),
        None,
    ] {
        let (time, draw, cell, script) = (Rc::new(Time::new()), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        let cancel = Arc::new(Flag::default());
        let request = inputs(&time, &tree.root, cancel.clone());
        tree.queue(&script, 0);
        let after_reply = script.unread() + 1;
        match refusal {
            Some(PublishError::Stale) => {
                script.read(suspect());
            }
            Some(PublishError::Refused(NotSentCause::Cancelled)) => {
                script.before_read(after_reply, move || cancel.fire());
            }
            Some(PublishError::Refused(NotSentCause::Deadline)) => {
                let at = time.clone();
                script.before_read(after_reply, move || at.advance(Duration::from_secs(120)));
            }
            Some(PublishError::Refused(NotSentCause::ClockFailed)) => {
                let at = time.clone();
                script.before_read(after_reply, move || at.samples([None]));
            }
            None => {}
            _ => panic!("unexpected test case"),
        }
        let result = match (path, limit) {
            (Some(path), Some(limit)) => owner.read_file(&request, path, limit).map(drop),
            (Some(path), None) => owner.list_directory(&request, path).map(drop),
            (None, _) => owner.list_root(&request).map(drop),
        };
        assert_eq!(
            result,
            Err(refusal.map_or(answer, ListingError::Publish)),
            "{answer:?}, {refusal:?}, path {path:?}, limit {limit:?}",
        );
        tree.assert_sent(&script, 2 + tree.fs.len());
        assert_eq!(script.unread(), 0);
    }
}

#[test]
fn path_refusals_check_earlier_tickets_after_a_status_retry() {
    for answer in [
        ListingError::Denied(Procedure::FetchStatus),
        ListingError::Denied(Procedure::FetchData64),
        ListingError::Undecided,
        ListingError::Plan(Error {
            procedure: Procedure::FetchData64,
            kind: ErrorKind::RangeNotSupported,
            field: "object length",
        }),
    ] {
        let mut tree = Tree::root();
        match answer {
            ListingError::Denied(Procedure::FetchStatus) => {
                tree.status(CHILD, 2, DIRECTORY_LENGTH, [0, 0]);
            }
            ListingError::Denied(_) | ListingError::Undecided => {
                tree.directory(CHILD, ROOT);
                patch(&mut tree.fs[3].reply, STATUS_START + 28, 0);
                if matches!(answer, ListingError::Denied(_)) {
                    patch(&mut tree.fs[3].reply, STATUS_START + 32, 0);
                }
            }
            ListingError::Plan(_) => tree.status(ROOT_FILE, 1, 4_194_305, [9, 9]),
            _ => panic!("unexpected test case"),
        }
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        tree.queue_location(&script, 0, 0);
        tree.queue_fs(&script, 0, 1, 0);
        tree.queue_fs(&script, 1, 2, 0);
        script.read(suspect());
        tree.queue_fs(&script, 2, 3, 0);
        tree.queue_fs(&script, 2, 4, 0);
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        let mut calls = vec![(0, 1), (1, 2), (2, 3), (2, 4)];
        if tree.fs.len() == 4 {
            tree.queue_fs(&script, 3, 5, 0);
            calls.push((3, 5));
        }
        let sent = calls.len() + 2;
        let result = if matches!(answer, ListingError::Plan(_)) {
            owner.read_file(&request, ROOT_PATH, u64::MAX).map(drop)
        } else {
            owner.list_directory(&request, &NESTED[..1]).map(drop)
        };
        assert_eq!(
            result,
            Err(ListingError::Publish(PublishError::Stale)),
            "{answer:?}"
        );
        tree.assert_calls(&script, calls, sent);
        assert_eq!(script.unread(), 0);
    }
}

#[test]
fn lookup_requires_each_directories_own_grant() {
    for (index, first, second, expected) in [
        (2, 1, 1, ListingError::Denied(Procedure::FetchStatus)),
        (3, 1, 1, ListingError::Denied(Procedure::FetchData64)),
        (3, 1, 9, ListingError::Undecided),
        (3, 0x80, 0x80, ListingError::Denied(Procedure::FetchData64)),
    ] {
        let mut tree = Tree::nested();
        let start = if index == 2 { 0 } else { STATUS_START };
        patch(&mut tree.fs[index].reply, start + 28, first);
        patch(&mut tree.fs[index].reply, start + 32, second);
        assert_eq!(tree.file_read(NESTED, 40, index + 3), Err(expected));
    }
}

#[test]
fn file_refusal_and_acceptance_are_decided_by_the_fetch() {
    let mut tree = Tree::root();
    tree.status(ROOT_FILE, 1, 40, [9, 9]);
    let data_call = wire_words(&[65537, VOLUME, 2, 2, 0, 0, 0, CHUNK]);
    tree.fs.push(Exchange {
        request: data_call,
        reply: Vec::new(),
    });
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    tree.queue(&script, 0);
    // VL/FS L17 / Rx SR1 record this live-call refusal body. Q1 row 9
    // deliberately supplies no operation-specific interpretation.
    script.read(packet([42, 8, 4, 0, 7], 4, 0, 1, &106_u32.to_be_bytes()));
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    assert_eq!(
        owner.read_file(&request, ROOT_PATH, 40),
        Err(ListingError::Protocol(Error {
            procedure: Procedure::FetchData64,
            kind: ErrorKind::Aborted,
            field: "outcome",
        })),
    );
    tree.assert_sent(&script, 6);
    let mut tree = Tree::root();
    let content = tree.file(ROOT_FILE, 40, &[40], [0, 0]);
    assert_eq!(tree.file_read(ROOT_PATH, 40, 6), Ok(content));
}

#[test]
fn changed_file_length_or_version_refuses_whole_delivery() {
    for (chunk, word, value, field) in [
        (0, 12, 262_146, "planning extent"),
        (0, 16, 22, "planning extent"),
        (1, 12, 262_146, "length"),
        (1, 16, 22, "assembly extent"),
    ] {
        let mut tree = Tree::root();
        tree.file(ROOT_FILE, 262_145, &[262_144, 1], [9, 9]);
        let count = if chunk == 0 { 262_144 } else { 1 };
        patch(&mut tree.fs[3 + chunk].reply, 8 + count + word, value);
        let kind = if field == "length" {
            ErrorKind::FetchLengthMismatch
        } else {
            ErrorKind::FetchObjectMismatch
        };
        assert_eq!(
            tree.file_read(ROOT_PATH, 262_145, chunk + 6),
            Err(ListingError::Protocol(Error {
                procedure: Procedure::FetchData64,
                kind,
                field
            })),
        );
    }
}

#[test]
fn changed_ancestor_refuses_lookup_before_next_status() {
    let mut tree = Tree::nested();
    for (offset, value, kind, field) in [
        (12, 4096, ErrorKind::FetchLengthMismatch, "length"),
        (16, 22, ErrorKind::FetchObjectMismatch, "planning extent"),
    ] {
        let at = STATUS_START + offset;
        patch(&mut tree.fs[3].reply, at, value);
        assert_eq!(
            tree.file_read(NESTED, 40, 6),
            Err(ListingError::Protocol(Error {
                procedure: Procedure::FetchData64,
                kind,
                field
            })),
        );
        patch(
            &mut tree.fs[3].reply,
            at,
            if offset == 12 { 2048 } else { 21 },
        );
    }
}

#[test]
fn repeated_requests_fetch_names_absences_status_and_data_again() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    let first = Tree::root();
    let mut second = Tree::root();
    patch_entry(&mut second.fs[1].reply, 15, NESTED_FILE);
    let content = second.file(NESTED_FILE, 40, &[40], [9, 9]);
    let mut third = Tree::root();
    let mut changed = third.file(ROOT_FILE, 40, &[40], [9, 9]);
    changed[0] = 0xa5;
    third.fs[3].reply[8] = changed[0];
    let path = &[b"small.txt".as_slice()];
    // Omit the name in the first request, then resolve it to two different
    // identifiers with different data of the same size.
    let mut first = first;
    // Remove its hash bucket's reference to the record, making the name absent.
    first.fs[1].reply[8 + 160 + 101 * 2..8 + 162 + 101 * 2].fill(0);
    let mut file_call = 1;
    for (index, (tree, expected)) in [
        (&first, Err(ListingError::NameAbsent)),
        (&second, Ok(content)),
        (&third, Ok(changed)),
    ]
    .into_iter()
    .enumerate()
    {
        if index != 0 {
            script.would_block();
        }
        tree.queue_location(&script, 0, u32::try_from(index).unwrap() * 2);
        for step in 0..tree.fs.len() {
            tree.queue_fs(&script, step, file_call, 0);
            file_call += 1;
        }
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        assert_eq!(owner.read_file(&request, path, 40), expected);
        assert_eq!(script.unread(), 0);
    }
    assert_eq!(draw.calls(), 2);
}

const REPLY_FAULTS: [(u8, NoReplyCause, NotSentCause); 4] = [
    (0, NoReplyCause::ClockFailed, NotSentCause::ClockFailed),
    (1, NoReplyCause::Deadline, NotSentCause::Deadline),
    (2, NoReplyCause::Cancelled, NotSentCause::Cancelled),
    (3, NoReplyCause::ClockFailed, NotSentCause::ClockFailed),
];

fn fault_on_read(script: &Script, number: usize, effect: u8, at: Rc<Time>, cancel: Arc<Flag>) {
    script.before_read(number + 1, move || match effect {
        0 => at.samples([None]),
        1 => at.advance(Duration::from_secs(120)),
        2 => cancel.fire(),
        3 => at.regress(Duration::from_millis(1)),
        _ => panic!("unexpected test case"),
    });
}

#[test]
fn path_fences_cancel_time_doubt_and_clock_at_each_reply_and_publication() {
    // Two one-packet VL replies, then three directories (one status and
    // two data packets each), then one file status and one file data reply.
    let reply_steps = [0, 1, 2, 3, 3, 4, 5, 5, 6, 7, 7, 8, 9, 10];
    for (position, step) in reply_steps.into_iter().enumerate() {
        for (effect, cause, refusal) in REPLY_FAULTS {
            let (time, draw, cell, script) = (Rc::new(Time::new()), Draw::new(), cell(), driver());
            let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
            let cancel = Arc::new(Flag::default());
            let mut tree = Tree::nested();
            tree.file(NESTED_FILE, 40, &[40], [9, 9]);
            tree.queue(&script, 0);
            let request = inputs(&time, &tree.root, cancel.clone());
            time.advance(Duration::from_millis(10));
            fault_on_read(&script, position + 1, effect, time.clone(), cancel);
            let expected = if step == 10 {
                ListingError::Publish(PublishError::Refused(refusal))
            } else {
                let procedure = match step {
                    0 => Procedure::GetEntryByName,
                    1 => Procedure::GetAddrs,
                    n if n % 2 == 0 => Procedure::FetchStatus,
                    _ => Procedure::FetchData64,
                };
                ListingError::NoReply(procedure, cause)
            };
            assert_eq!(
                owner.read_file(&request, NESTED, 40),
                Err(expected),
                "reply packet {position}, effect {effect}",
            );
            tree.assert_sent(&script, (step + 1).min(10));
        }
    }
}

#[test]
fn path_crossings_at_each_reply_follow_planning_and_fence_all_earlier_tickets() {
    // Insert suspect traffic immediately before the selected reply. A
    // status retries once and its later data succeeds on the new count.
    for step in 0..=10 {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        let mut tree = Tree::nested();
        let content = tree.file(NESTED_FILE, 40, &[40], [9, 9]);
        let mut sent = Vec::new();
        for (index, call) in [1, 2].into_iter().enumerate() {
            if step == index {
                script.read(suspect());
            }
            tree.root.queue(&script, index, call);
        }
        let mut number = 1;
        for (index, exchange) in tree.fs.iter().enumerate() {
            if step == index + 2 {
                script.read(suspect());
            }
            tree.queue_fs(&script, index, number, 0);
            sent.push((index, number));
            number += 1;
            if step == index + 2 && exchange.request[..4] == 132_u32.to_be_bytes() {
                tree.queue_fs(&script, index, number, 0);
                sent.push((index, number));
                number += 1;
            }
        }
        if step == 10 {
            script.read(suspect());
        }
        let (expected, requests) = match step {
            0..=2 => (Ok(content), sent.len() + 2),
            3 | 5 | 7 | 9 => (Err(ListingError::Stale(Procedure::FetchData64)), step + 1),
            _ => (
                Err(ListingError::Publish(PublishError::Stale)),
                sent.len() + 2,
            ),
        };
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        assert_eq!(
            owner.read_file(&request, NESTED, 40),
            expected,
            "step {step}"
        );
        tree.assert_calls(&script, sent, requests);
    }
}

#[test]
fn length_growth_in_a_full_middle_chunk_invalidates_assembly() {
    let mut tree = Tree::root();
    tree.file(ROOT_FILE, 524_289, &[262_144, 262_144, 1], [9, 9]);
    patch(&mut tree.fs[4].reply, 8 + 262_144 + 12, 524_290);
    assert_eq!(
        tree.file_read(ROOT_PATH, 524_289, 7),
        Err(ListingError::Protocol(Error {
            procedure: Procedure::FetchData64,
            kind: ErrorKind::FetchObjectMismatch,
            field: "assembly extent",
        })),
    );
}

#[test]
fn repeated_directory_status_must_agree_before_kind_rights_or_data() {
    const DEEP: &[&[u8]] = &[b"mid.bin", b"big.bin", b"big.bin", b"small.txt"];
    for (word, value) in [(4, 1), (12, 4096), (16, 22)] {
        // The second visit is to the first directory of the path, then to a
        // later one.
        for (mut tree, again, path) in [(Tree::root(), ROOT, NESTED), (Tree::nested(), CHILD, DEEP)]
        {
            if again == ROOT {
                tree.directory(CHILD, ROOT);
            }
            patch_entry(&mut tree.fs.last_mut().unwrap().reply, 17, again);
            tree.status(again, 2, DIRECTORY_LENGTH, [0, 0]);
            patch(&mut tree.fs.last_mut().unwrap().reply, word, value);
            let sent = 2 + tree.fs.len();
            let directory = &path[..path.len() - 1];
            let expected = ListingError::Protocol(Error {
                procedure: Procedure::FetchStatus,
                kind: ErrorKind::FetchObjectMismatch,
                field: "directory extent",
            });
            assert_eq!(tree.file_read(directory, 40, sent), Err(expected));
            assert_eq!(tree.file_read(path, 40, sent), Err(expected));
            for crossed_at_publication in [false, true] {
                let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
                let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
                let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
                tree.queue(&script, 0);
                let refusal = if crossed_at_publication {
                    script.read(suspect());
                    ListingError::Publish(PublishError::Stale)
                } else {
                    expected
                };
                assert_eq!(owner.list_directory(&request, directory), Err(refusal));
                tree.assert_sent(&script, sent);
                assert_eq!(script.unread(), 0);
            }
        }
    }
}

#[test]
fn nested_listing_checks_its_final_extent_and_parent_entry() {
    for self_parent in [false, true] {
        let mut tree = Tree::root();
        tree.directory(CHILD, if self_parent { CHILD } else { ROOT });
        if !self_parent {
            patch(&mut tree.fs[3].reply, STATUS_START + 16, 22);
        }
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        tree.queue(&script, 0);
        let error = owner.list_directory(&request, &NESTED[..1]).unwrap_err();
        if self_parent {
            let ListingError::Directory(error) = error else {
                panic!("expected a directory error, got {error:?}");
            };
            assert_eq!(error.kind, DirErrorKind::SelfEntry);
        } else {
            assert_eq!(
                error,
                ListingError::Protocol(Error {
                    procedure: Procedure::FetchData64,
                    kind: ErrorKind::FetchObjectMismatch,
                    field: "planning extent",
                })
            );
        }
        tree.assert_sent(&script, 6);
        assert_eq!(script.unread(), 0);
    }
}

#[test]
fn maximum_depth_and_file_size_fit_the_call_budget() {
    let mut tree = Tree::root();
    let mut parent = ROOT;
    let first = [11, 101];
    patch_entry(&mut tree.fs[1].reply, 16, first);
    for vnode in 11..42 {
        let directory = [vnode, vnode + 90];
        tree.directory(directory, parent);
        patch_entry(
            &mut tree.fs.last_mut().unwrap().reply,
            16,
            [vnode + 1, vnode + 91],
        );
        parent = directory;
    }
    let mut path = [b"mid.bin".as_slice(); 32];
    path[31] = b"small.txt";
    let content = tree.file(NESTED_FILE, 4_194_304, &[262_144; 16], [9, 9]);
    assert_eq!(tree.file_read(&path, 4_194_304, 83), Ok(content));
}

#[test]
fn a_whole_file_version_change_keeps_the_connection() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    let mut tree = Tree::root();
    let content = tree.file(ROOT_FILE, 40, &[40], [9, 9]);
    let offset = 8 + content.len() + 16;
    let version = tree.fs[2].reply[16..20]
        .try_into()
        .map(u32::from_be_bytes)
        .unwrap();
    patch(&mut tree.fs[3].reply, offset, version + 1);
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    tree.queue(&script, 0);
    assert_eq!(
        owner.read_file(&request, ROOT_PATH, 40),
        Err(ListingError::Protocol(Error {
            procedure: Procedure::FetchData64,
            kind: ErrorKind::FetchObjectMismatch,
            field: "planning extent",
        }))
    );
    tree.assert_sent(&script, 6);
    patch(&mut tree.fs[3].reply, offset, version);
    script.would_block();
    tree.queue_location(&script, 0, 2);
    for step in 0..tree.fs.len() {
        tree.queue_fs(&script, step, u32::try_from(step + 5).unwrap(), 0);
    }
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    assert_eq!(owner.read_file(&request, ROOT_PATH, 40), Ok(content));
    assert_eq!(draw.calls(), 2);
}
