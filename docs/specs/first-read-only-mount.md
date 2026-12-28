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
| ADR 0015, "Prerequisites" | Lab mount evidence for rows 1, 1a and 2 on the exact revision and the owner's approval for each run | Working | 5.11 |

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
   and share access; a layer in a process of its own.

## 3. The design in short

1. **One thread serves the mount.** It receives a request, serves it to the
   end, writes the reply, and only then receives the next. A second thread can
   only end the process. A privileged parent mounts and unmounts, and serves
   nothing `[OWN]`. The lab mount has separate cutoff watchers (5.11).
2. **What a reply gives away is recorded after the kernel took it.** So nothing
   has to be taken back. If it is not certain that the kernel took a reply
   whole, the mount ends `[OWN]`.
3. **No answer serves twice** `[ADR 0004 C20.1: Working]`. A node keeps which
   object it is and who looked it up; a handle keeps the closed list of 5.7
   `[ADR 0016, point 3: Working]`.

## 4. Terms

- **Owner:** the object in `ironafs-client` that holds the sockets, the
  connections, the policy checks and the tickets. **Runner:** the part
  there that serves the contract's operations for this mount.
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
   no way to get one `[ADR 0004 C19.1: Firm]`. Policy, configuration and server
   list are fixed at the start.
2. **Sizes** `[OWN]`, the decoders' own bounds: files up to 2,147,221,504 bytes
   for range reads (5.8, point 3), and directories up to 51,200 bytes.
   A larger object is an error, never a shorter answer.
3. **Counts** `[OWN]`: 65,536 nodes; 1,024 handles; 4,096 connection identities
   in one run. When one is full the request gets `Busy`, and it is counted.
4. **What the kernel is told.** The mount options are those that
   `ironafs_os::mount_fuse` sets: `nosuid`, `nodev` and `allow_other`
   `[ADR 0004 L3.1: Firm]`. Entry and attribute lifetimes are zero in every
   reply; every open is direct I/O, without the keep-cache or cache-directory
   flag; `max_readahead` is 0; there is no writeback, no `default_permissions`
   and no POSIX ACL `[ADR 0004 L4.1, L4.3: Firm; L5.1 to L5.3: Working]`.
5. **Trust** `[ADR 0004 C24.7: Firm]`: callback trust stays at none, no
   keepalive is sent, and the promise fields of a status are dropped.
6. **IPv4 only** `[OWN]`, as the owner is today.

### 5.2 One request, from the device to the device

1. **Receive and decode.** The codec's checks come first (fuse-codec.md, 5.4).
   What the driver can answer without the core it answers now (5.12).
2. **Sample the clock.** The deadline is this sample plus 20 s on the boot
   clock (5.3), capped in the lab by 5.11. If the sample fails before cutoff,
   the answer is `TimedOut` and the next request takes its own sample. FORGET
   and the releases need none `[ADR 0004 C37.5: Working]`.
3. **Who asks.** For a caller operation the driver hands the uid of the request
   header to the core as an attestation, and decides nothing. The core mints a
   capability for the permitted uid; for any other, uid 0 too, it mints none
   and says `Access` `[ADR 0004 C8.1, C8.3, C40.2, L1.1: Firm]`. The core has
   one slot for a capability and empties it when the request ends or fails, at
   whatever point `[OWN]`. A handle operation is not asked for its uid: a
   descriptor given to another process goes on working
   `[ADR 0004 C13.4: Firm]`.
4. **Look up, before any call** `[OWN]`. The first that applies answers:
   1. a capability, of a caller or a handle, that the core has no record of,
      its binding and random value included: `Stale` `[ADR 0004 C8.2: Firm]`;
   2. an unknown critical extension: `NotSupported`. The completion names the
      unknown non-critical ones, whether the request succeeds or fails
      `[ADR 0004 N41.4, N41.9: Firm]`. FUSE sends no extensions; the core walks
      the empty list all the same;
   3. **a caller operation** on a node that is not in the table, or whose
      lookup record names another context, generation or binding: `Stale`. The
      root is always there and has no such record;
   4. **a handle operation** whose handle was opened under another context,
      generation or binding, or is finished, or belongs to another node than
      the request header names: `Stale`. That node need not be in the table any
      more;
   5. an operation that the handle's kept right does not cover: `Access` (5.7);
   6. a cookie that is not good: `Stale` (5.9);
   7. for an open, a full handle table: `Busy`.
5. **Fetch** `[OWN]`. Drain the sockets (5.10, point 5). Then ask for the
   location (5.6), the status and the data (5.8), each by a call made for this
   request.
6. **Prepare the reply** `[OWN]`. Build it. If it gives away a reference, a
   handle or a listing's place, set aside all that recording it needs: the
   room, the count's next value, the id, the random value of the capability.
   What cannot be had is `Busy`. Recording can then not fail. Then encode it,
   and hold it unfinished. If the codec refuses a value, what was set aside is
   dropped and an error takes the reply's place.
7. **The last check** `[ADR 0004 C16.2, C16.3, C22.6: Firm]`. **Every
   completion** of a request that was given a deadline, `Busy` and the other
   errors too, needs point 7.2. **Every answer that says something about an
   object or a name** needs all five, also "no such name", a wrong kind, a
   link, an unknown kind, a file that is too large and a right that is missing.
   (`Stale`, `TimedOut`, `Offline`, `Busy` and `Protocol` say no such thing.)
   The driver says whether it holds the core's answer or an error in its
   place. An error in its place needs only point 7.2.

   An object answer from the read path without a held check fails with
   `Protocol`. Refusals decided by admission before that path use point 7.2.
   1. **Drain** the sockets (5.10, point 5), sending nothing and starting no
      call.
   2. **Claim the deadline** with a fresh sample. A failed sample, a doubt
      count above the deadline's, or a deadline reached: `TimedOut`.
   3. **Compare every ticket,** those of the location calls too (5.6): the same
      owner, connection and permit; for a file server's also the same suspect
      count and admission period.
   4. **Ask the policy again** for both servers.
   5. **Require the right** that 5.8 names, from this request's own replies.

   If one fails, its error takes the place of the held reply, for the same
   request, and what was set aside is dropped. One reply is finished, once,
   subject to the lab process cutoff (5.11).
8. **Write,** once and at once `[OWN]`. Only "the whole length" means that the
   reply was **accepted**. Every other result (`ENOENT`, `ENODEV`, a shorter
   length, any other error) leaves open what the kernel took: nothing is
   recorded, and the mount ends. This holds for every write, also of an error,
   of the driver's own answers, and for INIT and DESTROY. If a kernel refuses
   the reply to a program that was killed meanwhile, that ends the mount too.
   This price is paid until Q1 is measured.
9. **Record** `[OWN]`. Only now the tables change: one more reference, the new
   handle, or the listing's state (5.9). A reserved id that was not used is
   never given out again.

**Why points 7 and 8 are the one step that C16, point 3, asks for**
`[ADR 0004 C16.3: Firm]`. Submission starts with the sample of point 7.2, which
is the claim of vfs-contract.md, 5.8, point 4. After it come only comparisons
and one write. All that can take authority away is recorded by this thread
alone: a break, a reset, a lost count, the end of a period or a permit by the
owner, when it reads a packet or is asked; a FORGET or a RELEASE by the runner,
when it receives one. From the sample to the return of the write the thread
reads no packet and no request. **What remains:**
- **the thread may be suspended** there, or the host may sleep. A reply that
  was in time is then written late, by up to 30 s of running time (5.3). No
  authority here has a lifetime of its own;
- **a break may arrive and lie unread.** It is recorded before the next
  request's first call. C16 speaks of what is recorded.

### 5.3 Waiting

1. **The deadline is 20 s** for each request, from the moment it was received
   `[OWN]`, capped in the lab by 5.11. The contract's default is 60 s (its
   5.8, point 3); here others wait behind a request, so the value is low.
2. **The worst wait of a program** `[OWN]`. The deadline does not count the
   time a request lies in the kernel. With n requests before it, a request may
   take up to (n + 1) × 20 s and the work between calls; at (n + 1) × 30 s of
   running time the helper has ended the process.
3. **INTERRUPT is not seen while a request runs** `[OWN]`. It is read
   afterwards and ignored (fuse-codec.md, 5.6, point 2).
