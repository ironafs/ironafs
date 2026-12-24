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
3. A caller operation never changes that selection. If anything that decides
   the caller's context, generation or admission in any cell changes between
   its arrival and its submission, it ends as stale. It does not choose again,
   and neither does a retry of it.
4. A store of private state is never opened with a caller capability or with
   a bare context id. It takes an authority for the cell, context and
   generation of the entry's own key, and refuses any other. So the authority
   for one cell reads nothing of another.
5. An operation on a handle in a cell uses the context and generation the
   handle recorded. It selects nothing. A change of the caller's selection in
   another cell does not touch it; what a change in its own cell does is C14's.
6. **When a caller ends.** Two endings are told apart. In both, the caller's
   record, their capability, their handles on the dynamic root and their caller
   operations in progress end together, and a later request makes a new caller.
   - **The account or the logon ends.** On Windows: the logon session ends
     (L18, point 12). On Linux and macOS, where every session of one uid is
     one caller (C41, point 2): on the evidence of C41, point 4, that is, the
     uid's last session ends, the user's IronAFS agent exits at logout, or a
     check of the account instance fails, for whichever cell it was made. Then
     every caller record of that uid or logon ends, on every binding. Every
     credential context it has, in every cell, with a credential or without,
     is retired (C18, point 7), and its handles are revoked.
   - **Only a session or a binding ends:** an SMB session logs off or is cut
     (L18, points 5 and 11), or a binding goes. Then only that session's or
     that binding's caller record ends. What this does to a context is as C41
     and L18 say.
7. The residual of a reused uid stays as C41, point 4 states it. Until the
   host gives one of these signals, a successor account with the same uid is
   the same caller. The expiry of a token and `unlog` end that token's use, as
   C41 says; they do not end the caller.

### 2. `/afs` itself has a handle of its own

1. A handle on the client's own dynamic root is bound to the binding, the
   live attested caller and the node, and to the list of names it was opened
   on. It has no cell, no context, no generation and no incarnation, and no
   rights that a server gave.
2. It allows the listing of `/afs`, its own release and `unsubscribe`, which
   succeeds on any handle. It allows nothing in any cell. It needs no login
   and contacts no cell.
3. The cookie 0 starts the listing, from the list the handle was opened on.
   Any other cookie is good only on the handle the core issued it for, and is
   checked against that list. A cookie this handle was not given is stale, even
   if another handle on the same list was given it. No grant and no incarnation
   is asked for, because no server's data is shown.
4. **The check at submission.** For the dynamic root and for a cell's entry in
   it, some replies use no private entry and nothing a server sent, neither to
   make them nor to be allowed to: to a lookup of a name in `/afs`, to
   attributes, `access` and `rights`, and to the open and the listing of the
   root. Such a reply has no context, generation or grant to check. The check is
   then of the binding, the live caller or the handle, the node, and the
   revision of each list, configuration and discovery result it was made from.
   For a listing that is the list the handle was opened on. If a reply did use
   anything of a cell, each such thing is checked as always, also where the
   reply's own bytes are the client's. Everything else of C16 applies to both.
5. A descriptor for `/afs` passed to another process keeps this handle's
   authority and nothing more: the listing, until the handle's release or its
   opener's end. The receiving process is not asked for and gives it nothing. A
   command that is given such a descriptor is refused as "not in AFS" (L35,
   point 3).

### 3. The client answers for its own directories

1. For the dynamic root and for a cell's entry in it, the client itself
   answers `access`: a question about read, about search, or with no right in
   it is answered yes. A question that holds write is refused, whatever else
   it holds. The separate `rights` report shows no AFS right for these nodes.
2. The answer is not a grant. It opens nothing, is kept as nothing, and says
   nothing about the cell behind an entry. The operation that enters the cell
   is decided as any other in that cell.
3. For every other node, a mount point inside a cell included, N28, point 4
   stands: each right is backed by a current grant from a server.

### 4. Files and directories can be opened without a login

Such a handle is for reading. It allows `read`, `read_directory`, the reading
of its object's information, and the local clean-up of point 7. Everything else
that takes a handle is refused on it: a write or any other change, a lock, and
a subscription to changes. An open that asks to write is refused in a context
without a credential. Allowing more is a decision of its own.

1. A handle opened in a context without a credential is bound to all that C13,
   point 1 names, but for the volume's incarnation: its context and
   generation, the node, the open mode, the binding and the rights at open. In
   place of the incarnation it holds, for itself alone and until its release:
   - the object's key and kind, and the volume id and version its open chose;
   - the volume's compared values
     ([volume-incarnation.md](../specs/volume-incarnation.md), 5.1.1);
   - for a directory, once its listing has begun, the cookies it was given,
     and the directory's version and a digest of its bytes.
