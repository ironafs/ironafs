<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0013: Opening files and directories without a login

Status: proposed (2026-12-24). Raised in issue #80, as question Q15 of the
[namespace specification](../specs/namespace.md), which
[ADR 0012](0012-authority-on-a-path-under-afs.md) left to an ADR of its
own; until this one is accepted such an open is refused as `not supported`.
Class S. Not accepted: four review rounds are recorded, and the second
family's read is still owed (Review). If accepted it partly supersedes three firm
points of [ADR 0004](0004-architecture.md), O23, C13, point 4 and C22, point
7, and amends one working point, C20.

## Context

Read from the project's own text (INSPECTED); nothing is measured.

1. **Two rules exclude each other.** C13, point 1 (Firm) binds a handle to
   its context and generation, the node, the open mode, the binding, the
   rights at open and the volume's incarnation. C20, point 1 (Working) lets
   data from an unauthenticated call live only in its request's buffers. The
   rights and the incarnation's evidence come from such calls.
2. **Without a login, everything is a hint.** Every reply on the null class
   can be forged by whoever is on the path, or stands where a false DNS
   answer points (N5, point 2; O23). No comparison a client makes can show
   it. Someone off the path must guess a call's identity (ADR 0006). So the
   comparisons below guard against honest change, a volume moved, released,
   restored or made anew while a file is open, and against other local
   users.
3. **Where the evidence of an incarnation is.** Only a location entry
   carries the compared values; a file-service reply carries none. The
   serving site is one of them. A release shows there only while it is in
   progress: its clone id and its site flags go when it completes. No value
   is known to tell a completed release, or a restore in place
   ([volume-incarnation.md](../specs/volume-incarnation.md), 5.1.1, 5.4 and
   5.7; Q2 and Q8). What a backup volume shows when a new clone replaces it
   is not measured either (its Q1). A handle with a login goes on at another
   site of the entry its context keeps without a new comparison (its Q11).

## Decision

**Scope.** These rules are for a front end that tells one open from
another: the Linux layer and the SMB front end. Where a layer cannot (C13,
point 3; L9), an open without a login stays refused until that layer has a
decision of its own. They cover opens for reading and for attributes. A
`create` without a login stays refused until writes are specified.

A **handle without a login** is a handle on an object in a cell, opened for
a caller whose context there has no credential, where the cell's admission
allows it. The handle on the dynamic root is ADR 0012's, not this.

Points 1 to 10 are **Firm**, as security invariants. Points 11 to 13 are
**Working**.

1. **Opened as every handle, bound as C13, point 1 says.** The path is
   proven, the cell admits the request, and the server's status reply to
   this caller in this request grants what the open mode asks. An undecided
   right refuses the open (ADR 0012, decision 4). An open for attributes
   needs a valid status reply to this caller and no more, and gives no
   right to read or list.
2. **Admission at every operation.** Except as point 8 says, an operation
   on the handle passes the cell's admission as it is at that moment, before
   it sends a call or returns anything. The handle is revoked when:
   - the cell is refused, or its policy no longer allows unauthenticated
     access;
   - its context's generation is retired, for any reason (C18, point 7);
   - the cell's protocol identifier or configuration generation changes, or
     its record cannot be read (N27, point 6);
   - the marker store cannot be read (N4, point 10);
   - a login becomes expected of its opener, or its opener gets a credential
     in the cell;
   - its opener's logon ends (ADR 0012, decision 1, point 6), the SMB
     session it was opened in ends (L18, points 5, 11 and 12), or its
     binding ends.
3. **The right is the server's, each time.** Except as point 8 says, an
   operation is allowed only if the open established its right and the
   status record in the operation's own reply grants it. A right gained
   since the open adds nothing. If that record denies the right or leaves it
   undecided, the operation is refused and nothing of the reply is served.
   No kept value ever stands for a right.
4. **Kept values are compared.** For itself alone, until it is released or
   revoked, the handle keeps its open mode, the rights its open
   established, the object's key and kind, the object's data version as last
   seen, and the evidence of the volume's incarnation that its own calls
   observed, the serving site included. A reply that differs from them
   revokes the handle before anything of it is served, with two exceptions:
   - on a read/write volume a reply may show a data version other than the
     last seen, if it is not lower than what was last seen when its call was
     sent. A version higher than the last seen becomes the last seen. One
     between the two, as when replies overtake each other, is served and
     does not lower the last seen. One lower than was last seen when the
     call was sent revokes. On a read-only or backup volume any other data
     version revokes;
   - on a read-only volume the serving site may change, under the conditions
     of point 12 and never with another compared value or another data
     version.
