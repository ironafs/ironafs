<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 2026-12-31 directory promise measurement (#41)

Class S, documents only. **OBSERVED** in the closed lab on 2026-12-31 UTC.

## Method

[ADR 0022 gate 2](../adr/0022-kept-directory-names.md#gates) asks whether
anonymous directory promises can support the combined trial's short
boot-clock bound. [ADR 0019 gate 2](../adr/0019-kept-listings-lab-trial.md#gates)
uses that gate for the combined trial and also calls for expiry and
refusal checks at claim.

One anonymous standard Linux client watched synthetic objects through
one location host and one fileserver. Each release ran each scenario
once. The no-step control (`ctrl`) changed two directories. The scope
run (`scope`) separately changed a child, both directories, the
parent's access list and one directory's access list, then recorded
the write associated with the read-only copy and the release. The
forward-step run (`fwd`) changed one directory before the step and the
other after it. The facts give request, reply and change times on the
location host's boot time axis and the wall-to-boot samples for both
hosts. The [reduced facts](evidence/41-promise/README.md) are the
published evidence.

The [reading rule](evidence/41-promise/RULE.md) requires a complete,
successful grant, a covered window, stable boot and process identities
and no earlier ending or gap that could hide one. Grant age starts at
the first request DATA. The grant must have more than the total clock
and lifetime uncertainty plus two seconds left at the end of the
window. **Told** requires a complete, decoded 204 that names the object
or its volume and first starts after the change begins, inside the
window, with clock spread allowed. **Not told** requires silence
through the rule's cutoff, with at least ten seconds after the window.
Ambiguous rows are **not decided**.

The passage about type 13 packets was added to the rule **after the
recordings were seen**. A client Rx VERSION packet with type 13, call
0 and serial 0 carries no RPC call. It cannot start or end a grant or
carry a break. It supplies no serial and cannot fill a gap. The rest of
the unplaced-packet and gap checks still apply. The 26 printed unplaced
packets per release meet the passage's conditions. The tables report no
faults, drops or serial gaps. The independent readers, codex:gpt-6.2-sol
and gemini:gemini-4-neon-high, judged the passage sound and agreed on all
22 rows. The first of them also wrote this record, so only the second is
independent of it.

## Results

All successful sampled promises had w0 = 1 and w2 = 2. The middle word,
w1, fits a span in seconds. Both releases recorded status (132) and
whole-directory fetch (65537) replies for the two directories, and
status replies for the child. All 42 directory fetches were whole,
17 in base and 4 in fwd per release. Each started at offset 0 and
returned the full 2,048 octets shown in its status. The five fetch
columns were added from the same recordings after the readings and
changed no reading.

The values below are the printed lengths, grouped by recording and by
grant group within `scope`. The ranges are sample bounds.

| Sample | 1.8.16.1-1 w1 (s) | 1.8.13.2-1 w1 (s) |
|---|---:|---:|
| Control, read/write | 14,489 | 14,466 |
| Scope, read/write | 14,487 / 14,503 / 14,447 | 14,464 / 14,480 / 14,424 |
| Scope, read-only | 7,319 / 7,207 / 7,279 | 7,296 / 7,312 / 7,256 |
| Forward step, read/write | 14,440 | 14,522 |
| Read/write sample bounds | 14,440–14,503 | 14,424–14,522 |
| Read-only sample bounds | 7,207–7,319 | 7,256–7,312 |

A delay is the first 204 request DATA time minus change begin. Each
break named one tuple on both releases. These are the rule's 11
changes per release.

| Recording and change | Break names | 1.8.16.1-1 delay (ms) | 1.8.13.2-1 delay (ms) | Reading |
|---|---|---:|---:|---|
| Control, d1 | d1 `536870918.5.3` | 3.143 | 3.327 | told |
| Control, d2 | d2 `536870918.7.4` | 2.946 | 3.967 | told |
| Scope, child | c1 `536870918.2.5` | 5.158 | 5.576 | told |
| Scope, d1 | d1 `536870918.5.3` | 4.598 | 5.691 | told |
| Scope, d2 | d2 `536870918.7.4` | 5.018 | 5.825 | told |
| Scope, parent ACL | parent `536870918.3.2` | 5.081 | 6.253 | told |
| Scope, d1 ACL | d1 `536870918.5.3` | 5.422 | 6.829 | told |
| Scope, write watched from read-only copy | No applicable 204 through the release cutoff | — | — | not told |
| Scope, release | Read-only volume `536870922.0.0` | 13.490 | 16.647 | told |
| Forward step, d1 before | d1 `536870918.5.3` | 2.494 | 2.671 | told |
| Forward step, d2 after | d2 `536870918.7.4` | 2.776 | 3.056 | told |

The child break named only the child. Directory and ACL breaks named
only the changed directory. The write row records no change to the
read-only copy (`kind=none`). For its watched child there was no
applicable 204 from the grant through 252.038772 s on 1.8.16.1-1 and
252.049106 s on 1.8.13.2-1, the release start plus clock spread.
The conservative silence after the write window was 22.979456 s and
22.981432 s, respectively. The release break named the volume and
applied to the watched root, directory and child.

In the no-step control d1 changed 30.030848 s and 30.032391 s after
the last grant request, and d2 changed 90.013110 s and 90.008519 s
after it, in release order as above. There was no renewal between
those grants and changes. With the wall clock stepped forward by
17,999.999989 s and 17,999.999982 s, respectively, the step alone
exceeded d2's stated 14,440 s and 14,522 s lengths. D2 changed
90.013942 s and 90.014106 s after its last grant request without
renewal. Both breaks arrived about 30 s after the step. No new grant
was sampled after the step.

The 1.8.16.1-1 table prints step begin at 60.002214 s and step end at
60.002025 s, inverted by 0.19 ms because the two endpoints use different
pre- and post-step boot offsets. The inversion is smaller than the
0.210 ms offset movement and either sampling bracket. Both prints
fall well after the pre-step window and well before the post-step
change. The rule uses the residual spreads and the packet and change
times for each reading. The inversion changes no row.

## Gate 2 sentence by sentence

Verdicts are **shown**, **belongs to code**, **no measurement asked**
and **not shown**.

| Gate 2 sentence | Shown by | Verdict |
|---|---|---|
| Until the evidence below is reviewed, no wire WT3 decoder or public way to mint a qualified promise may merge. | Merge restriction before review. See [Review](#review). | no measurement asked |
| A combined run may retain no directory grant, open proof, image or pin and serve no kept page or name answer. | Admission and retention on the combined revision, including KN1. | belongs to code |
| Pure model work and the separate route-only trial can proceed. | Permission in the ADR. | no measurement asked |
| CB3’s read/write samples fit spans of 1,802 to 14,524 s. | The earlier [CB3 record](../specs/callbacks.md#121-observed-behaviour). | shown |
| The trial uses only spans. | WT3 entry and grant admission, with unqualified forms refused in KN6. | belongs to code |
| From first send, take the shorter of the span and 30 boot seconds. | Checked WT3 conversion and the combined revision's cap at first send. | belongs to code |
| On two server releases record all three promise words from anonymous status and whole-directory replies for two directories and a child, with server and boot times. | Both releases record all three words, clock facts, status and whole fetches for d1 and d2, and child status. | shown |
| Show the client is told of a change made more than 30 boot seconds after the last granting call was sent, without renewal. | Both control changes and the post-step d2 change on each release. | shown |
| Run a no-step control and repeat after the server wall clock jumps forward past the promise’s stated end. | `ctrl` and the post-step d2 row in `fwd` on each release. | shown |
| Change each watched object and the parent’s access list separately. | GLM accepted the controller's ruling that the earlier sentence's two directories and one child define the set. The runs separately changed `d1`, `d2`, `c1` and the ACL on parent `q1.rw/p`. Release alone covered `q1.ro.readonly`, `q1.ro.readonly/rd1` and `q1.ro.readonly/rd1/rc1`. The root `q1.rw` (`536870918.1.1`) and extra child `c2` (`536870918.4.6`) had neither change nor release. | shown |
| Repeat with a volume release. | Each `scope` release drew a volume break with three watched grants in scope. | shown |
| Record the break tuples and whether each promise covers the object, other objects or the volume. | These tuples show exact-object breaks and a whole-volume release. The child change drew no parent or sibling tuple. Wider scope remains open. | shown |
| Qualify only the evidenced forms and word range. | The review covers the sample bounds. The WT3 entry must enforce the admitted forms and range. | belongs to code |
| An out-of-range word retains nothing. | KN6 must exercise zero, negative and both adjacent out-of-range words on the combined revision. | belongs to code |
| If a forward jump makes the server forget promises, the reviewed result records that residual or closes the trial. | Both releases still broke the tested promise after the jump, so the condition did not arise. | no measurement asked |
| Show checked boot conversion and refusal at equality at local claim. | [Wire-time T2, T3 and T7](../specs/wire-time.md#105-acceptance-cases) and [first mount KN2 and KN6](../specs/first-read-only-mount.md#kept-directory-names) on the combined revision. | belongs to code |
| Measure backward steps, exact expiry and clock-time words before relying on promises for longer. | Condition for longer reliance. See [wire-time Q1](../specs/wire-time.md#13-open-questions). | no measurement asked |

Every measurement sentence of gate 2 is shown and has had an independent
read. Landing this record leaves gate 2 closed until the code requirements
are proved on the combined revision.

## Limits

One run per case and release shows the recorded delivery and scope.
It cannot establish repeatability, a latency bound, the server's clock
or expiry mechanism, or cache invalidation and stale-read behavior.
No grant younger than 30 s was live at the jump. There was no natural
expiry, lost break or backward step in these cases. The sample also
leaves open other reply forms and words, signedness, the response of
fresh grants to a wall-clock step, and behavior on other paths or
releases. The documented sample range supplies no lifetime guarantee.

## Review

- **Authors.** `codex:gpt-6.2-sol` wrote the measurement record and
  specification updates in `1ef1a80e`. `claude-code:claude-opus-5-6`
  made the two fixes in `0d70644a`. Codex added this review section and
  made the five repairs below.
- **Independent first seat, security and whole-change read.**
  `glm:glm-5.3`, max effort, uncalibrated on IronAFS. Blame at `0d70644a`
  and the blamed commits' writing trailers show no GLM writing in the
  record, evidence, licence annotation, ADR gate or edited callback and
  wire-time sections.
- **Independent second seat.** `gemini:gemini-4-neon-high`, high effort.
  Its security verdicts and its check of the repairs are uncalibrated on
  IronAFS. Gemini was the second table reader. It wrote none of the text
  in this change, so it is not an author
  ([workflow §2, “Seats by class”](../workflow.md#seats-by-class)).

| Seat and scope | Verdict |
|---|---|
| GLM, `1ef1a80e` | PASS 0/0/3, SECURITY PASS, WHOLE CHANGE PASS. The controller's ruling on “each watched object” was ACCEPTED. |
| GLM, `4d958070` | PASS 0/0/1, SECURITY PASS, WHOLE CHANGE PASS. The minor covered the two unfilled verdicts. |
| Gemini, `4d958070` | FAIL 0/1/4, SECURITY FAIL, WHOLE CHANGE FAIL. The security failure was the WT3 gate wording. The controller accepted all five findings. |
| Gemini, check of the repairs | PASS 0/0/2, SECURITY PASS, WHOLE CHANGE PASS, at `3887a6cd`. All five repairs were confirmed. |
| GLM, check of the specification wording | PASS 0/0/0, SECURITY PASS, WHOLE CHANGE PASS, at `3887a6cd`. |

Counts are blockers, majors and minors.

| Finding at `1ef1a80e` | Disposition |
|---|---|
| Minor. The gate row omitted the watched read-only root, directory and child. | Fixed in `0d70644a`. The row now names them and their volume release. |
| Minor. The record called both readers independent without saying one wrote the record. | Fixed in `0d70644a`. The method now discloses the author's role. GLM independently reproduced all 22 readings. |
| Minor. GLM read a dash as the call value for the type 13 packets. | GLM withdrew this as a misreading at `4d958070`. Lines 55–60 put the dash in connection and print zero in call and serial. [new-base.txt](evidence/41-promise/new-base.txt) |

| Gemini finding at `4d958070` | Repair |
|---|---|
| Major. WT3 said the conversion gate was open. | WT3 now says it stays closed. |
| Minor. Callbacks §5.4 point 6 called vnode zero unobserved. | It now cites CB4's read-only release. |
| Minor. Callbacks §5.1.3 point 2 called w1 a length. | It now says w1 fits a span in seconds. |
| Minor. The watched-object row omitted `q1.rw` and left `c2` ambiguous. | The row names all nine objects and how each was exercised. |
| Minor. Two verdicts, the calibration notice and the packet line range needed correction. | Recorded both verdicts, marked GLM max uncalibrated on IronAFS and cited lines 55–60. |

| Gemini finding at `3887a6cd` | Repair |
|---|---|
| Minor. The CB4 row of callbacks §12 did not list §5.4, which now cites it. | The row lists §5.4. |
| Minor. This section called Gemini's seat a fallback and left its security and repair verdicts without the calibration notice. | Both are corrected above. |

Claude Code made these two repairs after the last verdicts. Nothing else
changed.

GLM checked the full diff and recomputed the results from the reduced
tables. The review had no raw captures. The sequence in which the fetch
columns were added and the readers' prior agreement are reported by the
lab record. The type 13 reading rests on the packet fields in the tables
and the reading rule.

Written by codex:gpt-6.2-sol.
