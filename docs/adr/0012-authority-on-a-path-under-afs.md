<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0012: Whose authority a path under `/afs` uses

Status: proposed (2026-12-24). Raised in issue #80. Class S. Partly
supersedes the firm points of ADR 0004 named under "What it supersedes".
The working points that change with them are amended in place in the same
change (ADR 0004, Review).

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
4. **A user without a login has no grant to keep.** C20, point 1 keeps
   nothing of an unauthenticated call past its request. C13, point 1 and
   C22, points 6 and 7 bind a handle and a listing to kept rights, a kept
   incarnation and a kept snapshot.
5. **An undecided right.** C22, point 2 lets the reader's own data fetch
   decide a right the client cannot. A fetch comes through a handle, and
   C13, point 1 binds a handle to the rights at open, which are then not
   known.
6. **One path, two protections.** C19, point 1 bars unauthenticated data
   from answering "a request made under a credential". A path can lead from
   a cell where the caller has a credential into one where they have none.
   The words can be read for the whole request or for each cell.

## Decision

Every decision here is **Firm**: each is a security invariant.

### 1. A caller capability names the caller; the core picks the context

1. A caller capability is an opaque value the core mints for one binding and
   one live, attested caller, when the layer presents the operating system's
   own statement of the caller: the uid in a FUSE request header, FSKit's
   context, or the authenticated SMB session (L17, L18). On SMB the caller is
   that one session. Calls on the control endpoint take their caller from the
   peer credentials of C45, point 1, as before.
2. By itself a caller capability reaches no cell. For each cell whose state a
   request uses, the core selects that caller's credential context for the
   cell, and its current generation. It does so after the cell's own admission
   rules and before the first use of the cell's state.
3. A request never changes that selection. If anything that decides the
   caller's context, generation or admission in any cell changes while the
   request runs, the request ends as stale. It does not choose again.
4. A store of private state is never opened with a caller capability or with
   a bare context id. It takes an authority for the cell, context and
   generation of the entry's own key, and refuses any other. So the authority
   for one cell reads nothing of another.
5. An operation on a handle uses the context and generation the handle
   recorded. It selects nothing.
6. A caller stops being live when the binding ends, when their SMB session or
   its logon ends (L18, points 5, 11 and 12), or when the operating system
   reports that their session or account has ended (C18, point 7). Their
   capability is then void. Someone who comes back is a new caller.

### 2. `/afs` itself has a handle of its own

1. A handle on the client's own dynamic root is bound to the binding, the
   live attested caller and the node, and to the list of names it was opened
   on. It has no cell, no context, no generation and no incarnation.
2. It allows the listing of `/afs` and its own release, and nothing in any
   cell. It needs no login and contacts no cell.
3. Its cookies are checked against the list it was opened on. No grant and no
   incarnation is asked for, because no server's data is shown.

### 3. The client answers for its own directories

1. For the dynamic root and for a cell's entry in it, the client itself
   answers that reading and searching are allowed. Every other right is
   refused, writing always.
2. The answer is not a grant. It opens nothing, is kept as nothing, and says
   nothing about the cell behind an entry. The first operation that enters the
   cell is decided by the cell's own admission rules and the server's grant.
3. For every other node, a mount point inside a cell included, N28, point 4
   stands: each right is backed by a current grant from a server.

### 4. Files and directories can be opened without a login

1. A handle opened in a context without a credential holds the following, for
   itself alone and until its release:
   - its open mode and the rights its open established;
   - the object's key and kind, and the volume's id and version;
   - the volume's compared values
     ([volume-incarnation.md](../specs/volume-incarnation.md), 5.1.1);
   - for a directory, the positions of its cookies, and the directory's
     version and a digest of its bytes.
2. These values are only compared, and used to check authority. None is
   served, no other request reads them, and none is a cache entry.
3. Before an operation on the handle reads from the cell, the core asks the
   location service again about the volume id the handle recorded, and
   compares the values. A difference, or a value that is missing, fails the
   operation as stale. The mount point is never resolved again.
4. The object's key and kind in the operation's own reply are compared with
   the handle's. A difference fails it as stale.
5. The rights are those of the open, less any that the operation's own fresh
   reply does not show. A right gained since the open adds nothing. A denial
   sends no data fetch.
6. **A listing goes on** only if the directory, read again with the right to
   list it established by that read, has the recorded version and digest.
   Otherwise it fails as stale before another entry is returned. Here the
   fresh read stands for the current grant and the kept snapshot of C22,
   points 6 and 7. A read that leaves the right undecided does not.
7. Releasing the handle makes no call.

### 5. No open while the right is not known

1. The reader's own fetch decides an undecided right only where no handle is
   opened: in a lookup, in the reading of a mount point's or link's target,
   and in the proof of a path. The result serves that one request.
2. An open of a file or directory whose right stays undecided is refused with
   access denied. This holds with and without a login.

### 6. Each cell on a path is used under its own protection

1. What was obtained without authentication in a cell is used only for that
   cell, and only by a context that has no credential there. It never chooses,
   authorises or fills anything in a cell where the caller has a credential,
   and never enters the cache of a context that has one.
2. So a path may lead from a cell where the caller has a credential into one
   where they have none. The first cell's part is authenticated. The second
   cell's part is served, and labelled in the core, as unauthenticated.
