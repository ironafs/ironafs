<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0013: Opening files and directories without a login

Status: proposed (2026-12-24). Raised in issue #80, as question Q15 of the
[namespace specification](../specs/namespace.md), which
[ADR 0012](0012-authority-on-a-path-under-afs.md) left to an ADR of its
own. Class S. Not accepted: two review rounds are recorded, and the design
is not yet settled (Review). If accepted it partly supersedes two firm
points of [ADR 0004](0004-architecture.md), O23 and C13, point 4, and amends
one working point, C20.

## In short

- **The problem.** Nobody can open a file or a directory in a cell without a
  login. C13 ties every open file to the rights and the volume state seen at
  the open; C20 forbids keeping anything that came over an unauthenticated
  connection. The first milestone is exactly such reads.
- **The choice.** A file or directory opened without a login keeps a few
  values for itself. It compares them, and never lets them stand for a
  right. Every read is the server's own answer to this caller, and file data
  is never kept. A directory being listed keeps its list of names until it
  is closed or rewound. Where the volume is, is asked again at least every
  ten seconds.
- **What a user notices.** Public cells can be read without a login, on
  Linux and through SMB. Every read costs a request, and nothing is faster
  the second time. When a volume is seen to have moved under an open file,
  within ten seconds or at the first failed call, the file fails as stale;
  the program is not rescued, and the user runs it again. The same happens
  at the next read when a release changed the open file, and when a release
  is seen in progress. When one of several servers of a read-only volume
  fails, reading goes on at another.
- **What does not come with it.** Running programs and mapped files work
  only where the mapping gate of C15 has passed. A real cell also needs the
  rights bits and the site flags, which are still open questions of the
  read specification.
- **The risks that stay.** Nothing read without a login is authenticated:
  whoever can answer in the server's place decides what is read. New with
  this decision: a forged directory stays the listing of the one handle
  that fetched it, until that is closed or rewound; one forged answer about
  where a volume is steers one open file for up to ten seconds; a logged-in
  program that is handed such a descriptor reads unauthenticated data and
  is not told; and an open directory holds its list in the daemon's memory.
  A restore that repeats every value the client compares is not seen, nor is
  a finished release that left the open file or directory as it was.

## Context

Read from the project's own text (INSPECTED); nothing is measured.

1. **Two rules exclude each other.** C13, point 1 (Firm) binds a handle to
   its context and generation, the node, the open mode, the binding, the
   rights at open and the volume's incarnation. C20, point 1 (Working) lets
   data from an unauthenticated call live only in its request's buffers. The
   rights and the incarnation's evidence come from such calls.
2. **So the open is refused.** ADR 0012, "Not decided here", refuses it
   until this ADR is accepted; the namespace specification answers
   `not supported` (its Q15).
3. **Without a login, everything is a hint.** Every reply on the null class
   can be forged by whoever is on the path, or stands where a false DNS
   answer points (N5, point 2; O23). No comparison a client makes can show
   it. Someone off the path must guess a call's identity (ADR 0006). So the
   comparisons below guard against honest change, a volume moved, released,
   restored or made anew while a file is open, and against other local
   users. They are no defence against a forger.
4. **Where the evidence of an incarnation is.** Only a location entry
   carries the compared values; a file-service reply carries none. The
   serving site is one of them. A release shows there only while it is in
   progress: its clone id and its site flags go when it completes. No value
   is known to tell a completed release, or a restore in place
   ([volume-incarnation.md](../specs/volume-incarnation.md), 5.1.1, 5.4 and
   5.7; Q2 and Q8). A handle with a login goes on at another site of the
   entry its context keeps without a new comparison (its Q11).
5. **Mapped files.** On Linux every open uses direct I/O (L5), shared
   mappings are refused, and private ones, so also running a program, work
   only where the mapping gate passed (L4, point 2; C15, point 5).

## Decision

**Scope.** These rules are for a front end that tells one open from
another: the Linux layer and the SMB front end. Where a layer cannot (C13,
point 3; L9), an open without a login stays refused until that layer has a
decision of its own. They cover opens for reading and for attributes. A
`create` without a login stays refused until writes are specified.
`subscribe` on such a handle is refused as `not supported`: it reports the
core's own invalidations (vfs-contract.md, 5.5, point 7), and nothing read
without a login is cached to be invalidated, so it would stay silent.

A **handle without a login** is a handle on an object in a cell, opened for
a caller whose context there has no credential, where the cell's admission
allows it. The handle on the dynamic root is ADR 0012's, not this.

Points 1 to 10 are **Firm**, as security invariants. Points 11 and 12 are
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
   - its context's generation is retired, by any change of policy (C18,
     point 7);
   - the cell's protocol identifier or configuration generation changes, or
     its record cannot be read (N27, point 6);
   - the marker store cannot be read (N4, point 10);
   - a login becomes expected of its opener, or its opener gets a credential
     in the cell;
   - its opener's logon ends (ADR 0012, decision 1, point 6), the SMB
     session it was opened in ends (L18, points 11 and 12), or its binding
     ends.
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
   - on a read/write volume a higher data version is an ordinary change and
     becomes the last seen; one lower than was last seen when the call was
     sent revokes. On a read-only or backup volume any other data version
     revokes;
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
   and ends the old one's cookies. C22, points 6 and 7 stand as written.
