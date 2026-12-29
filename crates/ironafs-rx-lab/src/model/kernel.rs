// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Model observations and reply changes for the Linux crossing fixture.

use std::{cell::Cell, io::Write as _};

use ironafs_rx::packet::Header;

use super::*;

const REPLACEMENT: VolumeId = VolumeId(0x2000_0020);

#[derive(Debug, Default)]
pub(super) struct CrossingControls {
    pub(super) condition: String,
    second_address: Cell<bool>,
    callback_call: Cell<u32>,
}

impl Models {
    pub(crate) fn lose_first_kind_request(&mut self) {
        self.drop_kind_request.set(true);
    }

    pub(crate) fn set_crossing_condition(&mut self, condition: String) {
        if let Some(second) = self.second.as_mut() {
            second.id = if condition == "second-replaced" {
                REPLACEMENT
            } else {
                SECOND_ID
            };
        }
        self.crossing.condition = condition;
    }

    pub(super) fn apply_directory_rights(
        &self,
        volume: VolumeId,
        vnode: u32,
        fetch: bool,
        status: &mut [u8],
    ) -> Option<()> {
        if (self.deny_many_lookup || (fetch && self.deny_many_fetch))
            && volume == VOLUME_ID
            && vnode == tree::MANY
        {
            for offset in [28, 32] {
                write_word(status, offset, 1)?;
            }
        }
        Some(())
    }

    pub(crate) fn full_crossing_directories(&mut self) -> io::Result<()> {
        tree::add_depth_edges(&mut self.tree, true)?;
        let second = self.second.as_mut().ok_or(io::ErrorKind::InvalidInput)?;
        tree::add_depth_edges(&mut second.tree, false)
    }

    pub(super) fn trace_request(
        &self,
        mut calls: &std::fs::File,
        head: Header,
        body: &[u8],
    ) -> Option<()> {
        let opcode = word(body, 0)?;
        if self.second.is_none() {
            return writeln!(calls, "{} {opcode}", head.service.0).ok();
        }
        let connection = head.connection;
        match opcode {
            527 => {
                let name = str::from_utf8(body.get(8..17)?).ok()?;
                writeln!(calls, "entry {name} {connection}")
            }
            533 => writeln!(calls, "address {connection}"),
            132 => writeln!(
                calls,
                "status {:x} {} {connection}",
                word(body, 4)?,
                word(body, 8)?
            ),
            fs::InlineBulkStatus::OPCODE => {
                writeln!(calls, "kinds {} {connection}", word(body, 4)?)
            }
            65_537 => {
                let (volume, vnode, offset, wanted) = fetch_fields(body)?;
                writeln!(
                    calls,
                    "fetch {volume:x} {vnode} {offset} {wanted} {connection}"
                )
            }
            _ => return None,
        }
        .ok()
    }
}

fn fetch_fields(request: &[u8]) -> Option<(u32, u32, u32, u32)> {
    Some((
        word(request, 4)?,
        word(request, 8)?,
        word(request, 20)?,
        word(request, 28)?,
    ))
}

/// Records the request geometry and the count in its model reply.
pub(super) fn trace_data_reply(
    mut calls: &std::fs::File,
    request: &[u8],
    answer: &[u8],
) -> Option<()> {
    if word(request, 0)? == 65_537 {
        let (volume, vnode, offset, wanted) = fetch_fields(request)?;
        writeln!(
            calls,
            "data {volume:x} {vnode} {offset} {wanted} {}",
            word(answer, 4)?,
        )
        .ok()?;
    }
    Some(())
}

impl CrossingControls {
    fn location_condition(&self, second: bool) -> Option<&str> {
        let prefix = if second { "second-" } else { "binding-" };
        self.condition
            .split(',')
            .find_map(|condition| condition.strip_prefix(prefix))
    }

    pub(super) fn address_would_abort(&self, body: &[u8]) -> bool {
        self.second_address.get()
            && self.location_condition(true) == Some("uuid")
            && word(body, 0) == Some(533)
    }

    pub(super) fn answer(
        &self,
        endpoint: Peer,
        key: SendHeader,
        request: &[u8],
        mut answer: Vec<u8>,
    ) -> Option<Vec<Vec<u8>>> {
        let opcode = word(request, 0)?;
        if opcode == 527 {
            let second = request.get(8..17)? == SECOND_VOLUME.as_bytes();
            self.second_address.set(second);
            let condition = self.location_condition(second);
            match condition {
                Some("silent") => return None,
                Some("abort") => return Some(vec![packet(key, 0, 4, 0, &1_u32.to_be_bytes())]),
                Some("malformed" | "break-malformed") => answer.truncate(1),
                Some("duplicate-offline") => {
                    write_word(&mut answer, 992, VOLUME_ID.0)?;
                    write_word(&mut answer, 940, 0)?;
                }
                Some("replaced") => write_word(&mut answer, 992, REPLACEMENT.0)?,
                Some("rw") => write_word(&mut answer, 992, 0x2000_0021)?,
                Some("ro" | "ro-offline") => {
                    write_word(&mut answer, 996, 0x2000_0022)?;
                    if condition == Some("ro-offline") {
                        write_word(&mut answer, 940, 0)?;
                        write_word(&mut answer, 992, 0)?;
                    }
                }
                Some("missing") => write_word(&mut answer, 996, 0)?,
                Some("uuid") => write_word(&mut answer, 264, 0x8765_4321)?,
                Some("offline") => write_word(&mut answer, 940, 0)?,
                _ => {}
            }
        } else if opcode == 533 {
            match self.location_condition(self.second_address.get()) {
                Some("foreign" | "break-foreign") => {
                    answer.get_mut(56..60)?.copy_from_slice(&[192, 0, 2, 99]);
                }
                Some("bad-address") => answer.truncate(1),
                Some("uuid") => return Some(vec![packet(key, 0, 4, 0, &1_u32.to_be_bytes())]),
                _ => {}
            }
        } else if endpoint == ENDPOINTS[1] && opcode != fs::InlineBulkStatus::OPCODE {
            self.file(opcode, request, &mut answer)?;
        }
        reply(key, &answer).ok()
    }

