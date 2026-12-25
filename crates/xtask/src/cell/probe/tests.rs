// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the servers' answers and for asking until one is
//! right; and the measured answers the cell's other tests replay.

use std::net::Ipv4Addr;

use super::{
    file_servers_ready, is_created, is_in_database, is_on_fileserver, is_sync_site, is_version,
    right_answers, volume_name,
};
use crate::cell::Failure;
use crate::cell::archive::tests::dump_text;
use crate::cell::owned::tests::{name, run_id};
use crate::cell::runtime::Ran;
use crate::cell::runtime::tests::{FakeRun, failed, ok};
use crate::cell::services::Cell;
use crate::fixture::replace_once as planted;

/// The record of the bring-up measurement.
const RECORD: &str = include_str!("../../../../../docs/reviews/evidence/269/cell-bring-up.txt");

/// The addresses the tests put where the record shows `db` and `fs`: the
/// second starts as a foreign one does ([`FOREIGN`]).
pub(in crate::cell) const DATABASE_ADDRESS: Ipv4Addr = Ipv4Addr::new(172, 18, 0, 3);
pub(in crate::cell) const FILE_ADDRESS: Ipv4Addr = Ipv4Addr::new(172, 18, 0, 2);
pub(in crate::cell) const FOREIGN: Ipv4Addr = Ipv4Addr::new(172, 18, 0, 20);

/// The volumes of the measurement, and the drawn bits that name them.
pub(in crate::cell) const MADE: &str = "t.eb377b565e7700b8";
pub(in crate::cell) const ABSENT: &str = "t.7a71eaa59230e3c3";
pub(in crate::cell) const MADE_BITS: u128 = 0xeb37_7b56_5e77_00b8 << 64;
pub(in crate::cell) const ABSENT_BITS: u128 = 0x7a71_eaa5_9230_e3c3 << 64;

/// One stream of an entry of the record: `entry` from the stream's name on.
fn stream(entry: &str, name: &str) -> String {
    let (_, after) = entry.split_once(&format!("\n{name}:")).unwrap();
    let mut lines = after.lines();
    if lines.next() == Some(" empty") {
        return String::new();
    }
    let lines = lines.map_while(|line| line.strip_prefix("  |"));
    dump_text(lines.map(|line| line.strip_prefix(' ').unwrap_or(line)))
}

/// What the step `number` of the record returned, with the addresses of
/// the tests where the record's harness replaced them.
#[track_caller]
pub(in crate::cell) fn measured(number: u32) -> Ran {
    let (_, entry) = RECORD
        .split_once(&format!("\n=== step {number}: "))
        .unwrap();
    let (entry, _) = entry.split_once("\n\n===").unwrap();
    let (_, ended) = entry.split_once("\nended: exit ").unwrap();
    let code: i32 = ended.lines().next().unwrap().parse().unwrap();
    let mut stdout = stream(entry, "stdout");
    if stdout == "fs\n" {
        stdout = format!("{FILE_ADDRESS}\n");
    }
    for (shown, address) in [
        ("Trying db ", DATABASE_ADDRESS),
        ("addresses are: db\n", DATABASE_ADDRESS),
        ("Host's db ", DATABASE_ADDRESS),
        ("vote for db ", DATABASE_ADDRESS),
        ("Trying fs ", FILE_ADDRESS),
        (" of fs\n", FILE_ADDRESS),
        ("server fs ", FILE_ADDRESS),
    ] {
        let real = shown
            .replace("db", &address.to_string())
            .replace("fs", &address.to_string());
        stdout = stdout.replace(shown, &real);
    }
    Ran {
        success: code == 0,
        code: Some(code),
        stdout: stdout.into_bytes(),
        stderr: stream(entry, "stderr").into_bytes(),
    }
}

/// The output of the step `number` ([`measured`]).
pub(in crate::cell) fn text(number: u32) -> String {
    String::from_utf8(measured(number).stdout).unwrap()
}

/// The measured answer `number` with `was`, which it holds once, replaced by
/// `is`.
#[track_caller]
pub(in crate::cell) fn changed(number: u32, was: &str, is: &str) -> Ran {
    ok(planted(&text(number), was, is).as_bytes())
}

/// Has both file servers answer on `run` with the measured versions.
pub(in crate::cell) fn script_file_server_versions(run: &mut FakeRun) {
    run.script("version of fileserver", measured(86));
    run.script("version of volserver", measured(87));
}

/// Has `run` give the measured answers about the volume [`MADE`].
pub(in crate::cell) fn script_made_volume(run: &mut FakeRun) {
    run.script("create volume", measured(90));
    run.script("database's answer for the volume", measured(91));
    run.script("fileserver's answer for the volume", measured(92));
}

/// `text` with its lines `first` and `second` in each other's place.
fn swapped(text: &str, first: usize, second: usize) -> String {
    let mut lines: Vec<&str> = text.split_terminator('\n').collect();
    lines.swap(first, second);
    dump_text(lines)
}

