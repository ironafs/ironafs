<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Error-message sweeps for ironafs-cache, ironafs-rx and ironafs-config

Class I, [#233](https://github.com/ironafs/ironafs/issues/233), part of
[#220](https://github.com/ironafs/ironafs/issues/220) (the consistency
rescan).
Change: commit `8ffdbe9`, on base `d665f3a`, test files only. Patch SHA-256
`b5815955f4da694bb4625e40e9102e665de77c8a5a6caca6d9f548e55bb4f2dc`.
Main was merged into the branch at `9e96dbb` (base `5de3b52`) for the
reviews index.

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| Implementer | codex `gpt-6.2-sol`, high | `d665f3a..8ffdbe9` | Complete |
| Class I review and consistency pass | glm `glm-5.4`, high | `d665f3a..8ffdbe9` | PASS, one minor |
| Whole-change read (step 8) | glm `glm-5.4`, high, fresh session | `5de3b52..9e96dbb` | PASS, one minor |
| Fix of the whole-change minor | claude-code `claude-opus-5-5` (controller) | commit `12ebe93` | Fixed, recorded |

Quota headroom was not reported by either lane.

## What changed

- `ironafs-cache`'s `disk/tests.rs`: a `table!` macro generates every
  `DiskError` rendering with each nested `DiskOp`. The tests pin all 18
  strings exactly and sweep them for lowercase text without a trailing
  period and for distinctness.
- `ironafs-rx`'s `rpc/tests.rs`: the same for `RpcError`, `NotSent` and
  `NoReply`, 16 strings.
- `ironafs-config`'s `syntax/tests.rs` and `cell_name/tests.rs`: inventories
  of all 20 `SyntaxErrorKind`, 14 `Feature` and 8 `Expected` variants and
  the 9 `CellNameError` variants, each checked exhaustive by a match. They
  sweep 40 syntax diagnostics, the 14 standalone hints and the 9 cell-name
  errors for prose rules and distinctness. The two array variants may share
  their hint. Named cases check that quoted input keeps its case, and the
  end-of-file and end-of-line paths.

No production file changed.

## Findings and their dispositions

1. **Minor** (`origin: pre-existing`, `kind: consistency between parts`).
   The change named no departure from the sibling sweeps it reads like
   (`crates/ironafs-vfs/src/error/tests.rs`,
   `crates/ironafs-xdr/src/error/tests.rs`). The reviewer found each
   departure sanctioned by the issue's contract and failure cases, and asked
   only for the record. Fixed by naming them in **Departures** below and in
   the pull request description.

2. **Minor** (`origin: pre-existing`, `kind: correctness`), from the
   whole-change read. The cell-name sweep's `InvalidOctet` example used
   `b'!'`, which renders as `0x21`, with no hexadecimal letter, so its casing
   check could not catch a rendering in uppercase hexadecimal. Fixed in
   `12ebe93`: the example is `b'*'`, which renders as `0x2a`. The reviewer's
   suggested `b'\xff'` was not used: an octet above 0x7F is `NotAscii`, never
   `InvalidOctet`, so it could not be produced through the parser. Evidence,
   EXECUTED by the controller on 2026-11-29 (arm64 macOS): with the
   production format planted as `{octet:02X}`, the test
   `cell_name::tests::cell_name_error_messages_follow_prose_rules` passed
   with the old example and failed with the new one (exit 100, `uppercase
   prose in "cell name has byte 0x2A ..."`); with production restored it
   passed. The package's 105 tests, its Clippy with warnings denied, and
   `cargo fmt --all --check` passed.

## Departures from the sibling sweeps

1. **A prose checker instead of `message == message.to_lowercase()`.** The
   config diagnostics quote input, and a source position or an appended hint
   can hide an empty or duplicate body. The config sweep therefore isolates
   the diagnostic's prose and checks it with an allowlist
   (`define_config_prose_assertion!`). The sweep uses lowercase payloads, and
   quoted input keeping its case is pinned by exact strings in
   `unexpected_diagnostic_preserves_quoted_input` and
   `escape_diagnostic_preserves_quoted_input`.
2. **One test-only `#[macro_export]` shared by two test modules.** The
   siblings inline their sweeps. The two private config test modules share
   the casing allowlist through a test-only macro, so the change stays in the
   four files the issue names.
3. **No exact expected string per config variant.** The cache and Rx sweeps
   pin every rendering exactly. The config sweep relies on the adopted
   criterion (prose rules, distinctness, exhaustive inventories), as the
   issue's contract allows.

## Whole-change read

Step 8 applies because main was merged into the branch after the class I
review. Pins: target base `5de3b52`, pull request head `9e96dbb`, candidate
squash tree `e120926b0c21fb7597e82224cd64582fe2bf0745` (the head's tree). A
fresh GLM session read the whole substantive diff `5de3b52..9e96dbb`, the
four test files, and the sibling sweeps at the head, and returned PASS with
one minor (finding 2). It found every expected string, inventory and
exhaustive match in agreement with the production code, and each of the
three departures above deliberate and justified.

The step 3 re-check after the merge: `git diff d665f3a 5de3b52` touches no
file in `crates/ironafs-cache`, `crates/ironafs-rx`, `crates/ironafs-config`
or `docs/specs`; it changes the sibling sweep
`crates/ironafs-xdr/src/error/tests.rs` (four tests added by #229), which
the read compared at the head.

After the read, the only substantive change is the fix of finding 2, which
the stop rule closes as a minor fixed and recorded. This record and its
index row are review bookkeeping.

## Consistency

The class I review included the consistency pass at `8ffdbe9`. The
implementer's inventory, from `git diff d665f3a..8ffdbe9`:

- `disk/tests.rs`: `table!`, the generated `OPS`, `ALL` and
  `expected_message`, the two new sweeps, the expanded
  `disk_error_messages_are_fixed`, and `disk_op_names_are_distinct` reusing
  `OPS`.
- `rpc/tests.rs`: `VIA`, `table!`, the generated `ALL` and
  `expected_message`, the expanded
  `rpc_error_messages_name_the_side_of_the_send`, and the two new sweeps.
- `syntax/tests.rs`: `ERROR_POSITION`, `FIRST_DEFINITION`, `variants!`,
  `KINDS`, `FEATURES`, `EXPECTED` and their exhaustive matches;
  `diagnostic_kinds`, `render_diagnostic`, `diagnostic_body`; the shared
  `define_config_prose_assertion!` with `after_code_point`,
  `prose_is_lowercase` and `assert_prose`; and seven syntax tests.
- `cell_name/tests.rs`: `variants!`, `ERRORS` and its exhaustive match, the
  shared prose assertion, and the two cell-name sweeps.

It agrees with the sites the reviewer read.

## Evidence

- **EXECUTED by the implementer** (arm64 macOS, 2026-11-29, Cargo 1.100.0,
  Nextest 0.9.143, Cargo offline, on the tree whose diff is the patch above):
  `cargo fmt --all --check`; Clippy over all targets and the workspace with
  warnings denied and `--locked`;
  `cargo nextest run --workspace --retries 0 --no-tests fail` (1,223
  passed); `cargo test --doc --workspace` (57 passed); `reuse lint`. Each
  exit 0.
- **EXECUTED by the implementer**: an exact Nextest selection of the 13 new
  tests listed, then passed, exactly those 13. A second exact selection
  passed the three modified tests.
- **EXECUTED by the implementer**, red before green: 16 plants, each in a
  scratch copy of the base with the tests overlaid, failed their named test
  (exit 100) and passed once restored (exit 0). The plants covered: a
  changed string, an uppercase letter, a trailing period and a reused text,
  in both the cache and the Rx sweeps; an empty body, an empty hint, an
  uppercase word, a trailing period, a duplicate body and an empty
  `Expected` text in the config sweeps; and lowercased quoted input in both
  quoted-input tests.
- **CI**: the pull request's run on its final head, recorded in its
  description.

Written by claude-code:claude-opus-5-5 for the maintainer.
