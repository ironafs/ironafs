<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0013: Opening files and directories without a login

Status: proposed (2026-12-24). Raised in issue #80, as question Q15 of the
[namespace specification](../specs/namespace.md), which
[ADR 0012](0012-authority-on-a-path-under-afs.md) left to an ADR of its
own; until this one is accepted such an open is refused as `not supported`.
Class S. Not accepted: thirteen review rounds are recorded, and the fixes
after them are not yet verified (Review). Accepting it changes nine points
of two earlier ADRs. Five are firm and are partly superseded: O23, C13,
point 4, C16, point 3 and C22, point 7 of [ADR 0004](0004-architecture.md),
and decision 2, point 3 of ADR 0012. Four are working points of ADR 0004,
rewritten where they stand: point 5 of C9, C20, point 5 of C25, and point 6
of O41.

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
another: the Linux layer, and the SMB front end once item H7 has settled its
file identities and its read size. Until then, and where a layer cannot tell
opens apart (C13, point 3; L9), an open without a login stays refused. The
rules cover opens for reading and for attributes, not `create`, which stays
refused.

A **handle without a login** is a handle on an object in a cell, opened for
a caller whose context there has no credential, where the cell's admission
allows it. The handle on the dynamic root is ADR 0012's, not this.

Points 1 to 10 are **Firm**, as security invariants. Points 11 to 13 are
**Working**.

1. **Opened as every handle, bound as C13, point 1 says.** The path is
   proven, the cell admits the request, and the server's status reply to
   this caller in this request grants what the open mode asks. An undecided
   right refuses the open (ADR 0012, decision 4). An open for attributes
   needs of the object itself only a valid status reply to this caller, which
   at submission, with its fence, stands where the object's grant would. The
   path to it needs every grant as before. Such an open gives no right to
   read or list.
2. **Admission at every operation.** Except as point 8 says, an operation
   on the handle passes the cell's admission as it is at that moment, before
   it sends a call or returns anything. The handle is revoked when:
   - the cell is refused, or its policy no longer allows unauthenticated
     access;
   - C18, point 7 retires the generation of its context, whatever the cause;
   - the cell gets another protocol identifier or another configuration
     generation, or its record cannot be read (N27, point 6);
   - the marker store cannot be read (N4, point 10);
   - a login becomes expected of its opener, or its opener gets a credential
     in the cell;
   - its opener's logon ends (ADR 0012, decision 1, point 6), the SMB
     session it was opened in ends (L18, points 5, 11 and 12), or its
     binding ends.
3. **The right is the server's, each time.** Except as point 8 says, an
   operation is allowed only if the open established its right and the
   status record in the operation's own reply grants it. The open mode and
   the rights at open are limits: a right gained since adds nothing. Where
   the record denies the right or leaves it undecided, that operation is
   refused and serves nothing; the handle and its other rights stay (C13,
   point 2). No kept value stands for a right.
4. **Kept values are compared.** For itself alone, until it is released or
   revoked, the handle keeps point 3's limits and the values it compares:
   the object's key, kind and last seen data version, and the evidence of
   the volume's incarnation that its own calls observed, the serving site
   and its release state included. A reply that differs from a compared
   value revokes the handle before anything of it is served. A location
   reply is compared before its sites are filtered (vl-fs-read.md, 5.4,
   point 11): it differs too if it no longer names the serving site for the
   handle's volume, or shows that site with flag bits that make it unusable.
   An abort is no such reply and never revokes: it ends one call (ADR 0006,
   decision 1, point 5), and whether the operation then repeats it, takes the
   older form or fails is for vl-fs-read.md, 5.9, within points 11 and 12.
   On a read-only or backup volume any other data version revokes. On a
   read/write volume a reply may show another one, if it is not lower than
   what was last seen when its call was sent. A higher one becomes the last
   seen; a lower one, as when replies overtake each other, does not.
5. **File data is never kept, and a read shows one version.** Every byte a
   read returns was fetched by that read's own request, and all are of one
   data version, across every fetch into which one read of the contract is
   split. If the parts differ and point 4 has not revoked the handle, the
   read begins again, once; then it fails as `stale`. On a read-only or
   backup volume a difference revokes, so nothing begins again. So that one
   read request of the operating system is one read of the contract, a front
   end that allows opens without a login uses a read size no larger than the
   contract's largest read, 1 MiB (vfs-contract.md, 5.2, point 3). A
   program's read that its kernel splits is several requests.
6. **A listing is one snapshot, held by its handle.** It is fetched whole,
   from one version of the directory, by the handle's own request, and is
   held under the handle's context and generation, outside every cache.
   Every page needs points 2 and 4 and the handle's own fresh grant to list
   the directory. A listing begun again at the start takes a new snapshot
   and ends the old one's cookies. If another version of the directory makes
   point 4 revoke the handle, its listing is over; else C22, points 6 and 7
   stand.
7. **Nothing crosses.** Only a handle's own operations use what it keeps.
   No lookup, other handle or other context finds it, and it
   never answers a request made under a credential. A descriptor that is
   passed on keeps the handle's authority and no more (C13, point 4): what
   comes through it is what its opener would get, unauthenticated.
