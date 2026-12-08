// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent fixtures for handoff grammar and diff excerpts.

use std::cell::Cell;
use std::fmt::Write as _;
use std::io;
use std::rc::Rc;
use std::time::Duration;

use ironafs_test_support::Property;

use super::*;
use crate::intake::{
    Fingerprint,
    tests::{ORIGIN, attempt, digest},
};

const TREE: &str = "0123456789abcdef0123456789abcdef01234567";
const FRAME: Origin<'static> = Origin {
    role: Role::Handoff,
    ..ORIGIN
};

pub(crate) fn quote(text: &str) -> String {
    let mut output = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => output.push_str(r#"\""#),
            '\\' => output.push_str(r"\\"),
            '\n' => output.push_str(r"\n"),
            '\t' => output.push_str(r"\t"),
            ch if ch.is_control() => write!(output, "\\u{:04x}", u32::from(ch)).unwrap(),
            ch => output.push(ch),
        }
    }
    output.push('"');
    output
}

fn frame(diff: &str, entries: &str, departures: &str) -> String {
    format!(
        r#"{{"version":1,"task":"job-1","base_tree":"{TREE}","diff":{},"inventory":[{entries}],"departures":[{departures}]}}"#,
        quote(diff)
    )
}

const ENTRY: &str = r#"{"op":"modify","path":"src/a.rs"}"#;

fn handoff(raw: &[u8]) -> Result<Handoff<'static>, Box<Hold<'static>>> {
    attempt().handoff(FRAME, FRAME, ("job-1", TREE), raw, || ())
}

#[track_caller]
fn refuses(raw: impl AsRef<[u8]>, expected: Reason) {
    let raw = raw.as_ref();
    let hold = handoff(raw).err().expect("refusal releases no handoff");
    assert_eq!(hold.reason, expected);
    assert_eq!(hold.origin, FRAME);
    if expected != Reason::ByteLimit {
        assert_eq!(
            hold.observed.unwrap().fingerprint,
            Fingerprint::Full(digest(raw))
        );
    }
}

