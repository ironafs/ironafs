<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Rx transport and the null security class

Status: draft (2026-12-08). Raised in issue #55. The first version was
written from documents only. This second version records the stage A
observations of run `P20261208T150938Z-c5e368826004`. ADR 0006's test 14,
the sender-dependent cases and the keepalive receipt remain due (Q1).
The `ironafs-rx` crate waits as Q1 says.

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
plain ACK layout and exchanges, and the idle type-`0x0d` traffic.
The community draft X1 is a lead under README, "Sources and provenance",
rules 12 and 14. The rest of the Rx wire facts stay UNVERIFIED. Nothing
is coded from an UNVERIFIED point ([README](README.md), "Labelling claims").

## 1. What this implements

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
> - `ironafs-rx` knows nothing of AFS.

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

ADR 0004, N7, point 5 (**Firm**), the invariant:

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
     [xdr.md](xdr.md). Rx delivers a bounded byte stream per direction;
     it knows nothing of AFS (C4, point 4);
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
5. As acceptor (the callback service), Rx charges every byte of state to
   the sending peer and to a total, sends no more than twice what an
   unverified source sent, and at a cap hands the overload to its user
   before anything is dropped; when its fixed allowance for held excess
   is full, the `rx` thread stops reading, after raising a pause
   generation that the serve path compares (5.10).
6. The machine is pure: datagrams, time and randomness in; datagrams to
   send, deliveries, outcomes and events out (C3, point 1). The driver
   owns the sockets and the pause generation, and checks each outgoing
   datagram's permit generation immediately before it sends (5.12).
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
- **Permit generation:** a per-connection counter the user raises when it
  fences or closes a connection, and whenever the credential generation
  or a fence that N7's predicate applies to the connection changes (5.12,
  point 4).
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
   | 0 | 4 | epoch word | Stable within each observed DATA/ACK call `[X1 "Rx Connections": OBSERVED (12.1 SA2)]`. Bit 31 is set on those words `[SA2: OBSERVED (12.1 SA2)]`. The ignore-source meaning of bit 31 and the choice of the lower 31 bits are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 4 | 4 | connection word | A second identity word in the observed calls `[X1 "Rx Connections": OBSERVED (12.1 SA3)]`. Its low two bits are clear in those calls `[SA3: OBSERVED (12.1 SA3)]`. The division into a 30-bit connection id and a 2-bit channel is `[X1 "Rx Connections": UNVERIFIED]`. |
   | 8 | 4 | call number | Distinguishes observed DATA/ACK calls on repeated identities `[X1 "Rx Connections": OBSERVED (12.1 SA4)]`. The general use of zero for connection-level packets is `[X1 "Rx Connections", "Packet Types": UNVERIFIED]`. |
   | 12 | 4 | sequence | Positions from 1 independently in each observed DATA direction and 0 on the observed ACKs `[X1 "Rx Connections": OBSERVED (12.1 SA6)]`. The type-`0x0d` probes during the 003 idle interval carry zero `[SA27: OBSERVED (12.1 SA27)]`. Sequences on other types are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 16 | 4 | serial | A sender's packet number across DATA, ACK and successive calls on an observed identity `[X1 "Rx Connections": OBSERVED (12.1 SA7)]`. Serials can be received out of numeric order `[SA7: OBSERVED (12.1 SA7)]`. Peer allocation order, numbering on retransmission and wrap are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 20 | 1 | type | Distinguishes observed DATA, ACK and type `0x0d` (point 2 and SA8). |
   | 21 | 1 | flags | The observed bits and their associations are in point 3. |
   | 22 | 1 | user status | service-specific, 0 unless a service defines it `[X1 "Rx Connections": UNVERIFIED]` |
   | 23 | 1 | security index | Zero on the known null-class traffic `[X1 "Rx Connections": OBSERVED (12.1 SA16)]`. Class selection and other class assignments are `[X1 "Rx Connections": UNVERIFIED]`. |
   | 24 | 2 | security-specific | Seven null-class ACKs carry nonzero bytes `[SA17: OBSERVED (12.1 SA17)]`. Class ownership is `[X1 "Rx Connections": UNVERIFIED]`. IronAFS sends zero for the null class and accepts any received value on that class (5.8, point 10) `[OWN]`. |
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
   it as the packet's **direction** for lookup. Bit 1 requests an ACK
   on the paired reply DATA in 002
   `[X1 "Rx Connections": OBSERVED (12.1 SA10)]`. It also appears on
   the captured ACK pings `[SA25: OBSERVED (12.1 SA25)]`. Bit 2 marks
   final DATA in the observed call directions
   `[X1 "Rx Connections": OBSERVED (12.1 SA11)]`. Bit 3 appears on
   some nonfinal DATA `[SA12: OBSERVED (12.1 SA12)]`. Bit 5 appears on
   every captured ACK `[SA13: OBSERVED (12.1 SA13)]`. The reserved or
   unassigned roles of bits 4, 6 and 7 remain UNVERIFIED (SA14).
   On the observed type-`0x0d` packets, bit 0 is clear and bit 2 is set
   `[SA8: OBSERVED (12.1 SA8)]`. Their meaning on that type is open.

4. **ABORT payload:** one 4-byte code, read as a signed 32-bit integer
   `[X1 "Packet Types": UNVERIFIED]`. Rx does not interpret it (C46,
   point 3) `[OWN]`.

5. **ACK payload**, at offsets from the start of its body. The table
   names the fields as X1 does. Meanings beyond the observed associations
   below are `[X1 "Packet Formats and Protocol Constants", "Call
   Layer": UNVERIFIED]`.

   | Offset | Width | Field |
   |---|---|---|
   | 0 | 2 | buffer space (unused, 0) |
   | 2 | 2 | maximum skew (unused, 0) |
   | 4 | 4 | first packet |
   | 8 | 4 | previous packet |
   | 12 | 4 | serial (of the packet that prompted this ACK, or 0) |
   | 16 | 1 | reason |
   | 17 | 1 | ack count, N |
   | 18 | N | selective acknowledgement table (SACK), one octet per packet |
   | 18 + N | 3 | reserved octets; with the extended-SACK flag, the first may be a 256th SACK octet, the second is the trailer count and the third the extra-SACK count |
   | 21 + N | 4 each | trailers, in order: maximum packet size, recommended packet size, receive window, packets per jumbogram |

   In the captured ACKs, byte 17 gives N, with N entries followed by
   three zero octets and four big-endian words at 21 + N
   `[X1 "Packet Formats and Protocol Constants", "Call Layer": OBSERVED (12.1 SA23, SA24)]`.
   In 002, bytes 0–3 are zero `[SA19: OBSERVED (12.1 SA19)]`.
   Where N is positive, the words at 4 and 8 bound the reported run in
   the observed read ACKs `[X1 "Call Layer": OBSERVED (12.1 SA20)]`.
   Each entry in 002 is `01` for one received sequence
   `[X1 "Call Layer": OBSERVED (12.1 SA20)]`. The serial at offset 12
   echoes a packet in the code-1, code-7 and code-9 cases and is zero
   in the code-6 and code-8 cases in 002
   `[X1 "Call Layer": OBSERVED (12.1 SA21)]`. The four trailer meanings
   and the buffer-space and skew meanings remain UNVERIFIED.

   The trailer start can be unaligned
   `[X1 "Call Layer": OBSERVED (12.1 SA23)]`. X1 says a short payload
   can omit some or all of the words `[X1 "Call Layer": UNVERIFIED]`.
   With the extended-SACK flag, extra SACK tables may follow the trailers
   `[X1 "Packet Formats and Protocol Constants": UNVERIFIED]`; IronAFS
   never reads them (5.4, point 12).

   Reason codes 1 (requested) and 6 and 7 (ping and ping response) have
   the corresponding exchanges in the captures `[X1 "Packet Formats
   and Protocol Constants": OBSERVED (12.1 SA22, SA25)]`. Codes 8 and 9
   distinguish ACK patterns in the read `[SA22: OBSERVED (12.1 SA22)]`.
   X1's names for 8 and 9 (delay and idle) and the assignments of 2
   (duplicate), 3 (out of sequence), 4 (exceeds window) and 5 (no space)
   are `[X1 "Packet Formats and Protocol Constants": UNVERIFIED]`.

   The meaning of SACK octet i (0 ≤ i < N, and i < 256): its least
   significant bit is 1 if the packet with sequence first packet + i was
   received, 0 if not `[X1 "Call Layer": UNVERIFIED]`. With the
   extended-SACK flag, the other bits of the octet describe packets 256
   and more beyond `[X1 "Packet Formats and Protocol Constants":
   UNVERIFIED]`; IronAFS never needs them (5.7, point 6).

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
| `rx.recv_window` | 32 packets | packets of one call held for the user, per direction; so at most 32 × 1416 = 45 312 bytes of payload per call | twice X1's historical default of 16 for read throughput, while a call's buffer stays bounded; below 255 so the plain SACK covers it (5.7, point 6) |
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
| `rx.unverified_factor` | 2 | bytes sent to an unverified peer, as a multiple of bytes received from it | 5.10, point 7 |
| `rx.drop_table_entries` | 256 sources | the per-source drop counter table (ADR 0006, item 7) | a fixed table; an aggregate counter beyond it |
| `rx.unmatched_rate` | 100 packets per second per source | unmatched packets from one source counted as ordinary drops; beyond it they are counted as `over_rate` (ADR 0006, item 7) | separates a flood from stray traffic in diagnostics without extra work per packet |
| `rx.drop_report_interval` | 60 s | how often the drop counts are handed to the user | one event per interval, never one per packet |
| `rx.icmp_table_entries` | 64 peers | the per-peer ICMP and socket-error counter table (5.9, point 9) | a fixed table; an aggregate counter beyond it |
| `rx.event_queue_bytes` | 262 144 bytes | events waiting for the user, beyond the reserved slots (5.11, "The event queue") | a fixed bound however fast a peer can make events; an event that does not fit is counted, never queued |
| `rx.icmp_hint_interval` | 1 s | the least time between two `IcmpHint` events for one peer, or for the aggregate | a hint stays prompt, while an error stream costs at most one event per peer per second |
| `rx.read_batch` | 64 datagrams | datagrams the driver reads before it runs timers and sends | unmatched traffic cannot starve live calls of the thread (5.9, point 4) |
| `rx.identity_bound` | 4096 pairs | live outgoing connections plus reserved retired identities (ADR 0006, item 8) | 5.6, point 1 |
| `rx.identity_redraws` | 8 draws | draws per new outgoing connection before it fails | a collision of a 61-bit draw is negligible; eight absorbs a broken `Rng` quickly and fails closed |
| `rx.call.deadline_max` | 1800 s | the longest call deadline the user may set | bounds R (5.6, point 2) |
| `rx.peer_linger` | 120 s | the longest a peer is assumed to keep sending after a call ends on IronAFS's side | UNVERIFIED for real peers (section 13, Q3); sets R |
| `rx.identity_margin` | 60 s | margin for network delay in R | ADR 0006, item 8 |
| `rx.idle_timeout` | 60 s by default; the user may set 10 s to 600 s per call | T: a call whose peer is not heard from for T fails (5.7, point 12) | X1 leaves T to the upper layer |
| `rx.rto_initial`, `rx.rto_max` | 1 s, 10 s | the retransmission timeout before a sample, and its ceiling | 5.7, point 11 |
| `rx.ack_delay` | 100 ms | the delay before a DELAY acknowledgement | 5.7, point 9 |
| `rx.busy_backoff` | 250 ms, doubling, at most 4 s | the wait after a BUSY | ADR 0006, item 3 |
| `rx.busy_defer_max` | the smaller of 10 s and half the time left to the call's deadline when the call started | cumulative deferral per call | ADR 0006, item 3: the call keeps at least half its time for normal retransmissions |
| `rx.response_interval` | 500 ms | the least time between two RESPONSEs on one connection | ADR 0006, item 6 |
| `rx.responses_per_handshake` | 4 | RESPONSEs before an exchange completes on the connection | ADR 0006, item 6 |
| `rx.ping_reply_interval` | 250 ms | the least time between two PING-RESPONSEs on one connection | a forged PING stream costs bounded replies |
| `rx.verify_pings_max` | 3 | reachability PINGs per unverified incoming connection | 5.10, point 7 |

