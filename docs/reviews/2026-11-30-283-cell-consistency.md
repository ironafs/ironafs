<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Test cell: four consistency gaps share one source

Class I, closes [#283](https://github.com/ironafs/ironafs/issues/283).
The change is `crates/xtask/src/cell/` only (`definition.rs`, `ca.rs`,
`index.rs`, `install.rs`, `pin.rs` and their test modules), on base
`15e3f40`, commits `2a315b8` to `3187d80`. Written by Claude Opus 5.5 (a
Claude Code subagent, from the issue's brief); no other family's text is
in it.

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| First review, with the §3a consistency pass | `glm:glm-5.4` high, review mode, read-only, on a clone of the head | `15e3f40..3187d80` | PASS, no findings |

The lane log attests the served model, the effort, 71 turns and the check
code.

## Re-check

At `15e3f40`, after #266 landed, every claim of the issue's "Today" still
held; the line numbers had moved (site 1 `definition.rs:292-297` and
`:484-487`; site 2 `ca.rs:199-207`, `install.rs:283-287`, `pin.rs:247-255`,
`index.rs:147` and `:409`; site 3 `pin.rs:290-294` and `:400-402`; site 4
`install.rs:249-259`, called at `:490` and `:529-532`). The issue names two
`render_*` tests; there are now three, all run unchanged.

## What changed

- Site 1: `definition::authority(url)` reads a base's authority once; the
  snapshot check and `Snapshot::host` both call it, and `host`'s doc
  comment says what it relies on.
- Site 2: `Index::pool_file(package, version, architecture, filename)`
  looks the record up and tells its caller apart a missing record and
  another pool file (`index::Unbound { NoRecord, OtherPoolFile }`). Each
  caller keeps its own policy and errors: `ca::check_index` its size and
  SHA-256 equality, `install::sizes` its SHA-256 check and `PACKAGE_LIMIT`
  refusal, `pin::resolve` its `NoRecord` and per-field `RecordDiffers`.
- Site 3: `definition::architecture_independent(filename)`, on a private
  `file_arch` split out of `PackagePin::deb_arch`, is the one predicate
  for `check_shared` and `render`; `render` still requires the same pin
  for every architecture before it writes `all`.
- Site 4: `parse_dpkg_query(step, text)` takes the step's name from its
  caller, with no default; `install::list_packages` runs a listing step and
  reads it under the same name, as `archive::require_apt_config` does.

## Acceptance evidence

All EXECUTED by the implementer on the maintainer's machine (macOS) on
2026-11-30, and the last item also by the controller.

1. Sites 1 to 3, behaviour-preserving (coding standards rule 15): the two
   tests of existing behaviour are added first, in `2a315b8`:
   `parse_non_https_url_with_userinfo_reports_credentials` (an
   `ftp://user@host/x` base reports `CredentialsInUrl`) and
   `render_architecture_independent_pin_not_alike_for_every_architecture_is_written_per_architecture`.
   `cargo nextest run -p xtask --retries 0` with a filter selecting every
   test the issue names for sites 1 to 3 and the two new ones passed at
   `2a315b8` (19 tests, exit 0) and at `3187d80` (21, the site 4 tests
   added, exit 0), with no test edited. With the old `host` extraction
   planted into the snapshot check, the new site 1 test failed as the
   issue's failure case predicts (`Malformed` instead of
   `CredentialsInUrl`); the plant was reverted.
2. Site 4, a fix: `install_unreadable_installed_listing_reports_its_step_and_line`
   drives `install` with a "list installed packages" step that prints an
   unreadable line. At `834ca4a` it fails (exit 100: it reports step
   `dpkg-query`, line 11); at `3187d80` it passes, with
   `parse_dpkg_query_bad_line_reports_unexpected_output` updated to pass
   and assert its step's name.
3. `cargo xtask check` at `3187d80`: exit 0, 1,460 tests, by the
   implementer and again by the controller; `cargo fmt --all --check` and
   `cargo clippy --all-targets --workspace` clean.
4. This review, recorded here.

## Consistency pass

GLM's pass inventoried every changed site and its siblings and found no
gap in the change. It confirmed two siblings left to [#284](https://github.com/ironafs/ironafs/issues/284)
(gap 9), outside this issue's scope: the `ca-package` line's own
`_all.deb` test (`Parser::ca_package`, `definition.rs:625`), which is the
same test as `architecture_independent`, and the stem split in `printed`
(`pin.rs:184-189`). #284's gap 9 names `pool_arch` as the shared reader;
with this change landed, `architecture_independent` is also there to use.
It noted that `Resolved::architecture` is now read only by its derived
`PartialEq`, as `Resolved::size` already was; the lint gate passes.

## Departures

- `Snapshot::host` now differs from before only for a base without
  `https://`, which the pin-file reader never accepts.
- No unit test of `Index::pool_file` itself: its callers' existing tests
  cover it, as rule 15 allows for a behaviour-preserving refactor.

```text
Class: I
Assisted-by: claude-code:claude-opus-5-5
AI-Reviewed-by: glm:glm-5.4
```

Written by claude-code:claude-opus-5-5 for the maintainer.
