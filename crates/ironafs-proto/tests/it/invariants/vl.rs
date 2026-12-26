// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exercises both allocation-free volume-service reply decoders.

use ironafs_proto::ServerUuid;
use ironafs_proto::vl::{GetAddrs, Lookup, LookupDiagnostics, Version};

const SERVER: ServerUuid = ServerUuid([
    1, 35, 69, 103, 137, 171, 28, 222, 129, 240, 2, 0, 198, 0, 127, 1,
]);

pub(crate) fn check(bytes: &[u8]) {
    for name in [&b"vol.demo"[..], b"vol.demo2", b"vol.only1"] {
        for version in [Version::ReadWrite, Version::ReadOnly] {
            let request = Lookup::new(name, name, version).unwrap();
            let mut diagnostics = LookupDiagnostics::default();
            if let Ok(entry) = request.decode(bytes, &mut diagnostics) {
                assert_eq!(bytes.len(), 1048);
                assert!((1..(1 << 31)).contains(&entry.volume.0));
                assert!((1..=2).contains(&entry.sites().count()));
                assert!(entry.sites().all(|site| site.flags
                    == match version {
                        Version::ReadWrite => 0x14,
                        Version::ReadOnly => 0x12,
                    }));
            }
            assert!(diagnostics.site_unknown_flags <= 13);
        }
    }
    if let Ok(reply) = GetAddrs::new(SERVER).decode(bytes) {
        assert_eq!(bytes.len(), 60);
        if let Some(address) = reply.usable(false) {
            assert_eq!(reply.usable(true), Some(address));
        }
    }
}
