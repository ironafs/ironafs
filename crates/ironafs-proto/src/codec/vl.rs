// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Volume-name lookup, whole site flag combinations and UUID address lookup.

use alloc::vec::Vec;
use core::net::Ipv4Addr;

use ironafs_xdr::{Cap, Classified, Encode, Encoder, Message, MessageType, Sizer};

use crate::{Error, ErrorKind, Procedure, ServerUuid, VolumeId};

use super::{encode_words, fixed_reply};

/// The volume location service's Rx service identifier.
pub const SERVICE_ID: u16 = 52;
/// The volume location service's UDP port.
pub const PORT: u16 = 7003;

const ENTRY: Procedure = Procedure::GetEntryByName;
const ADDRS: Procedure = Procedure::GetAddrs;
const SITE_MAX: usize = 13;
const PER_LOOKUP_MAX: usize = 8;
const ENTRY_SIZE: usize = 1_048;
const ENTRY_NAME_WORDS: usize = 65;
const ENTRY_LOCATION_WORDS: usize = ENTRY_SIZE / 4 - ENTRY_NAME_WORDS;
const UUID_WORDS: usize = 11;
const ENTRY_SITE_WORDS: usize = SITE_MAX * UUID_WORDS;
const ENTRY_UNINTERPRETED_SITE_WORDS: usize = 26;
const MAX_SELECTED_VOLUME_ID: u32 = (1 << 31) - 1;
const ENTRY_CAP: u32 = 4_096;
const ENTRY_REQUEST_CAP: u32 = 128;
const ADDRS_SIZE: usize = 60;
const ADDRS_CAP: u32 = 2_048;
const ADDRS_REQUEST_CAP: u32 = 256;

const NAME_CAP: Cap = Cap {
    name: "vl.get_entry_by_name.request.name",
    bound: None,
    bytes: 64,
};

/// The two volume versions that can be selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// The writable volume.
    ReadWrite,
    /// A released read-only volume.
    ReadOnly,
}

/// Bounded diagnostics from qualifying and resolving one lookup's sites.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LookupDiagnostics {
    /// The number of active rows carrying an unrecognised flag word.
    pub site_unknown_flags: u8,
    /// The number of selected rows without a usable address.
    pub site_unusable: u8,
}

/// A canonical volume-name lookup with a namespace-selected version.
///
/// The namespace supplies the expected base name after parsing any suffix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lookup<'a> {
    name: &'a [u8],
    base: &'a [u8],
    version: Version,
}

impl<'a> Lookup<'a> {
    /// Cap to pass to the transport for the request.
    pub const REQUEST_CAP: u32 = ENTRY_REQUEST_CAP;
    /// Cap to pass to the transport for the reply.
    pub const REPLY_CAP: u32 = ENTRY_CAP;

    /// Checks the wire name and its expected base name.
    ///
    /// # Errors
    ///
    /// Returns a name error if either name falls outside the supported profile.
    pub fn new(name: &'a [u8], base: &'a [u8], version: Version) -> Result<Self, Error> {
        for value in [name, base] {
            if !valid_volume_name(value) {
                return Err(ENTRY.error(ErrorKind::NameInvalid, "name"));
            }
        }
        Ok(Self {
            name,
            base,
            version,
        })
    }

    /// Encodes the volume name with XDR's canonical zero fill.
    ///
    /// # Errors
    ///
    /// Returns a request error if encoding fails.
    pub fn encode(self) -> Result<Vec<u8>, Error> {
        ironafs_xdr::encode(&self).map_err(|_| ENTRY.error(ErrorKind::RequestInvalid, "name"))
    }

