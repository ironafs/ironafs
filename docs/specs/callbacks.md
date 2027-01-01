<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The callback service: procedures and the allowlist

Status: draft (2026-12-25). Raised in issue #66. The first-read rules
use the lab repeat of recording 001 and the reduced stock callback
records from window 002. The wider allowlist and layouts
wait for the test cell (#47) and the capture-backed revision (#51)
(section 13, Q1 and Q2).

Kind: protocol, with behaviour parts (5.6 to 5.8: the callback state,
the order of the service's steps, and assumption A14). Class: S. Any
host that can reach the client's UDP port can call this service without
authentication, its effects decide which cached data every user is
served, and it decides what the client sends back to an unverified
source ([README](README.md), "Review class per kind": a protocol
specification, and a behaviour specification touching callbacks and the
cache).

Sections keep their numbers once the specification is reviewed. Labels
follow [README](README.md), "Labelling claims". Source ids (K1, X1, D1
and so on) are in section 12.

The recorded first-contact shapes and the admission gates are in
5.1.1, point 2. Missing wire layouts still wait for Q1. The wider service
and callback-cache machinery wait for [rx.md](rx.md), Q28.

## 1. What this implements

[ADR 0020](../adr/0020-personal-read-only-mount.md) provides for a personal
mount with a model transport. It uses ADR 0015’s ordinary prerequisites.
The lab exceptions under “The single-threaded mount” are in ADRs 0019,
0021 and 0022.

ADR 0004, overview, constraint 4 (a constraint of the whole ADR):

> **Untrusted input everywhere:** fileserver replies, callbacks, XDR,
> local IPC, configuration, requests from the operating system, and SMB
> messages before authentication. No panics, checked arithmetic and byte
> limits apply to all of it (coding standards rules 1 to 3).

ADR 0004, assumption A14 (an assumption, settled by this specification
and a test-cell test; section 5.8 states what the sources say):

> **A14. Callback continuity.** We assume an AFS-3 fileserver that cannot
> deliver a break stops treating this client as holding that callback,
> and that the client learns of the loss no later than its next call to
> that server, through a reset of its callback state or an error. No
> public source in the claim record states this.

ADR 0004, C6, points 1 and 4 (**Firm**):

> 1. Each protocol component is written from a behaviour specification in
>    `docs/specs/` that names its sources, under ADR 0001. No
>    specification, no code.
>
> 4. A fact about the AFS protocols that this ADR could not tie to a public
>    source is an input to a specification, never something to code from.

ADR 0004, C16, points 1 to 3 (**Firm**):

> 1. **Record first, notify after.** Break counters, staleness and
>    credential generations change in the core before any event is queued.
>    Every later operation sees the change, whether or not a layer has
>    applied it.
> 2. **A reply that fails its fence is never served.** A fetch records the
>    break counters of its object, volume and server when it is sent. If any
>    changed while it was in flight, the reply is discarded and the fetch
>    retried a bounded number of times, then fails with `Stale`. It is never
>    handed to the request that started it.
> 3. **Every delivery rechecks.** A grant is bound to the file, the
>    operation, the binding, the credential generation and the rights
>    generation. The last check is at **submission**: the binding checks the
>    reply's context, generation, grant and node state in the same step that
>    writes it to the kernel or to the SMB connection. […]

ADR 0004, C25, point 3 (**Working**):

> 3. When it is ambiguous (after the volume is seen offline, a server
>    reset, a move, a release, or a restart of the client), data is fetched
>    again. The observing context starts a fresh local epoch for the file or
>    volume, so no old key in that scope can be used, and fetches in flight
>    are fenced.

ADR 0004, C24, points 2, 3, 6 and 7 (**Firm**):

> 2. Anything weaker, including a reply protected only by a user's key and
>    everything the callback service receives before rxgk (C31), may
>    **suspend** callback promises, revoke grants and mark entries suspect.
>    A suspect entry is not delivered until its reader has revalidated it
>    under the reader's own credentials.
> 3. Weak evidence never evicts another context's data or the pool's,
>    never retires their handles (save point 6's purge-failure case) or
>    journal records, and never establishes
>    that two contexts see the same volume incarnation.
>
> 6. **What weak evidence may do across contexts** is this closed list:
>    suspend callback promises, revoke grants, mark entries suspect, and
>    purge operating-system caches (C16, point 4; C17). […]
> 7. **Callback trust is raised only by a reply to the client's own call.**
>    Before rxgk, a server earns callback trust (C32) only from its reply to
>    a call the client made, matched by that call's random identity.
>    Nothing the callback service receives, probe or break, raises it; such
>    input may only lower trust.

ADR 0004, C26, points 2, 3 and 5 (**Working**):

> 2. Callback expiry is counted from when the request was sent, on the boot
>    clock (C37).
> 3. Callbacks never persist across a restart.
>
> 5. The client's host UUID persists.

ADR 0004, C30, point 1 (**Working**):

> 1. The client uses one UDP socket per address family, on port 7001 by
>    convention `[DES-011]`, for outgoing calls and for the callback service.

ADR 0004, C31 (**Working**), the whole decision; section 5.6, point 9,
restates its table against this specification:

> Before rxgk, nothing the callback service receives is authenticated. One
> table governs all of it:
>
> | Received | Effect |
> |---|---|
> | A break naming files, from a known server's address | those files' promises are suspended and their entries marked suspect in every context (C24, point 2); each reader revalidates on its next use. Nothing is evicted |
> | A break naming files, from an address matching no known server | the same, for the named files only |
> | A break or reset naming no files | every promise from the servers that source could be moves to a new suspect epoch; affected entries are suspect until their reader revalidates them |
> | More than the rate limit can process | the suspect epoch of the affected servers (of every server, if the source is unknown) advances **before** work is dropped or acknowledged; drops are counted |
> | A probe | answered per the allowlist (point 4); never raises callback trust (C24, point 7) and is never authority over any data |
>
> 1. A break changes the core's counters before the reply goes back, and
>    never waits on a layer (C16).
> 2. **A break from a known server is never discarded.** Over that server's
>    rate limit, it marks the server's callbacks suspect instead.
> 3. A break's source is matched to a server through the addresses the
>    volume location database lists `[DES-058]` for servers the client holds
>    callbacks from.
> 4. The service answers only an allowlist of callback procedures, drawn
>    from published protocol material and tests against the test cell.
>    Remote debugging queries get no data (O15).

ADR 0004, C32, points 1 to 5 (**Working**):

> 1. Callback trust is kept per server, address family and local endpoint
>    generation. It is earned only by a reply from that server to the
>    client's own keepalive call (point 4), received on the client's
>    callback socket (C30), no older than **E**, and since the last network
>    change or resume. […] Nothing the callback service
>    receives raises trust (C24, point 7).
> 2. Without fresh evidence the server is in **bounded revalidation**: its
>    data is served only if its status was validated within the last **T**
>    seconds (we propose 30 to 60). Otherwise it is validated before
>    delivery. If that validation cannot complete, the request fails at its
>    deadline; stale data is not served.
> 3. With trust, cached data is served while its callback is valid and the
>    credential and grants are valid, with no further cap since last
>    contact. A break, or a known loss of callback continuity, ends that.
>    A loss is known when a call to that server shows it: a reset of the
>    client's callback state, or an error. This branch rests on assumption
>    A14 (callback continuity). If the specification gate refutes A14, the
>    uncapped branch does not ship: data under trust is served only within
>    a revalidation cap, whose length is then a project decision, and this
>    decision is reopened.
>
> 5. **Resume is checked when data is served,** not only on a notification
>    from the operating system. Each serve compares the clocks of C37, and a
>    jump marks every callback suspect before the answer is given.

ADR 0004, C34, points 2 and 6 (**Working**):

> 2. The callback service listens on both families.
>
> 6. A callback that arrives from a translated address the client cannot
>    match to a server (C31, point 3) is handled as one from an unknown
>    address: a break still suspends the files it names. Trust comes from
>    replies on the client's own flow (C32, point 1), so an unattributable
>    translated source affects only whether breaks are received, not
>    whether a server is trusted. […]

ADR 0004, C39, points 3 and 4 (**Working**), the sentences that apply:

> 3. […] Every queue is bounded in bytes.
> 4. **No lock is held across an RPC wait, a disk write or a kernel
>    notification.** Lock order is server, volume, object, chunk.

ADR 0004, C46, point 3 (**Working**):

> 3. **An AFS abort code is classified by the RPC and the server that
>    returned it, never by its number alone.**

ADR 0004, O15 (**Working**), points 1 to 5:

> 1. The client offers no remote debug service and no setting to enable one.
> 2. The callback service on the client's port `[DES-011]` answers an
>    allowlist of calls: callback delivery, state management, probes, and the
>    identity, capability and address discovery that supported fileservers
>    require. The allowlist is written from published protocol material and
>    clean-room interoperability tests (ADR 0001).
> 3. Legacy Rx diagnostic and version requests are dropped without a reply.
> 4. A valid, parsed but unsupported callback call gets the documented
>    unsupported-operation response when protocol state and the reply budget
>    permit. Malformed, incomplete or rate-limited traffic is discarded
>    silently.
> 5. Parsing, allocation, response size and rate-limit state are bounded.
>    Required callback traffic stays serviceable under diagnostic load.
>    Refusals and drops are counted in aggregate.

ADR 0004, N5, points 2 and 3 (**Firm**):

> 2. Everything else is a **hint**: DNS answers, rxnull replies, rxkad
>    replies, Rx aborts, timeouts, capability words read without that
>    protection, and anything `aklog` reports.
> 3. A hint may lower trust, or choose between RPC variants the catalogue
>    lists as equivalent (N20). A hint never raises or satisfies a floor,
>    never learns or renews a pin, and never authorises an exception.

ADR 0004, N21 (**Working**):

> 1. The client's reply to a server's baseline capability query on the
>    callback service lists only the baseline AFS-3 capabilities and the
>    approved third-party ones (N23) this build implements and has enabled,
>    the same to every server. IronAFS extensions are never listed there;
>    they are advertised only on a protected rxgk channel (N22, point 2).
> 2. An unknown callback opcode is answered with the abort the callback
>    service's specification names, is counted, and changes no state.

ADR 0004, N22, points 1 and 7 (**Firm**):

> 1. An IronAFS-defined extension is offered, accepted and used only on the
>    approved rxgk profile at `auth` or `crypt` level, in both directions,
>    callbacks included, with no exception.
>
> 7. **Extended callbacks** may narrow what is refetched only when they
>    arrive on the protected channel of point 1. One that arrives without it
>    is not accepted as an extension (point 1): its extension part is never
>    used, and it is acted on only as a plain break of the objects it names,
>    which can only lower trust (N5, point 3; C31, C32).

ADR 0004, N29 (**Working**):

> 1. Callback kinds form a registry that maps each kind to the grants it
>    revokes.
> 2. Revocation has an ordering and an expiry bound that do not depend on
>    the data version: the client does not assume that an ACL or status
>    change moves the data version.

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

[ADR 0006](../adr/0006-rx-unprotected-packets.md), decision 1 (**Firm**),
points 6, 8 and 9, the sentences that bind this service:

> 6. **It may lower trust, and only so,** and only for an ABORT on a
>    connection that meets point 9's condition; […]
>    - the one shared effect: callback trust for that server, address family
>      and local endpoint generation (C32, point 1's key) moves to bounded
>      revalidation (C32, point 2), the one transition C32, point 3, allows
>      on an error. […]
> 8. **On an incoming callback call** (the client is the acceptor and the
>    remote side chose the identity), the lookup is exact: […] A matching
>    ABORT is counted and stops only the client's reply and its
>    retransmissions:
>    - once the request is complete, its C31 effects apply on arrival (C31,
>      point 1) and stand; an ABORT never suppresses, delays or undoes them,
>      and a break from a known server is never discarded (C31, point 2);
>    - an incomplete request is not cut short: […]
>    - a BUSY on an incoming call changes nothing but a counter.
>    Neither raises callback trust.
> 9. **Precondition for points 5 and 6.** […] On any other connection a
>    matching ABORT is a counter-only hint: it has none of point 6's
>    effects, […]

ADR 0006, decision 1, point 5, the item of its last list that binds this
service (**Firm**): a matching call-level ABORT never "advances a suspect
epoch".

ADR 0006, decision 2, points 3 and 5 (**Working**), the first sentence of
each and the hold of point 5:

> 3. **ABORT and BUSY on an incoming call (beside C31).** Decision 1, point
>    8, applied to C31's table: […]
> 5. **ABORT as "an error" (changes C32, point 3).** An unprotected ABORT
>    is "an error" in C32, point 3, only as decision 1, point 6, allows: […]
>    a server is held in bounded revalidation (C32,
>    point 2), never in C32, point 3's uncapped branch, while any connection the
>    client uses to it fails decision 1, point 9's condition, whether or not
>    any packet arrives on it. When that hold ends, these callback promises
>    from that server stay suspended (C24, point 2) until each entry is
>    revalidated by a call sent after the hold ends: every promise held at
>    any time during the hold, and every promise granted by a reply to a
>    call sent before the hold ended, on any connection and whenever that
>    reply arrives […].

From [rx.md](rx.md) (a specification this one rests on), the parts it
leaves to the callback service: the confirmation of each `Overload` event
only after the suspect epoch of the affected servers has advanced (rx.md,
5.10, point 5); the pause generation, which rx.md calls part of the
suspect epoch of every server on its socket, and which is here a value
of the fence tuple of every key on that socket, compared on every serve
(rx.md, 5.10, point 6, and 5.12, point 5; 5.6, point 2); and ADR 0006's test 3's hold and exit, which the
callback service's tests carry (rx.md, 10.5). Rx's review record names
two items left here as well: the policy that confirms overloads and so
ends a pause, and repeated revalidation under a sustained flood from one
source. Sections 5.6 and 5.7 carry all of them.

Section 9 shows where each invariant is kept and which test fails if it
is broken.

## 2. Scope

1. **Covered:**
   - the service's registration with Rx on each family's socket, and what
     Rx drops before the service sees a call (5.1.1);
   - the allowlist: every procedure the service answers, the role and
     source of each, and the status ("listed" or "pending") of each
     (5.1.2);
   - the unsupported-operation reply, and what is discarded without a
     reply (5.7);
   - the fields of each allowlisted call that IronAFS reads, their caps
     and the hostile-input rule for each (5.1.3, 5.2, 5.4), and the
     replies IronAFS builds (5.5);
   - the callback state the client keeps per server, address family and
     local endpoint generation, and every input that lowers it (5.6);
   - C31's table restated against this specification (5.6, point 9);
   - the order of the service's steps: effects before replies, Rx's
     overload events, the advance tick and the pause generation (5.6,
     5.7);
   - ADR 0006's callback points: an ABORT or BUSY on an incoming call, an
     ABORT as "an error", and the hold and its exit (5.6);
   - what the sources say on assumption A14 (5.8);
   - the counters and events the service emits (5.9).
2. **Not covered, and where it is covered:**
   - Rx itself, including admission, the caps in bytes per peer and in
     total, the overload event, the hold until confirmation, the pause
     generation, the unverified-source budget and what Rx drops itself:
     [rx.md](rx.md). This specification uses Rx's interface and never
     restates its rules;
   - the keepalive call, how its reply is matched, how callback trust is
     earned and server time: the keepalive specification (#81). This
     specification defines the callback state record (5.6, point 1) and
     every input that lowers it; #81 defines the one input that raises it;
   - the file-service calls that grant callback promises, and the file id
     and promise records as they arrive in replies: the VL and FS read
     specification (#65), which hands the promise words to this service
     unread (its 5.1.3, point 3). This specification gives them their
     meaning (5.1.3, point 3);
   - the node table, the break counters, entry validation and the serve
     path that compares this specification's tuple: the cache (C16, C26;
     #91). This specification states what the cache must compare and
     when (5.6, points 3 to 5);
   - the invalidation stream to the layers (C17): the contract
     specification (#67). A break records its counters in the core and
     never waits on a layer (C31, point 1);
   - Rx's own diagnostic and version packets: dropped by Rx ([rx.md](rx.md),
     5.4, point 4), as O15, point 3, requires;
   - the host UUID's storage and creation (C26, point 5; O42, point 5):
     the state directory's specification, not yet written (section 13,
     Q9). This service only reads it;
   - rxgk-protected callbacks and extended callbacks over a protected
     channel: M6, under N22 (section 11);
   - the wire time-field table (C38): #82, which takes this
     specification's one time field (5.1.4).

## 3. The design in short

1. The service is Rx service 1 on both of the client's UDP sockets, for
   the null security class only (C30, C31, C34). Rx drops every call for
   another service id or class, and every Rx debug or version packet,
   without a reply.
2. A closed allowlist names the procedures the service answers: callback
   delivery (the extended form only as a plain break), three reset
   variants, a liveness probe and two identity queries. One more, a UUID
   probe, is pending the test cell and refused until then. Every other
   procedure number, the diagnostic ones included, is refused with one
   abort code, within a refusal budget, and changes nothing.
3. Breaks only lower trust. A break naming files suspends those files'
   promises in every context. Resets, breaks naming no file, malformed
   breaks and over-limit breaks advance every key they could cover: the
   keys of the servers a known source could be, or every key when the
   source matches none (5.6, points 7 to 9). Probes never do. The effect is recorded in the
   core before the reply leaves, and stands whatever happens to it.
4. The client keeps, per server, address family and local endpoint
   generation, a suspect epoch (from one client-wide counter that never
   repeats), a trust state, a lowering count and a hold. A cached entry
   records its fence tuple when its validating call is sent: the
   object's and volume's break counters, the server's suspect epoch, the
   socket's pause generation, a resume generation and the context's
   local volume epoch; beside it, the server's lowering count, which
   decides only whether the entry may be served under trust. The serve
   path compares the C37 clocks, then every value of the tuple, on every
   serve, so a break during a fetch, an Rx pause, a sleep or a new volume
   incarnation fences the entry before anything stale is served. The
   credential and rights generations are the request's ticket's, checked
   at submission, not the fence's.
5. Work that needs a tick, including resets, Rx overloads and breaks
   over a rate limit, waits for one **advance tick**: at most once per
   second, the service advances every affected suspect epoch, and only
   then confirms the overloads and answers or discards the calls. Work
   at the tick is covered before it is dropped or acknowledged, and a
   sustained flood moves any one epoch at most once a second.
6. Identity and probe calls are answered only to eligible addresses.
   The first-read identity answer carries the host UUID, no addresses
   and no capability bit. Nothing the service receives raises trust.
7. Every state the service keeps is a fixed table, a field of a record
   the cache already holds, or one record per live incoming call, which
   Rx's own caps bound.

## 4. Terms

- **The service:** the callback service, an Rx service the client offers
  on each family's socket (C30, point 1; C34, point 2).
- **Known server:** a fileserver the client holds a callback state record
  for (5.6, point 1). A record exists from the first call the client sends
  to that server on that family until the record retires (5.6, point 10).
- **A server's addresses:** the addresses the volume location database
  lists for it (C31, point 3), and every address the client itself sends
  that server's calls to on that family (the NAT64-synthesised address of
  C34, point 5, for example) `[OWN]`, because a callback comes from the
  address the client's own calls reach.
- **The servers a source could be:** the known servers one of whose
  addresses equals the source address of the call, on the receiving
  family. A source that is none of them **matches no known server**.
- **Unknown source:** a source Rx could not name: an `Overload` event
  whose source is "unknown", and a pause ([rx.md](rx.md), 5.10, points 4
  and 6). An address that matches no known server is not an unknown
  source; it is a source that matches no known server.
- **Server key:** a server, an address family and the local endpoint
  generation of that family's socket: C32, point 1's key. Written K.
- **Callback state record:** the per-K record of 5.6, point 1.
- **Suspect epoch:** the per-K counter of 5.6, point 1. It is the
  server's break counter of C16, point 2.
- **Pause generation:** the per-socket counter Rx's driver raises before
  it stops reading and again before it reads after a pause
  ([rx.md](rx.md), 5.12, point 5).
- **Resume generation:** a client-wide counter the fence check raises
  when its comparison of the C37 clocks detects a suspend or a jump (5.6,
  point 2).
- **Local volume epoch:** a context's epoch for a volume, kept by the
  volume incarnation specification (#78) in its evidence record; the
  cache's fence table keeps a copy per context and volume (5.6,
  point 3).
- **Fence tuple:** for an object of server key K, in one context, the
  values (the object's break counter, its volume's break counter, the
  suspect epoch of K, the pause generation of K's family's socket, the
  resume generation, the context's local volume epoch for the object's
  volume). The local endpoint generation is part of K itself.
- **Fence table:** the cache's table of each context's object and
  volume break counters and local volume epoch copies, with the resume
  generation, behind one lock (5.6, point 2).
- **Ticket:** what a request carries to submission: the recorded tuple,
  the credential and rights generations, and the grant (C16, point 3;
  the contract specification, #67).
- **Recorded tuple:** the fence tuple a validating or fetching call
  recorded for its object when it was sent, kept with the entry it
  validates.
- **Lowering:** every event of 5.6, point 11, that sets K's `trust` to
  none, whatever its value before, and the end of a raised trust that
  was not renewed (5.6, point 11). **Lowering count:** K's `lowerings`
  (5.6, point 1), which rises by one at every lowering. **Recorded
  lowering count:** the value of `lowerings` a validating or fetching
  call recorded when it was sent, kept with the entry beside its
  recorded tuple. It is not part of the fence tuple (5.6, point 5).
- **Promise:** the callback promise a fileserver grants with a reply
  (#65's 5.1.3, point 3), keyed by context and file.
- **Break-class call:** a call to CallBack, ExtendedCallBack or one of
  the three reset procedures (5.1.2). **Identity-class call:** a call to Probe, ProbeUuid,
  WhoAreYou or TellMeAboutYourself. **Refused call:** any other call.
- **Advance tick:** the step of 5.6, point 7, that advances pending
  suspect epochs and then confirms and acknowledges the work waiting on
  them.
- **Work unit:** the cost the rate limits count: one per call, plus one
  for each file id the call names in each cell it is looked up in (5.2;
  5.4, point 6).
- **Hint:** an input that may lower trust and is counted, never evidence
  (N5, point 2).

## 5. Specification

### 5.1 Layout

#### 5.1.1 Framing and registration

1. **A request** is the procedure number as a 32-bit integer, then the
   procedure's arguments, XDR-encoded, carried as an incoming Rx call's
   request bytes `[X1 "RPC Layer": UNVERIFIED]`. **A reply** is the
   procedure's results, XDR-encoded, as the call's reply bytes
   `[X1 "RPC Layer": UNVERIFIED]`. A refusal is an Rx ABORT with a 32-bit
   code ([rx.md](rx.md), 5.7, point 15). The procedure numbers used here
   are all below 2³¹, so the signedness of the number on the wire does
   not change them.
2. **Service and port.** The cache manager's callback service is Rx
   service 1, on UDP port 7001 by convention `[K1 rxservice.txt:
   UNVERIFIED]` `[K2 §1: UNVERIFIED]` `[DES-011]`. The client registers
   service 1 on each family's socket ([rx.md](rx.md), 5.10, point 1)
   `[ADR 0004 C30.1, C34.2: Working]`. When it accepts calls is decided by
   [ADR 0015](../adr/0015-callback-admission.md). It registers with:
   - security index 0 only `[ADR 0004 C31: Working]`; Rx drops a call for
     any other index without a reply (`bad_security_index`);
   - for the wider service, request cap `cb.request_max` and reply cap
     `cb.reply_max` (5.2).

   **First anonymous read** ([rx.md](rx.md), Q1, row 8 and Q28).
   On this path register caps of 48 request and 440 reply payload
   octets. Use only the single-packet rules of rx.md 5.7, point 14 and
   5.10, point 11, with the following procedure table.

   | Procedure | Whole request after the Rx header | Result after the Rx header |
   |---|---|---|
   | 65538 | `00 01 00 02`, no argument octets `[SR4, CB1: OBSERVED]` | 440 octets `[OWN]` (5.5, points 3 and 4), accepted at first contact by one release on one IPv4 path `[CB2: OBSERVED]`. Other cases MISSING (TC3). |
   | 213 | `00 00 00 d5` and 44 argument octets `[SR4, CB1: OBSERVED]`. Match length and leave arguments opaque `[OWN]` | Empty result, 28-octet Rx DATA `[SR4, CB1: OBSERVED]`. |
   | 205 | `00 00 00 cd`, no argument octets in the unanswered prototype run `[SR4: OBSERVED]` | Discard silently `[OWN]`. None occurred in the four answered first contacts `[CB2: OBSERVED]`. Need in other cases and result MISSING (TC1). |
   | Any other number or length | Read only the number if present `[OWN]` | Discard silently `[OWN]`. Unsupported abort evidence is MISSING (Q3). |

   **What a fresh read means.** Take each fileserver status, name lookup
   (including absence), listing and data from RPCs of that request.
   In the lab trial of ADR 0019, use the
   [last check for a local kept page](first-read-only-mount.md#52-one-request-from-the-device-to-the-device). Discard the promise words and keep
   no reusable status, negative entry, data, listing, fetch or grant
   derived from the request, including in the OS, subject to
   [the trial's retained proof](cache.md#56-states-and-ordering).
   [ADR 0022](../adr/0022-kept-directory-names.md#decision) gives the
   combined trial's exceptions for pages and name answers.
   Use zero entry and attribute lifetimes, direct file I/O and
   uncached directory reads (ADR 0004 L5, points 1 to 3). Volume
   location keeps C33's own rules.
   [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1
   and 3, lists what a node may keep to name its object and to check who looked
   it up, and what an open handle may keep to name, compare, narrow and refuse.
   Point 3 is in force from the merge of that record, not before.
   From the merge of the crossing amendment, a node or handle may also keep
   its crossing chain for the lab mount under ADR 0015, and a handle may keep
   its open's location evidence for each volume on that chain. For the lab
   mount under ADR 0015, ADR 0016 point 3 also permits the bounded table of kind-call
   failure records of first-read-only-mount.md, 5.10, point 1. The records
   only suppress optional kind calls. With idle service the lab mount also
   keeps the bounded state of [the single-threaded mount](#the-single-threaded-mount),
   as ADR 0015, "Prerequisites", allows.
   For every page of a listing, the empty last one too, fetch the listing and
   authority afresh (C22, point 6). A page that continues a listing fails with
   `Stale` if the directory changed; one from the start begins anew
   ([vfs-contract.md](vfs-contract.md), 5.5, point 3). A binding likewise keeps
   file mappings out of this path unless its C15 gate establishes the required
   fault and revocation behavior. Keep callback trust at none and send no
   keepalive in this path. The K establishment, scheduling and trust rules
   apply to the wider service. The first such mount is
   [first-read-only-mount.md](first-read-only-mount.md).
   See [keepalive-and-server-time.md](keepalive-and-server-time.md),
   5.6, points 1 to 10. TC1 and ADR
   0015 row 7 still cover any callback record the server itself holds.

   **Evidence program** `[OWN]`. The direct program lists a directory or
   reads a whole regular file by path in one read/write volume. It is
   only for [ADR 0015](../adr/0015-callback-admission.md)'s evidence runs.
   Use Linux IPv4 on an isolated lab network and throw away the host UUID
   after the run. Keep nothing from the run for reuse. Callback trust
   stays at none and the program sends no keepalive. ADR 0015's gates
   hold as written.

   For the owner's outgoing ACK bounds see [rx.md](rx.md), section 6,
   points 10 and 11. Incoming answers use its 5.10, point 11.

   Fetch the directory containing each component afresh and look up the
   component under that directory's own `lookup` grant. Follow neither
   links nor mount points. For a file, the reader's own fresh fetches
   decide under [vl-fs-read.md](vl-fs-read.md), 5.7, point 7. Refuse a
   path read when an object's checked length or version changes during
   the request.

   Build the 120 s boot-clock deadline with
   `ironafs_client::time::deadline_after`. When printing names, write
   `\` as `\\`. Write each octet below `0x20`, equal to `0x7f` or at
   least `0x80` as `\xHH` with lower-case hex digits.

   - **Before dropping a read.** Sample just after each datagram. On a
     good sample apply the [packet rule below](#which-datagrams-raise-the-count),
     then route. If the sample fails, advance once while open or closing,
     give both Rx machines
     ClockFault and discard the octets. If the count or period cannot
     advance, latch the lasting veto in
     [seams](seams-and-scheduling.md#54-the-rpc-interface), point 4,
     and fail the run closed.
   - **Fileserver tickets.** At hand-off record the count, admission
     period, connection and permit, deadline and its doubt latch.
     Recheck on return. Each 65537 call carries, as its planning ticket,
     the ticket of the 132 call whose status gave its length, and is
     never sent without one. A call that carries a planning ticket checks it
     before sending and again on success. A crossing at either check
     gives `Stale` and the program exits with an error. For a call
     without a planning ticket, discard a crossed success and retry
     once within the same deadline and current permit. A second
     crossing gives `Stale`. Close, cancel and time refusals precede
     these crossing verdicts. Volume location keeps C33's rules.
   - **Publication.** `publish(tickets, cancel, rights, value) -> Result<T, PublishError>`
     requires every fileserver ticket of the request after the calls end.
     Run receive turns with the before-drop fence until one ends with
     `WouldBlock` on every socket. Start no call and send no incoming
     reply during the drain. Apply the publication row in
     [seams](seams-and-scheduling.md#54-the-rpc-interface), point 4,
     and check cancel and all tickets (count, period, deadline and
     doubt) throughout. Stop and refuse on any refusal or failed
     sample. After the drain take a fresh sample. Failure gives both
     machines ClockFault and refuses the result. Repeat the row,
     cancel and ticket checks and require the request's
     [rights result](vl-fs-read.md#57-operation-grants), points 7 and 9, to
     pass. Check the reader's own current grant immediately before
     returning names. Return whole file data only to the reader whose
     fetches supplied it. Read nothing between the final checks and
     return. Deliver the accepted result in the same turn.

   **Core requirements for reachable reads.** Any reachable real-server
   read, mounted or CLI, requires ADR 0015's gates, including point 6's
   break and reset rules. In the isolated lab the evidence program and the
   lab mount use the first-read path only as their paragraphs in ADR 0015,
   "Prerequisites" allow. The mount uses its own binding and idle rules
   ([first-read-only-mount.md](first-read-only-mount.md), 5.10 and 5.11).
   C16 fences reads in flight even with no cache. A mount that also
   services calls while idle uses the [run-wide count below](#the-single-threaded-mount)
   at the same receive, settlement and submission boundaries.
   For the daemon:

   - Record the fetch's fence at send (object and volume break counters,
     server suspect epoch, socket pause and clock resume generations).
     Recheck on return and reject and retry a crossed fetch within the
     retry bound. Local changes still fence where supported (5.6,
     points 2 and 3; C16, points 2 and 4).
   - Record break, reset and overload effects before answering or
     dropping for a local limit. An unprotected extended break has
     plain-break effects. Cover Rx loss paths before reachable use
     (5.6, points 7 to 9 and 13; [rx.md](rx.md), Q28; N22, point 7).
   - Carry the fence and authority through completion. At submission
     recheck the fence, credential and rights generations, grant and
     live binding state, including pending invalidations and the
     out-of-process binding's epoch. Claim the reply once
     ([vfs-contract.md](vfs-contract.md), 5.8 to 5.10; Q9, Q11 and Q12).

   A service that only answers identity and acknowledges resets
   cannot supply this fence.

   **Where Q28 becomes mandatory for reuse.** Resolve the wider Q28
   before the first install or export of a promise, an entry, a grant
   or an OS lifetime that a later request can use without its own
   fileserver check, or reuse of data that depends on hearing a
   break, including in the bounded-revalidation branch. Retaining
   anonymous file data for reuse also requires revisiting C20.
   In-flight and submission fencing are required before reuse begins.

   In the lab trial of ADR 0019, require the single-threaded mount
   bullet of [Rx Q28](rx.md#13-open-questions), shown on the exact
   revision with retained proof through installation and claim under
   [first mount §5.2](first-read-only-mount.md#52-one-request-from-the-device-to-the-device).
   The trial has one idle owner, one endpoint and one in-process
   binding in the isolated lab. The wider daemon paths for loss,
   overload and binding submission are absent. This exception covers
   only the trial's images and grants. The combined trial follows the
   [gates of ADR 0022](../adr/0022-kept-directory-names.md#gates).
3. **What never reaches the service.** Rx drops, without a reply and
   counted under its own reasons ([rx.md](rx.md), 5.4 and 5.10, point 1):
   - a call for any service id the client does not register. Among them
     are the registry's Rx statistics service (409) and an extension
     callback service of another product (2501) `[K1 rxservice.txt:
     UNVERIFIED]`; IronAFS registers neither `[OWN]`, since both describe
     the client's state or extend the protocol outside N22 and N23;
   - Rx debug and version packets (O15, point 3);
   - every packet that matches no connection and opens none.
4. **The procedure number** is the first 4 bytes of the request. A
   request shorter than 4 bytes has no procedure number: it is discarded
   (5.7, point 3).

#### Which datagrams raise the count

On either first-read path, apply this table in order on a good clock
sample while admission is Open or Closing. Count a datagram once,
before Rx classifies, acts on or drops it. Read type and direction from the received prefix
([rx.md](rx.md), 5.1, points 1 to 3). A failed sample follows point 2
or the mount's stop rule. Loss, time and change events count separately.

| Received | Count | Evidence and near miss for each exclusion |
|---|---|---|
| Exact identity question: untruncated 32 octets, DATA type 1, flags exactly `0x05` or `0x07`, sequence 1, channel 0, call number 1 through 2³¹ − 1, service 1, index 0, user status 0, bytes 24–25 zero and body `00 01 00 02` | Does not raise the count | SR4 and CB1 show the question. Rx SA14–SA17 support the zero fields and clear bits. Change sequence to 2. |
| Type present and `0x02` (ACK, including PING) | Does not raise the count | Rx SA1, SA8, SA19–SA25 and SC10–SC14 show ACK framing and feedback. Change type to `0x03`. |
| Type present and `0x04` (ABORT) | Does not raise the count | Rx SR1, SR4 and Q1 row 7 show the ABORT code and call placement. Change type to `0x05`. |
| DATA with direction present and acceptor, with bits `0x10`, `0x20`, `0x40` and `0x80` clear | Does not raise the count | Rx SA1 and SA8–SA9 show type and direction. SA13–SA14 show the clear bits. Rx 5.4, point 7 separates call directions. Set the initiator bit on a non-identity reply. |
| Everything else, including a missing type, any other type, DATA with missing direction, and jumbo-marked DATA in either direction | Raises the count | A complete receive too short for type counts too. SA1 and SA8 establish the header for observed forms. |

Rx 5.1, point 2 and 5.4, point 7 restrict call bytes to DATA in
IronAFS's receive path. ACK and ABORT effects follow Rx 5.7 and 5.9.
Under Rx 5.7, point 14 the identity question is a whole sequence-1
request in the incoming null-class service, even on
a committed connection. Its four body octets identify the procedure.
Rx Q1, row 8 still requires the reduced fixture under N31.

Doubt raises the count. A further exception needs evidence under N31
and proof that the complete packet, in its direction, connection and
place in the call, is no break, no reset and no part of either. Source,
route, size, a header service or security mismatch, and a guessed
procedure in a jumbo body or later sequence prove none of that.

#### The single-threaded mount

An idle-service owner keeps no server answer, grant or callback trust between
requests, subject to the [lab trial of ADR 0019](../adr/0019-kept-listings-lab-trial.md)
for images and grants, the separate [route trial](../adr/0021-kept-volume-routes-lab-trial.md)
and the [combined trial](../adr/0022-kept-directory-names.md).
The lab mount uses this path only as ADR 0015,
"Prerequisites", allows.
Use the [direct owner's turn](seams-and-scheduling.md#54-the-rpc-interface)
and one local endpoint per run. Rebind requires first mount 5.10,
point 3's terminal stop. Rx 5.10, point 11 covers idle replies.
Daemon loss, overload and submission stay under Rx Q28.

**One checked count for the run.** It survives admission periods. Apply
each event before taking another input, using a result, or acknowledging,
refusing, discarding or freeing the affected input. Count repeated events separately.

| Event | When to raise |
|---|---|
| Receive | Apply the packet rule above at Rx 5.12, point 2, from every address. |
| Loss | On a receive-loss report, and, where supported, before freeing an incomplete call or disabling reads while input can still arrive. These are separate events from the original receive. On resumption drain before sending a new validation or claiming an answer. |
| Time | Compare every sample with the last checked sample. A rise in `Stamp.episodes` or `Stamp.doubt.boot` since the last checked sample advances the count once at that sample, however far either rose; the socket-gap rule counts separately. These fields include changes detected by helpers. For the short pause, compare and apply the socket-gap rule at the owner's sample on return (seams 5.7a, point 3). |
| Change | On observed changes to the client's own addresses or routes, a [checked incarnation difference](first-read-only-mount.md#56-where-the-volume-is), entry to Closing or service stop. |

A receive-loss report is a receive error other than `WouldBlock` or
`Interrupted`, counted once per error, or a new loss reported by the
driver's drop counter where available. A full receive buffer can lose a
break before Rx. A report carried on a later datagram takes
effect on receipt. Name the loss source and network observer in the
build's evidence. Without a network observer local changes go unseen (#97).

**Socket gap.** Sample before each receive. Only a receive that returns
`WouldBlock` supplies evidence, dated by that sample. Start the counting
reference when the endpoint opens. A rise in `Stamp.doubt.boot` clears the evidence and
resets the reference to that sample. On each sample checked by the owner use the later of
the reference and the last evidence. If at least 1 boot second has
elapsed, advance the count and make this sample the reference.

Evidence is fresh if the boot doubt matches and
`0 <= check.boot - evidence.boot < 1 s`. Require it at the guard of each
first hand-off attempt and idle reply and at claim of a fileserver result.
All other actions skip it, including ACKs, retransmissions, same-hold
repeats after socket errors and local refusals without a fileserver result.
Failure at the send guard gives `NotSent(SocketGap)` or discards the reply.
This check replaces the daemon heartbeat here.

**Request checks.** At first hand-off, after the guard sample and
earlier-ticket checks, bind the fileserver ticket to the count, period,
connection, permit, deadline and doubt. `WouldBlock` leaves it unsent.
Recheck freshness and earlier tickets and bind afresh on the next attempt.
Keep the handed ticket through post-send and retransmission.
A planned send checks every earlier request ticket.
Check tickets again on return before use and at claim, including
for object-dependent errors. Plain location tickets use first mount
5.6, point 7. That point also defines the listing trial's retained location
proof. First mount 5.6, points 9 and 10 govern kept pairs and
their dependent file tickets in the route and combined trials. For
a local kept page or a kept LOOKUP use
[first mount §5.2](first-read-only-mount.md#52-one-request-from-the-device-to-the-device).
Before claiming a fileserver result, drain to `WouldBlock`
without sending, within first mount 5.10, point 5's budget. Apply the count
rule to the final sample, then check tickets, authority and the live
binding and claim before the one write, without another input or wait. A full drain
fails the request. The retry rules are first mount 5.6, point 3 and
5.10, point 2.

| Case | Required result | Planted fault |
|---|---|---|
| Two resets | Start fresh validation after the first reset. The second crosses it, including silent 205. | Count only the first reset. |
| In flight | Reject a result crossed by a break or a clock change first seen after hand-off, also on a repeat. | Replace the original ticket. |
| Refused input | On both paths, vary each fixed identity field alone so it fails the table. Test unassigned flag bits on a reply, jumbo in both directions, each other type, a continuation without a procedure, missing type or direction and oversized initiator DATA. Use a stand-in for truncation before type (Rx 5.12, point 2). Change service or index on a break on an existing connection. Each crosses the ticket before any Rx action. | Use an unproved type, header or flag (jumbo included) as an exclusion, or classify after dispatch or drop. |
| Break coverage | Forge a break naming the file being read and a reset. Also supply 65540 and repeat from an alternate or translated address. Each crosses a held ticket, including on silent discard. | Count only from known peers, or take 65540 as harmless. |
| Harmless control | The same read succeeds with the exact question, a late ACK, an unmatched ABORT or an exempt duplicate reply in the final drain. The count stays steady even on discard. | Count every drop. |
| Loss | Fill the buffer with harmless packets and lose a break before Rx, including at the last drain. A receive error other than `WouldBlock` or `Interrupted`, or a new drop report, advances before a later empty receive. It crosses a held ticket. Between requests compare the count. For unreported loss the model marks the read lost and refuses success. A completed lab read gives no loss proof for reachable use (Rx Q28). | Ignore a loss report or equate drained with loss-free. |
| Flood | A full drain cannot claim a reply. | Treat the limit as empty. |
| Clock gap | After 1 s idle, answer the waking question after an empty receive in that turn. Likewise send at startup. Hold 1 s from draw to guard, also after a blocked first send. Require `NotSent(SocketGap)` and no packet. Hold 1 s from sample to empty receive. The evidence is stale. Two 0.99 s steps without an empty receive count a gap. | Draw before receiving. Date evidence after receipt or refresh it on an advance. Reset at step entry. |
| Blocked first send | Start fresh with idle service and a valid fileserver planning ticket. Let the first DATA send return `WouldBlock` once. Turn every 10 ms without a writable signal. At 100 ms inject an eligible 65538 question of the exempt shape as the only input. Answer it in that turn and send the retry at 1 s with the count unchanged. | Skip reads while first DATA is unsent. |
| Boot doubt | Regress the boot clock after an empty receive. That evidence is gone, the count advances and the regressed sample starts the next gap. Require an empty receive with current boot doubt before a new hand-off. | Keep the evidence across the rise. |
| Read gate | With stale evidence, 64 or 17 reads carried over and ACKs queued, send ACKs before and between batches. Completion in batch three ends the turn before `WouldBlock`. The next request sends only after an empty receive. Separately, expire a call due at entry before reading. Send a timer ACK due at an immediate empty receive before an idle reply. | Skip the entry or empty batch drain. Draw first DATA between batches. |
| Clock fault | Fail a sample before work, at a send guard or during idle wait. Stop before discard and send no further packet. | Retry the wait or send. |
| Change | A qualified incarnation difference advances at the location reply before use or rejection. An equal or missing value raises nothing. An observed route change, entry to Closing or stop advances and rejects a staged result. | Omit a required advance, or advance on an equal or missing location value. |

#### 5.1.2 The allowlist

The wider service refuses a procedure number outside this closed
allowlist (5.7, point 1). The first-read path has its own smaller table
(5.1.1, point 2). Numbers and names are from the registry's procedure table
for the cache manager's callback interface `[K1 rx/RXAFSCB.txt]`; no
passage of the registry is allowlisted for wire facts yet (section 13,
Q3), so every number is UNVERIFIED until a capture shows it. None is
taken from an interface-definition file or a generated definition (ADR
0004, N31, point 2). The "Registry source" column is the registry's own
note of where each number came from.

**Status.** "Listed": a registered document states what a fileserver uses
the procedure for, and IronAFS answers it. "Pending": only the registry
names it, and whether a supported fileserver requires an answer is
settled at the test cell (C31, point 4; section 13, Q2). Until its row is
settled in the revision that waits on #47, a pending procedure is
refused with the unsupported-operation abort, exactly as a number off the
list (5.7, point 1), and no handler for it is written (C6, point 4).

| IronAFS name | Registry name | Number | Registry source | Role (O15, point 2) | What the service does | Status | Label |
|---|---|---|---|---|---|---|---|
| `cb.callback` | CallBack | 204 | IBM AFS 3.0 | callback delivery: the server invalidates the client's cached copies of the files it names `[K3 §3.1: UNVERIFIED]` | a break with or without file ids (5.6, point 9, rows B0 to B5) | listed | `[K1 rx/RXAFSCB.txt: UNVERIFIED]` |
| `cb.init_state` | InitCallBackState | 205 | IBM AFS 3.0 | state management: the server resets the callback state it holds for the client `[K2 §6.1: UNVERIFIED]` | silent on the first-read evidence path (5.1.1, point 2). A reset in the wider service once its codec is settled (5.6, point 9, rows R1 and R2) | listed | `[K1 rx/RXAFSCB.txt: UNVERIFIED]` |
| `cb.init_state2` | InitCallBackState2 | 211 | IBM AFS 3.5, marked deprecated by the registry | as `cb.init_state` `[K2 §6.1: UNVERIFIED]` | as `cb.init_state` | listed | `[K1 rx/RXAFSCB.txt: UNVERIFIED]` |
| `cb.init_state3` | InitCallBackState3 | 213 | IBM AFS 3.5 | as `cb.init_state` `[K2 §6.1: UNVERIFIED]` | Empty result on the first-read evidence path (5.1.1, point 2). A reset in the wider service (5.6, point 9, rows R1 and R2). | listed | `[SR4, CB1: OBSERVED]` for the first-read number and empty result. `[K1 rx/RXAFSCB.txt: UNVERIFIED]` for the wider procedure, with reset handling per `[ADR 0004 C31, row 3: Working]`. |
| `cb.probe` | Probe | 206 | IBM AFS 3.0 | probe: by its name, a check that the client answers; K2 names WhoAreYou as its successor for a client with several addresses `[K2 §5: UNVERIFIED]` | answered with an empty result, to a known server only (5.5, point 2) | listed | `[K1 rx/RXAFSCB.txt: UNVERIFIED]` |
| `cb.who_are_you` | WhoAreYou | 212 | IBM AFS 3.5 | identity and address discovery: a probe that also reports the client's interface addresses, for a client with several addresses `[K2 §5: UNVERIFIED]` | answered with the host UUID and an empty address list (5.5, point 3) | listed | `[K1 rx/RXAFSCB.txt: UNVERIFIED]` |
| `cb.tell_me` | TellMeAboutYourself | 65538 | (names an implementation's change history; not used) | identity, address and capability discovery: the same addresses as WhoAreYou, and a capability vector `[K2 §5: UNVERIFIED]` `[K1 cap/client.txt: UNVERIFIED]` | 440-octet first-read answer with the host UUID, zero listed addresses and zero capability bits (5.5, points 3 and 4; TC3) | listed | `[CB1: OBSERVED]` for number and stock shape |
| `cb.ext_callback` | ExtendedCallBack | 65543 | a registration request (`matt (#124161)`) | callback delivery with extension data: a break of the files it names, with details of the change `[K3 §4.2.1: UNVERIFIED]` | plain-break effects only (N22, point 7). The layout and source match select X1 or X2 (5.6, point 9) | listed | `[K1 rx/RXAFSCB.txt: UNVERIFIED]` |
| `cb.probe_uuid` | ProbeUuid | 214 | IBM AFS 3.5 | a probe naming a UUID; its meaning is MISSING (section 13, Q2) | refused with −455 until the test cell settles it (5.5, point 5) | pending | `[K1 rx/RXAFSCB.txt: UNVERIFIED]` |

`[OWN]` The registry's names are used only to identify the procedure;
the IronAFS names in the first column are the ones code and tests use.

Notes on the table:

1. **TellMeAboutYourself's number** is taken from the capabilities draft,
   which gives it as 65538 `[K2 §5: UNVERIFIED]`. The registry's row for
   65538 agrees, but its source column names an implementation's change
   history, so that row is not used as a source (README, "Sources and
   provenance", rule 14; the same treatment as the VL and FS read
   specification's registry rows, #65).
2. **ExtendedCallBack** is listed although IronAFS never advertises
   extended callbacks (5.5, point 4), because N22, point 7 (Firm), acts
   on one that arrives without rxgk "only as a plain break of the objects
   it names", and C31, point 2, never discards a break from a known
   server. Its extension part is never used. Until its layout is captured
   (Q1), no part of its arguments is read, so it is acted on by the
   widest plain break its source allows: an advance of every key of the
   servers the source could be (row X1). For unmatched sources use row
   X2. Once the layout exists, read only the file ids and apply the
   plain-break rules.
3. **InitCallBackState2** is kept although the registry marks it
   deprecated `[OWN]`: a reset that is refused is a reset the client never
   learns of, while answering one costs a suspect epoch at most (5.6,
   point 9, row R1). Its arguments are never read (5.1.3, point 4).
4. **Not allowlisted, and refused (5.7, point 1):**
   - every number the registry assigns to a diagnostic query of the cache
     manager: 207 to 210 and 215 to 218, and 65536, 65537 and 65539 to
     65542 `[K1 rx/RXAFSCB.txt: UNVERIFIED]`. They describe the client's
     locks, cache entries, statistics, configuration and cells; O15,
     points 1 and 6, give remote tools no such data. The classification
     is IronAFS's own, from the registry's names `[OWN]`; it changes
     nothing, since every non-allowlisted number is refused alike;
   - 65544, an asynchronous byte-range lock, an extension
     `[K1 rx/RXAFSCB.txt: UNVERIFIED]` that is not a break. IronAFS never
     advertises it (5.5, point 4; N21, point 1), so a conforming server
     never sends it; one that arrives is an unknown opcode (N21, point 2);
   - 65540. The extended-callback draft gives its procedure that number
     `[K3 §4.2.1: UNVERIFIED]`, while the registry assigns 65540 to a
     diagnostic query and the extended callback to 65543 `[K1
     rx/RXAFSCB.txt: UNVERIFIED]`. IronAFS follows the registry `[OWN]`
     (README, "Sources and provenance", rule 7): a number has one meaning
     on the wire, the registry records the assignment, and IronAFS never
     advertises extended callbacks, so a server has no reason to send the
     draft's number to it. Capture evidence of a server sending a break
     at 65540 is a trigger (section 11);
   - the numbers below 204 and from 219 to 65535, which the registry
     reserves, and every unassigned number.

#### 5.1.3 Fields IronAFS reads

The first-contact shapes already recorded are in 5.1.1, point 2.
The order, width and signedness of every field below are MISSING unless
a point says otherwise: no admissible document gives them (section 12,
"What was not used"). The capture-backed revision fills them in from raw
bytes, varying one input at a time (section 13, Q1).

1. **CallBack's arguments.** CB4's decoded 204s each name one object
   or volume tuple `[CB4 §12.1: OBSERVED]`. The two-list layout and
   the one-promise-record-per-file lead `[K3 §3.1: UNVERIFIED]` still
   need raw layout evidence (Q1).
   - **File id:** as the VL and FS read specification decodes it (#65,
     its 5.1.3, point 1): a volume id, a vnode number and a uniquifier,
     each in its own type `[ADR 0004 N38.2: Firm]`. Both sampled
     releases named a read-only volume release by its volume id and
     zero vnode and uniquifier `[CB4 §12.1: OBSERVED]`. Other uses of
     this tuple are open (Q1). See 5.4, point 6, for how IronAFS handles
     a break on a volume for which it holds a whole-volume promise.
   - **Promise records in a break:** decoded for their bounds only; no
     value is used `[OWN]`. A break can only suspend (C24, point 2; C31's
     table), so nothing a break carries can grant, extend or shorten a
     promise, and reading a value would be a use with no effect allowed.
2. **The promise record in a fileserver's reply** (handed here unread
   by #65): the sampled anonymous status and whole-directory replies
   carried three words with w0 = 1, w2 = 2 and w1 values that fit spans
   in seconds (5.1.4) `[CB4 §12.1: OBSERVED]`. Both exact-object and
   volume breaks followed this pair of outer words. Their meanings and
   other values remain open (Q1). A qualified decoder reads the expiry
   and keeps the other words raw. Until qualification, no code treats
   a reply as granting a promise (C6, point 4).
3. **A read-only volume's promise** covers the whole volume, not one
   file, and any update to the replica breaks it for the whole volume
   `[K3 §4.5: UNVERIFIED]`. So a promise granted for a file in a
   read-only or backup volume is held as a promise on the volume (5.4,
   point 6) `[OWN]`, until a capture shows a server granting per-file
   promises there (Q1). The read-only release in each CB4 recording
   drew a volume tuple applicable to the watched root, directory and
   child `[CB4 §12.1: OBSERVED]`.
4. **The reset procedures' arguments** are never read `[OWN]`. A reset's
   effect depends only on its procedure number and the call's source
   (C31's table, row 3; C31, point 3): an identity a reset might carry
   is unauthenticated and can be no evidence (C24, point 7; N5, point 2).
   They are bounded by the message cap (5.2) and otherwise not decoded,
   so a reset whose layout IronAFS has not yet seen still acts.
5. **Probe, WhoAreYou and TellMeAboutYourself** carry no arguments IronAFS
   reads `[OWN]`; whether they carry any is MISSING (Q1). Any argument
   bytes are bounded by the message cap and not interpreted.
6. **ProbeUuid's argument** is a UUID, by the procedure's name only
   `[K1 rx/RXAFSCB.txt: UNVERIFIED]`; its encoding is MISSING (Q1, Q2).

#### 5.1.4 Time fields

The service reads one time field. #82 owns the wire time-field table and
takes this row (C38, point 2).

| Field | Direction | Width | Signedness | Epoch | Boundary and refusal |
|---|---|---|---|---|---|
| a promise's expiry, in a fileserver's reply (5.1.3, point 2; WT3) | in | w1, one 32-bit word in the three-word record ([VL/FS §12.1, L6](vl-fs-read.md#121-observed-behaviour), OBSERVED) | MISSING (Q1) | Fits a span in whole seconds for the CB4 forms and sample bounds `[CB4 §12.1: OBSERVED]`. Exact expiry remains open (Q1). | `[OWN]`: a value that converts to a lifetime of 0 or less grants no promise; a lifetime above `cb.promise.lifetime_max` is cut to it; the lifetime is counted from when the request was sent, on the boot clock `[ADR 0004 C26.2: Working]`. A value the conversion cannot represent grants no promise |

For the combined trial’s span and cap, see
[ADR 0022 gate 2](../adr/0022-kept-directory-names.md#gates).

The promise records inside a break (5.1.3, point 1) carry the same
field; it is not read.

### 5.2 Caps

Each cap is IronAFS's own `[OWN]`, with its reason, in the columns of
[xdr.md](xdr.md), 5.2, point 5. "Declared bound" is MISSING for every
field: no admissible document states one. The capture-backed revision
records each declared bound found by observation and lowers a cap that
exceeds it (xdr.md, 5.2, point 4).

| Cap name | Field | Kind | Declared bound | Cap | Direction | Memory budget | Secret | Why |
|---|---|---|---|---|---|---|---|---|
| `cb.callback.request` | message | message | MISSING | 65 536 bytes | in | 65 536 bytes | | the most Rx delivers for this service (`cb.request_max`); a larger break is an overload (5.6, point 9, rows O1 to O3) |
| `cb.callback.request.fids` | file ids | array | MISSING | 32 760 bytes | in | — | | half of the message less the number and two count words (65 524 bytes), rounded down to a multiple of 4 |
| `cb.callback.request.promises` | promise records | array | MISSING | 32 760 bytes | in | — | | as the file ids; decoded for bounds only (5.1.3, point 1) |
| `cb.ext_callback.request` | message | message | MISSING | 65 536 bytes | in | 0 bytes | | as `cb.callback.request`; not decoded until its layout is captured (5.1.2, note 2) |
| `cb.init_state.request` | message (each of the three resets) | message | MISSING | 4 096 bytes | in | 0 bytes | | the arguments are not decoded (5.1.3, point 4); 4 KiB is far above a number, an identity and an address list |
| `cb.identity.request` | message (each identity-class call) | message | MISSING | 256 bytes | in | 64 bytes | | a number and at most one UUID |
| `cb.identity.reply` | message (each identity-class reply) | message | MISSING | 1 024 bytes | out | — | | 65538 is exactly 440 octets (5.5, points 3 and 4). Wider identity layouts still wait for Q1 |

Other limits `[OWN]`:

| Name | Value | Applies to | Why |
|---|---|---|---|
| `cb.request_max` | 65 536 bytes | the request cap the service registers with Rx | `rx.in.request_ceiling` ([rx.md](rx.md), 5.2). Overload advances every affected key (rows O1 to O3). The largest break is MISSING (Q1) |
| `cb.reply_max` | 1 024 bytes | the reply cap the service registers with Rx | the largest reply is `cb.identity.reply`; a small reply cap leaves Rx's per-peer budget to requests |
| `cb.rate.key_units` | 4 096 work units per second | the rate at which one server key's break-class calls are processed at once; identity-class calls are not charged (5.6, point 8) | charge at least one unit per file id and cell, with bounded index and notification work (5.4, point 6); the genuine rate of a server's breaks is MISSING (Q4) |
| `cb.rate.key_burst` | 8 192 work units | the bucket size for one server key | holds one break at `cb.callback.request`'s largest from a source whose servers are in one cell (2 731 units if a file id is 12 bytes) with room for more; a largest break looked up in four or more cells (1 + 2 730 × 4 = 10 921 units; three cells is 8 191, within the burst), rare, passes the burst and goes to the over-limit path (row B3), which covers it with a server-wide advance and never discards it |
| `cb.rate.total_units` | 32 768 work units per second, burst 65 536 | all break-class calls from known servers together | bounds the callback thread's time per second, so breaks from one server cannot starve the others or the service's other work |
| `cb.unmatched.table_entries` | 256 sources | the per-source table for sources that match no known server | a fixed table, as Rx's drop table ([rx.md](rx.md), 5.9, point 4); one aggregate entry beyond it |
| `cb.unmatched.units` | 1 024 work units per second per source, burst 4 096; 4 096 per second in total, burst 8 192 | per-file breaks from sources that match no known server (B2, including X2 when it uses B2) | caps per-file work. Beyond it, use B4. Calls handled as B4 charge no units |
| `cb.refuse.table_entries` | 256 sources | the per-source table for refusals | a fixed table; one aggregate entry beyond it |
| `cb.refuse.rate` | 10 aborts per second per source, burst 20; 100 per second in total, burst 200 | the unsupported-operation aborts the service sends (5.7, point 1) | a refusal is 32 bytes, no larger than the smallest request that can carry a procedure number, so it is no amplifier; the rate makes the client a negligible reflector even then |
| `cb.fair_batch` | 16 calls | break-class calls the callback thread takes before it takes one waiting identity-class call (5.6, point 14) | a break flood cannot starve identity replies, while breaks keep almost all of the thread |
| `cb.advance_interval` | 1 s | the least time between two advance ticks (5.6, point 7) | bounds how often a sustained flood can move any one suspect epoch, and so how often it can fence a validation in flight (5.6, point 7); a reset or over-limit call waits at most this long for the advance before reply or discard |
| `cb.promise.lifetime_max` | 7 200 s | the longest promise lifetime the client relies on | a hostile server's expiry can be any value; cutting a promise only lowers trust (C24); a genuine promise longer than two hours costs one revalidation |
| `cb.report_interval` | 60 s | how often the service hands its counts to the event catalogue | one summary event per interval, never one per call (5.9) |
| `cb.key_idle` | 1 980 s | how long a callback state record outlives its last promise and its server's last live connection (5.6, point 10) | `rx`'s identity reservation window R ([rx.md](rx.md), 5.2), so a key never retires while a reply to one of its calls can still arrive |

Derived bounds:

- **Records per call.** The service keeps at most one fixed-size record
  per live incoming call Rx holds for it (5.6, point 7): at most
  (`rx.in.total_bytes` − `rx.in.held_bytes`) ÷ `rx.in.call_charge` =
  15 360 ([rx.md](rx.md), 5.2). Its queues hold only those records, so
  they are bounded by Rx's bytes (C39, point 3).
- **Records per server key.** One callback state record per K, inside the
  cache's server table, whose bound is the cache's (#91).
- **Fixed tables.** `cb.unmatched.table_entries` and
  `cb.refuse.table_entries`, each fixed at start, plus their aggregate
  entries.

### 5.3 Versions

Not applicable as a format version: these are peer procedures IronAFS
does not control ([README](README.md), "Formats IronAFS does not
control"). A variant of a procedure (the three resets) is its own row in
5.1.2.

### 5.4 Decoding

A request reaches the service only whole, within `cb.request_max`, after
Rx's own checks ([rx.md](rx.md), 5.7, point 14, and 5.10). The service
then runs these checks in order; the first failure decides the outcome,
and nothing from the request is used beyond what the outcome names
`[OWN]`.

1. **Procedure number.** Fewer than 4 bytes: discarded (5.7, point 3).
   Otherwise the first 4 bytes are the number (5.1.1, point 4).
2. **Allowlist.** A number not in 5.1.2's table is refused (5.7, point
   1). Nothing after the number is read.
3. **Source.** The source address is matched to the servers it could be
   (section 4), on the receiving family, by exact address comparison
   after Rx's normalisation ([rx.md](rx.md), 5.4, point 3) `[ADR 0004
   C31.3: Working]`. The source port is not compared `[OWN]`: a port
   carries no secret, a NAT may rewrite it, and C31, point 3, matches by
   address.
4. **Message cap.** A break-class call over its message cap (5.2) goes
   to M1 if matched, or to M2 if unmatched, which goes to the tick as B4
   (5.6, point 9). An over-cap identity call is counted and discarded (I4).
5. **XDR decode**, with [xdr.md](xdr.md)'s strict rules and the caps of
   5.2, for CallBack only; the other allowlisted calls are not decoded
   past the number (5.1.3, points 4 and 5). No tolerance is declared for
   any field (xdr.md, 5.4, point 11): none has a source that shows a
   supported peer needs one. A CallBack that fails is malformed (rows M1
   and M2). Trailing bytes are a failure (xdr.md, 5.4, point 10).
6. **File ids in a break.** Look up live fence records, including
   temporary records for uncached calls, by cell, server scope, volume
   and full file id. Within that scope include every affected context
   and credential generation. A known address selects every server it
   could be and their cells. An unmatched address selects all cells and
   server scopes for the named ids (C31, row 2). A vnode of 0 or a
   matching whole-volume promise selects the volume's records instead
   `[OWN]`. CB4 observed zero vnode and uniquifier on read-only volume
   release `[CB4 §12.1: OBSERVED]`. Other cases remain open (Q1).
   A missing node does not hide a fence record. Nodes and presentations
   are used only to notify affected aliases after recording the change.
   A true fence miss counts `break_unknown_fid` and creates nothing.

   Charge at least one unit per id and cell. #91 sets the bound on
   index probes, record visits and alias-slot visits per unit before
   reuse is enabled `[OWN]`. Charge extra units before continuing. Determine coverage
   within the request's reserved work before acknowledging it. If the
   work runs out, take B3 for a known source or B4 for an unmatched
   source. Widen the binding invalidation as well (5.6, points 7 to 9;
   vfs-contract.md, 5.9, point 7).
7. **No allocation for a refused or discarded call** beyond the record
   Rx's call already has `[OWN]`: points 1 to 4 read the request in
   place.

### 5.5 Encoding

Every reply is built by the service and sent by Rx. For the first
anonymous read use rx.md 5.10, point 11. On the wider path use Rx's caps and
its unverified-source budget: at most twice the bytes received from a
peer that has not answered Rx's reachability test, and a reply that does
not fit waits for that test or ends with the call ([rx.md](rx.md), 5.10,
point 7). The service never sends a datagram itself.

1. **Break-class replies.** The first-read 213 result is empty
   `[SR4, CB1: OBSERVED]`. For the remaining procedures an empty result
   is IronAFS's reading, UNVERIFIED until a capture shows it, and
   nothing is coded from it before then (Q1; C6, point 4).
2. **Probe:** an empty result, as point 1.
3. **Identity and addresses.** The 65538 answer uses the persistent
   host UUID, stable across starts (C26, point 5) and replaced on the
   events in O42, point 5. An isolated evidence run uses a disposable
   test UUID, fixed across that run's test restarts (ADR 0015). A party
   on the path can read the UUID and link contacts. A caller that
   receives traffic at an eligible endpoint can also obtain it.
   First-contact delivery is limited by rx.md 5.10, point 11. Choose
   count 0 and disclose no interface address, netmask or MTU (O15,
   "Why"; Q5 and TC3). A server already sees the source of the call
   that invited the query `[OWN]`.

   Write exactly these 440 result octets, after the Rx header. Words and
   octets are numbered from zero. Let `u[0]` through `u[15]` be the
   UUID octets in UUID order, with the most significant octet of each
   time field first. The bytes to write are `[OWN]`. The proposed field
   meanings are an UNVERIFIED reading of CB1's `[OBSERVED]` word classes.

   | Words | Octets | Bytes to write `[OWN]` | Reading (UNVERIFIED) |
   |---|---|---|---|
   | 0 | 0–3 | `00 00 00 00` | address count |
   | 1 | 4–7 | `u[0] u[1] u[2] u[3]` | UUID word |
   | 2 | 8–11 | `00 00 u[4] u[5]` | UUID word |
   | 3 | 12–15 | `00 00 u[6] u[7]` | UUID word |
   | 4–11 | 16–47 | `00 00 00 u[w+4]` for word `w` | clock sequence, then node octets |
   | 12–43 | 48–175 | 128 zero octets | address slots |
   | 44–75 | 176–303 | 128 zero octets | netmask slots |
   | 76–107 | 304–431 | 128 zero octets | MTU slots |
   | 108 | 432–435 | `00 00 00 01` | capability word count |
   | 109 | 436–439 | `00 00 00 00` | capability word |

   Two servers of one release accepted these values at first contact on
   an IPv4 path `[CB2: OBSERVED]`. Other releases, paths and moments are
   MISSING (TC3). See 12.1, CB1 for the stock observations and Q1 for WhoAreYou's reply layout.
4. **TellMeAboutYourself's capability vector.** IronAFS sends one
   zero word, the same to every server `[OWN]` (point 3). It
   sets no bit `[ADR 0004 N21.1: Working]`. The leads describe a
   variable-length vector of 32-bit words whose first word is a bit mask,
   bit 0 its least significant bit `[K2 §3, §3.1: UNVERIFIED]`. The
   registry's client bits are error translation (0), extended callbacks
   (1) and byte-range locks (5) `[K1 cap/client.txt: UNVERIFIED]`, and
   this build implements none of them; extended callbacks and byte-range
   locks are extensions IronAFS takes only under N22 and N23. A zero word
   means the same as an absent one `[K2 §3: UNVERIFIED]`. Two
   servers accepted the specified count and zero word, within the limits
   of point 3 `[CB2: OBSERVED]`.
5. **ProbeUuid (pending):** what a client returns for its own UUID and for
   another is MISSING (Q2). Until the test cell settles it, every
   ProbeUuid call is refused with the unsupported-operation abort (5.7,
   point 1) and changes nothing `[OWN]`: a refusal reads nothing past the
   number, so no MISSING layout is decoded. The revision that settles it
   replaces this point.
6. **The unsupported-operation abort:** an Rx ABORT whose 4-byte code is
   −455 (5.7, point 1).
7. **Identity replies are built once** `[OWN]`: from the host UUID and
   the constant vector, when the service starts, and rebuilt only when the
   host UUID changes (O42, point 5). Answering one costs no allocation
   and no work that grows with the input.

### 5.6 States and ordering

The daemon uses these records and steps. The direct owner uses
5.1.1 for its receive, loss and delivery fence.

1. **The callback state record**, one per server key K `[ADR 0004 C32.1:
   Working]`, kept by the cache beside its server entry:

   | Field | Type | Written by | Meaning |
   |---|---|---|---|
   | `suspect_epoch` | `u64`, taken from one client-wide counter that only rises; a new record starts at that counter's next value, and every advance takes the next value again. The counter is changed only by one sequentially consistent atomic read-modify-write, a compare-and-swap that rises by 1 and never wraps (section 6, point 3), the only way any thread takes a value, whether it creates a record or advances one; the value is taken before the record is published or the advance is visible, so no two takers ever get the same value `[OWN]`. The field is written, at creation and at each advance, and read for a recording or a check, under the fence table's lock (point 2) `[OWN]` | this specification (points 6 to 9) | the server's break counter of C16, point 2. No value is ever used twice, by any record, so an entry recorded under a retired record can never match a later one `[OWN]` |
   | `recorded_since_advance` | `bool` | the cache, when a call records the current tuple (point 3); cleared by an advance | whether any call to the server has recorded the current suspect epoch |
   | `advance_pending` | `bool` | this specification (point 7) | an advance waits for the next tick |
   | `trust` | none, or trusted until an instant on the boot clock, with the network generation and episode count in force at the raise (#81, its 5.6, point 1) | raised only by the keepalive specification (#81, under C32, point 1); lowered here (point 11) | C32, points 1 and 3 |
   | `lowerings` | `u64`, from 0, rising by 1 at every lowering, checked (section 6); read and changed, with `trust`, only in a K step (point 11) | this specification (point 11) | the lowering count: an entry is served under trust only if its recorded lowering count equals it (point 5), so a raise of trust never covers an entry validated before a lowering (the keepalive specification, #81, its 5.6, point 7) `[OWN]` |
   | `hold` | count of live outgoing connections to the server, on any family, that fail ADR 0006 decision 1, point 9's condition | the connection layer, from each connection's `eligible` flag ([rx.md](rx.md), 5.6, point 1) | ADR 0006 D2.5 (point 12) |
   | `bucket` | the rate state of `cb.rate.key_units` | this specification (point 8) | C31, point 2 |
   | counters | fixed set (5.9) | this specification | diagnostics |

   The record is created by the first call the client sends to the server
   on that family, and retires as point 10 says. Callbacks never persist
   across a restart `[ADR 0004 C26.3: Working]`: no record survives one.
2. **The fence tuple** of an object of K, in a context, is (the
   object's break counter, its volume's break counter, `suspect_epoch` of
   K, the pause generation of K's family's socket, the resume generation,
   the context's local volume epoch for the object's volume) `[ADR 0004
   C16.2: Firm; C25.3: Working]`. The object's and volume's break
   counters are the cache's (#91), held per context and raised by rows
   B1 and B2 in every context that holds them; the suspect epoch is this
   record's; the pause generation is the driver's ([rx.md](rx.md), 5.12,
   point 5); the resume generation is the fence check's (below); the
   local volume epoch is the incarnation specification's (#78), which
   this specification only compares (point 3). The local endpoint
   generation is part of K: a rebinding makes a new K, whose record
   starts with no trust and no promise ([rx.md](rx.md), 5.12, point 7)
   `[OWN]`.
   **What is not in the tuple** `[OWN]`. The tuple is the cache's part
   of a request's ticket; the ticket adds the credential and rights
   generations and the grant, which submission checks (C16, point 3; the
   contract specification, #67). The fence table is keyed by context and
   credential generation, so a check made with the request's current
   ones after a credential change finds no record and fails, but the
   generations are not values of the tuple. A volume's records in the
   fence table, its epoch copy among them, are found by the evidence
   record's key
   ([volume-incarnation.md](volume-incarnation.md#512-the-evidence-record),
   5.1.2), with the cell's protocol identifier and the full configuration
   generation. There is no overload
   counter: C31's rate-limit row reaches the tuple through the suspect
   epoch, advanced at the tick before Rx drops what it held (point 7),
   and through the pause generation, raised before Rx stops reading what
   it cannot hold ([rx.md](rx.md), 5.10, points 5 and 6). Telling a
   binding in its own process that a value changed (C16, point 6) is the
   contract specification's (#67).
   **Values never repeat** `[OWN]`. Every break counter value, made or
   raised, is taken once from one sequence of the fence table that only
   rises, and every suspect epoch once from point 1's counter, so a
   recorded value equals a current one only if that record has existed,
   unbroken, since the tuple was recorded. A counter record the table
   evicts or does not hold reads as no value, which matches nothing, so
   the tuples recorded under it fail; eviction only ever causes a
   revalidation, never a stale serve. A sequence that runs out exhausts
   the table: every check fails and no new tuple is recorded, so no call
   is sent under it (as section 6, point 3, for the suspect epoch).
   **The fence check** is one function used both where a reply is
   installed, where an entry is served (points 3 and 4) and at in-process
   submission ([vfs-contract.md](vfs-contract.md), 5.9, point 2) `[OWN]`. It
   first compares the C37 clocks, as C32, point 5, requires, and raises
   the resume generation if the comparison shows a suspend or a jump not
   seen before; then it loads the pause generation from the driver, a
   sequentially consistent load with no lock of the driver's, and reads
   the rest of the object's current fence tuple, and compares every
   value with the recorded one. For a cached fileserver serve or a
   submission relying on one, it also fails at the service cutoff
   (section 7, point 5). A recording (point 3) takes the same clock and
   tuple reads in order before it records the tuple.
   **The fence table's lock** `[OWN, within ADR 0004 C39.4: Working]`.
   Every recording, raise and check is made under one lock of the fence
   table, and the clock comparison, the raise of the resume generation,
   the load of the pause generation and the comparison are one step
   under it, which no other caller can come between. The lock is a leaf
   in C39, point 4's order: taken after any other lock the caller holds,
   held for one operation, and no lock is taken while it is held. A
   clock sample through the clock seam, whose state the `Clock`
   implementation keeps (the seams specification, #71, its 5.3, point
   2), is not a lock of C39, point 4's order. The
   serve path and submission hold it for their check: the check needs
   the table held exclusively, so no caller can check without it. A
   break, an advance or an epoch change is recorded under it before any
   event is queued (C16, point 1), so every later check sees it. The
   comparison is edge-triggered: a
   suspend or jump raises the resume generation once, and the same check
   moves the comparison's baseline to the current clocks, so later
   checks do not raise it again (the detection rule and its baseline are
   C37's and the keepalive specification's, #81). Every install,
   including a keepalive's (point 11), and every serve runs it, so a
   call in flight across a suspend fails its fence even when no serve
   comes between.
3. **What a call records.** Every call the client sends to a server that
   can validate an entry or grant a promise (a status or data fetch, a
   bulk status, a keepalive) records, when it is sent, the fence tuple of
   each object it names (a keepalive, which names none, records K's
   three shared values), records K's `lowerings` beside it, and sets K's
   `recorded_since_advance` `[ADR 0004 C16.2: Firm]`. An entry it
   installs keeps the recorded lowering count with its recorded tuple
   `[OWN]`; a lowering never fails a fence (point 5 says what it
   changes). Its reply is installed for an object only if the fence
   check (point 2) finds that object's fence tuple unchanged, every value
   of it, when the reply is installed (for a reply that is never cached,
   every value but the local volume epoch, below); otherwise it fails its fence and C16, point 2, applies
   (discarded, retried a bounded number of times, then `Stale`, and
   never handed to the request that started it). So a break that names
   the object, or its volume, while the fetch is in flight fails the
   fetch, as a server-wide advance or a pause does. The entry it installs
   keeps the recorded tuple, and installing it never clears a break: the
   break's raised counter is already in the recorded tuple of any later
   fetch, and an earlier one fails.
   The first-read lab path uses its run-wide ticket and the location
   values of first-read-only-mount.md, 5.2 and 5.6. For the wider tuple,
   reserve object and volume fence records before sending, even with
   no node. Temporary records use the same table, keys and caps. The
   call holds them through submission or discard. They cannot be
   evicted while held. Refuse admission with `Busy` if no record fits.

   **The local volume epoch** `[OWN, under ADR 0004 C25.3: Working]`.
   - **Write path.** The incarnation specification (#78) writes a
     context's copy into the fence table in the same step, under the
     volume's lock, in which it sets, confirms or changes that context's
     epoch for the volume (its outcomes "new", "confirmed" and
     "ambiguous"), taking the table's lock inside the volume's (point
     2). A write on "confirmed" puts back a copy the table evicted while
     the evidence record lived. A changed epoch fails every tuple
     recorded under the old one, and a copy lost when the table evicts
     its volume record fails every tuple recorded under it. An evidence
     record evicted leaves its last copy in the table; the next "new"
     outcome replaces it, and a tuple recorded under the old copy fails
     once. Making the copy's record can evict another record. A write
     is refused only when the table is exhausted, and then every check
     already fails and no call is sent under a new tuple (point 2;
     section 6, point 3).
   - **A call sent with no copy** records no epoch, and its tuple fails
     its check, with one exception: the install whose own observation
     wrote or confirmed the epoch may adopt it into the recorded tuple.
     The table adopts the volume record's current epoch only if no
     record holding a copy has ever been evicted (the first such
     eviction sets a latch that refuses every later adoption), the table
     is not exhausted, and the context's volume record has the recorded
     tuple's counter value. Together these show that the context had no
     epoch for the volume when the call was sent, since every epoch it
     had was written to the table and none was lost, and that no
     ambiguity or volume break came since. They do not show which
     observation wrote the epoch adopted: an epoch can be written with
     no ambiguity and no break (an outcome "new" after the evidence
     record was evicted). So the install makes its own observation's
     write and the adoption one step under the volume's lock, with no
     other write between; the table does not check that the epoch it
     adopts is the one this install wrote (section 13, Q11). A refused
     adoption fails the fence, and C16, point 2, applies: the retry
     records the epoch the observation wrote. Once the latch is set,
     the cost is a refetch whenever a call is sent while its context
     holds no copy for the volume.
   - **A reply that is never cached** `[ADR 0004 C16.2: Firm; C20.1:
     Working]`: data from an unauthenticated call, or from a volume the
     incarnation specification leaves unrecorded, is handed only to the
     request that sent it, and its context may hold no copy. Its install
     is fenced on the other five values: the check names each value that
     changed, and a change of the local volume epoch alone does not fail
     it. No entry keeps its tuple, so no serve compares it again, and
     no later reader can reach it under any epoch. What a node
     or an open handle keeps by the lists of ADR 0016, point 3 (5.1.1,
     point 2), once that point is in force, is no such answer: it is served to
     no one and grants nothing.
4. **What the serve path compares** `[ADR 0004 C32.5: Working]`
   Before giving an answer from K, the cache runs the fence check
   (point 2) against the entry's recorded tuple. A failed check makes the entry
   suspect: it is not delivered until it is revalidated by a call that
   recorded the current tuple `[ADR 0004 C24.2: Firm]`. The comparison is
   made on every serve, never only on an event, so this tuple check
   holds however late the service handles any event.
5. **When an entry may be served,** with its recorded tuple equal to the
   current one:
   - K trusted, `hold` = 0, `lowerings` below `u64::MAX` (section 6,
     point 4), and the entry's recorded lowering count equal to K's
     current `lowerings`: while its promise is valid, and
     the credential and grants are valid (C32, point 3's branch, which
     rests on A14; 5.8);
   - otherwise (bounded revalidation, C32, point 2): only if it was
     validated within the last T seconds, by a call that recorded the
     current tuple; else it is validated before delivery.
   An entry with any other recorded tuple is suspect (point 4) in both
   branches. An entry whose recorded tuple is current but whose recorded
   lowering count is older than K's is not suspect: the mismatch of the
   count alone selects the second branch, until a call sent after the
   latest lowering revalidates it, and then the first `[OWN]`; any
   difference in the tuple makes it suspect, whatever its lowering
   count (point 4). That keeps a lowering inside C32, point 2's bounded
   revalidation (ADR 0006 D1.6) without advancing any suspect epoch (ADR
   0006 D1.5), while a later keepalive's raise cannot put an entry
   validated before a known loss of continuity back under trust with no
   further cap, which C32, point 3, forbids. Before either branch is
   chosen, the serve checks whether a raised trust has reached its end
   (point 11); that check, the fence check of point 4 and the choice of
   branch are one serve decision, one K step (point 11).
6. **An advance** of K, made in the core before any event is queued
   (C16, point 1):
   - if `recorded_since_advance` is set, `suspect_epoch` takes the next
     value of the client-wide counter (point 1), with checked arithmetic
     (section 6), and `recorded_since_advance` is cleared;
   - if it is clear, nothing changes `[OWN]`: no call has recorded the
     current epoch, so no entry was validated at it and no call in flight
     holds it; every entry of K is already suspect against it, and the
     advance would add nothing. The skip is exact, not a rate limit.
   An advance never evicts, never destroys bytes and never changes any
   other context's data (C24, points 3 and 6): it only makes entries
   suspect.
7. **The advance tick** (the policy that confirms overloads and so ends
   a pause). Work the service cannot do at once waits for the tick:
   - **Taking an `Overload` event** ([rx.md](rx.md), 5.10, point 4): the
     service takes it from Rx's event queue and sets `advance_pending` on
     every key of every server its source could be (O1). For an
     unmatched address or unknown source set it on every key of both
     families (O2, O3). Confirmation waits for the tick.
   - **A call that waits** holds its record and sets `advance_pending`
     on the keys of every server its source could be (R1, B0, B3, X1,
     M1). For B4 and every case handled as B4, set it on every key of
     both families.
   - **The tick** runs at most once per `cb.advance_interval`; it runs at
     once when work arrives and no tick ran in the last interval, and
     otherwise at the end of the interval. In order:
     1. every key with `advance_pending` is advanced (point 6), and the
        flag is cleared;
     2. only then is every `Overload` event taken since the last tick
        confirmed to Rx ([rx.md](rx.md), 5.10, point 5), so Rx may drop
        what it held;
     3. only then answer the waiting calls (5.5) or discard them as
        their rows require (5.7, point 3).
   So the tick covers every affected key before discarding or
   acknowledging the work `[ADR 0004 C31: Working, the rate-limit row]`.
   A peer ABORT while a call waits suppresses only the reply. Every
   pending advance still runs at the tick (point 9, row A1).
   A local deadline must not bypass that ordering (ADR 0015, point 6).
   Rx deadline and overload paths that can drop a break before its
   scope is suspect remain gated by Q28.
8. **The rate limit** `[ADR 0004 C31.2: Working]`. Each break-class call
   from a known server costs its work units against its key's bucket and
   the total bucket (5.2). A call whose units are available is processed
   at once (point 9). A call whose units are not is an over-limit call:
   it is not processed per file, and the keys of the servers its source
   could be wait for the tick (point 7; row B3). Identity-class calls
   are not charged, never wait for the tick and are never dropped for
   load `[OWN]`: each is answered from a prebuilt reply in O(1) (5.5,
   point 7), so none is ever more than the service can process. One from
   a source that matches no known server, or over its message cap, is
   discarded by rows I2 and I4, for what it is, not for load. Their
   only wait is their queue's (point 14), which C24 bounds. So the
   service itself never moves an epoch for a probe (C31's probe row).
   What a probe flood can still do is what any flood of packets can:
   fill Rx's per-peer or total caps. Rx then hands `Overload` events,
   and rows O1 to O3 advance the affected keys at the tick, at most once
   per `cb.advance_interval` and only if a call recorded the current
   epoch (point 6). That advance is C31's rate-limit row, which applies
   to whatever traffic reaches the cap, because Rx cannot tell a held
   probe from a held break.
   A break from a known server is so never discarded: it is either
   applied per file or covered by a server-wide advance before its reply.
   An unmatched break that names files costs units against its source's
   entry in the unmatched table (an aggregate entry once the table is
   full) and against the unmatched total. If either bucket lacks the
   units, use B4. Calls handled as B4 charge neither bucket. This
   includes B5, M2, R2 and X2 before its layout is known, regardless of
   the units available.
9. **C31's table, restated.** Each row says what is received, what it
   does, and what is sent. "Record first" means the change is made in
   the core before the reply is submitted and before any event is queued,
   and never waits on a layer `[ADR 0004 C16.1: Firm; C31.1: Working]`.
   No row raises trust, evicts anything, or retires a handle or a journal
   record `[ADR 0004 C24.3, C24.7: Firm]`.

   This table is for the wider service. B2 replies and U1 refusals to
   unmatched sources use Rx's unverified-source budget (5.5). The
   sponsored first-read path answers only the sponsor's exact endpoint
   ([rx.md](rx.md), 5.10, point 11).

   | Row | Received | Effect | Reply |
   |---|---|---|---|
   | B1 | CallBack from a known server, within the rate limit | record first: for each named file, the object's break counter rises in every context that holds it, its promise is suspended and its entry is suspect (C24, point 2); a volume read as 5.4, point 6, says: that volume's break counter rises the same way | empty result (5.5, point 1) |
   | B0 | CallBack from a known server naming no file, within the rate limit | as R1: every key of each server the source could be waits for the tick and advances there, before the reply `[ADR 0004 C31, row 3: Working]` | empty result, after the advance |
   | B2 | CallBack from a source that matches no known server, within its rate | as B1, for the named files only, in every cell (5.4, point 6) `[ADR 0004 C31, row 2; C34.6: Working]` | empty result |
   | B3 | CallBack from a known server, over the rate limit | waits for the tick: every key of the servers the source could be advances, then the reply (point 7) | empty result, after the advance |
   | B4 | a break-class call from a source that matches no known server, over its work limit or directed here by another row | counted, charges no units and sets `advance_pending` on every key of both families. The tick advances those keys (point 7) before silent discard (5.7, point 3) `[ADR 0015 point 6: Firm]` | none |
   | B5 | CallBack naming no file, from a source that matches no known server | as B4 `[ADR 0004 C31, row 3; C34.6: Working]` | none |
   | X1 | ExtendedCallBack from a known server | a plain break (N22, point 7): until its layout is captured, as B0 (the widest plain break its source allows, 5.1.2, note 2); its extension part is never used. Over the rate limit, as B3 | empty result, after the advance (5.5, point 1) |
   | X2 | ExtendedCallBack from a source that matches no known server | before its layout is known, as B4. Once known, a break naming files uses B2 within its work limit and B4 over it. A break naming no file uses B5 | as the applicable row |
   | R1 | InitCallBackState, InitCallBackState2 or InitCallBackState3 from a known server | every key of each server the source could be, on both families, waits for the tick and advances there (point 6), before the reply `[ADR 0004 C31, row 3: Working]`. A reset goes to the tick even within the rate limit `[OWN]`, so forged resets move an epoch no more often than a flood does (point 7); the tick runs at once when none ran in the last interval, so a genuine reset waits for nothing | empty result, after the advance |
   | R2 | a reset from a source that matches no known server | as B4 `[ADR 0004 C31, row 3; C34.6: Working]` | none |
   | M1 | a break-class call from a known server that is malformed (5.4, points 4 and 5) | as B3: its key waits for the tick and advances `[ADR 0004 C31.2: Working]` | none: discarded after the tick (5.7, point 3) |
   | M2 | an unmatched break-class call that fails a message check | as B4, over its message cap or not | none |
   | O1 | an `Overload` event naming a known server's address | the keys of the servers that source could be wait for the tick; the event is confirmed after they advance (point 7) | Rx's, as it holds and then drops |
   | O2 | an `Overload` event naming an address that matches no known server | as O3 | as O1 |
   | O3 | an `Overload` event whose source is unknown | every key of both families waits for the tick; confirmed after they advance | as O1 |
   | P1 | a pause, then a resume, of one family's socket | none by the service: the driver's raise of the pause generation changes the fence tuple of every key of that family before the first unread datagram (point 4); the `Pause` and `Resume` events are counted and shown in diagnostics only | none |
   | I1 | an identity-class call from a known server, within its message cap | none: counted; never raises trust, and is never authority over any data `[ADR 0004 C24.7: Firm; C31, row 5: Working]` | 5.5, points 2 to 5 |
   | I4 | an identity-class call from a known server longer than `cb.identity.request` | none: counted; no advance (5.4, point 4) | none: discarded (5.7, point 3) |
   | I2 | an identity-class call from a source that matches no known server | none: counted. The client answers identity calls only from servers it has called `[OWN]`: a server that calls them first has already been called by the client (a record exists from the first call sent, point 1), and anyone else learns nothing (O15, "Why") | none: discarded (5.7, point 3) |
   | U1 | a call to a procedure not in the allowlist | none (N21, point 2): counted by number class (5.9) | the unsupported-operation abort, at most once, within `cb.refuse.rate` and Rx's budget (5.7, point 1) |
   | A1 | a matching ABORT on an incoming call ([rx.md](rx.md), 5.9, point 6) | none here: the effects the call's row applied stand, and an advance its row left pending still runs at the tick `[ADR 0006 D1.8: Firm; D2.3: Working]` | Rx stops the reply and its retransmissions |
   | A2 | a BUSY on an incoming call | none: Rx counts it ([rx.md](rx.md), 5.9, point 8) | none |
   | E1 | an incomplete incoming request that Rx drops at its receive deadline | none here: Rx counts it (`request_expired`). It can be a lost break: 5.1.1, point 2; section 13, Q6 | none |

10. **Retirement of a record.** A record retires when, for
    `cb.key_idle`, the client has held no promise from its server on
    that key, has had no live outgoing connection to it, and has had no
    call to it in flight `[OWN]`. Its keys' `advance_pending` work runs
    first. A retired key's addresses no longer make a source match.
11. **What lowers trust** (`trust` becomes none, and `lowerings` rises
    by one before the core queues any notification, C16, point 1, whatever
    `trust` was before), and nothing else does:
    - a reply to the client's own call that shows the server reset the
      client's callback state (C32, point 3): trust becomes none and every
      key of the server advances, at once. Which reply shows it is MISSING
      (Q1, TC2); until then no reply is read as one, which is safe only
      because no reply grants a promise yet (5.1.3, point 2);
    - a file break (rows B1 and B2) ends trust for no key: it suspends the
      files it names, and C32, point 3's "a break ... ends that" is that
      suspension, not a server-wide change `[OWN]`;
    - an advance at the tick (point 7) or after a service gap (7,
      point 5) leaves `trust` unchanged: every entry of the key is
      suspect against the new tuple, which is stronger;
    - a call outcome that shows a loss of callback continuity `[ADR 0004
      C32.3: Working]`: in this version, every call to the server on K
      that failed by the keepalive specification's split (#81, its 5.6,
      point 8). The core lowers trust in its K step before reporting a
      settled failure, including `Aborted`. An eligible
      `AbortHint` or `AbortReceived` lowers trust when taken: Rx queues an
      eligible `AbortReceived` only when a local outcome overrides
      `Aborted` ([rx.md](rx.md), 5.9, point 1). An ineligible ABORT
      changes only counters `[ADR 0006 D1.6, D1.9: Firm; D2.5: Working]`.
      Which codes a server uses to report a
      lost callback is A14's question; until the test cell answers it,
      every failure counts (section 13, Q7);
    - an ABORT never advances a suspect epoch `[ADR 0006 D1.5: Firm]`:
      it moves trust to none, and raises `lowerings`, only;
    - a raised trust reaching its end without renewal: the boot clock
      passes its instant (C32, point 4), the network generation changes
      (C32, point 1, "since the last network change"), or a clock
      episode ends it (#81, its 5.6, point 7). It is applied at
      the first check that sees it; every serve of an entry of K, every
      keepalive send to K and every handling of a keepalive's outcome
      checks it first `[OWN]`: a lapse may hide a dropped break, so it
      needs entries revalidated as any other lowering does.
    Trust is raised only as #81 specifies under C32, point 1, by a
    keepalive call whose recorded tuple is still K's current fence tuple,
    and whose recorded lowering count is still K's `lowerings`, when its
    reply arrives (point 3) `[OWN]`: a keepalive sent before the latest
    pause-generation raise of K's family, before K's latest advance, or
    before K's latest lowering, raises nothing, because a break from that
    server may have been dropped, or a loss shown, in between. A raise
    never lowers `lowerings`, and covers only entries whose recorded
    lowering count is the current one (point 5).
    **The K step** `[OWN]`. Every lowering, every end, every raise, a
    call's recording when it is sent (point 3: its fence tuple and K's
    `lowerings`), and a serve's decision (points 4 and 5: any end that
    is due, the fence check, and the read of `trust`, `hold` and
    `lowerings` that chooses the branch) is one step over K's record,
    under its lock at the server level of C39, point 4's order, with no
    RPC wait, disk write or kernel notification under it: the keepalive
    specification's 5.6, point 10. A K step that records or checks a
    fence tuple takes the fence table's lock inside K's, last, as
    point 2's leaf, and holds both until the step ends. So a call
    records its tuple and K's `lowerings` together, before it is handed
    to the transport, and a lowering is wholly before or wholly after
    that recording; a serve's fence check and its choice of branch see
    one state of K and of the table, so no advance, lowering or raise
    falls between them. A serve reads the pause generation once, inside
    its K step (point 2's load): a pause Rx makes after that read takes
    effect at the next serve, since this serve's choice was made on one
    state; and a lowering is wholly before or wholly
    after a raise, never between its checks and its write.
12. **The hold and its exit** `[ADR 0006 D2.5: Working]`.
    - While `hold` > 0 on any key of the server, every key of the server
      is served as bounded revalidation (point 5), whatever `trust`
      says, with or without packets on the ineligible connection.
    - When `hold` falls to 0, every key of the server is advanced at once
      (point 6; not at the tick), before the event that ended the hold
      is reported. Every entry validated before or during the hold then
      has a recorded tuple older than the current one, so it is suspect
      until revalidated by a call sent after the hold ended (point 4). A
      reply to a call sent before the hold ended, on any connection,
      arrives with an older recorded tuple and fails its fence (point 3),
      so its promise is never installed; its retry is a call sent after
      the hold ended. Neither a keepalive reply nor the end of the hold
      restores an entry.
    - For the exit's advance, `recorded_since_advance` is treated as set
      `[OWN]`, so the advance is never skipped: the hold's promise rests
      on that advance being unconditional, and one extra advance costs
      nothing.
    Under [rx.md](rx.md), 5.6, point 1, every outgoing connection is
    eligible, so `hold` is 0 in production; a fixture connection makes it
    positive in tests (10.5, C13).
13. **Order of the service's steps** for one call, from Rx's delivery:
    run 5.4's checks, record the row's effect, then answer or discard.
    For work that waits for the tick (point 7), advance before answer,
    discard or confirmation.
    A call end leaves recorded effects and pending advances in force (A1).
14. **Queues.** The service sorts Rx's deliveries, by procedure number
    and source in O(1), into three FIFO queues of fixed-size call records:
    break-class calls; identity-class calls from known servers; and all
    others (refusals and discards) `[OWN]`. The callback thread takes:
    - from the break-class queue first, except that after every
      `cb.fair_batch` break-class calls it takes one identity-class call
      if one waits;
    - from the identity-class queue when the break-class queue is empty;
    - from the third queue only when both others are empty.
    So a refusal or diagnostic flood never delays a break or a probe, a
    break flood delays a probe by at most `cb.fair_batch` breaks' work per
    identity call ahead of it, and each identity call ahead costs O(1). A
    refused call starved by the others holds only its Rx charge, until
    `rx.in.reply_deadline` ends it ([rx.md](rx.md), 5.7, point 14). All
    three queues are bounded by Rx's live incoming calls (5.2, "Derived
    bounds"). Rx's own events (`Overload`, `Pause`, `Resume`,
    `AbortReceived`, `AbortHint`) are taken before any queue. **The tick**
    (point 7) runs as one step on the callback thread: no event is taken
    and no call is processed between its advance, its confirmations and
    its answers.

### 5.7 What is refused, and what is discarded

For the first-read evidence path use the table in 5.1.1, point 2. The
wider service uses the following rules.

1. **The unsupported-operation abort.** A call whose procedure number is
   not in the allowlist (5.1.2) is refused with an Rx ABORT carrying the
   code −455 `[OWN]` `[ADR 0004 N21.2, O15.4: Working]`. The registry
   lists −455 as the rxgen error "unknown opcode" `[K1 errors.html,
   "rxgen error codes": UNVERIFIED]`, and the capabilities draft says a
   caller learns that a peer lacks a procedure from that error `[K2
   §1.2: UNVERIFIED]`: two leads that agree, neither allowlisted (Q3).
   Each refused call costs, once, one token from the source's entry in
   the refusal table and from the refusal total (`cb.refuse.rate`).
   Without a token, the call is discarded instead (point 3) and counted
   (`refuse_suppressed`). Rx sends the ABORT at most once, as the call
   ends, and only if the peer is verified or the connection's
   unverified-source budget still holds its 32 bytes ([rx.md](rx.md),
   5.7, point 15): the request earns enough for it, but an ACK may have
   spent that. The token is spent either way. A refusal reads nothing
   past the number and changes no state but counters (N21, point 2).
2. **What Rx drops** before the service: 5.1.1, point 3. Those packets
   and calls get no reply at all (O15, point 3).
3. **Discarded without a reply.** Discard a call with no procedure
   number, in a discard row of 5.6, point 9, or over `cb.refuse.rate`
   `[ADR 0004 O15.4: Working]`. A waiting call is discarded only after
   the advance tick (5.6, point 7). A refusal given to Rx sends
   an ABORT whenever Rx's budget allows one, and Rx has no other action
   that ends a call at once (section 13, Q8). Until it has, the service
   submits no reply. Rx ends the call at `rx.in.reply_deadline` and releases
   its reply charge. Release the request charge as Rx 5.10, point 2 says.
4. **Required traffic under diagnostic load** `[ADR 0004 O15.5:
   Working]`. Diagnostic refusals and discards never take work units
   from the break buckets, never enter the break-class queue, and never use a
   break's reply: Rx's budget is per connection, so a refusal sent to one
   peer takes nothing from another's. What a diagnostic flood from one
   source can take is that source's own Rx budget and one source's
   refusal tokens; a flood from many sources can reach Rx's total, and
   then the overload path (5.6, point 9, rows O1 to O3) moves the
   affected servers' epochs before anything of theirs is dropped.

### 5.8 Assumption A14: what the sources say

ADR 0004 asks this specification to state, labelled, what the sources say
on A14 (C32, point 3; A14, "Settled by").

1. **No registered source states A14**, and none refutes it.
   - The extended-callback draft says a promise holds until its expiry or
     a break, and that on a break the client must treat what it cached of
     the file as unknown `[K3 §3.1: UNVERIFIED]`. It says nothing of what
     a server does with a break it cannot deliver.
   - The capabilities draft says a fileserver can reset the callback state
     it shares with a client through the three reset procedures
     `[K2 §6.1: UNVERIFIED]`. That is a way for a server to tell the
     client of a loss; it does not say a server uses it after a failed
     delivery, or when.
   - The Rx draft says nothing of callbacks (X1 has no callback section;
     its "RPC Layer" heading describes calls in general).
   So A14 stays an assumption: UNVERIFIED. The specification gate does
   not refute it, so C32, point 3's uncapped branch is not reopened by
   this specification. It rests on the test-cell test that A14's
   "Settled by" names (every retransmission of a break dropped while
   keepalives succeed), which is planned with the test cell (#47) and is
   this specification's test-cell case TC2 (10.5).

   In one anonymous run, CB3 (12.1) observed answered calls after dropped
   breaks without a reset or abort. A14 remains open pending TC2 (13, Q1).
   The uncapped branch stays closed.
2. **What bounds the uncapped branch meanwhile** `[OWN]`: a promise is
   relied on only until its expiry, cut to `cb.promise.lifetime_max`
   (5.1.4); a reset or any failed call to the server ends trust, and
   entries validated before it are not served under trust again until
   revalidated (5.6, points 5 and 11); and the serve path's fence tuple catches every drop Rx or
   the kernel makes while the client is overloaded (5.6, points 4 and 9).
   None of these is the revalidation cap C32, point 3, names for a
   refuted A14; that cap is a project decision if TC2 refutes A14.
3. **If TC2 refutes A14**, C32, point 3's uncapped branch does not ship
   (C32, point 3): 5.6, point 5's first branch is removed, and C32 is
   reopened by an ADR change, not by this specification.

### 5.9 Counters and events

The service emits through the event catalogue (ADR 0004, O1) and shows
its state in diagnostics (O12). It writes no log line per call.
Catalogue ids are assigned in the catalogue, not here `[OWN]`. No event
carries a byte of a request other than its procedure number, a file id
of a break, or the host UUID.

- **Counters**, per server key for known servers, per table entry for
  other sources, and in aggregate: breaks applied (B1, B2) and the file
  ids they named; volumes broken; `break_unknown_fid`; resets (R1, R2);
  over-limit calls (B3, B4); breaks discarded after the tick (B4, M2);
  empty breaks (B0, B5);
  extended callbacks (X1, X2); malformed calls (M1, M2); overloads taken
  and confirmed, by row (O1 to O3); advances made and advances skipped
  (5.6, point 6); ticks; identity calls answered and discarded (I1, I2,
  I4); refusals given to Rx and `refuse_suppressed`, by number class
  (diagnostic, extension, reserved, unassigned); trust lowered, by
  cause, the lapse included (5.6, point 11); hold entered and ended.
- **Events:** one `CallbackSummary` per `cb.report_interval` with the
  counts since the last, if any is non-zero; one `CallbackHold` when a
  server's hold starts and when it ends; one `CallbackAdvance` per key
  per interval at most, naming the rows that caused its advances. Each
  is a fixed-size record; the count of keys bounds them (C39, point 3).
- **Status** (`afs status`, C32, point 6): per known server and family,
  `trust`, `hold`, the time of the last advance and its cause, and the
  time of the last lowering and its cause.

## 6. Arithmetic

Every value read from a request is untrusted (coding standards rule 2).

1. **Work units.** 1 plus the count of file ids times the count of cells
   they are looked up in (5.4, point 6), in checked `u64` arithmetic; the
   count is already bounded by the array's cap (xdr.md, 5.2, point 6) and
   the cells by the configuration, so the result fits, and an overflow
   is treated as over every bucket.
2. **Buckets.** Each bucket holds a `u64` count of units and refills by
   the elapsed monotonic time times its rate, in checked arithmetic,
   capped at its burst; an overflow is treated as a full bucket.
3. **`suspect_epoch`** takes the client-wide counter's next value by one
   sequentially consistent atomic read-modify-write (5.6, point 1), a
   compare-and-swap that rises by 1 and refuses to pass `u64::MAX`: each
   value from 1 to `u64::MAX` is taken once, and every take after the
   last returns no value. Then no new record
   is created, so no call to a server without a record is started: the
   client returns `EpochExhausted`, an outcome of this specification,
   before Rx is asked for anything, so nothing is sent; the operation
   that wanted the call fails with C46, point 1's "unreachable", the cause
   in the side channel `[OWN]`. For an advance: the key is served as if every entry were suspect for
   every serve, and the record is retired at the next opportunity
   `[OWN]`. Even at the most the ticks allow for every key together, this
   takes far longer than any daemon runs, so it is a guard, not a case.
4. **`lowerings`** rises by one with checked arithmetic; at `u64::MAX`
   the key is served as if it were never trusted (5.6, point 5, takes
   its first branch only below that value), and the record is
   retired at the next opportunity `[OWN]`, as for an exhausted epoch
   (point 3). It is a guard, not a case: one lowering per call outcome
   or ABORT event cannot reach it in any daemon's life.
5. **Promise lifetime.** The expiry is converted by #82's table into a
   64-bit duration (C38, point 4), then cut to
   `cb.promise.lifetime_max` and added to the send instant on the boot
   clock with C37's checked instant arithmetic; a sum that cannot be
   represented grants no promise (5.1.4).
6. **Tick timing** uses the monotonic clock's checked instant arithmetic
   (C37); a tick whose next time cannot be represented runs at once.

## 7. Errors and failure

1. **No outcome is an error to the peer** except the refusal (5.7, point
   1). A silent discard is counted (5.7, point 3; O15, point 4).
2. **No panic** is reachable from any request, any sequence of requests,
   or any order of Rx's events (coding standards rule 1). A field that
   fails a check ends that call's processing at that check (5.4).
3. **Fail towards suspicion.** Advance rows cover their keys before
   local discard, reply or confirmation (5.6, points 7 and 9; ADR 0015,
   point 6). Rx losses without a service event still need coverage
   (5.1.1, point 2; [rx.md](rx.md), Q28).
4. **State left behind.** A call's record is freed when its call ends;
   its key's pending advance is not, until the tick runs it (5.6, point
   7).
5. **Callback service stops or cannot go on** `[OWN]`. The callback
   loop in the daemon publishes a `Stamp` when ready and at the end of
   the first turn
   at or after each 250 ms boot-clock deadline. Wake at the deadline
   even when idle. For cached fileserver serves and submissions relying
   on one (5.6, point 2), compare the last stamp with a fresh
   `Clock::sample` under the fence table lock. The check fails while the
   loop is not ready, the sample fails, `Stamp.doubt.boot` is higher
   than in the last stamp, or the stamp is at least 1 s old on the
   boot clock (including suspend). Only a known stop latches the cutoff
   for the admission period, immediately under the same lock.

   Before publishing, the loop checks ingress and runs any due advance.
   It takes a fresh sample under the fence table lock. If there is no
   previous stamp, boot doubt rose or the last stamp is at least 1 s
   old, advance every key of both families (5.6, point 6) under that
   lock before publishing. A failed sample leaves the last stamp in
   place. Entries from before the advance stay suspect until
   revalidated. Pending answers and confirmations still require their
   effects. Out-of-process bindings stay gated on
   [vfs-contract.md](vfs-contract.md) Q9 for this cutoff.
   ADR 0015 row 2 stays closed until D proves the cutoff and bounded
   closing. For the evidence program of 5.1.1, point 2 it is met only as ADR
   0015, "Prerequisites" says, on the closing of [seams](seams-and-scheduling.md#54-the-rpc-interface),
   points 4 and 5. The lab mount shows the cutoff and bounded closing on
   its own revision, including at its binding and while idle, under its
   paragraphs in ADR 0015 and first-read-only-mount.md, 5.11.
6. **`EpochExhausted`**, this specification's one local outcome: the
   client-wide counter can give no value (section 6, point 3), so a call
   to a server without a record is not started and nothing is sent. The
   operation fails with C46, point 1's "unreachable".

## 8. Security

Who can call the service: any host that can send UDP to the client's
port, with any source address it can forge (off the path) or with the
real address of a fileserver it controls; and anyone on the path, who
sees the calls (ADR 0004, O23; ADR 0006, "Context"). For the callback
port, [ADR 0015](../adr/0015-callback-admission.md) partly supersedes O23:
its residuals for a network attacker, a hostile fileserver and another
local user hold where this section differs.

| Threat | What stops it |
|---|---|
| Making stale data look fresh with a forged probe, reply or identity call | nothing the service receives raises trust (5.6, point 9, row I1, and point 11; C24, point 7) |
| Destroying cached data or pending writes with forged breaks | a break only suspends, revokes grants and marks entries suspect; nothing is evicted, no handle or journal record is retired (5.6, point 9; C24, points 3 and 6) |
| Hiding a genuine break by flooding | B3 and B4 cover over-limit breaks before reply or discard. O1 to O3 advance affected epochs before Rx drops held datagrams. A pause fences its family before Rx stops reading (P1). Rx losses without an event wait for Q28 |
| Forcing repeated revalidation by a sustained flood that names one known server | not stopped; bounded: that server's epoch moves at most once per `cb.advance_interval`, and only if a call recorded the current epoch (5.6, points 6 and 7), so a validation fails its fence only when a tick falls inside its round trip; C16, point 2's retries are bounded (10.5, C8). Other servers are unaffected |
| Keeping one file's fetches failing their fence with forged breaks that name it, from its server's address | not stopped; bounded only by the server key's bucket (`cb.rate.key_units`): within it, each break raises the file's break counter at once, as C16, point 2, and C31, point 1, require, so a fetch of that file in flight fails its fence and C16, point 2's bounded retries can end in `Stale`. The attacker must know the server's address, the client's port and the file id. A forged break can cost refetches, and here a failed read of that file; it never serves stale data and never destroys anything (section 13, Q10) |
| The same, from the attacker's own address | within the unmatched budget, a break covers the named objects or volumes (B2). Over that budget, B4 can fence entries and in-flight reads across both families. B5, M2, R2 and pre-layout X2 do the same without charging units or drawing a reply |
| Forcing global revalidation | any host that can reach the port can force every entry to be rechecked once per `cb.advance_interval` through B4, B5, M2, R2 or pre-layout X2, and gets no reply. O2 and O3 use the same tick. Confirmations, and so resumes, happen only at ticks, so a family's pause generation rises at most twice per interval (5.6, points 6 and 7) |
| Using the client as a reflector or amplifier | every reply goes through Rx's unverified-source budget (5.5); a refusal is 32 bytes and rate-limited per source and in total (5.7, point 1); identity calls from sources that match no known server get nothing (row I2) |
| Forcing revalidation with forged probes | the service moves no epoch for a probe (5.6, point 8). A probe flood that fills Rx's caps is an overload like any other, and moves the affected keys at most once per `cb.advance_interval`, only if a call recorded the current epoch (rows O1 to O3; 5.6, points 6 and 7): the same bound as section 8's other floods |
| Spending the client's time and bandwidth on probes | not capped by the service: each answer is O(1), prebuilt and allocation-free, and the identity queue is served after breaks (5.6, point 14). To a peer Rx has not verified, replies are at most twice the bytes received ([rx.md](rx.md), 5.10, point 7); a peer that answers Rx's reachability test (a real host at that address, such as a hostile server) can draw replies at its own rate, bounded only by Rx's caps and the callback thread. Neither changes trust, epochs or data |
| Serving data cached before a sleep or a clock jump | the serve path compares the C37 clocks first and raises the resume generation, which is in every fence tuple (5.6, points 2 and 4; C32, point 5). After a service gap, every key advances before cached serves resume (7, point 5) |
| Reusing an old entry after its record retired and a new one was made | suspect epochs come from one client-wide counter that never repeats a value (5.6, point 1) |
| Learning the client's state remotely | diagnostic procedures are refused like any unknown number (5.1.2, note 4); identity replies carry the host UUID, no address and no capability bit, and only to known servers (5.5, points 3 and 4) |
| Steering the client by its capability reply | the reply is constant and the same to every server (5.5, point 4; N21, point 1) |
| Exhausting memory | Rx's per-peer and total caps bound every request; the service keeps one fixed record per live call, fixed tables and fields of records the cache already holds (5.2) |
| Starving breaks with diagnostic calls | separate buckets, queues and budgets; refusals and identity answers cost O(1) (5.6, point 14; 5.7, point 4) |
| Forged extended callbacks or extension calls | an extended callback is only a plain break and its extension part is never used (N22, point 7). Before its layout is known, X1 costs at most a server-wide advance per tick and X2 follows B4 and draws no reply. Other extension calls are refused before any argument is read. Nothing advertised invites them (5.1.2, notes 2 and 4; N22) |
| An ABORT on the client's reply undoing a break | effects are recorded before the reply and stand (row A1; ADR 0006 D1.8) |
| A forged ABORT lowering trust through an outgoing call | only on an eligible connection, and only to bounded revalidation, never an epoch advance (5.6, point 11; ADR 0006 D1.5, D1.6) |
| A reset or break from a NAT64 translator's unmatched address | a break suspends the files it names (B2) or goes to the tick for silent discard when over a limit (B4). R2, B5, M2 and pre-layout X2 follow B4. A real server's reset from an unmatched address gets no answer. TC5 measures whether a supported server then stalls a call. ADR 0015 row 4 stays closed for that path pending TC5 |
| A keepalive reply putting an entry back under trust after a failed call or an ABORT showed a possible loss | an entry is served under trust only if its recorded lowering count is K's current one, so it is revalidated first (5.6, points 5 and 11); no suspect epoch moves for an ABORT (ADR 0006 D1.5) |
| A server that drops the client's callbacks without telling it | A14's residual (5.8); bounded meanwhile by the promise's cut expiry and 5.6, point 11 |
| Crashing the daemon | no panic, checked arithmetic (sections 6 and 7); fuzz targets (10.4) |

## 9. How the invariants are kept

| Invariant (section 1) | Kept by | Test that fails if it is broken |
|---|---|---|
| Constraint 4: no panics, checked arithmetic, byte limits | 5.2; 5.4; section 6; 7, point 2 | fuzz targets (10.4); reject corpus (10.3) |
| C6, points 1 and 4; N31, points 1 and 2 | CB1 records 65538 word classes in two same-configuration samples. Field meanings are an UNVERIFIED reading. CB2 shows count 0 and the zero capability word accepted at first contact by one release on one IPv4 path. Other cases are MISSING (TC3) | review of this specification; G4, TC3 and the capture-backed revision (Q1) |
| C16, point 1: record first | 5.6, points 9 and 13 | C2 |
| C16, point 2: fence on the object's, volume's and server's break counters | 5.6, points 2 and 3 | C2, C7, C13, C23 |
| C16, point 3: the credential and rights generations are the ticket's, checked at submission | 5.6, point 2 ("What is not in the tuple") | the contract specification's (#67) |
| C25, point 3: fetches in flight fenced by a new local epoch | 5.6, points 2 and 3 (the local volume epoch) | C25 |
| C39, point 4: lock order; no lock across a wait | 5.6, point 2 (the fence table's lock, a leaf; the check needs the table held exclusively, which the compiler enforces) | none yet: no test exercises the lock order (10.6) |
| C24, points 2, 3 and 6: weak evidence only suspends | 5.6, point 9 | C2, C3, C4 |
| C24, point 7, and C31, row 5: nothing received raises trust; a probe is never authority over any data | 5.6, point 8 and point 9 (rows I1, I2, I4) and point 11 | C11 |
| C26, points 2 and 3: expiry from send; no persistence | 5.1.4; 5.6, point 1 | C16 |
| C30, point 1, and C34, point 2: both families, port 7001 | 5.1.1, point 2 | C1 |
| C31, rows 1 to 3 | 5.6, point 9 (B0 to B2, B5, R1, R2, X1, X2) | C2, C3, C4, C19, C21 |
| C31, rate-limit row, and point 2 | 5.6, points 7 to 9. Rx gaps wait for Q28 | C4, C5, C6, C15, C21 |
| ADR 0015, point 6: suspicion before a break or reset is answered or dropped for a limit | 5.6, points 7 to 9; 7, point 3; Rx gaps wait for Q28 | C3, C4, C5, C6, C15, C19, C21 |
| ADR 0015, row 2: bounded cutoff when the service stops or cannot go on | 5.6, point 2; 7, point 5 | C29; gate proof by D, and for the evidence program and lab mount as 7, point 5 says |
| C31, point 1: counters before reply, never waiting on a layer | 5.6, point 13 | C2 |
| C31, point 3: source matched by address | 5.4, point 3 | C3 |
| C31, point 4, and O15, point 2: closed allowlist | 5.1.2; 5.7, point 1 | C1, C19 |
| C32, point 5 (the clocks compared on every serve), and Rx's pause fence | 5.6, points 2 and 4 (the resume and pause generations) | C7, C22 |
| C32, point 3, and ADR 0006 D2.5: trust lowered only as allowed | 5.6, point 11 | C14 |
| C32, point 3, and ADR 0006 D1.5 and D1.6: a known loss ends serving under trust until revalidation, with no epoch advanced for an ABORT | 5.6, points 3, 5 and 11 (the lowering count) | C26 |
| ADR 0006 D2.5: the hold and its exit | 5.6, point 12 | C13 |
| ADR 0006 D1.8 and D2.3: ABORT and BUSY on an incoming call | 5.6, point 9 (A1, A2) | C12 |
| C34, point 6: unattributable sources | 5.6, point 9 (B2, B4, B5, M2, R2, X2, O2) | C3, C5, C6, C9, C15, C19, C21 |
| C39, point 3: queues bounded in bytes | 5.2; 5.6, point 14 | C18, C24 |
| C46, point 3: codes classified by procedure and server | 5.6, point 11 (loss signals per server); 5.7, point 1 (the service's one code) | C14 |
| O15, points 1, 3, 4 and 5 | 5.1.1, point 3; 5.7 | C1, C10, C19, C20 |
| N5, points 2 and 3: hints only lower | 5.6, points 9 and 11 | C11, C14 |
| N21, points 1 and 2 | 5.5, point 4; 5.7, point 1 | C11, C19 |
| N22, points 1 and 7: no extension without rxgk; an unprotected extended callback is a plain break | 5.1.2, notes 2 and 4; 5.5, point 4; rows X1 and X2 | C19 |
| N29: kinds map to grants, independent of data version | 5.6, point 9 and the registry below | C2, C17 |
| A14: stated, labelled | 5.8 | TC2 (test cell) |

**N29's registry, for the kinds this version knows** `[ADR 0004 N29:
Working]`. Each kind revokes every grant minted under a promise in its
scope (C23, point 3), in every context, whatever the data version:

| Kind | Scope | From |
|---|---|---|
| file break | the named objects | rows B1, B2 |
| volume break | every object of the volume | 5.4, point 6 |
| server advance | every object whose entry recorded an affected key | the advance tick (5.6, point 7), the hold's exit (5.6, point 12) and recovery from a service gap (7, point 5) |
| fence change | every object of every server on one family | row P1 |

## 10. Tests

The callback service is in `ironafs-client` and its request types and
codecs in `ironafs-proto` (ADR 0004, C4, points 1 and 2); the callback
state record and the serve-path comparison are in `ironafs-cache`. Test
paths follow coding standards rules 15 and 20. Behaviour tests run in the
simulator (ADR 0004, C3, point 6) with a seeded `Rng` and clock, against
Rx's machine; each has a positive control, so it fails if the service
does nothing. Values are IronAFS's own `[OWN]`.

### 10.1 Golden vectors

In `crates/ironafs-proto/tests/it/callback_golden.rs`, derived by hand
from [xdr.md](xdr.md), 5.1 (a 32-bit integer is 4 bytes, most significant
first), with the derivation beside each vector. G1 to G3 fix IronAFS's
encoding of numbers (5.1.2). G4 fixes IronAFS's proposed 65538 answer
(5.5, points 3 and 4). CB1 records word classes in two same-configuration
samples. Field meanings are an UNVERIFIED reading. CB2 shows one release accepting
the count 0 form at first contact on one IPv4 path.

| Id | Value | Bytes | Proves |
|---|---|---|---|
| G1 | the unsupported-operation code, −455 | `fffffe39` (2³² − 455) | the refusal's ABORT payload (5.5, point 6) |
| G2 | the numbers 204, 205, 206, 211, 212, 213, 214 | `000000cc`, `000000cd`, `000000ce`, `000000d3`, `000000d4`, `000000d5`, `000000d6` | the dispatcher reads the number as written |
| G3 | TellMeAboutYourself, 65538, and ExtendedCallBack, 65543 | `00010002`, `00010007` (2¹⁶ + 2 and 2¹⁶ + 7) | numbers above 2¹⁶ are read as 32-bit, never truncated to 16 |
| G4 | 65538 result for synthetic UUID `01234567-89ab-4def-807f-fedcba987654` | words 0–11: `00000000 01234567 000089ab 00004def 00000080 0000007f 000000fe 000000dc 000000ba 00000098 00000076 00000054`. Then 384 zero octets, `00000001 00000000` | exactly 440 octets, with all 96 table slots and zero-extended UUID octets |

Vectors for CallBack's arguments and for the other replies wait on the
capture-backed revision (Q1).

### 10.2 Round-trip properties

In `crates/ironafs-proto/tests/it/callback_roundtrip.rs`, once the
layouts exist (Q1): every CallBack argument set the encoder accepts
decodes to the same file ids, and every identity reply the encoder builds
decodes to the same UUID and vector. Until then: P1, every 4-byte number
round-trips through the dispatcher's reader.

### 10.3 Reject corpus

In `crates/ironafs-client/tests/it/callback_reject.rs`. Each input is
handled by the row named, with the named counter and no other change:

| Id | Input | Outcome | Breaks |
|---|---|---|---|
| J1 | a request of 0, 1, 2 and 3 bytes | discarded, malformed | 5.4, point 1 |
| J2 | numbers 0, 203, 207, 210, 214, 215, 218, 219, 65535, 65536, 65539 to 65542, 65544, 2³¹ − 1 | refused with −455 | 5.7, point 1; 5.5, point 5 |
| J3 | CallBack with a file-id count that claims more bytes than remain | malformed: M1 from a known server, M2 otherwise | 5.4, point 5 |
| J4 | CallBack of 65 537 bytes | Rx's overload, not the service's (row O1); with a service test double, malformed | 5.2 |
| J5 | CallBack with trailing bytes | malformed | 5.4, point 5 |
| J6 | a reset of 4 097 bytes | malformed: M1 from a known server, M2 otherwise | 5.2 |
| J7 | WhoAreYou of 257 bytes from a known server | discarded, no advance (row I4) | 5.2; 5.4, point 4 |

### 10.4 Fuzz targets

In `fuzz/fuzz_targets/`, named under coding standards rule 20:

1. `ironafs-proto_callback_request`: arbitrary bytes as a request to the
   dispatcher's decoder. Asserts: no panic or overflow; the outcome is
   exactly one of the rows of 5.6, point 9, for the source given; a
   refused number reads nothing past byte 4; the same input gives the
   same outcome.
2. `ironafs-client_callback_service`: the service over Rx's machine, a
   model cache with known servers on both families, arbitrary requests
   from known and unmatched sources, arbitrary `Overload`,
   `Pause` and `Resume` events, ABORTs on incoming calls and arbitrary
   time steps. Asserts: no panic; everything waiting for the tick
   (5.6, point 7) advances its keys before reply, discard or confirmation,
   including all keys on both families for B4 and every case handled as
   B4. Those calls charge no work units and submit no reply. B2 replies
   and U1 refusals to unmatched sources fit Rx's budget; no row raises
   trust; a refused call changes no state but counters; the service's
   records never exceed one per live incoming call plus its fixed
   tables; no reply is submitted for a discarded call.

### 10.5 Acceptance cases

In `crates/ironafs-client/tests/it/callback/` (one module per subject).
Each: start state, events in order, result. "Known server" is a server
with a callback state record on the family named.

- **C1 The allowlist is closed.** Every number of 5.1.2's table and every
  registry number of note 4 (5.1.2), on both families: allowlisted ones
  reach their rows; ProbeUuid (214), while pending, and every number off
  the list are refused with −455, at most
  `cb.refuse.rate` per source and in total, the excess discarded and
  counted; no state other than counters changes. A call for service id
  409 or 2501, or with security index 2, reaches no row and draws no
  packet.
- **C2 Break naming files** (row B1). Two contexts hold a file under one
  promise, and a third file is being fetched: a CallBack naming both
  files from the server's address; the object counters rise in both
  contexts before the reply is submitted (the test observes the counters
  at the Rx seam when the reply is handed over); both entries are suspect
  and are revalidated by each reader under its own credential; the
  fetch's reply fails its fence on the object's break counter alone (the
  server's epoch and the pause generation unchanged), is not handed to
  its request, and a retry sent after the break is installed; the same
  with a break that names the fetched file's volume; nothing is evicted; a layer that never
  acknowledges its invalidation does not delay the reply.
  Repeat with only temporary fence records, an unmatched source and
  two live credential generations. All matching counters move before
  reply or notification. Plant a node-only lookup.

- **C3 Unmatched source** (rows B2, R2, X2). A CallBack naming a file
  from an address matching no known server: the file is suspect in every
  cell that holds that file id. From that address send a reset and,
  separately, a pre-layout ExtendedCallBack. Repeat with the unmatched
  work budget exhausted. In each case the call charges no units, waits
  for the tick and advances every key of both families before silent
  discard (B4).
- **C4 Resets** (row R1). Each of the three resets from a known server:
  every key of the server, on both families, advances once before the
  reply, at once when no tick ran in the last interval; its arguments,
  garbage or empty, are not read; another server's keys do not move. A
  stream of resets from one address within the rate limit moves the
  epoch at most once per `cb.advance_interval`.
- **C5 Rate limit** (rows B3, B4 and X2). A known server sends breaks above
  `cb.rate.key_units`: the first within the bucket are applied per file;
  the excess wait; at the tick the key advances, then each waiting call
  gets its reply, in that order; no break is discarded; another server's
  breaks within its bucket are applied at once meanwhile. Then exhaust
  an unmatched source's bucket, and separately the unmatched total.
  Hold a fetch and a validated entry on each family. Deliver a break
  from an unmatched source with a file id present in multiple cells.
  Repeat with a post-layout ExtendedCallBack.
  It waits without a reply or discard until the tick. Require both
  families' covered entries to be suspect and the fetches fenced
  before silent discard. A matching ABORT during the wait leaves the
  advance pending.
- **C6 Overload order** (rows O1 to O3). Drive Rx's caps to overload
  from a known server, an unmatched address and an unknown source.
  At the tick the service advances the matched server's keys for O1
  and all keys on both families for O2 and O3, then confirms. Rx drops
  nothing held before confirmation, even if service handling is delayed.
- **C7 The pause fence** (row P1; ADR 0006 is not involved). Entries of
  two servers on the IPv4 socket and one on IPv6 are validated; Rx
  pauses the IPv4 socket; with no event handled, a serve of each IPv4
  entry finds it suspect, and the IPv6 entry is not; the same after the
  resume raise, for an entry validated while paused; a validation in
  flight across the raise fails its fence; a keepalive sent before the
  raise does not raise trust when its reply arrives after it.
- **C8 Sustained flood from one spoofed source.** For 60 simulated
  seconds, over-limit breaks and overloads name one known server's
  address at a high rate while a reader reads that server's files with a
  round trip of 50 ms: the server's epoch advances at most 61 times; with
  C16, point 2's retry bound at 3, every read completes; a second
  server's reads are never fenced.
- **C9 Flood from the attacker's own address.** The same flood from an
  address that matches no known server: B4, B5, M2, R2, pre-layout X2 and O2
  can advance every key on both families at most once per tick. Calls
  handled as B4 draw no replies. With Rx below its caps, a
  flood of B5, M2, R2 and pre-layout X2 leaves both unmatched work buckets
  available for a genuine B2, which is applied per file. Known servers'
  breaks keep their latency within one `cb.advance_interval` of the
  run without the flood.
- **C10 Diagnostic load** `[ADR 0004 O15.5]`. 10 000 diagnostic and
  unassigned calls per second from 1 000 sources, with a genuine
  CallBack from a known server every second: every break is applied
  within the tick's bound and answered; refusals sent stay within
  `cb.refuse.rate`; no break waits behind more than the O(1) work of the
  calls ahead of it.
- **C11 Identity** (rows I1, I2). Probe, WhoAreYou and
  TellMeAboutYourself from a known server: answered
  with the prebuilt replies, the vector one word of 0, the address list
  empty, the same bytes to every server; trust, epochs and entries
  unchanged. The same calls from any other source: no packet. Identity
  calls from a known server's address at the highest rate Rx admits
  without an overload, for 10 simulated seconds, while a reader keeps
  recording that server's epoch: every one is answered, no epoch moves,
  and its entries stay servable. Then the same at a rate that passes
  Rx's per-peer cap: Rx hands `Overload` events naming that address, and
  the server's epoch advances at most once per `cb.advance_interval`
  (row O1), never more.
- **C12 ABORT and BUSY on an incoming call** (ADR 0006, test 10, the
  service's part). A complete CallBack, then a matching ABORT, before and
  after the reply is submitted: the break's counters stand in both. An
  over-limit break aborted while it waits: the key still advances at the
  tick. A BUSY on an incoming call: counters only.
  A refused call (row U1), once with Rx's budget holding the ABORT and
  once with it spent ([rx.md](rx.md), A15 (a) and (b)): one ABORT of −455
  in the first run and none in the second. In both, one token is spent
  from the source's entry and one from the total, `refuse_suppressed=0`,
  and repeats of the call's DATA reach no service and cost no token. The
  next CallBack on the channel applies and is answered.
- **C13 The hold and its exit** (ADR 0006, test 3, the hold and its
  exit; with Rx's A3 for Rx's part). A trusted server gains a fixture
  connection that fails D1.9's condition: while it lives, with and
  without packets on it, the server is served as bounded revalidation. A
  matching abort standing for the server's loss signal arrives on it and
  is only counted; that connection retires; a keepalive reply then
  arrives; with the reader's credential, grant and the entry's nominal
  callback lifetime valid throughout, a read of an entry cached before
  the hold is revalidated by a call sent after the hold ended before
  delivery. Then, with the credential and grant valid throughout: a
  fetch on an eligible connection is outstanding when the hold starts;
  the server grants its promise; the matching abort arrives on the
  ineligible connection and is only counted; that connection retires; a
  keepalive reply arrives; only then does the fetch's reply arrive: it
  fails its fence, and a read of that entry is revalidated by a call
  sent after the hold ended. The same with the fetch begun during the
  hold. Then a validation sent and answered during the hold, with the
  keepalive fresh: after the hold ends and a keepalive reply arrives, a
  read of that entry is delivered only after a validation sent after the
  hold ended.
- **C14 What lowers trust** (5.6, point 11). On a trusted server: a
  matching call-0 ABORT on an eligible connection moves trust to none and
  moves no epoch; the same ABORT on a fixture ineligible connection changes
  only counters; a `NoReply(PeerLost)` and an `Aborted` with a "no such
  file" code each move trust to none; each of these, and a lapse of a
  raised trust at its end, raises `lowerings` by one, also when `trust`
  was already none; a break and a reset leave `trust` and `lowerings` as
  they were while making entries suspect.
- **C15 Malformed break** (rows M1, M2). A truncated CallBack from a
  known server: the key advances at the tick, then the call is discarded
  silently. For the same from an unmatched source, and for an unmatched
  break-class call over its message cap, require every key on both
  families to advance before silent discard, with no units charged. Test a reset over
  `cb.init_state.request` and the CallBack cap at the decoder seam.
- **C16 Promise time.** Promises of lifetime 0, negative (if the field is
  signed, Q1), 3 600 s, 7 201 s and the field's maximum: none, none,
  3 600 s, 7 200 s and 7 200 s, counted from the send instant on the boot
  clock; across a simulated restart, no promise survives.
- **C17 Volume scope** (5.4, point 6). A break naming a file of a
  read-only volume the client holds a whole-volume promise for, and one
  naming vnode 0 of a read/write volume: every entry of that volume is
  suspect, in every context; a break naming an unknown file id creates
  nothing.
  Repeat with a vnode-zero or whole-volume break and no node. A true
  miss counts `break_unknown_fid` without creating a record.
- **C18 Bounds.** Requests from more sources than
  `cb.unmatched.table_entries` and `cb.refuse.table_entries`: the tables
  stay fixed and the aggregate entries count the rest; the service's
  records never exceed Rx's live incoming calls.
- **C19 Extension numbers** (N21, point 2; N22). An ExtendedCallBack
  (65543) from a known server, with arguments of any content: every key
  of the server advances at the tick before the empty reply, trust is
  unchanged, and nothing of its extension part is used. From an
  unmatched source before the layout is known, the call charges no
  units and every key of both families advances at the tick before
  silent discard (X2 as B4).
  The draft's number 65540 and the byte-range lock call at 65544, from
  a known server, with valid-looking arguments: refused with −455;
  no entry, epoch or trust changes.
- **C21 Empty break** (rows B0, B5). A CallBack naming no file from a
  known server, within the rate limit: every key of the server advances
  before the reply, so an entry cached before it is revalidated before
  its next serve under trust. From an unmatched source, the call charges
  no units and every key of both families advances at the tick before
  silent discard (B5 as B4).
- **C22 Suspend and clock jump** (C32, point 5). Entries validated, then
  a simulated suspend (the boot clock moves while the awake clock does
  not) and, separately, a wall-clock jump, with no socket pause and no
  rebinding: the first serve after each raises the resume generation and
  finds every entry suspect, before the answer is given; later serves do
  not raise it again. A validation sent before the suspend whose reply
  arrives after it, with no serve between, fails its fence at install
  and is not handed to its request; a keepalive in flight across it
  raises no trust.
- **C23 Retirement and recreation** (5.6, points 1 and 10). A server's
  record retires after `cb.key_idle` while the cache still holds entries
  recorded under it; a new call creates a new record and its reply
  grants a whole-volume promise: every older entry of that server is
  suspect at its next serve, since no suspect epoch value repeats.
- **C26 Coverage across a lowering** (5.6, points 3, 5 and 11; the
  keepalive specification's 5.6, point 7). A trusted server; entry A
  validated, with the credential, grant and promise valid throughout. A
  status call to the server ends with a matching ABORT on an eligible
  connection: before the core reports `Aborted`, trust is none,
  `lowerings` rises by one, no suspect epoch moves, and A is not suspect.
  Repeat with cancel and with deadline expiry between the match and
  settlement. The cancel lowers on the drained event and the deadline
  on `NoReply(Deadline)`, once each. A keepalive sent after the lowering
  raises trust. A read of A within T of its validation is served from
  bounded revalidation. Past T, A is revalidated before delivery. Once
  validated by a call sent after the lowering, A or a new entry B is
  served under trust. The same with a `NoReply(PeerLost)` or a lapse of
  trust as the lowering. A keepalive sent before the lowering whose
  reply arrives after it raises
  nothing. A serve of a fence-current entry of an untrusted K,
  interleaved with a pause and resume of K's family's socket and then a
  keepalive's raise, in each of the three placements its K step can take
  (5.6, point 11): before the pause, it sees neither and serves by
  bounded revalidation; after the pause and before the raise, it sees the
  pause alone; after both, it sees both. In the last two the changed
  pause generation makes the entry suspect, and it is revalidated. In
  none is it served under trust.
- **C24 Fairness** (5.6, point 14). A within-rate break flood from one
  known server, a refusal and diagnostic flood from many sources, and
  probes from a second known server, together: each probe is answered
  after at most `cb.fair_batch` breaks' work per identity call ahead of
  it, whatever the refusal backlog; the refusal backlog never delays a
  break.
- **C25 The local volume epoch** (5.6, points 2 and 3; C25, point 3).
  A fetch is sent; the context's epoch for the volume then changes
  without a break (its evidence record made again after eviction): the
  reply fails its fence on the local volume epoch, is not handed to its
  request, and a retry is installed. A fetch sent while the context held
  no copy: its install adopts the epoch its own observation wrote; the
  same after the table has evicted a record holding a copy, with a
  missing copy at adoption or after the volume's counter rose refuses
  adoption and retries. A copy evicted while its evidence
  record lives is written
  again by the next "confirmed" outcome. An anonymous read, and a read
  of an unrecorded volume, succeed with no copy, and fail on a break of
  the object. Another observation writing an epoch with no break between
  a fetch's send and its install is open (section 13, Q11).
  Apply table pressure and verify that held object and volume records
  survive through submission or discard. In a separate check with a
  missing record, reject even an uncached reply. Check bounded retry
  and final `Stale` under repeated named breaks.
  With two parallel uncached attempts, open a volume record from
  equal VL evidence. Both pass at the first attempt. Change the
  qualified route in a separate run and reject the crossed result.
- **C20 Rx's own drops.** Rx debug and version packets, and a call for an
  unregistered service id, from a known server's address: no packet in
  reply, no row reached (rx.md's tests carry the counters).

- **C27 First-read cache boundary** (5.1.1, point 2). Two successive
  anonymous status requests, lookups (positive and negative), directory
  reads and file reads, with server values changed and the intervening
  break lost. Each request makes its own RPC and uses its own result.
  Inspect the binding's cache lifetimes and open flags as well as the
  daemon. Plant reuse of a status, a negative entry, listing or data,
  or a positive attribute lifetime; each makes the case fail.
- **C28 Break during a fresh read** (5.1.1, point 2; C16, points 1 to 3
  and 6). Hold the reply to an anonymous fetch, deliver a reset or a
  break covering it, then release the reply. Repeat with the reply
  between core completion and binding submission. Require the recorded
  change, the rejection and bounded retry, and the binding check in
  their prescribed order. An acknowledgement-only service fails this
  case even when C27 passes. The in-flight fence gates any reachable
  real-server read. Exercise submission for mounted reads.
- **C29 Callback service failure** (7, point 5; ADR 0015, row 2).
  With admission open and Rx running, cached serves and submissions
  relying on them succeed while the loop is idle and publishing. Hold
  replies just before submission. A known stop closes both paths for
  the rest of the period even if the loop runs again. In separate runs,
  delay readiness, fail a clock sample, raise boot doubt, stall the loop
  until the stamp is 1 s old, or suspend for 1 s. Both paths fail at
  the cutoff without an Rx pause or a closing. Before readiness an
  uncached reply can still pass its submission checks. In each run
  require ingress to be checked and keys on both families to advance
  before a fresh stamp is published. Old entries and held replies
  still fail after recovery. Entries validated after the advance and
  submissions relying on them succeed. Plant waiting for Rx to pause
  or skipping either check. Repeat for out-of-process submission once
  VFS Q9 is settled.

**Test-cell cases**, in the revision that waits on #47 (section 13, Q2),
in the test cell's harness, each recorded under the venue rules of
[README](README.md), "Sources and provenance", rule 4:

- **TC1 What servers call.** Record successful first calls, after start
  with the same test UUID, rebind, reopening on the same local endpoint,
  and server restart. For each server in SR4, capture both ends with
  answers enabled for 65538 and 213, then with only the first identity
  reply withheld and with only the reset reply withheld. Keep 205
  silent. If it occurs, record when and whether the original read
  completes. An answer would require a successful stock exchange or
  registered source for its result shape and a paired run showing
  that answering it is needed. Repeat with the first identity reply
  dropped and then with only its ACK dropped. Record retries, higher
  calls and final outcome. Include a volume release and record the
  effect of a documented unsupported-operation refusal separately.
- **TC2 A14.** Every retransmission of a break dropped while keepalives
  succeed (A14's "Settled by"): what the server does with the client's
  promise, and how and when the client learns of the loss.
- **TC3 Identity replies.** For each SR4 server and supported path,
  run a successful stock control, then send 5.5's 440-octet answer
  with a fixed disposable UUID whose last eight octets include values
  above 127. Capture both ends and check all octets against the table.
  Require the identity ACK and a successful original read, including
  the 213 exchange where the stock control uses it. Repeat on a fresh
  connection with the same UUID, one zero capability word and the
  same transport and reset policy, changing
  only word 0 to 1 and word 12 to the concrete local IPv4 address that
  received the query, in network octet order, on the isolated IPv4
  path. Keep count 0 if it works. If only count 1 works, record that
  dependency and take it to the owner under Q5. If neither works,
  use differential stock captures to isolate count, address metadata
  or capability values, one at a time. Record the connection and read
  outcomes alongside the raw result octets in the private lab record.
- **TC4 ProbeUuid** (Q2).
- **TC5 Source of callbacks.** Compare the exact source address and port
  of each server's calls with the destination of the live outgoing call,
  on IPv4 and through NAT64, at start, rebind and reopening. Include a
  delayed packet from the prior period and a different source port.
  Record the disposition and the outcome of the original call. Include
  a real server's reset from a NAT64 translator's unmatched address and
  measure whether the lack of a reply stalls the original call. A needed
  identity reply to an unmatched address returns to the owner under
  ADR 0015, row 4.

### 10.6 Gaps

- The remaining layouts wait for the capture-backed revision (Q1).
- The pending row (ProbeUuid) and the test-cell cases: the revision that
  waits on #47 (Q2).
- C7 and C8 need Rx's driver model and the cache's serve path; until both
  exist they run against the simulator's models.
- The fence table's lock order (C39, point 4): no test takes another
  lock while the table's is held, or checks without it; the second is
  kept by the compiler only.

## 11. Revisit if

From the working decisions this rests on:

- ADR 0004, C26: "the specification gate of C25 shows a restore
  discriminator."
- ADR 0004, C30: "the M2 tests show a NAT or firewall that maps the
  callback port differently from the calling port, or one `rx` thread
  limits measured throughput."
- ADR 0004, C31: "a fileserver offers rxgk-protected callbacks to
  clients (then a protected break is authoritative evidence under C24),
  or the test cell shows a callback procedure this table lacks."
- ADR 0004, C32: "M2 measurements against the test cell and through NAT
  show the intervals below serve stale data or cost too many
  revalidations."
- ADR 0004, C34: "assumption A11 fails, or a negotiated extension (N22)
  supplies fileserver addresses other than IPv4."
- ADR 0004, C39: "M2 load tests show the fixed set starves a class of
  work, or lock-order checks find an RPC wait under a lock that cannot be
  restructured."
- ADR 0004, C46: "a layer's error mapping cannot express a contract
  error without losing what the user needs to act on it."
- ADR 0004, O15: "a supported fileserver is shown to need an answer to a
  diagnostic request before it will deliver callbacks."
- ADR 0004, N21: "a tested server requires per-server variation in the
  client's capability reply to interoperate."
- ADR 0004, N29: "the specification for the callback service finds a
  callback whose effect cannot be stated as grant revocation plus scope."
  (This specification finds none: section 9's registry.)
- ADR 0006, decision 2, point 3: "the test cell shows genuine
  incoming-call ABORT or BUSY traffic that this point handles wrongly."
- ADR 0006, decision 2, point 5: "C32, point 3, is revisited, or the test
  of assumption A14 settles how a server reports a lost callback."
- Assumption A14: TC2 refutes it (5.8, point 3).

This specification's own choices:

- TC1 shows a supported server calling a procedure outside the allowlist
  and depending on an answer, or using a reset variant this table lacks;
- TC3 shows a server that needs a listed address, interface metadata
  or a capability bit;
- TC5 shows a supported server stalling a call after an unmatched reset
  (R2) gets no answer;
- a capture shows breaks larger than `cb.request_max`, a whole-volume
  break encoded other than 5.4, point 6, reads it, or per-file promises
  on read-only volumes;
- a measured workload shows genuine breaks above `cb.rate.key_units`, or
  C8's bound fails with real round-trip times;
- a capture shows a server sending an extended callback at 65540, or a
  break the client did not advertise for (5.1.2, note 4);
- TC2 shows which abort codes report a lost callback (5.6, point 11's
  "every failure");
- Rx gains an action that discards an incoming call at once (5.7, point
  3; Q8);
- the registry, the capabilities draft or the extended-callback draft is
  revised (register rows E7, E9 and E54).

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| K1 | DOCUMENTATION | AFS Assigned Numbers Registry, register of editions row E7 ([README](README.md)): the procedure table `rx/RXAFSCB.txt`, the client capability list `cap/client.txt`, the Rx service list `rxservice.txt` and the error tables `errors.html` ("Rx RPC error codes", "rxgen error codes"), retrieved 2026-11-21. Rows whose source column names an implementation's change history are not used. A lead until a passage is allowlisted (section 13, Q3) | 5.1, 5.5, 5.7 |
| K2 | SPECIFICATION | T. Keiser et al., "AFS-3 Protocol Capabilities Query Mechanism", draft-keiser-afs3-capabilities-00, register of editions row E9: §1 to §10 prose. Its appendices A, B and C are excluded by name. A lead only | 5.1, 5.5, 5.7, 5.8 |
| K3 | SPECIFICATION | M. Benjamin, "AFS Callback Extensions", draft-benjamin-extendedcallbackinfo-02, register of editions row E54: §1, §2, §3 (3.1 and 3.2), §4.1, §4.2.1, §4.5's prose before §4.5.1, and §5 to §7. Excluded by name: §4.2.2 to §4.4, §4.5.1, §4.5.2 and Appendix A (the draft's type definitions and constants). A lead only | 5.1, 5.8 |
| X1 | SPECIFICATION | "Rx protocol specification draft", N. Zeldovich, updated by J. Altman, 24 July 2026, register of editions row E5. Cited by heading: "RPC Layer"; also read: "Introduction". Read only as the mechanically excerpted copy; its section "Historical Implementation Notes" was not read and is not cited (README, "Sources and provenance", rule 12). A lead only | 5.1.1, 5.8 |
| C | DECISION | [Claim record](../reviews/2026-11-20-adr-0004-claims.md) rows `[DES-011]` and `[DES-058]`, re-read against their sources' rows on 2026-11-21 (the service list, and the VL database's addresses) | 5.1, 5.4 |
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md): constraint 4; A11, A14; C4, C6, C16, C17, C23, C24, C25, C26, C30, C31, C32, C34, C37, C38, C39, C46 ([part 1](../adr/0004-architecture-1-core.md)); O1, O12, O15, O23, O42 ([part 3](../adr/0004-architecture-3-operations.md)); N5, N21, N22, N23, N29, N31, N38 ([part 4](../adr/0004-architecture-4-negotiation.md)) | 1, 2, 5, 8, 9, 11 |
| D2 | DECISION | [ADR 0006](../adr/0006-rx-unprotected-packets.md): decision 1, points 5, 6, 8 and 9; decision 2, points 3 and 5; tests 3 and 10 | 1, 5.6, 8, 9, 10 |
| D3 | DECISION | [rx.md](rx.md): 5.2, 5.4, 5.6, 5.7, 5.9 to 5.12 and section 7; [xdr.md](xdr.md): 5.1, 5.2 and 5.4 | 2, 5, 6, 10 |
| D4 | DECISION | the VL and FS read specification (#65): its 5.1.3, points 1, 3 and 6 (the file id, the promise words handed here, the UUID's encoding) | 5.1.3, 5.5 |
| D6 | DECISION | [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 and 3 | 5.1.1, 5.6 |
| D7 | DECISION | [Volume incarnation](volume-incarnation.md#512-the-evidence-record), draft (2026-11-21), 5.1.2 (the evidence record's key) | 5.6, point 2 |
| D5 | DECISION | [ADR 0001](../adr/0001-licence-and-dont-copy.md), "Don't copy"; [coding standards](../coding-standards.md), rules 1 to 3, 15 and 20 | 6, 7, 10, 12 |
| SR4 | OBSERVED | [rx.md](rx.md), 12.1, repeat of recording 001 | 5.1.1, 12.1, 13 |
| CB1 | OBSERVED | Reduced client-side stock callback records from the 2026-12-26 UTC closed-lab campaign, windows 002–004, procedure counts and 65538 word classes (12.1 below) | 5.1, 5.5, 10.5, 12.1, 13 |
| CB2 | OBSERVED | Program's comparison of the prototype's identity answers in the two answer runs of [rx.md](rx.md), 12.1, SR5, 2026-12-26 UTC (12.1 below) | 5.1, 5.5, 9, 10.1, 12.1, 13 |
| CB3 | OBSERVED | Maintainer's [observe-1 lab record](../reviews/2026-12-28-observe-1.md), 2026-12-28, reduced promise and callback records (12.1 below) | 5.8, 12.1, 13 |
| CB4 | OBSERVED | [Directory promise measurement](../reviews/2026-12-31-41-promise-measurement.md), 2026-12-31 UTC, reduced grant, break and clock tables (12.1 below) | 5.1.3, 5.1.4, 5.4, 12.1, 13 |
| O | OWN | every point tagged `[OWN]`, with its reason in place | 5, 6, 7 |

**What was not used.** No source code, test data, interface definition
or generated definition of any AFS or Rx implementation was read for
this specification, and none is cited. No copy of the 1991 AFS-3
programmer's references was used: K2 cites them as donated developer
documentation `[K2 §1]`, but no copy whose provenance is independent of
every implementation's repository has been found, so none is registered
(README, "Sources and provenance", rule 10). K3's §3.1 points, in
passing, at another implementation's source as the basis of one remark,
and §3.2 at an analysis of another implementation's code; neither remark
is used, and nothing here rests on them. The registry's tables and the
drafts are cited for facts only, in IronAFS's own words; none is quoted,
and no figure, type definition, constant name or example from any of
them is reproduced. The procedure names in 5.1.2's second column are the
registry's names for the procedures, used only to identify them; every
other name here is IronAFS's own.

### 12.1 Observed behaviour

[rx.md](rx.md), 12.1, SC10 and SR4 record single-packet exchanges.
SR4 identifies 65538 and 213 on the completed path and 205 on the
unanswered path. The repeat's log gives lengths and headers
`[SR4: OBSERVED]`. SB7 corroborates the sizes with provenance
still due in rx.md.

**CB1. Stock identity answer.** In the third campaign of rx.md 12.1
(2026-12-26 UTC, server release 1.8.16.1-1, one stock IPv4 client
configuration), window 002 records two completed 65538 calls with
4-octet requests and 440-octet results, and two 213 calls with
48-octet requests and empty results. No stock recording in the
campaign contains 205 `[CB1: OBSERVED]`. Only reduced word classes
are used here. Both 65538 results have 110 big-endian words:

| Words | Octets | Observed value or class |
|---|---|---|
| 0 | 0–3 | 1 |
| 1 | 4–7 | identity's full 32-bit word |
| 2–3 | 8–15 | identity's two words below 65 536 |
| 4–11 | 16–47 | identity's eight words below 256, some above 127, zero-extended |
| 12, 13–43 | 48–175 | client's IPv4 address, then 31 zero words |
| 44, 45–75 | 176–303 | netmask-like value, then 31 zero words |
| 76, 77–107 | 304–431 | 1500, then 31 zero words |
| 108, 109 | 432–439 | 1, 1 |

Words 1–11 match the stock client form in [vl-fs-read.md](vl-fs-read.md),
5.1.3, point 6, including the zero extension used in its VL request.
The VL server's reply there sign-extends the eight octets. Reading the
result as an address count followed by the UUID, three fixed tables of
32 words (addresses, netmasks, MTUs), then a capability count and one
capability word fits the two results. Those field meanings, the table
shape at other counts and the meaning of bit 0 do not follow from the
two samples alone.

**CB2. IronAFS's identity answer.** In the answer runs of rx.md 12.1,
SR5, the project's unshipped prototype answered both fileservers. In the
first run it sent the 440 octets of 5.5, point 3: a program compared
them, as captured at both ends, with that table and with the run's
configured test UUID, and every word agreed. The UUID has octets above
127 among its last eight. The second run changed word 0 to 1 and word 12
to the configured client IPv4 address, and no other word. All four 213
results were empty. With either count, both servers acknowledged both
answers and completed the opening call and all reads. No 205 occurred
`[CB2: OBSERVED]`. This is one release, one IPv4 path and first contact
only. It gives no meaning to any field.

**CB3 (EXECUTED).** In `observe-1` one anonymous stock client watched two
servers of one release. A second stock client and the servers' administration
commands made the changes. Word indexes start at zero.
The [run record](../reviews/2026-12-28-observe-1.md) gives the venue and
the five recording windows.

| Case | Evidence from this run |
|---|---|
| Promises in replies | In 757 known-form promises, w1 ranged from 1,802 to 14,524 on read/write volumes and 7,200 to 7,325 on the read-only volume. For two repeatedly queried objects, reply time plus w1 in seconds stepped up by about 128 s at a time. Over 252 s it rose by up to 257 s on the read/write volume and 256 s on the read-only volume. Failed inline bulk items carried three zero promise words. `[CB3 §12.1: OBSERVED]` |
| One-object break form | Thirteen of the 14 requests recorded whole at the sender had six words. w0 was 204, w1 was 1, w2 was a volume-like word and w5 was 0. w3 and w4 were both nonzero except on the one volume release, where both were zero. The nine-word request, dropped by the filter, had nonzero words `0:204 1:1 2:536870918 3:11 4:6 5:1 6:1 8:3`. The table leaves object identity unverified. `[CB3 §12.1: OBSERVED]` |
| Changes without the filter | One whole 204 arrived for each of ten changes, within 0.00 to 0.02 s of the start and 0.01 to 0.09 s before the command returned. The changes were a contents write, mode change, create, rename, remove, directory ACL change, crowded directory removal, volume release, a change after restart and a change after a quiet interval. The ACL change had three watched promises and the crowded removal had 201. Each break carried one tuple. The ACL case carried `2:536870918 3:21 4:11`. `[CB3 §12.1: OBSERVED]` |
| Changes without a break | A write to the read/write source of a read-only replica drew no 204 in 6.0 s. Taking a volume offline with one directory promise drew no 204 in 6.1 s. No server call was recorded from offline through the return online in that window. `[CB3 §12.1: OBSERVED]` |
| Filtered breaks | The filter dropped only 204, five packets each for four calls, over 4.90 to 4.91 s per call. The writer's concurrent remove, ACL change and contents write took 7.02 s, 14.02 s and 14.02 s respectively. The corresponding unfiltered changes took 0.01 to 0.02 s. `[CB3 §12.1: OBSERVED]` |
| Later contact after loss | About 1 s after the last packet of the first three breaks, while all three changing commands still ran and before the fourth filtered 204 call, the same server answered nine 65536 calls without a reset or whole-call abort. After the commands ended, two fresh steps failed. Somewhere in the `lost` recording the server refused one 132 with 4294967295. The stock client read old contents at 1.05 s and 11.06 s after the write command ended. The server sent 65538 and then 213 at 19.15 s after the end, 33.17 s after the start, between recorded client steps. The trigger is unknown. From the fresh step at 21.07 s after the end, after four good answers, all eleven reads before the filter was removed showed the new contents. The one read after the filter was removed also showed the new contents. `[CB3 §12.1: OBSERVED]` |
| Planned restart | For 40.1 s after the restart, the server sent nothing to the idle client. The cached read sent no RPC. At the next call the server sent 65538 before completing its reply. A later change with a promise held from before the restart drew a 204. No 213 reset was recorded after the restart. `[CB3 §12.1: OBSERVED]` |

**CB4. Directory promises.** One anonymous standard Linux client,
one location host and one fileserver, with one run per case on
1.8.16.1-1 and 1.8.13.2-1. See the
[measurement and tables](../reviews/2026-12-31-41-promise-measurement.md).

| Case | Evidence |
|---|---|
| CB4 promises and breaks | Anonymous status (132) and whole-directory fetch (65537) replies had w0 = 1 and w2 = 2. All 42 fetches returned 2,048 of 2,048 octets at offset zero. W1 fit spans of 14,440–14,503 s on read/write volumes and 7,207–7,319 s on the read-only volume on 1.8.16.1-1, and 14,424–14,522 s and 7,256–7,312 s respectively on 1.8.13.2-1. Object and ACL breaks named the changed object. The read-only write drew no applicable break for the watched child through the release cutoff. Each release break named a volume tuple with zero vnode and uniquifier. Both releases broke a directory promise after a forward step larger than its stated length. No grant younger than 30 s was live at either step. `[CB4 §12.1: OBSERVED]` |

The capture-backed revision records the remaining layouts (#51).
The test-cell revision records TC1 to TC5 (#47) with
synthetic cell names, users, keys and data. Use raw bytes first and a
protocol analyser as a later cross-check. Give the venue, server
release, date, scenario and evidence label EXECUTED.

## 13. Open questions

- **Q1. The capture-backed revision** (#51, stage B). 5.1.1, point 2
  gives the lengths, opcodes and empty 213 result. CB1 records 65538
  word classes in two same-configuration samples. Field meanings are
  an UNVERIFIED reading. CB2 shows 5.5's count 0 and zero capability
  word accepted at first contact by one release on one IPv4 path. The
  reduced fixture, and acceptance in every other case (TC3), are MISSING. No
  stock recording and no answer run shows 205. It stays silent on the
  first-read path; TC1's other cases remain.
  CB3 records promise words, one-object break forms and the timing of
  changes, loss and restart. If w1 counts files and w5 counts promise
  records, the thirteen six-word breaks (w1 = 1, w5 = 0) contradict 5.1.3,
  point 1's unverified one-record-per-file lead.
  In CB3 nine calls completed after break packets were lost and did not
  show the loss, so the property of ADR 0015 row 5 was not met in this
  case. A14 remains open pending TC2. The changing commands were still
  running, the record does not show when the server gave up delivery,
  and the next two fresh steps after they ended failed, which A14 counts
  as a signal if the server's error caused it. C32, point 3 and O34,
  point 1 rest on A14. The uncapped branch (C32, point 3 and 5.6, point 5)
  stays closed. C32, points 1 and 2 still require a qualifying keepalive
  for trust and bounded revalidation without it. The loss supports
  fencing reported drops locally (5.6, points 7 to 9 and section 7,
  point 3). Rx-side drops without a service event still need coverage
  (Q6 and Rx Q28). Unreported loss before Rx cannot be fenced locally
  and waits on TC2 and ADR 0015 row 5 (with C32, point 2 bounding
  revalidation without trust).
  The later reset is weak evidence under C24, points 2, 6 and 7. It can
  make entries suspect (5.6, point 9, R1). The restart result supports
  treating 65538 only as an identity call (I1) and measuring restart
  separately from reset for TC1 and ADR 0015 row 4. C22 is unchanged, and
  for C23, point 3, one directory rights change with three watched
  promises drew one break with one tuple, so a break may not name each
  file and a break on a directory must count as a possible rights change
  for its files.

  CB4 shows the sampled word values, exact-object and release tuples
  and post-step notification on both releases `[CB4 §12.1: OBSERVED]`.
  See the [measurement's gate table](../reviews/2026-12-31-41-promise-measurement.md#gate-2-sentence-by-sentence)
  for the remaining [ADR 0022 gate 2](../adr/0022-kept-directory-names.md#gates)
  evidence.

  Still measure these cases.

  - When a server gives up an undelivered break, what the first call after
    that returns, and what triggers the later reset. For TC2 and ADR 0015
    row 5, use successful keepalives across supported server releases,
    authenticated and anonymous modes and callback paths. Cover both
    locally dropped breaks and breaks dropped before Rx.
  - Break tuple identity in other cases, multi-object break list lengths
    and fields (w1 > 1), whether zero w3 and w4 occur outside release,
    and the meaning of the nine-word break fields (w5 = 1, w6 = 1,
    w7 = 0, w8 = 3).
  - Promise scope beyond CB4's cases, the meanings and other values
    of w0 and w2, and the expiry boundary.
  - High break rates for Q4 and writer delays for ADR 0015 row 7 across
    silent client states, address changes, authenticated mode and server
    releases.
  - Callbacks with file and directory promises held through a server
    crash, volume offline, volume move, volume release outside CB4's
    tested case, volume removal and restore.

  Run the remaining cases on both server releases. The other allowlisted
  arguments and results still wait.
  Codecs wait for their evidence. Admission waits for
  [ADR 0015](../adr/0015-callback-admission.md).
- **Q2. The pending entries and the test cell** (#47). TC1 to TC5. Until
  then ProbeUuid's row is pending, and every "listed" row rests on leads.
  TC5 covers unanswered unmatched resets (R2) on the NAT64 path, for
  which ADR 0015 row 4 stays closed pending that evidence.
  Recommendation: run TC1 first, since it settles whether the allowlist
  lacks anything; the issue closes only when both revisions are accepted.
- **Q3. Allowlisting the registry and the drafts.** The registry (E7) is
  a published list of assigned numbers kept apart from any
  implementation's repository, and K2 and K3 are published
  Internet-Drafts; none is allowlisted, so every number and every code
  here is UNVERIFIED until a capture shows it. Recommendation: the same
  as the VL and FS read specification's Q2 (#65): allowlist the "Code"
  column of `rx/RXAFSCB.txt` for rows whose source column names a
  release or a registration request, and the code values of
  `errors.html`, for numbers only; keep the drafts as leads. It is the
  owner's decision on clean-room policy (ADR 0001).
- **Q4. The rate-limit values.** `cb.rate.key_units`,
  `cb.rate.total_units` and `cb.unmatched.units` are IronAFS's guesses;
  the genuine rate of a server's breaks during a large release or a mass
  store is MISSING. Recommendation: measure it at the test cell (TC1's
  release case) and in the M2 load tests; lower nothing below the
  measured peak.
- **Q5. The first-read address count.** Recommend count 0 and all
  address slots zero (5.5, point 3). At first contact on one IPv4 path,
  both servers of one release completed the exchange with count 0 and
  with count 1 carrying the configured client IPv4 address (12.1, CB2).
  Count 0 stays. How count 1 would choose its address, rebind,
  reopening, loss, other paths and other releases wait for TC3. If a
  supported case needs count 1, the owner decides whether to disclose
  that one address. A translated path or a socket's wildcard bind gives
  no additional address to advertise.
- **Q6. An incomplete break that expires.** The single-threaded owner
  advances before release (Rx 5.10, point 9). The daemon's before-release
  fence remains open in Rx Q28. An expiry without a service event cannot
  be left to A14.
- **Q7. Which failures end trust.** 5.6, point 11, counts every failed
  call outcome and every abort code (except ADR 0006's ineligible
  ABORT) as a loss of callback continuity. That is the conservative
  reading of C32, point 3's "or an error"; it costs trust after an
  ordinary "no such file" until the next keepalive reply. TC2 shows
  which codes servers use for a lost callback. Recommendation: keep the
  conservative reading for M2a and narrow it only from TC2's evidence,
  by an amendment of this specification.
- **Q8. Discarding an incoming call in Rx.** [rx.md](rx.md), 5.7,
  point 14 defines immediate silent discard for the first read. On
  the wider path Rx lets a service refuse a call (5.7, point 15), which sends an ABORT whenever
  the budget allows one, but names no action that ends an incoming call
  at once and never sends. Until it has one, a discarded call (5.7,
  point 3) ends at `rx.in.reply_deadline` and drops higher starts until
  then. Request charge follows Rx 5.10, point 2.
  Recommendation: an rx.md amendment (class S) adding a `Discard`
  action: the call ends at once and drops queued sends. The request
  charge follows Rx 5.10, point 2.
- **Q9. The host UUID.** C26, point 5, and O42, point 5, say it persists
  and when it is replaced; no specification yet says how it is created
  and stored. This service only reads it. Blocks: the identity replies'
  code, not this specification.

- **Q10. Forged breaks on one file.** Within a server's bucket, forged
  breaks naming one file raise its break counter at packet rate, so its
  fetches can fail their fence until C16, point 2's retries end in
  `Stale` (section 8). Coalescing repeated breaks on one object to the
  tick would leave a break the client has received unapplied for up to
  `cb.advance_interval`, which C31, point 1, does not allow.
  Recommendation: keep this specification's rule, and let the cache's
  specification (#91) decide whether a read whose fetch keeps failing
  its fence on the object's counter alone may be answered from a fetch
  sent after the read began, which would need C16, point 2 (Firm) to
  allow it; until then the residual stands as stated.
- **Q11. Which epoch an install adopts** (5.6, point 3). The fence
  table adopts the volume record's current epoch without checking that
  it is the one the installing reply's own observation wrote. Another
  observation can write an epoch with no ambiguity and no volume break
  (an outcome "new" after the evidence record was evicted), so adoption
  is safe only while the install makes its own write and the adoption
  one step under the volume's lock, a duty on the caller that the table
  does not enforce. Recommendation: the cache (#91) takes the epoch the
  install wrote and adopts only if the record's epoch equals it, with a
  test in which another observation writes an epoch with no break
  between a fetch's send and its install.

- **Q12. Strangers' packets.** Run the packet cases in the idle-service
  model and in the mount's service loop, including each planted fault.
  Measure the refusal rate under unrelated traffic, forged breaks and
  forged resets. Loss and load evidence are due under Rx Q28 and
  ADR 0015, row 3.

## 14. Review

Reviewed by DeepSeek and GLM in three rounds on 2026-11-21; the record
is [2026-11-21-m2a-66-callbacks](../reviews/2026-11-21-m2a-66-callbacks.md).
What waits for rx.md, Q28, has
[its own record](../reviews/2026-12-24-55-rx-facts.md).
The first-read design has a separate
[review record](../reviews/2026-12-25-55-first-incoming-calls.md), with
the disposition for B5, M2, R2 and pre-layout X2 as B4.
