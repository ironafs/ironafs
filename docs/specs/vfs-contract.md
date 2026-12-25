<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The contract between the core and the layers

Status: draft (2026-11-21). Raised in issue #67.

Kind: behaviour. Class: S, because the contract carries every caller's
authority into the core, fences every reply a layer writes, and carries the
invalidation stream that keeps the operating systems' caches coherent
([README](README.md), "Review class per kind": tokens, authorisation,
callbacks, the cache, concurrency).

Sections keep their numbers once the specification is reviewed. A section
that does not apply stays, with one line saying why.

## 1. What this implements

ADR 0004 is the decision set. This page carries it out; it decides nothing
an ADR decides, and restates no decision as its own.

| Decision | Points | Firm or working | Section here |
|---|---|---|---|
| C7 | 1 to 6 | Working | 5.1, 5.4 to 5.7 |
| C8 | 1 to 3 | Firm | 5.3, 5.11 |
| C9 | 1 to 5 | Working | 5.6, point 2; 5.8, points 3 and 4; 5.12, point 6 |
| C10 | 6 | Working | 5.6, point 9; 5.12, point 2 |
| C11 | 2, 4, 10 | Working | 5.2; 5.6, point 1 |
| C13 | 1 to 5 | Firm | 5.3; 5.5; 5.9, point 2 |
| C14 | 1, 3 | Working | 5.3, point 3; 5.8, point 9 |
| C15 | 6 | Firm | 5.10, point 5 |
| C16 | 1 to 6 | Firm | 5.9 |
| C17 | 1 to 6 | Working | 5.10 |
| C37 | 1, 4, 5 | Working | 5.8 |
| C39 | 1 to 4 | Working | 5.8 |
| C44, C45 | C44.5; C45.2 to 4 | Firm | 2; 5.3 |
| C46 | 1 to 4 | Working | 5.12 |
| L1 | 1 to 7 | Firm | 5.2; 5.8; 8 |
| L2 | 4 | Working | 5.12 |
| L6 | 1 to 5 | Working | 5.12, point 6 |
| L29 | 1, 2 | Firm | 5.2, point 2 |
| N41 | 1 to 4, 7, 9, 10 | Firm | 5.2, point 5 |
| N43 | 1, 2 | Working | 5.12 |
| N46 | 1, 2, 4 | Working | 5.5, points 1 and 5; 5.6, point 8 |
| N47 | 3, 5 | Firm | 5.10; 5.12 |
| O45 | 3 | Working | 5.8 |
| ADR 0004 S1 | | (specification item) | 2 |

The invariants this page must keep, word for word:

- **C7, point 4** (Working): "Binding operations carry no caller and change
  no data: forget, release, release directory, reclaim, cancel, volume
  sync, pin and unpin. They can only release or flush what the binding
  already holds."
- **C8, point 2** (Firm): "A layer cannot construct a caller capability or
  a handle capability, and cannot use one minted for another binding."
- **C9, point 4** (Working): "`release` never fails."
- **C9, point 5** (Working): "A commit reports success only when the
  server has accepted the store (point 1)."
- **C13, point 2** (Firm): "Where the front end can identify the open,
  every handle operation of C7, point 3, checks that the handle is live
  and takes the intersection of the rights at open with the current
  effective rights."
- **C16, point 2** (Firm): "A reply that fails its fence is never served."
- **C16, point 3** (Firm, 5.9, point 2): "The last check is at
  **submission**: the binding checks the reply's context, generation,
  grant and node state in the same step that writes it to the kernel
  or to the SMB connection."
- **C16, point 5** (Firm): "**While a purge is pending** in a binding, the
  node serves nothing in that binding that needs the purged state."
- **C17, point 2** (Working): "Events are **acknowledged per binding,** in
  this order: new replies that need the purged state are gated (C16, point
  5); every reply the binding issued earlier that could fill the cache
  again is drained or fenced out (C16, points 3 and 6); the operating
  system's purge is applied; then the event is acknowledged."
- **C39, point 2** (Working): "A request that finds the executor full gets
  a retryable error and is counted."
- **C39, point 4** (Working): "**No lock is held across an RPC wait, a disk
  write or a kernel notification.**"
- **C46, point 4** (Working): "**A failure never looks like success:**
  never an empty or short listing, zero bytes or a made-up attribute."
- **L1, point 2** (Firm): a layer never "turns an error into success, an
  empty or short listing, zero bytes or a made-up attribute".
- **L1, point 7** (Firm): a layer never "waits without a deadline".
- **N41, point 4** (Firm): "**A request with an unknown critical extension
  is refused whole** (not supported), never applied in part."
- **N46, point 1** (Working): reserved operations are "refused with 'not
  supported' until the volume's capability offers them".
- **O45, point 3** (Working): "every OS request completes within its
  deadline".

## 2. Scope

1. **Covered:** the operations of C7, points 2 to 4, with their request and
   completion payloads and the caps on every value a layer supplies; the
   capabilities and how the core checks them; the request table, its
   completion owner, cancellation and deadlines, including the clock of a
   request's deadline (the seams specification's Q3); the fence check at
   submission for a binding in the daemon's process; the invalidation
   stream's acknowledgement rules; the error mapping per operating system;
   the rule that only the composition names `Mint`, and its check; and the
   values ADR 0004 leaves open (the extension caps, the name cap, the fence
   retry count, the request deadline).
2. **Not covered, and where it is covered:**
   - the adapter endpoint (ADR 0004, S1): its transport, registration,
     message set, credit, and the order of an out-of-process revocation's
     events. This page states what any binding must do; S1 states how a
     binding in its own process does it over IPC. The IPC framing and the
     numbering of contract errors on the wire are the local IPC
     specification's (issue #62);
   - the scheduling model, `Clock::wait`, and the simulator's mandatory
     deadline completions: the [seams specification](seams-and-scheduling.md)
     (5.3, 5.6, 5.7);
   - each layer's own protocol: the FUSE codec (issue #92), the macOS layer
     (with S3, the lookup fallback of L29, points 3 to 6), and the SMB front
     end (with S2, its framed units);
   - the macOS and Windows name codecs (L24, L25, L29, points 3 to 6): with
     their layers. Only the Linux codec is in `ironafs-vfs` today;
   - the attribute, ACL (N37), lock (L33) and status-change token (N47,
     point 1) values in full: this page fixes their caps and their place
     in the contract; their fields come with the file service's
     specification (issue #65) and the layer specifications;
   - the node table, aliases and pins as the core keeps them: issue #91;
   - commit's store path and journal (C28, C29): M3.

## 3. The design in short

1. **Three kinds of operation, one type each.** A caller operation takes a
   `&CallerCap`, a handle operation a `&HandleCap`, and a binding
   operation no capability to act with: only `release` and
   `release_directory` take a `HandleCap`, by value, to end it. The types
   make it a compile error to call a caller operation with a handle (C7,
   C8).
2. **Only the core mints.** The fields of a capability are private to
   `ironafs-vfs`. `Mint` makes them; only the composition names `Mint`, and
   a check over the workspace's sources holds that. The core checks every
   capability it is handed against its own table, so a capability from
   another binding or another mint is refused at run time (C8, point 2).
3. **One completion** per entry (5.8, point 4).
4. **Housekeeping** owns expiry (5.8, point 6).
5. **Request deadlines** count suspend (5.8, points 2 and 10).
6. **In-process reads** follow 5.9. A break can answer before the
   write returns. A purge waits.
7. **Invalidations are coalesced per node and acknowledged by revision**
   after the operating system's purge. A purge that fails is reported, never
   acknowledged.
8. **One error type, mapped once per system,** by an exhaustive match; no
   mapping arm reaches success.

## 4. Terms

- **Core:** `ironafs-client` and the pure crates (ADR 0004, C4); here, the
  side of the contract that decides.
- **Layer:** the code that translates one operating system's requests into
  contract operations (L1). It is untrusted input to the core.
- **Binding:** one attachment of a layer to the core (a FUSE mount, an
  FSKit volume, an SMB share), named by a `BindingId` (C45, point 3).
- **In-process binding:** a binding whose layer runs in `ironafsd` (the
  FUSE layer). **Out-of-process binding:** one whose layer runs in its own
  process (the FSKit extension, the SMB front end; C16, point 6).
- **Contract request:** a request from the operating system, through a
  layer, that the core must complete once (the seams specification, 4).
- **Request table:** a binding's bounded table of open and claimed requests
  (5.8).
- **Claim:** the atomic choice of one completion (5.8, point 4).
- **Completion owner:** the loop that completes a request at its deadline
  independently of the worker serving it (5.8, point 6).
- **Ticket:** the evidence for a reply, including the recorded tuple
  of each object it depends on (5.9, points 1 and 2).
- **Fence table:** the core's shared state for the check (5.9, point 3).
- **Submission:** the last check and write (5.9, point 2). A submitted
  reply counts as delivered (C16, point 3).
- **Revision:** a binding's event counter: one sequence per binding,
  raised by every merge into any of its slots and by every overflow (C17,
  point 6).
- **Slot:** a node's pending invalidation in one binding: each pending
  effect with the revision at which it was last merged, and the latest
  revision delivered for the node (5.10, point 1).
- **Composition:** the crate that builds the daemon from the core and the
  drivers: `ironafsd`.
- **Cap:** the most a value may be, checked when the value is received.

## 5. Specification

### 5.1 Layout

This page specifies a Rust interface inside one process and the behaviour
behind it, not a byte layout. For an out-of-process binding the same values
are carried in the adapter endpoint's XDR messages (S1), under the caps of
5.2. The types live in `ironafs-vfs` (C7, point 1); the operations are
methods of one trait the core implements, `Core`, which each layer calls,
and one trait each binding implements, `Binding`, which the core calls to
submit replies and push events [ADR 0004 C7.1: Working].

1. **Request envelope.** Every contract request carries, beside its
   operation's payload: the `BindingId`; the `Ingress` record (its
   `RequestId`, its arrival `Stamp`, its cancel `WatchRef`); and an
   `Extensions` list [ADR 0004 N41.7: Firm]. No operation carries a second
   list in its payload. Binding operations carry the envelope and no
   capability to act with; `release` and `release_directory` take the
   `HandleCap` they end, by value (5.6, point 1).
2. **Completion envelope.** Every completion is `Result<Reply, VfsError>`
   for one `RequestId`, plus, for an out-of-process binding, the fence
   epoch of C16, point 6. No completion is both; no `Reply` carries an
   error code [ADR 0004 C46.4: Working].
3. **Ids.** `BindingId`, `ContextId`, `CredentialGeneration`, `HandleId`,
   `NodeId`, `RequestId` and `Revision` are 64-bit unsigned. Capability
   nonces are 128-bit, drawn by the core from its `Rng` [OWN: 128 bits make
   a guess no better than chance for the life of any binding; the value is
   checked, not trusted].

### 5.2 Caps

Every value a layer supplies is untrusted input (L1; overview, constraint
4). Each cap is checked when the value is built from the layer's bytes,
before any allocation sized by it, and a value over its cap is never handed
to operation code. "Refused" means the request completes with the error
named, and nothing else happens.

