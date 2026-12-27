<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The first read-only mount

Status: draft (2026-12-26). Raised in issue #90.

Kind: behaviour. Class: S, because it orders fetches, breaks and replies, and a
mistake would show one state of a file as another
([README](README.md), "Review class per kind").

Types, names and error values are those of
[vfs-contract.md](vfs-contract.md). Where its rules of behaviour are written
for several workers, this page says what one thread does instead, and holds for
this mount only.

## 1. What this implements

| Decision | Its words | Kind | Kept in |
|---|---|---|---|
| ADR 0004, C8, points 1 and 2 | "A caller capability is an opaque value the core mints for one binding and one credential context (C40)"; "A layer cannot construct a caller capability or a handle capability, and cannot use one minted for another binding." | Firm | 5.2, 5.7 |
| C8, point 3 | "Local uid 0 has no AFS powers." | Firm | 5.2 |
| C13, point 1 | "A handle is bound to its credential context (C40) and that context's credential generation, the node, the open mode, the binding, the rights at open, and the volume's incarnation (C25)." | Firm | 5.6, 5.7 |
| C13, point 2 | "A right that was lost is refused; rights that remain keep working." | Firm | 5.7, 5.8 |
| C13, point 4 | "A descriptor passed to another process keeps the handle's authority and nothing more" | Firm | 5.2 |
| C16, points 1 and 2 | "Every later operation sees the change, whether or not a layer has applied it."; "It is never handed to the request that started it." | Firm | 5.2, 5.10 |
| C16, point 3 | "The last check is at **submission**: the binding checks the reply's context, generation, grant and node state in the same step that writes it to the kernel or to the SMB connection." | Firm | 5.2 |
| C18, points 1 and 7 | "Every private cache entry carries the id and credential generation of the credential context (C40) that fetched it, and is read only under them."; "access stops at once, late fetches are fenced off" | Firm | 5.7, 5.11 |
| C19, point 1 | "Bytes, status, lookups, routing and grants obtained without authentication (Rx's null class) are never used to answer a request made under a credential" | Firm | 5.1 |
| C20, point 1 | "Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse." As [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), point 3, narrows it | Working | 5.1, 5.7 |
| C22, points 2 and 6 | "Where it cannot be made reliably, the reader's own data fetch decides."; "each need the reader's own current grant on every directory consulted." | Firm | 5.8 |
| C22, point 7 | "the cookie is checked against the handle's own snapshot, not against the directory's live version." As ADR 0016, point 1, supersedes it in part | Firm | 5.9 |
| C24, points 3 and 7 | "Weak evidence never evicts another context's data or the pool's, never retires their handles"; "Nothing the callback service receives, probe or break, raises it; such input may only lower trust." | Firm | 5.6, 5.10 |
| C33, point 7 | "keeps volume location entries with lifetimes"; "Busy and offline answers are retried with jittered backoff up to the deadline." | Working | 5.6 |
| C39, point 2 | "**Ingress is separate from execution.**" Not followed: 5.3, point 6 | Working | 5.3 |
| C40, point 2 | "A context's local parts are what the operating system **attests** for a request or a connection, never what a caller asserts (C41)." | Firm | 5.2 |
| C46, point 4 | "**A failure never looks like success:**" | Working | 5.8, 7 |
| N28, point 4 | "Every access answer an OS layer gives (L1) is backed, **per right**, by a current server-derived grant." | Firm | 5.8 |
| N41, points 4 and 9 | "**A request with an unknown critical extension is refused whole**"; "An unknown one is ignored, and the reply names it as ignored." | Firm | 5.2 |
| L1, points 1, 2 and 7 | A layer never "decides access, or caches an access decision", "turns an error into success, an empty or short listing, zero bytes or a made-up attribute" (as ADR 0016, point 2, reads it), or "waits without a deadline" | Firm | 5.2, 5.3, 5.8 |
| L3, points 1 to 3 | "The mount is always `nosuid,nodev`."; "the attribute mapping clears set-uid and set-gid bits and never presents a device node."; "An acceptance test shows that a set-uid-root file in a cell does not change a local process's credentials." | Firm | 5.1, 5.8, 10.5 |
| L4, points 1 and 3 | "The FUSE writeback cache is never enabled."; "The kernel's own permission checks are never used in place of the core's" | Firm | 5.1 |
| L5, points 1 to 3 | "Every open uses direct I/O." and its neighbours | Working | 5.1 |
| L7, point 1 | "A small privileged unit mounts the shared FUSE mount at `/afs`", "hands the device descriptor to `ironafsd`, and closes its own copy." The same shape, for another program and path | Working | 5.4 |
| O24, point 1 | "No long-lived IronAFS service or adapter runs as root or SYSTEM. The exceptions are the minimal mount step and the installer." | Firm | 5.4 |
| [ADR 0015](../adr/0015-callback-admission.md), points 1 to 6 | among them point 2: "A connection that is no longer permitted ends, and nothing more is sent on it" | Firm | 5.4, 5.10 |

**Not kept, and so a limit on use (5.11).** C15, point 2, and the last sentence
of L4, point 2, both Firm, want a file's mapped pages dropped when authority
over it is revoked. C18, point 7, Firm, retires a generation when the user's
session or account ends. Nothing here does either. Neither line is relaxed: the
mount does not run where they would matter.

**Nothing here for them to act on:** C13, points 3 and 5; C15, points 3 and 6
to 8; C16, points 4 to 6; C22, points 1, 4, 5 and 8. They speak of caches,
purges, writes, other systems or layers in their own process.

## 2. Scope

1. **Covered** `[OWN]`: a Linux mount of one volume, read-only and anonymous,
   that keeps no answer between requests. It is the smallest mount in which a
   program can list a directory and read a file.
2. **Left to other pages** `[OWN]`: FUSE messages, the RPCs with their caps and
   errors, directory contents, tickets and the suspect count, Rx (section 12).
3. **Left out** `[OWN]`: a second worker, context, volume or credential
   generation; any cache, purge or notification to the kernel; writing, locks
   and share access; a layer in a process of its own. Each needs rules that
   this page does not have (section 11).

## 3. The design in short

1. **One thread serves the mount.** It receives a request, serves it to the
   end, writes the reply, and only then receives the next. A second thread can
   only end the process. A privileged parent mounts and unmounts, and serves
   nothing `[OWN]`.
2. **What a reply gives away is recorded after the kernel took it:** a
   reference, a handle, a place in a listing. So nothing has to be taken back.
   If it is not certain that the kernel took a reply whole, the mount ends
   `[OWN]`.
3. **No answer serves twice** `[ADR 0004 C20.1: Working]`. A node keeps which
   object it is and who looked it up; a handle keeps the closed list of 5.7
   `[ADR 0016, point 3: Working]`.

## 4. Terms

- **Owner:** the object in `ironafs-client` that holds the sockets, the
  connections, the policy checks and the tickets. **Runner:** the part still to
  be written there that serves the contract's operations for this mount.
  **Mount program:** the unpublished program that runs as two processes, a
  **parent** that mounts and unmounts and a **child** that serves (5.4).
- **Ticket:** what the owner notes when it hands a call to the transport, and
  compares when the reply is used.
- **Suspect count:** the owner's one number for the whole run, raised by every
  packet that may start a server's call, but for the one exact question that
  callbacks.md, 5.1.1, exempts.
- **Accepted:** said of a reply that the kernel took whole (5.2, point 8).
- **Finished:** said of a handle whose volume was seen to differ (5.6). Only a
  release is left for it.
- **Mark:** the number of one listing of one directory handle (5.9).

## 5. Specification

### 5.1 Limits

1. **One of each** `[OWN]`: one serving process, mount, binding and volume
   (named at the start, served from its read/write version), one permitted uid
   and one credential context with one generation. The context has no token and
   no way to get one, so nothing obtained here can reach an authenticated
   request `[ADR 0004 C19.1: Firm]`.
2. **Nothing is reloaded** `[OWN]`. Policy, configuration and server list are
   fixed at the start. Another setting needs a new mount.
3. **Sizes** `[OWN]`, the decoders' own bounds: files up to 4,194,304 bytes,
   directories up to 51,200 bytes. A larger object is an error, never a shorter
   answer.
