<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Local IPC framework: resources and scheduling

Status: draft (2026-11-21). Raised in issue #62.

Kind: behaviour. Class: S. Any local user can connect to the daemon;
what one connection or one caller can make the daemon hold or do is a
security rule ([README](README.md), "Review class per kind").

This is the second of three parts of the local IPC framework. The first,
[local-ipc.md](local-ipc.md), holds the wire format and the order of
checks, and the table that says which part holds each place. Section
and point numbers are shared by the three parts: a number names one
place, whichever part cites it. Labels follow [README](README.md),
"Labelling claims". Source ids are those of local-ipc.md, section 12.

## 1. What this implements

ADR 0004, C39, points 2 and 3 (**Working**), the parts that apply:

> 2. **Ingress is separate from execution.** […] They hand work to a
>    bounded executor without blocking. A request that finds the executor
>    full gets a retryable error and is counted.
> 3. Workers wait on one-shot reply slots with a deadline counted from
>    arrival and a cancel token. Every queue is bounded in bytes.

ADR 0004, O28, points 2 and 3 (**Firm**), the parts that apply:

> 2. Key material is zeroed when its use ends. This covers token keys, IPC
>    secrets, […]
> 3. The places are named in code and listed in the specification for each
>    component, so a review can check the list is complete.

ADR 0004, C16, point 6 (**Firm**), the sentence that binds the adapter
endpoint's stream, which this framework carries as `EVENT` frames:

> - **Back-pressure:** the stream is bounded (C39, point 3). When it is
>   full, replies wait within their deadlines. An epoch advance is never
>   dropped: space for it is kept free.

ADR 0004, overview, constraint 4, also quoted in local-ipc.md,
section 1; this part's share is its byte limits, the accounts and
budgets:

> **Untrusted input everywhere:** fileserver replies, callbacks, XDR,
> local IPC, configuration, requests from the operating system, and SMB
> messages before authentication. No panics, checked arithmetic and byte
> limits apply to all of it (coding standards rules 1 to 3).

Section 9 shows where each is kept and which test fails if it is broken.

## 2. Scope

1. **Covered:** admission of a connection; the byte accounts, for all
   connections and per caller; the policy budgets and the rules between
   them; ingress turns, the executor, deadlines and the result slot;
   output queues; the client's stream and request limits; the named
   zeroisation places.
2. **Not covered, and where it is covered:** the wire format and the
   order of checks on a frame: local-ipc.md. The Windows named pipe, its
   instance pool and the pre-attestation state:
   [local-ipc-windows.md](local-ipc-windows.md).

## 3. The design in short

local-ipc.md, section 3 gives the whole design in short; this part's
share is its points 9 and 10.

## 4. Terms

Those of local-ipc.md, section 4.

## 5. Specification

### 5.1 Layout

Not in this part: local-ipc.md, 5.1.

### 5.2 Caps

Points 1 to 7 and 11 are in local-ipc.md; point 10 is in
local-ipc-windows.md.

8. **Policy budgets.** Each has a default and a hard ceiling. A
   configured value of 0 or above its ceiling, or one that breaks a rule
   in point 9, refuses the whole configuration: at start the daemon does
   not start; on a reload the last good configuration stays `[OWN]`.

   | Budget | Default | Ceiling | On excess |
   |---|---|---|---|
   | Connections in all: every connection from its accept until its release (5.6.2), in any state | 128 | 1,024; on Windows also point 10 | close without reading |
   | Connections in handshake, all callers: `PreAttestation`, `AwaitHello` and `AwaitBinding`, and `Closing` or `Draining` entered from one of them without ever being `Open` | 16 | 64 | close without reading |
   | Connections in handshake per caller key: `AwaitHello` and `AwaitBinding` on every operating system (on Windows from the capture), and `Closing` or `Draining` entered from one of them without ever being `Open` | 4 | 16 | close without reading further |
   | Open connections per caller key | 16 | 64 | `HelloReply` `BUSY`, then close |
   | Listening pipe instances (Windows) | 2 | 8 | n/a: the daemon never creates more |
   | Handshake deadline: from accept until first Open or first enqueue cutoff (D1/D2, 5.6.4) | 5 s | 30 s | close; no reply |
   | Frame deadline: first observed byte through last observed read or discard byte, with incomplete-frame parking under D5 (5.6.4) | 10 s | 60 s | close |
   | Write deadline: output waiting with no observed positive write progress for this long (D5) | 30 s | 300 s | close under C1 or D3. O5/S8 govern cancellation |
   | Closing deadline: from entering `Closing` until the connection is closed | 5 s | 30 s | close, whatever is still queued |
   | Request deadline: fixed due instant from completion of the length prefix (5.6.4, rules 2 and 4) | 60 s | 3,600 s | the S/B slot decision and F1 publication (5.6.4) |
   | Requests in flight per connection | 16 | 256 | `TooManyRequests` for a live refusal (5.4, points 6 and 9a) |
   | Requests in flight per caller key, those still running after their connection closed included | 32 | 512 | as for the per-connection limit |
   | Executor queue: admitted requests waiting for a worker, all callers (5.6.4) | 256 | 4,096 | counted refusal, submit retryable `Busy` under O2 (5.6.4) |
   | Parts per streaming request | 4,096 | the row's `parts_max` (point 11) | the stream ends under its slot decision (5.6.4) |
   | Part bytes per streaming request | 4 MiB | the row's `stream_bytes_max` (point 11) | the stream ends under its slot decision (5.6.4) |
   | Output queued per connection (encoded frames not yet written, each with its entry) | 2 MiB | 16 MiB | back-pressure (5.2.1, rule 4) |
   | In-flight bytes per caller key (5.2.1) | 16 MiB | 256 MiB, and half of the next row (point 9) | as a failed reservation (5.2.1) |
   | In-flight bytes, all connections (5.2.1) | 64 MiB | 1 GiB | as a failed reservation (5.2.1) |
   | Live heap requests, all connections (5.2.1, rule 6) | 1,048,576 | 16,777,216 | as a failed reservation (5.2.1) |

   An endpoint specification may set a lower ceiling for its endpoint,
   set a lower request deadline for a row, or add budgets of its own
   (the adapter endpoint's credit), never a higher ceiling `[OWN]`.
9. **Rules between budgets**, checked when the configuration is
   validated `[OWN]`. A is the admission allowance and R the endpoint's
   largest single-request reservation (5.2.1, rules 1 and 2), both
   computed from the configured values and the generator's constants:
   - connections in handshake ≤ connections in all; connections in
     handshake per caller key ≤ connections in handshake;
   - output queued per connection ≥ the endpoint's largest framed
     `REPLY`, `PART` or droppable `EVENT`, whichever is largest, plus
     `ipc.overhead.frame`, so one reply, part or droppable event always
     fits an empty queue;
   - in-flight bytes, all connections ≥ connections in all × (A +
     `ipc.overhead.caller`), plus on Windows P × `ipc.overhead.operation`;
   - in-flight bytes per caller key ≥ (open connections per caller key +
     connections in handshake per caller key) × A + R, so a caller at
     its connection limits can still have a request admitted (rule 2).
     That its handler's working set (rule 3) then fits as well is not
     covered by R and is open (13.1, B8); and ≤ half of
     in-flight bytes, all connections. The promise is about a caller's
     own account: no one caller's account can hold more than half the
     global budget. What is left for the others is the other half less
     the charges made in the global account only (caller records, pipe
     instances' connect blocks, allowances of connections whose caller
     is not yet known), which the first rule of this point bounds.
     Among several callers the rest is first come, first served: no
     share is promised to each;
   - live heap requests, all connections ≥ the heap requests of the
     same charges: connections in all × (an allowance's and a caller
     record's), plus on Windows the standing connect blocks', plus
     R's, each as 5.2.1 states it (rules 1, 2, 6 and 7), so a validated
     count never refuses a connection or a request the byte rules
     admit;
   - requests in flight per caller key ≤ executor queue ÷ 4, so one
     caller can fill at most a quarter of the queue;
   - each streaming budget ≤ its row constants (point 11);
   - closing deadline ≤ write deadline;
   - on Windows, point 10.

   On a reload these rules are checked with A the largest of the new
   allowance and every allowance a connection not yet released holds,
   since a connection keeps the allowance and the request table it was
   admitted with until its release (5.2.1, rule 1).

#### 5.2.1 Reservation before allocation

The in-flight budgets of 5.2, point 8 count every byte the daemon holds
for connections, in two accounts: one for all connections and one for
each caller key. A reservation is made in both accounts or in neither,
before the bytes are allocated and never afterwards `[OWN]`, from coding
standards rule 3 and ADR 0004, C39, point 3. A reservation that either
account cannot cover has failed. A connection whose caller is not yet
known (Windows, `PreAttestation`) is charged in the global account only,
and for its allowance only; the allowance is charged to its caller's
account at the capture (5.4, point 2).

1. **Admission.** Each accepted connection reserves an allowance, A:
   - the **record charge**: `ipc.overhead.connection` (4,096 bytes),
     plus the configured requests in flight per connection ×
     `ipc.overhead.request` (512 bytes), plus on Windows 2 ×
     `ipc.overhead.operation` (256 bytes). It pays for the connection's
     record, its 16-byte envelope buffer, its 96-byte handshake buffer
     (the larger handshake frame, framed), its request table, the fixed
     part of its output queue and, on Windows, the blocks of the one
     read and one write an instance may have outstanding (5.2,
     point 10);
   - on Windows, 1,024 bytes of **capture scratch**: the caller capture
     of ADR 0005, sheet 19 allocates token-information buffers of at
     most that size, and holds one at a time `[D2 sheet 19]`. It is
     charged before the capture runs, in the global account, like the
     rest of a `PreAttestation` connection's allowance;
   - 92 bytes, `Hello`'s memory budget (5.2, point 3), for the one heap
     request its decode makes (`client_name`);
   - a discard buffer of 4 KiB for refused frames;
   - M bytes for the endpoint's mandatory events (rule 4), 0 on an
     endpoint that has none;
   - one **reserved reply slot** of T bytes. T is the whole charge of
     the largest terminal reply the daemon may have to send without its
     handler having built it: `ipc.overhead.frame` for its queue entry
     plus the larger of the framed `ErrorReplyBody` (18,160 bytes, 5.2,
     point 6) and the largest framed early-end reply of the endpoint's
     streaming rows (5.5, point 6), computed by the generator (5.6.1,
     point 3).

   The three `ipc.overhead.*` values, and `ipc.overhead.frame` (64
   bytes, rule 4), are ceilings fixed here. The code asserts at compile
   time, on each target, that the types each one pays for are no larger;
   a target where one is larger does not build, and this point changes.
   The allowance makes a fixed number of heap requests,
   `ipc.overhead.connection_requests` = 16 at most, counted under
   rule 6. Everything in the allowance is allocated once, at
   admission, and nothing in it grows. A reload changes A only for
   connections admitted after it: a connection keeps the allowance, and
   the size of the request table, it was admitted with, applies that
   size as its requests-in-flight limit, and releases that allowance at
   its release. Storage that exists before any connection is charged on
   its own, in the global account only: when a Windows pipe endpoint
   starts, before it accepts anything, the daemon reserves P ×
   `ipc.overhead.operation`, in at most P heap requests, once, for the
   connect block of every instance the endpoint can ever hold (5.2,
   point 10), and keeps it until the endpoint stops; if it cannot, the endpoint does not start.
   Creating or arming an instance therefore reserves nothing, and no
   request can take the space a replacement listener needs. If either
   account cannot cover the allowance, the connection is closed without
   reading and without a reply; on the Windows control pipe it never
   enters `PreAttestation`.
2. **A frame after the handshake** (state `Open` or `AwaitBinding`). The
   order of checks is 5.4, points 7 to 11; what each step holds:
   - The 4 length bytes and the 16 envelope bytes are read into the
     record's envelope buffer. Nothing is reserved for them, and no body
     byte is read until the envelope, the catalogue and the caller's
     authority have been checked (5.4, points 8 to 10).
   - **A refusal that keeps the connection** (`UnknownMessage`,
     `NotSupported`, `TooManyRequests`, the endpoint's authorisation
     code, or `Busy` below) reserves nothing. The daemon reads exactly
     the frame's remaining `length` − 16 bytes into the discard buffer,
     a chunk at a time, zeroing each chunk before the next is read,
     under the frame's own deadline, counted from its first byte; a
     deadline that passes first closes the connection. Only then is the
     refusal queued, as an `ErrorReplyBody` in the reserved reply slot.
     While that slot holds an unwritten frame the daemon reads nothing
     more from the connection but a `CANCEL` (5.6.4, rule 1), so a
     client is refused at most as fast as it reads its refusals. The
     next frame therefore starts at the right byte on every path.
   - **A binding request refused before admission** at 5.4, points 9a,
     10 or 11 also discards exactly its remaining body in that fixed
     buffer. B3/F3 (5.6.4, rule 4) check cutoff before appending the
     reserved refusal and entering Closing. It acquires no request
     place, T or worker.
   - **An admitted `REQUEST`** makes one reservation: its body's
     `length` − 16 bytes; T bytes of **terminal capacity**; and the
     row's decode charge, bytes and heap requests (5.2, point 7). If it
     fails, the applicable pre-admission refusal above offers `Busy`.
     Success installs Pending before decode. For binding apply B3/B4
     at admission. For other rows rule 3 of 5.6.4 checks expiry before
     handoff after the body checks. The largest such
     reservation an endpoint can make is R (5.2, point 9), which the
     generator emits.
   - **An admitted `NOTICE`** reserves its body bytes and its row's
     decode charge. If that fails, the notice's body is discarded as
     above and the row's declared overload rule applies (5.6.1,
     point 4): `drop`, counted, or `fatal`. A notice has no reply to
     carry `Busy`.
   - A `CANCEL` has no body and reserves nothing.
   - **After the body is decoded and its extension lists are walked**
     (5.4, point 12, which decodes the typed values) the decode charge
     is reduced to what the decoders' ledgers recorded, bytes and heap
     requests (xdr.md 5.2, point 9.2), and the rest is released; never
     earlier. What remains is held until
     the decoded value is dropped. A body's buffer is held as long as
     any value borrows from it (xdr.md 5.1, point 8).
   - These are the only results that depend on the memory then free: a
     `REQUEST` that passed the checks before reservation answered
     `Busy`; a `NOTICE` that passed them dropped or fatal as its row
     declares; and rules 3 and 4's `Busy`, stream end and
     dropped event. What never depends on memory is exactly the checks
     made before the first reservation: a bad length, a bad envelope,
     an unknown number and an unauthorised caller get the same result
     on every path. A body is validated only if its reservation
     succeeded. One discarded for want of memory is never decoded, so a
     known, authorised frame with a malformed body is then answered
     `Busy`, or dropped or fatal as its notice row declares, and its
     malformation goes unseen. That is accepted `[OWN]`: validating a
     body needs the memory that is missing, the bytes are discarded
     whole, and nothing is applied either way.
3. **Handlers.** A handler reserves its largest working set before it
   allocates it, and a mutating handler before its first change. The
   working set of a non-streaming request includes its largest encoded
   reply and that frame's queue entry, so a reply, once built, never
   needs another reservation. A failed reservation offers `Busy`
   as a refusal to the slot under 5.6.4, rule 4. When selected, `Busy` uses T and nothing was applied.
   The binding handler prepares its verdict and, on success, the
   complete entry and encoded reply within its acquired working set W.
   B6 alone can consume the capability and insert the entry.
4. **Output.**
   - A queued frame's whole charge is its framed size plus
     `ipc.overhead.frame` for its queue entry. A reply, a part and a
     droppable event are charged to the connection's **ordinary
     occupancy**, against its output budget, and in both accounts. A
     mandatory event is charged to its mandatory occupancy instead,
     against M, which the allowance already holds (below); it is never
     in ordinary occupancy.
   - F1/F2/F5 (5.6.4, rule 4) govern the admitted request's terminal
     capacity T. On append, its framework or fallback frame, including
     its entry, takes that charge in both accounts. A handler-built
     result takes its frame and entry from W. Suppression and a closed
     slot with no intent each return unused T once when safe. The
     connection's reserved reply slot is a separate part of A.
   - **One lock.** Every append to a connection's queue (the check of
     headroom, the charge and the append itself) is one step under the
     connection's output lock, the lock that 5.4, point 13's closing
     step takes. Two producers never both count the same headroom, and
     an append either precedes the closing step or does not happen.
   - **A `PART` or an `EVENT` is admitted whole or not at all.** It is
     built only if the queue's occupancy plus the frame's whole charge
     is at most the output budget, and its bytes are reserved before it
     is encoded. A `PART` that does not fit waits: its handler blocks at
     a cancellation point until the queue has room, the request is
     cancelled, its deadline passes or the connection closes. A `PART`
     whose reservation fails offers the stream's declared early end. The
     slot decision precedes selection of the encoder (5.5, point 6). An `EVENT` whose row is **droppable** and that does
     not fit, or whose reservation fails, is dropped and counted under
     the endpoint's rule. So no nonterminal frame takes the queue past
     its budget.
   - **No `PART` after its reply.** The step that appends a request's
     terminal `REPLY`, from whichever path completed its slot, marks the
     request's reply as queued, under the output lock. A `PART`'s append
     step checks cutoff and that mark under the output lock. If either
     bars the append, the part is not
     appended, its charge is released (its buffer zeroed if the row is
     secret-bearing, 5.5, point 7), and the handler stops as at a
     cancellation point. So every `PART` is queued before its request's
     `REPLY` or not at all (local-ipc.md, 5.6.3, rule 2), whichever path
     completed the slot and whenever the handler last checked for
     cancellation.
   - **Mandatory events have their own space** `[ADR 0004 C16.6: Firm]`
     ("An epoch advance is never dropped: space for it is kept free");
     the mechanism is `[OWN]`. An event row is droppable or mandatory
     (5.3.3, point 2). For an endpoint with mandatory rows the generator
     emits M, the whole charge, queue entries included, of the most
     mandatory events one connection can have pending at once (5.6.1,
     point 6). Every connection of that endpoint reserves M in its
     allowance (rule 1) at admission, so the space is kept free from
     then on.
     - A connection has two occupancies. **Ordinary occupancy** is the
       charge of its queued replies, parts and droppable events, held
       against the output budget. **Mandatory occupancy** is the charge
       of its pending mandatory events, held against M and against
       nothing else. A mandatory event is pending from the step that
       appends it until its last byte is written or the connection is
       closed, the time it is being written included. While pending it
       counts as its row's largest whole charge, a constant: the row's
       largest framed event plus one `ipc.overhead.frame`. That amount
       is taken from M in the append step, before the event is encoded,
       so encoding is paid for before it starts, and M is exactly the
       sum of those constants over each row's pending bound.
     - A mandatory event is never tested against the output budget,
       against either account or against a paused reader: the rules
       above for a `PART` and a droppable `EVENT` do not apply to it. It
       is appended, under the output lock, behind the frames already
       queued, and is written in that order. Its space returns to M
       when it is written.
     - The append is one step under the output lock and has three
       results. **Appended:** the connection is `Open` and the row has
       fewer pending events than its bound. **Not eligible:** the
       connection is not `Open` (it is in `AwaitBinding`, where no
       `EVENT` is sent, or it is `Closing` or closed, where nothing is
       appended; local-ipc.md, 5.4, points 6 and 13); nothing is
       appended. **Bound exceeded:** the connection is `Open` and the
       row is at its bound; nothing is appended. The daemon's caller is
       told which. The framework drops no mandatory event
       and decides nothing about the binding: which events are
       mandatory, how they are coalesced so the bound always holds,
       and what a refused append does to the binding are the endpoint
       specification's (for the adapter endpoint ADR 0004, S1; section
       13, Q6 of local-ipc.md lists what it must settle).
   - While a connection's ordinary occupancy is at or above its output
     budget, the daemon reads no frame from it but a `CANCEL` (5.6.4,
     rule 1). A terminal `REPLY` whose bytes are already reserved is
     still appended, after the frames already in the queue. Ordinary
     occupancy can pass the budget only
     by the funded terminal replies of requests already in flight, at
     most the requests-in-flight budget of them, each within its own
     reservation, so both accounts still hold.
   - The reserved reply slot is outside the output budget and is used
     only for rule 2's refusals or for the closing notice (5.4,
     point 13). While it holds an unwritten frame, nothing more is read
     from the connection but a `CANCEL` (5.6.4, rule 1).