2. Only operations on this handle use these values. The object's key, the
   volume id and the version address its calls; the rest is compared and
   checks authority. None is served, and none is a cache entry.
3. Every operation on the handle rests on evidence of its own, but for the
   local clean-up of point 7. Before it, the core asks the location service
   again, in the handle's context, about the volume id the handle recorded,
   and compares the values. A difference, or a value that is missing, fails
   the operation as stale. The mount point is never resolved again. This holds
   also for an operation the client could answer by itself. An operation that
   cannot have the evidence is refused. A grant minted for the operation holds
   these values where C22, point 4 has the incarnation, and ends with the
   operation.
4. After that check, a live handle is reason enough to send a status request
   for its own recorded object, in its own context: no lookup grant and no path
   is asked for again. The call is addressed by the recorded key and the reply
   is matched to the call. The kind it gives, and any identity it gives, are
   compared with the handle's. A difference fails the operation as stale.
5. The rights are those of the open, intersected with those that a status
   reply obtained for this operation shows (C13, point 2). That reply comes
   before any data is fetched; a denied right fetches none. The status that
   comes with the data is checked in the same way before the data is
   delivered. A right that is undecided is not shown. A right gained since the
   open adds nothing. Where opens cannot be told apart (C13, point 3), this
   evidence is a part of finding the handle live, and any reduction revokes the
   handle.
6. **A listing.** The cookie 0 starts it, or starts it again: the directory is
   read, and its version and digest are recorded in place of any older ones,
   whose cookies are then stale. Any other cookie must be one this handle was
   given since. The listing goes on only if the directory, read again with the
   right to list it shown by that read, has the recorded version and digest.
   Otherwise it fails as stale before another entry is returned. Here the fresh
   read stands for the current grant and the kept snapshot of C22, points 6
   and 7.
7. Local clean-up (`release`, `release_directory`, `unsubscribe`) makes no
   call.
8. **At submission** the check is of the binding, the live handle, its context
   and generation, the node, and the evidence of this operation: the fresh
   location answer, the status, and the network generation at each call.
9. C13, points 2 to 4, C14, points 1 to 3 and 5, and C15 apply to such a
   handle. So it is revoked when its context installs a token for that cell
   (C14, point 3).

### 5. No open while the right is not known

1. The reader's own fetch decides an undecided right only for a lookup, for
   the reading of a mount point's or link's target, and for the proof of a
   path, that of a path to an object being opened included. The result serves
   that one request. The status that comes with it is evaluated again. If it
   grants the right, the checks of C16 are the ordinary ones, under that grant.
   If it denies it, the request is refused. Only if the right is still
   undecided does the request's own fetch stand in for a grant, and for that one
   right only. That fetch keeps its own fences, the rights generation and the
   network generation it was made under, and these are checked at submission
   with everything else the reply depends on.
2. An open of a file or directory whose own right stays undecided is refused
   with access denied. This holds with and without a login.

### 6. Each cell on a path is used under its own protection

1. What the core obtained without authentication never authorises or fills
   anything in a cell where the caller has a credential, and never enters the
   cache of a context that has one. Within a request it never chooses anything
   there. Point 7 has the one case that the core cannot see.
2. So a path may lead from a cell where the caller has a credential into one
   where they have none, and on through others where they have none. The part
   in the first cell is authenticated. The parts in the others are served, and
   labelled in the core, as unauthenticated.
3. **A path never leads the other way.** Once a request has used a cell where
   the caller has no credential, it goes on into no cell where they have one,
   however it would get there: by a mount point, by a link the core resolves,
   by `..`, or through `/afs`. It is refused before any use of that cell. The
   rule is about the whole request, not about two neighbouring cells. Such a
   cell is entered by its own name under `/afs`. Checking again, at submission
   or in a retry, what the request already used on its way is not going on.
4. **An object reached earlier is judged by its path now.** An operation that
   names a node, and not a live handle, proves the node's path from `/afs` down
   first, under the caller's own authority as it is at that moment, with point
   3. So a node found through a cell without a credential is not usable in a
   cell where the caller has since got one. This includes the commands on a
   metadata-only descriptor (L35, point 6): the path is proven before the
   command is sent. The right to read or to list the directory itself is still
   not needed there.
5. Every cell's admission rules come first. A refused cell stays refused. Where
   the caller's marker says that a login is expected and there is no usable
   token, the answer is the one N4, point 4 gives, never unauthenticated data.
6. C21, point 3 stands: a chain with one unauthenticated step never fills the
   shared pool.
