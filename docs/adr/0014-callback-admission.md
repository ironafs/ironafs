<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0014: When the client answers a fileserver's callbacks

Status: proposed (2026-12-24). Its design issue is not filed yet. Class S.
If accepted, it partly supersedes three firm points of
[ADR 0004](0004-architecture.md), for incoming connections only: C40,
points 1 and 7, and N7, point 5. Numbers 0012 and 0013 are held by drafts
that have not landed.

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
3. **Three firm points forbid that connection as written.**
   - C40, points 1 and 7: Rx connections are keyed by a credential context.
     A connection that a peer opens has none.
   - N7, point 5: "rxnull packets leave only when `anonymous = "allow"` and
     the context has neither a token nor authenticated intent for that
     cell". A user with a token is the very user whose files need breaks.
4. **Other firm points expect such calls.** C24, points 2 and 7, say what a
   break received before rxgk may do. N22, point 7, says how an extended
   callback without protection is handled. So two parts of ADR 0004
   disagree, and only a superseding ADR can settle it
   ([README](README.md), "Changing a decision").
5. **N7, points 1 and 6, are about connections the client opens.** Point 1
   takes the cell, the server and the context as inputs. Point 6 judges "a
   connection to a server of a cell". This ADR reads both so and leaves them
   whole.
6. **A lost break can mean stale data.** While a server is trusted, cached
   data is served with no further check until its promise ends (C32, point
   3; callbacks.md, 5.6, point 5). So the client must never refuse
   callbacks while it relies on promises.

## Decision

An **incoming connection** is an Rx connection that a peer opens to the
client's callback service. A **run** is one life of the daemon process. A
**permitted fileserver call** is a call the client makes to a fileserver on
a connection that N7 permits.

Points 1 to 6 are **Firm**, as security invariants. Point 7 is **Working**.

1. **An incoming connection has no credential context.** It is not keyed by
   one. It is known only by the wire identity its peer chose, and it is kept
   apart from the connections the client opens. The client never makes a
   call on it. It holds no token, no capability, no grant and no cache
   namespace. Every connection the client opens stays keyed as C40, points 1
   and 7, say, a keepalive's included.

2. **The condition.** Incoming connections are admitted if and only if both
   hold:
   - this run has started a permitted fileserver call;
   - the `fips` setting in force is not `require`.

   Once the first part holds, it holds until the run ends. The end of the
   last promise, of the last server's callback record or of the last token
   does not end it. While the condition does not hold, an incoming packet
   opens nothing and gets no answer. For an incoming connection this
   condition stands in place of N7, point 5. Its simulator check covers
   both: every packet that leaves is on a connection N7, point 6, permits,
   or on an incoming connection admitted under this point.

3. **What such a connection may do is unchanged.** What a received call may
   do is C24's and C31's: it may lower trust and never raise it. What may be
   sent back is limited to the answers of C31's closed list and the Rx
   packets that carry or end that call, within Rx's budget for an unverified
   source ([rx.md](../specs/rx.md), 5.10, point 7). This ADR gives no
   permission for any rxnull connection that the client opens.

4. **Open before the first call leaves.** Admission is open before the first
   packet of the first permitted fileserver call is handed to the transport.
   So a server that calls back before it answers is heard.

5. **Closing and opening again mark everything suspect.** The condition can
   stop holding only when `fips` becomes `require`. Then, in this order:
   1. the new setting is in force for every new decision, and every
      connection the client opened is closed (N7, point 2);
   2. every promise is suspended, every cached entry is suspect in every
      context, and every server's callback trust is none;
   3. admission closes, and every incoming connection is fenced. Once this
      step has returned, the transport accepts no packet on any of them.

   When `fips` leaves `require`, step 2 is done again before admission
   opens, and admission opens before any call leaves. So no entry validated
   before the closed time is served after it without a new check by its
   reader. Bytes, handles and journal records are kept (C24, points 3 and
   5). This holds whether or not the change also retires the credential
   generations (C18, point 7).