4. **The helper** `[ADR 0004 L1.7: Firm; the bounds are OWN]` is the only other
   thread in model mode. It ends the process if it stays armed for 30 s, one
   deadline plus time for the work and the write. If it cannot be started,
   nothing is served. It is armed:
   - once from its start until INIT has settled the protocol or failed;
   - from the return of each later receive until the next receive begins, so
     also for a request without a reply (FORGET, BATCH_FORGET, INTERRUPT);
   - anew, for a fresh 30 s, from the end of the loop until the process ends.

   The mount program does this in its own `Device`, around `receive`;
   `serve_direct` tells it when the protocol is settled.
5. **The helper's clock** `[OWN]` stops while the host sleeps. The helper
   does not read `Clock`: it waits on a
   channel with the standard library's timed wait, which has no failed reading
   to report. If the channel is lost, the process ends. The lab watchers are
   independent (5.11).
6. **What the decisions say to this.** L1, point 7, is kept: once received, a
   request waits for nothing that the deadline or the helper does not end,
   unless a kernel keeps a process from ending (Q1). C39, point 2 (Working), is
   **not** followed: here a slow server holds up interrupts, forgets and
   releases. The line is about the threads of `ironafsd`; the exception is for
   the mount program alone, which is never shipped `[OWN]`.

### 5.4 The two processes, and how they end

1. **The parent** is the mount step `[ADR 0004 O24.1: Firm; L7.1: Working]`. It
   is privileged, reads no request and no server's reply, and does only this
   `[OWN]`:
   - it checks that its mount namespace is not the outer one, which the fixture
     names, and that every mount in it is private; otherwise it refuses;
   - it opens the device, mounts, and starts the child under an unprivileged
     uid and gid. It passes the device on standard input; in lab mode it
     also follows 5.11. Then it drops its own copy of the descriptor;
   - it waits for the child. When that has ended, or could not be started, it
     detaches the mount: `umount`, and after a failure or 10 s `umount -l`,
     with the same bound. It reports success only if the mount is gone.
2. **The child** serves `[OWN]`. First it looks at its own ids, groups and
   capabilities, and ends if any privilege is left. In the lab it validates the
   handoff and starts its watchers before serving (5.11). It makes the start's
   calls (5.6, point 1), with one deadline of 20 s for all, capped in the lab
   by 5.11, and only then receives from the device. If the start fails, it
   ends. The helper and, in model mode, the model servers are in this process.
3. **The fixture** of a test bounds the whole case from outside `[OWN]`. A
   child that was not reaped, or a mount that was not detached, is a failed
   test. That everything ends is claimed only for a kernel where the tests
   showed it.
4. **What ends the loop.** If a reply is still owed, it is written first,
   subject to the lab process cutoff (5.11):
   - receive returns the end of the device, or any error but `EINTR`;
   - DESTROY, or an INIT that is refused. The reply that only names our major
     version refuses nothing: another INIT follows;
   - a write that was not accepted;
   - the owner's refusal because the policy no longer permits a connection, a
     count or period is used up, or a closing failed: `Stale`. The owner sends
     nothing more there, and as nothing is reloaded no later request could do
     better `[ADR 0015, point 2: Firm]`;
   - a driver that reports more entries than the page had (A7).
5. **After the loop** `[OWN]` the serving thread closes the owner and finishes
   that closing, so that no connection is left permitted
   `[ADR 0015, points 2 and 5: Firm]`. Then the process ends, which closes the
   device. The lab process cutoff takes precedence (5.11).

### 5.5 What the driver must offer

1. **A second entry point** `[OWN]`, here `serve_direct`, runs the loop of 5.2
   on the caller's thread. Today's `serve` runs two threads around a `Core`
   that answers later (INSPECTED, 2026-12-26). `serve_direct` reuses the
   codec's session, the refusals, the conversions, the encoding and the error
   numbers. Unlike `serve` it ends after `ENOENT`, and accepts every request id
   that the codec accepts.
2. **A small trait of its own** `[OWN]`, since `Attachment` and `Core` cannot
   say "the kernel took this reply, with this many entries". The payload types
   stay the contract's:

   ```rust
   pub trait DirectCore {
       fn root(&self) -> NodeId;
       fn arrive(&mut self, id: RequestId) -> Result<Ingress, VfsError>;
       fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError>;
       /// 5.2, points 4 to 6, up to the encoding.
       fn answer(&mut self, envelope: Envelope, request: Direct<'_>) -> Completion;
       /// 5.2, point 7: once for every request that `arrive` took, when its
       /// reply is encoded. `Held` is `Answer`, the one of `answer`, or
       /// `Error`, one in its place. A failure here replaces what is held.
       fn check(&mut self, held: Held) -> Result<(), VfsError>;
       /// Once after each `answer`: what became of it.
       fn settle(&mut self, reply: Settled);
       fn forget(&mut self, node: NodeId, count: u64);
       fn release(&mut self, kind: HandleKind, node: NodeId, handle: &HandleCap)
           -> Result<(), VfsError>;
       /// Last for every request, also a failed one or one without a reply.
       /// Empties the caller's slot. `true` ends the loop.
       fn end(&mut self) -> bool;
   }
   ```

   `Direct` has one variant for each operation of 5.8. Those on a handle
   carry the capability and the node of the request header. `Settled` is
   "accepted, with n entries" (n counts for a page only, and is the number
   of records encoded) or "not
   accepted". What the driver answers without `answer` is not settled.
   The lab cutoff is outside this entry point and trait (5.11).
3. **The driver's own handle map** (handle number to kind and capability)
   follows 5.2: room before the write, the entry after it, and out again only
   when `release` said yes. A release of the other kind gets `ESTALE`, and
   neither map nor core changes `[OWN]`.
4. **READDIR with a size below 280 bytes,** the largest single record, gets
   `EINVAL` before the core is asked `[OWN]`. So a reply is empty only at the
   end of a listing.

### 5.6 Where the volume is

1. **The start** `[OWN]`. The child asks for the volume's location and fetches
   the status of its root directory (vnode 1, uniquifier 1), which must be a
   directory. Only the root's `FileId` stays; its volume id is the entry's
   read/write id.
2. **Every request asks again** `[OWN]`, by the volume's name. The new entry
   alone chooses the server. If its read/write id is known (point 4) and is not
   the volume of the node or handle at hand, the name now stands for another
   volume: `Stale`, and no file server is called. A node is not changed by
   this; for a handle point 5 holds.
3. **How C33, point 7, is read here** `[ADR 0004 C33.7: Working]`. The lifetime
   of a location is zero, so "moved" and "offline" never meet an old entry.
   **Nothing is tried again after a server's refusal,** also with time left:
   no abort code has an established meaning yet (vl-fs-read.md, Q1, row 9), and
   each new try would hold up all other programs.
4. **An open notes three values** `[ADR 0004 C13.1: Firm; ADR 0016, point 1:
   Firm]` from the entry of its own request, and fails without all three. A
   value can be known only from a reply that the decoder accepted as a whole.
   It refuses one with a bad frame or name, a read/write id of 2³¹ or more, or
   a malformed identity in any row in use, whatever the site flags say. Of an
   accepted reply `[OWN]`:

   | Value | Known if | A difference means |
   |---|---|---|
   | the read/write volume id | not 0 | the name stands for another volume |
   | the read-only volume id, which does not say that such a version exists | not 0, and below 2³¹ | the volume was made anew |
   | the server's identity, from the row with flag 0x14 | the entry has one of the layouts that vl-fs-read.md, 5.4, point 11, qualifies for the read/write version | the volume moved, or was restored elsewhere |
5. **Every later operation of the handle compares them** `[ADR 0016, point 1:
   Firm]` with its own entry: each read, each page, the empty last one too, and
   attributes through the handle. All known values are compared before any
   error about the site or the address is given. **One difference decides:**
   the answer is `Stale` and the handle is finished at once, for good, with all
   its cookies. This does not wait for the write, since it only takes away.
   Other handles and the node are not touched `[ADR 0004 C24.3: Firm]`, and the
   file can be opened anew. Another address of the same server is no
   difference.
6. **Missing evidence** `[ADR 0016, point 1: Firm]` is neither a match nor a
   difference: a lookup that failed or was refused, a value that is not known,
   no usable site or address. It fails the operation and finishes nothing. The
   error is `Offline`, or what vl-fs-read.md gives for a failed call. Once rows
   R17 and R18 of its 5.9 are established, both are `Offline` here, never
   `NotFound`: a missing volume is not a missing file `[OWN]`.
