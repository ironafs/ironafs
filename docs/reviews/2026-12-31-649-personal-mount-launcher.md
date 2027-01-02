<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Personal mount launcher (#649): reviews

Class S, text only: adds [the personal mount launcher specification](../specs/personal-mount-launcher.md)
(reviewed on merge, 2026-12-31) covering all 13 launcher duties of
[ADR 0020](../adr/0020-personal-read-only-mount.md#what-the-launcher-specification-must-settle),
the OS call inventory and safe library routes (§5.12), detach scope
(§5.13), exit-status-only parent reporting (§7.2), the 17-row acceptance
test matrix with all 55 ADR 0020 plants staged (§10.5) and open
qualification questions QL1–QL6 (§13), and updates the
[specification index and edition register](../specs/README.md) (index
row and `Cited by` links on rows E72 and E74). Acceptance lifts only
ADR 0020's launcher specification gate; no Rust definition or code
changes, so the consistency pass needs no code verdict.

## Seats

- **Authors.** `codex:gpt-6.2-sol` (codex CLI) wrote the initial
  specification (`37537282`), fix rounds 1–3 (`bce74dbf`, `572130f3`,
  `fd09c430`) and the plant audit and additions of fix round 4
  (`8e147782`). The maintainer's session, `claude-code:claude-opus-5-6`,
  supplied the design decisions, merged `main` (`1df01bc5`, #671,
  `Assisted-by: none`), set the status words to `reviewed` (`812bd981`),
  corrected one wording in fix round 4 (`8e147782`) and wrote fix round 5
  (`2af5d6b3`). `gemini:gemini-4-neon-high` drafted and updated this
  review record and the pull request text; drafting a review record or
  pull request message alone does not make a family an author of the
  reviewed design (`docs/workflow.md` §2).
- **First seat (independent), design and security seat, and fresh
  whole-change read (`docs/workflow.md` §3 step 8).** `glm:glm-5.3`, max
  effort (headless Claude Code on Z.ai's endpoint). Its family wrote no
  line of this page nor of the contracts it implements. In round 3 it ran
  a fresh whole-change read on `572130f3` after two fix rounds: PASS
  0/0/1, SECURITY PASS*, WHOLE CHANGE PASS. In rounds 4, 5 and 6
  (resumed) it verified every subsequent delta (`572130f3..fd09c430` and
  join `1df01bc5`, `1df01bc5..8e147782`, and `8e147782..2af5d6b3`): PASS
  0/0/0, SECURITY PASS*, WHOLE CHANGE PASS in each. Uncalibrated on
  IronAFS (`docs/workflow.md` §2; `glm-5.3` is calibrated only at high
  effort for code reviews, not for max-effort, document or security
  reviews).
- **Second seat, by the fallback of `docs/workflow.md` §2 ("The second
  seat").** `gemini:gemini-4-neon-high`, high effort (via `agy` with
  repository access). It wrote no line of this change, but it wrote one
  sentence of `docs/specs/first-read-only-mount.md` §5.4a, which this
  page implements, so it is not independent and is not named in
  `AI-Reviewed-by:`. No second independent family was at hand because
  OpenAI and Anthropic wrote the page and its decisions. It found all
  six blockers and ten majors across rounds 1, 2 and 5, raised finding
  4.1 while drafting this record, and passed rounds 3, 4 and 6 (including
  a full read of the page at `2af5d6b3`). Calibrated on IronAFS for
  ordinary class S design and specification reviews (round 1 design
  verdict); uncalibrated on IronAFS (`*`) for fix verifications,
  follow-ups and security reviews.
- `*` marks a verdict uncalibrated on IronAFS for that pin, effort or
  kind of seat. Neither reviewing lane reported quota headroom in its
  review output.

| Round | Revision | Seat | Verdict |
|---|---|---|---|
| 1, whole change | `37537282` | Gemini | FAIL 5/6/1, SECURITY FAIL* |
| 2, fix round 1 and whole change | `bce74dbf` | Gemini* | FAIL 1/3/0, SECURITY FAIL* |
| 3, fix round 2 and whole change | `572130f3` | Gemini* | PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS |
| 3, fresh whole-change read and security | `572130f3` | GLM* | PASS 0/0/1, SECURITY PASS*, WHOLE CHANGE PASS |
| 4, fix round 3 diff and main join (resumed) | `fd09c430`, `1df01bc5` | GLM* | PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS |
| 4, fix round 3 diff and main join | `fd09c430`, `1df01bc5` | Gemini* | PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS |
| 5, fix round 4 diff (resumed) | `8e147782` | GLM* | PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS |
| 5, fix round 4 diff | `8e147782` | Gemini* | FAIL 0/1/3, SECURITY FAIL* |
| 6, fix round 5 and full page read | `2af5d6b3` | Gemini* | PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS |
| 6, fix round 5 diff (resumed) | `2af5d6b3` | GLM* | PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS |

Counts are blockers, majors and minors.

## Departure

One. Three fix rounds followed the two that `docs/workflow.md` §3 step 7
allows: fix round 3 (`fd09c4302d943cc1977900499f844f47f3049af1`), fix
round 4 (`8e1477824df2a9e8b97605cdeeb2a4976d653315`) and fix round 5
(`2af5d6b390480c5b23548b71e6d88a6708508329`). All three rest on the
maintainer's standing permission of 2026-12-24 for fix rounds. Each was
narrow and localized: removing parent fd 2 writes in §7.2 (fix round 3),
staging ADR 0020's remaining named plants in §10.5 and linking §14 (fix
round 4), and restoring four shortened §10.5 rows beside the added faults
(fix round 5). The first seat is independent and the second is the
permitted fallback.

**Convergence note (after round 3, `docs/workflow.md` §3 step 7).**
Gemini's blocker and major counts fell from 5/6 (plus 1 minor) in round 1
(`37537282`) to 1/3 (0 minor) in round 2 (`bce74dbf`) and 0/0 (0 minor)
in round 3 (`572130f3`). GLM's fresh whole-change read at `572130f3`
found 0 blockers, 0 majors and 1 minor (3.1, correctness/security). Of
round 2's four findings, three (2.1–2.3) were introduced by fix round 1
and one (2.4) combined pre-existing and fix-round-1 §10.5 plant defects;
fix round 2 closed all four with zero new findings on Gemini. Round 3's
sole minor (3.1) stemmed from fix round 1's closing fd 2 write. Defect
kinds narrowed from five security blockers and missing OS/state
mechanisms in round 1, to four localized spec and plant defects in round
2, to one minor post-cleanup fd 2 write block in round 3.

**Updates after rounds 4–6.** Round 4 verified fix round 3 (`fd09c430`)
and the `main` join (`1df01bc5`) at 0/0/0 on both seats. Drafting the
review record then surfaced one pre-existing minor contract omission
(4.1, ADR 0020 named plants missing from §10.5). Fix round 4 (`8e147782`)
staged all 55 ADR 0020 plants and linked §14; round 5 passed on GLM
(0/0/0) but Gemini caught four coverage narrowings introduced by that
edit (5.1 major, 5.2–5.4 minors). Fix round 5 (`2af5d6b3`) restored all
four cases beside the added faults, and round 6 passed 0/0/0, SECURITY
PASS*, WHOLE CHANGE PASS on both seats with zero open findings.

## Findings and what became of them

All 22 findings — 12 in round 1 (Gemini: 5 blockers, 6 majors, 1 minor),
4 in round 2 (Gemini: 1 blocker, 3 majors), 1 in round 3 (GLM: 1 minor),
1 while drafting the record (Gemini: 4.1, minor) and 4 in round 5
(Gemini: 1 major, 3 minors) — were accepted and settled in code-free text
repairs; none was refuted or deferred. Line numbers refer to the head
text (`2af5d6b3`).

| Finding | Origin | Kind | Disposition |
|---|---|---|---|
| 1.1, Gemini, blocker · dump/trace reset gap between `setresuid` and `disable_dumps` omitted `/proc/sys/fs/suid_dumpable == 0` check before spawn and `getrlimit(RLIMIT_CORE)` read-back order after sheet 11 | pre-existing | correctness | Fixed in fix round 1 (`bce74dbf`): `docs/specs/personal-mount-launcher.md:141–155` (§5.3 runs sheet 11 first, reads `RLIMIT_CORE == {0,0}` via §5.12, requires `/proc/sys/fs/suid_dumpable` `0\n` as parent's first path read, keeps #394 holds), `:417` (`linux-personal-limits`), `:551` (§10.5 Dumps). Verified in round 2 (Gemini) and round 3 (GLM). |
| 1.2, Gemini, blocker · contradictory terminal/sudo signal model (`no controlling terminal` vs invoking-uid relay), unguarded exec-to-mask, `ITIMER_REAL` and `SIGXFSZ` exposure, unenumerated mask and missing mask-before-`SIG_DFL` order | pre-existing | correctness | Fixed in fix round 1 (`bce74dbf`; timer read-back cleaned up in `572130f3`): `docs/specs/personal-mount-launcher.md:159–170` (§5.4.1 sole no-ctty sudo profile, outside qualification of scheduling/affinity/timers/locked memory), `:184–193` (§5.5 block all blockable signals except six named fault signals and target-reserved set, including timer/file-size/CPU-limit/SIGCHLD; worker inherits mask in own group), `:197–205` (§5.6.1 dispositions after mask), `:244–254` (§5.7 three-signal sudo relay and exec-to-mask qualification), `:552–553`. Verified in rounds 2–3 (Gemini) and round 3 (GLM). |
| 1.3, Gemini, blocker · shared diagnostic-pipe `F_SETFL` TOCTOU let a hostile caller clear `O_NONBLOCK` and block the root parent at cleanup while holding the lock; omitted `FD_CLOEXEC == 0` on fd 2 and diagnostic byte cap | pre-existing | correctness | Fixed in fix round 1 (`bce74dbf`) and strengthened in fix round 3 (`fd09c430`): `docs/specs/personal-mount-launcher.md:258–262, 271` (§5.8.1 checks `F_GETFD` and `FD_CLOEXEC == 0` on 0–2 before listing), `:466–482` (§7.1–7.2 releases lock and fds before exit; parent's sole report is its exit status and parent never writes to fd 2), `:555–556`. Verified in rounds 2 and 4 (Gemini) and rounds 3–4 (GLM). |
| 1.4, Gemini, blocker · lock FIFO hang (missing `O_NONBLOCK`), lock replacement race (missing post-lock `(st_dev, st_ino)` re-check), ambiguous `0700` rule for `/` and `/run`, TOCTOU in empty-target check and unconstrained `<name>` grammar | pre-existing | correctness | Fixed in fix round 1 (`bce74dbf`; target-swap plant fixed in `572130f3`): `docs/specs/personal-mount-launcher.md:77–81` (§5.1.2 strict 1–64 ASCII `[A-Za-z0-9._-]` excluding `.`/`..`), `:307–337` (§5.10.1–5.10.3 explicit predicates for `/`, `/mnt/...`, `/run`, `0700` lock dirs, `0600` 1-link lock; `O_NONBLOCK` open, post-lock rewalk and `(st_dev, st_ino)` check; retained-fd `/proc/self/fd/N` emptiness listing and pre-mount rewalk), `:415`, `:557–558`. Verified in rounds 2–3 (Gemini) and round 3 (GLM). |
| 1.5, Gemini, blocker · missing ban on VFS traversal of target after mount entry (FUSE deadlock), omitted sheet 15 `rootmode`, unsettled definite mount refusal and detach confirmation | pre-existing | correctness | Fixed in fix round 1 (`bce74dbf`), completed in fix round 2 (`572130f3`) and clarified in fix round 3 (`fd09c430`): `docs/specs/personal-mount-launcher.md:341–376` (§5.11.1 `S_IFDIR` zero-perm `rootmode` from E74 `stat.h`; §5.11.2 mountinfo-only rule from mount entry until confirmed gone, seven-stage attachment/options/refusal/detach table), `:448–454` (§5.13), `:560, 563`. Verified in rounds 3–4 (Gemini, GLM). |
| 1.6, Gemini, major · missing read-back routes and input channels for parent UIDs/GIDs, `CAP_SYS_ADMIN`, fixture namespace identities, worker ambient caps and inherited state | pre-existing | missing mechanism | Fixed in fix round 1 (`bce74dbf`): `docs/specs/personal-mount-launcher.md:98–137` (§5.2.1–5.2.3 `/proc/1/ns/` reference and bounded 64 KiB status / 4 KiB stat parser covering UIDs, GIDs, Groups, Threads, Umask, Caps including `CapAmb`, NoNewPrivs, SigMasks and `tty_nr`), `:159–180`, `:415–431`, `:548–550, 552`. Verified in round 2 (Gemini) and round 3 (GLM). |
| 1.7, Gemini, major · §5.12 contradicted seams §5.7a by using 2-fd model poll during a live call, omitted site IDs, C symbols, arities, separate `getrlimit`/`fcntl` rows, worker caller-scope amendments and ADR 0004 C4.3 (`ironafs-clock`) | pre-existing | contract | Fixed in fix round 1 (`bce74dbf`; leaf `O_PATH` widened in `572130f3`): `docs/specs/personal-mount-launcher.md:380–444` (§5.12.1 C4.3 and C5.5/ADR 0005 gates naming worker for 25 and 26; §5.12.2 per-site IDs, callers, exact C symbols/arities and ordered headers; §5.12.3 model poll limited to idle/INIT, `Clock::wait` <= 1 ms + control drain on live call; rows 30–31 unused), `:562`. Verified in rounds 2–3 (Gemini) and round 3 (GLM). |
| 1.8, Gemini, major · unsettled parent wait loop (Grace/Cut busy spin on repeated stops), unstated per-tick control drain and unsettled `Child` custody transitions (PID-reuse kill risk on `ECHILD`) | pre-existing | missing mechanism | Fixed in fix round 1 (`bce74dbf`): `docs/specs/personal-mount-launcher.md:207–240` (§5.6.2 nine-row state/wait/control/stop table with 250 ms ticks, `{0,0}` stop polls and plain capped sleep in Grace and Reap; §5.6.3 `Owned`/`Collected`/`Lost` custody over safe `Child`, no bare PID signalling, non-`EINTR` moves to `Lost` barring kill), `:553–554`. Verified in round 2 (Gemini) and round 3 (GLM). |
| 1.9, Gemini, major · `/proc/self/fd` self-listing could be masked by closed stdio reused by `read_dir`; missing parent fd audit, worker fd 0/1 checks and nonblocking `0x01` ready | pre-existing | correctness | Fixed in fix round 1 (`bce74dbf`): `docs/specs/personal-mount-launcher.md:258–293` (§5.8.1–5.8.3 `Threads: 1`, `F_GETFD`/`FD_CLOEXEC == 0` and referent metadata on 0–2 before listing in both images, exact `{0,1,2,k}` with `k > 2`, Unix address check after closing listing, nonblocking ready before blocking serve wait on worker peer), `:555`. Verified in round 2 (Gemini) and round 3 (GLM). |
| 1.10, Gemini, major · underspecified parent-to-worker CLI schema, sudoers argument matching and binary/ancestor owner/mode/no-setid and loader pinning | pre-existing | missing mechanism | Fixed in fix round 1 (`bce74dbf`): `docs/specs/personal-mount-launcher.md:59–94` (§5.1.1 literal per-session sudoers block; §5.1.2 argc 4/6, argument order and strict ASCII/decimal grammars; §5.1.3 checked walk with `mode & 0o022 == 0` ancestors, regular file uid 0 owner-exec `mode & 0o6022 == 0` and pinned image/interpreter/libraries), `:547`. Verified in round 2 (Gemini) and round 3 (GLM). |
| 1.11, Gemini, major · §10.5 planted faults masked by other checks (`CapInh`, `CAP_SYS_ADMIN`, per-image U/G, busy lock, `closefrom`) and missing loader, target-swap, entropy and §6 overflow cases | pre-existing | contract | Fixed in fix round 1 (`bce74dbf`) and completed in fix round 2 (`572130f3`): `docs/specs/personal-mount-launcher.md:528–563` (§10.5 preamble isolating launch-wide faults and 17 rows covering each isolated check and new cases). Verified in round 3 (Gemini, GLM). |
| 1.12, Gemini, minor · invalid status `proposed` in page and index, and ambiguous bare `§5.12` citation in §10.5 Restrictions | pre-existing | contract | Fixed in fix round 1 (`bce74dbf`, then marked `reviewed` in `812bd981`): `docs/specs/personal-mount-launcher.md:6` and `docs/specs/README.md:27` (`reviewed (2026-12-31)`), `docs/specs/personal-mount-launcher.md:345, 561` (cites `first mount §5.12`). Verified in round 2 (Gemini) and round 3 (GLM). |
| 2.1, Gemini, blocker · §5.11.2 barred detaching a newly attached mount with bad options and barred FM §5.4a.3's authorized no-ID detach on persistently unreadable initial `mountinfo`, while demanding saved-ID absence with no saved ID | introduced by fix round 1 | correctness | Fixed in fix round 2 (`572130f3`): `docs/specs/personal-mount-launcher.md:368–376` (§5.11.2 separates `Identity` from `Options`, cuts and detaches bad-options mount with saved ID, allows one no-ID detach on continued initial unreadability with sole fixture control and checked empty target while barring detach on readable contradiction, and checks saved-ID absence only when an ID was saved), `:560, 563`. Verified in round 3 (Gemini, GLM). |
| 2.2, Gemini, major · §5.4.1 contained a conditional timer read-back contradicting outside-observation text, with an unbuildable plant in §10.5 Row 6 | introduced by fix round 1 | consistency between parts | Fixed in fix round 2 (`572130f3`): `docs/specs/personal-mount-launcher.md:162–165` (§5.4.1 keeps scheduling, affinity, timers and locked memory solely under fixture outside observation), `:552` (§10.5 Entry state and budgets). Verified in round 3 (Gemini, GLM). |
| 2.3, Gemini, major · §5.12.2 limited `linux-personal-openat`'s `O_PATH` profile to "unmanaged leaves", leaving no leaf-inspection profile for installed images, `/dev/null`, `/dev/fuse` or post-lock checks | introduced by fix round 1 | contract | Fixed in fix round 2 (`572130f3`): `docs/specs/personal-mount-launcher.md:415` (§5.12.2 admits `O_PATH` for inspected leaves: installed images, `/dev/null`, `/dev/fuse` identity check, unmanaged leaves and post-lock name check). Verified in round 3 (Gemini, GLM). |
| 2.4, Gemini, major · six §10.5 rows (Dumps, Mask/relay/loop, Descriptor entry, Originals/output, Lock, Target) kept masked, unexercised or cross-case planted faults | pre-existing and introduced by fix round 1 | contract | Fixed in fix round 2 (`572130f3`; Originals and output updated in `fd09c430`): `docs/specs/personal-mount-launcher.md:528–530, 551–558` (isolates launch-wide faults, fixes Dumps stimuli/plants, removes duplicated Personal stop plants, adds `FD_CLOEXEC` on fd 2, FIFO lock, cleanup lock probe and pre-listing target-swap stimuli, isolates worker stray-stdout capture). Verified in rounds 3–4 (Gemini, GLM). |
| 3.1, GLM, minor · §7.2's single closing parent write to fd 2 had no `O_NONBLOCK` or bound; a user-supplied full pipe on fd 2 passed through `closefrom=3` could block the root parent forever after cleanup | introduced by fix round 1 | correctness | Fixed in fix round 3 (`fd09c430`): `docs/specs/personal-mount-launcher.md:471–482` (§7.2 makes exit status `0` or `1 + detach + 3*reap + 9*time` the parent's sole report, lets the fixture decode/print outcomes and bars all parent fd 2 writes including panic/library messages), `:444` (§5.12.3 assigns diagnostics to worker), `:556` (§10.5 Originals and output), `:611` (§13 QL4). Verified in round 4 (GLM, Gemini). |
| 4.1, Gemini (raised while drafting this record), minor · criterion 1 was not fully met because some plants named by ADR 0020's 13 items (including wrong `umount2` flags and other explicit plants) were not explicitly staged in §10.5 | pre-existing | contract | Fixed in fix round 4 (`8e147782`, with four narrowed rows restored in fix round 5 `2af5d6b3`): `docs/specs/personal-mount-launcher.md:547, 551–553, 555–556, 560, 562` stages all 55 ADR 0020 plants across §10.5 and delegated FM §10.5 Personal stop rows (including ancestor owner/write checks, `PR_GET_DUMPABLE`, caller cwd, outside fixture qualification, unsafe relay, missing fd 0/1/2, retained worker peer, `allow_other`/IDs/`rootmode`, and omitting each `umount2` flag or adding `MNT_EXPIRE`); `:618` links this review record. Verified in rounds 5–6 (GLM) and round 6 (Gemini). |
| 5.1, Gemini, major · fix round 4 weakened Entry (`§5.1`) by dropping forbidden non-write executable modes (set-uid/set-gid `0o6000` and missing owner-executable required by §5.1.3) | introduced by fix round 4 | contract | Fixed in fix round 5 (`2af5d6b3`): `docs/specs/personal-mount-launcher.md:547` restores "Try each forbidden image type, owner or mode, among them a nonregular, set-id or non-executable image, and wrong ownership or write permission on the executable and on an ancestor." Verified in round 6 (Gemini, GLM). |
| 5.2, Gemini, minor · fix round 4 dropped the session check from Entry state and budgets (`§5.4`) when adding the cwd check | introduced by fix round 4 | contract | Fixed in fix round 5 (`2af5d6b3`): `docs/specs/personal-mount-launcher.md:552` restores "Check umask and session." beside the cwd and outside-qualification checks. Verified in round 6 (Gemini, GLM). |
| 5.3, Gemini, minor · fix round 4 narrowed Originals and output (`§5.9`, `§7`) clone-drop coverage to fd 0 alone, dropping original fd 1 under §5.9.1 | introduced by fix round 4 | contract | Fixed in fix round 5 (`2af5d6b3`): `docs/specs/personal-mount-launcher.md:556` covers dropping the worker's clones of both fds 0 and 1, keeping both originals open until exit, and counting either clone drop as original closure. Verified in round 6 (Gemini, GLM). |
| 5.4, Gemini, minor · fix round 4 narrowed Options, mount refusal and detach (`§§5.11–5.13`) mount-argument tracing to `allow_other` and `user_id`/`group_id`, dropping `rootmode` (`S_IFDIR`, zero permission bits) | introduced by fix round 4 | contract | Fixed in fix round 5 (`2af5d6b3`): `docs/specs/personal-mount-launcher.md:560` requires exact §5.11 mount arguments including zero-permission `rootmode` and plants setting a `rootmode` permission bit alongside `allow_other`, ID and `umount2` flag plants. Verified in round 6 (Gemini, GLM). |

**Notes from round 3.** GLM's two non-blocking wording notes were settled
in fix round 3 (`fd09c430`): §5.6 (`:200`) names `SigIgn` and `SigCgt`
directly, and §5.11.2 (`:349`) states "From the moment the `mount` call
is entered" so it agrees unambiguously with §5.10.3's pre-mount walk.
GLM's round 5 non-blocking note on Entry's `mode` wording was settled
with finding 5.1 in fix round 5 (`2af5d6b3`).

**Fix rounds and acceptance evidence.** Because this change is text-only,
each fix round's acceptance evidence is the corrected specification text,
contract re-checks and offline lint checks:
- **Fix round 1 (`bce74dbf`):** settled round 1's 12 findings (fully
  closing 10, leaving 2.1–2.4); author reported `reuse lint`,
  `cargo xtask check-bans`, `check-length`, `check-grants`,
  `check-workflows`, `cargo fmt --all --check`, `git diff --check` and
  27 local links passing (`REPORT-2.md`).
- **Fix round 2 (`572130f3`):** settled round 2's 4 findings and audited
  all 17 §10.5 rows and implementation ordering; author reported the same
  offline checks and 27 local links passing (`REPORT-3.md`). Verified in
  round 3 by Gemini (PASS 0/0/0) and GLM (fresh whole-change read, PASS
  0/0/1).
- **Fix round 3 (`fd09c430`):** settled round 3's minor (3.1) and both
  wording notes; author reported the same offline checks and 27 local
  links passing (`REPORT-4.md`). Merged `main` (`1df01bc5`, #671) and
  marked status `reviewed` (`812bd981`). Verified in round 4 by GLM and
  Gemini (both PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS).
- **Fix round 4 (`8e147782`):** audited all 55 plants across ADR 0020's
  13 items (`REPORT-5.md`), staged the missing plants across eight §10.5
  rows and linked this review record in §14 (`:618`). Verified in round 5
  by GLM (PASS 0/0/0); Gemini raised 5.1–5.4 (FAIL 0/1/3).
- **Fix round 5 (`2af5d6b3`):** restored the four shortened §10.5 rows
  (`:547`, `:552`, `:556`, `:560`) beside the added faults. Verified in
  round 6 by Gemini (full page read) and GLM (resumed), both PASS 0/0/0,
  SECURITY PASS*, WHOLE CHANGE PASS.

## Acceptance criteria

| Issue #649 criterion | Sections meeting it at head (`2af5d6b3`) |
|---|---|
| 1. `template.md` layout; for all 13 ADR 0020 launcher items give route/site, native evidence owed, prerequisites and planted faults; label claims, register editions and link from index | `docs/specs/personal-mount-launcher.md` §§1–14 follow `docs/specs/template.md`; §§5.1–5.13 cover all 13 ADR 0020 items with OS/safe routes (§5.12), native evidence and prerequisites (§5.12, §10.5, §13 QL1–QL6, Q1/Q9–Q10) and all 55 ADR 0020 planted faults staged across §10.5 (`:547–563`) and delegated first-mount Personal stop rows; numbered points carry claim labels; `docs/specs/README.md:27` links the index row and `:524, :526` link E72 and E74. |
| 2. From FM §5.4a point 8, list every OS call and route, reused/new/changed ADR 0005 rows, ordered Linux headers and per-target ABI proof, library proofs, model wait outside UDP rows 30–31, ADR 0020 Detach scope and two-PR approval/implementation gate | `docs/specs/personal-mount-launcher.md` §5.12 (`:380–444`) lists 4 reused rows (1, 8, 11, 15), 2 changed-scope rows (25, 26), 9 new proposed rows with ordered Linux headers and four-triple ABI proof (x86_64/aarch64, GNU/musl), safe std proofs (§5.12.3), two-fd `linux-personal-model-poll` outside unused UDP rows 30–31 (and live-call `Clock::wait` <= 1 ms per seams §5.7a), and the two-PR gate (C4.3, C5.5 and code-free ADR 0005/0011 approval first, then `ironafs-os` implementation with ABI proof); §5.13 (`:448–454`) sets Detach scope. |
| 3. Test matrix from criterion 1, ADR 0020's acceptance table and 10.5: venues, recorded metadata, set-id, write refusals, dump positive control, unmanaged paths, shared lock, fixture teardown, 10.5 Personal stop, separate caller/detach/reap records, all ADR 0020 gates kept | `docs/specs/personal-mount-launcher.md` §10.5 (`:526–570`): 17-row matrix across M, E, H and ABI (`:545–563`), full revision/kernel/flag/confinement and separate caller/detach/reap/fixture recording (`:536–543`), `L3 and writes` (`:561`), `Dumps` (`:551`), `Admission, settings and model` (`:559`), `Lock` (`:557`), `Personal stop and fixture` (`:563`), and all ADR 0020 gates kept (`:565–570`, lifting only the launcher specification gate). |
| 4. Green `reuse lint` and `cargo xtask check`, final design and Strongest-tier security verdicts from non-author seats, all confirmed correctness/contract findings closed, page and index marked reviewed | Checks: `cargo xtask check` passed with exit 0 on `2af5d6b3` (4600 tests run: 4600 passed), `reuse lint` included.. Independent first/security seat (`glm:glm-5.3`, max, uncalibrated): PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS (rounds 3–6). Fallback second seat (`gemini:gemini-4-neon-high`, high): PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS (round 6, full page read). All 22 findings closed. Page (`:6`) and index (`docs/specs/README.md:27`) marked `reviewed (2026-12-31)`; §14 (`:618`) links this review record. |

## Whole-change read

- **Round 1, second seat (`gemini:gemini-4-neon-high`, high, `agy`).**
  Reviewed `37537282` (whole page, `docs/specs/README.md`, ADR 0020,
  first mount, seams, #647 state tables, ADRs 0004/0005/0011, `template.md`,
  #394 holds, `ironafs-os` reference files). Verdict: **FAIL 5/6/1,
  SECURITY FAIL*, WHOLE CHANGE FAIL**.
- **Round 2, second seat (`gemini:gemini-4-neon-high`, high, `agy`).**
  Reviewed `bce74dbf` (whole page, `docs/specs/README.md`, ADR 0020,
  first mount §§5.4/5.4a/5.12/10.5/Q1/Q9–Q10, seams §5.7a, ADRs
  0004/0005/0011, #647 state tables, #394 holds). Verdict: **FAIL 1/3/0,
  SECURITY FAIL*, WHOLE CHANGE FAIL**.
- **Round 3, second seat (`gemini:gemini-4-neon-high`, high, `agy`).**
  Reviewed `572130f3` (whole page, `docs/specs/README.md`, first mount
  §§5.4a/5.12/10.5 Personal stop, ADR 0020, #647 state tables, seams
  §5.7a). Verdict: **PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS**.
- **Round 3, first seat (independent), security seat and fresh
  whole-change read (`glm:glm-5.3`, max, `glm`, uncalibrated on
  IronAFS).** Fresh session on `572130f3` after two fix rounds. Read
  whole: `docs/specs/personal-mount-launcher.md`,
  `docs/adr/0020-personal-read-only-mount.md`,
  `docs/reviews/2026-12-31-647-stop-state-tables.md`. Read cited sections:
  `docs/specs/README.md` (diff hunks), `first-read-only-mount.md`
  (§§5.4, 5.4a, 5.12, 5.13, 10.5 Personal stop, Q1/Q9–Q10),
  `seams-and-scheduling.md` (§§5.3, 5.7, 5.7a), ADR 0005 (points 1–2,
  5.5–5.7, 6–7, rows/sheets 1, 8, 11, 13–15, 21–26, 29–31), ADR 0011
  (points 1, 3–4), ADR 0004 (C4.3, C5.5, L3, L7, L37.1, O24–O26).
  Verdict: **PASS 0/0/1, SECURITY PASS*, WHOLE CHANGE PASS**.
- **Round 4, first seat (`glm:glm-5.3`, max, `glm`, resumed, uncalibrated
  on IronAFS).** Verified `572130f3..fd09c430` (full fix diff, 26+/31-,
  targeted greps on fd 2/diagnostic/writes) and join `1df01bc5`
  (`docs/specs/README.md` full join diff, `first-read-only-mount.md` and
  ADR 0004 hunk locations, confirming `personal-mount-launcher.md` was
  byte-identical to `fd09c430` and ADR 0005/0011/0020 and seams were
  untouched). Verdict: **PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS**.
- **Round 4, second seat (`gemini:gemini-4-neon-high`, high, `agy`).**
  Verified `572130f3..fd09c430` and join `1df01bc5` (read
  `personal-mount-launcher.md`, `docs/specs/README.md`,
  `first-read-only-mount.md`, ADR 0020, #647 state tables, heading check
  on `seams-and-scheduling.md`). Verdict: **PASS 0/0/0, SECURITY PASS*,
  WHOLE CHANGE PASS**.
- **Round 5, first seat (`glm:glm-5.3`, max, `glm`, resumed, uncalibrated
  on IronAFS).** Verified `1df01bc5..8e147782` (`docs/specs/README.md`
  status line, rewritten §10.5 rows and §14 link). Verdict: **PASS 0/0/0,
  SECURITY PASS*, WHOLE CHANGE PASS**.
- **Round 5, second seat (`gemini:gemini-4-neon-high`, high, `agy`).**
  Verified `1df01bc5..8e147782` (whole page, `docs/specs/README.md`, ADR
  0020, `first-read-only-mount.md`); raised findings 5.1–5.4. Verdict:
  **FAIL 0/1/3, SECURITY FAIL*, WHOLE CHANGE FAIL**.
- **Round 6, second seat (`gemini:gemini-4-neon-high`, high, `agy`).**
  Full read of `docs/specs/personal-mount-launcher.md` at `2af5d6b3`,
  diffs `8e147782..2af5d6b3` and `1df01bc5..2af5d6b3`, row-by-row check
  of all 17 §10.5 rows, ADR 0020, `first-read-only-mount.md` (§§1–5.5,
  §10.5 Personal stop) and `docs/specs/README.md` diff. Verdict: **PASS
  0/0/0, SECURITY PASS*, WHOLE CHANGE PASS**.
- **Round 6, first seat (`glm:glm-5.3`, max, `glm`, resumed, uncalibrated
  on IronAFS).** Verified `8e147782..2af5d6b3` (four restored §10.5 rows)
  and row-by-row check of all 17 §10.5 rows against `1df01bc5`. Verdict:
  **PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS**.
- **Basis for carrying the fresh read forward (`docs/workflow.md` §3 step
  8).** GLM's fresh whole-change read at `572130f3` carries forward to
  candidate head `2af5d6b390480c5b23548b71e6d88a6708508329` on target base `5e2cf361341183c6bbdc1c6b3ccc1c5dea8e0021` (branch head
  `2af5d6b390480c5b23548b71e6d88a6708508329` on base
  `5e2cf361341183c6bbdc1c6b3ccc1c5dea8e0021` before adding this record):
  every later change to the page — `572130f3..fd09c430` and join
  `1df01bc5` (round 4), `1df01bc5..8e147782` including status-word
  update `812bd981` and the §14 link (round 5), and `8e147782..2af5d6b3`
  (round 6) — was verified by the same independent seat with PASS 0/0/0,
  SECURITY PASS*, WHOLE CHANGE PASS, and the only addition after
  `2af5d6b3` is this review record.

## Consistency pass

Commit: 2af5d6b390480c5b23548b71e6d88a6708508329

No Rust definitions were added or changed (text-only class S change), so
`cargo xtask reuse-report` requires no code verdict lines
(`docs/reviews/README.md`).

**What the change governs.** The disposable personal Linux mount launcher
specification (`docs/specs/personal-mount-launcher.md`, Class S): literal
per-session sudoers entry and root-owned checked walks (§5.1); root and
dropped-worker IDs, `/proc/1/ns/` host reference and bounded status/stat
parsers (§5.2); dump controls, `RLIMIT_CORE == {0,0}`,
`/proc/sys/fs/suid_dumpable == 0` and #394 holds (§5.3); no-ctty entry
profile, outside-qualified scheduling/timers/memory and pre-lock cleanup
reservations (§5.4); full exclusion-based signal mask and worker process
group (§5.5); `SIG_DFL` dispositions, 250 ms tick/wait table and
`Owned`/`Collected`/`Lost` custody over safe `Child` (§5.6); three-signal
sudo relay bounds (§5.7); pre-listing fd audit and nonblocking ready
hand-off (§5.8); live stdio until exit (§5.9); checked target/lock walks,
post-lock `(st_dev, st_ino)` identity and retained-fd emptiness listing
(§5.10); sheet 15 personal profile and mountinfo-only
Identity/Options/refusal/detach rules (§5.11); 4 reused, 2 changed-scope
and 9 new proposed ADR 0005 sites with ordered Linux headers and safe std
proofs (§5.12); detach scope (§5.13); checked arithmetic (§6); exit
status `0` or `1 + detach + 3*reap + 9*time` as parent's sole report with
zero parent fd 2 writes (§7); security residuals (§8); 17-row §10.5 test
matrix staging all 55 ADR 0020 plants; and QL1–QL6 open questions (§13).

**Where it was compared.**

- **ADRs:** ADRs 0001 and 0007 (no source of another AFS or Rx
  implementation, the kernel's FUSE implementation or libfuse's
  implementation used); ADR 0004 (C4.3, C5.5, L3, L7, L37.1, O24–O26);
  ADR 0005 (points 1.2, 2, 5.6–5.7, 6–7; rows/sheets 1, 8, 11, 15, 25,
  26, 30, 31); ADR 0011 (points 1, 3–4); ADR 0020 (decisions 1–4, 16–22,
  13 launcher duties, all 55 named plants and acceptance gates).
- **Specifications and records:** `docs/specs/first-read-only-mount.md`
  (§§5.4, 5.4a, 5.12, 10.5 Personal stop, 12.1 P1/FM23–FM26, 13
  Q1/Q9–Q10), `docs/specs/seams-and-scheduling.md` (§5.7a),
  `docs/specs/template.md`, `docs/specs/README.md` (index, lifecycle
  rules, register rows E72 and E74),
  `docs/reviews/2026-12-31-647-stop-state-tables.md` and
  `docs/reviews/2026-12-14-394-a6-amendment.md`.

## Checks

- `cargo xtask check` passed with exit 0 on `2af5d6b3` (4600 tests run: 4600 passed), `reuse lint` included.
- Author-reported offline checks in `REPORT-1.md`–`REPORT-4.md` passed
  through `fd09c430`; `REPORT-5.md` mapped all 55 ADR 0020 plants across
  §10.5 and first mount Personal stop rows.
- **NOT TESTED:** no launcher, worker or `ironafs-os` code exists in this
  change. Unexecuted and unmeasured: all 17 §10.5 acceptance cases and
  planted faults; all `first-read-only-mount.md` §10.5 Personal stop
  cases; open questions QL1–QL6 and first mount Q1, Q9 and Q10; #394
  exec and setter dump/trace controls; native C11 ABI proofs across the
  four Linux triples (x86_64/aarch64, GNU/musl); and all remaining ADR
  0020 acceptance gates (root step/preflight, Q2/L2.5, Q3/Q7, path and
  delegation, real network, ADR 0015 rows, Q11–Q12, kept answers and
  regular-daemon packaging).

## What is owed

1. **Code-free owner approval** of ADR 0004 C4.3 (clock driver edge for
   personal images), ADR 0004 C5.5 and ADR 0005 caller scope for rows 25
   and 26 (naming the personal worker), and the 9 new ADR 0005 rows with
   their proposed ordered Linux headers under ADR 0011.
2. **`ironafs-os` implementation** of the approved sites with four-triple
   native ABI proof, Miri stand-ins and owned validators (ADR 0005
   §§5.6–5.7, 6).
3. **Launcher and worker implementation** supplying the §10.5 test
   matrix, Personal stop runs and QL1–QL6 qualification measurements,
   keeping all remaining ADR 0020 gates closed until their own evidence
   is reviewed.

Written by gemini:gemini-4-neon-high for the maintainer.
