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
| C20, point 1 | "Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse." As [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), point 3, narrows it, in effect only with the owner's merge of that record (Q7) | Working | 5.1, 5.7 |
| C22, points 2 and 6 | "Where it cannot be made reliably, the reader's own data fetch decides."; "each need the reader's own current grant on every directory consulted." | Firm | 5.8 |
| C22, point 7 | "the cookie is checked against the handle's own snapshot, not against the directory's live version." As ADR 0016, point 1, supersedes it in part | Firm | 5.9 |
| C24, points 3 and 7 | "Weak evidence never evicts another context's data or the pool's, never retires their handles"; "Nothing the callback service receives, probe or break, raises it; such input may only lower trust." | Firm | 5.6, 5.10 |
| C33, point 7 | "keeps volume location entries with lifetimes"; "Busy and offline answers are retried with jittered backoff up to the deadline." | Working | 5.6 |
| C39, point 2 | "**Ingress is separate from execution.**" Not followed: 5.3, point 5 | Working | 5.3 |
| C40, point 2 | "A context's local parts are what the operating system **attests** for a request or a connection, never what a caller asserts (C41)." | Firm | 5.2 |
| C46, point 4 | "**A failure never looks like success:**" | Working | 5.8, 7 |
| N28, point 4 | "Every access answer an OS layer gives (L1) is backed, **per right**, by a current server-derived grant." | Firm | 5.8 |
| N41, points 4 and 9 | "**A request with an unknown critical extension is refused whole**"; "An unknown one is ignored, and the reply names it as ignored." | Firm | 5.2 |
| L1, points 1, 2 and 7 | A layer never "decides access, or caches an access decision", "turns an error into success, an empty or short listing, zero bytes or a made-up attribute" (as ADR 0016, point 2, reads it), or "waits without a deadline" | Firm | 5.2, 5.3, 5.8 |
| L3, points 1 to 3 | "The mount is always `nosuid,nodev`."; "the attribute mapping clears set-uid and set-gid bits and never presents a device node."; "An acceptance test shows that a set-uid-root file in a cell does not change a local process's credentials." | Firm | 5.1, 5.8, 10.5 |
| L4, points 1 and 3 | "The FUSE writeback cache is never enabled."; "The kernel's own permission checks are never used in place of the core's" | Firm | 5.1 |
| L5, points 1 to 3 | "Every open uses direct I/O." and its neighbours | Working | 5.1 |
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
2. **Left to other pages** `[OWN]`: the bytes of FUSE messages
   ([fuse-codec.md](fuse-codec.md)); the RPCs, their caps, checks and errors
   ([vl-fs-read.md](vl-fs-read.md)); directory contents
   ([directory-format.md](directory-format.md)); tickets and the suspect count
   ([callbacks.md](callbacks.md), 5.1.1;
   [seams-and-scheduling.md](seams-and-scheduling.md), 5.4); Rx
   ([rx.md](rx.md)).
3. **Left out** `[OWN]`: a second worker, context, volume or credential
   generation; any cache, purge or notification to the kernel; writing, locks
   and share access; a layer in a process of its own. Each needs rules that
   this page does not have (section 11).

## 3. The design in short

1. **One thread serves the mount.** It receives a request, serves it to the
   end, writes the reply, and only then receives the next. A second thread can
   only end the process `[OWN]`.
2. **What a reply gives away is recorded after the kernel took it:** a
   reference, a handle, a place in a listing. So nothing has to be taken back
   `[OWN]`.
3. **No answer serves twice** `[ADR 0004 C20.1: Working]`. A node keeps which
   object it is and who looked it up; a handle keeps the closed list of 5.7
   `[ADR 0016, point 3: Working]`.

## 4. Terms

- **Owner:** the object in `ironafs-client` that holds the sockets, the
  connections, the policy checks and the tickets. **Runner:** the part still to
  be written there that serves the contract's operations for this mount.
  **Mount program:** the unpublished program that builds both, mounts, runs the
  loop and unmounts.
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

1. **One of each** `[OWN]`: one process, mount, binding and volume (named at
   the start, served from its read/write version), one permitted uid and one
   credential context with one generation. The context has no token and no way
   to get one, so nothing obtained here can reach an authenticated request
   `[ADR 0004 C19.1: Firm]`.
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
   and says `Access` `[ADR 0004 C8.1, C8.3, C40.2, L1.1: Firm]`. A handle
   operation is not asked for its uid: a descriptor given to another process
   goes on working `[ADR 0004 C13.4: Firm]`.
4. **Look up, before any call** `[OWN]`. The first that applies answers:
   1. a capability that the core has no record of: `Stale`
      `[ADR 0004 C8.2: Firm]`;
   2. an unknown critical extension: `NotSupported`. The tags of unknown
      non-critical ones are kept for the completion, which names them whether
      the request succeeds or fails `[ADR 0004 N41.4, N41.9: Firm]`. FUSE sends
      no extensions, so on this mount the list is empty; the core walks it all
      the same;
   3. a node that is not in the table, or whose record names another context,
      generation or binding: `Stale`;
   4. for a handle operation, a request header that names another node than the
      handle's, or a finished handle: `Stale`;
   5. an operation that the handle's kept right does not cover: `Access` (5.7);
   6. a cookie that is not good: `Stale` (5.9);
   7. for an open, a full handle table: `Busy`.
5. **Fetch** `[OWN]`. Read what waits in the sockets (5.10, point 5). Then ask
   for the location (5.6), then the status, then the data (5.8), each by a call
   made for this request.