5. **Release.** Every reservation is released exactly once, in both
   accounts, when its bytes are freed, with the checked counters of
   section 6. A buffer the operating system still owns (an overlapped
   read or write on Windows) is freed, and its reservation released,
   only after that operation's terminal completion and the end of its
   use (5.5, point 7). F2 to F5 and D1/D4 (5.6.4, rule 4) govern
   ownership through append, suppression, close and worker return.
   The connection retains its allowance, acquired open-per-caller
   place and connection count through release. It returns held
   handshake places on first Open or, if it never opened, at release.
6. **What is measured.** Every guarantee of this section is in
   requested bytes, as the XDR profile's ledger counts them (xdr.md 5.2,
   point 9), not the capacity an allocator returns `[D3 §5.2.9]`. An
   allocator's overhead per request and any surplus capacity are
   outside the accounts, and this specification states no byte bound
   for them. What it bounds is their number: every reservation states
   how many heap requests it covers, and the sum is the
   live-heap-requests budget of 5.2, point 8, reserved and released
   with the bytes. A deployment that needs a byte bound multiplies that
   count by its own allocator's worst overhead and surplus per request.
   Storage the operating system holds for a connection (socket buffers,
   the pipe buffers of 5.2, point 10) is outside both and is bounded by
   the connection count.