7. **Location tickets** `[OWN]`. The entry call and the address call each need
   one, taken at hand-off: owner, connection, call, permit, deadline and its
   doubt. They carry no suspect count or period, since a file server's break
   says nothing about them. The address call names the entry call as the one it
   was planned from, and its reply must repeat the server identity that it
   asked for. The last check also requires that
   - the entry's volume is that of the `FileId` used in every file server call;
   - every file server call went to the address that this request obtained.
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
   compared at each use. The root has none, because nobody looked it up.
4. **What a handle holds** `[ADR 0004 C13.1: Firm; ADR 0016, point 3:
   Working]`, and nothing else: context, generation and binding; its `FileId`,
   `NodeId` and kind; the open mode; the kept right; the location copy, and
   whether it is finished; for a directory the state of 5.9. It works on after
   its node was forgotten, and still names that id.
5. **The kept right** `[ADR 0004 C13.2, C22.2: Firm]` is "list" or "read".
   - **For a directory,** the open's own status must grant listing.
   - **For a file,** a status does not decide reading (vl-fs-read.md, 5.7). The
     open fetches the first piece and drops the bytes. If the server gives it,
     this caller could read this file at that moment.

   The kept right only narrows: reading and listing need it and the server's
   grant for this very request. A right that was lost is refused at the next
   use; the handle stays, and works again if the right returns. **Attributes**
   do not depend on it: any open gives the right to ask for them, and each time
   the server must give this caller the status anew.
6. **A release** `[OWN]` names a kind (file or directory), a node and a
   capability, and all three are checked before anything is removed
   (vfs-contract.md, 5.6, point 2). Another kind or another node than the
   handle's: `Stale`. A capability with no record, or with another random
   value: a fault is counted, and the answer is success, since the layer holds
   nothing. Otherwise the handle ends, a finished one too, before the reply is
   written: a release gives nothing away.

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
   | `read_link` | the status, then the whole target | lookup (`l`), decided by this caller's fresh fetch (vl-fs-read.md, 5.7) | the exact target octets |
   | `read_directory` | the status, then the whole contents | listing | one page (5.9) |

2. **Listing is granted or it is not** `[ADR 0004 C22.6: Firm]`. A status that
   denies it ends the request with `Access`, and no data call is sent. One that
   leaves it undecided lets the call go out (vl-fs-read.md, 5.7, point 7). What
   counts is the status that came with the contents: only if that one grants
   listing is a name looked for, a child asked for or an entry shown.
3. **Reading** `[ADR 0004 C46.4: Working]`. The pieces are 262,144 bytes at
   multiples of that, and a fetch may start at any of them within the lab
   profile. Files up to 2,147,221,504 octets fit that profile. Each fetch
   offset and its sum with the requested length are below 2³¹. The offsets
   observed through 4,456,448 may be used on the lab's real
   servers (10.5). Higher offsets stay with the models until an approved
   run reads the largest offset in the profile. All of one READ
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
   - Wire `file_type` 3 with any execute bit in `mode` is a symbolic link
     from status alone. Without execute bits, well-formed mount-point text
     identifies a mount point. Other text identifies neither kind. Both
     no-execute cases give `NotSupported` on this mount, without fetching or
     showing the text. The name still shows in listings. `[OWN]`, with
     `[B8, 12.1: OBSERVED]` from one standard client version. Only modes
     `0644` and `0755` occurred. The client's behaviour for modes with only
     one or two execute bits, no execute bits with other text, or execute
     bits with mount-point text is MISSING.
   - `open` or `open_directory` of a symbolic link, `lookup` with a symbolic
     link as the parent, and `read_link` of a file or directory give
     `NotSupported` from status alone.
   - Mount-point text is `#` or `%`, an optional cell followed by `:`, a
     volume name, and a final `.` (vl-fs-read.md, L11). The cell follows
     config-syntax.md, 5.7. The volume name has 1 to 64 bytes (vl-fs-read.md,
     5.5, point 2 and Q1, row 3). This recognizer refuses bytes outside
     visible ASCII, `/`, and any extra `:` where the mount syntax is open
     `[OWN]`. Crossing a mount point waits for #594.
   - `read_link` fetches anew on every request. Its reply must identify the
     planned object, with the same length and data version, and still say
     symbolic link by the rule above. A changed kind is `Stale`. The whole
     target must be 1 to 4,095 bytes without NUL (vfs-contract.md, 5.2 and
     fuse-codec.md, 5.5). A target outside these bounds gives `Protocol`.
     Linux follows the octets with its own hop limit.
   - A known kind that differs from the open handle's kind: `Stale`, also if
     it is a link now.
   - A well-framed status with a qualified extent and an unknown kind gives
     `NotSupported`. The connection stays open and the status ticket joins the
     last check. For a child's status, that check also requires the parent's
     lookup grant.