6. **The last check** `[ADR 0004 C16.2, C16.3, C22.6: Firm]`. **Every answer
   that says something about an object or a name passes it,** also "no such
   name", a wrong kind, a link, a file that is too large and a right that is
   missing. An error that says only that the request could not be done
   (`Stale`, `TimedOut`, `Offline`, `Busy`, `Protocol`) goes out without it: it
   claims nothing that a break could make untrue.
   1. **Drain.** Read the sockets until each would block, sending nothing and
      starting no call. At most `PUBLISH_DATAGRAMS` = 1,024 datagrams are read.
      After each batch (at most 64) the deadline, its doubt and all tickets are
      looked at, and a failure ends the drain. If the bound is reached and more
      is waiting, the answer is `Stale`.
   2. **Sample the clock anew.** A failed sample, a doubt count above the
      deadline's, or a deadline reached: `TimedOut`.
   3. **Compare every ticket,** those of the location calls too (5.6): the same
      owner, connection and permit; for a file server's also the same suspect
      count and admission period.
   4. **Ask the policy again** for both servers (5.4, point 3).
   5. **Require the right** that 5.8 names, from this request's own replies.
7. **Reserve** `[OWN]`. If the reply gives away a reference, a handle or a
   listing's place, all that recording it needs is set aside now: the room, the
   count's next value, the id, the random value of the capability. What cannot
   be had is `Busy`. Recording can then not fail.
8. **Encode and write,** once. What the write returns decides `[OWN]`:

   | Result | Taken as | What follows |
   |---|---|---|
   | the whole length | accepted | record, then receive |
   | `ENOENT`, "no such request" | not accepted | nothing is recorded; receive |
   | `ENODEV` | the mount is gone | nothing is recorded; the loop ends |
   | anything else, a short write too | unclear | the same |

   If the codec refuses a value, nothing was accepted: the driver writes an
   error in its place, and nothing is recorded, whatever becomes of that write.
9. **Record** `[OWN]`. Only now the tables change: one more reference, the new
   handle, or the listing's state (5.9). A reserved id that was not used is
   never given out again.

**Why points 6 to 8 are the one step that C16, point 3, asks for**
`[ADR 0004 C16.3: Firm]`. From the first look of point 6.2 to the return of the
write, the thread reads no packet and no request. Everything that could take
authority away is recorded by this thread alone:

| What ends authority | Where it is recorded | Between the check and the write |
|---|---|---|
| a break, a reset, a lost count | the owner, when it reads a packet | the owner is not called |
| the admission period, a policy that no longer permits | the owner, when it is asked | the same |
| a FORGET that ends a node, a RELEASE that ends a handle | the runner, when it receives the request | nothing is received |
| context and generation | one of each, until the process ends | – |

So nothing can be recorded there, and what point 6 found still holds when the
write begins. **What can still change:**
- **the clock.** The deadline may pass, or the clock may fail, after the last
  sample. Encoding and one write lie between, and no authority here has a
  lifetime of its own;
- **the process may be killed.** Then nothing is written, or a whole reply was;
- **the kernel may give the request up.** Then the write says so (point 8);
- **a break may arrive and lie unread.** It is recorded before the next
  request's first call. C16 speaks of what is recorded.

### 5.3 Waiting

1. **The deadline is 20 s** for each request, from the moment it was received
   `[OWN]`. The contract's default is 60 s (its 5.8, point 3). Here a program
   cannot interrupt its request, and others wait behind it, so the value is
   low. It still leaves room for a lost packet, whose first resend comes after
   1 s (rx.md, 5.2).
2. **The worst wait of a program** `[OWN]`. The deadline does not count the
   time a request lies in the kernel. With n requests before it, a request may
   take up to (n + 1) × 20 s and the work between calls; at (n + 1) × 30 s the
   helper has ended the process. One server that does not answer makes the
   whole mount wait.
3. **INTERRUPT is not seen while a request runs** `[OWN]`. It is read
   afterwards and ignored (fuse-codec.md, 5.6, point 2). An interrupted program
   may have to wait for its answer all the same.
4. **The helper** `[ADR 0004 L1.7: Firm; the bounds are OWN]` is the only other
   thread. It ends the process if it stays armed for 30 s: one deadline, and
   room for the work and the write. It shares one value with the serving
   thread, the time until which it is armed, and touches nothing else. Armed:
   - during the start, from the first call until the mount stands;
   - from the return of each receive until the reply is written and recorded;
   - from the end of the loop until the process ends.

   So it ends a write that never returns, a request that outlives its deadline,
   and a thread that opens a path under its own mount and waits for itself.
   While the loop only waits for a request it is not armed: no program waits
   then. If the helper cannot be started, the mount is not made.
5. **What the decisions say to this.** L1, point 7, is kept: once received, a
   request waits for nothing that the deadline or the helper does not end. C39,
   point 2 (Working), is **not** followed. It is about the threads of
   `ironafsd`, and wants that a slow server never holds up an interrupt, a
   forget or a release; here it does. This exception is for the mount program
   alone, which is not `ironafsd` and is never shipped (5.11) `[OWN]`.

### 5.4 How the loop ends

1. **After the loop** `[OWN]`, whatever ended it, the same thread closes the
   owner and finishes that closing, so that no connection is left permitted
   `[ADR 0015, points 2 and 5: Firm]`. Then the tables go, the device is
   closed, and the mount program unmounts if the mount still stands. The helper
   is armed all the while. Nothing more is answered.
