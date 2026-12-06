<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: #180, `check-os` compares each row with the ADR both ways (Part A)

Class S. Branch `m2a-180-adr-amendment`, base `main` at
`d3244c96c6a282e5662587478af39ec0139c36ed` (merged into the branch at
`c5d7e712`).

## What the change does

- ADR 0005 is amended (owner-accepted, recorded in its Review section):
  each row's clauses are canonical, so `cargo xtask check-os` can compare
  a row and its code both ways.
- `check-os` holds the files of each implemented row to a closed grammar
  (imports, `cfg` pairs, attributes, items, names, patterns and closures),
  resolves every path it reads without fallbacks, and compares
  declarations, links, counts by resolved identity, arity, `safe_call`
  uses and ABI names with the row, on every target the row is built for.
  A form the grammar does not list fails.
- The operand predicates (`arg`, `pointee`, `operand_type`, role
  assignment and `guarded_return` origins) are listed on the pinned list
  of clauses not yet checked, under the owner's ruling (below). #348
  checks them.
- `ironafs-os`: `linux_udp6.rs` renames one local and one parameter that
  shadowed the file's `fn name` (ADR 0005 point 7.4: safe code around a
  site, no row changed). Two earlier guards (`linux_random.rs`, a length
  of 0 to 256; `linux_dontdump.rs`, one 64 KiB block) stay; every code
  seat judged them correct, and their comments now say #348 will check
  the bounds.

## History and the owner's decisions

- The ADR amendment was reviewed and accepted by the owner, 2026-12-05:
  "Accept the #180 ADR 0005 amendment at 8e1681cf1a28."
- A first implementation read operand predicates through narrow forms
  of its own. Its code review (GLM, Gemini Carbon Medium security, Gemini
  Neon High) failed, and after one fix round (68 findings) two families
  still found about 19 new blockers. The owner's decision, 2026-12-06:
  "redesign #180's operand checker as recommended": Part A (this change)
  keeps the structural check under a closed grammar; the operand checks
  become #348.
- The owner's ruling, 2026-12-06: "accept Part A's interim listing of
  operand predicates until Part B lands" (ADR 0005 point 2 is Working; no
  amendment).
- The first implementation's operand reader is kept on branch
  `m2a-180-operand-archive` at `e6a62dd1`; its planted cases are #348's
  inputs.

## Design review (the redesign, before code)

The design was written by the controller (Claude). Seats: GLM
`glm-5.4` max and Gemini `gemini-4-carbon-high`, each in one session for
all rounds. Verdicts are "uncalibrated on IronAFS" (document review).