6. **Sizes** `[OWN]`:
   - **no length** (the decoder's `extent()` is `None`, as for 2 GiB or more):
     `Protocol` for every operation that needs this status, a `lookup` with
     such a parent or child too;
   - **over the bound,** with a length: attributes are served. For operations
     that check the data bound, a file gives `NotSupported` and a directory
     `Protocol`, a `lookup` in it too.
   - **symbolic links:** `lookup` of the link as a child and `get_attributes`
     report its qualified length, including zero or a length over 4,095.
     Empty-mask `access` and `read_link` require 1 to 4,095 bytes in the
     status. An out-of-bounds length gives `Protocol` before any data fetch.
7. **A change between the status and the data** `[OWN]` gives what the fetch
   code gives, which cannot tell a changed length from a malformed reply. The
   first check that fails decides; no bytes and no names go out:

   | What the data's reply shows, in this order | Answer | Connection (5.10) |
   |---|---|---|
   | invalid framing, more bytes than the transport's cap or than planned, an unqualified extent, or a count that the reply's own extent and range do not give | `Protocol` | retired |
   | another kind, including an unknown kind or a link whose execute bits were cleared | `Stale` | retired |
   | another length, for a directory, link or file of one piece; a length over 2,147,221,504 for any file; a NUL in a link target | `Protocol` | retired |
   | another length, for a file of several pieces; another version, for any object | `Stale` | kept |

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
   server abort is `Protocol` today, so a file that may not be read shows as an
   input/output error, until the codes are established `[OWN]`. From then a
   refusal that says something about an object passes the last check like any
   other answer.

### 5.9 Listing a directory

ADR 0016, point 1 (Firm), sets the rule and names its cost. The mechanism is
this page's `[OWN]` where no other tag stands.

1. **Positions.** Each page fetches and decodes the whole directory. The
   entries other than `.` and `..` are numbered from 1, without a gap, in the
   directory's order (directory-format.md, 5.6, point 2). The core hands out
   neither `.` nor `..` (fuse-codec.md, 12.1, FM7). The **count** that is
   compared is that of the whole enumeration, those two included. The version
   is that of the status that came with the contents.
2. **The state** of a directory handle: a mark, the version, the count, and the
   **furthest** position. It is empty after the open.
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
6. **What is recorded** when a page with n entries was accepted; the driver may
   have cut it at the first that did not fit.
   - After a start: the new mark, this fetch's version and count, and furthest
     = n. An accepted empty reply gives furthest 0, and so no good cookie.
   - After a page from position p: furthest = p + n if that is higher. Nothing
     else changes.

   A page that was not accepted changes nothing, also if it was one from the
   start: the listing before it and its cookies go on `[ADR 0016, point 1:
   Firm]`. The one exception is a known location difference (5.6, point 5).
7. **A cookie is good** if bit 63 is clear, its mark is the state's, and its
   position is between 1 and furthest. Any other but 0 is `Stale`, before any
   call. That is exactly the cookies whose entry was put into an accepted
   reply: a start delivers 1 to n, and a page from a good p delivers p + 1 to
   p + n. Only an accepted start replaces the mark, and no request runs in
   between, so a page is always compared with the snapshot that issued its
   cookie `[ADR 0016, point 1: Firm]`.
8. **After a rewind** old cookies are `Stale`, also when nothing changed. POSIX
   leaves open what a `seekdir` to a position from before a `rewinddir` does
   `[E81 seekdir, rewinddir, DESCRIPTION: CONFIRMED]`. If two programs share an
   open directory and one starts again, the other gets `ESTALE`.
9. **An entry** has its name, its cookie, the object's vnode number as display
   number, and no kind, since the contents do not say it. That number need not
   be the inode number of a later `lookup`. A name that the contract cannot
   carry fails the page with `Protocol` `[ADR 0004 C46.4: Working]`.
10. **The end** `[ADR 0016, point 1: Firm]`. A page after the last entry is
    fetched, compared and granted like any other, and is then empty. The saved
    count alone never ends a listing.

### 5.10 Connections and a server's own calls

1. **Two connections are kept** between requests `[OWN]`, one to the location
   service, one to the file server: with new ones for each request the 4,096
   identities would soon be gone. A used identity stays reserved until the
   mount ends (rx.md, 5.6, point 2); a long-lived mount would need their
   release first. The policy is asked at every opening, before every call and
   at the last check. A request that needs a new connection when none is left
   gets `Busy`, with a counter of its own.
2. **When one is retired** `[OWN]`: after a reply that did not decode or did
   not fit its request; after a call that was handed off and got neither a
   reply nor an abort; when its permit or the policy ends it; and, for the file
   server, when a request's entry names another server or address. It is kept
   after a reply that decoded, whatever was refused then (an entry without a
   usable site, a changed version, a break in between), and after every abort,
   whatever its code: that ends its call and nothing else (ADR 0006, decision
   1, point 5: Firm). What came from the server decides, not the error that
   the request ends with: an abort that is in before the deadline keeps the
   connection, also if the call is settled after it with `TimedOut`. If a
   server has given the connection up, requests go on failing until one gets no
   answer.
3. **Between requests nothing answers a server** `[OWN]`. Its calls are
   answered only while a call of ours can sponsor them (rx.md, 5.10, point 11).
   No reader here is harmed, as nothing is kept; another client's write may
   wait for us (ADR 0015, row 7).
4. **A server's call that comes again** in a later request can look like a new
   one, since rx.md's record of call numbers ends with the sponsoring. That can
   only refuse: the suspect count is raised before the record is looked at
   `[OWN]`.
5. **The drain,** before a request's first call and at its last check `[OWN]`.
   Subject to the lab cutoff (5.11), the owner reads its sockets until each
   would block, and counts each datagram
   before it is judged `[ADR 0004 C16.1, C24.7: Firm]`. After each batch of at
   most 64 receives it looks, in this order, at the clock and the deadline
   (`TimedOut`), at the tickets taken so far (`Stale`), and at the number of
   receives, those that gave an error included: 1,024 without an end are
   `Stale`. It does not look whether more waits; the next request reads on. A
   break counted in the first drain does no harm: no ticket exists yet.
6. **Where packets may go** `[OWN]`. In model mode the owner refuses any
   destination other than the two model endpoints before hand-off, whatever
   a location reply says. The model transport refuses it again as a last
   guard. In the lab the checks are those of 5.11. A refusal ends an unsent
   call as `NotSent` and a call that may have sent as `NoReply`.
7. **What arrived in the idle interval** `[OWN]`. In the lab mount, count and
   discard queued calls from the server before the next request can start a
   call of its own. Apply the before-drop fence even to these packets. No
   input left from the idle interval can answer a new call, draw a reply
   under its sponsorship or validate a result. If the owner cannot establish
   that the idle input is out of the way, the request fails closed. The bound
   in point 5 still holds.

### 5.11 Where it may run

1. **ADR 0015's gates** `[ADR 0015, "Prerequisites": Working]`. The lab mount
   meets rows 1, 1a and 2 under its own paragraph, with reviewed evidence
   on the exact revision and the owner's approval for each run (point 7,
   Q6). Rows 3 to 7 hold as written. Model servers run in the child over a
   transport that no other host reaches.
2. **Isolated tests only** `[OWN]`: on a machine with no ordinary user and no
   real data, with accounts and sessions that the fixture makes, and ends only
   after the mount is gone `[ADR 0004 C18.7: Firm]`. No measurement (Q1 to Q3)
   and no instruction to a person lifts this; only another change with its own
   review can. By C15, point 5 (Firm), a kernel whose mappings are not settled
   "does not qualify".
3. **Where the code lives** `[OWN]`. The runner is in `ironafs-client`; the
   mount program is in the unpublished `ironafs-rx-lab`, on which no shipped
   crate may depend; `serve_direct` is compiled outside tests for that program
   alone. `ironafsd` uses none of it. Before it mounts, the mount program says
   that what it shows is not authenticated.
4. **User documentation** `[ADR 0016, point 2: Firm]` comes with the mount
   program. It says that access and change times are not known; that every reply
   has the modification time in their place; that STATX also marks them as
   absent, but a program may print the value all the same (fuse-codec.md, 12.1,
   FM21); that `ls -lu`, `ls -lc` and backups that look for a new change time
   are misled by this; that a directory that changes ends a listing with
   `ESTALE`; and what 5.3 says about waiting and interrupts.
5. **The lab cutoff** `[OWN]`.
   - **Two absolute boot times.** Before mounting or sending, the parent takes
     a valid boot sample for the start and sets the **end**, at most 120 s
     after the start, and the **sending mark**, at least 30 s before the end,
     so at most 90 s after the start. The 30 s include up to 20 s for detach
     (5.4) and a margin. The parent passes the start and both absolute times to
     the child as arguments on the same boot clock. The child refuses to start
     unless its clock can prove `start ≤ now < mark < end` and both bounds
     hold: at most 120 s from the start to the end, and at least 30 s from the
     mark to the end. Kernel tests on models give the same check smaller bounds
     of their own, and detach times that fit them; the lab mode has no way to
     change the bounds. Each deadline and wait in the child, including startup,
     requests, drains and calls, ends at the earlier of its own bound and the
     mark.
   - **End the child.** A watcher separate from the awake-clock helper is never
     disarmed. It samples the boot clock with its own clock history and no
     shared lock. Sleep for at most 10 ms awake or the time left to the mark,
     whichever is shorter. The short step limits the wait on waking when sleep
     crossed the mark. As soon as it observes the mark or failed, regressed or
     doubtful time, it ends the process, with no lock, logging or wait in the
     cutoff path. This covers an idle child, device I/O, a call or a drain,
     unless a kernel keeps the process from ending (Q1). Such a process sends
     nothing more. Process exit closes the sockets and the device, stops all
     further sends and writes, and the kernel fails pending requests. A reply
     still owed at the cutoff is left unwritten. Until then, ordinary request
     timeouts still give `TimedOut` and the driver follows 5.2, 5.4 and 5.5.
     The parent observes the child's exit and detaches as in 5.4 even if the
     child was killed. Until the end, each wait of the detach is also capped at
     the end, on the boot clock. If detach is not proved before the end, as
     after a sleep of the machine, the run has failed, and the parent finishes
     the detach with the bounds of 5.4 alone. After the end nothing else of the
     run goes on, and this detach sends nothing. If either watcher cannot be
     started, the child serves nothing.
   - **Loss of the parent.** Use a pipe (`std::io::pipe`) with the write end
     held only by the parent and closed on exec. The device stays the child's
     standard input, as in the model mode, and the read end of the pipe is its
     standard output, so that a stray write there goes nowhere. Diagnostics go
     to standard error. A separate watcher waits for EOF and ends the child by
     the same cutoff, even during device I/O. An unexpected byte or a read
     failure other than interruption fails closed. After parent death, allow up
     to 100 ms of awake time for child termination on the qualified test
     kernel. A send may start before the child observes EOF. The mount goes
     when its private namespace goes. Both watchers end the process with the
     standard library's `abort`: it runs no cleanup, takes no lock of the
     program and is safe Rust. The child calls `ironafs_os::disable_dumps`
     first in its start and serves nothing if that fails, so that no core dump
     is written or holds up the end. The serving thread calls the same cutoff
     directly when a check asks for it; it does not return to the driver first,
     and writes no owed reply. The tests of the cutoff and of the parent's
     death run a child program of their own, not the test harness, whose use of
     standard output would hide a mistake.
   - **A run that was cut off has failed.** The end by `abort` carries no
     reason, so the parent reports "cut off" and a failure for every one: the
     mark, the clock, a late sample, the pipe or a fault. Only a run whose
     child ended with success before the mark, and whose detach was proved
     before the end, can be good. Every other run has failed, cut off or not.
     That the parent found the mount gone (5.4) says nothing about the run.
     Whether a packet left late or went elsewhere is judged by a recording made
     outside the test machine, with the time of each packet, and not by what
     the ended process knew.
   - **Each send.** Before every attempt the owner checks server kind, address,
     port and the mark. The socket layer then checks address and port against
     the two named endpoints and checks the mark again. Only the owner checks
     kind. A location reply cannot change either endpoint. This covers the
     first send, every retry, the same-hold repeat, a repeat after an
     interrupted system call, every outgoing ACK and an answer to a server.
     The outgoing ACK count and byte bounds are in [rx.md](rx.md),
     section 6, points 10 and 11. For an incoming answer, the owner checks
     before preparing it and again before attempting the send.
   - **Refusals.** At either layer a destination or clock refusal is `refused,
     not handed over`, distinct from `WouldBlock` and an OS send error. On
     refusal, end as `NotSent` if there has been no possible hand-off, or as
     `NoReply` if the call was handed over or may have been. There is no
     repeat, including a crossed-read retry. Discard a refused outgoing ACK. A
     refused server answer commits no identity, watermark, serial cursor or
     quota. A refusal for the mark, including doubt about time, fixes a live
     call's cause at `Deadline` and starts process cutoff. An invalid clock
     does the same. These verdicts govern owner accounting, without delaying
     exit to deliver them. `WouldBlock` leaves the first DATA queued for a
     fresh attempt and other sends follow rx.md, 5.12, point 4. An OS send
     error may already have handed over the packet. Apply rx.md's error rules,
     including the one permitted repeat for outgoing sends, under the checks
     above.
   - **After each socket attempt**, including an error or interruption, read
     the boot clock again and compare with the end before continuing. A sample
     at the mark or later, or a clock that fails or is in doubt, starts the
     cutoff at once, and the child reports nothing. The owner and the socket
     layer still tell a sample at or beyond the end from one between the mark
     and the end, so that a test without a process can see the difference. No
     attempt starts unless its clock check proves that the sending mark has not
     come. The process or machine can be held between the check and the system
     call, and the system can hold a packet after hand-off. For each run, the
     lab must enforce the end by cutting the network outside the test machine
     on its own clock. Arm the cut before the start. Its clock and the boot
     clock count from different points: measure how they relate, and set the
     cut on its own clock to a time after the mark and before the end. The time
     left before the end is more than all errors together: of that measurement,
     of the drift between the clocks during the run, and of the boot clock's
     step after a sleep. It stays until the test machine is off or reset, so
     that no held packet leaves later. Both clocks' readings are part of the
     run's record.