6. **An old decision admits nothing.** Opening admission and closing it are
   ordered one after the other. The step that opens reads the setting in
   force inside that same step, never an earlier copy. A connection belongs
   to the open period it was admitted in. It sends nothing after that period
   ends, even if admission has opened again since.

7. **Working: how it is kept.** One admission value holds "open" or
   "closed" and a number that rises at each change. The `rx` loop reads it
   when it admits a connection and inside each send on one, as it reads the
   permit generation of an outgoing connection (rx.md, 5.12, point 4). The
   core changes it directly, not by a message on a lane, since the lanes
   have no order between them
   ([seams](../specs/seams-and-scheduling.md), 5.4, point 8). Closing waits
   at most for sends already in progress. Revisit if: the `rx` loop design
   cannot read one value at each send, or the closed time must be able to
   keep a server's promises.

### The cases

| Case | Callbacks | What the client relies on |
|---|---|---|
| The daemon has started, no fileserver call yet | refused, no answer | nothing: promises do not survive a restart (C26, point 3) |
| No token and `anonymous = "deny"` since the start | refused: no call was permitted | nothing |
| No token, `anonymous = "allow"` | admitted from the first call | fresh reads only (C20) |
| A valid token, `anonymous = "deny"` | admitted from the first call. Our answers are rxnull | promises, with their breaks |
| The server calls back before it answers the first call | admitted (point 4) | the call can complete |
| The last callback record ends as a call to another server starts | admitted all along (point 2) | no break is missed |
| The token has expired, or `unlog` | still admitted | access has stopped (C18, point 7); a break only lowers trust |
| Two contexts on one server | one admission for both | each break applies in every context (C31) |
| `fips = "require"` at the start | refused | nothing: every cell is refused (O31, point 4) |
| `fips` becomes `require` while files are cached | closed after everything is suspect | nothing can be revalidated, so reads fail and never return old data |
| `fips` returns from `require` | open again after everything is suspect | each entry is checked before use |
| A decision to open is made, then `fips` becomes `require` | refused (point 6) | nothing |
| `fips = "auto"` and the system's switch is on | as with the switch off: the null class uses no cipher that O31, point 4, refuses | as with the switch off |
| The state directory was lost | refused until a permitted call; the rules of N11, point 6, for our own calls are unchanged | nothing |
| The marker store or one cell's generation record cannot be read | unchanged: N4, point 10, and N27, point 6, limit requests and connections the client makes | breaks still lower trust |
| A break from an address no known server has, as through NAT64 | admitted; it suspends the files it names (C34, point 6) | those files are checked again |
| A stranger sends to the port before the first call | no answer | nothing |
| A stranger sends to the port later | answered within C31's list and Rx's budget; an identity call from an unknown address gets nothing | trust can only fall |

## Consequences

**What it costs.**

- `anonymous = "deny"` does not silence the callback port. After the first
  permitted call, the client answers callbacks with rxnull until the daemon
  stops, even if every user has logged out. The administrator's guide says
  so. A site that must send no rxnull packet at all sets `fips = "require"`,
  which today refuses every cell. A host firewall on the port also stops
  breaks from arriving.
- After a restart, a server that still holds an old promise gets no answer
  to its break until the client makes its first call. The client serves
  nothing stale. What the server does meanwhile, and whether it delays
  another client's write, is not known.
- A change of `fips` to `require` and back costs a new check of every cached
  entry.