7. **Caller accounts.** The account record of a caller key exists
   exactly while the key has a live charge: a connection not yet
   released, a reservation, or a request whose worker has not returned.
   The record has a charge of its own, `ipc.overhead.caller` (256
   bytes, a ceiling asserted like rule 1's) in one heap request,
   reserved in the global account when the record is created and
   released when it is removed, so it is paid for however long detached work keeps it; a record that
   cannot be paid for fails admission's second step (5.4, point 2).
   It is removed with its last charge, so the records are at most the
   connections in all plus the requests still running after their
   connection closed, and those are bounded by the executor (5.6.4).
   No account, counter or mark outlives its last charge; the framework
   keeps no history per caller `[OWN]`.

So, in requested bytes, neither ceiling is passed, no caller can reserve
more than its own budget, and every admitted request's terminal reply is
paid for before its handler runs.

### 5.3 Versions

Not in this part: local-ipc.md, 5.3.

### 5.4 Decoding

The order of checks is local-ipc.md, 5.4. This part holds its points 2,
19 and 20.

**Accepting a connection (daemon)**

2. **Admission,** in two steps, each one atomic step under the
   daemon's admission lock `[OWN]`:
   - **At accept, before any read** (on the Windows control pipe,
     and any endpoint that adopts its rule, before the prefix read is
     started; elsewhere before the caller is read): the
     connection count, then the handshake budget for all callers, then
     the allowance of 5.2.1, rule 1 in the global account. A connection
     that fails any of them is closed without a read and without a
     reply, and is never counted. One that passes holds its place in
     the connection count and its allowance from this step until its
     release, and its handshake slot until it is `Open` or released,
     whichever is first (5.2, point 10, Handoffs, on every operating
     system).
   - **When the caller is known** (at once, still before any read;
     on the Windows control pipe at the capture, before any byte after
     the prefix is read): the handshake budget per caller key, then the
     allowance in the caller's account. A connection that fails either
     is closed without reading further and without a reply. So an
     attested caller holds at most its own handshake budget of
     handshake slots, on every operating system.
   - The open-per-caller budget is applied at `Hello` (point 5). Over
     it, the daemon still reads `Hello` (points 3 to 5) and replies
     `BUSY`, then closes, so the client can tell "busy" from a fault
     `[OWN]`. Such a connection is one of its caller's handshake slots
     while it lasts, so the per-caller handshake budget bounds them.

**The client**

19. **A stream, at the client** `[OWN]`. A client shows or acts on no
    part of a stream until the stream's terminal `REPLY` has been
    decoded and every check of points 12 and 18 has passed on every
    part and on the reply `[ADR 0004 N41.6: Firm]`. Until then it
    **stages** the parts, and it bounds what it stages:
    - at most the row's `parts_max` parts and `stream_bytes_max` bytes
      of part messages (5.2, point 11), counted with checked arithmetic
      as each `PART`'s length is read, before its body is read. The
      caller of the client library may set lower limits for a request,
      never higher;
    - an absolute **stream deadline** from the moment the `REQUEST` is
      written: the client's request deadline, at most 3,600 s;
    - one **staging budget** per client connection, shared by all its
      live requests: set by the caller of the client library, at most 64
      MiB. What is retained for a staged part is its body, the `length`
      − 16 bytes after the envelope, one entry, and the part's decoded
      value; the envelope is checked and not kept. Before a part's body
      is read the client reserves from that budget the body's bytes,
      `ipc.overhead.frame` and the part body's decode charge (5.2,
      point 7). The part is decoded once, as it arrives, to make its
      checks; the charge is then reduced to what the decoder's ledger
      recorded, and the value is kept with its body until the stream is
      shown or fails. Showing a stream decodes nothing and reserves
      nothing: every decode that can fail has finished before any part
      is shown, so a stream is shown whole or not at all. Staging is
      zeroed on release if the row is secret-bearing.
    - **Every other body a client decodes** is funded the same way,
      from the same budget: before the body of a `REPLY` (a stream's
      terminal reply and a reply with no parts alike) or of an `EVENT`
      is read, the client reserves the body's bytes and that body's
      decode charge, and holds them while the value lives. If the
      reservation fails, a `REPLY`'s body is discarded, its envelope
      closes the request id, and the request is failed as a
      request-level failure with no `CANCEL` (nothing is left to
      cancel); an `EVENT`'s body is discarded and the event is counted
      as dropped if its row is droppable, and the connection fails if
      its row is mandatory.

    Two kinds of failure are kept apart. A frame that breaks point 15
    (framing, envelope, a body that does not decode, `ExtensionOrder`,
    `ExtensionFlagMismatch`) **fails the connection**, as point 15
    says. A **request-level failure** leaves the connection open and
    fails only the request: a part that would pass a limit, a failed
    staging reservation, an unknown critical extension in a part
    (point 18), or local expiry before terminal-envelope acceptance
    (point 20, L2). For a stream the request deadline is its stream
    deadline. Point 20, L3 governs expiry after acceptance. For the
    listed failures, this is the **one failure transition** of a request,
    streaming or not, taken at most once per request id: on
    the first request-level failure the client releases what it staged,
    marks the request failed, queues one `CANCEL` (the only one that id
    ever gets), and starts the grace period `ipc.client.cancel_grace`
    (10 s) at that moment, whether or not the `CANCEL` can be written.
    From then on it reads that request's remaining frames by envelope:
    each envelope is checked as point 15 says, each body is discarded
    undecoded through the discard buffer, and the terminal `REPLY`'s
    envelope closes the request id. If the grace period ends, or a
    further `parts_max` parts are discarded, before that `REPLY`, the
    client fails the connection. That `parts_max` is the row's wire
    constant (5.2, point 11), never a lower limit the caller set. A
    daemon within this specification never passes it, since it enforces
    the same row limits. It can outlast the grace period: a claimed
    request on an outcome-unknown row ignores the `CANCEL` until the
    daemon's request deadline while live (5.6.4, rule 4). A `CANCEL` behind
    another frame waits while the daemon's reads are paused (5.6.4,
    rule 1). Aligning the grace period with the daemon's legal window
    is open (13.1, B6).
20. <a name="client-publication"></a>**Every request, at the client,** has a deadline set by the caller
    of the client library, at most 3,600 s `[OWN]`.

    **L1.** The client's request deadline runs on its own awake clock from
    writing the request. Serialize terminal-envelope acceptance, publication of
    the checked result, deadline notification and connection-end notification
    with the request's client lock. Read the local clock at each decision
    including immediately before publication. An arrived envelope can be offered
    to this lock while still awaiting acceptance. A fully validated value can
    await publication. A checked, in-time published 19 means nothing applied
    even on an outcome-unknown row. A checked, in-time published 21 (U,
    DeadlineOutcomeUnknown) means possibly applied. Both are per-request
    outcomes. L2–L4 do not publish an unchecked code. Never notify an id twice.

    | Row | First observable while unnotified | Notification and ownership handoff |
    |---|---|---|
    | L2 | Local deadline due, before terminal-envelope acceptance | Notify local unknown once. Use the failed-id transition of point 19 (one cancellation request and routing by envelope). If the terminal envelope is already the one being offered, pass **that very envelope** once to failed-id routing in this receive operation. Its checked identity closes the id on that drain path. Discard its remaining body through its existing owner. If none has arrived, route the first later terminal envelope the same way. |
    | L3 | Terminal envelope has been accepted, local expiry wins before checked publication, including after body validation | Notify local unknown once. Consume this terminal occurrence exactly once. There is no outstanding second terminal reply and no new CANCEL for this expiry. The existing receiving operation retains responsibility for any remaining body, decoded value, borrows, staging, wipe and release. If a body was already decoded, do not reread it. An invalid frame or later connection end still has the applicable connection disposition and cannot notify this id again. Detailed receive transitions and id reuse remain open under §13.1, B3 and B6. |
    | L4 | Connection ends before a mutating reply can be published | Notify an unnotified id once. The client queries daemon state before assuming the mutation's outcome. A local unknown or published U on a row declared outcome-unknown uses the action specified by that endpoint. A published 19 requires no unknown-outcome recovery. A later connection end never re-notifies a completed id. The state query establishes daemon state. Recovering the original reply requires its own endpoint guarantee. |

    **L5.** Draft control 1.0 and its synthetic 1.1 fixture define 19 and 21 (U)
    with the same meanings. Emit only statuses defined by the negotiated
    version. A real predecessor with different semantics requires a separate
    verified compatibility contract before approval. Both deadline statuses use
    the common RESULT_ERROR/IpcError encoding, contract zero, the existing
    bounds and fixed human-readable diagnostics under local-ipc.md §5.1.6 point
    2, local-ipc.md §7 point 2 and ADR 0004 O16. The diagnostic text carries no
    request-derived data, key material, another caller's names or paths outside
    the caller's projection. The fixed diagnostics are “request deadline
    exceeded” for code 19 and “request deadline exceeded, outcome unknown” for
    code 21 (DeadlineOutcomeUnknown). Unknown numeric codes display as number
    plus text. Adapter peers use the exact single version and byte equality of
    the whole-set schema digest on each end. The control digest is diagnostic.

### 5.5 Encoding

Points 1 to 6 and 8 are in local-ipc.md. The Windows rows of point 7's
table, and its ownership rule, are in local-ipc-windows.md.

7. **Named zeroisation places** `[ADR 0004 O28.2, O28.3: Firm]`. Secret
   bytes pass through transport buffers before and after the typed
   value, in both directions. Each place has a label, used in code at
   the place. A side that cannot know a frame is secret-bearing before
   it has read the envelope treats every buffer of that kind as secret,
   on an endpoint whose catalogue has a secret-bearing message in that
   direction `[OWN]`.

   | Label | Side | Buffer | Zeroed |
   |---|---|---|---|
   | `ipc-rx-frame` | daemon | the receive buffer for one frame's body, on an endpoint with a secret-bearing client message | before reuse or release, on every path: decoded, refused at any step, truncated, timed out, cancelled, connection closed, daemon stopping; and not before every value that borrows from it is dropped |
   | `ipc-rx-discard` | daemon | the discard buffer (5.2.1, rule 2) | each chunk before the next is read, and at release |
   | `ipc-tx-daemon-stage` | daemon | the encoder output for a secret-bearing reply, part or event, while it is built and while it is queued | after its last byte is written; and on every path that ends it unwritten or partly written: an encode error, a suppressed reply (5.4, point 13), a dropped event, a part refused after its reply (5.2.1, rule 4), a failed or timed-out write, the closing deadline, connection closed, daemon stopping |
   | `ipc-tx-stage` | client | the checked connection's staging buffer for a secret-bearing message | after the last byte is written or the write fails, on an encode error, and on cancel or close |
   | `ipc-rx-client` | client | the receive buffer for one frame, on an endpoint with a secret-bearing daemon message | before reuse or release, on every path: decoded, refused, truncated, timed out, connection failed or closed; and not before every value that borrows from it is dropped |
   | `ipc-rx-client-stage` | client | the staging storage of a stream whose row is secret-bearing (5.4, point 19) | at release, on every path: shown, failed, over a limit, cancelled, deadline, connection failed |
   | `ipc-rx-client-discard` | client | the client's discard buffer (5.4, point 19) | each chunk before the next is read, and at release |

   Each buffer is allocated once, before it is filled, at exactly the
   size reserved for it (a frame buffer: that frame's own body or framed
   size, never above its frame cap; a discard buffer: 4 KiB; a prefix
   buffer: 4 bytes), and never grown by reallocation while it may hold
   secret bytes `[OWN]`, so no copy is left behind (xdr.md 5.1,
   point 8). No secret-bearing
   frame is copied from one buffer to another on either side: the
   encoder's output is the buffer that is queued and written, and the
   receive buffer is the one the decoded value borrows from. Each
   buffer above is inside a reservation of 5.2.1 on the daemon and
   inside the client's own budget on the client. The token-specific
   places (what `aklog` reads to build a token) are the control endpoint
   specification's.

### 5.6 States and ordering

5.6.1 to 5.6.3 are in local-ipc.md.

#### 5.6.4 Ingress, turns and the executor

ADR 0004, C39, points 2 and 3 `[ADR 0004 C39.2, C39.3: Working]`,
applied to the IPC endpoints; the mechanisms are `[OWN]`.