4. **Counts** `[OWN]`: 65,536 nodes; 1,024 handles; 4,096 connection identities
   in one run. When one is full the request gets `Busy`, and it is counted.
5. **What the kernel is told.** The mount options are those that
   `ironafs_os::mount_fuse` sets: `nosuid`, `nodev` and `allow_other`
   `[ADR 0004 L3.1: Firm]`. Entry and attribute lifetimes are zero in every
   reply; every open is direct I/O, without the keep-cache or cache-directory
   flag; `max_readahead` is 0; there is no writeback, no `default_permissions`
   and no POSIX ACL `[ADR 0004 L4.1, L4.3: Firm; L5.1 to L5.3: Working]`.
6. **Trust** `[ADR 0004 C24.7: Firm]`: callback trust stays at none, no
   keepalive is sent, and the promise fields of a status are dropped.
7. **IPv4 only** `[OWN]`, as the owner is today.

### 5.2 One request, from the device to the device

1. **Receive and decode.** The codec's checks come first (fuse-codec.md, 5.4).
   What the driver can answer without the core it answers now (5.12).
2. **Sample the clock.** The deadline is this sample plus 20 s on the boot
   clock (5.3). If the sample fails, the answer is `TimedOut`. FORGET and the
   releases need no sample `[ADR 0004 C37.5: Working]`.
3. **Who asks.** For a caller operation the driver hands the uid of the request
   header to the core as an attestation, and decides nothing. The core mints a
   capability for the permitted uid; for any other, uid 0 too, it mints none
   and says `Access` `[ADR 0004 C8.1, C8.3, C40.2, L1.1: Firm]`. A capability
   lives for one request: the core has one slot for it, and empties the slot
   when the request ends or fails, at whatever point `[OWN]`. A handle
   operation is not asked for its uid: a descriptor given to another process
   goes on working `[ADR 0004 C13.4: Firm]`.
4. **Look up, before any call** `[OWN]`. The first that applies answers:
   1. a capability, of a caller or a handle, that the core has no record of:
      `Stale` `[ADR 0004 C8.2: Firm]`;
   2. an unknown critical extension: `NotSupported`. The tags of unknown
      non-critical ones are kept for the completion, which names them whether
      the request succeeds or fails `[ADR 0004 N41.4, N41.9: Firm]`. FUSE sends
      no extensions, so on this mount the list is empty; the core walks it all
      the same;
   3. **a caller operation** on a node that is not in the table, or whose
      lookup record names another context, generation or binding: `Stale`. The
      root is always there and has no such record;
   4. **a handle operation** whose handle was opened under another context,
      generation or binding, or is finished, or belongs to another node than
      the request header names: `Stale`. That node need not be in the table any
      more (5.7, point 4);
   5. an operation that the handle's kept right does not cover: `Access` (5.7);
   6. a cookie that is not good: `Stale` (5.9);
   7. for an open, a full handle table: `Busy`.
5. **Fetch** `[OWN]`. Read what waits in the sockets (5.10, point 5). Then ask
   for the location (5.6), then the status, then the data (5.8), each by a call
   made for this request.
6. **Prepare the reply** `[OWN]`. Build it. If it gives away a reference, a
   handle or a listing's place, set aside all that recording it needs: the
   room, the count's next value, the id, the random value of the capability.
   What cannot be had is `Busy`. Recording can then not fail. Then encode it. A
   value that the codec refuses was never written: what was set aside is
   dropped, and an error is prepared instead.
7. **The last check** `[ADR 0004 C16.2, C16.3, C22.6: Firm]`. **Every answer
   that says something about an object or a name passes it,** also "no such
   name", a wrong kind, a link, a file that is too large and a right that is
   missing. An error that says only that the request could not be done
   (`Stale`, `TimedOut`, `Offline`, `Busy`, `Protocol`) goes out without it: it
   claims nothing that a break could make untrue.
   1. **Drain** the sockets (5.10, point 5), sending nothing and starting no
      call.
   2. **Sample the clock anew.** A failed sample, a doubt count above the
      deadline's, or a deadline reached: `TimedOut`.
   3. **Compare every ticket,** those of the location calls too (5.6): the same
      owner, connection and permit; for a file server's also the same suspect
      count and admission period.
   4. **Ask the policy again** for both servers (5.4, point 5).
   5. **Require the right** that 5.8 names, from this request's own replies.

   If one fails, the prepared reply and all that was set aside for it are
   dropped, and only the error is written.
8. **Write,** once and at once `[OWN]`. Only "the whole length" means that the
   reply was **accepted**. Every other result (`ENOENT`, `ENODEV`, a shorter
   length, any other error) leaves open what the kernel took: nothing is
   recorded, and the mount ends (5.4). This holds for every write: a reply, an
   error, what the driver answers by itself, and the replies to INIT and
   DESTROY. If a kernel refuses the reply to a program that was killed
   meanwhile, that ends the mount too. This price is paid until Q1 is measured.
9. **Record** `[OWN]`. Only now the tables change: one more reference, the new
   handle, or the listing's state (5.9). A reserved id that was not used is
   never given out again.

**Submission starts with the sample of point 7.2.** That sample is the claim of
vfs-contract.md, 5.8, point 4: a success is written only if the deadline had
not passed then. After it come only comparisons and one write; everything that
takes longer is done before `[OWN]`.

**Why points 7 and 8 are the one step that C16, point 3, asks for**
`[ADR 0004 C16.3: Firm]`. All that can take authority away is recorded by this
thread alone: a break, a reset, a lost count, the end of a period or a permit
by the owner, when it reads a packet or is asked; a FORGET or a RELEASE by the
runner, when it receives one. Context and generation do not change. From that
sample to the return of the write the thread reads no packet and no request.
So what point 7 found still holds when the write begins. **What remains:**
- **the thread may be suspended** between the sample and the write, or the host
  may sleep there. A reply that was in time is then written late. The helper
  bounds this to 30 s of running time (5.3), and no authority here has a
  lifetime of its own;
- **a break may arrive and lie unread.** It is recorded before the next
  request's first call. C16 speaks of what is recorded.

### 5.3 Waiting

1. **The deadline is 20 s** for each request, from the moment it was received
   `[OWN]`. The contract's default is 60 s (its 5.8, point 3). Here a program
   cannot interrupt its request, and others wait behind it, so the value is
   low. A lost packet is first resent after 1 s (rx.md, 5.2).
2. **The worst wait of a program** `[OWN]`. The deadline does not count the
   time a request lies in the kernel. With n requests before it, a request may
   take up to (n + 1) × 20 s and the work between calls; at (n + 1) × 30 s of
   running time the helper has ended the process. One server that does not
   answer makes the whole mount wait.
3. **INTERRUPT is not seen while a request runs** `[OWN]`. It is read
   afterwards and ignored (fuse-codec.md, 5.6, point 2). An interrupted program
   may have to wait for its answer all the same.
4. **The helper** `[ADR 0004 L1.7: Firm; the bounds are OWN]` is the only other
   thread. It ends the process if it stays armed for 30 s: one deadline, and
   room for the work and the write. It is armed whenever the serving thread is
   not waiting for a request:
   - from its start until the first receive;
   - from the return of each receive until that request has ended, also one
     without a reply (FORGET, BATCH_FORGET, INTERRUPT);
   - anew, for a fresh 30 s, from the end of the loop until the process ends.

   The mount program arms and disarms it in its own `Device`, around `receive`,
   so that no kind of request can be left out. So the helper ends a write that
   never returns, a request that outlives its deadline, and a thread that opens
   a path under its own mount. If it cannot be started, nothing is served.
5. **The helper's clock** `[OWN]` stops while the host sleeps, so waking up
   does not end the mount; the request at hand still gets `TimedOut` by the
   boot clock. The helper does not read `Clock`: it waits on a channel with the
   standard library's timed wait, which on Linux counts by that clock and has
   no failed reading to report. A
   clock that fails for the requests thus neither stops the helper nor sets it
   off. If the channel is lost, the process ends.