7. **Where the operating system follows links** (Linux and macOS, L32, point
   2), the core does not see that a new request came from a link's text. Point
   3 cannot stop a link in an unauthenticated cell from sending a program to a
   place in a cell where the user has a credential. What happens there is
   authenticated, and is done with that user's own rights and no more; the
   place was chosen by whoever wrote or forged the link. This is a residual,
   under "Consequences". The new request has a chain of its own, from a name
   under `/afs` that any program of that user could have asked for.

### What it supersedes

In ADR 0004, part 1:

- **C8, point 1**, by decision 1. Points 2 and 3 stand.
- **C13, points 1, 2 and 4**, for a handle on the dynamic root, by decision 2.
  **C13, point 1**, for a handle without a credential, by decision 4: only the
  volume's incarnation is replaced. **C13, point 3**, for such a handle: its
  check of liveness includes decision 4's evidence. For every other handle all
  of C13 stands.
- **C16, point 3**, only as to what the last check compares: by decision 2,
  point 4, for a reply that uses nothing of a cell; by decision 4, point 8, for
  a handle without a credential; and by decision 5, point 1, for a right that
  is still undecided after the fetch. The check itself, its place and its time
  stand.
- **C18, point 3**, for a handle on the dynamic root, which has no context: by
  decision 2, point 5, its opener's authority takes that place.
- **C19, point 1**, by decision 6. Points 2 and 3 stand.
- **C22, point 2**, its second sentence only, by decision 5. **C22, point 4**,
  for a grant minted for one operation on a handle without a credential, by
  decision 4, point 3: the compared values stand for the incarnation. **C22,
  points 6 and 7**, for the dynamic root by decision 2, and for a listing
  without a credential by decision 4. For everything else they stand.
- **C40, points 1 and 7**, by decisions 1 and 2, for two things only: a caller
  capability is keyed by its binding and its live attested caller, and a handle
  on the dynamic root by binding, caller and node. Every other key stands, in
  each of the three groups of point 7: the durable owner's, those of context
  and generation, and the connection's.
- **C45, point 3**, by decisions 1 and 2: a per-user mount's binding is
  registered for one owner uid, whose contexts are one for each cell. An item
  in a cell stays bound to the generation of the context for that cell. An
  item that is the client's own has no generation, and is bound to the binding
  and its owner. The refusal of every other uid stands.

In ADR 0004, part 2:

- **L9, points 1 and 3**, in the same words as C45, point 3. Point 2 stands.
- **L18, point 10**, by decision 1: the check at a re-authentication is that it
  is the same account and the same logon, as C41, point 1 counts logons,
  instead of the same credential context.
- **L35, point 3**, by decision 4: for a descriptor whose handle has no
  credential, decision 4's evidence stands for the check of the incarnation.
  By decision 2, a descriptor of the dynamic root is refused. **L35, point 6**,
  by decision 6, point 4: the node's path is proven first.

In ADR 0004, part 3:

- **O23**, by decision 4 and by decision 6, points 2 and 7: the residual of a
  network attacker gains the three that "Consequences" states. Who is defended
  against does not change.

In ADR 0004, part 4:

- **N5, point 4**, by decision 6, point 7, for one case only: a link's text that
  the operating system read in a cell without a credential and followed by
  itself. For everything the core does, the point stands.
- **N28, point 4**, by decision 3, for the dynamic root and the entries in it.

**Points that keep their rule and read with these decisions.** Some speak of
one credential context where a caller can now use several cells:

- L17, point 1: the contexts are those of the session's own logon.
- L30, point 6 and L31, point 4: an object is shown as the user's own only by
  the identity verified in that object's own cell. A view is still bound to one
  verified context.
- L35, point 6: the context is the caller's for the cell of the directory.
- C21, point 3: the inputs it counts are those the core used for the request.
- O16, points 1 and 3: a user sees the state of their own contexts.
- O22, point 5, and N5, point 4 but for the case above, state C19's rule in
  other words, and read as decision 6 does.

## Consequences

- One request can follow a path through several cells, and no cell's cached
  state can be read on another cell's authority.
- Any caller whom a binding serves can list `/afs`, with no network traffic.
- A program that asks before it enters `/afs` is told yes, and may then be
  refused by the cell. The answer promises nothing about the cell.
- Without a login a file can be read, and not changed, locked or watched for
  changes, also where a server would let anyone write.
- Reading without a login works, and costs more calls: each operation asks
  the location service again, and a listing in several parts reads the
  directory again for each part. Q18 of the namespace specification measures
  the cost.
