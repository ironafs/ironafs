<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0013: Opening files and directories without a login

Status: proposed (2026-12-24). Raised in issue #80, as question Q15 of the
[namespace specification](../specs/namespace.md), which
[ADR 0012](0012-authority-on-a-path-under-afs.md) left to an ADR of its
own. Class S. Not accepted: one review round is recorded, and the design is
not yet settled (Review). If accepted it partly supersedes one firm point,
O23 of [ADR 0004](0004-architecture.md), and amends one working point, C20.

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
  Linux and through SMB. A read costs one request, as with a login, but
  nothing is faster the second time. When a volume moves or is released
  under an open file, the next read fails as stale; the program is not
  rescued, and the user runs it again. When one of several servers of a
  read-only volume fails, reading goes on at another.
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
  A restore that repeats every value the client compares is not seen.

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
   carries the compared values; a file-service reply carries none. No value
   is known to tell a restore in place
   ([volume-incarnation.md](../specs/volume-incarnation.md), 5.4 and 5.7).
   A handle with a login is routed by a location entry its context keeps,
   and goes on at another site of that entry without a new comparison (its
   Q11).
5. **A listing needs several requests,** and C22, point 7 (Firm) has it
   continue from a snapshot that belongs to its handle, under a current
   grant.
6. **Mapped files.** On Linux every open uses direct I/O (L5). Shared
   mappings are refused, and private ones, so also running a program, work
   only on a kernel where the mapping gate passed (L4, point 2; C15, point
   5). Pages already in a live mapping stay readable after a revocation
   (C15, point 2).
7. **A request passes its cell's admission each time** (N3, N4; namespace
   specification, 5.6.2, point 3), and a change of policy retires a
   context's generation (C18, point 7).

## Decision

**Scope.** These rules are for a front end that tells one open from
another: the Linux layer and the SMB front end. Where a layer cannot (C13,
point 3; L9), an open without a login stays refused until that layer has a
decision of its own. They cover opens for reading and for attributes. A
`create` without a login stays refused until writes are specified.

A **handle without a login** is a handle on an object in a cell, opened for
a caller whose context there has no credential, where the cell's admission
allows it. The handle on the dynamic root is ADR 0012's, not this.

Points 1 to 10 are **Firm**, as security invariants. Points 11 and 12 are
**Working**.

1. **Opened as every handle, bound as C13, point 1 says.** The path is
   proven, the cell admits the request, and the server's status reply to
   this caller in this request grants what the open mode asks. An undecided
   right refuses the open (ADR 0012, decision 4).
2. **Admission at every operation.** An operation on the handle passes the
   cell's admission as it is at that moment, before it sends a call or
   returns anything. The handle is revoked when the cell is refused or its
   policy no longer allows unauthenticated access, when the marker store
   cannot be read (N4, point 10), when a login becomes expected of its
   opener or its opener gets a credential in the cell, when its opener's
   logon ends (ADR 0012, decision 1, point 6), and when its binding ends.
3. **The right is the server's, each time.** An operation is allowed only
   if the open established its right and the status record in the
   operation's own reply grants it. A right gained since the open adds
   nothing. If that record denies the right or leaves it undecided, the
   operation is refused and nothing of the reply is served. No kept value
   ever stands for a right.
4. **Kept values are compared.** For itself alone, until it is released or
   revoked, the handle keeps its open mode, the rights its open
   established, the object's key and kind, and the evidence of the volume's
   incarnation that its own calls observed. A reply that differs from them
   revokes the handle before anything of it is served.
5. **File data is never kept.** Every byte a read returns was fetched by
   that read's own request, and the bytes of one reply are of one version.
6. **A listing is one snapshot, held by its handle.** It is fetched whole,
   from one version of the directory, by the handle's own request, and is
   held under the handle's context and generation, outside every cache.
   Every page needs points 2 and 4 and the handle's own fresh grant to list
   the directory. A listing begun again at the start takes a new snapshot
   and ends the old one's cookies. C22, points 6 and 7 stand as written.
7. **Nothing crosses.** What a handle keeps is read by no other request,
   handle, context or user, is found by no lookup, and never answers a
   request made under a credential. A descriptor that is passed on keeps
   the handle's authority and no more (C13, point 4): what comes through it
   is what its opener would get, unauthenticated.
8. **Closing never needs the cell.** Release, the commit of a handle with
   nothing to store, and the end of a subscription send no call and do not
   fail because a cell is out or the handle is revoked. `fstat` and a seek
   are answered from the operation's own fresh status reply, under points 2
   and 4; they need no right beyond the server's answering this caller.
9. **Mappings get no promise of their own.** What is mapped or run follows
   C15 and L4, behind their gate. When the handle is revoked, a login
   included, the layer asks the kernel to drop the file's pages (L4, point
   2). Pages already in a live mapping stay readable to it until it is
   unmapped (C15, point 2): a program started without a login goes on
   running on what it has mapped.
