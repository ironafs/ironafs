// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading a container's address, for steps that must print
//! nothing, and for the settings script.

use super::{address, silent};
use crate::cell::Failure;
use crate::cell::runtime::Step;
use crate::cell::runtime::tests::{FakeRun, ok};

#[test]
fn address_is_one_ipv4_address_and_nothing_else() {
    let read = |shown: &str| {
        let mut run = FakeRun::strict();
        run.script("address", ok(shown.as_bytes()));
        address(&mut run, "address", "container")
    };

    assert_eq!(read("172.18.0.2\n"), Ok([172, 18, 0, 2].into()));
    for wrong in [
        "",
        "\n",
        "172.18.0.2",
        "172.18.0\n",
        "172.18.0.2172.19.0.2\n",
        "fs\n",
        "fe80::2\n",
    ] {
        assert_eq!(
            read(wrong),
            Err(Failure::UnexpectedOutput {
                step: "address",
                line: 1
            }),
            "{wrong:?}"
        );
    }
}

#[test]
fn silent_refuses_anything_printed() {
    let step = Step::new("create", ["exec"]);
    let ran = |printed: &[u8]| {
        let mut run = FakeRun::strict();
        run.script("create", ok(printed));
        silent(&mut run, &step)
    };

    assert_eq!(ran(b""), Ok(()));
    assert_eq!(
        ran(b"created\n"),
        Err(Failure::UnexpectedOutput {
            step: "create",
            line: 1
        })
    );
}