    /// Decodes the IDs and qualifies sites for this lookup's version.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid reply or a mismatched name. A reply
    /// that passes validation but has no qualified site carries an offline
    /// error in its entry.
    pub fn decode<'b>(
        self,
        bytes: &'b [u8],
        diagnostics: &mut LookupDiagnostics,
    ) -> Result<LookupReply<'b>, Error> {
        let frame = fixed_reply::<ENTRY_SIZE, ENTRY_CAP>(bytes, ENTRY)?;
        let (words, _) = frame.as_chunks::<4>();
        let (name, rest) = words
            .split_first_chunk::<ENTRY_NAME_WORDS>()
            .ok_or_else(|| ENTRY.error(ErrorKind::ReplyInvalid, "name"))?;
        check_name(name, self.base)?;
        let location = rest
            .try_into()
            .map_err(|_| ENTRY.error(ErrorKind::ReplyInvalid, "reply"))?;
        let (count, rest) = rest
            .split_first()
            .ok_or_else(|| ENTRY.error(ErrorKind::ReplyInvalid, "site count"))?;
        let count = usize::try_from(u32::from_be_bytes(*count))
            .ok()
            .filter(|count| *count <= SITE_MAX)
            .ok_or_else(|| ENTRY.error(ErrorKind::ReplyInvalid, "site count"))?;
        let (identities, rest) = rest
            .split_first_chunk::<ENTRY_SITE_WORDS>()
            .ok_or_else(|| ENTRY.error(ErrorKind::ReplyInvalid, "site identities"))?;
        let (flags, ids) = rest
            .get(ENTRY_UNINTERPRETED_SITE_WORDS..)
            .and_then(<[_]>::split_first_chunk::<SITE_MAX>)
            .ok_or_else(|| ENTRY.error(ErrorKind::ReplyInvalid, "site flags"))?;
        let [rw, ro, _, _, entry_flags, ..] = ids else {
            return Err(ENTRY.error(ErrorKind::ReplyInvalid, "volume ids"));
        };
        let flags = flags
            .get(..count)
            .ok_or_else(|| ENTRY.error(ErrorKind::ReplyInvalid, "site count"))?;
        let read_write_id = VolumeId(u32::from_be_bytes(*rw));
        let read_only_id = u32::from_be_bytes(*ro);
        let volume = match self.version {
            Version::ReadWrite => read_write_id,
            Version::ReadOnly => VolumeId(read_only_id),
        };
        let entry_flags = u32::from_be_bytes(*entry_flags);
        let (read_write_server, sites) =
            self.qualify_sites(identities, flags, entry_flags, volume, diagnostics)?;
        let entry = if sites.iter().all(Option::is_none) {
            Err(ENTRY.error(ErrorKind::Offline, "site flags"))
        } else if volume.0 == 0 {
            Err(ENTRY.error(ErrorKind::Offline, "volume id"))
        } else {
            Ok(VolumeEntry {
                volume,
                flags: entry_flags,
                sites,
                wire: frame,
            })
        };
        Ok(LookupReply {
            read_write_id,
            read_only_id,
            read_write_server,
            entry,
            location,
        })
    }

    fn qualify_sites(
        self,
        identities: &[[u8; 4]; ENTRY_SITE_WORDS],
        flags: &[[u8; 4]],
        entry_flags: u32,
        volume: VolumeId,
        diagnostics: &mut LookupDiagnostics,
    ) -> Result<(Option<ServerUuid>, [Option<Site>; 2]), Error> {
        diagnostics.site_unknown_flags = flags
            .iter()
            .filter(|flag| !matches!(u32::from_be_bytes(**flag), 0x14 | 0x12 | 0x32))
            .count()
            .try_into()
            .map_err(|_| ENTRY.error(ErrorKind::ReplyInvalid, "site count"))?;
        if volume.0 > MAX_SELECTED_VOLUME_ID {
            return Err(ENTRY.error(ErrorKind::ReplyInvalid, "volume id"));
        }
        let (read_write, read_only) = match (entry_flags, flags) {
            (0x1000, [[0, 0, 0, 0x14]] | [[0, 0, 0, 0x14], [0, 0, 0, 0x32]]) => (true, 1..1),
            (0x3000, [[0, 0, 0, 0x14], [0, 0, 0, 0x12]]) => (true, 1..2),
            (0x3000, [[0, 0, 0, 0x14], [0, 0, 0, 0x12], [0, 0, 0, 0x12]]) => (true, 1..3),
            _ => (false, 1..1),
        };
        let selected = match self.version {
            Version::ReadWrite => 0..usize::from(read_write),
            Version::ReadOnly => read_only,
        };
        let (rows, _) = identities.as_chunks::<UUID_WORDS>();
        let mut sites = [None; 2];
        let mut read_write_server = None;
        let mut selected_sites = sites.iter_mut();
        for (index, row) in rows.iter().take(flags.len()).enumerate() {
            let server = uuid_from_reply(row, ENTRY)?;
            if read_write && index == 0 {
                read_write_server = Some(server);
            }
            if selected.contains(&index) {
                let slot = selected_sites
                    .next()
                    .ok_or_else(|| ENTRY.error(ErrorKind::ReplyInvalid, "site count"))?;
                let flag = flags
                    .get(index)
                    .ok_or_else(|| ENTRY.error(ErrorKind::ReplyInvalid, "site flags"))?;
                let row = u8::try_from(index)
                    .map_err(|_| ENTRY.error(ErrorKind::ReplyInvalid, "site count"))?;
                *slot = Some(Site {
                    row,
                    server,
                    flags: u32::from_be_bytes(*flag),
                });
            }
        }
        Ok((read_write_server, sites))
    }
}