| Value | Cap | Over the cap | Label |
|---|---|---|---|
| A name (one component) | 1 to 255 bytes; no `/`, no NUL, not `.` or `..` | the layer's own name error (5.12, point 4) | [OWN] proposal, point 2 |
| An extension list | 16 extensions, 4,096 payload bytes in all, each tag once | `NotSupported` for the request | [OWN] proposal, point 5 |
| Read length | 1,048,576 bytes | `OutOfRange` | [OWN] point 3 |
| Write payload | 1,048,576 bytes | `OutOfRange` | [OWN] point 3 |
| Read-directory budget | 1,048,576 bytes of encoded entries | `OutOfRange` | [OWN] point 3 |
| Offset, and offset plus length | at most `i64::MAX`, by checked addition | `OutOfRange` | [OWN] point 4; [ADR 0004 C38.3: Working] |
| Lock range | start and end at most `i64::MAX`, by checked addition; length 0 means "to the end" | `OutOfRange` | [OWN] point 4 |
| Symbolic-link target (symlink) | 1 to 4,095 bytes, no NUL | `OutOfRange` | [OWN] point 6 |
| Extended-attribute name | 1 to 255 bytes, no NUL | `OutOfRange` | [OWN] point 6 |
| Extended-attribute read budget | 65,536 bytes | `OutOfRange` | [OWN] point 6 |
| Extended-attribute name list (reply) | 65,536 bytes, counted as each name's bytes plus one | `Protocol` | [OWN] 5.4, point 5 |
| An ACL value (set) | 65,536 encoded bytes; entries as N37's specification caps them | `OutOfRange` | [OWN] point 6 |
| A `control` request | the control endpoint's request cap (local IPC specification, 65,536 bytes) | `OutOfRange` | [OWN] point 6 |
| Time values (set attributes) | seconds as `i64`, nanoseconds below 1,000,000,000 | `OutOfRange` | [ADR 0004 C38.1, C38.3: Working] |
| Mode (set attributes, create) | at most `0o7777` | `OutOfRange` | [OWN] point 7 |
| Size (set attributes: truncate or extend) | at most `i64::MAX` | `OutOfRange` | [OWN] point 4; [ADR 0004 C38.3: Working] |
| Copy-range | both ranges as "offset plus length"; length at most 1,048,576 per call | `OutOfRange` | [OWN] points 3 and 4 |
| Allocate, punch | as "offset plus length" | `OutOfRange` | [OWN] point 4 |
| Extended-attribute write value | 65,536 bytes | `OutOfRange` | [OWN] point 6 |
| Named-stream selector (`open`) | as a name | the layer's own name error | [OWN] point 2 |
| `access` mask, `subscribe` filter, `open` flags, share access | only the bits this page defines | `OutOfRange` | [OWN] point 8 |
| A `control` reply | 1,048,576 bytes (the local IPC specification's reply cap) | `Protocol` | [OWN] point 6 |
| Subscriptions | one per directory handle; 1,024 per binding | a second on one handle: `Conflict`; past 1,024: `Busy` | [OWN] point 9 |
| Byte-range locks held | 4,096 per credential context | `Busy` | [OWN] point 9 |
| `forget` count | the references the binding holds | saturates; a layer fault, counted | [OWN] 5.6, point 4 |
| Open or claimed requests per binding | the request table's size, 1,024 entries | `Busy`, counted | [ADR 0004 C39.2: Working]; [OWN] size, 5.8 |
| Open handles per binding | the context's budget (C27, point 4) | `Busy` | [ADR 0004 C11.10: Working] |
| Pinned nodes | the pinning context's budget | `Busy` | [ADR 0004 C11.10: Working] |
| Acknowledgements and failure reports | only for a delivery the binding holds (5.10, point 6) | changes nothing; counted unless a repeat | [OWN] |

1. **Ids from a layer.** A `RequestId` is unique in the binding's id
   map (for reuse see 5.9, point 2, step 5). A second request
   with an id still in the map is dropped at ingress: it never enters the
   table, no completion is written under that id for it, the first entry is
   untouched, and a layer fault is counted [OWN: a completion under the
   id would answer the open request too]. For an out-of-process binding,
   S1 says whether the fault tears the binding down. A
   `NodeId` the binding does not hold, and a capability the core did not
   record for this binding, are refused as 5.3 says. No id from a layer is
   an index: each is looked up, and a miss is an error.
2. **The name cap: 255 bytes** (proposal). It is `MAX_NAME_BYTES` in
   `ironafs-vfs`. Reasons: macOS's `NAME_MAX` is 255 bytes `[E63: CONFIRMED]`
   (`sys/syslimits.h`); FSKit lets a volume declare its longest component and
   refuse a longer one with `ENAMETOOLONG` rather than truncate it `[E63:
   CONFIRMED]` (`FSVolume.h`, `maximumNameLength`, `truncatesLongNames`), so
   the macOS layer declares 255 and never truncates; Linux's `NAME_MAX` is
   255 bytes [UNVERIFIED: no registered source yet, section 13, Q6]. A
   longer name could reach a POSIX application only by truncation, which
   L29, point 1, forbids. A name the server returns that is not a valid
   `Name` fails the operation that met it (5.12, point 5). The Windows name
   table (L24, L25) maps names of up to 255 UTF-16 code units; whether every
   such name fits 255 bytes after L25's mapping is that table's question
   (section 13, Q6).
3. **Data sizes: 1 MiB.** One cap for a read, a write and a directory
   budget, so a worker's reply buffer is bounded per request; it leaves room
   for the adapter frame the local IPC specification sizes for 1 MiB of file
   data. A layer whose kernel asks for more splits the request; the FUSE
   layer negotiates a maximum no larger than this [OWN].
4. **Offsets** are `u64` on every system the layers serve, and a file's
   size and every offset the core accepts fit `i64`, so no value changes
   sign on its way to the wire codecs [OWN; ADR 0004 C38.3: Working].
5. **Extension caps: 16 extensions, 4,096 bytes** (proposal). These are
   `MAX_EXTENSIONS` and `MAX_EXTENSION_BYTES` in `ironafs-vfs`. Reasons:
   N41 asks for a bounded list so that it "cannot be a memory attack"; the
   only arms reserved now are the read results' hole extents (N46, point 4)
   and the data-transform envelope in status (N44, point 2), and a list per
   request of 16 arms in 4 KiB holds both with room; the byte cap is also
   the most one extension may carry, so a single arm cannot take a whole
   request's budget beyond it. The adapter contract keeps exact versions
   (C44, point 5), so a cap raised later is raised on both sides at once.
   A list over either cap is refused whole as not supported, as an unknown
   critical extension is [ADR 0004 N41.4: Firm].
6. **Other byte caps.** 4,095 bytes for a link target leaves the
   terminating NUL of a 4,096-byte path buffer; the macOS layer's shorter
   `PATH_MAX` (1,024 bytes `[E63: CONFIRMED]`) is that layer's limit to
   present, not the contract's. 255 bytes for an extended-attribute name and
   65,536 for a value follow the name cap and a common system limit
   [UNVERIFIED for Linux's own limit; section 13, Q6]. The ACL and
   `control` caps defer to the specifications that own those values; the
   contract's figure is a ceiling they may lower and never raise without
   changing this page. A `control` reply over its cap is a fault of the
   core's own reply, reported as `Protocol` (5.12).
7. **Mode.** Only the twelve permission and set-id bits cross the
   contract; a value with any other bit is refused. What the core stores of
   a set-id bit is the file service's question; what a layer shows never
   includes one (L3, point 2) [OWN].
8. **Bit sets.** A mask, a filter, open flags or share access with a bit
   this page does not define is refused whole; no unknown bit is ignored or
   passed on [OWN: an ignored bit is a request applied in part, which N41,
   point 4's rule forbids for extensions].
9. **Counts the core holds for a layer.** A directory handle carries at
   most one subscription; a second `subscribe` on it is refused with
   `Conflict`, and `unsubscribe` or the handle's release ends it. A binding
   holds at most 1,024 subscriptions, and a credential context at most
   4,096 byte-range locks (each with its owner token); past either, the
   request is refused with `Busy` [OWN: both are core memory a layer could
   otherwise grow without limit; the figures are generous for one desktop
   and are revisited with C27's budgets].

### 5.3 Capabilities

1. **Minting.** A caller capability is minted for one binding, one
   credential context and one credential generation, from the operating
   system's statement of the caller (`Attestation`): the uid in a FUSE
   request header `[E61: CONFIRMED]` (`fuse_in_header`), the uid in FSKit's
   caller context, or an authenticated SMB session [ADR 0004 C8.1: Firm].
   A handle capability is minted for one binding and one handle the core
   opened [ADR 0004 C13.1: Firm]. Each carries a fresh nonce. An
   attestation the core does not accept mints nothing, and the request is
   refused with `Access`: a uid other than a per-user FSKit binding's
   owner (C45, point 3), or an SMB session id the core did not
   authenticate for this binding or that has ended. A uid on a shared
   binding is always accepted: the core finds or creates its context, with
   or without tokens (C40, point 2), so no attested uid lacks one. An
   unknown or ended SMB session id is also counted as a layer fault; a uid
   the owner check refuses is not, since the operating system may send it
   [OWN: `Access`, because the caller, not the handle, is what failed].
2. **The core's record.** For each `(binding, nonce)` the core mints,
   record the caller's context and generation or the handle's whole
   authority (C13, point 1 and section 5.9, point 2). Out of process
   also bind the handle identifier to the nonce. The capability itself
   carries no authority the core trusts.
3. **The check.** On every caller or handle operation, before any other
   work, the core looks up the capability's nonce in its record for the
   request's binding. The operation is refused unless: the record exists;
   its binding is the request's binding and the capability's; and, for a
   caller, the context's generation is still the one recorded; for a
   handle, the handle is live (C13, point 2) and its generation current or
   suspended (C14). A capability with no record is refused with `Stale`; a
   caller capability of a retired generation with `Stale`; a capability
   recorded for another binding with `Stale`, and the event is counted as a
   layer fault [ADR 0004 C8.2: Firm; OWN: `Stale` tells the layer to
   attest the caller again, and names no other binding].
   An out-of-process handle operation also checks the supplied handle
   identifier against that record. A mismatch is counted as a layer fault
   and refused with `Stale`. S1 specifies the wire codec.
4. **Accessors are display.** `CallerCap::binding()` and the other
   accessors exist for logging and for the layer's own routing; the core
   never takes a decision from a value a capability reports about itself,
   only from its record [OWN].
5. **Handle capabilities have one holder.** `HandleCap` is not `Clone`;
   `release` and `release directory` take it by value. An out-of-process
   binding carries `(binding, handle, nonce)` on the wire; the front end's
   table plays the single holder there (S1) [OWN].
6. **The SMB and FSKit owner check.** On a per-user FSKit binding the core
   refuses any operation whose attested uid is not the binding's owner, uid
   0 included, before minting [ADR 0004 C45.3: Firm]. A caller capability
   for an SMB session is minted only for that session's context (L17).
7. **No default, no literal, no rebinding.** The compile-fail tests of
   10.5, point 1, show that a layer cannot write a capability as a literal,
   change its binding, copy a handle capability, pass a handle where a
   caller is expected, or take a default [ADR 0004 C8.2: Firm].

### 5.4 Caller operations

Each takes `&CallerCap` and the request envelope [ADR 0004 C7.2: Working].
Every name is a `Name` (5.2); every node is a `NodeId` the binding holds.
"Entry" means `(NodeId, Attributes)`; `Attributes` is the contract's status
value (5.7, point 1).

| Operation | Request payload | Completion payload |
|---|---|---|
| `lookup` | parent node, name | entry |
| `get_attributes` | node | `Attributes` |
| `access` | node, a mask of read, write, execute | nothing (success) or `Access` |
| `rights` | node | the caller's effective AFS rights on the node, as bits |
| `open` | parent node, name, disposition (open, create, create new, open or create, overwrite, overwrite or create), access mode (read, write, both, attributes only), share access (read, write, delete), flags (truncate, append, write-through, directory, non-directory), mode for a create, a named-stream selector (absent, or a name: reserved, 5.6, point 8) | `HandleCap`, entry, whether it created the file |
| `open_directory` | node | `HandleCap` |
| `create` | parent node, name, mode, flags as `open` | `HandleCap`, entry |
| `make_directory` | parent node, name, mode | entry |
| `unlink` | parent node, name | nothing |
| `remove_directory` | parent node, name | nothing |
| `rename` | source parent, source name, target parent, target name, `RenameFlags` (5.6, point 8) | nothing |
| `link` | node, new parent, new name | entry |
| `symlink` | parent node, name, target bytes | entry |
| `read_link` | node | target bytes |
| `set_attributes` | node, `SetAttributes` (5.7, point 2) | `Attributes` after the change |
| `statistics` | node | `FsStatistics` (5.7, point 3) |
| `lock` | node, `LockRequest` (5.7, point 4) | nothing; a conflict is `WouldBlock` or `Conflict` (5.7, point 4), naming no other holder |
| `get_acl` | node | `Acl` |
| `set_acl` | node, `Acl` | nothing |
| `extended_attribute` | node, name, read budget | the whole value; or, with a budget of 0, only its length |
| `list_extended_attributes` | node | every name |
| `set_extended_attribute` (reserved) | node, name, value, disposition (create, replace, either) | nothing |
| `remove_extended_attribute` (reserved) | node, name | nothing |
| `control` | the node the layer resolved (or none, for a command on no node), an `fs` command's encoded request | its encoded reply |

1. **`open` is one call.** Disposition and share access travel with the
   open, so an SMB create is one atomic call [ADR 0004 C7.2: Working].
   Share access is checked, reserved and enforced in the core's lock
   service; a layer only forwards it [ADR 0004 C7.6: Working].
2. **The parent is a node, never a path.** No caller operation takes a
   path; a layer resolves components one `lookup` at a time, so every
   component is authorised in the core (L5, point 1).
3. **`control`** carries the `fs` family of commands that act on a node the
   layer resolved. A descriptor from the operating system is accepted only
   after C7, point 5's checks [ADR 0004 C7.5: Working].
4. **POSIX ACL attribute names are refused** in `extended_attribute` and
   `list_extended_attributes` never shows them [ADR 0004 N42.7: Firm].
5. **Extended attributes are never truncated.** A value longer than a
   non-zero budget fails with `TooSmall` and returns nothing; a budget of
   0 asks only for the value's length; an absent attribute is
   `NoAttribute` [ADR 0004 C46.4: Working; OWN: the getxattr(2) shape the
   POSIX layers present]. `list_extended_attributes` takes no budget and
   returns every name: each system encodes a list differently, so each
   layer computes its own list's length, its size-only answer and its
   too-small error from the names [OWN]. A list whose names, counted as
   each name's bytes plus one, pass 65,536 bytes fails with `Protocol`
   (5.2).

### 5.5 Handle operations

Each takes `&HandleCap` and acts with the handle's authority, checked as
5.3, point 3, then C13, points 2 and 3, say [ADR 0004 C7.3: Working;
C13.2, C13.3: Firm].

| Operation | Request payload | Completion payload |
|---|---|---|
| `read` | offset, length | exactly `length` bytes, or fewer only at end of file, and the read result's `Extensions` (N41, point 10) |
| `write` | offset, bytes | the count written, always the whole payload |
| `read_directory` | a cookie (`u64`, 0 at the start), budget in bytes | entries (name, node, kind, the next cookie), and whether the listing ended |
| `commit` | `CommitReason`, durability (data, or data and attributes), boundary (all dirty data up to now) | nothing |
| `lock_handle` | `LockRequest` | as `lock` |
| `subscribe` | a change-notification filter (point 7), and whether the subtree is watched (a directory handle only) | nothing; events then arrive on the stream (5.10) |
| `unsubscribe` | none | nothing; idempotent when the handle has no subscription |
| `get_information` | none | `Attributes` |
| `set_information` | `SetAttributes` | `Attributes` |
| `set_disposition` | delete on close, or not | nothing |
| `rename_handle` | target parent, target name, `RenameFlags` | nothing |
| `seek` | offset, whence (data or hole) | the resulting offset |
| `copy_range` (reserved) | source offset, a second `&HandleCap` and its offset, length, the clone flag | the count copied, always the whole length |
| `allocate` (reserved) | offset, length, whether the size may grow | nothing |
| `punch` (reserved) | offset, length | nothing |

1. **A short read is the end of the file, and only that.** A read that
   cannot return every byte up to the end of file in its range fails; it
   never returns fewer bytes for another reason [ADR 0004 C46.4: Working].
   A hole reads as zeros [ADR 0004 N46.4: Working].
2. **`write` writes the whole payload or fails.** No partial count is
   reported [ADR 0004 C46.4: Working; OWN: a partial count lets an
   application believe a prefix is stored when nothing is].
3. **`read_directory`** returns whole entries until the budget is reached;
   an entry that does not fit ends the reply. A listing that fails after
   entries were returned in earlier replies fails its next call; a cookie
   the core did not issue for this handle, or one from before the
   directory changed, fails with `Stale` [OWN; ADR 0004 C46.4: Working].
4. **Rename and delete through a handle** also need the delete right on
   the source directory; a rename needs fresh authority on the target
   directory [ADR 0004 C7.3: Working].
5. **`seek`** treats the whole file as data: seeking for data returns the
   offset if it is below the size; seeking for a hole returns the size. An
   offset at or past the size fails with `PastEnd`, which the POSIX layers
   present as `ENXIO`, lseek(2)'s answer; the exact values at the end of
   the file are the Linux layer's (issue #92) [ADR 0004 N46.2: Working].
   It is a handle operation because it acts on an open file (C7, point 3's
   rule); C7, point 3, does not name it, and 13, Q7, asks for that line.
   C13, point 2 checks every C7, point 3 handle operation, including
   `subscribe` [ADR 0004 C13.2: Firm]. Every handle operation on this page
   uses that check, including `seek` and the reserved ones [OWN reading;
   13, Q7].
6. **`commit`** follows 5.12, point 6.
7. **The change-notification filter** is a set of the effect kinds of
   5.10: entries (names added, removed or renamed), attributes, data, and
   rights. These four bits are the only ones defined (5.2, point 8). A
   layer whose system offers finer filters maps each of its own onto these
   kinds, and an event reaches the subscription when its effects meet the
   filter; the SMB front end's mapping of its completion filter is S2's
   [OWN: the core can only report what its invalidations know].
8. **`unsubscribe`** is an ordinary handle operation. It follows 5.3,
   point 3 and the authority rules of C13, points 2 and 3, and completes
   as 5.8 says. Removing a subscription the handle does not have succeeds
   and changes nothing [OWN].

### 5.6 Binding operations, and the rules every operation keeps

1. **Binding operations** take the `BindingId` and what they name, and no
   capability to act with: never a `CallerCap`, never a `&HandleCap`.
   `release` and `release_directory` take the `HandleCap` they end, by
   value, so the layer holds no copy afterwards [ADR 0004 C7.4: Working]:

   | Operation | Request payload | Completion payload |
   |---|---|---|
   | `forget` | node, count | none: it has no reply |
   | `release` | `HandleCap` by value | nothing; it never fails |
   | `release_directory` | `HandleCap` by value | nothing; it never fails |
   | `reclaim` | node | nothing |
   | `cancel` | `RequestId` | none: it has no reply |
   | `volume_sync` | node (any node of the volume), or the whole binding | nothing, or the commit errors of 5.12, point 6 |
   | `pin`, `unpin` | node | nothing; `pin` may fail with `Busy` (C11, point 10) |
   | `acknowledge` | `Ack` (5.10) | none |
   | `purge_failed` | `PurgeFailed` (5.10, point 5): a node and the revision delivered, or a node the binding holds and the overflow's revision | none |

   `acknowledge` and `purge_failed` answer the invalidation stream; they
   release state the binding holds, as C7, point 4, requires, and are
   listed here so that every call a layer makes is in one of the three
   kinds [OWN].
2. **Release never fails, and holds no wait.** `release` and
   `release_directory` end the handle in the core's table at once, and a
   commit they need (L6, point 5) continues on its own under the handle's
   retained authority; its result goes to the side channel [ADR 0004 C9.4:
   Working; L6.5: Working]. Releasing a handle the core recorded for this
   binding that is no longer live (revoked, its generation retired, its
   node stale) is ordinary: it ends the record and is never a layer fault,
   since a FUSE kernel sends a release for every open, revoked or not.
   A `HandleCap` with no record for this binding (another binding's,
   another mint's, or one already released) is counted as a layer fault.
   An out-of-process release whose handle identifier differs from the one
   recorded for its nonce is also counted as a layer fault. In either
   case the release leaves the records alone and answers success
   [OWN: release's contract is "the layer holds nothing now", which holds].
3. **Binding operations change no data.** `volume_sync` flushes, through
   the commit path, only what the binding's handles already hold dirty,
   and is the one binding operation that waits: it has a request-table
   entry and a deadline as a commit has (5.8, point 3);
   `reclaim` and `forget` drop the binding's references; `pin` and `unpin`
   move the binding's pins. None names a caller, so none can act for one
   [ADR 0004 C7.4: Working].
4. **`forget` counts are bounded.** A count larger than the references the
   binding holds drops them all and is counted as a layer fault; it never
   wraps [OWN].
5. **Unknown critical extensions.** A request whose `Extensions` holds a
   critical tag the core does not know is refused whole with
   `NotSupported` before any effect; the reply to a request with unknown
   non-critical tags names them as ignored [ADR 0004 N41.4, N41.9: Firm].
6. **One completion.** Every request except `forget`, `cancel`,
   `acknowledge` and `purge_failed` gets exactly one completion (5.8). The
   four without a reply get none, and a layer never waits for one [OWN;
   for FUSE, a FUSE_INTERRUPT "requires no response" `[E61: CONFIRMED]`].
7. **No made-up values.** A completion's every field comes from the core's
   state; a field the core cannot fill fails the operation rather than
   being filled with a default [ADR 0004 C46.4: Working]. The creation time
   records whether the server supplied it (N47, point 6). A value from the
   server that the contract cannot carry (a name that is not a `Name`, a
   link target over its cap, a time outside C38's range) fails the
   operation with `Protocol` (5.12, point 5).
8. **Reserved operations are present and refused.** Copy-range (with or
   without the clone flag), allocate, punch, extended-attribute writes and
   removals, the named-stream selector in `open`, and rename flags
   (`RenameFlags::no_replace`, and exchange) are part of the contract.
   Until the volume's capability offers one, the core answers it with
   `NotSupported`, per operation, never by refusing the kind for the whole
   binding [ADR 0004 N46.1: Working; N43.1, N43.2: Working]. Each value a
   reserved operation carries is checked against 5.2's caps first, so a
   refusal never follows an unchecked value. Copy-range, allocate and punch
   are handle operations (two handles for a copy); extended-attribute
   writes and removals are caller operations (C7's rule) [OWN].
   A successful copy-range requires a reviewed enabling specification.
   It must apply the capability and authority checks of 5.3, point 3 and
   C13, points 2 and 3 separately to the source and destination handles,
   and fence the reply on both files (5.9, point 1).
9. **A rename with flags, presented.** The contract value of a refused
   rename flag is `NotSupported` (N46, point 1). C10, point 6, says the
   application sees the operating system's "invalid argument" for "do not
   replace". Both hold: the POSIX layers present `NotSupported` from a
   rename with flags as `EINVAL`, a per-operation row of 5.12, point 2,
   and every other `NotSupported` as that table says [ADR 0004 N46.1,
   C10.6: Working; OWN: the reconciliation]. `Reserved::RenameFlags`'s
   refusal in `ironafs-vfs` is `NotSupported`, which this keeps.

### 5.7 Values

1. **`Attributes`:** node, kind (file, directory, symbolic link, mount
   point not yet resolved, special), size, link count, mode (permission
   bits only, 5.2, point 7), the displayed owner and group (display only,
   L30), access, modification and change times (C38's 64-bit wall time),
   creation time with whether the server supplied it (N47, point 6), the
   data version, the status-change token (N47, point 1; "none" under
   `afs3`), the coherency promise's kind and scope (N47, point 2), and
   `Extensions` [ADR 0004 N41.1: Firm]. Its full field list is fixed with
   the file service's specification (issue #65).
2. **`SetAttributes`:** each of mode, size, access time, modification time
   is either absent, a value, or (for times) "now"; the size is at most
   `i64::MAX` (5.2). An owner or group change
   is refused with `NotSupported` until L31's mapping is specified [OWN: a
   displayed owner grants nothing (L30, point 1), so no local id can be
   taken as an AFS owner].
3. **`FsStatistics`:** block size, total, free and available blocks,
   total and free files, the name cap. Where the server gives no figure,
   the operation fails; it never reports zero or a guess [ADR 0004 C46.4:
   Working].
4. **`LockRequest`:** kind (shared, exclusive, unlock), range (5.2),
   whether to wait, and the owner token the layer gives (an opaque 64-bit
   value naming the lock owner on its system). The rules are L33's; a
   waiting lock waits within its request's deadline. A lock that conflicts
   and was asked not to wait is `WouldBlock`; one that waited to its
   deadline is `TimedOut`; a share-access conflict at open is `Conflict`
   [ADR 0004 L33: Working; OWN: the split]. A conflict never names the
   other holder, so it tells no user who else on the machine holds the
   file (C10, "Why").
5. **`Name`** is defined in 5.2 and in `ironafs-vfs`'s `Name`.
6. **`CommitReason`:** flush, fsync, close, interval, write-through, sync
   [ADR 0004 C9.1: Working].

### 5.8 The request table, deadlines and the completion owner

1. **One lock.** The fence lock (5.9, point 3) also covers each
   binding's `closing` mark, request table, core id map, deadline
   index and writer queue. Ingress in `ironafs-client` checks `closing`
   under that lock. If set, the request ends with the connection.
   Insert each open entry in table, map and index together.
   Keep its id, arrival, deadline, cancel token and flags for a mutation
   sent and a store in progress. Count it against the cap (5.2) until
   write return or binding end.

   Reserve one fixed-size queue slot per entry. Each slot holds the
   reply token and room for an error or a reference to ready data.
   Keep the bytes charged to the in-flight read budget until freed
   (C27, point 4). Replies without entries, including refusals and
   `release`, get separate slots up to the layer's pending-id cap
   (fuse-codec.md, 5.6, point 3). Apply the same closing and id checks.
   Record their ids too. Keep a codec refusal with its token inside.
   If no slot is free, start teardown. The reader never waits for
   space or silently drops a request.
2. **Arrival.** Daemon ingress samples on receipt, at the device
   or the adapter endpoint. The core sets the request deadline on
   the boot clock from that stamp (section 6, point 2). A failed
   sample gives `TimedOut` at once without a table entry [C37,
   point 5]. The core accepts neither stamp nor deadline from a layer.
3. **Request interval.** Use 60 seconds by default, configurable
   from 1 to 3,600 seconds [OWN, section 13, Q2]. This covers caller
   and handle operations and `volume_sync`. A commit can have its own
   interval (C9, point 3). Other binding operations complete without
   a table entry or deadline wait.
4. **Claim.** Under the fence lock use the entry itself, never
   a reused id. Only an open entry can be claimed. Sample once
   (5.9, point 3). The writer uses the check's sample.
   At or past the deadline, on doubt or on failure, only `TimedOut`
   wins, or `NotYetStored` for a `commit` or `volume_sync` whose
   store still progresses (C9, point 3). Otherwise use the proposed result.

   Mark the entry claimed with that result and remove it from the
   deadline index. This decides completion.

   An **offer** is a read's data, or its error that rests on cached or
   fetched state: an absent name, a denied right, a missing attribute,
   an offset past the end or a server's refusal. Only the writer claims
   an offer (5.9, point 2). In that hold take the next submission number
   (section 6, point 4), mark it in flight and record every node the
   reply hands over as held. Other errors and replies without entries
   take neither nodes nor numbers. Unless closing, their claimants queue
   the result without waiting, replacing any queued offer in place.
5. **Writing.** Each in-process binding has one writer. It waits
   unlocked on a `Signal` with `Clock::wait` when idle. Signal it
   after unlocking on enqueue or closing. The codec session lock
   protects the phase and pending layer ids. The reader releases
   it after decode, before ingress. The writer takes it
   **before** the fence lock so it need never wait after the check.
   Use 5.9, point 2 for every reply, errors and refusals included.

   When the write returns, finish any submission number under the
   fence lock before taking more work. Signal the outcome after release.
   Log a failed write. Its nodes stay held and its request gets no
   answer before the connection ends (Q10).
6. **Housekeeping** uses `Clock::wait` on the boot clock for the next
   open request deadline, invalidation delivery deadline or purge retry
   across bindings. Signal it on an earlier timer. Claim due requests
   by point 4. Never wait on a worker, device, `Disk` or `Rpc`
   (seams-and-scheduling.md, 5.7, points 3 and 4).
   Out of process the front end owns its OS requests under the
   same rules with its own table and timer. The daemon completes
   the IPC request. A late reply loses at the front end (S1) [OWN].
7. **Cancel.** Ignore a cancel without an open entry. An interrupt
   can follow an answer `[E62: CONFIRMED]`. For an in-process read
   claim `Interrupted` by point 4, then fire the cancel token. For
   other requests fire the token. The worker on `Cancelled` tries
   `Interrupted` only before sending a mutation.
   After send, every wait (RPC, disk and read-back) uses only the
   shutdown cancel. Resolve the outcome within the deadline or read
   it back. Never repeat the mutation [ADR 0004 C28.4: Firm].
   See fuse-codec.md, 5.6, point 2 for the no-reply rule `[E61: CONFIRMED]`.
   FSKit has no per-operation cancel in the macOS 27.2 headers
   inspected `[E63: CONFIRMED]`. SMB cancels by `MessageId` on the
   same connection `[E65: CONFIRMED]` (S2).
8. **Executor or table full.** Ingress completes the request at
   once with `Busy`, counted, without an entry [C39, point 2].
9. **Shutdown and teardown.** In one fence hold set `closing` first,
   revoke handles (C14, point 3), claim **every** open entry with
   `Interrupted` subject to point 4 and discard unsent replies.
   After release fire the entries' cancel tokens. A sent mutation
   runs on under point 7. It cannot claim again and gets no reply.
   Q10 covers device entry, writes in progress and connection end. Until
   it is settled, a completion already claimed may go unwritten there.
10. **Suspend.** Claim requests due during sleep at the first instant
    back (seams-and-scheduling.md, 5.6, point 7). Other requests keep
    their deadlines. Section 13, Q1 proposes the Working amendments
    to C37 and O45.

### 5.9 The fence check at submission

Points 2 to 6 cover in-process reads [OWN, C16, points 1 to 3 and 5].
See point 7 for other processes and section 13, Q10 for mutations.

1. **Dependencies.** Check every node the reply describes or lets the
   kernel cache. Reads take no object locks at submission. For a mutation
   the proposed lock set remains the objects below, aliases sharing one
   lock. Take them in ascending (cell, volume, vnode, uniquifier) order
   before the check and release together after the claim (C39, point 4).

   | Reply of | Nodes |
   |---|---|
   | `lookup`, `create`, `make_directory`, `symlink`, `open` (with a name) | the parent and the entry's node |
   | `link` | the node and the new parent |
   | `rename`, `rename_handle` | both parents, the moved node, and the replaced node if any |
   | `unlink`, `remove_directory` | the parent and the removed node |
   | `read_directory` | the directory |
   | `copy_range` | both files |
   | every other operation | the node it names, or its handle's node |

2. **Submission.** Offer only a reply the layer can encode (Q10).
   Under the fence lock the worker queues the data and ticket only
   while open. The entry stays open. The worker waits unlocked
   for this attempt's one-shot outcome with `Clock::wait` until the
   original deadline (point 6). A claim ends the attempt.

   The writer runs one step per reply (5.8, point 5).
   1. Take the fence lock. If closing, unlock both and exit.
      If the queue is empty, unlock both and wait. Otherwise pop
      the head. For a claimed result or a reply without an entry
      go straight to step 5.
   2. Sample once (point 3) for the check and claim.
   3. **Check** the ticket against the core.
      - Match the request, binding, operation, context and configuration
        generation. Check the credential and rights generations. Require
        a live caller or a live, unsuspended handle. For a handle check
        rights at open intersected with current rights. Where bound
        to an incarnation, require the context's local volume epoch
        in the fence table to exist and match it (C13, points 1 and 2).
        An anonymous handle has none (callbacks.md, 5.6, point 3).
      - Require a valid grant bound to this file, operation, binding
        and both generations. Its network generation must still match
        the current network (C23, point 2). Check grant expiry and
        any token expiry.
      - Look up each dependency by current context and credential
        generation. Compare its tuple (callbacks.md, 5.6, points 2 and
        3). Check freshness under its point 5, including promise expiry,
        the validation time against T, the trust deadline, network,
        episode, hold and lowering count as the branch requires.
      - An offered error needs no grant for the right it denies.
        A server's refusal needs no grant or fresh entry. Compare its
        send ticket's tuple instead.
      - Reject stale nodes, gates on needed state and pending overflow.
   4. Apply 5.8, point 4 at step 2's sample. Expiry wins even on
      check failure. Take the error straight to step 5. Otherwise
      claim the offer if step 3 passed. If it failed in time, discard
      only the offer. Keep the entry open, both ids, the reserved
      slot and its unspent token. Unlock both, signal `Fenced`, or
      `NotReady` if only a condition of point 6 failed, and stop.
   5. In the same hold retire the core id and take the token with
      the winning result. Release the fence lock. Encode with that
      token once. On encoder refusal use the returned token for an
      error. Only `Session::finish` on the issuing session retires
      the layer id and yields bytes (fuse-codec.md, 5.5, point 11
      and 5.6, point 3). Release the session lock and write to the
      device at once. No lock crosses the call.

3. **One order for changes.** Every value the check reads changes only
   under the fence table's lock, except the two pause generations below.
   This covers object and volume break counters, suspect and local
   volume epochs, the resume generation, credential, rights, network
   and configuration generations, grants and their lifetimes. It covers
   handle suspension, the end of a caller or handle, the closing mark,
   gates, overflow and any record's retirement or eviction.

   Take this lock last in C39's order. Only the clock's own state
   lock may be taken inside it. Never wait, write to a device
   or wake a waiter under it.

   **Clocks.** Take one `Clock::sample` here per recording, install,
   serve or claim. Compare its episode count (seams-and-scheduling.md,
   5.3, point 2) with the last count handled in the fence table.
   On change raise the resume generation, save the count and set
   overflow. Old tickets fail. Record new tickets with the new
   generation. A failed sample raises the generation and sets
   overflow but supplies no count. Fail the check.
   A later valid sample with a changed count raises again.
   Serve from the trust copy (callbacks.md, 5.6, point 11).

   **Pause.** Rx stores each socket's generation without this lock
   (rx.md, 5.12, point 5). Use sequentially consistent stores and loads.
   Load both before comparison. Each must be even and match its
   recording. Each load orders the check against that socket's raise.
   A later raise counts at the next check. The read overlaps it.
   The advance of every key fences a break lost in the pause, subject
   to C32, A14 and section 13, Q10.

   **Record first.** Record a change and set the gates for its scope
   in one hold of this lock (C16, point 1). Include every binding
   holding any affected node, including aliases. Only then queue events.

   A server-wide invalidation, a pause or a clock episode means
   overflow in every in-process binding (5.10, point 9). For a pause,
   fold unseen raises into overflow here before recording a ticket.
   Only a failed sample or an odd counter prevents recording on
   these clock and pause checks. Without a ticket no call is sent.
   Housekeeping polls both counters and folds raises even when idle.
   Wake housekeeping after release to queue the purges.

   **Breaks.** Answer without waiting for writes (C31, point 1).
   A break recorded first fences even a queued reply. A writer that
   claims first has submitted (C16, point 3). Its read overlaps the
   change and its number covers the write.

4. **The drain.** At delivery the notifier reads the binding's next
   number under the fence lock. After release use `Clock::wait` for
   every lower number still in flight, whatever the node. At most
   one offer qualifies. Other errors and later submissions cannot
   extend the wait. Purge only after the drain. On clock failure or
   timeout neither purge, acknowledge nor report a failure
   (5.10, point 8). Later drains cover the write.
5. **Gated nodes.** From the moment a change is recorded until the binding
   acknowledges its revision, the node's gate in that binding fails step 3
   for a reply that needs the purged state, and operations needing it
   wait as point 6 says [ADR 0004 C16.5: Firm]. An open needs all of it,
   since a new mapping could reach old pages without a request [OWN].
6. **Attempts.** Before each attempt the worker waits unlocked with
   `Clock::wait` until the binding can take its reply: no overflow is
   pending, both pause counters are even, its handle is not suspended
   (C14, point 1), and every gate it needs is open, those that stopped
   its last attempt included. Whoever ends one of these conditions or
   the wait signals after unlocking. For a counter housekeeping's poll
   signals. The wait ends at once with `Stale` if a node it needs is
   stale (5.10, point 5) or its credential generation is retired, and
   with the handle's own error if its handle is revoked.

   Start an attempt only while open and within the original deadline.
   Discard failed replies. One that only these conditions stopped, at
   recording or as `NotReady`, does not count. Every other failure
   does, at install or as `Fenced`. After three counted attempts try to
   claim `Stale` [OWN, C16, point 2]. A wait ending in expiry, clock
   failure or cancellation goes to 5.8, points 4 and 7, never to retry.
   Read back a fenced mutation's outcome without repeating it (C28,
   point 4).
7. **Out of process, the fence epoch carries the fence tuple** [ADR 0004
   C16.6: Firm]. A binding in its own process cannot run step 3's fence
   check, so this page owns telling it that a value of the check changed
   (the callback specification, 5.6, point 2, "What is not in the tuple").
   The daemon advances an out-of-process binding's fence epoch, and pushes
   it on the binding's ordered stream, after it records (C16, point 1)
   any change that could fail a reply of that binding at step 3:
   - every advance of the suspect epoch of a server key the binding holds
     data from;
   - every raise of a pause generation or of the resume generation, for
     every binding;
   - every raise of an object's or a volume's break counter in a context
     the binding serves;
   - every change of a context's local volume epoch for a volume the
     binding holds data from;
   - every eviction from the fence table of an object or volume record of
     a context the binding serves, and, for every binding, the table's
     exhaustion: an evicted or exhausted value reads as no value, which
     matches nothing, so the fence check fails every tuple recorded under
     it (the callback specification, 5.6, point 2, "Values never
     repeat"), and a later break finds no record to raise;
   - every change of a credential or rights generation, and every
     revocation, as C16, point 6, already says.

   Section 13, Q9 leaves the mechanism open.

### 5.10 The invalidation stream and its acknowledgements

The values are `ironafs-vfs`'s `Event`, `Invalidation`, `Overflow`,
`Effects`, `Entries`, `Rights`, `Scope` and `Ack`, and the `PurgeFailed`
report of point 5 [ADR 0004 C17: Working; N47.3: Firm].

1. **Coalesced per node, one revision per binding.** Each binding has one
   revision counter (`u64`, from 1). Every merge into one of its slots, and
   every overflow, takes the next revision. A node's slot holds each
   pending effect (data, attributes, entries, rights) with the revision at
   which it was last merged, and the latest revision delivered for the
   node; the union widens by `Effects::merge` and covers both
   (`Effects::covers`) [ADR 0004 C17.1, C17.6: Working]. Two different
   entry names, or a rename paired with any other names, widen to all
   entries; two contexts' rights widen to all contexts [ADR 0004 N47.3:
   Firm]. A delivery carries the slot's pending effects and the revision of
   its latest merge. **A slot has at most one delivery unanswered:** merges
   that arrive while one is in flight wait in the slot, and are delivered
   after it closes, subject to point 5. The same limit holds for
   overflow. A delivery closes by its answer (point 6) or deadline
   (point 8).
2. **Order.** The core gates the node when it records the change (5.9,
   point 3). The binding then, for each event: drains or fences earlier
   replies (5.9, point 4); applies the operating system's purge; then
   acknowledges [ADR 0004 C17.2: Working].
3. **What an acknowledgement clears.** `Ack::Node { node, revision }` says
   the purge of the delivery carrying `revision` was applied. The core
   clears from the slot each effect whose merge revision is at or below
   `revision`; an effect merged later, even of the same kind, stays
   pending under its own revision, and the node stays gated until it too
   is acknowledged [ADR 0004 C17.6: Working]. `Ack::Overflow { revision }`
   clears the overflow of that revision; a slot merged after it stays.
4. **Only after the purge.** A binding acknowledges only after the
   operating system accepted the purge. For FUSE, a notification the kernel
   answers with "not cached" is a purge applied [UNVERIFIED: the kernel's
   answer for an uncached entry; settled with the FUSE codec, issue #92].
5. **A purge that fails** is reported, never acknowledged, with
   `purge_failed`, carrying a `PurgeFailed`: either `Node { node,
   revision }`, for a delivery of that node's slot, or `OverflowNode {
   node, revision }`, for one node the binding holds that failed under the
   overflow of `revision`. Under an overflow, the binding reports each
   node that failed and then acknowledges the overflow, which clears it for
   every node not reported. For each valid report the core applies C17,
   point 5, and C15, point 6, to that node, which on Linux is: the node
   answers `Stale` in every binding, its handles are revoked, and new opens
   and mappings of it are refused until a purge of it succeeds [ADR 0004
   C15.6: Firm; C17.5, C17.6: Working].

   Keep the failed node's gate closed. Housekeeping offers that
   binding a purge of every effect on that node one second
   after the last delivery closes, never while it is open. An overflow
   that expired is offered again as an overflow. Use a new
   revision and deadline each time. Repeat until acknowledged or the
   binding ends. Keep the node stale until every failing binding has
   done so.
6. **Reports are untrusted, and one rule covers both kinds.** A report is
   **valid** only if it answers an open delivery to this binding:
   - `Ack::Node` and `PurgeFailed::Node`: the revision equals the node's
     unanswered delivery (point 1); the first answer closes it;
   - `PurgeFailed::OverflowNode { node, revision }`: the revision is the
     open overflow's, the binding held the node when the overflow was
     delivered, and no report for that node under that overflow came
     before; the overflow stays open;
   - `Ack::Overflow`: the revision is the open overflow's; it closes it.

   A valid report acts as points 3 and 5 say. Every other report changes
   nothing, and falls in exactly one of two classes:
   - a **fault**, counted, when its revision is above the latest revision
     the core delivered to this binding for that node (or above the latest
     overflow delivered), when the binding never had a delivery for that
     node or does not hold it, when no overflow was ever delivered, or when
     an `OverflowNode` names a node the binding did not hold at the
     delivery of an overflow that is still open; for an out-of-process
     binding, S1 says whether faults tear the binding down;
   - otherwise a **repeat**: ignored, never a fault, whatever the slot's
     state now. That includes a second answer to a delivery, a second
     `OverflowNode` for one node under one overflow, any report naming an
     overflow already acknowledged, and a revision at or below the node's
     latest delivered one that the core delivered to another node.

   For an in-process binding, a late `OverflowNode` for a node the binding
   holds now but did not hold at the overflow's delivery is a repeat once
   that overflow is acknowledged, and a fault while it is open. While an
   overflow is open every in-process reply is fenced (5.9, point 2, step
   3), so that binding can come to hold no new node [OWN]. For
   out-of-process bindings, S1 must specify the daemon-side checks against
   current overflow and node state before a reply is sent or such a
   report can be counted as an overflow fault (13, Q9).

   An acknowledgement never clears effects above its revision, and a
   failure report never revokes anything for a delivery it does not name
   [OWN; ADR 0004 C24.6: Firm: only demonstrated purge failure revokes].
   The core keeps the latest delivered revision of each node the binding
   holds, so the repeat rule is checkable; that memory is bounded by the
   node table.
7. **Rights events name a context.** The core sends a rights event to every
   binding holding the node, and a layer purges for the named context, or
   for all where it cannot tell contexts apart (FUSE's kernel caches are
   shared, L5) [ADR 0004 C17.3: Working].
8. **The event's deadline.** One request interval from delivery (5.8,
   point 3). At expiry or on clock failure housekeeping closes an
   unanswered delivery. This demonstrates no purge failure, so no node
   goes stale and no handle is revoked (C24, point 6). The gates or the
   overflow stay closed to replies, and the same effects are offered
   again as in point 5 [OWN]. No late answer to a closed delivery has
   any effect (point 6).
9. **Overflow.** When a binding's pending slots reach their byte bound
   (C39, point 3; proposed: 1 MiB of slot state per binding), the binding
   gets one `Overflow`: every node it holds is gated and purged, or
   reported under point 5 [ADR 0004 C17.6: Working]. An event a layer does
   not understand is handled conservatively at its scope, or as an
   overflow where its scope cannot be determined [ADR 0004 N47.3: Firm].
   The same overflow rules apply to the changes in 5.9, point 3.
10. **Who writes kernel notifications.** For an in-process binding, the
    notifier thread, holding no core lock (C17, point 4; L5, point 4).
11. **Logout and administrator revocation.** In one fence hold retire
    the credential generation, target every held node of that cell in
    every binding for purge (even without a live handle) and take one
    drain reading per in-process binding (even without targets).
    A binding answers after its drain (5.9, point 4) and acknowledgement
    of every target revision. Even under acknowledged overflow a failed
    node needs a successful retry. So does an expired delivery.
    Out of process require C16, point 6. Succeed only with all answers.
    Retirement stands. The wait and effect of connection end are open (Q10).

### 5.11 Only the composition names `Mint`

1. **The rule.** The type `ironafs_vfs::Mint` is named only by
   `ironafs-vfs` (which defines it), `ironafsd` (the composition, which
   creates the one mint and gives it to the core), `ironafs-client` (the
   core, which holds it), and the test-only crates `ironafs-sim` and
   `ironafs-test-support` (the scripted core, issue #98); and, in `xtask`,
   only the module of the check in point 3 and its planted canary fixture,
   which name it to find it. No layer crate (`ironafs-fuse`, `ironafs-smb`,
   `ironafs-cloudfiles`) and no other crate or module names it. None of the
   allowed crates exposes a function or a macro that returns a `Mint`, or a
   capability built outside the core's record. `Mint` implements neither
   `Default`, `Clone` nor `Copy`, and `Mint::new` is its one constructor
   [OWN; it serves ADR 0004 C8.2: Firm].
2. **Why it is a rule and not only a type.** A crate that builds its own
   `Mint` can make capability values, but the core refuses every one it did
   not record (5.3, point 3), so the rule is a second barrier behind the
   run-time check, not the check itself. It keeps a layer's code from even
   looking like it mints.
3. **How it is checked.** Two checks, each proved to fire:
   - **A token ban.** `cargo xtask check` reads every Rust source file of
     every workspace crate outside point 1's list, as the compiler
     tokenises it (the source reader `check-deps` already uses), and fails
     on any identifier token `Mint`, in code, whatever path, alias,
     `extern crate ... as`, glob import or module re-export it reaches it
     through. Banning the token, not a path, is what closes the alias
     routes: every route that reaches the type must spell its name.
   - **A type ban.** The root `clippy.toml` lists `ironafs_vfs::Mint` under
     `disallowed-types`, so clippy, which resolves types, refuses any use
     of it in any crate; the allowed crates of point 1 each name it at their
     few sites under `#[expect(clippy::disallowed_types, reason = ...)]`.
     The token check also fails on any `allow` or `expect` of
     `clippy::disallowed_types` in a crate outside point 1's list.

   Both run against a planted canary crate that reaches `Mint` each of
   those ways (a direct path, `use ... as`, a crate alias, `extern crate
   ... as`, a glob import, a re-export from a module, an `expect` of the
   lint) and must fail on every one, as `check-bans` proves its bans fire.
   **Limits, which review covers:** stable Rust cannot assemble an
   identifier from macro fragments without a procedural macro, and no layer
   crate may depend on one (C4, point 4), so the token ban sees every name;
   a `macro_rules!` macro exported by an allowed crate that expands to
   `Mint` would hide it, and point 1 forbids such a macro. The checks
   belong with `check-deps`'s layer rules (C4, point 4), which already know
   which crates are layers [OWN; section 13, Q4, asks where they land].
   Until they exist, review holds the rule, as the crate's documentation
   says.

### 5.12 Errors, per operating system

1. **One error type,** `VfsError`, with C46, point 1's values and the
   seven this page adds (point 9); the token
   errors and `SecurityFloor` reach applications as a permission error and
   `OutOfRange` as an invalid-argument error, each with its cause in the
   side channel [ADR 0004 C46.1: Working]. Each layer maps it with an
   exhaustive `match` with no wildcard arm, so a new value does not compile
   until every layer maps it [ADR 0004 C46.2, C46.4: Working].
2. **The mapping.** Names are symbolic; their numbers differ by system and
   are each layer's to take from its system's headers. Linux names are from
   errno(3) `[E60: CONFIRMED]`; macOS names from the SDK's `sys/errno.h`
   `[E63: CONFIRMED]`, and the macOS layer reports each as an `NSError` with
   that POSIX code through FSKit's `fs_errorForPOSIXError` `[E63:
   CONFIRMED]`; NTSTATUS names and values from MS-ERREF 2.3.1 `[E64:
   CONFIRMED]`.

   | `VfsError` | Linux | macOS | Windows (proposed; S2 settles) |
   |---|---|---|---|
   | `NotFound` | `ENOENT` | `ENOENT` | `STATUS_OBJECT_NAME_NOT_FOUND` |
   | `Exists` | `EEXIST` | `EEXIST` | `STATUS_OBJECT_NAME_COLLISION` |
   | `Access` | `EACCES` | `EACCES` | `STATUS_ACCESS_DENIED` |
   | `TokenRequired` | `EACCES` | `EACCES` | `STATUS_ACCESS_DENIED` |
   | `TokenExpired` | `EACCES` | `EACCES` | `STATUS_ACCESS_DENIED` |
   | `TokenRevoked` | `EACCES` | `EACCES` | `STATUS_ACCESS_DENIED` |
   | `SecurityFloor` | `EACCES` | `EACCES` | `STATUS_ACCESS_DENIED` |
   | `ReadOnly` | `EROFS` | `EROFS` | `STATUS_MEDIA_WRITE_PROTECTED` |
   | `NoSpace` | `ENOSPC` | `ENOSPC` | `STATUS_DISK_FULL` |
   | `QuotaExceeded` | `EDQUOT` | `EDQUOT` | `STATUS_QUOTA_EXCEEDED` |
   | `CrossDevice` | `EXDEV` | `EXDEV` | `STATUS_NOT_SAME_DEVICE` |
   | `Stale` | `ESTALE` | `ESTALE` | `STATUS_FILE_INVALID` |
   | `Busy` | `EAGAIN` | `EAGAIN` | `STATUS_INSUFF_SERVER_RESOURCES` |
   | `Offline` | `ENETDOWN` | `ENETDOWN` | `STATUS_NETWORK_UNREACHABLE` |
   | `TimedOut` | `ETIMEDOUT` | `ETIMEDOUT` | `STATUS_IO_TIMEOUT` |
   | `NotYetStored` | `EIO` | `EIO` | `STATUS_UNEXPECTED_IO_ERROR` |
   | `Interrupted` | `EINTR` | `EINTR` | `STATUS_CANCELLED` |
   | `NotSupported` | `EOPNOTSUPP` | `ENOTSUP` | `STATUS_NOT_SUPPORTED` |
   | `WouldBlock` | `EAGAIN` | `EAGAIN` | `STATUS_LOCK_NOT_GRANTED` |
   | `Unreachable` | `EHOSTUNREACH` | `EHOSTUNREACH` | `STATUS_HOST_UNREACHABLE` |
   | `Conflict` | `EBUSY` | `EBUSY` | `STATUS_SHARING_VIOLATION` |
   | `OutOfRange` | `EINVAL` | `EINVAL` | `STATUS_INVALID_PARAMETER` |
   | `NotADirectory` | `ENOTDIR` | `ENOTDIR` | `STATUS_NOT_A_DIRECTORY` |
   | `IsADirectory` | `EISDIR` | `EISDIR` | `STATUS_FILE_IS_A_DIRECTORY` |
   | `NotEmpty` | `ENOTEMPTY` | `ENOTEMPTY` | `STATUS_DIRECTORY_NOT_EMPTY` |
   | `NoAttribute` | `ENODATA` | `ENOATTR` | `STATUS_NONEXISTENT_EA_ENTRY` |
   | `TooSmall` | `ERANGE` | `ERANGE` | `STATUS_BUFFER_TOO_SMALL` |
   | `PastEnd` | `ENXIO` | `ENXIO` | `STATUS_END_OF_FILE` |
   | `Protocol` | `EIO` | `EIO` | `STATUS_INVALID_NETWORK_RESPONSE` |

   **Per-operation rows.** A layer maps by value, and these operations
   override one value: on Linux and macOS, `NotSupported` from a rename
   with flags is `EINVAL` (5.6, point 9) [ADR 0004 C10.6: Working]. Any
   other per-operation row is the layer specification's, and is listed
   there; no per-operation row may map to success.

   The permission and invalid-argument rows are ADR 0004 C46, point 1's
   [Working]. Every other row is [OWN], chosen as the system's own error
   for that condition by its documented meaning, with these reasons:
   - `Busy` and `WouldBlock` share `EAGAIN`, which errno(3) documents as
     "Resource temporarily unavailable" and as the same value as
     `EWOULDBLOCK` on Linux `[E60: CONFIRMED]`, as on macOS `[E63:
     CONFIRMED]`; both are retryable, so sharing a code loses nothing an
     application acts on, and the side channel tells them apart;
   - `NotYetStored` is `EIO`, the error an application already treats as
     "the data you wrote is not safely saved" at `fsync` and `close`; a
     timeout code would read as "try again later" for data that is in fact
     only in the journal (C9, point 5);
   - a lock that cannot be granted without waiting is `WouldBlock`, so a
     non-waiting POSIX lock fails with `EAGAIN`, its usual answer;
     `Conflict` is for share access and for a change that collides, and
     `EBUSY`, "Device or resource busy" `[E60: CONFIRMED]`, is the nearest
     POSIX meaning;
   - `Stale` is `ESTALE`, "Stale file handle" `[E60: CONFIRMED]`, the
     condition it names;
   - the seven added values take the errors errno(3) documents for the
     same conditions: "Not a directory", "Is a directory", "Directory not
     empty", `ENODATA` as "The named attribute does not exist", "Result too
     large", "No such device or address" (lseek(2)'s answer for data or a
     hole past the end), and "Input/output error" `[E60: CONFIRMED]`; macOS
     names the missing attribute `ENOATTR`, "Attribute not found" `[E63:
     CONFIRMED]`; the NTSTATUS rows are error-severity values of MS-ERREF
     2.3.1 `[E64: CONFIRMED]`. `Protocol` and `NotYetStored` share `EIO`:
     both tell an application the operation did not do what it asked, and
     the side channel tells them apart;
   - on Linux `ENOTSUP` and `EOPNOTSUPP` are one value `[E60: CONFIRMED]`;
     on macOS they differ and `ENOTSUP` is "Operation not supported" `[E63:
     CONFIRMED]`. Never `ENOSYS`: L2, point 4, and N43 forbid it for any
     operation a volume could later offer, and the contract answers every
     operation itself.
3. **Windows: errors only of error severity.** An NTSTATUS's top two bits
   are its severity, and 3 means error `[E64: CONFIRMED]` (2.3). Every
   NTSTATUS in the table has error severity (values `0xC…`): MS-ERREF lists
   `STATUS_DEVICE_BUSY` as `0x80000011`, a warning, so it is not used for
   `Busy`, and `STATUS_NOTIFY_ENUM_DIR` (`0x0000010C`) is used only as the
   change notification's "rescan" (C17, point 5), never as an error `[E64:
   CONFIRMED]`. A test checks every NTSTATUS the SMB mapping can return has
   error severity [OWN: a warning or success status could let a client
   proceed as if the request worked, which C46, point 4, forbids]. The
   Windows column is a proposal; the SMB front end's specification (S2)
   fixes it against MS-SMB2's server rules, and may differ by operation
   (for example `STATUS_OBJECT_PATH_NOT_FOUND` for a missing intermediate
   component).
4. **Errors before the contract.** A layer refuses bytes that are not a
   `Name` before calling the core, with its system's own error:
   `ENAMETOOLONG` for `NameError::TooLong`, `EINVAL` for every other
   `NameError` on Linux and macOS; `STATUS_OBJECT_NAME_INVALID` on Windows
   (proposed; L24 and L25 settle it) [OWN]. A request whose extension list
   breaks its caps is refused as `NotSupported` (5.2, point 5).
5. **A server value the contract cannot carry** fails the operation with
   `Protocol`, cause in the side channel: a directory entry whose name is
   not a valid `Name`, a link target over its cap, a time outside C38's
   range, a reply over its cap (point 7). The listing or reply is never
   shortened to leave it out [ADR 0004 C46.4: Working; OWN: `Protocol`,
   because the server, not the caller, sent the value]. `OutOfRange` stays
   for a value the caller supplied that the protocol cannot carry (C38,
   point 3).
6. **`commit` and its errors.** `commit` (and `volume_sync`, for the
   commits it makes) returns success only when the server accepted the
   store; a claim at its deadline while the store is still making progress
   completes it with `NotYetStored`, whoever makes the claim (5.8, point
   4), never `TimedOut` and never success; otherwise the store's own error
   [ADR 0004 C9.3, C9.5: Working]. The Linux layer maps FLUSH and FSYNC to
   it as L6 says, and RELEASE never fails [ADR 0004 L6: Working; C9.4:
   Working].
7. **A reply over its cap.** An `Rpc` call that ends
   `NoReply(ReplyTooLarge)` (the seams specification, 5.4, point 2) fails
   its request at once with `Protocol`, is not retried, and does not mark
   the server unreachable; its own event, naming the server and the RPC,
   goes to the side channel [OWN: the peer answered with more than any
   reply the contract can carry; neither "timed out" nor "unreachable" is
   true, a retry meets the same cap, and "invalid argument" would blame
   the caller].
8. **An abort code** is classified by the RPC and the server that returned
   it, never by its number alone, before it becomes a `VfsError` [ADR 0004
   C46.3: Working]. That classification is the protocol specifications'.
9. **The seven added values.** C46, point 1, lists the values the error
   type "include[s]"; the layers need seven more to present their systems'
   errors without inventing them: `NotADirectory`, `IsADirectory`,
   `NotEmpty`, `NoAttribute`, `TooSmall`, `PastEnd` and `Protocol`. Each
   is a distinct condition the core decides and a layer cannot derive from
   another value, and each fails, never succeeds [ADR 0004 C46.1, C46.4:
   Working; OWN: the seven]. Section 13, Q5, records that a reading of
   C46, point 1, as a closed list would make this a Working amendment.
   Adding them changes the crate's enum (so every layer's match), and the
   local IPC specification's numbering of contract values (issue #62).

## 6. Arithmetic

1. `offset + length` for read, write, allocate, punch and lock ranges, and
   for both the source and the destination range of copy-range: checked
   addition in `u64`, then compared with `i64::MAX`; an overflow or an
   excess is `OutOfRange` (5.2). A `SetAttributes` size is compared with
   `i64::MAX` the same way.
2. Add the request interval to arrival with checked nanosecond
   addition in `ironafs-time` (5.8, points 2 and 3).
   Overflow gives `TimedOut` at ingress [OWN].
3. A binding's revision counter: `u64`, raised by one per merge or
   overflow with checked addition. A binding whose counter would overflow is
   torn down [OWN: unreachable in practice, and never a wrap that would let
   an old acknowledgement clear a new effect].
4. Submission numbers start at zero. Advance the next number by one
   with checked `u64` addition per claimed offer (5.8, point 4).
   Start teardown before a claim would wrap it.
5. `forget` counts: subtraction saturating at zero, with the excess counted
   (5.6, point 4).
6. Extension list totals: checked addition against `MAX_EXTENSION_BYTES`
   (`Extensions::push`).

## 7. Errors and failure

1. Every refusal in 5.2 and 5.3 completes the request with the error named
   and leaves the core's state as it was; nothing is applied in part
   [ADR 0004 N41.4: Firm].
2. A capability check that fails never reveals what the capability named
   in another binding (5.3, point 3).
3. A layer fault (5.2, 5.3, 5.6, 5.10) is counted **per binding**, one
   counter for each binding whatever the fault's kind, and logged once per
   episode; it is never counted against another binding or against a
   credential context. Whether repeated faults tear a binding down is S1's
   for an out-of-process binding and the FUSE layer's for FUSE [OWN].
4. Clock failures follow 5.8, points 2 and 4.
5. Every failure path fails closed: an uncertain fence, an unacknowledged
   purge, a drain that did not finish, an unreadable deadline and an
   unknown critical extension all end in a refusal, a purge failure or a
   gate that stays closed, never in a served reply or an applied purge.

## 8. Security

| Who | Could try | Stopped by |
|---|---|---|
| A buggy or compromised layer | to act for a caller it does not serve | 5.3: no minting outside the core, the record check per binding (C8, point 2; C45, point 4) |
| The same | to use a capability of another binding | 5.3, point 3 |
| The same | to exhaust the daemon's memory with large values or many requests | 5.2's caps, the bounded table (5.8, point 1), the bounded slots (5.10, point 9) |
| The same | to clear an invalidation it never applied | 5.10, points 3 and 6: an acknowledgement clears only up to its revision; a forged one only hides the purge in its own operating system, which it already controls |
| The same | to revoke other users' handles, in other bindings, with forged failure reports | 5.10, point 6: a report naming no delivery the core made to this binding changes nothing and is counted |
| The same | to hold locks or subscriptions without limit | 5.2, point 9 |
| The same | to withhold a purge answer | 5.10, point 8: its own gates stay closed and requests there end at their deadline. Only a reported failure makes a node stale elsewhere (5.10, point 5) |
| A local user | to read data after a revocation through a reply already in flight | 5.9: check through claim under one lock, then drain before purge (5.10, point 11) |
| A slow or hostile server | to hang a process | 5.8, points 4 to 6 bound the claim even with a stuck worker |
| The same | to send an oversized reply | 5.12, point 7 |
| A layer's own error mapping | to turn a failure into success | 5.12, points 1 to 3: exhaustive matches, per-operation rows that never reach success, error severity only |

What this page does not stop: a compromised out-of-process front end can
act for the users it currently serves on its own bindings (ADR 0004 C8,
"Why"; C45, point 4).

## 9. How the invariants are kept

| Invariant | Kept by | Test that fails if broken |
|---|---|---|
| C7, point 4 | 5.6, points 1 to 3 | `ironafs-vfs`: compile-fail `binding_op_takes_no_caller`; `ironafs-client`: `binding::volume_sync_flushes_only_held` |
| C8, point 2 | 5.3; 5.11 | `ironafs-vfs`: the compile-fail doctests of `capability.rs`; `ironafs-client`: `capability::other_binding_refused`, `capability::foreign_mint_refused`; `xtask`: `mint_check_fires_on_canary` |
| C9, point 4 | 5.6, point 2 | `ironafs-client`: `binding::release_never_fails` (including a stale cap) |
| C9, point 5 | 5.8, point 4; 5.12, point 6 | `ironafs-client`: `commit::not_yet_stored_at_deadline`, `commit::deadline_claim_by_worker_is_not_yet_stored` (M3) |
| C13, point 2 | 5.3, point 3; 5.5 | `ironafs-client`: `handle::lost_right_refused_kept_right_works` |
| C16, point 2 | 5.9, points 2 and 6 | `ironafs-client`: `read::break_before_submission_is_fenced` (the seams specification's), `read::wait_is_not_an_attempt` |
| C16, point 3 | 5.9, points 1 to 3 | `ironafs-client`: `submit::break_after_claim_is_delivered`, `submit::parent_break_fences_lookup`, `submit::parent_break_fences_not_found`, `submit::generation_change_before_claim` |
| C16, point 5 | 5.9, points 3 and 5 | `ironafs-client`: `binding::gate_set_when_recorded` |
| C17, point 2 | 5.9, point 4; 5.10, points 2 and 4 | `ironafs-client`: `binding::drain_before_purge`, `binding::expired_delivery_revokes_nothing`, `binding::ack_only_after_purge` |
| C39, point 2 | 5.8, point 8 | `ironafs-client`: `ingress::executor_full_is_busy_and_counted` |
| C39, point 4 | 5.8, points 5 and 6; 5.9, points 1 and 2 | `ironafs-client`: `submit::no_lock_across_kernel_write`, `submit::session_before_fence` (lock-order check in the simulator) |
| C46, point 4; L1, point 2 | 5.5, points 1 to 3; 5.12, points 1, 3, 5 | `ironafs-vfs`: compile-fail `mapping_without_wildcard`; `ironafs-fuse`: `errno::every_value_maps_to_an_error`; `ironafs-smb`: `ntstatus::all_error_severity`; `ironafs-client`: `readdir::bad_server_name_fails_listing` |
| L1, point 7; O45, point 3 | 5.8 | the simulator's invariant "every OS request completes within its deadline" (the seams specification, 10.5); `ironafs-client`: `request::deadline_beats_stuck_worker`, `request::late_writer_claims_deadline_error`, `request::one_writer_per_request` |
| N41, point 4 | 5.6, point 5 | `ironafs-vfs`: `extension::first_unknown_critical`; `ironafs-client`: `request::unknown_critical_refused_whole` |
| N46, point 1 | 5.6, points 8 and 9 | `ironafs-vfs`: `reserved::every_reserved_refused`; `ironafs-client`: `reserved::refused_per_operation`; `ironafs-fuse`: `errno::rename_flags_is_einval` |

## 10. Tests

### 10.1 Golden vectors

None: this page defines no byte layout. The adapter endpoint's encoding is
S1's, with its own vectors.

### 10.2 Round-trip properties

1. The Linux name codec: for every `Name`, `linux::decode(linux::encode(n))
   == n`; for all bytes, `decode` either refuses or returns a name whose
   bytes are the input (`ironafs-vfs`, `tests/it/name.rs`, and the fuzz
   target of 10.4).
2. `Effects::merge`: after `a.merge(b)`, `a` covers the old `a` and `b`
   (`ironafs-vfs`, `invalidation` tests, property form).

### 10.3 Reject corpus

For `Name::new`: the empty string; `.`; `..`; any byte string with `/` or
NUL; 256 bytes (5.2). For `Extensions`: a 17th extension; 4,097 bytes in
one extension; 4,097 bytes over two; a repeated tag (5.2, point 5). Each
lives in the crate's unit tests. For the core's checks (`ironafs-client`
and the scripted core): a size of `i64::MAX + 1`; an offset and length
whose sum overflows, for each range of a copy-range; an `access` mask or
open flags with an undefined bit; a 1,025th subscription on a binding; a
second subscription on one handle; a 4,097th lock in one context (5.2).

### 10.4 Fuzz target

`ironafs-vfs_name_linux` is added by #248 in
`fuzz/fuzz_targets/ironafs-vfs_name_linux.rs`. It passes arbitrary bytes
to `linux::decode` and asserts no panic, and that an accepted name's
bytes equal the input and pass every rule of 5.2, point 2. Its 255-byte
cap is `cap 255` in `fuzz/decoders.tsv`, enforced by
`check-fuzz-manifest` and `xtask fuzz`. #75 adds the scheduled job.

### 10.5 Acceptance cases

1. **No layer mints.** Compile-fail tests: a literal capability, a
   changed binding, a cloned `HandleCap`, a `HandleCap` passed as a
   `CallerCap`, a `Default` capability, a `Default` or cloned `Mint`, and a
   binding operation other than `release` and `release_directory` called
   with a capability argument. Each must fail to compile with the error
   code named (rule 15).
2. **Another binding's capability.** Start: two bindings, a caller
   capability minted on the first. Events: a lookup on the second with it.
   Result: `Stale`; the fault is counted; nothing is looked up (issue #98's
   scripted core, then `ironafs-client`).
3. **Deadline beats a stuck worker.** Start: a read whose worker is held in
   a `Disk` call. Events: virtual time reaches the deadline. Result: the
   completion owner completes it with `TimedOut` at the deadline's instant;
   the worker's late offer fails.
4. **Late success discarded.** Hold the timer. Let the writer check
   at the deadline. It sends `TimedOut` once. Release the timer.
   It loses. Repeat the late claim for a commit still making progress.
   Expect `NotYetStored`.
5. **Cancel before and after a mutation.** Start: a create. Events: a
   cancel before the RPC is sent; separately, a cancel after it is sent.
   Result: the first completes `Interrupted` and sends nothing; the second
   waits for the outcome and completes with it, or `TimedOut` at the
   deadline with the outcome read back.
6. **Suspend across a deadline.** Run seams-and-scheduling.md,
   10.5, point 7. Only the due request times out.
7. **Fence and claim are one step.** Start: a read reply ready to submit.
   Events, each order across a seed sweep with an interleaving witness (the
   seams specification, 5.6, point 6): a callback break recorded, and the
   submission's claim. Result: break first, the reply is fenced and
   retried; claim first, the reply is delivered and the notifier's drain
   waits for its write before the purge. Repeated for a `lookup` with the
   break on the parent, then a volume break naming another file. Repeat
   with a cached absent name and a cached denial, breaking the parent and
   the node between the decision and the claim. Neither error is written.
   The next attempt answers from the new state.
   A credential change cannot fit between check and claim either.
   Test step 3 of 5.9, point 2 with anonymous handles and no epoch.
   Both `read` and `read_directory` pass. Install a token before the
   check. Both handles fail (C14, point 3).

   Install a cold fetch behind a closed gate with no grant or fresh
   entry. The install passes. Submission needs an open gate and
   a valid grant. Repeat with a retired credential. The install fails.

   Vary one input at a time just before submission. Retire or evict a
   record, suspend the handle, end the caller, close the binding or
   change a generation, including just the network or configuration.
   Expire the token or grant. Let the promise or trust lapse with the
   last validation older than T. No such reply wins. With a current
   tuple and valid authority, a lowering alone permits the bounded
   branch within T (callbacks.md, 5.6, point 5).
8. **A second event during a purge.** Start: a rights event and an entry
   event on one node, merged. Events: the binding begins the purge; a data
   event arrives; the binding acknowledges the first revision. Result: the
   data effect stays pending under its revision and the node stays gated
   until it is acknowledged (C17, point 6's test).
9. **Forged and repeated reports.** Events: an acknowledgement above the
   latest delivered revision; one for a node the binding does not hold; a
   `purge_failed` for a revision never delivered; then a valid
   acknowledgement sent twice. Result: the first three change nothing and
   count three faults, and no handle in any binding is revoked; the repeat
   is ignored and counts nothing.
10. **A purge that fails.** Events: `purge_failed` for a delivered revision
    of a node two contexts hold. Result: both get `Stale` on that node only;
    their data and records are kept (C15, point 6's test). Under an
    overflow: one node reported failed, then the overflow acknowledged; only
    that node is stale.
11. **Reply too large.** Start: a fetch whose reply exceeds its cap.
    Result: `Protocol` at once, no retry, the server not marked
    unreachable, one event.
12. **Executor full.** Result: `Busy`, counted, no table entry.
13. **Reserved operations.** Each of N46, point 1's operations answers
    `NotSupported` per request, and the next request of the same kind
    reaches the core again (no `ENOSYS`, N43).
14. **An expired delivery.** Fail a clock sample while the drain waits on
    a write. No purge runs. Separately suspend the host past the deadline
    of an overflow whose purge is under way. Each delivery closes. No node
    goes stale, no handle is revoked, and nothing gated is served.
    Restore the clock. A second binding can purge. Return from the write.
    The next delivery succeeds and an old handle reads.
    Check spacing after a report and after expiry.
    An old acknowledgement clears nothing. Under overflow a node
    failure alone cannot start a retry while delivery stays open.
15. **Closing.** Leave a sent mutation open. Setting `closing` claims
    it. The RPC runs on and no answer follows.
16. **Id reuse.** Reuse an id after the kernel reads the reply but before
    the write returns. The map admits it. Each request gets one answer.
17. **Logout.** Claim a reply naming a node with no handle. Retire the
    generation. Stall its purge and a second binding's drain with no
    targets in turn. Neither permits success. Test acknowledgement.
    Repeat for administrator revocation.
18. **One writer.** Expire a read queued behind a stalled write.
    Check progress on another binding throughout the stall. Return from
    the write. Only the timeout follows. Race cancel, expiry and closing
    with dequeue and retry. Try expiry on both sides of the sample. Check
    at most one claim and one token use. Fill both queue shares. No insertion
    after closing. Fail a write. Its nodes stay held through a purge (Q10).
19. **Waiting is not an attempt.** Hold in turn, for longer than three
    round trips, an overflow, a gate, an odd pause counter and a suspended
    handle, before an attempt and during one. Include a lookup whose child
    alone is gated. No call is sent while waiting. The read succeeds once
    the condition ends. End other waits by a purge failure (`Stale`), the
    deadline (`TimedOut`) and a cancel (`Interrupted`). A break in each of
    three attempts still gives `Stale`.

**Gaps:** every `ironafs-client` test above waits for that crate's
operation code (issues #91, #98 and the M2a operation briefs); the `xtask`
Mint check waits on section 13, Q4; the Windows and macOS mapping tests wait
on their layers.

## 11. Revisit if

Copied from the working decisions this page rests on:

- **C7:** "building a layer shows an operating-system request that fits
  none of the three kinds, or needs a caller the kind does not carry."
- **C9:** "a layer's gate shows a commit point that the reasons below
  cannot express, or that the deadline rule makes an application lose data
  it was told was saved."
- **C14:** "the M2b tests show that renewing a token interrupts I/O in
  progress, or the ten-minute bound in point 5 proves too long or too
  costly against the test cell."
- **C17:** "measurements in M2a show coalescing per node loses an event a
  layer needs, or a layer's operating system offers a purge that cannot
  fail."
- **C37:** "the M2 sleep, hibernation, Modern Standby and VM-pause tests
  show a clock below does not behave as its documentation says, or a
  supported target lacks a valid pair."
- **C39:** "M2 load tests show the fixed set starves a class of work, or
  lock-order checks find an RPC wait under a lock that cannot be
  restructured."
- **C46:** "a layer's error mapping cannot express a contract error without
  losing what the user needs to act on it."
- **N43:** "the kernel's handling of `ENOSYS` for these requests changes so
  that it is no longer permanent for the mount."
- **N46:** "the M2a check below finds that the kernel or common tools do not
  fall back when copy-range is unsupported; or a supported cell offers one
  of the reserved operations."
- **O45:** "the simulator cannot reproduce a failure seen against a real
  cell, or keeping its server models in step with observed behaviour costs
  more than the tests return."
- **L2, L6, L29 (point 3):** as their own triggers state.

This page's own choices reopen if: the M2a load tests show the request
table or the 1 MiB data cap refuses work the executor could do; a layer
shows a name over 255 bytes that its users need; the fence retry count is
reached in a measured break storm without a real staleness; or a binding's
acknowledgement deadline (5.10, point 8) fires on a healthy layer.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| ADR 0004 | DECISION | [ADR 0004](../adr/0004-architecture.md), parts 1 to 4, accepted 2026-11-20: the decisions of section 1, and S1, S2 | throughout |
| Seams | DECISION | [The seams specification](seams-and-scheduling.md), draft (2026-11-21): 4, 5.3, 5.4 point 2, 5.6 points 6 and 7, 5.7 point 4, 5.8, section 13 Q3 | 5.8, 5.9, 5.12 point 7 |
| Callbacks | DECISION | The callback service specification, draft, issue #66 (pull request #119): section 4's terms "Fence tuple", "Fence table" and "Ticket"; 5.6, points 1 to 3 and row P1 of point 9 | 4, 5.9 points 2, 3 and 7, 13 Q9 |
| Rx | DECISION | The Rx specification, issue #55: 5.12, point 5 (the pause generation) | 5.9 point 3 |
| Incarnation | DECISION | The volume incarnation specification, draft, issue #78 (pull request #125): 5.6, points 1 and 3 (the local volume epoch and its copy in the fence table) | 5.9 point 7, 13 Q9 |
| IPC | DECISION | The local IPC specification, draft, issue #62: its request cap and its numbering of contract errors | 2, 5.2 |
| E60 | DOCUMENTATION | errno(3), Linux man-pages 6.19, page dated 2026-05-28; register row E60 | 5.12 |
| E61 | DOCUMENTATION | fuse(4), Linux man-pages 6.19, page dated 2026-02-08; register row E61: DESCRIPTION, the request and reply headers, FUSE_INTERRUPT | 5.3, 5.6, 5.8 |
| E62 | DOCUMENTATION | The Linux kernel documentation, "FUSE", page for 7.4.0-rc3; register row E62: "Interrupting filesystem operations" | 5.8 |
| E63 | DOCUMENTATION | macOS 27.2 SDK headers: `sys/errno.h`, `sys/syslimits.h`, FSKit's `FSKitFunctions.h`, `FSVolume.h`, `FSTask.h`; register row E63 | 5.2, 5.8, 5.12 |
| E64 | SPECIFICATION | [MS-ERREF] 2.3, "NTSTATUS" (page updated 2024-10-30), and 2.3.1, "NTSTATUS Values" (page updated 2024-11-20); register row E64 | 5.12 |
| E65 | SPECIFICATION | [MS-SMB2] 2.2.30, "SMB2 CANCEL Request", page updated 2026-03-06; register row E65 | 5.8 |
| OWN | OWN | IronAFS's own design: the caps, the table's size, the request deadline, the claim, the submission step, the drain, the fence retry count, the acknowledgement rules, the Mint check, the error table's OWN rows | as labelled |

No other implementation's source was read for this page. The Linux
kernel's FUSE implementation and libfuse's implementation files are never
read for it ([ADR 0007](../adr/0007-fuse-sources-not-read.md)). No AFS or Rx
document is cited: the contract faces the operating systems, not the
servers.

### 12.1 Observed behaviour

None yet. The FUSE kernel's answer to a notification for an uncached
entry (5.10, point 4) is to be observed with the FUSE codec (issue #92).

## 13. Open questions

- **Q1. The clock of a request's deadline** (the seams specification's
  Q3). **Answer: the boot clock,** counted from arrival. A request issued
  before a night's sleep then ends at resume, rather than holding an
  application for the rest of its deadline in awake time; every
  server-granted deadline the request depends on (callbacks, tokens) is on
  the boot clock already and has expired too (C37, point 1); and an `Rpc`
  call on a boot deadline still retransmits at awake cadence (the seams
  specification, 5.4, point 3). It needs two Working amendments, by their
  own issue: C37, point 1, adds "the deadline of every request from the
  operating system (C39, point 3)" to the boot clock's list; O45, point 3,
  becomes "every OS request completes within its deadline, or, where a
  host suspend crosses the deadline, at the first instant the host runs
  after it" (the request then completes with the deadline's error of
  5.8, point 4). Both amendments are tracked in issue #240. Blocks:
  freezing 5.8, points 2 and 10, until #240 lands; nothing else.
- **Q2. The request deadline's value.** 60 seconds by default, 1 to 3,600
  configurable (5.8, point 3). **Recommendation:** keep it as proposed and
  measure at the M2a acceptance runs against the test cell; the
  configuration key is the configuration specification's (issue #93).
- **Q3. The scripted core follows this page.** **Settled** (issue #98). It
  refuses another binding's capability with `Stale` (5.3, point 3). A
  failed purge names its revision, and an overflow has its own report
  (5.10, points 5 and 6). An acknowledgement counts only for a delivered
  revision; a repeat is ignored, and anything else is a layer fault (5.10,
  point 6).
- **Q4. Where the Mint check lands.** **Recommendation:** in `check-deps`
  (issue #46's checks), with its canary, filed as a follow-up of #67;
  review holds the rule until then.
- **Q5. The seven added error values** (5.12, point 9). C46, point 1,
  introduces its list with "include", so this page reads it as open and
  adds `NotADirectory`, `IsADirectory`, `NotEmpty`, `NoAttribute`,
  `TooSmall`, `PastEnd` and `Protocol`. If the review reads the list as
  closed, adding them is a Working amendment of C46, point 1.
  **Recommendation:** name them in C46, point 1, so the ADR's list and
  the crate's agree, and have the local IPC specification (issue #62)
  number them.
- **Q6. Platform limits to register.** Linux's `NAME_MAX` (255) and its
  extended-attribute value limit, and whether every Windows name of 255
  UTF-16 units fits 255 bytes after L25's mapping, are UNVERIFIED here.
  **Recommendation:** register the Linux limits with the FUSE codec (issue
  #92); settle the Windows question with L24's table, where a longer cap
  for Windows names would be a change of this page.
- **Q7. Handle operations to add to C7, point 3.**
  N46, point 2, requires the core to answer `seek`, and it acts on an open
  file. C13, point 2 (Firm), checks every handle operation of C7, point 3,
  including subscription. This page applies that check to every handle
  operation (5.5, point 5).
  **Settled for this page:** adding "seek to data or hole" and the
  reserved handle operations to C7, point 3, needs a Working amendment.
- **Q8. Mapping rows chosen here.** Every non-ADR row of 5.12, point 2's
  table is [OWN]. **Recommendation:** the FUSE codec's review (issue #92)
  re-checks the Linux column against each operation's documented errors;
  S2 fixes the Windows column.
- **Q9. Who pushes a fence-epoch advance out of process** (5.9, point 7).
  S1 must name the task that observes and coalesces changes (Q10).
- **Q10. What must never happen and what it blocks.**
  - A mutation must never be sent without authority, fence itself on
    its own invalidation or be repeated instead of read back after an
    uncertain outcome. This blocks submission for operations that change
    a server.
  - Coalescing must never miss an affected binding, exceed the stream
    bound or push before recording. This includes eviction, exhaustion
    and both socket counters even without a queued event.
    A reply waiting for stream space must never take an epoch newer
    than its last check or start after the front end applies a later
    advance. Missing end reports must never hold unbounded memory.
    Missing or repeated reports must never change another reply's
    state. This blocks S1's reply and advance order and bindings
    in their own process.
  - Confirmation must never drop a datagram received after the advance
    covering the overload. The datagram that triggers a pause must
    never be dropped before the generation rises. This blocks Rx
    confirmation and pause ordering (rx.md, 5.10, points 4 to 6),
    callback registration and reliance on callback trust.
    Until settled, leave the service unregistered with Rx and use C32's
    bounded revalidation for every read.
  - A directory read must never use a file read's token or bypass
    the codec. Linux directory success is blocked until its encoder
    exists (fuse-codec.md, section 13, Q1).
  - A failed write must never strand a request indefinitely, answer
    it twice, lose a live reference, handle or pin or release one twice.
    Measure which requests still wait and what the kernel kept (#92).
    This blocks failed-write recovery and reclamation (#91).
  - One purge must never strand another behind a blocked notification
    on that binding. Whether they can block each other must be measured
    before choosing the notifier's schedule (#92).
  - Nothing that ends a wait of 5.9, point 6 may itself wait for a
    request in that wait, or for the executor worker it occupies.
    Measure whether an inode or entry purge returns while a request on
    that inode or its directory is unanswered (#92). libfuse warns of
    such a deadlock (ADR 0004, C17, "Why"). Name the thread that fetches
    the rights which resume a handle (C14, point 2). This blocks that
    wait and Linux mount release (#92).
  - Never start a device write after `closing`, free or reuse state
    the writer can still touch, or wait for a write without a boot-clock
    deadline during teardown. No teardown, logout or revocation may block
    another. Logout and administrator revocation must never undo retirement
    or succeed on timeout, clock failure or a missing answer. This blocks
    binding teardown, both waits and Linux mount implementation (#91, #92).
  - A stuck write must never hold a core lock, block housekeeping or
    another binding, or delay boot deadlines behind an awake timer.
    Measure whether a `/dev/fuse` reply write can stall indefinitely on
    a live mount, whether abort unblocks it and whether it can still
    deliver data or fill caches after abort. This blocks a write watchdog
    and Linux mount release (#92).
  - A wait that no request started must never go without a deadline while
    the clock works, take one from a forged arrival or spin through a
    clock fault. The seams specification, 5.3, permits no start for such
    a wait yet: the writer's idle wait (5.8, point 5), housekeeping's for
    deliveries and purge retries (5.8, point 6; 5.10, point 5) and the
    drain (5.9, point 4). This blocks the writer, housekeeping, the notifiers, the timer of
    the out-of-process front end and every binding that needs them.

## 14. Review

The review record is [2026-11-21-m2a-67-contract](../reviews/2026-11-21-m2a-67-contract.md).

See also [volume breaks](../reviews/2026-12-24-66-volume-break.md)
and [reply order](../reviews/2026-12-25-66-fence.md).
