<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The common rules of a one-thread mount (#476, #541, parts of #496 and #66)

This record covers a Class S change to specifications only. It gives the rules for a mount that runs on one thread and also answers a file server's calls while no request of its own runs. No such code exists yet. The change gives today's lab mount no new permission: it stays silent between requests until ADR 0015 is amended.

The rounds reviewed `4bdea95fcf4323fc4d061e75401d7fce0554122a..b1907368648e2397bcd4744083203a7c91ab32d3`. That was joined with `main` as `c29e8ec576c6c4f40b52a10f8b709b93c3be640e`, with no change to these pages, and five wordings followed in `19b0e5aae0f36e1ba9d2aa9124c6c3c401a4183c`: nine files under `docs/specs`, 535 lines added and 329 removed, before one last sentence (L1). The main places are [callbacks.md, "The single-threaded mount"](../specs/callbacks.md#the-single-threaded-mount), and [seams-and-scheduling.md, 5.4, point 4](../specs/seams-and-scheduling.md#54-the-rpc-interface), which holds the whole turn as one loop.

**INSPECTED.** The commits, the author's briefs and reports, the review briefs, the reviewers' answers, the run headers, and the final text for each finding. **EXECUTED.** On 2026-12-29, on the maintainer's machine, copies of the author's last model and of the second seat's last model were run again, with the results given under "What the models show". **NOT EXECUTED for this record.** `check-length`, `check-seams` and `git diff --check`: the author's reports give exit 0 for each batch, with the written-source census of `check-seams` incomplete. **NOT INSPECTED.** Any behaviour at run time: there is no code.

## Seats

| Seat | Served model and effort | Route |
|---|---|---|
| Author of the first text and of fix rounds 1 to 4 | `codex:gpt-6.2-sol`, xhigh | codex CLI, one session resumed |
| Author of fix rounds 5 and 6 | `codex:gpt-6.3-astra`, xhigh | codex CLI, a new session, resumed once |
| First seat: design, contract and security review, then each verification | `gemini:gemini-4-neon-high` | Antigravity CLI, reading a clean clone, a new conversation for each round |
| Second seat | `claude-code:claude-opus-5-6`, the lane's default effort | Claude Code, read-only; a fresh session in round 1, kept for all seven rounds. The served model is the seat's own statement |

**What the controller's family wrote.** The controller, also `claude-code:claude-opus-5-6`, decided how each finding was repaired and proposed the first form of the loop. The branch commits credit it beside GPT. GPT wrote most of the text.

**The second seat is not an outside review.** It shares the controller's family, so it is not credited in `AI-Reviewed-by:`. [Workflow §2](../workflow.md#2-roles-and-lanes) lists the reviews in which such a seat may be the second of two. A design review before code is not among them, and it needs one independent family. So Gemini alone fills the required design and security seats, and the second seat is an extra read. The only independent families left were GLM, whose quota was scarce until 2026-12-31, and DeepSeek. The review material shows no run of either.

**Gemini's authorship.** An earlier draft held a few sentences in Gemini's words, and the merge commit `dae8259a` therefore names it. Those in the specification of kept listings left with that file. The one in callbacks.md, on what publication counts, was removed in `dae8259a`. No sentence of Gemini's was found in what this change adds. Its proposed repairs were written in by GPT.

**Calibration.** `gemini-4-neon-high` is calibrated for a design review with repository access, so its design verdict of round 1 carries no label. Its security verdicts and all fix verifications are **uncalibrated on IronAFS**. So is every verdict of `claude-opus-5-6`. Quota headroom was not recorded.

## Where the text came from

The text began on 2026-12-28 in two drafts by `gpt-6.2-sol`, reviewed by the same two reviewing models. Counts are blockers/majors/minors.

| Text | Revision | Gemini | Claude |
|---|---|---|---|
| Rules that contradicted each other (#476, #541, #496) | `278fcfae` | FAIL 1/7/3 | FAIL 0/4/7, SECURITY FAIL |
| Answering a server while idle (#66) | `80cd9e60` | FAIL 4/5/0 | FAIL 1/4/6, SECURITY FAIL |
| Both, repaired and joined | `827de761` | FAIL 2/3/3 | FAIL 1/2/5, SECURITY FAIL |

The repairs `0523ddff` and `24ee8a17` had no review of their own before the join. After the join the text was split. The findings that did not converge were about a threaded daemon: when it holds input, pauses reading and confirms a loss. That mechanism left the change. Its required properties are listed in [rx.md, Q28](../specs/rx.md#13-open-questions). What stayed, in `bd1dffb8`, was one run-wide count for a mount on one thread.

That text was next joined to a draft for kept listings and reviewed with it in six rounds. Both models passed the joined text at `21c8011c`, and again at `e981ad9d` with one minor each. The wording for those two minors, `eededf16`, was not reread.

**Carried over** into `dae8259a`: the run-wide count and its events, the idle reply, the location and incarnation rules, fence records without a node, and the listing's own cookies and rights. **Left out:** the kept listings, their specification and their proposed ADR. New text came in for expiry, closing, a failed clock sample and replies while idle. The findings of the earlier texts are not repeated below. The rounds here count from this split.

## Verdicts

"Text" is the revision each round judged. Every brief from round 3 on also asked for a verdict on the whole change from the base.

| Round | Text | Gemini 4 Neon | Security | Claude Opus 5.6 | Security |
|---|---|---|---|---|---|
| 1, first review | `dae8259a` | FAIL 0/9/2 | FAIL | FAIL 0/1/6 | FAIL |
| 2, after fix round 1 | `69dcc69f` | FAIL 0/5/3 | PASS | PASS 0/0/5 | PASS |
| 3, after fix round 2 | `4afc207d` | FAIL 0/2/1 | FAIL | PASS 0/0/5 | PASS |
| 4, after fix round 3 | `e6ba2c96` | FAIL 0/2/1 | FAIL | PASS 0/0/3 | PASS |
| 5, after fix round 4 | `b346aee3` | FAIL 0/1/1 | PASS | PASS 0/0/2 | PASS |
| 6, after fix round 5, the rewrite | `c18469d3` | PASS 0/0/1 | PASS | FAIL 0/1/0 | PASS |
| 7, after fix round 6 | `b1907368` | PASS 0/0/2 | PASS | PASS 0/0/0 | PASS |
| Whole-change read, a fresh session | `c29e8ec5` | PASS 0/0/3 | PASS | none | none |
| Check of the five wordings | `19b0e5aa` | PASS 0/0/1 | PASS | none | none |

In rounds 1 to 7 Gemini raised 30 findings and Claude 23. The whole-change read added three, and the check after it one. Several are the same defect seen by both. Every finding was accepted; none was refuted.

## Findings

"N" is Gemini's finding and "C" Claude's, with the round and the number in the reviewer's own order. Each was fixed in the fix round that follows, unless the line says otherwise. "Fix 1" is fix round 1.

**Round 1.** All are `origin: pre-existing`.
- **N1.1, major; C1.2, minor** · `kind: missing mechanism` · A receive error raised no count and "loss report" had no meaning. Every receive error but `WouldBlock` and `Interrupted` now counts. A full buffer without a report is named as loss that cannot be seen.
- **N1.2, major** · `kind: consistency between parts` · A second owner after a rebind inherited nothing, against the limits for the whole run. There is now one endpoint a run, and a needed rebind ends it.
- **N1.3, major** · `kind: consistency between parts` · The reply deadline had two clocks, and the guard could use an old sample. One full sample now serves every check.
- **N1.4, major; C1.3, minor** · `kind: consistency between parts` · Two rules for a failed clock or a used-up count. For this owner the process now ends without a reply.
- **N1.5, major** · `kind: contract` · Temporary fence records had no cap or key, and could be evicted while needed. They are now ordinary records that a call holds.
- **N1.6, major** · `kind: consistency between parts` · A shortened passage lost two simulator rules. Both are back.
- **N1.7, major; C1.1, major** · `kind: correctness` · A gap in reading was counted once a turn, or not at all across two turns, so an old answer could be delivered. One rule now dates each gap from the last receive that found the socket empty. C1.1's own proposed repair was not used, because this rule covers both orders. N1.7 also named loose ticket wording and two test cases that could not run; both were corrected.
- **N1.8 and N1.9, major; C1.4, minor** · `kind: contract` · Two proposed wordings for ADR 0015. Reworded, then moved out (see below).
- **N1.10, minor** · `kind: contract` · Unclear when the completion ACK is suppressed. Now stated.
- **N1.11, minor** · `kind: consistency between parts` · A summary still described a keepalive without a credential context. Corrected.
- **C1.5, C1.6, C1.7, minor** · `kind: consistency between parts` · The cost of a forged source, the pause generation, and when a request's charge is released. Corrected.

**Round 2.**
- **N2.1, major** · `origin: introduced by fix round 1` · `kind: consistency between parts` · The startup repeat both kept and rebuilt its location tickets. It keeps them and discards only the crossed file server ticket.
- **N2.3, major; C2.2, minor** · `origin: introduced by fix round 1` · `kind: contract` · Open: from which sample freshness counts, what happens to a refused send, and that a busy socket blocks every read. Fix 2 let such a send wait; fix 3 removed that.
- **N2.4, major** · `origin: pre-existing` · `kind: correctness` · A planted fault in A33 that no case caught. A case with a retired connection was added.
- **N2.5, major; C2.1, minor** · `origin: introduced by fix round 1` · `kind: consistency between parts` · Cases F19 and F36 still expected the old outcome. The new outcome is stated for this owner. For today's silent mount a receive error is not counted; that part is pre-existing, and is now written down as an allowance for the isolated lab only.
- **N2.2, major; N2.6, C2.3 and C2.4, minor** · `origin: introduced by fix round 1` · `kind: contract` · ADR 0015 wordings. Moved out.
- **N2.7, minor** · `origin: introduced by fix round 1` · `kind: correctness` · The case "Change" no longer said what must happen. Restored, with a second planted fault.
- **N2.8, minor** · `origin: introduced by fix round 1`, in part pre-existing · `kind: contract` · A needed rebind had no stated end, and a rule named storage that this path lacks. Corrected.
- **C2.5, minor** · `origin: introduced by fix round 1` · `kind: other` · A row lost its test names. It now says that they follow with the code of Rx Q28.

**Round 3.**
- **N3.1, major; C3.2, minor** · `origin: introduced by fix round 2` · `kind: correctness` · A send that waits for freshness did not fit the rule for prepared sends. It could go out twice, late or on an old proof, and it was unclear which sends need freshness. Waiting was removed: a failed check refuses the send. One sentence now says what is checked.
- **N3.2, major; C3.4 and C3.5, minor** · `origin: introduced by fix round 2` · `kind: contract` · ADR 0015 wordings. Moved out.
- **N3.3, minor** · `origin: pre-existing` · `kind: consistency between parts` · [first-read-only-mount.md, 5.11, point 6](../specs/first-read-only-mount.md#511-where-it-may-run) forbids the state that idle service keeps. Unchanged here, since the lab mount may not answer while idle. It goes with the ADR 0015 amendment. Gemini agreed in round 4.
- **C3.1, minor** · `origin: introduced by fix round 2` · `kind: correctness` · A planted fault passed its own case. The case now holds the thread between the sample and the receive.
- **C3.3, minor** · `origin: introduced by fix round 2` · `kind: contract` · The exit without a reply could be read for today's mount. Its scope is stated again.

**Round 4.**
- **N4.1, major; C4.1 and C4.3, minor** · `origin: introduced by fix round 3` · `kind: consistency between parts` · A turn that drains first held back all sends, but the machine refuses more reads until its ACKs have left. A live call could stall. ACKs and retransmissions now go out between batches. It is also said what a used-up budget means.
- **N4.2, major** · `origin: introduced by fix round 1`, and missed by both seats in rounds 2 and 3 · `kind: correctness` · After the boot clock went back, an old empty receive still looked fresh. A rise in boot doubt now clears it.
- **N4.3, minor** · `origin: introduced by fix round 3` · `kind: contract` · It was unclear if a later try after `WouldBlock` is still a first hand-off. It is, with every check made again.
- **C4.2, minor** · `origin: introduced by fix round 3` · `kind: contract` · The refusal had no cause. `NotSent(SocketGap)` was added.

**Round 5.** All are `origin: introduced by fix round 4`.
- **N5.1, major; C5.1, minor** · `kind: consistency between parts` · A turn could start with the read gate closed, and did not run expiry or send queued ACKs before its first read. Both now come first in the loop.
- **N5.2, minor** · `kind: consistency between parts` · `NotSent(SocketGap)` was missing in one error table and one case. Added.
- **C5.2, minor** · `kind: contract` · The startup repeat had no answer for that cause. Startup is refused with `Stale`.

**Round 6.** Both are `origin: introduced by fix round 5`.
- **C6.1, major** · `kind: correctness` · While a planned first send waited for its retry, the idle owner did not read. It made its own gap and then refused the retry every time. Only the sponsored path now stops there, and the case "Blocked first send" was added.
- **N6.1, minor** · `kind: contract` · "Handled a reply" had two readings. It now says "sent or refused".

**Round 7.** Claude: none.
- **N7.1, minor** · `origin: introduced by fix round 6` · `kind: contract` · After a reply's socket attempt failed, "sent or refused a reply" had two readings. It now says "attempted or refused".
- **N7.2, minor** · `origin: introduced by fix round 5` · `kind: contract` · A retry timer that has fired but is not yet drawn could be read as still due, and a loop built that way would spin. Such a timer is now a due hand-off, and a batch ends only on a timer that step 1 has not run.

**Whole-change read.**
- **W1, minor** · `origin: pre-existing` · `kind: consistency between parts` · A sentence in keepalive-and-server-time.md, 5.1.2, still said that a keepalive belongs to no credential context. It now points to the rule.
- **W2, minor** · `origin: introduced by fix round 1` · `kind: other` · Case C25 had lost its check that an evicted copy refuses adoption. It is back, beside the newer check.
- **W3, minor** · `origin: introduced by fix round 5` · `kind: contract` · "At open" did not say of what. It now says "when the endpoint opens".

These five were repaired in the reviewer's words by `claude-code:claude-opus-5-6`.

**Check of the five wordings.**
- **L1, minor** · `origin: pre-existing` · `kind: consistency between parts` · A table row in keepalive-and-server-time.md, section 8, still said that a keepalive carries no credential. It now points to the same rule. This one sentence was not reread by the reviewer.

**The ADR 0015 wordings.** The author's reports proposed two changes to ADR 0015. They were split off before fix round 3 and are not part of this change. `claude-code:claude-mythos-5-2` reviewed them for that separate change. The findings above on those wordings stay open until it is reviewed and the owner has decided.

## Convergence, fix rounds and permission

- **Gemini,** majors by round: 9, 5, 2, 2, 1, 0, 0. Without those on the ADR wordings: 7, 4, 1, 2, 1, 0, 0. **Claude:** 1, 0, 0, 0, 0, 1, 0. There was no blocker.
- **Where they came from.** In rounds 4 to 7, every finding came from an earlier fix. The kind narrowed from missing rules and contradictions between pages to one thing: the order of steps inside a turn.
- **Why the author changed.** Four repairs by `gpt-6.2-sol` each fixed the reported order of events, and each opened the next gap. So patching stopped after round 5. `gpt-6.3-astra` wrote the order again as one loop in one place, and the other pages point to it. That text shrank by 8 lines. The rewrite opened one gap too, C6.1, which one clause closed.
- **Open correctness or contract findings** in the reviewed content after the last check: none.

This change had six fix rounds, and one more edit for the last six wordings. The rewrite was a new form of the same rules, and this record does not start a new count for it. [Workflow §3, step 7](../workflow.md#3-how-a-change-runs) asks for the owner's permission for each change alone past two fix rounds. The maintainer's session relied on what the owner wrote on 2026-12-24: "if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else". This is a standing permission. It names no change and was not given for this one. The review material holds no separate request, and no convergence note written before the later fix rounds.

**What the seats missed.** Claude passed the text in rounds 2 to 5 while Gemini found majors. In round 5 it wrote that its pass of round 4 was wrong: its model had no ACK queue, no read gate and no clock that goes back. In round 6 it found the major that Gemini passed. Neither seat alone would have been enough.

## What the models show

Both models are small programs written from the text. They are kept by the maintainer and are not part of the change.

- **The author's model** passes 18,522 ordered cases and 191 scenarios on the final loop. It fails, as it should, on the turn of `e6ba2c96` and of `b346aee3`, and on 14 planted faults. In round 6 it had taken the defect C6.1 for the expected result. It was corrected with the text.
- **The second seat's model** was first written before that seat read the author's. On the final text its search over blocked first sends covers 55,986 orders for the idle owner and 9,330 for the sponsored one. It finds no send that is late, doubled or on old evidence. With the old step 4 it shows C6.1.
- **What they do not show.** They check one reading of the text, not code. They use no real socket, clock or thread. The second model uses batches of 2 and a budget of 6 for 64 and 1,024. Several connections, reply quotas, closing and full settlement are outside both. How often a machine stalls for one second, or a send returns `WouldBlock`, was not measured.
- **Reading gaps.** The second seat never read rx.md 5.7, points 1 to 6, or all test sections of rx.md and seams-and-scheduling.md.

## What stays open

- **ADR 0015** must be amended before the lab mount may answer while idle, and for the evidence on loss without keepalives. That is a change of its own.
- **Loss that nothing reports.** A break lost before Rx, or a stall under one second, can let the read in progress return an old answer up to its deadline. The text says so. [Rx Q28](../specs/rx.md#13-open-questions) names the evidence still owed.
- **The daemon's** loss and overload rules, also under Rx Q28. This part of #476 stays open.
- **Strangers' packets.** Any stranger's packet that might be a break can make a read fail ([callbacks.md, Q12](../specs/callbacks.md#13-open-questions); #631).
- **#496:** its general rules for submission and a changed network. **#66:** the service itself, its code and its evidence.

## Whole-change read

[Workflow §3, step 8](../workflow.md#3-how-a-change-runs) asks for it after more than two fix rounds and after a join with `main`. `gemini:gemini-4-neon-high` did it in a fresh session. Target base `569afcbd0d132c064dcfb22602f4a2528f19b86e`, head `c29e8ec576c6c4f40b52a10f8b709b93c3be640e`, candidate squash tree `b9ba7f60b1d49bf89742becfe284b242c0891f72`. It read the whole difference, ADR 0016, parts of ADR 0015 and of the changed pages, and the owner's code in `ironafs-client` with parts of `ironafs-rx`. **Verdict: PASS 0/0/3, SECURITY PASS**, the security part uncalibrated on IronAFS. It carries forward to the candidate with this record because only the six wordings above and this file differ. The same model checked five of them.

The change adds or changes no Rust definition, so it needs no consistency verdicts.

Written by claude-code:claude-opus-5-6 for the maintainer.
