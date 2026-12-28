// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Observe the same device as the other model cases, with fixture-only edits.

use std::{io::Write as _, sync::Mutex};

use ironafs_fuse::{init::Negotiated, opcode::Opcode};
use ironafs_test_support::lock;

use super::{super::*, Arm};
use crate::mount::tests::listing_wire::{
    ENTRY_SIZE, REPLY_HEADER, REQUEST_HEADER, add_init_flags, dirents, entry_template,
    filter_batch, forget_records, init_flags, invalid, plus_payload, put_u32, read_body,
    regular_types, u32_at, u64_at,
};

// Assume a plus request has the same 40-byte body as READDIR. Record a
// different length or extensions and let the driver refuse the unmodified request.
// Count each nonzero node id sent in a plus record as one possible reference.
// Compare that count and ordinary LOOKUPs with FORGETs observed through unmount.
// Send node id zero for "." and ".." and check whether the listing is complete.
pub(in crate::mount::tests::kernel) struct ListingDevice<D> {
    inner: D,
    arm: Arm,
    state: Mutex<State>,
}

struct State {
    trace: File,
    pending: Option<(u64, Request)>,
    seed: Option<Seed>,
}

struct Seed {
    node: u64,
    entry: [u8; ENTRY_SIZE],
}

enum Request {
    Init {
        offered: u64,
    },
    Lookup {
        parent: u64,
        name: String,
    },
    Page {
        opcode: Opcode,
        size: u32,
        cookie: u64,
    },
}

impl<D> ListingDevice<D> {
    pub(in crate::mount::tests::kernel) fn new(inner: D, arm: Arm, trace: File) -> Self {
        Self {
            inner,
            arm,
            state: Mutex::new(State {
                trace,
                pending: None,
                seed: None,
            }),
        }
    }
}

impl<D: Device> Device for ListingDevice<D> {
    fn receive(&self, bytes: &mut [u8]) -> io::Result<usize> {
        loop {
            let count = self.inner.receive(bytes)?;
            if count == 0 {
                return Ok(count);
            }
            let frame = bytes.get_mut(..count).ok_or_else(invalid)?;
            let number = u32_at(frame, 4)?;
            let unique = u64_at(frame, 8)?;
            let node = u64_at(frame, 16)?;
            let body = frame.get(REQUEST_HEADER..).ok_or_else(invalid)?;
            let mut state = lock(&self.state);
            writeln!(state.trace, "op {number}")?;
            let held = state.seed.as_ref().map(|seed| seed.node);
            let request = match Opcode::from_u32(number) {
                Some(Opcode::Init) if u32_at(body, 0)? == 7 => {
                    let offered = init_flags(body, 16)?;
                    writeln!(state.trace, "offered {offered}")?;
                    Some(Request::Init { offered })
                }
                Some(Opcode::Lookup) => {
                    let name = body.strip_suffix(&[0]).ok_or_else(invalid)?;
                    let name = str::from_utf8(name).map_err(|_| invalid())?.to_owned();
                    writeln!(state.trace, "lookup {node} {name}")?;
                    Some(Request::Lookup { parent: node, name })
                }
                Some(opcode @ Opcode::Readdir) => Some(Request::Page {
                    opcode,
                    size: u32_at(body, 16)?,
                    cookie: u64_at(body, 8)?,
                }),
                Some(opcode @ Opcode::Readdirplus) if self.arm.plus_flags() != 0 => {
                    if let Some((size, cookie)) = read_body(frame)? {
                        // Leave room for the entry prefixes while keeping the driver's cookies.
                        put_u32(frame, 4, Opcode::Readdir.number())?;
                        put_u32(frame, REQUEST_HEADER + 16, size / 4)?;
                        Some(Request::Page {
                            opcode,
                            size,
                            cookie,
                        })
                    } else {
                        writeln!(state.trace, "plus_body_mismatch {}", body.len())?;
                        None
                    }
                }
                Some(Opcode::Forget) => {
                    writeln!(state.trace, "forget {node} {}", u64_at(body, 0)?)?;
                    if held == Some(node) {
                        continue;
                    }
                    None
                }
                Some(Opcode::BatchForget) => {
                    for record in forget_records(body)?.as_chunks::<16>().0 {
                        writeln!(
                            state.trace,
                            "batch {} {}",
                            u64_at(record, 0)?,
                            u64_at(record, 8)?
                        )?;
                    }
                    if let Some(held) = held {
                        let remaining = filter_batch(frame, held)?;
                        if remaining == 0 {
                            continue;
                        }
                        return Ok(remaining);
                    }
                    None
                }
                _ => None,
            };
            state.pending = request.map(|request| (unique, request));
            return Ok(count);
        }
    }