Derived values:

- **R**, the identity reservation window, is `rx.call.deadline_max` +
  `rx.peer_linger` + `rx.identity_margin` = 1980 s (ADR 0006, item 8).
- The receive buffer of one call is at most `rx.recv_window` ×
  `rx.payload_max` bytes; the user's per-call caps bound what it is
  handed in total.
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
   connection id. Use the call identity and channel state where the
   type requires them (5.6, point 7). Lookups and eligibility checks
   inspect current state without changing it.
   - For DATA, use point 15 for placement, validation and dispatch.
   - For other types on a found connection, dispatch after the
     applicable checks: 5.7 for ACK and ACKALL, and 5.9 for ABORT, BUSY,
     CHALLENGE and RESPONSE.
   - Other types without a connection match are dropped (`unmatched`)
     and counted per source (5.9, point 4).
8. **Service id and security index** on a found connection are compared
   with the connection's own. A difference is counted
   (`service_mismatch`, `security_index_mismatch`) and does not by itself
   drop the packet (ADR 0006 D1.1: Firm; its decided question 2); the
   connection's own values are used. For DATA, remember any mismatch
   for the diagnostic at the outcome in point 15. The service-correlated
   slice and the null-class index are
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
    `[SA7: OBSERVED (12.1 SA7)]`. There is no drop for a gap or decrease
    in header serials, and DATA order comes from sequence. The header
    serial is read to echo in an ACK (5.7, points 9 and 12). The
    separate ACK body serial can match a packet IronAFS sent (5.7,
    point 11, and 5.10, point 7).
11. **Flags** not defined for the type, and the reserved bit 0x10, are
    ignored `[OWN]`: X1 defines no rejection for them, and their values
    change nothing IronAFS does. User status is ignored on receipt
    `[OWN]`: no IronAFS service defines it (section 13, Q8). Byte 22
    stays zero in the observed packets `[SA15: OBSERVED (12.1 SA15)]`.
12. **ACK payload** (5.1, point 5), decoded only after the lookup has
    found the connection and the live call (5.7, point 6). The captured
    form has N entries, three zero bytes and four words at body offset
    21 + N `[X1 "Call Layer": OBSERVED (12.1 SA23, SA24)]`. Apply these
    checks:
    - shorter than 18 bytes: dropped (`ack_short`);
    - shorter than 18 + N, with N the ack count: dropped (`ack_short`);
    - the trailers are read from offset 21 + N, in order, each only if
      all four of its bytes are present; a field cut short is absent, and
      bytes after the last field read are ignored, since X1 has a
      receiver ignore trailer fields it does not know `[X1 "Call Layer":
      UNVERIFIED]`;
    - with the extended-SACK flag: the trailer count octet is read but
      not trusted, IronAFS reads at most the four fields above, and
      extra SACK tables are never read `[OWN]`, because no packet IronAFS
      has in flight can be described by them (5.7, point 6). X1 says a
      receiver must ignore extra SACK tables that are missing or cut
      short `[X1 "Packet Formats and Protocol Constants": UNVERIFIED]`;
    - the reserved octets, buffer space and maximum skew are not checked
      `[OWN]`, for the reason of point 9.
13. **ABORT payload** of any length other than 4 is dropped
    (`abort_length`) `[OWN]`: a strict rule drops at worst a genuine
    abort, which then costs a timeout (ADR 0006, "Consequences");
    capture evidence may relax it (section 11). The captures contain
    no ABORT `[SA8: OBSERVED (12.1 SA8)]`. Its length and contexts
    remain `[X1 "Packet Types": UNVERIFIED]`.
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
      remembered number on the channel if it has one. This includes
      a repeat of the last call's number after that call has ended
      (5.6, point 3). Other unmatched DATA reaches start selection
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
   sequence accepted and held `[X1 "Call Layer": UNVERIFIED]`. N is the
   number of packets from first packet to the highest sequence held,
   at most `rx.recv_window`. The three reserved octets are 0. All four
   trailers are sent: maximum and recommended packet size 1444
   (`rx.packet_max`), receive window `rx.recv_window`, packets per
   jumbogram 1. The slow-start-ok flag is set, since IronAFS's sender
   follows 5.7, point 11 `[OWN]`. The request-ack flag is set only on a
   PING `[X1 "Call Layer": UNVERIFIED]`. Size: 28 + 18 + N + 3 + 16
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
   caveat otherwise.
2. **Retirement.** An outgoing connection retires when its user closes
   it, or when it has had no live call for the time its user set when
   opening it. On retirement its epoch and connection id pair is
   reserved for R (5.2), measured on the monotonic clock (C37), and
   longer while an ABORT event of the connection waits untaken in its
   reserved slot (5.11, "The event queue"); its connection id alone is
   not reserved, so it may be drawn again at once
   under another epoch (ADR 0006 D2.1). A packet for a retired identity
   matches nothing and is dropped as `unmatched`.
3. **Channels and call numbers.** Within each observed identity the
   call starts increase by one
   `[X1 "Rx Connections": OBSERVED (12.1 SA4)]`. The low
   connection-word bits are 00 `[SA3: OBSERVED (12.1 SA3)]`. Four-channel
   operation, the limit of one call at a time per channel, channel
   reuse and acceptance of a first call above 1 remain
   `[X1 "Rx Connections": UNVERIFIED]`.
   - X1 describes four channels per connection, 0 to 3, with one call
     at a time on each channel `[X1 "Rx Connections": UNVERIFIED]`;
   - X1 says call numbers on a channel strictly increase, the first
     may be any positive value and each later one is usually the
     previous plus 1 `[X1 "Rx Connections": UNVERIFIED]`;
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
     above and rejects a repeat of an ended call. A qualified start
     uses sequence 1 and a higher number if the channel has carried
     a call, subject to 5.7, point 14 and 5.10, point 3.
4. **Serials.** IronAFS starts its send counter at 1 per connection
   and advances it by 1 for each packet, across types and
   calls and for retransmissions. After 2³² − 1 it wraps to 1. This
   local allocation rule gives each send a serial to echo or match
   `[OWN]`. The observed sender counts span DATA, ACK and successive
   calls `[X1 "Rx Connections": OBSERVED (12.1 SA7)]`. Same-call ACKs
   were captured with serials 29 then 28 on both sides of the hop
   `[SA7: OBSERVED (12.1 SA7)]`. IronAFS accepts either order subject
   to the other packet checks (5.4, point 10). Peer allocation order,
   retransmission and wrap stay `[X1 "Rx Connections": UNVERIFIED]`.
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
7. **The call lookup** adds the channel and the channel's current call
   number to the connection lookup.

### 5.7 Calls

**Outgoing calls (IronAFS is the initiator).**

1. **Start.** The user starts a call on an open connection with: the
   request bytes or a stream, `rx.call.request_max`, `rx.call.reply_max`,
   T (`rx.idle_timeout`), a deadline on the monotonic clock no later
   than `rx.call.deadline_max` from now, and whether it is a keepalive
   call. Rx picks a free channel; if none is free, the start waits
   inside its deadline. A keepalive call is the exception (5.6, point
   3): it takes only a channel that has carried no call on its
   connection, which is always free, and if the connection has none it
   is refused at once with `StartRefused`, never left waiting.
   IronAFS starts a call with DATA sequence 1, matching the
   call-start check in 5.4, point 7 `[OWN]`. The captured requests
   start with DATA sequence 1
   `[X1 "Call Layer": OBSERVED (12.1 SA6)]`.
