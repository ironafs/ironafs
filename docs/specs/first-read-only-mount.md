<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The first read-only mount

Status: draft (2026-12-26). Raised in issue #90.

Kind: behaviour. Class: S, because it orders fetches, breaks, replies and
teardown. A mistake can serve stale data or leave a caller stuck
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
| C13, point 4 | "A descriptor passed to another process keeps the handle's authority and nothing more" | Firm | 5.2, 5.4a |
| C15, point 5 | "A layer promises mapped I/O only where this gate passed." | Firm | 5.4a, Q3 |
| C16, points 1 and 2 | "Every later operation sees the change, whether or not a layer has applied it."; "It is never handed to the request that started it." | Firm | 5.2, 5.10 |
| C16, point 3 | "The last check is at **submission**: the binding checks the reply's context, generation, grant and node state in the same step that writes it to the kernel or to the SMB connection." | Firm | 5.2 |
| C18, points 1 and 7 | "Every private cache entry carries the id and credential generation of the credential context (C40) that fetched it, and is read only under them."; "access stops at once, late fetches are fenced off" | Firm | 5.4a, 5.7, 5.11 |
| C19, point 1 | "Bytes, status, lookups, routing and grants obtained without authentication (Rx's null class) are never used to answer a request made under a credential" | Firm | 5.1 |
| C20, point 1 | "Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse." As [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), point 3, narrows it | Working | 5.1, 5.7. The kind-call record in 5.10, point 1 rests on ADR 0016, point 3, as amended for #625 |
| C22, points 2 and 6 | "Where it cannot be made reliably, the reader's own data fetch decides."; "each need the reader's own current grant on every directory consulted." | Firm | 5.8 |
| C22, point 7 | "the cookie is checked against the handle's own snapshot, not against the directory's live version." As ADR 0016, point 1, supersedes it in part | Firm | 5.9 |
| C24, points 3 and 7 | "Weak evidence never evicts another context's data or the pool's, never retires their handles"; "Nothing the callback service receives, probe or break, raises it; such input may only lower trust." | Firm | 5.6, 5.10 |
| C33, point 7 | "keeps volume location entries with lifetimes"; "Busy and offline answers are retried with jittered backoff up to the deadline." | Working | 5.6 |
| C37, points 1 and 5 | "a **boot clock that counts suspend,** for every deadline a server grants (callbacks, tokens, location lifetimes, locks) and the deadline of every request from the operating system (C39, point 3)"; "no new deadline is set until a valid sample returns" | Working | 5.2, 5.3, 5.10 |
| C39, point 2 | "**Ingress is separate from execution.**" Not followed: 5.3, point 6 | Working | 5.3 |
| C40, point 2 | "A context's local parts are what the operating system **attests** for a request or a connection, never what a caller asserts (C41)." | Firm | 5.2 |
| C46, point 4 | "**A failure never looks like success:**" | Working | 5.8, 7 |
| N28, point 4 | "Every access answer an OS layer gives (L1) is backed, **per right**, by a current server-derived grant." | Firm | 5.8 |
| N41, points 4 and 9 | "**A request with an unknown critical extension is refused whole**"; "An unknown one is ignored, and the reply names it as ignored." | Firm | 5.2 |
| L1, points 1, 2 and 7 | A layer never "decides access, or caches an access decision", "turns an error into success, an empty or short listing, zero bytes or a made-up attribute" (as ADR 0016, point 2, reads it), or "waits without a deadline" | Firm | 5.2, 5.3, 5.8 |
| L3, points 1 to 3 | "The mount is always `nosuid,nodev`."; "the attribute mapping clears set-uid and set-gid bits and never presents a device node."; "An acceptance test shows that a set-uid-root file in a cell does not change a local process's credentials." | Firm | 5.1, 5.8, 10.5 |
| L4, points 1 and 3 | "The FUSE writeback cache is never enabled."; "The kernel's own permission checks are never used in place of the core's" | Firm | 5.1 |
| L5, points 1 to 3 | "Every open uses direct I/O." and its neighbours | Working | 5.1 |
| L7, points 1 and 3 | "A small privileged unit mounts the shared FUSE mount at `/afs`", "hands the device descriptor to `ironafsd`, and closes its own copy." The same mount step for another program and path; L7.3 gives the abort residual | Working | 5.4, 5.4a |
| L37, point 1 | "Mount evidence qualifies the recorded build in its venue" | Working | 5.4a, 10.5 |
| O24, point 1 | "No long-lived IronAFS service or adapter runs as root or SYSTEM. The exceptions are the minimal mount step and the installer." | Firm | 5.4, 5.4a |
| [ADR 0005](../adr/0005-ironafs-os.md), points 2 and 7 | "Every foreign item and every site is in this table. Anything not in it is not allowed."; changes need the owner's approval before code. | Firm | 5.4a, point 8 |
| [ADR 0015](../adr/0015-callback-admission.md), points 1 to 6 | among them point 2: "A connection that is no longer permitted ends, and nothing more is sent on it" | Firm | 5.4, 5.10 |
| ADR 0015, "Prerequisites" | Lab mount evidence for rows 1, 1a and 2 on the exact revision and the owner's approval for each run | Working | 5.11 |
| ADR 0016, point 3, lab crossing | Bounded chains with their own identity and lifetime, and the open handle's location evidence for each chain volume, under ADR 0015 | Working | 5.1, 5.2, 5.6 to 5.8 |
| [ADR 0021](../adr/0021-kept-volume-routes-lab-trial.md), points 1 and 5 | Separate trials under the existing venue, endpoints, cutoff and approval, subject to ADR 0022. | Working, Firm | 2, 5.6, 5.11 |
| ADR 0021, point 2 | “Its age limit is 30 boot seconds from the first send of 527.” “Once a request borrows a pair, all later calls and proofs end by the earliest borrowed route end.” | Firm | 5.2, 5.6 |
| ADR 0021, point 3 | Handle and pair retirement, subject to ADR 0022. “File failures give no location evidence or refresh.” | Firm | 5.6 |
| ADR 0021, point 4 | “Charge exactly 240 bytes per kept pair, at most two, to the process byte account.” “Reserve fresh work first.” | Working | 5.6, 6 |
| [ADR 0019](../adr/0019-kept-listings-lab-trial.md), points 1 and 2 | “Each page, including EOF, needs current listing authority” and a checked incarnation change has one retirement rule. | Firm | 5.2, 5.6 |
| [ADR 0022](../adr/0022-kept-directory-names.md) | Combined trial, full claim for kept names and fills, and one-volume retirement. | Firm and Working as marked | 2–3, 5.2, 5.5–5.6, 5.8–5.9, 5.11, 10.5 |

**Not kept, and so a limit on use (5.11).** C15, point 2, and the last sentence
of L4, point 2, both Firm, want a file's mapped pages dropped when authority
over it is revoked. C18, point 7, Firm, retires a generation when the user's
session or account ends. Nothing here does either. Neither line is relaxed: the
mount does not run where they would matter.

[ADR 0020](../adr/0020-personal-read-only-mount.md) provides for separate
personal mapping exceptions and a session gate (D13).

**Nothing here for them to act on:** C13, points 3 and 5; C15, points 3 and 6
to 8; C16, points 4 to 6; C22, points 1, 4, 5 and 8. They speak of caches,
purges, writes, other systems or layers in their own process.

## 2. Scope

1. **Covered** `[OWN]`: a read-only, anonymous Linux mount. Outside the
   lab trials it keeps no server answer between requests.
   It serves one read/write volume, or two named read/write volumes of
   one cell on one fileserver in the models and lab case of 5.11. Only
   the two-volume case crosses mount points (5.8).
2. **Left to other pages** `[OWN]`: FUSE messages, the RPCs with their caps and
   errors, directory contents, tickets and the suspect count, Rx (section 12).
3. **Left out** `[OWN]`: a second worker, context or credential generation;
   volumes outside the two named read/write volumes; kernel caching,
   purges and notifications; writing, locks and share access; a layer
   in a process of its own. See [ADR 0019](../adr/0019-kept-listings-lab-trial.md)
   for the trial's client cache.

## 3. The design in short

1. **One thread serves the mount.** It receives a request, serves it to the
   end, writes the reply, and only then receives the next. A second thread can
   only end the process. A privileged parent mounts and unmounts, and serves
   nothing `[OWN]`. The lab mount has separate cutoff watchers (5.11).
2. **What a reply gives away is recorded after the kernel took it.** So nothing
   has to be taken back. If it is not certain that the kernel took a reply
   whole, the mount ends `[OWN]`.
3. **State kept between requests** `[ADR 0004 C20.1: Working]`. A node keeps which
   object it is and who looked it up; a handle keeps the closed list of 5.7
   `[ADR 0016, point 3: Working]`. Between requests the mount also
   keeps the bounded record of kind-call failures (5.10, point 1) and, with
   idle service, the bounded state of 5.10, point 3. The lab trial of
   ADR 0019 keeps the location record (5.6) and [retained proof and images](cache.md).
   The separate route trial of ADR 0021 keeps only the pairs in 5.6, point 9.
   The [combined build of ADR 0022](../adr/0022-kept-directory-names.md)
   uses both in the one-volume lab and adds kept LOOKUP under cache §5.6.4.

## 4. Terms

- **Owner:** the object in `ironafs-client` that holds the sockets, the
  connections, the policy checks and the tickets. **Runner:** the part
  there that serves the contract's operations for this mount.
  **Mount program:** the unpublished program that runs as two processes, a
  **parent** that mounts and unmounts and a **child** that serves (5.4).
- **Ticket:** what the owner notes when it hands a call to the transport, and
  compares when the reply is used.
- **Suspect count:** the owner's one number for the whole run, raised as
  callbacks.md, 5.1.1 requires ("Which datagrams raise the count" and, with
  idle service, "The single-threaded mount").
- **Accepted:** said of a reply that the kernel took whole (5.2, point 8).
- **Finished:** said of a handle ended by an incarnation change under
  5.6, point 5, including the trial's volume-wide retirement. Only a
  release is left for it.
- **Mark:** the number of one listing of one directory handle (5.9).

## 5. Specification

### 5.1 Limits

1. **One of each** `[OWN]`: one serving process, mount and binding, one
   permitted uid and one credential context with one generation. The context
   has no token and no way to get one `[ADR 0004 C19.1: Firm]`. Name the
   volume, or both distinct base names in the two-volume case, at the
   start. Both names in that case must fit the volume name grammar of 5.8,
   point 5. The first name gives the binding root. Policy, configuration
   and server list are fixed at the start.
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
   The personal profile of
   [ADR 0020](../adr/0020-personal-read-only-mount.md) omits `allow_other`.
