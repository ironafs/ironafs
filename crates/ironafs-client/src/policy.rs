// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Effective policy for the supported anonymous context.

use ironafs_config::{CellName, KnownValue, Protocol, SecurityKey};

/// The kind of server the operation is authorized to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Server {
    /// Volume location.
    Location,
    /// File service.
    File,
}

/// Current cell and credential identity supplied by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context<'a> {
    /// Canonical cell.
    pub cell: &'a CellName,
    /// Cell protocol.
    pub protocol: Protocol,
    /// Cell configuration generation.
    pub configuration: [u8; 16],
    /// Durable owner context and credential generation.
    pub credential: (u64, u64),
}

/// Effective policy for one cell and one caller context.
#[derive(Clone, Copy, Debug)]
pub struct Policy<'a> {
    context: Context<'a>,
    anonymous: bool,
    has_token: bool,
    authenticated_intent: bool,
}

impl<'a> Policy<'a> {
    /// Takes effective values after layering. Missing settings use the
    /// specified defaults, and an unrecognized value refuses anonymous use.
    #[must_use]
    pub fn new(
        context: Context<'a>,
        anonymous: Option<&KnownValue>,
        fips: Option<&KnownValue>,
        has_token: bool,
        authenticated_intent: bool,
    ) -> Self {
        let anonymous = match anonymous {
            None => true,
            Some(KnownValue::Security(SecurityKey::Anonymous, text)) => text.as_str() == "allow",
            _ => false,
        };
        let fips_allows = match fips {
            None => true,
            Some(KnownValue::Security(SecurityKey::Fips, text)) => {
                matches!(text.as_str(), "auto" | "permit-nonapproved")
            }
            _ => false,
        };
        Self {
            context,
            anonymous: anonymous && fips_allows,
            has_token,
            authenticated_intent,
        }
    }

    // Floors, pins and legacy attestations belong to the authenticated arms.
    pub(super) fn permit(self) -> Option<Context<'a>> {
        (self.anonymous && !self.has_token && !self.authenticated_intent).then_some(self.context)
    }

    // This quantifies over contexts, including ones with neither token nor intent.
    pub(super) fn permits_any_file(self) -> bool {
        self.anonymous
    }
}
