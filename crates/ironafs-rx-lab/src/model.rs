// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared model location and file servers, with no host networking.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    rc::Rc,
};

use ironafs_client::{Datagram, Io, Received};
use ironafs_proto::{ObjectKind, VolumeId, fs, vl};
use ironafs_rx::{
    Peer, ServiceId,
    machine::Local,
    packet::{
        EncodeRefused, Frame, HEADER_SIZE, Header, PACKET_MAX, PAYLOAD_MAX, SendHeader,
        encode_reply,
    },
};

use crate::LINK_ENDPOINT;

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod kernel;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod trace;
mod tree;

/// Name of the model's binding volume.
pub const VOLUME: &str = "vol.only1";
/// Name of the model's second volume.
pub const SECOND_VOLUME: &str = "vol.only2";
const SECOND_ID: VolumeId = VolumeId(0x2000_000c);
const VOLUME_ID: VolumeId = VolumeId(0x2000_0009);
/// The model's location-service address.
pub const LOCATION: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 2);
/// The model's file-service address.
pub const FILE: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 3);
/// The only destinations the in-process transport accepts.
pub const ENDPOINTS: [Peer; 2] = [
    Peer(SocketAddr::V4(SocketAddrV4::new(LOCATION, vl::PORT))),
    Peer(SocketAddr::V4(SocketAddrV4::new(FILE, fs::PORT))),
];

const PIECE: usize = 262_144;
const RANGE_FILE_MAX: usize = 2_147_221_504;
const STORED_FILE_MAX: usize = 4_194_305;
const QUEUE_LIMIT: usize = 512 * 1024;
const STATUS_FIXTURE: &str =
    include_str!("../../ironafs-proto/tests/fixtures/fs/fs-fetch-status-directory.reply.hex");

/// The recorded request/reply pairs shared by the model and listing fixtures.
///
/// Requests and replies are ordered as location, address, status, then data.
#[derive(Debug)]
pub struct Listing {
    /// The four requests, without their packet headers.
    pub requests: [Vec<u8>; 4],
    /// The matching replies, without their packet headers.
    pub replies: [Vec<u8>; 4],
}

impl Listing {
    /// Reads the listing fixtures with the given file service address.
    ///
    /// # Errors
    ///
    /// Returns invalid data if a built-in fixture is malformed.
    pub fn new(address: Ipv4Addr) -> io::Result<Self> {
        let invalid = io::ErrorKind::InvalidData;
        let mut lookup = fixture(include_str!(
            "../../ironafs-proto/tests/fixtures/vl/vl-lookup-9.request.hex"
        ))?;
        lookup
            .get_mut(8..17)
            .ok_or(invalid)?
            .copy_from_slice(VOLUME.as_bytes());
        let mut addrs = fixture(include_str!(
            "../../ironafs-proto/tests/fixtures/vl/vl-get-addrs.reply.hex"
        ))?;
        addrs
            .get_mut(56..60)
            .ok_or(invalid)?
            .copy_from_slice(&address.octets());
        let mut status_request = fixture(include_str!(
            "../../ironafs-proto/tests/fixtures/fs/fs-fetch-status.request.hex"
        ))?;
        let mut fetch_request = fixture(include_str!(
            "../../ironafs-proto/tests/fixtures/fs/fs-fetch-data64-whole.request.hex"
        ))?;
        for request in [&mut status_request, &mut fetch_request] {
            for (word, value) in request
                .get_mut(4..16)
                .ok_or(invalid)?
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip([VOLUME_ID.0, 1, 1])
            {
                word.copy_from_slice(&value.to_be_bytes());
            }
        }

        let page = fixture(include_str!(
            "../../ironafs-proto/tests/fixtures/directory/directory-3-files.page.hex"
        ))?;
        let status = fixture(STATUS_FIXTURE)?;
        let data = fetch_body(&page, &status);
        Ok(Self {
            requests: [
                lookup,
                fixture(include_str!(
                    "../../ironafs-proto/tests/fixtures/vl/vl-get-addrs.request.hex"
                ))?,
                status_request,
                fetch_request,
            ],
            replies: [
                fixture(include_str!(
                    "../../ironafs-proto/tests/fixtures/vl/vl-entry-rw-only.reply.hex"
                ))?,
                addrs,
                status,
                data,
            ],
        })
    }
}