2. **Request.** DATA packets carry the request in order, sequence 1, 2,
   and so on `[X1 "Call Layer", "RPC Layer": UNVERIFIED]`. The observed
   single-packet requests carry sequence 1
   and the last-packet flag
   `[X1 "Call Layer", "RPC Layer": OBSERVED (12.1 SA6, SA11)]`.
   Multi-packet and empty requests remain
   `[X1 "Call Layer", "RPC Layer": UNVERIFIED]`.
3. **Waiting.** After the last request packet, the call waits for the
   reply. The first reply DATA packet acknowledges every request packet
   `[X1 "Packet Types": UNVERIFIED]`.
4. **Reply.** Reply DATA is accepted in order within `rx.recv_window`
   (point 8). A reply DATA packet that arrives before IronAFS has sent
   its last request packet is dropped (`early_reply`) `[OWN]`: X1 says
   the acceptor sends nothing until it has the whole request `[X1 "RPC
   Layer": UNVERIFIED]`, and failing the call on such a packet would let
   a matched forgery end a call outside ADR 0006's bounds.
5. **Completion.** The call completes when every reply packet up to and
   including the one with the last-packet flag is received `[X1 "RPC
   Layer": UNVERIFIED]`; IronAFS then sends an ACK covering them at once
   (point 9). The observed ACKs after final DATA use different codes
   and report the final sequence in two forms
   `[SA26: OBSERVED (12.1 SA26)]`. Reply bytes beyond `rx.call.reply_max`
   fail the call with `ReplyTooLarge`. The RPC layer checks whether
   the reply holds exactly the expected bytes (section 2). The outcome
   reports the connection's security class and level and the receiving
   local endpoint, so the user can apply C19 and C32, point 1.

**Acknowledgements.**

6. **Receiving an ACK** for a live call (it matched the call lookup).
   The captured positive runs have one `01` entry per sequence,
   starting at first packet `[X1 "Call Layer": OBSERVED (12.1 SA20)]`.
   The effect of reordered ACKs on SACK state remains open (Q26).
   Process the reported sequences under these checks without ordering
   ACKs by their header serial (5.4, point 10):
   - a first packet lower than the highest first packet already seen on
     this call is ignored (`ack_backwards`) `[X1 "Call Layer":
     UNVERIFIED]`, compared as an offset from the call's first unacked
     sequence (section 6);
   - a first packet beyond the next sequence IronAFS would send, or a
     SACK bit of 1 for a sequence IronAFS has not sent, drops the ACK
     (`ack_invalid`) `[OWN]`: it acknowledges data that does not exist;
   - every sequence below first packet is hard-acknowledged and its
     buffer may be released `[X1 "Call Layer": UNVERIFIED]`;
   - for each offset i with 0 ≤ i < min(N, 256), SACK octet i's least
     significant bit says whether first packet + i was received
     `[X1 "Call Layer": UNVERIFIED]`; with N = 0 there is no such offset,
     and the ACK only hard-acknowledges. IronAFS never has a packet in
     flight more than 254 sequences beyond first packet, since its
     transmit window is at most `rx.send_window_max` packets from its
     first unacknowledged one, which the ACK has just set to first
     packet. So the bit for offset i is the least significant bit of
     octet i in both formats, and the other bits and extra tables are
     never needed (5.4, point 12);
   - a soft-acknowledged packet (bit 1) is kept but not retransmitted; a
     negatively acknowledged one is retransmitted as flow control allows
     `[X1 "Call Layer": UNVERIFIED]`;
   - previous packet is not used `[OWN]`: X1 calls it unreliable without
     the extended-SACK flag `[X1 "Call Layer": UNVERIFIED]`, and IronAFS
     needs it in neither format.
7. **Trailers received** set the sender's view of the peer, each kept
   until the next accepted ACK that updates it. If reordered ACKs have the same
   first packet, an earlier advertisement can replace a later one
   until another accepted ACK updates that field (Q26). The four word
   positions are `[X1 "Call Layer": OBSERVED (12.1 SA24)]`. The
   captured values vary across senders and can change within a call
   `[SA24: OBSERVED (12.1 SA24)]`.
   The size, window and aggregation meanings remain UNVERIFIED (Q12).
   IronAFS applies these bounds to the draft fields:
   - maximum and recommended packet size: a value below 28 + the class's
     overhead + 1 is ignored; a value above `rx.packet_max` is read as
     `rx.packet_max` `[OWN]`;
   - receive window: the transmit window is at most this, and at most
     `rx.send_window_max` `[X1 "Call Layer": UNVERIFIED]`; 0 is read as 1
     `[OWN]`, so a call still progresses one packet at a time and ends at
     its deadline if the peer never opens the window;
   - packets per jumbogram: ignored `[OWN]` (5.5, point 6).
8. **Receiving DATA** for a live call, in either role. With E the next
   sequence the user has not been given and W = `rx.recv_window`.
   The captured DATA starts at sequence 1 and marks final DATA
   `[X1 "Call Layer": OBSERVED (12.1 SA6, SA11)]`. The receiver applies
   these window and sequence checks:
   - sequence 0: dropped (`bad_sequence`) before class open under 5.4,
     point 15;
   - offset sequence − E (section 6) at least W: dropped, with an ACK of
     reason exceeds window `[X1 "Call Layer": UNVERIFIED]`;
   - a sequence already held or already given to the user: dropped, with
     an ACK of reason duplicate `[X1 "Call Layer": UNVERIFIED]`;
   - a sequence above the one that carried the last-packet flag: dropped
     (`after_last`) `[OWN]`;
   - a second packet with the last-packet flag at a different sequence:
     dropped (`after_last`) `[OWN]`;
   - otherwise, for an incoming call, check admission under 5.10,
     point 3 before keeping new payload. Hold accepted payload; if it
     is not E, send an ACK of reason out of sequence
     `[X1 "Call Layer": UNVERIFIED]`;
   - held packets from E on are given to the user in order; giving them
     advances E and so first packet in the next ACK `[X1 "Call Layer"
     ("Flow Control"): UNVERIFIED]`.
   The ACKs this point sends are limited to one per received DATA packet.
9. **Sending ACKs.** A PING follows point 12. For other packets IronAFS
   answers an ACK request at once with reason requested and echoes
   the packet's serial. The paired ACK requests on reply DATA in 002 draw
   code 1 with that echo `[X1 "Call Layer": OBSERVED (12.1 SA10, SA21, SA22)]`.
   The code and echo for the three bit-1 reply DATA packets in 001
   and other ACK request cases stay `[X1 "Call Layer": UNVERIFIED]`.
   IronAFS sends reason delay after `rx.ack_delay` while received
   DATA is unacknowledged. It sends at once when the last reply packet
   completes an outgoing call, with reason requested if asked and delay
   otherwise `[OWN]`. The assignment of code 8 to reason delay stays
   `[X1 "Packet Formats and Protocol Constants": UNVERIFIED]`. IronAFS
   omits reasons idle and no space `[OWN]`. It holds
   only what its window allows. The captures show codes 8 and 9 during
   the read `[SA28: OBSERVED (12.1 SA28)]` and after final DATA
   `[SA26: OBSERVED (12.1 SA26)]`.
   The peer's triggers and timer values remain open (Q15).
10. **ACKALL** received for a live call acknowledges every DATA packet
    IronAFS has sent on it `[X1 "Packet Types": UNVERIFIED]`; it is
    handled as an ACK whose first packet is IronAFS's next sequence,
    with the same checks.

**Retransmission and flow control.** IronAFS's own sending behaviour,
following X1's description `[OWN]`; X1's text is a lead for it, not a
wire fact, since it governs only what IronAFS sends.

11. **Timers and windows.**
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
      with a new serial and the same sequence `[X1 "Rx Connections":
      UNVERIFIED]`.
    - Packets in flight never exceed the smallest of the transmit window
      (point 7), the congestion window, and `rx.send_window_max`.
    - Congestion control is X1's: a congestion window starting at 1
      packet; on three negative ACKs in a row or a retransmission
      timeout, the threshold becomes half the effective window, at least
      2; a timeout resets the window to 1; below the threshold the window
      grows by 1 per newly acknowledged packet, at or above it by 1 per
      ACK `[X1 "Call Layer" ("Flow Control"): UNVERIFIED]`.
      The effect of reordered ACKs on negative-ACK counting and
      retransmission remains open (Q26).
12. **Keepalive and timeout**, per live call, with T its idle timeout and
    KT = T ÷ 6. The captured active-call code-6 ACKs draw code-7 ACKs
    echoing the ping's serial `[X1 "Call Layer": OBSERVED (12.1 SA25)]`.
    The idle type-`0x0d` series is a separate pattern (SA27). Periodic
    live-call ping cadence and timeout behaviour stay
    `[X1 "Call Layer" ("Keepalive and Timeout"): UNVERIFIED]`.
    - if nothing has been received on the call for KT, and no PING was
      sent in the last KT, IronAFS sends an ACK of reason ping with the
      request-ack flag;
    - a received ACK of reason ping with request-ack, on a live call,
      draws one ACK of reason ping response carrying the ping's serial,
      at most one per `rx.ping_reply_interval` per connection;
    - a control packet received on the call that passes 5.4 and the call
      lookup counts as hearing from the peer. For DATA, count hearing
      only on acceptance into the call's receive state or classification
      as valid duplicate or exceeds-window feedback for that call. A
      successful start establishes the new call's receive time. BUSY
      feedback to a higher start does not refresh the previous call.
      Every other DATA outcome leaves peer-heard time unchanged,
      including payload and class refusals, rekey, `bad_sequence`,
      `early_reply`, `after_last` and cap-only overload. A forged packet
      that meets the applicable conditions can keep a call alive until
      its deadline, never past it;
    - with nothing heard for T, the call fails with `Timeout`; at its
      deadline it fails with `DeadlineExceeded`, whatever is heard.