8. **What needs no cell, and what needs no right.**
   - `release` and `release_directory` always succeed, on a revoked handle
     too, and send no call.
   - On a live handle, `commit` with nothing to store and `unsubscribe` are
     done locally, send no call, and do not fail because the cell is out.
     They have no grant. At their start and at submission the live handle,
     point 2's admission, the context and generation, the binding and the
     node's state are checked. When they hold, `commit` reports success, by the
     one exception that C9, point 5 gains below. Where any store is required,
     the server must have accepted it first.
   - `get_information` (`fstat`) and `seek` are answered from the
     operation's own fresh status reply, under points 2 and 4. They need no
     right beyond the server's answering this caller. At submission that
     reply, with its fence, stands where the grant would.
   - None of these answers is submitted once the binding has put a
     revocation of the handle into effect (C16, points 3 and 6). On a revoked
     handle all but the releases fail, as C13, point 2 has it.
9. **Mappings get no promise of their own.** What is mapped or run follows C15
   and L4, behind their gate. When the handle is revoked, the Linux layer asks
   the kernel to drop the file's pages (L4, point 2). If that fails, C15, point
   6 holds for the node, and it revokes every handle there, those of other
   contexts too. Pages in a live mapping stay readable until it is unmapped
   (C15, points 2 and 8): a program started without a login goes on running on
   what it has mapped.
10. **What this does not give.** The comparisons show a change that honest
    replies show. They authenticate nothing. A restore or a volume made anew
    can repeat every compared value. A completed release, or a backup volume
    replaced in place, that left the open object's data version alone is not
    detected (volume-incarnation.md, Q1, Q2 and Q8).
11. **Working: the location is held for at most ten seconds.** A handle may
    send its calls by the location reply it last compared for ten seconds on
    the boot clock, counted from the sending of that location call, and not
    past the first call that fails; then it asks again and compares (point
    4). Only the open may resolve other sites: a refresh resolves the
    serving site only. A call repeated at the same server, or in its older
    form (vl-fs-read.md, 5.9), has not failed until that ends. The hold and
    its resolved addresses end when the network or a discovery generation
    they were obtained under changes, a lifetime they rest on ends, or the
    clock is in doubt (C37, point 4). All this is checked before every send,
    a repeated one too. Revisit if: measurements show that a missed change
    of location returns wrong data, or that another time serves users
    better.
12. **Working: a handle stays at its site.** Its calls go only to the
    serving site it was opened on. When that site fails, its operations fail;
    the handle stays live, and works again when the site answers with the
    same compared values. A new open may choose another site. A refusal, as
    of a right or a missing object, is final for its operation. Revisit
    if: a value is found that shows two sites to hold one release, also when
    a release was completed between the two observations
    (volume-incarnation.md, Q6).
13. **Working: `subscribe` is refused** as `not supported`, after the checks
    that every handle operation gets. No callback promise is tracked for
    such a handle (C20), so a change made elsewhere could be missed. Revisit
    if: the SMB captures (L19, point 11) show that a target client needs it
    on a share read without a login, and a design keeps C19 and C20.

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
  1. a reply forged during the open can choose another object or volume, the
     values the handle compares, or which of the volume's servers it stays at
     (point 12), for instance by leaving the others out. That lasts until the
     handle is released or revoked, with no further forgery: its path is not
     proven again, and honest location replies can confirm the wrong volume,
     and a server that does hold the volume;
  2. a forged directory stays the listing of the handle that fetched it
     until that handle is released or revoked, or its listing begun again;
  3. a forged location or address reply can send one handle's calls to a
     server that no honest reply names, for up to ten seconds, also after
     the forger has left the path;
  4. a caller with a login who is passed such a descriptor reads
     unauthenticated data through it, and is not told.
- Reason: no anonymous open is possible without the first and the fourth;
  the second buys a usable listing, the third one call for each read in
  place of two. That the choice of server in the first lasts is the price of
  point 12. Were a handle free to move, one file could begin in the release
  that one server holds and end in another server's, and no compared value
  would tell. What happens at the one server stays under point 10.
- What an attacker gains: time. A forged reply already decides what its own
  request returns. Now it can outlast that request, inside one handle of
  one user, for the handle's life (1 and 2) or ten seconds (3).
- The strongest case against: C20's merit was that a forgery died with its
  request, and a rule that simple cannot be got wrong. The kept values,
  listing and location are state that a later change could let leak, and the
  location is a saving, not a need.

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

**C16, point 3 (Firm), partly superseded,** and with it **ADR 0012, decision
2, point 3 (Firm)**, for a handle opened without a login only.

- Old words: "the binding checks the reply's context, generation, grant and
  node state in the same step that writes it", and in ADR 0012: "A reply
  that used anything of a cell has no exception."
- New words: both points stay. The note under C16's heading gains, before
  its bracket closes: "Partly superseded by ADR 0013, for a handle opened
  without a login only: at point 3's last check a `commit` with nothing to
  store and an `unsubscribe` have no grant to compare. An open for
  attributes only, `get_information` (`fstat`) and `seek` have a status
  reply, fetched for that request and fenced, and the check takes it where it
  would take the object's grant (ADR 0013, points 1 and 8)." ADR 0012 gets a
  note that says the same of its sentence, directly under decision 2, point
  3; its Status line and its row in the [index](README.md) name the point.
