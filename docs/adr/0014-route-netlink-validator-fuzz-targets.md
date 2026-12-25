<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0014: Fuzz targets for the two route-netlink validators

Status: proposed 2026-12-24 (#97). Class S. It holds once the owner
accepts it, with the amendment of ADR 0005's row 23 proposed on the same
date. Supplements the appendix of
[ADR 0008](0008-os-validator-fuzz-targets.md).

## Context

- **INSPECTED.** [ADR 0005](0005-ironafs-os.md), point 6.5, already lists
  both validators of the `linux-rtnetlink` site: "the netlink sender check
  of sheet 23" and "the `revents` validator of sheet 23's wait". The Firm
  list does not change here.
- **INSPECTED.** ADR 0008's appendix classifies each implemented site and
  gives its fixture bound. It has no row for `linux-rtnetlink`, which was
  approved-only when it was accepted. The row's code now marks the site
  implemented, so the census needs its classification.
- **INSPECTED.** Every site classified so far has one fuzz target or none.
  This site has two validators, of two calls' results: the receive's
  sender and the wait's report. One target for both would spend each
  input on one of two unrelated checks.
- **INSPECTED.** [ADR 0010](0010-linux-role-id-and-capability-validators.md)
  supplements the same appendix for two sites that are not implemented
  yet. It says when a supplement's row takes effect and how the shared
  reader refuses a malformed table, and leaves both to the first change
  that needs them.

## Decision

1. **Working.** The site `linux-rtnetlink` has two fuzz targets:
   `ironafs-os_revents` for the wait's report and `ironafs-os_sender` for
   the receive's sender, with the bounds below. Revisit if either
   validator takes another value from the kernel.
2. **Working.** A site in an appendix has either one `none` row, or one
   row for each of its targets, never both, and no target twice. A site's
   rows are all in one appendix. Revisit if a site needs rows in two.
3. **Working.** The rows of the appendix below take effect together, once
   the inventory marks `linux-rtnetlink` implemented on at least one
   target; until then they are read and checked and add nothing. This is
   ADR 0010's rule. Revisit with that rule.

### Owned inputs and fixture bounds

The counts are bytes of the fixture, read little-endian. A length takes
8 bytes. An input shorter than the bound reads as zeros past its end.
Both validators are in
[`route.rs`](../../crates/ironafs-os/src/route.rs).

- **The wait's report, `cap 13`.** `route::judged` takes the call's count
  and the two `revents` by value.
  - The [fixture](../../crates/ironafs-os/src/route/tests/revents.rs)
    reads 1 byte that selects the bits: Linux's, or four the input picks,
    1 byte each.
  - It then reads the count (4 bytes) and the two `revents` (2 each).
  - The longer branch is 1 + 4 + 4 + 2 + 2 = 13 bytes; the shorter, 9.
- **The receive's sender, `cap 46`.** `route::checked` takes an owned
  `Received` and reads the port only after the address has passed.
  - The [fixture](../../crates/ironafs-os/src/route/tests/sender.rs) reads
    1 byte that selects the rules: Linux's, or a family (2 bytes), an
    address length (8) and a truncation bit (1) that the input picks.
  - It then reads `Received`: the count (8), the capacity (8), the flags
    (4), the address length (8) and the family (2); and the port (4).
  - The longer branch is 1 + 11 + 30 + 4 = 46 bytes; the shorter, 35.

## Consequences

- `check-fuzz-manifest` reads ADR 0008's appendix and both supplements
  with one reader, dormant or not. It refuses what ADR 0010 lists: a row
  without an unescaped closing pipe as its last character, another
  header, a table without its separator, a reason on a row with a target,
  a second appendix heading, and a subheading within the appendix. It
  also refuses a site in two appendices.
- The check compares the pairs of site and target of the registry and of
  the rows in force, both ways. A registry with one of the two targets
  fails.
- The two targets have tracked seeds of N and N+1 bytes
  ([testing.md](../specs/testing.md), D9).
- ADR 0010's own two rows stay dormant. The change that implements either
  site finds the reader and the activation rule in place.

## Alternatives considered

- **One target that picks the validator by its first byte.** The registry
  would keep one row per site. Each input would then test one validator
  only, and a seed or a crash would not say which by its place.
- **Add the rows to ADR 0008's appendix.** That appendix is accepted
  text; ADR 0010 set the way to add to it.

## Review

Not yet reviewed as an ADR. A draft of the supplement was reviewed by
`gemini:gemini-4-neon-high` with the draft of ADR 0005's amendment; its
findings on the heading, the column count, the activation rule and the
self-tests are taken in here, and are listed in the
[review record](../reviews/2026-11-21-m2a-97-netgen.md#round-of-2026-12-24).

- **Sweep.** Searched the tracked files for ADR 0008's and ADR 0010's
  names, "appendix", "one site row" and the two targets. Changed: the
  status of ADR 0008 and the index, `testing.md` (D9 and 10.6's table),
  the registry's comment, ADR 0005's sheet 23, and the registry reader
  and the manifest check with their tests. Kept: ADR 0010, whose text
  already describes a supplement read this way, and the review records.
- **Actors.** The maintainer's session, contributors and their agents add
  a site's rows by these rules; CI checks them with
  `check-fuzz-manifest`. Dependabot does not act on them.

## Appendix: site rows for #45

This supplement takes effect as point 3 says.

| Site ID | Classification | Fixture bound | Reason for `none` and pinned code |
|---|---|---|---|
| `linux-rtnetlink` | `ironafs-os_revents` | `cap 13` | |
| `linux-rtnetlink` | `ironafs-os_sender` | `cap 46` | |
