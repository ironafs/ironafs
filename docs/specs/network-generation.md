<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The network-generation source

Status: draft (2026-11-21). Raised in issue #97.

Kind: behaviour. It has a protocol part, the route-netlink messages the
Linux monitor reads from the kernel, a peer IronAFS does not control
(5.4 and 5.6); both kinds are class S, so it takes `behaviour`, as the
specifications README's "Kinds" allows, and that part follows the rules
for protocol specifications. Class: S: grants (C23, point 2) and per-server trust (C32,
point 1) depend on it, and its decoder reads input from outside the
process.

Sections keep their numbers once the specification is reviewed. A section
that does not apply stays, with one line saying why.

## 1. What this implements

- ADR 0004, C23, point 2 (**Working**): "A grant also binds the **network
  generation**: the client's addresses and routes toward the server. It is
  captured when the authorising request is sent and must still match when
  the grant is minted and at delivery. A change discards the reply,
  authorises again and fences outstanding grants."
- ADR 0004, C12, point 3 (**Working**): the negative cache is cleared on a
  network change.
- ADR 0004, C32, point 1 (**Working**): trust is earned only by a reply
  "since the last network change or resume".
- ADR 0004, C33, points 4 and 6 (**Working**): the flat-list confirmation
  "is rechecked when the network or VPN policy changes"; cached records
  and rankings "are dropped on a network change, and late replies from an
  earlier network state are discarded".
- ADR 0005, sheet 23 (`linux-rtnetlink`), its caller's obligations: "subscribe
  before the first snapshot and reconcile notifications received during
  it; on overflow, truncation, an interrupted dump or a monitor failure,
  invalidate the consumers at once and take a fresh verified snapshot
  before reusing state; ignore only lifetime refreshes that leave an
  address's usability unchanged."
- The owner's decision (2026-11-20) recorded in issue #97: rtnetlink, with
  separate notification and request sockets, watching links, addresses,
  routes and policy rules. Only the operating system's own address and
  route state moves the generation; an ICMP error never does.

## 2. Scope

Covered: what the generation is (5.1), the counter and how it is read
(5.2), the consumer hooks and their order (5.3), the Linux monitor: the
messages it reads (5.4 to 5.6), its states (5.7), and what it does on each
failure (section 7).

Not covered, and where it is:

- each consumer's own effect of a move: the issues that wire each one to
  this source (the grant, M2a-24; DNS records, rankings and late replies,
  M2a-26 and M2a-52; per-server trust, M2a-27; the negative cache,
  M2a-28);
- the route answer the DNS specification asks for (which interface the
  route toward an address leaves by, `docs/specs/dns-client.md`, section
  13, Q4): a request-and-reply on the request socket, specified in a later
  part of #97 (section 13, Q1). Until then a scoped cell sends nothing, as
  that specification already says;
- how a suspend is detected (the clock pair, ADR 0004 C37): this source
  only takes the event (5.7, point 6);
- macOS and Windows sources: their layers' milestones.

## 3. The design in short

1. The network generation is a counter. It moves whenever the host's
   links, addresses, routes, policy rules or route nexthops change, and
   whenever the monitor cannot be sure it saw every change.
2. A move calls every consumer's hook first and only then publishes the
   new value, so no reader sees a new value whose consumers have not yet
   dropped what the old one let them keep.
3. On Linux one worker receives on a route-netlink notify socket, joined
   before anything is read, and a second on a request socket for dumps
   (5.8). The monitor keeps a table of links and of addresses
   only to tell a lifetime refresh from a change.
4. Anything lost (an overflow, a truncated or malformed datagram, an
   interrupted dump, a failed socket, a resume) moves the generation at
   once and starts a fresh snapshot; finishing a snapshot moves it again.

## 4. Terms

- **Network generation:** the published value of the counter (5.2).
- **Move:** one step of the counter, with its cause (5.3).
- **Consumer hook:** the function one consumer registers to be told of a
  move (5.3).
- **Snapshot:** a link dump followed by an address dump on the request
  socket, building fresh tables (5.7).
- **Refresh:** a "new address" message for an address already in the
  table (the same link, family, prefix length, address and peer, 5.4,
  point 4), with the same flags and scope.
- **Loss:** any event after which the monitor cannot know it saw every
  change (section 7).

## 5. Specification

### 5.1 What the generation covers