/// Accepts a volume name in the qualified VL name profile.
pub(super) fn valid_volume_name(name: &[u8]) -> bool {
    !name.is_empty()
        && u32::try_from(name.len()).is_ok_and(|len| len <= NAME_CAP.bytes)
        && !name.iter().any(|byte| matches!(byte, 0 | b'/' | 128..=255))
}

impl Classified for Lookup<'_> {
    const SECRET: bool = false;
}

impl MessageType for Lookup<'_> {
    const MESSAGE: Message = Message {
        name: "vl.get_entry_by_name.request",
        cap: ENTRY_REQUEST_CAP,
        budget: 0,
    };
}

impl Encode for Lookup<'_> {
    fn size(&self, sizer: &Sizer) -> Result<(), ironafs_xdr::Error> {
        sizer.put(&527_u32)?;
        sizer.opaque(&NAME_CAP, self.name.len())
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), ironafs_xdr::Error> {
        encoder.put_u32(527)?;
        encoder.put_opaque(&NAME_CAP, self.name)
    }
}

fn check_name(words: &[[u8; 4]; ENTRY_NAME_WORDS], expected: &[u8]) -> Result<(), Error> {
    let invalid = ENTRY.error(ErrorKind::ReplyInvalid, "name words");
    let mut expected = expected.iter().copied();
    let mut matches = true;
    for word in words {
        let octet = u8::try_from(u32::from_be_bytes(*word))
            .ok()
            .filter(u8::is_ascii)
            .ok_or(invalid)?;
        if octet == 0 {
            return if matches && expected.next().is_none() {
                Ok(())
            } else {
                Err(ENTRY.error(ErrorKind::VlEntryMismatch, "name"))
            };
        }
        matches &= expected.next() == Some(octet);
    }
    Err(invalid)
}

/// A decoded location reply and its site qualification result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookupReply<'a> {
    /// The recorded read/write volume ID.
    pub read_write_id: VolumeId,
    /// The recorded read-only word, which may be zero and conveys no existence claim.
    pub read_only_id: u32,
    /// The server identity from a qualified read/write layout, even if its ID is zero.
    pub read_write_server: Option<ServerUuid>,
    /// The qualified entry, or the offline reason if no site can be selected.
    pub entry: Result<VolumeEntry<'a>, Error>,
    location: &'a [[u8; 4]; ENTRY_LOCATION_WORDS],
}

