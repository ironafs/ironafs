// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reduce one synthetic mount trace to a JSON line.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    ops::Range,
};

use ironafs_fuse::opcode::Opcode;

#[derive(Default)]
pub(super) struct Summary {
    offered: Option<u64>,
    accepted: Option<u64>,
    opcodes: BTreeMap<u32, u64>,
    unknown: BTreeSet<u32>,
    directory: BTreeSet<u64>,
    lookups: BTreeMap<u64, BTreeMap<String, u64>>,
    pages: Vec<String>,
    refs: BTreeMap<u64, References>,
    forget_requests: u64,
    batch_requests: u64,
    batch_records: u64,
    forget_nlookup: u64,
    command_forget_nlookup: u64,
    plus_body_mismatches: BTreeMap<u32, u64>,
    plus_zero_nodes: u64,
    calls: u64,
    request_octets: u64,
    replies: u64,
    reply_octets: u64,
    repeated_requests: u64,
    invalid_payload_trace: bool,
    command_success: bool,
    names: usize,
    complete: bool,
}

#[derive(Default)]
struct References {
    lookup: u64,
    plus_possible: u64,
    forgotten: u64,
    over_forgotten: bool,
}

impl Summary {
    pub(super) fn new(events: &str, command: Range<usize>, rpc: &str) -> Self {
        let mut summary = Self::default();
        let mut offset = 0;
        for line in events.split_inclusive('\n') {
            let in_command = command.contains(&offset);
            offset += line.len();
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            match fields.as_slice() {
                ["offered", flags] => summary.offered = Some(flags.parse().unwrap()),
                ["accepted", flags] => summary.accepted = Some(flags.parse().unwrap()),
                ["op", opcode] => {
                    let opcode = opcode.parse().unwrap();
                    if in_command {
                        *summary.opcodes.entry(opcode).or_default() += 1;
                    }
                    match Opcode::from_u32(opcode) {
                        Some(Opcode::Forget) => summary.forget_requests += 1,
                        Some(Opcode::BatchForget) => summary.batch_requests += 1,
                        None => {
                            summary.unknown.insert(opcode);
                        }
                        _ => {}
                    }
                }
                ["lookup", parent, name] if in_command => {
                    let names = summary.lookups.entry(parent.parse().unwrap()).or_default();
                    *names.entry((*name).to_owned()).or_default() += 1;
                }
                ["entry", parent, name, node] => {
                    let node = node.parse().unwrap();
                    if node != 0 {
                        summary.refs.entry(node).or_default().lookup += 1;
                        if *parent == "1" && *name == "many" {
                            summary.directory.insert(node);
                        }
                    }
                }
                ["plus_refs", node, count] => {
                    summary
                        .refs
                        .entry(node.parse().unwrap())
                        .or_default()
                        .plus_possible += count.parse::<u64>().unwrap();
                }
                [kind @ ("forget" | "batch"), node, count] => {
                    let node = node.parse().unwrap();
                    let count: u64 = count.parse().unwrap();
                    let refs = summary.refs.entry(node).or_default();
                    refs.forgotten += count;
                    refs.over_forgotten |= refs.forgotten > refs.lookup + refs.plus_possible;
                    summary.forget_nlookup += count;
                    summary.batch_records += u64::from(*kind == "batch");
                    if in_command {
                        summary.command_forget_nlookup += count;
                    }
                }
                ["page", opcode, size, cookie, payload, entries, error] if in_command => {
                    let cookie: u64 = cookie.parse().unwrap();
                    summary.pages.push(format!(
                        r#"{{"opcode":{opcode},"size":{size},"cookie":"0x{cookie:x}","payload_octets":{payload},"entries":{entries},"error":{error}}}"#
                    ));
                }
                ["plus_body_mismatch", length] => {
                    *summary
                        .plus_body_mismatches
                        .entry(length.parse().unwrap())
                        .or_default() += 1;
                }
                ["plus_zero_nodes", count] if in_command => {
                    summary.plus_zero_nodes += count.parse::<u64>().unwrap();
                }
                _ => {}
            }
        }
        let mut requests = BTreeSet::new();
        let mut replies = BTreeSet::new();
        for line in rpc.lines() {
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            match fields.as_slice() {
                ["request", call, octets] if requests.insert(*call) => {
                    summary.calls += 1;
                    summary.request_octets += octets.parse::<u64>().unwrap();
                }
                ["request", _, _] => summary.repeated_requests += 1,
                ["reply", call, octets] if replies.insert(*call) => {
                    summary.replies += 1;
                    summary.reply_octets += octets.parse::<u64>().unwrap();
                }
                ["reply", _, _] => {}
                _ => summary.invalid_payload_trace = true,
            }
        }
        summary.invalid_payload_trace |= !replies.is_subset(&requests);
        summary
    }