fn fixture(text: &str) -> io::Result<Vec<u8>> {
    let invalid = io::ErrorKind::InvalidData;
    let mut out = Vec::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let (pairs, rest) = line.as_bytes().as_chunks::<2>();
        if !rest.is_empty() {
            return Err(invalid.into());
        }
        for pair in pairs {
            let pair = str::from_utf8(pair).map_err(|_| invalid)?;
            out.push(u8::from_str_radix(pair, 16).map_err(|_| invalid)?);
        }
    }
    Ok(out)
}

/// Builds a `FetchData64` reply from the data and the complete status trailer.
#[must_use]
pub fn fetch_body(data: &[u8], status: &[u8]) -> Vec<u8> {
    let mut body = (data.len() as u64).to_be_bytes().to_vec();
    body.extend_from_slice(data);
    body.extend_from_slice(status);
    body
}

/// Splits a body into the model's DATA datagrams.
///
/// # Errors
///
/// Returns the Rx encoder's refusal.
pub fn reply(mut key: SendHeader, body: &[u8]) -> Result<Vec<Vec<u8>>, EncodeRefused> {
    if body.len() <= PAYLOAD_MAX {
        let mut bytes = vec![0; PACKET_MAX];
        let len = encode_reply(key, body, &mut bytes)?;
        bytes.truncate(len);
        return Ok(vec![bytes]);
    }

    let chunks = body.chunks(PAYLOAD_MAX);
    let count = chunks.len();
    chunks
        .enumerate()
        .map(|(index, chunk)| {
            let seq = u32::try_from(index + 1).map_err(|_| EncodeRefused)?;
            key.serial = key.serial.checked_add(1).ok_or(EncodeRefused)?;
            Ok(packet(
                key,
                seq,
                1,
                if index + 1 == count { 4 } else { 0 },
                chunk,
            ))
        })
        .collect()
}

/// Writes plain header words for packet shapes without a public encoder.
#[must_use]
pub fn packet(key: SendHeader, seq: u32, kind: u8, flags: u8, body: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for word in [key.epoch, key.connection, key.call, seq, key.serial] {
        bytes.extend(word.to_be_bytes());
    }
    bytes.extend([kind, flags, 0, 0, 0, 0]);
    bytes.extend(key.service.0.to_be_bytes());
    bytes.extend(body);
    bytes
}

#[derive(Debug)]
enum Contents {
    Stored(Vec<u8>),
    Pattern(usize),
}

impl Contents {
    fn len(&self) -> usize {
        match self {
            Self::Stored(bytes) => bytes.len(),
            Self::Pattern(length) => *length,
        }
    }
}

#[derive(Debug)]
struct Object {
    kind: ObjectKind,
    mode: u32,
    version: u32,
    data: Contents,
}

impl Object {
    fn replace(&mut self, kind: ObjectKind, data: Vec<u8>, cap: usize) -> io::Result<()> {
        if self.kind != kind || data.len() > cap {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.version = self
            .version
            .checked_add(1)
            .ok_or(io::ErrorKind::InvalidInput)?;
        self.data = Contents::Stored(data);
        Ok(())
    }

    /// Serves only the data requests of the lab profile.
    fn fetch(&self, offset: usize, wanted: usize) -> Option<Cow<'_, [u8]>> {
        let length = self.data.len();
        let count = match self.kind {
            ObjectKind::Directory if offset == 0 && wanted == 999_999_999 => length,
            ObjectKind::Link if offset == 0 => {
                let count_word = if self.mode & 0o111 == 0 {
                    999_999_999
                } else {
                    PIECE
                };
                if wanted != count_word {
                    return None;
                }
                length
            }
            ObjectKind::File
                if (1..=PIECE).contains(&wanted)
                    && length <= RANGE_FILE_MAX
                    && (offset == 0 || offset < length) =>
            {
                length.checked_sub(offset)?.min(wanted)
            }
            _ => return None,
        };
        let end = offset.checked_add(count)?;
        match &self.data {
            Contents::Stored(bytes) => Some(Cow::Borrowed(bytes.get(offset..end)?)),
            // Each span starts at its position in the file-wide cycle.
            Contents::Pattern(_) => Some(Cow::Owned(
                (1_u8..=251)
                    .cycle()
                    .skip(offset % 251)
                    .take(count)
                    .collect(),
            )),
        }
    }
}

