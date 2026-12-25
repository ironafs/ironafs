<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0014: Fuzz targets for the two route-netlink validators

Status: proposed 2026-12-24 (#97). Class S. It holds once the owner
accepts it, with the amendment of ADR 0005's row 23 proposed on the same
date. Supplements the appendix of
[ADR 0008](0008-os-validator-fuzz-targets.md). Numbers 0012 and 0013
belong to open proposals. This proposal's number is settled at merge.

## Context

- **INSPECTED.** [ADR 0005](0005-ironafs-os.md), point 6.5, already lists
  both validators of the `linux-rtnetlink` site: "the netlink sender check
  of sheet 23" and "the `revents` validator of sheet 23's wait". The Firm
  list does not change here.
- **INSPECTED.** ADR 0008's appendix classifies each implemented site and
  gives its fixture bound. It has no row for `linux-rtnetlink`, which was
  approved-only when that ADR was accepted. Row 23 remains `approved` on
  all four Linux targets in [the inventory](../../crates/ironafs-os/sites.json).
  There is no code record. The [registry](../../fuzz/decoders.tsv) and
  `check-fuzz-manifest` have no entry for this supplement.
- **INSPECTED.** Every site classified so far has one fuzz target or none.
  Sheet 23 requires two validators, one for the receive's sender and
  one for the wait's report. One target for both would spend each
  input on one of two unrelated checks.
- **INSPECTED.** [ADR 0010](0010-linux-role-id-and-capability-validators.md)
  supplements the same appendix for two sites that are not implemented
  yet. It says when a supplement's row takes effect and how the shared
  reader refuses a malformed table, and leaves both to the first change
  that needs them.

## Decision

1. **Working.** Implement `linux-rtnetlink` with two fuzz targets,
   `ironafs-os_revents` for the wait's report and `ironafs-os_sender` for
   the receive's sender, with the bounds below. Revisit if either
   validator takes another value from the kernel.
2. **Working.** A site in an appendix has either one `none` row, or one
   row for each of its targets, never both, and no target twice. A site's
   rows are all in one appendix. Revisit if a site needs rows in two.
3. **Working.** The rows of the appendix below take effect together, once
   the inventory marks `linux-rtnetlink` implemented on at least one
   target. Once the shared reader supports supplements, it must check
   even dormant rows without adding them to the census. Acceptance
   alone activates neither target. This follows ADR 0010's rule.
   Revisit with that rule.

### Owned inputs and fixture bounds

The counts are bytes of the fixture, read little-endian. A length takes
8 bytes. An input shorter than the bound reads as zeros past its end.
The implementation must supply both safe validators and these fixtures.
The names below identify them in the separate draft of `ironafs-os`.

- **The wait's report, `cap 13`.** Pass the call's count and both
  `revents` by value to `route::judged`.
  - Read one selector byte. Use Linux's bits or read four bytes
    selecting one bit each, falling back to Linux's bits on a repeat.
  - Then read the count (4 bytes) and the two `revents` (2 each).
  - The longer branch takes 1 + 4 + 4 + 2 + 2 = 13 bytes, the shorter 9.
- **The receive's sender, `cap 46`.** Have `route::checked` inspect
  an owned `Received`. Apply sheet 23's checks in order. Check address
  length, then family, then port id before `MSG_TRUNC` and the count.
  A nonzero port id gives the non-kernel sender error even for a
  truncated or empty datagram. The fixture supplies the fields as follows.
  - Read one selector byte. Use Linux's rules or read a family
    (2 bytes), an address length (8) and a truncation bit (1).
  - Then read the count (8), capacity (8), flags (4), address length
    (8) and family (2) for `Received`, followed by the port (4).
  - The longer branch takes 1 + 11 + 30 + 4 = 46 bytes, the shorter 35.

## Consequences

- Today `check-fuzz-manifest` reads only ADR 0008's appendix. The first
  implementation needing a supplement must use one reader for that
  appendix and both supplements, including dormant rows. Apply ADR
  0010's refusals. Require an unescaped closing pipe as the last
  character of each row, the exact four-column header, a separator and
  an empty reason for each target row. Reject repeated appendix
  headings, subheadings in the appendix and a site in two appendices.
  Cover these cases in unit tests and the check's self-test.
- Compare registry and active appendix pairs of site and target in
  both directions, including their bounds. Reject either target while
  the site is approved-only and reject a missing target once active.
- With the site, register both harnesses and track seeds of N and N+1
  bytes per target (13 and 14, 46 and 47). Use a nonzero extra byte
  and set `-max_len=N+1` ([testing.md](../specs/testing.md), D9).
- This site will not activate ADR 0010's two rows. Each follows its
  own site's inventory status.
- For permission to start the monitor,
  see [the monitor specification](../specs/network-generation.md#58-stop-wake-and-barrier-model),
  5.8, point 8.

## Alternatives considered

- **One target that picks the validator by its first byte.** The registry
  would keep one row per site. Each input would then test one validator
  only, and a seed or a crash would not say which by its place.
- **Add the rows to ADR 0008's appendix.** That appendix is accepted
  text; ADR 0010 set the way to add to it.

## Review

Class S review of this revision is pending. In the earlier draft review
of [ADR 0005](0005-ironafs-os.md#review), `gemini:gemini-4-neon-high`
requested this supplement, its table format, activation rule, self-tests,
bounds and seeds. Points 2 and 3, the fixtures, Consequences and appendix
address them. The combined review found premature activation. Both
targets stay dormant.

**Split proposal**

- **Round 1, Gemini, FAIL (0 blockers, 5 major, 3 minor).**
  1. Fixed. Check the sender before truncation or size.
  2. Accepted. The start rule in 5.8, point 8 addresses premature use.
  3. Fixed. All four kernels still need measurements on merged code.
  4. Fixed. The sweep names five files and the cases they preserve.
  5. Fixed. The owner note covers costs, tests and outstanding work.
  6. Partly accepted. Documented local disruption. Another sender after `POLLERR` still fails the receive.
  7. Fixed. Section 13.1 marks unrecorded deliveries unknown.
  8. Fixed. Open proposals hold 0012 and 0013. Number 0014 awaits merge.
- **Round 1, GLM, FAIL (0 blockers, 2 major, 1 minor).**
  1. Refuted. Debian 12 headers give `RTMGRP_IPV4_RULE` as 0x80 (group 8). 0x200 selects IPv6 multicast routes.
  2. Fixed. The sweep separates fixture changes from future site tests.
  3. Fixed. The owner note lists test changes and pending reviews.
- **Round 2, Gemini, FAIL (0 blockers, 2 major, 3 minor).**
  1. Fixed. Dropped the driver-wide restriction that conflicted with C4.
  2. Fixed. The owner note explains each measurement and failure cost.
  3. Fixed. The start rule needs no list of shipped programs.
  4. Fixed. Removed the broad rule and its incomplete test cases.
  5. Fixed. Both ADRs record each finding and its disposition.
- **Round 2, GLM, PASS (0 blockers, 0 major, 1 minor).** Upheld the mask refutation.
  1. Fixed. Dropped the extra restriction on development use under C4.

- **Sweep.** Searched the tracked files for ADRs 0008 and 0010,
  "appendix", "one site row" and the two target names. ADR 0008's
  status and Review and the ADR index point here. Its accepted appendix
  stays intact. ADR 0005's sheet 23 names both proposed targets. Its
  Firm point 6.5, ADR 0010 and historical reviews stand.
- **Implementation work.** Update `testing.md` (D9 and 10.6), the
  registry and its comment, the registry reader, manifest check and
  their tests with the implementation. None changes here.
- **Actors.** The maintainer's session, contributors and their agents
  must add both rows with the site. CI checks the existing census
  today and must enforce the new rules with the implementation.
  Dependabot has no role.

## Appendix: site rows for #45

This supplement takes effect as point 3 says.

| Site ID | Classification | Fixture bound | Reason for `none` and pinned code |
|---|---|---|---|
| `linux-rtnetlink` | `ironafs-os_revents` | `cap 13` | |
| `linux-rtnetlink` | `ironafs-os_sender` | `cap 46` | |
