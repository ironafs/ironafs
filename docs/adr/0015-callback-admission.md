<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0015: When the client answers a fileserver's callbacks

Status: proposed (2026-12-24). Its design issue is not filed yet. Class S.
If accepted, it partly supersedes firm lines of four points of
[ADR 0004](0004-architecture.md), for incoming connections only: C40,
points 1 and 7, and N7, points 1 and 5. "What it supersedes" quotes them.
Numbers 0012 to 0014 are held by drafts that have not landed.

## Context

Read from the project's own text (INSPECTED at `830cdbdd`). Nothing here
is measured.

1. **A fileserver calls the client.** It opens an Rx connection to the
   client's callback service to break a promise, to reset callback state or
   to probe. Before rxgk nothing it sends is authenticated (C31). The
   service accepts the null class only
   ([callbacks.md](../specs/callbacks.md), 5.1.1, point 2).
2. **Our answer is a packet that leaves.** Rx acknowledges the call and
   sends a reply, on an rxnull connection.
3. **Four firm points forbid that connection as written.** C40, points 1
   and 7, key every Rx connection by a credential context, and a connection
   that a peer opens has none. N7, point 1, creates every connection
   through one function, and that function never sees this one. N7, point
   5, lets rxnull packets leave only for a context without a token, and a
   user with a token is the very user whose files need breaks.
4. **Other firm points expect such calls.** C24, points 2 and 7, say what a
   break received before rxgk may do. N22, point 7, says how an extended
   callback without protection is handled. So two parts of ADR 0004
   disagree, and only a superseding ADR can settle it
   ([README](README.md), "Changing a decision").
5. **N7, points 2 and 6, do not reach it.** Both stay whole. Point 6 judges
   a "connection to a server of a cell", which is one the client opens.
   Point 2 has three sentences, read here on their words:
   - "It runs again on failover, on a volume move and on a token change."
     "It" is the function of point 1, which makes no incoming connection.
   - "The connection key is the one C30 defines (C30, point 3)." This says
     which key is meant, not which connections have one. The line that
     gives every Rx connection that key is C40, point 7.
   - "When an applicable restriction rises (a pin, a floor, a policy),
     connections below it are closed, and sends queued on them are fenced:
     a request not yet sent runs through this function again; a mutation
     already sent follows the lost-reply rule (C28)." What is queued on
     these connections is the client's own requests and mutations, and an
     incoming connection carries neither. Nor is it "below" anything:
     floors and pins compare profiles, rxnull is none (N1, points 3 and
     6), and `anonymous` is a switch of the function of point 1 (N1, point
     3), so it is not applicable where that function is not.
6. **A lost break can mean stale data.** While a server is trusted, cached
   data is served with no further check until its promise ends (C32, point
   3; callbacks.md, 5.6, point 5). So the client must never refuse
   callbacks while it relies on promises.

## Decision

An **incoming connection** is an Rx connection that a peer opens to the
client's callback service. A **fileserver connection** is one the client
opens to a fileserver, which N7 must permit. **Admission** is open or
closed: whether the client accepts incoming connections. It is not the
admission of users' requests, which O19 blocks. A **run** is one life of the
daemon process.

Points 1 to 6 are **Firm**, as security invariants. Point 7 is **Working**.

1. **An incoming connection has no credential context.** It is not keyed by
   one. Rx finds it by its connection lookup
   ([rx.md](../specs/rx.md), 5.6, point 6): the receiving endpoint with its
   generation, the peer's endpoint, the direction, and the wire identity its
   peer chose. So it is kept apart from the connections the client opens. The
   client never makes a
   call on it. It holds no token, no capability, no grant and no cache
   namespace. Every connection the client opens stays keyed as C40, points 1
   and 7, say, a keepalive's included.

