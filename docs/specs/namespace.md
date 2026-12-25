<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The namespace: mount points, volume selection and `@sys`

Status: draft (2026-12-24). Raised in issue #80.

Kind: behaviour, with one protocol part (5.1, the mount-point target, a
string a fileserver sends). Class: S. A hostile or broken fileserver, or
anyone on the path while the null security class is in use, controls the
target string, and the selection rule decides which volume, in which
cell, a path reaches ([README](README.md), "Review class per kind": a
decoder of untrusted input, and a behaviour specification touching the
cache and authorisation).

Sections keep their numbers once the specification is reviewed. Labels
follow [README](README.md), "Labelling claims". Source ids (M1, G1 and so
on) are in section 12.

**The facts here come from documents.** 12.1 adds one lead, on `..` at
three volume roots. The published documents registered here describe mount
points and `@sys` as an administrator sees them: the notation a command
prints, and the rules a client follows. None of them states how a mount
point is stored or marked in the file service, the file id of a volume's
root directory, or what default system-name list a client starts with
(section 12, "What was not used"). So every point that depends on those
facts is MISSING, and nothing is coded from it until the observation lab's
captures settle it (section 13, Q1, Q2 and Q5). What this version does fix
is everything that does not depend on them: the grammar IronAFS accepts
and everything it refuses, the depth and cycle rule, the selection rule,
the substitution rule and every bound. The head of 5.6 says what is still
refused.

## 1. What this implements

[ADR 0012](../adr/0012-authority-on-a-path-under-afs.md) decides whose
authority a path under `/afs` uses. It partly supersedes C8, point 1, C13,
point 1, C16, point 3, C18, C19, point 1, C22, points 2 and 6 and N28, point 4
below, and C22, point 5, which is not quoted. ADR 0004 was amended with it: C11,
C39, C41 and L32, point 4. The quotations are the text as it stands now. Under
each superseded point a note names the decision of ADR 0012 that replaces a
part of it, and those decisions are quoted after N28. This page follows them:
5.8 says what decided each point it asked for.

ADR 0004, overview, constraint 4 (a constraint of the whole ADR):

> **Untrusted input everywhere:** fileserver replies, callbacks, XDR,
> local IPC, configuration, requests from the operating system, and SMB
> messages before authentication. No panics, checked arithmetic and byte
> limits apply to all of it (coding standards rules 1 to 3).

ADR 0004, C6, points 1 and 4 (**Firm**):

> 1. Each protocol component is written from a behaviour specification in
>    `docs/specs/` that names its sources, under
>    [ADR 0001](../adr/0001-licence-and-dont-copy.md). No specification, no code.
>
> 4. A fact about the AFS protocols that this ADR could not tie to a public
>    source is an input to a specification, never something to code from.
>    Each decision below says where it leans on one.

ADR 0004, C8, point 1 (**Firm**):

> 1. A caller capability is an opaque value the core mints for one binding
>    and one credential context (C40), when the layer presents the operating
>    system's own statement of the caller: the uid in a FUSE request header
>    `[DES-022]`, FSKit's context `[DRV-025]`, or the authenticated SMB session
>    (L17, L18). Calls on the control endpoint take their caller from the
>    peer credentials of C45, point 1, instead.

(Partly superseded by ADR 0012, decision 1: the capability names one binding
and one live attested caller, where this point names one credential context.)

ADR 0004, C11, points 1, 3, 5 and 8 to 10 (**Working**; points 1, 3, 9 and 10
as amended on 2026-12-24):

