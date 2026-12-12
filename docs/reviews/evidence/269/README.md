<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #269 and #356 macOS evidence

## #356 macOS host measurement

[Public transcript](measure-356.txt) records 599 events from the
[probe](measure-356.sh) at revision `6a7c1e83`, run on macOS 27.2.1 build
26B131 arm64 on 2026-12-08 using `--local-directory`. The publication scan
set byte and length fields to null in records holding redacted values. The
home spelling is `/Users/<RUN-ACCOUNT>`. `<ACCOUNT-OR-GROUP>`, `<HOSTNAME>`
and `<UUID>` can each represent several different values. Re-running the
probe requires a fresh publication review and a privacy scan of its output.

Public SHA-256 digests:

    e006d554f1e1218c61c09c5e121dcbcf448ab4bf97f9864707a347af442e0ddd  measure-356.txt
    6a7c1e83c23ce649f70753a861a4e51470b8e1e7981bdc66a79044eaa116b9a1  measure-356.sh

## #269 macOS host baseline

[Public baseline transcript](macos-baseline.txt) and
[baseline probe](macos-baseline-probe.sh) were first archived at
`718688af` on branch `m2a-269-cell-trust`. The output was written on
macOS 27.2.1 build 26B131 arm64 at `2026-12-07T08:28:50Z` with empty
standard error. The exact invocation
and exit status were not recorded. The probe's usage text retains its
earlier filename. Its output needs a separate privacy review before
publication, including sanitization of numeric user and ACL identities.

Account and group UUIDs other than the public everyone group are shown as
`<UUID-n>` and the run UID as `<RUN-UID>`. The existing `<user>`, `<home>`
and `<fixture>` placeholders are retained.

Public SHA-256 digests:

    8d419c58ae3f0e69cc2858df6f1373cc7af551db69e0ef8b261db8fa379f3e36  macos-baseline.txt
    4e0dd6afb190906281afdd196c7d2a4049ec1560e7738f7bba861cc432579db9  macos-baseline-probe.sh

## Source inspected by ADR 0009

These byte-identical snapshots from `e05a7225` on branch
`m2a-269-cell-trust` preserve the line references used in decision 5.
They are review evidence stored as text.

| Snapshot | Original source path |
|---|---|
| [host.rs](e05a7225/host.rs.txt) | `crates/xtask/src/cell/measurement/host.rs` |
| [host_tools.rs](e05a7225/host_tools.rs.txt) | `crates/xtask/src/cell/measurement/host_tools.rs` |
| [runtime.rs](e05a7225/runtime.rs.txt) | `crates/xtask/src/cell/runtime.rs` |