**Gates.** The first version of the test cell (#47) must observe two
things. Both are UNVERIFIED now.

1. **Does a released fileserver call the client before it answers the
   client's first call, and does it wait for the answer?** callbacks.md's
   case TC1 is the place. No build ships the callback service against a real
   cell before this is recorded. Points 2 and 4 are safe either way.
2. **Does a released fileserver answer the time call (procedure 153) on an
   rxkad connection, and on a null one?** It decides whether a keepalive can
   run at its context's own profile. If a server answers neither, no
   callback trust is earned there and cached data is served only under
   bounded revalidation (C32, point 2). No answer opens an rxnull arm for
   keepalives: that would need its own ADR.

**What changes when it is accepted,** in the same pull request or in one
that lands before any code admits a connection:

- ADR 0004's status line and its row in the index, with a note under C40 and
  under N7 that names this ADR;
- callbacks.md, 5.1.1, point 2 (when the service is registered), 5.6, point
  11 (one more cause that lowers trust, and one advance of every server),
  section 1 and case C23;
- [keepalive-and-server-time.md](../specs/keepalive-and-server-time.md),
  section 2, on giving promises up: it says a restarted client counts such a
  break, which is now true only after its first call;
- rx.md, 5.10, point 1 (admission is a value the user sets), 5.12, point 4,
  and its table's row for N7, point 5;
- seams, 5.4, where the core gets the means to set the value.

**Tests owed,** in the simulator, each shown to fail on a planted fault:

- a server that calls back before it answers. Fault: open after the first
  send;
- the last record ends while a call to another server starts, in every
  order. Fault: close when the last record ends;
- `auto`, `require`, `auto`, with a break lost in between, at once and after
  a delay, and with a fetch in flight across each change. Fault: leave out
  either marking of point 5;
- a decision to open, held back until after `require` is in force. Fault:
  use the earlier copy of the setting;
- a connection of an earlier open period with a reply waiting. Fault: check
  only "open", not the number;
- `fips = "require"` from the start, with a stranger and a server calling:
  no packet leaves.

## Alternatives considered

- **No callbacks where rxnull is forbidden, only revalidation.** No firm
  point changes. Every user with a token would lose breaks, so each cached
  file would be checked again every 30 to 60 seconds (C32, point 2). That
  gives up what the cache is for.
- **A made-up "daemon" context for these connections.** C40, point 2, builds
  a context from what the operating system attests. Nothing attests this
  one, so the text would be kept only in appearance.
- **Admit from the start of the daemon.** Simpler, and a server's old
  breaks would be answered after a restart. But a client that may talk to no
  cell would answer strangers. The first part of point 2 costs one value.
- **Admit only while a server's callback record is live.** It is quiet
  sooner. But ending the last record and starting the next call can cross:
  admission then closes with promises live, and every break is lost while
  the server is trusted. A rule that never closes for this reason cannot
  have the fault.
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
it by `claude-code:claude-opus-5-6`, which also wrote this text. No seat has
reviewed this text yet, and a reviewer from another family is owed.

**The design as first proposed** gave one exception to callbacks and
keepalives, and closed admission when the last server's record ended. What
the attack changed:

| Finding | Severity | Answer |
|---|---|---|
| Ending the last record can cross with a new call and close admission while promises are live | blocker | point 2 |
| The keepalive's exception sends rxnull where `anonymous` is `deny`, and is avoidable | major | no exception (points 1 and 3) |
| Nothing orders the opening of admission before the first call | major | points 4 and 7 |
| `fips` to `require` and back can lose breaks with no entry marked | major | point 5 |
| A decision made before a rise in policy can be used after it | major | point 6, for incoming connections. For those the client opens it is the opening guard's work |
| After a restart a server's breaks go unanswered | minor | accepted, stated as a cost |

**The sweep for superseded rules.** The whole tree was searched for "N7",
"C40", "rxnull", "no packet leaves", "security index 0" and "every
connection is created", outside the review records and research notes. The
places that state a changed rule are ADR 0004's C40, points 1 and 7, and N7,
point 5; rx.md, section 1 (its quotation of N7, point 5) and its table; and
callbacks.md, 5.1.1, point 2. "What changes when it is accepted" lists the
edits. ADR 0006, decision 1, point 8, and its decision 2, point 3, already
treat incoming calls apart and stay as they are. By actor: the rule binds
the daemon only.
