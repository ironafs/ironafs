<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Refusals of a read-only mount, and READDIR's reply, in the FUSE codec (#92)

Draft: fix round 1 is not verified yet, and the second seat, the security seat and the consistency pass are open.

Class S. Part of [#92](https://github.com/ironafs/ironafs/issues/92), which stays open.

`claude-code:claude-opus-5-6` wrote the specification text, the code, the tests and this record.

## Two parts, and which may merge

Base: `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`. The branch joined it at `fc201f5a`.

| Part | Commits | May it merge? |
| --- | --- | --- |
| **1. Refusals.** The error for each opcode that is not decoded, its type, the seeds and the checks of decoded values | specification `d33b032b9b645fae9c492785943de28c1e437513`; code `bfda53c4f14fde9e1050be67833ea77d80f5209d`, `d9bc87b303e5dff1ab6625fa2ffb10b409177b05` and `b12dbc5a2f835be75df36f3f188cd76c5c935309` | After its reviews |
| **2. READDIR's reply.** The encoder, its tests and its property | `2bd3715420d30ba0e821c1d5f92096b58ba63bf1` and `fe14fc76b9f8a02a901963a0bcfc8cfd279ee289` | **No.** How the kernel reads the reply is UNVERIFIED. It waits for the observations of [fuse-codec.md](../specs/fuse-codec.md) section 13, Q1, part 1 |

The specification's text on READDIR (`e63d32fb97cd6f2093276eaaa2f84dff037bef01`, corrected in `a401c9962f6541cbec55fe9350660be4c739eaa5`) goes with part 1: it marks each unverified point and says that the encoder waits. `094608f66d81b438d53bca2f240adf66bb989e83` recorded two observations without evidence, and `a401c996` withdraws them.

Part 1 stands alone. With the two commits of part 2 reverted, without a conflict, the crate's 96 tests passed and Clippy gave no warning (macOS, arm64). That was before the specification's correction, which changes no code. A READDIR is then decoded, and its token can carry only an error, as on `main`.

## What changes

- **Refusals.** fuse-codec.md 5.4, point 12, is new. `errno::for_read_only_mount` is its table: `EROFS` for a change the contract offers, `EOPNOTSUPP` for every other opcode that is not decoded. The specification said `EOPNOTSUPP` for all of them before. The function takes a `NotDecodedOpcode`, a type with those 33 opcodes only.
- **An exception in two specifications.** vfs-contract 5.6, point 8, has the values of a reserved operation checked before its refusal. On a read-only mount a layer may now refuse by the kind of the request alone. The answer is the same for every value, and no value reaches the core, so a check would change nothing but the error of a malformed request.
- **READDIR's reply** (part 2): whole padded records in the size asked for, and a refusal when the first entry does not fit.
- **Open questions.** Q1 names what each missing part needs and that parts 1 to 5 block the Linux layer. Q8 and Q9 are new.

## Re-check of what the issue rests on

INSPECTED in this repository: ADR 0004 L1, L2 point 4, L4, L5, L6, C46, N42, N43, N46 and O50 point 1; vfs-contract 5.2, 5.4 to 5.6 and 5.12; and the claim record's rows on FUSE. The rows for RHEL 7's kernel, on which the floor 7.23 rests, are pending under #287, as ADR 0004 notes.

The refusals took no fact from a header. For READDIR, the headers of register rows E70 and E71 were read again on 2026-12-24, with the SHA-256 of their rows, for the directory record and its size and alignment macros; both rows say so. Fix round 1 read no header and no page: its facts are those of the tracked specifications.

## What is left out

MISSING, because the specification does not state the layouts: the invalidation notifications, GETXATTR, LISTXATTR, LSEEK, FSYNC, FSYNCDIR and SYNCFS. Q1 names the register row for each. MISSING too: every observation on a mount, and the values of the directory entry type.

`errno::for_read_only_mount` and the READDIR encoder have no production caller yet: the driver that will call them is not part of this issue.

## Seats

| Round | Date | Seat | Commit | Verdict (blocker/major/minor) |
| --- | --- | --- | --- | --- |
| 1, whole change | 2026-12-24 | `gemini:gemini-4-neon-high`, with the repository, read-only; it ran no build or test | `094608f66d81b438d53bca2f240adf66bb989e83` | FAIL 1/8/1 |

Headroom was not reported. Open: the verification of fix round 1, a second family, the security seat, and both consistency seats. Claude wrote the change, so no Claude seat may review it.

## Findings of round 1

All ten are pre-existing to fix round 1. Each was checked at its source. Fix round 1 answers all ten, and none is refuted. The answers are the author's and are not verified yet.

| # | Severity, kind | Finding | Disposition |
| --- | --- | --- | --- |
| 1 | blocker, contract | How the kernel reads a READDIR reply was stated as `[OWN]`, as an own reading or with no label, and coded | Fixed: every such point is UNVERIFIED in 5.1 and 5.5, point 12, and Q1 names an observation for each; the encoder does not merge before them. The first READDIR's `offset` was a further unnamed assumption and is added. The false reference for `type` is gone, and the encoder's comments say what is not verified |
| 2 | major, contract | `for_read_only_mount` also answered the 18 decoded opcodes, three of which take no reply | Fixed: `NotDecodedOpcode` |
| 3 | major, consistency between parts | A refusal by opcode alone contradicts vfs-contract 5.6, point 8 | Fixed: the exception, with its reason, in both texts |
| 4 | major, consistency between parts | Q1 let the Linux layer ship without parts 3 to 5, and SYNCFS was not named | Fixed: parts 1 to 5 block it, and SYNCFS is in section 2 and Q1, part 5 |
| 5 | major, other (tests) | READDIR's tests passed with several rules broken | Fixed: an entry that must not take another's place, names of 1 to 16 and 255 bytes at their size and one byte below, a full 1 MiB reply, the size cap accepted by the decoder, and a test from the request to the device's bytes |
| 6 | major, other (tests) | No property, seed or invariant for READDIR and for opcodes that are not decoded | Fixed: `tests/it/directory.rs`, two seeds with replays, checks of the wire values in the property test, the replay and the fuzz target, and sections 10.1 to 10.4 |
| 7 | major, other (tests) | The refusal tests skipped opcodes above 60 and sent one opcode through the decoder | Fixed: all 33 go through the decoder, and every number to 65,535 is tried |
| 8 | major, contract | Two observations had no tool, build, layout or execution record | Fixed by withdrawal: no record of the runs was found in the repository or the review's files, so 12.1 marks them MISSING and nothing uses their values |
| 9 | major, consistency between parts | This record did not describe the branch | Fixed: this text, and the link in section 14 |
| 10 | minor, consistency between parts | Decisions the text rests on were not quoted or listed, and one citation did not state the rule | Fixed: L1, C46, N46 and O50 are quoted in section 1 and listed in section 12 and the index, with the triggers of the three working ones in section 11; 5.5, point 12, cites C46 and L1 |

The reviewer also could not tell whether NOTIFY_REPLY takes a reply. No registered passage says so; Q9 asks it.

## Evidence

EXECUTED on macOS, arm64, on 2026-12-24, with fix round 1's tree `26b43a60cb876b87769fff8fef6a12e272b8d767`:

- `cargo nextest run -p ironafs-fuse --retries 0 --no-tests fail`: 106 passed.
- `cargo test --doc -p ironafs-fuse`: 2 examples that compile and 8 that must not, all passed.
- `cargo clippy -p ironafs-fuse --all-targets` with warnings denied, for `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc`: no warning. For the host it ran on the same code before the specification's commit, and so did Clippy on the fuzz crate's `ironafs-fuse_codec`, with its pinned nightly toolchain, before part 2's tests: no warning.
- `cargo fmt --all --check` (on the same code), `cargo xtask check-length`, `cargo xtask check-fuzz-manifest` (73 tracked seeds) and `reuse lint`: passed.

EXECUTED on Linux x86-64, on 2026-12-24, with the first code's tree `0e5a5852336fd28393769c5a78eb429210338cc6`, before the join: `cargo xtask check` passed; 2666 tests passed and 18 were skipped. It skipped `reuse` and `cargo-deny`, which are not installed there.

FAILED, and not from this change: `cargo doc -p ironafs-fuse` with warnings denied reports five links from public to private items, in `init.rs` and in the comment of `DecodeError`. None of the five is in a line this branch changes.

NOT EXECUTED: `cargo xtask check` and any test on Linux or Windows since the join; the fuzz target under its engine; `cargo deny check` (no dependency changes); anything on a FUSE mount.

Red runs of fix round 1, each with one planted fault, on macOS. Every other test passed:

| Planted fault | Tests that failed |
| --- | --- |
| MKDIR returned as GETLK | `each_opcode_not_decoded_is_answered_by_its_cause`, `an_opcode_is_decoded_or_listed_as_not_decoded`, `replay_mkdir_is_not_decoded`, `decode_reports_framed_requests_faithfully` |
| POLL refused for its body | the first two of these |
| FALLOCATE answered as read-only | `a_read_only_mount_refuses_each_opcode_by_its_cause`, `each_opcode_not_decoded_is_answered_by_its_cause` |
| SYNCFS missing from the type's list | `a_read_only_mount_refuses_each_opcode_by_its_cause`, `an_opcode_is_decoded_or_listed_as_not_decoded` |
| READ and READDIR refused at exactly 1 MiB, before the seeds were added | `read_ranges_are_capped` |
| the same cap one byte higher | `read_ranges_are_capped`, `errors_reply_as_the_spec_says`, `decode_reports_framed_requests_faithfully` |
| a wrong handle | `read_of_4096_at_8192`, `replay_readdir_at_the_size_cap_decodes`, `decode_reports_framed_requests_faithfully` |
| a lock owner always given | `read_of_4096_at_8192`, `decode_reports_framed_requests_faithfully` |
| a generator that makes no READDIR body | `decode_reports_framed_requests_faithfully`, by its required label |
| a later entry packed after one that does not fit | `a_later_entry_never_takes_the_place_of_one_that_does_not_fit`, the property |
| a record one byte over the size | `a_longest_name_is_one_record_of_280_bytes`, `a_first_entry_that_does_not_fit_is_not_an_end`, `a_record_is_padded_to_a_multiple_of_8`, `directory_reply_holds_whole_records_only`, the property |
| no padding for a name of 9 bytes | `a_record_is_padded_to_a_multiple_of_8`, the property |
| `namelen` with the padding; `type` 8 | six and eight tests, the property among them |
| the last byte of a 255-byte name lost | `a_longest_name_is_one_record_of_280_bytes`, the property |
| an empty reply for a first entry that does not fit | `a_first_entry_that_does_not_fit_is_not_an_end`, `a_longest_name_is_one_record_of_280_bytes`, `a_record_is_padded_to_a_multiple_of_8`, the property |
| a reply capped 8 bytes below 1 MiB | `a_directory_reply_fills_the_largest_size` |
| READDIR's token without the size | `read_of_4096_at_8192`, `a_readdir_is_answered_with_records_up_to_its_size`, the property |

"The property" is `a_directory_reply_is_the_entries_that_fit_in_order`.

## Author's reuse check

`cargo xtask reuse-report --worktree HEAD` before each commit of fix round 1 but this record's, floor 40, cap 5, and once against the base for the whole change. In fix round 1:

- `NotDecodedOpcode`: no candidate. Compared with `Opcode`, whose numbers it takes. `Opcode` itself cannot serve: it holds the decoded opcodes too, which is the finding. A `number` method scored 140 against `Opcode::number` and was removed; the tests cast instead.
- `request::decode_body` keeps one arm for each opcode. Its caller, `request::decode`, is unchanged.
- `errno::for_read_only_mount`: its callers are tests and the invariants of the fuzz target. The answers of the 33 opcodes are as before.
- `readdir_body` in `tests/it/decode.rs`: 60 against `read_body` in `src/request/tests.rs`, a unit-test helper with fixed fields that an integration test cannot call. The new one draws every field.
- `Entry::generate` and `Listing::generate`: 82 and 80 against `Framed::generate`, the same form with other content.
- `wire_u32` and `wire_u64`: 67 against each other. Compared with the crate's own `Reader`, which is private and is the code under test.
- `SIZE_CAP` in `tests/it/directory.rs` states `MAX_DATA`'s value a second time on purpose, from the specification.
- Against the base, one pair is above 100: the `Display` of `EncodeError` in `reply.rs`, which part 2 changes by one arm, at 105 against a `Display` in `init.rs`. Each prints its own error type's messages.

No existing function has a changed production caller.
