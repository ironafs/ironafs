<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for the configuration schema amendment

## The change

Class S pre-code contract review for issue #93 at
`2bae52a94a9ce6036bfc2c8917f81239e138d4a2`. The review covered the
part (b) per-source schema implementation design and the part (c)
amendment to [the configuration schema](../specs/config-schema.md). F is
local configuration and P is managed policy. The [previous review of the
part (b) contract](2026-11-21-m2a-93-config-schema.md) closed five blockers
in the landed schema. Those closures stand.

Part (c) decides four things.

1. **Duplicates across files.** P is one policy. Repeated known tables
   can supply disjoint keys. A repeated canonical assignment, including
   an envelope field or an identical value, is incompatible. Configured
   cells must use one decoded spelling across P. Conflicts retain both
   origins. F may use different spellings in separate files for disjoint
   keys on the same cell. See §5.6, point 5.
2. **The first reported reason and partial delivery.** Source failures
   come first, then composition conflicts, then envelope checks in their
   defined order, then missing required values. Within a check use
   directory, file and definition order as specified. A proven
   incompatibility outranks unreadability and forbids fallback. An
   unreadable sibling does not hide an independently provable conflict.
   Test `has_value` only on the complete delivery. See §5.10, points 2–5.
3. **Unmanagement and fallback.** Absence with clear history is
   unmanaged. Disappearance after management is unreadable. Return to
   unmanaged takes a complete compatible directive-only delivery or the
   successful audited command with sources absent. An unreadable load is
   degraded only with managed history and an eligible verified copy. It
   fails otherwise. An empty trusted file is a present, valid policy
   source. Commit the first managed flag and the return to unmanaged
   durably before service or acknowledgement. Retire old copies when
   required. See §§5.1, 5.8 and 5.10.
4. **The capped unknown-key report.** Every attempt returns one report,
   including refusal and absence. Trusted files that parse contribute
   ignored and retired paths in order, even through a schema failure.
   Keep the first 64 occurrences with their sites and count the rest
   exactly. A defensive over-limit delivery uses the first 64 supplied
   file outcomes for reporting only. Absence yields zero names and zero
   omitted. See §5.9, point 3.

The part (b) v4 design is the reviewed design for the next code issue.
It gives a single per-source validator design and catalogue, with one
complete-policy presence query and value-free policy diagnostics.
Implementation and runtime acceptance tests are separate work.

**Open specification items.** #80 supplies the `namespace.sysname`
per-name rules and concrete target defaults. Until then the key remains
known and reloadable, and any explicit assignment raises the value-free
`SysnameRulesPending` diagnostic. The events catalogue entry and sink
encoding for the once-per-attempt report remain #93 follow-up work before
emission. B6 defers exact diagnostic sites and hint wording until #93's
examples are reviewed. The design retains the relevant sites and requires
an expectation, hint and redaction. B7 defers suggestion edit units and
rendering until #93's Unicode and wildcard examples are reviewed. The
ordering, limits and refusal still apply. B8 defers widening the
provisional interface-name range until Q6's platform rule is registered
and reviewed. The explicit narrower range applies in the meantime.

## Rounds

`codex:gpt-6.3-astra` (codex CLI, xhigh) wrote both drafts and all fixes.
Quota headroom for each author dispatch was not reported. The review
seats were from three other families. Pairs below are SHA-256 prefixes
for the frozen part (b) design and part (c) amendment, in that order.

| Revision | Part (b) | Part (c) | Stage |
|---|---|---|---|
| v1 | `07e5aa4a` | `5a6c296a` | Initial review |
| v2 | `423f5c2e` | `16fa6e3e` | Fix round 1 |
| v3 | `402605a5` | `489ba03c` | Fix round 2 |
| v4 | `e9482981` | `f0d54deb` | Minor-only close-out |

