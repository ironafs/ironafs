<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0010: Fuzz the Linux role ID and capability read-back validators

Status: accepted 2026-12-14 by the owner ([#403](https://github.com/ironafs/ironafs/issues/403)). Class S.
PR #404 was squash-merged as `d0779fdf567bfd03cd42bc8f588a70aaddd4cb17`.
Its tree `3a4278b4d90ee00279c5b2841c66e533846e06cf` matches the tree of
the reviewed PR head `ed01233a`.
Partly supersedes [ADR 0005](0005-ironafs-os.md) §6.5's
Firm validator list as extended by [ADR 0008](0008-os-validator-fuzz-targets.md).
[ADR 0017](0017-poll-result-fuzz-target.md) (accepted 2026-12-28) adds one
further validator (`linux-poll-read`) to ADR 0005's list.
[ADR 0018](0018-mount-poll-result-fuzz-target.md) (accepted 2026-12-29)
adds the mount wait validator (`linux-poll-mount`) to ADR 0005's list.

## Context

- **INSPECTED** at `eabcb08b55899977ed9f8f7860b29a0d1672dbc5`.
  ADR 0005 §6.5 requires safe validators over owned foreign results,
  top-level fuzz targets over owned fixtures, and in-crate Miri stand-ins.
  §7.3 makes §6.5 Firm. ADR 0008 adds the Linux clock, peer credential and
  filesystem figure validators. Since its source pin, the D9 rule and the
  owned socket-type check have landed. No intervening supersession changes
  either decision. [D9](../specs/testing.md#521-decoders-and-encoders-every-wire-ipc-configuration-and-on-disk-codec),
  [socket-type wrapper](../../crates/ironafs-os/src/linux_peercred.rs#L109),
  [safe check](../../crates/ironafs-os/src/peer.rs#L205).
- **INSPECTED.** [#282](https://github.com/ironafs/ironafs/issues/282),
  criterion 4 piece 7, requires distinct fixed nonroot profiles for the
  aggregate, candidate and licence roles. Even the aggregate has empty
  supplementary groups. The launcher verifies real, effective and saved
  IDs, clears inherited capabilities and sets no-new-privileges. The
  supervisor owns that policy. [#394](https://github.com/ironafs/ironafs/issues/394)
  supplies the candidate calls and sheets for the safe OS mechanisms.
  #394's update for #393 via #398 replaces the old fixed-count and
  last-row tests with the shared ordered inventory expectations and
  shifted diagnostics. Exact ordered header mirroring and approved-only
  exclusion still apply. #401 and #402 remain separate prerequisites for
  #394. The reviewed records and their pins are listed below.
- **INSPECTED.** The [inventory](../../crates/ironafs-os/sites.json)
  matches ADR 0005's 24 numbered rows. Ten are implemented on at least one
  target. Rows 11 and 14 count once each despite mixed target status.
  ADR 0008's appendix and the [registry](../../fuzz/decoders.tsv) agree
  on four OS targets and six `none` classifications, including their
  reasons. The other five fuzz targets are decoders. Neither candidate ID
  is present. The #394 design proposes rows 25 and 26 without reserving
  them. Match by site ID, record any renumbering on rebase, and stop if
  an ID or scope conflicts.

### Call results compared with the existing list

| Call | Result and coverage |
|---|---|
| `setgroups(0, dummy)`, `setresgid(g,g,g)`, `setresuid(u,u,u)` | Inputs and status only, as for sheet 15's mount. The wrapper handles the result and the sheet 11 dump reset. Sheet 11's own limits and dump setting retain their `none` classification. |
| `getgroups(0, dummy)` | Size zero leaves the dummy untouched. The return count is the entire answer. The wrapper requires zero. Sheet 23 compares a count with written entries, whereas this call writes none. |
| `getresgid`, `getresuid` | Each writes three independent scalars on success. Own and check all six, following the owned peer results in sheet 13. |
| `capset` | Supplies V3/self and six zero input words. An unsupported version can cause a preferred version to be written on failure. Discard failed output. Check the observed header on success with the same V3/self predicate used for `capget`. |
| `capget` | An unsupported version can likewise write a preferred version on failure. On success, check the observed header and both records by value, as with sheet 22's owned fields. Each record supplies effective, permitted and inheritable words. Success need not write a fresh header. |

**INSPECTED.** The call and layout evidence comes from Linux man-pages
6.20 and the V3 UAPI. Fixture widths below count encoded fields.
Target ABI proof checks the declarations and layout separately.
[getgroups(2)](https://man7.org/linux/man-pages/man2/getgroups.2.html),
[setresuid(2)](https://man7.org/linux/man-pages/man2/setresuid.2.html),
[getresuid(2)](https://man7.org/linux/man-pages/man2/getresuid.2.html),
[capget(2)](https://man7.org/linux/man-pages/man2/capget.2.html),
[Linux v6.8 capability UAPI](https://github.com/torvalds/linux/blob/v6.8/include/uapi/linux/capability.h#L31-L44).

## Decision

1. **Firm.** Extend only the enumeration in ADR 0005 §6.5 that starts
   with “They” after the closing parenthesis of the owned-fixture rule
   and ends with “both entries ready).” (lines 2488–2499 at the pin),
   as extended by ADR 0008. Add the `linux-role-ids` validator for the
   expected UID and GID and the two returned triples, and the
   `linux-capabilities` validator for V3, self and both returned records.
   Each site has one fuzz target. The original enumeration stays in place.

   Retain the Windows DNS record-list walk, including short headers, bad
   `wDataLength`, unterminated names and more than 64 entries along
   `pNext`. Its fixture arena has a known extent. A short or unterminated
   fixture is refused without an out-of-arena read, with Miri checking the
   same fixtures. Retain the macOS reply callback checks, token and SID
   readers of sheets 19 and 20, ancillary-data checks of sheet 14, and
   sheet 23's netlink sender and wait `revents` checks. Retain the clock,
   peer credentials including the socket type, and filesystem figures
   added by ADR 0008.

### Wrapper and validator boundaries

Check the return before using foreign-written values. For every
failure reported as −1, retain the operation and capture the original
`std::io::Error` immediately with `last_os_error()` on the same thread,
before any intervening call. A successful return ignores stale errno.
All eight calls must return zero to proceed. For `getgroups` this
means a successful count of zero. Treat other results as refusals and
discard their payloads. These calls have no variable result length.
A refusal ends the sequence without a retry or handoff, apart from
the required dump reset following a setter attempt.
[ADR 0005 §2, rules common to every sheet](0005-ironafs-os.md#2-the-closed-list),
[errno(3)](https://man7.org/linux/man-pages/man3/errno.3.html),
[syscall(2)](https://man7.org/linux/man-pages/man2/syscall.2.html).

- **Role IDs.** `transition_role(ids: RoleIds)` applies the shared
  range check to both expected IDs before any mutation. Each must be in
  `1..=4294967294`. Attempt `setgroups(0, dummy)`, `setresgid(g,g,g)`
  and `setresuid(u,u,u)` in that order. Immediately after **each
  attempted setter**, including a failed or unexpected result, call
  `unix_nodump::disable_dumps` after any required errno capture.
  Require successful setting of both core limits to zero, successful
  dump disable and a zero dumpability read-back. Continue with
  `getgroups(0, dummy)`, `getresgid` and `getresuid` in that order.
  Use separate initialized dummies for the group calls and six
  distinct, initially zero writable locals for the triples. Pass live
  non-null pointers for the duration of each call. Copy the resulting
  values into safe
  `role_ids::checked(expected: RoleIds, actual: RoleSnapshot) -> Result<RoleSnapshot, RoleError>`.
  Reapply the shared range check only to the expected UID and GID.
  Compare the actual IDs for equality with their corresponding expected
  ID. With valid expected IDs, an actual zero or `0xffffffff` yields
  `Mismatch`. Return the verified snapshot when all six IDs match.
- **Capabilities.** `clear_capabilities()` calls `SYS_capset` then
  `SYS_capget` through `syscall`, with seven `c_long` values each.
  Pass the syscall number, the live non-null header and array addresses
  preserving every bit, then four zeros. Use separate initialized set
  and get storage with exclusive writable access for each call. Start
  both headers at V3/self (`0x20080522`, pid 0), the set words at zero
  and the get words at all ones so missing writes refuse. After a
  successful set, check the observed header by value with the same
  predicate as for get. Refuse header drift before get. On successful
  get pass the observed header and words to safe
  `capabilities::checked(header: CapHeader, words: [CapWord; 2]) -> Result<(), CapabilityError>`.
  Require V3 and self first, then zero in all six words, including
  unsupported bits. There is no version negotiation and the set
  header guard needs no additional fixture field.
- **Caller.** The caller establishes the distinct fixed profiles and
  the fresh single-threaded launcher through handoff. Keep libc ID
  synchronization, startup, reset and exec dump protection, matching
  filesystem IDs, bounding and ambient controls before transition,
  no-new-privileges after capability clearance and independent
  five-mask verification in the launcher contract. The validator
  results establish only their stated predicates.

### Owned fixtures and D9 bounds

Each fixture encodes eight 32-bit fields in little-endian order.
There are zero bytes for pointers, ABI padding, selectors, return
status, errno, group storage or count.

| Site and target | Byte starts and fields | D9 bound |
|---|---|---|
| `linux-role-ids`, `ironafs-os_role_ids` | All `u32`. 0 expected UID, 4 expected GID, 8/12/16 real/effective/saved GIDs, 20/24/28 real/effective/saved UIDs. | 2 × 4 + 2 × 3 × 4 = 32, `fixed_width 32` |
| `linux-capabilities`, `ironafs-os_capabilities` | 0 version `u32`, 4 pid `i32`, 8/12/16 low effective/permitted/inheritable `u32`, 20/24/28 high effective/permitted/inheritable `u32`. | 4 + 4 + 2 × (3 × 4) = 32, `fixed_width 32` |

Use one exact-width reader across both harnesses, stable tests and
Miri. In the implementation, move the little-endian `u32_at` reader from
[`peer/tests/invariants.rs`](../../crates/ironafs-os/src/peer/tests/invariants.rs#L102)
to shared test support used by the peer fixture and both new harnesses.
The new harnesses call it after the exact-width check. Check mapping
with eight distinct literal words, asymmetric bytes and a negative pid.
For each full input use an independent byte-level oracle. For roles,
check the expected ID ranges and compare the repeated four-byte slices.
For capabilities, compare the literal header bytes and require a zero tail.

The targets in `fuzz/fuzz_targets/` drive the same safe production
modules by path, following
[`ironafs-os_statvfs`](../../fuzz/fuzz_targets/ironafs-os_statvfs.rs).
Each harness keeps its own `check_input` and calls the shared
[`check_twice`](../../crates/ironafs-os/src/tests/determinism.rs#L12).
Assert no panic and equal outcomes on repetition, comparing the full
verified snapshot, unit success or exact refusal, including
input-length refusals. There is no encoder, error offset or message
budget in either predicate.

For each target, track only 32-byte seeds under `fuzz/seeds/<target>/`
with REUSE coverage, including at least one width seed. Set
`-max_len=32`. For roles, track a valid unequal pair, both forbidden
values for each expected ID and one case for each single mismatch
position. For capabilities, track clearance, a wrong version, both
pid signs and an isolated high bit in each of the six fields. Exercise
the remaining cases below in table and stand-in tests.

Replay every tracked seed on every PR with the same assertions in
stable nextest and once through each applicable sanitizer binary
via `cargo --locked xtask fuzz`. Record original lengths, bounds and
evidence each seed ran. Replay the same bytes in memory under Miri
and check the embedded names against the tracked set. Keep scheduled
mutation separate. Plant a skipped saved-ID check, a skipped high-word
check, a panic on a width seed and a differing second result. Require
the corresponding assertion or replay to fail.
[Testing spec, D9 and fuzz replay](../specs/testing.md).

### Expected outcomes

Vary each named field or event independently with the other values
valid, except for the combined faults specified below. Wrapper checks
assert the operation tag, exact reported value and last call. Use
`ClearGroups`, `SetGids`, `SetUids`, `CountGroups`, `ReadGids`,
`ReadUids`, `CapSet` and `CapGet`, with `i32` ID-call and `i64`
syscall returns. No failed payload reaches validation.

| Input or injected event | Expected outcome |
|---|---|
| Any ID operation returns −1 with errno E | Wrapper `Call(op, Os(E))`. Change errno during the reset after each setter in turn and verify E survives. |
| ID setter or triple read returns a value other than 0 or −1 (try +1 and −2), or group count is below −1 | Wrapper `Call(op, Unexpected(raw))` without errno inference. |
| Sheet 11 alone fails after each setter, then both setter and sheet 11 fail | Wrapper `Dumps(op, dump)`, or `Both(op, failure, dump)` for both OS and unexpected failures. Attempt all three dump steps and preserve the first dump error. |
| Group count positive, or zero | Wrapper `Groups(n)` before either triple read for a positive count. Zero proceeds. |
| Expected UID or GID independently zero or `0xffffffff` | `InvalidIds` before any call and first in direct validation, including with matching triples or an additional mismatch. |
| Expected pair (1, 4294967294), its reversal, or (7, 7), with exact triples | Role validator returns `Ok(actual)`. Wrapper success ignores stale errno. |
| Change expected UID or GID to another legal value with the snapshot fixed. Separately change each of the six actual ID positions, including to zero and `0xffffffff`, or give uniform triples for the wrong pair | Role validator returns `Mismatch` in each case. |
| Capability set or get returns −1 with errno E (including EINVAL and a rewritten version), or another nonzero long (try −2 and +1) | Wrapper `Os(op, E)` or `Unexpected(op, raw)`, even with zero words. Failed set precludes get. |
| Successful set returns a changed header. Separately change get version (try V2) or pid (try −1 and +1), including with residual data | Shared predicate returns `Header` before get for set drift, or first in the capability validator for get drift. |
| Observed V3, pid zero, all six words zero | Capability validator returns `Ok(())`. |
| With V3/self, set one bit at a time in each low and high effective, permitted and inheritable word | Capability validator returns `Residual` for every bit 0–31 of every word. |
| Either fixture at every length 0–31, or over 32 (test 33 outside the corpus) | Reader refuses before validation without panicking or truncating. |

## Consequences

- ADR 0005's requirements through the closing parenthesis before “They”
  in §6.5 stand in full, including owned safe inputs, top-level fuzzing,
  offset-only fixture pointers where applicable, Miri stand-ins and
  shim sanitizers. The sole crate, caller policy, safe exports, closed
  inventory, named expectations, safety proofs, one private function
  per site block, one operation per unsafe block, native and ABI tests,
  and the rules on forks, signal handlers and dependencies continue to
  apply. ADR 0008's own decision and appendix retain their accepted scope.
- This proposal supplies the Firm coverage decision. Site approval,
  ABI header staging, Working amendments, any exceptions and #282
  implementation, execution and qualification have their own gates.
  After the applicable decisions, #394 supplies the Working sheets,
  the matching inventory and C5 amendment. Its sheet 11 amendment
  and sweep update both no-ID-change statements in ADR 0005 (lines
  771–773 at the pin) and
  [`unix_nodump.rs`](../../crates/ironafs-os/src/unix_nodump.rs#L14).
  An approved-only site has no active appendix row, registry row,
  target binary, seed or placeholder implementation.
- Today `check-fuzz-manifest` reads only ADR 0008's appendix. It
  reconciles implemented IDs, registry and appendix in both directions
  and checks classifications, exact `none` reasons and bounds.
  Pairing checks catch missing bounds. An appendix entry on its own
  fails for lack of a site row, and a registry entry before
  implementation fails the inventory comparison. The checker cannot
  establish which validator a fuzz target invokes.
- #282 supplies checker integration with the first implementation.
  Retain the ADR 0008 base and reuse its appendix reader for the
  supplement below, separately. Validate the two exact site, target
  and bound triples independently of the registry even while dormant.
  Reject overlap. Add each supplement row to the effective appendix
  exactly when the inventory marks that ID implemented on at least one
  target. Keep every base entry and derive the expected targets from
  the appendices. With no other changes, activation of either ID yields
  11 implemented IDs and five OS targets. Activation of both yields
  12 and six.
- **Open item for #282 — Appendix parser validation.** Before
  integrating the supplement, specify and review how the shared
  reader rejects malformed tables in both ADRs. Require an unescaped
  closing pipe as the final character, a nonempty cell list before
  accepting a separator, a valid four-column header and an empty
  reason on every target row. Reject duplicate appendix headings and
  unexpected `###` subheadings within the appendix. Supply controls
  in the manifest unit tests and self-test for missing and escaped
  closing pipes, trailing whitespace, malformed headers, nonempty
  target-row reasons, duplicate headings and unexpected subheadings.
- In each implementation change, record per-target implementation
  in the inventory and add the registry site and bound, `[[bin]]`,
  harness, seeds and tests together. Count each site once across
  triples. Update the registry and testing spec's appendix references,
  checker references, fixtures and planted ADR paths. Test neither,
  either and both supplement entries active, including mixed
  per-target states. Reject early, missing, duplicate, swapped,
  extra, malformed, wrong-reason and wrong-bound rows, missing width
  seeds and oversize seeds. Run `check-os` and `check-fuzz-manifest`
  and their `--self-test` controls. Trace the wrapper and fuzz target
  to the identical safe production validator in review.
- After site acceptance #282 supplies executable evidence. Run native
  success, provokable failures and wrapper refusals in disposable,
  verified single-threaded children. Under Miri replace every call,
  including sheet 11, and reuse `stand_in_errno`. Check pointers,
  operands, order, partial writes, errno clobber, double failures and
  where each path stops. Record fuzz and replay evidence. For GNU and
  static musl on x86_64 and aarch64, record target `check-abi`, the
  applicable legacy lane and self-test, fatal C11 warnings, Rust-derived
  prototypes, variadic widths, types, sizes, offsets, alignments,
  record count and constants against headers, planted mismatches,
  links and oldest and newest supported runs. Repeat on header or
  library change and withhold targets with missing proof.
- Link the accepted decision on #394 before either dependent row and
  on #282 before its code. The owner alone accepts or declines this
  proposal. If 0010 is already assigned at merge, renumber the ADR
  and its references together.

## Alternatives considered

- **Extend the Working sheets alone.** Their Test paragraphs record
  classifications. Only a superseding ADR can extend the Firm list.
- **Use sheet 11's scalar-setting classification, or check only the
  saved IDs or low capability record.** The returned IDs and words
  are independent. Those checks miss a wrong effective ID or a high
  residual bit. One target per syscall would split the role predicate
  and create targets for calls that produce only status.
- **Encode errno, status and count in each fixture.** Clock and peer
  validation carry call results into their checks. These sites follow
  the filesystem figure success boundary because failure or a nonzero
  group count ends the sequence before an owned snapshot exists.
  Stand-ins exercise capture and ordering. The filesystem figure
  retry is omitted because a partial transition is fatal.
- **Use `cap 32` or zero-fill short fixtures.** Both arities are fixed,
  unlike fdpass. A cap would require 32- and 33-byte seeds and
  `-max_len=33`. The peer and filesystem figure readers' zero-fill
  convention could manufacture a clear capability snapshot from a
  four-byte V3 prefix. File-based seed replay is gated out under Miri,
  so the same assertions and determinism helper need in-memory replay.
- **Replace the live appendix or publish active rows at approval.**
  A two-row replacement loses the ten existing classifications.
  Copying them into a new appendix duplicates the base. Activating a
  row at approval violates the implementation-only census. The
  supplement is separately checked and activated by implementation.

## Review

See the [#403 review record](../reviews/2026-12-14-403-validator-adr.md)
for the full seat verdicts, dispositions and acceptance evidence.

### Review routing

[Workflow §2](../workflow.md#model-routing) at `main` `b0ef67c1`, lines
267–268, pins ordinary class S reviews at `glm-5.3` high and DeepSeek
default. The Strongest row for architecture ADRs and security reviews
pins `glm-5.3` max and DeepSeek max. Line 310 reserves `glm-5.4` for
owner-selected seats. The owner chose it for final seats in this period.

The classification of ADR 0010 as an architecture ADR is undecided.
The controller applies the Strongest row conservatively.
The DeepSeek change review ran at max and the Gemini security seats ran
at `gemini-4-neon-high`, both Strongest pins. The `glm-5.3` high design
and change seats count as ordinary-tier reviews. The Strongest GLM
whole-change seat served `glm-5.4` at max and passed at the pins below.
No Claude seat ran under the owner's "No Claude subagents" instruction
for this period.

### Pre-code design, 2026-12-14

**INSPECTED.** Repository sources were pinned at
`eabcb08b55899977ed9f8f7860b29a0d1672dbc5`. The round 1 design SHA-256
starts with `58fc5f00f8f076b0`, and the dispositioned v2 starts with
`7947d38a79642515`. The issue #403 snapshot starts with `d3e082989386`.
The #394 issue update (`d4a732b5b0b8`), design v3 (`aab55ce90fb1`) and
filing record (`3e2beae03d46`) supply the candidate calls, staging
and numbered prerequisites. The #282 issue (`2ae6f0708c29`), criterion 4
piece 7 v4 (`ad3040f9a0e4`) and retained v3 (`b8d33937dc30`), convergence
(`20b4675c3072`) and approval record (`194cf1f52d08`) supply the launcher
requirements and their gates. Approval 31 conditionally chose
1D/2A/3A/4A. Approval 32 moved group 3 and 7E to later qualification.
Later online comments were outside the source pin.

| Seat | Served model and effort | Reviewed input | Verdict |
|---|---|---|---|
| GLM design | `glm:glm-5.3`, high, uncalibrated on IronAFS for this seat | Round 1 design | PASS, no findings |
| Gemini security | `gemini:gemini-4-neon-high`, high, uncalibrated on IronAFS | Round 1 design | PASS, one minor finding |
| DeepSeek design | `deepseek:deepseek-flash`, max | Round 1 design | PASS, three minor findings (uncalibrated on IronAFS) |
| GLM refutation | `glm:glm-5.3`, high, uncalibrated on IronAFS for this seat | v2 deferral and its disposition, pinned source | PASS on the #403 deferral |

The design was written by the GPT family. Zhipu, Google and DeepSeek
took the listed non-author seats. Their verdicts cover the design
inputs in the table. The final-tree gate is recorded under Review
routing above.

| Finding | Tags | Disposition |
|---|---|---|
| Gemini, minor, appendix parser | `origin: pre-existing`, `kind: missing mechanism` | Confirmed at `crates/xtask/src/fuzz/manifest.rs:245–301` and `crates/xtask/src/os/inventory.rs:757–780,854–886`. An empty cell list passes the separator test, malformed headers can be skipped, duplicate headings can re-enter the section, subheadings can let later rows through, and the target branch drops the reason. Deferred to the named #282 specification item with the controls above. |
| DeepSeek, minor, source pin | `origin: pre-existing`, `kind: contract` | Fixed in v2. Use the immutable object ID. The comparison with `27b23d19` found no changes in the cited ADRs, testing spec, inventory, registry or manifest reader. The ten implemented rows were 1, 8, 11, 12, 13, 14, 15, 21, 22 and 24. |
| DeepSeek, minor, consistency evidence | `origin: pre-existing`, `kind: contract` | Fixed in v2. Record both author reuse reports and caller checks, the controller report, the non-author verdict writer and a distinct non-author verifier, their coverage, and the CI gate. |
| DeepSeek, minor, sheet 11 text | `origin: pre-existing`, `kind: consistency between parts` | Fixed in v2 by naming both text dispositions above for #394. The alleged omission in #394 itself was refuted by its design v3 line 154 and issue lines 65–67. ADR 0004 O26.2 requires the reset checks, and `crates/ironafs-os/src/dump.rs:87–110` establishes the existing three-step behaviour. |

The source checks resolved the seats' uncertainties about the
archived inputs, the old inventory tests and published Linux
interfaces. Native, Miri, ABI, fuzz and replay evidence for the new
sites is due from #282 after site acceptance. The design v2 clarifies
that line 2488 contains both the closing parenthesis of the retained
rule and the first word of the superseded list. It also spells out
all retained Windows DNS fixture duties. One recorded disposition
round produced v2.

The refutation seat accepted the parser deferral under
[workflow §3 steps 3 and 7](../workflow.md#3-how-a-change-runs).
ADR 0008's current table is well-formed, the checker reads only that
file, and this proposal adds no active entry. Its acceptance criteria
therefore hold either way #282 specifies the enforcement mechanism.
The seat confirmed the defect at the pinned reader and accepted
the named #282 item, its pre-integration gate, its controls and the
source evidence carried in the disposition. Existing controls at
`manifest/self_test.rs:425–431,485–498` and `manifest/tests.rs:53–70`
give the starting comparison for that work.

### Change review round 1

On `eabcb08b..f3b00536`, GLM (`glm-5.3` high) passed with two minors,
DeepSeek (`deepseek-flash` max) requested changes with two majors and
four minors, and Gemini security (`gemini-4-neon-high` high) passed
with no findings. The seats were uncalibrated on IronAFS. The
[change review table](../reviews/2026-12-14-403-validator-adr.md#change-review-round-1)
records all eight rows and their tags. Fix round 1 addressed six
distinct findings, including two duplicate pairs.

| Finding | Disposition |
|---|---|
| DeepSeek 1 (major) and GLM 1 (minor), review-record location | Added the indexed companion record and required both recording locations. |
| DeepSeek 2 (major), supersession sweep | Added the sheet 23 and ADR 0008 citations and their dispositions below. |
| DeepSeek 3 (minor), calibration label | Added the label to the DeepSeek design verdict. |
| DeepSeek 4 (minor), finding tags | Added origin and kind to the finding tables. |
| DeepSeek 5 and GLM 2 (minors), check evidence | Specified platform, date, actual output, exit 0, unchanged census and reruns on base movement for both targeted checks. |
| DeepSeek 6 (minor), source links | Corrected the links to `stream_checked` and `u32_at`. |

### Fix round 1 verification

DeepSeek (`deepseek-flash` max, uncalibrated on IronAFS) passed
`9bf2c9df` and verified all six distinct fixes. The
[verification evidence](../reviews/2026-12-14-403-validator-adr.md#fix-round-1-verification)
lists the source at that pin for each fix. One new minor, a calibration
citation pointing to blank line 7, was fixed in `b984b780` by citing
[line 6](../reviews/2026-12-01-48-deepseek-calibration.md#L6).

### Whole-change read and fix round 2

GLM served `glm-5.4` at high and reported PASS with seven minors after
reading 27 files. The read pinned target base
`b0ef67c152772909fd8e67bee471d72080aed43c`, PR head
`b984b780eca52e1ef98456f561fe1f11be5cef42` and candidate squash tree
`30dd66a9ffec6c31f78f06d09657915b90e774d6`. The seat compared the
reviewed blobs with the supplied diff and reported that it could not
verify the candidate tree object locally. The
[whole-change record](../reviews/2026-12-14-403-validator-adr.md#whole-change-read-and-fix-round-2)
lists the files read and the evidence and tags for each disposition.

| Finding | Tags | Disposition |
|---|---|---|
| W1, missing change and verification rounds in the ADR | `origin: fix round 1`, `kind: contract` | Added the first change round and fix verification above. |
| W2, private `u32_at` reader | `origin: pre-existing`, `kind: contract` | Specified the shared test-support route in Owned fixtures and D9 bounds. |
| W3, ambiguous ID range check | `origin: pre-existing`, `kind: contract` | Limited the range check to the expected UID and GID and specified `Mismatch` for actual sentinels with valid expected IDs. |
| W4, missing ADR 0008 Review note and index reference | `origin: pre-existing`, `kind: consistency between parts` | Added the dated note and prospective supplement link to the index. |
| W5, inconsistent finding count | `origin: fix round 1`, `kind: consistency between parts` | Recorded six distinct findings across eight rows, with two duplicate pairs. |
| W6, missing per-fix verification evidence | `origin: fix round 1`, `kind: contract` | Linked the evidence for each of the six fixes in the companion record. |
| W7, incomplete acceptance evidence | `origin: pre-existing`, `kind: contract` | Recorded the high-effort read here and the targeted runs below. The Strongest GLM read is recorded below. Owner acceptance, the squash merge and reviewed-tree equality remain pending. |

### Strongest GLM whole-change read

GLM served `glm-5.4` at max on 2026-12-14 and reported PASS with four
minors after reading 29 files (uncalibrated on IronAFS). The read pinned
target base `b0ef67c152772909fd8e67bee471d72080aed43c`, PR head
`31c0913c212d92d608667f9b26d26104dd87dd5e` and candidate squash tree
`ffcdc05585d0ffeb8ab5f4935dbe802a5d92081c`. The seat checked the
checkout against the supplied diff. The
[review record](../reviews/2026-12-14-403-validator-adr.md#strongest-glm-whole-change-read)
gives the files read, the
[convergence note and owner permission](../reviews/2026-12-14-403-validator-adr.md#convergence-and-permission-for-fix-round-3)
and the four minor dispositions.

### Supersession sweep

**INSPECTED** at the repository pin. The sweep searched tracked text
across the repository, including hidden workflow files, Rust sources
and fixtures, for `0005`, `0008`, `6.5`, the owned-fixture and
foreign-written-data wording, each former list entry, the four
existing classifications, and appendix, census and approved-only
references. It searched across line breaks for the wording and read
the full files that state the old rule, including ADRs 0005 and
0008. Locations below refer to the pin.

| Hits | Disposition |
|---|---|
| ADR 0005 status, §6.5 (2477–2499), Working Test paragraphs (652, 733, 781, 804, 841, 936, 983, 1302, 1318, 1630) and Review (3182, 3394–3397) | Status links to the proposed partial supersession. The old list, general rule, existing classifications, amendments including #180, and historical Review keep their scope. |
| ADR 0005 (902–904, 1417–1418, 1573–1576, 1656, 1986) and `sites.json` | Retain the descriptor, route and DNS checks and existing inventory. Sheet 23 still validates owned `revents` and the count under §6.5, with its existing fuzz and stand-in coverage. The two candidates are absent. |
| ADR 0008 status, Context (13–18), Decision (33–42), Alternatives (106–110), Review (167–200) and appendix (202–215), and the ADR index | ADR 0008 points forward to the prospective supplement in its status and dated Review note. Retain its accepted scope, including the owned-input fuzzing rule, Firm list and Working classification distinction, and ten appendix rows. The index records the proposal on 0005, the prospective supplement on 0008 and the proposed status of 0010. |
| `fuzz/decoders.tsv:1–5,26–44`, `docs/specs/testing.md:325–338,1132,1245` and `crates/xtask/src/fuzz/manifest.rs:41–46,245–301,558–648`, its tests and self-test | D9, replay, the active census and the current single-appendix description still apply. #282 supplies the coordinated reference, parser, fixtures and checker changes before the first activation. |
| `crates/ironafs-os/src/fdpass.rs:37–39` and the OS fixture, harness and replay references in `fuzz/fuzz_targets/` and `crates/ironafs-os/src/{clock,fdpass,peer,space}/` | The existing targets and bounds still apply. The role and capability readers use the success boundary and exact-width differences described above. |
| `.github/workflows/ci.yml:702`, `.github/workflows/ci-main.yml:681`, the mixed-CI fixture, the binding and stand-in modules in `ironafs-os`, and the OS check and fixtures in `xtask` | These §6.5 references describe Miri substitution and the existing bounded read and census rules. Those rules still apply. |
| `docs/reviews/2026-11-21-adr-0005-review.md:347`, the #57 parts A, B/C and E records, the #45 and #250–254 records, and the reuse-report fdpass and inventory fixtures | Historical reviews, run evidence and test inputs retain their pinned scope. |
| ADR 0005 (771–773), `crates/ironafs-os/src/unix_nodump.rs:14–18`, ADR 0004 O25, O26.2 and O47, and coding standards rules 15 and 20 | The two no-ID-change statements belong to #394's Working sweep. Dump reset, fuzzing and test obligations continue to apply. |
| Other numeric and wording hits in specs, research, reviews, CI and source | Other citations concern different ADR 0005 decisions, numbered test or review sections, kernel versions, timings or literal data. They state no additional validator-list rule. |

- **Maintainer's session.** Apply the extended coverage list after
  acceptance and before considering either Working site row. Check
  status and count handling separately from the owned fixtures. Require
  #282's appendix, checker and executable evidence at implementation.
- **Contributors and their agents.** Use the two owned validators and
  fixture bounds for the future implementation. Keep approved-only
  sites out of the registry and keep current validators, tests and
  stand-ins in scope. Check any rebased site numbers against the IDs.
- **Bots and CI.** Continue checking the existing inventory against
  ADR 0005, the active registry against ADR 0008, and existing replay
  and Miri rules. At implementation, require exact reconciliation of
  the effective appendix, per-target inventory, registry and targets,
  and apply the same D9 and replay checks to each active addition.

### Acceptance evidence

The GLM whole-change reads and supersession sweep are recorded above.
The Strongest GLM seat's base, head, candidate squash tree and verdict
are in [Review](#strongest-glm-whole-change-read) and the linked record.
Record the applicable Strongest design, change and security verdicts,
fixes and fresh reads in both locations.

Both targeted commands exited 0 on 2026-12-14 on macOS arm64
(`aarch64-apple-darwin`), first with fix round 2 and again in fix round 3
after merging target base `10f3901a`. The summaries below agree across
the runs. `check-os` also reported the 12 existing clauses on the pinned
#343/#348 gaps list. Rerun both checks if the base moves and record the
platform, date, output and exit status.

Output summary from `cargo --locked xtask check-os`

```text
check-os: no unsafe outside ironafs-os; 24 rows in sites.json match ADR 0005's table; 62 sites in 100 files match the implemented rows (linux-clock, linux-random, unix-nodump, linux-dontdump, linux-peercred, linux-fdpass, linux-mount, linux-udp6, linux-statvfs, mem-wipe) on aarch64-apple-darwin, aarch64-pc-windows-msvc, aarch64-unknown-linux-gnu, aarch64-unknown-linux-musl, x86_64-pc-windows-msvc, x86_64-unknown-linux-gnu, x86_64-unknown-linux-musl; the build script's gate lists, accepts and refuses as ADR 0005 point 5.3 says; the crate root's guard gives the list's verdict on every built-in target; Cargo refuses in the build script each target whose cfg set equals a listed one's: aarch64-oe-linux-gnu, arm64e-apple-darwin, x86_64-oe-linux-gnu, x86_64-unknown-linux-gnuasan, x86_64-unknown-linux-gnumsan, x86_64-unknown-linux-gnutsan
```

Output summary from `cargo --locked xtask check-fuzz-manifest`

```text
check-fuzz-manifest: 15 crates, 5 decoders, 10 sites, 9 targets with 65 tracked seeds reconcile with fuzz/decoders.tsv
```

The owner decision and date, merge commit and reviewed-tree equality
are pending. At acceptance, change this status and the index to accepted
with the date and record the dated partial supersession of the §6.5
list in ADR 0005 and its index entry.

Follow [workflow §3 steps 4–8](../workflow.md#3-how-a-change-runs).
For each commit and fix retain both `cargo xtask reuse-report --worktree HEAD`
and `cargo xtask reuse-report --worktree <merge-base>` with caller
checks or why they are inapplicable. The controller verifies each
commit's evidence and runs `cargo xtask reuse-report <merge-base>..<head>`.
Give both eligible non-author consistency seats the full report. One
writes the verdicts and a distinct family verifies each label and
reason. Exclude the author and controller families from both seats
and record each seat's coverage and CI's
`cargo xtask reuse-report --require <base_sha> <head_sha>` check.
The controller and non-author consistency reviewer compare the
production boundaries, governing text and registry even for this
text-only change.

## Appendix: site rows for #45

This prospective supplement takes effect per site only as described
in Consequences.

| Site ID | Classification | Fixture bound | Reason for `none` and pinned code |
|---|---|---|---|
| `linux-role-ids` | `ironafs-os_role_ids` | `fixed_width 32` | |
| `linux-capabilities` | `ironafs-os_capabilities` | `fixed_width 32` | |
