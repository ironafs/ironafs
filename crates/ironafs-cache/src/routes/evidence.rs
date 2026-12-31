// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked location evidence and its identity comparisons.

use core::net::SocketAddr;
use ironafs_proto::{ServerUuid, VolumeId, vl::LookupReply};
use ironafs_time::Stamp;
use ironafs_vfs::VfsError;

use super::{FileRouteLink, LiveRoute, RouteError, RouteKey};
use crate::proof::TicketIdentity;

/// The three values that can establish an incarnation difference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RouteValues {
    read_write: Option<VolumeId>,
    read_only: Option<VolumeId>,
    server: Option<ServerUuid>,
}

impl RouteValues {
    /// Takes values from an accepted read/write lookup, including an entry
    /// with no usable site. Supply no entry after a bad frame, name or identity.
    #[must_use]
    pub fn from_entry(entry: Option<&LookupReply<'_>>) -> Self {
        entry.map_or_else(Self::default, |entry| {
            Self::checked(
                entry.read_write_id,
                entry.read_only_id,
                entry.read_write_server,
            )
        })
    }

    /// Takes decoded values only after the reply has been accepted as a whole.
    /// The server value must come from a qualified read/write layout.
    #[must_use]
    pub fn checked(read_write: VolumeId, read_only: u32, server: Option<ServerUuid>) -> Self {
        let known = |VolumeId(id)| (id != 0 && id < 1 << 31).then_some(VolumeId(id));
        if read_write.0 >= 1 << 31 {
            return Self::default();
        }
        Self {
            read_write: known(read_write),
            read_only: known(VolumeId(read_only)),
            server,
        }
    }

    /// Whether any value established by both observations differs.
    ///
    /// ```
    /// use ironafs_cache::routes::RouteValues;
    /// use ironafs_proto::VolumeId;
    ///
    /// let opened = RouteValues::checked(VolumeId(7), 19, None);
    /// let later = RouteValues::checked(VolumeId(8), 0, None);
    /// assert!(opened.differs(later));
    /// assert!(!opened.differs(RouteValues::default()));
    /// ```
    #[must_use]
    pub fn differs(self, other: Self) -> bool {
        known_difference(self.read_write, other.read_write)
            || known_difference(self.read_only, other.read_only)
            || known_difference(self.server, other.server)
    }

    pub(super) fn matches_site(self, site: SiteIdentity<'_>) -> bool {
        self.read_write == Some(site.volume) && self.server == Some(site.server)
    }

    /// Returns all three values for an open record if each is known.
    #[must_use]
    pub const fn complete(self) -> Option<(VolumeId, VolumeId, ServerUuid)> {
        match (self.read_write, self.read_only, self.server) {
            (Some(rw), Some(ro), Some(site)) => Some((rw, ro, site)),
            _ => None,
        }
    }
}

fn known_difference<T: Eq>(left: Option<T>, right: Option<T>) -> bool {
    left.zip(right).is_some_and(|(left, right)| left != right)
}

/// The evidence that decided an identity refusal. All variants give stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityRefusal {
    /// The handle's open values differ. At the first refusal, finish that
    /// handle and its cookies immediately. Keep the deciding evidence.
    Open,
    /// An earlier checked entry of this request differs.
    Earlier,
    /// The entry disagrees with a recorded read/write id.
    Recorded,
    /// The two names share a read/write id.
    DuplicateBindingId,
    /// The qualified names have unequal server UUIDs.
    BindingUuid,
}

/// Comparisons for the current name. The binding values apply only when
/// qualifying a second name.
#[derive(Clone, Copy, Debug)]
pub struct IdentityCheck<'a> {
    /// Whether this request opens or uses a handle and needs all three values.
    pub require_open_values: bool,
    /// Values recorded at open for this handle and name, if any.
    pub open: Option<RouteValues>,
    /// Earlier checked entries for the same name in this request.
    pub earlier: &'a [RouteValues],
    /// Read/write ids recorded for this name in the root, node, handle or chain.
    pub recorded: &'a [VolumeId],
    /// The qualified binding name when checking the second name.
    pub binding: Option<RouteValues>,
}

