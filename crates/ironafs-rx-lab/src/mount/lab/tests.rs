// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lab mount accepts only the fixed cell, volume and endpoint arguments.

use super::*;

const ARGS: [&str; 4] = [
    "test.invalid",
    "vol.only1",
    "127.0.0.2:17003",
    "127.0.0.3:17000",
];

#[test]
fn parses_the_named_volume_and_both_ipv4_ports() {
    let lab = LabMount::parse(&ARGS).unwrap();
    let list =
        crate::Plan::parse(["127.0.0.1", ARGS[0], ARGS[1], "127.0.0.2", "127.0.0.3"]).unwrap();
    assert_eq!(lab.cell(), &list.cell);
    assert_eq!(lab.volume(), list.volume);
    let [location, file] = lab.endpoints();
    assert_eq!(*location.ip(), list.location);
    assert_eq!(*file.ip(), list.files[0]);
    assert_eq!((location.port(), file.port()), (17003, 17000));

    let mut args = ARGS;
    args[3] = "127.0.0.2:17000";
    let [location, file] = LabMount::parse(&args).unwrap().endpoints();
    assert_eq!(location.ip(), file.ip());
    assert_eq!((location.port(), file.port()), (17003, 17000));
}

#[test]
fn refuses_each_invalid_endpoint_in_either_role() {
    let mut same = ARGS;
    same[3] = same[2];
    assert_eq!(
        LabMount::parse(&same).unwrap_err(),
        BadArgument("distinct LOCATION-IP:PORT and FILE-IP:PORT"),
    );
    for (index, name) in [(2, "LOCATION-IP:PORT"), (3, "FILE-IP:PORT")] {
        for bad in [
            "0.0.0.0:7",
            "255.255.255.255:7",
            "224.0.0.1:7",
            "[::1]:7",
            "127.0.0.1:0",
            "127.0.0.1:65536",
            "127.0.0.1",
            "127.0.0.1:",
            "127.0.0.1:7:8",
        ] {
            let mut args = ARGS;
            args[index] = bad;
            assert_eq!(
                LabMount::parse(&args).unwrap_err(),
                BadArgument(name),
                "{bad}"
            );
        }
    }
}

#[test]
fn refuses_invalid_cell_volume_and_word_count() {
    for (index, invalid, name) in [(0, "bad cell", "CELL"), (1, "", "VOLUME")] {
        let mut args = ARGS;
        args[index] = invalid;
        assert_eq!(LabMount::parse(&args).unwrap_err(), BadArgument(name));
    }
    let mut extra = ARGS.to_vec();
    extra.push("models");
    for count in [0, 1, 2, 3, 5] {
        assert_eq!(
            LabMount::parse(&extra[..count]).unwrap_err(),
            BadArgument("CELL VOLUME LOCATION-IP:PORT FILE-IP:PORT"),
        );
    }
}