2. **The invariant.** While a fileserver connection exists, admission is
   open. A run starts with admission closed and with no such connection.
   Only the opening step (point 4) opens admission, and only the closing
   (point 5) closes it. Nothing else does: not the end of the last promise,
   of the last server's callback record or of the last token, and not a
   change of any other setting. While admission is closed, an incoming
   packet opens nothing and gets no answer.

3. **What an incoming connection may do.** What a received call may do is
   C24's and C31's: it may lower trust and never raise it. What may be sent
   back is limited to the answers of C31's closed list and the Rx packets
   that carry or end that call, within Rx's caps and, until the peer has
   answered Rx's reachability test, its budget for an unverified source
   ([rx.md](../specs/rx.md), 5.10, points 2 to 7). Of all settings, only
   `fips = "require"` closes an incoming connection, and it does so by
   point 5 of this ADR: a rise of a floor, a pin or `anonymous` closes
   none. This ADR gives no
   permission for any rxnull connection that the client opens.

4. **The opening step.** Every fileserver connection comes into being in
   one step, made when the client is about to call that server. The step:
   1. reads the `fips` setting in force, itself, never an earlier copy.
      Under `require` it opens nothing, and the request goes back to N7's
      function;
   2. opens admission, if it is closed;
   3. enters the connection in the client's connection table. No call can
      use it before that.

   The server's callback state record (callbacks.md, 5.6, point 1) must
   exist, for the local endpoint in use, before the first packet of that call
   is handed to the transport. So a server that calls back before it answers
   its first call is heard and known, and so is one called for the first time
   after `fips` has left `require`. This holds for a call from an address the
   client can match to that server. From any other, as through NAT64, an
   identity call gets no answer (callbacks.md, 5.6, point 9, row I2), and a
   server that waits for one may let the first call time out (gate 1).

5. **The closing.** It runs only when `fips` becomes `require`, in this
   order:
   1. `require` is in force, with the rest of the reload that set it. This
      is ordered against every opening step: a connection is either in the
      table before it, or refused after it;
   2. every connection the client opened is closed (N7, point 2) with the
      `close` of the seams specification
      ([seams](../specs/seams-and-scheduling.md), 5.4, points 4 and 5),
      which never waits for a call, a peer or the `rx` loop's next turn,
      and leaves the connection table. A reply that was being accepted, or
      had been handed to its caller, before its connection's `close` can
      still reach the core. Step 3 keeps it out;
   3. every server's **suspect epoch advances and its callback trust
      ends**, whatever its trust was: each server key, on both address
      families, takes the advance and the lowering that callbacks.md
      already defines (5.6, points 6 and 11), at once and not at a tick.
      So every cached entry of every fileserver, in every context, is
      suspect, and every reply to a fetch or a keepalive sent before this
      step that the core has not yet accepted fails its fence: it installs
      nothing, reaches no request and raises no trust (C16, point 2;
      callbacks.md, 5.6, points 3 and 11). Grants are revoked and the
      operating system's caches are invalidated, as for a break of every
      cached file (C24, point 6; C16; C17). This is recorded in the core
      and, as for a break, waits for no binding (C16, points 1, 5 and 6);
   4. admission closes, and every incoming connection is fenced. Once this
      step has returned, the transport accepts no packet on any of them.

   **What step 3 does not reach.** It takes effect in the core at once, and
   outside it as for any break. A binding in its own process may still write
   a reply it already holds, until it applies the advance (C16, point 6).
   Pages already resident in a live mapping may stay readable (C15, point
   2). Volume location entries are not covered: they say only which server to
   ask, and keep their own lifetimes (C33, point 7).

   **Connections to other servers,** such as volume location servers, do not
   pass through the opening step. One that N7 permitted just before step 1
   could be opened after step 2 and send under `require`. So no build admits
   an incoming connection until every connection the client opens is ordered
   against step 1 as a fileserver connection is.

   **Closing never waits** for a call, a peer, a binding or I/O that can
   block. It waits only for short locks (point 7). Until it has ended,
   `require` is in force, nothing is opened and every later reload waits.

   **Reloads are serialised across it, whole.** No later reload, of the
   configuration or of policy and whatever keys it changes, takes effect
   before step 4 has returned. Then all of it that applies without a restart
   takes effect together.

   Leaving `require` does nothing else: it opens nothing and marks nothing.
   No call can have been made while admission was closed, so nothing cached
   is newer than step 3, and each entry is checked again before use. Bytes,
   handles and journal records are kept (C24, points 3, 5 and 6). This
   holds whether or not the change also retires the credential generations
   (C18, point 7).