6. **What the decisions say to this.** L1, point 7, is kept: once received, a
   request waits for nothing that the deadline or the helper does not end. C39,
   point 2 (Working), is **not** followed: here a slow server holds up
   interrupts, forgets and releases. The line is about the threads of
   `ironafsd`; the exception is for the mount program alone, which is never
   shipped (5.11) `[OWN]`.

### 5.4 The two processes, and how they end

1. **The parent** is the mount step `[ADR 0004 O24.1: Firm; L7.1: Working]`. It
   is privileged and has a mount namespace of its own, and does only this
   `[OWN]`:
   - it opens the device, mounts, and starts the child under an unprivileged
     uid and gid, with the device as the child's standard input. Then it drops
     its own copy of the descriptor. Safe Rust can do all of this;
   - it waits for the child. It reads no request and no server's reply;
   - when the child has ended, by whatever cause, or could not be started, it
     detaches the mount: `umount`, and after a failure or 10 s `umount -l`,
     with the same bound. It reports success only if the mount is gone.
2. **The child** serves `[OWN]`. First it looks at its own ids, groups and
   capabilities, and ends if any privilege is left. Then it makes the start's
   calls (5.6, point 1), with one deadline of 20 s for all. Only then does it
   receive from the device. INIT waits until then, and with it any program that
   already uses the mount point. If the start fails, the child ends. The helper
   and the model servers are in this process.
3. **After the loop** `[OWN]`, whatever ended it, the serving thread closes the
   owner and finishes that closing, so that no connection is left permitted
   `[ADR 0015, points 2 and 5: Firm]`. Then the tables go and the process ends,
   which closes the device. Nothing more is answered.
4. **What ends the loop:**

   | Cause | Seen as | The request at hand |
   |---|---|---|
   | the device ends, or was unmounted from outside while the loop waited in receive | receive returns the end or `ENODEV` | none |
   | DESTROY | a request | its reply is written, then the loop ends |
   | any write that was not accepted (5.2, point 8), an unmount from outside while a request runs among them | the write's result | not recorded |
   | a receive error that is not `EINTR` | the error | none |
   | the policy no longer permits a connection | the owner's refusal, in a call or in 5.2, point 7.4 | `Stale`, then the end |
   | the owner's lasting veto: a count or period is used up, or a closing failed | the owner's refusal | `Stale`, then the end |
   | the driver reports more entries than the page had (A7) | the runner, when it records | not recorded |
   | the process is killed, by the helper too | nothing | the kernel closes the device and the sockets |

5. **Policy** `[ADR 0015, point 2: Firm]`. The owner ends the connection and
   sends nothing more on it. As nothing is reloaded, no later request could do
   better, so the mount ends.
6. **A failed clock does not end the mount** `[OWN]`. The request at hand gets
   `TimedOut`. The next one takes its own sample and may succeed.

### 5.5 What the driver must offer

1. **Today** (INSPECTED, 2026-12-26) `serve` in `ironafs-fuse` runs two threads
   around a `Core` that answers later, and gives a reference or a handle back
   when its reply was not wanted.
2. **A second entry point beside it** `[OWN]`, here `serve_direct`, runs the
   loop of 5.2 on the caller's thread. It reuses the codec's session, the
   refusals, the conversions, the encoding and the error numbers. It does not
   take over that `serve` goes on after `ENOENT`, nor that it ends the
   connection on a request id of 2⁶³ or more: it has no ids of its own and
   accepts any that the codec accepts.
3. **A small trait of its own** `[OWN]`, not `Attachment` and `Core`. Those are
   made for answers that come later from another thread, and cannot say "the
   kernel took this reply, with this many entries". The payload types stay the
   contract's:

   ```rust
   pub trait DirectCore {
       fn root(&self) -> NodeId;
       fn arrive(&mut self, id: RequestId) -> Result<Ingress, VfsError>;
       fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError>;
       /// Looks up, fetches, builds the answer and reserves (5.2, points 4 to 6).
       fn answer(&mut self, envelope: Envelope, request: Direct<'_>) -> Completion;
       /// The last check (5.2, point 7), once the reply is encoded. After `Ok`
       /// the driver writes at once; after an error it writes that instead.
       fn check(&mut self) -> Result<(), VfsError>;
       /// Once after each `answer`: what became of it.
       fn settle(&mut self, reply: Settled);
       fn forget(&mut self, node: NodeId, count: u64);
       fn release(&mut self, kind: HandleKind, node: NodeId, handle: &HandleCap)
           -> Result<(), VfsError>;
       /// Last for every request, also a failed one or one without a reply.
       /// `true` ends the loop.
       fn end(&mut self) -> bool;
   }
   ```

   `Direct` has one variant for each operation of 5.8, and one for `read_link`,
   which the core refuses (5.12). Those on a handle carry the capability and
   the node of the request header. `Settled` is "accepted, with n entries" (n
   counts for a page only) or "not accepted". `end` empties the caller's slot.
   `&mut self` makes the compiler refuse a second thread; no lock is needed.
4. **The driver's own handle map** (handle number to kind and capability)
   follows the same rule: room before the write, the entry after it, and out
   again only when `release` said yes. A release of the other kind gets
   `ESTALE`, and neither map nor core changes `[OWN]`.
5. **READDIR with a size below 280 bytes,** the largest single record, gets
   `EINVAL` before the core is asked `[OWN]`. From there on every page has room
   for one entry, so a reply is empty only at the end of a listing.

### 5.6 Where the volume is

1. **The start** `[OWN]`. Before the child serves, it asks for the volume's
   location and fetches the status of its root directory (vnode 1, uniquifier
   1), which must be a directory. Only the root's `FileId` stays; its volume id
   is the entry's read/write id.
2. **Every request asks again** `[OWN]`, by the volume's name. The new entry
   alone chooses the server. If its read/write id is known (point 4) and is not
   the volume of the node or handle at hand, the name now stands for another
   volume: `Stale`, and no file server is called. A node has nothing more to
   compare and is not changed by this; for a handle point 5 holds.
3. **How C33, point 7, is read here** `[ADR 0004 C33.7: Working]`. The lifetime
   of a location is zero, so "moved" and "offline" never meet an old entry.
   **Nothing is tried again after a server's refusal,** also with time left:
   no abort code has an established meaning yet (vl-fs-read.md, Q1, row 9), and
   each new try would hold up all other programs. This ends when the codes are
   established (section 11).
4. **An open notes three values** `[ADR 0004 C13.1: Firm; ADR 0016, point 1:
   Firm]` from the entry of its own request. Each is known or missing by
   itself, whatever the rest of the entry is worth `[OWN]`:

   | Value | Known if | A difference means |
   |---|---|---|
   | the read/write volume id: word w248 (vl-fs-read.md, 5.1.3, point 5) | not 0 (from 2³¹ on the decoder refuses the reply) | the name stands for another volume |
   | the read-only volume id: word w249, which does not say that such a version exists | not 0, and below 2³¹ | the volume was made anew |
   | the server's identity | exactly one site row has flag 0x14, that of the read/write site | the volume moved, or was restored elsewhere |

   Without all three the open fails. A reply that the decoder refuses, in its
   frame, its name or any other field, makes none of them known.
5. **Every later operation of the handle compares them** `[ADR 0016, point 1:
   Firm]` with its own entry: each read, each page, the empty last one too, and
   attributes through the handle. **All known values are compared first,**
   before any error about the site or the address is given. One difference
   decides, whatever else is missing: the answer is `Stale` and the handle is
   finished at once, for good, with all its cookies. This is the one change
   that does not wait for the write, since it only takes away. Other handles
   and the node are not touched `[ADR 0004 C24.3: Firm]`, and the file can be
   opened anew. Another address of the same server is no difference.
6. **Missing evidence** `[ADR 0016, point 1: Firm]` is neither a match nor a
   difference: a lookup that failed or was refused, a value that is not known,
   no usable site or address. It fails the operation and ends nothing. The
   error is `Offline`, or what vl-fs-read.md gives for a failed call. An abort
   is `Protocol` today. Once rows R17 and R18 of its 5.9 are established, both
   are `Offline` here, never `NotFound`: a missing volume is not a missing file
   `[OWN]`.