    pub(super) fn command_status(&mut self, success: bool, names: usize, complete: bool) {
        self.command_success = success;
        self.names = names;
        self.complete = complete;
    }

    pub(super) fn valid(&self) -> bool {
        self.unknown.is_empty()
            && !self.invalid_payload_trace
            && self
                .offered
                .zip(self.accepted)
                .is_some_and(|(offer, accepted)| accepted & !offer == 0)
            && self
                .refs
                .iter()
                .all(|(&node, refs)| node == 1 || refs.plus_possible != 0 || !refs.over_forgotten)
    }

    pub(super) fn json(&self, arm: &str, command: &str, kernel: &str, ls: &str) -> String {
        let mut directory = BTreeMap::new();
        let mut other = BTreeMap::new();
        for (&parent, names) in &self.lookups {
            if self.directory.contains(&parent) {
                for (name, count) in names {
                    *directory.entry(name.clone()).or_default() += count;
                }
            } else if parent != 1 {
                other.insert(parent, counts(names));
            }
        }
        let mut fields = vec![
            format!("\"arm\":{}", string(arm)),
            format!("\"command\":{}", string(command)),
            format!("\"kernel_release\":{}", string(kernel)),
            format!("\"ls_version\":{}", string(ls)),
            format!("\"flags_offered\":{}", flags(self.offered)),
            format!("\"flags_accepted\":{}", flags(self.accepted)),
            format!("\"opcodes\":{}", counts(&self.opcodes)),
            format!(
                "\"unknown_opcodes\":{:?}",
                self.unknown.iter().collect::<Vec<_>>()
            ),
            format!(
                r#""lookups":{{"root":{},"directory":{},"other":{}}}"#,
                self.lookups.get(&1).map_or_else(|| "{}".to_owned(), counts),
                counts(&directory),
                object(
                    other
                        .into_iter()
                        .map(|(node, names)| (node.to_string(), names))
                ),
            ),
            format!("\"pages\":[{}]", self.pages.join(",")),
        ];
        fields.push(format!(
            r#""forget":{{"requests":{},"batch_requests":{},"batch_records":{},"nlookup":{},"command_nlookup":{}}}"#,
            self.forget_requests, self.batch_requests, self.batch_records,
            self.forget_nlookup, self.command_forget_nlookup,
        ));
        let refs = object(self.refs.iter().map(|(node, refs)| {
            let References { lookup, plus_possible, forgotten, .. } = *refs;
            let difference = i128::from(lookup) + i128::from(plus_possible) - i128::from(forgotten);
            (node.to_string(), format!(
                r#"{{"lookup":{lookup},"plus_possible":{plus_possible},"forgotten":{forgotten},"difference":{difference}}}"#
            ))
        }));
        fields.push(format!("\"references\":{refs}"));
        fields.push(format!(
            r#""plus_body_mismatches":{},"plus_zero_nodes":{},"server":{{"calls":{},"replies":{},"request_octets":{},"reply_octets":{},"repeated_requests":{}}},"command_success":{},"names":{},"listing_complete":{},"trace_valid":{}"#,
            counts(&self.plus_body_mismatches), self.plus_zero_nodes, self.calls, self.replies,
            self.request_octets, self.reply_octets, self.repeated_requests,
            self.command_success, self.names, self.complete, self.valid(),
        ));
        format!("{{{}}}", fields.join(","))
    }
}

fn flags(mask: Option<u64>) -> String {
    mask.map_or_else(|| "null".to_owned(), |mask| format!("\"0x{mask:016x}\""))
}

fn counts<K: ToString>(counts: &BTreeMap<K, u64>) -> String {
    object(
        counts
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string())),
    )
}

fn object(fields: impl Iterator<Item = (String, String)>) -> String {
    let fields: Vec<_> = fields
        .map(|(key, value)| format!("{}:{value}", string(&key)))
        .collect();
    format!("{{{}}}", fields.join(","))
}

fn string(value: &str) -> String {
    let mut out = String::from("\"");
    for char in value.chars() {
        match char {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0}'..='\u{1f}' => write!(out, "\\u{:04x}", u32::from(char)).unwrap(),
            _ => out.push(char),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
#[path = "results/tests.rs"]
mod tests;
