// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reference checks for the narrowed VL layouts and rules in sections 5.1 and 5.4.

#![cfg_attr(
    not(test),
    expect(
        clippy::unwrap_used,
        reason = "failed assertions in the fuzz oracle are findings"
    )
)]

use std::net::Ipv4Addr;

use ironafs_proto::vl::{GetAddrs, Lookup, LookupDiagnostics, Site, Version, VolumeEntry};
use ironafs_proto::{ErrorKind, ServerUuid, VolumeId};

use super::wire::{put_word, word, words};

use ErrorKind::{Offline, ReplyInvalid, VlEntryMismatch};

type Entry = (VolumeId, u32, Vec<Site>);

fn read_uuid(bytes: &[u8], start: usize, request: bool) -> Result<ServerUuid, ErrorKind> {
    let mut id = word(bytes, start).to_be_bytes().to_vec();
    for at in start + 1..start + 3 {
        id.extend(
            u16::try_from(word(bytes, at))
                .map_err(|_| ReplyInvalid)?
                .to_be_bytes(),
        );
    }
    for at in start + 3..start + 11 {
        let encoded = word(bytes, at).to_be_bytes();
        id.push(if request {
            u8::try_from(u32::from_be_bytes(encoded)).map_err(|_| ReplyInvalid)?
        } else {
            i8::try_from(i32::from_be_bytes(encoded))
                .map_err(|_| ReplyInvalid)?
                .to_be_bytes()[0]
        });
    }
    Ok(ServerUuid(id.try_into().unwrap()))
}

fn reply_uuid(id: ServerUuid) -> Vec<u8> {
    let (low, rest) = id.0.split_first_chunk::<4>().unwrap();
    let (mid, rest) = rest.split_first_chunk::<2>().unwrap();
    let (high, tail) = rest.split_first_chunk::<2>().unwrap();
    words(
        [
            u32::from_be_bytes(*low),
            u32::from(u16::from_be_bytes(*mid)),
            u32::from(u16::from_be_bytes(*high)),
        ]
        .into_iter()
        .chain(
            tail.iter().map(|&byte| {
                u32::from_be_bytes(i32::from(i8::from_be_bytes([byte])).to_be_bytes())
            }),
        ),
    )
}

pub(crate) fn address_frame(id: ServerUuid, address: Ipv4Addr) -> Vec<u8> {
    let mut bytes = reply_uuid(id);
    bytes.extend(words([1, 1, 1, u32::from(address)]));
    bytes
}

fn entry_name(bytes: &[u8]) -> Result<Vec<u8>, ErrorKind> {
    let mut name = Vec::new();
    for raw in (0..65).map(|at| word(bytes, at)) {
        match raw {
            0 => return Ok(name),
            1..=127 => name.push(u8::try_from(raw).unwrap()),
            _ => return Err(ReplyInvalid),
        }
    }
    Err(ReplyInvalid)
}

fn entry_reference(
    bytes: &[u8],
    name: &[u8],
    version: Version,
    unknown: &mut u8,
) -> Result<Entry, ErrorKind> {
    if bytes.len() != 1048 {
        return Err(ReplyInvalid);
    }
    if entry_name(bytes)? != name {
        return Err(VlEntryMismatch);
    }
    let count = word(bytes, 65);
    if count > 13 {
        return Err(ReplyInvalid);
    }
    let count = usize::try_from(count).unwrap();
    let flags: Vec<_> = (0..count).map(|row| word(bytes, 235 + row)).collect();
    *unknown = u8::try_from(
        flags
            .iter()
            .filter(|flag| ![0x14, 0x12, 0x32].contains(flag))
            .count(),
    )
    .unwrap();
    let entry_flags = word(bytes, 252);
    let released = entry_flags == 0x3000 && (flags == [0x14, 0x12] || flags == [0x14, 0x12, 0x12]);
    let writable = entry_flags == 0x1000 && (flags == [0x14] || flags == [0x14, 0x32]);
    let id = word(
        bytes,
        if version == Version::ReadWrite {
            248
        } else {
            249
        },
    );
    if id > 0x7fff_ffff {
        return Err(ReplyInvalid);
    }
    let servers: Vec<_> = (0..count)
        .map(|row| read_uuid(bytes, 66 + 11 * row, false))
        .collect::<Result<_, _>>()?;
    let candidates = match version {
        Version::ReadWrite if released || writable => 0..1,
        Version::ReadOnly if released => 1..count,
        _ => return Err(Offline),
    };
    if id == 0 {
        return Err(Offline);
    }
    let sites = servers
        .into_iter()
        .zip(flags)
        .enumerate()
        .filter_map(|(row, (server, flags))| {
            candidates.contains(&row).then_some(Site {
                row: row.try_into().unwrap(),
                server,
                flags,
            })
        })
        .collect();
    Ok((VolumeId(id), entry_flags, sites))
}