13. **Rx never retries a call** `[OWN]`, from N45, point 4, and ADR 0006
    D1.5. A failed call reports `sent_any`: whether any request DATA
    packet of it was handed to the driver; a packet the call-end purge
    removed before the driver performed it (5.12, point 4) was not
    handed. Whether a call may be retried
    is the user's decision. Rx's part of ADR 0006, item 8: a call that
    ended by `Timeout` or `DeadlineExceeded`, including after a call-0
    hint, is retried by the user, through N7, only on a connection opened
    after it ended, so with a fresh wire identity (5.6, point 1). The old
    connection keeps serving its other calls and new ones; neither a
    timeout nor a hint closes it (ADR 0006 D1.2).

**Incoming calls (IronAFS is the acceptor).**

14. An incoming call is opened as 5.10 says. Its request DATA is received
    by point 8, up to the service's request cap. Rx holds the request,
    charged as 5.10, point 2, says, until it is complete, and then gives
    it to the service once, whole; the window of point 8 bounds only the
    packets held beyond E. While the service has not finished the reply,
    a higher start on the same channel that passes 5.4, point 15 draws
    one BUSY for that call number, sent within the unverified budget
    (5.10, point 7), and is dropped `[X1 "Packet Types": UNVERIFIED]`.
    The BUSY path opens no call. The service submits the reply
    whole; Rx takes it only if it is at most the service's reply cap and
    its bytes can be charged (5.10, point 2), and otherwise refuses the
    submission, counts it (`reply_refused`), sends no reply DATA, and
    leaves the call to end as below `[OWN]`. A reply submitted after the
    call ended (by the deadline below or by an ABORT, 5.9, point 6) is
    refused the same way, and the service is told the call had ended.
    The reply is sent as DATA with the last-packet flag on its final
    packet. The observed replies include a header-only final DATA
    `[X1 "Call Layer": OBSERVED (12.1 SA11)]`. The call completes
    when the peer acknowledges every reply packet, or in the same
    transition that admits a higher call number on the channel under
    5.10, point 3. The admitted start acknowledges the previous reply
    `[OWN]`. It fails at `rx.in.request_deadline` for an
    incomplete request (5.10, point 9), and at `rx.in.reply_deadline`
    after the request was complete if by then the reply is not
    submitted or not every reply packet is acknowledged (`reply_expired`)
    `[OWN]`: the service's effects stand, the reply and its
    retransmissions stop, its queued sends are dropped (5.12, point 4),
    its charge is released, and no ABORT is sent (point 15). A peer that
    withholds its ACKs so holds reply state for at most
    `rx.in.reply_deadline`.

**Aborts IronAFS sends.**

15. IronAFS sends an ABORT only on a connection it holds, for a call or
    connection it holds, and only with a code its user supplies: when the
    user cancels an outgoing call, or a service refuses an incoming call.
    Rx itself sends no ABORT for its own failures (timeout, protocol
    violation, caps) in this version `[OWN]`, because the codes for them
    are MISSING (section 13, Q5): the peer then ends the call at its own
    timeout. An ABORT is sent at most once per call, and once more per
    received packet of that call afterwards, within the unverified
    budget on an incoming connection (5.10, point 7).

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
      Seven captured null-class ACKs carry nonzero bytes there
      `[SA17: OBSERVED (12.1 SA17)]`. Any value passes this field on
      receipt `[OWN]`;
    - it never asks for a rekey and never reports `KeyExhausted`;
    - it refuses every CHALLENGE, so no RESPONSE is ever sent on a null
      connection; the CHALLENGE is counted (`challenge_refused`);
    - its level is "none", and every outcome on it reports so.

### 5.9 Unprotected packets: ABORT, BUSY, CHALLENGE, ICMP

This section carries out ADR 0006, decision 1 (Firm) and decision 2,
points 2 and 3 (Working). Each point names the ADR point it keeps.
No ABORT, BUSY, CHALLENGE or RESPONSE appears in the captures
`[SA8: OBSERVED (12.1 SA8)]`. Their wire contexts and handling by peers
remain UNVERIFIED. Q1 and Q22 name the remaining observations.

1. **ABORT with a call number, on an outgoing connection** (D1.1, D1.5,
   D1.6, D1.9). It is considered only if it matches the call lookup
   (5.6, point 7): the connection tuple, the channel, and the channel's
   current call number of a live call. Then:
   - on an eligible connection, that call ends with `Aborted`, carrying
     the code and `sent_any`; no other call, and no other connection,
     changes; Rx hands the user an `AbortReceived` event with the
     connection, the call, the code and `eligible = true`, which the user
     applies under D1.5 and D1.6;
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
   identity, and the connection serves the next call. A call on it that
   later times out is retried on a fresh connection (5.7, point 13).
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
     generation, and the driver sends it only if it still is immediately
     before the send (5.12, point 4). Since the user raises the permit
     generation whenever the credential generation or a fence that
     applies to the connection changes, a RESPONSE overtaken by a fence
     or a credential change is discarded, never sent (N7, points 2 and 5;
     ADR 0006 D1.3: Firm).
   The RESPONSE goes to that connection's peer endpoint, from its
   receiving local endpoint, on its own wire identity and class (D1.3).
   A repeated CHALLENGE is answered again under the same limits, so a
   lost RESPONSE or a restarted peer recovers (specification item 6).
4. **Anything that does not match** (D1.4; specification item 7) is
   dropped without a reply, with no allocation, and counted:
   - per source address, in a table of `rx.drop_table_entries` entries
     fixed at start; once the table is full, a source not in it is
     counted in one aggregate counter;
   - the table is never cleared by traffic. At each report (5.11) whose
     `DropCounts` is queued, an entry with a non-zero count in the
     interval is zeroed and kept for its source; a report the queue
     cannot take zeroes nothing, and its counts go out with the next one
     that is queued; only an entry whose counts stayed zero for the whole
     interval is freed for a new source. So a flood that names many
     sources cannot evict a source that is still sending, and a table
     filled once is not full forever: a source that stops sending frees
     its entry after one quiet interval. A source first seen while the
     table is full is counted in the aggregate until an entry frees;
   - each table entry also holds a per-source rate: unmatched packets
     from that source beyond `rx.unmatched_rate` in a second are counted
     as `over_rate`, and the source is marked as flooding in the next
     report; the packets are dropped either way, with the same work;
   - no log line is written per packet; Rx hands the user the counts at
     most once per `rx.drop_report_interval`, as one `DropCounts` event;
   - the driver reads at most `rx.read_batch` datagrams before it runs
     the machine's timers and sends (5.12, point 3), so unmatched traffic
     cannot stop live calls' retransmissions, ACKs and timeouts. The
     work per unmatched packet is the checks of 5.4, which are bounded.
   RESPONSE received by IronAFS as initiator, CHALLENGE received as
   acceptor, and RESPONSE received as acceptor with no CHALLENGE pending
   (always, in this version) are dropped here `[X1 "Packet Types":
   UNVERIFIED]`.
5. **ABORT or BUSY on a connection whose call does not match** (a stale
   or future call number, or a channel with no live call) is point 4's.
6. **ABORT with a call number on an incoming connection** (D1.8; D2.3).
   The lookup is the call lookup, exact. A matching one is counted and
   stops only IronAFS's reply to that call and its retransmissions:
   - if the request was complete, it was already given to the service,
     whose effects stand; the ABORT never suppresses, delays or undoes
     them. The call then ends: its reply, whether queued, in flight or
     not yet submitted, is never sent or sent again, its queued sends are
     dropped (5.12, point 4), and its charge is released `[OWN]`, so the
     call holds no state without a timer;
   - if the request was incomplete, the call is kept until
     `rx.in.request_deadline` and given to the service if it completes;
   - the event `AbortReceived` is handed with `eligible = false`; it
     never raises callback trust.
   A call-0 ABORT on an incoming connection is counted and changes
   nothing else `[OWN]`, by the same reading of D1.8.
7. **BUSY on an outgoing call** (D1.7; specification item 3). It is
   considered only if it matches the call lookup, and accepted only while
   no DATA or ACK of that call has been accepted from the peer. The
   events that close that window are: an ACK of the call that passes
   5.7, point 6; a reply DATA packet of the call that passes 5.7, point
   8; an ACKALL of the call. Once closed, a BUSY is point 4's. An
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
   exactly one `IcmpHint` `[OWN]`. It never ends a call,
   never closes or rebinds the socket, never changes the local endpoint
   generation, and never changes the network generation, a fence or a
   trust state. The driver keeps reading after it. Path MTU signals are
   not used: packet sizes are fixed by 5.5, point 8 `[OWN]`. How each
   operating system reports these errors is section 13, Q6.
10. **Order of checks** for these types (specification item 1): 5.4,
    points 1 to 7, then the type's discriminator (point 3's call number
    for CHALLENGE; call number 0 or not for ABORT), then the connection
    lookup, then the call lookup where the type needs it, then its
    length check (5.4, points 13 and 14), then its handler. A packet that
    fails a check is counted under the first check it fails.

### 5.10 The server role: admission, caps, overload and pause

The callback service is an Rx service that accepts calls from any address
that can reach the client's port (C30, point 1; C31). This section is
what Rx does for any service it accepts calls for; it knows nothing of
callbacks (C4, point 4).

