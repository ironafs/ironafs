<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Stage A Miri measurement prequalification review

Class S, [#282](https://github.com/ironafs/ironafs/issues/282). The approved
design amendment is `cccf5a72500a` against base
`121265617d2ab9ff4247c4301160169f836f089c`. The reviewed substantive
code head is `97dd5901bc215659f6c6f26abc98754b4b380e93`, tree
`6c39d35b93af1e4a6d651e69f400f3dfd40ebd65`. The measurement branch is
local and no Miri qualification or hosted probe has run.

## Scope and consistency

The separate `stage-a-miri.yml` workflow and its byte-identical template
define 30 jobs: five synthetic selectors, two interpreted targets, and
three phases. The source delta, catalog, runner, receipt parser, offline
comparison, four Python test modules, selected manifests, fixture README,
and REUSE declaration form one measurement payload. All 30 selected
manifests were checked as synthetic `stage-a-fixture` inputs. The ordinary
`.github/workflows/ci.yml` remains byte-identical to the pinned base.

The runner reuses the Stage A bounded file and JSON readers, source archive
snapshot, and Git scope. The Miri-specific parser and comparison are
separate because an interpreted isolation abort has different completion
rules from the A1 native probes. The 30 selected manifests have one form
per selector, target and phase; the workflow's matrix and receiver bind
each form to its hosted event. No production Rust or ordinary Miri CI
setting changes in this payload.

## Independent review chain

| Reviewed head | Eligible code and security results | Disposition |
| --- | --- | --- |
| `ae9cd4f` | First code review failed: one major, three minor. | Launch and evidence binding required fixes. |
| `a2b31b4` | GLM high failed: one major, four minor. DeepSeek max failed: one major, one minor. An extra Opus review failed: two major, four minor. | Native and interpreted output ordering, toolchain manifest, environment and cleanup were corrected. Opus is extra because Anthropic contributed retained design text. |
| `bd03f9c` | DeepSeek max failed: two minor. | The Git configuration test was strengthened. The future Cargo-config concern does not apply to the fixed base's alias-only config. |
| `fc7e927` | GLM high passed: zero findings. | A local pinned-Miri observation then exposed a diagnostic-parser false negative. |
| `6f1eccc` | GLM high and DeepSeek max code fix verifications passed: zero findings. GLM max first security review failed: one blocker, three major, two minor. | Launch integrity and post-trial source binding needed a scoped security fix. |
| `ba298a6` | GLM max security fix verification passed: zero findings. DeepSeek max code fix verification failed: two major, two minor. | GCC subprogram routing and Rustup install overrides remained open; two tests were too weak. |
| `97dd590` | GLM max security fix verification passed: zero findings. DeepSeek max code fix verification passed: zero findings after resuming the same capped session and nonce. | No confirmed code or security finding remains open for prequalification. |

The last verified security blocker and major count fell from four at the
first security read to zero after the scoped launch fixes. The two major
code findings at `ba298a6` narrowed to compiler subprogram routing and
the Rustup install boundary; both were verified closed at `97dd590`.
The owner authorized multiple #282 fix rounds if a round failed during
the December 3 overnight work. No Gemini Carbon review was dispatched
after the owner asked to preserve its quota.

## Security finding dispositions

- GNU tar accepts `TAR_OPTIONS`, including executable checkpoint actions
  ([GNU tar options](https://www.gnu.org/software/tar/manual/html_section/using-tar-options.html),
  [checkpoints](https://www.gnu.org/software/tar/manual/tar.pdf#page=62)).
  The job clears it before any external tool, and the Python gate rejects
  its presence before source extraction.
- Rust's default GNU linker uses `cc` as its driver
  ([rustc options](https://doc.rust-lang.org/rustc/codegen-options/)); GCC
  also reads `GCC_EXEC_PREFIX`, `COMPILER_PATH`, and `LIBRARY_PATH`
  ([GCC environment](https://gcc.gnu.org/onlinedocs/gcc/Environment-Variables.html)).
  The job pins a three-directory PATH; the install step rejects compiler
  overrides before Rustup; the receiver requires the same PATH and
  `/usr/bin/cc` before compiling the native controls or interpreted test.
- Rustup honors `RUSTUP_DIST_SERVER` before the later Python gate
  ([Rustup environment](https://rust-lang.github.io/rustup/environment-variables.html)).
  The install step now rejects every ambient `RUST*` and `CARGO_*` name
  except its fixed homes before it invokes Rustup. The workflow pins those
  homes at job scope. GitHub makes job environment values available to all
  steps ([workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax)).
- The job empties loader variables before checkout and removes them before
  Rustup or Python launches. The receiver rejects any remaining loader
  override. A binary already replaced inside the trusted hosted runner's
  fixed system paths is outside this in-process measurement's trust
  boundary; hashing the same suspect binary inside that runner would not
  establish authenticity.
- The interpreted command checks the same Git source snapshot before and
  after its child exits, before parsing any trial output. The workspace
  Cargo config in the pinned base contains only an `xtask` alias. A
  hypothetical future base config cannot affect this fixed-base run.

## Acceptance evidence and remaining venue facts

The new launch test failed on `TAR_OPTIONS` before `ba298a6` and passed
afterwards. Before `97dd590`, the focused tests failed on accepted
`GCC_EXEC_PREFIX` and Rustup distribution overrides. The final install
test proves a clean fake Rustup invocation occurs and each forbidden
override prevents that invocation. Removing either the HOME pin or the
post-trial snapshot check in separate scratch clones makes its specific
regression test fail with `RunnerError not raised`; both pass on the
unchanged reviewed tree.

At `97dd590`, 33 focused Python tests passed, `cargo xtask check` exited
zero, `actionlint` accepted the Miri workflow, `reuse lint` covered all
670 files without an error, the active workflow matched its template,
`git diff --check` was clean, and the outgoing patch's credential-pattern
scan had zero hits. A local pinned-nightly Miri run on macOS emitted
numbered frames and ranged source locations that the parser accepts;
that observation is not a Linux hosted qualification receipt.

The Ubuntu 24.04 runner's effective PATH, home and system-tool layout,
installed nightly, exact Miri diagnostic shape, and event fields remain
venue facts. If any differs, the receiver fails closed and the affected
selector remains **MISSING**. The approved amendment also leaves the
unsupported selector variants MISSING. No `can (EXECUTED)` or `cannot
(EXECUTED)` Miri result is assigned here. Hosted qualification needs a
separately approved dispatch and private receipt assessment. The
workflow's whole-change read remains a merge gate under `docs/workflow.md`
§3 step 8; this draft measurement branch is not proposed for merge.

Written by codex:gpt-6.2-sol for the maintainer.