fn address_reference(bytes: &[u8], requested: ServerUuid) -> Result<Ipv4Addr, ErrorKind> {
    if bytes.len() != 60
        || (11..14).any(|at| word(bytes, at) != 1)
        || read_uuid(bytes, 0, false)? != requested
    {
        return Err(ReplyInvalid);
    }
    Ok(Ipv4Addr::from(word(bytes, 14)))
}

fn permitted(address: Ipv4Addr, loopback: bool) -> Option<Ipv4Addr> {
    let blocked = u32::from(address) < 0x0100_0000
        || address.is_multicast()
        || u32::from(address) >= 0xf000_0000
        || address.is_link_local()
        || (address.is_loopback() && !loopback);
    (!blocked).then_some(address)
}

#[track_caller]
pub(crate) fn check_address(bytes: &[u8], server: ServerUuid) -> Result<(), ErrorKind> {
    let request = GetAddrs::new(server);
    let encoded = request.encode().unwrap();
    assert_eq!(encoded.len(), 64);
    assert!((0..5).map(|at| word(&encoded, at)).eq([533, 4, 0, 0, 0]));
    assert_eq!(read_uuid(&encoded, 5, true), Ok(server));
    let expected = address_reference(bytes, server);
    let decoded = request.decode(bytes).map_err(|error| error.kind);
    assert_eq!(
        decoded.as_ref().map(|_| ()).map_err(|err| *err),
        expected.map(|_| ())
    );
    if let (Ok(reply), Ok(address)) = (decoded, expected) {
        for allow in [false, true] {
            assert_eq!(reply.usable(allow), permitted(address, allow));
        }
        assert_eq!(
            address_frame(
                read_uuid(&encoded, 5, true).unwrap(),
                reply.usable(true).unwrap_or(address)
            ),
            bytes
        );
    }
    expected.map(|_| ())
}

#[track_caller]
fn check_resolution(entry: VolumeEntry<'_>, sites: &[Site]) {
    let wire = entry.wire_record();
    let addresses = [
        Ipv4Addr::from(word(wire, 253)),
        Ipv4Addr::from(word(wire, 254)),
    ];
    let mut expected_requests = Vec::new();
    for site in sites {
        if !expected_requests.contains(&site.server) {
            expected_requests.push(site.server);
        }
    }
    for allow in [false, true] {
        for matching in [false, true] {
            let mut expected = [None; 2];
            let mut unusable = 0;
            for (slot, site) in expected.iter_mut().zip(sites) {
                let index = expected_requests
                    .iter()
                    .position(|id| *id == site.server)
                    .unwrap();
                *slot = matching
                    .then(|| permitted(*addresses.get(index).unwrap(), allow))
                    .flatten();
                unusable += u8::from(slot.is_none());
            }
            let mut asked = Vec::new();
            let mut diagnostics = LookupDiagnostics::default();
            let actual = entry.resolve(allow, &mut diagnostics, |request| {
                let index = asked.len();
                asked.push(request.server());
                let mut server = request.server();
                if !matching {
                    let [first, ..] = &mut server.0;
                    *first ^= 1;
                }
                GetAddrs::new(server).decode(&address_frame(server, *addresses.get(index).unwrap()))
            });
            assert_eq!(
                actual.map_err(|error| error.kind),
                if expected == [None; 2] {
                    Err(Offline)
                } else {
                    Ok(expected)
                }
            );
            assert_eq!(asked, expected_requests);
            assert_eq!(diagnostics.site_unusable, unusable);
        }
    }
}