#[derive(Debug)]
struct SecondVolume {
    id: VolumeId,
    lookup: Vec<u8>,
    entry: Vec<u8>,
    tree: BTreeMap<u32, Object>,
}

#[derive(Debug, PartialEq, Eq)]
struct CallKey {
    endpoint: Peer,
    service: ServiceId,
    epoch: u32,
    connection: u32,
    call: u32,
}

#[derive(Debug)]
struct LatestCall {
    key: CallKey,
    replies: Vec<Vec<u8>>,
}

/// Two model services, with one or two volumes on the same file server.
#[derive(Debug)]
pub struct Models {
    location: [(Vec<u8>, Vec<u8>); 2],
    status: Vec<u8>,
    tree: BTreeMap<u32, Object>,
    silent: Option<Peer>,
    second: Option<SecondVolume>,
    latest: RefCell<Option<LatestCall>>,
    #[cfg(test)]
    dispatches: std::cell::Cell<u64>,
    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    calls: Option<std::fs::File>,
    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    trace_counts: bool,
    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    crossing: kernel::CrossingControls,
    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    drop_kind_request: std::cell::Cell<bool>,
    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    deny_many_lookup: bool,
    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    deny_many_fetch: bool,
}

impl Models {
    /// Builds the small mount tree under vnode 1.
    ///
    /// # Errors
    ///
    /// Returns invalid data if a built-in fixture or directory is malformed.
    pub fn new() -> io::Result<Self> {
        Self::with_file_address(FILE)
    }

    pub(crate) fn with_file_address(address: Ipv4Addr) -> io::Result<Self> {
        let Listing {
            requests: [lookup, address, ..],
            replies: [entry, addresses, status, ..],
        } = Listing::new(address)?;
        Ok(Self {
            location: [(lookup, entry), (address, addresses)],
            status,
            tree: tree::mount_tree()?,
            silent: None,
            second: None,
            latest: RefCell::new(None),
            #[cfg(test)]
            dispatches: std::cell::Cell::new(0),
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            calls: None,
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            trace_counts: false,
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            crossing: kernel::CrossingControls::default(),
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            drop_kind_request: std::cell::Cell::new(false),
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            deny_many_lookup: false,
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            deny_many_fetch: false,
        })
    }

    /// Builds the two-volume model with the same two in-process destinations.
    ///
    /// # Errors
    ///
    /// Returns invalid data if a fixture or the crossing tree is malformed.
    pub fn two_volumes() -> io::Result<Self> {
        Self::with_two_volumes(FILE)
    }

    pub(crate) fn with_two_volumes(address: Ipv4Addr) -> io::Result<Self> {
        let mut models = Self::with_file_address(address)?;
        let invalid = io::ErrorKind::InvalidData;
        let name = SECOND_VOLUME.as_bytes();
        let lookup = vl::Lookup::new(name, name, vl::Version::ReadWrite)
            .and_then(vl::Lookup::encode)
            .map_err(|_| invalid)?;
        let [(_, entry), _] = &models.location;
        let mut entry = entry.clone();
        // VL names occupy one XDR word per octet. Both fixture names have the same length.
        for (word, byte) in entry
            .get_mut(..name.len() * 4)
            .ok_or(invalid)?
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(name)
        {
            *word = u32::from(*byte).to_be_bytes();
        }
        write_word(&mut entry, 992, SECOND_ID.0).ok_or(invalid)?;
        write_word(&mut entry, 996, SECOND_ID.0 + 1).ok_or(invalid)?;
        models.second = Some(SecondVolume {
            id: SECOND_ID,
            lookup,
            entry,
            tree: tree::crossing_target()?,
        });
        tree::add_entrances(&mut models.tree)?;
        Ok(models)
    }

