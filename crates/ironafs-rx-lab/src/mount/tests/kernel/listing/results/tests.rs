// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn command_counts_exclude_setup_and_reference_counts_include_teardown() {
    let setup = "op 26\noffered 8192\naccepted 8192\nentry 1 one 6\n";
    let command = "op 1\nlookup 1 many\nentry 1 many 7\nop 44\npage 44 4096 0 480 3 0\nplus_refs 6 1\nplus_zero_nodes 2\n";
    let teardown = "op 42\nbatch 6 1\nbatch 7 1\n";
    let events = format!("{setup}{command}{teardown}");
    let mut summary = Summary::new(
        &events,
        setup.len()..setup.len() + command.len(),
        "request 1:2:3:4 32\nreply 1:2:3:4 1024\nrequest 1:2:3:4 32\nreply 1:2:3:4 1024\n",
    );
    summary.command_status(true, 1, true);
    assert!(summary.valid());
    let line = summary.json("P", "ls", "a", "ls \"version\"\t");
    assert!(line.contains(r#""ls_version":"ls \"version\"\u0009""#));
    assert!(line.contains(r#""opcodes":{"1":1,"44":1}"#));
    assert!(line.contains(r#""root":{"many":1}"#));
    assert!(
        line.contains(r#""batch_requests":1,"batch_records":2,"nlookup":2,"command_nlookup":0"#)
    );
    assert!(line.contains(r#""6":{"lookup":1,"plus_possible":1,"forgotten":1,"difference":1}"#));
    assert!(line.contains(r#""plus_zero_nodes":2"#));
    assert!(line.contains(
        r#""calls":1,"replies":1,"request_octets":32,"reply_octets":1024,"repeated_requests":1"#
    ));
}

#[test]
fn ordinary_over_forgetting_and_unknown_opcodes_invalidate_the_trace() {
    let start = "offered 0\naccepted 0\nentry 1 one 6\n";
    for (events, valid) in [
        ("op 2\nforget 6 1\n", true),
        ("op 2\nforget 6 2\n", false),
        ("op 99999\n", false),
        ("plus_refs 6 1\nop 2\nforget 6 3\n", true),
    ] {
        let raw = format!("{start}{events}");
        assert_eq!(
            Summary::new(&raw, start.len()..raw.len(), "").valid(),
            valid
        );
    }
}