6. **An old period sends nothing.** An incoming connection belongs to the
   open period it was admitted in. It sends nothing after that period ends,
   even if admission has opened again since.

7. **Working: how it is kept.** One admission value holds "open" or
   "closed" and a number that rises at each change. One short lock, private
   to the code that runs the `rx` loop, guards it. The loop holds that lock
   while it admits a connection, and across the check of the value and the
   non-blocking send of each datagram on an incoming connection, as it
   holds a connection's send lock (seams, 5.4, point 4). A change of the
   value takes the same lock and must get it after at most the hold in
   progress. An ordinary mutex does not promise that: the loop could take it
   again and again. The code change says how it is kept.
   Reading the number without the lock is not enough: the loop could be
   paused between the check and the send. The core changes the value
   directly, not by a message on a lane, since the lanes have no order
   between them (seams, 5.4, point 8). Revisit if: the `rx` loop design
   cannot hold one lock at each send on an incoming connection, or the
   closed time must be able to keep a server's promises.

### What it supersedes

Only for incoming connections. For every connection the client opens, each
line stands.

| Point (Firm) | The line | For an incoming connection |
|---|---|---|
| C40, point 1 | "Tokens, Rx connections, caller capabilities, grants and cache namespaces are keyed by one daemon-issued **credential context** id." The words "Rx connections" only | point 1 |
| C40, point 7 | "the connection key (C30, point 3), with the suite after the handshake: Rx connections." | point 1 |
| N7, point 1 | "Every connection is created through one pure function." | point 2 |
| N7, point 1 | "rxnull is reached only through it." | point 2 |
| N7, point 5 | "**no packet leaves on a connection the predicate does not permit.**" | point 2: no packet leaves on one unless admission is open, in the period that admitted it |
| N7, point 5 | "rxnull packets leave only when `anonymous = "allow"` and the context has neither a token nor authenticated intent for that cell (point 1)." | the same |

The other two sentences of N7, point 5, on the floor and the pin, compare
security profiles, and rxnull "is not a profile" (N1, point 3). Point 6
keeps its opening sentence, "**The predicate**, written once and used by
points 1 and 5": both still use it for every connection the client opens.
Point 2 stays whole (Context, point 5).

### The cases

