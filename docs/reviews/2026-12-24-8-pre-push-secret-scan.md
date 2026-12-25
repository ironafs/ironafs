<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The secret scan in the pre-push hook (#8)

Class I: the change is repository automation for contributors, and nothing in the AFS client changes. Part of [#8](https://github.com/ironafs/ironafs/issues/8). The earlier draft is [#111](https://github.com/ironafs/ironafs/pull/111).

- Base of every round up to the thirteenth: `93150b39e2ae51599949e40b2acb39ce291c0f87`.
- Reviewed head: `daf00a07b76226a16964d8af7f5d8ea3d56f752a`, tree `766e6ce6d5d133f2d835786dc9345edbb6f46d84`. Two joins with `main` and fix round 13 follow it, up to `26ab84cedf38a93667451daa666f52f1b282865b`, on base `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`. Gemini read the whole change there again, at `f17abf7efdf8004beee8c8a83348c989db55d750`, which adds only this record. Fix round 14, `dcbbec1f73228cdb1eef52781f7f7a91c730de0b`, tree `5b070de1b020145db30e3d72ea66ecd3b5f1ff12`, then changes one test. After that only this record changes. MISSING: a check of fix round 14 by another family.
- Pins of the candidate: see "Whole-change read".

`claude-code:claude-opus-5-6` wrote the code, the tests, the documentation and this record. A little text by `claude-code:claude-opus-5-5` from the earlier draft remains, such as `is_zero`, the constant `CHECK`, the first line of `run`'s comment, two test constants and three malformed updates in a test. Codex and Gemini wrote nothing in the change; several fixes follow repairs they proposed.

## What changes

- **`cargo xtask pre-push`** is new. The opt-in `pre-push` hook calls it. It scans what the push sends with the installed gitleaks, and then runs `cargo xtask check`.
- **What is scanned:** the changes of ordinary commits; the messages, authors and committers; annotated tags, nested ones too; and the whole files in which a merge differs from every parent. A secret in such a file is no finding if a parent's version of the file holds it.
- **What is left out as already sent:** only commits that Git says, for this push, the remote has. Tracking branches are not trusted.
- **The rules** are gitleaks' defaults. A `.gitleaks.toml` in the checkout, or a configuration the caller names, has no effect.
- **When it refuses:** on a finding, and whenever the scan is seen to be incomplete. Each text is scanned with a made-up secret at its end, which gitleaks must find. The commits whose messages were read are compared with the list of outgoing commits. Any message from gitleaks refuses the push. Neither its messages nor Git's are shown, since they could quote a secret.
- **`hooks install`** brings a hook that an earlier version wrote up to date. Install and uninstall treat a hook as ours only if its text is exactly what a version on `main` wrote. An edited one is refused, or backed up with `--force`.
- **`.gitleaksignore`** has 64 new lines. They are the published test vectors that the file already accepted, under the commit id that the change got when it landed.
- `CONTRIBUTING.md` and `AGENTS.md` describe the hook. `git_in` in `fuzz.rs` shares its list of variables, and `repository::root` is taken out of `with_scratch`; both behave as before.

gitleaks is now required for everyone who installs the hooks. The owner accepts this and the 64 lines by approving the merge; both are named in the pull request.

## Stated limits

The hook helps a contributor not to push a secret by accident. It is no barrier against the person who runs it.

- Files that Git treats as binary are not read, except in a merge. If a parent's binary file already holds a secret, the merge does not report it.
- File names, branch names and other commit headers, such as a signature, are not read. A refusal prints the file's name, so a secret in that name is shown on the contributor's own terminal.
- gitleaks reads the lines that each ordinary commit adds. A secret whose parts come in different commits is found only where a merge makes it whole.
- A finding in a message or in what a merge makes has no fingerprint, so `.gitleaksignore` cannot take it by commit.
- A merge that copies a parent's secret into another file is refused. So is one that keeps a secret in a file it changed too much for Git to see a rename.
- A merged file is held in memory. A very large one can end the hook, which refuses the push.
- `.gitleaksignore` is read as the checkout holds it, so a local change to it can hide a finding.
- That gitleaks read the patches is not proved. One that fails only there, with status 0 and no message, passes.
- The scan has no time limit. It runs in the terminal of the person who pushes, who can interrupt it.
- Found text is held in ordinary memory, as in Git and gitleaks, and is not wiped.
- A refusal names the file, so a secret that is also in a file's name is shown. Accepted: the refusal must say where to look, and the name goes to the terminal of the person who has the file.
- One match of a rule can pass over a secret on the next lines of the same text, and a rule that needs the very end of a file does not match in the texts handed over. Both are limits of gitleaks' rules.
- A text with the marks of a binary format at a fixed place is refused, never passed.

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

The other scan tests use a script in place of gitleaks, with real Git, a local remote and real pushes. They run on Unix only. They show what this code does, not what gitleaks does.

EXECUTED after fix round 13, at `26ab84ce`, which joins `main` at `6f362e30`:

- **Linux x86-64**, a build machine without a network: the full `cargo xtask check` ended with exit 0 (2773 tests run: 2773 passed, 19 skipped). It skipped `reuse` and `cargo deny`, which are not installed there.
- **macOS, arm64:** `clippy` for `xtask` gave no warning for macOS, Linux and Windows. The 75 tests of the touched modules passed, and so did the test against the real gitleaks. The full check was not run there.

NOT EXECUTED: the tests on Windows. CI runs on the pull request. Windows has no test of a whole scan.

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
- **Major, correctness (Sol). Stated limit.** A refusal for a merge prints the file's name.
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
- **Blocker (Astra, round 11), correctness. A stated limit.** A secret that is also in the file's name is shown by the refusal.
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

## Fix rounds

- **Fix round 1**, `c69e3ddf` and `2932c585`. EXECUTED: 1364 tests of `xtask`, the test against the real gitleaks, and `clippy` for three systems passed. Six fixes had a new test that failed on the old code. Three points had none there (the ref name and the two test gaps), so the final code was broken on purpose for them, and the tests failed.
- **Fix round 2**, `600bd0aa`. EXECUTED: 1366 tests, the real gitleaks and `clippy` passed. 17 planted faults were each caught, two of them only by the test against the real gitleaks. The writer found and fixed four more points: a last word such as `api_key:` no longer takes the made-up secret as its value, a message beside a finding is refused too, a report with a missing field is unreadable and not shorter, and a text that begins like a binary file is no longer skipped by gitleaks.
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
  - **Minor, correctness.** `parse` took an empty ref name, and `blobs` a line without two parents or without its status. Git writes neither. Both are refused now, as any other form is.
  - **Three minors, contract (one of them from the join).** Three statements of this record were false: the evidence of fix round 5, the program changes of `3551fab7`, and why `cell::runtime::collect` does not fit. They are corrected in place.
  - EXECUTED at `26ab84ce`, on Linux and macOS: see the end of the section on evidence.
  - EXECUTED on Linux, at the text of `fb0aa241` before the later join: `clippy` for `xtask` gave no warning and 75 tests of the touched modules passed. Then the guards were undone one at a time. Without the variable, either ref-name check, the parent count, the status count, the deleted-file case or the writing thread, exactly the named test failed, the last by nextest's 60-second limit. With one option at a time taken from the command, the settings test failed for 13 of the 15, all but the two above.

- **Fix round 14**, `dcbbec1f`, answers round 19: one test and no other code. `scan_refuses_a_secret_only_in_an_annotated_tag_of_a_pushed_commit` now also pushes a clean tag of a tag, one whose inner tag holds the secret, and one whose outer tag holds it. EXECUTED on macOS, arm64: with `peel` stopping after one tag, this test failed at the inner tag's secret and the other 31 tests of the module passed; with `peel` restored all 32 passed. nextest marked two tests of `parse` as leaky in one of three runs; they start no process. `clippy` for `xtask` gave no warning for macOS, Linux and Windows. The full check was not run again, and nothing was run on Linux.

Rounds 3 to 14, and the test fixes after round 12, are past the second. The owner's permission of 2026-12-24 is general: "you can run fixes more then twice, you can do it as many times as you think it's needed". The maintainer's session read it as covering this change. Asked to name the changes, the owner confirmed on the same day: "Fix rounds: my permission of 2026-12-24 covers 353, 130, 131, 111, 114, 124 and 133, all rounds made so far". 111 is the pull request of the earlier draft of this change. Fix rounds 13 and 14 came later and rest on the owner's standing permission for small fix rounds of the same day: "And I believe I said that if it's wording and other stuff like that, you have my permission to do it? and smaller ones...".

**Convergence note.** After round 5: Sol's blockers and majors went 8, 5, 5, 2, 0, and Neon's majors in rounds 2 to 5 went 0, 1, 0, 0. Most findings of rounds 2 and 3 came from the fix before them, because fix rounds 1 and 2 each replaced the way merges are read. The whole-change read then found six more in parts that no earlier round had asked about: what Git prints, local configuration, and the order of the steps. Since then the blockers and majors went 6, 2, 1, 0, and the last three were all about tests. Then a fresh session of Neon found one more blocker, of a kind nobody had asked about: how gitleaks matches across joined texts. Following it through took rounds 9 to 12: Astra's blockers and majors went 4, 2, 2, 0 and Neon's stayed at 0. The repair that ended it was simpler than what it replaced: every text is scanned alone. The two whole reads since then, by fresh sessions of Neon, gave 3 and then 1 major. Two of the four came from the join with `main`, one was a missing test, and the last was a wrong line in this record. Neither read found a secret that the scan misses. The minors went from 8 to 2. What is open is the new verdict list, which answers two findings of round 19, and the check of fix round 14.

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
- **After it:** fix round 14, which changes one test, and this record.

## Consistency pass

Commit: 26ab84cedf38a93667451daa666f52f1b282865b

MISSING: the list is being written anew.

- **Writer:** `codex:gpt-6.2-sol`, read-only, sessions of their own, the last lines at xhigh and the earlier ones at high. The workflow (§2, "Model routing") pins this seat at xhigh, so the earlier ones are a departure. Lines written on an earlier commit of the branch stand only where the definition's text is the same at `daf00a07`.
- **Verifier:** `gemini:gemini-4-neon-high`, two fresh sessions, all 131 lines at `daf00a07`. Lines 1 to 66: FAIL 0/5/7. Lines 67 to 131: PASS 0/0/1. All 13 points were about a label or a reason, and it gave the corrected line for each. The writer then checked the 13 at the code, accepted 12, and made one more exact (`peel`).
- **After fix round 13:** of the 132 lines below, 119 are the ones above, on definitions whose text is the same at this commit. The other 13 were drafted by `claude-code:claude-opus-5-6`, the author. MISSING: a writer and a verifier of other families for these 13: `impl(fmt,::,Display,for,UsageError) fmt`, `parse_pre_push_takes_no_argument`, `refused_thread_fails_the_step_and_ends_its_process`, `dispatch_refuses_each_variable_of_its_own_environment_even_set_to_nothing`, `parse`, `blobs`, `parse_refuses_a_malformed_update`, `blobs_reads_each_version_and_refuses_another_form`, `git_command_ignores_replacements_and_the_caller_s_diff_options`, `scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration`, `planted::scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration read`, `scan_passes_a_merge_that_renames_a_file_or_changes_no_text`, `scan_reads_a_message_larger_than_a_pipe_to_its_end`.
- **Report:** `cargo xtask reuse-report 6f362e30..26ab84ce`, floor 40, cap 5: 109 added and 23 changed definitions. 35 have no candidate. The highest score is 100, for `impl(fmt,::,Display,for,UsageError) fmt`, `is_zero`, `planted::impl(Planted) new`.
- **Cut by the cap:** 127 for `impl(fmt,::,Display,for,UsageError) fmt`; 92 for `planted::impl(Planted) new`; 64 for `impl(Gitleaks,<,'_,>) run`; 62 for `is_zero`; 58 for `run`; 55 for `parse`; 35 for `scan`; 31 for `hook_text`, `new_ref`; 30 for `planted::impl(Drop,for,Planted) drop`; 27 for `made_up_secret`; 21 for `parse`; 17 for `planted::scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration read`; 11 for `install_adds_commit_msg_alongside_an_existing_managed_pre_push`, `install_and_uninstall_treat_an_edited_managed_hook_as_foreign`, `CHECK`; 10 for `foreign_hook_blocks_install_and_uninstall_without_overwriting_either_hook`, `forced_install_moves_both_foreign_hooks_and_refuses_an_existing_backup`, `forced_install_reports_a_failed_backup_report_and_leaves_nothing_staged`; 6 for `install_brings_a_managed_hook_with_old_contents_up_to_date`; 4 for `uninstall_removes_only_the_exact_text_of_a_version`, `scan_refuses_a_secret_only_in_a_message`, `scan_reads_every_update_and_skips_a_deletion`; 3 for `executable`, `uninstall_in`, `forced_install_succeeds_when_a_directory_then_holds_its_staged_name`, `FOUND`, `scan_then_check`, `id`, `refusal`, `planted::impl(Planted) id`; 2 for `messages_refuse_a_log_that_is_not_of_the_listed_commits`, `planted::impl(Planted) scan`, `script`, `in_the`; 1 for `installed_command`, `clean`, `git_failed`, `installed_gitleaks_passes_a_clean_push_and_refuses_each_secret`; none for the rest.
- **Departures worth naming:**
  - `is_zero` asks whether an id is all zeros; `is_oid` in `workflows.rs` asks whether a text is an id.
  - `Gitleaks::run` clears the same Git variables as `git_in`, through the shared list, but starts gitleaks and not Git.
  - The thread that feeds gitleaks fits no helper: `workflows::blob_id` writes before it reads, and `cell::runtime::collect` takes a cell's `Step` and `Countdown`, caps the output and reports a cell's `Failure`.
  - `crate::output_text` and `repository::read_blobs` refuse text that is not UTF-8, which a pushed file may hold.
- **Manual comparisons:** the writer searched `crates/` and `fuzz/` for hook rendering and staged publication, Git commands and object ids, readers of revisions and of NUL-separated records, JSON extraction, fixture permissions and clean-up, commits of a prepared index, builders of updates, and tests that run themselves again. The report names one file it cannot rank, `.gitleaksignore`: its 64 lines repeat 64 earlier ones under another commit id.
- **Findings:** fourteen on earlier commits. Four were fixed by using or sharing the existing item (`replace` in `publish_hook`, `hook_text`, `Error::rules`, `fixture::remove_dir`), one went away with its code, five became departures with their reasons, the repeated test launch is `fixture::rerun_test`, two texts that tests repeated are the shared `NOTHING` and `incomplete`, and the last is the test fix in `daa7627d`. None is open.

- [extends] crates/xtask/src/args.rs:16 - Task	enum	302..1369 | Adds the `PrePush` variant to `args::Task` for the managed hook.
- [extends] crates/xtask/src/args.rs:107 impl(fmt,::,Display,for,UsageError) fmt	fn	2170..4635 | Adds `pre-push` to the usage text in `UsageError::fmt`, beside the existing `cell smoke`.
- [new] crates/xtask/src/args.rs:146 - parse	fn	4791..7537 | Parses push updates from the right to preserve spaces and non-UTF-8 bytes in ref names, and refuses an empty ref name. `fuzz::registry::parse` reads registry rows, and `cell::index::parse_packages` reads package records.
- [reuses] crates/xtask/src/args/tests.rs:35 - parse_pre_push_takes_no_argument	fn	902..1140 | Calls `args::tests::parses` with the bare command and one with a trailing argument, as `parse_cell_smoke_takes_no_option` does for its command.
- [reuses] crates/xtask/src/bans/self_test/canary.rs:312 - lint_planted	fn	11361..13271 | `lint_planted` calls `fixture::executable` on each extra file it writes on Unix.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:839 - refused_thread_fails_the_step_and_ends_its_process	fn	26801..28579 | Calls `fixture::rerun_test` in place of the removed `passes_alone`, with the same arguments and environment for the child.
- [reuses] crates/xtask/src/cell/tests.rs:661 - dispatch_refuses_each_variable_of_its_own_environment_even_set_to_nothing	fn	20071..21155 | Calls `fixture::rerun_test` in place of the removed `passes_alone`, once per specified variable. The child's environment and the assertions for both commands are as before.
- [extends] crates/xtask/src/fixture.rs:393 - executable	fn	14252..14491 | Makes the canary’s `executable` helper available as `fixture::executable` to both `lint_planted` and the pre-push `script` fixture. It sets mode 0755 by path, while `hooks::write_hook` sets permissions through the open staged file.
- [new] crates/xtask/src/fixture.rs:452 - rerun_test	fn	16440..16921 | Runs one exact unit test, asserts a single pass, and returns captured output. `fixture::test_dir` creates directories, `fixture::git` runs Git with given arguments and checks its exit status, `dump::harness::command_at` builds ignored-test commands, and the simulator’s supervisor tests exercise timeouts and failures.
- [extends] crates/xtask/src/fuzz.rs:402 - REPOSITORY_ENV	const	15641..15770 | Extracts `git_in`’s four repository environment names into `REPOSITORY_ENV` so the scanner can use the same list.
- [extends] crates/xtask/src/fuzz.rs:411 - git_in	fn	15859..16064 | Changes `git_in` to iterate over `REPOSITORY_ENV` and remove the same four variables as before.
- [extends] crates/xtask/src/hooks.rs:24 - Hook	struct	559..723 | Adds an `earlier` command list to `Hook` so installed scripts can be matched against previous versions of that hook.
- [extends] crates/xtask/src/hooks.rs:31 - HOOKS	const	725..1024 | Updates `HOOKS` so the pre-push script invokes `cargo xtask pre-push` and the previous `cargo xtask check` command remains recognized.
- [extends] crates/xtask/src/hooks.rs:59 - install_in	fn	1633..2242 | `install_in` changes only because `needs_install` now takes a `Hook` argument.
- [extends] crates/xtask/src/hooks.rs:77 - needs_install	fn	2244..2926 | Changes `needs_install` to use `installed_command` and schedule an update when the installed command differs from the current command.
- [extends] crates/xtask/src/hooks.rs:93 - install_hook	fn	2928..3349 | `install_hook` changes only because `publish_hook` now takes a `Hook` argument.
- [new] crates/xtask/src/hooks.rs:111 - hook_text	fn	3391..3470 | Pulls header and command assembly out of `write_hook` so installation and recognition share the same bytes. The hook installation tests assemble their expected text independently.
- [reuses] crates/xtask/src/hooks.rs:115 - write_hook	fn	3472..3745 | `write_hook` now calls `hook_text` to render the bytes written to the staged hook.
- [extends] crates/xtask/src/hooks.rs:126 - publish_hook	fn	3747..4920 | Extends `publish_hook` to replace a recognized managed hook after a hard-link collision. Forced installation and the managed upgrade share the `replace` closure.
- [reuses] crates/xtask/src/hooks.rs:133 publish_hook replace	closure	3908..4062 | Calls `Staged::rename` and maps its error through `Error::path_io` for both replacement paths in `publish_hook`.
- [extends] crates/xtask/src/hooks.rs:163 - backup_foreign_hook	fn	4989..5761 | `backup_foreign_hook` changes only to match the classifier’s new signature and result, passing the hook to `installed_command` and continuing to skip backups for missing or managed hooks.
- [extends] crates/xtask/src/hooks.rs:195 - uninstall_in	fn	6070..6522 | Updates `uninstall_in` to carry each `Hook` with its path and use `installed_command` for both preflight and removal of recognized scripts.
- [extends] crates/xtask/src/hooks.rs:212 - installed_command	fn	6746..7466 | Extends `managed_hook_exists` to return the recognized command for installation, backup and uninstall decisions. It uses `hook_text` to compare the complete contents against current and earlier managed versions.
- [departure] crates/xtask/src/hooks/tests.rs:117 - uninstall_removes_only_the_exact_text_of_a_version	fn	3500..4431 | Uses `fixture::test_dir` and `files::tests::entries` with literal script bodies rather than `hooks::HOOKS` or `hooks::hook_text` so the uninstall test independently specifies which versions and near-matches it must accept or refuse.
- [departure] crates/xtask/src/hooks/tests.rs:141 - install_adds_commit_msg_alongside_an_existing_managed_pre_push	fn	4433..5493 | Changes the test’s literal pre-existing script to `cargo xtask pre-push` rather than reading `hooks::HOOKS` or `hooks::hook_text` so it independently specifies the current script that installation should preserve.
- [departure] crates/xtask/src/hooks/tests.rs:170 - install_brings_a_managed_hook_with_old_contents_up_to_date	fn	5495..6337 | Uses `fixture::test_dir` and `files::tests::entries` with literal old and current commands rather than reading `hooks::HOOKS` or `hooks::hook_text` so the test independently checks which script is upgraded and what replaces it.
- [departure] crates/xtask/src/hooks/tests.rs:197 - install_and_uninstall_treat_an_edited_managed_hook_as_foreign	fn	6339..7601 | Uses `fixture::test_dir` with literal edited scripts and backup reports rather than `hooks::HOOKS`, `hooks::hook_text`, or `hooks::publish_hook`’s format so the test independently checks how both hook names are handled after a user edits a formerly managed script.
- [departure] crates/xtask/src/hooks/tests.rs:230 - foreign_hook_blocks_install_and_uninstall_without_overwriting_either_hook	fn	7603..8657 | Replaces the header-only fixture with literal current script text rather than reading `hooks::HOOKS` or `hooks::hook_text` so the test independently checks that refusal to remove a foreign commit-msg hook preserves the managed pre-push script.
- [departure] crates/xtask/src/hooks/tests.rs:258 - forced_install_moves_both_foreign_hooks_and_refuses_an_existing_backup	fn	8659..10888 | Updates the literal pre-push command in the expected installed hook script (rather than reading `hooks::HOOKS` or `hooks::hook_text`) so the force-install test independently checks what script is written after backup.
- [departure] crates/xtask/src/hooks/tests.rs:327 - forced_install_succeeds_when_a_directory_then_holds_its_staged_name	fn	11267..12510 | Keeps the `Obstructing` fixture and updates the literal expected pre-push script rather than reading `hooks::HOOKS` or `hooks::hook_text` so the test independently checks publication when a directory takes the old staging name.
- [departure] crates/xtask/src/hooks/tests.rs:379 - forced_install_reports_a_failed_backup_report_and_leaves_nothing_staged	fn	13335..14149 | Keeps the `Unwritable` fixture and updates the literal expected pre-push script rather than reading `hooks::HOOKS` or `hooks::hook_text` so the test independently checks what was published before backup reporting failed.
- [extends] crates/xtask/src/lib.rs:210 - run_task	fn	6131..8073 | Adds a `run_task` dispatch arm that passes locked stdin and the existing output writer to `prepush::run`.
- [new] crates/xtask/src/prepush.rs:61 - CHECK	const	2964..2995 | Adds the pre-push report and refusal name. `abi::CHECK`, `bans::CHECK`, and `fuzz::CHECK` each name their own checks.
- [new] crates/xtask/src/prepush.rs:65 - FOUND	const	3122..3143 | Assigns gitleaks a dedicated findings exit status. `workflows::lint::invoke` and `Error::check_status` were compared for their exit-status handling.
- [departure] crates/xtask/src/prepush.rs:72 - LOG	const	3478..3845 | `reuse_report::diff::hunks` also disables inter-hunk context, but reads one literal path as text to locate source spans. `LOG` sets the history and patch format required by gitleaks and the scan’s Git preflight.
- [departure] crates/xtask/src/prepush.rs:91 - MESSAGES	const	3922..3994 | `trailers::head_message` requests the HEAD message with `%B`. The scan format adds a NUL boundary, commit ID, and author and committer details so entries from a revision range can be checked and attributed.
- [new] crates/xtask/src/prepush.rs:95 - MERGED	const	4140..4262 | Defines the combined merge-diff arguments. The repository queries in `reuse_report::tree::snapshot` and `fuzz::git_ls_files` list one tree or the index.
- [new] crates/xtask/src/prepush.rs:106 - RULES	const	4340..4392 | Supplies TOML that selects gitleaks’ default rules. The `RULES` constants in `linux_fdpass` and `linux_udp6` hold typed socket constants.
- [new] crates/xtask/src/prepush.rs:108 - ADVICE	const	4394..4572 | Adds removal and revocation advice for a secret finding. The refusal text in `trailers::validate` and `workflows::refusal` addresses their respective checks.
- [reuses] crates/xtask/src/prepush.rs:118 - run	fn	4842..5110 | Calls `repository::root` to locate the checkout and passes `check::run` to `scan_then_check` as the existing local check aggregate.
- [new] crates/xtask/src/prepush.rs:127 - scan_then_check	fn	5173..5412 | Sequences the new `scan` before an injected `check` callback so tests can verify a failed scan blocks local checks; compared `check::run`, which runs fixed local checks without a scan gate, and `os::self_test::clauses::run` and `wipe::check_targets` from the report.
- [new] crates/xtask/src/prepush.rs:138 - Text	struct	5485..5620 | Adds a scan entry holding text, its report location, and parent blob IDs. `repository::Sources` maps paths to text, and `reuse_report::tree::Snapshot` holds a tree’s path inventory and sources.
- [new] crates/xtask/src/prepush.rs:146 - scan	fn	5677..7570 | Plans outgoing revisions from push updates and uses a deletion’s old commit as remote history when it resolves locally. `length::scan` reads staged Rust files, and `deps::pure_source::scan` walks workspace members.
- [new] crates/xtask/src/prepush.rs:203 - Update	struct	7615..7709 | Holds the two object IDs from one push update. `fuzz::staged_file` pairs an index path with one ID, and `workflows::manifest::Snapshot::bind` checks a workflow snapshot’s destination identity (while `workflows::Destination` holds destination ref and commit metadata).
- [new] crates/xtask/src/prepush.rs:212 - parse	fn	7953..8854 | Parses push updates from the right to preserve spaces and non-UTF-8 bytes in ref names, and refuses an empty ref name. `fuzz::registry::parse` reads registry rows, and `cell::index::parse_packages` reads package records.
- [reuses] crates/xtask/src/prepush.rs:218 parse field	closure	8301..8334 | Calls the existing reverse-split iterator’s `next` method to take successive fields from one push update.
- [reuses] crates/xtask/src/prepush.rs:237 - id	fn	8885..8987 | Uses `fuzz::is_git_id` to validate each decoded field, sharing the full object-ID check used by `fuzz::staged_file`.
- [departure] crates/xtask/src/prepush.rs:242 - is_zero	fn	9055..9127 | `workflows::hosted_event` checks for an all-zero ID inline, and `workflows::is_oid` checks ID syntax. The scan names the sentinel check because a zero local ID identifies a deletion.
- [departure] crates/xtask/src/prepush.rs:247 - peel	fn	9205..10500 | `reuse_report::tree::resolve` receives only the commit ID from `git rev-parse`. `peel` reads each annotated tag with `git cat-file`, validates targets with `fuzz::is_git_id`, and collects `tag_parts` so the tag contents can be scanned.
- [new] crates/xtask/src/prepush.rs:284 - tag_parts	fn	10666..11046 | Separates the tag message from its headers and splits only the tagger line at angle brackets. `messages` reads formatted commit records, and `abi::tests::include_names` extracts C include names.
- [departure] crates/xtask/src/prepush.rs:298 - has_commit	fn	11105..11389 | `reuse_report::tree::resolve` requires a commit ID and errors if resolution fails. `has_commit` treats an unavailable remote tip as absent so it stays out of the exclusions and the scan covers more history.
- [departure] crates/xtask/src/prepush.rs:313 - messages	fn	11797..12736 | `repository::records` reads NUL-terminated lists. `messages` checks NUL-prefixed log entries against the revision list in order so it can attribute each distinct identity field and every separate message to a commit.
- [new] crates/xtask/src/prepush.rs:343 - merged_files	fn	12861..13631 | Lists combined merge-diff files with `git` and `MERGED`, splits the NUL-delimited output via `repository::records`, parses multi-parent blob versions with `blobs`, and reads each merged blob with `blob`; compared `reuse_report::diff::paths` (pairs status and path records from a two-tree `git diff`) and `reuse_report::tree::snapshot` (reads regular blobs from one tree).
- [new] crates/xtask/src/prepush.rs:365 - blobs	fn	13840..14454 | Parses all parent and result versions from a combined diff row, which must have two or more parents and one status field. `fuzz::staged_file` and `reuse_report::tree::snapshot` each parse a row containing one object ID.
- [departure] crates/xtask/src/prepush.rs:381 - blob	fn	14456..14570 | `repository::read_blobs` batches path-keyed UTF-8 source blobs using a scratch request file. `blob` reads one object by ID and uses lossy decoding so scans can inspect text in blobs containing invalid UTF-8.
- [reuses] crates/xtask/src/prepush.rs:387 - git_command	fn	14662..14846 | Calls `fuzz::git_in` to target the checkout, then disables replacement objects and removes `GIT_DIFF_OPTS` for the scan’s direct Git commands.
- [departure] crates/xtask/src/prepush.rs:396 - git	fn	14900..15115 | `crate::output_text` rejects invalid UTF-8. The scan needs to retain readable text around invalid bytes, so `git` calls `git_output` with piped stdout and decodes it lossily.
- [departure] crates/xtask/src/prepush.rs:402 - git_output	fn	15194..15951 | `crate::output_text` returns strict UTF-8 and leaves stderr routing to its caller. `git_output` accepts captured or discarded stdout, suppresses stderr, and includes the Git arguments in a nonzero-status refusal.
- [new] crates/xtask/src/prepush.rs:432 - Gitleaks	struct	16000..16066 | Holds the gitleaks executable and repository root for both scan modes. `os::gate::Gate` holds a compiled gate executable, and `cell::runtime::EngineRun` manages cell commands.
- [new] crates/xtask/src/prepush.rs:439 impl(Gitleaks,<,'_,>) scan_changes	fn	16161..17031 | Preflights `git log -p -U0` via `git_output` and runs `gitleaks git` via `Gitleaks::run` to scan ordinary commits’ patches and report fingerprints via `found`; compared `workflows::lint::invoke` (runs an external linter on repository files) and `reuse_report::diff::hunks` (runs `git diff -U0` on one literal path).
- [new] crates/xtask/src/prepush.rs:461 impl(Gitleaks,<,'_,>) scan_texts	fn	17229..18018 | Scans each `Text` with `Gitleaks::secrets`, filters out secrets already held by parent blobs read via `blob`, and deduplicates adjacent places before calling `found`; compared `bans::lint_workspace` and `workflows::lint::invoke`, which scan workspace inputs without parent-blob subtraction.
- [new] crates/xtask/src/prepush.rs:492 impl(Gitleaks,<,'_,>) secrets	fn	18494..18985 | Adds and removes a synthetic finding to check that gitleaks read through the end of stdin. `bans::canary::verdict` checks that planted Clippy diagnostics appeared.
- [departure] crates/xtask/src/prepush.rs:505 impl(Gitleaks,<,'_,>) run	fn	19122..21848 | Shares `REPOSITORY_ENV` with `fuzz::git_in` and applies the Git overrides used by `git_command`. It builds its own command to start gitleaks, pass those overrides to Git subprocesses, and handle the scanner’s input and report.
- [departure] crates/xtask/src/prepush.rs:570 - judge	fn	22071..22642 | `workflows::lint::invoke` reports tool diagnostics. `judge` uses gitleaks’ exit code and stderr silence to decide whether the scan completed, and withholds diagnostics that could contain scanned text.
- [reuses] crates/xtask/src/prepush.rs:591 - incomplete	fn	22644..22811 | Uses `Error::rule` to create the pre-push refusal with the scan failure reason.
- [reuses] crates/xtask/src/prepush.rs:600 - fields	fn	22965..23294 | Calls `json::parse` and `Value::as_array`, `get` and `as_str` to collect the requested field. A missing or non-string field makes the result empty.
- [reuses] crates/xtask/src/prepush.rs:614 - found	fn	23418..23825 | Calls `Error::rules` with the formatted places or fallback, followed by the remediation advice.
- [new] crates/xtask/src/prepush.rs:628 - made_up_secret	fn	23924..24052 | Builds a synthetic token at runtime for the scanner check and tests. `bans::planted_source` assembles lint examples, and `grants::self_test::allowed_file` builds a grant fixture path.
- [departure] crates/xtask/src/prepush/tests.rs:15 - LOCAL	const	530..593 | `workflows::self_test::STAND_IN` has the same digits. `LOCAL` is a pre-push update fixture that also supplies the expected local object ID.
- [departure] crates/xtask/src/prepush/tests.rs:16 - REMOTE	const	594..658 | `workflows::self_test::STAND_IN_BASE` has the same digits. `REMOTE` is a pre-push update fixture that also supplies the expected remote object ID.
- [new] crates/xtask/src/prepush/tests.rs:20 - refusal	fn	706..1001 | Extracts violations from a pre-push `Error::Rules` result. `cell::tests::refusal` extracts a cell failure, and `os::inventory::tests::assert_file_problems` checks inventory results in place.
- [departure] crates/xtask/src/prepush/tests.rs:31 - incomplete	fn	1072..1218 | `prepush::incomplete` builds the production error. The test helper returns a one-element array with independent wording so unit and planted tests can check the exact diagnostic.
- [departure] crates/xtask/src/prepush/tests.rs:38 - parse_reads_each_update_and_a_local_ref_with_spaces	fn	1220..1786 | Uses `LOCAL` and `REMOTE` with independently specified `Update` values. `parse_reads_a_ref_name_that_is_not_utf8` covers byte encoding, while this test covers multiple updates, both object ID widths, spaces and empty input.
- [departure] crates/xtask/src/prepush/tests.rs:60 - parse_reads_a_ref_name_that_is_not_utf8	fn	1788..2151 | Uses `LOCAL` and `REMOTE` to check an independently specified `Update` when both ref names contain invalid UTF-8. `parse_reads_each_update_and_a_local_ref_with_spaces` uses UTF-8 input with a space-bearing local ref.
- [departure] crates/xtask/src/prepush/tests.rs:79 - parse_refuses_a_malformed_update	fn	2153..2908 | Uses `LOCAL`, `REMOTE` and `refusal` to check exact diagnostic text for malformed updates, an empty ref name on either side among them, following a valid one. The test supplies that text independently of `parse`.
- [reuses] crates/xtask/src/prepush/tests.rs:100 - blobs_reads_each_version_and_refuses_another_form	fn	2910..3724 | Uses `LOCAL` and `REMOTE` to check that `blobs` returns `Some`/`None` slots for regular files, symlinks, absent files and submodules, and `None` for malformed records, such as one with fewer than two parents or without exactly one status.
- [departure] crates/xtask/src/prepush/tests.rs:124 - tag_parts_are_the_header_lines_the_tagger_s_fields_and_the_message	fn	3726..4142 | `scan_refuses_a_secret_only_in_an_annotated_tag_of_a_pushed_commit` checks detection. This test calls `tag_parts` with independent expected slices to verify that brackets outside the tagger line and blank lines within the message are preserved.
- [new] crates/xtask/src/prepush/tests.rs:140 - git_command_ignores_replacements_and_the_caller_s_diff_options	fn	4144..4580 | Checks the two variables that `git_command` sets or removes, on the command itself. `scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration` sees only the replacement that gitleaks' own run ignores, and `os::grammar::reserved`, the one candidate, looks up a word.
- [departure] crates/xtask/src/prepush/tests.rs:153 - messages_refuse_a_log_that_is_not_of_the_listed_commits	fn	4582..5901 | `scan_gives_gitleaks_each_text_alone` checks what reaches the scanner. This parser test independently specifies the exact texts and refusals, including identity deduplication, a repeated identity retained as a message, and a duplicate commit ID rejected.
- [reuses] crates/xtask/src/prepush/tests.rs:195 - judge_is_clean_only_on_a_silent_zero_status	fn	5903..6600 | Calls `judge` with scanner exit and stderr cases, then uses `refusal` and the test helper `incomplete` to check the rejected outcomes.
- [departure] crates/xtask/src/prepush/tests.rs:213 - judge_takes_a_finding_even_without_a_readable_report	fn	6602..6785 | Specifies the finding with an empty place list directly. `judge_is_clean_only_on_a_silent_zero_status` covers clean and incomplete scans, while this test covers a silent finding with unreadable JSON.
- [new] crates/xtask/src/prepush/tests.rs:221 - fields_give_no_other_field_of_the_report	fn	6787..7196 | Compared `json::tests::parse_reads_nested_objects_arrays_and_scalars` and `judge_takes_a_finding_even_without_a_readable_report`. This standalone unit test checks `fields` on a literal JSON report for selected fingerprints and empty output when any finding lacks the requested field.
- [departure] crates/xtask/src/prepush/tests.rs:246 planted STAND_IN	const	7903..8722 | The `STAND_IN` keeps its expected rules separate from `prepush::RULES` so it can reject the wrong configuration. Its own environment check also rejects a nonempty `GIT_DIFF_OPTS`.
- [new] crates/xtask/src/prepush/tests.rs:277 planted Planted	struct	8871..8965 | Holds the temporary directory, working repository and scanner executable paths. The `Planted` types in `abi::self_test` and `fuzz_deny::self_test` hold compiler-case inputs and policy-file contents, respectively.
- [departure] crates/xtask/src/prepush/tests.rs:284 planted::impl(Planted) new	fn	8994..10236 | Uses `fixture::test_dir` and `fixture::git` to set up a working repository, bare remote and capturing hook. `fuzz::self_test::planted_repository` only needs a single repository with a staged index.
- [reuses] crates/xtask/src/prepush/tests.rs:316 planted::impl(Planted) git	fn	10246..10354 | Calls `fixture::git` with `self.work` and requires success when tests run commands in the planted working repository.
- [departure] crates/xtask/src/prepush/tests.rs:322 planted::impl(Planted) commit	fn	10434..10733 | Uses `fixture::write_file`, `Planted::git` and `Planted::id` to stage one path and advance `HEAD`. `reuse_report::self_test::commit` stages the whole worktree and creates an unreferenced commit.
- [departure] crates/xtask/src/prepush/tests.rs:330 planted::impl(Planted) id	fn	10743..10932 | Uses `repository::git_text` for plain `rev-parse` because tests also need blob and annotated-tag IDs. `reuse_report::tree::resolve` resolves and validates a commit ID.
- [reuses] crates/xtask/src/prepush/tests.rs:337 planted::impl(Planted) push	fn	11002..11422 | Calls `fixture::write_file` to mark the capture file, `fixture::git` to run the push that the hook refuses, and `Planted::scan` to scan the captured updates.
- [departure] crates/xtask/src/prepush/tests.rs:348 planted::impl(Planted) scan_merge	fn	11578..12436 | `reuse_report::self_test::commit_with_parents` stages the whole worktree first. `Planted::scan_merge` needs to commit the exact index its callers prepared.
- [reuses] crates/xtask/src/prepush/tests.rs:369 planted::impl(Planted) parents	fn	12570..12918 | Calls `Planted::git` to detach at `main` and `Planted::commit` to write each parent version of `a.txt`. Both merge fixtures use the resulting commit IDs.
- [reuses] crates/xtask/src/prepush/tests.rs:382 planted::impl(Planted) scan_merged_file	fn	13026..13446 | Calls `Planted::parents` to prepare parent commits, then stages the merged file and calls `Planted::scan_merge`.
- [reuses] crates/xtask/src/prepush/tests.rs:393 planted::impl(Planted) scan	fn	13456..13577 | Calls `Planted::scan_then_check` with a no-op check so scan-only tests use the same setup and output capture.
- [reuses] crates/xtask/src/prepush/tests.rs:398 planted::impl(Planted) scan_then_check	fn	13667..14153 | Calls production `prepush::scan_then_check` with the planted repository and scanner, capturing output in a buffer for the tests.
- [reuses] crates/xtask/src/prepush/tests.rs:414 planted::impl(Drop,for,Planted) drop	fn	14197..14279 | Calls `fixture::remove_dir` for best-effort cleanup when `Planted` is dropped.
- [reuses] crates/xtask/src/prepush/tests.rs:419 planted script	fn	14291..14418 | The pre-push `script` fixture calls `fixture::write_file` to plant the script and `fixture::executable` to make it runnable.
- [departure] crates/xtask/src/prepush/tests.rs:424 planted clean	fn	14424..14552 | Keeps the expected success wording in the test fixture and takes the expected count from the caller. This lets the tests check the report emitted by `prepush::scan`.
- [departure] crates/xtask/src/prepush/tests.rs:428 planted NOTHING	const	14558..14647 | `scan` emits the no-scan diagnostic. `NOTHING` gives the branch-rename and deletion-only tests a shared literal expectation independent of the implementation.
- [departure] crates/xtask/src/prepush/tests.rs:431 planted in_the	fn	14707..14863 | Keeps the expected text-scan wording independent of `found`, while sharing `ADVICE`. `in_changes` supplies the separate fingerprint-based expectation for the patch scan.
- [departure] crates/xtask/src/prepush/tests.rs:439 planted git_failed	fn	14940..15213 | Keeps the expected Git status and refusal wording independent of `git_output` so the tests can check the diagnostic.
- [new] crates/xtask/src/prepush/tests.rs:447 planted new_ref	fn	15266..15375 | Builds one synthetic new-ref update with a zero old ID. `Planted::push` captures Git’s actual updates, and `scan_reads_every_update_and_skips_a_deletion` builds a mixed update stream.
- [departure] crates/xtask/src/prepush/tests.rs:452 planted in_changes	fn	15449..15614 | Keeps the expected patch-scan wording and stand-in fingerprint independent of `found`, while sharing `ADVICE`. `in_the` supplies the place-based expectation for the text scan.
- [departure] crates/xtask/src/prepush/tests.rs:460 planted scan_passes_a_clean_branch_and_reads_a_new_one_from_its_first_commit	fn	15620..16062 | Uses `Planted::push` and `clean` with independently chosen counts for an existing branch and a new branch. `scan_reads_a_commit_that_only_a_tracking_branch_says_the_remote_holds` covers a new branch with a stale tracking ref and a secret.
- [departure] crates/xtask/src/prepush/tests.rs:470 planted scan_reads_a_commit_that_only_a_tracking_branch_says_the_remote_holds	fn	16068..16486 | Uses `Planted::push` and `in_changes` to check that a local tracking ref cannot exclude an outgoing secret. `scan_passes_a_clean_branch_and_reads_a_new_one_from_its_first_commit` covers a new branch without that tracking ref.
- [departure] crates/xtask/src/prepush/tests.rs:479 planted scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration	fn	16492..19058 | `scan_shows_nothing_of_git_and_takes_no_caller_settings` exercises inherited settings and diagnostic suppression. This test changes checkout settings and requires the log that gitleaks reads to stay the same, over a root commit, a submodule and a signed commit, with separate checks of its header, prefixes and hunks.
- [reuses] crates/xtask/src/prepush/tests.rs:503 planted::scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration read	closure	17683..17876 | Calls `Planted::push`, `refusal` and `in_changes` for the push made before and after the settings change, then returns what the stand-in kept of the log.
- [departure] crates/xtask/src/prepush/tests.rs:537 planted scan_refuses_a_secret_only_in_a_message	fn	19064..19467 | Uses `Planted::commit`, `Planted::push` and `in_the` for a secret solely in a commit message. `scan_refuses_a_secret_only_in_a_name_or_address` covers author and committer fields.
- [departure] crates/xtask/src/prepush/tests.rs:548 planted scan_refuses_a_secret_only_in_a_name_or_address	fn	19473..20698 | Uses `Planted::git`, `Planted::push` and `in_the` to cover all four author and committer name and address fields. `scan_refuses_a_secret_only_in_a_message` covers the message body.
- [departure] crates/xtask/src/prepush/tests.rs:582 planted scan_refuses_a_secret_only_in_an_annotated_tag_of_a_pushed_commit	fn	20704..22394 | `scan_refuses_a_secret_only_in_a_name_or_address` covers commit identities. This case uses `Planted::push` and `in_the` to verify that tag names, tagger details, and messages are found and attributed to the annotated tag.
- [departure] crates/xtask/src/prepush/tests.rs:620 planted scan_refuses_a_secret_that_only_a_merge_makes	fn	22400..23916 | Uses `Planted::scan_merged_file` and `in_the` for secrets first present in a merge, including split lines and binary content. `scan_refuses_a_new_secret_beside_one_that_a_parent_holds` also puts an inherited secret in the result.
- [departure] crates/xtask/src/prepush/tests.rs:652 planted scan_passes_a_merge_of_a_secret_that_a_parent_holds	fn	23922..24766 | Uses `Planted::scan_merged_file` and `clean` to check acceptance when a parent already contains the secret. `scan_refuses_a_secret_that_only_a_merge_makes` checks findings absent from every parent.
- [departure] crates/xtask/src/prepush/tests.rs:673 planted scan_refuses_a_new_secret_beside_one_that_a_parent_holds	fn	24772..25245 | Uses `Planted::scan_merged_file` and `in_the` to check that filtering an inherited secret leaves a second, newly formed secret. `scan_passes_a_merge_of_a_secret_that_a_parent_holds` expects acceptance when only the inherited secret is present.
- [departure] crates/xtask/src/prepush/tests.rs:685 planted scan_passes_a_merge_that_renames_a_file_or_changes_no_text	fn	25251..26948 | Uses `Planted::scan_merge` to check rename handling, index changes without text to scan, a file deleted from both parents among them, and a new secret in the renamed file. `scan_passes_a_merge_of_a_secret_that_a_parent_holds` keeps the file at the same path.
- [departure] crates/xtask/src/prepush/tests.rs:720 planted scan_reads_a_forced_push_over_an_unknown_commit	fn	26954..28144 | Uses `Planted::push`, `clean` and `in_changes` to check a forced update whose advertised old commit exists only on the remote. `scan_passes_a_clean_branch_and_reads_a_new_one_from_its_first_commit` covers a new branch with no old commit.
- [reuses] crates/xtask/src/prepush/tests.rs:757 planted scan_reads_every_update_and_skips_a_deletion	fn	28150..29715 | Uses `Planted::push` and `Planted::scan` with `in_changes` for mixed updates, including a non-UTF-8 ref. It uses `NOTHING` to verify that a branch rename sends no new commit.
- [reuses] crates/xtask/src/prepush/tests.rs:787 planted scan_says_when_a_push_sends_nothing	fn	29721..30043 | Uses `Planted::push` and `NOTHING` to verify that a deletion-only push succeeds with no scanner executable available.
- [departure] crates/xtask/src/prepush/tests.rs:795 planted scan_refuses_what_it_cannot_read	fn	30049..30636 | Uses `Planted::scan` with an absent object and an existing blob, and keeps the expected refusals independent. `scan_refuses_a_failed_log_that_gitleaks_passes_over` starts with valid commits and fails during patch generation.
- [departure] crates/xtask/src/prepush/tests.rs:812 planted scan_refuses_a_failed_log_that_gitleaks_passes_over	fn	30642..31441 | Uses `Planted::scan` with a modified `STAND_IN` and `git_failed` (with `LOG` for the `git log` flags). It checks a missing patch blob even when the scanner reports success, whereas `scan_refuses_what_it_cannot_read` fails during object resolution.
- [departure] crates/xtask/src/prepush/tests.rs:834 planted scan_shows_nothing_of_git_and_takes_no_caller_settings	fn	31679..33907 | Uses `fixture::rerun_test` to set inherited options and capture stderr, and `incomplete` and `git_failed` to check the refusals. `scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration` exercises checkout settings and checks patch formatting.
- [new] crates/xtask/src/prepush/tests.rs:835 planted::scan_shows_nothing_of_git_and_takes_no_caller_settings CHILD	const	31761..31810 | Selects the pre-push child branch by variable presence. The `CHILD` in `dispatch_pin_refuses_each_variable_of_its_own_environment_even_set_to_nothing` carries the name of the variable being tested.
- [new] crates/xtask/src/prepush/tests.rs:836 planted::scan_shows_nothing_of_git_and_takes_no_caller_settings MARKER	const	31819..31881 | Supplies a marker planted in Git attributes to identify Git’s diagnostic. `length::MARKER` identifies source annotations, and `wipe::capture::tests::MARKER` identifies a planted Cargo failure.
- [new] crates/xtask/src/prepush/tests.rs:885 planted scan_gives_gitleaks_each_text_alone	fn	33913..34609 | A modified `STAND_IN` rejects any scanner input containing multiple marked parts. `messages_refuse_a_log_that_is_not_of_the_listed_commits` checks parsed commit texts, and `installed_gitleaks_passes_a_clean_push_and_refuses_each_secret` checks detection with real scanner rules.
- [reuses] crates/xtask/src/prepush/tests.rs:903 planted scan_then_check_runs_the_checks_only_after_a_clean_scan	fn	34615..35471 | Calls `Planted::new`, `Planted::scan_then_check`, `Planted::commit`, `Planted::id`, `new_ref`, `clean`, `made_up_secret`, `refusal` and `in_changes` to verify that the check runs after a clean scan, its error propagates, and a scan refusal skips it.
- [departure] crates/xtask/src/prepush/tests.rs:926 planted scan_refuses_when_gitleaks_is_missing_fails_or_does_not_read	fn	35477..36567 | Uses the test helper `incomplete` for scanner failures and keeps its own expected missing-executable diagnostic. `scan_refuses_when_gitleaks_fails_on_a_text` lets patch scanning succeed before testing a text-mode failure.
- [new] crates/xtask/src/prepush/tests.rs:955 planted LARGE_LINE	const	36573..36622 | Shares the repeated message line between `commit_large_message` and the early-exit stand-in. The `MARKER` in `scan_shows_nothing_of_git_and_takes_no_caller_settings` identifies a planted Git diagnostic.
- [departure] crates/xtask/src/prepush/tests.rs:960 planted commit_large_message	fn	36822..37248 | `Planted::commit` stages a file and passes its message with `-m`. `commit_large_message` uses `--allow-empty` and `-F` to commit a message larger than the pipe without staging a file change.
- [departure] crates/xtask/src/prepush/tests.rs:975 planted scan_reads_a_message_larger_than_a_pipe_to_its_end	fn	37254..37859 | Uses `commit_large_message`, `Planted::push` and `in_the` to check detection at the tail of a message larger than a pipe, with a stand-in that also fills its output pipe before it reads. `scan_refuses_a_secret_only_in_a_message` uses a short message and the plain stand-in.
- [departure] crates/xtask/src/prepush/tests.rs:993 planted scan_refuses_when_gitleaks_fails_on_a_text	fn	37865..38591 | Uses the test helper `incomplete` for text-mode exit and stderr refusals after a successful patch scan. `scan_refuses_when_gitleaks_is_missing_fails_or_does_not_read` also covers launch failure and patch-mode errors.
- [departure] crates/xtask/src/prepush/tests.rs:1015 planted scan_refuses_a_found_made_up_secret_when_the_text_was_not_all_read	fn	38597..39375 | `scan_reads_a_message_larger_than_a_pipe_to_its_end` verifies full delivery. This test drains ordinary inputs, exits early only on `LARGE_LINE`, and uses `incomplete` to verify that a reported finding does not override the broken-pipe refusal.
- [departure] crates/xtask/src/prepush/tests.rs:1036 planted installed_gitleaks_passes_a_clean_push_and_refuses_each_secret	fn	39381..42354 | Uses `Planted::parents` and `Planted::scan_merge` for the two-file case. `scan_refuses_a_secret_that_only_a_merge_makes` uses the stand-in, while this test needs installed gitleaks to check real rule matching and independently specified findings.
- [reuses] crates/xtask/src/repository.rs:24 - with_scratch	fn	737..1099 | Calls the extracted `repository::root` in place of the same inline lookup and canonicalization. The length check and the reuse-report modes still receive the canonical root and private scratch directory.
- [extends] crates/xtask/src/repository.rs:36 - root	fn	1167..1440 | Extracts the canonical root lookup from `with_scratch` and makes it callable by `prepush::run`. It keeps the existing `git_text` call, line-ending trim and canonicalization.

Written by claude-code:claude-opus-5-6 for the maintainer.