7. **Nothing crosses.** What a handle keeps is used only by operations on
   that handle. No lookup, other handle or other context finds it, and it
   never answers a request made under a credential. A descriptor that is
   passed on keeps the handle's authority and no more (C13, point 4): what
   comes through it is what its opener would get, unauthenticated.
8. **What needs no cell, and what needs no right.**
   - `release` and `release_directory` always succeed, on a revoked handle
     too, and send no call.
   - On a live handle, `commit` with nothing to store and `unsubscribe` are
     done locally: they ask for no admission, send no call, and do not fail
     because the cell is out. On a revoked handle they fail, as every handle
     operation does (C13, point 2).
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
    can repeat every compared value, and a completed release that left the
    open object's data version alone is not detected
    (volume-incarnation.md, Q2 and Q8). No IronAFS text claims more.
11. **Working: the location is held for at most ten seconds.** A handle may
    send its calls by the location reply it last compared, for no longer
    than ten seconds and not past the first call that fails; then it asks
    again and compares (point 4). A call that is answered with an abort to
    be retried at the same server (vl-fs-read.md, 5.9, R4 and the rows
    marked "as R4") has not failed until its retries end; the ten seconds run
    on through them. A routine refresh resolves the address of the serving site
    only. Revisit if: the lab or M2a's measurements show that a change of
    location is missed in a way that returns wrong data, or that a shorter
    or longer time serves users better.
12. **Working: another site of the same release may go on.** When its site
    fails, a handle on a read-only volume, for a file or a directory, goes
    on at another site that a fresh location reply names, if every compared
    value but the serving site is the handle's and no site in that reply
    carries a release mark: new release, old release or not released. The
    first reply from the new site must show the data version the handle last
    saw, or the handle is revoked (point 4). The new site is then the
    handle's serving site. Revisit if: the lab shows two unmarked sites that
    hold different releases (volume-incarnation.md, Q6).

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

**Unchanged,** and met as the points say: C13, points 1 to 3 and 5; C14,
point 3, whose last sentence point 2 repeats as firm; C15; C16, points 2 and
3; C18, points 1, 3 and 7; C19; C22; C25; L4; L5; L9; N3 to N5; O22; and
ADR 0012, whose refusal ends, by its own words, when this ADR is accepted.

### Specification items

None is decided here. Each is written and reviewed in a change of its own,
with acceptance cases that are shown failing on a planted fault first, and
until a page has its item its refusal stays.

| Item | Page | What it must say and test |
|---|---|---|
| H1, the evidence | volume-incarnation.md, 5.4 | which values the handle keeps and what counts as a difference, the data version included (C25, point 4); the hold of point 11; the sites of point 12. Cases, between two reads and between two pages: a move; a new id; a release seen in progress; a completed release that changed the object, and one that did not (not detected, stated); a lower data version; another kind. The ten seconds pass; a call fails; a retried abort. A site fails and another goes on; one site is marked; the new site has another data version. A revoked handle stays revoked |
| H2, the calls | vl-fs-read.md, 5.4, 5.6, 5.7 and 5.9 | that a fetch is sent without a status call before it and its own status record decides; what each operation sends; that a held location reply never enters the location cache (5.6, point 3); that a routine refresh resolves the serving site only (5.4, point 11). Cases: a right taken away, left undecided, gained; replies of two versions in one read; another request finds no held location |
| H3, the listing | vfs-contract.md, 5.5 and 5.9 | when the snapshot is fetched, the bound on its decoded size and the account it is charged to (C27, point 4), the rewind, what a page's submission compares. Cases: one page; a second request while the directory changes; a page with the grant gone; a rewind to cookie 0, then an old cookie; a listing over the budget (busy); another handle's cookie; a lookup answered from a snapshot (planted) |
| H4, the open and the end | namespace.md, 5.6.2 and 5.6.4, Q15 | the open's order, the revocations of point 2, the operations of point 8. Cases: each refusal of admission before the open, and each revocation of point 2 after it; a login in the middle of a read; an open for attributes, then a read; `fstat` and `seek`; `commit`, `unsubscribe` and release while the cell is out, and on a revoked handle; `create` and `subscribe` refused; a passed file and a passed directory |
| H5, the fence | callbacks.md, 5.6 | the fence of replies that are never cached, and of the snapshot. Cases: a break of the object, and a suspend, while its reply is in flight (not served); a change of the local volume epoch alone (served); a break after the snapshot is held (the listing goes on, under a fresh grant) |
| H6, the pages | the Linux layer's specification | the drop of pages at revocation (point 9), with its case |

## Consequences

- A caller without a login can open, read and list in a cell that allows
  it, once the items are in. A real cell also waits for the rights bits and
  the site flags (vl-fs-read.md, Q7 and Q8), and programs for C15's gate.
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
  larger fetches, readahead and cache are not to be had here, and a second
  read costs the same again.