5. **File data is never kept.** Every byte a read returns was fetched by
   that read's own request, and the bytes of one reply are of one version.
6. **A listing is one snapshot, held by its handle.** It is fetched whole,
   from one version of the directory, by the handle's own request, and is
   held under the handle's context and generation, outside every cache.
   Every page needs points 2 and 4 and the handle's own fresh grant to list
   the directory. A listing begun again at the start takes a new snapshot
   and ends the old one's cookies. C22, point 6 stands. Its point 7 stands
   except where point 4 revokes the handle on a changed version: then the
   listing ends.
7. **Nothing crosses.** What a handle keeps is used only by operations on
   that handle. No lookup, other handle or other context finds it, and it
   never answers a request made under a credential. A descriptor that is
   passed on keeps the handle's authority and no more (C13, point 4): what
   comes through it is what its opener would get, unauthenticated.
8. **What needs no cell, and what needs no right.**
   - `release` and `release_directory` always succeed, on a revoked handle
     too, and send no call.
   - On a live handle, `commit` with nothing to store and `unsubscribe` are
     done locally: they check point 2's admission, which needs no call, send
     no call, and do not fail because the cell is out. `unsubscribe` changes
     nothing, for such a handle has no subscription (point 13). On a revoked
     handle both fail, as every handle operation does (C13, point 2).
   - `get_information` (`fstat`) and `seek` are answered from the
     operation's own fresh status reply, under points 2 and 4. They need no
     right beyond the server's answering this caller.
9. **Mappings get no promise of their own.** What is mapped or run follows
   C15 and L4, behind their gate. When the handle is revoked, a login
   included, the Linux layer asks the kernel to drop the file's pages (L4,
   point 2). Pages already in a live mapping stay readable to it until it is
   unmapped (C15, point 2; on SMB, C15, point 8): a program started without
   a login goes on running on what it has mapped.
10. **What this does not give.** The comparisons show a change that honest
    replies show. They authenticate nothing. A restore or a volume made anew
    can repeat every compared value. A completed release, or a backup volume
    replaced in place, that left the open object's data version alone is not
    detected (volume-incarnation.md, Q1, Q2 and Q8). No IronAFS text claims
    more.
11. **Working: the location is held for at most ten seconds.** A handle may
    send its calls by the location reply it last compared, for no longer
    than ten seconds and not past the first call that fails; then it asks
    again and compares (point 4). A call that is tried again at the same
    server (vl-fs-read.md, 5.9, R2, R4 and the rows marked "as R4"), or sent
    there in its older form (R6, for F1), has not failed until that ends; the
    ten seconds run on meanwhile. A routine refresh resolves the address of
    the serving site only. Revisit if: the lab or M2a's measurements show
    that a change of location is missed in a way that returns wrong data, or
    that a shorter or longer time serves users better.
12. **Working: another site of the same release may go on.** When its site
    fails, a handle on a read-only volume, for a file or a directory, goes
    on at another site that a fresh location reply names, if every compared
    value but the serving site is the handle's, no site in that reply is
    marked new release or old release, and the chosen site has no mark. A
    site marked not released is never chosen (vl-fs-read.md, 5.4, point 11);
    on another site that mark stops nothing. The first reply from the new
    site must show the data version the handle last saw, or the handle is
    revoked (point 4). The new site is then the handle's serving site.
    Revisit if: the lab shows two unmarked sites that hold different releases
    (volume-incarnation.md, Q6).
13. **Working: `subscribe` is refused** as `not supported`. No callback
    promise is tracked for such a handle (C20), so a change made elsewhere
    could not be reported reliably. Revisit if: the SMB captures (L19, point
    11) show that a target client needs change notification on a share read
    without a login, and a design is shown that keeps C19 and C20.

### What changes in other decisions

**O23 (Firm), partly superseded.** Who is defended against does not change.

- Old words, the note under its heading: "Partly superseded by ADR 0012:
  the residuals of a path that leads from a cell with a login into one
  without, and of a link that leads out of a cell without a login, are
  stated there.)"
