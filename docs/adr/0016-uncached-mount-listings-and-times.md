<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0016: Listings and file times of a mount that keeps nothing

Status: accepted (2026-12-26). The owner decided the first paragraphs of points
1 and 2 on that day. The rest, point 3 with it, was proposed by the
maintainer's controller session and takes effect with the owner's approval of
this record's merge. The original decision was part of issue #90 and had no
design issue of its own. The record was amended 2026-12-27 (#606)
and 2026-12-29 (#625). Partly superseded by
[ADR 0019](0019-kept-listings-lab-trial.md), 2026-12-29 (#41), for the lab
trial alone, as its "What it supersedes" states.
Partly superseded by [ADR 0021](0021-kept-volume-routes-lab-trial.md),
2026-12-30 (#41), for the kept-route trial alone, as its "What it supersedes"
states.
Partly superseded by [ADR 0022](0022-kept-directory-names.md),
2026-12-31 (#41), for the combined trial alone, as its “What it supersedes”
states.
Class S. Where nothing may be kept between requests, it partly supersedes C22,
point 7 (Firm), and C20, point 1 (Working), of
[ADR 0004](0004-architecture.md). It also says how L1, point 2 (Firm), and C46,
point 4 (Working), read for two file times; neither is superseded.
For the lab mount's crossing under ADR 0015 only, it also partly supersedes
C11, point 1 (Working).
Numbers 0012 to 0014 are held by drafts that have not landed.

[ADR 0020](0020-personal-read-only-mount.md) provides for another uncached build. It uses the general rules of
points 1 to 3. Point 3’s allowances for crossings and kind-call failure
records belong to the real-server lab mount.

## Context

Read from the project's own text (INSPECTED at `3f8992c4`), except point 4.

1. **The first mount keeps no answers.** Until the client may rely on a
   server's promises, every status, name, listing and byte comes from calls
   made for the request at hand, and nothing is kept for another
   ([callbacks.md](../specs/callbacks.md), 5.1.1, point 2, "What a fresh read
   means"; C20, point 1). Volume locations are apart: they keep C33's rules.
2. **C22, point 7, asks for something kept.** A resumed cookie "is checked
   against the handle's own snapshot, not against the directory's live
   version". Such a mount has no contents to check it against. callbacks.md,
   5.1.1, already lets a changed directory fail with `Stale`, which the firm
   line does not allow.
3. **Two times have no source.** The contract's `Attributes` requires access,
   modification and change times
   ([vfs-contract.md](../specs/vfs-contract.md), 5.7, point 1). The evidence
   of the AFS-3 status reply supplies the modification time only
   ([wire-time.md](../specs/wire-time.md), Q5). Two lines of ADR 0004 speak of
   "a made-up attribute". By L1, point 2, a layer never "turns an error into
   success, an empty or short listing, zero bytes or a made-up attribute". By
   C46, point 4, "A failure never looks like success". Both are about a
   failure that is hidden.
4. **Linux has two replies for them** (the kernel's UAPI header, as
   [fuse-codec.md](../specs/fuse-codec.md), 5.1, point 5, and 5.4, point 10,
   record it: CONFIRMED there). The reply to STATX carries a mask with a bit
   for each of these fields. The older one, used by LOOKUP and GETATTR, has
   three times and no such mask. What macOS and Windows can leave out of theirs
   is not established here.

## Decision

1. **A listing where nothing may be kept.** Where nothing may be kept between
   requests, the handle's snapshot is the directory's version and entry
   count. Each page is fetched afresh and served only while the directory
   still has that version; otherwise the listing fails with `Stale`.
   **Firm**, as an exception to C22, point 7, and to C20, point 1.
   - **Every page,** the empty last one included, is fetched afresh. Its
     version and its count of entries are both compared with the snapshot, and
     a difference in either is `Stale`. A page from the start is not compared
     with an earlier snapshot: it begins a new one.
   - **Cookies.** The last sentence of C22, point 7, stands. A cookie is bound
     to its context, generation, handle, directory incarnation and version, and
     one that is not good there is refused. The state kept for cookies is
     bounded.
   - **A later page** belongs to the snapshot that issued its cookie, up to and
     including the moment its answer is given. A newer snapshot never stands in
     for that one, not even with the same version. A start that fails or is
     cancelled puts no new snapshot in place and gives out no cookie; the
     snapshot before it and its cookies stay. That holds only while the handle
     does: if the same start shows a reason to end the handle, such as another
     incarnation, the handle ends, and all its cookies with it.
   - **The volume's incarnation.** C13, point 1, stands: the open binds the
     handle to it, or fails. Every later operation of the handle that asks a
     server (each page, the empty last one too, and each read of a file)
     succeeds only once its own evidence matches what was bound at the open. A
     known difference ends the handle, also when other evidence is missing.
     Missing evidence is never taken for a match; alone, it refuses the
     operation and leaves the handle.
     In the route trial a pair borrowed under [ADR 0021](0021-kept-volume-routes-lab-trial.md#what-it-supersedes)
     counts as the request's own evidence. [ADR 0022](0022-kept-directory-names.md#what-it-supersedes)
     applies this rule in the combined trial.
   - **Rights.** Every page needs a current rights grant on the live directory
     (C22, point 6).
   - **Left to the specification of each such mount:** how cookies are told
     apart, when a handle's state changes, how a page stays with its snapshot,
     and which location values are compared and where they may come from (C24,
     points 3 and 4, bind here too). No mount of this kind is built until its
     specification says all of it.
   - Wherever the directory's contents may be kept, C22, point 7, stands as it
     is.
2. **Times that the server does not supply.** Where the server supplies no
   access or change time, the core reports none. A reply that can leave a
   time out does so. A reply that cannot shows the modification time in its
   place, and the documentation says so. This is not a made-up attribute.
   **Firm**, as a reading of L1, point 2, and with it of C46, point 4: no
   failure is hidden, since the server was asked and has no such time.
   - Each of the two times is judged by itself. It holds for them and no other
     attribute. The creation time keeps N47, point 6.
   - A time that the server did send, that the reply at hand carries and that
     cannot be represented is still an error. A time the reply has no field
     for fails nothing.
3. **Crossing anchors and what may be kept between requests.** **Working,**
   as an exception to C20, point 1, and, for the lab mount's crossing under
   ADR 0015 only, to C11, point 1. Revisit if: the specification of such a
   mount shows that it needs something else, or can do with less.
   - **A node** may keep its object's identity (C11, point 1) and what the check
     of an earlier lookup needs: which credential context, at which generation,
     looked it up on which binding (vfs-contract.md, 5.4, point 6, with its one
     exception for a binding's root). It keeps no location evidence: C13, point
     1, binds handles, not nodes.
   - **An open handle,** of a file or a directory, may keep its object's
     identity, the location evidence of its open and the rights at open; for a
     directory, also the snapshot and the state of its cookies. All of it is
     bound to the handle's context and generation (C13, point 1). Its open mode
     and its binding are the client's own, and no data from a call.
   - **For the lab mount's crossing under ADR 0015,** a node or handle may
     also keep a bounded chain of holding directory and mount-point file ids,
     component names, target volume names and root file ids. The chain has
     its own identity and lifetime, independent of node ids. A handle may
     keep its open's location evidence for each volume on that chain. Point 1's
     comparison and refusal rules apply to each of them. A node keeps no
     location evidence. The mount specification says how the chain is checked.
   - **For the lab mount under ADR 0015,** the mount may also keep a bounded
     table of kind-call failure records between requests as specified in
     first-read-only-mount.md, 5.10, point 1, and vl-fs-read.md, 5.6, point 2.
     The records only suppress optional kind calls in their own context.
     They supply no answer, grant or trust, choose no server, and no request
     made under a credential uses them (C19, point 1).
   - **The rights at open only narrow.** Current rights are fetched afresh for
     each operation. Where the layer can tell which open an operation belongs
     to, the operation gets no more than that open's rights and the current ones
     both allow (C13, point 2). Where it cannot, there is no open whose rights
     could be the limit: the kept rights serve only to notice a reduction, and
     any reduction revokes the handle (C13, point 3). A page of a listing needs
     its current grant in both cases. The kept rights never grant anything.
   - **Generation and lifetime.** What a context obtained is not used after its
     generation retires, and no later generation inherits it, an anonymous one
     included (C18, points 1 and 7). A node's or handle's state goes with its
     holder at the latest. A crossing chain ends with its last holder at the
     latest. Kind-call failure records can survive handle close and link
     retirement. They end when cleared under the specification, when they
     expire or are evicted, or when their generation or the mount ends.
   - **What it is for,** the kind-call records apart: to name the object in a
     new call, to compare, to narrow and to refuse. It is never served as an
     answer and never crosses contexts (C18, point 2); a handle passed on
     purpose keeps its opener's (C18, point 3). No request made under a
     credential uses it (C19, point 1). Kept location evidence chooses no
     server: that stays with C33, point 7.
     [ADR 0021](0021-kept-volume-routes-lab-trial.md#what-it-supersedes) and
     [ADR 0022](0022-kept-directory-names.md#what-it-supersedes) let their
     trials keep a pair to choose a server. A handle's open evidence only
     compares.
   - **Left to the specification of each such mount:** how a lookup is recorded
     and checked, and how the binding's reference is checked when an open claims
     its reply. vfs-contract.md, section 13, Q11 and Q12, stay open here. No
     node or handle of such a mount is built until that is said.

   Why, the kind-call records apart: without it there can be no such mount.
   The operating system comes back with a node or a handle and no name, so the
   client has to know which object that stands for, and what the open was allowed.

In the lab trial of [ADR 0019](0019-kept-listings-lab-trial.md) use
its exceptions to the snapshot and fresh-page rules of point 1 and the
retained state of point 3. [ADR 0022](0022-kept-directory-names.md#what-it-supersedes)
sets the corresponding exceptions for the combined trial.

### What it supersedes

| Line | Its words | Now |
|---|---|---|
| C22, point 7 (Firm) | "the cookie is checked against the handle's own snapshot, not against the directory's live version." | point 1, only where nothing may be kept between requests |
| C20, point 1 (Working) | "Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse." | C20, point 1, stands subject to these exceptions. Point 1's snapshot took effect with the original decision of 2026-12-26. Point 3's original closed lists took effect with the merge of this record. Its crossing provisions took effect with the merge of the 2026-12-27 amendment (#606). The lab mount's bounded table of kind-call failure records takes effect with the merge of the kind-call amendment (#625). |
| C11, point 1 (Working) | "A mount point anchor is the node id of that mount point, whose own key carries its own anchor, so the anchor names the whole chain of mounts." | for the lab mount's crossing under ADR 0015, point 3 gives the crossing chain its own identity |

Read, not superseded:

| Line | Its words | How it reads |
|---|---|---|
| L1, point 2 (Firm) | "a made-up attribute" | point 2 says what is none |
| C46, point 4 (Working) | "a made-up attribute" | the same |

No other firm line changes. C13, points 1 to 3, C18, points 1 to 3 and 7, C19,
C22, point 6, and the last sentence of C22, point 7, are applied.

## Consequences

- **Every page asked for costs the whole directory.** The first read path
  fetches a directory in one piece, so a listing fetches all of it for each page
  that the layer asks for. That includes an empty last page where the layer asks
  for one, as Linux was observed to do (fuse-codec.md, 5.5, point 12).
- **A long listing can fail.** If the directory is seen to have changed, the
  next page is answered with `ESTALE` on Linux. What `ls` then prints is not
  measured (fuse-codec.md, section 13, Q1, part 1). A directory that changes
  all the time may never be listed whole.
- **Not every change is seen.** Two contents can be mixed if version, count and
  the compared location values all agree: after a restore in place that repeats
  a version, after a change that shows only in values with no evidence yet
  (vl-fs-read.md, section 13, Q8; volume-incarnation.md, section 13, Q11), while
  an old location entry is still held (C33), or when someone on the path forges
  the replies.
- **`ls -lu` and `ls -lc` can show the modification time.** A program that looks
  for a new change time, such as a backup, misses a change of mode or owner.
  STATX's reply says that the two times are missing, LOOKUP's and GETATTR's
  cannot, so two programs on one machine can be told different things. Linux
  sends STATX only from protocol 7.39, and which reply answers a given program
  is not measured. The user documentation will say all this.
- **macOS and Windows.** The rules hold there too. Each layer's specification
  establishes whether its replies can leave a time out; if not, the
  modification time is shown.
- **The code does not do this yet.** `Attributes` in `ironafs-vfs` requires
  both times, and `ironafs-fuse` sets every basic bit of the mask. Both change
  with the first code that serves attributes from a server. No core serves such
  a listing yet.
- **Nothing here opens a gate.** ADR 0015, "Prerequisites", governs the
  gates, the evidence and the approval of each run.

## Alternatives considered

- **Keep the directory's contents in the handle until it is closed.** One
  unauthenticated reply would then serve several requests, which C20, point 1,
  excludes.
- **Serve later pages whatever the version.** Names could be missing or appear
  twice, with no sign of it.
- **Decide the mechanism here as well.** Tried and taken out; see "Review".
- **Show 1 January 1970 for a missing time.** It looks like a date somebody
  set.
- **Refuse attributes without all three times.** Then no file can be looked up
  on any server that we have evidence for.

## Review

The lab trial of [ADR 0019](0019-kept-listings-lab-trial.md) records its
exceptions to points 1 and 3 in its supersession sweep.

The separate route trial of [ADR 0021](0021-kept-volume-routes-lab-trial.md#supersession-sweep)
records its exceptions to points 1 and 3 in its supersession sweep.
The combined trial’s exceptions are listed in [ADR 0022](0022-kept-directory-names.md#what-it-supersedes).

**Who decides.** As the status line says. All of the text but the owner's two
paragraphs was written by `claude-code:claude-opus-5-6`.

**Six texts were read** on 2026-12-26 by two families, `codex:gpt-6.2-sol`
(xhigh, codex CLI) and `gemini:gemini-4-neon-high`. Neither disputes the
owner's two rules. Counts are blockers/majors/minors; a verdict is FAIL where
nothing else is said.

| Text | codex | gemini | Mostly about |
|---|---|---|---|
| `67af3213` | 0/10/2 | 2/6/0 | what the rules left out: cookies, incarnation, count, rights; other pages that still said the old thing |
| `b231675a` | 0/6/4 | 0/5/0 | the mechanism added for cookies and incarnation; places the sweep had missed |
| `26a773de` | 0/6/0 | 0/3/0 | that mechanism, and Q11 of volume-incarnation.md |
| `ead9509b` | 0/4/3, security FAIL | 0/3/0, security FAIL | requirements lost when the mechanism left; point 3 too wide for nodes, and without the rights at open |
| `a3543917` | 0/2/1, security FAIL | PASS 0/0/0, security PASS | two sentences of that repair that said too much |
| `7e528535` | PASS 0/0/0, security PASS | PASS 0/0/0, security PASS | nothing left; only this section changed after it |

**Why the mechanism left** after the third reading. Each repair added rules on
how cookies are marked, when a handle's state changes and which location values
count, and the next reading found faults in those rules and none in the
decisions. They rest on parts that a decision record does not specify, so they
went to each mount's specification. Of the nine findings of that reading, all
confirmed, three were repaired as requirements and six went with the mechanism.

**The ten findings on `ead9509b`,** all confirmed and answered:

| Finding | From | Answer |
|---|---|---|
| Point 3 left out the rights at open | both (two findings) | point 3: kept, and only ever narrowing |
| A node could keep location evidence, and nothing kept the check of its lookup | both (two findings) | point 3: nodes and handles apart; the notes at C20, in callbacks.md and in volume-incarnation.md follow |
| What a node keeps could outlive its context's generation | gemini | point 3: it ends with the generation; C18 is among the lines applied |
| No match of the incarnation was asked of each later operation | codex | point 1, "The volume's incarnation"; volume-incarnation.md, 5.4, point 1 |
| Overlapping pages and starts had no rule | codex | point 1, "A later page" |
| AC15 refused every file open on an unrecorded volume | codex (minor) | volume-incarnation.md, 10.5: only an open that must pin a record |
| Point 3 read as approved already | codex (minor) | the status line, the table above, C20's note and the index |
| The fetch for an empty last page was stated for every system | codex (minor) | "Consequences": per page asked for |

**The three findings on `a3543917`,** from codex, all confirmed. The two majors:
the limit by the rights at open was asked also where opens cannot be told apart
(point 3 now keeps C13's two cases apart), and a failed start seemed to save a
handle that the same start shows must end (point 1, "A later page", now says
that the handle ends). The minor: callbacks.md spoke of point 3 as in force; it
now says from when. Both families read that repair, and neither found anything.
`gemini-4-neon-high` is uncalibrated on IronAFS for fix verifications.

**Checks** (EXECUTED at `7e528535`, macOS Arm64): `cargo xtask check` ends with
exit 0; 3,307 tests passed and 2 were skipped.

**The supersession sweep** (2026-12-26) covered the whole repository but for the
review records and research notes. Searched: "C22" with points 6 and 7, "C20",
"C46" with point 4, "L1, point 2", "made-up attribute", "snapshot", "cookie",
"enumeration", "access time", "change time", "atime", "ctime", "Q5" and "ADR
0016"; and, for point 3, "node" beside "handle".

| File | What was done |
|---|---|
| ADR 0004 and its parts 1 and 2; the index | status lines; notes at C20, C22, C46 and L1 |
| callbacks.md | 5.1.1, "What a fresh read means"; 5.6, point 3 |
| vfs-contract.md | section 1; 5.5, point 3; 5.6, point 7; 5.7, point 1; section 9 |
| volume-incarnation.md | section 1; section 4, "Holder"; 5.2, point 5; 5.4, point 1; section 9; 10.5, AC15; Q11 |
| vl-fs-read.md | section 1; 5.7, points 4 and 7; section 9; 10.5, G6; Q1, row 8 |
| directory-format.md | section 2; 5.6, point 2 |
| fuse-codec.md | section 1; 5.1, point 5; 5.4, point 10; 5.5, point 8; section 9; Q1 |
| wire-time.md | the opening; section 1; 5.5; sections 8 and 9; 10.5, T6; Q5 |
| section 12 of these seven; the specifications' index | this ADR as a source; row E74 |
| `ironafs-vfs`, `ironafs-fuse` and their tests | state the old rule for the two times, as the code still does ("Consequences") |
| `ironafs-test-support` (the scripted core) | already ends a cookie when the directory changes; no change |

**For each actor:** the rules bind the client's code and its specifications.
They ask nothing of the maintainer's session, of contributors and their agents,
or of bots, so no instruction to any of them changes.

**Amendment of 2026-12-27 (#606), point 3.** The owner decided the exact
wording in #606, drafted by `codex:gpt-6.2-sol`. For the lab mount's crossing
under ADR 0015, bounded chains have their own identity and lifetime under a
limited exception to C11, point 1. Handles may keep their open's location
evidence for each chain volume and apply point 1's comparison and refusal
rules to each volume. A chain's lifetime is independent of node ids, not of
its holders: it ends at the latest with the last node or handle that keeps it.

The design uses the B8 and L11 observations of mount-point text and the
explicit read/write form. Its reviews by `gemini:gemini-4-neon-high` were
round 1 FAIL 2/5/2, round 2 FAIL 0/2/2 and round 3 PASS 0/0/0, in
blockers/majors/minors. The same seat's review of the ADR text was FAIL
0/2/2. The repairs date the index and status pointers and add both Review
entries. One sentence outside the wording decided in #606 changes too: in
"Consequences", ADR 0015, "Prerequisites", "stays as it is" became "governs
the gates, the evidence and the approval of each run", because #590 and #606
amend that section. It takes effect with the owner's approval of the merge. Gemini's second
reading was PASS 0/0/1, for a sentence of the sweep below, which was
corrected. The second seat is a fresh session of
`claude-code:claude-opus-5-6`. It is not independent: the same model wrote
most of ADRs 0015 and 0016 and part of this amendment. No independent
family was available, because the owner had asked to save GLM's quota, and
the owner decided this exception on 2026-12-27. Its first reading was FAIL
0/1/3, security PASS: the major was its own missing independence, before
the exception. The three minors were repaired in both ADRs and the index.
Both seats then read the text again. Gemini: PASS 0/0/2, security PASS.
Claude: PASS 0/0/3, security PASS. These findings, all on this record's
words, were repaired and nothing else changed.

The repository sweep checked C11, point 1, the anchor and kept-state rules,
and the ADR references. It updated ADR 0004's overview, core and the ADR
index, and the summary in callbacks.md, 5.1.1. The location, node and handle
rules in first-read-only-mount.md, and the notes on the uncached mount in
vfs-contract.md (5.5, point 3; Q11 and Q12) and volume-incarnation.md
(section 1; 5.4, point 1), cover the narrower current one-volume path.
vfs-contract.md, 5.4, point 6, is the general rule and stays; #594 adds an
exception to it for the lab mount's crossing. #594 specifies the chain checks
and per-volume comparison before crossing code can use the exception.

The maintainer's session checks the evidence for chain lifetimes and the
per-volume comparisons, and obtains separate owner approval for each run
under ADR 0015. Contributors and their agents specify, implement, test or
review those rules as their roles require. Bots run automated checks and
report their results.

**Amendment of 2026-12-29 (#625), point 3.** The lab mount under ADR 0015 may
keep one more thing between requests: a bounded record that an optional kind
call failed. It suppresses such calls for a time and says nothing about any
object. The point on lifetime now says which of its
sentences speak of a node's or a handle's state and which of these records,
because they outlive a handle and a connection. The paragraphs on purpose and
reason keep their words and set the records apart. The bullet that permits the
records states their own limits, C19, point 1, among them. The rules for
nodes, handles and crossing chains are not changed. The point's title and the
C20 row of "What it supersedes" follow. The "Revisit if" trigger stands. Drafted by
`codex:gpt-6.2-sol`; the owner decides with the approval of the merge.

The texts were reviewed with the change they serve, by
`gemini:gemini-4-neon-high` as the independent seat and by a fresh session of
`claude-code:claude-mythos-5-2` as the second seat, under "The second seat" in
docs/workflow.md: Claude wrote most of ADRs 0015 and 0016, and
`claude-code:claude-opus-5-6` wrote this amendment's status lines, notes and
Review entries. GLM's quota was scarce. The [review record](../reviews/2026-12-29-625-listing-kinds.md) has
every round.

The sweep is in ADR 0015's entry of the same day.
