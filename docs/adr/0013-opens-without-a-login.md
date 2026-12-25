<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0013: Opening files and directories without a login

Status: accepted (2026-12-25) by the owner. Class S. Issue #80,
[namespace](../specs/namespace.md) Q15. Partly supersedes
[ADR 0004](0004-architecture.md) (C13.4, C16.3 and O23) and
[ADR 0012](0012-authority-on-a-path-under-afs.md) (decision 2.3, last
sentence only). Amends seven Working points of ADR 0004 (C9.5, C14.1–3,
C20.1, C25.5 and O41.6).

## Context

The evidence is the project's own text (INSPECTED). Nothing is measured.

1. C13.1 binds a handle to opening rights and volume incarnation.
   Before this decision, without a login C20.1 let neither outlive
   the request. ADR 0012 refused these opens pending this decision.
2. Every unauthenticated reply is a hint (N5.2). Someone on the path or
   at a false DNS destination can forge every value we compare.
3. Only a location reply carries the volume's compared values. Even that
   can miss a release or restore (volume-incarnation.md §§5.1.1, 5.7,
   Q1, Q2 and Q8).

## Decision

Decisions 1 to 4 are **Firm** security invariants. Decisions 5 to 7 are
**Working**. Other rules stand unless changed below.

A **handle without a login** opens an object in a cell for a caller
without a credential there. ADR 0012 covers the dynamic root.

### 1. What may be opened

1. Allow reading files, listing directories and opening either for
   attributes, subject to the gates below. Refuse writing and `create`.
2. Require N7.6's anonymous branch, including `anonymous = "allow"`
   (N3 default). In M2a leave it unset at both levels (config-schema.md
   §5.4 point 5). Refuse barred cells (N8, N27.2, O19.6), blocked
   admissions (O19.3, 7 and 9) and expected logins (N4).
3. Prove the path under ADR 0012. The server's status reply to this
   caller in this request must grant the opening right. Refuse an
   undecided right (ADR 0012 decision 4). Any open the OS lets a program
   map counts as reading. An attributes-only open of a file is one of
   them until it is demonstrated on that kernel or build that the OS
   refuses to map it. For attributes alone the object's status suffices.
   That open permits no reading, listing or mapping.
4. Only layers that distinguish opens qualify (C13.3). Linux comes first.
   SMB awaits H7.
5. **File mappings.** New faults can get old pages after grants end.
   Linux sends no mapping request (L4.2).
   Released builds must refuse, without a login, file opens for reading
   and every other open that point 3 counts as reading,
   unless a mechanism demonstrated on that kernel or build refuses all
   mappings of file data, private or shared, including mapped views
   through Windows' SMB client (C15.5), or the layer implements a later
   accepted ADR deciding what may be reused and for how long.
   Only simulator, lab and test-cell builds may bypass this gate for
   measurements. Compile that path out of released builds. No setting
   may enable it. Use isolated hosts with no other users' data.
   No authenticated AFS access may share or inherit test caches, even
   for the same user after release (C19, O22, O46).

### 2. Whose authority it has

1. Even when passed on, the handle acts for its opener in the recorded
   context and generation (C13). It keeps no grant or callback promise.
2. Each required right must fit the open mode and rights at open.
   The operation's own status must grant it anew for this request alone.
3. `fstat` and `seek` require fresh status but no right. Neither
   `unsubscribe` nor a `commit` with nothing to store needs a right or
   sends a call. Both succeed offline if all other checks pass.
4. File and directory release always succeed locally without waiting,
   even after revocation (C9.4).

### 3. When a handle ends

1. Release ends it. Otherwise revoke only for lost admission, an H1
   difference in its own reply, loss or replacement under C10.5 and C14,
   or node revocation under C15 and C24. An ended handle never resumes.
2. An H1 difference means another incarnation even if the site returns.
3. Admission ends when decision 1.2 bars the opener, the opener logs
   into that cell, the credential generation retires, the cell's protocol
   or configuration generation changes, the cell record or marker store
   becomes unreadable, or the binding, session or account ends under
   C14.3, C18.7, N4.10, N27.6, L18 or ADR 0012 decision 1.6.
