// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! File identity requests and range replies through the direct owner.

use super::super::fixture::SERVER;
use ironafs_client::{ListingRequest, Located, Owner};

use ironafs_proto::{
    Aborted, DataVersion, Decision, FileId, ObjectKind, Operation, Uniquifier, Vnode, VolumeId,
};

use super::*;

mod held;

const READ_VERSION: DataVersion = DataVersion(21);
const FILE_LENGTH: u32 = 2 * CHUNK + 5;

fn fid([vnode, unique]: [u32; 2]) -> FileId {
    FileId {
        volume: VolumeId(VOLUME),
        vnode: Vnode(vnode),
        uniquifier: Uniquifier(unique),
    }
}

#[track_caller]
fn run<T>(
    tree: &Tree,
    sent: usize,
    read: impl FnOnce(&mut Owner<'_, Script>, &ListingRequest<'_>) -> T,
) -> T {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    tree.queue(&script, 0);
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    let result = read(&mut owner, &request);
    tree.assert_sent(&script, sent);
    result
}

#[track_caller]
fn located<T>(result: Located<T>) -> T {
    assert_eq!(result.volume, VolumeId(VOLUME));
    assert_eq!(result.server, SERVER);
    result.value
}

fn ranged(length: u32, spans: &[(u32, u32, u32)]) -> Tree {
    let mut tree = Tree::new();
    tree.status(ROOT_FILE, 1, length, [9, 9]);
    let status = tree.fs[0].reply.clone();
    for &(offset, wanted, count) in spans {
        tree.span(ROOT_FILE, offset, wanted, count, &status);
    }
    tree
}

#[test]
fn identity_status_matches_the_requested_object_and_fresh_site() {
    let mut tree = Tree::new();
    tree.status(NESTED_FILE, 1, 49, [0, 0]);
    let (id, status) = located(run(&tree, 3, |owner, request| {
        owner.status_by_id(request, fid(NESTED_FILE)).unwrap()
    }));
    assert_eq!(id, fid(NESTED_FILE));
    assert_eq!(status.kind(), ObjectKind::File);
    assert_eq!(status.extent(), Some((49, READ_VERSION)));
}

#[test]
fn identity_directory_returns_entries_and_the_data_status() {
    let mut tree = Tree::new();
    tree.directory(CHILD, ROOT);
    patch(&mut tree.fs[0].reply, 28, 1);
    let (directory, status) = located(run(&tree, 4, |owner, request| {
        owner.list_by_id(request, fid(CHILD)).unwrap()
    }));
    assert_eq!(status.extent(), Some((2048, READ_VERSION)));
    assert_eq!(status.kind(), ObjectKind::Directory);
    assert_eq!(
        status.grants().decision(Operation::ReadDirectory),
        Decision::Granted
    );
    assert_eq!(
        directory
            .entries()
            .map(|entry| entry.name.to_vec())
            .collect::<Vec<_>>(),
        names()
    );
    assert_eq!(
        directory.lookup(b"small.txt").unwrap().unwrap().id,
        fid(NESTED_FILE)
    );
}

#[test]
fn identity_directory_extent_change_refuses_listing_and_lookup() {
    let mut tree = Tree::root();
    patch(&mut tree.fs[1].reply, STATUS_START + 16, 22);
    let expected = ListingError::Protocol(Error {
        procedure: Procedure::FetchData64,
        kind: ErrorKind::FetchObjectMismatch,
        field: "planning extent",
    });
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    tree.queue(&script, 0);
    assert_eq!(
        owner.list_by_id(&request, fid(ROOT)).unwrap_err().error,
        expected
    );
    tree.assert_sent(&script, 4);
    script.would_block();
    tree.queue_location(&script, 0, 2);
    tree.queue_fs(&script, 0, 3, 0);
    assert_eq!(
        owner
            .status_by_id(&request, fid(ROOT))
            .unwrap()
            .value
            .1
            .kind(),
        ironafs_proto::ObjectKind::Directory
    );
    assert_eq!(draw.calls(), 2);
    run(&tree, 4, |owner, request| {
        assert_eq!(
            owner
                .lookup_by_id(request, fid(ROOT), b"small.txt")
                .unwrap_err()
                .error,
            expected
        );
    });
}

