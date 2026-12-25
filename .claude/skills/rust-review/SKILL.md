---
name: rust-review
description: Use for the Rust house rules, and for every change in the consistency pass's scope (`docs/workflow.md` §3a); Rust-specific checks apply where relevant. Triggers on "review", "check my code", before committing nontrivial Rust changes, and before pushing an implementer's or a model lane's diff (its consistency pass).
---

# Rust house-rules review

Walk-through order for a change. The rules, with their numbers, are in
`docs/coding-standards.md`; ADRs 0001 and 0007 and `docs/workflow.md` §3a–3c
apply too.
Cite a rule number in any `#[expect(..., reason)]`.

## Every change

1. **Panics**: no `unwrap`/`expect`/`panic!`/slice-indexing reachable from
   untrusted input (clippy denies them workspace-wide). Fileserver replies,
   callbacks, XDR, local IPC requests and config files are all untrusted.
   Tests may use them (`clippy.toml` allows them in tests only).
2. **Arithmetic on untrusted offsets/lengths** (rule 2): checked operations
   and fallible conversions; saturation only where the format or algorithm
   defines clamping.
   `overflow-checks = true` is on in release, but don't rely on it.
3. **Suppressions**: `#[expect(lint, reason = "…")]`, never bare `#[allow]`.
4. **Errors** (rules 4 and 21): IronAFS's own error types, in libraries and
   binaries alike; no third-party error crates. Display messages lowercase,
   no trailing period.
5. **SPDX header** present and in the form of `LICENSING.md`, "File
   headers": `GPL-3.0-or-later`. Nothing from OpenAFS,
   AuriStor or kernel AFS/Rx source (ADR 0001's don't-copy rule), and
   nothing from the kernel's FUSE implementation or libfuse's
   implementation files, which are not read either (ADR 0007); permissive
   third-party material keeps its notices and gets a `docs/provenance.md` row
   in the same commit.
6. **Structure** (rules 10–12): each new item sits with the subject whose
   invariant it implements. No split or abstraction justified by size alone.
   A file over 3,000 lines carries its written note. Names say what code
   does.
7. **Resource limits** (rule 3): wire lengths and counts are capped before
   allocation, and limits on queues, buffers and caches count bytes.
8. **Time and randomness** (rule 7): no direct `Instant::now`,
   `SystemTime::now` or random calls outside the injected seam.
9. **Secrets** (rule 8): zeroed on drop, compared in constant time, never in
    `Debug`, logs or errors.
10. **Formats**: any wire or on-disk format change follows the `wire-format`
    skill.
11. **Comments and docs** (rule 14): no development narrative; a stated
    guarantee names what carries it; items cited by name; falsified comments
    fixed; `//!` on every module; `///` on public items and on private items
    with a contract; `# Errors`, `# Panics` and `# Safety` where they apply;
    cancellation guarantees that are part of the contract, directly or by
    reference, under no required heading; no bare `TODO` or `FIXME`.
12. **Tests and layout** (rules 15, 20): unit tests in `src/foo/tests.rs`,
    no `foo/mod.rs`; integration tests in one `tests/it/` binary starting
    with `#![cfg(test)]`; a workspace member's versions only in
    `[workspace.dependencies]`; the excluded `fuzz/` crate states its own,
    with its own lock file; `ironafs-os` has none (ADR 0005, point 1.4);
    named for the behaviour; from the contract, with the right kind of red
    evidence; the most specific assertion, no `#[should_panic]`;
    deterministic; evidence lists the expected tests, the result, the exit
    status, the revision and the machine.
13. **Lint inheritance** (rules 5, 20): every workspace member's
    `Cargo.toml` has `[lints] workspace = true`, except that of
    `ironafs-os`, which carries the workspace's table with only
    `unsafe_code` changed, to `deny` (ADR 0005, point 1.5).
    `cargo xtask check-deps` checks both. The excluded `fuzz/` crate cannot
    inherit: compare its table with the workspace's by hand, `unsafe_code`
    still `forbid`.

## Consistency pass

The controller starts the pass before review. The verdict writer and a
verifier from a distinct non-author family follow `docs/workflow.md` §2,
§3 step 5 and §3a. Both use the consistency pass routing row in every
class. Apply the embargo rule and obtain the extra check after disclosure.