    fn send(&self, bytes: &[u8]) -> io::Result<usize> {
        let unique = u64_at(bytes, 8)?;
        let error = i32::from_le_bytes(u32_at(bytes, 4)?.to_le_bytes());
        let body = bytes.get(REPLY_HEADER..).ok_or_else(invalid)?;
        let mut state = lock(&self.state);
        let request = state
            .pending
            .take()
            .map(|(id, request)| {
                if id == unique {
                    Ok(request)
                } else {
                    Err(invalid())
                }
            })
            .transpose()?;
        let mut possible = 0;
        let mut entries = 0;
        let edited = match request {
            Some(Request::Init { offered }) if error == 0 && self.arm.plus_flags() != 0 => {
                let mut reply = bytes.to_vec();
                add_init_flags(&mut reply[REPLY_HEADER..], offered, self.arm.plus_flags())?;
                Some(reply)
            }
            Some(Request::Page { opcode, size, .. }) if error == 0 => {
                entries = dirents(body).try_fold(0, |count, entry| entry.map(|_| count + 1))?;
                if opcode == Opcode::Readdirplus {
                    let seed = state.seed.as_ref().ok_or_else(invalid)?;
                    let (payload, references) = plus_payload(body, &seed.entry, size as usize)?;
                    possible = references;
                    Some(with_payload(bytes, &payload)?)
                } else if self.arm == Arm::Known {
                    Some(with_payload(bytes, &regular_types(body)?)?)
                } else {
                    None
                }
            }
            _ => None,
        };
        let wire = edited.as_deref().unwrap_or(bytes);
        let count = self.inner.send(wire)?;
        if count != wire.len() {
            return Ok(0);
        }
        match request {
            Some(Request::Init { .. }) if error == 0 => {
                writeln!(
                    state.trace,
                    "accepted {}",
                    init_flags(&wire[REPLY_HEADER..], 32)?
                )?;
            }
            Some(Request::Lookup { parent, name }) if error == 0 => {
                let node = u64_at(body, 0)?;
                writeln!(state.trace, "entry {parent} {name} {node}")?;
                if self.arm.plus_flags() != 0
                    && parent == 1
                    && name == "one"
                    && state.seed.is_none()
                {
                    // Hold the seed's driver node until detach. The driver never saw the
                    // expanded pages, so it must not apply the shared node's FORGETs.
                    state.seed = Some(Seed {
                        node,
                        entry: entry_template(body, self.arm.lifetime())?,
                    });
                }
            }
            Some(Request::Page {
                opcode,
                size,
                cookie,
            }) => {
                let payload = wire.len() - REPLY_HEADER;
                writeln!(
                    state.trace,
                    "page {} {size} {cookie} {payload} {entries} {error}",
                    opcode.number(),
                )?;
                if opcode == Opcode::Readdirplus && entries != possible {
                    writeln!(state.trace, "plus_zero_nodes {}", entries - possible)?;
                }
                if possible != 0 {
                    let node = state.seed.as_ref().ok_or_else(invalid)?.node;
                    writeln!(state.trace, "plus_refs {node} {possible}")?;
                }
            }
            _ => {}
        }
        Ok(bytes.len())
    }

    fn protocol_settled(&self, negotiated: Negotiated) {
        self.inner.protocol_settled(negotiated);
    }
}

fn with_payload(reply: &[u8], payload: &[u8]) -> io::Result<Vec<u8>> {
    let mut edited = reply.get(..REPLY_HEADER).ok_or_else(invalid)?.to_vec();
    edited.extend_from_slice(payload);
    let length = u32::try_from(edited.len()).map_err(|_| invalid())?;
    put_u32(&mut edited, 0, length)?;
    Ok(edited)
}
