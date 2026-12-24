<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Per-source configuration validators

Class S review of #436 on `9244f59f..4742597c`, the implementation
candidate for PR #440. The [configuration schema](../specs/config-schema.md)
and [syntax specification](../specs/config-syntax.md) govern the change.
The [amendment review](2026-12-15-m2a-93-schema-amendment.md) records the
pre-code review of design-b v4.

## What changed

Both validators use the strict syntax parser and the same 29-row
catalogue. They parse each source before schema validation and walk
explicit headers and assignments in definition order. Local validation
accepts the main outcome and a bounded ordered drop-in prefix. Policy
validation projects one source with explicit key presence and keeps raw
envelope values behind a crate-private borrow of the successful projection.
The validators preserve canonical cell identity and origins, scoped refusal
rules, and bounded, value-free diagnostic evidence. Complete policy delivery,
composition, history and application remain subsequent parts of #93.

## Pickup and merged-tree re-check

INSPECTED at `2f0db251`. The pickup confirmed the #93(a) parser and cell
constructor, the #53 purity ruling, ADR 0004 C4, O50, O17–O19, N8 and N27,
syntax §§5.2, 5.4, 5.7 and 7, schema §§5–10, and the amendment review
record. [Core ADR](../adr/0004-architecture-1-core.md#c4-crates-and-their-dependency-rules) · [Operations ADR](../adr/0004-architecture-3-operations.md) · [Negotiation ADR](../adr/0004-architecture-4-negotiation.md)

**Departure from workflow §3 step 8 — late merged-tree re-check.**
Merge `18519c59` brought in #435 at `9244f59f` before the first
review. Every seat reviewed the merged tree. The controller missed
the required re-check before that round, and the implementer completed
it afterward at the same reviewed head, `648aceef`. The listed
configuration contract and review files were byte-identical to the
pickup versions. The upstream delta covered ten fuzz tooling, spec,
registry and review files. The re-check confirmed D9, §5.5 point 5,
E44, the registry header and shared suffix parser, and both #436
registrations. Testing §10.6 still describes the landed #435 checks
as future work. That status correction is tracked separately as
class E. [Workflow](../workflow.md) · [Testing specification](../specs/testing.md) · [#435 review](2026-12-15-435-fuzz-malloc-limit.md)

The landed wording after the design freeze names the per-source report
and delivery report caps, restricts directive-conflict evidence to source
and token sites, and applies §8.6 redaction to reports as well as
diagnostics. This implementation uses the named 64-path per-source
limit, projects value-free causes at construction, and supplies the raw
envelope fields and sites for the part (c) directive decision. The B6
and B7 presentation examples remain open. Interface validation uses
B8's provisional rule. [Schema specification](../specs/config-schema.md#59-diagnostics) · [Amendment review](2026-12-15-m2a-93-schema-amendment.md)

## Authorship and review seats

`codex:gpt-6.3-astra` wrote design-b v4. `codex:gpt-6.2-sol`
wrote the brief, the implementation and code fix round 1 (`4742597c`)
through the Codex CLI at high effort, as well as the temporary probe
patches and the initial review record (`bdc98f97`). OpenAI is the sole
author family of the change. `gemini:gemini-4-neon-high` wrote this
record update; drafting a review record alone does not count as writing
the change, so the Gemini security and consistency seats stand
([workflow §2](../workflow.md#seats-by-class)). The controller,
`claude-code:claude-opus-5-5`, applied the probe patches and the
mechanical verdict-list and cut-table replacements, and corrected the
J1–J4 origin labels and added the approval date. It also wrote the
"Whole-change read" section and the routing note below. It contributed no
other retained tracked text. The seats were reserved before dispatch.
ADR 0004 N27 required the second code family because the per-cell
protocol identifier affects wire selection and cache identity. The
consistency writer and verifier held separate non-author seats.

**Departure from workflow §2 model routing.** By the owner's routing
decision of 2026-12-11, not yet in `docs/workflow.md`, Codex
implementation ran on `gpt-6.2-sol` at high effort instead of
`gpt-6.3-astra` at `xhigh`, and the first code reviewer ran on
`glm-5.4` instead of the `glm-5.3` pin. The `glm-5.4` verdict is
uncalibrated on IronAFS. The wording change to the workflow follows
separately. [Workflow §2](../workflow.md)

| Round 1 seat and served model | Effort | Scope | Verdict | Quota headroom |
|---|---|---|---|---|
| First code reviewer, `glm:glm-5.4` | high | `9244f59f..648aceef`, review mode, tracked-only clone, 62 turns, GATE OK | PASS, one minor (uncalibrated on IronAFS) | not reported |
| Second code family, `deepseek:deepseek-flash` | max | Same range, research mode, tracked-only clone, 58 turns, off-peak, GATE OK | PASS, zero code findings and one minor acceptance-evidence finding (uncalibrated on IronAFS) | not reported |
| Security, `gemini:gemini-4-neon-high` | high | Same range, security review with repository read access at `648aceef`, 32 tool calls, dispatch check echoed | PASS, zero findings (uncalibrated on IronAFS) | not reported |

| Finding or referred question | Origin and kind | Disposition and evidence |
|---|---|---|
| GLM minor. Header-derived refusals point to the opening bracket, with finer segment sites available for some cases. | `origin: pre-existing`, `kind: contract` | Deferred under B6 in #93 pending review of the exact diagnostic token sites in the examples. See `crates/ironafs-config/src/schema/reader.rs:353–420` and the [amendment review](2026-12-15-m2a-93-schema-amendment.md). |
| DeepSeek minor. Criterion 8's allocation audit and its independent review were missing from the draft record. | `origin: pre-existing`, `kind: other` | Fixed in this record. The resumed second-family review confirmed all 23 audit rows, recorded below. |
| GLM referral. A retired key used as a table header receives an unknown-table record. | `origin: pre-existing`, `kind: contract` | DeepSeek ruled **NOT A DEFECT**. Schema §4 excludes retired paths from known keys, §5.5 point 2 applies the wrong-kind rule to known value keys, and §5.9 point 3 lists retired keys and unknown table roots separately. See `docs/specs/config-schema.md:203–208,709–716,823–827,1042–1044`. The test-only retired assignment and its replacement are covered at `crates/ironafs-config/src/schema/tests.rs:381–405`. [Schema §4](../specs/config-schema.md#4-terms) · [Schema §5.5 and §5.9](../specs/config-schema.md#55-validating-one-source) |
| GLM referral. The defensive source-count refusal can use the fallback label `ironafs.d`. | `origin: pre-existing`, `kind: contract` | DeepSeek ruled **NOT A DEFECT**. Design-b v4 and A5 fix the label for defensive overflow when the caller supplies no directory identity. The usual `DirectoryFailure::TooMany` carries the caller's name under `docs/specs/config-schema.md:246–257,845–861`. See the A5 ruling at `docs/reviews/2026-12-15-m2a-93-schema-amendment.md:141–146`, `crates/ironafs-config/src/schema/reader.rs:43–56` and `crates/ironafs-config/tests/it/schema.rs:363–381`. [Amendment review, B1 and A5](2026-12-15-m2a-93-schema-amendment.md#round-1-and-fix-round-1) · [Schema §5.8](../specs/config-schema.md#58-interfaces-for-parts-c-to-f) |

The controller closed the other six GLM uncertainties. B6 covers site
precision. The known-key query excludes envelope paths, including
`policy.required`, under schema §5.8 point 2. Suggestions visit
same-table candidates first and select the closest three overall, using
§5.2 order to break ties. B7 defers rendering details. The independent
test execution, allocation audit and registry evidence below address the
three execution and evidence questions. The round required no code fixes.
[Schema §5.8 and §5.9](../specs/config-schema.md#58-interfaces-for-parts-c-to-f) · [Amendment review](2026-12-15-m2a-93-schema-amendment.md)

### First whole-change read and code fix round 1

Commit `bdc98f97` added the initial review record on top of `648aceef`
with no change to code, tests, seeds or registry rows. The first step 8
whole-change read (`deepseek:deepseek-flash`, read-only offline session)
pinned base `9244f59f`, head `bdc98f97`
(`bdc98f9772e657c3a9a76dc71a4a73f71619caf7`) and candidate squash tree
`002aacbf290f7299392b216ba27b17ab6324f6ab`. It read all 21 non-seed
changed files and structurally checked the four seed files, returning
**PASS** with two minor findings (`F1` and `F2`). Because code fix
round 1 changed the implementation at `4742597c` after that read, the
`bdc98f97` read is superseded for workflow §3 step 8 and a fresh
whole-change read is required at the final head. [Workflow](../workflow.md)

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| F1, minor. `known_table` (`crates/ironafs-config/src/schema/catalogue.rs:302–305` before fix) and `known_child_table` (`:324–334` before fix) did not exclude retired rows (`row.replacement.is_none()`), unlike `known_row`/`requirable`, suggestion ranking and the header value check. Latent under the landed 29-row catalogue because no row currently carries a replacement (`crates/ironafs-config/src/schema/tests.rs:233`). | `origin: pre-existing`, `kind: contract` | Fixed in code fix round 1 (`4742597c`). Added `row.replacement.is_none()` beside `row.allows(layer)` in `crates/ironafs-config/src/schema/catalogue.rs:302–306,325–336` while leaving `find_entry` unfiltered for retired assignments. Added `retired_rows_do_not_keep_tables_known` at `crates/ironafs-config/src/schema/tests.rs:407–475`. Verified **PASS** (**FIXED**, no regression) by `deepseek:deepseek-flash`. [Schema §4](../specs/config-schema.md#4-terms) · [Schema §5.7](../specs/config-schema.md#57-versions-of-the-schema) |
| F2, minor. The record's "Whole-change read" section still read "Pending: added before merge." | `origin: pre-existing`, `kind: other` | Fixed. The section below records the fresh read's pins, files and verdict. |

**Code fix round 1 (`4742597c`).** Before either production edit, the
exact-filter nextest run for
`schema::tests::retired_rows_do_not_keep_tables_known` compiled and
exited 100 at `crates/ironafs-config/src/schema/tests.rs:441`, observing
`(None, Some(ExpectedTable), None)` instead of
`(Some(UnknownTable), Some(UnknownKey), Some(UnknownTable))` on the
retired-only table catalogue (`&rows[..2]`, with live `home_cell` and
retired `old.key`). After adding `row.replacement.is_none()` to both
predicates, the test verified the three newly fixed cases (local `[old]`
refused as `UnknownTable`, local `old = 1` refused as `UnknownKey`,
policy `[old]` accepted with one ignored `UnknownTable` at `["old"]`)
and the live-sibling controls (`&rows` with `old.live`: local `old = 1`
refused as `ExpectedTable`, local `[old]\nkey = 1` refused as
`Retired { replacement: "old.live" }`, and policy `[old]\nkey = 1`
accepted with one ignored `Retired` at `["old", "key"]`). The green
package nextest run passed all 143 configuration tests (exit 0). The
implementer's reuse check against `bdc98f97` reported two changed
definitions, one added test, zero strong matches and three production
callers (`Walk::header` at `crates/ironafs-config/src/schema/reader.rs:373`,
`Walk::entry` at `:497` and `Walk::unknown_entry` at `:540`), all
behaving as expected under the regression test and package suite.

**Verification of F1.** `deepseek:deepseek-flash` returned **PASS**:
F1 is **FIXED**, all three newly fixed cases in
`retired_rows_do_not_keep_tables_known` fail without the fix, and none
of the three production callers regresses. Residual note: under a
retired-only table in policy, an assignment matching its retired row
(`[old]\nkey = 1`) would record both `UnknownTable` for the header and
`Retired` for the key because `Walk::entry` consults `find_entry` before
the table-known check (`crates/ironafs-config/src/schema/reader.rs:495–516`).
That edge is not observable under the current 29 live rows and is not
covered by the added test.

## Acceptance evidence, criteria 2–7

EXECUTED in the implementation worktree. Each of the 24 behavioural
tests below compiled with a targeted fault, failed at the intended
assertion or refusal with nextest exit 100, and passed after restoration
with exit 0. The privacy rows also had compiler-negative and positive
controls. The workspace doc-test run exited 0 with 88 passing examples.

| Criterion | Named cases and fault evidence |
|---|---|
| 2, one parser and catalogue | `catalogue_rows_match_contract` caught flipped restart metadata. `source_syntax_precedes_schema` caught a spurious size-refusal position. `source_walk_respects_definition_order` caught processing a later header before an earlier assignment. `source_names_share_storage` caught copying the source bytes per site. `each_live_row_checks_type_and_range`, `address_lists_compare_decoded_endpoints` and `interface_obeys_byte_bounds` caught miscategorising a wrong type, accepting duplicate decoded endpoints and accepting a 16-byte interface name. |
| 3, explicit successful presence | `presence_is_explicit_and_existential` lost the sole witness in the second file. `validation_never_inserts_defaults` caught a built-in setting in an empty layer. `sysname_is_known_without_a_witness` and `sysname_refuses_explicit_values_pending_rules` caught hiding the known row and accepting an explicit assignment prematurely. |
| 4, raw successful policy envelope | `envelope_is_raw_in_policy_and_unknown_locally` caught coercion of a decoded integer to a boolean. `failed_policy_hides_envelope` produced E0599, E0616 and E0624 when trying the absent public accessor, private raw field and crate-private borrow. The public successful projection and the in-crate raw borrow compiled and ran, and the named integration control passed. |
| 5, origins and atomic local outcomes | `configured_cells_use_one_constructor` caught bypassed alias detection. `local_duplicate_names_both_origins` caught losing duplicate precedence. `local_outcomes_are_bounded_and_atomic` caught scanning drop-in 65. `local_layer_cannot_be_forged` produced E0451 for private fields, E0308 for substituting a refusal, and E0061 for attaching bytes to a byte-less failure. The public absent-input example and the named integration control compiled and ran. |
| 6, scoped rule evidence | `policy_min_class_refuses_only_its_cell` and `local_min_class_refuses_only_its_cell` caught widening a rule to every cell. `local_failure_scans_all_parsed_security_values` and `failed_policy_exposes_only_rule_evidence_and_report` caught missing evidence after an earlier failure. |
| 7, diagnostics and redaction | `local_typo_suggestions_are_ordered` caught reversing catalogue ties. `retirement_retains_replacement_and_report_kind` caught an incorrect unknown-key category. `policy_unknowns_are_bounded_and_value_free` caught losing the omitted count. `diagnostics_retain_sites_and_redact_data` and `diagnostics_project_sentinel_causes_at_construction` caught a raw octet leaking through a public offset. The review inspected the nested error and report types and the construction-time projection. |

## Criterion 8

`valid_local_model_preserves_assignments` ran 256 cases with seed
43601 and detected loss of reserved assignments. The 4,096 cases of
`arbitrary_sources_are_deterministic` with seed 43602 caught an
implicit cell configured by an ignored policy subtree. Each target has
tracked `file-at-cap` and `file-over-cap` seeds of 262,144 and
262,145 bytes. `replay_local_file_cap_seeds` and
`replay_policy_source_file_cap_seeds` check the exact boundary,
including positionless file-size refusal, and each caught a fault that
hid the excess byte. All four tests had red exit 100 and green exit 0.
The stable cases and fuzz harnesses share the invariant checks.

### Input allocation audit

The implementer inspected the validators and reused parser. On resuming
the pinned review at max effort, `deepseek:deepseek-flash` returned
**PASS** with all 23 rows **CONFIRMED** and no missing input-reachable
allocation. The implementer measured the illustrative byte sizes on
Darwin Arm64 using the pinned nightly and `-Zprint-type-sizes` (exit 0).
The reviewer did not reproduce those figures. The count and length checks establish the bounds independently of that
layout. Quota headroom was not reported. The verdict is uncalibrated on
IronAFS.

Parser preflight checks the borrowed file at 262,144 bytes and each line
at 4,096 bytes before decoding. It borrows the input for UTF-8 validation.
The local reader visits up to one main and 64 drop-ins and holds one syntax
document at a time (`schema/reader.rs:41–60,82–86,184–201`). The policy
reader visits one file. Byte-less outcomes skip parsing. The table's paths are relative to `crates/ironafs-config/src/`.

| Site | What allocates | Bound before allocation and evidence |
|---|---|---|
| `syntax/document.rs:87–97` | Root entry in `paths` and root `Node` | Two fixed one-element vectors created only after the file preflight. A path vector header is 24 bytes and a `Node` is 48 bytes. Its children map and the empty document collections start without heap storage. |
| `syntax/parser.rs:276–291` | Temporary `Vec<Segment>` during a header | At most eight segments. At the bound, a ninth decodable segment gets `TooDeep` before decoding, while empty or invalid segments cannot reach push. A segment is 40 bytes, giving at most 320 bytes in the vector. Segment text has its own bound below. |
| `syntax/parser.rs:333–357` | A bare key's or header segment's `String` | The predicate admits only single-byte ASCII. Check length < 255 before every push. The byte vector's doubling may give a capacity of 256. |
| `syntax/parser.rs:337,370–372,469–506` | Decoded quoted key/segment or string `String` | Checked addition of each scalar's UTF-8 width before push. Limits are 255 bytes for keys and 1,024 bytes for values. Both permitted escapes produce a single byte. The long-lived clones below use logical string length; while building, the byte buffer can grow geometrically within 256 or 1,024 bytes respectively. |
| `syntax/parser.rs:402–429` | `Vec<Element>` and strings within its elements | Compare count with 256 before parsing each element or pushing. Each element holds a 40-byte record and optional bounded string allocation. The array's backing vector is at most 10,240 bytes. Parsing a key first calls `Builder::check_key` at `syntax/parser.rs:305–309`, which also checks available definition count before value decoding. |
| `syntax/document.rs:133–155,238–253` | Copied explicit header path, its strings, and the document `Vec<Table>` | Each header creates or promotes exactly one distinct explicit table. Prior creation passed `count`, and a second header for it refuses before cloning. At most eight string descriptors and eight strings of at most 255 bytes per clone. At most 4,096 table records of 40 bytes, or 163,840 vector bytes. |
| `syntax/document.rs:245–252,258–265` | Copied prefix vector and its string buffers for each new table | Checked increment and compare with 4,096 definitions before any copy. The borrowed parent has at most seven descriptors, and the new segment adds one. A cloned parent can grow on push, with room for at most 16 descriptors (384 bytes) on this layout. Each path segment copy is at most 255 bytes. Syntax §5.2 bounds decoded header text across these copies, explicit paths and child names by `(MAX_DEPTH + 2) × MAX_FILE_BYTES = 2,621,440` bytes per source. This bound sums the text across those copies. |
| `syntax/document.rs:245–252` | Outer `paths`, outer `nodes`, and parent child-map nodes for new tables | The same checked definition count bounds these pushes. Each vector has at most 4,097 live items including the root. Allow 8,192 slots at the next doubling: 196,608 bytes for path descriptors, 393,216 for nodes. Each B-tree child insertion allocates fixed-size nodes as needed (544-byte leaves and 640-byte internal nodes here), with one child entry per counted table or value across the builder and no separate allocation to size from a table segment. The segment's already-built string moves into the child key. |
| `syntax/document.rs:166–204,214–229` | Cloned key string, child-map nodes, and the document `Vec<Entry>` | The key was bounded to 255 decoded bytes. Redefinition and the definition cap are checked before decoding the value, and `count` checks again before the map insertion and push. A child map uses the fixed node sizes above. At most 4,096 entries of 96 bytes, or 393,216 vector bytes. The checked key and parsed value move into the entry. |
| `schema/reader.rs:54–56,61–64` | Fixed fallback directory label and boxed first local diagnostic | The fallback uses the 9 literal bytes `ironafs.d` only for defensive overflow without a directory label or an earlier refusal. The box contains one 192-byte `SchemaError`; any separately allocated path or suggestions are covered below. Neither size comes from a label or file. |
| `schema/reader.rs:215–225,294–319,336–343` | Diagnostic and ignored-record path descriptor vectors and strings | At most nine decoded segments per path (eight header segments and a possible appended key), at most 255 bytes per segment. At most 216 descriptor bytes and 2,295 copied text bytes for any path. The diagnostic path is copied only while selecting the first diagnostic. Ignored path copies occur only for the first 64 records. |
| `schema/catalogue/suggestion.rs:18–64,66–94` | Local suggestion ranking and returned string references | Fixed ranking capacity three, at most three returned static string references. Each ranked item occupies 32 bytes on the inspected layout and a static string reference 16. Compare only segments of at most 255 bytes. The 256-counter edit-distance row occupies 512 bytes on the stack, with checked costs. |
| `schema/reader.rs:336–350` | Named ignored-record vector | Compare against 64 before copying the path and pushing the 72-byte record. Up to 4,608 bytes of backing vector. The omitted count uses checked addition bounded by 4,096 definitions and carries no allocation. |
| `schema/reader.rs:398–406` | B-tree nodes for suppressed prefixes | Look up the borrowed decoded prefix first, then check 4,096 before inserting a new root. Fixed-size 192/288-byte leaf/internal nodes on this layout; the keys borrow the document's slices and require no text copy. |
| `schema/reader.rs:359–362,422–460`; `schema/value.rs:207–210`; `cell_name.rs:66–99` | Canonical name construction for headers, rule scans and the home-cell value | Trim at most one final dot, reject an empty body or one larger than 253 bytes, then reserve exactly that body length. Each label has at most 63 ASCII bytes and the normalized name never grows past the reserved body. Only an explicit configured header or recognized home-cell assignment invokes ordinary schema name checking. A protective rescan invokes the same constructor for an exact cell table. |
| `schema/reader.rs:453–455` | Per-file spelling-map nodes and canonical key copies | Check count < 4,096 before insertion, after constructor success. The map key copy is at most 253 bytes. Decoded spelling and site position are borrowed or inline. Leaf/internal nodes are 632/728 bytes on the measured layout. |
| `schema/reader.rs:463–482` | Later configuring-header vector, owned spelling, cell index nodes and canonical names, first-cell vector | A cell has at most one configuring header per source. Check fewer than 64 additional sites before making a spelling copy and pushing the 64-byte tuple. Up to 4,096 backing bytes per cell for the additional vector. First-cell count is checked against 4,096 P or 266,240 F before inserting the canonical key (up to 253 bytes) and the record with its own name and spelling (253 and 255 bytes). The index has 368/464-byte leaf/internal nodes. The vector of 112-byte records can reach 4,096 P or 524,288 F slots at doubling. |
| `schema/reader.rs:521–531` | Refusal rule vector and optional canonical name copy | Exact reserved string assignment, then count bounded by 4,096 P or 266,240 F before copying at most 253 name bytes and pushing a 72-byte record. Machine scope is inline. The next capacity is at most 4,096 P or 524,288 F records. |
| `schema/reader.rs:568–580` | Raw envelope vector and copied syntax value | The three strict syntax keys occur at most once, and the schema checks fewer than three fields before cloning or pushing. The envelope vector starts with room for up to four 96-byte records. Scalar string clones are at most 1,024 bytes. An array clone has up to 256 × 40 bytes of element records and individually bounded string payloads. |
| `schema/value.rs:92–119,176–195` | Typed address and endpoint vectors | Count checked before exact reservation: 3 bare addresses (17 bytes each), 8 DNS endpoints or 16 cell database endpoints (32 bytes each), for at most 51, 256 or 512 bytes. Each literal parses from the already bounded string, and equality checks preceding items without allocating. Decimal port arithmetic uses checked multiply and add. |
| `schema/value.rs:224–232,256–259` | Owned DNS interface and security string | Interface alphabet and byte count of 1–15 are checked before copying. Security text is copied only from a string whose decoded byte length was capped at 1,024 by syntax. A protective scan records only scope, key and site. |
| `schema/reader.rs:584–615` | Temporary setting identity and canonical name clones, F assignment map and settings vector | The optional identity copy is already canonical and at most 253 bytes. A duplicate is checked before validating its second value. Before map insertion and settings push, compare the settings count with its layer limit, 4,096 P or 266,240 F. Map nodes are fixed 896/992 bytes. The record's cell copy is at most 253 bytes, and its 128-byte record has at most 4,096 P or 524,288 F slots at doubling. The policy presence bitset is inline. |
| `schema.rs:28–40`; `schema/reader.rs:158–179,184–198,286–318,589–591`; `schema/diagnostic.rs:409–423,457–492` | Source identity and diagnostic rendering | The constructor takes an already shared `Arc<[u8]>` from the caller. Sites and related sites clone the handle, including syntax causes reduced to their category and site. There is no validator allocation sized from a source-name length. Source and path escaping write directly to the caller's formatter. The only validator-created label is the fixed overflow fallback above. |

### Registrations and hosted size probe

Both targets, `ironafs-config_local` and
`ironafs-config_policy_source`, declare `cap 262144` and
`malloc_limit_mb 4`. Each row gives the §5.2 conservative allowance for
the decoded header paths of its single varying source,
`(MAX_DEPTH + 2) × MAX_FILE_BYTES = 10 × 262,144 = 2,621,440` bytes.
The next power of two is 4,194,304 bytes, or 4 MiB. #435 replay
passes `-max_len=262145` and one `-malloc_limit_mb=4` per target.
[Registry](../../fuzz/decoders.tsv) · [Syntax §5.2](../specs/config-syntax.md#52-caps) · [#435 review](2026-12-15-435-fuzz-malloc-limit.md)

Evidence PR #441 ran the probe on a temporary branch from `648aceef`
and closed without merging. Matching the exact `file-over-cap` seed
contents selects a borrowed 4,194,305-byte slice of a static
newline-filled array in each harness. The array needs no heap allocation.
A makes a heap copy before the size check, kept observable with
`std::hint::black_box`. B passes the same slice through and checks the
positionless `FileTooLarge` refusal. Both revisions retain the limit.

| Probe revision and run | Hosted runners | Local target | Policy-source target |
|---|---|---|---|
| A, `920224b494b58d89a947e74232771f424029c828`, run `49749791661` | `ubuntu-24.04` x64 and `ubuntu-24.04-arm` | Failed on both, seed `a4b479fcfd147e2503156433bfe41b4a9abe07f6` | Failed on both, same seed digest |
| B, `bdd63278a81e51c5635324994486623ca749096c`, run `49751084373` | Same runners | Passed on both, 2 seeds ran clean each | Passed on both, 2 seeds ran clean each |

Replay reports the failing seed digest and withholds engine stderr.
The hosted comparison exercises the added allocation and the borrowed
control. The probe changes are confined to #441. The four tracked seeds
and stable replay tests are unchanged from `fe1813e6`. Scheduled replay
evidence remains pending under #75.

## Gates

| Command or gate | Exit | Evidence |
|---|---:|---|
| Configuration and workspace nextest runs | 0 each | 142 configuration tests passed. The implementation workspace run passed 2,315 tests, with one pre-existing child-process fixture skipped. |
| `cargo test --doc --workspace` | 0 | 88 passed, including the privacy rejections and positive controls. |
| Configuration and workspace Clippy, workspace and pinned-nightly fuzz formatting, pinned-nightly Clippy for both new targets | 0 each | No warnings or formatting changes required. |
| `cargo xtask check-pure`, `cargo xtask check-pure --self-test` | 0 each | Eight pure crates across six targets in dev and release. All 96 core/alloc-only combinations matched the matrix. The negative controls caught 42 planted violations. |
| Initial manifest and fuzz commands | 1 each | The sandbox blocked staging. The manifest found unstaged or untracked registrations and seeds. Fuzz built 11 sanitizer targets and replayed 65 seeds across nine existing targets, then gated the two new targets on tracked seeds. |
| Direct sanitizer replay for each added target | 0 each | Both exact cap and cap-plus-one seeds ran per target in the implementation worktree before staging. |
| `cargo --locked xtask check-fuzz-manifest`, `cargo --locked xtask fuzz --self-test` | 0 each | After staging and #435, the checker reconciled 11 targets and 69 seeds. Replay self-test passed clean controls and caught its planted failures. |
| `cargo xtask reuse-report --worktree HEAD`, `cargo xtask reuse-report --worktree 2f0db251` | 0 each | Matching author inventories. The implementation-time `--require 2f0db251 HEAD` exited 0 on an empty committed range and supplied no verdict coverage. The pinned independent pass below covers the full change. |
| `cargo --locked xtask check` | 0 | Controller run after a full clean on macOS Arm64 at `648aceef`. 2,316 tests passed and one pre-existing fixture was skipped. Advisory, ban, licence and source checks passed. |
| Fix round 1 red nextest run (`retired_rows_do_not_keep_tables_known`) | 100 | Exact-filter package run before the production edits failed at `crates/ironafs-config/src/schema/tests.rs:441` on the three newly fixed cases. |
| Fix round 1 package checks (`cargo nextest run -p ironafs-config`, `cargo clippy --all-targets -p ironafs-config`, `cargo fmt -p ironafs-config`, `cargo fmt --all --check`, `cargo xtask check-pure`, `git diff --check`) | 0 each | Reported at `4742597c`: 143 of 143 configuration tests passed (0 skipped), zero Clippy warnings, clean formatting and whitespace, and all 96 core/alloc-only pure-crate matrix combinations passed. |
| Fix round 1 reuse reports (`cargo xtask reuse-report --worktree HEAD`, `cargo xtask reuse-report --worktree 9244f59f`) | 0 each | Against `bdc98f97`: two changed definitions, one added test, zero strong matches and three caller rows (floor 40, cap 5). Against `9244f59f`: 212 added and four changed definitions, plus seven manual paths. |

## Consistency pass

Commit: 4742597cf12f5b3890d42179a11ba27ffc4e8412

- [new] crates/ironafs-config/src/schema.rs:30 - SourceName	struct	765..830 | No ranked candidate; the Arc<[u8]> source-label newtype is new with this change.
- [departure] crates/ironafs-config/src/schema.rs:35 impl(SourceName) new	fn	912..992 | One-line constructors are per-type (Reader/Registration/BorrowedBytes::new, envelope.rs:444, wait.rs:277, borrowed.rs:41); this one wraps its own shared label.
- [departure] crates/ironafs-config/src/schema.rs:41 impl(SourceName) as_bytes	fn	1069..1140 | Field borrow like Name::as_bytes (name.rs:69) and StoreName::as_str (store_path.rs:48); per-type newtype accessor.
- [new] crates/ironafs-config/src/schema.rs:47 impl(fmt,::,Display,for,SourceName) fmt	fn	1183..1316 | vs Display for LocalRefusal (crates/ironafs-config/src/schema.rs:396, 87), which forwards, DiskError and CellNameError (crates/ironafs-cache/src/disk.rs:234, crates/ironafs-config/src/cell_name.rs:196), which write prose per variant, CellName (cell_name.rs:112), which writes its canonical name, and SourceName's Debug (schema.rs:53), which forwards here: this one delegates to the new write_quoted (diagnostic.rs:457) so a non-UTF-8 label stays quoted and value-free.
- [departure] crates/ironafs-config/src/schema.rs:53 impl(fmt,::,Debug,for,SourceName) fmt	fn	1357..1472 | Delegates to this type's own Display via fmt::Display::fmt, whereas LocalRefusal's Display (crates/ironafs-config/src/schema.rs:396, 110) forwards to the wrapped SchemaError, TimingError's Display (crates/ironafs-test-support/src/timing.rs:22, 100) forwards Clock's Display and writes prose for ClockRegressed, and DiskError/CellName/CellNameError (crates/ironafs-cache/src/disk.rs:234, crates/ironafs-config/src/cell_name.rs:112,196, 80) format other types: Debug must print the same quoted label as Display (schema.rs:47) instead of dumping raw bytes, and a fmt impl cannot be shared across types.
- [new] crates/ironafs-config/src/schema.rs:60 - Read	struct	1543..1743 | vs the FUSE READ request parameters (crates/ironafs-fuse/src/request.rs:76), the clock fixture's Read (crates/ironafs-os/src/clock/tests/invariants.rs:16) and the peer Read result (crates/ironafs-os/src/peer.rs:119): this Read pairs a SourceName with the borrowed input bytes of one trusted source.
- [departure] crates/ironafs-config/src/schema.rs:68 impl(fmt,::,Debug,for,Read,<,'_,>) fmt	fn	1780..1980 | Same finish_non_exhaustive shape as Scenario's Debug (scenario.rs:92) and CryptoRng's (random.rs:143); per-type Debug, hiding the borrowed bytes.
- [new] crates/ironafs-config/src/schema.rs:78 - FileOutcome	enum	2051..2306 | No ranked candidate; the three-way per-file outcome is new with the caller-supplied inputs.
- [new] crates/ironafs-config/src/schema.rs:89 - DirectoryFailure	enum	2381..2658 | No ranked candidate; the directory's walk/trust/count failures are new.
- [new] crates/ironafs-config/src/schema.rs:100 - LocalOutcomes	struct	2719..3167 | No ranked candidate; the caller-ordered main/failure/drop-in inputs are new.
- [new] crates/ironafs-config/src/schema.rs:113 - Layer	enum	3213..3352 | No ranked candidate; the Local/Policy tag is new for diagnostics and queries.
- [new] crates/ironafs-config/src/schema.rs:122 - Site	struct	3390..3605 | vs the volume/scan/inventory/census Sites (model/types.rs:122, os/scan.rs:128, items.rs:25, census.rs:76): this one is a layer/source/position diagnostic identity.
- [new] crates/ironafs-config/src/schema.rs:133 - Origin	struct	3649..3843 | vs syslog Origin (syslog.rs:103) and sim Origin (model/cell.rs:48), message senders: this one is a key/value site pair.
- [new] crates/ironafs-config/src/schema.rs:142 - ConfiguredCell	struct	3919..4290 | No ranked candidate; a canonical cell's spellings and sites are new evidence.
- [new] crates/ironafs-config/src/schema.rs:155 - Setting	struct	4340..4608 | No ranked candidate; a typed value with its origin is new evidence.
- [departure] crates/ironafs-config/src/schema.rs:168 impl(Setting) path	fn	4696..4772 | One-line field borrow like Staged::path (crates/xtask/src/files.rs:127, 100, which returns the staged file's &Path); this returns Setting's stored &'static str schema path, and accessors are per-type.
- [new] crates/ironafs-config/src/schema.rs:175 - Protocol	enum	4818..4926 | No ranked candidate; the Afs3 tag is new with the catalogue.
- [new] crates/ironafs-config/src/schema.rs:182 - DnsScope	enum	4969..5124 | No ranked candidate; the Host/Servers tag is new with the catalogue.
- [new] crates/ironafs-config/src/schema.rs:191 - Families	enum	5182..5341 | No ranked candidate; the Dual/Ipv4/Ipv6 tag is new with the catalogue.
- [new] crates/ironafs-config/src/schema.rs:202 - SecurityKey	enum	5376..5765 | No ranked candidate; the reserved security keys are the new refusal vocabulary.
- [new] crates/ironafs-config/src/schema.rs:221 - SecurityText	struct	5823..5887 | No ranked candidate; the decoded reserved-security text is a new redaction boundary.
- [departure] crates/ironafs-config/src/schema.rs:226 impl(SecurityText) as_str	fn	5983..6051 | Borrows like StoreName::as_str and AppName::as_str (store_path.rs:48, syslog.rs:91); per-type accessor for the new security text.
- [new] crates/ironafs-config/src/schema.rs:232 impl(fmt,::,Debug,for,SecurityText) fmt	fn	6094..6263 | vs the non_exhaustive impls of Read/KnownValue/RawEnvelope (schema.rs:68,273,454) and CryptoRng (random.rs:143): this Debug must omit the reserved value.
- [new] crates/ironafs-config/src/schema.rs:241 - KnownValue	enum	6328..7339 | No ranked candidate; the typed setting/default vocabulary is new with the validators.
- [new] crates/ironafs-config/src/schema.rs:273 impl(fmt,::,Debug,for,KnownValue) fmt	fn	7378..7519 | vs the same-shape impls (schema.rs:232,68, random.rs:143, event.rs:219): none may print a KnownValue carrying reserved security text.
- [new] crates/ironafs-config/src/schema.rs:280 - Scope	enum	7560..7728 | No ranked candidate; the All/Cell rule scope is new with the refusal rules.
- [new] crates/ironafs-config/src/schema.rs:289 - Rule	struct	7795..8015 | No ranked candidate; key/scope/value-site is the new value-free rule evidence.
- [new] crates/ironafs-config/src/schema.rs:301 impl(Rule) covers	fn	8105..8267 | No ranked candidate; no existing item matches a rule scope against a canonical cell.
- [new] crates/ironafs-config/src/schema.rs:308 - RefusalRules	struct	8339..8406 | No ranked candidate; the ordered privately-constructed rule collection is new.
- [new] crates/ironafs-config/src/schema.rs:312 impl(RefusalRules) iter	fn	8467..8546 | vs ForgetBatch::iter (request.rs:147) and Object::get (manifest.rs:363), each visiting its own data: this one delegates to Vec::iter.
- [new] crates/ironafs-config/src/schema.rs:348 - LocalLayer	struct	9583..9725 | No ranked candidate; the successful local validation result is new with the module.
- [departure] crates/ironafs-config/src/schema.rs:357 impl(LocalLayer) settings	fn	9792..9875 | Same slice borrow as PolicyValues::settings (schema.rs:604) but of this layer's own Vec; per-type accessor.
- [departure] crates/ironafs-config/src/schema.rs:363 impl(LocalLayer) cells	fn	9937..10021 | Same slice borrow as PolicyValues::cells (schema.rs:610) but of this layer's own Vec; per-type accessor.
- [departure] crates/ironafs-config/src/schema.rs:369 impl(LocalLayer) rules	fn	10078..10158 | Same &RefusalRules borrow as the siblings (schema.rs:390,616); each owner returns its own field.
- [new] crates/ironafs-config/src/schema.rs:376 - LocalRefusal	struct	10244..10357 | No ranked candidate; the first failure plus retained parsed rules is new.
- [new] crates/ironafs-config/src/schema.rs:384 impl(LocalRefusal) first	fn	10448..10527 | vs Node::first (document.rs:57, returning a table's creation Position), Modules::first (resolve.rs:203, module resolution) and self_test's first (os/self_test.rs:1500): this returns the stored failure.
- [departure] crates/ironafs-config/src/schema.rs:390 impl(LocalRefusal) rules	fn	10604..10684 | Same &RefusalRules borrow as LocalLayer::rules/PolicyValues::rules (schema.rs:369,616); a refusal keeps the rules parsed before it.
- [departure] crates/ironafs-config/src/schema.rs:396 impl(fmt,::,Display,for,LocalRefusal) fmt	fn	10729..10852 | Forwards to the wrapped SchemaError's Display via fmt::Display::fmt, unlike SourceName's Debug (crates/ironafs-config/src/schema.rs:53, 110), which forwards to its own Display, TimingError's Display (crates/ironafs-test-support/src/timing.rs:22, 92), which forwards Clock and writes prose for ClockRegressed, SourceName's Display (schema.rs:47, 87), DiskError (crates/ironafs-cache/src/disk.rs:234, 80) and CellName (crates/ironafs-config/src/cell_name.rs:112, 80): a refusal must render exactly as its first cause, and a fmt impl cannot be shared across types.
- [new] crates/ironafs-config/src/schema.rs:402 impl(core,::,error,::,Error,for,LocalRefusal) source	fn	10903..11001 | vs clock/dump/fdpass/peer Error::source (clock.rs:133, dump.rs:76, fdpass.rs:109, peer.rs:101), which unwrap IO causes: this returns the wrapped SchemaError.
- [new] crates/ironafs-config/src/schema.rs:409 - EnvelopeKey	enum	11048..11266 | No ranked candidate; the three stable envelope fields are new with the delivery contract.
- [new] crates/ironafs-config/src/schema.rs:430 - RawEnvelope	struct	11635..11807 | No ranked candidate; envelope identity with a crate-private raw value is new evidence.
- [new] crates/ironafs-config/src/schema.rs:448 impl(RawEnvelope) raw	fn	11972..12198 | vs Entry::value (syntax.rs:117) and Writer::raw (envelope.rs:355), typed handoffs of other kinds: this borrow serves the future delivery validator.
- [new] crates/ironafs-config/src/schema.rs:454 impl(fmt,::,Debug,for,RawEnvelope) fmt	fn	12240..12492 | vs the non_exhaustive impls (schema.rs:232,273, random.rs:143, encode.rs:494): this Debug must omit the raw envelope value.
- [new] crates/ironafs-config/src/schema.rs:465 - IgnoredKind	enum	12573..12797 | No ranked candidate; UnknownKey/UnknownTable/Retired is the new ignored-path classification.
- [new] crates/ironafs-config/src/schema.rs:476 - Ignored	struct	12849..13100 | No ranked candidate; one path with its first site and classification is new evidence.
- [new] crates/ironafs-config/src/schema.rs:486 impl(fmt,::,Debug,for,Ignored) fmt	fn	13136..13424 | vs the Debug impls of SchemaError (diagnostic.rs:214), EventBuilder/FieldNames (event.rs:190,240), ReplyTo (reply.rs:410) and ServerText (field.rs:243): this one escapes the path via the new EscapedPath.
- [new] crates/ironafs-config/src/schema.rs:498 - Unknowns	struct	13488..13588 | No ranked candidate; the bounded named/omitted pair is new evidence.
- [new] crates/ironafs-config/src/schema.rs:506 impl(Unknowns) named	fn	13664..13741 | vs PrivateDir::named (harness.rs:378), Error::named (xdr/error.rs:129), roundtrip's named (roundtrip.rs:321) and Signals::named (score.rs:45): they build or derive; this returns its stored Vec.
- [new] crates/ironafs-config/src/schema.rs:512 impl(Unknowns) omitted	fn	13794..13869 | vs Validator::limit (reader.rs:139), Scripted's counters (random/tests.rs:63-71) and rendered_len (field.rs:211), which report other state: this returns the exact omitted count.
- [new] crates/ironafs-config/src/schema.rs:535 - PolicyKeys	struct	14500..14633 | No ranked candidate; the per-source policy result with value-free evidence is new.
- [new] crates/ironafs-config/src/schema.rs:542 - PolicyOutcome	enum	14635..14797 | No ranked candidate; the accepted/refused outcome keeps failure and parsed rules together.
- [departure] crates/ironafs-config/src/schema.rs:553 impl(PolicyKeys) source	fn	14852..14932 | Borrows the identity like SchemaError::source_name (diagnostic.rs:172, itself 126) but of this file's own field; per-type accessor.
- [new] crates/ironafs-config/src/schema.rs:559 impl(PolicyKeys) first_failure	fn	15003..15106 | No ranked candidate; first_failure derives from values().err() so both projections agree.
- [new] crates/ironafs-config/src/schema.rs:565 impl(PolicyKeys) unknowns	fn	15187..15269 | No ranked candidate; the ignored-path evidence accessor is new with PolicyKeys.
- [new] crates/ironafs-config/src/schema.rs:574 impl(PolicyKeys) values	fn	15440..15674 | No ranked candidate; the Result projection of the stored outcome is new.
- [new] crates/ironafs-config/src/schema.rs:583 impl(PolicyKeys) rules	fn	15730..15952 | vs the sibling rules accessors (schema.rs:369,390,616, all 80) and the fdpass/xtask rules helpers: this one derives the rules from either outcome arm.
- [new] crates/ironafs-config/src/schema.rs:593 - PolicyValues	struct	16034..16229 | No ranked candidate; the successful policy source's settings/presence/cells/rules/envelope are new.
- [departure] crates/ironafs-config/src/schema.rs:604 impl(PolicyValues) settings	fn	16306..16389 | Same slice borrow as LocalLayer::settings (schema.rs:357) but of this type's own Vec; per-type accessor.
- [departure] crates/ironafs-config/src/schema.rs:610 impl(PolicyValues) cells	fn	16441..16525 | Same slice borrow as LocalLayer::cells (schema.rs:363) but of this type's own Vec; per-type accessor.
- [departure] crates/ironafs-config/src/schema.rs:616 impl(PolicyValues) rules	fn	16582..16662 | Same &RefusalRules borrow as LocalLayer::rules/LocalRefusal::rules (schema.rs:369,390); per-type field accessor.
- [new] crates/ironafs-config/src/schema.rs:622 impl(PolicyValues) envelope	fn	16741..16828 | No ranked candidate; the RawEnvelope slice accessor is new with the envelope evidence.
- [new] crates/ironafs-config/src/schema.rs:633 - has_value	fn	17070..17265 | No ranked candidate; the existential presence query uses the new catalogue::presence_bit and stored bits.
- [new] crates/ironafs-config/src/schema/catalogue.rs:14 - SOURCES_MAX	const	385..426 | vs HOSTNAME_MAX/MAX_DEPTH/FIELD_NAME_MAX/INLINE_OPAQUE_MAX (syslog.rs:32, json.rs:12, journald.rs:34, limits.rs:17), other domains' caps: 64 bounds the drop-in count.
- [new] crates/ironafs-config/src/schema/catalogue.rs:15 - UNKNOWN_REPORTED_MAX	const	427..477 | vs SOURCES_MAX (crates/ironafs-config/src/schema/catalogue.rs:14), which caps local sources, and HOSTNAME_MAX (crates/ironafs-events/src/syslog.rs:32), MAX_DEPTH (crates/xtask/src/json.rs:12), FIELD_NAME_MAX (crates/ironafs-events/src/journald.rs:34) and INLINE_OPAQUE_MAX (crates/ironafs-xdr/src/limits.rs:17), which cap hostnames, nesting, names or sizes in other domains: 64 bounds the ignored paths reported from one policy file.
- [new] crates/ironafs-config/src/schema/catalogue.rs:16 - CACHE_MIN	const	478..523 | No ranked candidate; 64 MiB is the contract's minimum cache size.
- [new] crates/ironafs-config/src/schema/catalogue.rs:17 - CACHE_MAX	const	524..584 | No ranked candidate; the positive i64 cache ceiling is new with the schema's byte range.
- [new] crates/ironafs-config/src/schema/catalogue.rs:18 - INTERFACE_MAX	const	585..628 | No ranked candidate; 15 is the interface-name cap of the schema's provisional rule.
- [new] crates/ironafs-config/src/schema/catalogue.rs:21 - Endpoints	enum	630..742 | No ranked candidate; the Cell/CellDns/Discovery kinds tag which endpoint list a rule takes.
- [new] crates/ironafs-config/src/schema/catalogue.rs:28 - ValueRule	enum	744..1193 | No ranked candidate; the value-rule vocabulary (scalars, bounded lists, security, envelope forms) is new.
- [new] crates/ironafs-config/src/schema/catalogue.rs:54 - EnvelopeForm	enum	1195..1357 | No ranked candidate; version triple, bounded path list and exact mode are new forms.
- [new] crates/ironafs-config/src/schema/catalogue.rs:61 - DefaultValue	enum	1359..1486 | No ranked candidate; Absent/Setting/EmptyRequired classifies each row's default.
- [new] crates/ironafs-config/src/schema/catalogue.rs:67 - Row	struct	1488..1698 | vs the ADR-copy Row (xtask/os/inventory.rs:182), which holds clause columns: this Row is a catalogue record of path, rule, default, restart and replacement.
- [new] crates/ironafs-config/src/schema/catalogue.rs:76 impl(Row) table_and_key	fn	1715..1851 | No ranked candidate; splitting a dotted schema pattern into table and key is new with the catalogue.
- [new] crates/ironafs-config/src/schema/catalogue.rs:80 impl(Row) allows	fn	1857..1997 | vs FieldKind::allows (catalogue.rs:280) and Position::allows (members.rs:37), gates for other domains: this one keeps the policy-only envelope rows out of the local layer.
- [new] crates/ironafs-config/src/schema/catalogue.rs:84 impl(Row) requirable	fn	2003..2103 | vs zero_write/required/is_direct/was_cut/truncated (inventory.rs:109, catalogue.rs:334, event.rs:331, field.rs:206, fit.rs:44), which test other states: this one tests policy-requirement eligibility.
- [new] crates/ironafs-config/src/schema/catalogue.rs:92 - row	fn	2184..2379 | vs the TSV row parsers of the registry (crates/xtask/src/fuzz/registry.rs:287) and Rows::row (crates/xtask/src/reuse_report/require/rows.rs:42), and the os test fixture builder (crates/xtask/src/os/tests.rs:26), which builds an xtask Row from arguments: this const fn assembles a catalogue Row from its fields.
- [new] crates/ironafs-config/src/schema/catalogue.rs:102 - ROWS	static	2381..6268 | No ranked candidate; the 29-row catalogue is the new shared data of both validators and the metadata queries.
- [new] crates/ironafs-config/src/schema/catalogue.rs:255 - known_row	fn	6270..6403 | vs presence_bit (crates/ironafs-config/src/schema/catalogue.rs:339, 42), which turns a row index into a bit: this one finds a requirable row by exact path.
- [new] crates/ironafs-config/src/schema/catalogue.rs:261 - is_known	fn	6470..6557 | vs is_word/is_hook/is_timestamp/is_triple/is_cfg (trace.rs:295, archive.rs:567, definition.rs:919, os/gate.rs:77, census.rs:1155), character-set or tag checks: this one queries the catalogue.
- [new] crates/ironafs-config/src/schema/catalogue.rs:267 - is_restart	fn	6612..6722 | vs is_known (catalogue.rs:261), abi's unsigned (abi.rs:867) and the options boolean (wipe/options.rs:141): none returns per-path restart metadata.
- [new] crates/ironafs-config/src/schema/catalogue.rs:273 - default_value	fn	6782..6989 | No ranked candidate; the built-in default of a known setting is a new metadata query.
- [departure] crates/ironafs-config/src/schema/catalogue.rs:281 - table_prefix	fn	7065..7368 | Differs from table_exact (crates/ironafs-config/src/schema/catalogue.rs:308, 100), which adds the segment-count equality: prefix-only matching is necessary for wildcard patterns in known_table and known_child_table.
- [new] crates/ironafs-config/src/schema/catalogue.rs:290 - find_entry	fn	7370..7659 | vs scenario::find (scenario.rs:127) and VlDb::entry (model/vl.rs:57), which match one stored name: this one matches table-and-key over layer-allowed rows.
- [new] crates/ironafs-config/src/schema/catalogue.rs:302 - known_table	fn	7661..7878 | vs known_child_table (crates/ironafs-config/src/schema/catalogue.rs:325, 72), which tests the next segment under a parent: this one tests the whole concrete path as a table, and the fix adds replacement.is_none() beside allows so a replaced row no longer keeps its table known (envelope rows stay known in policy, unlike requirable's Layer::Local).
- [reuses] crates/ironafs-config/src/schema/catalogue.rs:308 - table_exact	fn	7880..8095 | Calls table_prefix (crates/ironafs-config/src/schema/catalogue.rs:281) once the pattern's nonempty segment count equals the path length.
- [new] crates/ironafs-config/src/schema/catalogue.rs:317 - security_path	fn	8097..8367 | No ranked candidate; mapping a reserved key and cell scoping to its schema path is new guidance for render_cell_refusal.
- [new] crates/ironafs-config/src/schema/catalogue.rs:325 - known_child_table	fn	8369..8849 | vs known_table (crates/ironafs-config/src/schema/catalogue.rs:302, 72), which tests the whole path as a table: this one tests whether the next segment under a parent names a child table, and the fix adds replacement.is_none() beside allows so replaced rows no longer name children.
- [new] crates/ironafs-config/src/schema/catalogue.rs:339 - presence_bit	fn	8922..9130 | vs known_row (catalogue.rs:255, 42), which finds the row by path: this one shifts its index into the presence bitset.
- [new] crates/ironafs-config/src/schema/catalogue/suggestion.rs:12 - DISTANCE_MAX	const	296..324 | vs MS_NOSUID/ENOENT/SOCK_DGRAM/GET (linux_mount/abi.rs:11, kernel.rs:27, udp6/abi.rs:75, scenario.rs:256), other protocols' values: 2 bounds a spelling distance.
- [new] crates/ironafs-config/src/schema/catalogue/suggestion.rs:13 - SUGGESTIONS_MAX	const	325..358 | vs FACILITY_DAEMON/GETATTR/SO_TYPE/PR_GET_DUMPABLE/ESRCH (syslog.rs:38, fuse.rs:18, abi.rs:58, abi.rs:34, kernel.rs:216), other domains' constants: 3 bounds the suggested paths.
- [new] crates/ironafs-config/src/schema/catalogue/suggestion.rs:15 - suggestions	fn	360..2322 | vs SchemaError::suggestions (diagnostic.rs:208, 40), an accessor of stored suggestions: this one ranks eligible live candidates by distance then catalogue order.
- [new] crates/ironafs-config/src/schema/catalogue/suggestion.rs:66 - distance	fn	2324..3360 | No ranked candidate; the bounded Levenshtein over Unicode scalars is new with the ranking.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:16 - SyntaxReason	enum	446..1740 | No ranked candidate; the value-free projection of SyntaxErrorKind's variants is new evidence.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:64 - CellReason	enum	1792..2293 | No ranked candidate; the value-free projection of CellNameError is new with the InvalidCell kind.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:88 - SchemaErrorKind	enum	2373..4158 | No ranked candidate; the schema refusal vocabulary around SyntaxReason and CellReason is new.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:145 - SchemaError	struct	4222..4619 | No ranked candidate; the refusal record with layer, source, position, related path and guidance is new.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:160 impl(SchemaError) kind	fn	4680..4761 | vs SyntaxError::kind (error.rs:50), FieldSpec::kind (catalogue.rs:317), Value::kind (field.rs:161) and the cmsghdr kind accessors: each returns its own type's tag, so this one is per-type.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:166 impl(SchemaError) layer	fn	4808..4879 | No ranked candidate; the layer accessor is new with the refusal record.
- [departure] crates/ironafs-config/src/schema/diagnostic.rs:172 impl(SchemaError) source_name	fn	4917..5002 | Borrows the identity like PolicyKeys::source (schema.rs:553, 126) but of this error's own SourceName field; accessors cannot be shared across the two types.
- [departure] crates/ironafs-config/src/schema/diagnostic.rs:178 impl(SchemaError) position	fn	5049..5137 | Same Option<Position> borrow as SyntaxError::position (error.rs:44) and Table::position/Cursor::position (syntax.rs:144, parser.rs:185); the accessor cannot be shared across error types.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:184 impl(SchemaError) related	fn	5206..5298 | No ranked candidate; the earlier-site accessor is new with the collision evidence.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:190 impl(SchemaError) path	fn	5355..5447 | vs Setting::path and Table::path (schema.rs:168, syntax.rs:138), the test path builder (syntax/tests.rs:79) and PrivateDir::path (harness.rs:397): none returns a stored Option<Vec<String>> of decoded segments.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:196 impl(SchemaError) expected	fn	5486..5570 | vs the sibling field accessors (schema.rs:168, diagnostic.rs:202) and FieldSpec/EventDef name/template (catalogue.rs:311,432,466), each returning its own field: this one returns the stored expectation prose.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:202 impl(SchemaError) hint	fn	5603..5679 | vs Setting::path (schema.rs:168), expected (diagnostic.rs:196), Feature::hint (error.rs:239), a per-variant table, and the catalogue names (catalogue.rs:311,432): per-type stored-field return.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:208 impl(SchemaError) suggestions	fn	5737..5831 | vs the ranking fn suggestions (suggestion.rs:15, 40), which computes them: this one returns the stored ranked slice.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:214 impl(fmt,::,Debug,for,SchemaError) fmt	fn	5873..6447 | vs the Debug impls of Ignored (schema.rs:486), EventBuilder/FieldNames (event.rs:190,240), ReplyTo (reply.rs:410) and ServerText (field.rs:243): this one must escape the path and omit value text.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:230 - EscapedPath	struct	6451..6510 | No ranked candidate; the Debug adapter exists to route a [String] path through render_path in Debug output.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:233 impl(fmt,::,Debug,for,EscapedPath,<,'_,>) fmt	fn	6554..6665 | vs the per-variant Display prose of DiskError (crates/ironafs-cache/src/disk.rs:234) and CellNameError (crates/ironafs-config/src/cell_name.rs:196), CellName's raw-name Display (cell_name.rs:112) and SourceName's quoted Display/Debug (crates/ironafs-config/src/schema.rs:47,53): this Debug delegates to the new render_path (diagnostic.rs:477) so path segments stay escaped.
- [departure] crates/ironafs-config/src/schema/diagnostic.rs:239 impl(fmt,::,Display,for,SchemaError) fmt	fn	6709..8083 | Adds the quoted source label, escaped path, related site and ranked suggestions to SyntaxError's position-first rendering (error.rs:56); SchemaError carries that evidence and a Display impl cannot be shared across error types.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:284 - syntax_error	fn	8131..12900 | vs Validator::source_failure (reader.rs:158, 40), which fabricates a whole-source failure: this one projects an existing SyntaxError by kind into the record.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:427 - feature_expectation	fn	12902..13665 | vs Feature::hint (error.rs:239) and the test-side specified_hint (syntax/tests.rs:997), both the corrective hint: this table adds the separate expectation column.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:442 - cell_kind	fn	13667..14583 | No ranked candidate; the CellNameError-to-InvalidCell projection keeps the refusal value-free except for the decoded offset.
- [departure] crates/ironafs-config/src/schema/diagnostic.rs:457 - write_quoted	fn	14585..15027 | Same escape classes as events' escape/push_escaped (crates/ironafs-events/src/field.rs:272,283: backslash+quote, 0x20..=0x7e, else hex), but that escaper is pub(crate) in ironafs-events and ironafs-config may depend on nothing but core and alloc, so the schema writer cannot call it; it also writes upper-case \xHH (lower-case hex is events' hex_digit, field.rs:290) because config diagnostics show byte values in the specs' upper-case form.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:477 - render_path	fn	15148..15564 | No ranked candidate; rendering decoded path segments, quoting any that are not bare, has no existing writer in the crate.
- [new] crates/ironafs-config/src/schema/diagnostic.rs:496 - render_cell_refusal	fn	15699..16207 | No ranked candidate; naming the security key by catalogue lookup without exposing the security value is new refusal prose.
- [new] crates/ironafs-config/src/schema/reader.rs:24 - LOCAL_DEFINITIONS_MAX	const	900..973 | No ranked candidate; (SOURCES_MAX + 1) x MAX_DEFINITIONS bounds the definitions the local layer collects from main plus its drop-in prefix.
- [new] crates/ironafs-config/src/schema/reader.rs:33 - validate_local	fn	1203..1334 | vs validate_policy_source (reader.rs:77, 46), which projects one read: this entry point walks the caller's ordered local outcomes through the shared Validator.
- [new] crates/ironafs-config/src/schema/reader.rs:37 - local_with_catalogue	fn	1336..2761 | vs policy_with_catalogue (reader.rs:81, 41), which scans one policy read: this one feeds main, the directory failure and the bounded drop-ins to the shared Validator.
- [new] crates/ironafs-config/src/schema/reader.rs:77 - validate_policy_source	fn	2818..2935 | vs validate_local (reader.rs:33, 46), the outcome walker: this entry point scans one trusted read and returns value-free keys.
- [new] crates/ironafs-config/src/schema/reader.rs:81 - policy_with_catalogue	fn	2937..3654 | vs local_with_catalogue (reader.rs:37, 41), which binds many outcomes to a layer: this one scans the single read into PolicyKeys.
- [new] crates/ironafs-config/src/schema/reader.rs:105 - Validator	struct	3656..4026 | No ranked candidate; the per-layer walker state (settings, presence, cells, indices, rules, envelope, unknowns) is new and shared by both entry points.
- [new] crates/ironafs-config/src/schema/reader.rs:120 impl(<,'a,>,Validator,<,'a,>) new	fn	4057..4565 | vs StorePath::new/InitReply::new/JournaldEncoder::new/SyslogEncoder::new/Node::new (store_path.rs:90, reply.rs:690, journald.rs:63, syslog.rs:157, document.rs:47), each building another type from its inputs: this one starts the walker empty per layer.
- [new] crates/ironafs-config/src/schema/reader.rs:139 impl(<,'a,>,Validator,<,'a,>) limit	fn	4571..4737 | vs Unknowns::omitted (schema.rs:512), Walk::limit (reader.rs:322) and Scripted's counters (random/tests.rs:63-71), which report or inject other state: this one returns the per-layer definition cap.
- [new] crates/ironafs-config/src/schema/reader.rs:146 impl(<,'a,>,Validator,<,'a,>) local_file	fn	4743..5164 | vs PackagePin::local_file (definition.rs:308, 40), which formats a .deb file name: this one dispatches a FileOutcome to scan or source_failure.
- [new] crates/ironafs-config/src/schema/reader.rs:158 impl(<,'a,>,Validator,<,'a,>) source_failure	fn	5170..6092 | vs syntax_error (diagnostic.rs:284, 40), which projects a SyntaxError: this one records an unreadable, untrusted or too-many whole-source failure once.
- [new] crates/ironafs-config/src/schema/reader.rs:184 impl(<,'a,>,Validator,<,'a,>) scan	fn	6098..6727 | vs the repository scanners (pure_source.rs:205, os/scan.rs:556, length.rs:67, mirrors.rs:31), which walk files or tokens: this one parses one source's bytes and hands the document to Walk.
- [new] crates/ironafs-config/src/schema/reader.rs:206 - Path	struct	6731..6818 | No ranked candidate; the borrowed parent/last view of a key's path is the walker's own.
- [new] crates/ironafs-config/src/schema/reader.rs:212 impl(<,'a,>,Path,<,'a,>) table	fn	6844..6981 | No ranked candidate; splitting a segment slice into parent and key is new with the walker.
- [new] crates/ironafs-config/src/schema/reader.rs:219 impl(<,'a,>,Path,<,'a,>) owned	fn	7130..7336 | vs the Owned impls of [T] and str (support.rs:407,415), which clone borrowed data: this one collects parent plus key into the owned Vec<String> of the error record.
- [new] crates/ironafs-config/src/schema/reader.rs:229 - Failure	struct	7340..7480 | vs the property-test Failure (property.rs:543), a panic record: this Failure is the walker's refusal payload of kind, position, related and guidance.
- [new] crates/ironafs-config/src/schema/reader.rs:237 impl(Failure) at	fn	7501..7750 | vs the constructors Fault::at, Violation::at, SyntaxError::at, the Position builder at (operand.rs:1130, trailers.rs:28, error.rs:27, syntax/tests.rs:49) and PrivateDir::at (harness.rs:386), each building its own record: this one starts a positioned schema failure.
- [new] crates/ironafs-config/src/schema/reader.rs:251 - Walk	struct	7754..7971 | vs the grammar Walk (os/grammar.rs:1409), a token walker: this Walk borrows the Validator while walking a parsed document's cells.
- [new] crates/ironafs-config/src/schema/reader.rs:260 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) document	fn	8005..8933 | vs Parser::document (parser.rs:225, 40), which parses text into a Document: this one merges a document's tables and entries into definition order.
- [new] crates/ironafs-config/src/schema/reader.rs:286 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) site	fn	8939..9118 | vs the site builders of File (items.rs:347, 46), the envelope Writer and Reader (envelope.rs:395,533) and the vl test (vl/tests.rs:15): this one stamps a Site with the walk's layer and source.
- [new] crates/ironafs-config/src/schema/reader.rs:294 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) fail	fn	9124..10109 | vs the fault injectors fail (stand_in.rs:56, sched.rs:584, clock.rs:253, files/tests.rs:83), which make calls fail: this one records the first SchemaError with its suggestions.
- [new] crates/ironafs-config/src/schema/reader.rs:322 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) limit	fn	10115..10491 | vs the new unknown_entry (reader.rs:538, 68), Validator::limit and xdr Error::limit (error.rs:136), a builder method: this one fails the walk with LimitExceeded when a bound is crossed.
- [new] crates/ironafs-config/src/schema/reader.rs:336 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) ignored	fn	10497..11117 | No ranked candidate; recording one bounded ignored path with its kind and the exact remainder is new with the policy walk.
- [new] crates/ironafs-config/src/schema/reader.rs:353 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) header	fn	11123..13519 | vs Parser::header (parser.rs:267, 42), which parses header tokens, and the new unknown_entry (reader.rs:538): this one interprets an already-parsed Table against the catalogue, classifying unknown prefixes once.
- [new] crates/ironafs-config/src/schema/reader.rs:422 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) configure_cell	fn	13525..15049 | vs Walk::entry (reader.rs:488, 40) and Parser::package (definition.rs:556), which route other inputs: this one canonicalises a cell header through CellName::new and guards aliases.
- [new] crates/ironafs-config/src/schema/reader.rs:463 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) retain_cell	fn	15055..16013 | No ranked candidate; adding or extending a ConfiguredCell with its first site under the per-source bound is new collector logic.
- [new] crates/ironafs-config/src/schema/reader.rs:488 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) entry	fn	16019..17863 | vs the new unknown_entry (reader.rs:538, 49), Modules::entry (resolve.rs:191), the yaml Parser's entry (yaml.rs:177), ReplyTo::entry (reply.rs:503) and bans' entry (bans.rs:444), each producing its own record: this one routes one key/value assignment through the catalogue.
- [new] crates/ironafs-config/src/schema/reader.rs:538 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) unknown_entry	fn	17869..18818 | vs the new Walk::limit, Walk::entry and Walk::header (reader.rs:322,488,353), which record bounds or route assignments: this one classifies an unknown key as an expected table, local refusal or ignored evidence.
- [new] crates/ironafs-config/src/schema/reader.rs:566 impl(<,'d,>,Walk,<,'_,,,'_,,,'d,>) record	fn	18824..21291 | vs the collectors State::record, LossCounters::record, stand_in's record and trace's record (state.rs:350, limit.rs:258, stand_in.rs:60, trace.rs:454), which store other things: this one type-checks the value and stores the Setting or RawEnvelope.
- [new] crates/ironafs-config/src/schema/tests.rs:20 - read	fn	670..809 | vs the integration read (crates/ironafs-config/tests/it/schema_invariants.rs:19, 68), which tests/it/schema.rs imports and the fuzz targets include via #[path], Targets::read (crates/xtask/src/metadata.rs:278, 42), the clock fixture read (crates/ironafs-os/src/clock/tests/invariants.rs:23, 40) and the Linux syscall readers (crates/ironafs-os/src/linux_clock.rs:58, crates/ironafs-os/src/linux_peercred.rs:129, both 40): those parse metadata, decode clock fixtures or call OS syscalls, whereas this unit fixture must build its own Read with a fixed byte label because src/ unit tests cannot reach tests/it modules.
- [new] crates/ironafs-config/src/schema/tests.rs:27 - outcomes	fn	811..993 | vs local_outcomes_are_bounded_and_atomic (tests/it/schema.rs:336, 47), which builds many outcomes by hand: this helper wraps one main file with empty directory and drop-ins.
- [new] crates/ironafs-config/src/schema/tests.rs:36 - EXPECTED_ROWS	const	995..5289 | No ranked candidate; the 29-row contract restatement lets the test catch drift in the landed catalogue.
- [new] crates/ironafs-config/src/schema/tests.rs:225 - catalogue_rows_match_contract	fn	5291..6547 | vs Node::scalar (yaml.rs:43, 40), a yaml projection: this test asserts the whole catalogue against the contract rows.
- [new] crates/ironafs-config/src/schema/tests.rs:265 - source_names_share_storage	fn	6549..7482 | vs refused_str (syntax/tests.rs:28, 45), which returns a refusal triple, and the presence test (tests/it/schema.rs:101, 40): this one asserts every site shares the source allocation.
- [new] crates/ironafs-config/src/schema/tests.rs:292 - envelope_is_raw_in_policy_and_unknown_locally	fn	7484..10450 | vs the policy twins failed_policy_hides_envelope/policy_unknowns (tests/it/schema.rs:793,821) and the retirement test (tests.rs:381, 45): this one holds raw syntax values in policy and refuses the table locally.
- [new] crates/ironafs-config/src/schema/tests.rs:381 - retirement_retains_replacement_and_report_kind	fn	10452..11406 | vs the presence/outcome tests (crates/ironafs-config/tests/it/schema.rs:101, 47 and 336, 46), envelope (crates/ironafs-config/src/schema/tests.rs:292, 45), local_typo (tests.rs:478, 40) and retired_rows_do_not_keep_tables_known (tests.rs:408, 40), which covers table-scoped retirement and table-knownness: this one pins a top-level retired key's replacement prose, empty settings, !has_value and sentinel redaction.
- [new] crates/ironafs-config/src/schema/tests.rs:408 - retired_rows_do_not_keep_tables_known	fn	11408..13648 | vs adr_rows_keep_leading_zeroes_and_literal_id_text (crates/xtask/src/os/inventory/tests.rs:1543, 50), which checks ADR row text, envelope_is_raw_in_policy_and_unknown_locally (crates/ironafs-config/src/schema/tests.rs:292, 40), which tests policy envelope handling and UnknownTable locally without retired rows, retirement_retains_replacement_and_report_kind (tests.rs:381, 40), which covers a top-level retired key without testing table-knownness, local_typo (tests.rs:478, 40) and source_walk (crates/ironafs-config/tests/it/schema.rs:57, 40): this test drives retired_only_table (&rows[..2], the [old] table's only row retired) through both entry points, asserting UnknownTable/UnknownKey locally and one UnknownTable ignored entry in policy, then adds live sibling old.live (&rows) to assert ExpectedTable for `old = 1` locally plus Retired for `key = 1` locally and in policy.
- [new] crates/ironafs-config/src/schema/tests.rs:478 - local_typo_suggestions_are_ordered	fn	13650..15030 | vs refused_str (crates/ironafs-config/src/syntax/tests.rs:28, 45) and the envelope/retirement/retired-rows tests (crates/ironafs-config/src/schema/tests.rs:292,381,408, all 40): none ranks suggestions; this one asserts distance-then-catalogue order and the key-length bound.
- [new] crates/ironafs-config/src/schema/tests.rs:522 - diagnostics_project_sentinel_causes_at_construction	fn	15032..16985 | vs the integration redaction test (tests/it/schema.rs:871, 46) and refused_str (45): this unit test pins syntax_error's and cell_kind's projections on differing sentinel causes.
- [new] crates/ironafs-config/src/schema/value.rs:14 - ValueFailure	struct	521..670 | No ranked candidate; the positioned value failure with a related position is new.
- [new] crates/ironafs-config/src/schema/value.rs:20 - string	fn	672..835 | vs the test builder string (syntax/tests.rs:67, 56), Source::string (source.rs:548), the xdr size helper and json/metadata string (json.rs:285, metadata.rs:487): this one extracts a Scalar::String slice.
- [new] crates/ironafs-config/src/schema/value.rs:28 - boolean	fn	837..1036 | vs the test builder boolean (syntax/tests.rs:75, 91) and the options boolean (wipe/options.rs:141): this one extracts a Value's bool or refuses WrongType.
- [new] crates/ironafs-config/src/schema/value.rs:36 - enum_value	fn	1038..1349 | vs the manifest/archive readers prepare/expected/violations/check_bins (archive.rs:910, install/tests.rs:57, fault.rs:98, fuzz/manifest.rs:713): this one matches a string against listed options.
- [new] crates/ironafs-config/src/schema/value.rs:45 - port	fn	1351..1833 | vs the udp test port (linux_udp6/tests/kernel.rs:26, 40), which reads a bound socket: this one parses a decimal u16 without a leading zero.
- [new] crates/ironafs-config/src/schema/value.rs:60 - endpoint	fn	1835..2767 | No ranked candidate; the literal IPv4/IPv6/bracketed address parser is new with the endpoint lists.
- [new] crates/ironafs-config/src/schema/value.rs:84 - address_list	fn	2769..4062 | No ranked candidate; the bounded duplicate-checked list parser is new with the endpoint and flat-list rules.
- [new] crates/ironafs-config/src/schema/value.rs:90 address_list failure	closure	2970..3067 | vs the inner closure (value.rs:103, 74), which stamps the element's own position: this outer one stamps the list-level position.
- [new] crates/ironafs-config/src/schema/value.rs:103 address_list failure	closure	3387..3511 | vs the outer closure (value.rs:90, 74): this inner one builds the ValueFailure at the element's own position.
- [new] crates/ironafs-config/src/schema/value.rs:126 impl(ValueRule) expectation	fn	4153..6516 | No ranked candidate; the per-rule expected/hint guidance table is new with the value checks.
- [new] crates/ironafs-config/src/schema/value.rs:177 impl(ValueRule) check	fn	6522..7547 | vs Build::check (self_test.rs:1069, 47), Property::check (property.rs:191, 44), the space check (35, 42), cargo_env check (202, 41) and the parser invariants check (tests/it/invariants.rs:56, 40): each checks its own contract.
- [new] crates/ironafs-config/src/schema/value.rs:204 impl(ValueRule) check_scalar	fn	7553..10213 | vs the test helpers integer/refused_str (syntax/tests.rs:71,28, 51/45), which build test values: this one type-checks one scalar against its rule.
- [new] crates/ironafs-config/src/syntax/error.rs:309 impl(Expected) description	fn	11588..12073 | vs the name accessors Stream::name, OsClock::name, How::name, Lint::word, Arch::debian (catalogue.rs:40, clock.rs:44, trace.rs:160, bans.rs:116, definition.rs:231): this table is the expectation wording extracted from Expected's Display so the schema projection reuses it.
- [reuses] crates/ironafs-config/src/syntax/error.rs:324 impl(fmt,::,Display,for,Expected) fmt	fn	12114..12234 | Calls Expected::description (crates/ironafs-config/src/syntax/error.rs:309), the table this change extracts, keeping Display and the schema projection on one wording.
- [extends] crates/ironafs-config/src/syntax/parser.rs:143 - is_bare	fn	4878..5006 | Widens existing parser::is_bare from fn to pub(crate) (re-exported at syntax.rs:18) with unchanged body so schema::value::check_scalar and diagnostic::render_path reuse it; vs is_token (parser.rs:150, 75), identifier_like (rust_source.rs:242, 70), is_bidi_control (parser.rs:135, 56) and allowed_in_text (invariants.rs:29, 40).
- [new] crates/ironafs-config/tests/it/schema.rs:16 - local	fn	526..773 | vs the invariants' local (schema_invariants.rs:26, 69), which places the input as a drop-in: this one validates the input as the single main file.
- [new] crates/ironafs-config/tests/it/schema.rs:25 - policy	fn	775..877 | No ranked candidate; the wrapper names the policy entry point used by the tests below.
- [new] crates/ironafs-config/tests/it/schema.rs:30 - source_syntax_precedes_schema	fn	879..1814 | vs source_walk (schema.rs:57, 48) and the policy cap-seed replay (seed_replay.rs:156, 48): this one asserts both readers suppress evidence after a syntax failure, plus the file-cap boundary.
- [new] crates/ironafs-config/tests/it/schema.rs:57 - source_walk_respects_definition_order	fn	1816..3163 | vs source_syntax (crates/ironafs-config/tests/it/schema.rs:30, 48), the envelope/retirement/retired-rows tests (crates/ironafs-config/src/schema/tests.rs:292,381,408, all 40) and configured_cells (tests/it/schema.rs:206, 40): this one exercises merged table/entry order and prefix suppression.
- [new] crates/ironafs-config/tests/it/schema.rs:101 - presence_is_explicit_and_existential	fn	3165..4420 | vs the retirement test (src/schema/tests.rs:381, 47), local_outcomes (schema.rs:336, 47) and the storage test (src/schema/tests.rs:265, 40): this one queries has_value across files.
- [new] crates/ironafs-config/tests/it/schema.rs:137 - validation_never_inserts_defaults	fn	4422..4948 | vs retirement_retains_replacement_and_report_kind (src/schema/tests.rs:381) and tests/it/schema.rs:101,206,336,436 (all 40): this one pins that defaults never become settings.
- [new] crates/ironafs-config/tests/it/schema.rs:152 - sysname_is_known_without_a_witness	fn	4950..5413 | No ranked candidate; this one pins sysname's catalogue metadata and that presence needs an explicit witness.
- [new] crates/ironafs-config/tests/it/schema.rs:166 - sysname_refuses_explicit_values_pending_rules	fn	5415..6863 | vs tests/it/schema.rs:30,336,518,586,821 (all 40): this one exercises sysname's pending-rules refusal and prose stability across both layers.
- [new] crates/ironafs-config/tests/it/schema.rs:206 - configured_cells_use_one_constructor	fn	6865..8768 | vs the envelope/retirement/retired-rows tests (crates/ironafs-config/src/schema/tests.rs:292,381,408) and source_walk/validation_never (crates/ironafs-config/tests/it/schema.rs:57,137, all 40): this one drives both entry points through CellName::new with boundary names and alias spellings.
- [new] crates/ironafs-config/tests/it/schema.rs:259 - local_duplicate_names_both_origins	fn	8770..11387 | vs the local helper (schema.rs:16, 53), assert_local_model (schema.rs:1061, 50) and the layer test (schema.rs:810, 48): this one exercises cross-file duplicates with both origins.
- [new] crates/ironafs-config/tests/it/schema.rs:336 - local_outcomes_are_bounded_and_atomic	fn	11389..14619 | vs assert_local_model (schema.rs:1061, 48), the outcomes helper (src/schema/tests.rs:27, 47) and the neighbouring tests: this one exercises the drop-in cap, directory failures and rule retention.
- [new] crates/ironafs-config/tests/it/schema.rs:433 - SCOPED	const	14621..14694 | No ranked candidate; the two-cell fixture is shared by the twin min_class tests instead of written twice.
- [new] crates/ironafs-config/tests/it/schema.rs:436 - policy_min_class_refuses_only_its_cell	fn	14696..15433 | vs its local twin (schema.rs:459, 88): the same shared SCOPED input, driving validate_policy_source and its scoped and machine-wide rules.
- [new] crates/ironafs-config/tests/it/schema.rs:459 - local_min_class_refuses_only_its_cell	fn	15435..16138 | vs its policy twin (schema.rs:436, 88): the same shared SCOPED fixture, driving validate_local and the local rule's scope.
- [new] crates/ironafs-config/tests/it/schema.rs:481 - local_failure_scans_all_parsed_security_values	fn	16140..17525 | vs assert_local_model (schema.rs:1061, 48) and the duplicate/outcome/layer tests (schema.rs:259,336,810, 46): this one asserts parsed drop-ins still contribute rules after a failure.
- [new] crates/ironafs-config/tests/it/schema.rs:518 - failed_policy_exposes_only_rule_evidence_and_report	fn	17527..18650 | vs hides_envelope (schema.rs:793, 53), the unit envelope test (src/schema/tests.rs:292, 50) and check_policy (schema_invariants.rs:118, 48): this one pins what a failed policy still exposes.
- [new] crates/ironafs-config/tests/it/schema.rs:549 - interface_obeys_byte_bounds	fn	18652..19750 | vs the bounds helpers (schema.rs:720,752, 50/48) and the neighbouring tests: this one covers the interface-name bounds on both readers.
- [new] crates/ironafs-config/tests/it/schema.rs:586 - address_lists_compare_decoded_endpoints	fn	19752..22226 | vs assert_address_list_bounds (tests/it/schema.rs:720), which checks list-length caps, the envelope/retirement unit tests (src/schema/tests.rs:292,381), sealed_bytes (crates/ironafs-xdr/tests/it/support.rs:84) and finding_lines (crates/xtask/src/lib.rs:94) in other suites: this one pins decoded SocketAddr equivalence, the invalid address/port forms and duplicate-element evidence.
- [new] crates/ironafs-config/tests/it/schema.rs:660 - each_live_row_checks_type_and_range	fn	22228..24234 | vs assert_cache_and_enum_bounds (schema.rs:752, 46) and the neighbouring tests: this one walks every live row's accepted/refused pair and delegates the bounds to the shared helpers.
- [new] crates/ironafs-config/tests/it/schema.rs:720 - assert_address_list_bounds	fn	24236..25357 | vs its sibling helper (schema.rs:752, 57), which covers cache and enums: this one walks each list's zero/cap/cap-plus-one through both readers.
- [new] crates/ironafs-config/tests/it/schema.rs:752 - assert_cache_and_enum_bounds	fn	25359..26761 | vs its sibling helper (schema.rs:720, 57), which covers list caps: this one covers the cache range edges and enum spellings.
- [new] crates/ironafs-config/tests/it/schema.rs:793 - failed_policy_hides_envelope	fn	26763..27363 | vs the unit envelope test (src/schema/tests.rs:292, 53) and exposes (schema.rs:518, 53): this one isolates the envelope on a refused source.
- [new] crates/ironafs-config/tests/it/schema.rs:810 - local_layer_cannot_be_forged	fn	27365..27747 | vs the duplicate/replay/outcome tests (schema.rs:259, seed_replay.rs:140, schema.rs:336, 48/48/47): this one pairs the compile-fail doctests with a value round-trip.
- [new] crates/ironafs-config/tests/it/schema.rs:821 - policy_unknowns_are_bounded_and_value_free	fn	27749..29842 | vs the unit envelope test (src/schema/tests.rs:292, 50), exposes (schema.rs:518, 50) and hides_envelope (schema.rs:793, 47): this one pins the 64/4096 bounds and path escaping.
- [new] crates/ironafs-config/tests/it/schema.rs:871 - diagnostics_retain_sites_and_redact_data	fn	29844..33097 | vs the unit projection test diagnostics_project_sentinel_causes_at_construction (crates/ironafs-config/src/schema/tests.rs:522, 46) and the source_syntax/source_walk/duplicate/address tests (crates/ironafs-config/tests/it/schema.rs:30,57,259,586, all 40): this one asserts site retention and redaction at the public boundary.
- [new] crates/ironafs-config/tests/it/schema.rs:950 - Model	struct	33099..33219 | vs the syntax Model (tests/it/syntax.rs:104) and the limit Model (events/tests/it/limit.rs:49), which model documents or rates: this one models a local configuration.
- [new] crates/ironafs-config/tests/it/schema.rs:956 - model	fn	33221..33684 | vs the syntax document generator (tests/it/syntax.rs:178, 55) and Reader::model (operand.rs:856, 40): this one draws the bounded local-config model.
- [new] crates/ironafs-config/tests/it/schema.rs:972 - valid_local_model_preserves_assignments	fn	33686..33888 | No ranked candidate; this property test runs the shared drawn model through validate_local.
- [new] crates/ironafs-config/tests/it/schema.rs:979 - RenderedModel	struct	33890..34121 | No ranked candidate; the rendered documents with expected cells/settings/rules are the oracle's expected side.
- [new] crates/ironafs-config/tests/it/schema.rs:987 - ExpectedSetting	type	34123..34239 | No ranked candidate; the alias names the compared setting fields.
- [new] crates/ironafs-config/tests/it/schema.rs:996 - render_model	fn	34241..36343 | vs replace_compiled (os/self_test.rs:60, 48), check_twice (os/tests.rs:13, 40), sweep_all (sweep/tests.rs:16, 40) and check_target (abi.rs:1870, 40): this one renders the drawn model into documents and expected evidence.
- [new] crates/ironafs-config/tests/it/schema.rs:1061 - assert_local_model	fn	36345..38732 | vs the local helper (schema.rs:16, 60) and the duplicate/outcome/failure tests (schema.rs:259,336,481): this oracle compares a whole rendered model's cells, settings and rules.
- [new] crates/ironafs-config/tests/it/schema.rs:1136 - arbitrary_sources_are_deterministic	fn	38734..40128 | vs policy_unknowns (schema.rs:821, 47) and the fixed-input source tests: this property test draws arbitrary bytes and fragments through the shared oracles.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:16 - LOCAL	const	500..542 | No ranked candidate; the drop-in label the shared invariant checks expect.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:17 - POLICY	const	543..585 | No ranked candidate; the policy label the shared invariant checks expect.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:19 - read	fn	587..735 | vs the unit read (src/schema/tests.rs:20, 68) and the token/file readers (operand.rs:2430, items.rs:138, fuzz_deny.rs:194, metadata.rs:278): this parameterised fixture is shared by the integration tests, the seed replay and both fuzz targets.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:26 - local	fn	737..1124 | vs the test local (tests/it/schema.rs:16, 69) and check_local (schema_invariants.rs:87, 66): this one places the varying input as a drop-in beside an empty main, covering the drop-in path.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:40 - site	fn	1126..1320 | vs source_proof::site (crates/xtask/src/os/source_proof.rs:141, 42), the production Walk::site (schema/reader.rs:286, 40) and the envelope/vl site builders (envelope.rs:395,533, vl/tests.rs:15, all 40): this oracle asserts the source label and position_within.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:46 - failure	fn	1322..2400 | vs the Verdict failure (property.rs:537, 49), which extracts error text, and the census self-test failure (census/self_test.rs:122, 42): this oracle bounds the refusal's category, position, path and suggestions.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:87 - check_local	fn	2533..3311 | vs schema_invariants::local (crates/ironafs-config/tests/it/schema_invariants.rs:26, 66, which this calls to build the drop-in outcomes) and check_policy (crates/ironafs-config/tests/it/schema_invariants.rs:118, 60): this shared oracle checks determinism, site bounds and rule retention for the local reader.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:118 - check_policy	fn	3440..5145 | vs check_local (schema_invariants.rs:87, 60), failed_policy_exposes (tests/it/schema.rs:518, 48) and the failure oracle (schema_invariants.rs:46, 40): this oracle bounds the policy evidence and is shared by property, replay and fuzz.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:165 - assignment_sites	fn	5147..5586 | No ranked candidate; the oracle asserts every setting and cell site lies in its source within MAX_DEFINITIONS.
- [new] crates/ironafs-config/tests/it/schema_invariants.rs:178 - rule_sites	fn	5588..5790 | No ranked candidate; the oracle asserts every rule site lies in its source and the count stays within MAX_DEFINITIONS.
- [reuses] crates/ironafs-config/tests/it/seed_replay.rs:36 - replay_file_cap_seed	fn	1114..1284 | Calls file_cap_seed (crates/ironafs-config/tests/it/seed_replay.rs:129), the shared byte-layout check extracted from this function's old inline asserts.
- [new] crates/ironafs-config/tests/it/seed_replay.rs:129 - file_cap_seed	fn	3393..3692 | No ranked candidate; the length and comment-layout assertions were extracted from replay_file_cap_seed so the three boundary-seed targets share one check.
- [new] crates/ironafs-config/tests/it/seed_replay.rs:140 - replay_local_file_cap_seeds	fn	3694..4295 | vs its policy twin (seed_replay.rs:156, 69): replays ironafs-config_local's boundary seeds through the shared file_cap_seed and check_local, asserting empty settings at cap and FileTooLarge without position over cap.
- [new] crates/ironafs-config/tests/it/seed_replay.rs:156 - replay_policy_source_file_cap_seeds	fn	4297..4946 | vs its local twin (seed_replay.rs:140, 69): replays ironafs-config_policy_source's boundary seeds through the shared file_cap_seed and check_policy, asserting empty settings at cap and FileTooLarge without position over cap.
- [extends] crates/ironafs-config/tests/it/syntax.rs:68 - fragments	fn	1410..1976 | Widens existing syntax::fragments from fn to pub(super) with unchanged body so tests/it/schema.rs:1149,1152 reuses it; vs cell_name::valid_input/label (cell_name.rs:30,16, 50/45) and the exhaustive golden helpers (exhaustive.rs:44,80, 46).

### Coverage, pins and manual comparisons

On the initial `9244f59f..648aceef` pin, writer `glm:glm-5.3` at high
effort in research mode took 61 turns plus resumed parts 2 and 3, and
verifier `gemini:gemini-4-neon-high` at high effort performed three
independently dispatched checks. That initial submission covered 215
identities (211 added, four changed) with 191 new, 21 departures and
three reuses and zero findings, converging at round 3 to 190 new, 20
departures, three reuses and two extensions. After code fix round 1
(`4742597c`), both seats ran on the new `9244f59f..4742597c` pin above:
`glm:glm-5.3` wrote the three new or updated lines (`known_table`,
`known_child_table` and `retired_rows_do_not_keep_tables_known`), five
moved definitions (`table_exact`, `security_path`, `presence_bit`,
`local_typo_suggestions_are_ordered` and
`diagnostics_project_sentinel_causes_at_construction`) kept their
previous reasons with updated spans, and `glm:glm-5.3` rewrote nine
lines in fix round 3; `gemini:gemini-4-neon-high` ran verification
rounds 4 and 5 on `4742597c`. The final count across the 216
identities is 191 new, 20 departures, three reuses and two extensions.
Both consistency seats are uncalibrated on IronAFS for this work.
Quota headroom was not reported for any round.

`cargo xtask reuse-report 9244f59f..4742597c` printed 212 added
and four changed identities (216 rows), seven manual paths and no
removed rows. The report floor was 40 and its cap was five ranked
candidates per identity. There were 21 rows with a top score of 100 or
more. The writer compared ranked candidates to their implementations and
checked neighbours and other plausible equivalents for rows with weak or
absent hits. The verifier read the pinned diff, code and candidate
blocks for all 215 initial reasons, including rows without hits, checked
the manual paths, and checked the regenerated report and changed and
affected rows at `4742597c`. The author also inspected the initial
worktree report's 34 strong comparisons and 269 candidate caller rows,
plus fix round 1's zero strong matches and three production caller rows
(`Walk::header`, `Walk::entry` and `Walk::unknown_entry`). The four
syntax callers still use the same bare predicate. Syntax diagnostics
retain the same expected-token prose, and the previous seed replays and
property generator retain their original cases.

Nonzero cut counts follow. The identifiers are relative to
`crates/ironafs-config/`, and line numbers identify each report row.

| File | Line and number of candidates cut |
|---|---|
| `src/schema.rs` | 35 (64), 41 (3), 47 (109), 53 (109), 68 (109), 168 (15), 226 (10), 232 (109), 273 (109), 312 (5), 369 (1), 390 (1), 396 (109), 402 (9), 454 (109), 486 (109), 512 (9), 553 (10), 583 (1), 616 (1) |
| `src/schema/catalogue.rs` | 14 (7), 15 (7), 84 (15), 261 (49) |
| `src/schema/catalogue/suggestion.rs` | 12 (1), 13 (2) |
| `src/schema/diagnostic.rs` | 160 (6), 190 (3), 196 (13), 202 (9), 214 (110), 233 (109), 239 (109) |
| `src/schema/reader.rs` | 120 (62), 139 (11), 237 (4), 286 (1), 488 (6), 566 (4) |
| `src/schema/tests.rs` | 20 (36), 292 (12), 381 (9), 408 (10) |
| `src/schema/value.rs` | 36 (1), 177 (24) |
| `src/syntax/error.rs` | 309 (18), 324 (109) |
| `tests/it/schema.rs` | 16 (2), 30 (7), 57 (8), 166 (2), 206 (9), 259 (14), 336 (14), 481 (8), 518 (7), 549 (3), 586 (16), 720 (3), 752 (1), 810 (5), 821 (4), 871 (4), 996 (24) |
| `tests/it/schema_invariants.rs` | 19 (36), 26 (1), 40 (1), 46 (6) |
| `tests/it/seed_replay.rs` | 140 (9), 156 (3) |

The manual comparisons covered all seven paths.

- `crates/ironafs-config/src/lib.rs:35,45–52` adds the schema module
  and re-exports its types and functions alongside the existing syntax
  and cell APIs. `src/syntax.rs:18` re-exports `parser::is_bare` for
  `schema/value.rs:228` and `schema/diagnostic.rs:482`. Both callers
  share the existing key alphabet.
- `crates/ironafs-config/tests/it/main.rs:16–17` wires the schema tests
  and their shared invariant module into the existing test binary.
- `fuzz/Cargo.toml:44–49,51–56` follows the existing syntax binary's
  test, doc and bench settings for both new targets.
  `fuzz/decoders.tsv:26–27,42–43` registers the decoder entry points,
  cap, allocation limit and budget reason for each target using the
  existing registry conventions and #435's suffix.
- Both `fuzz/fuzz_targets/ironafs-config_local.rs` and
  `fuzz/fuzz_targets/ironafs-config_policy_source.rs` import
  `tests/it/invariants.rs` and `tests/it/schema_invariants.rs` via
  the path attributes at lines 14–15 and 21–22. At line 25 they call
  their respective shared local and policy checks inside the fuzz
  closure at lines 24–26. The stable replay imports the same checks
  through the existing integration test module.

### Verification and convergence

| Verification round | Verdict | Major | Minor | Disposition |
|---|---|---:|---:|---|
| 1 | FAIL | 4 | 4 | F1–F8 sent to fix round 1 |
| 2 | FAIL | 4 | 5 | G1–G9 and the original F1–F8 sent to fix round 2 |
| 3 | PASS | 0 | 0 | All 17 entries verified fixed at `648aceef`. Zero open findings |
| 4 | FAIL | 2 | 2 | J1–J4 at `4742597c` sent to owner-approved fix round 3 |
| 5 | PASS | 0 | 0 | All nine updated lines verified at `4742597c`. Zero open findings |

Each verifier verdict is uncalibrated on IronAFS. All findings concern
the consistency record. Verification found no concealed
copy and required no code change.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| F1, major. `write_quoted` reason claimed only one in-tree escaper. | `origin: pre-existing`, `kind: consistency between parts` | Fixed. The actual comparison is to `escape` and `push_escaped` in `crates/ironafs-events/src/field.rs:272,283`. They share the byte classes and write lowercase hex to a different sink. Their crate-private implementation cannot be called from the dependency-free config crate. The row is a departure. |
| F2, major. `check_local` used the wrong candidate score and fixture location. | `origin: pre-existing`, `kind: consistency between parts` | Fixed against its own block. The shared `local` fixture scores 66 and `check_policy` scores 60. |
| F3, major. `LocalRefusal::fmt` omitted the top 110 comparison and included an unrelated formatter. | `origin: pre-existing`, `kind: consistency between parts` | Fixed. The row names `SourceName::Debug` and the others in its own block and explains the first-cause forwarding. |
| F4, major. Three reasons used candidates from other rows. | `origin: pre-existing`, `kind: consistency between parts` | Fixed by replacing the lists for the unit `read`, endpoint test and integration `site` helper with their own blocks. |
| F5, minor. Nine reasons misdescribed candidates or replay assertions. | `origin: pre-existing`, `kind: consistency between parts` | Fixed descriptions of formatting, request fields, paths, token positions, the inventory fixture and the two separate target seed directories and assertions. |
| F6, minor. Four reasons lacked specific comparison sites. | `origin: pre-existing`, `kind: consistency between parts` | Fixed by naming the candidates for the ignored-report bound and the three neighbouring tests. |
| F7, minor. Two visibility changes were classified as departures. | `origin: pre-existing`, `kind: consistency between parts` | Fixed to extensions for `is_bare` and `fragments` after comparing their callers and unchanged bodies. |
| F8, minor. Manual notes cited incorrect registry, manifest and harness ranges. | `origin: pre-existing`, `kind: consistency between parts` | Fixed in the notes using the registration rows, the two binary tables and the shared harness imports. |

In fix round 1 the controller sent an empty findings file by mistake.
The writer worked from row numbers and submitted updated reasons and
notes. The next verification found lingering errors and regressions.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| G1, major. The unit `read` reason still borrowed the integration fixture's candidates and misdescribed the seed replay import. | `origin: pre-existing` for the candidate mix-up, `origin: introduced by fix round 1` for the import description, `kind: consistency between parts` | Fixed with the unit row's own candidates and the actual integration module import. |
| G2, major. The `SourceName::Debug` reason dropped its 110 candidate and misdescribed byte retention. | `origin: introduced by fix round 1`, `kind: consistency between parts` | Fixed with the five candidates and the distinction between retained source bytes and their escaped rendering. |
| G3, major. The `LocalRefusal::fmt` reason still omitted its top candidate. | `origin: pre-existing`, `kind: consistency between parts` | Fixed against all five ranked formatters, including the 110 score. |
| G4, major. The `EscapedPath::Debug` reason grouped raw-name and forwarding formatters with per-variant prose. | `origin: introduced by fix round 1`, `kind: consistency between parts` | Fixed by separating the candidate behaviours and documenting delegation to `render_path`. |
| G5, minor. The `SourceName::Display` comparison still misdescribed `CellName` and omitted a candidate. | `origin: pre-existing`, `kind: consistency between parts` | Fixed with the canonical-name write and the `SourceName::Debug` candidate. |
| G6, minor. The catalogue fixture comparison still called an inventory test constructor a TSV reader. | `origin: pre-existing`, `kind: consistency between parts` | Fixed by identifying the test constructor separately from the two actual row parsers. |
| G7, minor. The escaper correction gave the wrong helper order and hex digit line. | `origin: introduced by fix round 1`, `kind: consistency between parts` | Fixed the references to `field.rs:272,283,290`. |
| G8, minor. Revised manual notes extended the re-export past the file end and cited the harness closure line for its call. | `origin: introduced by fix round 1`, `kind: consistency between parts` | Fixed the re-export at 45–52 and both calls at 25. The controller also narrowed the Cargo table ranges. |
| G9, minor. Three reasons overgeneralised the FUSE request, the source cap and candidates in the schema tests. | `origin: introduced by fix round 1`, `kind: consistency between parts` | Fixed with the READ parameters, the same-domain local source-count bound, and the tests' actual suite ownership. |

For fix round 2 the controller gave the writer both rounds' findings
and each affected row's candidate block. The writer corrected 21 rows
and the manual notes, and the controller corrected the Cargo table
references. Round 3 verified F1–F8 and G1–G9 against the full final set
at `648aceef`. It accepted the labels, comparison sites and reasons
with zero findings.

After code fix round 1 landed at `4742597c`, `glm:glm-5.3` wrote the
three new or updated lines (`known_table`, `known_child_table` and
`retired_rows_do_not_keep_tables_known`) and the five moved definitions
kept their previous reasons with updated spans. Verification round 4
(`gemini:gemini-4-neon-high`) returned **FAIL** with two major and two
minor findings (`J1`–`J4`), all in reason text. No label hid a copy and
no copy was missed.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| J1, major. `retired_rows_do_not_keep_tables_known` reason misdescribed `envelope_is_raw_in_policy_and_unknown_locally` as covering a retired key's replacement and report kind, and misstated which catalogue produced `ExpectedTable` and `Retired` versus `UnknownKey`. | `origin: introduced by code fix round 1`, `kind: consistency between parts` | Fixed in fix round 3 (verdict line 151). Separates `envelope_is_raw_in_policy_and_unknown_locally` (policy envelope handling and local `UnknownTable` without retired rows) from `retirement_retains_replacement_and_report_kind` (top-level retired key), and states that `retired_only_table` (`&rows[..2]`) asserts `UnknownTable`/`UnknownKey` locally and one ignored `UnknownTable` in policy while `&rows` (with live sibling `old.live`) asserts `ExpectedTable` for `old = 1` locally plus `Retired` for `key = 1` locally and in policy. |
| J2, major. `known_table` reason called the retired-row guard "the same `replacement.is_none()` requirable filter", conflating it with `Row::requirable()`. | `origin: introduced by code fix round 1`, `kind: consistency between parts` | Fixed in fix round 3 (verdict line 84). Records `replacement.is_none()` beside `allows` so `[policy]` envelope rows remain known in `Layer::Policy`, unlike `Row::requirable()`'s `Layer::Local` check. |
| J3, minor. Carried-over reason for moved `local_typo_suggestions_are_ordered` omitted its new fourth score-40 candidate `retired_rows_do_not_keep_tables_known` (`crates/ironafs-config/src/schema/tests.rs:408`). | `origin: introduced by code fix round 1`, `kind: consistency between parts` | Fixed in fix round 3 (verdict line 152). Adds `crates/ironafs-config/src/schema/tests.rs:408` to the cited score-40 candidates while keeping `[new]`. |
| J4, minor. Six unchanged-identity rows had stale candidate line citations or shifted top-five candidates after code fix round 1 (`known_row`, `table_prefix`, `retirement_retains_replacement_and_report_kind`, `source_walk_respects_definition_order`, `configured_cells_use_one_constructor`, `diagnostics_retain_sites_and_redact_data`). | `origin: introduced by code fix round 1`, `kind: consistency between parts` | Fixed in fix round 3 (verdict lines 78, 82, 150, 172, 177 and 193). Updated `presence_bit` (`339`), `table_exact` (`308`), `diagnostics_project_sentinel_causes_at_construction` (`522`) and the shifted top-five candidates incorporating `tests.rs:408` and `478` against each row's report block. |

On 2026-12-18 the owner approved fix round 3 as a third record-only fix
round scoped to `J1`–`J4` under workflow §3 step 7. `glm:glm-5.3` rewrote exactly
those nine verdict lines (`78, 82, 84, 150, 151, 152, 172, 177, 193`)
against each row's own report block for `9244f59f..4742597c`, and the
controller applied them mechanically with all identities and labels
unchanged. Verification round 5 (`gemini:gemini-4-neon-high`) returned
**PASS** with zero findings, confirming that the final list differs
from round 4's input only in those nine lines and that all identities
remain unchanged. Major counts fell from 4 to 0 at `648aceef` and from
2 to 0 at `4742597c`, with all findings confined to reason text and no
regressions in round 5. The consistency pass converged after three
record-only fix rounds (two at `648aceef` and one owner-approved round
scoped to `J1`–`J4` at `4742597c`), alongside one code fix round.

## Whole-change read

`deepseek:deepseek-flash` at max effort, research mode, in a fresh
session and a fresh tracked-only clone, off-peak, 101 turns, GATE OK.
Pins: target base `9244f59f900453c46ae14f67fef09b182f4e6196` (main),
pull request head `b9c5cfe946346254e8dd05708445371594650a98`, and
candidate squash tree `fd16432c09f510d77bfa016990168825531168e2`, the
head's tree. The seat confirmed both with `git rev-parse`. It read the
full substantive diff from the base, 21 non-seed files, including this
record, and checked the four seed sizes. It also read the configuration
schema and syntax specifications in full, and the parts of the workflow,
testing specification, coding standards, amendment review, syntax
module, fuzz registry and replay that the change relies on. Verdict:
**PASS**, no blocker or major, five minor findings. The seat is
uncalibrated on IronAFS.

| Finding | Origin and kind | Disposition and evidence |
|---|---|---|
| W1, minor. This section was still pending. | `origin: pre-existing`, `kind: other` | Fixed here. It also closes F2. |
| W2, minor. The record did not name the owner's routing choice for the first code reviewer and the implementer, and the `glm-5.4` row lacked "uncalibrated on IronAFS". | `origin: pre-existing`, `kind: other` | Fixed in "Authorship and review seats". |
| W3, minor. The expectations for `Feature::ByteOrderMark` and `ValueRule::Interface` break the crate's prose rule when checked on their own, and the schema prose test does not cover every expectation and hint. | `origin: pre-existing`, `kind: consistency between parts` | Deferred to #442. Rendered diagnostics comply: `SchemaError`'s `Display` writes "expected {expectation}, {hint}" (`crates/ironafs-config/src/schema/diagnostic.rs:253`). |
| W4, minor. `EnvelopeForm::DistinctPathList { max }` is never read, which might draw a lint. | `origin: pre-existing`, `kind: other` | NOT A DEFECT. `cargo clippy -p ironafs-config --all-targets` reports no warning, and CI's lint job passed at this head. The bound is data for policy delivery validation (part (c) of #93). |
| W5, minor. `presence_bit` indexes a `u32` by catalogue position, so a 33rd row would make `has_value` return false without error. | `origin: pre-existing`, `kind: contract` | Deferred to #442, which blocks the first #93 change that grows the catalogue past 32 rows. The 29-row catalogue fits, so the landed behaviour is correct either way. |

`claude-code:claude-opus-5-5`, in the controller session, also read the
production code at this head as an advisory read requested by the owner,
without a seat brief or dispatch gate; it is not credited as a seat. It
found no new correctness, contract or safety finding, confirmed W3 and
W5, and noted one nit, added to #442: `write_quoted` writes upper-case
`\xHH` (`crates/ironafs-config/src/schema/diagnostic.rs:466`), while the
events crate and `CellNameError` use lower case. The consistency verdict
for `write_quoted` gives the specification's `\xHH` as the reason for
upper case; the placeholder allows either, so #442 settles the case.

After the read, this section and the routing note were added in a
review-only bookkeeping commit (ADR 0002). It changes only this record,
so the substantive diff, and the contracts it relies on, are unchanged
and the read still covers the candidate. The squash candidate's tree
changes only by this file; its pins are given with the merge request.

---

Written by codex:gpt-6.2-sol for the maintainer. Update at 4742597c written by gemini:gemini-4-neon-high for the maintainer.
Whole-change read section and routing note written by
claude-code:claude-opus-5-5 for the maintainer.