#[test]
fn frame_requires_exact_members_tokens_and_identity() {
    let good = frame("+line\n", ENTRY, "");
    let mut padded = good.clone();
    padded.extend(std::iter::repeat_n(' ', 2 * 1024 * 1024 - good.len()));
    let accepted = handoff(padded.as_bytes()).unwrap();
    assert_eq!(accepted.request(), ("job-1", TREE));
    assert_eq!(accepted.diff(), (b"+line\n".as_slice(), digest(b"+line\n")));
    assert_eq!(accepted.record().0, FRAME);
    assert_eq!(
        accepted.frame.fingerprint,
        Fingerprint::Full(digest(padded.as_bytes()))
    );
    assert_eq!(accepted.diff_digest, digest(b"+line\n"));
    assert_ne!(
        accepted.frame.fingerprint,
        Fingerprint::Full(accepted.diff_digest)
    );
    padded.push(' ');
    let over = handoff(padded.as_bytes()).err().unwrap();
    assert_eq!(over.reason, Reason::ByteLimit);
    assert_eq!(
        over.observed.unwrap().fingerprint,
        Fingerprint::Prefix(digest(padded.as_bytes()))
    );

    for spelling in ["1.0", "1e0", r#""1""#] {
        refuses(
            good.replace("version\":1", &format!("version\":{spelling}")),
            Reason::Invalid("version"),
        );
    }
    for suffix in [
        r#","extra":0}"#,
        r#","version":1}"#,
        r#","vers\u0069on":1}"#,
    ] {
        refuses(
            format!("{}{suffix}", good.strip_suffix('}').unwrap()),
            Reason::Invalid("frame members"),
        );
    }
    refuses(
        good.replace(r#","departures":[]"#, ""),
        Reason::Invalid("frame members"),
    );
    for entry in [
        r#"{"path":"src/a.rs"}"#,
        r#"{"op":"add","path":"a","extra":0}"#,
        r#"{"op":"add","path":"a","path":"a"}"#,
    ] {
        refuses(
            frame("x\n", entry, ""),
            Reason::Invalid("inventory members"),
        );
    }
    for (wrong, field) in [
        (good.replace("job-1", "Job-1"), "identity"),
        (good.replace(TREE, &"a".repeat(40)), "identity"),
        (good.replace(TREE, &"0".repeat(40)), "base tree"),
        (good.replace(TREE, &TREE.to_ascii_uppercase()), "base tree"),
        (good.replace(TREE, TREE.get(..39).unwrap()), "base tree"),
        (good.replace("job-1", "-job"), "task"),
        (good.replace("job-1", ""), "task"),
        (good.replace("job-1", "job/1"), "task"),
        (good.replace("job-1", &"x".repeat(65)), "task"),
    ] {
        refuses(wrong, Reason::Invalid(field));
    }
    for raw in [
        format!("\u{feff}{good}").into_bytes(),
        format!("{good} text").into_bytes(),
        format!("{good} {{}}").into_bytes(),
        good.strip_suffix('}').unwrap().as_bytes().to_vec(),
        b"{ \"diff\": \"\xff\" }".to_vec(),
    ] {
        refuses(raw, Reason::Json);
    }
}

#[test]
fn frame_caps_decoded_diff_inventory_and_departures() {
    let at_bytes = format!("{}{}", "x".repeat(8191), "\n").repeat(64);
    for (diff, over, reason) in [
        (at_bytes.clone(), format!("{at_bytes}x"), "diff bytes"),
        ("\n".repeat(32_768), "\n".repeat(32_769), "diff lines"),
        (
            format!("{}\n", "x".repeat(8192)),
            format!("{}\n", "x".repeat(8193)),
            "diff line bytes",
        ),
    ] {
        assert_eq!(
            handoff(frame(&diff, ENTRY, "").as_bytes()).unwrap().diff,
            diff
        );
        refuses(frame(&over, ENTRY, ""), Reason::Invalid(reason));
    }
    refuses(frame("", ENTRY, ""), Reason::Invalid("diff bytes"));
    for character in ['\r', '\x7f', '\u{2028}', '\u{2029}', '\u{202e}'] {
        refuses(
            frame(&format!("a{character}b\n"), ENTRY, ""),
            Reason::Invalid("diff characters"),
        );
    }
    let entries = (0..64)
        .map(|i| format!(r#"{{"op":"add","path":"p{i:02}"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let notes = [vec![quote(&"x".repeat(511)); 16], vec![quote("x"); 16]]
        .concat()
        .join(",");
    let accepted = handoff(frame("x", &entries, &notes).as_bytes()).unwrap();
    let (inventory, departures) = accepted.controller_declarations();
    assert_eq!(inventory.len(), 64);
    assert_eq!(inventory.first().unwrap().op, Operation::Add);
    assert_eq!(departures.len(), 32);
    assert_eq!(
        accepted.departures.iter().map(String::len).sum::<usize>(),
        8192
    );
    refuses(
        frame("x", &format!("{entries},{ENTRY}"), ""),
        Reason::Invalid("inventory count"),
    );
    refuses(frame("x", "", ""), Reason::Invalid("inventory count"));
    refuses(
        frame("x", ENTRY, &format!("{notes},\"x\"")),
        Reason::Invalid("departure count"),
    );
    let limit = quote(&"x".repeat(512));
    assert_eq!(
        handoff(frame("x", ENTRY, &limit).as_bytes())
            .unwrap()
            .departures[0]
            .len(),
        512
    );
    refuses(
        frame("x", ENTRY, &quote(&"x".repeat(513))),
        Reason::Invalid("departure text"),
    );
    refuses(
        frame(
            "x",
            ENTRY,
            &format!("{limit},{}", vec![limit.clone(); 16].join(",")),
        ),
        Reason::Invalid("departure bytes"),
    );
    for invalid in [
        "", "a\nb", "\r", "\x7f", "\u{80}", "\u{61c}", "\u{200e}", "\u{2069}", "\u{202e}",
        "\u{2028}", "\u{2029}",
    ] {
        refuses(
            frame("x", ENTRY, &quote(invalid)),
            Reason::Invalid("departure text"),
        );
    }
    refuses(
        frame("x", ENTRY, &quote("a\tb")),
        Reason::Invalid("departure text"),
    );
}

#[test]
fn frame_requires_ordered_unique_inventory_and_portable_literal_paths() {
    for (entries, reason) in [
        (format!("{ENTRY},{ENTRY}"), "inventory order"),
        (
            format!("{ENTRY},{}", r#"{"op":"delete","path":"a"}"#),
            "inventory order",
        ),
        (ENTRY.replace("modify", "rename"), "inventory op"),
    ] {
        refuses(frame("x", &entries, ""), Reason::Invalid(reason));
    }
    let path_at_limit = format!("{}/{}/{}", "a".repeat(80), "b".repeat(80), "c".repeat(18));
    let depth_at_limit = "x/".repeat(15) + "y";
    for path in [
        &path_at_limit,
        &depth_at_limit,
        "com0/LpT0/.test/a-b_0.txt",
        "com10/lpt10",
    ] {
        let entries = format!(r#"{{"op":"delete","path":{}}}"#, quote(path));
        assert_eq!(
            handoff(frame("x", &entries, "").as_bytes())
                .unwrap()
                .inventory[0]
                .path,
            path
        );
    }
    for invalid in [
        "",
        "/x",
        "x/",
        "x//y",
        "./y",
        "x/..",
        ".GiT/x",
        "x/.git",
        "-a/x",
        "x/-a",
        "a./x",
        "x/b.",
        "a b",
        "é",
        "a:b",
        "a\\b",
        "a$b",
        "~x",
        "a%2fb",
        "a+b",
        ".hidden./x",
        "con/x",
        "x/PrN.txt",
        "aux.ext/x",
        "NUL.a.b",
        "cOm1/q",
        "q/Lpt9.txt",
        &"x".repeat(81),
        &format!("{path_at_limit}x"),
        &format!("x/{depth_at_limit}"),
    ] {
        let entries = format!(r#"{{"op":"add","path":{}}}"#, quote(invalid));
        refuses(frame("x", &entries, ""), Reason::Invalid("inventory path"));
    }
}

#[test]
fn diff_excerpts_cover_every_chunk_with_full_diff_metadata() {
    let diff = "x\n".to_owned() + &"\t".repeat(8192) + "\n" + &"é://WwW.\u{e0001}\n".repeat(501);
    let accepted = handoff(frame(&diff, ENTRY, "").as_bytes()).unwrap();
    let parts = accepted.diff_excerpts();
    assert!(parts.len() >= 3);
    let mut text = String::new();
    for (index, part) in parts.iter().enumerate() {
        let chunk = part.excerpt.as_plain_text();
        assert!(chunk.len() <= 65_536 && chunk.lines().count() <= 500);
        assert_eq!(part.part, index + 1);
        assert_eq!(part.total, parts.len());
        assert_eq!(part.bytes, diff.len());
        assert_eq!(part.lines, 503);
        assert_eq!(part.digest, digest(diff.as_bytes()));
        assert!(!chunk.ends_with("\\u{"));
        text.push_str(chunk);
    }
    assert_eq!(
        text,
        "x\n".to_owned()
            + &r"\u{0009}".repeat(8192)
            + "\n"
            + &"é[:]//WwW[.]\\u{E0001}\n".repeat(501)
    );
}

#[test]
fn frame_preserves_seeded_decoded_bytes_and_refuses_a_second_document() {
    Property::new("handoff preserves escaped diff bytes and admits one document").check(
        |source| {
            let number = source.usize_in(0..=999);
            let count = source.usize_in(1..=20);
            format!("+é {number} \" \\ \t\n").repeat(count)
        },
        |diff| {
            let raw = frame(diff, ENTRY, " \"annotation\" ");
            assert_eq!(handoff(raw.as_bytes()).unwrap().diff, *diff);
            refuses(format!("{raw} null"), Reason::Json);
        },
    );
}

#[test]
fn departures_refuse_control_and_format_characters() {
    let raw = r#"{"version":1,"task":"job-1","base_tree":"0123456789abcdef0123456789abcdef01234567","diff":"+x\n","inventory":[{"op":"add","path":"www.evil.invalid"}],"departures":["\tsee https://evil.invalid and www.evil.invalid\u200b\u00ad\ufeff\udb40\udc41"]}"#;
    refuses(raw, Reason::Invalid("departure text"));
    for character in [
        '\t',
        '\u{200b}',
        '\u{ad}',
        '\u{feff}',
        '\u{e0041}',
        '\u{2028}',
        '\u{2029}',
    ] {
        refuses(
            frame("+x\n", ENTRY, &quote(&format!("see{character}"))),
            Reason::Invalid("departure text"),
        );
    }
}

#[test]
fn declarations_have_inert_path_and_departure_displays() {
    let raw = frame(
        "+x\n",
        r#"{"op":"add","path":"www.evil.invalid"}"#,
        &quote("https://evil.invalid and www.evil.invalid"),
    );
    let accepted = handoff(raw.as_bytes()).unwrap();
    let (op, path) = accepted.inventory_excerpts().next().unwrap();
    assert_eq!(op, Operation::Add);
    assert_eq!(path.as_plain_text(), "www[.]evil.invalid");
    let note = accepted.departure_excerpts().next().unwrap();
    assert_eq!(
        note.as_plain_text(),
        "https[:]//evil.invalid and www[.]evil.invalid"
    );
    let (entries, departures) = accepted.controller_declarations();
    assert_eq!(entries.first().unwrap().path, "www.evil.invalid");
    assert_eq!(
        departures.first().unwrap(),
        "https://evil.invalid and www.evil.invalid"
    );
}

#[test]
fn handoff_refuses_json_limits_at_intake_boundary() {
    crate::intake::tests::json_limits(512, 160, 3, |wire, refused| {
        let reason = if refused {
            Reason::Json
        } else {
            Reason::Invalid("frame members")
        };
        refuses(wire, reason);
    });
}

#[test]
fn handoff_refuses_every_mismatched_origin_field() {
    let raw = frame("+x\n", ENTRY, "");
    for origin in [
        Origin {
            source: "other",
            ..FRAME
        },
        Origin {
            repo: "other",
            ..FRAME
        },
        Origin { run: 2, ..FRAME },
        Origin {
            attempt: 1,
            ..FRAME
        },
        Origin { job: 4, ..FRAME },
        Origin {
            step: "other",
            ..FRAME
        },
    ] {
        let hold = attempt()
            .handoff(FRAME, origin, ("job-1", TREE), raw.as_bytes(), || ())
            .err()
            .expect("mismatched handoff released");
        assert_eq!(hold.reason, Reason::Identity);
        assert_eq!(hold.origin, origin);
        assert_eq!(
            hold.observed.unwrap().fingerprint,
            Fingerprint::Full(digest(raw.as_bytes()))
        );
    }
}

#[test]
fn handoff_wrong_role_keeps_the_smaller_capture_cap() {
    let origin = Origin {
        role: Role::Extent { offset: 0 },
        ..FRAME
    };
    let hold = attempt()
        .handoff(FRAME, origin, ("job-1", TREE), &b"x"[..], || ())
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Identity);
    let wire = vec![b'x'; 65_538];
    let hold = attempt()
        .handoff(FRAME, origin, ("job-1", TREE), wire.as_slice(), || ())
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::ByteLimit);
    assert_eq!(hold.observed.unwrap().bytes, 65_537);
}

#[test]
fn handoff_caps_hunk_prefixes_without_parsing_grammar() {
    let at = "@@ data\n+line\n".repeat(1024);
    assert!(handoff(frame(&at, ENTRY, "").as_bytes()).is_ok());
    refuses(
        frame(&(at + "@@ overflow\n"), ENTRY, ""),
        Reason::Invalid("diff hunks"),
    );
}

#[test]
fn handoff_classifies_failed_diff_hash_by_deadline() {
    let diff = "+x\n";
    let raw = frame(diff, ENTRY, "");
    for (elapsed_on_error, reason) in [
        (119, Reason::Hash(io::ErrorKind::Other)),
        (120, Reason::Deadline),
    ] {
        let elapsed = Rc::new(Cell::new(Duration::from_secs(119)));
        let provider = |bytes: &[u8], _: Duration| {
            if bytes == diff.as_bytes() {
                elapsed.set(Duration::from_secs(elapsed_on_error));
                Err(io::ErrorKind::Other.into())
            } else {
                assert_eq!(bytes, raw.as_bytes());
                Ok(*digest(bytes).as_bytes())
            }
        };
        let hold = Attempt::with_elapsed(&provider, Rc::clone(&elapsed))
            .handoff(FRAME, FRAME, ("job-1", TREE), raw.as_bytes(), || ())
            .err()
            .expect("a failed diff hash must hold the handoff");
        assert_eq!(hold.origin, FRAME);
        assert_eq!(
            hold.observed,
            Some(Observation {
                bytes: raw.len(),
                fingerprint: Fingerprint::Full(digest(raw.as_bytes())),
            })
        );
        assert_eq!(hold.reason, reason);
    }
}
