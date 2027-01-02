// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One run of the listing program (callbacks.md, 5.1.1, point 2, "Evidence
//! program"): one volume, one deadline, nothing kept.

use std::{
    error::Error,
    ffi::{OsStr, OsString},
    fmt::{self, Write as _},
    io::{self, Write},
    net::Ipv4Addr,
    sync::Arc,
    time::Duration,
};

use ironafs_client::{
    Context, Datagram, ListingError, ListingRequest, Owner, Policy, time::deadline_after,
};
use ironafs_config::{CellName, Protocol};
use ironafs_proto::{
    fs::FileAssembly,
    vl::{Lookup, Version},
};
use ironafs_time::{Clock, ClockKind, Registration, Rng, Waker, Watch, WatchFull};

use crate::{Identity, LINK_ENDPOINT, Start};

#[cfg(test)]
mod tests;

/// The whole run's time on the boot clock.
const TIME: Duration = Duration::from_secs(120);
/// The hand-off margin that the specification proposes.
const MARGIN: Duration = Duration::from_millis(50);
/// The largest in-flight charge: one regular-file piece (larger than any
/// directory), its reply allowance and eight request words
/// (vl-fs-read.md, 5.1.4, point 6, and 5.2).
const BUDGET: usize = 262_144 + 2_048 + size_of::<[u32; 8]>();

/// The single operation and, for an explicit request, its command-line path.
#[derive(Debug, PartialEq, Eq)]
enum Operation {
    Root,
    Directory(OsString),
    File(OsString),
}

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// The address of this host in the lab network.
    pub local: Ipv4Addr,
    /// The cell's name, for the policy only; it is not sent.
    pub cell: CellName,
    /// The volume's base name.
    pub volume: Vec<u8>,
    /// The volume-location server.
    pub location: Ipv4Addr,
    /// The only fileserver addresses that may be asked.
    pub files: Vec<Ipv4Addr>,
    operation: Operation,
}

impl Plan {
    /// Reads the arguments after the program's name.
    ///
    /// # Errors
    ///
    /// Names a missing or malformed argument. The client's component checks
    /// run before the first call in [`run`].
    pub fn parse(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Result<Self, BadArgument> {
        let mut args = args.into_iter();
        let mut next = |name| args.next().ok_or(BadArgument(name));
        let first = next("LOCAL-ADDRESS")?;
        let operation = match first.as_ref().as_encoded_bytes() {
            b"--directory" => Operation::Directory(next("PATH")?.as_ref().to_os_string()),
            b"--file" => Operation::File(next("PATH")?.as_ref().to_os_string()),
            _ => Operation::Root,
        };
        let local = if operation == Operation::Root {
            first
        } else {
            next("LOCAL-ADDRESS")?
        };
        let local = address(local.as_ref(), "LOCAL-ADDRESS")?;
        let cell = cell(next("CELL")?.as_ref())?;
        let name = next("VOLUME")?;
        let volume = volume(name.as_ref())?;
        let location = address(next("LOCATION-SERVER")?.as_ref(), "LOCATION-SERVER")?;
        let mut files = vec![address(next("FILESERVER")?.as_ref(), "FILESERVER")?];
        for text in args {
            files.push(address(text.as_ref(), "FILESERVER")?);
        }
        Ok(Self {
            local,
            cell,
            volume: volume.to_vec(),
            location,
            files,
            operation,
        })
    }
}

/// An individual IPv4 address, including loopback for a local test venue.
fn address(text: &OsStr, name: &'static str) -> Result<Ipv4Addr, BadArgument> {
    text.to_str()
        .and_then(|text| text.parse().ok())
        .filter(|address| individual_address(*address))
        .ok_or(BadArgument(name))
}

/// One address of this host or of a server, never all or a group.
pub(crate) fn individual_address(address: Ipv4Addr) -> bool {
    !address.is_unspecified() && !address.is_multicast() && !address.is_broadcast()
}

pub(crate) fn cell(text: &OsStr) -> Result<CellName, BadArgument> {
    CellName::new(text.as_encoded_bytes()).map_err(|_| BadArgument("CELL"))
}

pub(crate) fn volume(text: &OsStr) -> Result<&[u8], BadArgument> {
    let name = text.as_encoded_bytes();
    Lookup::new(name, name, Version::ReadWrite).map_err(|_| BadArgument("VOLUME"))?;
    Ok(name)
}

/// An argument that is missing or not of its form.
#[derive(Debug, PartialEq, Eq)]
pub struct BadArgument(pub &'static str);

impl fmt::Display for BadArgument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "missing or bad argument: {}", self.0)
    }
}

impl Error for BadArgument {}

/// Why a run failed.
#[derive(Debug)]
pub enum RunError {
    /// No host UUID could be drawn.
    Random,
    /// The clock gave no deadline.
    Clock,
    /// The answering side refused its service.
    Service,
    /// The client refused a command-line path before sending.
    Argument(BadArgument),
    /// The volume read failed.
    Listing(ListingError),
    /// The listing was accepted, but writing it failed.
    Output(io::Error),
    /// The file was accepted, but writing it failed.
    FileOutput(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Random => f.write_str("the random source failed"),
            Self::Clock => f.write_str("the clock failed"),
            Self::Service => f.write_str("the callback service was refused"),
            Self::Argument(error) => error.fmt(f),
            Self::Listing(error) => error.fmt(f),
            Self::Output(error) => write!(f, "writing the listing failed: {error}"),
            Self::FileOutput(error) => write!(f, "writing the file failed: {error}"),
        }
    }
}

impl Error for RunError {}

