<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The secret scan in the pre-push hook (#8)

Class I: the change is repository automation for contributors, and nothing in the AFS client changes. Part of [#8](https://github.com/ironafs/ironafs/issues/8). The earlier draft is [#111](https://github.com/ironafs/ironafs/pull/111).

- Base of every round up to the thirteenth: `93150b39e2ae51599949e40b2acb39ce291c0f87`.
- Base of rounds 18 and 19: `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`. Base now: `830cdbddd734a4130e94c8966c8e820f8850c7cc`.
- Reviewed code: `52819243f97f49a6c087dba03f6f3927741d7b2d`, tree `744bafda57d70b4671021bf1d84dcfcb957384cc`. Up to `daf00a07b76226a16964d8af7f5d8ea3d56f752a` it is the change of rounds 1 to 17. After it come two joins with `main` and fix round 13 (`26ab84ce`), fix round 14 (`dcbbec1f`), fix round 15 (`e1282b9c`), the join with `main` after #480 (`b7b82b21`), fix round 16 (`7eeffd84`) and the comments of fix round 17 (`52819243`). Only this record changes after that.
- Pins of the candidate: see "Whole-change read".

`claude-code:claude-opus-5-6` wrote the code, the tests, the documentation and this record. A little text by `claude-code:claude-opus-5-5` from the earlier draft remains, such as the test for an all-zero id (now `is_zero_id`), the constant `CHECK`, the first line of `run`'s comment, two test constants and three malformed updates in a test. Gemini wrote 130 of the 135 verdict lines of the consistency pass, one of them (`judge`) with a clause by Codex, `codex:gpt-6.2-sol`, which wrote the other five. Neither wrote any other text of the change, though several fixes follow repairs that the two proposed.

## What changes

- **`cargo xtask pre-push`** is new. The opt-in `pre-push` hook calls it. It scans what the push sends with the installed gitleaks, and then runs `cargo xtask check`.
- **What is scanned:** the changes of ordinary commits; the messages, authors and committers; annotated tags that lead to a commit, also through other tags; and the whole files in which a merge differs from every parent. A secret in such a file is no finding if a parent's version of the file holds it. A ref or tag that leads to something other than a commit is refused.
- **What is left out as already sent:** only commits that Git says, for this push, the remote has. Tracking branches are not trusted.
- **The rules** are gitleaks' defaults. A `.gitleaks.toml` in the checkout, or a configuration the caller names, has no effect.
- **When it refuses:** on a finding, and whenever the scan is seen to be incomplete. Each text is scanned with a made-up secret at its end, which gitleaks must find. The commits whose messages were read are compared with the list of outgoing commits. Anything but blank space on gitleaks' standard error refuses the push. What gitleaks and Git write there is not shown, since it could quote a secret.
- **`hooks install`** brings a hook that an earlier version wrote up to date. Install and uninstall treat a hook as ours only if its text is exactly what a version on `main` wrote. An edited one is refused, or backed up with `--force`.
- **`.gitleaksignore`** has 64 new fingerprints and three comment lines. The fingerprints are those of published test vectors that the file already accepted, under the commit id that the change got when it landed.
- `CONTRIBUTING.md` and `AGENTS.md` describe the hook. In `fuzz.rs`, `git_in` now rests on `command_in`, which gives any program its directory and takes out Git's variables that name a repository. `workflows::hosted_event` uses `is_zero_id`. All of them behave as before. The scan finds the checkout with `repository::root`, which `main` already has.

With the hook installed, a push that sends a commit or a tag now needs gitleaks on `PATH`; one that only deletes does not. The owner accepts this and the 64 fingerprints by approving the merge; both are named in the pull request.

## Stated limits

The hook helps a contributor not to push a secret by accident. It is no barrier against the person who runs it.

- Files that Git treats as binary are not read, except in a merge. If a parent's binary file already holds a secret, the merge does not report it.
- No secret is looked for in the names of files, branches and lightweight tags, or in other commit headers, such as a signature. A finding in a patch or a merged file can show the file's path, so a secret in that path is shown on the contributor's own terminal.
- gitleaks reads the lines that each ordinary commit adds. A secret whose parts come in different commits is found only where a merge makes it whole.
- A finding in a message or in what a merge makes has no fingerprint, so `.gitleaksignore` cannot take it by commit.
- A merge can be refused for a secret that a parent already holds, if it is in another file there: the merge copied it, or renamed the file and changed it too much for Git to see that. Only the parents' versions of the same file are compared.
- A merged file is held in memory. A very large one can end the hook, which refuses the push.
- `.gitleaksignore` is read as the checkout holds it, so a local change to it can hide a finding.
- That gitleaks read the patches is not proved. One that fails only there, with status 0, an empty report and no message, passes.
- A commit message that holds a NUL byte is scanned only up to the first NUL, since `git log` writes nothing past it. `git commit` refuses such a message; an imported or directly written commit can hold one.
- The proof that a text was read to its end is a made-up token that is put together at run time and stands nowhere in the repository. If a text itself holds that exact token, and gitleaks reports only that one, the proof is false.
- `hooks install` looks at an existing hook and then renames the new one into place, when it updates a hook of ours and with `--force`. A custom hook saved to the same path after the last look, or with `--force` after the backup, is overwritten without a backup.
- The scan has no time limit. It runs in the terminal of the person who pushes, who can interrupt it.
- Found text is held in ordinary memory, as in Git and gitleaks, and is not wiped.
- A refusal for a finding in a patch or a merged file can show the file's path, and with it a secret that is also in the path. Accepted: the refusal must say where to look, and the name goes to the terminal of the person who has the file.
- One match of a rule can pass over a secret on the next lines of the same text, and a rule that needs the very end of a file does not match in the texts handed over. Both are limits of gitleaks' rules.
- The text scan puts a separator in front of each text. If gitleaks still skips a text, for example because it takes it for a binary format, and so misses the made-up secret at its end, the push is refused.

Left out of the earlier draft: the guard for agent commands, its entry in `.claude/settings.json`, and the refusal of pushes to `main`.

## Evidence

EXECUTED on 2026-12-24, on macOS, at `daf00a07`:

- The full `cargo xtask check` passed: 2536 tests passed, 2 skipped. nextest marked one test of `ironafs-config` as leaky; it marked another unrelated one in an earlier run, and neither again
- 1372 tests of `xtask` passed, and the test against the real gitleaks, version 8.30.1. That test is ignored by default, and CI does not run it.
- `clippy` for macOS, Linux and Windows gave no warning; the self-test of `check-bans` passed.
- `gitleaks` found nothing in the commits.

EXECUTED on the way:

- At `d0782a51`, the `xtask` tests also passed with `core.autocrlf=true`, `core.safecrlf=warn` and `log.showRoot=false`.
- At `cb5d50ee`, the full `cargo xtask check` passed: 2534 tests. At `d0782a51` too; nextest marked one test, `abi::tests::layout_of_a_wide_pointer_dag`, as leaky there. This change does not touch it.
- **In fix round 1:** a scan of all 200 commits of the history found 64 findings in the changes, all in the published test vectors, and none in messages and names. With the 64 new lines, a scan of the branch's whole history found nothing.

The other tests of whole scans use a script in place of gitleaks, with real Git. Some take the update lines that Git gives the hook in a push to a local remote, others write those lines themselves. They run on Unix only. They show what this code does, not what gitleaks does.

EXECUTED after fix round 13, at `26ab84ce`, which joins `main` at `6f362e30`:

- **Linux x86-64**, a build machine without a network: the full `cargo xtask check` ended with exit 0 (2773 tests run: 2773 passed, 19 skipped). It skipped `reuse` and `cargo deny`, which are not installed there.
- **macOS, arm64:** `clippy` for `xtask` gave no warning for macOS, Linux and Windows. The 75 tests of the touched modules passed, and so did the test against the real gitleaks. The full check was not run there.

EXECUTED on macOS, arm64, at the code of `e1282b9c`: see fix round 15.

EXECUTED on macOS, arm64, at `f17abf7e`: `reuse lint`, `cargo deny --offline check` with the local copy of the advisories, and `gitleaks` on the 23 commits since `6f362e30`. All were clean.

EXECUTED on Linux x86-64 at `9b51abce`, whose tree `42d9a9b1eac776c1afca34fce511e63e7584ad06` is also that of `b7b82b21`: the full `cargo xtask check` ended with exit 0 (2808 tests run: 2808 passed, 19 skipped), again without `reuse` and `cargo deny`.

EXECUTED on Linux x86-64 at `7eeffd84`: the full `cargo xtask check` ended with exit 0 (2809 tests run: 2809 passed, 19 skipped), again without `reuse` and `cargo deny`.

NOT EXECUTED: the tests on Windows, which has no test of a whole scan, and the full check on macOS after `daf00a07`.

## Seats

A Claude model wrote the change, so the first reviewer is GPT. "Sol" is `codex:gpt-6.2-sol`, through the codex CLI, read-only, one session for rounds 1 to 5. "Astra" is `codex:gpt-6.3-astra` at xhigh, read-only, a fresh session for the whole-change read that then checked the fixes to it. "Neon" is `gemini:gemini-4-neon-high`, through the Antigravity CLI, with the repository. Every round ran on 2026-12-24, and every verdict is uncalibrated on IronAFS. No lane reported quota headroom.

| Round | Seat | Commit | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1, code review | Sol, high | `b4c5274b` | FAIL 1/7/5 |
| 1, judgement of Sol's 13 points | Neon | `b4c5274b` | 9 upheld, 2 of them as major; 4 refuted |
| 2, fix round 1 | Sol, xhigh | `c69e3ddf`, and `2932c585` | FAIL 0/5/4 |
| 2, fix round 1 and the whole change | Neon | the same | PASS 0/0/3 |
| 3, fix round 2 | Sol, xhigh | `600bd0aa` | FAIL 0/5/3 |
| 3, fix round 2 | Neon | `600bd0aa` | FAIL 0/1/3 |
| 4, fix round 3 | Sol, xhigh | `af487c31` | FAIL 0/2/2 |
| 4, fix round 3 | Neon | `af487c31` | PASS 0/0/1 |
| 5, fix round 4 | Sol, xhigh | `8e8d6b4a` | FAIL 0/0/2 |
| 5, fix round 4 | Neon | `8e8d6b4a` | PASS 0/0/0 |
| 6, whole-change read | Astra | `80aababf` | FAIL 2/4/0 |
| 7, fix round 6 | Astra | `a3e5d9f6` | FAIL 0/1/1 |
| 7, fix round 6, the rulings and the whole change | Neon, fresh session | `a3e5d9f6` | FAIL 0/1/2; three rulings hold |
| 8, fix round 7 | Astra | `d1215e29` | FAIL 0/1/0 |
| 9, fix round 8 | Astra | `d7795ddb` | PASS 0/0/0 |
| 10, the shared test helper | Sol in Astra's session; then Astra | `d0782a51` | PASS 0/0/0 from both |
| 10, the last three commits and the whole change | Neon, fresh session | `d0782a51` | FAIL 1/0/0 |
| 11, fix round 9 | Astra | `c73e4a7e` | FAIL 4/0/0 |
| 11, fix round 9 | Neon, fresh session | `c73e4a7e` | PASS 0/0/3 |
| 12, fix round 10 and the whole change | Astra | `cb5d50ee` | FAIL 0/2/2 |
| 12, fix round 10 and the whole change | Neon, fresh session | `cb5d50ee` | PASS 0/0/2 |
| 13, fix round 11 | Astra | `3551fab7` | FAIL 0/2/1 |
| 13, fix round 11 | Neon, fresh session | `3551fab7` | PASS 0/0/2 |
| 14, fix round 12 | Astra | `faa01db1` | PASS 0/0/0 |
| 14, fix round 12 | Neon, fresh session | `faa01db1` | PASS 0/0/0 |
| 15, a shared test helper | Astra, at high | `25ceae95` | PASS 0/0/0 |
| 15, a shared test helper | Neon, fresh session | `25ceae95` | PASS 0/0/0 |
| 16, one test made to cut the right text | Astra, at high | `daa7627d` | FAIL 0/1/0 |
| 16, one test made to cut the right text | Neon, fresh session | `daa7627d` | PASS 0/0/1 |
| 17, a larger message in that test | Astra, at high | `daf00a07` | PASS 0/0/0 |
| 18, the whole change, before the joins | Neon, fresh session | `a5134c7e` | FAIL 0/3/8 |
| 19, fix round 13, the joins and the whole change | Neon, fresh session | `f17abf7e` | FAIL 0/1/2 |
| 20, the 132 verdict lines | Sol, xhigh, fresh session | `f73a0f5c` | FAIL 0/2/7 |
| 20, fix round 14, this record and the squash message | Sol, the same session | `f73a0f5c` | FAIL 0/1/7 |
| 21, fix round 15, the join and the whole change | Neon, fresh session | `9b51abce` | PASS 0/0/2 |
| 21, 27 verdict lines written | Neon, fresh session | `9b51abce` | PASS 0/0/0 |
| 22, the 27 lines and ten others | Sol, xhigh, fresh session | `b7b82b21` | FAIL 0/0/6 |
| 22, fix round 15 | Sol, the same session | `b7b82b21` | PASS 0/0/0 |
| 22, the join and the whole change | Sol, the same session | `b7b82b21` | FAIL 0/4/2 |
| 22, judgement of four of Sol's points | Neon, fresh session | `b7b82b21` | one upheld as minor, three are limits to state |
| 23, fix round 16, four verdict lines, Sol's lines and the whole change | Neon, fresh session | `7eeffd84` | PASS 0/0/0 |
| 24, fix round 16, four verdict lines and the whole change | Sol, xhigh, fresh session | `4cd2d318` | FAIL 0/2/6 |
| 25, fix round 17 | Sol, xhigh, fresh session | `5bfb4ae7` | FAIL 0/2/7, in this record and on the reviewer lines of the pull request text |
| 26, the whole change, the line of `judge` | Neon, fresh session | `ffa955e0` | FAIL 0/2/3, in this record and the pull request text |
| 27, the last check | Neon, fresh session | `9305ef2b` | PASS 0/0/0 |
| 27, the last check | Sol, xhigh, fresh session | `9305ef2b` | FAIL 0/0/2, in this record |
| 28, the two sentences of round 27 | Neon, fresh session | `7ff32668` | PASS 0/0/0 on the whole change |
| 28, the two sentences of round 27 | Sol, xhigh, fresh session | `7ff32668` | PASS 0/0/0 on the whole change |

Sol's round 5 names no open blocker or major. Its two minors were fixed in `80aababf` in the way it proposed.

## Findings

### Round 1, on the first commit

All are pre-existing in the change's first commit. Neon neither wrote the change nor raised the points.

| Point | Kind | Ruling and result |
|---|---|---|
| Blocker: tracking branches took commits out of the scan, though they can be stale or belong to another URL | correctness | Upheld as major. Fixed: only what Git says for this push counts |
| Major 1: names and addresses of authors and committers not scanned | correctness | Upheld as minor. Fixed; other headers are a stated limit |
| Major 2: messages, tags and merge changes written to a readable scratch file | correctness | Upheld as major. Fixed: a pipe, no file |
| Major 3: a printed fingerprint holds the file's name | correctness | Refuted: the contributor needs it for `.gitleaksignore`, and Git shows the name anyway |
| Major 4: gitleaks' own `git log` could fail in silence | correctness | Refuted: the same command runs first and must succeed, and gitleaks 8.30.1 reports such a failure |
| Major 5: a merge that removes an old secret was refused | correctness | Upheld as minor. Fixed |
| Major 6: an edited managed hook was replaced without a backup; a race just before the rename | correctness | First part upheld as minor and fixed. The race refuted: nobody else installs hooks there at that moment |
| Major 7: `diff.orderFile` set to a pipe without a writer hangs the push | correctness | Refuted: the user's own setting, which would hang their own `git log` too |
| Minor 1: a branch name that is not UTF-8 was refused | correctness | Upheld, fixed |
| Minor 2: the test of several updates had its secret in the last one | missing mechanism (a test) | Upheld, fixed |
| Minor 3: the large-message test missed a cut message | missing mechanism (a test) | Upheld, fixed |
| Minor 4: the Git helper repeats `output_text` | consistency between parts | Refuted: `output_text` refuses text that is not UTF-8, which a change may hold |
| Minor 5: a push that only deletes reported a clean scan | contract | Upheld, fixed: it says that there is nothing to scan |

### Round 2, on fix round 1

Introduced by fix round 1, unless noted.

- **Major, correctness (Sol). Fixed.** The new filter for merges dropped a secret put together from different parents. Fix round 2 scans the merged files whole.
- **Major, correctness (Sol). Fixed.** A failed write could pass as a complete scan. Any failed write now refuses.
- **Major, contract (Sol). Not changed.** Install refuses the hook text that `b4c5274b` wrote. That text was only ever on this unmerged branch, and the refusal is safe. Neon confirmed the ruling, and Sol accepted it in round 3.
- **Major (Sol), minor (Neon); consistency between parts. Fixed.** Uninstall removed an edited hook that install calls foreign. Uninstall itself did so before this change.
- **Major (Sol). Void.** The 64 ignore lines were missing at the pinned commit. The brief had swapped two commit ids; the lines are in `2932c585`.
- **Minors (Sol), four. Fixed.** Two sentences claimed too much: the range scanned for a new branch, and the effect of the `git log` options (pre-existing). Two tests were too weak: names that are not UTF-8, and an update after a deletion.
- **Minors (Neon), two more. Fixed.** A NUL byte in a merge could cut the scanned text short. No test covered a tag without a new commit.

### Round 3, on fix round 2

Introduced by fix round 2, unless noted.

- **Major, correctness (both). Fixed.** gitleaks' own message about a text scan, which is not redacted, was shown and could quote a secret. It is withheld.
- **Major, correctness (Sol). Stated limit.** A refusal for a merge can show the file's path.
- **Major (Sol), minor (Neon); correctness. Stated in the code.** The made-up secret inside the pushed text could stand in for the one at its end. An unmodified gitleaks reports both, and the push is refused. Hiding only the last one needs an ignore entry written for that place, in a reviewed file.
- **Major, correctness (Sol). Stated limit.** A parent's binary file can hold a secret that the merge then does not report. The parent's commit already sends that file unread.
- **Major, correctness (Sol). Not changed.** Memory for a text file of 350 MiB in a merge. It fails and never passes, and the repository has no such file.
- **Minor, correctness (Neon; pre-existing). Fixed in part.** A `gitleaks:allow` comment hid a finding. Both scans now ignore such comments. The text scan still reads `.gitleaksignore`, a reviewed file.
- **Minors (Sol three, Neon one). Fixed.** The advice on fingerprints, the limit of Git's rename detection and the sentence on a parent's history were corrected. The rename test gained a refusal case. The stand-in for gitleaks now demands `--redact=100` (the missing check was pre-existing).

The controller made the four rulings that change no behaviour. Neon wrote none of the change and had not raised the points on names and memory. In round 4 it went through all four and found no ordinary push that they let through beyond the stated limits. Sol, which raised them, found no new case either.

### Round 4, on fix round 3

- **Major, correctness (Sol; pre-existing). Fixed.** The scan of ordinary changes could still show gitleaks' message. An invalid rule with a secret in it is quoted even with `--redact=100`. No message is shown now, in either scan.
- **Major, correctness (Sol; introduced by fix round 2). Stated limit.** One commit adds the rest of a secret whose first part the remote already has, and a merge follows. The parent holds the whole secret, so the merge does not report it, and the parent's own change shows only a part. gitleaks reads only added lines, so the same split without a merge is missed too. Sol accepted the limit in round 5, and Neon called the point settled.
- **Minors, three (two Sol, one Neon; introduced by fix round 3). Fixed.** The stand-in accepted `--ignore-gitleaks-allow=false`. A sentence on fingerprints spoke of the file and not of the finding. The test against the real gitleaks planted no `gitleaks:allow` comment.

### Round 5, on fix round 4

Both are Sol's minors, introduced by fix round 4, and fixed in `80aababf`.

- **Missing mechanism (a test).** The stand-in accepted two flags passed as one argument. It now reads each argument by itself.
- **Contract.** The sentence on split secrets was broader than the scan, because a merge that makes the secret whole is refused. Both texts now say so.

### Rounds 6 to 10, the whole-change read and its fixes

Astra read the whole change at `80aababf` in a fresh session. All six points are pre-existing in the change.

| Point | Kind | Result |
|---|---|---|
| Blocker: Git's own warning can quote a line of a pushed file, and was shown | correctness | Fixed: no message of Git is shown during the scan |
| Blocker: a `.gitleaks.toml` in the checkout could switch the rules off | correctness | Fixed: gitleaks' default rules are given to both scans |
| Major: an incomplete scan could count as clean | correctness | Fixed for the messages: the commits read are compared with the outgoing ones. For the patches a stated limit (ruling 1) |
| Major: the whole patch history was held in memory; no time limit | correctness | First part fixed. The time limit is a stated limit (ruling 2) |
| Major: found text is not wiped, nor compared in constant time (standard 8) | contract | Not changed (ruling 3) |
| Major: nothing tested that the checks run only after a clean scan | missing mechanism (a test) | Fixed |

**Rulings of the maintainer's session**, each given to Neon, which wrote none of the change and had not raised the points. Neon: all three hold. Astra accepts them too.

1. gitleaks' only evidence of what it read is a count of commits, which leaves out empty, rename-only and binary commits. It cannot be compared, so the text says that a silent failure passes.
2. The hook runs in the terminal of the person who pushes. They can interrupt it.
3. Standard 8 is meant for the product's tokens. Git and gitleaks hold the same text in ordinary memory, and no dependency is added for it.

On the fixes, all introduced by them:

- **Major (Neon) and minor (Neon), missing mechanism (a test). Fixed** in `d1215e29`. Nothing failed if the caller's gitleaks settings, or Git's variables that name another repository, reached gitleaks. The test now runs in a process of its own with both set.
- **Minor (Neon), missing mechanism (a test). Fixed** in the same commit. Nothing failed if the question whether a commit exists showed Git's error.
- **Major (Astra), correctness of a test. Fixed.** The test of hidden messages depended on the caller's `log.showRoot`.
- **Minor (Astra), contract. Fixed.** The comment of `run` promised more than the module text.
- **Major (Astra), correctness of a test. Fixed** in `d7795ddb`. The test asked for an empty standard error, but the fixture's own Git calls may warn under some settings. It now names what must not appear.
- **From the consistency pass. Fixed** in `d0782a51`: two tests launched themselves again with the same lines, now in `fixture::rerun_test`.

### Rounds 10 to 17, texts that hide a secret from each other

gitleaks reads one text at a time, and a match in one place can swallow the start of a secret in the next. Both seats could run the installed gitleaks on made-up texts through its standard input, and the points below were reproduced there.

- **Blocker (Neon, round 10), correctness, pre-existing in the change. Fixed** in `c73e4a7e`. The texts were joined for a first, fast scan. A message that ended in a key word and a colon could hide a secret at the start of the next file. Each text is now scanned alone, and the fast scan is gone.
- **Blocker (Astra, round 11; a minor for Neon), correctness, pre-existing. Fixed** in `cb5d50ee`. The names, addresses and message of one commit were still one text. Each is now a text of its own, and so is each part of a tag.
- **Blocker (Astra, round 11; a minor for Neon), correctness, pre-existing. Fixed** in the same commit. With `diff.interHunkContext` or `GIT_DIFF_OPTS` set, Git joined separate additions. Both are overridden.
- **Blocker (Astra, round 11), correctness. A stated limit.** A rule that needs the very end of the input does not match, because the made-up secret follows. The made-up secret is what shows that gitleaks read to the end.
- **Blocker (Astra, round 11), correctness. A stated limit.** A secret that is also in the file's path can be shown by the refusal.
- **Minor (Neon, round 11), correctness. A stated limit.** A clean text that looks binary at a fixed place is refused.
- **Major (Astra, round 12), correctness, pre-existing. Fixed** in `3551fab7`. A push that deletes a branch told the scan nothing about what the remote holds, so renaming a branch scanned old history again and could refuse a clean push.
- **Major (Astra, round 12), missing mechanism (a test). Fixed** in the same commit. No test needed the headers of a tag to reach gitleaks.
- **Two minors (Astra, round 12; Neon had the first), correctness. Fixed.** The tagger's address kept Git's time stamp, and one Git command still took `GIT_DIFF_OPTS`.
- **Minor (Neon, round 12), correctness of a test. Fixed.** A test no longer reached the case it was named for.
- **Two majors (Astra, round 13; minors for Neon), missing mechanism (a test). Fixed** in `faa01db1`. The two fixes just named had no test that failed without them.
- **Minor (Astra, round 13), correctness, introduced by `3551fab7`. Fixed** in the same commit. Splitting every tag header at brackets could break up a contrived tag name. Only the tagger's line is split.

- **From the consistency pass, correctness of a test. Fixed** in `daa7627d`. The test of a text that was not all read could meet its broken pipe on a short text and not on the large message.
- **Major (Astra, round 16; a minor for Neon), correctness of the same test, pre-existing. Fixed** in `daf00a07`. The large message, 440 KB, fits into a Linux pipe where a page has 64 KiB. It now has 1.4 MB.

Astra accepted the three stated limits in round 12, and Neon read them there without a finding.

### Round 18, the whole change before the joins

Eleven points. They are listed under fix round 13, which answers them.

### Round 19, fix round 13, the joins and the whole change

Neon was asked about each of the eleven points of round 18 and for a fresh read of the whole change. It found no push that sends a secret unseen and no other defect in the scan. Of the eleven it names only the last, on this record, as partly fixed. It lists no verdict for the other ten and raises nothing against them. It could not judge three things on Windows without a run there: whether gitleaks takes the long form of the checkout's path, whether Git writes CRLF to the hook, and whether an installed hook is brought up to date.

- **Major, consistency between parts, introduced by fix round 13. Answered by the new list.** The verdict line of `args::parse` had taken the label and the text of `prepush::parse`. The author compared the other lines carried from `daf00a07` with that revision, by path, owner, name and kind: no other line was mixed up.
- **Minor, consistency between parts, from the join with `main`. Answered by the new list.** The verdict line of the constant `CHILD` in `scan_shows_nothing_of_git_and_takes_no_caller_settings` named a test that `main` had renamed, and left out a second `CHILD` that came with `main`.
- **Minor, missing mechanism (a test), pre-existing. Fixed** in `dcbbec1f`. No test had an annotated tag that points to another annotated tag, so reading only the first tag would have passed.

### Round 20, the new verdict lines, the texts and fix round 14

Sol checked all 132 verdict lines and compared this record and the draft of the squash message with the code. It names no defect in fix round 14. It was not asked for a fresh read of the scan. The author checked each point against the code, and all of them hold.

On the verdict lines:

- **Major, consistency between parts, pre-existing. Fixed** in `e1282b9c`. The scan and `workflows::hosted_event` each had their own test for an all-zero id. Both use `is_zero_id` now. They still accept different ids before it: 40 or 64 digits in the scan, 40 in the workflow check.
- **Major, consistency between parts, pre-existing. Fixed** in `e1282b9c`. `git_command` and `Gitleaks::run` each set the directory and the same Git variables. Both now start from `scan_command`. The thread that feeds gitleaks stays, since it shows an incomplete write.
- **Seven minors, consistency between parts, from the new list. Fixed** in round 21. The reasons for `parse`, `git_output`, `scan_changes`, `secrets`, `judge`, `parents` and `commit_large_message` were inexact. The author's family writes no reasons, so Neon wrote these lines anew.

On the texts:

- **Major, contract, pre-existing. Fixed.** This record said that Codex and Gemini wrote nothing in the change, and the squash message credited both with verdict lines. After round 20 Gemini had written all lines of the new list, so the pull request text then no longer named Codex under `Assisted-by`. Rounds 22, 24 and 25 brought words of Codex into six lines, and the text names it again.
- **Seven minors, contract. Fixed** in this record and, where it says the same, in the message. Six are pre-existing: what happens to a tag that leads to no commit, what counts as a message of gitleaks, when gitleaks is needed and what `.gitleaksignore` gains, which names are not scanned, when a merge is refused for a parent's secret, and how the tests get their update lines. The seventh came with fix round 13: what `parse` and `blobs` refuse.
- **From the author, the same point on names. Fixed** in `e1282b9c`. `CONTRIBUTING.md` said that file names are never read, and neither it nor the module text named lightweight tags.

### Round 21, fix round 15, the join and the whole change

Neon found no way in which a secret passes unseen, and no defect in the code. Both minors were on the texts: this record named `repository::root` as part of the change, and it lacked the runs at `f17abf7e`. Both are fixed.

### Round 22, a fresh read by the other family

Sol found nothing in fix round 15 and nothing wrong in the join. On the whole change it named six points. A fresh session of Neon ruled on the first three and the fifth without being told who held which position.

- **Major (Sol): a NUL in a commit message ends what is scanned of it. Ruled a limit.** `git commit` refuses such a message; an imported or directly written commit can hold one, and `%B` ends at the NUL. It is now under "Stated limits" and in the module text.
- **Major (Sol): the made-up secret, if the text itself holds it, can be taken for the proof. Ruled a limit.** The token is made at run time and stands nowhere in the repository. Stated in the same two places.
- **Major (Sol): a custom hook saved while `hooks install` runs can be lost. Ruled a limit.** The window lies inside one run of a command that its user starts by hand, after the last look at the hook or after its backup, and the repair would take the hook away for a moment and bring failures of its own. The ruling notes that the plain update of a managed hook is a new place for it; with `--force` it was there before. Stated.
- **Major (Sol): the consistency pass named an old commit. Fixed** in this record.
- **Minor, correctness, pre-existing in the change (Sol; upheld). Fixed** in `7eeffd84`. Status 0 passed even if gitleaks' report named a finding.
- **Minor, contract (Sol). Fixed.** The limit on texts that look like a binary format said too much.

On the verdict lines: six minors, all inexact reasons. The lines of `command_in`, `has_commit`, `judge`, `found`, `commit_large_message` and `Planted::new` took Sol's own wording; fix round 16 then changed `judge`.

### Round 23, fix round 16 and the whole change

Neon found no defect. It confirms that a clean push still passes with gitleaks 8.30.1 and that the four new limits are stated truly.

### Round 24, fix round 16, its four lines and the whole change

Sol found the defect of round 22 repaired and the four lines sound but for one reason.

| Finding | Disposition |
|---|---|
| Major, correctness, pre-existing: `hooks install` can overwrite a custom hook that is saved between its look and its rename | Not reopened. A neutral judge ruled in round 22 that this is a limit to state; Sol disagrees with that ruling, because the lost hook stays lost. The module did not state the limit; it does now |
| Major, consistency between parts, fix round 16: this record said that each line had been checked, while the round that checks them was still open | Fixed: the entry on the verifier names what each round covered |
| Minor: two texts said that Git never makes a message with a NUL | Fixed: `git commit` refuses one, an imported commit can hold one |
| Minor: a comment said without condition that the first line keeps gitleaks from passing over a text | Fixed |
| Minor: the reason of `judge` was inexact about `lint_file` | Fixed with Sol's words |
| Minor: the reason of the test helper `incomplete` named an old line | Fixed |
| Minor: the test against the real gitleaks was counted twice | Fixed: 43 regular tests and that one |
| Minor: not every refusal shows a file's name | Fixed |

### Round 25, fix round 17

Sol accepts the ruling on the hook that can be lost, and found no defect in the code. Its two majors and seven minors concerned this record and the reviewer trailers in the pull request text: pins and coverage that named `7eeffd84` after the comments had changed, older entries that kept wording which round 24 had corrected elsewhere, who wrote what in the line of `judge`, and one clause of that line. It also asks that the pull request text credit a family as reviewer only for its last verdict, and that Neon check the clause.

### Round 26, the whole change

Neon found no defect in the code. Its two majors and three minors: the pins and the state of the reviews in this record were a round behind; two line numbers in reasons were old; one entry of round 20 spoke of the lines as they stood then; the convergence note ended at round 23. All are corrected. A last check of these corrections, and of the clause in `judge`, is made by both families on the final head. A pull request text credits a family as reviewer only if that check passes.

### Rounds 27 and 28, the last check

This is the check that round 26 asks for. Both families read the corrections, the clause in `judge` and the whole change at `9305ef2b`. Neon passed it. Sol found the clause right and two sentences of this record inexact: the scope of round 25's findings, and what `blobs` requires of a status field. `7ff32668` corrects both and changes nothing else. Both families then passed the whole change at `7ff32668`, the head that landed.

Rounds 27 and 28 were added to this record on 2026-12-27, from the kept answers of the two families. The record had landed without them.

## Fix rounds

- **Fix round 1**, `c69e3ddf` and `2932c585`. EXECUTED: 1364 tests of `xtask`, the test against the real gitleaks, and `clippy` for three systems passed. Six fixes had a new test that failed on the old code. Three points had none there (the ref name and the two test gaps), so the final code was broken on purpose for them, and the tests failed.
- **Fix round 2**, `600bd0aa`. EXECUTED: 1366 tests, the real gitleaks and `clippy` passed. 17 planted faults were each caught, two of them only by the test against the real gitleaks. The writer found and fixed four more points: a last word such as `api_key:` no longer takes the made-up secret as its value, a message beside a finding is refused too, a report with a missing field is unreadable and not shorter, and a separator in front of each text helped gitleaks to read the tested text that begins like a binary file; one that it still skips lacks the made-up secret and is refused.
- **Fix round 3**, `af487c31`. EXECUTED: 1366 tests, the real gitleaks and `clippy` passed. Three planted faults were each caught.
- **Fix round 4**, `8e8d6b4a`. EXECUTED: 1366 tests, the real gitleaks and `clippy` passed.
- **Fix round 5**, `80aababf`: a test script and two sentences. No run at `80aababf` is recorded. The runs at `d0782a51` and later, under "Evidence", include both.

- **Fix round 6**, `a3e5d9f6`, answers the whole-change read. EXECUTED: 1369 tests, the real gitleaks and `clippy` passed. Ten guards were taken out one at a time. Nine turned a test red; the tenth, the path given for `.gitleaksignore`, did not, because gitleaks reads the file in the scanned directory anyway.
- **Fix round 7**, `d1215e29`, **fix round 8**, `d7795ddb`, and **the shared helper**, `d0782a51`: tests and one comment, no other code. EXECUTED: 1369 tests, also with other Git settings; the new test fails when either place that hides Git's messages is opened.
- **Fix round 9**, `c73e4a7e`, **10**, `cb5d50ee`, **11**, `3551fab7`, and **12**, `faa01db1`, answer the points above. EXECUTED at each: the `xtask` tests, the real gitleaks and `clippy`. Each new test was red with its guard taken out.
- **The last three commits**, `25ceae95`, `daa7627d` and `daf00a07`: one test helper moved so that three more tests use it, and the two test fixes above. No other code. The changed test fails without the large message.

- **Fix round 13**, `2b6f899e` and `fb0aa241`, after the join with `5d946ba8` in `239656fc`. It answers a fresh read of the whole change at `a5134c7e` by `gemini:gemini-4-neon-high`: FAIL 0/3/8. All eleven points hold. Four come from the join, the other seven are pre-existing in the change.
  - **Two majors and a minor, consistency (the join).** The join met `main` in the usage line, in one test of `cell/tests.rs` and in a second helper that runs one test again. The usage line keeps both additions, and the test keeps `main`'s name and cases. `cell::runtime::tests::passes_alone` is gone; its two callers use `fixture::rerun_test`. `parse_pre_push_takes_no_argument` uses `main`'s `parses`.
  - **Major, missing mechanism (a test).** Nothing failed if `git_command` read local replacements. Its unit test now requires the variable.
  - **Minors, missing mechanism (tests).** Nine options in `LOG` could go without a red test, and so could the thread that feeds gitleaks, and the case of a file that a merge deletes from every parent. Each has a test now. Two options stay without one, `--no-notes` and `--no-diff-merges`: by Git's manual no setting shows notes when `--pretty` is given, or turns merge patches on by itself.
  - **Minor, correctness.** `parse` took an empty ref name, and `blobs` a line with fewer than two parents, or without exactly one status field. Git writes none of these. All are refused now. `blobs` requires at least two parents, valid object ids and exactly one status field. It checks neither the modes nor the contents of the status field.
  - **Three minors, contract (one of them from the join).** Three statements of this record were false: the evidence of fix round 5, the program changes of `3551fab7`, and why `cell::runtime::collect` does not fit. They are corrected in place.
  - EXECUTED at `26ab84ce`, on Linux and macOS: see the end of the section on evidence.
  - EXECUTED on Linux, at the text of `fb0aa241` before the later join: `clippy` for `xtask` gave no warning and 75 tests of the touched modules passed. Then the guards were undone one at a time. Without the variable, either ref-name check, the parent count, the status count, the deleted-file case or the writing thread, exactly the named test failed, the last by nextest's 60-second limit. With one option at a time taken from the command, the settings test failed for 13 of the 15, all but the two above.

- **Fix round 14**, `dcbbec1f`, answers round 19: one test and no other code. `scan_refuses_a_secret_only_in_an_annotated_tag_of_a_pushed_commit` now also pushes a clean tag of a tag, one whose inner tag holds the secret, and one whose outer tag holds it. EXECUTED on macOS, arm64: with `peel` stopping after one tag, this test failed at the inner tag's secret and the other 31 tests of the module passed; with `peel` restored all 32 passed. nextest marked two tests of `parse` as leaky in one of three runs; they start no process. `clippy` for `xtask` gave no warning for macOS, Linux and Windows. The full check was not run again, and nothing was run on Linux.

- **Fix round 15**, `e1282b9c`, answers round 20: the two shared items, one more case in the test of `hosted_event`, and two sentences on names. The rest of the round is text in this record. No behaviour changes. `hosted_event` had no test with an all-zero id; that case also passes on the old code, since it only covers what was there. EXECUTED on macOS, arm64:
  - 224 tests of the touched modules and their callers passed (`prepush`, `hooks`, `workflows`, `fixture`, `fuzz`, `cell::runtime`, `repository`, `reuse_report`, `args`), and so did the test against the real gitleaks, 8.30.1.
  - `clippy` for `xtask` gave no warning for macOS, Linux and Windows. `cargo fmt --all --check`, `check-length`, `check-workflows`, its self-test and `reuse lint` passed.
  - Each shared item was broken on purpose, and the tests of `prepush`, `hooks`, `workflows` and `fixture` were run:

    | Fault | Tests that failed |
    |---|---|
    | `is_zero_id` never true | `scan_reads_every_update_and_skips_a_deletion`, `scan_says_when_a_push_sends_nothing`, `hosted_inspection_reconciles_only_the_two_pinned_events` |
    | `hosted_event` without it | `hosted_inspection_reconciles_only_the_two_pinned_events` |
    | `scan` without it | the first two of the first row |
    | `command_in` keeps the caller's variables | `scan_shows_nothing_of_git_and_takes_no_caller_settings` |
    | `command_in` sets no directory | 22 tests of whole scans |
    | `scan_command` reads local replacements | `scan_command_ignores_replacements_and_the_caller_s_diff_options`, `scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration` |
    | `scan_command` keeps `GIT_DIFF_OPTS` | the first of the row above, `scan_shows_nothing_of_git_and_takes_no_caller_settings` |
    | gitleaks started by `command_in` alone | `scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration`, `scan_shows_nothing_of_git_and_takes_no_caller_settings` |

  - The full check was not run, and nothing was run on Linux.

- **Fix round 16**, `7eeffd84`, answers round 22: `judge` takes status 0 only with an empty report, nothing or `[]`, and refuses the push otherwise without showing the report. The module text names two limits. EXECUTED on macOS, arm64: the new test failed on the old code; then the 43 regular tests of `prepush` and `hooks` passed, and so did the ignored test against the real gitleaks, 8.30.1, which writes `[]` when it finds nothing. `clippy` for `xtask` gave no warning for macOS, Linux and Windows.
- **Fix round 17**, `52819243` and the commit of this record after it, answers round 24: comments in `prepush.rs` and `hooks.rs`, this record and the pull request text. No code changes. EXECUTED on macOS, arm64: `cargo fmt --check` and `clippy` for `xtask`, no warning. The full check on Linux at `7eeffd84` is not repeated for comments; hosted CI runs the tests at the final head. The permission is the owner's standing one for wording, quoted below.

Rounds 3 to 17, and the test fixes after round 12, are past the second. The owner's permission of 2026-12-24 is general: "you can run fixes more then twice, you can do it as many times as you think it's needed". The maintainer's session read it as covering this change. Asked to name the changes, the owner confirmed on the same day: "Fix rounds: my permission of 2026-12-24 covers 353, 130, 131, 111, 114, 124 and 133, all rounds made so far". 111 is the pull request of the earlier draft of this change. Fix rounds 13 to 17 came later and rest on the owner's standing permission for small fix rounds of the same day: "And I believe I said that if it's wording and other stuff like that, you have my permission to do it? and smaller ones...". The maintainer's session reads this as covering rounds 15 and 16 too: the one moves two pieces of code and changes no behaviour, the other changes one condition.

**Convergence note.** After round 5: Sol's blockers and majors went 8, 5, 5, 2, 0, and Neon's majors in rounds 2 to 5 went 0, 1, 0, 0. Most findings of rounds 2 and 3 came from the fix before them, because fix rounds 1 and 2 each replaced the way merges are read. The whole-change read then found six more in parts that no earlier round had asked about: what Git prints, local configuration, and the order of the steps. Since then the blockers and majors went 6, 2, 1, 0, and the last three were all about tests. Then a fresh session of Neon found one more blocker, of a kind nobody had asked about: how gitleaks matches across joined texts. Following it through took rounds 9 to 12: Astra's blockers and majors went 4, 2, 2, 0 and Neon's stayed at 0. The repair that ended it was simpler than what it replaced: every text is scanned alone. The two whole reads since then, by fresh sessions of Neon, gave 3 and then 1 major. Two of the four came from the join with `main`, one was a missing test, and the last was a wrong line in this record. Neither read found a secret that the scan misses. The minors went from 8 to 2. Round 20, by Sol, gave 3 majors and 14 minors, more than round 19, but it asked something new: each verdict line, and each sentence of the texts against the code. Two of its majors are code that was written twice, and the third is a statement on who wrote what. None of the 17 is about what the scan finds or misses, and none came from fix round 14. The kind of finding has moved from the scan to sharing and wording. Round 21 gave 2 minors. Round 22, by Sol, gave 4 majors and 8 minors: three of the majors became stated limits, and the fourth was this record. The one defect in code was a condition that let a contradiction pass. Round 23, a whole read by Neon, gave nothing. Rounds 24 to 26 found no defect in the code that is not a stated limit: 0/2/6, 0/2/7 and 0/2/3, about comments, this record and the pull request text.

## Whole-change read

Required, because the change has more than two fix rounds. Astra did it first, at `80aababf`: the complete diff of 12 files against `93150b39`, with the result above. Fresh sessions of Neon read the whole diff again at `d0782a51`, where the last blocker was found, and at `cb5d50ee`. Astra read it again there too.

- **Seat:** `gemini:gemini-4-neon-high`, fresh session, with the repository.
- **Pins:** target base `93150b39e2ae51599949e40b2acb39ce291c0f87`; head `cb5d50ee0a90e8d1b490d43b6ffb679a850f1ff4`, the last whole read; squash tree `1cbdb390d7354d4f061725902cbe11a183ae6e6d`.
- **Read:** the complete diff of the change. It names what it did not read: the modules of `xtask` outside the diff, gitleaks' source, and the documents outside the diff.
- **Verdict:** PASS 0/0/2.
- **Carried to the reviewed head**, `daf00a07b76226a16964d8af7f5d8ea3d56f752a`, tree `766e6ce6d5d133f2d835786dc9345edbb6f46d84`, same base. Five commits follow the whole read. `3551fab7` changes what a deletion tells the scan and how a tag is split, and `git_command` drops `GIT_DIFF_OPTS`; `faa01db1` narrows the split of a tag; the rest of both, and all of the last three, is tests. Both seats read each difference in full, but for the last, a larger number in one test, which Astra read after both had asked for it. At `faa01db1` both were asked whether their verdict on the whole change stands, and both passed it; Astra was asked again at the reviewed head.

**Read again after the joins**, in round 19:

- **Seat:** `gemini:gemini-4-neon-high`, fresh session, with the repository.
- **Pins:** target base `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`; head `f17abf7efdf8004beee8c8a83348c989db55d750`; squash tree `80a3294377a8f8b2f746af68f13c8e951b529739`.
- **Read:** it was given the complete diff and the difference since `a5134c7e`. It names gitleaks' source as not read, and it ran nothing.
- **Verdict:** FAIL 0/1/2, with the results above.
- **After it:** see the last read.

**Read again after fix round 15 and the join**, in rounds 21 and 22, by Neon at `9b51abce` and by Sol at `b7b82b21`, the same tree, with the results above.

**Round 23**, a whole read of the code before the last comments changed:

- **Seat:** `gemini:gemini-4-neon-high`, fresh session, with the repository.
- **Pins:** target base `830cdbddd734a4130e94c8966c8e820f8850c7cc`; head `7eeffd848ad62c33d87ad2ab9cb7e8a5396c5340`; squash tree `71b5631797fbf23ab961930e5c658247b21051b4`.
- **Read:** the complete diff and, in full, every changed file under `crates/`, `.gitleaksignore`, `AGENTS.md` and `CONTRIBUTING.md`. It ran nothing.
- **Verdict:** PASS 0/0/0. After it, fix round 17 changes comments in two source files, and this record.

**The last whole reads.** Sol read the whole change in round 24, at `4cd2d318`: FAIL 0/2/6. Neon read it in round 26:

- **Seat:** `gemini:gemini-4-neon-high`, fresh session, with the repository.
- **Pins:** target base `830cdbddd734a4130e94c8966c8e820f8850c7cc`; head `ffa955e0b84bb53c4d8dce7c69fbd8ac1a2f4660`; squash tree `b20fff4966e45063d3fc5595ec51a3b4366cb303`.
- **Read:** the complete diff and every changed file. It ran nothing.
- **Verdict:** FAIL 0/2/3: no defect in the code, the comments or the documentation; all five points are in this record and the pull request text.
- **Carried to the candidate:** the commits after `ffa955e0` change only this record. Both families passed the whole change at the final head, `7ff32668ec80d5890d3c3e7541cc97dbb4d42483`, in round 28. The approval request and the comment on the pull request name the final head and tree.

## Consistency pass

Commit: 52819243f97f49a6c087dba03f6f3927741d7b2d

The list covers the code of `52819243`, against `830cdbdd`.

- **Writer:** `gemini:gemini-4-neon-high`, through the Antigravity CLI, with the repository. It wrote all 132 lines of round 20 in four conversations, wrote 27 anew in round 21 and the four of fix round 16 in round 23. Six of the lines then took Sol's own wording in round 22, and one of those six, `judge`, was written anew by Neon in round 23. In rounds 24 and 25 `judge` took Sol's wording for `lint_file`. So six lines hold words of Sol's: `command_in`, `has_commit`, `found`, `commit_large_message`, `Planted::new` and `judge`. The author copied the lines, moved the positions by script and wrote none.
- **Verifier:** the family that did not write a line checked it. `codex:gpt-6.2-sol` at xhigh, through the codex CLI, read-only, checked all 132 lines in round 20, the 27 and ten others in round 22, and the four in round 24, with `parse` once more. Neon checked Sol's five in round 23 and found one word missing, `-q`, which is added. Round 24 found one reason inexact, in `judge`, and one stale line number, in the test helper `incomplete`; both are corrected. Round 25, by Sol, found the line number right and the clause in `judge` still inexact; it stands now in Sol's words. Round 26, by Neon, found two old line numbers in reasons, which are corrected, and nothing wrong in that clause. In round 27 both families found the clause right.
- **What the new list replaces, and why.** Codex, `codex:gpt-6.2-sol`, wrote most lines of the first list at high effort, though the workflow (§2, "Model routing") pins the seat at xhigh, and the author, `claude-code:claude-opus-5-6`, wrote 13 after the joins, though the workflow keeps the author's family out of both seats. Neon had verified the first list at `daf00a07`: lines 1 to 66 FAIL 0/5/7, lines 67 to 131 PASS 0/0/1, all 13 points about a label or a reason. No line of the first list stands now.
- **Report:** `cargo xtask reuse-report 830cdbdd..52819243`, floor 40, cap 5: 111 added and 24 changed definitions. 34 have no candidate. The highest score is 106, for `is_zero_id`.
- **Cut by the cap:** 127 for `impl(fmt,::,Display,for,UsageError) fmt`; 93 for `planted::impl(Planted) new`; 66 for `impl(Gitleaks,<,'_,>) run`; 65 for `is_zero_id`; 60 for `run`; 59 for `is_empty`; 55 for `parse`; 36 for `scan`; 32 for `hook_text`, `planted new_ref`; 30 for `planted::impl(Drop,for,Planted) drop`; 27 for `made_up_secret`; 21 for `parse`; 17 for `planted::scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration read`; 12 for `CHECK`; 11 for `install_adds_commit_msg_alongside_an_existing_managed_pre_push`, `install_and_uninstall_treat_an_edited_managed_hook_as_foreign`; 10 for `foreign_hook_blocks_install_and_uninstall_without_overwriting_either_hook`, `forced_install_moves_both_foreign_hooks_and_refuses_an_existing_backup`, `forced_install_reports_a_failed_backup_report_and_leaves_nothing_staged`; 6 for `install_brings_a_managed_hook_with_old_contents_up_to_date`; 4 for `uninstall_removes_only_the_exact_text_of_a_version`, `planted scan_refuses_a_secret_only_in_a_message`, `planted scan_reads_every_update_and_skips_a_deletion`; 3 for `executable`, `uninstall_in`, `forced_install_succeeds_when_a_directory_then_holds_its_staged_name`, `FOUND`, `scan_then_check`, `id`, `refusal`, `messages_refuse_a_log_that_is_not_of_the_listed_commits`, `planted::impl(Planted) id`, `planted::impl(Planted) scan`, `planted clean`, `planted in_the`; 2 for `planted script`, `planted git_failed`; 1 for `installed_command`, `planted scan_shows_nothing_of_git_and_takes_no_caller_settings`, `planted installed_gitleaks_passes_a_clean_push_and_refuses_each_secret`; none for the rest.
- **Departures worth naming:**
  - `is_zero_id` asks whether an id is all zeros; its neighbour `is_git_id`, and `is_oid` in `workflows.rs`, ask whether a text is an id. `workflows::manifest` compares with a constant of 40 zeros, which it also uses as a pattern.
  - The thread that feeds gitleaks fits no helper: `workflows::blob_id` writes before it reads, and `cell::runtime::collect` takes a cell's `Step` and `Countdown`, caps the output and reports a cell's `Failure`.
  - `crate::output_text` and `repository::read_blobs` refuse text that is not UTF-8, which a pushed file may hold.
- **Manual comparisons:** the first writer searched `crates/` and `fuzz/` for hook rendering and staged publication, Git commands and object ids, readers of revisions and of NUL-separated records, JSON extraction, fixture permissions and clean-up, commits of a prepared index, builders of updates, and tests that run themselves again. The report names one file it cannot rank, `.gitleaksignore`: 64 of its 67 new lines repeat earlier fingerprints under another commit id, and three are comments.
- **Findings:** fourteen on earlier commits. Four were fixed by using or sharing the existing item (`replace` in `publish_hook`, `hook_text`, `Error::rules`, `fixture::remove_dir`), one went away with its code, five became departures with their reasons, the repeated test launch is `fixture::rerun_test`, two texts that tests repeated are the shared `NOTHING` and `incomplete`, and the last is the test fix in `daa7627d`. None of the fourteen is open. Round 20 added two, both fixed in `e1282b9c`.

- [extends] crates/xtask/src/args.rs:16 - Task	enum	302..1420 | Extends args::Task by adding the PrePush variant beside InstallHook and UninstallHook.
- [extends] crates/xtask/src/args.rs:110 impl(fmt,::,Display,for,UsageError) fmt	fn	2221..4716 | Extends UsageError::fmt by inserting pre-push into its usage line between hooks uninstall and trailers pr. The five displayed fmt candidates (cell::definition::Digest, ironafs_events::fit::CapError and EncodeError, ironafs_time::wait::DeadlineError, and fuzz::registry::Bound) format unrelated types.
- [extends] crates/xtask/src/args.rs:149 - parse	fn	4872..7740 | Extends args::parse with a Some("pre-push") => Task::PrePush arm that shares the trailing unexpected-argument check with other zero-argument commands such as Some("check"). The five displayed parse candidates (ironafs_sim::trace::Op and Decision, json::parse, wycheproof::parse, and cell::machine::BootId::parse) parse unrelated formats.
- [reuses] crates/xtask/src/args/tests.rs:35 - parse_pre_push_takes_no_argument	fn	902..1140 | Calls args::tests::parses to check bare pre-push and one extra argument, matching the pattern of parse_cell_smoke_takes_no_option. Unconditional test (no target #[cfg]).
- [reuses] crates/xtask/src/bans/self_test/canary.rs:312 - lint_planted	fn	11361..13271 | Calls crate::fixture::executable under #[cfg(unix)] for each extra planted file in place of the removed local executable helper. Compared candidates bans::self_test::build_script_crate and fixture::git perform unrelated setup steps.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:839 - refused_thread_fails_the_step_and_ends_its_process	fn	26801..28579 | Calls crate::fixture::rerun_test in place of the removed passes_alone with the same child arguments and environment variables. The test is gated on #[cfg(all(unix, target_pointer_width = "64"))].
- [reuses] crates/xtask/src/cell/tests.rs:661 - dispatch_refuses_each_variable_of_its_own_environment_even_set_to_nothing	fn	20071..21155 | Calls crate::fixture::rerun_test in place of the removed passes_alone once per entry in SPECIFIED_VARIABLES, keeping the child environment setup and assertions unchanged. Unconditional test (no target #[cfg]); unlike dispatch_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine, it tests real process environment lookup via a child process.
- [extends] crates/xtask/src/fixture.rs:393 - executable	fn	14252..14491 | Widens the removed bans::self_test::canary::executable into #[cfg(unix)] pub(crate) fn fixture::executable so canary::lint_planted and prepush::tests::planted::script share it. It sets mode 0o755 by path, whereas hooks::write_hook sets permissions on an open File and wipe::capture::create_dir and fixture::remove_dir wrap directory operations.
- [extends] crates/xtask/src/fixture.rs:452 - rerun_test	fn	16440..16921 | Extends the removed cell::runtime::tests::passes_alone into #[cfg(test)] pub(crate) fn fixture::rerun_test and returns std::process::Output so prepush::tests::planted::scan_shows_nothing_of_git_and_takes_no_caller_settings can inspect stderr alongside the two cell callers. Compared ironafs_os::dump::harness::command_at, ironafs_sim::supervisor::tests, and wipe::capture::Tools::build, which run ignored or supervised binaries or Cargo with different contracts.
- [departure] crates/xtask/src/fuzz.rs:384 - is_zero_id	fn	14823..14909 | Shared predicate replacing prepush::is_zero and the inline all-zero check in workflows::hosted_event (both callers validate length and hex syntax first via fuzz::is_git_id or workflows::is_oid). Departs from fuzz::is_git_id (40- or 64-byte hex syntax), workflows::is_oid (40-byte lowercase hex syntax), workflows::manifest::ZERO (40-zero SHA-1 constant also used as a match pattern and test template), and the other ranked predicates (ironafs_events::tests::it::support::is_journald_name, ironafs_sim::trace::is_word, os::gate::is_triple) because it checks whether a pre-validated SHA-1 or SHA-256 object ID consists solely of b'0' bytes.
- [extends] crates/xtask/src/fuzz.rs:407 - REPOSITORY_ENV	const	15798..15927 | Extracts the four Git repository environment variable names previously inlined in fuzz::git_in into pub(crate) const REPOSITORY_ENV. Shared by fuzz::command_in and prepush::tests::planted::scan_shows_nothing_of_git_and_takes_no_caller_settings.
- [reuses] crates/xtask/src/fuzz.rs:415 - git_in	fn	15984..16069 | Calls fuzz::command_in with Path::new("git") and dir so git_in delegates working-directory and REPOSITORY_ENV setup. Ranked candidates fuzz::in_fuzz_crate and bans::{clippy_json, workspace_clippy} build cargo commands, while prepush::{git_output, has_commit} run git via prepush::scan_command.
- [extends] crates/xtask/src/fuzz.rs:421 - command_in	fn	16202..16429 | Generalizes the process setup formerly in `fuzz::git_in` by taking an executable path, setting the working directory and removing `REPOSITORY_ENV`. `fuzz::git_in` and `prepush::scan_command` call it. `prepush::scan_command` adds the scan-specific Git environment settings. `pure::Cargo::command` adds Cargo arguments and leaves the environment alone. `fuzz::in_fuzz_crate` sets Cargo’s working directory and removes `RUSTUP_TOOLCHAIN`.
- [extends] crates/xtask/src/hooks.rs:24 - Hook	struct	559..723 | Extends hooks::Hook with an earlier: &'static [&'static str] field listing commands written by previous versions on main.
- [extends] crates/xtask/src/hooks.rs:31 - HOOKS	const	725..1024 | Extends hooks::HOOKS so pre-push installs exec cargo xtask pre-push while keeping exec cargo xtask check in earlier, and sets earlier to empty for commit-msg.
- [extends] crates/xtask/src/hooks.rs:59 - install_in	fn	1633..2242 | Updates hooks::install_in to pass &hook to needs_install for its updated signature, leaving the rest of its two-phase install logic unchanged.
- [extends] crates/xtask/src/hooks.rs:77 - needs_install	fn	2244..2926 | Extends hooks::needs_install to accept hook, call installed_command in place of managed_hook_exists, and return true when an installed managed hook's command differs from hook.command.
- [extends] crates/xtask/src/hooks.rs:93 - install_hook	fn	2928..3349 | Updates hooks::install_hook to forward hook to publish_hook while continuing to stage through files::publish_staged.
- [new] crates/xtask/src/hooks.rs:111 - hook_text	fn	3391..3470 | Extracts HOOK_HEADER and command formatting from hooks::write_hook so write_hook and installed_command compare and write the same bytes. Compared the five ranked &str -> String candidates (cell_name::tests::name, syntax::quote, crypto::tests::it::support::read_vector_file, events::field::tests::escaped, and property::regression_test_name), none of which format hook scripts.
- [reuses] crates/xtask/src/hooks.rs:115 - write_hook	fn	3472..3745 | Calls hooks::hook_text in write_hook to render the hook bytes written to file. Keeps its #[cfg(unix)] file.set_permissions(0o755) on the open File, unlike files::Disk::make_readable (0o600) and path-based fixture::executable.
- [extends] crates/xtask/src/hooks.rs:126 - publish_hook	fn	3747..5024 | Extends hooks::publish_hook to accept hook, call installed_command on a hard-link AlreadyExists collision, and replace a recognized managed hook via the local replace closure shared with the force branch. Ranked candidates (ironafs_os::retry::retried, bans::cargo_env::check, cell::machine::{check, open_mark}, and cell::state::RunDir::create) handle unrelated I/O operations.
- [reuses] crates/xtask/src/hooks.rs:133 publish_hook replace	closure	3908..4062 | Calls files::Staged::rename and Error::path_io so both the forced-install and managed-upgrade branches of hooks::publish_hook share staged-hook replacement.
- [reuses] crates/xtask/src/hooks.rs:165 - backup_foreign_hook	fn	5093..5865 | Calls hooks::installed_command in place of the removed managed_hook_exists to decide whether a hook at path is foreign before backing it up. The unchanged OpenOptions/fs::rename backup steps remain separate from files::Disk's Staging trait methods create_new and rename.
- [reuses] crates/xtask/src/hooks.rs:197 - uninstall_in	fn	6174..6626 | Calls hooks::installed_command with each paired (path, hook) in both its preflight check and removal loop in place of managed_hook_exists. Ranked candidates (wipe::capture::create_dir, fixture::{executable, remove_dir}, seams::census::self_test::plants, and abi::self_test::missing_fact_case) only share the fn(&Path) -> Result<(), Error> shape.
- [extends] crates/xtask/src/hooks.rs:214 - installed_command	fn	6850..7570 | Extends the removed hooks::managed_hook_exists (replacing is_managed_hook) by calling hooks::hook_text to match full file bytes against hook.command and hook.earlier and returning the matched command. Ranked candidates (dump::harness::Collector::take_image, cell::machine::{check, open_mark}, check::check_reuse_result, and deps::purpose::walk::file_kind) inspect unrelated files or exit statuses.
- [departure] crates/xtask/src/hooks/tests.rs:117 - uninstall_removes_only_the_exact_text_of_a_version	fn	3500..4431 | Calls fixture::test_dir, uninstall_in, and files::tests::entries, but formats literal {HOOK_HEADER}{command} strings instead of calling hooks::hook_text or reading hooks::HOOKS so the test checks accepted pre-push versions and foreign near-matches independently of production assembly. Unconditional test (no target #[cfg]); ranked files/tests.rs and ironafs_xdr/tests/it/support.rs candidates test unrelated behavior.
- [departure] crates/xtask/src/hooks/tests.rs:141 - install_adds_commit_msg_alongside_an_existing_managed_pre_push	fn	4433..5493 | Updates its pre-existing literal pre-push script from exec cargo xtask check to exec cargo xtask pre-push rather than calling hooks::hook_text or reading hooks::HOOKS so expected hook bytes remain independent of production code. Calls fixture::test_dir, install_in, and uninstall_in; unconditional test (no target #[cfg]).
- [departure] crates/xtask/src/hooks/tests.rs:170 - install_brings_a_managed_hook_with_old_contents_up_to_date	fn	5495..6337 | Calls fixture::test_dir, install_in, and files::tests::entries, but writes literal old and expected pre-push scripts rather than calling hooks::hook_text or reading hooks::HOOKS so upgrade expectations stay independent of production assembly. The mode 0o755 permission check is gated on #[cfg(unix)]; non-Unix targets check only contents, entries, and empty output.
- [departure] crates/xtask/src/hooks/tests.rs:197 - install_and_uninstall_treat_an_edited_managed_hook_as_foreign	fn	6339..7601 | Calls fixture::test_dir, install_in, and uninstall_in, but specifies literal edited pre-push and commit-msg scripts and the expected backup message rather than sharing hooks::HOOKS, hooks::hook_text, or hooks::publish_hook's format string so refusal and backup behavior are checked independently. Unconditional test (no target #[cfg]).
- [departure] crates/xtask/src/hooks/tests.rs:230 - foreign_hook_blocks_install_and_uninstall_without_overwriting_either_hook	fn	7603..8657 | Updates the pre-existing managed pre-push fixture from HOOK_HEADER alone to literal {HOOK_HEADER}exec cargo xtask pre-push rather than calling hooks::hook_text or reading hooks::HOOKS so preservation of the managed hook under a foreign commit-msg refusal is checked independently. Unconditional test (no target #[cfg]).
- [departure] crates/xtask/src/hooks/tests.rs:258 - forced_install_moves_both_foreign_hooks_and_refuses_an_existing_backup	fn	8659..10888 | Updates the literal expected pre-push command from exec cargo xtask check to exec cargo xtask pre-push rather than reading hooks::HOOKS or calling hooks::hook_text so forced-install verification stays independent of production assembly. The mode 0o755 permission check is gated on #[cfg(unix)].
- [departure] crates/xtask/src/hooks/tests.rs:327 - forced_install_succeeds_when_a_directory_then_holds_its_staged_name	fn	11267..12510 | Keeps the Obstructing fixture and updates the literal expected pre-push script rather than calling hooks::hook_text or reading hooks::HOOKS so staged-directory publication checks stay independent of production assembly. Unconditional test (no target #[cfg]).
- [departure] crates/xtask/src/hooks/tests.rs:379 - forced_install_reports_a_failed_backup_report_and_leaves_nothing_staged	fn	13335..14149 | Keeps the Unwritable fixture and updates the literal expected pre-push script rather than calling hooks::hook_text or reading hooks::HOOKS so post-rename backup-report failure checks stay independent of production assembly. Unconditional test (no target #[cfg]).
- [extends] crates/xtask/src/lib.rs:227 - run_task	fn	6644..8669 | Extends run_task with the args::Task::PrePush arm dispatching to prepush::run(&mut io::stdin().lock(), output) beside the existing hooks arms.
- [new] crates/xtask/src/prepush.rs:65 - CHECK	const	3253..3284 | Defines this module's check identifier "pre-push", matching the module-local CHECK convention in abi::CHECK, bans::CHECK, deps::self_test::CHECK, and fuzz::CHECK while cell::owned::tests::CHECK is a hex container-id fixture; none names "pre-push".
- [new] crates/xtask/src/prepush.rs:69 - FOUND	const	3411..3432 | Dedicated gitleaks exit status (3) so findings are distinguished from general exit status 1. Compared with the five displayed constants equal to 3 (ironafs_config::schema::catalogue::suggestion::SUGGESTIONS_MAX, ironafs_events::syslog::FACILITY_DAEMON, ironafs_os::linux_mount::tests::kernel::fuse::GETATTR, ironafs_os::linux_peercred::abi::SO_TYPE, and ironafs_os::unix_nodump::abi::PR_GET_DUMPABLE) and crates/xtask/src/workflows/lint.rs::lint_file (which checks actionlint exit status 1).
- [departure] crates/xtask/src/prepush.rs:76 - LOG	const	3767..4134 | `crates/xtask/src/reuse_report/diff.rs::hunks` also disables color, textconv, and inter-hunk context on `git diff` for one literal path, and `crates/xtask/src/trailers.rs::head_message` invokes `git log -1 --format=%B`. `LOG` supplies the 15 `git log` options needed to normalise patch and commit headers for `gitleaks git` and the preflight check.
- [departure] crates/xtask/src/prepush.rs:95 - MESSAGES	const	4211..4283 | `crates/xtask/src/trailers.rs::head_message` reads only `%B` for `HEAD`. `MESSAGES` prefixes each commit with a NUL byte, commit id, and author/committer names and emails before `%B` so multi-commit log output can be matched against `git rev-list` and attributed.
- [new] crates/xtask/src/prepush.rs:99 - MERGED	const	4429..4551 | Fixed `git diff-tree` option list (`--no-commit-id --raw -c -r -M -z`) for combined multi-parent merge file inspection with rename detection. Compared with `crates/xtask/src/reuse_report/diff.rs::paths`, `crates/xtask/src/reuse_report/tree.rs::snapshot`, and `crates/xtask/src/fuzz.rs::git_ls_files`, which query two-tree diffs, single trees, or the index.
- [new] crates/xtask/src/prepush.rs:110 - RULES	const	4629..4681 | Inline TOML selecting gitleaks' default rules for `GITLEAKS_CONFIG_TOML`. Compared with `crates/ironafs-os/src/linux_fdpass.rs::RULES` and `crates/ironafs-os/src/linux_udp6.rs::RULES`, which hold typed socket/errno ABI structs.
- [new] crates/xtask/src/prepush.rs:112 - ADVICE	const	4683..4861 | Remediation line appended to secret-finding refusals referencing `.claude/skills/land-change/SKILL.md` section 0. Compared with `crates/xtask/src/hooks.rs::RESERVE_BACKUP` and `crates/xtask/src/trailers.rs::validate`, which hold hook-backup and trailer diagnostics.
- [reuses] crates/xtask/src/prepush.rs:122 - run	fn	5131..5399 | Calls `crates/xtask/src/repository.rs::root` to locate the canonical repository root and passes `crates/xtask/src/check.rs::run` into `scan_then_check` as the `pre-push` task entry point.
- [new] crates/xtask/src/prepush.rs:131 - scan_then_check	fn	5462..5701 | Sequences `scan` before an injected `check` callback so the Unix-only (`#[cfg(unix)]`) test `prepush::tests::planted::scan_then_check_runs_the_checks_only_after_a_clean_scan` can verify that a failed scan skips local checks. Compared with `crates/xtask/src/check.rs::run`, `crates/xtask/src/os/self_test/clauses.rs::run`, `crates/xtask/src/wipe.rs::check_targets`, and `crates/xtask/src/workflows/policy.rs::check_terminal`.
- [new] crates/xtask/src/prepush.rs:142 - Text	struct	5774..5909 | Holds one non-diff scanned text, its refusal location label, and parent blob ids whose secrets are excluded. Compared with `crates/xtask/src/repository.rs::Sources` and `crates/xtask/src/reuse_report/tree.rs::Snapshot`, which map repository paths to source text.
- [reuses] crates/xtask/src/prepush.rs:150 - scan	fn	5966..7862 | Calls crates/xtask/src/fuzz.rs::is_zero_id (and Error::io) while orchestrating push-update parsing, tag peeling, outgoing-commit exclusion (including locally present remote commits from deletions), patch and text scans, and reporting. Ranked candidates deps::pure_source::scan, length::scan, os::scan::scan, retries::scan, and deps::purpose::walk::scan inspect workspace or token files rather than Git push updates.
- [new] crates/xtask/src/prepush.rs:207 - Update	struct	7907..8001 | Holds the local and remote object id slices parsed from one Git `pre-push` stdin line. Compared with `crates/xtask/src/fuzz.rs::staged_file` (pairs an index path with one id) and `crates/xtask/src/hooks.rs::Hook`.
- [new] crates/xtask/src/prepush.rs:216 - parse	fn	8245..9146 | Splits raw-byte <local ref> <local id> <remote ref> <remote id> lines from the right via rsplitn(4, ...), accepting spaces in the local ref and non-UTF-8 bytes in either ref, rejecting empty ref fields, and retaining only the two object IDs validated by prepush::id (reporting malformed lines via Error::rules). Compared with fuzz::registry::parse, cell::index::parse_packages, cell::definition::parse, cell::machine::BootId::parse, and os::inventory::parse, which parse unrelated formats.
- [new] crates/xtask/src/prepush.rs:222 parse field	closure	8593..8626 | Local closure wrapping `fields.next()` to pull the four reverse-split fields inside `parse`. Compared with the local `part` closure in `crates/xtask/src/cell/archive.rs::platform_line`; calling `std::iter::Iterator::next` is not repository helper reuse.
- [reuses] crates/xtask/src/prepush.rs:241 - id	fn	9177..9279 | Calls `crates/xtask/src/fuzz.rs::is_git_id` to validate a UTF-8 field slice as a 40- or 64-character hexadecimal Git object id.
- [departure] crates/xtask/src/prepush.rs:246 - peel	fn	9357..10652 | `crates/xtask/src/reuse_report/tree.rs::resolve` invokes `git rev-parse {revision}^{commit}` and discards intermediate tag objects. `peel` walks `git cat-file -t` and `git cat-file tag`, validates each tag target with `crates/xtask/src/fuzz.rs::is_git_id`, and collects `tag_parts` so annotated tag contents are scanned.
- [new] crates/xtask/src/prepush.rs:283 - tag_parts	fn	10818..11198 | Splits a Git tag object into header lines (splitting only the `tagger ` line on `<` and `>`) and the message body. Compared with `crates/xtask/src/abi/tests.rs::c_directives`, `crates/xtask/src/abi/tests.rs::include_names`, and `crates/xtask/src/trailers.rs::trailer_email`.
- [departure] crates/xtask/src/prepush.rs:297 - has_commit	fn	11257..11560 | Calls `prepush::scan_command` to run `git cat-file -e` with the commit type check and stderr discarded. A successful status returns `Ok(true)`, any unsuccessful status returns `Ok(false)` and an I/O error propagates. Only a successful check permits this ID in `--not`. `reuse_report::tree::resolve` requires a resolved commit ID, `reuse_report::tree::ancestor` checks ancestry, and `fuzz::git_in` only builds Git’s command without the scan-specific environment settings.
- [departure] crates/xtask/src/prepush.rs:312 - messages	fn	11960..12899 | `crates/xtask/src/repository.rs::records` expects NUL-terminated lists and `crates/xtask/src/trailers.rs::head_message` reads one `HEAD` body. `messages` splits NUL-prefixed `MESSAGES` entries, verifies commit ids match `git rev-list` in order, emits each distinct author/committer name or email once at its first commit, and emits each commit's message.
- [reuses] crates/xtask/src/prepush.rs:342 - merged_files	fn	13024..13794 | Calls crates/xtask/src/repository.rs::records to split NUL-terminated git diff-tree -z records while pairing merge metadata with paths and loading merged blobs. Compared with crates/xtask/src/reuse_report/diff.rs::paths, crates/xtask/src/reuse_report/tree.rs::snapshot, and ranked candidate crates/xtask/src/workflows/lint.rs::lint_file (which invokes actionlint on one workflow file).
- [reuses] crates/xtask/src/prepush.rs:364 - blobs	fn	14003..14617 | Calls `crates/xtask/src/fuzz.rs::is_git_id` to validate object ids in combined `git diff-tree --raw -c` rows while mapping absent (`000000`) and submodule (`160000`) modes to `None`. Compared with `crates/xtask/src/fuzz.rs::staged_file` and `crates/xtask/src/reuse_report/tree.rs::snapshot`, which parse single-entry index and tree lines.
- [departure] crates/xtask/src/prepush.rs:380 - blob	fn	14619..14733 | `crates/xtask/src/repository.rs::read_blobs` batches path-keyed blobs through a scratch file and rejects non-UTF-8 bytes via `read_to_string`. `blob` reads one blob by id through `prepush::git` with lossy UTF-8 decoding and silenced stderr so non-UTF-8 or binary merge files can be scanned; also compared with `crates/xtask/src/reuse_report/tree.rs::resolve`.
- [reuses] crates/xtask/src/prepush.rs:386 - scan_command	fn	14860..15139 | Calls crates/xtask/src/fuzz.rs::command_in to set the working directory and strip REPOSITORY_ENV for program, then sets GIT_NO_REPLACE_OBJECTS=1 and removes GIT_DIFF_OPTS; shared by prepush::has_commit, prepush::git_output, and prepush::Gitleaks::run.
- [departure] crates/xtask/src/prepush.rs:396 - git	fn	15193..15408 | `crates/xtask/src/repository.rs::git_text` and `crates/xtask/src/lib.rs::output_text` reject invalid UTF-8, and `crates/xtask/src/fixture.rs::git` discards stdout without silencing stderr. `git` calls `git_output` with piped stdout and decodes lossily so commit metadata, tags, and blobs in other encodings remain scannable; also compared with `crates/xtask/src/os/allowlist.rs::print`.
- [departure] crates/xtask/src/prepush.rs:402 - git_output	fn	15487..16263 | Calls prepush::scan_command with Path::new("git") and root, supports piped or null stdout, forces Stdio::null() stderr so secrets are not quoted, and maps non-zero exits to Error::rule(CHECK, ...). Departs from crates/xtask/src/lib.rs::output_text and repository::git_text (which capture stderr by default, require UTF-8 stdout, and return Error::Failed), fixture::git (which inherits stderr, discards stdout, and returns Error::Failed), fuzz::git_in (builder without scan_command's overrides), and retries::self_test::ends (which runs xtask and combines stdout and stderr).
- [new] crates/xtask/src/prepush.rs:432 - Gitleaks	struct	16312..16378 | Holds the gitleaks executable path and repository root so tests can substitute a stand-in script. Compared with `crates/xtask/src/os/gate.rs::Gate` and `crates/xtask/src/cell/runtime.rs::Program`, which wrap unrelated executables.
- [new] crates/xtask/src/prepush.rs:439 impl(Gitleaks,<,'_,>) scan_changes	fn	16473..17343 | Preflights git log -p -U0 with LOG to Stdio::null() via git_output, invokes gitleaks git with --redact=100 via Gitleaks::run, and reports the returned fingerprints (or fallback text if none) via found. Compared with crates/xtask/src/workflows/lint.rs::lint_file and crates/xtask/src/reuse_report/diff.rs::hunks, which run actionlint or diff a single path.
- [new] crates/xtask/src/prepush.rs:461 impl(Gitleaks,<,'_,>) scan_texts	fn	17541..18330 | Scans each `Text` independently via `Gitleaks::secrets`, drops secrets already found in parent blobs loaded via `blob`, deduplicates adjacent places, and reports findings via `found`. Compared with `crates/xtask/src/bans.rs::lint_workspace`, `crates/xtask/src/cell/archive.rs::stage`, `crates/xtask/src/cell/install.rs::left_behind`, and `crates/xtask/src/workflows/lint.rs::invoke`.
- [new] crates/xtask/src/prepush.rs:492 impl(Gitleaks,<,'_,>) secrets	fn	18864..19355 | Wraps one text with # separator lines and a trailing made_up_secret() for gitleaks stdin, requires the made-up value in the report, and removes its last matching finding (a match within the text can also satisfy that check). Compared with crates/xtask/src/workflows/lint.rs::completed, which checks actionlint verbose stderr totals instead.
- [departure] crates/xtask/src/prepush.rs:505 impl(Gitleaks,<,'_,>) run	fn	19492..21915 | Calls prepush::scan_command(self.program, self.root) for shared directory and Git environment setup, then adds gitleaks configuration and flags. Departs from cell::runtime::EngineRun::run and collect (cell Step/Countdown deadline, output cap, cell::Failure), ironafs_sim::supervisor::run (separate crate, timeout, ignores stdin write errors), workflows::blob_id (synchronous stdin write), os::gate::Gate::run, ironafs_os::dump::harness::run, seams::census::self_test::run, and ironafs_sim::supervisor::tests::BrokenTrace::read because it needs no deadline, detects incomplete stdin writes via a scoped writer thread, and maps missing gitleaks and failures to xtask::Error.
- [departure] crates/xtask/src/prepush.rs:562 - judge	fn	22138..22913 | Accepts silent status 0 only when prepush::is_empty(report) holds, refuses silent status 0 with a non-empty or invalid report via prepush::incomplete without quoting stdout, maps silent status FOUND (3) via prepush::fields, and refuses non-silent exits, other codes, and signals while withholding stderr. Departs from Error::check_status and workflows::lint::lint_file (which decodes stderr first, returns findings for status 1 with nonempty UTF-8 stdout, and prints decoded stderr if `Error::check_status` rejects a status that reaches it); ranked candidates fuzz::manifest::self_test::judge, os::gate::judge, pure::judge, and wipe::judge evaluate unrelated checks.
- [reuses] crates/xtask/src/prepush.rs:588 - is_empty	fn	22989..23182 | Calls crate::json::parse and json::Value::as_array to accept either ASCII-whitespace-only stdout or a JSON empty array ([]) as a clean gitleaks report. Ranked (&str) -> bool candidates (ironafs_config::schema::catalogue::is_known, ironafs_sim::trace::is_word, cell::is_set, cell::archive::is_hook, cell::definition::is_timestamp) check unrelated predicates.
- [reuses] crates/xtask/src/prepush.rs:594 - incomplete	fn	23184..23351 | Calls `crates/xtask/src/lib.rs::Error::rule` with `CHECK` to construct incomplete-scan refusals. Compared with `crates/xtask/src/prepush/tests.rs::incomplete`, which repeats the message prefix independently as `[String; 1]` so unit and Unix-only planted tests pin the wording.
- [reuses] crates/xtask/src/prepush.rs:603 - fields	fn	23505..23834 | Calls `crates/xtask/src/json.rs::parse` and `json::Value::{as_array, get, as_str}` to extract one string field from gitleaks' JSON array report, returning empty if any finding lacks a string value for `field`. Compared with `crates/xtask/src/deps.rs::own_lints_differences` and `crates/xtask/src/reuse_report/tests.rs::rows`.
- [reuses] crates/xtask/src/prepush.rs:617 - found	fn	23958..24365 | Calls `Error::rules` (`lib.rs:113`) with `CHECK` and the formatted places or fallback text, followed by `ADVICE`. The ranked `retries::tests::found` extracts violations from a check result.
- [new] crates/xtask/src/prepush.rs:631 - made_up_secret	fn	24464..24592 | Builds a synthetic GitHub-PAT-shaped sentinel at runtime; compared with cell/pin/tests.rs:39 arm64_reversed, bans.rs:768 planted_source, cell/tests/smoke.rs:406 package_entries, bans/tests.rs:35 all_fired, and grants/self_test.rs:280 allowed_file, which construct unrelated strings.
- [departure] crates/xtask/src/prepush/tests.rs:15 - LOCAL	const	531..594 | Repeats the 40-digit literal in workflows/self_test.rs:625 STAND_IN locally to avoid coupling pre-push unit tests to a private workflow self-test constant; ironafs-config/tests/it/schema_invariants.rs:16 LOCAL is an unrelated byte-slice filename.
- [departure] crates/xtask/src/prepush/tests.rs:16 - REMOTE	const	595..659 | Repeats the 40-digit literal in workflows/self_test.rs:403 STAND_IN_BASE locally as a pre-push remote object ID rather than widening and coupling unit tests to a private workflow self-test constant.
- [new] crates/xtask/src/prepush/tests.rs:20 - refusal	fn	707..1002 | Extracts violations from a pre-push Error::Rules result in tests; compared with cell/tests.rs:729 refusal (unwraps Error::Cell), wipe/capture.rs:177 refusal (builds Error::Rules), ironafs-os/build.rs:51 refusal, peer/tests/invariants.rs:120 refusal and reserved.rs:50 Reserved::refusal.
- [departure] crates/xtask/src/prepush/tests.rs:31 - incomplete	fn	1073..1219 | Repeats the refusal prefix from prepush.rs:594 incomplete so cross-platform unit tests and Unix-only (#[cfg(unix)]) planted tests verify the message independently rather than tautologically; returns [String; 1] instead of Error.
- [new] crates/xtask/src/prepush/tests.rs:38 - parse_reads_each_update_and_a_local_ref_with_spaces	fn	1221..1787 | Cross-platform unit test for prepush::parse covering SHA-1 and SHA-256 IDs, spaces in a local ref and empty input; compared with ironafs-config/src/syntax/tests.rs:15 accepted and :28 refused_str, which wrap config syntax parsing.
- [new] crates/xtask/src/prepush/tests.rs:60 - parse_reads_a_ref_name_that_is_not_utf8	fn	1789..2152 | Cross-platform unit test verifying prepush::parse accepts non-UTF-8 bytes in local and remote ref names; compared with hooks/tests.rs and trailers/tests.rs, neither of which parses pre-push update lines.
- [new] crates/xtask/src/prepush/tests.rs:79 - parse_refuses_a_malformed_update	fn	2154..2909 | Cross-platform unit test calling refusal on eight malformed update lines and checking the literal line-2 diagnostic independently of prepush::parse; compared with ironafs-config/src/syntax/tests.rs:28 refused_str (unrelated config syntax helper).
- [new] crates/xtask/src/prepush/tests.rs:100 - blobs_reads_each_version_and_refuses_another_form	fn	2911..3725 | Cross-platform unit test checking prepush::blobs on a three-parent diff-tree line (regular, absent, submodule, symlink) and eight malformed forms; compared with repository.rs and fuzz.rs, which do not parse combined diff-tree rows.
- [new] crates/xtask/src/prepush/tests.rs:124 - tag_parts_are_the_header_lines_the_tagger_s_fields_and_the_message	fn	3727..4143 | Cross-platform unit test checking prepush::tag_parts splits header lines, tagger angle-bracket fields and the message body (with or without a blank-line separator); compared with trailers/tests.rs and hooks/tests.rs, which have no tag-splitting test.
- [new] crates/xtask/src/prepush/tests.rs:140 - scan_command_ignores_replacements_and_the_caller_s_diff_options	fn	4145..4601 | Cross-platform unit test verifying prepush::scan_command sets GIT_NO_REPLACE_OBJECTS=1 and removes GIT_DIFF_OPTS beyond fuzz::command_in; compared with ranked candidate os::grammar::reserved (checks Rust reserved words) and hooks/tests.rs.
- [new] crates/xtask/src/prepush/tests.rs:153 - messages_refuse_a_log_that_is_not_of_the_listed_commits	fn	4603..5922 | Cross-platform unit test checking prepush::messages identity deduplication and five mismatched-log refusals; compared with extension/tests.rs:23, abi/tests.rs:843, deps/purpose/tests.rs:193 and :419, and rust_source/tests.rs:491, which test unrelated parsers.
- [new] crates/xtask/src/prepush/tests.rs:195 - judge_is_clean_only_on_a_silent_zero_status	fn	5924..6666 | Cross-platform unit test calling prepush::judge, refusal, and incomplete to verify silent status 0 passes on "" and "[]\n" while five non-silent, non-zero, and signal cases return the expected incomplete-scan refusals. Ranked sibling judge_refuses_a_zero_status_that_the_report_contradicts tests silent status 0 with non-empty or invalid reports; hooks/tests.rs and trailers/tests.rs have no scanner exit-judgement test.
- [new] crates/xtask/src/prepush/tests.rs:215 - judge_refuses_a_zero_status_that_the_report_contradicts	fn	6668..7152 | Cross-platform unit test calling prepush::judge, refusal, and incomplete to verify silent status 0 is refused without quoting stdout when the report is a non-empty JSON array, non-JSON text, or a JSON object. Ranked sibling judge_is_clean_only_on_a_silent_zero_status covers clean empty reports and non-silent, non-zero, or signal exits; hooks/tests.rs and trailers/tests.rs have no equivalent test.
- [new] crates/xtask/src/prepush/tests.rs:233 - judge_takes_a_finding_even_without_a_readable_report	fn	7154..7337 | Cross-platform unit test checking prepush::judge returns Some(Vec::new()) on silent exit code 3 with non-JSON stdout; compared with hooks/tests.rs and trailers/tests.rs, with no equivalent test.
- [new] crates/xtask/src/prepush/tests.rs:241 - fields_give_no_other_field_of_the_report	fn	7339..7748 | Cross-platform unit test checking prepush::fields extracts only the requested string field and returns empty if a finding lacks it; compared with hooks/tests.rs and trailers/tests.rs, with no equivalent gitleaks report-field test.
- [departure] crates/xtask/src/prepush/tests.rs:266 planted STAND_IN	const	8455..9274 | Unix-only (#[cfg(unix)], /bin/sh) gitleaks stand-in script that repeats prepush::RULES and the fuzz::REPOSITORY_ENV names independently so tests catch misconfiguration; os/scan.rs:123 STAND_IN (Miri suffix), workflows/lint/tests.rs:47 STAND_IN (Rust actionlint/ShellCheck stand-in), and workflows/self_test.rs:625 STAND_IN (40-digit SHA) are unrelated constants.
- [new] crates/xtask/src/prepush/tests.rs:297 planted Planted	struct	9423..9517 | Unix-only (#[cfg(unix)]) test fixture holding directory, working-repo and stand-in gitleaks paths; compared with abi/self_test.rs:844 Planted and fuzz_deny/self_test.rs:20 Planted, which hold C-compiler and deny-policy inputs.
- [reuses] crates/xtask/src/prepush/tests.rs:304 planted::impl(Planted) new	fn	9546..10788 | Calls `fixture::test_dir` for the Unix-only fixture directory and `fixture::git` to initialize the working and bare repositories. Calls `script` to install both the scanner stand-in and the pre-push capture hook. The five ranked constructors create reply, path, recorder or encoder values. `fuzz::self_test::planted_repository` initializes a seed-index fixture without a bare repository or capture hook.
- [reuses] crates/xtask/src/prepush/tests.rs:336 planted::impl(Planted) git	fn	10798..10906 | Calls fixture::git (crates/xtask/src/fixture.rs:495) on self.work and unwraps for Unix-only (#[cfg(unix)]) planted tests, distinct from prepush.rs:396 git which captures stdout for production.
- [reuses] crates/xtask/src/prepush/tests.rs:342 planted::impl(Planted) commit	fn	10986..11285 | Calls fixture::write_file (crates/xtask/src/fixture.rs:380), Planted::git and Planted::id to stage one file and advance HEAD in Unix-only (#[cfg(unix)]) tests; unlike reuse_report/self_test.rs:278 commit (stages the whole worktree via git add -f -A into a detached commit-tree) and cell/owned.rs:147 Owned::commit (container image).
- [reuses] crates/xtask/src/prepush/tests.rs:350 planted::impl(Planted) id	fn	11295..11484 | Calls repository::git_text (crates/xtask/src/repository.rs:18) for plain rev-parse in Unix-only (#[cfg(unix)]) tests because callers also resolve blobs and annotated tags, unlike reuse_report/tree.rs:22 resolve (commits only) and cell/owned.rs:343 Owned::name.
- [reuses] crates/xtask/src/prepush/tests.rs:357 planted::impl(Planted) push	fn	11554..11974 | Calls fixture::write_file (crates/xtask/src/fixture.rs:380), fixture::git (:495) and Planted::scan to capture git push hook stdin in Unix-only (#[cfg(unix)]) tests; compared with ironafs-xdr/tests/it/support.rs:84 sealed_bytes (unrelated XDR helper).
- [reuses] crates/xtask/src/prepush/tests.rs:368 planted::impl(Planted) scan_merge	fn	12130..12988 | Calls repository::git_text (crates/xtask/src/repository.rs:18) for write-tree and commit-tree plus Planted::id and Planted::scan in Unix-only (#[cfg(unix)]) tests; unlike reuse_report/self_test.rs:282 commit_with_parents, it commits the caller's prepared index without staging the worktree and builds push updates.
- [reuses] crates/xtask/src/prepush/tests.rs:389 planted::impl(Planted) parents	fn	13122..13470 | Calls Planted::git and Planted::commit in Unix-only (#[cfg(unix)]) tests to create each parent on a detached HEAD starting from main with a different version of a.txt; used by Planted::scan_merged_file and installed_gitleaks_passes_a_clean_push_and_refuses_each_secret.
- [reuses] crates/xtask/src/prepush/tests.rs:402 planted::impl(Planted) scan_merged_file	fn	13578..13998 | Calls Planted::parents, fixture::write_file (crates/xtask/src/fixture.rs:380), Planted::git and Planted::scan_merge to test merging one file in Unix-only (#[cfg(unix)]) tests; compared with os/self_test/mirrors.rs:61 transition (unrelated mirror check).
- [reuses] crates/xtask/src/prepush/tests.rs:413 planted::impl(Planted) scan	fn	14008..14129 | Calls Planted::scan_then_check with a no-op check closure for Unix-only (#[cfg(unix)]) scan tests; compared with length.rs:67 scan, ironafs-config/src/schema/reader.rs:184 Validator::scan, deps/pure_source.rs:205 scan, deps/purpose/walk.rs:1031 scan, and os/scan.rs:555 scan (unrelated scanners).
- [reuses] crates/xtask/src/prepush/tests.rs:418 planted::impl(Planted) scan_then_check	fn	14219..14705 | Calls prepush::scan_then_check (crates/xtask/src/prepush.rs:131) with the Unix-only (#[cfg(unix)]) Planted repository and scanner and decodes captured UTF-8 output; compared with ironafs-xdr/tests/it/support.rs:84 sealed_bytes (unrelated).
- [reuses] crates/xtask/src/prepush/tests.rs:434 planted::impl(Drop,for,Planted) drop	fn	14749..14831 | Calls fixture::remove_dir (crates/xtask/src/fixture.rs:490) to clean up the Unix-only (#[cfg(unix)]) Planted directory on drop; compared with ironafs-os/src/dump/harness.rs:403 PrivateDir::drop (separate crate) and fdpass/tests/held.rs:24 Held::drop (descriptor double).
- [reuses] crates/xtask/src/prepush/tests.rs:439 planted script	fn	14843..14970 | Calls fixture::write_file (crates/xtask/src/fixture.rs:380) and fixture::executable (:393) to plant an executable Unix-only (#[cfg(unix)]) test script; compared with cell/record/tests.rs:27 check_out, sched/tests.rs:24 boot_in, bans/tests.rs:1071 assert_isolated_build_refuses and cell/archive/tests.rs:2495 run_script.
- [departure] crates/xtask/src/prepush/tests.rs:444 planted clean	fn	14976..15104 | Independently repeats prepush::scan's clean-scan stdout format for Unix-only (#[cfg(unix)]) tests so assertions verify the output text rather than sharing the formatter; compared with deps/self_test.rs:1414 clean and bans/canary/tests.rs:39 fired.
- [departure] crates/xtask/src/prepush/tests.rs:448 planted NOTHING	const	15110..15199 | Independently repeats prepush::scan's no-op stdout line as a constant for Unix-only (#[cfg(unix)]) deletion and branch-rename tests so assertions check the emitted wording rather than sharing it with production.
- [departure] crates/xtask/src/prepush/tests.rs:451 planted in_the	fn	15259..15415 | Independently repeats prepush::found's "possible secret, in the" prefix (while sharing prepush::ADVICE) for Unix-only (#[cfg(unix)]) text-scan assertions, returning Vec<String> rather than Error; compared with git_failed, in_changes, cell/ca.rs:215 listed_members, os/binding/tests.rs:69 udp6 and os/inventory.rs:1256 split_cells.
- [departure] crates/xtask/src/prepush/tests.rs:459 planted git_failed	fn	15492..15765 | Repeats `prepush::git_output`'s refusal wording with hardcoded Unix `exit status: 128` inside `#[cfg(unix)] mod planted` so tests check the diagnostic independently of production formatting. Compared with `planted::in_the`, `cell::ca::listed_members`, `os::binding::tests::udp6`, `os::inventory::split_cells`, and `os::inventory::tests::problems_of`; none builds a Git failure refusal.
- [new] crates/xtask/src/prepush/tests.rs:467 planted new_ref	fn	15818..15927 | Formats a synthetic pre-push new-ref update line for `#[cfg(unix)] mod planted` tests. Compared with `ironafs_config::cell_name::tests::name`, `ironafs_config::tests::it::syntax::quote`, `ironafs_crypto::tests::it::support::read_vector_file`, `ironafs_events::field::tests::escaped`, and `ironafs_test_support::property::regression_test_name`, which only share the `(&str) -> String` signature, and `Planted::push` which captures live Git updates.
- [departure] crates/xtask/src/prepush/tests.rs:472 planted in_changes	fn	16001..16166 | Repeats `prepush::found`'s `"possible secret, gitleaks: ..."` wording with the stand-in's fixed fingerprint (while referencing `prepush::ADVICE`) in `#[cfg(unix)] mod planted` so tests check patch-scan refusals independently of production formatting. Differs from `planted::in_the` (text-scan `"in the "` prefix) and `bans::canary::tests::members` (package IDs).
- [reuses] crates/xtask/src/prepush/tests.rs:480 planted scan_passes_a_clean_branch_and_reads_a_new_one_from_its_first_commit	fn	16172..16614 | Calls `Planted::new`, `Planted::commit`, `Planted::push`, `Planted::git`, and `clean` to test an updated branch and a new branch from its first commit. Runs only on Unix (`#[cfg(unix)] mod planted`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:490 planted scan_reads_a_commit_that_only_a_tracking_branch_says_the_remote_holds	fn	16620..17038 | Calls `Planted::new`, `Planted::git`, `Planted::commit`, `Planted::push`, `made_up_secret`, `refusal`, and `in_changes` to verify a local tracking ref does not exclude an outgoing secret. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:499 planted scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration	fn	17044..19610 | Calls `Planted::new`, `Planted::commit`, `Planted::git`, `made_up_secret`, `script`, `fixture::write_file`, and its local `read` closure to check that 12 Git config keys, `.git/info/attributes` textconv, and `git replace` do not alter the scanned log across a root commit, submodule, and signed commit. Runs only on Unix (`#[cfg(unix)]`) with `STAND_IN` and a `/bin/sh` fake signer script.
- [reuses] crates/xtask/src/prepush/tests.rs:523 planted::scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration read	closure	18235..18428 | Calls `Planted::push`, `refusal`, and `in_changes` twice (before and after changing Git settings) and reads `planted.gitleaks.with_extension("read")` in this Unix-only test. Differs from the `read` closures in `os::allowlist::tests`, `fixture::tests`, and `seams::tests`, which only tokenize text or read files by relative path.
- [reuses] crates/xtask/src/prepush/tests.rs:557 planted scan_refuses_a_secret_only_in_a_message	fn	19616..20019 | Calls `Planted::new`, `Planted::commit`, `Planted::push`, `made_up_secret`, `refusal`, and `in_the` to test a secret present only in a commit message. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:568 planted scan_refuses_a_secret_only_in_a_name_or_address	fn	20025..21250 | Calls `Planted::new`, `Planted::git`, `Planted::id`, `Planted::push`, `made_up_secret`, `refusal`, and `in_the` across the four author and committer name/email slots. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:602 planted scan_refuses_a_secret_only_in_an_annotated_tag_of_a_pushed_commit	fn	21256..23632 | Calls `Planted::new`, `Planted::git`, `Planted::push`, `Planted::id`, `made_up_secret`, `clean`, `refusal`, and `in_the` for clean annotated tags, secrets in tag message/name/tagger fields, and force-moving a tag without new commits. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:653 planted scan_refuses_a_secret_that_only_a_merge_makes	fn	23638..25154 | Calls `Planted::new`, `Planted::scan_merged_file`, `made_up_secret`, `refusal`, and `in_the` over nine merge cases including post-NUL text/binary content and secrets assembled across two to four parents. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:685 planted scan_passes_a_merge_of_a_secret_that_a_parent_holds	fn	25160..26004 | Calls `Planted::new`, `Planted::scan_merged_file`, `made_up_secret`, and `clean` over five merge cases where a parent already holds the secret. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:706 planted scan_refuses_a_new_secret_beside_one_that_a_parent_holds	fn	26010..26483 | Calls `Planted::new`, `Planted::scan_merged_file`, `made_up_secret`, `refusal`, and `in_the` to test a newly formed secret beside one inherited from a parent. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:718 planted scan_passes_a_merge_that_renames_a_file_or_changes_no_text	fn	26489..28186 | Calls `Planted::new`, `Planted::commit`, `Planted::git`, `Planted::scan_merge`, `fixture::write_file`, `made_up_secret`, `clean`, `refusal`, and `in_the` for a renamed secret-bearing file, mode-only change, deletion from both parents, submodule gitlink, and a new secret added to the renamed file. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:753 planted scan_reads_a_forced_push_over_an_unknown_commit	fn	28192..29382 | Calls `Planted::new`, `Planted::commit`, `Planted::push`, `repository::git_text`, `fixture::git`, `made_up_secret`, `clean`, `refusal`, and `in_changes` to test force-pushing over a remote-only commit. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:790 planted scan_reads_every_update_and_skips_a_deletion	fn	29388..30953 | Calls `Planted::new`, `Planted::git`, `Planted::commit`, `Planted::push`, `Planted::id`, `Planted::scan`, `made_up_secret`, `refusal`, and `in_changes`, and uses `NOTHING`, for multi-ref pushes, a non-UTF-8 ref after a deletion, and a branch rename. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:820 planted scan_says_when_a_push_sends_nothing	fn	30959..31281 | Calls `Planted::new`, `Planted::git`, and `Planted::push`, and uses `NOTHING`, to verify a deletion-only push succeeds with `planted.gitleaks` set to an absent path. Runs only on Unix (`#[cfg(unix)]`).
- [reuses] crates/xtask/src/prepush/tests.rs:828 planted scan_refuses_what_it_cannot_read	fn	31287..31874 | Calls `Planted::new`, `Planted::scan`, `Planted::id`, `new_ref`, `refusal`, and `git_failed` to check refusal on an absent object ID and a blob object ID (with an independent literal expectation for the non-commit message). Runs only on Unix (`#[cfg(unix)]`).
- [reuses] crates/xtask/src/prepush/tests.rs:845 planted scan_refuses_a_failed_log_that_gitleaks_passes_over	fn	31880..32679 | Calls `Planted::new`, `Planted::commit`, `Planted::id`, `Planted::scan`, `script`, `refusal`, and `git_failed` (using `STAND_IN` and `LOG`) after deleting a blob object to verify the `git log` preflight fails even when the stand-in ignores it. Runs only on Unix (`#[cfg(unix)]`).
- [reuses] crates/xtask/src/prepush/tests.rs:867 planted scan_shows_nothing_of_git_and_takes_no_caller_settings	fn	32917..35145 | Calls `fixture::rerun_test`, `Planted::new`, `Planted::scan`, `Planted::id`, `fixture::write_file`, `fuzz::git_in`, `new_ref`, `refusal`, `incomplete`, and `git_failed` (using `REPOSITORY_ENV`, `CHILD`, and `MARKER`) to verify caller Git/gitleaks env vars are ignored and Git stderr markers/IDs are withheld. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [new] crates/xtask/src/prepush/tests.rs:868 planted::scan_shows_nothing_of_git_and_takes_no_caller_settings CHILD	const	32999..33048 | Defines the child-process sentinel variable `"IRONAFS_PREPUSH_TEST_CHILD"` for this Unix-only self-rerunning test. Compared with `CHILD` in `cell::runtime::tests::refused_thread_fails_the_step_and_ends_its_process` and `cell::tests::dispatch_refuses_each_variable_of_its_own_environment_even_set_to_nothing`, which hold distinct cell-test variable names.
- [new] crates/xtask/src/prepush/tests.rs:869 planted::scan_shows_nothing_of_git_and_takes_no_caller_settings MARKER	const	33057..33119 | Defines the invalid `.git/info/attributes` token planted to trigger a Git stderr warning in this Unix-only test. Compared with `length::MARKER` (long-file comment prefix) and `wipe::capture::tests::MARKER` (compiler stop marker), neither of which is a Git-attributes marker.
- [reuses] crates/xtask/src/prepush/tests.rs:918 planted scan_gives_gitleaks_each_text_alone	fn	35151..35847 | Calls `Planted::new`, `Planted::git`, `Planted::commit`, `Planted::push`, `script`, and `clean` with a modified `STAND_IN` to verify author name, email, two commit messages, and an annotated tag message are each sent in separate `stdin` runs. Runs only on Unix (`#[cfg(unix)]`).
- [reuses] crates/xtask/src/prepush/tests.rs:936 planted scan_then_check_runs_the_checks_only_after_a_clean_scan	fn	35853..36709 | Calls `Planted::new`, `Planted::id`, `Planted::scan_then_check`, `Planted::commit`, `new_ref`, `clean`, `made_up_secret`, `refusal`, and `in_changes` to verify the check callback runs and propagates errors after a clean scan, and is skipped after a finding. Runs only on Unix (`#[cfg(unix)]`) with the `STAND_IN` shell script.
- [reuses] crates/xtask/src/prepush/tests.rs:959 planted scan_refuses_when_gitleaks_is_missing_fails_or_does_not_read	fn	36715..37805 | Calls `Planted::new`, `Planted::commit`, `Planted::push`, `script`, `refusal`, and `incomplete` for four failing `/bin/sh` stand-in scripts and an absent binary path (with an independent literal expectation for missing gitleaks). Runs only on Unix (`#[cfg(unix)]`).
- [new] crates/xtask/src/prepush/tests.rs:988 planted LARGE_LINE	const	37811..37860 | Shares the repeated commit-message line between `commit_large_message` and `scan_refuses_a_found_made_up_secret_when_the_text_was_not_all_read` in `#[cfg(unix)] mod planted`. Compared with `planted::NOTHING`, `planted::STAND_IN`, `prepush::tests::LOCAL`, `prepush::tests::REMOTE`, and `scan_shows_nothing_of_git_and_takes_no_caller_settings::MARKER`; none holds this message line.
- [reuses] crates/xtask/src/prepush/tests.rs:993 planted commit_large_message	fn	38060..38486 | Calls `made_up_secret` and `fixture::write_file` to write a 1,441,832-byte input file from `LARGE_LINE` and a synthetic marker. Calls `Planted::git` with `commit -q --allow-empty -F` and returns `Planted::id("HEAD")`. `Planted::commit` instead stages a file and supplies a message with `-m`. The input exceeds a 1 MiB pipe and is shared by both Unix-only large-message tests.
- [reuses] crates/xtask/src/prepush/tests.rs:1008 planted scan_reads_a_message_larger_than_a_pipe_to_its_end	fn	38492..39097 | Calls `Planted::new`, `script`, `commit_large_message`, `Planted::push`, `refusal`, and `in_the` with a modified `STAND_IN` that writes 2 MiB via `/dev/zero`, `head`, and `tr` before reading stdin to verify concurrent pipe handling. Runs only on Unix (`#[cfg(unix)]`).
- [reuses] crates/xtask/src/prepush/tests.rs:1026 planted scan_refuses_when_gitleaks_fails_on_a_text	fn	39103..39829 | Calls `Planted::new`, `Planted::commit`, `script`, `Planted::push`, `refusal`, and `incomplete` with custom `/bin/sh` scripts that pass the `git` scan and fail or emit stderr on exit 3 during `stdin`. Runs only on Unix (`#[cfg(unix)]`).
- [reuses] crates/xtask/src/prepush/tests.rs:1048 planted scan_refuses_a_found_made_up_secret_when_the_text_was_not_all_read	fn	39835..40613 | Calls `Planted::new`, `commit_large_message`, `script`, `made_up_secret`, `Planted::push`, `refusal`, and `incomplete` (with `LARGE_LINE`) to verify an early-exiting stand-in reporting the made-up secret is still refused as incomplete. Runs only on Unix (`#[cfg(unix)]`) and asserts the Unix `Broken pipe (os error 32)` string.
- [reuses] crates/xtask/src/prepush/tests.rs:1069 planted installed_gitleaks_passes_a_clean_push_and_refuses_each_secret	fn	40619..43592 | Calls `Planted::new`, `fixture::write_file`, `Planted::commit`, `Planted::push`, `Planted::git`, `Planted::scan_merged_file`, `Planted::parents`, `Planted::scan_merge`, `made_up_secret`, `clean`, `refusal`, and `in_the` (using `ADVICE`) against the real `gitleaks` binary on `PATH`. Runs only on Unix (`#[cfg(unix)]`) and is `#[ignore]`d unless invoked with `--run-ignored`.
- [reuses] crates/xtask/src/workflows.rs:268 - hosted_event	fn	8154..9057 | Calls crates/xtask/src/fuzz.rs::is_zero_id in place of its inline all-zero byte loop to reject an all-zero commit SHA, while keeping workflows::is_oid for 40-character lowercase hex validation (distinct from prepush's 40- or 64-character is_git_id).
- [extends] crates/xtask/src/workflows/tests.rs:58 - hosted_inspection_reconciles_only_the_two_pinned_events	fn	1891..2974 | Extends the existing hosted_event unit test in crates/xtask/src/workflows/tests.rs by testing a 40-zero SHA alongside "" so refusal of an all-zero commit ID via fuzz::is_zero_id is covered.

Written by claude-code:claude-opus-5-6 for the maintainer.
