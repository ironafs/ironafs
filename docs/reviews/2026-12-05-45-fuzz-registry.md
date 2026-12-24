<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: the fuzz registry and its checks (#45)

Issue [#45](https://github.com/ironafs/ironafs/issues/45). Class I. It
adds `fuzz/decoders.tsv`, the registry of fuzz decoders, OS sites and
target bounds; `cargo xtask check-fuzz-manifest`, which reconciles the
registry with the source; registry-driven `-max_len` bounds in `cargo
xtask fuzz`; and both checks in CI's lint job and in `cargo xtask
check`. Its contracts are `docs/specs/testing.md` D9 and 5.5, point 5
(#245), and the appendix of
[ADR 0008](../adr/0008-os-validator-fuzz-targets.md) (#246). All ten
prerequisites, #245 to #254, are closed. The branch starts from `main`
`343e00ab`.

## The change

- **Commits**, all written by `claude-code:claude-opus-5-5`:
  `803737e7` (the registry), `fb1df3a4` (the checks and the replay
  bounds), `2a1556b4` (CI and `xtask check`), `8f30e4fd` (the specs'
  status text), `796518f8` (two facts about the vendored engine crates)
  and `707e2db0` (the review's fixes).
- **The registry.** One row per line, tab-separated, of four kinds:
  `crate` (each workspace member as `decoders`, `sites`, `none` or
  `tooling`, with a reason for the last two), `decoder` (crate, source
  path, item, target), `site` (each implemented OS site, with its target
  or `none` and ADR 0008's reason) and `target` (each fuzz target's one
  bound, `cap N` or `fixed_width N`). Any line it cannot read exactly is
  refused with its line number.
- **`check-fuzz-manifest`** fails on:
  - a workspace member without exactly one `crate` row, or the reverse;
  - a `decoders` crate without a decoder, or a decoder in another crate;
    any `sites` crate other than `ironafs-os`;
  - a decoder whose source file is not tracked or has no `pub fn <item>`;
  - an implemented site in `crates/ironafs-os/sites.json` without its
    row, or the reverse;
  - a site row whose target, reason or bound differs from ADR 0008's
    appendix;
  - a target not registered in `fuzz/Cargo.toml`, a decoder target not
    named `<crate>_…`, a site target not named `ironafs-os_…`;
  - a registered target with no `target` row, or with none or several
    decoder or site rows;
  - a target source other than `fuzz_targets/<target>.rs`, an untracked
    source, an empty or untracked seed directory, or a seed directory
    for no target;
  - for `cap N`, no seed of exactly N or N+1 bytes, or a longer one; for
    `fixed_width N`, no seed of exactly N bytes, or a longer one (D9).

  On success it prints the census. Its self-test plants each failure and
  each grammar refusal, 60 cases, in a planted git repository, and runs
  the same judgement as the real check.
- **`xtask fuzz`** takes each target's engine limit from its bound
  (N+1 for `cap N`, N for `fixed_width N`), always passes `-max_len`, and
  refuses a target without a bound. The two-row table it replaces
  covered XDR and configuration syntax only.
- **Text.** testing.md 10.6's fuzz row now lists these checks as
  implemented. The scheduled run lines, their manifest check and the
  timeout budgets stay #75's. The clauses in `xdr.md`, `config-syntax.md`,
  `fuse-codec.md` and `vfs-contract.md` that called each bound "pending
  #45" now say it is in the registry. Two facts that #45's comment of
  2026-11-23 found wrong are corrected after re-checking the locked
  crates. `libfuzzer-sys` 0.4.13 bundles 56 files under `libfuzzer/`: 55
  carry `Apache-2.0 WITH LLVM-exception` and `README.txt` has no
  licence header (`docs/reviews/2026-11-21-m2a-45-fuzz.md`). `getrandom`
  0.4.3's build script reads `CARGO_CFG_SANITIZE`, emits the
  `getrandom_msan` cfg and runs no compiler (`fuzz/deny.toml`, with its
  copy in `check-fuzz-deny`'s named entries).
- **What the checker cannot see.** It does not discover a decoder that
  no row declares, and it does not show which decoder a target drives
  within one crate. testing.md 5.5, point 5 and section 9's O47, point 3
  row give both to the controller and the non-author consistency
  reviewer: before merge, they account for every added, changed and
  removed decoder against the registry.

## The census at the head

```
check-fuzz-manifest: 13 crates, 5 decoders, 10 sites, 9 targets with 65 tracked seeds reconcile with fuzz/decoders.tsv
```

| Kind | Rows |
|---|---|
| Crates | `decoders`: config, fuse, vfs, xdr. `sites`: os. `none`: cache, cli, crypto, rx, time. `tooling`: bans-canary, test-support, xtask |
| Decoders | config `parse` and `new`, fuse `decode`, vfs `decode`, xdr `decode_traced` |
| Sites | as ADR 0008's appendix: four with targets, six `none` |
| Targets | config_cell_name `cap 254`, config_syntax `cap 262144`, fuse_codec `cap 4096`, os_clock `fixed_width 18`, os_fdpass `cap 63`, os_peercred `fixed_width 41`, os_statvfs `fixed_width 16`, vfs_name_linux `cap 255`, xdr_decode `cap 256` |

## Evidence

- EXECUTED, macOS 27.2.1 arm64, 2026-12-05, at `707e2db0`:
  - `cargo fmt --all --check` and `cargo clippy --all-targets --workspace`
    passed with no warnings.
  - `cargo --locked xtask check-fuzz-manifest` passed with the census
    above. Its `--self-test` passed: the clean case passed and all 60
    planted cases failed as planted.
  - `cargo --locked xtask fuzz --self-test` passed.
  - `cargo nextest run -p xtask --retries 0`: 759 passed.
  - `cargo --locked xtask check`: exit 0, 1,518 tests passed.
- EXECUTED, macOS, at `796518f8`, with `nightly-2026-11-01` and
  `cargo-fuzz 0.13.2`: `cargo --locked xtask fuzz` ran 65 seeds of 9
  targets clean, each target with `-max_len` from its bound.
- EXECUTED by the controller on the real tree at `796518f8`. Each of
  these edits failed the check and passed once undone:
  - deleting the `ironafs-os_peercred` target row (3 violations: the
    row, the manifest and the seed directory);
  - setting its bound to `fixed_width 40` (3 violations: the appendix
    and both D9 seed-length rules).
- EXECUTED by the implementer, red and green, for fix 1 below: with the
  reporting line removed, the self-test failed on the new planted case.
- CI on the pull request supplies the hosted Linux evidence: the lint
  job's two new steps, and the fuzz job's `xtask fuzz` on x86-64 and
  arm64, now with every target's bound.

## Design review, before code

The design was a private draft written by the controller
(`claude-code:claude-opus-5-5`).

| Round | Seat | Served model, effort | Input | Verdict |
|---|---|---|---|---|
| 1 | Design | `deepseek:deepseek-flash`, high (uncalibrated on IronAFS) | design v1, at `343e00ab` | FAIL: 2 blockers, 5 majors, 4 minors |
| 2 | Verification at the finding seat | `deepseek:deepseek-flash`, high | v1 to v2 | 9 of 11 fixed, 2 partly; 1 new major, 2 new minors |
| — | Refutation of one deferral | `codex:gpt-6.2-sol`, high, read-only (codex CLI) | v3 | STANDS |

The first round's findings, all `origin:` design v1:

- The grammar rejected its own rows that carry no reason (blocker;
  `kind:` contract).
- The target check rejected the six `none` site rows (blocker; `kind:`
  contract).
- The XDR row named `decode`, but the target drives `decode_traced`
  (major; `kind:` correctness).
- Nothing tied a decoder or site to its own target (major; `kind:`
  missing mechanism).
- The existing manifest reader returns no `[[bin]]` paths (major;
  `kind:` correctness).
- The design did not state the activation condition (major; `kind:`
  contract).
- One citation was wrong (major; `kind:` other).
- Minors: a weak text anchor, wording of the two facts, unplanted
  self-test inputs, and `ironafs-os` not required to be the `sites`
  crate.

v2 fixed each.

The verification's new findings, all `origin:` design v2:

- Changing the existing reader's type would break its tests (major;
  `kind:` correctness).
- The anchor wording was wrong for methods (minor).
- The REUSE coverage of a `.tsv` header was not established (minor).

v3 adds a separate path reader, reconciles the site rows with ADR
0008's appendix (the partly fixed pairing finding), requires the census
to pass at the pull request's head (the partly fixed activation
finding), words the anchor exactly and labels the file in `REUSE.toml`.

The remaining part of the pairing finding is which decoder a target
drives within one crate. It is left to review. A refutation seat from a
family that wrote none of the design and did not raise the finding
upheld that deferral: section 9's O47, point 3 row gives the comparison
with production source to the review. Its one note, a stale sentence in
the design, was corrected before code.

## Code review

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | First reviewer, with the consistency pass | `deepseek:deepseek-flash`, high (uncalibrated on IronAFS) | `343e00ab..796518f8` | PASS, two minor findings |

DeepSeek wrote none of the change. The run read a frozen clone with the
design inlined, and it read every changed path: the diff for the docs,
`git show` for the new modules. It passed the lane's gate (served model,
completion, nonce echoed) and ran off-peak. The lane reports no quota
headroom ("not reported").

Departure: `docs/workflow.md` §2 puts GPT read-only or GLM first for
Claude-written work. The owner directed DeepSeek for this session's
seats on 2026-12-05, with GLM busy and Gemini low on quota.

Findings, both `origin:` pre-existing in the reviewed range:

1. No planted case asserted the appendix direction of "the same site
   IDs" (a site row with no appendix row). Minor; `kind:` missing
   mechanism. Fixed in `707e2db0` with a planted case, shown red when
   the reporting line is removed.
2. The replay's seed-size error dropped the seed's path, while the
   manifest check's named it. Minor; `kind:` consistency between parts.
   Fixed in `707e2db0`: both read the size through one helper,
   `fuzz::seed_size`, which names the seed.

The seat's uncertainties, checked by the controller:

- `bin_paths`'s comment said the wrong line for a second `path`.
  Confirmed and fixed in `707e2db0`.
- The two crate facts could not be read by the seat. The implementer
  read the locked crates' licence headers and build script, as recorded
  above.
- Earlier review records still say `xtask fuzz` passes no `-max_len`
  for some targets. They are dated evidence and stay as written.
- The census is recorded here.

With only minor findings, the stop rule ends the review: fixed,
recorded, stopped.

## The consistency pass

The reviewer compared the new readers and checks with their neighbours
in `crates/xtask`:
- the manifest reader (`targets`, `plan`), with `bin_paths` beside them;
- `seeds` and the replay verdict;
- `check-fuzz-deny`;
- `os::inventory` (`parse`, `adr_rows`, `split_cells`, which the
  appendix reader reuses);
- `metadata::load`;
- the planted-repository self-test pattern.

It raised the second finding above and nothing else. The lane's output
schema has no field for the path inventory. The inventory is the range's
24 changed paths (`git diff --name-only 343e00ab..796518f8`) and the
transcript's reads, which cover each of them.

Written by claude-code:claude-opus-5-5 for the maintainer.