impl LookupReply<'_> {
    /// Returns words 65 through 261 of the checked reply in wire order,
    /// including uninterpreted words and replies with no usable site.
    #[must_use]
    pub fn location_words(&self) -> [u32; ENTRY_LOCATION_WORDS] {
        self.location.map(u32::from_be_bytes)
    }
}

/// A qualified site row holding the requested volume version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    /// Zero-based index in the checked reply.
    pub row: u8,
    /// Identity used for address resolution.
    pub server: ServerUuid,
    /// The whole site flag word.
    pub flags: u32,
}

/// The selected volume and its qualified identity rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEntry<'a> {
    /// The identifier of the selected volume version.
    pub volume: VolumeId,
    /// The whole entry flag word.
    pub flags: u32,
    sites: [Option<Site>; 2],
    wire: &'a [u8; ENTRY_SIZE],
}

impl<'a> VolumeEntry<'a> {
    /// The original record, including words with no qualified role.
    #[must_use]
    pub const fn wire_record(self) -> &'a [u8; ENTRY_SIZE] {
        self.wire
    }

    /// The qualified rows, in entry order.
    pub fn sites(&self) -> impl Iterator<Item = Site> + '_ {
        self.sites.iter().copied().flatten()
    }

    /// Resolves only the qualified rows, once per distinct identity.
    ///
    /// Set `vl_is_loopback` only when the cell's configured VL servers are
    /// loopback addresses.
    ///
    /// Async callers fetch addresses for [`Self::sites`] first and provide
    /// the results through the synchronous closure. Those callers are
    /// responsible for fetching once per distinct identity.
    ///
    /// # Errors
    ///
    /// Returns offline if every selected row is unusable.
    pub fn resolve(
        &self,
        vl_is_loopback: bool,
        diagnostics: &mut LookupDiagnostics,
        mut lookup: impl FnMut(GetAddrs) -> Result<ServerAddress, Error>,
    ) -> Result<[Option<Ipv4Addr>; 2], Error> {
        let [first, second] = self.sites;
        let mut resolved = [None; 2];
        let [first_addr, second_addr] = &mut resolved;
        let mut resolutions = self.sites.into_iter().flatten().take(PER_LOOKUP_MAX);
        let mut resolve_site = |site: Site| {
            lookup(GetAddrs::new(site.server))
                .ok()
                .filter(|reply| reply.server() == site.server)
                .and_then(|reply| reply.usable(vl_is_loopback))
        };
        *first_addr = resolutions.next().and_then(&mut resolve_site);
        *second_addr = if first.zip(second).is_some_and(|(a, b)| a.server == b.server) {
            *first_addr
        } else {
            resolutions.next().and_then(resolve_site)
        };
        diagnostics.site_unusable = match (
            first.is_some() && first_addr.is_none(),
            second.is_some() && second_addr.is_none(),
        ) {
            (true, true) => 2,
            (false, false) => 0,
            _ => 1,
        };
        if resolved == [None, None] {
            return Err(ENTRY.error(ErrorKind::Offline, "site addresses"));
        }
        Ok(resolved)
    }
}

/// A server address lookup for one identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetAddrs(ServerUuid);

impl GetAddrs {
    /// Cap to pass to the transport for the request.
    pub const REQUEST_CAP: u32 = ADDRS_REQUEST_CAP;
    /// Cap to pass to the transport for the reply.
    pub const REPLY_CAP: u32 = ADDRS_CAP;

    /// Selects the server to resolve.
    #[must_use]
    pub const fn new(server: ServerUuid) -> Self {
        Self(server)
    }

    /// The identity sent in this request.
    #[must_use]
    pub const fn server(self) -> ServerUuid {
        self.0
    }