5. **Trust** `[ADR 0004 C24.7: Firm]`: callback trust stays at none, no
   keepalive is sent, and the promise fields of a status are dropped.
   In the lab trials of ADRs 0019 and 0022 see
   [cache §5.6](cache.md#56-states-and-ordering) for retained proof.
6. **IPv4 only** `[OWN]`, as the owner is today.
7. **Crossing limits** `[OWN]`. Depth is at most 32 (5.8). Allow up to
   65,536 edge records and 32 MiB for their storage, including keys, names,
   indexing and reservations. Count at most 132,096 chain users, including
   reservations (section 6). Check room before reserving any record or
   user. Exhaustion of room, counts or ids gives `Busy` (`EAGAIN`), and
   is counted. Live records with users stay. The limits of point 3 still
   apply.
8. **Request evidence** `[OWN]`. In two-volume mode allow up to 170 tickets
   and 170 KiB of held proof, including the ticket storage, decoded values,
   names, grant bindings, plans, indexes and reservations (section 6).
   Check room before starting work that needs it, and give `Busy` when it
   cannot be reserved. No replay keeps whole
   directory buffers or mount-text buffers for the last check. The checked
   observations and their links to the calls suffice. Release the proof at
   settlement. The read, directory and Rx buffer limits still apply. In the
   route trial allow one candidate under A10a.
9. **Kind time** `[OWN]`. The initial interval for kind work is at
   least 500 ms (5.9, point 9).

The idle service loop will also charge storage against the
[process byte account](process-byte-account.md). It will apply the caps
here within the account and allocate cleanup and safety storage at start.

### 5.2 One request, from the device to the device

1. **Receive and decode.** The codec's checks come first (fuse-codec.md, 5.4).
   The driver answers local requests here (5.12). Stops use 5.4, point 5.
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
      binding root is always there and has no such record. In the
      two-volume case an open of any other node needs a live reference
      and its accepted lookup here and at claim (vfs-contract.md, 5.4,
      point 6). The prior-lookup exception for opens serves only
      `open_directory` on the binding root;
   4. **a handle operation** whose handle was opened under another context,
      generation or binding, or is finished, or belongs to another node than
      the request header names: `Stale`. That node need not be in the table any
      more;
   5. an operation that the handle's kept right does not cover: `Access` (5.7);
   6. a cookie that is not good: `Stale` (5.9);
   7. for an open, a full handle table: `Busy`.
5. **Fetch** `[OWN]`. Drain the sockets (5.10, point 5). In the lab
   trial of ADR 0019, select a page under
   [cache §5.6.3](cache.md#563-pages). For fresh work ask for status and data
   by calls made for this request. Qualify locations under 5.6, including
   point 9 in the route trial. Select a kept name under cache §5.6.4 in
   the combined build. In two-volume mode, follow 5.8, point 10
   for the order of location checks, replay and the final operation.
   In the one-volume case follow 5.6 and 5.8 in order.
6. **Prepare the reply** `[OWN]`. Build it. If it gives away a reference, a
   handle or a listing's place, set aside all that recording it needs,
   including any chain record and users (5.7). Reserve the room, the
   count's next value, the id and the capability's random value.
   What cannot be had is `Busy`. Recording can then not fail.
   For a page, find the fitting prefix and use the kind rule of
   5.5, point 2. Then encode the reply once and hold it unfinished
   for point 7. If the codec refuses a value, drop what was set aside
   and hold an error in its place.
7. **The last check** `[ADR 0004 C16.2, C16.3, C22.6: Firm]`. **Every
   completion** of a request that was given a deadline, `Busy` and the other
   errors too, needs point 7.2. **Every answer that says something about an
   object or a name** needs all five, subject to the last check below
   for a local kept page or kept LOOKUP. This includes "no such name", a wrong
   kind, a link, an unknown kind, a file that is too large and a missing right.
   In the two-volume case classify by the evidence used. An object-dependent
   `Stale`, `Offline` or `Protocol` needs the same check as a success.
   A broken frame or unmapped abort on a required call supplies only
   a call failure. In the two-volume case this holds even if that failure
   retires a link used by earlier calls. An optional kind failure under
   5.10 leaves the page held for the full check. Local refusals and generic call failures need only point
   7.2. The driver says whether it holds the core's answer or an error in
   its place. An error in its place needs only point 7.2.

   An object answer from the read path without a held check fails with
   `Protocol`. Refusals decided by admission before that path use point 7.2.
   1. **Drain** the sockets (5.10, point 5), sending nothing and starting no
      call.
   2. **Claim the deadline** with a fresh sample. A failed sample, a doubt
      count above the deadline's, or a deadline reached: `TimedOut`.
   3. **Compare every ticket,** those of the location calls too (5.6): the same
      owner, live connection and permit; for a file server's also the same suspect
      count and admission period. A changed or mismatched ticket gives
      `Stale`. A link held for deferred retirement (5.10, point 2) is
      still checked for liveness and permission here.
      Compare the count now, after the final drain in point 7.1,
      with the count bound at first hand-off. In the route trial also
      compare each used kept pair under 5.6, point 9. A fresh location
      refusal keeps the ticket and prefix that decided it.
      The [receive rule](callbacks.md#which-datagrams-raise-the-count)
      applies through that drain. On this mount the run-wide count
      stands in for the daemon's object, volume and server counters in
      callbacks.md, 5.1.1, beside this section's ticket, policy, rights
      and submission checks. Every other check that callbacks.md, 5.1.1
      asks of a reachable read stays.
   4. **Ask the policy again** for both servers.
   5. **Require the right** that 5.8 names, from this request's own replies.

   **A local kept page** `[ADR 0019, point 1: Firm]` uses this
   check in place of the server-backed handle check of 5.6.
   The listing proof needs no current-request RPC ticket. Drain and sample
   under 7.1 and 7.2 and apply the idle owner's count rule. Require
   `WouldBlock` within the drain budget of 5.10, point 5. Apply 5.4, point 5
   for stops, including terminal faults under 5.10, point 3. Use this
   table in place of points 7.3 to 7.5 and claim under 5.5, point 2.

   | Item | Where taken and what to compare | On failure |
   |---|---|---|
   | Count and admission period | Take both at the first hand-off of each proof's own 527 (5.6, point 7). Compare each pair with the owner's current values from hand-off through installation to the claim sample. | `Stale`. |
   | Owner, connections, endpoint generation and permits | Take from each proof's qualified location pair and fileserver connection. Require the same owner and endpoint generation, live links and current permits. Recheck policy for both servers. | An owner refusal takes the stop path (5.4, points 4 and 5). Otherwise `Stale`. |
   | Admission, stop, lasting veto and service | At claim apply [seams §5.4 point 4](seams-and-scheduling.md#54-the-rpc-interface)'s publication checks for Open admission, stop, veto and service loss. Require a live eligible fileserver connection under [Rx §5.10 point 11](rx.md#510-the-server-role-admission-caps-overload-and-pause). | Use the stop path if the loop must end. Otherwise `Stale`. |
   | Sample, deadline and socket gap | Use the sample of point 7.2 from the same serving clock as both proofs (C37, point 8). Apply the idle owner's [socket-gap rule](callbacks.md#the-single-threaded-mount) for a fileserver result. | Apply the clock and cutoff rules. Missing fresh socket evidence gives `Stale`. |
   | Both proof expiries | The image and the open each have an expiry under [cache §5.2](cache.md#52-caps). Both must be later than the claim sample. | `Stale`. |
   | Authority and page | Match the live handle, binding, reader, generation, incarnation, open right and listing grants, and the Start reservation or cookie and pin. Require the trial location record still held and both proofs still eligible. | Missing open right: `Access`. Finished handle, missing record or changed reservation, cookie, grant or proof: `Stale`. |

   **Combined build.** Apply all six rows of the kept-page table to
   each retained proof used or installed, including the live serial
   of each borrowed route under [cache §5.2 point 2](cache.md#52-caps).
   In the authority row also match the full key under cache §5.6.1
   point 4. For a LOOKUP match the live parent reference, exact component,
   image reservation, current Lookup grant and name result in place of
   the page and handle checks. For an open proof match the open reservation
   and apply the live reference, lookup and listing checks for OPENDIR.
   Require the held trial location record in each case. A hit also checks
   the child's fresh deciding replies under points 7.3–7.5. A checked
   absence uses the parent alone. One drain and claim sample serve all checks.
   For checked retirement preserve the proof that decided the refusal.

   Install a staged page or LOOKUP fill only after this full check
   passes and settlement confirms an accepted write of the original
   checked success or checked absence. A generic failure, replaced
   error or lower-version ambiguity (C25.4) installs nothing. If only
   the staged proof fails, fresh evidence that independently supports
   the original answer can still claim it. Generic failures otherwise
   keep their ordinary check.

   **The two-volume check** also matches the request, caller or handle,
   context, binding and generation. For an open compare the same live
   reference and lookup again. For an incarnation refusal, match the handle
   and the proof held for this request even if finishing the handle freed
   its chain records. Run points 7.1 to 7.5 in order. Take the fresh sample
   of 7.2 even if the drain failed. Return `TimedOut` if the deadline check
   fails, otherwise return the drain's error if any. At 7.3 compare the
   tickets and these bindings. Tie each file call to its own name slot,
   qualified location pair, peer, file id and status or fetch plan. Check
   what the replies decide at 7.5, starting with binding qualification,
   then the completed prefix, then the current edge or final operation.
   For each edge bind its holder status, contents and `Lookup` decision,
   selected entry status, text plan and reply, and target location and root
   status to that edge and to each other. Recheck
   the selected component and target, recorded ids, depth, repeat and root
   kind using that proof. Recheck kind, extent and data-version agreement for
   each full file id observed more than once, including in the final operation.
   Use the kind comparison of 5.8, point 10.
   Recheck the observations in the order used to decide the reply. On a
   refusal stop at the deciding observation and require it to support that
   refusal. A different decision from the held proof gives `Stale`.
   An explicit denial or missing grant needs the status that supplied it.
   A target-location refusal needs the current holder's `Lookup` grant and
   the entry and text tickets, even if only the target entry or address
   reply decides the refusal. Check the deciding location tickets and
   relation (5.6, point 7), including for a handle comparison from 5.6,
   point 5.

   If one fails, its error takes the place of the held reply, for the same
   request, and what was set aside is dropped. One reply is finished, once,
   subject to the stop rules of 5.4 and the lab process cutoff (5.11).
8. **Write,** once and at once `[OWN]`. Only "the whole length" means that the
   reply was **accepted**. Every other result (`ENOENT`, `ENODEV`, a shorter
   length, any other error) leaves open what the kernel took: nothing is
   recorded, and the mount ends. This holds for every write, also of an error,
   of the driver's own answers, and for INIT and DESTROY. If a kernel refuses
   the reply to a program that was killed meanwhile, that ends the mount too.
   While inside the device write, the serving thread cannot check time or
   stop, receive or send packets, or clean up. Its deadline cannot free it.
   On return use 5.4, point 5. The lab cutoff and parent act independently.
   Never retry the write.
9. **Record** `[OWN]`. Only now the tables change: one more reference, the new
   handle, the listing's state (5.9), or the chain records and users those
   give away. A reserved id that was not used is never given out again.

**Why points 7 and 8 are the one step that C16, point 3, asks for**
`[ADR 0004 C16.3: Firm]`. Submission starts with the sample of point 7.2, which
is the claim of vfs-contract.md, 5.8, point 4. After it come only comparisons
and one write, except for the owner's stopping refusal (5.4, point 5).
All that can take authority away is recorded by this thread
alone: a break, a reset, a lost count, the end of a period or a permit by the
owner, when it reads a packet or is asked; a FORGET or a RELEASE by the runner,
when it receives one. From the sample to the return of the write the thread
reads no packet and no request. **What remains:**
- **the thread may be suspended** there, the process stopped or the host
  asleep. A reply claimed in time may then be written late, with no fixed
  bound. Neither the helper (5.3) nor the lab watcher (5.11) guarantees when
  the write will finish: neither acts while the process is stopped or the
  host sleeps, and on resumption the writer may run first. The trial's
  retained authority has the limit in the table above;
- **a break may arrive and lie unread.** It is recorded before the next
  request's first call. C16 speaks of what is recorded.

The chain and final operation share this fence. Their calls do not share
a server snapshot.

### 5.3 Waiting

1. **The deadline is 20 s** for each request, from the moment it was received
   `[OWN]`, capped in the lab by 5.11. The contract's default is 60 s (its
   5.8, point 3); here others wait behind a request, so the value is low.
   For the owner's loop the child supplies `ironafs-clock` under C37.
   [Seams 5.7a](seams-and-scheduling.md#57a-the-linux-mount-owners-wait)
   governs the descriptor wait and bounded pauses on the serving thread.
2. **The time allowed for requests** `[OWN]`. The deadline does not count the
   time a request lies in the kernel. With n requests before it, the
   request may wait through n + 1 deadlines of 20 s each, plus the work between
   calls and any delay while the process cannot run. The helper has a
   30 s timeout for each request (point 4). Its action can be delayed while
   it cannot run.
3. **INTERRUPT is not seen while a request runs** `[OWN]`. It is read
   afterwards and ignored (fuse-codec.md, 5.6, point 2).
4. **The helper** `[ADR 0004 L1.7: Firm; the bounds are OWN]` is the only other
   thread in model mode. It ends the process if it stays armed for 30 s, one
   deadline plus time for the work and the write. If it cannot be started,
   nothing is served. It is armed:
   - once from its start until INIT has settled the protocol or failed;
   - from the return of each later receive that brought a request until the
     next receive begins, so also for a request without a reply (FORGET,
     BATCH_FORGET, INTERRUPT);
   - anew, for a fresh 30 s, before closing on stop and until the process
     ends, even if it was idle (F97).

   The mount program does this in its own `Device` (5.5, point 5).
   `serve_direct` tells it when the protocol is settled. After INIT, an
   empty device check leaves the helper resting (F94).
5. **The helper's clock** `[OWN]` stops while the host sleeps. The helper
   does not read `Clock`: it waits on a condition variable with the standard
   library's timed wait, which has no failed reading to report. If either
   side of the signalling is lost, the process ends. The lab watchers are
   independent (5.11).
6. **What the decisions say to this.** L1, point 7, is kept: once received, a
   request waits for nothing that the deadline or the helper does not end,
   unless a kernel keeps a process from ending (Q1). C39, point 2 (Working), is
   **not** followed: here a slow server holds up interrupts, forgets and
   releases. The line is about the threads of `ironafsd`; the exception is for
   the mount program alone, which is never shipped `[OWN]`.
7. **Idle service** uses the [mount owner's wait](seams-and-scheduling.md#57a-the-linux-mount-owners-wait).
   The device and core entry points are in 5.5, point 5. A request keeps
   its first arrival through every wait and retry (F95).

### 5.4 The two processes, and how they end

1. **The parent** is the mount step `[ADR 0004 O24.1: Firm; L7.1: Working]`. It
   is privileged, reads no request and no server's reply, and does only this
   `[OWN]`:
   - it checks that its mount namespace is not the outer one, which the fixture
     names, and that every mount in it is private; otherwise it refuses;
   - it opens the device, mounts, records the mount ID, and starts the child under an unprivileged
     uid and gid. It passes the device on standard input; in lab mode it
     also follows 5.11. Then it drops its own copy of the descriptor;
   - Without 5.11's times it waits for child exit. In a timed run it
     checks exit without blocking and watches the mark (point 6). For
     failed startup or exit observed before point 6 begins, it runs
     `umount`, then `umount -l` on failure or timeout.
     Allow up to 10 awake seconds per attempt. The lab end caps timely
     detach proof. After that end, ordinary cleanup uses its own bounds
     (5.11). A timeout fails the run (status 1) even if a later detach
     succeeds. Name the unreaped command and leave reaping to the fixture.
     A late observed exit fails the run. Report “cut off” for a child process abort or for
     point 6.
2. **The child** serves `[OWN]`. First it looks at its own ids, groups and
   capabilities, and ends if any privilege is left. In the lab it validates the
   handoff and starts its watchers before serving (5.11). The serving
   clock must obtain a valid startup sample (C37.5). The independent
   helper and cutoff retain their own timing. The child makes the start's
   calls (5.6, point 1), with one deadline of 20 s for all, capped in the lab
   by 5.11, and only then receives from the device. If the start fails, it
   ends. The helper and, in model mode, the model servers are in this process.
3. **The fixture** of a test bounds the whole case from outside `[OWN]`. A
   child that was not reaped, or a mount that was not detached, is a failed
   test. That everything ends is claimed only for a kernel where the tests
   showed it.
4. **What ends the loop** (F47, F59, F96 and F97):
   - receive returns the end of the device, which is a length of 0 or
     `ENODEV` (seams 5.7a, point 5; aborting the device connection looks
     like unmount, so both count as the end of the device), or a receive
     error. `EINTR` retries. An idle-service `WouldBlock` means no request
     (5.5, point 5);
   - DESTROY, or an INIT that is refused. The reply that only names our major
     version refuses nothing: another INIT follows;
   - a write that was not accepted;
   - the owner's refusal because the policy no longer permits a connection,
     the silent mount exhausts its count, period or network generation, or
     Closing fails. The request in hand gets `Stale` `[ADR 0015, point 2: Firm]`;
   - a driver that reports more entries than the page had (A7);
   - the in-process test stop (5.5, point 5);
   - the wait reports a wait failure (seams 5.7a, point 6);
   - a terminal stop (5.10, point 3), or the process cutoff (5.11).
5. **Order at stop** `[OWN]` (F48, F59, F96 and F97). The process cutoff
   takes precedence (5.11, point 5), then a terminal stop. Every other end
   in point 4 is an **ordinary stop**. `check` is the last place a claimed
   reply sees a stop. Write it without asking again. Ask `stopped` before
   a write without a claim and after every write (5.5, point 5).
   Settle the write before acting on a stop found after it.
   The last check can itself find the owner's refusal (5.2, point 7).
   That refusal takes the stop path for its `Stale` reply.

   1. Take no further request and send no packet, including ACKs and
      callback replies. In this section's lab and model modes, arm the
      helper as in 5.3, point 4.
   2. Shut down the owner. Enter Closing if Open, revoke permits, purge
      calls and queued replies, and close the socket (seams 5.4, point 5)
      `[ADR 0015, points 2 and 5: Firm]`.
   3. At a terminal stop discard the held reply and write nothing. At an
      ordinary stop finish a received forget or release as usual. If the
      device is usable, write at most once: the reply owed for DESTROY,
      refused INIT or release, or, for another request in hand, `Stale`
      if the owner's refusal of point 4 ended the loop, otherwise
      `Interrupted`. Drop that request's held answer. Its deadline error
      takes precedence (5.2, point 7.2). Use the check already made if
      the last check found the refusal. Never retry an uncertain write.
   4. Release handles and node holds. In this section's lab and model modes,
      close the device and end the child. The personal worker drops its clone.
      Its exit closes the inherited fd. Success needs DESTROY or device end,
      no earlier stop, Closing without veto or terminal fault, and all writes
      accepted. `DirectEnded` carries the `Stopped` cause and the write result
      (5.5). The parent sees the child's exit status. Personal detach uses 5.4a,
      point 6. The lab and model parent uses points 1 and 6 and reports other
      child ends as failures (5.11, point 5).

6. **Detach from outside** `[OWN; ADR 0004 O24.1: Firm; L7: Working]`.
   The parent checks the lab sending mark itself on the boot clock
   (5.11). A model run under 5.11 uses its own mark. A run without
   5.11's times has no mark in the parent: the fixture ends the case at
   its outside deadline, and point 6 does not run. The helper can cut off
   earlier; a held write can keep the child present until the mark.
   - At the mark, or if the parent's boot-clock sample fails or is doubtful,
     if the child is still present, request SIGKILL with `Child::kill`,
     then force detach without waiting for it.
     Once termination takes effect, a late write return cannot run child
     code. A kill request alone does not establish when that happens (Q1).
   - Check the original mount ID at the target path in the private mount
     table. Refuse a different or ambiguous target. Only the parent and
     fixture change mounts there; the fixture changes none between this
     check and `umount --force --lazy` by path. Leave other mounts alone
     (F98d).
   - After starting detach, wait for confirmation only while samples
     succeed and for at most 10 awake seconds from the trigger. Cap the
     wait by the lab end only with valid boot time before that end.
     A successful sample with boot doubt drops only that cap.
   - Report at confirmation, refusal or the bound. If a sample or wait
     fails, check once without blocking for exit of the detach command
     and child. If failure triggered cutoff, request kill and start
     detach before that check. Report at once after the check.
     Always return status 1, “cut off”. Say if detach is unconfirmed.
     Name any command or child left for the fixture to reap.
   - #554 used a direct forced detach with the server alive and unsignalled.
     While its writer was held, a direct reader got `ECONNABORTED`; a
     later read got `ENOTCONN`, both without bytes (FM23–FM25). Whether
     this command makes the same call, and what happens after a kill
     request or server exit, need F98 measurements.
   - E72 documents direct-I/O reads bypassing the page cache. This mount
     does not enable direct-I/O shared mappings (L4.2). Zero attribute lifetime
     alone left FM26's buffered page readable through the old descriptor
     and shared mapping. #554 did not measure cached pages under direct
     I/O or after server exit (Q2–Q3). Bytes already copied stay with the
     caller.

**OBSERVED (B11).** In the cutoff run the process ended by itself near
the sending mark, before the independent cut. The mount was gone when
checked. The first read failure was `ETIMEDOUT` at the 50 ms send margin.
See the [run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).

### 5.4a The personal mount's stop interface

1. **Evidence.** With a live, unsignalled worker, forced lazy detach and
   control-file abort freed the waiting direct reader with `ECONNABORTED`.
   A later direct read got `ENOTCONN`. The held reply writer stayed blocked.
   Buffered data could survive [FM23–FM26, fuse-codec.md §12.1: OBSERVED].
   Neither kill before detach nor lazy detach without force was tested on
   the hosted kernels in #554. In P1, SIGKILL left a notice held. Forced
   lazy detach freed it. Draining first left a race [P1 §12.1: OBSERVED].

2. **Roles** [OWN]. Only the waiting root launcher mounts, signals its
   unreaped worker or detaches. It opens the device nonblocking, starts
   only the worker, waits for ready and verifies the mount. The worker
   starts no process or program and writes only control octets to stdout.
   It receives only the device, control peer and stderr, drops supplementary
   groups, takes the invoking IDs, clears capabilities and verifies
   no-new-privileges before reading settings, control or request data, and
   before ready. Set and read back the invoking `user_id`
   and `group_id`, `nosuid,nodev` and absence of `allow_other`. Prove path
   denial in 10.5. The parent closes the worker's peer after spawn and its
   device copy before serve. It reads no settings, device data or network traffic.
   Output cannot delay the cut. Only SIGINT, SIGTERM or SIGHUP sent to the
   launcher request stop (ADR 0020 decision 4). Its launcher specification
   qualifies the handler-free wait and sudo relay under kernel signal permissions.

3. **Detach authority** [OWN]. Use the host's mount namespace so policy
   directories stay visible (ADR 0020 decision 2). Require private
   mounts from root through target, with no propagation either way. The
   disposable fixture alone controls that system's namespace, makes propagation
   private before launch and permits no other changes through detach. Keep the checked
   target, lock, namespace identity and mount ID. Check identity at every
   progress check. Failure or unreadability cuts the run. Before detach require
   the recorded mount to be topmost at the target, with no ancestor
   overmount. Follow no link. If initial read-back fails, only sole fixture
   control and the checked empty target authorize detach without a mount ID.
   Contradictory evidence bars it. Ordinary hosts lack this authority (Q9).
   If an identified mount disappears without our detach,
   end the worker and report failure. Its device descriptor can keep the
   connection alive. Absence does not confirm connection end. If a later
   check cannot prove the target, leave it alone and report uncertainty.
   A second privileged administrator acting against the launcher is outside
   the guarantee.

4. **Control** [OWN]. The parent keeps its Unix stream nonblocking.
   After sending ready the worker waits on its own blocking end for one
   octet, serve, for at most 41 awake s from ready. Use the time left as
   the read timeout, including on retry. Check the deadline on return.
   Failed sampling, expiry, timeout, EOF, a wrong octet or a failed mode
   or timeout change fails launch. On serve clear the timeout and restore
   nonblocking mode before the next step.

   | Octet | Sender | Valid phase | Receiver action |
   |---|---|---|---|
   | `0x01` ready | Worker | Once, after launch checks and settings | Parent may mount |
   | `0x02` serve | Parent | Once, after verified mount and device handoff | Worker runs startup calls and then receives INIT (5.4, point 2) |
   | `0x03` check | Parent | First after serve, then one outstanding | Worker holds the first until INIT settles. Later answers are due in the current step, or after the no-send drain (point 7) |
   | `0x04` answer | Worker | For one outstanding check | Parent accepts before expiry. During grace discard one answer if a check was outstanding when stop was sent |
   | `0x05` stop | Parent | Once during healthy service. Worker accepts it only after sending the first answer | Ordinary stop under 5.4, point 5 |

   A full, short or interrupted write fails control. On either end,
   allow one retry after an interrupted read per step or serve wait.
   A second interruption fails control. Never renew the deadline.
   Read nonblocking one octet at a time to `WouldBlock`. Stop at the first
   octet forbidden by the saved phase, including a duplicate. Read at most
   two octets per parent step and four per worker step. Reaching either cap,
   a forbidden octet, EOF, control `POLLERR`, `POLLNVAL`, hangup or other
   I/O failure takes the wait failure of 5.4, points 4–5. Failure wins over
   stop, and both suppress a pending answer. An interrupted idle wait follows seams 5.7a.

5. **Time** [OWN]. Use awake seconds below. Recheck the parent at intervals
   of at most 0.25 s, including scheduling and identity checks. After
   ready, enter mount without waiting. Check for a cut before mount and
   before serve. On EOF or exit before mount, including after the worker's
   serve backstop, use ready-wait cleanup. Only the startup deadline governs
   the first check. Send again 1 s after accepting an answer. From the second check,
   allow 10 s from send, using 5.3, point 4's local-work allowance (Q10).
   The 10 s cut covers identity, kill request, caller failure and detach
   confirmation, as applicable. Reap within it or report unconfirmed.

   | Phase | Clock starts | Parts (s) | Sum (s) | Bound (s) |
   |---|---|---|---:|---:|
   | Ready wait | Spawn returns | 41 ready wait + 0.25 observe + 10 cut, no mount | 51.25 | 57 |
   | Stop before mount | Stop requested | 0.25 observe + 10 cancel and reap check, no mount | 10.25 | 12 |
   | Mount startup | Entry to mount | Startup deadline 41 (10 mount, read-back and serve + 20 startup calls counted on boot + 10 INIT and answer + 0.25 observe = 40.25) + 0.25 observe expiry + 10 cut | 51.25 | 57 |
   | Stall or death during healthy service | Progress ceases | 0.25 observe prior answer + 1 cadence + 0.25 send + 10 answer limit + 0.25 observe expiry + 10 cut (+ 1 grace for a stop sent before check expiry) | 21.75 (22.75 with grace) | 25 |
   | Stop request during mount startup | Stop requested | Up to 10 in mount and read-back + 0.25 observe + 10 cut | 20.25 | 23 |
   | Stop request during healthy service | Stop requested | 0.25 observe and send + 1 grace + 0.25 observe expiry + 10 cut | 11.5 | 13 |

   These are qualification targets (Q10). No row bounds a held parent. Worker
   clock and wait rules are in 5.10, point 3 and seams 5.7a.

6. **End** [OWN]. A due cut wins over stop, ready or an answer. Otherwise handle
   stop first. Cancel before mount, kill if live and check reap within the
   cut budget. Only a delivered stop with healthy checks gets grace.
   Checks are healthy after the first accepted answer, with no expiry
   or control failure. Sending stop cancels the check deadline. End grace
   on a second answer, exit, control or identity failure, clock fault or
   grace expiry. The parent sends no control in grace or cut. Ignore further
   stop signals in both, and control during the cut. Close any parent device copy.
   Request SIGKILL of the live unreaped worker, then detach with
   `umount2(target, MNT_FORCE | MNT_DETACH | UMOUNT_NOFOLLOW)` on the
   fixture-controlled disposable system. Detach even after a clean exit if
   the mount remains. Do not wait for reap, a reply write, a notice or an
   open holder before detaching.
   The timed lab parent already requests kill before starting detach and
   starts detach without waiting for reap (5.4, point 6).
   If a parent sample fails or raises new monotonic doubt before or during
   the cut, request SIGKILL of the live unreaped worker and attempt any
   authorized detach if those steps have not been taken, then check once
   without blocking for worker exit and report at once, marking time and
   any unproved detach or reap unconfirmed.
   The parent reports detach and reap separately. The independent observer
   records caller failure separately from detach and reap (10.5). Detach
   alone proves neither caller failure nor purge. A late or unconfirmed
   end is failure.
   Never remount or resume this run. A control-file abort needs a separate
   decision and proved connection identity (Q9) [E72, Control filesystem:
   CONFIRMED for caller failure]. An abort alone proves no purge.

   During grace an owed request can get the stop error of 5.4, point 5.
   Others may wait until device end or the cut. Still-waiting and later
   old direct I/O must fail without bytes by the applicable cut bound. A
   path lookup after detach can reach the local directory. Passed descriptors and
   working directories keep only their old binding. Q2–Q3 gate cached
   data and mappings. Session end retires the grant under C18.7 (Q7).
   On parent loss the worker fences on EOF before or after serve if it can
   run. If the worker is held, the fixture ends the mount and holders.
   EOF alone gives no bound in that case. Q10 gates ordinary use.

7. **Service loop** [OWN]. Supply one nonwaiting step for control I/O to the
   owner and driver. It drains control, sends a due answer and returns
   go on, stop or failure. Only the serving loop answers. Skip the step
   while stopping or once the turn finds a terminal stop or an expired
   startup or request deadline. Precedence follows 5.4, point 5 and 5.10,
   point 3. On one personal wait return, after seams 5.7a, point 2's
   clock checks, take a wait failure of the device or, where the wait
   includes it, of the UDP socket before the control step. It puts the
   loop into stopping, so the control step is skipped: no answer is sent
   and a stop in the same return does not replace the failure (point 4).
   Run it:

   - after the mode switch and before startup calls;
   - on idle and live-call turns, using the waits in seams 5.7a;
   - after the checks in each 5.10, point 5 batch. In 5.2, point 7.1's
     no-send drain hold any answer for the next eligible step outside it;
   - before packet hand-off, the claim sample or local dispatch (5.5, point 5);
   - when the kernel accepts the whole negotiated INIT reply. A major-only
     reply leaves the first check pending.

   Follow 5.2, points 7–9 for device writes. Keep reply buffers independent
   of FUSE pages (Q1). This profile sends no notices.

8. **OS operations** [ADR 0005, points 2 and 7: Firm].

   | Operation | ADR 0005 row or route |
   |---|---|
   | `clock_gettime` for awake and boot, wall sample | 1 for the monotonic pair. Safe standard library for wall |
   | `syscall(SYS_getrandom)`, dump controls | 8, 11 |
   | FUSE `mount` | 15, personal profile. Use the invoking IDs and `nosuid,nodev`, without `allow_other`. Qualify options and read-back |
   | Role IDs, `syscall(SYS_capset)`, `syscall(SYS_capget)` | 25 and 26 for the private A6 supervisor and launcher. For the personal worker, ADR 0020 decision 4 requires an accepted amendment to ADRs 0004 and 0005 and implementation of both rows, or another approved route |
   | `poll` for live handed UDP, and device/UDP/control/optional network-change readiness | 30 for live UDP only. 31 with its admitted roles and bounds. Qualify the control peer in the stop slot |
   | Model device/control wait without UDP | missing: needs an approved two-descriptor route. Keep the in-process model free of network sockets |
   | Metadata and mountinfo, file I/O and close, std file lock, socket pair, stream mode and read timeout, spawn, process group, child wait and kill, timed pause | Safe standard library, no new row. Qualify timeout, close-on-exec and closed-peer errors |
   | Checked opens including `openat` and no-follow, directory and nonblocking flags, no-new-privileges `prctl`, signal mask and handler-free wait | missing: needs a row for each direct call outside safe routes |
   | `umount2` with all three flags | missing: needs an approved site. Verify private propagation in this interface. Q9 owns any later identity route. Refuse unqualified paths or writes (ADR 0020 decision 4) |

### 5.5 What the driver must offer

1. **A second entry point** `[OWN]`, here `serve_direct`, runs the loop of 5.2
   on the caller's thread. Today's `serve` runs two threads around a `Core`
   that answers later (INSPECTED, 2026-12-26). `serve_direct` reuses the
   codec's session, the refusals, the conversions, the encoding and the error
   numbers. Unlike `serve` it ends after `ENOENT`, and accepts every request id
   that the codec accepts. The stop-path change makes it report the stop
   cause, whether Closing was clean and whether every write was accepted.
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
       /// After a successful page answer and fit, before encoding.
       fn directory_kinds(&mut self, fitted: usize) -> Result<Vec<Option<NodeKind>>, VfsError>;
       /// 5.2, point 7: once before claiming an encoded reply for a request
       /// that `arrive` took. `Held` is `Answer`, the one of `answer`, or
       /// `Error`, one in its place. Ok claims the held reply or a replacement
       /// error. Err gives the stop cause before a write can begin.
       fn check(&mut self, held: Held) -> Result<Option<VfsError>, StopCause>;
       /// Once after each `answer`: what became of it.
       fn settle(&mut self, reply: Settled);
       fn forget(&mut self, node: NodeId, count: u64);
       fn release(&mut self, kind: HandleKind, node: NodeId, handle: &HandleCap)
           -> Result<(), VfsError>;
       /// Last for every request, also a failed one or one without a reply.
       /// Empties the caller's slot. Gives the cause if the loop must stop.
       fn end(&mut self) -> LoopStep;
       /// One owner step while no request is in hand (seams 5.7a).
       fn idle(&mut self, probe: IdleProbe) -> LoopStep;
       /// Bounded, non-waiting owner turn before local work.
       fn turn(&mut self) -> LoopStep;
       fn stopped(&self) -> Option<StopCause>;
       fn stop(&mut self, cause: StopCause) -> Stopped;
   }
   ```

   ```rust
   pub enum IdleProbe { First, Empty, Interrupted }
   pub enum LoopStep { Continue, Stop(StopCause) }
   pub enum StopCause {
       DeviceEnd, ReceiveError, Destroy, RefusedInit, UnacceptedWrite,
       OwnerRefusal, DriverFailure, Signal, WaitFailure,
       ClockFailed, CountExhausted, PeriodExhausted, NetworkExhausted, Rebind,
   }
   pub struct Stopped {
       pub cause: StopCause,
       pub closing_clean: bool,
       pub error: Option<VfsError>,
   }
   ```

   ```rust
   pub struct DirectEnded {
       pub offered: Option<InitRequest>,
       pub negotiated: Option<Negotiated>,
       pub stopped: Stopped,
       pub writes_accepted: bool,
   }
   pub fn serve_direct(
       device: &(impl Device + ?Sized),
       core: &mut (impl DirectCore + ?Sized),
       binding: BindingId,
   ) -> Result<DirectEnded, DriverError>;
   ```

   `DriverFailure` includes A7. Setup failures return `DriverError`.
   The process cutoff exits outside the interface (5.11).

   `Direct` has one variant for each operation of 5.8. Those on a handle
   carry the capability and the node of the request header. `Settled` is
   "accepted, with n entries" (n counts for a page only, and is the number
   of records encoded) or "not
   accepted". What the driver answers without `answer` is not settled.
   After `answer` gives a page, the driver borrows its READDIR token to
   find the fit (fuse-codec.md, 5.5, point 12). For a nonempty fit the
   driver calls `directory_kinds` once with that prefix length. The core matches it
   to the current held page and returns exactly that many optional kinds
   in entry order (5.9). In the lab trial of ADR 0019, the core returns
   unknown kinds for a local kept page without a kind RPC. In the combined
   build apply 5.9, point 9 to local kept pages as well.
   An absent result for an entry is `None`. Optional
   RPC failures produce unknown kinds; the normal last check still
   decides whether the page can go out. An absent held page, repeat
   call, zero or too-large prefix is `Protocol` before any kind call.
   The driver treats an impossible result length as `Protocol` too.
   It edits just the kinds of the fitting entries, then passes the page
   to the ordinary encoder. A fit that encodes no entries follows the
   codec's empty reply rule without asking for kinds. An error in place
   of the answer follows 5.2, point 7. Call `check` only after encoding,
   then write, settle and end in the usual order, subject to point 5's
   stop check. The lab cutoff is outside this entry point and trait (5.11).

   **Lab trial of ADR 0019.** On a kept-proof fence refusal inside
   `answer`, discard the candidate unaccepted and release its
   reservations before one fresh attempt. Keep the original arrival,
   deadline, attestation and reply slot. A new Start draws a new mark.
   A continuation keeps its live cookie and pin. Stop, cutoff and a
   checked incarnation difference exclude retry.
   Only the returned completion reaches fit, kinds and encoding.
   Use the `Held` and `check` rules above. A fence refusal first found
   by `check` claims an error with `Ok(Some(error))` if the loop can
   continue. A stop gives `Err(cause)` and takes 5.4, point 5's stop
   path. Settle a replaced or discarded answer unaccepted.
   The combined build applies this retry to a kept LOOKUP as well.
   Discard the failed attempt's evidence and reservations before retry.
   Retry uses a fresh parent or whole page and its own tickets, under
   the original request deadline and any route dependency already
   borrowed by the request. A route end that has been reached gives
   `Stale` under §5.6 point 9. A new route cannot extend that end.
3. **The driver's own handle map** (handle number to kind and capability)
   follows 5.2: room before the write, the entry after it, and out again only
   when `release` said yes. A release of the other kind gets `ESTALE`, and
   neither map nor core changes `[OWN]`.
4. **READDIR with a size below 280 bytes,** the largest single record, gets
   `EINVAL` before the core is asked `[OWN]`. So a reply is empty only at the
   end of a listing.
5. **Idle and stop entry points** `[OWN]`. For idle service (F93 and F94),
   the parent opens the device with `O_NONBLOCK` (seams 5.7a, point 5).
   `WouldBlock` means no request. After the first receive, `idle` stays
   inside through quiet timeouts and socket-only turns. It returns
   `Continue` only for the first receive or a device readiness, error
   or hangup hint. It permits one receive (seams 5.7a, point 6).
   On `WouldBlock` or `EINTR`,
   call `idle` again with `Empty` or `Interrupted`. With idle service,
   call `turn` before a local reply's last check, or its write if it
   has no last check, and before dispatch of a no-reply frame. A
   frame that stops the loop goes straight to the stop path.

   Only the owner behind `DirectCore` holds the stop watch. Only tests
   fire the stop signal in this build (seams 5.7a, point 6). No source
   in this build raises a need to rebind.

   Work calls record any stop they see before returning. `stopped`
   reads that cause and the latch. `check`, `stopped` and `stop` use
   5.4, point 5's precedence. Keep the first cause at equal rank.
   The driver uses these results in the order of 5.4, point 5.
   For any stop, including one the driver sees first, call
   `Device::stopping(&self)` before the first `stop`. The hook does
   nothing by default. The mount program arms the helper anew there.
   `stop` takes steps 1 and 2 of 5.4, point 5, once. A second call
   changes nothing and returns the same `Stopped`. Its cause includes
   a terminal fault found during `stop`. After closing the socket the
   core selects any error owed in step 3's order. For a terminal stop
   it supplies none. `check-deps`'s layer rule (`LAYER_MAY_USE`) keeps
   `ironafs-time` out of `ironafs-fuse`'s dependencies.

### 5.6 Where the volume is

1. **The start** `[OWN]`. With one name the child asks for the volume's
   location and fetches the status of its root (vnode 1, uniquifier 1), which
   must be a directory. Only the root's `FileId` stays; its volume id is the
   entry's read/write id. With two names, qualify the binding name and
   then the second name under the one startup deadline (5.4), in the order
   of point 2. Only then fetch the binding root's status and then the second
   root's status. Use step 5 of 5.8, point 10 for the new-root status
   checks. Stop at the first refusal. Before attaching, drain and claim the
   startup deadline with both locations' and both roots' tickets still held.
   Keep only the first root's `FileId` and the configured names.
   Discard both location answers and the second root's identity. A qualified
   replacement of the second volume before its first crossing can be entered.
2. **Every server-backed request qualifies its route** `[OWN]`. Apply
   point 9 in the route trial. For the binding name and each reached
   second name, apply the recorded-id, distinct-id and matching-UUID
   checks below and point 5 to a borrowed pair or fresh replies before
   replay or any file call through that name.

   With one name use the configured name. In the route trial apply point
   5 at the entry check. A known read/write id (point 4) must match the
   binding root and any node or handle at hand. A mismatch gives `Stale`.
   Stop at an entry refusal before site refusal or 533. The node does not
   change. Outside the route trial use point 5 for handle operations and
   every listing-trial request.

   In two-volume mode qualify the binding name before replay. During a
   request qualify the second name only at step 5 of the first edge that
   selects it (5.8, point 10). Qualify each reached name once per request.
   Stop at the first failure in this order:

   1. For fresh qualification, fetch and decode one entry by exact
      configured name. A failed call ends qualification with its settled
      error (point 6).
   2. For a handle use or in the route trial, apply point 5 to the entry.
      Then check a known read/write id against every recorded identity
      for the name in the binding root, node or handle, and chain. For the
      second name, require its known id to differ from the binding name's.
      A mismatch or duplicate gives `Stale`.
   3. Require a known read/write id, all three known values for an open
      or handle use (point 4), and a usable read/write site. Missing
      evidence gives `Offline`. For the second name, then require the
      site's qualified UUID to match the binding name's, else `Stale`.
   4. For fresh qualification, look up the address using the entry's site
      and UUID. A failed call ends qualification with its settled error
      (point 6). Check the fixed peer from the accepted reply and configured
      port. No usable address or a disallowed peer gives `Offline`. In the
      two-volume case configure exactly one file-service address and one
      port and qualify both names against that peer.

   Before first file contact register callbacks and record the peer as in
   callbacks.md, 5.1.1. Both send guards still apply (5.10 and 5.11).
3. **How C33, point 7, is read here** `[ADR 0004 C33.7: Working]`. Outside the
   route trial the lifetime of a location used to choose a server is zero.
   In the lab trial of ADR 0019, a location pair also supplies retained
   proof under 5.2.
   **Nothing is tried again after a server's refusal,** also with time left:
   no abort code has an established meaning yet (vl-fs-read.md, Q1, row 9), and
   each new try would hold up all other programs. The route trial keeps
   pairs under point 9 and omits C33.7's refresh on “moved” or “offline”.
4. **An open notes three values** `[ADR 0004 C13.1: Firm; ADR 0016, point 1:
   Firm]` from its own entry or a pair borrowed under point 9. It fails
   without all three.
   In the lab crossing it takes these from each distinct volume on the
   chain, including the binding volume. A value can be known only from a
   reply that the decoder accepted as a whole.
   It refuses one with a bad frame or name, a read/write id of 2³¹ or more, or
   a malformed identity in any row in use, whatever the site flags say. Of an
   accepted reply `[OWN]`:

   | Value | Known if | A difference means |
   |---|---|---|
   | the read/write volume id | not 0 | the name stands for another volume |
   | the read-only volume id, which does not say that such a version exists | not 0, and below 2³¹ | the volume was made anew |
   | the server's identity, from the row with flag 0x14 | the entry has one of the layouts that vl-fs-read.md, 5.4, point 11, qualifies for the read/write version | the volume moved, or was restored elsewhere |
5. **Every later operation of the handle compares them** `[ADR 0016, point 1:
   Firm]` with its own entry or a pair borrowed under point 9: each read,
   each page, the empty last one too, and attributes through the handle.
   All known values are compared before any error about the site or the
   address is given. **One difference decides:**
   the answer is `Stale` and the handle is finished at once, for good, with all
   its cookies. This does not wait for the write, since it only takes away.
   Other handles and the node are not touched `[ADR 0004 C24.3: Firm]`, and the
   file can be opened anew. Another address of the same server is no
   incarnation difference, but the two-volume case still needs the fixed
   peer. Compare each name with the handle's values for it. A known
   difference decides even if another value is missing or the route would
   be unusable. Keep the deciding ticket or pair for the last check. A
   binding-name refusal stops before replay. A refusal during replay before
   the second name is reached leaves that name unexamined. A second-name
   difference or other checked location refusal needs the selecting edge's
   proof (5.2, point 7).

   **Idle service outside the listing trial.** Compare the entry with
   this request's earlier checked evidence and the handle's open evidence
   for the name. Outside the route trial require a qualified entry. Use
   [volume-incarnation.md](volume-incarnation.md), 5.4, point 3 and
   5.6's T1 to T4, only for values that both observations establish.
   After checking the entry's ticket or the borrowed pair, raise the
   run-wide count once for any known difference before using the new
   location, including when the request will fail. A change of address
   for the same site, ranking alone, a failed lookup and a missing value
   supply no difference.
   Handle retirement is as above.

   **Lab trial of ADR 0019** `[ADR 0019, point 2: Firm]`. Keep one
   fixed location record: the 197 raw words after the name (w65 to w261)
   from an accepted, ticket-checked entry. Only the layouts that [VL/FS §5.4 point 11](vl-fs-read.md#54-decoding)
   qualifies for read/write can start it. Their selected site carries
   no release flag. Without the record, answer fresh and keep neither
   images nor eligible opens. Drop it when the last image is freed and
   the last eligible open record is released
   ([cache §5.6.1](cache.md#561-state-and-room), point 2), or at request
   end if neither was kept. See B12 for observed stability.

   Before any missing-value, site or address refusal, compare every
   accepted, ticket-checked entry with the record word for word,
   including entries in other layouts. Separately compare all known
   values from point 4 with all live handle copies and earlier checked
   entries of the request. Neither comparison depends on count or period.

   Any differing word, any difference with a handle's copy or an earlier
   entry, T7 or T8, including point 2's read/write id mismatch, advances
   the run-wide count once. In place of the base rule that other handles
   are not touched, discard the
   record and all images and finish every handle and snapshot before
   replying. The finder gives `Stale` without retry. Preserve release
   cleanup. Only a later request's own entry can start a new record.
6. **Missing evidence** `[ADR 0016, point 1: Firm]` is neither a match nor a
   difference: a lookup that failed or was refused, a value that is not known,
   no usable site or address. It fails the operation and finishes nothing. The
   error is `Offline`, or what vl-fs-read.md gives for a failed call. Once rows
   R17 and R18 of its 5.9 are established, both are `Offline` here, never
   `NotFound`: a missing volume is not a missing file `[OWN]`.

   In two-volume mode settle an entry or address call before considering
   any of its values. Use 5.10, point 2 for the link and 5.8, point 9 for
   the call error. A malformed reply, an unmapped abort or a timeout
   supplies only the generic call failure, even at the target. Do not
   continue replay or try another location call after it.
7. **Location tickets** `[OWN]`. The entry call and the address call each need
   one, taken at hand-off: owner, connection, call, permit, deadline and its
   doubt. They carry no suspect count or period, since a file server's break
   says nothing about them. In the listing and combined trials, a pair
   that can support an image or open also carries count and period. Take both at
   its 527's guarded first hand-off. On `WouldBlock` take them afresh
   on the next attempt, with the same guards as for a first send.
   Keep the handed values through retransmission. Compare them at
   533, before each later send and use, and at installation and
   claim. A changed pair supplies no retained directory proof. The address call
   names the entry call it was planned from. Its reply must repeat the
   server identity it asked for. The last check also requires that
   - the entry's volume is that of the `FileId` used in every file server call;
   - every file server call went to the address from this request's own
     location calls or its pair borrowed under point 9.

   For two volumes bind each entry ticket to the exact configured name,
   decoded read/write id and UUID. Bind each address ticket to that name,
   id, UUID, entry call and returned peer. Verify all applicable identity
   matches and the fixed peer for each qualified name, and recheck the
   two-name relation in point 2. For a checked refusal verify the mismatch,
   missing value or unusable route from the accepted replies that decide it.
   Duplicate ids, different qualified UUIDs for the two names or a mismatch
   with a recorded id give `Stale` (`ESTALE`).
   An unavailable site or disallowed peer gives `Offline` (`ENETDOWN`).
   The address reply supplies only the address. The fixed port comes from
   configuration. A reply with a UUID other than the one its address call
   asked for is invalid (vl-fs-read.md, 5.4, point 13). Malformed replies
   and unmapped aborts use the generic call failure (5.8, point 9).
8. **What is not seen** `[OWN]`: a move or restore between lookup and open; a
   restore in place under an open handle, which changes none of the three
   values; a move there and back between two uses; replies forged on the path.

9. **Route trial** `[ADR 0021, points 1–4]`. Keep no startup pair. At point
   2 borrow a live pair for the exact name or use fresh tickets. A pair
   with less than 3 s left at selection is a miss `[OWN]`. An identity
   refusal under point 2 or 5 bars admission. A handle difference leaves
   a valid borrowed pair in place. Keep only a checked ticket pair with
   all open values, a qualified read/write layout, no release flag and a
   live file link to the qualified peer ([cache §5.5a](cache.md#55a-kept-volume-routes)).

   - **Bound.** Before each later hand-off, use and claim, check the slot,
     reader, binding, name, generations, clock, links and permits. Match
     volume, site and peer under point 7. Cap every later call, including
     the second name's location calls, and all proof at the earliest borrowed
     end. That bound alone gives `Stale` at required calls, use or claim.
     An earlier deadline or stop decides first. Shorten kind work under
     5.9 point 9. Keep published identities and rights ceilings. Never
     attach fresh proof to earlier file replies.
   - **Early end.** Observed network or endpoint change, clock fault or
     doubt change, loss of either link or permit, Closing or stop ends the
     pair. Fence network changes even between 527 and 533.
   - **Count and period.** Break, reset, loss report or socket gap can
     defeat file tickets alone (callbacks §5.1.1, 5.2 point 7). A period
     change ends the file admission and link.
   - **File failure.** No location evidence or call. A matched abort keeps
     its link and pair. Loss or malformed reply retires the file link under
     5.10 point 2 and ends both pairs. The next request asks again.

10. **Combined build** (ADR 0022). Apply point 9 with the
    listing trial's point 5 comparisons before admission. A kept route
    refers to the trial location record checked at qualification. Keep
    that record while its route slot can serve, any image is still held,
    or any eligible open record is held. Without it, retained directory
    work requires its own checked fresh entry. On point 5's checked
    differences, including T7 and T8, end the route pair and bar its
    admission in the finding request. Use point 9 for other route ends
    and file failures.

    Apply [cache §5.2](cache.md#52-caps) at selection, hand-off, after a
    wait, use, installation and claim. Use point 9's deadline and stop
    precedence with the earliest route or retained-proof end for
    dependent calls. Bind a newly admitted pair before installing proof
    that depends on it.

    OPENDIR still asks for its own status. A positive kept LOOKUP
    qualifies its child call under point 9. Below the 3 s threshold,
    qualify afresh while keeping the old dependency and its bound.
    A local page uses its held dependencies.

### 5.7 Nodes and handles

1. **The node table** `[OWN]` maps a `NodeId` to its `FileId`, a count of
   references and the record of point 3. In the one-volume case it maps
   each `FileId` back to its one `NodeId`. In two-volume mode the reverse
   key is that of point 7. Ids come from a counter and are never used twice.
   The generation shown is 0. FORGET subtracts, and at zero the entry goes.
   To subtract more than is there also ends the entry and counts a fault.
   Nothing wraps.
2. **The root** `[OWN]` is node 1 from the start, held by the mount itself. Its
   count starts at 0. A lookup on the empty chain that finds the root's
   `FileId` adds to it like any other, and FORGET lowers it, but the root stays
   at zero. A crossing to the same `FileId` has its own node. To forget
   more than was added counts a fault.
3. **The record of a lookup** `[ADR 0016, point 3: Working]`: which context, at
   which generation, on which binding. It comes with the first reference and is
   compared at each use. The binding root has none, because nobody looked
   it up. In the two-volume case the looked-up identity includes the chain
   of point 7.
4. **What a handle holds** `[ADR 0004 C13.1: Firm; ADR 0016, point 3:
   Working]`, and nothing else: context, generation and binding; its `FileId`,
   `NodeId` and kind; the open mode; the kept right; the location copy, and
   whether it is finished; for a directory the state of 5.9. It works on after
   its node was forgotten, and still names that id. In the two-volume case
   it holds the chain and the open's per-volume values of 5.6. The saved
   node id matches a handle operation or release only. It cannot stand for
   a live node or admit a new open.
   For trial retained proof see [cache §4](cache.md#4-terms).
5. **The kept right** `[ADR 0004 C13.2, C22.2: Firm]` is "list" or "read".
   - **For a directory,** the open's own status must grant listing.
   - **For a file,** a status does not decide reading (vl-fs-read.md, 5.7). The
     open uses its own read proof (5.8, point 3) before giving a handle.
     A successful proof shows the server permitted this caller's fetch
     for the planned file at that moment.

   The kept right only narrows: reading and listing need it and the server's
   grant for this very request. In the lab trial of ADR 0019, a local
   kept page takes its grants from the retained proof checked in 5.2.
   A right that was lost is refused at the next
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
7. **Crossing chains** `[ADR 0016, point 3: Working]`. The binding root
   starts with an empty chain. Each crossing adds one record with its own
   id, its prefix chain id, holding-directory file id, component name,
   mount-point file id, target name and expected root file id. Reuse an
   identical live record under the same prefix. In the two-volume case
   the reverse node key is (chain id, file id). Each live node, usable
   handle and child record holds one user of its nonempty chain or prefix.
   Count a node once, whatever its lookup count. A reservation becomes a
   user only on an accepted write. FORGET at zero removes the node and its
   reverse entry at once and drops its user. A new lookup then gets a new
   node id. Finishing or releasing a handle drops its user once. A finished
   handle keeps only what release needs. The last user frees the record
   and drops its prefix user, up to the empty chain. Chain ids are never
   reissued within a run. A handle can replay by file id after FORGET of
   its own node, the holder or the crossed root. FORGET, RELEASE and other
   local refusals make no server calls.
8. **Linux entrances** `[OWN]`. All entrances and their descendants share
   one device. Use the node id as the attribute inode number. Distinct
   live entrances of the same file have distinct ids and inode numbers.
   Linux keeps the parent of each directory in its own name tree. The core
   accepts no `..` lookup and follows neither stored dot entry. `find -xdev`
   crosses. READDIR's display numbers have the rule of 5.9, point 9.

### 5.8 Operations

1. **What each one fetches** `[OWN]`, after location qualification and any
   replay (point 10):

   | Operation | Fetched, in this order | Needed right | Answer |
   |---|---|---|---|
   | `lookup` | the parent's status and whole contents; then the child's status; for a crossing, the rest of point 10 | listing on the parent, and point 10 for a crossing | the child's attributes and one reference, or the target root's under the new chain; `NotFound` if the contents do not hold the name |
   | `get_attributes`, `get_information`, on a node or a handle | the status | the server gave it to this caller | the attributes |
   | `access` | point 4 | point 4 | success, or an error |
   | `open` | the status, then the read proof of point 3 | the server permitted the fetch | one handle |
   | `open_directory` | the status | listing | one handle |
   | `read` | the status, then the checked range fetches of point 3 | the server gave the data | the bytes |
   | `read_link` | the status, then the whole target | lookup (`l`), decided by this caller's fresh fetch (vl-fs-read.md, 5.7) | the exact target octets |
   | `read_directory` | the status, then the whole contents; optional kinds for the page (5.9) | listing | one page (5.9) |

   In the combined build [cache §5.6.4](cache.md#564-kept-name-lookup)
   supplies the checked parent image for an eligible LOOKUP. Use its own
   Lookup grant rather than treating a listing grant as authority.

2. **Listing is granted or it is not** `[ADR 0004 C22.6: Firm]`. A status that
   denies it ends the request with `Access`, and no data call is sent. One that
   leaves it undecided lets the call go out (vl-fs-read.md, 5.7, point 7).
   What counts is the status that came with the contents. In the one-volume
   case, after framing, kind, length and count, require its `Lookup` for a lookup
   or `ReadDirectory` for a page before decoding the contents. Apply point
   7's version check before using the result. An otherwise consistent fetch
   with a denial or missing grant gives `Access`.

   In two-volume mode use the same right on the planning and fetch statuses.
   For a lookup or a page, finish point 7's fetch checks, including the
   version, and point 10's comparison with earlier observations before
   asking for the fetch's grant. A denial or missing
   grant then gives `Access`. Decode only after a grant. Invalid contents
   give checked `Protocol` and require retirement under 5.10, point 2.

   In the combined build, observe a checked planning status under
   [cache §5.6.2](cache.md#562-evidence-and-comparison) before applying
   kind, data bound and grant checks in that order. On revalidation use
   [cache §5.6.3 point 2](cache.md#563-pages) for the version decision.
   For a whole directory fetch apply point 7's framing, count, extent,
   kind and required length checks. Observe a qualified changed kind
   before giving `Stale`. For a structurally agreeing fetch, apply the
   cache comparisons and any required retirement before deciding the
   grant. Require the requested operation's grant, then version
   agreement, then decode the directory.
3. **Reading** `[ADR 0004 C46.4: Working]`. Take the file length and
   data version from this READ's own planning status. Clip the count
   to the bytes remaining from the requested offset through the end of
   the file (section 6). For a nonempty result, start at that offset and
   ask for exactly the clipped range, in consecutive calls of up to
   262,144 octets each (vl-fs-read.md, 5.1.4, point 6). Check every
   reply against the planning length and version. Give the bytes only
   after the complete range and the final check have passed. Two READs
   may see two versions, and the kernel may split a program's read
   into several READs `[OWN]`.

   OPEN and a READ of length 0 or starting at or beyond the planning
   end of the file fetch at offset 0 with a wanted count of 1. A reply
   reporting positive length must carry one octet, which is discarded.
   A reply reporting length 0 must carry count 0 and a complete status
   tail. The framing, extent, kind, length, version and final checks
   still apply.
   Every server-backed OPEN and READ needs its own fresh status and
   its own successful data fetch. A refusal of either refuses the
   operation. A successful proof gives OPEN a handle after the final
   check, or gives the READ an empty answer. It supplies no data or
   grant for a later READ (5.7, point 5; vl-fs-read.md, Q3a).

   Files up to 2,147,221,504 octets fit the profile. Every fetch offset
   and its sum with the wanted count are below 2³¹ `[OWN]`.
   The direct reads and proofs observed on the lab server are in Q8.
   See 10.5 for the offset qualification.
4. **Access answers** `[ADR 0004 N28.4, L1.1: Firm]`. After admission
   (5.2, points 1 to 4), take the first matching row `[OWN]`:

   | Mask | Check and answer |
   |---|---|
   | includes write | `ReadOnly` without a server call |
   | includes read, with or without execute | `Access` without a server call |
   | execute alone | fetch status. On a directory require the evaluator's `Operation::Search` grant (vl-fs-read.md, 5.7, point 4). Without a grant, give `Access`. A file or a symbolic link gives `Access` from status alone. A kind-3 object without execute bits gives the refusal of point 5 |
   | empty | fetch status and apply the existence checks of points 5 and 6. Success answers only whether the node exists |

   For both status rows, qualify the location (5.6), replay any crossing
   prefix (point 10), and fetch the named object's own status for this caller.
   The node record supplies identity, never a current kind or right (5.7).
   Check the reply and its extent before using its kind, and apply point 10's
   agreement check in two-volume mode. A crossed entrance whose qualified
   target root is no longer a directory gives `Stale` in replay (point 10,
   step 5). An unknown final kind gives the error of point 5. Execute alone
   adds no data fetch after replay. A call failure keeps its own error
   (point 9).

   Use the read or crossing check of 5.2, point 7 for both successes and
   object refusals. At its last step require the deciding status and
   decision, including the directory grant on a yes. At an entrance the
   status is the final status of the target root, fetched after replay.
   The holder's grant serves the crossing alone.

   A yes to search applies to that request. A working directory can stay
   held by Linux for as long as the process uses it. The mount keeps no
   grant, handle or reference from the access answer. Each later `lookup`
   asks the server again (points 1 and 2). If the server takes away lookup
   permission, a shell stays in its working directory and `pwd` may still
   show its path. A fresh lookup there fails with `EACCES` when the server
   no longer grants it `[OWN]`.

   **Linux mask.** `access(2)` uses the real user and group ids. `F_OK`
   tests existence. A mask of `R_OK`, `W_OK` and `X_OK` checks permissions.
   Every directory in the path prefix must grant search (execute)
   `[E82 DESCRIPTION: CONFIRMED]`. `chdir` gives `EACCES` if a path
   component denies search, and `fchdir` gives it if the directory open on
   the descriptor denies search `[E83 ERRORS: CONFIRMED]`. With the mount
   options of 5.1, FUSE ACCESS carries the permission mask for an access
   check `[E73 FUSE_ACCESS: CONFIRMED]`. The driver takes zero as the empty
   mask, translates the three bits and refuses other bits with `EINVAL`
   before admission `[OWN]`.

   **Calls.** The directory-change tests returned `EACCES`
   `[B10, 12.1: OBSERVED]`. With fresh routes, each execute-only ACCESS that
   reaches the status call costs two location calls for the binding name and
   one final file status call, plus five file calls per replayed edge and two
   location calls on first use of the second name (5.6, point 2 and
   point 10). This is separate from any LOOKUP, attributes or listing calls.
   The empty mask already costs the same. The two local refusals add no
   calls `[OWN]`.
5. **Kinds** `[OWN]`, each from this request's status:
   - `open` of a directory: `IsADirectory`. `open_directory` of a file, or
     `lookup` in one: `NotADirectory`.
   - Wire `file_type` 3 with any execute bit in `mode` is a symbolic link
     from status alone. Without execute bits, well-formed mount-point text
     identifies a mount point. Other text identifies neither kind. In the
     one-volume case both no-execute cases give `NotSupported` without
     fetching or showing the text. In the two-volume case a lookup can
     inspect and follow one under point 10. A crossed entrance whose
     qualified target root is no longer a directory gives `Stale` in
     replay, before this rule. On a node reached without that replay check,
     both status-backed `access` masks give `NotSupported` for kind 3
     without execute bits because status alone cannot identify the kind.
     Other direct uses also refuse it. A saved handle keeps its own kind
     check below. The name still shows in listings. `[OWN]`, with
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
     `[OWN]`. Point 10 narrows the accepted form.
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
     `Protocol`, a `lookup` in it too. Execute-only `access` takes no data
     bound on the final object, including a symbolic link.
   - **symbolic links:** `lookup` of the link as a child and `get_attributes`
     report its qualified length, including zero or a length over 4,095.
     Empty-mask `access` and `read_link` require 1 to 4,095 bytes in the
     status. An out-of-bounds length gives `Protocol` before any data fetch.
7. **A change between the status and the data** `[OWN]` follows the
   fetch checks of vl-fs-read.md, 5.4, point 9. The first failed check
   decides. Every refusal withholds the entire answer.

   | What the data's reply shows, in this order | Answer | Connection (5.10) |
   |---|---|---|
   | invalid framing, a reply above its Rx cap, a count above the plan’s data cap, an unqualified extent, or a count inconsistent with the reply extent and planned w7 | `Protocol` | retired |
   | another kind, including an unknown kind or a link whose execute bits were cleared | `Stale` | retired |
   | another length for a directory or link; a length over 2,147,221,504 for any file; a NUL in a link target | `Protocol` | retired |
   | another otherwise valid length for an exact file range or read proof at any planning length; another version, for any object | `Stale` | kept |

   A reply with count equal to the planned w7 can be consistent with
   its own greater length. A wrong kind in that reply wins over the
   planning length disagreement. A count above the planned data cap
   or inconsistent with the reply's own extent still wins over kind.

   Mount text uses the check order of vl-fs-read.md, 5.4, point 9. A
   different execute class is a kind change. After the wire and version
   checks and point 10's comparison with earlier observations, check the
   text reply's own access decision before inspecting its bytes for NUL
   or selecting a name. A denial gives `Access` and keeps the link.
   Framing and count failures, a changed kind or execute
   class, a changed length and a NUL in admitted text require retirement.
   A different length or a NUL in admitted text gives `Protocol`. A version
   change alone keeps the link. See 5.10, point 2 for retirement with a
   checked refusal. An ordinary symbolic link uses this caller's successful
   fetch as its authority and checks NUL before the version, as in the table.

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
   server abort on a required call is `Protocol` today, so a file that may
   not be read shows as an input/output error, until the codes are established
   `[OWN]`. From then a refusal that says something about an object passes
   the last check like any other answer. An optional kind failure leaves
   the original page for the last check under 5.10, point 2.
10. **Crossing and replay** `[OWN]`. In two-volume mode, before each call
    check the deadline, then the earlier tickets against what the owner
    has recorded. For a completed required reply, apply the checks for
    immediate retirement in 5.10, point 2, then check the earlier tickets before
    using the accepted reply. A failed deadline or ticket check ends with
    `TimedOut` or `Stale`, respectively, without an object answer. The
    hand-off still checks policy and the send guards. The drains are
    those of 5.10, point 5.

    After local checks and the first drain, qualify the binding name,
    including any handle comparison, in the order of 5.6, point 2.
    Replay the recorded chain from its outermost edge to its innermost
    before the operation's own fresh status, data and rights. Local calls
    do no replay. A LOOKUP that finds a new crossing extends the chain
    after replay. Each edge takes these steps. The first refusal ends the
    sequence.

    1. Fetch the holding directory's status, using the recorded holder id
       in replay. Require a qualified extent. Apply points 5 and 6 for a
       new lookup. In replay a qualified
       non-directory kind gives `Stale` (`ESTALE`). For a directory in
       replay apply point 6's size bound. Stop on explicit lookup denial.
       Fetch the whole directory and follow point 2's two-volume order,
       requiring `Lookup` from the fetch's own status. Decode with the
       qualified root test of directory-format.md, 5.4, before looking up
       the component. A missing name gives `NotFound` (`ENOENT`) in a new
       lookup and `Stale` in replay.
    2. In replay compare the selected entry's file id with the record.
       A replacement gives `Stale` before asking for its
       status. Fetch the selected entry's own status and require a qualified
       extent. In a new lookup an ordinary file, directory or symbolic link
       keeps its usual path. In replay a qualified status that no longer
       identifies a no-execute kind-3 object gives `Stale`.
    3. Require a planning length of 1 to 4,095 bytes, else `Protocol`
       (`EIO`). Then check the entry's access decision. An explicit denial
       gives `Access` without a text fetch. Otherwise fetch mount text by
       vl-fs-read.md, 5.1.4, point 6, 5.4, point 9 and 5.7. Match the full
       file id through the call and plan and apply point 7 before using the
       text.
    4. Select only `%name.` where `name` exactly matches either configured
       name. Use the grammar of point 5, without a cell prefix or any
       `@sys` substitution. Other forms, including `#name.`, a malformed
       string and an unconfigured name, give `NotSupported` (`EOPNOTSUPP`)
       for a new crossing. In replay a text that no longer selects the
       recorded name gives `Stale`. Count from zero at the binding root.
       Refuse edge 33 or a repeated mount-point file id in the active
       chain with `NotSupported`. Compare the full id in the cell, not the
       node id or the entrance. Distinct edges may return to a volume or
       enter their own volume. Refuse before following the edge.
    5. Qualify the target's location on first use (5.6). A refusal based on
       accepted location replies uses this edge's proof at claim. A generic
       call failure stops here under point 9. Compare the expected root file
       id in replay before fetching that volume's root status at (1, 1).
       Require a qualified extent and directory kind. A file at a new
       target root gives `NotADirectory` (`ENOTDIR`). A link or unknown
       kind gives `NotSupported`. A qualified non-directory root in
       replay gives `Stale`. A new crossing returns this directory's own
       fresh attributes as the lookup result, under the new chain. A
       replay adds no reference. A failed edge alone does not finish a handle
       (5.6).

    For the agreement checks below, a symbolic link and a kind-3 object
    without execute bits are different kinds (points 5 and 7). Compare
    unknown kinds by their raw values.

    For a status call, including in the final operation, first tie the
    decoded status to its planned file id and current ticket. Require a
    qualified extent, then compare kind, extent and data version with any
    earlier observation of the same full file id, also across entrances. A
    disagreement gives `Stale` and keeps the link. Then check kind, any
    operation's size bound, and rights, in that order.

    For a fetch, apply point 7's framing and consistency checks against
    its planning status. An ordinary symbolic link checks NUL in point 7's
    order. Then compare kind, extent and data version against any other
    observation of the same full file id before evaluating a grant or making
    further use of the contents. For mount text this precedes the access
    decision and the NUL check in point 7.

    The kernel acceptance case checks `EINVAL` for `readlink(2)` on the
    directory returned by a crossing. The core refuses direct READLINK on
    a directory as in point 5.

### 5.9 Listing a directory

ADR 0016, point 1 (Firm), sets the rule and names its cost. The mechanism is
this page's `[OWN]` where no other tag stands. In the lab trial of
[ADR 0019](../adr/0019-kept-listings-lab-trial.md#decision), use
[cache §5.6.3](cache.md#563-pages) for page selection and revalidation.
The fit and cookie rules apply to both kinds.

1. **Positions.** Each fresh page fetches the whole directory, after replay
   if crossed, and decodes it under the fetch's grant (5.8, point 2). A page
   lists names without crossing them. The entries other than `.` and `..`
   are numbered from 1, without a gap, in the directory's order
   (directory-format.md, 5.6, point 2). The core hands out
   neither `.` nor `..` (fuse-codec.md, 12.1, FM7). The **count** that is
   compared is that of the whole enumeration, those two included. The version
   is that of the status that came with the contents.
2. **The state** of a directory handle: a mark, the version, the count, and the
   **furthest** position. It is empty after the open. In the lab trial of
   ADR 0019 add the kind and pin in [cache §5.6.3](cache.md#563-pages).
3. **The cookie** is a number of 64 bits. Bits 0 to 15 hold the position of its
   entry (1 to 1,600, the most records that the contents can have), bits 16 to
   62 the mark (1 to 2⁴⁷ − 1), and bit 63 is 0. None is 0, which means "from
   the start".
4. **Marks** come from one counter for the process and are never given out
   twice, also not after a page that failed. When none is left, every start
   gets `Busy`, and listings under way go on.
5. **A page from the start** draws a new mark and does not use the previous
   snapshot's position or version. **A fresh page from a cookie** needs
   the state's version and count again, both, else `Stale`. A page from
   a cookie gives the entries after its position.
6. **What is recorded** when a page with n entries was accepted. Count
   only the records that fit (point 9).
   - After a start: the new mark, this fetch's version and count, and furthest
     = n. An accepted empty reply gives furthest 0, and so no good cookie.
   - After a page from position p: furthest = p + n if that is higher. Nothing
     else changes.

   A page that was not accepted changes nothing, also if it was one from the
   start: the listing before it and its cookies go on `[ADR 0016, point 1:
   Firm]`. Retirement takes effect even on an unaccepted reply (5.6,
   point 5 and the trial rule linked above).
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
   number, and an optional kind. The display number need not be the inode
   number of a later `lookup`. A name that the contract cannot carry fails
   the page with `Protocol` `[ADR 0004 C46.4: Working]`.

   **Fit the page first.** Build it under the VFS budget (vfs-contract.md,
   5.5, point 3), with unknown kinds. Keep its checked entry ids until
   the driver gives the fitting prefix (5.5, point 2). The core uses
   only that prefix. Filling a fixed-width kind field cannot change
   which records fit. A program can still take fewer records and
   resume at one of their cookies.

   **For a server-backed page, ask on its own file connection,** in its
   request and context. For a local kept page in the combined build, use
   the live file link and the open and image proofs in place of planning
   and data tickets. Other local kept pages follow 5.5, point 2.
   Take the full file ids from the checked entries, with the directory's
   volume id and each entry's vnode and uniquifier. Send consecutive
   batches of at most `fs.bulk.fids_max` to `fs.inline_bulk_status`, once
   per batch, in page order. Do not cross a name, sort, deduplicate or
   ask for entries outside the fitting prefix. No kind call is made
   for an empty page. Take each batch from the checked directory before
   dropping that directory. Hold one batch and its reply at a time,
   within vl-fs-read.md, 5.2. Open no connection for kinds and make
   no retry. See that specification's 5.4, point 10 and 5.6, point 2
   for acceptance and skipping by memo, and 5.8 for the fallback rule.
   A matched abort ends these calls for this page and leaves the record alone.

   **Leave time for the page.** Use one boot-clock deadline for all
   optional work. After the fit take a fresh sample. The limit is the
   request's effective deadline (5.2, point 2) or the earliest end of a
   borrowed route, whichever comes first. In the combined build also
   include the earliest retained proof end. End kind work at the earlier
   of 1 s from the sample and 1 s before that limit. Use checked arithmetic. Skip all kind calls if the
   arithmetic fails, the initial interval is below
   the minimum in 5.1, point 9, or the owner's hand-off margin cannot
   be met. Pass that deadline to every
   batch. Start a batch only while at least half the original kind
   interval remains, rounded up to a clock tick. Check this again
   before its first request hand-off, including a later attempt after
   would-block. Check the page's tickets before each batch and the
   kind deadline before taking its kinds. Settle each call in the
   owner's order under 5.10, point 2. A slow complete reply can leave
   too little time to send another batch. Skipping or stopping kind work
   leaves unfinished kinds unknown. Check the page at claim under the
   request's original deadline, borrowed route end and retained proof
   end. The usual clock, cancel and process checks still apply.

   **Use only the kinds.** An absent, refused or discarded reply leaves
   its batch unknown. The allowed refusal of one item's size or time
   leaves just its kind unknown (vl-fs-read.md, 5.4, point 10).
   Names, cookies, snapshot, end and the directory's grant come from
   the listing alone. Use the original proof and tickets at the last
   check, including the callback rule in 5.10, point 3. A kind supplies
   no grant, attribute, promise or fence for any operation. The mount
   keeps no reply or kind beyond this request. Its failure record is
   kept as in 5.10, point 1. Later lookups, attributes and crossings
   use their own replies.

   **What the reply can hide.** The reply echoes no file ids, so a
   complete, clean permutation is invisible. A failed item that
   shows all the required values also passes the success checks.
   The worst result in either case is a wrong hint. That can make
   `find -type f` include or miss a name, or make a walk miss a subtree.
   It can make `ls` show a wrong type indicator, skip a lookup or miss
   a directory in a recursive listing. The mount still checks every
   actual descent, lookup and access under its own grant.
10. **The end** `[ADR 0016, point 1: Firm]`. A page after the last entry is
    checked and granted like any other, and is then empty. The saved
    count alone never ends a listing.

### 5.10 Connections and a server's own calls

1. **Two connections are kept** between requests `[OWN]`, one to the location
   service, one to the file server: with new ones for each request the 4,096
   identities would soon be gone. A used identity stays reserved until the
   mount ends (rx.md, 5.6, point 2); a long-lived mount would need their
   release first. The policy is asked at every opening, before every call and
   at the last check. A request that needs a new connection when none is left
   gets `Busy`, with a counter of its own. The record for kind calls
   persists across requests and reconnections under vl-fs-read.md,
   5.6, point 2. It holds a first silence or a skip expiry. It carries
   no answer, grant or callback trust. A matched abort never changes it.
2. **When one is retired** `[OWN]`: after a reply that did not decode or did
   not fit its request; after a call that was handed off and got neither a
   reply nor an abort; when its permit or the policy ends it; and, for the file
   server in the one-volume case, when a request's entry names another
   server or address. It is kept after a reply that decoded, whatever was
   refused then (an entry without a
   usable site, a changed version, a break in between), and after every abort,
   whatever its code: that ends its call and nothing else (ADR 0006, decision
   1, point 5: Firm). What came from the server decides, not the error that
   the request ends with: an abort that is in before the deadline keeps the
   connection, also if the call is settled after it with `TimedOut`. If a
   server has given the connection up, requests go on failing until one gets no
   answer.

   Use [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface)
   for each turn and settle before using the reply.
   In two-volume mode a failed required call ends the request
   without a retry, except for one crossed first root status at startup.
   In all four answered first contacts ([rx.md](rx.md), 12.1, SR5), the server sent
   65538 and then 213 before its opening reply. The reset makes that
   reply suspect. Repeat the first root status once if its decoded reply
   is stale at settlement, under the original deadline and with the same
   cancellation watch, location tickets and send guards. Discard only
   the crossed fileserver ticket. A crossed repeat refuses startup.
   The one-volume call retry follows callbacks.md, 5.1.1, point 2.
   It gives no new proof for any earlier ticket. A refusal at the last
   check ends the request under 5.2, point 7.
   An abort keeps its link under the rules above. For a required call,
   retire its own link immediately on detecting a broken frame, a reply over
   the transport cap, an undecodable status or invalid location reply,
   or a handed-off call with no reply or abort. These generic failures
   use 5.2, point 7.2. A failed location qualification leaves the shared
   file connection alone. For a completed reply discarded at settlement,
   check only the framing and decoding needed for this retirement decision.
   Keep the link if they pass and the link is still permitted. Report the
   settled failure even if discarding the reply also requires retirement.

   Once file framing and status decoding pass, apply the ordered checks of
   5.8. A failure that requires retirement under 5.8, points 2 or 7 is
   a checked refusal and uses deferred retirement below.

   **A call for kinds** uses the same rules in both modes. Defer retirement
   after a malformed frame, excess reply, wrong count, undecodable reply
   or handed Rx `NoReply(ProtocolViolation)`. Also defer it after silence.
   Silence requires hand-off and a timeout without a complete reply or
   matched abort, including at the kind deadline. Classify the underlying
   end of the call. Local cancel, clock fault or doubt, `NotSent(SocketGap)`,
   policy or permit loss, admission loss or link closure follow the
   ordinary checks with no kind failure record, even on protocol violation.
   A refusal that leaves the loop running becomes the held page error,
   even if later samples are good. Its last check still applies the
   deadline and cutoff. Stops use 5.4, point 5.
   Apply the record rules of vl-fs-read.md, 5.6, point 2. On deciding to
   defer retirement, end kind work for the page. This batch and all later
   batches stay unknown. The original page goes to the full last check.

   An unsent call or any matched abort ends kind work for the page and
   keeps a still-permitted link. Every matched abort leaves the kind
   record as it was, including at late settlement. A reply that fits and decodes but fails
   the whole success check keeps that link and allows later batches
   under 5.9, point 9. Each of these outcomes leaves the affected batch
   unknown. If settlement runs after the kind deadline, discard an on-time
   complete reply or matched abort for this batch and end kind work.
   For a discarded reply, still check framing, both counts and decoding
   for retirement. Keep the permitted link after a reply that passes
   those checks or a matched abort. Neither counts as silence.

   Silence and a malformed answer to the kind call can show that the
   call failed. Neither establishes a break or reset of the directory's
   promise. See 5.1, point 5 for promise retention. The directory's own
   fetch, grant and tickets are already held. Every received datagram
   still goes through the [receive rule](callbacks.md#which-datagrams-raise-the-count),
   including during the last drain.

   **Deferred retirement.** Keep the same live link only for the claim
   and device write. The owner suppresses all further sends from the
   decision, including request retransmissions, queued ACKs and
   callback replies. Start no more calls. This hold does not close
   admission or change any ticket. Retire the link immediately after
   the write and before another request, even if the last check
   changed the answer. If the request ends without a write, retire at
   settlement or close at process exit. An uncertain write ends the
   mount as in 5.2.

   The ordinary last check still applies. A break or reset that crossed
   a ticket gives `Stale`. Cancel, clock or deadline failure, policy
   or permit loss, admission loss, veto, cutoff and a link that has
   already closed keep their usual effects. Any closure they require
   takes precedence over deferred retirement.
3. **Between requests nothing answers a server** `[OWN]`. Its calls are
   answered only while a call of ours can sponsor them (rx.md, 5.10, point 11).
   Inline status brings the server's promises for the listed children.
   `ls -l` earns the same promises today through its per-file status
   calls. A plain listing can now earn them for all its names, up to
   the entry limit in section 6. The mount drops the children's promise
   records. Another client's write may wait for us (ADR 0015, row 7).
   Measure that wait at this listing scale before release under row 7.

   A break for any such child raises the run-wide suspect count under
   the existing before-drop rule, even while a different page or a
   read of another file is under way. Every fileserver ticket already
   held then fails comparison at settlement or claim, and the request
   can give `Stale` even when its directory did not change. A count
   advance before the request's first ticket does not cross it. The
   isolated lab mount accepts those refusals under the same fence it
   already uses for single status calls.
   For an owner that ADR 0015, "Prerequisites", lets serve while idle, use
   [callbacks.md](callbacks.md#the-single-threaded-mount) and Rx 5.10,
   point 11 in place of this point's silence and point 7's discard.
   Its receive-loss rule also applies during point 5's drain.
   A failed full sample, a wait that returns `ClockFailed` (also when only
   a doubt count rose during the wait), an exhausted count, period or
   network generation, or a needed rebind is a **terminal stop**. It ends the
   owner and serving process by 5.4, points 4 and 5 (F96 and F97).
   On clock failure advance the count before discard and give both Rx
   roles `ClockFault`. Latch the veto on clock failure or exhaustion.
   No wait for recovery. Refuse new work, fail old deadlines and stop
   timers. Closing and release need no valid sample.
   For the idle-service owner only, this replaces the fault outcomes
   of 5.2, points 2 and 7.2 and 5.4, point 4.
   Require exit without a reply for sample failure in F1 and F2 or count
   exhaustion in F36.

4. **A server's call that comes again** can look new on the sponsored
   path, where the call-number record ends with the sponsor. Apply the
   before-drop fence before looking up the record `[OWN]`.
5. **The drain,** before fetch or selection of a kept page and at the
   last check `[OWN]`.
   Subject to the lab cutoff (5.11), the owner reads its sockets until each
   would block, and counts each datagram
   before it is judged `[ADR 0004 C16.1, C24.7: Firm]`. After each batch of at
   most 64 receives it looks, in this order, at the clock and the deadline
   (`TimedOut`), at the tickets taken so far (`Stale`), and at the number of
   receives, those that gave an error included: 1,024 without an end are
   `Stale`. It does not look whether more waits; the next request reads on. A
   count advance in the first drain can cross retained proof before
   page selection in the lab trial of ADR 0019.
   An empty drain establishes only that the socket would block then.
   A reachable read needs the loss evidence in Rx Q28.
   A receive error leaves the silent mount's suspect count unchanged, an
   allowance for the isolated lab only.
6. **Where packets may go** `[OWN]`. In model mode the owner refuses any
   destination other than the two model endpoints before hand-off, whatever
   a location reply says. The model transport refuses it again as a last
   guard. In the lab use 5.11. Refusal ends an unsent call as `NotSent`
   or a call that may have sent as `NoReply`. A refused resend is only
   dropped ([seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface)). `NotSent(SocketGap)` gives
   `Stale` without closing the link or changing point 2's retry rule.
   On the startup repeat this is still `NotSent(SocketGap)` despite
   the earlier hand-off. Refuse startup with `Stale`.
7. **What arrived in the idle interval** `[OWN]`. In the lab mount, count and
   discard queued calls from the server before the next request can start a
   call of its own. Apply the before-drop fence even to these packets. No
   input left from the idle interval can answer a new call, draw a reply
   under its sponsorship or validate a result. If the owner cannot establish
   that the idle input is out of the way, the request fails closed. The bound
   in point 5 still holds.

### 5.11 Where it may run

[ADR 0020](../adr/0020-personal-read-only-mount.md) provides for separate
conditions for the personal build. This section gives the lab build its
real-server permission.

1. **ADR 0015's gates** `[ADR 0015, "Prerequisites": Working]`. The lab mount
   meets rows 1, 1a and 2 under its own paragraphs, with reviewed evidence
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
   lab mount programs are in the unpublished `ironafs-rx-lab`, on which no
   shipped crate may depend; `serve_direct` is compiled outside tests for those
   programs. `ironafsd` uses none of it. Before mounting, each lab mount program
   says that what it shows is not authenticated. In the lab trial of ADR 0019,
   it also identifies the retained anonymous mode. The separate route trial
   identifies its mode and follows the gates in ADR 0021. The combined build
   also follows ADR 0022 and is limited to one volume without crossing replay.
   A separate build is a Cargo program target of its own over the shared
   library. Compilation fixes the mode for `ironafs-rx-mount`,
   `ironafs-rx-mount-routes`, and `ironafs-rx-mount-combined`. The combined
   program accepts one read/write name on the timed idle path. It names its
   mode before mounting and in the serving child, where the promise
   supplier always returns None. Only the test model supplies qualified
   directory promises. Program arguments, environment and features have no
   mode selector.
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
     mark. A native wait can return late. The post-wait check and
     independent cutoff rules still apply. The direct owner may request
     a 1 ms Linux IPv4 socket read wait under seams §5.4, point 5, only
     with all present due times at least 10 ms away. The kernel can
     overrun the requested timeout. On return, the owner samples the
     boot clock and applies the existing cutoff before any read or send.
     The independent watchers and the external cut enforce the run's
     existing bounds.
   - **End the child.** A watcher separate from the awake-clock helper is never
     disarmed. It samples the boot clock with its own clock history and no
     shared lock. Sleep for at most 10 ms awake or the time left to the mark,
     whichever is shorter. The short step limits the wait on waking when sleep
     crossed the mark. As soon as it observes the mark or failed, regressed or
     doubtful time, it ends the process, with no lock, logging or wait in the
     cutoff path. This covers an idle child, device I/O, a call or a drain,
     unless a kernel keeps the process from ending (Q1). Once termination
     takes effect it sends or writes nothing further. See 5.4, point 6
     for requests on a forced detach. Until then, ordinary request
     timeouts still give `TimedOut` and the driver follows 5.2, 5.4 and 5.5.
     The parent uses 5.4, point 6 if the child is still present at the
     mark or at a parent clock fault. If it has observed exit, use ordinary
     detach. The boot-clock end caps timely proof. If proof is missing at
     the end, the run has failed. Finish any ordinary cleanup under 5.4's
     own bounds. The fixture takes over a forced attempt left hung.
     Cleanup sends nothing. If either watcher cannot be started, the child
     serves nothing.
   - **Loss of the parent.** Use a pipe (`std::io::pipe`) with the write end
     held only by the parent and closed on exec. The device stays the child's
     standard input, as in the model mode, and the read end of the pipe is its
     standard output, so that a stray write there goes nowhere. Diagnostics go
     to standard error. A separate watcher waits for EOF and ends the child by
     the same cutoff, even during device I/O. An unexpected byte or a read
     failure other than interruption fails closed. After parent death, allow up
     to 100 ms of awake time for child termination on the qualified test
     kernel. A send may start before the child observes EOF. The mount goes
     when its private namespace goes. The fixture checks that separately
     if the child is held. Both watchers end the process with the
     standard library's `abort`: it runs no cleanup, takes no lock of the
     program and is safe Rust. The child calls `ironafs_os::disable_dumps`
     first in its start and serves nothing if that fails, so that no core dump
     is written or holds up the end. The serving thread calls the same cutoff
     directly when a check asks for it; it does not return to the driver first,
     and writes no owed reply. The tests of the cutoff and of the parent's
     death run a child program of their own, not the test harness, whose use of
     standard output would hide a mistake.
   - **A run that was cut off has failed.** The end by `abort` carries no
     reason, so the parent reports "cut off" for it or for point 6's
     forced path. Success requires a successful child exit observed
     before the mark, detach proved before the end and no detach timeout.
     A later detach cannot clear the timeout or its report (5.4, point 1).
     Whether a packet left late or went elsewhere is judged by a recording made
     outside the test machine, with the time of each packet, and not by what
     the ended process knew.
   - **Each send.** Before every attempt the owner checks server kind,
     address, port and the mark. The socket layer then checks address
     and port against the two named endpoints and checks the mark again.
     Only the owner checks kind. A location reply cannot change either
     endpoint. This covers the first send, every retry, every request
     retransmission, the same-hold repeat, a repeat after an
     interrupted system call, every outgoing ACK and an answer to a
     server. Request DATA 1 retransmissions follow
     [seams 5.4, point 4](seams-and-scheduling.md#54-the-rpc-interface)
     (one owner attempt, no same-hold repeat) `[OWN]`. The outgoing ACK
     and request retransmission count and byte bounds are in
     [rx.md](rx.md), section 6, points 10 and 11. For an incoming
     answer, the owner checks before preparing it and again before
     attempting the send. With idle service this second owner
     check and the socket layer's clock check are one sample, taken by
     the owner's hook inside the checked send, directly before the
     attempt.
   - **Refusals.** At either layer a destination or clock refusal is `refused,
     not handed over`, distinct from `WouldBlock` and an OS send error. On
     refusal, end as `NotSent` if there has been no possible hand-off, or as
     `NoReply` if the call was handed over or may have been. There is no
     repeat, including a crossed-read retry. Discard a refused outgoing ACK or
     resend; a destination refusal of either ends no call. A refused
     server answer commits no identity, watermark, serial cursor or quota. A refusal for the mark, including doubt about time, fixes a live
     call's cause at `Deadline` and starts process cutoff. An invalid clock
     does the same. These verdicts govern owner accounting, without delaying
     exit to deliver them. Incoming answers use Rx 5.10, point 11.
     Outgoing first DATA waits for a fresh attempt on `WouldBlock`;
     other outgoing sends follow Rx 5.12, point 4. An OS send error may
     already have handed over the packet. Apply rx.md's error rules,
     including the one permitted repeat for outgoing sends other than Q1
     request DATA 1 retransmissions, under the checks above.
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
   anonymous context with synthetic data. The invocation names one volume
   or the two of 5.1, on the fixed fileserver and in the same cell. Between
   requests keep the connections, node and handle tables, any bounded
   crossing chains, the bounded kind-call failure records of 5.10, point 1,
   and with idle service the bounded state of 5.10, point 3. Beyond these keep
   no answer of a server, no grant and no trust, subject to the lab
   trials of ADRs 0019, 0021 and 0022. Use a host UUID for this
   run and throw it away after it. No login, write or shipped build uses this
   path.
7. **What to show** `[OWN]`. Show again on the running revision any evidence
   taken from the evidence program. Cover each input, event, failure and
   server kind the mount can meet, including its start, last check before a
   reply, idle interval, silent fileserver and every way it ends. Without
   idle service, show that no fileserver call is answered between requests.
   With it, show such calls answered and unanswered, both tables of
   [callbacks.md](callbacks.md#the-single-threaded-mount), the idle reply
   cases of rx.md, A33, the applicable loss cases of its Q28 on models, and the terminal stops of 5.10, point 3, and name the
   build's loss source and network observer. Run F98 in its named venues.
   The outside probe measures kernel behaviour; it does not exercise the
   actual client's heap-backed reply write.
   Sections 7 and 10.5 give the lab cases and planted faults. Use local
   sockets and observe the peer as well as each socket attempt. On a kernel
   mount observe child exit, failed pending requests and detach, including
   after killing either process. For parent death, timestamp parent and child exits on the same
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

[ADR 0020](../adr/0020-personal-read-only-mount.md) provides for extending
the narrow answers below to one personal binding. Its lookup omits
5.7 point 7’s crossing chains. Its mapping gate governs purges.

- **vfs-contract.md, Q11** (how checking, adding and tearing down fit
  together): one thread does all three. It adds nothing before the write (5.2),
  nobody else can take the room it set aside, and the tables go after the loop.
  Purges, share access, pins and subscriptions do not exist here.
- **Q12** (how a lookup is recorded): 5.7, including the chain in point 7,
  and the admission and claim in 5.2.

### 5.14 What the code lacks

The runner and direct driver serve both model and lab mounts. The
independently timed network cut and the reviewed evidence of 5.11 were in
place for the first run (Q6). A changed program needs its evidence renewed
(5.11).

`ironafs-os` can mount, but neither make a mount namespace nor unmount. The
fixture therefore starts the parent in a new namespace, and the parent runs the
system's `umount` `[OWN]`. Before detaching, it checks the private mount table
for the recorded mount ID, target path, filesystem type, source and absence of
child mounts. The lab build does not read a kernel UDP drop counter or observe
host network changes, and the process byte account does not yet charge ordinary
request buffers, table growth or completion disposal. A held client reply write
has no kernel test; forced-lazy detach and cached-page controls run as outside
hosted probes (F98e, F98f).

## 6. Arithmetic

| Id | Operation | Bound, and the result at overflow |
|---|---|---|
| A1 | arrival + 20 s | checked, on the boot clock; `TimedOut` |
| A2 | bound and clip a READ | require the VFS offset plus length by checked addition to be at most `i64::MAX` (vfs-contract.md, 5.2, point 4). To clip, take the lesser of offset and file length before subtracting from the length. Limit the count to the remainder, then add in checked `u64`. A request starting beyond the end clips to zero |
| A3 | count and start of each range fetch | for a nonempty exact range, each count is at most 262,144 and the next start is this start plus this count. Up to four exact calls for 1 MiB or one proof for an empty result |
| A4 | references of a node | checked; at the top `Busy`, before the write; below zero as in 5.7, points 1 and 2 |
| A5 | the next `NodeId`, handle id and mark | checked; exhausted is `Busy`, never a second use |
| A6 | mark × 65,536 + position | cannot overflow for a mark below 2⁴⁷ and a position of at most 1,600; both are checked when made |
| A7 | p + n | at most the count, since n is at most the number of entries the page held; a larger n from the driver records nothing and ends the mount |
| A8 | chain records and bytes | at most 65,536 records, with 512 bytes per slot including 255 bytes for a component and up to 64 for a target name; 65,536 × 512 = 33,554,432 bytes. The rest covers fixed fields and index storage, with reserved slots charged too |
| A9 | chain users | at most 65,536 node users + 1,024 handle users + one prefix user per record (65,536), or 132,096, including reservations within those limits. The empty chain needs no user |
| A10 | tickets and proof for one crossing request | up to 2 × 2 location calls, 5 × 32 edge calls, and 1 status + 4 exact fetches for the final read = 169 tickets. A refused edge 33 can add at most 4 calls to the prefix; it has no root call. Budget 170 × 1,024 = 174,080 bytes of proof in all, including the relations checked at claim |
| A10a | route-trial staging | One 240-byte candidate ([cache §5.5a](cache.md#55a-kept-volume-routes)). Reserve fresh room first. If staging cannot fit, serve fresh. With A10, 174,320 bytes. Transport and decoder buffers have separate charges. |
| A11 | open location values | 2 volumes × (4 + 4 + 16) bytes for the two ids and UUID = 48 bytes of values per handle, at most 49,152 bytes of values within the existing 1,024 handles |
| A12 | kind calls for a page (5.9, point 9) | at most 51 + 24 × 63 = 1,563 entry slots (directory-format.md, 5.1, points 5 and 7); at most 49 batches. A 4,096-byte READDIR fits at most 128 records of at least 32 bytes each, so at most 4 batches |

`[OWN]` for every row (coding standards, rule 2).

Each edge can use three statuses, a directory fetch and a text fetch.
Startup uses six calls, or seven when the first root status is repeated.
A single crossing with both names costs up to nine calls. At nominal Rx
packing (rx.md, 5.2), 1,416 payload bytes per packet
give two DATA packets per one-page directory reply and 37 per full one
(vl-fs-read.md, section 6, A12). With four location replies and four other
replies per edge, count about 19 DATA datagrams for the first crossing with
a one-page holder, and 360 at depth 32, or 1,480 with full holders. A full
1 MiB exact read adds one status and four data calls. Count 750 request
and reply DATA datagrams before repeats at that packing (two for status
and 187 for each full fetch, including its request). Count ACKs, smaller
packets, fragments, repeats and callbacks separately. Under
[rx.md](rx.md), 5.7, point 11 and section 6, point 11 `[OWN]`, an
eligible 20 s read call has at most 5 logical request DATA 1 sends: 1
first send (under its own rules) plus up to 4 single-attempt owner
resends (7,220 logical octets; 4 resend attempts = 5,776 octets; at most
6 owner attempts without first-send `WouldBlock` and 9 including its
retries). Because calls in one mount request are serial and each resend
waits at least 1 awake second inside the shared 20 s deadline, one mount
request adds at most 19 owner
resend attempts (26 logical request DATA sends for a 7-call 1 MiB read,
188 for a 169-call depth-32 read, and 234 for a 215-call depth-32 page
with kinds). Across a 90 s lab sending mark, at most 89 owner resend
attempts fit.
A walk of 32 crossing lookups can take 2,768 calls
(the sum of `4 + 5h` for `h` from 1 to 32). Depth gives no extra time.
Replay is the cost of keeping no reusable answer or grant. The shallow
workload must fit under the 90 s sending mark and 120 s detach bound.

**OBSERVED (B11).** The shallow same-server crossing ended and detached
within the bounds. Each two-volume start in the crossing and cutoff
recordings asked for the first root twice and the second root once.
The file run's 1 MiB direct read reached the mount as eight READs
of 131,072 octets each. The four-call case for one 1 MiB READ remains
MISSING on real servers. See the [run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).

At full batches, 128 names need 4 kind calls and the largest directory
needs 49. Page cuts can split batches. For a walk without repeats,
divide each page's name count by 32, round up, then add these counts.
The sum is at most one call per name. Empty end pages add none.
One request makes at most 49 extra calls; with crossing replay a page has at most 4 location, 160
replay, 2 required directory and 49 kind calls, 215 in all. Kind calls
add no held tickets to A10.

With the full 1 s kind interval and equal elapsed times per call, all
four batches can start when each of the first three takes at most
about 166 ms, or about 10 ms each for the first 48 of 49. These times
include local work between calls. Each call still has to finish
within the shared deadline. Because the kind interval is at most 1 s
and `rx.rto_initial` is 1 s, a kind call reaches its deadline before
a request retransmission can fire (0 resends per kind call). One lost
request packet can therefore still cost one optional wait and one
connection identity, but sets no skip memo on its own. The next page
can qualify its own link and try again.
On a slow line, a page cut short by the half-interval rule leaves an
earlier silence in place. Two actual silences within a live record can
cost two waits of up to 1 s each and two connection identities, then
suppress kinds for the record's skip lifetime (vl-fs-read.md, 5.6,
point 2). A page cut short with only on-time replies costs its calls
and leaves the unsent kinds unknown. A page that tries kinds on a server
that aborts every kind call spends one call and sets no kind record.

## 7. Errors and failure

Each refusal leaves the tables as they were, except that a known difference
finishes its handle (5.6), and sends no data `[ADR 0004 C46.4: Working]`. The
tests come with the code. Unmarked: the runner's and the owner's, in
`ironafs-client`. D: the driver's, in `ironafs-fuse`. L: the mount program's,
in `ironafs-rx-lab`, with a short interval given to the helper in place of 30
s. K: on a kernel with the mount program. Each must fail when a fault beside it
is planted `[OWN]`. F21, F27, F33 and F36 to F38 keep the one-volume checks
of refusals and connections. F32 uses the one-volume routing rule. F56 to
F61 cover the lab limits. F62 to F72 add the two-volume case. F73 to F91
cover listing kinds. F93 to F97 cover idle waits and stops (table in
10.5). Inspect sent packets, the reply and any table changes.
F34, F35 and F57 exercise the same send guards past qualification.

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
| F16 | many requests that succeed, are refused, come from another uid or uid 0, or fail between `attest` and `answer`. Include a search of a directory whose status would grant it | `Access` for the other uids, nothing minted, no call; never more than one caller record, none after the end | `one_caller_record` | mint for every uid; let search bypass admission; empty the slot after a success only |
| F17 | an unknown critical extension; an unknown other one, on a success and on a failure (the core called directly) | `NotSupported`; its tag is named both times | `extensions_are_walked` | skip the walk; name tags on success only |
| F18 | a break waiting since before the request; between status and data; between the parent's contents and the child's status; in the socket at the last check | the count has risen before the first packet leaves, and the request succeeds; then `Stale` each, with no data call, no reference, no answer | `break_at_each_point` | skip either drain; send the data call without its planning ticket; compare the last ticket only |
| F19 | in each drain: 1,023 receives (exempt datagrams in the second drain), then "would block"; 1,024 datagrams, 1,024 errors, or a mixture; the deadline passes in the batch that reaches 1,024. A break behind 1,024 datagrams | goes on; `Stale` with no further receive, and no call if it was the first drain; `TimedOut`. The next request counts the break | `drains_are_bounded` | count datagrams only; read one more to look; look at the number first |
| F20 | the file changes, its break lost: between two requests, two READs among them | the later one shows the new version whole | `next_request_next_version` | plan from the last request's status |
| F21 | an absent name, a wrong kind, a link, an unknown kind and a file over the bound, each with a break before the last check, and without. Include search on a file, link and unknown kind | `Stale` each; its own error | `refusals_are_checked` | return the refusal directly |
| F22 | listing denied, and undecided: at `open_directory`, and in the contents' status of a `lookup` of a present and an absent name, a page and the empty last page | `Access`, no handle, no name shown or denied | `names_need_grant` | let "undecided" pass |
| F23 | each row of 5.8, point 7, including a new version alone. For an exact (0, 4) on planning length 4, give (kind, length, count) of (2, 5, 5), (9, 5, 4), or (1, 3, 3), with unchanged version | the error of the applicable row, and for the three tuples respectively `Protocol` and retire for the over-cap count, `Stale` and retire for the count-consistent wrong kind, `Stale` and keep for the count-consistent shrink. No data. Check the connection on the next request | `change_between_status_and_data` | compare lengths or versions alone, let kind win over a cap or invalid count, equate a valid exact reply's changed length with bad framing, keep the connection on every refusal, or publish bytes from a refused reply |
| F24 | for an open or a READ at the end, beyond it or of length 0, refuse the fetch. For an open and an empty READ give a proof with count 0 and unchanged nonempty status, then with count 0 and changed version at length 0 | the call's error on refusal. The nonempty status with count 0 gives `Protocol` and retirement. The empty status with changed version gives `Stale` and keeps the connection. No handle or empty success on any failure | `read_right_is_asked` and proof verdicts | open from the status, answer without a fetch, accept count 0 for a nonempty file, or skip version checking for an empty file |
| F25 | all eight masks on a file, a directory and a symbolic link. Vary mode and use agreed masks with `l`, agreed zero and nonzero masks without `l`, and unequal masks. On one directory grant, revoke and restore `l` between requests. Queue a break after each deciding directory search status, on a grant and on each refusal | as 5.8, point 4. Check call order and count, no final data fetch and no new reference or handle. With the break, `Stale` | `access_answers` | answer from mode or an earlier status; treat any nonzero mask as `l`; let undecided pass; let read plus execute use the search rule; call before a local refusal; claim time alone |
| F26 | a length of 2 GiB or a nonzero upper word. Test both status-backed access masks with an unqualified extent, on a directory with and without `l` and on a file. For both masks also try qualified lengths one octet over 51,200 on a directory with `l` and one over 2,147,221,504 on a file, and link lengths of 0 and 4,096 octets | as 5.8, point 6. Unqualified extent gives `Protocol`. For the qualified lengths, empty-mask access applies the data bounds. Execute-only access grants search on the directory and gives `Access` on the file and links, with no data fetch | `lengths_not_served` | use the low word as the length; decide search before qualifying the extent; enforce any final data bound on search |
| F27 | a known node is now kind 3 without execute bits; a handle's object is now of another known kind, or a link. For the changed node also ask for search alone | `NotSupported` for direct node uses, including both access masks, with no text fetch. `Stale` for both handle uses | `no_execute_link_refusals_are_checked`, `kinds_change` | trust the kind of the lookup or the open; test for a link first; follow the new kind-3 status on search |
| F28 | a handle that lists is asked to read, and the server would allow it; attributes through a handle whose right the server took away, with the status given and then refused | `Access`, no call; served, then the call's error, the handle stays | `kept_right_narrows` | ask the server only; require the kept right for attributes, or answer them from the open |
| F29 | each of the three location values differs, alone; seen by a read, a first page, a page from the start after a listing, the last page and attributes; then the old value is back | `Stale`, and `Stale` again for the handle and its cookies; another handle, not used meanwhile, the node and a new open work | `location_difference_ends_handle` | leave one value out; compare again after a difference; do not finish the handle when a start sees it |
| F30 | an id differs in an entry without a usable site; the read/write id is 0 in a qualified layout and the server differs; the server differs and has no address | `Stale`, finished | `known_difference_decides` | look at missing evidence first |
| F31 | each kind of missing evidence, for a read, a page, attributes and an open; among them a read/write id of 2³¹ together with unknown site flags, a malformed identity, and another server under flag 0x14 in a layout that is not qualified | the error of 5.6, point 6, no file server call; an open handle works later | `missing_evidence_ends_nothing` | take a missing value for equal; compare the ids of a refused reply; take the identity from any row with flag 0x14 |
| F32 | the volume moves between `lookup` and open; the server's address changes, its identity does not; for a node, the name stands for another volume id, then for the old one again | both work, on a new connection; `Stale` with no file server call, then it works | `moves_between_uses` | take the copy from the start's entry; compare the address too; call with the entry's id |
| F33 | the address call's ticket was planned from another request's entry (the last check called directly); the location call's deadline is in doubt | `Stale`; `TimedOut` | `location_tickets_are_checked` | check file server tickets only |
| F34 | a call to a foreign peer is put directly before the owner's hand-off, past the check of the location's address | at once "not sent"; the transport was not asked; the next request works | `foreign_destination_not_sent` | leave it to the transport |
| F35 | the transport is given a foreign destination directly | nothing leaves | L `transport_guards_destination` | send it |
| F36 | the policy stops permitting the file server during a call, or the location server before the last check; the suspect count is used up | policy loss or silent-mount exhaustion gives `Stale` after the owner closes. Idle-service exhaustion writes nothing. No further packets or requests | `policy_or_veto_ends_mount` | ask the policy for the file server only; go on with the next request; start the count again at 0 |
| F37 | a required call ends in each way of 5.10, point 2, but for the policy (F36); aborts with the codes −1 and −5 among them, and an abort that is in before the deadline and settled after it | the next request uses the same connection, or a new one, as it says; the late abort gives `TimedOut` and keeps it | `connection_after_each_end` | retire after a crossed result or an abort; retire by the error of the request; keep after a malformed reply; give a late abort another error |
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
| F52 | an unmount from outside while the loop waits or a request runs | both processes end by themselves and the mount is gone. An unmount with clean Closing and all writes accepted succeeds. An unaccepted write fails | K `outside_unmount` | receive again after the end of the device |
| F53 | with a request outstanding the child is killed, or is ended by the helper while its write is held back; the start fails while a program waits at the mount point | the parent has no descriptor of the device while the child runs; the waiting program gets an error, the mount is gone, the parent ends | K `dead_child_leaves_no_mount` | the parent keeps a copy of the descriptor; let the child unmount |
| F54 | the parent is started as it should be; with a shared mount in its namespace, or in the outer namespace; and so that it starts the child with a privilege left | the child makes its first call under the uid and gid meant for it; nothing is mounted; the child ends before its first call, and the mount is gone | K `isolation_is_checked` | mount all the same; start the child as the parent's user; leave the child's check out |
| F55 | the fixture ends a case, also one whose child was killed | its sessions and accounts end only after the mount was seen to be gone | K `mount_ends_before_accounts` | end the session first |
| F56 | lab handoff with regressed or doubtful time, expired mark, wrong order or bounds; each of the two bounds broken alone; `disable_dumps` fails; then valid shortened times | refuse before serving; the valid case caps startup, request, drain and call deadlines and waits (5.11) | L handoff and wait cap | rebuild the times in the child; drop either bound; go on after `disable_dumps` failed; leave a deadline or wait uncapped |
| F57 | wrong kind, address or port; owner passes but socket refuses; first DATA, same-hold error or interrupted repeat where allowed, single-attempt request retransmission including interruption (Rx 5.12, point 4), pace ACK, reason-8 completion ACK and incoming answer; late or doubtful post-send samples | each refused attempt hands over nothing; a refused resend ends no call by itself; verdict, cutoff and commit follow 5.11 | L socket checks | omit either guard, repeat a resend, repeat without rechecking where allowed, treat refusal as an OS error, or omit a post-sample |
| F58 | full receive queue, late input and refused calls around the idle drain | account for input before discard; no backlog supplies a new request's answer or ticket; without idle service discard incoming calls; with idle service allow replies only under Rx 5.10, point 11 | L idle input | let a new call sponsor or use the backlog |
| F59 | mark during startup, idle receive, silent call, full drain or a fixture hold before the device write, including INIT, DESTROY, RELEASE and driver refusals; a check on the serving thread that asks for the cutoff; a suspend that ends before the end, and one that crosses it; repeat after killing the child | after the child takes its cutoff path it starts no service, and no core dump is written, pending requests fail on the tested detach and the parent reports a failed run; F98 covers a write that stays held; detach is proved before the end, except after the suspend that crosses it, where the run fails and detach is still finished | K lab cutoff | skip `disable_dumps`; report a cut-off run as good; let the serving thread answer first; use the awake timer or disarm the watcher; wait for I/O; hold a device copy in the parent |
| F60 | kill the parent while the child is idle, busy or blocked, including with a helper program alive | the 5.11 parent-death bound holds and the mount goes with the namespace | K parent death | keep a pipe writer in the child or a helper; swap the pipe and the device; ignore EOF |
| F61 | delay the test host across the end or hold a datagram in egress | no packet crosses the external cut at or after the end | K external cut | drive the cut from the test host, or move it beyond the end |
| F62 | at startup present duplicate ids, different qualified UUIDs, a foreign address or port, and each root unavailable in turn; then a qualified start. Replace the second volume before the first crossing and again under a live node and handle. Pair a duplicate or recorded-id mismatch with an unusable site, and a different qualified UUID with an address call that would abort | the startup calls and root checks follow 5.6, with no root call until both locations pass. Accept the first qualified replacement. An entry-level mismatch gives `Stale` with no address call for that name | two-volume start and current identity | keep the second startup id; trust the endpoint alone; skip either root; try the address before checking entry identity |
| F63 | vary holder status and fetch grants independently with valid framing and invalid contents, including denial after a completed prefix. In a holder fetch and a page after replay, pair a changed version with invalid contents, with and without a grant. Vary agreed masks lacking `l` and unequal masks separately in the entry and text statuses, with and without NUL. At claim substitute the holder grant from the plan, another edge, volume, caller or request. Lose the target's own read or list right | status denial gives `Access` without a fetch. Denied or missing fetch grant on a consistent reply gives `Access` before decoding or asking for the entry. Changed version gives `Stale` and keeps the link before the grant or decode. Entry denial stops the fetch. Text denial gives `Access` before NUL and keeps the link. Unequal masks leave the decision to the fresh fetch and its admitted contents must pass the checks. Claim refuses each substituted grant, and the holder cannot authorise the target | crossing grants | decode or inspect contents without their reply's authority; check the directory's grant or contents before the version; borrow a grant from the plan, another edge, volume, caller or request; use the holding grant on the target |
| F64 | mount text of length 0 or 4,096, bounded text with NUL, changed reply kind, execute class, extent or version. Try malformed, cell-qualified, unconfigured and `#` targets, a file, link or unknown kind at the new root, and an ordinary execute-bit link containing `%name.` for a configured name | no fetch for a bad planning length. Use offset 0 and the mount-text w7 for a valid plan. No target contact for unsupported text. Check the refusals of 5.8, and ordinary link attributes and exact target without crossing | mount text and root | use the link count word for mount text; ignore NUL or a mismatch; follow a cell-qualified, unconfigured or `#` target; return a non-directory root; cross an execute-bit link |
| F65 | 32 distinct edges, edge 33, a repeated file id through aliases, a self-mount and a return by a different edge. Remove, replace or retarget a live edge. Change holder or root kind in replay. Vary kind, extent and version separately between observations of the same full file id across edges or in the final operation. In particular, change an entrance's target root from directory in replay to file or kind 3 in final status, holding extent and version fixed. Ask for both access masks and attributes | only the allowed path is followed. No target call follows a depth, repeat or retarget refusal. A changed edge or inconsistent observation gives `Stale` | depth, repeat and replay | count from one; use node ids for repeats; forbid a return to a volume; give a new lookup's kind error in replay; trust the kept chain as an answer; omit kind, extent or version from the agreement check |
| F66 | hold success and each checked refusal through claim. Break from either volume after planning, before data or while held. On a target-location refusal break the holder at the first edge and after a prefix. At claim substitute an individually live but unrelated ticket for a prefix observation, the current entry status and the current text fetch in turn. Call claim directly with two individually bound observations of the same full file id that disagree on kind, extent or version. Include a kind-3 entry observed first with mode `0644` and again with mode `0755`, with equal extent and data version. Swap a name slot, entry, address, UUID, peer, target file id or whole pair, including substitutions at the same peer | each changed proof gives `Stale` and gives away no node, handle or cookie. An unchanged checked refusal keeps its own result, including a missing name or grant, unsupported or invalid text, wrong root kind, depth, repeat or disqualified location | crossing claim | omit the prefix, current entry or text ticket check; skip a repeated object's comparison at claim or compare only the wire kind; check one volume or the peer alone; claim a substituted location pair |
| F67 | for a handle with a crossed chain, deny a holder before the second name, with a second entry that would be unusable, malformed, silent or an abort. Repeat with a granted edge. Disqualify the binding peer with only the binding volume in use, and the second site or peer after a granted edge. Exercise a broken file frame and a checked refusal requiring retirement, queue a send after deciding that retirement is needed, and separately inject a break at claim | denial sends no second entry or address call. A malformed reply gives `Protocol` and silence gives `TimedOut`, and each retires its own link. An unmapped abort gives `Protocol` and keeps the link. A generic failure keeps its result even if earlier tickets were lost. An unusable site or disallowed peer gives `Offline` with no file call for that name. A failed location leaves the file link alone. The checked refusal keeps its link through claim and write with no send. Retire as required even if claim changes the answer. A later eligible request can reconnect | crossing link settlement | look up the target before the selecting edge; leave the peer check to the send guard; retire the file link on a refused location; claim earlier tickets for a generic call failure; retire a checked refusal before claim; send on the held link; stop the mount on any retirement |
| F68 | at depth 32 read an unaligned 1 MiB with full holding directories. Reach and then exceed each record, chain-byte, user, ticket, proof-byte and id bound. Reach the deadline on a later edge. Inject policy or permit loss and veto with crossing work in flight | the bounds of 5.1 and section 6 hold, with four exact data fetches if the whole 1 MiB fits before EOF. Refuse before work that needs an exhausted reservation and release failed reservations. The deadline ends the sequence even at depth, and lasting closure ends the mount | crossing budgets and stop rules | size for one volume; reserve record bytes or user counts only after write; relax the deadline with depth; reopen after lasting closure |
| F69 | FORGET the holder, crossed root and open node to zero under file and directory handles. Use and try to open the forgotten ids; then look up again. Release siblings in turn and use a surviving sibling. Release the last user and a finished handle. Refuse an open or page at settlement and repeat with an uncertain write | handles replay from their own chain. The old ids cannot admit a caller operation or open. A new lookup gets a new id. Release drops one user and frees only unused prefixes. No RPC for FORGET or RELEASE. No ghost user or cookie, and an uncertain write ends the mount | chain lifetimes | pin forgotten nodes for replay; admit an open by its saved node id; free a shared prefix early; drop a finished handle's user twice; keep a ghost user from a failed write |
| F70 | change each location value in either volume on a read, handle attributes or directory page, including the empty last one. Pair a known difference with a missing value in the same accepted entry or a route that would fail. Separately make the binding route unusable with a difference waiting in the second entry. Restore both, try the handle and its cookies again, and use an independent handle and node. Also lose and restore rights alone | a difference in a reached entry gives `Stale` and immediately finishes only that handle and its cookies. A binding failure stops before the second entry and finishes nothing. Missing evidence or lost rights alone allow recovery, and a restore repeating all three values can pass | per-volume open comparison | compare only the target or current route; report missing evidence before a known difference in that entry; keep cookies after finishing; finish an independent handle |
| F71 | search at an entrance and below it, with holder, replayed root and final rights varied independently. Refuse an earlier edge. For search at an entrance, replay its root as a directory with extent 2,048 and data version 1. Use that full file id in final status, with agreed masks containing `l`. In separate runs change only the final kind to file, only the final extent to 4,096, or only the final data version to 2, keeping the other two fields as in replay. Below an entrance, search on a file, a symbolic link, kind 3 without execute bits, an unknown kind, a directory with unequal masks and an object with unqualified extent. Repeat each of the six below-entrance refusals with a break on a replay ticket before the last check. Break a held success too, and substitute the deciding status at claim on a grant and a denial | as 5.8, point 4. The final status decides search after replay and agreement. Each disagreement on the same entrance root gives `Stale`. The six below-entrance refusals give `Access`, `Access`, `NotSupported`, `NotSupported`, `Access` and `Protocol`, respectively, without any final data or text fetch. A refused edge stops before final status. Each altered proof gives `Stale`. No grant is recorded | crossed search answers | use the holder or replayed root's grant for the final answer; skip replay, agreement or the crossing check; drop the proof on a refusal; follow a kind-3 node on search |
| F72 | two-volume startup with first-contact 65538 and 213 before the binding root reply, including with the lab send limit. Cross the first root with 213 and give it a malformed reply, cross the repeat or the second root, or reach the sending mark during the first reply's final ACK | a valid crossed first reply repeats once on the same link within the original startup deadline, for seven calls total. The malformed crossed reply gives `Stale` after five calls. A crossed repeat or second root gives `Stale` after six. At the mark the lab cuts off after five calls | two-volume first contact | suppress the repeat, repeat a malformed reply or a later root, or send a repeat after the mark |
| F73 | list mixed files and directories with clean replies. Include two names for one file id, distinct uniquifiers, a nonzero cookie and an entry that fits the VFS budget but is cut by FUSE padding. Repeat on a crossed volume and an empty end page | the sent vectors contain exactly the fitting names' ids in order and in their own volume, at most 32 per call. Each encoded kind matches its fitting name, including both names for one id. Fit leaves the token usable for one encoding, with the same prefix, end and cookies as without kinds. No call at the empty end | page and item pairing; D fitting prefix; K crossed page | use the binding volume or the display number as identity; deduplicate or shift the items; consume the token or ignore padding while finding the fit |
| F74 | change each count alone in a full-length Rx-completed reply, or truncate a record. For the trailing-octet case supply the completed body directly to settlement past the Rx cap check. Queue an allowed completion ACK for each completed reply. Separately send one octet over the cap through Rx or supply a handed Rx protocol violation. Keep a later batch eligible. Exercise the post-decision send stop in an owner fixture with ready ACK and callback reply actions and with the ordinary send checks passing | drain the completion ACK before checking the body. The length or the altered count refuses the completed body before item decoding. Rx rejects the oversized reply with `ReplyTooLarge` before completion. At the failure decision stop sends, set the skip memo and defer retirement. The failed and later batches are unknown. The page and cookies go out if the proof passes, then the link retires | bulk framing and transport failure | suppress an allowed completion ACK because its body fails; omit either count check, the exact length check or the Rx cap; treat a handed Rx protocol violation as an ordinary failure; retire before claim; send an ACK or callback reply after the decision |
| F75 | return kind 3 for a link and a mount point, with and without execute bits, beside clean file and directory items | each kind-3 entry is unknown without a text fetch or crossing. The other items keep their kinds | K entry types | infer a link or directory from kind 3, mode or text |
| F76 | put distinctive rights, mode, times, version, promise and volume words into a clean batch. Inspect the proof and tickets used at claim. Follow the page with lookup, attributes and access, with different answers or a denial | only the kinds reach READDIR. Claim uses just the original page's proof and tickets. Later calls go to the server and give their own answers. There is no retained grant, attribute, proof or trust from the batch | kinds stay in the page | mint or reuse a grant, keep attributes, install a callback promise or consult the reply at claim |
| F77 | give two silences before expiry on successive links for the same key. Repeat with a clean first batch before the second silence, or with a page between the silences. In that page, follow a clean batch with a matched abort or a one-off `NotSent`, leaving a further batch ready within the send bounds. Separately complete the intervening page with only doubtful replies or with a clean and a doubtful reply. Also test −455 on time and late, first-silence expiry, skip expiry and a different key. Once the status-bearing F2 table exists, query F2 selection with a live kinds skip and, separately, query kind eligibility with a live F2 memo | one silence permits another try. An abort or unsent batch stops the page and keeps the link. Only the full page with a clean reply clears the live first silence. Two silences before expiry with no such page set the skip. Every matched abort, including −455, leaves the record as it was and the next page can try again. Expiry and a different key allow a try. F2 and the kind entry do not affect each other's selection. The mount sends no fallback | kind record and skip | skip after one silence; clear on a partial or wholly doubtful page; keep a silence after a completed page with a clean reply; send another batch after an abort or unsent call; count an expired silence; key by link; let either memo drive the other's selection |
| F78 | with an empty record, reach the kind deadline during a silent handed call. Separately receive a well-framed reply, a short reply, a full-length reply with either count changed alone, or a matched abort (also −455) before the deadline but settle after it, with a first silence recorded and another batch left. Repeat the malformed cases with an empty record, and the well-framed case on the last batch after a clean batch. On the silence path exercise the isolated send-stop check of F74. Between a deferred retirement decision and claim separately inject cancellation, cutoff, clock fault, permit or policy loss, admission loss and actual link closure. In the reset case make the packet first readable at the last drain | stop kind work and leave this and any later batch unknown. Silence records a strike and a malformed discarded reply sets the skip, even on an empty record. In both cases the link is held without sends through the last check and write, even if the write is a substituted error, then retires before another request. The well-framed discarded reply and late-settled abort keep the link. A matched abort leaves the first silence in place even if settled late. A well-framed discarded reply clears it only if the reply completes the page with the earlier clean batch. A crossed ticket, real closure or failed check still prevents the page. Cutoff prevents the write | optional settlement; L cutoff | spend the listing's deadline on kinds; retire or count silence on a well-framed on-time reply or matched abort; let a matched abort set or clear the kind record; ignore bad framing or counts at late settlement; treat the well-framed discarded reply as missing when deciding whether all batches completed; retire before claim; send after decision; skip the last drain; publish after a crossed ticket or real closure |
| F79 | send a complete reply with a clean file item and a clean directory item reversed. Request the objects afterwards, with fresh kinds and rights that differ from the swapped items | each hint is taken at its position. Later calls address the original ids and use only their own answers and grants | positional residual | use a hint as an identity, a grant or the basis for skipping a later fetch |
| F80 | run the nested 128-name kernel workload in 10.5, with varied raw status words. Run plain `ls` and `find -type f` on both Ubuntu releases and GNU 9.4 `ls -l` on 24.04 only | correct results and the fixed call bounds. The encoded READDIR entries give the file kind for the 128 names | K listing calls | erase kinds in a nested directory; reuse attributes or omit a fresh status; issue a kind batch at end |
| F81 | list a nested directory containing a subdirectory, two names for one file, different owner values and varied w5 and w10 to w12. Repeat in the crossed volume. Include a raw w14 beyond the WT1 range | every file and directory with qualified size and client time gives its kind. The calls use the nested directory's own volume | nested kinds and raw status | require a root's fixed value at each raw position in turn, apply WT1 to w14 or use the wrong volume |
| F82 | start with a clean reply and a clean following batch. In separate cases set status w0 to 0 or 2, w1 to 0 or 4, w2 to 0, each of w16 to w20 to 1, callback w0 to 0 or 2, or callback w2 to 0 or 1. Use first, middle and last items for each case. Set each of the five volume tail words to 1 alone in separate cases | each altered batch is wholly unknown. A later clean batch gives its kinds. The decoded refusal keeps the link and sets no skip memo | one case per success check | omit a check, accept any nonzero value for an exact word or allow either unsupported kind |
| F83 | within an otherwise clean batch set w3 to 2³¹ on one regular file. In a separate case set w13 out of the WT1 range on one item. Try them at first, middle and last positions, and check a clean second batch. Ask for the affected object's attributes with an otherwise clean fresh status carrying the same failed bound | only that item is unknown in each batch case. All neighbours and the clean second batch give their kinds. The link stays open and no silence or skip is recorded. The fresh attributes call gives `Protocol` for the failed size or time check | size and time are local to the item | give the unqualified item's kind; discard the clean neighbours; retire the link or record a failure for this bound; bypass the size or time check on a later status |
| F84 | obtain kinds for page one. While the next page has tickets, inject a break for a child from page one during the last drain. Repeat during a read of an unrelated file and with a break before the first ticket as control | the break advances the same count, crosses the held fileserver tickets and gives `Stale`. The control leaves the later tickets usable | child breaks during another request | count only a break for the directory or the object being read; ignore the packet at the last drain |
| F85 | call for kinds twice on the same held page after a valid first call, or call with no held page, with zero, or with a count larger than the page. In the driver fit at least two entries and observe the order of the kinds call, edits and encoding. Repeat with a short or long result containing a known kind | `Protocol` for the bad call or result, and no kind send for an invalid call. With a valid result the driver applies the kinds before encoding the page. With the wrong length it encodes the error and settles the same request without editing or encoding the page | runner; D fit, kinds and encoding order | truncate an impossible prefix, answer twice, encode first or partially apply the wrong result length |
| F86 | start with an initial kind interval of 500 ms, then one tick less. In a separate run an honest model answers the first batch after more than half of the interval, before its end. Check a new batch at exactly half remaining, then just below it, and after a would-block before half with a retry that can send just below half. Keep the ordinary send guards, including the margin, satisfied at each candidate hand-off | at 500 ms the first batch starts. Below it no kind call is made. A slow good batch gives its kinds. A later batch starts at half. Less time means no hand-off, unknown remaining kinds, and no retirement or skip | kind time limits | start below the minimum interval; send with less than half the interval left; use a half-time refusal as a handed timeout |
| F87 | lose one handed request packet and let that Rx call stay silent through the kind deadline. Before the first-silence record expires, ask for the next page under the same key and answer its kind call with a clean reply | only the failed page's remaining kinds are unknown. No second logical kind call is submitted on its held link, which retires after the write. The next page sends on a fresh link and gives the returned kinds | K one lost request | suppress kinds on the next page or retry the lost call on the held link |
| F88 | during a handed kind call separately fire local cancel, fail a clock sample, raise clock doubt or close the live link. Also lose policy, permit or admission while the call is handed | the original page gives the local error after the last deadline check, or the cutoff stops submission. None of these events records silence or skip | kind call local ends and closure | treat any of these as silence or as a handed Rx protocol violation that sets the skip, or publish the page despite the refusal |
| F89 | give the request 1,750 ms left at the fit sample and keep a handed batch silent. Separately set the send margin above an otherwise eligible kind interval or make each deadline calculation fail alone. Observe the decision at fit, before submission to the owner | the kind deadline is 750 ms after the fit sample and bounds the silent call. The margin fails at fit. Each arithmetic failure rejects deadline construction before the interval or send checks. The refusal cases leave all kinds unknown with no submission, hand-off or kind failure recorded | kind deadline construction | use a full second despite the request deadline, rely on the owner's later margin check or use unchecked arithmetic |
| F90 | cross a held fileserver page ticket while Batch 1 is active. Separately cross it after fit and before Batch 1 starts, and after Batch 1 settles cleanly but before Batch 2 starts, so the next kind call has no crossed ticket of its own. In each case keep the next batch ready within the send bounds | no hand-off for Batch 1 when crossed before it starts, or for Batch 2 in either of the other cases. The original page fails the last check with `Stale` | held page tickets before each batch | defer the page ticket check until claim or check only the kind call's ticket |
| F91 | make the driver fit zero entries on a `Continues` page | `EINVAL` with no call to `directory_kinds` | D zero fit | ask for kinds at zero fit or encode an empty success |
| F92 | run callbacks.md 5.1.1's packet cases in the model and on the service loop, and its loss cases on an owner with idle service (5.10, point 3). Repeat with a break, a loss report (idle service only) or just the harmless control in the final drain. Fill a drain with uncounted input | the break crosses the ticket, and so does the loss report with idle service (the silent mount keeps 5.10, point 5's allowance). The control succeeds if the drain rests. A full drain refuses. The model marks unreported loss as lost and refuses success (Rx Q28) | receive through claim | compare before draining, treat the limit as empty, or equate drained with loss-free |

## 8. Security

1. **Someone on the path** can forge every answer: false names and bytes for
   the one permitted user, refused requests, finished handles. In the route
   trial a forged pair can route this user's later requests until its end
   (5.6, point 9). In the combined trial an old name or false absence
   can be claimed for at most 30 boot seconds from first send.
   Tokens and other users' state stay isolated
   `[ADR 0004 C19.1: Firm]`.
2. **A host off the path** can raise the suspect count or fill the socket, and
   so stop the mount from serving. It fails closed. ADR 0015, row 3, keeps the
   port unreachable until that is bounded.
3. **A hostile file server** can send any length, version, name or directory,
   and make each request last its full deadline. 5.1 and 5.3 bound it.
4. **Another local user** reaches the mount because of `allow_other`. The core
   refuses the uid. What a kernel answers by itself is not measured, hence
   5.11, point 2.
   ADR 0020 separately gates path refusal for the personal mount and
   tests passed descriptors apart.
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
| C16.1, C16.2 | F18, F19, F21, F25, F39, F71, F78, F84, F88, F90, F92 |
| C16.3 | F2, F5 to F8, F18, F74, F78, F85, F92 |
| C18.1, C18.7 | F15, F55 |
| C19.1, C20.1 as ADR 0016, point 3, narrows it | F20, F76, F79, F80; `nothing_is_reused`: each answer comes from its own request's calls. The kept kind-call record rests on the same point, as amended for #625 |
| C22.2, C22.6 | F22, F24, F76, F79, F80 |
| C22.7 as ADR 0016 has it | F6, F29, F40 to F45, F73 |
| C24.3, C24.7 | F29, F39 |
| C33.7 | F3, F31 |
| C37.1, C37.5 | F1, F2, F95, F96 |
| C46.4, L1.2 | F23, F24, F26, F40, F44, F46, F74, F75, F79, F81 to F83, F85, F91; `absent_times_stay_absent` |
| N28.4 | F25, F71 |
| N41.4, N41.9 | F17 |
| L1.7 | F3, F19, F49 to F53, F78, F86, F89 |
| L3.1 to L3.3 | K `set_uid_root_gains_nothing` |
| L4.1, L4.3, L5.1 to L5.3 | tests that exist: in `ironafs-fuse` those of the INIT, OPEN and OPENDIR replies and `entry_and_attr_timeouts_are_zero`; in `ironafs-os` the mount options of `the_mount_serves_a_getattr_request` |
| O24.1, L7.1 | F53, F54 |
| ADR 0015, points 2 and 5 | F36, F48, F74, F78, F88 |
| ADR 0015, point 6 | F92 |
| ADR 0015, "Prerequisites", lab mount | 5.11, point 7 and F56 to F61, and with idle service F93 to F97, both tables of callbacks.md, "The single-threaded mount", the idle reply cases of rx.md, A33, the applicable loss cases of its Q28 on models, and the terminal stops of 5.10, point 3, on the exact run revision |
| ADR 0016, point 3, lab crossing | F62 to F72 and the crossing cases in 10.5 |
| Outside cutoff and detach, 5.4, point 6 | F98 |
| ADR 0019, points 1 and 2 | [CA3 and CA4](cache.md#105-acceptance-cases) check trial retirement and the local kept page's last check. |
| Personal stop, 5.4a (C13.4, L7.3, L37.1) | 10.5 tests passed handles, failure on the old connection and detach timing on recorded builds. Q2–Q3 carry the cache and mapping gates (C15.5), and Q7 carries C18.7. The launcher specification required by ADR 0020 decision 4 owns privilege, flag and target checks. ADR 0005 points 2 and 7 gate direct calls in 5.4a point 8 and Q9. |
| ADR 0021, points 1 and 5 | VR1 |
| ADR 0021, point 2 | VR1–VR6, VR9 |
| ADR 0021, point 3 | VR7–VR8 |
| ADR 0021, point 4 | VR9 |
| ADR 0022, combined scope, claim, slots and kinds | [KN1–KN6](#kept-directory-names) |
| Bounded kind-call record, 5.10, point 1 | F74, F77, F78, F82, F83, F87, F88 |

## 10. Tests

But for those that section 9 calls existing, each name is one to write.

### 10.1 to 10.4 Vectors, round trips, rejects, fuzzing

Do not apply: this page defines no bytes. The cookie of 5.9 never leaves the
machine; `cookie_round_trip` covers its largest mark and position, and
F41 what is refused.

### 10.5 Acceptance cases

#### Kept volume routes

Use separate builds as defined in [§5.11, point 3](#511-where-it-may-run).

Run each plant separately on the direct owner with models and older checks
in place. Assert in pure state where owner checks could mask a plant. Run
applicable F92 to F97 cases with a pair and dependent work present.

| Case | Must be seen | Planted fault |
|---|---|---|
| VR1 Scope | Startup misses. Two names share one peer. Check key, peer and replay of holder, text, root and rights. Listing and personal builds route fresh. The trials require separate builds. | Retain a startup pair. Return the other name's slot. Skip each key, peer or replay check. Enable reuse in each other build or combine trials. |
| VR2 Bound | Block 527, hand off, retransmit, delay 533 and hit twice. Assert stamps, stored end and bad stamp or overflow refusal in pure state. Live before expiry, expired at equality. Miss below point 9's threshold, hit at it. Check each later call's cap, including second-name 527 and 533 and later reads, and proof with either borrowed end first. Expiry alone gives `Stale` at required calls, use and claim. Earlier deadline or stop wins. Shorten kinds and allow a live page with unknown kinds. | Stamp on block, retransmission, 533 (for 527) or reply. Ignore either invalid stamp, overflow or the mark. Use 31 s, renew on hit or accept equality. Use the send margin at selection or reject equality there. Cap only the first later call or take the later end. Skip each expiry check, change its error or let expiry trump deadline or stop. Ignore the kind cap or refuse a live page for unsent kinds. |
| VR3 Admission | Only a later send replaces an unborrowed pair, including at equal boot stamps. Refuse expiry, incomplete pair, unknown open values, unqualified layout and release flag. | Keep the older pair, accept an earlier or duplicate send, ignore serial order, replace a borrowed slot or admit each refused candidate. |
| VR4 Network and clock | Fence network or endpoint change between calls, after a hit and at final drain. After a network change at final drain, the next request for that name finds the slot gone. Fault, doubt change and sleep across expiry defeat proof. Assert the final-drain network fence, endpoint change and clock fault in pure state. Rebind stops the run. | Skip each fence at each stage. Ignore fault or doubt, use awake time or continue on rebind. |
| VR5 Count and period | Break, reset, loss and gap defeat file tickets while bare pairs survive. Period loss closes the link and ends its pairs. In pure state, Closing and stop fence pairs. Check listing count and period. | Skip each file fence, drop bare pairs on count advance, keep the link on period loss, allow use in Closing or stop or skip either listing check. |
| VR6 Links and claim | Admit paired checked calls and a live qualified file link. Assert UUID matching for admission in pure state. Check links, permits and serial at selection and claim. Check proof at hand-off, use and claim of success, object errors and EOF. Claimed writes can finish. Published identities and rights ceilings stand. | Admit early. Accept a swapped 527 and 533 pair or skip UUID matching. Select a replaced file link or skip each link, permit or serial check in pair state. Skip each proof check, attach new proof to old replies or recheck after claim. Change an identity or widen a rights ceiling on refresh. |
| VR7 File failure | On miss and hit, matched abort keeps link and pair. Loss or malformed reply ends link and slots, after write for deferred kinds. No location evidence or refresh. Later requests miss after retirement. | Record a file failure as location evidence. Evict on abort or refresh on any failure. Skip link retirement or slot invalidation. Retire early for kinds. |
| VR8 Identity comparison | On miss, a known handle difference, recorded-id mismatch or equal ids gives `Stale` before site refusal or 533. Unequal usable site UUIDs give `Stale` before 533. On hit, an old handle gets `Stale` against a newer pair installed by a request without a handle. Vary the read-only id, read/write id and UUID separately in one-volume and second-name cases. Use pure state for the one-volume read/write id and second-name UUID changes. Only the affected handle and cookies end, even on write failure. The valid borrowed pair stays. In pure state compare earlier entries alone and assert that a rejected pair stays out. Missing or malformed evidence proves no difference. | Skip a known value or the hit comparison, compare only open values or compare after site refusal. Evict the valid pair, retire all handles, leave handle or cookies live, wait for the write, admit the rejected pair or treat missing or malformed evidence as change. |
| VR9 Bytes | Check layout and capacity on target, one slot per name. At full load fresh and safety room come first. Serve fresh on staging, slot or allocation refusal or excess. Free ended slots at selection or link retirement. Cancel releases staging. At stop fence then free. Return charges after freeing. Only the [detached allocation probe](../reviews/2026-12-30-66-mount-fixed-storage.md#known-limits) outside the tree catches “allocate in cleanup”. | Take a slot first, skip each room or allocation check, allow two slots for a name, omit each cleanup, free before fencing, return a charge early or late, or allocate in cleanup. |

Pair model and lab replays on one volume with clean replies, a stable
network and the same kernel, utility, fixture and request mix. Record page
counts and READ lengths. Count logical calls outside startup and teardown,
with retransmissions and service traffic separate. Cold starts empty. The
repeat estimates assume a live pair throughout. Measure misses, expiry-only
`Stale`, time and memory under [ADR 0021](../adr/0021-kept-volume-routes-lab-trial.md#trial-measurement).

Fresh LOOKUP costs 5 calls (pair, parent status and data, child status).
GETATTR, STATX and OPENDIR cost 3 (pair and status). READDIR costs 4 plus
one kind call per group of up to 32 names when time allows (5.9), none at
EOF. OPEN and READ up to 262,144 bytes cost 4 (pair, status and fetch or
read proof). Larger reads can add calls (§6). Subtract 2 on a hit.

| Command and trace used for the estimate | Fresh routes | Kept routes cold | Kept routes repeat |
|---|---:|---:|---:|
| `ls` 768, B10 GNU model mix: 2 LOOKUP, 3 status-only requests and 3 pages including EOF | 31 + kinds | 17 + kinds | 15 + kinds |
| `ls` 768, same non-page mix with six pages of 128 names and EOF | 71 | 49 | 47 |
| `ls -l` 768, lab call mix: 1,543 LOOKUP, 771 status-only requests, 7 pages and 24 kind calls | 10,080 | 5,440 | 5,438 |
| 64 small files, each with 2 LOOKUP, OPEN, one data READ and one EOF READ | 1,408 | 770 | 768 |
| One 4,500,000-byte file, 2 LOOKUP, OPEN, 1,099 data READs of up to 4,096 bytes and one EOF READ | 4,414 | 2,210 | 2,208 |

Add 24 or 25 kind calls for B10's page split, or four per nonempty page
with 128 names. `ls -l` has 2,321 pairs and 1,550 whole directory fetches.
Small and large file traces need 320 and 1,103 fresh pairs. Record actual
traces, including any extra stat calls or refreshes.

#### Kept directory names

Run the applicable CA and VR cases with combined dependencies and in
their original modes. Assert each plant separately with the older checks
in place. Assert in pure state where an owner or decoder check could
mask a plant.

| Case | Must be seen | Planted fault |
|---|---|---|
| KN1 Scope and admission | Without trial selection, LOOKUP uses fresh proof and keeps no image or route. Cold LOOKUP fills the parent. A page or LOOKUP fills the listed directory. Both stay. In pure state vary reader, binding, credential generation, cell, protocol, each configuration half, protection profile, volume id, incarnation, vnode and uniquifier separately. Supply one operation's grant without the other's. | Allow crossings or default enablement, require a listing before LOOKUP fill, infer one grant from the other or skip each key comparison. |
| KN2 Claim and time | End each dependency alone at selection, hand-off, after a wait, at installation and at claim, including absence and EOF. Cover all six claim rows and a same-target serial substitution. Block the original 527 before its first send. After a count advance the old bare route serves OPENDIR and LOOKUP fresh but neither retains proof. With less than 3 s left on a held parent route, a positive hit asks fresh 527 and 533 for its child without replacing the parent slot. Check equality and deadline/stop ties. | Skip each check, restamp 527, drop the bare route on break, retain proof from the crossed pair, use the near-end pair for the child or replace the parent slot, renew on replacement or use the later deadline. |
| KN3 Names and fallback | A hit asks fresh child status. Whole-image absence makes no RPC. Observe zero index access before authority and exercise incomplete images in pure state. Expire or defeat just the parent with the child's ticket still live, then fence just the child. Check the child's object refusal. Try a staged LOOKUP fill with a generic child failure or lower parent version. Show one fresh retry inside answer, none from check, and expiry-only Stale without a new route when the borrow has ended. | Touch the index before grant, infer absence from a prefix, reuse child status, omit either proof, map a child refusal to absence, install on generic failure, lower version, replacement or rejected write, or retry at claim or after route expiry. |
| KN4 Pins and bytes | Cover same-key replacement, free slot, oldest defeated/expired, oldest eligible unpinned, two pins, a refused restart, EOF, release and comparison pressure. Stage a third directory against two full unpinned slots. With two eligible slots, a hit on the older leaves it first for replacement. Inspect both old images at claim and after an unaccepted write. On acceptance observe the swap and charges, with no allocation. | Duplicate a key, evict a pin, release at EOF, reorder on hit, reclaim before T7, overwrite the destination before accepted settlement, allocate on swap or spend fresh room on retention. |
| KN5 Incarnation and rights | Keep the raw record with a route alone, an eligible open alone, and an expired, pinned image after route expiry. Vary raw words after a count advance and with unusable site. On checked differences, T7 and T8, retire all trial handles and the live route pair even on unaccepted write. Check grant defeat and the T8/rights/version order. | Drop the record while a holder remains, rebuild raw evidence from a hit, skip a word or filter by count, retire only the finder, retain or admit the pair, keep a defeated grant or reverse error order. |
| KN6 Kinds and gate | Run F73–F91 as applicable on kept pages. Give the fitting prefix of known entries on a clean repeat and no batch at EOF. Lose a kind reply and check unknowns, deferred retirement and the next request. Run Ubuntu 26.04 plain `ls` with and without hints. Refuse retention for every unqualified promise form and every out-of-range word: zero, negative, just below and just above the evidenced range. | Always erase kept-page kinds, retain kind or attributes from a batch, ignore the earlier proof end, retire early or accept each unqualified lifetime. |

##### Calls for kept names

Counts exclude mount startup, teardown, callback traffic and retransmits.
Cold starts empty. Warm assumes both images, grants and the route stay
live. A fresh miss needs one qualifying route pair when none is usable.
These are clean runs with two ordinary directories, grants for both
operations, successful kind replies where enabled and enough time to
send them. Cold pays two route calls and four calls for two directory
fills. Repeat pays neither. One fresh status remains for each positive
LOOKUP and each status-only request. File OPEN and each READ still cost
two file calls. Add one kind call per group of up to 32 fitting names.

M is measured, E is estimated, including counts calculated from the
stated mix, and — means no matching evidence. Entries are cold / repeat
where cache state is known or assumed. B10 is a model run before kinds.
The inventory's seven-page lab mix is distinct from B10.

| Venue and workload | Today | Routes | Combined, request-local kinds | Standard client |
|---|---:|---:|---:|---:|
| Lab mix, `ls -l` 768 (distro unrecorded here) | 10,080 E / 10,080 E | 5,440 E / 5,438 E | 2,344 E / 2,338 E | 31 M in 48 ms (closed lab, 2026-12-29, cold unverified) |
| Debian 13, `ls` 768 | — / — | — / — | — / — | — / — |
| Debian 13, `ls -l` 768 | — / — | — / — | — / — | — / — |
| Ubuntu 24.04 B10 mix, `ls` 768 with kinds added | 55–56 E / 55–56 E | 41–42 E / 39–40 E | 35–36 E / 29–30 E | — / — |
| Ubuntu 24.04 B10 mix, `ls -l` 768 with kinds added | 10,049–10,050 E / 10,049–10,050 E | 5,423–5,424 E / 5,421–5,422 E | 2,341–2,342 E / 2,335–2,336 E | — / — |
| Ubuntu 26.04, `ls` 768, estimated known-kind mix | 79–80 E / 79–80 E | 53–54 E / 51–52 E | 41–42 E / 35–36 E | — / — |
| Ubuntu 26.04, `ls -l` 768, known kinds | — / — | — / — | — / — | — / — |
| Ubuntu 26.04 B10, `ls` 768, kinds omitted | 6,199 M / 6,199 E | 3,101 E / 3,099 E | 1,553 E / 1,547 E | — / — |
| Ubuntu 26.04 B10, `ls -l` 768, kinds omitted | 27,687 M / 27,687 E | 15,381 E / 15,379 E | 6,157 E / 6,151 E | — / — |
| Debian 13, Ubuntu 24.04 and 26.04, 64 small files (model per venue) | 1,408 E / 1,408 E | 770 E / 768 E | 518 E / 512 E | — / — |

B10 on Ubuntu 24.04 measured 31 and 10,025 calls before kinds.
An equivalent request mix with those hints omitted gives 11 / 5 and
2,317 / 2,311 for the combined build (E). Ubuntu 26.04's known-kind
128-name fixture has a 55-call plain listing bound. The 768-name
plain estimate removes one LOOKUP and one STATX per name from B10's
unknown-kind mix and adds 24–25 kind calls. With already kept kinds
the combined repeat would take 11 calls (E) in that mix. The observed
known-kind totals and standard-client figures need the paired run.
At an unchanged request mix, qualified kept kinds would leave cold
unchanged and remove 24–25 calls on repeat for the three-page listing,
or 24 for the seven-page listing (2,314 E on the long repeat).
With no kind queries and no kept hints, Ubuntu 26.04 can pay the
unknown-kind row. Kind work can be skipped with less than 1.5 s of
proof left. Add any batches sent that yielded no useful hint.
The small-file model uses two LOOKUPs, one OPEN and two READs per file,
with no preceding READDIR or extra stat.

The remaining lab long-listing repeat has 1,543 child statuses and 771
status-only requests, one of them OPENDIR, and 24 kind calls. Valid
kernel name and attribute entries could remove up to 1,543 LOOKUP and
770 GETATTR calls on a warm run. Kept attributes could save up to
2,313 status calls when those requests reach the core and the server
evidence permits reuse. These savings overlap. Batching 768 distinct child statuses in
groups of 32 could replace 768 calls with 24, saving 744 if the needed
statuses can be obtained and used together. These are counts of affected
calls, with further evidence and decisions required.

#### Mount service

For idle service, record the wait, receipt, claim and stop order. Use
[seams 5.7a, point 8](seams-and-scheduling.md#57a-the-linux-mount-owners-wait)
for wake, interval and dispatch cases. Run each plant separately.

| Id and venue | Must be seen | Planted fault |
|---|---|---|
| F93 kernel mount | With the actual opener, let a ready request withdraw before receive. Read `WouldBlock`, return to the owner step and serve the next request. See seams 5.7a, points 5 and 8 | treat `WouldBlock` as EOF |
| F94 model | Refuse an unsupported idle transport at startup. On a supported transport, hold the device empty after INIT beyond the helper's interval. Splice quiet timeouts and UDP-only wakes into the wait. The child next receives only on device readiness and still serves the request | accept unsupported, return to receive on a timeout or UDP-only wake, or arm the helper on an empty check |
| F95 model | Wake for a READ. Let the first DATA return `WouldBlock`. Retry with the hand-off margin still left before the original deadline. Deliver the result after that deadline. Complete the request with `TimedOut` and no bytes | rebuild the deadline from a fresh sample at the retry |
| F96a model | Fail boot, awake and wall reads separately, including inside the short pause. In a request run, pair a fault with the stop signal before writing. Terminal stop beats ordinary stop and writes nothing. Both Rx roles see the fault and the mount exits even if the clock recovers. Also inject exhaustion and a needed rebind | write the held reply on terminal stop, continue after clock recovery, or omit `ClockFault` on either Rx role |
| F96b model | Return `ClockFailed` from the short pause with a sustained fault or a doubt rise alone. Observe exit without another wait | retry the pause |
| F97a local sockets | Stage an ACK and a callback reply and fire stop while idle or with a read held. Observe no new packet, and revocation, purge and socket close before the device write | write the stop reply before closing the owner, or send the staged ACK or callback reply after stop |
| F97b model | Stop while idle and hold Closing. The armed helper ends the child at its bound | leave the helper resting |
| F97c model | Stop before claim. Check `Interrupted` before the request deadline and its error after it. Finish a received release or forget. A policy refusal at the last check writes `Stale` after the owner closes. Separately latch stop between claim and write. Write the claimed reply once, then stop before the next request | use the staged success before claim, write `Interrupted` after the deadline or for the policy refusal, skip the received release or forget, or ask `stopped` again before the claimed write |
| F97d model | Call `stop` twice. See the same result and one Closing. Observe zero handle and node holds before child exit | run Closing again, or skip release of the binding's holds |
| F97e model | Return a short write for the final device reply. Observe one write attempt and a failed exit | retry the uncertain write |
| F97f model | With clean Closing and accepted writes, 0 or `ENODEV` succeeds. Also require one receive after each device error or hangup hint. Another receive error fails. Exercise each wait failure of seams 5.7a, point 6. The first failure ends the wait. A set stop latch wins and the child fails | skip the receive on a device hint, treat 0 or `ENODEV` as an error, treat another receive error as EOF, treat device invalidity as readiness, ignore or retry a wait failure, report one as success, or let a device end or wait failure override a latched stop |
| F97g kernel mount | An outside unmount with clean Closing and accepted writes succeeds. DESTROY succeeds on a kernel that sends it if Closing is clean and its write is accepted. A stop signal, refused INIT, terminal stop, failed Closing or uncertain write fails. Check detach and F59 | report a stop signal as success, or ignore a Closing veto after a clean device end |
| F97h local sockets | Stage a callback reply and receive DESTROY. Drop the queued callback reply and close the socket before replying to DESTROY | answer DESTROY before closing the owner |

F98 checks 5.4, point 6. Run each plant separately. The kernel cases
use an outside probe in the isolated fixture, as in #554. They do not
hold a reply buffer of the client itself. Run the
[finite model](../reviews/evidence/555/README.md) separately.

| Id and venue | Must be seen | Planted fault |
|---|---|---|
| F98a model servers | Hold the claimed reply after `check`, as in F97c. Latch the test stop. Write and settle the reply once, then stop before another request | ask `stopped` again before the claimed write |
| F98a finite model | A helper cutoff can leave the child present at the mark. No service occurs while the write is held. After effective kill, even a whole late return cannot record, serve or send | service while held; allow late service after kill |
| F98b parent with stubbed child and umount | Keep the child unreapable at the mark. Repeat past the lab end, on a failed sample and on a successful sample with boot doubt. Request kill before force. Doubt drops the lab cap and keeps the awake bound. Fail a sample or wait during detach too. After failure check child and command exit once without blocking. Report status 1 “cut off” and name unconfirmed detach and unreaped processes. Hold the force command past each bound and check that it is named | wait for child exit; reverse kill and detach; skip force on failed sample; wait on after failure; end the awake wait on boot doubt; apply the lab cap past the end or with boot doubt; wait for the hung command; omit its name at the bound |
| F98c parent with stubs | A clean exit before the mark succeeds with timely detach, including if ordinary umount fails in time and lazy detach succeeds. If ordinary umount times out, report status 1 and name the unreaped command even after lazy detach succeeds. A late exit fails. A child abort reports “cut off”. Early helper failure and unproved detach fail | use detach success as the exit status; skip ordinary detach; lose the timeout failure or the unreaped command name |
| F98d parent with stubs | Replace the mount ID before the mark and refuse detach. With the original ID, record only its path as the detach target | ignore mount ID; also detach the sibling |
| F98e outside kernel probe | Withhold a reply page. Run the actual forced-lazy command and record the call and flags and compare them with #554; time the reader result, detach and reaping; test with a kill request while held and separately with the server already dead. Check a sibling read in each case | omit force; also detach the sibling |
| F98f outside kernel probe | Repeat FM26 with zero attribute lifetime in buffered mode. Record marker bytes or errors on the old descriptor and mapping after abort with the server alive, then with the server ended | omit cache priming and accept the round as reached |

On a real kernel mount, under 5.11, with the model servers in the child:

| Case | Must be seen |
|---|---|
| `ls` of the root, of a directory that needs several pages, and of an empty one | every name once, in the directory's order when unsorted |
| `cat` of an empty file, of one byte, of exactly one piece, of several, of 4 MiB | the bytes, compared by digest |
| Eight 8 KiB reads of a 65,536-octet file on one open descriptor | matching bytes. The content READ fetches ask for (offset, count) = (0, 8,192), (8,192, 8,192), and so on through (57,344, 8,192), or their exact subdivisions if the kernel splits a request. Sum the counted content octets to 65,536. The (0, 1) OPEN proof and each forwarded empty READ proof add one discarded octet apiece. Trace the total, 65,537 with OPEN alone or 65,538 with OPEN and one EOF READ `[OWN]` |
| `cat` of a generated file larger than 4 MiB | the full length and a matching digest |
| a read from the middle of that file across offset 4,194,304 | every byte in the requested range |
| `cat` of a file one byte over 2,147,221,504 | an error, no bytes |
| a missing name; `touch`, `rm`, `mv` and a write | "No such file or directory"; the errors of 5.12, and no call that could change anything |
| `cat` of the same file before and after a change at the server | the old bytes, then the new |
| symbolic links | Linux follows a relative link, reports `ENOENT` on opening a dangling link and `ELOOP` on following a loop. `ls -l` shows the dangling link. `readlink` returns the exact octets, including when they have mount-point syntax. In the one-volume mount a mount point and an entry with no execute bits and other text both list by name, while `ls -ld` and `readlink` refuse them |
| `set_uid_root_gains_nothing`: a file whose status says owner 0 and mode 4755 is started by the permitted user; the same with set-gid | the mode shown has no set-id bit, and a process so started has the user and group ids it had before. If the program does not start at all, the test fails |
| `passed_descriptor_reads`: the permitted user hands an open file to a process of another test account | that process reads through it, and is refused when it opens the file itself |
| two programs read while the server is silent, and one is interrupted | each ends within the time of 5.3, point 2 |
| unmount during a slow read | the read fails, the mount is gone, both processes end |

What the kernel asks for is recorded in each case, for Q2.

| Working directory case | Must be seen | Planted fault |
|---|---|---|
| `chdir` into an ordinary directory with lookup permission, then `chdir("..")`. Repeat entry with `fchdir` on an open descriptor | each succeeds. `getcwd` gives the directory's path, its actual parent's path after ascent, and the directory's path again after `fchdir` | refuse execute-only ACCESS in the core |
| `chdir` into a directory lacking lookup permission. Also take away the right while a process stands in that directory with a descriptor open | `chdir` and `fchdir` give `EACCES` while the right is absent. The process stays there. A lookup of a relative name requiring a fresh LOOKUP gives `EACCES` | grant directory search from mode, or reuse the earlier grant for lookup |

On the same runner with two model volumes, add these cases. Show each
failing with its planted fault, then passing with the intended behavior.

| Case | Must be seen | Planted fault |
|---|---|---|
| list and read below a crossing | the target root is a directory, its names list and a file below it matches its digest; `readlink(2)` on the crossing gives `EINVAL`, `#name.` still gives `EOPNOTSUPP`, and the symbolic-link cases still work | expose mount text as a link, or accept the `#` selector |
| `crossed_entrances_keep_linux_parents` | two holders, the same target, and matching vnode and uniquifier words in the two volumes. The entrances and same-file descendants share a device and differ in inode. A live entrance keeps its inode on repeated lookup. Paths with `..` and `openat(fd, "..")` reach the parent of each entrance. `readlink("/proc/self/fd/N")` gives the path of each held descriptor, also from a descendant and across a self-mount. `chdir` through each entrance and `fchdir` on its descriptor succeed with lookup permission. `getcwd` shows the entrance used and its holder after `chdir("..")`. Re-enter after ascent and check depth and repeat on the new path. With zero lifetimes and cache pressure, trace LOOKUP ids, names and replies. No LOOKUP for `..` | merge the two entrances or their descendant nodes, or refuse search on a crossed directory |
| cross with lookup permission on the holder but absent on the target root | looking up the entrance returns a directory. `chdir` into it fails with `EACCES` at ACCESS. Trace the replay and the final status on the target root | let the holder's grant answer search on the target |

For the working directory and crossing cases, trace ACCESS with request id,
node, mask and outcome. Match each to the location and file calls it made.
Take separate traces for `access(2)` with `X_OK`, a pathname lookup, plain
`ls`, `ls -l` and `ls -ld`. Count ACCESS and RPCs per command on each
tested kernel. Include a path through an entrance and an ordinary path.

For the lab mode use the kernel and socket cases of 5.11, point 7 and
section 7. Record the running revision, planted faults, venue and timing.
The first approved real-server mount run checked the names, attributes
and file digests twice with a pause. It recorded traffic during the pause
and how the run ended (Q6).

The approved run on 2026-12-28 verified the tail and whole-file digests
of a 4,500,011-octet file and returned three exact link targets. See
[VL/FS observation B9](vl-fs-read.md#b9-executed).

- **Exact ranges and the read proof.** The approved run from the exact
  revision observed the direct reads of VL/FS Q3a and their proofs (Q8).
  The high-offset check for the lab profile reached 2,147,090,432.
  The final 262,144 octets matched by digest in two 131,072-octet fetches.
  Range reads stay in the lab. See the [run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).
- **#593.** The run had no link with a mount point's text, because the
  standard client makes such a link into a mount point
  ([B8](vl-fs-read.md#b8-executed)). The maintainer decided on 2026-12-28
  that the kernel tests on the models are enough for that case:
  `readlink_returns_exact_model_octets` and
  `mount_point_is_refused_without_showing_a_link`. The refusal of a mount
  point was not tried on a real server either.

Crossing on the kernel with models and crossing on a real server both need
their own evidence. For each isolated lab run, renew the ADR 0015 evidence
for the exact running revision and obtain separate approval.

**OBSERVED (B11).** Both volume lookups came before the root checks.
The file server sent 65538 and 213 before its first root reply and both
were answered. Startup repeated the binding root once. Both volumes
were on the same file server. The crossing was a directory and `cd`
and listing inside it succeeded. Lookup alone allowed crossing.
Read alone and neither right led to refusal without a mount-point call.
A closed target directory refused listing. The second listing and file
digest agreed before and after the pause. No traffic crossed in that
pause. The cutoff run read the file after a longer idle period, then
ended by itself before the independent cut. The mount was gone when
checked.
See the [run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).

MISSING: a crossing to another file server, location changes on move,
restore or replacement, and late breaks from either volume. Record
location values when the fixture permits those changes. Measure depth-32
replay with full model directories. Keep the external-cutoff, idle,
silent-server and process-exit cases. Record the remaining time at the
sending mark and on detach when the recording can place both.
The cutoff recording did not decide whether two calls near the edges
of its pause fell inside it.

**Listing kinds (#625).** For F80 use a nested directory on a cold,
single-volume kernel mount, with 128 regular files whose names fit in
a 4,096-byte READDIR. Enter the directory before counting. Run the
commands there and check the names and command results. Count logical
VL and file calls from each command, including the kind calls. With clean
model replies there are exactly four kind calls per command. Also check
that the attribute requests of `ls -l`, on 24.04, still fetch fresh
status, and on both releases that the driver does not negotiate
READDIRPLUS. These are acceptance bounds, derived
from the counts reported in #625 with four kind calls added.

| Command | Ubuntu 24.04, at most | Ubuntu 26.04, at most |
|---|---:|---:|
| plain `ls`, GNU 9.4 on 24.04 and uutils 0.10.0 on 26.04 | 31 | 55 |
| GNU 9.4 `ls -l` | 1,060 | — |
| `find -type f`, GNU findutils 4.9.0 on 24.04 and 4.10.0 on 26.04 | 39 | 39 |

Check the named utility versions for the running release. On Ubuntu 26.04,
report that the `ls -l` row applies only to Ubuntu 24.04.
These nested-workload bounds are targets. ADR 0015's Prerequisites and
ADR 0016, point 3 (C20.1), as amended 2026-12-29 (#625), and callbacks.md
5.1.1, point 2, permit the bounded state in 5.10, point 1. After the
model and kernel cases pass, renew the ADR 0015
evidence for the exact revision. Obtain approval for the real-server
run. Include a nested directory and a full batch, record the results
and kind call counts, and show which batches yield kinds or stay
unknown. Record the words for vl-fs-read.md Q5. The run needs no
induced failed item.

**Personal stop cases (5.4a).** M is the finite model. E runs on both
emulated kernels in P1. H runs on each L37 hosted label, recording the
exact kernel and confinement. Use an independent observer for bytes,
errors, both clocks, detach and reap. Check a sibling mount and finish
without reboot. At each worker cut try kill, freeze and a blocked step,
as applicable. Plant each fault alone. These tests are owed under Q9–Q10.
Accept the launcher specification required by ADR 0020 decision 4 before writing launcher code. It owns privilege, flag and target checks.

| Start and event | Assertion | Venue | Plant |
|---|---|---|---|
| Withhold ready past expiry. Separately stop before mount, or hold the parent after ready until the worker's serve wait expires | No mount call. Apply the bound while the parent can run. On resume after the backstop expires, use ready-wait cleanup | M/E/H | Accept late ready. Ignore pre-mount stop. Mount after the worker's serve wait ends |
| Enter mount, hold read-back or withhold serve past the startup deadline. Separately request stop during read-back | Timestamp the arm at mount entry. Cut within the mount-startup or startup-stop bound. Send no serve after expiry or stop | M/E/H | Arm at serve. Send serve after a stop |
| Interrupt or time out the serve read, close the peer or fail a mode or timeout change. Separately queue serve and check, hold startup calls, then send an INIT that gets a major-only reply before a negotiable INIT | The wait keeps its deadline. The parent stays nonblocking. EOF and setup errors fail launch. Startup calls precede INIT. The queued check is read in the next step and answered only after the negotiated reply is accepted | M/E/H | Renew the timeout. Change both ends. Ignore EOF or setup failure. Answer on major-only INIT or drop the queued check |
| Run startup calls near their 20 s budget, settle INIT and serve a request. Then withhold the second check answer | An answer after 10 s but within startup still starts service. Cut on the second check's expiry, 10 s from send | M/E/H | Arm 10 s on the first check |
| During healthy service stall at idle, drain, call, claim or write. Separately delay the loop 2 s or keep a call progressing for more than 10 s after a check arrives, within its request deadline. Resume after expiry with an answer, or request stop just before expiry | Keep serving through the 2 s delay or the progressing slow call. Reject an expired answer and give no grace on expiry alone. Cut by 25 s even with late-stop grace. Measure a real held write separately (Q1) | M/E/H | Use a 1 s answer limit. Let a helper answer. Wait for the server before answering. Accept a late answer or give grace on timeout |
| Send stop with a check outstanding. Cross its old expiry with one late answer. Separately send a second answer, or let the worker close cooperatively within grace | Ignore the old timer and first answer. Cut at the original grace limit or immediately on the second answer. A cooperative worker sends only the allowed error and exits nonzero. End by 13 s | M/E/H | Keep the check timer armed. Cut or reset grace on the first answer. Accept the second. Return zero on cooperative stop |
| Queue check with stop, EOF or a wrong octet, or deliver a bad control flag. Repeat at a batch boundary and before hand-off, claim and local dispatch. Separately queue a valid check during the final drain, or stop on a turn with expiry or a terminal fault | No answer or new work on stop or failure. Keep TimedOut or terminal stop ahead of a queued stop. Answer a valid check from the final drain at the next eligible step outside it | M/E/H | Answer before draining. Ignore bad input or flags. Skip the batch or local checkpoint. Let stop mask expiry or a clock fault. Answer inside the final drain |
| Return a device wait failure on one personal wait return together with a waiting check, and separately with a waiting stop. Where the wait includes UDP, repeat both pairs with a UDP wait failure | Skip the control step on each pair: write no answer, take stopping, and report the wait failure as the stop cause | M/E/H | Run the control step before checking device or UDP wait failures |
| Fill either control direction, close its peer or force a short or interrupted write. Prove an unsuppressed closed-peer write raises SIGPIPE. Separately interrupt a control read once or twice, interrupt an idle wait, or let the worker write without end | A failed write cuts without grace or signal death. One interrupted read retries without pause, two fail control. Interruption keeps the deadline. Stop at the first forbidden octet and cut despite the flood | M/E/H | Coalesce full. Omit closed-peer protection. Retry a short or interrupted write. Skip the read retry or retry twice. Pause inside control or renew a deadline. Keep reading forbidden input |
| Stop with a real held write and keep the parent's diagnostic sink blocked | Detach before waiting for reap or output. Pending calls fail by the applicable bound. No purge success on connection end | M/E/H | Wait for reap or stderr. Report purge success |
| Clean worker exit with original mount present. Trace process and program starts | Cut without grace and confirm detach. At serve the parent's device copy is closed. The launcher starts only the worker, which starts no process or program | M/E/H | Skip detach after clean exit. Retain the parent's copy. Start a helper from either process or run another program in the worker |
| Fail initial read-back with and without sole fixture control of the disposable system's mount namespace and empty-target proof. Try contradictory evidence and a later unreadable topmost check | After failed initial read-back detach only with both proofs and no contradiction. Otherwise make no detach call and report unconfirmed | M/E/H | Skip the authorized cut. Detach without proof, despite a contradiction or after an unreadable topmost check |
| Stack a mount on ours. Repeat with an ancestor overmount, symlink or same-path replacement. Separately fail a live identity check or make it unreadable | Leave the changed path and keep the other mount live. On a failed live check kill the worker. Detach only with proof, else report uncertainty | M/E/H | Test only the saved ID's presence. Follow a replacement link. Check identity only at detach or continue after a failed check |
| Externally detach without force while the worker holds the device | End the worker. Report unexpected disappearance and any unconfirmed connection end. No success on absence alone | M/E/H | Treat mountinfo absence as a clean end |
| Kill or freeze the parent during each live phase. Repeat with a held worker | On parent death and runnable worker, confirm EOF fence. With a held worker, confirm outside fixture teardown and record its timing (Q10) | M/E/H | Retain a control peer. Count EOF alone as teardown |
| In the worker fail a sample, return ClockFailed, or raise doubt on a valid sample. Repeat parent sample failure and doubt. Suspend, jump wall time or freeze the guest separately | Worker sample failure or ClockFailed latches the veto, gives both Rx roles ClockFault and writes no reply. Valid doubt expires affected deadlines and the worker turns again. Parent sample failure or doubt cuts without grace. Episode alone keeps service and overdue boot work takes precedence on resume | M/E | Stop the worker on valid doubt or ignore its affected deadlines. Ignore parent doubt. Stop on an episode or use a stale boot sample |
| Quiet idle with checks enabled | Check sends are at least 1 awake s apart. At most 301 wait returns and 50 ms owner CPU per quiet awake minute | M/E/H | Send checks four times a second. Poll every 1 ms in the worker while quiet |
| Stop while a reply write can return late, then release it and offer work again | No retry, no use of released state, no second mount or service run. Reply buffers do not depend on a FUSE page | M/E/H | Retry an uncertain write. Free its live state. Resume the ended run. Back a test reply with a held FUSE page |
| Have a second account hold a passed descriptor and try path access. Try path access as uid 0 too. At the cut use old handles and test a primed mapping | The passed file or directory works within its grant. Both accounts fail by path. Old direct I/O fails at the cut. Record mapping bytes or fault apart from path absence (Q2–Q3, Q7) | E/H | Let delegation authorize path access. Treat absence at the path as purge |

## 11. Revisit if

- What ADR 0004 names as the cause to revisit C20, C37, C39, L5 or L7 comes about.
- A hosted image or label changes the booted kernel and the new build cannot
  meet qualification, or the venue or servicing dates change (L37, point 1).
- The abort codes are established: 5.6, points 3 and 6; 5.8, point 9.
- A second thread that serves, a second context, a volume outside 5.1, or a
  cache is wanted. Recheck the argument of 5.2 and C39, point 2.
- Before enabling `#name.`, compare the same crossing from a read/write
  source with and without a read-only copy of the target. Record the entry,
  text, accepted locations and first root call or refusal (#80).
- ADR 0016 changes: 5.6, 5.7, 5.8, point 8, and 5.9 rest on it.
- ADR 0021 point 1: the venue or the reader changes, or the paired run
  saves too few calls.
- ADR 0021 point 4: the charged layout or measured peak fails the
  account's limits.
- ADR 0022 point 1: the venue changes or the paired trial saves too few
  calls.
- ADR 0022 point 4: image pressure forces too many fresh answers or the
  measured charge exceeds the allowance.
- ADR 0022 point 5: the trial measurement and a reviewed specification
  establish an eligible immutable kind and a reply that proves it for
  the exact child.
- Before any use outside the trial, decide how the client learns of a move
  sooner.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md), the lines of section 1, and C37 | all |
| D2 | DECISION | [ADR 0015](../adr/0015-callback-admission.md), points 1 to 6 and "Prerequisites" | 5.4, 5.10, 5.11 |
| D3 | DECISION | [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 to 3 | 5.6 to 5.9, 5.11 |
| D4 | DECISION | [callbacks.md](callbacks.md), 5.1.1, and [rx.md](rx.md), 5.2, 5.6, point 2, 5.7, point 14, and 5.10, point 11 | 5.2, 5.3, 5.10 |
| D5 | DECISION | [vl-fs-read.md](vl-fs-read.md), 5.1, 5.4 to 5.9, 7 and Q1 | 5.6, 5.8 to 5.10 |
| D6 | DECISION | [volume-incarnation.md](volume-incarnation.md), 5.1.1 and 5.4 | 5.6 |
| D7 | DECISION | [directory-format.md](directory-format.md), 5.2 and 5.6 | 5.9 |
| D8 | DECISION | [fuse-codec.md](fuse-codec.md), 5.4 to 5.7 and 12.1 | 5.2, 5.3, 5.5, 5.8, 5.9, 5.11, 5.12 |
| FM23–FM26, S8 | OBSERVED | [#554](../reviews/evidence/554/README.md), [codec 12.1](fuse-codec.md#121-observed-behaviour), and [#632](../reviews/evidence/632/README.md) | 5.2, 5.4, 5.4a, 10.5, Q1–Q3 |
| D9 | DECISION | [vfs-contract.md](vfs-contract.md), 5.1 to 5.8 and 5.12 | all |
| D10 | DECISION | [ADR 0006](../adr/0006-rx-unprotected-packets.md), decision 1, point 5 | 5.10 |
| D11 | DECISION | [config-syntax.md](config-syntax.md), 5.7 | 5.8 |
| D12 | DECISION | [ADR 0019](../adr/0019-kept-listings-lab-trial.md), points 1 and 2 | 5.2, 5.6 |
| D13 | DECISION | [ADR 0020](../adr/0020-personal-read-only-mount.md) | Personal scope notes in 1, 5.1, 5.11, 5.13, 8 and 13 |
| D14 | DECISION | [ADR 0005](../adr/0005-ironafs-os.md), points 2 and 7, closed list and changes | 5.4a |
| P1 | OBSERVED | Emulated notice trials, kernel builds and results in 12.1 | 5.4a |
| D15 | DECISION | [ADR 0021](../adr/0021-kept-volume-routes-lab-trial.md), points 1–5, Gates and Trial measurement | 1–3, 5.1–5.2, 5.6, 5.8–5.9, 5.11, 6, 8–11 |
| D16 | DECISION | [ADR 0022](../adr/0022-kept-directory-names.md), Decision, Gates and Trial measurement | 1–3, 5, 9–11 |
| B8 | OBSERVED | #80, 2026-12-27, [VL/FS observation B8](vl-fs-read.md#b8-executed) | 5.8, 12.1 |
| B9 | OBSERVED | #592 and #593, 2026-12-28, [VL/FS observation B9](vl-fs-read.md#b9-executed) | 5.8, 10.5, 12.1 |
| B10 | OBSERVED | `chdir` and `fchdir` on GitHub-hosted Linux runners with model servers, 2026-12-28 UTC, 12.1 | 5.8, 10.5 |
| B11 | OBSERVED | [#613 lab run](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md) on 2026-12-28, 12.1 | 5.4, 5.8, 6, 10.5, Q6, Q8 |
| B12 | OBSERVED | Kept lab recordings, including the speed run of 2026-12-29, 12.1 | 5.6 |
| O2 | OWN | #625, command counts used to set the kernel test bounds | 10.5 |
| E72 | DOCUMENTATION | [Register row E72](README.md#register-of-editions), Linux v7.3, “Control filesystem” and direct-I/O mode | 5.4, 5.4a |
| E73 | DOCUMENTATION | `fuse(4)`, Linux man-pages 6.19, 2026-02-08, register row E73, FUSE_ACCESS | 5.8 |
| E81 | SPECIFICATION | POSIX.1-2024, `seekdir` and `rewinddir`, DESCRIPTION | 5.9 |
| E82 | DOCUMENTATION | `access(2)`, Linux man-pages 6.20, 2026-02-08, register row E82, DESCRIPTION | 5.8 |
| E83 | DOCUMENTATION | `chdir(2)`, Linux man-pages 6.20, 2026-02-08, register row E83, ERRORS | 5.8 |
| O1 | OWN | this project's owner, decoders, codec and driver, read on 2026-12-26 | 5.2, 5.4, 5.5, 5.6, 5.8, 5.10, 5.14 |

### 12.1 Observed behaviour

**P1. Held notices.** Emulated x86-64 Debian 13 (6.12.122+deb13) and
AlmaLinux 10 (6.12.0-264.29.1.el10_3, RAM disk without systemd or SELinux
policy). With an owed reply, the serving thread held on three pairs:
LOOKUP and READDIR with entry notices, and READ with an inode page notice.
Each held in 20 of 20 rounds per kernel. In the separate kill trials,
15 of 15 per kernel were still held at five seconds. Forced lazy detach
freed all within 10 ms of command return, with and without a prior kill.

With an unread request, four pairs held: the three above, with LOOKUP split
into same and other name. Each held in 20 of 20 rounds per kernel, also when
queued just after an empty drain. An empty-drain round without the late
request passed for all eight pairs, 20 of 20 per kernel and pair. With a
separate sender all eight pairs completed, 320 rounds, 20 per kernel and
pair, with checked caller results. The same four pairs returned only after
the answer. The longest intervals, 13.1 ms on Debian and 7.6 ms on AlmaLinux,
are busy-host emulation timings. No speed or teardown bound rests on them.
The final reader and queued-mode repairs have no second independent review.
A dated public record with reduced traces is missing (Q10).

The #80 link and mount-point comparison is recorded in
[VL/FS observation B8](vl-fs-read.md#b8-executed). The #592 and #593
real-server mount run is recorded in
[VL/FS observation B9](vl-fs-read.md#b9-executed). What one kernel did with
the FUSE messages is in [fuse-codec.md, 12.1](fuse-codec.md#121-observed-behaviour),
FM1 to FM20.

**B10. Changing directory.** EXECUTED with the model mount and kernel
acceptance fixture at two revisions from PR #614 for #594, then with the
#616 directory-search changes below. Each CI run
had one GitHub-hosted job for each combination of Ubuntu 24.04 and 26.04
with x86-64 and Arm64.

- Revision `ed3f07addb9261b3af519a6085a38f023ccb5430`, CI run `52246288379`,
  started 2026-12-28. In all four jobs, `fchdir` on a crossed
  entrance's descriptor and `chdir` by path to a directory below 32
  crossings gave `EACCES`. This revision contains those tests.
- Revision `6eed0a6f7aec36da71db3b515c54a5e4c55aa2c8`, CI run `52250870845`,
  started 2026-12-28. In all four jobs,
  `crossed_entrances_keep_linux_parents` asserted `EACCES` from `chdir` on
  an ordinary directory and a crossed entrance. The earlier `fchdir` and
  32-crossing `chdir` tests appear only in the first revision.

The kernel releases were not recorded for those two runs. The FUSE
messages from the first four jobs were not recorded. For those revisions,
an ACCESS refusal is inferred from the mount's mask handling `[O1: INSPECTED]`.

CI run [52268114879](https://github.com/ironafs/ironafs/actions/runs/52268114879),
revision `c20954ba11ecea83d6c9df9672eb6b725124d75f`, recorded the five
probes of 10.5 on all four systems on 2026-12-28.
The fixture's `probes.log` extracts are retained in that run's job logs.
Ubuntu 24.04 ran kernel `7.0.0-1020-azure`; Ubuntu 26.04 ran
`7.0.0-1024-azure`. On each Ubuntu version, the x86-64 and Arm64 counts
agreed. The first probe block used the crossed entrance `left/enter`;
the second used the ordinary directory `many`, holding 768 files.
ACCESS below gives the count and raw mask; zero means no ACCESS request
was observed. The other columns count requests of the named opcode,
with RPC calls alongside.

| Ubuntu | Path | Probe | ACCESS (mask) | LOOKUP | GETATTR | OPENDIR | READDIR | RPC |
|---|---|---|---|---|---|---|---|---|
| 24.04 | `left/enter` | `access(X_OK)` | 1 (1) | 2 | 0 | 0 | 0 | 24 |
| 24.04 | `left/enter` | pathname lookup | 0 | 2 | 1 | 0 | 0 | 24 |
| 24.04 | `left/enter` | `ls` | 0 | 4 | 2 | 1 | 2 | 80 |
| 24.04 | `left/enter` | `ls -l` | 0 | 23 | 7 | 1 | 2 | 295 |
| 24.04 | `left/enter` | `ls -ld` | 0 | 6 | 1 | 0 | 0 | 52 |
| 24.04 | `many` | `access(X_OK)` | 1 (1) | 1 | 0 | 0 | 0 | 8 |
| 24.04 | `many` | pathname lookup | 0 | 1 | 1 | 0 | 0 | 8 |
| 24.04 | `many` | `ls` | 0 | 2 | 2 | 1 | 3 | 31 |
| 24.04 | `many` | `ls -l` | 0 | 1540 | 770 | 1 | 3 | 10025 |
| 24.04 | `many` | `ls -ld` | 0 | 3 | 1 | 0 | 0 | 18 |
| 26.04 | `left/enter` | `access(X_OK)` | 1 (1) | 2 | 0 | 0 | 0 | 24 |
| 26.04 | `left/enter` | pathname lookup | 0 | 2 | 1 | 0 | 0 | 24 |
| 26.04 | `left/enter` | `ls` | 0 | 15 | 2 | 1 | 2 | 269 |
| 26.04 | `left/enter` | `ls -l` | 0 | 46 | 2 | 1 | 2 | 602 |
| 26.04 | `left/enter` | `ls -ld` | 0 | 6 | 0 | 0 | 0 | 52 |
| 26.04 | `many` | `access(X_OK)` | 1 (1) | 1 | 0 | 0 | 0 | 8 |
| 26.04 | `many` | pathname lookup | 0 | 1 | 1 | 0 | 0 | 8 |
| 26.04 | `many` | `ls` | 0 | 773 | 2 | 1 | 3 | 6199 |
| 26.04 | `many` | `ls -l` | 0 | 4611 | 2 | 1 | 3 | 27687 |
| 26.04 | `many` | `ls -ld` | 0 | 3 | 0 | 0 | 0 | 18 |

This is what each kernel did in one run, with this model and these
commands, not a rule for another run or kernel. On 26.04, attribute
requests also included STATX. The `ls`, `ls -l` and `ls -ld` probes sent
8, 11 and 1 STATX requests for `left/enter` and 771, 1537 and 1 for `many`,
respectively. The probes also recorded GETXATTR, LISTXATTR and RELEASEDIR.
MISSING: the kernel releases and first run's FUSE messages for the
two earlier revisions, and the two-account cache measurements still
required by Q2. These probes do not settle Q2.

**B11. Real-server mount.** EXECUTED on 2026-12-28. The mount served
exact ranges and read proofs, crossed between two volumes on the same
file server, and admitted `cd` through that crossing. It also ended by
itself near the sending mark in a separate recording. See the
[run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).

**B12. Location reply stability.** In one direction of the kept
2026-12-29 speed-run capture, 8,227 replies for one volume had the same
197 words after the name. Every volume in the other kept recordings
examined had one version of those words per recording, including a run
in which files changed on the server. The counts used hashes alone.
MISSING: whether a move, a release, a restore or a re-creation of the
volume always alters those words.

## 13. Open questions

ADR 0020 applies separate personal-mount gates to Q1–Q3 and Q7.
The venues and scope below describe this specification’s lab build.

- **Q1. The device write.** Which results, `ENOENT` first, prove that the
  kernel took nothing of a reply? Does a program that is killed while it waits
  bring one about? Can a blocked write keep the child from ending? Does the end
  of the child free every waiting program? F98 measures the forced command
  and the kill-before-detach and already-dead cases on the outside probe.
  Record kill request, writer return, caller result, detach and reaping
  separately while the page is withheld. A write held in the actual
  client's kernel call remains unmeasured; a fixture hold before entry
  cannot show it.
  In another run hold a later part of a marked reply after copying a prefix
  and abort, then check both reader bytes and the write's return. Run #92 on
  each target build. Blocks: any use beyond 5.11, point 2.
- **Q2. What the kernel keeps** of names, attributes and pages under zero
  lifetimes and direct I/O. L2, point 5, asks for a "tested uncached mode".
  Measure in 10.5's runs with two accounts. Repeat FM26 as a buffered
  control, including after server exit, then test the actual direct
  opens and zero lifetimes. Try a
  fresh open and read of the primed file after a control-file abort while
  the mount is still attached. Keep that case distinct from looking up the
  local path after detach. Record requests, marker bytes and errors on
  both descriptors. Blocks: the same.
- **Q3. Mapped files.** Which mechanism refuses private mappings, or drops
  their pages, on each kernel (C15, points 2 and 5; L4, point 2)? Try
  private and shared mappings before abort and record whether each open
  mode allows the mapping, then check bytes or signals on both first and
  repeated touches after abort. Blocks: the same.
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
  and its [lab mount evidence](../reviews/2026-12-28-591-lab-mount-evidence.md),
  which the [renewal](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md)
  extends with the approved #613 run (B11).
  The names, attributes and digests of two files were right twice, with a
  pause of over ten seconds between. No packet arrived in the pause. The
  mount was ended from outside after 22 seconds, so the program's own limits
  were not reached.
  B11 read the crossed file after 59.3 s idle. Calls near the edges of
  that pause could not be placed inside or outside it. Longer idle
  periods and unanswered calls remain open. Each further mount run against a real
  server needs all conditions of 5.11 and of
  [ADR 0015](../adr/0015-callback-admission.md) for the lab mount, with
  reviewed evidence for rows 1, 1a and 2 on its exact revision and the
  owner's approval for the run. Rows 3 to 7 hold as written.
- **Q7. The end of a session or account.** How does the mount program learn of
  it (C18, point 7)? Blocks: any use beyond 5.11, point 2.
- **Q8. Exact regular-file ranges and one-octet read proof.** OBSERVED
  (B11). The server answered the direct reads and proofs listed in
  [vl-fs-read.md, Q3a](vl-fs-read.md#13-open-questions).
  MISSING: a READ larger than 262,144 octets reaching the mount whole.
  The kernel split the 1 MiB request into eight 131,072-octet READs.
  See the [run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).
  Renew the mount evidence page on the exact revision under 5.11 and
  ADR 0015, and obtain the owner's approval for each run. If a read
  on the readable fixture is refused or its bytes differ in that run,
  the rule is wrong and the client goes back to whole pieces.

- **Q9. Mount identity and forced end (#555).** Qualify detach authority
  on an ordinary host, including failed read-back, topmost identity, ID
  reuse, a path swap and propagation in either direction. Measure kill-before-detach
  and already-dead outcomes with held writes on hosted builds. Measure
  external lazy detach without force and a mount with another bind alias.
  If a connection abort is needed, decide its scope and prove that its
  handle stays bound to the original connection. Qualify the exact detach
  flags and obtain ADR rows for direct calls before code. Blocks launch on an ordinary host.
- **Q10. Stop bounds and supervisor loss (#555, #485).** Measure each part
  of the 5.4a budget on the exact kernel and launcher under admitted load,
  including preflight, spawn, mount and read-back, a real held write, and a blocked
  output sink. Confirm or revise the 41 s startup deadline and 57 s bound.
  Measure control gaps, idle cost, suspend, wall jumps, VM pause and
  starvation. The caller cannot time out a synchronous detach. Measure
  entry through return and caller failure separately. Decide the failure
  scope or a bounded independent cleanup route if the parent dies or
  cannot run. Publish reduced notice evidence. Until these close, the stop
  bounds are qualification targets. Q1–Q3 and Q7 also gate ordinary use.

## 14. Review

The original page was written by `claude-code:claude-opus-5-6` and read by
`codex:gpt-6.2-sol` and `gemini:gemini-4-neon-high`. The rounds, the
verdicts and what changed are in
[the review record](../reviews/2026-12-27-90-first-mount-page.md).
For the lab amendment, see ADR 0015's Review entry for 2026-12-27.