1. The generation stands for the client's addresses and the routes toward
   any server (C23, point 2), so it moves on any change of `[OWN]`:
   - a link's existence, its usability (the `IFF_UP`, `IFF_RUNNING`,
     `IFF_LOWER_UP` and `IFF_DORMANT` flags and the operational state,
     `IFLA_OPERSTATE`), or what routing can match on it: its group
     (`IFLA_GROUP`, which a policy rule's `suppress_ifgroup` uses), its
     master (`IFLA_MASTER`, a VRF among them) and its name
     (`IFLA_IFNAME`, which a scoped DNS cell names). Other link changes
     (statistics, the MTU, the link-layer address, wireless events) leave
     addresses and routes as they were and do not move it;
   - an address's existence, or its flags or scope; a deprecated address
     carries `IFA_F_DEPRECATED`, so deprecation is a flag change;
   - any route, policy rule or nexthop object, of either family, added,
     changed or removed.
2. The monitor does not ask whether a route is toward a known server: any
   route change moves it `[OWN]`. Narrowing would need the route answer
   (section 2) and a list of servers; the cost is more moves on a host
   whose routes change often (C23's "Revisit if").
3. **Nexthop objects** `[OWN]`. ADR 0005's row 23 and sheet 23 hold the
   group set, by an amendment proposed on 2026-12-24 (5.8, point 9);
   this point gives the reason for its nexthop group. Routes can point at
   a nexthop object (Linux 5.3 and later), and a change to that object
   changes where those routes lead. Whether the
   kernel also reports each route using the object is a run-time setting
   (`net.ipv4.nexthop_compat_mode`, ip-sysctl in the kernel's
   documentation) that routing daemons may turn off. So the notify socket
   joins the nexthop group too (`RTNLGRP_NEXTHOP`, group 32, mask bit
   `1 << 31`, which `nl_groups` can still carry; the ABI check proves the
   number against the build's `<linux/rtnetlink.h>`, which must therefore
   be from Linux 5.3 or later, or carry the backport). On a kernel without
   the group the bit names no group. `netlink(7)` documents the mask, not
   this case; on the one kernel before 5.3 measured, the bind succeeds
   (section 13.1, Q5). Where it failed, the monitor would not start,
   which fails closed.
4. Neighbour entries, multicast routes and the IPv6 prefix and
   router-advertisement groups are not watched `[OWN]`: none changes an
   address or a route toward a server.
5. An ICMP error never moves the generation (C30, point 6, with ADR 0006).

### 5.2 The counter

1. The counter is a 64-bit unsigned integer. Values 1 to `2^64 - 2` are
   generations; `2^64 - 1` means **unavailable**. It starts unavailable;
   the first move publishes 1 `[OWN]`. It is also unavailable from a loss
   until the fresh snapshot after it completes (5.7, point 6): ADR 0005,
   sheet 23, "take a fresh verified snapshot before reusing state". The
   moves in that time are told to every consumer but not published.
2. Each move adds exactly one, so generations are strictly increasing and
   never reused `[OWN]`.
3. A move that would publish `2^64 - 1` is **exhaustion**: the source
   stops (point 4) instead `[OWN]`. At one move per microsecond this takes
   over half a million years; it is defined only so the counter is
   bounded.
4. **Stopped.** When the source stops (exhaustion, a fatal error, or its
   owner dropping it), the published value becomes unavailable and every
   hook is called with "stopped". **Halted:** a driver unwinding from a
   hook's panic, or finding its lock poisoned by one, stops the source
   without calling the hooks again. A read then fails, and a consumer
   holding a generation sees it no longer current. It fails closed
   `[OWN]`.
5. A reader reads the published value with acquire ordering; the
   publisher stores it with release ordering after the hooks return
   (5.3, point 2).

### 5.3 Consumer hooks

1. The consumers are a closed set, each with its own hook, all required
   when the source is made `[OWN]`, so a source without one of them
   cannot be built:

   | Hook | Consumer and its effect (owned by its issue) |
   |---|---|
   | negative cache | cleared (C12, point 3; M2a-28) |
   | grants | the grant's network generation; outstanding grants fenced (C23, point 2; M2a-24) |
   | server trust | per-server trust revalidated (C32, point 1; M2a-27) |
   | DNS records | cached records discarded (C33, point 6; M2a-52) |
   | DNS rankings | location records and rankings dropped (C33, point 6; M2a-26) |
   | DNS late replies | replies to requests sent before the move refused (C33, point 6; M2a-26) |
   | DNS flat list | the flat-list confirmation checked afresh (C33, point 4; M2a-52) |

2. **Order.** For each move, every hook is called, in the table's order,
   with the new generation and the cause, and only then is the new value
   published. A hook that reads the generation during its call reads the
   old one `[OWN]`, from the issue's failure case "an event raised after
   a consumer has already used the old state".
3. Hooks run one at a time, under the monitor's lock, on whichever
   thread hands the monitor its event: the driver's workers, the thread
   that reports a resume, or the one that drops the handle (5.8,
   point 3). They must not block on the network or on a lock the
   source's readers hold `[OWN]`. A hook may drop the handle, which it
   can do only on a worker's thread: a resume borrows the handle and a
   drop holds it exclusively, so no hook that either of them tells has it
   to drop. That thread holds the lock, so the drop only asks the
   source to stop. The stop happens once the move being told has
   reached every consumer: that move is not published, and no further
   record is applied (5.8, point 3).
4. The causes are: a change (5.1), a snapshot completed (5.7, point 4),
   and each loss of section 7, named.
5. Until the first snapshot completes, no hook is told of any move
   `[OWN]`: no generation has been readable, so no consumer holds anything
   under one, and the first completion's move tells every consumer. A
   stop is the exception: it is told to every hook whenever it happens
   (5.2, point 4), the first snapshot not yet completed included.

### 5.4 Layout read

All integers are in the host's byte order (`netlink(7)`). Fields and
sizes are from the kernel's user-space headers `<linux/netlink.h>`,
`<linux/rtnetlink.h>`, `<linux/if_link.h>` and `<linux/if_addr.h>`
`[uapi: CONFIRMED]`.

1. **Message header** (`struct nlmsghdr`, 16 bytes): length (u32,
   header included), type (u16), flags (u16), sequence (u32), port id
   (u32). Messages follow one another in a datagram, each starting at the
   previous one's length rounded up to a multiple of 4 (`NLMSG_ALIGN`).
2. **Attribute** (`struct rtattr`, 4 bytes): length (u16, header
   included), type (u16), then the value; attributes follow one another,
   each at the previous length rounded up to 4 (`RTA_ALIGN`).
3. **Link** (`RTM_NEWLINK` 16, `RTM_DELLINK` 17): `struct ifinfomsg`,
   16 bytes: family (u8), pad (u8), type (u16), index (i32), flags (u32),
   change mask (u32); then attributes, of which these are read:
   `IFLA_IFNAME` (3, the name, its terminating zero included, at most 16
   bytes, `IFNAMSIZ`), `IFLA_MASTER` (10, u32), `IFLA_OPERSTATE` (16, one
   byte) and `IFLA_GROUP` (27, u32). An attribute absent is recorded as
   absent, which differs from any value: the kernel sends `IFLA_MASTER`
   only for a link that has a master.
4. **Address** (`RTM_NEWADDR` 20, `RTM_DELADDR` 21): `struct ifaddrmsg`,
   8 bytes: family (u8), prefix length (u8), flags (u8), scope (u8),
   index (u32); then attributes, of which `IFA_ADDRESS` (1), `IFA_LOCAL`
   (2) and `IFA_FLAGS` (8, u32, which replaces the one-byte flags when
   present) are read. The address is `IFA_LOCAL` when present, else
   `IFA_ADDRESS`; the peer is `IFA_ADDRESS` when present, else `IFA_LOCAL`
   (`<linux/if_addr.h>`: on a point-to-point link `IFA_ADDRESS` is the
   peer's). An address is identified by its link, family, prefix length,
   address and peer: two addresses that share their own address but not
   their peer are two entries, and a peer that changes is a change.
5. **Route** (24 to 26), **rule** (32 to 34) and **nexthop** (104 to 106)
   messages are recognised by type alone; their bodies are not read.
6. **Control messages:** `NLMSG_NOOP` (1), `NLMSG_ERROR` (2: a signed
   32-bit error, then the request's 16-byte header; error 0 acknowledges
   that request, any other value refuses it), `NLMSG_DONE` (3: a signed
   32-bit status; a negative errno says the dump failed part-way, which
   the kernel reports there and not as `NLMSG_ERROR`, from the kernel's
   netlink documentation, `userspace-api/netlink/intro`, not EXECUTED),
   `NLMSG_OVERRUN` (4). The flag `NLM_F_DUMP_INTR` (0x10) on a dump's
   message says the dump was inconsistent.
7. **Dump request** (encoded, 20 bytes): a header of length 20, type
   `RTM_GETLINK` (18) or `RTM_GETADDR` (22), flags `NLM_F_REQUEST |
   NLM_F_DUMP` (0x301), the monitor's sequence number, port id 0; then a
   `struct rtgenmsg` of family `AF_UNSPEC` (0), padded with three zero
   bytes to 4.

### 5.5 Caps

1. A datagram is at most the receive buffer, 65,536 bytes `[OWN]`. A
   larger one is truncated by the socket and is a loss (section 7); the
   site reports it, and nothing of it is decoded.
2. The decoder allocates nothing; it walks the caller's bytes.
3. The link table holds at most 1,024 links and the address table at most
   4,096 addresses `[OWN]`. While a table is over its cap, every message of
   its kind moves the generation (no refresh can be recognised), so the cap
   bounds memory without missing a change.
4. A snapshot is retried after a loss; 8 failed snapshots in a row, with
   no snapshot completed between them, stop the source (5.2, point 4)
   `[OWN]`, so a kernel that keeps refusing cannot keep the thread
   spinning. A failed snapshot is a failure of its socket or of the
   kernel's answer; section 7 says of each loss whether it is counted as
   one. A snapshot whose dump the kernel marked interrupted
   (`NLM_F_DUMP_INTR`) is not one: the host changed while it was listed,
   and the next try waits a horizon (5.8, point 4, step 9). A dirty
   snapshot (5.7, point 3) is not
   one: the host's own changes, however many, never stop the source; a
   dirty snapshot is taken again only once its barrier has come back, so
   churn costs one snapshot per round trip.

### 5.6 Decoding

The checks, in order, for each datagram. Every length is checked before
any byte it covers is read, and every sum uses checked arithmetic.

1. **Messages** (`NLMSG_OK`): at least 16 bytes remain; the header's
   length is at least 16; the length is at most the bytes remaining.
   Otherwise the datagram is malformed. The next message starts at the
   length rounded up to 4; if that passes the end, the datagram ends
   there (the last message's padding may be absent).
2. **Attributes** (`RTA_OK`), within a message's body after its fixed
   header: at least 4 bytes remain; the attribute's length is at least 4
   and at most the bytes remaining. Otherwise the message is malformed.
   The next starts at the length rounded up to 4, ending as in point 1.
3. **Fixed headers.** A link body shorter than 16 bytes, an address
   body shorter than 8, an `NLMSG_ERROR` body shorter than 20 (its error
   and the request's header) or an `NLMSG_DONE` body shorter than 4 (its
   status) is malformed. Extra bytes inside a message after its
   attributes are covered by point 2.
4. **Values.** `IFLA_OPERSTATE` with a value other than one byte,
   `IFLA_MASTER`, `IFLA_GROUP` or `IFA_FLAGS` other than four,
   `IFLA_IFNAME` empty or longer than 16, or an address other than 4
   bytes for `AF_INET` (2) or 16 for `AF_INET6` (10), is malformed. An
   address message of `AF_INET` or `AF_INET6` with no address is
   malformed. An address message of another family is skipped once its
   attributes are walked (point 2): a dump of every family (5.4, point 7)
   also returns other families' addresses, which leave routing toward a
   server as it was.
5. **Tolerance.** Unknown message types and unknown attributes are
   skipped by their length. Duplicate attributes: the last one counts.
   Message flags other than `NLM_F_DUMP_INTR` are ignored. Message types
   below 16 that are not listed in 5.4, point 6, are skipped.
6. **Malformed** input is never partly trusted: messages before the bad
   one have been applied (each a change or a refresh on its own), and the
   bad one is a loss (section 7).
7. The sender has already been checked by the site: only datagrams from
   the kernel, whole, reach the decoder (ADR 0005, sheet 23).

### 5.7 States and ordering

1. **Start.** The monitor asks for no dump until the driver says its
   notify socket has joined its groups ("subscribed"). Then the first
   snapshot starts. Until it completes, the generation is unavailable.
2. **Snapshot.** The monitor asks for a link dump, then an address dump,
   one at a time, each with the next sequence number of its socket
   (5.8, point 6, item 10). Dump messages with any other sequence number
   are stale and ignored. Each dump's records fill a
   fresh table; the live tables are not changed by a dump.
3. Notifications received while a snapshot runs are applied to the live
   tables, exactly as at any other time (point 5). A link or address
   notification also makes the snapshot **dirty**: it may describe a state
   the dump read before or after it, so the snapshot is never merged or
   published. It runs on to its barrier (point 4), and when that comes
   back it is taken again; that is not a failed snapshot (5.5, point 4)
   and moves nothing, since each change that made it dirty moved the
   generation itself. Route, rule and nexthop notifications leave it: the
   tables hold neither. A link or address notification read after the
   snapshot began and before its first dump is asked for marks it too,
   though that dump may well show the change. This is a deliberate trade
   `[OWN]`: it costs one more round trip, during which nothing is
   readable, so it fails closed, and it needs no second rule for when a
   snapshot can become dirty.
4. **Completion.** When the address dump's `NLMSG_DONE` arrives, the
   driver sends a **barrier** on the notify socket: `NLMSG_NOOP` with
   `NLM_F_REQUEST | NLM_F_ACK` and a sequence of its own, which the kernel
   acknowledges on that socket, after every notification queued before
   it (EXECUTED on the guest's kernel: the acknowledgement is an
   `NLMSG_ERROR` of error 0 and that sequence). The barrier outstanding
   when a datagram arrives is the one that datagram is checked against,
   whole, before any of it is applied. It is accepted only when the
   datagram decodes whole, holds no `NLMSG_OVERRUN` (otherwise the bad
   message is a loss, point 6, which abandons the snapshot), and holds
   exactly one control reply (`NLMSG_ERROR` or `NLMSG_DONE`) of the
   barrier's sequence: an `NLMSG_ERROR` of error 0, echoing an
   `NLMSG_NOOP`. Any other control reply of that sequence in the datagram,
   before or after an acknowledgement, fails the snapshot (refused; 5.8,
   point 6, item 6). A change's notification answers nothing, whatever
   sequence it carries. Every record of the datagram is applied in order; at the
   acknowledgement, with the snapshot not dirty, the fresh tables replace
   the live ones, so later records of the datagram apply to them, and
   their moves are told unpublished; after the datagram's last record the
   generation moves (cause: snapshot) and is published. So
   the publication follows everything the notify socket received before
   the dump ended, an overflow among them, on the one worker that reads
   that socket. This move is required: a change between the subscription
   and the end of the dump may already be in the fresh tables, so its
   notification, read afterwards, looks like a refresh.
5. **Notifications.**
   - route, rule or nexthop, any of them: move;
   - link added or changed: move unless the table holds the link with
     the same usability (5.1, point 1); the table is updated;
   - link removed: move; the link and its addresses leave the table;
   - address added or changed: move unless it is a refresh; the table is
     updated;
   - address removed: move; it leaves the table;
   - `NLMSG_OVERRUN`: a loss;
   - anything else: skipped.
   One datagram with several changes moves the generation once per
   change.
6. **Losses** (section 7) make the generation unavailable, then tell
   every consumer of the move at once (after the first snapshot; 5.3,
   point 5), and start a fresh snapshot,
   abandoning one in progress; its completion publishes again. After a
   loss on the notify socket (an overflow, a truncated or malformed
   datagram, `NLMSG_OVERRUN`, a failed receive) the driver makes that
   socket again, joined, before the snapshot may start: its queue may hold
   records from before the loss, which would otherwise be applied to the
   fresh tables after they were built. A resume is a loss too (changes
   seen by the network while the machine slept may not reach the kernel
   until later), but it leaves the notify socket's queue whole.
7. **The driver** `[OWN]` is 5.8's: two workers, each with one socket and
   one wake, whose every wait is finite and whose every request has a
   deadline. A dump that does not end in order (links, then addresses,
   then the barrier) may still be running in the kernel on that socket, so
   the request socket is made again before the next dump. When either
   worker ends, or the owner drops the handle, the source stops (5.2,
   point 4).
8. **Where it lives** `[OWN]`, checked against ADR 0004, C4. The counter,
   the hooks, the decoder and the state machine are a new pure crate,
   `ironafs-netgen` (its only dependency is `ironafs-time`, 5.8, point 1;
   its consumers, pure crates among them, read the counter's type). The
   workers are in the driver
   `ironafs-net`, which C4, point 3, gives the UDP driver; the monitor is
   the other network driver, and it uses only `ironafs-os`'s
   `linux-rtnetlink` site; this is a named departure from C4, point 3's
   row. C4, point 1's table gains the row (section 13, Q4).
9. A move happens before anything that depends on the new state is read
   by a consumer (5.3, point 2). There remains a window between the
   kernel's change and the monitor reading its notification, in which a
   reader still sees the old generation; it is a residual like C23,
   point 4's, bounded by how fast the notify worker reads.

### 5.8 Stop, wake and barrier model

Status: built, with the two durations of point 8 still provisional. This
subsection is the design of the monitor's driver under ADR 0005, sheet
23, as amended on 2026-11-22 (row 23: the bounded wait, the wake
descriptor and non-blocking sends and receives) and by the amendment
proposed on 2026-12-24 (the group set of point 9 and the wait on a wake
alone, point 4, step 9). Where a point applies sheet 23, it quotes the
text it applies. Point 12 lists where the code fills a gap in these
points or differs from them.

1. **The parts** `[OWN]`.
   - **Two workers,** each a thread of `ironafs-net` that owns one route
     socket: the **notify worker** receives on the notify socket, makes
     it again after its losses, and sends the barrier on it; the
     **request worker** sends the dumps on the request socket, receives
     their answers, and makes that socket again. A worker sends and
     receives only on its own socket. The barrier is the notify
     worker's, because its answer arrives on the notify socket and its
     deadline is that worker's to watch.
   - **Two wakes,** one per worker, each one `eventfd` of sheet 23 ("make
     a wake (one `eventfd`), signal it from any thread, and clear it").
     A worker's wake is made inside that worker's thread, at its start,
     and split in two handles over the same descriptor: the **owner
     side,** which clears and waits, is neither `Clone` nor `Send`, so
     it never leaves the thread that made it; the **signal side,** which
     only signals, is `Send` and `Sync`. So no thread can clear or
     wait on a wake that is not its own (sheet 23: "Each thread that
     waits on a route socket has its own wake; no other thread waits on
     it or clears it").
   - **Startup.** `spawn` starts each worker with a handoff channel. A
     worker makes its wake and sends its signal side, or the failure to
     make it, back to `spawn`; a handoff channel that disconnects
     without either is a failure. **A handoff send never waits:** each
     handoff channel has room for its one message, and each worker
     sends on it exactly once, so the send completes whether or not
     `spawn` still holds the receiver (a send to a dropped receiver
     returns at once with the message refused, and the worker ends).
     This rule is chosen over dropping the receivers before the joins
     `[OWN]` because it removes the wait itself rather than ordering
     around it. The worker then waits on the **start
     decision,** one cell shared by both workers, which `spawn` sets
     once, to "start" or "abort", and which no worker sets.
     **Until "start", the join handles belong to `spawn`'s startup
     guard, never to the handle.** The guard holds the cell and the join
     handle of each worker started so far. `spawn` sets "start" only
     after both handoffs have succeeded and both signal sides are
     installed, so each worker has its peer's signal side before its
     first turn. They are installed beside the locked state, not in it,
     since they are used only once the lock is released (point 2; sheet
     23: a stop "is decided under the caller's state lock and then
     signals that worker's wake"); in that one step the guard sets
     "start" and moves both join handles into the handle, a move that
     cannot fail or unwind (no allocation, no call that can panic). On
     every exit before that step (a failure returned, or an unwind) the
     guard's drop first sets "abort", which releases every worker still
     waiting at the decision, and only then joins the workers it holds.
     **No join waits on a send or on the decision:** before "start" a
     worker runs one sequence: make its wake (a call that does not
     wait); send its handoff once (which never waits, above), or end at
     once if the wake could not be made or the message is refused; then
     read the decision, waiting only until it is set. "Abort" is set
     before the first join, so a worker at any point of that sequence
     reaches the decision, reads "abort", and ends, as every worker
     exit does, through point 3's exit guard (which finds the source
     stopping, or stops it, and does nothing more). No step of the
     sequence waits on anything the guard holds back, so each join
     waits only for a worker on its way to that exit.
     Both workers read the same decision, so neither can begin a turn
     while the other is aborted, and none has entered a turn, so the
     joins wait on no route call. `spawn` then stops the source and
     fails, as it does for a socket now. Of the two shapes that keep
     "abort" before any join, this one is chosen `[OWN]` because it
     makes the order structural: before "start" no handle owns a join
     handle, so no destructor's order can put a join first, and the
     handle's drop needs no path for an unset decision. Once "start" is
     set, the handle owns the workers, and anything after it (an unwind
     included) ends through the handle's drop. The set of
     started workers is fixed when the decision is set, and the
     completion result (test 17) is set only after that and after every
     started worker has ended.
   - **One monitor per process** `[OWN]`. `spawn` refuses to start a
     monitor while another one's state still exists in the process (a
     process-wide flag, set by `spawn` and cleared when the state is
     dropped). The daemon needs one, and with one there is no hook of one
     monitor that drops another's handle while holding the first one's
     lock, which would need a second state lock or a join under a held
     lock.
   - **One state lock** (a `Mutex`) over: the monitor of 5.7, the
     attempts (point 6), the two sockets now in place, each with an
     **instance number** from a `u64` counter that is never reused and
     with its own **sequence counter** (point 6, item 10), whether each
     socket must be made again, and the stop (point 3). The lock is
     taken only through one wrapper, whose guard also records, for the
     thread holding it, which state's lock it holds (a thread-local mark
     naming that state instance, set when the guard is made and cleared
     when it drops). A drop compares the mark with its own state, not
     only its presence.
   - **The clock** is the daemon's shared `Clock` (ADR 0004, C37),
     handed to `spawn`. Only the workers sample it. `ironafs-netgen`
     calls no seam: it is given each sample as a value (a `Stamp`, or
     the failure), so its decisions stay pure and are tested without
     threads.
   - **Two new dependency edges,** both on `ironafs-time` (pure,
     `no_std` with `alloc`): `ironafs-netgen`, for the sample and
     deadline types, which makes it its only dependency (in place of
     5.7, point 8's "no dependencies"), and `ironafs-net`, for the
     `Clock` interface. `check-deps` permits the second already; the
     first needs `check-deps` to permit exactly that edge. Both are
     recorded in section 13, Q4, with C4's amendment.

2. **What is done under the lock** `[OWN]`. Only: the monitor's calls
   (the consumers' hooks among them), registering, committing and
   ending attempts, installing a socket made outside the lock, reading
   or applying the stop, and taking a clock sample, which reads clocks
   and waits for nothing. **Never under the lock:** a send, a receive,
   a wait, a wake's signal or clear, making a socket, or joining a
   thread (sheet 23: "the caller never sends under its state lock";
   "wait, with the lock released"). A wake's signal and clear are I/O
   on a descriptor; keeping them outside the lock keeps every call that
   enters the kernel for a descriptor outside it.

3. **The stop.**
   - **Who decides it.** Each stop is decided under the lock, by
     `Monitor::stop` (every hook told once, reads fail): by the handle's
     drop on a thread that does not hold this state's lock (below); by a worker
     that ends, for any reason, through its exit guard; by the monitor
     itself (exhaustion, 8 failed snapshots in a row, 5.5, point 4); by
     a failed signal or clear of a wake (below); or by a deferred
     request (the next bullet). The stop is the first
     thing each lock hold checks, so nothing is applied after it.
   - **The handle's drop is keyed to the lock, not to the thread.** A
     drop on a thread whose mark names this handle's own state (point 1)
     is made inside a hold of that state's lock. Through the handle only
     a hook told on a worker's thread can make one: a resume borrows the
     handle and the handle's own drop holds it exclusively, so a hook
     either of them tells cannot drop it too. The rule does not rest on
     that: a drop inside a hold on any other thread takes the same path
     (test 21). That drop only records a
     **deferred request** and joins nothing; it cannot take the lock
     its own thread holds, and its thread cannot join workers that need
     that lock. A drop on a thread that does not hold the lock takes it,
     decides the stop, releases, signals both wakes, and joins both
     workers. No worker runs code outside the driver's own while it
     does not hold the lock (hooks run only under it, 5.3, point 3), so
     a worker never reaches the joining path.
   - **A deferred request is made only under the lock.** The request
     is the driver's, not public: the only caller is the handle's drop,
     and only on the lock-holding path above, so the request is always
     set inside the hold of the thread that owns the lock, before that
     hold's last check. The monitor applies it after the hooks of the
     move being told and before the publisher stores that move's value,
     so the move is never published. Every lock hold of a worker, the
     handle and the resume input ends by applying a request still
     pending, then reading the stop: a worker whose hold stopped the
     source (by that request, an eighth failure or exhaustion) ends
     after the release, signalling its peer, and never goes on to a
     send or a wait. So no lock is released with a request pending, and no
     request can arrive between the publisher's check and its store
     from another thread. `Monitor::is_stopped` is true only once the
     stop is applied; the pending request is read separately
     (`stop_asked`). So a driver that leaves its loop on `is_stopped`
     never leaves a generation readable.
   - **How each worker is woken.** The thread that decided the stop
     releases the lock, then signals the wake of each worker that is not
     itself: the handle and the resume input signal both, a worker the
     other. The signals are sent from a drop guard armed before the
     lock is taken, so a hook that unwinds while told of the stop does
     not skip them (sheet 23: "A stop ... is decided under the caller's
     state lock and then signals that worker's wake").
   - **How a worker ends.** At every lock hold it finds the stop and
     returns, without sending or waiting again. Its exit guard finds the
     source already stopped and does nothing more. A send committed
     before the stop (point 6, item 3) is still made, even if the stop
     lands between its commit and its call; its outcome is discarded,
     since the source has stopped, and the worker ends at its next lock
     hold. A worker that the signal reached ends when its current or
     committed call returns. One that the signal did not reach ends at
     its next return from a wait, whose timeout is at most
     `ROUTE_WAIT_HORIZON` (point 5), subject to the kernel's rounding
     and scheduling. So the handle's drop, which joins both workers,
     returns once each worker's committed or in-progress call has
     returned and the workers are scheduled, plus at most one wait's
     timeout and the hooks' run (5.3, point 3: hooks never block). The
     wait's own timeout bounds a wait; no signal bounds a send or a
     receive. A receive with `MSG_DONTWAIT` returns at once; whether a
     send with `MSG_DONTWAIT` can still wait inside the kernel is
     UNVERIFIED (sheet 23, section 13, Q9). The same condition holds for
     every timing this section states: a worker inside a send does not
     look at its deadlines or, for the notify worker, read
     notifications, so expiry, retries and the worst case of point 8 are
     bounded only once committed calls return. Q9's measured maximum is
     the evidence for how long that is; correctness, as opposed to
     timing, depends on it nowhere.
   - **Failed wake I/O is fatal.** A signal or a clear that fails (an
     error, or a transfer other than 8 bytes, as the site reports it) is
     reported by the thread that saw it: it takes the lock, stops the
     source (`Monitor::stop`: every consumer told, reads fail, no fresh
     snapshot), releases, and signals the wakes it still can; a worker
     then ends. The other worker sees the stop within one wait's
     timeout even if its own wake cannot be signalled (sheet 23: "A
     failed signal or clear is fatal"; "consumers are invalidated at
     once and the source stops, with no fresh snapshot").
   - **No netlink message ends a receive.** A receive
     never blocks (`MSG_DONTWAIT`), and a wait ends on its own wake or
     its timeout (sheet 23: "The wake replaces any netlink message sent
     only to end a receive").

4. **A worker's turn,** in this order (sheet 23: "clear its wake; take
   the state lock and read what it must act on (a stop, its outstanding
   attempts and their deadlines); release the lock; wait, with the lock
   released"):
   1. Clear its own wake.
   2. Take the lock. In this order, each step ending the hold early
      where it says so (and, as every hold does, point 3, ending with a
      last read of the stop: a hold whose own transitions stopped the
      source ends its worker after the release):
      - If stopped, release and end.
      - Take a fresh sample. End, as expired, each of its own attempts
        whose deadline has passed or whose latched doubt has moved
        (point 6); if the sample failed, end every one of its own
        attempts that way.
      - If its socket must be made again, register nothing: release,
        and go to step 3.
      - Read whether a dump (request worker) or a barrier (notify
        worker) is wanted with no attempt of its own live for it, and,
        with a valid sample, and for a barrier once step 4's hold is
        over, register it (point 6, item 2) and commit
        it to dispatch (point 6, item 3). Read the deadlines of its live
        attempts. Release.
   3. If its socket must be made again: make it with the lock released.
      **If it cannot be made,** take the lock: a notify socket that
      cannot be made stops the source, since no change can be followed
      without it, and its worker ends; a request socket that cannot be
      made counts as one failed snapshot and, unless that stopped the
      source, its worker goes to step 9. Otherwise
      take the lock, install it under a new instance number with a
      fresh sequence counter unless the source stopped meanwhile, and,
      for the notify socket, tell the monitor it is subscribed (5.7,
      points 1 and 6); release, signal the other worker if the change
      concerns it, and start the turn again. Registration comes only in
      a later hold, on the new instance, so no attempt is ever
      registered on an instance the same turn replaces. On the notify
      socket the monitor asks for nothing until it is subscribed (5.7,
      point 1); on the request socket step 2's order is the gate.
   4. Send each attempt committed in step 2, without the lock, on the
      socket instance it was registered on (point 6, item 3). If the
      send fails ("interrupted" is not a failure), its attempt ends in a
      hold of its own (point 6, item 7), and the next try does not follow
      at once, or eight failures in one instant, for want of buffer
      space, would stop the source. The request worker, whose socket must
      be made again, goes to step 9. The notify worker, whose socket
      stays, skips step 5 and goes to step 6 with the horizon as its
      timeout, so it still reads notifications. It also **holds its next
      barrier off** until a horizon after the failed one's registration,
      on the awake clock. If step 2 finds more than a horizon left,
      the clock has gone back and the hold ends. The request worker can
      finish both dumps and ask for a barrier within milliseconds. Its
      signal ends the wait. A failure whose attempt had already ended
      (point 6, item 3) is no failure of this step: go on as after an
      expiry, with step 5's hold.
   5. Take a fresh sample, without the lock, and check it against the
      deadlines and latches copied in step 2: if the sample failed, a
      deadline has passed, or the awake doubt count is above a latch,
      take the lock; if stopped, release and end; end each affected
      attempt still live, as expired (once, point 6, item 7), and apply
      any request those transitions' hooks left pending; then read the
      stop and the renewal state again, since an expiry can itself stop
      the source (the eighth failure, or a hook's deferred drop) or mark
      the socket to be made again; release. If the source stopped, end
      (signalling the peer, point 3). If the socket must be made again,
      go to step 3. Otherwise wait: work the hold left wanted of this
      worker is another worker's change, whose signal is still in the
      counter and ends that wait at once. The timeout is the horizon
      after such a hold, and else comes from the sample (point 5). With a
      failed sample, register nothing and
      wait with the horizon: a failed sample never restarts the turn, so
      a clock that keeps failing leaves each worker waiting one horizon
      per turn, still receiving and handling notifications, not
      spinning.
   6. Wait on its socket and its own wake, with that timeout.
   7. Act on what the wait returned:
      - "timed out", "interrupted", or the wake alone: start the turn
        again;
      - an error of the wait itself: point 7, then start the turn
        again;
      - the socket ready (readable, error or hangup), with or without
        the wake: take the lock; if stopped, release and end; record any
        error and hangup flags as
        **pending** on that socket instance, in the locked state, which
        holds off the barrier's publication until they are resolved
        (point 7); with no flag pending, end a dump that is due as in
        step 2 (a barrier that is due, and a dump that is due with a flag
        pending, are left to step 8's first receive, which ends them in
        its own hold, so that a fault of that receive and the expiry count
        once: point 6, item 7); read the stop again; release; then receive (step
        8). A request socket that is to be made again is read only to
        resolve a flag. So the stop and every deadline change are handled
        before the socket is read (sheet 23: "the worker handles the
        stop and any deadline change before it receives from the
        socket").
   8. Receive, taking the lock for each outcome (point 6 for a
      datagram, point 7 for pending flags) except a foreign datagram
      with no flag pending on this socket. Such a datagram counts
      towards the batch but takes no lock or clock sample. Receive
      until the first of:
      "nothing queued"; `RECEIVE_BATCH` receives in this turn; a loss
      that makes the socket again; a stop; "interrupted". Then start the
      turn again. With flags pending, the first receive's outcome,
      whatever it is ("interrupted" included), resolves them in its own
      hold (point 7), so no flag outlives the turn that recorded it and
      no retry loop follows it. If what was received ended a dump as
      interrupted (`NLM_F_DUMP_INTR`), or was a loss of the request
      socket with no dump live, go to step 9 in place of starting the
      turn again: neither is counted, so only that wait bounds the tries.
      `RECEIVE_BATCH` is a named constant of `ironafs-net`, 16
      datagrams `[OWN]`: large enough that one turn drains an ordinary
      burst, small enough that a notify socket that never empties still
      returns to step 1 every 16 datagrams, where a newly wanted barrier
      is registered and sent and due attempts are ended. So a stream of
      notifications cannot hold off a barrier or a retry.

   9. **Wait on the wake alone,** on no socket, for a horizon; then
      start the turn again. First clear the wake, and take the lock to
      read the stop: a signal still in the counter would end the wait at
      once, and this worker's socket is to be made again whatever that
      signal announced. After an interrupted wait the worker takes the
      lock and reads the stop again, since the stop's own signal may have
      failed; then the wait is made again with the time
      left to a horizon from its start, on the awake clock. If the clock
      fails or the time left grows, the pause ends. Only
      the request worker comes here, from steps 3, 4 and 8, with its
      socket to be made again and the generation unavailable. The old
      socket has nothing more to say: the rest of an unfinished dump, or
      an error or a hangup it keeps reporting, would end a wait on it at
      once, and the tries would again follow each other in one instant.
      A signal made during this wait ends it early, as it ends every
      other, and each signal follows a change of what this worker must
      act on, whoever made that change: a resume signals only the workers
      whose work it changed. If the
      wait itself fails, point 7 says what that counts.

   **Every change another worker must see is followed by its signal.**
   A lock hold that changes what the other worker must act on (the
   dump the monitor asks for, the barrier it wants, an attempt of the
   other worker ended by this hold, a stop, a fresh subscription) is
   followed, after its release, by a signal of that worker's wake.
   **Why no signal is missed** `[OWN]`: a signaller changes the state
   under the lock before it signals, and a worker clears before it
   reads under the lock. If the worker's clear comes after a signal,
   its read comes after the change that signal follows, and sees it. If
   the clear comes before the signal, the signal stays in the counter
   and ends the worker's next wait at once (sheet 23: "So a signal made
   after the read is still in the counter, and ends the wait"). Neither
   order loses a stop: the two failure cases, a signal made before the
   clear whose change the read misses, and a read made before the
   change whose signal is cleared unseen, need a signal made before its
   change, which this order forbids.

5. **Every wait is finite** (sheet 23: "always has a finite timeout";
   "never more than a named horizon constant, `ROUTE_WAIT_HORIZON` (1
   second ...)"). The timeout passed to the wait is the time left, on
   the awake clock, from the sample of step 5 to the earliest deadline
   among the worker's own live attempts and, for the notify worker, the
   end of step 4's hold while it lasts, capped at
   `ROUTE_WAIT_HORIZON`; with neither, it is the horizon, and so
   it is in step 9. With
   a failed sample, step 5 ends the live attempts and the wait takes the
   horizon, turn after turn, while samples fail (sheet 23: "Meanwhile
   each wait takes `ROUTE_WAIT_HORIZON` as its timeout, the bounded
   fallback horizon, and after every return the worker checks its stop
   and whether the clock has returned"). A timeout of zero is passed as zero, never as a negative
   (infinite) value; the site rounds a remainder below one millisecond
   up. How long the wait then takes is the kernel's: the horizon bounds
   the timeout passed, subject to the kernel's rounding and scheduling
   (sheet 23, Context, poll(2)). **After every return,** "interrupted"
   included, the turn starts again from step 1, so the next timeout
   comes from a fresh sample and an earlier one is never passed again
   (sheet 23: "an earlier timeout is never passed again"). An
   interrupted send is point 6, item 3. An idle worker wakes once per
   horizon.

6. **Attempts** (sheet 23: "Each attempt is registered before its
   send"; "One terminal transition per attempt"; "An answer is accepted
   only while its attempt is live and in time").
   1. **Kinds.** A link dump and an address dump, the request
      worker's; a barrier, the notify worker's. At most one dump
      attempt and one barrier attempt are live at a time.
   2. **Registration,** under the lock, with a valid sample taken in
      that hold, on a socket instance that need not be made again: an
      **id** from a `u64` counter never reused; the **socket
      instance;** the **sequence,** the next of that instance's own
      counter (item 10); a **deadline** on the awake clock, the sample's
      awake instant plus the kind's duration (point 8), as an
      `AwakeDeadline`; and the **latched doubt,** the sample's awake
      doubt count. A deadline that does not fit in 64-bit nanoseconds
      is handled as if the sample had failed: nothing is registered
      (it needs some 584 years of awake time). While samples fail
      nothing is registered, so no deadline is set until a valid
      sample returns (C37, point 5).
      **Why not the seams `Deadline`** (a named departure `[OWN]`): its
      constructors may be called only from a crate's one named sampling
      function, with `from` a request's recorded arrival or a reply's
      `first_sent` (`docs/specs/seams-and-scheduling.md`, 5.3, point
      2). An attempt starts at its own registration, which is neither.
      So the monitor keeps the pair, the `AwakeDeadline` and the latched
      awake doubt count, and must keep both of `Deadline`'s checks on
      the awake clock: the deadline has passed once the awake clock
      reads at or past it, and it has failed once the awake doubt count
      is above the latch, even if the sample taken now is good (that
      section, 5.3, points 2 and 4). Using `Deadline` itself would need
      that section to admit a third `from`.
   3. **Dispatch.** In the same hold as its registration, the attempt
      is **committed** to one send: the worker takes its bytes, id and
      socket instance, then releases the lock and sends. A committed
      send is made even if the attempt ends in the gap (a resume or a
      loss abandons it, or another hold expires it): the send's request
      was registered on that instance before it left, so its reply is
      a reply to an ended attempt (item 9). The send's outcome is then
      reported under the lock by id: if the id is no longer live it is
      discarded and counts nothing; if it is, a failure ends it (item
      7). An interrupted send is committed again only in a new hold:
      the worker takes the lock, checks the stop, that the attempt is
      still live, and from a fresh sample that it is in time, and then
      commits it again and sends with the lock released, or ends it as
      expired. A send never leaves without a commit in a hold where its
      attempt was live, and never on an instance other than the one it
      was registered on.
   4. **An answer,** a record of the attempt's sequence received on its
      socket instance, is checked in the lock hold that handles its
      datagram, before any record of that datagram is applied: the
      attempt is live, the datagram came on the attempt's socket
      instance, and a fresh sample taken in that hold shows the deadline
      not passed and the awake doubt count not above the latch. If the
      attempt fails the time check, it ends as expired first, and the
      datagram is then handled with that attempt gone. On the notify
      socket, a datagram's notifications are applied whatever the
      barrier's fate (5.7, point 5); only the barrier's answer depends on
      it. A failed sample in that hold ends every attempt of that worker
      as expired, and the datagram is handled the same way.
   5. **A dump's answer.** Each intermediate record that passes is
      applied to the fresh tables and the attempt stays live. Its
      terminal answer is its `NLMSG_DONE` with a status of 0 or more,
      which ends it as completed (and asks for the next dump or the
      barrier, 5.7, points 2 and 4). A record of its sequence with
      `NLM_F_DUMP_INTR` ends it as interrupted. An `NLMSG_ERROR` of its
      sequence, a
      negative status, and every other check of section 7's dump row end
      it as failed, with that row's cause.
   6. **The barrier's answer.** The datagram is checked whole first
      (5.7, point 4). Only a **control reply** can answer a barrier: an
      `NLMSG_ERROR` (an acknowledgement or an error) or an `NLMSG_DONE`.
      The barrier is accepted only if the datagram holds
      **exactly one control reply of the barrier's sequence, and that is
      an `NLMSG_ERROR` of error 0 echoing an `NLMSG_NOOP` header.** Any
      other control reply of that sequence, before or after it (a second
      acknowledgement, an acknowledgement of another request type, an
      error, an `NLMSG_DONE`), ends the barrier as failed (refused).
      A record of any other type neither accepts nor refuses it, whatever
      its sequence: it takes the ordinary path (5.7, point 5). Such a
      record may carry the sequence of the request that made the change
      (section 13, Q10), and another process chooses that sequence, so it
      can equal the barrier's by chance. A
      datagram with no control reply of the barrier's sequence leaves the
      barrier live. The header's port id is not read `[OWN]`: this socket
      sends nothing but barriers, one at a time, so a control reply of the
      live one's sequence is its own. That rests on the kernel answering a
      request on the socket that sent it. Q10 counts the control replies
      to another process that reach this one: more than 0 would mean the
      port id has to be read too, or another process's no-op could pass
      for the barrier's.
   7. **The terminal transition.** An attempt ends only through one
      function, under the lock, given the attempt's id and an outcome:
      completed, failed (a refusal or a bad answer, with its cause),
      send failed, receive failed, expired, interrupted, or abandoned.
      It acts
      only if that id is live: it removes the attempt and tells the
      monitor; every later call with that id finds it gone and does
      nothing. So a send failure, an expiry and an answer racing for one
      attempt are decided by whichever takes the lock first, and once.
      A send failure carries the id of the attempt it sent for, never
      the sequence alone, so it cannot end a newer attempt (sheet 23: "A
      send failure is charged to the attempt whose id it carries").
      Failed, send failed ("would block", a short send and any other
      error), receive failed and expired each count once as a failed
      snapshot (5.5, point 4, and section 7). A receive on the notify
      socket that fails, or that resolves a flag as a failure (point 7),
      ends a live barrier as receive failed before its deadline is
      looked at, so the two are one count and one loss, never two. A
      receive on the request socket that is any fault (a failure, an
      overflow, a truncation, or a flag resolved as one) ends a live dump
      the same way, with the fault's cause, late or not. Interrupted is not counted
      (section 7's row for it). Abandoned, the end of an
      attempt whose snapshot a loss restarted (5.7, point 6), is not
      counted; whether the loss that abandoned it is counted, section 7's
      row for that loss says.
   8. **After an attempt ends.** A dump attempt that did not complete
      marks the request socket to be made again before the next dump
      (5.7, point 7; point 4, step 2's order makes it so), so a reply to it can
      arrive only on a socket no worker reads any more. A barrier
      attempt that did not complete leaves the notify socket in place: a
      late acknowledgement of it carries a sequence no live attempt on
      that instance has, and is skipped.
   9. **A late reply to an ended attempt** does nothing: it is not
      applied, not counted, and moves nothing (sheet 23: "So a late
      acknowledgement cannot publish, even if it takes the lock before
      the expiry path does": if it takes the lock first, its own fresh
      sample finds the deadline passed).
   10. **Sequences are never reused on a socket instance.** Each socket
       instance has its own `u32` sequence counter, which starts at 1
       when the instance is installed and only grows; every attempt on
       that instance takes its next value, and no other instance's
       attempts touch it. A counter that has issued `u32::MAX` issues
       nothing more: its socket must be made again before the next
       attempt (the request socket at no cost; the notify socket as a
       loss with the cause of a failed receive, but not counted, since
       nothing failed). So a sequence is issued at most
       once per instance, whatever the other worker or an abandoned
       snapshot takes, and a reply to an ended attempt can never match a
       live one on the same instance (sheet 23: "A retired attempt's
       sequence is never issued again on the socket that may still carry
       a reply to it"). 0 is never issued, so no attempt's sequence is a
       default value. At one attempt per millisecond an instance runs
       out after about 50 days.

7. **Errors of the wait, and error and hangup on a route socket.**
   - **A failed wait** (the site's error for any `poll` failure other
     than "interrupted", `POLLNVAL` on either entry, any bit on the wake
     but `POLLIN`, an overflowed counter's `POLLERR` included, a bit
     outside those named, or a count that disagrees with the entries)
     is a monitor failure, not failed wake I/O, so it keeps sheet 23's
     invalidate-and-resnapshot rule ("on overflow, truncation, an
     interrupted dump or a monitor failure, invalidate the consumers at
     once and take a fresh verified snapshot before reusing state"; "the
     other failures keep the invalidate-and-resnapshot rule"); only a
     failed signal or clear stops the source. The worker treats it as a
     failed receive on its socket (the next bullet): consumers told at
     once, the socket made again before any snapshot, a live attempt of
     its own ended. The report cannot tell a bad socket from a bad wake,
     so the socket is renewed and the wake is kept: the wake is checked
     by its next use, since the turn starts again with a clear (step 1)
     and the other workers signal it. A clear resets an overflowed
     counter, and a wake that cannot be cleared or signalled is failed
     wake I/O, which stops the source as the sheet says. So the cause is
     recovered from in both cases without a new wake. A failed wait also
     counts once as a failed snapshot `[OWN]` (once in all: if it ends a
     live attempt of the worker's own, that end is the count), so a
     wait that fails
     every time stops the source after 8 with no snapshot completed
     between them (5.5, point 4) instead of renewing without end.
     A failed wait on the wake alone (point 4, step 9) finds the
     generation already unavailable and the socket already to be made
     again. After a failed send or a socket that could not be made, that
     failure was counted, and the failed wait adds nothing. After an
     interrupted dump nothing was, so there it is told and counted as any
     failed wait; otherwise a wake that ends each such wait at once would
     have the source ask without end.
   - **Error and hangup.** The worker applies sheet 23's rule as written:
     "A wait that reports `POLLERR` or `POLLHUP` on the route socket is
     followed by a receive. `POLLERR` is explained only by an error
     return of that receive: `ENOBUFS` takes the overflow path above, and
     any other error is a failed receive. `POLLHUP` is explained by no
     receive outcome." The flags are recorded under the lock in step
     7's hold and resolved by the first receive's outcome, in step 8's
     hold for that outcome, by exactly one row of this table. The rows
     are disjoint, decided by the flags pending and the outcome:

     | Flags pending | First receive's outcome | Path |
     |---|---|---|
     | `POLLHUP`, with or without `POLLERR` | any, `ENOBUFS` and "interrupted" included | failed receive |
     | `POLLERR` alone | `ENOBUFS` | overflow |
     | `POLLERR` alone | any other, "interrupted" included (an error return other than `ENOBUFS`, which the sheet makes "a failed receive"), a datagram, "nothing queued" or the empty-datagram error | failed receive |

     A datagram received on a failed-receive path is not applied. Each
     path, by socket:

     | Socket | Overflow path | Failed-receive path |
     |---|---|---|
     | notify | a loss, overflow (section 7), not counted | a loss, failed (section 7), counted |
     | request, a dump attempt live | that attempt ends as failed, overflow (counted, section 7's dump row) | that attempt ends as receive failed (counted, section 7's request-socket row) |
     | request, no dump attempt live | the request socket's loss, not counted, then step 9 | the request socket's loss, not counted, then step 9 |

     On the notify socket a loss tells every consumer at once and makes
     the socket again before any snapshot. On the request socket, an
     ended dump attempt withholds the generation, restarts the snapshot
     and marks the socket to be made again before the next dump (point
     6, item 8). **The request socket's loss** is the one transition for
     a request-socket fault with no dump attempt live, whatever the
     flags and outcome: under the lock the generation is withheld and
     every consumer told at once (as for any loss, 5.7, point 6), the
     snapshot in progress, if any, is abandoned (a live barrier with
     it), and the socket is marked to be made again, after step 9's
     wait: while the clock fails no dump is registered, so no failure is
     ever counted, and a socket that failed each time it was made would
     otherwise be renewed without end or pause. The fresh
     snapshot's first dump waits for that renewal (step 2's order).
     So every resolution of a flag withholds the generation and
     abandons the snapshot in progress (sheet 23: "consumers are
     invalidated at once, and the socket is made again, before any
     snapshot can publish").
   - **Publication is held off while a flag is pending.** Between step
     7's hold, which records the flags, and the hold that resolves them,
     the other worker may take the lock. While flags are pending on
     either socket instance, no barrier is accepted: a datagram that
     would accept it is handled as if no barrier were live (its
     notifications applied, the acknowledgement skipped), and the
     barrier stays live, to be abandoned by the resolution, which the
     tables above show abandons the snapshot in every case. So no
     snapshot publishes across a recorded fault, and the skipped
     acknowledgement loses nothing.
   - This fails closed whatever the kernel does, so the code does not
     wait on the measurement; whether an unexplained flag happens at
     all is UNVERIFIED (section 13, Q8).

8. **Deadline durations,** named constants of `ironafs-netgen`
   `[OWN]`, provisional until section 13, Q7, is measured on every
   supported kernel. No shipped program may start the monitor until
   section 13.1 records the measurements for Q5 and Q7 to Q10, including
   the hour of churn, for every kernel that program supports. For row 23,
   `implemented` in `sites.json` means only that the calls exist and are
   checked.
   - `DUMP_DEADLINE`, 10 seconds, for each link and address dump: from
     the request's registration to its `NLMSG_DONE`.
   - `BARRIER_DEADLINE`, 10 seconds, from the barrier's registration to
     its acknowledgement, which the kernel queues after every
     notification already queued (5.7, point 4), so it also waits for
     the notify worker to read that backlog.
   - Why these values: an attempt that expires is counted, and 8 in a
     row stop the source, so a deadline too short turns a slow but
     working kernel into a stopped source; a deadline too long only
     delays the retake after a lost answer, while nothing is readable.
     So the value is set long, far above an expected round trip of
     milliseconds, and the worst case on a kernel that never answers is
     8 deadlines, 80 seconds, before the stop.
   - Each must stay above `ROUTE_WAIT_HORIZON`, so that a worker checks
     an attempt at least once before it expires.

9. **The group set and the nexthops.** The group set is the one ADR 0005
   states in row 23 and in sheet 23's first obligation, by the amendment
   proposed on 2026-12-24 (#97): the eight groups of 5.1, points 1 and 3,
   as the constant mask `0x8004_05d1`. It is final once the owner accepts
   that amendment (ADR 0005, point 7.1). The bind with the nexthop bit
   was measured on a kernel before 5.3; section 13, Q5, says which
   kernels remain.

10. **The failure cases this model excludes,** each by the point named:
    - a stop a worker can miss, by a signal made before the clear or a
      read made before the signal: point 4's order and its argument;
      even a lost signal costs at most one wait's timeout (points 3 and
      5);
    - a wait with no finite timeout, or a timeout reused after
      `EINTR`: point 5;
    - an attempt sent before it is registered, or a reply matched to an
      ended attempt: point 6, items 2, 3, 4, 7, 9 and 10;
    - a worker that waits on another worker's wake: point 1 (the owner
      side is made in its worker's thread and is neither `Clone` nor
      `Send`);
    - a lock held across a wait or a send: point 2, and point 4's steps
      3 to 8, which take the lock only between those calls;
    - a failed signal or clear that is not fatal: point 3 (a failed
      wait is not wake I/O, and keeps sheet 23's invalidate-and-resnapshot
      rule, point 7).

11. **Tests, written before the code** (sheet 23: "The caller's design
    tests, through a seam over this site and a test clock"). The driver
    reaches the site through a seam of `ironafs-net` with two
    implementations: the site itself, and a scripted one whose wait
    returns what the test holds (ready, wake, both, timed out,
    interrupted, an error or hangup flag, a failed wait) and whose
    signal and clear can be made to fail. The clock is
    `ironafs-test-support`'s `SeededClock`, advanced, failed and
    restored by the test. A test that needs an interleaving drives the
    turn's steps one at a time from the test's own thread, so the order
    is the test's, not the scheduler's. Each test is shown failing
    against a planted copy of the defect it names.
    1. A lost wake: the other worker's signal fails; the source stops at
       once; a worker whose wake was never signalled still ends at its
       next return from a wait, whose timeout is at most the horizon,
       and the handle's drop returns.
    2. A signal between the read (step 2) and the wait: the wait returns
       at once with the wake.
    3. A signal before the clear (step 1) with its change made before
       the signal: the read of step 2 sees the change.
    4. The wake and the socket ready at once with a stop decided: the
       worker ends without receiving.
    5. The wake and the socket ready at once with an earlier deadline:
       the expiry is taken before the datagram is applied, and a dump's
       before its socket is read at all.
    6. The wait, a send and a receive each interrupted repeatedly, the
       clock advanced between returns: each next timeout comes from a
       fresh sample and is never the earlier one; the interrupted send
       is not committed again once its deadline has passed.
    7. A wait timeout: the scripted wait records each timeout passed;
       none is above the horizon and none is negative.
    8. A dump that is never answered: it expires at its deadline,
       counts once, and the socket is made again; eight in a row stop
       the source.
    9. A late acknowledgement after its barrier expired, both when the
       expiry takes the lock first and when the acknowledgement does
       (the clock advanced past the deadline before its hold): it never
       publishes, and the barrier counts once.
    10. A send failure racing an expiry of the same attempt: it counts
        once; a send failure for an ended attempt does not end a newer
        one.
    11. Every send is committed first: the scripted socket refuses a
        send whose sequence was never registered on that instance, and
        one that no hold committed.
    12. A clock that fails and returns between two of the monitor's
        samples (the doubt count moved above an attempt's latch): every
        outstanding attempt expires once; nothing is registered while
        samples fail, and each wait meanwhile is the horizon.
    13. An intermediate dump record before its deadline is applied; one
        at or after it is not, and the attempt expires.
    14. An error or hangup flag followed by an empty receive, and by a
        valid datagram: the datagram is not applied; on the notify
        socket a loss and a fresh socket; on the request socket a
        failed dump, counted once, and a fresh socket; with no dump
        live, a loss of the request socket (test 28).
    15. The barrier's datagram with a valid acknowledgement and another
        control reply of the barrier's sequence (an `NLMSG_DONE`, an
        error, a second acknowledgement, one of another request type),
        each before and after the acknowledgement: refused, nothing
        published. With a change's notification of that sequence in its
        place: applied as any other, the barrier accepted, nothing
        counted; and however many such notifications come without an
        acknowledgement, the barrier stays live and the source runs.
    16. A hook that drops the handle during a move: the publisher never
        stores that move's value. The test reads every value the
        publisher stores (a store log kept for tests), not only the
        reader after the call, so moving the stop check below the store
        fails it. `is_stopped` is false while the request is only
        pending inside the move, and no lock hold ends with it pending.
        The deferred request has no public caller: a drop on a thread
        that does not hold the lock takes the locked stop instead (test
        21).
    17. A hook that drops the handle: the test keeps the handle in a
        slot it owns, and the hook holds only a non-owning reference to
        that slot, so no cycle keeps the handle or its senders alive.
        Completion is a result the test reads with a bounded wait,
        independent of any hook's sender: set when every worker that
        started has ended, or by `spawn` when it fails after joining the
        workers it started, which covers a normal stop, a startup
        failure (a worker that never started included) and a halt. A separate case stops the source before the first
        snapshot and checks that this result is set and the hook never
        took the handle.
    18. A wake's owner side is not `Send` (a compile-fail doc-test), and
        each worker makes its own wake in its own thread.
    19. A sequence wrap: on one instance, with the first sequences
        issued there taken by an abandoned snapshot and other sequences
        meanwhile issued on the other instance, the counter reaches
        `u32::MAX`: no sequence repeats on that instance, and the next
        attempt is registered only on a new one.
    20. A notify socket that never empties while a barrier becomes
        wanted: the barrier is registered and sent within one
        `RECEIVE_BATCH`, and a due attempt is ended within one batch.
    21. What the handle owns, dropped inside a resume's hold of the
        lock, which the test drives itself, since through the handle no
        hook of a resume can drop it (point 3): the drop records the
        request and returns; that hold applies it; nothing deadlocks, and
        nothing is joined.
    22. A failed dump followed by the request socket's renewal: exactly
        one failure is counted, nothing is registered on the old
        instance, and the retry is sent on the new one.
    23. An attempt abandoned between its commit and its send: the send
        is made; its outcome is discarded; its reply is ignored;
        nothing is counted.
    24. A fault first seen by step 5's sample (a failed sample, a moved
        doubt count, a passed deadline): the affected attempts end once,
        before the wait. A failed step 5 sample with a dump attempt
        live: the attempt expires once and the request socket is made
        again (step 3) before any wait. Then, with the clock kept
        failing across several turns and no renewal due, each worker
        waits one horizon per turn, never restarts without a wait, and
        still receives and applies notifications.
    25. A failed wait, on each kind the site reports: consumers are told
        at once, the worker's socket is made again before any snapshot,
        the wake is kept, the source does not stop, and it is counted
        once; eight in a row with no snapshot completed stop the source.
        Separately, a failed clear and a failed signal stop it at once.
    26. `POLLERR` followed by an interrupted receive, and `POLLHUP`
        followed by an interrupted receive: each is a failed receive at
        once, after the stop and deadline checks, with the socket made
        again; the scripted receive keeps interrupting past the live
        attempt's expiry, and recovery still proceeds (no turn receives
        for that flag again).
    27. A datagram on the notify socket with notifications and no record
        of the live barrier's sequence, followed by the acknowledgement
        in a later datagram: the first is applied as notifications and
        neither refuses nor accepts the barrier; the second publishes.
    28. An idle source with a readable generation and no dump attempt
        live, then an unexplained flag on the request socket: reads fail
        at once, every consumer is told, nothing is counted, and the
        next dump is sent only on the renewed socket.
    32. An unavailable source with a live barrier and no dump attempt
        live: the request worker records `POLLHUP` in step 7's hold; the
        barrier's acknowledgement then reaches the notify worker before
        the request worker's receive resolves the flag. Nothing
        publishes; the acknowledgement is skipped; the resolution
        abandons the snapshot; the next snapshot publishes normally.
    29. Startup: the second thread fails to start (one worker exists);
        the second worker's wake cannot be made; a handoff channel
        disconnects, its worker having already exited before the
        decision is set; `spawn` unwinds after the first worker's
        handoff; and `spawn` unwinds after both handoffs succeed and the
        guard holds both join handles, immediately before "start". In
        each: no worker enters a turn; every worker still waiting at the
        decision reads "abort"; "abort" is set before any join begins;
        `spawn` stops the source and fails; and the completion result is
        set once every worker that actually started has ended. Two
        further cases abort while a worker's handoff send is in
        progress, one with the guard still holding that receiver and one
        with the receiver already dropped: in both, the send completes
        without waiting; with the receiver held the worker then reads
        "abort", and with it dropped the worker sees its message
        refused; in both it ends through its exit guard, and the join
        returns.
    30. One monitor per process: a second `spawn` is refused while a
        monitor's state exists, and allowed once it is dropped. The
        drop's comparison is tested on its own: a mark naming another
        state instance does not select the deferred path.
    31. A stop that lands between a send's commit and its call: the
        send is made, its outcome is discarded, and the worker ends at
        its next lock hold.
    33. An expiry in step 5 that is the eighth failure, and one whose
        hook drops the handle: the worker ends after that hold, signals
        its peer, and does not wait the horizon.
    34. `POLLERR` with an `ENOBUFS` receive on the request socket with no
        dump attempt live, on an idle source with a readable generation
        and on an unavailable source with a live barrier: the request
        socket's loss in both (reads fail at once, nothing counted, the
        socket made again, the barrier abandoned and unable to publish,
        whether its acknowledgement came before or after the
        resolution). `POLLERR | POLLHUP` with an `ENOBUFS` receive, on
        each socket: the failed-receive path, not the overflow one.
    35. More dumps marked interrupted in a row than the failures that
        stop the source: each is a loss told at once and not counted;
        each is followed by one wait on the wake alone, for the horizon,
        and only then by a fresh socket and the next dump. If each of
        those waits fails, the eighth stops the source.
    36. A request socket that cannot be made, and a request that cannot
        be sent, with the old socket holding more datagrams than a
        batch, reporting an error or a hangup, or failing every wait on
        it: one failure and one wait on the wake alone a turn, and the
        old socket is neither waited on nor read. If the waits on the
        wake fail too, the eighth failure stops the source, not the
        fourth.
    37. Barriers that cannot be sent, with the request worker answering
        each restarted snapshot at once: the sends are a horizon apart,
        notifications are still received between them, and a hold that is
        over shortens no later wait.
    38. A barrier past its deadline when a receive on its socket fails,
        with and without a flag: one loss and one count.
    39. The wait on the wake alone: a signal made before it does not
        shorten it, a stop made before it ends the worker, and an
        interruption is followed by a wait for the time left.
    40. Faults of a request socket with no dump live, one after another
        while the clock fails: each is followed by one wait on the wake
        alone, and none is counted.

    The Linux tests (section 10, point 4) also check that dropping the
    handle on an idle host returns. The overflow tests in `ironafs-os`
    and `ironafs-net` feed the burst to `ip -batch -` on standard input.
    Neither writes a temporary file.

12. **As built** `[OWN]`: what the points above leave open, and where
    the code or its tests differ from them.
    - **An interrupted send whose attempt has ended meanwhile waits for
      nothing:** the worker goes on as after step 5's hold.
    - **An unwind in `spawn` before "start" halts the source** in place
      of stopping it (5.2, point 4): a thread that unwinds calls no hook.
      A worker that had started has by then told the stop through its exit
      guard.
    - **A socket marked to be made again is not received on** once an
      expiry in step 7 marks it, unless a flag is pending, which its
      receive must resolve.
    - **A replaced socket is closed after the lock is released,** as
      every other call on a descriptor is made without it.
    - **The check that a wake's owner side is not `Send`** (test 18) is a
      unit test that does not compile if it becomes `Send`, in place of a
      compile-fail doc-test, which could not name a private type.

## 6. Arithmetic

| Sum | Bound | At overflow |
|---|---|---|
| message start + 16 | ≤ datagram length (65,536) | checked; malformed |
| message length rounded up to 4 | ≤ `u32::MAX` | checked; the datagram ends |
| attribute start + 4, + attribute length | ≤ body length | checked; malformed |
| attribute length rounded up to 4 | ≤ 65,535 + 3 | checked; the body ends |
| counter + 1 | < `2^64 - 1` | exhaustion; stopped (5.2, point 3) |
| a socket's sequence number + 1 | ≤ `u32::MAX` | checked; that socket issues nothing more and is made again (5.8, point 6, item 10) |
| socket instance + 1, attempt id + 1 | ≤ `u64::MAX` | checked; stopped |
| a deadline: awake time + duration | ≤ `2^64 - 1` ns | checked; nothing is registered (5.8, point 6, item 2) |
| failed snapshots in a row + 1 | ≤ 8 | stopped (5.5, point 4) |

## 7. Errors and failure

"Counted" is as a failed snapshot, towards the 8 in a row that stop the
source (5.5, point 4).

| Event | Effect |
|---|---|
| notify socket overflow (`ENOBUFS`) | move (overflow); fresh snapshot; not counted |
| truncated notification | move (truncated); fresh snapshot; not counted |
| malformed notification, or `NLMSG_OVERRUN` | move (malformed); fresh snapshot; not counted |
| after any of the three rows above | the notify socket is made again, joined, before the snapshot |
| a datagram from a sender other than the kernel | discarded unread. A pending error or hangup is a failed receive (5.8, point 7) |
| any other failed receive on the notify socket | move (failed); the notify socket is made again (joined before use), then a fresh snapshot; counted, once, whether or not a barrier was live |
| a notify socket that cannot be made again | stopped (5.8, point 4, step 3) |
| a request socket that cannot be made again | move (failed); fresh snapshot; counted; the next try follows a wait of at most a horizon on the wake alone (5.8, point 4, step 9) |
| a link or address notification while a snapshot runs | the snapshot is dirty: taken again when its barrier comes back, never published; not a failed snapshot, and no move beyond the change's own |
| dump interrupted (`NLM_F_DUMP_INTR` on a record of its sequence) | move (interrupted); the request socket is made again after a wait of at most a horizon on the wake alone (5.8, point 4, step 9), then a fresh snapshot; not counted, since the host's own changes cause it and that wait bounds the tries |
| dump truncated, malformed, answered with `NLMSG_ERROR` of its sequence or `NLMSG_DONE` of a negative status, holding `NLMSG_OVERRUN` of any sequence, or holding anything of its sequence after its terminator | move (the cause); the snapshot restarts; 8 in a row: stopped. A dump datagram is checked whole before any of it is applied, so `NLMSG_DONE` never completes a snapshot ahead of bad bytes, and nothing after the link dump's terminator is applied to the address dump, whose request is not yet sent |
| the barrier answered, in one datagram, with an `NLMSG_ERROR` other than error 0 echoing `NLMSG_NOOP`, or with any other or further control reply (`NLMSG_ERROR`, `NLMSG_DONE`) of the barrier's sequence, in any order (5.8, point 6, item 6); every other record takes the notification path, whatever its sequence | move (refused), after the datagram's records are applied; the snapshot restarts; counted as a failed snapshot |
| request socket receive failure, with a dump outstanding | as a failed dump: counted |
| a dump that cannot be sent | as a failed dump: counted; the next try follows a wait of at most a horizon on the wake alone (5.8, point 4, steps 4 and 9) |
| a barrier that cannot be sent | move (failed), counted. The snapshot restarts at once on the same notify socket. The worker keeps reading it and holds off the next barrier as in 5.8, point 4, step 4 |
| request socket receive failure, with none outstanding | move (the cause), not counted; the socket is made again after a wait of at most a horizon on the wake alone (5.8, point 4, step 9, and point 7), then a fresh snapshot |
| a dump or a barrier not answered within its deadline, or a clock that fails meanwhile | as a failed dump: counted (5.8, point 6) |
| a failed wait | move (failed); that socket is made again, then a fresh snapshot; counted, once (5.8, point 7, which also says when a failed wait on the wake alone adds nothing) |
| `POLLERR` or `POLLHUP` that the next receive does not explain | as a failed receive on that socket, and counted as one: on the notify socket always, on the request socket with a dump outstanding (5.8, point 7) |
| a wake that cannot be signalled or cleared | stopped (5.8, point 3) |
| resume | move (resumed); fresh snapshot; not counted |
| counter exhausted, the handle dropped, or a worker ended | stopped: reads fail, every hook told |
| the handle dropped by a hook | stopped once that move is told to every consumer, before it is published or another record is applied; both workers end |
| a hook panicked | halted: reads fail, no hook called again |
| any loss, until the fresh snapshot completes | reads fail (5.2, point 1) |

Every failure fails closed: consumers drop what they kept, and nothing
published before it is trusted after it.

## 8. Security

- The bytes are from the kernel, checked by the site (sender and
  wholeness), but they are still decoded as untrusted input (rules 1 to 3):
  a decoder flaw must not become a panic or an out-of-bounds read.
- A process with `CAP_NET_ADMIN` can change the network state and force
  re-authorisation and refetches. Repeated notify overflows keep the
  generation unavailable. Even without overflow, continuous link or
  address changes can dirty every snapshot (5.7, point 3). The generation
  then stays unavailable until a clean snapshot completes.
- A privileged process in the same network namespace that floods the
  request socket can stop the monitor. Although the worker discards
  foreign datagrams, an overflow during a live dump or a dump deadline
  missed under load counts as a failed snapshot. Eight failures without
  a completed snapshot stop the source (5.5, point 4). This is a residual
  risk. The group test in 13.1 shows a privileged sender on the notify
  group. Who can send unicast to either socket, including whether the
  kernel refuses unprivileged senders, is not measured.
- A hook that panics leaves nothing readable: a loss withholds the
  generation before any hook runs, and the driver halts the source when a
  thread unwinds from a hook or finds its lock poisoned (5.2, point 4).

## 9. Interoperability

Not applicable: the monitor talks only to the local kernel.

## 10. Tests

1. Decoder: golden datagrams written from 5.4's layout (a link, an
   address of each family, a route, a rule, a nexthop, `NLMSG_DONE` with
   and without `NLM_F_DUMP_INTR` and with a negative status,
   `NLMSG_ERROR` refusing and acknowledging, an address of another
   family, a point-to-point address and its peer); a reject corpus for each
   check of 5.6; a seeded sweep over truncations and changed bytes of the
   golden datagrams that asserts no panic, that a prefix is accepted
   exactly when it ends at a message's end (with that many messages), and
   that an accepted changed input holds no more messages than its length
   allows.
2. Counter and hooks: unavailable before the first move; strictly
   increasing; hooks read the old value during the call; exhaustion and
   drop stop it.
3. Monitor: each state step of 5.7 and each row of section 7, on scripted
   datagrams; the acceptance test with a recording hook per consumer; a
   planted source that never moves, shown failing that test; a planted
   overflow and truncation, each followed by every hook and a fresh
   snapshot request.
4. Linux, in a network namespace (Arm64 guest and the hosted Ubuntu
   runners): an address, a route and a policy rule changed, each moving the
   generation; an overflow, followed by a snapshot; a nexthop seen on the
   notify socket; an address dump of every family returning addresses.
5. The fuzz target `ironafs-netgen_received` hands arbitrary bytes, up to
   the receive buffer's 65,536, to a started source as one datagram in
   each state it can arrive in: idle, and waiting for the barrier, the
   link dump and the address dump. It checks that nothing panics, that the
   same bytes do the same twice, that nothing is readable after a loss,
   and that only the barrier's acknowledgement publishes a snapshot. Its
   seeds are replayed by the ordinary tests.
6. The driver, over a scripted site and a test clock: 5.8, point 11.

## 11. Revisit if

- the M2 tests show route or link messages moving the generation often on
  an idle host (then narrow 5.1, point 2, with the route answer);
- a supported kernel reports a nexthop change neither on the nexthop group
  nor as route messages.

## 12. Sources

- `netlink(7)`, `rtnetlink(7)` (manual pages);
- the kernel's user-space headers `<linux/netlink.h>`,
  `<linux/rtnetlink.h>`, `<linux/if_link.h>`, `<linux/if_addr.h>`,
  `<linux/if.h>`, `<linux/nexthop.h>`;
- the kernel's `ip-sysctl` documentation, `nexthop_compat_mode`;
- the kernel's netlink documentation, `userspace-api/netlink/intro`
  (the status of `NLMSG_DONE`).

## 13. Open questions

- **Q1. The route answer** (`docs/specs/dns-client.md`, section 13, Q4):
  through which interface the route toward an address leaves, asked with
  an `RTM_GETROUTE` request on the request socket. Later part of #97.
- **Q2.** Closed: the fuzz target is section 10, point 5's.
- **Q3. Resume detection.** The change that starts the monitor must
  also call `MonitorHandle::resumed()` when the daemon's clock pair
  detects a suspend (ADR 0004 C37, point 4).
- **Q4. The crate row**: C4, point 1's table gains `ironafs-netgen`, and
  point 3's `ironafs-net` row gains the monitor. Decided: the amendment of
  C4 (Working) is written with the M2a amendments (#53), a cross-PR item;
  until then the monitor's place in `ironafs-net` is a named departure
  (5.7, point 8). 5.8, point 1, adds two edges to that amendment:
  `ironafs-netgen` depends on `ironafs-time` and on nothing else, which
  `check-deps` enforces for normal and build dependencies (a development
  dependency, for the tests, is not checked); and `ironafs-net` depends on `ironafs-time`.
- **Q5. The nexthop bit**: whether the notify socket's bind with the
  nexthop bit succeeds, and whether the socket then receives each kind of
  change, on every supported kernel. On a kernel before 5.3, without the
  nexthop backport, the bind succeeds (section 13.1). Settled on Ubuntu
  24.04, the oldest supported kernel, on x86-64. Open: the measurement on
  24.04 on Arm64, and on 26.04 on both. It settles a kernel if its one run
  passes there: the bind succeeds, the kinds the test makes are each
  received, and the barrier's no-op is acknowledged.
- **Q6.** Closed: every wait is finite and every request has a deadline
  (5.8, points 5 and 6).
- **Q7. The deadline durations** (5.8, point 8): `DUMP_DEADLINE` and
  `BARRIER_DEADLINE` are provisional. Measure on each supported kernel
  (Ubuntu 24.04 and 26.04, x86-64 and Arm64, section 13.1), in a
  network namespace holding the caps' worst case (1,024 links and 4,096
  addresses, 5.5, point 3), the time from registration to `NLMSG_DONE`
  of each dump, and to the barrier's acknowledgement behind a backlog
  that fills the notify socket's receive buffer, over at least 1,000
  rounds each, with and without route churn. A round whose
  `NLMSG_DONE` or acknowledgement never arrives is recorded as a failed
  round, with its kernel, never left out of the timings. A duration
  stands if the longest round trip measured is at most a tenth of it
  and no round failed; otherwise it is raised to ten times that, or a
  failed round is explained first, and the evidence is recorded here.
- **Q8. Error and hangup without a cause** (5.8, point 7): whether a
  route socket ever reports `POLLERR` or `POLLHUP` that the following
  receive does not explain. The measurement: on each supported kernel,
  in a network namespace, a soak of each overflow the tests provoke
  (5.5, point 1; section 10, point 4) and of an hour of address and
  route churn, logging every wait's `revents` with the receive that
  followed; a flag that no receive explained, or none ever, is
  recorded with its kernel. It does not block the code, which fails
  closed either way (5.8, point 7). A kernel that raised such flags
  often would keep the generation unavailable (a loss each time on the
  notify socket) or stop the source (8 failed dumps on the request
  socket), and only the measurement can rule that out.
- **Q9. A send that waits inside the kernel** (5.8, point 3): whether
  `sendto` with `MSG_DONTWAIT` on a route socket can still wait inside
  the kernel, for a lock the kernel's own handler takes (ADR 0005,
  sheet 23, UNVERIFIED). The measurement: on each supported kernel, in
  a network namespace, the duration of every dump request and barrier
  send while another process keeps the kernel's routing busy (a batch
  of thousands of route additions and removals in a loop), over at
  least 1,000 sends each, recording the longest. Correctness holds
  either way. Timing does not: while a worker is inside a send,
  committed or in progress, it neither checks its stop and deadlines
  nor, for the notify worker, reads notifications. So the handle's
  drop, expiry and retries, and point 8's worst case of 80 seconds
  before a stop, are each bounded only once committed calls return and
  the workers are scheduled (5.8, point 3); the measured maximum is the
  evidence for that time, recorded here, and feeds row 23's own
  qualification.

- **Q10. What a notification carries** (5.8, point 6, item 6): whether
  a notification the kernel sends to the notify socket's groups carries
  the sequence of the request that caused it, in place of 0, and which
  port id. The barrier's rule holds either way, since no notification
  answers a barrier. Two things rest on the measurement: whether that
  chance is real, and that no control reply to another process's request
  reaches this socket, without which the port id would have to be read.
  The measurement: on each supported kernel, in a network namespace,
  another process changes a link, an address, a route and a rule, each
  request with a chosen sequence and `NLM_F_ACK`; the record is the
  sequence and port id of every notification of each, the count of
  control replies the notify socket received meanwhile (0 settles the
  second), and the port id in the acknowledgement of a barrier of its own.

### 13.1 Measurements

Made with the ignored tests of
`crates/ironafs-os/src/linux_rtnetlink/tests/kernel/measure.rs`, through
row 23's site alone, each as root in a network namespace of its own.
On the hosted runners the same tests need a manually dispatched
workflow, which the repository's workflow policy has still to admit.
From the repository's root:

```sh
unshare --net -- cargo test -p ironafs-os --lib --locked -- \
  --ignored --exact --nocapture --test-threads 1 \
  linux_rtnetlink::tests::kernel::measure::<test>
```

| Question | Test | Settings |
|---|---|---|
| Q5 | `q5_the_notify_socket_binds_with_the_nexthop_bit_and_receives_each_kind` | none |
| Q7, Q9 | `q7_and_q9_each_round_trip_and_send_at_the_caps_worst_case` | `IRONAFS_MEASURE_ROUNDS=1000`; `IRONAFS_MEASURE_CHURN` unset, for both modes; `IRONAFS_MEASURE_RECEIVE_BUFFER`, see below |
| A drained socket, below | `a_drained_socket_is_told_of_changes_again_after_an_overflow` | `IRONAFS_MEASURE_SECONDS=60` |
| Q8 | `q8_every_report_is_explained_by_its_receive_over_overflows_and_churn` | `IRONAFS_MEASURE_SECONDS=3600` |
| Q10 | `q10_what_a_notification_of_another_process_s_change_carries` | none |

Q7's backlog is three quarters of the notify socket's receive buffer,
which is the size the kernel gives a new socket,
`/proc/sys/net/core/rmem_default`. The kernel `6.8.0-147-generic` does not
show that file in a network namespace of its own. There, set
`IRONAFS_MEASURE_RECEIVE_BUFFER` to what the file holds outside, read
before `unshare`; without either the test fails before it measures. Only
the measurement reads the file, never the monitor.

**The churn** is a line of `ip -batch` processes, one after another, each
adding and removing 2,000 routes ten times. One process that reads lines
without end grew until the kernel killed it (Q7 below), so each has an end.
No route changes while one process ends and the next starts: "under churn"
means with these pauses. Each run under churn prints the number of
processes, the most memory one had used, and the longest time from the last
line written to one to the start of the next, which leaves out the start-up
of `ip` itself. A process that fails, or used more than 512 MiB, ends the
churn, and a measurement whose churn ended fails.

**A barrier round ends at an overflow,** as the monitor gives its barrier up
there (5.7, point 6), and is counted apart from a round with no answer
within 10 seconds. An overflow round is a failed round of Q7 whose cause is
known.

**A drained socket.** Its test lets the notify socket overflow under churn,
drains it, and looks whether the queue fills again with no further receive.
If the queue stands still for a second although the churn runs, the test
prints what a wait and a receive then return, and ends.

Times are from the awake clock; "max"
is the longest of all rounds. EXECUTED 2026-11-24 unless marked pending.

**Venues.**

- **Arm64 guest:** the podman Linux machine, kernel
  `7.1.4-200.fc44.aarch64`, in a container with `CAP_NET_ADMIN`. Q8's
  hour overlapped a software-emulated guest (the Q5 venue below) in a
  second container; Q7 and Q9 ran alone.
- **Kernel before 5.3:** Debian 10's generic arm64 cloud image, version
  `20240703-1797` (`debian-10-generic-arm64.tar.xz`, SHA-512
  `e3f7c27d539ea0a0c93dd6e9b6fd00e6967c48d5e43fc0b07236fc74ccf865fc2b6994877cad4666425ccb552cfb8472511ba91330aa729dd95528099fa10523`,
  from cloud.debian.org), kernel `4.19.0-27-arm64` (Debian `4.19.316-1`),
  booted under QEMU 10.0.13's software emulation (`virt`, Cortex-A72),
  running the static musl build of the tests. Under the Apple
  Hypervisor (`vfkit`), with the image's own boot loader and with the
  kernel booted directly, the guest showed no output and never wrote its
  disk, twice; that venue was not used.
- **Hosted Ubuntu runners (24.04 and 26.04, x86_64 and Arm64):** the
  only Linux rows of the supported matrix (ADR 0004, L37, point 1; L38
  has none), so Ubuntu 24.04's is the oldest supported kernel. The
  runs of November 2026 there, at `21e7723`, do not count: the measuring
  tests have changed since. Runs of the present tests, once the pull request
  is open, are to supply the evidence, by the workflow named above. The oldest candidate, RHEL 7.9's
  `3.10.0-1160` series (L39, point 3), is x86_64 only and was not
  measured: no x86_64 guest runs here.

**The privileged tests on Ubuntu 24.04.** EXECUTED 2026-12-24, one run
each, on x86-64 with the kernel `6.8.0-147-generic`, as root in a private
network namespace, at `6da4aa35`. No other kernel ran them in that round.
All six passed:

- `ironafs-os`, in `linux_rtnetlink::tests::kernel`:
  `each_change_of_link_address_route_and_rule_is_seen_on_the_notify_socket`,
  `a_nexthop_object_added_and_removed_is_seen_on_the_notify_socket`,
  `a_burst_the_socket_does_not_read_is_an_overflow` and
  `a_datagram_another_netlink_socket_sends_to_the_group_is_not_the_kernel_s`;
- `ironafs-net`, the monitor on a real kernel:
  `an_address_a_route_and_a_policy_rule_each_move_the_generation` and
  `an_overflow_moves_the_generation_then_a_snapshot_moves_it_again`.

They show that the bind with the nexthop bit succeeds there and that each
kind of change arrives. The same six passed again on that kernel at
`4a6c1798`, one run each, in a private network namespace. They are not the
measurements of Q7, Q8 or Q10, which are reported below. The six passed
once more at `68a4e32f`, one run each, with the monitor's code as it is now.

**Q5. The nexthop bit.** On `4.19.0-27-arm64`,
which has no nexthop objects (`ip nexthop add` fails), the notify
socket's bind with the nexthop bit succeeds, and the socket then
receives a link, an address, a route and a rule change, each seen; the
barrier's no-op is acknowledged. On `7.1.4-200.fc44.aarch64` the same,
with nexthop objects present. On Ubuntu 24.04 x86-64
(`6.8.0-147-generic`, EXECUTED 2026-12-24 at `4a6c1798` and again at
`68a4e32f`) the same: the bind succeeds, the link, address, route and rule changes are each seen,
the no-op is acknowledged and nexthop objects are present, which settles
Q5 there. Ubuntu 24.04 on Arm64, and 26.04: pending.

**Q7. The deadline durations.** On `6.8.0-147-generic` (x86-64, EXECUTED
2026-12-24 at `3badc252`, receive buffer 212,992 bytes), without churn, no
round of 1,000 failed and none overflowed:

| Churn | Round trip | Failed | p50 | p99 | Max |
|---|---|---|---|---|---|
| none | link dump | 0 | 3.58 ms | 5.30 ms | 5.80 ms |
| none | address dump | 0 | 1.18 ms | 1.55 ms | 1.90 ms |
| none | barrier | 0 | 0.54 ms | 0.71 ms | 0.83 ms |

Under churn, at `68a4e32f` (EXECUTED 2026-12-24, the same buffer), 1,000
rounds of each, in 12.7 seconds:

| Churn | Round trip | Failed | p50 | p99 | Max |
|---|---|---|---|---|---|
| routes | link dump | 0 | 4.08 ms | 10.30 ms | 21.89 ms |
| routes | address dump | 0 | 1.34 ms | 1.67 ms | 11.39 ms |
| routes | barrier | 288 | 0.58 ms | 0.75 ms | 0.84 ms (of 712) |

- **Every round trip that ended** is far under a tenth of its deadline,
  which is 1 second. The longest, 21.89 ms, is a link dump.
- **The 288 failed rounds are explained.** In each, a receive returned the
  overflow error, and the round ended there. The queue held 212,160 bytes
  of 212,992 when the barrier was sent in 280 of them, and at least 205,440
  in the other 8. No round failed without an overflow. Whether the kernel
  would still have acknowledged such a barrier is not known, and the
  monitor does not wait to see.
- **How often is the test's doing.** It leaves the queue unread until it is
  three quarters full, while routes change all the time. The monitor reads
  all the time. So 288 of 1,000 is no rate to expect of it.
- **What the monitor does** at such an overflow: it withholds the
  generation, tells every consumer, makes the notify socket again and takes
  a fresh snapshot (5.7, point 6). The barrier is abandoned at once, not at
  its deadline, and nothing is counted (section 7), so overflows alone never
  stop the source. While they go on, nothing is readable.
- **So Q7 is settled for this kernel:** both durations stand, by the
  question's own rule.
- **What this does not show.** It is one virtual machine, one kernel build
  and one run of each mode. It says nothing of Ubuntu 24.04 on Arm64 or of
  26.04, which the question asks for too; nor of a slower or busier host,
  another receive buffer, or churn of links and addresses. The longest of
  1,000 rounds is no bound. The test times the socket site, not the monitor.

An earlier run at `08e3656d`, 150 rounds of each, agrees: no dump failed
(at most 15.22 ms), 122 barriers were acknowledged (at most 2.41 ms) and 28
overflowed.

Two earlier runs under churn, at `3badc252` and at `29847bc0`, gave nothing:
the churn was then one `ip` process for the whole run, which grew to about
31.8 GB and was killed for lack of memory. The queue stood at 0 because no
route changed any more.

**A drained socket** (`6.8.0-147-generic`, x86-64, EXECUTED 2026-12-24 at
`29847bc0`, 60 seconds): in 3,488 rounds the socket overflowed 3,323 times,
with at least 212,160 bytes unread each time. After each of the 3,322
overflows that another round followed, the drained queue filled again with
no further receive. No socket fell silent. Again at `08e3656d`: 3,449
rounds, 3,261 overflows, 3,260 of 3,260 filled again, none silent. Other
kernels: pending.

At the caps' worst case (1,024 links
and 4,096 addresses, counted in each dump), 1,000 rounds of each, on
`7.1.4-200.fc44.aarch64`, which is not a supported kernel. The barrier's backlog: 24 address additions
and removals before each no-op, queuing 161,280 of the receive buffer's
212,992 bytes; under churn, the churn itself, left unread until it
queued three quarters of the buffer. A round with no answer within 10
seconds is a failed round.

| Churn | Round trip | Failed | p50 | p99 | Max |
|---|---|---|---|---|---|
| none | link dump | 0 | 1.03 ms | 1.22 ms | 1.59 ms |
| none | address dump | 0 | 0.41 ms | 0.49 ms | 0.81 ms |
| none | barrier | 0 | 0.21 ms | 0.25 ms | 0.38 ms |
| routes | link dump | 0 | 1.63 ms | 2.42 ms | 4.35 ms |
| routes | address dump | 0 | 0.51 ms | 0.69 ms | 0.89 ms |
| routes | barrier | 409 | 0.27 ms | 1.18 ms | 3.36 ms (of 591) |

- `DUMP_DEADLINE` (10 seconds) **stands** on this kernel: the longest
  round trip, 4.35 ms, is under a tenth of it, and no round failed.
- `BARRIER_DEADLINE` (10 seconds) stands without churn (0.38 ms, no
  failed round). Under route churn 409 rounds failed: in 412 rounds the
  socket overflowed, the churn adding notifications faster than the
  backlog was drained, and an overflow drops queued messages, the
  acknowledgement among them. That run counted overflows and failures per
  run, not per round, so that each failed round overflowed is a lead, not
  shown for this kernel. They stay recorded as that and are not run again:
  the kernel is not a supported one, so the question does not rest on it. An overflow is a loss to the monitor either way
  (5.5, point 1), so no longer deadline would let such a barrier publish.

**Q8. Error and hangup without a cause.** On `7.1.4-200.fc44.aarch64`,
an hour of route churn with an unread 8,000-change address burst each
minute (60): 979,291,405 waits reported the socket, 261,325 with
`POLLERR` and none with `POLLHUP`; 265,447 receives returned the
overflow error. Every `POLLERR` was explained by the error return of
the receive that followed: no unexplained flag. That run did not check
that its churn, one `ip` process, lasted the hour; the test now does. It is
not run again on this kernel: no rule rests on it. The code fails closed
whatever a kernel reports (5.8, point 7). The hour is pending on all
supported kernels (ADR 0004, L37), including Ubuntu 24.04 x86-64.

**Q9. A send that waits inside the kernel.** The same rounds as Q7, on
`7.1.4-200.fc44.aarch64`; each send's own duration, 1,000 of each:

| Churn | Send | p50 | p99 | Max |
|---|---|---|---|---|
| none | link dump request | 22 µs | 28 µs | 50 µs |
| none | address dump request | 36 µs | 45 µs | 130 µs |
| none | barrier | 5 µs | 11 µs | 20 µs |
| routes | link dump request | 28 µs | 52 µs | 99 µs |
| routes | address dump request | 47 µs | 69 µs | 210 µs |
| routes | barrier | 11 µs | 48 µs | 337 µs |

The longest send, 337 µs, is the evidence 5.8, point 3, names for this
kernel: no send waited for longer than that.

On `6.8.0-147-generic` (x86-64, EXECUTED 2026-12-24 at `3badc252`), 1,000 of
each without churn; under churn, at `68a4e32f`, 1,000 of each:

| Churn | Send | p50 | Max |
|---|---|---|---|
| none | link dump request | 71 µs | 252 µs |
| none | address dump request | 17 µs | 130 µs |
| none | barrier | 8 µs | 155 µs |
| routes | link dump request | 82 µs | 354 µs |
| routes | address dump request | 28 µs | 8.83 ms |
| routes | barrier | 6 µs | 14 µs |

The longest send of these is 8.83 ms, an address dump request; in the
earlier run at `08e3656d` it was 9.54 ms, one of 150 of the same request.
Whether they waited inside the kernel or the thread was not running is not
known. Both are far below a deadline or a horizon.

**Q10. What a notification carries.** On `6.8.0-147-generic` (x86-64,
EXECUTED 2026-12-24 at `3badc252`), each of the other process's four
changes succeeded and was seen:

| Change | Sequence carried | Port id carried |
|---|---|---|
| link | 0 | 0 |
| address, route, rule | the request's | the other process's |

So the chance match of 5.8, point 6, item 6, is real there. Among the 7
messages received, no control reply was one to the other process, which
settles the second point on that kernel: the port id need not be read. The
acknowledgement of the socket's own barrier carried its own port id. Other
kernels: pending.

## 14. Review

Not yet reviewed.