- **What decision 4 does not protect against.** A restored volume can repeat
  every compared value. An attacker on the network path can forge
  unauthenticated replies so that the values agree, or answer for another
  object. Reading without a login has no protection against that attacker,
  with or without this ADR (C19, "Why").
- **What decision 6 costs.** A logged-in user can be led by a mount point into
  a cell where what they read is not authenticated, and an ordinary program
  is not told. A site that does not accept it can refuse the cell in its
  configuration.
- **What decision 6 cannot stop.** On Linux and macOS a link read in an
  unauthenticated cell can send a program to a place of its choice in a cell
  where the user has a credential (point 7). That was so before this ADR: the
  operating system follows the link either way. A site that does not accept it
  refuses the unauthenticated cell.
- The administrator's guide states all three, as O23, rule 3 asks of each
  residual.
- An object whose right the client cannot work out can be found but not
  opened. That is every object until the rights table of
  [vl-fs-read.md](../specs/vl-fs-read.md), Q7, is filled, and few after.
- The namespace specification, the layer contract and the specifications in
  the namespace specification's 5.8 follow this ADR in changes of their own.
  Until each has done so, the refusals of its gate stay in force.

**Tests.** Each has a positive control, so that a client that refuses
everything fails it.

1. One request over two cells, with a cached entry in the second. Under the
   second cell's authority the store serves the entry, and the test shows that
   it was a hit. Given the first cell's authority, the same store refuses.
2. The caller's generation changes in one of the two cells while the request
   waits: it ends as stale, and no call is sent under the new generation. The
   same wait without a change succeeds. A read on a handle in a third cell is
   not touched by the change.
3. `/afs` is opened and listed in several parts with every cell refused: every
   name is shown, and no packet is sent. On a second handle on the same list, a
   cookie given only to the first is stale. When the caller ends, the handle
   is void. A passed descriptor goes on listing while its opener lives.
4. `access` for read, for search and for nothing on `/afs` and on an entry
   succeeds; with write in the question it fails; `rights` shows none. For a
   mount point inside a cell it fails without a grant and succeeds with one.
5. Without a login, a file is read twice and a directory is listed in two
   parts: both succeed while nothing changes. The second read is stale if only
   a compared value of the volume changed. The second part is stale, and shows
   no entry, if only the directory's bytes changed and its version did not. A
   token installed between the two revokes the handle. On the same handle a
   write, a lock and a subscription are each refused, and each succeeds on a
   handle with a credential and the right.
6. An undecided right on a file and on a directory: a lookup is served, the
   open is refused, and no data of the object itself is fetched for the open.
   The same open succeeds once the right is shown. With a test evaluator that
   gives each object an outcome of its own, an open succeeds whose path, and
   not its object, holds the undecided right. A fetch whose status then grants
   the right is checked under that grant, one that denies it is refused, and
   one that leaves it undecided is stopped by a change of the network
   generation before submission.
7. A path from a cell with a credential into one without, and on into a third
   without, is served, and nothing of the last two enters the first context's
   cache. A path that then goes on into any cell with a credential is refused
   for that reason and no other, before that step makes a call to the cell or
   reads its private state: by a mount point, by a link the core resolves, by
   `..`, and by a link that names `/afs` first. Each of these cells can be
   entered by its own name. With the marker set and no token, the answer is
   that a token is required; with a token that expired by trusted local
   evidence, that it expired; with a token the server refused, that the server
   refused it.
8. A node in one cell is found through a mount point in another while the
   caller has a credential in neither. The caller then gets one in the node's
   cell. An access command on a metadata-only descriptor of the node is refused, and
   nothing is sent. With a descriptor opened by the cell's own name it is sent.
9. A uid has contexts in two cells, and a handle in the second. A token
   installation for the first shows another account instance: both contexts are
   retired, the handle is revoked, and the next request in the second cell has
   no credential.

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
- **Compare only the two neighbouring cells at each step.** A path could then
  leave a cell with a credential, pass one without, and come back in through
  `/afs` or `..` to a place that unauthenticated data chose.
- **Refuse a path between two protections in both directions** (the first
  reading of Q17). It is the safer reading. A logged-in user could then not
  follow an ordinary mount point into a public cell, and would learn to log
  out or to use another path, which gives them no more protection.

## Review

**Round 1, 2026-12-24,** on commit `34ceea06`. `codex:gpt-6.3-astra`, xhigh,
codex CLI, read-only: FAIL, 2 blockers, 11 majors, 5 minors.
`gemini:gemini-4-neon-high`, Antigravity CLI: its run was inconclusive, because
it did not read its brief back as asked. Its eight findings were checked
against the text like the others, and count as no verdict. Both seats are
uncalibrated on IronAFS for an ADR. Every finding was confirmed at its source.
One batch, `aa80086e`, answered them; round 2 found some of them answered only
in part:

- a path is one-way for the whole request, not from one cell to the next, and
  the links an operating system follows are a stated residual (decision 6);
- a path may go on through several cells without a credential (decision 6);
- a handle without a login keeps every binding of C13 but the incarnation, and
  each of its operations needs evidence of its own (decision 4);
- the end of a caller follows C41's evidence, and a handle in one cell is not
  touched by a change in another (decision 1);
- cookies belong to one handle (decisions 2 and 4);
- C16, point 3, C45, point 3, L9, points 1 and 3, L18, point 10 and O23 are
  named as partly superseded, and C40, point 7 keeps its three groups;
- the tests can each fail for the reason they name;
- C5, point 1 says "three callers" everywhere, and the sweep was made.

**Round 2, 2026-12-24,** on commit `aa80086e`, the same two seats.
`codex:gpt-6.3-astra`, xhigh: FAIL, 1 blocker, 7 majors, 5 minors.
`gemini:gemini-4-neon-high`, with repository access: FAIL, 2 blockers, 3 majors,
4 minors. Every finding was confirmed at its source. The second batch:

- a failed check of the account instance ends every context of that uid, not
  only the one that asked (decision 1; C41, points 2 and 4);
- an operation that names a node proves its path first, an access command on a
  metadata-only descriptor included (decision 6, point 4; L35, point 6);
- a handle without a login is for reading only (decision 4), which removes
  every question about its writes, locks and subscriptions;
- decision 6, point 1 speaks of what the core does, and the link that an
  operating system follows is a named exception of N5, point 4;
- the checks at submission are stated for each case, and a fetch that decides a
  right is evaluated first (decisions 2, 4 and 5; C16, point 3; C22, point 4);
- a descriptor for `/afs`, the cookie 0, a listing begun again, and a status
  request for a live handle have their rules (decisions 2 and 4);
- C13, points 3 and 4, C18, point 3, L35, points 3 and 6, and N5, point 4 are
  named as partly superseded, and C7, point 5 and C41 as amended;
- O23 has three residuals, tests 3 and 5 to 7 are stricter, and 8 and 9 are new;
- the sweep has the quotations it had missed.

**Supersession sweep, 2026-12-24, made again after round 2.** Searched in the whole repository: each
changed point by its number, "server, volume, object, chunk", "two callers",
"no cache entry, no shared fetch", and "answer a request made under a
credential". The rules bind the client's code, not a contributor, an agent or
a bot, so no process document changes.

| Hit | What was done |
|---|---|
| ADR 0004: C5, C7, C8, C11, C13, C16, C18, C19, C20, C22, C39, C40, C41, C45, L9, L18, L32, L35, O23, N5, N28 | amended or annotated in place |
| ADR 0004: C21, L17, L30, L31, O16, O22 | keep their words; read as "What it supersedes" says |
| ADR 0005, on the order of C39, point 4 | stands: the lock it names is outside that order |
| `docs/coding-standards.md`, lock order | updated |
| `opaque-reference-hmac.md`, the limit of C5's exception | updated |
| `callbacks.md`, `seams-and-scheduling.md`, their quotations of C39, point 4 | updated |
| the same two, their quotations of C16, point 3 | annotated |
| `seams-and-scheduling.md`, the worked submission in 5.8 | annotated, its change is rows S1 and S2 |
| `volume-incarnation.md`, its quotation of C20, point 1; 5.4, point 1 | updated; annotated, its change is row I4 |
| `rx.md`, its quotation of C19, point 1 | annotated |
| `vl-fs-read.md`, 5.7, point 7 and G6 | annotated, their change is row L2 |
| `vl-fs-read.md`, its quotations of C22 and N28; 5.1.4, point 4 | annotated; the live handle added |
| `vfs-contract.md`, 5.3 and 5.5, point 3 | annotated, their changes are rows V1, V8 and V10 |
| `vfs-contract.md`, its invariants; 5.2, pinned nodes; 5.9, points 1 and 2 | annotated, their changes are rows V3 to V5 and V11 |
| `namespace.md`, its quotations in section 1 | annotated as a whole |
| `namespace.md`, 5.6 to 5.8, 7, 8, 10.5 and 13 | not changed here: its gate refuses what this ADR allows, until its own change |
| `ironafs-crypto`'s own description and the purpose list of `xtask` | true as they stand: neither has the third use yet. They change with the code that adds it |
| `docs/research/2026-11-30-per-account-identities*.md` | not changed: dated research that quotes ADR 0004 as it was |

Rows are those of the namespace specification's 5.8.