3. A path never leads the other way. A step from a cell where the caller has
   no credential into one where they have a credential is refused, by a mount
   point and by a link the core resolves alike. Such a cell is entered by its
   own name under `/afs`.
4. The cell's admission rules come first. A refused cell stays refused. Where
   the caller's marker says that a login is expected (N4), the answer is that
   a token is required, never unauthenticated data.
5. C21, point 3 stands: a chain with one unauthenticated step never fills the
   shared pool.

### What it supersedes

In ADR 0004, part 1:

- **C8, point 1**, by decision 1. Points 2 and 3 stand.
- **C13, point 1**, for a handle on the dynamic root by decision 2, and for a
  handle without a credential by decision 4: it is bound to what that decision
  lists. For every other handle the point stands.
- **C19, point 1**, by decision 6. Points 2 and 3 stand.
- **C22, point 2**, by decision 5. **C22, points 6 and 7**, for the dynamic
  root by decision 2, and for a listing without a credential by decision 4.
  For everything else they stand.
- **C40, points 1 and 7**, by decisions 1 and 2: a caller capability is keyed
  by its binding and its live attested caller, and a handle on the dynamic
  root by binding, caller and node. Everything else named there stays keyed
  by context and generation.

In ADR 0004, part 4:

- **N28, point 4**, by decision 3, for the dynamic root and the entries in it.

**Points that keep their rule and read with decision 1.** They speak of one
credential context where a caller can now use several cells:

- C45, point 3 and L9, point 1: the binding of a per-user mount is registered
  for the owner's uid and that uid's contexts, one for each cell.
- L17, point 1 and L18, point 10: the contexts are those of the session's own
  logon. A re-authentication by another logon is refused.
- L30, point 6 and L31, point 4: an object is shown as the user's own only by
  the identity verified in that object's own cell.

## Consequences

- One request can follow a path through several cells, and no cell's cached
  state can be read on another cell's authority.
- `/afs` can be listed by anyone on the machine, with no network traffic.
- A program that asks before it enters `/afs` is told yes, and may then be
  refused by the cell. The answer promises nothing about the cell.
- Reading without a login works, and costs more calls: each operation asks
  the location service again, and a listing in several parts reads the
  directory again for each part. Q18 of the namespace specification measures
  the cost.
- **What decision 4 does not protect against.** A restored volume can repeat
  every compared value. An attacker on the network path can forge
  unauthenticated replies so that the values agree. Reading without a login
  has no protection against that attacker, with or without this ADR (C19,
  "Why").
- **What decision 6 costs.** A logged-in user can be led by a mount point into
  a cell where what they read is not authenticated, and an ordinary program
  is not told. The administrator's guide must say so, as O23, rule 3 asks of
  each residual. A site that does not accept it can refuse the cell in its
  configuration.
- An object whose right the client cannot work out can be found but not
  opened. That is every object until the rights table of
  [vl-fs-read.md](../specs/vl-fs-read.md), Q7, is filled, and few after.
- The namespace specification, the layer contract and the specifications in
  the namespace specification's 5.8 follow this ADR in changes of their own.
  Until each has done so, the refusals of its gate stay in force.

**Tests.** Each has a positive control, so that a client that refuses
everything fails it.

1. One request over two cells, with a cached entry in the second: it is served
   under the second cell's context, and refused if only the first cell's
   authority is presented.
2. The caller's generation changes in one of the two cells while the request
   waits: it ends as stale, and no call is sent under the new generation.
3. `/afs` is opened and listed with every cell refused: no packet is sent. A
   cookie from one handle is refused on another.
4. `access` for read and search on `/afs` and on an entry succeeds. With write
   in the mask it fails. For a mount point inside a cell without a grant it
   fails.
5. Without a login: a file is read twice, and the volume's compared value
   changes between the reads. The second read fails as stale. A second part of
   a listing after a changed digest fails and returns no entry.
6. An undecided right: a lookup is served, an open is refused, and no data
   fetch is sent for the open.
7. A path from a cell with a credential into one without is served, and
   nothing of the second cell enters the first context's cache. The reverse
   step is refused before any call to the cell entered. With the marker set
   for the second cell, the answer is that a token is required.

## Alternatives considered

- **One capability for each cell.** The layer would have to know which cell a
  path leads to before the core has resolved it. The choice of authority would
  move into the layer, which C8 exists to prevent.
- **Bind a handle on `/afs` to a made-up cell and context.** Every rule about
  contexts would then need an exception for a context that is none.
- **Let the client answer nothing for `/afs`.** Programs that ask first would
  stop at the root of the filesystem.
- **Bind a handle without a login to less** (Q15, option (b)). Nothing would
  show that a later read comes from the same volume.
- **Refuse every open without a login** (Q15, option (c)). Public cells could
  not be read at all.
- **Let a fetch at the open stand for an undecided right** (Q21, option (b)).
  Every later read would rest on a right nobody established, and a listing in
  several parts would have nothing to go on from.
- **Refuse a path between two protections in both directions** (the first
  reading of Q17). It is the safer reading. A logged-in user could then not
  follow an ordinary mount point into a public cell, and would learn to log
  out or to use another path, which gives them no more protection.

## Review

No round has been held yet.