1. **Ingress threads only read.** The threads that serve the endpoints
   read frames, run the checks of 5.4, points 7 to 13, handle `CANCEL`,
   deadlines, closes and cleanup themselves, and write queued output.
   They never run a handler and never wait: not for a peer (every read
   and write is non-blocking or overlapped, and a partial frame's state
   is kept in the connection's record), not for the executor (rule 3),
   and not for memory (a failed reservation is a result, 5.2.1).
   - **Turns.** An ingress thread serves the **runnable** connections in
     turns. A connection is runnable when it has input to read, queued
     output (the reserved reply slot included) that can be written, a
     deadline that has passed, or a completion to deliver (a result, a
     transport completion). A connection with only output to write is
     served like any other; no reply waits for more input. One turn
     serves one connection and does at most one frame's work: the bytes
     of at most one frame that can be read without waiting, that frame's
     checks, its decode and walk, its handoff or refusal, or one discard
     chunk. Then the thread takes the next turn. A frame cap bounds a
     turn's work.
   - **Order of turns.** Turns go round-robin over the caller keys that
     have a runnable connection, one turn per key, and within a key
     round-robin over that key's runnable connections. A caller with many
     connections, or one that sends an unbroken run of small, refused or
     cancelled frames, gets one turn per round like every other caller;
     every frame it sends, whatever its fate, costs it a turn.
   - A connection in Windows `PreAttestation` has no caller key and
     takes no turn: its one read belongs to the pipe driver and nothing
     is decoded for it.
   - A turn writes at most one frame's bytes of the connection's
     output, besides its one frame of input work.
   - **`CANCEL` under back-pressure.** While a connection's reads are
     paused (5.2.1, rule 4: its ordinary occupancy at or above its
     output budget, or its
     reserved reply slot full) the daemon still reads the next frame's
     length and envelope into the record, which needs no reservation. If
     the envelope fails 5.4, point 8, its fatal disposition still
     applies. In AwaitBinding, the gate of 5.4, point 6 then applies,
     including to a `CANCEL` or a second binding request. In Open, if
     that frame is a `CANCEL`, it is handled at once; any other frame
     waits at its envelope, body unread, until reading resumes. At
     most one envelope is read ahead. So a `CANCEL` that is the next
     frame in Open is always handled. One following another frame
     waits behind that frame until output drains, and until then the
     stream is ended only by its own budgets, its request deadline or
     the write deadline. This limit is accepted `[OWN]`: reading past a
     frame would need its body buffered, which is what the pause
     refuses. A frame whose body the daemon had begun to read when the
     pause began is read to its end, since its bytes are reserved, and
     is handled when reading resumes. D5 of rule 4 governs the first
     and last byte observations, an incomplete frame's saved budget and
     its resumption. A completed frame has no frame deadline even when
     it waits for handoff. The write deadline remains active on waiting
     output.
2. **Arrival and the request deadline.** The ingress thread records a
   frame's arrival when its 4-byte length is complete (5.4, point 7). An
   admitted request's deadline is its arrival plus the request deadline
   of 5.2, point 8, or its row's lower one; it is an absolute time on
   the awake clock, fixed at admission and never extended. Time spent
   reading the frame, waiting in the executor's queue and running all
   count. The frame and write deadlines of 5.2, point 8 govern the
   transport only.
3. **Handoff without waiting.** After 5.4, point 12, take O2's
   pre-handoff step with T already reserved. Only a live, unexpired
   Pending slot is offered to the executor in one call that returns at
   once. A full queue is a counted refusal. Submit `Busy` in O2's
   separate refusal step. At dequeue take O2's worker check before
   starting any handler. All three checks apply O3/O4, using the
   non-binding or binding rows there. Only an eligible live refusal
   selects `Busy`. The executor has a fixed set of workers (ADR 0004,
   C39, point 1) and its queue holds at most the executor-queue budget.
   - The queue is kept per caller key and served round-robin over the
     keys, one request per key per round. A caller's requests in flight,
     queued or running, are at most its per-caller budget, which is at
     most a quarter of the queue (5.2, point 9). So a caller cannot
     delay another caller's queued request by more than one request of
     its own per round, and cannot fill the queue alone.
   - **Workers.** With W workers, W at least 2, the executor starts a
     request only if its caller key then has fewer than ⌈W ÷ 2⌉
     running; the caller's further requests stay queued. So one caller
     never holds more than half the workers, rounded up, and at least
     one is left for the others. With one worker only the round-robin
     order is promised. Several callers together can still hold every
     worker until their deadlines (section 8).
   - Remove a queued request settled before a worker starts. Its slot
     transition selects any terminal intent. F1/F5 govern publication
     and release of the places actually acquired.
   - **A `NOTICE`** is never offered to the executor. Its consumer runs
     on the ingress thread inside the frame's turn, never waits, and
     does work bounded by the frame's size. A consumer that needs more
     than that puts the decoded notice on a queue its endpoint
     specification bounds in entries and bytes, with a call that returns
     at once; when that queue is full, the row's overload rule applies
     (5.2.1, rule 2). The notice's body and decode charge stay reserved,
     in both accounts, until the consumer has returned and any queued
     copy has been consumed.
4. <a name="server-transitions"></a>**The one-shot result slot and connection cutoff.** Each admitted request
   has one slot (ADR 0004, C39, point 3). The row names here also
   identify the decisions used in the other parts and the §10.5 cases.

   A daemon step observes the clock and locks (O), decides the connection
   event (C), selects the slot transition (S for non-binding, B for binding
   or Hello), publishes and accounts (F), then acts on the connection (D).
   All effects under one lock hold become visible together. Record the slot
   state and immutable terminal outcome, reply intent, funding and append,
   connection state, handler authority and storage ownership separately.
   A transport write, a worker return and the return of a transport borrow
   are separate observations. The worker checks its cancel token and
   deadline at cancellation points. Every handler wait is deadline-bounded.

   **O1.** Keep the connection state, its first enqueue cutoff instant `c` if
   any, active handshake/frame/write/closing due instants, and output already
   queued, including the reserved reply slot. A slot has a fixed deadline `d`
   on the daemon's awake clock (length prefix complete plus the configured
   request budget or the row's lower budget), its row kind,
   Pending/Claimed/Completed, and, on completion, its immutable outcome.
   Admission can leave the connection with no binding slot. Distinguish the
   right to finish claimed work, an outstanding handler return and ownership of
   its storage from the terminal state. This description specifies observations
   and obligations, without prescribing new counters or allocations per
   connection.

   **O2.** Every non-binding slot step, including a claim, a timer, a result, a
   cancellation or a dispatch with no append, takes the slot lock and then the
   connection's output lock. A connection-only step takes the output lock. The
   binding slot uses that same output lock exactly once. Only the binding
   opening step also takes the endpoint settlement lock, after the output lock.
   Read the awake clock as `now` after acquiring all locks for the step,
   including after any wait for settlement. Take no distinct slot lock while
   holding the output lock. A timer delivers an occasion to check these facts.
   Its scheduled callback and the physical arrival of bytes supply neither the
   clock reading nor an observed peer close.

   Rule 3 uses these slot steps for every admitted request, with T already
   reserved. Pre-admission checks and funding retain their order.

   - **Before handoff**, after local-ipc.md §5.4 point 12's checks, run O3/O4.
     Use S1/S2/S6 for a Pending non-binding slot, or S12 if already Completed.
     For an admitted binding use the shared output/slot lock once and
     B1/B2/B4/B7. Only a check that leaves the slot Pending with no cutoff and
     no expiry proceeds to the existing immediate executor offer. Every other
     result leaves the request unoffered, including a close before d and an
     already Completed slot.
   - **If that offer reports a full queue**, submit Busy as a pre-worker
     refusal to its own slot step. Read the clock and apply O3/O4 again under
     the applicable locks. For non-binding use S1/S2/S4/S12. For binding use
     the shared lock once and B1/B2/B4/B5. Only a live Pending slot with no
     ranked cause selects Busy from the admitted T. B5 then takes D2. An
     intervening cutoff, expiry or prior completion takes its own row. Apply
     F1/F2/F5 to the selected outcome. The executor's refusal cannot append a
     frame on its own.
   - **At worker dequeue**, recheck under the same slot locks and O3/O4 before
     running the handler. Only a still-Pending, live and unexpired request
     proceeds, using S6 or B7. A check that settles close or expiry, or finds a
     slot already Completed, takes the applicable S1/S2/S12 or B1/B2/B4 row and
     starts no handler. Neither checking a binding request nor returning a
     full-queue refusal is a binding opening step.

   **O3.** If a prior `c` exists, retain its instant and original cutoff
   disposition. Otherwise test all active connection deadlines at this reading
   **before** any progress, publication, retirement or change of state. A
   handshake, frame or write deadline due at or before `now` gives C1 for the
   earliest due instant. Simultaneous earliest deadlines have one identical
   immediate-close action and one recorded instant. Only if none is due, an
   observed peer close, silent refusal, fatal event or stop in C2–C5
   establishes the indicated first cutoff at `now`, **before** deciding the
   affected slot. If neither applies there is no pre-existing cutoff for this
   step. A refusal produced by a successful reply decision is a different event
   boundary (D2). It appends its authorized reply and then creates its own
   cutoff in the same hold. It never outranks an earlier C1–C5 decision.

   **O4.** For a slot use the `c` established so far, if any. Rank **close**
   when `c < d`. Otherwise rank **expiry** when `now ≥ d`. Otherwise rank
   **none**. In particular an unset `c` permits expiry and equality ranks
   expiry. The ranked cause fixes a terminal outcome only where S or B directs
   it. Cutoff independently governs eligibility to append. A result computed
   earlier but first offered now is observed in this step.

   **O5.** On the first cutoff finish the affected Pending binding slot using
   B1 in this same hold, including when the connection event has no explicit
   slot argument. Leave an absent slot absent. Stop reading for new work and
   signal cancellation points subject to S8. On unlocking, ingress dispatches
   the cutoff once to each other non-binding slot still Pending or Claimed at
   cutoff, using O2–O4. Handle a current non-binding slot as part of its own
   step and exclude it from a second dispatch for the same cutoff. A slot
   completed in the interval remains absorbing. Schedule the sweep once even if
   multiple timers, progress observations or workers discover the same cutoff.
   Keep the necessary request and connection records reachable through their
   existing owners. A completed binding is never dispatched separately.

   **Connection decisions before slot arbitration**

   | Row | First applicable event, with O3 ordering | Connection result, output and slot input |
   |---|---|---|
   | C1 | Active handshake, frame or write deadline due before any first cutoff | Record earliest due instant, enter Closed immediately, no notice, no new write. Give the slot O4. |
   | C2 | Peer close, before any first cutoff | Record observation instant, enter Closed immediately, no notice. Give the slot O4. |
   | C3 | Silent handshake refusal from the applicable Hello length, magic or decode checks | Record observation instant, Closed immediately with no reply. No binding slot. |
   | C4 | Fatal protocol disposition in **AwaitBinding or Open** (includes the binding gate, body decode and fatal extension dispositions) | Record observation instant, enter Closing. If the reserved reply slot is free, put exactly one closing notice there, after all previously queued output, using F3. If occupied, retain its original frame and position. Give any binding slot O4 before releasing the lock. |
   | C5 | Daemon stop before any first cutoff | Record observation instant, enter Closing without notice, give the slot O4. |
   | C6 | Earlier cutoff, or none of C1–C5 | Keep the existing disposition and use O4. Process a permitted drain or terminal-completion observation under D3/D4. No subsequent event creates a second cutoff or notice. With no cutoff continue to S/B and other live actions. |

   **Non-binding slots**

   In the table, “offer” means the sole handler result or the pre-worker/read
   refusal for this admission. “Check” includes a deadline check and close
   dispatch. `H` is a handler's own result. `U` denotes framework status 21
   (DeadlineOutcomeUnknown), the post-claim deadline outcome on a row declared
   outcome-unknown. An intent invokes F1 exactly once on transition to
   Completed. A locally closed outcome has no reply intent. Inputs to a slot
   are legitimate events for its current role, including late events on a
   Completed slot. A mutating handler offers its single claim immediately
   before its first change. A handler has at most one successful claim and one
   actual return.

   | Row | From, cause and event | New state, terminal reply intent, authority or result accounting |
   |---|---|---|
   | S1 | Pending, **close**, any | Completed(closed), no intent. A claim fails, no mutation. Dispose of a read/refusal result offered now or later via F4. |
   | S2 | Pending, **expiry**, any | Completed(code 19), intent 19 from T. A claim fails, no mutation. Signal an unclaimed handler to stop at its next cancellation point. Dispose of an offered pre-claim result via F4. |
   | S3 | Pending, **none**, claim | Claimed, no intent. A mutating handler alone receives authority for its one claimed mutation. |
   | S4 | Pending, **none**, offer | Completed(offered result), intent using F2. An unclaimed handler can only report a read or refusal. |
   | S5 | Pending, **none**, CANCEL | Completed(cancel result), intent from T, signal the handler to stop. Non-streaming uses Cancelled. The streaming row uses its declared cancellation form. No mutation. |
   | S6 | Pending, **none**, check | Pending, no intent. A premature timer has no effect. |
   | S7 | Claimed ordinary, any cause, return | Completed(H), intent H, including success. A cutoff can suppress this intent. |
   | S8 | Claimed ordinary, any cause, CANCEL/check, or Claimed outcome-unknown, **close/none**, CANCEL/check | Claimed, no intent. Preserve authority to finish the claimed mutation. CANCEL cannot revoke it. Close, CANCEL or expiry at a bounded wait (including a PART waiting for output) can end that wait and stop further stream production. It starts no additional work, rolls back no claimed effect, and does not redirect the slot to an early-end terminal result. Ordinary post-claim work is locally bounded and waits on no peer or server. The endpoint must define how an outcome-unknown handler finishes the claimed operation when a local wait ends. |
   | S9 | Claimed outcome-unknown, **none**, return | Completed(H), intent H. |
   | S10 | Claimed outcome-unknown, **close**, return | Completed(H), intent H suppressed by F1. Count the one actual unpublished claimed return under F4. |
   | S11 | Claimed outcome-unknown, **expiry**, return or CANCEL/check | Completed(U), intent U from T. A return offered now is discarded and accounted under F4. Otherwise leave that one obligation for the actual return under S12. Retain S8's claimed authority through its completion and its existing bounds. |
   | S12 | Completed, any cause, any event | Preserve outcome. No second intent, claim or application effect from this event. The one outstanding return on a previously claimed U completion is discharged under F4. Release other unused inputs under F4/F5. |

   Valid budget cuts in streaming work retain the row's declared early-end
   form. At every competing terminal offer S1–S12 decide the result first. A
   selection of 19 or U uses the common framework error even for a stream with
   a declared RESULT_OK early end. Every PART append checks cutoff and the
   terminal-queued mark under the output lock. Stopping stream production
   conveys no new authority to change the claimed mutation.

   **Hello and binding slots**

   Hello success/refusal uses the existing preallocated handshake record. The
   Hello open-per-caller check and acquisition remain one admission-lock action
   as in local-ipc.md §5.4 point 5. A successful Hello for an endpoint
   requiring binding already holds that place while AwaitBinding. If a cutoff
   wins after it was acquired, return the held place at connection release
   under F5. Acquiring a place does not open a cut-off connection.

   | Row | Preconditions after O3, in order within each phase | Slot, connection, funding and settlement result |
   |---|---|---|
   | B0 | Hello disposition for AwaitHello, including a delayed decision after a cutoff ended that phase | With an earlier or same-step cutoff, keep C's disposition and skip the entire Hello action. Only while still in AwaitHello with no cutoff, append the funded HelloReply first. For ACCEPTED enter Open and D1, or enter AwaitBinding retaining handshake time and places. For a reply-bearing refusal take D2 with that HelloReply as last output. |
   | B1 | Binding event or affected binding, cutoff in effect | If Pending, close cause gives Completed(closed) with no intent. Expiry gives Completed(19) with T intent suppressed by F1. If absent or Completed, leave it so and create no intent. No validation, application or opening. Drop unused Prepare data when safe. Connection follows C/D. Applies in Closing, immediate Closed and a later release path through existing owners. |
   | B2 | No cutoff, Completed binding or a delayed event for that slot after Open | Preserve settlement, state and slot. No new intent or handshake release. A fresh connection event still uses O3/C. |
   | B3 | AwaitBinding, no slot, no cutoff, one matching binding REQUEST | After local-ipc.md §5.4 point 8 apply the existing one-binding-request gate before catalogue checks, including during a permitted read-ahead. Any other legal-envelope frame goes to C4/NotBound. For an eligible request, a point 9a refusal, point 10 refusal or failure of the **combined body + decode + T** reservation at point 11 has no slot. Consume exactly its remaining body by the existing bounded discard rule, then under O2/O3 use the connection reserve F3 and D2 if still live. If a connection deadline or close wins during discard, C applies with no new reply. On successful combined reservation, install Pending before body decode. If d is already due, B4 applies at admission. Exclude any second binding request while the first is in flight. |
   | B4 | AwaitBinding, Pending, no cutoff, expiry | Completed(19), intent from T, then D2. No validation or apply. Covers timer, opening, handoff and dequeue. Each binding slot observation checks this before a normal binding action. |
   | B5 | AwaitBinding, Pending, no cutoff or expiry, pre-worker terminal or Prepare refuses | Completed(failure), intent from T, then D2. Covers an unknown critical extension, full executor, working-set reservation failure and a read-only negative verdict. Fatal dispositions were C4. |
   | B6 | AwaitBinding, Pending, no cutoff or expiry, Prepare succeeded, serialized opening | Validate the prepared capability identity against live registration and revocation, mount/root, and target availability. A refusal is Completed(validation code), intent from T, then D2. On success consume the capability and insert the prepared registration entry, complete the slot with success, append its encoded successful reply from W, then enter Open and take D1. All in O2's one hold. No step after successful validation in this success branch can allocate, wait on a peer, or fail. |
   | B7 | AwaitBinding, no cutoff, no preceding B action due | Retain state and existing slot. Before opening, the handler only reads, allocates within its acquired W and prepares its verdict, fully initialized entry and encoded success frame including queue entry. A positive verdict authorizes B6 validation only. The generator rejects an outcome-unknown binding row or a binding row of any kind other than plain request. Binding has no ordinary claim. Only B6 applies, bounded to one registration entry and with no I/O, callbacks or external wait. The endpoint specification must establish these prerequisites. |

   The connection's frame gate operates whether a binding slot is present or
   absent. Frame disposition is an input to C4 before B1–B7, so an observed
   fatal event cannot turn into a request rejection with a live reply. In
   AwaitBinding neither PART nor EVENT is emitted.

   **Publication, storage and delivery**

   **F1.** A newly terminal reply intent appends once under the current
   output-lock hold if no cutoff is in effect at **that** point. Otherwise
   suppress once. Record publication suppression separately by intent kind
   (framework terminal or handler-built result). C4's reserved closing notice
   is the only allowed cutoff-time insertion. A closed slot with no intent, an
   already Completed event and subsequent non-delivery of an appended frame
   create no suppression observation. Never sum wire suppression with F4's
   handler-return count to derive slot accounting.

   **F2.** T is *this admitted request's* terminal capacity. W here denotes the
   handler's reserved working set (§5.2.1, rule 3). A framework reply or an
   existing fallback terminal, including 19/U, uses T. Transferring T to its
   frame and entry keeps the charge continuously in both accounts through
   write/discard. A handler-built reply selected for append transfers the frame
   and entry charge from W to output, releases the unused T when safe and needs
   no further capacity check or allocation at append. The same funding applies
   to a handler-built error already encoded in W. A binding failure always has
   the explicit funding in B3/B5/B6. When a selected terminal is suppressed the
   unpublished allocation has no queue owner. Give it and any unused
   reservation back only under F4/F5. The connection notice/refusal reserve and
   the handshake record have their own owners.

   **F3.** A pre-admission binding refusal and a C4 fatal notice use the
   connection's standing reserved reply slot outside ordinary occupancy. It
   remains charged within the allowance. B3 discards through the existing fixed
   buffer, wiping each completed chunk before reuse and applying D4 if a
   transport still borrows it. An occupied slot cannot be replaced, and an
   earlier frame retains its order relative to earlier and later appends. B3
   may consume a new eligible request for refusal only when the reserve is
   available under the existing read-pause rule. An in-flight valid terminal
   reply funded by T/W can append above ordinary output headroom as §5.2.1
   permits. The reserved notice, if appended, is last.

   **F4.** Count a displaced **claimed outcome-unknown handler return** once,
   at the actual return, in S10 (unpublished own result) or S11/S12 (own result
   discarded in favor of U). Completing U without a result creates an
   obligation, never a counted return by itself. One actual return discharges
   it, even if the connection is already released. There is no such count for a
   Pending read/refusal, an ordinary handler or a timely successful unknown
   return. Each actual worker still relinquishes its results and references,
   including uncounted discarded results. A counted return can coexist with a
   counted suppression in a different measure. Neither is a storage-release
   signal.

   **F5.** Preserve each existing allocation/charge and its current owner until
   its use and last borrow end, wipe where required, release exactly once in
   the accounts that hold it. Bytes/entries explicitly transferred to output
   stay with output. A still-running worker keeps its remaining
   body/decode/work reservations, per-caller place and executor place through
   actual return, even after publication or connection release, and its
   per-connection place while the connection lives. An admitted request removed
   before running returns only places actually acquired, drops decoded values,
   and returns body/decode storage when borrows end. An admitted slot completed
   as Completed(closed) under S1 or B1 has no reply intent. Return its unused T
   exactly once in both accounts when its storage is safe to release, even when
   no worker ran. This creates no F1 suppression observation. An unused T also
   returns after suppression or an alternatively funded publication when safe.
   Pre-admission refusal acquires none of the request's places or T. The
   connection keeps its allowance, open-per-caller place if acquired, and
   connection count until release. Return each held handshake place exactly
   once, at first Open (D1) or, for never-Open, at release. Record which were
   actually acquired.

   **D1.** Entering Open retires the handshake deadline and returns held global
   and per-caller handshake places. AwaitBinding retains them and its deadline.

   **D2.** A live, funded refusal that closes the handshake or binding appends
   first, then takes the first cutoff at the same `now`. Retire the handshake
   deadline, enter Closing, start the closing budget, add no notice. A failure
   with no authorized reply instead follows its silent/fatal C row. Every first
   cutoff retires handshake and active ingress deadlines. Retirement of the
   clock does not free a handshake place. Every entry to Closing also starts
   its closing deadline and applies D3.

   **D3.** In Closing drain the ordinary queue, any pre-existing reserved
   reply, any handshake output, and a C4 notice if added, in append order,
   including the balance of a write in progress. Before starting or advancing a
   write, test the active write and closing deadlines. The first of queue
   **and** reserved slot and handshake output drained, an unusable transport,
   or either due deadline ends the drain and enters Closed. A later observation
   never rewrites `c`. Immediate Closed starts no new writes. In either route
   abandon unsent frames under F5 and return still-borrowed storage under D4.
   An append makes a frame eligible for delivery. Only completed write progress
   establishes bytes delivered.

   **D4.** On Windows, Closed with outstanding operations passes to Draining,
   requests cancellation once, starts no new operation and retains its borrowed
   buffers, connection and held handshake places. A short positive completion
   on a live path returns the buffer with its charge and records only that
   progress. Continue from its offset while live. At close a late completion
   returns the borrow and cannot activate new input or output. On abandonment,
   or once all bytes are consumed/written and values borrowing them are gone,
   wipe the applicable named buffer and release its charge. Terminal completion
   of **every** started operation and disconnect precede connection
   release/reuse. A never-completing operation stays counted, including held
   handshake places, through the existing stuck diagnostic. On Linux/macOS
   connection release at Closed follows the existing transport contract. In all
   cases outstanding workers still have F5 obligations.

   **D5.** Under O2/O3, establish the handshake due instant at accept. Start an
   incoming frame's active budget when its **first** byte (including prefix) is
   observed under the output lock. On every read completion check all active
   deadlines before crediting bytes. The last observed byte retires the frame
   deadline in that hold, including a zero-body envelope, completed discard,
   and a frame waiting for its handler/handoff. An incomplete parked frame with
   unread body saves its positive remaining budget and clears its active due
   instant. On resume check other active deadlines first, then restore exactly
   the saved time. Only a genuinely incomplete frame can resume. A body already
   started when reading pauses follows the existing finish-and-hold rule. On a
   write, start the write due instant when output first waits, renew only on
   observed positive progress with output remaining, and clear when none
   remains. Appending behind waiting output never renews it. Closing still
   allows timely write progress under D3. At an active due instant, the
   deadline wins over progress, parking, handoff or resume. A completion may
   still return the transport borrow under D4. A stale timer after
   progress/retirement rechecks the current active instants. For byte
   observations a physical transfer time inferred outside the lock never
   changes an instant retrospectively.

5. **A request is charged until its worker returns.** F2 to F5 above
   distinguish transferred output from the running worker's residual
   holdings. The worker keeps its per-caller and executor places and,
   while the connection lives, its per-connection place. It still
   counts after cancellation, terminal publication or connection
   release. A caller cannot start more work by abandoning old work.
6. **No work past the worker's return.** When a handler returns, its
   request's work has ended. An operation whose effect continues in the
   daemon afterwards (a store that is "not yet stored", ADR 0004, C9)
   continues under that subsystem's own bounded queues and budgets, as
   its endpoint specification names, never under the request.

## 6. Arithmetic

| Computation | Bound | At overflow or excess |
|---|---|---|
| in-flight counters (global and per caller key), heap-request, output-queue and terminal-capacity counters | each ≤ its budget | `checked_add` before a reservation, in both accounts or neither; subtraction only of what was added; a failure is a failed reservation or back-pressure, never a wrap |
| ordinary occupancy + a frame's whole charge (framed size + `ipc.overhead.frame`) | ≤ the output budget for a `PART` or a droppable `EVENT` | `checked_add`; above the budget the frame is not built |
| mandatory occupancy + a row's largest whole charge (its largest framed event + `ipc.overhead.frame`), per pending event | ≤ M | `checked_add`; a row at its pending bound refuses the append to its caller (5.2.1, rule 4) |
| the allowance A and the largest request reservation R, from configured values | budgets ≤ their ceilings | 64-bit `checked_add` and `checked_mul` at validation; overflow refuses the configuration |
| arrival + the request deadline | deadline ≤ 3,600 s | the checked addition of `ironafs-time`'s deadline type; overflow refuses the request as `Internal` |
| per-caller and total connection counters; requests in flight per connection and per caller key; executor queue entries; parts and part bytes sent | ≤ their budgets | compared before the increment; never wraps |
| client: parts staged + 1; part bytes staged + a part's `length`; parts discarded + 1 | ≤ `parts_max`; ≤ `stream_bytes_max`; ≤ `parts_max` | `checked_add` before the part's body is read; above the bound fails the request (5.4, point 19) |

`[OWN]` for every row. The other rows are in local-ipc.md, section 6.

## 7. Errors and failure

The codes are local-ipc.md, section 7.

## 8. Security

The rows of local-ipc.md, section 8's table that rest on this part:

| Who | Could try | Stopped by |
|---|---|---|
| Any local user | take every connection or slot | the per-caller handshake and open-connection budgets on every operating system (5.2, point 8; 5.4, point 2); handshake and frame deadlines |
| Any local user | take the shared memory, the readers or the executor while inside its connection limits | the per-caller byte account and request budget (5.2.1; 5.2, point 8); one turn per caller per round, whatever the frames are (5.6.4, rule 1); a per-caller share of the executor's queue, served round-robin, and at most half the workers, rounded up (5.6.4, rule 3); a caller's account at most half the global byte budget (5.2, point 9); requests charged until their worker returns (5.6.4, rule 5). Residual: many distinct callers together can fill the executor; each then gets a retryable `Busy` |
| Any local user | keep work running by abandoning it | the request deadline from arrival; cancellation on close; slots and bytes held until the worker returns (5.6.4, rules 2, 4 and 5) |
| A slow or stalled reader | hold the daemon's memory | the output budget, checked against each whole frame; the write and closing deadlines; one frame of input at a time; both accounts (5.2.1) |
| Any local user | exhaust the budget so requests go unanswered, or desynchronise the stream with refused frames | terminal capacity reserved before the handler; the reserved reply slot; every length, envelope, catalogue and authority check before the first reservation, and a refused body discarded to its exact length, unvalidated (5.2.1, rule 2); the per-caller account |

## 9. How the invariants are kept

| Invariant | Kept by | Test that fails if broken |
|---|---|---|
| C39.2: ingress separate from execution; handoff without blocking; a full executor is a counted, retryable error | 5.6.4, rules 1 and 3; 5.4, point 14 | `ingress_never_blocks`; `executor_full_retryable`; `fair_turns` |
| C16.6: an epoch advance is never dropped; space for it is kept free | the space and the order only: M reserved in every connection's allowance, a mandatory occupancy apart from the output budget, appended in order (5.2.1, rules 1 and 4). That the epoch advance is a mandatory row, its coalescing and the fence are the adapter endpoint specification's (local-ipc.md, section 13, Q6) | `mandatory_event_reserved`; the rest with the adapter endpoint specification |
| C39.3: one-shot result slots with a deadline from arrival and a cancel token; every queue bounded in bytes | 5.6.4, rules 2, 4 and 5; 5.6.3, rule 3; 5.2, point 8; 5.2.1 | `request_deadline`; `charged_until_worker_returns`; `cancel_cases`; `stalled_reader`; `output_admission`; `global_budget_exhausted`; `caps_per_caller` |
| O28.2, O28.3: zeroisation at named places | 5.5, point 7 | `secret_buffers_wiped` |
| Constraint 4, its byte limits: every byte held for a connection is inside a budget | 5.2, points 8 and 9; 5.2.1; section 6 | `global_budget_exhausted`; `caps_per_caller`; `config_bounds` |

## 10. Tests

Paths and conventions are those of local-ipc.md, section 10. 10.1, 10.3
and 10.4 are in local-ipc.md.

### 10.2 Round-trip properties

Item 7 of local-ipc.md, 10.2's list:

7. For every reservation sequence the seeded generator makes (admit,
   refuse, decode, reply, cancel, close, in any order), each account
   returns to zero when the last charge is released, the two accounts
   never disagree, and no caller's account passes its budget. For
   request-owned T and W, distinguish transfers from releases and check
   the actual final owner under F2 to F5, including R6 and B8/B12.

### 10.5 Acceptance cases

- `admission_order`: with a stand-in transport that records every call,
  a connection over the connection count, over the handshake budget, or
  without room for its allowance is closed with zero reads, on each
  operating system's transport (on the Windows stand-in, with no prefix
  read started); one over its caller's handshake budget is closed with
  no read after the caller is known.