2. **The causes:**

   | Cause | Seen as | The request at hand |
   |---|---|---|
   | the device ends, or was unmounted from outside while the loop waited in receive | receive returns the end or `ENODEV` | none |
   | unmounted from outside while a request runs | the write's result, then the end from receive | not recorded |
   | DESTROY | a request | its reply is written, then the loop ends |
   | the policy no longer permits a connection | the owner's refusal, in a call or in 5.2, point 6.4 | `Stale`, then the end |
   | the owner's lasting veto: a count or period is used up, or a closing failed | the owner's refusal | `Stale`, then the end |
   | an unclear write (5.2, point 8), or a receive error that is not `EINTR` | the error | not recorded |
   | the process is killed, by the helper too | nothing | the kernel closes the device and the sockets |

3. **Policy** `[ADR 0015, point 2: Firm]`. The owner ends the connection and
   sends nothing more on it. As nothing is reloaded, no later request could do
   better, so the mount ends.
4. **A failed clock does not end the mount** `[OWN]`. The request at hand gets
   `TimedOut`. The next one takes its own sample and may succeed. While the
   loop waits in receive it needs no clock.

### 5.5 What the driver must offer

1. **Today** (INSPECTED, 2026-12-26) `serve` in `ironafs-fuse` runs two threads
   around a `Core` that answers later, and gives a reference or a handle back
   when its reply was not wanted.
2. **A second entry point beside it** `[OWN]`, here `serve_direct`, runs the
   loop of 5.2 on the caller's thread. It reuses the codec's session, the
   refusals, the conversions, the encoding, the error numbers and the reading
   of a write's result. It has no request ids of its own and so accepts any
   that the codec accepts. (`serve` ends the connection on an id of 2⁶³ or
   more. That is its own rule; the kernel promises nothing about ids.)
3. **A smaller interface is better than bending `Attachment` and `Core`**
   `[OWN]`. Those two are made for answers that come later from another thread.
   They have no place to say "the kernel took this reply, with this many
   entries", and `release` takes a capability that a refused release would
   lose. The new trait keeps the contract's payload types:

   ```rust
   pub trait DirectCore {
       fn root(&self) -> NodeId;
       fn arrive(&mut self, id: RequestId) -> Result<Ingress, VfsError>;
       fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError>;
       /// Serves one request to the end of 5.2, point 7.
       fn answer(&mut self, envelope: Envelope, request: Direct<'_>) -> Completion;
       /// Called once after each `answer`, before anything else.
       fn settle(&mut self, reply: Settled);
       fn forget(&mut self, node: NodeId, count: u64);
       fn release(&mut self, node: NodeId, handle: &HandleCap) -> Result<(), VfsError>;
       fn must_end(&self) -> bool;
   }
   ```

   `Direct` has one variant for each operation of 5.8. Those on a handle carry
   the capability and the node of the request header. `Settled` is "accepted,
   with n entries" (n counts for a page only) or "not accepted". Every method
   takes `&mut self`, so the compiler refuses a second thread, and no lock or
   signal is needed.
4. **The driver's own handle map** (handle number to capability) follows the
   same rule: room before the write, the entry after it, and out again when
   `release` said yes `[OWN]`.
5. **READDIR with a size below 280 bytes,** the largest single record, gets
   `EINVAL` before the core is asked `[OWN]`. From there on every page has room
   for one entry, so a reply is empty only at the end of a listing.

### 5.6 Where the volume is

1. **The start** `[OWN]`. Before it mounts, the mount program asks for the
   volume's location and fetches the status of its root directory (vnode 1,
   uniquifier 1), which must be a directory. Only the root's `FileId` stays;
   its volume id is the entry's read/write id.
2. **Every request asks again** `[OWN]`, by the volume's name. The new entry
   alone chooses the server. If its read/write id is not the volume of the node
   or handle at hand, the name now stands for another volume: `Stale`, and no
   file server is called. A node has nothing more to compare and is not changed
   by this.
3. **How C33, point 7, is read here** `[ADR 0004 C33.7: Working]`. A lifetime
   of zero is the shortest that a location cache can have, so "moved" and
   "offline" never meet an old entry. **Nothing is tried again after a server's
   refusal,** also with time left. C33 asks for that after "busy" and
   "offline", but no abort code has an established meaning yet (vl-fs-read.md,
   Q1, row 9), and each new try would hold up all other programs. The program
   gets the error and may ask again. This ends when the abort codes are
   established (section 11).
4. **An open notes three values** `[ADR 0004 C13.1: Firm; ADR 0016, point 1:
   Firm]` from the entry of its own request:

   | Value | Where it comes from | A difference means |
   |---|---|---|
   | the read/write volume id | word w248 (vl-fs-read.md, 5.1.3, point 5) | the name stands for another volume |
   | the read-only volume id | word w249, as a word: it does not say that such a version exists | the volume was made anew |
   | the server's identity | the site row with flag 0x14, the one read/write site | the volume moved, or was restored elsewhere |

   Without all three the open fails.
5. **Every later operation of the handle compares them** `[ADR 0016, point 1:
   Firm]` with its own entry: each read, each page, the empty last one too, and
   attributes through the handle. **A known difference decides,** even if
   another value is missing or no address can be had: the answer is `Stale` and
   the handle is finished at once. This is the one change that does not wait
   for the write, since it only takes away. Other handles and the node are not
   touched `[ADR 0004 C24.3: Firm]`, and the file can be opened anew. Another
   address of the same server is no difference.
6. **Missing evidence** `[ADR 0016, point 1: Firm]` is neither a match nor a
   difference: a lookup that failed or did not decode, an id of 0, no usable
   site or address. It fails the operation and ends nothing. The error is
   `Offline`, or what vl-fs-read.md gives for a failed call. An abort is
   `Protocol` today. Once rows R17 and R18 of its 5.9 are established, both are
   `Offline` here, never `NotFound`: a missing volume is not a missing file
   `[OWN]`.