impl IdentityCheck<'_> {
    /// Starts a comparison for the stated operation, before adding evidence.
    #[must_use]
    pub const fn new(require_open_values: bool) -> Self {
        Self {
            require_open_values,
            open: None,
            earlier: &[],
            recorded: &[],
            binding: None,
        }
    }

    /// Checks known differences before completeness and binding-site agreement.
    ///
    /// # Errors
    ///
    /// Reports the first identity refusal or unavailable location evidence.
    pub fn qualify(self, values: RouteValues, site: bool, second: bool) -> Result<(), RouteError> {
        self.entry(values).map_err(RouteError::Identity)?;
        if values.read_write.is_none()
            || (self.require_open_values && values.complete().is_none())
            || !site
            || values.server.is_none()
            || (second && !self.has_binding_site())
        {
            return Err(RouteError::Request(VfsError::Offline));
        }
        self.site(values).map_err(RouteError::Identity)
    }

    /// Compares the entry before any site or address refusal.
    ///
    /// # Errors
    /// Identifies the deciding comparison. Only [`IdentityRefusal::Open`]
    /// requires finishing the handle. Report any known difference to the
    /// owner's suspicion-count rule and keep the deciding evidence.
    pub(super) fn entry(self, values: RouteValues) -> Result<(), IdentityRefusal> {
        if self.open.is_some_and(|open| open.differs(values)) {
            return Err(IdentityRefusal::Open);
        }
        if self.earlier.iter().any(|earlier| earlier.differs(values)) {
            return Err(IdentityRefusal::Earlier);
        }
        if let Some(id) = values.read_write {
            if self.recorded.iter().any(|recorded| *recorded != id) {
                return Err(IdentityRefusal::Recorded);
            }
            if self
                .binding
                .is_some_and(|binding| binding.read_write == Some(id))
            {
                return Err(IdentityRefusal::DuplicateBindingId);
            }
        }
        Ok(())
    }

    fn has_binding_site(self) -> bool {
        self.binding
            .is_some_and(|binding| binding.read_write.is_some() && binding.server.is_some())
    }

    /// Checks the UUID relation for two names after both sites qualify.
    ///
    /// # Errors
    /// Returns a binding refusal if the two known site UUIDs differ.
    pub(super) fn site(self, values: RouteValues) -> Result<(), IdentityRefusal> {
        if self
            .binding
            .is_some_and(|binding| known_difference(binding.server, values.server))
        {
            return Err(IdentityRefusal::BindingUuid);
        }
        Ok(())
    }
}

/// A location call's ticket and first-send observation.
/// Submit the entry ticket at successful hand-off. For admission, submit
/// the same ticket after checking the reply and settling its deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocationCall {
    /// Ticket for this call, including its link and permit.
    pub ticket: TicketIdentity,
    /// Network generation at the send.
    pub network: u64,
    /// First successful hand-off sample, or no sample on failure.
    pub first_sent: Option<Stamp>,
}

impl LocationCall {
    pub(super) fn matches(self, live: &LiveRoute) -> bool {
        let (Some(sent), Some(now), Some(link)) = (self.first_sent, live.sample, live.location)
        else {
            return false;
        };
        self.ticket.owner == live.owner
            && self.ticket.endpoint == live.endpoint
            && self.ticket.link == link.identity
            && self.network == live.network
            && sent.doubt == now.doubt
            && sent.boot <= now.boot
            && sent.awake <= now.awake
            && !link.expires.has_passed(now.boot)
    }
}

/// A checked volume entry and the layout decision from its decoder.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    /// Exact name and owner key of the entry request.
    pub key: RouteKey<'a>,
    /// This entry's checked call.
    pub call: LocationCall,
    /// Known values from the accepted reply.
    pub values: RouteValues,
    /// Row index for a qualified read/write site, if the layout qualifies.
    pub site: Option<u8>,
    /// Whether the release flag is set.
    pub releasing: bool,
}

/// The site to which the address lookup was bound at hand-off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteIdentity<'a> {
    /// The owner and exact name.
    pub key: RouteKey<'a>,
    /// The entry's read/write volume id.
    pub volume: VolumeId,
    /// The requested server UUID.
    pub server: ServerUuid,
}

/// The checked address reply with its own and its deciding entry's tickets.
#[derive(Clone, Copy, Debug)]
pub struct Address<'a> {
    /// This address lookup's checked call.
    pub call: LocationCall,
    /// Entry call that supplied its site.
    pub entry_call: u64,
    /// Site bound at hand-off.
    pub site: SiteIdentity<'a>,
    /// UUID from the checked address reply.
    pub returned: ServerUuid,
    /// Usable address from the reply and the configured port.
    pub peer: SocketAddr,
}

/// Qualified replies for one name and the request's identity comparisons.
#[derive(Clone, Copy, Debug)]
pub struct Replies<'a> {
    /// The checked entry.
    pub entry: Entry<'a>,
    /// The checked address, if qualification reached it.
    pub address: Option<Address<'a>>,
    /// The file link qualified for these replies, as seen before admission.
    /// Only the live link of the same identity supplies the permit end, since
    /// the permit may be extended after this snapshot.
    pub file: Option<FileRouteLink>,
    /// Comparisons that apply to this qualification.
    pub check: IdentityCheck<'a>,
}