| Round and pin | Seat and agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|
| 1, v1 | A, first reviewer (`glm`) | `glm-5.4` | high | FAIL, one confident blocker and a major in the verdict summary. The body also labels A3 major and raises conditional A8, later refuted. | not reported |
| 1, v1 | B, second family (`deepseek`) | `deepseek-flash` | default | PASS, five minors | not reported |
| 1, v1 | C, security (`gemini`) | `gemini-4-neon-high` | high | FAIL, two majors and two minors (uncalibrated on IronAFS) | not reported |
| 2, v1 → v2, first verification attempt | A, first reviewer (`glm`) | `glm-5.4` | high | INCONCLUSIVE, turn cap | not reported |
| 2, v1 → v2, first verification attempt | B, second family (`deepseek`) | `deepseek-flash` | default | INCONCLUSIVE, turn cap | not reported |
| 2, v1 → v2, resumed | A, first reviewer (`glm`) | `glm-5.4` | high | FAIL, one new major (N1) and four minors | not reported |
| 2, v1 → v2, resumed | B, second family (`deepseek`) | `deepseek-flash` | default | PASS, one minor and one minor residual observation | not reported |
| 2, v1 → v2 | C, security (`gemini`) | `gemini-4-neon-high` | high | FAIL, one major and one minor (uncalibrated on IronAFS) | not reported |
| 3, v2 → v3 | A, first reviewer (`glm`) | `glm-5.4` | high | PASS, four minors | not reported |
| 3, v2 → v3 | B, second family (`deepseek`) | `deepseek-flash` | default | PASS, two minors | not reported |
| 3, v2 → v3 | C, security (`gemini`) | `gemini-4-neon-high` | high | PASS, no findings (uncalibrated on IronAFS) | not reported |

The first verification attempts in seats A and B hit their turn caps.
Both resumed on v2 and completed. The verification passes were scoped to
their fix diffs and affected passages. The patch-application evidence
below is separate from the reviewers' contract reads.

## Findings

Quotations retain the seats' wording. Draft locations are identified by
part and section. Test names and numbered cases describe acceptance
evidence in the proposed contract. Runtime execution is still open for
the implementation issues.

### Round 1 and fix round 1

- **A1, blocker.** “B2 blocks the `namespace.sysname` row.” The slash,
  leading-`@` and duplicate checks depended on #80 rules absent at the
  pin. (`origin: pre-existing`, `kind: contract`)
  **Disposition.** The controller removed the row and its value test
  from the v2 scope and named #80 as the blocker for per-name validation.
  B2 and the remaining interface-name test showed the scope cut. A
  verified the cut, found its catalogue consequence (N1), and verified
  the revised ruling in round 3.
- **A2, major.** “`has_value` is per-file, but the spec's query is on the
  composed policy.” One file can miss another file's witness.
  (`origin: pre-existing`, `kind: contract`)
  **Fixed.** Public `has_value` folds explicit presence over successful
  `PolicyValues` projections. The (b) presence case puts the sole
  witness in a second file, following §5.8, point 2. A accepted the
  composed query and raised its caller precondition as N2.
- **A3, major in the finding list.** “B1/B3/B4/B5 are not deferrable.”
  They determine the public interface, accepted inputs and which part
  reports envelope type errors. (`origin: pre-existing`, `kind: contract`)
  **Fixed.** The controller made all four decisions before code. B1
  uses shared byte-backed names and allocates no label for absence. B3
  leaves envelope type checks to (c) and exposes raw values internally
  only after source success. B4 permits bracketed IPv6 with an explicit
  port and compares parsed endpoints. B5 fixes duplicate handling and
  retains header origins. The decision text cites §§5.1, 5.3, 5.5, 5.6
  and 5.8, with corresponding name, envelope, address and duplicate
  cases. A accepted the decisions and the B6–B8 deferrals under workflow
  §3, step 3.
- **A4, minor.** “`PolicyKeys` hides cell refusals on a failed read.”
  (`origin: pre-existing`, `kind: contract`)
  **Fixed.** `PolicyKeys::rules()` exposes value-free scoped rules after
  a parsed file's ordinary failure. A verified the API against §5.8.
  The failed-policy case checks rules on either side of failure, and
  an empty rule list after syntax failure.