- New words: the same, and before the bracket closes: "Partly superseded by
  ADR 0013: the residuals of a file or directory opened without a login are
  stated there."
- The residuals, open to a network attacker on unauthenticated traffic, to
  a false DNS answer or cell configuration, and to a hostile fileserver of
  such a cell:
  1. a forged directory stays the listing of the handle that fetched it
     until that handle is released or its listing begun again;
  2. one forged location reply chooses the server of one handle's calls for
     up to ten seconds, also after the forger has left the path;
  3. a caller with a login who is passed such a descriptor reads
     unauthenticated data through it, and is not told.
- Reason: no anonymous read is possible without the third; the first two
  buy a usable listing and one call for each read in place of two.
- What an attacker gains: time. A forged reply already decides what its own
  request returns. Now it can outlast that request, inside one handle of
  one user, bounded by the handle's life (1) or ten seconds (2).
- The strongest case against: C20's merit was that a forgery died with its
  request, and a rule that simple cannot be got wrong. The first two add
  state that a later change could let leak, and (2) is a saving, not a need.

**C13, point 4 (Firm), partly superseded,** for a handle opened without a
login only.

- Old words: "A descriptor passed to another process keeps the handle's
  authority and nothing more: that handle's access mode, live grant and
  generation."
- New words: the point stays, and the note under C13's heading gains, before
  its bracket closes: "Partly superseded by ADR 0013, for a handle opened
  without a login only: in point 4 it has no live grant to keep. A passed
  descriptor keeps its access mode, its rights at open and its generation,
  and an operation that needs a right needs the grant of its own reply."
- Reason: a grant kept between operations would be a right taken from an
  earlier unauthenticated reply (point 3). The new words give less, never
  more.

**C22, point 7 (Firm), partly superseded,** for a handle opened without a
login only.

- Old words: "Resuming an enumeration needs a current rights grant on the
  live directory (point 6); the cookie is checked against the handle's own
  snapshot, not against the directory's live version."
- New words: the point stays, and the note under C22's heading gains, before
  its bracket closes: "Partly superseded by ADR 0013, for a handle opened
  without a login only: point 7 checks the cookie against the snapshot while
  the handle stays live, but on a read-only or backup volume any changed live
  directory version (and on a read/write volume a lower one) revokes the
  handle (ADR 0013, point 4) and ends the listing."
- Reason: on a read-only or backup volume a changed version means that the
  volume's content was replaced, and for a finished release it is the only
  sign. The new words refuse more, never less.

**C20 (Working), amended in place.** Old words: "Revisit if: measurements of
anonymous reads of public cells show the refetch cost matters to users, and
a design is shown that keeps C19." and "1. Data from an unauthenticated call
lives only in that request's buffers: no cache entry, no shared fetch, no
reuse. 2. Anonymous reads therefore fetch every time." New words:

> 1. Data from an unauthenticated call lives only in that request's buffers:
>    no cache entry, no shared fetch, no reuse. The one exception is what
>    ADR 0013 lets a handle opened without a login hold for itself: the
>    values it compares, the location it was last sent by, and a directory
>    handle's own snapshot of its listing.
> 2. Anonymous reads therefore fetch every time.
>
> Revisit if: measurements of anonymous reads of public cells show the
> refetch cost matters to users, and a design is shown that keeps C19 and
> ADR 0013, points 3 and 7. Keeping file data also needs a decision that
> supersedes ADR 0013, point 5.

ADR 0012's refusal of such opens ends, by its own words, when this ADR is
accepted.

### Specification items

None is decided here. Each is written and reviewed in a change of its own,
with acceptance cases that are shown failing on a planted fault first, and
until a page has its item its refusal stays.