- Reason: these answers rest on no right, so no grant for them exists. Every
  other part of the check stays, the grants on the path included. A read, a
  listing, and an open for either have no exception.

**C22, point 7 (Firm), partly superseded,** for a handle opened without a
login only.

- Old words: "Resuming an enumeration needs a current rights grant on the
  live directory (point 6); the cookie is checked against the handle's own
  snapshot, not against the directory's live version."
- New words: the point stays, and the note under C22's heading gains, before
  its bracket closes: "Partly superseded by ADR 0013, for a handle opened
  without a login only: point 7 holds for as long as the handle is live, and
  some changes of the directory end that. ADR 0013, point 4 revokes the
  handle when a reply shows another data version on a read-only or backup
  volume, or, on a read/write volume, one below what the handle had last seen
  when it sent the call. Its snapshot goes with it, and no cookie is good
  after that."
- Reason: on a read-only or backup volume a changed version means that the
  volume's content was replaced, and for a finished release it is the only
  sign. The new words refuse more, never less.

**C9, point 5 (Working), amended in place,** for a handle opened without a
login only.

- Old words: "A commit reports success only when the server has accepted the
  store (point 1)."
- New words: the same, and after them: "There is one exception. On a
  live handle opened without a login, a commit may have no store to perform;
  it then sends the server nothing, and succeeds if the checks of ADR 0013,
  point 8 pass. Where a store is required, on such a handle too, no commit
  succeeds before the server has accepted it."
- Its trigger gains, before the full stop: ", or that a handle opened without
  a login can come to need a store, or that a commit owes the server something
  besides the store."
- Reason: the rule keeps a program from being told that its data is safe
  when it is not. A commit with no store to perform has no such data. Read as
  it stands, the rule would make it fail on every handle that this ADR adds.

**O41, point 6 (Working), amended in place,** because it states the same rule
in words of its own.

- Old words: "A commit reports success only when the server's store commits
  (C9, point 5), never because the data is in the journal."
- New words: the same, and after them: "The one exception is that of C9,
  point 5: a commit with no store to perform, on a live handle opened without
  a login. Where a store is required, the server's store must commit there
  too."
- Its trigger gains, before the full stop: ", or C9, point 5 changes which
  commits succeed without a store."
- Reason: left alone, it would still refuse what C9, point 5 now allows. The
  journal's part of the rule does not change: such a handle writes no journal
  record.

**C20 (Working), amended in place.** Old words: "Revisit if: measurements of
anonymous reads of public cells show the refetch cost matters to users, and
a design is shown that keeps C19." and "1. Data from an unauthenticated call
lives only in that request's buffers: no cache entry, no shared fetch, no
reuse. 2. Anonymous reads therefore fetch every time." New words:

> 1. Data from an unauthenticated call lives only in that request's buffers:
>    no cache entry, no shared fetch, no reuse. The one exception is what
>    ADR 0013 lets a handle opened without a login hold for itself: its
>    limits, the values it compares, the location it was last sent by, and a
>    directory handle's own snapshot of its listing.
> 2. Anonymous reads therefore fetch every time.
>
> Revisit if: measurements of anonymous reads of public cells show the
> refetch cost matters to users, and a design is shown that keeps C19 and
> ADR 0013, points 3 and 7. Keeping file data also needs a decision that
> supersedes ADR 0013, point 5.

**C25, point 5 (Working), amended in place,** for every layer.

- Old words: "An incarnation change invalidates the volume's handles,
  directory snapshots and Windows identities, and quarantines its pending
  journal records for explicit recovery (C28, point 3; C29)."
- New words: the same, and after them: "When a handle opened
  without a login sees such a change, the change itself ends that handle and
  its snapshot (ADR 0013, points 4 and 7). It does not by itself end the
  volume's other handles, their snapshots or the Windows identities, and it
  quarantines no journal record. What every revocation brings still follows:
  the file's pages are purged (C15, point 2; L4, point 2), and if the purge
  fails, C15, point 6 and C24, point 6 apply, which revoke every handle on
  that node."
- Its trigger gains, before the full stop: ", or measurements show that a
  handle opened without a login misses, at its own next location reply, a
  change that another handle on the volume saw, or a location reply obtained
  without a login becomes authoritative evidence as C24, point 1 defines it,
  so that what one handle saw could count for others."
- Reason: what such a handle saw is unauthenticated and its own. Each other
  handle compares for itself, at its own next location reply. A failed purge
  is another matter: it is the client's own evidence about pages that all
  handles on the node share.

ADR 0012's refusal of such opens ends, by its own words, when this ADR is
accepted.

### Specification items

None is decided here. Each is written and reviewed in a change of its own,
with acceptance cases that are shown failing on a planted fault first, and
until a page has its item its refusal stays.