10. **What this does not give.** The comparisons show a change that honest
    replies show. They authenticate nothing, and a restore or a volume made
    anew can repeat every compared value. No IronAFS text claims more.
11. **Working: the location is held for at most ten seconds.** A handle may
    send its calls by the location reply it last compared, for no longer
    than ten seconds and not past the first call that fails; then it asks
    again and compares (point 4). Revisit if: the lab or M2a's measurements
    show that a change of location is missed in a way that returns wrong
    data, or that a shorter or longer time serves users better.
12. **Working: another site of the same release may go on.** When its site
    fails, a handle on a read-only volume goes on at another site that a
    fresh location reply names, if that reply's compared values are the
    handle's and no site of the volume is marked as in a release. The
    file's data version must then be the one the handle last saw; if not,
    the handle is revoked. Revisit if: the lab shows two unmarked sites
    that hold different releases (volume-incarnation.md, Q6).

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
  buy a usable listing and one call for each read in place of three.
- What an attacker gains: time. A forged reply already decides what its own
  request returns. Now it can outlast that request, inside one handle of
  one user, bounded by the handle's life (1) or ten seconds (2).
- The strongest case against: C20's merit was that a forgery died with its
  request, and a rule that simple cannot be got wrong. These three add state
  that a later change could let leak, and (2) is a saving, not a need.

**C20 (Working), amended in place.** Its points and trigger then read:

> 1. Data from an unauthenticated call lives only in that request's buffers:
>    no cache entry, no shared fetch, no reuse. The one exception is what
>    ADR 0013 lets a handle opened without a login hold for itself: the
>    values it compares, the location it was last sent by, and a directory
>    handle's own snapshot of its listing.
> 2. Anonymous reads therefore fetch every time.
>
> Revisit if: measurements of anonymous reads of public cells show the
> refetch cost matters to users, and a design is shown that keeps C19 and
> ADR 0013, points 3, 5 and 7.

**Unchanged,** and met as the points say: C13, points 1 to 4; C14, point 3,
whose last sentence point 2 repeats as firm; C15; C16, points 2 and 3; C18,
points 1, 3 and 7; C19; C22; C25; L4; L5; L9; N3 to N5; O22; and ADR 0012,
whose refusal ends, by its own words, when this ADR is accepted.

### Specification items

None is decided here. Each is written and reviewed in a change of its own,
with acceptance cases that are shown failing on a planted fault first, and
until a page has its item its refusal stays.

| Item | Page | What it must say and test |
|---|---|---|
| H1, the evidence | volume-incarnation.md, 5.4 | which values the handle keeps and what counts as a difference, with the kind and a lower data version (C25, point 4); the hold of point 11; the sites of point 12. Cases: a move, a release and a new id between two reads and between two pages; a site that fails; a revoked handle stays revoked |
| H2, the calls | vl-fs-read.md, 5.6 and 5.7 | that a fetch is sent without a status call before it and its own status record decides; what each operation sends. Cases: a right taken away, a right left undecided, a right gained, replies of two versions in one read |
| H3, the listing | vfs-contract.md, 5.5 and 5.9 | when the snapshot is fetched, the bound on its decoded size and the account it is charged to (C27, point 4), the rewind, what a page's submission compares. Cases: one page; a second request while the directory changes; a page with the grant gone; another handle's cookie; a lookup answered from a snapshot (planted) |
| H4, the open and the end | namespace.md, 5.6.2 and 5.6.4, Q15 | the open's order, the revocations of point 2, the operations of point 8. Cases: each refusal of admission, before and after the open; a login in the middle of a read; a close while the cell is out; a passed descriptor |
| H5, the fence | callbacks.md, 5.6 | the fence of replies that are never cached, and of the snapshot |
| H6, the pages | the Linux layer's specification | the drop of pages at revocation (point 9), with its case |

## Consequences

- A caller without a login can open, read and list in a cell that allows
  it, once the items are in. A real cell also waits for the rights bits and
  the site flags (vl-fs-read.md, Q7 and Q8), and programs for C15's gate.
