<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Rx transport and the null security class

Status: draft (2026-12-25). Raised in issue #55. The first version was
written from documents only. The second version records the stage A
observations of run `P20261208T150938Z-c5e368826004`. This version adds
the second stage A campaign, run `P20261212T115248Z-485b3400dc54` (12.1,
SC1 to SC23), the runs of a lab prototype (12.1, SB1 to SB8), and the
third campaign, its repeat of recording 001 and the answer runs (12.1,
SR1 to SR5). ADR 0006's test 14, the sender-dependent cases and the
keepalive receipt remain due (Q1). Q1 says what the `ironafs-rx` crate may hold.

Kind: protocol. Class: S. Every reply, callback and abort the client
receives passes through this layer first, any host that can reach the
client's UDP port can send it packets, and no security class protects
its control packets ([README](README.md), "Review class per kind").

Sections keep their numbers once the specification is reviewed. Labels
follow [README](README.md), "Labelling claims". Source ids (X1, D1 and so
on) are in section 12. The draft X1 has no section numbers; it is cited
by its headings, in quotation marks.

**The Rx wire facts marked OBSERVED apply to the cases in 12.1.** They
cover the header layout, DATA and ACK fields and flags, call numbering,
plain ACK layout and exchanges, and the idle type-`0x0d` traffic. From
the second campaign they also cover a client's restarts, parallel
calls, the acknowledgements around packets that a client reports
missing, a silent server and one refused datagram. SR1 records three
abort values. SR2 to SR4 record what servers accepted from the
unshipped prototype and what happened when it left their calls unanswered.
The community draft
X1 is a lead under README, "Sources and provenance", rules 12 and 14.
The rest of the Rx wire facts stay UNVERIFIED. Nothing is coded from an
UNVERIFIED point ([README](README.md), "Labelling claims"). The
observations of 12.1 open the claims that section 13, Q1 lists, and no
others.

## 1. What this implements

[ADR 0020](../adr/0020-personal-read-only-mount.md) uses only an
in-process model transport. ADR 0015 still gates opens and hand-offs.

ADR 0004, overview, constraint 4 (a constraint of the whole ADR):

> **Untrusted input everywhere:** fileserver replies, callbacks, XDR,
> local IPC, configuration, requests from the operating system, and SMB
> messages before authentication. No panics, checked arithmetic and byte
> limits apply to all of it (coding standards rules 1 to 3).

ADR 0004, C3, point 1 (**Working**):

> Rx, XDR, the RPC codecs and the security classes are pure state
> machines: bytes, time and randomness in, actions out. They open no
> socket, read no clock and draw no random numbers.

ADR 0004, C4, point 1 (**Working**), the table rows, and point 3, the
driver row:

> | `ironafs-rx` | the Rx state machine, the security-class interface, the null class |
>
> | `ironafs-net` | the UDP driver and the `rx` thread |

ADR 0004, C4, point 4, the items that apply (**Working**):

> - no pure crate depends on a driver or on `ironafs-client`;
> […]
> - `ironafs-rx` knows nothing of AFS. Its workspace closure is limited
>   to `ironafs-xdr`, `ironafs-time`, `ironafs-crypto` and
>   `ironafs-budget`;

ADR 0004, C5, point 1 (**Working**), the part that applies:

> The cryptographic random source comes through the same interface. The
> production `Rng` (C3, point 3) is this source; the simulator seeds its
> own.

ADR 0004, C6, points 1 and 4 (**Firm**):

> 1. Each protocol component is written from a behaviour specification in
>    `docs/specs/` that names its sources, under ADR 0001. No
>    specification, no code.
>
> 4. A fact about the AFS protocols that this ADR could not tie to a public
>    source is an input to a specification, never something to code from.

ADR 0004, C19, point 1 (**Firm**):

> Bytes, status, lookups, routing and grants obtained without
> authentication (Rx's null class) are never used to answer a request
> made under a credential, and never enter the cache of a context that
> has one.

ADR 0004, C24, point 7 (**Firm**), the sentence that binds Rx:

> Before rxgk, a server earns callback trust (C32) only from its reply to
> a call the client made, matched by that call's random identity.

ADR 0004, C30, points 1 and 2 (**Working**):

> 1. The client uses one UDP socket per address family, on port 7001 by
>    convention `[DES-011]`, for outgoing calls and for the callback service.
> 2. One `rx` thread owns the sockets. It never takes a cache lock.

ADR 0004, C31 (**Working**), the table row and point that bind Rx:

> | More than the rate limit can process | the suspect epoch of the affected servers (of every server, if the source is unknown) advances **before** work is dropped or acknowledged; drops are counted |
>
> 2. **A break from a known server is never discarded.** Over that server's
>    rate limit, it marks the server's callbacks suspect instead.

ADR 0004, C32, point 1 (**Working**), the sentences that bind Rx:

> Callback trust is kept per server, address family and local endpoint
> generation. […] The reply is matched by the keepalive call's Rx
> identity (epoch, connection id and call number), which the client
> draws from `Rng` (C3) so that an off-path sender cannot guess it.

ADR 0004, C32, point 5 (**Working**):

> **Resume is checked when data is served,** not only on a notification
> from the operating system. Each serve compares the clocks of C37, and a
> jump marks every callback suspect before the answer is given.

ADR 0004, C39, point 3 (**Working**), the sentence that applies:

> Every queue is bounded in bytes.

ADR 0004, N5, point 2 (**Firm**), the part that applies:

> Everything else is a **hint**: DNS answers, rxnull replies, rxkad
> replies, Rx aborts, timeouts, […]

ADR 0004, N6, point 3 (**Firm**), the first sentence:

> Key exhaustion on a connection is its own outcome (N45).

ADR 0004, N7, point 5 (**Firm**), the invariant, for connections the
client opens; on incoming ones it is partly superseded by
[ADR 0015](../adr/0015-callback-admission.md), points 1 and 6:

> **no packet leaves on a connection the predicate does not permit.**

ADR 0004, N31, points 1 and 2 (**Firm**); point 2 partly superseded by
[ADR 0007](../adr/0007-fuse-sources-not-read.md), decision 3, for the
files its point 1 admits (registered operating-system interface headers,
and the manifests published with them), none of which this
specification uses:

> 1. A wire fact is taken only from an allowlisted specification passage or
>    an independently generated black-box fixture, recorded with its
>    edition, section or fixture provenance.
> 2. Never from implementation history, interface-definition files,
>    generated definitions, or live-cell captures holding credentials or
>    private data.

ADR 0004, N45 (**Working**), points 1 to 4:

> 1. Rekeying belongs to the Rx security-class interface, not to the crypto
>    provider. A class may ask for a new key or a reconnect on a live
>    connection.
> 2. **Key exhaustion is its own outcome**, distinct from a transport
>    failure. […]
> 3. A request not yet sent continues on the new key within its own
>    deadline.
> 4. A mutation already sent whose outcome is unknown follows the lost-reply
>    rule (C28). It is never resent transparently.

[ADR 0006](../adr/0006-rx-unprotected-packets.md), decision 1 (**Firm**),
the sentence before the points and the first sentence of each point,
which this specification keeps in full (section 5.9 carries every point
out; the ADR is the text that governs):

> The client treats every ABORT, BUSY and CHALLENGE it receives as
> unprotected, at every security class.
>
> 1. **A call-level ABORT or BUSY on an outgoing call** is considered only
>    if it matches that live call: the receiving local endpoint, the peer's
>    address and port as seen on that socket, the direction, the epoch,
>    the connection id, the channel and the channel's current call number.
> 2. **An ABORT with call number 0** is considered only if it matches a
>    connection's full connection-level tuple: […] A matching one is a
>    hint (N5, point 2) and is counted.
> 3. **A CHALLENGE** is answered only if all of these hold, and otherwise
>    no RESPONSE is sent: […]
> 4. **Anything that does not match** is dropped without a reply, in
>    bounded work and with no allocation per packet.
> 5. **A matching call-level ABORT ends that one call and nothing else.**
> 6. **It may lower trust, and only so,** and only for an ABORT on a
>    connection that meets point 9's condition; […]
> 7. **A matching BUSY** is accepted only while the outgoing call is waiting
>    to be accepted: no DATA or ACK packet of that call has been accepted
>    from the peer […]. It never fails the call.
> 8. **On an incoming callback call** (the client is the acceptor and the
>    remote side chose the identity), the lookup is exact: […]
> 9. **Precondition for points 5 and 6.** Point 5 ends a call only on a
>    connection whose wire identity is unpredictable: the client
>    initiated it, and its epoch and connection id were drawn whole from
>    the cryptographic random source (C5, point 1), never derived from a
>    clock, a counter or another identity, and checked against the live
>    and reserved identities the client holds […].

ADR 0006, decision 2 (**Working**), points 1 to 5, the first sentence of
each:

> 1. **Wire identity (beside C30).** Every connection the client initiates
>    draws its epoch and connection id (its wire identity, distinct from
>    C30, point 3's connection key) fresh from the production `Rng` of C5,
>    point 1 (the cryptographic random source).
> 2. **ICMP and socket errors (beside C30).** An ICMP error received on the
>    client's sockets, and an asynchronous error the operating system
>    reports on a UDP socket for one (on a send or a receive), is a hint
>    (N5, point 2).
> 3. **ABORT and BUSY on an incoming call (beside C31).** Decision 1, point
>    8, applied to C31's table: […]
> 4. **The keepalive's identity (with C32, point 1).** The keepalive
>    connection's epoch and connection id are drawn as point 1 says; […]
> 5. **ABORT as "an error" (changes C32, point 3).** An unprotected ABORT
>    is "an error" in C32, point 3, only as decision 1, point 6, allows: […]

ADR 0006, "Specification items for the Rx specification", items 1 to 10
(item 11 belongs to the lock service's specification). Section 9 names
the section that carries out each item.

ADR 0006 is accepted (2026-11-21) and lands with its pull request (#102).
Section 9 shows where each invariant is kept and which test fails if it is
broken.

## 2. Scope

1. **Covered:**
   - the packet header and the packet types (5.1), their caps (5.2) and
     their decoding (5.4) and encoding (5.5);
   - connections: the wire identity, the connection lookup, channels,
     call numbers and serials (5.6);
   - the call lifecycle on both sides, acknowledgements and the advertised
     window, retransmission, flow control, keepalive and timeout (5.7);
   - the security-class interface, including the rekey request and the
     "key exhausted" outcome, and the null class (5.8);
   - unprotected packets: ABORT, BUSY, CHALLENGE, and ICMP and socket
     errors, as ADR 0006 decides (5.9);
   - the server role that the callback service needs: admission, caps in
     bytes per peer and in total, the overload event and its
     confirmation, the pause and its generation, and what is sent to a
     source with no established connection (5.10);
   - the counters and events Rx hands its user (5.11);
   - the interface between the pure machine (`ironafs-rx`) and the
     driver (`ironafs-net`), as far as the ordering above needs it (5.12).
2. **Not covered, and where it is covered:**
   - opcodes, argument and result encoding, and the check that a reply
     holds exactly the bytes expected: the RPC specification (#65) and
     [xdr.md](xdr.md). Rx delivers one bounded message per direction,
     whole; it knows nothing of AFS (C4, point 4);
   - which abort codes mean what to an AFS caller: the RPC and service
     specifications (C46, point 3). Rx passes a received code through
     unchanged;
   - suspect epochs, callback trust, the serve-path comparison of the
     pause generation, and what the callback service does with a break:
     the callback service's specification (C31, C32; #66). Rx supplies the
     events, the identity it matched and the generation counter;
   - the connection key, N7's predicate, and retry and outcome rules for
     mutations: `ironafs-client`'s specifications (C28, C30, point 3, N7).
     Rx reports what was sent; it never retries a call by itself;
   - rxkad and rxgk: their own specifications, behind the interface of
     5.8;
   - jumbograms, the extended acknowledgement format on send, and the
     debugging and version interfaces: IronAFS does not send them (5.5,
     points 6 to 8). Receiving them is covered (5.4);
   - socket options, per-operating-system error reporting, and the
     address family settings of each socket: the driver's specification
     under ADR 0005 (section 13, Q6);
   - how a server lock renewal with an unknown outcome is settled: the
     lock service's specification (ADR 0006, specification item 11).

## 3. The design in short

1. Rx carries calls over UDP. The observed calls repeat their epoch
   and connection words `[X1 "Rx Connections": OBSERVED (12.1 SA2, SA3)]`.
   IronAFS matches connections as 5.6, point 6 specifies. X1 describes
   four channels per connection and one call at a time per channel
   `[X1 "Rx Connections": UNVERIFIED]`.
2. The captured DATA, ACK and type-`0x0d` forms start with a 28-byte
   header `[X1 "Packet Formats and Protocol Constants": OBSERVED (12.1 SA1)]`.
   IronAFS decodes the header as 5.1 specifies, with a hard cap on the
   datagram size, and drops anything it cannot place without a reply.
3. The client draws every connection's epoch and connection id it
   initiates from the cryptographic random source, so an off-path sender
   must guess up to 61 bits to touch a call `[ADR 0006 D2.1: Working]`.
4. Every packet that can change state must match a live connection, and
   for call-level packets a live call, on every identity field. A
   matching ABORT ends one call, and only on a connection whose identity
   is unpredictable; a call-0 ABORT is a hint; a BUSY only defers; a
   CHALLENGE draws at most a bounded RESPONSE `[ADR 0006 D1: Firm]`.
5. For a service that keeps callback state, Rx charges every state
   byte to the sending peer and to a total, sends no more than twice what an
   unverified source sent, and at a cap hands the overload to its user
   before anything is dropped; when its fixed allowance for held excess
   is full, the `rx` thread stops reading, after raising a pause
   generation that the serve path compares (5.10). The first anonymous
   read uses only the narrow rules in 5.7, point 14 and 5.10, point 11.
6. The machine is pure: datagrams, time and randomness in; datagrams to
   send, deliveries, outcomes and events out (C3, point 1). The driver
   owns the sockets and the pause generation, and checks each outgoing
   datagram's permit generation in the lock hold that sends it (5.12).
7. Rx never retries a call itself. Each failed call reports whether any
   of its request was sent, so its user can apply the lost-reply rule
   (C28, ADR 0006 D1.5).

## 4. Terms

- **Initiator, acceptor:** the side that created the connection, and the
  other side `[X1 "Rx Connections": UNVERIFIED]`. The client is the
  initiator of its outgoing calls and the acceptor of incoming callback
  calls.
- **Outgoing connection, incoming connection:** a connection the client
  initiated, and one a peer initiated to a service the client offers.
- **Wire identity:** a connection's epoch and connection id as sent in
  the header ([ADR 0006](../adr/0006-rx-unprotected-packets.md),
  "Terms"). **Connection id** always means the 30-bit field; the 2-bit
  **channel** is named separately.
- **Receiving local endpoint:** the socket a datagram arrived on, named by
  its address family and its **local endpoint generation**, a counter the
  driver raises whenever it binds that family's socket again (C32,
  point 1's key).
- **Peer endpoint:** the source address and port of a received datagram,
  after normalisation (5.4, point 3).
- **Connection tuple:** the receiving local endpoint, the peer endpoint,
  the direction, the epoch word and the connection id. The **common
  connection lookup** (5.6, point 6) finds a connection by it.
- **Call identity:** the connection tuple, the channel and the call
  number.
- **Live call:** a call whose state Rx holds and that has neither
  completed nor failed.
- **Eligible connection:** an outgoing connection whose wire identity was
  drawn and checked as 5.6, point 1, requires: ADR 0006 D1.9's condition.
  Every outgoing connection Rx opens is eligible; an incoming connection
  never is.
- **Verified peer:** for an incoming connection, a peer that has shown it
  receives at its claimed address, by answering the reachability test of
  5.10, point 7.
- **Charge:** the bytes counted against a cap for one piece of state
  (5.10, point 2).
- **Overload event:** the record of a datagram that could not be admitted
  within a cap, handed to the user, with an id the user confirms (5.10,
  point 4).
- **Pause generation:** a per-socket counter the driver raises before it
  stops reading the socket and again before it reads after a pause (5.10,
  point 6).
- **Permit generation:** a per-connection counter that the user raises as
  it fences or closes the connection (5.12, point 4).
- **Hint:** an input that may lower trust and is counted, never evidence
  (N5, point 2).

## 5. Specification

### 5.1 Layout

All multi-byte integers are read as unsigned and in network byte order
(most significant byte first) unless a point says otherwise
`[X1 "Packet Formats and Protocol Constants": UNVERIFIED]`. Network
byte order gives the observed unit increments in sequence and serial
`[X1 "Packet Formats and Protocol Constants": OBSERVED (12.1 SA1)]`.
The observed values leave signedness at the limits open. Offsets are
from the start of the UDP payload unless stated otherwise.

1. **The header** is 28 bytes, then the payload. This boundary is shown
   for the captured DATA, ACK and type-`0x0d` forms
   `[X1 "Packet Formats and Protocol Constants": OBSERVED (12.1 SA1)]`.
   The other forms remain `[X1 "Packet Formats and Protocol Constants": UNVERIFIED]`.

   | Offset | Width | Field | Meaning |
   |---|---|---|---|
   | 0 | 4 | epoch word | Stable within each observed DATA/ACK call `[X1 "Rx Connections": OBSERVED (12.1 SA2)]`. Bit 31 is set on those words in the first campaign `[SA2: OBSERVED (12.1 SA2)]`; Q4 has the later cases. A stock client used a new word in each of its three lifetimes in window 003 of the second campaign `[SC2: OBSERVED (12.1 SC2)]`. The ignore-source meaning of bit 31 and the choice of the lower 31 bits are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 4 | 4 | connection word | A second identity word in the observed calls `[X1 "Rx Connections": OBSERVED (12.1 SA3)]`. Its low two bits are clear in the first campaign's calls `[SA3: OBSERVED (12.1 SA3)]`. In a stock client's parallel calls in window 004 of the second campaign the low two bits take the values 0, 1 and 2, with one serial count per sender over the words that share their upper 30 bits and a separate call-number count for each low-bit value `[SC5: OBSERVED (12.1 SC5)]`. That fits X1's division and does not prove it: three channels, or a count added to a word that ends in 00, read the same. The division, the value 3 and a fileserver's use of values other than 0 are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 8 | 4 | call number | Distinguishes observed DATA/ACK calls on repeated identities `[X1 "Rx Connections": OBSERVED (12.1 SA4)]`. The general use of zero for connection-level packets is `[X1 "Rx Connections", "Packet Types": UNVERIFIED]`. |
   | 12 | 4 | sequence | Positions from 1 independently in each observed DATA direction and 0 on the observed ACKs `[X1 "Rx Connections": OBSERVED (12.1 SA6)]`. The type-`0x0d` probes during the 003 idle interval carry zero `[SA27: OBSERVED (12.1 SA27)]`. Sequences on other types are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 16 | 4 | serial | A sender's packet number across DATA, ACK and successive calls on an observed identity `[X1 "Rx Connections": OBSERVED (12.1 SA7)]`. Serials can be received out of numeric order `[SA7: OBSERVED (12.1 SA7, SC22)]`. In the captured resends, from one release, each resent DATA packet carries a new, higher serial `[X1 "Rx Connections": OBSERVED (12.1 SC15, SC17, SC18, SC19)]`. Peer allocation order in general and wrap are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 20 | 1 | type | Distinguishes observed DATA, ACK and type `0x0d` (point 2 and SA8). |
   | 21 | 1 | flags | The observed bits and their associations are in point 3. |
   | 22 | 1 | user status | service-specific, 0 unless a service defines it `[X1 "Rx Connections": UNVERIFIED]` |
   | 23 | 1 | security index | Zero on the known null-class traffic `[X1 "Rx Connections": OBSERVED (12.1 SA16)]`. Class selection and other class assignments are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 24 | 2 | security-specific | Some null-class ACKs carry nonzero bytes `[SA17, SC21: OBSERVED (12.1 SA17, SC21)]`. Class ownership is `[X1 "Rx Connections": UNVERIFIED]`. IronAFS sends zero for the null class and accepts any received value on that class (5.8, point 10) `[OWN]`. |
   | 26 | 2 | service id | A service-correlated slice in the observed calls `[X1 "Rx Connections": OBSERVED (12.1 SA18)]`. Service selection and caching are `[X1 "Rx Connections": UNVERIFIED]`. |

2. **Packet types** and IronAFS's handling. The observed DATA (type 1)
   and ACK (type 2) have distinct sequence and body patterns
   `[X1 "Packet Formats and Protocol Constants", "Packet Types": OBSERVED (12.1 SA8)]`.
   Their captured call numbers are nonzero
   `[X1 "Packet Types": OBSERVED (12.1 SA4)]`. Point 5 gives the
   labels for the ACK payload. The observed type-`0x0d` packets have
   one zero body byte `[SA8: OBSERVED (12.1 SA8)]`. The contexts in
   the table, including the call-only restriction for DATA and ACK,
   the proposed VERSION operation, the other type assignments and
   the general use of call number 0 as a connection context are
   `[X1 "Packet Formats and Protocol Constants", "Packet Types": UNVERIFIED]`.

   | Value | Type | Context | Payload | IronAFS receives | IronAFS sends |
   |---|---|---|---|---|---|
   | 1 | DATA | call | the call's bytes | 5.7 | yes |
   | 2 | ACK | call | point 5 | 5.7 | yes |
   | 3 | BUSY | call | none | 5.9, points 7 and 8 | as acceptor only (5.7, point 14) |
   | 4 | ABORT | call or connection | a 4-byte code | 5.9 | 5.7, point 15 |
   | 5 | ACKALL | call | none | 5.7, point 10 | never |
   | 6 | CHALLENGE | connection | class-specific | 5.9, point 3 | never (5.8, point 9) |
   | 7 | RESPONSE | connection | class-specific | dropped (5.9, point 4) | 5.9, point 3 |
   | 8 | DEBUG | either | not used | dropped | never |
   | 9 to 12 | parameter and unused types | connection | not used | dropped | never |
   | 13 | VERSION (X1's name) | UNVERIFIED | one zero byte in the observed packets | dropped (5.4, point 4) | never |
   | any other | none | none | none | dropped | never |

   `[OWN]` for the last two columns, with the reasons in 5.4 and 5.5.

3. **Flags.** The table gives X1's meanings. Except for the associations
   below, the meanings and type scoping are `[X1 "Packet Formats and
   Protocol Constants", "Rx Connections": UNVERIFIED]`.

   | Bit | Value | On DATA | On ACK | On other types |
   |---|---|---|---|---|
   | 0 | 0x01 | client-initiated | client-initiated | client-initiated |
   | 1 | 0x02 | request-ack | request-ack | none |
   | 2 | 0x04 | last-packet | none | none |
   | 3 | 0x08 | more-packets (advisory) | extended-SACK | none |
   | 4 | 0x10 | reserved | reserved | reserved |
   | 5 | 0x20 | jumbo-packet | slow-start-ok (advisory) | none |
   | 6, 7 | 0x40, 0x80 | none | none | none |

   Bit 0 marks the initiator on the observed DATA/ACK calls in either
   direction `[X1 "Rx Connections": OBSERVED (12.1 SA9)]`. IronAFS uses
   it as the packet's **direction** for lookup. Bit 1 is set on reply
   DATA of the first campaign's 002 that code-1 ACKs echo `[X1 "Rx
   Connections": OBSERVED (12.1 SA10)]`, on the captured ACK pings
   `[SA25: OBSERVED (12.1 SA25)]`, and on the resent DATA of the second
   campaign `[SC15, SC17, SC18, SC19: OBSERVED (12.1 SC15, SC17, SC18,
   SC19)]`. That it asks for an ACK is `[X1 "Rx Connections":
   UNVERIFIED]`. Bit 2 marks final DATA in the observed call directions
   `[X1 "Rx Connections": OBSERVED (12.1 SA11)]`. Bit 3 appears on some
   nonfinal DATA `[SA12: OBSERVED (12.1 SA12)]`. Bit 5 appears on every
   captured ACK `[SA13: OBSERVED (12.1 SA13)]`. The reserved or
   unassigned roles of bits 4, 6 and 7 remain UNVERIFIED (SA14). On the
   observed type-`0x0d` packets, bit 0 is clear and bit 2 is set `[SA8:
   OBSERVED (12.1 SA8)]`. Their meaning on that type is open.

4. **ABORT payload:** one 4-byte code, most significant octet first
   `[SR1: OBSERVED (12.1 SR1)]`. Read it as a signed 32-bit integer
   `[X1 "Packet Types": UNVERIFIED]`. Rx hands on the code unchanged
   (C46, point 3) `[OWN]`.

5. **ACK payload**, at offsets from the start of its body. The table
   names the fields as X1 does. Meanings beyond the observed associations
   below are `[X1 "Packet Formats and Protocol Constants", "Call
   Layer": UNVERIFIED]`.

   | Offset | Width | Field |
   |---|---|---|
   | 0 | 2 | buffer space |
   | 2 | 2 | maximum skew |
   | 4 | 4 | first packet |
   | 8 | 4 | previous packet |
   | 12 | 4 | serial (an echoed header serial, or 0) |
   | 16 | 1 | reason |
   | 17 | 1 | ack count, N |
   | 18 | N | selective acknowledgement table (SACK), one octet per packet |
   | `18 + N` | 3 | Plain ACK has three reserved octets. With the extended-SACK flag, the octets are the candidate 256th SACK octet, the trailer count and the extra-SACK count, in that order `[X1 "Packet Formats and Protocol Constants": UNVERIFIED]`. |
   | `21 + N` | 4 per word | Maximum packet size, recommended packet size, receive window and packets per jumbogram, in that order. Decode word presence under 5.4, point 12 `[OWN]`. |

   In the captured ACKs, byte 17 gives N, with N entries followed by
   three zero octets and four big-endian words at 21 + N `[X1 "Packet
   Formats and Protocol Constants", "Call Layer": OBSERVED (12.1 SA23,
   SA24)]`. In the first campaign's 002, bytes 0–3 are zero `[SA19:
   OBSERVED (12.1 SA19)]`. Where N is positive, the word at 4 starts the
   reported run in the observed read ACKs, and in the first campaign's
   read, which lost no packet, the word at 8 is its last sequence `[X1
   "Call Layer": OBSERVED (12.1 SA20)]`. In window 004 of the second
   campaign the word at 8 is not always a bound of the run (SC12). Each
   entry in the first campaign's 002 is `01` `[X1 "Call Layer": OBSERVED
   (12.1 SA20)]`. In window 004 of the second campaign a stock client's
   ACKs also hold `00` entries `[SC11: OBSERVED (12.1 SC11)]`. The
   serial at offset 12 echoes a packet in the code-1, code-7 and code-9
   cases and is zero in the code-6 and code-8 cases in the first
   campaign's 002 `[X1 "Call Layer": OBSERVED (12.1 SA21)]`. It also
   echoes a DATA packet in the code-2 and code-3 cases `[SC13, SC14:
   OBSERVED (12.1 SC13, SC14)]`. On the code-1, code-3 and code-9 ACKs
   of the two stock campaigns that echo a DATA serial, the word at
   offset 8 holds that DATA's sequence, which need not be the highest
   sequence held `[SC12: OBSERVED (12.1 SC12)]`. The four trailer
   meanings and the buffer-space and skew meanings remain UNVERIFIED.

   The trailer start can be unaligned
   `[X1 "Call Layer": OBSERVED (12.1 SA23)]`. X1 says a short payload
   can omit some or all of the words `[X1 "Call Layer": UNVERIFIED]`.
   X1 describes extra SACK tables after the extended trailers
   `[X1 "Packet Formats and Protocol Constants": UNVERIFIED]`. IronAFS
   ignores the bytes after the declared trailer words under 5.4,
   point 12 `[OWN]`.

   Reason codes 1, 6 and 7 have exchanges in the first campaign that fit
   X1's names requested, ping and ping response `[X1 "Packet Formats and
   Protocol Constants": OBSERVED (12.1 SA22, SA25)]`. Codes 8 and 9
   distinguish ACK patterns in its read `[SA22: OBSERVED (12.1 SA22)]`.
   SC7 to SC9, SC13 and SC14 say what the ACKs of codes 1, 2, 3, 8 and 9
   echo; SC8 and SC9 also compare codes 9 and 8 with the client's
   previous ACK (Q15 says how). None of it shows what a code means or
   what triggers it (Q15). X1's names for 8 and 9 (delay and idle) and
   the assignments of 2 (duplicate), 3 (out of sequence), 4 (exceeds
   window) and 5 (no space) are `[X1 "Packet Formats and Protocol
   Constants": UNVERIFIED]`. No ACK of code 4 or code 5 is recorded in
   12.1.

   The meaning of SACK octet i (0 ≤ i < N, and i < 256): its least
   significant bit is 1 if the packet with sequence first packet + i was
   received, 0 if not `[X1 "Call Layer": UNVERIFIED]`. The octets are
   `01` in the ACKs of the first campaign's read, and `01` or `00` in a
   stock client's ACKs in window 004 of the second `[SA20, SC11:
   OBSERVED (12.1 SA20, SC11)]`. With the extended-SACK flag, the other
   bits of the octet describe packets 256 and more beyond `[X1 "Packet
   Formats and Protocol Constants": UNVERIFIED]`; IronAFS never needs
   them (5.7, point 6).

6. **Defaults for absent trailers** `[X1 "Call Layer": UNVERIFIED]`:
   maximum and recommended packet size 1444 bytes (claim record row
   `[ADR-006]` reads the same); receive window 16 packets (claim record
   row `[DES-056]` reads the same); packets per jumbogram 1.

7. **The null class's packets** have no class header or trailer: the
   payload is the call's bytes as they are (5.8, point 10) `[OWN]`, since
   X1 does not specify security classes `[X1 "Introduction":
   UNVERIFIED]` (claim record row `[DRV-084]`).

### 5.2 Caps

Every limit is in bytes or derived from a byte limit, and is checked
before the state it guards is created or grown (coding standards rule 3;
C39, point 3). Each is IronAFS's own `[OWN]`, with its reason; a value
here changes by a pull request of class S.

| Name | Value | Applies to | Why |
|---|---|---|---|
| `rx.packet_max` | 1444 bytes | a received datagram, header included; larger is dropped | the size IronAFS advertises in a full ACK (5.5, point 4) and the candidate peer default (5.1, point 6, UNVERIFIED) |
| `rx.payload_max` | 1416 bytes | a DATA payload sent or accepted, before a class's overhead | `rx.packet_max` less the header |
| `rx.recv_window` | 32 packets | the sequences one call accepts: `E`, the first missing one, and the 31 after it (section 6, point 1). So at most 31 packets are held beyond a gap; the message's own cap bounds what is held in all | twice X1's historical default of 16 for read throughput; below 255 so the plain SACK covers it (5.7, point 6) |
| `rx.send_window_max` | 255 packets | packets of one call in flight | the largest span a plain SACK table describes (5.1, point 5) |
| `rx.call.reply_max`, `rx.call.request_max` | set per call by the user, at most `rx.call.bytes_ceiling` | bytes one call receives, and sends | the user knows the message it expects (C39, point 3) |
| `rx.call.bytes_ceiling` | 2³¹ − 1 bytes | the largest per-call value the user may set | keeps every per-call byte count in signed 32-bit range, whatever the peer |
| `rx.in.request_ceiling` | 65 536 bytes | the largest request a registered service may accept on an incoming call | callback requests are small; the service sets its own value at most this |
| `rx.in.reply_ceiling` | 65 536 bytes | the largest reply a registered service may send on an incoming call | callback replies are small; the service sets its own value at most this, so one incoming call never holds more than a bounded reply (5.10, point 2) |
| `rx.in.reply_deadline` | 60 s | the time an incoming call is kept after its request is complete, until every reply packet is acknowledged | a genuine initiator acknowledges within a few retransmission timeouts (`rx.rto_max` is 10 s); a peer that withholds its ACKs cannot hold reply state longer (5.7, point 14) |
| `rx.in.conn_charge` | 512 bytes | the charge for one incoming connection's record | an upper bound on the record's size; a test asserts the record fits (10.5, A22) |
| `rx.in.call_charge` | 512 bytes | the charge for one incoming call's record, besides its buffered bytes | as above |
| `rx.in.peer_bytes` | 262 144 bytes | all charges for one peer address | at least one call at both ceilings with its records (65 536 + 65 536 + 512 + 512 = 132 096 bytes), with room for several concurrent small breaks from one server; far below the total |
| `rx.in.total_bytes` | 8 388 608 bytes | all charges of the acceptor role, the held allowance included; every charge other than a held datagram's must fit `rx.in.total_bytes` less `rx.in.held_bytes` (5.10, point 2) | bounds the whole callback service's memory in Rx, and keeps the held allowance free inside it |
| `rx.in.held_bytes` | 524 288 bytes | datagrams held until their overload event is confirmed, counted inside `rx.in.total_bytes` | 5.10, point 5 |
| `rx.in.overloads_max` | 64 events | unconfirmed overload events at once | a fixed table; beyond it, one "unknown source" event (5.10, point 4) |
| `rx.in.conns_per_peer_max` | 16 connections | incoming connections from one peer address | stops one source fragmenting its charge into many small records |
| `rx.in.request_deadline` | 30 s | the time an incomplete incoming request is kept (ADR 0006, item 9) | 5.10, point 9 |
| `rx.in.conn_idle` | 60 s | an incoming connection with no live call is retired after this | frees acceptor state |
| `rx.unverified_factor` | 2 | bytes sent to an unverified peer, as a multiple of bytes received from it, with the single first-read exception in 5.10, point 11 | 5.10, points 7 and 11 |
| `rx.drop_table_entries` | 256 sources | the per-source drop counter table (ADR 0006, item 7) | a fixed table; an aggregate counter beyond it |
| `rx.unmatched_rate` | 100 packets per second per source | unmatched packets from one source counted as ordinary drops; beyond it they are counted as `over_rate` (ADR 0006, item 7) | separates a flood from stray traffic in diagnostics without extra work per packet |
| `rx.drop_report_interval` | 60 s | how often the drop counts are handed to the user | one event per interval, never one per packet |
| `rx.drop_report_bytes_max` | 98 304 bytes | One `DropCounts` event, including backing storage and queue bookkeeping, within `rx.event_queue_bytes` | Fits all 256 source rows and one aggregate with fixed-width counts and leaves room for layout overhead. `[OWN]` |
| `rx.icmp_table_entries` | 64 peers | the per-peer ICMP and socket-error counter table (5.9, point 9) | a fixed table; an aggregate counter beyond it |
| `rx.event_queue_bytes` | 262 144 bytes | events waiting for the user, beyond the reserved slots (5.11, "The event queue") | a fixed bound however fast a peer can make events; an event that does not fit is counted, never queued |
| `rx.icmp_hint_interval` | 1 s | the least time between two `IcmpHint` events for one peer, or for the aggregate | a hint stays prompt, while an error stream costs at most one event per peer per second |
| `rx.read_batch` | 64 datagrams | datagrams the driver reads before it runs timers and sends | unmatched traffic cannot starve live calls of the thread (5.9, point 4) |
| `rx.identity_bound` | 4096 pairs | live outgoing connections plus reserved retired identities (ADR 0006, item 8) | 5.6, point 1 |
| `rx.identity_redraws` | 8 draws | draws per new outgoing connection before it fails | a collision of a 61-bit draw is negligible; eight absorbs a broken `Rng` quickly and fails closed |
| `rx.call.deadline_max` | 1800 s | the longest call deadline the user may set | bounds R (5.6, point 2) |
| `rx.peer_linger` | 120 s | the longest a peer is assumed to keep sending after a call ends on IronAFS's side | UNVERIFIED for real peers (section 13, Q3); sets R |
| `rx.identity_margin` | 60 s | margin for network delay in R | ADR 0006, item 8 |
| `rx.idle_timeout` | 60 s by default; the user may set 10 s to 600 s per call | T, the silence allowed under 5.7, point 12 | X1 leaves T to the upper layer |
| `rx.rto_initial`, `rx.rto_max` | 1 s, 10 s | the retransmission timeout before a sample, and its ceiling | 5.7, point 11 |
| `rx.ack_delay` | 100 ms | the delay before a timer ACK for received DATA | 5.7, point 16, rule 3 (outgoing calls); 5.7, point 9 |
| `rx.busy_backoff` | 250 ms, doubling, at most 4 s | the wait after a BUSY | ADR 0006, item 3 |
| `rx.busy_defer_max` | the smaller of 10 s and half the time left to the call's deadline when the call started | cumulative deferral per call | ADR 0006, item 3: the call keeps at least half its time for normal retransmissions |
| `rx.response_interval` | 500 ms | the least time between two RESPONSEs on one connection | ADR 0006, item 6 |
| `rx.responses_per_handshake` | 4 | RESPONSEs before an exchange completes on the connection | ADR 0006, item 6 |
| `rx.ping_reply_interval` | 250 ms | the least time between two PING-RESPONSEs on one connection | a forged PING stream costs bounded replies |
| `rx.verify_pings_max` | 3 | reachability PINGs per unverified incoming connection | 5.10, point 7 |

Derived values:

- **R**, the identity reservation window, is `rx.call.deadline_max` +
  `rx.peer_linger` + `rx.identity_margin` = 1980 s (ADR 0006, item 8),
  on the boot clock (5.6, point 2).
- An outgoing call holds at most `rx.call.reply_max` bytes of payload, in
  order and beyond a gap together (5.7, point 16, rule 4). Incoming
  charges follow 5.10, point 11 for first reads or points 2 and 3 for
  the wider acceptor.
- The incoming connections Rx can hold are at most (`rx.in.total_bytes`
  − `rx.in.held_bytes`) ÷ `rx.in.conn_charge` = 15 360.
- The event queue holds at most `rx.event_queue_bytes` plus its reserved
  slots, each one fixed-size event that merging never grows: one per
  pending overload event (at most `rx.in.overloads_max` + 1), one per
  address family for its pause state, one for the overflow summary, and
  for each outgoing connection live or reserved, one for an `AbortHint`
  and one for an `AbortReceived` (at most 2 × `rx.identity_bound`)
  (5.11, "The event queue").

### 5.3 Versions

Not applicable: Rx has no version field that IronAFS reads or writes,
and this specification describes a peer's format, which IronAFS cannot
freeze ([README](README.md), "Formats IronAFS does not control"). What
IronAFS sends and accepts is recorded per field in 5.4 and 5.5.

### 5.4 Decoding

Run the applicable checks in the order below on each received datagram.
An ordinary refusal drops the datagram, counts the first applicable
reason once (5.11), sends nothing, and changes no other state `[OWN]`.
An unplaceable packet costs only bounded counting (ADR 0006 D1.4:
Firm). The explicit feedback, rekey and overload outcomes follow 5.7,
5.8 and 5.10 respectively.

1. **Size.** A datagram longer than `rx.packet_max` is dropped
   (`too_long`). The driver reads into a buffer of `rx.packet_max` + 1
   bytes, so an over-long datagram is seen as too long, never as a
   silently truncated one (5.12, point 2). A datagram shorter than 28
   bytes is dropped (`too_short`).
2. **Header fields** are read at the offsets of 5.1, point 1. No field
   is rejected for its value at this step. The header boundary for
   DATA, ACK and type `0x0d` is
   `[X1 "Packet Formats and Protocol Constants": OBSERVED (12.1 SA1)]`.
3. **Peer normalisation** (ADR 0006, item 1). The peer endpoint is the
   source address and port the driver reports, with these rules `[OWN]`:
   - an IPv4 source on the IPv4 socket is used as it is;
   - an IPv6 source on the IPv6 socket is used as it is, including an
     address in a NAT64 prefix: the client reaches a fileserver through
     NAT64 at that synthesised address (C34, point 5), so replies come
     from it;
   - an IPv4-mapped IPv6 source (`::ffff:0:0/96`: 80 zero bits, 16 one
     bits, then the IPv4 address `[X2 §2.5.5.2: CONFIRMED]`) is dropped
     (`mapped_source`): the IPv6 socket is set to carry IPv6 only (5.12,
     point 1), so such a source can only be forged or misrouted;
   - source port 0 is dropped (`bad_source`).
   Matching compares normalised endpoints and the receiving local
   endpoint exactly; there is no other conversion.
4. **Type.** A type outside 1 to 13 is dropped (`unknown_type`). Types
   8 to 13 are dropped (`unused_type`) `[OWN]`. This includes the
   29-byte type-`0x0d` probes in the 003 idle interval
   `[SA27: OBSERVED (12.1 SA27)]`.
   In either role the drop is before connection lookup and body
   parsing. It costs only bounded counting and sends no reply.
   X1 says an unrecognised type draws a protocol-error abort and that
   a peer may answer VERSION `[X1 "Packet Formats and Protocol
   Constants", "Packet Types": UNVERIFIED]`. IronAFS avoids reflection
   (section 8) and gives no data to remote debugging (ADR 0004, C31,
   point 4) `[OWN]`.
5. **Context.** DATA, ACK, BUSY and ACKALL with call number 0, and
   CHALLENGE and RESPONSE with a call number other than 0, are dropped
   (`bad_context`) `[X1 "Packet Types": UNVERIFIED]`. ABORT is valid in
   both. The captured DATA and ACKs have nonzero call numbers
   `[X1 "Packet Types": OBSERVED (12.1 SA4)]`. Peer handling of zero
   in the call-number field remains open.
6. **Jumbo.** A DATA packet with the jumbo-packet flag set is dropped
   (`jumbo`) `[OWN]`: IronAFS advertises one packet per jumbogram in
   full ACKs (5.5, point 4), so X1 predicts a peer sends none
   `[X1 "Jumbograms": UNVERIFIED]`, and a decoder for them would be code
   with no use. Bit 5 is clear in the observed DATA
   `[SA13: OBSERVED (12.1 SA13)]`. Its jumbo meaning remains UNVERIFIED.
7. **Lookup.** The common connection lookup (5.6, point 6) runs with the
   receiving local endpoint, the peer endpoint, the direction (the
   received packet's client-initiated flag), the epoch word and the
   connection id. For nonzero call numbers use the call lookup (5.6,
   point 7). On outgoing connections drop a miss here (5.9, point 4).
   Call 0 skips the call lookup (5.9, points 2 and 3).
   Lookups and eligibility checks change no state.
   - For DATA, use point 15 for placement, validation and dispatch.
   - For other types on a found connection, dispatch after the
     applicable checks: 5.7 for ACK and ACKALL, and 5.9 for ABORT, BUSY,
     CHALLENGE and RESPONSE.
   - Other types without a connection match are dropped (`unmatched`)
     and counted per source (5.9, point 4).
8. **Service id and security index** on a found connection are compared
   with the connection’s own, and the connection’s own values are used.
   A mismatch alone is diagnostic under ADR 0006 D1.1 and its decided
   question 2. For DATA, remember any mismatch for the diagnostic at the
   outcome in point 15. For ACK and ACKALL, remember each mismatch
   locally during lookup. For ACK, count it only after a live-call
   match, a successful body check under point 12 and acceptance under
   5.7, point 6 `[OWN]`. For ACKALL, count it only after acceptance
   under 5.7, point 10. Count each remembered difference under
   `service_mismatch` or `security_index_mismatch` as applicable and
   report it under 5.11’s `Diagnostic` rule. On refusal, discard the
   remembered differences. For an ACK, an unmatched call or a refusal by
   either check contributes only its drop count. For other packet types,
   remember each mismatch too, and count it only when the type's rule in
   5.9 acts on the packet; a refusal discards it.
   The service-correlated slice and the null-class index are
   `[X1 "Rx Connections": OBSERVED (12.1 SA16, SA18)]`.
   X1 says peers cache a connection's service and ignore later values
   `[X1 "Rx Connections": UNVERIFIED]`. The null class ignores bytes
   24–25 (5.8, point 10).
9. **Sequence on a non-DATA packet** is ignored `[OWN]`. It is zero on
   the captured ACKs and on the type-`0x0d` probes between the 003
   idle markers
   `[X1 "Rx Connections": OBSERVED (12.1 SA6, SA27)]`. The zero on other
   non-DATA types stays `[X1 "Rx Connections": UNVERIFIED]`. Nothing
   IronAFS does depends on the field on non-DATA packets.
10. **Serial** is never an acceptance condition (ADR 0006, item 2).
    Same-call ACKs were captured with serials 29 then 28
    `[SA7: OBSERVED (12.1 SA7, SC22)]`. There is no drop for a gap or decrease
    in header serials, and DATA order comes from sequence. The header
    serial is read to echo in an ACK (5.7, points 9, 12 and 16). The
    separate ACK body serial can match a packet IronAFS sent (5.7,
    point 11, and 5.10, point 7).
11. **Flags** not defined for the type, and the reserved bit 0x10, are
    ignored `[OWN]` outside the first-read DATA filter (5.7, point 14).
    X1 defines no rejection for them, and their values
    change nothing IronAFS does. User status is ignored on receipt
    `[OWN]`: no IronAFS service defines it (section 13, Q8). Byte 22
    stays zero in the observed packets `[SA15: OBSERVED (12.1 SA15)]`.
12. **ACK payload.** If the connection matches under point 7 but the
    live-call lookup under 5.6, point 7 fails, drop on the existing
    unmatched path without decoding the body. Use `unmatched` or
    `over_rate` as specified in 5.9, point 4. After a live-call match,
    use body offsets from 5.1, point 5 and checked lengths from
    section 6, point 3. Apply these rules in order `[OWN]`.

    1. Require at least 18 body bytes before reading any body field.
       Read the unsigned count `N` from byte 17. The octet bounds `N` to
       `0..=255`. Require `body_len ≥ table_end`, where
       `table_end = 18 + N`. Either shortage drops `ack_short`. The base
       table is `[18, table_end)` and contains exactly `N` octets in
       both forms. SA20 and SA23 show the base run and its count in the
       captured plain ACKs `[SA20, SA23: OBSERVED (12.1 SA20, SA23)]`.
    2. Set `trailer_start = table_end + 3`. With ACK flag `0x08` clear,
       the three reserved octets have no value check. If
       `body_len < trailer_start`, every trailer is absent. Otherwise
       read the first `min(4, floor((body_len − trailer_start) / 4))`
       words beginning at `trailer_start`. A partial word is absent.
       Ignore any bytes beyond the complete words read. This permits the
       short plain PING and partial plain advertisements `[OWN]`.
    3. With ACK flag `0x08` set, require `body_len ≥ trailer_start`
       before reading the count. A missing octet in that three-octet
       area drops `ack_short`, including when the count byte itself is
       present. Read `C` as an unsigned octet at `table_end + 1`. If
       `C > 4`, drop `ack_trailer_count`. Then require
       `4 × C ≤ body_len − trailer_start`. Failure drops `ack_short`,
       even if some declared words are complete. Read exactly `C`
       consecutive big-endian 32-bit words starting at `trailer_start`.
       `C = 0` declares no trailers. Ignore every byte from
       `trailer_start + 4 × C` to the end of the body. The candidate
       256th SACK octet and extra-SACK count have no value check and
       supply no selective reports. Extra tables are optional to IronAFS
       and their contents are ignored. These bounds give the declared
       prefix one interpretation and limit decoding to the words and
       reports IronAFS uses `[OWN]`.
    4. After the layout checks, first-read incoming calls use 5.7,
       point 14. Other calls pass the decoded ACK to 5.7, point 6.
       Only the least significant bits of the `N` base octets
       supply selective reports. On acceptance, pass the complete,
       present words to 5.7, point 7. Buffer space, maximum skew and
       previous packet have no acceptance check here. Work on the
       received buffer without allocation under point 16. The datagram
       cap includes all ignored bytes.

    The first failure wins. Points 1–7 and the live-call lookup take
    precedence over body checks. Within the body, check the fixed body,
    base table, extended three-octet area, count bound and declared word
    length in that order. An out-of-bound count with a complete
    three-octet area takes `ack_trailer_count` even when its declared
    words would also be short. A layout refusal precedes `ack_invalid`
    and `ack_backwards` in 5.7, point 6. A refusal here or at that range
    check counts only the selected drop reason and leaves all other
    state unchanged.
13. **ABORT payload** of any length other than 4 is dropped
    (`abort_length`) `[OWN]`: a strict rule drops at worst a genuine
    abort, which then costs a timeout (ADR 0006, "Consequences");
    capture evidence may relax it (section 11). SR1 records abort values.
    SR4 records a four-octet body on call 1 (Q22).
14. **BUSY and ACKALL payloads** must be empty; otherwise dropped
    (`busy_length`, `ackall_length`) `[OWN]`, since X1 gives neither
    type a payload `[X1 "Packet Types": UNVERIFIED]`, for the reason of
    point 13. The captures have no BUSY or ACKALL examples
    `[SA8: OBSERVED (12.1 SA8)]`. Their lengths and contexts remain
    UNVERIFIED.
15. **DATA placement, validation and dispatch** `[OWN]`.
    - An exact live-call match uses its connection's stored service id
      and security class. Refuse sequence 0 (`bad_sequence`) before
      opening DATA. For another sequence on that call, continue to
      the payload check with the stored class. The received service id
      and index cannot change that selection on an existing connection.
    - Without a live-call match, apply the incoming call-number checks
      when the connection lookup finds an incoming connection, or
      when it finds nothing and the packet is client-initiated DATA
      at sequence 1. Point 5 already refused call number 0. Count
      `stale_call` for a number above 2³¹ − 1 or at or below the
      remembered number on the channel if it has one (5.6, point 3).
      On the first-read path only a socket attempt remembers a number
      (5.10, point 11). Other unmatched DATA reaches start selection
      only with sequence 1, the client-initiated flag, and either no
      connection or an incoming connection able to take new calls.
      A connection retiring under 5.8, point 7 takes no new call.
      Without an eligible path, count `unmatched` (5.9, point 4).
      Use 5.7, point 14 to select the BUSY or admission path on an
      existing incoming connection.
    - For a proposed new connection, check registration of the
      received service id (`no_service`), then acceptance of the
      received index (`bad_security_index`). Use the registered class
      for validation. For a proposed start on an existing incoming
      connection, including a BUSY candidate, check registration and
      index acceptance against its stored values and use its bound
      class. These checks use 5.10, point 1 and need no new connection,
      channel reservation or charge.
    - Open DATA as 5.8, point 5 specifies. The null class uses the
      received payload in place and ignores bytes 24–25. After a
      successful open, check the length against `rx.payload_max`
      (`data_too_long`), then require the last-packet flag if the
      resulting payload is empty (`empty_data`). The null-class length
      bound follows from point 1. An empty non-final packet would
      spend a window slot without carrying any bytes. The header-only
      DATA replies in the captures have the last-packet flag
      `[X1 "Rx Connections": OBSERVED (12.1 SA11)]`.
    - After validation, continue with the call's receive rules in 5.7
      or with admission or BUSY under 5.10, point 3 and 5.7, point 14.
      Emit the remembered mismatch diagnostics only when the packet
      enters receive state or is classified as valid BUSY, duplicate
      or exceeds-window feedback, even if the response is skipped
      under 5.10, point 7. Every other DATA outcome leaves the
      diagnostics unchanged, including `bad_sequence`, `after_last`,
      rekey and overload.
16. **No allocation per dropped packet.** Every check of points 1 to
    14, and point 15 under the null class, runs on the received buffer
    without allocating; the buffer is reused (ADR 0006 D1.4: Firm).
    A non-null class's open runs at the eligibility and workspace
    bounds of 5.8, point 5. Before DATA validation succeeds, no call or
    connection state, charge, deadline, peer-heard time, receive
    credit or send queue changes. A validation failure sends nothing
    and creates no event beyond bounded drop reporting. The distinct
    rekey outcome is in 5.8, point 6. A validated datagram refused
    solely at a cap follows 5.10, points 4 to 6.

### 5.5 Encoding

1. **Header.** IronAFS sends the whole epoch word of the connection.
   On outgoing connections it sets bit 31 clear
   `[ADR 0006 D1.1: Firm]`. On incoming connections it preserves the
   initiator's word (5.6, point 5) `[OWN]`. IronAFS sets sequence to
   0 on non-DATA packets because its receiver ignores the field
   (5.4, point 9) `[OWN]`. The captured ACKs carry zero
   `[X1 "Rx Connections": OBSERVED (12.1 SA6)]`. X1's general rule remains
   `[X1 "Rx Connections": UNVERIFIED]`. User status is 0 because no
   IronAFS service defines it (Q8) `[OWN]`. The security-specific
   field is set as the class specifies, 0 for the null class (5.8,
   point 10) `[OWN]`. The reserved flag bit 0x10 and bits 0x40 and
   0x80 are clear `[OWN]`.
2. **Direction.** IronAFS sets client-initiated on sends on its outgoing
   connections and clears it on sends on incoming ones. This is the
   direction bit in the observed DATA and ACK
   `[X1 "Rx Connections": OBSERVED (12.1 SA9)]`. The other types remain
   `[X1 "Rx Connections": UNVERIFIED]`.
3. **Serial.** 5.6, point 4.
4. **ACK.** IronAFS sends the plain format only (no extended-SACK flag)
   `[OWN]`: its receive window is at most 255 packets, so the plain table
   describes every packet it can hold. Buffer space and maximum skew are
   0 `[OWN]` (5.4, point 12). Bytes 0–3 are zero in the read ACKs
   `[SA19: OBSERVED (12.1 SA19)]`. Previous packet is the highest
   sequence accepted and held `[X1 "Call Layer": UNVERIFIED]`; for an
   outgoing call 5.7, point 16, rule 1 gives it for each reason. First
   packet is `E` from section 6 after the contiguous run has been
   drained. For Q1, row 6, `N = 0` even when DATA is held beyond `E`.
   For other ACKs, `N = 0` when no DATA is held above `E`. Otherwise,
   with `H` the highest held sequence, `N = u64(H) − u64(E) + 1`, at most
   `rx.recv_window`. This spans all held DATA, including any gaps. The
   entry at offset 0 is clear in a table generated from this receive
   state because `E` is the first missing sequence. The short
   reachability PING below uses the same first-packet rule and always
   sends `N = 0` `[OWN]`. The three reserved octets are 0. All four
   trailers are sent: maximum and recommended packet size 1444
   (`rx.packet_max`), receive window `rx.recv_window`, packets per
   jumbogram 1. The slow-start-ok flag is set `[OWN]`. These are the
   trailer words and flags used in the completed prototype calls
   `[SR3: OBSERVED (12.1 SR3)]`. The request-ack flag is set only on a
   PING `[X1 "Call Layer": UNVERIFIED]`. Q1 limits which ACKs may be sent
   for the first read. Size: 28 + 18 + N + 3 + 16
   bytes, at most 97. **The one exception** is the reachability PING of
   5.10, point 7: N = 0, and neither the reserved octets nor the trailers
   are sent, so it is 28 + 18 = 46 bytes `[OWN]`. It fits the unverified
   budget of any received datagram. Peer acceptance of this short form
   remains `[X1 "Call Layer": UNVERIFIED]` (5.1, point 5 and Q7).
5. **ABORT.** 4 bytes of payload, the code as a signed 32-bit integer.
6. **No jumbograms**, and never the jumbo-packet or more-packets flag
   `[OWN]`: retransmitted packets may not carry more-packets
   `[X1 "Rx Connections": UNVERIFIED]`, and an advisory flag IronAFS
   does not need is one less thing a peer can misread.
7. **Never sent:** ACKALL (X1 discourages it `[X1 "Packet Types":
   UNVERIFIED]`), CHALLENGE (the client offers only the null class as
   acceptor, 5.10, point 1), DEBUG, VERSION, the parameter types and any
   unassigned type `[OWN]`.
8. **Sizes.** A sealed DATA packet is at most the smallest of
   `rx.packet_max`, the peer's last advertised maximum packet size, and
   its recommended packet size, each read as 5.7, point 7 says. Before
   any ACK from the peer, 1444 `[X1 "Call Layer": UNVERIFIED]`. The
   payload before sealing is that less 28 and the class's overhead
   (5.8, point 3).
9. **The encoder refuses** what the decoder would drop, so IronAFS never
   sends a packet it would itself reject: a call number 0 on a call
   packet, a call number other than 0 on a connection-level packet, a
   type it never sends, a DATA packet with sequence 0, a DATA packet
   with an empty payload and no last-packet flag, an ABORT payload other
   than 4 bytes, a datagram longer than `rx.packet_max`. A refusal is a
   defect in the machine, never a panic: a packet of a call fails that
   call with `ProtocolViolation` (section 7); a connection-level packet
   is not sent and is counted (`encode_refused`).

### 5.6 Connections

1. **Wire identity of an outgoing connection** (ADR 0006 D2.1: Working;
   specification item 8):
   - the epoch (31 bits) and the connection id (30 bits) are each drawn
     whole from the `Rng` the machine is given; in production that is the
     cryptographic random source (C5, point 1). No clock, counter or
     other identity is an input;
   - a value is redrawn if: the epoch is 0, or the connection id is 0
     `[OWN]`, because X1 names no reserved value `[X1 "Rx Connections":
     UNVERIFIED]` and zero is the value an uninitialised field most
     often holds, so avoiding it costs one value in 2³⁰ and protects
     against a peer that treats it as "none" (section 13, Q4); the
     connection id equals that of a live outgoing connection, whatever
     its epoch; or the pair equals a reserved pair (point 2);
   - each new connection draws its own epoch: one per connection, not one
     per process;
   - after `rx.identity_redraws` draws with no usable value, the
     connection is not opened: the open fails with `IdentityExhausted`
     and the request waits or fails at its deadline (ADR 0006 D2.1);
   - a connection is opened only if the live outgoing connections plus
     the reserved pairs, counting the new one, stay within
     `rx.identity_bound`; otherwise the open fails with
     `IdentityExhausted` and no reservation is released early (ADR 0006
     D2.1);
   - identities are never persisted or reused across a restart of the
     machine.
   Every outgoing connection opened this way is eligible (ADR 0006 D1.9).
   Bit 31 is clear on connections IronAFS initiates. That leaves 61
   bits in the outgoing identity if X1's reading of the epoch word is
   right `[X1 "Rx Connections": UNVERIFIED]`, and 60 under ADR 0006's
   caveat otherwise. In the prototype's runs one file service release
   answered calls on connections drawn this way (the draw: program). In
   three of the runs one connection had the bit clear, and no packet of
   it from either side had the bit set `[SB1, SB2: OBSERVED (12.1 SB1,
   SB2)]`. The provenance of those runs is incomplete (12.1).
2. **Retirement.** An outgoing connection retires when its user closes
   it, or when it has had no live call for the time its user set when
   opening it. On retirement its epoch and connection id pair is
   reserved for R (5.2) on the boot clock `[OWN]`: R covers the time a
   peer may go on sending, and the peer does not sleep when this machine
   does. The pair is free at the first stamp whose boot instant is R or
   more past that of the retirement (5.12, point 6). A failed sample or
   a boot clock that goes back never frees it early (ADR 0006 D2.1). It
   stays reserved longer while an ABORT event of the connection waits
   untaken in its reserved slot (5.11, "The event queue"); its
   connection id alone is not reserved, so it may be drawn again at once
   under another epoch (ADR 0006 D2.1). A packet for a retired identity
   matches nothing and is dropped as `unmatched`. In the Q1 lab run,
   connections retire at explicit close or call-number exhaustion. The
   machine keeps the pair through teardown. Release after R is required
   before a long-lived run.
3. **Channels and call numbers.** Within each observed identity the
   call starts increase by one
   `[X1 "Rx Connections": OBSERVED (12.1 SA4)]`. The low
   connection-word bits are 00 in the first campaign
   `[SA3: OBSERVED (12.1 SA3)]`. A stock client's parallel calls in
   window 004 of the second campaign use the values 0, 1 and 2, one call
   at a time on each word, with separate call numbers rising by 1 for
   each value, and reuse each word for call after call `[SC5: OBSERVED
   (12.1 SC5)]`. In window 003 a stock client served a first call
   numbered above 1 on a connection new to it `[SC4: OBSERVED (12.1
   SC4)]`. The fourth channel, a fileserver's use of any channel but 0,
   and a server's acceptance of a first call above 1 remain `[X1 "Rx
   Connections": UNVERIFIED]`.
   - X1 describes four channels per connection, 0 to 3, with one call
     at a time on each channel `[X1 "Rx Connections": UNVERIFIED]` for
     the fourth and as a rule; SC5 has those seen in use at once;
   - X1 says call numbers on a channel strictly increase, the first
     may be any positive value and each later one is usually the
     previous plus 1 `[X1 "Rx Connections": UNVERIFIED]` beyond the
     cases of SA4, SC4 and SC5;
   - **outgoing:** the first call number on each channel is 1: not a
     fact of X1 but ADR 0006, item 4's fallback, kept until the test cell
     accepts a random first call number (section 13, Q2); each later
     call is the channel's previous number plus 1. The **keepalive
     call** of C32 is the exception (C32, point 1; ADR 0006 D2.4): the
     user marks it; it takes a channel that has carried no call on its
     connection, and its call number is drawn from `Rng` in 1 to 2³⁰.
     Later calls on that channel go on from it by 1. A keepalive start
     on a connection with no such channel is refused with `StartRefused`
     (section 7), and nothing is sent; the user opens a new connection
     for it (point 1),
     whose four channels are all unused `[OWN]`, so a random call number
     never falls at or below one already used on its channel;
   - **retirement before overflow** (ADR 0006, item 5): IronAFS never
     sends a call number above 2³¹ − 1. X1's boundary is inconsistent:
     it names 2³¹ as the last call while saying implementations treat the
     field as signed `[X1 "Rx Connections": UNVERIFIED]`. When a channel
     would need a number above 2³¹ − 1, the connection takes no new call
     and retires when its live calls end; the user opens another;
   - **incoming:** 5.4, point 15 checks the call number and remembered
     channel number before a new start. It applies the signed bound
     above. The first-read path remembers the number at the socket
     attempt (5.10, point 11). The wider service remembers it at
     admission (5.10, point 3). A qualified start uses sequence 1 and
     a number above the remembered one on that wire identity, if any.
4. **Serials.** IronAFS starts its send counter at 1 per connection
   and advances it by 1 for each packet, across types and
   calls and for retransmissions. After 2³² − 1 it wraps to 1. This
   local allocation rule gives each send a serial to echo or match
   `[OWN]`. The observed sender counts span DATA, ACK and successive
   calls `[X1 "Rx Connections": OBSERVED (12.1 SA7)]`. Same-call ACKs
   were captured with serials 29 then 28 on both sides of the hop
   `[SA7: OBSERVED (12.1 SA7)]`. IronAFS accepts either order subject
   to the other packet checks (5.4, point 10). In the order of a
   sender's serials first packet never falls within a call in either
   campaign `[SC22: OBSERVED (12.1 SC22)]`. In window 004 the serials of
   a stock client, and those of a stock fileserver, run in one count
   over the connection words that differ only in their low two bits
   `[SC5: OBSERVED (12.1 SC5)]`. Each captured resend carries a new
   serial `[X1 "Rx Connections": OBSERVED (12.1 SC15, SC17, SC18,
   SC19)]`. Peer allocation order in general and wrap stay `[X1 "Rx
   Connections": UNVERIFIED]`.
5. **Incoming connections** keep the identity their initiator chose. They
   are never redrawn, never checked against point 1's uniqueness, and
   are told apart from outgoing ones by direction (ADR 0006 D2.1). An
   incoming connection whose epoch and connection id equal a live
   outgoing connection's is a different connection. The stored epoch
   word includes bit 31, which was set on the captured fileserver-
   initiated calls `[SA2: OBSERVED (12.1 SA2)]`.
6. **The common connection lookup** (ADR 0006, item 1), defined once and
   used by every handler: a connection matches a packet only if all of
   these are equal: the receiving local endpoint (family and local
   endpoint generation); the peer endpoint, normalised (5.4, point 3);
   the direction, which for a received packet is the flag the peer sets
   on that connection: clear on an outgoing connection (the peer is the
   acceptor) and set on an incoming one (5.1, point 3); the whole 32-bit
   epoch word; and the connection id. The match uses bit 31 as part of
   that word and always checks the endpoint (Q4). The
   channel is not part of the connection lookup; each handler checks it
   where its rule needs it. The service id and security index are not
   part of it (5.4, point 8). The lookup's cost is bounded by the
   logarithm of the capped number of connections; it uses an ordered map
   or a hash keyed from `Rng`, never a hash seeded outside the machine
   `[OWN]`, so a sender cannot craft collisions and the machine stays
   deterministic under the simulator (coding standards rule 7).
7. **The call lookup** adds the channel and its live call's number to
   the connection lookup. An outgoing call matches no packet until an
   on-time first send of request DATA 1 is accepted or uncertain
   (`sent_any` true, `S = 2`; 5.12, point 4). A definite `WouldBlock` or
   refusal admits no input. This state does not depend on whether
   request bytes are still held `[OWN]`.

### 5.7 Calls

**Outgoing calls (IronAFS is the initiator).**

1. **Start.** The user starts a call on an open connection with: the
   request bytes or a stream, `rx.call.request_max`, `rx.call.reply_max`,
   T (`rx.idle_timeout`), a deadline (5.12, point 6) no later
   than `rx.call.deadline_max` from now, and whether it is a keepalive
   call. Rx picks a free channel; if none is free, the start waits
   inside its deadline in arrival order (5.12, point 4). In Q1, a busy
   start is refused at once with `StartRefused`. A keepalive call
   takes only a channel that has carried no call on its connection
   (5.6, point 3), which is always free. If the connection has none it
   is refused at once with `StartRefused`, never left waiting.
   IronAFS starts the request direction at DATA sequence 1, as 5.4,
   point 15 requires for an incoming start and section 6 requires for a
   new send direction `[OWN]`. The captured requests
   start with DATA sequence 1
   `[X1 "Call Layer": OBSERVED (12.1 SA6)]`.
2. **Request.** DATA packets carry the request in order, sequence 1, 2,
   and so on `[X1 "Call Layer", "RPC Layer": UNVERIFIED]`. The observed
   single-packet requests carry sequence 1
   and the last-packet flag
   `[X1 "Call Layer", "RPC Layer": OBSERVED (12.1 SA6, SA11)]`.
   For the first read (Q1), the initial request packet has request-ack
   clear (flags `0x05`) `[OWN]`. The prototype's requests with these flags
   drew replies `[SR2: OBSERVED (12.1 SR2)]`.
   Retransmissions of single-packet request DATA 1 set request-ack
   (flags `0x07`) under point 11 `[OWN]`.
   Multi-packet and empty requests remain
   `[X1 "Call Layer", "RPC Layer": UNVERIFIED]`.
3. **Waiting.** After sending its last request DATA, IronAFS waits for
   the reply. The first reply DATA kept in receive state (in order or
   beyond a gap) cumulatively acknowledges all sent request DATA,
   advancing `A` to `S`, clearing any pending or ready request
   retransmission, and releasing retained request bytes after
   validation and before reply gap or prefix storage grows `[OWN]`.
   The draft’s implicit acknowledgement
   remains `[X1 "Packet Types": UNVERIFIED]`.
4. **Reply.** The machine assembles reply DATA in order under point 8
   and returns it with `Completed` (point 16, rule 4). At
   point 8’s reply-phase check, drop `early_reply` if IronAFS’s last
   request DATA has yet to be accepted by the socket. This limits an
   early reply to a drop `[OWN]`. The draft says the acceptor waits for
   a complete request `[X1 "RPC Layer": UNVERIFIED]`.
5. **Completion.** The call completes when every reply packet up to and
   including the one with the last-packet flag is received `[X1 "RPC
   Layer": UNVERIFIED]`. In every reply to a client's call in the two
   stock campaigns the flag is on the highest sequence and on no other
   `[SA11, SC10: OBSERVED (12.1 SA11, SC10)]`. The packet that completes
   the call draws one ACK (point 16, rule 5). A stock client's last ACK
   of a reply has more than one form `[SA26, SC10: OBSERVED (12.1 SA26,
   SC10)]`; SC10 says what was captured after it. Reply bytes beyond
   `rx.call.reply_max` fail the call with `ReplyTooLarge`. The RPC layer
   checks whether the reply holds exactly the expected bytes (section
   2). The outcome reports the connection's security class and level and
   the receiving local endpoint, so the user can apply C19 and C32,
   point 1.

**Acknowledgements.**

6. **Receiving an ACK.** Require a match to a live call under 5.6,
   point 7. Without one, use the `unmatched` path of 5.9, point 4. After
   a match, apply 5.4, point 12 before checking any ACK sequence range.
   The captured positive runs have one `01` entry per sequence starting
   at first packet `[X1 "Call Layer": OBSERVED (12.1 SA20)]`. Apply the
   following checks in order, using the call state before processing the
   ACK. The ACK header serial never orders these checks (5.4, point 10).

   - If `F = 0` or `F > S`, drop as `ack_invalid`. This applies to the
     first ACK and every later ACK, for every reason and entry count.
     On an incoming call before reply DATA, `A = S = 1`. The peer sent
     the request, so `F = 1` can acknowledge an empty range and carry
     the reachability exchange (5.10, point 7) `[OWN]`.
   - For each interpreted SACK octet, its least significant bit is the
     report for `F + i` at offset `i`, where `0 ≤ i < min(N, 256)`
     `[X1 "Call Layer": UNVERIFIED]`. A set bit with `F + i ≥ S` drops
     the whole ACK as `ack_invalid`, since the packet it claims was
     never sent. A clear bit outside the sent range contributes no
     report. Use the same interpreted octets in both formats under 5.4,
     point 12. Higher bits and extra tables contribute no reports
     `[OWN]`.
   - If `F < A` after those checks, drop as `ack_backwards`. This
     includes a reordered ACK that reports an earlier cumulative
     position. A positive report for a sequence below `A` can refer to a
     packet that was sent and later released. It does not, by itself,
     make the ACK invalid. Checking validity first makes `ack_backwards`
     identify an otherwise valid older cumulative position `[OWN]`.
   - Otherwise accept the ACK. Cumulatively acknowledge the newly
     covered range `A ≤ s < F`, release those buffers as applicable and
     set `A` to `F`. This is the local use of the draft’s cumulative
     acknowledgement below first packet `[X1 "Call Layer": UNVERIFIED]`.
     The captures do not show when a sender releases a packet; SC10 has
     the last ACKs and what followed them. Pass reports for `F ≤ s < S`
     to the SACK rules. With `N = 0` there are no selective reports. The
     draft describes a positive entry as a soft acknowledgement that
     retains the buffer and suppresses retransmission, and a negative
     entry as a request for retransmission subject to flow control `[X1
     "Call Layer": UNVERIFIED]`. For an eligible single-packet read
     request (point 11; Q1, row 5), a positive entry for sequence 1
     (`F = 1`, `N ≥ 1`, bit 0 of entry 0 set) meets our stop rule and
     releases the request bytes while `A` stays 1 `[OWN]`. SC15 has the
     resends
     captured after `00` entries; that the entries caused them is not
     shown. Merge, withdrawal, timeout and negative-ACK counting for
     reordered reports remain subject to Q26. A well-formed ACK with `F = A` passes
     classification even when it arrives with a lower header serial, a
     shorter reported run or different trailers. Apply point 7 to its
     trailers and use Q26 for the outstanding questions about reordered
     ACK effects.

   The previous-packet field contributes no comparison or state update
   `[OWN]`. The reported range and the local send cursors suffice. Only
   an accepted ACK reaches trailer, RTT, congestion, retransmission,
   liveness, PING and reachability handling, or closes BUSY eligibility.
   Determine any eligible RTT sample from the retained send before
   releasing its record. An ordinary refusal counts its first drop
   reason once and leaves all other state unchanged, including mismatch
   counts and pending diagnostics. These acceptance boundaries keep a
   refused report from acting through a secondary ACK handler `[OWN]`.
7. **Trailers received** update the sender’s view of the peer when the
   ACK is accepted under point 6. Consider only the words present under
   5.4, point 12. An absent word leaves the corresponding value in
   place, including its initial default under 5.1, point 6 before any
   usable advertisement. An earlier advertisement in an accepted
   same-first-packet ACK can replace a later one until another accepted
   ACK updates that field (Q26). The four word
   positions are `[X1 "Call Layer": OBSERVED (12.1 SA24)]`. The
   captured values vary across senders and can change within a call
   `[SA24: OBSERVED (12.1 SA24)]`.
   The size, window and aggregation meanings remain UNVERIFIED (Q12).
   IronAFS applies these bounds to the draft fields:
   - maximum and recommended packet size: a value below 28 + the class's
     overhead + 1 is ignored; a value above `rx.packet_max` is read as
     `rx.packet_max` `[OWN]`;
   - receive window: the transmit window is at most this, and at most
     `rx.send_window_max` `[X1 "Call Layer": UNVERIFIED]`. SC15 counts
     how far a fileserver's first sends lay above a client's ACKs. That
     this word set a bound is not shown (Q12). 0 is read as 1 `[OWN]`,
     so a call still progresses one packet at a time and ends at its
     deadline if the peer never opens the window;
   - packets per jumbogram: ignored `[OWN]` (5.5, point 6).
8. **Receiving DATA** for a live call in either role. The captured DATA
   starts at sequence 1 and marks final DATA
   `[X1 "Rx Connections", "Call Layer": OBSERVED (12.1 SA6, SA11)]`. Use
   the receive cursor `E` from section 6 and the accepted final sequence
   `L`, if one has been recorded. A proposed incoming call starts with
   `E = 1` and no `L`. It can process sequence 1 as its first DATA only
   in the successful admission transition of 5.10, point 3.

   For a matched call, 5.4, point 15 checks sequence 0 before class open.
   Finish that point’s class and payload validation before the checks
   below. Run them in order `[OWN]`.

   - Apply `early_reply` in point 4 where applicable.
   - If `s < E`, or if `s ≥ E` and the receive window already holds DATA
     at `s`, classify the datagram as duplicate feedback. The held-slot
     test includes `s = E`. The accepted copy supplies the payload and
     last-packet flag.
   - Otherwise, if `u64(s) − u64(E) ≥ rx.recv_window`, classify it as
     exceeds-window feedback. The window is relative to the first gap,
     including on an outgoing call whose first arriving reply has
     sequence above 1.
   - For new DATA inside the window, drop as `after_last` if `L` exists
     and either `s > L` or the packet has the last-packet flag at
     `s ≠ L`. If there is no `L`, also drop as `after_last` when a new
     last-packet flag would put `L` below a sequence already held. This
     keeps the accepted end of the stream consistent with its buffered
     DATA.
   - Apply 5.10, point 3 to new incoming payload and the reply cap
     `rx.call.reply_max` in 5.7, point 5 to new outgoing reply payload.
     On acceptance, keep the payload and record `L = s` if it has the
     last-packet flag. If `s > E`, the packet fills a slot beyond the
     first gap. In the same transition, move all contiguous packets
     starting at `E` into the receive stream in sequence order and
     advance `E` for each. For an incoming call, moving bytes into the
     assembled request advances `E`. Point 14 governs delivery of that
     request to the service.

   Duplicate and exceeds-window are valid feedback classifications. They
   leave receive payload, `E`, `L`, receive charges and proposed class
   updates alone. Apply the diagnostic, peer-heard and credit rules in
   5.4, point 15, 5.7, point 12 and 5.10, point 7. On an outgoing call
   point 16, rule 2 governs immediate ACKs for these classifications and
   for newly kept DATA beyond a gap. On an incoming call
   outside the first-read rules (Q28) the feedback draws at most one
   ACK, with reason duplicate or exceeds window as applicable, subject
   to the send budget. Newly kept DATA beyond a gap on such a call draws
   at most one ACK of reason out of sequence. These specific feedback reasons take precedence over the
   general ACK-request response in point 9 `[OWN]`. The peer meanings of
   those three reasons remain `[X1 "Packet Formats and Protocol
   Constants", "Call Layer": UNVERIFIED]`. What the captured code-2 and
   code-3 ACKs echo is in SC13 and SC14; 12.1 records no ACK with the
   exceeds-window reason. A feedback classification adds no ordinary
   drop count `[OWN]`.
9. **Sending ACKs.** On an outgoing call point 16 says when an ACK is
   sent and what it holds. The first read sends none (point 14). For
   other incoming calls (Q28), a PING follows point 12. For other
   eligible packets, answer an ACK request at once and echo the
   packet’s serial. Use reason requested except when point 8 selects
   duplicate, exceeds window or out of sequence. In those cases point 8
   supplies the single feedback response, subject to its send-budget
   rule `[OWN]`. Every code-1 ACK of the two stock campaigns echoes the
   serial of a DATA packet that carries bit 1 `[SC7: OBSERVED (12.1
   SC7)]`, but not every such packet has one `[SC14: OBSERVED (12.1
   SC14)]`. What an ACK request draws from a peer stays `[X1 "Call
   Layer": UNVERIFIED]`. For these other incoming calls, send reason
   delay after `rx.ack_delay` while received DATA is unacknowledged
   `[OWN]`. X1's general assignment of code 8 stays
   `[X1 "Packet Formats and Protocol Constants":
   UNVERIFIED]`. IronAFS omits reasons idle and no space `[OWN]`. It
   holds only what its window allows. The first campaign's 002 shows
   codes 8 and 9 during the read `[SA28: OBSERVED (12.1 SA28)]` and
   after final DATA `[SA26: OBSERVED (12.1 SA26)]`. The peer's triggers
   and timer values remain open (Q15).
10. **ACKALL.** Require a live-call match and an empty ACKALL payload
    under 5.4, point 14. ACKALL has no ACK body. Skip the decoder in
    5.4, point 12 and enter point 6 at its range checks with `F = S`,
    `N = 0`, and no reason, echo or trailers. It cumulatively
    acknowledges the sent prefix `[OWN]`, following
    `[X1 "Packet Types": UNVERIFIED]`.

**Retransmission and flow control.** IronAFS's own sending behaviour,
following X1's description `[OWN]`; X1's text is a lead for it, not a
wire fact, since it governs only what IronAFS sends.

11. **Timers and windows.** Take an RTT sample only from an ACK accepted
    under point 6 that meets the echo and reason conditions below.
    - An RTT sample is taken from an ACK whose serial field names a
      packet IronAFS sent on this call, whose reason is not delay, and
      whose serial is not 0 `[X1 "Call Layer" ("Round-trip time
      computation"): UNVERIFIED]`. The captured echoes are
      `[X1 "Call Layer": OBSERVED (12.1 SA21)]`. The sample matches a
      retained send by its serial, using a fresh allocation for each
      retransmission (5.6, point 4).
    - The averages are `RTTdev ← ¾·RTTdev + ¼·|RTTavg − R|`, then
      `RTTavg ← ⅞·RTTavg + ⅛·R`, in whole microseconds with checked
      arithmetic; the first sample sets RTTavg = R and RTTdev = R/2.
    - The retransmission timeout is RTTavg + 4·RTTdev + 350 ms
      `[X1 "Call Layer" ("Packet retransmission"): UNVERIFIED]`, at most
      `rx.rto_max`; `rx.rto_initial` before any sample. Each consecutive
      timeout of the same packet doubles it, up to `rx.rto_max`.
    - A packet not positively acknowledged for the timeout is sent again,
      with a new serial and the same sequence
      `[X1 "Rx Connections": UNVERIFIED]`. The captured resends, from
      one release, each carry a new, higher serial, the same sequence
      and the request-ack flag `[X1 "Rx Connections": OBSERVED (12.1
      SC15, SC17, SC18, SC19)]`. Some came sooner after the first send
      than this rule's least timeout (SC15, SC19). What makes a peer
      resend is open (Q19), and so are general retransmission rules.
    - Packets in flight never exceed the smallest of the transmit window
      (point 7), the congestion window, and `rx.send_window_max`.
      First sends also obey the sequence span in section 6, point 2.
    - Congestion control is X1's: a congestion window starting at 1
      packet; on three negative ACKs in a row or a retransmission
      timeout, the threshold becomes half the effective window, at least
      2; a timeout resets the window to 1; below the threshold the window
      grows by 1 per newly acknowledged packet, at or above it by 1 per
      ACK `[X1 "Call Layer" ("Flow Control"): UNVERIFIED]`.
      The effect of reordered ACKs on negative-ACK counting and
      retransmission remains open (Q26).

    **Single-packet read request DATA 1 retransmission** `[OWN]`.
    Applies only to calls that opt in at start on the direct owner of
    the first-read builds, for the named read calls of Q1 and
    [vl-fs-read.md](vl-fs-read.md) (VL 527, 533; file service 132,
    65536, 65537 and the other listed reads). The default is not
    eligible: a server that lost call state could run a call twice, so
    state-changing calls need their own decision. The wider RPC owner
    ([seams](seams-and-scheduling.md#54-the-rpc-interface), 5.4) does
    not retransmit until its own rule is written.

    - **Same call and form.** Keep epoch, connection id, channel, call
      number, sequence 1 and payload; allocate a fresh serial (5.6,
      point 4), set `request-ack` (`0x07`, matching SC17 and SC18;
      initial send stays `0x05`, SR2), and seal again (5.8, point 4).
      Never start a second call (point 13; ADR 0004 C28, point 4 and
      N45, point 4; ADR 0006 D1.5). Peer triggers stay open (Q19).
    - **Awake timer and one attempt.** On an on-time accepted or
      uncertain first send, arm on the awake clock at `rx.rto_initial`
      (1 s) from `post.awake`, doubling up to `rx.rto_max` (10 s): 1,
      2, 4, 8 and 10 s (1, 3, 7 and 15 s inside 20 s without sleep; no
      RTT sample). Publish pending RTO in `Machine::due()` for waits
      and the receive guard; clear it on readiness or disarm and rearm
      once from the valid post-attempt awake sample. A late tick sends
      one copy, never several. Checked-add overflow or awake doubt ends
      the call (5.12, point 6). Each resend gets one socket attempt
      with no same-hold repeat; `WouldBlock`, error and interruption
      are all lost (non-`WouldBlock` error counts one hint).
    - **Stop rule.** End retransmission for good, clear both the timer
      and any ready unattempted resend, and free retained request bytes
      once on the first event that meets our stop rule: accepted ACK
      with `F = 2`; accepted ACK with `F = 1`, `N ≥ 1` and bit 0 of
      entry 0 set (`A` stays 1, entry meaning `[X1 "Call Layer":
      UNVERIFIED]`, price if wrong is call ending at deadline);
      accepted ACKALL (outside Q1, row 1); first reply DATA kept by
      point 8 (also beyond a gap, freed after validation and before gap
      or prefix growth); matching eligible ABORT; or any call end. An
      ACK counts by call and range whatever copy its echo names. A
      later negative or empty report never rearms the timer.
    - **Does not stop it.** `F = 1, N = 0` (reports no receipt of
      sequence 1, SC18), `F = 1, N ≥ 1` with bit 0 of entry 0 clear,
      refused or unmatched ACK, call-0 ABORT, ICMP/socket error, or
      BUSY (5.9, point 7 defers within `rx.busy_defer_max` then
      resumes; Q1, row 1 drops BUSY as `unused_type`).
    - **Guards and unchanged state.** Apply the guard order in
      [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface)
      directly before the attempt. A resend never changes `first_sent`,
      the handed ticket, callback eligibility or its stamp (an
      uncertain first send stays without eligibility, 5.10, point 11),
      `T`, the idle binding or a borrowed route's end.
    - **Kept out.** Transmit window, congestion control, RTT sampling,
      multi-packet requests, reply resends and state-changing calls
      stay out (Q19, Q26). Stopping DATA 1 resend on a positive first
      entry only stops a send, leaving Q26 open.
12. **Keepalive and timeout**, per live call, with T its idle timeout and
    KT = T ÷ 6. A code-7 ACK that echoes the ping's serial follows each
    code-6 ACK of the first campaign's active calls `[X1 "Call Layer":
    OBSERVED (12.1 SA25)]`. The idle type-`0x0d` series is a separate
    pattern (SA27). A stock client also sent code-6 ACKs on calls on
    which it had received nothing, and code-7 ACKs of the fileserver
    echo them `[X1 "Call Layer": OBSERVED (12.1 SC17, SC18)]`. The rule
    behind their times and the peer's timeout stay `[X1 "Call Layer"
    ("Keepalive and Timeout"): UNVERIFIED]`.
    - on an outgoing call point 16, rule 6 says when a PING is sent. On
      an incoming call outside the first-read rules (Q28), if nothing
      has been received for KT and no PING was sent in the last KT,
      IronAFS sends an ACK of reason ping with the request-ack flag;
    - An ACK of reason ping with request-ack that passes 5.4, point 12
      and is accepted under point 6 draws one ACK of reason ping
      response carrying the ping’s header serial, subject to the
      live-call send rules and at most one per `rx.ping_reply_interval`
      per connection. The interval runs from the instant the last
      response was queued, also if it was then removed unsent `[OWN]`.
    - An ACK counts as hearing from the peer only after it passes 5.4,
      point 12 and is accepted under point 6. ACKALL counts as hearing
      from the peer once accepted under point 10. Other call-level
      control packets count on passing 5.4 and the call lookup.
      Connection-level control packets never refresh a call's peer-heard
      time (ADR 0006 D1.2, D1.3). For DATA, count hearing only on
      acceptance into the call's receive state or classification as
      valid duplicate or exceeds-window feedback for that call. An
      admitted incoming start sets that call's receive time. BUSY
      feedback to a higher start does not refresh the previous call.
      Every other DATA outcome leaves peer-heard time unchanged,
      including payload and class refusals, rekey, `bad_sequence`,
      `early_reply`, `after_last` and cap-only overload. A forged packet
      that meets the applicable conditions can keep a call alive until
      its deadline, never past it;
    - Silence for T gives `Timeout`. On outgoing calls T starts when an
      on-time first send of request DATA 1 is accepted or uncertain
      (5.12, point 4) and restarts at each read that counts as hearing.
      Sending a request retransmission or a PING never restarts T. An
      accepted ACK with `F = 1` and `N = 0` (which reports no receipt of
      sequence 1) restarts T without ending request DATA 1
      retransmission (point 11) `[OWN]`. While that send waits, only a
      deadline, fence or cancel ends the call under this point.
    - **time comes first on outgoing calls** `[OWN]`. Every input to the
      machine has a stamp, or says that there is none (5.12, points 3
      and 6). Before the machine does anything else with an input, it
      ends outgoing calls, a start that still waits for a channel and
      one that this input asks for included. Each call ends by the first
      of these that holds, and by no later one: this input closes or
      fences its connection (`Fenced`); this input cancels it
      (`Cancelled`); its deadline's clock failed or is in doubt, then its
      deadline has come by the stamp (both `DeadlineExceeded`; 5.12,
      point 6); its T has run out by the stamp (`Timeout`). So a tie of
      deadline and T is `DeadlineExceeded`, a datagram read too late
      finds no call and is `unmatched`, and a start whose time is up
      takes no channel, call number or serial. Send results and driver
      settlement take effect before the next input, without running
      timers (5.12, point 4).
13. **Rx never retries a call** `[OWN]`, from N45, point 4, and ADR 0006
    D1.5. A failed call reports `sent_any`: whether the socket accepted
    any request DATA packet of it (5.12, point 4). A packet that the
    call-end purge removed, or that the socket did not accept, does not
    count. After `Timeout`, `DeadlineExceeded` or a deadline verdict
    from the driver, even after a call-0 hint, the user may retry only
    if no part of a mutation or server-state call was sent (ADR 0006,
    item 8). Any such retry goes through N7 on a connection opened
    after the call ended, with a fresh wire identity (5.6, point 1).
    The old connection keeps serving other calls and new ones. Neither
    a timeout nor a hint closes it (ADR 0006 D1.2).
    In Q1 the owner closes the connection after such an end (5.12,
    point 4); the machine does not do it by itself.

**Incoming calls (IronAFS is the acceptor).**

14. **First anonymous read** (Q1, row 8; Q28). Apply the common header,
    placement and null-class checks (5.4), then use this table before
    the wider window, liveness and feedback rules. A start must be whole
    sequence-1 DATA on channel 0 with flags exactly `0x05` or `0x07`
    (client-initiated and last-packet, optional request-ack) `[OWN]`.
    Check the procedure and length ([callbacks.md](callbacks.md), 5.1.1,
    point 2), the clock-doubt wait and the rate quotas (5.10, point 11) before
    changing any slot or watermark. Within Rx a refused start increments
    only its drop counter. The owner applies the packet rule at receive
    (5.12, point 2), before this table, including on a refusal or drain.

    | Event | Result |
    |---|---|
    | Same committed wire identity and call number at or below the watermark | Count and discard. |
    | Valid start while idle, or after socket acceptance of the live reply | Admit and dispatch once, ending any old live call in the same step, even without its ACK. Queue one DATA, sequence 1, flags `0x04`, on the request's wire identity. Commit the identity and watermark at the socket attempt (5.10, point 11). |
    | Start while a live reply still awaits socket acceptance | Count and discard. |
    | Matching plain ACK, reason 8, first 2, N = 0, after acceptance | End the call. Require at least 65 datagram octets (37 body octets), within the datagram cap. Ignore trailer values and any extra octets. Other ACKs, ACKALL and PING neither end the call nor draw a reply. |
    | No ACK, send refused or failed, or matching ABORT | With no ACK, end by `rx.in.reply_deadline` or earlier under 5.10, point 11. A send refusal, socket error or matching ABORT ends the call immediately and purges the queued reply. The number stays used only after a socket attempt, even on error. BUSY (type 3) is dropped before lookup as `unused_type` (Q1, row 1). Send no retransmission, request ACK, PING, BUSY or ABORT. |

    SC10, SB7 and SR4 show the single DATA reply and cumulative ACK.
    SC4 shows call 3 or 4 on the old wire identity after client restart,
    then call 1 on a new identity. A33 and TC1 cover loss and overlap.

    **Wider acceptor (Q28).** An incoming call is opened as 5.10 says.
    Its request DATA is received by point 8, up to the service's request cap. Rx moves contiguous
    request packets into the assembled request, charged under 5.10,
    point 2. It gives the request to the service once, whole, when
    complete. Its effects belong to the service at completion.
    Keep the request charged until the call ends or its effect is
    recorded, whichever is later. The window bounds the DATA held
    beyond the contiguous prefix. While the call is live and the socket has yet to accept its
    last reply DATA, a higher start on the same channel that passes 5.4,
    point 15 draws one BUSY for that call number, sent within the
    unverified budget (5.10, point 7), and is dropped `[X1 "Packet
    Types": UNVERIFIED]`. The BUSY path opens no call. The dropped start
    can be a callback break; how cached data is fenced after it is open
    (section 13, Q28). This rule is not coded before Q28 is settled. The
    service submits the reply whole; Rx takes it only if it is at most
    the service's reply cap and its bytes can be charged (5.10, point 2),
    and otherwise refuses the submission, counts it (`reply_refused`),
    sends no reply DATA, and leaves the call to end as below `[OWN]`.
    Only the service's first answer to a call counts, a reply or a
    refusal (point 15). A later one, or one submitted after the call
    ended, is refused and counted the same way. The reply is sent as DATA
    with the last-packet flag on its final packet. The observed replies
    include a header-only final DATA `[X1 "Call Layer": OBSERVED (12.1
    SA11)]`. The call completes when the peer acknowledges every reply
    packet, or in the same transition that admits a higher call number on
    the channel under 5.10, point 3. The admitted start acknowledges the
    previous reply `[OWN]`. It fails at `rx.in.request_deadline` for an
    incomplete request (5.10, point 9), and at `rx.in.reply_deadline`
    after the request was complete if by then the reply is not submitted
    or not every reply packet is acknowledged (`reply_expired`) `[OWN]`:
    the service's effects stand, the reply and its retransmissions stop,
    its queued sends are dropped (5.12, point 4), and its reply charge
    is released. The request follows the charge rule above. No ABORT is sent (point 15). A peer that withholds its ACKs so
    holds reply state for at most `rx.in.reply_deadline`.

**Aborts IronAFS sends.**

15. IronAFS sends an ABORT only on a connection it holds, to end a live
    incoming call of it that its service refuses, with the service's
    code. A cancelled outgoing call draws none (Q29). Rx itself sends no
    ABORT for its own failures (timeout, protocol violation, caps) in
    this version `[OWN]`, because the codes for them are MISSING (section
    13, Q5): the peer then ends the call at its own timeout. An ABORT is
    sent at most once per call and never repeated: an ended call is not
    live, so a later packet of it draws nothing (5.9, point 4) `[ADR 0006
    D1.4: Firm]`.

    Outside the first-read rules (Q28) a refusal is one step `[OWN]`:
    Rx removes the call's queued packets (5.12, point 4), releases its
    charges, queues the ABORT if the table allows it, and ends the call.

    | Event on the channel of incoming call `k` | Sent | Result |
    |---|---|---|
    | The service refuses live `k`. The peer is verified, or the budget of 5.10, point 7 holds the ABORT's 32 bytes | one ABORT | `k` ended |
    | The same, with less budget left | nothing, then or later | `k` ended |
    | DATA for ended `k` or a lower number other than 0 | nothing | `stale_call` |
    | Any other packet for ended `k` | nothing | `unmatched`, or `over_rate` (5.9, point 4) |
    | A valid start above ended `k` | no BUSY | 5.10, point 3 decides |

**What an outgoing call sends, and when.**

16. These rules are the whole of it for the ACKs and PINGs of a call
    IronAFS starts `[OWN]`. Point 12 says first which calls an instant
    ends. Only the packets that Q1, row 6 opens may be coded. The lab
    mount checks each send attempt
    ([first-read-only-mount.md](first-read-only-mount.md#511-where-it-may-run), 5.11).

    1. **Fields.** Every ACK has the form of 5.5, point 4, built from the
       state after the prompting datagram was processed, and advertises
       `rx.recv_window` whatever the call holds. Previous packet and
       serial are:

       | Reason | Previous packet (offset 8) | Serial (offset 12) |
       |---|---|---|
       | 1 requested, 3 out of sequence | the sequence of the DATA it answers | that DATA's header serial |
       | 2 duplicate, 4 exceeds window | `H`, or `E − 1` with nothing held beyond `E` | that DATA's header serial |
       | 7 ping response | as for 2 | the ping's header serial |
       | 6 ping, 8 delay | as for 2 | 0 |

       For Q1, row 6, reason 8 uses `E − 1` as the previous packet even
       when DATA is held beyond `E`.

    2. **At once.** One received datagram draws at most one ACK, by the
       first line that fits. For Q1, row 6, use only the reasons it opens,
       answer a PING only before any reply DATA (`E = 1` with nothing
       held), and send no immediate ACK if DATA is still held beyond `E`
       after processing the datagram.

       | Datagram | Reason |
       |---|---|
       | an accepted ACK of reason ping with request-ack | 7, unless `rx.ping_reply_interval` refuses it (point 12): then none |
       | DATA classified as duplicate (point 8), with or without request-ack | 2 |
       | DATA classified as exceeds window, with or without request-ack | 4 |
       | newly kept DATA that leaves `E` where it was, with or without request-ack | 3 |
       | other newly kept DATA with request-ack | 1 |
       | other newly kept DATA after which `E = L + 1` | 8 |
       | other newly kept DATA that advances `E`, with no DATA held beyond `E` and at least two sequences of advance since the last ACK queued for this call | 8 |
       | anything else | none |

       Measure the advance from the first packet of the last queued ACK,
       or from 1 if there is none (section 6, point 10). Every ACK queued
       for the call sets this baseline, including a requested or timer
       ACK and a PING. Use it even before the ACK is sent. Use the state
       after draining, so closing the last gap can cross the threshold
       in one step and still draws at most one ACK. This reason-8 ACK
       has first packet `E`, previous `E − 1`, echo 0 and `N = 0`.

    3. **Delay.** Newly kept DATA that draws no ACK at once arms the call's
       delay timer, due `rx.ack_delay` after that datagram's read time,
       unless it is armed already. Queuing any ACK of the call, a PING
       included, disarms it. When it is due, IronAFS queues one ACK of
       reason 8. This timer and that of rule 6 run only in the loop's
       timer step (5.12, point 3). Where both are due in one step, the
       PING goes first and disarms this one.

       For Q1, row 6, newly kept DATA that leaves `E` unchanged neither
       draws an immediate ACK nor arms the delay timer. It leaves any
       delay timer already armed for earlier contiguous DATA in place.
       If DATA advances `E` and rule 2 gives no ACK, use the timer as
       above, even if a gap remains. A sender with a window of one packet
       can wait for the timer after an unflagged non-final packet, as
       can any sender that pauses with one packet beyond the last ACK's
       contiguous prefix. The timer ACK reports the current contiguous
       prefix under rule 1 and 5.5, point 4.
    4. **Reply bytes.** A packet that would bring the payload the call
       holds, in order and beyond a gap together, above
       `rx.call.reply_max` ends the call with `ReplyTooLarge`. The machine
       returns the reply once, whole, with `Completed`, so a slow user holds
       nothing back.
    5. **Last ACK.** The ACK that rule 2 gives for the packet that
       completes the call (point 5), whichever packet that is, is the
       last packet of the call. A copy that arrives later is `unmatched`
       (5.4, point 7) and draws nothing.
    6. **Keepalive.** Only while T runs, queue one PING each KT from
       T's latest start (point 12) or the last PING queued, whichever
       is later. KT is T ÷ 6 rounded up once to a whole microsecond.
       A late step queues just one PING.
    7. **Queue order and the end.** Append a newer ACK behind any ACKs
       already queued, even for the same call. 5.12, point 4 removes the
       call's queued DATA and PINGs when it ends. When it completes, the
       driver tries its other queued ACKs before the ACK of rule 5.
       When it ends in any other way, they are removed too, and nothing
       is sent for it.

    In SC12, the previous packet on reasons 1 and 3 that echo DATA is
    the echoed DATA's sequence. On 7,003 of 7,138 stock-client reason-8
    ACKs it is the last entry's sequence, or first less 1 when `N = 0`
    `[SC12: OBSERVED (12.1 SC12)]`. Reason 1 echoes DATA `[SC7: OBSERVED
    (12.1 SC7)]`, reason 2 a DATA sent before `[SC14: OBSERVED (12.1
    SC14)]`, reason 3 the DATA beyond the gap `[SC13: OBSERVED (12.1
    SC13)]`, and reason 7 the ping `[SA25: OBSERVED (12.1 SA21, SA25,
    SC16)]`. The stock client's reason-8 ACKs in SC9 have echo 0
    `[SC9: OBSERVED (12.1 SC9)]`. The one fileserver reason-6 ping in
    SA21 has echo 0 `[SA21: OBSERVED (12.1 SA21)]`. SC17 and SC18 do
    not give that word for a client's pings. The pace threshold of two
    sequences is `[OWN]`. In recording 002, successive stock-client
    code-9 ACKs on the same call echo DATA sequences spaced by 2 in
    244 pairs, by 3 in 88 and by 4 in 3
    `[SA28: OBSERVED (12.1 SA28)]`. Here the pace ACK uses code 8.
    SR3 records reason 8 with first packet `E`, previous `E − 1`, echo
    0 and `N = 0` on the prototype's completion ACKs and on three
    delay ACKs within one 47-packet reply. One fileserver of one release
    continued that reply after each delay ACK `[SR3: OBSERVED (12.1
    SR3)]`. The stock client's triggers for codes 8 and 9 remain open
    (Q15).

### 5.8 The security-class interface and the null class

The interface every class implements, in `ironafs-rx`, used by the
machine for each connection. A class is pure: it gets its keys, time and
randomness as inputs (C3, point 1). The interface is IronAFS's own
design `[OWN]`, from N45 and ADR 0006; X1 does not specify classes
`[X1 "Introduction": UNVERIFIED]`.

1. **Index and level.** A class object reports its security index and
   its level. Rx stamps the index on every packet of the connection and
   reports both with every call outcome, so the user knows a reply came
   over the null class (C19, C20).
2. **Packets it covers.** A class seals and opens DATA payloads only.
   ACK, ABORT, BUSY and ACKALL pass through no class `[OWN]`: no class
   can protect an ABORT `[X1 "Packet Types": UNVERIFIED]` (claim record
   row `[ADR-002]`), and ADR 0006 treats ABORT, BUSY and CHALLENGE as
   unprotected at every class. A class specification that protects
   another type amends this point first.
3. **Overhead.** A class states the most bytes it adds to a payload. Rx
   sizes each DATA payload so the sealed packet fits 5.5, point 8.
4. **Seal.** For each transmission of a DATA packet, retransmissions
   included, Rx gives the class the header it will send (serial
   included) and the payload; the class returns the sealed payload and
   the security-specific field, or `KeyExhausted`. Rx keeps the payload
   before sealing and seals again for each transmission, since the class
   may bind the serial.
5. **Open.** Open runs for DATA with an exact live-call match or for
   DATA placed on an incoming connection or call path by 5.4, point
   15, including the higher-call BUSY path. Rx gives the selected class
   the received header and payload. The class uses a read-only view of
   its bound state on an existing connection and only its own
   specification's provisional inputs for a new connection. The
   specification bounds temporary workspace and work for a non-null
   class, with the bounds checked before use. It must be reviewed for
   those bounds, the inputs and the state transition before a service
   enables an incoming non-null class. Callback registration accepts
   only the null class in this version (5.10, point 1).

   Open returns plaintext with any proposed class-state update, a
   rejection, or a rekey request. The machine applies the proposed
   update only when accepting DATA into receive state. Every other
   path releases temporary data and discards the update, including
   BUSY, duplicate and exceeds-window feedback, rekey and overload.
   A rejection is `class_reject` before checking plaintext length or
   emptiness in 5.4, point 15. An empty sealed payload alone cannot
   decide `empty_data` for a non-null class `[OWN]`.
6. **Rekey request** (N45, point 1). A class may report, from seal or
   open, that it asks for a new key or a reconnect. On an existing
   connection, Rx hands it to the user as `RekeyRequested` and changes
   nothing else. The received DATA that prompted the request does not
   enter receive or admission and earns no credit. A rekey request from
   open on a proposed connection that does not exist counts as
   `class_reject` and creates no state or credit.
   The user runs N7's predicate and then either installs a new class
   object on the connection, if the class supports rekeying in place, or
   opens a new connection. Requests not yet sent continue on the new key
   or connection within their own deadlines (N45, point 3).
7. **Key exhausted** (N45, point 2; N6, point 3). When seal returns
   `KeyExhausted`, no packet that needs sealing leaves the connection
   again. Each live call on it fails with `KeyExhausted`, which is never
   reported as a transport failure, with its `sent_any` (5.7, point 13).
   The user requeues calls with `sent_any` false through N7, and treats
   the others under the lost-reply rule (C28; N45, point 4). The
   connection takes no new call and retires when its calls end.
8. **Challenge, as initiator.** Given a CHALLENGE payload that passed
   5.9, point 3's checks, the class returns a RESPONSE payload or a
   refusal. It decodes the payload under its own specification's caps.
9. **Challenge, as acceptor.** The interface has a place for a class to
   issue a CHALLENGE and verify a RESPONSE on incoming connections. No
   class uses it in this version: the callback service accepts only the
   null class (5.10, point 1).
10. **The null class**, index 0 on the captured null-class traffic
    `[X1 "Rx Connections": OBSERVED (12.1 SA16)]`:
    - overhead 0; seal returns the payload unchanged and a
      security-specific field of 0. Open returns the payload unchanged
      `[OWN]`;
    - on receive, bytes 24–25 are ignored for the null class on DATA
      and on every control type handled without a class open (point 2).
      Some captured null-class ACKs carry nonzero bytes there `[SA17,
      SC21: OBSERVED (12.1 SA17, SC21)]`. Any value passes this field on
      receipt `[OWN]`;
    - it never asks for a rekey and never reports `KeyExhausted`;
    - it refuses every CHALLENGE, so no RESPONSE is ever sent on a null
      connection; the CHALLENGE is counted (`challenge_refused`);
    - its level is "none", and every outcome on it reports so.

### 5.9 Unprotected packets: ABORT, BUSY, CHALLENGE, ICMP

This section carries out ADR 0006, decision 1 (Firm) and decision 2,
points 2 and 3 (Working). Each point names the ADR point it keeps.
SR1 records abort values on three refused reads. SR4 records an ABORT
on the prototype's live opening call after unanswered server calls.
The earlier campaigns have no ABORT, BUSY, CHALLENGE or RESPONSE (SA8, SC1).
Q1 and Q22 give the limits of the observations.

1. **ABORT with a call number, on an outgoing connection** (D1.1, D1.5,
   D1.6, D1.9). Only after a live-call match (5.6, point 7):
   - on an eligible connection, that call ends with `Aborted`, carrying
     the code and `sent_any`; no other call, and no other connection,
     changes. The driver queues `AbortReceived` with `eligible = true`
     only if it overrides `Aborted` with a local outcome
     ([keepalive-and-server-time.md](keepalive-and-server-time.md),
     5.6, point 8). See [callbacks.md](callbacks.md), 5.6, point 11;
   - on any other connection (an outgoing one opened with an identity
     not drawn by 5.6, point 1, which only a test fixture can make), it
     is counted and handed as `AbortReceived` with `eligible = false`;
     the call runs on to a valid reply or its deadline (D1.9).
2. **ABORT with call number 0, on an outgoing connection** (D1.2). It is
   considered only if it matches the common connection lookup; the
   channel is not checked, because X1 states no channel for a
   connection-level packet (section 13, Q4 and Q22). A matching one is
   counted and handed to the user as `AbortHint` with the connection,
   the code and `eligible`. It ends, fails, fences and retries no call; it does
   not close or re-key the connection and does not change its wire
   identity, and the connection serves the next call. Any retry after
   timeout follows 5.7, point 13.
3. **CHALLENGE** (D1.3; specification item 6). A RESPONSE is sent only
   if all of these hold, checked in this order, and otherwise the
   CHALLENGE is counted (`challenge_refused` or `unmatched`) and nothing
   is sent:
   - its call number is 0 (5.4, point 5). This is the packet type's own
     discriminator; X1 states that a CHALLENGE is a connection-only
     packet `[X1 "Packet Types": UNVERIFIED]` and states no channel, so
     no channel value is refused;
   - it matches an outgoing connection by the common connection lookup,
     and that connection is open: not retired, not fenced, not
     `KeyExhausted`. The peer may challenge at any time while it is open,
     since a restarted peer challenges again `[OWN]`;
   - fewer than `rx.responses_per_handshake` RESPONSEs have been sent on
     the connection since a DATA or ACK of a call on it was last
     accepted, and the last was at least `rx.response_interval` ago;
   - the class (5.8, point 8) returns a RESPONSE;
   - the user permits it: Rx hands `ChallengeReceived` to the user, who
     runs N7's predicate with the credential generation and fences then
     current and answers with the permit generation it approved; Rx
     builds the RESPONSE only if that is the connection's current permit
     generation, and the driver sends it only if it still is at the send
     (5.12, point 4). A change of the credential generation, or of a
     fence that applies to the connection, raises it, and a RESPONSE that
     the raise precedes is discarded, never sent (N7, points 2 and 5;
     ADR 0006 D1.3: Firm). The RESPONSE goes to that connection's peer
     endpoint, from its receiving local endpoint, on its own wire
     identity and class (D1.3). A repeated CHALLENGE is answered again
     under the same limits, so a lost RESPONSE or a restarted peer
     recovers (specification item 6).
4. **Anything that does not match** is dropped without a reply, in
   bounded work and with no allocation per packet. Count it by source
   address in a table of `rx.drop_table_entries` entries fixed at start.
   Use the address from §5.4, point 3, without the port. When the table
   is full, count a source without an entry in the aggregate. Traffic
   never evicts an entry. `[ADR 0006 D1.4: Firm]`

   Each table entry holds the per-source rate. For an unmatched packet
   from a tracked source, increment `unmatched` within
   `rx.unmatched_rate` and `over_rate` beyond it. Count each packet
   once. A packet counted as `over_rate` marks that source in the next
   report under §5.11. An unmatched packet from an untracked source
   while the table is full increments only `aggregate.unmatched`,
   because there is no rate record for that source. Both paths discard
   the packet. Q25 governs whether any pre-lookup reasons also feed the
   rate. `[OWN]`

   Rx writes no per-packet log. The §5.11 report timer transfers counts
   and reclaims quiet entries. The driver reads at most `rx.read_batch`
   datagrams before running timers and sends under §5.12, point 3. The
   bounded receive checks, fixed table and read batch leave live calls
   time for retransmissions, ACKs and timeouts. `[OWN]`

   RESPONSE received by IronAFS as initiator, CHALLENGE received as
   acceptor, and RESPONSE received as acceptor with no CHALLENGE pending
   (always in this version) are dropped here
   `[X1 "Packet Types": UNVERIFIED]`.
5. **Call-level ABORT or BUSY without a call match** follows point 4.
6. **ABORT with a call number on an incoming connection** (D1.8; D2.3).
   The lookup is the call lookup, exact. A matching one is counted and
   stops only IronAFS's reply to that call and its retransmissions.
   On the first-read path it ends the live call under 5.7, point 14,
   with the slot and watermark handled by 5.10, point 11. For the
   wider service:
   - if the request was complete, it was already given to the service,
     whose effects stand; the ABORT never suppresses, delays or undoes
     them. The call then ends: its reply, whether queued, in flight or
     not yet submitted, is never sent or sent again, its queued sends are
     dropped (5.12, point 4), and its reply charge is released. A
     complete request remains charged under 5.10, point 2;
   - if the request was incomplete, the call is kept until
     `rx.in.request_deadline` and given to the service if it completes.

   Both paths hand `AbortReceived` with `eligible = false`; it never
   raises callback trust.
   A call-0 ABORT on an incoming connection is counted and changes
   nothing else `[OWN]`, by the same reading of D1.8.
7. **BUSY on an outgoing call** (D1.7; specification item 3). It is
   considered only if it matches the call lookup, and accepted only while
   no DATA or ACK of that call has been accepted from the peer. The
   events that close that window are an ACK accepted under 5.7, point 6,
   an ACKALL accepted under point 10, or reply DATA accepted into
   receive state under point 8. Once closed, a BUSY is point 4's. An
   accepted BUSY delays the next retransmission of the call's first
   packet by `rx.busy_backoff`, doubling per BUSY; when the call's total
   deferral would pass `rx.busy_defer_max` (the smaller of 10 s and half
   the time from the call's start to its deadline), the BUSY is counted
   and ignored, and the call keeps its normal retransmissions. A BUSY
   never fails a call; the call ends only by its deadline or another
   outcome.
8. **BUSY on an incoming call** (D1.8; D2.3) changes nothing but a
   counter. X1 gives a BUSY from initiator to acceptor no meaning
   `[X1 "Packet Types": UNVERIFIED]`.
9. **ICMP and socket errors** (D2.2; specification item 10). An error the
   driver gets from a send or a receive on a UDP socket is handed to the
   machine as a hint, with the peer endpoint if the system reports one
   and "unattributed" otherwise. The machine counts it by family and
   kind, per peer address in a table of `rx.icmp_table_entries` entries
   fixed at start, with one aggregate entry for unattributed errors and
   for peers not in the table. It hands the user an `IcmpHint` event for
   an entry at most once per `rx.icmp_hint_interval`, carrying the counts
   since that entry's last event; an entry's counts are zeroed only when
   its own `IcmpHint` is queued and carries them, never by point 4's
   report. An `IcmpHint` the queue cannot take (5.11, "The event queue")
   zeroes nothing: its counts stay in the entry and go out with that
   entry's next `IcmpHint` that is queued. An entry
   is freed for a new peer only when it has had no error and holds no
   count for a whole `rx.drop_report_interval`; traffic never clears the
   table. So an error stream at packet rate costs counting and at most
   one event per entry per interval, and every error is carried by
   exactly one `IcmpHint` `[OWN]`. The hint never ends a call,
   never closes or rebinds the socket, never changes the local endpoint
   generation, and never changes the network generation, a fence or a
   trust state. The driver keeps reading after it. Path MTU signals are
   not used: packet sizes are fixed by 5.5, point 8 `[OWN]`. How each
   operating system reports these errors is section 13, Q6.
10. **Order of checks** (specification item 1). Follow 5.4, points 1 to
    8, then 13 and 14 where applicable. Distinguish call 0 before
    lookup. Check the connection before the call and length before
    dispatch. Count the first failure only.

### 5.10 The server role: admission, caps, overload and pause

The wider callback service accepts calls from any address that reaches
the client's port while admission is open (C30, point 1; C31;
ADR 0015). Points 2 to 10 describe the wider Rx acceptor still held by
Q28. The first anonymous read uses points 1 and 11.

1. **Registration.** A service is registered with its service id, the
   security indices it accepts, its request cap (at most
   `rx.in.request_ceiling`) and its reply cap (at most
   `rx.in.reply_ceiling`); a registration over either ceiling is
   refused. The callback service
   accepts only index 0 before rxgk (C31) `[ADR 0004 C31: Working]`. A
   new incoming call for a service id not registered, or with an index
   the service does not accept, is dropped (`no_service`,
   `bad_security_index`) and nothing is sent `[OWN]`. Admission and
   registration are ordered by ADR 0015. Q1, row 8 and Q28 say what may
   be built and where it may run.
2. **Charges.** For first reads use the flat slot charge in point 11.
   The wider acceptor charges `rx.in.conn_charge` per connection and
   `rx.in.call_charge` per call plus the payload bytes it
   holds: its request, in order or held in the window, until the call
   ends and any completed request's effect is recorded, and its reply
   from submission until the reply is acknowledged
   or the call ends (5.7, point 14); each held datagram (point 5) its
   length. Every charge but a held datagram's is made to the peer
   address (its normalised address, any port) and to the total; a held
   datagram's is made to `rx.in.held_bytes` and the total only (point
   5). A charge to the total other than a held datagram's must fit
   `rx.in.total_bytes` less `rx.in.held_bytes`, so the held allowance is
   always free inside the total and a datagram that fits
   `rx.in.held_bytes` always fits the total. Each charge is made before
   the state is created or grown, with checked arithmetic, and is
   released when the state is freed. A reply whose charge does not fit
   is refused at submission (5.7, point 14); it is not an overload, since
   no received datagram waits on it. `rx.in.peer_bytes` covers one call
   at both ceilings with its records (5.2), so a service registered at
   both ceilings can complete its largest call from one peer.
3. **Admission.** For first reads use point 11 and 5.7, point 14.
   In the wider acceptor eligible sequence-1 DATA opens a call and, if
   needed, its connection only after the
   placement, registration and payload checks in 5.4, point 15. Apply
   5.7, point 14 to its channel. A validated higher start that meets
   that point's BUSY conditions follows its BUSY path. Where a higher
   start can acknowledge the previous reply, check admission before
   acknowledging or freeing the previous call.

   When creating a connection, check `rx.in.conns_per_peer_max`. Check
   the service's request cap, `rx.in.peer_bytes`, and the total
   according to point 2 before creating or growing receive state.
   For an incoming call in progress, check the charges only when
   5.7, point 8 would keep or deliver new payload. Duplicate and
   exceeds-window feedback consume no new receive charge.

   For a permitted replacement, use checked arithmetic to test the
   peer and total charges against the state that would remain after
   completing the old call. Release the old charge and charge the
   replacement before creating its state. A successful start admits
   the new call and completes the old one in the same machine
   transition. A refusal leaves the previous call, its charge and
   its queued reply intact.
4. **At a cap: the overload event** (C31, the rate-limit row). A packet
   that point 3 refuses only because of a cap is an **overload**. A
   failed payload or class check takes precedence over every cap and
   cannot hold bytes, queue overload, request pause, or acknowledge
   or complete an older call. Rx records an overload with the peer
   address and hands the user an `Overload`
   event with an id and that source. If `rx.in.overloads_max` events are
   already unconfirmed, the new overload joins one pending event whose
   source is "unknown"; while that event is pending, every further
   overload joins it. An overload of an incoming call that a peer had
   already been admitted for is the same event, and the call keeps the
   bytes it was admitted with.
5. **Hold until confirmed.** The datagram is not discarded when the
   overload is recorded. It is held, charged to `rx.in.held_bytes` and
   the total, under its event's id. It is not charged to its peer
   `[OWN]`: it was held because a cap refused it, often that peer's own,
   and charging it there could only refuse it again. So one source can
   fill the held allowance and cause point 6's pause; the cost is the
   fence that pause raises for every server on the socket. While paused,
   the kernel may drop any server's datagrams, but only after the
   socket's pause generation has risen (point 6; section 8). While held,
   the datagram is not processed further, acknowledged or answered.
   When the user **confirms** an
   event (the callback service confirms only after the suspect epoch of
   the affected servers has advanced, under its own specification),
   every datagram held under it is dropped and counted (`overload_dropped`), and its
   charge released. So the epoch moves before any work is dropped or
   acknowledged (C31, the rate-limit row). A datagram that would not fit
   `rx.in.held_bytes` is not held: it is point 6's. One that does fit
   `rx.in.held_bytes` always fits the total too, since the held
   allowance is kept free inside the total (point 2).
6. **Pause** (the issue's fence; C30, point 1; C31, the rate-limit row).
   When a datagram cannot be held (point 5), the machine tells the
   driver to pause the socket it arrived on, and that datagram joins the
   "unknown source" event of point 4. The driver then:
   - raises that socket's pause generation by 1, itself, with no lock and
     no wait on the user, as an atomic store visible to every thread
     before its next step (5.12, point 5);
   - only then stops reading the socket;
   - and hands the machine a `Paused` notice, from which the machine
     hands the user a `Pause` event naming the socket.
   The unknown-source `Overload` event of point 4 covers both families
   (callbacks.md, 5.6, point 7). On the paused socket, the driver
   generation is a separate fence value, visible before the unread
   interval without waiting for the event. Reachable coverage before
   both edges still needs Q28.
   **Resume.** When confirmations leave at least half of
   `rx.in.held_bytes` free, the machine tells the driver to resume. The
   driver raises the pause generation by 1 again, itself, before its
   first read after the pause, then reads, and the machine hands the
   user a `Resume` event.
   The `Pause` and `Resume` events are for counters and diagnostics
   only; the fence never waits on them. While paused, the machine still
   runs timers and sends.
7. **What is sent to a source with no established connection** (C39,
   point 3; coding standards rule 3; the issue's "unverified source").
   - To a source with no connection at all: nothing. Every packet that
     opens nothing is dropped (5.4, point 7).
   - Type `0x0d` is dropped at 5.4, point 4, for sources with or
     without a connection. It creates no connection or call and earns
     no bytes in a connection's budget. Only `unused_type` is counted
     in the bounded drop counts (5.11) `[OWN]`.
   - To the peer of an incoming connection that is not yet verified: in
     total, at most `rx.unverified_factor` times the bytes received from
     it on that connection, counting each credited datagram's full wire
     length including the header. Queuing a packet takes its length from
     this budget, and removing it before its send gives it back `[OWN]`.
     Credit DATA only when it enters receive state or is classified as
     valid BUSY, duplicate or exceeds-window feedback. Apply the credit
     before checking the reply budget for that feedback. A skipped
     response retains its classification and credit. Every other DATA
     outcome earns no credit, including payload and class refusals,
     rekey, `bad_sequence`, `early_reply`, `after_last` and cap-only
     overload. A held datagram earns no credit on confirmation. Reply
     DATA and PINGs that do not fit wait, at most until the call's
     `rx.in.reply_deadline` (5.7, point 14), and are dropped with the
     call (5.12, point 4); ACK, BUSY and ABORT packets that do not fit
     are skipped, never queued `[OWN]`, so nothing outlives the call or
     connection it answers.
   - **The reachability test** `[X1 "Introduction": UNVERIFIED]`: X1
     recommends a PING and PING-RESPONSE exchange before any response
     larger than the request. When a reply waits on the budget, Rx sends
     the reachability PING of 5.5, point 4: an ACK of reason ping with
     request-ack, N = 0 and no reserved octets or trailers (46 bytes,
     within the budget of any received datagram, which is at least 28
     bytes), at most `rx.verify_pings_max` times per connection. An ACK
     of reason ping response on that connection verifies the peer if it
     passes 5.4, point 12, is accepted under 5.7, point 6, and its ACK
     body serial equals the serial of one of those reachability PINGs.
     The budget then ceases to apply. The caps of points 2 to 6 still
     apply. This comparison uses the ACK body echo (SA25). Header serial
     order and null-class bytes 24–25 are immaterial (5.4, point 10 and
     5.8, point 10). The captured ACK pings used the full ACK form
     `[SA23, SA24, SA25: OBSERVED (12.1 SA23, SA24, SA25)]`. Peer
     acceptance of the 46-byte form remains UNVERIFIED (Q7).
   - The residual: IronAFS allocates serials from 1, so an off-path
     sender that forged the connection can guess the PING's serial
     and verify itself.
     It then gains at most the replies of the calls it is charged for,
     inside its per-peer and total caps (section 8; section 13, Q7).
8. **Incoming call lookup** (ADR 0006, item 9) is the exact call lookup
   of 5.6, point 7, with the direction "client-initiated set".
9. **Receive deadline.** Expire an incomplete request at
   `rx.in.request_deadline` from its first admitted packet, even while
   there is no outgoing call. With idle service the [owner](seams-and-scheduling.md#54-the-rpc-interface)
   raises the [mount count](callbacks.md#the-single-threaded-mount) before
   releasing the incomplete call or its queued packets.
   Count `request_expired` and send nothing. The single-packet
   path retains no incomplete request. The daemon's before-release
   coverage remains open in Q28.
10. **Retirement.** An incoming connection with no live call for
    `rx.in.conn_idle` is retired, every queued send on it is dropped, and
    its connection charge released. A completed request keeps its
   own charge under point 2. A packet for the connection then matches nothing.

11. **First-read limits** `[OWN]`. Admission follows
    [ADR 0015](../adr/0015-callback-admission.md), points 1 to 6.
    Register service 1 and publish its known server addresses on the
    endpoint generation before the first permitted fileserver request
    can leave. On the sponsored path a reply needs open admission and a
    live, still permitted anonymous fileserver call whose request DATA the socket
    actually accepted on that local generation to the exact normalised
    peer address **and UDP port**. An attempted send or `sent_any`
    inferred after an error does not suffice. This condition confers no
    verification or authority. It is a transport eligibility check only;
    no credential, grant or context reference enters the incoming slot.
    The lab mount applies its idle and send rules
    ([first-read-only-mount.md](first-read-only-mount.md), 5.10 and 5.11).

    - **Send budget.** Each answer is at most `rx.unverified_factor`
      times the accepted request's Rx datagram length. The
      sole exception is one 65538 reply of at most 468 octets per
      normalised peer address in any rolling boot-clock second. A later
      question with a new call number can be answered, so one forged
      question does not silence the client towards that server for the
      rest of the connection. A repeat of a number already used stays
      unanswered, also after a failed send or a lost reply, and the read
      can then fail (TC1). Count across ports and admission periods, and
      across endpoints and rebinds in builds that use them, within the run. All replies together are capped at four per such
      second per address and 32 globally. Immediately before the one
      nonblocking send, sample the clock and check admission, generation,
      eligibility and quotas. Use the sponsor on the sponsored path.
      Hold those checks through the socket call. A quota refusal ends the call. At the
      socket attempt, subject to the lab's refusal rule in 5.11 of the
      mount spec, commit the call's wire identity and number as
      the slot's identity and watermark and spend its quotas. An error
      still uses the number and spends the allowances. It ends the call
      without retry.
    - **Clock doubt.** A failed `Clock::sample` or a rise in
      `Stamp.doubt.boot` (seams 5.3, point 2) ends all live first-read
      incoming calls and purges their queued replies without spending.
      Start the wait at the `Stamp` that reports the rise or, on the
      sponsored path, at the first good `Stamp` after a failed sample.
      An idle-service owner follows first mount 5.10, point 3 on failure. Refuse starts and sends
      until one boot-clock second elapses at that same doubt count,
      then remove all older rate entries. Further doubt restarts the
      wait.
    - **Cost of a forged source.** Without a qualifying outgoing call
      to the forged endpoint there is no reply. With one, a 32-octet
      identity question can draw one packet up to 468 octets (14.625
      times, 404 above the ordinary 64-octet budget), using that
      address's identity allowance for the second before the real peer.
      The peer's own question is then refused until the second has
      passed, without using its number, and a repeat is answered. With
      additional valid requests the address can draw at most four packets and
      552 octets in a second (468 + 3 × 28); across all addresses,
      at most 32 packets and 14,976 octets. These are Rx datagram
      lengths including the 28-octet header. A forged start can also
      block the slot until its reply is accepted or its call ends.
      Wire identity changes and ACKs renew no allowance.
    - **State.** Keep one slot per eligible endpoint, with the last
      attempted reply's wire identity and channel watermark, if any,
      and at most one live incoming call. Match that live call by its
      own wire identity and number. On the sponsored path its sponsor is
      one eligible outgoing call. For a new slot take the call with the earliest socket-accepted
      request (machine input order breaks ties). For the next start on
      an existing slot, choose the sponsor on the same outgoing
      connection by that order.
      Apply the start checks in 5.7, point 14 before changing the slot.
      Any call that ends before the socket attempt leaves the committed
      identity and watermark as they were. Free a slot made for that
      call. Rate quotas stay with the address and global table.
    - **Storage.** Charge 1,540 octets (512 + 512 + 48 + 468) to the peer
      address and total when the slot is made. Release the charge when the
      slot is freed. At most `rx.in.conns_per_peer_max` slots per address
      and `rx.identity_bound` total fit point 2's byte caps. One fixed
      rate table has at most 64 address rows and 32 attempt stamps. In a
      good clock era age attempts out at one boot-clock second and remove
      empty rows. Charge the rate table and shared identity template
      inside `rx.in.total_bytes` and test their ceilings with A22.
    - **At a limit.** Drop the candidate and keep only bounded drop
      counts (5.11). No callback work queue, held-overload datagrams,
      pause or receive assembly on this path. No sender creates an
      eligibility record. Check eligibility and validate in place,
      in fixed work per datagram. Bound the reply queue by the slots.
      Follow [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface).
      Socket loss under load still needs proof under ADR 0015, row 3.
    - **Lifetime.** On the sponsored path the end of the sponsor ends
      the incoming call and purges its reply. Keep the slot and watermark
      while that outgoing connection has an eligible call. Rebind, where
      supported, ends all slots on the old generation. Closing under
      ADR 0015 ends all of this period's incoming state and sends
      by its end. A later packet with the old peer numbers has no
      standing from the earlier period. If it passes fresh eligibility,
      it can look like a new start. Q28 and ADR 0015, row 4, require the
      reopening test before reachable use.

    **Mount with idle service.** Use the same wire forms, slot and byte
    caps and attempt quotas. In place of a live sponsor, use the mount's
    current anonymous fileserver connection for the endpoint. It must
    still be permitted on this generation and in this admission period,
    with no send fence such as deferred retirement. Its request DATA must
    have been accepted by the socket to this exact address and port since
    it was opened.
    Bind the slot to that outgoing connection's identity for eligibility
    only. The incoming call keeps its own Rx identity with no credential
    context, grant or token.
    Ending an outgoing call alone leaves the slot eligible. Retirement
    of its connection or end of its period or generation purges the slot
    and queued reply. The same forged-source cost and caps apply at
    any time while the connection is eligible.

    Inside the owner's send guard take one full `Clock::sample()`.
    Apply the mount count first. Use that stamp for both roles' ticks,
    doubt, reply deadline and socket gap. Apply cancellation and
    retirement. Check stop, cutoff, Open admission, live incoming identity,
    outgoing eligibility, destination and quotas. Hold the guard through
    the nonblocking attempt without a wait or other input.
    Refusal discards the reply and spends nothing. A full socket
    (`WouldBlock`) or any socket error at the attempt spends the number
    and quotas, ends the call and drops the reply. There is no repeat or
    wait for a writable socket; the first-DATA retry of 5.12 does not
    apply. Use a post-attempt sample before the next action. Apply the
    received break or reset before the attempt or purge, even in Closing.

### 5.11 Counters and events

Rx hands these to its user, which emits them through the event catalogue
(ADR 0004, O1) and shows them in diagnostics (O12). Rx writes no log
itself. Catalogue ids are assigned in the catalogue, not here `[OWN]`.
The late-hand-off event and counter belong to the driver (5.12, point 4).
The outgoing machine keeps a saturating `u64` counter of request
retransmissions (`request_retransmits`), incremented once at the socket
attempt of each request DATA 1 retransmission regardless of result
(zero for purged, cleared or pre-attempt refused resends) `[OWN]`.
No event carries a byte of a payload, a code from a packet other than an
ABORT's, or any key material.

| Event | Carries | When |
|---|---|---|
| `DropCounts` | In process, `sources` is a list of up to `rx.drop_table_entries` rows containing the private `source` address, `counts` and `flooding`. In the exported projection each row carries its one-based position in `sources`, `counts` and `flooding`. Both forms carry one `aggregate` with `counts` and `flooding`. | At most one report attempt per `rx.drop_report_interval`, when at least one pending count is nonzero. An attempt can enqueue a new event, merge into the queued event or be deferred. |
| `AbortReceived` | connection, call, first code, last code, `eligible`, `sent_any` (true on outgoing calls), repeat count | a matching call-level ABORT, subject to 5.9, points 1 and 6 |
| `AbortHint` | connection, first code, last code, `eligible`, repeat count | a matching call-0 ABORT on an outgoing connection (5.9, point 2) |
| `BusyDeferred` | connection, latest call, its total deferral, repeat count | an accepted BUSY (5.9, point 7) |
| `ChallengeReceived` | connection | a CHALLENGE that passed 5.9, point 3's checks up to and including the class's RESPONSE; never on a null-class connection, whose class refuses every CHALLENGE |
| `RekeyRequested` | connection, repeat count | 5.8, point 6 |
| `IcmpHint` | family, peer address or "unattributed", counts by kind since the entry's last queued event | 5.9, point 9, at most once per `rx.icmp_hint_interval` per entry |
| `EventsDropped` | per kind, the events not queued because the queue was full, and the `DropCounts` and `IcmpHint` events deferred | 5.11, "The event queue" |
| `Overload` | event id, source or "unknown", count of overloads under it | 5.10, point 4 |
| `Pause`, `Resume` | address family, the latest local endpoint generation, the latest of the two, the number of each since the user last took the slot | 5.10, point 6 |
| `IdentityExhausted` | the reason: redraws or bound; repeat count | 5.6, point 1 |
| `Diagnostic` | connection, `service_mismatch` or `security_index_mismatch`, repeat count | 5.4, point 8: every mismatch is counted, and an event is made at most once per connection and reason per `rx.drop_report_interval` |

A repeat count is the number of events merged into the first, 0 when
none was.

1. **Fields and reason slots.** `source` is the typed IP address used as
   the private key in drop accounting. For §5.9, point 4, it is the
   normalized source address. Ports, receiving sockets and endpoint
   generations are outside this key. Each `counts` vector has the
   following 32 `u64` slots in the listed order. The same vector is used
   per source and for the aggregate. Duplicate and exceeds-window in
   5.7, point 8 name ACK feedback reasons. Each contributes zero to the
   ordinary drop counts, including when the send budget causes the
   response to be skipped. Giving each existing named drop reason one
   slot fixes both membership and size. `[OWN]`

   | Slots | Producer | Reasons in order |
   |---|---|---|
   | 1–8 | §5.4, points 1, 3–6 | `too_long`, `too_short`, `mapped_source`, `bad_source`, `unknown_type`, `unused_type`, `bad_context`, `jumbo` |
   | 9–14 | §5.4, points 7, 12–14 | `unmatched`, `ack_short`, `ack_trailer_count`, `abort_length`, `busy_length`, `ackall_length` |
   | 15–20 | §5.4, point 15 | `bad_sequence`, `stale_call`, `no_service`, `bad_security_index`, `data_too_long`, `empty_data` |
   | 21 | §5.5, point 9 | `encode_refused` |
   | 22–27 | §5.7, points 4, 6, 8 and 14 | `early_reply`, `ack_backwards`, `ack_invalid`, `after_last`, `reply_refused`, `reply_expired` |
   | 28–29 | §5.8, points 5, 6 and 10, and §5.9, point 3 | `class_reject`, `challenge_refused` |
   | 30 | §5.9, point 4 | `over_rate` |
   | 31–32 | §5.10, points 5 and 9 | `overload_dropped`, `request_expired` |

   A producer that uses a reason listed elsewhere uses that same slot.
   The §5.4 point 8 mismatches use `Diagnostic`. Neither null-class
   bytes 24–25 nor header serial order is a drop reason. `flooding` is a
   Boolean equal to `counts.over_rate > 0` in each row, including the
   aggregate. Ordinary aggregate drops contribute only their reason
   counts. A true aggregate marker records that at least one classified
   `over_rate` drop was folded into the aggregate. The Boolean adds zero
   to the totals. `[OWN]`

2. **Snapshot, reset and quiet entries.** A report tick closes one
   `rx.drop_report_interval`. For reclamation, the interval runs from
   immediately after the previous tick through the current tick’s
   snapshot, or from machine start for the first tick. At **every**
   tick, free each entry whose pending counts stayed zero throughout
   that interval. Determine eligibility before clearing any counts at
   the current tick. An entry carrying a deferred nonzero count remains
   occupied even if it received no new traffic during that interval.
   This lets a quiet source release its slot after one interval while
   preserving every pending count. `[OWN]`

   A fresh report takes every source with a pending count, in table-slot
   order, and the aggregate. A successful enqueue or merge transfers and
   clears those pending counts together, including `over_rate`, and
   keeps the counted entries assigned. A deferred attempt clears no
   count. An empty tick reclaims quiet entries and emits no event.
   Reporting does not restart or advance an occupied entry’s one-second
   rate state. Freeing an entry discards its rate state so a reused slot
   starts fresh. `[OWN]`

3. **Lifetime.** The marker lives in the pending count until transfer
   and in the queued report until the user takes it. A dequeue consumes
   the queued event. Counts accrued since its last transfer stay pending
   for a later tick. A later fresh report can show the same source
   unmarked if its new counts include no `over_rate`. These records are
   in memory and expire with the Rx machine. `[OWN]`

4. **Byte bound.** The maximum in-process field size is
   **70 403 bytes**. The row count takes two bytes. Each of 256 source
   rows takes up to `1 + 16 + 32 × 8 + 1 = 274` bytes for family,
   address, counts and Boolean. The aggregate takes `32 × 8 + 1 = 257`
   bytes. The total is `2 + 256 × 274 + 257`. These widths account for
   local event data. Charge the complete representation, including
   backing capacity, padding and queue bookkeeping, against
   `rx.drop_report_bytes_max` and `rx.event_queue_bytes` before
   allocating or enqueueing a fresh report. A merge keeps the queued
   shape and charge. `[OWN]`

5. **Observability.** Keep `source` inside the process for counting and
   address matching. When projecting `sources[i]` from zero-based
   position `i`, export the row number `i + 1`, its counts and its
   Boolean. Omit the private `source` field. The aggregate has no source
   or row number. A merge preserves positions, and each row number has
   meaning only within its report. This gives the reader a way to
   associate a marker with its counts without publishing an address or
   providing a cross-report identifier. `[OWN]`

   Apply that projection to the catalogue event, administrator
   diagnostics, logs, traces and support bundles. Omit raw addresses,
   ports, hostnames, cell names and connection identifiers. These
   machine-wide counters are visible in the administrator’s projection.
   Use the catalogue’s typed fields and normal ingress and redaction
   path. `[ADR 0004 O1, O3, O6, O12: Working]`
   `[ADR 0004 O5, O16: Firm]`

**The event queue** (C39, point 3) `[OWN]`. Events wait for the user in
one queue, bounded in bytes however fast a peer can make events. Call
outcomes (section 7) never pass through it: each is returned with its
call, so an event the queue does not hold never loses an outcome.

1. **Reserved slots**, never refused and outside
   `rx.event_queue_bytes`: one per pending overload event id (at most
   `rx.in.overloads_max` + 1, 5.10, point 4); one per address family for
   its pause state; one for `EventsDropped`; and, for each outgoing
   connection, one for its `AbortHint` and one for its `AbortReceived`.
   Those two carry the `eligible` flag on which ADR 0006 D1.6's move to
   bounded revalidation depends (5.9, points 1 and 2), so neither is
   ever lost. An outgoing connection whose ABORT event waits untaken
   keeps its identity reserved, counted against `rx.identity_bound`,
   until the user takes it (5.6, point 2), so these slots are at most
   2 × `rx.identity_bound`; a user that never takes them makes new opens
   fail with `IdentityExhausted`, never an unbounded queue.
2. **Merging.** An event is merged into one already queued of the same
   kind and key, as the table below says; a merged event keeps the place
   of the first. The key of a call-level event is its connection, never
   its call, because a peer chooses call numbers and can open and end
   calls cheaply.
3. **Capacity.** Every other queued event counts its size against
   `rx.event_queue_bytes`; a merge changes values in place and never
   adds to the size. An event that would pass the bound is not queued:
   it is counted under its kind in the `EventsDropped` slot. A deferred
   `DropCounts` retains its pending counts and their markers for the
   next report tick. A deferred `IcmpHint` retains its counts for its
   next attempt under §5.9, point 9. `EventsDropped` counts each
   deferral under its event kind. `[OWN]` An `AbortReceived`
   on an incoming connection is ordinary: it changes nothing but
   counters (5.9, point 6). Rx never waits on the user and never
   allocates past the bound for an event.
4. **Failing closed.** An event not queued never makes Rx send anything.
   A `ChallengeReceived` not queued means no RESPONSE is sent for that
   CHALLENGE (5.9, point 3); the peer challenges again.

| Kind | Key | Merge |
|---|---|---|
| `DropCounts` | none | Add counts reason by reason to the queued row with the same private source address. Fold each incoming row with no match into the queued aggregate. Add the incoming aggregate once. Preserve queued row membership and order. Folding a marked row contributes its `over_rate` count and thus sets `aggregate.flooding`. A reused table slot matches only by address. `[OWN]` |
| `AbortReceived` | connection (a reserved slot on an outgoing connection) | the first event's call, code, `eligible` and `sent_any` are kept; a repeat count rises by 1, and the last code is kept beside the first |
| `AbortHint` | connection (a reserved slot) | the first code is kept; a repeat count rises by 1, and the last code is kept beside the first |
| `BusyDeferred` | connection | the latest call and its total deferral replace the earlier; a repeat count rises by 1 |
| `ChallengeReceived` | connection | one per connection; Rx keeps only the latest CHALLENGE's RESPONSE for it, so the user's one answer covers it |
| `RekeyRequested` | connection | one per connection; a repeat count rises by 1 |
| `IcmpHint` | family and peer address, or "unattributed" | counts added by kind |
| `Overload` | event id (reserved slot) | never merged into another id's; a further overload under the same id adds to its count (5.10, point 4) |
| `Pause`, `Resume` | address family (reserved slot) | the slot keeps the latest of the two, its local endpoint generation, and the number of each since the user last took it |
| `IdentityExhausted` | the reason | a repeat count rises by 1 |
| `Diagnostic` | connection and reason | a repeat count rises by 1 |
| `EventsDropped` | none (reserved slot) | counts added by kind |

### 5.12 The machine and the driver

1. **Sockets.** The driver (`ironafs-net`) owns one UDP socket per
   address family (C30, point 1) and the `rx` thread (C30, point 2). The
   IPv6 socket carries IPv6 only; how that is set on each system is
   section 13, Q6.
2. **Receive.** The driver reads each datagram into a buffer of
   `rx.packet_max` + 1 bytes and hands the machine the bytes, the
   receiving local endpoint, the peer endpoint and a stamp (point 6)
   taken when it was read. A datagram whose stamp failed is not handed
   over: point 6 says what is. For the first-read owner apply the
   [packet rule](callbacks.md#which-datagrams-raise-the-count) here,
   before size, source, routing, connection lookup, feedback or discard.
   A receive that fills the `rx.packet_max` + 1 buffer is over the
   cap, including a longer datagram cut to that length. Its prefix
   holds octet 20. Truncation before type is a stand-in case. On the
   single-threaded idle path also apply the
   [loss and clock rules](callbacks.md#the-single-threaded-mount),
   including on failed samples and in the last drain.
3. **Loop.** The `rx` thread repeats: read at most `rx.read_batch`
   datagrams that are ready, without waiting past the machine's next
   timer; hand each to the machine; run the machine's timers; perform
   the machine's actions. It takes no cache lock (C30, point 2).
   The inputs are datagrams, the user's actions and timer steps; the last
   two are stamped as they are handed over. The machine takes one input
   at a time, from whichever socket or user, in the order in which their
   stamps were taken, or failed `[OWN]`. A deadline does not wait for
   the timer step: each input's stamp ends first what it ends (5.7,
   point 12). Each read can add at most one outgoing ACK. The timer
   step can add at most one ACK for each live outgoing call. For the
   first-read owner's queue and wire byte bounds see section 6, point 11.
4. **Sends and the permit generation** (N7, point 5; for incoming
   connections ADR 0015, point 6, instead). Every send action
   names its connection, its call where the packet belongs to one, and
   that connection's permit generation when the machine built it. The
   user raises it only by fencing or closing the connection, and does so
   whenever the credential generation or a fence that N7's predicate
   applies to the connection changes (N7, points 2 and 5; ADR 0006 D1.3:
   Firm). Check and send are one step under the connection's send lock
   ([seams specification](seams-and-scheduling.md), 5.4, point 4). In one
   hold the driver compares the action's generation with the current one,
   discards the datagram if they differ, and otherwise makes the
   non-blocking send. The user raises the generation
   in a hold of the same lock. So once the raise returns, the socket accepts
   no packet of the connection, a RESPONSE (5.9, point 3), a retransmission and a
   retry included. One accepted before may still reach the wire later
   `[OWN]`. When the user fences a connection, the machine also drops
   every queued send on it. The driver applies the [seams
   specification](seams-and-scheduling.md), 5.4, point 4, before and
   after acceptance of a call's first packet and on a fresh sample just
   before recording `Completed` or `Aborted`. Whenever the driver settles
   a call for the caller, it ends the call in the machine in the same
   step, before any other queued action. A live call ends `Cancelled`
   with its actual `sent_any` and no ABORT. If the call already ended,
   nothing changes. The driver's verdict is final whatever the machine
   reports. First sends of DATA are accepted by the socket in sequence
   order without gaps. On the `rx` thread, the return from a first send
   of DATA tells the machine whether the socket accepted the datagram.
   Only acceptance advances `S` to the sequence plus one. Acceptance of
   request DATA 1 sets `sent_any` before settlement. For an on-time
   hand-off the driver supplies the awake instant of `post` as the
   acceptance time `[OWN]`. Neither the return nor settlement is a
   machine input (point 3). When a settlement ends a live call, or a
   clock sample of the driver fails or raises doubt, a timer step is due
   at once. The earliest waiting start takes a freed channel on the next
   stamped input, after 5.7, point 12 and before any newer start `[OWN]`.
   With one owner, its order excludes other actions from the permit
   check, hand-off, retry and verdict steps. The owner orders abandon,
   cancel, fence and close with those steps. A request
   to raise a permit, fence or close takes effect when the owner applies
   it. The request returns only after that step.

   For Q1 outgoing calls `[OWN]`, a prepared send must be resolved
   before the machine takes another input. A refused first request or
   guard-refused retransmission ends a still-live call as `Cancelled`
   (or by the winning end in [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface)),
   with `sent_any` already true on a retransmission. A refused ACK
   drops that ACK. An on-time accepted or uncertain first request sets
   `sent_any` and `S = 2`, admits matching input, arms T, and if
   eligible retains its request bytes (independent of `sent_any`) and
   arms the awake resend timer until receipt meets our stop rule (5.7,
   point 11) or the call ends. A definite `WouldBlock` or refusal does
   none of these. If either first-send bracket sample is missing, in
   doubt or at or past deadline, the machine counts it late and ends
   the call as `DeadlineExceeded`. A pre sample later than the post
   sample on the awake clock or on the call's deadline clock is a clock
   failure. A request retransmission follows the guard order in
   [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface),
   gets one socket attempt with no same-hold repeat, treats
   `WouldBlock`, error and interruption as lost (non-`WouldBlock` error
   counts one hint), rearms once from the valid post-attempt awake
   sample, and leaves `first_sent`, T and callback eligibility
   unchanged. A missing bracket sample, missing retransmission sample
   or missing blocked-send stamp also ends other live calls as a clock
   fault. The owner uses Cancel to end a call it has already settled.
   Before returning a handed timeout, deadline or cancel, or any other
   handed failure covered by Q1, row 2, the owner closes the
   connection. For the first mount's optional kind call, apply that
   row's deferred retirement rule.

   **What a send returns** `[OWN]`. Incoming answers under 5.10,
   point 11 and Q1 single-packet request DATA 1 retransmissions under
   5.7, point 11 each get one socket attempt with no same-hold repeat.
   For the other sends:
   - On "would block", only a first send of DATA stays queued, one
     per sequence in the call's send window (section 6, point 2), with
     one live call per channel (5.6, point 3) and bounded connections (5.2).
     A retransmission, ACK, PING, BUSY, ABORT or RESPONSE is dropped as
     if lost on the wire. A dropped ACK leaves its queuing effects in
     force (5.7, point 16, rules 2 and 3). The first DATA retry runs
     when the socket reports writable or after `rx.rto_initial`,
     whichever comes first. After each further consecutive "would block"
     for that packet, wait from the failed send's awake instant, starting
     at `rx.rto_initial` and doubling up to `rx.rto_max`, even if the
     socket reports writable at once.
     Before retrying, run a stamped timer step, then rebuild and seal
     with a fresh serial and check the send again.
   - On any other error, send the same bytes once more in the same hold.
     If the second is not accepted either, "would block" included, count
     the packet as handed and lost to err on the safe side for the
     caller's outcome, and let Q6's measurement decide whether an error
     drain is needed. For a call's first packet, sample
     `post` after the last send returns. Each error other than "would
     block" from either send is a hint (5.9, point 9).

   The direct lab mount follows its own checks and refusal outcomes at
   every attempt, including repeats
   ([first-read-only-mount.md](first-read-only-mount.md#511-where-it-may-run), 5.11).

   **A call's queued sends end with it** `[OWN]`. Actions wait until the
   driver performs them at the end of a loop (point 3), so a send built
   earlier in a batch could otherwise leave after a later datagram of
   the same batch ended its call. When a call ends, by any outcome or by
   an incoming ABORT (5.9, point 6), the machine removes every queued
   DATA packet and PING of that call, first sends and retransmissions
   alike, before it returns; and it never builds one for a call that has
   ended. For an outgoing call 5.7, point 16, rules 5 and 7 say what
   else is removed and what may still leave. An incoming call under the
   wider rules (Q28) also loses its queued ACKs; only the ABORT of 5.7,
   point 15 may be built as it ends. First-read sends follow 5.7, point 14
   and 5.10, point 11. So no request DATA of a call is accepted by the
   socket after the call ended with `Aborted` or `Timeout` (ADR 0006
   D1.5: Firm), and no reply DATA after a matching incoming ABORT (ADR
   0006 D1.8: Firm).
5. **The pause generation** of each socket is a 64-bit counter in the
   driver, readable by any thread with no lock, written only by the `rx`
   thread. A raise is a sequentially consistent store, made before the
   thread's next read decision. It starts at 0 and only rises; an odd
   value means "paused". The callback service's serve path reads it on
   every serve (its specification).
6. **Time and randomness.** The driver supplies point 4's acceptance
   time and, with each input, a stamp or notice of its absence and an
   `Rng` for identity draws and keepalive call numbers (C3, point 1; coding
   standards rule 7). The stamp and a call's deadline are the `Stamp`
   and the `Deadline` of the [seams
   specification](seams-and-scheduling.md), 5.3, point 1. The machine
   reports the next instant it waits for on each clock.
   - **Which clock.** A call's deadline is on the clock on which its
     user set it. R (5.6, point 2) and the first-read send budget and
     clock-doubt wait (5.10, point 11) use the boot clock, as does
     `rx.in.reply_deadline` for a mount with idle service. Other times
     use the awake clock, as the seams
     specification, 5.4, point 3, has it for Rx's timers `[OWN]`.
   - **When a deadline has come.** When its instant is at or before the
     stamp's on its clock, or when the stamp's doubt count for that
     clock is above the one the deadline latched (seams specification,
     5.3, points 2 and 4). So a failed read between two inputs ends
     every call started before it, and a monotonic clock that went back
     ends those whose deadline is on the boot clock. For first-read
     incoming calls apply 5.10, point 11's clock-doubt rule before
     processing the input or attempting a send.
   - **No stamp** `[OWN]`, from C37, point 5. When sampling an input
     fails, the driver hands over an input that says so: alone, in place
     of a datagram or a timer step, or with a user's action. The machine
     takes every deadline as come and ends every outgoing call in the
     order of 5.7, point 12: those that this input closes or cancels end
     `Fenced` or `Cancelled`, all others `DeadlineExceeded`, a start
     that this input asks for included. The rest of a user's action acts
     as always. No timer runs, and a time that would count from this
     input, such as R, counts from the next stamp. The datagram is lost,
     as on the network. For incoming calls see 5.10, point 11 and Q28.
   - **The cause.** So `DeadlineExceeded` also covers a clock that
     failed or went back. Subject to point 4, the driver reports that
     cause, `ClockFailed`, to the caller (seams specification, 5.4,
     points 2 and 4).
7. **Local endpoint generation.** When the driver binds a family's socket
   again, it raises that family's local endpoint generation and tells the
   machine. Connections on the old generation stop matching packets
   (5.6, point 6). Their calls keep their own timers.

## 6. Arithmetic

Every value read from a packet is untrusted (coding standards rule 2).

1. **DATA sequences.** Read DATA sequence as an unsigned 32-bit integer.
   Within each direction of each call, the first DATA sequence is 1, and
   each new packet takes the next integer. Retransmission uses the
   original sequence. The receive cursor `E` starts at 1. Between
   datagrams, `E` is the first missing sequence. All sequences below `E`
   have entered the contiguous receive stream, and any accepted DATA
   still held in the window has sequence greater than `E`. A slot at `E`
   can be occupied transiently while point 8 of 5.7 drains a contiguous
   run in the same receive transition. Sequence 0 on a matched call
   takes `bad_sequence` at 5.4, point 15. Compare other sequences in
   ordinary unsigned numeric order. For a sequence `s ≥ E`, the
   receive-window offset is `u64(s) − u64(E)`. The window includes
   offsets 0 through `rx.recv_window − 1`, currently 0 through 31. Use
   checked, nonwrapping arithmetic to advance cursors and calculate
   bounds. The per-direction byte cap is at most
   `rx.call.bytes_ceiling`, 2³¹ − 1 bytes under 5.2. Each non-final
   packet consumes at least one byte, and at most one final packet can
   be empty. The largest possible contiguous DATA sequence is therefore
   2³¹. Its successor is at most 2³¹ + 1, and the last slot in the
   32-packet window is at most `E + 31 ≤ 2³¹ + 32`. Both fit in 32 bits.
   This gives the call an unambiguous order without a wrap boundary
   `[OWN]`. Peer behaviour at sequence limits remains open (Q18).
2. **ACK ranges.** On each new call, initialise the transmit cursors `A`
   and `S` to 1. `A` is the first sequence that has not been
   cumulatively acknowledged. `S` is one past the contiguous prefix of
   DATA whose first send was accepted or uncertain under 5.12, point 4;
   a definite `WouldBlock` or refusal leaves `S` unchanged. Thus
   `1 ≤ A ≤ S`, and the sent sequences are exactly `1 ≤ s < S`,
   including sequences whose buffers have been released. Allocating a sequence,
   building a datagram or queuing a send leaves `S` unchanged. A
   retransmission also leaves `S` unchanged. A new first send must have
   `0 ≤ s − A < rx.send_window_max`, currently 255, in addition to the
   flow-control limits in 5.7, point 11. This keeps the outstanding
   sequence span within the interpreted SACK table `[OWN]`. Read the ACK
   body’s first packet `F` as an unsigned 32-bit integer and compare it
   directly with `A` and `S`. For an interpreted octet at offset `i`,
   compute `u64(F) + u64(i)` with checked, nonwrapping addition and use
   that value for range comparisons before any buffer access. This
   prevents an ACK from naming unsent DATA through arithmetic wrap
   `[OWN]`.
3. **ACK lengths.** After the datagram cap and 28-byte header checks,
   obtain the body with a checked slice. Require `body_len ≥ 18` before
   reading `N` at body offset 17 with checked byte access. Use `usize`
   for byte offsets and lengths, widening unsigned octet counts
   losslessly. Use checked addition to form `table_end = 18 + N` and
   check it against `body_len` before taking the SACK slice. Form
   `trailer_start = table_end + 3` with checked addition. For a plain
   ACK shorter than that offset, return absent trailers. For an extended
   ACK shorter than that offset, drop `ack_short` before accessing
   `table_end + 1`. Form the count offset with checked addition and use
   checked byte access.

   Once `trailer_start ≤ body_len`, compute the remaining bytes by
   checked subtraction. For an extended ACK, check `C ≤ 4` before using
   checked multiplication for `4 × C`. Compare that product with the
   remaining bytes before reading any word. For a plain ACK, divide the
   remaining bytes by four, rounding down, and cap the resulting number
   of words at four. In either form, use checked multiplication and
   addition to form the end of the word slice and ensure it is at most
   `body_len` before taking the slice. Read only complete four-byte
   groups, with no alignment requirement. An arithmetic or slice failure
   in these ACK length checks takes `ack_short`. Apply the count-bound
   precedence from 5.4, point 12 `[OWN]`.
4. **Serials** allocated by IronAFS wrap to 1, skipping 0 (5.6, point 4).
   The increment is explicit. Receive order uses sequence (5.4, point 10).
5. **Call numbers** are compared as unsigned 32-bit values after the
   range check of 5.6, point 3; the increment by 1 is checked against
   2³¹ − 1.
6. **Charges and budgets** (5.10) use checked addition and subtraction on
   `u64`; an overflow is treated as over the cap.
7. **Time.** Deadlines and timers use the checked instant arithmetic of
   C37's types; a deadline that cannot be represented fails the call
   start with `DeadlineInvalid`. RTT values are whole microseconds in
   `u64` with checked arithmetic; a sample whose arithmetic overflows is
   discarded.
8. **Trailer values** are clamped as 5.7, point 7 states (clamping is
   the defined reading there).
9. **Drop counts.** Increment and merge the `u64` counters of §5.11 with
   saturation at `u64::MAX`. A saturated value means at least that many
   drops. Saturation keeps prolonged deferral from wrapping a nonzero
   count or clearing a marker. Sizing and queue charge calculations use
   checked arithmetic. `[OWN]`
10. **Outgoing reply ACKs** `[OWN]`. The queued first-packet baseline
    never exceeds `E`. Use checked, nonwrapping subtraction for the
    advance in 5.7, point 16, rule 2.

    For `n` DATA packets received once, at most `n` ACKs report their
    progress. Charge an immediate ACK to its datagram. Charge a timer
    ACK to the datagram that armed it. That datagram drew no immediate
    ACK, and any intervening queued ACK disarms the timer. PING responses
    and locally timed PINGs follow 5.7, point 16.

    For an in-order reply with no timer ACKs or other ACK traffic, the
    bound with request-ack clear throughout is `ceil(n / 2)`. Each
    pace ACK covers two new packets. The last ACK can cover just one.
    With request-ack on `r` non-final packets the bound is
    `min(n, floor((n + r + 1) / 2))`. Only the `r` requested ACKs and
    the last ACK can cover a single packet. The flag on the final
    packet changes its reason. A paused reply can reach the general
    bound even with request-ack clear. The cases in 10.5 give counts.
11. **First-read outgoing ACK queue** `[OWN]`. A send drain can have
    at most `rx.read_batch` ACKs from reads and one from a timer for
    the direct owner's one active call. At 65 Rx octets per ACK (5.5,
    point 4), this is at most 65 ACKs and 4,225 octets of ACK datagrams.
    The machine's queue ceiling is `rx.read_batch + rx.identity_bound`,
    or 4,160 ACKs. This also covers a machine with one live call per
    outgoing connection and a timer ACK due on each. The queue holds
    at most 270,400 octets of encoded ACKs, plus record overhead. The
    machine refuses further reads after `rx.read_batch` reads. The
    [direct owner's drain](seams-and-scheduling.md#54-the-rpc-interface)
    ends when no ACK or retransmission remains. It resets even a partial
    count to zero regardless of waiting first DATA or replies.
    Apply 5.12, point 4 to each send attempt. With one
    permitted repeat per ACK after an OS send error, the direct owner's
    drain makes at most 130 ACK attempts, or 8,450 octets attempted.
    For eligible single-packet request DATA 1 retransmissions (5.7,
    point 11), each resend gets one socket attempt with no same-hold
    repeat. One drain of the direct owner adds at most 1 resend attempt
    (1,444 octets). Across one 20 s call, request DATA 1 has at most 5
    logical sends: 1 first send (under its own rules) plus 4 resend
    attempts at 1, 3, 7 and 15 s (at most 7,220 logical octets; 4
    resend attempts = 5,776 octets; without first-send `WouldBlock`, at
    most 6 socket attempts = 8,664 octets). A 60 s silent call has at
    most 9 logical sends (1 first + 8 resend attempts through 55 s:
    12,996 logical octets; 8 resend attempts = 11,552 octets; at most
    10 attempts without first-send `WouldBlock`, 14,440 octets). A
    120 s call with answered PINGs and no sequence-1 receipt has at
    most 15 logical sends (1 first + 14 resend attempts through 115 s:
    21,660 logical octets; 14 resend attempts = 20,216 octets; at most
    16 attempts without first-send `WouldBlock`, 23,104 octets).
    Blocked first-send attempts follow the first-send retry rule.
    Across serial calls sharing a 20 s deadline, at most 19 resend
    attempts fit (27,436 octets); across a 90 s lab sending mark, at
    most 89 (128,516 octets).
    The incoming reply quotas in 5.10, point 11 apply to the separate
    acceptor queue.

## 7. Errors and failure

1. **Ordinary receive validation drops** update only their bounded
   drop count (5.11). Allocation limits are in 5.4, point 16 and 5.8,
   point 5. Explicit feedback, rekey and overload outcomes follow
   5.7, 5.8 and 5.10 respectively.
2. **The machine's call outcomes**, a closed set `[OWN]`. Tests assert
   the exact kind (coding standards rule 15):

   | Outcome | When | Carries |
   |---|---|---|
   | `Completed` | 5.7, point 5 | reply bytes, class and level, receiving local endpoint |
   | `Aborted` | 5.9, point 1, eligible connection | code, `sent_any` true |
   | `Timeout` | 5.7, point 12 | `sent_any` true |
   | `DeadlineExceeded` | the call's deadline has come (5.7, point 12) | `sent_any` |
   | `KeyExhausted` | 5.8, point 7 | `sent_any` |
   | `Fenced` | a fence or close input ended the call | `sent_any` |
   | `Cancelled` | the user cancelled the call or the driver ended it (5.12, point 4) | `sent_any` |
   | `ReplyTooLarge` | 5.7, point 5 | `sent_any` |
   | `ProtocolViolation` | the machine's own encoder refused a packet (5.5, point 9), or the first-read machine could not queue the call's ACK (section 6, point 11) | `sent_any` |
   | `IdentityExhausted` | 5.6, point 1 (an open, not a call) | the reason |
   | `StartRefused` | a keepalive start on a connection with no unused channel (5.6, point 3), or a start that section 13, Q1, rows 2 and 3 keep out; nothing was sent | none |
   | `DeadlineInvalid` | section 6, point 7 | none |

3. **No content in errors** `[OWN]`, from coding standards rule 8: an
   outcome carries no payload byte and no field of a packet other than
   an ABORT's code. Errors from the class carry what the class's own
   specification allows.
4. **No panic** is reachable from any datagram or any sequence of
   datagrams (coding standards rule 1).
5. **Fail closed.** A packet that cannot be placed changes nothing. A
   connection that cannot get a usable identity is not opened. A
   RESPONSE that cannot be shown permitted at send time is not sent.

## 8. Security

Who can send the bytes Rx decodes: every server the client calls; any
host that can reach the client's UDP port, for the callback service; and
anyone who can forge a source address (off the path) or see the traffic
(on the path) (ADR 0006, Context; O23 as ADR 0006 supersedes it).
For the callback port, [ADR 0015](../adr/0015-callback-admission.md) partly
supersedes O23 and decides when the port answers: its residuals for a
network attacker, a hostile fileserver and another local user hold where
this section differs.

| Threat | What stops it |
|---|---|
| Ending calls with forged ABORTs from off the path | the full call lookup (5.9, point 1; 5.6, points 6 and 7); 61 random bits of wire identity per connection (5.6, point 1); only eligible connections end a call (5.9, point 1) |
| Ending calls from on the path | not stopped: a denial of service bounded by ADR 0006 D1.5 and D1.6, the residual O23 records; a mutation's outcome becomes unknown, never lost or repeated, because Rx never starts a replacement call (5.7, point 13) |
| Killing a connection with a call-0 ABORT | a hint only (5.9, point 2) |
| Stalling a call with BUSY | only before acceptance, capped deferral inside the deadline (5.9, point 7) |
| Drawing RESPONSEs to a victim, or a RESPONSE after a fence | only to the connection's own peer, after an identity match, rate limited, and checked against the permit generation at send time (5.9, point 3; 5.12, point 4) |
| Using the client as a reflector or amplifier | no reply to unmatched packets that open nothing (5.4, point 7; 5.9, point 4); at most twice the bytes received to an unverified peer (5.10, point 7), with the single first-read identity exception and absolute caps in 5.10, point 11; early silent drop for types 8 to 13 (5.4, point 4) |
| Forged or hostile DATA on a live outgoing call | Require the call and endpoint match and the DATA checks (5.4). Each accepted datagram can account for at most one ACK, including timer ACKs (section 6, point 10). Each first-read ACK is 65 Rx octets, even for a shorter DATA datagram. The wider outgoing form is bounded by 5.5, point 4. First-read duplicates and exceeds-window DATA draw no ACK. Send attempts follow 5.12, point 4. |
| Exhausting memory with new connections or calls | per-peer and total byte caps, a per-peer connection limit, all checked before state is made (5.10, points 2 and 3); the identity bound (5.6, point 1) |
| Exhausting memory with large requests or replies | outgoing calls use caps and the receive window (5.2 and 5.7). Incoming calls use the service caps and either the flat slot charge (first read, 5.10, point 11) or request and reply byte charges (wider acceptor, 5.10, points 1 and 2) |
| Holding reply state by withholding ACKs | `rx.in.reply_deadline` or earlier loss of eligibility drops the call and its queued sends. The flat charge ends with the slot (5.7, point 14; 5.10, point 11; 5.12, point 4) |
| Filling the held allowance from one source | not stopped: held datagrams are charged to the held allowance and the total, not to their peer (5.10, point 5), so one source can cause a pause. The cost is the pause's fence for every server on the socket, which the callback service sees and revalidates. While paused the kernel may drop any server's datagrams, undetected by Rx (the row below), after the socket's pause generation has risen (5.10, point 6) |
| Flooding the user with events | a queue bounded by `rx.event_queue_bytes` plus fixed reserved slots; call-level events keyed by connection, not call; events past the bound counted, never queued (5.11, "The event queue"); ICMP and socket errors at most one event per entry per `rx.icmp_hint_interval` (5.9, point 9) |
| Hiding dropped breaks from the callback service | the overload event and hold until confirmation (5.10, points 4 and 5); the pause generation, raised before reading stops (5.10, point 6). A start dropped under 5.7, point 14 and a request that ends incomplete (5.10, point 9) raise no event. How cached data is fenced after a loss is open: section 13, Q28 |
| Breaks lost in the kernel during a flood, without a pause | not detected by Rx in this version: the operating system's own drop counters are not read (section 13, Q6). C32 bounds the effect: trust lapses when keepalive replies stop arriving |
| Starving live calls with unmatched traffic | bounded work per packet, no allocation, bounded reads per loop (5.9, point 4; 5.12, point 3) |
| Evicting drop records with many sources | a fixed table that traffic never clears, and an aggregate counter (5.9, point 4) |
| Hash-flooding the lookups | ordered maps or hashes keyed from `Rng` (5.6, point 6) |
| A forged ICMP error ending calls or forcing a rebind | ICMP and socket errors are hints only (5.9, point 9) |
| Crashing the daemon | no panic, checked arithmetic (sections 6 and 7); fuzz targets (10.4) |
| Using unauthenticated data where a credential applies | every outcome reports its class and level (5.8, point 1); C19 is enforced by the user |
| A self-verified spoofed callback peer | the residual of 5.10, point 7: bounded by the caps; section 13, Q7 |
| Using a spoofable drop source to steer transport or callback state | `DropCounts` is diagnostic. Matching, overload confirmation, suspect epochs, pause and callback trust follow §§5.6, 5.9 and 5.10 and the callback specification. `[OWN]` |
| Exposing source addresses through drop diagnostics | §5.11 projects administrator-only report-local row numbers through the event catalogue. `[OWN]` |

## 9. How the invariants are kept

| Invariant (section 1) | Kept by | Test that fails if it is broken |
|---|---|---|
| Constraint 4: no panics, checked arithmetic, byte limits | 5.2; 5.4; section 6; 7, point 4 | fuzz targets (10.4); reject corpus (10.3) |
| C3, point 1: pure, no socket, clock or randomness | 5.12, point 6; the machine is `ironafs-rx` | the pure-crate check of `cargo xtask check` (C4) |
| C4, points 1, 3 and 4: crates, and Rx knows nothing of AFS | section 2, point 2; 5.10's service registration | the dependency-graph check; review: no AFS term in `ironafs-rx` |
| C5, point 1, and ADR 0006 D2.1: identity from the production `Rng` | 5.6, point 1 | A9 (10.5) |
| C6, points 1 and 4; N31, points 1 and 2 | every point labelled; captured cases OBSERVED in 12.1, other Rx wire facts UNVERIFIED | review of this specification; remaining fixtures in Q1 |
| C19, point 1: null-class data never feeds an authenticated path | 5.8, points 1 and 10: outcomes report class and level | A17 |
| C24, point 7, and C32, point 1: trust only from a reply matched by its random identity | 5.6, point 3 (keepalive call number from `Rng`); 5.7, point 5 (outcome carries the endpoint) | A18 |
| C30, points 1 and 2: one socket per family, one `rx` thread, no cache lock | 5.12, points 1 and 3 | review of `ironafs-net` |
| C31, rate-limit row, and point 2: epoch moves before work is dropped | 5.10, points 4 to 6. Not claimed yet: section 13, Q28 | A12, A13, A14 |
| DATA validation precedes admission, liveness and receive credit | 5.4, points 15 and 16; 5.7, points 12 and 14; 5.8, points 5 and 6; 5.10, points 3, 4 and 7 | R11, R14, A28 |
| C32, point 5: checked at serve time | 5.10, point 6, and 5.12, point 5: a generation the serve path reads | A14 |
| C39, point 3: queues bounded in bytes | 5.2; 5.10, points 2 and 11; 5.11, "The event queue"; 5.7, point 14 (`rx.in.reply_deadline`); 5.12, point 4 (first sends); section 6, point 11 (first-read outgoing ACKs) | A11; A16; A22; A23; A26; A32; A33 |
| N5, point 2: aborts are hints | 5.9, points 1 and 2 | A2, A6 |
| N6, point 3; N45, points 1 to 4: key exhaustion is its own outcome; no transparent resend | 5.8, points 6 and 7; 5.7, point 13 | A19, A20 |
| N7, point 5: no packet leaves on a connection not permitted (connections the client opens; incoming ones follow ADR 0015) | 5.12, point 4 (the permit generation); 5.9, point 3 | A8, A21 |
| ADR 0006 D1.1 and D1.5: call-level ABORT matches fully, ends one call, no transport resend | 5.9, point 1; 5.12, point 4 (a call's queued sends end with it) | A1, A2, A3, A4 |
| Single-packet request DATA 1 retransmission: same call, new serial, awake backoff, send guards, stop conditions and budget | 5.7, points 2, 3, 11, 12 and 16; 5.12, point 4; section 6, point 11 | A34 |
| ADR 0006 D1.2: call-0 ABORT is a hint | 5.9, point 2 | A6 |
| ADR 0006 D1.3: CHALLENGE rules | 5.9, point 3 | A8 |
| ADR 0006 D1.4: unmatched dropped, bounded, counted | 5.4; 5.7, point 15; 5.9, point 4 | A1, A10, A15; fuzz target `ironafs-rx_machine` |
| ADR 0006 D1.6 and D1.9: trust lowered only on eligible connections | 5.9, points 1 and 2 (`eligible` flag); 5.11, "The event queue", point 1 (outgoing ABORT events in reserved slots, never lost) | A3; A26 |
| ADR 0006 D1.7: BUSY | 5.9, point 7 | A7 |
| ADR 0006 D1.8, D2.3: incoming ABORT and BUSY | 5.9, points 6 and 8; 5.12, point 4 | A15 |
| ADR 0006 D2.1: identity, reservation, bound, redraws | 5.6, points 1 and 2 | A9 |
| ADR 0006 D2.2: ICMP and socket errors are hints | 5.9, point 9 | A16 |
| ADR 0006 D2.4: keepalive identity | 5.6, point 3 | A18 |
| ADR 0006 D2.5: ABORT as "an error" | the `eligible` flag on every ABORT event (5.9, points 1 and 2); the hold is the user's | A3 (Rx's part) |

**Flooding-marker reporting.** A drop classified `over_rate` for a
tracked source is represented in the next delivered `DropCounts`. It
marks the source row if the report has that address. When a merge folds
that address into the queued aggregate, it marks the aggregate.
Unmatched packets from an untracked address while the table is full
contribute only to `aggregate.unmatched` and cannot set the marker.
§§5.9, point 4, 5.11 and 6, point 9 keep this invariant. A30 checks both
aggregate cases alongside A10 and A26(c). `[OWN]`

ADR 0006's specification items: item 1 is 5.4, 5.6, point 6, and 5.9,
points 3 and 10; item 2 is 5.4, point 10; item 3 is 5.9, point 7; item 4
is 5.6, point 3; item 5 is 5.6, point 3; item 6 is 5.9, point 3; item 7
is 5.9, point 4, and 5.11; item 8 is 5.6, points 1 and 2, and 5.7, point
13; item 9 is 5.10, points 8 and 9, with the reply's deadline in 5.7,
point 14; item 10 is 5.9, point 9, and section
13, Q6. Item 11 belongs to the lock service's specification.

## 10. Tests

All paths are in the `ironafs-rx` crate unless a test names another,
laid out as coding standards rules 15 and 20 set out. Behaviour tests run
the machine in the simulator (ADR 0004, C3, point 6) with a seeded `Rng`
and clock; each has a positive control, so it fails if the machine drops
everything. Values are IronAFS's own `[OWN]`; none is taken from X1.

### 10.1 Golden vectors

Under Q1, the codec returns `unused_type` for G3 (row 1),
`ack_trailer_count` for G5 and `ack_short` for G6 (row 5).
While Q1 holds, the first codec has no ABORT or BUSY encoder: G2 and G3
are receive-only. Its ACK encoder follows row 6, so it refuses G4's
listed fields, whose previous packet is past the first packet and whose
SACK entries are positive. G4's listed bytes are then receive-only, and
its header is checked with a row 6 body: previous packet 1 and `N = 0`.
Tests hold the listed bytes of G3, G4, G5 and G6 to these results.

In `crates/ironafs-rx/tests/it/golden.rs`. Derive send vectors from 5.1
and 5.5 and receive-only vectors from 5.1 and 5.4. Record the derivation
beside each vector. Check send vectors against both encoder and decoder.
G5 to G7 exercise receive decoding. Bytes are
hexadecimal, grouped by four. The common header fields: epoch word
`2b1c9d07` (epoch 0x2b1c9d07, ignore-source clear); connection id
0x03ce9710 on channel 2, so the connection word is
`(0x03ce9710 << 2) | 2` = `0f3a5c42`; service id 0x1234.

| Id | Packet | Expected bytes | Proves |
|---|---|---|---|
| G1 | DATA, initiator, call 1, sequence 1, serial 1, flags client-initiated and last-packet (0x05), index 0, payload `00000007` | `2b1c9d07 0f3a5c42 00000001 00000001 00000001 01050000 00001234 00000007` | the header layout, the direction flag, the null class's unchanged payload and zero security-specific field |
| G2 | ABORT, acceptor, call 5, sequence 0, serial 9, flags 0, code 1061 | `2b1c9d07 0f3a5c42 00000005 00000000 00000009 04000000 00001234 00000425` | the type, the cleared direction, the 4-byte code |
| G3 | BUSY, acceptor, call 6, serial 10 | `2b1c9d07 0f3a5c42 00000006 00000000 0000000a 03000000 00001234` | no payload |
| G4 | ACK from IronAFS as initiator, call 1, serial 2, flags client-initiated and slow-start-ok (0x21); first packet 2, previous packet 3, serial field 7, reason requested, N = 2, SACK `01 01`, reserved 0, trailers 1444, 1444, 32, 1 | header `2b1c9d07 0f3a5c42 00000001 00000000 00000002 02210000 00001234`, then payload `00000000 00000002 00000003 00000007 01020101 000000` + `000005a4 000005a4 00000020 00000001` | Supply G4’s listed fields, including `F = 2`, `N = 2` and SACK `01 01`, directly to the encoder. Check the listed bytes and decode them back to the same fields. G4 exercises plain ACK layout, unaligned trailers at offset `21 + N` and the advertised values. Its positive entry at offset 0 is a field-level fixture. ACK generation from call receive state follows 5.5, point 4. |
| G5 | Receive-only extended ACK from the acceptor, call 1, header serial 2, flags `08`, first packet 10, previous packet 309, echo 7, reason 1, `N = 255`, trailer count 4 | Header `2b1c9d07 0f3a5c42 00000001 00000000 00000002 02080000 00001234`. Body `00000000 0000000a 00000135 00000007 01ff`, then `81`, 253 `00` octets, `01`, then `ff 04 00`, then `000004b0 000004b0 00000040 00000001`. Body length 292, UDP payload length 320. | The decoder takes exactly 255 base entries. It reads count 4 at body offset 274 and words 1200, 1200, 64 and 1 from offset 276. The first post-table octet contributes no report. Change only the count to 2 and check that only the first two words are present despite the same remaining bytes. |
| G6 | Receive-only plain ACK from the acceptor, flags `00`, `N = 2`, two complete trailer words | Header `2b1c9d07 0f3a5c42 00000001 00000000 00000009 02000000 00001234`. Body `00000000 00000002 00000000 00000000 0802 0101 000000 000004b0 000004b0`. Body length 31. | Two words are present at offset 23. Append one, two or three leading octets of `00000040` and check that the same two words are present. Initial defaults and retention follow 5.1, point 6 and 5.7, point 7. |
| G7 | Received ABORTs on eligible live outgoing calls (SR1) | bodies `0000006a`, `00058c04`, `02f6df0c` | Each fixture shows type 4, a four-octet body and the live-call match. Assert `Aborted` with code 106, 363524 or 49733388 respectively and check that the code is handed on unchanged (5.1, point 4; 5.9, point 1). |

#### Reduced observations

The ten text fixtures under `crates/ironafs-rx/tests/fixtures/packet/`
hold 54 datagrams from the isolated null-class campaigns in 12.1. Each
file records the EXECUTED date, venue, peer release, client platform,
recording tool, scenario and reduction in its header ([README](README.md),
"Sources and provenance", rules 4 and 14). The reductions are IronAFS's
own fixture material under GPL-3.0-or-later.

| Fixture | Datagrams | Observation |
|---|---:|---|
| `rx-sa08.txt` | 1 | SA8 and SA27, type 13 outside a call |
| `rx-sc04.txt` | 4 | SC4, fileserver calls after the client restarts |
| `rx-sc05.txt` | 3 | SC5, starts on three channels |
| `rx-sc06.txt` | 13 | SC6, SC7, SC10, SC16 and SC20, pings and replies with their ACKs |
| `rx-sc11.txt` | 5 | SC11 and SC12, ACKs around missing sequences |
| `rx-sc13.txt` | 4 | SC13 and SC14, ACKs and the DATA they echo |
| `rx-sc15.txt` | 2 | SC15, reply DATA sent twice |
| `rx-sc17.txt` | 8 | SC17, pings and a resend on a silent call, followed by server ACKs |
| `rx-sr01.txt` | 4 | SR1 and SR4, three refused reads and an opening-call ABORT |
| `rx-sr03.txt` | 10 | SR3, prototype ACKs and the opening and two-packet exchanges |

`crates/ironafs-rx/tests/it/fixtures.rs` checks the outcome at each file
and line under Q1, using a live match for the body checks. It checks DATA
sequence, ACK reason, first packet and report count, and signed ABORT
code against the fixture notes. All 26 ACKs have bit 3 clear and at
least 65 + N octets. The type-13 packet takes `unused_type` (5.4, point
4). The prototype's output in SR3 shows the packets the released peer
received in those exchanges.

### 10.2 Round-trip properties

In `crates/ironafs-rx/tests/it/roundtrip.rs`, with the project's own
seeded generator (ADR 0004, O47, point 2):

- P1: every header the encoder accepts decodes to the same fields.
- P2: every ACK the encoder builds decodes to the same fields, trailers
  included.
- P3: every datagram the decoder accepts as one of the types IronAFS
  sends, and that is in the form 5.5 produces, re-encodes to the same
  bytes. That form is: header fields as 5.5, point 1, sets them; for an
  ACK, the plain format with buffer space, maximum skew and the reserved
  octets 0, all four trailers present (or, for the reachability PING,
  none and no reserved octets) and nothing after them. For ACKs outside
  the encoder’s form, assert the decoded base table and trailer presence
  and values directly under 5.4, point 12. The ACK encoder emits the
  advertisements in 5.5, point 4. For other accepted datagrams of a type
  IronAFS sends that differ from the encoder’s form, re-encode into that
  form and compare the fields the decoder uses.

### 10.3 Reject corpus

Under Q1, the codec returns `unused_type` for types 3 and 5 to 7 (BUSY,
ACKALL, CHALLENGE and RESPONSE) in R5 and R10 (row 1), `ack_trailer_count`
before any body check for the extended ACKs in R8 and R8a (row 5), and
`unmatched` for ineligible ABORTs before the length check in R9 (row 7).

In `crates/ironafs-rx/tests/it/reject.rs`. Use sent requests on outgoing
calls. Each input raises only its named drop count.

| Id | Input | Counter | Breaks |
|---|---|---|---|
| R1 | 27 bytes | `too_short` | 5.4, point 1 |
| R2 | 1445 bytes | `too_long` | 5.4, point 1 |
| R3 | type 0, type 14, type 255 | `unknown_type` | 5.4, point 4 |
| R4 | types 8 to 13, including a 29-byte type-`0x0d` datagram with flags `04`, zero call and connection words and one zero body byte | `unused_type` | 5.4, point 4 |
| R5 | DATA, ACK, BUSY, ACKALL with call number 0; CHALLENGE and RESPONSE with call number 1 | `bad_context` | 5.4, point 5 |
| R6 | DATA with the jumbo flag | `jumbo` | 5.4, point 6 |
| R7 | an IPv4-mapped source on the IPv6 socket; source port 0 | `mapped_source`, `bad_source` | 5.4, point 3 |
| R8 | A live-call ACK with 17 body bytes. An ACK with `N = 10` and 27 body bytes. An extended ACK with a complete base table and fewer than three following octets. An extended ACK with a complete three-octet area and an in-range count whose declared word bytes are short. | `ack_short` | 5.4, point 12 |
| R8a | A live-call extended ACK with all three post-table octets and count 5 or 255. Include count 5 both with and without the 20 declared bytes. | `ack_trailer_count` | 5.4, point 12 |
| R9 | ABORT payload of 0, 3, 5 and 8 bytes on a live call | `abort_length` | 5.4, point 13 |
| R10 | BUSY and ACKALL with 1 byte of payload | `busy_length`, `ackall_length` | 5.4, point 14 |
| R11 | DATA with sequence 0 on a live call, including an empty non-final payload | `bad_sequence` | 5.4, point 15; 5.7, point 8 |
| R12 | an ACK acknowledging a sequence never sent (`F > S` or a set bit with `F + i ≥ S`), or with `F = 0`. An otherwise valid ACK with `F < A` (A31). | `ack_invalid`, `ack_backwards` respectively | 5.7, point 6 |
| R13 | an incoming sequence-1 DATA with call number 2³¹, and with 0 | `stale_call`, `bad_context` | 5.4, points 5 and 15 |
| R14 | empty DATA without the last-packet flag on a live call, on a fresh incoming connection start and on a new call start on a matched incoming connection | `empty_data` | 5.4, point 15 |
| R15 | a DATA on a live call whose fixture class's open returns 1417 bytes | `data_too_long` | 5.4, point 15 |

### 10.4 Fuzz targets

In `fuzz/fuzz_targets/`, named under coding standards rule 20; where
`fuzz/` sits rests on ADR 0004's assumption A12.

1. `ironafs-rx_packet`: arbitrary bytes as a datagram to the decoder.
   Assert no panic or overflow and a deterministic result. A rejected
   datagram takes exactly one drop reason. Apply the applicable P3 check
   to each accepted datagram, including direct checks of decoded fields
   for ACKs outside the encoder’s form.
2. `ironafs-rx_machine`: outgoing calls fed arbitrary datagrams, mutated
   copies of packets of the run and arbitrary time steps (ADR 0006,
   test 12). Assert no panic, the outgoing reply cap and exact eligible
   lookup for every ABORT verdict. A mutated identity that matches no
   live call or connection leaves outcomes unchanged except for counts.
   Nothing is sent to an unmatched packet. No DATA or PING of an ended
   call leaves (5.12, point 4).
3. `ironafs-rx_acceptor`: first-read calls with an independent model of
   slots, watermarks and rolling quotas. Mix synthetic whole exchanges,
   faults, timer steps and arbitrary datagrams. Assert exact matching
   for ABORT, path-specific eligibility at hand-off, and that no attempt
   follows the end of its call or exceeds the first-read caps. The wider
   acceptor's incoming byte-cap and receive-window coverage waits for Q28.

### 10.5 Acceptance cases

In `crates/ironafs-rx/tests/it/` (one module per subject) and, where
the case involves the callback service, in that service's tests. Each
case: start state, events in order, result. Unless stated otherwise,
outgoing requests are sent. "Matching" means the full lookup of the
section cited. ADR 0006's tests 1 to 13 are carried by the
cases named, except test 3's hold and its exit (ADR 0006 D2.5), which
the callback service's tests carry (#66); A3 carries Rx's part of test
3. Test 14 is the test cell's (section 13, Q1).

- **A1 Guessed identities** (ADR 0006, test 1). Live outgoing calls; an
  attacker knowing peer address, client port, start time and earlier
  identities sends N ABORTs with time-derived epochs and counter
  connection ids on all channels, within one source. No call ends; all N
  are counted for that source; nothing is sent. Then an ABORT with the
  true identity ends its call.
- **A2 One field wrong** (test 2). For each field of the call lookup
  (local endpoint, peer address, peer port, direction, epoch, connection
  id, channel) and a call number one below and one above a live call's
  (at least 2), the ABORT is dropped. With all fields right, on a call
  whose user set no retry: that call fails `Aborted`, others unchanged. A
  differing service id, and separately security index, with the rest
  right: the call still ends and the diagnostic count rises. On both
  families and on a NAT64-synthesised peer address.
- **A3 Blast radius and eligibility** (test 3, Rx's part). After a
  matching ABORT on one call: other calls on the connection continue.
  Settlement as `Aborted` yields no `AbortReceived`. Repeat with a cancel
  at settlement, and the event carries `eligible = true`. On a fixture
  connection given a predictable identity (not drawn by 5.6, point 1):
  a matching call-level or call-0 ABORT changes only counters, the call
  runs on, and the events carry `eligible = false`.
- **A4 Abort on a store** (test 4, Rx's part). A call that has sent
  request DATA gets a matching ABORT: outcome `Aborted` with
  `sent_any = true`, and the machine sends no further request DATA of
  that call on any connection; the count of calls started equals the
  user's starts. The same with a request DATA retransmission already
  queued earlier in the same read batch as the ABORT, and again with one
  queued before the call ends by `Timeout`: the queued packet never
  reaches the socket (5.12, point 4).
- **A5 Code as bait** (test 5, Rx's part). A matching ABORT with any code
  is delivered with the code unchanged and nothing else in Rx changes.
- **A6 Connection level** (test 6). A matching call-0 ABORT: counted,
  `AbortHint` handed, the connection is not closed, fenced or re-keyed;
  no call's peer-heard time changes. A live call whose valid reply
  arrives after the hint completes at once. With the deadline before
  the idle timeout, a silent call ends at its original deadline. The
  next call is served on the same connection. A non-matching one is dropped and
  counted. On a channel of any value, the matching one is accepted.
- **A7 BUSY** (test 7). Before peer acceptance, BUSY defers the
  retransmission. In separate runs, a subsequent BUSY is dropped after
  an ACK accepted under 5.7, point 6, after reply DATA accepted into
  receive state under point 8, and after an ACKALL accepted under
  point 10. Each closes the window under 5.9, point 7. A BUSY stream
  stops deferring at `rx.busy_defer_max`, the call keeps retransmitting
  and never fails before its deadline. With a 60 s deadline the deferral
  stops at 7.75 s (0.25 + 0.5 + 1 + 2 + 4; the next 4 s would pass
  10 s); with a 12 s deadline it stops at 3.75 s, since the next 4 s
  would pass half the call's time, 6 s.
- **A8 CHALLENGE** (test 8). A matching CHALLENGE on a fixture class
  draws one RESPONSE; a repeated one is answered within the rate limit;
  a peer restart recovers the handshake; a fence, and separately a
  credential change, between `ChallengeReceived` and the send, each
  raising the permit generation (5.12, point 4), means no RESPONSE
  leaves, checked at the driver seam: once with the change before the
  user's answer, once between the answer and the send (A21 has it during
  the send); a RESPONSE whose send returns "would block" or fails twice
  counts once for both limits; no identity match, or a right epoch and
  connection id with a wrong peer address, port, local endpoint or
  direction: no RESPONSE; call number 1:
  no RESPONSE. On the null class: no RESPONSE ever, `challenge_refused`
  counted, and no `ChallengeReceived` event.
- **A9 Identity generation** (test 9). Over many seeded connections each
  epoch and connection id is the `Rng`'s output except where redrawn,
  and the ignore-source flag is clear. With `rx.identity_redraws` at
  least six (five unusable draws, then a usable one) and a fixture `Rng`
  returning a live identity, a live connection id under another epoch, a
  0 epoch, a 0 connection id, then a reserved pair inside R: each is
  redrawn; past R the same pair is
  accepted; a retired connection id under a new epoch inside R is
  accepted.
  - The clock of R: the machine sleeps for R after a retirement, and the
    pair is accepted at the first stamp after it. With the boot clock
    set back 100 s inside R, the pair is redrawn until that clock shows
    R past the retirement. With a close that has no stamp, R runs from
    the next stamp.
  - Delayed packets: on the same local endpoint, a packet for a retired
    identity inside R is dropped as `unmatched`. Across a rebinding of
    the socket (5.12, point 7), a delayed packet for a connection of the
    old generation is dropped, and the test records that drop as an
    endpoint mismatch, not as evidence for R.
  - Restart: the first epoch and connection id are the fixture `Rng`'s
    next outputs, not the retired values, and delayed packets for the
    retired identities are dropped. A repeat by collision is the stated
    residual and is not tested as a drop.
  - Refusals: (a) with capacity available and a fixture `Rng` returning
    only unusable values, the open fails with `IdentityExhausted` after
    `rx.identity_redraws` draws; (b) with live connections plus
    reservations at `rx.identity_bound` and a usable draw, the open fails
    with `IdentityExhausted`; (c) with a bound of B, B − 2 reserved pairs
    and one live connection, a second connection is admitted on a usable
    draw (the last slot) and a third request waits; while it waits, both
    live connections retire inside R and are both reserved; it stays
    unadmitted through both retirements and fails at its deadline. In (b)
    and (c) the waiting request's deadline falls before the earliest
    reservation expires, so no capacity frees while it waits. In each
    refusal, live calls are unaffected and no reservation is released
    early.
  - An incoming connection with the same epoch and connection id as a
    live outgoing one reaches its own call, and the outgoing connection
  is unaffected. Admit an incoming call whose epoch word has bit 31
  set. Its reply preserves the whole word. While the call is live,
  an ACK with only bit 31 flipped is unmatched. Then the matching
  ACK reaches the call (SA2).
- **A10 Flood** (test 11). Non-matching packets from many sources at a
  high rate while calls run: the calls keep their latency bound in
  simulated time, memory stays within the fixed table, and `DropCounts`
  is emitted at most once per interval. The latency bound: on a
  simulated link with no loss, each call completes with the same outcome
  as in the same seeded run without the flood, and no later than
  `rx.rto_initial` after its completion time in that run.
- **A11 Caps per peer and in total.** One peer opens connections and
  calls until `rx.in.peer_bytes` and `rx.in.conns_per_peer_max`; the
  next is an overload naming that peer. Many peers together reach
  `rx.in.total_bytes` less `rx.in.held_bytes` (7 864 320 bytes, 5.10,
  point 2); the next is an overload. Charges are released
  when calls complete and connections retire.
- **A12 Hold until confirmed.** At a cap, the datagram is held and an
  `Overload` event handed; until the user confirms it, the held datagram
  is neither processed, acknowledged nor answered; on confirmation it is
  dropped and counted, its charge released. With `rx.in.overloads_max`
  events pending, the next overload joins one "unknown" event. With the
  other charges at `rx.in.total_bytes` less `rx.in.held_bytes`, an
  overload datagram is still held and charged to the total.
- **A13 Pause and resume.** The held allowance fills: the machine asks
  for a pause; the driver raises the socket's pause generation, then
  stops reading; the generation is odd. A thread that never handles the
  `Pause` event still sees the raised generation before the first
  datagram the driver did not read. Confirmations free the allowance;
  the driver raises the generation again before its first read; it is
  even and two above where it started. Timers and sends run during the
  pause.
- **A14 The fence order against the serve path** (with the callback
  service's tests). An entry validated before a pause is suspect when
  served after the pause generation was raised, with no event handled
  in between; the same after the resume raise.
- **A15 Incoming ABORT and BUSY** (test 10). A complete incoming request
  then a matching ABORT, in both orders against the reply: before the
  reply is submitted no reply is sent; after, no further retransmission,
  including a reply DATA already queued earlier in the same read batch
  as the ABORT (5.12, point 4). The request was given to the service in
  both; the call then ends and its charge is released. An ABORT between
  packets of a multi-packet request: the request still completes within
  `rx.in.request_deadline` and is given to the service. A BUSY on an
  incoming call: a counter only.
  **A refused call** (5.7, point 15). The code supplied is a fixture
  value other than −455, and the ABORT's body is checked for it. After
  each end of `k`, 3 repeats of its DATA and one each of ACK, ACKALL,
  BUSY and ABORT for it, below `rx.unmatched_rate`, count `stale_call=3`
  and `unmatched=4` and draw nothing.
  (a) An unverified peer's 36-byte request asks for an ACK. The service
  refuses it before the queued 65-byte ACK is sent: the ACK is removed,
  one 32-byte ABORT is sent and the call's charges are released.
  (b) The same after the ACK was sent, with 7 of the 72 bytes left:
  nothing more is sent and the rest is as in (a). With a verified peer
  the ABORT is sent.
  (c) After (a) and (b), a valid start of `k + 1` is admitted with no
  BUSY.
  (d) A refusal after completion, `rx.in.reply_deadline` or a matching
  ABORT, a refusal after a reply was taken, and a fitting reply after one
  over its cap: each counts `reply_refused`, and nothing is sent for it.
  Mutations: an ABORT for a later packet; a skipped ABORT queued; a
  charge kept; the ACK left queued.
- **A16 ICMP and socket errors** (test 13). Attributed and unattributed
  errors on both families alongside traffic: a call whose reply arrives
  completes. A new call is served. A silent call with a deadline before
  T ends at that deadline. The socket stays open and the local endpoint
  generation is unchanged. No action or event Rx hands out changes the
  network generation (C23, point 2), which the simulator's model of the
  user holds and which is asserted unchanged. An error stream at packet
  rate from one peer, and from more peers than `rx.icmp_table_entries`,
  yields at most one `IcmpHint` per entry per `rx.icmp_hint_interval`,
  whose counts add up to the errors sent, across at least one
  `rx.drop_report_interval` boundary (5.9, point 9).
- **A17 Null class.** Every outcome on a null-class connection reports
  index 0 and level "none". Vary bytes 24–25 independently in a
  matching DATA and a matching ACK. The data delivery, ACK processing
  and counters are the same as when the bytes are zero (SA17).
  IronAFS's own null-class sends use zero.
- **A18 Keepalive identity.** A call marked keepalive has a call number
  from `Rng` in 1 to 2³⁰, on a channel that has carried no call, on a
  connection drawn by 5.6, point 1; its outcome carries the receiving
  local endpoint; a reply with the right epoch and connection id but
  another call number does not complete it. A keepalive start on a
  connection whose four channels have all carried a call is refused at
  once with `StartRefused` and sends nothing, both when all four are
  free and when some carry live calls; on a new connection it starts on
  a channel with no previous call.
- **A19 Key exhausted.** A fixture class returns `KeyExhausted` on a
  connection with one call that has sent DATA and one that has not: both
  fail `KeyExhausted`, with `sent_any` true and false; nothing more is
  sent on the connection, and neither is a transport failure.
- **A20 Rekey request.** A fixture class asks for a rekey: the user gets
  `RekeyRequested` and nothing else changes; after the user installs a
  new class object, unsent requests go out under it, one whose send
  would have blocked before included.
- **A21 Permit generation.** Queued sends, retransmissions and an
  approved RESPONSE on a connection are discarded at the driver seam once
  the user raises the connection's permit generation; none reaches the
  socket. Then, for a first send of DATA, a retransmission and a RESPONSE
  in turn, a hook holds the driver between the check and the socket's
  answer while another thread raises the generation. The raise returns
  only after the answer. If the socket accepted, its log shows that
  before the return. If it would block, the log shows nothing, then or
  later, also when a first-send retry is due before the machine takes
  the fence.
  Mutations: the check before the lock; the raise without it; the retry
  without the check.
- **A22 Charges fit.** The test asserts that the incoming connection and
  call records' sizes are within `rx.in.conn_charge` and
  `rx.in.call_charge` on each target CI builds. The first-read slot fits
  its 1,540-octet charge. Check the per-address and total byte ceilings
  at the slot caps, including the rate table and identity template in the
  total (5.10, point 11).
- **A23 Unverified peer.** An incoming call whose reply is larger than
  twice the request: the machine sends a PING, at most
  `rx.verify_pings_max` times; no reply DATA beyond the budget leaves.
  While the reply waits for budget and before any reply DATA send,
  `A = S = 1`. Use a matching PING-RESPONSE with `F = 1, N = 0` that
  passes 5.7, point 6. With the PING’s serial in the ACK body echo, the
  peer is verified and the reply is sent. In the separate header-only
  echo control, keep `F = 1, N = 0` and place the PING’s serial only in
  the header. The ACK passes classification and the peer stays
  unverified. The fixture reply still exceeds the budget after that ACK
  is received. Repeat with nonzero bytes 24–25 on the matching
  null-class response (SA17, SA25). Each PING is 46 bytes, with no
  trailers (5.5, point 4).
  One is sent after a single 28-byte request. With no PING-RESPONSE,
  the reply never leaves. The deadline ends the call (`reply_expired`) and
  releases its reply charge. Total bytes sent before verification never exceed
  twice those received. A verified peer that never acknowledges the
  reply: retransmissions stop and the call fails at
  `rx.in.reply_deadline`. The request charge follows 5.10, point 2.
- **A24 Retransmission and flow control.** A lossy simulated link: lost
  packets are retransmitted with new serials and the same sequence;
  packets in flight never exceed the windows; an ACK with a first
  packet that goes backwards is ignored; the timeout doubles on
  consecutive losses up to `rx.rto_max`. On a live call, send two
  ACKs with valid body fields and header serials 29 then 28 (SA7).
  Both run the normal ACK checks and are processed. A valid second
  ACK that advances first packet releases the newly covered data.
- **A25 Idle timeout and keepalive.** From acceptance of request DATA 1,
  a silent peer gets PINGs every KT until `Timeout` at T. If it answers
  PINGs but never replies, the call fails `DeadlineExceeded` at its
  deadline.
- **A26 Reply caps and the event queue.** Registering a service with a
  reply cap above `rx.in.reply_ceiling`, or a request cap above
  `rx.in.request_ceiling`, is refused. A reply above the service's reply
  cap, and a reply whose charge does not fit `rx.in.peer_bytes` or
  the total as 5.10, point 2, says, is refused at submission
  (`reply_refused`), sends no reply DATA, and is not an `Overload`; a
  reply submitted after its call ended is refused too. With the service
  at both ceilings, one peer's call with a 65 536-byte request and a
  65 536-byte reply completes. A reply that fits is charged to the peer
  and the total and released when acknowledged.
  The event queue, with the user taking no event: (a) an admitted peer
  cycles call numbers on one incoming connection, each call opened by a
  complete one-packet request, which a fixture service accepts and
  answers with nothing, and ended by a matching ABORT, for 10 000
  calls: the queue holds one `AbortReceived` for that connection, its
  repeat count 9 999; (b) streams of matching call-0 ABORTs and accepted
  BUSYs on one outgoing connection leave one event of each kind whose
  repeat count equals the packets less one, keeping the first and last
  codes; (c) many connections and peers making events until the queue
  is full: the queue's bytes outside the reserved slots never pass
  `rx.event_queue_bytes`, the excess is counted in `EventsDropped` by
  kind, a later `Overload` is still queued in its slot, the socket's
  pause slot shows the latest of `Pause` and `Resume` with the number of
  each, a matching call-0 ABORT and a matching call-level ABORT overridden
  by cancel on an outgoing connection are still queued as `AbortHint` and
  `AbortReceived` with `eligible`, a `DropCounts` and an `IcmpHint`
  refused for room zero no count and are counted as deferred in
  `EventsDropped`, and a `ChallengeReceived` not queued sends no
  RESPONSE. Then the user takes the queued events, which frees room:
  the next `DropCounts` and `IcmpHint` are queued, and with the earlier
  ones their counts add up to the packets and errors sent. Every call
  outcome in the run is returned with its call.
  (d) With the user never taking events and outgoing connections
  retiring with an ABORT event each: their identities stay reserved,
  and opens fail with `IdentityExhausted` once `rx.identity_bound` is
  reached; after the user takes the events, the reservations run out
  their R and opens succeed again.
- **A27 Idle type `0x0d`.** Deliver the form in R4 repeatedly to the
  callback endpoint, with and without a live incoming call from the
  source (SA27). Each datagram counts as `unused_type`. No packet is
  sent, no connection or call state is allocated, and no budget or
  timer on the live call changes. With more sources than the fixed
  table holds, excess sources count in the aggregate (5.11).
- **A28 DATA validation and admission.** Use the simulated machine
  to compare its state before and after each case. Check the named
  drop count and any specified feedback separately from receive state.

  | Case | Expected result |
  |---|---|
  | R14 on a fresh incoming connection or a new call on a matched incoming connection | Only `empty_data` is counted. No new state, reply, credit, timer or charge. A valid repeat for the same identity can still start the call. |
  | R14 with connection slots or bytes exhausted, including a full held allowance | Only `empty_data` is counted. No hold, overload event or pause. With valid DATA and an admission cap as the sole refusal, including the service's request cap, take A12 or A13. |
  | Valid continuation on a live incoming call that point 8 of 5.7 would retain but for a cap | Hold or enter pause. No peer-heard update, credit, mismatch diagnostic, ACK or request growth. On confirmation the held datagram is dropped and uncharged. |
  | Oversize datagram, missing service, or disallowed index with an otherwise empty payload | The earlier check wins: `too_long`, `no_service`, or `bad_security_index` respectively. A service miss takes precedence over index acceptance. |
  | R14 on a stored null-class connection with a changed header service or index | Only `empty_data` is counted. Repeat with valid DATA: the stored class decides and the mismatch is counted as a diagnostic. |
  | Higher start before or after the previous service reply is finished | An invalid start draws no BUSY or implicit ACK. A valid BUSY candidate follows 5.7, point 14. A valid replacement refused solely at a cap holds or enters pause while the old reply and charges stand. Successful replacement completes the old call once. |
  | R11 on a fixture class | Only `bad_sequence` is counted. The class does not run, and there is no new diagnostic or receive credit. |
  | Valid duplicate, exceeds-window or higher-call BUSY feedback on an incoming connection, with and without a reply fitting the send budget | Credit the datagram once even when the response is skipped. Only duplicate and exceeds-window feedback refresh the matched call. No class-state update or new receive charge. |
  | Ended incoming call number repeated, or new start on a connection retiring from key exhaustion | `stale_call` for the repeat and `unmatched` for the retiring connection's new start. Neither invokes open or alters the connection. |
  | Header-only null DATA with the last-packet flag and all other checks satisfied | The transport accepts it. The service applies its own request contract. |
  | Fixture non-null open rejection, oversized plaintext, empty non-final plaintext, or rekey | Count `class_reject`, `data_too_long` or `empty_data` on the respective refusals. No new publication, credit or partial class-state update. Rekey on an existing connection emits only its class event; on an unpublished connection it counts as `class_reject`. |
  | Unmatched nonstarter, stale incoming call number, or matched control packet with a mismatching service or index | Unmatched traffic does not invoke open. Preserve the relevant match refusal and the control diagnostic under ADR 0006 D1.1. |

  In the final row, use an ACK accepted under 5.7, point 6 when
  exercising the matched ACK mismatch diagnostic. A layout-refused ACK
  with the same mismatch counts only its drop, as A29 exercises.

- **A29 Extended ACK lengths.** Use fresh deterministic fixtures per
  row. Unless specified, use the matching acceptor header
  `2b1c9d07 0f3a5c42 00000001 00000000 00000009 02000000 00001234` and
  body prefix `00000000 00000002 00000000 00000000 0800`. Append `N`
  SACK octets before any specified suffix. In the default live call,
  DATA 1 is already cumulatively acknowledged and no later DATA has been
  sent or queued, so first packet 2 is valid. Use retained size and
  window values 1300, 1250 and 17 where the test examines trailers. `W`
  is `000004b0 000004b0 00000040 00000001`. PING response fixtures have
  room under the rate and send limits.

  Each refusal raises only the named counter by one. Compare the rest of
  the machine with the pre-input snapshot, including diagnostics,
  acknowledgements, peer-heard time, timers, charges, verification,
  budgets, BUSY eligibility, queues and outcomes. A refusal emits no
  reply or per-packet event. Run decoder-only rows without committing
  machine state.

  | Input bytes or mutation | Expected counter and state effect |
  |---|---|
  | Cut the datagram to 27 bytes. Separately use the full header and 17 body bytes in each format. | `too_short` for the first and `ack_short` for each second case. |
  | Set `N = 10` and append nine `00` entries. Repeat with `N = 255`, flag `08` and 254 `00` entries. | `ack_short` at the base-table check. |
  | Plain, `N = 0`, suffix of zero, one or two `ff` octets. Repeat with `ff ff ff`, followed by `W` and `deadbeef 00`. | No drop. The short inputs retain all advertisements. The full input updates both sizes to 1200 and the receive-window value to 64. The aggregation value and extra tail have no effect. |
  | Plain PING, flag `02`, reason `06`, `N = 0`, no suffix. | No drop. The 46-byte datagram refreshes peer-heard time and draws one PING-RESPONSE echoing header serial 9. No trailer update. |
  | Extended, `N = 0`, suffix empty, `ff`, or `ff ff`. | `ack_short` in all cases. The last input has the count byte and still fails at the three-octet check. |
  | Extended suffix `ff 00 ff`. Repeat with `W` appended and with exactly 1,395 zero bytes appended for a 1,444-byte datagram. | No drop. No trailer update or selective report. The extra count and all tail bytes have no effect. |
  | Extended suffix `ff 01 ff 000004b0 ff`. Separately use `ff 02 ff` followed by only the first eight bytes of `W`. | No drop. The first updates only maximum packet size. The second updates both sizes and retains the window. Neither depends on extra tables. |
  | Extended suffix `ff 02 00` followed by the first seven bytes of `W`. Repeat with full G5 minus its last byte. | `ack_short`. Even complete preceding words have no state effect. |
  | Extended suffix `ff 05 00` with zero or 20 following bytes. Repeat with `ff ff 00` and no following bytes. | `ack_trailer_count` in all cases. The count bound wins over the declared-length check. |
  | Pad the `ff 05 00` specimen to 1,445 bytes. In separate runs leave it unpadded and set call number to 0 or call number 2. For call 2, keep the connection identity and repeat with service `1235` and index `01`. | `too_long`, `bad_context`, and `unmatched` below the rate limit, respectively. The body reason is never counted. The call-2 mismatch adds no diagnostic. |
  | Extended PING, flag `0a`, reason `06`, first packet `00000003`, suffix `ff 01 00`. Repeat with suffix `ff 01 00 000004b0`. | `ack_short` for the first and `ack_invalid` for the second because 3 exceeds the next DATA sequence. Neither updates the size or peer-heard time or draws a PING-RESPONSE. |
  | Extended PING, flag `0a`, reason `06`, suffix `00 01 00`, service `1235`, index `01`. Repeat with suffix `00 00 00`. | The first takes only `ack_short`. The second adds no drop, counts both diagnostics, refreshes peer-heard time and draws one PING-RESPONSE using the stored connection. |
  | Matching unverified incoming call, reply waiting on budget, no reply DATA sent or queued, outstanding reachability PING serial 7. Use flag `09`, reason `07`, body echo `00000007`, first packet `00000001`, `N = 0` and suffix `00 01 00`. In a second run set first packet to `00000002` and use suffix `00 00 00`. For the plain control use flag `01`, first packet `00000001` and no suffix. | The first takes `ack_short` and the second `ack_invalid`. Both leave the peer unverified and preserve the budget and retained reply. The plain control adds no drop and verifies the peer under §5.10 point 7. |
  | Decode G4, G5 and its count-2 variant, and G6 with zero through three octets of the next word appended. | No decoder drop. G4 yields four words at offset 23, G5 yields four or two at offset 276, and G6 yields exactly two at offset 23. These cases commit no machine state. |

- **A30 Flooding-marker reporting.** Use a seeded simulated machine and
  an awake clock with report ticks at multiples of 60 seconds from
  machine start. Deliver each threshold burst at a single simulated
  instant. `A`, `B`, `C` and the filler addresses are distinct except
  where a case explicitly identifies `A` as a filler. Start each case
  fresh unless it continues the preceding case. Take an event after its
  successful tick unless the case leaves it queued. Omitted counts are
  zero. For packet cases, compare live call and connection state,
  charges, receive credit, peer-heard time, send actions, pause and
  callback state with the control run. `[OWN]`

  | Case and input | Expected report | Expected state effect |
  |---|---|---|
  | **A30.1 — Threshold and source key.** At 10 s, deliver 101 unmatched packets from `A`, alternating source ports, and 100 from `B`. | At 60 s, `A` has `unmatched=100`, `over_rate=1`, `flooding=true`. `B` has `unmatched=100`, `flooding=false`. The aggregate is zero and unmarked. | Both entries stay assigned with zero pending counts. The report preserves their rate records. The drops change only bounded drop accounting. |
  | **A30.2 — Reset and quiet release.** After taking the A30.1 report, deliver one unmatched packet from `A` at 70 s. Leave both sources quiet through 180 s. | At 120 s, `A` alone has `unmatched=1`, `flooding=false`. The aggregate is zero and unmarked. At 180 s there is no event. | `B` becomes reusable at 120 s and `A` at 180 s. |
  | **A30.3 — Full counting table.** At 10 s, deliver one unmatched packet from each of 256 distinct filler addresses, then 101 unmatched packets from `C` before any slot frees. | At 60 s, each of the 256 filler rows has `unmatched=1`, `flooding=false`. The aggregate has `unmatched=101`, `over_rate=0`, `flooding=false`. The report accounts for all 357 packets. | `C` gets no entry or rate record. The fillers keep their entries. The field size is at most 70 403 bytes and the charged size fits `rx.drop_report_bytes_max`. |
  | **A30.4 — Merge into a queued report.** At 10 s, deliver one unmatched packet from each of 256 fillers, including `A`. Leave the 60 s report queued through 240 s. After the quiet tick at 120 s, deliver 101 unmatched packets each from `A` and new address `C` at 130 s. | At 60 s each filler has `unmatched=1`, `flooding=false`, and the aggregate is zero and unmarked. At 180 s the merge gives `A` `unmatched=101`, `over_rate=1`, `flooding=true`. Each of the other 255 rows still has `unmatched=1`, `flooding=false`. `C` folds into the aggregate, which has `unmatched=100`, `over_rate=1`, `flooding=true`. | At 120 s the quiet table entries free. The 180 s merge keeps the same 256 queued addresses, row positions and byte charge, and clears the transferred counts. The empty 240 s tick emits no event and performs no merge. Taking the queued report then returns both markers. |
  | **A30.5 — Deferral and quiet release.** At 10 s, deliver one unmatched packet from each of 256 fillers, including `A`. Take their report at 60 s. Fill the ordinary queue with other events as in A26(c), leaving it unable to take `DropCounts` through 180 s. Deliver 101 unmatched packets from `A` at 70 s and one from new address `C` at 130 s. Drain the queue after 180 s. Deliver one more from `A` at 190 s. | At 60 s each filler has `unmatched=1`, `flooding=false`, and the aggregate is zero. The 120 s and 180 s attempts each defer, totaling two `DropCounts` deferrals in `EventsDropped`. At 240 s, `A` has `unmatched=101`, `over_rate=1`, `flooding=true`. `C` has its own row with `unmatched=1`, `flooding=false`. The aggregate is zero and unmarked. | At 120 s all 255 quiet entries free while `A` retains its pending counts. `C` takes a freed slot. At 180 s `A` still holds its earlier mark despite receiving nothing in that interval. Transfer clears the counts once at 240 s. Repeat with an independent `IcmpHint` deferral as in A26(c). |
  | **A30.6 — First failed check.** Deliver 101 type-`0x0d` drops from `A`. Separately, repeat A28’s empty non-final DATA case with a registered null service and exhausted admission capacity. | Under the current rate policy the respective source rows carry `unused_type=101` and `empty_data=1`, each with `flooding=false`. Both aggregates are zero and unmarked. | The first applicable reason wins. The DATA refusal takes no admission, overload, pause, mismatch, liveness, credit or send action. A valid DATA positive control takes its specified admission or cap-only path. |
  | **A30.7 — Merge and projection through normal inputs.** Deliver 101 unmatched packets from `A` at 10 s. Leave the 60 s report queued. Deliver 102 more from `A` at 70 s. Take the merged report at 120 s and apply the administrator and ordinary-user projections. | The administrator sees row 1 with `unmatched=200`, `over_rate=3`, `flooding=true`, and a zero, unmarked aggregate. The exported row omits `source`. The ordinary user receives no machine-wide record. | The second report merges into the first by address. The queue holds one `DropCounts` until dequeue. The second transfer clears the pending counts, and dequeue consumes the queued report. |

  **Arithmetic boundary for A30.7.** In a unit test of the §5.11 merge,
  supply two synthetic `DropCounts` values directly as operands. Each
  has one row for `A` and a zero aggregate. The queued operand has
  `over_rate=u64::MAX − 1` and the incoming operand has `over_rate=2`.
  All other counts are zero. The result has one row for `A` with
  `over_rate=u64::MAX`, `flooding=true`, and a zero, unmarked aggregate.
  The row position and charge stay fixed. This exercises the production
  merge at the arithmetic boundary with bounded test work. A30.7 above
  exercises the receive, timer, queue and projection paths using
  ordinary inputs. `[OWN]`

- **A31 Sequence comparison and ACK classification.** Use fresh fixtures
  per row unless an input sequence is specified. Packets fully match a
  live call and pass earlier checks unless stated otherwise. For
  ordinary drops, exactly the named counter rises by one. Compare the
  rest of the machine state, including diagnostics, queues, liveness,
  credit, timers, charges, completion and class state, with the
  pre-input snapshot. In the feedback rows, “no drop” means no ordinary
  drop counter rises. Outgoing ACKs follow 5.7, point 16 and Q1, row 6.

  | Case | Expected counter and state effect |
  |---|---|
  | Live DATA at sequence 0, empty without last flag, with a fixture class that would reject open | `bad_sequence` only. Open is never invoked. |
  | Fresh incoming nonstarter at sequence 0 with a nonzero call number and no matching connection. Repeat at sequence 1 with a registered null service and valid payload | `unmatched` on the first input. The sequence-1 control admits the call, starts the receive stream at 1 and advances `E` to 2. |
  | Live incoming `E = 5`, valid DATA at 4, and separately with 7 already held, another DATA at 7 | No drop. In each case, duplicate feedback. Preserve the original bytes and final marker. Refresh the call and credit the datagram once. No new charge or class-state commit. |
  | Repeat the duplicate with a 29-byte mismatching-header null DATA and no residual send budget. Use an empty hold window so that the feedback ACK would cost 65 bytes | No drop. Credit 29 bytes, refresh peer-heard time and count the mismatch diagnostic. The 58 additional permitted send bytes are insufficient, so skip the ACK. |
  | Repeat an old or held duplicate with a fixture open rejection, oversized plaintext or empty non-final plaintext. Also repeat the empty case with receive charges at cap | `class_reject`, `data_too_long` or `empty_data`, respectively. No duplicate feedback, credit, charge or overload. |
  | Outgoing reply after the last request send, `E = 1`, DATA 2 then DATA 1, both non-final | No drop. Hold DATA 2 and classify it as out of sequence. Accepting it commits implicit cumulative request acknowledgement. `E` stays 1. DATA 1 then advances `E` to 3 and releases both packets into the ordered receive stream. |
  | Outgoing reply after the first but before the last request send, `E = 1`, valid DATA 33. Repeat with empty non-final plaintext | `early_reply`, then `empty_data` in the separate run. No feedback or implicit acknowledgement. |
  | `E = 5`, empty hold window and no final marker, valid DATA 36, 37 or `2³² − 1`, each tested separately | No drop. Hold 36 and classify it as out of sequence. Sequences 37 and `2³² − 1` are classified as exceeds window without changing the receive stream. An admitted incoming call earns credit once for each valid feedback input. |
  | `E = 5`, `L = 7` held, valid DATA 8, valid final DATA 6, or valid final DATA 37 | `after_last` for 8 and 6. Sequence 37 gives exceeds-window feedback with no drop. `E`, `L` and held bytes stay as they were. |
  | `E = 5`, no final marker, sequence 8 already held. New final DATA 7 | `after_last` only. The candidate does not install a final marker or disturb sequence 8. |
  | At an incoming cap, `E = 5`, no final marker. Independently send valid DATA 4, 37 or 5 | No ordinary drop at receipt. DATA 4 and 37 take duplicate and exceeds-window feedback and earn credit. DATA 5 takes the A12 or A13 overload path, with no feedback or credit. If held, it counts `overload_dropped` only on confirmation. |
  | Incoming call before reply DATA, `A = S = 1`. Test `(F,N) = (0,0)`, `(2,0)` and `(1,0)` separately | `ack_invalid` for the first two. Accept `(1,0)`, refresh liveness and release nothing. With the correct reachability echo, verify the peer. |
  | `A = 1`, DATA 1 queued earlier in the batch. Receive `F = 2, N = 0` before the send, then after acceptance | Before acceptance, `unmatched` on an outgoing call, `ack_invalid` on an incoming one. The queue stays intact. After acceptance both advance `A` to 2 and release DATA 1. A permit discard leaves the first result unchanged. |
  | `A = 3, S = 6`. In separate runs, send `F = 2` with a positive entry for sequence 2 and `F = 2` with a positive entry for sequence 6 | `ack_backwards` for the former, even though sequence 2’s buffer was released. `ack_invalid` for the latter, which takes precedence over backwards. |
  | `A = 3, S = 6`. Independently test `F = 0`, `F = 2³² − 1`, `F = 6` with a positive entry at offset 0, and `F = 6` with two clear entries | `ack_invalid` for the first three. The last is accepted, ignores both clear entries outside the sent range and releases sequences 3–5 cumulatively. |
  | A short ACK with invalid first packet on a matched live call. Repeat with a wrong call number | `ack_short` on the live call and `unmatched` on the mismatched call below the rate limit. Neither reaches ACK range classification. |
  | `A = 3, S = 6`. Send header serial 29 with `F = 3, N = 3`, entries `01 01 01` for 3–5. Then send serial 28 with `F = 3, N = 2`, entries `01 01` for 3–4. Finally send serial 27 with `F = 4, N = 0` | All three pass. No drop. The first two leave `A = 3` and free no cumulative buffers. The last advances `A` to 4 and releases sequence 3. The test asserts no Q26-dependent SACK-history result. |
  | Incoming call, `A = S = 1`. Send a matching ACK of reason ping with request-ack, `F = 0, N = 0`, and a differing service id. Repeat separately with a differing security index | `ack_invalid` only, due to `F = 0`. No mismatch count or diagnostic event, PING-RESPONSE or peer-heard update. |
  | Same incoming call and discrepancy, reason ping with request-ack and `F = 1, N = 0`. The send budget and PING reply interval permit a response, and this is the first mismatch of its kind in the interval | No drop. Accept the ACK, count the corresponding mismatch once, emit its diagnostic, refresh peer-heard time and send one PING-RESPONSE. |
  | On an unverified incoming connection with an outstanding reachability PING and `A = S = 2`, receive reason ping response with its correct body echo, `F = 1, N = 0`. Separately use the same echo with `F = 2, N = 0` | `ack_backwards` only for the first input. It neither verifies the peer nor updates liveness. The second input passes with no drop and verifies the peer. |
  | On a fresh outgoing call with DATA 1 sent, first send an invalid ACK, then a valid BUSY. In a separate run use a valid `F = 1, N = 0` ACK before BUSY | In the first run, `ack_invalid` leaves BUSY eligible. In the second run the ACK adds no drop and closes BUSY eligibility, and BUSY takes `unmatched` below the rate limit. |
  | `A = 3, S = 6` with DATA 6 queued. Receive an empty matching ACKALL, then independently test ACKALL with one payload byte | The empty ACKALL adds no drop and releases sequences 3–5, leaving DATA 6 unsent and unacknowledged. The nonempty ACKALL takes `ackall_length` only. |

- **A32 What an outgoing call sends** (5.7, points 12 and 16). Await Q1.
  Rows marked Q1, row 6 use the narrowed ACK rules. Cases requiring
  feedback ACKs, locally initiated PINGs or a PING response after reply
  DATA wait for their Q1 gates.
  Unless stated, use non-final reply DATA without request-ack, timely
  steps and no competing end. Check caller outcomes at the driver
  (5.12, point 4). Calls stay pending unless the row ends them. By default
  `Completed` gives the reply, `Aborted` the same abort code,
  `ReplyTooLarge` gives `NoReply(ReplyTooLarge)` and `Timeout` gives
  `NoReply(PeerLost)`. For `DeadlineExceeded` expect `NoReply` if sent,
  `NotSent` otherwise, with `ClockFailed` for missing stamps or raised
  doubt and `Deadline` for expiry.

  | Case | Expected result |
  |---|---|
  | DATA 1 read at 0 ms, DATA 2 at 60 ms | One ACK at 60 ms, reason 8, first 3, previous 2, serial 0, `N = 0`. None at 100 ms. |
  | The same, with request-ack on DATA 2 | One ACK, at 60 ms: reason 1, first 3, previous 2, DATA 2's serial. |
  | The same, with request-ack only on DATA 1. Drain sends after DATA 2 | Reason 1 first 2, previous 1, and DATA 1's serial. DATA 2 queues nothing. At 160 ms reason 8 has first 3, previous 2, echo 0 and `N = 0`. |
  | Give the machine DATA 1 at 0 ms. Give it DATA 2 at 100 ms, then run the timer step at 100 ms | DATA 2 queues one pace ACK at 100 ms, reason 8, first 3, previous 2, echo 0 and `N = 0`. The timer step queues nothing. |
  | DATA 1 at 0 ms, the server's ping at 50 ms | One ACK, at 50 ms: reason 7, first 2, previous 1, the ping's serial. |
  | The same, with a ping answered on the connection 100 ms before | No answer to the ping. Reason 8 at 100 ms. |
  | Under the wider rules, read DATA 1 at 0 ms, an eligible server PING with request-ack at 50 ms, and DATA 2 at 60 ms. Run the timer steps at 100 and 160 ms | At 50 ms, reason 7, first 2, previous 1, the PING's serial and `N = 0`. Queuing it sets the baseline to 2 and disarms the timer due at 100 ms. No ACK at 60 or 100 ms. At 160 ms, reason 8, first 3, previous 2, echo 0 and `N = 0`. |
  | DATA 1, 3, 4 and 6 kept, then DATA 2 with request-ack | For DATA 2 one ACK: reason 1, first 5, previous 2, `N = 2`, entries `00 01`. |
  | DATA 1 kept, then DATA 3, final, without request-ack, then DATA 2 with it. Repeat with the flag on 3 and not on 2 | DATA 3 draws reason 3 both times: first 2, previous 3, `N = 2`, entries `00 01`. DATA 2 completes the call with one ACK, first 4: reason 1 with its serial, then in the repeat reason 8 with previous 3 and serial 0. |
  | Q1, row 6 only: DATA 1 at 0 ms, then DATA 3 at 50 ms with request-ack, then run the timers through 160 ms. DATA 2 arrives at 170 ms with request-ack. Repeat with request-ack clear on DATA 2 | No ACK at 50 ms or 150 ms. At 100 ms, reason 8 has first 2, previous 1, `N = 0` and serial 0. After DATA 2, reason 1 has first 4, previous 2, `N = 0` and DATA 2's serial. The repeat queues reason 8 at 170 ms with first 4, previous 3, `N = 0` and serial 0. Neither queues an ACK at 270 ms. |
  | Q1, row 6 only: repeat the gap case with last-packet on DATA 3 and request-ack clear on DATA 2 | The 100 ms ACK is unchanged. DATA 2 completes at 170 ms and queues reason 8 at once, first 4, previous 3, echo 0 and `N = 0`. |
  | Q1, row 6 only: one batch of DATA 1, 3, 4, 6, 2, 5 in that order | No immediate ACK through DATA 2, although `E` reaches 5. DATA 5 closes the last gap. One reason-8 ACK, first 7, previous 6, echo 0 and `N = 0`. No timer ACK. |
  | Duplicate DATA 4 then DATA 37 with `E = 5`, each requesting an ACK. Repeat with DATA 7 held | Reasons 2 then 4, each echoing its packet's serial. Previous 4 with nothing held, 7 in the repeat. |
  | An accepted ACK with request-ack and a reason other than ping | No ACK. |
  | A 65 536-byte reply in order at cap, no events taken. Repeat one byte over cap, then exceed the cap beyond a gap | `Completed` in the first run, window respected, every ACK advertises 32. Otherwise `ReplyTooLarge` at the excess packet, no ACK for it. |
  | One read batch, DATA 1 with request-ack then final DATA 2 without | `Completed`. Reason 1, then reason 8. |
  | One read batch, DATA 1 to 5, with DATA 5 final. Repeat with request-ack on DATA 5 | `Completed`. Drain two pace ACKs, first 3 then first 5, and one completion ACK, first 6. The completion reason is 8, or 1 echoing DATA 5 in the repeat. Further timer steps and a copy of DATA 5 draw nothing. |
  | With the direct owner outside the lab mount, hand off the request at 0 ms for a call due at 100 ms. Read DATA 1 to 5 at 99 ms in one batch with DATA 5 final. Test the turn's ACK drain and separately seed `take()` with those ACKs still queued. Before each drain, in separate runs fire cancel at 99 ms, reach the deadline at 100 ms, or raise doubt on the call's deadline clock at 99 ms. Repeat all three with request-ack on DATA 5 | The machine reports `Completed` at 99 ms and the owner stages it. In each drain refuse both queued pace ACKs (reason 8, first 3 then 5, previous 2 then 4, echo 0, `N = 0`). The only ACK handed over is the reason-8 completion ACK, first 6, previous 5, echo 0 and `N = 0`. In the repeats, also refuse the reason-1 completion ACK (first 6, previous 5, DATA 5's serial, `N = 0`), so nothing is handed over. The caller gets `NoReply(Cancelled)`, `NoReply(Deadline)` or `NoReply(ClockFailed)`, respectively. |
  | Q1, row 6 only: DATA 1 and 2, then the pace ACK's socket attempt returns would-block. Repeat DATA 2, then keep non-final DATA 3. Run through DATA 3's delay deadline. In a separate run, return an OS error on the first attempt at the pace ACK and accept the second | Drop the pace ACK after one socket attempt on would-block. The repeated DATA draws nothing and DATA 3 alone arms the timer. One reason-8 ACK 100 ms after DATA 3, first 4, previous 3, echo 0 and `N = 0`. After the OS error, make exactly one more socket attempt with the same ACK. |
  | After handing off the request, seed the first-read machine with 4,159 ACKs for other calls. At 0 ms read DATA 1 with request-ack. Without draining, at 1 ms read DATA 2 with request-ack | At 0 ms, queue reason 1, first 2, previous 1, DATA 1's serial and `N = 0`, reaching 4,160 entries. At 1 ms the enqueue fails and the call ends with `ProtocolViolation`, `sent_any` true. Purge its queued ACK, leaving the other 4,159 entries. No ACK for the failed call is handed over. |
  | One read batch, DATA 1 with request-ack then a call ABORT. Repeat with over-cap DATA instead of ABORT | `Aborted`, then `ReplyTooLarge` in the repeat. Nothing sent in either run. |
  | Silent peer, T = 10 s then 60 s. Wait 5 s for a channel. Request DATA 1 would block for T + 1 s, then succeeds with `post` 1 ms after `pre` | No PING or timeout while queued. Five PINGs at KT intervals from `post`, then `Timeout` at T from `post`. No sixth PING. |
  | Silent peer, T = 60 s + 1 ns. Repeat with T and deadline both 60 s from first acceptance | Five PINGs 10 000 001 µs apart, then `Timeout`. In the repeat five 10 s apart, then `DeadlineExceeded`. |
  | Keep DATA 1. First timer step KT after that read. Repeat at 3 KT | One PING, first 2, no reason 8 in either run. Next PING KT after queuing that one. |
  | Keep DATA 1 read 100 ms before the deadline. Next timer step at the deadline | `DeadlineExceeded`. No send or serial at that step. |
  | Completing DATA read at the deadline before the timer step. Repeat with a read 1 ns earlier and delivery after the deadline | `DeadlineExceeded` and `unmatched`. In the repeat `Completed` and the last ACK, subject to the lab send rule in 5.7, point 16. Both callers get `NoReply(Deadline)`. |
  | Non-final DATA read at T of silence, before the timer step | `Timeout` and `unmatched`. |
  | A start waits for a channel, deadline 10.000 s. Next input is the occupant's completing DATA read at 10.005 s | The start ends `DeadlineExceeded` without a channel, call number or serial. The occupant returns `Completed`. |
  | Free channel, start at its deadline. Repeat 1 ns before it, holding time fixed through the 50 ms margin check | `DeadlineExceeded` without a channel, call number or serial. The repeat takes a channel then ends `Cancelled` at the check. Both have `sent_any` false and give `NotSent(Deadline)`. |
  | Close with request DATA 1 queued. Driver settles before the machine sees the close. Repeat in reverse order | `Cancelled` in the first run, `Fenced` in the repeat. Both stay unsent and give `NotSent(Closed)` once. |
  | Margin met, request DATA 1 accepted with DATA 2 queued in the wider driver. `post` is past deadline. Repeat with `post` unreadable and separately with doubt latched | Wider driver: at hand-off `Cancelled`, `sent_any` true. Caller gets `NoReply(Deadline)`. Driver records one late-hand-off event and increments its counter once. No DATA 2 or ABORT. Q1 machine: `DeadlineExceeded`, `sent_any` true, and one increment of the late counter. |
  | Completing DATA read before the deadline. A read on the other socket and a start follow after the deadline, all before delivery | Machine takes the completing DATA first. `Completed` and the last ACK, subject to the lab send rule in 5.7, point 16. Caller gets `NoReply(Deadline)`. |
  | T = 60 s, request acknowledged 5 s ago, then silence. Suspend 300 s with 120 s left on a boot deadline. Repeat with 600 s left | `DeadlineExceeded` on waking. Repeat sends nothing on waking, first PING after 5 s awake, `Timeout` after 55 s awake. |
  | Four calls hold the channels, the fourth with request DATA 1 queued. Two starts wait, one with its deadline 1 ms away. The driver settles the fourth call as abandoned. The next input, stamped 2 ms later, is a newer start. Repeat with no input | The first start ends `DeadlineExceeded` without a channel, call number or serial. The second takes the freed channel, and the newer one waits. In the repeat a timer step follows with no wait and does the same. |
  | The same channel frees with both starts still live and the earlier start's deadline later than the second's | The earlier start takes the channel. |
  | One sent call, one waiting for a channel, request DATA 1 queued for a third. Datagram stamp fails | All three end `DeadlineExceeded`. Only the first has `sent_any` true. No send. Discard the datagram. |
  | As above, then an unstamped start and unstamped close. Start on another connection with a fresh stamp and deadline | The unstamped start ends `DeadlineExceeded` unsent. The close acts. The last start sends DATA 1. |
  | Sent calls with boot and awake deadlines. Next stamp raises boot doubt only. Repeat with both counts raised | `DeadlineExceeded` on boot alone, then on both in the repeat. The unaffected awake call continues. |
  | One batch, ping then call ABORT. A new call on that connection gets a ping 100 ms later | `Aborted`. Neither ping gets a response. The removed response started `rx.ping_reply_interval`. |
  | Three sent calls, first two on one connection, third on another. Without a stamp cancel the first. Separately close its connection. Repeat both stamped at deadline | Cancel gives `Cancelled` and `NoReply(Cancelled)`. Close gives each affected call `Fenced` and `NoReply(Closed)`. All others end `DeadlineExceeded`. No ABORT. |
  | Request DATA 1 would block, then succeeds on retry. Separately deliver a cancel or a deadline timer step before retry | `S` stays 1 until acceptance, then 2. The retry has a fresh serial. Cancel gives `Cancelled` and `NotSent(Cancelled)`. Expiry gives `DeadlineExceeded` and `NotSent(Deadline)`. Both leave `sent_any` false, no retry or ABORT. |
  | A first send keeps returning "would block". Report writable after 100 ms, then immediately after each retry. Repeat without writable reports | First retry at 100 ms, then waits of 1, 2, 4, 8 and 10 s, capped at 10 s. In the repeat the first wait is 1 s, then the same backoff. |
  | Request DATA 1 stays blocked. Receive valid DATA, ACK ping (`F = 1, N = 0`, request-ack), ACKALL, BUSY and call ABORT below the rate limit. Run timers through T of waiting, then at deadline before the next retry | Five `unmatched` drops only. No PING, answer or `Timeout`. At deadline `DeadlineExceeded`, `sent_any` false and `NotSent(Deadline)`. |
  | The send of request DATA 1 returns an error other than "would block". Repeat with a second error, then with "would block" on the second send | Same bytes in both sends, `post` after the second, `S = 2`, `sent_any` true. A valid reply completes the call. Count each error other than "would block" toward the hints. With two failures and silence, the usual retransmission timer runs until `Timeout`. |
  | "Would block" on a retransmission, ACK, PING, BUSY, ABORT or RESPONSE | Nothing stays queued. The retransmission next runs at its timeout, and the next PING comes KT after the dropped one was queued. |
  | An error other than "would block", twice, on a retransmission, ACK or PING | Two sends of the same bytes and two errors counted as hints. The retransmission or PING next runs on its usual timer. |
  | DATA 1 and 2 of a request are queued, and the send of DATA 1 would block. Repeat with DATA 2 blocked until after the deadline | DATA 2 is not tried before DATA 1 is accepted. In the repeat `DeadlineExceeded`, and DATA 2 is never sent. |
  | User cancels before request DATA 1 is accepted. Repeat after acceptance. Two more packets arrive for each ended call | `Cancelled` both times. First `NotSent(Cancelled)`, then `NoReply(Cancelled)`. No ABORT. Later packets are `unmatched` and draw nothing. |

  **Growing sender window.** Start with a window of two DATA packets.
  The sender uses the cumulative first-packet field of ACKs the socket
  accepts. Double the window when ACKs advance it after a full burst,
  up to `rx.recv_window`. Send in order, without loss or repeats. The
  last DATA carries last-packet. Drain the ACKs between bursts. Run the
  timers at the current virtual time, without advancing to the delay
  deadline to release a blocked sender. Every row completes in each
  flag pattern. Assert every ACK's fields, the exact reply, and silence
  after completion.

  | Reply DATA packets | Request-ack clear | Request-ack on DATA 1 only | Request-ack on every DATA packet (upper bound for any pattern) |
  |---:|---:|---:|---:|
  | 1 | 1 | 1 | 1 |
  | 2 | 1 | 2 | 2 |
  | 3 | 2 | 2 | 3 |
  | 8 | 4 | 5 | 8 |
  | 47 | 24 | 24 | 47 |
  | 187 | 94 | 94 | 187 |

  With request-ack clear, the 3, 8, 47 and 187 cases stall at the first
  full window if the pace ACK is removed. The 1 and 2 cases fit in that
  window and check the completion ACK.

- **A33 First anonymous contact** (5.7, point 14; 5.10, point 11;
  Q1, row 8). Use SR4's first-contact forms and a simulator socket
  that reports actual acceptance. Use the 65538 and 213 results of
  callbacks.md 5.1.1, point 2. Each row fails with its named
  guard removed. The table covers the sponsored path.

  | Start and inputs | Result |
  |---|---|
  | Valid question before admission, before accepted outgoing DATA, and after an outgoing send error counted as handed. Repeat after actual acceptance, with wrong peer port, local generation, service or security index, then with all fields right | Only the last can draw a reply. No earlier input claims a slot or changes a send quota. |
  | Admit a 65538; repeat it before the send, after acceptance and after the ACK. In a separate run send a higher valid 213 before acceptance, then again after acceptance with the identity ACK omitted | One identity DATA only. The early higher start leaves the queued reply intact. The later higher start replaces the call and draws one header-only DATA. |
  | SC4 restart order: with the opening call live, send 65538 as call 3 (repeat with 4) on connection word X. Send 213 as call 1 on X + 4 with the same epoch before the first reply is accepted, then again after acceptance without its ACK. Repeat with the ACK | The early 213 leaves the queued reply intact. The later 213 replaces the slot's wire identity and sets the watermark to 1 at its socket attempt. The rate entries survive replacement. |
  | Answer a 65538, or fail its one send. Then ask again from the same server on the same outgoing connection with a higher number, or on a new wire identity, just before and at one boot-clock second. In a second run let a forged question on another wire identity take the first answer | Before the second has passed the question is refused and leaves the slot, watermark and quotas alone. At the boundary the same number draws one identity DATA. |
  | Drop the reply or ACK | No retransmission. The reply deadline or sponsor's end retires the call. |
  | Exhaust a rate quota before a valid 213 start. Separately, let the quota fill between the start check and the send check. Retry the same wire identity and call number once the quota has room. Run with a new slot and with an existing slot on the same or a different wire identity | The refused call makes no attempt and spends nothing. Any slot made for it is freed. An existing identity and watermark stay as they were. After recovery the same number is answered. |
  | Attempt a 213 reply with the socket returning would-block or another error, then retry the same wire identity and call number after the rate window | The attempt spends its allowance and commits the identity and watermark. The repeat is dropped. |
  | Deliver a matching ABORT before a queued 213 send. Repeat after a socket-accepted reply before its ACK. Replay the same wire identity and call number after each | Before the attempt, ABORT purges the reply and the repeat is answered. After the attempt, ABORT ends the live call and the repeat is dropped. |
  | Try an early matching ACK, then after acceptance try the matching plain ACK at 46, 64 and 65 octets. Repeat the accepted case with extra octets within the cap | Only the 65-octet and longer post-acceptance forms end the call. |
  | Try nonfinal DATA, channel 1, flags `0x0d`, 205, an unknown procedure, a wrong-length 213 and a 65538 inside the address's rolling second. Use call `2³¹ − 1` on the current and on a different wire identity, both without a slot and with an accepted live reply. Follow each with a valid 213 at the same candidate number and, in a separate run, below it but above any watermark on its wire identity | Each invalid input changes only a count. The valid start takes effect. |
  | In a multi-call fixture with a committed watermark, complete the sponsor with a new reply queued. Keep two eligible calls on its connection, one with a later start but earlier request acceptance | Drop the incoming call and queued reply. The committed watermark stays. The next valid start takes the eligible call with earlier request acceptance. |
  | Spend a large reply. Vary incoming identity, then outgoing connection, peer port, local generation and admission period within a second. Repeat on 33 eligible addresses | No repeat of the large allowance to that address inside its window. At most four packets and 552 octets per address, 32 and 14,976 total. |
  | With prior rate entries and unsent 65538 replies queued, fail the pre-send sample. Repeat with a boot doubt rise and an awake-deadline sponsor. Try starts just before and at one boot-clock second from the first good stamp after failure or from the stamp reporting the rise, respectively | Doubt purges queued replies. During the wait no start changes a slot or watermark and nothing is spent. At the boundary retire the older rate entries and answer the same unattempted number on an eligible sponsor. |
  | At slot and byte caps, interleave excess unknown inputs and traffic from one known hostile source with an eligible other server and outgoing replies. Rebind or complete a closing with an answer queued, then replay its old numbers before and after a new accepted fileserver request | No excess state, receive pause or stale queued send. Timers and outgoing sends run between batches. Replay before fresh eligibility draws nothing. After it, any answer uses only the new state's checks and quotas. Test-cell delivery and timing under load are still ADR 0015, row 3. |

  **Idle reply cases for a mount.** End the outgoing call before the
  first incoming request, and separately between preparing and sending
  its answer. The answer can leave while the same connection remains
  eligible. Retire the outgoing connection while admission stays Open,
  before the incoming call or between preparing its reply and the send.
  Repeat with a different port, a new connection before accepted DATA,
  deferred retirement, Closing, expiry across suspend, boot doubt or a
  failed guard sample. Require no send. With a valid guard and full
  socket, require one spent attempt and no retry. Plant sponsorship by an ended connection,
  use of the preparation stamp and retry on a full socket.

  **Load measurement for row 3.** In the isolated test venue, for
  10 s offer 4,096 callback datagrams per second from unrelated
  sources and 1,024 per second from one eligible hostile source.
  During the flood start a permitted read at another server on the
  same socket with a 5 s deadline, and record its callback and read
  results, Rx drop counts, socket drops and peak bytes. Require the
  read and its needed answers within that deadline, while the stated
  packet and byte caps hold. Repeat on both families the build
  supports. Test the delivery of genuine breaks under this load
  when the in-flight fence exists.

- **A34 Single-packet read request DATA 1 retransmission** (5.7, points
  2, 3, 6, 11 and 12; 5.11; 5.12, point 4; section 6, points 2 and 11;
  [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface);
  Q1, rows 3, 5 and 9). Run on a seeded simulated link and the direct
  owner. Each row tests one decision with one planted fault that only
  that row catches `[OWN]`.

  | Case | Required result | Planted fault |
  |---|---|---|
  | Eligible and not eligible | Start with default (ineligible) and with opt-in read eligibility; drop first DATA 1 on both. Only the eligible call resends; the default sends once and fails at deadline. | Enable retransmission by default for all calls. |
  | First copy lost | Eligible call; drop initial DATA 1 (`0x05`). At 1 s awake resend DATA 1 with flags `0x07` and same payload; reply completes. | Drop retained request bytes at first hand-off. |
  | Doubling and cap | Drop all copies on a 60 s silent call and a 20 s call. Resends fire at 1, 3, 7, 15, 25, 35, 45 and 55 s awake (4 on 20 s); T is not extended. | Keep a fixed 1 s interval or double past `rx.rto_max`. |
  | New serial | Drop two copies; each resend carries a strictly new serial. | Reuse the first send's serial on a resend. |
  | Same call, one model dispatch | Deliver both initial DATA 1 and 1 s resend to a simulated server (model-only deduplication check, not a real-server proof). Same epoch, connection id, channel, call number and sequence 1; model dispatches once; `first_sent`, handed ticket, callback eligibility and idle binding stay unchanged. | Allocate a new call number or overwrite `first_sent` on resend. |
  | Uncertain first send | First send errors twice (`Uncertain` on time). Sets `sent_any` and `S = 2`, admits matching input, arms T and RTO, and keeps callback eligibility unset even after a later accepted resend. | Require definite acceptance for `S = 2`/lookup, or grant callback eligibility on resend. |
  | Receipt by `F = 2` | Deliver accepted `F = 2, N = 0` ACK at 0.5 s and separately after resend becomes ready before attempt. Advances `A` to 2, clears timer and ready resend, frees bytes; zero resends. | Keep resending or leave a ready resend queued after `F = 2`. |
  | Receipt by positive report | Deliver accepted `F = 1, N ≥ 1` ACK with entry 0 bit 0 set (`01`) at 0.5 s. Keeps `A = 1`, clears timer and ready resend, frees bytes; zero resends. | Ignore a positive first selective report. |
  | Positive then negative | Deliver `F = 1, N = 1` (`01`) then `F = 1, N = 1` (`00`) or `F = 1, N = 0`; separately deliver `00` alone, `N = 0` alone, invalid `F = 0`, and post-`A=2` backwards `F = 1`. Positive then negative refreshes T without rearming; negative or `N = 0` alone refreshes T and keeps resending; invalid/backwards does neither. | Rearm RTO on a later negative report, or stop resend on a negative or `N = 0` report. |
  | ACK for copy one after copy two | Drop reply, send copy two at 1 s, then deliver accepted `F = 2` (or positive `F = 1`) ACK echoing copy one's serial. Stops resend by call and range regardless of echo. | Require ACK echo to match the latest resend serial. |
  | First reply with a gap | Deliver valid reply DATA 2 (gap at 1) at 0.5 s. Stops resend and clears ready work at once; zero resends at 1 s. | Wait for contiguous reply DATA 1 before stopping resend. |
  | Reply lost | Deliver DATA 1 to model server and drop all reply DATA and receipt ACKs; separately deliver `F = 2` ACK and drop reply DATA. Without receipt evidence, resends stay on the same call (one model dispatch) until deadline or T; with `F = 2`, zero resends and fail `NoReply`; no replacement call. | Start a replacement call when the reply is lost. |
  | `WouldBlock` and error lose copy | On a due resend inject `WouldBlock` (with immediate writable signal), OS error, and interruption separately. Exactly one socket attempt each, no same-hold repeat, no writable early retry; next resend arms from post awake sample; non-`WouldBlock` error counts one hint. | Repeat a resend in the same hold on error or wake a resend on `Writable`. |
  | Each guard cause after readiness | Arm a resend, then before its attempt inject each guard cause in [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface): cancel, already-ended/ABORT, stop/Closing/deferred retirement, permit/policy/generation/network loss, T expired, deadline expired, clock fault/awake doubt/regression/overflow. Zero pre-guard socket attempts, exact machine and owner verdicts, one settlement. | Skip a pre-attempt guard check or invert guard precedence. |
  | Route location link ends | Borrow a route pair, hand off file call, then end the pair's location link/permit (and separately cross route end alone before call deadline) before resend. Zero resends; location loss gives `NoReply(Closed)`, route-end alone gives `Stale`. | Check only the active file link and call deadline. |
  | Suspend across deadline | On 20 s boot deadline, suspend 5 s at 0.5 s awake (resend at 1 s awake / 6 s boot, not on wake); separately suspend 25 s crossing boot deadline while awake RTO is pending: end `DeadlineExceeded`/`NoReply(Deadline)` on wake with zero resends. | Run RTO on the boot clock, or send a pending awake resend past boot deadline. |
  | Late tick sends one | Advance awake clock from 0 s to 10 s in one tick. Exactly one resend leaves; next RTO arms once from post sample. | Emit catch-up resends for every missed interval in one tick. |
  | Due time in wait and receive guard | Inspect `Machine::due()` while RTO is pending, after readiness clears it, and during a receive batch crossing RTO. `Owner::poll` leaves `wait_read` within 10 ms and `receive_after` breaks at RTO; readiness clears due. | Omit RTO from `Machine::due()` or leave it published after readiness. |
  | Bytes freed before growth | Cap byte account so 1,416 B retained request plus reply gap or prefix growth fits only if request bytes free first; deliver reply DATA 1 and separately DATA 2. Request bytes free after validation and before gap/prefix allocation; resend reuses the 1,444 B send workspace. | Grow reply gap or prefix buffer before freeing retained request bytes. |
  | Counter | Check `request_retransmits`: 1 per resend socket attempt (accepted, `WouldBlock`, error or interruption) and 0 for purged, cleared or guard-refused resends. | Count purged/refused resends or double-count attempts. |
  | Lab mark | Reach lab sending mark before a due resend and separately on post sample. Pre-attempt sends nothing and cuts off; post sample cuts off; at most 19 resends per 20 s request and 89 per 90 s mark. | Omit lab destination or mark check on a resend. |

### 10.6 Gaps

- Peer behaviour is OBSERVED only for the cases in 12.1. See 10.1 for
  the reduced fixtures and Q1 for the remaining capture work.
- Q26 gates transmit-window and retransmission work on reordered ACKs.

- ADR 0006's test 14 is the test cell's, not this crate's.
- A13 and A14 need the driver and the callback service; until both
  exist they run against the simulator's driver model.

## 11. Revisit if

From the working decisions this rests on:

- ADR 0004, C3: "the M2a simulator cannot replay a failing schedule from
  its seed, or a measured workload needs more concurrent waits than a
  bounded pool of threads can hold."
- ADR 0004, C4: "a boundary below forces a dependency that point 4
  forbids, or the first implementation of a crate shows it has no content
  of its own."
- ADR 0004, C30: "the M2 tests show a NAT or firewall that maps the
  callback port differently from the calling port, or one `rx` thread
  limits measured throughput."
- ADR 0004, C31: "a fileserver offers rxgk-protected callbacks to
  clients (then a protected break is authoritative evidence under C24),
  or the test cell shows a callback procedure this table lacks."
- ADR 0004, C32: "M2 measurements against the test cell and through NAT
  show the intervals below serve stale data or cost too many
  revalidations."
- ADR 0004, C39: "M2 load tests show the fixed set starves a class of
  work, or lock-order checks find an RPC wait under a lock that cannot be
  restructured."
- ADR 0004, N45: "the M2b rxgk profile record (N25) shows that rekeying
  must be visible above the security-class interface."
- ADR 0006, decision 2, point 1: "a supported server mishandles a random
  epoch or connection id, or relies on connection ids unique beyond their
  connection's life."
- ADR 0006, decision 2, point 2: "M2 measurements show failover too slow
  because of it."
- ADR 0006, decision 2, point 3: "the test cell shows genuine
  incoming-call ABORT or BUSY traffic that this point handles wrongly."
- ADR 0006, decision 2, point 4: "a supported server rejects the
  keepalive's identity (its random epoch, connection id or call number)".
- ADR 0006, decision 2, point 5: "C32, point 3, is revisited, or the test
  of assumption A14 settles how a server reports a lost callback."
- ADR 0006, decision 1 (Firm; a superseding ADR): its three triggers,
  including test 14 showing peers' service id or security index on
  control packets differ from what this specification records.

This specification's own choices:

- a capture shows a genuine peer sending something 5.4 drops: an ABORT
  payload other than 4 bytes, a BUSY or ACKALL with a payload, a
  datagram above 1444 bytes, a jumbogram, an IPv4-mapped source, a
  CHALLENGE or call-0 ABORT with a call number or channel this
  specification does not expect, or a genuine extended ACK with an
  incomplete post-table area, an out-of-bound trailer count, or fewer
  word bytes than it declares. Record the layout and peer behaviour
  under Q14 before revising the local rule.
- A capture shows a genuine peer sending an ACK for a live call with
  first packet zero. Record the call phase, reason and N, and revisit
  the `ack_invalid` rule in 5.7, point 6 under Q13.
- a labelled type-`0x0d` exchange shows that interoperability needs
  an answer (Q21);
- the test cell accepts a random first call number (5.6, point 3; ADR
  0006, item 4);
- a peer needs epoch 0 or connection id 0 (5.6, point 1);
- a peer changes bit 31 in a reply to an IronAFS-initiated call, which
  fails the whole-word lookup (5.6, point 6 and Q4);
- a peer answers a full ACK ping but fails to answer the 46-byte
  reachability PING (5.10, point 7 and Q7);
- a genuine callback arrives with a security index other than 0, or a
  service id the callback service does not register (5.10, point 1);
- a measured workload is limited by `rx.recv_window`, the absence of
  jumbograms, or the fixed packet size;
- a user needs a reply larger than it can hold whole (5.7, point 16,
  rule 4);
- a run or a capture shows a server that reads the previous-packet word
  or the echo in a way 5.7, point 16, rule 1 does not meet, or that
  stalls, sends again or gives up under its rules 2, 3, 5 or 6, or needs
  an ABORT for a cancelled call (Q29);
- a genuine server keeps sending on a call longer than `rx.peer_linger`
  after IronAFS ended it (section 13, Q3);
- the callback service's tests show the caps of 5.2 drop genuine breaks
  in normal operation;
- X1 is revised (register row E5).

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| X1 | SPECIFICATION | "Rx protocol specification draft", Nickolai Zeldovich, updated by Jeffrey Altman, 24 July 2026, register of editions row E5 ([README](README.md)), AFS Assigned Numbers Registry. Cited by heading: "Introduction", "Rx Connections", "Packet Types", "Call Layer" (with its parts "Round-trip time computation", "Packet retransmission", "Keepalive and Timeout" and "Flow Control"), "Jumbograms", "RPC Layer", "Packet Formats and Protocol Constants". Its section "Historical Implementation Notes" was not read and is not cited; it is excluded by name (README, "Sources and provenance", rule 12). The "Debugging" section's references to another implementation's files and structures, and the "References" entries that point at an implementation's source, are not used. A lead only (rule 14). Claims it supports on its own are UNVERIFIED. The OBSERVED claims draw on 12.1. Also claim record rows `[DRV-084]`, `[DES-056]`, `[ADR-002]` and `[ADR-006]` ([claim record](../reviews/2026-11-20-adr-0004-claims.md)), re-read against this edition. | 3, 4, 5, 6, 10 |
| X2 | SPECIFICATION | RFC 4291, "IP Version 6 Addressing Architecture", R. Hinden and S. Deering, February 2006, register of editions row E6 ([README](README.md)), <https://www.rfc-editor.org/rfc/rfc4291>: §2.5.5.2, "IPv4-Mapped IPv6 Address" | 5.4 |
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md): constraint 4; C3, C4, C5, C6, C19, C20, C24, C28, C30, C31, C32, C34, C37, C39, C46 ([part 1](../adr/0004-architecture-1-core.md)); O1, O3, O5, O6, O12, O15, O16, O23, O47 ([part 3](../adr/0004-architecture-3-operations.md)); N5, N6, N7, N31, N45 ([part 4](../adr/0004-architecture-4-negotiation.md)); A12, A14 | 1, 2, 5, 8, 9, 11 |
| D2 | DECISION | [ADR 0006](../adr/0006-rx-unprotected-packets.md), accepted 2026-11-21: decisions 1 and 2, "Specification items for the Rx specification" and its tests 1 to 14 | 1, 3, 5.6, 5.9, 5.10, 8, 9, 10, 11 |
| D3 | DECISION | [ADR 0001](../adr/0001-licence-and-dont-copy.md), "Don't copy" and "Test tools and test data" | 10, 12 |
| D4 | DECISION | [Coding standards](../coding-standards.md), rules 1 to 3, 7, 8, 15 and 20 | 5.2, 5.4, 6, 7, 10 |
| D5 | DECISION | [xdr.md](xdr.md): the codec the RPC layer runs over Rx's delivered bytes | 2 |
| D6 | DECISION | [seams-and-scheduling.md](seams-and-scheduling.md), 5.3, points 1, 2 and 4: the stamp, the deadline and the doubt counts; 5.4, points 2 to 4: the clocks, the call owner's checks and the send lock | 5.7, 5.12, 10, 13 |
| SA1–SA28 | OBSERVED | Stage A black-box campaign, 2026-12-08. Venue, run and record locators in 12.1. | 3, 5, 9, 10, 13 |
| SB1–SB8 | OBSERVED | Five recorded runs of an unshipped lab prototype against released servers, 2026-12-22 and the night after. Provenance remains MISSING as listed in 12.1. | 5.6, 13 |
| SC1–SC23 | OBSERVED | Second stage A black-box campaign, 2026-12-12. Run, windows and method in 12.1. | 5, 13 |
| SR1–SR5 | OBSERVED | Third lab campaign, repeat of recording 001 and answer runs, 2026-12-26 UTC. Venue and evidence in 12.1. | 5, 13 |
| O | OWN | Every point tagged `[OWN]`, with its reason in place | 5, 6, 7, 8, 9, 10 |

No other implementation's source, test data or interface definitions
were read for this specification, and none are cited. It describes Rx in
IronAFS's own words and quotes no text of X1, which carries no licence
notice (register row E5). The field names and values in 5.1 are
functional facts. The test values of section 10 are IronAFS's own.

### 12.1 Observed behaviour

**EXECUTED.** The owner signed the record for run
`P20261208T150938Z-c5e368826004` on 2026-12-08 UTC, from 15:09:38Z
to about 15:43:48Z. The venue was the observation lab of issue #51.
Disposable VMs ran on isolated virtual segments with no route outside.
The guests ran Debian unstable, pinned to the Debian snapshot archive
at 2026-08-15 (00:00:00 UTC), with Linux 7.1.8 (Debian package
`7.1.8-1`).
The client, database server and both fileservers used Debian's OpenAFS
1.8.16.1-1 packages. The stock client was run as a black box. The realm,
cell, users and data were synthetic. All client-facing traffic used
the null security class.

Tcpdump 4.99.6 (Debian package `4.99.6-2`) captured both sides of a
forwarding hop between the client and server segments. The 110, 1353
and 75 client-facing UDP datagrams in the three windows matched byte
for byte across the hop. The layouts
come from raw UDP bytes, with no protocol analyser decoding. Timings
use differences between capture times on the same side. The raw
captures, manifests and reduced byte tables are kept in the private
campaign record, outside this repository. This is one venue and one
server release. Each observation applies only to its captured cases.

| Window | Observation id | Stimulus |
|---|---|---|
| 001 | `OBS-7122f0e01c5f4e22-001` | Cold volume lookup and first fileserver calls |
| 002 | `OBS-7122f0e01c5f4e22-002` | Read of a synthetic test file |
| 003 | `OBS-7122f0e01c5f4e22-003` | Idle interval of 600 s between stimulus markers |

C and S mark the client-facing and server-facing capture sides. Numbers
are one-based pcap record indices, including skipped records. Spans
enclose the records selected by the stated type, sender or call. Byte
offsets are decimal, zero-based from the start of the UDP payload.

1. **SA1. Header boundary and byte order.** The observed DATA, ACK and
   type-`0x0d` forms have a 28-byte header. DATA includes both empty
   replies and requests with different first body words. The ACK body
   starts at byte 28. In 002 its bytes 28–31 are zero (SA19) and its
   fields vary from byte 32 onward. Type `0x0d` has one byte after the
   header. See 001 C1,4,14,48,87 / S1,4,17,54,89, lengths and bytes
   20–31 where present, and 002 C6,7,9,12,22 / S4,5,7,10,20, byte 28
   onward. Big-endian sequence and serial readings give unit
   increments, for example in 002 C10–16 / S8–14, bytes 12–19.
   The values leave signedness at the limits open.
2. **SA2. Epoch word.** Bytes 0–3 stay constant within each captured
   client-facing DATA/ACK call. The client repeats one word across
   peers and calls. Bit 31 is set on every such DATA/ACK packet,
   including on calls the fileservers start. See 001 C1–82 / S1–88,
   including C10–15,44–55 / S13–18,50–61, and 002 C5–1327 / S3–1325
   and 003 C77–79 / S87–89, bytes 0–3 and type byte 20. "One word"
   holds for one client lifetime: a restarted client uses another
   (SC2). The choice of the lower bits and the effect of bit 31 remain
   open (Q4 and Q17).
3. **SA3. Connection word.** Bytes 4–7 distinguish the two initiators
   talking on the same peer pair in 001 C41–43,50–51 / S44–46,56–57
   and C44–49 / S50–55. Two client-initiated words to one peer
   interleave at 001 C41,52,72 / S44,58,78. The low two bits are 00
   on the DATA/ACK calls in 001 C1–82 / S1–88, 002 C5–1327 / S3–1325
   and 003 C77–79 / S87–89. The endpoint pair and both words in
   001 C80–82 / S86–88 recur in 002 C5–9 / S3–7, with call 4 followed
   by call 5 across the gap. See bytes 0–11. The second campaign
   shows one identity continuing across its windows while the client
   was not restarted (SC3), and low two bits of 1 and 2 on parallel
   calls (SC5). A fourth channel and other peers remain open (Q17).
4. **SA4. Call number.** In 001 the six client-facing DATA/ACK
   identities each start with observed call number 1 and increase
   by 1 within the identity (C1–82 / S1–88). DATA replies and ACKs
   repeat the call number. Examples are calls 1 and 2 in 001 C1–6 /
   S1–6 and calls 5 and 6 in 002 C5–87 / S3–85, bytes 8–11.
   In 002 the observed starts continue through 10 on one identity
   (C5,10,88,403,710,1014 / S3,8,86,401,708,1012). The 003 idle
   probes carry call number zero (SA27). The meaning of zero in
   general and acceptance of other first numbers remain open
   (Q2 and Q17).
5. **SA5. Call shapes.** An initiator DATA at sequence 1 starts each
   counted instance. Counting by call number, low connection-word
   bits, service slice and first body word gives 31 client-facing
   instances and 25 distinct tuples. There are nine distinct
   service-slice and first-word pairs even when the call number is
   ignored. See the starts in 001 C1–82 / S1–88, 002 C5,10,88,403,710,1014 /
   S3,8,86,401,708,1012 and 003 C77 / S87, bytes 4–15, 20–21 and
   26–31. The first word is an opcode candidate.
6. **SA6. Sequence.** In the captured DATA exchanges, each direction
   starts at sequence 1 independently. In call 6 the request at
   002 C10 / S8 is sequence 1 and the reply at C11–82 / S9–79
   advances from 1 to 47. The observed ACKs carry zero, including
   C12,87 / S10,85. The 003 idle probes also carry zero, for example
   C5 / S3. See bytes 8–15 and type byte 20. Other types remain open.
7. **SA7. Serial.** The observed serial counts are separate for each
   sender and identity and span DATA, ACK and successive calls. The
   client sends serial 1 on four different identities in 001
   C1,7,41,52 / S1,7,44,58. Same-call ACKs in 002 C51→52 / S50→51
   carry 29 then 28 on both sides. This contradicts a strict +1 rule
   in wire order. On the same fileserver-initiated endpoint pair
   and words, the client answer carries 2 at 001 C14 / S17 and 1
   at 003 C78 / S88. The gap leaves the cause open. A restarted
   client answers a fileserver's old connection with serial 1 (SC4);
   whether this client had been restarted is not recorded. See bytes
   0–21, especially 16–19. The pair 29 then 28 is a matter of capture
   order: in serial order first packet never falls (SC22). "Separate for
   each identity" holds for identities whose connection words differ
   above the low two bits: words that differ only there share one count
   (SC5). Wrap and allocation by other peers remain open (Q17 and Q18).
8. **SA8. Type byte.** Byte 20 distinguishes DATA (`01`), ACK
   (`02`) and `0d`. For the DATA and ACK sequence and body
   differences, see 002 C10–22 / S8–20, bytes 12–15 and 28 onward.
   The UDP inventory has only these three types (001 C1–126 /
   S1–144, 002 C1–1369 / S1–1381, 003 C1–113 / S1–133). The 130
   client-facing type-`0x0d` datagrams have flags `04` and one zero
   body byte (bytes 20–21 and 28). See SA27 for the layout of the
   003 idle probes. VERSION, DEBUG and other optional and control
   exchanges remain unobserved (Q21 and Q22).
9. **SA9. Direction flag.** Bit 0 at byte 21 is set on the initiator's
   DATA and ACK and clear on the acceptor's in the observed calls.
   Compare the client-started 001 C7–9 / S7–9 and the fileserver-
   started 001 C10–12 / S13–15 and 003 C77–79 / S87–89. The
   observed `0x0d` packets have bit 0 clear (SA8). The direction
   rule on other types remains open.
10. **SA10. Request-ack flag.** On each of the five longer replies in
    002, sequences 1, 2 and 3 set bit 1, and a code-1 ACK echoes the
    serial of each. There are 15 pairs. The delay between packets is
    85–139 µs on C (C407→409 and C14→16) and 111–153 µs on S (S405→407
    and S89→91). Examples are C11,13,14 → C12,15,16 / S9,11,12 →
    S10,13,14. See DATA bytes 12–21 and ACK bytes 40–44. The code-6 ACK
    ping also sets bit 1 (SA25). "1, 2 and 3" is not every reply's
    pattern: the second campaign's shorter replies set fewer, two
    replies whose first packet was sent again set five, and every resent
    packet sets it (SC6, SC15). SC14 has the ACKs that echo the reply
    packets resent in its window 004.
11. **SA11. Final DATA flag.** The captured requests each have one
    DATA packet with sequence 1 and bit 2 set. See 001 C1–80 /
    S1–86, 002 C5–1014 / S3–1012 and 003 C77 / S87, filtering on
    client-facing DATA with bit 0 set. In 002 the final reply DATA
    have bit 2 set (C8–1325 / S6–1322, DATA with bit 0 clear).
    The two-packet reply in 001 changes flags from `02` to `04`
    (C25→27 / S28→30). The 28-byte empty
    replies carry `04` (001 C14,48 / S17,54 and 003 C78 / S88).
    See bytes 12–15 and 20–21. The captured `0x0d` packets also set
    bit 2 (SA8).
    Its meaning there remains open.
12. **SA12. Bit 3.** In 002, all 640 fileserver DATA packets with
    bit 3 set have another same-call sequence. Another 146 nonfinal
    DATA packets have it clear. Compare C17,18 then C19 / S15,16
    then S17, bytes 8–15 and 20–21. It is clear on the ACKs
    (C6–1327 / S4–1325, type `02`). Sender intent and receiver
    use remain open (Q10).
13. **SA13. Bit 5.** Set on all captured ACKs and clear on DATA.
    See 001 C1–82 / S1–88, 002 C5–1327 / S3–1325 and 003 C77–79 /
    S87–89, bytes 20–21. Slow-start and jumbo semantics remain
    open (Q10 and Q20).
14. **SA14. Bits 4, 6 and 7.** All are clear in the captured UDP
    packets. See the record spans in SA8, byte 21. Reserved or
    unassigned meanings remain open (Q10).
15. **SA15. Byte 22.** It is zero in every observed UDP record.
    See the spans in SA8. Its boundary as a separate user status field
    and service-specific use remain open (Q8 and Q9).
16. **SA16. Byte 23.** It is zero on the known null-class
    client-facing traffic (001 C1–126 / S1–144, 002 C1–1369 /
    S1–1381, 003 C1–113 / S1–133, client-facing UDP only). It
    differs on the separate server-only traffic in 001 S10–12 and
    S47–49. Class selection and the class of those exchanges remain
    open (Q11).
17. **SA17. Bytes 24–25.** Seven client-facing ACKs in the null class
    carry nonzero bytes here. These are 001 C12,15,42,46,49,55 /
    S15,18,45,52,55,61 and 002 C6 / S4, bytes 23–25. In 002 the
    fileserver's DATA on the same call carries zero (C8 / S6).
    A null-class receiver cannot require zero here and accept all
    these ACKs. The role of the bytes remains open (Q11).
18. **SA18. Service slice.** Bytes 26–27 carry `0034` on the
    volume-location calls in 001 C1–6 / S1–6 and `0001` on the
    fileserver calls in C7–9,16–17 / S7–9,19–20 and callbacks in
    C10–12 / S13–15. The 003 idle probes have zero there
    (SA27). Service selection, the significance of the high byte
    and caching remain open (Q9).
19. **SA19. First ACK body bytes.** Bytes 28–31 are zero in every
    ACK in 002 (C6–1327 / S4–1325, type `02`). The split into
    buffer-space and skew fields and the meanings remain open (Q13).
20. **SA20. ACK run.** In the observed read ACKs with N positive,
    the words at 32 and 36 bound a continuous sequence run. Each
    entry is `01`. In 002 C22 / S20, N is 2 and the entries
    correspond to sequences 6 and 7 at C19,20 / S17,18.
    C181 / S179 reports 23 sequences from 35 through 57. See DATA
    bytes 12–15 and ACK bytes 32–39 and 45 onward. At a constant
    first-packet value the upper endpoint goes from 23 to 21 at
    C51→52 / S50→51, bytes 32–39. Those two ACKs were captured
    against the order of their serials (SA7, SC22). On codes 1, 3 and 9
    that echo a DATA serial, the word at 36 is the echoed DATA's
    sequence (SC12). It is the last entry's in SC13's cases and lower in
    SC12's example. Negative entries are in SC11. Higher SACK bits and
    release of sequences below the run remain open (Q13 and Q14).
21. **SA21. ACK echo.** Bytes 40–43 echo the DATA serial in all 15
    code-1 and 340 code-9 ACKs in 002. The one code-7 ACK echoes
    the code-6 ACK's serial. All 168 code-8 ACKs and the code-6
    ACK carry zero in the body echo. Examples are 002 C11→12,
    C18→21, C6→7 and C8→9 / S9→10, S16→19, S4→5 and S6→7,
    header bytes 16–21 and ACK bytes 40–44. The echoed DATA
    sequence equals the word at 36 in those DATA cases. The
    code-7 ACK carries zero at 36 before any reply DATA. Codes 2 and
    3 also echo a DATA serial, and in the second campaign the word at 36
    is not always the echoed sequence or the last entry (SC12 to SC14).
22. **SA22. ACK codes.** At byte 44 in 002, the client sends code 1
    15 times, 7 once, 8 168 times and 9 340 times. The single
    fileserver ACK uses 6. See 002 C6–1327 / S4–1325, type `02`.
    The code-1 ACKs echo flagged DATA (SA10), and the code-7 ACK echoes
    the code-6 ACK (SA25). Code 8 has zero echo and code 9 echoes DATA
    in the read (SA21). Codes 2 and 3 appear in the second campaign
    (SC13, SC14). The triggers for codes 8 and 9 and the roles of codes
    2–5 remain open (Q13 and Q15).
23. **SA23. ACK count and padding.** Byte 45 gives N. N bytes start at
    46 and the next three bytes are zero. All 525 ACKs on each side in
    002 have UDP payload length 65 + N. N ranges from 0 to 23 in the
    sample. The same layout appears in 001 C3–82 / S3–88 (type `02`) and
    003 C79 / S89. See 002 C7,12,22,181 / S5,10,20,179, bytes 45 onward.
    The second campaign has N up to 32 and two ACKs of 576 bytes, the 65
    followed by zero octets (SC11, SC17, SC18). Short, partial and
    extended forms remain open (Q14).
24. **SA24. ACK trailer.** Four big-endian words start at 49 + N.
    In 002 the client sends 5692, 1444, 32, 4 (C7,12,22,181 /
    S5,10,20,179), and the fileserver sends 1444, 1444, 16, 1
    (C6 / S4). The second word matches the largest observed
    UDP payload in the read (C11,13–14 / S9,11–12). In 001 the
    client's third word changes from 16 to 32 on the same call
    (C9→17 / S9→20, trailer at 49 + N). The size, window and
    aggregation meanings remain open (Q12).
25. **SA25. Active-call ACK ping.** A bit-1 code-6 ACK is followed
    by a same-call code-7 ACK echoing the ping's header serial.
    In 002 C6→7 / S4→5 the intervals are 123 / 145 µs. In 001
    C8→9 / S8→9 and C42→43 / S45→46 they are 125 / 144 and
    105 / 123 µs. See bytes 8–11, 16–21 and 40–45. These pairs
    occur around active requests. A periodic live-call ACK ping
    series was not seen in this campaign. The second campaign holds a
    client's pings on a silent call (SC17, SC18) and twelve more of a
    fileserver's (SC16).
26. **SA26. ACK after final DATA.** Each final reply DATA in 002
    has a following same-call ACK. In calls 5, 7 and 9 the last
    observed ACK is code 8 with first packet one past the final
    sequence and N = 0 (C8→9,400→402,1010→1013 / S6→7,398→400,
    1008→1011). In calls 6, 8 and 10 it is code 9 and includes
    the final sequence as a positive entry (C82→87,708→709,
    1325→1327 / S79→85,706→707,1322→1325). The intervals between
    final DATA and the last ACK range from 82 to 246 µs on C
    and 97 to 264 µs on S. See DATA bytes 12–21 and ACK bytes
    32 onward. Three calls with resends in the second campaign end with
    a code-1 or code-2 ACK (SC10). A separate delay timer and the
    sender's completion rule remain open (Q15).
27. **SA27. Idle type `0x0d`.** In the 600 s between markers in 003,
    the client sends 58 such datagrams, 29 to each fileserver, with
    about 20.48 s between sends to each. The datagram has a repeated
    epoch word with bit 31 clear, zero words at 4–19, type/flags
    `0d/04`, zeros at 22–27 and one zero byte at 28. No reply to the
    series is visible.
    See 003 C5–95 / S3–109, filter on type `0d` and destination,
    bytes 0–28. For example the interval C23→25 is 20.479183 s
    and S21→27 is 20.480730 s. The only other exchange inside the
    markers is a fileserver-started DATA, empty DATA reply and
    code-8 ACK (C77–79 / S87–89). No client ACK is seen in 003.
    There is no visible read outstanding at the start of the interval.
    A VERSION operation and the purpose of these packets remain open
    (Q21).
28. **SA28. ACKs during the read.** In 002, successive code-9 ACKs
    on the same call echo DATA sequences spaced by 2 in 244 pairs,
    by 3 in 88 and by 4 in 3. For example call 6 starts at echoed
    sequences 5, 7, 9, 11, 13 and 16 (C21,22,29,32,36,41 /
    S19,20,27,30,34,39, ACK bytes 40–44 and DATA bytes 12–19).
    Code 8 also occurs during the read (C33,37 / S33,35). These
    cases leave a general cadence and timer rule open (Q15).

**Runs of a lab prototype (SB1 to SB8). EXECUTED.** On 2026-12-22 and
in the night after it, a program that is never shipped and never
merges read one known 40-byte file in the same lab: by its identifier
in two recorded runs, and by its identifier and by a volume and file
name in three more
([first record](../reviews/2026-12-22-462-first-file-read.md),
[second record](../reviews/2026-12-23-462-second-read.md)). Every run
started from freshly reset machines. The servers were released
software run as a black box. The sender was IronAFS's own, so only
what a server accepted or sent is an observation here; the program's
own bytes show no layout. A separate checker compared each recording
with the program's log, and no model read a recording. "(program)"
marks what rests on the program's own checks alone. SB8 was added
later from reduced tables of the same recordings.

The limits are those of the two records. One server release, one client
address, no loss reported, the null class, no reply longer than two
packets. The second session's checker had not passed its last review,
and the maintainer ruled that its result counts. Neither record settles
ADR 0006's test 14 or #236, and neither qualifies a sender. While the
table below holds a MISSING, the runs are no fixture under README, rule
14, and nothing is coded from a fact that rests on them alone.

The records mark the release and the tools MISSING. The sessions' own
logs hold most of it. INSPECTED on 2026-12-24, by fixed patterns: the
table below rests on those logs alone, and neither record shows it. The
logs and the reduced tables of the five recordings are kept in the
private campaign record, outside this repository.

| | By identifier, both runs | By name, all three runs |
|---|---|---|
| File servers called | the second: OpenAFS 1.8.16.1-1 (Debian package) | both: OpenAFS 1.8.16.1-1 (Debian package) |
| Volume location server | not called | its release is MISSING |
| Client's system | kernel 7.1.8+deb14-amd64; the distribution's version is MISSING | the same |
| Capture tool | tcpdump 4.99.6 with libpcap 1.10.6 | the same |

1. **SB1. A drawn identity is accepted.** In every run the file
   service served calls on a connection whose epoch and connection id
   the program had drawn at random (program). In the by-name reads,
   two connections with different draws were served, by two servers.
   The recordings of the five runs bear out the part a server could
   see: their eleven connections carry eleven different epoch words and
   eleven different connection words.
2. **SB2. Bit 31 clear.** In three runs the second file server served
   three calls on a connection whose epoch word has bit 31 clear. No
   packet of that connection from either side had the bit set, and
   the server sent no abort. The volume location service was not
   tried with the bit clear, and the endpoint was not varied.
3. **SB3. Call numbers.** Calls numbered from 1 and rising by 1, up
   to 5, were served on one channel.
4. **SB4. Serials.** The program numbered its packets from 1 per
   connection, rising by 1 (program). Nothing shows that a server
   checks them.
5. **SB5. Replies.** Every packet between the program and a server
   was DATA or ACK and belonged to a known call. Replies of one
   packet and, in the reads by name, of two packets were complete
   when every packet up to the last was there.
6. **SB6. The acknowledgement of a complete reply.** The program
   acknowledged each complete reply at once with code 8 (program),
   and later calls on the same connection were served. Whether a
   server needs that acknowledgement is not shown.
7. **SB7. A call from the file server.** Each file server opened a
   connection of its own to the program and made at least one call
   with no arguments, which the program answered. Whether further
   calls came is MISSING in the records; the reduced tables of SB8
   show it. Each of the eight connections carried two calls: a request
   of 32 bytes, answered with 468, and then one of 76, answered with
   28. The server sent one ACK for each reply: reason 8, first 2, N 0.
8. **SB8. The acknowledgements the program sent.** A program reduced
   the five recordings to header and ACK-body fields, as for the second
   stage A campaign below. In every run each fileserver the program
   called sent the ping of SA25 in the first call, and the program
   answered it with reason 7, the echo, first 1, N 0 and the trailer
   words 5692, 1444, 16, 4 (8 cases). After each of the 33 one-packet
   replies it sent reason 8 with first 2 and N 0. The three two-packet
   replies began with a DATA carrying bit 1, which the program
   answered with reason 1, the echo, first 1 and one `01` entry, and
   ended with reason 8, first 3 and N 0. The reduced account gives
   neither the previous-packet field nor the echoed serial for these
   reason-8 ACKs. Its other ACKs carry 5692, 1444, 32, 4. No server
   resent a packet. No packet of a call from a server was captured
   after the program's last ACK of that call, and later calls on each
   connection were served. A stock client sent these
   forms too: SC7 has the reason-1 ACK, SC10 the last ACKs of short
   replies, SC16 the ping's answer and SC20 the trailers. These five
   runs did not try the forms of 5.5, point 4 that differ: its trailer
   values, and a first packet already advanced on the ACK that echoes
   sequence 1.

**The second stage A campaign (SC1 to SC23). EXECUTED.** The owner
signed the record for run `P20261212T115248Z-485b3400dc54` on
2026-12-12 UTC, from 11:52:47Z to about 12:36:42Z. The venue, the
guests, the server and client release (Debian's OpenAFS 1.8.16.1-1
packages), the capture tool and the two capture sides are those of the
first campaign above. The stock client was again run as a black box,
with synthetic data, and all client-facing traffic used the null
security class.

| Window | Observation id | Stimulus |
|---|---|---|
| 001 | `OBS-bdb283d303cc1df5-001` | Cold start and directory listing |
| 002 | `OBS-bdb283d303cc1df5-002` | Five serial reads of unread files of 704, 2,128, 3,536, 10,624 and 65,536 bytes |
| 003 | `OBS-bdb283d303cc1df5-003` | Three client lifetimes: the client service stopped and started twice, with reads before and after, and 25 s of idle inside the second lifetime |
| 004 | `OBS-bdb283d303cc1df5-004` | Two batches of parallel reads of 4 MiB files: four readers on one fileserver, then three on each of two |
| 005 | `OBS-bdb283d303cc1df5-005` | One 65,536-byte read while the hop's client-side link had MTU 1280 |
| 006 | `OBS-bdb283d303cc1df5-006` | One 65,536-byte read from a fileserver whose service was frozen before the read began and thawed about 42 s into it |

A program read the recordings and wrote reduced tables: the header
fields of every UDP datagram, the fields of each ACK body, and the
first body word of DATA. The observations below were drawn from those
tables. No raw capture was put before a model, and no protocol analyser
decoded Rx. The program's record counts equal the capture tool's own
in all twelve files. The 112, 139, 262, 52,292, 116 and 130
client-facing UDP datagrams of the six windows match byte for byte
across the hop after IP reassembly, except one datagram that the hop
refused in 005 (SC19). Run on the first campaign, the same program
reproduces the 110, 1353 and 75 datagrams above.

The counts were then made again by two counting programs in two
languages that share no code. Each reads the tables of both capture
sides, of both campaigns and of the prototype's five runs, parses every
octet of every ACK table, and prints what it leaves out: datagrams that
do not involve the client, and type `0x0d`. No call was left out. The
two agree on each of their 695 figures, and both report the same change
when a table is altered on purpose. One author wrote both, over the
tables of the one reducing program. So their agreement guards against
slips in the counting, not against an error of the reducing program or a
column misread in both. They bear out these figures and no others:

- SC6: the reply sizes of 002, and which first copies carry bit 1;
- SC7: the 641 code-1 ACKs that each answer a DATA with bit 1, and the
  first ACK of the 157 replies;
- SC8 and SC9: the distances, with their exceptions, and the zero echo.
  For the smallest distance of a reason-8 ACK, 1, both programs count the
  prototype's runs together with the two campaigns;
- SC10: every count, and the order of the calls on a connection a
  fileserver opened; no delay and no quiet time;
- SC11: the entry octets, the 538 ACKs, whether the first entry is a
  `00`, the largest N, bytes 28–31 and the lengths;
- SC12: the counts by reason;
- SC13 and SC14: how many ACKs of each reason, and which reason echoes
  the resent packets;
- SC15: the numbers of resends and of resent sequences, their serials,
  lengths and bit 1, and the distance above first packet;
- SC16: twelve pings, each answered before reply DATA;
- SC22: first packet in serial order;
- SC23: every count; not the 220 ms;
- SB7: the sizes and the order of the calls, and the server's ACK;
- SB8: the ACKs by reason, fields and trailer.

An earlier second parser gave the same types, trailers, serial ranges
of SC5 and packets of SC17 to SC19. Every other figure from the tables,
in SB1, SB7, SB8 and SC1 to SC23, rests on one program. That holds for
every time and delay, and for the parts of a listed item that its line
does not name.

The limits are those of the first campaign: one venue, one server
release, one client release, the null class. No loss was imposed. In 004
the client's ACKs report sequences missing whose packets had crossed the
hop. Where those packets went is not recorded, so "loss" and "lost"
below mean that report. C, S, record indices and offsets are as above.
"First" is the word at offset 32, "w36" the word at 36, "echo" the word
at 40, "reason" the octet at 44 and N the octet at 45. "T+" is seconds
after the window's planned start on the hop's clock.

1. **SC1. Types.** The six windows hold 30,797 client-facing DATA on
   the client side (one more on the server side, SC19), 22,074 ACK and
   180 type-`0x0d` datagrams and no other type value:
   not when the client stops (003), not under loss (004), not when a
   datagram is refused for its size (005), not toward a frozen server
   (006). So no ABORT and no abort code was captured. The type-`0x0d`
   datagrams have the form of SA27, go only from the client to the two
   fileservers every 20.48 s, restart with the client (003: intervals
   of 31.07 s and 26.05 s across the two restarts) and are never
   answered. Octet 22 is zero and bits 4, 6 and 7 of the flags are clear
   in every datagram. Bit 5 is set on every ACK and on no DATA.
2. **SC2. The epoch word across client lifetimes.** In 003 the client
   uses one epoch word in each of its three lifetimes and a different
   one in each (C5–C36, C37–C139, C142–C242 / S3–S34, S35–S159,
   S160–S266, bytes 0–3). Bit 31 is set in all three and in the two
   fileservers' words. The three words are not in rising order. How
   the lower bits are chosen remains open (Q17).
3. **SC3. Connection words within and across lifetimes.** Each lifetime
   starts from a new connection word, and each further connection of
   the lifetime uses the previous word plus 4 (10 of 10 new connections
   in this campaign, 3 of 3 in the first; for example 003 C37, C43,
   C72, C84, bytes 4–7). Every new connection starts with call 1 and
   serial 1. Within a lifetime the identity continues: one word to one
   fileserver carries calls 1–4 in 001, 5–9 in 002 and 10–11 in 003,
   with client serials 1–11, 12–58 and 59–73, and the lab's log records
   no client restart between them. After 25 s of idle the second
   lifetime uses the same word with the next call number (003 C122).
   The third lifetime's words are still in use in 006, 21 minutes
   later. When it stops, the client sends nothing: no datagram lies
   between 003 C36 and C37 or between C139 and C142.
4. **SC4. A fileserver's calls to a restarted client.** After each of
   the two restarts, each of the two fileservers first makes its next
   call on the connection it already had to that client: call 4 or
   call 3, with serial 7 or 5 (003 C46, C73, C149, C176 / S44, S74,
   S167, S197). The restarted client answers that call with serial 1
   (C47, C74, C150, C177). The fileserver's next call uses a new
   connection word, the old one plus 4, with call 1 and serial 1 and
   the same epoch word (C49, C76, C152, C179). Four cases. So a stock
   client served a first call numbered 3 or 4 on a connection it had
   not seen before.
5. **SC5. Parallel calls.** In 004 the four first calls of the first
   batch leave within 423 µs on three connection words that differ
   only in their low two bits (values 0, 1 and 2) and on one new word
   (C1, C2, C3, C5 / S1, S2, S4, S5). The second batch uses low bits
   0, 1 and 2 toward each fileserver (C20516, C20655, C20657 and the
   first batch's three words). Of the 52,262 DATA and ACK datagrams,
   26,720, 14,667 and 10,875 carry low bits 0, 1 and 2, and none
   carries 3. On both sides, at most three calls are open at once on
   words with the same upper 30 bits. Each sender's serials run in one
   count over such words: the client's serials 27, 28 and 29 open the
   three words, and its 13,766 datagrams on them carry 27 to 13,792,
   each value once; the fileserver's 18,702 carry 22 to 18,723. The
   second fileserver's connection shows the same (6,501 and 9,117
   datagrams). The fourth word counts from 1 on its own. Call numbers
   run separately for each low-bit value (8–62, 1–19 and 1–31 on the
   three words), always by 1, and a call on a word starts only after
   every DATA of the previous call on that word (226 of 226 pairs in
   the campaign; 166 in 004). The calls the fileservers started use
   low bits 0 only (60 datagrams). Every first word of a connection
   has low bits 00, so a count of 0 to 2 added to that word and a
   two-bit field read the same here, and three channels with the
   fourth value unused fit as well as four. Why the value 3 is unused
   is open (Q17).
6. **SC6. Reply sizes and the request-ack flag.** The five reads of 002
   draw replies of 1, 2, 3, 8 and 47 DATA packets (C3–C115 / S3–S117).
   Bit 1 is set on no packet of a one-packet reply (64 in the
   campaign), on sequence 1 of a two-packet reply (6), on sequences 1
   and 2 of the three-packet reply, and on sequences 1, 2 and 3 of 143
   of the 144 longer replies that had no resend on the server side.
   The other sets it on 1 and 3. In the two replies whose first packet
   was sent again after about 220 ms (SC15, SC19) sequences 1 to 5
   carry it, and it is on every resent packet (SC15).
7. **SC7. Reason 1.** Every reason-1 ACK in the two campaigns echoes the
   serial of a DATA packet that carries bit 1 (641 of 641; 623 in this
   campaign, of which 82 echo a resent packet: 80 from the client and
   one from a fileserver in 004, and one from the client in 005). In 157
   of 157 replies of two packets or more without a resend of the request
   or the reply, counted on the server side over both campaigns, the ACK
   that echoes sequence 1 is reason 1 with first 1 and one `01` entry.
   In 002 the delay from that DATA to the ACK is 95 to 153 µs on C. Not
   every bit-1 DATA has one: SC14 has the resent copies, and no ACK
   echoes the serial of one first send in 004.
8. **SC8. Reason 9.** Taken in the order of the client's serials, each
   reason-9 ACK echoes a DATA whose sequence is 2 above the highest
   sequence named in the client's previous ACK of the call, whatever
   that ACK's reason: 13,492 of 13,493 cases, calls with negative
   entries included, and 340 of 340 in the first campaign's 002. The
   exception, 4 above, is 004 C13370 and follows SC9's. The echoed
   DATA carries flags `00`, `08` or `04`. How often a DATA at that
   distance drew no reason-9 ACK was not counted. The spacings of 3 and
   4 in SA28 are those with a reason-8 ACK between two reason-9 ACKs.
9. **SC9. Reason 8.** The echo is zero on all 7,138 reason-8 ACKs from
   the client in this campaign. In serial order, a reason-8 ACK whose
   first is at or below the final sequence has first exactly 3 above
   first of the client's previous ACK of the call in 7,144 of 7,145
   cases over both campaigns. The exception is 004 C13367: equal first,
   N 1, after a reason-9 ACK with N 3. Example: 006 C49, C51, C56, C63
   with first 11, 14, 19, 23 after ACKs with first 8, 11, 16, 20. The
   reason-8 ACK with first one past the final sequence comes 1 to 27
   above the previous first in the 112 of 180 such calls, over both
   campaigns, that had an earlier client ACK; the other 68 are
   one-packet replies it alone acknowledged. First can move on by more
   than 3 with no reason-8 ACK while reason-9 ACKs report it (002
   C76–C98: 17 to 32).
10. **SC10. The last ACK of a reply.** Of this campaign's 241 client
    calls with reply DATA, the client's last ACK by serial is reason 8
    with first one past the final sequence and N = 0 in 158, and reason
    9 with a positive entry for the final sequence and first at or below
    it in 80 (002 C113→C115: first 46, w36 47, N 2 after final sequence
    47). The other three, in calls with resends in 004, end with reason
    1 or 2. In 82 calls no ACK with first one past the final sequence
    was sent at all. On the server side no reply DATA of any of the 241
    calls follows the client's last ACK by serial. In all 266 replies to
    a client's calls in both campaigns the last-packet flag is on the
    highest sequence only, on every copy of it, and every lower sequence
    was sent. In the 80 the entries are all `01` and end at the final
    sequence. The 26 calls the fileservers started, over both campaigns,
    hold a one-packet request, a one-packet reply and one fileserver ACK
    (reason 8, first 2, N 0) each, and no client ACK. In 17 of them the
    request has 32 bytes and the reply 468, and in 9 the request has 76
    bytes and the reply 28. Each of the 8 new connections among them
    begins with a call of the first kind, and its second call is of the
    second kind. The client's answers to pings aside, each call with one
    of the 81 one-packet replies over both campaigns holds one client
    ACK, reason 8 with first 2 and N 0, and each with one of the 9
    two-packet replies holds two: reason 1 with first 1 and one `01`
    entry, then reason 8 with first 3 and N 0. In this campaign's
    windows other than 004 the last ACK follows the final DATA by 61 to
    385 µs on C (66 calls); in 004 by up to 4.5 ms.
11. **SC11. ACK bodies under loss.** In 004 the client's ACKs hold
    145,695 entry octets `01` and 1,399 entry octets `00` and no other
    value. 538 ACKs in 24 of the 175 calls hold a `00`. The six `00`
    entries for sequences 72 to 77 at S25429–S25465 become `01` one at a
    time in the client's ACKs that echo the resent packets of those
    sequences (S25505–S25521). The first entry is a `00`, so first is
    itself reported missing, in 265 of the 538; in 273 first is below
    the lowest `00`. N reaches 32 and no more. Bytes 28–31 are zero in
    all 22,074 ACKs. Every ACK has UDP payload length 65 + N except the
    two of SC17 and SC18.
12. **SC12. The word at 36.** It equals the sequence of the echoed DATA
    on every reason 1, 3 and 9 ACK that echoes a DATA serial (14,877
    in both campaigns). So it need not be the highest sequence that an
    ACK reports (004 S25505: first 62, w36 72, N 32). On the client's
    reason-8 ACKs in this campaign it is the last entry's sequence, or
    first less 1 when N = 0, in 7,003 of 7,138, and another value in the
    other cases. On reason-2 ACKs it equals the echoed packet's sequence
    in 54 cases and another value in 311.
13. **SC13. Reason 3.** 403 ACKs, all from the client in 004. Each
    echoes a DATA packet sent for the first time whose sequence is the
    last entry of the ACK, and each holds a `00` entry for a lower
    sequence (S1806–S1820, S25429–S25465).
14. **SC14. Reason 2, and the ACKs that echo resent packets.** 363 ACKs
    from the client in 004 and 2 from a fileserver in 006. Each echoes a
    packet whose sequence had been sent before on the call. Of the 477
    reply packets resent in 004 (SC15), a reason-2 ACK echoes 363, each
    of a sequence that an ACK of a lower serial had reported received; a
    reason-1 ACK echoes 80, 70 of a sequence that an ACK had shown as
    `00` and 10 of one that no ACK had named; no ACK echoes the serial
    of the other 34.
15. **SC15. Reply DATA sent again.** In 004 the fileservers resend 477
    DATA packets of 80 call-and-sequence pairs. Each resend has the same
    sequence and length and a new serial, higher than that of the
    earlier copy. Bit 1 is set on every resent copy, and was set on one
    original: `00`→`02` (93), `00`→`0a` (79), `08`→`02` (115), `08`→`0a`
    (188), `02`→`02` (1), `04`→`06` (1). 467 of them come when at least
    as many ACKs with a `00` entry for their sequence had passed the
    server-side capture point, 0.3 to 50 ms after the sequence was first
    sent (median 3.0 ms). One sequence is resent up to 14 times within 2
    ms. The other 10 follow no ACK that names their sequence and come
    220.3 to 224.8 ms after it was first sent: the first packet of one
    reply (S45541) and the last nine of another (S50120–S50261), with
    nothing sent after them. There the fileserver resent one packet,
    then one, two, three and two more, each group after the reason-1
    ACKs of the one before. In 004, in server-side order, none of the
    29,775 reply DATA the fileservers sent for the first time has a
    sequence more than 31 above first of the client's ACK of the call
    with the highest serial captured by then, ping answers included. For
    the 173 with no such ACK yet, first is taken as 1 (at most 3 above).
    The other windows of both campaigns reach at most 30. In 004, 29,602
    of the sends followed an ACK of the call; its third trailer word was
    32 for 29,601 of them and 16 for the other. The client acknowledged
    throughout, so this does not show whether that word or a limit of
    the server's own set the distance. Every one of the 175 calls
    completes.
16. **SC16. A fileserver's ping.** Twelve times a fileserver sends a
    bit-1 reason-6 ACK inside a client's call (flags `22`, first 1,
    w36 1, N 1, 66 bytes), and the client answers with reason 7 echoing
    its serial (first 1, w36 0, N 0), as in SA25. One of the twelve
    comes once the server of SC17 has thawed. Each falls in the first
    call to that fileserver after at least 184 s without DATA or ACK
    between the two, or at first contact, or in a second call, on
    another connection word, whose request was captured on the server
    side before the client's answer to the first ping (004 S5 before
    S7). The client's answer follows the ping by 62 to 199 µs on C. None
    follows a quiet time of 3 s (4 calls) or 25 to 26 s (2 calls). The
    volume location server sends none (quiet up to 666 s).
17. **SC17. A call to a frozen fileserver.** In 006 the client sends
    its one-packet request at T+30.191541 (C5 / S9, serial 6514, flags
    `05`) and hears nothing for 42.431 s. It sends: at +1.132 s a
    reason-6 ACK with flags `23`, first 1, w36 0, N 0, of 576 bytes,
    which is the usual 65 followed by 511 zero octets (C6 / S10); at
    +8.812 s and +25.708 s the request again, with sequence 1, the
    next serial of the connection and flags `07` (C11, C15 / S13,
    S17); at +24.684 s and +41.068 s reason-6 ACKs of 65 bytes with
    flags `23` (C14, C16 / S16, S22). Once thawed, the fileserver
    sends its own ping (SC16) and then one ACK with flags `20` for
    each of those five, in order: reason 7 echoing each ping and reason
    2 echoing each resent request, each with first 1, w36 1, N 1
    (C17–C22 / S23–S28). The 47-packet reply follows and the read
    returns the whole file. So the client had not given the call up
    after 42.431 s. The gaps between the client's five sends are 15, 31,
    2 and 30 times 0.512 s, each within 1 ms; the gap in SC18 is 10
    times, and the type-`0x0d` interval is 40 times.
18. **SC18. A request without a visible response.** In 004 one request
    crosses the hop (C1117 / S1118) and no response to it is captured;
    whether it reached the server process is not shown. At +1.207 s the
    client sends the 576-byte ping of SC17 (C15645). The fileserver
    answers in 311 µs with flags `20`, reason 7, the echo, first 1, w36
    0 and N 0 (C15646). The client resends the request at +6.327 s with
    the next serial and flags `07` (C15649 / S15651). The fileserver
    answers with flags `20`, reason 1, the echo and N 1 (C15650), and
    the reply begins 48 µs later.
19. **SC19. One datagram refused for its size.** In 005 the first reply
    DATA of the read (S20: sequence 1, serial 18726, UDP payload 1444,
    IP length 1472, don't-fragment set) does not leave the hop, which
    answers the fileserver with an ICMP "fragmentation needed" naming
    1280 (S21). After 220.5 ms the fileserver sends sequence 1 again
    with the next serial, the same flags, first body word and UDP
    payload length, as two IP fragments (S22–S23 / C22–C23). The other
    45 full-size DATA of the call travel the same way. Sequences 1 to 5
    carry bit 1. The largest DATA payload stays 1444, bit 5 is on no
    DATA, and the trailer words of both sides are those of SC20. The
    read completes in 225 ms.
20. **SC20. Trailers.** In this campaign the client sends 5692, 1444,
    32, 4 on 22,031 ACKs and 5692, 1444, 16, 4 on four, each of the four
    being its reason-7 answer with serial 2 on a new connection (001 C9,
    C43; 003 C45; 004 C8). The fileservers send 1444, 1444, 16, 1 on
    calls the client started and 1444, 1444, 32, 1 on calls they
    started.
21. **SC21. Bytes 24–25.** 27 more null-class ACKs from the fileservers
    carry nonzero bytes there: 8 ACKs of one fileserver on client
    calls, and 10 and 9 of the two on their own calls, with one value
    for each of the three groups. One more ACK of the last group
    carries zero (004 C16), as one does in the first campaign.
22. **SC22. Serial order.** Taken in the order of the sender's
    serials, first never decreases within a call in any window of
    either campaign. Datagrams captured after one with a higher serial
    of the same sender and connection, within a second: none in 003,
    170 in 004 and 1 in the first campaign (the pair of SA7). The
    measures of this campaign that depend on the order of two packets
    at a capture point name their side.
23. **SC23. What a fileserver sent before it had an ACK.** In
    server-side order, over both campaigns and the prototype's five
    runs. In every call in which a fileserver sent its ping (SA25, SC16,
    SB8), it sent no reply DATA until the client's reason-7 answer had
    passed the capture point: 23 of 23 calls, 15 of a stock client and 8
    of the prototype. The first contact with each fileserver in each
    campaign and in each of the prototype's runs is among them (12 of
    12); a restarted client's first calls, seconds after its earlier
    traffic, mostly drew none (SC16). Of a reply of two packets or more,
    the fileserver sent only sequence 1 before the client's first ACK
    for the reply, its pings and ping answers aside, in 187 of 188
    replies. All 12 two-packet replies are among the 187, 3 of them the
    prototype's. In two longer ones the server sent sequence 1 twice,
    about 220 ms apart. The exception is 004 `2481e3b0` call 15, where
    sequences 1 to 4 came first. The volume location server sent no
    ping, and its 31 one-packet replies came before any ACK. No trial
    withheld an ACK on purpose, so what a server does when none comes is
    not observed.

**Third campaign (EXECUTED).** On 2026-12-26 UTC (2026-12-25 local), the closed lab
used three Debian 13 amd64 machines and synthetic cell data. The
server and stock client used OpenAFS 1.8.16.1-1 packages. Tcpdump
4.99.5-2 recorded both ends. No capture dropped a packet and all digests were checked.

1. **SR1. Refused reads (002–004).** The stock client saw abort
   363524 for an absent volume, 106 for an offline volume, and
   49733388 on a file read with lookup rights only (`cat` exit 1).
   The table reports other refusals locally, with no request that the
   server refused. See [vl-fs-read.md](vl-fs-read.md), 12.1, L17.

   The supplemental reduction, section 5, records these four-octet
   ABORT bodies from the answering side. Each word reads most
   significant octet first. All three values are in the common range of
   signed and unsigned 32-bit integers.

   | Window | Procedure | Body (hex) | Code | Count |
   |---|---:|---|---:|---:|
   | 002 | 132 | `0000006a` | 106 | 7 |
   | 002 | 527 | `00058c04` | 363524 | 1 |
   | 004 | 132 | `02f6df0c` | 49733388 | 1 |

   [Campaign evidence](../reviews/2026-12-25-65-read-gates.md#round-3)

**Repeat of recording 001 (EXECUTED).** The repeat used the same lab
and releases on 2026-12-26 UTC. Only recording 001 was made again.
No capture dropped a packet and all digests were checked. The
observations below come from the reduced header and ACK fields,
the reader's outcomes and the server's digest log in the private
campaign record. The client was the project's unshipped prototype.
The repeat shows what the servers accepted from that prototype.
Observations of stock-client sends come from the stock campaigns.

2. **SR2. Completed reads (VO and O2).** Four volume location replies
   completed in VO, two each for procedures 527 and 533. In O2 the
   opening call (65540) and three status calls (132) each drew one
   reply DATA packet. The fetches (65537) drew two packets for the
   2,048-octet root directory, one for the 40-octet file and 47 for
   the 65,536-octet file. The directory names digest and both file
   digests agreed with the server's log. The file totals of 2 and 48
   in the reader's summary include one status packet each. Each
   reply began at sequence 1 and ended with the last-packet flag.
   No reply DATA was repeated or arrived out of order. Each
   successful client request was one DATA packet with flags `0x05`
   and request-ack clear.
3. **SR3. ACKs in the completed calls (VO and O2).** Every prototype
   ACK had flags `0x21`, zero entries and trailer words 1444, 1444,
   32, 1. The fields below are first packet, previous packet and
   echoed serial, in that order.

   | Reason | When sent | First, previous, echo |
   |---|---|---|
   | 1 (requested) | On DATA with request-ack, after DATA 1 of the directory and DATA 1, 2 and 3 of the large file | 2, 1, DATA 1's serial in both fetches. Also 3, 2, DATA 2's serial and 4, 3, DATA 3's serial in the large fetch |
   | 8 (delay) | While awaiting the rest of the large reply, about 103 ms after the first unacknowledged DATA of each group | 8, 7, 0; 16, 15, 0; 32, 31, 0 |
   | 8 (completion) | At the end of each reply | 2, 1, 0 for one packet; 3, 2, 0 for two; 48, 47, 0 for 47 |
   | 7 (ping response) | In O2, answering the fileserver's PING on the opening call before reply DATA | 1, 0, the PING's serial |

   The directory's DATA 1 had serial 4, and the large file's DATA
   1 to 3 had serials 9 to 11. After each reason-1 ACK and each
   mid-reply reason-8 ACK, the reply continued. The prototype held
   each completed call for about 3.2 s and saw no repeated reply DATA.
   The run has no loss feedback from the prototype.
4. **SR4. Fileserver calls before the opening reply (O2 and S1).**
   In O2 the fileserver sent procedures 65538 and 213 on its own
   connection before replying to the prototype's opening call. It
   acknowledged both answers. The opening call then completed and
   the reads in SR2 followed. In S1 the prototype used a fresh
   connection to the other fileserver and left its calls unanswered.
   The fileserver sent procedure 65538 five times on its first call,
   then procedure 205 five times on its second. The prototype
   answered PINGs on its opening call but received no reply DATA.
   About 112 s after that request, the opening call received type 4
   with flags `0x00`, call 1 and a four-octet body `0xffffffff`.
   Neither file read started. The recording gives the ABORT code
   but does not establish a general meaning for it. The outbound
   ACKs in S1 are reason-7 replies to server PINGs. No locally
   initiated PING is shown among the prototype's sends.

**Answer runs (EXECUTED).** On 2026-12-26 UTC, two runs in a fresh
installation of the same lab, with the same releases. The client was the
project's unshipped prototype, which now answers. By the lab's own
record, each run began from one saved state of the three machines, on
the closed network, with a UUID made up for the lab. It read from both
fileservers. All eight capture logs report no packet dropped by the
kernel, and for each server the measured Rx packets are the same at both
ends. The observations are a program's counts, sizes, times, header
fields and comparisons.

5. **SR5. Answered first contact, two servers.** The runs' recorded
   settings differ only in the identity answer: address count 0 in the
   first, and in the second count 1 with the configured client IPv4
   address, to which the servers had sent their questions
   ([callbacks.md](callbacks.md), 12.1, CB2). In all four first contacts
   the fileserver sent 65538 as call 1 and 213 as call 2 on the same
   connection. In the client's captures, 65538 came 0.92 to 1.99 ms
   after the opening request and 213 came 0.30 to 0.50 ms after 65538.
   The questions were one DATA packet each, of 32 and 76 octets, and the
   answers one each, of 468 and 28. The server sent one ACK for each
   answer, with reason 8, first packet 2 and no entries, and one PING,
   on the opening call. In the captures at both ends, the ACK of the
   first answer came before 213, and the opening reply after both
   answers. The opening call (65540) and three status calls (132) drew
   one reply DATA packet each, and the fetches (65537) of the root
   directory, a 40-octet file and a 65,536-octet file drew 2, 1 and 47.
   For both files the prototype's digest and the digest of the octets on
   the wire match the reference digest in the lab's volume log. No 205
   occurred, and each DATA sequence number occurs once per call and
   direction in each capture. The runs did not exercise loss, rebind,
   reopening or a server restart.

## 13. Open questions

- **Q1. What the first anonymous read may rest on.** The table covers
  the calls an anonymous client uses to read over the null class,
  including first contact with the callback service. What no row names
  waits.
  - **open:** the claims may be coded. **Narrowed:** they may be coded
    with what the row keeps out, which is a rule of this page until the
    row changes `[OWN]`. **Waits:** they are not coded, and what the row
    keeps out holds.
  - The rows use the stock-client observations in 12.1 and the server
    behaviour recorded in the repeat of 001 and the answer runs (SR2 to
    SR5). SB1 to SB8
    open nothing while their provenance is MISSING.
  - A wire fact enters the code with its reduced fixture under
    `crates/ironafs-rx/tests/fixtures/` ([README](README.md), rule 14).
    The packet codec fixtures are listed in 10.1.
  - A row changes only by a reviewed change to this page. Record new
    evidence in 12.1 for each change, except for `[OWN]` limits on the
    evidence program's or lab mount's use of evidence already recorded there.

  | Row | Claims | State | Evidence | Kept out | Opened by |
  |---|---|---|---|---|---|
  | 1 | The header, the types DATA and ACK, the direction, request-ack and last-packet flags, and the null class (5.1, points 1 to 3 and 7; 5.4, points 1 to 11; 5.5, points 1 and 2; 5.8, points 1 to 7 and 10) | narrowed | SA1, SA2, SA6 to SA18; SC1, SC21 | Types 3 and 5 to 7 are dropped as `unused_type`; type 4 follows row 7 | — |
  | 2 | A connection's identity, its serials, and one call at a time numbered from 1 (5.5, point 3; 5.6, points 1 to 4, 6 and 7) | narrowed | SA2 to SA4, SA7; SC2, SC3. The drawn words and the clear bit 31 are ADR 0006's decisions (D1.1, D2.1): a reply that changes a word matches nothing, and the call times out | Only channel 0 is used. A busy or keepalive start is `StartRefused`. Use explicit retirement. In both row 8 builds, retire the connection before returning a handed failure after which the peer may still be busy. This includes timeout, deadline, clock failure, cancel, oversized reply and protocol violation, including local verdicts. For the exception for optional kinds on a complete mount page, see [first-read-only-mount.md](first-read-only-mount.md#510-connections-and-a-servers-own-calls), 5.10, point 2. For the drain of queued outgoing ACKs see [seams](seams-and-scheduling.md#54-the-rpc-interface), point 4. Reserve retired pairs through teardown on this path only. Long-lived use requires release after R (5.6, point 2). Rebind waits `[OWN]` | Channels: SC5 has 0 to 2 in use at once; the first read needs one. Keepalive: ADR 0006's test 14 and #81 |
  | 3 | A request of one DATA packet: initial send with flags `0x05`, opt-in read retransmissions with flags `0x07` under 5.7, point 11 (5.7, points 1 to 3 and 11; the size of 5.1, point 6 and 5.5, point 8, as IronAFS's own limit of 1,416 octets of payload) | narrowed | SA6, SA11; SC10; SR2, including the request for the 47-packet reply; SC17 and SC18 for `0x07` resends with fresh serials | A start whose `rx.call.request_max` needs more than one packet is `StartRefused`, and so is an empty request. Initial hand-off uses `0x05` (`WouldBlock` keeps it queued; OS error uses 5.12, point 4's same-hold repeat). On the direct owner only, an opt-in read call (default ineligible) retransmits sequence 1 on the same call with a fresh serial and `0x07` on the awake clock (`rx.rto_initial` doubling to `rx.rto_max`, one socket attempt per resend, guarded by [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface)) until receipt meets our stop rule (`F = 2`, `F = 1` positive first selective entry with `A = 1`, kept reply DATA including beyond a gap, matching eligible ABORT or call end) `[OWN]`. State-changing calls, wider owner, transmit window, congestion control, RTT sampling, multi-packet requests and reply resends stay out | Q19 and Q26 |
  | 4 | Receiving a reply, and its completion at the last-packet flag (5.4, point 15; 5.7, points 4, 5 and 8) | narrowed | SA6, SA11; SC6, SC10; SR2 and SR3 record one reply through sequence 47 with the prototype's requested, delay and completion ACKs | Send only the ACKs in row 6 | — |
  | 5 | Reading a plain ACK (5.1, point 5; 5.4, point 12; 5.7, point 6) | narrowed | SA19 to SA24; SC11, SC12: 65 + N octets in all but two of them, which were longer | An ACK with bit 3 set is dropped as `ack_trailer_count` before any body check, and one shorter than 65 + N octets as `ack_short`. An accepted ACK with `F = 2`, or with `F = 1`, `N ≥ 1` and bit 0 of entry 0 set (`A` stays 1; entry meaning UNVERIFIED), meets our stop rule for single-packet read DATA 1 retransmission (row 3); `F = 1` with `N = 0` or bit 0 of entry 0 clear, other selective reports and trailers change no send | Q14; Q26 |
  | 6 | Send plain ACKs on live outgoing calls, flags `0x21`, `N = 0`, words 1444, 1444, 32, 1 (5.5, point 4). Use reasons 1, 7 and 8 under 5.7, points 12 and 16 | narrowed | SR3 records reasons 1 and 7 and the reason-8 form on delay and completion in the completed prototype calls. The pace threshold of rule 2 is `[OWN]` | PINGs after reply DATA, locally initiated PINGs and duplicate, out-of-sequence and exceeds-window feedback stay out. Use 5.7, point 16 for gaps, including the timer and the receive state after the last gap closes | Q15, Q16 and Q26 |
  | 7 | Receive an ABORT on an eligible live outgoing call, decode its big-endian code and hand it on unchanged (5.1, point 4 for received codes; 5.4, point 13; 5.9, point 1) | narrowed | SR1's bodies `0000006a`, `00058c04`, `02f6df0c` for G7. SR4 records type 4 on the live opening call with body `0xffffffff` | In both row 8 builds also look up an initiator ABORT with a nonzero call number before checking its body. On an exact live incoming match, require four body octets (5.4, point 13). Count a valid ABORT once and end its reply alone (5.9, point 6) `[OWN]`. Drop an ABORT that matches neither an eligible live outgoing call nor an exact live incoming call as `unmatched` before checking body length. Drop the other control types as in row 1. Send none. The signed reading in 5.1, point 4 stands | Q22, including a removed file, call-0 ABORTs, BUSY, ACKALL, CHALLENGE and RESPONSE |
  | 8 | Fileserver first contact in the [evidence program](callbacks.md#511-framing-and-registration) and the [lab mount](first-read-only-mount.md#511-where-it-may-run) (5.7, point 14; 5.10, point 11) | narrowed | SC10 and SR4 give the single-packet exchange. CB1 records the 65538 word classes in two identical-configuration samples, an empty 213 result and no stock 205. SR5 shows two servers of one release accepting the answers at first contact on one IPv4 path and completing the reads | Code only the single-packet path in 5.7, point 14 and 5.10, point 11, driven by the direct owner in one process `[OWN]`. A refused incoming candidate leaves the committed identity, watermark and serial cursor as they were. The reduced 65538 fixture is required before any 65538 wire fact enters code (Q1, bullet 3; ADR 0004, N31, point 1). 205 stays silent. [ADR 0015](../adr/0015-callback-admission.md) holds as written. Before lab-network use, record and review the full evidence for gates 1, 1a and 2, including the actual owner loop, under each build's Prerequisites in ADR 0015. Keep the TC cases and the reachable-read fence in [callbacks.md](callbacks.md#511-framing-and-registration) | Q28; callbacks.md Q1, TC1, TC3 and TC5; ADR 0015 |
  | 9 | IronAFS's own rules, which read no fact about a peer: 5.2, 5.3, 5.4, point 16, 5.5, points 6, 7 and 9, 5.7, point 12's rules on hearing and timeouts and point 13, 5.9, points 4 and 9, 5.11, 5.12, sections 6 and 7, for the parts that rows 1 to 7 use | narrowed | `[OWN]` and decisions | The outgoing machine keeps fixed counters, including `request_retransmits` (5.11, one at each resend socket attempt regardless of result; zero for cleared or refused). Count matched ABORTs per connection, including a valid match when the same input's stamp ends the call by the deadline or T. After an earlier end the ABORT is `unmatched`. Each source has unmatched and over-rate counts and one bucket per awake second. Events, latches, report ticks, reclamation, merging and hints wait for the wider driver. Both direct owners use a fixed local generation and the [turn in seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface) for 5.12, point 3. Each role uses the fixed source table, awake bucket and aggregate fallback of 5.2 and 5.9, point 4. Count other drops in fixed aggregate slots. The owner alone counts pre-lookup drops, once each. While admission is closed, count incoming starts as `no_service` and other incoming frames as `unmatched`. Count a matched ABORT once even if the owner overrides the verdict. Count socket hints in bounded totals in the owner. Count a local Acceptor send refusal as `acceptor_reply_refused`, separate from peer slot, byte and quota refusals and the service's `reply_refused`. Keep these counts in process; the lab listing program's end line shows `request_retransmits` beside its other run counters, while the lab mount program prints no counter end line | Q6, for the driver |

  Still due under #55: ADR 0006's test 14 at the test cell, the
  sender-dependent cases in #236 and the keepalive receipt on #81. Q26
  gates the crate's transmit-window and retransmission work.
- **Q2. Random first call number** for calls other than the keepalive
  (ADR 0006, item 4): 1 until the test cell shows peers accept a random
  start; then drawn from `Rng` in 1 to 2³⁰.
- **Q3. How long a peer keeps sending** after the call ends on IronAFS's
  side (`rx.peer_linger`, 120 s): no source states a peer's idle
  timeout. It sets R. The test cell measures it; R is raised if needed.
- **Q4. Reserved values, connection-level channels and bit 31.** X1
  names no reserved epoch or connection id and gives no channel value
  for a CHALLENGE or call-0 ABORT. IronAFS avoids 0 for both identity
  fields on outgoing connections and checks no channel on those
  connection-level packets. The observations in Q17 and Q22 test
  these choices (ADR 0006's fact table).
  Bit 31 is set in every client-facing DATA/ACK epoch word of the first
  campaign, including on fileserver-initiated calls `[SA2: OBSERVED
  (12.1 SA2)]`, and in the epoch words of a stock client's three
  lifetimes and of the two fileservers in window 003 of the second
  `[SC2: OBSERVED (12.1 SC2)]`. In three of the prototype's runs one
  connection had it clear in both directions (SB2). On an incoming
  connection IronAFS stores and sends the initiator's whole word. The
  exact comparison in 5.6, point 6 accepts that word and always checks
  the endpoint. An IronAFS-initiated connection has bit 31 clear. A
  peer's reply that changes only that bit would fail the comparison. The
  unanswered type-`0x0d` probes in the 003 idle interval have bit 31
  clear (SA27). SB2 is one file service release. Observe clear-bit call
  starts toward the volume location service and on another release. Vary
  the bit and the endpoint separately in the isolated lab to test the
  proposed ignore-source meaning.
- **Q5. Rx's own abort codes.** MISSING: X1 names a protocol-error abort
  but gives no code values for it or for Rx's other failures (call dead,
  timeout). The error registry the claim record cites as `[DES-055]`
  says Rx's codes are negative, which is a lead only. Until a registered
  edition or a fixture gives the values, Rx sends no ABORT for its own
  failures (5.7, point 15). Blocks: nothing in M2a; the peer times out.
- **Q6. Operating-system behaviour on UDP sockets** (ADR 0006, item 10):
  measure on Linux, macOS and Windows how an unconnected UDP socket
  surfaces and clears one or several pending ICMP or asynchronous
  errors on send and receive, whether the next send transmits without
  an error drain, and whether a receive error can stop the loop. Also
  open: how the IPv6 socket is made IPv6-only, whether the kernel's
  receive-buffer drop count can be read (which would let Rx report
  kernel drops during a flood as an overload), and whether a send that
  returns "would block" can still put its datagram on the wire,
  which 5.12, point 4 rules out. Measure it on each system before any
  call that changes state is sent. MISSING: each system's own
  documentation is the source, under the driver's specification and ADR
  0005. Blocks: the driver, not the machine.
  - **Row 8's evidence program and lab mount** `[OWN]`. For each, record
    and review these measurements before using the Linux IPv4 driver on
    real servers. Measure on
    unconnected, non-blocking UDP. Induce one and several pending ICMP
    or asynchronous errors. Check how send and receive report and clear
    them, whether the next send transmits without an error drain,
    whether reads continue after an error, and how the receive's own
    retry after an interruption behaves (outside the owner's per-turn
    batch bound). Check that a full send
    reports the full datagram length. Treat a short result as a hard
    error. Check that the `rx.packet_max` + 1 receive buffer distinguishes
    oversized datagrams and preserves the header prefix needed by the
    before-drop fence. Force a real send `WouldBlock` under egress
    pressure and check at the peer that the refused datagram never
    arrived. For the Linux IPv4 socket read wait (single-descriptor
    `poll(2)` with `POLLIN` and a 1 ms requested timeout), also measure
    on Linux: early wake on empty, normal and oversized datagrams
    without consuming the payload; timeout overrun; sustained
    kernel-rejected ingress and interruption (a rejected datagram can
    produce readiness without a successful receive. Non-renewal was
    observed in the Linux Arm64 rejected-ingress test. Repeat on x86-64
    or record MISSING under sheet 30. Kernel rounding and scheduling
    can delay the return); and independently measure how a pending asynchronous error
    surfaces (`POLLIN`/`POLLERR`) and how the following receive and
    send behave, separate from `POLLHUP` and `POLLNVAL` cases.
    Use in-process loopback for effects it can show and
    isolated host measurements for the rest. A scripted socket error
    checks owner behaviour only. The rest of Q6 still blocks the other
    driver paths. The lab mount shows them on the exact revision that
    runs, under its paragraphs in ADR 0015.
- **Q7. Strength and shape of the reachability test.** IronAFS starts
  serials at 1, so a forged connection can pass with a guessed echo
  (5.10, point 7). Compare the replies and echoes for the 46-byte plain
  PING and a full PING like SA25. Vary the initial serial separately
  on incoming connections. If a random first serial interoperates,
  this specification adopts it.
- **Q8. User status.** No IronAFS service defines the user status field;
  it is ignored on receipt and sent as 0. A service specification that
  needs it amends 5.4, point 11.
- **Q9. Header service and status.** Observe labelled operations on
  two services sharing a port and a service with known nonzero user
  status. Compare bytes 22–27 and an independently known body at 28
  against SA1, SA15 and SA18. Vary the service slice on an established
  connection to see what the peer selects or caches.
- **Q10. Inactive and advisory flags.** Compare send bursts and
  receiver pacing when bits 3 and 5 vary independently (SA12 and SA13).
  Observe controlled specimens with bits 4, 6 and 7 set separately to
  test their effect (SA14).
- **Q11. Security slices.** Change the lab security class and compare
  bytes 23–25 with SA16 and SA17. Reproduce the nonzero null-class ACKs
  while varying one input at a time to explain bytes 24–25.
- **Q12. ACK trailer meanings.** Change the hop MTU alone and compare
  the tail at 49 + N with the largest received UDP payload. Change the
  receive window alone and compare the third word with outstanding
  DATA. Vary aggregation separately and count constituent packets
  against the fourth word. SA24 gives the baseline.
  Vary MTU, receive window and aggregation independently. Compare the
  four words with packet sizes, sends in flight and aggregation. Omit
  one advertisement at a time and measure the peer’s effective value to
  test omission and default behaviour.
  The second campaign lowered the hop's MTU alone. Both sides' words
  stayed as they were, and no DATA datagram grew past 1444 bytes; the
  full-size ones crossed as IP fragments (SC19). So that run does not
  test whether the first two words follow what is received. SA24, SC20
  and SB8 have the ACKs whose third word is 16. SC15 counts how far a
  file server's first sends lie above the client's ACKs. Still to do:
  lower the MTU of the client's own link, read twice, and vary the
  window.
- **Q13. ACK fields, entries and codes.** Vary reorder and receive
  capacity separately to explain bytes 28–31 (SA19). Create and fill a
  known hole and record the base entries and any extended reports to
  settle the feedback meanings. Observe the run, positive and negative
  entries, the sender's treatment of sequences below first packet, and
  each of codes 2–5 under its candidate stimulus (SA20 and SA22).
  Read bytes 32–35 and N directly in the registered active-call PING
  pairs and the earliest ACK in each direction. Extend the isolated
  test-cell cases to capture ACKs before any DATA in the acknowledged
  direction, record any zero first packet with its reason and N, and
  measure whether moving first packet backwards, keeping it equal or
  advancing it changes the ensuing sends. A genuine peer ACK with zero
  first packet triggers the §11 revisit.
  The second campaign gives the positive and negative entries (SC11),
  codes 2 and 3 with the packets they echo (SC13, SC14), the word at 36
  (SC12) and first packet in the ACKs that SC16 to SC18 describe before
  any reply DATA, 1 wherever they give it. Whether it is zero in any
  other captured ACK is not recorded in 12.1. Still open: bytes 28–31,
  which are zero in SC11; codes 4 and 5, which need a crafted sender
  (#236); and what a sender does with sequences below first packet.
- **Q14. Alternate ACK layouts.** In a registered isolated test venue,
  vary the reported span, including around 255 and 256 if the peer can
  produce it. Capture flags, body length, `N`, all three post-table
  octets, the bytes after them and the ensuing sends. Compare short,
  partial and extended forms with SA23–SA24 to establish defaults,
  extended counts and use of higher SACK bits. A reproducible genuine
  extended form below `21 + N`, above the count bound or shorter than
  its declared words triggers a reviewed compatibility decision. Record
  any peer use of the tail. If the peer cannot produce an extended form,
  record the stimuli and keep the layout unverified.
- **Q15. ACK timing and completion.** Capture replies of exactly 1,
  2, 3, 8 and many DATA packets. Pause a live reply before final DATA
  with bit 1 clear to isolate a code-8 timer. Repeat with a known
  final-packet stimulus and observe when the sender treats the call
  as fully acknowledged. Compare codes 8 and 9 and the timing against
  SA10, SA22, SA26 and SA28.
  Measure completion with cumulative and selective final
  acknowledgements.
  Window 002 of the second campaign has replies of 1, 2, 3, 8 and 47
  packets (SC6). SC7 to SC9 count what the stock client's ACKs of codes
  1, 8 and 9 echo. SC8 compares the sequence of the DATA that a code-9
  ACK echoes with the highest sequence named in the client's previous
  ACK of the call. SC9 compares the first packet of a code-8 ACK with
  the first packet of the previous ACK. In both, the client's serials
  say which ACK is the previous one. The campaign does not show what
  triggers codes 8 and 9. SC10 has the last ACKs and what was captured
  after them. Still open: the triggers, any timer, the paused reply, and
  what a server does when no ACK comes inside a long reply.
  In SR3 the fileserver continued the prototype's 47-packet reply
  after three reason-8 ACKs sent about 103 ms after the first
  unacknowledged DATA of each group. That timing is the prototype's.
  IronAFS's pace and delay rules are in 5.7, point 16.
  OBSERVED on 2026-12-28. The 65,536-octet lab fetch waited at most
  1.4 ms for the client. The longest wait in 44 fetches of 131,072
  octets was 1.9 ms. See the [lab evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md#acknowledgements).
  Detailed DATA and ACK order, counts and times are MISSING from the
  reduced tables. A sender with a window of one packet can still need
  the timer after an unflagged non-final packet, as can a sender that
  pauses with just one packet of advance. The standard client's
  triggers and the completion questions above remain open.
- **Q16. Live-call keepalive and give-up.** Keep a call open and
  silent for multiple intervals. Compare answered and unanswered
  pings through the timeout with the active pairs in SA25. Cut each
  direction alone on an outstanding call and measure give-up on both
  sides over repeated runs.
  The second campaign kept one call silent by freezing the file server
  (SC17) and holds one request that drew no visible response (SC18): the
  client's pings, its resent request, the server's answers and the
  reply. Both calls completed. SC17 has the gaps between the client's
  five sends after its first request, each within 1 ms of a multiple of
  0.512 s. Still open: the time from a request to a fileserver's ping,
  to be measured on each capture side; the client's limit, the rule
  behind the times, and a server's limit on a call it started.
- **Q17. Allocation and channel reuse.** Capture both sides from
  before several explicit restarts and through idle and reopen. Run
  sequential and overlapping calls to one peer. Compare bytes 0–19
  for the same upper connection bits with different low bits. Try
  known fresh identities and first call numbers including above 1,
  varying epoch zero and connection id zero separately. Compare
  outcomes with SA2–SA7 (Q2, Q4 and #236).
  The second campaign shows for a stock client: a new epoch word and
  connection-word base in each lifetime, the next word by 4, calls and
  serials from 1, the identity kept through idle and across windows
  (SC2, SC3), low bits 0 to 2 on overlapping calls with one serial count
  (SC5), and a file server's calls after the client restarts (SC4).
  Still open: the fourth low-bit value, a file server's overlapping
  calls, how the words are chosen, and fresh identities and first call
  numbers of IronAFS's own toward a server.
- **Q18. Serial allocation and counter limits.** Capture known
  retransmissions and both senders' counters near wrap. Track call
  numbers and DATA sequence near their limits to distinguish signed
  and unsigned treatment. Compare order and allocation with SA1,
  SA4, SA6 and SA7.
  Use the planned near-limit black-box observations to record the last
  DATA sequence, its successor or refusal, and the associated ACK
  first-packet and SACK fields around the signed boundary and wrap. The
  local byte-cap argument settles arithmetic for this proposal. Evidence
  of a required peer boundary behaviour triggers a revisit.
  Known retransmissions are in SC15, SC17 and SC19: each takes a
  new, higher serial. The counters near wrap remain to be seen.
- **Q19. Retransmission and window growth.** Compare two-sided
  captures of a fixed transfer under imposed delay or loss with the
  read in 002. Measure retransmission, backoff and window growth.
  The second campaign holds file servers' resends in window 004, as the
  server side captured them (SC15), one resend after a datagram was
  refused for its size (SC19), and a client's resent requests (SC17,
  SC18). No series long enough to show a backoff rule or window growth
  was captured, and no loss was imposed.
  In repeat 001 the prototype's initial single-packet requests had
  flags `0x05`, with request-ack clear. Both volume location procedures
  and the prototype's fileserver requests in the successful phase
  drew replies, including the request for a 47-packet reply (SR2).
  Row 3 uses `0x05` for initial requests and sets `0x07` `[OWN]` on
  single-packet DATA 1 retransmissions. Peer resend triggers, backoff
  rules, multi-packet resends and window growth remain open.
- **Q20. Aggregation.** Vary MTU and aggregation independently to
  locate the first jumbogram, the flags it uses and the preceding
  advertisement. Compare with SA13 and SA24.
  In window 005, with the hop's MTU at 1280, no DATA datagram exceeded
  1444 bytes, none carried bit 5 and the advertisements did not change
  (SC19). No aggregate has been seen in either campaign.
- **Q21. Type `0x0d`, VERSION and DEBUG.** Trace labelled stock
  version and debug queries and their replies to identify their
  bodies. Compare bytes 20–28 of the version query and the reply
  behaviour with SA27.
- **Q22. Control packets and error replies.** Observe the type,
  code, timing and source endpoint for unsupported opcode, short
  argument, unknown service and occupied-channel requests. Record
  genuine ABORT, BUSY, ACKALL, CHALLENGE and RESPONSE when elicited,
  including call-0 ABORTs and CHALLENGEs on outgoing calls. Compare
  bytes 8–11, 20–28 and the bodies with the inventory in SA8 (Q1).
  The second campaign, with a client's stops, packets reported missing,
  a refused datagram and a silent server, holds none of them (SC1).
  SR1 gives three abort values and their situations. SR4 gives type,
  call number, four-octet payload and code `0xffffffff` for the
  opening-call ABORT. The last row of `rx-sr01.txt` in 10.1 keeps the
  matching header fields and the four-octet body.
- **Q23. Anonymous calls.** Compare independent anonymous accesses
  to world-readable and private objects. Record which calls
  succeed, the error on refusal and any security exchange. Use the
  null-class captures in SA16 as the baseline.
- **Q24. Endpoint change.** Observe a port rewrite during an active
  call and any later reverse-direction call. Record the destination
  and whether the original call survives. Compare with the fixed
  endpoint pairs in SA3.
- **Q25. Rate for pre-lookup drops.** Which drop reasons in 5.4,
  points 1, 3, 4, 5 and 6 should feed the per-source rate and flood
  marker of 5.9, point 4? Run a simulator flood test for each reason
  and check the counts and marker. The datagrams are dropped either
  way. This affects diagnostics only and blocks nothing in this revision.
  The report carrier is defined in §5.11. For each candidate pre-lookup
  reason, compare a simulated burst through ordinary counting and
  through the proposed rate-accounting path. Include tracked sources, a
  full table, and failures before or during source normalization. Check
  attribution, exactly one count per refused datagram, the marker and
  the receive-state outcome. The rate decision must preserve the first
  failed check as the refusal reason. If the chosen policy keeps an
  over-rate drop under that named counter, Q25 must specify how the
  counted drop retains its over-rate classification so the same §5.11
  Boolean can be projected. `[OWN]`
  Decide for `too_long`, `too_short`, `mapped_source`, `bad_source`,
  `unknown_type`, `unused_type`, `bad_context` and `jumbo` using the
  paired simulator runs above.
- **Q26. SACK state and trailers after a reordered ACK.** ACKs with
  the same first packet were captured with decreasing upper endpoints
  and serials (SA7 and SA20). Determine how a reordered ACK with the same first
  packet may change SACK state, retransmission and the negative-ACK
  count. Can a later negative entry withdraw a positive entry, and
  what does a retransmission timeout do to the positive entry?
  Under 5.7, point 7, a reordered ACK with the same first packet
  may replace a later trailer value. Feed accepted equal-`F` ACKs with
  different positive and negative reports and trailers in both orders in
  the simulator and the later deliberate-reordering campaign. Measure
  the retained selective state, retransmitted sequences, negative-ACK
  count, timeout recovery, trailer value actually used and effective
  size and window. Apart from single-packet read request DATA 1
  retransmission under Q1, rows 3 and 5, the crate's transmit-window
  and retransmission work waits on this question. This revision can
  proceed.
  The captured pair was captured in reverse order of its serials. In the
  order of the sender's serials first packet never fell, in either
  campaign (SC22), but one ACK with an equal first packet reports a
  shorter run than the ACK before it (SC9's exception). So a later
  serial does not show that an ACK subsumes an earlier report, and the
  question stands.
- **Q27. Catalogue sink mapping.** When the catalogue entry is defined,
  pass a maximum-size redacted report through each generated sink
  mapping. Verify row numbers, flags, aggregate and audience. A sink
  that cannot carry the typed projection requires a mapping decision
  under O1 before publication.

- **Q28. Incoming calls.** The single-packet transport and reply budget
  for first anonymous contact are specified in 5.7, point 14 and 5.10,
  point 11. SC10 and SB7 show 32 → 468 and 76 → 28 octets; SR4 shows
  65538 then 213 before the opening reply in O2, and five copies each
  of 65538 and 205, no reply DATA, and an ABORT at about 112 s in S1.
  In SR5 both servers were answered and both completed every read. This
  motivates an acceptor. No stock recording in callbacks.md CB1 shows
  205. The first-read path leaves it silent.
  - **First read.** The evidence program and the lab mount use this path
    only as ADR 0015, "Prerequisites" allows. Each needs its own reviewed
    evidence for rows 1, 1a and 2 before lab-network use. The mount also
    needs approval for each run (first-read-only-mount.md, 5.11).
    [Callbacks](callbacks.md) 5.5
    specifies the proposed 65538 result from CB1's word classes. A33 and TC1,
    TC3 and TC5 cover its acceptance, the silent 205 case, supported
    source endpoints, loss and reopening. SR5 shows acceptance at
    first contact for one release on one IPv4 path.
    Callbacks 5.1.1, point 2 gives the core fence requirements for any
    reachable real-server read.
  - **Single-threaded mount.** The run-wide count in
    [callbacks.md](callbacks.md#the-single-threaded-mount) covers
    observed loss. In the fresh path without keepalives, drop a break
    and every repeat before Rx, including at a full receive buffer, and
    separately exercise the loss reports the build can receive. Include
    idle and in-flight loss, the last drain and a short suspend. Capture
    both ends through the next completed call. Show which losses are
    visible before claim, including when the drop report needs a later
    datagram. An empty receive proves only that the socket is drained.
    The model marks unreported loss as lost and refuses success.
    Observed loss crosses earlier proof before claim. Unreported loss
    and an unobserved suspend under 1 s still owe evidence. Until the exact
    build can detect or rule out such loss before claim, no reachable
    read rests on this case. For the lab mount alone, ADR 0015,
    "Prerequisites", states what the request in progress can then
    return, and until when.
    A new server-backed request fetches its evidence afresh or fails.
    For a local kept page, see [ADR 0019](../adr/0019-kept-listings-lab-trial.md#consequences)
    and [first mount §5.2](first-read-only-mount.md#52-one-request-from-the-device-to-the-device).
    TC2 still supplies A14 and ADR 0015, row 5 for trust without a cap.
    Rows 1, 1a, 2, 3, 4 and 7 apply as ADR 0015 states. Row 3 still
    needs total work, packet and byte bounds, including what a forged
    address can draw. Under a stated load of strangers and one hostile
    known server show that other servers' breaks and replies to our
    calls arrive in time. Include full buffers, bursts and a drain at its limit.
    The lab mount serves while idle only as ADR 0015, "Prerequisites",
    allows. Idle service in any other build, reachable admission and
    further wire forms each need their own qualification.
  - **Open specification item: reachable daemon callback losses.**
    The wider rules and admission stay gated. The hold, pause, tick
    and reservations must establish these properties:
    - Stopping reads on any socket covers every source and both
      families, before the stop and before reading resumes.
    - A second loss before the next advance fences fetches and keepalives
      in flight and kept answers recorded since the first loss, including
      before confirmation.
    - Before freeing or dropping an incomplete request, a start refused
      for its form, a BUSY-dropped higher start or a local-limit drop,
      fence everything that input could cover. Every such advance reaches
      the install, kept-use and binding-submission checks.
    - Strangers cannot consume the overload budget for known servers.
      Neither strangers nor one hostile known server can stop reads of
      other known servers. Bound socket attempts on the wider path too.
    - Feedback acknowledges no request whose effect is unrecorded.
      On ingress without a valid clock sample, preserve the
      before-discard fence and refuse time-dependent work.
    - Scope inferred from an address requires a current map maintained
      on the receiving thread. Unresolved scope widens.
    Qualify loss before Rx through TC2, and qualify multipart and
    higher-start wire behavior under Q1. These are requirements for
    resolving Q28, not daemon implementation rules.

- **Q29. Outgoing calls.**
  - when permitted by 5.7, point 16, the last ACK of a call is sent once.
    What a server does when it is
    lost, and whether IronAFS must answer the copies it then sends, is
    not observed. Settled by a run in which the hop drops that ACK;
  - the pace of ACKs inside a long reply is set by 5.7, point 16.
    Q15 gives the observed lab waits and the remaining peer questions;
  - an ABORT for a cancelled call. The seam's cancel carries no code
    (seams specification, 5.4, point 1), so none is sent. Blocks: nothing.

## 14. Review

- [First version review record](../reviews/2026-11-21-m2a-55-rx.md)
- [Stage A review record](../reviews/2026-12-08-55-rx-stage-a.md)
- [DATA validation and admission review record](../reviews/2026-12-10-55-data-admission.md)

- [Second campaign review record](../reviews/2026-12-24-55-rx-facts.md)
- [Review record of Q1's rows](../reviews/2026-12-25-65-read-gates.md)
- [Rules for outgoing calls review record](../reviews/2026-12-24-55-rx-outgoing.md)
First-read design and pending gates are in the
[author record](../reviews/2026-12-25-55-first-incoming-calls.md).
