<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: one profile-limit predicate for `decode`, `decode_traced` and `proven` (#230)

Issue [#230](https://github.com/ironafs/ironafs/issues/230). Class S: it
changes the build-time guard of the XDR decode entry points, which admit
the types that decode untrusted fileserver data (`docs/specs/xdr.md`, 5.2,
point 10). The depth and inline-size limits were compared twice: in the
const check `decode` and `decode_traced` call, and again in the worst case
`proven` returns. They are now compared once. Each entry point gets a case
at each limit that builds and one a step over it that does not. The branch
starts from `main` `911c21e4`.

## The design

Written by `claude-code:claude-opus-5-5` and reviewed before any code.
Revision 1 (sha256 `a886c4e9…`) was reviewed. Revision 2 (sha256
`e8ef0ffc…`) applies the review's four minor findings and records its
answers.

- **The predicate.** A private `const fn profile_fit::<T>()` returns
  `ProfileFit::Within`, `TooDeep` or `TooLarge`. It is the only place a
  type's `DEPTH` or `size_of` is compared with `DEPTH_MAX` or
  `INLINE_MAX`.
- **Its callers.**
  - `within_limits` matches on it in its `const { }` block. It keeps the
    two build-time messages, "nested deeper than xdr.depth_max" and
    "larger inline than xdr.inline_max". `decode` and `decode_traced` still
    call `within_limits` first.
  - `worst_case_fits`, and through it `proven`, reads it as
    `matches!(profile_fit::<T>(), ProfileFit::Within)`. `proven` stays a
    `const fn` returning `bool`, the form the generator asserts in a
    constant (xdr.md 9.3 and 10.1), and the form `!proven` needs.
- **An enum, not a `bool`.** A single `bool` would merge the two refusal
  messages.
- **No change to:**
  - a limit value or `limits.rs`;
  - the public surface;
  - the heap and reservation terms;
  - the four unit tests that call `worst_case_fits` with a message other
    than `T::MESSAGE`.
- **The cases.** They are doctests, the crate's compile-fail mechanism. No
  test harness or dependency is added (coding standards rule 21).
  - Each entry point's own doc carries its cases.
  - The existing depth-16 and depth-17 `decode` doctests in `lib.rs` are
    kept unchanged. The depth-17 one is the over-depth case through
    `decode`.
  - The depth types are the existing `Level` chain: `Sixteen` (depth 16,
    4 bytes inline) and `Seventeen` (depth 17, 4 bytes).
  - The inline types are `Bulk<256>` and `Bulk<257>`, which hold
    `[u8; N]` (depth 1).
  - All four types have message cap 4, budget 0, heap ratio 0 and
    reservation ratio 0. So each rejected type is over exactly one limit,
    and within the other and the heap and reservation checks.
- **Fails for the intended reason.** Rustdoc on the stable toolchain checks
  only that a `compile_fail` doctest fails, not its error code. Two things
  carry the attribution:
  - each fixture stands beside a passing twin that differs in one line;
  - plants weaken each term and bypass each caller (see Evidence).
- **Departure D4.** The integration tests' `inline_fits!`
  (`tests/it/types.rs`) keeps its own `size_of <= INLINE_MAX` assertion. It
  checks component types that are not messages, so they cannot go through
  `proven`. The tests use only the public API, and `profile_fit` is private.

## The change

- **Commits**, all written by `claude-code:claude-opus-5-5`:
  - `3028a7c2`: the cases, written first. They pass on the code before the
    change.
  - `4a2c568b`: the predicate.
  - `edcdb622`: fix round 1, a doc comment.
- **Path:** `crates/ironafs-xdr/src/decode.rs` only.
- **Tests.** Ten new doctests: five over-limit fixtures and five at-limit
  controls. With the two existing `lib.rs` doctests that makes six
  fixtures and six controls:

  | Entry point | Over-depth fixture | At-depth control | Over-inline fixture | At-inline control |
  |---|---|---|---|---|
  | `decode` | `lib.rs` (existing) | `lib.rs` (existing) | new | new |
  | `decode_traced` | new | new | new | new |
  | `proven` | new | new | new | new |

  The `proven` cases are constant assertions, `const _: () =
  assert!(proven::<T>());`. No Nextest case was added, moved or removed.

## Evidence

EXECUTED on macOS 27.2.1 arm64, rustc and cargo 1.100.0, on 2026-12-05.

- **At `911c21e4`, the baseline:**
  - `cargo test --doc -p ironafs-xdr` exit 0, 13 doctests.
  - `cargo nextest run -p ironafs-xdr --retries 0 --no-tests fail` exit 0,
    165 passed.
- **At `3028a7c2`:** `cargo test --doc -p ironafs-xdr` exit 0, 23
  doctests (12 in the merged run, 11 in the compile-fail run). The new
  cases pass on the old, duplicated guards.
- **At `4a2c568b`, the plants.** Each plant was a one-place edit of
  `decode.rs`. After each, the controller ran `cargo test --doc -p
  ironafs-xdr` (exit 101 for every plant), then restored the file. Every
  doctest not named in a row stayed green.

  | Plant | Doctests that failed |
  |---|---|
  | P1: depth term removed (`if false`) | the three over-depth fixtures, which now built |
  | P2: inline term removed | the three over-inline fixtures |
  | P3: depth `>` made `>=` | the three at-depth controls, now refused |
  | P4: inline `>` made `>=` | the three at-inline controls |
  | P5: `decode`'s call of `within_limits` removed | `decode`'s two fixtures |
  | P6: `decode_traced`'s call removed | `decode_traced`'s two fixtures |
  | P7: the profile term dropped from `worst_case_fits` | `proven`'s two fixtures |
  | P8: the two terms merged, refusing only a type over both | all six fixtures |
  | restored | none: exit 0, 12 + 11 |

- **At `4a2c568b`, the diagnostics.** The fixtures were run as ordinary
  doctests, then restored. Each stopped with exactly one E0080 error:
  - through `decode` and `decode_traced`, "nested deeper than
    xdr.depth_max" or "larger inline than xdr.inline_max", from
    `within_limits::<T>::{constant#0}`;
  - through `proven`, "assertion failed: proven::<T>()".
- **At `4a2c568b`, the searches over the whole crate, `src` and `tests`.**
  - (a) `rg -n 'DEPTH_MAX|INLINE_MAX' crates/ironafs-xdr`. The admission
    comparisons are `decode.rs`'s two lines in `profile_fit`. The other
    hits are:
    - the definitions in `limits.rs`;
    - the encoder's cap stack in `encode.rs`, and its test in
      `encode/tests.rs` (three hits). These are not admission checks.
    - doc text;
    - `tests/it/types.rs:72`, `inline_fits!`, recorded as D4.
  - (b) `rg -n
    '(DEPTH|size_of::<[^>]*>\(\))\s*(<=|>=|<|>)\s*(DEPTH_MAX|INLINE_MAX)'
    crates/ironafs-xdr`. It finds `decode.rs`'s two lines in
    `profile_fit`, and `tests/it/types.rs:72`.
- **At `4a2c568b`, the full checks:**

  | Command | Exit | Result |
  |---|---|---|
  | `cargo test --doc -p ironafs-xdr` | 0 | 12 + 11 passed |
  | `cargo nextest run --workspace --retries 0 --no-tests fail` | 0 | 1,518 passed |
  | `cargo xtask check` | 0 | 1,518 tests passed |
  | `cargo doc -p ironafs-xdr --no-deps` | 0 | no warnings, also with `RUSTDOCFLAGS="-D warnings"` |
  | `cargo clippy --all-targets --workspace` | 0 | no warnings |
  | the same Clippy with `--target x86_64-unknown-linux-gnu`, `aarch64-apple-darwin` and `x86_64-pc-windows-msvc` | 0 each | no warnings |
  | `cargo fmt --all --check` | 0 | clean |
  | `cargo --locked xtask fuzz` (`nightly-2026-11-01`, `cargo-fuzz 0.13.2`) | 0 | 65 seeds of 9 targets ran clean, 8 of them `ironafs-xdr_decode` |

- **At `edcdb622`, which changes one doc comment:**

  | Command | Exit | Result |
  |---|---|---|
  | `cargo test --doc -p ironafs-xdr` | 0 | 12 + 11 passed |
  | `cargo doc -p ironafs-xdr --no-deps` | 0 | no warnings |
  | `cargo clippy -p ironafs-xdr --all-targets` | 0 | no warnings |
  | `cargo fmt --all --check` | 0 | clean |
  | `cargo nextest run --workspace --retries 0 --no-tests fail` | 0 | 1,518 passed |
  | `cargo xtask check` | 0 | 1,518 tests passed |

- CI on the pull request supplies the hosted lanes and the fuzz job's seed
  replay.

## Seats

| Round | Seat | Served model, effort | Range or artefact | Verdict |
|---|---|---|---|---|
| Design | Design review before code | `glm:glm-5.4`, high, research mode with read access | design revision 1 at `911c21e4` | PASS, four minor findings |
| Code 1 | First reviewer, with the consistency pass | `glm:glm-5.4`, high, review mode | `911c21e4..4a2c568b` | PASS, no findings |
| Code 1 | Second code reviewer | `codex:gpt-6.2-sol`, xhigh, read-only (codex CLI) | `911c21e4..4a2c568b` | FAIL, one major and one minor |
| Code 1 | Security review | `gemini:gemini-4-carbon-medium`, inlined, no tools (agy) | `911c21e4..4a2c568b` | PASS, no findings |
| Refutation | Refutation seat on the major's deferral | `deepseek:deepseek-flash`, high | the major, the deferral and its sources at `edcdb622` | STANDS, on three conditions |
| Code 2 (fix round 1) | Verification at the finding seat, same session | `codex:gpt-6.2-sol`, xhigh, read-only (codex CLI) | `4a2c568b..edcdb622` | PASS, no findings |

- **Authorship.** No reviewing family wrote any of the design or the code.
- **The refutation seat.** DeepSeek wrote none of the change, raised none
  of the findings, and is not the controller's family.
- **Did-it-run checks.** Every run passed its lane's checks: the served
  model and effort from the lane's own log, completion, and the check code
  echoed. The GLM runs took 35 turns (design) and 56 turns (code 1).
- **Code 1 GPT.** It read a frozen clone. It ran 44 scoped compiler probes
  of the fixtures, their twins and the weakened guards. It did not run the
  full builds: the read-only sandbox blocked their temporary output.
- **Quota.** No lane reports quota headroom ("not reported").

Before its pull request the branch merged `main` `5223376e` (#177, #231,
#226 and #227 had landed) as `1afcee47`; the only conflict was the review
index's rows, all kept. This change's own diff against `main` is line for
line the reviewed diff `911c21e4..629934cb`, hunk positions aside. Step
3's contract re-check on the merged tree: `main` changed `ironafs-xdr`'s
tests, its `shaded` fixture's place and the decode fuzz target (#231),
not `crates/ironafs-xdr/src/decode.rs`, `docs/specs/xdr.md` or any
contract this change relies on. Because the branch merged `main` after
substantive review began, step 8 requires a whole-change read in a fresh
session; it is recorded under "Whole-change read" below.

## Findings

| # | Seat | Severity | Finding | Origin, kind | Disposition |
|---|---|---|---|---|---|
| F1 | Design | minor | The design said `DEPTH_MAX` and `INLINE_MAX` appear in exactly one function body, `profile_fit`. The encoder's cap stack and its test also use `DEPTH_MAX`. | origin: design revision 1; kind: consistency between parts | Revision 2 states the property exactly: the only comparisons of a type's `DEPTH` or `size_of` with the limits are in `profile_fit`. It lists the `encode/tests.rs` hits as not admission checks. |
| F2 | Design | minor | The design expected the search to list the test-side copy, but scoped the search to `src`. | origin: design revision 1; kind: consistency between parts | Revision 2 searches the whole crate, `src` and `tests` (searches (a) and (b) above). |
| F3 | Design | minor | `worst_case_fits` has four unit-test callers that pass a message other than `T::MESSAGE`; the design did not name them. | origin: design revision 1; kind: other | Revision 2 names them as unaffected. The full test runs cover them. |
| F4 | Design | minor | Naming the private `ProfileFit` as a link from the public `proven`'s doc would raise `rustdoc::private_intra_doc_links`, and `cargo doc` must build without warnings. | origin: design revision 1; kind: contract | The `proven` doc does not name it. `cargo doc` with warnings denied passes. |
| 5 | Code 1 GPT | major | "A second inline-limit comparison remains. `inline_fits!` still emits `size_of::<T>() <= INLINE_MAX`. It predates this change and models the generator’s required per-type assertion, including types without a message descriptor. The three production paths share `profile_fit`, but the search across the crate directory finds two expressions of the inline rule. To satisfy crate-wide uniqueness, keep the per-type assertion and have it call a const inline-only query backed by `profile_fit`, without requiring `MessageType`." | origin: pre-existing; kind: consistency between parts | Deferred to the XDR generator's specification; the refutation seat ruled the deferral STANDS (below). |
| 6 | Code 1 GPT | minor | "The `profile_fit` comment overstates equivalence. It says the three paths refuse the same types. `Plain` compiles through both decode entry points and returns `false` from `proven` because its heap bound exceeds its budget. Say that the three paths agree on **depth and inline-size** refusals." | origin: the change (`4a2c568b`); kind: contract | Fixed in `edcdb622`: the comment says the three agree on which types break the depth or inline-size limit, and that `proven` also refuses a type whose heap or reservation bound does not fit, which the entry points do not check at build time. The same session verified it: PASS, no findings. |

### The design review's answers

The review answered the design's five questions:

| # | Question | Answer |
|---|---|---|
| Q1 | Shared fixture file, or the hidden setup in each doctest? | The setup in each doctest |
| Q2 | Make the predicate public? | Not in #230 |
| Q3 | Put the cases in `lib.rs`, or on each entry point? | On each entry point |
| Q4 | Add a plant for a weakened separate copy? | No: the search covers it |
| Q5 | The names `ProfileFit` and `profile_fit`? | They stand |

### The major's deferral

The controller ruled finding 5 outside #230's property, for three reasons:

- the issue names the three entry points;
- `inline_fits!` is departure D4 of the reviewed design;
- the fix needs new public API.

The controller deferred it to the XDR generator's specification. The
refutation seat ruled the deferral STANDS, on these conditions (verbatim, except that two references to private working files in (a) are replaced by what they hold):

> (a) D4 stays explicitly recorded in the design record [the design's departure D4], and the delivered search keeps listing tests/it/types.rs:72 with that reason; the executed A2 search already does [the implementer's recorded search (a)].
> (b) The follow-up — one const inline-only query usable without `MessageType`, backed by the same predicate, so the generator's per-type assertion and the types.rs copy read it — must actually be written into the generator's specification at xdr.md §10.6/§13 Q4 (or a tracking issue) before #230 closes. Today Q2 only recommends recording it; §10.6 and §13 Q4 do not yet name it, so the deferral must not close on a verbal promise.
> (c) The per-type assertion must remain: xdr.md 10.1 requires the generator to emit it, and dropping it to chase textual uniqueness would weaken the spec model.

How each condition is met:

- **(a)** This record keeps D4 and search (a)'s listing of
  `tests/it/types.rs:72`.
- **(b)** Met: #339, filed with the owner's approval on 2026-12-05, before
  this change's pull request, as a sub-issue of #220. It is the tracking
  issue the condition names: one const inline-only query usable without
  `MessageType`, backed by the same predicate, read by the generator's
  per-type assertion (xdr.md 5.2, point 10.1, 10.6 and section 13, Q4,
  which it names for update) and by `inline_fits!`.
- **(c)** `inline_fits!` is unchanged.

The verification of fix round 1 asked the GPT seat only whether it had new
evidence that the deferral is wrong. It answered: "I found no new evidence
that the deferral is wrong."

### Other notes

- **The code review's coverage note.** No test tells the two refusal
  messages apart, or their order, because `compile_fail` checks only that
  compilation fails. The code keeps the depth-first order and both
  messages. The diagnostics above were read by running the fixtures as
  ordinary doctests. This is a coverage note, not a defect.
- **The stop rule.** One fix round, for a minor finding, verified. The
  stop rule ended the review.
- **The squash message.** The commit message of `4a2c568b` says "the three
  refuse the same types", the overstatement of finding 6. The squash merge
  carries the pull request's description, which uses the corrected
  wording, so that sentence does not land on `main`.

## Whole-change read

`docs/workflow.md` §3 step 8, because the branch merged `main` after
substantive review began. GLM `glm-5.4` at high, review mode, in a fresh
session with the consistency pass: target base `main` `5223376e`, pull
request head `957ed259`, candidate squash tree that head's tree
(`5223376e..957ed259`, the whole substantive diff). It passed the lane's
did-it-run gate (67 turns, off-peak; quota headroom not reported).
Verdict: FAIL, one major finding: the record gave condition (b) as met by
a drafted issue, with no issue filed or named, while `inline_fits!` keeps
its own comparison. Fix: #339 was filed with the owner's approval, and
condition (b) above names it; `inline_fits!` stays, as condition (c)
requires. The same session, resumed on `957ed259..ce647cd3` and #339's
text as filed, found the finding fixed and no defect introduced (gate OK,
2 turns, off-peak). Its uncertainties: it ran no command, so the executed
evidence above stands on its record. The commits adding this section are
review-only bookkeeping (ADR 0002), so the read covers the landed tree.

## The consistency pass

The first code reviewer inventoried the changed sites:

- `ProfileFit` and `profile_fit`;
- `within_limits`;
- `worst_case_fits`;
- the new doctests.

It compared them with:

- the two decode entry points;
- `proven`'s 17 positive and 2 negative constant assertions in the tests;
- the four direct `worst_case_fits` tests;
- the existing `lib.rs` doctests and the crate's other `compile_fail`
  doctests.

It found that both entry points share the guard, and that `proven` reads
the same predicate. It found the new doctests follow the existing hidden
setup and twin pattern. It raised no finding. The GPT seat repeated the
pass with the same result, apart from finding 5's test-side copy.

Written by claude-code:claude-opus-5-5 for the maintainer.
