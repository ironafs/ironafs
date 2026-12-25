<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Refusals of a read-only mount, NOTIFY_REPLY and READDIR in the FUSE codec (#92)

Draft: round 4 read the whole change and passed it with three minors. Their fixes are not verified yet. The second family and the consistency pass are open.

Class S. Part of [#92](https://github.com/ironafs/ironafs/issues/92), which stays open.

`claude-code:claude-opus-5-6` wrote the specification text, the code, the tests and this record.

Base: `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`. The change as fix round 3 leaves it, without this record's own commit: `c189ce492c061661ea6ab5eaf1f26fcb2673a6cf`, tree `1b6f204bfa81c146ca31f13e963aaa8314c59ee6`.

## What changes

- **Refusals.** [fuse-codec.md](../specs/fuse-codec.md) 5.4, point 12, is new. `errno::for_read_only_mount` is its table: `EROFS` for a change the contract offers, `EOPNOTSUPP` for the other 21 opcodes. The specification said `EOPNOTSUPP` for all of them before. The function takes a `NotDecodedOpcode`, a type with those 32 opcodes only.
- **NOTIFY_REPLY is not refused by the table.** Whether it takes a reply is UNVERIFIED (Q9). It has a variant of its own, `Request::NotifyReply`, because `Request::NotDecoded` now holds the narrower type. As on the base, its request comes with an error-only reply token and its id stays pending until it is answered.
- **An exception in vfs-contract 5.6, point 8.** The contract has the values of a reserved operation checked before its refusal. On a read-only mount only, a layer may now refuse a change by its kind alone, each request by itself. A rename with flags is then `ReadOnly`: the mount's refusal comes before the flag's. ADR 0004, N46, point 1, and C10, point 6, say otherwise as written; vfs-contract section 13, Q10, records the two Working amendments that this needs.
- **Tests.** The wire values of a decoded READDIR and of an opcode that is not decoded are compared with the bytes of the request, in the property test, the seed replay and the fuzz target. Two seeds are new.
- **Open questions.** Q1 names what each missing part of the codec needs, and that parts 1 to 5 block the Linux layer. Q8, Q9 and Q10 are new.

## After the run on a mount

A run on a real FUSE mount gave the observations that the change had waited for. They are in fuse-codec.md 12.1 (FM1 to FM20): one kernel, 6.8.0-147 on x86-64, at protocol 7.39. Where this part differs from the sections above and below, this part holds.

| Commit | Change |
| --- | --- |
| `f298390787448bbe53da02a4ebf4f75b65a6b445` | Specifications only: 12.1, the labels that rest on it, and section 13. Q3, Q4, Q8 and Q9 are settled for that kernel; Q1 and Q10 in part; Q2 is not touched. Q11 is new: the kernels still to be measured. vfs-contract 5.10, point 4, names the answer for an uncached entry |
| `7be791a5506e5cc00261c644f3d5a3900a206e53` | NOTIFY_REPLY takes no reply token and no pending id. This closes the open part of round 2's finding 2 |
| `46b6cc560c167e12d77dfb7c9a97a3fce95487ab`, tree `0a093a8147f4483f003992dbc5df6b9ba203349b` | READDIR's reply encoder, which round 1 had read and finding 1 had taken out. It differs from that one in the entry's kind, which it now takes and writes, and in what it says of cookies: any entry's cookie can come back, not only the last one's of a reply |
| `9f74a13e7198d61a38a7ac30d7528be617ea2882`, tree `8b3684595f4faa6a7b78e28d7c857334233401f5` | A join with the refusals at their fix round 3 (`a852d8d546ecdb015f6e574bbc25600bbdfc52b0`). READDIR has its encoder and its byte vector here, so 5.1, point 5, and 10.1 do not carry round 3's note that both are missing. Q7 is as round 3 left it: the run read no manual page |

EXECUTED on macOS, arm64, on 2026-12-24, at the third commit's tree: `cargo nextest run -p ironafs-fuse`, 110 passed; the doc-tests, 2 that compile and 8 that must not, passed; `cargo clippy -p ironafs-fuse --all-targets` and clippy on the fuzz crate, warnings denied, no warning; `cargo fmt --all --check`, `cargo xtask check-length`, `cargo xtask check-deps` and `reuse lint` passed. NOT EXECUTED: `cargo xtask check` as a whole, any test on Linux or Windows, and this encoder on a mount: the run wrote its replies by hand, and the tests compare the encoder with bytes from its log.

EXECUTED on macOS, arm64, on 2026-12-24, at the join's tree: `cargo nextest run` for `ironafs-fuse` and `ironafs-vfs`, 174 passed; their doc-tests, passed; `cargo clippy --all-targets` for both, for macOS and for `x86_64-unknown-linux-gnu`, warnings denied, no warning; `cargo fmt --all --check`, `cargo xtask check-length` and `reuse lint`, passed.

Red runs. The two NOTIFY_REPLY tests failed on the code before the second commit: `no_reply_for_forgets_interrupt_and_notify_reply` and `a_notify_reply_takes_no_reply_and_no_id`. For the encoder, each with one planted fault:

| Planted fault | Tests that failed |
| --- | --- |
| the types of a directory and a link swapped | 4, `a_recorded_readdir_is_answered_with_the_recorded_records` among them |
| a later entry takes the place of one that does not fit | `a_later_entry_never_takes_the_place_of_one_that_does_not_fit`, `a_directory_reply_is_the_entries_that_fit_in_order` |
| a first entry that does not fit makes an empty reply | 5, `a_first_entry_that_does_not_fit_is_not_an_end` among them |
| one byte over the size asked for allowed | 6, `a_longest_name_is_one_record_of_280_bytes` among them |
| the inode number sent as the cookie | 9, `a_cookie_comes_back_as_a_later_offset` among them |
| the padding counted in the name's length | 6, `a_record_is_padded_to_a_multiple_of_8` among them |

Author's reuse check, before each commit against `HEAD` and for the whole change against the base: no added item scores above 81. One changed item does: `EncodeError`'s `Display`, 105 against `ConfigError`'s. Each names the values of its own type, so neither can serve for the other. `Kind::record_type` stands beside `Kind::type_bits` (42), which gives another field's values. `put_dirent` is the one writer of a variable-size record; `encode` still makes the header. `recorded_readdir` in the session's tests was compared with `frame`, which fixes the node and leaves the process zero, and with `readdir` in `tests/it/directory.rs` (66), which an integration test keeps to itself. `Entry::generate` and `Listing::generate` (81 and 80) share only the shape of a generator with `Framed::generate`. `ReplyTo::directory` has no production caller yet.

## Re-check of what the issue rests on

INSPECTED in this repository: ADR 0004 L1, L2 point 4, L4, L5, L6, C10 point 6, C46, N42, N43, N46 and O50 point 1; vfs-contract 5.2 to 5.6 and 5.12; and the claim record's rows on FUSE. The rows for RHEL 7's kernel, on which the floor 7.23 rests, are pending under #287, as ADR 0004 notes.

The refusals took no fact from a header but the opcodes' numbers, which the base already had. For the layout of a directory record in 5.1, point 5, the headers of register rows E70 and E71 were read again on 2026-12-24, with the SHA-256 of their rows; both rows say so. Neither fix round read a header.

## What is left out

READDIR's reply has no encoder: how the kernel reads one is UNVERIFIED, and Q1, part 1, names the observations it waits for. A READDIR is decoded, and its token carries only an error, as on the base.

MISSING, because the specification does not state the layouts: the invalidation notifications, GETXATTR, LISTXATTR, LSEEK, FSYNC, FSYNCDIR and SYNCFS. MISSING too: every observation on a mount.

`errno::for_read_only_mount` has no production caller yet: the driver that will call it is not part of this issue.

## Seats

| Round | Date | Seat | Commit | Verdict (blocker/major/minor) |
| --- | --- | --- | --- | --- |
| 1, whole change, which then had an encoder for READDIR's reply | 2026-12-24 | `gemini:gemini-4-neon-high`, with the repository, read-only; it ran no build or test | `094608f66d81b438d53bca2f240adf66bb989e83` | FAIL 1/8/1 |
| 2, whole change | 2026-12-24 | the same seat and limits | `5a633aa8a61394c53b0465b71a3af1a8ca2d78f0` | FAIL 0/3/2 |
| 3, verification of fix round 2 and a fresh security read | 2026-12-24 | the same seat and limits | `dc90275f07272db3867123eeca77323eb9cc4698` | PASS 0/0/3 |
| 4, whole change with the part "After the run on a mount", and a security read | 2026-12-24 | the same seat and limits | `7d5a70f73a80d633d1e00b7674ac875a31a9868e` | PASS 0/0/3 |

Headroom was not reported. Round 3 found four of round 2's findings fixed and finding 4 fixed in part. Round 4 was asked to verify fix round 3; it returned no finding on it and no separate verdict for each. It could not read the run's log, which is not in this repository. Open: the verification of fix round 4, a second family, and both consistency seats. Claude wrote the change, so no Claude seat may review it.

## Findings of round 1

All ten were pre-existing to fix round 1, and each was checked at its source. None is refuted.

| # | Severity, kind | Finding | Disposition |
| --- | --- | --- | --- |
| 1 | blocker, contract | How the kernel reads a READDIR reply was stated without a label, and coded | The encoder is not in this change. The specification marks every such point UNVERIFIED, and Q1, part 1, names an observation for each |
| 2 | major, contract | `for_read_only_mount` also answered the 18 decoded opcodes, three of which take no reply | Fixed: `NotDecodedOpcode` |
| 3 | major, consistency between parts | A refusal by opcode alone contradicts vfs-contract 5.6, point 8 | Fixed: the exception, corrected in round 2 |
| 4 | major, consistency between parts | Q1 let the Linux layer ship without parts 3 to 5, and SYNCFS was not named | Fixed: parts 1 to 5 block it, and SYNCFS is in section 2 and Q1, part 5 |
| 5 | major, other (tests) | READDIR's tests passed with several rules broken | For the request: the size cap accepted by the decoder is tested. The rest concerned the encoder, which is not in this change |
| 6 | major, other (tests) | No property, seed or invariant for READDIR and for opcodes that are not decoded | Fixed for requests: two seeds with replays, checks of the wire values in the property test, the replay and the fuzz target |
| 7 | major, other (tests) | The refusal tests skipped opcodes above 60 and sent one opcode through the decoder | Fixed: every opcode of the type goes through the decoder, and every number to 65,535 is tried |
| 8 | major, contract | Two observations had no tool, build, layout or execution record | Fixed by withdrawal: 12.1 marks them MISSING and nothing uses their values |
| 9 | major, consistency between parts | This record did not describe the branch | Fixed: this text |
| 10 | minor, consistency between parts | Decisions the text rests on were not quoted or listed, and one citation did not state the rule | Fixed: L1, C46, N46 and O50 are quoted in section 1 and listed in section 12 and the index, with the triggers of the three working ones in section 11 |

## Findings of round 2

Each was checked at its source; none is refuted. Round 3 verified the dispositions.

| # | Severity, origin, kind | Finding | Disposition |
| --- | --- | --- | --- |
| 1 | major, introduced by fix round 1, consistency between parts | This record described the encoder, its tests, red runs and reuse entries, and no run at the head | Fixed: this text, with the Linux run below |
| 2 | major, pre-existing, contract | NOTIFY_REPLY was refused in the table, with no UNVERIFIED label, though no source says that it takes a reply | Fixed in part: it is out of `NotDecodedOpcode` and the table, and 5.4, point 12, and 5.6, point 1, are marked UNVERIFIED with Q9. Its reply token and pending id are the base's and stay; Q9 says that the Linux layer does not ship before it is settled |
| 3 | major, introduced by fix round 1, consistency between parts | The specification listed READDIR's reply as covered and cited tests that do not exist | Fixed in sections 2, 5.2, 5.5, 6, 7, 9, 10.1, 10.2 and 14. Every test name in section 9 and every test file the specification names was looked up in the tree |
| 4 | minor, introduced by fix round 1, consistency between parts | The exception of vfs-contract 5.6, point 8, gave a false reason, did not exclude a writable mount or a lasting refusal, and left a rename with flags open; its source was not listed | Fixed: 5.6, points 8 and 9, 10.5, point 13, and section 12. A rename with flags is `ReadOnly` in both texts |
| 5 | minor, pre-existing, contract | 5.4, point 12, put own choices and assumptions about the kernel under one `[OWN]` | Fixed: the choices are [OWN]; what the kernel sends and does is listed apart as UNVERIFIED, with Q7, Q8 and the new Q10 |

## Findings of round 3

Each was checked at its source; none is refuted. The dispositions are the author's and are not verified yet.

| # | Severity, origin, kind | Finding | Disposition |
| --- | --- | --- | --- |
| 1 | minor, introduced by fix round 2, contract | vfs-contract 5.6, point 9, said that both rules hold right after an exception to them, and nothing recorded that the exception differs from N46, point 1, and C10, point 6, as written | Fixed: points 8 and 9 say where the exception ends, and section 13, Q10, is new. No ADR is changed here |
| 2 | minor, introduced by fix round 2, consistency between parts | fuse-codec.md Q7, cited for the 32 refused opcodes, covered only the five calls M2a serves, and the pull request text gave it an observation that settles it | Fixed: Q7 covers that table too and says that it is settled by reading; the pull request text says the same |
| 3 | minor, introduced by fix round 1 (READDIR) and pre-existing (the lasting refusal), consistency between parts | 5.1, point 5, and 10.1 still counted READDIR's reply as encoded, and 5.4, point 9, stated as fact what point 12 marks UNVERIFIED | Fixed in the three places |

Fix round 3 changes words of the two specifications only, no code and no test. It is a round past the second. The owner had said of rounds of wording, on 2026-12-24: "if it's wording and other stuff like that, you have my permission to do it? and smaller ones...". That names no change, so the confirmation for this one is still to be had.

## Findings of round 4

Each was checked at its source; none is refuted. The fixes are in `d410ecb711bcb3d3527e636de67753c53505b6fe`, tree `6708e428087ec94a39146b5a6dcc54caac7578ec`: words of fuse-codec.md and one doc comment, no code. They are not verified yet.

| # | Severity, origin, kind | Finding | Disposition |
| --- | --- | --- | --- |
| 1 | minor, introduced with the run's results, contract | 5.4, point 12, and Q10 said that a request came again after `EOPNOTSUPP` to FSYNC and to FSYNCDIR, while FM15 did not say which error came before the second request, nor for which of the two; and they did not say that this is one kernel | Fixed. The run's log settles it: on each of the two mounts, FSYNC and FSYNCDIR each came again after `EOPNOTSUPP`, and after `EIO`. FM15 now says so, and both places name Q11 |
| 2 | minor, introduced with the run's results, contract | Q8 tied the CREATE case to "a writable mount", though the run varied only the mount's read-only option; and Q11 left out FM11, on which vfs-contract 5.10, point 4, rests | Fixed in both places |
| 3 | minor, introduced by the NOTIFY_REPLY commit, consistency between parts | The doc comment of `Request` counted three requests that take no reply | Fixed: four |

EXECUTED on macOS, arm64, on 2026-12-24, at that tree: `cargo nextest run -p ironafs-fuse --retries 0 --no-tests fail`, 110 passed; its doc-tests, passed; `cargo clippy -p ironafs-fuse --all-targets`, warnings denied, no warning; `cargo fmt --all --check`, `cargo xtask check-length` and `reuse lint`, passed. `cargo xtask reuse-report --worktree HEAD` before the commit ranked no item: no function or type changed.

## Evidence

EXECUTED on Linux x86-64 (6.8.0-147), on 2026-12-24, at `5a633aa8a61394c53b0465b71a3af1a8ca2d78f0`, tree `df94df243d3515eeb42c743993882c6a166ee4ed`, before fix round 2: `cargo xtask check`, exit 0; 2744 tests passed, none leaky, and 18 were skipped. It skipped `reuse` and `cargo-deny`, which are not installed there.

EXECUTED on macOS, arm64, on 2026-12-24, with the code and specifications of fix round 2:

- `cargo nextest run -p ironafs-fuse --retries 0 --no-tests fail`: 96 passed.
- `cargo test --doc -p ironafs-fuse`: 2 examples that compile and 8 that must not, all passed.
- `cargo clippy -p ironafs-fuse --all-targets` with warnings denied: no warning.
- `cargo fmt --all --check`, `cargo xtask check-length` and `reuse lint`: passed.

EXECUTED on macOS, arm64, on 2026-12-24, at the tree of fix round 3: `cargo nextest run` for `ironafs-fuse` and `ironafs-vfs`, 160 passed; their doc-tests, passed; `cargo clippy --all-targets` for both, for macOS and for `x86_64-unknown-linux-gnu`, warnings denied, no warning; `cargo fmt --all --check`, `cargo xtask check-length` and `reuse lint`, passed.

NOT EXECUTED: `cargo xtask check` since fix round 2; any test on Windows; the fuzz target under its engine; `cargo deny check` (no dependency changes); anything on a FUSE mount.

Red runs, each with one planted fault, on macOS. Those of round 2 ran on its code:

| Round | Planted fault | Tests that failed |
| --- | --- | --- |
| 2 | NOTIFY_REPLY returned as POLL | `opcodes_not_decoded_and_unknown`, `an_opcode_is_decoded_or_listed_as_not_decoded`, `decode_reports_framed_requests_faithfully` |
| 2 | RENAME2 answered as not supported | `a_read_only_mount_refuses_each_opcode_by_its_cause`, `each_opcode_not_decoded_is_answered_by_its_cause` |
| 1 | MKDIR returned as GETLK | `each_opcode_not_decoded_is_answered_by_its_cause`, `an_opcode_is_decoded_or_listed_as_not_decoded`, `replay_mkdir_is_not_decoded`, `decode_reports_framed_requests_faithfully` |
| 1 | POLL refused for its body | `each_opcode_not_decoded_is_answered_by_its_cause`, `an_opcode_is_decoded_or_listed_as_not_decoded` |
| 1 | FALLOCATE answered as read-only | `a_read_only_mount_refuses_each_opcode_by_its_cause`, `each_opcode_not_decoded_is_answered_by_its_cause` |
| 1 | SYNCFS missing from the type's list | `a_read_only_mount_refuses_each_opcode_by_its_cause`, `an_opcode_is_decoded_or_listed_as_not_decoded` |
| 1 | READ and READDIR refused at exactly 1 MiB, before the seeds were added | `read_ranges_are_capped` |
| 1 | the same cap one byte higher | `read_ranges_are_capped`, `errors_reply_as_the_spec_says`, `decode_reports_framed_requests_faithfully` |
| 1 | a wrong handle | `read_of_4096_at_8192`, `replay_readdir_at_the_size_cap_decodes`, `decode_reports_framed_requests_faithfully` |
| 1 | a lock owner always given | `read_of_4096_at_8192`, `decode_reports_framed_requests_faithfully` |
| 1 | a generator that makes no READDIR body | `decode_reports_framed_requests_faithfully`, by its required label |

## Author's reuse check

`cargo xtask reuse-report --worktree HEAD` before the commits of fix rounds 2 and 3, and `--worktree` with the base for the whole change; floor 40, cap 5. No pair of the whole change scores above 67.

- `NotDecodedOpcode`: no candidate. Compared with `Opcode`, whose numbers it takes. `Opcode` itself cannot serve: it holds the decoded opcodes too. Its `ALL` has five shown candidates at 40, by name only: lists of other types.
- `errno::for_read_only_mount`: no candidate. It answers through `for_error`. Its callers are tests and the invariants of the fuzz target.
- `Request::NotifyReply`: compared with `Request::NotDecoded`, whose opcode type no longer holds it, and with `Request::Unknown`, which is for numbers outside the table.
- `request::decode_body` keeps one arm for each opcode: at most 60, against the body decoders it calls. Its caller, `request::decode`, is unchanged.
- `readdir_body` in `tests/it/decode.rs`: 60 against `read_body` in `src/request/tests.rs`, a unit-test helper with fixed fields that an integration test cannot call. The new one draws every field.
- `wire_u32` and `wire_u64`: 67 against each other. Compared with the crate's own `Reader`, which is private and is the code under test.

No existing function has a changed production caller.