1. **Registration.** A service is registered with its service id, the
   security indices it accepts, its request cap (at most
   `rx.in.request_ceiling`) and its reply cap (at most
   `rx.in.reply_ceiling`); a registration over either ceiling is
   refused. The callback service
   accepts only index 0 before rxgk (C31) `[ADR 0004 C31: Working]`. A
   new incoming call for a service id not registered, or with an index
   the service does not accept, is dropped (`no_service`,
   `bad_security_index`) and nothing is sent `[OWN]`.
2. **Charges.** Each incoming connection is charged `rx.in.conn_charge`;
   each incoming call `rx.in.call_charge` plus the payload bytes it
   holds: its request, in order or held in the window, until the call
   ends, and its reply from submission until the reply is acknowledged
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
3. **Admission.** Eligible sequence-1 DATA opens a connection and call,
   or a call on an existing incoming connection, only after the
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
   the kernel may drop any server's datagrams, but none before that
   server's suspect epoch has moved (point 6; section 8). While held,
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
   A pause is an overload from an unknown source for every server whose
   traffic arrives on that socket, because the kernel may then drop a
   packet from any of them. The pause generation is part of the suspect
   epoch of each such server, under the callback service's
   specification, so raising it advances all those epochs at once,
   before any datagram can be dropped by the kernel. No user action is
   awaited for that: the fence holds before the first unread interval,
   however late the user handles any event.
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
     it on that connection, counting each credited datagram's full
     wire length including the header. Credit DATA only when it enters
     receive state or is classified as valid BUSY, duplicate or
     exceeds-window feedback. Apply the credit before checking the
     reply budget for that feedback. A skipped response retains its
     classification and credit. Every other DATA outcome earns no
     credit, including payload and class refusals, rekey,
     `bad_sequence`, `early_reply`, `after_last` and cap-only overload.
     A held datagram earns no credit on confirmation. Reply DATA and
     PINGs that do not fit wait, at most until the call's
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
     of reason ping response on that connection whose serial field is
     the serial of one of those PINGs verifies the peer, and the budget
     no longer applies; the caps of points 2 to 6 still do. This
     comparison uses the ACK body echo (SA25). Header serial order and
     null-class bytes 24–25 are immaterial (5.4, point 10 and 5.8,
     point 10). The captured ACK pings used the full ACK form
     `[SA23, SA24, SA25: OBSERVED (12.1 SA23, SA24, SA25)]`. Peer
     acceptance of the 46-byte form remains UNVERIFIED (Q7).
   - The residual: IronAFS allocates serials from 1, so an off-path
     sender that forged the connection can guess the PING's serial
     and verify itself.
     It then gains at most the replies of the calls it is charged for,
     inside its per-peer and total caps (section 8; section 13, Q7).
8. **Incoming call lookup** (ADR 0006, item 9) is the exact call lookup
   of 5.6, point 7, with the direction "client-initiated set".
9. **Receive deadline.** An incoming request that is not complete
   `rx.in.request_deadline` after its first packet was admitted is
   dropped with its charge released, and counted (`request_expired`); no
   ABORT is sent (5.7, point 15).
10. **Retirement.** An incoming connection with no live call for
    `rx.in.conn_idle` is retired, every queued send on it is dropped, and
    its charge released. A packet for it then matches nothing.

### 5.11 Counters and events

Rx hands these to its user, which emits them through the event catalogue
(ADR 0004, O1) and shows them in diagnostics (O12). Rx writes no log
itself. Catalogue ids are assigned in the catalogue, not here `[OWN]`.
No event carries a byte of a payload, a code from a packet other than an
ABORT's, or any key material.

| Event | Carries | When |
|---|---|---|
| `DropCounts` | per-source counts by reason, and the aggregate | at a fixed interval, if any count is non-zero |
| `AbortReceived` | connection, call, first code, last code, `eligible`, `sent_any`, repeat count | a matching call-level ABORT (5.9, points 1 and 6) |
| `AbortHint` | connection, first code, last code, `eligible`, repeat count | a matching call-0 ABORT on an outgoing connection (5.9, point 2) |
| `BusyDeferred` | connection, latest call, its total deferral, repeat count | an accepted BUSY (5.9, point 7) |
| `ChallengeReceived` | connection | a CHALLENGE that passed 5.9, point 3's checks up to and including the class's RESPONSE; never on a null-class connection, whose class refuses every CHALLENGE |
| `RekeyRequested` | connection, repeat count | 5.8, point 6 |
| `IcmpHint` | family, peer address or "unattributed", counts by kind since the entry's last queued event | 5.9, point 9, at most once per `rx.icmp_hint_interval` per entry |
| `EventsDropped` | per kind, the events not queued because the queue was full, and the `DropCounts` and `IcmpHint` events deferred | 5.11, "The event queue" |
| `Overload` | event id, source or "unknown", count of overloads under it | 5.10, point 4 |
| `Pause`, `Resume` | address family, the latest local endpoint generation, the latest of the two, the number of each since the user last took the slot | 5.10, point 6 |
| `IdentityExhausted` | the reason: redraws or bound; repeat count | 5.6, point 1 |
| `Diagnostic` | connection, `service_mismatch` or `security_index_mismatch`, repeat count | 5.4, point 8, counted, at most once per connection per interval |

A repeat count is the number of events merged into the first, 0 when
none was.

Every drop reason named in 5.4, 5.5, 5.7, 5.9 and 5.10 is a counter, per
source where a source is known. Neither null-class bytes 24–25 nor
header serial order is a drop reason (5.4, point 10 and 5.8, point 10).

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
   it is counted under its kind in the `EventsDropped` slot. A
   `DropCounts` or `IcmpHint` is not lost that way: its counts stay in
   their table and go out with the next one that is queued (5.9, points
   4 and 9), and `EventsDropped` counts the deferral. An `AbortReceived`
   on an incoming connection is ordinary: it changes nothing but
   counters (5.9, point 6). Rx never waits on the user and never
   allocates past the bound for an event.
4. **Failing closed.** An event not queued never makes Rx send anything.
   A `ChallengeReceived` not queued means no RESPONSE is sent for that
   CHALLENGE (5.9, point 3); the peer challenges again.

| Kind | Key | Merge |
|---|---|---|
| `DropCounts` | none | counts added per source; a source not in the queued event goes to its aggregate |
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
   receiving local endpoint, the peer endpoint and the monotonic time of
   the read.
3. **Loop.** The `rx` thread repeats: read at most `rx.read_batch`
   datagrams that are ready, without waiting past the machine's next
   timer; hand each to the machine; run the machine's timers; perform
   the machine's actions. It takes no cache lock (C30, point 2).
4. **Sends and the permit generation** (N7, point 5). Every send action
   names its connection, its call where the packet belongs to one, and
   that connection's permit generation when the machine built it. The
   user raises a connection's permit generation, as an atomic value the
   driver can read, when it fences or closes the
   connection, and whenever the credential generation or a fence that
   N7's predicate applies to the connection changes (N7, points 2 and 5;
   ADR 0006 D1.3: Firm). Immediately before each send system call, the
   driver compares the action's generation with the current one and
   discards the datagram if they differ. When the user fences a
   connection, the machine also drops every queued send on it. So no
   packet leaves on a connection after the user withdrew its permission,
   including a RESPONSE (5.9, point 3) and a retransmission.
   **A call's queued sends end with it** `[OWN]`. The machine's actions
   wait in its queue until the driver performs them at the end of a loop
   (point 3), so a send built earlier in a batch could otherwise leave
   after a later datagram of the same batch ended its call. When a call
   ends, by any outcome or by an incoming ABORT (5.9, point 6), the
   machine removes every queued DATA packet and PING of that call, first
   sends and retransmissions alike, before it returns; and it never
   builds one for a call that has ended. Only the final ACK of 5.7,
   point 9, and an ABORT of 5.7, point 15, are built for a call as it
   ends or after. So no request DATA of a call leaves after the call
   ended with `Aborted` or `Timeout` (ADR 0006 D1.5: Firm), and no reply
   DATA after a matching incoming ABORT (ADR 0006 D1.8: Firm).
5. **The pause generation** of each socket is a 64-bit counter in the
   driver, readable by any thread with no lock, written only by the `rx`
   thread. A raise is a sequentially consistent store, made before the
   thread's next read decision. It starts at 0 and only rises; an odd
   value means "paused". The callback service's serve path reads it on
   every serve (its specification).
6. **Time and randomness** reach the machine only as inputs: a monotonic
   instant with each call into it, and an `Rng` for identity draws and
   keepalive call numbers (C3, point 1; coding standards rule 7). The
   machine reports its next timer as an instant.
7. **Local endpoint generation.** When the driver binds a family's socket
   again, it raises that family's local endpoint generation and tells the
   machine; every connection on the old generation stops matching
   packets (5.6, point 6), so their calls run to their deadlines.

## 6. Arithmetic

Every value read from a packet is untrusted (coding standards rule 2).

1. **Sequence offsets.** Sequences wrap after 2³² − 1 `[X1 "Rx
   Connections": UNVERIFIED]`, so every comparison of two sequences is an
   offset: `b.wrapping_sub(a)` as an unsigned 32-bit value, compared with
   a window size of at most 255. Wrapping subtraction is the format's
   definition here, not an overflow (rule 2's exception for values the
   format defines as wrapping).
2. **ACK ranges.** First packet + i for i < 256 is a wrapping addition
   for the same reason; it is compared only as an offset from the call's
   first unacknowledged sequence.
3. **Lengths.** 18 + N and 21 + N + 4k use checked addition on `usize`
   and are compared with the payload's length before any read.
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

## 7. Errors and failure

1. **Ordinary receive validation drops** update only their bounded
   drop count (5.11). Allocation limits are in 5.4, point 16 and 5.8,
   point 5. Explicit feedback, rekey and overload outcomes follow
   5.7, 5.8 and 5.10 respectively.