6. **Lab limits** `[ADR 0015, "Prerequisites": Working]`. Keep the isolation
   of point 2. Run in the lab, cut off from all other hosts. Serve one
   anonymous context and one volume, with synthetic data. Between requests
   keep the connections and the node and handle tables. Keep no answer,
   grant or trust. Use a host UUID for this run and throw it away after it.
   No login, write or shipped build uses this path.
7. **What to show** `[OWN]`. Show again on the running revision any evidence
   taken from the evidence program. Cover each input, event, failure and
   server kind the mount can meet, including its start, last check before a
   reply, idle interval, silent fileserver and every way it ends. Section 7
   gives the lab cases and planted faults. Use local sockets and observe the
   peer as well as each socket attempt. On a kernel mount observe child exit,
   failed pending requests and detach, including after killing either
   process. For parent death, timestamp parent and child exits on the same
   awake clock in a supervisor outside both processes, and record the last
   packet at the peer and the silence after exit. Check the 100 ms bound from
   parent exit to child exit and verify namespace teardown. Show the external
   cut separately, including while the test machine is suspended.

### 5.12 What is refused

`mount_fuse` does not mark the kernel mount read-only, so requests to change
something do arrive.

| Request | Answer | By |
|---|---|---|
| an opcode that the codec does not decode, by the opcode alone, its body unread | that of the table in fuse-codec.md, 5.4, point 12 | driver |
| file system statistics | `EOPNOTSUPP` | driver |
| an OPEN or OPENDIR that decoded, by its flags in this order: access mode for writing; an access mode that does not exist; truncate, append or an unnamed file; create and exclusive together | `EROFS`; `EINVAL`; `EROFS`; `EEXIST` | driver |
| a READDIR below 280 bytes | `EINVAL` | driver |
| a handle number that the driver does not know | `ESTALE`; a release of one: success | driver, as today |
| an open by name, a named stream, a share access other than `ALL`, any operation that 5.8 does not list | `NotSupported` | core |

**An open that asks to create but not to write** (`O_RDONLY` with `O_CREAT`) of
a file that exists is an ordinary OPEN; for a file that is absent the kernel
sends CREATE (fuse-codec.md, 12.1, FM16).

`[OWN]`: none of the refusals looks like success of what was asked, or like "no
such file" `[ADR 0004 C46.4: Working]`.

### 5.13 The wider contract's two open questions

For this mount alone; both stay open for every other `[OWN]`.

- **vfs-contract.md, Q11** (how checking, adding and tearing down fit
  together): one thread does all three. It adds nothing before the write (5.2),
  nobody else can take the room it set aside, and the tables go after the loop.
  Purges, share access, pins and subscriptions do not exist here.
- **Q12** (how a lookup is recorded): 5.7, points 2 and 3.

### 5.14 What the code lacks

The runner and direct driver serve both model and lab mounts. The
independently timed network cut and the reviewed evidence of 5.11 were in
place for the first run (Q6). A changed program needs its evidence renewed
(5.11).

`ironafs-os` can mount, but neither make a mount namespace nor unmount. The
fixture therefore starts the parent in a new namespace, and the parent runs the
system's `umount`, as the driver's kernel tests do today `[OWN]`.

## 6. Arithmetic

| Id | Operation | Bound, and the result at overflow |
|---|---|---|
| A1 | arrival + 20 s | checked, on the boot clock; `TimedOut` |
| A2 | offset + length of a READ | checked in `u64`; the types bound both (vfs-contract.md, 5.2); the sum is cut to the file's length |
| A3 | the first and last piece of a range | division by 262,144 after A2; at most five pieces for 1 MiB |
| A4 | references of a node | checked; at the top `Busy`, before the write; below zero as in 5.7, points 1 and 2 |
| A5 | the next `NodeId`, handle id and mark | checked; exhausted is `Busy`, never a second use |
| A6 | mark × 65,536 + position | cannot overflow for a mark below 2⁴⁷ and a position of at most 1,600; both are checked when made |
| A7 | p + n | at most the count, since n is at most the number of entries the page held; a larger n from the driver records nothing and ends the mount |

`[OWN]` for every row (coding standards, rule 2).

## 7. Errors and failure

Each refusal leaves the tables as they were, except that a known difference
finishes its handle (5.6), and sends no data `[ADR 0004 C46.4: Working]`. The
tests come with the code. Unmarked: the runner's and the owner's, in
`ironafs-client`. D: the driver's, in `ironafs-fuse`. L: the mount program's,
in `ironafs-rx-lab`, with a short interval given to the helper in place of 30
s. K: on a kernel with the mount program. Each must fail when a fault beside it
is planted `[OWN]`. The lab cases follow F55.