- **Inventory by path.** Read the full diff with
  `cargo xtask reuse-report <base>..<head>` from the merge base to the
  pull request head. For the author's whole-change check use
  `cargo xtask reuse-report --worktree <merge-base>`, including untracked files.
  Reconcile the report with every path in scope (`docs/workflow.md` §3a).
  Include removed, moved and re-declared items. Compare inline logic,
  workflow steps, configuration entries and every manual row by hand.
  Record the reason for a path with no changed site.
- **For each changed site**, test fixtures, case lists and expected results
  included, find the nearest existing equivalent or sibling. Reuse it, or
  extract the shared step, where both implement the same behaviour; if they
  stay separate, record the departure and its reason. Record the sites
  compared and the result. A partial copy that drops a step of the original
  is the defect to look for.
- **Compare with the neighbours** in the same module. Check error style,
  lock and check order, naming, doc comments, test layout and fixtures.
  Tests, test doubles and simulators are in scope. A fake that copies a
  production sequence drifts like any other copy.
- **Siblings.** Entry points implementing the same input contract share a
  reader; if they stay separate, check for the CI test of §3a (each reader
  fed the same accepted, refused and missing-input cases, each asserted
  against the expected outcome) and that it ran. Check each affected
  workflow step against its expected success and failure behaviour (a
  test-and-log step fails on a failed command and prints its log first),
  then compare it with its siblings. A missing test, a wrong behaviour or
  an unnamed difference is a finding.
- **Departures** from the neighbours are named, with the reason, in the
  change's description; an unnamed one is a finding.
- **Record** one verdict per added or changed function, `const`, `static`,
  type and named closure in the form in `docs/reviews/README.md`. Name the
  candidates inspected and account for the manual comparisons. Look beyond
  the list where needed, even when no candidate reached the floor.
  CI refuses `[new]` for a top score of 100 or more without exemptions.
- **Verify** each label and reason against the pinned diff, code and full
  report, even with no hits. Check actual use, the extension, sites
  compared, necessity of a departure or the reuse target and disposition
  of a finding, as applicable. A copy labelled `[reuses]` fails. Record
  both seats' coverage against one list. Regenerate after scoped changes
  and check the final set including revised reasons before finalisation.

## Threads, deadlines and cancellation

Rule 18 has the whole contract and its sources.

14. **Threads**: operation code is blocking code against the injected seams,
    with no async runtime. Only `ironafsd` and the thin drivers spawn
    threads in production; the core never spawns or sleeps.
15. **Locks**: taken in the order server, volume, object, chunk. None is held
    across an RPC wait, a disk write or a kernel notification, and no core
    lock at any yield point.
16. **Deadlines and cancellation**: `Clock::wait`, `Rpc::call` and
    `Rpc::accept` take a deadline and a cancel token. `Disk` calls take
    neither: the request's ingress-side completion owner handles expiry
    without waiting for the worker. Network and IPC I/O has a timeout.
17. **Shutdown**: every loop gets a `Cancel`, and its spawner joins its
    thread. Core code never relies on `Drop` for I/O.

## Unsafe

18. `unsafe_code` is `forbid` workspace-wide. A crate that needs it (FSKit, SSPI or
    other OS bindings; never C Rx, ADR 0001) gets an ADR first, then runs
    at `deny` through its own lint table (item 13) with named
    `#[expect(unsafe_code, reason = "…")]` sites (rule 5).
19. Every `unsafe` block and `unsafe impl` has `// SAFETY:` naming the
    invariant it upholds.

## Before commit

Before each commit, fixes included, isolate the intended contents. Run
`cargo xtask reuse-report --worktree HEAD` and rerun after edits. Inspect
strong matches and neighbours. Low or absent scores can hide partial
copies. Trace each caller, including unchanged callers and calls through
aliases or indirection. Report the command, base, comparisons and expected
and observed behaviour at each caller for the controller to check against
the commit. Reuse equivalents or explain departures in the handoff and PR.
Retain the whole-change check above.

20. `cargo fmt`, `cargo clippy --all-targets` (with `--target` for every OS
    when code behind an OS `cfg` is touched; `docs/workflow.md` §3b) with no warnings, `cargo doc` without warnings,
    tests green.
21. New dependency: the `add-dependency` skill applies.
22. Commit message lowercase and short; attribution in the trailers and
    `docs/reviews/`, never in source (ADR 0002).