2. **Call outcomes**, a closed set `[OWN]`; tests assert the exact kind
   (coding standards rule 15):

   | Outcome | When | Carries |
   |---|---|---|
   | `Completed` | 5.7, point 5 | reply bytes, class and level, receiving local endpoint |
   | `Aborted` | 5.9, point 1, eligible connection | code, `sent_any` |
   | `Timeout` | 5.7, point 12 | `sent_any` |
   | `DeadlineExceeded` | the call's deadline passed | `sent_any` |
   | `KeyExhausted` | 5.8, point 7 | `sent_any` |
   | `Fenced` | the user fenced or closed the connection | `sent_any` |
   | `Cancelled` | the user cancelled the call | `sent_any` |
   | `ReplyTooLarge` | 5.7, point 5 | `sent_any` |
   | `ProtocolViolation` | the machine's own encoder refused a packet (5.5, point 9) | `sent_any` |
   | `IdentityExhausted` | 5.6, point 1 (an open, not a call) | the reason |
   | `StartRefused` | a keepalive start on a connection with no unused channel (5.6, point 3); nothing was sent | none |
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

| Threat | What stops it |
|---|---|
| Ending calls with forged ABORTs from off the path | the full call lookup (5.9, point 1; 5.6, points 6 and 7); 61 random bits of wire identity per connection (5.6, point 1); only eligible connections end a call (5.9, point 1) |
| Ending calls from on the path | not stopped: a denial of service bounded by ADR 0006 D1.5 and D1.6, the residual O23 records; a mutation's outcome becomes unknown, never lost or repeated, because Rx never retries (5.7, point 13) |
| Killing a connection with a call-0 ABORT | a hint only (5.9, point 2) |
| Stalling a call with BUSY | only before acceptance, capped deferral inside the deadline (5.9, point 7) |
| Drawing RESPONSEs to a victim, or a RESPONSE after a fence | only to the connection's own peer, after an identity match, rate limited, and checked against the permit generation at send time (5.9, point 3; 5.12, point 4) |
| Using the client as a reflector or amplifier | no reply to unmatched packets that open nothing (5.4, point 7; 5.9, point 4); at most twice the bytes received to an unverified peer (5.10, point 7); early silent drop for types 8 to 13 (5.4, point 4) |
| Exhausting memory with new connections or calls | per-peer and total byte caps, a per-peer connection limit, all checked before state is made (5.10, points 2 and 3); the identity bound (5.6, point 1) |
| Exhausting memory with large requests or replies | the per-call request and reply caps and the receive window (5.2; 5.7, points 5 and 8); on incoming calls, the service's caps under `rx.in.request_ceiling` and `rx.in.reply_ceiling`, every request and reply byte charged to the peer and the total (5.10, points 1 and 2), and a refused reply when its charge does not fit (5.7, point 14) |
| Holding reply state by withholding ACKs | `rx.in.reply_deadline` ends the call, drops its queued sends and releases its charge (5.7, point 14; 5.12, point 4) |
| Filling the held allowance from one source | not stopped: held datagrams are charged to the held allowance and the total, not to their peer (5.10, point 5), so one source can cause a pause. The cost is the pause's fence for every server on the socket, which the callback service sees and revalidates. While paused the kernel may drop any server's datagrams, undetected by Rx (the row below), but none before that server's suspect epoch has moved, because the pause generation rises before reading stops (5.10, point 6) |
| Flooding the user with events | a queue bounded by `rx.event_queue_bytes` plus fixed reserved slots; call-level events keyed by connection, not call; events past the bound counted, never queued (5.11, "The event queue"); ICMP and socket errors at most one event per entry per `rx.icmp_hint_interval` (5.9, point 9) |
| Hiding dropped breaks from the callback service | the overload event and hold until confirmation (5.10, points 4 and 5); the pause generation, raised before reading stops (5.10, point 6) |
| Breaks lost in the kernel during a flood, without a pause | not detected by Rx in this version: the operating system's own drop counters are not read (section 13, Q6). C32 bounds the effect: trust lapses when keepalive replies stop arriving |
| Starving live calls with unmatched traffic | bounded work per packet, no allocation, bounded reads per loop (5.9, point 4; 5.12, point 3) |
| Evicting drop records with many sources | a fixed table that traffic never clears, and an aggregate counter (5.9, point 4) |
| Hash-flooding the lookups | ordered maps or hashes keyed from `Rng` (5.6, point 6) |
| A forged ICMP error ending calls or forcing a rebind | ICMP and socket errors are hints only (5.9, point 9) |
| Crashing the daemon | no panic, checked arithmetic (sections 6 and 7); fuzz targets (10.4) |
| Using unauthenticated data where a credential applies | every outcome reports its class and level (5.8, point 1); C19 is enforced by the user |
| A self-verified spoofed callback peer | the residual of 5.10, point 7: bounded by the caps; section 13, Q7 |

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
| C31, rate-limit row, and point 2: epoch moves before work is dropped | 5.10, points 4 to 6 | A12, A13, A14 |
| DATA validation precedes admission, liveness and receive credit | 5.4, points 15 and 16; 5.7, points 12 and 14; 5.8, points 5 and 6; 5.10, points 3, 4 and 7 | R11, R14, A28 |
| C32, point 5: checked at serve time | 5.10, point 6, and 5.12, point 5: a generation the serve path reads | A14 |
| C39, point 3: queues bounded in bytes | 5.2; 5.10, point 2; 5.11, "The event queue"; 5.7, point 14 (`rx.in.reply_deadline`) | A11; A16; A22; A23; A26 |
| N5, point 2: aborts are hints | 5.9, points 1 and 2 | A2, A6 |
| N6, point 3; N45, points 1 to 4: key exhaustion is its own outcome; no transparent resend | 5.8, points 6 and 7; 5.7, point 13 | A19, A20 |
| N7, point 5: no packet leaves on a connection not permitted | 5.12, point 4 (the permit generation, raised on a fence, a close and a credential change); 5.9, point 3 | A8, A21 |
| ADR 0006 D1.1 and D1.5: call-level ABORT matches fully, ends one call, no transport resend | 5.9, point 1; 5.12, point 4 (a call's queued sends end with it) | A1, A2, A3, A4 |
| ADR 0006 D1.2: call-0 ABORT is a hint | 5.9, point 2 | A6 |
| ADR 0006 D1.3: CHALLENGE rules | 5.9, point 3 | A8 |
| ADR 0006 D1.4: unmatched dropped, bounded, counted | 5.4; 5.9, point 4 | A1, A10; fuzz target `ironafs-rx_machine` |
| ADR 0006 D1.6 and D1.9: trust lowered only on eligible connections | 5.9, points 1 and 2 (`eligible` flag); 5.11, "The event queue", point 1 (outgoing ABORT events in reserved slots, never lost) | A3; A26 |
| ADR 0006 D1.7: BUSY | 5.9, point 7 | A7 |
| ADR 0006 D1.8, D2.3: incoming ABORT and BUSY | 5.9, points 6 and 8; 5.12, point 4 | A15 |
| ADR 0006 D2.1: identity, reservation, bound, redraws | 5.6, points 1 and 2 | A9 |
| ADR 0006 D2.2: ICMP and socket errors are hints | 5.9, point 9 | A16 |
| ADR 0006 D2.4: keepalive identity | 5.6, point 3 | A18 |
| ADR 0006 D2.5: ABORT as "an error" | the `eligible` flag on every ABORT event (5.9, points 1 and 2); the hold is the user's | A3 (Rx's part) |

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

In `crates/ironafs-rx/tests/it/golden.rs`. Each expected byte string is
derived by hand from 5.1 and 5.5, with the derivation as a comment beside
the vector. Each is checked both ways: the machine's encoder produces
exactly the bytes, and the decoder reads exactly the fields. Bytes are
hexadecimal, grouped by four. The common header fields: epoch word
`2b1c9d07` (epoch 0x2b1c9d07, ignore-source clear); connection id
0x03ce9710 on channel 2, so the connection word is
`(0x03ce9710 << 2) | 2` = `0f3a5c42`; service id 0x1234.

| Id | Packet | Expected bytes | Proves |
|---|---|---|---|
| G1 | DATA, initiator, call 1, sequence 1, serial 1, flags client-initiated and last-packet (0x05), index 0, payload `00000007` | `2b1c9d07 0f3a5c42 00000001 00000001 00000001 01050000 00001234 00000007` | the header layout, the direction flag, the null class's unchanged payload and zero security-specific field |
| G2 | ABORT, acceptor, call 5, sequence 0, serial 9, flags 0, code 1061 | `2b1c9d07 0f3a5c42 00000005 00000000 00000009 04000000 00001234 00000425` | the type, the cleared direction, the 4-byte code |
| G3 | BUSY, acceptor, call 6, serial 10 | `2b1c9d07 0f3a5c42 00000006 00000000 0000000a 03000000 00001234` | no payload |
| G4 | ACK from IronAFS as initiator, call 1, serial 2, flags client-initiated and slow-start-ok (0x21); first packet 2, previous packet 3, serial field 7, reason requested, N = 2, SACK `01 01`, reserved 0, trailers 1444, 1444, 32, 1 | header `2b1c9d07 0f3a5c42 00000001 00000000 00000002 02210000 00001234`, then payload `00000000 00000002 00000003 00000007 01020101 000000` + `000005a4 000005a4 00000020 00000001` | the plain ACK, its unaligned trailers at offset 21 + N, and IronAFS's advertised values (5.5, point 4) |
| G5 | Decoding an extended ACK from the acceptor: flags extended-SACK (0x08), first packet 10, previous packet 309, N = 255, then 255 SACK octets, a 256th octet in the first reserved place, trailer count 4, extra-SACK count 0, trailers 1200, 1200, 64, 1 | the payload is 18 + 255 + 3 + 16 = 292 bytes; the trailers start at payload offset 276 | trailers found at 21 + N in the extended format (5.4, point 12); the 256th octet, the trailer count and the extra tables never read |
| G6 | Decoding an ACK with N = 2 and only the first two trailers | the payload is 18 + 2 + 3 + 8 = 31 bytes | absent trailers take their defaults (5.1, point 6); a cut-short field is absent |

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
  none and no reserved octets) and nothing after them. Any other accepted
  datagram (an extended ACK, absent trailers, ignored fields 5.4 reads
  but does not use) re-encodes to that form, and decoding the result
  gives the same fields the first decode used.

