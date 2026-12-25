<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The values of the contract between the core and the layers (#67)

Class S. Part of [#67](https://github.com/ironafs/ironafs/issues/67): the values of the [contract specification](../specs/vfs-contract.md) in the crate `ironafs-vfs`. The earlier draft is [#130](https://github.com/ironafs/ironafs/pull/130).

- Base of every round: `074a98cde0cb05fc3428bb50e87c9ffc82712a11`.
- Reviewed head: `ed02bf992c7e323519151a0e64b986647b347179`, tree `ab1f1c6127040f5fecddf8f32f713959239b31bd`. It holds `main` at `93150b39e2ae51599949e40b2acb39ce291c0f87`.
- Candidate: that head and its record, joined with `main` at `0920759ef014aae0c208599002b7bcdeaa8617e5`, as `6ab0ffd3c6b1bad6cea3cc28287810aea87e4008`, tree `986f9a81434ffc4559537eeaf465ec2f48ea12ef`; see "Joined again with `main`".
- Pins of the candidate: see "Whole-change read".

`claude-code:claude-opus-5-6` wrote the code, the tests, the change to the specification and this record. Text by `claude-code:claude-opus-5-5` from the earlier draft remains. The verdict lines of the consistency pass are `glm:glm-5.3`'s, 21 of them in `gemini:gemini-4-neon-high`'s wording. Claude and GPT wrote the contract that the change implements; its reviews are in [its own record](2026-11-21-m2a-67-contract.md).

## What changes

Six modules are new in `crates/ironafs-vfs/src`. They hold values only.

- **`capability`:** `CallerCap` and `HandleCap` with private fields, `Mint` as their one constructor, `Attestation`, and the ids they carry. `Debug` hides the nonce. `HandleCap` is neither `Clone` nor `Copy`.
- **`commit`:** `CommitReason`.
- **`extension`:** `Extensions`, at most 16 entries and 4,096 payload bytes, each tag once. Every bound is checked before the bytes are copied.
- **`ingress`:** `RequestId`, and `Ingress` with the arrival sample and the cancel token.
- **`invalidation`:** the events, `Ack`, `PurgeFailed`, and `Effects` with its rules to merge and to cover.
- **`reserved`:** the reserved operations, each refused with `NotSupported`.

The crate now depends on `ironafs-time`. The test flag `Flag` moved from the clock's tests to `ironafs-test-support`, because the ingress test needs it too. The README and the crate's description now name the added values, and the contract's open question Q3 drops its points on this crate that are now settled.

## What is left out

- **The operations and their traits.** Nothing uses the values yet.
- **The check of who names `Mint`.** Contract 5.11 allows five crates to name it (`ironafs-vfs`, `ironafsd`, `ironafs-client`, `ironafs-sim` and `ironafs-test-support`), and in `xtask` only the check itself. It describes two checks, a ban on the token and a ban on the type, and says: "Until they exist, review holds the rule". The earlier draft had a check in `xtask`; three majors against it are recorded on #130. It is not in this change and comes later as a change of its own. By 5.11, point 2, the rule is a second barrier: the core refuses every capability that it did not record.
- **The core's run-time refusals** of a stale capability or one of another binding (5.3, point 3). They belong to the core.
- **Points the contract leaves open:** which `Scope` a merged slot carries; the fields of `RenameFlags`; and FSKit's caller, where ADR 0004 C45, point 3, checks two uids and contract 5.3 carries one. The reviewers were told of them. Tracked in [#67](https://github.com/ironafs/ironafs/issues/67), which stays open.

## Cases

The tests are in `crates/ironafs-vfs`.

| Contract | Evidence |
|---|---|
| 5.3, point 7, and 10.5, case 1: no literal, no changed binding, no copied handle, no handle as a caller, no default; no default or cloned `Mint` | 18 compile-fail doc-tests in `src/capability.rs`: every private field of both capabilities and of `Mint` has one. Four examples beside them compile. Each of the 18 names its error code, and each gives that code and no other error (see Evidence) |
| 10.5, case 1: a binding operation called with a capability | MISSING: there are no operations yet |
| 5.3: a capability carries what was minted, and `Debug` hides the nonce | `src/capability/tests.rs` |
| 5.2, point 5: the bounds of an extension list, and an unchanged list after a refusal | `src/extension/tests.rs`; the property test `list_holds_exactly_the_extensions_within_its_bounds` compares with a separate statement of the bounds |
| 5.6, point 8, and 10.5, case 13: reserved operations are refused | `every_reserved_refused_as_not_supported`, for the value only. That the next request reaches the core again is the core's |
| 5.8, point 2: what the ingress records | `tests/it/ingress.rs`, for the debug output |
| 5.10, point 1: a merge covers both sides and widens | `src/invalidation/tests.rs`; the property test `merged_effects_cover_both_sides` |
| 5.10, point 5: a failed purge names its node and revision | two tests in `src/invalidation/tests.rs` |

The other cases of 10.5 need the core.

## Evidence

EXECUTED on the joined candidate, `6ab0ffd3`, on 2026-12-24, on macOS: `cargo xtask check` passed; 2599 tests passed and 1 was skipped. nextest marked two of the passed tests as leaky, `errors_display_in_lower_case_with_no_value` and `with_refuses_a_static_value_outside_the_fields_choices`, unit tests of `ironafs-events`, which this change does not touch. The log gives 0.209 and 0.210 seconds for them. The cause was not looked for.

EXECUTED on the reviewed head, joined with `main` as it was then, on 2026-12-24, on macOS, at `ed02bf99`:

- `cargo xtask check` passed; 2543 tests passed and 1 was skipped.
- 64 tests of `ironafs-vfs` passed, and its doc-tests: 4 that compile and 19 that must not.
- `clippy` for macOS, Linux and Windows gave no warning; `gitleaks` found nothing.
- Each of the 18 compile-fail examples of `src/capability.rs`, compiled by itself with the pinned compiler, gave the error code it names and no other error.
- With every private field of the capabilities and of `Mint` made public, and with `covers` taking any single name for any other and any rename for any other, the six new examples and the new test failed, and nothing else did.

EXECUTED at `0fa7ceec`, on 2026-12-24, on macOS:

- `cargo xtask check` passed; 2538 tests passed and 1 was skipped.
- 63 tests of `ironafs-vfs` passed.
- The crate's doc-tests passed: 4 that compile and 13 that must not. The thirteenth is older and belongs to the error type.
- `clippy` for macOS, Linux and Windows gave no warning.
- `gitleaks` found nothing.

EXECUTED at `0fa7ceec`, on 2026-12-24, outside the test suite: each of the crate's 17 examples was compiled by itself with the pinned compiler. The 13 that must not compile each gave the error code they name, and no other error: E0451 (2), E0616 (2), E0277 (5), E0382 (2), E0308 (1) and E0004 (1, the older one). The other four compiled. Contract 10.5, case 1, asks for the named code. The test suite itself checks only that an example does not compile, because stable rustdoc does not compare the code; the module says so.

NOT EXECUTED: the tests on Linux and Windows. CI runs on the pull request.

## Seats

A Claude session wrote the change. GPT wrote part of the contract (landed as `d0e1df4c`), so it holds no required seat here. Its earlier part: that contract text; a security review of the earlier draft #130; and a first consistency pass on this change, whose list was discarded and whose seven reuse findings are below. None of its text is in this change.

So the first reviewer is Gemini and the security reviewer GLM. "Neon" is `gemini:gemini-4-neon-high`, through the Antigravity CLI. GLM is `glm:glm-5.3`, through headless Claude Code, read-only, with the repository.

| Round | Date | Seat | Commit | Verdict (blocker/major/minor) |
|---|---|---|---|---|
| 1, code review | 2026-12-23 | Neon, inlined text, no tools | `bf07e3ae` | FAIL 0/2/3; uncalibrated on IronAFS |
| 2, fix round 1 verified | 2026-12-23 | Neon, inlined text, no tools | `dfdcb564` | PASS 0/0/0; uncalibrated on IronAFS |
| Security review, first run, superseded | 2026-12-23 to 24 | GLM, high effort | `dfdcb564` | PASS 0/0/0; uncalibrated on IronAFS |
| 3, fix round 2 verified | 2026-12-24 | Neon, with the repository | `0fa7ceec` | PASS 0/0/0; uncalibrated on IronAFS |
| Security review | 2026-12-24 | GLM, max effort | `0fa7ceec` | PASS 0/0/0; uncalibrated on IronAFS |
| Whole-change read | 2026-12-24 | Neon, with the repository, fresh session | `43b6ce0a` | PASS 0/0/3; uncalibrated on IronAFS |
| 4, fix rounds 3 and 4 and the join verified | 2026-12-24 | Neon, with the repository | `ed02bf99` | PASS 0/0/0; uncalibrated on IronAFS |
| Security review of the same | 2026-12-24 | GLM, max effort | `ed02bf99` | PASS 0/0/0; uncalibrated on IronAFS |

The first security run is superseded for two reasons: the workflow (§2, "Model routing") pins GLM's security seat at max effort, and the run came before fix round 2. No calibration on IronAFS material covers GLM 5.3 at max effort or in a security review, so the second run carries the label too. The seats of the consistency pass are in its section.

### Findings of the code review

All five are about the change's first commit, `bf07e3ae`.

1. **Major; contract. Fixed in round 1.** `Extension::new` copied up to 4,096 bytes before `Extensions::push` checked the list's bounds. Contract 5.2 wants each cap checked before the allocation, and the module's comment said that it was. `push` now takes the tag, the flag and the bytes, makes every check, and only then copies. It is the only way to make an extension.
2. **Major; missing mechanism (a test). Fixed in round 1.** No test isolated the data, attributes or rights part of `Effects::covers`. All three could be deleted and every test passed. `covers_needs_each_effect_asked_for` and `covers_takes_all_contexts_as_wider_than_one_and_no_other_context` test them.
3. **Minor; missing mechanism (a test). Fixed in round 1.** The test of the first unknown critical extension had only one to find. It now has three, in an order that is not sorted.
4. **Minor; contract. Refuted.** See below.
5. **Minor; missing mechanism (a test). Fixed in round 1.** No compile-fail test moved a `HandleCap` to another binding. There is one now, with an example beside it that compiles.

### The refuted point: the public `nonce()`

Neon's point: `Debug` hides the nonce, but `nonce()` is public on both capabilities, so a layer can read it without a `Mint`. Contract 5.3, point 4, calls the accessors display.

The controller did not accept it, because 5.3, point 5, has an out-of-process binding carry `(binding, handle, nonce)` on the wire. GLM had not raised the point and wrote none of the change or its contract. Both of its runs ruled for the code as it is. The reasons of the second:

- The holder of a capability can already use it. Reading its nonce gives no more reach. A spent handle rebuilt from its parts is refused by the core's record (5.3, points 2 and 3).
- The core looks a capability up by its nonce, and it is another crate, so it needs a public accessor (5.3, point 3).
- The code that puts the three values on the wire is in a crate that may not name `Mint` (5.3, point 5, and 5.11). An accessor behind `Mint` would widen that list for no gain in security.
- The core still decides only from its own record (5.3, point 4). `Debug` hides the nonce from logs, the one path to someone who does not hold the capability.

The first run also noted that point 4 names logging and routing, and not the core's lookup. It called that a matter of wording in the specification. Tracked in [#67](https://github.com/ironafs/ironafs/issues/67), which stays open.

### What the security review looked at

GLM read the whole diff and the six modules in full, with their tests, and the parts of the contract and of ADR 0004 that govern them. It found:

- private fields, and no equality, hash, default or debug output that shows a nonce;
- every bound of an extension list checked before the copy, and no arithmetic that can wrap;
- no loss in `merge` and no false claim in `covers`, by going through every pair of cases;
- no panic reachable from untrusted input in the six modules;
- the changed statements about `ironafs-vfs` in the contract and the README true.

It noted two points without a finding:

- `Ingress` has public fields, so a layer's code can make up an arrival. GLM judged the damage confined to that layer's own binding. The code that will use `Ingress` is not written, so this rests on the contract's rules and not on code.
- `RenameFlags` with neither flag can be built, though such a rename is an ordinary operation. It is refused, so it grants nothing.

What it could not check:

- what Q3 still says about the scripted core, because that code is not in the tree;
- the error codes of the compile-fail tests, because it ran no code (checked since, see Evidence);
- how the front end will treat the nonce, because the specification of the out-of-process endpoint is not written. Its ruling holds either way.

It also noted that the two checks of 5.11 do not exist yet, which was known.

### Fix rounds

- **Fix round 1**, `dfdcb564`: findings 1, 2, 3 and 5, and wider tests of merging and of the reserved operations. EXECUTED: 381 tests of the three crates that use these values, the doc-tests, and `clippy` on three systems passed. Eighteen faults, planted one at a time, each turned at least one test red:
  - extension lists: the count cap removed; the byte cap removed; a duplicate tag allowed; the total changed by a refused duplicate; the count checked after the bytes; the tag checked first; the search for the first unknown critical extension reversed;
  - effects: `covers` without data, without attributes and without rights; one context covering another; names covering all entries; a merge that drops the other side's data, and one that drops its attributes;
  - reserved operations: a rename with both flags answered otherwise;
  - capabilities, against the doc-tests: a public `binding` field on `HandleCap`; default capabilities; a handle passed as a caller.
- **Fix round 2**, `0fa7ceec`: five reuse findings. It changes no behaviour, and Neon checked each changed place. The evidence is the run at `0fa7ceec` above.
- **Fix round 3**, `f6731e35`: one reuse finding of GLM's list. `Extension::bytes` is now `Extension::as_bytes`, the name its neighbours have. EXECUTED: the crate's 63 tests, its doc-tests and `clippy` passed. Neon read it with the whole change. The owner allowed further fix rounds as needed on 2026-12-24: "you can do it as many times as you think it's needed".
- **Fix round 4**, `ed02bf99`: tests only, for the three minors of the whole-change read. It is under the same permission of the owner. Asked to name the changes, the owner confirmed on the same day: "Fix rounds: my permission of 2026-12-24 covers 353, 130, 131, 111, 114, 124 and 133, all rounds made so far". 130 is the pull request of the earlier draft of this change. The evidence is the run at `ed02bf99` above.

The reuse findings came from GPT's first consistency pass on `dfdcb564`; kind: consistency between parts.

1. Fixed: the duplicate-tag check in `push`, `first_unknown_critical` and `ignored_tags` walked the list by hand. All three now call `Extensions::iter`.
2. Fixed: the test generator `pushes` built its list by hand. It calls `Source::vec_of`.
3. Fixed: the ingress fixture built its time sample by hand. It takes it from `SeededClock`.
4. Closed as departures, two: `kind` and the test of the reserved operations repeat the idea of the `variants!` macro in the unit tests of `ironafs-config`. A pure crate's unit tests may take only `Property` and `Source` from `ironafs-test-support` (`crates/xtask/src/pure.rs`), so the macro cannot be shared from there.

**Convergence note, after round 3.** Neon's counts went from two majors and three minors to none, and stayed at none. GLM had none. Neon found nothing introduced by a fix; the `kind` helper of the reuse findings came with fix round 1. No correctness or contract finding is open. Fix round 3 is one new name, and fix round 4 adds tests only. More than two fix rounds are complete, so the whole-change read is required.

### Whole-change read

`gemini:gemini-4-neon-high`, in a fresh session that had seen no earlier round, read all of the change. GPT is not eligible, because it wrote part of the contract.

- Target base: `93150b39e2ae51599949e40b2acb39ce291c0f87`.
- Pull request head: `43b6ce0a4d6766d3703f42d6063c92f108bed7be`, the reviewed head joined with `main`. `main` has gained five files since the base of the rounds, and this change touches none of them.
- Squash tree: `899f91292e6e883d65f4fca39e841729ccaa717b`.
- Verdict: PASS, 0 blockers, 0 majors, 3 minors. All three were missing tests, and fix round 4 added them:
  1. no example wrote `Mint(())` from outside the crate;
  2. no example changed `context`, `generation` or `nonce` of `CallerCap`, or `handle` or `nonce` of `HandleCap`;
  3. no test showed that one name does not cover another name, nor one rename another that shares one name with it.
- Read in full: the crate `ironafs-vfs` with its tests, the changed files of `ironafs-test-support`, `docs/specs/vfs-contract.md`, `docs/coding-standards.md`, `README.md`, and two files of `ironafs-time`. Read in part: ADR 0004, two files of `xtask`, and the two lock files (their changes only). It ran no code.

**Carried forward.** The reviewed head is one commit after that one, `ed02bf992c7e323519151a0e64b986647b347179`, tree `ab1f1c6127040f5fecddf8f32f713959239b31bd`. That commit adds 55 lines: six examples in a module comment and an item's comment, and one unit test. No line of the program changes, so the read stands; the same reviewer and GLM read the commit, and the checks ran again on it.

**Joined again with `main`.** `main` then gained one change, #474, the test cell's smoke command. The join is `6ab0ffd3`. The two sides have no file in common, and the difference between `main` and the join is the same patch as the difference between the earlier `main` and `7648f6d7`, the head before the join. #474 changes files of `xtask`, its specification and its records; this change uses nothing of them. So the reviews and the whole-change read are carried forward, and the full check and the reuse report ran again on the join.

The two commits between the reviewed head and the join, and every commit after the join, change this record only.

## Consistency pass

Commit: 6ab0ffd3c6b1bad6cea3cc28287810aea87e4008

- **A first list was discarded.** GPT had written it. GPT also wrote part of the contract that this change implements, so the workflow (§2, and §3, step 5) keeps it out of both seats of this pass.
- **Writer:** `glm:glm-5.3`, high effort, headless Claude Code, read-only. It wrote a fresh list without sight of the first one.
- **Verifier:** `gemini:gemini-4-neon-high`, Antigravity CLI. It judged every verdict on the reviewed head, in three parts, with the report's candidates and a clone of the code. It named eight false reasons, one verdict that was still to be written after the rename, and eleven imprecise reasons, and gave the corrected line for each; 20 lines are in its words. It found no copy that the list does not name. Fix round 4 added two definitions; GLM wrote their lines, Neon checked them and corrected one reason, and the other 115 lines were carried over by file, name and kind.
- **Pinned to the join.** Both seats judged the list at `ed02bf99`. The report was made again at the join, from `0920759e`: the same definitions, the same candidates and the same scores. Three candidates in `crates/xtask/src/cell/tests.rs` stand on other lines, and four numbers of candidates below the cap changed; the counts below are the new ones.
- **Report:** `cargo xtask reuse-report` from the base, floor 40, cap 5: 117 added definitions and none changed. 36 have no candidate. The highest score is 140. Eight definitions score 100 or more.
- **Cut by the cap:** 127 for `fmt` of `CallerCap`, `HandleCap`, `ExtensionError` and `Ingress`; 93 for `Mint::new` and `Extensions::new`; 27 for `name` in `src/invalidation/tests.rs`; 26 for `Mint::handle`; 25 for `Mint::caller`; 24 for `Flag::set`; 22 for `name` in `tests/it/invalidation.rs`; 18 for `Extension::critical`; 9 for `MAX_EXTENSIONS`; 7 for `kind`; 5 for `entries` and `Extensions::iter`; 4 for `ContextId` and `merge_of_a_rename_with_another_name_widens_to_all_entries`; 3 for `BindingId`, `CredentialGeneration`, `HandleId`, `RequestId`, `NodeId`, `Revision` and `Extension::tag`; 2 for `Extension::as_bytes`, `list_keeps_each_extensions_tag_flag_and_bytes`, `rights_and_entry_events_on_one_node_both_stay_pending` and `Reserved::refusal`; 1 for `MAX_EXTENSION_BYTES`, `binding` of both capabilities, `covers_counts_both_names_of_a_rename` and `covers_takes_a_rename_in_either_direction_as_the_same_names`.
- **Manual comparisons by the writer:** getters, constructors and `Debug` forms that hide a value, newtype ids, the trait doubles of the clock and seam tests, bounded lists, `merge` and `covers`, enums of reasons and their tests, `name` helpers, and the callers of the moved test flag, in all crates and `fuzz`.
- **Findings:** one, the accessor's name; fixed in round 3. None is open.
- **Rows without a verdict:** `Flag` and its `set` are gone from the clock's tests, and its three `Watch` methods moved unchanged. Two crate roots, one manifest and the list of integration tests are the report's manual rows.
- The pass was made after the first review seats and not before them, a departure from the workflow's step 5.

- [extends] crates/ironafs-test-support/src/flag.rs:19 - Flag	struct	589..643 | Widens the private Flag of clock/tests.rs into a public test-support item and adds Debug; the clock wait tests and vfs's ingress integration test use it.
- [extends] crates/ironafs-test-support/src/flag.rs:24 impl(Flag) set	fn	697..777 | Widens clock/tests.rs's private Flag::set into the public must_use constructor; the clock wait tests and vfs's ingress integration test call it.
- [new] crates/ironafs-test-support/src/flag/tests.rs:14 - Counted	struct	339..366 | Compared AdvanceOnFirstRead in clock/tests.rs, Flag in flag.rs, and AwakeFailed and Constant in ironafs-time's seam tests; none implements Waker, and this is the workspace's only Waker implementation.
- [new] crates/ironafs-test-support/src/flag/tests.rs:17 impl(Waker,for,Counted) wake	fn	397..465 | The workspace's only Waker implementation; the neighbouring AdvanceOnFirstRead registers a waker it discards, and the xtask pin-run candidates check teardown order, not wakes.
- [departure] crates/ironafs-test-support/src/flag/tests.rs:23 - flag_default_is_not_set	fn	469..549 | flag_set_is_set covers the set constructor beside it; this test pins Default's unset state, and each constructor keeps its own case so a change fails its own test.
- [departure] crates/ironafs-test-support/src/flag/tests.rs:28 - flag_set_is_set	fn	551..618 | flag_default_is_not_set covers the default beside it; this test pins the set constructor's state, a separate behaviour of the widened Flag.
- [reuses] crates/ironafs-test-support/src/flag/tests.rs:33 - flag_registers_and_never_wakes	fn	620..949 | Calls the item under test, Flag's register and deregister, with the module's own Counted waker and the Registration the flag assigns; no similar test stays separate.
- [new] crates/ironafs-vfs/src/capability.rs:152 - BindingId	struct	4777..4875 | Compared ironafs-rx's ConnId and ServiceId and the new sibling ids, ingress's RequestId and invalidation's NodeId and Revision; each names a different value, and the pure crate takes no wire type.
- [departure] crates/ironafs-vfs/src/capability.rs:156 - ContextId	struct	4935..5033 | ironafs-sim's model types hold a name-equal ContextId, a client's u32 context for access masks; this one is the daemon-issued u64 contract id, and the pure crate takes no type from the test-only simulator.
- [new] crates/ironafs-vfs/src/capability.rs:163 - CredentialGeneration	struct	5275..5384 | Compared ironafs-rx's EndpointGeneration and the new sibling ids; a wire endpoint's socket generation is not a credential context's generation, and the pure crate takes no wire type.
- [new] crates/ironafs-vfs/src/capability.rs:167 - HandleId	struct	5423..5520 | Compared ironafs-rx's ConnId and the new sibling ids; nothing in the workspace names an open handle in the core, and the pure crate takes no wire type.
- [new] crates/ironafs-vfs/src/capability.rs:175 - Attestation	enum	5812..6375 | Compared ironafs-os's PeerCredentials and the crate's existing enums; none states a front end's caller, and the pure crate takes no operating-system type.
- [new] crates/ironafs-vfs/src/capability.rs:243 - Mint	struct	8080..8117 | Compared xtask's crate-internal Entering(()) mark and private-unit-field error structs RngError and SecurityFailure; none is a public one-constructor capability mint, which the contract makes Mint.
- [new] crates/ironafs-vfs/src/capability.rs:252 impl(Mint) new	fn	8189..8379 | Compared config's Builder::new, crypto's Hasher::new and State::new, ironafs-events' Counter::new and ironafs-fuse's Session::new; each builds a distinct type, and a mint holds no state to build.
- [new] crates/ironafs-vfs/src/capability.rs:260 impl(Mint) caller	fn	8607..8919 | Compared sibling Mint::handle, which mints a HandleCap with different fields, and the report's render_model, parse, parse_vectors, read_case and InitRequest::seven; none mints a caller capability.
- [new] crates/ironafs-vfs/src/capability.rs:279 impl(Mint) handle	fn	9145..9349 | Compared sibling Mint::caller, which mints a CallerCap with different fields, and the report's render_model, parse, parse_vectors, read_case and InitRequest::seven; none mints a handle capability.
- [new] crates/ironafs-vfs/src/capability.rs:296 - CallerCap	struct	9703..9847 | Compared ingress's Ingress and ironafs-rx's Reply, records with public fields, and the sibling HandleCap; no existing type carries a caller's authority.
- [departure] crates/ironafs-vfs/src/capability.rs:306 impl(CallerCap) binding	fn	9909..9994 | HandleCap::binding stays separate: Rust gives each type its own inherent method, both return a private BindingId field, and the contract specification gives both capability types display accessors.
- [new] crates/ironafs-vfs/src/capability.rs:312 impl(CallerCap) context	fn	10043..10128 | Compared the sibling accessors of this impl block and HandleCap's; each returns its own private field, and the workspace has no shared accessor trait to call.
- [new] crates/ironafs-vfs/src/capability.rs:318 impl(CallerCap) generation	fn	10185..10287 | Compared the sibling accessors of this impl block and HandleCap's; each returns its own private field, and no workspace item exposes a credential generation.
- [departure] crates/ironafs-vfs/src/capability.rs:324 impl(CallerCap) nonce	fn	10334..10410 | HandleCap::nonce stays separate: Rust gives each type its own inherent method, both return the private nonce the core checks by, and no shared trait exists.
- [departure] crates/ironafs-vfs/src/capability.rs:330 impl(fmt,::,Debug,for,CallerCap) fmt	fn	10450..10757 | Debug for HandleCap stays separate because each type needs its own impl; both follow the workspace's finish_non_exhaustive style, hiding the nonce while showing their own fields.
- [new] crates/ironafs-vfs/src/capability.rs:350 - HandleCap	struct	11275..11362 | Compared the sibling CallerCap, which derives Clone; HandleCap stays uncloneable because release takes it by value, and no existing type carries a handle's authority.
- [departure] crates/ironafs-vfs/src/capability.rs:359 impl(HandleCap) binding	fn	11423..11508 | CallerCap::binding stays separate: Rust gives each type its own inherent method, both return a private BindingId field, and the contract specification gives both capability types display accessors.
- [new] crates/ironafs-vfs/src/capability.rs:365 impl(HandleCap) handle	fn	11551..11633 | Compared Mint::handle, a constructor that shares only the name, and the sibling accessors; an accessor returning the private handle field has no equivalent.
- [departure] crates/ironafs-vfs/src/capability.rs:371 impl(HandleCap) nonce	fn	11680..11756 | CallerCap::nonce stays separate: Rust gives each type its own inherent method, both return the private nonce the core checks by, and no shared trait exists.
- [departure] crates/ironafs-vfs/src/capability.rs:377 impl(fmt,::,Debug,for,HandleCap) fmt	fn	11796..12050 | Debug for CallerCap stays separate because each type needs its own impl; both use finish_non_exhaustive to hide the nonce and show their own fields.
- [new] crates/ironafs-vfs/src/capability/tests.rs:10 - NONCE	const	281..343 | Compared the crate's other module-local fixtures, invalidation's DATA and ATTRIBUTES and extension's plain helper, and the sim's four-byte request nonce; nothing supplies a 128-bit capability nonce, so the module pins its own input.
- [departure] crates/ironafs-vfs/src/capability/tests.rs:13 - caller_capability_carries_what_was_minted	fn	345..684 | handle_capability_carries_what_was_minted covers the handle capability; this test covers CallerCap's own accessors, and the contract keeps the two capability kinds as separate types.
- [departure] crates/ironafs-vfs/src/capability/tests.rs:22 - handle_capability_carries_what_was_minted	fn	686..938 | caller_capability_carries_what_was_minted in the same module covers the caller capability's accessors; this one checks HandleCap's own set, binding, handle and nonce; different types, so the tests stay apart.
- [departure] crates/ironafs-vfs/src/capability/tests.rs:30 - capability_debug_hides_the_nonce	fn	940..1479 | reply_debug_shows_no_bytes in ironafs-fuse's reply tests covers Reply's debug hiding its bytes; this one covers both capability types' debug hiding the nonce and showing the binding; separate types and crates keep the tests apart.
- [new] crates/ironafs-vfs/src/commit.rs:15 - CommitReason	enum	612..1134 | Compared HealthReason in ironafs-events metrics and SyntaxReason and CellReason in ironafs-config diagnostics: documented reason enums of other domains; none names why a handle's dirty data is committed.
- [new] crates/ironafs-vfs/src/extension.rs:24 - MAX_EXTENSIONS	const	1009..1046 | Compared DEPTH_MAX in ironafs-xdr limits, MAX_NAME_BYTES in the name module and the config syntax caps: each bounds a different payload; no shared extension-count bound exists.
- [new] crates/ironafs-vfs/src/extension.rs:28 - MAX_EXTENSION_BYTES	const	1158..1202 | Compared MAX_LINE_BYTES and MAX_DEFINITIONS in ironafs-config syntax and MAX_NAME_BYTES in the name module: caps of other payloads; the contract's 4,096-byte extension budget has no existing constant.
- [new] crates/ironafs-vfs/src/extension.rs:32 - Extension	struct	1269..1386 | Compared Encoded in ironafs-events fit, which holds bytes and a truncated flag, and Name in the name module: neither is a tagged arm marked critical; no equivalent found.
- [new] crates/ironafs-vfs/src/extension.rs:41 impl(Extension) tag	fn	1438..1509 | Compared Name::as_bytes in the name module and the capability accessors: one-line per-type field getters; no shared getter can serve an extension's tag.
- [new] crates/ironafs-vfs/src/extension.rs:48 impl(Extension) critical	fn	1630..1712 | Compared FieldSpec::required, Encoded::truncated and Event::is_direct in ironafs-events: one-line bool getters on their own types, with and without an is_ prefix; no item can be reused across types.
- [departure] crates/ironafs-vfs/src/extension.rs:54 impl(Extension) as_bytes	fn	1751..1826 | Reply::as_bytes in ironafs-fuse, Encoded::bytes in ironafs-events, Reference::as_bytes in ironafs-crypto and Name::as_bytes here each borrow another type's private bytes; Extension keeps its own inherent accessor because its payload field is private to Extension.
- [new] crates/ironafs-vfs/src/extension.rs:61 - Extensions	struct	1887..2005 | Compared RefusalRules in ironafs-config schema, a Vec wrapper without insert checks, and FrontStream in ironafs-sim, a bounded queue of another item type: no list enforces count, byte and duplicate-tag bounds on insert.
- [new] crates/ironafs-vfs/src/extension.rs:69 impl(Extensions) new	fn	2052..2180 | Compared Builder::new in ironafs-config's syntax document and this crate's Mint::new and Name::new: each type keeps its own constructor; an empty list has no checks to share.
- [new] crates/ironafs-vfs/src/extension.rs:86 impl(Extensions) push	fn	2685..3359 | Compared FrontStream::push in ironafs-sim, which appends without copying a payload or checking tags and answers bool, and Lexer::push in xtask: no shared bounded-append item; this crate depends only on ironafs-time.
- [new] crates/ironafs-vfs/src/extension.rs:108 impl(Extensions) iter	fn	3419..3507 | Compared RefusalRules::iter in ironafs-config schema and ForgetBatch::iter in ironafs-fuse request: each exposes its own collection's iterator; Extensions needs its own over its items.
- [new] crates/ironafs-vfs/src/extension.rs:116 impl(Extensions) first_unknown_critical	fn	3701..3929 | Compared the sibling ignored_tags in the same impl, the report's only candidate, and a search of crates and fuzz for other first-unknown lookups: none exists; this lookup is new with Extensions.
- [new] crates/ironafs-vfs/src/extension.rs:126 impl(Extensions) ignored_tags	fn	4198..4437 | Compared the sibling first_unknown_critical in the same impl, the report's only candidate, and the same search: no existing item yields a list's unknown non-critical tags.
- [new] crates/ironafs-vfs/src/extension.rs:138 - ExtensionError	enum	4656..4935 | Compared NameError in the name module, why bytes are not a name, and EncodeError in ironafs-events fit: different refusal sets; no equivalent error type for extension-list bounds.
- [departure] crates/ironafs-vfs/src/extension.rs:148 impl(core,::,fmt,::,Display,for,ExtensionError) fmt	fn	4986..5311 | ConfigError's Display in ironafs-fuse init is the top match and NameError's Display in the name module has the same shape; each error type formats its own texts, and these three refusals belong to extension lists.
- [new] crates/ironafs-vfs/src/extension/tests.rs:14 - plain	fn	412..618 | Compared plain in ironafs-config's syntax integration tests, which strips positions, and plain in xtask's fuzz manifest, a path predicate: private helpers of other crates; neither builds an extension list.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:23 - list_keeps_each_extensions_tag_flag_and_bytes	fn	620..983 | Integration test list_holds_exactly_the_extensions_within_its_bounds checks bounds, tags and payload lengths with critical fixed false and zero bytes; this unit test checks critical flags and non-zero payload bytes through iter against literal values.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:34 - extension_caps_are_16_extensions_and_4096_bytes	fn	985..1128 | Keeps its own literal expected values, 16 and 4,096 from the contract specification, not a value taken from the program; it pins both caps against silent drift.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:40 - list_refuses_one_extension_over_the_byte_cap	fn	1130..1372 | list_accepts_one_extension_at_the_byte_cap covers the boundary's accept side and list_refuses_more_than_its_byte_cap_in_total the summed side; this one covers one arm alone past the cap; the cases stay apart.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:50 - list_accepts_one_extension_at_the_byte_cap	fn	1374..1528 | Neighbour list_refuses_one_extension_over_the_byte_cap refuses one byte past the cap; this one accepts exactly at it; the refuse and accept sides of one boundary stay apart.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:56 - list_refuses_more_than_its_count_cap	fn	1530..1753 | Neighbour list_refuses_more_than_its_byte_cap_in_total covers the byte cap; this one covers the count cap with a full sixteen-arm list; two bounds, two tests.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:64 - list_refuses_more_than_its_byte_cap_in_total	fn	1755..2081 | Neighbours list_refuses_more_than_its_count_cap and list_refuses_one_extension_over_the_byte_cap cover the other refusals; this one crosses the byte cap only through the payload sum, each arm within it.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:74 - list_refuses_a_second_extension_with_the_same_tag	fn	2083..2315 | The neighbouring refusal tests cover the count and byte bounds; this one covers the third refusal, a repeated tag, on the plain fixture's list; a different error path needs its own test.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:82 - list_reports_the_count_then_the_bytes_then_the_tag	fn	2317..2651 | Neighbour list_refuses_one_extension_over_the_byte_cap checks one bound alone; this one pushes past multiple limits at once to check refusal order, count then bytes then tag.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:96 - first_unknown_critical_finds_the_first_one_not_known	fn	2653..2896 | Neighbour first_unknown_critical_passes_known_critical_and_unknown_plain_ones covers the none outcome; this one covers some: the first unknown critical of several, in list order; the outcomes stay apart.
- [departure] crates/ironafs-vfs/src/extension/tests.rs:105 - first_unknown_critical_passes_known_critical_and_unknown_plain_ones	fn	2898..3177 | Neighbour first_unknown_critical_finds_the_first_one_not_known covers the some outcome; this one covers none: a known critical among unknown plain arms, and the empty list; the outcomes stay apart.
- [reuses] crates/ironafs-vfs/src/extension/tests.rs:113 - ignored_tags_names_unknown_plain_extensions_and_no_critical_one	fn	3179..3407 | Calls the module's plain fixture with one critical push added and asserts ignored_tags yields the literal tags [5, 7]; compared ironafs-sim's break-reset test, unrelated.
- [departure] crates/ironafs-vfs/src/ingress.rs:23 - RequestId	struct	948..1046 | ConnId in ironafs-rx and the capability ids are the same newtype shape; a request names one open request of one binding, a different identity, and mixed ids must not compile.
- [new] crates/ironafs-vfs/src/ingress.rs:32 - Ingress	struct	1387..1625 | No existing record holds a request's arrival and cancel token; compared ironafs-rx's Reply and ReplyEvidence, transport reply timing records, and ironafs-time, which holds the parts but no request record.
- [new] crates/ironafs-vfs/src/ingress.rs:42 impl(fmt,::,Debug,for,Ingress) fmt	fn	1661..1955 | WatchRef is a watch trait object without Debug, so Ingress cannot derive it; compared the manual Debug impls for EventBuilder and ServerText in ironafs-events and Ignored in ironafs-config, each formatting a different interior.
- [departure] crates/ironafs-vfs/src/invalidation.rs:29 - NodeId	struct	1214..1309 | BindingId and HandleId in capability.rs and ConnId in ironafs-rx are the same shape; a node id names a node the core gave the layer, another identity domain, so the newtype stays separate.
- [departure] crates/ironafs-vfs/src/invalidation.rs:37 - Revision	struct	1646..1743 | EndpointGeneration in ironafs-rx and CredentialGeneration in capability.rs are u64 counters; a revision is one binding's event sequence, compared only within that binding, so it keeps its own type.
- [departure] crates/ironafs-vfs/src/invalidation.rs:43 - Scope	enum	1906..2173 | Config's Scope in schema.rs is a refusal rule's cell scope, All or one cell; this Scope is invalidation reach ordered from object to server; ironafs-vfs depends only on ironafs-time, so the values stay separate.
- [new] crates/ironafs-vfs/src/invalidation.rs:56 - Entries	enum	2246..2787 | No existing enum widens directory entry purges; compared config's Scope (one cell versus all) and ironafs-cache's PlanStep::Rename, a state-directory plan step pairing a directory with StoreName values rather than a VFS invalidation purge over Name values.
- [new] crates/ironafs-vfs/src/invalidation.rs:75 impl(Entries) purges	fn	2880..3102 | No existing predicate checks whether an entry purge reaches a Name; compared Entries's derived PartialEq, which a reversed rename defeats, and ironafs-cache's Disk::rename, a trait method that replaces one StoreName with another rather than matching VFS names.
- [new] crates/ironafs-vfs/src/invalidation.rs:86 - Rights	enum	3147..3309 | No existing enum says whose rights changed; compared config's Scope, one cell versus all for refusal rules, and ironafs-os fdpass's Message::Rights, a descriptor-passing control message, both other domains.
- [new] crates/ironafs-vfs/src/invalidation.rs:96 - Effects	struct	3412..3757 | No existing record unions pending changes; compared xtask's DocSyntax, a doc reader's three flags, and the sim model's state structs, whose bools track their own modules, neither a contract value carried per node.
- [new] crates/ironafs-vfs/src/invalidation.rs:109 impl(Effects) NONE	const	3797..3926 | No zero value for Effects exists elsewhere; compared Limits::NONE in ironafs-events and Purposes::NONE in xtask, zero values of other types whose naming this const follows.
- [new] crates/ironafs-vfs/src/invalidation.rs:121 impl(Effects) merge	fn	4300..4965 | No existing item merges effects or widens enum values; compared DocSyntax::merge in xtask's doc reader, a private flag union, and reuse_report's merge_base, a git helper, neither on contract values.
- [new] crates/ironafs-vfs/src/invalidation.rs:142 impl(Effects) covers	fn	5181..6047 | No existing predicate says one effects set subsumes another; compared config Rule::covers, a rule against one cell, and the equality predicates the report lists, which compare same-shaped values.
- [new] crates/ironafs-vfs/src/invalidation.rs:163 - Invalidation	struct	6124..6420 | No existing delivery record exists; compared ironafs-rx's Incoming and ReplyEvidence, records of a transport call's arrival, which carry no scope, effects or revision.
- [new] crates/ironafs-vfs/src/invalidation.rs:178 - Overflow	struct	6613..6752 | No existing value carries an overflow's revision; compared test-support's TimeOverflow, a clock-advance error, and the xdr sizing test's overflow case, a cap check on a synthetic layout.
- [departure] crates/ironafs-vfs/src/invalidation.rs:185 - Event	enum	6804..6983 | Name-equal to ironafs-events's Event struct (a logging record) and ironafs-sim's private witness Event, and distinct from ironafs-sim's EventKind trace enum; this is a binding's two-variant invalidation stream message, and ironafs-vfs depends only on ironafs-time.
- [new] crates/ironafs-vfs/src/invalidation.rs:199 - Ack	enum	7435..7793 | No existing acknowledgement exists; compared ironafs-rx's Response, an answer to an incoming call with reply bytes or an abort, an ack instead answers a binding's open delivery with a revision.
- [new] crates/ironafs-vfs/src/invalidation.rs:226 - PurgeFailed	enum	8492..8993 | No existing report type exists; compared VfsError, the contract's error the core answers with, and Ack, the sibling this module adds: a purge failure is an untrusted binding report answering an open delivery.
- [new] crates/ironafs-vfs/src/invalidation.rs:247 impl(PurgeFailed) node	fn	9055..9222 | No accessor extracts these variants' node; compared cache's DiskOp::name, which maps an op to its trace name, and capability's binding getters, which read struct fields, other jobs on other types.
- [new] crates/ironafs-vfs/src/invalidation.rs:255 impl(PurgeFailed) revision	fn	9298..9483 | No accessor extracts these variants' revision; compared xdr Error's named and limit, builder setters on an error, and capability's binding getters, struct field readers, none returns a report's revision.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:10 - DATA	const	337..407 | Fills its untouched fields from the module's own Effects::NONE with struct-update syntax; the report's os and xdr DATA consts are a wire byte and a sizing cap, other jobs.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:15 - ATTRIBUTES	const	409..491 | Fills its untouched fields from Effects::NONE with struct-update syntax, like DATA beside it; the report lists no candidates, and DATA sets the data flag instead of attributes.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:20 - name	fn	493..556 | Calls Name::new, the name module's only constructor, as the name module's own tests do, adding only unwrap for fixed valid inputs; the tests/it helper is Source-driven and stays across the binary boundary.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:24 - entries	fn	558..677 | Builds its fixture from Effects::NONE with struct-update syntax, like DATA and ATTRIBUTES; config's Document::entries reads a parsed document's rows, other jobs.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:31 - rights	fn	679..793 | Builds its fixture from Effects::NONE, like the entries helper beside it; xdr Error's named and limit set an error builder's fields, and Property::seed fixes a property's seed, other jobs.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:39 - merge_keeps_data_and_attributes_from_either_side	fn	795..1054 | Calls merge on the module's DATA and ATTRIBUTES fixtures in both orders and asserts both flags; the report lists no candidates, and the sibling tests pin entries and rights cases.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:49 - merge_into_an_empty_slot_takes_the_event	fn	1056..1257 | Merges into Effects::NONE with the entries and name fixtures; the expected slot is the merged event itself, and the filled-slot and same-name siblings pin other slot states.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:56 - merge_of_the_same_entry_name_keeps_it	fn	1259..1483 | Merges two same-name events built with the entries and name fixtures and expects the input's own value; the different-names and rename siblings pin the widen arms, apart from this keep arm.
- [reuses] crates/ironafs-vfs/src/invalidation/tests.rs:63 - merge_of_different_entry_names_widens_to_all_entries	fn	1485..1711 | Merges different-name events built with the entries and name fixtures; the expected All is the merge rule's own widening value, and the same-name and rename siblings pin the other arms beside it.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:70 - merge_of_a_rename_with_another_name_widens_to_all_entries	fn	1713..2155 | Sibling merge_of_different_entry_names_widens_to_all_entries covers plain names widening; this one merges a rename slot with a single-name event and an identical rename, separate rules that must fail separately. Both use the module's entries and name fixtures.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:85 - merge_into_all_entries_stays_all_entries	fn	2157..2358 | Sibling merge_of_different_entry_names_widens_to_all_entries covers widening into All; this one pins a slot already at All staying All when a name merges in, a distinct case that must stay apart.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:92 - merge_of_rights_for_one_context_keeps_it	fn	2360..2596 | Sibling merge_of_rights_for_different_contexts_widens_to_all_contexts covers the widening side; this one keeps one context's rights, mirroring merge_of_the_same_entry_name_keeps_it on the entries side. Distinct cases through the rights fixture.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:99 - merge_of_rights_for_different_contexts_widens_to_all_contexts	fn	2598..2837 | Sibling merge_of_rights_for_one_context_keeps_it covers the keep side; this one widens two contexts to Rights::All, the rights analogue of merge_of_different_entry_names_widens_to_all_entries. Distinct cases, must stay apart.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:106 - rights_and_entry_events_on_one_node_both_stay_pending	fn	2839..3148 | Sibling merge_of_rights_for_one_context_keeps_it and the entries merges each stay within one field; this one merges a rights event with an entries event in one slot and keeps both pending. A cross-field case, must stay apart.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:114 - covers_is_true_for_a_wider_slot_and_false_for_a_narrower_one	fn	3150..3721 | Sibling covers_needs_each_effect_asked_for pins each single effect alone; this one pins one wide slot covering one narrow slot, and not the reverse, across all four fields at once. Distinct cases, must stay apart.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:134 - covers_needs_each_effect_asked_for	fn	3723..4269 | Sibling covers_is_true_for_a_wider_slot_and_false_for_a_narrower_one covers one wide-narrow pair; this one iterates every single-effect value checking NONE never covers, each covers itself and NONE. Separate rules, must stay apart.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:154 - covers_takes_all_contexts_as_wider_than_one_and_no_other_context	fn	4271..4592 | Sibling covers_takes_all_entries_as_wider_than_any_names is the entries-side asymmetry; this one pins one context covering neither another context nor All, while All covers one. Distinct rights cases, must stay apart.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:164 - covers_takes_all_entries_as_wider_than_any_names	fn	4594..4978 | Sibling covers_takes_all_contexts_as_wider_than_one_and_no_other_context is the rights-side asymmetry; this one pins Entries::All covering a name and a rename while neither covers All. Distinct entry cases, must stay apart.
- [new] crates/ironafs-vfs/src/invalidation/tests.rs:179 - scope_orders_from_object_to_server	fn	4980..5169 | No equivalent found. Compared ironafs-time's ordering_is_chronological_across_1970 and ironafs-events' limit index-bounds assertions; neither pins a contract enum's declared narrowest-to-widest order, which the derived Ord takes from the declaration.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:186 - covers_counts_both_names_of_a_rename	fn	5171..5521 | Sibling covers_takes_a_rename_in_either_direction_as_the_same_names and one_name_never_covers_a_rename cover the swapped pair and the single-name side; this one pins a rename covering each of its two names and no third. Must stay apart.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:197 - covers_takes_a_rename_in_either_direction_as_the_same_names	fn	5523..5872 | Sibling covers_counts_both_names_of_a_rename covers a rename against single names; this one pins a forward rename covering the backward one, both directions. The direction-symmetry rule stays its own case.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:211 - covers_no_name_that_was_not_purged	fn	5874..6236 | `covers_counts_both_names_of_a_rename` and `one_name_never_covers_a_rename` keep the neighbouring cases of names against renames. This test stays apart to assert, through the same `entries` and `name` fixtures, one name against another and a rename against a rename sharing only its from-name.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:212 covers_no_name_that_was_not_purged rename_to	closure	5928..6065 | Sibling tests such as `covers_counts_both_names_of_a_rename` and `covers_takes_a_rename_in_either_direction_as_the_same_names` bind renames inline through `entries` and `name`. This closure calls `entries` and `name` with a fixed from-name and supplied to-name so both calls share `from` without repeating the literal.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:224 - one_name_never_covers_a_rename	fn	6238..6520 | Sibling covers_counts_both_names_of_a_rename covers the rename side; this one pins the asker's side, a single name never covering a rename even when it matches one name of the pair. Must stay apart.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:234 - purge_failed_names_its_node_and_revision_for_a_delivery	fn	6522..6786 | Sibling purge_failed_names_its_node_and_the_overflow_revision covers the OverflowNode report; this one covers the Node delivery, whose revision is the slot's latest merge, not the overflow's. The two variants stay separate tests.
- [departure] crates/ironafs-vfs/src/invalidation/tests.rs:244 - purge_failed_names_its_node_and_the_overflow_revision	fn	6788..7058 | Sibling purge_failed_names_its_node_and_revision_for_a_delivery covers the Node report; this one covers OverflowNode, whose revision is the overflow's own. Two variants, two tests, through the same node and revision accessors.
- [new] crates/ironafs-vfs/src/reserved.rs:19 - Reserved	enum	528..1534 | No equivalent found. Compared the contract's other value enums, VfsError, Scope, Entries, Rights and ExtensionError, and searched the reserved-operation names across the workspace; none lists the operations the contract reserves until a volume offers them.
- [new] crates/ironafs-vfs/src/reserved.rs:50 impl(Reserved) refusal	fn	1693..1786 | No equivalent found. The five refusal candidates, the ironafs-os target gate, peer invariants' PeerError conversion, and the xtask cell, os gate and reuse_report wrappers, shape refusal text or extract failures; this one returns the contract's NotSupported.
- [departure] crates/ironafs-vfs/src/reserved/tests.rs:11 - kind	fn	325..628 | The variants! macro's generated exhaustive match does this job in ironafs-config's own unit tests; a pure crate's unit tests may take only Property and Source from ironafs-test-support, so this slot match stays local.
- [departure] crates/ironafs-vfs/src/reserved/tests.rs:23 - every_reserved_refused_as_not_supported	fn	630..1345 | The variants! macro enumerates a contract enum's variants the same way in ironafs-config's own unit tests; a pure crate's unit tests may take only Property and Source from ironafs-test-support, so this enumeration stays local.
- [new] crates/ironafs-vfs/src/reserved/tests.rs:24 every_reserved_refused_as_not_supported rename	closure	689..793 | No equivalent found. Compared the local shorthand closures in ironafs-events' event tests and ironafs-sim's sched tests; each wraps its own test's values, and no item constructs RenameFlags, which this change introduces.
- [departure] crates/ironafs-vfs/tests/it/extension.rs:12 - is_within_bounds	fn	445..765 | Follows is_component in tests/it/name_invariants.rs, which states one rule without the crate's code; this one states the extension caps and tag uniqueness independently of MAX_EXTENSIONS and MAX_EXTENSION_BYTES so the oracle is not the code under test.
- [new] crates/ironafs-vfs/tests/it/extension.rs:23 - pushes	fn	866..1124 | No equivalent generator. Compared the name-length generator in tests/it/name.rs, sha256_split's generate, the events arbitrary_event generators and cell_name's valid_input; none draws tag and length lists around a count cap and a byte cap.
- [departure] crates/ironafs-vfs/tests/it/extension.rs:32 - list_holds_exactly_the_extensions_within_its_bounds	fn	1126..1999 | Takes its expected acceptance from its own is_within_bounds statement, not from the program's caps; the unit tests list_refuses_one_extension_over_the_byte_cap, list_refuses_more_than_its_count_cap and list_refuses_a_second_extension_with_the_same_tag pin single refusals and stay apart.
- [new] crates/ironafs-vfs/tests/it/ingress.rs:12 - ingress	fn	334..667 | No item builds an Ingress. Draws the arrival through SeededClock::starting_at and Clock::sample and takes the extracted Flag as the cancel token; compared clock/tests.rs at and sample and the from_seed clock fixtures in other it-tests.
- [departure] crates/ironafs-vfs/tests/it/ingress.rs:26 - ingress_debug_shows_the_request_arrival_and_whether_it_was_cancelled	fn	669..1096 | Keeps the expected Debug fragments by hand, the request id, the arrival's nanos and the cancelled flag, so a Debug change fails the test; ironafs-events' debug_shows_no_field_value checks redaction, a different job.
- [departure] crates/ironafs-vfs/tests/it/invalidation.rs:10 - name	fn	326..428 | The private unit helper name in src/invalidation/tests.rs takes bytes and is unreachable from tests/it; this integration-test helper draws a pick from Source before calling Name::new, so it stays separate.
- [new] crates/ironafs-vfs/tests/it/invalidation.rs:14 - effects	fn	430..1030 | No equivalent found; compared src/invalidation/tests.rs fixtures DATA and ATTRIBUTES (fixed constants) and entries and rights (single-field constructors taking an argument): none draws all four fields from Source, and no other crate generates Effects.
- [reuses] crates/ironafs-vfs/tests/it/invalidation.rs:38 - merged_effects_cover_both_sides	fn	1032..1546 | Calls Property::new and Property::check with the file's effects generator (which calls name) and asserts through Effects::merge and Effects::covers; the unit tests in src/invalidation/tests.rs pin hand-built cases beside it.

Written by claude-code:claude-opus-5-6 for the maintainer.