#[test]
fn identity_lookup_distinguishes_child_absence_link_and_authority() {
    let mut tree = Tree::new();
    tree.directory(CHILD, ROOT);
    tree.status(NESTED_FILE, 1, 40, [0, 0]);
    let (child, status) = located(run(&tree, 5, |owner, request| {
        owner
            .lookup_by_id(request, fid(CHILD), b"small.txt")
            .unwrap()
    }))
    .unwrap();
    assert_eq!(
        (child, status.extent()),
        (fid(NESTED_FILE), Some((40, READ_VERSION)))
    );
    assert_eq!(
        located(run(&tree, 4, |owner, request| {
            owner.lookup_by_id(request, fid(CHILD), b"missing").unwrap()
        })),
        None
    );
    patch(&mut tree.fs[2].reply, 4, 3);
    assert_eq!(
        run(&tree, 5, |owner, request| {
            owner
                .lookup_by_id(request, fid(CHILD), b"small.txt")
                .unwrap_err()
                .error
        }),
        ListingError::LinkOrMount
    );

    for (masks, sent, error) in [
        ([1, 1], 3, ListingError::Denied(Procedure::FetchStatus)),
        ([9, 1], 4, ListingError::Undecided),
    ] {
        let mut tree = Tree::new();
        tree.directory(CHILD, ROOT);
        let start = if sent == 3 { 0 } else { STATUS_START };
        patch(&mut tree.fs[sent - 3].reply, start + 28, masks[0]);
        patch(&mut tree.fs[sent - 3].reply, start + 32, masks[1]);
        run(&tree, sent, |owner, request| {
            assert_eq!(
                owner
                    .lookup_by_id(request, fid(CHILD), b"missing")
                    .unwrap_err()
                    .error,
                error
            );
        });
        run(&tree, sent, |owner, request| {
            assert_eq!(
                owner.list_by_id(request, fid(CHILD)).unwrap_err().error,
                error
            );
        });
    }
}

#[test]
fn identity_lookup_refuses_invalid_components_unsent() {
    let tree = Tree::root();
    for (name, expected) in [
        (&b""[..], ListingError::EmptyComponent),
        (b".", ListingError::DotComponent),
        (b"..", ListingError::DotDotComponent),
        (b"\0", ListingError::NulInComponent),
        (b"a\0b", ListingError::NulInComponent),
        (b"/", ListingError::SlashInComponent),
        (b"a/b", ListingError::SlashInComponent),
    ] {
        run(&tree, 0, |owner, request| {
            assert_eq!(
                owner
                    .lookup_by_id(request, fid(ROOT), name)
                    .unwrap_err()
                    .error,
                expected,
                "{name:?}"
            );
        });
    }
}

#[test]
fn identity_operations_stop_before_resolving_a_different_volume() {
    let tree = Tree::new();
    let wrong = FileId {
        volume: VolumeId(VOLUME + 1),
        ..fid(ROOT)
    };
    for operation in 0..4 {
        run(&tree, 1, |owner, request| {
            let error = match operation {
                0 => owner.status_by_id(request, wrong).unwrap_err().error,
                1 => owner.list_by_id(request, wrong).unwrap_err().error,
                2 => {
                    owner
                        .lookup_by_id(request, wrong, b"small.txt")
                        .unwrap_err()
                        .error
                }
                _ => {
                    owner
                        .read_range_by_id(request, wrong, 0, 1)
                        .unwrap_err()
                        .error
                }
            };
            assert_eq!(error, ListingError::VolumeMismatch);
        });
    }
}

#[test]
fn identity_operations_refuse_invalid_file_ids_unsent() {
    let tree = Tree::new();
    for (volume, kind) in [
        (0, ErrorKind::RequestInvalid),
        (1 << 31, ErrorKind::RangeNotSupported),
        (u32::MAX, ErrorKind::RangeNotSupported),
    ] {
        let id = FileId {
            volume: VolumeId(volume),
            ..fid(ROOT)
        };
        let expected = ListingError::Protocol(Error {
            procedure: Procedure::FetchStatus,
            kind,
            field: "fid.volume",
        });
        for operation in ["status", "list", "lookup", "read range"] {
            run(&tree, 0, |owner, request| {
                let error = match operation {
                    "status" => owner.status_by_id(request, id).unwrap_err().error,
                    "list" => owner.list_by_id(request, id).unwrap_err().error,
                    "lookup" => {
                        owner
                            .lookup_by_id(request, id, b"small.txt")
                            .unwrap_err()
                            .error
                    }
                    _ => owner.read_range_by_id(request, id, 0, 1).unwrap_err().error,
                };
                assert_eq!(error, expected, "{operation}, volume {volume}");
            });
        }
    }
}