| Item | Page | What it must say and test |
|---|---|---|
| H1, the evidence | volume-incarnation.md, 5.4 and 5.6, point 1 | which values are compared and what counts as a difference, the data version included (C25, point 4); the hold of point 11; the one site of point 12. Cases, between two reads and between two pages: a move; a new id; a release seen in progress; a completed release that changed the object, and one that did not (not detected, stated); a backup volume replaced in place, with the object's data version changed (revoked) and equal (not detected, stated); a data version below the one last seen when the call was sent (revoked); another kind; a location entry that has lost the serving site but still lists another (revoked); a serving site whose flags say old release or not released, or make it unusable (revoked, also when no usable site is left). On a read/write volume, two calls sent while version 40 is the last seen: 42 is answered first and becomes the last seen, then 41 arrives, is served, and 42 stays the last seen; a third call, sent after that, is answered with 41 (revoked). The ten seconds pass, also between a call and its repetition; a call fails; the network, the resolver's view or the clock changes within the hold (nothing more is sent by it). The site fails while another would answer: the other is never asked, the handle works when its site is back, and is revoked if the site came back with another value. A revoked handle stays revoked |
| H2, the calls | vl-fs-read.md, 5.1.4, point 6, 5.4, 5.6, 5.7 and 5.9 | that a fetch is sent without a status call or a grant before it, and its own status record decides; that with no planning record the asked range is sent, the kind comes from the handle, and the length and size rules of 5.4, point 9 use the reply's record alone; point 5's rule across the fetches inside one contract read; that an abort ends a call, and 5.9 decides for the operation; what each operation sends; which rows of 5.9 repeat a call at the same site, and that none tries another; that a held location never enters the location cache (5.6, point 3); that any refresh for an open handle resolves the serving site only, after point 4's comparison (5.4, point 11). Cases: a right taken away, left undecided, gained, each followed by an operation that still succeeds on the same handle; one contract read made of two fetches whose replies show two versions, the later one higher, on a read/write volume (begun again once, then `stale`) and on a read-only and a backup volume (revoked, nothing sent again); R6 for the preferred fetch of a range that the older form can carry (the older form completes the read); R2, then an answer at the same site (the read succeeds); R8, R21 and R22 while a second site would succeed (refused, the handle live); another request finds no held location |
| H3, the listing | vfs-contract.md, 5.5 and 5.9; namespace.md, 5.6.2, point 6 and row V8 | when the snapshot is fetched, the bound on its decoded size and the account it is charged to (C27, point 4), the rewind, what a page's submission compares. Cases: one page; a directory that changes before its second page is asked for, and one that changes while that request is in flight, each on a read/write volume (the listing goes on from its snapshot) and on a read-only and a backup volume (revoked by the reply that shows it); a page with the grant gone; a rewind to cookie 0, then an old cookie; a listing over the budget (busy); another handle's cookie; a lookup answered from a snapshot (planted) |
| H4, the open and the end | namespace.md, 5.6.2, 5.6.4, section 8 and Q15; vfs-contract.md, 5.5, 5.9 and 5.12, point 6, which asks for a server's acceptance also where nothing is stored, and the places there that quote or test C9, point 5 | the open's order, the revocations of point 2, the operations of point 8 and their check at submission; residual 1, the choice of the serving site included, in the threat table, which now limits a forged choice to one request. Cases: each refusal of admission before the open, and each revocation of point 2 after it; a login in the middle of a read, and one after the start of a `commit`, an `unsubscribe`, an `fstat`, a `seek` and an open for attributes, where the binding has put the revocation into effect when the answer comes to be submitted (none is answered as a success; the other order is C16, point 6's own case); an open for attributes of an object whose mask grants nothing (it succeeds), then a read (refused); the same open with a grant on its path missing (refused); `commit` with nothing to store, `unsubscribe` and release while the cell is out (they succeed and send no call); a planted `commit` with something to store (no success before the server accepts it); `commit` and `unsubscribe` with the marker store or the cell's record unreadable (they fail); on a revoked handle, `subscribe` and `unsubscribe` fail by the ordinary checks and release succeeds, which corrects the namespace case that has `unsubscribe` complete after a reload; `create`, and `subscribe` on a live handle, refused; a passed file and a passed directory |
| H5, the fence | callbacks.md, 5.4, point 6 and 5.6 | the fence of replies that are never cached, and of the snapshot. That a break which names any file of a volume known to be read-only or backup raises that volume's break counter, whether or not a promise is held, so that every call in flight on the volume is fenced. The page lacks this for calls with a login too. It must close the gap for every call, in a change of its own, before opens without a login are built. Cases: a break of the object, a break of another file of the same read-only volume and of the same backup volume, and a suspend, each while the reply is in flight (not served); a change of the local volume epoch alone (served); a break after the snapshot is held (the listing goes on, under a fresh grant) |
| H6, the pages | the Linux layer's specification | the drop of pages at revocation and a drop that fails (point 9), with a case for each |
| H7, the gate for SMB | volume-incarnation.md, 5.6, point 3; the SMB front end's specification | the limit of point 5: the front end offers its clients no read size over 1 MiB. Then the open question: how the evidence that one handle keeps for itself relates to the context's local volume epoch, which is part of the file identity that SMB shows (N38, point 8). Two anchors of one live object must show one identity, and an observed change must not leave an old identity on a new object, while point 7 holds. Cases: the read size offered to a client that asks for more; one file opened through two anchors in one context; two handles, one of which sees a move |

## Consequences

- A real cell also waits for the rights bits and the site flags
  (vl-fs-read.md, Q7 and Q8), and running a program for C15's gate.
- **Order.** The items are written against the change that makes the
  specifications follow ADR 0012 (#80), which this branch does not hold.
  That change lands first; then this ADR; then the items.
- **Cost.** After the open, a read is one fetch. A location call comes at
  most every ten seconds, also during a long listing, with one address call
  where the serving site is named by identity; only the open may resolve up
  to eight. A listing is one fetch of the directory (two
  if it is over 1 MiB), and one status call for each later page, the empty
  last one included. A sequential read of 1 GiB in requests of 128 KiB, the
  size assumed while the Linux layer asks for no larger ones (fuse-codec.md,
  5.5), is 8192 fetches; with the 1 MiB requests of C36, point 5 it would be
  1024. A program that reads on until it is told of the end causes one more.
  How long that takes is not measured: a full reply of either size is larger
  than the receive window (rx.md, 5.2), so it takes several round trips. A
  login's readahead and cache are not to be had here, and a second read
  fetches everything again.
- **A volume that changes under an open file.** When a handle is revoked the
  program gets an error; nothing reopens the file for it, and a mapped program
  may be killed by a fault. If the kernel does not drop the file's pages, other
  programs that have the file open lose it too (point 9). A listing of a
  read-only directory that a release changed ends in the same way. A completed
  release, or a backup volume replaced in place, that left the object alone
  goes unnoticed (point 10). A handle with a login compares only when its
  context fetches a new location entry.
- **A server that fails, or is taken away.** A program that reads from a
  replicated volume gets errors until that server is back with the same
  compared values (point 12), though another could serve it, and has to open
  the file again to use the other. If the location reply no longer names that
  server for the volume, the handle is revoked.
- **SMB** waits for H7, and its reads stay at 1 MiB or less. Change
  notification there is refused after it too, so a program has to list again
  to see a change.
- **Memory.** An open directory holds its decoded listing, of a directory
  of up to 2 MiB, charged to its opener. Over the budget the listing is
  refused as busy.
- **Residuals:** the administrator's guide states the four under O23 above
  and the limit of point 10, which holds with a login too (O23, rule 3).
- **Calls with a login** have the gap that H5 names today. Its repair in
  callbacks.md does not wait for this ADR.
- At acceptance O23, C13, C16 and C22 get their notes, and ADR 0012 its own.
  C9, C20, C25 and O41 get their new words and triggers, and the pages that
  quote any of these follow.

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
  on a public cell's location servers. A forged address would die with its
  request, and an honest move be seen at once. A server chosen by a forgery
  at the open would stay all the same (point 12). The forger who is still on
  the path loses nothing by it.
- **Hold the location until a call fails,** with no time limit. One forged
  reply could then keep a handle at a server that no honest reply names, for
  as long as it is open.
- **A status call before each fetch.** The right is decided by the same
  record in either reply, so it only spares bytes that would be refused.
- **Go on at another site when one fails.** It keeps a long read of a
  replicated volume alive. But no known value shows that two sites hold one
  release, so equal values and an equal data version could join the bytes of
  two releases in one file; and replies of the old site would need an order
  against those of the new one.
- **Keep a file's bytes in its handle.** A cache under another name.

## Review

**Who decides.** The owner delegated this design decision on 2026-12-24:
"Well, why me decide, neon or mythos can research this better and then make
the design decision...". So the author chooses a design, a seat of
another family attacks it, and the controller settles it from both. Until
then the status is proposed. Authors: `claude-code:claude-mythos-5-2` of the
first two texts, `claude-code:claude-opus-5-6` of the later fixes.
Words that the reviewers `gemini:gemini-4-neon-high` and `codex:gpt-6.3-astra`
had proposed stood in earlier revisions, and were written anew after round 11
(below).

**The first draft,** `b8c8d09a`: files compared at every operation with
three calls for each read, a kept listing, no firm point named as changed.

Rounds 1 to 4 were `gemini:gemini-4-neon-high`, effort high, Antigravity
CLI, and so were rounds 6, 7, 11 and 13; rounds 5, 8, 9 and 10 were
`codex:gpt-6.3-astra`, effort xhigh, Codex CLI, and round 12 was
`codex:gpt-6.2-sol`, effort xhigh, by the same route. Counts are blockers,
majors and minors.

| Round | Revision | Verdict |
|---|---|---|
| 1 | `b8c8d09a` | FAIL 3/7/2 |
| 2, fix round 1 | `f9ab306c` | FAIL 3/4/1, "stand with named changes" |
| 3, fix round 2 | `71392d77` | FAIL 1/4/3, "accept with named changes" |
| 4, fix round 3 | `a0aa06e4` | PASS 0/0/2, "accept" |
| 5 | `f6e34a3a` | FAIL 2/10/3, "accept with named changes" |
| 6, fix round 4 | `7934714c` | FAIL 0/5/1 |
| 7, fix round 5 | `3970a619` | PASS 0/0/0 |
| 8, fix rounds 4 and 5 | `3970a619` | FAIL 0/3/6 |
| 9, fix round 6 | `866f1fd5` | FAIL 0/1/4 |
| 10, fix round 7 | `43f6f77a` | FAIL 0/2/3 |
| 11, fix round 7 | `43f6f77a` | PASS 0/0/0 |
| 12, fix round 8 and the rewording | `c7b11a48` | FAIL 0/3/4 |
| 13, fix round 8 and the rewording | `c7b11a48` | FAIL 0/0/1 |

**Round 1.** Ten findings were confirmed and fixed: O23 named as changed,
admission at every operation (point 2), no promise for mapped files (point
9), everyday operations (points 6 and 8), one site of several (point 12),
cost (points 3 and 11), the summary, the scope, wording and length. Two were
partly refuted. Citations: the error name and the case cited exist in the
change that follows ADR 0012, not in this branch's base, so the text cites
the base and states the order of landing. Side effects: the variant memo was
judged safe because no other context shares it, which round 5 corrected; the
AFS identity is part of a context's key (C40, point 3), so it does not
follow a caller into a login.

**Round 2.** All eight findings were confirmed; seven came from fix round 1.
The answers: a completed release is not promised to be seen, and the data
version is kept and compared (points 4 and 10); the serving site may change
(points 4 and 12, undone after round 5); C13, point 2 is kept whole, and
point 4 is named; C20's trigger; three more revocations (point 2); opens for
attributes, and `subscribe`; costs and cases; wording.

**Round 3.** All eight findings were confirmed at their sources, and the
controller settled the choices. The answers of fix round 3: C22, point 7 is
named as partly superseded (blocker); replies that overtake each other (point
4); "not released" on another site does not stop a failover (point 12,
undone after round 5);
`commit` and `unsubscribe` check admission (point 8); `subscribe` is a
numbered working point with its right reason (point 13); the limits for a
backup volume (Context, points 4 and 10, H1); citations (points 2 and 11,
"Cost"); and repetitions cut, the summary among them.

**Round 4.** Both minors were wording, one in H1 and one in the note to the
owner; fixed.

**Round 5.** The first read by a second family. All 15 findings were checked
at the lines they cite and confirmed; their origin is the design, unless
named. Round 6 checked the fixes.

| Finding | Answer |
|---|---|
| B1, blocker: rights compared for equality, against C13, point 2 | fixed: they are limits (points 3 and 4, H2) |
| B2, blocker: no submission evidence for local and status-only operations | fixed: point 8, H4; C16, point 3 and ADR 0012, decision 2, point 3 named as partly superseded |
| M1, M2, M4, majors: two releases in one file after a failover; a release in progress missed; a late reply of the old site | removed with the failover itself (point 12); what would reopen it is stated there |
| M3, major: a failed operation taken for a failed site | fixed: points 4 and 12, H2 |
| M5, major: a break that names another file of a read-only volume is missed | H5, a specification item |
| M6, major: the file identity over SMB | a gate with its open question (Scope, H7) |
| M7, major: one version for each part, not for the read | fixed: point 5, H2 |
| M8, major: the hold outlives its network | fixed: point 11, H1 |
| M9, major: a forged choice at the open lasts | fixed: residual 1 under O23, H4 |
| M10, major, inherited: the variant memo outlives its connection, against N19 | fixed in vl-fs-read.md, 5.6, point 2, and its case C2 |
| m1, minor: the order of `subscribe`'s refusal | fixed: point 13, H4 |
| m2, minor: H2 omits the send rule | fixed: H2 |
| m3, minor: the note to the owner says too much | the note is rewritten |

**Round 6.** All six findings were checked at the lines they cite and
confirmed; the controller settled the choices in 4 and 5. The new sentences
for C16, point 3 and C25, point 5 were close to the reviewer's own wording
until they were written anew after round 11.
Round 7 checked the fixes.

| Finding | Origin | Answer |
|---|---|---|
| 1, major: a serving site that is gone from the location reply, or marked unusable, could pass for a failed one | fix round 4 | fixed: point 4, H1 |
| 2, major: the note for C16, point 3 is too wide, and its place in ADR 0012 is not named | fix round 4 | fixed: the note, its place, the sweep |
| 3, major: C25, point 5 ends every handle of the volume, point 7 only one | design | fixed: C25, point 5 is amended in place, for every layer |
| 4, major: no contract call can compare versions across two reads of the contract | fix round 4 | fixed: a read size of at most 1 MiB (point 5, H2, H7); the contract's read gets no data version |
| 5, major: the gap of M5 is there for calls with a login and on backup volumes too | inherited, from callbacks.md | H5 is widened; callbacks.md is repaired in a change of its own, before such opens are built |
| 6, minor: the rule that a refresh resolves only the serving site was lost | fix round 4 | fixed: point 11, H2 |

**Round 7.** No finding on this ADR. Its three findings are on a separate
proposal for the repair of callbacks.md that H5 asks for, not part of this
change.

**Round 8.** The second family checked the answers to its round 5: 12 fixed,
three in part (M3, M9 and m3). All nine findings were checked at the lines they
cite and confirmed. Round 9 checked the fixes.

| Finding | Origin | Answer |
|---|---|---|
| 1, major: an open for attributes has no grant to show at submission | fix round 4 | fixed: point 1, the notes for C16, point 3 and ADR 0012, decision 2, point 3, H4 |
| 2, major: an abort ended the operation, against the repeats and the older form that point 11 allows | fix round 4 | fixed: point 4, H2 |
| 3, major: a forgery at the open can fix the serving site for the handle's life, not for ten seconds | fix round 4 | fixed: residuals 1 and 3, two alternatives, H4, the note to the owner |
| 4, minor: a read begun again on a handle that point 4 has revoked | fix round 4 | fixed: point 5, H2 |
| 5, minor: a revocation recorded but not yet effective at the binding | fix round 4 | fixed: point 8, H4 |
| 6, minor: C9, point 5 and a `commit` with nothing to store | fix round 1 | point 8 said how C9, point 5 is read, without amending it; round 9 found that not enough |
| 7, minor: a forged refusal concerns ranges, not file sizes | fix round 4 | fixed in vl-fs-read.md, 5.8, section 8 and case C2 |
| 8, minor: the time estimates left out the receive window | design | the estimates are removed ("Cost") |
| 9, minor: the note to the owner on who sees a change, whose login counts, and an unverified server behaviour | the note | the note is rewritten |

**Round 9.** The same family checked the answers to round 8: eight fixed, one
in part (6). In its view no exception to a firm point had grown by accident.
All five findings were checked at the lines they cite and confirmed; the
controller settled the first. Rounds 10 and 11 checked the fixes, fix round 7.

| Finding | Origin · kind | Answer |
|---|---|---|
| 1, major: C9, point 5 binds every `commit`, so point 8 contradicts it unless it is amended | fix round 1, kept by the later ones · contract | fixed: C9, point 5 is amended in place and O41, point 6 with it; Status, point 8, H4, Consequences, the index and the sweep say so |
| 2, minor: residual 1's reason had point 12 rule out every mix of releases, against point 10 | fix round 6 · consistency | fixed: the reason speaks only of a handle that moves to another server |
| 3, minor: the fetch counts included an optional read at the end, and the receive window was compared with every fetch | fix round 1 (the count for 128 KiB), fix round 2 (the count for 1 MiB), fix round 6 (window) · correctness | fixed: 8192 and 1024, one more when read past the end; only full replies ("Cost") |
| 4, minor: the note to the owner had the open file end at any logout | the note · correctness | the note says that it lasts as long as anything of the opener's logon does |
| 5, minor: the note to the owner said "the first milestone" for M2a | the note · correctness | the note names it |

**The major of round 9** came from one seat alone, and no judgement seat
(`docs/workflow.md`, section 3, step 7) ruled on it. The judgement is recorded
as moot (section 2, "Judgement seat"). The disputed point was whether C9,
point 5, as it stands in ADR 0004, already binds a `commit` with nothing to
store. The text no longer depends on the answer, because the amended rule says
outright what holds. The check, made on the text of fix round 9: C9, point 5,
O41, point 6, point 8 and H4 were read side by side. Each lets a `commit`
succeed without the server in the same one case, a live handle opened without
a login and no store to perform, and each asks for the server's acceptance
wherever a store is required. Read either way, the old sentence leaves these
four unchanged.

**Round 10.** The second family checked the answers to round 9 and found all
five fixed. Its five new findings were checked at their sources and confirmed.
Rounds 12 and 13 checked the fixes, fix round 8.

| Finding | Origin · kind | Answer |
|---|---|---|
| 1, major: wording that this family proposed stands in the text, so it cannot be the independent reader of it | fix round 7 · other | fixed: the Status, the reason under O23, the new words for C9, point 5 and O41, point 6, point 8 and a case in H4 are written anew |
| 2, major: a major of one seat was closed by the controller alone, and the permissions for fix rounds 3 to 7 are missing | fix round 7 · other | fixed: the two paragraphs around this table |
| 3, minor: O41, point 6 states the rule by itself, so its change is a fourth amendment | fix round 7 · consistency | fixed: it has its own entry, and Status, Consequences, the index and the note to the owner count four |
| 4, minor: the amendments of C9, O41 and C25 have no new trigger | fix round 7 (C9, O41), fix round 5 (C25) · contract | fixed: each has one |
| 5, minor: the origins of the `commit` rule and of the count 1025 are wrong in this record | fix round 7 · correctness | fixed: fix rounds 1 and 2, in round 9's table, and the first also in round 8's |

**Round 11.** The first family read the same text and had no finding.

**Permission for the fix rounds.** `docs/workflow.md`, section 3, step 7 asks
for the owner's permission after the second. The owner gave it on 2026-12-24:
"All fix rounds so far on the client branches are approved, plus one more each
for ADR 0013, callbacks, outgoing Rx, operations and the fault gate." That
covers fix rounds 3 to 7, after they were made, and one more, which is fix
round 8. The maintainer's session had asked that day for one more round, for
the independence of the wording and for small fixes, and had recommended it
because no finding was left against the main rule.

**The first family's words.** The check that finding 1 of round 10 led to also
found words that Gemini had proposed in rounds 2, 3, 4 and 6. They are written
anew, and were meant to keep their meaning: points 2 (two revocations), 6 and 7
(one sentence each), the new words for C16, point 3, C22, point 7 and C25,
point 5, and cases in H1 and H3. This changes wording only, and rests on the
owner's standing words of 2026-12-24: "And I believe I said that if it's
wording and other stuff like that, you have my permission to do it? and smaller
ones...". Round 12 found the meaning kept in points 2, 6 and 7 and in the words
for C16, point 3, but not in those for C25, point 5, nor in H3.

**Round 12.** The second family checked the answers to round 10: four fixed,
one in part (2). Its seven findings were checked against ADR 0004, the
workflow and the text at `43f6f77a`, and confirmed. "The rewording" is the
change just described. The fixes, fix round 9, are **not yet verified**.

| Finding | Origin · kind | Answer |
|---|---|---|
| 1, major: C9, point 5 asked whether data was written, not whether a store is required, and its last sentence pointed at the exception; O41, point 6 inherited both | fix round 8 · contract | fixed: both name the one case and the condition itself; point 8 and the note to the owner say the same; H4 keeps its planted store |
| 2, major: C25, point 5 said that nothing else of the volume is touched, against the page purge and what a failed purge requires (C15, point 6; C24, point 6) | the rewording; the trigger, fix round 8 · contract | fixed: the words say what the change does not end by itself, and that purge and failed purge stand; the trigger uses C24, point 1; point 9, H6 and Consequences name the failed purge |
| 3, major: the record no longer closed the judgement on round 9's major | the rewording · other | fixed: recorded as moot, with the check |
| 4, minor: C22, point 7 left out that "lower" is measured at the sending; H1's order of versions was unclear; H3 had lost the change while the request is in flight | C22: fix round 3; H1 and H3: the rewording · correctness | fixed against point 4 and the text at `43f6f77a`: the note names the moment, H1 has numbers, H3 has both cases |
| 5, minor: the note to the owner on a server that comes back, when a change is noticed, and logging out | the note · correctness | fixed there |
| 6, minor: the note to the owner on what the location is kept for, and on how long forged state lasts | the note · correctness | fixed there; residuals 1 and 2 under O23 now name revocation too |
| 7, minor: the note to the owner called all findings fixed and left out the whole-change read | fix round 8 · correctness | fixed there |

**Round 13.** The first family read the same text. Its one finding, a minor, is
the last sentence of C9, point 5, part of finding 1 above; it is fixed with it.

**Permission for fix round 9.** The owner gave it on 2026-12-24: "ADR 0013: one
more round approved". It is the last one.

**Still owed:** the verification of fix round 9; the controller's own check of
the moot judgement, since the check above is the author's; and the read of the
whole change in a fresh session that `docs/workflow.md`, section 3, step 8 asks
for after two fix rounds.

**Convergence note,** after round 13. Blockers and majors by seat: Gemini 3/7,
3/4, 1/4, 0/0 (rounds 1 to 4), then 0/5 and three times 0/0 (rounds 6, 7, 11
and 13); Codex 2/10, 0/3, 0/1, 0/2, 0/3 (rounds 5, 8, 9, 10 and 12). Codex's
open confirmed findings of any severity went from 15 to 9 to 5 to 5 to 7, so
the counts have stopped falling. Fix round 7 brought in all five of round 10,
the missing triggers only in part. Fix round 8 and the rewording brought in the
three majors of round 12 and part of its minors. The kinds have narrowed, from
missing mechanism and rules that contradicted firm points to one working point
left unamended, and then to authorship, this record and the words of the
amendments. No finding of rounds 9 to 13 asks for a new mechanism or for
another decision.

**The sweep** is run when the status changes, and listed here: `docs/` for C9,
point 5, O41, point 6, C20, O23, C13, point 4, C16, point 3, C22, point 7, C25,
point 5, ADR 0012, decision 2, point 3 ("used anything of a cell"), Q15, "not
supported" beside an open, "until the ADR on such opens", "live version",
volume-incarnation.md 5.4 and callbacks.md 5.6, with every file that states an
old rule read in full. The search made with fix round 3 found the old rules
only in the points above and in the pages that the items name. A search made
with fix round 5 for C25, point 5 and for that sentence of ADR 0012 found the
first only in volume-incarnation.md, which quotes it and cites it in sections
3, 5.6, 5.8, 8, 9 and 13, and the second nowhere else. A search made with fix
round 7 for C9, point 5 and its words found them in ADR 0004, part 3, O41,
point 6, and in vfs-contract.md: the table of rules at its head, the quotation
in the list after it, 5.12, points 2 and 6, and section 9. A search made with
fix round 8 for O41, point 6 and for the triggers of C9, C25 and O41 found the
point also in L6, point 5, in L13, in the list in ADR 0004, part 3, of what
users are told, and in seams-and-scheduling.md, 5.5, none of which speaks of a
commit with nothing to store. The triggers are quoted in vfs-contract.md (C9),
seams-and-scheduling.md (C9 and O41), volume-incarnation.md and vl-fs-read.md
(C25). All these stand as they are until then.