| Revision | GLM | Gemini |
|---|---|---|
| r1 | FAIL: 2 blockers, about 6 majors | FAIL: 7 blockers, 3 majors |
| r2 (fix round 1) | FAIL: 2 blockers (audit errors), 3 minors | FAIL: 3 blockers, 6 majors |
| r3 (fix round 2) | FAIL: 1 blocker, 2 majors, 2 minors | FAIL: 1 blocker (the same gap as GLM's) |
| r4 (fix round 3) | FAIL: 1 blocker (a closing `\|`), 1 minor | FAIL: 1 blocker, refuted by running rustc (E0530); 3 majors |
| r5 (fix round 4) | PASS, 3 minors | PASS, no findings |

Fix rounds 3 and 4 were past the second, each with the owner's
permission ("permit design fix round 3 on #180", "permit design fix
round 4 on #180"), given after a convergence note. Each round's findings
sat in the previous round's new text; r5 replaced the patched pattern and
closure rules with closed grammars. The three r5 minors were fixed in the
final text without a further round.

## Code review

Implemented by a Claude subagent from the final design. Range
`d3244c96..` the branch head; each seat had the design and ADR 0005's
table and points 2, 6 and 7 (point 6.6).

| Round | GLM `glm-5.4` high, 5 slices by path | Gemini `gemini-4-neon-high`, code seat | Gemini `gemini-4-neon-high`, security seat |
|---|---|---|---|
| 1, at `c7ddcf11` | FAIL: 1 blocker and 2 majors (the blocker and one major refuted, the other major confirmed); the rest minors | FAIL: 4 blockers, 3 majors, 5 minors | FAIL: 5 blockers, 2 majors, 4 minors |
| 2, fix round 1, `c7ddcf11..465bdcf6` | 4 slices PASS; 1 slice FAIL on the refuted blocker only | FAIL: 2 blockers, 1 minor | FAIL: 1 blocker, 1 major |
| 3, fix round 2, `465bdcf6..08b8313f` | PASS (1 minor) | PASS | PASS |

Every finding was checked at its source. Refuted: a claimed off-by-one
in the lint-only `cfg_attr` reader (the attribute is 16 tokens, its
reason at index 13; a unit test on the exact form and near variants now
pins it), and a claim that `src/<d>/mod.rs` is read as module `mod`.
Confirmed and fixed, with a plant or test red before and green after:
- round 1: inner items starting `async` or `const extern`; external
  paths off the list skipped by the `safe_call` scan; braces in type
  positions never scanned; a nested `match` hiding the outer arms;
  attributes on generic parameters; test-named files skipped although
  compiled; visibility of plain `use` and `mod`; a turbofish in an impl
  trait path; unbounded recursion and an unchecked count sum; and
  minors (primitive names in `abi_type`, argument counts with dropped
  literals, inner attributes, plants that did not test what they named,
  missing plants);
- round 2: a `match` scrutinee holding or being an empty block; an impl
  with an unreadable trait path followed by `for <..>`; unbounded
  recursion in the declared-name scan; and minors;
- round 3's one minor (a test listing macro names as literals) was fixed
  without a further round.

Departures from the design, all stricter (they fail closed): file
classes come from the compiler's list of files it read; a name defined
twice, or imported and defined, fails file-wide; a `guarded_return` on a
read is refused rather than listed; extern `pub(super)` in a row's
top-level file is refused; a pattern binding a local braced struct,
enum, union, type alias or trait name is refused; statements starting
with an item qualifier are refused; a brace outside an item body or code
is refused; a `match` scrutinee is limited to names, paths, literals,
operators and bracketed groups, non-empty and ending on an operand; an
impl header is read whole or refused; items nested past one body are
read as uses.

## Whole-change read

Two fix rounds were completed, so `docs/workflow.md` §3 step 8 required a
whole-change read: GLM `glm-5.4` high, in six fresh sessions, read
`5d2aa803..be90a8f0` (the branch with `main` merged), split by path. All
six passed, one after a turn cap and a resume in the same session; they
raised minors only, fixed as recorded without a further round. Two are
recorded and not changed here: the `length < 0` half of the
`linux_random.rs` guard cannot fire (it is the design's refusal form for
`at_least(0)`), and approved-only row 7 (`darwin-dns`) has a read whose
operation is written without `::`, which this check refuses; it is
settled when that row is implemented. One minor on ADR 0005's text: point
2's prose does not itself define every clause name the table uses
(`arity`, `operand_type`, `guarded_return`, `callback_param`,
`successful_out`); changing accepted ADR text needs its own amendment
(point 7.2), so it is recorded for one.

## The Neon High live trial

`gemini-4-neon-high` held the counted second code seat (the owner's
exception, under `docs/workflow.md` §2 as amended by #349). Compared with
GLM on the same range: Neon found every round-1 blocker that was
confirmed, most of which GLM did not report, and found the two blockers
fix round 1 introduced, which GLM's slices passed; GLM found the
plant-coverage and consistency minors Neon did not, and raised the two
claims that were refuted. Both are recorded "uncalibrated on IronAFS"
(#48).

## Checks

At the final head: `cargo xtask check` (including `check-os` and its
self-test, 135 planted cases), `cargo nextest run --workspace` (1,727
tests), `cargo test --doc --workspace`, and `cargo clippy --all-targets
--workspace` with `--target` for Linux, macOS and Windows, all clean.

## Credit

Assisted-by: `codex:gpt-6.2-sol` (the ADR amendment's text) and
`claude-code:claude-opus-5-5` (the code and the design). Reviewed by:
`glm:glm-5.4` and `gemini:gemini-4-neon-high`, whose last round passed on
the final text with the one minor fixed as recorded.