#[test]
fn identity_volume_is_compared_before_the_verdict_on_sites() {
    const READ_WRITE_ID: usize = 4 * 248;
    const ENTRY_FLAGS: usize = 4 * 252;
    let offline = ListingError::Protocol(Error {
        procedure: Procedure::GetEntryByName,
        kind: ErrorKind::Offline,
        field: "site flags",
    });
    for (recorded, expected) in [
        (VOLUME, offline),
        (VOLUME + 1, ListingError::VolumeMismatch),
        (0, offline),
    ] {
        let mut tree = Tree::new();
        patch(&mut tree.root.replies[0], READ_WRITE_ID, recorded);
        patch(&mut tree.root.replies[0], ENTRY_FLAGS, 0);
        let error = run(&tree, 1, |owner, request| {
            owner.status_by_id(request, fid(ROOT)).unwrap_err().error
        });
        assert_eq!(error, expected, "recorded id {recorded}");
    }
}

#[test]
fn identity_lookup_refuses_invalid_location_before_using_ids() {
    use ErrorKind::{ReplyInvalid, VlEntryMismatch};

    let excess_rows = [
        0x14, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12,
    ];
    for (entry_flags, flags) in [
        (0x1000, &[0x14][..]),
        (0, &[0x14][..]),
        (0x1000, &[0x14, 0x12][..]),
        (0x3000, &[0x14][..]),
        (0x3000, &[0x14, 0x32][..]),
        (0x7000, &[0x14, 0x12][..]),
        (u32::MAX, &[0x14, 0x12][..]),
        (0x3000, &[0x12, 0x14][..]),
        (0x3000, &[0x16, 0x12][..]),
        (0x3000, &[0x14, 0x16][..]),
        (0x3000, &[][..]),
        (0x3000, &[0x16; 13][..]),
    ]
    .into_iter()
    .chain((4..=13).map(|count| (0x3000, &excess_rows[..count])))
    {
        let mut tree = Tree::new();
        let wire = &mut tree.root.replies[0];
        patch(wire, 4 * 65, u32::try_from(flags.len()).unwrap());
        patch(wire, 4 * 248, VOLUME + 1);
        patch(wire, 4 * 252, entry_flags);
        for (row, &flag) in flags.iter().enumerate() {
            patch(wire, 4 * (235 + row), flag);
        }
        let wire = wire.clone();
        let mut invalid = Vec::new();
        for (word, value, kind, field) in [
            (0, 128, ReplyInvalid, "name words"),
            (0, u32::from(b'x'), VlEntryMismatch, "name"),
            (65, 14, ReplyInvalid, "site count"),
            (248, 1 << 31, ReplyInvalid, "volume id"),
        ] {
            let mut frame = wire.clone();
            patch(&mut frame, 4 * word, value);
            invalid.push((frame, kind, field));
        }
        let mut unterminated = wire.clone();
        for word in tree.root.name.len()..65 {
            patch(&mut unterminated, 4 * word, u32::from(b'x'));
        }
        invalid.push((unterminated, ReplyInvalid, "name words"));
        for row in 0..flags.len() {
            for (word, value) in [(1, 65_536), (2, 65_536), (3, 128), (10, 0xffff_ff7f)] {
                for recorded in [0, VOLUME + 1] {
                    let mut frame = wire.clone();
                    patch(&mut frame, 4 * 248, recorded);
                    patch(&mut frame, 4 * (66 + 11 * row + word), value);
                    invalid.push((frame, ReplyInvalid, "identity"));
                }
            }
        }
        for len in [1047, 1049] {
            let mut frame = wire.clone();
            frame.resize(len, 0);
            invalid.push((frame, ReplyInvalid, "reply"));
        }
        for (frame, kind, field) in invalid {
            tree.root.replies[0] = frame;
            run(&tree, 1, |owner, request| {
                assert_eq!(
                    owner.status_by_id(request, fid(ROOT)).unwrap_err().error,
                    ListingError::Protocol(Error {
                        procedure: Procedure::GetEntryByName,
                        kind,
                        field,
                    }),
                    "{entry_flags:x}, {flags:x?}"
                );
            });
        }
    }
}

