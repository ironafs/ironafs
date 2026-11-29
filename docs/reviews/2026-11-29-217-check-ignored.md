<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# xtask check-ignored: prove coverage for ignored tests

Class I, [#217](https://github.com/ironafs/ironafs/issues/217).
Branch `m2a-217` is based on `m2a-232` at `93a4b80`, which in turn is
based on `m2a-218`. The change's own range is `93a4b80..HEAD`, starting
with `e4f93a6`, followed by fix round 1 at `608e699` and fix round 2 in
this record's commit.

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| Implementer | codex CLI `gpt-6.2-sol`, effort unrecorded | `93a4b80..HEAD` | Complete |
| Class I review and consistency pass, slice 1 | glm `glm-5.4`, high | `93a4b80..e4f93a6` | PASS, 2 minors |
| Class I review and consistency pass, slice 2 | glm `glm-5.4`, high | `93a4b80..e4f93a6` | FAIL, 1 major and 2 minors |
| Fix round 1 verification, slice 1 | glm `glm-5.4`, high | `e4f93a6..608e699` | PASS, 0 findings, confirmed all five fixes |
| Fix round 1 verification, slice 2 | glm `glm-5.4`, high | `e4f93a6..608e699` | PASS, 6 entries, 5 fixes confirmed (3 marked major and 2 minor) and 1 new minor |

The four GLM runs reported no quota headroom. The slice 2 verification
marked the two slice 1 findings major when confirming their fixes. Their
original severities are recorded below. Both verifications were by source
inspection.

## What changed

`cargo xtask check-ignored` inventories ignored workspace tests by package,
test binary and qualified name. It proves a route from a reachable CI
selection on a target that compiles the test. It also proves child-only
coverage by matching a selected parent on the same target to a launch of
the exact child name and role. It reports the identities, their routes and
any selection or condition it could not resolve for the proof. The three
child-only tests in `ironafs-os` now name their parents in their ignore
reasons. The local `check` batch and CI run the live check and its self-test.
CI prints both logs, checks the command statuses and checks the summary
and each expected plant by name.

## Findings and their dispositions

1. **Minor, slice 1** (`origin: initial implementation`, `kind: correctness`).
   A “literal in a match guard” could be credited as a child role. Fixed in
   `608e699` by tracking pattern, guard and body in `child_roles`. GLM
   traced the `child role only in a match guard` plant to spurious credit
   at `e4f93a6` and to a missing-launch refusal at `608e699`.
2. **Minor, slice 1** (`origin: initial implementation`, `kind: contract`).
   `select` called `available` “for every test matched by every invocation”
   and refused unresolved cfgs and required features on unrelated tests.
   Fixed in `608e699`. `Direct::check` identifies named parents and reports
   unresolved availability only for them and ignored tests. GLM traced the
   clean fixture's non-ignored `feature_gated` lib test and `requires_std`
   bin test to a refusal before the fix and the expected mappings after it.
   The `feature-gated child parent` plant is rejected on both revisions.
   It guards against over-relaxation by requiring a refusal for a named
   parent. The clean fixture distinguishes the two revisions.
3. **Major, slice 2** (`origin: initial implementation`, `kind: correctness`).
   A literal `for` loop's “`done` closes a block it never opened.” Fixed
   in `608e699` by tracking each loop's kind and closing only that loop.
   GLM traced `literal loop inside a shell conditional` and `literal loop
   inside an unproved loop` to over-credit before the fix and refusal
   after it.
4. **Minor, slice 2** (`origin: initial implementation`, `kind: correctness`).
   “`export NAME=value` is treated as an opaque command,” allowing a
   selection to be credited on the wrong target. Fixed in `608e699` by
   reading exported assignments. GLM traced `exported build target` to
   credit on the GNU host before the fix and an unresolved selector on
   the specified musl target after it.
5. **Minor, slice 2** (`origin: initial implementation`, `kind: correctness`).
   In a simple brace group, “the terminating exit is not recognised.”
   Fixed in `608e699` for a top-level `{ exit …; }` or `{ return …; }`.
   GLM traced `command after a brace group exits` to spurious credit
   before the fix and an unselected test after it. It also checked that
   backgrounding the group leaves the following command reachable.
6. **Minor, slice 2 verification** (`origin: introduced by fix round 1`,
   `kind: contract`). “A bare `export NAME` (no `=value`) in a selecting
   step now returns `unsupported shell export for test selection`.” Fixed
   in this record's commit. The shell reader records the value as unproved.
   An unused name leaves selection unaffected. A read through a shell
   expansion or an implicit selection setting still requires proof. The
   clean fixture covers the accepted case and the two bare-export plants
   cover a referenced filter variable and the implicit build target.

## Consistency

The [§3a pass](../workflow.md#3a-reuse-and-consistency) was split across the
two seats. Slice 1 covered the Rust test inventory, cfg and selection proof,
child launch recognition, CLI and batch wiring, metadata and the three
`ironafs-os` ignore reasons. The inventory extends the shared
`metadata::load` target reader with Cargo's `test` flag. It uses
`rust_source::read_with_source`, and the source and child readers share
`ident`, `matching` and `punct` and the local `function_body` and `literal`
helpers. The cfg path uses the `check-os` allowlist's `read`, `print_cfg`,
`parse_cfg` and `accepts` with the pinned compiler. The CLI reuses
`parse_self_test` and the batch uses the other checks' live/self-test loop.

Slice 2 covered the workflow and shell readers, CI steps and fixtures.
`workflow` supplies eligible rows and passes their scripts to `shell`.
The shell reader reuses `invocations` inside the namespace shell and shares
`cargo_args` between nextest and the Cargo invocation that identifies the
libtest executable. The self-test uses `fixture::Fixture`, `fresh_dir` and
`remove_dir`, then calls the live `inspect` path on the clean and planted
inputs. Both CI steps follow the sibling test-and-log steps by saving the
command status, printing the log and checking the status before the output
assertions. The verification seats reread the affected proof and reader
sites and their fixtures. Round 2 also shares the existing selection
environment refusal list between the workflow and shell readers.

## Residual gaps noted by GLM

These cases predate the verified fixes. Fail open means the checker can
credit coverage with insufficient proof. Fail closed means it can withhold
credit or report a refusal.

- A registry target missing the Cargo metadata `test` field would fail
  closed in the shared loader, affecting every user of that loader. The
  executed live check confirms that the current resolved graph parses.
- `rustc --print cfg` can miss `proc_macro` for a proc-macro target, failing
  closed on a positive gate or open on a negated one. Default
  `debug_assertions` and `panic` can differ from the build profile, so
  either direction is possible for those gates too.
- The `--tests` model covers integration binaries only, so omitting lib
  and bin unit tests fails closed. `Target.test` is consulted for default
  selection only. Explicit `--lib`, `--bin` or `--test` could fail open if
  nextest skips a target with `test = false`. GLM left that tool behaviour
  unverified.
- A command followed by `|| exit` can fail open if the command fails and
  the shell exits. Compound brace groups can fail open when exit follows
  another operand, when exit itself is followed by `&&` or `||`, or when
  the closing brace has a redirect.
- Assignments or `export NAME=value` following `&&` are not persisted.
  `declare` and `local` assignments are opaque. These forms can fail open
  when a subsequent command is credited on the wrong target.
- The reader does not inspect nextest profile settings. A profile that
  changes ignored-test mode or filtering can fail open by narrowing the
  real selection, or fail closed by broadening it. The current `ci`
  profile has no such override.
- A reassignment of `markers` between the filter construction and the
  nextest invocation can fail open by crediting later names, or fail
  closed by losing names from the earlier list. The live workflow has no
  such reassignment.
- An undefined matrix key becomes empty, as in GitHub expressions. A
  typo in a `!=` condition can therefore pass, which fails open against
  the requirement to refuse unresolved conditions. Workflow forms outside
  the supported indentation, runner labels or events fail closed.
- A child match pattern literal followed by `if` is omitted, a fail-closed
  under-credit. The current children use plain literals or or-patterns.

## Evidence

- **EXECUTED by the implementer**, macOS arm64, 2026-11-29, Cargo offline.
  With the new clean fixture on the `608e699` implementation,
  `cargo xtask check-ignored --self-test` exited 1 with `unsupported shell
  export for test selection` in `matrix / Single`. With the fix in this
  record's commit, the clean fixture matched all expected routes and both
  new plants were caught.
- **EXECUTED by the implementer**, same date and machine, on the fixed
  tree. `cargo nextest run -p xtask` ran 542 tests in one binary, with 542
  passed and 0 skipped. `cargo xtask check-ignored` reported
  `check-ignored: 13 ignored tests covered by 6 selecting steps and 3 child roles`.
  `cargo xtask check-ignored --self-test` caught 32 plants. Each exited 0.
  `cargo fmt --all --check` and `cargo clippy -p xtask --all-targets` with
  warnings denied also exited 0.

## What stays open

- CI on the pull request's final head.
- Landing depends on the coding-standards amendment on
  `standards-fuzz-scope`, still pending. Under that amendment the checker's
  readers consume checkout files within one trust boundary. They require
  property tests or independent fixtures, with no fuzz target. The
  self-test exercises the independent fixtures through the live checker.

## Credit

```text
Assisted-by: codex:gpt-6.2-sol
AI-Reviewed-by: glm:glm-5.4
```

Both slice verifications passed after fix round 1. The remaining minor
was fixed in round 2 as recorded above.

Written by codex:gpt-6.2-sol for the maintainer.