/// What the owner counted over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Datagrams that could cross a fileserver's result.
    pub suspect: u64,
    /// Socket errors.
    pub hints: u64,
    /// Ready answers that were not sent.
    pub refused: u64,
    /// Request DATA 1 retransmission attempts.
    pub request_retransmits: u64,
}

impl Counts {
    fn from_owner(
        suspect: u64,
        hints: u64,
        refused: u64,
        outgoing: &ironafs_rx::machine::Counts,
    ) -> Self {
        Self {
            suspect,
            hints,
            refused,
            request_retransmits: outgoing.request_retransmits,
        }
    }
}

impl fmt::Display for Counts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "suspect={} hints={} refused={} request_retransmits={}",
            self.suspect, self.hints, self.refused, self.request_retransmits
        )
    }
}

impl From<ListingError> for RunError {
    fn from(error: ListingError) -> Self {
        match error {
            ListingError::EmptyComponent
            | ListingError::DotComponent
            | ListingError::DotDotComponent
            | ListingError::NulInComponent
            | ListingError::SlashInComponent
            | ListingError::PathTooDeep => Self::Argument(BadArgument("PATH")),
            _ => Self::Listing(error),
        }
    }
}

/// The accepted output before any of it is handed to the writer.
enum Contents {
    Names(Vec<Vec<u8>>),
    File(Vec<u8>),
}

/// Runs one volume read and returns its counts even when it fails.
/// The UUID is drawn for this run and dropped with it.
///
/// The whole result is accepted before output starts. An I/O
/// failure can leave bytes that the writer already accepted.
pub fn run(
    plan: &Plan,
    io: impl Datagram,
    clock: &dyn Clock,
    random: &dyn Rng,
    out: &mut dyn Write,
) -> (Counts, Result<(), RunError>) {
    let mut counts = Counts::default();
    let result = list(plan, io, clock, random, out, &mut counts);
    (counts, result)
}

fn list(
    plan: &Plan,
    io: impl Datagram,
    clock: &dyn Clock,
    random: &dyn Rng,
    out: &mut dyn Write,
    counts: &mut Counts,
) -> Result<(), RunError> {
    let request = Start::sample(clock).map_err(|_| RunError::Clock)?;
    let deadline = deadline_after(clock, ClockKind::Boot, &request.arrival, TIME)
        .map_err(|_| RunError::Clock)?;
    let identity = Identity::draw(random).map_err(|_| RunError::Random)?;
    let procedures = identity.procedures();
    let context = Context {
        cell: &plan.cell,
        protocol: Protocol::Afs3,
        configuration: 1_u128.to_be_bytes(),
        credential: (1, 1),
    };
    // No setting is given, so the specified defaults hold: anonymous access
    // is allowed, without a token and without an authenticated intent.
    let policy = Policy::new(context, None, None, false, false);
    let mut owner = Owner::new(
        io,
        clock,
        random,
        LINK_ENDPOINT,
        Some(policy),
        &procedures,
        (MARGIN, BUDGET),
    )
    .map_err(|_| RunError::Service)?;
    let request = ListingRequest {
        volume: &plan.volume,
        location: plan.location,
        location_loopback_only: plan.location.is_loopback(),
        file_addresses: &plan.files,
        deadline,
        cancel: Arc::new(Never),
    };
    let read = match &plan.operation {
        Operation::Root => owner.list_root(&request).map(Contents::Names),
        Operation::Directory(path) | Operation::File(path) => {
            let components = path
                .as_encoded_bytes()
                .split(|&byte| byte == b'/')
                .collect::<Vec<_>>();
            if matches!(plan.operation, Operation::Directory(_)) {
                owner
                    .list_directory(&request, &components)
                    .map(Contents::Names)
            } else {
                owner
                    .read_file(&request, &components, FileAssembly::WHOLE_FILE_MAX)
                    .map(Contents::File)
            }
        }
    };
    crate::mount::close_owner(&mut owner);
    *counts = Counts::from_owner(
        owner.suspect_count(),
        owner.socket_hints(),
        owner.acceptor_reply_refused(),
        owner.outgoing_counts(),
    );
    drop(owner);
    let contents = read?;
    let closed = clock.sample().map_err(|_| RunError::Clock)?;
    if closed.doubt.boot != deadline.latched_doubt() {
        return Err(RunError::Clock);
    }
    let (bytes, output_error): (_, fn(io::Error) -> RunError) = match contents {
        Contents::Names(names) => (render(&names).into_bytes(), RunError::Output),
        Contents::File(bytes) => (bytes, RunError::FileOutput),
    };
    out.write_all(&bytes)
        .and_then(|()| out.flush())
        .map_err(output_error)
}

/// Renders a complete escaped listing before any write.
fn render(names: &[Vec<u8>]) -> String {
    let mut text = String::new();
    for name in names {
        escape(name, &mut text);
        text.push('\n');
    }
    text
}

/// Appends a name that no terminal reads as anything but text.
fn escape(name: &[u8], text: &mut String) {
    for &octet in name {
        match octet {
            b'\\' => text.push_str("\\\\"),
            0x20..=0x7e => text.push(char::from(octet)),
            _ => {
                // Writing to a string does not fail.
                let _ = write!(text, "\\x{octet:02x}");
            }
        }
    }
}

/// The lab run has no cancel key. Ending the process ends it.
pub(crate) struct Never;

impl Watch for Never {
    fn is_set(&self) -> bool {
        false
    }

    fn register(&self, _waker: Arc<dyn Waker>) -> Result<Registration, WatchFull> {
        Ok(Registration::new(0))
    }

    fn deregister(&self, _registration: Registration) {}
}