- **A volume that changes under an open file.** A move, a new id or a
  release seen in progress revokes the handle within ten seconds or at the
  first failed call. A release that changed the open object revokes it at
  the next operation. One that completed between two location replies and
  left the object alone goes unnoticed, and the handle reads on in an
  unchanged object. The program gets an error; nothing reopens the file for
  it, and a mapped program may be killed by a fault. A handle with a login
  compares only when its context fetches a new location entry.
- **SMB change notification** is refused, so a program there has to list
  again to see a change.
- **Memory.** An open directory holds its decoded listing, of a directory
  of up to 2 MiB, charged to its opener. Over the budget the listing is
  refused as busy.
- **Residuals:** the three under O23 above, with what was true before:
  nothing read without a login is authenticated. The limit of point 10 is
  the incarnation specification's and holds with a login too. The
  administrator's guide states them (O23, rule 3).
- At acceptance: C20 and the notes of O23 and C13 are changed, ADR 0012 gets
  a note, and the sweep is run and listed below.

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
  fails whenever its directory changes; C22, point 7 (Firm) needs an
  exception; and it is a third use of SHA-256 beside the two that C5, point
  1 allows. The version alone would show a listing mixed from two
  directories as one.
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
the design decision...". So the author chooses a design, a seat of another
family attacks it, and the controller settles it from both. Until then the
status is proposed. The author of the first two texts is
`claude-code:claude-mythos-5-2`.

**The first draft,** `b8c8d09a`: files compared at every operation with
three calls for each read, a kept listing, no firm point named as changed.

| Round | Revision | Seat | Verdict |
|---|---|---|---|
| 1 | `b8c8d09a` | `gemini:gemini-4-neon-high`, Antigravity CLI | FAIL 3/7/2 |
| 2 | `f9ab306c` | `gemini:gemini-4-neon-high`, Antigravity CLI | FAIL 3/4/1, "stand with named changes" |

Each finding was checked at its source. Dispositions of round 1:

1. O23 changed without being named (blocker): confirmed; O23 is named. The
   restore limit is not listed there: it is not an adversary's, and holds
   with a login.
2. No admission after the open (blocker): confirmed; point 2.
3. Mapped files and programs promised (blocker): confirmed; point 9. That
   one context's fault could be served from another's pages is C15's
   existing gate, not a leak this ADR adds.
4. Everyday operations (major): confirmed; points 6 and 8. A poll is no
   operation of the contract, and nothing is decided for it.
5. Citations (major): partly refuted. The error name and the case cited
   exist in the change that follows ADR 0012, not in this branch's base. The
   text now cites what the base has, and states the order of landing.
6. Side effects and tests (finding 9, major): partly refuted. A variant memo is never
   shared with another context (vl-fs-read.md, 5.6, point 2), and the AFS
   identity is part of a context's key (C40, point 3), so it does not
   follow a caller into a login. It also arises with no handle at all. The
   tests are the items' now.
7. Findings 6 to 8 and 10 to 12, confirmed and fixed: one site of several (major; point 12), cost (major;
   points 3 and 11), the summary (major), scope (major), wording and length
   (minor).

**Round 2.** All eight findings were confirmed at their sources, and the
controller settled the choices. Fix round 2, in one commit, not yet
verified. In brackets, where the defect came from and its kind.

1. A completed release is not seen by location replies, which the text
   promised (blocker; fix round 1; false claim): points 4 and 10 and every
   place that promised it. On a read-only volume the data version must not
   change.
2. Point 12 let the serving site change and point 4 did not; the data
   version was compared but not kept (blocker; fix round 1; contradiction):
   points 4 and 12.
3. Point 8 let `commit` and `unsubscribe` succeed on a revoked handle
   against C13, point 2, and clashed with point 2 (blocker; fix round 1;
   unnamed change of a firm point): C13, point 2 is kept whole; C13, point
   4 is named.
4. C20's trigger could not fire for file data (major; first draft; rule):
   its old words are quoted, and it says what keeping file data needs.
5. Three revocations were missing (major; fix round 1; omission): point 2.
6. Opens for attributes were refused by points 1 and 3, and `subscribe` was
   not decided (major; fix round 1; contradiction and omission): points 1
   and 3, and "Scope". No firm point asks for `subscribe`.
7. Costs and cases (major; fix round 1; figures and omissions): "Cost",
   point 11, H1 to H5.
8. Wording (minor; fix round 1): points 7 and 9, O23's case against, and an
   alternative that was only history is gone.

The backup volume in point 4, and "not released" as a mark in point 12, are
the author's readings, for the verification to attack. The author of this
fix round is `claude-code:claude-opus-5-6`.

**The sweep** is run when the status changes, and listed here: `docs/` for
C20, O23, C13, point 4, Q15, "not supported" beside an open, "until the ADR
on such opens", volume-incarnation.md 5.4 and callbacks.md 5.6, with every
file that states an old rule read in full.