7. **Location tickets** `[OWN]`. The owner gives none today. The entry call and
   the address call each need one, taken at hand-off: owner, connection, call,
   permit, deadline and its doubt. The address call names the entry call as the
   one it was planned from, and its reply must repeat the server identity that
   it asked for. The last check requires of them what 5.2, point 6.3, says, and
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

   The kept right only narrows. An operation needs it and the server's grant
   for this very request. A handle that lists never reads. A right that was
   lost is refused at the next use; the handle stays, and works again if the
   right returns.
6. **A release** `[OWN]` checks before it removes (vfs-contract.md, 5.6, point
   2). A request header that names another node: `Stale`, and nothing is
   removed. A capability with no record, or with another random value: nothing
   is removed, a fault is counted, and the answer is success, since the layer
   holds nothing. Otherwise the handle ends, a finished one too, before the
   reply is written: a release gives nothing away.

### 5.8 Operations

1. **What each one fetches** `[OWN]`, after the location:

   | Operation | Fetched, in this order | Needed right | Answer |
   |---|---|---|---|
   | `lookup` | the parent's status and whole contents; then the child's status | listing on the parent | the child's attributes and one reference; `NotFound` if the contents do not hold the name |
   | `get_attributes`, `get_information` | the status | the server gave it to this caller | the attributes |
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
   that names write gets `ReadOnly`, whatever else it names; any other that
   names read or execute gets `Access`, for a directory too. Both go out
   without a call. An empty mask asks whether the node exists: its status is
   fetched and the last check made. A program that asks before it acts may be
   refused although reading works.
5. **Kinds** `[OWN]`, each from this request's status:
   - `open` of a directory: `IsADirectory`. `open_directory` of a file, or
     `lookup` in one: `NotADirectory`.
   - What the server calls a link may be a symbolic link or a mount point
     (vl-fs-read.md, Q6). Every operation on a node that is one gives
     `NotSupported`, also if it was no link before. Its name still shows in
     listings.
   - An object whose kind is no longer that of the open handle: `Stale`.
   - A kind that the decoder does not know: `NotSupported`, the decoder's own
     verdict.