4. Except for release, check admission at entry, before every send and
   at submission. Check every ground before delivery, even on refusal.
   Otherwise a denied or undecided right fails only the operation
   requiring it. Record and gate revocation immediately (C15–C17, C24.6).

### 4. What the handle keeps

1. Keep no file bytes. Every read fetches all its bytes at one version.
   No new front-end or operating-system reuse (C18.8, O22.3).
2. Fetch a whole directory snapshot. Each page needs a
   fresh grant on the live directory. Use the snapshot until rewind or
   handle end (C22.6–7).
3. Only that handle uses its limits, compared values, location and
   listing. None serves a lookup, another handle or an authenticated
   request (C19). Its observations alone end no other handle.
4. A release, restore or recreation under the same volume id can repeat
   identifiers and versions. Any live directory version or higher
   read/write file version can pass. Location refresh may miss the change.
   Reads can return replacement bytes. A listing fetched in parts can
   join two directories, even with a login (volume-incarnation.md
   §§5.4 point 3, 5.7).

### 5. How long to use a location

Hold the compared location and addresses for at most ten seconds on
the C37 boot clock from sending the location request (H1). Then ask
again. Revisit if a missed change returns wrong data or measurements
favour another limit.

### 6. Which site to use

Stay at the opening site. On silence fail operations needing it. A new
open may choose another. Revisit if two sites can be proved to hold one
release even across an intervening release (volume-incarnation.md Q6).

### 7. Subscriptions

After the usual checks refuse `subscribe` as `not supported`. There is no
promise. Revisit if SMB captures (L19.11) show a need without a login
and a design keeps C19 and C20.

## What changes in other decisions

At acceptance note these **Firm** exceptions in
[ADR 0004](0004-architecture.md) and ADR 0012.

- **O23.** Add the six risks below for opens without a login.
- **C13.4.** A passed descriptor opened without a login keeps the
  opening rights as a limit in place of a live grant (decision 2).
- **C16.3.** At submission for opens and handles without a login, use
  the request's fenced status for the object's grant on attributes-only
  open, `fstat` and `seek`. Empty `commit` and `unsubscribe` have no
  object grant to check. Keep every other check, including the path's,
  liveness, binding, context, generations and node state. Reads, listings
  and opens for either always require a current grant.
- **ADR 0012 decision 2.3.** Apply exactly that exception to its last
  sentence.

### O23 risks

State all six in the administrator's guide (O23 rule 3). Adversaries
include a network attacker, false DNS or cell configuration and a hostile
fileserver.

1. A forgery at open can choose the object, volume, site or comparison
   values until that handle ends.
2. A forged listing lasts until rewind or handle end.
3. A forged location can misdirect calls for ten seconds per hold.
4. A passed descriptor can give a logged-in program unauthenticated
   data without warning.
5. One forgery can end a handle directly or inflate a read/write file
   version so a later honest reply ends it.
6. An honest replacement can escape detection (decision 4.4).

### Working amendments to ADR 0004

At acceptance amend these points in place for handles without a login
and extend each decision's revisit trigger.

- **C9.5.** A live handle's empty commit succeeds locally subject to
  decision 2. Any required store still needs server acceptance.
  Revisit also if such a handle can need a store.
- **O41.6.** Apply the same exception to its commit rule. Revisit also
  if C9.5 changes.
- **C14.1.** Only another context's local rename over the file suspends
  this handle. The renaming context's handles on the replaced file end
  (C10.5). Breaks and network changes still fence replies.
- **C14.2.** Revalidate the entry in the opener's context without a
  credential. Proven absence or replacement ends the handle. An abort
  never proves absence. Unless decision 3 ends the handle, resume on
  confirmation of the same object. Suspended operations wait within
  their deadlines. Check rights per operation (decision 2).
  Revisit C14 also if such handles retain grants.
- **C14.3.** A change of the volume's incarnation ends such a handle only
  through a difference in its own reply (decisions 3.1 and 3.2). Every
  other cause stands. Revisit with C25.5.
- **C20.1.** Allow only decision 4.3's state to outlive the request,
  private to that handle. No shared fetch or other cache entry. Point 2
  stands. Revisit under the existing trigger with C19 and decisions
  2–4 preserved. Keeping file bytes requires a superseding ADR.
