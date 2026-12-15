<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0011: Mirror approved Linux ABI headers before implementation

Status: accepted 2026-12-14 by the owner (#401). Class S.
PR #410 was squash-merged as `841f7fb5e75bfd563e143604b08dbcb4aa5677b8`.
Its tree `58a2c1ee8b70d39865f4ef95be40cc2b475253c1` matches the tree of
the reviewed PR head `1932ffef`.
Partly supersedes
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

Class S, 2026-12-14. The [#401 review record](../reviews/2026-12-14-401-header-mirror-adr.md)
gives the dated seat rows, served efforts, pins, verdicts and fix
evidence. The controller applied the Strongest row while the
architecture-ADR classification remained undecided. DeepSeek Flash
max covered the pre-code design and its first fix. Gemini Neon high
held security at its Strongest pin. GLM 5.4 max, chosen by the owner
for final seats that day, and DeepSeek Flash max held the whole-change
seats at their original pins. The GLM 5.3 high design, refutation,
brief and change seats, Gemini brief seats, and DeepSeek Flash high
change and verification seats were ordinary-tier extras. The owner's
standing instruction made the preferred Claude seat unavailable.

### Pre-code design and two fix rounds

The repository pin was `eabcb08b`. Design v1 failed with two DeepSeek
majors and one Gemini major. GLM passed with two observations. The
DeepSeek and Gemini v2 verifications passed. V3 incorporated the
GLM refutation re-check and the exact key paths.

| Finding | Origin and kind | Disposition |
|---|---|---|
| Design G1, Gemini major. Duplicate and misplaced keys could escape the mirror check. | origin: pre-existing<br>kind: contract | V2 added scoped decoded-key and placement checks. The existing repeated-status refusal and per-expression validation narrow the claim. #405 holds the wider policy after GLM's deferral review. |
| Design G2, Gemini minor. The staged key could treat `null` as absence. | origin: pre-existing<br>kind: contract | V2 requires a string array for every present staged key. Gemini verified v2. |
| Design G3, Gemini minor. Missing implementation code could select the staged mirror. | origin: pre-existing<br>kind: correctness | V2 selects by status and checks each present copy independently. Gemini verified v2. |
| Design D1, DeepSeek major. An all-approved state could lose mandatory probe inputs. | origin: pre-existing<br>kind: missing mechanism | V2 preserved the row 14 musl probe from GNU code and held the synthetic wholly approved case for #407. The live and reviewed #394 scope refutes an immediate proof gap. DeepSeek verified v2 and GLM reviewed the deferral. |
| Design D2, DeepSeek major. Mixed implementation could require unequal site sets. | origin: pre-existing<br>kind: missing mechanism | V2 added a synthetic row 11 whole-record switch and its stale-site control. The concurrent unequal-set case belongs to #406. DeepSeek verified v2 and GLM reviewed the deferral. |
| Design D3, DeepSeek minor. The identity fixture's source was ambiguous. | origin: pre-existing<br>kind: other | V2 names one independent ordered `EXPECTED` and its shared `Table.expected` consumer. |
| Design L1, GLM observation. Shell refusals occur at two stages. | origin: pre-existing<br>kind: other | V2 distinguishes malformed shells rejected at parse time from parseable zero-site records refused by the status check. |
| Design L2, GLM observation. The raw-read control was cited incompletely. | origin: pre-existing<br>kind: other | V2 extends the self-test source span through the full control. |
| V2 security minor, Gemini. The placement check used an open set of names. | origin: introduced by design fix round 1<br>kind: contract | V3 specifies the exact decoded keys and legal paths, now in decision point 2. Gemini covered this text in the change security review. |
| V2 refutation minor, GLM. The deferrals lacked suppliers and blocker links. | origin: introduced by design fix round 1<br>kind: contract | V3 names each supplier, deciding evidence and first dependent work. GLM returned `deferrals_ok`. The briefs were filed as #405–#407. Live blocker metadata remains unverified. |

Design counts reached zero blockers and majors at v2. V3 addresses the
two v2 contract minors. The scoped design can proceed under either
resolution of each held mechanism. #402 and the reviewed #394 rows
leave all three dependency triggers for later work.

### Follow-up issue briefs

GLM passed v1 with three minors. Gemini failed v1 with five majors and
two minors. Both passed v2, with two new GLM minors. The design v3a
links point to brief v2 (`fd06ecfef72444d3`), and the filed issues use
brief v3 (`185d364077c5fe4d`). The two final minor fixes were recorded
under [ADR 0002](0002-ai-use-and-attribution.md#decision).

| Finding | Origin and kind | Disposition |
|---|---|---|
| Brief GLM 1, minor. The footer lacked the served model. | origin: pre-existing<br>kind: other | V2 identifies the model and the review record gives the Codex CLI route. |
| Brief GLM 2, minor. Executable acceptance evidence lacked a supplier. | origin: pre-existing<br>kind: contract | V2 identifies the specification evidence and assigns execution to the follow-on checker work. |
| Brief GLM 3, minor. An ABI citation conflated validation and lookup. | origin: pre-existing<br>kind: other | V2 cites the two operations separately. |
| Brief Gemini 1, major. Firm changes lacked supersession and sweep requirements. | origin: pre-existing<br>kind: contract | V2 requires the affected text, status, index, sweep and Strongest review for a Firm change. |
| Brief Gemini 2, major. Closure, baseline and handoffs were underspecified. | origin: pre-existing<br>kind: contract | V2 names accepted decisions, merge pins, the fallback base and evidence suppliers by outcome. |
| Brief Gemini 3, major. Concurrent agreement omitted C facts, operands and stand-ins. | origin: pre-existing<br>kind: contract | V2 adds those controls and the ABI self-test. #406 retains the mechanism decision. |
| Brief Gemini 4, major. The proposed proof bypassed the inventory readers. | origin: pre-existing<br>kind: contract | V2 requires malformed inputs to exercise both checker paths before row use or C generation. |
| Brief Gemini 5, major. Empty selection could skip proof and venues were unclear. | origin: pre-existing<br>kind: contract | V2 covers empty selection, the GNU and musl execution venues and evidence for either #407 decision. |
| Brief Gemini 6, minor. Source citations skipped row parsing and repeated status refusal. | origin: pre-existing<br>kind: other | V2 covers the parser, decoded-key lookup and assertion loop. |
| Brief Gemini 7, minor. The live inventory cannot exercise concurrent row 11. | origin: pre-existing<br>kind: consistency between parts | V2 uses synthetic concurrent fixtures and a live staging control. |
| Brief v2 GLM 1, minor. Design v3 linked brief v1. | origin: introduced by brief fix round 1<br>kind: consistency between parts | Design v3a points all three links to brief v2 at the same anchors. |
| Brief v2 GLM 2, minor. Criterion 2 required partial supersession unconditionally. | origin: introduced by brief fix round 1<br>kind: contract | Brief v3 requires supersession for Firm changes and a recorded basis when a Working amendment suffices. Both paths require Class S review. |

### ADR change review and fix rounds 1 and 2

At `b0ef67c1..8ca77362`, ordinary DeepSeek high failed with three
majors and three minors, ordinary GLM high passed with two minors,
and Gemini security passed with zero findings. DeepSeek high's
round-1 verification at `3a1bdadd` failed with D1 and D4 open, plus
V1–V3. The round-2 fix was `3a1bdadd..ec19c429`. Its later
correct-pin high rerun failed with D1 and V1 open, one new major
and one new minor. It accepted D4 and V2–V3.

| Finding | Origin and kind | Disposition |
|---|---|---|
| Change D1, DeepSeek major. Strongest coverage and preferred security-seat availability lacked evidence. | origin: pre-existing<br>kind: other | Round 1 explained Gemini and Claude routing. The rewrite gives the actual design efforts and the later whole-change pins. D1 was open on the high rerun. Both fresh whole-change reads and both scoped verifications below passed. |
| Change D2, DeepSeek major. Design v3 verification and convergence were missing. | origin: pre-existing<br>kind: other | Round 1 recorded the refutation re-check, exact paths, brief verdicts and minor dispositions. DeepSeek verified them. |
| Change D3, DeepSeek major. The sweep lacked full-file reads and dispositions. | origin: pre-existing<br>kind: other | Round 1 supplied the full reads and #402 handoff in the sweep. DeepSeek accepted that evidence. The later annotations are recorded below. |
| Change D4, DeepSeek minor. Finding tags and seat identities were incomplete. | origin: pre-existing<br>kind: other | The seat tables and finding tags were added, including agent `glm` for the v2 refutation seat. The high rerun verified D4. |
| Change D5, DeepSeek minor. The ADR omitted individual findings. | origin: pre-existing<br>kind: other | Round 1 added each round's findings and dispositions. DeepSeek verified the coverage. |
| Change D6, DeepSeek minor. Prior approval and #402 scope limits were implicit. | origin: pre-existing<br>kind: consistency between parts | Point 3 bars self-approval. Consequences give the migration, live-row, file-scope and synthetic-extension limits. DeepSeek verified the text. |
| Change G1, GLM minor. Full sweep reads lacked evidence. | origin: pre-existing<br>kind: other | Round 1 recorded the full reads, as for D3. |
| Change G2, GLM minor. Preferred-seat availability and quota reporting were missing. | origin: pre-existing<br>kind: other | Round 1 recorded the Claude instruction and that quota headroom was unreported. |
| V1, DeepSeek major. Both initial change seats were ordinary-tier. | origin: introduced by ADR fix round 1<br>kind: other | V1 was open on the high rerun. The rewrite gives the served efforts, and the fresh Strongest reads below give the refreshed pins. |
| V2, DeepSeek minor. The GLM 5.4 choice lacked owner evidence. | origin: introduced by ADR fix round 1<br>kind: other | Round 2 dated the owner's choice for final seats to the 2026-12-14 review period. The high rerun accepted it. |
| V3, DeepSeek minor. Design links and the filed brief basis were unclear. | origin: introduced by ADR fix round 1<br>kind: consistency between parts | The record identifies the reviewed v2 link targets, filed v3 bodies and minor-fix basis. The high rerun accepted it. |
| High rerun major, DeepSeek. The round-2 record misstated served efforts. | origin: introduced by ADR fix round 2<br>kind: other | The rewrite records max for the DeepSeek design runs and high for the initial change runs. Both fresh whole-change reads of the rewrite passed. |
| High rerun minor, DeepSeek. A run label substituted for the agent ID and tier for effort. | origin: introduced by ADR fix round 2<br>kind: other | The rewrite records agent `deepseek`, model `deepseek-flash` and high effort separately from the run label. |

### Whole-change reads, security delta and fix round 3

GLM 5.4 max and DeepSeek Flash max each passed with two minors at base
`b0ef67c1`, head `ec19c429`, and candidate tree `2300c085a723`.
Their [read lists and carry-forward basis](../reviews/2026-12-14-401-header-mirror-adr.md#whole-change-reads-and-carry-forward)
give the complete pins, files and scope. Gemini Neon high passed the
security delta `8ca77362..ec19c429` with zero findings, including
the bar on self-approval in point 3.

| Finding | Origin and kind | Disposition |
|---|---|---|
| GL1, GLM minor. The whole-change reads lacked recorded verdicts and coverage. | origin: introduced by ADR fix round 2<br>kind: other | Round 3 recorded their pins and read lists. GLM verified them. |
| GL2, GLM minor. Security evidence predated the self-approval sentence. | origin: introduced by ADR fix round 1<br>kind: other | The Gemini security delta passed with the sentence in scope. GLM verified the coverage. |
| Strongest DS1, DeepSeek minor. Round-2 scoped verification was missing. | origin: introduced by ADR fix round 2<br>kind: other | Round 3 recorded it as pending. The later correct-pin run and its FAIL are in the review record. |
| Strongest DS2, DeepSeek minor. Old-rule source text lacked annotations. | origin: pre-existing<br>kind: consistency between parts | Round 3 added four pointers. Round 4 corrected their wording and issue syntax, as recorded in the sweep. |

The owner approved one record-only round at 08:57 PST on 2026-12-14.
Round 3 started before round-2 scoped verification finished. The
controller first ran the round-2 scope as part of the DeepSeek max
run at `d5c44aab`. Max matched round 3's Strongest finding seat.
Round 2 required high, and the controller later reran that scope
at high. The max DeepSeek run failed with two new majors and one
minor. GLM max passed with one new minor.

### Fix round 4 and redesign

| Finding | Origin and kind | Disposition |
|---|---|---|
| Round 3 DS1, DeepSeek major. The verification order departed from step 7. | origin: introduced by ADR fix round 3<br>kind: other | The record states the order and pin departures and the high-rerun FAIL. Round 2 did not close. |
| Round 3 DS2, DeepSeek major. After the main merge, the whole-change reads lacked refreshed pins and carry-forward evidence. | origin: introduced by fix round 3<br>kind: other | The record gives the merged-tree comparison and the fresh whole-change reads below give the refreshed pins. |
| Round 3 DS3, DeepSeek minor. Current source citations shifted. | origin: introduced by ADR fix round 3<br>kind: other | Round 4 corrected the current references and pinned historical spans. Both seats verified the citations. |
| Round 3 GLM1, GLM minor. Four source annotations implied supersession had taken effect. | origin: introduced by ADR fix round 3<br>kind: consistency between parts | The four comments say “proposed ADR 0011.” Both seats verified them. |
| Round 3 C1, controller minor. Four annotations used a bare issue number. | origin: introduced by ADR fix round 3<br>kind: other | The same comments use `TODO(#402)`. Both seats verified them. |

The controller recommended round 4 even though DeepSeek's major count
rose from zero at the Strongest whole-change read to two at the
combined scoped run. That recommendation departed from step 7's
falling-counts condition. The owner approved round 4 at 09:53 PST.
The owner's GitHub time window led the controller to verify the
uncommitted patch at `d5c44aab`, using SHA-256 prefix
`b45d02e1b149bc77` in place of a commit pin.

DeepSeek max failed round 4 with DS2 partly fixed, one new major and
two new minors. GLM max failed with DS1 and DS2 open and zero new
findings. Both verified DS3, GLM1 and C1. The review record gives
the distinct DS1 results, the high rerun and the limits of the
interim pins.

| Finding | Origin and kind | Disposition |
|---|---|---|
| Round 4 DeepSeek major. The round-4 recommendation ignored rising majors. | origin: introduced by ADR fix round 4<br>kind: other | The record states the count and departure. The owner parked the patch rounds at 10:50 PST and directed a redesign of the record with a new fix-round count. |
| Round 4 DeepSeek minor. The record lacked evidence of the controller's prior convergence check. | origin: introduced by ADR fix round 4<br>kind: other | The rewrite records the count evidence and the missing contemporaneous check. |
| Round 4 DeepSeek minor. The ADR said the pins were refreshed while giving only the base. | origin: introduced by ADR fix round 4<br>kind: other | The refreshed pins are base `10f3901a`, the head that carries this entry, and its tree. |

The carry-forward basis is the main merge at `9cdaf419`, with one
inherited review-index row in the proposal comparison, followed by
changes to the review record, this Review section and four Rust
comments. The merged-tree contract re-check and unchanged substantive
decision support carrying forward the prior reads at their recorded
pins.

### Fresh whole-change reads and fix round 1

Both Strongest seats read all seven changed files at target base
`10f3901a`, head `d5c44aab` plus the uncommitted record rewrite, and
candidate squash tree `bbc4ea6ed1452c63ca9b55bbe8b9e2c3fc5f4ee8`.
The [review record](../reviews/2026-12-14-401-header-mirror-adr.md#fresh-whole-change-reads-and-fix-round-1)
lists the files.

| Seat | Verdict |
|---|---|
| `glm:glm-5.4`, max | PASS, three minors (G1–G3)<br>uncalibrated on IronAFS |
| `deepseek:deepseek-flash`, max | PASS, four minors (D1–D4)<br>uncalibrated on IronAFS |

| Finding | Origin and kind | Disposition |
|---|---|---|
| G1, GLM minor. The record omitted the §3a consistency-pass evidence. | origin: pre-existing<br>kind: contract | The [consistency pass](../reviews/2026-12-14-401-header-mirror-adr.md#consistency-pass) gives the reuse-report results and both non-author seats' coverage. |
| G2, GLM minor. Both OS checks were pinned to the clean drafting replay. | origin: pre-existing<br>kind: other | Both commands were rerun at the final candidate. The earlier replay retains its pin. |
| G3, GLM minor. The merged-tree re-check omitted a refreshed supersession sweep. | origin: introduced by the record rewrite<br>kind: other | The [merged-tree re-check](../reviews/2026-12-14-401-header-mirror-adr.md#whole-change-reads-and-carry-forward) records the repeated search and its results. |
| D1, DeepSeek minor. The round 3 DS2 origin combined a merge and a fix round. | origin: introduced by the record rewrite<br>kind: contract | Both records use `origin: introduced by fix round 3` and mention the main merge in the finding. |
| D2, DeepSeek minor. The reference to #282 for implementation and executed site proof pointed to the patch-protocol issue. | origin: pre-existing<br>kind: consistency between parts | Refuted. ADR 0010 at `6f3e7de3` assigns #282 checker integration with the first implementation and executable evidence after site acceptance. Main commit `34dfe0e8` carries #282 stage B, criterion 4 piece 1. |
| D3, DeepSeek and controller minor. The review footer used the wrong served model ID. | origin: introduced by the record rewrite<br>kind: other | The review footer names `codex:gpt-6.2-sol`. It was the only “Written by” line the rewrite added across the two files. |
| D4, DeepSeek minor. The review index omitted the later rounds and reads. | origin: pre-existing<br>kind: consistency between parts | The index now includes ADR change rounds 1–4, whole-change reads, the security delta and the record redesign. |
| G4, `glm:glm-5.4` max, minor. The consistency-pass pin preceded four Rust comment changes, so the paths in scope differed from the candidate. | origin: introduced by record fix round 1<br>kind: consistency between parts | The [consistency pass](../reviews/2026-12-14-401-header-mirror-adr.md#consistency-pass) pins commit `9843ab77`, whose verified tree includes the four comment wordings. The following commit edits only the record. |

Both seats completed scoped verification of record fix round 1 at
tree `5f3c4a88281be3228a540e6825ba6d9f04857cd7` in commit `9843ab77`.

| Seat | Date | Verdict |
|---|---|---|
| `glm:glm-5.4`, max | 2026-12-14 | PASS, G1–G3 fixed, one new minor (G4)<br>uncalibrated on IronAFS |
| `deepseek:deepseek-flash`, max | 2026-12-14 | PASS, D1, D3 and D4 fixed, D2 refutation sound, no new findings |

### Supersession sweep

The sweep at `b0ef67c1` searched tracked files for ADR 0005 by number
and filename, each superseded sentence and its key wording,
`code.headers`, `headers_for`, `approved_headers`, and claims about
Linux ABI headers, the sole or empty mirror, absent code and approved-only
rows. It included split-line and paragraph searches for paraphrases.
Each file in the first table was read in full. Decision point 1 quotes
the four superseded sentences.

| Old-rule file read in full | Hit and disposition |
|---|---|
| [ADR 0005](0005-ironafs-os.md) | Points 2 and 6.7 state the sole code mirror and empty fallback. Reciprocal annotations, status and index identify the proposal. The #187 and #180 review entries retain their historic pins. |
| `crates/xtask/src/os/inventory.rs` | The module, `Code.headers` and `header_problems` carry `TODO(#402)` pointers to proposed ADR 0011. The status and copy checks still enforce the current rule, including through `parse_row` and `row_problems`. #402 updates the rule and accompanying text. |
| `crates/xtask/src/os/inventory/tests.rs` | The empty-mirror test checks row 23 and the row 24 explicit empty list. Its `TODO(#402)` points to proposed ADR 0011. #402 updates the fallback controls and retains the `approved_extension_refuses_code` refusal. |
| [#159 ABI headers review](../reviews/2026-11-25-159-abi-headers.md) | The initial design states the absent-code empty mirror. The design and execution evidence stay at their original pins. |
| [#393 reader review](../reviews/2026-12-13-393-inventory-reader.md) | The row 23 mismatch plant and empty-mirror test document the earlier comparison. Their #393 pins identify the evidence. |

| Related hits | Disposition |
|---|---|
| [ADR index](README.md) | The 0005 and 0011 entries cross-reference the proposed scope. |
| [#118 OS review](../reviews/2026-11-21-m2a-57-os-part-a.md) and [#146 platform proof review](../reviews/2026-11-24-146-os-guards.md) | The omitted-header proof predates the mirror rule. Sheet 14's native and qualified absence evidence remains applicable at its pins. |
| [DF8a-1 brief review](../reviews/2026-12-03-276-df8a-1-issue-brief.md) and [#180 grammar review](../reviews/2026-12-06-180-check-os-closed-grammar.md) | The first records prior mirror approval at filing. The second records the existing clause grammar and site controls. |
| `crates/ironafs-os/sites.json` | All 24 live rows fit the proposal. Existing coded rows supply `code.headers`. |
| `crates/xtask/src/os/contract.rs` and `os/contract/tests.rs` | Target eligibility, row clauses and independent identity expectations retain their scope. |
| `crates/xtask/src/os.rs` and `os/self_test.rs` | Existing callers and plants enforce the shared inventory and target-specific coverage. #402 supplies staging controls. |
| `crates/xtask/src/abi.rs`, `abi/qualified.rs`, `abi/self_test/qualified.rs` and `abi/tests.rs` | Scan, assertions and the sheet 14 probe use checked target inputs from a complete code record. |
| `crates/xtask/tests/fixtures/reuse-report/` | Reader and ABI uses of `code.headers` are fixture inputs pinned at `a601196c` and `cd6591bf`. |
| CI workflows and the mixed-CI fixture | Existing target, library and proof jobs remain the applicable gates. The fixture stays at its pin. |
| ADRs 0004, 0007, 0008 and 0009, repository README, coding standards, specs and per-account research | These references govern OS boundaries, sources, bindings, site evidence, fuzz sites and the guard. |
| Other OS source, checker and fixture hits, prior review records and numeric-only matches | The related references concern operating-system bindings, operands, clause checks, allowances and platform proof. Prior reviews retain their pins. Numeric-only matches outside ADR references are unrelated to the mirror. |

| Actor | Mirror and absent-code rule | Implementation and proof rule |
|---|---|---|
| Maintainer's session | Check the independent copy against the accepted row number, ID, five cells and ordered list. Compare to the owner-approved merge as in point 3. Hold first use for #402. | Require owner acceptance before code. Check the complete implementation record and retain sheet evidence. |
| Contributors and agents | Supply the one status-selected copy and move it unchanged with the status and record. Change the approved headers through a separate Working amendment first. | Keep wholly approved rows free of code records and approved targets free of sites. Supply exact implemented-site and platform proof. |
| Bots and CI | The current shared reader derives the mirror from `code.headers` or `[]`. #402 adds the staged field, refuses invalid or competing copies and keeps independent copy checks on table failure. | Require the target, site, fuzz and ABI checks and reject invalid inventory before C generation. Review supplies the prior acceptance and snapshot evidence. |

### Acceptance and landing evidence

The clean drafting replay at `b0ef67c1` passed both named inventory
tests and `check-os`, matched 24 inventory rows, and caught 204
self-test plants with three accepted forms. The two planted row 23
runs returned the diagnostics in Context. #402 supplies checker
enforcement and target execution evidence for the staged form.

At commit `9843ab77`'s verified tree,
`cargo --locked xtask check-os` and `cargo --locked xtask check-os --self-test`
both exited 0 on macOS arm64. The first matched 24 rows and 62 sites in
100 files and reported the 12 pinned clause gaps. The self-test passed
the crate's own files and three accepted forms and caught 204 plants.

The fresh whole-change reads and scoped verification above record the
required-seat verdicts under workflow §3 step 8. The review record gives
the consistency-pass evidence under §3a. Owner acceptance applies to the
exact reviewed candidate. At acceptance, date this ADR and ADR 0005's
partial-supersession entry alongside ADR 0008, update both index
entries, check the ADR number, record the merge commit and verify
tree equality with the reviewed candidate. ADR acceptance and
landing remain pending.