/// The cell the measured answers are about.
fn cell() -> Cell {
    Cell {
        name: "test.ironafs.invalid".to_owned(),
        database: "database".to_owned(),
        database_address: DATABASE_ADDRESS,
        file: "file".to_owned(),
        file_address: FILE_ADDRESS,
        file_names: [format!("{}.{}", name("fs"), name("net")), name("fs")],
        client: "client".to_owned(),
    }
}

/// Requires `reads` to take `right`, with and without blanks at its line
/// ends, and to refuse nothing at all, every beginning of `right` that
/// `cut` keeps, `right` twice, and each of `wrong`.
#[track_caller]
fn takes_only(
    right: &str,
    cut: impl Fn(&str) -> bool,
    wrong: &[String],
    reads: impl Fn(&str) -> bool,
) {
    assert!(reads(right), "{right}");
    assert!(reads(&right.replace('\n', " \n")), "{right}");
    for start in (0..right.len()).map(|end| right.get(..end).unwrap()) {
        assert!(!cut(start) || !reads(start), "cut: {start:?}");
    }
    assert!(!reads("\n"));
    assert!(!reads(&right.repeat(2)), "repeated");
    for wrong in wrong {
        assert_ne!(wrong, right);
        assert!(!reads(wrong), "{wrong:?}");
    }
}

#[test]
fn is_version_takes_only_the_asked_servers_own_version() {
    let right = text(74);
    let foreign = planted(&right, "172.18.0.3", "172.18.0.30");
    let wrong = [
        swapped(&right, 0, 1),
        foreign,
        planted(&right, "7002", "7003"),
        planted(&right, "172.18.0.3", "db"),
        "Trying 172.18.0.3 (port 7002):\nAFS version:\n".to_owned(),
        "Trying 172.18.0.3 (port 7002):\nAFS version:  \n".to_owned(),
        "Trying 172.18.0.3 (port 7002):\n\n".to_owned(),
        format!("{right}AFS version: another\n"),
    ];
    takes_only(
        &right,
        |_| true,
        &wrong,
        |text| is_version(text, DATABASE_ADDRESS, "7002"),
    );
}

#[test]
fn is_sync_site_takes_only_the_asked_coordinator_once_it_can_write() {
    for step in [78, 79, 88] {
        let right = text(step);
        let wrong = [
            text(76),
            text(77),
            swapped(&right, 6, 7),
            swapped(&right, 0, 1),
            right.replace("172.18.0.3", "172.18.0.30"),
            planted(&right, "state 1f", "state 1"),
            planted(&right, "state 1f", "state 1f0"),
            planted(&right, "I am sync site forever", "I am not sync site"),
            planted(&right, "I am sync site forever", "I am sync sites"),
            format!("{right}Recovery state 0\n"),
        ];
        // What follows the state is not part of what is required.
        let needed = |cut: &str| !cut.contains("Recovery state 1f\n");
        takes_only(&right, needed, &wrong, |text| {
            is_sync_site(text, DATABASE_ADDRESS)
        });
    }
}

#[test]
fn is_created_takes_only_a_volume_made_on_the_cells_fileserver() {
    let right = text(90);
    let wrong = [
        planted(&right, "172.18.0.2", "172.18.0.20"),
        planted(&right, "172.18.0.2", "fs"),
        planted(&right, "536870912", "none"),
        planted(&right, "Volume 536870912", "536870912 Volume"),
        planted(&right, "vicepa", "vicepb"),
    ];
    takes_only(
        &right,
        |_| true,
        &wrong,
        |text| is_created(text, FILE_ADDRESS),
    );
}

#[test]
fn is_in_database_takes_only_the_volume_at_its_one_site_here() {
    let cell = cell();
    let right = text(91);
    let last = right.lines().count() - 1;
    let site = "server 172.18.0.2 partition";
    let wrong = [
        swapped(&right, 0, 1),
        swapped(&right, 0, last),
        // The volume's line twice, with one site.
        format!("{}\n{right}", right.lines().next().unwrap()),
        // The volume without a site, then another volume with one.
        format!(
            "{}\n{}",
            right.lines().next().unwrap(),
            planted(&right, MADE, ABSENT)
        ),
        planted(&right, MADE, ABSENT),
        planted(&right, MADE, &format!("{MADE}0")),
        planted(&right, site, "server 172.18.0.20 partition"),
        planted(&right, site, "server fs partition"),
        planted(&right, site, "server other-fs.other-net partition"),
        format!("{right}       server 172.18.0.2 partition /vicepa RO Site\n"),
        format!("{right}{}\n", right.lines().last().unwrap()),
    ];
    takes_only(
        &right,
        |_| true,
        &wrong,
        |text| is_in_database(text, MADE, &cell),
    );
    // Nothing but the volume's name and its site is compared.
    for other in [
        planted(&right, "sites -> 1", "sites -> 2"),
        swapped(&right, last - 1, last),
        format!("{right}Volume is locked\n"),
    ] {
        assert_ne!(other, right);
        assert!(is_in_database(&other, MADE, &cell), "{other}");
    }
    for own in &cell.file_names {
        let named = planted(&right, site, &format!("server {own} partition"));
        assert!(is_in_database(&named, MADE, &cell), "{named}");
    }
}