### 10.3 Reject corpus

In `crates/ironafs-rx/tests/it/reject.rs`. Each input is dropped with the
named counter and no other change:

| Id | Input | Counter | Breaks |
|---|---|---|---|
| R1 | 27 bytes | `too_short` | 5.4, point 1 |
| R2 | 1445 bytes | `too_long` | 5.4, point 1 |
| R3 | type 0, type 14, type 255 | `unknown_type` | 5.4, point 4 |
| R4 | types 8 to 13, including a 29-byte type-`0x0d` datagram with flags `04`, zero call and connection words and one zero body byte | `unused_type` | 5.4, point 4 |
| R5 | DATA, ACK, BUSY, ACKALL with call number 0; CHALLENGE and RESPONSE with call number 1 | `bad_context` | 5.4, point 5 |
| R6 | DATA with the jumbo flag | `jumbo` | 5.4, point 6 |
| R7 | an IPv4-mapped source on the IPv6 socket; source port 0 | `mapped_source`, `bad_source` | 5.4, point 3 |
| R8 | a valid ACK for a live call, cut to 17 bytes of payload; with N = 10 and 27 bytes of payload | `ack_short` | 5.4, point 12 |
| R9 | ABORT payload of 0, 3, 5 and 8 bytes on a live call | `abort_length` | 5.4, point 13 |
| R10 | BUSY and ACKALL with 1 byte of payload | `busy_length`, `ackall_length` | 5.4, point 14 |
| R11 | DATA with sequence 0 on a live call, including an empty non-final payload | `bad_sequence` | 5.4, point 15; 5.7, point 8 |
| R12 | an ACK acknowledging a sequence never sent | `ack_invalid` | 5.7, point 6 |
| R13 | an incoming sequence-1 DATA with call number 2³¹, and with 0 | `stale_call`, `bad_context` | 5.4, points 5 and 15 |
| R14 | empty DATA without the last-packet flag on a live call, on a fresh incoming connection start and on a new call start on a matched incoming connection | `empty_data` | 5.4, point 15 |
| R15 | a DATA on a live call whose fixture class's open returns 1417 bytes | `data_too_long` | 5.4, point 15 |

### 10.4 Fuzz targets

In `fuzz/fuzz_targets/`, named under coding standards rule 20; where
`fuzz/` sits rests on ADR 0004's assumption A12.

1. `ironafs-rx_packet`: arbitrary bytes as a datagram to the decoder.
   Asserts: no panic or overflow; a datagram is either dropped with
   exactly one counter or yields fields that the encoder turns back into
   the same bytes, as P3 allows; the same input always gives the same
   result.
2. `ironafs-rx_machine`: a machine with live outgoing and incoming
   calls, fed arbitrary datagrams interleaved with mutated copies of the
   genuine packets of the run, and arbitrary time steps (ADR 0006,
   test 12). Asserts: no panic; memory charged stays within
   `rx.in.total_bytes` plus the outgoing calls' bounded buffers; a call
   ends by `Aborted` only on a packet that matches its full call lookup
   on an eligible connection; a mutated copy whose identity field matches
   no live call or connection leaves every outcome equal to the run
   without it, except counters; nothing is sent in reply to a packet that
   matches no connection and opens none (5.10, point 3); no DATA or PING
   of a call leaves after the call ended (5.12, point 4).

### 10.5 Acceptance cases

In `crates/ironafs-rx/tests/it/` (one module per subject) and, where
the case involves the callback service, in that service's tests. Each
case: start state, events in order, result. "Matching" means the full
lookup of the section cited. ADR 0006's tests 1 to 13 are carried by the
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
  matching ABORT on one call: other calls on the connection continue,
  `AbortReceived` carries `eligible = true`. On a fixture connection
  given a predictable identity (not drawn by 5.6, point 1): a matching
  call-level or call-0 ABORT changes only counters, the call runs on,
  and the events carry `eligible = false`.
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
  a live call whose valid reply arrives after it completes at once; a
  call with no reply ends at its original deadline, not earlier; the
  next call is served on the same connection. A non-matching one is dropped and
  counted. On a channel of any value, the matching one is accepted.
- **A7 BUSY** (test 7). Before acceptance it defers the retransmission;
  after an ACK of the call it is dropped, and separately after a reply
  DATA of the call, and after an ACKALL of the call (each event that
  closes the window, 5.9, point 7); a BUSY stream stops deferring at
  `rx.busy_defer_max`, the call keeps retransmitting and never fails
  before its deadline. With a 60 s deadline the deferral stops at
  7.75 s (0.25 + 0.5 + 1 + 2 + 4; the next 4 s would pass 10 s); with a
  12 s deadline it stops at 3.75 s, since the next 4 s would pass half
  the call's time, 6 s.
- **A8 CHALLENGE** (test 8). A matching CHALLENGE on a fixture class
  draws one RESPONSE; a repeated one is answered within the rate limit;
  a peer restart recovers the handshake; a fence, and separately a
  credential change, between `ChallengeReceived` and the send, each
  raising the permit generation (5.12, point 4), means no RESPONSE
  leaves, checked at the driver seam: once with the change before the
  user's answer, once between the answer and the send; no identity
  match, or a right epoch and connection id with a wrong peer address,
  port, local endpoint or direction: no RESPONSE; call number 1: no
  RESPONSE. On the null class: no RESPONSE ever, `challenge_refused`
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
- **A16 ICMP and socket errors** (test 13). Attributed and unattributed
  errors on both families alongside traffic: a call whose reply arrives
  completes; a new call is served; a call with no reply ends at its
  original deadline; the socket stays open and the local endpoint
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
  new class object, unsent requests go out under it.
- **A21 Permit generation.** Queued sends, retransmissions and an
  approved RESPONSE on a connection are discarded at the driver seam once
  the user raises the connection's permit generation; none reaches the
  socket.
- **A22 Charges fit.** The test asserts that the incoming connection and
  call records' sizes are within `rx.in.conn_charge` and
  `rx.in.call_charge` on each target CI builds.
- **A23 Unverified peer.** An incoming call whose reply is larger than
  twice the request: the machine sends a PING, at most
  `rx.verify_pings_max` times; no reply DATA beyond the budget leaves;
  after a matching PING-RESPONSE with the PING's serial in its ACK
  body, the reply is sent. An ACK that has the right value only
  in its header serial does not verify the peer. The fixture reply
  still exceeds the budget after that ACK is received. Repeat with
  nonzero bytes 24–25 on the matching null-class response (SA17,
  SA25). Each PING is 46 bytes, with no trailers (5.5, point 4).
  One is sent after a single 28-byte request. With no PING-RESPONSE,
  the reply never leaves and the call fails at `rx.in.reply_deadline` (`reply_expired`), its
  charge released. Total bytes sent before verification never exceed
  twice those received. A verified peer that never acknowledges the
  reply: retransmissions stop and the call fails at
  `rx.in.reply_deadline`, its charge released.
- **A24 Retransmission and flow control.** A lossy simulated link: lost
  packets are retransmitted with new serials and the same sequence;
  packets in flight never exceed the windows; an ACK with a first
  packet that goes backwards is ignored; the timeout doubles on
  consecutive losses up to `rx.rto_max`. On a live call, send two
  ACKs with valid body fields and header serials 29 then 28 (SA7).
  Both run the normal ACK checks and are processed. A valid second
  ACK that advances first packet releases the newly covered data.
- **A25 Idle timeout and keepalive.** With a silent peer, PINGs go out
  every T ÷ 6 and the call fails `Timeout` at T; with a peer that answers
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
  each, a matching call-0 ABORT and a matching call-level ABORT on an
  outgoing connection are still queued as `AbortHint` and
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

### 10.6 Gaps

- Peer behaviour is OBSERVED only for the cases in 12.1. The remaining
  capture work and reduced fixtures are in Q1.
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
  datagram above 1444 bytes, a jumbogram, an IPv4-mapped source, or a
  CHALLENGE or call-0 ABORT with a call number or channel this
  specification does not expect;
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
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md): constraint 4; C3, C4, C5, C6, C19, C20, C24, C28, C30, C31, C32, C34, C37, C39, C46 ([part 1](../adr/0004-architecture-1-core.md)); O1, O12, O15, O23, O47 ([part 3](../adr/0004-architecture-3-operations.md)); N5, N6, N7, N31, N45 ([part 4](../adr/0004-architecture-4-negotiation.md)); A12, A14 | 1, 2, 5, 8, 9, 11 |
| D2 | DECISION | [ADR 0006](../adr/0006-rx-unprotected-packets.md), accepted 2026-11-21: decisions 1 and 2, "Specification items for the Rx specification" and its tests 1 to 14 | 1, 3, 5.6, 5.9, 5.10, 8, 9, 10, 11 |
| D3 | DECISION | [ADR 0001](../adr/0001-licence-and-dont-copy.md), "Don't copy" and "Test tools and test data" | 10, 12 |
| D4 | DECISION | [Coding standards](../coding-standards.md), rules 1 to 3, 7, 8, 15 and 20 | 5.2, 5.4, 6, 7, 10 |
| D5 | DECISION | [xdr.md](xdr.md): the codec the RPC layer runs over Rx's delivered bytes | 2 |
| SA1–SA28 | OBSERVED | Stage A black-box campaign, 2026-12-08. Venue, run and record locators in 12.1. | 3, 5, 9, 10, 13 |
| O | OWN | Every point tagged `[OWN]`, with its reason in place | 5, 6, 7 |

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
   and 003 C77–79 / S87–89, bytes 0–3 and type byte 20. The choice of
   the lower bits and the effect of bit 31 remain open (Q4 and Q17).