| Case | Callbacks | What the client relies on |
|---|---|---|
| The daemon has started, no fileserver call yet | refused, no answer | nothing: promises do not survive a restart (C26, point 3) |
| No token and `anonymous = "deny"` since the start | refused: no connection was permitted | nothing |
| No token, `anonymous = "allow"` | admitted from the first call | fresh reads only (C20) |
| A valid token, `anonymous = "deny"` | admitted from the first call. Our answers are rxnull | promises, with their breaks |
| The server calls back before it answers the first call | admitted (point 4) | the call can complete if the client can match the address; if not, gate 1 |
| The last callback record ends as a call to another server starts | admitted all along (point 2) | no break is missed |
| The token has expired, or `unlog` | still admitted | access has stopped (C18, point 7); a break only lowers trust |
| Two contexts on one server | one admission for both | each break applies in every context (C31) |
| `fips = "require"` at the start | refused | nothing: every cell is refused (O31, point 4) |
| The same, then `fips` leaves `require` and no call is made | still refused (point 5) | nothing |
| `fips` becomes `require` while files are cached | closed after everything is suspect | nothing can be revalidated, so every read that reaches the core after step 3 fails and returns no old data. What had left the core before is point 5's "What step 3 does not reach" |
| A reload makes the policy incompatible, or unreadable with no good copy (O19, points 3 and 9) | as before the reload | O19 blocks users' new requests and fences their grants; a break still only lowers trust |
| `fips` returns from `require` | refused until the next call to a fileserver, whose opening step opens admission first | each entry is checked before use |
| N7 permits a connection, then `fips` becomes `require` | the opening step refuses it (point 4) | nothing |
| The same, and `fips` leaves `require` before the step | refused until closing has finished. If another restriction or the credential has changed too, N7's function runs again first. If the connection is still permitted, its opening step opens admission first | each entry is checked before use |
| A fetch or a keepalive is in flight when `fips` becomes `require` | closed | nothing: a reply not yet accepted is refused, and one accepted earlier fails its fence, also after `fips` has left `require` (point 5, steps 2 and 3) |
| A second reload arrives during the closing | closed first | all of that reload waits, then takes effect as one (point 5) |
| `fips = "auto"` and the system's switch is on | as with the switch off: the null class uses no cipher that O31, point 4, refuses | as with the switch off |
| The state directory was lost | refused until a permitted connection; the rules of N11, point 6, for our own calls are unchanged | nothing |
| The marker store or one cell's generation record cannot be read | unchanged: N4, point 10, and N27, point 6, limit requests and connections the client makes | breaks still lower trust |
| A break from an address no known server has, as through NAT64 | admitted; within the budget for such addresses it suspends the files it names (C34, point 6; callbacks.md, 5.6, point 9, rows B2 and B4) | those files are checked again. A break over the budget is dropped: gate 3 |
| A stranger sends to the port before the first call | no answer | nothing |
| A stranger sends to the port later | answered within C31's list and point 3's limits; an identity call from an unknown address gets nothing | trust can only fall |

## Consequences

**What it costs.**

- `anonymous = "deny"` does not silence the callback port. Once the client
  has prepared its first call to a fileserver, even one it never sends, it
  answers callbacks with rxnull until the daemon stops or `fips` becomes
  `require`, even if every user has logged out. The administrator's
  guide says so. A site that must send no rxnull packet at all sets
  `fips = "require"`, which today refuses every cell. A host firewall on
  the port also stops breaks from arriving.
- Any host that can reach the open port can draw answers. Rx bounds the
  memory they hold and the answers to a peer it has not verified. No rule
  bounds the total rate of answers to verified peers (callbacks.md, section
  8).
- Such a host can also slow or stop the client's own traffic for a time,
  since callbacks and the replies to our calls share one socket for each
  address family. One source can fill Rx's held allowance and pause that
  socket. Every server on that family is then checked again (rx.md, 5.10,
  points 5 and 6). This needs no file id and no server's address.
- With forged breaks it can force files to be checked again. Aimed at one
  file, it can make reads of that file fail with `Stale` (callbacks.md,
  section 8). Nothing it sends raises trust. But it can spend the budget for
  unknown addresses, so that a genuine break from such an address is dropped.
  Gate 3 says what can then be served, and for how long.
- A server the client has called learns the client's host UUID by asking,
  with no login (callbacks.md, 5.5, point 3).
- After a restart, or after `fips` has left `require`, a server that still
  holds an old promise gets no answer to its break until the client next
  calls a fileserver. The client serves nothing stale. What the server does
  meanwhile, and whether it delays another client's write, is not known
  (gate 4).
- A change of `fips` to `require` and back costs a new check of every cached
  entry.

