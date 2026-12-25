<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Refusals of a read-only mount in the FUSE codec (#92)

Draft: the review seats and the consistency pass are open.

Class S. Part of [#92](https://github.com/ironafs/ironafs/issues/92), which stays open.

- Base: `5d946ba84227f6d962fbcec62e95ddcb3fd88b75`.
- Specification: `d33b032b9b645fae9c492785943de28c1e437513`.
- Code: `bfda53c4f14fde9e1050be67833ea77d80f5209d`, tree `0e5a5852336fd28393769c5a78eb429210338cc6`.

`claude-code:claude-opus-5-6` wrote the specification text, the code, the tests and this record.

## What changes

[fuse-codec.md](../specs/fuse-codec.md) 5.4, point 12, is new. `errno::for_read_only_mount` is its table: a request the codec does not decode is answered `EROFS` if it is a change the contract offers, and `EOPNOTSUPP` otherwise. The specification said `EOPNOTSUPP` for all of them before. Section 13 is brought up to date: Q1 names what each missing part needs, Q5 says that the fuzz target exists, and Q8 is new.

## Re-check of what the issue rests on

INSPECTED in this repository: ADR 0004 L2 point 4, L4, L5, N42, N43, N46 and O50 point 1; vfs-contract 5.4 to 5.6 and 5.12; and the claim record's rows on FUSE. No contradiction was found. The rows for RHEL 7's kernel, on which the floor 7.23 rests, are pending under #287, as ADR 0004 notes.

NOT INSPECTED: the kernel's headers (register rows E70, E71 and E74) and the pages of E72 and E73. The issue asks for a new reading of the header's documentation; it was not done, and no fact here was taken from a header. The opcode numbers in the new test are those of the specification and the tracked opcode table.

## What is left out

MISSING, because the specification does not state the layouts: the READDIR reply, the invalidation notifications, GETXATTR, LISTXATTR, LSEEK, FSYNC and FSYNCDIR. Q1 names the register row for each. The values of the directory entry type have no registered source.

The new function has no production caller yet: the driver that will call it is not part of this issue.

## Evidence

EXECUTED on Linux x86-64, on 2026-12-24, with the code's tree `0e5a5852336fd28393769c5a78eb429210338cc6`:

- `cargo nextest run -p ironafs-fuse --retries 0 --no-tests fail`: 93 passed.
- `cargo test --doc -p ironafs-fuse`: 2 examples that compile and 8 that must not, all passed.
- `cargo clippy -p ironafs-fuse --all-targets` with warnings denied, for `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc`: no warning.
- `cargo xtask check`, with this record added, before its lines on this check: passed; 2666 tests passed and 18 were skipped. It skipped `reuse` and `cargo-deny`, which are not installed there.

EXECUTED on macOS: `cargo fmt`, and `reuse lint`, which passed. NOT EXECUTED: the tests on macOS and Windows, and `cargo deny check` (no dependency changes).

Red runs, on the same system:

- With the first row answered as not supported, `a_read_only_mount_refuses_each_opcode_by_its_cause` failed at `Setattr` (95 for 30) and `a_change_that_is_not_decoded_is_answered_erofs` on the error's bytes. The other 91 passed.
- With FALLOCATE, a reserved change, moved to the first row, the first test failed at `Fallocate` (30 for 95). The other 92 passed.

## Author's reuse check

`cargo xtask reuse-report --worktree HEAD`, before the code commit, floor 40, cap 5, nothing cut: three added definitions, none changed.

- `errno::for_read_only_mount`: one candidate, `request::decode_body` at 40, which also matches on every opcode. It builds requests from bodies; the new function reads no body. Compared by hand with `for_error`, which it calls, with `for_rename_with_flags` and `for_name_error` beside it, and with `Opcode::needs_reply`.
- `a_read_only_mount_refuses_each_opcode_by_its_cause`: no candidate. Compared with `every_value_maps_to_an_error` beside it, which goes through contract errors and not opcodes.
- `a_change_that_is_not_decoded_is_answered_erofs`: one candidate at 40, the helper `request`, which it calls. Compared with `opcodes_not_decoded_and_unknown`, which checks the decoding and not the reply.

No existing function has a changed caller. A decoded request, an unknown opcode and a refused request are answered as before.

## Seats

Open. Claude wrote the change, so no Claude seat may review it.

## Findings

None recorded yet.