#[test]
fn identity_requests_resolve_afresh_using_the_same_connections() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    let mut tree = Tree::new();
    tree.status(NESTED_FILE, 1, 49, [0, 0]);
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    tree.queue(&script, 0);
    assert_eq!(
        located(owner.status_by_id(&request, fid(NESTED_FILE)).unwrap())
            .1
            .extent(),
        Some((49, READ_VERSION))
    );
    let mut changed = Tree::new();
    changed.status(NESTED_FILE, 1, 50, [0, 0]);
    script.would_block();
    changed.queue_location(&script, 0, 2);
    changed.queue_fs(&script, 0, 2, 0);
    assert_eq!(
        located(owner.status_by_id(&request, fid(NESTED_FILE)).unwrap())
            .1
            .extent(),
        Some((50, READ_VERSION))
    );
    assert_eq!(draw.calls(), 2);
}

type RangeCase<'a> = (u32, u64, u64, u32, &'a [(u32, u32, u32)]);

#[test]
fn identity_range_fetches_exact_spans_and_clips_at_eof() {
    let proof = [(0, 1, 1)];
    let cases: &[RangeCase<'_>] = &[
        (FILE_LENGTH, 17, 1, 1, &[(17, 1, 1)]),
        (FILE_LENGTH, 8_192, 8_192, 8_192, &[(8_192, 8_192, 8_192)]),
        (FILE_LENGTH, 17, 8_193, 8_193, &[(17, 8_193, 8_193)]),
        (FILE_LENGTH, 262_143, 2, 2, &[(262_143, 2, 2)]),
        (FILE_LENGTH, 524_290, 8_192, 3, &[(524_290, 3, 3)]),
        (FILE_LENGTH, 524_293, 8_192, 0, &proof),
        (FILE_LENGTH, 524_294, 8_192, 0, &proof),
        (FILE_LENGTH, u64::MAX, 8_192, 0, &proof),
        (FILE_LENGTH, 8_192, 0, 0, &proof),
        (0, 0, 8_192, 0, &[(0, 1, 0)]),
        (65_536, 8_192, 8_192, 8_192, &[(8_192, 8_192, 8_192)]),
        (
            1_310_720,
            17,
            1_048_576,
            1_048_576,
            &[
                (17, CHUNK, CHUNK),
                (262_161, CHUNK, CHUNK),
                (524_305, CHUNK, CHUNK),
                (786_449, CHUNK, CHUNK),
            ],
        ),
        (2_147_221_504, 2_147_221_502, 6, 2, &[(2_147_221_502, 2, 2)]),
        (2_147_221_504, 2_147_221_503, 1, 1, &[(2_147_221_503, 1, 1)]),
    ];
    for &(length, offset, requested, returned, pieces) in cases {
        let tree = ranged(length, pieces);
        let (bytes, status) = located(run(&tree, 3 + pieces.len(), |owner, request| {
            owner
                .read_range_by_id(request, fid(ROOT_FILE), offset, requested)
                .unwrap()
        }));
        let expected: Vec<_> = (0..returned)
            .map(|index| u8::try_from(1 + (offset + u64::from(index)) % 251).unwrap())
            .collect();
        assert_eq!(
            bytes, expected,
            "range {offset}+{requested} at length {length}"
        );
        assert_eq!(status.extent(), Some((u64::from(length), READ_VERSION)));
    }
}

#[test]
fn identity_range_checks_both_size_caps_before_data() {
    for (file, length, sent, field) in [
        (40, 1_048_577, 0, "range length"),
        (2_147_221_505, 1, 3, "object length"),
    ] {
        let tree = ranged(file, &[]);
        assert_eq!(
            run(&tree, sent, |owner, request| {
                owner
                    .read_range_by_id(request, fid(ROOT_FILE), 0, length)
                    .unwrap_err()
                    .error
            }),
            ListingError::Plan(Error {
                procedure: Procedure::FetchData64,
                kind: ErrorKind::RangeNotSupported,
                field
            })
        );
    }
    let mut unqualified = ranged(2_147_221_505, &[]);
    patch(&mut unqualified.fs[0].reply, 64, 1);
    assert_eq!(
        run(&unqualified, 3, |owner, request| {
            owner
                .read_range_by_id(request, fid(ROOT_FILE), 0, 1)
                .unwrap_err()
                .error
        }),
        ListingError::Plan(Error {
            procedure: Procedure::FetchData64,
            kind: ErrorKind::ReplyInvalid,
            field: "planning extent",
        })
    );
    let tree = ranged(40, &[(0, 40, 40)]);
    assert_eq!(
        located(run(&tree, 4, |owner, request| {
            owner
                .read_range_by_id(request, fid(ROOT_FILE), 0, 1_048_576)
                .unwrap()
        }))
        .0
        .len(),
        40
    );
}