**Gates.** The test cell (#47) must observe four things. All are UNVERIFIED
now. A case that needs a token also needs a cell with keys (#353).

1. **Does a released fileserver call the client before it answers the
   client's first call, and does it wait for the answer?** callbacks.md's
   case TC1 is the place. No build ships the callback service against a real
   cell before this is recorded. Points 2 and 4 are safe either way. Where the
   calls come from an address the client cannot match (TC5), it also records
   whether the server waits for an identity call that we leave unanswered. If
   it does, row I2 changes first, and then our reply must be shown to be
   accepted (TC3) and to get through Rx's reachability test. Until then,
   access through such a path is not claimed to work.
2. **Does a released fileserver answer the time call (procedure 153) on an
   rxkad connection, and on a null one?** It decides whether a keepalive can
   run at its context's own profile. Where a server does not answer it at a
   profile N7 permits a context, such as rxkad for a user with a token, a
   keepalive in that context earns no callback trust. With no other source
   of trust, cached data is served only under bounded revalidation (C32,
   point 2), even if the server answers over rxnull. No answer opens an
   rxnull arm for keepalives: that would need its own ADR. No keepalive is
   sent before two points of keepalive-and-server-time.md, 5.6, have changed:
   point 4, which today gives a keepalive no context, follows point 1 of this
   ADR; and point 6 lets a reply raise trust only while the context it ran
   under may still use that connection.
3. **Does the client learn of a break it lost, when the server's calls come
   from an address it cannot match?** By today's rules it does not. The break
   is dropped if the budget for unknown addresses is spent (callbacks.md,
   5.6, point 9, row B4), or lost before Rx reads it. If the server then
   reports the loss by a reset from the same address, the client acknowledges
   the reset and changes nothing (row R2). So assumption A14 does not help.
   While keepalives succeed, the old bytes of what the break named would be
   served until their promise ends, at most 7,200 seconds after the request
   that earned it was sent (`cb.promise.lifetime_max`), or until trust ends
   for another reason. No such trust exists yet: until the layouts are
   captured no reply grants a promise and no keepalive raises trust, so an
   entry is served only within T seconds of its last check (C32, point 2).
   **No build uses the uncapped branch of C32, point 3, before** callbacks.md
   closes this gap, and its case TC2, run from such an address too and with
   keepalives succeeding, shows that the old entry is checked before it is
   served again.
4. **How long does another client's write wait for a client that is silent?**
   One client earns a promise. It then restarts with the same host UUID and
   calls no fileserver; or its `fips` becomes `require`, and later leaves it
   with no call made. A second client writes the file. Recorded: how long the
   write takes, whether it succeeds, when the server stops trying, and what
   the first client meets at its next call. No release is made before the
   result is accepted. If it is not, "Admit from the start of the daemon"
   (below) is taken up again.

**What changes when it is accepted,** in the same pull request or in one
that lands before any code admits a connection:

- the status lines of ADR 0004's [overview](0004-architecture.md), [part
  1](0004-architecture-1-core.md) and [part
  4](0004-architecture-4-negotiation.md), and its row in the index, with a
  note under C40 and under N7 that names this ADR;
- callbacks.md, 5.1.1, point 2 (service 1 is registered at the start, once,
  and admission is this ADR's value, closed at first; it is not registered
  later by a message), 5.6, point 11 (the closing is one more cause that
  lowers trust and advances every server key at once, by point 6's advance
  as it stands), section 1 and case C23;
- [keepalive-and-server-time.md](../specs/keepalive-and-server-time.md),
  section 2, on giving promises up: it says a restarted client counts such a
  break, which is now true only after its first call. Its 5.6, points 4
  and 6, change before any keepalive is sent (gate 2);
- rx.md, section 1 (its quotation of N7, point 5), 5.10, point 1 (admission
  is a value the user sets), 5.12, point 4 (the check and the send are one
  hold of the lock), and its table's row for N7, point 5;
- seams, 5.4: the opening step of point 4, the admission lock of point 7,
  and the order of every other opened connection against the closing (point
  5). All three exist before any code admits a connection;
- the planned design of configuration reload
  ([config-schema.md](../specs/config-schema.md), section 2, its part (e)):
  reloads are serialised across the closing, whole (point 5);
- the rows of callbacks.md, keepalive-and-server-time.md, rx.md and
  seams-and-scheduling.md in the specifications'
  [index](../specs/README.md), which then name this ADR.

**Tests owed,** in the simulator, each shown to fail on a planted fault:

- a server that calls back before it answers, in the first call of the run
  and in the first after `fips` has left `require`. Fault: open admission
  after the first send;
- the last record ends while a call to another server starts, in every
  order. Fault: close when the last record ends;
- `auto`, `require`, `auto`, with a break lost in between, at once and after
  a delay, and with a fetch in flight across each change. Faults: leave out
  step 3; let the second `auto` be in force before step 4;
- a fetch's reply, and a keepalive's, handed to its caller before step 2 and
  installed only after step 4 and a reload back to `auto`, with a break lost
  in between; the fetch once for a file already cached and once for a new
  one. Neither installs, serves or raises trust. Fault: in step 3, mark the
  cached files but advance no epoch;
- `fips` becomes `require` while a call waits for a silent peer: the closing
  ends without it. Fault: wait for the calls to end;
- a second reload during the closing that changes `fips` and one other key:
  no reader sees one without the other, and none sees either before step 4
  has returned. Fault: hold back `fips` alone;
- a connection permitted under `auto`, held back until `require` is in
  force: once to a fileserver, once to a volume location server. Neither is
  opened. Fault: the opening uses the earlier copy of the setting;
- `require` at the start, then `auto`, and no call: no packet leaves. Fault:
  open admission when `fips` leaves `require`;
- after step 3, a read through an open handle, in the daemon and through a
  binding in its own process. Fault: mark entries but revoke no grant. For
  that binding, a reply it already holds, in both orders: before it applies
  the advance the reply may be written, after it never. Fault: do not compare
  the epoch;
- the `rx` loop paused between its check and its send while admission
  closes. Fault: check without the lock;
- with real threads, the loop admitting and sending without a break while
  admission closes: closing gets the lock after at most the hold in progress.
  Fault: a lock that lets the loop overtake;
- a connection of an earlier open period with a reply waiting. Fault: check
  only "open", not the number;
- `fips = "require"` from the start, with a stranger and a server calling:
  no packet leaves.

## Alternatives considered

- **No callbacks where rxnull is forbidden, only revalidation.** No firm
  point changes. Every user with a token would lose breaks, so a cached file
  could be served only if it was checked within the last 30 to 60 seconds
  (C32, point 2), even if it had not changed. That gives up much of what the
  cache is for.
- **A made-up "daemon" context for these connections.** C40, point 2, builds
  a context from what the operating system attests. Nothing attests this
  one, so the text would be kept only in appearance.
- **Admit from the start of the daemon.** Simpler, and a server's old
  breaks would be answered after a restart. But a client that may talk to no
  cell would answer strangers. Starting closed costs one value, and the
  silence that gate 4 measures.
- **Admit only while a server's callback record is live.** It is quiet
  sooner, and it can be made safe: a record ends only after 1,980 seconds
  with no promise, connection or call (callbacks.md, 5.6, point 10), and
  the closing could be ordered against the opening step. But it ties the
  life of the cache's server records, and their locks, to admission, for a
  small gain: while any record is live, a stranger can do the same.
- **Open admission again as soon as `fips` leaves `require`.** It answers
  old breaks a little sooner. But it opens a second way in, which must be
  ordered against calls already permitted, and it answers strangers when
  the client may never call a fileserver.
- **Admit only from the addresses of known servers.** C34, point 6, needs
  breaks from translated addresses, which the client cannot match.
- **One exception for callbacks and keepalives together.** The keepalive
  does not need it. A server key is active only through some context, and
  the call can go at that context's permitted profile.
- **Wait for protected callbacks (rxgk).** No released fileserver offers
  them to clients (N25; O31).

## Review

**Who decides.** The design was settled by the controller on 2026-12-24
from two readings: a design by `gemini:gemini-4-neon-high` and an attack on
it by `claude-code:claude-opus-5-6`, which also wrote this text.

**The design as first proposed** gave one exception to callbacks and
keepalives, and closed admission when the last server's record ended. What
the first attack changed (points as numbered in the first draft):

| Finding | Severity | Answer |
|---|---|---|
| Ending the last record can cross with a new call and close admission while promises are live | blocker | point 2 |
| The keepalive's exception sends rxnull where `anonymous` is `deny`, and is avoidable | major | no exception (points 1 and 3) |
| Nothing orders the opening of admission before the first call | major | points 4 and 7 |
| `fips` to `require` and back can lose breaks with no entry marked | major | point 5 |
| A decision made before a rise in policy can be used after it | major | point 6, for incoming connections. For those the client opens it is the opening guard's work |
| After a restart a server's breaks go unanswered | minor | accepted, stated as a cost |

**The first draft,** read by `gemini:gemini-4-neon-high` on 2026-12-24:
FAIL, 1 blocker, 6 majors, 6 minors. Seven findings are on this text. The
others are on notes that are not part of it.

| Finding | Severity | Answer |
|---|---|---|
| Admission opened by itself when `fips` left `require`: a call could leave before it, and it opened with no call at all | blocker | confirmed. Points 2, 4 and 5: only the opening step opens it |
| A connection permitted before the change could open after it; grants and the operating system's caches were not named | major | confirmed. Point 4, step 1; point 5, step 3 |
| N7, point 1, was superseded without being named | major | confirmed: "What it supersedes". Refuted for point 6: its opening sentence stays true, as said there |
| A check of a number without a lock cannot keep the fence of point 5 | major | confirmed. Point 7 |
| Status lines and an index row were missing, and one edit read as a late registration | minor | confirmed. "What changes when it is accepted" |
| The narrower condition was called broken, and it is only more complex | minor | confirmed. "Alternatives considered" |
| Rx's budget ends once the peer is verified | minor | confirmed. Point 3 |

**The second text,** with the one opening step, read by
`gemini:gemini-4-neon-high` on 2026-12-24 at `37d7ac1f`: FAIL, 5 majors, 5
minors. Six findings, 3 of them major, are on this text. The others are on
notes that are not part of it. The controller settled the answers to the
three majors.

| Finding | Severity | Origin | Kind | Answer |
|---|---|---|---|---|
| A reply handed over before its connection closed could install after the closing, since no firm step advanced every server's epoch; and "no later reply is accepted" could be read as a wait for the calls | major | fix round 1 | correctness | confirmed. Point 5, steps 2 and 3, by the existing `close` and the existing advance; closing never waits; two tests |
| Only `fips` was held back during the closing, so a second reload could take effect in part | major | fix round 1 | contract | confirmed. Point 5: whole reloads are serialised; one case; one test; the planned reload design is listed |
| N7, point 2, was described by one of its three sentences, and point 3 used it for incoming connections | major | fix round 1 | consistency between parts | confirmed. Context, point 5, quotes and reads all three; none is superseded. Point 3 no longer rests on it |
| Gate 2 overlooked a server that answers the time call over rxnull only | minor | fix round 1 | correctness | confirmed. Gate 2 |
| A case let an old permit open although another restriction had risen | minor | fix round 1 | consistency between parts | confirmed. "The cases" |
| Index rows of rx.md and the seams specification were missing | minor | fix round 1 | other | confirmed. "What changes when it is accepted", with the keepalive specification's row too |

**The third text,** read by `gemini:gemini-4-neon-high` on 2026-12-24 at
`eebb6a51`: PASS, 2 minors. It found the six findings above on this text
fixed, and ruled that no sentence of N7, point 2, has to join the
superseded lines. Both minors are on notes that are not part of this text,
which did not change.

**The same text,** read by a second family, `codex:gpt-6.2-sol`, on
2026-12-24 at `d8418f91`: FAIL, 1 blocker, 8 majors, 1 minor. Each was
checked at its source and sorted: a defect of this text, an older gap in
another specification that this ADR leans on, or a matter of the later code
change. None was refuted whole. The repairs are in our own words.

| Finding | Severity | Origin | Kind | Answer |
|---|---|---|---|---|
| A break from an unmatched address can be dropped, and the reset that reports it ignored, while keepalives keep trust | blocker | pre-existing (callbacks.md, rows B4 and R2; C34, point 6) | correctness | confirmed. Gate 3 holds the uncapped branch back. This text's own claims, that such files are always checked again and that a stranger cannot keep old data in use, are corrected. The rule itself is callbacks.md's to change |
| Open admission does not make a first call back answerable: an identity call from an unmatched address is discarded | major | pre-existing (row I2); the claim is this text's | correctness | confirmed. Point 4 says when the server is known and where that ends; gate 1. Point 1 names Rx's whole lookup |
| The closing relies on every opened connection, and only fileserver connections are ordered against it | major | the first draft | correctness | confirmed. Point 5, "Connections to other servers"; one test. On O19: refuted that they conflict, since O19 blocks users' requests; a case and the definition now say so |
| Step 3 promised more than the core can do for a separate binding, mapped pages and location entries | major | the first draft, widened by fix round 2 | correctness | confirmed. Point 5, "What step 3 does not reach"; one case; one test |
| A short hold does not bound the wait for a lock the loop keeps taking | major | fix round 1 | correctness | confirmed. Points 5 and 7; one test. The kind of lock is the code change's |
| Strangers can pause the shared socket and draw answers at no stated total rate | major | pre-existing (rx.md, 5.10) | contract | confirmed. "What it costs" states it. The missing bound is rx.md's to add |
| The wait of another client's write is not measured | major | the first draft | missing mechanism | confirmed. Gate 4. Gates name the cell with keys |
| A keepalive's reply is not bound to the credential it ran under | major | pre-existing (keepalive-and-server-time.md, 5.6, point 6) | correctness | confirmed for that specification. Gate 2 lets no keepalive go before its point 6 checks this |
| The planned lint would not hold the opening to one place | major | not this text | other | confirmed for the code change's plan, which is not part of this text |
| The owner's note gave wrong conditions | minor | this text and the note | consistency between parts | confirmed. The same wording here is corrected: "What it costs" and the first alternative |

**Rounds.** Two fix rounds are complete, answering the first and the second
reading. The answers above are the third, which needs the owner's permission
(docs/workflow.md, section 3, step 7). The owner gave it on 2026-12-24:
"ADR 0015: round 3 approved, plus one more if small". No reviewer has
verified this round yet.

**Convergence.** `gemini:gemini-4-neon-high`, on this text: 1 blocker, 3
majors and 3 minors; then 3 majors and 3 minors; then none.
`codex:gpt-6.2-sol`: one reading, above, so it has no trend. The fix rounds
introduced one of its ten findings and widened another. The kind has moved
from the order of steps inside this decision to what it assumes of other
specifications. Open after this round: the rules of callbacks.md (rows B4, R2
and I2), rx.md (a total for answers) and keepalive-and-server-time.md (the
holder of a reply). We read each as outside what this ADR decides; the
refutation seat has not ruled on that yet, so those four findings stay open
(docs/workflow.md, section 3, step 7). Gates 1 to 3 hold back what depends on
the first and the last; the cost of the second is stated.

**The sweep for superseded rules.** The whole tree was searched for "N7",
"C40", "rxnull", "no packet leaves", "security index 0" and "every
connection is created", outside the review records and research notes. The
places that state a changed rule are ADR 0004's C40, points 1 and 7, and N7,
points 1 and 5; rx.md, section 1 (its quotation of N7, point 5) and its
table; and callbacks.md, 5.1.1, point 2. "What changes when it is accepted"
lists the edits. ADR 0006, decision 1, point 8, and its decision 2, point 3, already
treat incoming calls apart and stay as they are. By actor: the rule binds
the daemon only.
