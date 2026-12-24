<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# First file read by the lab prototype: interim record

Interim record for [#462](https://github.com/ironafs/ironafs/issues/462),
landed by pull request [#467](https://github.com/ironafs/ironafs/pull/467). On 2026-12-22 an unshipped prototype fetched
one known 40-byte public file, by its identifier, from an AFS file server in
the isolated lab of #51, in three runs. The isolation proof came first and
does not count: its recording was discarded by design. The next two
recordings were kept, and both reads were accepted.

- **Program:** commit `1e950123` of the local, unpublished branch
  `spike-lab-read`, which never merges.
- **Expected server release:** OpenAFS 1.8.16.1-1, a Debian package, from
  the record of the lab build this lab was made from. The version line logged
  during the session was not read for this record: MISSING.

## Acceptance items of #462

| Item | State |
|---|---|
| 1, offline tests | Done in part. Tests cover the codecs of all five calls. Decoding directory entry names is not written |
| 2, fetch by identifier | Done: two accepted runs, each from clean snapshots |
| 3, by name | Open |
| 4, longer files | Open. It also needs two agreeing readings of the recorded acknowledgements |
| 5, one-change runs | Open: none has run |
| 6, review record | Open. This file is an interim part of it |

## Runs

| Run, 2026-12-22 unless dated | Label | Result |
|---|---|---|
| Offline tests at `1e950123`, macOS | EXECUTED, by the controller | 98 of 98 pass, none skipped, with the test against the recordings |
| Offline tests at `1e950123`, Linux x86-64 | EXECUTED | 11 of 11 for the network guard. For the program, first 85 of 88: three tests lacked their output directory on that machine. With it, 88 of 88. The test against the recordings was not run there |
| Program on Linux with no server | EXECUTED | One request sent, then no answer and verdict "not clean", as designed. Four wrong set-ups were refused. No packets were seen in the last three |
| Session 1 | EXECUTED; the read is MISSING | Stopped at the checks on the lab's host. An older test simulated a slow answer of exactly its own time limit, and could wake early. The program did not run |
| Session 2 | EXECUTED; the read is MISSING | The isolation checks before the read passed. A set-up check of the file's identifier then stopped the proof. It did not log the answer it refused. The program did not run |
| Session 3, permission run and known-bad run | EXECUTED | Pass: the planted faults were caught |
| Session 3, isolation proof | EXECUTED | Isolation passed. The program ended `fetched` with the right size and digest. Not counted |
| Session 3, recorded run 1 | EXECUTED | `fetched`, right size and digest; accepted |
| Session 3, recorded run 2 | EXECUTED | `fetched`, right size and digest; accepted |
| By name, longer files, one-change runs | MISSING | Not run |

After session 2 the set-up check was changed to log its answers, and to
accept either the read-only or the writable copy of the volume. The owner
approved this change to the plan before session 3. So only the fetch itself is
sure to have read the read-only copy. In all three runs the
file server's process was the same before and after.

## How it was checked

For each recorded run the runner required the lab checks, the expected fetch
result and an unchanged server process. "Accepted" also needs a separate
checker to answer yes to every check for both, and it did. It compares each
recording with the program's log and the known file:

- two different runs, with every imported file matching its listed hash;
- every UDP packet recorded on the client's side is also recorded on the
  server's side. That side held three additional UDP packets per run, between
  a file server and the database server;
- all 17 other UDP packets per run are between the client and the file
  server, are DATA or ACK, and belong to a listed call;
- the client's connection has the identity this run drew. It holds three
  calls, each sent once with exactly the expected request, and each with a
  complete reply of the expected size;
- the server opened one connection of its own and asked the client to
  identify itself. The answer carried this run's identity;
- the 40 bytes in the reply, and the logged digest of the output file, equal
  those of the lab's generator.

The checker prints only yes, no, "not made" and counts. **No model read a
recording of these runs.** The recordings and logs stay private.

## What the runs say about the specifications

Every "supported" means: accepted by, or seen from, one server release, with
one client address and no loss reported. It does not mean that the server
requires it. "Program" marks what rests on the program's own checks, not on
the checker.

| Document, section | Statement | Result |
|---|---|---|
| rx.md 5.1, points 1 to 3 | 28-byte header; DATA and ACK types; the direction and last-packet flags | Supported by this run (flags checked by both) |
| rx.md 5.1, point 1 | Security index 0 for the null class | Supported by this run (program) |
| rx.md 5.6, point 1 | A random epoch and connection id, drawn for each connection | A randomly drawn identity was accepted in each run (program), with the epoch's top bit set. A new draw per connection was not exercised: each run opened one outgoing connection |
| rx.md 5.5, point 1; 5.6, point 1 | The client sends that top bit clear | Not exercised: the program set it, as the recorded client does |
| rx.md 5.6, points 3 and 4 | Ordinary outgoing calls on a channel numbered from 1, up by 1; send serials from 1 per connection, up by 1 per packet | Supported by this run as accepted, on one channel (serials: program). Nothing shows that the server checks serials |
| rx.md 5.6, point 6 | A reply matches on the whole epoch word | Supported by this run (checked by both), with the top bit set (program). A reply to a clear bit was not exercised |
| rx.md 5.7, point 9 | A complete reply is acknowledged at once, with code 8 if no ACK was asked for | The program sent code 8 at once, whether or not an ACK was asked for. Whether the rule was exercised is MISSING |
| rx.md 5.5, point 4 | The four trailer values IronAFS proposes for an ACK | Not exercised: the program sent the recorded client's values |
| rx.md 5.10, point 7 | A reachability test before a reply that exceeds an unverified peer's remaining send budget | Not exercised: the program answered without one |
| vl-fs-read.md 5.1.1, point 5 | The file service's port and service number | Supported by this run (service number: program). The VL service was not exercised |
| vl-fs-read.md 5.1.2 | Numbers 132 (`fs.fetch_status`) and 65537 (`fs.fetch_data64`) | Supported by this run; 132 for the first time on a plain file. The other numbers were not exercised |
| vl-fs-read.md 5.1.3, point 1 | A file identifier is a volume, a vnode and a uniquifier; width and order are MISSING there | Three 32-bit words, volume first, supported by this run. This file cannot show the order of the last two |
| vl-fs-read.md 5.1.3, point 2 | The status record carries the type and the length | Supported by this run for one file (program). The other fields were not read |
| vl-fs-read.md 5.1.1, point 4; 5.1.4, point 6 | A data reply is a length, the data, then the status and the rest | Supported in part: a zero word, a byte count, the data and 120 more bytes, in which the program checked the type and length. The length's width and any padding remain open |
| vl-fs-read.md 5.1.3, points 5 to 7; 5.4, point 11 | Volume entries, server identities and addresses | Not exercised |
| callbacks.md 5.1.2; 5.1.3, point 5 | The server calls 65538 (`cb.tell_me`); whether it has arguments is MISSING there | Supported by this run: the server made the call, with no arguments |
| callbacks.md 5.1.2; 5.5, point 1 | 213 (`cb.init_state3`), answered with an empty result | MISSING: the checker does not print whether the call came. If it came, its size was as expected and the answer empty |
| callbacks.md 5.5, point 3 | An empty address list in the answer | Not exercised: the program reported one address. That a count comes first is unconfirmed |
| callbacks.md 5.5, point 4 | One capability word of 0 | Not exercised: the program copied two last words whose meaning is unknown |
| directory-format.md, all | The directory layout and its checks | Not exercised |

These runs contradicted no statement. The program opened with call 65540,
which vl-fs-read.md does not use; whether it is needed was not exercised.

### Contradictions found earlier, not by these runs

Two separate model readings of the 2026-12-08 recordings of a stock client
agreed on these. The maintainer
[allowed models to read this lab's recordings](https://github.com/ironafs/ironafs/issues/51#issuecomment-7541074000);
ADR 0001 and the specifications' README still state the stricter rule. The
corrections belong to #56 (directory format) and #65 (VL and FS), which are
open.

| Document, section | The text | What the earlier reading found |
|---|---|---|
| directory-format.md 5.4, point 13 | A `..` that names its own directory is `SelfEntry`, for every directory until Q6 is settled | Contradicted: in all three directories read, each a volume root, `..` names the directory itself. Q6 foresaw this |
| vl-fs-read.md 5.4, point 11 | A site whose flags hold a bit the specification does not name is unusable | Contradicted in part: all seven sites carry a bit with no name there. The specification names no flag bit yet, so the rule as written would refuse every site |
| vl-fs-read.md 5.1.3, point 6 | The eight octet fields of an identity are signed, and sent sign-extended | Contradicted in part: the stock client sends them zero-extended. The servers send them sign-extended, as the text says |

## Reviews

B, M and m are blockers, majors and minors. "GLM" is `glm:glm-5.3`, high.
"Gemini" is `gemini:gemini-4-neon-high`, the security seat. "GPT" is
`codex:gpt-6.3-astra`, xhigh, through the codex CLI. GLM's round 1 reviews of
the program code and of the lab change are calibrated code reviews. Every
other verdict is uncalibrated on IronAFS. Quota headroom was not collected.

| Part and author | Round | Verdicts (B/M/m) |
|---|---|---|
| Program design, `claude-code:claude-mythos-5-2` | 1 | Gemini FAIL 0/4/1; GLM PASS 0/0/3 |
| | Fix 1 verified | Gemini FAIL 1/1/0; GLM PASS 0/0/0, with two notes |
| | Fix 2 verified | Gemini FAIL 0/1/0 |
| | Fix 3 verified | Gemini PASS 0/0/0 |
| Program code, `claude-code:claude-opus-5-6` | 1, at `544449a7` | Gemini PASS 0/0/3; GLM PASS 0/0/5 |
| First lab plan, `claude-code:claude-opus-5-6` | 1 | GPT FAIL 1/10/5; GLM PASS 0/0/2 |
| | Fixes 1, 2 and 3 verified | GPT FAIL 2/8/2, then 1/3/2, then 0/2/2. Replaced by a simpler plan |
| Simpler lab plan, `claude-code:claude-opus-5-6` | 1 | GPT FAIL 0/5/6; GLM PASS 0/0/1 |
| | Fix 1 verified | GPT FAIL 0/1/8; GLM PASS 0/0/1 |
| | Fix 2 verified | GPT FAIL 0/1/4; GLM PASS 0/0/0 |
| | Fix 3 verified | GPT PASS 0/0/1 |
| Lab change, runner and checker, `claude-code:claude-opus-5-6` | 1 | Gemini FAIL 0/3/3; GLM FAIL 1/0/4 |
| | Fix 1 verified | Gemini PASS 0/0/0; GLM PASS 0/0/1 |
| | Fix 2, after session 2 | Gemini PASS 0/0/0; GLM FAIL 0/1/2, the major refuted |
| This record, `claude-code:claude-opus-5-6` | 1 | GPT FAIL 0/8/15 |
| | Fix 1 verified | GPT PASS 0/0/3; GLM, first read, PASS 0/0/3 |

- **Third fix rounds.** The controller asked for each and recommended it.
  Program design, 2026-12-21: the owner answered "yes to both", which covered
  this round. First lab plan, 2026-12-22: "462: third round as recommended".
  Simpler plan, 2026-12-22: "462: one more round as proposed".
- **This record.** Its remaining minors were fixed, but for one of GPT's that
  did not hold: #462 itself asks for two agreeing readings. The final record
  adds each finding's origin and kind, and the convergence notes.
- **The code review** covered `544449a7`. No seat read the final commit,
  `1e950123`, which its author made to fix the minors and one wrong row of the
  program's evidence table. The offline tests above ran on it.
- **The blocker on the lab change:** the checker would have refused a good
  session because of the database packets. The owner approved the new rule.
- **The refuted major** said that the writable volume's identifier in the
  set-up check had no evidence. The volume tool's manual page gives the rule
  for such identifiers, and an earlier lab log shows both in that order. A
  separate GPT session agreed that the finding does not hold.
- **Void runs, not counted:** three GLM verifications refused by the
  provider's rate limit, one for the first lab plan and two for the lab
  change. The lab change's was repeated. GLM read only version 1 of the
  first lab plan.

## Limits

- One small file, one server release, one client address, a freshly reset
  server each time, the null security class. Loss, several-packet replies,
  the VL service, directories and authentication are not shown. A server
  hang after its last reply could go unnoticed.
- The program copies some of the recorded client's values without knowing
  their meaning. Acceptance does not explain them.
- In the offline test against the recordings, the expected site flags come
  from a reading of those recordings, so that check is partly circular.
- This does not settle rx.md Q1, #235 or #236. The lab is not the test cell,
  and no sender is qualified here. The `ironafs-rx` crate still waits on Q1.
- No "Revisit if" condition of ADR 0006 was seen to be met. The one-change
  runs that could test the epoch bit have not run.

Written by claude-code:claude-opus-5-6 for the maintainer.