| Item | Page | What it must say and test |
|---|---|---|
| H1, the evidence | volume-incarnation.md, 5.4 and 5.6, point 1 | which values the handle keeps and what counts as a difference, the data version included (C25, point 4); the hold of point 11; the sites of point 12. Cases, between two reads and between two pages: a move; a new id; a release seen in progress; a completed release that changed the object, and one that did not (not detected, stated); a backup volume replaced in place, with the object's data version changed (revoked) and equal (not detected, stated); a lower data version; another kind. Two calls on a read/write volume whose replies arrive in the other order, the older version last: it is served, the last seen stays, and a later call whose reply is below it revokes. The ten seconds pass; a call fails; a retried abort. A site fails and an unmarked one goes on; any site marked new release or old release (revoked); another site marked not released (goes on, never at that site); the new site has another data version. A revoked handle stays revoked |
| H2, the calls | vl-fs-read.md, 5.4, 5.6, 5.7 and 5.9 | that a fetch is sent without a status call before it and its own status record decides; what each operation sends; that a held location reply never enters the location cache (5.6, point 3); that a routine refresh resolves the serving site only (5.4, point 11). Cases: a right taken away, left undecided, gained; replies of two versions in one read; another request finds no held location |
| H3, the listing | vfs-contract.md, 5.5 and 5.9; namespace.md, 5.6.2, point 6 and row V8 | when the snapshot is fetched, the bound on its decoded size and the account it is charged to (C27, point 4), the rewind, what a page's submission compares. Cases: one page; a second request while a read/write directory changes (goes on), and while one on a read-only or backup volume does (revoked); a page with the grant gone; a rewind to cookie 0, then an old cookie; a listing over the budget (busy); another handle's cookie; a lookup answered from a snapshot (planted) |
| H4, the open and the end | namespace.md, 5.6.2 and 5.6.4, Q15; vfs-contract.md, 5.5, for `subscribe` | the open's order, the revocations of point 2, the operations of point 8. Cases: each refusal of admission before the open, and each revocation of point 2 after it; a login in the middle of a read; an open for attributes, then a read; `fstat` and `seek`; `commit`, `unsubscribe` and release while the cell is out, and on a revoked handle; `commit` and `unsubscribe` with the marker store or the cell's record unreadable (they fail); `create` and `subscribe` refused; a passed file and a passed directory |
| H5, the fence | callbacks.md, 5.6 | the fence of replies that are never cached, and of the snapshot. Cases: a break of the object, and a suspend, while its reply is in flight (not served); a change of the local volume epoch alone (served); a break after the snapshot is held (the listing goes on, under a fresh grant) |
| H6, the pages | the Linux layer's specification | the drop of pages at revocation (point 9), with its case |

## Consequences

- A real cell also waits for the rights bits and the site flags
  (vl-fs-read.md, Q7 and Q8), and running a program for C15's gate.