- `refusal_consumes_body`: 10.3's refused requests with bodies, on the
  ordinary path and with the in-flight budget exhausted: the same code
  each time (or `Busy`, only for a request that passed the checks
  before reservation), the body
  discarded in zeroed chunks, the following request answered; a
  `NOTICE` with a bad envelope, an unknown number or no authority is
  fatal on both paths; a known, authorised one under exhaustion follows
  its row's overload rule whether its body is well formed or not.
  Paired cases, each for a known, authorised `REQUEST` and `NOTICE`
  with a malformed body: with the reservation made, fatal; with the
  reservation failed, `Busy` or the row's overload rule. A well-formed
  notice with the reservation made is consumed.
- `output_admission`: a `PART` and a droppable `EVENT` that would take
  the queue one byte past its budget are not built (the part waits, the
  event is dropped and counted); ordinary occupancy passes the output budget
  only by funded terminal replies, and mandatory events are counted
  apart from it. Two producers racing
  for the last headroom: one fits, the other waits or is dropped. A
  streaming stand-in handler that passes its last cancellation check
  and then appends a `PART`, raced with a `CANCEL` and with the
  deadline completing its slot: the part is queued before the terminal
  reply or not at all, never after it, and a part not queued has its
  charge released. A
  terminal reply from terminal capacity needs no reservation with both
  accounts at their budgets, its queue entry included.
