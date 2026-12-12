// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Server-supplied text reaches no encoding and no `Debug` in any form:
//! only its derived value does (`docs/specs/events.md` §5.3; ADR 0004, O5,
//! points 2 and 3, and O6, point 1).

use ironafs_events::{Event, Policy, Role, SERVER_TEXT_MAX, ServerText, catalogue};
use ironafs_test_support::{Property, Source};

use crate::support::{
    field, journald_encoder, parse_journald, parse_journald_forms, syslog_encoder,
};

/// The shortest printable run of server text the checks look for. A
/// shorter run can coincide with IronAFS's own text (the template's words,
/// the digits of a length), so it says nothing about where it came from;
/// that every output is the same for any text of one length covers it.
const RUN_MIN: usize = 8;

fn volume_offline(bytes: &[u8]) -> Event {
    Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 1_u64)
        .unwrap()
        .with("message", ServerText::from_wire(bytes))
        .unwrap()
        .build()
        .unwrap()
}

/// Every text a server text value can reach: both encodings under both
/// policies, with the journald message and field values separately, and
/// the `Debug` of the value and of the event. Every one is printable ASCII.
fn outputs(bytes: &[u8]) -> Vec<String> {
    let event = volume_offline(bytes);
    let mut outputs = vec![
        format!("{:?}", ServerText::from_wire(bytes)),
        format!("{event:?}"),
    ];
    for policy in [Policy::Routine, Policy::RevealIdentifiers] {
        let journald = journald_encoder(policy).encode(&event).unwrap();
        for (_, value) in parse_journald(journald.bytes()).unwrap() {
            outputs.push(String::from_utf8(value).unwrap());
        }
        outputs.push(String::from_utf8(journald.into_bytes()).unwrap());
        let syslog = syslog_encoder(policy).encode(&event).unwrap();
        outputs.push(String::from_utf8(syslog.into_bytes()).unwrap());
    }
    outputs
}

/// The first printable run of `input`, at least [`RUN_MIN`] bytes long,
/// that `output` holds and `fixed` does not. `fixed` is what IronAFS writes
/// in the same place for text of the same length, so a run found there is
/// IronAFS's own text (a field name, a template word), not a sign of a
/// leak. A run is exempt only in the output it is IronAFS's own text in.
fn surviving_run(input: &[u8], output: &[u8], fixed: &str) -> Option<String> {
    let holds =
        |text: &[u8], window: &[u8]| text.windows(RUN_MIN).any(|candidate| candidate == window);
    input
        .split(|byte| !(0x20..=0x7e).contains(byte))
        .flat_map(|run| run.windows(RUN_MIN))
        .find(|window| holds(output, window) && !holds(fixed.as_bytes(), window))
        .map(|window| String::from_utf8_lossy(window).into_owned())
}

#[track_caller]
fn assert_no_run_survives(input: &[u8]) {
    let fixed = outputs(&vec![0; input.len()]);
    let outputs = outputs(input);
    // The outputs are IronAFS's own text for the length and nothing more:
    // a copy of any text, even one made of IronAFS's own words, differs.
    assert_eq!(outputs, fixed);
    for (output, fixed) in outputs.iter().zip(&fixed) {
        assert_eq!(
            surviving_run(input, output.as_bytes(), fixed),
            None,
            "in {output:?}"
        );
    }
}

#[test]
fn a_planted_pass_through_is_found() {
    let input = b"token=s3cr3t /vicepa/u";
    let fixed = "MESSAGE=volume 1 offline: [server text, length 22]";
    let mut output = b"MESSAGE=volume 1 offline: ".to_vec();
    output.extend_from_slice(input);
    assert_eq!(
        surviving_run(input, &output, fixed),
        Some(String::from("token=s3"))
    );
    // A run that is IronAFS's own text in another output is still found in
    // an output where it is not: the exemption is per output.
    let input = b"PRIORITY=4 xx";
    let own = "PRIORITY=4\nMESSAGE=[server text, length 13]";
    let other = "<4>ironafsd msg=\"[server text, length 13]\"";
    assert_eq!(surviving_run(input, own.as_bytes(), own), None);
    assert_eq!(
        surviving_run(input, format!("{other} PRIORITY=4 xx").as_bytes(), other),
        Some(String::from("PRIORITY"))
    );
    // An escaped copy keeps its printable runs, so it is found too.
    let input = b"a\n/vicepa/u";
    let fixed = "msg=\"[server text, length 10]\"";
    assert_eq!(
        surviving_run(input, b"msg=\"a\\x0a/vicepa/u\"", fixed),
        Some(String::from("/vicepa/"))
    );
}

#[test]
fn text_holding_ironafs_own_words_is_not_taken_for_a_leak() {
    // `PRIORITY` and `volume [` are IronAFS's own text in every journald
    // encoding; finding them says nothing about the server's bytes.
    for input in [&b"xx PRIORITY=0 xx"[..], b"volume [omitted]"] {
        assert_no_run_survives(input);
    }
}

#[test]
fn credential_and_path_text_reaches_no_output() {
    for input in [
        &b"token=s3cr3t-value /vicepa/u"[..],
        b"/afs/example.com/user/alice/private notes.txt",
        b"krb5 ticket AAAAAAAAAAAAAAAA\nsession 0123456789",
        b"\"quoted\" \\backslashed\\ text",
    ] {
        assert_no_run_survives(input);
    }
}

#[test]
fn no_printable_run_of_server_text_reaches_any_output() {
    Property::new("no printable run of server text reaches an output").check(
        |source: &mut Source| {
            if source.bool() {
                source.vec_of(0..=SERVER_TEXT_MAX + 20, |source| {
                    u8::try_from(source.u64_in(0x20..=0x7e)).unwrap()
                })
            } else {
                source.bytes(0..=SERVER_TEXT_MAX + 20)
            }
        },
        |bytes| assert_no_run_survives(bytes),
    );
}

#[test]
fn the_outputs_depend_on_server_text_only_through_its_length() {
    Property::new("server text of one length gives one output").check(
        |source: &mut Source| source.bytes(0..=SERVER_TEXT_MAX + 20),
        |bytes| assert_eq!(outputs(bytes), outputs(&vec![0; bytes.len()])),
    );
}

#[test]
fn a_newline_in_server_text_cannot_add_a_journal_field() {
    let event = volume_offline(b"x\nPRIORITY=0\n_PID=1\nMESSAGE_ID=0");
    let encoded = journald_encoder(Policy::Routine).encode(&event).unwrap();
    // No value holds a newline, so every field takes the simple form: the
    // length-prefixed form would frame a raw newline safely and hide it.
    for (name, _, length_prefixed) in parse_journald_forms(encoded.bytes()).unwrap() {
        assert!(!length_prefixed, "{name} took the length-prefixed form");
    }
    let fields = parse_journald(encoded.bytes()).unwrap();
    assert_eq!(field(&fields, "PRIORITY"), Some(&b"4"[..]));
    assert_eq!(field(&fields, "_PID"), None);
    assert_eq!(
        field(&fields, "MESSAGE_ID"),
        Some(&b"771546f4bcf0d0b7054f7530000100c8"[..])
    );
    assert_eq!(
        field(&fields, "IRONAFS_F_MESSAGE"),
        Some(&b"[server text, length 32]"[..])
    );
}