- **Order.** The items are written against the change that makes the
  specifications follow ADR 0012 (#80), which this branch does not hold.
  That change lands first; then this ADR; then the items.
- **Cost.** After the open, a read is one fetch. A location call comes at
  most every ten seconds, also during a long listing, with one address call
  where the serving site is named by identity; only the open and a change of
  site may resolve up to eight. A listing is one fetch of the directory (two
  if it is over 1 MiB), and one status call for each later page, the empty
  last one included. A sequential read of 1 GiB in requests of 128 KiB, the
  size assumed while the Linux layer asks for no larger ones (fuse-codec.md,
  5.5), is 8193 fetches and about forty refreshes: at a round trip of 50 ms
  about seven minutes of waiting for replies alone. With the 1 MiB requests
  of C36, point 5 it would be 1025 fetches and under a minute. A login's
  readahead and cache are not to be had here, and a second read costs the
  same again.
- **A volume that changes under an open file.** When a handle is revoked the
  program gets an error; nothing reopens the file for it, and a mapped
  program may be killed by a fault. A listing of a read-only directory that a
  release changed ends in the same way. A completed release, or a backup
  volume replaced in place, that left the object alone goes unnoticed (point
  10). A handle with a login compares only when its context fetches a new
  location entry.
- **SMB change notification** is refused, so a program there has to list
  again to see a change.
- **Memory.** An open directory holds its decoded listing, of a directory
  of up to 2 MiB, charged to its opener. Over the budget the listing is
  refused as busy.
- **Residuals:** the administrator's guide states the three under O23 above
  and the limit of point 10, which holds with a login too (O23, rule 3).
- At acceptance the notes of O23, C13 and C22 and the text of C20 are
  changed, and ADR 0012 gets a note.

## Alternatives considered

- **Keep refusing.** No anonymous read, and M2a has no goal.
- **Bind the handle to less:** drop the rights at open, the incarnation, or
  both. Either supersedes C13 for no saving; the
  first lets a right gained later add to a handle, the second reads a moved
  or restored volume uncompared.
- **A digest in place of the snapshot,** which the namespace specification
  recommended. It holds some tens of octets, serves nothing that was kept,
  and a forgery does not continue on the next page. Against it: every page
  fetches the whole directory, so a listing costs the square of its size and
  fails whenever its directory changes, on a read/write volume too, which
  takes a wider exception from C22, point 7 (Firm); and it is a third use of
  SHA-256 beside the two that C5, point 1 allows. The version alone would
  show a listing mixed from two directories as one.
- **Ask for the location at every operation.** A second call for every read,
  on a public cell's location servers. A forged location would die with its
  request, and an honest move be seen at once. The forger who is still on
  the path loses nothing by it.
- **Hold the location until a call fails,** with no time limit. One forged
  reply would then steer a handle for as long as it is open.
- **A status call before each fetch.** The right is decided by the same
  record in either reply, so it only spares bytes that would be refused.
- **Stay at the site of the open.** A long read of a replicated volume would
  fail when one server does, which replication exists to prevent.
- **Keep a file's bytes in its handle.** A cache under another name.

## Review

**Who decides.** The owner delegated this design decision on 2026-12-24:
"Well, why me decide, neon or mythos can research this better and then make
the design decision...". So the author chooses a design, a seat of
another family attacks it, and the controller settles it from both. Until
then the status is proposed. Authors: `claude-code:claude-mythos-5-2` of the
first two texts, `claude-code:claude-opus-5-6` of fix rounds 2 and 3.

**The first draft,** `b8c8d09a`: files compared at every operation with
three calls for each read, a kept listing, no firm point named as changed.

Every seat was `gemini:gemini-4-neon-high`, effort high, Antigravity CLI.
Counts are blockers, majors and minors.

| Round | Revision | Verdict |
|---|---|---|
| 1 | `b8c8d09a` | FAIL 3/7/2 |
| 2, fix round 1 | `f9ab306c` | FAIL 3/4/1, "stand with named changes" |
| 3, fix round 2 | `71392d77` | FAIL 1/4/3, "accept with named changes" |

**Round 1.** Ten findings were confirmed and fixed: O23 named as changed,
admission at every operation (point 2), no promise for mapped files (point
9), everyday operations (points 6 and 8), one site of several (point 12),
cost (points 3 and 11), the summary, the scope, wording and length. Two were
partly refuted. Citations: the error name and the case cited exist in the
change that follows ADR 0012, not in this branch's base, so the text cites
the base and states the order of landing. Side effects: a variant memo is
never shared with another context (vl-fs-read.md, 5.6, point 2), and the AFS
identity is part of a context's key (C40, point 3), so it does not follow a
caller into a login.

**Round 2.** All eight findings were confirmed; seven came from fix round 1.
The answers: a completed release is not promised to be seen, and the data
version is kept and compared (points 4 and 10); the serving site may change
(points 4 and 12); C13, point 2 is kept whole, and point 4 is named; C20's
trigger; three more revocations (point 2); opens for attributes, and
`subscribe`; costs and cases; wording.

**Round 3.** All eight findings were confirmed at their sources, and the
controller settled the choices. The answers of fix round 3: C22, point 7 is
named as partly superseded (blocker); replies that overtake each other (point
4); "not released" on another site does not stop a failover (point 12);
`commit` and `unsubscribe` check admission (point 8); `subscribe` is a
numbered working point with its right reason (point 13); the limits for a
backup volume (Context, points 4 and 10, H1); citations (points 2 and 11,
"Cost"); and repetitions cut, the summary among them.
**Round 4.** The same seat, `gemini-4-neon-high` in a new conversation, at
`a0aa06e4`: PASS 0/0/2, "accept". All eight findings are fixed, and no
unnamed firm point changes. One minor was a word in H1, "a later call whose
reply" in place of "a later reply", now corrected; the other was about the
note to the owner. MISSING: one read by a second family that wrote neither
this text nor the decisions it changes, on the strongest row.

**The sweep** is run when the status changes, and listed here: `docs/` for
C20, O23, C13, point 4, C22, point 7, Q15, "not supported" beside an open,
"until the ADR on such opens", "live version", volume-incarnation.md 5.4 and
callbacks.md 5.6, with every file that states an old rule read in full.
The search made with fix round 3 found the old rules only in the points above
and in the pages that the items name. Those stand as they are until then.