> 1. A node id is 64 bits. **A node stands for one step of a path.** Its key
>    is the parent node, the name asked for, the object found (cell, volume,
>    vnode and uniquifier), its kind (a mount point is a kind of its own),
>    and whether the parent was used to enter a volume; if it was, also that
>    volume's root. A cell's entry in the dynamic root has the cell and the kind
>    of path the name led to in place of the object, so a name that later leads to
>    another cell gives another node. The node's **anchor**, how its volume was entered,
>    follows from these, and names the whole chain of mounts. Several nodes
>    may name one file. The dynamic root and its entries are the client's
>    own nodes and hold no file object.
>
> 3. A node has one parent, so every directory a layer is shown is
>    single-parented, also when one volume is mounted in two places or a
>    server names one directory twice. A reverse index sends each callback
>    break and each local change to every node of the file. It also leads
>    from a volume's root, and from the volume, to every node that shows that
>    root, until the layer lets go of the node or has been made to forget
>    what it showed.
>
> 5. A file's read-write, read-only and backup volumes have different ids
>    ([OpenAFS administration guide, "About Volumes"](https://docs.openafs.org/AdminGuide/HDRWQ177.html)),
>    so their paths are different nodes.
>
> 8. A chain of mounts is bounded in depth and checked for cycles, as L32,
>    point 3, states. A chain that exceeds the bound or repeats a mount
>    point is refused, never followed.
> 9. A mount point resolves to a volume in the requesting context (C18,
>    point 1). The mount point's own node names the mount-point object and is
>    shared by all contexts. A node found through it names the root it was
>    found in, so two contexts that resolve one mount point to different
>    volumes get different nodes below it. A shared node decides nothing:
>    a caller's operation that names it, and a handle operation that names it
>    beside its own object, prove the path to it with the caller's own authority.
>    The object of a live handle needs no such proof, for an operation with that
>    handle's authority, and a binding operation (C7, point 4) proves no path
>    (ADR 0012, decision 5, point 4).
> 10. **A full node table.** Each node's record is charged once, to the local
>     account whose operation first made it (C27, point 4), until the record
>     is removed. The dynamic root is charged to the pool. A new record over
>     that account's budget, or in a table that is full, is refused with a
>     retryable error (busy). A release never needs room. Pinned nodes are
>     never evicted to make room.

ADR 0004, C12, points 1 to 3 (**Working**):

> 1. `/afs` is a dynamic root. It lists configured and discovered cells
>    without contacting them.
> 2. The attributes of a mount point that has not been resolved are
>    synthesised.
> 3. A lookup of a name that is not a cell is answered from a negative
>    cache, so an indexer or a mistyped path does not cause a DNS query each
>    time. This cache is machine-wide and part of cell discovery (C33), not
>    a cache entry of any context: it holds only that a name is not a cell.
>    It is filled only from a conclusive negative DNS answer, kept no longer
>    than that answer's time to live, never filled from a timeout or an
>    error, and cleared on a network change (C33, point 6).

ADR 0004, C13, point 1 (**Firm**):

> 1. A handle is bound to its credential context (C40) and that context's
>    credential generation, the node, the open mode, the binding, the rights
>    at open, and the volume's incarnation (C25).

(Partly superseded by ADR 0012, decision 2, for a handle on the dynamic root
only.)

ADR 0004, C16, point 3 (**Firm**):

> 3. **Every delivery rechecks.** A grant is bound to the file, the
>    operation, the binding, the credential generation and the rights
>    generation. The last check is at **submission**: the binding checks the
>    reply's context, generation, grant and node state in the same step that
>    writes it to the kernel or to the SMB connection. A revocation already
>    effective at that binding (point 6) stops the reply. A reply already submitted counts as
>    delivered. Point 6 says how a binding in its own process makes this
>    check.

(Partly superseded by ADR 0012, as to what the last check compares: decision 2,
point 3, for a reply that used nothing of a cell, and decision 4, point 3, for
a right that stays undecided.)

ADR 0004, C18, points 1 to 3 (**Firm**):

> 1. Every private cache entry carries the id and credential generation of
>    the credential context (C40) that fetched it, and is read only under
>    them. Private entries are: data chunks, status, rights, directory
>    snapshots, lookups and negative lookups, the volume and location data
>    used to reach a file, fetches in flight, and dirty data. […]
>
> 2. Nothing private crosses contexts. Two accounts, two AFS identities of
>    one account, and (where the operating system can tell them apart, C41)
>    two sessions of one account are separate contexts.
> 3. The one exception is **deliberate delegation of an open handle**
>    (C13, point 4). Handle operations run in the opener's context,
>    including enumeration through a passed directory handle. Every
>    operation by path runs in the context the daemon established for that
>    request, never one inferred from the node.

(Partly superseded by ADR 0012, decisions 1 to 3 and 5. The list of names that
a handle on the dynamic root holds is the client's own, not a directory
snapshot of point 1. Under point 3 an operation by path runs in one context
for each cell it uses, and in none where it uses no cell; another node that a
handle operation names is proven under the credentials of the caller who asks;
and a passed handle on the dynamic root is its opener's, without a context.)

ADR 0004, C19, point 1 (**Firm**):

> 1. Bytes, status, lookups, routing and grants obtained without
>    authentication (Rx's null class) are never used to answer a request
>    made under a credential, and never enter the cache of a context that
>    has one.

(Partly superseded by ADR 0012, decision 5: the point is read for each cell of
a request, in the one direction that decision allows.)

ADR 0004, C20, point 1 (**Working**):

> 1. Data from an unauthenticated call lives only in that request's buffers:
>    no cache entry, no shared fetch, no reuse.

ADR 0004, C22, points 2 and 6 (**Firm**):

> 2. The decision that a mask and mode bits allow reading follows the ACL
>    specification (C6). Where it cannot be made reliably, the reader's own
>    data fetch decides.
>
> 6. A lookup hit (positive or negative), a listing, a resumed enumeration
>    and a step through a cached mount point each need the reader's own
>    current grant on every directory consulted.

(Partly superseded by ADR 0012. Decision 4 replaces the second sentence of
point 2: the fetch never decides the right to the object being opened.
Decision 2 replaces point 6 for the dynamic root: a listing of it and a lookup
in it show the client's own names, and no grant for them exists.)

ADR 0004, C39, point 4 (**Working**, as amended on 2026-12-24):

> 4. **No lock is held across an RPC wait, a disk write or a kernel
>    notification.** Lock order is server, volume, object, chunk, then the
>    one lock under which a reply is last compared and claimed (the
>    namespace specification, 5.6.2, point 6), then leaf locks, under which
>    no other lock is taken. Locks of one level are taken in ascending key
>    order.

ADR 0004, C40, point 3 (**Firm**):

> 3. The cell with its protocol identifier and configuration generation
>    (N27), the AFS identity and the effective identity list complete the
>    context's key. The security profile is not part of it: the profile
>    and suite a call actually ran at (N39) key the connection (C30,
>    point 3) and the cache entries it fetched (C27, point 1). The level
>    recorded there is the one used, never the configured one.

ADR 0004, C46, point 4 (**Working**):

> 4. **A failure never looks like success:** never an empty or short
>    listing, zero bytes or a made-up attribute.

ADR 0004, L32, points 1, 3 and 4 (**Working**; point 4 as amended on
2026-12-24):

> 1. An AFS mount point appears as a directory. The core crosses it.
>
> 3. Mount-point and link depth are bounded everywhere. The visited set
>    covers mount points and the links the core resolves itself; links the
>    kernel resolves rely on the operating system's own hop limit.
> 4. The root lists cells without contacting them. Lookup and get attributes
>    on a cell's entry in the root return synthesised attributes, and access
>    the client's own answer (ADR 0012, decision 3), without contacting the
>    cell (C12, point 2). Contact starts when the
>    cell's directory is opened or a name inside it is looked up.

ADR 0004, L34, point 4 (**Working**):

> 4. On every surface except the replica: `@sys` and `@cell` substitution in
>    the core, with an ordered, configurable system-name list. On the
>    replica, `@sys` and `@cell` apply only through the explicit
>    resolution of a link the replica ADR specifies (L27, points 6
>    and 11). Everywhere: the read-only path by default and the conventional
>    dotted path for read-write.

ADR 0004, N28, point 4 (**Firm**):

> 4. Every access answer an OS layer gives (L1) is backed, **per
>    right**, by a current server-derived grant. Mode bits are metadata
>    only.

(Partly superseded by ADR 0012, decision 3, for the dynamic root and the
entries in it.)

ADR 0012 uses two words in all its decisions, and this page uses them the same
way (section 4): a **caller** is who the operating system attests, and a
**request** is one request of the operating system or of an SMB client, or
one command at the control endpoint, with every call the layer makes for it.

ADR 0012, decision 1, points 1 to 5 (**Firm**):

> 1. A caller capability stands for one binding and one live caller, as the
>    operating system attests them.
> 2. By itself it reaches no cell. For each cell whose state a request uses, the
>    core selects the credential context that the caller uses there and its
>    current generation.
> 3. A request keeps the selection it began with. If what decides it changes in a
>    cell the request uses, the request ends as stale. C16, points 3 and 6 say up
>    to when a change still stops a reply.
> 4. Private state is opened only with the authority for the cell, context and
>    generation it is stored under. The authority for one cell reads nothing of
>    another.
> 5. An operation on a handle in a cell uses, for the object that is open, the
>    context and generation the handle recorded, and selects nothing for it. If it
>    names another node too (the target directory of a rename), that node is
>    judged as decision 5, point 4 says.

ADR 0012, decision 2 (**Firm**):

> 1. A handle on the client's own dynamic root is bound to its binding, the live
>    caller who opened it, the node, and the list of names it was opened on. It
>    has no context, generation, grant or incarnation, because nothing it shows
>    came from a cell.
> 2. It lists `/afs` and allows nothing else. It gives no authority in any cell.
>    Passed to another process, it stays the opener's, and ends when the opener
>    ends. It needs no login and contacts no cell.
> 3. A reply that used nothing of a cell is checked at submission like any other
>    (C16), except that it has no context, generation or grant to compare. A
>    reply that used anything of a cell has no exception.

ADR 0012, decision 3 (**Firm**):

> 1. For the dynamic root and for a cell's entry in it, the client itself
>    answers `access`: yes to read and to search, no to any question that holds
>    write.
> 2. The answer is not a grant. It opens nothing and says nothing about the cell
>    behind an entry.
> 3. For every other node, a mount point inside a cell included, N28, point 4
>    stands: each right is backed by a current grant from a server.

ADR 0012, decision 4 (**Firm**):

> 1. The reader's own fetch may decide an undecided right for a lookup, for the
>    reading of a mount point's or a link's target, and for a step of a path, also
>    of the path to an object being opened. It decides for that one request.
> 2. It never decides the right to the object being opened. While that right is
>    undecided, the open is refused.
> 3. A reply that rests on such a fetch is checked after any wait, and at
>    submission (C16), for everything it used, with the fetch in place of the
>    grant that could not be given.

ADR 0012, decision 5, points 1 to 5, and the part of point 6 that binds this
page (**Firm**):

> 1. Within a request, what was obtained without authentication never chooses,
>    authorises or fills anything in a cell where the caller has a credential.
>    It never enters the cache of a context that has one. Nor does it outlive the
>    request as a choice: a cell that became known only through it does not change
>    what a name such as `@sys` selects for an authenticated path later.
> 2. A path may lead from a cell where the caller has a credential into one where
>    they have none, and on through others where they have none.
> 3. It never leads back. Once a request has used a cell where the caller has no
>    credential, it enters no cell where they have one, by whatever step. Such a
>    cell is entered by its own name under `/afs`.
> 4. A node that a caller's operation names, or that a handle operation names
>    beside its own object, is judged by the path to it as it is now, under the
>    credentials the caller has now. The object of a live handle needs no such
>    proof, for an operation that acts with that handle's authority. A binding
>    operation (C7, point 4) has no caller and proves no path: it only releases or
>    flushes what the binding holds. So:
>    - a command on an ordinary descriptor keeps the authority of the handle
>      behind it (L35, point 3), and proves no path;
>    - the ACL commands on a metadata-only descriptor (L35, point 6) prove the
>      path under the authority of the caller who sends them, also where the
>      operating system shows the descriptor as a live handle opened for
>      attributes. The right to read or list the directory itself is still not
>      needed;
>    - the target directory of a rename through a handle is proven under the
>      current credentials of the caller who asks for the rename, also where
>      another caller opened the handle. A passed handle lends its own authority,
>      not its opener's credentials (C13, point 4). C7, point 3 already asks for
>      fresh authority there. Where the core is not told who asks, the rename is
>      refused. How it is told is for the layer contract.
> 5. A cell's own admission rules come first. A login that is expected and
>    missing is answered as N4, point 4 says, never with unauthenticated data.
> 6. **The limit of these rules is the request.** On Linux and macOS the operating
>    system follows a link by itself (L32, point 2) and sends a new request. The
>    core cannot see that a link's text chose it. […]

ADR 0012, "Not decided here", on opens without a login (**Firm**, as every
part of its decision):

> […] Until that is accepted, such an open is
> refused, as the namespace specification's gate has it. Looking up a name,
> reading attributes and following a path do not need it.

**The depth bound** is the owner's decision of 2026-11-20, recorded in
issue #80: crossing 32 mount points is allowed, crossing the 33rd is
refused, and a mount point repeated at any depth is refused. This
specification states where the count starts (5.6.1), so that the bound is
exact, and the compatibility cost (5.6.1, point 6).

Section 9 shows where each is kept and which test fails if it is broken.

## 2. Scope

1. **Covered:**
   - the mount-point target: the string a fileserver holds for a mount
     point, the grammar IronAFS accepts, its caps and every form it
     refuses (5.1 to 5.4);
   - crossing a mount point: the depth and cycle rule, what a node is and
     how a request proves the path to it, and what `.` and `..` resolve to
     (5.6.1, 5.6.2 and 5.6.4);
   - volume selection: which version (read/write, read-only, backup), in
     which cell, a crossing reaches, in the requesting context (5.6.2);
   - the dynamic root's names: a cell, its dotted read/write name, and
     `@cell` (5.6.3);
   - `@sys` and `@cell` substitution: where it applies, the order of the
     system-name list, the default list per target in M2a's scope, the
     administrator's override, and every bound (5.6.5).
2. **Not covered, and where it is covered:**
   - the VL lookups and their replies, the site filter and the location
     cache: [vl-fs-read.md](vl-fs-read.md) (#65). This specification says
     which lookup a crossing makes and which version it takes;
   - the directory object, and the lookup of a name in it:
     [directory-format.md](directory-format.md) (#56). This specification
     only chooses the name that is looked up;
   - the node table, node ids, pins and the reverse index:
     `ironafs-cache` (#91), under ADR 0004, C11. This specification states
     a node's key, what keeps a record, and what a crossing checks;
   - whether a reply identifies a volume's incarnation:
     [volume-incarnation.md](volume-incarnation.md) (#78, C25);
   - the cell name rule: [config-syntax.md](config-syntax.md), 5.7. The
     configuration keys for the system-name list and the home cell:
     [config-schema.md](config-schema.md), 5.2.6 and 5.2.1 (#93). This
     specification states the caps and the per-name rules that the list's
     key must enforce;
   - finding a cell's servers and the negative cache of non-cells: C33,
     C12, point 3, and [dns-client.md](dns-client.md) (#60);
   - how each operating system presents a mount point, a synthesised
     attribute and a lookup result, and its kernel caching: the contract
     ([vfs-contract.md](vfs-contract.md), #67) and the FUSE codec
     ([fuse-codec.md](fuse-codec.md), #92). 5.6.5, point 9 states the
     entry-cache requirement this specification places on them, and 5.8
     the rest;
   - symbolic links: a link appears as a link on Linux and macOS (L32,
     point 2), and the kernel follows it with its own hop limit. Links the
     core resolves itself exist only on SMB (L32, point 2), outside M2a;
     5.6.1, point 7 fixes their share of the visited set now, and the SMB
     specification states the rest;
   - making, listing and removing mount points (`afs` commands, L35,
     point 5): M3;
   - direct access to a volume by name or id without a mount point,
     which a reference client offers through a special directory in its
     dynamic root `[M4 "-dynroot": UNVERIFIED]` `[G1 "To access volumes
     directly by volume ID": UNVERIFIED]`: not provided `[OWN]`. It would
     be a second route into every volume of every cell, bypassing the
     depth and cycle rule's starting point; an administrator's use of it
     is served later by the `afs` command line;
   - cell aliases: not provided in M2a `[OWN]`; a later configuration
     specification may add them as dynamic-root names;
   - the replica's explicit link resolution (L27): the replica ADR.

## 3. The design in short

1. A mount point is an object in a directory that names a volume. The
   file service marks it, and holds a short target string: a type mark
   (`#` regular, `%` read/write), an optional cell name and `:`, and a
   volume name with an optional `.readonly` or `.backup` suffix
   `[M2 "OUTPUT": UNVERIFIED]` `[G1 "To display a mount point":
   UNVERIFIED]`. How the object is marked and the exact bytes stored are
   MISSING (Q1).
2. The target is decoded by a strict grammar with a byte cap. Anything
   the grammar does not name exactly is refused, and a refused mount
   point is never shown as a symbolic link, a file or an empty directory:
   it fails explicitly.
3. Crossing a mount point resolves its target for the caller: a VL lookup by
   the base name in the target's cell, in the caller's context for that
   cell, then a version chosen by the traversal rules: the suffix decides
   first; then a read/write mount point takes the read/write version; a
   regular target without a suffix takes the read-only version when the
   volume is replicated and the target names a cell or lies in a read-only
   or backup volume, and the read/write version otherwise `[G1 "The Rules of
   Mount Point Traversal": UNVERIFIED]` `[M1 "DESCRIPTION": UNVERIFIED]`.
4. A node is one step of a path: a directory, a name in it, and the
   object that name gave. The mount points crossed above a node, at most
   32, are read from the nodes themselves. Crossing a 33rd mount point,
   or a mount point already crossed on the path, is refused. Every
   caller operation that uses a node proves the path to it again, from
   `/afs`, using only what the caller itself is answered (5.6.2, point 9).
   A path may lead from a cell where the caller has a credential into
   cells where they have none, and never back (5.6.2, point 3).
5. `/afs` is IronAFS's own dynamic root. For each cell it lists the cell
   name, entering the cell's root volume on the read-only path, and the
   cell name with a leading `.`, entering it on the read/write path.
   These entries are not mount points and are not counted.
6. A path component that is exactly `@sys` is looked up as each name of
   the ordered system-name list in turn, first match wins; `@cell` is
   looked up as the home cell's name. Substitution happens once per
   component, never on a substituted name, never inside a mount-point
   target, and only in the core's own lookups.
7. Every kept state is bounded: the target by `ns.mount.target_max`, the
   chain by `ns.mount.depth_max`, the list by `ns.sysname.count_max` and
   `ns.sysname.len_max`, and every resolution result by the cache budgets
   it already falls under (C18, C27).

## 4. Terms

- **Mount point:** an object stored in a volume's directory that names a
  volume to enter in its place `[G3 "About Mounting Volumes":
  UNVERIFIED]`.
- **Target, target string:** the bytes a mount point holds, as fetched
  from the file service (5.1).
- **Type mark:** the first octet of the target: `#` for a **regular**
  mount point, `%` for a **read/write** mount point `[M2 "OUTPUT":
  UNVERIFIED]`.
- **Cellular target:** a target that names a cell before a `:` `[M2
  "OUTPUT": UNVERIFIED]`.
- **Base name:** the volume name with any version suffix removed.
  **Version suffix:** `.readonly` or `.backup` `[G3 "About Volume Names":
  UNVERIFIED]`.
- **Version:** one of read/write (RW), read-only (RO) or backup (BK) `[G3
  "Volume Information in the VLDB": UNVERIFIED]` `[ADR-008]`.
- **Replicated:** a volume whose VL entry names a read-only version, that
  is, whose read-only id is not 0 `[OWN]`, from G1's rule 2. Its sites
  play no part: whether a usable site exists decides only whether the
  read-only version can be reached (5.6.2, point 5).
- **Node:** one resolution: a parent node, a name in it, and the object
  that name gave (5.6.2, point 6). **Mount-point node, entry node:** the
  node a lookup of a mount point returns; the node of a dynamic-root name
  (5.6.3, point 5). A volume's root has no node.
- **Anchor:** for a node inside a cell, the mount-point or entry node
  through which the volume it stands in was entered.
- **Presentation:** the record that a binding was shown a volume's root
  through a node (5.6.2, point 6).
- **Crossing:** resolving one mount point and entering the volume it
  names, for one caller.
- **Cell root:** the root directory of a cell's root volume, entered
  from a dynamic-root entry (5.6.3). Not a crossing.
- **Chain:** for a node, the ordered list of the mount points crossed
  between its cell root and it, each by its **mount-point identity**: the
  cell, and the volume id, vnode and uniquifier of the mount-point object
  itself (not of its target). It is read from the node's anchors (5.6.1,
  point 4).
- **Depth:** the length of a chain. A node in a cell root has depth 0; a
  node in the root entered by crossing a mount point at depth d has depth
  d + 1.
- **Containing version:** the version of the volume that holds the mount
  point being crossed, as this context resolved it: the version chosen by
  this context's own binding into that volume (5.6.2, point 9), never a
  value stored on a node.
- **System-name list:** the ordered list of names that `@sys` stands for
  (5.6.5). **Home cell:** the cell `@cell` stands for
  ([config-schema.md](config-schema.md), 5.2.1).
- **Requesting context:** the credential context and generation that the
  request's attested caller has for one cell (C18; C40, point 3). It is
  always the context for the cell the data, the binding or the call belongs
  to. One caller can have a different AFS identity in each cell.
- **Attested caller:** who the operating system says made a request: on
  Linux and macOS a uid, on SMB one authenticated session, and on the
  Windows control endpoint the peer's logon (C45, point 1; ADR 0012, "Two
  words"). A layer's capability names a caller on one binding; a command
  at the control endpoint takes its caller from the peer the operating
  system reports. **Step authority:** the caller's context and
  generation for one cell, as the core derives it for one request (5.6.2,
  point 3).
- **Request:** one request of the operating system or of an SMB client, or
  one command at the control endpoint, from its first step to its answer,
  with every call a layer makes to resolve or to prove what it names (ADR
  0012, "Two words"). On the FUSE binding one request is one contract
  request. A command that manages credentials (a login, a logout, a
  renewal) uses none of the authority it changes, so its own change does
  not end it; the rules of 5.6 hold for it only where it names a path.
- **Credential:** a caller has a credential in a cell while its context for
  that cell holds a token (N4). ADR 0012 also calls it a login. A request
  **has used** a cell once it has used any state of it (5.6.2, point 3).
- **Edge:** a parent node, a name in it, and the child node that name gave.

## 5. Specification

### 5.1 Layout

1. **How a mount point is marked.** A reference client tells a mount point
   from a directory or a symbolic link before it reads the target `[G3
   "About Mounting Volumes": UNVERIFIED]`, which describes a mount point
   as structured like a symbolic link and read for the volume's name. What
   marks it in the status record (a file type value of its own, the
   symbolic-link type with a distinguishing mode, or something else) is
   MISSING (Q1). [vl-fs-read.md](vl-fs-read.md), 5.1.3, point 2, has
   `file_type` as a closed enumeration of three kinds; if the captures
   show a fourth kind or a mode rule, that table, its 5.4, point 9 (which
   compares only the file type of a reply), and this point are amended
   together, at class S, before any code. Until then a status record of a
   mount point is either refused (`UnknownFileType`, its 5.4, point 3) or
   read as one of the three kinds, and the client cannot tell which
   objects are mount points.
2. **How the target is fetched.** As the data of the mount-point object,
   by the same data fetch as a symbolic link's target
   ([vl-fs-read.md](vl-fs-read.md), 5.1.4, point 6), read whole in one
   fetch `[OWN]`, under the caps of 5.2. If the reply's length differs
   from the planned one, the rule for a link applies (its 5.4, point 9):
   one more fetch, then the read fails. That the file service returns the
   target this way is UNVERIFIED (Q1).
3. **The target string** is, in order `[M2 "OUTPUT": UNVERIFIED]`
   `[G1 "To display a mount point": UNVERIFIED]`:

   | Part | Octets | Present |
   |---|---|---|
   | type mark | one octet: `#` (0x23) or `%` (0x25) | always |
   | cell name | the cell's name, then `:` (0x3A) | only in a cellular target |
   | volume name | a base name, then optionally `.readonly` or `.backup` | always |
   | terminator | MISSING (Q1) | MISSING (Q1) |

   These are the forms a reference command prints for a mount point; that
   the stored bytes are the same octets, with no other octet before,
   between or after them, is UNVERIFIED, and whether the stored form ends
   with an octet the command does not print is MISSING (Q1). The grammar
   of 5.4, points 4 to 8 is written for the printed form; the capture that
   settles Q1 amends it by naming the terminator, if any, exactly.
4. **A volume named by number.** The reference command that makes a
   mount point accepts a volume id number in place of a name `[M1 "-vol":
   UNVERIFIED]`. Whether the stored target then holds the number, and how
   a client tells a number from a name made only of digits, is MISSING
   (Q1). Until it is settled, a target whose base name is all decimal
   digits is refused (5.4, point 7).
5. **A shortened cell name.** The same command accepts a shortened cell
   name that the local client can disambiguate `[M1 "-cell":
   UNVERIFIED]`. Whether the stored target holds the full name or the
   shortened one is MISSING (Q1). IronAFS never expands a shortened name: a
   cell part is always taken as a full name (5.6.2, point 7) `[OWN]`.
6. **A volume's root directory.** This specification owns the rule that
   gives the file id of a volume's root directory
   ([directory-format.md](directory-format.md), 5.4 and its section 13,
   Q6). The volume id comes from the crossing (5.6.2, point 4). The vnode
   and the uniquifier are MISSING (Q2): no document registered here states
   them, and no tracked observation gives them. Two rules hold whatever
   the values are `[OWN]`:
   - no byte a peer controls establishes the root: not a `.` or `..`
     entry, and not the parent fields of a status record
     ([vl-fs-read.md](vl-fs-read.md), 5.4, point 7). A server could
     otherwise name any directory the root;
   - until Q2 is settled the root is unknown. So no crossing completes
     and no cell root is entered, and the directory
     decoder's `is_volume_root` is false
     ([directory-format.md](directory-format.md), 5.4).

### 5.2 Caps

Each value is IronAFS's own `[OWN]`, with its reason. "Declared bound" is
MISSING for the target: no admissible document states one.

| Cap name | Applies to | Declared bound | Cap | Why |
|---|---|---|---|---|
| `ns.mount.target_max` | the target string, in bytes; checked on the status record the fetch is planned from, and again on the fetch reply's own status record ([vl-fs-read.md](vl-fs-read.md), 5.4, point 9) | MISSING | 512 bytes | the longest target the grammar accepts is 1 + 253 + 1 + 64 + 9 = 328 bytes (a type mark, a cell name of `dns.name_max` less its root and length octets, `:`, a base name of `vl.name_max`, `.readonly`), plus a terminator of at most a few octets once Q1 names it; 512 holds that with room, and is far below `fs.symlink.target_max` |
| `ns.mount.depth_max` | the depth of a node (section 4) | — | 32 | the owner's decision of 2026-11-20 (issue #80): crossing 32 is allowed, crossing 33 is refused |
| `ns.path.depth_max` | the components of a node's path below `/afs` (5.6.1, point 8) | — | 255 | bounds the walk of 5.6.2, point 9 and the loop test of 5.6.4, point 2; a path of 4,095 bytes holds far more components only if nearly all are one octet long |
| `ns.link.hops_max` | links the core itself resolves in one attempt of a request (SMB only, L32, point 2) | — | 32 | one number for both kinds of hop in the visited set (5.6.1, point 7); the SMB specification may lower it, never raise it |
| `ns.sysname.count_max` | names in the system-name list | — | 16 | each name is one in-memory lookup in one decoded directory (5.6.5, point 4); 16 bounds the work of one `@sys` lookup and holds every list a site plausibly configures |
| `ns.sysname.len_max` | one name in the list, in bytes | — | 64 | the names the registry records are under 20 octets `[Y1: UNVERIFIED]`; 64 leaves room for site names and bounds the list at 16 × 64 = 1 024 bytes |
| `ns.cell_discovery.per_crossing_max` | cell discoveries one crossing may start | — | 1 | a target names one cell; a crossing never fans out (5.6.2, point 7) |
| `ns.cell_discovery.per_request_max` | cell discoveries one request may start, those of dynamic-root names included | — | `ns.mount.depth_max` + 1 = 33 | one for the cell root and one for each allowed crossing (5.6.2, point 11) |

1. **Nothing is sized from input** `[OWN]`. The target's buffer has
   `ns.mount.target_max` bytes, whatever length a status record gives, so
   the second fetch of 5.1, point 2 fits it as the first did; each fetch
   asks for the length its own record gave, after that length has passed
   the cap. The list is fixed-capacity, and a chain is read from at most
   `ns.mount.depth_max` records.
2. **`ns.sysname.count_max` bounds the configured list and nothing
   else.** No configuration key lowers or raises it `[OWN]`. A site that
   wants less work per lookup configures a shorter list
   ([config-schema.md](config-schema.md), 5.2.6, point 2).
3. **Counts this specification adds, and who bounds them** `[OWN]`. Each
   is bounded in bytes and reserved before it is allocated (C27, point
   4); one that cannot be reserved fails with `busy` before anything is
   published, and no release needs room:
   - node records, presentations, the layer's references and pins, and a
     worker's holds, per account and in all: the node table (5.8, row
     N1). Pins and a worker's holds are bounded there by their number,
     since each takes at most a small fixed size: a request on a node that
     is there must not fail because a layer has filled its account's
     bytes;
   - caller records, and the entries a request lists for its reply, per
     account and in all: the contract (5.8, rows V1 and V3);
   - cell names the table holds, listed or not (5.6.3, point 5), for the
     whole machine: the node table, which holds the dynamic root's list
     (5.8, row N1). A discovered name that the table has no room for
     fails its lookup or its crossing with `busy`.

   Selection revisions, cell indexes and the membership revision of the
   dynamic root's list are counters, not storage; section 6, row A7 has
   their end.

   The numbers are those specifications'. Section 6 says what each does
   at its end.

### 5.3 Versions

Not applicable: the target is a peer's format IronAFS does not control
([README](README.md), "Formats IronAFS does not control"). This
specification defines no stored format: node records live in the node
table, which does not survive a daemon restart (C11, point 2).

### 5.4 Decoding

The target is decoded by one pure function in `ironafs-proto`, since it
is fileserver data (C4, point 1's row for that crate). Its inputs are
the target's octets and nothing else; its output is a **decoded target**
(type mark, optional cell part as octets, base name, version suffix) or
one refusal. The checks run in this order; the first failure ends the
decode and nothing from the target is used `[OWN]`. Point 1 is checked
by the caller before the decoder runs, on the status record; points 2
to 8 are the decoder's; point 9 is the caller's again.

1. **The marker.** Only an object the status record marks as a mount point
   (5.1, point 1; MISSING, Q1) is decoded as a target. The whole
   classification, not the file type alone, is made on the planning
   record, on the reply's own record, and again on the second fetch of
   5.1, point 2. A reply that no longer marks a mount point is
   `FetchObjectMismatch`, and its bytes are not decoded `[OWN]`. A
   symbolic link whose text happens to look like a target is a symbolic
   link, and is never crossed `[OWN]`: the classification is the server's,
   never inferred from content, so a user who may create links cannot
   create mount points that way.
2. **Length.** 1 to `ns.mount.target_max` bytes, on the planning record
   and on the reply (5.2). Otherwise `MountTargetInvalid` (too long), with
   no fetch sent when the planning record already shows it. A target of
   0 bytes is `MountTargetInvalid` (empty).
3. **The terminator.** MISSING (Q1). Once Q1 settles it, this point
   names the exact terminator octet sequence, and removes it from the
   end of the target before any other check reads an octet. A target
   that does not end with it is `MountTargetInvalid` (terminator); a
   target that holds nothing but the terminator is `MountTargetInvalid`
   (empty). If Q1 shows that no terminator is stored, this point checks
   nothing. Until Q1 is settled no target is accepted, and this decoder
   does not merge (README, "Labelling claims", point 4).
4. **No zero octet and no control octet in what remains.** An octet below
   0x21, or 0x7F, or 0x80 and above, anywhere after point 3, is
   `MountTargetInvalid` (control or non-ASCII octet) `[OWN]`: no form in
   5.1, point 3 holds one, and a target is never text to display
   unescaped (section 8).
5. **Type mark.** The first octet is `#` (regular) or `%` (read/write).
   Any other octet is `MountTargetInvalid` (unknown type) `[M2 "OUTPUT":
   UNVERIFIED]`.
6. **Cell part and volume part.** The rest is split at `:`:
   - no `:`: the whole rest is the volume part, and the target is not
     cellular;
   - exactly one `:`: the octets before it are the cell part, the octets
     after it the volume part; an empty cell part or an empty volume part
     is `MountTargetInvalid`;
   - more than one `:`: `MountTargetInvalid` `[OWN]`, since the printed
     form has at most one (5.1, point 3) and a volume name never holds
     `:` (point 7).
7. **Volume part.** `[OWN]`, with each reason:
   - if it ends with `.readonly` or `.backup`, that suffix is removed
     once and recorded; the rest is the base name;
   - the base name is 1 to `vl.name_max` bytes
     ([vl-fs-read.md](vl-fs-read.md), 5.2), else `MountTargetInvalid`.
     A read/write volume's name is documented as at most 22 characters
     `[G3 "About Volume Names": UNVERIFIED]`; IronAFS's own cap is the
     larger one already used for VL lookups, so a cell whose server
     accepts longer names is not refused here;
   - the base name holds only octets 0x21 to 0x7E other than `/`, `:`,
     `#`, `%` and `@`, else `MountTargetInvalid`. `/` would be a path, `:`
     a second separator, `#` and `%` a second type mark, and `@` the
     start of a substitution name that is never expanded here (5.6.5,
     point 6). Which octets servers accept in volume names is Q8;
   - a base name that itself ends with `.readonly` or `.backup` (a target
     such as `#v.readonly.readonly`) is `MountTargetInvalid`: the
     suffixes are added by the server to a base name that never carries
     one `[G3 "About Volume Names": UNVERIFIED]`. The cost, if a
     supported server does accept such a base name: a target `#v.readonly`
     always means the read-only version of `v`, so a volume whose own
     base name is `v.readonly` cannot be reached through a mount point.
     Q8 checks whether a server accepts such a name;
   - a base name made only of decimal digits is `MountTargetInvalid`
     (numeric) until Q1 settles 5.1, point 4.
8. **Cell part, syntax.** It is 1 to 253 bytes and holds only octets
   0x21 to 0x7E other than `/`, `#`, `%` and `@` (and `:`, by point 6),
   else `MountTargetInvalid` (cell name) `[OWN]`, for the reasons of
   point 7. The decoder returns it as octets: it does not lower-case,
   trim or expand it.
9. **Cell part, name rule** (the caller, after the decoder). The caller
   passes the cell part to the one constructor of a cell name in
   `ironafs-config` ([config-syntax.md](config-syntax.md), 5.7); whatever
   that constructor refuses is `MountTargetInvalid` (cell name) `[OWN]`:
   one rule for every cell name the daemon takes in, applied where the
   cell table is, so the pure decoder does not depend on the configuration
   crate. The constructor lower-cases the name and removes one final dot.
   Point 8 lets through every input the constructor accepts, with one
   exception: a 253-byte name followed by a final dot is 254 bytes, and
   is refused.
10. **The result** is the decoded target. What may keep it, and for how
    long, is 5.6.2, point 9.

### 5.5 Encoding

Not applicable in M2a: the client does not create mount points. Making a
mount point is an `afs` command in M3 (L35, point 5); its specification
states the encoder, which produces only targets this decoder accepts.
Tests build targets with a test-only builder written from 5.1 and 5.4.

### 5.6 States and ordering

**What is in force, and what is still refused** `[OWN]`. Earlier versions of
this section departed from ADR 0004 as it then stood, and kept every crossing
and every entry into a cell behind a gate until the owner had decided.
[ADR 0012](../adr/0012-authority-on-a-path-under-afs.md) and the amendments of
ADR 0004 made with it are those decisions (5.8). The rules below hold without
that gate. Three things are still held back:

- **No open without a login.** ADR 0012 did not decide what a handle is bound
  to when its caller has no credential (its "Not decided here"; Q15). Until
  the ADR on such opens is accepted, an `open`, `open_directory` or
  `create` whose
  object lies in a cell where the caller has no credential is refused, as
  5.6.4, point 3 says, and with it every read and every listing there. A
  lookup, `get_attributes`, `access`, `rights`, `read_link` and every step of
  a path are not opens, and are served.
- **No answer with attributes the contract cannot give.** The values of the
  synthesised attributes are not fixed (Q11; 5.8, row V10). No code for an
  answer that carries them merges until they are
  ([README](README.md), "Labelling claims", point 4, applied to a missing
  value as to a missing fact).
- **No cause shown to a user without a context.** A request that fails and has
  no credential context for the cell concerned, or concerns no cell, gets its
  error. Its cause is recorded for the administrator's projection only
  (section 7, point 4; Q22).

The facts that 5.1 marks MISSING stand in front of every crossing on a real
cell as before (Q1, Q2). Nothing here lifts them.

#### 5.6.1 Crossing, depth and cycles

1. **What a crossing checks first** `[ADR 0004 C11.8: Working]`. Before
   any target is fetched or any VL lookup is sent to enter mount point m,
   whose node has a chain c of length d above it (point 4):
   - first, if d = `ns.mount.depth_max` (32), the crossing is refused
     with `MountDepthExceeded`;
   - then, if m's mount-point identity equals any identity in c, the
     crossing is refused with `MountCycle`.

   Otherwise the crossing goes on, and a node found in the root it enters
   has the chain c followed by m, of length d + 1. The tests apply to every
   mount point an operation must enter, those on the path to its node
   included (5.6.2, point 9). For the mount points that the node records
   already show, they all run before the request sends anything; for one the
   request learns of only on its way (from a link's text the core resolves,
   point 7), they run when it is learnt, before its target is fetched and
   before its cell is used `[OWN]`. Looking a mount point up, and reading
   its own attributes, does not enter that mount point (5.6.4, point 3); the
   operation still enters the mount points above it.
2. **Where the count starts** `[OWN]`, from C11, point 1, and C12,
   point 1. A cell root has depth 0 and an empty chain: entering it from
   the dynamic root (5.6.3) is not a crossing, because the dynamic root's
   entries are IronAFS's own and no fileserver stored them. So, counting
   from the cell root:
   - the root reached through 32 nested mount points has depth 32, and
     is entered;
   - a 33rd mount point found anywhere in that volume is refused, before
     its target is read.

   The dynamic root has no depth and no chain; it is not a volume.
3. **Identity, not target** `[OWN]`, from C11, point 8 ("repeats a mount
   point"). The repeat test compares mount-point identities (section 4),
   never node ids and never target strings or the volumes they resolve
   to:
   - one mount point reached by two paths has two node ids (C11, point
     1) but one identity, so the repeat is caught whatever path led to
     it;
   - the same mount point in a volume's read/write and read-only versions
     has two identities (the volume ids differ, C11, point 5), so a path
     that alternates versions is still bounded by point 1's depth test;
   - two different mount points that name the same volume are not a
     repeat; a cycle through them repeats one of them at the latest one
     loop later, and the depth test bounds it in any case.
4. **The chain is read from the nodes** `[OWN]`. Every node inside a cell
   stores its **anchor** (5.6.2, point 6): the node through which the
   volume it stands in was entered. The chain of a node is the
   mount-point identities of its anchor, of that node's anchor, and so on
   up to the entry node, which adds none. The anchors are met innermost
   first, so they give the chain in the reverse of its order along the
   path. Point 1's tests follow the anchors, at most
   `ns.mount.depth_max` records, and send nothing. A
   record never changes, so a chain never does. In a mount-point identity
   the cell is the cell table's index for that cell, which is never reused
   for another cell within one daemon instance, so a reload of the
   configuration cannot make two cells compare equal.
5. **Refused means refused** `[ADR 0004 C11.8: Working]`. A refused
   crossing returns its error to the request that caused it. It caches
   no negative lookup, marks nothing about the mount point or the volume,
   and the same lookup is checked again, from the same rule, next time
   `[OWN]`. Lookup and get-attributes on the mount point itself, without
   crossing, still answer under C12, point 2 (5.6.4, point 3).
6. **The compatibility cost** `[OWN]`, stated as the owner's decision
   asks:
   - a cell whose tree nests more than 32 mount points below a cell root
     has paths that a reference client may follow and IronAFS refuses:
     those paths fail with the loop error (section 7). Whether a reference
     client has its own bound, and where it counts from, is Q7; the
     answer changes only this statement, not the rule;
   - a volume mounted twice along one path, which the reference
     documentation already advises against `[G3 "About Mounting Volumes":
     UNVERIFIED]` `[M1 "DESCRIPTION": UNVERIFIED]`, works so long as no
     single mount point repeats; a mount point that leads back into its
     own volume works for one crossing and is refused at the second.
7. **The visited set** `[ADR 0004 L32.3: Working]`. On a surface where the
   core resolves links itself (SMB, L32, point 2), each attempt of a
   request (5.6.2, point 6) keeps one visited set for its whole resolution,
   every link it expands included: the identity of every mount point the
   attempt crossed, and the cell index and file id of every link the core
   resolved in it, since a file id names no cell and two cells can hold
   links with equal file ids. A new attempt starts with an empty set, since
   it walks the same path again; the count of discoveries and the deadline
   stay the request's (5.6.2, point 11). The request is refused with the
   loop error when it would cross a mount point already in the set, resolve
   a link already in the set, cross more than `ns.mount.depth_max` mount
   points in all, or take more than `ns.link.hops_max` link hops in all. A
   link whose text climbs with `..` to a lower root does not empty the set,
   so links cannot re-cross mount points to multiply work. Point 1's test
   on the node's own chain applies to each crossing as well, and a link
   that leads into another cell meets the admission of 5.6.2, point 3
   there. On Linux and macOS the kernel follows links, with its own hop
   limit (L32, point 3), and this point does not apply.
8. **Ancestors stay in the node table** `[OWN]`, from C11, points 3 and 4.
   Every record names its parent node and its anchor (5.6.2, point 6). A
   record is not removed from the node table while another record names it
   as its parent or anchor, or while a layer's reference or pin, an open
   handle or a request at work holds it. Only a node's identity record
   stays this way; its status and data may still be evicted (C11, point
   4). So `..` and the chain are always answered from the table, never
   from a server's `..` entry.

   **Records cannot keep each other.** A record names only records made
   before it, and never changes. So the records form a tree below the
   dynamic root, whatever any context was told: once the last hold on a
   leaf is gone the leaf can be removed, then its parent. The table may
   remove such records when it likes. Before it refuses a reservation for
   want of room in the table it removes every one of them. Before it
   refuses one for want of room in an account's budget it removes every
   one charged to that account that can go, with the unheld records of
   others below it that keep it. No other record of another account is
   removed for that account's budget (C27, point 4). Two contexts
   that were shown the same two directories in opposite orders made four
   records (5.6.2, point 6), not a ring.

   **Bounds.** For one live node whose path below `/afs` has n components
   (the live node's own included), the records kept this way are the
   dynamic root and one node per component: n + 1. A record whose path
   would have more than `ns.path.depth_max` components is not made: the
   lookup that found it fails with `PathDepthExceeded`.

   **The charge** `[ADR 0004 C11.10: Working]`. Each record is charged
   once, to the local account whose operation first made it (C27, point 4),
   until the record is removed; whatever keeps it from being removed keeps
   the charge. A release, a `forget` and an `unpin` never need room. The
   dynamic root is the binding's own and is charged to the pool. A
   record that would pass its account's budget, or the table's size, is
   refused with `busy`, and nothing is changed.

#### 5.6.2 Volume selection

The rules are the reference documentation's three traversal rules and its
three kinds of mount point `[G1 "The Rules of Mount Point Traversal",
"The Three Types of Mount Points": UNVERIFIED]` `[M1 "DESCRIPTION":
UNVERIFIED]`, written as one table. Each row's fact is UNVERIFIED until
the lab shows a reference client following it (Q3); the rule IronAFS
follows is the table, `[OWN]` where a row says so.

1. **Inputs:** the decoded target (type mark, cell part or none, base
   name, suffix or none); the containing version; and, from the target
   volume's VL entry, whether it is replicated (section 4).
2. **The version chosen**, first matching row:

   | Row | Suffix | Type mark | Cellular | Containing version | Version chosen | Source |
   |---|---|---|---|---|---|---|
   | S1 | `.readonly` | any | any | any | RO | G1 rule 1; M1 |
   | S2 | `.backup` | any | any | any | BK | G1 rule 1; M1 |
   | S3 | none | `%` | any | any | RW | G1, read/write mount points; M1 |
   | S4 | none | `#` | yes | any | RO if replicated, else RW | G1, cellular mount points; M1 |
   | S5 | none | `#` | no | RO | RO if replicated, else RW | G1 rule 2 |
   | S6 | none | `#` | no | RW | RW | G1 rule 3 |
   | S7 | none | `#` | no | BK | RO if replicated, else RW | `[OWN]`: no registered source states the default for a mount point inside a backup volume (Q3) |

   Row S4 applies to every target that names a cell, the cell holding the
   mount point included `[OWN]`: the documents describe the cellular rule
   by the target's form, and a reference client counts a mount point
   naming its own cell as cellular for at least one other purpose `[M4
   "-fakestat": UNVERIFIED]`; Q3 checks it for selection. Row S7 is
   IronAFS's choice: a backup volume is a read-only clone, so it stays on
   the read-only path; a reference client's option that prefers backup
   volumes below a backup volume `[M4 "-backuptree": UNVERIFIED]` is not
   offered.
3. **The cell, and whose context.** The target's cell is its cell part if
   it has one, else the source cell: the cell of the volume that holds the
   mount point `[M1 "-cell": UNVERIFIED]`. The attested caller is the same
   on both sides of a crossing; the context is selected for each cell
   `[ADR 0004 C40.3: Firm]` `[ADR 0004 C18.2: Firm]`:
   - the directory that holds the mount point, and the target, are read in
     the caller's context for the source cell;
   - the VL lookup and every file-service call behind the mount point use
     the caller's context for the target's cell;
   - a step on the path above them (point 9) uses the context for its own
     cell.

   **The capability names the caller; the core chooses the context**
   `[ADR 0012 D1.1, D1.2: Firm]`. A layer's caller capability belongs to
   one binding and to one attested caller who is still live. By itself it
   reaches no cell.
   For each cell whose state a request uses, the core derives a **step
   authority**: the caller's context for that cell and its generation,
   after that cell's admission rules (its refusal, its floor, its token
   rules) and before the first use. "State" is a call to the cell and
   every private entry of it: a status, data, a snapshot, a lookup result,
   a target, a VL entry, a binding, a grant, a fence record.

   **Private state is reached with one of three authorities** `[ADR 0004
   C18.1: Firm]` `[ADR 0012 D1.4: Firm]`, and `[OWN]` for the form. A store
   of private state takes an authority, never a context id, and refuses
   unless the authority's cell, context and generation are those of the
   entry's key:
   - a step authority, for a caller operation;
   - a handle's recorded cell, context and generation, for a handle
     operation on the object that is open, also when another process
     presents the handle (ADR 0012, decision 1, point 5). It selects
     nothing;
   - maintenance, for the transitions other specifications name: the
     callback service's breaks, an incarnation change's raise of other
     contexts' counters, eviction, release, the clean-up of a request that
     lost its claim. It raises, marks or removes the entries it names and
     serves no contents.

   So no entry of a cell, warm or cold, is read on the strength of another
   cell's context: there is no call that names it so.

   **A request keeps the selection it began with** `[ADR 0012 D1.3: Firm]`,
   and `[OWN]` for the form. A caller's record holds one selection
   revision. It takes a new value, from one counter of the core that only
   rises, on every change of which context, which generation or which
   admission the caller has in any cell: a first token, a removed one, a
   marker, a new generation. A reload of the configuration or of the
   policy that changes what is refused or admitted, for any cell or for
   the whole machine, gives every caller a new value. So no caller ever
   has a value twice, also when it ends and comes back. A request records
   its caller's value when it begins, before it is queued. Once the
   request uses a cell, the core compares the two before every use of
   private state and every call, the first included, after every wait,
   and when the reply is submitted (point 6). A difference ends the
   request with `stale`. No retry and no queued request chooses a context
   again. A retired context's step authority is void at once (C18, point
   7). Where a layer makes several calls for one request, the value
   recorded for the first holds for all of them
   ([vfs-contract.md](vfs-contract.md), 5.3, point 9). A command at the
   control endpoint that names a path is checked the same way, against
   the record the core keeps for its peer (its 5.3, point 2).

   **This ends more than the decision asks** `[OWN]`. ADR 0012 ends a
   request when the selection changes in a cell the request uses. One
   value for a caller also ends a request that uses another cell. The
   narrower rule needs a record for each caller and cell, with a bound
   and a rule for what a dropped record means, and a login or a reload
   is rare. A request that uses no cell is never ended this way. Section
   11 says what reopens the choice.

   **Other operations.** A handle operation checks, for the object that is
   open, the handle's state, its recorded context and generation, the cell's
   admission now, the incarnation and the rights (C13, point 2) `[ADR 0012
   D1.5: Firm]`. A change of the opener's selection in another cell does not
   touch it, and nor does any change of the selection of another caller who
   presents the handle. Another node that it names is proven as point 9
   says. A handle operation that carries the caller who asks, a rename
   through a handle, is also a request of that caller, from the proof of
   the other node to the submission: that caller's record must be live and
   its selection revision unchanged, beside the handle's own checks. No
   path is proven for a binding operation. What the client answers
   by itself (5.6.3, points 3 and 4) needs no cell's authority; an entry
   node's edge is proven all the same (point 9). On a refused cell, local
   clean-up still completes (point 7).

   **A binding whose reads name no caller** (L9; the macOS layer, outside
   M2a) binds each item it hands to the operating system as ADR 0012,
   decision 1, point 7 says: for each cell whose state the item has served,
   to the generation of the owner's context for that cell. That decision
   names this page's nodes: a mount point that was entered and leads into
   another cell has two such cells, a cell's entry has none until it has
   served what lies behind it, and the dynamic root never has one. This
   page adds nothing to it; the macOS layer's specification carries the
   rule.

   **Admission, in one order** `[OWN]`. Wherever a request would use a
   cell's state, at an entry by its name and at a crossing alike, three
   things are decided in this order, and the first that applies is the
   answer:
   1. the cell is refused: `CellRefused`, with the refusal's own reason
      ([config-schema.md](config-schema.md), section 7, has every request
      to a refused cell fail with that reason);
   2. the cell's marker is set and the caller holds no token for it:
      `TokenRequired`;
   3. the caller has a credential in this cell, and the request has
      already used a cell where the caller has none: `ProtectionMixed`
      `[ADR 0012 D5.3: Firm]`. It holds for every step by which the client
      itself would bring the request into this cell: a crossing, a link
      whose text the core resolves (5.6.1, point 7), `..`, and a name
      looked up on the dynamic root, also in a later call of the layer for
      the same request. A request that starts at a cell's own name under
      `/afs` has used no other cell.

   All three are decided before any use of the cell: no VL lookup, no
   entry of its cache, no open. Other points name these errors and take
   their order from here. The order keeps ADR 0012, decision 5, point 5: a
   cell's own admission comes first, and a login that is expected and
   missing is answered with `TokenRequired`, never with unauthenticated
   data.

   **The other direction is served** `[ADR 0012 D5.2: Firm]`. A request may
   go on from a cell where the caller has a credential into one where they
   have none, and on through others where they have none. What it obtains
   there is not authenticated, and nothing of it enters the cache of a
   context that has a credential (point 9) or chooses anything in a cell
   where the caller has one: rule 3 stops the request first `[ADR 0012
   D5.1: Firm]`.

   **The limit is the request** `[ADR 0012 D5.6: Firm]`. On Linux and macOS
   the kernel follows a link by itself and sends a new request, and the core
   cannot see that a link's text chose it. Rule 3 does not stop that request.
   Section 8 states the residual.
4. **The lookup.** One `vl.get_entry_by_name` for the base name, in that
   cell, in the requesting context for it ([vl-fs-read.md](vl-fs-read.md),
   5.1.4, point 1), with that specification's checks: the entry names the
   base name asked (its 5.4, point 12), and its sites are filtered (its
   5.4, point 11). The chosen version's id is taken from the entry; an id
   of 0 means the version does not exist (its 5.1.3, point 5). Until that
   specification's Q8 names the version and release flags of a site, no
   site qualifies, so a crossing on a real cell would fail with `offline`:
   the safe state.

   **The entry must be consistent** `[OWN]`, from C11, point 5: its
   read/write, read-only and backup ids that
   are not 0 all differ, and no site is recorded as serving a version whose
   id is 0. Otherwise the crossing fails with `VlEntryInconsistent`. This is
   checked before the entry enters the location cache, before its values are
   compared with an incarnation record
   ([volume-incarnation.md](volume-incarnation.md), 5.4), and before a
   version or a site is chosen: a refused entry replaces and changes nothing.
   [vl-fs-read.md](vl-fs-read.md), 5.4, point 11 and 5.6, point 3, give
   that order (5.8, row L1). The second test needs the site's version
   flags, so it waits for that specification's Q8.

   **On every row**, S1 to S7, and for both dynamic-root names (5.6.3), a
   chosen version whose id is 0 fails the crossing with `VersionAbsent`,
   before any site is chosen and before any node is made: no volume id 0
   ever reaches a node key or a file-service request `[OWN]`.
5. **No silent change of version** `[OWN]`. Once a row has chosen RO, RW
   or BK, the crossing reaches that version or fails with that version's
   error. "Replicated" depends only on the entry's read-only id (section
   4), never on its sites, so a volume whose read-only sites are all
   unusable is still replicated: if the site filter leaves no usable
   read-only site, the crossing fails with `offline`
   ([vl-fs-read.md](vl-fs-read.md), 5.4, point 11); if the sites that
   remain fail when called, it fails with the error vl-fs-read.md, 5.9,
   gives the last call (`offline`, `busy` or another). In neither case is
   it read from its read/write version instead. That would serve other
   data under the same path, and the reference documentation states the
   read/write fallback only for a volume that is not replicated `[G1 rule
   2: UNVERIFIED]`. So a consistent VL entry that names a read-only
   version never turns a read-only path into one that serves the
   read/write volume. A
   forged entry that is consistent, for example one that names no
   read-only version, still can, for the one unauthenticated request that
   received it (section 8).
6. **Nodes** `[ADR 0004 C11.1: Working]` `[ADR 0004 C11.3: Working]`
   `[ADR 0004 C11.9: Working]`, and `[OWN]` for what those points leave
   open. The key holds the place the object was found, so that a request by
   node says which name it came through, and a directory has one parent
   whatever any server or any context says.
   - **A node is one resolution.** Its key is: the parent node; the name,
     exactly as the layer asked for it (so `@sys` and `@cell` are names of
     their own, 5.6.5, point 9); the object's key (cell, volume id, vnode,
     uniquifier); the kind (directory, mount point, file, symbolic link,
     special); whether it was found in the root directory of a volume
     entered through its parent ("crossed"); and, if crossed, that root's
     full key. Its record also stores its anchor: the parent if the node
     is crossed, else the parent's anchor. An entry node's key is 5.6.3,
     point 5's. The dynamic root exists with the binding.
   - **A record is shared, never changes, and decides nothing.** Every
     context that is given the same answer for a name gets the same node;
     a context that is given another object, another kind or another root
     gets another node. A record holds no status, no version, no binding,
     no right and no context. Its fields say what a context must find for
     itself before it uses the node (point 9); they are never taken as
     another context's status, lookup result or route.
   - **A record is made only by a winning claim.** A reply to an operation
     that names a parent and a name (lookup, a named open) carries the
     node's key until it is submitted. In the step that claims the request
     (below), the one record for that key is found or made, and its id is
     the reply's. A reply that is not claimed makes none. Two first
     lookups of one name so end with one node. A listing makes no node.
   - **The mount-point node** is the node a lookup of a mount point's
     name returns, in every context, before and after any crossing. Its
     object is the mount-point object in the volume that holds it; its
     kind is "mount point" and does not change. A layer presents it as a
     directory (L32, point 1).
   - **A volume's root has no node.** What a crossing gives is a value: the
     root's key and the version chosen, held in this context's binding
     (point 9) or in the request alone. Every operation a layer addresses to
     a mount-point or entry node that needs the volume (open or list the
     directory, look up a name in it) is served from the root this context
     resolved. What get attributes answers is in 5.6.4, point 3 for a
     mount-point node and in 5.6.3, point 4 for an entry node. A name
     found in that
     root directory has the mount-point or entry node as its parent, is
     crossed, and holds that root's key. So a path's node id never changes
     when it is crossed, the same node id leads each context to its own
     volume, which the layer serves per context as C18, point 4 requires,
     and two contexts that resolve one mount point to different volumes get
     different nodes below it (C11, point 9).
   - **Presentations.** A change of a root must reach the nodes that show
     it, and their keys do not hold it. The node table keeps, for a
     binding, a node and a root object, one **presentation**: a small
     record made in the claim of any reply, in any context, that shows
     that root through that node, once per triple, and charged as a node
     record is. It is used to send invalidations and for nothing else: it
     is never a binding and proves nothing. It ends when the binding lets
     go of the node. It also ends when that binding acknowledges, as
     applied, a purge that covers the node's attributes and all its
     entries: in the acknowledging step, before the node's gate opens, the
     presentations made up to that purge's delivery are removed, except
     one still shown by a live handle that this binding opened through the
     node. A purge reported as failed, a repeated or an older
     acknowledgement, and an overflow's acknowledgement for a node
     reported failed under it, remove nothing. Where there is no room for
     a presentation, and one of this node could be removed by such a
     purge, the attempt has that purge queued, once, and ends; its
     submission is finished before the request waits, and the request is
     tried again after the acknowledgement, within its attempts and its
     deadline. Otherwise, or if no room came of it, the request fails with
     `busy` and nothing is published.
   - **Where a change is sent.** A break or a local change of a file id
     reaches: the fence records of that file id, also when no node holds
     it; every node whose key holds it as its object; and every node with
     a presentation of it. A break of a whole volume reaches, in the same
     way, every node with a presentation of a root in that volume. Each is
     looked up in its own cell: a local change in the object's, a break in
     the cells that [callbacks.md](callbacks.md), 5.4, point 6 names.
   - **What a reply depends on** `[ADR 0004 C16.3: Firm]`. A reply depends
     at submission on every private entry the request read to produce it or
     to be allowed to: each with the context and generation it was read
     under, and what was seen (its fence tuple; an entry's stamp; the right
     that allowed the read, or the request's own fetch where the right was
     undecided; the rights generation; the configuration's revision where a
     name was substituted or a list consulted, and the membership revision
     of the dynamic root's list where that list was consulted (5.6.3, point
     5), also when no private entry was read; the network generation at the
     sending of every call whose reply the request used and at the making
     of every grant it used, so also for a fetch that stood in for a grant;
     and the DNS client's generation pair where discovery or a route from
     it was used). It also depends on the binding's state for
     the nodes it names or returns, a handle's node, and the nodes on its
     path: none may be gated for the state used or marked stale. Other nodes
     that show the same object are not among them: a failed purge of one
     node fails no other (C15, point 6). And it depends on the request's
     identity (point 3), on its handle, or on both where a handle
     operation carries the caller who asks. A page of a listing served from a
     handle's own snapshot is compared as C22, point 7 has it: the
     snapshot the handle holds, its cookie and its incarnation, and the
     grant to list the directory as it is now, held by the context and
     generation the handle recorded, whoever presents it. A newer version
     of that directory, or a break of it, does not by itself stop the
     page. A reply that used nothing of a cell (the client's own answers
     of 5.6.3, a page from the dynamic root's handle) has no context,
     generation or grant to compare; everything else named here is
     compared for it `[ADR 0012 D2.3: Firm]`.
   - **One step compares and claims** `[ADR 0004 C39.4: Working]`, and
     `[OWN]` for the step. The step that
     claims the request compares all of it, under one lock that every
     recorder of such a change also takes, so that a change is wholly before
     the comparison or after the claim. The claim reads the clock itself; a
     reply whose authority has run out by that reading is not claimed. An
     entry that is no longer there fails the comparison as a changed one
     does. A failed comparison discards the reply; the request is tried
     again under the same identity, at most 3 times in all, or ends with
     `stale`.
   - **Only a winning claim publishes.** An attempt sets aside, before it
     is submitted, the room and the charge its reply may need. The records,
     the presentations, the layer's reference and a handle are added by
     the winning claim and by nothing else; it uses only the reservations
     that newly published state needs and gives the others back in the
     same step. Every attempt that does not win (a failed comparison, a
     lost claim, the deadline, a cancel) gives every reservation back. A
     worker's own holds on records last until it has finished with them,
     also when another party has claimed the request.
   - **A write that fails.** If the reply is known not to have been
     delivered, the request gives back that reply's own reference, its
     handle and the handle's holders, and nothing more. If delivery is
     uncertain, what may have been delivered stays until the binding has
     accounted for it, or is gone (Q19). In neither case is a presentation
     removed, nor a record that anything holds: another reply may already
     rest on them.

   The contract's ticket, its lock set and its claim carry these rules
   ([vfs-contract.md](vfs-contract.md), section 4, 5.8, 5.9 and 5.10; 5.8
   here, rows V3 to V5).
7. **Finding the cell's servers.** The cell table and an entry node hold a
   cell's name, never a route `[OWN]`. Every use of a cell, by a crossing
   or from an entry node, needs a current outcome of the location service,
   which discovers again after expiry or a network change
   ([dns-client.md](dns-client.md), 5.6.7, points 2 and 3); a failure
   there maps as below. A cell with no current servers is looked up as the
   dynamic root looks up a name (C12, point 3; C33), at most
   `ns.cell_discovery.per_crossing_max` times per crossing, through the
   negative cache of non-cells, and only where discovery is enabled (C33,
   point 8). The outcomes are those of [dns-client.md](dns-client.md),
   5.6.6, point 7 `[OWN]` for the errors:
   - "Not a cell", from a query or from the negative cache, fails the
     crossing with `CellUnknown` (`not found`), for any name: also for one
     that is still listed because an entry node holds it (5.6.3, point 5);
   - `DiscoveryOff` and `NotLookedUp` fail it with `CellUnknown` too, but
     only for a name that is not listed;
   - a listed cell for which no servers can be had (none configured, and
     discovery off or not applicable to its name:
     [config-schema.md](config-schema.md), 5.2.2, lets a cell be
     configured so) fails with `CellDiscoveryFailed` (`unreachable`): the
     cell is known, its servers are not;
   - any other failure fails the crossing with `CellDiscoveryFailed`
     (section 7). It is never reported as "no such cell": the client does
     not know that (dns-client.md, 5.6.7, point 8).

   This specification caches neither. C12, point 3, says what the negative
   cache keeps.

   **A refused cell gets no call.** Opening or reading its directory, a
   lookup inside it, a crossing into it, and every operation on a node or
   handle retained inside it that uses the cell's state fail with
   `CellRefused` ([config-schema.md](config-schema.md), section 7), before
   any other admission rule (point 3). Two kinds of operation do not:
   - what the client answers by itself for a listed name, and what it
     refuses with `not supported` on its own nodes, are the same for a
     refused cell (5.6.3, points 3 and 4);
   - local clean-up completes locally, with no call: the binding operations
     that wait on nothing (`forget`, `release`, `release_directory`,
     `reclaim`, `cancel`, `pin`, `unpin`, `acknowledge` and `purge_failed`;
     [vfs-contract.md](vfs-contract.md), 5.8, point 3), and `unsubscribe`
     under its own checks (its 5.5, point 8).
8. **Grants on the way** `[ADR 0004 C22.6: Firm]` `[ADR 0004 C22.2: Firm]`
   `[ADR 0012 D4.1 to D4.3: Firm]`.
   A step through a mount point consults the directory that holds it
   (lookup, [vl-fs-read.md](vl-fs-read.md), 5.7) and the target, whose right
   is the one a link's target needs there (Q1 settles which rights apply).
   For a mount point in a volume's root directory, the directory is the
   root this context entered, not the mount-point or entry node the layer
   holds for it.
   - **Anything cached** (a lookup result, a kept target, a binding) is used
     only while the reader holds a current grant on the directory and, for
     the target, on the mount-point object at that data version. So a revoked
     right, an ACL change or a callback break stops the next step.
   - **Undecided:** the reader's own fresh fetch of the directory or the
     target decides (vl-fs-read.md, 5.7, point 7), for a lookup, for the
     reading of a mount point's or a link's target, and for a step of a
     path, also of the path to an object being opened. It decides for that
     one request. If the reply leaves the right undecided, the result
     serves this one request, the use that depends on it included (point
     9), and neither it nor anything computed from it is kept as an entry.
     At each later check of that request, after any wait and at submission,
     the fetch stands in for the grant that could not be given: what the
     fetch was sent under is compared as a grant's would be (point 6). A
     look into the store, and joining a fetch, still need a grant (C22,
     point 5).
   - **Never for the object being opened.** The fetch does not decide the
     right to the object that an `open`, an `open_directory` or a `create`
     opens. While
     that right is undecided the open has no rights to bind (C13, point 1)
     and fails with `access`, and no handle exists. A handle is not an
     entry: an open that succeeds, with its own right granted, keeps the
     root it resolved, with the rights and the incarnation it established
     for itself (5.6.4, point 3), also where a step of its path was
     undecided and its own fetch decided that step.
   - **Denied:** no call is sent, and the step fails with `access`.

   The root entered is then read under its own status reply, as any
   directory.
9. **What is kept, and how a node is used** `[ADR 0004 C18.1: Firm]`
   `[ADR 0004 C19.1: Firm]` `[ADR 0004 C20.1: Working]`. Three things are
   kept, each a private entry of one context and generation, charged to
   its budgets (C27), each with its own key and lifetime `[OWN]`:
   - **the decoded target**, keyed by the mount-point identity, the
     object's data version and this context's local epoch for the volume
     that holds it ([volume-incarnation.md](volume-incarnation.md), 5.6):
     a restored volume can repeat a data version with other bytes (C25,
     point 1). It is cached data of that object, and lives only while the
     context's grant on it is current (C22, C23), so a callback break, a
     new data version or an incarnation change ends it. It is kept only
     where the ordinary data cache may keep the object's data
     (volume-incarnation.md, 5.2, point 5 and 5.4, point 4; vl-fs-read.md,
     5.7, point 7);
   - **the VL entry**, keyed by the cell and base name: the location
     cache, with its lifetime (C33, point 7);
   - **the binding** from a mount-point node, or a dynamic-root entry
     node (5.6.3, point 5), to the root this context resolved: the root's
     full key and the version chosen. For a mount-point node it is
     computed from the decoded target, the containing version (this
     context's own binding into the volume that holds the mount point) and
     the VL entry, by 5.6.2's table; for an entry node, from its path kind
     (5.6.3, point 1) and the VL entry only. It records which entries it
     was computed from (the target entry, the VL entry and the containing
     binding; for an entry node the VL entry alone) and is used only while
     each of them is still that same entry; else it is computed again. It
     belongs to the entered cell's context. When the mount point lies in
     another cell it also names the source context and generation, and it
     ends when either generation ends. The version chosen is held only
     here, per context, never on a node.

   An entry is kept only when each thing it rests on (the target fetch,
   the status reply that granted it, the VL lookup, the containing
   binding) is itself allowed to be kept, and came with authentication in
   the context and generation this caller has for the cell that thing
   belongs to (C19, point 1). Besides such entries, a credentialed request
   may use an authenticated reply it has just fetched and may not keep,
   for itself alone, where point 8 and the walk below allow it. At every
   use of the entry, and again at submission, each of those things is
   checked under its own cell's authority. That a binding names something
   in another cell gives no authority to read it. A context without a
   credential keeps none of the three across requests: each of its requests
   fetches the target and asks the VL service again (C20, point 1). Nothing
   of the three is shared between contexts.

   **Every use of a node is proven by the caller's own walk** `[ADR 0004
   C19.1: Firm]` `[ADR 0004 C18.1: Firm]` `[ADR 0004 C22.6: Firm]`, and
   `[OWN]` for the form. A layer can hold a node that another context's
   lookup made, and a contract operation by node brings no name. So every
   caller operation that names a node, whoever the caller, does this
   before it uses the node, as the object asked about or as a parent:
   - **Before any call:** the path's length (5.6.1, point 8), and 5.6.1,
     point 1's tests for every mount point the operation must enter. A
     node is a mount point exactly when its kind says so, so the tests
     need no call.
   - **One walk, from the dynamic root down,** each edge under the step
     authority of its own cell (point 3), never started again within one
     attempt. For each edge the caller's own results must give:
     - for an entry node: steps 1 to 3 of 5.6.3, point 3, run now on its
       name, give the record's cell and path kind. This needs no contact;
     - for a crossed edge: the crossing, resolved for this caller (an
       entry node: the VL entry; a mount point: its target, the version
       this caller reached the holding volume in, and the VL entry),
       gives a root equal to the record's root key in every field. If it
       does not, the request fails with `AnchorMismatch`, before anything
       below that root is asked;
     - for an edge inside a volume: the directory read with the caller's
       own right, as point 8 says for a kept entry, for an undecided right
       and for a denial; the name, substituted now where it is `@sys` or
       `@cell`, giving the record's object in that directory; and the
       caller's own status of that object giving the record's kind;
     - a mount point's target is read, under point 8, only where the
       operation enters that mount point. Proving a mount-point node
       itself enters nothing; 5.6.4, point 3 says what its attributes are.
   - **From its own entries, or again.** A context with a credential may
     take each item from its own kept entry, usable now (point 8). An
     item it does not hold, may no longer use, or could never keep (an
     undecided right, a volume being released or not recorded) it obtains
     again in this request by its own calls, and keeps the result only
     where it may be kept. A context without a credential obtains every
     item by its own calls in each request and keeps none (C20, point 1).
     This is how a lookup and the use that depends on it are both served
     when the result may not be kept: the use repeats the lookup.
   - **A result that differs from the record** fails the request with
     `NodeUnproven`. A denied right fails it with `access` at the
     directory that denied it, and nothing below is asked. Two
     observations of one entry that differ within one attempt end the
     attempt.
   - **Which nodes are proven** `[ADR 0012 D5.4: Firm]`. A node that a
     caller operation names, and a node that a handle operation names
     beside its own object, is proven by this walk, as the path is now and
     under the credentials the caller has now. The object of a live handle
     is proven once, when it is opened; a later operation that acts with
     the handle's authority proves no path for it, and is checked as point
     3 says of a handle operation (C13, points 1 and 2). So:
     - a `control` command on a descriptor with an open behind it keeps
       that handle's authority (L35, point 3) and proves no path;
     - an ACL command on a metadata-only descriptor (L35, point 6) is a
       caller operation. The path to its node is proven under the
       authority of the caller who sends it, before the command is sent,
       also where the operating system shows the descriptor as a live
       handle opened for attributes. The right to read or list the
       directory itself is still not needed;
     - the target directory of a rename through a handle is proven under
       the current credentials of the caller who asks for the rename, also
       where another caller opened the handle. Where the core is not told
       who asks, the rename is refused
       ([vfs-contract.md](vfs-contract.md), 5.5, point 4);
     - a binding operation has no caller and proves no path;
     - the dynamic root needs no proof.

   So one context's record never lets another context reach an object:
   a caller that may not search a directory on the path is stopped
   there, and a forged reply to one request proves nothing to the next.

   **What does outlive a request** `[OWN]`, exactly: the node table's
   records (point 6; 5.6.1, point 8) and presentations (point 6), which
   are shared by every context. They carry no data, no status, no grant,
   no trust, no version choice and no binding: a record says only that
   some request was answered with this object, of this kind, for this name
   in this parent, and every use of it goes through the walk above. So
   keeping them is not keeping "data from an unauthenticated call" (C20,
   point 1). A record that a forged reply made can make a later request
   fail (`NodeUnproven`, `AnchorMismatch`), but not succeed. The directory
   data a lookup reads (a directory object, a snapshot, a lookup result)
   is a cache entry under C18, point 1, and under C20, point 1 it lives,
   for a context without a credential, only in the request that fetched
   it; the cache's specifications apply that rule, and this specification
   relies on it.
10. **An authenticated crossing without authenticated location data**
    `[ADR 0004 C19.1: Firm]`, and `[OWN]` for the outcome. A crossing for
    a request made under a credential needs a VL entry obtained with
    authentication in that context, for the dynamic root's entries too.
    If the VL lookup can be made only without authentication (every VL
    lookup of [vl-fs-read.md](vl-fs-read.md), 5.1.4, is a null-class call
    as that specification stands), the crossing fails closed with
    `LocationUnauthenticated`: no VL entry from a null-class reply is
    used for it, nothing is kept, and no fallback to an unauthenticated
    lookup is made. The plain consequence: on a real cell, a request
    under a credential cannot enter any cell root or cross any mount
    point until an authenticated VL lookup exists (with M2b's rxkad, if
    the VL service answers it) or ADR 0004 is changed (section 13, Q10).
    M2a has no credentialed requests on a real cell, so this point does not
    affect M2a's acceptance on a real cell (anonymous reads); the rule is
    exercised in the simulator's authenticated test profile (O50, point
    1), whose VL model answers authenticated lookups.
11. **What one request can make the client do** `[OWN]`, from the points
    above. Every target, VL entry and directory on the way is the
    server's, so each count has a bound:
    - per attempt, at most `ns.mount.depth_max` crossings, and the entry
      into one cell root, each tested before any call (5.6.1, point 1).
      Where the core resolves links itself (SMB), a link's text can lead
      through more cell roots, each under point 3's admission; the SMB
      specification bounds those, and the discovery count below holds
      there too;
    - per crossing: one read of the target (with 5.1, point 2's second
      fetch), one first VL entry lookup, its `vl.get_addrs` calls
      ([vl-fs-read.md](vl-fs-read.md), 5.2), and at most one cell
      discovery. The entry into a cell root reads no target. A refresh of
      the VL entry and a retry that vl-fs-read.md, 5.9 asks for after an
      abort are further calls under the same deadline; a refreshed entry
      that no longer gives what the attempt used ends the attempt, and a
      retry stays with the version chosen (point 5);
    - per attempt, for the walk of point 9: one read of each directory
      consulted and one status of the child found in it, at most
      `ns.path.depth_max` of each, and one status of each root entered;
    - at most `ns.cell_discovery.per_request_max` cell discoveries in all,
      counted for crossings, for dynamic-root names and for the path
      above them, over every attempt of the request: a new attempt does
      not start the count again. It is checked before each one is started;
      past it the request fails with `CellDiscoveryLimit`;
    - a request makes at most 3 attempts (point 6); retries of one call
      are those of vl-fs-read.md, 5.9; and everything runs under the
      request's one deadline ([vfs-contract.md](vfs-contract.md), 5.8,
      point 3).

#### 5.6.3 The dynamic root

1. **Names** `[ADR 0004 C12.1: Working]` `[ADR 0004 L34.4: Working]`.
   For each cell the dynamic root lists, it lists two names:
   - the cell's name: entering the cell's root volume on the read-only
     path, as a regular cellular target would (row S4);
   - the cell's name with one `.` before it: entering the same volume on
     the read/write path, as a read/write target would (row S3).

   Both names are listed, so a lookup finds what a listing shows `[OWN]`
   (the rule of [directory-format.md](directory-format.md), 5.6, point 1,
   kept at the root). A cell name never starts with `.`
   ([config-syntax.md](config-syntax.md), 5.7, point 4), so the two names
   never collide. The longer one has at most 254 bytes, which the
   contract's name cap of 255 holds ([vfs-contract.md](vfs-contract.md),
   5.2).
2. **The cell's root volume** is the volume a cell's administrators
   conventionally mount at its name, `root.cell` `[G1 "The Three Types of
   Mount Points": UNVERIFIED]` `[M1 "EXAMPLES": UNVERIFIED]`. IronAFS
   enters `root.cell` for every cell `[OWN]`; a per-cell override is not
   offered in M2a (section 11).
3. **Looking a name up on the dynamic root** `[OWN]`: the first step that
   applies is the answer.
   1. `@sys` gives the entry of the first name in the system-name list
      that is listed (point 5 says which names are), else `SysnameNoMatch`,
      and goes no further. `@cell` becomes the home cell's name, else
      `HomeCellUnset`, and goes on.
   2. After one leading dot, if any, the name must be a cell name exactly
      as [config-syntax.md](config-syntax.md), 5.7 writes it. Anything
      else (`.@cell`, an upper-case or dot-ended spelling of a cell) is
      `CellUnknown`, with no query and nothing cached. So a cell has one
      spelling under `/afs`, and a node's key, the listing and a later
      proof cannot differ.
   3. A listed name gives its entry, whether its cell is refused or not.
   4. A name that a refusal in force covers (`is_refused`,
      [config-schema.md](config-schema.md), 5.8, point 4) is
      `CellRefused`, with no query.
   5. Otherwise the name is discovered (5.6.2, point 7): its entry, that
      point's errors, or `busy` when it cannot be listed (5.2).

   Steps 1 to 3 send nothing, and they alone are the proof of an entry
   node's edge (5.6.2, point 9).
4. **No contact before need** `[ADR 0004 L32.4: Working]`.
   Get-attributes on an entry node always answers with synthesised
   directory attributes, also once the cell root has been entered in this
   context `[OWN]`: L32, point 4 makes no exception, and it keeps `/afs`
   listings cheap.

   **What `access` answers** `[ADR 0012 D3.1 to D3.3: Firm]`. On the
   dynamic root and on an entry node the client itself answers `access`. It
   succeeds for a mask that holds no write: an empty mask, read, execute
   (which on a directory is search), or both. It fails with `access` for
   every mask that holds write, alone or with another right. The answer is
   not a grant: it mints nothing, opens nothing and says nothing about the
   cell behind an entry, which may still refuse the caller. `rights` answers
   with no rights, since no server gave any. For every other node, a
   mount-point node included, N28, point 4 stands: each right is backed by
   a current grant from a server.

   **A caller or handle operation that names one of the client's own
   nodes** `[OWN]`, the dynamic root or an entry node, in any role (the
   node asked about, a parent, a source, a target, the node of an open by
   node, the target parent of a rename through a handle). Binding
   operations are not meant: `forget`, `reclaim`, `pin`, `unpin`,
   `acknowledge`, `purge_failed` and the releases keep the contract's own
   rules on these nodes, and `volume_sync` naming one of them names no
   volume: it has nothing to flush and completes.
   1. What the contract refuses whatever the node, a reserved operation
      or capability ([vfs-contract.md](vfs-contract.md), 5.6, point 8), is
      refused by that rule first.
   2. The client answers these by itself, contacting no cell, for a
      refused cell as for any other: on the dynamic root, a lookup that
      steps 1 to 3 of point 3 answer, get attributes, `access`, `rights`,
      `open_directory` and the listing through its handle (point 6); on
      an entry node, get attributes, `access` and `rights`. A lookup that
      goes on to step 4 is refused there, or discovered in step 5.
   3. Three operations enter a cell through its entry node, and only they
      may be the first contact with it (L32, point 4): the lookup of a
      name in the entry; an `open` of a name in the entry that only opens
      (its disposition is "open", and it creates, replaces and truncates
      nothing), which holds that lookup; and `open_directory` on the entry.
      They pass the admission of 5.6.2, point 3 first, so for a refused
      cell they fail with `CellRefused`. The two opens are refused for a
      caller who has no credential in the cell (5.6.4, point 3).
   4. Every other such operation fails with `not supported`, before any
      contact and before any admission, whatever its other operand, and
      whether the cell is refused, entered or neither.

   A handle that `open_directory` gave on an entry node is bound to the
   cell root, not to the entry (5.6.4, point 3). Its own operations
   (`read_directory`, `get_information`, `subscribe` and the others) name
   no node of the client's own: they are ordinary handle operations on
   that root (5.6.2, points 3 and 7), and this list does not refuse them.

   What a writable mount needs directly in a cell's root is M3's to add.

   **Opening an entry contacts the cell** `[ADR 0004 L32.4: Working]`. The
   first VL lookup is made when a name is looked up inside the entry, or
   when the entry is opened (`open_directory`), because the handle must be
   bound at open (5.6.4, point 3). L32, point 4 as amended lets contact
   start there. The cost is that a program that opens an entry and reads
   nothing contacts the cell; L32's "Revisit if" names it (section 11).
5. **Not a crossing.** Each dynamic-root name has its own **entry
   node**, IronAFS's own, the same in every context. Its key is the
   dynamic root, the name as the layer asked for it, the cell's index and
   the path kind (read-only or read/write); it holds no file object. It
   plays the mount-point node's part (5.6.2, point 6): a layer is given
   it, it is the anchor of everything found in the cell root, and its
   binding to the cell root in each context is a binding of 5.6.2, point
   9. A node found in the cell root has an empty chain (5.6.1, point 2).
   The two names of a cell have two entry nodes, so the two paths give
   different nodes even on one volume, and `@sys` and `@cell` have entry
   nodes of their own, keyed by the name asked for and the cell it led to
   `[ADR 0004 C11.1: Working]`.

   **A held entry keeps its cell's name listed** `[OWN]`. A cell found by
   discovery stays a listed name while any entry node for it is held,
   whatever becomes of the DNS answer or of a route: their expiry or
   eviction does not unprove the entry's edge. The table of discovered
   names is bounded (5.2); a name that no configuration holds
   may be dropped once no node holds it and its discovery entry is gone.
   A cell's index is never used again. The list has a membership revision,
   which rises whenever a name is added to it or dropped from it, under
   the lock of 5.6.2, point 6; a lookup or a proof that consults the list
   records it.

   **A name that unauthenticated data made known is not listed** `[ADR 0012
   D5.1: Firm]`, and `[OWN]` for the form. A discovery can be started for a
   name that a request took from data obtained without authentication: the
   cell part of a target read in a
   cell where the caller has no credential. Such a discovery gives the
   cell its index and serves that request. It does not list the name: a
   listing of `/afs` does not show it, and steps 1 and 3 of point 3 do not
   find it. The name becomes listed when a caller operation looks it up on
   the dynamic root and step 5 of point 3 finds it, when the configuration
   names it, or when a request takes the name from data obtained with
   authentication in its reader's context, whether or not a new discovery
   is started for it then. So a cell that became known only through
   unauthenticated data changes nothing that `@sys` selects, for any
   caller. Such a name is in the table and counts against its bound (5.2,
   point 3).

   **A link's text cannot bring a new name to `/afs`** `[OWN]`. A lookup
   on the dynamic root that the core makes for a link's text read without
   authentication (SMB only, 5.6.1, point 7) runs steps 1 to 4 of point 3
   and stops there: a name that is not listed is `CellUnknown`, with no
   query, and no entry node is made for it. So every entry node is the
   entry of a listed name, and steps 1 to 3 prove its edge. The SMB
   specification may widen this, with a proof that holds.
6. **The dynamic root's own handle** `[ADR 0012 D2.1, D2.2: Firm]`, and
   `[OWN]` for the form. A listing needs a handle, and `/afs` has no cell,
   no context and no volume to bind one to. The handle that
   `open_directory` gives on the dynamic root is bound to its binding, the
   live attested caller who opened it, the node, and the list of names it
   was opened on. It has no context, generation, grant or incarnation.
   - **What it holds.** Its listing state is that list and its cookie
     positions. The list is the client's own, not a directory snapshot of
     C18, point 1. A cookie is an index into the list that the daemon
     holds for this handle, and another handle does not take it: the two
     rules of C22, point 7 that stay. Later changes of the dynamic root's
     list do not change the handle's list or fail its cookies.
   - **What it allows.** `read_directory`, and nothing else: every other
     handle operation on it fails with `not supported`, `unsubscribe`
     included, since it can hold no subscription. `release_directory` is a
     binding operation and ends it. It gives no authority in any cell,
     needs no login and contacts no cell.
   - **Whose it is.** Passed to another process, it stays the opener's: it
     lists there too, under the same rules. It ends when the opener ends
     as a caller, and when its binding ends
     ([vfs-contract.md](vfs-contract.md), 5.3, point 8).
   - **Its replies** used nothing of a cell, and are compared at
     submission as 5.6.2, point 6 says of such a reply `[ADR 0012 D2.3:
     Firm]`.

   The entries' display numbers come from the keys of the dynamic root and
   of the entry nodes, never from a file object.

#### 5.6.4 `.`, `..` and an unresolved mount point

1. **`.`** is the node itself `[OWN]`.
2. **`..`** is never taken from a directory object's `..` entry, which
   is not verified ([directory-format.md](directory-format.md), 5.6,
   point 3) `[OWN]`. A lead says that at a volume's root that entry names
   the root itself (UNVERIFIED, 12.1); following it there would never lead
   out of the volume. The answer is the parent in the node's own record
   (5.6.2, point 6): for a name found in a volume's root directory, the
   mount-point node or dynamic-root entry node through which that volume
   was entered; for any other name, the node of the directory it was
   found in; for a dynamic-root entry node, and for the dynamic root, the
   dynamic root. Going to `..` is not a crossing: the depth is then the
   parent's, and the visited set and the count of crossings of 5.6.1,
   point 7 stay as they were.

   **One parent, and no loop** `[ADR 0004 C11.3: Working]`, and `[OWN]`
   for the refusal. A server can name one directory in two places. Each
   place is a node of its own, with its own one parent, so no context's
   answer refuses, decides or changes another's, and none is "the"
   parent of the object. The one refusal is the loop: an entry whose
   object is the object of the directory it stands in, or of any node
   above that directory and below its anchor, or the root of the volume
   it stands in, is refused with `DirectoryCycle`, and no node is made.
   The walk up is over records, at most `ns.path.depth_max` of them, with
   no call. The anchor itself is not compared: a mount point that names
   the volume it stands in is looked up as any name, and refused only
   when it is crossed a second time (5.6.1, point 1).

   **A rename on the server** gives the object a node at its new place
   when it is next looked up. The node at the old place stays under 5.6.2,
   point 9: finding another name for the object does not unprove it, and a
   request on it fails with `NodeUnproven` once the caller's usable
   results no longer give the old edge. A handle opened through it keeps
   its recorded authority (C13, C14). What this client's own rename does
   to a node is Q20.

   Points 1 and 2 are for the core's own resolution, such as a link's text
   on SMB (5.6.1, point 7). A layer cannot ask for either name: the
   contract's `lookup` takes a `Name`, which is never `.` or `..`
   ([vfs-contract.md](vfs-contract.md), 5.2).
3. **An unresolved mount point** `[ADR 0004 C12.2: Working]`. A lookup that
   names a mount point returns its mount-point node (5.6.2, point 6) and
   does not cross it. Get-attributes on that node proves the path to the
   node (5.6.2, point 9) and sends no call for what lies behind it: no
   target fetch, no VL lookup for the volume the target names, no fetch of
   that volume's root. It never enters the mount point, so 5.6.1, point 1's
   tests do not apply to it, and it never fails because of the cell the
   target names. If this caller already holds, usable now under its own
   authority for that cell and its own current grant (5.6.2, points 3 and
   8), a binding for the node and the status of the root it leads to, the
   answer is that root's attributes. In every other case (nothing held, an
   entry no longer usable, a cell that is refused, asks for a token or would
   mix protections) it is the kind "mount point not yet resolved"
   ([vfs-contract.md](vfs-contract.md), 5.7, point 1) with synthesised
   attributes, and no grant is minted. So the answer for a context that
   keeps nothing is always the synthesised one. A layer presents both as a
   directory `[ADR 0004 L32.1: Working]`. Which values are synthesised is
   Q11.

   **Opening crosses** `[ADR 0004 C13.1: Firm]`. A crossing happens when
   the mount point is opened (`open_directory`) or a name inside it is
   looked up. The open resolves the target, authorises the reader on the
   root directory and binds the handle to that root, the rights and the
   volume's incarnation. Later operations on the handle use that root
   or fail; they never cross again, whatever the target has become.
   Opening a dynamic-root entry does the same with the cell root (L32,
   point 4).

   **The handle's holder is reserved first** `[OWN]`. An open, or a
   snapshot, that needs the volume's evidence record reserves a holder on
   the exact record and epoch it observed: in the step that takes in the VL
   reply it waited for, when it sends its first call
   under that record or, if it does neither, in a step of its own
   ([volume-incarnation.md](volume-incarnation.md), 5.2, point 7), before
   its reply is submitted. If the record is gone or its epoch has changed,
   the attempt ends and the open is tried again within its attempts; an open
   that cannot get its holder fails with `busy`, as volume-incarnation.md,
   5.2, point 5 has it. The winning claim moves that holder, on the
   volume of the object opened, to the handle. The holders the open reserved
   on the volumes its path was walked through are given back when the attempt
   ends, and so are all of them on any other end (5.6.2, point 6). So no handle exists
   without the record it observed, and the step that claims the reply needs
   no lock of the volume.

   **Without a credential, no open** `[OWN]`, as ADR 0012, "Not decided
   here", asks. What the handle of a context without a credential is bound
   to is not settled (Q15). Until the ADR on such opens is accepted, an
   operation that would give a handle (`open`, `open_directory` or
   `create`) on an object in a cell where the caller has no credential
   fails with `OpenWithoutCredential` (`not supported`). The order is
   that of any open, as the caller sees it:
   1. **The path is proven** (5.6.2, point 9), every edge of it, with each
      cell's admission as the walk enters it. A shared node's record
      decides nothing. A caller who may not walk to the object gets the
      walk's own error (`access` at the directory that denies it, a
      cell's refusal, `TokenRequired`, `ProtectionMixed`), and learns
      nothing of what lies behind.
   2. **The name is resolved,** for an `open` or a `create` by name: it
      is looked up in the proven parent, under the parent's lookup right,
      and where it leads into another cell (a mount point that the open
      enters, a link the core resolves) that cell's admission is decided
      as for any step. Its errors are the answer.
   3. **Then the refusal.** If the object so reached lies in a cell where
      the caller has no credential, the operation fails with
      `OpenWithoutCredential`: before the grant for the open is asked
      for, before anything is fetched for it, and before a handle is
      made.

   For a cell's entry the walk needs no contact, so nothing is sent at
   all. For a mount point whose target names such a cell, the target is
   read and nothing is sent to that cell. An `open_directory` on the
   dynamic root is not such an open (5.6.3, point 6).
4. **A mount point that fails to resolve** fails each operation that
   needs its root, with the error of section 7. It is never presented as
   an empty directory, a symbolic link or a file (C46, point 4).

#### 5.6.5 `@sys` and `@cell`

1. **Where substitution applies** `[ADR 0004 L34.4: Working]`. In the
   core's lookup of one name in a directory under `/afs`, the dynamic
   root included, on every surface except the replica. Not in a listing:
   a listing shows the directory's entries as they are `[OWN]`. At the
   dynamic root, which has no directory object, 5.6.3, point 3 says what
   each of the two names gives; no grant is checked there (the root is
   IronAFS's own, L32, point 4) `[OWN]`.
2. **Which names** `[OWN]`. A component that is exactly the four octets
   `@sys`, or exactly the five octets `@cell`. A component that only
   contains or starts with them (`bin@sys`, `@sys.old`) is an ordinary
   name, looked up as it is. The reference documentation shows `@sys` as
   a whole component `[G2: UNVERIFIED]` `[M3 "DESCRIPTION": UNVERIFIED]`
   and does not say whether other forms are substituted; Q4 checks it.
3. **The order** `[M3 "-newsys": UNVERIFIED]`. The names of the
   system-name list are tried in list order; the first name that the
   directory holds is the result. If the directory holds none of them,
   the lookup fails with `not found`.
4. **The cost of one `@sys` lookup** `[OWN]`. Inside a volume, all
   tries are lookups in the one decoded directory object
   ([directory-format.md](directory-format.md), 5.6, point 1): at most one
   read of the whole directory, then at most `ns.sysname.count_max`
   in-memory lookups. The read takes as many calls as `fs.fetch.chunk_max`
   needs, under the restart rule of [vl-fs-read.md](vl-fs-read.md), 5.4,
   point 9, and the request's deadline. No name is tried on a part of a
   directory. The grant check of 5.6.2, point 8 is made once, on the
   directory, before the first try.
5. **No literal fallback** `[OWN]`. A directory entry literally named
   `@sys` or `@cell` is shown in a listing, and is not reached by a
   lookup of that name: the substitution always runs. So a path's meaning
   does not change with what the list happens to match. `afs diagnose`
   reports such an entry. Whether a reference client does the same is Q4.
6. **Once, and only here** `[OWN]`:
   - a substituted name is looked up as it is; it is never substituted
     again, so no recursion is possible;
   - a mount-point target is never substituted (5.4, point 7 refuses
     `@` in a base name, and a cell part is a cell name);
   - in a link the core resolves itself (SMB), each component of the
     link's text is one lookup, so points 1 to 5 apply to it as to any
     lookup, within the visited set of 5.6.1, point 7.
7. **`@cell`** is looked up as the home cell's name, in the directory
   asked (at the dynamic root by 5.6.3, point 3). With no home cell
   configured, a lookup of `@cell` fails with `not found`, and is never
   looked up literally (point 5) `[OWN]`. A home cell that is refused
   stays the home cell, and requests to it fail with the refusal's reason
   ([config-schema.md](config-schema.md), 5.2.1, point 2). ADR 0004 asks
   for `@cell` (L34, point 4) and does not say what it stands for. The home
   cell is IronAFS's choice `[OWN]`: it is the one cell the configuration
   names as the client's own. Q4 checks it against a reference client.
8. **The list** `[ADR 0004 L34.4: Working]`:
   - it is machine-wide, from the configuration key `namespace.sysname`
     ([config-schema.md](config-schema.md), 5.2.6), and the
     administrator's list replaces the default entirely `[M3 "-newsys":
     UNVERIFIED]`;
   - it holds 0 to `ns.sysname.count_max` names, each 1 to
     `ns.sysname.len_max` bytes; each name obeys the directory format's
     name rules (no zero octet, no `/`, not empty,
     [directory-format.md](directory-format.md), 5.4, point 10), is not
     `.` or `..`, and does not start with `@`. Names are compared octet
     for octet, and a name appears at most once. No other rule applies to
     a name. A list that breaks a rule is refused with its whole source,
     as config-schema.md, section 7, says: a refused local configuration
     leaves the last good one in use, and a refused policy is
     incompatible, which blocks new admissions and fences grants;
   - an empty list makes every `@sys` lookup fail with `not found`;
   - **the default list**, used when the administrator sets none, is one
     ordered list per target, recorded in point 10. A default is never
     taken from the lab's own configured list, and never from any site's
     configuration `[OWN]`, as issue #80 requires: a site's list says
     what that site wanted, not what a client starts with.
9. **A list change takes effect at the next lookup** `[OWN]`. The core
   never caches the result of an `@sys` or `@cell` lookup under the name
   `@sys` or `@cell`; it may cache the substituted name's lookup as any
   other. The layers must not let the operating system cache an entry
   for those two names. The FUSE codec already gives every entry a zero
   timeout ([fuse-codec.md](fuse-codec.md), 5.5, point 7); if that is ever
   relaxed (L5), it stays zero for these two. How each other layer does so
   is its specification's. A node made by a lookup of `@sys` or `@cell`
   keeps that name in its key and holds no answer for it: every use of the
   node substitutes again (5.6.2, point 9), and a list or a home cell that
   now gives another object fails the use with `NodeUnproven`.
10. **The default per target in M2a's scope.** M2a's targets are Linux
    on x86_64 and on aarch64 (ADR 0004, L37, point 1; O50, point 1).

    | Target | Default list | Evidence | Label |
    |---|---|---|---|
    | Linux x86_64 | MISSING | no clean reference client observed yet (Q5). The registry's system-type list names no Linux name for kernels after 2.4 on this architecture `[Y1: UNVERIFIED]`, so it gives no candidate | MISSING; owner's choice pending (Q5) |
    | Linux aarch64 | MISSING | as above; the registry names no Linux name for this architecture at all `[Y1: UNVERIFIED]` | MISSING; owner's choice pending (Q5) |

    The registry notes that the names it records serve two purposes,
    naming a build platform and serving as `@sys` values, and that sites
    choose their own `@sys` values `[Y1: UNVERIFIED]`: so the registry
    alone cannot give a default. Until Q5 is settled, the default list
    is empty (point 8's empty list), which fails `@sys` lookups closed
    and never guesses `[OWN]`; an administrator's list works at once.

### 5.7 Lookup results

A lookup's result in the core is one of: an entry's node; for a mount
point, its mount-point node, not yet crossed (5.6.2, point 6; 5.6.4,
point 3); for a dynamic-root name, its entry node (5.6.3, point 5); or a
failure of section 7. A lookup may enter its parent or a mount point
above it, but never the mount point that is its result. The core reports a
mount point's attributes as 5.6.4, point 3 says, never as a link or a file. A
layer shows it as a directory in both cases `[ADR 0004 L32.1: Working]`.

### 5.8 What this specification needed elsewhere

This specification asked for decisions and amendments it could not make
itself, and kept a gate closed until they were made `[OWN]`. The tables say
what each row asked and what settled it. A row marked **open** still waits; the
head of 5.6 says what is refused meanwhile.

**ADR 0004.** [ADR 0012](../adr/0012-authority-on-a-path-under-afs.md) was
accepted by the owner on 2026-12-24, with the amendments of ADR 0004 it names.

| Row | Point, label | What was asked | What decided it |
|---|---|---|---|
| A1 | C11, point 1, Working | a node is one presented resolution: its key also holds the parent node, the name asked for, the kind (a mount point is a kind of its own), whether the parent was used to enter a volume, and then that volume's root; the anchor follows from these; several nodes may name one file; the dynamic root and its entry nodes are the client's own and hold no file object | C11, point 1 as amended on 2026-12-24 (section 1) |
| A2 | C11, point 3, Working | the reverse index also leads from a volume's root, and from the volume, to every node that shows that root, until the layer lets go of the node or has been made to forget what it showed | C11, point 3 as amended on 2026-12-24 |
| A3 | C11, point 9, Working | a mount-point node names the mount-point object and is shared; each context resolves it for itself; a node found through it names the root it was found in | C11, point 9 as amended on 2026-12-24 |
| A4 | C11, point 10, Working | a record is charged once, to the account whose operation first made it, until it is removed; a release never needs room | C11, point 10 as amended on 2026-12-24 |
| A5 | C8, point 1, Firm; with C40, points 1 and 7, Firm; and C45, point 3, L9, L17, L18, point 10, L30, point 6 and L31, point 4 | a caller capability belongs to a binding and to a live attested caller, not to one credential context; for each cell a request uses, the core selects the caller's context and generation, and a request never changes that selection; the points that speak of one context follow | ADR 0012, decision 1, which supersedes C8, point 1, C40, points 1 and 7, C45, point 3, L9, points 1 and 3, L18, point 10 and L30, points 6 and 8. L31, point 4 was amended with it. L17 keeps its words and is read for each cell (ADR 0012, "Points that keep their rule") |
| A6 | C13, point 1, Firm; with C40, point 7, Firm; C22, points 6 and 7, Firm | a handle on the client's own dynamic root has no cell, context or volume: it is bound to the binding, the attested caller and the node; its listing and cookies use its own list, with no grant and no incarnation | ADR 0012, decision 2, which supersedes C13, points 1, 2 and 4 and C40, point 7 for that handle, and C22, points 5 to 7 for the dynamic root. Two rules of C22, point 7 stay: a cookie is an index, and belongs to its handle |
| A7 | C39, point 4, Working | the lock order gains, after "chunk", the lock of 5.6.2, point 6's one step, then leaf locks; locks of one level are taken in ascending key order | C39, point 4 as amended on 2026-12-24 |
| A8 | C5, point 1, Working; C20, point 1, Working; C22, points 6 and 7, Firm | Q15's answer, with its exception for a listing that can keep no snapshot and no grant | **Open.** ADR 0012 leaves opens without a login to an ADR of their own. Until it is accepted they are refused (5.6.4, point 3) |
| A9 | L32, point 4, Working | Q16's answer | L32, point 4 as amended on 2026-12-24: contact starts when the cell's directory is opened or a name inside it is looked up |
| A10 | C19, point 1, Firm | Q17's ruling | ADR 0012, decision 5: the point is read for each cell of a request. A path from a cell with a credential into cells without one is served, and never back. This page had taken the other reading; 5.6.2, point 3 now follows the decision |
| A11 | N28, point 4, Firm | whether the client itself may answer the read and search rights for the dynamic root and its entry nodes | ADR 0012, decision 3: yes to read and to search, no to any question that holds write (5.6.3, point 4) |
| A12 | C22, point 2, Firm; or C13, point 1 with C22, points 6 and 7, Firm | Q21's answer | ADR 0012, decision 4, which is Q21's option (a): the fetch never decides the right to the object being opened. It supersedes the second sentence of C22, point 2, and C22, point 5 for the undecided step |

**Other specifications.** Each row is carried by the place named, in the same
change as this section, unless it is marked open. "Apart" marks a gap that
existed whatever this specification said.

| Row | Where it is carried | What it says | State |
|---|---|---|---|
| V1 | [vfs-contract.md](vfs-contract.md), 5.2; 5.3, points 1 to 3, 6, 8 and 9 | the capability of row A5: minted from the attestation alone, one live value per caller; the caller's record ends with the caller; the selection revision of 5.6.2, point 3; the bounds of caller records and revisions (5.2, point 3) | carried. How a front end marks several calls as one request is left to the adapter endpoint and the SMB front end (ADR 0004, S1 and S2; the contract's Q11) |
| V2 | vfs-contract.md, 5.4, point 6. Apart: the FUSE open names a node and no name ([fuse-codec.md](fuse-codec.md), 5.1), while `open` in the contract was given a parent and a name | `open` selects either a node the binding holds, or a parent and a name. An open by node takes only the disposition "open", never creates, replaces or truncates, never opens another object than the node's, applies 5.6.2, point 9 here, and binds the handle to that object. The handle takes its own hold on the node; the layer gets no lookup reference | carried |
| V3 | vfs-contract.md, section 4 "Ticket"; 5.2; 5.9, points 1 to 3 | 5.6.2, point 6, "What a reply depends on" and "One step compares and claims": the ticket lists every entry read; the lock set is unchanged, and no volume lock is taken; each entry is checked under its own context and generation by its store's own decision ([callbacks.md](callbacks.md), 5.6, points 4 and 5, for a cached object); the locks of every key of each server used are taken first, in key order, then the lock set, then the one lock, then leaves; the network generation at each call and each grant; the comparison of a listing page from a handle's snapshot; the most entries, in bytes, one ticket may list, past which the request fails with `busy` | carried |
| V4 | vfs-contract.md, 5.8, points 4 and 5 | a worker's reply is not the completion if an expiry it rests on is at or before the claim's clock sample, or a new clock episode is seen; a reply's node ids are bound in the claim; 5.6.2, point 6, "Only a winning claim publishes" and "A write that fails" | carried |
| V5 | vfs-contract.md, 5.9, point 3; 5.10, point 11 | the one lock is held whenever a gate, a stale mark, an overflow or an acknowledgement is recorded; a presentation records the binding's revision when it is made, and 5.6.2, point 6 says when an acknowledgement removes it | carried |
| V6 | vfs-contract.md, 5.5, point 9 | a listing entry carries no node id: a name, a display number and a kind that may be "unknown". The display number is a fixed function of the object's key, or of an own node's key, kept in no table; two objects may share one | carried. Which function it is waits for the FUSE codec (the contract's Q12) |
| V7 | vfs-contract.md, 5.5, point 9; 5.2, point 2; 5.6, point 7; 5.12, point 5. Apart: [directory-format.md](directory-format.md), 5.4, point 13 keeps `.` and `..`, and the contract's `Name` refuses both | a listing entry's name is `Dot`, `DotDot` or a `Name`; the first two are returned where the directory holds them, with the display numbers of the presented directory and of its node's parent (5.6.4, point 2), never of the stored identifiers | carried |
| V8 | vfs-contract.md, 5.5, point 3. Apart: it failed a cookie "from before the directory changed", and C22, point 7 checks a cookie "against the handle's own snapshot, not against the directory's live version" | a listing continues from the handle's own snapshot under the handle's cookie bindings, its current authority and a valid incarnation, whatever the directory's live version; a cookie the core did not issue for the handle fails with `stale`. No handle exists under an undecided right (5.6.2, point 8) | carried. **Open** for a handle that can keep no snapshot: it follows Q15, and no such handle exists until then |
| V9 | vfs-contract.md, 5.9, point 7 and its open question Q9; the loop value of Q6 here | for a binding in its own process, every change row V3's lock orders, and those that no lock orders, move the fence epoch forward. `ProtectionMixed` is reported as `SecurityFloor`, which the contract has; `PathDepthExceeded` uses the loop value Q6 asks the contract for | carried. **Open:** the loop value itself (Q6; the contract's Q13). Until it exists the loop errors are `Protocol` |
| V10 | vfs-contract.md, 5.2; 5.3, points 2, 3 and 10; 5.4, point 7; 5.5, points 3 and 8; 5.7, point 1 | the handle that 5.6.3, point 6 gives the dynamic root: it is checked by binding, live caller, handle and list; a node that is the client's own adds no object lock. A cookie is judged by the list the handle was opened on. A caller or handle operation that names one of the client's own nodes is answered as 5.6.3, points 4 and 6 have it. Synthesised attributes are marked as such. A dynamic-root handle and its list count against the local account of the attested caller and against the binding's total, and are refused with `busy` past either | carried. **Open:** the values of the synthesised attributes (Q11; the contract's Q10) |
| V11 | vfs-contract.md, 5.2 (pinned nodes) and 5.6 (`pin`) | the charge of row A4; the dynamic root's record is charged to the pool | carried |
| L1 | [vl-fs-read.md](vl-fs-read.md), 5.1.3, point 2; 5.4, points 3 and 11; 5.6, point 3 | the amendments 5.1, point 1 and 5.6.2, point 4 here ask for. If Q1 finds a file type of its own for a mount point: its status record is decoded and not refused, its target has a data fetch, and the evaluator can grant that fetch, as it does for a link today; a kept location entry is private to its context and generation (row I3) | carried: the order of the entry's checks and the private location entry. **Open** for the mount point's own kind: it waits for the capture of Q1, and is stated there as a condition |
| L2 | vl-fs-read.md, 5.7, point 7 and its case G6 | the reader's own fetch decides a lookup, a link read, a target read and a step of a path whose right is undecided. A read and a listing come only through a handle, and an open under an undecided right is refused (5.6.2, point 8) | carried, as ADR 0012, decision 4 decided |
| K1 | [callbacks.md](callbacks.md), 5.4, point 6 and 5.6, point 9, rows B1 and B2 | 5.6.2, point 6, "Where a change is sent"; the other volume cases unchanged | carried |
| K2 | callbacks.md, 5.6, points 2, 11 and 12; [keepalive-and-server-time.md](keepalive-and-server-time.md), 5.6, point 10; vfs-contract.md, 5.9, point 3 | every step that records, or may record, a value a reply is checked against takes the one lock, and a step over a server's callback state takes every key of the server. The contract's 5.9, point 3 lists each step and its locks, and the other pages point there | carried |
| I1 | [volume-incarnation.md](volume-incarnation.md), 5.2, point 7 | the reservation of 5.6.4, point 3: a holder on a named record and epoch, refused if either is gone, moved or given back by the request. Every attempt that waited for a VL lookup of a volume or sends a file-service call there holds one on that volume until it ends; a winning open gives back all but the one its handle takes | carried |
| I2 | volume-incarnation.md, 5.6, points 1, 3, 6, 8 and 11; vfs-contract.md, 5.9, point 3 | each of these steps takes the one lock, in the order the contract's 5.9, point 3 gives. An evicted record takes the fence table's copy of its epoch with it (its 5.6, point 1, "The record rule"), so what was cached under it is not served, and an open that finds the record gone (5.6.4, point 3) finds the cached status fenced too and fetches | carried |
| I3 | volume-incarnation.md, 5.4, point 3 and 13, Q11; vl-fs-read.md, 5.6, point 3. Apart: it said the location cache "is not said to be per context", and C18, point 1 makes location data private | a kept location entry belongs to the context and generation that fetched it; a file-service observation still carries no compared value | carried |
| I4 | volume-incarnation.md, 5.4, point 1 | Q15's answer | **Open:** it waits for the ADR on opens without a login |
| S1 | [seams-and-scheduling.md](seams-and-scheduling.md), 5.3, point 5 | a level for the one lock, below chunk, and a leaf level | carried |
| S2 | seams-and-scheduling.md, 5.4, point 7; 5.8, its worked operation and points 1 to 3; section 9; 10.5, point 9. Apart: it put an overload counter in the ticket, and callbacks.md, 5.6, point 2 says "There is no overload counter" | follow callbacks.md, 5.6, points 2 and 7. A submission yields first, then takes row V3's locks and keeps them until it has claimed, without yielding again; the completion is written after they are released; the simulator and production use the one order | carried |
| N1 | The node table (`ironafs-cache`, #91) | 5.6.1, point 8 and 5.6.2, point 6: the key, the charge, presentations, bounds in bytes for each account and in all, with the counts of 5.2, point 3; the dynamic root's list of names, which names are listed (5.6.3, point 5), its machine-wide bound and its membership revision | **Open:** code, not text. Nothing above waits for it |

**What no lock orders** `[OWN]`. Two things a reply is checked against
change without the one lock. The transport raises its pause generation
with no lock; the comparison loads it once, and a raise after that load
does not stop the reply, as [callbacks.md](callbacks.md), 5.6, point 11
has it for any serve. Time passes after the claim's clock sample; the
contract promises no more than that sample ([vfs-contract.md](vfs-contract.md),
5.8, point 4). Nothing else is left to either.

## 6. Arithmetic

| Id | Operation | Operands' range | Bound and result at overflow |
|---|---|---|---|
| A1 | the target's length against `ns.mount.target_max` (5.4, point 2), on the planning record and on each reply's own record | a status record's `length`, a `u64` | compared in `u64`; never narrowed before the test; the narrowing to `usize` after it is `try_from` and cannot fail |
| A2 | depth d + 1 for the root entered (5.6.1, point 1) | d ≤ `ns.mount.depth_max` − 1 after the check | `checked_add` in `u8`; cannot overflow after the check |
| A3 | the suffix test, `len(volume part) − len(suffix)` (5.4, point 7) | the suffix length ≤ the volume part's length, tested first | computed only after that test, so it cannot underflow |
| A4 | the split at `:` (5.4, point 6) | indexes within the target | slicing by checked indexes from a search, never by arithmetic on input values |
| A5 | the list's total size, count × name length (5.2) | ≤ 16 × 64 | a constant; no arithmetic on input |
| A6 | a reference, pin or holder count; a reservation | counts of the node table and of [volume-incarnation.md](volume-incarnation.md), 5.2, point 6 | checked addition and subtraction; an addition that would overflow is refused with `busy`; a `forget` larger than the count saturates ([vfs-contract.md](vfs-contract.md), 5.6, point 4) |
| A7 | the core's counter of selection revisions; a cell index; a stamp of an entry; the membership revision of the dynamic root's list | counters that only rise | never wrapped and never used twice; at its end the owner of the counter gives out no further value: the node table lists no new cell and drops no listed name, and the store makes no new entry, each answering `busy` where a request needs it, until the daemon restarts. When the counter of selection revisions has no value left for a change, the core fails closed: it ends every caller record, so every open request that uses a cell ends as stale, and it makes no new record (`busy`) |

`[OWN]` for every row; each follows from the section it names.

## 7. Errors and failure

1. **Errors of this layer** `[OWN]`; tests assert the exact kind (coding
   standards rule 15). None carries the target's octets; a diagnostic
   shows the target only escaped (section 8):

   | Kind | When | Contract error (C46) |
   |---|---|---|
   | `MountTargetInvalid` | 5.4, points 2 to 9, with the reason (too long, empty, control octet, terminator, unknown type, separator, volume name, numeric, cell name, the cell-name constructor's refusal) | `not supported` |
   | `FetchObjectMismatch` | 5.4, point 1: a reply no longer marks a mount point | `stale`, as [vl-fs-read.md](vl-fs-read.md), section 7 |
   | `MountDepthExceeded` | 5.6.1, point 1; and 5.6.1, point 7's total of crossings in one attempt | the loop error (Q6) |
   | `MountCycle` | 5.6.1, point 1; and 5.6.1, point 7's repeat in one attempt | the loop error (Q6) |
   | `LinkHopsExceeded` | 5.6.1, point 7 (SMB only) | the loop error (Q6) |
   | `VersionAbsent` | 5.6.2, point 4: on any row, or for a dynamic-root name, the version chosen has id 0 | `not found` |
   | the VL lookup's errors | [vl-fs-read.md](vl-fs-read.md), 5.9 and section 7 | as that specification maps them |
   | `VlEntryInconsistent` | 5.6.2, point 4: two versions with one id, or a site for a version whose id is 0 | `Protocol` |
   | `CellRefused` | 5.6.2, point 7: an operation that uses the state of a refused cell, or step 4 of 5.6.3, point 3; never local clean-up | `SecurityFloor`, with the refusal's reason in the side channel |
   | `CellDiscoveryLimit` | 5.6.2, point 11: one discovery too many in one request | `not supported`, until the contract has a value for an exhausted bound |
   | `CellUnknown` | 5.6.2, point 7: a conclusive "not a cell" answer for the name, listed or not; or `DiscoveryOff` or `NotLookedUp` where the name is not a listed one; or step 2 of 5.6.3, point 3; or 5.6.3, point 5: a name that is not listed, looked up for a link's text read without authentication | `not found` |
   | `CellDiscoveryFailed` | 5.6.2, point 7: discovery ended without an answer, or a listed cell has no source of servers | `busy` for the DNS client's `Busy`, `timed out` for its `Timeout`, else `unreachable` |
   | `NodeUnproven` | 5.6.2, point 9: the caller's own results, kept or obtained again in this request, do not give the node's record for some edge of its path | `stale` |
   | `DirectoryCycle` | 5.6.4, point 2: an entry whose object is the root of its volume, its own directory, or a directory above it in that volume | `Protocol` |
   | `AnchorMismatch` | 5.6.2, point 9: a crossing, resolved for this caller, gives another root than the one in the node's record | `stale` |
   | `ProtectionMixed` | 5.6.2, point 3: a step that the client itself resolves into a cell where the caller has a credential, in a request that has already used a cell where the caller has none | `SecurityFloor`, with the cause in the side channel |
   | `OpenWithoutCredential` | 5.6.4, point 3: an `open`, `open_directory` or `create` whose object lies in a cell where the caller has no credential (Q15) | `not supported` |
   | `PathDepthExceeded` | 5.6.1, point 8: a node whose path would have more than `ns.path.depth_max` components | the loop error (Q6) |
   | `LocationUnauthenticated` | 5.6.2, point 10: a request under a credential, and no VL lookup with authentication available | `SecurityFloor` (C46, point 1: a permission error to applications, with the cause in the side channel) |
   | `SysnameNoMatch` | 5.6.5, point 3, or an empty list; or step 1 of 5.6.3, point 3 | `not found` |
   | `HomeCellUnset` | 5.6.5, point 7; or step 1 of 5.6.3, point 3 | `not found` |

   **Which error** `[OWN]`. `MountCycle` means that a mount point came
   twice; a link that came twice, or too many link hops, is
   `LinkHopsExceeded`. When a held
   node is proven, a crossing that gives another root is `AnchorMismatch`,
   and an edge that is gone or changed, a substitution that no longer
   matches included, is `NodeUnproven`; a lookup of a name keeps its own
   not-found errors. Admission errors come in the order of 5.6.2, point 3
   (`CellRefused`, then `TokenRequired`, then `ProtectionMixed`), and a
   right that is denied keeps `access`.
   Errors of the calls made and of the contract pass through unless this
   table names another.

2. **Fail closed.** A refused or failed crossing serves nothing from the
   volume it would have entered, and no binding or lookup result of the
   failed resolution is kept (5.6.1, point 5). Evidence that was valid by
   itself, invalidations that are owed and the discovery service's own cache
   keep their effects. The mount point itself stays a directory entry whose
   crossing fails; it is never shown as a link, a file or an empty directory
   (C46, point 4).
3. **No panic** is reachable from any target, chain or list (coding
   standards rule 1).
4. **Who is shown the cause.** The side channel records a failure's cause
   for a credential context (O35, point 1), and a user is shown the records
   of their own contexts (O16, points 1 and 3). A refusal by a cell's
   admission (5.6.2, point 3) is shown so where the caller has a context
   for that cell (N6, point 4). A request that concerns no cell, such as an
   operation on the dynamic root, has none, and for some refusals of a cell
   none can exist. This page adds no rule for them: such a record is in the
   administrator's projection only, as ADR 0012, "Not decided here",
   leaves it (Q22).

## 8. Security

Who can send or change what this specification reads: the fileserver
that holds a mount point; any client user who may create mount points or
links in a directory (the server's ACL decides); the cell's VL servers;
and, because M2a runs over the null class, anyone on the path (N5,
point 2; ADR 0004, A13 and O23). The system-name list and the home cell
come from the configuration, which only the administrator writes.

| Threat | What stops it |
|---|---|
| Exhausting memory with a long target | `ns.mount.target_max`, checked on the planning record before a fetch and again on the reply (5.4, point 2) |
| A mount-point cycle, or a chain deep enough to exhaust the node table or the stack | the depth and repeat checks before any fetch (5.6.1, point 1); a chain is read from at most 32 records, and a path has at most `ns.path.depth_max` components (5.6.1, points 4 and 8); resolution is iterative per crossing, never recursive across crossings `[OWN]` |
| A user who may create symbolic links making a "mount point" from link text | classification by the server's marker only, on the plan and on the reply, never by content (5.4, point 1) |
| A target that smuggles a path, a second separator, a substitution or an encoded octet | the grammar refuses `/`, a second `:`, `#`, `%` and `@` in a base name, every control and non-ASCII octet, and every form it does not name (5.4) |
| A target naming any cell, to make the client send DNS queries for chosen names | one discovery per crossing and `ns.cell_discovery.per_request_max` per request, through the negative cache, only where discovery is enabled (5.6.2, points 7 and 11). A residual stays: a fileserver can make a client look up a name once per negative-cache lifetime, as a user typing a path can |
| A chain of targets that makes one request send many calls | the bounds of 5.6.2, point 11, and the request's deadline |
| Directory entries that form a loop, or give one directory two parents, to pin nodes for ever or to misdirect `..` | a loop is refused before a node is made; a second place is a second node with its own one parent, so `..` is the place the request came through; records name only earlier records, so none keeps another for ever (5.6.4, point 2; 5.6.1, point 8) |
| One cell's identity or tokens used in another cell | a layer's capability names the caller only; the core derives the authority for each cell after that cell's admission rules, and a store of private state refuses an authority whose cell, context or generation is not the entry's (5.6.2, point 3) |
| A right lost, or an object changed, while a reply is on its way | the reply depends at submission on every entry it read, and is compared and claimed in one step (5.6.2, point 6) |
| A node made by one user's walk used by another who may not walk there | every request by node walks the path with the caller's own rights and stops at the directory that denies it (5.6.2, point 9) |
| A change of a volume's root missing the mount points that show it | presentations (5.6.2, point 6) |
| A token installed while a request waits, so that it ends under another identity | the request keeps the selection it began with, or ends as stale: the selection revision (5.6.2, point 3) |
| A mount point changed between an open and a read | the open binds the root, the rights and the incarnation (5.6.4, point 3); without a credential no open is served (Q15) |
| A server naming a directory of its choice as a volume's root | no byte a peer controls establishes the root (5.1, point 6) |
| Steering a path to the read/write version, or a backup, against the administrator's layout | the selection follows the target's own marks, the containing version and only the VL entry's read-only id (5.6.2); a VL entry that contradicts itself is refused before it is cached or compared (5.6.2, point 4); one that hides every read-only site makes the read-only path fail, never fall back to the read/write version (5.6.2, point 5); a version id of 0 is refused on every row (5.6.2, point 4). A forged target or VL entry under the null class can still choose the volume for that one unauthenticated request: the null class's residual (N5; O23; A13) |
| Unauthenticated location or target data steering an authenticated path | kept entries rest only on inputs obtained with authentication under the caller's context for each input's own cell, and a request under a credential uses only those (5.6.2, point 9; C19, point 1); without an authenticated VL lookup the crossing fails closed with `LocationUnauthenticated` (5.6.2, point 10); a context without a credential keeps no target, VL entry, binding, version choice or data beyond the request (C20, point 1); only the node table's records and presentations outlive it, and they carry no trust, version or binding (5.6.2, point 9). Every request by node proves each edge of its path by the caller's own results, else `NodeUnproven`, and each crossing must give the root in the node's record, else `AnchorMismatch` (5.6.2, point 9); a request that has used a cell where the caller has no credential enters no cell where they have one, by any step the client itself resolves: `ProtectionMixed` (5.6.2, point 3); a name that only such data made known is not listed, so it changes nothing that `@sys` selects (5.6.3, point 5) |
| A logged-in user led by a mount point into a cell where what they read is not authenticated | not stopped: ADR 0012, decision 5, point 2 allows the path, and states the residual. An ordinary program is not told. Nothing read there enters the cache of a context with a credential or chooses anything in a cell where the caller has one (5.6.2, point 3). A site that does not accept it refuses the unauthenticated cell in its configuration |
| A link in a cell without a login that sends a program, on Linux and macOS, to a place of the link's choice in a cell where the user has a credential | not stopped: the kernel follows the link and sends a new request, which the core cannot tell from the user's own (ADR 0012, decision 5, point 6, and its second residual). What happens there is authenticated and done with the user's own rights. The same site setting applies |
| A program that takes the client's yes on `/afs` or on a cell's entry for a right in the cell | the answer is not a grant: it mints and opens nothing, and the cell's own admission and grants decide every use behind the entry (5.6.3, point 4) |
| A handle on `/afs` passed to another process, used to reach a cell or kept past its opener | it lists `/afs` and allows nothing else, in any process, and ends with its opener (5.6.3, point 6) |
| A cached target outliving the mount point's change or the reader's right | the decoded target is that object's cached data, used only under the reader's current grant at that data version; a callback break, a new data version, an incarnation change or a revoked right ends it (5.6.2, points 8 and 9) |
| Links that climb with `..` and re-cross mount points to multiply work (SMB) | one visited set for each attempt of a request, refusing any repeated mount point or link, and capping total crossings and hops (5.6.1, point 7) |
| Silently serving a read/write volume when the read-only sites fail | no silent change of version (5.6.2, point 5) |
| One context's resolution used for another | resolution is per context: the binding from a mount-point node to a root, with the version it chose, is a private entry; a node found inside holds the root it was found in, so another resolution gives another node; a crossing uses only its own context's containing version (5.6.2, points 6 and 9; C11, point 9) |
| A `@sys` list or entry used to multiply work | at most `ns.sysname.count_max` in-memory lookups in one decoded directory, no extra calls (5.6.5, point 4); no recursion (5.6.5, point 6) |
| A literal `@sys` entry placed to capture lookups | substitution always runs; the literal entry is reached only from a listing (5.6.5, point 5) |
| A stale `@sys` result after the administrator changes the list | never cached under `@sys`, and the layers do not cache it (5.6.5, point 9) |
| Terminal escapes in a target shown by a diagnostic | a target is shown only with every octet outside 0x21 to 0x7E escaped, as [vl-fs-read.md](vl-fs-read.md), 5.4, point 14 escapes server text; a decoded target holds none (5.4, point 4) |
| A target that fails to decode, shown as something else | a failed mount point is never a link, a file or an empty directory (section 7, point 2) |
| Crashing the daemon | no panics, checked arithmetic (section 6); the fuzz target (10.4) |

## 9. How the invariants are kept

| Invariant (section 1) | Kept by | Test that fails if it is broken |
|---|---|---|
| Constraint 4 | 5.2; 5.4; section 6; section 7, point 3 | the fuzz target (10.4); the reject corpus (10.3) |
| C6, points 1 and 4 | every point labelled; the marker, the terminator, the root file id and the default list MISSING until captures (5.1; 5.4, points 1 and 3; 5.6.5, point 10) | review of this specification (section 14); no decoder for a MISSING layout merges (README, "Labelling claims", point 4) |
| C8, point 1, with ADR 0012, decision 1, points 1 and 2 | 5.6.2, point 3 | N11, N21, R6 (10.5) |
| C11, point 1 | 5.6.1, points 1, 4 and 8; 5.6.2, point 6; 5.6.3, point 5 | N3, N4, N6, N22, R4 (10.5) |
| C11, point 3 | 5.6.4, point 2; 5.6.1, point 8; 5.6.2, point 6 | N4, N5, N14, N17, N18, N20, N24 (10.5) |
| C11, point 5 | 5.6.2, points 2, 4 and 6 | V1, V2, V14 (10.5) |
| C11, point 8 | 5.6.1 | D1 to D5 (10.5) |
| C11, point 9 | 5.6.2, points 6 and 9 | N1, N6, N9, N19 (10.5) |
| C11, point 10 | 5.6.1, point 8 | N4, N30 (10.5) |
| C12, points 1 and 2 | 5.6.3; 5.6.4, point 3 | R1, R2 (10.5) |
| C12, point 3 | 5.6.2, point 7; 5.6.3 | V9, V12, V15, R9 (10.5) |
| C13, point 1 | 5.6.4, point 3, under a credential; without one no open is served (Q15); for the dynamic root, ADR 0012, decision 2 below | N15, N33 (10.5) |
| C16, point 3 | 5.6.2, point 6, with the contract ([vfs-contract.md](vfs-contract.md), 5.9) | N12, N20, N21, N22, N25, N27 (10.5) |
| C18, point 1 | 5.6.2, points 3 and 9; 5.6.4, point 2 | N1, N2, N7, N9, N10, N13, N14, N16, N19, N28, R6 (10.5) |
| C18, points 2 and 3 | 5.6.2, points 3 and 9 | N11, N34 (10.5) |
| C19, point 1, as ADR 0012, decision 5 reads it | 5.6.2, points 3, 9 and 10 | N2, N8, N9, N11, N14, N19, N35 (10.5) |
| C20, point 1 | 5.6.2, point 9; for a handle, no open is served (Q15) | N2, N10 (10.5) |
| C22, point 2, with ADR 0012, decision 4 | 5.6.2, point 8 | N16 (10.5) |
| C22, point 6 | 5.6.2, points 8 and 9; 5.6.4, point 3; 5.6.5, point 4 | N7, N19, N32, R2, Y5 (10.5) |
| C39, point 4 | 5.6.2, point 6, "One step compares and claims"; 5.8, "What no lock orders" | N12, N27 (10.5); the lock-order check of the simulator ([seams-and-scheduling.md](seams-and-scheduling.md), 5.3, point 5) |
| C40, point 3 | 5.6.2, point 3 | N11, N21, R6 (10.5) |
| C46, point 4 | 5.6.4, point 4; section 7, point 2 | T1 to T11 (10.3); F1 to F4 (10.5) |
| L32, point 1 | 5.7; 5.6.4, point 3 | R2 (10.5) |
| L32, point 3 | 5.6.1, points 1 and 7 | D1 to D5 (10.5); L1 (10.5, SMB, later) |
| L32, point 4 | 5.6.3, point 4 | R1, R5, N15 (10.5) |
| L34, point 4 | 5.6.3, points 1 and 3; 5.6.5 | R3, Y1 to Y10, N29, R8 (10.5) |
| N28, point 4, with ADR 0012, decision 3 | 5.6.3, point 4 | R1, R5, R10 (10.5) |
| ADR 0012, decision 1, points 3 to 5 | 5.6.2, points 3 and 9 | N21, N34, R6 (10.5) |
| ADR 0012, decision 2 | 5.6.3, point 6; 5.6.2, point 6 | R7, N27 (10.5) |
| ADR 0012, decision 3 | 5.6.3, point 4 | R1, R5, R10 (10.5) |
| ADR 0012, decision 4 | 5.6.2, point 8 | N16 (10.5) |
| ADR 0012, decision 5, points 1 to 3 and 5 | 5.6.2, point 3; 5.6.3, point 5 | N11, N35, Y11, R5 (10.5) |
| ADR 0012, decision 5, point 4 | 5.6.2, point 9 | N19, N36, N37 (10.5) |
| ADR 0012, decision 5, point 6 | section 8, the two residuals | N35's last run (10.5) |
| ADR 0012, "Not decided here" | 5.6.4, point 3; section 7, point 4 | N33 (10.5) |
| The owner's depth bound | 5.6.1, points 1 and 2; 5.2 | D1, D2 (10.5) |

## 10. Tests

Paths: `crates/ironafs-proto/tests/it/mount_target.rs` for the decoder
(5.4); `crates/ironafs-cache/tests/it/namespace.rs` for crossing,
selection, the dynamic root and substitution, run against the simulator's
VL and fileserver models (#96) where a case needs replies (coding
standards rules 15 and 20).

### 10.1 Golden vectors

None yet. A golden target needs the stored bytes, which are MISSING
(5.1, Q1). The capture-backed revision adds, per form (regular,
read/write, cellular, each suffix), the target bytes reduced from the
lab's captures with synthetic cell and volume names, each with its
fixture provenance (venue, server release, date, scenario id)
([README](README.md), "Test vectors and fuzz targets", point 1).

### 10.2 Round-trip properties

Not applicable in M2a: there is no encoder (5.5). The test-only builder
and the decoder agree on every form 5.4 accepts (B1, a property test over
generated type marks, cell names, base names and suffixes); it is a
regression test, not evidence of interoperability.

### 10.3 Reject corpus

Each target must fail with `MountTargetInvalid` and the reason, at the
point named. Bytes are written in the printed form; once Q1 names the
terminator, each case carries it unless the case is about it.

| Case | Target | Reason | Section |
|---|---|---|---|
| T1 | 513 bytes of a valid form padded with a long base name | too long; no fetch when the planning record shows 513 | 5.4, point 2 |
| T2 | zero stored bytes, with no terminator added | empty | 5.4, point 2 |
| T3 | `#vol` with an octet 0x00, 0x0A, 0x1B, 0x20, 0x7F or 0xC3 inside, before the terminator | control or non-ASCII octet | 5.4, point 4 |
| T4 | a valid form without the terminator, or with a wrong octet in its place (terminator); the terminator alone (empty) | terminator, empty (after Q1) | 5.4, point 3 |
| T5 | `$vol`, `vol`, `!vol` | unknown type | 5.4, point 5 |
| T6 | `#:vol`, `#cell:`, `#a:b:c` | separator | 5.4, point 6 |
| T7 | `#a/b`, `#a#b`, `#a%b`, `#@sys` | volume name | 5.4, point 7 |
| T8 | `#` followed by a 65-byte base name; `#.readonly` (empty base) | volume name | 5.4, point 7 |
| T9 | `#v.readonly.readonly`, `#v.backup.readonly` | volume name (suffix in base) | 5.4, point 7 |
| T10 | `#536870913`, `%12` | numeric (until Q1) | 5.4, point 7 |
| T11 | `#a/b:vol`, `#a@b:vol`, `#a%b:vol`, a 254-byte cell part (decoder); `#Bad..Cell:vol`, `#-cell:vol`, any other name the constructor of [config-syntax.md](config-syntax.md), 5.7, refuses (caller) | cell name | 5.4, points 8 and 9 |

Accepted forms, each decoded to the stated parts (A-cases): `#vol`
(regular, no cell, base `vol`, no suffix); `%vol` (read/write);
`#cell.example:vol.readonly` (regular, cell part, base `vol`, RO
suffix); `#vol.backup` (BK suffix); a 64-byte base name; a target of 328
bytes with a 253-character cell name (after Q1, plus its terminator).

### 10.4 Fuzz target

`ironafs-proto_mount_target` in the top-level `fuzz/` crate (coding
standards rule 20) decodes arbitrary bytes as a target and asserts: no
panic; no allocation beyond the target's length; every accepted target
has a type mark, a base name of 1 to `vl.name_max` bytes of the allowed
octets, at most one cell part, and at most one suffix; and the test-only
builder rebuilds the accepted input exactly. Its row in
`fuzz/decoders.tsv` bounds the input at 513 bytes, one above
`ns.mount.target_max`, so the length check is reached.

### 10.5 Acceptance cases

Each case: the start state, the events, the result that must be seen.
Unless a case says otherwise, the simulator serves a cell whose volumes
are named `v0` to `v40`, each replicated or not as the case says, and
one context does the lookups. A case that opens or lists inside a cell does
so with a credential there, in the simulator's authenticated test profile:
without one the open is refused (N33). A case that says "by node" sends
a caller operation that names a node the layer already holds, with no lookup
before it in that request. Two more things hold unless a case says otherwise.
A mount point with a regular target and no suffix stands in a read-only
containing version (row S5), so that the version it reaches depends on the
VL entry. And the simulator's caches keep every entry they may keep, use it
while it is usable, and evict nothing: 5.6.2, point 9 lets a context use its
kept entry and does not oblige it to, so a case that counts calls needs this.
Where a case says that records are gone, the node table has first been asked
to remove what nothing holds (5.6.1, point 8).

**Depth and cycles (C11, point 8; the owner's bound):**

- **D1 crossing 32 is allowed.** A cell root (`root.cell`) holding mount
  point `m1` to `v1`, whose root holds `m2` to `v2`, and so on to `m32`
  to `v32`. A lookup of a file in `v32`'s root succeeds; its node's
  depth is 32 and its chain is `m1` to `m32` in order.
- **D2 crossing 33 is refused.** As D1, with `v32`'s root holding `m33`
  to `v33`. A lookup of `m33` succeeds. A lookup inside `m33`, and an
  open of it, fail with `MountDepthExceeded`, and no call at all is sent
  for them, not for `m33` and not for a mount point above it.
- **D3 a repeat is refused.** No volume is replicated. `root.cell`'s
  root holds `m1` to `v1`; `v1`'s root holds `m2` naming `root.cell`. The
  path `m1/m2` enters `root.cell` again at depth 2. A lookup of the second
  `m1` succeeds and does not cross it; a lookup of `f` inside it fails with
  `MountCycle`, with no target fetch and no VL lookup for that crossing.
- **D4 a self-mount.** `v1`'s root holds `m` naming `v1`. `m` is
  crossed once; a lookup of `f` in `m/m` fails with `MountCycle`, with no
  target fetch and no VL lookup for that crossing.
- **D5 the order of the two tests.** A chain of 31 distinct mount points
  to depth 31, then a lookup inside a mount point equal to the first:
  `MountCycle`. The same after 32 distinct mount points, at depth 32:
  `MountDepthExceeded`, because the depth test runs first (5.6.1, point
  1).
- **D6 the dynamic root does not count.** `/afs/<cell>` and
  `/afs/.<cell>` both give depth 0, and D1's 32 crossings hold below
  either.

**Selection (5.6.2):**

- **V1 suffix wins.** A regular target `#v1.readonly` in a read/write
  volume reaches `v1`'s RO id; `#v1.backup` reaches its BK id; with no
  RO version, `#v1.readonly` fails with `VersionAbsent` and never reads
  RW.
- **V2 read-only path.** In an RO containing version, `#v1` reaches RO
  when `v1` is replicated and RW when it is not.
- **V3 read/write path.** In an RW containing version, `#v1` reaches RW
  even when `v1` is replicated.
- **V4 read/write mount point.** `%v1` in an RO containing version
  reaches RW.
- **V5 cellular.** `#othercell:v1` in an RW containing version reaches
  RO when replicated; `#owncell:v1` does the same (row S4).
- **V6 backup containing version.** `#v1` in a BK containing version
  follows row S7.
- **V7 no silent change.** `v1` replicated, every RO site answering code
  103 then failing, and the VL entry asked again after 103 naming the same
  sites: the crossing fails with `offline`; no RW fetch is sent.
- **V8 the base name is asked.** `#v1.readonly` sends
  `vl.get_entry_by_name` for `v1`; an entry for `v2` is
  `VlEntryMismatch`, and nothing is entered.
- **V10 version id 0 on every row.** A VL entry whose read/write id is
  0: `%v1` (S3), `#v1` in an RW containing version (S6), `#v1` in an RO
  containing version with read-only id 0 (S5, which chooses RW), and
  `/afs/.<cell>` on such a `root.cell` each fail with `VersionAbsent`;
  no file-service request names volume 0, and no node is made.
- **V11 hidden read-only sites.** `v1` with a read-only id and every
  read-only site excluded by the site filter (unknown flag bit, not
  released): `#v1` in an RO containing version fails with `offline`; no
  read/write fetch is sent.
- **V9 unknown cell.** `#unknown.example:v1`, a name no configuration
  holds, with discovery off: fails with `not found`, no DNS query. A
  cell that is configured with no servers and with discovery off, and
  one configured under a one-label name with no servers: each is listed,
  and entering it fails with `unreachable`, never `not found`. Back to
  the unlisted name, with discovery on and a conclusive "not a cell"
  answer with a lifetime above zero: the queries of one discovery, and a
  second lookup inside that lifetime is answered by the negative cache.
- **V12 failed discovery.** As V9 with discovery on, and the query times
  out: the crossing fails with `timed out`, never `not found`, and the
  negative cache stays empty.
- **V13 discoveries are bounded.** Thirty-two nested mount points, each
  naming another cell that only discovery finds: a request that crosses them
  all starts at most 33 discoveries, the cell root's own included, and a
  33rd crossing starts none (D2). On SMB, later and with L1, if its own
  limits let a request get that far (5.2, `ns.link.hops_max`; 5.6.2, point
  11), the caller having a credential in each of the cells, so that every
  link's text is read with authentication (5.6.3, point 5): 32 mount
  points and 32 links in turn, the links
  through `/afs`, leading to at least 34 cells that have no configured
  servers and were not seen before, each discovery succeeding: the 34th
  is not started, and the request fails with `CellDiscoveryLimit`.
- **V14 an entry that contradicts itself.** `#v1` in an RO containing
  version, with an entry whose read/write and read-only ids are both 41:
  `VlEntryInconsistent`, and no file-service call. The same, once
  [vl-fs-read.md](vl-fs-read.md)'s Q8 is settled, for a read-only id of 0
  and a site recorded as serving the read-only version. An authenticated
  context that holds a good entry for `v1` then asks again and gets the bad
  one: that request fails, the good entry stays in the location cache, the
  volume's incarnation record is unchanged, and the next crossing uses the
  good entry.
- **V15 a name is not a route.** A cell found only by DNS, with a lifetime
  of one second; the layer keeps its entry node. After the lifetime, and
  again after a network change, a lookup inside the entry node and a
  crossing into the cell each discover again; with DNS silent they fail with
  `timed out`, and the old server gets no call.

**Nodes and contexts (C11, C18, C20):**

- **N1 per context.** A mount point with the target `#v1`, regular and
  with no version suffix. Two authenticated contexts get VL entries for
  `v1` that differ: one names a read-only id x beside the read/write id
  y, x and y distinct, the other only y. So one reaches volume x and the
  other volume y: one mount point gives one
  mount-point node, each context's own binding holds its own root and
  version, and a file `f` found inside gives two nodes, whose keys hold
  different objects and different roots.
- **N2 nothing kept without a credential.** An anonymous context crosses
  `m1` twice: two target fetches and two VL lookups; an authenticated
  test context crosses it twice: one of each, while its entries stay
  usable.
- **N3 two paths, two nodes, two identities.** `v1` mounted by `m1` in
  `root.cell` and by `m2` in `v2`: a file `f` in its root has two nodes,
  with parents `m1` and `m2`; the chain above the first holds `m1`, the
  chain above the second holds `m2`, and neither is a repeat (5.6.1,
  point 3). One mount point reached by two paths (`m1` reached again below
  `v2` through another mount point to `root.cell`) has one identity, and
  crossing it a second time in one chain is `MountCycle` (D3).
- **N4 ancestors stay.** At depth 20, the status and data of every directory
  and mount point above are evicted, every binding above has expired, and
  the OS has forgotten every node but one file in the depth-20 volume: the
  records of its ancestors stay in the table (5.6.1, point 8). With the path
  `/afs/<cell>/m1/…/m20/f` (no other directories), that is exactly 23
  records: the dynamic root, the entry node, 20 mount-point nodes and the
  file, n + 1 for n = 22 components. The 22 below the dynamic root stay
  charged to the account that made them, also once the layer has forgotten
  the 20 mount-point nodes. `..` from that file walks back to `/afs` without
  a server's `..` entry. A request on the file, in either kind of context,
  obtains each edge and each crossing again by its own calls and succeeds;
  with `m3`'s target changed on the server to one that resolves to another
  root, it fails with `AnchorMismatch`. Extended to depth 32, a lookup
  inside a 33rd mount point is refused with no call sent, not even for an
  ancestor. Once the file is unpinned and forgotten, every record but the
  dynamic root can be removed.
- **N5 `..`.** With `m1` in `root.cell`'s root directory, mounting
  `v1`: `/afs/<cell>/m1/..` is the `/afs/<cell>` entry node; `m1/f/..`,
  for a file `f` in `v1`'s root directory, is `m1`'s mount-point node,
  also when the root's own `..` entry names the root itself (12.1); a
  directory `d` below `v1`'s root gives `d/f/..` = `d`; `/afs/<cell>/..`
  is `/afs`; a directory object whose `..` entry names another vnode
  changes none of these answers.
- **N6 one node id per path.** A lookup of `m1` returns the same node id
  before the crossing, after it, and in a second context whose crossing
  reached another volume; the two contexts list different contents
  under it (C11, point 9).
- **N7 cached target lifetime.** An authenticated test context crosses
  `m1`, then: a callback break on `m1`'s object makes the next step fetch
  the target again; an ACL change that removes the right the target read
  needs makes the next step fail with `access`; an incarnation change of
  the volume that holds `m1`, with the object's data version unchanged,
  makes the next step fetch the target again; a lookup grant lost on
  the directory holding `m1` makes the step fail before the target is
  used, and so does a request by node on a file below `m1`; `#v1` and
  `%v1` mount points in one directory each keep their own binding.
- **N8 no unauthenticated input on an authenticated path.** In the
  simulator, an authenticated context whose VL lookup can be made only
  without authentication: a lookup inside `/afs/<cell>` and a crossing
  of `m1` each fail with `LocationUnauthenticated`, reported as
  `SecurityFloor`; no null-class VL lookup is sent for that request,
  nothing is kept, and the same context with an authenticated VL model
  succeeds (5.6.2, point 10; C19, point 1).
- **N9 another context's record proves nothing.** `v1` is replicated, with
  read-only id x. An anonymous context crosses mount point `m` (target
  `#v1`) and receives a forged VL entry naming x as its read/write id and no
  read-only id, so its crossing chooses RW for volume x. An authenticated
  context crosses the same `m` with an authenticated entry and chooses RO
  for x. The authenticated context then crosses `#subvol` in `v1`, with
  `subvol` replicated: it reaches `subvol`'s RO version (its own containing
  version, row S5), never RW, in either order of the two crossings. Then
  with `v1`'s read-only id x and read/write id y distinct: the anonymous
  context's forged entry (read/write id y, no read-only id) enters volume y,
  and the OS keeps the node of a directory `d` there. The authenticated
  context's request on that node resolves `m` itself, to volume x:
  `AnchorMismatch`, before anything in `d` is asked, and no private entry of
  the authenticated context (no target, VL entry, binding, grant or data) is
  kept in volume y. The same holds when the forged entry names another
  volume z of the cell. Last, in the right volume: `v1`'s root holds `d`
  naming directory (11,1), and a forged reply to the anonymous context has
  `d` name (13,1), a directory that does exist in `v1`, making the node
  (root of `v1`, `d`, (13,1)). The authenticated context, with grants on
  both, sends a request on that node: its own lookup of `d` gives (11,1):
  `NodeUnproven`, and the only calls sent are its own authenticated ones for
  that lookup. Its own lookup of `d` returns another node, for (11,1). The
  same when the forged entry names a real mount point instead of `d`. Then
  with a second name: `v1`'s root also holds `e`, which truly names (13,1),
  and the authenticated context has looked up `e`: that is a third node,
  (root of `v1`, `e`, (13,1)). A request on it succeeds; a request on the
  forged node for `d` still fails with `NodeUnproven`.
- **N10 no version kept across anonymous requests.** An anonymous
  context crosses `m` (target `#v1`) (request 1) and the OS keeps a
  subdirectory `d` of `v1`. Request 2 crosses `#subvol` in `d`: it
  fetches `m`'s target and asks the VL service for `v1` again before it
  chooses `subvol`'s version; nothing from request 1 decides it (C20,
  point 1). With `v1`'s read-only id x and read/write id y distinct, and
  request 1's forged entry having entered volume y: request 2 resolves
  `m` to volume x, and its request on `d` fails with `AnchorMismatch`.
- **N11 two cells, two identities.** A caller is A in `a.example` and B in
  `b.example`, and crosses `#b.example:v`. The target is read as A; the VL
  lookup and the root of `v` are asked as B; no call to `b.example` carries
  A. The layer presented one capability, for the caller. With A alone
  unable to read `v`, the crossing still succeeds. A private store asked
  with A's authority for an entry of `b.example` refuses, and so does one
  asked with the authority of another user, or of an older generation of
  B, for B's entry. With no token for `b.example` and its marker set, the
  crossing fails with `TokenRequired` and nothing is sent to `b.example`.
  Paths between a cell with a credential and one without are N35's.
- **N12 a break before submission.** A reply to a lookup of `f` through
  `m` is ready. Before it is submitted, a break is recorded on `v1`'s
  root; then, in further runs, on the directory that holds `m`, on `m`,
  and on a directory above them on the path. The reply is never
  delivered. In a last run the break is recorded after the reply was
  claimed: the reply is delivered, and the break's invalidation follows it.
- **N13 a target that may not be kept.** The volume that holds `m` stays
  marked as being released. The site answers `#v1`, then `#v2` at the same
  data version. An authenticated context looks up `m`, and then, in a
  second request, a name inside it; the pair is run twice. The second
  request of each pair proves `m` again by its own lookup and reads the
  target itself: the first pair reaches `v1`, the second `v2`. After each
  request the context holds no lookup result, target or binding for `m`.
- **N14 directory loops.** `v1`'s root names A as `a`, A names B as `b`, and
  B names A as `back`: the lookup of `back` fails with `DirectoryCycle`, and
  `a/b/..` is A. An entry in A that names `v1`'s root fails the same way. If
  the root also names B directly, both names are looked up, in either order,
  and give two nodes for B, with parents A and the mount-point node. After
  every hold is released and the table has removed what nothing holds,
  none of these directory records stays. Then across
  contexts: one context's reply places directory D under P1, and the layer
  keeps a file below D. A second context's own lookup finds `d` in P2 naming
  D: it succeeds, gives another node, and its `d/..` is P2. The same whether
  the first context is anonymous or authenticated.
- **N15 open binds.** An authenticated context opens `m` while it names
  `v1`; then `m` is changed to `v2`. While `v1`'s root, the rights and the
  incarnation stay valid, a read on the handle lists `v1`; once the
  context's entry for the target is no longer usable, a new open lists
  `v2`. In a second run, `v1` is restored and the context has recorded the
  incarnation change: a read on the old handle fails with `stale`, also
  before the change's event is handled. In a
  third, the evidence record of `v1` is evicted after the open observed it
  and before the open is submitted: the open is not delivered with that
  observation, and no handle exists without a holder on the record its
  reply observed. Both first runs again for an open of
  `/afs/<cell>`; there no target is read, so the VL
  service's answer for `root.cell` is what changes, and the kept VL entry
  what must no longer be usable.
- **N16 undecided rights.** The evaluator cannot decide the target read, and
  the server returns the target: the crossing succeeds for that request, and
  the next one fetches again; no target, binding or lookup result computed
  from it is kept. With the read denied, no fetch is sent. An authenticated
  context whose lookup right on a directory stays undecided looks up `d`
  there, and in a second request gets its attributes by node: both succeed,
  each with its own fresh fetch of the directory, and no evidence for `d`
  is kept. With the read right on a file undecided, and with the right to
  list a directory undecided, an open of either fails with `access`, and
  no handle exists. Once that right is granted the open succeeds, also
  while the lookup right on a directory of its path stays undecided: the
  open then makes its own fetch of that directory, and fails if the server
  refuses the fetch. A lookup under an undecided right is answered from
  its own fetch each time, also where the request then waits for the next
  step's reply. If a break of that directory is recorded during the wait,
  while the reply can still be stopped, the reply is not delivered.
- **N17 a rename on the server under an open handle.** An authenticated
  context opens directory D as `P1/d`. The server renames D to `P2/d`. The
  same context's lookup of `P2/d` succeeds and gives a new node, whose `..`
  is P2. The handle stays open and reads on. Before the break on `P1` is
  recorded, while the context's entry for `P1` is still usable, a request
  by node on the old node succeeds.
  Once the break on `P1` is recorded and the context's next read of `P1`
  no longer finds `d`, it fails with `NodeUnproven`.
- **N18 opposite orders.** Under one mount point, one context's replies
  give `P/Q` and another's give `Q/P`, for the same two directory objects.
  Four nodes exist, each with one parent, and neither context was refused.
  After the layer forgets them all, in any order, and the table has
  removed what nothing holds, only the dynamic root and what else was
  held before stays.
- **N19 a path the caller cannot walk.** `private` denies everyone but
  user Z the lookup right; `private/sub` allows anyone. Z walks to
  `private/sub/f`. A context without a credential then sends a request by
  node on `sub`, and one on `f`: each fails with `access` at `private`,
  and no call names `sub` or `f`. The same for a second authenticated user
  without the right.
- **N20 a change of a root reaches its mount points.** An authenticated
  context has listed `v1` through `m1` and through `m2`, and the layer holds
  both nodes. A break names `v1`'s root: both nodes are gated and purged in
  that binding. The same for a whole-volume break of `v1`, for the cell's
  entry node when `v1` is `root.cell`, and after the context's bindings have
  expired. In a fresh run, with both shown and no handle open: a purge of
  `m1` alone that covers its attributes and all its entries, queued as in
  N26, fails, and `m1` answers `stale` while a request through `m2` is not
  affected; the purge is offered again and acknowledged, and a new break of
  the root then finds only `m2`. A listing through `m1` after that is
  reached again.
- **N21 a request keeps its identity.** A request by caller U is fenced on
  its first attempt. Before the second, a token for another identity is
  installed for U in that cell: the request ends with `stale`, and U's next
  request runs under the new identity. The same when the token is the
  first U ever had for the cell and arrives while the request is queued.
  A read on a handle U opened in another cell is not affected. A request
  of U that begins after the change uses the new selection. Further runs,
  each ending the request with `stale`: the change comes after the
  request's last read of the cell and before its submission; the change
  is a marker set for the cell; the change is a reload that refuses a
  cell, also one the request does not use. A lookup on `/afs` that uses
  no cell is not ended by any of them. With S2, the change falls between
  two calls of a layer for one request: the second call ends as stale.
- **N22 one node for one resolution.** Two first lookups of one name run
  at once: both replies carry the same node id, and one record exists. A
  lookup whose reply loses its claim to the deadline leaves no record, no
  reference and no charge. Two lookups inside `m` are claimed, and the
  write of the first then fails, known not to have been delivered: its
  reference is given back, the node the second returned stays, and a
  later break of the root still reaches `m`. In a second run the first
  write's delivery is uncertain: both references stay until the binding
  has accounted for them, or is gone.
- **N23 what a walk costs.** A context without a credential sends a
  request by node on a file at `/afs/<cell>/m/d/f`, cold: one VL lookup
  for the cell root and one for `m`'s volume, one target read, one
  directory read for each of the three directories consulted, one status
  for each of the two roots entered and one for each of `m`, `d` and `f`;
  besides these, only the address and discovery calls 5.6.2, point 11
  allows. A path of 256 components below `/afs` is refused with
  `PathDepthExceeded` at the lookup that would make its last node. After
  a network change fences a request that used 33 discoveries, its next
  attempt needs one more, starts none and fails with `CellDiscoveryLimit`.
- **N24 a presentation and its handle.** `v1` is shown through `m1` and
  `m2`, and a directory handle is open through `m1`. A purge of `m1` that
  covers its attributes and all its entries is acknowledged, with no
  failure before it: a break of the root still reaches `m1`. Then `m1`
  is retargeted and the layer forgets its lookup reference while the
  handle stays open: a break of the old root still reaches `m1`. In
  separate runs with no handle open, a purge reported as failed, a
  repeated acknowledgement, an older one, and an overflow's
  acknowledgement for a node reported failed under it each leave the
  presentation in place. In a last run the purge is reported as failed
  with the handle open: the handle is revoked (C15, point 6).
- **N25 reservations.** Two first lookups of one name each reserve a
  record and both win their claims: one charge is used, the binding
  holds two references, and no reservation is left. A request that meets
  its deadline while its worker still reads a record leaves the record in
  place until the worker ends, and then no hold and no reservation. The
  same for a request cancelled at that moment.
- **N26 no room for a presentation.** With the account's room used up by
  presentations of `m1` that no handle shows, a request that needs a new
  one causes one purge of `m1`, which the binding acknowledges, and
  succeeds on its next attempt; its first submission has ended before it
  waits. With every presentation of
  `m1` shown by a live handle it fails with `busy`, no purge is queued and
  nothing is published.
- **N27 the last comparison.** A reply is ready. After its last read and
  before its claim, in separate runs: the server's trust is lowered, the
  reply resting on a cached entry older than T that was servable only under
  trust; a grant it used expires; the DNS client's view generation moves,
  the reply having used a discovery or a route from one; a generation it
  used is retired; an entry it read is replaced; an entry it read is
  evicted. The reply is not delivered in any of them. With the trust lowered
  and the entry validated within T, every other value unchanged, it is
  delivered. With three attempts all fenced, the request ends with `stale`.
  At the dynamic root, with the list `[a.example, b.example]` and only
  `b.example` a listed cell: a reply for the kept `/afs/@sys` node is ready
  when another request adds the discovered cell `a.example`, and neither the
  configuration nor the DNS client's view changes. The reply is not
  delivered, and the next attempt ends in `NodeUnproven`. A handle that
  was opened earlier keeps listing from its own list. Last, with
  configured servers, no trust and no grant in play: a directory's right
  is undecided, the caller's own fetch of it has been answered, and the
  network generation moves before the claim. The reply is not delivered.
- **N28 a binding between two cells.** A caller with credentials in
  `a.example` and `b.example` holds a binding across `#b.example:v`. The
  binding of the volume that holds the mount point is replaced, the target
  and the VL entry staying: the next crossing computes the binding again.
  Then the caller's generation in `a.example` alone ends: the binding is
  gone, and no later request uses it.
- **N29 a name that stands for another.** List `[a, b]`; a directory holds
  `b`; a caller looks up `@sys` and the layer keeps the node. The
  directory gains `a`, naming another object, and the caller's earlier
  entry for the directory is no longer usable: a request by node on the
  kept node fails with `NodeUnproven`. With `a` naming the same object as
  `b`, it succeeds. Then the directory stays as it was and the list is
  changed by a reload to `[c]`, which the directory does not hold: the
  request fails with `NodeUnproven`. The same at the dynamic root, for a
  kept `/afs/@sys` entry node, when the list is changed so that it gives
  another cell or none.
- **N30 room in the node table.** A path of exactly 255 components below
  `/afs` is walked and used. An account at its budget, and in a second run
  a full table, refuse the next new record with `busy` and change
  nothing. A `forget` then ends the last hold on a leaf charged to that
  account and at least as large as the new record: it succeeds with no
  room at all, the leaf is removed, and the lookup succeeds after it. In a
  fresh run at the same bound, a `forget` of a node that still has a held
  node below it frees no record, and the lookup fails again.
- **N31 a listing makes no node.** A listing of a directory of 1,000
  entries adds no record to the node table and no reference.
- **N32 attributes of a mount point into another cell.** `m` names
  `#b.example:v`, and the caller holds a usable binding for it.
  `b.example` is then refused by a reload; in further runs its marker is
  set with no token, and the caller's credential there is removed while
  one remains in `a.example`: get attributes on `m` answers with the
  synthesised attributes each time, and sends nothing to `b.example`.
- **N33 no open without a credential.** A cell allows unauthenticated
  access, its marker is not set, and the caller has no credential in it.
  Lookup, get attributes, `access`, `rights` and `read_link` along
  `/afs/<cell>/d/f` are served. `open_directory` on the entry fails with
  `OpenWithoutCredential`, and no packet is sent. `open_directory` on
  `d`, and an `open` of `f` by name and by node, fail the same way after
  the caller's own walk to them and, by name, after `f` was looked up in
  `d`: no grant is asked for the open, nothing is fetched for it, and no
  handle is made. An `open` by name of an entry of `d` that is absent
  fails with `not found`; of one that is a mount point into a refused
  cell, opened as a directory, with that refusal's reason; with `d`
  denying the caller the lookup right, with `access`. An
  `open_directory` on a mount point in a cell where the caller has a
  credential, whose target names this cell, reads the target and then
  fails the same way, with nothing sent to this cell. With the cell
  refused the answer is the refusal's reason, and with its marker set
  `TokenRequired`. With a directory above `d` that denies the caller the
  lookup right, each of these opens below it fails with `access` at that
  directory, as N19 has it, whatever the kept nodes record.
  `open_directory` on `/afs` succeeds for the same caller (R7).
- **N34 a passed handle rests on its opener.** Caller U opens a file in
  `a.example` and passes the handle to a process of caller W, on a binding
  where a handle can be passed on. W's generation in `a.example` changes: a
  read through the handle is served. U's selection changes in `b.example`:
  it is still served. U's generation in `a.example` ends: the read is
  refused in both processes.
- **N35 one direction only.** Cells `a.example`, `b.example` and
  `c.example` allow unauthenticated access, and no marker is set. The
  caller has a credential in `a.example` only. A lookup along
  `/afs/a.example/m1/m2/f`, where `m1` leads into `b.example` and `m2` on
  into `c.example`, is served; the calls to the last two cells are
  unauthenticated, and afterwards the caller's context for `a.example`
  holds no entry made from anything read there. Then each step back into
  `a.example` is tried from inside `b.example`, and each fails with
  `ProtectionMixed` before `a.example` is used for it: a lookup inside a
  mount point `#a.example:v`; a request by node on a file below that mount
  point, which the layer holds from a time when the caller had a
  credential in `b.example` too; and, where the core resolves links itself
  (SMB, later, with L1), a link whose text leads to `/afs/a.example/x`, a
  link that names `/afs/a.example` and is followed below it in a later
  call of the layer for the same request, a link that climbs with `..`
  above `m1`, and a link to `/afs/@cell` with `a.example` the home cell.
  The same paths with a credential in all three cells are served. With
  the marker of `a.example` set and its token gone, the step back fails
  with `TokenRequired`. `/afs/a.example` by its own name works throughout.
  Last, on the FUSE binding, a link in `b.example` whose text is
  `/afs/a.example/x`: the lookup returns the link, the kernel follows it
  with a new request, and that request is served under the caller's
  credential in `a.example` (section 8, the second residual).
- **N36 an ACL command proves its path** (with the specification of the
  `fs` commands). Directory `d` lies in `b.example` and is reached through
  a mount point in `a.example`. Both cells allow unauthenticated access,
  and no marker is set. The caller may administer `d` and may not read or
  look up in it; the incarnation of `d`'s volume is known and does not
  change. The caller holds a metadata-only descriptor of `d` that needed
  no open by the client, found while it had no credential in either cell,
  and then gets a credential in `b.example` only: an ACL command on the
  descriptor fails with `ProtectionMixed`, and `b.example` is not asked.
  With credentials in both cells the command is sent. The same with a
  live handle opened for attributes under both credentials: the command
  is refused once the credential in `a.example` is gone. A command on an
  ordinary descriptor that was passed on still runs with its opener's
  authority.
- **N37 a rename's target is proven for the caller who asks** (M3, on a
  writable mount). A caller has credentials in `a.example` and
  `b.example`, a handle in `b.example`, and the node of a directory `t` of
  the same writable volume, which a path through a mount point in
  `a.example` led to. No link is on that path, and the rights in both
  directories suffice. The credential in `a.example` goes: a rename
  through the handle into `t` fails with `ProtectionMixed`, before `t` is
  used. The same rename succeeds when `t` was found by its own cell's
  name, and by the first path once both credentials are there again. In a
  second run another caller, attested on its own, is passed the handle, on
  a binding where that can be done. It has credentials in both cells
  throughout, and every right the rename needs but one: it may not search
  the part of the path to `t` that lies in `a.example`, which the opener
  may. Its rename into `t` fails with `access`; the opener's succeeds, and
  is undone. Once that search right is given, its own rename succeeds
  too. A rename for which the layer names no caller is refused.

**The dynamic root (C12, L32, L34):**

- **R1 no contact.** A listing of `/afs`, and lookup, get attributes and
  `access` on `/afs/<cell>` and `/afs/.<cell>`, send no packet.
- **R2 unresolved mount point.** Get attributes on `m1` before crossing
  returns a directory's synthesised attributes, with no target fetch and
  no VL lookup for `v1`; opening `m1` crosses it. After an authenticated
  context has crossed `m1`, get attributes returns `v1`'s root attributes
  while its binding, the root's status and its grant are usable; after a
  break of the root, or once the grant has expired, it returns the
  synthesised ones again, and in neither case is a call sent for `v1`. At
  depth 32, lookup and get attributes on a 33rd mount point still answer,
  and so they do on the repeated mount point of D3.
- **R3 both names.** A listing of `/afs` shows `<cell>` and `.<cell>`
  for each cell; `/afs/<cell>` reaches `root.cell` RO when replicated,
  `/afs/.<cell>` reaches its RW version.
- **R4 different nodes.** `/afs/<cell>` and `/afs/.<cell>` on an
  unreplicated `root.cell` reach one volume with two entry nodes: a file
  in its root has two node ids.
- **R5 a refused cell.** The layer keeps `/afs/b.example` and a directory
  inside it; a reload then refuses the cell. Lookup, get attributes and
  `access` without write in the mask still answer on the entry, `access`
  with write fails with `access` as it does for any entry (5.6.3, point
  4), and `@cell` still reaches the entry when it is
  the home cell. With the cell's marker also set and no token, and from a
  mount point in another cell where the caller has a credential: the
  answer is still the refusal's reason, not `TokenRequired` and not
  `ProtectionMixed`. `statistics` on the entry fails with `not supported`,
  as it does on the entry of any cell, entered or not.
  Opening it, a lookup inside it, and a get-attributes or a read on the
  kept directory fail with the refusal's reason. `forget`, `reclaim` and
  `unpin` of the kept directory and of the entry node itself, and
  `release_directory` and `unsubscribe` of a handle opened on it before the
  reload, complete as they always do, and the references are gone. A
  lookup on `/afs` of a name that is not listed and that a refusal covers,
  machine-wide or kept for that one cell from a rejected reload, fails
  with the refusal's reason, and no DNS query is sent. Nothing is sent to
  `b.example`.
- **R6 no state of a cell without its authority.** Caller U's entries for
  `b.example` are warm. A second caller, who shares no context with U,
  looks up a name inside `/afs/b.example` and
  reads none of them: every answer it gets comes from its own calls. A
  private store asked with an authority of `a.example` for a key of
  `b.example` refuses. A lookup of `b.example` in `/afs` and a
  get-attributes on its entry node answer for any caller, with no context
  for `b.example` made.
- **R7 the dynamic root's own handle.** Every configured cell is refused,
  and the caller has no token anywhere. `open_directory` on `/afs`
  succeeds, and a listing through the handle shows both names of every
  listed cell and sends no packet. The entries' display numbers are the
  same in two listings. A cell that is listed after the open does not
  appear through this handle, and its cookies stay good. Passed to a
  process of another caller, the handle lists there too. In either process
  every other handle operation on it fails with `not supported`. On
  another binding the handle is refused. When the opener ends as a
  caller, the handle ends for both processes; when only the other caller
  ends, it goes on.
- **R8 a name that stands for a cell.** Cells `h` and `g` are both
  listed. With home cell `h`, a caller looks up `/afs/@cell` and the layer
  keeps the node. The home cell is changed to `g` by a reload. A request by
  node on the kept node (get attributes included, which contacts no cell),
  or on a node below it, fails with `NodeUnproven`; a new lookup of `@cell`
  reaches `g`'s entry.
- **R9 a discovered cell outlives its answer.** A cell found only by DNS
  has its entry node held. Its answer expires and is evicted: lookup and
  get attributes on the entry still answer, with no query. Once no node
  holds it, its discovery entry is gone and the name has been dropped
  from the list, a lookup of its name discovers again.
- **R10 the client's own answer to `access`.** On `/afs`, on `/afs/<cell>`
  and on `/afs/.<cell>`, also for a refused cell: `access` with an empty
  mask, with read, with execute, and with read and execute succeeds, and
  no packet is sent. With write in the mask, alone or with read, it fails
  with `access`. `rights` on each answers with no rights. None of these
  answers is a grant: an `open_directory` on the entry afterwards still
  passes the cell's admission and needs its own grant. On a mount point
  inside a cell that the caller has crossed, `access` follows the caller's
  grant on the root it leads to: a right the grant holds succeeds, and
  one it does not hold fails with `access`. What it answers before the
  caller has crossed is Q23.

**Substitution (L34, point 4):**

- **Y1 order.** List `[a, b, c]`; a directory holding `b` and `c`:
  `@sys` reaches `b`. Holding only `c`: `c`. Holding none: `not found`.
- **Y2 whole component only.** `bin@sys` and `@sys.old` are looked up as
  they are.
- **Y3 no recursion.** A list holding `@x`, `.`, `..`, an empty name,
  `a/b`, a 65-byte name, a repeated name or 17 names is refused with its
  source ([config-schema.md](config-schema.md), section 7); an empty list
  is accepted. On a reload of the local configuration the last good list
  stays in use. List `[a]`, and a directory holding a symbolic link `a`
  whose text is `@sys`: a lookup of `@sys` returns the link `a` and
  nothing more; the kernel follows it, each later lookup substitutes once,
  and the kernel's own hop limit ends the loop.
- **Y4 no literal fallback.** A directory holding an entry named `@sys`
  and none of the list: `@sys` fails with `not found`; the listing shows
  `@sys`.
- **Y5 one grant check, no extra calls.** List of 16 names, none present:
  one read of the directory at most, one grant check, 16 in-memory lookups.
  With a directory of 1,228,800 bytes that holds the only match on its last
  page: two fetches, then the match.
- **Y6 list change.** With the list changed from `[a]` to `[b]`, the
  next lookup of `@sys` reaches `b`; the FUSE layer answered the first
  lookup with no entry validity.
- **Y7 `@cell`.** With home cell `h`, a listed cell, `/afs/@cell` reaches
  `/afs/h`; a home cell with no table of its own is discovered as its
  name would be; with none configured, `not found`. `/afs/.@cell`,
  `/afs/H` and `/afs/h.` fail with `not found`, with no query sent.
- **Y8 empty default.** With no administrator's list and the default
  still MISSING (5.6.5, point 10), `@sys` fails with `not found`.
- **Y9 not in targets.** A target `#@sys` is `MountTargetInvalid` (T7).
- **Y10 at the dynamic root.** List `[a, b]` with `b` a listed cell:
  `/afs/@sys` reaches `/afs/b` with no packet sent; with neither listed,
  `not found`, with no DNS query.
- **Y11 a name that unauthenticated data made known.** The list is
  `[b, c]`; both are names of cells that only discovery finds, and only
  `c` is listed: `/afs/@sys` reaches `c`'s entry. A caller with no
  credential in a third cell crosses a mount point there whose target
  names cell `b`. The crossing is served and `b` has an index; a listing
  of `/afs` does not show `b`, and `/afs/@sys` still reaches `c`, for that
  caller and for one who has credentials. Then a caller looks up `/afs/b`
  by name: `b` is listed, and `/afs/@sys` reaches `b`. In a second run `b`
  becomes listed by a reload that configures it, and in a third by a
  crossing whose target was read with authentication.

**Failure shape (C46, point 4):**

- **F1 a failed mount point is a failed directory.** A mount point whose
  target is T5's `$vol`: lookup and get attributes answer as R2; opening
  it fails with `not supported`; it never appears as a link or an empty
  directory.
- **F2 a link stays a link.** A symbolic link whose text is `#cell:vol` is
  read as a link, is never crossed, and the target decoder is never called.
- **F3 the marker must hold.** The planning record marks a mount point; the
  reply has the same length, no longer carries what marks one (Q1), and holds
  the bytes `#v1`: `FetchObjectMismatch`, and nothing is decoded. The file
  type also stays the same if Q1 finds a marker separate from it. The same on
  the second fetch after a length change.
- **F4 a target that grows.** The planning record gives 16 bytes; the
  first reply's own record gives 32 and a valid target of 32 bytes is
  there: the second fetch asks for 32 and the target is decoded whole. With
  a third length on the second reply the read fails; with 513 on the first
  reply no second fetch is sent.

**SMB, later (L32, point 3):**

- **L1** (with the SMB specification) a link loop and a chain of 33 link
  hops are each refused with the loop error, and a crossing reached
  through a link keeps its depth count. Thirty-two links, each climbing
  with `..` back to the cell root and re-crossing one mount point: the
  second crossing of a mount point already in the attempt's visited set
  is refused, and no attempt crosses more than 32 mount points in all. A
  link in one cell that leads to a link with the same file id in another
  cell, and from there to a file, where SMB's own limits allow both hops and
  the cell roots on the way: both are resolved, and nothing repeats. A
  link whose text, not read before, leads through `m2` back to `m1`: the
  link is fetched, and the repeat is refused when it is found, before
  `m1`'s target is fetched again. A link in a cell where the caller has
  no credential whose text is `/afs/<name>/x`, with the name a cell that
  discovery would find and that is not listed: `CellUnknown`, no DNS
  query, no entry node, and the name is still not listed. The same link
  read with a credential is followed. A read that crosses `m` once is fenced
  on its first attempt: the second attempt crosses `m` again and
  succeeds.

### 10.6 Gaps

- Every golden target, and the terminator cases T4: section 13, Q1.
- The simulator's VL and fileserver models (#96), the node table (#91)
  and the code that carries the contract are needed by D1 to D6, V1 to
  V15, N1 to N35 and R2 to R6.
- R1, R7 to R10, Y10 and Y11 need the node table and no model of a
  server, but for R8's node below an entry. Every answer in any case that
  carries synthesised attributes waits for Q11.
- Until Q15 is answered no caller without a credential opens anything
  inside a cell (N33).
- N36 waits for the specification of the `fs` commands, and N37 for M3's
  writable mount.
- The runs of N21 and N35 in which a layer makes several calls for one
  request wait for the SMB front end's specification (ADR 0004, S2).
- Two tests of ADR 0012 are not this page's. The end of a caller, with
  its capabilities, contexts and handles (its test 3), is the contract's
  ([vfs-contract.md](vfs-contract.md), 10.5). An item on a per-user mount
  (its test 10) is the macOS layer's. The runs of its test 2 on a binding
  in its own process, where a reply is stopped or kept by the fence epoch,
  are the adapter endpoint's (ADR 0004, S1).
- No crossing case passes against a real cell before Q1 and Q2 here, and
  Q8 of [vl-fs-read.md](vl-fs-read.md), are settled.
- L1 and V13's SMB run: the SMB specification.

## 11. Revisit if

From the working decisions this rests on:

- **C11:** the M2a kernel tests show a kernel mishandles two node ids for
  one file under different anchors or parents, a layer needs node ids that
  outlive the daemon, or the table's records cost more memory than its
  budgets allow in the M2a measurements. Here that test also covers two node ids for one
  object under one anchor (Q19).
- **C12:** a supported desktop's indexer or file manager still contacts
  cells from a listing of `/afs`, measured in M2a.
- **C39:** M2 load tests show the fixed set starves a class of work, or
  lock-order checks find an RPC wait under a lock that cannot be
  restructured, or the one lock of point 4's last check is contended in
  them.
- **C20:** measurements of anonymous reads of public cells show the
  refetch cost matters to users, and a design is shown that keeps C19.
- **C46:** a layer's error mapping cannot express a contract error
  without losing what the user needs to act on it (Q6).
- **L32:** an indexer or backup tool on a target OS ignores the
  exclusions, a common program opens the cells' entries without reading them
  and so contacts every cell, or acceptance tests find a traversal loop the bounds miss.
- **L34:** the macOS gate changes L10, or route qualification fails for
  the name `afs` (L41).

This specification's own choices are reopened if:

- a supported cell needs more than 32 nested mount points, or a
  reference client's own bound is found to count differently (Q7); the
  value is the owner's, so a change goes back to the owner;
- the captures show a stored target form 5.4 refuses (a numeric volume,
  a shortened cell name, an octet outside 5.4, point 7's set) on a
  supported server (Q1, Q8);
- a reference client follows a different version rule in a backup
  volume, or for a target naming its own cell (Q3, rows S4 and S7);
- a reference client substitutes `@sys` inside a component, or falls
  back to a literal `@sys` entry (Q4);
- a site needs a root volume other than `root.cell` for a cell, or cell
  aliases at the root;
- M2a's measurement shows that proving every path again, for a context
  without a credential, costs more than its users can bear (Q18);
- the one lock of 5.6.2, point 6 delays replies or breaks under load, in
  M2a's load tests; the remedy is a lock per cell, with the same order;
- users report requests in one cell that end as stale when they log in to
  another, or after a reload: the remedy is a selection revision for each
  caller and cell, with a bounded table (5.6.2, point 3);
- the captures show that a volume's root has no fixed vnode and
  uniquifier, so that only a server's reply could name it (Q2).

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| M1 | DOCUMENTATION | OpenAFS reference page `fs_mkmount(1)`, sections "DESCRIPTION", "OPTIONS" (`-vol`, `-cell`, `-rw`) and "EXAMPLES", register of editions row E81 ([README](README.md)). A lead only (README, "Sources and provenance", rules 11 and 14) | 3, 5.1, 5.6.1, 5.6.2, 5.6.3 |
| M2 | DOCUMENTATION | OpenAFS reference page `fs_lsmount(1)`, section "OUTPUT", register of editions row E81. A lead only | 3, 4, 5.1, 5.4 |
| M3 | DOCUMENTATION | OpenAFS reference page `fs_sysname(1)`, sections "DESCRIPTION" and "OPTIONS" (`-newsys`), register of editions row E81. A lead only | 5.6.5 |
| M4 | DOCUMENTATION | OpenAFS reference page `afsd(8)`, options `-dynroot`, `-fakestat` and `-backuptree`, register of editions row E10. A lead only | 2, 5.6.2 |
| G1 | DOCUMENTATION | OpenAFS Administration Guide, page "Mounting Volumes" (HDRWQ208): "The Rules of Mount Point Traversal", "The Three Types of Mount Points", "To display a mount point", "To access volumes directly by volume ID", register of editions row E82. A lead only | 2, 3, 5.6.2, 5.6.3 |
| G2 | DOCUMENTATION | OpenAFS Administration Guide, page HDRWQ54, section "Using the @sys Variable in Pathnames", register of editions row E82. A lead only | 5.6.5 |
| G3 | DOCUMENTATION | OpenAFS Administration Guide, page "About Volumes" (HDRWQ177): "About Mounting Volumes", "About Volume Names", "Volume Information in the VLDB", register of editions row E11. A lead only | 4, 5.1, 5.4, 5.6.1 |
| Y1 | DOCUMENTATION | AFS Assigned Numbers Registry, "System Type Names and ID's" (`systypes.txt`), register of editions row E83. A lead only | 5.2, 5.6.5 |
| C | DECISION | [Claim record](../reviews/2026-11-20-adr-0004-claims.md) rows `[DES-054]` and `[ADR-008]`, re-read against their sources on 2026-11-21 | 4, 12 |
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md): constraint 4; A13; C4, C5, C6, C7, C8, C11, C12, C13, C15, C16, C18, C19, C20, C22, C23, C24, C25, C27, C33, C39, C40, C41, C45, C46 ([part 1](../adr/0004-architecture-1-core.md)); L5, L9, L17, L18, L27, L30, L31, L32, L34, L35, L37, L41 ([part 2](../adr/0004-architecture-2-os-layers.md)); O16, O23, O35, O50 ([part 3](../adr/0004-architecture-3-operations.md)); N4, N5, N6, N28 ([part 4](../adr/0004-architecture-4-negotiation.md)) | 1, 2, 5, 7, 8, 9, 11 |
| D5 | DECISION | [ADR 0012](../adr/0012-authority-on-a-path-under-afs.md), accepted 2026-12-24: decisions 1 to 5, "Not decided here", "What it supersedes" and its tests | 1, 4, 5.6, 5.8, 7, 8, 9, 10.5, 13 |
| D2 | DECISION | The owner's decision of 2026-11-20 on the mount-chain bound (crossing 32 allowed, 33 refused, a repeat refused at any depth), recorded in issue #80 | 1, 5.2, 5.6.1 |
| D3 | DECISION | [vl-fs-read.md](vl-fs-read.md), [directory-format.md](directory-format.md), [volume-incarnation.md](volume-incarnation.md), [callbacks.md](callbacks.md), [keepalive-and-server-time.md](keepalive-and-server-time.md), [seams-and-scheduling.md](seams-and-scheduling.md), [dns-client.md](dns-client.md), [config-syntax.md](config-syntax.md), [config-schema.md](config-schema.md), [vfs-contract.md](vfs-contract.md) and [fuse-codec.md](fuse-codec.md) | 2, 4, 5, 7, 8, 10, 13 |
| D4 | DECISION | [ADR 0001](../adr/0001-licence-and-dont-copy.md), "Don't copy"; [coding standards](../coding-standards.md), rules 1 to 3, 15 and 20 | 5.4, 6, 7, 10, 12 |
| O | OWN | every point tagged `[OWN]`, with its reason in place | 5, 6, 7 |

**What was not used.** No source code, test data, interface definition or
generated definition of any AFS or Rx implementation was read for this
specification, and none is cited. No copy of the 1991 AFS-3 programmer's
references was used (README, "Sources and provenance", rule 10). The
community Rx specification draft was not read for it. The reference pages
and the guide are cited for facts only, in IronAFS's own words; none is
quoted, and no example, command output or name from them is reproduced
beyond the octets `#`, `%`, `:`, the suffixes `.readonly` and `.backup`,
the volume name `root.cell` and the names `@sys` and `@cell`, which are
the facts themselves. The names of caps, errors and cases here are
IronAFS's own.

**Re-check of the cited claims (2026-11-21).** `[DES-054]`: the
`afsd(8)` page still says the dynamic root lists cells from the client's
cell list and contacts a cell only when its path is used, and that the
fake-stat options return made-up attributes for mount points; it agrees
with C12. `[ADR-008]`: the "About Volumes" page still says a volume's
entry records one id per version. The claim record holds no other row on
mount points or `@sys`. No contradiction with ADR 0004 C6, C11, C12, L32
or L34 was found.

### 12.1 Observed behaviour

None yet that meets the rules for one ([README](README.md), "Sources and
provenance", rule 4).

**A lead, from a review record that was INSPECTED.** Two models read the stock client's
2026-12-08 recordings with the maintainer's permission and agreed on this
finding, while ADR 0001 and the specifications' README still state the
stricter rule
([first file read](../reviews/2026-12-22-462-first-file-read.md#contradictions-found-earlier-not-by-these-runs)).
In all three directories read, each a volume root, `..` names the
directory itself: UNVERIFIED. No rule here rests on it.

**Its limits.** Three roots and no directory below a root. The record gives no
verified release number, client system or capture tool for these readings.
It does not give the roots' vnode or uniquifier, nor say which versions
of a volume the three were. So it does not settle Q2.

**What the lab's own reads add.** Nothing on this page's facts. The
[first](../reviews/2026-12-22-462-first-file-read.md) and
[second](../reviews/2026-12-23-462-second-read.md) records report no mount
point, no cell root, no `@sys` and no `@cell`. In the second, a program
read a directory and a file starting from a volume name; the record does
not give the directory's file id, and says that the rules for `.` and
`..` were not exercised.

The capture-backed revision records the observation lab's captures and
reference-client observations here (#51): a test venue with synthetic cell
names, volume names, users, keys and data; raw bytes first, a protocol
analyser only as a later cross-check; each observation with its venue,
server and client releases, date, scenario and the evidence label
EXECUTED.

### 12.2 Evidence per fact

| Fact | Source and register | Corroboration needed | Label |
|---|---|---|---|
| a mount point is marked by the server and read for its target | G3, E11 | Q1 | UNVERIFIED (role); MISSING (marker) |
| the printed target: `#` or `%`, optional `cell:`, volume, optional suffix | M2, E81; G1, E82 | Q1 | UNVERIFIED (form); MISSING (stored bytes, terminator) |
| a volume named by number; a shortened cell name | M1, E81 | Q1 | MISSING (stored form) |
| `.readonly` and `.backup` name the RO and BK versions; base names carry no suffix | G3, E11 | Q3 | UNVERIFIED |
| a read/write volume's name is at most 22 characters | G3, E11 | not load-bearing: the cap is `vl.name_max` | UNVERIFIED |
| traversal rules 1 to 3 and the three kinds of mount point | G1, E82; M1, E81 | Q3 | UNVERIFIED |
| a cell root is `root.cell` | G1, E82; M1, E81 | Q3 | UNVERIFIED |
| the file id of a volume's root directory | none | Q2 | MISSING |
| at a volume root, `..` names the root itself | none: a lead only (12.1) | [directory-format.md](directory-format.md), section 13, Q6 | UNVERIFIED (a lead, three roots) |
| `@sys` is a whole component; the list is tried in order, first match wins | G2, E82; M3, E81 | Q4 | UNVERIFIED |
| `@cell` is the client's home cell | none: IronAFS's choice (5.6.5, point 7) | Q4, for a reference client's meaning | OWN |
| the default list for Linux x86_64 and aarch64 | none; Y1, E83 gives no candidate | Q5 | MISSING |
| the depth bound, 32 | D2 (decision) | none: a decision | decision |

## 13. Open questions

Each is settled by the observation lab (#51) unless it says otherwise.
Q1 and Q2 block all code written from 5.1 and 5.4, and every crossing on a
real cell. Q15 blocks every open without a login, and Q11 every answer that
carries synthesised attributes (the head of 5.6). Q12 to Q14, Q16, Q17 and Q21
are answered; they keep their numbers.

- **Q1. The stored mount point.** How the status record marks a mount
  point (a file type value, a mode, or other); the exact bytes of the
  target for each form (regular, read/write, cellular, each suffix),
  including any terminator; whether a mount point made with a volume
  id stores the number, and how it differs from a name of digits; whether
  a shortened cell name is stored shortened; which rights reading the
  target needs. Settled by making each form with a reference client's
  command in the lab, one input varied at a time, and capturing the
  status and the data fetch. Recommendation: one campaign with
  [vl-fs-read.md](vl-fs-read.md)'s Q1, since the status record and the
  fetch are the same calls.
- **Q2. A volume's root.** The vnode and uniquifier of a volume's root
  directory, for read/write, read-only and backup versions, and whether
  they are the same in every volume. Blocks every crossing (5.1, point
  6) and the reading of a root whose `..` names itself
  ([directory-format.md](directory-format.md), 5.4, point 13). Settled by
  an allowlisted protocol passage that fixes both values, or by clean lab
  runs across server releases and volume versions, as that
  specification's Q6 asks: give a reference client only the volume id,
  and record the file id of its first request for the root, before any
  fileserver has replied. Then the value cannot have come from a peer.
- **Q3. The traversal rules, observed.** Rows S1 to S7 with a reference
  client: in particular a regular target in a backup volume (S7), a
  cellular target naming the client's own cell (S4), what a reference
  client does when every read-only site of a replicated volume fails or is
  excluded (5.6.2, point 5), and, with the client's dynamic root on, which
  volume and version `/afs/<cell>` and `/afs/.<cell>` reach (`root.cell`,
  5.6.3, points 1 and 2). IronAFS's rule stands for S7 and point 5 unless
  the answer shows a supported workflow that depends on the other
  behaviour; then it is a class S change of this specification.
- **Q4. Substitution, observed.** With a reference client in the lab: a
  list of three names against directories holding different subsets
  (order and result); `bin@sys` and `@sys.old`; a directory holding a
  literal `@sys`; `@sys` inside a mount-point target; and what `@cell`
  resolves to with and without a configured home cell. Records the
  result for each; differences from 5.6.5 are listed as compatibility
  costs or brought back as a change.
- **Q5. The default system-name list for Linux x86_64 and aarch64.** No
  admissible evidence exists yet. Recommendation, in order:
  (a) observe a clean reference client per target: a released client
  package of the distribution matrix (#51), installed fresh in a lab VM
  of that architecture, with no site configuration, and record what its
  system-name query reports before anything is set; record the release,
  package and architecture, and never a lab's configured list;
  (b) if no clean client runs on a target, the owner chooses an ordered
  default for it, recorded here with the decision's date;
  (c) until (a) or (b), the default stays empty (5.6.5, point 10), which
  fails closed. Choosing a default is the owner's decision under issue
  #80; it is not inferred from the registry, whose list has no entry for
  these targets. Issue #80's outcome needs (a) or (b) recorded for each
  target before the issue closes; (c) alone does not complete it.
- **Q6. The loop error.** Neither C46's list nor the values the contract
  adds to it ([vfs-contract.md](vfs-contract.md), 5.12, point 9) have one
  for a refused traversal loop. Recommendation: the contract (C7, #67)
  adds a loop value, reported as `ELOOP` on Linux and macOS and as
  `STATUS_STOPPED_ON_SYMLINK` or the generic failure on Windows, with the
  cause (depth or repeat) in the side channel. Until then the rows of
  section 7 that say "the loop error" use `Protocol`: the contract's table
  has nothing nearer. This question is about depth and repetition only, not
  about `CellDiscoveryLimit`. It is a contract decision, not this
  specification's.
- **Q7. A reference client's own bound.** Does a reference client bound
  mount-point depth, and from where does it count? Only the compatibility
  statement of 5.6.1, point 6 depends on it; the owner's bound stands.
- **Q8. Volume name octets.** Which octets supported servers accept in a
  volume name. If a supported server accepts an octet that 5.4, point 7
  refuses, the set is widened at class S, with the octet named; `/`,
  `:`, `#`, `%`, `@`, control and non-ASCII octets stay refused. Also:
  whether a server accepts a base name that itself ends with `.readonly`
  or `.backup` (5.4, point 7 states the cost if one does).
- **Q9. A volume repeated along one path through different mount
  points.** The owner's rule refuses a repeated mount point, not a
  repeated volume, and 5.6.1, point 3 keeps it so. Refusing a repeated
  volume as well would stop a self-mount one crossing earlier, at the
  cost of paths a reference client follows. Recommendation: keep the
  owner's rule; the depth bound already bounds every loop.
- **Q10. Authenticated location data (an owner question).** C19,
  point 1 (Firm) forbids answering a request made under a credential
  with routing obtained without authentication. Every VL lookup in
  [vl-fs-read.md](vl-fs-read.md) is a null-class call, so as written a
  credentialed request on a real cell fails every crossing with
  `LocationUnauthenticated` (5.6.2, point 10). M2a is not affected (no
  credentialed requests on a real cell); M2b's authenticated namespace is
  blocked until this is settled. Options:
  - **(a) Authenticated VL lookups.** In M2b, a credentialed context
    makes its VL lookups on an rxkad connection of its own, and the
    lab confirms that every VL server in the capture matrix answers them.
    No ADR change; this specification stands as written.
  - **(b) Amend C19 for location data.** An ADR 0004 amendment lets a
    null-class VL entry choose the server and volume id for an
    authenticated path as a hint, on condition that the authenticated
    file-service replies that follow confirm the volume (its id in the
    authenticated status and volume sync record). A change to a Firm
    decision: the owner's, through the ADR process. It also lacks a
    prerequisite: no specification cited here gives an authenticated
    confirmation that the name asked for chose that volume, and an
    echoed id would not be one.
  - **(c) Keep failing closed.** Authenticated users cannot cross mount
    points on real cells until rxgk or another authenticated location
    source exists.

  **Recommendation: (a)**, with the lab check scheduled as part of M2b's
  rxkad work (the VL lookups of vl-fs-read.md gain an authenticated
  variant in its M2b revision); take (b) to the owner as an ADR
  amendment only if the lab shows a supported VL server refusing
  authenticated lookups. (c) is the interim state, not a choice, since
  it blocks M2b's purpose.
- **Q11. The synthesised attributes.** The core answers with synthesised
  attributes for three nodes: a mount point not yet crossed (C12, point 2),
  a dynamic-root entry (L32, point 4), and the dynamic root itself, which is
  this specification's own choice (5.6.3, point 4), since C12, point 1 only
  makes it a directory the client lists. The contract has a kind for the
  first, but gives no value for the size, mode, owner, times or data version
  of any of the three, and its 5.6, point 7, lets no field be filled with a
  default. Recommendation: the contract (#67) lists the synthesised values
  and marks them as such, so that no application takes them for a server's.
  It is a contract decision, not this specification's. No measurement is
  needed.
- **Q12. Entering a cell with the right capability.** Answered by ADR 0012,
  decision 1: the layer's capability names the caller, and the core selects
  the context for each cell (5.6.2, point 3).
- **Q13. What the node table and the contract must provide.** Answered by
  C11, points 1, 3, 9 and 10 as amended on 2026-12-24: a node is one
  resolution, its record is shared and names its one parent, and every use
  of a node is proven by the caller's own walk (5.6.2, points 6 and 9;
  5.6.1, point 8; 5.6.4, point 2).
- **Q14. Submission through a mount point.** Settled in 5.6.2, point 6,
  "What a reply depends on". The contract carries it
  ([vfs-contract.md](vfs-contract.md), 5.9).
- **Q15. A handle without a credential (an owner question).** ADR 0012 did
  not decide this: opens without a login get an ADR of their own, and are
  refused until it is accepted (5.6.4, point 3). What follows is the
  question as that ADR will meet it. C13, point 1
  (Firm) binds every handle to the rights it had at open and to the
  incarnation of its volume. C20, point 1 (Working) keeps nothing from an
  unauthenticated call beyond its request, and
  [volume-incarnation.md](volume-incarnation.md), 5.4, point 1, keeps its
  values nowhere. So such a handle has nothing to be bound to. It blocks
  every `open` and `open_directory` inside a cell by a context without a
  credential, and with them every read M2a needs. Until it is answered those
  opens fail with `not supported`. Options:
  - **(a)** the handle holds, for itself alone and until its release: its
    open mode, the rights its open established, the object's key and kind,
    the volume id and version chosen, and the volume's compared values
    (volume-incarnation.md, 5.1.1); a directory handle also the positions
    of its cookies and the version and a digest of the listing they name.
    They are used only to compare and to check authority. It amends C20,
    point 1 and volume-incarnation.md, and for a listing it needs an
    exception to C22, points 6 and 7;
  - **(b)** the handle of a context without a credential is bound to less.
    It amends C13, point 1, a Firm point;
  - **(c)** such an open is refused. No amendment, and no anonymous read.

  Recommendation: (a), with these rules `[OWN]`:
  - each operation on the handle that reads from the cell first asks the
    location service again, in the opener's context, about the volume id
    the handle recorded, and compares the answer's values with the
    handle's; a difference, or a
    value that is missing, fails with `stale`. A file-service reply carries
    none of those values, so it cannot stand in for them. The mount-point
    target is never resolved again for the handle;
  - the object's key and kind in the operation's own reply are compared
    with the handle's; a difference fails with `stale`;
  - rights follow C13, point 2: an operation has the rights established
    at the open, intersected with those its own fresh reply establishes; a
    right gained since the open adds nothing, and a right that remains
    keeps working. A denial is `access`, with no data fetch;
  - a listing continues only if the directory read again, with the right
    to list it established by that read, has the recorded version and
    digest; otherwise `stale`, before another entry is returned. C22,
    points 6 and 7 (Firm) ask for a current grant and the handle's own
    snapshot to resume a listing, and a context without a credential keeps
    neither between requests: whether its own fresh read may stand in for
    both is part of this decision. A read that leaves the right undecided
    does not. Until it is decided a listing that needs a second request is
    refused. The answer to an undecided right is given: ADR 0012,
    decision 4 never lets a fetch decide the right to the object being
    opened;
  - the digest's algorithm is a decision under C5, point 1, not made here;
  - local clean-up (`release`, `release_directory`, `unsubscribe`) makes no
    fetch;
  - nothing the handle holds is served, and no other request reads it.

  What (a) does not give: a restore can repeat every compared value
  (volume-incarnation.md, 5.7), and a forger on the path can make the
  values agree. It compares the evidence there is and claims no more. The
  owner decides. No measurement is needed.
- **Q16. Contact when a cell's entry is opened.** Answered: L32, point 4
  was amended on 2026-12-24, and contact now starts when the cell's
  directory is opened or a name inside it is looked up (5.6.3, point 4).
  The cost is that a program that opens the entry and reads nothing
  contacts the cell; L32's "Revisit if" names it.
- **Q17. One request, two protections.** Answered by ADR 0012, decision 5.
  C19, point 1 is read for each cell of a request: a path may lead from a
  cell where the caller has a credential into cells where they have none,
  and never back (5.6.2, point 3). This page had refused both directions.
  The decision states two residuals, which section 8 repeats: what a
  logged-in user reads in a cell without a login is not authenticated, and
  on Linux and macOS a link there can send a program into a cell where the
  user has a credential.
- **Q18. The cost of proving a path without a credential.** 5.6.2, point 9
  has a context without a credential read every directory on the path again
  at every request by node. Settled by M2a's measurement on the test cell:
  calls per request for a walk, a listing and a read at depths 4, 8 and 16.
  A lighter rule is a change of C20's reading and goes back to the owner;
  nothing here rests on one.
- **Q19. What a kernel does with these nodes.** Three behaviours are not
  given by any registered source, and are measured through the FUSE layer
  on each tier 1 kernel: one object under two node ids (two names of one
  file, a directory at its old and its new place, `@sys` beside the name it
  stands for); whether every walk by path sends a lookup while entry
  timeouts are zero; and which references the kernel later releases when a
  reply's write failed. Safe until then: every request by node is proven
  (5.6.2, point 9), every change reaches all nodes of an object (5.6.2,
  point 6), and a write whose delivery is uncertain never lets the core
  take back a reference the kernel may hold.
- **Q20. This client's own rename.** A node's place is in its key, and the
  kernel keeps a node's id across its own rename. What the record becomes,
  and what a second binding is shown, is decided with M3's specification.
  M2a's mount is read-only, so no rename succeeds.
- **Q21. An open when the right cannot be decided.** Answered by ADR 0012,
  decision 4, which is option (a) of this question: the reader's own fetch
  decides a lookup, a target read and a step of a path, and never the right
  to the object being opened (5.6.2, point 8). So no file is read and no
  directory listed while its right stays undecided, which is every object
  until [vl-fs-read.md](vl-fs-read.md)'s Q7 fills its table, and few after.
- **Q22. Who is told why a request without a credential context failed.** ADR 0004, O16,
  points 1 and 3 (Firm) tie every record a user is shown to a credential
  context, and O35, point 1 records a failure's cause for one. A request that
  concerns no cell, such as the opening of `/afs`, has no context. One that a
  cell's admission refuses (5.6.2, point 3) concerns that cell, and its cause is
  shown (N6, point 4) where the caller has a context for it. For some such
  refusals, whatever their reason, none can exist, as for a new cell with no
  configuration generation (C40, point 3): there N6, point 4 asks for the cause and O16, point 3 does not allow
  the record. Until this is settled only the administrator's projection
  shows such a record. To decide: whether a user is shown it at all, and if so,
  whose it is (on Windows an SMB session's request and the user's `afs status`
  come from two callers of one logon) and when it ends. To show it to a user
  needs an ADR for O16 and an amendment of O35; not to show it, where a cell
  refuses, needs an ADR for N6, point 4. No measurement is needed.
- **Q23. `access` on a mount point the caller has not crossed.** ADR 0012,
  decision 3 leaves a mount point inside a cell to N28, point 4: each right
  is backed by a current grant. 5.6.4, point 3 lets only an
  `open_directory` or a lookup inside cross a mount point, so `access` on a
  mount-point node is answered from a grant the caller already holds on the
  root behind it, and fails with `access` where there is none. A program
  that asks before it enters a mount point is then refused, as it was at
  `/afs` before ADR 0012, until the caller has crossed the mount point. To decide: whether `access` may cross a mount
  point, with every check of a crossing, so that the grant exists. That is
  a change of 5.6.4, point 3 at class S; nothing here rests on it. The
  measurement that shows whether it matters is which requests a tier 1
  kernel sends for `cd` and for `ls` at a mount point (with Q19's runs).
- **Q24. Several calls of a layer for one request.** ADR 0012 counts every
  call a layer makes for one request of its operating system as that one
  request (L1 as superseded). On the FUSE binding a request is one contract
  request, and nothing more is needed. A front end that makes several (the
  SMB front end, when it resolves a path) must name them as one, so that
  the selection the request began with and the cells it has used hold for
  all of them (5.6.2, point 3). The contract states the rule and leaves its
  carrier to the specifications of the adapter endpoint and of the SMB
  front end (ADR 0004, S1 and S2;
  [vfs-contract.md](vfs-contract.md), 5.3, point 9). Blocks: every binding
  that makes more than one call for a request; nothing in M2a.

## 14. Review

The review record is
[2026-11-21-m2a-80-namespace](../reviews/2026-11-21-m2a-80-namespace.md).