| Id | Order of events | Result | Test | Planted fault |
|---|---|---|---|---|
| F1 | the clock fails at the arrival; then FORGET and a release | `TimedOut`, no call; both still work | `no_arrival_no_call` | use the last good sample |
| F2 | after the last good sample of the drain the clock fails, is in doubt, or the deadline passes; the same before a `Busy` is given, and before an error held in place of an answer; a break is counted before such an error is checked | `TimedOut`, nothing recorded; the error with the break passes | `last_check_samples_again` | reuse the drain's sample; let an error go out without a sample; ask an error for its tickets |
| F3 | a server never answers; the host sleeps during a call | `TimedOut` after 20 s, the sleep counted; the connection retired; the next request works | `deadline_ends_a_call` | keep the connection; use the awake clock |
| F4 | INTERRUPT for a request that was answered, then a new request | ignored; the new one is served | D `late_interrupt_ignored` | keep it and apply it to the next request |
| F5 | each write result but the whole length, for a `lookup`, an open, a page, an error in place of a held reply, a driver's own answer and INIT | no further receive, the handle map unchanged; the core hears "not accepted" where it had answered | D `unclear_write_ends_mount` | go on after `ENOENT`; leave out INIT or the errors |
| F6 | "not accepted" for a `lookup` with and without an older reference, for an open, and for a page from the start; then an earlier cookie | the count as before, no handle, the earlier listing goes on | `refused_reply_records_nothing` | record when the answer is made |
| F7 | the codec refuses a value, alone, and with a waiting break or a passed deadline; the last check refuses an encoded reply; the deadline passes during the encoding. Then the next request | one error with the first request's id is sent and nothing else: the codec's, also with the break, else that of the check; "not accepted" settled; the next is served | D `held_reply_is_replaced` | check before the encoding; finish the reply before the check; call every held reply an answer; settle the accepted error as "accepted" |
| F8 | a full node table: `lookup` of a new file, then of a known one; a full handle table: an open; no mark left: a start | `Busy`, success, `Busy` with no call, `Busy`; FORGET, releases and a listing under way go on | `full_tables` | reserve after the write; begin the marks again at 1 |
| F9 | FORGET to zero while a handle is open, then `lookup` of the same file | the handle's reads and attributes work, with the old id; the lookup gives a new id; the old one is `Stale` | `node_lifetimes` | look the node up at each read; hand out the freed id |
| F10 | an entry with the root's `FileId`: `lookup`, FORGET of one, use of the root; then FORGET of more than is held, for a node and the root | node 1, the count back at 0, no fault; then the entry goes, the root stays, a fault for each | `root_and_counts` | start the root's count at 1; subtract with wrapping |
| F11 | a read, a page and attributes whose header names another live node | `Stale`, no call; the handle stays | `handle_and_node_must_match` | compare for reads only |
| F12 | the same requests and a release, at the driver | the core receives the header's node | D `header_node_is_handed_on` | pass the node that was opened |
| F13 | a release with a wrong random value, of the other kind, or naming another node; then a read through the handle | as 5.7, point 6; the handle lives and reads | `release_checks_first` | remove by handle id alone |
| F14 | RELEASEDIR for a file handle; a release that the core refuses; then a READ | `ESTALE` each; the READ is served | D `refused_release_keeps_the_handle` | take the entry out of the map before the core's yes |
| F15 | on each operation: a caller capability of the request before; one never minted; one of a caller and of a handle that is right but for its binding, the live records unchanged; a live record of a caller, a handle and a node that matches in all but its context, its generation or its binding | `Stale`, no call; the root works | `records_are_compared` | check at release only; do not look at the binding presented; leave one of the three out |
| F16 | many requests that succeed, are refused, come from another uid or uid 0, or fail between `attest` and `answer` | `Access` for the other uids, nothing minted, no call; never more than one caller record, none after the end | `one_caller_record` | mint for every uid; empty the slot after a success only |
| F17 | an unknown critical extension; an unknown other one, on a success and on a failure (the core called directly) | `NotSupported`; its tag is named both times | `extensions_are_walked` | skip the walk; name tags on success only |
| F18 | a break waiting since before the request; between status and data; between the parent's contents and the child's status; in the socket at the last check | the count has risen before the first packet leaves, and the request succeeds; then `Stale` each, with no data call, no reference, no answer | `break_at_each_point` | skip either drain; send the data call without its planning ticket; compare the last ticket only |
| F19 | in each drain: 1,023 receives, then "would block"; 1,024 datagrams, 1,024 errors, or a mixture; the deadline passes in the batch that reaches 1,024. A break behind 1,024 datagrams | goes on; `Stale` with no further receive, and no call if it was the first drain; `TimedOut`. The next request counts the break | `drains_are_bounded` | count datagrams only; read one more to look; look at the number first |
| F20 | the file changes, its break lost: between two requests, two READs among them | the later one shows the new version whole | `next_request_next_version` | plan from the last request's status |
| F21 | an absent name, a wrong kind, a link, an unknown kind and a file over the bound, each with a break before the last check, and without | `Stale` each; its own error | `refusals_are_checked` | return the refusal directly |
| F22 | listing denied, and undecided: at `open_directory`, and in the contents' status of a `lookup` of a present and an absent name, a page and the empty last page | `Access`, no handle, no name shown or denied | `names_need_grant` | let "undecided" pass |
| F23 | each row of 5.8, point 7; a new version alone; another kind together with more bytes than planned, but within the cap | the error of that row, `Protocol` for the pair; no data; the next request uses the same connection or a new one, as the row says | `change_between_status_and_data` | compare lengths only, or versions only; look at the kind first; keep the connection after each |
| F24 | the server refuses the data: for an open, a READ at the end and one of length 0 | the call's error; no handle, no empty answer | `read_right_is_asked` | open from the status; answer without a fetch |
| F25 | each mask, alone and combined, on a file and a directory whose mode bits allow everything | as 5.8, point 4 | `access_answers` | answer from the mode bits |
| F26 | a length of 2 GiB; a nonzero upper word; a file one byte over the bound; a directory over it | as 5.8, point 6 | `lengths_not_served` | use the low word as the length |
| F27 | a known node is now a wire link without execute bits; a handle's object is now of another known kind, or a link | `NotSupported`; `Stale` for both | `no_execute_link_refusals_are_checked`, `kinds_change` | trust the kind of the lookup or the open; test for a link first |
| F28 | a handle that lists is asked to read, and the server would allow it; attributes through a handle whose right the server took away, with the status given and then refused | `Access`, no call; served, then the call's error, the handle stays | `kept_right_narrows` | ask the server only; require the kept right for attributes, or answer them from the open |
| F29 | each of the three location values differs, alone; seen by a read, a first page, a page from the start after a listing, the last page and attributes; then the old value is back | `Stale`, and `Stale` again for the handle and its cookies; another handle, not used meanwhile, the node and a new open work | `location_difference_ends_handle` | leave one value out; compare again after a difference; do not finish the handle when a start sees it |
| F30 | an id differs in an entry without a usable site; the read/write id is 0 in a qualified layout and the server differs; the server differs and has no address | `Stale`, finished | `known_difference_decides` | look at missing evidence first |
| F31 | each kind of missing evidence, for a read, a page, attributes and an open; among them a read/write id of 2³¹ together with unknown site flags, a malformed identity, and another server under flag 0x14 in a layout that is not qualified | the error of 5.6, point 6, no file server call; an open handle works later | `missing_evidence_ends_nothing` | take a missing value for equal; compare the ids of a refused reply; take the identity from any row with flag 0x14 |
| F32 | the volume moves between `lookup` and open; the server's address changes, its identity does not; for a node, the name stands for another volume id, then for the old one again | both work, on a new connection; `Stale` with no file server call, then it works | `moves_between_uses` | take the copy from the start's entry; compare the address too; call with the entry's id |
| F33 | the address call's ticket was planned from another request's entry (the last check called directly); the location call's deadline is in doubt | `Stale`; `TimedOut` | `location_tickets_are_checked` | check file server tickets only |
| F34 | a call to a foreign peer is put directly before the owner's hand-off, past the check of the location's address | at once "not sent"; the transport was not asked; the next request works | `foreign_destination_not_sent` | leave it to the transport |
| F35 | the transport is given a foreign destination directly | nothing leaves | L `transport_guards_destination` | send it |
| F36 | the policy stops permitting the file server during a call, or the location server before the last check; the suspect count is used up | `Stale`, the connection ends, nothing more is sent, the mount ends | `policy_or_veto_ends_mount` | ask the policy for the file server only; go on with the next request; start the count again at 0 |
| F37 | a call ends in each way of 5.10, point 2, but for the policy (F36); aborts with the codes −1 and −5 among them, and an abort that is in before the deadline and settled after it | the next request uses the same connection, or a new one, as it says; the late abort gives `TimedOut` and keeps it | `connection_after_each_end` | retire after a crossed result or an abort; retire by the error of the request; keep after a malformed reply; give a late abort another error |
| F38 | 5,000 good requests; then, with the bound set low, requests that each lose their connection | two identities used; then one more each, and at the bound `Busy` and its counter | `connections_are_kept` | open for each request; leave out the bound |
| F39 | a server's call comes again in a later request, and late after the connection was replaced | the count is raised each time; `Stale` or one more empty answer, never the crossed result | `server_repeat_only_refuses` | look at the call number before counting |
| F40 | between two pages the version changes; only the count differs; either before the empty last page | `Stale` each | `later_page_is_compared` | compare one of the two; end by the saved count |
| F41 | a cookie of another handle on the same directory; of an earlier start, with nothing changed; with bit 63 set; 1 to 65,535 | `Stale`, no call | `foreign_cookies` | use the position alone |
| F42 | four of ten entries are reported; cookies 4, 5 and 10 under the same mark; then a long page, a short one from an early cookie, and the long page's last cookie; then more entries are reported than the page had | 4 goes on with the fifth entry; 5 and 10 are `Stale`; the last is good; nothing recorded, the loop ends | `only_delivered_cookies` | record the core's page length; store each page's last position; cut the number to the page |
| F43 | READDIR with a size of 279, and of 280 with a name of 255 bytes; a size that holds four of ten entries | `EINVAL` with no call; one entry; four records in the bytes sent, and 4 settled | D `page_is_cut_and_counted` | raise the size for the core only; report the entries given to the encoder |
| F44 | `.` and `..` in the middle of the records, and gaps between them; a name that the contract cannot carry (the page builder called directly) | the others have positions without a gap, the count includes the two; `Protocol`, no page | `page_is_built_right` | number the two as well; skip the bad entry |
| F45 | on the same handle a page from the start: after the directory changed; accepted but empty, then position 1 under the new mark | the new contents; `Stale`, no call | `start_begins_anew` | compare at a start too; keep the old furthest position |
| F46 | each opcode of the codec's table, SETXATTR and FALLOCATE among them; each refused open flag, alone and mixed; an OPEN whose body is too short; `O_RDONLY` with `O_CREAT` on a file that exists | the table's answer; as 5.12; the codec's error; an ordinary open | D `mutations_refused` | one error for all; look at truncation before the access mode; refuse every `O_CREAT` |
| F47 | the device ends; DESTROY; an INIT that is refused; one with a newer major version; `end` says so after a reply and after a FORGET | no further receive, and DESTROY and INIT have their reply; only the newer version is followed by another INIT | D `loop_ends` | ask `end` after replies only; go on after a refused INIT |
| F48 | the loop ends in each way of 5.4, point 4 | the owner is closed, and nothing is sent afterwards | L `owner_closed_after_loop` | return without closing it |
| F49 | a device write that does not return; a closing that hangs; no INIT comes; a request that takes nearly the whole interval, then a closing that takes half of one | the helper ends the process; the same; the same; the closing is finished | L `helper_ends_what_hangs` | arm it only until the encoding; disarm it at the first receive; not anew when the loop ends |
| F50 | after an answered request, a FORGET, a BATCH_FORGET and an INTERRUPT: no request for two intervals, then one | it is served each time | L `helper_rests_while_idle` | disarm it after a reply only |
| F51 | the serving thread opens a path under its own mount | the helper ends the process | K `helper_ends_self_open` | arm it only around the write |
| F52 | an unmount from outside while the loop waits in receive, and while a request runs | both processes end by themselves, the mount is gone | K `outside_unmount` | receive again after the end |
| F53 | with a request outstanding the child is killed, or is ended by the helper while its write is held back; the start fails while a program waits at the mount point | the parent has no descriptor of the device while the child runs; the waiting program gets an error, the mount is gone, the parent ends | K `dead_child_leaves_no_mount` | the parent keeps a copy of the descriptor; let the child unmount |
| F54 | the parent is started as it should be; with a shared mount in its namespace, or in the outer namespace; and so that it starts the child with a privilege left | the child makes its first call under the uid and gid meant for it; nothing is mounted; the child ends before its first call, and the mount is gone | K `isolation_is_checked` | mount all the same; start the child as the parent's user; leave the child's check out |
| F55 | the fixture ends a case, also one whose child was killed | its sessions and accounts end only after the mount was seen to be gone | K `mount_ends_before_accounts` | end the session first |
| F56 | lab handoff with regressed or doubtful time, expired mark, wrong order or bounds; each of the two bounds broken alone; `disable_dumps` fails; then valid shortened times | refuse before serving; the valid case caps startup, request, drain and call deadlines and waits (5.11) | L handoff and wait cap | rebuild the times in the child; drop either bound; go on after `disable_dumps` failed; leave a deadline or wait uncapped |
| F57 | wrong kind, address or port; owner passes but socket refuses; first DATA, same-hold error or interrupted repeat, pace ACK, reason-8 completion ACK and incoming answer; late or doubtful post-send samples | each refused attempt hands over nothing; verdict, cutoff and commit follow 5.11 | L socket checks | omit either guard, repeat without rechecking, treat refusal as an OS error, or omit a post-sample |
| F58 | full receive queue, late input and refused calls around the idle drain | account for the input before dropping it; no old input supplies an answer, a reply or a ticket for the next request | L idle input | let a new call sponsor or use the backlog |
| F59 | mark during startup, idle receive, silent call, full drain or a held device reply, including INIT, DESTROY, RELEASE and driver refusals; a check on the serving thread that asks for the cutoff; a suspend that ends before the end, and one that crosses it; repeat after killing the child | at cutoff no sender or device reply remains, no core dump is written, pending requests fail and the parent reports a failed run; detach is proved before the end, except after the suspend that crosses it, where the run fails and detach is still finished | K lab cutoff | skip `disable_dumps`; report a cut-off run as good; let the serving thread answer first; use the awake timer or disarm the watcher; wait for I/O; hold a device copy in the parent |
| F60 | kill the parent while the child is idle, busy or blocked, including with a helper program alive | the 5.11 parent-death bound holds and the mount goes with the namespace | K parent death | keep a pipe writer in the child or a helper; swap the pipe and the device; ignore EOF |
| F61 | delay the test host across the end or hold a datagram in egress | no packet crosses the external cut at or after the end | K external cut | drive the cut from the test host, or move it beyond the end |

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
   refuses the uid. What a kernel answers by itself is not measured, hence
   5.11, point 2.