    /// Makes one endpoint silent. Passing none restores both services.
    pub fn set_silent(&mut self, endpoint: Option<Peer>) {
        self.silent = endpoint;
    }

    /// Replaces one file's bytes and advances its data version.
    ///
    /// # Errors
    ///
    /// Refuses a missing or non-file vnode, an oversized model input, or an
    /// exhausted version counter.
    pub fn replace_file(&mut self, vnode: u32, data: Vec<u8>) -> io::Result<()> {
        self.replace(vnode, ObjectKind::File, data, STORED_FILE_MAX)
    }

    /// Replaces a directory's entries, retaining its dot entries.
    ///
    /// # Errors
    ///
    /// Refuses names or entries beyond the model directory builder's bounds,
    /// an unknown or non-directory vnode, or an exhausted version counter.
    pub fn replace_directory(&mut self, vnode: u32, entries: &[(&str, u32)]) -> io::Result<()> {
        self.replace(
            vnode,
            ObjectKind::Directory,
            tree::directory(vnode, entries)?,
            51_200,
        )
    }

    #[cfg(test)]
    pub(crate) fn change_binding_read_only_id(&mut self, id: u32) {
        self.location[0].1[996..1000].copy_from_slice(&id.to_be_bytes());
    }

    /// Installs the link fixtures and their regular target in the test root.
    #[cfg(test)]
    pub(crate) fn add_link_fixtures(&mut self) -> io::Result<()> {
        tree::add_links(&mut self.tree, &[])
    }

    /// Installs a nested workload whose 128 names fit a single 4 KiB reply.
    #[cfg(test)]
    pub(crate) fn add_kind_workload(&mut self) -> io::Result<()> {
        tree::add_kind_workload(&mut self.tree)
    }

