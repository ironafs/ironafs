<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Correction: review credits in merged messages

## What was checked

This page corrects wrong `AI-Reviewed-by:` trailers and review-seat claims for nine merged commits on `main` (`97cc1d7d..bb8417ee`): `9d9e37c6` (bounded mount wait), `36490d32` (FUSE pre-1970 times), `65889126` (`ironafs-clock` and clock rules), `73141b87` (idle-service owner and pause guard), `01318d0b` (single-thread mount loop), `bf2e6215` (fixed tables and startup storage), `c9122c25` (timed parent and kernel shutdown tests), `4fdb5bb9` (missing lab mount tests and F97h), and `bb8417ee` (idle-service lab mount evidence and tests). Older merges on `main` were not checked.

## The rule

`AI-Reviewed-by:` credits an independent review seat whose final verdict covers the landed change (`AI.md`, ADR 0002, ADR 0003 point 7). A family counts as an author if it wrote retained code or text of the change, or wrote a contract or design that the change implements or tests (`docs/workflow.md` §2). A Class S change needs an independent first seat and an independent security review; its whole-change read, where one is required, is independent too. A family that is an author can still read the change as an extra, and §2 lets it stand in as a second seat when nobody else can, next to an independent first seat and only if it did not write most of the change. It gets no `AI-Reviewed-by:` line for either.

## Why `main` is not rewritten

`main` is never rewritten (ADR 0002, ADR 0003). The commit messages already on `main` stay as they are, and this page is the public correction.

## Credits that should not be there

Of the 21 `AI-Reviewed-by:` lines on these nine merges, 19 do not belong, 1 is unclear (below), and 1 (`gemini:gemini-4-neon-high` on `bf2e6215`) stands.

| Merge | Trailer that should not be there | Proven reason |
| --- | --- | --- |
| `9d9e37c6` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic wrote retained contract sections implemented here. |
| `36490d32` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic wrote retained contract sections and base specs implemented here. |
| `65889126` | `AI-Reviewed-by: codex:gpt-6.2-sol` | OpenAI wrote most of the implemented contract (`f4e01089`). |
| `65889126` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic wrote retained sections of ADR 0004 and `seams-and-scheduling.md` implemented here. |
| `73141b87` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic wrote retained specs and ADR 0015 text implemented here. |
| `01318d0b` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic wrote retained specs and ADR 0015 text implemented here. |
| `01318d0b` | `AI-Reviewed-by: gemini:gemini-4-neon-high` | Google wrote retained contract wording (`6ab56a7d`) implemented here. |
| `01318d0b` | `AI-Reviewed-by: codex:gpt-6.3-astra` | OpenAI wrote all code and most contracts; same-family extra read. |
| `bf2e6215` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic co-authored `process-byte-account.md` and wrote other retained contracts implemented here. |
| `bf2e6215` | `AI-Reviewed-by: codex:gpt-6.3-astra` | OpenAI wrote all code and co-authored the spec; read stopped before `182a58ae`. |
| `c9122c25` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic wrote retained sections of `first-read-only-mount.md`, ADR 0004, and `seams-and-scheduling.md`. |
| `c9122c25` | `AI-Reviewed-by: codex:gpt-6.3-astra` | OpenAI wrote tests, repairs, join `a00f8ea9`, and contracts; read stopped before `a00f8ea9`. |
| `c9122c25` | `AI-Reviewed-by: gemini:gemini-4-neon-high` | Google wrote the timed parent, wait budget, and retained contract wording (`6ab56a7d`). |
| `4fdb5bb9` | `AI-Reviewed-by: gemini:gemini-4-neon-high` | Google wrote retained contract wording (`6ab56a7d`) directly tested here. |
| `4fdb5bb9` | `AI-Reviewed-by: codex:gpt-6.3-astra` | OpenAI wrote the tests and most of the contracts they test; same-family extra read. |
| `4fdb5bb9` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic wrote retained contract sections directly tested here. |
| `bb8417ee` | `AI-Reviewed-by: codex:gpt-6.2-sol` | OpenAI wrote tests, fixtures, CI, `xtask`, and contracts; read only the page. |
| `bb8417ee` | `AI-Reviewed-by: gemini:gemini-4-neon-high` | Google wrote page, spec edits, a fix, and contracts; read only the tests, fixtures, CI files and `xtask`. |
| `bb8417ee` | `AI-Reviewed-by: claude-code:claude-opus-5-6` | Anthropic wrote retained page text and contracts; did not cover the whole merge. |

## Unclear credit