    /// Encodes the identity with zero extension of each UUID octet.
    ///
    /// # Errors
    ///
    /// Returns a request error if encoding fails.
    pub fn encode(self) -> Result<Vec<u8>, Error> {
        let [lo0, lo1, lo2, lo3, mid0, mid1, hi0, hi1, tail @ ..] = self.0.0;
        let [
            octet0,
            octet1,
            octet2,
            octet3,
            octet4,
            octet5,
            octet6,
            octet7,
        ] = tail;
        encode_words::<16, ADDRS_REQUEST_CAP>(
            [
                533,
                4,
                0,
                0,
                0,
                u32::from_be_bytes([lo0, lo1, lo2, lo3]),
                u32::from(u16::from_be_bytes([mid0, mid1])),
                u32::from(u16::from_be_bytes([hi0, hi1])),
                u32::from(octet0),
                u32::from(octet1),
                u32::from(octet2),
                u32::from(octet3),
                u32::from(octet4),
                u32::from(octet5),
                u32::from(octet6),
                u32::from(octet7),
            ],
            ADDRS,
        )
    }

    /// Decodes the one-address reply for the requested UUID.
    ///
    /// # Errors
    ///
    /// Returns a reply error if the layout or identity disagrees.
    pub fn decode(self, bytes: &[u8]) -> Result<ServerAddress, Error> {
        let frame = fixed_reply::<ADDRS_SIZE, ADDRS_CAP>(bytes, ADDRS)?;
        let (words, _) = frame.as_chunks::<4>();
        let (uuid, rest) = words
            .split_first_chunk::<UUID_WORDS>()
            .ok_or_else(|| ADDRS.error(ErrorKind::ReplyInvalid, "identity"))?;
        let [[0, 0, 0, 1], [0, 0, 0, 1], [0, 0, 0, 1], address] = rest else {
            return Err(ADDRS.error(ErrorKind::ReplyInvalid, "address count"));
        };
        let server = uuid_from_reply(uuid, ADDRS)?;
        if server != self.0 {
            return Err(ADDRS.error(ErrorKind::ReplyInvalid, "identity"));
        }
        Ok(ServerAddress {
            server,
            address: Ipv4Addr::from(*address),
        })
    }
}

fn uuid_from_reply(
    words: &[[u8; 4]; UUID_WORDS],
    procedure: Procedure,
) -> Result<ServerUuid, Error> {
    let invalid = procedure.error(ErrorKind::ReplyInvalid, "identity");
    let [low, mid, high, tail @ ..] = words;
    let [lo0, lo1, lo2, lo3] = *low;
    let [mid0, mid1] = u16::try_from(u32::from_be_bytes(*mid))
        .map_err(|_| invalid)?
        .to_be_bytes();
    let [hi0, hi1] = u16::try_from(u32::from_be_bytes(*high))
        .map_err(|_| invalid)?
        .to_be_bytes();
    let mut clock_and_node = [0; 8];
    for (out, word) in clock_and_node.iter_mut().zip(tail) {
        let signed = i8::try_from(i32::from_be_bytes(*word)).map_err(|_| invalid)?;
        *out = u8::from_ne_bytes(signed.to_ne_bytes());
    }
    let [
        octet0,
        octet1,
        octet2,
        octet3,
        octet4,
        octet5,
        octet6,
        octet7,
    ] = clock_and_node;
    Ok(ServerUuid([
        lo0, lo1, lo2, lo3, mid0, mid1, hi0, hi1, octet0, octet1, octet2, octet3, octet4, octet5,
        octet6, octet7,
    ]))
}

/// An identity-matched address, subject to the cell's address policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerAddress {
    server: ServerUuid,
    address: Ipv4Addr,
}

impl ServerAddress {
    /// Returns the server identity proved by the checked reply.
    #[must_use]
    pub const fn server(self) -> ServerUuid {
        self.server
    }

    /// Returns the address if the cell may use it for a file server.
    #[must_use]
    pub fn usable(self, vl_is_loopback: bool) -> Option<Ipv4Addr> {
        match self.address.octets() {
            [0 | 224..=255, ..] | [169, 254, ..] => None,
            [127, ..] if !vl_is_loopback => None,
            _ => Some(self.address),
        }
    }
}