- **C25.5.** A handle's own observation of an incarnation change ends
  only that handle and its snapshot. It neither invalidates Windows
  identities nor quarantines journal records. C15.6 and C24.6 stand.
  Revisit also if its next location reply misses a change another handle
  on the volume saw.

## What the specifications must supply first

Land ADR 0012's specification changes before this ADR. Write and review
each applicable item separately before implementation. Show each case
failing on a planted fault first. Until then refuse opens as `not supported`.

### H1. Comparison and location

In volume-incarnation.md §§5.4 and 5.6 point 1 compare object key,
kind and all compared volume values, including site and release state.
Compare data versions for files only. On read/write volumes only a
version below the highest seen at send time differs. Keep the highest.
Compare before filtering sites. A missing or unusable serving site
differs. Use private evidence without pinning a cached volume record
(namespace.md §5.6.4).

Check decision 5 before every send. End the hold on call failure,
network or discovery generation change, supporting lifetime expiry or
clock doubt. A permitted same-site retry or fallback to an older form
defers failure (vl-fs-read.md §5.9).

Test between reads and listing pages.

- Move, new id, kind change, release flags appearing or clearing,
  lost site despite alternatives, old release, unreleased or unusable
  flags even with no site left. Each ends the handle.
- Completed release unseen in progress or backup replaced in place.
  Changed file version ends the handle. An unchanged one can pass.
- Two read/write reads sent at 40 return 42 then 41. Serve both, keep
  42. A later call returning 41 ends the handle.
- AC5 within the hold can return replacement bytes. The next location
  reply ends the handle. Test all early ends and ten seconds elapsed,
  across sleep and before retry. Never send under an ended hold.
- Fail the site despite alternatives. Never switch. Compare on return.
  Show that a difference seen by one handle leaves a second live.

### H2. File calls

In vl-fs-read.md §§5.1.4 point 6, 5.4, 5.6, 5.7 and 5.9 specify calls,
retries and fallbacks. Fetch the range without prior status or grant.
Use the handle's kind and only the reply's status for rights, size and
length (§5.4 point 9). One OS read request is one contract read, at most
1 MiB (vfs-contract.md §5.2 point 3). On differing fetch versions
restart once if live, then fail as `stale`.

An accepted abort ends its call and proves no difference. Apply §5.9
within decisions 5–6. Keep no location cache entry. Only the open
resolves other sites. Refresh resolves the serving site after comparison.

- Test lost, undecided and newly gained rights, then success within
  original rights. Denial with another incarnation ends the handle.
  A denied read right alone leaves `fstat` and `seek` working.
  Silence, unreadable replies and aborts alone never end a handle.
- Raise the second fetch's version. Read/write restarts once and fails
  on another mismatch. Read-only and backup end immediately.
- R6 within range and R2 with successful retry preserve a valid hold.
  R8, R21 and R22 fail the read and end the hold. The handle survives.

### H3. Listing

Specify timing, decoded size cap, charge (C27.4) and submission in
vfs-contract.md §§5.5, 5.9 and namespace.md §5.6.2 point 6 and V8.
Reserve the opener's budget before allocation. Publish the snapshot
only on successful submission. Rewind to cookie zero replaces it and
retires all old cookies.

On each volume type test live version rises and falls before and
separately during the second request (continue from the snapshot).
Refuse missing grants, old or foreign cookies, lookup from snapshots
and overspending (`busy`).
Restore between fetches at equal version (undetected). Change incarnation
during a page request (handle ends, no page).

### H4. Open and end

Specify order, admission, revocation, local operations and submission in
namespace.md §§5.6.2, 5.6.4, 8 and Q15 and vfs-contract.md §§5.5, 5.9,
5.12 point 6 and all C9.5 quotations and tests. Extend the threat
table's one-request limit to risk 1, including site.

- Test each bar and later loss, including before send. Simulate login
  during read, empty commit, unsubscribe, fstat, seek and attributes-only
  open. Effective revocation at submission stops success. Test both
  orders (C16.6).
