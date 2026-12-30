// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! Packet codec tests through the public interface.

mod decode_invariants;
mod fixtures;
mod golden;
mod reject;
mod roundtrip;
mod seed_replay;

mod machine;
mod machine_invariants;

mod acceptor;
mod acceptor_idle;
mod acceptor_script;
mod support;