3. **SA3. Connection word.** Bytes 4–7 distinguish the two initiators
   talking on the same peer pair in 001 C41–43,50–51 / S44–46,56–57
   and C44–49 / S50–55. Two client-initiated words to one peer
   interleave at 001 C41,52,72 / S44,58,78. The low two bits are 00
   on the DATA/ACK calls in 001 C1–82 / S1–88, 002 C5–1327 / S3–1325
   and 003 C77–79 / S87–89. The endpoint pair and both words in
   001 C80–82 / S86–88 recur in 002 C5–9 / S3–7, with call 4 followed
   by call 5 across the gap. See bytes 0–11. Connection lifetime and
   the division of the word into id and channel remain open (Q17).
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
   at 003 C78 / S88. The gap leaves the cause open. See bytes 0–21,
   especially 16–19. Allocation order, retransmission and wrap
   remain open (Q17 and Q18).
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
    002, sequences 1, 2 and 3 set bit 1 and draw code-1 ACKs echoing
    their serial. There are 15 pairs. The delay between packets is
    85–139 µs on C (C407→409 and C14→16) and 111–153 µs on S
    (S405→407 and S89→91). Examples are C11,13,14 → C12,15,16 /
    S9,11,12 → S10,13,14. See DATA bytes 12–21 and ACK bytes
    40–44. The code-6 ACK ping also sets bit 1 (SA25).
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
    C51→52 / S50→51, bytes 32–39. Negative entries, higher SACK
    bits and release of sequences below the run remain open
    (Q13 and Q14).
21. **SA21. ACK echo.** Bytes 40–43 echo the DATA serial in all 15
    code-1 and 340 code-9 ACKs in 002. The one code-7 ACK echoes
    the code-6 ACK's serial. All 168 code-8 ACKs and the code-6
    ACK carry zero in the body echo. Examples are 002 C11→12,
    C18→21, C6→7 and C8→9 / S9→10, S16→19, S4→5 and S6→7,
    header bytes 16–21 and ACK bytes 40–44. The echoed DATA
    sequence equals the word at 36 in those DATA cases. The
    code-7 ACK carries zero at 36 before any reply DATA.
22. **SA22. ACK codes.** At byte 44 in 002, the client sends code 1
    15 times, 7 once, 8 168 times and 9 340 times. The single
    fileserver ACK uses 6. See 002 C6–1327 / S4–1325, type `02`.
    Code 1 answers flagged DATA (SA10), and 7 answers 6 (SA25).
    Code 8 has zero echo and code 9 echoes DATA in the read
    (SA21). The triggers for codes 8 and 9 and the roles of codes
    2–5 remain open (Q13 and Q15).
23. **SA23. ACK count and padding.** Byte 45 gives N. N bytes
    start at 46 and the next three bytes are zero. All 525 ACKs
    on each side in 002 have UDP payload length 65 + N. N ranges
    from 0 to 23 in the sample. The same layout appears in 001
    C3–82 / S3–88 (type `02`) and 003 C79 / S89. See 002
    C7,12,22,181 / S5,10,20,179, bytes 45 onward. Short, partial
    and extended forms remain open (Q14).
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
    series was not seen.
26. **SA26. ACK after final DATA.** Each final reply DATA in 002
    has a following same-call ACK. In calls 5, 7 and 9 the last
    observed ACK is code 8 with first packet one past the final
    sequence and N = 0 (C8→9,400→402,1010→1013 / S6→7,398→400,
    1008→1011). In calls 6, 8 and 10 it is code 9 and includes
    the final sequence as a positive entry (C82→87,708→709,
    1325→1327 / S79→85,706→707,1322→1325). The intervals between
    final DATA and the last ACK range from 82 to 246 µs on C
    and 97 to 264 µs on S. See DATA bytes 12–21 and ACK bytes
    32 onward. A separate delay timer and the sender's completion
    rule remain open (Q15).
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

## 13. Open questions

- **Q1. Capture-backed revision.** Section 12.1 records stage A.
  ADR 0006's test 14 at the test cell, the sender-dependent cases in
  #236 and the keepalive receipt on #81 remain due. Record those
  results, relabel or correct the claims they settle and add reduced,
  synthetic fixtures with provenance under
  `crates/ironafs-rx/tests/fixtures/`. #55 and work on the
  `ironafs-rx` crate wait on this work. Q26 also gates the crate's
  transmit-window and retransmission work.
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
  Bit 31 is set in every captured client-facing DATA/ACK epoch word,
  including on fileserver-initiated calls
  `[SA2: OBSERVED (12.1 SA2)]`. On an incoming connection IronAFS
  stores and sends the initiator's whole word. The exact comparison
  in 5.6, point 6 accepts that word and always checks the endpoint.
  An IronAFS-initiated connection has bit 31 clear. A peer's reply
  that changes only that bit would fail the comparison. The
  unanswered type-`0x0d` probes in the 003 idle interval have bit 31
  clear (SA27). They leave replies to clear-bit call starts open.
  Observe those replies. Vary the bit and the endpoint separately
  in the isolated lab to test the proposed ignore-source meaning.
- **Q5. Rx's own abort codes.** MISSING: X1 names a protocol-error abort
  but gives no code values for it or for Rx's other failures (call dead,
  timeout). The error registry the claim record cites as `[DES-055]`
  says Rx's codes are negative, which is a lead only. Until a registered
  edition or a fixture gives the values, Rx sends no ABORT for its own
  failures (5.7, point 15). Blocks: nothing in M2a; the peer times out.
- **Q6. Operating-system behaviour on UDP sockets** (ADR 0006, item 10):
  how Linux, macOS and Windows report ICMP errors and asynchronous
  errors on a UDP socket (and whether a receive error can stop the
  loop), how the IPv6 socket is made IPv6-only, and whether the kernel's
  receive-buffer drop count can be read (which would let Rx report
  kernel drops during a flood as an overload). MISSING: each system's
  own documentation is the source, under the driver's specification and
  ADR 0005. Blocks: the driver, not the machine.
- **Q7. Strength and shape of the reachability test.** IronAFS starts
  serials at 1, so a forged connection can pass with a guessed echo
  (5.10, point 7). Compare the peer's responses to the 46-byte PING
  and to a full ACK ping like SA25. Vary the initial serial separately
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
- **Q13. ACK fields, entries and codes.** Vary reorder and receive
  capacity separately to explain bytes 28–31 (SA19). Create and fill a
  known sequence hole. Observe the run, positive and negative entries,
  the sender's treatment of sequences below first packet, and each of
  codes 2–5 under its candidate stimulus (SA20 and SA22).
- **Q14. Alternate ACK layouts.** Observe short, partial and extended
  ACKs and the ensuing sends. Compare with SA23 and SA24 to establish
  defaults, extended counts and use of higher SACK bits.
- **Q15. ACK timing and completion.** Capture replies of exactly 1,
  2, 3, 8 and many DATA packets. Pause a live reply before final DATA
  with bit 1 clear to isolate a code-8 timer. Repeat with a known
  final-packet stimulus and observe when the sender treats the call
  as fully acknowledged. Compare codes 8 and 9 and the timing against
  SA10, SA22, SA26 and SA28.
- **Q16. Live-call keepalive and give-up.** Keep a call open and
  silent for multiple intervals. Compare answered and unanswered
  pings through the timeout with the active pairs in SA25. Cut each
  direction alone on an outstanding call and measure give-up on both
  sides over repeated runs.
- **Q17. Allocation and channel reuse.** Capture both sides from
  before several explicit restarts and through idle and reopen. Run
  sequential and overlapping calls to one peer. Compare bytes 0–19
  for the same upper connection bits with different low bits. Try
  known fresh identities and first call numbers including above 1,
  varying epoch zero and connection id zero separately. Compare
  outcomes with SA2–SA7 (Q2, Q4 and #236).
- **Q18. Serial allocation and counter limits.** Capture known
  retransmissions and both senders' counters near wrap. Track call
  numbers and DATA sequence near their limits to distinguish signed
  and unsigned treatment. Compare order and allocation with SA1,
  SA4, SA6 and SA7.
- **Q19. Retransmission and window growth.** Compare two-sided
  captures of a fixed transfer under imposed delay or loss with the
  read in 002. Measure retransmission, backoff and window growth.
- **Q20. Aggregation.** Vary MTU and aggregation independently to
  locate the first jumbogram, the flags it uses and the preceding
  advertisement. Compare with SA13 and SA24.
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
- **Q26. SACK state and trailers after a reordered ACK.** ACKs with
  the same first packet were captured with decreasing upper endpoints
  and serials (SA7 and SA20). Determine how a reordered ACK with the same first
  packet may change SACK state, retransmission and the negative-ACK
  count. Can a later negative entry withdraw a positive entry, and
  what does a retransmission timeout do to the positive entry?
  Under 5.7, point 7, a reordered ACK with the same first packet
  may replace a later trailer value. Check which value the sender
  uses when ACKs with different trailers arrive in both orders.
  Use the simulator's reordering cases and a later campaign with
  deliberate reordering. The crate's transmit-window and
  retransmission work waits on this question. This revision can proceed.

## 14. Review

- [First version review record](../reviews/2026-11-21-m2a-55-rx.md)
- [Stage A review record](../reviews/2026-12-08-55-rx-stage-a.md)
- [DATA validation and admission review record](../reviews/2026-12-10-55-data-admission.md)
