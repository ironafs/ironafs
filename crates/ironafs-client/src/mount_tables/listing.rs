// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Uncached listing snapshots, cookies and page accounting.

#[cfg(test)]
mod tests;

use ironafs_proto::{DataVersion, FileId, directory::DirectoryEntry as DecodedEntry};
use ironafs_vfs::{Cookie, DirectoryEntry, EntryName, Listing, ListingBudget, Name, VfsError};

const MAX_POSITION: usize = 1_600;
const POSITION_BITS: u32 = 16;
const MAX_MARK: u64 = (1 << 47) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub(super) mark: u64,
    pub(super) version: DataVersion,
    pub(super) count: usize,
    pub(super) furthest: usize,
}

impl Snapshot {
    pub(super) fn position(snapshot: Option<Self>, cookie: Cookie) -> Result<usize, VfsError> {
        if cookie == Cookie::START {
            return Ok(0);
        }
        let snapshot = snapshot.ok_or(VfsError::Stale)?;
        let mark = cookie.0 >> POSITION_BITS;
        let position_mask = (1 << POSITION_BITS) - 1;
        let position = usize::try_from(cookie.0 & position_mask).map_err(|_| VfsError::Stale)?;
        // Comparing the entire upper field also rejects bit 63.
        if mark != snapshot.mark || position == 0 || position > snapshot.furthest {
            return Err(VfsError::Stale);
        }
        Ok(position)
    }
}

pub(super) struct Marks {
    pub(super) last_mark: u64,
}

impl Marks {
    pub(super) const fn new() -> Self {
        Self { last_mark: 0 }
    }

    pub(super) fn prepare<'d>(
        &mut self,
        snapshot: Option<Snapshot>,
        cookie: Cookie,
        version: DataVersion,
        count: usize,
        entries: impl Iterator<Item = DecodedEntry<'d>>,
        budget: ListingBudget,
    ) -> Result<((Listing, Vec<FileId>), PageUpdate), VfsError> {
        let start = Snapshot::position(snapshot, cookie)?;
        let (mark, advance) = if start == 0 {
            let mark = self
                .last_mark
                .checked_add(1)
                .filter(|mark| *mark <= MAX_MARK)
                .ok_or(VfsError::Busy)?;
            (
                mark,
                PageAdvance::Start {
                    mark,
                    version,
                    count,
                },
            )
        } else {
            let prior = snapshot.ok_or(VfsError::Stale)?;
            if version != prior.version || count != prior.count {
                return Err(VfsError::Stale);
            }
            (prior.mark, PageAdvance::Continue { start })
        };
        let page = build_page(entries, start, mark, budget)?;
        let offered = page.0.entries().len();
        if start == 0 {
            self.last_mark = mark;
        }
        Ok((page, PageUpdate { advance, offered }))
    }
}

enum PageAdvance {
    Start {
        mark: u64,
        version: DataVersion,
        count: usize,
    },
    Continue {
        start: usize,
    },
}

/// A new snapshot or an advance from a previously delivered position.
pub(super) struct PageUpdate {
    advance: PageAdvance,
    pub(super) offered: usize,
}

impl PageUpdate {
    /// Applies an accepted count validated against the number of offered entries.
    pub(super) fn apply(self, snapshot: &mut Option<Snapshot>, delivered: usize) {
        match self.advance {
            PageAdvance::Start {
                mark,
                version,
                count,
            } => {
                *snapshot = Some(Snapshot {
                    mark,
                    version,
                    count,
                    furthest: delivered,
                });
            }
            PageAdvance::Continue { start } => {
                if let Some(prior) = snapshot {
                    // The start and every offered position are at most MAX_POSITION.
                    prior.furthest = prior.furthest.max(start + delivered);
                }
            }
        }
    }
}

fn build_page<'d>(
    decoded: impl Iterator<Item = DecodedEntry<'d>>,
    start: usize,
    mark: u64,
    budget: ListingBudget,
) -> Result<(Listing, Vec<FileId>), VfsError> {
    let mut remaining = usize::try_from(budget.bytes()).map_err(|_| VfsError::Protocol)?;
    let mut entries = Vec::new();
    let mut ids = Vec::new();
    let mut ended = true;
    let visible = decoded.filter(|entry| !matches!(entry.name, b"." | b".."));
    for (index, entry) in visible.enumerate() {
        let position = index.checked_add(1).ok_or(VfsError::Protocol)?;
        let next = encode_cookie(mark, position)?;
        let name = Name::new(entry.name).map_err(|_| VfsError::Protocol)?;
        if position <= start || !ended {
            continue;
        }
        let id = entry.id;
        let entry = DirectoryEntry {
            name: EntryName::Name(name),
            display: u64::from(entry.id.vnode.0),
            kind: None,
            next,
        };
        let Some(left) = remaining.checked_sub(entry.counted_bytes()) else {
            ended = false;
            continue;
        };
        remaining = left;
        entries.push(entry);
        ids.push(id);
    }
    Ok((Listing::new(entries, ended)?, ids))
}

/// The upper field is a mark, with its high bit reserved.
fn encode_cookie(mark: u64, position: usize) -> Result<Cookie, VfsError> {
    if mark == 0 || mark > MAX_MARK || position == 0 || position > MAX_POSITION {
        return Err(VfsError::Protocol);
    }
    let position = u64::try_from(position).map_err(|_| VfsError::Protocol)?;
    Ok(Cookie((mark << POSITION_BITS) | position))
}