5. **The kernel's requests** are untrusted: node ids, handle numbers, cookies,
   offsets and counts are looked up or checked, never used as an index. The
   process that reads them has no privilege (5.4).
6. **Symbolic links** from a hostile fileserver, another cell user or someone
   on the network path may be absolute, lead outside the mount through `..`,
   or point somewhere different on the next request. Linux follows the target
   with the requesting program's rights and limits the number of hops. The
   mount uses `nosuid` and `nodev`. The refusals in 5.12 prevent changes to
   the mount's contents.
   Each request has its own deadline (5.3), and the lab cutoff bounds the run
   (5.11, point 5). A program can still reach or modify files outside the
   mount if its rights allow it. The lab uses isolated accounts and synthetic
   data (5.11, points 2 and 6).

## 9. How the invariants are kept

Section 1 names the section that keeps each; these are the tests.

| Invariant | Tests |
|---|---|
| C8.1 to C8.3, C40.2, L1.1 | F13 to F16, F25 |
| C13.1 | F9, F11, F12, F15, F29 to F32 |
| C13.2 | F24, F28 |
| C13.4 | K `passed_descriptor_reads` |
| C16.1, C16.2 | F18, F19, F21, F39 |
| C16.3 | F2, F5 to F8, F18 |
| C18.1, C18.7 | F15, F55 |
| C19.1, C20.1 as ADR 0016, point 3, narrows it | F20; `nothing_is_reused`: each answer comes from its own request's calls |
| C22.2, C22.6 | F22, F24 |
| C22.7 as ADR 0016 has it | F6, F29, F40 to F45 |
| C24.3, C24.7 | F29, F39 |
| C33.7 | F3, F31 |
| C46.4, L1.2 | F23, F24, F26, F40, F44, F46; `absent_times_stay_absent` |
| N28.4 | F25 |
| N41.4, N41.9 | F17 |
| L1.7 | F3, F19, F49 to F53 |
| L3.1 to L3.3 | K `set_uid_root_gains_nothing` |
| L4.1, L4.3, L5.1 to L5.3 | tests that exist: in `ironafs-fuse` those of the INIT, OPEN and OPENDIR replies and `entry_and_attr_timeouts_are_zero`; in `ironafs-os` the mount options of `the_mount_serves_a_getattr_request` |
| O24.1, L7.1 | F53, F54 |
| ADR 0015, points 2 and 5 | F36, F48 |
| ADR 0015, "Prerequisites", lab mount | 5.11, point 7 and F56 to F61, on the exact run revision |

## 10. Tests

But for those that section 9 calls existing, each name is one to write.

### 10.1 to 10.4 Vectors, round trips, rejects, fuzzing

