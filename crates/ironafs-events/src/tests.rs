// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shared volume fixture and its field contract.

use crate as events;
use crate::field::Value;
use crate::{SERVER_TEXT_MAX, ServerText, catalogue};

pub(crate) mod volume;

#[test]
fn volume_offline_preserves_optional_server_text() {
    let long = [b'x'; SERVER_TEXT_MAX + 1];
    let messages: [Option<&[u8]>; 5] = [
        None,
        Some(b""),
        Some(b"server message"),
        Some(&long[..SERVER_TEXT_MAX]),
        Some(&long),
    ];
    for message in messages {
        let event = volume::volume_offline(message);
        assert_eq!(event.def(), &catalogue::VOLUME_OFFLINE);
        assert!(!event.is_direct());
        assert_eq!(event.value(0), Some(&Value::Unsigned(7)));
        match message {
            None => assert_eq!(event.value(1), None),
            Some(bytes) => {
                let Some(Value::ServerText(text)) = event.value(1) else {
                    panic!(
                        "expected server text at slot 1 for {} input bytes",
                        bytes.len()
                    );
                };
                assert_eq!(
                    text.was_cut(),
                    bytes.len() > SERVER_TEXT_MAX,
                    "cut flag for {} input bytes",
                    bytes.len()
                );
                assert_eq!(
                    event.value(1),
                    Some(&Value::ServerText(ServerText::from_wire(bytes)))
                );
            }
        }
    }
}