7. **Location tickets** `[OWN]`. The owner gives none today. The entry call and
   the address call each need one, taken at hand-off: owner, connection, call,
   permit, deadline and its doubt. The address call names the entry call as the
   one it was planned from, and its reply must repeat the server identity that
   it asked for. The last check requires of them what 5.2, point 7.3, says, and
   that
   - the entry's volume is that of the `FileId` used in every file server call;
   - every file server call went to the address that this request obtained.

   They carry no suspect count or period: a file server's break says nothing
   about them. They prove that the answers belong to this request, not that
   they are true.
8. **What is not seen** `[OWN]`: a move or restore between lookup and open; a
   restore in place under an open handle, which changes none of the three
   values; a move there and back between two uses; replies forged on the path.

### 5.7 Nodes and handles

1. **The node table** `[OWN]` maps a `NodeId` to its `FileId`, a count of
   references and the record of point 3, and each `FileId` back to its one
   `NodeId`. Ids come from a counter and are never used twice; the generation
   shown is 0. FORGET subtracts, and at zero the entry goes. To subtract more
   than is there also ends the entry and counts a fault; nothing wraps.
2. **The root** `[OWN]` is node 1 from the start, held by the mount itself. Its
   count starts at 0. A lookup that finds the root's `FileId` adds to it like
   any other, and FORGET lowers it, but the root stays at zero. To forget more
   than was added counts a fault.
3. **The record of a lookup** `[ADR 0016, point 3: Working]`: which context, at
   which generation, on which binding. It comes with the first reference and is
   compared at each use, so that a second context could not pass unnoticed. The
   root has none, because nobody looked it up.
4. **What a handle holds** `[ADR 0004 C13.1: Firm; ADR 0016, point 3:
   Working]`, and nothing else: context, generation and binding; its `FileId`,
   `NodeId` and kind; the open mode; the kept right; the location copy, and
   whether it is finished; for a directory the state of 5.9. It works on after
   its node was forgotten, and still names that id.
5. **The kept right** `[ADR 0004 C13.2, C22.2: Firm]` is "list" or "read".
   - **For a directory,** the open's own status must grant listing.
   - **For a file,** a status does not decide reading (vl-fs-read.md, 5.7). The
     open fetches the first piece and drops the bytes. If the server gives it,
     this caller could read this file at that moment; that is all it shows.

   The kept right only narrows. Reading and listing need it and the server's
   grant for this very request. A handle that lists never reads. A right that
   was lost is refused at the next use; the handle stays, and works again if
   the right returns. **Attributes** do not depend on it: any open gives the
   right to ask for them, and each time the server must give this caller the
   status anew.
6. **A release** `[OWN]` names a kind (file or directory), a node and a
   capability, and all three are checked before anything is removed
   (vfs-contract.md, 5.6, point 2). Another kind or another node than the
   handle's: `Stale`, and nothing is removed. A capability with no record, or
   with another random value: nothing is removed, a fault is counted, and the
   answer is success, since the layer holds nothing. Otherwise the handle ends,
   a finished one too, before the reply is written: a release gives nothing
   away.

### 5.8 Operations

1. **What each one fetches** `[OWN]`, after the location:

   | Operation | Fetched, in this order | Needed right | Answer |
   |---|---|---|---|
   | `lookup` | the parent's status and whole contents; then the child's status | listing on the parent | the child's attributes and one reference; `NotFound` if the contents do not hold the name |
   | `get_attributes`, `get_information`, on a node or a handle | the status | the server gave it to this caller | the attributes |
   | `access` | point 4 | point 4 | success, or an error |
   | `open` | the status, then the first piece | the server gave the data | one handle |
   | `open_directory` | the status | listing | one handle |
   | `read` | the status, then the pieces that the range touches | the server gave the data | the bytes |
   | `read_directory` | the status, then the whole contents | listing | one page (5.9) |

2. **Listing is granted or it is not** `[ADR 0004 C22.6: Firm]`. A status that
   denies it ends the request with `Access`, and no data call is sent. One that
   leaves it undecided lets the call go out (vl-fs-read.md, 5.7, point 7). What
   counts is the status that came with the contents: only if that one grants
   listing is a name looked for or an entry shown. So `lookup` never says "no
   such name", and never asks for a child, without the grant.
3. **Reading** `[ADR 0004 C46.4: Working]`. The pieces are 262,144 bytes at
   multiples of that, and a fetch may start at any of them. All of one READ
   belong to the version and length of its status. The answer is the range, or
   less only where the file ends. A READ of length 0, or one that starts at or
   after the end, still fetches the first piece: "no bytes" is an answer about
   a file that the caller must be allowed to read. Two READs may see two
   versions, and the kernel may split one program's read into several READs
   `[OWN]`.
4. **Access answers** `[ADR 0004 N28.4: Firm]`. No grant decides reading,
   execution or searching yet (vl-fs-read.md, 5.7, points 4 and 7). So a mask
   that names write gets `ReadOnly`; any other that names read or execute gets
   `Access`, for a directory too. Both go out without a call. An empty mask
   asks whether the node exists: its status is fetched and the last check made.
   A program that asks before it acts may be refused although reading works.
5. **Kinds** `[OWN]`, each from this request's status:
   - `open` of a directory: `IsADirectory`. `open_directory` of a file, or
     `lookup` in one: `NotADirectory`.
   - What the server calls a link may be a symbolic link or a mount point
     (vl-fs-read.md, Q6). Every caller operation on a node that is one gives
     `NotSupported`, also if it was no link before. Its name still shows in
     listings.
   - An object whose kind is no longer that of the open handle: `Stale`, also
     if it is a link now.
   - A kind that the decoder does not know: `NotSupported`, the decoder's own
     verdict.