    fn replace(
        &mut self,
        vnode: u32,
        kind: ObjectKind,
        data: Vec<u8>,
        cap: usize,
    ) -> io::Result<()> {
        let object = self.tree.get_mut(&vnode).ok_or(io::ErrorKind::NotFound)?;
        object.replace(kind, data, cap)
    }

    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    pub(crate) fn trace_calls(&mut self, file: std::fs::File, trace_counts: bool) {
        self.calls = Some(file);
        self.trace_counts = trace_counts;
    }

    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    pub(crate) fn set_executable(&mut self, bytes: Vec<u8>, mode: u32) -> io::Result<()> {
        let vnode = tree::SET_ID;
        self.replace_file(vnode, bytes)?;
        self.tree
            .get_mut(&vnode)
            .ok_or(io::ErrorKind::NotFound)?
            .mode = mode;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn exchange(&self, endpoint: Peer, bytes: &[u8]) -> Option<Vec<Vec<u8>>> {
        self.exchange_with_replay(endpoint, bytes)
            .map(|(replies, _)| replies)
    }

    /// Replies to one request, marking a replay of the single retained reply.
    fn exchange_with_replay(&self, endpoint: Peer, bytes: &[u8]) -> Option<(Vec<Vec<u8>>, bool)> {
        let frame = Frame::decode(bytes, endpoint).ok()?;
        let head = frame.header();
        if !head.starts_incoming() || head.security_index != 0 {
            return None;
        }
        let body = bytes.get(HEADER_SIZE..)?;
        #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
        if let Some(calls) = self.calls.as_ref() {
            self.trace_request(calls, head, body)?;
        }
        if self.silent == Some(endpoint) {
            return None;
        }
        let key = CallKey {
            endpoint,
            service: head.service,
            epoch: head.epoch,
            connection: head.connection,
            call: head.call,
        };
        let mut latest = self.latest.try_borrow_mut().ok()?;
        if let Some(call) = latest.as_ref().filter(|call| call.key == key) {
            return Some((call.replies.clone(), true));
        }
        #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
        if word(body, 0) == Some(fs::InlineBulkStatus::OPCODE)
            && self.drop_kind_request.replace(false)
        {
            return None;
        }
        let replies = self.dispatch(endpoint, head, body)?;
        #[cfg(test)]
        self.dispatches.set(self.dispatches.get().saturating_add(1));
        *latest = Some(LatestCall {
            key,
            replies: replies.clone(),
        });
        Some((replies, false))
    }

    fn dispatch(&self, endpoint: Peer, head: Header, body: &[u8]) -> Option<Vec<Vec<u8>>> {
        let [location, file] = ENDPOINTS;
        let answer = if endpoint == location && head.service == ServiceId(vl::SERVICE_ID) {
            let answer = self.location_reply(body);
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            let answer = answer.or_else(|| self.crossing.address_would_abort(body).then_some(&[]));
            answer?.to_vec()
        } else if endpoint == file && head.service == ServiceId(fs::SERVICE_ID) {
            self.file_reply(body)?
        } else {
            return None;
        };
        #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
        if self.trace_counts
            && let Some(calls) = self.calls.as_ref()
        {
            kernel::trace_data_reply(calls, body, &answer)?;
        }
        let key = SendHeader {
            epoch: head.epoch,
            connection: head.connection,
            call: head.call,
            serial: 20,
            service: head.service,
        };
        #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
        if self.second.is_some() {
            return self.crossing.answer(endpoint, key, body, answer);
        }
        reply(key, &answer).ok()
    }

    fn location_reply(&self, body: &[u8]) -> Option<&[u8]> {
        if let Some(second) = &self.second
            && body == second.lookup
        {
            return Some(&second.entry);
        }
        self.location
            .iter()
            .find_map(|(request, answer)| (body == request).then_some(answer.as_slice()))
    }

    fn file_reply(&self, body: &[u8]) -> Option<Vec<u8>> {
        if word(body, 0)? == fs::InlineBulkStatus::OPCODE {
            return self.inline_status(body);
        }
        if word(body, 12)? != 1 {
            return None;
        }
        let volume = VolumeId(word(body, 4)?);
        let vnode = word(body, 8)?;
        let object = self.object(volume, vnode)?;
        // The request words and lengths are defined in vl-fs-read.md.
        let data = match (word(body, 0)?, body.len()) {
            (132, 16) => None,
            (65_537, 32) if word(body, 16)? == 0 && word(body, 24)? == 0 => {
                let offset = usize::try_from(word(body, 20)?).ok()?;
                let wanted = usize::try_from(word(body, 28)?).ok()?;
                Some(object.fetch(offset, wanted)?)
            }
            _ => return None,
        };
        let status = self.object_status(object)?;
        #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
        let status = {
            let mut status = status;
            self.apply_directory_rights(volume, vnode, data.is_some(), &mut status)?;
            status
        };
        Some(match data {
            Some(data) => fetch_body(&data, &status),
            None => status,
        })
    }

    fn object(&self, volume: VolumeId, vnode: u32) -> Option<&Object> {
        if volume == VOLUME_ID {
            self.tree.get(&vnode)
        } else {
            self.second
                .as_ref()
                .filter(|second| second.id == volume)?
                .tree
                .get(&vnode)
        }
    }

    fn inline_status(&self, body: &[u8]) -> Option<Vec<u8>> {
        let count = word(body, 4)?;
        let count_usize = usize::try_from(count).ok()?;
        let (ids, extra) = body.get(8..)?.as_chunks::<12>();
        if count_usize == 0
            || count_usize > fs::InlineBulkStatus::MAX_IDS
            || ids.len() != count_usize
            || !extra.is_empty()
        {
            return None;
        }
        let volume = VolumeId(word(body, 8)?);
        let mut answer = Vec::with_capacity(32 + 96 * count_usize);
        answer.extend(count.to_be_bytes());
        for fid in ids {
            if word(fid, 0)? != volume.0 || word(fid, 8)? != 1 {
                return None;
            }
            let vnode = word(fid, 4)?;
            let mut status = self.object_status(self.object(volume, vnode)?)?;
            for (offset, value) in [
                (20, vnode),
                (24, vnode),
                (40, vnode),
                (44, vnode),
                (48, vnode),
                (56, u32::MAX),
            ] {
                write_word(&mut status, offset, value)?;
            }
            answer.extend_from_slice(status.get(..84)?);
        }
        answer.extend(count.to_be_bytes());
        for _ in ids {
            for word in [1_u32, 57, 2] {
                answer.extend(word.to_be_bytes());
            }
        }
        answer.extend(11_u32.to_be_bytes());
        answer.extend([0; 20]);
        Some(answer)
    }

    #[cfg(test)]
    pub(crate) fn with_promise_words(mut self, words: [u32; 3]) -> Self {
        for (offset, word) in [84, 88, 92].into_iter().zip(words) {
            write_word(&mut self.status, offset, word).unwrap();
        }
        self
    }

    fn object_status(&self, object: &Object) -> Option<Vec<u8>> {
        let length = u32::try_from(object.data.len()).ok()?;
        let mut status = self.status.clone();
        let (kind, links) = match object.kind {
            ObjectKind::File => (1_u32, 1_u32),
            ObjectKind::Directory => (2, 2),
            ObjectKind::Link => (3, 1),
        };
        for (offset, value) in [
            (4, kind),
            (8, links),
            (12, length),
            (16, object.version),
            (24, 0),
            (36, object.mode),
            (60, 0),
        ] {
            write_word(&mut status, offset, value)?;
        }
        if object.kind == ObjectKind::Link {
            // Both unordered access words say lookup alone.
            for offset in [28, 32] {
                write_word(&mut status, offset, 8)?;
            }
        }
        Some(status)
    }
}

fn write_word(body: &mut [u8], offset: usize, value: u32) -> Option<()> {
    *body.get_mut(offset..)?.first_chunk_mut()? = value.to_be_bytes();
    Some(())
}

fn word(body: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(*body.get(offset..)?.first_chunk()?))
}