- **A5, minor.** “`LocalOutcomes` requires `directory: SourceName` when
  everything is absent.” (`origin: pre-existing`, `kind: contract`)
  **Fixed.** The directory label is optional. The all-absent case
  supplies no label. The design uses the fixed `ironafs.d` label for
  defensive overflow when the caller supplies none. A accepted both
  against §5.8, point 1.
- **A6, minor.** “Default/restart metadata is said to be kept but not
  exposed.” (`origin: pre-existing`, `kind: contract`)
  **Fixed.** Public `default_value` and `is_restart` consult the typed
  catalogue even for unset keys. The catalogue case checks both against
  §§5.2 and 5.8. A verified the queries and raised N1 for the omitted row.
- **A7, minor.** “`presence_is_explicit_and_existential`'s
  ‘machine-only’ case is vacuous.” (`origin: pre-existing`, `kind: other`)
  **Fixed.** A verified that `validation_never_inserts_defaults`
  separately checks explicit settings stay empty when D has defaults.
  The presence case checks that an explicit machine value cannot witness
  a cell path, following §5.8, point 2.
- **A8, conditional blocker.** “Hunk headers do not match the content.”
  (`origin: pre-existing`, `kind: other`)
  **Refuted.** The controller extracted the v1 patch and ran
  `git apply --check` against the pinned base. Exit 0. The author
  regenerated the v2 patch and checked it at the same base with
  `git apply --check --whitespace=error -`. Exit 0. A accepted the
  execution evidence and identified a rendering artifact.
- **A9, minor.** “The exclusive directive may not match the ADR's
  unmanagement workflow.” (`origin: pre-existing`,
  `kind: consistency between parts`)
  **Fixed.** §5.10, point 6 specifies a directive-only final delivery,
  durable acknowledgement and then unassignment. A verified the sequence
  against O19.5 and the fleet procedure in the operations ADR.
- **A10, minor.** “The history-durability rule blocks a Valid policy on a
  failed state write.” (`origin: pre-existing`, `kind: contract`)
  **Fixed.** §5.10, point 6 and §10, point 12 permit serving the complete
  validated delivery after a backup-copy write failure once the flag is
  durable, and retain the durable withdrawal requirement. A accepted the
  backup distinction. The first-flag wording introduced a contradiction
  addressed in round 2 by B M1 and C C1′.
- **A11, minor.** “An over-cap supplied list discards already-obtained
  file outcomes from the report.” (`origin: pre-existing`, `kind: contract`)
  **Fixed.** §§5.9, 5.10 and §10, point 13 retain the first 64 already
  supplied outcomes for reporting only. File 65 contributes neither
  names nor omissions. A accepted the rule and raised N4 on its wording.
- **A12, minor.** “An empty policy file yields Valid(empty), not
  Unreadable.” (`origin: pre-existing`, `kind: contract`)
  **Fixed.** §§5.1 and 5.10 distinguish a trusted empty file (`Valid`
  with zero settings and `Remember`) from a directory with no matching
  files (absence). A agreed and asked for the replacement case in N5.
- **A13, minor.** “The cross-file alias rule is asymmetric with draft
  1's B5.” (`origin: pre-existing`, `kind: consistency between parts`)
  **Fixed by documenting the rationale.** The controller upheld both rules. B5 and
  §5.6, point 5 explain that P is one authority, while separate F files
  may use different spellings for disjoint keys and keep each header
  origin. A accepted this reading of §5.6.
- **A14, minor.** “Source-order ranking within incompatible can mask a
  newer minimum.” (`origin: pre-existing`, `kind: other`)
  **Refuted as a defect.** O19.3 and O19.7 prescribe the same failed
  outcome and no priority between those causes. §5.10, point 3 keeps
  source validation before the envelope. §10, point 11 checks an earlier
  malformed source with a newer minimum elsewhere. A accepted the reason.
- **A15, minor.** “The zero-occurrence report depends on an events
  catalogue entry” that the events specification does not define.
  (`origin: pre-existing`, `kind: missing mechanism`)
  **Fixed for the report, deferred for emission.** §5.9, point 3 and
  §10, point 13 specify an empty report on absence. A accepted that the
  event definition and sink encoding remain separate specification work
  under #93. The existing catalogue lacks the entry, and the 16,384-byte
  journald datagram limit can be smaller than the full escaped report.
  See [the events specification](../specs/events.md) and
  [the event catalogue](../../crates/ironafs-events/src/catalogue/entries.rs).