6. **Sizes** `[OWN]`:
   - **no length.** If the status does not settle the length and version (the
     decoder's `extent()` is `None`, as for a length of 2 GiB or more),
     attributes, `open`, `open_directory`, `read`, `read_directory` and
     `lookup`, of the parent or the child, give `Protocol`;
   - **a file over the bound,** with a length: `NotSupported` on `open` and
     `read`; its attributes are served;
   - **a directory over the bound:** `Protocol` on `open_directory`,
     `read_directory` and a `lookup` in it; its attributes are served.
7. **A change between the status and the data** `[OWN]` gives what today's
   fetch code gives. It cannot tell a changed length from a malformed reply,
   and this page does not pretend that it can:

   | What the data's reply shows | Answer |
   |---|---|
   | the same length and a new version; another kind | `Stale` |
   | a new length, for a directory or a file of one piece | `Protocol` |
   | a new length, for a file of several pieces, where the piece still fits its plan | `Stale` |
   | the last piece longer than planned | `Protocol` |
   | a reply over the transport's cap | `Protocol`, and the connection is retired |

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

   A page that failed, was refused by the codec or was not accepted changes
   nothing: the listing before it and its cookies go on `[ADR 0016, point 1:
   Firm]`.
7. **A cookie is good** if bit 63 is clear, its mark is the state's, and its
   position is between 1 and furthest. Any other but 0 is `Stale`, before any
   call. That is exactly the cookies whose entry was put into an accepted
   reply: under one mark the positions delivered are always 1 to furthest,
   since a start delivers 1 to n, and a page from a good p delivers p + 1 to p
   + n.
8. **A page stays with its snapshot** `[ADR 0016, point 1: Firm]`. The mark is
   compared before the first call, only an accepted start replaces it, and no
   other request runs in between. So the page is compared with the snapshot
   that issued its cookie.
9. **After a rewind** old cookies are `Stale`, also when nothing changed. POSIX
   leaves open what a `seekdir` to a position from before a `rewinddir` does
   `[E81 seekdir, rewinddir, DESCRIPTION: CONFIRMED]`. Two programs that share
   one open directory share its state: if one starts again, the other gets
   `ESTALE`.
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
   identities would be gone after about 2,000. A connection carries no answer:
   each reply belongs to its call and ticket, and the policy is asked at every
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
5. **Before a request's first call** the owner reads what waits in its sockets,
   until each would block or `IDLE_DATAGRAMS` = 1,024 are read `[OWN]`. Each is
   counted before it is judged `[ADR 0004 C16.1, C24.7: Firm]`. If more was
   waiting, the call goes out all the same. An old break that is read later
   raises the count then, and can only refuse: a status without a planning
   ticket is fetched once more, anything else is `Stale` (callbacks.md, 5.1.1,
   point 2).
6. **The record of a server's call numbers** is rx.md's and is not made longer
   here `[OWN]`. It lasts as long as our connection has a call that can sponsor
   (its 5.10, point 11), so not from one request to the next, and not past a
   retired connection. A packet that was repeated or came late can therefore
   look like a new call. That harms nothing: the suspect count is raised before
   the record is looked at (but for the exempt question of section 4), so the
   packet can cost a `Stale` and one more answer within rx.md's quotas, and
   never makes a refused reply good.

### 5.11 Where it may run

1. **ADR 0015's gates** `[ADR 0015, "Prerequisites": Working]`. Rows 1, 1a and
   2 are closed for any real server: the paragraph that eases them is for the
   evidence program "and for no other build". Rows 3, 4 and 7 stay closed too.
   Rows 5, 6a and 6b do not bind, since there is neither trust nor a keepalive.
   So the servers are models in the mount program's own process, over a
   transport that no other host reaches.
2. **The kernel** `[OWN]`. Until it is measured on a kernel what that kernel
   keeps of names, attributes, pages and mappings (Q2, Q3), the mount runs
   there only in isolated tests: on a machine with no ordinary user and no real
   data, with accounts and sessions that the test makes and ends itself. No
   other use is allowed, in a lab or elsewhere, and no instruction to a person
   stands in for this. By C15, point 5 (Firm), such a kernel "does not
   qualify".
3. **Sessions and accounts** `[ADR 0004 C18.7: Firm]`. The mount program does
   not notice that either ends. Under point 2 the test ends the mount first.
   Any wider use needs this solved (Q8).
4. **Where the code lives** `[OWN]`. The runner is in `ironafs-client`; the
   mount program is in the unpublished `ironafs-rx-lab`, on which no shipped
   crate may depend; `serve_direct` is compiled outside tests for that program
   alone. `ironafsd` uses none of it. Before it mounts, the mount program says
   that what it shows is not authenticated.
5. **User documentation** `[ADR 0016, point 2: Firm]` comes with the mount
   program. It says that access and change times are not known; that LOOKUP and
   GETATTR show the modification time in their place, while STATX leaves them
   out; that `ls -lu`, `ls -lc` and backups that look for a new change time are
   misled by this; that a directory that changes ends a listing with `ESTALE`;
   and what 5.3 says about waiting and interrupts.

### 5.12 What is refused

| Request | Answer | By |
|---|---|---|
| anything that would change the volume, an open for writing, creating or truncating included | `ReadOnly` | driver or core |
| locks, extended attributes, an opcode that the codec does not decode | as fuse-codec.md, 5.4 and 5.7, say for a read-only mount | driver |
| file system statistics | `NotSupported` | driver |
| a READDIR below 280 bytes | `EINVAL` | driver |
| a handle number that the driver does not know | `ESTALE`; a release of one: success | driver, as today |
| a uid that is not permitted | `Access` | core |
| an open by name, a named stream, share access, `read_link`, any operation that 5.8 does not list | `NotSupported` | core |

`[OWN]`: none of them looks like success of what was asked, or like "no such
file" `[ADR 0004 C46.4: Working]`.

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
| [vl-fs-read.md](vl-fs-read.md), 5.1.4, point 6 | leave to start a fetch at any piece. The rule is being changed there; 5.8, point 3, relies on it |
| `ironafs-proto` | the entry's decoder hands out both volume ids as soon as frame and name are accepted, apart from its verdict on the sites |
| `ironafs-client`, owner | location tickets (5.6); the bounds on both drains (5.2, 5.10); a last check for answers that rest on a status alone, without a grant; calls by `FileId` and by range; the location returned to the caller; connections kept between requests (5.10) |
| `ironafs-client`, runner | all of it: tables, operations, pages |
| `ironafs-vfs` | access and change times that can be absent; without that no attributes are served |
| `ironafs-fuse` | the absent times in its replies; `serve_direct` and its trait; the number of entries written; the refusal of a small READDIR; the node of the request header handed on |
| `ironafs-rx-lab` | the mount program: start, helper, unmount, model servers; the user documentation |

## 6. Arithmetic

| Id | Operation | Bound, and the result at overflow |
|---|---|---|
| A1 | arrival + 20 s | checked, on the boot clock; `TimedOut` |
| A2 | offset + length of a READ | checked in `u64`; the types bound both (vfs-contract.md, 5.2); the sum is cut to the file's length |
| A3 | the first and last piece of a range | division by 262,144 after A2; at most five pieces for 1 MiB |
| A4 | references of a node | checked; at the top `Busy`, before the write; below zero the entry goes and a fault is counted |
| A5 | the next `NodeId`, handle id and mark | checked; exhausted is `Busy`, never a second use |
| A6 | mark × 65,536 + position | cannot overflow for a mark below 2⁴⁷ and a position of at most 1,600; both are checked when made |
| A7 | p + n | at most the count, since n is at most the number of entries the page held; a larger n from the driver ends the mount |

`[OWN]` for every row (coding standards, rule 2).

## 7. Errors and failure

Each refusal leaves the tables as they were, except that a known difference
finishes its handle (5.6), and sends no data `[ADR 0004 C46.4: Working]`. The
tests come with the code: those of the runner in
`crates/ironafs-client/src/mount/tests.rs`, those marked D in the driver's own
tests, those marked K on a kernel with the mount program. Each must fail when
the fault beside it is planted `[OWN]`.

| Id | Order of events | Result | Test | Planted fault |
|---|---|---|---|---|
| F1 | the clock fails at the arrival; then FORGET and a release | `TimedOut`, no call; both still work | `no_arrival_no_call` | use the last good sample |
| F2 | after the drain began: the clock fails; the deadline passes | `TimedOut`, nothing recorded | `last_check_samples_again` | reuse the drain's sample |
| F3 | a server never answers | `TimedOut` after 20 s, the connection retired; the next request works | `silent_server` | keep the connection |
| F4 | the host sleeps during a call | the sleep counts: `TimedOut` | `sleep_counts` | use the awake clock |
| F5 | INTERRUPT for a request that was answered, then a new request | ignored; the new one is served | D `late_interrupt_ignored` | keep it and apply it to the next request |
| F6 | `ENOENT` for the reply to a `lookup`, with and without an older reference to that node, and to an open | the count is as before; no handle | `refused_reply_records_nothing` | record before the write |
| F7 | `ENOENT` for a page from the start; the codec refuses such a page; then an earlier cookie | the earlier listing goes on | `undelivered_start_keeps_listing` | replace the state when the page is made |
| F8 | the codec refuses a value and the error in its place is accepted | one error, nothing recorded | D `encoder_refusal_records_nothing` | take "a write succeeded" for "accepted" |
| F9 | a short write; an error that 5.2 does not name | nothing recorded, the mount ends | D `unclear_write_ends_mount` | go on as after `ENOENT` |
| F10 | a full node table: `lookup` of a new file, then of a known one; a full handle table: an open | `Busy`, success, `Busy` with no call; FORGET and releases work | `full_tables` | reserve after the write |
| F11 | FORGET to zero, then `lookup` of the same file | a new id; the old one is `Stale` | `node_id_never_reused` | hand out the freed id |
| F12 | FORGET to zero while a handle is open | reads and attributes through the handle work, with the old id | `handle_outlives_node` | look the node up at each read |
| F13 | FORGET of more than is held, for a node and for the root | the entry goes, the root stays, a fault for each | `over_forget_is_counted` | subtract with wrapping |
| F14 | a directory holds an entry with the root's `FileId`: `lookup`, FORGET of one, then use of the root | node 1, the count back at 0, no fault, the root works | `root_found_by_name` | start the root's count at 1 |
| F15 | a read, a page, attributes and a release whose header names another live node | `Stale`, no call; the handle stays | `handle_and_node_must_match` | drop the header's node in the driver |
| F16 | a release with a wrong random value (the core called directly) | success, a fault counted, the other handle lives | `release_checks_capability` | remove by handle id alone |
| F17 | another uid, and uid 0 | `Access`, nothing minted, no call | `other_uid_refused` | mint for every uid |
| F18 | an unknown critical extension; an unknown other one, on a success and on a failure (the core called directly) | `NotSupported`; its tag is named both times | `extensions_are_walked` | skip the walk; name tags on success only |
| F19 | a break between status and data | `Stale`, and no data call | `break_between_status_and_data` | send the data call without its planning ticket |
| F20 | a break waits in the socket at the last check | `Stale` | `break_before_last_check` | skip the drain |
| F21 | a break between the parent's contents and the child's status | `Stale`, no reference | `break_during_lookup` | compare the last ticket only |
| F22 | a break waited since before the request | counted before the first call leaves; the request succeeds at once | `idle_break_seen_first` | skip 5.10, point 5 |
| F23 | a flood that never empties the socket and never raises the count | `Stale` at the bound | `drain_is_bounded` | drain until the socket would block |
| F24 | the file changes, its break lost: between two requests, two READs among them | the later one shows the new version whole | `next_request_next_version` | plan from the last request's status |
| F25 | an absent name: with listing undecided; with a break before the last check; with neither | `Access`; `Stale`; `NotFound` | `absence_is_checked` | return `NotFound` from the fetched contents |
| F26 | a wrong kind, a link and a file over the bound, each with a break before the last check | `Stale` each | `refusals_are_checked` | return the refusal directly |
| F27 | listing denied, and undecided in the contents' status: for a `lookup`, a page and the empty last page; denied at an open | `Access`, no name shown | `names_need_grant` | let "undecided" pass |
| F28 | each row of 5.8, point 7 | the error of that row, no data | `change_between_status_and_data` | compare lengths only; keep the connection after a reply over the cap |
| F29 | READ at the end, and of length 0, when the server refuses the data | the call's error, not an empty answer | `empty_read_asks_server` | answer without a fetch |
| F30 | open of a file whose first piece the server refuses | the call's error, no handle | `open_proves_read` | open from the status |
| F31 | each mask, alone and combined, on a file and a directory whose mode bits allow everything | as 5.8, point 4 | `access_answers` | answer from the mode bits |
| F32 | a length of 2 GiB; a nonzero upper word; a file one byte over the bound; a directory over it | as 5.8, point 6 | `lengths_not_served` | use the low word as the length |
| F33 | a known node is now a link; a handle's object is now of another kind | `NotSupported`; `Stale` | `kinds_change` | trust the kind of the lookup or the open |
| F34 | each of the three location values differs, alone; seen by a read, a first page, the last page and attributes | `Stale`, that handle is finished; another handle, the node and a new open work | `location_difference_ends_handle` | leave one value out |
| F35 | the volume moves away and back; one handle was used in between | that one stays finished, the other works | `finished_stays_finished` | compare again and forget it |
| F36 | an id differs in an entry without a usable site; the server differs and has no address | `Stale`, finished | `known_difference_decides` | look at missing evidence first |
| F37 | each kind of missing evidence, for a read, a page, attributes and an open | the error of 5.6, point 6, no file server call; an open handle works later | `missing_evidence_ends_nothing` | take a missing value for equal |
| F38 | the volume moves between `lookup` and open, then the file is read | both work at the new server | `open_takes_its_own_copy` | take the copy from the start's entry |
| F39 | the name stands for another volume id, then for the old one again | `Stale` with no file server call; then it works | `other_volume_under_the_name` | call with the entry's id |
| F40 | the server's address changes, its identity does not | success on a new connection | `new_address_same_server` | compare the address too |
| F41 | the address call's ticket was planned from another request's entry (the last check called directly); the location call's deadline is in doubt | `Stale`; `TimedOut` | `location_tickets_are_checked` | check file server tickets only |
| F42 | the policy stops permitting the file server during a call; the location server before the last check | `Stale`, the connection ends, nothing more is sent, the mount ends | `policy_refusal_ends_mount` | ask the policy for the file server only; go on with the next request |
| F43 | the suspect count is used up | `Stale`, the mount ends | `veto_ends_mount` | start again at 0 |
| F44 | 5,000 requests; then the identities are used up (the bound set low) | two identities used; `Busy` and its counter | `connections_are_kept` | open for each request |
| F45 | a call ends in each way of 5.10, point 2, a crossed result among them | kept or retired as it says; the next request works | `connection_after_each_end` | retire after a crossed result; keep after a call that was not sent |
| F46 | a server's call comes again in a later request, and late after the connection was replaced | the count is raised each time; `Stale` or one more empty answer, never the crossed result | `server_repeat_only_refuses` | look at the call number before counting |
| F47 | more than `IDLE_DATAGRAMS` wait, a break behind them | the first call leaves; the break is counted when read and the crossed result is refused | `long_backlog_only_refuses` | count only what is read before the first call |
| F48 | between two pages the version changes; only the count differs; either before the empty last page | `Stale` each | `later_page_is_compared` | compare one of the two; end by the saved count |
| F49 | a cookie of another handle on the same directory; of an earlier start, with nothing changed; with bit 63 set; 1 to 65,535 | `Stale`, no call | `foreign_cookies` | use the position alone |
| F50 | the driver cuts a page of ten entries after four; cookies 4, 5 and 10 under the same mark | 4 goes on with the fifth entry; 5 and 10 are `Stale` | `only_delivered_cookies` | record the core's page length |
| F51 | `.` and `..` in the middle of the records, and gaps between them | the others have positions without a gap; the count includes the two | `positions_skip_dots` | number the two as well |
| F52 | a long page, a short one from an early cookie, then the long page's last cookie | the page after it | `furthest_never_falls` | store each page's last position |
| F53 | on the same handle a page from the start: after the directory changed; accepted but empty, then any cookie | the new contents; `Stale` | `start_begins_anew` | compare at a start too; keep the old furthest position |
| F54 | READDIR with a size of 279, and of 280 with a name of 255 bytes | `EINVAL` with no call; one entry | D `small_readdir` | raise the size for the core only |
| F55 | the page builder is given a name that the contract cannot carry (called directly, since the directory's decoder refuses such names) | `Protocol`, no page | `bad_name_fails_page` | skip the entry |
| F56 | no mark is left (the counter set high) | a start gets `Busy`; a listing under way goes on | `marks_run_out` | begin again at 1 |
| F57 | a record names another context, generation or binding (the tables called directly) | `Stale`; the root works | `records_are_compared` | ask only whether the entry is there |
| F58 | a handle that lists is asked to read, and the server would allow it | `Access`, no call | `kept_right_narrows` | ask the server only |
| F59 | the device ends; DESTROY; `ENODEV` from a write | the loop ends, the owner is closed, the tables go; DESTROY has its reply | D `loop_ends` | return without closing the owner |
| F60 | an unmount from outside while the loop waits in receive, and while a request runs | the process ends by itself, the mount is gone | K `outside_unmount` | receive again after the end |
| F61 | a device write that does not return (a device that blocks) | the helper ends the process within 30 s | `helper_ends_stuck_write` | arm it only until the encoding |
| F62 | the serving thread opens a path under its own mount | the same | K `helper_ends_self_open` | arm it only around the write |
| F63 | no request for 60 s, then one | it is served | `helper_sleeps_while_idle` | leave it armed in receive |
| F64 | the process is killed during a read | the read fails, the mount answers nothing more | K `killed_process` | hold the device open in a child process |

## 8. Security

1. **Someone on the path** can forge every answer: false names and bytes for
   the one permitted user, refused requests, finished handles. They reach no
   other user, no token and no cached state, because there is none `[ADR 0004
   C19.1: Firm]`.
2. **A host off the path** can raise the suspect count or fill the socket, and
   so stop the mount from serving. It fails closed. ADR 0015, row 3, keeps the
   port unreachable until that is bounded.
3. **A hostile file server** can send any length, version, name or directory,
   and can make each request last its full deadline. The decoders, 5.1 and 5.3
   bound it.
4. **Another local user** reaches the mount because of `allow_other`. The core
   refuses the uid, uid 0 too. That holds for requests that arrive: what a
   kernel answers by itself is not measured, hence 5.11, point 2.
5. **The kernel's requests** are untrusted: node ids, handle numbers, cookies,
   offsets and counts are looked up or checked, never used as an index.

## 9. How the invariants are kept

| Invariant | Kept by | Tests |
|---|---|---|
| C8.1 to C8.3, C40.2, L1.1 | 5.2, points 3 and 4 | F16, F17, F31 |
| C13.1 | 5.6, points 4 to 6; 5.7, point 4 | F12, F15, F34 to F38, F57 |
| C13.2 | 5.7, point 5 | F30, F58 |
| C13.4 | 5.2, point 3 | K `passed_descriptor_reads` |
| C16.1, C16.2 | 5.2, point 6; 5.10, point 5 | F19 to F23, F25, F26, F46, F47 |
| C16.3 | 5.2, points 6 to 9 | F2, F6 to F9, F20 |
| C18.1, C18.7 | 5.7, points 3 and 4; 5.11, point 3 | F57 |
| C19.1, C20.1 as ADR 0016, point 3, narrows it | 5.1, point 1; 5.7 | F24; `nothing_is_reused`: each answer comes from its own request's calls |
| C22.2, C22.6 | 5.7, point 5; 5.8, points 2 and 3 | F25, F27, F29, F30 |
| C22.7 as ADR 0016 has it | 5.9 | F7, F48 to F53, F56 |
| C24.3, C24.7 | 5.6, point 5; 5.1, point 6; 5.10, point 5 | F34, F46 |
| C46.4, L1.2 | 5.8, 5.12 | F28, F29, F32, F48, F55; `absent_times_stay_absent` |
| N28.4 | 5.8, point 4 | F31 |
| N41.4, N41.9 | 5.2, point 4 | F18 |
| L1.7 | 5.3 | F3, F23, F61 to F63 |
| L3.1 to L3.3 | 5.1, point 5; 5.8, point 8 | K `set_uid_root_gains_nothing` |
| L4.1, L4.3 | 5.1, point 5 | the codec's own tests of the INIT reply |
| ADR 0015, points 2 and 5 | 5.4, points 1 and 3; 5.10, point 1 | F42, F59 |

## 10. Tests

None exists yet: each name in sections 7 and 9 is one to write.

### 10.1 to 10.4 Vectors, round trips, rejects, fuzzing

Do not apply: this page defines no bytes. The cookie of 5.9 never leaves the
machine; `cookie_round_trip` covers its largest mark and position, and F49 what
is refused.

### 10.5 Acceptance cases

On a real kernel mount, under 5.11, with model servers in the mount program's
process:

| Case | Must be seen |
|---|---|
| `ls` of the root, of a directory that needs several pages, and of an empty one | every name once, in the directory's order when unsorted |
| `cat` of an empty file, of one byte, of exactly one piece, of several, of 4 MiB | the bytes, compared by digest |
| `cat` of a file one byte over 4 MiB | an error, no bytes |
| a missing name; `touch`, `rm`, `mv` and a write | "No such file or directory"; the read-only error, and no call that could change anything |
| `cat` of the same file before and after a change at the server | the old bytes, then the new |
| `set_uid_root_gains_nothing`: a file whose status says owner 0 and mode 4755 is started by the permitted user; the same with set-gid | the mode shown has no set-id bit, and a process so started has the user and group ids it had before |
| `passed_descriptor_reads`: the permitted user hands an open file to a process of another test account | that process reads through it, and is refused when it opens the file itself |
| two programs read while the server is silent, and one is interrupted | each ends within the time of 5.3, point 2 |
| unmount during a slow read | the read fails, the mount is gone, the process ends |

If the program of the set-uid case does not start at all, the case shows
nothing: the test then says so and fails. What the kernel asks for is recorded
in each case, for Q2.

## 11. Revisit if

- **C20:** "measurements of anonymous reads of public cells show the refetch
  cost matters to users, and a design is shown that keeps C19".
- **C39:** "M2 load tests show the fixed set starves a class of work, or
  lock-order checks find an RPC wait under a lock that cannot be
  restructured".
- **L5:** "the acceptance suite shows a relaxed setting keeps two-user
  isolation and callback freshness on every tier 1 kernel".
- The abort codes are established: 5.6, points 3 and 6, and 5.8, point 9.
- A second thread that serves, a second context or volume, or a cache is
  wanted. The argument of 5.2 then no longer holds, and C39, point 2, binds.
- ADR 0016 changes: 5.6, 5.7, 5.8, point 8, and 5.9 rest on it.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md), the lines of section 1, and C37 | all |
| D2 | DECISION | [ADR 0015](../adr/0015-callback-admission.md), points 1 to 6 and "Prerequisites" | 5.4, 5.10, 5.11 |
| D3 | DECISION | [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 to 3; point 3 in effect only with the owner's merge | 5.6 to 5.9, 5.11 |
| D4 | DECISION | [callbacks.md](callbacks.md), 5.1.1, and [rx.md](rx.md), 5.2, 5.7, point 14, and 5.10, point 11 | 5.2, 5.3, 5.10 |
| D5 | DECISION | [vl-fs-read.md](vl-fs-read.md), 5.1, 5.7, 5.9, 7 and Q1 | 5.6, 5.8 |
| D6 | DECISION | [volume-incarnation.md](volume-incarnation.md), 5.1.1 and 5.4 | 5.6 |
| D7 | DECISION | [directory-format.md](directory-format.md), 5.2 and 5.6 | 5.9 |
| D8 | DECISION | [fuse-codec.md](fuse-codec.md), 5.4 to 5.7 and 12.1 | 5.2, 5.3, 5.5, 5.9, 5.12 |
| D9 | DECISION | [vfs-contract.md](vfs-contract.md), 5.1 to 5.8 and 5.12 | all |
| E81 | SPECIFICATION | POSIX.1-2024, `seekdir` and `rewinddir`, DESCRIPTION | 5.9 |
| O1 | OWN | this project's owner, decoders, codec and driver, read on 2026-12-26 | 5.2, 5.5, 5.6, 5.8, 5.10, 5.14 |

### 12.1 Observed behaviour

None of its own. What one kernel did with these messages is in fuse-codec.md,
12.1.

## 13. Open questions

- **Q1. The device write.** Does `ENOENT` prove that the kernel took nothing of
  the reply? If it can have taken a reference or a handle, this mount does not
  know it: later uses are `Stale`, and a FORGET may take away an older
  reference too early, which again only refuses. Can a blocked write keep the
  process from ending, and does closing the device end every waiting request?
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
- **Q7. What nodes and handles may keep.** ADR 0016, point 3, is in effect only
  with the owner's merge of it. Until then no code for nodes or handles merges.
- **Q8. The end of a session or account.** How does the mount program learn of
  it (C18, point 7)? Blocks: any use beyond 5.11, point 2.

## 14. Review

Written by `claude-code:claude-opus-5-6`. No review of the present text yet.

**The text before it failed two readings** on 2026-12-26 (blockers, majors,
minors): `codex:gpt-6.2-sol` with 4/11/3 and `gemini:gemini-4-neon-high` with
0/9/4, both with security FAIL. That design had one thread that read the device
and one that answered, and gave references and handles back after a refused
write. Many findings were about events that fell between the two threads. The
page was therefore not repaired but designed anew around one thread, and
rewritten. The review record will be linked here.
