<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0008: Fuzz targets for the Linux clock, peer credential and filesystem figure validators

Status: accepted 2026-12-05 by the owner (#246). Class S.
Partly supersedes [ADR 0005](0005-ironafs-os.md), point 6.5's list of
validators that require a fuzz target, as stated in the decision below.
[ADR 0010](0010-linux-role-id-and-capability-validators.md) (accepted 2026-12-14)
adds two validators to ADR 0005's list and provides an appendix supplement.
[ADR 0017](0017-poll-result-fuzz-target.md) (accepted 2026-12-28) adds one
validator (`linux-poll-read`) to ADR 0005's list and provides an appendix
supplement.
[ADR 0018](0018-mount-poll-result-fuzz-target.md) (accepted 2026-12-29) adds
the mount wait validator (`linux-poll-mount`) and provides an appendix
supplement.

## Context

- **INSPECTED** at `19efd035ff17ba190ecfd460e530e26be00a749f`.
  ADR 0005, point 6.5 requires a safe validator over owned inputs and a
  fuzz target for data written by a foreign call. Its list names the
  descriptor receive checks of sheet 14. The clock, peer credential
  and `statvfs` validators have since landed. ADR 0005, point 7.3 makes
  point 6.5 Firm. Point 7.2 lets the Working *Test* paragraphs in point 2
  record each site's classification.
- **INSPECTED** at the same pin. [`sites.json`](../../crates/ironafs-os/sites.json)
  holds the point 6.7 inventory. `parse_row` and `problems` in
  [`inventory.rs`](../../crates/xtask/src/os/inventory.rs) read per-target
  statuses and check the inventory against the ADR table. Ten site IDs
  are `implemented` on at least one target. `linux-fdpass` counts once.
  It is implemented on GNU and approved on musl. The census includes
  `linux-mount`, which landed after issue #246 named the other nine.
- **PROPOSED.** The [#245 D9 contract](https://github.com/ironafs/ironafs/issues/245)
  is in review in #318. `cap N` means tracked seeds at N and N+1 bytes
  and `-max_len=N+1`. `fixed_width N` means a tracked seed at N bytes
  and `-max_len=N`.

## Decision

1. **Firm.** Add the Linux clock conversion (sheet 1), the Linux peer
   credential checks (sheet 13) and the Linux `statvfs` multiplication
   (sheet 22) to point 6.5's list. This is the whole supersession. The
   existing entries, the owned-fixture rule and the Miri rule stand.
   Each fuzzed validator takes owned result data into safe Rust. Its
   fixture can exercise the checks without making the foreign call.
   One part is not yet so at the pin: the peer credential site's
   socket-type checks are still inline in its wrapper. Their owned-result
   boundary is proposed under #251, and the peer credential fixture
   covers them only once #251 lands.

### Owned inputs and fixture bounds

The paths and value types below were checked at the pin. The widths
count fixture bytes. Rust struct padding and the foreign ABI layouts
are outside these counts. The fdpass decoder already exists. The
other counts are contracts for the named suppliers.

- **Descriptor receive, `cap 63`.** [`linux_fdpass::receive_fd`](../../crates/ironafs-os/src/linux_fdpass.rs)
  hands its owned `Received` to [`fdpass::accept`](../../crates/ironafs-os/src/fdpass.rs)
  under `Rules`. The [fixture reader](../../crates/ironafs-os/src/fdpass/tests/invariants.rs)
  reads a one-byte rules selector. The longer branch reads three `i32`s
  (level, rights, pidfd) and five bytes (truncation bit, one, two,
  capacity, data). That is 18 bytes including the selector. `Received`
  then reads three 8-byte values (count, control length, header length),
  five 4-byte values (flags, level, kind, two raw descriptor integers),
  and one data byte. That is 45 bytes and at most 63 in total. The
  shorter branch uses the Linux rules. The fixture uses a stand-in
  adopter and creates no real descriptors. #250 supplies the boundary
  fixture and replay evidence.
- **Peer credentials, `fixed_width 41`.**
  [`linux_peercred::peer_credentials`](../../crates/ironafs-os/src/linux_peercred.rs)
  hands [`peer::checked`](../../crates/ironafs-os/src/peer.rs) an owned
  `Read` with an `io::Result<()>`, returned and expected `usize` lengths,
  `pid: i32`, `uid: u32` and `gid: u32`. Both implemented architectures
  have 64-bit `usize`. The lengths take 8 bytes each in the fixture and
  the three IDs take 4 bytes each. The proposed
  #251 socket-type boundary takes the call result, returned length and
  type by value. The pin's `stream_type` still checks those inline. Its
  length comparison converts the returned length to `usize` and uses
  the constant `INT_SIZE`. The fixture allows 8 bytes for the length and
  4 for the `c_int` type. One byte selects the result outcomes for the
  two checks. The total is 1 + 16 + 12 + 8 + 4 = 41 bytes. The socket
  call and immediate errno capture stay in the wrapper under #251.
  #252 supplies the fixture and replay evidence for the one site target.
- **Clock, `fixed_width 18`.** [`linux_clock::read_clock`](../../crates/ironafs-os/src/linux_clock.rs)
  passes [`clock::nanos`](../../crates/ironafs-os/src/clock.rs) an
  `OsClock` and an `io::Result<(i64, i64)>`. Allow one byte for the
  boot or awake selector and one for the result selector. Seconds and
  nanoseconds take 8 bytes each. The total is 1 + 1 + 8 + 8 = 18 bytes.
  #253 supplies the fixture and replay evidence.
- **Filesystem figures, `fixed_width 16`.**
  [`linux_statvfs::measure`](../../crates/ironafs-os/src/linux_statvfs.rs)
  passes [`space::available`](../../crates/ironafs-os/src/space.rs)
  `f_bavail` and `f_frsize` as two owned `u64`s. The total is 8 + 8 = 16
  bytes. The wrapper handles query failure before calling the validator.
  #254 supplies the fixture and replay evidence.

## Consequences

- The Class S design review and the owner's acceptance precede the
  dependent harness work. The review compares the appendix against
  every implemented site in the inventory and its one *Test* paragraph
  classification. It checks the six `none` reasons and the four bounds
  against pinned source, including the proposed boundary under #251.
- #45 transcribes the appendix as `site` rows in `fuzz/decoders.tsv`
  and checks the resulting census. Approved-only sites stay approved
  in `sites.json` and have no registry row. Point 6.7's inventory stays
  the source of implemented IDs. #245 supplies D9 and the replay
  contract. #250 and #252 to #254 supply executable evidence.

## Alternatives considered

- **Edit the old list in place.** Point 6.5 is Firm under ADR 0005,
  point 7.3. This decision extends it by partial supersession.
- **Add a target for every site.** Point 6.5 covers validators of
  data a foreign call wrote. The `none` entries below state what each
  other implemented site does.

## Review

The owner accepted this ADR and the #246 amendment of ADR 0005 on
2026-12-05, at `d0003ff3`: "Accept ADR 0008 and the #246 amendment of
ADR 0005 at d0003ff3". Class S, reviewed on the strongest row
before any code. The design was written by `codex:gpt-6.2-sol` (high,
codex CLI); fix round 1 and the round 2 wording fix were written by
`claude-code:claude-opus-5-5`. No reviewing family wrote any of it.

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | Design | `glm:glm-5.4`, max | `19efd035..8fd3b506` | PASS, two minor findings |
| 1 | Design, second family | `deepseek:deepseek-flash`, max (uncalibrated on IronAFS) | `19efd035..8fd3b506` | PASS, no findings |
| 1 | Security | `gemini:gemini-4-carbon-medium` (the pin; the envelope does not name the served model), artefact and sources inlined, no tools, one turn | `8fd3b506` | PASS, no findings |
| 2 (fix round 1) | Verification at the finding seat | `glm:glm-5.4`, max | `8fd3b506..fa00d2cb` | PASS, one new minor finding |

The repository-reading seats read a frozen clone. All ran off-peak. No
lane reports quota headroom ("not reported").

**Findings.**

1. The 0005 index row omitted the partial supersession. `origin:`
   pre-existing in the round 1 text; `kind:` consistency between parts.
   Fixed in `fa00d2cb`: the row records the proposed amendment and the
   proposed partial supersession. Verified.
2. ADR 0005's status line did not record the amendment of point 2.
   `origin:` round 1 text; `kind:` contract. Fixed in `fa00d2cb`: it says
   "Amendment proposed", because the amendment holds only once the owner
   accepts it; at acceptance the line becomes "amended". Verified.
3. Decision 1 said every fuzzed validator takes owned data without the
   foreign call, while at the pin the peer credential site's socket-type
   checks are inline. Raised by the design seat as an uncertainty and
   confirmed by the controller. `origin:` round 1 text; `kind:` contract.
   Fixed in `fa00d2cb`: Decision 1 names the exception and #251. Verified.
4. The sweep's README row did not list the annotated 0005 entry.
   `origin:` introduced by fix round 1; `kind:` consistency between
   parts. A minor wording finding: fixed in `379702ce` and recorded, with
   no further round (the stop rule).

Uncertainties the seats raised, checked by the controller: the
`fixed_width 41` for peer credentials counts `Read.expected` as fuzzed
and assumes #251 carries the returned length as a `usize`; #252 and #251
re-check it when they land. The security seat's inlined text did not
include the five `none` sites' sources; the two repository-reading seats
checked them.

Fix rounds: one, plus one recorded minor wording fix. No convergence note
is due.

**EXECUTED, 2026-12-05, arm64 macOS.** `cargo --locked xtask check-os`
passed at the source pin. It matched 24 inventory rows to the ADR table
and 62 scanned sites in 91 files to the implemented rows across seven
targets. This is the point 6.7 check. The classification comparison is
the Class S design review's evidence until #45 checks the registry.

### Supersession sweep

Searched the pinned worktree, including Rust, configuration and CI,
for `6.5`, `0005`, and the list's wording. The wording searches covered
`every validator of`, `data a foreign call wrote`, `owned fixtures`,
`record-list walk`, `callback over fabricated`, `reply callback`,
`token and SID`, `ancillary-data checks`, `netlink sender check` and
the `revents` validator, including references split across lines.
The checked paths exclude local agent and workspace files.
Locations in this sweep refer to the pin.

| Hits | Disposition |
|---|---|
| ADR 0005, point 6.5 (2347–2364) | Its list is extended by this ADR. The original passage stays in place. The status links here. |
| ADR 0005, point 2, sheets 1, 8, 11–15, 21, 22 and 24 | Added the classifications to the Working *Test* paragraphs. The in-place amendment has a Review entry. |
| ADR 0005, sheets 14 (806) and 23 (1284, 1439–1441), and its Review (3045) | The descriptor and route checks and the stand-in rules still apply. The historical review finding still stands. |
| ADR 0005 (497, 1521, 1851, 2345–2346) and `sites.json:142` | These describe the existing DNS callback, its safety obligations or its Miri fixtures. |
| `docs/adr/README.md`, index | Added ADR 0008. The 0005 entry's status now records the amendment of point 2 and the partial supersession by 0008. |
| `fuzz/fuzz_targets/ironafs-os_fdpass.rs:7`, `crates/ironafs-os/src/fdpass.rs:38–39` | The descriptor target remains on the list. Both descriptions still apply. |
| `.github/workflows/ci.yml:637`, `crates/xtask/src/os.rs:562`, `crates/xtask/src/os/scan.rs:110`, `crates/xtask/src/os/inventory.rs:45,125` | The Miri job, the stand-in checks and the bounded-read inventory still apply. |
| `crates/ironafs-os/src/`: `dump/tests.rs:5`, `stand_in_errno.rs:5`, `unix_nodump/abi.rs:40`, `linux_clock/abi.rs:27`, `linux_dontdump/abi.rs:14`, `linux_fdpass/abi.rs:80`, `linux_peercred/abi.rs:65`, `linux_random/abi.rs:22`, `linux_statvfs/abi.rs:76`, `linux_udp6/abi.rs:100`, and each site's `abi/stand_in.rs:4` or `:5` | These describe the unchanged Miri stand-ins. |
| `docs/reviews/`: `2026-11-21-adr-0005-review.md:347`, `2026-11-21-m2a-57-os-part-a.md:24,103`, `2026-11-21-m2a-57-os-part-e.md:169`, `2026-11-21-m2a-57-os-parts-bc.md:324,536,574,590,627`, `2026-11-28-reuse-consistency-scope.md:43` | Historical decisions, review or run evidence. Each keeps its recorded scope and date. |
| `docs/specs/testing.md`, D9 and fuzz seed replay. `docs/coding-standards.md`, rules 15 and 20. ADR 0004, O47. | General fuzz and replay rules. None restates the OS validator list. #245 supplies the D9 change. |
| Other references to ADR 0005 in the ADRs, specs, README, coding standards, CI, inventory, crate and `xtask` source, research and reviews | They cite the crate, site sheets, other decisions or earlier work. None restates the affected list. Numeric `0005` in hex, vectors or tool IDs is unrelated. |
| `.github/workflows/ci.yml:339`, ADR 0004 part 2 (65, 422), ADR 0005 (835), `fdpass.rs:21`, `linux_fdpass/abi.rs:40`, `linux_fdpass/tests/kernel.rs:13,214,220` | Linux version references. |
| `docs/specs/`: `dns-client.md`, `config-schema.md`, `vfs-contract.md` | The other `6.5` hits cite DNS and configuration §5.6.5 or ADR 0004 decisions in the VFS spec. |
| `docs/research/`: `2026-11-18-project-layout-and-tests.md`, `2026-11-30-per-account-identities.md`, `2026-11-30-per-account-identities-criteria.md`, `2026-12-03-per-account-identities-experiment-plan.md`, `README.md` | The other `6.5` hits are kernel versions, timings or references to the identity criteria. |
| `docs/reviews/`: `2026-11-20-adr-0004-claims.md`, `2026-11-20-adr-0004-review.md`, `2026-11-21-lane-calibration.md`, `2026-11-21-m2a-07-wire-time.md`, `2026-11-29-per-account-identities-briefs.md`, `2026-12-03-276-op17-verification.md` | The other `6.5` hits are kernel versions, timings, other section or finding numbers, or literal data. |

The maintainer and contributors or their agents apply the extended
list when reviewing a site and use the Working classifications for
the census. CI still checks the point 6.7 inventory and runs Miri
under the existing rules. The registry and replay checks take their
inputs from #45 and #245 and the fixture suppliers.

### Status cross-reference, 2026-12-14

The status and index point to [ADR 0010's appendix supplement](0010-linux-role-id-and-capability-validators.md#appendix-site-rows-for-45),
accepted 2026-12-14, and to [ADR 0017's appendix supplement](0017-poll-result-fuzz-target.md#appendix-site-row-for-45),
accepted 2026-12-28. [ADR 0018's appendix supplement](0018-mount-poll-result-fuzz-target.md#appendix-site-row-for-45)
was accepted 2026-12-29 (#632) and applies when the mount wait is implemented.
ADR 0008's accepted decision and appendix retain their scope.

## Appendix: site rows for #45

| Site ID | Classification | Fixture bound | Reason for `none` and pinned code |
|---|---|---|---|
| `linux-clock` | `ironafs-os_clock` | `fixed_width 18` | |
| `linux-random` | `none` | — | Fills opaque bytes and handles count and status (`linux_random::getrandom`, `random::fill_with`). |
| `unix-nodump` | `none` | — | Reads back the process's own dump setting (`unix_nodump::dumpable`, `dump::disable_with`). |
| `linux-dontdump` | `none` | — | Applies memory advice and checks status (`linux_dontdump::dont_dump`). |
| `linux-peercred` | `ironafs-os_peercred` | `fixed_width 41` | |
| `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` | |
| `linux-mount` | `none` | — | `linux_mount::mount` passes input strings only and checks status and errno. `mount_fuse` checks the input path before the call. |
| `linux-udp6` | `none` | — | Opens and configures a socket (`linux_udp6::open`, `restrict`, `bind_to`). |
| `linux-statvfs` | `ironafs-os_statvfs` | `fixed_width 16` | |
| `mem-wipe` | `none` | — | Writes zeros locally (`mem_wipe::wipe`, `zero`). |