- **B suggestion ordering, minor.** “Suggestion-ordering ambiguity vs
  §5.9.2.” (`origin: pre-existing`, `kind: contract`)
  **Fixed.** Compare same-table candidates first, then select the closest
  three overall within distance two, using catalogue order for ties.
  B verified the rule and the proposed case in which a closer candidate
  from another table outranks a farther same-table match.
- **B redaction, minor.** “P-error redaction bypassed via public
  `kind()`.” (`origin: pre-existing`, `kind: contract`)
  **Fixed.** The controller required policy diagnostic values to carry no
  policy value bytes through any public accessor. B verified projection
  to value-free causes at construction and the planned checks of
  `kind()`, `source()`, `Display` and `Debug`. See C1.
- **B origins, minor.** “B5's ‘every header origin’ not carried by
  `ConfiguredCell`.” (`origin: pre-existing`, `kind: contract`)
  **Fixed.** `ConfiguredCell` keeps additional spellings and sites in
  order, including empty headers. B verified B5 and the duplicate test
  with three ordered header sites and both setting origins.
- **B over-cap report, minor.** An “over-max policy list drops reportable
  files from the §5.9.3 report”. (`origin: pre-existing`, `kind: contract`)
  **Fixed.** B verified the same reporting-only rule and file-65
  exclusion in §10, point 13 as for A11.
- **B forward compatibility, minor.** “Directive-conflict forward-version
  asymmetry unstated.” (`origin: pre-existing`, `kind: consistency between parts`)
  **Fixed.** §5.2.8, point 3 states that an unknown key ignored by an older
  client may be a known assignment that conflicts on a newer client. The
  final delivery should omit prospective settings too. B verified the
  rationale against O19.2 and O19.5 and the §10, point 12 case.
- **C1, major.** “Redacting only `SchemaError`'s own `Display`/`Debug`
  leaves live policy value characters/octets publicly reachable inside
  the diagnostic value itself.” Public `kind()` exposed the wrapped syntax
  and cell-name errors. (`origin: pre-existing`, `kind: contract`)
  **Fixed.** B3 and the Diagnostics section project causes at construction
  to `SyntaxReason` and a value-free cell reason with an offset, as
  required by §§5.9 and 8.6. The proposed redaction case varies value bytes
  within each error category and checks all public projections and
  formatters. The v2 security verification raised only history findings.
- **C2, minor.** “`PolicyKeys::envelope(&self) -> &[RawEnvelope]` exposes
  parsed envelope entries unconditionally even when
  `first_failure().is_some()`”. The raw `Value` was publicly formattable.
  (`origin: pre-existing`, `kind: contract`)
  **Fixed.** B3 gates envelope access on a successful `PolicyValues`
  projection, makes `RawEnvelope.raw` private and uses a redacted formatter.
  The privacy cases specify failed public access and a positive in-crate
  control. §§5.2.8 and 5.8 carry the gate. Round 2 clarified module placement
  in N3.
- **C3, major.** Withdrawal with any nonempty `policy.required` list is
  “unconditionally impossible to satisfy regardless of what any unread
  policy file contains”. v1 could fall back to a last good copy on an
  unreadable sibling. (`origin: pre-existing`, `kind: contract`)
  **Fixed.** The controller required a fail-closed result on partial
  delivery. §§5.2.8 and 5.10 check unknown requirements first, then reject
  any nonempty required list with withdrawal. §5.9 names both sites and
  §10, points 11–12 cover partial delivery. Independently proven
  incompatibility takes O19.7's refusal path. The v2 security verification
  did not repeat this finding.
