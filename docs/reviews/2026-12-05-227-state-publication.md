<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: a cell state record is published before its engine step (#227)

Issue [#227](https://github.com/ironafs/ironafs/issues/227), finding R10
of the consistency rescan (#220). Class S: it decides what a failed write
of the test cell's state file means for the in-memory record, the engine
step it guards, and teardown. `State::record` appended the object and
saved; on an error it took the object back out of memory, but an error
could come from removing the staged file after a rename that had taken
effect. Memory then lacked an object the saved file named, the engine
step was skipped, and a later recovery from the file could remove an
object the run never created.

The branch started from `5c5b1fd1`, the head of #226's pending branch,
which was stacked on #177's `fefd737e`, on `main` `911c21e4`. After #177
(`9e95be1b`), #231 (`d0e83590`) and #226 (`bebe53b3`) landed, it merged
#226's final head `1845e994` (`2376f6ad`), then `main` (`803d4329`); the
only conflict was the review index's rows, all kept. What those merges
brought beyond `5c5b1fd1` is #226's record, #177's last test fix in
`crates/xtask/src/fixture/tests.rs`, #231's `ironafs-xdr` and fuzz
target changes, and `docs/`: no file of this change but the review
index, and no contract it relies on (the cell code it builds on is
unchanged since `5c5b1fd1`). This change's own diff against `main` is
line for line the reviewed diff `5c5b1fd1..1a181040`, hunk positions
aside. So, under `docs/workflow.md` §3 step 8, the whole-change read in
"Seats" still covers the candidate and is not repeated.

## The design

Written by `claude-code:claude-opus-5-5` and reviewed before any code.

- **Publication.** `files::replace_staged` stages the new contents beside
  the target, renames them into place, and removes the staged file only
  when the write or the rename failed: after a rename that took effect
  nothing of the run's is left at the staged name. An error from it
  therefore means the file was not replaced, and `record`'s result alone
  tells the caller whether its intent was published. `write_staged` keeps
  its behaviour for the hook installer and the wipe capture. The wipe
  capture publishes by a hard link, which leaves the staged file to be
  removed. The hook installer's ordinary install also links, but a
  forced install publishes by a rename (`publish_hook`), so
  `write_staged`'s unconditional cleanup can report an error after a
  successful forced install if something else then holds the staged
  name: the shape #227 removes for the state file. That residual was
  present before #227 and is outside it; a follow-up is drafted.
- **Seam.** The staging steps go through a `Staging` trait (`Disk`, and
  the test double `Faults`), held by `State<S = Disk>`, so each record
  site is driven with its own write failing, through its real callers,
  with earlier records already in the file.
- **Readability.** The file a record publishes must be readable when the
  engine step is issued (issue property 1). Fix round 2 settles how: see
  the findings.

Revisions: 1 (sha256 `460fd8b345df204c`) and 2 (`99a531438f29f187`).
The issue's acceptance asked for each before-publication case to fail on
the pinned baseline; the baseline already handled those cases correctly
(the record was taken back out of memory on any error). The controller's
decision D5 settled it: before-publication reds come from deliberately
wrong implementations (W1, W2 and W5 below); the after-publication case
keeps its baseline red.

## The change

- **Commits,** all written by `claude-code:claude-opus-5-5`:
  `8e7b4139` (`replace_staged`, `Staging`, `Disk`, `Faults`),
  `95b5eabb` (the seam in `State`, `pin_command`'s staging parameter,
  the state tests, `FakeRun::read_at`), `0dfd07dd` (the record-site
  tests, `SharedRun`); fix round 1: `806676a0`, `c34ca33f`, `873f9f0c`;
  fix round 2: `d51198c4`; the Windows qualification: `d3915536`.
- **Paths:** `crates/xtask/src/files.rs`, `crates/xtask/src/files/tests.rs`,
  `crates/xtask/src/cell.rs`, `crates/xtask/src/cell/state.rs`,
  `crates/xtask/src/cell/archive.rs`, `crates/xtask/src/cell/install.rs`,
  `crates/xtask/src/cell/pin.rs`, and the tests of `cell`, `state`,
  `archive`, `install`, `pin` and `runtime`.
- **Tests.** 36 named cases. Each before-publication fault (create,
  write, partial write, rename, readability) is driven at
  `State::record`, the callee all three record sites share. At each
  record site (`prepare`'s base image and builder records, `install`'s
  image record), through its real callers and with earlier records in
  the file, a failed rename, no cleanup call after publication, and the
  record readable when its engine step is issued. Also `pin_command`'s
  error-to-teardown path, including a failed earlier removal finished by
  `down`; teardown's rewrite; and the files-level cases.

## Evidence

- EXECUTED, the baseline red, macOS 27.2.1 arm64, 2026-12-05: a temporary
  worktree at `5c5b1fd1` (never committed, removed after) with a
  `#[cfg(test)]` one-shot switch making `write_staged` report a cleanup
  failure after a successful publish, and five tests under the
  candidate's names, each with earlier records in the file and armed so
  the switch fires at the intended record (from an in-run hook for the
  builder, `pin_command` and image cases). Armed: 5 run, 5 failed, each
  at its result assertion with `Err(Io { "write the cell state file",
  <staged path>, "planted cleanup failure after publication" })`, after
  the assertion that the file already named the object had passed.
  Unarmed control: 5 passed.
- EXECUTED, plants on the candidate at `0dfd07dd`, each applied, run on
  the named tests and reverted: compiling stubs S0 (`replace_staged`
  does nothing) and S1 (`read_at` reads nothing), and wrong
  implementations W1 (no pop), W2 (save the old list, then push), W3
  (remove the staged name after a successful rename), W5 (`record`
  returns `Ok` on a failed save), W6 (no removal after a failure), W7
  (the cleanup error reported first), W8 (`write_staged` ignoring a
  cleanup failure after publication) and W9 (teardown's rewrite through
  a fresh `Disk`). Each failed every test the design names for it.
- EXECUTED, fix round 1: before the read-back, the unreadable cases
  failed (`Ok(())` where an error was expected; `PermissionDenied`
  reading the published file); the partial-write cases failed against W1
  and W6.
- EXECUTED, fix round 2, at `873f9f0c`: the FIFO case hung and nextest
  terminated it at 60 s; the write-only case failed. At `d51198c4` both
  pass. Against `replace_staged` without the `make_readable` call, the
  write-only case and both injected unreadable cases failed.
- EXECUTED at `d51198c4`, macOS 27.2.1 arm64, Rust 1.100.0,
  cargo-nextest 0.9.143: the 36 named tests (36 passed; `nextest list`
  selects exactly 36); `cargo nextest run --workspace --retries 0
  --no-tests fail` (1,567 passed); `cargo xtask check` exit 0; Clippy
  with `--all-targets --workspace` on the host and for
  `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin` and
  `x86_64-pc-windows-msvc`, no warnings; `cargo fmt --all --check`.
- EXECUTED at `d3915536`, which changes doc comments only: Clippy
  `--all-targets --workspace`, `cargo doc -p xtask --no-deps` (also with
  `--document-private-items`), `cargo fmt --all --check`, no warnings.
- Not run here: Linux and Windows hosts (CI's test job supplies Linux);
  the Unix write-only case's skip path, which runs only for an account
  that reads files whatever their mode.
- EXECUTED after the whole-change read's fixes, at `2f66b622` and with
  this record's edits: `cell::pin::tests::pin_teardown_removes_its_builders_and_only_the_base_it_pulled`
  passed; `cargo clippy --all-targets --workspace` no warnings; `cargo
  fmt --all --check`; `reuse lint` compliant.

## Seats

| Round | Seat | Served model, effort | Range or artefact | Verdict |
|---|---|---|---|---|
| Design 1 | Design review before code | `glm:glm-5.4`, high, research mode with read access | design revision 1 | FAIL, one major, seven minor |
| Design 2 | Verification of the design fix | `glm:glm-5.4`, high | design revision 2 | PASS, two minor findings and three nits |
| Code 1 | First reviewer, with the consistency pass | `glm:glm-5.4`, high | `5c5b1fd1..0dfd07dd` | PASS, no findings |
| Code 1 | Security review | `codex:gpt-6.2-sol`, xhigh, read-only (codex CLI) | `5c5b1fd1..0dfd07dd` | FAIL, one blocker, three major, two minor |
| Code 2 (fix round 1) | Verification at the security seat | `codex:gpt-6.2-sol`, xhigh, read-only (codex CLI) | `0dfd07dd..873f9f0c` | FAIL, one major introduced by the fix, one minor |
| Code 3 (fix round 2) | Verification at the security seat | `codex:gpt-6.2-sol`, xhigh, read-only (codex CLI) | `873f9f0c..d51198c4` | FAIL, one major introduced by the fix |
| Refutation | Deferral of security findings 1-3 | `glm:glm-5.4`, max | `5c5b1fd1..0dfd07dd` | 1, 2 and 3 STAND, on conditions |
| Refutation | Deferral of the Windows major | `glm:glm-5.4`, max | `d51198c4` | STANDS, on conditions |
| Whole change | `docs/workflow.md` §3 step 8, fresh session | `glm:glm-5.4`, high | `5c5b1fd1..a249288c` | PASS, three minor findings |

Neither reviewing family wrote any of the design or the code. Every run
read a frozen copy and passed its lane's checks (served model and effort
from the lane's own log, completion, the check code echoed). No lane
reports quota headroom ("not reported").

The security seat's last verdict was FAIL, closed by the upheld
deferral, not by a pass: GPT is not credited as a reviewer of the final
change. Two fix rounds ran, so the whole-change read of
`docs/workflow.md` §3 step 8 ran before merge (below).

## Findings

### Design

| # | Seat | Severity | Finding | Origin, kind | Disposition |
|---|---|---|---|---|---|
| F1 | Design 1 | major | No baseline red was planned for the after-publication case; every red was a plant on the candidate. | design revision 1; evidence | Revision 2 plans the baseline step (a test-only switch on a temporary branch at the base, five tests); probed, then executed (evidence). |
| F2 | Design 1 | minor | The new field breaks five test `State` literals and teardown's rewrite; a fresh `Disk` there would bypass the seam. | revision 1; missing mechanism | Named; the rewrite keeps the record's staging; W9 guards it. |
| F3 | Design 1 | minor | Several new tests named no red. | revision 1; evidence | Stubs S0, S1 and plants W6-W9; W5's row completed. |
| F4 | Design 1 | minor | `pin_command` consumes the engine, so its tests cannot read the steps afterwards. | revision 1; missing mechanism | `SharedRun`, test code. |
| F5 | Design 1 | minor | The fault enum's name `Step` collides with the engine's. | revision 1; other | Renamed `Fault`. |
| F6 | Design 1 | minor | The double restated the disk calls. | revision 1; other | It holds `Disk` and delegates. |
| F7 | Design 1 | minor | Docs: `write_replacing`'s description, `# Errors` on `Staging`, the rename and durability limits. | revision 1; contract | Stated. |
| F8 | Design 1 | minor | The harm of the after-publication disagreement was overstated. | revision 1; other | Restated. |
| NA | Design 2 | minor | Two probed baseline tests ran with an empty earlier state. | revision 2 (F1's fix); evidence | Applied in the implementation: every baseline test has earlier records. |
| NB | Design 2 | minor | The plan did not say how three baseline tests reach their record; armed too early, the one-shot fires at another write. | revision 2 (F1's fix); evidence | Applied: armed from an in-run hook (`pull image`, the arm64 `inspect base image`, `list sources before commit`). |
| NC, ND | Design 2 | nit | `pin_command`'s bound lacked `Clone`; `load`'s literal was missing from the list. | revision 2; other | Applied. |
| NE | Design 2 | nit | The harm analysis omitted a failed run-directory removal after a full teardown. | revision 1; other | Design text only; not applied. |

### Code

| # | Seat | Severity | Finding | Origin, kind | Disposition |
|---|---|---|---|---|---|
| 1 | Security 1 | blocker | A published intent grants deletion before creation establishes ownership: teardown removes a container or image that holds the recorded name even if the run did not create it; the base image probe leaves a window before the pull. | base, present before this change; missing mechanism | Deferred; the refutation seat upheld it on conditions (below). Tracking: a drafted class S issue on ownership proof before deletion. |
| 2 | Security 1 | major | A failed or interrupted teardown rewrite leaves stale names eligible for removal on recovery. | base; missing mechanism | Deferred, upheld on conditions. Tracking: a drafted class S issue on identities and ordering for teardown retries. |
| 3 | Security 1 | major | Recovery trusts substituted or incomplete state: links followed, any name after a kind word accepted, a dangling state link read as empty, the staged entry renamed by path. | base; missing mechanism | Deferred, upheld on conditions. Tracking: a drafted class S state-reader issue, and a drafted comment for #269 on the path-trust part. |
| 4 | Security 1 | major | Rename success did not establish readability: under an umask masking the owner's read bit, a published file could not be loaded. | `8e7b4139`; contract | Fix round 1, `806676a0`: read back by path before the rename. |
| 5 | Security 1 | minor | No write failing after a prefix; after-rename tests named for a cleanup failure that never occurs. | `0dfd07dd`; evidence | Fix round 1, `c34ca33f`: `Fault::PartialWrite`, two tests; five tests renamed. Verified fixed. |
| 6 | Security 1 | minor | Three removal collectors in three suites. | `0dfd07dd`; other | Fix round 1, `873f9f0c`: `FakeRun::removals` in the archive, install and command suites; the verification found it fixed. A fourth copy in `pin/tests.rs`, in a file this change touched, remained until the whole-change read found it (WC3). |
| 7 | Security 2 | major | The read-back by path followed links and blocked: a FIFO at the staged name hung the write before rollback or teardown. | fix round 1 (`806676a0`); contract | Fix round 2, `d51198c4`: no path is reopened; the file is made owner read-write (0o600) through its creation handle. A read-back through the handle was not used: a create-new handle reads whatever the file's mode, so it cannot show the published file loads. Verified fixed. |
| 8 | Security 2 | minor | The permission tests aborted under an account that reads files whatever their mode. | fix round 1; evidence | Fix round 2: the injected failure runs through the double everywhere; the one real-permission case skips, saying why, for such an account. Verified fixed. |
| 9 | Security 3 | major | On Windows `make_readable` does nothing, so an inherited access list could allow create, write and rename but deny a fresh read. | fix round 2 (`d51198c4`); contract | Deferred as a residual, upheld on conditions; docs qualified in `d3915536`. Tracking: the drafted Windows readability issue. |

### Whole-change read

| # | Severity | Finding | Origin, kind | Disposition |
|---|---|---|---|---|
| WC1 | minor | This record's Tests bullet said each record site is tested with each before-publication fault; only a failed rename (and no cleanup after publication) is driven at each site, the other faults at `State::record`. | this record; evidence | The bullet now says what the tests do. No cases added. |
| WC2 | minor | This record (and `8e7b4139`'s message) said the hook installer's publish does not move the staged file; a forced install renames it, so `write_staged`'s cleanup can report an error after a successful install. | this record; contract | The reason is corrected above and the path named as a residual present before #227 and outside it; no code change. A follow-up is drafted. |
| WC3 | minor | A fourth removal collector remained in `pin/tests.rs` (`pin_teardown_removes_its_builders_and_only_the_base_it_pulled`), so finding 6 and the consistency pass claimed one collector that was not the only one. | `0dfd07dd` (the file it touched) and fix round 1; other | `2f66b622`: the test uses `FakeRun::removals`; finding 6 and the consistency pass corrected. |

Only minor findings: fixed and recorded, not re-verified, under the stop
rule. EXECUTED after the fixes: the pin teardown test by name (passed),
`cargo clippy --all-targets --workspace`, `cargo fmt --all --check` and
`reuse lint`, see the evidence.

## Convergence and the decision to stop

Each security round found one major, and each was introduced by the
previous round's fix: the cleanup error after publication (base), then
the read-back's blocking open (fix round 1), then the Windows no-op (fix
round 2). The kinds narrowed to one question, whether a published state
file can be read back, and the remaining case is the access list a
Windows run directory inherits, which belongs with the deferred trust of
the run directory (finding 3). The controller decided, under the owner's
delegation for this session, not to patch further and to put the
Windows case to a refutation seat as a stated residual.

## The deferrals and their conditions

The refutation seat on findings 1-3 ruled, verbatim: "1 STANDS; 2
STANDS; 3 STANDS. All three ask for mechanism the range 5c5b1fd1..0dfd07dd
does not decide, and none is a correctness or contract defect in what it
decides or introduces; the range does not make any of them worse than the
base". Its conditions, and where each is met:

- **"Recorded" is not "created".** "#227's record must keep 'recorded'
  distinct from 'created' — state.rs:331-333's 'never makes teardown
  remove one that was not recorded' is literally true but must not be
  read as covering a recorded name the run did not create." Met here:
  teardown removes what is recorded, by name; a recorded name the run
  did not create (finding 1's cases, or an interruption between the
  record and its engine step) is removed all the same. The sentence in
  `State::record`'s doc promises only the converse.
- **The unsupported-filesystem limit stays.** Met: `State::record`'s doc
  keeps "a filesystem that can report a failed rename that took effect
  is not supported", and `Staging::rename` states the local-filesystem
  expectation.
- **Stale names after a teardown rewrite.** "#227's record must say a
  failed or interrupted teardown rewrite leaves the pre-rewrite inventory
  on disk, that those names are then eligible for removal on recovery,
  and that the new test covers only the absent-name case." Met here:
  teardown removes first and rewrites after, so a rewrite that fails, or
  a run that stops before it, leaves the earlier inventory naming
  objects already removed, and a later `down` removes whatever then holds
  those names. `cell::state::tests::teardown_rewrite_that_is_not_published_keeps_the_old_record_and_reports_it`
  covers only a removed name that is now absent (the engine answers "no
  such container"); a name that now identifies another object is not
  tested.
- **What publication means.** "#227's record must state that publication
  means only 'a later State::load on this host reads it' ... and nothing
  about provenance." Met here and in `State::record`'s doc: publication
  means only that a later load on this host, by the same account, reads
  the file (on Unix; see the Windows residual). Nothing rejects links,
  bounds or validates complete records, or checks the owner of the state
  file's path or the staging directory.

The refutation seat on the Windows major (`glm:glm-5.4`, max) ruled,
verbatim: "STANDS (deferral valid), conditional on the record. The
finding's Windows demand is a mechanism #227 need not decide: the base
5c5b1fd1 had no readability guarantee on Windows ... so the final
Windows no-op is not a regression". Its conditions, and where each is
met:

- **The Windows residual.** "The record must state that on Windows
  make_readable does nothing and does not establish/verify read access;
  a new file inherits the run directory's ACL, which inherits its
  parent's; a restrictive inherited ACL can permit create/write/rename
  while denying a fresh read open, so a published state file may be
  unreadable; record's Ok and replace_staged's publication do not
  guarantee a later State::load reads it on Windows." Met here: on
  Windows `Staging::make_readable` does nothing and checks nothing; the
  staged file inherits the run directory's access list, which inherits
  its parent's; a restrictive one can allow creating, writing and
  renaming while denying a fresh read, so a published state file may be
  unreadable, and neither `record`'s `Ok` nor `replace_staged`'s
  publication guarantees that a later `State::load` reads it there. The
  Windows path is a residual, not verified. The test cell's venues are
  Linux.
- **Cross-reference.** Met: a drafted class S issue on the Windows
  readability residual carries it, separate from the drafted issue on
  the state reader's contract; its number is filled here when it is
  filed.
- **The unconditional claims qualified.** "The unconditional claims in
  files.rs:139-147 and state.rs:330-344 must be qualified to Unix/to the
  stated assumption." Met in `d3915536`: `Staging::make_readable`,
  `replace_staged`, `State::record` and `write_replacing` state
  readability for Unix and the Windows behaviour.

Tracking, drafted and not yet filed: a class S issue on engine-side
ownership proof before deletion (finding 1); a class S issue on
identities and ordering for teardown retries (finding 2); a class S
issue on the state reader's contract: complete-record validation, the
dangling link read as empty, and no-follow bounded reads (finding 3); a
class S issue on the Windows readability residual (the Windows major);
and a comment for #269, whose
containment contracts fit the run-directory and state-file path trust.
Also drafted: a follow-up for the forced hook install's cleanup after a
successful rename (WC2).

## The consistency pass

The code reviewer ran the consistency pass as a named item of its brief
and returned PASS with no findings. The security seat inventoried all
thirteen changed files: the command, archive, install and pin changes
route the staging seam through the real record callers; teardown keeps
its order; the hook installer and the wipe capture keep their
publication callbacks, staged-name cleanup and error precedence. It
found three removal collectors in three suites (finding 6), fixed in fix
round 1. Neither pass caught a fourth, in `pin/tests.rs`; the
whole-change read did (WC3), and `2f66b622` removed it. Nor did they
catch that a forced hook install renames its staged file (WC2).

Written by claude-code:claude-opus-5-5 for the maintainer.