- Open for attributes with empty mask (success). Test reading
  and listing (each refused).
  Deny a path step, then separately prove an undecided step by fetch.
- Offline, empty commit, unsubscribe and release succeed. Fail the first
  two on unreadable marker store or cell record. Fail flush after lost
  lock coverage (L33.7, 12). Plant a required store and require server
  acceptance before success.
- Refuse both subscription operations after revocation, including after
  reload. Release succeeds. Refuse create and live subscribe. Pass file
  and directory handles.
- Test both C10.5 contexts. Silence or inconclusive denial (wait),
  same object despite denied rights (resume), absence, replacement
  or lost admission (end).

### H5. Fences

In callbacks.md §§5.4 point 6 and 5.6 fence each uncached reply through
submission, including each snapshot fetch. Compare object and volume
break counters, server suspect epoch, socket pause and resume generations.
Check network and rights generations too (C23). A local volume epoch
change alone permits an uncached reply. On known read-only and backup
volumes an accepted break naming any file raises the volume counter
even without a promise. Close this gap for logins too.

Test each fence in flight, including a break on another file there
and sleep (discard, retry within bounds, then `Stale`). After publication
a break alone allows continuation under a fresh grant. At submission
check snapshot, cookie, incarnation and live grant (C22.7).

### H6. Revocation

Test C15 per kernel or build. Show a new fault after revocation reaches
the layer and fails. Otherwise demonstrate refusal under C15.5 or
exclude that layer there. Record and gate before notifying, drain or
fence earlier replies before purge and acknowledge only success
(C16–C17, vfs-contract.md §§5.9–5.10). Test a late reply, passed
descriptor and failed purge (C15.6, C24.6).

Test refusal of all mappings of file data, private, shared and as an
executable or image, also through Windows' SMB client, for reading and for
each attributes-only mode. Where such a mode can be mapped, its opens are
refused as for reading (decision 1.5). Verify the released program itself refuses
file opens for reading without a login when neither condition in
decision 1.5 holds. Prove test isolation or use a fresh disposable guest
that never serves authenticated users. Any forbidden reuse fails the test.

### H7. SMB only

Advertise at most 1 MiB reads. Reconcile decision 4.3 with N38.8's
context epoch in the SMB specification and volume-incarnation.md §5.6
point 3. Test oversized reads, two anchors of one object (same identity)
and two handles where only one sees a move (no old identity on a new
object).

## Consequences

Real cells await vl-fs-read.md Q7 and Q8. Reading 1 GiB costs 8192
fetches at 128 KiB or 1024 at 1 MiB before retries. A listing costs one
or two fetches plus status per later page. Charge the opener for up to
2 MiB of directory data.

At acceptance update statuses, index, triggers, quotations and tests.
Run the ADR README sweep for every changed point and record it in Review.

## Alternatives considered

Continued refusal blocks M2a. Weaker binding loses C13's limits. A
digest requires fetching the whole directory again for each page.
Checking location every time costs another call and still misses
replacements. Switching sites risks mixing releases. Unchanged C25.5
lets one forgery end unrelated handles.

## Review

**Who decides.** The owner delegated the design on 2026-12-24: "Well, why me
decide, neon or mythos can research this better and then make the design
decision...". One model writes, seats of other families attack, and the
controller settles it. The owner accepts or refuses the result.

**This text replaces a longer one.** Rounds 1 to 13 read that text, which
ends at `338341f8e2e52babc93c01f0d8c057ae35731ac8`; its Review section holds their findings and answers,
the judgement recorded as moot and the permissions for fix rounds 3 to 9. It
did not converge, so the controller had the decision written anew and shorter,
and a rewrite starts a new count. `codex:gpt-6.3-astra` wrote the present text
from the rulings of the controller, and `claude-code:claude-opus-5-6` the
repairs after round 8 below. So neither family holds a review seat here.

Rounds on the present text. The drafts were not committed, so they have no
revision. Counts are blockers, majors and minors. Both seats read the
repository, and neither ran anything. Their verdicts are uncalibrated on
IronAFS for this kind of seat.