- **C4, minor.** The draft passed “`managed_before` and the availability
  of an eligible verified last good policy as two independent inputs”.
  Clear history with a surviving copy could make obsolete policy eligible.
  (`origin: pre-existing`, `kind: correctness`)
  **Fixed.** The controller required an input shape that cannot express
  the invalid pair. §§5.8 and 5.10 use `History::Unmanaged` or a managed
  history with eligibility. Inconsistent storage maps to managed history
  without an eligible copy. §10, point 12 exercises the ineligible-copy
  case. A accepted the change. C raised the later write interaction in C2′.

### Round 2 and fix round 2

- **A N1, major.** v2 excluded the row, so “`is_known` returns false” for
  `namespace.sysname`. `default_value` and `is_restart` also lost the row.
  (`origin: introduced by fix round 1`, `kind: contract`)
  **Fixed.** The controller restored the known catalogue row, reload
  metadata and typed target-default designation. Every explicit assignment
  fails closed with a value-free diagnostic until #80 supplies the rules.
  §5.8 still treats a requirement naming this known key as a presence
  query on complete delivery. A and B verified the row and both sysname
  cases in v3, including false presence and refusal of an empty list.
- **A N2, minor.** “The whole-set requirement is documented but not
  type-enforced” for the slice accepted by `has_value`.
  (`origin: introduced by fix round 1`, `kind: contract`)
  **Fixed.** The revised public precondition requires one successful
  projection per file from the same complete checked policy. A verified
  the all-files case with the sole witness in the second file, repeated
  at the (c) caller under §5.8, point 2.
- **A N3, minor.** With `RawEnvelope::raw()` crate-private, “if (c) is a
  separate crate, the envelope type checks cannot be implemented”.
  (`origin: introduced by fix round 1`, `kind: consistency between parts`)
  **Fixed.** The Rust surface puts both modules in `ironafs-config`.
  A and B verified the clarified placement. The privacy cases retain an
  external compile-fail and an in-crate positive control.
- **A N4, minor.** “The over-limit report includes the first 64 supplied
  outcomes, which are not ‘admitted’.” (`origin: introduced by fix round 1`,
  `kind: contract`)
  **Fixed.** §§5.9 and 5.10 say “supplied” for the reporting-only prefix.
  A verified the wording and exclusion of every file in that delivery
  from use. §10, point 13 checks the reporting bound.
- **A N5, minor.** The `Valid`/`Remember` choice “replaces a nonempty last
  good copy with an empty layer”. (`origin: introduced by fix round 1`,
  `kind: other`)
  **Fixed.** A verified that §10, point 12 starts with nonempty last good
  policy, replaces it with one trusted empty file, and checks later
  `Unreadable(reason, Degraded)` using the empty layer.
- **B M1, minor.** v2 “does not explicitly order that flag commit before
  serving when the flag write itself is uncertain”.
  (`origin: introduced by fix round 1`, `kind: contract`)
  **Fixed.** B verified the controller's first-flag ruling in §§5.1 and
  5.10 and the failed and uncertain commit cases in §10, point 12. See C1′.
- **B M2, minor residual observation.** With the v2 scope cut the key
  “would be treated as an unknown key (F refusal; P ignore/report)”.
  (`origin: introduced by fix round 1`, `kind: consistency between parts`)
  **Fixed.** B recorded this as a consequence of the original ruling.
  The new ruling restored the row and required
  explicit fail-closed validation pending #80. B verified the same API
  and tests as for A N1.
- **C1′, major.** “For Clear and retire only” contradicted the first-flag
  prerequisite and removed its fail-closed outcome. After a crash, a
  served policy could disappear and be mistaken for first boot.
  (`origin: introduced by fix round 1`, `kind: contract`)
  **Fixed.** The controller required the first `managed_before` commit
  before serving or acknowledging. Failure or uncertainty reports a
  storage error, withholds acknowledgement, prevents startup mounting,
  and blocks admissions and fences grants on reload until resolved.
  Only a backup-copy write failure after durability permits service
  without fencing. §§5.1 and 5.10 and §10, point 12 cover both flag
  transitions against O19.4 and O19.5. A and B verified the text and
  cases, and C's verification passed.
