<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Second lab session of the first-read prototype: findings of the reviews (#462)

This file lists every finding of the reviews in the
[record of the second session](2026-12-23-462-second-read.md#reviews), with
its origin, kind and disposition, and the convergence notes.
For the record itself and this file it covers review rounds 1 to 9. The check
of the last fix round stands only in the record's Reviews table.

## How to read the tables

- **Id:** the review round, then a number. Round 1 is the first review; review
  round N+1 verifies fix round N. The record is the exception from its round 6
  on: round 6 is a fresh read of the whole change, and from then on review
  round N+2 verifies fix round N.
- **Seat and severity:** B, M and m are blocker, major and minor. A finding
  that two seats raised is one row, with both severities in the seats' order.
- **Origin:** "pre-existing", or "fix N" for one that fix round N introduced.
  Findings of a first review are pre-existing, since no fix came before them.
  "After round 5" marks a change that belonged to no fix round.
- **Kind:** correctness, contract, consistency (between parts), missing
  mechanism, or other.
- **Disposition:** "round N" is a fix round.
- **Case numbers** are those of the table of open cases in the record.
- **An asterisk** marks a cell that the seat did not state and that was judged
  afterwards from the reports, the fix briefs and the compared versions. No
  seat named a kind, so every kind has one.
- **MISSING:** the texts do not settle it.
- "Changed read" is the read from the second file server with the epoch's top
  bit clear. "By name" is the read from the first file server.

## Program changes

| Id | Seat | Severity | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|---|
| 1.1 | Gemini | m | Traffic from the volume server could hold off the call and run deadlines | pre-existing | correctness* | Fixed in round 1 |
| 1.2 | Gemini | m | An early short or type-13 packet from the file server marked the run as stale | pre-existing | contract* | Fixed in round 1 |
| 1.3 | Gemini | m | With the ping-first change, a second server call replaced the held identification call, which was then never answered | pre-existing | correctness* | Fixed in round 1 |
| 1.4 | Gemini | m | Tests held file names and identifiers from the lab | pre-existing | other* | Fixed in round 1 |
| 1.5 | Gemini | m | The bit-flip test of the directory page accepted a changed byte that the reader uses | pre-existing | correctness* | Fixed in round 1 |
| 1.6 | GLM | m | A first reply packet that came after the last one drew no code-1 acknowledgement | pre-existing | contract* | Fixed in round 1 |
| 1.7 | GLM | m | The evidence table did not say where two fields of the ping come from | pre-existing | other* | Fixed in round 1 |
| 1.8 | GLM | m | With server answers switched off, a foreign identity probe was logged for the wrong reason | pre-existing | correctness* | Fixed in round 1 |
| 2.1 | Gemini | m | An early oversize packet from the file server no longer made the run not clean | fix 1 | correctness* | Fixed at `8baa978d`; no seat reviewed that change by itself |

## Lab plan

| Id | Seat | Severity | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|---|
| 1.1 | Astra | M | Both reads shared one exit code, so a failed first read spoiled a good second one | pre-existing | correctness* | Fixed in round 1 |
| 1.2 | Astra | M | A hung file server looks like a silent one, and the session would go on | pre-existing | contract* | Fixed in round 1: a stop rule for by name, and the risk put to the maintainer |
| 1.3 | Astra | M | The learned address could be any host of the two lab networks | pre-existing | contract* | Fixed in round 1: narrower ranges, and the claim withdrawn |
| 1.4 | Astra | M | The checker's rules could not judge a refused or silent read, and an empty set could pass | pre-existing | correctness* | Fixed in round 1; the new rules were corrected in rounds 2 and 3 |
| 1.5 | Astra | M | By name did not tie the file's identifier to the recorded directory, nor keep the packets' order | pre-existing | correctness* | Fixed in round 1 |
| 1.6 | Astra | m | A code-1 acknowledgement was demanded even if the packet did not ask for one, and the sign extension of identity octets was not allowed for | pre-existing | correctness* | Fixed in round 1 |
| 1.7 | Astra | m | The server check compared values that change by themselves, and the script could not see why the program refused | pre-existing | correctness* | Fixed in round 1 |
| 1.8 | GLM | m | Five variations were said to remain; there are six | pre-existing | other* | Fixed in round 1 |
| 1.9 | GLM | m | A comparison that rests on observed numbering could stop a good run | pre-existing | correctness* | Fixed in round 1: it only reports |
| 1.10 | GLM | m | The new process check on the database server was untested | pre-existing | correctness* | Fixed in round 1: check removed, and its absence stated |
| 1.11 | GLM | m | The number of remaining runs was unclear | pre-existing | other* | Fixed in round 1 |
| 1.12 | GLM | m | The plan rested on an amendment whose copy in the review said "not approved" | pre-existing | other* | Answered in round 1 by a citation; raised again as 2.5 |
| 2.1 | Astra, GLM | M, m | The result words overlapped and had no order, so an unrelated packet could decide a try | fix 1* | contract* | Fixed in rounds 2 and 3 |
| 2.2 | Astra | M | Evidence of a session that stopped early did not reach the checker | fix 1* | consistency* | Fixed in round 2 |
| 2.3 | Astra | M | A read could be accepted without the program's own success | fix 1 | contract* | Fixed in round 2 |
| 2.4 | Astra | m | One bit-changed reply excused a read that also had other signs of stale state | fix 1* | correctness* | Fixed in round 2 |
| 2.5 | Astra, GLM | m, M | The approval of the amendment was not among the files given to the reviewers | pre-existing* | other* | Closed: the approval record was supplied, and both seats then found it resolved |
| 2.6 | Astra, GLM | m, m | The maintainer's page left out stop reasons and what exactly is approved | in part fix 1*, in part pre-existing* | consistency* | Fixed in round 2 |
| 3.1 | Astra | B | A packet that carries the wrong side's flag could count as a refusal | fix 2* | correctness* | Fixed in round 3 |
| 3.2 | Astra | B | The session could succeed after a server process had failed | fix 2* | consistency* | Fixed in rounds 3 and 4 |
| 3.3 | Astra | B | A refused or silent try did not need the exact requests | MISSING | contract* | Fixed in round 3 |
| 3.4 | Astra | M | The exception for the client's "port closed" replies excused every unexpected frame | fix 2* | correctness* | Fixed in round 3 |
| 3.5 | Astra | m | Several rows of the case table were imprecise | fix 2* | consistency* | Fixed in rounds 3 and 4 |
| 3.6 | Astra | m | The maintainer's page did not say that some stops come before the extra diagnostic run, or that late traffic can spoil by name | in part fix 1*, in part pre-existing* | consistency* | Fixed in rounds 3 and 4 |
| 3.7 | GLM | m | The page did not name the server check added on the first file server | fix 1* | consistency* | Fixed in round 3 |
| 4.1 | Astra | B | The stale-state exemption also covered by name | fix 3* | correctness* | Fixed in round 4 |
| 4.2 | Astra | m | Two rows of the case table predicted a stop that the script could not see | fix 3* | consistency* | Fixed in round 4 |
| 4.3 | Astra | m | Two new sentences on the maintainer's page were wrong | fix 3 | other* | Fixed in round 4 |

Review round 5 found nothing.

## Lab change, session script and checker

From 2.1 on, every row concerns the checker, except 2.3.

| Id | Seat | Severity | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|---|
| 1.1 | Gemini (session script) | M | An error line in other letter case, outside a read, stopped a good session | pre-existing | correctness* | Fixed in round 1 |
| 1.2 | Gemini (session script) | m | After an interruption, the count of running machines did not warn that the remote job may still run | pre-existing | correctness* | Closed without a change: the script already says that nothing was checked and points to recovery |
| 1.3 | Gemini (checker) | B | A malformed line about the drawn connection was no hard stop | pre-existing | correctness* | Fixed in round 1 |
| 1.4 | Gemini (checker) | M | The rule for the code-1 acknowledgement could refuse a good read after a resend | pre-existing | correctness* | The controller's rejection did not hold (Astra); fixed in round 1, which opened 2.7 |
| 1.5 | Gemini (checker) | M | A resend that differs only in the flag asking for an acknowledgement spoiled a good read | pre-existing | correctness* | The controller's rejection of one part did not hold (Astra); fixed in round 1 |
| 1.6 | Gemini (checker) | M | The data request could come before the whole directory | pre-existing | contract* | Fixed in round 1 |
| 1.7 | Gemini (checker) | M | Large crafted recordings made three loops very slow | pre-existing | correctness* | Fixed in round 1 by a limit, which opened 2.5 |
| 1.8 | Gemini (checker) | M | A log that could not be read counted as a harmless missing line | pre-existing | correctness* | Fixed in round 1, which opened 2.4 |
| 1.9 | Gemini (checker) | M | Only the first packet of a volume request had to be sent once | pre-existing | contract* | Fixed in round 1 |
| 1.10 | Gemini (checker) | M | Conflicting data for one packet of the live call was ignored | pre-existing | contract* | Fixed in round 1 |
| 1.11 | Gemini (checker) | m | The list of runs was read without a check of its type and size | pre-existing | correctness* | Closed without a change: our own script writes it |
| 1.12 | Gemini (checker) | m | Files could change between their check and their use | pre-existing | correctness* | Closed without a change: it needs a file on the maintainer's own machine to change while the checker runs |
| 1.13 | Gemini (checker) | m | "Refused" was accepted when only data with the bit set had come | pre-existing | consistency* | Fixed in round 1; an abort had the same gap (2.8) |
| 1.14 | Gemini (checker) | m | "Change shown" could rest on a packet that was not the opening request | pre-existing | correctness* | Fixed in rounds 1 and 2 |
| 1.15 | Gemini (checker) | m | A "port closed" frame with a short quote ended in an error, and a fragmented one could pass | pre-existing | correctness* | Closed without a change. The reason given, that the outcome is "unclear", the cautious one, covers only the short quote; the fragmented frame stays open with the frozen checker |
| 1.16 | Gemini (checker) | m | Error lines outside a read were ignored | pre-existing | contract* | Closed without a change: they belong to other programs |
| 1.17 | Gemini (checker) | m | About 20 lines were not needed | pre-existing | other* | Fixed in round 1 |
| 1.18 | GLM | m | The row for the file's identifier repeats another row | pre-existing | other* | Closed without a change: the plan names the row |
| 1.19 | GLM | m | Two functions held the same error handling | pre-existing | other* | Fixed in round 1 |
| 2.1 | Sol | B | A by-name read that did not fetch the file in the last run was no hard stop | pre-existing* | contract* | Does not hold, by Gemini's ruling |
| 2.2 | Sol | B | An error line in other letter case inside a read was not seen | pre-existing* | consistency* | Fixed in round 2 |
| 2.3 | Sol | M | The optional report on the copied file could use up the start-up time | pre-existing* | correctness* | Does not hold, by Gemini's ruling |
| 2.4 | Sol, Gemini | M, M | A log was opened although the check of the files had failed | fix 1 | contract* | Fixed in round 2 |
| 2.5 | Sol | M | The new limit also counted harmless frames | fix 1* | correctness* | Minor by Gemini's ruling; fixed in round 2 |
| 2.6 | Sol | M | The order check missed a split address reply and a server call that came too early | pre-existing* | contract* | Fixed in part in round 2: complete split replies and the first server call. The completeness of an address reply stayed open (3.4) |
| 2.7 | Sol, Gemini | M, M | An acknowledgement was demanded when only a late resend had asked for one | fix 1* | correctness* | Fixed in round 2, which opened 3.1 |
| 2.8 | Sol | M | "Refused" was accepted when the only abort had the bit set | pre-existing* | consistency* | Major by Gemini's ruling; fixed in round 2 |
| 2.9 | Sol | M | A malformed by-name line erased the good result of the changed read | pre-existing* | contract* | Minor by Gemini's ruling; fixed in round 2, with a gap (3.6) |
| 2.10 | Sol | m | "Change shown" did not check the opening request's service, nor its own match across the hop | pre-existing* | correctness* | Fixed in rounds 2 and 3 |
| 3.1 | Sol, Gemini | B, m | A late copy that did not ask excused a missing acknowledgement | fix 2 | correctness* | Fixed in round 3, with gaps (4.4, 4.8) |
| 3.2 | Sol | B | Lines in other letter case stopped the script but not the checker | pre-existing | consistency* | Fixed in round 3, with a gap (4.1) |
| 3.3 | Sol | B | A reply before its request, or by name before the changed read, was accepted | pre-existing | correctness* | Fixed in round 3, with gaps (4.2, 4.3) |
| 3.4 | Sol, Gemini | m, m | An incomplete address reply still gave "order: yes" | pre-existing (Sol); fix 2 (Gemini) | correctness* | Fixed in round 3 |
| 3.5 | Sol | m | "Change shown" said no when another packet was missing across the hop | pre-existing | correctness* | Fixed in round 3 |
| 3.6 | Sol | m | A by-name line holding the word "changed" erased the changed read | pre-existing | correctness* | Fixed in round 3, with a gap (4.6) |
| 3.7 | Gemini | m | A second code-1 acknowledgement would refuse a good read | pre-existing | correctness* | Closed without a change: the program never sends one, as Astra found in round 1 |
| 4.1 | Sol, Gemini | B, m | A carriage return inside a line hid it from the script but not from the checker | fix 3 | consistency* | Fixed in round 4, with a gap (5.4) |
| 4.2 | Sol, Gemini | B, m | By name could start before the changed read had ended | pre-existing (Sol); fix 3 (Gemini) | correctness* | Fixed in round 4 |
| 4.3 | Sol | B | A ping answer before its call's request was accepted | pre-existing | correctness* | Fixed in round 4 |
| 4.4 | Sol | B | With no acknowledgement of the directory at all, the check still said yes | pre-existing | correctness* | Fixed in round 4 |
| 4.5 | Sol, Gemini | B, m | The last-packet flag on an earlier part of a reply was accepted | pre-existing | correctness* | Fixed in round 4 |
| 4.6 | Sol | m | A word that only starts with "changed" erased the changed read | fix 3 | correctness* | Fixed in round 4, with a gap (5.6) |
| 4.7 | Gemini | M | A counted sign of stale state beside "stale state: false" was no contradiction | pre-existing | consistency* | Fixed in round 4, except for the one sign that can rightly stand beside it |
| 4.8 | Gemini | m | A second acknowledgement of the directory moved the cut-off for a late copy | fix 3 | correctness* | Fixed in round 4 |
| 4.9 | Gemini | m | A malformed count line was no longer selected, so it was no hard stop | fix 3 | correctness* | Fixed in round 4 |
| 5.1 | Sol, Gemini | B, m | The acknowledgement of a whole reply was accepted before that reply, or with wrong packet numbers | pre-existing | correctness* | Open with the frozen checker; gap script, case 1 |
| 5.2 | Sol | B | A wrong length in the directory reply, or a flag that the program refuses, was accepted | pre-existing | correctness* | Open with the frozen checker; gap script, cases 2 and 3 |
| 5.3 | Sol | B | The log could claim a bit-changed reply that no recorded packet shows | pre-existing | consistency* | Open with the frozen checker; gap script, case 4 |
| 5.4 | Sol | M | A line with an inner carriage return that the script skips is a hard stop of the checker | fix 4 | consistency* | Open with the frozen checker; gap script, case 6 |
| 5.5 | Sol | M | Two by-name connections that drew the same numbers are refused, though that can happen | pre-existing | correctness* | Open with the frozen checker; gap script, case 8 |
| 5.6 | Sol | m | A mark such as "changed-extra" still erases the changed read | pre-existing | correctness* | Open with the frozen checker; gap script, case 7 |
| 5.7 | Gemini | M | A late packet that crossed the client's last one, and was quoted in a "port closed" frame on the server side, can make a good try "unclear" | pre-existing | correctness* | Open with the frozen checker; gap script, case 9 |

## Gap script

| Id | Seat | Severity | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|---|
| 1.1 | Sol | B | Case 1: a second packet after one marked as last hid a missing acknowledgement | pre-existing | correctness* | Fixed in round 1; the controller's replay showed that the checker refuses such a read |
| 1.2 | Sol | B | Case 4: a packet that came after the client's port was closed supported the finding | pre-existing | correctness* | Fixed in rounds 1 and 2 |
| 1.3 | Sol, Gemini | B, B | Case 5: a client answer split in two was compared at its first packet | pre-existing | correctness* | Fixed in round 1 |
| 1.4 | Sol, Gemini | M, M | Case 1: a false alarm for a reply that came after the deadline | pre-existing | correctness* | Excused in round 1; since round 2 a failed read is not decided |
| 1.5 | Sol, Gemini | M, M | Case 3: a directory that came only in part ended in an error | pre-existing | correctness* | Fixed in round 1; since round 2 a failed read is not decided |
| 1.6 | Sol | m | Case 2: a flagged packet after the finished call was reported | pre-existing | correctness* | Fixed in round 1; since round 2 any such packet is reported on purpose |
| 1.7 | Sol | m | Case 6: a carriage return that keeps a line from being selected was missed | pre-existing | correctness* | Closed without a change, as a limit: case 6 covers only lines that the checker selects |
| 1.8 | Sol | m | Case 7: the second lab line was not searched | pre-existing | correctness* | Fixed in round 1 |
| 1.9 | Sol, Gemini | m, m | Case 9: a packet recorded on one side only ended in an error | pre-existing | correctness* | Fixed in round 1 |
| 1.10 | Sol | m | A missing log could still end in success | pre-existing | correctness* | Fixed in round 1, with a gap (2.8) |
| 1.11 | Gemini | m | Packets were chosen without the flag that tells the opening side | pre-existing | correctness* | Fixed in round 1 |
| 2.1 | Sol | B | Case 1: a reply with too many packets fell under the new excuse | fix 1 | correctness* | Fixed in round 2 |
| 2.2 | Sol | B | Case 1: the excuse chose the last call by number, not by time | fix 1 | correctness* | Fixed in round 2 |
| 2.3 | Sol | B | Case 1: an acknowledgement for a call that was never made was missed | pre-existing | correctness* | Fixed in round 2 |
| 2.4 | Sol | B | Case 2: a reply that the program would not take ended the search window | fix 1 | correctness* | Fixed in round 2 |
| 2.5 | Sol | B | Case 4: a short quote was matched to the wrong one of two late packets | fix 1 | correctness* | Fixed in round 2 |
| 2.6 | Sol, Gemini | M, m | Case 1: a failed read by name without any packet ended in an error | fix 1 | correctness* | Closed in round 2: a failed read is not decided |
| 2.7 | Sol | m | Case 7: a letter straight after "changed" was missed | pre-existing | correctness* | Fixed in round 2 |
| 2.8 | Sol | m | A log that vanished after the check could still end in success | pre-existing | correctness* | Fixed in round 2 |
| 2.9 | Gemini | M | Case 1: a false alarm when the read ended "not clean" after a timeout | pre-existing | correctness* | Closed in round 2: a failed read is not decided |
| 2.10 | Gemini | B | Case 4: a "port closed" frame seen only on the server side was missed | pre-existing | correctness* | Fixed in round 2 |
| 2.11 | Gemini | m | Case 2: a repeated acknowledgement moved the search window | fix 1 | correctness* | Fixed in round 2 |
| 3.1 | Sol, Gemini | B, B | Case 4: a line that starts with "finding" but that the checker does not select is missed | fix 2* | contract* | Open. The controller counted such lines in the raw logs of all three runs: none |
| 3.2 | Sol | m | Case 7: only the client's log is searched | pre-existing* | contract* | Open |
| 3.3 | Sol | m | Case 9: a quote can be matched to a packet that came after it | pre-existing* | correctness* | Open; it reports a case that is not there |
| 3.4 | Sol, Gemini | m, m | A file change between the check and a later read can be missed | pre-existing* | correctness* | Open |

Fix round 2 removed the code that excused failed reads. Findings 2.1, 2.2, 2.6
and 2.9 were about that code.

## The record and this file

| Id | Seat | Severity | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|---|
| 1.1 | Sol | B | The draft held private names of lab machines | pre-existing | other* | Fixed in round 1; that draft was never committed |
| 1.2 | Sol | M | One approved departure from the plan was left out | pre-existing | other* | Fixed in round 1 |
| 1.3 | Sol, Gemini | M, M | "Every packet belongs to a known call" ignored the packets between the servers | pre-existing | correctness* | Fixed in round 1 |
| 1.4 | Sol | M | Case 4 was called a wrong acceptance; it is a missed hard stop | pre-existing | correctness* | Fixed in round 1 |
| 1.5 | Sol | M | The gap script's open minors were not described | pre-existing | other* | Fixed in round 1 |
| 1.6 | Sol | M | The row on the epoch word claimed more than an unchanged word shows | pre-existing | correctness* | Fixed in round 1 |
| 1.7 | Sol | M | The program chose a site by its own rule, which the specified rule would refuse | pre-existing | correctness* | Fixed in round 1 |
| 1.8 | Sol | M | The account of the checker's rounds and of the rejected findings was wrong | pre-existing | correctness* | Fixed in rounds 1 and 2 |
| 1.9 | Sol | M | The list of findings was missing | pre-existing | contract* | Fixed in round 1 by this file |
| 1.10 | Sol | m | Two rows quoted a specification without its conditions | pre-existing | correctness* | Fixed in round 1 |
| 1.11 | Sol | m | The returned name relied on the program, and the directory rows overstated bucket and dot-entry coverage | pre-existing | correctness* | Fixed in round 1 |
| 1.12 | Gemini | M | A row said that the acknowledgement rule was exercised, though that is unknown | pre-existing | correctness* | Fixed in round 1 |
| 1.13 | Gemini | m | It was unclear which reviews the rejected findings came from | pre-existing | other* | Fixed in round 1 |
| 1.14 | Gemini | m | Acceptance item 1 had no state | pre-existing | other* | Fixed in round 1 |
| 1.15 | Gemini | m | Terms from the logs were not explained | pre-existing | other* | Fixed in round 1 |
| 1.16 | Gemini | m | The five calls were not explained | pre-existing | other* | Fixed in round 1 |
| 2.1 | Sol | M | The acknowledgement row did not say which copies of the packet the checker considers | pre-existing* | correctness* | Fixed in rounds 2 to 4 |
| 2.2 | Sol | M | "Each fix closed the findings it was given" was too strong, and Astra's two reasons were not named | fix 1* | correctness* | Fixed in round 2 |
| 2.3 | Sol, Gemini | M, m | This file left out the reviews of the record | fix 1* | contract* | Fixed in round 2 |
| 2.4 | Sol | M | Checker finding 2.6 was fixed only in part | fix 1* | correctness* | Fixed in round 2 |
| 2.5 | Sol, Gemini | M, m | Gap script: a wrong origin (2.9), and a finding closed without a change (1.7) counted as upheld | fix 1* | correctness* | Fixed in round 2 |
| 2.6 | Sol | m | Two findings on the session script were labelled "lab" | fix 1* | correctness* | Fixed in round 2 |
| 2.7 | Sol | m | Checker finding 1.15 mixed two cases | fix 1* | correctness* | Fixed in round 2 |
| 2.8 | Sol | m | The gap script's limit for changing files was overstated | fix 1* | correctness* | Fixed in round 2 |
| 2.9 | Sol | m | The controller's proposals for the plan's extra rounds were missing | pre-existing* | contract* | Fixed in round 2 |
| 2.10 | Gemini | m | Checker finding 1.12 was closed without a stated reason | fix 1* | other* | Fixed in round 2 |
| 2.11 | Gemini | m | The case numbers were not explained | fix 1* | other* | Fixed in round 2 |
| 3.1 | Sol | M | The new text of the acknowledgement row did not say when the checker stops considering copies | fix 2* | correctness* | Fixed in rounds 3 and 4 |
| 3.2 | Sol | m | The gap script's row on changing files was still overstated | fix 1* | consistency* | Fixed in round 3 |
| 3.3 | Sol | m | "Three corrected sentences" took the scope of plan round 4 for a count | fix 2* | correctness* | Fixed in round 3 |
| 3.4 | Sol | m | The row for 1.11 left out part of that finding | fix 2* | correctness* | Fixed in round 3 |
| 4.1 | Sol | M | The acknowledgement row no longer said that the copies are those of the first directory packet | fix 3* | correctness* | Fixed in round 4: the row now says only what the output does not show |
| 6.1 | Sol | M | The table of open cases described cases 6, 7 and 9 too widely, and gave case 7 the wrong consequence | pre-existing* | correctness* | Fixed in round 5 |
| 6.2 | Sol | M | The row on data replies claimed more than equal counts show | pre-existing* | correctness* | Fixed in round 5 |
| 6.3 | Sol | M | The checker expects an empty reply to call 214, and the specification a refusal; the row did not say so | pre-existing* | correctness* | Fixed in round 5 |
| 6.4 | Sol | M | Two GLM code reviews are calibrated, and the record called every verdict uncalibrated | pre-existing* | correctness* | Fixed in round 5 |
| 6.5 | Sol, Gemini | M, m | This file stopped before the fifth review round | after round 5* | consistency* | Fixed in round 5 |
| 6.6 | Gemini | M | Only four findings of gap review round 2, not most, were about the removed code | fix 1* | correctness* | Fixed in round 5 |
| 6.7 | Gemini | M | "Nothing contradicted a statement" left out the site rule that the first record lists as contradicted in part | fix 1* | consistency* | Fixed in round 5 |
| 6.8 | Gemini | m | One known case that the gap script does not look for was not named | fix 2* | other* | Fixed in round 5 |
| 7.1 | Sol | M | "Nothing else changed" hid that the plain read of the first session used an older build | pre-existing* | correctness* | Fixed in round 6 |
| 7.2 | Sol | M | The record said that the checker had passed no review before the run; GLM had passed it in round 1, and Gemini after fix 2 | pre-existing* | correctness* | Fixed in round 6 |
| 7.3 | Sol | M | Case 9 searches only the client-side recording for the quote | fix 5* | correctness* | Fixed in round 6 |
| 7.4 | Sol | M | The program does check the counts against the status lengths | fix 5* | correctness* | Fixed in round 6 |
| 7.5 | Sol | M | The checker allows call 214 only by name | fix 5* | correctness* | Fixed in round 6 |
| 7.6 | Sol | M | Whether the page exercised the cases of Q5 is unknown, not excluded | pre-existing* | correctness* | Fixed in round 6 |
| 7.7 | Sol | m | The sentence on late notes also covered the record's own note, which first appears in fix round 3 | fix 3* | correctness* | Fixed in round 6 |
| 7.8 | Gemini | M | The origin of 6.5 was given as a fix round | fix 5* | correctness* | Fixed in round 6 |
| 7.9 | Gemini | m | The rule for round numbers did not fit round 6 | fix 5* | consistency* | Fixed in round 6 |
| 8.1 | Sol | M | Row 5.7 left out the "port closed" quote that the case needs, and row 7.3 gave the whole search of case 9 as client-side | fix 1 (5.7), fix 6 (7.3)* | correctness* | Fixed in round 7 |
| 8.2 | Sol | M | Row 7.7 said that the record's own note was not late, which the history does not show | fix 6* | correctness* | Fixed in round 7 |
| 8.3 | Sol | M | "Entry fields" took in the flags and reserved bytes, which the readers skip | pre-existing* | correctness* | Fixed in round 7 |
| 9.1 | Gemini | M | Case 9 in the record named the client-side recording, where the script looks for the quote, not the server side, where the checker goes wrong | fix 6* | correctness* | Fixed in round 8 |
| 9.2 | Gemini | m | The convergence table of the lab plan did not say that one of its introduced findings was so only in part | fix 1* | consistency* | Fixed in round 8 |

Review round 5 found nothing. Round 6 is the fresh read of the whole change.

## Convergence notes

Four parts went to review round 3 or later. "Upheld" counts the findings
tagged correctness or contract above, of any severity, without those that a
ruling refuted or that were closed without a change. Those of a part's last
round were not reproduced one by one, except where a row says so. "Introduced"
counts rows, and includes a row that only one of two seats called introduced.

### Lab plan

| Review round | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Astra, B/M | 0/5 | 0/3 | 3/1 | 1/0 | 0/0 |
| GLM, B/M | 0/0 | 0/1 | 0/0 | not used | not used |
| Astra, upheld | 7 | 3 | 3 | 1 | 0 |
| GLM, upheld | 2 | 1 | 0 | not used | not used |
| Introduced by the last fix | none | 5 of 6, one only in part | 4 of 7, one MISSING | 3 of 3 | none |

The plan converged, and nothing in it is open. The kind drifted once. Round 1
was about the session itself: exit codes, stop rules, reach and evidence. From
round 2 on, Astra's blockers and majors were about how the checker judges and
what it is given. Most findings after round 1 came from the fix before them.

### Session script and checker

| Review round | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Sol, B/M | not used | 2/7 | 3/0 | 5/0 | 3/2 |
| Gemini, B/M | 1/8 | 0/2 | 0/0 | 0/1 | 0/1 |
| GLM, B/M | 0/0 | not used | not used | not used | not used |
| Sol, upheld | not used | 6 | 5 | 5 | 4 |
| Gemini, upheld | 10 | 2 | 2 | 4 | 2 |
| Introduced by the last fix | none | 3 of 10 | 2 of 7 | 5 of 9 | 1 of 7 |

The checker did not converge. Sol's blockers went 2, 3, 5, 3, and all seven
findings of round 5 are open with the frozen checker. The kind drifted. Rounds
1 and 2 were mostly about good sessions refused and rules of the plan missed.
From round 3 on, the blockers were about recordings or logs that contradict
themselves and are still accepted. In round 5 Sol called all three blockers
invented, not reachable. Only one finding of round 5 came from the last fix;
most of the others had been there before and were found late.

### Gap script

| Review round | 1 | 2 | 3 |
|---|---|---|---|
| Sol, B/M | 3/2 | 5/1 | 1/0 |
| Gemini, B/M | 1/2 | 1/1 | 1/0 |
| Sol, upheld | 9 | 8 | 4 |
| Gemini, upheld | 5 | 4 | 2 |
| Introduced by the last fix | none | 6 of 11 | 1 of 4 |

The counts fell after the second fix, which removed code. The script did not
pass: one blocker, raised by both seats, and three minors are open. The kind
drifted from which packets the script picks, and what it excuses, to which log
lines and files it reads.

### The record and this file

| Review round | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|
| Sol, B/M | 1/8 | 0/5 | 0/1 | 0/1 | 0/0 | 0/5 | 0/6 | 0/3 | 0/0 |
| Gemini, B/M | 0/2 | 0/0 | 0/0 | not used | not used | 0/2 | 0/1 | 0/0 | 0/1 |
| Sol, upheld | 8 | 9 | 3 | 1 | 0 | 4 | 7 | 3 | 0 |
| Gemini, upheld | 2 | 2 | 0 | not used | not used | 1 | 1 | 0 | 1 |
| Introduced by the last fix | none | 9 of 11 | 3 of 4 | 1 of 1 | none | none | 5 of 9 | 2 of 3, one only in part | none |

The narrow checks up to round 5 brought the blockers and majors to none.
From round 6 on both files were read whole, at a higher effort, and more was
found, some of it there from the start. In round 9 only Gemini read them
whole; Sol checked the changed lines. The kind stayed the same: single rows and
sentences that claim too much or leave out a limit. No finding was about the
six reads.

Written by claude-code:claude-opus-5-6 for the maintainer.