#[test]
fn identity_range_rejects_growth_shrinkage_and_version_change_at_each_span() {
    const LENGTH: u32 = FILE_LENGTH;
    for index in [1, 2] {
        for (word, value) in [(12, LENGTH + 1), (12, LENGTH - 1), (16, 22)] {
            let mut tree = ranged(LENGTH, &[(17, CHUNK, CHUNK), (262_161, 2, 2)]);
            let tail = tree.fs[index].reply.len() - 120;
            patch(&mut tree.fs[index].reply, tail + word, value);
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
            let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
            tree.queue_location(&script, 0, 0);
            for step in 0..=index {
                tree.queue_fs(&script, step, u32::try_from(step + 1).unwrap(), 0);
            }
            let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
            assert_eq!(
                owner
                    .read_range_by_id(&request, fid(ROOT_FILE), 17, u64::from(CHUNK) + 2)
                    .unwrap_err()
                    .error,
                ListingError::Protocol(Error {
                    procedure: Procedure::FetchData64,
                    kind: ErrorKind::FetchObjectMismatch,
                    field: "planning extent",
                })
            );
            tree.assert_sent(&script, index + 3);
            script.would_block();
            tree.queue_location(&script, 0, 2);
            tree.queue_fs(&script, 0, u32::try_from(index + 2).unwrap(), 0);
            let status = owner.status_by_id(&request, fid(ROOT_FILE)).unwrap();
            assert_eq!(
                status.value.1.extent(),
                Some((u64::from(LENGTH), READ_VERSION))
            );
            assert_eq!(draw.calls(), 2);
        }
    }
}

#[test]
fn identity_empty_range_still_reports_the_raw_data_refusal() {
    for (file, offset, length, count) in [
        (40, 0, 0, 1),
        (40, 40, 1, 1),
        (40, 41, 1, 1),
        (40, 0, 1, 1),
        (0, 0, 1, 0),
    ] {
        let tree = ranged(file, &[(0, 1, count)]);
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        tree.queue_location(&script, 0, 0);
        tree.queue_fs(&script, 0, 1, 0);
        let (source, service, connection) = endpoint(2);
        script.read_at(
            source,
            crate::script::LOCAL,
            false,
            packet(
                [42, connection, 2, 0, 7],
                4,
                0,
                service,
                &13_u32.to_be_bytes(),
            ),
        );
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        let error = owner
            .read_range_by_id(&request, fid(ROOT_FILE), offset, length)
            .unwrap_err()
            .error;
        assert_eq!(
            error,
            ListingError::Aborted(Aborted::matched(Procedure::FetchData64, 13))
        );
        tree.assert_sent(&script, 4);
    }
}

#[derive(Clone, Copy, Debug)]
enum Read {
    Status,
    Directory,
    Child,
    Absent,
    Range,
}

impl Read {
    fn tree(self) -> Tree {
        match self {
            Self::Status => {
                let mut tree = Tree::new();
                tree.status(ROOT_FILE, 1, 40, [9, 9]);
                tree
            }
            Self::Directory | Self::Absent => Tree::root(),
            Self::Child => {
                let mut tree = Tree::root();
                tree.status(ROOT_FILE, 1, 40, [9, 9]);
                tree
            }
            Self::Range => ranged(FILE_LENGTH, &[(262_143, CHUNK, CHUNK), (524_287, 2, 2)]),
        }
    }

    fn request(
        self,
        owner: &mut Owner<'_, Script>,
        request: &ListingRequest<'_>,
    ) -> Result<(), ListingError> {
        match self {
            Self::Status => owner.status_by_id(request, fid(ROOT_FILE)).map(|_| ()),
            Self::Directory => owner.list_by_id(request, fid(ROOT)).map(|_| ()),
            Self::Child => owner
                .lookup_by_id(request, fid(ROOT), b"small.txt")
                .map(|_| ()),
            Self::Absent => owner
                .lookup_by_id(request, fid(ROOT), b"missing")
                .map(|_| ()),
            Self::Range => owner
                .read_range_by_id(
                    request,
                    fid(ROOT_FILE),
                    u64::from(CHUNK) - 1,
                    u64::from(CHUNK) + 2,
                )
                .map(|_| ()),
        }
        .map_err(|failure| failure.error)
    }
}

const READS: [Read; 5] = [
    Read::Status,
    Read::Directory,
    Read::Child,
    Read::Absent,
    Read::Range,
];

