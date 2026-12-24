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

### 1. A caller capability names the caller; the core picks the context

1. A caller capability stands for one binding and one live caller, as the
   operating system attests them. On SMB the caller is one authenticated
   session.
2. By itself it reaches no cell. For each cell whose state a request uses, the
   core selects that caller's credential context and its current generation.
3. A request keeps the selection it began with. If what decides it changes, in
   any cell the request uses, the request ends as stale.
4. Private state is opened only with the authority for the cell, context and
   generation it is stored under. The authority for one cell reads nothing of
   another.
5. An operation on a handle in a cell uses the context and generation the
   handle recorded, and selects nothing.
6. When the operating system shows that an account's logon has ended, or that
   a uid now belongs to another account (C41, points 4 and 5; L18, point 12),
   everything of the old caller ends: their capabilities on every binding, and
   their contexts and handles in every cell. When only one SMB session or one
   binding ends, that session's or that binding's capability ends, with the
   handles C41 and L18 end with it. The residual of a reused uid stays as C41,
   point 4 states it.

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
3. A reply that rests on such a fetch is checked at submission for everything
   it used (C16), with the fetch in place of the grant that could not be given.

### 5. Each cell on a path is used under its own protection

1. Within a request, what was obtained without authentication never chooses,
   authorises or fills anything in a cell where the caller has a credential.
   It never enters the cache of a context that has one.
2. A path may lead from a cell where the caller has a credential into one where
   they have none, and on through others where they have none.
3. It never leads back. Once a request has used a cell where the caller has no
   credential, it enters no cell where they have one, by whatever step. Such a
   cell is entered by its own name under `/afs`.
4. A caller operation that names a node, and not a live handle, is judged by
   the path to that node as it is now, under the credentials the caller has now.
   This includes the commands on a metadata-only descriptor (L35, point 6). The
   right to read or list the directory itself is still not needed there.
5. A cell's own admission rules come first. A login that is expected and
   missing is answered as N4, point 4 says, never with unauthenticated data.
6. **The limit of these rules is the request.** On Linux and macOS the operating
   system follows a link by itself (L32, point 2) and sends a new request. The
   core cannot see that a link's text chose it. So a link in a cell without a
   login can send a program to a place in a cell where the user has one. What
   happens there is authenticated and is done with that user's own rights. This
   is a residual, under "Consequences".
7. This ADR does not open the shared pool to such a request. C21, point 3
   stands as written. Until the pool's own design shows how a request that the
   core cannot trace meets it, data fetched for one stays private.

### Not decided here

**Opening files and directories without a login.** What a handle is bound to
when there is no kept grant and no kept incarnation (Q15 of the namespace
specification) gets an ADR of its own. Until that is accepted, such an open is
refused, as the namespace specification's gate has it. Looking up a name,
reading attributes and following a path do not need it.

### What it supersedes

In ADR 0004, part 1:

- **C8, point 1**, by decision 1.
- **C13, points 1, 2 and 4**, and **C18, point 3**, for a handle on the dynamic
  root only, by decision 2: it has no context, generation, grant or
  incarnation, and its opener takes their place.
- **C16, point 3**, only as to what the last check compares, by decision 2,
  point 3 and decision 4, point 3.
- **C19, point 1**, by decision 5: it is read for each cell of a request, in the
  one direction that decision 5 allows.
- **C22, point 2**, its second sentence only, by decision 4. **C22, points 6 and
  7**, for the listing of the dynamic root only, by decision 2.
- **C40, points 1 and 7**, by decisions 1 and 2: a caller capability is keyed by
  its binding and caller, and a handle on the dynamic root by binding, caller
  and node. Every other key stands.
- **C45, point 3**, by decision 1: a per-user mount's binding is registered for
  one owner uid, whose contexts are one for each cell. An item in a cell stays
  bound to the generation of the context for that cell; an item that is the
  client's own is bound to the binding and its owner. The refusal of every
  other uid stands.

In ADR 0004, part 2:

- **L9, points 1 and 3**, in the same words as C45, point 3.
- **L18, point 10**, by decision 1: a re-authentication must be of the same
  account and the same logon, as C41, point 1 counts logons.
- **L35, point 6**, by decision 5, point 4: the path to the node is judged
  before the command is sent. The rest of the point stands.

In ADR 0004, part 3:

- **O22, point 5** and **O23**, by decision 5, points 2 and 6: O23's residual of
  a network attacker gains the two that "Consequences" states. Who is defended
  against does not change.

In ADR 0004, part 4:

- **N5, point 4**, by decision 5, points 2 and 6, as O22, point 5.
- **N28, point 4**, by decision 3, for the dynamic root and the entries in it.

