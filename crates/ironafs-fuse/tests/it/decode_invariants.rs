// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input invariants for the FUSE codec tests and fuzz target
//! (fuse-codec.md 10.4).

use ironafs_fuse::init::InitConfig;
use ironafs_fuse::request::{DecodeError, Header, Request};
use ironafs_fuse::session::Session;

/// The size of the input header (fuse-codec.md 5.1, point 2).
const HEADER_SIZE: usize = 40;
/// The fuzz input budget (fuse-codec.md 10.4).
const INPUT_CAP: usize = 4096;

type Decoded<'a> = Result<(Header, Request<'a>), DecodeError>;

/// Decodes inputs within the harness budget in both phases and checks any
/// accepted LOOKUP name against the wire bytes. Returns the phase outcomes
/// for stable replay, or `None` for an input over the budget.
///
/// # Panics
///
/// Panics if the fixture cannot negotiate or a decoded name differs.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Option<(Decoded<'_>, Decoded<'_>)> {
    if input.len() > INPUT_CAP {
        return None;
    }
    let before = Session::new().decode(input);
    // An INIT offer or a refusal can leave a reply pending. Use a fresh
    // session so that only the negotiated phase differs for the second decode.
    let mut session = Session::new();
    settle(&mut session, 40);
    let after = session.decode(input);
    for outcome in [&before, &after] {
        if let Ok((_, Request::Lookup { name, .. })) = outcome {
            assert_lookup_name(input, name.as_bytes());
        }
    }
    Some((before, after))
}

/// Checks that the decoded LOOKUP name is the wire body before its NUL.
///
/// # Panics
///
/// Panics if the input has no terminating NUL or the name bytes differ.
#[track_caller]
pub(super) fn assert_lookup_name(input: &[u8], name: &[u8]) {
    let wire_name = input
        .get(HEADER_SIZE..)
        .and_then(|body| body.strip_suffix(&[0]));
    assert_eq!(Some(name), wire_name);
}

/// Answers and finishes an INIT at 7.`minor`, through the public API.
///
/// # Panics
///
/// Panics if the fixture fails to negotiate the requested minor.
#[cfg_attr(
    not(test),
    expect(
        clippy::expect_used,
        clippy::panic,
        reason = "a failure to settle the fixed INIT fixture is a test failure"
    )
)]
#[track_caller]
pub(super) fn settle(session: &mut Session, minor: u32) {
    let body = [7u32, minor, 4096, 0].map(u32::to_le_bytes).concat();
    let init = [
        56u32.to_le_bytes().as_slice(),
        &26u32.to_le_bytes(),
        &[0; 32],
        &body,
    ]
    .concat();
    let Ok((_, Request::Init { reply })) = session.decode(&init) else {
        panic!("INIT fixture refused");
    };
    let config = InitConfig::new(4096, 131_072, 12, 9, 1).expect("valid INIT config");
    session
        .finish(reply.answer(&config).0)
        .expect("INIT reply belongs to this session");
    assert_eq!(session.minor(), Some(minor));
}
