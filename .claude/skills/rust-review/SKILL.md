---
name: rust-review
description: Use for the Rust house rules, and for every change in the consistency pass's scope (`docs/workflow.md` §3a); Rust-specific checks apply where relevant. Triggers on "review", "check my code", before committing nontrivial Rust changes, and before pushing an implementer's or a model lane's diff (its consistency pass).
---

# Rust house-rules review

Walk-through order for a change. The rules, with their numbers, are in
`docs/coding-standards.md`; ADR 0001 and `docs/workflow.md` §3a–3c apply too.
Cite a rule number in any `#[expect(..., reason)]`.

## Every change

1. **Panics** (rule 1): no `unwrap`/`expect`/`panic!`/slice-indexing
   reachable from untrusted input (clippy denies them workspace-wide).
   Input is untrusted when a party outside the consumer's trust boundary
   can supply or influence it in supported use: fileserver replies,
   callbacks, XDR, local IPC, client configuration, data a foreign call
   wrote, and externally influenced fields in tool output or generated
   files, in `xtask` as much as in the client. Check each field's source
   against rule 1's lists. Automation trusts only files committed to the
   checkout it is built from: a pull request's head read by a checker
   built elsewhere is untrusted, and a check that gates a change trusts its
   files only when its code and its configuration both come from that
   change's checkout; one configured from elsewhere reads them as
   untrusted (rule 1's trust unit and gate condition). One field from a
   pull-request description, a tool's report of something it fetched,
   `cargo metadata`'s report (`--locked` or not), or registry data not
   read from a committed lock file makes the whole reader untrusted.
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
   AuriStor or kernel AFS/Rx source (ADR 0001's don't-copy rule); permissive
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
10. **Formats**: a change to a wire format or to the client's persistent
    state formats follows the `wire-format` skill (rule 9). Repository
    automation's formats, the source and build formats it reads and its own
    state files, are rule 15's.
11. **Comments and docs** (rule 14): no development narrative; a stated
    guarantee names what carries it; items cited by name; falsified comments
    fixed; `//!` on every module; `///` on public items and on private items
    with a contract; `# Errors`, `# Panics`, `# Safety` and
    `# Cancellation safety` where they apply; no bare `TODO` or `FIXME`.
12. **Tests and layout** (rules 15, 20): unit tests in `src/foo/tests.rs`,
    no `foo/mod.rs`; integration tests in one `tests/it/` binary starting
    with `#![cfg(test)]`; versions only in `[workspace.dependencies]`;
    named for the behaviour; from the contract, with the right kind of red
    evidence; a parser, decoder or validator of untrusted input, or one
    that rule 9, an ADR or a specification requires a fuzz target for even
    on trusted input, has property tests and a fuzz target, and a shared
    target's doc comment names each reader it covers; a
    repository-automation reader without a target says in its doc comment
    which fields it reads and which of rule 1's trusted sources each comes
    from (its own checkout's committed files, the operator's terminal, or a
    computation from those), and a gate also says its code and
    configuration both come from the checkout it reads; the most
    specific assertion, no `#[should_panic]`;
    deterministic; evidence lists the expected tests, the result, the exit
    status, the revision and the machine.
13. **Lint inheritance**: every crate's `Cargo.toml` has
    `[lints] workspace = true`.

## Consistency pass

Run by someone other than the author, on the implementer's diff, before the
review seats start.

- **Inventory by path.** Start from the complete changed-path list and read
  the full diff; in an implementer's working tree include intended new files
  still untracked. For each path in scope (`docs/workflow.md` §3a), list the
  added, deleted, moved or modified functions, `const` and `static` items,
  types, closures, inline logic, workflow steps and configuration entries.
  A path with no such change is recorded with the reason. The commands
  below are a first pass over Rust functions only: the regex misses some
  forms, such as `extern fn` without an ABI string or an attribute on the
  same line.

  ```sh
  RE='(pub(\([^)]*\))?[[:space:]]+)?((const|async|unsafe|extern "[^"]*")[[:space:]]+)*fn[[:space:]]'
  git diff <base> -- crates/ fuzz/ | grep -E "^[-+][[:space:]]*$RE"
  git ls-files -z --others --exclude-standard -- crates/ fuzz/ |
    xargs -0 grep -nE "^[[:space:]]*$RE" /dev/null
  ```

- **For each changed site**, test fixtures, case lists and expected results
  included, find the nearest existing equivalent or sibling. Reuse it, or
  extract the shared step, where both implement the same behaviour; if they
  stay separate, record the departure and its reason. Record the sites
  compared and the result. A partial copy that drops a step of the original
  is the defect to look for.
- **Compare with the neighbours** in the same module: error construction,
  lock and check order, naming, doc comments, test fixtures. Tests, test
  doubles and simulators are in scope; a fake that copies a production
  sequence drifts like any other copy.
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
- **Record** each finding with the item it should reuse or match, or which
  sites were compared when nothing was found.

## Async code additionally

14. Any fn used in `select!` documents `# Cancellation safety`.
15. No blocking syscalls or sustained CPU in async context.
16. Cleanup is an explicit `async fn shutdown()`; `Drop` never needs to await.
17. External I/O is wrapped in a timeout; prefer `JoinSet` and a cancellation
    token over bare `spawn`.

## Unsafe

18. `unsafe_code` is `forbid` workspace-wide. A crate that needs it (FSKit, SSPI or
    other OS bindings; never C Rx, ADR 0001) gets an ADR first, then runs
    at `deny` with named `#[expect(unsafe_code, reason = "…")]` sites (rule 5).
19. Every `unsafe` block and `unsafe impl` has `// SAFETY:` naming the
    invariant it upholds.

## Before commit

20. `cargo fmt`, `cargo clippy --all-targets` (with `--target` for every OS
    when code behind an OS `cfg` is touched; `docs/workflow.md` §3b) with no warnings, `cargo doc` without warnings,
    tests green.
21. New dependency: the `add-dependency` skill applies.
22. Commit message lowercase and short; attribution in the trailers and
    `docs/reviews/`, never in source (ADR 0002).
