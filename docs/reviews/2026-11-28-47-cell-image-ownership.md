<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Test cell: remove only base images the run pulled

Class I, part of [#47](https://github.com/ironafs/ironafs/issues/47).
Review range `d665f3a..e4eece3` (commits `daea7e5`, `67b42d0`, `e4eece3`).
Patch SHA-256 `140b191541df0ad430a46dffb9b30e5de138c77030e2a831ed11683d42039f5f`.

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| Implementer | claude-code `claude-opus-5-5` | `d665f3a..e4eece3` | Complete |
| Class I review and consistency pass | glm `glm-5.4`, high | `d665f3a..67b42d0` | PASS, three minors |
| Verification of the fixes | glm `glm-5.4`, high (same session) | `67b42d0..e4eece3` | PASS, zero findings |

## What changed

Before any pull, the cell inspects the exact repository and platform-digest
reference. A present image of the expected platform is reused and never
recorded or removed; another platform stops the run. Only the engine's "no
such image" answer counts as absent; any other answer stops the run without
pulling. For an absent image, ownership is recorded before the pull, so an
interrupted run's teardown still removes it; a record that cannot be written
is dropped and nothing is pulled. A state row written before ownership was
tracked is never passed to the engine: teardown reports it and keeps it, and
an explicit forget drops it so the run directory can go. The inspect answer
must be exactly one `os/arch` line. The fake engine gains a strict mode, used
by the archive, install and pin tests.

## Findings and their dispositions

1. Minor: a row of unknown ownership could never be cleared, so its run
   directory was never removed. Fixed in `e4eece3`: `down` takes
   `Unknown::{Keep, Forget}`; `Forget` drops the row without ever naming its
   digest to the engine, tested by
   `down_forgets_an_image_of_unknown_owner_only_when_told`.
2. Minor: the engine behaviour the ownership rules rest on was presented as
   fact. Fixed in `e4eece3`: the doc comments state each assumed fact as not
   yet observed on a venue, and the inspect reader refuses anything but one
   `os/arch` line (eleven malformed answers tested).
3. Minor: the sibling install and pin tests used the lenient fake. Fixed in
   `e4eece3`: they use the strict fake with every step scripted, and a new
   test drives `cell pin` end to end with one cached and one absent base.

## Consistency

The reviewer inventoried `cell.rs` (`Failure`), `cell/archive.rs`
(`Presence`, `base_presence`, `platform_line`, `prepare`), `cell/state.rs`
(`Object` and its methods, `State::record`, `State::load`, `teardown`,
`down`, `Unknown`) and the five test modules. The new code reuses the
existing runner seam and state file; no second reader of engine output was
added.

## Evidence

- **EXECUTED** on arm64 macOS, Rust 1.100.0, at `e4eece3`:
  `cargo fmt --all --check`, workspace Clippy with warnings denied,
  `cargo nextest run --workspace --retries 0 --no-tests fail` (1,231 passed),
  `cargo test --doc --workspace`, `reuse lint` and `cargo xtask check`, each
  exit 0.
- **EXECUTED.** Red before green: the ownership tests failed against the old
  code (10 of 16), the warm-cache case showing a `remove image` step; the
  state rules failed with the old behaviour restored (4); the forget test and
  the empty-line inspect answer failed before their fixes.
- **MISSING.** The engine facts the rules assume (inspect output fields and
  form, the "no such image" wording and exit status on Docker and Podman,
  removal by digest across aliases), and cold and warm runs on a dedicated
  engine, stay owed under #47.

Written by claude-code:claude-opus-5-5 for the maintainer.