- `mandatory_event_reserved`: on a test endpoint with a mandatory event
  row, with the output queue at its budget, both accounts exhausted and
  the reader stalled, the mandatory event is appended behind the frames
  already there and, when the reader resumes, is written after them and
  before anything appended later; once written, its space in M is free
  again and a second mandatory event is appended under the same
  saturation; with reads paused and a stream filling the queue, a
  `CANCEL` that is the next frame is still handled, one sent behind
  another request waits until output drains, a frame parked at its
  envelope for longer than the frame deadline is not closed for it and
  is read when reading resumes, and a frame half read when the pause
  began is read to its end and handled afterwards (5.6.4, rule
  1); an append past the row's declared bound is refused to its caller
  as bound exceeded and nothing queued is lost; with every row at
  exactly its bound, mandatory occupancy equals M and each append up to
  it succeeded; an append raced with the closing step is either queued
  before the closing notice or answered not eligible. Observe any
  later delivery separately (D3); an append in `AwaitBinding` is not eligible.
- `stalled_reader`, `global_budget_exhausted`, `slow_peer`,
  `caps_per_caller`: the budgets of 5.2, point 8 and the reservation
  rules of 5.2.1, with allocator and counter checks: one caller at its
  byte budget gets `Busy` while a second caller's requests still run;
  every allocation, the decoder's and `Hello`'s `client_name` included,
  is inside a reservation: of both accounts, except the three charges
  that 5.2.1 makes in the global account only (a pipe endpoint's
  standing connect blocks, a connection's allowance before its caller is known,
  a caller's account record), which are checked against the global
  account alone; the decode charge is
  reduced to the ledgers' total only after the extension walk; heap
  requests stay within their budget; a caller's account record is gone
  after its last charge, and stays paid for while a detached worker
  keeps it after its connection's allowance was released; listener
  blocks and the capture scratch are inside a reservation before they
  are allocated; with one caller's account at its byte budget, the
  global account itself still shows free at least the other half of
  the global budget less the global-only charges then live. This is
  asserted on the global account, whatever any other caller's own
  budget lets it take.
- `fair_turns`, `ingress_never_blocks`: one caller with its full number
  of connections sending small, unknown and cancelled frames without
  pause, and a second caller with one connection: the second's request
  is read within one round and its latency stays within a stated bound;
  with every worker held by a stand-in handler, ingress still serves
  `CANCEL`, closes and deadlines; a reply queued for a client that
  sends nothing more is written without waiting for input; one caller
  never runs on more than half the workers, rounded up.
- `executor_full_retryable`: with the queue full and a live Pending
  request before its deadline, the refusal selects `Busy` from T. The
  refusal is counted, nothing was applied and the same request
  succeeds when sent again; one caller cannot take more than its share
  of the queue.
- `request_deadline`, `cancel_cases`: use the
  [deadline and cancellation cases below](#request-deadlines-and-cancellation).
  A notice consumer's queue at its bound still applies the row's
  overload rule without making ingress wait.
- `charged_until_worker_returns`: a caller that sends its budget of
  requests to a held handler and disconnects cannot start more from a
  new connection until workers return. Each worker's residual storage
  stays charged and output owns any transferred frame (F2/F5, case R6).
- `client_stream_budget`: a stand-in daemon sends one part too many, one
  byte too many, a part with an unknown critical extension followed by
  more parts, and a stream that never ends: the client shows no part in
  any case, sends one `CANCEL`, stages nothing further, and fails the
  connection at the grace limit, also when the `CANCEL` cannot be
  written; a part that does not decode fails the connection at once;
  after a request-level failure the terminal reply's envelope closes the
  id and the connection serves another request; two streams together
  never stage more than the connection's staging budget; with the
  allocator made to fail at each point, a stream is shown whole or not
  at all, and showing allocates nothing; a reply with no parts and an
  event are decoded only inside a reservation; a late part and the late
  reply of a failed id are discarded undecoded, a malformed body among
  them included; a well-formed stream is shown only after its terminal
  reply.
- `config_bounds`: each policy budget at 0, at its ceiling, and one
  above; each rule of 5.2, point 9 broken; refused whole at start and on
  reload.
- `secret_buffers_wiped`: each label of 5.5, point 7, on the daemon and
  on the client, on each path it names, with a test hook that inspects
  the buffer at release; a test catalogue with a secret-bearing request,
  reply, part and event covers both directions. One case, with a
  stand-in transport: a secret-bearing write that has written part of
  its frame times out, the connection closes, and the write's terminal
  completion arrives afterwards; the buffer is neither zeroed nor freed
  before that completion and is zeroed at it.

#### Request deadlines and cancellation

These are specification examples for a stand-in clock, local registration
table, synthetic rows and instrumented buffer owners. Times in these
examples and the binding and wire cases are arbitrary monotonic ticks. Capture the selected transition row, old/new slot
and connection, first cutoff, queue before/after, notice and write-start
order, mutation and apply counts, actual handler returns, rejected
publications by intent kind, storage owner, and release count. Keep the
server and client clocks independent. These are written cases. Executable
cases belong to issue #95 and Windows measurements to the Windows gate.

The cases for `request_deadline`, `cancel_cases` and
`charged_until_worker_returns` use the names of 5.6.4, rule 4.
U denotes code 21, T the admitted request's terminal capacity and W
the worker's reserved working set.

Use an ordinary row, an outcome-unknown mutating row and a read. In each row
that claims, the stand-in counts changes to one local value. In the two
paired traces below admit or claim before tick 5. Fix `d=5`, frame due at 10
and worker return at 14. For the delivered variant handle the request timer
at 5 and the frame deadline at 10. For the held variant deliver neither
until the first output-lock observation at 12, then dispatch the cutoff.
Inspect again following the actual return at 14.

| Slot | Timer delivery | Slot after expiry and after return | F4 claimed-return count before/after return | F1 framework suppressions | Queue observation |
|---|---|---|---|---|---|
| Claimed outcome-unknown | Delivered | Completed(U) both times | 0 / 1 | 0 | U appended at 5 |
| Claimed outcome-unknown | Held | Completed(U) both times | 0 / 1 | 1 | No append at 12 or 14 |
| Pending read | Delivered | Completed(19) both times | 0 / 0 | 0 | 19 appended at 5 |
| Pending read | Held | Completed(19) both times | 0 / 0 | 1 | No append at 12 or 14 |

An appended reply in the delivered variants may be written before the cutoff
or still queued at immediate close. Separate write observation determines
which occurred. Repeat with return as the first post-expiry actor to cover
S11 counting a return in the same step (exactly one). Repeat the
close-dispatch notification and timer after return. Both counters retain
their previous values. See [O3 to O5, S2/S11/S12,
F1/F4/D3](#server-transitions).

| Case | Stimulus and expected observations |
|---|---|
| R1. Unset cutoff | Without a due connection deadline, check at 4, d=5. Pending remains Pending. Claim at 4 succeeds. On a fresh Pending slot claim at 5 fails and completes 19 from T with zero changes. A live read/refusal at 4 completes its own result. A returning read at 5 completes 19 and gives back the unused result. Separately, start with an ordinary request whose prefix sets d=5. Hold its timer and let time reach d by the successful combined body/decode/T reservation. Observe Pending with T funded and no reply at reservation. Complete the required body and extension checks. With no cutoff, the post-admission pre-handoff check observes expiry, completes 19 from the existing T and appends once, with zero executor offers, worker starts or mutations. On a passing control finish the same checks and pre-handoff step at 4. Expect one offer and no deadline reply. A refused pre-admission reservation still follows its existing refusal path with no T or executor offer. |
| R1a. Non-binding handoff and full executor | With d=5 and the first frame cutoff due at 3, hold timers and run the pre-handoff check at 4. It records c=3, completes the Pending slot as Completed(closed), and makes zero executor offers even though d is in the future. Repeat with a previously Completed slot and observe its original outcome and zero offers. Separately, allow one live offer at 4 to return queue full. Process the refusal at 4 with no intervening event. Expect one Busy from T, connection Open and no worker. Repeat with the refusal processed at 5 with no cutoff. Expect 19 from T. With a new cutoff before d, the delayed refusal yields no Busy, intent or append. With a completion already recorded, observe no second intent or append. |
| R2. Earlier cutoff | Connection deadline due 5, d=10, first step at 12. Compare an on-time cutoff at 5. Pending claim fails, completed closed, zero mutations and no intent. A Claimed outcome-unknown stays Claimed through dispatch, returns its own H at 14, unpublished, F4=1, suppressed handler intent=1. An ordinary Claimed slot returns its own H after cutoff, unpublished, F4=0, suppressed handler intent=1. No new write starts. Also observe a live fatal disposition at 6 with d=7 and deliver request timer later. The cutoff records 6, retains its Closing drain and takes the close-first slot rows. |
| R3. Later cutoff and tie | Hold timers across d=5 and connection due 10. Expect the held variants above. Repeat with c=d=7 and a step at 8. Pending completes 19 and Claimed outcome-unknown completes U, both suppressed. An ordinary Claimed handler preserves H. With an observed fatal event at 9 and d=7, record c=9 first, take expiry for the slot, suppress its intent. A later, newly noticed deadline never backdates c. |
| R4. Locks held over both deadlines | Block the ordinary slot/output step from acquiring its required locks until after the clock crosses both d and a connection due instant, with timer deliveries held. Run both deadline orders and equality. The read occurs after both locks, earliest connection due becomes c, and R2/R3 apply. Run a claim against the same boundary. No mutation, failed Pending claim completed in the same hold. Separately run the [binding settlement-lock cases](local-ipc.md#binding-before-open). |
| R5. Authority, cancellation and immutable completion | CANCEL while Pending before d gives Cancelled (or declared stream cancellation) and a later claim fails. CANCEL on a live Claimed ordinary or outcome-unknown handler before d preserves its mutation authority. Drop/expire a bounded wait while the claimed operation is finishing. Observe at most the one claimed change, no extra work, no replacement PART/early-end, then S7/S9/S10/S11 as applicable. A result appended before cutoff, a prior Cancelled slot and a prior 19/U retain their outcomes after all later callbacks. Each mutating handler receives authority only from its single successful claim. |
| R6. Funding and delayed worker | Hold the worker through U publication or suppression, then close the connection. The queued frame owns its transferred T if appended. Its unused W/body, per-caller and executor places stay with their existing owners. A safe T released after suppression is released exactly once. Before worker return the same caller still accounts for the running request. The one return accounts the displaced result then releases residual request holdings. If a pending request was removed from the queue before running, there is no worker return or claimed-return count. On a fresh admitted ordinary Pending slot, close before d with no worker running (S1). Expect Completed(closed), no intent, no append and zero F1 suppression. Observe its unused T given back in *both* accounts once when safe, including after a repeated close/dispatch. Check both accounts and no duplicate give-back. |
| R7. Dispatch | Start several non-binding slots at different phases. One observation records the first cutoff. Inspect that the cutoff's current slot was handled once, every other Pending or Claimed slot receives one post-unlock dispatch, and a result racing that dispatch preserves its terminal outcome. A second observer cannot start another dispatch or append a notice. |

At worker dequeue, repeat the live, cutoff-before-d, expiry and
already-Completed checks with a funded non-binding request. A live
Pending slot proceeds under S6. All other checks start zero handlers
and produce only the terminal outcome and funding of S1/S2/S12. In
particular, with the deadline due and no cutoff, S2 publishes 19
from T. Repeat for binding under the single shared lock. A live
Pending binding proceeds under B7. B1/B2/B4 start no handler. A
live expiry appends 19 from T and enters Closing. None of these queue
checks takes the settlement lock.

#### Closing, frame deadlines and transport ownership

| Case | Stand-in observations |
|---|---|
| D6. Funded Hello refusal | Accept at 0 with h=10. Queue a reply-bearing refusal at 7, retire h and record c=7. With a closing budget through 18 and write deadline through 17, drain it at 11 even if the handshake timer wakes at 10. Never enter Open or AwaitBinding. Immediate silent refusal at 7 queues nothing. A refusal or accepted Hello first observed at 10 instead takes C1, no append and no new write. Separately, still in AwaitHello with no Hello disposition, deliver only the handshake timer at 10. Repeat with only an earlier active frame deadline due while Hello is incomplete. Each records the due instant, enters immediate Closed and starts no write. A delayed Hello disposition arriving after that cutoff keeps the recorded c, appends nothing and cannot enter AwaitBinding or Open. On the Windows path with a read still borrowed, keep the handshake places through Draining, then release once under D4/F5. |
| D7. FIFO and immediate close | Queue a normal output, a reserved refusal, then an otherwise permitted funded ordinary terminal. With a fatal observation and the reserve occupied, the existing three remain and drain in insertion order, with no notice. With an empty reserve, earlier output precedes the newly reserved notice; test C4 in AwaitBinding and Open. With only daemon stop there is no notice. Hold a write, enter Closing, and expire the write or closing deadline separately. Keep c, start no later write. With a first connection deadline instead enter Closed immediately and start no writes even when output was queued. |
| D8. Frame time | With budget 10 and first byte observed at 0, check last read or discard byte observed at 9, zero-body last envelope byte at 9, and a complete frame waiting for handoff until 12. In each case the former deadline at 10 is retired. Observe the last byte first at 10 instead. C1 wins, no handoff. With an incomplete envelope-complete frame parked at 4, restore six ticks on resume at 20 while other deadlines are live but not due. It expires at 26, including if its last byte arrives in that step. If an independent write deadline falls during the pause, resume cannot restore it. |
| D9. Progress boundaries | On a first-byte completion under an already-due handshake deadline, do not start a new frame deadline. At time 10 with an active frame due 10 an attempted park loses to cutoff. A completed frame never resumes a partial-frame budget. Appends behind unwritten output do not extend its due instant. Positive write progress one tick before the due instant renews it when work remains. At equality cutoff wins before crediting progress or renewing the budget. An outstanding transport completion still returns the borrow. |
| D10. Windows lifecycle | Run both never-Open handshake refusal and successful Open with a final read/write completion held through Closed. Before completion retain every borrowed buffer, charge, connection place and any handshake places still held. Draining requests cancellation once, accepts no new work, can report stuck without freeing anything. A short positive completion on the live control preserves data/offset and charge. After all outstanding completions, drop remaining users, wipe/return the buffers, disconnect and release exactly once. A never-Open instance returns each held handshake place only at release; an Open instance already returned them at Open. Repeat with multiple completions in reversed order. Verify no handle reuse before release. |

The Windows stand-in checks ownership assertions only. Existing
`short_completions_keep_bytes` and `pipe_pool` plus the Windows gate supply
transport measurements. See [C1 to C6, D1 to D5 and F3 to
F5](#server-transitions) and the [Windows
gate](local-ipc-windows.md#105-acceptance-cases).

## 11. Revisit if

- ADR 0004, C39 (Working): "M2 load tests show the fixed set starves a
  class of work, or lock-order checks find an RPC wait under a lock that
  cannot be restructured."
- This specification's own:
  - load tests show round-robin turns or the per-caller quarter of the
    executor's queue starving a legitimate caller (5.6.4);

## 12. Sources

The source table is local-ipc.md, section 12; this part uses its ids D1
to D5 and O. No other implementation's source, test data or interface
definitions were read for this specification, and none are cited.

### 12.1 Observed behaviour

None yet.

## 13. Open questions

None of its own. Those of the framework are in local-ipc.md, section
13; its Q6 is the open part of ADR 0004, C16, point 6.

### 13.1 Blockers and open items from review

The review ended without the second seat passing ([the review
record](../reviews/2026-11-21-m2a-62-local-ipc.md)). The items below
were still open at its last round; B6 to B8 and M3 came from a later
second-family pass on the same text, and their quotes keep that
text's line numbers. A **blocker** (B) is a major:
implementation (issue #95) must not start on the sections it names until
it is closed by a reviewed change to this specification. An **open
item** (M) is a minor, recorded and not gating. B2 and B5 are in
local-ipc.md, 13.1; where they name a place in this part, that place is
gated too.

- **B1. The result slot when a claimed, outcome-unknown handler returns
  after close, and when expiry and close coincide.** Parts:
  local-ipc-resources.md, 5.6.4, rule 4; local-ipc.md, 5.6.3, rule 3.
  Quoted from the review, without its label:

  > Defect: Completed is absorbing. On a live connection, a result
  > offered at or after the deadline on a claimed outcome-unknown
  > row correctly yields outcome unknown regardless of timer
  > delivery. Once the connection is Closing, the new blanket rule
  > redirects that handler's result to the close row. That row
  > leaves completion to the handler, whose result has just been
  > redirected. The rule also gives no precedence when it observes
  > both expiry and close.
  >
  > Consequence: A worker can return with its slot still Claimed.
  > Implementations can also disagree on the selected terminal outcome
  > when expiry and close coincide.
  >
  > Fix asked: Specify the terminal transition for a claimed
  > outcome-unknown handler returning after close, with wire output
  > suppressed. Define expiry and close precedence under the slot lock.
  > Test both orderings with the timer held back, and make 5.6.3 refer
  > to the transition table for the first-cause rule.

  Closes with: a terminal transition for that case with wire output
  suppressed, a stated precedence between expiry and close under the
  slot's lock, 5.6.3, rule 3 referring to the table for the first-cause
  rule, and tests of both orders with the timer held back.
  Gated until then: 5.6.4, rule 4 and every handler's use of the commit
  claim; 5.6.3, rule 3.

- **B3. The client's reservation failures against its one failure
  transition.** Parts: local-ipc-resources.md, 5.4, point 19;
  local-ipc.md, 5.4, point 15.
  Quoted from the review, without its label:

  > Defect: Retaining the decoded part and its backing bytes under
  > the ledger charge removes fallible re-decoding during
  > presentation. The added standalone reservation path conflicts
  > with two general rules. A terminal reply reservation failure
  > must discard the body and finish without CANCEL, but the general
  > request-level failure transition includes failed staging
  > reservations and always queues CANCEL. Point 15 calls an
  > already-failed id the sole undecoded discard case, although
  > point 19 also discards bodies on reservation and staging-limit
  > failures.
  >
  > Consequence: Under staging pressure, clients can disagree on whether
  > to drain a body, send a spurious CANCEL for a terminal reply, or
  > fail the connection. The tests cover late frames and successful
  > standalone reservations but leave these failure paths unresolved.
  >
  > Fix asked: State the reservation and staging-limit exceptions in
  > point 15. Separate a local failure awaiting a terminal envelope from
  > failure on that envelope itself. The latter releases staging and
  > closes the id immediately. Test failed reservations for a terminal
  > reply, a droppable event and a mandatory event.

  Closes with: point 15 naming every case in which a body is discarded
  undecoded, a failure on a terminal envelope itself kept apart from a
  local failure that awaits one (the former releases staging and closes
  the id at once, with no `CANCEL`), and tests of a failed reservation
  for a terminal reply, a droppable event and a mandatory event.
  Gated until then: 5.4, points 15, 19 and 20: the client's receive path
  for replies, parts and events.

- **B4. The mandatory append when a row is not enabled or its encode
  fails, and what the close-race test asserts.** Parts:
  local-ipc-resources.md, 5.2.1, rule 4 and 10.5; local-ipc.md, 5.5,
  point 6. Quoted from the review, without its label:

  > Defect: M now includes one queue entry per pending event,
  > prepays encoding, and stays separate from ordinary occupancy.
  > The append contract still promises Appended whenever the
  > connection is Open and the row is below its bound, including a
  > secret-bearing mandatory row whose encoder is disabled by its
  > gate. The close-race test also says an append is never reported
  > as appended and unsent, although a write or closing deadline can
  > cut off frames queued before close.
  >
  > Consequence: An append can satisfy the stated success conditions
  > when it cannot produce a frame. A passing implementation of the
  > close cutoff can fail the acceptance case solely because the
  > transport stopped draining.
  >
  > Fix asked: Include row enablement in eligibility and define the
  > result of an encode failure without publishing an entry or consuming
  > its pending charge. Assert FIFO insertion and the close cutoff
  > separately from delivery, with a draining writer for the delivery
  > assertion.

  Closes with: row enablement (5.5, point 6's gate) as part of
  eligibility, a stated result for an encode failure that publishes no
  entry and gives back its pending charge, and the test asserting
  insertion order and the close cutoff apart from delivery. The adapter
  endpoint's own rules stay with Q6 of local-ipc.md.
  Gated until then: the mandatory-event rules of 5.2.1, rule 4, and so
  any endpoint with a mandatory event row.

- **M2. The headroom assertion of `caps_per_caller`.** Parts:
  local-ipc-resources.md, 10.5.
  Quoted from the review, without its label:

  > Defect: Parking pauses only the frame deadline, retains the time
  > it had left, and leaves the write deadline in force. The revised
  > headroom assertion measures the right account, but its lower
  > bound subtracts only global-only charges. The fixture does not
  > say that other callers' charged bytes are zero at the
  > measurement.
  >
  > Consequence: The assertion can fail in the same fixture where a
  > second caller is serving requests, even though the first caller
  > obeys its half-budget cap.
  >
  > Fix asked: Measure headroom before any other caller has charges, or
  > subtract those charges explicitly. Keep the second caller's ability
  > to run as a separate assertion.

  Closes with: the measurement taken before any other caller has
  charges, or those charges subtracted, with the second caller's ability
  to run asserted on its own.

- **B6. The client's grace period against the daemon's legal reply
  window.** Parts: local-ipc-resources.md, 5.4, points 19 and 20.
  Quoted from the second-family review, without its label:

  > Defect: point 19 (470-479) starts a fixed 10 s cancel
  > grace on any request-level failure, 'whether or not the CANCEL can
  > be written', fails the whole connection if the grace expires or a
  > further parts_max parts are discarded before the terminal REPLY,
  > and asserts 'A daemon within this specification never triggers
  > either: it enforces the same row limits'. But: (1) on a claimed
  > outcome-unknown row, rule 4 ignores CANCEL (rule 4 table:670) and
  > completes only at the daemon's deadline (672), whose default is 60
  > s and ceiling 3,600 s (94), while the client's caller-set deadline
  > (480-481) has no lower bound; (2) a CANCEL behind another
  > pipelined frame waits up to the request deadline under
  > back-pressure (564-583); (3) the parts_max at line 477 is
  > ambiguous between the row's wire limit and the caller's lower
  > limit (point 19 bullet 1:430-431), and if it is the latter a
  > conforming daemon sending the row's parts_max parts tears down the
  > connection. B3's closing criteria (956-989) do not cover this.
  >
  > Consequence: A conforming daemon legally replies more than 10 s
  > after a short client deadline, and the client fails the whole
  > multiplexed connection, aborting healthy concurrent requests
  > instead of isolating the failed one. Fix: align post-failure
  > draining with the daemon's legal window (claimed outcome-unknown
  > rows and back-pressured reads), state that the discard cap is the
  > row's wire parts_max, and add a client_stream_budget case where a
  > claimed outcome-unknown request completes after 10 s without
  > teardown.

  The discard cap is now stated as the row's wire `parts_max`, and the
  sentence that a conforming daemon never outlasts the grace period is
  withdrawn. Closes with: a grace period, or a rule in its place, that
  a daemon within this specification cannot outlast, on a claimed
  outcome-unknown row and with its reads paused, and a
  `client_stream_budget` case in which a claimed outcome-unknown
  request completes more than 10 s after the client's deadline without
  failing the connection or its other requests.
  Gated until then: 5.4, points 19 and 20, as B3 gates them.

- **B7. The client's space for mandatory events, and the client's
  minimum budgets.** Parts: local-ipc-resources.md, 5.4, points 19
  and 20.
  Quoted from the second-family review, without its label:

  > Defect: the daemon reserves M per connection outside
  > ordinary budgets so mandatory EVENTs never compete with replies or
  > parts (rule 1:166-167; rule 4:288-314; invariant table:741). On
  > the client, point 19 (434-458) uses one shared staging budget for
  > staged PARTs, REPLYs and EVENTs, and a mandatory EVENT whose
  > reservation fails fails the connection (457-458); there is no
  > dedicated client-side headroom. The client staging budget is only
  > bounded above ('at most 64 MiB', 434-436) and the client request
  > deadline only above ('at most 3,600 s', 480-481), with no non-zero
  > minimum.
  >
  > Consequence: Ordinary staged parts of live streams can fill the
  > client's budget, and an interleaved mandatory EVENT (the exact
  > saturation case M is meant to survive) then fails the client
  > reservation and tears down the adapter connection, so C16.6's
  > kept-free space does not reach the front end. Fix: reserve
  > dedicated client-side headroom per mandatory row (body plus decode
  > charge) outside ordinary staging, and enforce non-zero minimums on
  > the client staging budget and request deadline.

  Closes with: client headroom kept for each mandatory event row
  outside the staging budget, and non-zero minimums for the client's
  staging budget and request deadline. The adapter endpoint's own rules
  stay with Q6 of local-ipc.md.
  Gated until then: the client's receive path for mandatory events, and
  so any client of an endpoint with a mandatory event row; and the
  client's request deadline (5.4, point 20).

- **B8. The largest single-request charge R and the handler's working
  set.** Parts: local-ipc-resources.md, 5.2, point 9 and 5.2.1,
  rules 2 and 3; local-ipc.md, 5.6.1, point 3.
  Quoted from the second-family review, without its label:

  > Defect: point 9 (108-110) defines R as 'the endpoint's
  > largest single-request reservation (5.2.1, rules 1 and 2)', and
  > rule 2 (212-217) is body length-16 + T + the decode charge; the
  > generator computes R from rules 1 and 2 only
  > (local-ipc.md:1271-1273). Rule 3 (245-253) requires the handler to
  > reserve its largest working set, which includes the largest
  > encoded reply and its queue entry, while the rule-2 charges are
  > still held: rule 4 (262-271) releases T only when the handler's
  > reply is queued, and the body/decode charge stays until the
  > decoded value is dropped. The per-caller rule (119-120) guarantees
  > only (open+handshake) x A + R.
  >
  > Consequence: A caller at its connection limits can reserve R for a
  > request and then fail rule 3's working-set reservation, answering
  > Busy even though the configuration was validated to let it run a
  > request to completion; with a small R and a large handler working
  > set the failure occurs even with one connection. Fix: define R as
  > the peak concurrent single-request charge across rules 2 and 3
  > (retained request charge, T, and the working set or one PART
  > charge), and use that R in the per-caller rule and the generator.

  The per-caller rule now claims only that a request is admitted.
  Closes with: R defined over the peak charge of one request across
  rules 2 and 3, which needs each row's largest working set declared
  where the generator can read it, and that R used by the per-caller
  rule, the generator and `config_bounds`.
  Gated until then: 5.2, point 9's per-caller rule and 5.2.1, rule 3.

- **M3. The heap requests of M.** Parts: local-ipc-resources.md, 5.2.1,
  rules 1 and 4; 5.5, point 7; local-ipc.md, 5.6.1, point 3 (the
  generator's computation of M).
  Quoted from the second-family review, without its label:

  > Defect: rule 1 (180-182) caps the allowance at
  > ipc.overhead.connection_requests = 16 heap requests; M is added to
  > A (166-167) and the generator computes M as a byte sum only
  > (local-ipc.md:1271-1273); 5.5 point 7 (512-515) allocates each
  > frame buffer before it is filled at the frame's size. Nothing
  > asserts that the fixed connection allocations plus the sum of the
  > mandatory rows' pending-slot allocations fit within 16, and no
  > rule states the heap-request count of M or of the mandatory
  > encoder buffers.
  >
  > Consequence: An endpoint with mandatory event rows can make
  > per-event encoder heap requests outside the 16-request allowance
  > (breaking the global_budget_exhausted reservation check,
  > 10.5:805-824) or exceed 16 at admission without a generation-time
  > check. Fix: pre-allocate reusable M slot buffers inside A at
  > admission (zeroed in place after write/release on secret rows) and
  > assert at generation time that fixed allocations plus the sum of
  > mandatory pending bounds do not exceed
  > ipc.overhead.connection_requests.

  Closes with: a stated heap-request count for M and for the mandatory
  events' frame buffers, inside the allowance or outside it, and a
  generation-time check that the allowance stays within
  `ipc.overhead.connection_requests`.

## 14. Review

Reviewed in five rounds on 2026-11-21 by two non-author families, and
not converged: one seat passed and one did not. The rounds, every
finding and the decision to stop are in [the review
record](../reviews/2026-11-21-m2a-62-local-ipc.md). Open here: blockers
B1, B3, B4, B6, B7 and B8 and open items M2 and M3 (13.1); B2 and B5
also name places in this part. This specification stays `draft`.