6. **Sizes** `[OWN]`:
   - **no length** (the decoder's `extent()` is `None`, as for 2 GiB or more):
     `Protocol` for every operation that needs this status, a `lookup` with
     such a parent or child too;
   - **over the bound,** with a length: attributes are served. Else a file
     gives `NotSupported` and a directory `Protocol`, a `lookup` in it too.
7. **A change between the status and the data** `[OWN]` gives what the fetch
   code gives. It cannot tell a changed length from a malformed reply. The
   first check that fails decides, in this order, and nothing after it is
   looked at:

   | What the data's reply shows | Answer |
   |---|---|
   | more bytes than the transport's cap | `Protocol`, and the connection is retired |
   | more bytes than planned for this piece, or a number that its own status and range do not give | `Protocol` |
   | another kind | `Stale` |
   | for a directory or a file of one piece, another length than planned | `Protocol` |
   | for a file of several pieces, a length over 4,194,304 | `Protocol` |
   | for a file of several pieces, another length; for any object, another version | `Stale` |

   No bytes and no names go out in any of them, and the next request sees the
   new state.
8. **Attributes** come from that request's status alone:

   | Field | Value |
   |---|---|
   | node | the `NodeId` of the entry or the handle |
   | kind, size, links, data version | as the status gives them |
   | mode | the permission bits; set-uid and set-gid are cleared `[ADR 0004 L3.2: Firm]` |
   | owner, group | "unmapped": a cell's ids mean nothing on this machine `[OWN]` |
   | modified | the client's modification time; one that cannot be represented is `Protocol` |
   | accessed, changed, created | absent `[ADR 0016, point 2: Firm]`. How each reply shows that is in fuse-codec.md, 5.5, point 8 |

9. **Errors of a call** are those of vl-fs-read.md, section 7 and Q1. Every
   server abort is `Protocol` today. So a file that may not be read shows as an
   input/output error, not as "permission denied", until the codes are
   established `[OWN]`. From then a refusal that says something about an object
   passes the last check like any other answer.

### 5.9 Listing a directory

ADR 0016, point 1 (Firm), sets the rule and names its cost. The mechanism is
this page's `[OWN]` where no other tag stands.

1. **Positions.** Each page fetches and decodes the whole directory. The
   entries other than `.` and `..` are numbered from 1, without a gap, in the
   directory's order (directory-format.md, 5.6, point 2). The core hands out
   neither `.` nor `..`; Linux programs were seen to do without them
   (fuse-codec.md, 12.1, FM7). The **count** that is compared is that of the
   whole enumeration, those two included. The version is that of the status
   that came with the contents.
2. **The state** of a directory handle: a mark, the version, the count, and the
   **furthest** position. It is empty after the open. It has one size, however
   long the directory is.
3. **The cookie** is a number of 64 bits. Bits 0 to 15 hold the position of its
   entry (1 to 1,600, the most records that the contents can have), bits 16 to
   62 the mark (1 to 2⁴⁷ − 1), and bit 63 is 0. None is 0, which means "from
   the start".
4. **Marks** come from one counter for the process and are never given out
   twice, also not after a page that failed. When none is left, every start
   gets `Busy`, and listings under way go on.
5. **A page from the start** draws a new mark and compares nothing. **A page
   from a cookie** needs the state's version and count again, both, else
   `Stale`, and gives the entries after the cookie's position.
6. **What is recorded,** once the reply was accepted. The driver says how many
   entries, n, it put into the reply; it may have cut the page at the first
   that did not fit.
   - After a start: the new mark, this fetch's version and count, and furthest
     = n. An accepted empty reply gives furthest 0, and so no good cookie.
   - After a page from position p: furthest = p + n if that is higher. Nothing
     else changes.

   A page that failed or was refused by the codec changes nothing, also if it
   was one from the start: the listing before it and its cookies go on
   `[ADR 0016, point 1: Firm]`. The one exception is a page that saw a known
   location difference: it finishes the handle and all its cookies (5.6, point
   5). A number n above the entries that the page had ends the mount (A7).
7. **A cookie is good** if bit 63 is clear, its mark is the state's, and its
   position is between 1 and furthest. Any other but 0 is `Stale`, before any
   call. That is exactly the cookies whose entry was put into an accepted
   reply: a start delivers 1 to n, and a page from a good p delivers p + 1 to
   p + n. After a write of unclear result the mount has ended, so no cookie of
   that reply can come back.
8. **A page stays with its snapshot** `[ADR 0016, point 1: Firm]`: the mark is
   compared before the first call, only an accepted start replaces it, and no
   other request runs in between.
9. **After a rewind** old cookies are `Stale`, also when nothing changed. POSIX
   leaves open what a `seekdir` to a position from before a `rewinddir` does
   `[E81 seekdir, rewinddir, DESCRIPTION: CONFIRMED]`. If two programs share an
   open directory and one starts again, the other gets `ESTALE`.
10. **An entry** has its name, its cookie, the object's vnode number as display
    number, and no kind, since the contents do not say it. That number need not
    be the inode number of a later `lookup`. A name that the contract cannot
    carry fails the page with `Protocol` `[ADR 0004 C46.4: Working]`.
11. **The end** `[ADR 0016, point 1: Firm]`. A page after the last entry is
    fetched, compared and granted like any other, and is then empty. The saved
    count alone never ends a listing.

### 5.10 Connections and a server's own calls

1. **Two connections are kept** between requests `[OWN]`: one to the location
   service, one to the file server. With new ones for each request the 4,096
   identities would be gone after about 2,000. The policy is asked at every
   opening, before every call and at the last check.
2. **A connection stays open** `[OWN]` after a call that completed on the wire,
   also when its result was then refused as crossed by a break, and after an
   abort with a positive code, which is the server's own. After any other end
   it is retired: a call that was not sent, a negative code, a deadline, a
   failed clock, a lost peer, a reply that is malformed or too large. The file
   connection is retired too if a request's entry names another server or
   another address.
3. **When the identities are used up,** a request that needs a new connection
   gets `Busy`, with a counter of its own `[OWN]`.
4. **Between requests nothing answers a server** `[OWN]`. Its calls are
   answered only while a call of ours can sponsor them (rx.md, 5.10, point 11).
   No reader here is harmed, as nothing is kept; another client's write may
   wait for us (ADR 0015, row 7).
5. **The two drains,** before a request's first call and at its last check
   `[OWN]`: the owner reads what waits in its sockets until each would block.
   Each datagram is counted before it is judged `[ADR 0004 C16.1, C24.7:
   Firm]`. **Every receive counts, one that gives an error too, and 1,024
   without an end give `Stale`;** there is no look at whether more waits. After
   each batch of at most 64 the clock, its doubt, the deadline and the tickets
   taken so far are looked at, and a failure ends the drain and the request. So
   a longer backlog costs one `Stale` for each 1,024, and no break in it is
   passed over. A break from before the request, counted in the first drain,
   does no harm: no ticket exists yet.
6. **Where packets may go** `[OWN]`. The mount program gives the transport the
   endpoints of its model servers at the start. Before every hand-off the
   transport refuses any other destination, whatever a location reply, a ticket
   or a caller says. The call then counts as not sent.
7. **The record of a server's call numbers** is rx.md's and is not made longer
   here `[OWN]`. It ends when no call of our connection can sponsor any more
   (its 5.10, point 11), so a repeated or late packet can look like a new call.
   That harms nothing: the suspect count is raised before the record is looked
   at (but for the exempt question of section 4). The packet can cost a `Stale`
   and one more answer, and never makes a refused reply good.

### 5.11 Where it may run

1. **ADR 0015's gates** `[ADR 0015, "Prerequisites": Working]`. Rows 1, 1a and
   2 are closed for any real server: the paragraph that eases them is for the
   evidence program "and for no other build". Rows 3, 4 and 7 stay closed too.
   Rows 5, 6a and 6b do not bind, since there is neither trust nor a keepalive.
   So the servers are models in the child process, over a transport that no
   other host reaches and that sends to nobody else (5.10, point 6).
2. **The kernel** `[OWN]`. Until it is measured on a kernel what that kernel
   keeps of names, attributes, pages and mappings (Q2, Q3), the mount runs
   there only in isolated tests: on a machine with no ordinary user and no real
   data, with accounts and sessions that the test makes and ends itself. No
   other use is allowed, in a lab or elsewhere, and no instruction to a person
   stands in for this. By C15, point 5 (Firm), such a kernel "does not
   qualify".
3. **Sessions and accounts** `[ADR 0004 C18.7: Firm]`. The mount program does
   not notice that either ends. Under point 2 the test ends the mount first.
   Any wider use needs this solved (Q7).
4. **Where the code lives** `[OWN]`. The runner is in `ironafs-client`; the
   mount program is in the unpublished `ironafs-rx-lab`, on which no shipped
   crate may depend; `serve_direct` is compiled outside tests for that program
   alone. `ironafsd` uses none of it. Before it mounts, the mount program says
   that what it shows is not authenticated.
5. **User documentation** `[ADR 0016, point 2: Firm]` comes with the mount
   program. It says that access and change times are not known; that every reply
   has the modification time in their place; that STATX also marks them as
   absent, but a program may print the value all the same, as `stat` was seen
   to do (fuse-codec.md, 12.1, FM21); that `ls -lu`, `ls -lc` and backups that
   look for a new change time are misled by this; that a directory that changes
   ends a listing with `ESTALE`; and what 5.3 says about waiting and
   interrupts.

### 5.12 What is refused

`mount_fuse` does not mark the kernel mount read-only, so requests to change
something do arrive. They are judged in the order of this table: the opcode
alone decides first, before the body is read (fuse-codec.md, 5.4, point 12).

| Request | Answer | By |
|---|---|---|
| SETATTR, SYMLINK, MKNOD, MKDIR, UNLINK, RMDIR, RENAME, LINK, WRITE, CREATE | `EROFS` | driver |
| RENAME2 | `EINVAL` | driver |
| FSYNC, locks, extended attributes and all else that the codec does not decode | `EOPNOTSUPP` | driver |
| file system statistics | `EOPNOTSUPP` | driver |
| OPEN or OPENDIR for writing, or with truncate, append or an unnamed file | `EROFS`; an access mode that does not exist: `EINVAL`; create and exclusive together: `EEXIST` | driver |
| a READDIR below 280 bytes | `EINVAL` | driver |
| a handle number that the driver does not know | `ESTALE`; a release of one: success | driver, as today |
| a uid that is not permitted | `Access` | core |
| `read_link`, after the checks of 5.2, points 3 and 4 | `NotSupported` | core |
| an open by name, a named stream, a share access other than `ALL`, any operation that 5.8 does not list | `NotSupported` | core |

**An open that asks to create but not to write** (`O_RDONLY` with `O_CREAT`) of
a file that exists arrives as an ordinary OPEN and is served as one; for a file
that is absent the kernel sends CREATE (fuse-codec.md, 12.1, FM16).

`[OWN]`: none of the refusals looks like success of what was asked, or like "no
such file" `[ADR 0004 C46.4: Working]`.

### 5.13 The wider contract's two open questions

For this mount alone; both stay open for every other `[OWN]`.

- **vfs-contract.md, Q11** (how checking, adding and tearing down fit
  together): one thread does all three. It adds nothing before the write (5.2),
  nobody else can take the room it set aside, and the tables go after the loop
  (5.4). There is no lock. Purges, share access, pins and subscriptions do not
  exist here.
- **Q12** (how a lookup is recorded): 5.7, points 2 and 3.

### 5.14 What the code lacks

INSPECTED, 2026-12-26. Each comes before the first mount.

| In | Missing |
|---|---|
| `ironafs-proto` | the identity of the one site with flag 0x14, also when the entry's volume ids or flags give no usable site |
| `ironafs-client`, owner | location tickets (5.6); one drain with the bound of 5.10 in both places; the values of 5.6, point 4, handed out before any error about the site; what it has for its own listing (several tickets, an answer that rests on a status alone) open to the runner; the last check apart from the building of the answer, and its result carried through the write; connections kept between requests |
| `ironafs-client`, runner | all of it: tables, operations, pages |
| `ironafs-fuse` | `serve_direct` and its trait; an error in place of an encoded reply that was not written; the number of entries written; the refusal of a small READDIR; the node of the request header handed on; the kind of a release |
| `ironafs-rx-lab` | the mount program: parent, child, helper, model servers, a transport that knows its endpoints; the user documentation |

`ironafs-os` can mount, but neither make a mount namespace nor unmount. The
parent is therefore started in a new namespace by its fixture and runs the
system's `umount`, as the driver's kernel tests do today `[OWN]`.

## 6. Arithmetic

| Id | Operation | Bound, and the result at overflow |
|---|---|---|
| A1 | arrival + 20 s | checked, on the boot clock; `TimedOut` |
| A2 | offset + length of a READ | checked in `u64`; the types bound both (vfs-contract.md, 5.2); the sum is cut to the file's length |
| A3 | the first and last piece of a range | division by 262,144 after A2; at most five pieces for 1 MiB |
| A4 | references of a node | checked; at the top `Busy`, before the write; below zero the entry goes and a fault is counted |
| A5 | the next `NodeId`, handle id and mark | checked; exhausted is `Busy`, never a second use |
| A6 | mark × 65,536 + position | cannot overflow for a mark below 2⁴⁷ and a position of at most 1,600; both are checked when made |
| A7 | p + n | at most the count, since n is at most the number of entries the page held; a larger n from the driver records nothing and ends the mount (5.4) |

`[OWN]` for every row (coding standards, rule 2).

## 7. Errors and failure

Each refusal leaves the tables as they were, except that a known difference
finishes its handle (5.6), and sends no data `[ADR 0004 C46.4: Working]`. The
tests come with the code. Unmarked: the runner's, in
`crates/ironafs-client/src/mount/tests.rs`. D: the driver's, in `ironafs-fuse`.
L: the mount program's, in `ironafs-rx-lab`, which holds the helper, the
transport and the closing of the owner. K: on a kernel with the mount program.
Each must fail when a fault beside it is planted `[OWN]`.

| Id | Order of events | Result | Test | Planted fault |
|---|---|---|---|---|
| F1 | the clock fails at the arrival; then FORGET and a release | `TimedOut`, no call; both still work | `no_arrival_no_call` | use the last good sample |
| F2 | after the drain began, and after the reply was encoded: the clock fails, is in doubt, or the deadline passes | `TimedOut`; the prepared reply is dropped, nothing recorded | `last_check_samples_again` | reuse the drain's sample; check before the encoding |
| F3 | a server never answers | `TimedOut` after 20 s, the connection retired; the next request works | `silent_server` | keep the connection |
| F4 | the host sleeps during a call | the sleep counts: `TimedOut` | `sleep_counts` | use the awake clock |
| F5 | INTERRUPT for a request that was answered, then a new request | ignored; the new one is served | D `late_interrupt_ignored` | keep it and apply it to the next request |
| F6 | each write result but the whole length, for a `lookup`, an open, a page, an error in place of a refused encoding, a driver's own answer and INIT | the core hears "not accepted", the handle map is unchanged, the loop ends | D `unclear_write_ends_mount` | go on after `ENOENT`; leave out INIT or the errors |
| F7 | "not accepted" for a `lookup` with and without an older reference, for an open, and for a page from the start; then an earlier cookie | the count as before, no handle, the earlier listing goes on | `refused_reply_records_nothing` | record when the answer is made |
| F8 | the codec refuses a value, a page from the start among them; the last check refuses an encoded reply; the error is accepted | one error and nothing else is written; nothing recorded, the mount goes on | D `replaced_reply_records_nothing` | take "a write succeeded" for "accepted"; write the prepared reply |
| F9 | a full node table: `lookup` of a new file, then of a known one; a full handle table: an open | `Busy`, success, `Busy` with no call; FORGET and releases work | `full_tables` | reserve after the write |
| F10 | FORGET to zero while a handle is open, then `lookup` of the same file | the handle's reads and attributes work, with the old id; the lookup gives a new id; the old one is `Stale` | `node_lifetimes` | look the node up at each read; hand out the freed id |
| F11 | an entry with the root's `FileId`: `lookup`, FORGET of one, use of the root; then FORGET of more than is held, for a node and the root | node 1, the count back at 0, no fault; then the entry goes, the root stays, a fault for each | `root_and_counts` | start the root's count at 1; subtract with wrapping |
| F12 | a read, a page and attributes whose header names another live node | `Stale`, no call; the handle stays | `handle_and_node_must_match` | compare for reads only |
| F13 | the same requests and a release, at the driver | the core receives the header's node | D `header_node_is_handed_on` | pass the node that was opened |
| F14 | a release with a wrong random value, of the other kind, or naming another node; then a read through the handle | as 5.7, point 6; the handle lives and reads | `release_checks_first` | remove by handle id alone |
| F15 | RELEASEDIR for a file handle; a release that the core refuses; then a READ | `ESTALE` each; the READ is served | D `refused_release_keeps_the_handle` | take the entry out of the map before the core's yes |
| F16 | a caller capability of the request before, and capabilities of a caller and a handle never minted here, on each operation | `Stale`, no call | `unrecorded_capabilities` | check at release only |
| F17 | many requests that succeed, are refused, or fail between `attest` and `answer` | never more than one caller record, none after the end | `one_caller_record` | empty the slot after a success only |
| F18 | another uid, and uid 0 | `Access`, nothing minted, no call | `other_uid_refused` | mint for every uid |
| F19 | an unknown critical extension; an unknown other one, on a success and on a failure (the core called directly) | `NotSupported`; its tag is named both times | `extensions_are_walked` | skip the walk; name tags on success only |
| F20 | a break between status and data; between the parent's contents and the child's status; waiting in the socket at the last check | `Stale` each; no data call after the first, no reference after the second | `break_at_each_point` | send the data call without its planning ticket; compare the last ticket only; skip the drain |
| F21 | a break waited since before the request | counted before the first call leaves; the request succeeds at once | `idle_break_seen_first` | skip the first drain |
| F22 | in each drain: 1,023 receives, then "would block"; 1,024 datagrams, 1,024 errors, or a mixture; the clock fails, or the deadline passes. A break behind 1,024 datagrams | goes on; `Stale` with no further receive, and no call if it was the first drain; `TimedOut`. The next request counts the break | `drains_are_bounded` | count datagrams only; read one more to look; no clock in the first drain |
| F23 | the file changes, its break lost: between two requests, two READs among them | the later one shows the new version whole | `next_request_next_version` | plan from the last request's status |
| F24 | an absent name: with listing undecided; with a break before the last check; with neither | `Access`; `Stale`; `NotFound` | `absence_is_checked` | return `NotFound` from the fetched contents |
| F25 | a wrong kind, a link and a file over the bound, each with a break before the last check | `Stale` each | `refusals_are_checked` | return the refusal directly |
| F26 | listing denied, and undecided: at `open_directory`, and in the contents' status of a `lookup`, a page and the empty last page | `Access`, no handle, no name shown | `names_need_grant` | let "undecided" pass |
| F27 | each row of 5.8, point 7; another kind together with too many bytes | the error of that row; `Protocol` for the pair; no data | `change_between_status_and_data` | compare lengths only; look at the kind first; keep the connection after a reply over the cap |
| F28 | the server refuses the data: for an open, a READ at the end and one of length 0 | the call's error; no handle, no empty answer | `read_right_is_asked` | open from the status; answer without a fetch |
| F29 | each mask, alone and combined, on a file and a directory whose mode bits allow everything | as 5.8, point 4 | `access_answers` | answer from the mode bits |
| F30 | a length of 2 GiB; a nonzero upper word; a file one byte over the bound; a directory over it | as 5.8, point 6 | `lengths_not_served` | use the low word as the length |
| F31 | a known node is now a link; a handle's object is now of another kind, or a link | `NotSupported`; `Stale` for both | `kinds_change` | trust the kind of the lookup or the open; test for a link first |
| F32 | through a handle, after the server took the kept right away: attributes, with the status given and then refused | served; then the call's error; the handle stays | `attributes_need_a_status_only` | require the kept right; answer from the open |
| F33 | each of the three location values differs, alone; seen by a read, a first page, a page from the start after a listing, the last page and attributes; then the old value is back | `Stale`; that handle stays finished and its cookies with it; another handle, not used meanwhile, the node and a new open work | `location_difference_ends_handle` | leave one value out; compare again after a difference; keep the listing after a failed start |
| F34 | an id differs in an entry without a usable site; the read/write id is 0 and the server differs; the server differs and has no address | `Stale`, finished | `known_difference_decides` | look at missing evidence first |
| F35 | each kind of missing evidence, a refused reply with another id in it and an id of 2³¹ among them, for a read, a page, attributes and an open | the error of 5.6, point 6, no file server call; an open handle works later | `missing_evidence_ends_nothing` | take a missing value for equal; compare the ids of a refused reply |
| F36 | the volume moves between `lookup` and open; the server's address changes, its identity does not | both work, on a new connection | `moves_between_uses` | take the copy from the start's entry; compare the address too |
| F37 | for a node: the name stands for another volume id, then for the old one again | `Stale` with no file server call; then it works | `other_volume_under_the_name` | call with the entry's id |
| F38 | the address call's ticket was planned from another request's entry (the last check called directly); the location call's deadline is in doubt | `Stale`; `TimedOut` | `location_tickets_are_checked` | check file server tickets only |
| F39 | a valid location reply names an address that is no model's | no packet leaves, the call's error, the connection retired; the next request works | L `foreign_destination_refused` | check the location service's address only |
| F40 | the policy stops permitting the file server during a call, or the location server before the last check; the suspect count is used up | `Stale`, the connection ends, nothing more is sent, the mount ends | `policy_or_veto_ends_mount` | ask the policy for the file server only; go on with the next request; start the count again at 0 |
| F41 | 5,000 requests; then the identities are used up (the bound set low) | two identities used; `Busy` and its counter | `connections_are_kept` | open for each request |
| F42 | a call ends in each way of 5.10, point 2, a crossed result among them | kept or retired as it says; the next request works | `connection_after_each_end` | retire after a crossed result; keep after a call that was not sent |
| F43 | a server's call comes again in a later request, and late after the connection was replaced | the count is raised each time; `Stale` or one more empty answer, never the crossed result | `server_repeat_only_refuses` | look at the call number before counting |
| F44 | between two pages the version changes; only the count differs; either before the empty last page | `Stale` each | `later_page_is_compared` | compare one of the two; end by the saved count |
| F45 | a cookie of another handle on the same directory; of an earlier start, with nothing changed; with bit 63 set; 1 to 65,535 | `Stale`, no call | `foreign_cookies` | use the position alone |
| F46 | the driver cuts a page of ten entries after four; cookies 4, 5 and 10 under the same mark; then a long page, a short one from an early cookie, and the long page's last cookie | 4 goes on with the fifth entry; 5 and 10 are `Stale`; the last is good | `only_delivered_cookies` | record the core's page length; store each page's last position |
| F47 | the driver reports more entries than the page had | nothing recorded, the loop ends | `entry_count_is_checked` | cut the number to the page |
| F48 | `.` and `..` in the middle of the records, and gaps between them | the others have positions without a gap; the count includes the two | `positions_skip_dots` | number the two as well |
| F49 | on the same handle a page from the start: after the directory changed; accepted but empty, then any cookie | the new contents; `Stale` | `start_begins_anew` | compare at a start too; keep the old furthest position |
| F50 | READDIR with a size of 279, and of 280 with a name of 255 bytes | `EINVAL` with no call; one entry | D `small_readdir` | raise the size for the core only |
| F51 | the page builder is given a name that the contract cannot carry (called directly, since the directory's decoder refuses such names) | `Protocol`, no page | `bad_name_fails_page` | skip the entry |
| F52 | no mark is left (the counter set high) | a start gets `Busy`; a listing under way goes on | `marks_run_out` | begin again at 1 |
| F53 | the record of a node, and that of a handle, names another context, generation or binding (the tables called directly) | `Stale`; the root works | `records_are_compared` | ask only whether the entry is there; compare nodes only |
| F54 | a handle that lists is asked to read, and the server would allow it | `Access`, no call | `kept_right_narrows` | ask the server only |
| F55 | each opcode of 5.12 that would change something; each refused open flag; `O_RDONLY` with `O_CREAT` on a file that exists | as 5.12; the last is an ordinary open | D `mutations_refused` | one error for all; refuse every `O_CREAT` |
| F56 | the device ends; DESTROY; `end` says so after a reply and after a FORGET | no further receive; DESTROY has its reply | D `loop_ends` | ask `end` after replies only |
| F57 | the loop ends in each way of 5.4, point 4, but the kill | the owner is closed, and nothing is sent afterwards | L `owner_closed_after_loop` | return without closing it |
| F58 | a device write that does not return (a device that blocks); a closing that hangs; a request that took 29 s and then an ordinary closing | the helper ends the process within 30 s; the same; the closing is finished | L `helper_ends_what_hangs` | arm it only until the encoding; not anew when the loop ends |
| F59 | after an answered request, a FORGET, a BATCH_FORGET and an INTERRUPT: no request for 60 s, then one | it is served each time | L `helper_rests_while_idle` | disarm it after a reply only |
| F60 | the serving thread opens a path under its own mount | the helper ends the process | K `helper_ends_self_open` | arm it only around the write |
| F61 | an unmount from outside while the loop waits in receive, and while a request runs | both processes end by themselves, the mount is gone | K `outside_unmount` | receive again after the end |
| F62 | with a request outstanding the child is killed, or is ended by the helper while its write is held back; the start fails while a program waits at the mount point | the waiting program gets an error, the mount is gone, the parent ends, all in bounded time | K `dead_child_leaves_no_mount` | the parent keeps a copy of the descriptor; let the child unmount |
| F63 | the child looks at itself before its first call; started once with a privilege left | no uid or gid 0, no further group, no capability; it ends at once | K `child_has_no_privilege` | start it as the parent's user |

## 8. Security

1. **Someone on the path** can forge every answer: false names and bytes for
   the one permitted user, refused requests, finished handles. No other user,
   token or cached state is reached `[ADR 0004 C19.1: Firm]`.
2. **A host off the path** can raise the suspect count or fill the socket, and
   so stop the mount from serving. It fails closed. ADR 0015, row 3, keeps the
   port unreachable until that is bounded.
3. **A hostile file server** can send any length, version, name or directory,
   and make each request last its full deadline. 5.1 and 5.3 bound it.
4. **Another local user** reaches the mount because of `allow_other`. The core
   refuses the uid, uid 0 too. That holds for requests that arrive: what a
   kernel answers by itself is not measured, hence 5.11, point 2.
5. **The privileged parent** reads neither a request nor a packet; the child,
   which does, has no privilege (5.4).
6. **The kernel's requests** are untrusted: node ids, handle numbers, cookies,
   offsets and counts are looked up or checked, never used as an index.

## 9. How the invariants are kept

| Invariant | Kept by | Tests |
|---|---|---|
| C8.1 to C8.3, C40.2, L1.1 | 5.2, points 3 and 4; 5.7, point 6 | F14 to F18, F29 |
| C13.1 | 5.2, point 4; 5.6, points 4 to 6; 5.7, point 4 | F10, F12, F13, F33 to F37, F53 |
| C13.2 | 5.7, point 5 | F28, F32, F54 |
| C13.4 | 5.2, point 3 | K `passed_descriptor_reads` |
| C16.1, C16.2 | 5.2, point 7; 5.10, point 5 | F20, F21, F22, F24, F25, F43 |
| C16.3 | 5.2, points 6 to 9 | F2, F6 to F9, F20 |
| C18.1, C18.7 | 5.7, points 3 and 4; 5.11, point 3 | F53 |
| C19.1, C20.1 as ADR 0016, point 3, narrows it | 5.1, point 1; 5.7 | F23; `nothing_is_reused`: each answer comes from its own request's calls |
| C22.2, C22.6 | 5.7, point 5; 5.8, points 2 and 3 | F24, F26, F28 |
| C22.7 as ADR 0016 has it | 5.9 | F7, F33, F44 to F49, F52 |
| C24.3, C24.7 | 5.6, point 5; 5.1, point 6; 5.10, point 5 | F33, F43 |
| C46.4, L1.2 | 5.8, 5.12 | F27, F28, F30, F44, F51, F55; `absent_times_stay_absent` |
| N28.4 | 5.8, point 4 | F29 |
| N41.4, N41.9 | 5.2, point 4 | F19 |
| L1.7 | 5.3; 5.4, points 1 and 2 | F3, F22, F58 to F62 |
| L3.1 to L3.3 | 5.1, point 5; 5.8, point 8 | K `set_uid_root_gains_nothing` |
| L4.1, L4.3 | 5.1, point 5 | the codec's own tests of the INIT reply |
| O24.1, L7.1 | 5.4, points 1 and 2 | F62, F63 |
| ADR 0015, points 2 and 5 | 5.4, points 3 and 5; 5.10, point 1 | F40, F57 |

## 10. Tests

None exists yet: each name in sections 7 and 9 is one to write.

### 10.1 to 10.4 Vectors, round trips, rejects, fuzzing

Do not apply: this page defines no bytes. The cookie of 5.9 never leaves the
machine; `cookie_round_trip` covers its largest mark and position, and F45 what
is refused.

### 10.5 Acceptance cases

On a real kernel mount, under 5.11, with the model servers in the child:

| Case | Must be seen |
|---|---|
| `ls` of the root, of a directory that needs several pages, and of an empty one | every name once, in the directory's order when unsorted |
| `cat` of an empty file, of one byte, of exactly one piece, of several, of 4 MiB | the bytes, compared by digest |
| `cat` of a file one byte over 4 MiB | an error, no bytes |
| a missing name; `touch`, `rm`, `mv` and a write | "No such file or directory"; the errors of 5.12, and no call that could change anything |
| `cat` of the same file before and after a change at the server | the old bytes, then the new |
| `set_uid_root_gains_nothing`: a file whose status says owner 0 and mode 4755 is started by the permitted user; the same with set-gid | the mode shown has no set-id bit, and a process so started has the user and group ids it had before |
| `passed_descriptor_reads`: the permitted user hands an open file to a process of another test account | that process reads through it, and is refused when it opens the file itself |
| two programs read while the server is silent, and one is interrupted | each ends within the time of 5.3, point 2 |
| unmount during a slow read | the read fails, the mount is gone, both processes end |

If the program of the set-uid case does not start at all, the case shows
nothing: the test then says so and fails. What the kernel asks for is recorded
in each case, for Q2.

## 11. Revisit if

- What ADR 0004 names as the cause to revisit C20, C39 or L5 comes about.
- The abort codes are established: 5.6, points 3 and 6, and 5.8, point 9.
- A second thread that serves, a second context or volume, or a cache is
  wanted. The argument of 5.2 then no longer holds, and C39, point 2, binds.
- ADR 0016 changes: 5.6, 5.7, 5.8, point 8, and 5.9 rest on it.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md), the lines of section 1, and C37 | all |
| D2 | DECISION | [ADR 0015](../adr/0015-callback-admission.md), points 1 to 6 and "Prerequisites" | 5.4, 5.10, 5.11 |
| D3 | DECISION | [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 to 3 | 5.6 to 5.9, 5.11 |
| D4 | DECISION | [callbacks.md](callbacks.md), 5.1.1, and [rx.md](rx.md), 5.2, 5.7, point 14, and 5.10, point 11 | 5.2, 5.3, 5.10 |
| D5 | DECISION | [vl-fs-read.md](vl-fs-read.md), 5.1, 5.7, 5.9, 7 and Q1 | 5.6, 5.8 |
| D6 | DECISION | [volume-incarnation.md](volume-incarnation.md), 5.1.1 and 5.4 | 5.6 |
| D7 | DECISION | [directory-format.md](directory-format.md), 5.2 and 5.6 | 5.9 |
| D8 | DECISION | [fuse-codec.md](fuse-codec.md), 5.4 to 5.7 and 12.1 | 5.2, 5.3, 5.5, 5.8, 5.9, 5.11, 5.12 |
| D9 | DECISION | [vfs-contract.md](vfs-contract.md), 5.1 to 5.8 and 5.12 | all |
| E81 | SPECIFICATION | POSIX.1-2024, `seekdir` and `rewinddir`, DESCRIPTION | 5.9 |
| O1 | OWN | this project's owner, decoders, codec and driver, read on 2026-12-26 | 5.2, 5.4, 5.5, 5.6, 5.8, 5.10, 5.14 |

### 12.1 Observed behaviour

None of its own. What one kernel did with these messages is in fuse-codec.md,
12.1.

## 13. Open questions

- **Q1. The device write.** Which results, `ENOENT` first, prove that the
  kernel took nothing of a reply? Does a program that is killed while it waits
  bring one about? Until both are measured, each of them ends the mount (5.2,
  point 8). Can a blocked write keep the child from ending, so that the parent
  waits in vain? Does the end of the child free every waiting program?
  Measured with #92. Blocks: any use beyond 5.11, point 2.
- **Q2. What the kernel keeps** of names, attributes and pages under zero
  lifetimes and direct I/O. L2, point 5, asks for a "tested uncached mode".
  Measured in 10.5's runs, with two accounts. Blocks: the same.
- **Q3. Mapped files.** Which mechanism refuses private mappings, or drops
  their pages, on each kernel (C15, points 2 and 5; L4, point 2)? Blocks: the
  same.
- **Q4. Many calls on one anonymous connection.** Does a real server serve
  thousands over hours, and what does it do with an idle one? Seen in a run
  that Q6 allows. Blocks: any claim that 5.10, point 1, works with a real
  server.
- **Q5. A server with several addresses.** Is the chosen address the same each
  time? If not, each change costs one of the 4,096 identities. Seen on a model,
  or in a run that Q6 allows.
- **Q6. The first real server.** Rows 1, 1a and 2 of ADR 0015 need their full
  evidence, or the owner extends the evidence program's paragraph to this mount
  program. Blocks: any run against a real server.
- **Q7. The end of a session or account.** How does the mount program learn of
  it (C18, point 7)? Blocks: any use beyond 5.11, point 2.

## 14. Review

Written by `claude-code:claude-opus-5-6`. No review of the present text yet.
All readings so far were on 2026-12-26, by `codex:gpt-6.2-sol` and
`gemini:gemini-4-neon-high`, and all failed, security too (blockers, majors,
minors):

- the design before this one, with one thread that read the device and one that
  answered: 4/11/3 and 0/9/4. It was replaced, not repaired;
- the first text of the present design: 3/10/2 and 0/9/2. The design stood, and
  all findings were repaired in one batch.

The review record will be linked here.