#[track_caller]
fn check_entry_encoding(bytes: &[u8], name: &[u8], version: Version, entry: VolumeEntry<'_>) {
    // Re-encode the selected entry. The unselected ID and unused rows
    // may vary independently of that selection.
    let name_wire = words(name.iter().copied().map(u32::from).chain([0]));
    assert_eq!(bytes.get(..name_wire.len()), Some(name_wire.as_slice()));
    let id = if version == Version::ReadWrite {
        248
    } else {
        249
    };
    assert_eq!(
        bytes.get(id * 4..id * 4 + 4),
        Some(entry.volume.0.to_be_bytes().as_slice())
    );
    assert_eq!(
        bytes.get(252 * 4..253 * 4),
        Some(entry.flags.to_be_bytes().as_slice())
    );
    let first = usize::from(version == Version::ReadOnly);
    let count = usize::try_from(word(bytes, 65)).unwrap();
    let mut selected = entry.sites();
    for row in 0..count {
        let at = 66 + row * 11;
        let start = at * 4;
        let flag = word(bytes, 235 + row);
        let site = if row >= first && (version == Version::ReadOnly || row == 0) {
            selected.next().unwrap()
        } else {
            Site {
                row: row.try_into().unwrap(),
                server: read_uuid(bytes, at, false).unwrap(),
                flags: flag,
            }
        };
        assert_eq!(
            bytes.get(start..start + 44),
            Some(reply_uuid(site.server).as_slice())
        );
        assert_eq!(site.flags.to_be_bytes(), flag.to_be_bytes());
    }
    assert_eq!(selected.next(), None);

    let mut changed = bytes.to_vec();
    let other_id = if id == 248 { 249 } else { 248 };
    for at in (name.len() + 1..65)
        .chain(66 + 11 * count..235)
        .chain(235 + count..248)
        .chain([other_id, 250, 251])
        .chain(253..262)
    {
        put_word(&mut changed, at, !word(bytes, at));
    }
    let actual = Lookup::new(name, name, version)
        .unwrap()
        .decode(&changed, &mut LookupDiagnostics::default())
        .unwrap()
        .entry
        .unwrap();
    assert_eq!((actual.volume, actual.flags), (entry.volume, entry.flags));
    assert!(actual.sites().eq(entry.sites()));
}

#[track_caller]
pub(crate) fn check_entry(bytes: &[u8], name: &[u8], version: Version) -> Result<(), ErrorKind> {
    let request = Lookup::new(name, name, version).unwrap();
    let encoded = request.encode().unwrap();
    assert_eq!(encoded.len(), 8 + name.len().next_multiple_of(4));
    assert_eq!(word(&encoded, 0), 527);
    let name_end = 8 + usize::try_from(word(&encoded, 1)).unwrap();
    assert_eq!(encoded.get(8..name_end), Some(name));
    assert!(
        encoded
            .get(name_end..)
            .unwrap()
            .iter()
            .all(|byte| *byte == 0)
    );

    let mut unknown = 0;
    let expected = entry_reference(bytes, name, version, &mut unknown);
    let mut diagnostics = LookupDiagnostics::default();
    let actual = request
        .decode(bytes, &mut diagnostics)
        .map_err(|error| error.kind);
    assert_eq!(
        actual
            .as_ref()
            .map(|reply| (reply.read_write_id, reply.read_only_id))
            .map_err(|error| *error),
        match &expected {
            Ok(_) | Err(Offline) => Ok((VolumeId(word(bytes, 248)), word(bytes, 249))),
            Err(error) => Err(*error),
        }
    );
    let actual = actual.and_then(|reply| reply.entry.map_err(|error| error.kind));
    assert_eq!(
        actual.map(|entry| (entry.volume, entry.flags, entry.sites().collect())),
        expected
    );
    assert_eq!(diagnostics.site_unknown_flags, unknown);
    if let (Ok(entry), Ok((_, _, sites))) = (actual, &expected) {
        assert_eq!(entry.wire_record().as_slice(), bytes);
        check_entry_encoding(bytes, name, version, entry);
        check_resolution(entry, sites);
    }
    expected.map(|_| ())
}

#[track_caller]
pub(crate) fn check(bytes: &[u8]) {
    let input_name = (bytes.len() == 1048)
        .then(|| entry_name(bytes).ok())
        .flatten();
    let name = input_name
        .as_deref()
        .filter(|name| !name.is_empty() && !name.contains(&b'/'))
        .unwrap_or(b"vol.demo");
    for version in [Version::ReadWrite, Version::ReadOnly] {
        let _ = check_entry(bytes, name, version);
        let _ = check_entry(bytes, b"vol.demo", version);
    }
    let input_id = bytes
        .first_chunk::<16>()
        .copied()
        .map_or(ServerUuid([0; 16]), ServerUuid);
    let _ = check_address(bytes, input_id);
    if bytes.len() == 60
        && let Ok(id) = read_uuid(bytes, 0, false)
    {
        let _ = check_address(bytes, id);
    }
}