**Points that keep their rule.** Some speak of one credential context where a
caller can now use several cells: in L17, point 1 the contexts are those of the
session's own logon; in L30, point 6 and L31, point 4 the identity is the one
verified in the object's own cell, on a view of one context as before; in L35,
point 6 the context is the caller's for the cell of the directory; in O16,
points 1 and 3 a user sees the state of their own contexts.

## Consequences

- One request can follow a path through several cells, and no cell's cached
  state can be read on another cell's authority.
- Any caller whom a binding serves can list `/afs`, with no network traffic.
- A program that asks before it enters `/afs` is told yes, and may then be
  refused by the cell.
- An object whose right the client cannot work out can be found but not
  opened. That is every object until the rights table of
  [vl-fs-read.md](../specs/vl-fs-read.md), Q7, is filled, and few after.
- Public cells cannot be read without a login until the ADR on such opens.
- **Residual: a path into a cell without a login.** A logged-in user can be led
  by a mount point into a cell where what they read is not authenticated, and
  an ordinary program is not told.
- **Residual: a link out of a cell without a login.** On Linux and macOS a link
  there can send a program to a place of its choice in a cell where the user
  has a credential. That was so before this ADR.
- A site that does not accept either refuses the unauthenticated cell in its
  configuration. The administrator's guide states both, as O23, rule 3 asks.
- The namespace specification, the layer contract and the specifications in
  the namespace specification's 5.8 follow this ADR in changes of their own.
  Until each has done so, the refusals of its gate stay in force.

**Tests.** The namespace specification names them. Each has a positive
control, so that a client that refuses everything fails it.

1. One request over two cells: the authority for the first cell opens nothing
   stored under the second, and the authority for the second does.
2. The caller's generation changes in a cell the request uses: the request ends
   as stale. The same request without a change succeeds, and a change in a cell
   it does not use does not touch it.
3. A uid has contexts and handles in two cells. A check for one cell shows
   another account: the contexts and handles of both end.
4. `/afs` is opened and listed with every cell refused: every name is shown and
   no packet is sent. When the opener ends, the handle ends, also where it was
   passed on.
5. `access` for read and search on `/afs` and on an entry succeeds, and with
   write it fails. For a mount point inside a cell it follows the grant.
6. While the right to an object is undecided, a lookup of it succeeds and its
   open is refused. The same open succeeds once the right is granted, also if a
   step of its path is still undecided.
7. A path from a cell with a credential into one without, and on into a third
   without, is served, and nothing of the last two enters the first context's
   cache. A step from there into any cell with a credential is refused for that
   reason, before that step uses the cell. Each kind of step is tried: a mount
   point, a link the core resolves, `..`, and a name from `/afs`.
8. A node is found through a cell without a login. The caller then has a
   credential only in the node's own cell: an access-control command on a
   metadata-only descriptor of it is refused, and the node's cell is not asked.
   With credentials in both cells it is sent.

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

**The second design** has no review yet.

**Supersession sweep, 2026-12-24.** Searched in the whole repository: each
changed point by its number, "server, volume, object, chunk", "no cache entry,
no shared fetch", and "answer a request made under a credential". The rules
bind the client's code, not a contributor, an agent or a bot, so no process
document changes.

| Hit | What was done |
|---|---|
| ADR 0004: C8, C11, C13, C16, C18, C19, C22, C39, C40, C41, C45, L9, L18, L32, L35, O22, O23, N5, N28 | amended or annotated in place |
| ADR 0004: C21, L17, L30, L31, O16 | keep their words |
| ADR 0005, on the order of C39, point 4 | stands: the lock it names is outside that order |
| `docs/coding-standards.md`, lock order | updated |
| `callbacks.md`, `seams-and-scheduling.md`, their quotations of C39, point 4 | updated |
| the same two, their quotations of C16, point 3 | annotated |
| `seams-and-scheduling.md`, the worked submission in 5.8 | annotated, its change is rows S1 and S2 |
| `rx.md`, its quotation of C19, point 1 | annotated |
| `vl-fs-read.md`, its quotations of C22 and N28; 5.7, point 7 and G6 | annotated, their change is row L2 |
| `vfs-contract.md`, its invariants; 5.2, pinned nodes; 5.3; 5.9, points 1 and 2 | annotated, their changes are rows V1, V3 to V5, V8, V10 and V11 |
| `namespace.md`, its quotations in section 1 | annotated as a whole |
| `namespace.md`, 5.6 to 5.8, 7, 8, 10.5 and 13 | not changed here: its gate refuses what this ADR allows, until its own change |
| `docs/research/2026-11-30-per-account-identities*.md` | not changed: dated research that quotes ADR 0004 as it was |

Rows are those of the namespace specification's 5.8. Row A8 and rows I4 and V8,
as far as they rest on Q15, wait for the ADR on opens without a login.