    /// Queues a synthetic server reset behind the deciding location reply.
    pub(super) fn after_location(&self, peer: Peer, bytes: &[u8]) -> Option<Vec<u8>> {
        let request = bytes.get(HEADER_SIZE..)?;
        let opcode = word(request, 0)?;
        if peer != ENDPOINTS[0]
            || !self.second_address.get()
            || !matches!(
                (self.condition.as_str(), opcode),
                ("second-break-foreign", 533) | ("second-break-malformed", 527)
            )
        {
            return None;
        }
        let call = self.callback_call.get().checked_add(1)?;
        self.callback_call.set(call);
        let callback = SendHeader {
            epoch: 81,
            connection: 12,
            call,
            serial: call,
            service: ServiceId(1),
        };
        Some(packet(callback, 1, 1, 5, &204_u32.to_be_bytes()))
    }

    fn file(&self, opcode: u32, request: &[u8], answer: &mut Vec<u8>) -> Option<()> {
        let vol = VolumeId(word(request, 4)?);
        let node = word(request, 8)?;
        let fetch = opcode == 65_537;
        let status = answer.len().checked_sub(120)?;
        let status_bytes = answer.get_mut(status..)?;
        let condition = self.condition.split(',').next().unwrap_or_default();
        match (condition, vol, node, fetch) {
            ("binding-root-missing", VOLUME_ID, 1, false)
            | ("second-root-missing", SECOND_ID, 1, false) => return None,
            ("second-root-file", SECOND_ID, 1, false)
            | ("holder-replay-file", VOLUME_ID, 31, false)
            | ("text-kind", VOLUME_ID, 32, true) => {
                write_word(status_bytes, 4, 1)?;
            }
            ("second-root-link", SECOND_ID, 1, false) => write_word(status_bytes, 4, 3)?,
            ("second-root-unknown", SECOND_ID, 1, false) => write_word(status_bytes, 4, 91)?,
            ("holder-status-denied", VOLUME_ID, 31, false)
            | ("text-status-denied", VOLUME_ID, 32, false)
            | ("target-denied", SECOND_ID, 1, _) => {
                write_word(status_bytes, 28, 1)?;
                write_word(status_bytes, 32, 1)?;
            }
            ("holder-lookup-only", VOLUME_ID, 31, _) => {
                write_word(status_bytes, 28, 8)?;
                write_word(status_bytes, 32, 8)?;
            }
            ("holder-fetch-undecided", VOLUME_ID, 31, true) => {
                write_word(status_bytes, 28, 1)?;
                answer.get_mut(8..status)?.fill(0);
            }
            ("holder-fetch-denied" | "holder-fetch-changed", VOLUME_ID, 31, true)
            | ("text-fetch-denied" | "text-fetch-changed", VOLUME_ID, 32, true) => {
                write_word(status_bytes, 28, 1)?;
                write_word(status_bytes, 32, 1)?;
                if condition.ends_with("changed") {
                    write_word(status_bytes, 16, 22)?;
                }
                answer.get_mut(8..status)?.fill(0);
            }
            ("holder-unequal", VOLUME_ID, 31, false) | ("text-unequal", VOLUME_ID, 32, false) => {
                write_word(status_bytes, 28, 1)?;
            }
            ("text-execute", VOLUME_ID, 32, true) => write_word(status_bytes, 36, 0o755)?,
            ("text-extent", VOLUME_ID, 32, true) => write_word(status_bytes, 12, 9)?,
            ("holder-removed" | "holder-replaced", VOLUME_ID, 31, true) => {
                let replaced = [("enter", 34)];
                let names = if condition == "holder-replaced" {
                    replaced.as_slice()
                } else {
                    &[]
                };
                let contents = tree::directory(31, names).ok()?;
                answer.get_mut(8..status)?.copy_from_slice(&contents);
            }
            ("text-retarget", VOLUME_ID, 32, true) => {
                answer.get_mut(8..status)?.copy_from_slice(b"%vol.only1.");
            }
            ("target-page-version", SECOND_ID, 1, true) => {
                write_word(status_bytes, 16, 22)?;
                write_word(status_bytes, 28, 1)?;
                write_word(status_bytes, 32, 1)?;
                answer.get_mut(8..status)?.fill(0);
            }
            ("text-frame", VOLUME_ID, 32, true) => answer.truncate(1),
            _ => {}
        }
        Some(())
    }
}