#[test]
fn identity_read_fences_cancel_deadline_doubt_and_clock_at_each_reply() {
    for read in READS {
        let tree = read.tree();
        let replies = tree.fs.iter().map(|exchange| {
            let procedure = if exchange.request[..4] == 132_u32.to_be_bytes() {
                Procedure::FetchStatus
            } else {
                Procedure::FetchData64
            };
            (Some(procedure), exchange.reply.len().div_ceil(1416))
        });
        let steps = [
            (Some(Procedure::GetEntryByName), 1),
            (Some(Procedure::GetAddrs), 1),
        ]
        .into_iter()
        .chain(replies)
        .chain([(None, 1)]);
        let mut packet_number = 0;
        for (step, (procedure, packets)) in steps.enumerate() {
            packet_number += packets;
            for (effect, cause, refusal) in REPLY_FAULTS {
                let (time, draw, cell, script) =
                    (Rc::new(Time::new()), Draw::new(), cell(), driver());
                let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
                let cancel = Arc::new(Flag::default());
                tree.queue(&script, 0);
                let request = inputs(&time, &tree.root, cancel.clone());
                time.advance(Duration::from_millis(10));
                fault_on_read(&script, packet_number, effect, time.clone(), cancel);
                let expected = if let Some(procedure) = procedure {
                    ListingError::NoReply(procedure, cause)
                } else {
                    ListingError::Publish(PublishError::Refused(refusal))
                };
                assert_eq!(
                    read.request(&mut owner, &request),
                    Err(expected),
                    "{read:?}, reply {step}, effect {effect}"
                );
                tree.assert_sent(&script, (step + 1).min(2 + tree.fs.len()));
            }
        }
    }
}

#[test]
fn identity_read_crossings_at_each_reply_keep_all_tickets_at_publication() {
    for read in READS {
        let tree = read.tree();
        let publication = 2 + tree.fs.len();
        for step in 0..=publication {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
            let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
            for (index, call) in [1, 2].into_iter().enumerate() {
                if step == index {
                    script.read(suspect());
                }
                tree.root.queue(&script, index, call);
            }
            let mut sent = Vec::new();
            let mut number = 1;
            let mut expected = Ok(());
            let mut requests = publication;
            for (index, exchange) in tree.fs.iter().enumerate() {
                let crossed = step == index + 2;
                if crossed {
                    script.read(suspect());
                }
                tree.queue_fs(&script, index, number, 0);
                sent.push((index, number));
                number += 1;
                if crossed {
                    if exchange.request[..4] == 132_u32.to_be_bytes() {
                        tree.queue_fs(&script, index, number, 0);
                        sent.push((index, number));
                        number += 1;
                        requests += 1;
                        if index > 0 {
                            expected = Err(ListingError::Publish(PublishError::Stale));
                        }
                    } else {
                        expected = Err(ListingError::Stale(Procedure::FetchData64));
                        requests = step + 1;
                    }
                }
            }
            if step == publication {
                script.read(suspect());
                expected = Err(ListingError::Publish(PublishError::Stale));
            }
            let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
            assert_eq!(
                read.request(&mut owner, &request),
                expected,
                "{read:?}, reply {step}"
            );
            tree.assert_calls(&script, sent, requests);
        }
    }
}

#[test]
fn read_only_incarnation_evidence_is_bounded_and_requires_a_decoded_entry() {
    for (raw_id, known) in [
        (0, None),
        (0x7fff_ffff, Some(VolumeId(0x7fff_ffff))),
        (0x8000_0000, None),
    ] {
        for entry in ["accepted", "offline", "invalid"] {
            let mut tree = Tree::new();
            tree.status(ROOT_FILE, 1, 40, [0, 0]);
            patch(&mut tree.root.replies[0], 996, raw_id);
            if entry == "offline" {
                patch(&mut tree.root.replies[0], 992, 0);
            } else if entry == "invalid" {
                patch(&mut tree.root.replies[0], 992, 0x8000_0000);
            }
            let sent = if entry == "accepted" { 3 } else { 1 };
            let result = run(&tree, sent, |owner, request| {
                owner.status_by_id(request, fid(ROOT_FILE))
            });
            match entry {
                "accepted" => assert_eq!(result.unwrap().read_only_id, known),
                "offline" => assert_eq!(result.unwrap_err().evidence.unwrap().read_only_id, known),
                _ => {
                    let failure = result.unwrap_err();
                    assert_eq!(
                        failure.error,
                        ListingError::Protocol(Error {
                            procedure: Procedure::GetEntryByName,
                            kind: ErrorKind::ReplyInvalid,
                            field: "volume id",
                        })
                    );
                    assert_eq!(failure.evidence, None);
                }
            }
        }
    }
}
