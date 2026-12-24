// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixture for the encoder unit tests and the cap-fitting integration tests.
//! Each parent aliases the events crate as `events`.

use super::events::{Event, Role, ServerText, catalogue};

pub(crate) fn volume_offline(message: Option<&[u8]>) -> Event {
    let builder = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 7_u64)
        .unwrap();
    match message {
        Some(bytes) => builder
            .with("message", ServerText::from_wire(bytes))
            .unwrap(),
        None => builder,
    }
    .build()
    .unwrap()
}