/// Pending fixture changes, applied on the serving thread before model I/O.
#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
#[derive(Debug, Default)]
pub(crate) struct KernelActions {
    pub(crate) change: bool,
    pub(crate) deny_many_lookup: Option<bool>,
    pub(crate) deny_many_fetch: Option<bool>,
    pub(crate) silence: bool,
    pub(crate) crossing: Option<String>,
}

/// Input conditions that the kernel fixture can introduce during a model read.
#[cfg(target_os = "linux")]
#[derive(Debug, Clone)]
pub enum ModelPressure {
    /// The fileserver accepts a send and supplies no answer.
    SilentFile,
    /// Malformed datagrams continue to arrive during the drain.
    FullDrain {
        /// A witness written on the first receive that supplies drain pressure.
        witness: Option<std::path::PathBuf>,
    },
}

/// Delivers datagrams only to the two in-process models, with a bounded queue.
#[derive(Debug)]
pub struct ModelLink {
    models: Rc<RefCell<Models>>,
    replies: VecDeque<(Peer, Vec<u8>)>,
    queued: usize,
    #[cfg(target_os = "linux")]
    pressure: Option<(ModelPressure, std::sync::Arc<std::sync::atomic::AtomicBool>)>,
    #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
    pub(crate) actions: Option<std::sync::Arc<std::sync::Mutex<KernelActions>>>,
}

impl ModelLink {
    /// Gives one connection owner exclusive use of the model transport.
    #[must_use]
    pub fn new(models: Models) -> Self {
        Self {
            models: Rc::new(RefCell::new(models)),
            replies: VecDeque::new(),
            queued: 0,
            #[cfg(target_os = "linux")]
            pressure: None,
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            actions: None,
        }
    }

    /// Introduces the selected pressure when the fixture's device sees a read.
    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn with_read_pressure(
        mut self,
        pressure: ModelPressure,
        reading: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        self.pressure = Some((pressure, reading));
        self
    }

