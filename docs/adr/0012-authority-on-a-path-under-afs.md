<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0012: Whose authority a path under `/afs` uses

Status: accepted 2026-12-24 by the owner (#80). Class S. Partly
supersedes the firm points of ADR 0004 named under "What it supersedes".
The working points that change with them are amended in place in the same
change (ADR 0004, Review). Partly superseded by
[ADR 0013](0013-opens-without-a-login.md) (decision 2, point 3, last
sentence only), 2026-12-25.

## Context

[The namespace specification](../specs/namespace.md) says what a path under
`/afs` means. Writing it showed that ADR 0004 cannot be followed as it
stands: some points exclude each other, and some leave nothing to act on.
Section 5.8 of that specification lists each of them. Until they are
decided, its gate refuses every entry into a cell.

The facts below are read from the project's own accepted text. None is a
measurement.

1. **One path uses several cells, and a capability names one.** C8, point 1
   mints a caller capability for one credential context. C40, point 3 makes
   the cell a part of the context's key. A path such as
   `/afs/<cell>/<mount point into another cell>` needs two contexts.
2. **`/afs` has nothing to bind a handle to.** C13, point 1 binds a handle
   to a context, a generation and a volume's incarnation. The dynamic root
   is the client's own and has none of them, so it cannot be opened or
   listed.
3. **Programs ask before they enter.** The contract's `access` operation
   carries a mask of read, write and execute. N28, point 4 backs each right
   with a server's grant. No server grants anything for `/afs` itself, so
   every such question is refused.
4. **An undecided right.** C22, point 2 lets the reader's own data fetch
   decide a right the client cannot. A fetch comes through a handle, and
   C13, point 1 binds a handle to the rights at open, which are then not
   known.
5. **One path, two protections.** C19, point 1 bars unauthenticated data
   from answering "a request made under a credential". A path can lead from
   a cell where the caller has a credential into one where they have none.
   The words can be read for the whole request or for each cell.

## Decision

Every decision here is **Firm**: each is a security invariant. This ADR says
what must hold. How it is held (what is compared and when, the cookies, the
order of the checks) is for the
[namespace specification](../specs/namespace.md) and the
[layer contract](../specs/vfs-contract.md).

**Two words, in all five decisions.**

- A **caller** is who the operating system attests: on Linux and macOS a uid, on
  SMB one authenticated session, and on the Windows control endpoint the peer's
  logon (C45, point 1). On SMB a Windows logon is not itself a caller. It owns
  the credential contexts, one for each cell, that its sessions and its control
  commands share (C41, point 1).
- A **request** is one request of the operating system or of an SMB client, or
  one command at the control endpoint, from its first step to its answer. Every
  call the layer makes to resolve or to prove what the request names is a part
  of it, also where the client itself follows a link and goes on through a name
  under `/afs` in a later call. Where the operating system follows a link by
  itself, what it sends next is another request (decision 5, point 6). A command
  that manages credentials (a login, a logout, a renewal) uses none of the
  authority it changes, so the change it makes does not end it. These decisions
  hold for it only where it names a path.

### 1. A caller capability names the caller; the core picks the context

1. A caller capability stands for one binding and one live caller, as the
   operating system attests them.
2. By itself it reaches no cell. For each cell whose state a request uses, the
   core selects the credential context that the caller uses there and its
   current generation.
3. A request keeps the selection it began with. If what decides it changes in a
   cell the request uses, the request ends as stale. C16, points 3 and 6 say up
   to when a change still stops a reply.
4. Private state is opened only with the authority for the cell, context and
   generation it is stored under. The authority for one cell reads nothing of
   another.
5. An operation on a handle in a cell uses, for the object that is open, the
   context and generation the handle recorded, and selects nothing for it. If it
   names another node too (the target directory of a rename), that node is
   judged as decision 5, point 4 says.
6. When C41, point 4 or 5, or L18, point 12 ends an account's logon, or shows
   that a uid now belongs to another account, everything of that logon, or of
   the uid's old account, ends: the capabilities of all its callers on every
   binding, and its contexts and handles in every cell. An account's other logon
   keeps its own. On Linux and macOS that is after the last session and any
   linger, not after the first of several logins. When only one SMB session
   ends, its capability ends, and when only one binding ends, every capability
   on it, with the handles that C14, point 3 and L18 end with it and the handles
   on the dynamic root opened through it. The contexts stay for the other
   sessions of that logon or uid. The residual of a reused uid stays as C41,
   point 4 states it.
7. Where reads name no caller (L9), an item handed to the operating system is
   bound, for each cell whose state it has served, to the generation of that
   cell's context, until every reference to the item is released. A mount point
   that was entered has two such cells if it leads into another cell. A cell's
   entry has none until it has served what lies behind it. The dynamic root
   never has one: it is bound to the binding and its owner.

### 2. `/afs` itself has a handle of its own

1. A handle on the client's own dynamic root is bound to its binding, the live
   caller who opened it, the node, and the list of names it was opened on. It
   has no context, generation, grant or incarnation, because nothing it shows
   came from a cell.
2. It lists `/afs` and allows nothing else. It gives no authority in any cell.
   Passed to another process, it stays the opener's, and ends when the opener
   ends. It needs no login and contacts no cell.
3. A reply that used nothing of a cell is checked at submission like any other
   (C16), except that it has no context, generation or grant to compare. A
   reply that used anything of a cell has no exception.

(Partly superseded by ADR 0013, last sentence of point 3 only.
For opens and handles without a login, at submission the request's
fenced status stands for the object's grant on an attributes-only open,
`fstat` and `seek`. An empty `commit` and `unsubscribe` have no object
grant to check. All other checks stand, including the path's, liveness,
binding, context, generations and node state. Reads, listings and opens
for either always require a current grant.)

### 3. The client answers for its own directories

1. For the dynamic root and for a cell's entry in it, the client itself
   answers `access`: yes to read and to search, no to any question that holds
   write.
2. The answer is not a grant. It opens nothing and says nothing about the cell
   behind an entry.
3. For every other node, a mount point inside a cell included, N28, point 4
   stands: each right is backed by a current grant from a server.

### 4. No open while the right is not known

1. The reader's own fetch may decide an undecided right for a lookup, for the
   reading of a mount point's or a link's target, and for a step of a path, also
   of the path to an object being opened. It decides for that one request.
2. It never decides the right to the object being opened. While that right is
   undecided, the open is refused.
3. A reply that rests on such a fetch is checked after any wait, and at
   submission (C16), for everything it used, with the fetch in place of the
   grant that could not be given.

### 5. Each cell on a path is used under its own protection

1. Within a request, what was obtained without authentication never chooses,
   authorises or fills anything in a cell where the caller has a credential.
   It never enters the cache of a context that has one. Nor does it outlive the
   request as a choice: a cell that became known only through it does not change
   what a name such as `@sys` selects for an authenticated path later.
2. A path may lead from a cell where the caller has a credential into one where
   they have none, and on through others where they have none.
3. It never leads back. Once a request has used a cell where the caller has no
   credential, it enters no cell where they have one, by whatever step. Such a
   cell is entered by its own name under `/afs`.
4. A node that a caller's operation names, or that a handle operation names
   beside its own object, is judged by the path to it as it is now, under the
   credentials the caller has now. The object of a live handle needs no such
   proof, for an operation that acts with that handle's authority. A binding
   operation (C7, point 4) has no caller and proves no path: it only releases or
   flushes what the binding holds. So:
   - a command on an ordinary descriptor keeps the authority of the handle
     behind it (L35, point 3), and proves no path;
   - the ACL commands on a metadata-only descriptor (L35, point 6) prove the
     path under the authority of the caller who sends them, also where the
     operating system shows the descriptor as a live handle opened for
     attributes. The right to read or list the directory itself is still not
     needed;
   - the target directory of a rename through a handle is proven under the
     current credentials of the caller who asks for the rename, also where
     another caller opened the handle. A passed handle lends its own authority,
     not its opener's credentials (C13, point 4). C7, point 3 already asks for
     fresh authority there. Where the core is not told who asks, the rename is
     refused. How it is told is for the layer contract.
5. A cell's own admission rules come first. A login that is expected and
   missing is answered as N4, point 4 says, never with unauthenticated data.
6. **The limit of these rules is the request.** On Linux and macOS the operating
   system follows a link by itself (L32, point 2) and sends a new request. The
   core cannot see that a link's text chose it. So a link in a cell without a
   login, absolute or relative, can send a program to a place in a cell where the
   user has one, also when a mount point under point 2 led the program out of
   that very cell. Point 3 does not stop it. What happens there is authenticated
   and is done with that user's own rights. This is a residual, under
   "Consequences".
7. This ADR does not open the shared pool to such a request. C21, point 3
   stands as written. Until the pool's own design shows how a request that the
   core cannot trace meets it, data fetched for one stays private.

### Not decided here

**Opening files and directories without a login.** ADR 0013 answers Q15
of the namespace specification. These opens remain refused as `not supported`
pending the required specifications and tests. Looking up a name, reading
attributes by name and following a path do not need such an open.

**Who is told why a request without a credential context failed.** O16, points 1 and 3 tie
what a user is shown to a credential context, and O35, point 1 records the cause
for one. A request that concerns no cell, such as the opening of `/afs`, has
none. A request that a cell's admission refuses concerns that cell, also when it
used nothing of it, and its user is shown the cause, as N6, point 4 has it, where
the caller has a credential context for the cell. For some such refusals, whatever
their reason, none can exist, as for a new cell with no configuration generation
(C40, point 3): there N6, point 4 asks for the cause, and O16, point 3 does not allow a record of it.
This ADR does not settle that. O16 and O35 stand as they are, so a record without
a context is in the administrator's projection only, until Q22 of the namespace
specification is settled.

### What it supersedes

In ADR 0004, part 1:

- **C8, point 1**, by decision 1.
- **C13, points 1, 2 and 4**, for a handle on the dynamic root only, by
  decision 2: it has no context, generation, grant or incarnation, and its
  opener takes their place.
- **C18, points 1 and 3**, by decisions 1 to 3 and 5. A handle operation runs in
  the opener's context for the object that is open. Another node it names, the
  target directory of a rename, is proven under the credentials of the caller
  who asks (decision 1, point 5; decision 5, point 4). The list of names that a
  handle on the dynamic root holds is the client's own, not a directory snapshot
  of point 1. An operation by path runs in one context for each cell it uses,
  and in none where it uses no cell. An enumeration through a passed handle on
  the dynamic root is the opener's, without a context.
- **C16, point 3**, only as to what the last check compares, by decision 2,
  point 3 and decision 4, point 3.
- **C19, point 1**, by decision 5: it is read for each cell of a request, in the
  one direction that decision 5 allows.
- **C22, point 2**, its second sentence only, by decision 4. **C22, point 5**,
  for the undecided step only, by decision 4: the fetch that the reader made for
  this request stands in for the grant at each later check of the request, after
  a wait and before delivery, and the reader learns what the server answered to
  them. A look into the store, and joining a fetch, still need the grant. **C22,
  points 5 to 7**, for the dynamic root only, by decision 2: a listing of it and
  a lookup in it show the client's own names, and no grant for them exists. The
  last sentence of point 7 stays: a cookie handed to the operating system is an
  index into the list that the daemon holds for the opened handle, never the
  bound values. So does the rule that a cookie belongs to the handle it was
  issued for: another handle does not take it.
- **C40, points 1 and 7**, by decisions 1 and 2: a caller capability is keyed by
  its binding and caller, and a handle on the dynamic root by binding, caller
  and node. Every other key stands.
- **C45, point 3**, by decision 1, point 7: a per-user mount's binding is
  registered for one owner uid, whose contexts are one for each cell, and an item
  is bound as that point says. The refusal of every other uid stands.

In ADR 0004, part 2:

- **L1**, only the words "calls one core operation" of its first sentence, by
  what a request is here: a layer calls the core as often as one request needs
  to resolve and to prove what it names, one operation at a time. Nothing else in
  L1 changes, and an open stays one atomic call.
- **L9, points 1 and 3**, in the same words as C45, point 3.
- **L18, point 10**, by decision 1: a re-authentication must be of the same
  account and the same logon, as C41, point 1 counts logons.
- **L30, points 6 and 8**, by decision 1: "a view bound to one verified
  credential context" becomes a view bound to one verified caller. The views are
  the two that L31, point 4 already offers it on, a per-user mount and one SMB
  session, and no other. Such a view now shows several cells, so an object is
  shown as the user's own only when its owner is that caller's verified identity
  in the object's own cell. When the credential of one cell changes, what the
  view showed of that cell's owners and groups is invalidated before it shows
  another owner. In the other cells what may be shown as the user's own does not
  change. A wider purge, as C17 asks for after an overflow, is still allowed.
- **L35, point 6**, by decision 5, point 4: the path to the node is judged
  before the command is sent. The rest of the point stands.

In ADR 0004, part 3:

- **O22, point 5** and **O23**, by decision 5, points 2 and 6. The two residuals
  that "Consequences" states are open to a hostile or compromised fileserver of a
  cell without a login, to whoever can write there, to a network attacker on its
  unauthenticated traffic, and to a false DNS answer for it. Who is defended
  against does not change.

In ADR 0004, part 4:

- **N5, point 4**, by decision 5, points 2 and 6, as O22, point 5.
- **N28, point 4**, by decision 3, for the dynamic root and the entries in it.

**Points that keep their rule.** Some speak of one credential context where a
caller can now use several cells. Each is read for each cell, as C40, point 3
already has it: in L17, points 1 and 2 a logon has one context for each cell,
and two logons share none; in L35, point 6 the context is the caller's for the
cell of the directory; in L22, point 1, L28 and O48, point 4 two Windows logons
have two contexts in each cell; in O12, points 1 and 5 and O16, points 1 and 3 a
request sees the contexts of its own caller: on Linux and macOS the uid's, on
Windows those of its own logon and not of another logon of the account. That is
the user's projection. No user's projection shows the record of a request that
has no credential context (see "Not decided here"). The administrator's projection of
O12, point 5 and O16, point 1 still shows all. The capture of O7, point 5 stays
limited to one context.

## Consequences

- One request can follow a path through several cells, and no cell's cached
  state can be read on another cell's authority.
- Any caller whom a binding serves can list `/afs`, with no network traffic.
- A program that asks before it enters `/afs` is told yes, and may then be
  refused by the cell.
- An object whose right the client cannot work out can be found but not
  opened. That is every object until the rights table of
  [vl-fs-read.md](../specs/vl-fs-read.md), Q7, is filled, and few after.
- In released builds, file opens without a login that count as reading
  remain refused until ADR 0013, decision 1.5 is satisfied. This includes
  an attributes-only file open unless the operating system is shown to
  refuse mapping it on that kernel or build.
- A user whose request has no credential context and fails gets the error code,
  and `afs status` does not tell them the cause, until Q22 of the namespace
  specification is settled. Such are the opening of `/afs` and a request to a
  cell that refuses it where no context can exist.
- **Residual: a path into a cell without a login.** A logged-in user can be led
  by a mount point into a cell where what they read is not authenticated, and
  an ordinary program is not told.
- **Residual: a link out of a cell without a login.** On Linux and macOS a link
  there can send a program, without its knowing, to a place of the link's choice
  in a cell where the user has a credential. The program then reads, runs or, on
  a writable mount, changes what lies there, with the user's own rights. A user
  who enters the cell without a login by its own name had this risk before this
  ADR. New is that a mount point in a cell with a login can lead them there.
- A site that does not accept either refuses the unauthenticated cell in its
  configuration. The administrator's guide states both, as O23, rule 3 asks.
- The namespace specification, the layer contract and the specifications in
  the namespace specification's 5.8 follow this ADR in changes of their own.
  Until each has done so, the refusals of its gate stay in force.

**Tests.** These are what the namespace specification's cases must show once it
follows this ADR. Its cases N11, R5 and R7 expect the older rules and change
then, and so does R6, whose second caller must be one with another context. Each test has a positive control, so that a client that refuses everything
fails it.

1. One request over two cells: the authority for the first cell opens nothing
   stored under the second, and the authority for the second does. In one cell,
   the authority of another user, or of an older generation, opens nothing.
2. A generation that the request's authority rests on changes in a cell the
   request uses, before the change can no longer stop the reply (C16, points 3
   and 6): the request ends as stale. So does one whose change falls between two
   calls of the layer for it. The same request without a change succeeds. So does
   a reply, of one transport unit, that a binding in its own process began to
   write before it applied the change; what C16, point 6 says of a longer one
   stands. A read through a
   handle in another cell, on an item that has served nothing of the changed
   one, keeps its authority; its reply may be asked for again, since C16, point
   6 discards replies by the binding's epoch. A read through a passed handle
   rests on the opener's generation: it keeps its authority when only the
   recipient's own generation in that cell changes, and ends when the opener's
   does.
3. A uid has capabilities, contexts and handles in two cells. A check for one
   cell shows another account: all of them end. A check at a record operation
   that shows the same account, with no credential changed, ends none, and nor
   does the end of the first of two logins. On Windows, one of two SMB sessions
   of a logon logs off: its capability and its handles end, one on the dynamic
   root included, and the other goes on, with its handles and the logon's
   contexts. Then the logon ends: the other session's capability and handles
   end, and the logon's contexts in every cell. Another logon of the same
   account goes on.
4. `/afs` is opened and listed with every cell refused: every name is shown and
   no packet is sent. The handle, passed to another process, lists there too, and
   allows no other operation. When the opener ends, it ends for both.
5. `access` for read and search on `/afs` and on an entry succeeds, also for a
   refused cell and with no packet sent. With write in the mask, alone or with
   read, it fails. For a mount point inside a cell it follows the grant.
6. The right to look up in a directory is undecided: a lookup there makes its
   own fetch each time, is answered if the server allows it and refused if it
   does not, also where the request then waits for the next step's reply. The
   right to an object is undecided: its open is refused. Once that right is
   granted the open succeeds, also while a step of its path is undecided: the
   open then makes its own fetch for that step, and fails if the server refuses
   that fetch. A right withdrawn after the fetch stops the reply, if the
   withdrawal took effect while a reply could still be stopped (C16, points 3
   and 6).
7. Cells without a login are allowed by configuration, and no login is expected
   there. A lookup along a path from a cell with a credential into one without,
   and on into a third without, is served, and nothing of the last two enters the
   first context's cache. A step from there into any cell with a credential is
   refused for that reason, before that step uses the cell. Each kind of step that
   the client itself resolves is tried: a mount point, a link, a link that names a
   cell's entry and goes on below it in a later call, `..`, and a name from
   `/afs`. Where a login is expected and missing, the answer is that one.
8. A caller may administer a directory but not read or look up in it. Its
   volume's incarnation is known and does not change. In this test and the next,
   unauthenticated access is allowed by configuration, and no login is expected
   in a cell whose credential is gone. They hold a metadata-only descriptor of
   it that needed no open by the client, found by a lookup through a cell
   without a login, and then get a credential only in the directory's own cell:
   an access-control command is refused for the mixed protection of its path,
   and that cell is not asked. With credentials in both cells it is sent. The
   same with a live handle opened for attributes under both credentials: it is
   refused once the first cell's credential is gone. A command on an ordinary
   descriptor that was passed on still runs with its opener's authority.
9. A caller has credentials in two cells, a handle in the second, and the node
   of a directory of the second, in the same writable volume, that a path
   through a mount point in the first led to, and no link. The rights in both
   directories suffice. The first cell's credential goes. A rename through the
   handle into that directory is refused for the mixed protection of its path,
   before the directory is used. The same rename succeeds when the directory is
   found by its own cell's name, and by the first path once both credentials are
   there again. In a second case, on a binding where a handle can be passed on
   (not between two SMB sessions, which L18 refuses already), another caller,
   attested on its own, gets the handle. It has credentials in both cells
   throughout, and every right that the rename needs but one: it may not search
   the first cell's part of the path to a directory that the opener may reach.
   Its rename into that directory is refused. The opener's succeeds, and is
   undone. Then only that search right is given, and its own rename succeeds
   too.
10. On a per-user mount, a cell's entry is opened under one generation and that
    generation ends: a read by the old open is refused. The same for a mount
    point in one cell that has served another, when either cell's generation
    ends and the other's does not. In each case a new credential with the same
    rights takes the old one's place. A new open then works where the operating
    system gives it an item of its own; an item it still holds from before is
    not bound again. An entry's item that was held from before a change, and has
    served nothing yet, can still be opened and entered after it.
11. The system-name list is `b`, then `c`, and both are names of cells. Only `c`
    is known: `@sys` under `/afs` leads a caller with a login there to `c`. A
    cell without a login makes `b` known: `@sys` leads that caller to `c` as
    before. `b` becomes known in a way that does not rest on such data: it leads
    to `b`.

## Alternatives considered

- **One capability for each cell.** The layer would have to know which cell a
  path leads to before the core has resolved it. The choice of authority would
  move into the layer, which C8 exists to prevent.
- **Bind a handle on `/afs` to a made-up cell and context.** Every rule about
  contexts would then need an exception for a context that is none.
- **Let the client answer nothing for `/afs`.** Programs that ask first would
  stop at the root of the filesystem.
- **Let a fetch at the open stand for an undecided right** (Q21, option (b)).
  Every later read would rest on a right nobody established.
- **Compare only the two neighbouring cells at each step.** A path could then
  leave a cell with a credential, pass one without, and come back in through
  `/afs` or `..` to a place that unauthenticated data chose.
- **Refuse a path between two protections in both directions** (the first
  reading of Q17). It is the safer reading. A logged-in user could then not
  follow an ordinary mount point into a public cell.
- **Hide links in a cell without a login from a user who has one elsewhere.**
  It would close the second residual, and break the ordinary links of public
  cells for every logged-in user.
- **Put the mechanism in this ADR.** Its first design did. Three review rounds
  did not settle it (Review).

## Review

**The first design, 2026-12-24,** put the mechanism and the opens without a
login in this ADR. Seats: `codex:gpt-6.3-astra`, xhigh, codex CLI, and
`gemini:gemini-4-neon-high`, Antigravity CLI, both uncalibrated on IronAFS for
an ADR. Counts are blockers, majors and minors.

| Round | Commit | GPT | Gemini |
|---|---|---|---|
| 1 | `34ceea06` | FAIL 2/11/5 | inconclusive: the brief was not read back; eight findings used as leads |
| 2 | `aa80086e` | FAIL 1/7/5 | FAIL 2/3/4 |
| 3 | `e8e92274` | FAIL 1/8/5 | inconclusive for the same reason; five findings used as leads |

**Convergence note.** GPT's counts did not fall, and most findings of round 3
came from the fixes of round 2. The kind stayed the same: a detail of mechanism
that contradicted another firm point. Most were in the opens without a login.
So the design was changed instead of fixed again (`docs/workflow.md`, section
3, step 7). The owner's answers of 2026-12-24 to the questions of the namespace
specification stand. The mechanism is that specification's to state, and the
opens without a login are not decided here.

**The second design,** a new count. The same two seats.

| Round | Commit | GPT | Gemini |
|---|---|---|---|
| 1 | `66f435d2` | FAIL 1/8/7 | FAIL 0/5/3 |
| 2, fix round 1 | tree `3b5ec9ed` | FAIL 0/6/12 | FAIL 0/2/3 |
| 3, fix round 2 | tree `4d7c6db2` | FAIL 0/4/5 | FAIL 0/1/3 |
| 4, fix round 3 | tree `570f8b94` | FAIL 0/2/6 | FAIL 0/1/2 |
| 5, fix round 4 | tree `e6bffbe9` | FAIL 0/3/5 | FAIL 0/1/3 |
| 6, fix round 5 | tree `cb5b660f` | FAIL 0/1/3 | PASS 0/0/1 |
| 7, fix round 6 | tree `00bc1e55` | FAIL 0/1/3 | PASS 0/0/1 |
| 8, fix round 7 | tree `a999b30c` | PASS 0/0/2 | PASS 0/0/1 |
| 9, fix round 8 | tree `163cdb7f` | PASS 0/0/1 | PASS 0/0/0 |

GPT's first run of that round ended without a verdict: its provider's filter
stopped it. The brief was put in plainer words and run again. All findings were
confirmed. The answers are in the text: what a request is (decision 5), which
nodes are judged by their path (decision 5, point 4), what an item on a per-user
mount is bound to (decision 1, point 7), what discovery may not change (decision
5, point 1), four more points named as superseded (C18, point 1, C22, point 5,
L30, point 6, and the rows of O23), O45 and L31 amended, the second residual
stated in full, and the tests.

Round 2 read a tree that was not yet a commit; the commit of fix round 1 has
that same tree. All its findings were confirmed. Fix round 2 answers them: one
meaning of "caller" and of "request" for all decisions; binding operations prove
no path (decision 5, point 4); the fetch stands in at every later check of its
request (C22, point 5); an item has a generation for each cell it served
(decision 1, point 7); L30, point 8 named as superseded, with the views left as
they were; the tests 2, 3, 6 and 8 to 11; new "Revisit if" lines for L31 and
O45; and the sweep.

**Fix round 3.** Blockers and majors fell with each round, 9, 6 and 4 for GPT
and 5, 2 and 1 for Gemini, and no blocker is left. Of round 3's five majors, at
least three came from fix round 2, whose words "caller" and "request" reached
further than meant. The kind narrowed to whom a word names. The controller asked
for one more round and recommended it. The owner allowed it on 2026-12-24: "ADR
0012: one more fix round approved for the points of the third check, plus one
more if needed, wording only". All findings were confirmed. The answers: the
peer's logon is the caller at the Windows control endpoint; credential commands
are not ended by their own change; L1 named as superseded in four words; the
caller who asks for a rename proves its target; the administrator's projection
stands; L30, point 8 promises no display; the tests 2, 3 and 8 to 10; and two
rows of the contract's limits.

**Fix round 4** was the one more, for wording only. Of round 4's three majors,
two were in words of fix round 3: L1's "one reply", and C18, point 3, not named
beside the new rule for a rename. The third, that a failure on `/afs` itself
belongs to no context a user may see, had been there from the start. All
findings were confirmed. The answers: requests that take no answer; C18 and O45
with the rename's target; O16 named, for requests that used no cell, and O35,
point 1 amended; the tests 2, 9 and 10; KA23; the budgets of handles and pins;
and two sweep rows.

**Fix round 5.** Blockers and majors were now 9, 6, 4, 2 and 3 for GPT and 5, 2,
1, 1 and 1 for Gemini: the count no longer fell. All four majors of round 5 were
in two passages: the sentence on answers under L1, and the exception from O16
and O35 for requests that used no cell, which round 4's fix had added. The
controller recommended to take both out and not to mend them again. The owner
allowed it on 2026-12-24: "ADR 0012: one more fix round approved, to take out the
two passages and fix the minor points, plus one more if needed, wording only."
L1 is now superseded in its first sentence alone. O16 and O35 stand unchanged,
and what a user is told about a request without a cell is an open question of
the namespace specification, Q22. That reopens a finding of round 4, on purpose:
such a failure is shown to administrators only. The minor points: the pinned
nodes' row of the contract, the tests 2 and 9, KA15, C22, point 5 for the listing
of `/afs`, and O45's line in the Review of ADR 0004.

**Fix round 6** was the one more. The major of round 6 was in Q22, which fix round
5 had written: it spoke of every request refused before it used a cell, and so
also of a missing login, whose cause N6, point 4 has shown to the user. Q22 is
now of requests that concern no cell. The minor points: what Q22 needs for its
answer, the dynamic root's charge in the contract's row on pinned nodes, a lookup
in `/afs` beside the listing (C22), and the sweep's rows on `namespace.md` and N6.

**Fix round 7.** Blockers and majors were now 9, 6, 4, 2, 3, 1 and 1 for GPT and
5, 2, 1, 1, 1, 0 and 0 for Gemini. The major of round 7 was in the words of fix
round 6: a refused cell without a configuration generation has no credential
context, so its user cannot be shown the cause under O16, point 3. The controller
recommended one more round for five named points. The owner allowed it on
2026-12-24: "ADR 0012: one more fix round approved for the five points, plus one
more if needed, wording only." The conflict of N6, point 4 with O16, point 3 for
such a cell is now stated and left to Q22. The minor points: the cookie rule of
C22, point 7, which stays; the dynamic root's charge in the Review of ADR 0004;
the sweep's row on KA15 and KA23; and the consequence for the user, which now
names every request without a context.

**Fix round 8** was the one more, for the three minor points of round 8: a cookie
stays bound to the handle it was issued for (C22, point 7); R6 is among the cases
that change; and the open conflict covers every refusal of a cell, not only a
cell refused by its configuration.

**Fix round 9,** for GPT's one minor point of round 9: the linked-token test of ADR
0005 still said "one context". The controller did not ask for it by itself. It
rests on the message of 2026-12-24 with which the owner allowed fix round 7 of
this ADR, and which goes on: "if it's wording and other stuff like that, you have
my permission to do it? and smaller ones". GPT passed the fix, with two minor
points on where ADR 0005 notes it and on this paragraph; both are corrected.

**Accepted.** The owner on 2026-12-24, on the text with fix round 9: "ADR 0012:
approved as written, with the extra Firm points, the link risk, and Q22 left
open." The extra points are those under "What it supersedes" that the owner's
answers to the namespace specification had not named. The link risk is the second
residual under "Consequences". Only the status lines, the index and this paragraph
changed after that.

**Supersession sweep, 2026-12-24.** Searched in the whole repository: each
changed point by its number, "server, volume, object, chunk", "no cache entry,
no shared fetch", "answer a request made under a credential", "opener's
context", "one core operation", and the "Revisit if" lines of C11, C39, C41,
L31, L32 and O45. The rules bind the client's code, not a contributor, an agent
or a bot, so no process document changes.

| Hit | What was done |
|---|---|
| ADR 0004: C8, C11, C13, C16, C18, C19, C22, C39, C40, C41, C45, L1, L9, L18, L30, L31, L32, L35, O22, O23, O45, N5, N28 | amended or annotated in place |
| ADR 0004: C7, C21 | keep their words |
| ADR 0004: L17, L22, L28, O7, O12, O16, O48 | keep their words, read as "Points that keep their rule" says |
| `keepalive-and-server-time.md`, its quotations of O12, points 1 and 5 | stand, read the same way |
| ADR 0004: O35, point 1 | keeps its words; a request without a context is Q22 of `namespace.md` |
| `keepalive-and-server-time.md`, KA15 and KA23 | updated: what a user does not see is what belongs to contexts that the two callers do not share |
| `volume-incarnation.md`, 5.2, point 5, its comparison with a pin | updated: a new node record is what C11, point 10 refuses |
| the "Revisit if" line of O45 in `testing.md`, `seams-and-scheduling.md` and `vfs-contract.md` | updated |
| ADR 0005, on the order of C39, point 4 | stands: the lock it names is outside that order |
| ADR 0005, its linked-token test | updated: one logon has one context in each cell (C41, point 1) |
| `docs/coding-standards.md`, lock order | updated |
| `callbacks.md`, `seams-and-scheduling.md`, their quotations of C39, point 4 | updated |
| the same two, their quotations of C16, point 3 | annotated |
| `seams-and-scheduling.md`, the worked submission in 5.8 | annotated, its change is rows S1 and S2 |
| the "Revisit if" lines of C39 in `callbacks.md`, `dns-client.md`, `local-ipc-resources.md`, `rx.md`, `seams-and-scheduling.md` and `vfs-contract.md`, and of C11 and L32 in `namespace.md` | updated |
| `callbacks.md`, 5.6; `keepalive-and-server-time.md`, 5.6, point 10; `volume-incarnation.md`, 5.6, on the lock order | not changed here: right for the locks they name, their change is rows K1, K2 and I2 |
| `rx.md`, its quotation of C19, point 1 | annotated |
| `vl-fs-read.md`, its quotations of C22 and N28; 5.7, point 7 and G6 | annotated, their change is row L2 |
| `vfs-contract.md`, its note under the table and its invariants; 5.2, handles and pinned nodes; 5.3; 5.6, `pin`; 5.9, points 1 and 2 | annotated, their changes are rows V1, V3 to V5, V8, V10 and V11 |
| `docs/specs/README.md`, the points each page implements | not changed here: it follows each page's own table, in that page's change |
| the root `README.md`, on Windows logons | updated: a logon has contexts of its own, one for each cell |
| `namespace.md`, its quotations in section 1 | annotated as a whole |
| `namespace.md`, 5.6 to 5.8, 7, 8, 10.5 and the older questions of 13 | not changed here: its gate refuses what this ADR allows, until its own change |
| the same, 13 | Q22 added |
| ADR 0004: N6, point 4 | keeps its words, and holds where the caller has a context for the cell that refuses; where none can exist it conflicts with O16, point 3, which is Q22 |
| `docs/research/`, the pages on per-account identities (2026-11-30 and 2026-12-03) | not changed: dated research that quotes ADR 0004 as it was |

Rows are those of the namespace specification's 5.8. Row A8 and rows I4 and V8,
as far as they rest on Q15, wait for the ADR on opens without a login.
