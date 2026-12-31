<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0015: When the client answers a fileserver's callbacks

Status: accepted (2026-12-25), by the owner, after the review rounds recorded
below; amended 2026-12-26 (#568) and 2026-12-27 (#590);
amended 2026-12-27 (#606), 2026-12-29 (#625), 2026-12-29 (#66) and
2026-12-29 (#41); amended 2026-12-31 (#41). All amendments are under
"Prerequisites".
Partly superseded by [ADR 0019](0019-kept-listings-lab-trial.md),
2026-12-29 (#41), for the lab trial alone, as its "What it supersedes" states.
Partly superseded by [ADR 0021](0021-kept-volume-routes-lab-trial.md),
2026-12-30 (#41), for the kept-route trial alone, as its "What it supersedes"
states.
Partly superseded by [ADR 0022](0022-kept-directory-names.md),
2026-12-31 (#41), for the combined trial alone, as its “What it supersedes”
states.
The original decision was in pull request #492. Class S. It partly
supersedes firm lines of [ADR 0004](0004-architecture.md),
for incoming connections only: C40, points 1 and 7; N1, point 3; N7, points 1, 3
and 5; and O23, whose residuals it adds to.
Numbers 0012 to 0014 are held by drafts that have not landed.

## Context

Read from the project's own text (INSPECTED at `830cdbdd`). Nothing here is
measured.

1. **A fileserver calls the client** to break a promise, to reset callback
   state or to probe. It opens an Rx connection to the client's callback
   service. Before rxgk nothing it sends is authenticated (C31), and our
   answers are rxnull packets.
2. **Firm lines forbid that connection as written.** C40, points 1 and 7,
   key every Rx connection by a credential context; a connection that a peer
   opens has none. N1, point 3, and N7, points 1 and 5, let no connection
   exist and no rxnull packet leave without N7's function; that function never
   sees this connection. Yet C24, C31 and N22, point 7, say what such calls
   may do.
3. **While the client relies on a server's promises, it must be able to
   hear breaks.** Under callback trust, cached data is served without asking
   the server again (C32, point 3).

## Decision

- An **incoming connection** is an Rx connection that a peer opens to the
  client's callback service.
- A **fileserver connection** is one the client opens to a fileserver.
- **Admission** is open or closed: whether the client accepts incoming
  connections and calls. It is not the admission of users' requests in O19.
- The **policy in force** is the effective configuration and policy that the
  daemon applies now, as ADR 0004 defines it (O19; O31, point 4). There is none
  while the policy is incompatible (O19, points 3 and 7), unreadable with no
  good copy (O19, point 9), or held back by a failed or uncertain commit
  ([config-schema.md](../specs/config-schema.md), 5.10, point 6).
- A **run** is one life of the daemon process.

This ADR states properties. The documents under "Prerequisites" say how each
is kept. Points 1 to 6 are **Firm**, as security invariants.

1. **An incoming connection has no credential context.** It holds no token,
   capability, grant or cache namespace, the client makes no call on it, and
   it is never taken for a connection the client opened.

2. **Every connection the client opens is permitted at that moment.** A
   connection is opened only if N7's function permits it on the inputs in
   force when it is opened: the policy, the credential and all others that
   N7, point 1, lists. An earlier answer does not count. A connection that
   is no longer permitted ends, and nothing more is sent on it (N7, point 2),
   whether admission is open or closed. With no policy in force, nothing is
   opened and every connection ends.

3. **Admission opens with the first permitted fileserver connection.**
   - A run starts with admission closed.
   - No fileserver connection exists while admission is closed.
   - Nothing but the opening of a fileserver connection that point 2 permits
     opens admission. A refused opening does not, nor does a connection to
     another kind of server, nor a change of policy.
   - Before the first packet of a fileserver call is handed to the transport
     on a local endpoint generation, the callback service is registered there
     and that server's addresses are known there as its own.

4. **Admission closes when nothing is permitted to anyone.** That is when the
   policy in force and the client's own refusals together permit no fileserver
   connection to any context, whatever credential it might hold, or when there
   is no policy in force. Every refusal counts that holds for all contexts,
   such as those of N4, point 10, N8, points 2 and 4, N11, point 5, and N27,
   point 6. Nothing else closes admission: not the end of a promise, of a
   server's callback record, of a token or of a login.

5. **A closing runs to its end before anything opens again.** It begins when
   point 4's condition comes to hold while admission is open, and it ends when
   admission is closed.
   - From its beginning to its end no fileserver connection is opened, even if
     a refusal ends or the policy changes again, and no later policy permits a
     connection to any server.
   - Until its end admission stays open, and breaks and resets are taken as
     point 6 says.
   - It ends only once every fileserver connection, and every other connection
     that is no longer permitted, has ended (point 2), no
     server has callback trust, every cached fileserver entry is suspect (C24,
     point 2), every grant on one is revoked, and its invalidation is recorded
     as for a break (C16; C17).
   - From its beginning, a reply to a fileserver call of this open period
     installs nothing and raises no trust, and if it is still in the core it
     answers no request.
   - Every incoming connection and call ends with it, whenever it was admitted.
   - What had left the core before it began is governed by C15 to C17, as for any
     break: a binding may still write a reply it holds until it applies the
     advance (C16, point 6). Volume location entries keep their own rules
     (C33, point 7).

6. **What an incoming connection may do.**
   - A received call may only lower trust (C24, points 2, 6 and 7; C31).
   - Before all that a break or a reset covers is suspect, it is neither
     answered as done nor dropped for a limit of ours, whatever address it
     comes from.
   - The client sends only the answers C31 allows, and the Rx packets that
     carry or end that call, the PING that verifies its peer included.
   - While admission is closed, no packet to the callback service is accepted
     or answered. Nothing is accepted or sent on a connection or call that a
     closing ended, even when admission has opened again. This is about the client's own state; a later packet that
     carries the old connection's numbers is rx.md's to judge (row 4).

### Why this is safe

- **No promise without an open door.** A promise is earned only by a call on
  a fileserver connection. By point 3 admission is open before that
  connection exists, and by points 4 and 5 it stays open until nothing relies
  on a promise.
- **The open door gives no power over trust.** What comes in can cost a new
  check, never raise trust (point 6).
- **Breaks can still be lost:** prerequisite 5. Between a lost break and the
  call that shows it, trust without a cap serves the old data.
- **An attacker on the path can hide a break,** at every security class, until
  protected callbacks exist: it drops the break and forges our empty answer.
  The server then sees no loss, so no later call shows one, and prerequisite 5
  does not help. Trust without a cap serves the old data until the promise
  ends, at most `cb.promise.lifetime_max` (7,200 seconds,
  [callbacks.md](../specs/callbacks.md)).

### Prerequisites

**Working.** Revisit if: the evidence program comes to keep anything or to reach
a host outside the lab, or the lab mount comes to keep a server's answer, a
grant or trust between requests beyond the lab trials of ADRs 0019, 0021 and
0022,
to keep state for idle service that the rules
below do not name, to answer while idle any call outside the two permitted
forms or to assemble one, to use a second socket or local endpoint or to go on
after a needed rebind, to serve another context, a login or a volume outside
the lab mount's scope below,
to show data that is not synthetic, to send to another server or port, to run
longer than 120 seconds, or to reach a host outside the lab, or a lab run shows
an old server-backed answer from a request begun after the change took effect
at the server, or any answer that rests on a fileserver ticket although, from
that ticket's hand-off to the request's claim sample inclusive, the mount received or observed an event that
callbacks.md, "The single-threaded mount", requires it to count; or D and A
supply
the full evidence for rows 1, 1a and 2 (with G for rxkad and the host's FIPS
switch), or any row's supplier changes.

Each gate is **closed unless its full evidence is recorded and reviewed.**
"Reachable" means that a host other than the project's simulator, lab or test
cell can reach an open admission. To gather evidence, and only for that, code
may pass every gate inside the simulator, and gates 3, 4, 5, 6b and 7 in a
build for the lab or the test cell that is cut off from all other hosts. Such
a build uses a host UUID made for the test and thrown away after it. What the
simulator cannot show, such as threads that contend for a lock, code may show
past gates 1, 1a and 2 with real threads inside one process, over a transport
that no other host reaches.
Letters name follow-up issues, not filed yet. Each lists the tests and
measurements that prove its rows, and every test there is shown to fail on a
planted fault.

For the evidence program of [callbacks.md](../specs/callbacks.md), 5.1.1, point
2, rows 1, 1a and 2 are met when the full evidence for
their properties is recorded and reviewed on that program's own code. The
evidence covers every input, event, failure and kind of server that the program
can meet, and each of its tests is shown to fail on a planted fault. A supplier
that covers only what the program does not have does not hold them back: cached
entries, reusable grants, VFS bindings, a reload of the configuration, the wider
callback service, rxkad and the host's FIPS switch. The program runs only in the
lab, cut off from all other hosts, with a host UUID thrown away after the run.
Rows 3 to 7 do not change.

For the lab mount of [first-read-only-mount.md](../specs/first-read-only-mount.md),
5.11, rows 1, 1a and 2 are met when the full evidence for their properties is
recorded and reviewed on the exact revision that runs. What was shown for the
evidence program counts only if it is shown again on that revision. The
evidence covers every input, event, failure and kind of server that the lab
mount can meet, and each of its tests is shown to fail on a planted fault. It
also covers its one binding: the start, the last check before each reply, the
time between two requests and every way the mount can end. Without idle service
it shows that no call of the fileserver is answered between requests. With
idle service it shows such calls both answered and unanswered. A supplier that covers only what the lab
mount does not have does not hold it back: cached entries, reusable grants, a
reload of the configuration, the wider callback service, rxkad and the host's
FIPS switch. The lab trial of ADR 0019 must show the suppliers that
its retained proof needs under that ADR's gates.
The separate route trial must meet the [gates of ADR 0021](0021-kept-volume-routes-lab-trial.md#gates).
The combined trial must meet the [gates of ADR 0022](0022-kept-directory-names.md#gates).
The lab mount serves synthetic data to one anonymous context, from one
read/write volume or from two distinct read/write volumes named at its start,
in the same cell on the same fileserver. In the two-volume case, a mount point
may cross within a volume or between the two. Each server-backed request that
crosses or uses a crossed path checks its crossing chain and locations afresh.
Between requests it keeps its connections and what ADR 0016, point 3, allows:
nodes, handles, crossing chains and the bounded kind-call failure records.
Beyond that it keeps no answer of a server, no grant and no trust,
subject to the retained state in the lab trial of
[ADR 0019](0019-kept-listings-lab-trial.md).
[ADR 0021](0021-kept-volume-routes-lab-trial.md#what-it-supersedes) gives
the separate route trial's exceptions for crossing freshness and retention.
[ADR 0022](0022-kept-directory-names.md#what-it-supersedes)
gives the combined trial’s retention exception.
It runs only in the lab, cut off from all other
hosts, with a host UUID thrown away after the run. It sends only to the one
location server and the one fileserver named at its start, by address and port.
A run ends at most 120 seconds after its start, by the boot clock. Each run
needs the owner's approval. Rows 3 to 7 do not change.

The lab mount may also answer the fileserver while no request of its own runs,
by the rules of [callbacks.md](../specs/callbacks.md), "The single-threaded
mount", [seams-and-scheduling.md](../specs/seams-and-scheduling.md), 5.4,
points 4 and 5, and first-read-only-mount.md, 5.10, point 3. All of the
paragraph above holds for it. Its evidence then also covers both tables of
that section of callbacks.md, the idle reply cases of
[rx.md](../specs/rx.md), A33, the applicable loss cases of its Q28 on models,
and the terminal stops of 5.10, point 3, and it names the build's loss source and network observer. While idle the mount
answers only the single-packet identity question (65538) and reset (213) of
callbacks.md, 5.1.1, point 2, as rx.md, 5.7, point 14, and 5.10, point 11,
say. It answers no other call and assembles none. It uses one socket and one
local endpoint for the run, and a needed rebind ends the run. Between requests
it also keeps the bounded state that those rules name, and no other: counts
and send quotas, clock samples, a veto, the identity reply template, queued
replies of the mount's own, and slots. Its slots hold the peer's Rx wire identity, call number and watermark, at most one live
incoming call, and a link to the mount's outgoing connection that decides
eligibility alone. None of that state is a caller's identity, a credential,
AFS data, a server's answer, a grant or trust.

The lab mount sends no keepalive and holds no callback trust. With idle
service, the count and socket-gap rules of callbacks.md, "The single-threaded
mount", stand in their place.
This remains. A break or a reset that tells of a change may fail to reach the
mount's count before a request's last check. It is lost before Rx and no
report has come by that check, as at a full receive buffer where no drop
counter exists or its report rides on a later packet. Or the server sends
none for the change, as it may after a volume is restored in place
(volume-incarnation.md, section 8 and Q4). Or the host sleeps, or the process is stopped, for under one second and no sample shows
it. Or the mount's own address or route changes unseen. Or the packet arrives
after the last drain and lies unread (first-read-only-mount.md, 5.2). The one
server-backed request in progress when the change takes effect at the server
may then answer from what the server held before it, whatever the request is:
contents, a listing page, a name, a status, a decision on rights or an open.
Its claim sample precedes its deadline (5.2, point 7, and 5.3, point 1). The
comparisons and the write come after that sample, so a stopped process or a
sleeping host can deliver the answer later, with no fixed bound. Two limits end the process: the helper, 30 seconds of running
time after the request was received, on a clock that stops while the host
sleeps (5.3, points 4 and 5), and the lab watcher, when it sees the run's
sending mark, at most 90 seconds after the start by the boot clock (5.11,
point 5). Neither acts while the process is stopped or the host sleeps, and
afterwards the write may come before either does. A successful run requires
the child's successful exit before the sending mark and proved detach before
the end (5.11, point 5). Every server-backed request begun after the change
took effect at the server fetches afresh or fails. An approved run may measure such loss against
real servers. It records both ends
through the next completed call, and what the server then shows, or that it
shows nothing. That measurement is no condition of a run, and its record opens
no gate: row 5 and TC2 still decide trust without a cap.

ADR 0019 gives the residual and revisit trigger for local kept pages.
For the exception to the fresh-answer rule in the route trial, see
[ADR 0021's Consequences](0021-kept-volume-routes-lab-trial.md#consequences).
For the combined trial, see [ADR 0022's Consequences](0022-kept-directory-names.md#consequences).
The idle-service permission above still governs.

No other build uses these five paragraphs.

The personal build of [ADR 0020](0020-personal-read-only-mount.md)
uses the gate table and its ordinary evidence-gathering exceptions.

| | Property that must be shown | Supplied by | Closed until then |
|---|---|---|---|
| 1 | Points 1 to 6 hold in every order of events | D: [seams](../specs/seams-and-scheduling.md), 5.4; [rx.md](../specs/rx.md), its Q28 included; config-schema.md, reload. D and A: callbacks.md, 5.1.1 and 5.6; vfs-contract.md, Q11. G, for rxkad and the FIPS switch only: when a change of the host's FIPS switch takes effect (O31, point 4) | any code that opens admission (so also any success reply) or opens any fileserver connection. Until G is decided, also any code that opens an rxkad connection to any server or checks the host's FIPS switch |
| 1a | Point 2 holds for servers of every kind, also while admission is closed. Once a change is in force, or no policy is, every connection that is no longer permitted ends, and nothing is handed to the transport on it | D: seams, 5.4 (its allowance for a hand-off before `close` returns goes); rx.md; config-schema.md, reload. G, for the FIPS switch only | any code that opens an outgoing connection, or hands a packet to the transport on one. Until G is decided, also any code that checks the switch |
| 2 | A closing always ends, within a stated bound. If its progress fails, nothing new is permitted or sent, and no cached fileserver entry is served. Whenever the callback service stops or cannot go on while admission is open, during a closing too, then within a stated bound and without waiting for Rx to pause no cached fileserver entry is served, and no reply that relied on one leaves the core, or starts to be submitted once the change is effective at its binding (C16, points 3 and 6) | D: with callbacks.md, 7, point 5 | any code that opens admission |
| 3 | The work, packets and bytes that incoming peers can cause are bounded in total: strangers, peers that Rx has verified, known servers and local ones. Under a stated load from strangers and one hostile known server, other servers' breaks and the replies to our own calls still arrive in time. What a sender with a forged address can draw is bounded and stated | C: rx.md, 5.10 (its point 7 names this residual), and its load test | reachable admission |
| 4 | The first call to a fileserver, at the start, after a rebind and after a reopening on the same endpoint, completes when the server calls back first, on every path the build can take, as long as the call stays permitted | B: [callbacks.md](../specs/callbacks.md), TC1, TC3 and TC5 (#47). D: what rx.md does with a packet whose connection a closing ended. If B needs the host UUID sent to an address the client cannot match, the owner decides that first | reachable admission |
| 5 | For each supported server release (O39), mode and callback path: after a break that we dropped, and after one lost before Rx, the client's next completed call to that server shows the loss, whatever is delayed or lost on the way (A14). By the time that call completes (O45, point 3), all that a reset received by then covers is suspect, also while the reset still waits for its answer, trust without a cap has ended for all that the loss covers, no reply that relied on it leaves the core, or starts to be submitted once the change is effective at its binding (C16, points 3 and 6), unless bounded revalidation allows it (C32, point 2), and no later keepalive brings it back for older entries | A: callbacks.md, [vfs-contract.md](../specs/vfs-contract.md), 5.9 (the check at submission), its simulator tests and TC2 (#47) | trust without a cap (C32, point 3) for that release, mode and path |
| 6a | A keepalive runs in a credential context, on a connection N7 permits. Its reply raises trust only while that permit still stands, and only for contexts that N5, C19 and O22 allow | F: [keepalive-and-server-time.md](../specs/keepalive-and-server-time.md), 5.6 | any code that sends a keepalive |
| 6b | A supported fileserver release (O39) answers keepalives in this mode: a security profile, or anonymous | F: its TK1 (#47; with keys, #353) | callback trust in that mode. A server that does not answer keepalives earns none |
| 7 | How long another client's write waits for a silent client is known for each supported server, in every silent state and after an address change, and is accepted by the owner | E: two clients in the test cell (#47; with keys, #353) | release |

**What the client cannot tell apart counts as one** in row 5, among the
supported releases (O39), the modes and the paths the build can take. A release that
answers no keepalive in a mode (row 6b) earns no trust there and is left out.
Of the others, while one
that it cannot distinguish from others is unproved, none of them is proved, and
the client stays with bounded revalidation (C32, point 2). A version that a
server reports decides nothing (O23, rule 2), so a server of an unsupported
release that looks the same gets the same trust without a proof of its own.

A release needs every row for what it ships. If the callback specification or
TC2 refutes A14, trust without a cap does not ship and C32 is reopened, as A14
says. If row 7 is not accepted, "Admit from the start" below is taken up again.

### What it supersedes

Only for incoming connections. For every connection the client opens, each
line in this table stands.

| Point (Firm) | The line | For an incoming connection |
|---|---|---|
| C40, point 1 | "Tokens, Rx connections, caller capabilities, grants and cache namespaces are keyed by one daemon-issued **credential context** id." The words "Rx connections" only | point 1 |
| C40, point 7 | "the connection key (C30, point 3), with the suite after the handshake: Rx connections." | point 1 |
| N1, point 3 | "It is decided by the choke point (N7) under its own switch (N3)." | points 3 and 4 decide it. rxnull stays "not a profile" |
| N7, point 1 | "Every connection is created through one pure function." | point 3 |
| N7, point 1 | "rxnull is reached only through it." | point 3 |
| N7, point 3 | "Point 6 runs at every connection (point 2)" | point 1: it has no context to run point 6 for |
| N7, point 5 | "**no packet leaves on a connection the predicate does not permit.**" | point 6: only while admission is open, and only on what this open period admitted |
| N7, point 5 | "rxnull packets leave only when `anonymous = "allow"` and the context has neither a token nor authenticated intent for that cell (point 1)." | the same |

**O23 (Firm), the threat model,** gains what remains on the callback port, as
ADR 0006 did for unprotected Rx packets. Nobody enters or leaves its scope:

- **A network attacker, at every security class** until protected callbacks
  exist. On the path: it can hide a break ("Why this is safe"), forge any
  callback call and read the host UUID in our answers. Elsewhere: the second
  and third bullets under "Consequences".
- **A hostile fileserver:** the third and fourth bullets there.
- **Another local user:** the fifth bullet there.

The defences are points 4 to 6, C31's limits and prerequisites 3 and 5. O23,
rule 3, applies: the administrator's guide states each of these. O23's table
is not edited; a note there points here.

**No other firm line changes, and none is weakened for a connection the client
opens.** Points 2, 4 and 5 add to O19, points 3 and 7, which block users'
requests and fence grants. N7, points 2 and 6, are about connections the client
opens: rxnull is no profile (N1, point 3), so no floor or pin can lie above an
incoming connection.

## Consequences

- **The callback port answers without a login.** Once a fileserver connection
  has been opened, even if no call is sent on it, the client answers callbacks
  with rxnull until point 4 closes admission or the daemon stops. A user's
  logout does not end that, nor does a refusal of anonymous access while a
  connection with a login is still permitted. The administrator's guide says so.
- **Any host that can reach the open port** can draw answers, force cached
  data to be checked again, and compete with our own traffic on the shared
  socket, which it can do before admission opens too. Today no total limits
  the answers to a peer that Rx has verified: prerequisite 3. A sender that is
  not on the path may verify itself with a forged address, and so turn our
  answers on somebody else (rx.md, 5.10, point 7). A host that knows a file's
  id can break that file again and again, until a read gives up and fails.
- **Whoever calls from an address that the client holds for a server** can get
  the host UUID, which does not change, without a login. That is any address, on
  the family the call arrives on, that the client holds for a server while it
  keeps a record of that server: those the location database lists, called or
  not, and those the client itself used to reach it (callbacks.md, sections 4
  and 5.5). The port does not count, and the address does not prove who calls.
- **A hostile server that the client knows** can break again and again all that
  the client holds from it, and is held to fewer limits.
- **Any local user who may use a permitted cell can open admission** for the
  whole machine, and a remote host can notice that it has opened. A local user
  can also reach the port from the machine itself, behind any outside
  firewall: notice that another user has opened admission, and do what the
  second bullet says.
- **After a restart or a closing the client is silent** until the next
  permitted opening. Another client's write may wait
  for it: prerequisite 7.
- **A policy that cannot be used for a moment** costs a new check of every
  cached fileserver entry.
- **The specifications** in the table change before their gate opens; D lists
  the places. The sweep in the Review section lists the notes made at acceptance.

## Alternatives considered

- **No callbacks, only revalidation.** No firm line changes. But a cached file
  could be served only if it was checked in the last 30 to 60 seconds (C32,
  point 2), even if it had not changed. That gives up much of what the cache
  is for.
- **Admit from the start of the daemon.** Simpler, and old breaks are answered
  after a restart. But a client that may talk to no cell would answer
  strangers.
- **Admit only while a server's callback record is live.** Little gain: while
  one record is live a stranger can do the same.
- **Keep admission open while no policy is in force.** Safe for data, but the
  client would send packets that no policy allows.
- **A made-up "daemon" context.** C40, point 2, builds a context from what the
  operating system attests. Nothing attests this one.
- **Admit only known servers' addresses.** C34, point 6, needs breaks from
  translated addresses, which the client cannot match.
- **Wait for protected callbacks (rxgk).** No released fileserver offers them
  to clients (N25; O31).

## Review

The lab trial of [ADR 0019](0019-kept-listings-lab-trial.md) adds
retention and its evidence to Prerequisites. Its sweep and decision
record the affected lines.

The separate route trial of [ADR 0021](0021-kept-volume-routes-lab-trial.md#supersession-sweep)
records its exceptions to Prerequisites and the evidence they need.

**Prerequisites.** [ADR 0022](0022-kept-directory-names.md#what-it-supersedes)
sets the combined trial’s retention and evidence limits. See the
[review record](../reviews/2026-12-31-41-kept-names.md).

The readings up to "The redesign" are of the longer text that this one replaces
(at `ea2f3d99`); their points, steps and gates are numbered as in that text.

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
"ADR 0015: round 3 approved, plus one more if small". The third round was
read twice, as the redesign says.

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

**The sweep for superseded rules,** done again for this text on 2026-12-25. The
whole tree was searched for "choke point", "under its own switch", "no packet
leaves", "every connection is created", "one pure function", "keyed by one
daemon-issued", "rxnull is reached", "rxnull packets leave", "every connection",
"security index 0", "O23", "N1, point 3" and "C40, point", outside the review
records and research notes. The places that state a changed rule in full:

- ADR 0004: C40, points 1 and 7; N1, point 3; N7, points 1, 3 and 5; O23; and
  the simulator's list in part 4 ("the predicate of N7, point 6"), which is
  about connections the client opens. Each has a note since this ADR was
  accepted.
- rx.md, section 1 (its quotation of N7, point 5), 5.12, point 4, its row for
  N7, point 5, and its section 8; and callbacks.md, 5.1.1, point 2, and
  section 8. Each has a note too. Follow-up D makes the full changes.
- ADR 0006 adds to O23 for other packets, and its decision 1, point 8, and
  decision 2, point 3, already treat incoming calls apart. It stays as it is.
- The other places name the choke point or O23 for connections the client
  opens, or for other adversaries. They stay as they are.

By actor, for each changed rule (C40, N1, N7 and O23): the maintainer's
session, contributors and their agents, and bots each follow the changed rule
in code, specifications and reviews from acceptance on, and no gate opens for
any of them without its evidence. The change gives none of them a new right or
duty, except that whoever writes the administrator's guide states the
residuals of O23. No bot acts on any of these rules.

**The redesign.** The text at `ea2f3d99` was read on 2026-12-24 by
`codex:gpt-6.2-sol` (FAIL, 1 blocker, 8 majors, 1 minor; one major is on the
plan of a later code change) and `gemini:gemini-4-neon-high` (FAIL, 3 majors,
1 minor). None was refuted. Most findings were on steps that other
specifications own: how a connection closes, how an epoch advances, how a lost
break is noticed. More steps here would have drawn more findings. So the
controller had the text written again, by `claude-code:claude-opus-5-6`: it
states properties, and a table names the document that must show each and what
stays closed until then. A redesign starts a new count of rounds
(docs/workflow.md, section 3, step 7).

| Round, 2026-12-24 and 25 | Seat | Verdict (blocker/major/minor) | What the fixes changed |
|---|---|---|---|
| 1 | `gemini:gemini-4-neon-high` | FAIL 0/6/1 | points 3, 5 and 6; the definition of "policy in force"; rows 1, 5 and 6 |
| 2 | the same | PASS 0/0/0 | |
| 2 | `codex:gpt-6.2-sol` | FAIL 1/4/0 | point 6: a break or a reset is never answered as done, or dropped for a limit of ours, before what it covers is suspect; N1, point 3, named; row 4 |
| 3 | `codex:gpt-6.2-sol` | FAIL 1/1/2 | row 1 also holds back every success reply; the time at which the host's FIPS switch is read is left open. The two minors were outside this text. The draft of follow-up D still named the old steps: rewritten in the points and rows of this text. The note for the owner did not say that a binding can still write a reply it holds: it says so now |
| 4 | `gemini:gemini-4-neon-high` | FAIL 0/1/1 | the ADR names no moment for the FIPS switch; row 1 waits for that decision |
| 5 | the same | FAIL 0/1/2 | row 1 also holds back an rxkad connection to any server and any check of the FIPS switch |
| 6 | the same | FAIL 0/0/1 | none here. The note for the owner said that all answers on their way are thrown away: it now names file server answers still inside the core |
| 7, at `04da023b` | `codex:gpt-6.2-sol` | FAIL 2/6/1 | all nine confirmed; see the table below |
| 8, the fixes of round 7, at `366520077ce320979f5254acde7890c1353deaa6` | the same | FAIL 2/4/1 | all confirmed; see the table below |
| 9, the fixes of round 8, at `4efecaf9d0bb7b74ee7f019e12fccb8aa89bc34c` | the same | FAIL 2/2/1 | all confirmed; see the table below |
| 10, the fixes of round 9, at `7fd4fbe1be77a6f9b33b79dc5ab77400609f5d06` | the same | FAIL 0/0/1 | the note on convergence gives the counts by seat |
| 11, the whole text in a fresh session, at `350f481aaee8cc8e02b7f02c69141253cd10ad31` | `gemini:gemini-4-neon-high` | FAIL 0/7/1 | all confirmed; see "Round 11" |
| 12, the fixes of round 11 and the whole text in a fresh session, at `e8130ebe57fae178ebd44933c70e1d5a9e307ee6` | `codex:gpt-6.3-astra` | FAIL 1/6/2 | all confirmed; see "Round 12" |
| 13, the fixes of rounds 11 and 12, at `a668340c24498b05609be978b94ac36d30a98d67` | `gemini:gemini-4-neon-high`, for its own round 11 | FAIL 0/4/2 | all confirmed; see "Round 13" |
| 13, the same | `codex:gpt-6.3-astra`, for its own round 12 | FAIL 1/5/2 | all confirmed; see "Round 13" |
| 14, the fixes of round 13, at `c40cdf4307a31cf37a36cc98e2502cb655e05576` | `gemini:gemini-4-neon-high` | FAIL 0/1/3 | all confirmed; see "Round 14" |
| 14, the whole text in a fresh session, at the same commit | the same | FAIL 1/4/3 | all confirmed; see "Round 14" |
| 15, the fixes of round 14 and points 1 to 6, at `c7e178344bfab2d1802406184837046f0fc5f7e2` | `gemini:gemini-4-neon-high` | FAIL 1/3/3 | all confirmed; see "Round 15" |
| 15, the same | `codex:gpt-6.3-astra` | FAIL 1/4/1 | all confirmed; see "Round 15" |
| 16, the fixes of round 15 and points 1 to 6, at `5655e327af73e96b5173316c29add641669f8d96` | `gemini:gemini-4-neon-high` | FAIL 0/2/2 | all confirmed; see "Round 16" |
| 16, the same | `codex:gpt-6.3-astra` | FAIL 2/2/2 | one major refuted; see "Round 16" |
| 17, the fixes of round 16, at `e8d5254c08dd9a515e6e854ab873c4ec7ddad774` | `gemini:gemini-4-neon-high` | FAIL 0/1/1 | both confirmed; see "Round 17" |
| 17, the same | `codex:gpt-6.3-astra` | FAIL 0/1/2 | all confirmed; see "Round 17" |
| 18, the fixes of round 17, at `15f7130c67a4bc1b2acd22504ba4397591491dbb` | the same | FAIL 0/1/3 | the points and gates hold. The major is on the draft of a follow-up, the minors on the note for the owner and this record; all corrected as the seat proposed |
| 18, the same | `gemini:gemini-4-neon-high` | FAIL 0/0/4 | the points and gates hold. The minors are on the note for the owner and this record; corrected |
| 19, the acceptance and the whole text in a fresh session, at `4307d90443c7a320c84981521fabe368387b2e21`, base `5ee18e2f5639ee641488412b3938c17492aa3bde` | the same | FAIL 0/1/2 | no fault in the points or gates. The note at the simulator's list in part 4 of ADR 0004 was missing, one sentence still spoke of the acceptance as to come, and the paragraph below named too few rounds; all corrected |
| 19, the acceptance and those three repairs | `glm:glm-5.3` at max | FAIL 0/0/2 | the repairs hold. The places in rx.md and callbacks.md had no note yet, and a repaired sentence claimed a note in every part of ADR 0004; both corrected |
| 19, the acceptance and the repairs of both rows above | `gemini:gemini-4-neon-high` | FAIL 0/0/1 | the repairs hold. The sweep left out section 8 of callbacks.md, which states O23 for incoming callback connections; named above, with a note there |
| 19, the repairs of the row above and all others since the acceptance | the same | FAIL 0/0/2 | section 8 of rx.md still had no note, the note at 5.12, point 4, was not in the sweep, and the paragraph below left out that GLM's verdicts are uncalibrated; all corrected |
| 19, the same text | `glm:glm-5.3` at max | FAIL 0/1/0 | the note missing in section 8 of rx.md, as in the row above; its own search of the tree found no other place |
| 19, that repair, the sweep and the rows above | the same | PASS 0/0/0 | the note says only what this ADR decides, and its search of the tree found no place left without a note |

Rounds 1 to 6 read drafts that were not committed, so they have no commit.
`codex:gpt-6.2-sol` ran through the codex CLI at effort xhigh. That is the pin
for ordinary class S reviews; docs/workflow.md, section 2, names `gpt-6.3-astra`
for the strongest tier. Rounds 12, 13 and 15 to 18 used it, by the same route and effort.
Its verdicts, those of `glm:glm-5.3` at max, and those of
`gemini:gemini-4-neon-high` on fixes and on whole texts at the strongest tier,
are uncalibrated on IronAFS. The Gemini seat did
not read the text between rounds 6 and 11.

The findings of rounds 7 to 9. B, M and m are blocker, major and minor; a dash
means that the finding was not open in that round. "Drafts" are the drafts of
the follow-up issues, "note" is the note for the owner; neither is in this
repository.

| Finding (first seen; kind) | 7 | 8 | 9 | Repair |
|---|---|---|---|---|
| One proof for all server releases (7; contract) | B | - | - | row 5 |
| An old permit opens or sends after a restriction (7; correctness) | B | B | B | row 1a: round 7 for the policy and credentials, round 8 for pins and the FIPS switch, round 9 for every input, with every opening and hand-off behind the gate; draft D |
| A reset and an error have different results (7; correctness) | M | M | M | row 5; round 9: draft A and the note |
| Gates that bar their own tests (7; contract) | M | - | - | the paragraph before the table of gates |
| A reopening on the same endpoint (7; missing mechanism) | M | - | - | point 6, row 4, draft D |
| A hostile known server is not bounded (7; contract) | M | - | - | row 3 and the consequences |
| Who gets the host UUID, and who can open admission (7; contract) | M | M | - | row 4, the consequences, the note; round 8: the UUID of a test build |
| The delay after a change of the FIPS switch (7; contract) | M | M | - | the note; round 8: also draft G |
| This record: rounds and findings not told apart (7; other) | m | m | m | round 9: this table and the note on convergence |
| A refuted A14 lets the uncapped branch ship elsewhere (8, from the fix of round 7; contract) | - | B | B | the paragraph after the table of gates, now in A14's own terms |
| A break that was answered is tested as a lost one (8, from the fix of round 7; correctness) | - | M | M | draft A |

One minor finding of round 1 was refuted in part, by the controller. The
callback epoch need not always rise in a closing: it stays only when no call has
recorded it since the last rise, and then every entry is suspect already and no
reply can pass.

**Fix rounds past the second.** The maintainer left them to the session on
2026-12-24: "if we need more then 2, you can decide if you think a few more
rounds might get us there or we need to do something else". The session decided
for them on the counts of blockers and majors: `gemini:gemini-4-neon-high` 6, 0,
1, 1 and 0; `codex:gpt-6.2-sol` 5, 2, 8, 6, 4 and 0.

**Convergence, after round 10.** Open confirmed correctness and contract
findings of any severity, by seat: `codex:gpt-6.2-sol` 7, 6, 4 and 0 in rounds
7 to 10; `gemini:gemini-4-neon-high` none after round 6. The findings of rounds
1 to 6 were not tagged by kind; all of them together were 7, 0, 2, 3 and 1 for
`gemini:gemini-4-neon-high` (rounds 1, 2, 4, 5 and 6), and 5 and 4 for
`codex:gpt-6.2-sol` (rounds 2 and 3). The fixes of
round 7 introduced two of round 8's; the fixes of round 8 introduced none, and
all five of round 9 are remainders.

**Round 11.** The session that read the whole text afresh found what the
rounds on single fixes had not:

| Finding | Severity | Kind | Repair |
|---|---|---|---|
| Admission stays open when the client's own refusals leave nothing permitted | major | correctness | point 4 and how to read it; point 5, first bullet |
| O23 gains residuals without being named | major | contract | the status line, "What it supersedes", the last consequence, the index row |
| Rows 1 and 1a leave out a supplier and an opening | major | contract | both rows |
| What an attacker on the path, a stranger and a local user can do is understated | major | correctness | "Why this is safe", the consequences |
| A sender can pass Rx's reachability test by guessing | major | missing mechanism | row 3, the consequences |
| The sweep was of the older text | major | consistency between parts | done again, above |
| This record claimed more than it showed | major | other | the paragraph under the table of rounds; the claim that the kinds had narrowed is taken out |
| Point 5 left out entries of the shared pool | minor | correctness | point 5, second bullet |

So the count of `gemini:gemini-4-neon-high` is 6, 0, 1, 1, 0 and 7. One part of
the finding on this record came from the fix of round 10; the rest was there
before.

**Round 12.** `codex:gpt-6.3-astra` had not read the text before. It found five
of round 11's eight repairs right and three partly right (point 4, the sweep,
this record), and:

| Finding | Severity | Kind | Repair |
|---|---|---|---|
| Row 5 did not say by when a reset or an error takes effect | blocker | correctness | row 5 |
| Point 4 listed some of the refusals and read as if it listed all; "How to read point 4 today" was wrong for a cell with its own setting | major | correctness | point 4 names the rule, with examples; the paragraph is deleted |
| N7, point 3, also changes for incoming connections | major | contract | "What it supersedes", the status line, the index row |
| Rows 1, 1a and 2 forbade the runs with real threads that they need | major | contract | the paragraph before the table |
| Rows 5 and 6b did not cover servers that the client cannot tell apart | major | correctness | the paragraph after the table |
| Who can get the host UUID was understated | major | correctness | the consequences |
| This record gave no new decision after the counts rose | major | other | below |
| It said that nothing in round 11 came from round 10's fix | minor | other | above |
| The note for the owner gave a wrong reason, and too narrow a scope for the two proofs | minor | contract | the note |

Three of these came from the fix of round 11: the list in point 4, the missing
decision and the false sentence on round 10. The others in this file were
there before it. The note for the owner has no commits, so the origin of its
finding is not known.

**Round 13.** Each seat checked the repairs of its own findings. Gemini found
six of round 11's eight repaired; Astra, of round 12's nine, five repaired and
four in part. Counted once each:

| Finding | Seat; severity | Kind; origin | Repair |
|---|---|---|---|
| Row 5 let a reset or an error take effect after the next call completes | Codex; blocker | correctness; round 12 | row 5 names O45's limit |
| Row 5 asked of a real server a read that some servers leave no time for | both; major | contract; round 12 | row 5: that read is the simulator's |
| Rows 5 and 6b could never be met, because an unsupported release may look like a supported one | Gemini; major | contract; round 12 | both rows, and the paragraph after the table |
| Draft D gave a wrong order of settings; the note and one consequence gave examples that do not always hold | both; major | correctness; round 12 and before | the draft names config-schema.md, 5.2.7; the examples are gone |
| Who can get the host UUID left out addresses the client used itself | Codex; major | correctness; round 12 | the consequences, the note |
| This record took an earlier permission for a new one | both; major | other; round 12 | below |
| Gemini had not checked the repairs of its own round 11 | Codex; major | other; round 12 | it has, in this round |
| This record said that point 5 had only lost words, gave no origins for round 12 and no calibration for Astra | both; minor for Codex, in a major for Gemini | other; round 12 | above and below |
| The note under the simulator's list in ADR 0004, part 4, was left to a follow-up | Gemini; minor | contract; round 12 | the last consequence, the sweep |
| The note said that an unreadable login record alone stops the answers | both; minor for Gemini, in a major for Codex | correctness; not known | the note |

**Round 14.** Two sessions of Gemini, one on the fixes and one on the whole
text. Four of their six blockers and majors were on the wording or the tests of
the table's rows. So the table is cut down: each row states what must hold and
what stays closed, and the tests are listed in the follow-up issue that
supplies the row.

| Finding | Severity; kind | Origin | Repair |
|---|---|---|---|
| A closing could stop taking breaks before trust was cleared and cached entries were suspect, and one that fails could go on serving them | blocker; correctness | before | point 5, first sentence; row 2 |
| Row 5's tests let a client pass that lowers trust too late, or a server that answers before its reset is answered | major, twice; correctness | round 13 and before | row 5 states the property for every delay and loss on the way; the tests are A's |
| Row 1a named no missing policy | major; correctness | before | row 1a |
| Row 1 held back all of it for the FIPS decision, which concerns later code | major; contract | round 4 | rows 1 and 1a |
| The note for the owner understated four costs | major; correctness | not known | the note |
| Row 6b could not be met if one supported server declines keepalives | minor; contract | round 12 | row 6b and the paragraph after the table |
| Row 1's list of changes was not complete | minor; contract | before | the list is gone |
| The note on convergence lacked the trend that the workflow asks for | minor; other | round 13 | below |
| Two sentences of the note were too wide or too narrow | minor; correctness | not known | the note |
| Five sentences were wrong or said nothing new | minor, twice; other | before | taken out |

**Round 15.** Both seats read the fixes, points 1 to 6 and the gates. All
thirteen findings hold.

| Finding | Seat; severity | Kind | Origin | Repair |
|---|---|---|---|---|
| During a closing, the end of a refusal or a second change of policy could let a fileserver connection open. Its reply or its trust could then outlive a lost break | both; blocker | correctness | before, and round 14 | point 5 is written anew: one closing, with a beginning and an end |
| A connection admitted during a closing could survive it, and only breaks were named, not resets | both; major | correctness | round 14 | points 5 and 6 |
| Row 5 had lost the limit for a reset that was received | both; major | correctness | round 14 | row 5 |
| Row 4 had lost the rebind and the reopening | Gemini; major | contract | round 14 | row 4 |
| While admission was closed already, nothing ended a connection that was no longer permitted | Codex; major | correctness | before | the rule moves to point 2; row 1a |
| Row 5 asked for a proof of a server that can earn no trust; the note said the same of both proofs | Codex; major. Gemini named the note only; minor | contract | round 12 | the paragraph after the table; the note |
| Row 3 had lost the hostile known server | Gemini; minor | contract | round 14 | row 3 |
| The note on convergence left out round 14, and said wrongly that most findings were on tests | both; minor | other | round 14 | below |

**Round 16.** The same scope.

| Finding | Seat; severity | Kind | Origin | Repair |
|---|---|---|---|---|
| A reply that a worker held could be handed out, or could fill the cache, while or after a closing ran | both; blocker for Codex, major for Gemini | correctness | before, and round 15 | point 5: from the beginning of a closing |
| A read chosen under trust could be delivered after the trust had ended | Codex; blocker | correctness | before | row 5: the check at submission |
| A closing could end while a forbidden connection to another kind of server was still open | Gemini; major | correctness | round 15 | point 5 |
| A reset received after a call that ended in an error waits for the advance tick, and until then old data within T is served | Codex; major | correctness | before | **Refuted.** O45, point 3, allows a stale read within T until an entry is suspect (C32, point 2), and C31 asks that the epoch advances before the answer, which point 6 holds |
| The follow-up still asked for the joint proof that round 15 took out | Codex; major | contract | round 15 | the follow-up |
| Row 4 asked that a call completes which a closing must end, and named only connections from before a closing | one minor each, Codex on the first, Gemini on the second | contract | before (Codex), round 15 (Gemini) | row 4; one sentence of "Why this is safe" is gone |
| Five statements of this record were wrong | both; minor | other | round 15 | above and below |

**Round 17.** Both seats read the fixes of round 16 only. Codex, which had
raised the refuted finding, agrees that it breaks no rule; Gemini, asked to
check the refutation, counts the finding as not confirmed.

| Finding | Seat; severity | Kind | Origin | Repair |
|---|---|---|---|---|
| Row 5's new clause stopped a reply that a binding in its own process already holds, which C16, point 6, lets it write until it applies the advance | Gemini; major | contract | round 16 | the clause follows C16, points 3 and 6 |
| The note on convergence asked for the tests of row 5 before any code opens admission; the table holds back less | Codex; major | contract | round 16 | the sentence is gone |
| The note on convergence did not say how many findings the fixes had brought in | both; minor | other | round 15, and again round 16 | below |
| The refutation in round 16 said "at any time", and the note for the owner promised a check before the next use as soon as a reset has arrived | Codex; minor | correctness | round 16; for the note not known | both sentences |

**Round 19, the whole change on the join with `main`.** Two new sessions,
read-only, on bf995d75: `gemini:gemini-4-neon-high` PASS 0/0/1;
`codex:gpt-6.2-sol` FAIL 3/3/0, security FAIL. They had a new measurement: a
fileserver that is asked for something calls the client first, and answers
nothing until that call is answered (the third lab campaign, #55).

| Finding | Seat; severity | Kind | Origin | Repair |
|---|---|---|---|---|
| Row 1 names only two sections of rx.md, and leaves out the hold of its Q28 and the higher start that its 5.7, point 14 drops | Codex; major. Gemini; minor | contract | main, since round 14 | row 1 names rx.md whole, with Q28 |
| Row 1 does not name the open question on the check at submission | Codex; blocker | contract | main | row 1 names vfs-contract.md, Q11 |
| Read by the letter, point 6 forbids the PING that verifies a peer before a longer answer | Codex; major | correctness | before | point 6 |
| callbacks.md drops a break for a rate limit without making its files suspect (its row B4) | Codex; blocker | consistency between parts | callbacks.md | none here: point 6 forbids it, and row 1 keeps admission closed until callbacks.md agrees |
| callbacks.md's stop of the callback service leaves entries usable | Codex; blocker | consistency between parts | callbacks.md | none here at first; round 20 found that wrong, and row 2 now covers it |
| The seams still allow a hand-off before `close` returns | Codex; major | consistency between parts | seams | none here: row 1a says that this allowance goes |

**Round 20, the check of round 19's repairs,** on c0d2227c, before the join with
`main` at 0ad8afba. `codex:gpt-6.2-sol` FAIL 1/0/0, security FAIL;
`gemini:gemini-4-neon-high` FAIL 1/0/0. Both closed the three repairs and
agreed that callbacks.md's row B4 and the seams' hand-off are held back by this
ADR. Each found the same blocker (contract, main) in what round 19 said of the
third: row 2 spoke only of a closing, so a callback service that stops while
connections are still permitted met no gate, and a reset that waits below Rx's
pause left entries in use. Fixed: row 2 asks for the same property there and
names callbacks.md, 7, point 5, which must follow it before any code opens
admission.

**Round 21, the check of round 20's repair,** on d1f9a284, the join with `main`
at 0ad8afba. The second seat found the join right and round 20's case closed.
Each seat found one defect in the new clause of row 2 (contract, round 20).
`gemini:gemini-4-neon-high` FAIL 0/1/0: it left out C16's limit for a reply
whose submission has started and for a binding in its own process, so no such
binding could ever meet it. `codex:gpt-6.2-sol` FAIL 1/0/0, security FAIL: it
left out a service that stops during a closing. Fixed: the clause covers a
closing too, and takes row 5's words for replies.

**Round 22, the check of round 21's repair and the whole change,** on 9c852ef2.
`gemini:gemini-4-neon-high` PASS 0/0/0; it was asked about security too and
returned no separate verdict on it. `codex:gpt-6.2-sol`
PASS 0/0/1, security PASS: round 21's text credited both seats with what only
one had confirmed; corrected above. Only this record changed after it.

**After the acceptance.** Rounds 19 to 21 changed rows 1 and 2 and point 6
after the owner had accepted this ADR. The decision is the same; each change
makes a gate stricter or a term clearer. The pull request names them, and the
owner approves them with the merge.

**Convergence, after round 17.** Blockers and majors by seat:
`gemini:gemini-4-neon-high` 6, 0, 1, 1, 0, 7, 4, 6, 4, 2 and 1 (rounds 1, 2, 4,
5, 6, 11 and 13 to 17, its two sessions of round 14 counted together);
`codex:gpt-6.2-sol` 5, 2, 8, 6, 4 and 0 (rounds 2, 3 and 7 to 10);
`codex:gpt-6.3-astra` 7, 6, 5, 4 and 1 (rounds 12, 13 and 15 to 17). Open
findings of correctness or contract, of any severity: Gemini 0, 5, 5, 9, 6, 3
and 1 in rounds 6, 11 and 13 to 17; Sol 7, 6, 4 and 0 in rounds 7 to 10; Astra
7, 4, 5, 4 and 2 in rounds 12, 13 and 15 to 17. Both counts fall since round 14.

Findings that the fixes before had brought in, from the tables above. Round 15:
eight of thirteen (Gemini five of seven, Astra three of six), and two more in
part. Round 16: five of the nine confirmed (Gemini three of four, Astra two of
five), and two more in part. Round 17: two of five, one of each seat's; the
other three in part, or not known. The kinds changed as well. Round 15 found
conditions lost when the table was shortened after round 14; rounds 15 and 16
the order of single steps in and around a closing, a rule that two texts gave
differently, and errors in this record; round 17 one clause of row 5 and four
sentences of this record and the note.

**Permission.** docs/workflow.md, section 3, step 7, asks for a new request when
the counts stop falling. None was made for the fixes of rounds 11 to 18: the
session went on under the owner's words quoted above. The owner was told so on
2026-12-25, in the message that asked for the acceptance.

**Acceptance.** On 2026-12-25 the owner was asked to accept the rule, the eight
changed lines and the note in the threat model, and to confirm the fix rounds
from 11 on. The answer to that point was "lets go with them".

**Amendment of 2026-12-26 (#568).** "Prerequisites" is marked Working, and one
paragraph is added before its table: how the evidence program, and no other
build, meets rows 1, 1a and 2. The rows name suppliers for things that the
program does not have, so as written the first lab run waited for all of them.
Points 1 to 6 do not change, nor does the evidence that any other build must
show. `claude-code:claude-opus-5-6` wrote the text. The owner approved a first,
shorter form on 2026-12-26. Its reviews found that it did not name the one
program, and that it could be read to leave out an event by not handling it, or
to drop the record, the review and the planted faults. The text says all three
now. The rounds are in docs/reviews/2026-12-26-90-first-read-words.md.

The sweep, over the repository for "0015" with "gate", "row" and "1a", and by
reading the passages that cite the rows: rx.md, Q1, row 8, Q6 and Q28,
callbacks.md, 5.1.1, point 2 and seams-and-scheduling.md, 5.4, point 5 stay true
as written. callbacks.md, 7, point 5 and section 9 gave row 2 one way to be met,
and now name the evidence program's. By actor: the rule binds whoever writes or
reviews the program's code, the maintainer's session and contributors alike, and
no bot acts on it.

**Amendment of 2026-12-27 (#590), "Prerequisites".**
`codex:gpt-6.2-sol` and `claude-code:claude-opus-5-6` wrote the text. On
2026-12-27 the owner approved the exact wording in #590: delete "and for
no other build," from the evidence-program paragraph, add the lab-mount
paragraph and "No other build uses these two paragraphs.", and extend
the "Revisit if" trigger. The owner approved no lab run.

The one-shot program has reported real-server reads and the mount has
run against models in CI. What real servers do with the mount's idle
connections and unanswered calls remains unmeasured. The first pull
request of #591 specifies the cutoff, send guards and binding evidence
for the coming code. Those specification changes take effect with the
owner's approval of that pull request's merge. The controller adds the
review rounds and dispositions in
`docs/reviews/2026-12-27-590-lab-mount-exception.md`.

The repository sweep searched for "0015", "and for no other build",
"evidence program", "direct owner", "row", "gate" and "1a" with the ADR,
and for "last ACK", "completion ACK", "sending mark", "same hold",
"handed and lost", "boot-clock" and "120 seconds". It checked the
prerequisite, first-contact, send, closing and binding passages. It
updated the mount specification and user page, rx.md, seams-and-scheduling.md,
callbacks.md, vl-fs-read.md, directory-format.md and both indexes. It left
the Firm rules in ADRs 0004, 0006 and 0015, ADR 0016's kept-field rules,
config-schema.md's reload rules, vfs-contract.md's binding rules and
the dated evidence and review records as written.

The maintainer's session obtains the owner's decision on the amendment
and separate approval for each run. It checks the requested revision
against the reviewed evidence and records each run. Contributors and
their agents specify, implement and test the limits, or review the
exact revision's evidence and planted faults, as their roles require.
The operator uses only the approved revision and follows the lab
limits. Bots run local and CI checks. Approval for lab runs belongs to
the owner.

**Amendment of 2026-12-27 (#606), "Prerequisites".** The owner decided the
exact wording in #606, drafted by `codex:gpt-6.2-sol`. The lab exception now
permits crossings in the two-volume case, keeps bounded crossing chains as
ADR 0016, point 3, allows, and requires fresh checks of chains and locations
on each server-backed request that crosses or uses a crossed path. The
"Revisit if" trigger follows the new scope.

The B8 and L11 observations of mount-point text and the explicit read/write
form informed the design. The design reviews by `gemini:gemini-4-neon-high`
were round 1 FAIL 2/5/2, round 2 FAIL 0/2/2 and round 3 PASS 0/0/0, in
blockers/majors/minors. The same seat's review of the ADR text was FAIL
0/2/2. The repairs date the index and status pointers, add both Review
entries and correct ADR 0016's reference to these prerequisites. Gemini's
second reading was PASS 0/0/1, for a sentence of ADR 0016's sweep, which was
corrected. The second seat is a fresh session of
`claude-code:claude-opus-5-6`. It is not independent: the same model wrote
most of ADRs 0015 and 0016 and part of this amendment. No independent
family was available, because the owner had asked to save GLM's quota, and
the owner decided this exception on 2026-12-27. Its first reading was FAIL
0/1/3, security PASS: the major was its own missing independence, before
the exception. The three minors were repaired in both ADRs and the index.
Both seats then read the text again. Gemini: PASS 0/0/2, security PASS.
Claude: PASS 0/0/3, security PASS. These findings, all on this record's
words, were repaired and nothing else changed.

The repository sweep checked ADR 0015's old scope and kept-state wording,
the ADR references and the crossing rules. It updated the ADR index and the
summary of kept state in callbacks.md, 5.1.1. The one-volume scope, refusal
and invocation in first-read-only-mount.md and first-mount.md describe the
narrower current path. #594 updates them with the
crossing specification and implementation. vfs-contract.md, 5.4, point 6,
states the general rule for every binding: the rights on the directories
above a node are not checked again. It stays. #594 adds an exception for
the lab mount's crossing only and says which rights the fresh check of a
chain covers, within ADR 0004's C22, point 6, and C13, point 2, both
Firm. A crossing remains subject to fresh checks and the
existing evidence and approval gates.

The maintainer's session checks the evidence for the exact revision and
obtains the owner's separate approval for each run. Contributors and their
agents specify, implement, test or review the limits and fresh checks as
their roles require. Bots run automated checks and report their results.

**Amendment of 2026-12-29 (#625), "Prerequisites".** The list of what the lab
mount keeps between requests gains one thing: the bounded records of failed
kind calls that ADR 0016, point 3, allows. A kind call asks which names of a
listing are files and which are directories. It is optional, and a server that
does not answer it would otherwise cost every page its waiting time. The
record holds that such a call failed, when, and for which server and context.
It is no answer, grant or trust, so the sentence that forbids those stands,
and the "Revisit if" trigger needs no change. Drafted by `codex:gpt-6.2-sol`; the owner decides with the approval
of the merge.

The texts were reviewed with the change they serve, by
`gemini:gemini-4-neon-high` as the independent seat and by a fresh session of
`claude-code:claude-mythos-5-2` as the second seat, under "The second seat" in
docs/workflow.md: Claude wrote most of ADRs 0015 and 0016, and
`claude-code:claude-opus-5-6` wrote this amendment's status lines, notes and
Review entries. GLM's quota was scarce. The [review record](../reviews/2026-12-29-625-listing-kinds.md) has
every round.

The sweep checked the rules on kept state in ADRs 0004, 0015 and 0016 and in
the specifications. It updated ADR 0016, point 3, the notes at C20 and in the
status lines of ADR 0004, the ADR index, callbacks.md, 5.1.1,
first-read-only-mount.md, sections 1, 3 and 9, 5.9, 5.10 and 10.5, and
vl-fs-read.md, section 4, 5.2, 5.6 and its source row D5 with the
specifications' index. ADR 0004, N19 (Firm), was read too: what a server's
abort says about a procedure belongs to its connection, so such an abort sets
no record. No gate, no limit of a lab run and no
approval changes, so nothing changes for the maintainer's session, for
contributors and their agents, or for bots.

**Amendment of 2026-12-29 (#66), "Prerequisites".** The lab mount may answer
the fileserver while no request of its own runs. Until now it answered only
while a call of its own was under way, so a server's question between two
requests met silence. The amendment adds two paragraphs after the lab-mount
paragraph and changes four things in what was there: the binding evidence now
says what the idle time shows without idle service and with it;
the sentence on kept state names ADR 0016, point 3, as the limit and says "no
answer of a server", since the mount now queues answers of its own; "these two
paragraphs" became four; and the "Revisit if" trigger follows the new limits.
Drafted by `claude-code:claude-mythos-5-2`; the owner decides with the
approval of the merge.

Every changed line is Working: "Prerequisites" and its trigger here, and the
specification passages of the sweep. No Firm line changes, so there is no
superseding ADR. Points 1 to 6 permit incoming replies while admission is
open, and "Consequences" says so for a connection on which no call is sent.
The lab mount also requires the eligible outgoing connection of rx.md, 5.10,
point 11. While Open or Closing, it counts every possible initiator DATA
before classification or discard, except the exact 65538 question defined in
callbacks.md, 5.1.1, point 2. ADR 0016, point
3 (Working), is not changed: the idle state is the client's own and Rx's, and
none of it is data from a call of the client (ADR 0004, C20, point 1).

The mount holds no callback trust and sends no keepalive, so rows 5, 6a and 6b
close nothing that it uses. What it may still get wrong is the residual stated
in the text, and nothing here restates it. The
owner accepts that for synthetic data in the cut-off lab. What real servers do
after such a loss is not measured. A run may measure it, and that opens
nothing.

The evidence is the specification of the common rules, reviewed in
[its record](../reviews/2026-12-29-476-common-callback-rules.md), which left
this permission to an amendment of its own. An earlier wording of this
amendment was reviewed with those rules and failed: it no longer said when rows
1, 1a and 2 are met, dropped conditions of the lab-mount paragraph, named a
residual without saying what could go wrong, and added a gate for reachable
builds that no build could pass. This text keeps the paragraph's sentences and
adds no gate. The review rounds of this text are in
[its review record](../reviews/2026-12-29-66-lab-mount-idle-service.md).

The sweep searched for "0015", "Prerequisites", "idle", "silent", "nothing
answers", "no answer, grant", "between requests", "own paragraph", "two
paragraphs", "keepalive", "Rows 3 to 7", "30 s" and "running time", and read the passages that state
the lab mount's limits in full. It updated the ADR index; callbacks.md, 5.1.1,
point 2 (kept state), the opening of "The single-threaded mount" and section
7, point 5; first-read-only-mount.md, sections 2, 3 and 4, 5.10, point 3, 5.11,
points 1, 6 and 7, case F58 and the row for this ADR in section 9; rx.md, Q1,
row 8, Q6 and Q28, which now points here for the residual; and, since a late
write has no fixed bound, first-read-only-mount.md, 5.2 ("What remains") and
5.3, point 2, with the helper's sentence on the user page. Point 6 of 5.11 had also lacked the
kind-call failure records since #625. It left as written: ADR 0016 and the
note at C20, for the reason above; the rest of first-read-only-mount.md, 5.10,
points 3, 5 and 7, which describe the mount without idle service and name the
idle owner's rules; rx.md, 5.10, point 11, and A33, and
seams-and-scheduling.md, 5.4, points 4 and 5, which are the rules;
first-read-only-mount.md, 5.3, points 4 to 6, and cases F49 and F51, which
say when the helper acts and bound no write; and the dated review records.

By actor: the maintainer's session checks the evidence, with the idle cases
when idle service is enabled, on the exact revision and obtains the owner's
approval for each run.
Contributors and their agents specify, implement, test or review the idle
rules and their planted faults as their roles require. The lab operator uses
one endpoint for a run and treats a needed rebind as its end. Bots run
automated checks. No approval moves.