- **C2′, minor.** If a flag write followed inconsistent history and the
  replacement backup failed, the old copy could be resurrected as an
  “eligible fallback on a subsequent unreadable load”.
  (`origin: introduced by fix round 1`, `kind: correctness`)
  **Fixed.** On `Remember` from clear or inconsistent history, retire
  every pre-existing unretired copy before or atomically with setting
  the flag. §§5.8 and 5.10 prescribe this. §10, point 12 checks the failed
  backup and restart. A and B verified the change and C passed.

The author regenerated the v3 patch and ran
`git apply --check --whitespace=error -` at the pinned base. Exit 0.

### Round 3 and minor-only close-out

- **A M1, minor.** “`SysnameRulesPending` is not in [the amendment's]
  refusal table.” (`origin: introduced by fix round 2`, `kind: contract`)
  **Fixed.** Section 7 lists it under F refusal and P incompatibility.
  §5.9, point 1 gives B2's static expectation and hint with no value bytes.
- **A M2, minor.** “`History::Managed` is described as ‘flag set’, but the
  inconsistent-history rule uses `Managed { false }` with a clear flag.”
  (`origin: introduced by fix round 1`, `kind: other`)
  **Fixed.** §5.8, point 2 names the durable flag and the fail-closed
  inconsistent-storage rule as the two ways to have managed history.
- **A M3, minor.** “`default_value("namespace.sysname")` returns
  `SysnameTargetDefault`, a marker, not the concrete built-in list.”
  (`origin: introduced by fix round 2`, `kind: contract`)
  **Fixed.** The v4 design's catalogue says the §5.8, point 4 merge
  resolves the marker to the built-in target list supplied by #80 after
  those rules land.
- **A M4, minor.** The amendment's `has_value` wording did not say why
  `namespace.sysname` is false while “every explicit value is refused”.
  (`origin: introduced by fix round 2`, `kind: contract`)
  **Fixed.** §5.8, point 2 says a known key whose every explicit value is
  refused has no witness, consistent with B2's two sysname cases.
- **B M1, minor.** “[The amendment] still describes accepting lists for
  `namespace.sysname`” while the implementation design refuses every
  explicit value. (`origin: introduced by fix round 2`,
  `kind: consistency between parts`)
  **Fixed.** §§5.2.6 and 7 document the temporary refusal pending #80,
  including an empty list and the F and P outcomes.
- **B M2, minor.** The restart assertion for a checksum-valid obsolete
  copy “sits in the clear/inconsistent-history sequence but reads
  globally”. (`origin: introduced by fix round 2`, `kind: other`)
  **Fixed.** §10, point 12 scopes `Unreadable(reason, Failed)` to the
  copy retired on `Remember` from clear or inconsistent history. A normal
  `Remember` with a previously eligible copy retains O19.4's fallback.

The controller accepted both fix rounds. All three seats passed v3. The
v4 dispositions give the corrected text for the six remaining minors.
The author regenerated the amendment and ran
`git apply --check --whitespace=error -` at the same base. Exit 0. Applying
that patch to the pinned base in memory produces exactly PR #431's landed
`docs/specs/config-schema.md` bytes (blob
`51d05f28d90cba255e7e5cd8b0eea0126d6a387e`).

## Convergence note

At the end of round 3, counts across the three conclusive reviews were as
follows. Open correctness or contract counts are the confirmed findings
at each verdict, before that round's dispositions. Overlapping findings
are counted under their respective seats.

| Seat | Blocker and major trend, rounds 1 → 2 → 3 | Open correctness or contract trend | Round 3 findings introduced by fix round 2 |
|---|---|---|---|
| A | 1 blocker and 2 majors → 1 major → 0, counting A3 as labelled and excluding conditional A8 after refutation | 9 → 3 → 3 | 3 of 4 (M1, M3, M4). M2 dates to fix round 1. |
| B | 0 → 0 → 0 | 4 → 1 → 0 | 2 of 2 (M1, M2) |
| C | 2 majors → 1 major → 0 | 4 → 2 → 0 | 0 |

The findings narrowed from validation, policy exposure and unsafe history
or fallback to documenting the pending namespace rule, explaining the
history type and scoping a test assertion. There was no new mechanism.
The controller applied the stop rule after two verified fix rounds and
closed the six minors by recording their dispositions. Those edits
required no further verification round under workflow §3, step 7. At
v4 each seat has zero open confirmed correctness or contract findings.

## Whole-change read

Workflow §3, step 8 required a fresh whole-change read after two fix
rounds. PR #431 merged without the required read. This was a process miss.
The read ran after the merge on the landed tree.

| Item | Value |
|---|---|
| Seat | `glm`, `glm-5.3`, high, fresh session |
| Target base | `2bae52a94a9ce6036bfc2c8917f81239e138d4a2` |
| PR head | `7f8be3bad466472f518fb59078ef47ff09f249c0` |
| Squash tree | `5353a6174a897fbf388985bbd9941a365765b112`, landed as `a172d84640bc29ec69cf1a90d81beb2c1f9e4f61` |
| Verdict | PASS, two minors (uncalibrated on IronAFS) |

The seat read the full substantive diff, all of
`docs/specs/config-schema.md` and this record, and the following passages.

- `docs/adr/0004-architecture-3-operations.md`, lines 598–703 (O17–O19).
- `docs/adr/0004-architecture-4-negotiation.md`, lines 445–465 (N8).
- `docs/specs/config-syntax.md`, lines 179–207 and 343–353 (caps and errors).
- `docs/workflow.md`, lines 552–566 (step 8).

The seat also searched `crates/ironafs-events/src/catalogue/entries.rs`
and confirmed the unknown-policy-key report entry was absent.

- **WCR 1, minor.** §5.9, point 1's instruction to pair the directive
  value with the first required element could be read to include a
  required path in the diagnostic. (`origin: pre-existing` in the landed
  text, `kind: contract`)
  **Fixed.** The instruction specifies the positions of the directive
  value and of the first required element.
- **WCR 2, minor.** §5.9, point 3 repeated the numeric cap without
  naming `config.unknown_reported_max`, so the caps could diverge if the
  bound changed. (`origin: pre-existing` in the landed text,
  `kind: consistency between parts`)
  **Fixed.** §5.9, point 3 names the bound for both the source and
  delivery caps, and §6 names it for the delivery cap.

The whole-change read seat (`glm`, `glm-5.3`, high, same session) passed
the fixes for both minors at `c7b87ded` (uncalibrated on IronAFS). The
security seat (`gemini`, `gemini-4-neon-high`, high) also passed
`c7b87ded` with three minors (uncalibrated on IronAFS).

- **G1, minor.** §8, point 6 omitted diagnostics and the broader
  redaction rule in §5.9, point 1. (`origin: pre-existing`,
  `kind: consistency between parts`)
  **Fixed here.** §8, point 6 covers diagnostics and reports and cites
  §5.9, points 1, 3 and 4.
- **G2, minor.** The §9 invariant and §10, point 13 still hardcoded the
  report cap. (`origin: pre-existing` in the §9 and §10 text,
  `kind: consistency between parts`)
  **Fixed here.** Both name `config.unknown_reported_max`, and the test
  names `config.unknown_reported_max + 1` for the above-cap case.
- **G3, minor.** This record described PR #431's landed schema bytes as
  current. (`origin: pre-existing` in the record text, `kind: other`)
  **Fixed here.** The wording identifies the bytes as PR #431's landed
  version.

The second-family seat (`deepseek`, `deepseek-flash`, default) reviewed
PR #433 at `11104ab7`. Verdict PASS, two minors.

- **DS1, minor.** §8, point 6 omitted the direct report rule in §5.9,
  point 3. (`origin: introduced by this follow-up's G1 fix`,
  `kind: consistency between parts`)
  **Fixed here.** The citation in the spec and the record now names
  §5.9, points 1, 3 and 4.
- **DS2, minor.** §10, point 13 hardcoded the source cap and the first
  file beyond it. (`origin: pre-existing`,
  `kind: consistency between parts`)
  **Fixed here.** The test uses `config.sources_max` and
  `config.sources_max + 1`.

The contract review changes no Rust definitions, so there are no
definition verdicts for the consistency pass.

Written by codex:gpt-6.2-sol for the maintainer.