| Round | Seat | Verdict | What it was about |
|---|---|---|---|
| 1 | `gemini:gemini-4-neon-high` | FAIL 1/5/2 | the first short draft |
| 2 | the same | FAIL 0/1/1 | its repairs |
| 3 | the same | FAIL 1/3/1 | the whole text in a new session |
| 4 | the same | FAIL 1/3/0 | its repairs |
| 5 | the same | FAIL 2/4/0 | mapped pages, and when a page purge is enough |
| 6 | the same | FAIL 2/4/0 | the same |
| 7 | the same | FAIL 2/3/1 | the text without the rules for mapped pages |
| 7 | `glm:glm-5.3` at max | PASS 0/0/0 | the same text |
| 8 | the same two seats, on the six repairs of round 7 | FAIL 0/1/1 and 0/1/1 | an open for attributes that can be mapped; this section; "at one version" for a listing in two parts |
| 8 | `gemini:gemini-4-neon-high`, a second session | PASS 0/0/0 | the same text |
| 9, the whole text in a new session, at `a8ea0c99` | `glm:glm-5.3` at max | FAIL 0/1/2 | C14.3 was not among the amendments; the sweep list; which opens a released build refuses. All fixed |
| 10, the three repairs of round 9, at `79f2dc6b` | the same seat | PASS 0/0/0 | Its first answer misquoted the check code and was void. The same session, resumed, gave the same verdict with the right code |
| 11, the acceptance and its sweep, before their commit: the ADR texts, the specifications, and a sweep of its own | `gemini:gemini-4-neon-high`, three new sessions | FAIL 0/2/1, 0/2/3 and 0/2/1 | the two majors are the same in all three: two summaries left out that an attributes-only open of a file counts as reading until shown unmappable, and O48, point 4, had gained a test for every OS. Both removed. The minors: O50, point 1, rewritten where a note suffices; "the sole exception" in C9.5, which decided more than this ADR; "the mapping gate", the name of another gate; `fstat` for the contract's `get_information`; one sentence on a snapshot. All fixed |
| 12, those repairs and the whole acceptance, before their commit | `gemini:gemini-4-neon-high` | PASS 0/0/1 | O41, point 6, and the comment in `commit.rs` had come to ask for the server's acceptance only of a commit that stores something, also on a handle with a login. The former sentence is back in both, with the exception after it |
| 12, the same | `glm:glm-5.3` at max | PASS 0/0/1 | Every changed sentence says what this ADR decides, for handles without a login only, and no gate is loosened. The paragraph below named another decision that this tree does not hold; reworded |

**What changed the design.** Rounds 5 and 6 found no rule for mapped pages
that holds on every system. So this ADR decides none. Released builds refuse
to open files for reading without a login until it is demonstrated that the
system refuses every mapping, or until a later ADR decides what may be reused
(decision 1.5). A fall of a directory's version ends no listing: C22.7 stands.

**Convergence.** The majors of rounds 5 to 7 were all about mapped pages or
the end of a listing, and both rules are gone. The two of round 8 are the
default for an attributes-only open and the sweep list below. Both are fixed.

**Acceptance.** On 2026-12-25 the owner was asked to accept this ADR
together with another decision. The note on this decision described the four Firm
exceptions, the seven Working amendments and why released builds still
refuse file opens that count as reading without a login. The owner
answered "lets go with them".

**Sweep, 2026-12-25.** Searched `docs/` and comments in `crates/` for
each point in the status above, the Working triggers, Q15, "until the ADR
on such opens" and the rules in words.

- ADR 0004, parts 1 and 3, and ADR 0012 now mark the Firm exceptions.
  The seven Working points and their triggers follow this decision. O50,
  point 1, has a note. L6.5 concerns dirty data and L13 a failed store on macOS.
  Neither needs the empty commit exception.
- The contract and scheduling specifications carry the C16.3 exception
  and the revised triggers. The contract and `ironafs-vfs`'s comment on
  commit give the C9.5 exception.
- The namespace specification records Q15's answer, the risks at open
  and the remaining gates. The volume, file-service and callback
  specifications distinguish the handle's private state from the cache.
  The affected test cases and quotations follow the exceptions.
- Other references still hold or concern other questions. Dated evidence
  and prior review records stand. The specification changes and tests
  required above remain prerequisites.
