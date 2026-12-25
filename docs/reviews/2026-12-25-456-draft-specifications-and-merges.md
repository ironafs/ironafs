<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Code on a draft specification: it merges on reviewed sections, and it does not ship (#456)

Class S: the rule decides what may merge into the decoders of untrusted input. Refs [#456](https://github.com/ironafs/ironafs/issues/456), which stays open: how a specification becomes `reviewed` is not decided here.

`claude-code:claude-opus-5-6` wrote the text and this record.

Base: `7098942a10568b6e2d29c7bf0ba99f879f8171b1`.

## What changes

[The specifications' README](../specs/README.md), "Status": code that implements a `draft` specification was not to merge, except a spike. Now it merges when the sections it implements, and those they rest on, have passed every seat of their class as they land, with no finding open, and it does not ship until the whole specification is `reviewed`. The other gates stay.

These texts named the old rule or relied on it. `directory-format.md` and `volume-incarnation.md` now cite ADR 0004, C6, point 3, which is the gate that holds them. `local-ipc-windows.md`, Q4, now blocks the merge itself, because it contradicts a Firm line of the ADR. The register's row E77 now holds further code too. The research note on the spike no longer quotes the old sentence. `testing.md`, 5.5, now has the check before a build or a crate is handed out. The wire-format skill puts the specification, and its review, before the code. The README's sentence on review before code speaks of sections, and a record moves a specification out of `draft` only when it covers every section. The README and the template keep section numbers once merged code cites them; the same sentence in the specifications themselves is weaker and stays.

## Why

- At the base, 22 of the 23 specifications are `draft`, `test-cell.md` being the other. Two attempts to write the rule by which one leaves `draft` failed their reviews and are parked (#456).
- So the old rule stopped code also where the sections it implements have a review record and no fact is missing.
- What the old rule protected is that no code rests on text that nobody reviewed. The new one keeps that, per section.
- There is no release yet. Whoever builds `main` runs what is merged, so review before the merge stays the protection.

## Departures under the old rule

The rule was not kept. After the plan's order of 2026-11-28 (#41), which repeated it, at least these merged code that implements a draft, and none names the rule: `47b6f7f3` (events), `44e3d530` and `5de3b526` (XDR), `60bf0262`, `b1f0e343` and `97f2ef5c` (configuration), `50859e62` and `05b46b54` (the crypto crate), `5d946ba8` (#475, the contract's values) and `6f362e30` (the scripted core). The list leaves out the simulator, the tools and what merged before that date. #457 owes the full one, with the state of each section. None of this code ships before its whole specification is `reviewed`.

## Reviews

| Round | Seat | Read | Verdict |
|---|---|---|---|
| 1 | `gemini:gemini-4-neon-high`, uncalibrated on IronAFS | the first text (any draft could carry merged code) | FAIL 2/4/1 |
| 2 | `gemini:gemini-4-neon-high`, as above | 60bc106d, the present form | FAIL 3/3/0 |
| 2 | `glm:glm-5.3` at max, uncalibrated on IronAFS | 60bc106d | FAIL 1/1/4 |
| 3 | `gemini:gemini-4-neon-high`, as above | 3e81ebb0, the fixes | FAIL 0/2/3 |
| 3 | `glm:glm-5.3` at max, as above | 3e81ebb0, the fixes and the whole change | PASS 0/0/2 |
| 4 | MISSING | the fixes of round 3, with a security review | MISSING |

Round 1 changed the rule: only reviewed sections may carry merged code. Its proposal to correct wrong code in the same pull request is in; its list of departures is in the section above.

Round 2, by what was done:

- **Fixed:** the review covers the text as it lands; every seat of the class counts, the security review included; sections that the implemented ones rest on count too; a record that covers some sections does not end `draft`; the sentence on review before code; row E77; stable section numbers; the check in `testing.md`; this record's counts and its claim about the FUSE codec and the contract crate, which is removed.
- **Not taken: sections must be on `main` before the code.** Every seat reads the sections as they land, again after any change to them, so an order of pull requests adds no reader.
- **Not taken: a tracked map from crates to specifications now.** The review records name the sections, and #457 owes the full list. The tier before a release is where a missing entry stops something.
- **Not taken: `main` itself as a shipped build.** The repository tells a reader how to build `main`, as before this change. The review before the merge protects that reader.

Round 3. Fixed: a section changed after its review is read again by every seat, however small the change; the security review is asked for in class S and R only; a published crate counts as shipped, and the check in `testing.md` comes before anything is handed out; the wire-format skill puts the specification's review before the code; one commit in the list above merged no code and is out. GLM asked for the security review and for the convergence note below.

Round 4, Gemini. Fixed: whoever reviews the code reads a changed section again too, and the code against it; the wire-format skill no longer puts the specification under "in the same commit"; this record's list of changed texts, its labels and the convergence note, which said that round 3 asked about single words only.

**Convergence** (blockers, majors, minors; every finding but the ones named "not taken" was confirmed and is fixed):

| Seat | Round 1 | Round 2 | Round 3 | Round 4 |
|---|---|---|---|---|
| Gemini | 2/4/1 | 3/3/0 | 0/2/3 | 0/3/2 |
| GLM | - | 1/1/4 | 0/0/2 | MISSING |

Fix round 2 brought in two of Gemini's five findings of round 3 (the security review asked of every class; the reach of "ships") and a wrong claim about the workflow in this record. Of round 4, one major is in the rule and was there since round 2; the other two majors are this record's own statements. The findings went from what may merge, to who reads which text, to one missing reader and this record. All are consistency or contract findings; none asks for a mechanism.

The fixes after rounds 3 and 4 are past the second. `docs/workflow.md`, section 3, step 7, wants the owner's permission for each change by name. The controller did not ask: on 2026-12-24 the owner left the decision to it for every change, "if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else". That is a departure from the step's words, and the owner sees it before the merge. The controller went on because the blockers were gone and each fix was a sentence. The effort of the Gemini seats is part of their model id; quota headroom was not reported.

## Checks

`cargo xtask check` at 60bc106d: exit 0. The last text: MISSING.
