<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0011: Mirror approved Linux ABI headers before implementation

Status: proposed (2026-12-14), awaiting the owner's acceptance at merge.
Raised in #401. Class S. Proposes to partly supersede
[ADR 0005](0005-ironafs-os.md), points 2 and 6.7, within the scope below.

## Context

**INSPECTED** at `b0ef67c152772909fd8e67bee471d72080aed43c`. The sources
governing the design are byte-identical to those at the review pin
`eabcb08b55899977ed9f8f7860b29a0d1672dbc5`. #393's reader from #398
(`27b23d19`) validates the complete table and uses independent expected
identities for the inventory and clause suites. It keeps the existing rule
that an absent code record yields an empty header mirror and requires a
code record exactly when at least one target implements the row.
[Inventory reader](../../crates/xtask/src/os/inventory.rs)
· [#393 review](../reviews/2026-12-13-393-inventory-reader.md)

**EXECUTED** in the pre-code design at `eabcb08b`, macOS arm64. The two
named inventory tests and both baseline inventory commands passed. Row 23
(`linux-rtnetlink`) passed with `none` and no `code`. Changing only its
header cell to `linux/rtnetlink.h` gave the first diagnostic below. Adding a
parseable code shell with the matching list and zero sites gave the second.
Both plants kept all four statuses approved and kept the pending group
clause. Each command exited 1 with one violation.

```text
sites.json row 23 (linux-rtnetlink) code.headers differs from the ADR's Linux ABI headers: expected ["linux/rtnetlink.h"], found []
linux-rtnetlink: code is recorded, but it is implemented nowhere
```

The example header is a fixture. The closed list and its enforcement are
Firm under ADR 0005 points 2 and 7. #394 needs to approve ordered header
lists for settled rows before their implementation. Its Working amendments
can change rows after owner review. Changing the mirror contract takes
this superseding ADR, followed by separate enforcement in #402.
[Reproduction and design review](../reviews/2026-12-14-401-header-mirror-adr.md)

## Decision

All decisions below are **proposed** for the owner.

1. **Firm. One effective inventory mirror.** The Linux ABI headers cell
   in ADR 0005 remains the authority. Choose the mirror by the row's
   complete set of per-triple statuses.

   | Row status | Inventory representation |
   |---|---|
   | Every target approved, nonempty header cell | Require the ordered list in row-level `approved_headers`. The `code` key must be absent. |
   | Every target approved, cell says `none` | Omit both keys. The effective mirror is `[]`. |
   | At least one target implemented | Require complete `code` with an explicit `code.headers` array, including `[]` for `none`. The `approved_headers` key must be absent, even when all Linux targets are still approved. |

   `approved_headers` is a nonempty array of strings wherever present.
   A present key counts as present. Reject `null`, any other non-array
   and any non-string element at parse time. Refuse any `code` key on a
   wholly approved row, including `null`, `{}`, headers alone and a
   parseable shell with zero sites. Refuse both mirrors together even
   when they agree. A required mirror must be supplied explicitly and
   independently of the ADR.

   The supersession covers these four sentences at the base pin.

   | ADR 0005 sentence | Change in effect |
   |---|---|
   | Point 2, lines 556–557, “The inventory compares the parsed list byte for byte, in order and case-sensitively, with its sole mirror, `code.headers`.” | Use the sole mirror selected above, with the same comparison. |
   | Point 2, lines 560–561, “A row without a code record has an empty effective mirror list.” | A wholly approved row may mirror a nonempty list in `approved_headers`. Only `none` permits omission. |
   | Point 2, lines 561–562, “The approved cell retains its own list, so a nonempty cell with no code record fails.” | Keep the independent cell and require its exact copy. Missing `code` still fails whenever any target is implemented. |
   | Point 6.7, lines 2511–2512, “The copy also holds the Linux ABI headers mirror in `code.headers`.” | Apply exclusive placement, the shell refusal and the transition in point 3 of this ADR. |

   ADR 0005 points 1.1, 1.2, 1.5, the closed list in point 2, points
   5.6–5.7, all other rules of point 6 and all of point 7 retain their
   scope, as do the Working rows, triggers, sheets, targets, exemptions
   and bindings.

2. **Firm. Complete, independently validated inputs.** Reuse the shared
   inventory reader, table and clause validation, header validator and
   independent identity fixtures.

   | Field | Check in every state |
   |---|---|
   | `rows`, `row`, `id` | Require one canonical eight-cell table and every row in order with the same number and exact ID. Refuse missing, extra, repeated, substituted or reordered identities and partial lookup. |
   | Five text cells | Compare Targets to `targets`, Foreign items, calls and restrictions to `foreign_item`, Link to `linked_from`, Declarations to `declared` and Site counts to `blocks` exactly. Parse every clause and refuse invalid or conflicting terms on approved rows too. The header cell has its own mirror. |
   | `status` | Require exactly one `approved` or `implemented` per applicable or expressly withheld triple and no others. Keep the seven-target allowlist, pending and withheld refusals, GNU/musl parity per architecture and sheet 14's existing exception. |
   | Linux ABI headers | Read one `none` code span or one span per header separated by exactly comma-space. A name ends in `.h` and has slash-separated components matching `[A-Za-z0-9_][A-Za-z0-9_.-]*`. Reject bad delimiters, empty components and duplicates. Compare bytes in order and case without normalization. A nonempty list requires a `decl` on a Linux triple in the ADR domain, respecting `on` and withholding. Other rows require `none`, which is also valid on eligible rows. Row 23 still requires its group amendment and every needed header before implementation. |
   | `code` | When required, record `module`, `headers`, `extern_blocks` with ABI, links, names and safety, `blocks` with kinds, operations and arguments, `impls` with trait and type, and `c_facts` with structs, constants and aliases. Keep the rules for `defines`, `expressions`, `qualified` and `stand_in`. Staged lists carry only header names. |

   In `inventory::parse`, inspect decoded members before lookup. Reject
   repeated `rows`, row fields, status triples and code fields, including
   equal values and escape-equivalent keys. Enforce the exact decoded
   paths below on every occurrence, including objects and arrays under
   unread or repeated members. Alternative spellings fail to supply a
   required field.

   | Decoded key | Allowed paths |
   |---|---|
   | `approved_headers` | `rows[*].approved_headers` |
   | `headers` | `rows[*].code.headers` |
   | `code` | `rows[*].code` |
   | `module`, `defines`, `qualified`, `expressions`, `extern_blocks`, `impls`, `c_facts`, `stand_in` | Direct children of `rows[*].code` |
   | `blocks` | `rows[*].blocks`, `rows[*].code.blocks`, `rows[*].code.stand_in.blocks` |

   The existing JSON parser preserves decoded pairs and named lookup
   takes the first. Use it with these scoped inventory checks. #405
   decides whether to reject duplicates in every object or unknown
   members in fixed records, including near misses next to valid keys
   and competing well-formed expression members. Resolve #405 before a
   checker or schema change relies on that broader policy.
   [JSON reader](../../crates/xtask/src/json.rs)
   · [ABI consumer](../../crates/xtask/src/abi.rs)

   Validate the ADR list independently of both JSON arrays. On a parsed
   row, apply the name validator to each present array even when it is a
   forbidden second mirror. Keep copy placement, status and name checks
   when the ADR table fails to parse. For matching identities select the
   comparison by status. A forbidden mirror cannot satisfy one that is
   missing. For an implemented row with missing code and a nonempty ADR
   list, report both missing code and the `code.headers` mismatch against
   `[]`, even when a leftover `approved_headers` matches. The empty value
   in that diagnostic supplies no mirror. Refuse inventory errors before
   any caller uses the inventory or generates C input.

3. **Firm. Preserve approval across transitions.** Change statuses,
   source and complete inventory records in the same change. Before
   affected code, pin the owner-accepted row's merge SHA. Compare that row
   by number, ID, five cells and ordered headers with the current base.
   Validate the copy in each snapshot. Repeat the comparison on the
   pinned merge candidate and on any changed base. Refuse a difference,
   ambiguous identity or missing acceptance. A single-tree check can
   accept matching edits to both lists. Addition, removal, substitution,
   case change or reordering of a header requires its own owner-merged
   point 7 Working amendment before code. Re-pin after that amendment.
   An implementation PR cannot approve its own header list.

   The following synthetic row has the same sites on Linux and macOS,
   no pending clauses or mandatory absence probe, and approved list H =
   `["a.h","b.h"]`. L is the four Linux triples and M the macOS triple.
   Targets outside each implemented set are explicitly approved.

   | Transition | Accept | Refuse |
   |---|---|---|
   | Wholly approved | H in `approved_headers` alone. For `none`, omit both keys. | Missing H, an explicit staged `[]`, `["none"]`, either key on the `none` control or a code shell. |
   | First implementation, empty → L | Move H unchanged into complete `code.headers` and remove `approved_headers`. | Equal or stale leftover mirror, staged H alone, reversed H or missing code. |
   | Partial implementation, empty → M or L+M → M | Keep H only in `code.headers`, including while Linux is approved. Use macOS proof inputs on M. | Choosing the mirror by Linux status, a per-target copy or code compiled on an approved triple. |
   | Complete implementation, L → L+M | Keep H once and prove both platforms. An implemented `none` row carries `code.headers: []`. | Missing target, missing site, partial code, omitted empty array or treating H as platform proof. |
   | Loss of last implementation, M → empty | Remove all remaining code and the code record in the same change. Restore H to `approved_headers`, or omit both keys for `none`. | Lingering site or code record, omitted H or a stale or duplicated list. |

   For a row like row 11, an L-only implementation has `setrlimit` and
   `prctl`, and an M-only implementation has `setrlimit` with its macOS
   link origin. In a synthetic switch between them, replace the complete
   source and record together, including the `prctl` declaration, two
   calls and Linux-only C facts when moving away from L. Keep the five
   ADR cells and H, with H in `code.headers` throughout. Refuse stale
   Linux sites in the M record or sites compiled on the approved side.
   The live row stays L-only. The checker expects the whole recorded site
   set on each implemented target. #406 supplies exact per-target
   agreement before concurrent implementations with different site sets.
   [Target checker](../../crates/xtask/src/os.rs)
   · [Clause controls](../../crates/xtask/src/os/contract/tests.rs)

4. **Firm. Preserve site and proof obligations.** Apply ADR 0005's closed
   list and compare source, inventory and ADR exactly on every implemented
   target, including IDs, declarations, ABI, link origin, blocks, roles,
   operands, counts, operations, impls and reviewed obligations. Refuse
   every unlisted site and every site or foreign item on an approved
   target, including in a mixed row. Keep named expectations, sheet safety
   evidence, one private function per block, one permitted operation,
   safe validation, native successes, failures and refusals, Miri
   stand-ins, shim sanitizers and owned-fixture fuzzing. Staged approval
   adds zero implemented or fuzz IDs. ADR 0005's seven-target and proof
   rules, its Working rows and sheets, and [ADR 0008](0008-os-validator-fuzz-targets.md)
   continue to govern.

   Validate the entire inventory before generating any C input. Select
   implemented foreign rows per target. On Linux use the checked header
   order in the macro scan, assertions and qualified probes, separate
   from common includes. Keep the scan's `_GNU_SOURCE` and the existing
   assertion defines. macOS and Windows use their own proof inputs.
   Header approval by itself supplies zero ABI evidence. A sheet-required
   absence probe still uses the checked Linux list in order. Sheet 14's
   GNU implementation supplies `code.headers`, `defines` and
   `qualified` to its musl probe with the musl compiler and headers.
   Keep full GNU proof, partial legacy glibc 2.28 evidence and a native
   test on proved absence there, and musl withholding on proved
   `SCM_PIDFD` absence. Revisit if the name appears in either absence
   lane. If an addition or loss of a last implementation would leave
   every target approved while a qualified probe is still required,
   hold that change for #407. A staged list alone supplies neither the
   qualified name nor feature macros. The current path needs `Code`.

   Keep ADR 0005 points 5.6 and 5.7, library floors and native runs.
   Compile Rust-derived assertions in C11 with warnings fatal using the
   target's compiler and headers. Check size, alignment, offsets, member
   and pointer types, array counts, constants, prototypes and callbacks,
   with `_Generic` without a default for type assertions. Keep the
   same-size wrong member, off-by-one constant, changed argument or return
   and changed callback controls. Keep proof out of the product and keep
   sheet 24's release assembly check. A header or library change requires
   reruns. Unrun proof is MISSING and blocks shipment on that target.

## Consequences

**INSPECTED** at the review and drafting pins. The 24 live rows agree on
number, ID, five cells and effective header list. Rows 2–7, 9–10, 16–20 and
23 are wholly approved with `none`. Rows 1, 8, 11–15, 21–22 and 24 have
code. Only row 24 stores an explicit empty array. Mixed rows 11 and 14
already use the implemented form. The proposal adds one optional field
and a move when the implemented set crosses zero. The live inventory
requires zero migration.

**PROPOSED.** #401 and #402 require zero schema migration and zero
changes to live rows. #402 changes only the checker, tests, consequential
fixtures, stale text and review records. Use synthetic extensions.

**PROPOSED.** #402 pins this ADR's accepted merge, re-checks its base,
and supplies executable enforcement before the new form is used. #394
depends on both merges. It adds only settled approved rows to the table,
copy and shared independent expectations, checks shifted diagnostics and
reruns both suites and inventory commands. #403's decision for rows 25–26
and the platform holds for 27–28 remain separate. #282 supplies later
implementation and executed site proof.

### Controls owed by #402

1. Show a named test fail at its intended assertion on the old reader,
   which ignores staged H and uses `[]`, and pass on the new one. Use
   shared independent expectations for current and extended identities in
   both suites. Keep #393's malformed-table, missing-tail, duplicate,
   reordered, mirrored-edit and partial-lookup refusals.
2. Exercise the transitions in both directions in unit tests and
   `check-os --self-test`. Cover both `none` forms, live and extended
   successes, missing, extra, stale, reordered and case-changed lists,
   wrong types, code shells, misplaced keys, equal and conflicting dual
   mirrors, repeated decoded names, escape equivalents and nested copies
   under unread or repeated members. Plant substitutions for a required
   mirror, including `approved_header`, `approvedHeaders` and
   `linux_headers`. Reject `null` on a wholly approved `none` row and
   on an implemented row, non-arrays and arrays with non-strings.
   Check invalid names such as `a//b.h` and duplicate names on each side
   and together, diagnosing both invalid arrays and forbidden placement
   when both apply. Retain the paired missing-code diagnostics with a
   matching leftover H. On table failure still diagnose empty or
   misplaced `approved_headers` and bad names in either array. Cover
   Linux exclusion, no declarations, non-Linux-only declarations, drift
   in any of the five cells, bad clauses or statuses, split GNU/musl
   pairs and pending or withheld implementation. Compare two pinned
   snapshots and accept unchanged H while refusing matching edits to both
   lists. Actual prior owner acceptance is a review gate.
3. Retain the five point 6.7 plants. Swap one declaration at fixed count,
   add an extern item, add approved-only code, remove an implemented
   item, and add a second call or raw read at fixed ID, count and item set.
   Exercise the synthetic row 11 switch both ways, stale sites, a
   declaration on the approved side, missing code and incomplete code.
   For every inventory error, including one in the last row, verify zero C
   generation and probes. Check row 8 scan and assertion order and
   defines, row 14 probe inputs and the absence of Linux includes on
   other platforms. Contrast row 14 with a synthetic wholly approved row
   retaining the same withholding and qualified-name clauses. Show that
   without code `withheld_on_musl` is false and staging supplies zero
   absence evidence.
4. Hold unrelated fields fixed and assert the offending row, field,
   reason and target wherever relevant. Record the revision, platform,
   red and green diagnostics, exit statuses and class S reviews through
   owner merge. Run `cargo nextest run -p xtask --retries 0 --no-tests fail`
   locally and on native GNU and musl with matching compilers, identifying
   the Linux propagation tests that ran. Run `cargo --locked xtask check-os`
   and its `--self-test`, `cargo xtask check`, `cargo test --doc --workspace` and
   local `cargo --locked xtask check-abi --self-test`. In CI run
   `cargo --locked xtask check-abi --target <triple>` on GNU and musl and
   the `--legacy-glibc-2-28` lanes. On OS-conditional edits run
   `cargo clippy --all-targets --workspace --target <triple>` for Linux,
   macOS and Windows.

## Alternatives considered

- **Keep the current representation.** It blocks nonempty approved lists
  at zero implementations. A code shell would misuse the implementation
  record as header storage and interfere with module ownership and
  reporting.
- **Compare only once a target implements.** The approval stage loses
  its independent copy. Deriving the missing copy from the ADR has the
  same cost.
- **Keep concurrent mirrors or prefer one by precedence.** Two copies
  require synchronization and precedence can conceal a stale list.
  Per-target header fields duplicate a row-wide list.
- **Use one permanent row-level field.** This avoids moving the list at
  a transition and requires migrating ten coded rows and updating ABI
  consumers. Requiring an explicit empty list for every wholly approved
  `none` row would rewrite another fourteen rows.

## Review

### Pre-code design, 2026-12-14

The review pin was `eabcb08b`. The
[indexed review record](../reviews/2026-12-14-401-header-mirror-adr.md)
gives the pins, calibration, acceptance evidence and convergence note.
At `b0ef67c1`, ordinary Class S reviews and design review before
code pin `glm-5.3` high and DeepSeek Flash at default. The Strongest
row includes architecture ADRs and security reviews and pins
`glm-5.3` max and DeepSeek Flash max where eligible. The workflow
reserves `glm-5.4` for seats the owner chooses it for.
[Workflow, lines 267–268 and 310](../workflow.md#model-routing)

Whether ADR 0011 is an architecture ADR was left undecided. The
controller applies the Strongest row as a precaution. GLM 5.3 high
passed the ordinary design seat with two observations. The earlier
GLM high and DeepSeek default-tier design and change seats are
ordinary-tier reviews, so Strongest-tier coverage requires the two
whole-change reads recorded below. The Gemini security seats ran at
`gemini-4-neon-high`, the Strongest Gemini pin. The owner's “No
Claude subagents” instruction for this period made the preferred
Claude Mythos 5.2 seat unavailable. No Claude seat ran. Quota
headroom was not reported.

| Design round and finding | Origin and kind | Disposition |
|---|---|---|
| v1 Gemini G1, major. Duplicate and misplaced member ambiguity. | origin: pre-existing<br>kind: contract and missing mechanism | V2 adds scoped decoded-key and placement checks. The existing status and expression validation narrowed the finding. #405 holds broader policy. |
| v1 Gemini G2, minor. A null staged field could count as absent. | origin: pre-existing<br>kind: contract | V2 requires a string array wherever the key is present and specifies wrong-type controls. |
| v1 Gemini G3, minor. A staged field could mask missing implemented code. | origin: pre-existing<br>kind: correctness | V2 selects by implementation status and keeps paired diagnostics and independent validation. |
| v1 DeepSeek D1, major. Last-implementation removal could strand required absence proof. | origin: pre-existing<br>kind: contract and missing mechanism | V2 preserves row 14's GNU code inputs for the musl probe and specifies the synthetic contrast. #407 holds the all-approved case that still requires the probe. |
| v1 DeepSeek D2, major. Mixed example omitted differing site sets. | origin: pre-existing<br>kind: contract and missing mechanism | V2 states the same-site assumption and adds a synthetic full-record switch between Linux and macOS. #406 holds concurrent differing sites. |
| v1 DeepSeek D3, minor. Independent expected identities lacked a clear source. | origin: pre-existing<br>kind: other | V2 names the inventory suite's ordered `EXPECTED` for both suites. |
| v1 GLM L1, observation. Empty shells can fail at different stages. | origin: pre-existing<br>kind: other | V2 distinguishes malformed input from the later zero-site status refusal. |
| v1 GLM L2, observation. The negative-control citation was incomplete. | origin: pre-existing<br>kind: other | V2 extends the citation through the raw-read variant. |
| v2 Gemini verification, minor. The set of guarded keys was open-ended. | origin: introduced by design fix round 1<br>kind: contract | V3 names the exact decoded keys and permitted paths. Point 2 uses them, including all three `blocks` paths. |
| v2 GLM refutation, minor. The independent deferrals lacked named issues and blocker links. | origin: introduced by design fix round 1<br>kind: contract | V3 names the decisions, evidence and first dependent work. The GLM 5.3 high re-check returned `deferrals_ok`. Brief v3 was filed as #405, #406 and #407. Live blocker metadata was outside the offline check. |

In the first review Gemini and DeepSeek failed. Both passed their v2
fix-round-1 verification. In design fix round 2,
the v3 refutation re-check passed with minors from the associated
brief review. V3a fixed the brief links. The closed paths are carried
into the decision text covered by the draft ADR security PASS.

| Follow-up brief round and finding | Origin and kind | Disposition |
|---|---|---|
| Initial GLM 1, minor. Model ID missing from the footers. | origin: pre-existing<br>kind: other | V2 footers give the served model. The review record gives the route. |
| Initial GLM 2, minor. Checker evidence lacked a supplier. | origin: pre-existing<br>kind: contract | V2 assigns decision evidence to each specification issue and execution to its checker handoff. |
| Initial GLM 3, minor. Expression citation conflated validation and lookup. | origin: pre-existing<br>kind: other | V2 cites the validation and first-match loop separately. |
| Initial Gemini 1, major. Firm partial supersession and sweep were missing. | origin: pre-existing<br>kind: contract | V2 requires the text, status, index, sweep and Strongest review for a Firm change. |
| Initial Gemini 2, major. Closure, baseline and handoffs were underspecified. | origin: pre-existing<br>kind: contract | V2 names accepted decisions, merge pins, the fallback base and evidence suppliers by outcome. |
| Initial Gemini 3, major. Concurrent agreement omitted C facts, operands and stand-ins. | origin: pre-existing<br>kind: contract | V2 adds those controls and the ABI self-test. #406 retains the open mechanism. |
| Initial Gemini 4, major. Malformed JSON never reached the reader paths in the proposed proof. | origin: pre-existing<br>kind: contract | V2 requires exercises of both checker inventory paths before row use or C generation. |
| Initial Gemini 5, major. Empty selection could skip proof and the venues were unclear. | origin: pre-existing<br>kind: contract | V2 covers empty selection, GNU and musl execution and evidence for either #407 decision. |
| Initial Gemini 6, minor. The source citation skipped the row parser and its status refusal. | origin: pre-existing<br>kind: other | V2 extends the spans to the parser, decoded-key lookup and expression assertion loop. |
| Initial Gemini 7, minor. The live inventory cannot exercise concurrent row 11. | origin: pre-existing<br>kind: consistency between parts | V2 uses synthetic concurrent fixtures and a live staging control. |
| GLM verification 1, minor. Design v3 linked the first brief draft. | origin: introduced by brief fix round 1<br>kind: consistency between parts | V3a updates all three links to brief v2 (`fd06ecfef72444d3`), preserving their anchors. |
| GLM verification 2, minor. Criterion 2 required partial supersession in all cases. | origin: introduced by brief fix round 1<br>kind: contract | Brief v3 (`185d364077c5fe4d`) assigns partial supersession to Firm changes and records the case for a Working amendment where it suffices. Both paths require Class S review. |

GLM 5.3 high passed the initial briefs with three minors. Gemini 4
Neon high failed with five majors and two minors. One brief fix round
produced v2, which Gemini passed with zero findings and GLM passed
with the two minors above. Design v3a and brief v3 address those
minors. The filed issues use brief v3. The author recorded the minor
fixes under [ADR 0002](0002-ai-use-and-attribution.md#decision) without
a further seat review. The design and brief findings narrowed to
wording and links, with zero confirmed in-scope correctness or
contract findings open after disposition.

### ADR change review and fix round 1

On `b0ef67c1..8ca77362`, the ordinary-tier DeepSeek Flash seat
failed with three majors and three minors and the ordinary GLM 5.3
high seat passed with two minors. The separate Gemini Neon high
security seat passed with zero findings.

| Finding | Origin and kind | Disposition |
|---|---|---|
| DeepSeek D1, major. Strongest-row eligibility and the security preference lacked evidence. | origin: pre-existing<br>kind: other | Still open after fix round 1. The controller applies the Strongest row, with the required whole-change reads below. The routing and Claude availability are recorded above. |
| DeepSeek D2, major. Fix-round-2 verification and convergence were missing. | origin: pre-existing<br>kind: other | Recorded the v3 refutation check, exact paths, brief PASS verdicts and minor dispositions above. The indexed review record gives their acceptance evidence and the convergence counts. |
| DeepSeek D3, major. Full-file sweep reads and hit dispositions lacked evidence. | origin: pre-existing<br>kind: other | Recorded the full reads and dispositions below, including the explicit #402 handoff for live reader and test text. |
| DeepSeek D4, minor. Finding tags and seat identities were incomplete. | origin: pre-existing<br>kind: other | The indexed review record supplies the tags, agents, efforts, verdicts and quota reporting status. Fix round 2 identifies the independent v2 refutation seat as `glm:glm-5.3`. |
| DeepSeek D5, minor. The ADR omitted per-round findings. | origin: pre-existing<br>kind: other | The per-round tables give each finding and disposition. |
| DeepSeek D6, minor. Prior approval and the #402 scope limits were implicit. | origin: pre-existing<br>kind: consistency between parts | Point 3 bars self-approval by implementation PRs. Consequences record the migration, live-row, file-scope and synthetic-extension limits. |
| GLM G1, minor. The sweep lacked the required full-file reads. | origin: pre-existing<br>kind: other | Disposition and evidence as for D3. |
| GLM G2, minor. Preferred-seat availability and quota routing were missing. | origin: pre-existing<br>kind: other | Disposition and evidence as for D1. Quota headroom was not reported. |

### ADR change verification and fix round 2

DeepSeek's scoped verification of `3a1bdadd` failed. D1 and D4
carried over, with three new findings.

| Finding | Origin and kind | Disposition |
|---|---|---|
| V1, major. The two change seats fell short of the Strongest row. | origin: introduced by ADR change fix round 1<br>kind: other | The earlier GLM and DeepSeek change seats are recorded as ordinary-tier. Both Strongest-tier whole-change reads are recorded below. |
| V2, minor. The plan lacked the owner's model choice. | origin: introduced by ADR change fix round 1<br>kind: other | The owner chose `glm-5.4` for final seats in the 2026-12-14 review period. GLM's whole-change read used max effort. |
| V3, minor. The design links and filed brief basis were unclear. | origin: introduced by ADR change fix round 1<br>kind: consistency between parts | Design v3a links to brief v2. #405–#407 use brief v3, with the two fixes of GLM's own minor findings recorded above. |

### Whole-change reads, security verification and fix round 3

The Strongest-tier whole-change reads covered the decision and change at
base `b0ef67c152772909fd8e67bee471d72080aed43c`, head
`ec19c42915102e3ed35d8f62ad27b318c41ef237` and candidate squash tree
`2300c085a723e1185d6171b3937806269d6d5e21`.

| Seat | Verdict | Files read |
|---|---|---|
| GLM 5.4 (`glm:glm-5.4`, max) | PASS, two minors | [16 reported entries](../reviews/2026-12-14-401-header-mirror-adr.md#glm-files-read), including the ADRs, workflow, review record, inventory and OS and ABI checker sources |
| DeepSeek Flash (`deepseek:deepseek-flash`, max) | PASS, two minors. Resumed once after hitting the turn cap. | [23 reported entries](../reviews/2026-12-14-401-header-mirror-adr.md#deepseek-files-read), including the ADRs, workflow, review record, inventory and OS and ABI checker sources |
| Gemini 4 Neon (`gemini:gemini-4-neon-high`, high), security delta `8ca77362..ec19c429` | PASS, zero findings | [ADR and review record delta](../reviews/2026-12-14-401-header-mirror-adr.md#gemini-delta-files), including “An implementation PR cannot approve its own header list.” |

| Finding | Origin and kind | Disposition |
|---|---|---|
| GL1, minor. The whole-change verdicts and coverage were missing. | origin: introduced by ADR change fix round 2<br>kind: other | Both Strongest-tier reads are recorded above. |
| GL2, minor. Recorded security coverage predated the self-approval sentence. | origin: introduced by ADR change fix round 1<br>kind: other | Gemini passed the delta containing the sentence. |
| DS1, minor. Scoped verification of fix round 2 was missing from the record. | origin: introduced by ADR change fix round 2<br>kind: other | The [pending scoped verifications](../reviews/2026-12-14-401-header-mirror-adr.md#pending-scoped-verification) give the finding seats' pins for `ec19c429` and fix round 3. |
| DS2, minor. The old-rule source wording lacked in-file annotations. | origin: pre-existing<br>kind: consistency between parts | The inventory reader and corresponding test now point to ADR 0011 and #402, as recorded in the sweep below. |

### Supersession sweep

**INSPECTED** at `b0ef67c1`. Searched all tracked files for `0005`,
`ADR 0005`, the ADR filename, each superseded sentence and its key
wording, `code.headers`, `headers_for`, `approved_headers`, Linux ABI
headers, sole and empty mirror, and absent-code and approved-only
claims. The sweep included split-line matching and paragraph searches
for paraphrases that put header or mirror wording near approved-only
or absent implementation. Each file in the first table was read in
full. The four superseded sentences are quoted in point 1.

| Old-rule file read in full | Hit and disposition |
|---|---|
| [ADR 0005](0005-ironafs-os.md) | Points 2 and 6.7 specify the sole code mirror and empty fallback. Both have reciprocal annotations and the status and index cross-reference this proposal. The #187 and #180 Review entries retain their historical pins. |
| `crates/xtask/src/os/inventory.rs` | The module description, `Code.headers` and `header_problems` carry pointers to ADR 0011's partial supersession and #402. The current reader also enforces the old rule through `parse_row` and `row_problems`. #402 updates the checker, including copy checks on table failure, and the stale text. |
| `crates/xtask/src/os/inventory/tests.rs` | `none_means_an_empty_mirror_even_for_a_row_without_code` exercises the old fallback on row 23 and the explicit empty array on row 24. Its comment points to ADR 0011 and #402. `approved_extension_refuses_code` covers code at zero implementations. #402 updates the fallback cases with the two staged forms and keeps the code refusal. |
| [#159 ABI headers record](../reviews/2026-11-25-159-abi-headers.md) | The first design round explicitly records the empty mirror when code is absent. Its design and execution evidence stay pinned to that change. |
| [#393 reader record](../reviews/2026-12-13-393-inventory-reader.md) | The row 23 mismatch plant and the named empty-mirror test record the old comparison. Retained as evidence at the #393 pins. |

| Related hits | Disposition |
|---|---|
| [ADR index](README.md) | The 0005 and 0011 entries cross-reference the proposed scope. |
| [#118 OS review](../reviews/2026-11-21-m2a-57-os-part-a.md) | The omitted-header proof finding predates the mirror rule. Retained at its pin. |
| [#146 platform proof review](../reviews/2026-11-24-146-os-guards.md) | Sheet 14's separate native and qualified absence evidence remains applicable at its recorded pins. |
| [DF8a-1 brief review](../reviews/2026-12-03-276-df8a-1-issue-brief.md) | Approval includes the header mirror before later implementation and proof. Retained at its filing pin. |
| [#180 grammar review](../reviews/2026-12-06-180-check-os-closed-grammar.md) | Pinned clause-grammar and site controls remain applicable. |
| `crates/ironafs-os/sites.json` | The live 24 rows fit the existing and proposed rules. Each coded row still supplies `code.headers`. |
| `crates/xtask/src/os/contract.rs` and `os/contract/tests.rs` | Target eligibility, row clauses and independent identity expectations remain applicable. |
| `crates/xtask/src/os.rs` and `os/self_test.rs` | Existing callers and plants check the shared inventory and exact implemented and approved target coverage. #402 supplies the staging controls. |
| `crates/xtask/src/abi.rs`, `abi/qualified.rs`, `abi/self_test/qualified.rs` and `abi/tests.rs` | The scan, assertions and sheet 14 qualified probe still use target-specific checked inputs from a complete code record. |
| `crates/xtask/tests/fixtures/reuse-report/` at `a601196c` (inventory) and `cd6591bf` (ABI) | The earlier reader and direct uses of `code.headers` are pinned inputs for reuse-report tests. |
| `.github/workflows/ci.yml`, `.github/workflows/ci-main.yml` and `crates/xtask/tests/fixtures/workflows/mixed-ci.yml` | The references govern the existing check gates, target and library lanes, and proof jobs. The fixture stays pinned. |
| ADRs 0004, 0007, 0008 and 0009 | These references concern OS boundaries, allowed sources, fuzz sites and the guard. Their applicable decisions retain their scope. |
| Repository README, coding standards, specs and per-account research | The references concern unsafe scope, binding policy and site evidence. |
| Other OS source, checker and fixture references | These point to operating-system bindings, operands, clause checks, allowances, or platform proof. The status-selected mirror changes none of those contracts. |
| Other review records and numeric-only matches | Prior reviews retain their revision pins. Numeric-only matches outside the ADR references are unrelated to the mirror. |

| Actor | Mirror and absent-code rule | Implementation and proof rule |
|---|---|---|
| Maintainer's session | Review the independent copy against the accepted number, ID, five cells and ordered list. Pin the owner-approved merge and re-check the exact merge candidate using point 3. | Require owner acceptance before code, check the complete implemented record and retain the sheet evidence. Hold first use of the new form for #402. |
| Contributors and their agents | Supply the one status-selected copy and move it unchanged with the status and record. Use a separate Working amendment first for header changes. | Keep wholly approved rows free of code records and approved targets free of sites. Supply exact implemented-site and platform proof before shipment. |
| Bots and CI | Today the shared reader uses `code.headers` or `[]`. #402 implements the staged field, rejects missing, ambiguous and invalid copies and keeps independent checks if the table fails. | Require the existing target, site, fuzz and ABI checks. Reject invalid inventory before C generation. CI checks one tree. Prior acceptance and snapshot comparisons also require review. |

### Evidence before acceptance

**PROPOSED.** Use the [workflow](../workflow.md) Class S requirements
for the ADR change, separate security review and the consistency pass.
Give eligible non-author reviewers the closed table and governed
sources. Record strongest-row eligibility, served model, effort,
calibration, verdict, finding origin and kind, dispositions, fix
evidence and any convergence permissions. Apply the workflow's
author-family exclusions. Record the author's reuse reports and
manual neighbour comparisons and the two non-author consistency
seats under §3a. Pin base, head and the candidate squash tree and
record the final required-seat verdicts and the fresh whole-change
read when §3 step 8 requires it.

Record platform, revision, commands, zero exits and caught plants for
`cargo --locked xtask check-os` and its `--self-test` on the submission's
unchanged inventory. Re-check sources and rerun on a changed base.
The owner decides the representation, exclusivity, shell rule and
transition by accepting the exact reviewed candidate at merge. At
acceptance date this ADR and ADR 0005's partial-supersession entry
alongside ADR 0008, update both index entries, record the merge commit
and verify tree equality with the reviewed candidate. ADR numbering is
checked at merge. This proposal grants no site, exception or authority
to write implementation ahead of the applicable decisions.
