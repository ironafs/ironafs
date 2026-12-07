<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: #348, `check-os` proves operand predicates (Part B)

Class S. Branch `m2a-348-operand-predicates`, base `main` at `67a11eb7`,
code head `f9e6830b`. This follows [#180 Part A](2026-12-06-180-check-os-closed-grammar.md).

## What the change does

- `check-os` uses Part A's closed grammar and resolved identities to
  prove scalar values, bounds and types, pointee types and contents,
  and the array-output and guarded-adoption helper forms. It proves
  predicates on each resolved direct safe call, checks that each
  governed call matches a unique role and that the counts agree, and
  traces guarded returns and origins to the adopter.
- `check-os` and `check-abi` share the ABI declaration reader and
  checked layout arithmetic. The shared Rust integer reader handles
  Rust bases, separators and suffixes. The ABI constant reader keeps
  its unsuffixed decimal rule. `check-os` keeps plain C string literals
  as `CStr` tokens so it can prove the mount row's `c"fuse"` bytes.
- The pinned list goes from 62 entries to 12. Nine evidence clauses
  and two source-rule clauses belong to #343. The twelfth is row 14's
  `role(received_fd)`. The design keeps it pinned after the source
  handoff is proved until `reviewed(fdpass_message_and_adoption)`
  evidence is current on both GNU targets. The production comparison
  matched 325 proof keys across seven targets. It expects 327 once the
  evidence gate is met.

## History and the owner's decisions

- The owner accepted design revision 4 after the design review and its
  two fix rounds. The design takes the operand work deferred by #180
  and uses Part A's source grammar, resolver and test harness.
- On 2026-12-06 the owner allowed Claude Opus one added counted code
  seat on #348. GLM retained the required code seat. The security seat
  stayed with GLM or Gemini Neon.

The branch contains these commits, in order from `67a11eb7`.

| Commit | Change |
|---|---|
| `0d9f1059` | Slice 1, set the restricted operands at their sites in rows 1, 13 and 21 |
| `fa05405e` | Slice 1 review minors |
| `8e023913` | Slice 2a, shared integer reader and checked ABI layout |
| `8f774d1e` | Slice 2b, scalar, bound and type proofs |
| `a51a9478` | Code fix round 1 for slices 2a and 2b |
| `919c2c23` | Code fix round 2, layout memo, struct pointees and dropped literals |
| `4eb19ac7` | Fix round 2 minors |
| `63d2733d` | Slice 3, pointee proofs |
| `f1d68523` | Slice 4, helper forms and direct safe calls |
| `3a8a9a7b` | Slice 5, roles, origins and guarded returns |
| `f9e6830b` | Whole-change review minors |

## Design review (the redesign, before code)

Codex `gpt-6.2-sol` xhigh revised a Claude draft, so GPT and Claude were
both author families. The two non-author seats were Zhipu and DeepSeek.
Both read the design against the frozen source at `67a11eb7`. The
revision ids below identify the design text. All design verdicts are
recorded as uncalibrated on IronAFS.

| Round | Scope | `glm`, Zhipu `glm-5.4` high | `deepseek`, DeepSeek `deepseek-flash` high |
|---|---|---|---|
| Initial review | r1 `e09f9d0a` | FAIL, 2 majors, 1 minor | FAIL, 2 majors, 5 minors |
| Owner-requested reuse follow-up | r1 `e09f9d0a` | 1 major, 3 minors | 2 majors, 8 minors |
| Fix round 1 verification | r2 `85cbe946` | PASS, 1 minor and 1 note | FAIL, 3 new majors, 7 minors |
| Fix round 2 verification | r3 `b99973371` | PASS, 1 minor and 2 notes | PASS, 5 minors |
| Recorded minor fixes and owner acceptance | r4 | Minors fixed, round stopped | Minors fixed, round stopped |

The major counts were 2, 0, 0 for GLM and 2, 3, 0 for DeepSeek. The
three majors introduced in r2 concerned the sign of `c_char`, a positive
case that depended on evidence, and an inventory key that lacked the
same evidence gate. All were closed in r3. The final text used the
stricter reading for row 14. An owner-approved, uncounted Claude Sonnet
inventory check confirmed the 325 and 327 totals and identified four
wrong test ranges and three plant-coverage gaps, addressed in r4.

## Code review

Codex `gpt-6.2-sol` implemented the slices and fixes. GLM's code reviews
were read-only. The code and security verdicts below are recorded as
uncalibrated on IronAFS. The Opus seat ran at the Claude lane's default
effort. The table gives the findings as raised, with dispositions below.
GLM's required code review of slices 2a and 2b used two path slices
over the same commit range.

| Round | Seat, family and model | Scope | Verdict and findings |
|---|---|---|---|
| Slice 1 | Required code, `glm`, Zhipu `glm-5.4` high | `67a11eb7..0d9f1059` | PASS, no findings |
| Slice 1 | Added code, `claude-code`, Anthropic `claude-opus-5-5` | `67a11eb7..0d9f1059` | PASS, 5 minors |
| Slices 2a and 2b, path slice 1 of 2 | Required code, `glm`, Zhipu `glm-5.4` high | `fa05405e..8f774d1e`, scalar operand proofs, grammar support, production sites and fixtures | PASS, no findings |
| Slices 2a and 2b, path slice 2 of 2 | Required code, `glm`, Zhipu `glm-5.4` high | `fa05405e..8f774d1e`, ABI layout and declaration reading, shared integer reader, binding and gap enforcement, and self-tests | PASS, 1 minor |
| Slices 2a and 2b | Added code, `claude-code`, Anthropic `claude-opus-5-5` | `fa05405e..8f774d1e` | PASS, 5 minors, 1 nit |
| Slices 2a and 2b | Scoped security, `gemini`, Google `gemini-4-neon-high` | `fa05405e..8f774d1e` | FAIL, 3 blockers, 6 majors, 1 minor |
| Fix round 1 verification | Scoped security, `gemini`, Google `gemini-4-neon-high` | `8f774d1e..a51a9478` | FAIL, 2 majors, 1 minor |
| Fix round 2 verification | Scoped security, `gemini`, Google `gemini-4-neon-high` | `a51a9478..919c2c23` | PASS, 2 new minors |
| Slice 3 | Required code, `glm`, Zhipu `glm-5.4` high | `4eb19ac7..63d2733d` | PASS, no findings |
| Slice 4 | Required code, `glm`, Zhipu `glm-5.4` high | `63d2733d..f1d68523` | PASS, no findings |
| Slice 5 | Required code, `glm`, Zhipu `glm-5.4` high | `f1d68523..3a8a9a7b` | PASS, no findings |

**Slice 1 minors.** `fa05405e` destructured the clock reading, restored
the test's ABI-check note, documented the peer-credential stand-in's
incoming length, asserted the wrong-family bind fails in the UDP
address test, and rewrapped two `SAFETY` comments. The source comparison
preserved the seven unsafe blocks and their operand tokens. The 93
`ironafs-os` tests and 21 Miri tests on each of the two Linux GNU targets
passed. These were consistency, test coverage and wording findings in
the initial slice.

**Slices 2a and 2b, execution and fix round 1.** The counted Opus seat
ran the counterexamples on `8f774d1e` and used `fa05405e` where a
baseline was needed. Execution refuted the first five scalar-review findings.

- P1-1 and P1-2, three proposed forms of constant shadowing and the
  raw-identifier variants. A `rustc` rerun refused all three forms with
  E0530. For `let X @ _` and `let mut X` it reported “let bindings
  cannot shadow constants”. For a `mut X` parameter it reported
  “function parameters cannot shadow constants”. Part A also refused
  the binding or raw token. The proposed enum arm depended on the
  same shadowing binding.
- P1-3, a same-named type from another module producing a wrong ABI
  size. A compile-time ABI assertion failed. With that assertion
  disabled in the probe, the declaration reader still refused the
  imported type and `check-os` reported no unique applicable ABI
  declaration on all four Linux targets.
- P1-4 and P1-5, inner items and layout modifiers or conditional
  fields. Part A refused inner `const`, `static`, `type` and `use`
  items. The ABI reader refused packed and aligned nested structs.
  Part A and the ABI reader refused the conditional field.

`a51a9478` fixed the confirmed findings.

- P1-6 (introduced in slice 2b, correctness). Repeated constant
  evaluation grew exponentially. The execution follow-up rated the
  slowdown minor. Memoizing by resolved path and depth made the
  regression go from a five-second timeout to 11 ms.
- P2a-2, P2a-3 and Opus F1 (introduced in slice 2a, correctness).
  Direct construction exposed a stack overflow on a deep pointer
  chain. In the source probe, the declaration parser overflowed first
  on both revisions. A wide pointer graph slowed down and a
  self-referential struct failed. The follow-up rated the layout
  overflow a nit and the slowdown minor. Checking named pointee
  identity and counting pointer depth restored the self-referential layout
  `(16, 8)` and wide pointer layout `(64, 8)`, and refused the
  32-pointer test at the depth limit.
- P2a-1 (pre-existing, major correctness). A trailing dropped literal let
  a six-argument variadic call pass the five-argument check on both
  the baseline and the slice. The new arity check reported six where
  the row requires five. P1-7 (slice 2b, correctness) reproduced a
  spurious negative value in an uncompiled input. `rustc` refused the
  input, and the compiling unsigned variant failed the checker. The
  follow-up rated the malformed-input case a nit. The regression for
  a dropped literal before unary minus passed after the fix.
- GLM's minor and Opus F2 (slice 2b, coverage) found that mutation
  plants reached the refusal for a mutable or uninitialized scalar.
  Those cases now assert that specific diagnostic. Slice 3 added the
  intended post-borrow object mutation plant and checked its use
  diagnostic.
- Opus F3–F5 and N1 (consistency and wording) were closed by removing
  the stale `linux_dontdump.rs` TODO, marking the temporary
  `linux-random` special case for removal in slice 4, sharing the
  touching-punctuation check, documenting three reader departures
  (attribute admission, statement ends and crate-root variant lookup),
  and removing a blank line. The arrow and refusal tests passed.

**Fix round 2 and its verification.** The controller tested Neon's
findings at `a51a9478` and fixed the confirmed cases in `919c2c23`.

- V1 (layout correctness) held only for structs that contain other
  structs by value. The 10-wide by-value DAG took 3.4 seconds at seven
  levels. The pointer-to-array counterexample hit the depth bound
  first. Both by-value regression tests timed out at one second before
  the fix and passed in about 12 ms with a depth-aware layout memo.
- V2 (correctness, introduced by fix round 1) held for a pointer to
  a struct with a `str` tail. The reader gave a thin pointer layout
  despite the wide pointer. The ABI self-test reproduced that result.
  The layout now validates named struct pointees through the same memo
  before returning. Unsized pointees are refused and recursive pointers
  still lay out. Execution refuted the compound-alias counterexample.
  The declaration reader admits only scalar aliases, so compound aliases
  are refused before layout. Neon accepted the refutation.
- V3 (the part of P1-7 still open after fix round 1) reproduced four
  admissions where the lexer dropped a literal next to an operator or
  at the end of a span. The four tests passed after adding checks to
  integer expressions, enum matches and refusal bounds.

Neon's convergence was 3 blockers and 6 majors initially, 0 blockers
and 2 majors after fix round 1, and 0 of either after fix round 2. The
two remaining findings, N1 and N2, were new minor false refusals in
the dropped-literal checks. A string in an unread initializer or a
guarded enum arm could prevent fallback to the existing value proof.
`4eb19ac7` moved the checks after reading the relevant forms. Regression
tests cover those fallbacks, keep V3 refused, and pin the existing
refusal of leading dropped literals. The minors were fixed and recorded,
and the code fix rounds stopped.

### Plants

Each slice recorded baseline and candidate evidence. The final
`check-os --self-test` catches **204 planted cases** and passes the
crate's own files and three accepted forms.

| Slice | Baseline | Candidate |
|---|---|---|
| 1 | `67a11eb7`, original source and assertion ledger | The clock-ID swap, wrong incoming credential length and wrong UDP port byte order failed in Miri. `check-os --self-test` caught 135 cases. |
| 2a | `fa05405e`, ABI assertions and literal tests overlaid | The three overflow cases, empty struct and unresolved pointee were refused with their expected diagnostics. The integer-reader and ABI decimal tests passed. The `check-os` count stayed at 135. |
| 2b | `8e023913`, 23 expected refusals were missing and Part A caught 4 | All 27 caught on the same overlays. The self-test caught 162 cases. |
| 3 | `4eb19ac7`, 11 expected refusals were missing and Part A caught 2 | All 13 caught, including the post-borrow mutation and opaque pointee cases. The self-test caught 174 cases. |
| 4 | `63d2733d`, all 12 plants admitted | All 12 caught, including extra helper uses and a wrong operand in another row file. The self-test caught 186 cases. |
| 5 | `f1d68523`, all 13 plants admitted | All 13 caught, including role counts, guarded origins and reviewed handoff placement. The self-test caught 199 cases. |

Departures from the design's file list are `operand/array_output.rs`
and `operand/adoption.rs`, which give the two helper readers their own
modules, and the shared lexer's `CStr` token, enabled for all of
`check-os` so the structural and operand readers see the same literal.
The design expressly called for sharing the ABI layout and integer
reader. Its three `ironafs-os` rewrites put the clock ID in `read`
(row 1), the credential object and length in `read` (row 13), and the
IPv6 address in `bind_to` (row 21), with the `ip_address` parameter
distinct from the `address` operand. These are safe-code changes under
ADR 0005 point 7.4. The two further `ironafs-os` edits delete stale TODO
comments in `linux_dontdump.rs` and `linux_random.rs` once the bounds
are proved.

## Whole-change read

The two completed fix rounds triggered the whole-change read under
`docs/workflow.md` §3 step 8. The target base was `67a11eb7`, the
reviewed branch head was `3a8a9a7b` (tree `51f79871`), and the final
code head is `f9e6830b` (tree `46dc8c39`).

| Seat, family and model | Scope | Verdict and findings |
|---|---|---|
| Security A, `glm`, Zhipu `glm-5.4` max | `67a11eb7..3a8a9a7b`, operand reader, adoption and array-output modules and their interfaces | PASS, no findings, uncalibrated on IronAFS |
| Security B, `glm`, Zhipu `glm-5.4` max | `67a11eb7..3a8a9a7b`, the rest of the change, including ABI and lexer, grammar, scan, binding, contract, gaps and source rewrites | PASS, no findings, uncalibrated on IronAFS |
| Added code, `claude-code`, Anthropic `claude-opus-5-5`, default effort | `8f774d1e..3a8a9a7b`, following the same seat's slice 1 and 2 reads | PASS, 3 minors and 3 nits, uncalibrated on IronAFS |
| Final code verification by security `glm`, Zhipu `glm-5.4` max, and added code `claude-code`, Anthropic `claude-opus-5-5`, default effort | `3a8a9a7b..f9e6830b`, scoped follow-up on the whole-change fixes | Both PASS, no findings, uncalibrated on IronAFS. Opus reran two plants, `check-os`, `check-os --self-test` and the `xtask` nextest suite. |

The Opus seat ran 30 plants against the production sources and found
no false pass. It also checked that all 33 pins removed in that range
had proof records on every target in their group. The static security
passes covered the whole diff by file, with the operand proofs in A
and their wiring in B. Their notes record the dependence on Part A's
compiler-selected file list and closed grammar for helper uses, and
that raw C strings fall outside the admitted proof forms.

The notes carried forward from slices 3–5 recorded partial reads of
`grammar.rs`, `clauses.rs` and `abi.rs` in slice 3, and these fail-closed
limits. A null predicate on a safe-call operation would fail value
proof, and an operation used both in an unsafe site and as a safe call
would be refused. Neither shape occurs in the implemented rows. The
array helper's shared-file scan matches the final path segment, with
helper privacy and Part A's import refusals governing aliases. Helper
names introduced by `if let`, `for` or closure patterns could be
refused as indirect uses. A partly proved predicate has the same
diagnostic as a failed predicate, and row-file rename and glob refusals
come from Part A. The positive `single_guarded_adoption` label relies
on the production proof-key assertions for its check.

The whole-change round raised only minors and nits. `f9e6830b` shares
adoption diagnostic constants (F6), adds five plants for the adopter
body, producer binding, guard position, different adopter and handoff
(F7), and uses `scan::direct_call` for both helper readers (F8). The
second-adopter plant initially stopped at the structural block count.
The fixture now matches the count while retaining a single role, so
the plant proves that forwarding to another adopter ends in “meets no
role”. The other four cases already produced their intended refusals
on the baseline and still do at the head. The commit
also removes a stale self-test comment (F9), corrects the C-string
lexer documentation (F10), reports indirect imports at the import
span (F11, verified with a multiline import probe), and uses checked
subtraction for the producer lookup (security A note, carried as F12).
Both seats passed the scoped follow-up on these consistency, coverage
and defensive fixes. Review then stopped under the minors rule.

## The Neon High live trial

#180 began the live trial of Neon High in a counted code seat. On #348
Neon held the scoped security seat for slices 2a and 2b and their fixes.
It found the pre-existing arity gap that passed both slice code reviews.
The code reviews identified the test coverage and self-referential
layout issues. Calibration for Neon's pin and seat is tracked in #48.

## Checks

The final minors run on the code at `f9e6830b` recorded these results.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | Passed |
| `cargo clippy --all-targets --workspace -- -D warnings` | Passed on the macOS host |
| Same Clippy command with `--target x86_64-unknown-linux-gnu` | Passed |
| Same Clippy command with `--target x86_64-pc-windows-msvc` | Passed |
| `cargo nextest run -p xtask --retries 0` | 1,004 passed |
| `cargo xtask check-os` | 24 rows and 62 sites matched across seven targets, with 325 proof records and 12 pins |
| `cargo xtask check-os --self-test` | Three accepted forms passed and 204 plants were caught |
| `cargo xtask check-abi --self-test` | Fixture passed, 13 planted assertion mismatches and 11 declaration refusals caught |

Eleven pins belong to #343 (nine evidence clauses and two source rules).
#348's row 14 `role(received_fd)` stays pinned until #343's
`reviewed(fdpass_message_and_adoption)` evidence is current on both GNU
targets. CI on the final head is still to run, including the native Linux
checks for the three rewrites.

## Credit

Assisted-by: `codex:gpt-6.2-sol` for the design revision, implementation,
fixes and this record. Two seats qualify as `AI-Reviewed-by` candidates
under [ADR 0002](../adr/0002-ai-use-and-attribution.md) and [AI.md](../../AI.md).

- `glm:glm-5.4`. The two Max security slices passed the full change
  through `3a8a9a7b`. The same seat passed the scoped follow-up over
  `3a8a9a7b..f9e6830b` with no findings, extending coverage to the
  final code head.
- `claude-code:claude-opus-5-5`. The owner's added counted code seat
  passed slices 1 and 2, then the remaining range including both
  fix rounds and slices 3–5 through `3a8a9a7b`. The seat passed the
  scoped follow-up through the final code head `f9e6830b` with no
  findings after rerunning its checks.

Neon's last PASS covered only the fix round 2 delta for slice 2, so
its verification stays in the round record. The design seats' verdicts
cover the design text.

GLM and DeepSeek checked the documentation in review-record commit
`ce505119`.

Written by codex:gpt-6.2-sol for the maintainer.