- **`36490d32` — `AI-Reviewed-by: codex:gpt-6.2-sol`:** Four joint commits naming `codex` alongside other families (`2e99ef74`, `8765a1c3`, `64724878`, `439330aa`) hold retained lines in sections implemented or touched here (`fuse-codec.md`, `vfs-contract.md`, `wire-time.md`). No record splits those lines by family, so OpenAI's independence remains unproven.

## What was read all the same

These changes did not go unread. Before each merge, strong models read the code, with the results below. The mistake was to call some of these reads independent: they come from families that had written part of the change or of its contract, so they do not replace an independent review.

"Whole" means that, by the record, the model's last verdict holds for the final code of the whole change; its earlier reads count towards that. "Part" says which part it passed. Every read in the table ended in a pass, for correctness and for security, for the part it covered. That is not the same as the security review a change must have: that one needs an independent family and a set model and effort. Blockers and major findings from earlier rounds, and what became of them, are in the records.

| Merge | Whole | Part |
| --- | --- | --- |
| `9d9e37c6` (#656) | Claude Opus 5.6 | GPT-6.2 Sol: the first round of repairs only |
| `36490d32` (#657) | GPT-6.2 Sol, Claude Opus 5.6 | GLM 5.3: the specification text |
| `65889126` (#658) | GPT-6.2 Sol | Claude Opus 5.6: the code through `c6e3b6d1`, before one test was split in `c723e2ab` |
| `73141b87` (#659) | Claude Opus 5.6 | GPT-6.3 Astra: the client, Rx, model and page changes; GPT-6.2 Sol: the pause check and the `xtask` changes around it; Gemini 4 Neon: the client code, as two earlier halves |
| `01318d0b` (#660) | GPT-6.3 Astra, Gemini 4 Neon, Claude Opus 5.6 | |
| `bf2e6215` (#662) | Gemini 4 Neon (independent) | GPT-6.3 Astra and Claude Opus 5.6: the code through `7345c51e`, before one test was renamed in `182a58ae` |
| `c9122c25` (#661) | Claude Opus 5.6 | GPT-6.3 Astra: everything but the last join with `main`; Gemini 4 Neon: the kernel shutdown tests, the later repairs and that join; GPT-6.2 Sol: the timed parent alone, before it was joined to the request loop |
| `4fdb5bb9` (#663) | GPT-6.3 Astra, Gemini 4 Neon, Claude Opus 5.6 | |
| `bb8417ee` (#664) | | GPT-6.2 Sol: the evidence page; Gemini 4 Neon: the tests, fixtures, CI files and `xtask`; Claude Opus 5.6: the same, and the page before its last wording changes |

GPT-6.3 Astra read at `xhigh` effort, GPT-6.2 Sol at `xhigh` where its record names an effort, Gemini 4 Neon at `high`, and GLM 5.3 read the specification at `max`. For Claude Opus 5.6 the records name no effort, or call it the default. The records also say which verdicts are "uncalibrated on IronAFS".

No record of these nine merges lists a read by Claude Mythos 5.2. Earlier records show that it reviewed designs behind them, such as the bounded wait (#632) and the byte account (#633), and that some of its wording is in the contract on idling and stopping (#553).

## Wrong sentences in the review records

| File | Line | What is wrong |
| --- | --- | --- |
| `docs/reviews/2026-12-29-66-mount-wait.md` | 19 | Calls Claude the independent first and security seat despite Anthropic contract authorship. |
| `docs/reviews/2026-12-29-503-fuse-pre-1970-times.md` | 23 | Claims Anthropic wrote none of the change and names GPT and Claude as independent code seats; Anthropic wrote contracts and OpenAI's independence is unproven. |
| `docs/reviews/2026-12-29-498-production-clock-crate.md` | 29 | Claims Anthropic wrote none of the change and gives Claude the first and security seats despite Anthropic contract authorship. OpenAI holds the second seat there, which needs a first seat that is independent; there was none. |
| `docs/reviews/2026-12-30-66-owner-idle-service.md` | 37, 186 | Claims Claude wrote none of the code or contract and gives it the independent first, security, and whole-change seats. GPT-6.2 Sol is called independent for the pause check, and Gemini holds the second seat for the client code, but text by both is in the change. |
| `docs/reviews/2026-12-30-66-request-loop.md` | 48 | Claims Claude wrote none of the code or contract and gives it the independent first, security, and whole-change seats. |
| `docs/reviews/2026-12-30-66-mount-fixed-storage.md` | 43, 228 | Claims Claude wrote none of the code or contract and gives it the independent seats; Anthropic co-authored `process-byte-account.md` and other contracts. |
| `docs/reviews/2026-12-30-66-timed-parent.md` | 53, 207, 454 | Gives Claude the independent first, security, and whole-change seats and calls it the only independent whole-change family despite Anthropic contract authorship. |
| `docs/reviews/2026-12-30-66-lab-mount-cases.md` | 44, 135–136 | Calls the Google and Anthropic seats independent. Both families had written words of the contracts under test, and the record does not count that. |
| `docs/reviews/2026-12-30-66-lab-evidence-tests.md` | 147–150, 154–158, 167–181, 186–188, 343–346, 351–360, 372–391, 500–512 | Treats GPT, Gemini, and Claude as independent part by part, also for the consistency pass. All three wrote retained parts of the merge, so a read of one part does not make them independent for its required seats. |

## What was done about it

Counting the authors of the contracts, this is what was missing at the time of each merge:

- **Seven merges** (`9d9e37c6`, `65889126`, `73141b87`, `01318d0b`, `c9122c25`, `4fdb5bb9`, `bb8417ee`): nobody independent had read the whole change, and nobody independent had done the security review.
- **`36490d32`:** GPT's read may or may not count as independent. The two models that checked the code for security were weaker ones than the workflow asks for. GLM had read the specification only.
- **`bf2e6215`:** Gemini's credit is right, and so is the model it used for security (uncalibrated on IronAFS for that). The record has no second seat that counts, and no new read of the whole change just before landing.

On 2026-12-31, after #664 and before #673, `glm:glm-5.3` at `max` effort (uncalibrated on IronAFS for this use) read the program code these merges changed, in eight parts (`a`–`h`), each for correctness and security. Its verdicts are below, with what became of each finding. They came after the merges, so they do not turn the missing reviews into reviews that took place.

- **Parts `a`, `b`, `c`, `d`, `e`, `h`:** `PASS 0/0/0`, `SECURITY PASS` (`ironafs-client` owner/mount/tables, `ironafs-budget`, `ironafs-fuse`, `ironafs-vfs`, `ironafs-rx`, `ironafs-net`, `ironafs-clock`, `ironafs-time`, `ironafs-rx-lab` mount/parent/binaries, and `xtask` dependency, grant, and workflow-policy checks).
- **Part `f`:** `FAIL 0/0/2`, `SECURITY PASS` (crate roots, lab model and list program, and the shared test journal checker). Both minor findings are in `crates/ironafs-test-support/src/mount_journal/check.rs` (no shipped code): `claimed_write` (line 181) exempts `DeviceError` writes from serial ordering after a claim, and `Observation::Handed` (lines 128–134, 482–490) is still accepted after `Checking` starts the final check, though `docs/specs/first-read-only-mount.md` §5.2 forbids both orders. Both were repaired afterwards by `3250e140` (#673, part of #66).
- **Part `g`:** `FAIL 0/1/0`, `SECURITY PASS` (`xtask` seams and clock checks). Its one major claimed `crates/xtask/src/seams/clock/allowances.rs` and `manifest.rs` omit `clippy::restriction` from the lint groups that can lift `clippy::disallowed_methods`. Measured with the repository's toolchain (rustc 1.100.0): that claim is false, since with `#[allow(clippy::restriction)]` the warning still appears. A second reader, `gemini:gemini-4-neon-high`, then found a group that does lift the ban and was missing from the check's list: `clippy::default`. Nothing on `main` used it. `3250e140` (#673) added it to the check.

**What GLM had written itself.** No line of Rust in these nine changes was found to be GLM's. The records show a few of its words in two older contracts. One is the wake bound of the production network thread (`docs/specs/seams-and-scheduling.md` §5.4 point 9, with its open questions Q14 and Q19), which none of these merges implements. The other is the paragraph on crate names in ADR 0004 C4, which `xtask`'s dependency check enforces: part `h` contains that check, so part `h` does not count as an independent review.

**What this read covers:** the Rust files under `crates/*/src/` that these merges changed and that #664 left in place, without test modules, and the shared test journal checker. It was read-only: nothing was built or run for it. **What it does not cover:** the changed documents and review records, the unit and integration tests and their fixtures, the CI workflow files, and manifests and configuration.

## From now on

Before a review seat is assigned or credited, authorship is checked in `git blame` and in the records together, for the change and for every contract or design it implements or tests. Where a joint commit leaves the author open, independence counts as unproven.

## Review of this page

Class P: it changes what the project says about itself. `codex:gpt-6.2-sol` (`xhigh`, codex CLI) wrote none of it and checked it against the records and git. Its first read failed with one blocker (the page presented GLM's later read as a replacement for the missing reviews), its second passed with five minor points, and its third, on the final text, passed with three. These last three were fixed without another read. All findings are settled in the authors' own words. OpenAI's own credits are among those corrected here.

Written by gemini:gemini-4-neon-high and claude-code:claude-opus-5-6 for the maintainer.