- **Order.** The items are written against the change that makes the
  specifications follow ADR 0012 (#80), which this branch does not hold.
  That change lands first; then this ADR; then the items.
- **Cost.** After the open (a location call and a status call), a read is
  one fetch, and a location call at most every ten seconds; where a server
  is named by identity, that call brings up to eight address calls. A
  listing is one fetch of the directory (two if it is over 1 MiB), and one
  status call for each later page. A sequential read of 1 GiB in requests
  of 128 KiB, the size assumed while the Linux layer asks for no larger
  ones (fuse-codec.md, 5.5), is 8193 fetches and a few dozen location
  calls: at a round trip of 50 ms about seven minutes of waiting
  for replies alone. The first draft's rule, three calls for each read,
  would be 24,581 calls. A second read costs the same again.
- **A volume that changes under an open file.** A move, a release, or a new
  id revokes the handle within ten seconds or at the first failed call. The
  program gets an error; nothing reopens the file for it, and a mapped
  program may be killed by a fault. A handle with a login is less exposed:
  it compares only when its context fetches a new location entry.
- **Memory.** An open directory holds its decoded listing, of a directory
  of up to 2 MiB, charged to its opener. Over the budget the listing is
  refused as busy.
- **Residuals:** the three under O23 above, with what was true before:
  nothing read without a login is authenticated. The limit of point 10 is
  the incarnation specification's and holds with a login too. The
  administrator's guide states them (O23, rule 3).
- At acceptance: C20 and O23's note are changed, ADR 0012 gets a note, and
  the sweep is run and listed below.

## Alternatives considered

- **Keep refusing.** No anonymous read, and M2a has no goal.
- **Bind the handle to less** (the brief's option (b)): drop the rights at
  open, the incarnation, or both. Either supersedes C13 for no saving; the
  first lets a right gained later add to a handle, the second reads a moved
  or restored volume uncompared.
- **A digest in place of the snapshot** (option (a), which the namespace
  specification recommended). It holds some tens of octets where the
  snapshot holds the listing, serves nothing that was kept, and after a
  forger has left, the next page fails instead of continuing the forgery.
  Against it: every page fetches the whole directory, so a large listing
  costs the square of its size; a listing fails whenever its directory
  changes; C22, point 7 (Firm) needs an exception; and it is a third use of
  SHA-256 beside the two that C5, point 1 allows. The same with the
  version alone would show a listing mixed from two directories as one.
- **Ask for the location at every operation.** It adds a call to every
  read, 8193 for the gigabyte above, on a public cell's location servers.
  It buys two things: a forged location dies with its request, and an
  honest move is seen at once instead of within ten seconds. The forger who
  is still on the path loses nothing by it.
- **Hold the location until a call fails,** with no time limit. One forged
  reply would then steer a handle for as long as it is open.
- **A status call before each fetch.** A third call for each read. It only
  spares the server sending bytes it would refuse anyway; the right is
  decided by the same record in either reply.
- **Stay at the site of the open.** A long read or compile on a replicated
  public volume would fail when one server does, which replication exists
  to prevent, and a handle with a login does not fail there.
- **Keep a file's bytes in its handle.** A cache under another name.
- **Put the mechanism here.** ADR 0012's first design did, and did not
  converge.

## Review

**Who decides.** The owner delegated this design decision on 2026-12-24:
"Well, why me decide, neon or mythos can research this better and then make
the design decision...". So the author chooses a design, a seat of another
family attacks it, and the controller settles it from both. Until then the
status is proposed. The author is `claude-code:claude-mythos-5-2`.

**The first draft,** `b8c8d09a`: files compared at every operation with
three calls for each read, a kept listing, no firm point named as changed.

| Round | Revision | Seat | Verdict |
|---|---|---|---|
| 1 | `b8c8d09a` | `gemini:gemini-4-neon-high`, Antigravity CLI | FAIL 3/7/2 |

Each finding was checked at its source. Dispositions:

1. O23 changed without being named (blocker): confirmed. O23 is named, with
   its words. The restore limit is not listed there: it is not an
   adversary's, and holds with a login.
2. No admission after the open (blocker): confirmed; point 2.
3. Mapped files and programs promised (blocker): confirmed against L4,
   point 2 and C15; point 9, and no promise in the text. That one
   context's fault could be served from another's pages is C15's existing
   gate, not a leak this ADR adds.
4. Everyday operations (major): confirmed; points 6 and 8. A poll is no
   operation of the contract, and nothing is decided for it.
5. Citations (major): partly refuted. The error name and the case cited
   exist in the change that follows ADR 0012, as the draft's Context said
   it read; they are not in this branch's base. The text now cites what
   the base has, and states the order of landing.
6. One site of several (major): confirmed; point 12, and the consequence
   no longer says a program reopens or that a login behaves the same.
7. Cost (major): confirmed; points 3 and 11, and the gigabyte figure. The
   old point 9, whose trigger could not fire, is gone.
8. The summary (major): confirmed; "In short" states every residual.
9. Side effects and tests (major): partly refuted. A variant memo is never
   shared with another context (vl-fs-read.md, 5.6, point 2), and the AFS
   identity is part of a context's key (C40, point 3), so it does not
   follow a caller into a login. It also arises with no handle at all, so
   it is not this ADR's; the sentence that claimed nothing else outlives a
   request is gone. The tests are the items' now, with the cases asked
   for.
10. Scope (major): confirmed; "Scope".
11. Wording (minor): confirmed; the digest's merits are stated, option (b)
    is taken apart, the snapshot is "outside every cache", and the bound
    is on the decoded listing.
12. Length (minor): confirmed; worked cases, tables and tests are out.

**The sweep** is run when the status changes, and listed here: `docs/` for
C20, O23, Q15, "not supported" beside an open, "until the ADR on such
opens", volume-incarnation.md 5.4 and callbacks.md 5.6, with every file
that states an old rule read in full.