#[test]
fn is_on_fileserver_takes_only_the_one_volume_on_line_here() {
    let right = text(92);
    let wrong = [
        swapped(&right, 0, 1),
        swapped(&right, 1, 3),
        planted(&right, MADE, ABSENT),
        planted(&right, "172.18.0.2", "172.18.0.20"),
        planted(&right, "On-line", "Off-line"),
        planted(&right, "/vicepa: 1", "/vicepa: 2"),
        planted(&right, "onLine 1", "onLine 0"),
        planted(
            &right,
            "\n\nTotal",
            "\nt.other 536870915 RW 2 K On-line\n\nTotal",
        ),
    ];
    takes_only(
        &right,
        |_| true,
        &wrong,
        |text| is_on_fileserver(text, MADE, FILE_ADDRESS),
    );
}

/// Asks for the fileserver's registration on an engine that answers with
/// `answers`, one after another, and whose time ends at the pause after the
/// last. Returns the result and how often it was asked.
#[track_caller]
fn registration(answers: &[Ran]) -> (Result<(), Failure>, usize) {
    let mut run = FakeRun::strict();
    script_file_server_versions(&mut run);
    for answer in answers {
        run.script("fileserver's registration", answer.clone());
    }
    run.respond("wait for the registration", |_| ok(b""));
    run.stall_after("wait for the registration", answers.len() - 1);

    let result = file_servers_ready(&mut run, &cell());

    (result, run.asked("fileserver's registration"))
}

#[test]
fn r28_r29_registration_asks_again_only_while_the_list_is_empty_or_the_question_fails() {
    let right = measured(89);
    let late = [ok(b""), failed(1, b"no quorum\n"), right.clone()];
    assert_eq!(registration(&late), (Ok(()), 3));
    let step = "fileserver's registration";
    let warning = Ran {
        stderr: b"warning\n".to_vec(),
        ..right.clone()
    };
    assert_eq!(
        registration(&[warning]),
        (
            Err(Failure::Stderr {
                step,
                line: "warning".into()
            }),
            1
        )
    );
    assert_eq!(
        registration(&[ok(b"\xff")]),
        (Err(Failure::UnexpectedOutput { step, line: 1 }), 1)
    );
    assert_eq!(
        registration(&[ok(b""), ok(b"")]),
        (Err(Failure::Deadline("wait for the registration")), 2)
    );
    assert_eq!(registration(&[ok(b"172.18.0.2 \t\n")]), (Ok(()), 1));
    for wrong in [
        "\n",
        "fs\n",
        "172.18.0.2",
        "172.18.0.20\n",
        "172.18.0.2\n172.18.0.2\n",
        "172.18.0.2\n172.18.0.20\n",
        "172.18.0.20\n172.18.0.2\n",
    ] {
        assert_eq!(
            registration(&[ok(wrong.as_bytes()), right.clone()]),
            (Err(Failure::WrongAnswer("fileserver's registration")), 1),
            "{wrong:?}"
        );
    }
}

#[test]
fn r32_never_made_volume_must_be_refused_in_the_measured_words_and_status() {
    let answered = |absent: Ran| {
        let mut run = FakeRun::strict();
        script_made_volume(&mut run);
        run.script("a volume never made", absent);
        right_answers(&mut run, &cell(), MADE, ABSENT)
    };
    let words = "VLDB: no such entry\n";

    assert_eq!(answered(measured(93)), Ok(()));
    assert_eq!(answered(failed(255, b"VLDB: no such entry \n")), Ok(()));
    let wrong = [
        failed(1, words.as_bytes()),
        failed(255, b""),
        failed(255, b"VLDB: no such entr"),
        failed(255, words.repeat(2).as_bytes()),
        failed(255, format!("vos: failed\n{words}").as_bytes()),
        failed(255, b"VLDB: no such server\n"),
        Ran {
            stdout: b"x\n".to_vec(),
            ..measured(93)
        },
        Ran {
            stderr: words.into(),
            ..ok(b"")
        },
        ok(b""),
        changed(91, MADE, ABSENT),
    ];
    for wrong in wrong {
        let shown = format!("{wrong:?}");
        assert_eq!(
            answered(wrong),
            Err(Failure::WrongAnswer("a volume never made")),
            "{shown}"
        );
    }
}

#[test]
fn volume_name_is_the_first_64_bits_drawn() {
    assert_eq!(volume_name(run_id(MADE_BITS)), MADE);
    assert_eq!(volume_name(run_id(ABSENT_BITS | 7)), ABSENT);
}