    #[cfg(any(target_os = "linux", test))]
    pub(crate) fn second_volume(&self) -> io::Result<Option<&'static [u8]>> {
        let models = self
            .models
            .try_borrow()
            .map_err(|_| io::ErrorKind::WouldBlock)?;
        Ok(models.second.as_ref().map(|_| SECOND_VOLUME.as_bytes()))
    }

    /// Shares the model with a fixture on the serving thread. Change it
    /// between calls, so the next request reads the new server state.
    #[must_use]
    pub fn models(&self) -> Rc<RefCell<Models>> {
        Rc::clone(&self.models)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn close(&mut self) {
        self.replies.clear();
        self.queued = 0;
    }
}

impl Datagram for ModelLink {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        #[cfg(target_os = "linux")]
        if let Some((ModelPressure::FullDrain { witness }, reading)) = &mut self.pressure
            && reading.load(std::sync::atomic::Ordering::Relaxed)
        {
            if let Some(path) = witness.take()
                && let Err(error) = std::fs::write(path, b"")
            {
                return Io::Error(error.kind());
            }
            // At 15 ms per receive, the 1,024-receive budget lasts at least
            // 15.36 s, between the 14 s model mark and the 20 s request limit.
            ironafs_clock::pause(std::time::Duration::from_millis(15));
            let [_, file] = ENDPOINTS;
            return Io::Accepted(Received {
                len: 0,
                cut: false,
                local: LINK_ENDPOINT,
                peer: file,
            });
        }
        let Some((peer, packet)) = self.replies.pop_front() else {
            return Io::WouldBlock;
        };
        self.queued -= packet.len();
        let len = packet.len().min(bytes.len());
        if let (Some(out), Some(prefix)) = (bytes.get_mut(..len), packet.get(..len)) {
            out.copy_from_slice(prefix);
        }
        Io::Accepted(Received {
            len,
            cut: len < packet.len(),
            local: LINK_ENDPOINT,
            peer,
        })
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        if local != LINK_ENDPOINT || !ENDPOINTS.contains(&peer) {
            return Io::Error(io::ErrorKind::InvalidInput);
        }
        #[cfg(target_os = "linux")]
        let [_, file] = ENDPOINTS;
        #[cfg(target_os = "linux")]
        if let Some((ModelPressure::SilentFile, reading)) = &self.pressure
            && reading.load(std::sync::atomic::Ordering::Relaxed)
            && peer == file
        {
            return Io::Accepted(());
        }
        #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
        if let Some(actions) = &self.actions {
            let Ok(mut models) = self.models.try_borrow_mut() else {
                return Io::WouldBlock;
            };
            let actions = std::mem::take(&mut *ironafs_test_support::lock(actions));
            if let Some(deny) = actions.deny_many_lookup {
                models.deny_many_lookup = deny;
            }
            if let Some(deny) = actions.deny_many_fetch {
                models.deny_many_fetch = deny;
            }
            if let Some(condition) = actions.crossing {
                models.set_crossing_condition(condition);
            }
            if actions.change
                && let Err(error) = models.replace_file(4, b"changed".to_vec())
            {
                return Io::Error(error.kind());
            }
            if actions.silence {
                models.set_silent(Some(ENDPOINTS[1]));
            }
        }
        let Ok(models) = self.models.try_borrow() else {
            return Io::WouldBlock;
        };
        if let Some((packets, replayed)) = models.exchange_with_replay(peer, bytes) {
            #[cfg(not(all(test, target_os = "linux", target_env = "gnu")))]
            let _ = replayed;
            let size = packets.iter().map(Vec::len).sum::<usize>();
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            let callback = (!replayed)
                .then(|| models.crossing.after_location(peer, bytes))
                .flatten();
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            let size = size + callback.as_ref().map_or(0, Vec::len);
            if size > QUEUE_LIMIT - self.queued {
                return Io::WouldBlock;
            }
            self.queued += size;
            self.replies
                .extend(packets.into_iter().map(|packet| (peer, packet)));
            #[cfg(all(test, target_os = "linux", target_env = "gnu"))]
            if let Some(packet) = callback {
                self.replies.push_back((ENDPOINTS[1], packet));
            }
        }
        Io::Accepted(())
    }
}
