<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0016: Listings and file times of a mount that keeps nothing

Status: accepted (2026-12-26), by the owner. Part of issue #90; it has no
design issue of its own. Class S. It partly supersedes firm lines of
[ADR 0004](0004-architecture.md): C22, point 7, where nothing may be kept
between requests, and L1, point 2, for two file times.
Numbers 0012 to 0014 are held by drafts that have not landed.

## Context

Read from the project's own text (INSPECTED at `3f8992c4`), except point 4.

1. **The first mount keeps nothing.** Until the client may rely on a server's
   promises, every status, name, listing and byte comes from calls made for
   the request at hand, and nothing is kept for another
   ([callbacks.md](../specs/callbacks.md), 5.1.1, point 2, "What a fresh read
   means").
2. **C22, point 7, asks for something kept.** A resumed cookie "is checked
   against the handle's own snapshot, not against the directory's live
   version", and is "an index into snapshot state the daemon holds". Such a
   mount holds no snapshot. callbacks.md, 5.1.1, already lets a changed
   directory fail with `Stale`, which the firm line does not allow.
3. **Two times have no source.** The contract's `Attributes` requires access,
   modification and change times
   ([vfs-contract.md](../specs/vfs-contract.md), 5.7, point 1). The evidence
   of the AFS-3 status reply supplies the modification time only
   ([wire-time.md](../specs/wire-time.md), Q5). L1, point 2, forbids "a
   made-up attribute".
4. **Linux has two replies for them** (the kernel's UAPI header, as
   [fuse-codec.md](../specs/fuse-codec.md), 5.2, records it: CONFIRMED there).
   The reply to STATX says by a mask which fields are filled. The older one,
   used by LOOKUP and GETATTR, has three times and no such mask.

## Decision

1. **A listing where nothing may be kept.** Where nothing may be kept between
   requests, the handle's snapshot is the directory's version and entry
   count. Each page is fetched afresh and served only while the directory
   still has that version; otherwise the listing fails with `Stale`.
   **Firm**, as an exception to C22, point 7.
   - A cookie stays bound to the context, generation, handle, directory
     incarnation and version. Handed to the operating system, it is the
     position of an entry in that version.
   - Every page, the empty last one included, needs a current rights grant on
     the live directory (C22, point 6).
   - Version and count are compared and never served. No name, status or
     byte of an earlier page is kept.
   - Wherever a snapshot may be kept, C22, point 7, stands as it is.
2. **Times that the server does not supply.** Where the server supplies no
   access or change time, the core reports none. A reply that can leave a
   time out does so. A reply that cannot shows the modification time in its
   place, and the documentation says so. This is not a made-up attribute.
   **Firm**, as a reading of L1, point 2.
   - It holds for these two times and no other attribute. The creation time
     keeps N47, point 6.
   - A time that the server did send and that cannot be represented is still
     an error.

### What it supersedes

| Line (Firm) | Its words | Now |
|---|---|---|
| C22, point 7 | "the cookie is checked against the handle's own snapshot, not against the directory's live version." | point 1, only where nothing may be kept between requests |
| C22, point 7 | "A cookie handed to the operating system is an index into snapshot state the daemon holds" | the same |
| L1, point 2 | "a made-up attribute" | point 2 says what is none; the line stands |

No other firm line changes.

## Consequences

- **A long listing can fail.** If someone changes the directory while it is
  read page by page, `ls` reports a stale handle and must be run again. A
  directory that changes all the time may never be listed whole. No listing
  mixes two versions.
- **`ls -lu` and `ls -lc` can show the modification time.** A program that
  relies on access or change times learns nothing from them on such a server.
  A tool that asks through STATX is told that they are missing. The user
  documentation says both.
- **The contract changes.** Access and change times become optional in
  `Attributes`, as the creation time is. The type and the FUSE layer change
  with the first code that serves attributes from a server; until then
  vfs-contract.md marks the difference.
- **Nothing here opens a gate.** ADR 0015, "Prerequisites", stays as it is.

## Alternatives considered

- **Keep the directory's contents in the handle until it is closed.** C22,
  point 7, would stand. But one unauthenticated reply would then serve several
  requests, which callbacks.md, 5.1.1, excludes.
- **Serve later pages whatever the version.** Names could be missing or appear
  twice, with no sign of it.
- **Show 1 January 1970 for a missing time.** It looks like a date somebody
  set.
- **Refuse attributes without all three times.** Then no file can be looked up
  on any server that we have evidence for.

## Review