Do not apply: this page defines no bytes. The cookie of 5.9 never leaves the
machine; `cookie_round_trip` covers its largest mark and position, and
F41 what is refused.

### 10.5 Acceptance cases

On a real kernel mount, under 5.11, with the model servers in the child:

| Case | Must be seen |
|---|---|
| `ls` of the root, of a directory that needs several pages, and of an empty one | every name once, in the directory's order when unsorted |
| `cat` of an empty file, of one byte, of exactly one piece, of several, of 4 MiB | the bytes, compared by digest |
| `cat` of a generated file larger than 4 MiB | the full length and a matching digest |
| a read from the middle of that file across offset 4,194,304 | every byte in the requested range |
| `cat` of a file one byte over 2,147,221,504 | an error, no bytes |
| a missing name; `touch`, `rm`, `mv` and a write | "No such file or directory"; the errors of 5.12, and no call that could change anything |
| `cat` of the same file before and after a change at the server | the old bytes, then the new |
| symbolic links | Linux follows a relative link, reports `ENOENT` on opening a dangling link and `ELOOP` on following a loop. `ls -l` shows the dangling link. `readlink` returns the exact octets, including when they have mount-point syntax. A mount point and an entry with no execute bits and other text both list by name, while `ls -ld` and `readlink` refuse them |
| `set_uid_root_gains_nothing`: a file whose status says owner 0 and mode 4755 is started by the permitted user; the same with set-gid | the mode shown has no set-id bit, and a process so started has the user and group ids it had before. If the program does not start at all, the test fails |
| `passed_descriptor_reads`: the permitted user hands an open file to a process of another test account | that process reads through it, and is refused when it opens the file itself |
| two programs read while the server is silent, and one is interrupted | each ends within the time of 5.3, point 2 |
| unmount during a slow read | the read fails, the mount is gone, both processes end |

What the kernel asks for is recorded in each case, for Q2.

For the lab mode use the kernel and socket cases of 5.11, point 7 and
section 7. Record the running revision, planted faults, venue and timing.
The first approved real-server mount run checked the names, attributes
and file digests twice with a pause. It recorded traffic during the pause
and how the run ended (Q6).

The approved run on 2026-12-28 verified the tail and whole-file digests
of a 4,500,011-octet file and returned three exact link targets. See
[VL/FS observation B9](vl-fs-read.md#b9-executed).

- **#592.** The observed offsets, through 4,456,448, may be used on the
  lab's real servers. Higher offsets stay with the models
  until an approved run reads the largest offset in the profile, just
  under 2,147,221,504. The run still needs reviewed evidence for its exact
  revision under ADR 0015 (Q6).
- **#593.** The run had no link with a mount point's text, because the
  standard client makes such a link into a mount point
  ([B8](vl-fs-read.md#b8-executed)). The maintainer decided on 2026-12-28
  that the kernel tests on the models are enough for that case:
  `readlink_returns_exact_model_octets` and
  `mount_point_is_refused_without_showing_a_link`. The refusal of a mount
  point was not tried on a real server either.

## 11. Revisit if

- What ADR 0004 names as the cause to revisit C20, C39 or L5 comes about.
- The abort codes are established: 5.6, points 3 and 6; 5.8, point 9.
- A second thread that serves, a second context or volume, or a cache is
  wanted. The argument of 5.2 then no longer holds, and C39, point 2, binds.
- ADR 0016 changes: 5.6, 5.7, 5.8, point 8, and 5.9 rest on it.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md), the lines of section 1, and C37 | all |
| D2 | DECISION | [ADR 0015](../adr/0015-callback-admission.md), points 1 to 6 and "Prerequisites" | 5.4, 5.10, 5.11 |
| D3 | DECISION | [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 to 3 | 5.6 to 5.9, 5.11 |
| D4 | DECISION | [callbacks.md](callbacks.md), 5.1.1, and [rx.md](rx.md), 5.2, 5.6, point 2, 5.7, point 14, and 5.10, point 11 | 5.2, 5.3, 5.10 |
| D5 | DECISION | [vl-fs-read.md](vl-fs-read.md), 5.1, 5.5, 5.7, 5.9, 7 and Q1 | 5.6, 5.8 |
| D6 | DECISION | [volume-incarnation.md](volume-incarnation.md), 5.1.1 and 5.4 | 5.6 |
| D7 | DECISION | [directory-format.md](directory-format.md), 5.2 and 5.6 | 5.9 |
| D8 | DECISION | [fuse-codec.md](fuse-codec.md), 5.4 to 5.7 and 12.1 | 5.2, 5.3, 5.5, 5.8, 5.9, 5.11, 5.12 |
| D9 | DECISION | [vfs-contract.md](vfs-contract.md), 5.1 to 5.8 and 5.12 | all |
| D10 | DECISION | [ADR 0006](../adr/0006-rx-unprotected-packets.md), decision 1, point 5 | 5.10 |
| D11 | DECISION | [config-syntax.md](config-syntax.md), 5.7 | 5.8 |
| B8 | OBSERVED | #80, 2026-12-27, [VL/FS observation B8](vl-fs-read.md#b8-executed) | 5.8, 12.1 |
| B9 | OBSERVED | #592 and #593, 2026-12-28, [VL/FS observation B9](vl-fs-read.md#b9-executed) | 5.8, 10.5, 12.1 |
| E81 | SPECIFICATION | POSIX.1-2024, `seekdir` and `rewinddir`, DESCRIPTION | 5.9 |
| O1 | OWN | this project's owner, decoders, codec and driver, read on 2026-12-26 | 5.2, 5.4, 5.5, 5.6, 5.8, 5.10, 5.14 |

### 12.1 Observed behaviour

The #80 link and mount-point comparison is recorded in
[VL/FS observation B8](vl-fs-read.md#b8-executed). The #592 and #593
real-server mount run is recorded in
[VL/FS observation B9](vl-fs-read.md#b9-executed). What one kernel did with
the FUSE messages is in [fuse-codec.md, 12.1](fuse-codec.md#121-observed-behaviour).

## 13. Open questions

- **Q1. The device write.** Which results, `ENOENT` first, prove that the
  kernel took nothing of a reply? Does a program that is killed while it waits
  bring one about? Can a blocked write keep the child from ending? Does the end
  of the child free every waiting program? Measured with #92. Blocks: any use
  beyond 5.11, point 2.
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
- **Q6. The first real server.** DOCUMENTED: the lab conditions are in 5.11.
  #590 reports a one-shot listing and two file reads in the isolated lab on
  2026-12-27. The [#90 run report](https://github.com/ironafs/ironafs/issues/90#issuecomment-8119244220)
  is cited for the root listing in the [path-read evidence](../reviews/2026-12-27-90-path-read-evidence.md).
  The [listing evidence](../reviews/2026-12-26-adr-0015-listing-evidence.md)
  identifies `3f8992c4` for the listing build. The exact revision and run
  record for the two file reads are MISSING here. The mount's kernel tests
  passed with model servers on Ubuntu glibc CI at `60911ae1`
  ([mount program record](../reviews/2026-12-27-90-mount-program.md)).
  The [first mount run](https://github.com/ironafs/ironafs/issues/591#issuecomment-8141336560)
  on real servers was on 2026-12-27, with the program built at `320c4958`
  and the [lab mount evidence](../reviews/2026-12-28-591-lab-mount-evidence.md).
  The names, attributes and digests of two files were right twice, with a
  pause of over ten seconds between. No packet arrived in the pause. The
  mount was ended from outside after 22 seconds, so the program's own limits
  were not reached.
  What a real server does with a connection that stays idle for longer, or
  with unanswered calls, is unknown. Each further mount run against a real
  server needs all conditions of 5.11 and of
  [ADR 0015](../adr/0015-callback-admission.md) for the lab mount, with
  reviewed evidence for rows 1, 1a and 2 on its exact revision and the
  owner's approval for the run. Rows 3 to 7 hold as written.
- **Q7. The end of a session or account.** How does the mount program learn of
  it (C18, point 7)? Blocks: any use beyond 5.11, point 2.

## 14. Review

The original page was written by `claude-code:claude-opus-5-6` and read by
`codex:gpt-6.2-sol` and `gemini:gemini-4-neon-high`. The rounds, the
verdicts and what changed are in
[the review record](../reviews/2026-12-27-90-first-mount-page.md).
For the lab amendment, see ADR 0015's Review entry for 2026-12-27.
