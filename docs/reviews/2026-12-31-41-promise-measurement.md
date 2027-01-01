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
| Until the evidence below is reviewed, no wire WT3 decoder or public way to mint a qualified promise may merge. | Merge restriction pending review. | no measurement asked |
| A combined run may retain no directory grant, open proof, image or pin and serve no kept page or name answer. | Admission and retention on the combined revision, including KN1. | belongs to code |
| Pure model work and the separate route-only trial can proceed. | Permission in the ADR. | no measurement asked |
| CB3’s read/write samples fit spans of 1,802 to 14,524 s. | The earlier [CB3 record](../specs/callbacks.md#121-observed-behaviour). | shown |
| The trial uses only spans. | WT3 entry and grant admission, with unqualified forms refused in KN6. | belongs to code |
| From first send, take the shorter of the span and 30 boot seconds. | Checked WT3 conversion and the combined revision's cap at first send. | belongs to code |
| On two server releases record all three promise words from anonymous status and whole-directory replies for two directories and a child, with server and boot times. | Both releases record all three words, clock facts, status and whole fetches for d1 and d2, and child status. | shown |
| Show the client is told of a change made more than 30 boot seconds after the last granting call was sent, without renewal. | Both control changes and the post-step d2 change on each release. | shown |
| Run a no-step control and repeat after the server wall clock jumps forward past the promise’s stated end. | `ctrl` and the post-step d2 row in `fwd` on each release. | shown |
| Change each watched object and the parent’s access list separately. | Under the controller's ruling, open to independent review, the preceding sentence names the watched objects. The runs changed d1, d2, c1 and the parent's access list separately. The script also sampled status for an extra child and for the read-only volume's root, directory and child. None of these was changed on its own; the read-only ones were covered by the volume release. | shown |
| Repeat with a volume release. | Each `scope` release drew a volume break with three watched grants in scope. | shown |
| Record the break tuples and whether each promise covers the object, other objects or the volume. | These tuples show exact-object breaks and a whole-volume release. The child change drew no parent or sibling tuple. Wider scope remains open. | shown |
| Qualify only the evidenced forms and word range. | The samples bound a candidate entry. Evidence review and the WT3 entry must fix its admitted forms and range. | belongs to code |
| An out-of-range word retains nothing. | KN6 must exercise zero, negative and both adjacent out-of-range words on the combined revision. | belongs to code |
| If a forward jump makes the server forget promises, the reviewed result records that residual or closes the trial. | Both releases still broke the tested promise after the jump, so the condition did not arise. | no measurement asked |
| Show checked boot conversion and refusal at equality at local claim. | [Wire-time T2, T3 and T7](../specs/wire-time.md#105-acceptance-cases) and [first mount KN2 and KN6](../specs/first-read-only-mount.md#kept-directory-names) on the combined revision. | belongs to code |
| Measure backward steps, exact expiry and clock-time words before relying on promises for longer. | Condition for longer reliance. See [wire-time Q1](../specs/wire-time.md#13-open-questions). | no measurement asked |

Every measurement sentence of gate 2 is now shown. The gate opens only
when this record is reviewed and the code sentences are proved on the
combined revision.

## Limits

One run per case and release shows the recorded delivery and scope.
It cannot establish repeatability, a latency bound, the server's clock
or expiry mechanism, or cache invalidation and stale-read behavior.
No grant younger than 30 s was live at the jump. There was no natural
expiry, lost break or backward step in these cases. The sample also
leaves open other reply forms and words, signedness, the response of
fresh grants to a wall-clock step, and behavior on other paths or
releases. The documented sample range supplies no lifetime guarantee.

Written by codex:gpt-6.2-sol.
