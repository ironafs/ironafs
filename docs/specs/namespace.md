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
the substitution rule and every bound. Crossing a mount point and entering
a cell stay behind the gate of 5.6.

## 1. What this implements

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

ADR 0004, C11, points 1, 3, 5, 8 and 9 (**Working**):

> 1. A node id is 64 bits. It maps to a key of cell, volume, vnode and
>    uniquifier, plus an **anchor**: how the volume was entered (the dynamic
>    root, a cell root, or a mount point). A mount point anchor is the node
>    id of that mount point, whose own key carries its own anchor, so the
>    anchor names the whole chain of mounts.
>
> 3. The anchor keeps every directory single-parented when one volume is
>    mounted in two places. A reverse index from file id to node ids sends
>    each callback break and each local change to every alias.
>
> 5. A file's read-write, read-only and backup volumes have different ids
>    ([OpenAFS administration guide, "About Volumes"](https://docs.openafs.org/AdminGuide/HDRWQ177.html)),
>    so their paths are different nodes.
>
> 8. A chain of mounts is bounded in depth and checked for cycles, as L32,
>    point 3, states. A chain that exceeds the bound or repeats a mount
>    point is refused, never followed.
> 9. A mount point resolves to a volume in the requesting context (C18,
>    point 1). The volume in a node's key is the one the mount point
>    resolved to in that context. Two contexts that resolve one mount point
>    to different volumes get different nodes.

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

ADR 0004, C16, point 3 (**Firm**):

> 3. **Every delivery rechecks.** A grant is bound to the file, the
>    operation, the binding, the credential generation and the rights
>    generation. The last check is at **submission**: the binding checks the
>    reply's context, generation, grant and node state in the same step that
>    writes it to the kernel or to the SMB connection. A revocation already
>    effective at that binding (point 6) stops the reply. A reply already submitted counts as
>    delivered. Point 6 says how a binding in its own process makes this
>    check.

ADR 0004, C18, points 1 and 2 (**Firm**):

> 1. Every private cache entry carries the id and credential generation of
>    the credential context (C40) that fetched it, and is read only under
>    them. Private entries are: data chunks, status, rights, directory
>    snapshots, lookups and negative lookups, the volume and location data
>    used to reach a file, fetches in flight, and dirty data. […]
>
> 2. Nothing private crosses contexts. Two accounts, two AFS identities of
>    one account, and (where the operating system can tell them apart, C41)
>    two sessions of one account are separate contexts.

ADR 0004, C19, point 1 (**Firm**):

> 1. Bytes, status, lookups, routing and grants obtained without
>    authentication (Rx's null class) are never used to answer a request
>    made under a credential, and never enter the cache of a context that
>    has one.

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

ADR 0004, L32, points 1, 3 and 4 (**Working**):

> 1. An AFS mount point appears as a directory. The core crosses it.
>
> 3. Mount-point and link depth are bounded everywhere. The visited set
>    covers mount points and the links the core resolves itself; links the
>    kernel resolves rely on the operating system's own hop limit.
> 4. The root lists cells without contacting them. Lookup, get attributes
>    and access on a cell's entry in the root return synthesised attributes
>    without contacting the cell (C12, point 2). Contact starts at a read of
>    the cell's directory or a lookup of a name inside it.

ADR 0004, L34, point 4 (**Working**):

> 4. On every surface except the replica: `@sys` and `@cell` substitution in
>    the core, with an ordered, configurable system-name list. On the
>    replica, `@sys` and `@cell` apply only through the explicit
>    resolution of a link the replica ADR specifies (L27, points 6
>    and 11). Everywhere: the read-only path by default and the conventional
>    dotted path for read-write.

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
   - crossing a mount point: the depth and cycle rule, the anchor chain
     each crossing records, and what `.` and `..` resolve to (5.6.1 and
     5.6.4);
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
     what an anchor records and what a crossing checks;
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
     ([fuse-codec.md](fuse-codec.md), #92). 5.6.5, point 9 states the one
     requirement this specification places on them;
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
3. Crossing a mount point resolves its target for the caller: a VL lookup
   by the base name in the target's cell, in the caller's context for that
   cell, then a version chosen by the traversal rules: the suffix decides
   first; then a read/write mount point takes the read/write version; a
   regular mount point takes the read-only version if the volume is
   replicated and the mount point lies in a read-only volume or names a
   cell, and the read/write version otherwise `[G1 "The Rules of Mount
   Point Traversal": UNVERIFIED]` `[M1 "DESCRIPTION": UNVERIFIED]`.
4. Every volume root reached records its anchor chain: the identities of
   the mount points crossed since the cell root, at most 32. Crossing a
   33rd mount point, or a mount point already in the chain, is refused.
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
- **Mount-point node, root node, entry node:** the node a lookup of a
  mount point returns; the node of the root directory a crossing entered
  in one context; the node of a dynamic-root name (5.6.2, point 6; 5.6.3,
  point 5).
- **Crossing:** resolving one mount point and entering the volume it
  names, for one caller.
- **Cell root:** the root directory of a cell's root volume, entered
  from a dynamic-root entry (5.6.3). Not a crossing.
- **Anchor chain:** for a volume root reached by crossings, the ordered
  list of the mount points crossed since its cell root, each by its
  **mount-point identity**: the cell, and the volume id, vnode and
  uniquifier of the mount-point object itself (not of its target).
- **Depth:** the length of a volume root's anchor chain. A cell root has
  depth 0; the root entered by crossing a mount point in a volume at
  depth d has depth d + 1.
- **Containing version:** the version of the volume that holds the mount
  point being crossed, as this context resolved it: the version chosen by
  this context's own binding into that volume (5.6.2, point 9), never a
  value stored on a node.
- **Containing root:** for a node inside an entered volume, the root node
  of that volume in the context that found it (5.6.1, point 4).
- **System-name list:** the ordered list of names that `@sys` stands for
  (5.6.5). **Home cell:** the cell `@cell` stands for
  ([config-schema.md](config-schema.md), 5.2.1).
- **Requesting context:** the credential context and generation that the
  request's attested caller has for one cell (C18; C40, point 3). It is
  always the context for the cell the data, the binding or the call belongs
  to. One caller can have a different AFS identity in each cell. A caller
  capability stands for one such context, so for one cell (C8, point 1).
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
   - until Q2 is settled the root is unknown. No root node is made, so no
     crossing completes and no cell root is entered, and the directory
     decoder's `is_volume_root` is false
     ([directory-format.md](directory-format.md), 5.4).

### 5.2 Caps

Each value is IronAFS's own `[OWN]`, with its reason. "Declared bound" is
MISSING for the target: no admissible document states one.

| Cap name | Applies to | Declared bound | Cap | Why |
|---|---|---|---|---|
| `ns.mount.target_max` | the target string, in bytes; checked on the status record the fetch is planned from, and again on the fetch reply's own status record ([vl-fs-read.md](vl-fs-read.md), 5.4, point 9) | MISSING | 512 bytes | the longest target the grammar accepts is 1 + 253 + 1 + 64 + 9 = 328 bytes (a type mark, a cell name of `dns.name_max` less its root and length octets, `:`, a base name of `vl.name_max`, `.readonly`), plus a terminator of at most a few octets once Q1 names it; 512 holds that with room, and is far below `fs.symlink.target_max` |
| `ns.mount.depth_max` | the depth of a volume root (section 4) | — | 32 | the owner's decision of 2026-11-20 (issue #80): crossing 32 is allowed, crossing 33 is refused |
| `ns.mount.chain_bytes_max` | one anchor chain as stored | — | `ns.mount.depth_max` × the encoded size of one mount-point identity | follows from the depth cap; the identity is a cell table index and three 32-bit values, so a chain is at most 32 × 16 = 512 bytes |
| `ns.link.hops_max` | links the core itself resolves in one request (SMB only, L32, point 2) | — | 32 | one number for both kinds of hop in the visited set (5.6.1, point 7); the SMB specification may lower it, never raise it |
| `ns.sysname.count_max` | names in the system-name list | — | 16 | each name is one in-memory lookup in one decoded directory (5.6.5, point 4); 16 bounds the work of one `@sys` lookup and holds every list a site plausibly configures |
| `ns.sysname.len_max` | one name in the list, in bytes | — | 64 | the names the registry records are under 20 octets `[Y1: UNVERIFIED]`; 64 leaves room for site names and bounds the list at 16 × 64 = 1 024 bytes |
| `ns.cell_discovery.per_crossing_max` | cell discoveries one crossing may start | — | 1 | a target names one cell; a crossing never fans out (5.6.2, point 7) |
| `ns.cell_discovery.per_request_max` | cell discoveries one request may start, those of dynamic-root names included | — | `ns.mount.depth_max` + 1 = 33 | one for the cell root and one for each allowed crossing (5.6.2, point 11) |

1. **Nothing is sized from input** `[OWN]`. The target's buffer is
   reserved once, for the status record's length after it has passed
   `ns.mount.target_max`; the chain and the list are fixed-capacity.
2. **`ns.sysname.count_max` bounds the configured list and nothing
   else.** No configuration key lowers or raises it `[OWN]`. A site that
   wants less work per lookup configures a shorter list
   ([config-schema.md](config-schema.md), 5.2.6, point 2).

### 5.3 Versions

Not applicable: the target is a peer's format IronAFS does not control
([README](README.md), "Formats IronAFS does not control"). This
specification defines no stored format: the anchor chain lives in the
node table, which does not survive a daemon restart (C11, point 2).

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
   unescaped (section 8). A terminator octet that appears anywhere but
   at the end is caught here.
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

**The gate** `[OWN]`. No crossing and no entry into a cell is offered, so no
node inside a cell exists, until:

- Q12 to Q16 (section 13) are answered; and
- every amendment that the chosen answers need has landed, in ADR 0004 and in
  every other specification, and so have those of 5.1, point 1 and 5.6.2,
  point 4 in [vl-fs-read.md](vl-fs-read.md). Known examples:
  [vfs-contract.md](vfs-contract.md) for Q12, Q13 and Q14; C20 and
  [volume-incarnation.md](volume-incarnation.md) for Q15, option (a); L32,
  point 4 for Q16.

Until then an operation that needs one fails with `not supported`, and
nothing is sent. The client's own answers at the dynamic root (5.6.3, point
4) are not behind the gate. Where a rule below names one of these questions,
it states a requirement that the answer must meet, not a mechanism.

#### 5.6.1 Crossing, depth and cycles

1. **What a crossing checks first** `[ADR 0004 C11.8: Working]`. Before
   any target is fetched or any VL lookup is sent for mount point m, in
   a directory of a volume whose root has anchor chain c of length d:
   - first, if d = `ns.mount.depth_max` (32), the crossing is refused
     with `MountDepthExceeded`;
   - then, if m's mount-point identity equals any identity in c, the
     crossing is refused with `MountCycle`.

   Otherwise the crossing goes on, and the root it enters gets anchor
   chain c followed by m, of length d + 1.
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
4. **What the chain holds** `[OWN]`. The anchor chain is stored with the
   root node (5.6.2, point 6), inline, as at most `ns.mount.depth_max`
   identities (`ns.mount.chain_bytes_max`), so the checks of point 1 read
   one record and never walk the table. The chain is fixed when the root
   is entered and never changes. Every node inside an entered volume,
   mount-point nodes included, records its **containing root**: the root
   node of the volume it was found in, in the context that found it. A
   crossing reads the chain from the containing root of the mount-point
   node it crosses, so the checks of point 1 read one record; point 8
   keeps that record in the table. In a mount-point identity the cell is
   the cell table's index for that cell, which is never reused for another
   cell within one daemon instance, so a reload of the configuration
   cannot make two cells compare equal `[OWN]`.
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
7. **The visited set** `[ADR 0004 L32.3: Working]`. On a surface where
   the core resolves links itself (SMB, L32, point 2), one request keeps
   one visited set for its whole resolution: the identity of every mount
   point crossed during the request, and the file id of every link the
   core resolved. The request is refused with the loop error when it
   would cross a mount point already in the set, resolve a link already
   in the set, cross more than `ns.mount.depth_max` mount points in all,
   or take more than `ns.link.hops_max` link hops in all. A link whose
   text climbs with `..` to a lower root does not empty the set, so
   links cannot re-cross mount points to multiply work. Point 1's test
   on the root's own chain applies to each crossing as well. On Linux
   and macOS the kernel follows links, with its own hop limit (L32,
   point 3), and this point does not apply.
8. **Ancestors stay in the node table** `[OWN]`, from C11, points 3 and 4.
   Every node's record names its parent node (5.6.4, point 2; Q13) and, inside
   an entered volume, its containing root (point 4); a root node names its
   mount-point node or dynamic-root entry node as its anchor (5.6.2, point
   6). A node is not removed from the node table while another node in the
   table names it as its parent, its anchor or its containing root, or
   while a binding of 5.6.2, point 9 or an open handle (5.6.4, point 3)
   names it. So a root node stays while any node of its volume, or its
   mount-point node's binding, stays, and its anchor chain with it. Only a
   node's identity record stays this way; its status and data may still be
   evicted (C11, point 4). So `..` and the anchor chain are always
   answered from the table, never from a server's `..` entry. If a root
   node is removed because nothing names it any longer, the next crossing
   makes it again, with the chain read from the containing root of the
   mount-point node crossed, which is still in the table because that node
   names it; a cell root is made again at the next use of its dynamic-root
   entry node, with an empty chain. For one live node whose path below
   `/afs` has n components (the live node's own included), the records
   kept this way are the dynamic root, one node per component, and one
   root node per volume entered on the path (at most n − 1 of them), so at
   most 2n; each is charged to the budget of the context that pinned the
   live node (C11, point 10).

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
   on both sides of a crossing; the context is not `[ADR 0004 C40.3:
   Firm]` `[ADR 0004 C18.2: Firm]`:
   - the directory that holds the mount point, and the target, are read in
     the caller's context for the source cell;
   - the VL lookup and every file-service call behind the mount point use
     the caller's context for the target's cell. That cell's admission
     rules (its refusal, its floor, its token rules) are applied before
     the first call to it;
   - an ancestor resolved again (point 9) uses the context for its own cell.

   **A capability is for one cell** `[ADR 0004 C8.1: Firm]`. Before any call
   to a cell, the step that makes it needs a capability for that cell, from
   the same attested caller; without one it fails with `CrossCellUnsettled`
   `[OWN]`. One request may use several capabilities, each checked for its
   own step. This holds for a direct entry from the dynamic root too. How the
   capability for the entered cell is minted is Q12.

   **Until Q12 is answered** `[OWN]`, a crossing between two cells is refused
   with the same error, once the target has been read in the source cell and
   before the other cell is looked up or called. This refusal ends with Q12;
   the check above stays.
4. **The lookup.** One `vl.get_entry_by_name` for the base name, in that
   cell, in the requesting context for it ([vl-fs-read.md](vl-fs-read.md),
   5.1.4, point 1), with that specification's checks: the entry names the
   base name asked (its 5.4, point 12), and its sites are filtered (its
   5.4, point 11). The chosen version's id is taken from the entry; an id
   of 0 means the version does not exist (its 5.1.3, point 5). Until that
   specification's Q8 names the version and release flags of a site, no
   site qualifies, so a crossing on a real cell would fail with `offline`:
   the safe state.

   **The entry must be consistent** `[OWN]`, from C11, point 5: its ids that
   are not 0 all differ, and no site is recorded as serving a version whose
   id is 0. Otherwise the crossing fails with `VlEntryInconsistent`. This is
   checked before the entry enters the location cache, before its values are
   compared with an incarnation record
   ([volume-incarnation.md](volume-incarnation.md), 5.4), and before a
   version or a site is chosen: a refused entry replaces and changes nothing.
   [vl-fs-read.md](vl-fs-read.md), 5.4, point 11 and 5.6, point 3, do not
   give that order yet; the amendment is owed (the gate). The second test
   needs the site's version flags, so it waits for that specification's Q8.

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
   version never makes a read-only path serve the read/write volume. A
   forged entry that is consistent, for example one that names no
   read-only version, still can, for the one unauthenticated request that
   received it (section 8).
6. **The two nodes of a mount point** `[ADR 0004 C11.1: Working]`
   `[ADR 0004 C11.9: Working]`, and `[OWN]` for the split between them:
   - **The mount-point node** is the node a lookup of the mount point's
     name returns, in every context, before and after any crossing. Its
     key is the cell, the mount-point object's own volume id, vnode and
     uniquifier, and the anchor of the directory that holds it. Its node
     id is the anchor of everything inside the volume entered through it
     (C11, point 1), and it is the node a layer is given for that path;
     a layer presents it as a directory (L32, point 1).
   - **The root node** is the root directory of the volume a crossing
     entered, in one context. Its key is the cell, the chosen version's
     volume id, the root's vnode and uniquifier (5.1, point 6, MISSING),
     and the mount-point node's id as its anchor; it holds the anchor
     chain (5.6.1, point 4). The volume in the key is the one this
     context resolved, so two contexts that resolve one mount point to
     different volumes get different root nodes, and everything below
     them gets different nodes too. The root node records no version:
     the version (RO, RW or BK) a crossing chose belongs to that
     context's binding (point 9), because one root node, keyed by a
     volume id, can be reached by contexts whose VL entries chose
     different versions for that id.
   - **A layer is never given a root node's id.** Every operation a
     layer addresses to the mount-point node that needs the volume (open or
     list the directory, look up a name in it, get its attributes once
     crossed) is served from the root node this context resolved. A name
     found in the root directory has the mount-point node as its parent
     (5.6.4, point 2). So a path's node id never changes when it is
     crossed, and the same node id leads each context to its own volume,
     which the layer serves per context as C18, point 4 requires of any
     node two contexts share.
   - **What a reply depends on** `[ADR 0004 C16.3: Firm]`. A reply served
     from a root node, or through a mount point, depends at submission on
     every node whose state it used: the root nodes, the directory that
     holds the mount point, the mount point, and each ancestor resolved
     again (point 9). A change recorded on any of them before submission
     stops the reply. The contract's lock set and ticket do not name these
     nodes yet ([vfs-contract.md](vfs-contract.md), section 4 and 5.9,
     point 1; Q14).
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
     crossing with `CellUnknown` (`not found`). So do `DiscoveryOff` and
     `NotLookedUp`: such a name can come only from the configuration,
     which does not hold it;
   - any other failure fails the crossing with `CellDiscoveryFailed`
     (section 7). It is never reported as "no such cell": the client does
     not know that (dns-client.md, 5.6.7, point 8).

   This specification caches neither. C12, point 3, says what the negative
   cache keeps.

   **A refused cell gets no call.** Opening or reading its directory, a
   lookup inside it, a crossing into it, and every operation on a node or
   handle retained inside it that uses the cell's state fail with
   `CellRefused` ([config-schema.md](config-schema.md), section 7). Two
   kinds of operation do not:
   - what the client answers itself still succeeds (5.6.3, point 4);
   - local clean-up completes locally, with no call: the binding operations
     that wait on nothing (`forget`, `release`, `release_directory`,
     `reclaim`, `cancel`, `pin`, `unpin`, `acknowledge` and `purge_failed`;
     [vfs-contract.md](vfs-contract.md), 5.8, point 3), and `unsubscribe`
     under its own checks (its 5.5, point 8).
8. **Grants on the way** `[ADR 0004 C22.6: Firm]` `[ADR 0004 C22.2: Firm]`.
   A step through a mount point consults the directory that holds it
   (lookup, [vl-fs-read.md](vl-fs-read.md), 5.7) and the target, whose right
   is the one a link's target needs there (Q1 settles which rights apply).
   For a mount point in a volume's root directory, the directory is the root
   node this context entered, not the mount-point or entry node the layer
   holds for it.
   - **Anything cached** (a lookup result, a kept target, a binding) is used
     only under the reader's current grant on the directory and, for the
     target, on the mount-point object at that data version. So a revoked
     right, an ACL change or a callback break stops the next step.
   - **Undecided:** the reader's own fresh fetch of the directory or the
     target decides (vl-fs-read.md, 5.7, point 7). If the reply leaves it
     undecided, the result serves this one request, the use that depends on
     it included (point 9), and neither it nor anything computed from it is
     kept.
   - **Denied:** no call is sent, and the step fails with `access`.

   The root entered is then read under its own status reply, as any
   directory.
9. **What is kept, and for how long** `[ADR 0004 C18.1: Firm]` `[ADR 0004
   C19.1: Firm]` `[ADR 0004 C20.1: Working]`. Three things, each a
   private entry of the requesting context and generation, charged to its
   budgets (C27), each with its own key and lifetime `[OWN]`:
   - **the decoded target**, keyed by the mount-point identity, the
     object's data version and this context's local epoch for the volume
     that holds it ([volume-incarnation.md](volume-incarnation.md), 5.6):
     a restored volume can repeat a data version with other bytes (C25,
     point 1). It is cached data of that object, and lives only while the
     context's grant on it is current (C22, C23), so a callback break, a
     new data version or an incarnation change ends it. It is kept only
     where the ordinary data cache may keep the object's data
     (volume-incarnation.md, 5.2, point 5 and 5.4, point 4; vl-fs-read.md,
     5.7, point 7); what is computed from a target that may not be kept
     serves this request only;
   - **the VL entry**, keyed by the cell and base name: the location
     cache, with its lifetime (C33, point 7);
   - **the binding** from the mount-point node, or a dynamic-root entry
     node (5.6.3, point 5), to the root node in this context, with the
     version it chose. For a mount-point node it is computed from the
     decoded target, the containing version (this context's own binding
     into the volume that holds the mount point) and the VL entry, by
     5.6.2's table; for an entry node, from its path kind (5.6.3, point
     1) and the VL entry only, since an entry node has no containing
     version. It is valid only while the entries it was computed from
     are current. The version chosen is held only in this binding, per
     context, never on a node.

   **The containing version is always this context's own** `[ADR 0004
   C18.1: Firm]` `[ADR 0004 C19.1: Firm]` `[ADR 0004 C20.1: Working]`
   `[OWN]`. A crossing of a mount point in a volume uses the version
   chosen by the requesting context's own binding into that volume, and
   never a version another context, or another request of a context
   without a credential, chose:
   - a context without a credential holds a binding only for the request
     that made it (C20, point 1); a later request that reaches a
     directory of that volume through a node still in the table, and
     crosses a mount point there, first resolves its way into that volume
     again in this request, from the nearest ancestor it holds a binding
     for, or from the dynamic root;
   - a request under a credential uses only a binding obtained with
     authentication in its own context (C19, point 1). If it has none for
     the containing volume, for example because its binding expired, it
     first resolves that volume's own entry into it (its mount-point or
     entry node) with authentication in its own context, in the same way,
     up the anchor chain as far as needed; point 10 applies to each of
     those lookups.

   **A retained node is used under a credential only on this context's own
   evidence** `[ADR 0004 C19.1: Firm]` `[ADR 0004 C18.1: Firm]`, and
   `[OWN]` for the form. A layer can hold a node that an unauthenticated
   lookup in another context found. A request under a credential uses a
   node (the object asked about, a directory, a mount point, a parent, or
   an ancestor resolved again) only if its context has evidence for the
   exact edge the node is used through (section 4):
   - the evidence is this context's own lookup of that name in that parent,
     or its own snapshot of that parent, obtained with authentication, giving
     that child, and usable now (point 8). It is a private entry of the
     context. The node's shared record is never evidence, and neither is
     evidence for another name of the same object. Reading the parent needs
     the parent's own evidence first, so the path is proven from the root
     down;
   - without it the operation fails with `NodeUnproven`, and nothing is
     sent. The layer looks the name up again, which runs in the request's
     own context;
   - a lookup result that may not be kept is no evidence for a later
     request. It must still serve the lookup and the use that depends on it
     within one request, or such an object could never be used;
   - a handle is checked once, when it is opened; its later operations rest
     on the handle's own authority (C13, point 1);
   - the dynamic root and its entry nodes are the client's own and need no
     evidence. For a root node the evidence is the binding.

   A contract operation names a node id only, so it does not say which edge
   it came through, and it has no way to carry a lookup and its use in one
   request. What the node table and the contract must provide is Q13.

   A context without a credential has no such evidence between requests
   (C20, point 1), and its answers rest on unauthenticated data in any
   case.

   **Each binding must lead to the root it is used for** `[OWN]`, from
   C18, point 1, and C19, point 1. Let the containing root be R_k, with
   the chain of entries that led to it: the dynamic-root entry node e_0
   into R_0, then mount points m_1 into R_1, …, m_k into R_k. A cached
   binding of this context is used for R_i only if the root node it
   leads to is R_i itself. When a binding is missing or expired and is
   resolved again, step by step from the nearest ancestor this context
   holds a usable binding for (or from e_0), each step must resolve, in
   the requesting context, to exactly R_i: same cell, same volume id,
   same root vnode and uniquifier, same anchor. If any step resolves to
   another root node R'_i ≠ R_i, the walk stops there and the request
   fails closed with `AnchorMismatch` (section 7), without crossing the
   mount point that was asked for and without using any binding below
   step i. The containing version used for the crossing is the one chosen
   by this context's binding into R_k, after that check.

   **Order and bounds.** 5.6.1, point 1's depth and repeat tests on the
   mount point being crossed run first, on R_k's stored chain, before any
   ancestor is resolved again, so a crossing that D2 refuses sends no
   call. A crossing that passes has d = depth of R_k at most
   `ns.mount.depth_max` − 1, so re-resolution walks at most the entry
   binding of e_0 and the d mount points of R_k's chain, and with the
   crossing asked for at most `ns.mount.depth_max` crossings in all,
   each counted in the request's visited set where 5.6.1, point 7
   applies.

   An entry is kept only when every reply it rests on (the target fetch,
   the status reply that granted it, the VL lookup) was obtained with
   authentication in that context; a request made under a credential
   uses only such entries and such replies (C19, point 1). A context
   without a credential keeps none of the three across requests: each of
   its requests fetches the target and asks the VL service again (C20,
   point 1). Nothing of the three is shared between contexts.

   **What does outlive a request** `[OWN]`, exactly: the node table's
   identity records (5.6.1, point 8), which are shared by every context and
   hold only a node's key, its parent, its anchor, its containing root and
   a root node's anchor chain. They carry no data, no status, no grant, no
   trust, no version choice and no binding: a node record says only that a
   path of these names led to an object with this key, and every use of it
   goes through this context's own grants (C22, point 6), its own evidence
   and bindings (this point), and the check that each binding leads to the
   root node on the path. Whatever Q13 adds to them must keep that true. So
   keeping them is not keeping "data from an unauthenticated call" (C20,
   point 1). A record that a forged reply made can still make a later
   request fail (`NodeUnproven`, `AnchorMismatch`, or, in the context that
   got the reply, `ParentChanged` of 5.6.4, point 2), but not succeed under a
   credential. The directory data a lookup reads (a directory object, a
   snapshot, a lookup result) is a cache entry under C18, point 1, and
   under C20, point 1 it lives, for a context without a credential, only in
   the request that fetched it; the cache's specifications apply that rule,
   and this specification relies on it.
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
    - at most `ns.mount.depth_max` crossings, and the entry into one cell
      root (point 9, "Order and bounds"). Where the core resolves links
      itself (SMB), a link's text can lead through more cell roots; the
      SMB specification bounds those, and the discovery count below holds
      there too;
    - per crossing: one read of the target (with 5.1, point 2's second
      fetch), one VL entry lookup, its `vl.get_addrs` calls
      ([vl-fs-read.md](vl-fs-read.md), 5.2), and at most one cell
      discovery. The entry into a cell root reads no target;
    - at most `ns.cell_discovery.per_request_max` cell discoveries in all,
      counted for crossings, for dynamic-root names and for ancestors
      resolved again. The count is checked before each one is started; past
      it the request fails with `CellDiscoveryLimit`;
    - retries are those of vl-fs-read.md, 5.9, and everything runs under
      the request's one deadline ([vfs-contract.md](vfs-contract.md), 5.8,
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
3. **`@cell` at the root** is looked up as the home cell's name (5.6.5,
   point 7); `.@cell` is not a substitution and is an ordinary name.
4. **No contact before need** `[ADR 0004 L32.4: Working]`. Lookup, get
   attributes and access on a dynamic-root entry are answered without
   contacting the cell, for a refused cell too: they are the client's own
   answer, not a request to the cell. Get-attributes on an entry node always
   answers with synthesised directory attributes, also once the cell root has
   been entered in this context `[OWN]`: L32, point 4 makes no exception, and
   it keeps `/afs` listings cheap whatever has been entered.

   **A proposal that needs an amendment** `[OWN]` (Q16). In this draft the
   first VL lookup is made when a name is looked up inside the entry, or
   when the entry is opened (`open_directory`), because the handle must be
   bound at open (5.6.4, point 3). So opening an entry contacts the cell.
   L32, point 4 lets contact start only at a read of the cell's directory or
   a lookup of a name inside it. The two do not agree, and amending L32,
   point 4 is the owner's to approve.
5. **Not a crossing.** Each dynamic-root name has its own **entry
   node**, IronAFS's own, keyed by the cell and the path kind (read-only
   or read/write), the same in every context; it plays the mount-point
   node's part (5.6.2, point 6): a layer is given it, it is the anchor of
   the cell root, and its binding to the cell root in each context is a
   binding of 5.6.2, point 9. Entering the cell root records an empty
   anchor chain (5.6.1, point 2). The two names have two entry nodes, so
   the two paths give different nodes even on one volume `[ADR 0004
   C11.1: Working]` `[OWN]`.

#### 5.6.4 `.`, `..` and an unresolved mount point

1. **`.`** is the node itself `[OWN]`.
2. **`..`** is never taken from a directory object's `..` entry, which
   is not verified ([directory-format.md](directory-format.md), 5.6,
   point 3) `[OWN]`. A lead says that at a volume's root that entry names
   the root itself (UNVERIFIED, 12.1); following it there would never lead
   out of the volume. The answer is:
   - for any node found by lookup in a directory, mount-point nodes
     included, it is the node a layer holds for that directory: for a
     volume's root directory, the mount-point node or dynamic-root entry
     node through which that volume was entered (5.6.2, point 6), never
     the root node; for any other directory, that directory's node. It is
     the node's current parent in this context (single parent, C11, point 3);
   - for a dynamic-root entry node, and for the dynamic root, it is the
     dynamic root.

   So no `..` answer is ever a root node.

   A node's current parent is kept in the table as long as the node is
   (5.6.1, point 8). A step to `..` crosses no mount point and changes
   no depth.

   **One parent, and no loop** `[ADR 0004 C11.3: Working]` `[ADR 0004 C18.1:
   Firm]` `[ADR 0004 C19.1: Firm]`, and `[OWN]` for the refusals. A server
   can name one directory in two places. Before an entry that leads to a
   directory or a mount point is given a node, it is compared with the current
   parent assignments that this context recorded in this credential
   generation:
   - if it names the entered volume's own root, the directory it stands in,
     or any ancestor of that directory in the volume, it is refused with
     `DirectoryCycle`;
   - if the object already has a node under the same anchor whose current
     parent is another one, it is refused with `ParentChanged`, and the
     assignment stays as it is.

   Another context's edge, authenticated or not, never refuses a fresh,
   authorised one, and decides neither its parent, its `..` nor its ancestors
   (C18, point 1; C24, point 6). The node's record is shared, so how each
   context gets its own parent is Q13.

   **A move.** A verified move (Q13) may retire the old assignment while the
   old node's record stays in the table, pinned by a node below it, a binding
   or an open handle (5.6.1, point 8). Until Q13 gives that, a directory
   renamed into another directory on the server fails closed under its new
   name, with `ParentChanged`, in a context whose old assignment is still
   current.

   Points 1 and 2 are for the core's own resolution, such as a link's text
   on SMB (5.6.1, point 7). A layer cannot ask for either name: the
   contract's `lookup` takes a `Name`, which is never `.` or `..`
   ([vfs-contract.md](vfs-contract.md), 5.2).
3. **An unresolved mount point** `[ADR 0004 C12.2: Working]`. A lookup
   that names a mount point returns its mount-point node (5.6.2, point 6)
   and does not cross it. Get-attributes on that node, while this context
   has no current binding for it (5.6.2, point 9), answers with the kind
   "mount point not yet resolved" ([vfs-contract.md](vfs-contract.md),
   5.7, point 1) and synthesised attributes, without fetching the target,
   without a VL lookup, and without minting any grant. Once crossed, it
   answers with the root node's attributes in this context. A layer
   presents both as a directory `[ADR 0004 L32.1: Working]`. Which values
   are synthesised is Q11.

   **Opening crosses** `[ADR 0004 C13.1: Firm]`. A crossing happens when
   the mount point is opened (`open_directory`) or a name inside it is
   looked up. The open resolves the target, authorises the reader on the
   root directory and binds the handle to that root node, the rights and
   the volume's incarnation. Later operations on the handle use that root
   or fail; they never cross again, whatever the target has become.
   Opening a dynamic-root entry does the same with the cell root, if Q16
   allows it. What the handle of a context without a credential is bound to
   is not settled (Q15), and no rule for it is given here.
4. **A mount point that fails to resolve** fails each operation that
   needs its root, with the error of section 7. It is never presented as
   an empty directory, a symbolic link or a file (C46, point 4).

#### 5.6.5 `@sys` and `@cell`

1. **Where substitution applies** `[ADR 0004 L34.4: Working]`. In the
   core's lookup of one name in a directory under `/afs`, the dynamic
   root included, on every surface except the replica. Not in a listing:
   a listing shows the directory's entries as they are `[OWN]`. At the
   dynamic root, which has no directory object, `@sys` is matched only
   against the names the root already lists, in memory, with no cell
   discovery, no DNS query and no grant check (the root is IronAFS's
   own, L32, point 4) `[OWN]`; `@cell` is point 7.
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
   asked (at the dynamic root, the home cell's entry). With no home cell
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
   is its specification's.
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
failure of section 7. A lookup never crosses a mount point; crossing
happens when an operation needs the volume behind it. The core reports a
mount point with the contract's kind for one that is not yet resolved, or
as a directory once crossed (5.6.4, point 3), never as a link or a file. A
layer shows it as a directory in both cases `[ADR 0004 L32.1: Working]`.

## 6. Arithmetic

| Id | Operation | Operands' range | Bound and result at overflow |
|---|---|---|---|
| A1 | the target's planned length against `ns.mount.target_max` (5.4, point 2) | the status record's `length`, a `u64` | compared in `u64`; never narrowed before the test; the narrowing to `usize` after it is `try_from` and cannot fail |
| A2 | depth d + 1 for the root entered (5.6.1, point 1) | d ≤ `ns.mount.depth_max` − 1 after the check | `checked_add` in `u8`; cannot overflow after the check |
| A3 | the suffix test, `len(volume part) − len(suffix)` (5.4, point 7) | the suffix length ≤ the volume part's length, tested first | computed only after that test, so it cannot underflow |
| A4 | the split at `:` (5.4, point 6) | indexes within the target | slicing by checked indexes from a search, never by arithmetic on input values |
| A5 | the list's total size, count × name length (5.2) | ≤ 16 × 64 | a constant; no arithmetic on input |

`[OWN]` for every row; each follows from the section it names.

## 7. Errors and failure

1. **Errors of this layer** `[OWN]`; tests assert the exact kind (coding
   standards rule 15). None carries the target's octets; a diagnostic
   shows the target only escaped (section 8):

   | Kind | When | Contract error (C46) |
   |---|---|---|
   | `MountTargetInvalid` | 5.4, points 2 to 8, with the reason (too long, empty, control octet, terminator, unknown type, separator, volume name, numeric, cell name) | `not supported` |
   | `FetchObjectMismatch` | 5.4, point 1: a reply no longer marks a mount point | `stale`, as [vl-fs-read.md](vl-fs-read.md), section 7 |
   | `MountDepthExceeded` | 5.6.1, point 1; and 5.6.1, point 7's total of crossings in one request | the loop error (Q6) |
   | `MountCycle` | 5.6.1, point 1; and 5.6.1, point 7's repeat in one request | the loop error (Q6) |
   | `LinkHopsExceeded` | 5.6.1, point 7 (SMB only) | the loop error (Q6) |
   | `VersionAbsent` | 5.6.2, point 4: on any row, or for a dynamic-root name, the version chosen has id 0 | `not found` |
   | the VL lookup's errors | [vl-fs-read.md](vl-fs-read.md), 5.9 and section 7 | as that specification maps them |
   | `VlEntryInconsistent` | 5.6.2, point 4: two versions with one id, or a site for a version whose id is 0 | `Protocol` |
   | `CrossCellUnsettled` | 5.6.2, point 3: a step that calls a cell without a capability for that cell; and, only until Q12 is answered, every crossing between two cells | `not supported` |
   | `CellRefused` | 5.6.2, point 7: an operation that uses the state of a refused cell; never local clean-up | `SecurityFloor`, with the refusal's reason in the side channel |
   | `CellDiscoveryLimit` | 5.6.2, point 11: one discovery too many in one request | `not supported`, until the contract has a value for an exhausted bound |
   | `CellUnknown` | 5.6.2, point 7: not a cell, or a cell that only the configuration could name and does not | `not found` |
   | `CellDiscoveryFailed` | 5.6.2, point 7: discovery ended without an answer | `busy` for the DNS client's `Busy`, `timed out` for its `Timeout`, else `unreachable` |
   | `NodeUnproven` | 5.6.2, point 9: a request under a credential, on a retained node, without its context's evidence for the exact edge | `stale` |
   | `DirectoryCycle` | 5.6.4, point 2: an entry that names the root, its own directory or an ancestor | `Protocol` |
   | `ParentChanged` | 5.6.4, point 2: a directory or mount point that already has another current parent, recorded by the same context and generation | `stale` |
   | `AnchorMismatch` | 5.6.2, point 9: a binding, cached or resolved again in this context, leads to a root node other than the one the path reached | `stale` |
   | `LocationUnauthenticated` | 5.6.2, point 10: a request under a credential, and no VL lookup with authentication available | `SecurityFloor` (C46, point 1: a permission error to applications, with the cause in the side channel) |
   | `SysnameNoMatch` | 5.6.5, point 3, or an empty list | `not found` |
   | `HomeCellUnset` | 5.6.5, point 7 | `not found` |

2. **Fail closed.** A refused or failed crossing serves nothing from the
   volume it would have entered and caches nothing about it (5.6.1, point
   5). The mount point itself stays a directory entry whose crossing
   fails; it is never shown as a link, a file or an empty directory
   (C46, point 4).
3. **No panic** is reachable from any target, chain or list (coding
   standards rule 1).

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
| A mount-point cycle, or a chain deep enough to exhaust the node table or the stack | the depth and repeat checks before any fetch (5.6.1, point 1); the chain is fixed-size and inline (5.6.1, point 4); resolution is iterative per crossing, never recursive across crossings `[OWN]` |
| A user who may create symbolic links making a "mount point" from link text | classification by the server's marker only, on the plan and on the reply, never by content (5.4, point 1) |
| A target that smuggles a path, a second separator, a substitution or an encoded octet | the grammar refuses `/`, a second `:`, `#`, `%` and `@` in a base name, every control and non-ASCII octet, and every form it does not name (5.4) |
| A target naming any cell, to make the client send DNS queries for chosen names | one discovery per crossing and `ns.cell_discovery.per_request_max` per request, through the negative cache, only where discovery is enabled (5.6.2, points 7 and 11). A residual stays: a fileserver can make a client look up a name once per negative-cache lifetime, as a user typing a path can |
| A chain of targets that makes one request send many calls | the bounds of 5.6.2, point 11, and the request's deadline |
| Directory entries that form a loop, or give one directory two parents, to pin nodes for ever or to misdirect `..` | both are refused before a node is made, and one context's edge never refuses or decides another's (5.6.4, point 2; Q13). A residual stays within one context and credential generation: a wrong parent recorded first makes the true path fail while that assignment is current |
| One cell's identity or tokens used in another cell | the context is the caller's for each cell, and that cell's admission rules run before any call; each step that calls a cell needs a capability for that cell, a direct entry from the dynamic root included (5.6.2, point 3) |
| A right lost, or an object changed, while a reply is on its way | the reply depends at submission on every node it used (5.6.2, point 6) |
| A mount point changed between an open and a read | the open binds the root, the rights and the incarnation (5.6.4, point 3); without a credential, not settled (Q15) |
| A server naming a directory of its choice as a volume's root | no byte a peer controls establishes the root (5.1, point 6) |
| Steering a path to the read/write version, or a backup, against the administrator's layout | the selection follows the target's own marks, the containing version and only the VL entry's read-only id (5.6.2); a VL entry that contradicts itself is refused before it is cached or compared (5.6.2, point 4); one that hides every read-only site makes the read-only path fail, never fall back to the read/write version (5.6.2, point 5); a version id of 0 is refused on every row (5.6.2, point 4). A forged target or VL entry under the null class can still choose the volume for that one unauthenticated request: the null class's residual (N5; O23; A13) |
| Unauthenticated location or target data steering an authenticated path | kept entries rest only on replies obtained with authentication in that context, and a request under a credential uses only those (5.6.2, point 9; C19, point 1); without an authenticated VL lookup the crossing fails closed with `LocationUnauthenticated` (5.6.2, point 10); a context without a credential keeps no target, VL entry, binding, version choice or data beyond the request (C20, point 1); only the shared node table's identity records outlive it, and they carry no trust, version or binding (5.6.2, point 9). A request under a credential uses a retained node only on its own evidence for the exact edge, never for another name of the object, else `NodeUnproven` (5.6.2, point 9); a credentialed crossing inside a volume first resolves its own authenticated binding into it, and every binding, cached or resolved again, must lead to the root node already on the path, else `AnchorMismatch` and no crossing (5.6.2, point 9) |
| A cached target outliving the mount point's change or the reader's right | the decoded target is that object's cached data, used only under the reader's current grant at that data version; a callback break, a new data version, an incarnation change or a revoked right ends it (5.6.2, points 8 and 9) |
| Links that climb with `..` and re-cross mount points to multiply work (SMB) | one visited set for the whole request, refusing any repeated mount point or link, and capping total crossings and hops (5.6.1, point 7) |
| Silently serving a read/write volume when the read-only sites fail | no silent change of version (5.6.2, point 5) |
| One context's resolution used for another | resolution is per context; root node keys carry the volume each context resolved, and the binding from a mount-point node to a root node, with the version it chose, is per context; a crossing uses only its own context's containing version, and a root node holds none (5.6.2, points 6 and 9; C11, point 9) |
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
| C8, point 1 | 5.6.2, point 3; Q12 | R6 (10.5) |
| C11, point 1 | 5.6.1, points 1, 4 and 8; 5.6.2, point 6; 5.6.3, point 5 | N3, N4, N6, R4 (10.5) |
| C11, point 3 | 5.6.4, point 2; 5.6.1, point 8; Q13 | N4, N5, N14, N17 (10.5) |
| C11, point 5 | 5.6.2, points 2, 4 and 6 | V1, V2, V14 (10.5) |
| C11, point 8 | 5.6.1 | D1 to D5 (10.5) |
| C11, point 9 | 5.6.2, points 6 and 9 | N1, N6 (10.5) |
| C12, points 1 and 2 | 5.6.3; 5.6.4, point 3 | R1, R2 (10.5) |
| C12, point 3 | 5.6.2, point 7; 5.6.3 | V9, V12, V15 (10.5) |
| C13, point 1 | 5.6.4, point 3, under a credential; without one, not settled (Q15) | N15 (10.5) |
| C16, point 3 | 5.6.2, point 6, once the contract provides it (Q14) | N12 (10.5) |
| C18, point 1 | 5.6.2, point 9; 5.6.4, point 2 | N1, N2, N7, N9, N10, N13, N14, N16 (10.5) |
| C18, point 2 | 5.6.2, point 3 | N11 (10.5) |
| C19, point 1 | 5.6.2, points 9 and 10; 5.6.4, point 2; Q13 | N2, N8, N9, N14 (10.5) |
| C20, point 1 | 5.6.2, point 9; for a handle, not settled (Q15) | N2, N10 (10.5) |
| C22, point 2 | 5.6.2, point 8 | N16 (10.5) |
| C22, point 6 | 5.6.2, point 8; 5.6.5, point 4 | N7, Y5 (10.5) |
| C40, point 3 | 5.6.2, point 3; Q12 | N11, R6 (10.5) |
| C46, point 4 | 5.6.4, point 4; section 7, point 2 | T1 to T11 (10.3); F1 to F3 (10.5) |
| L32, point 1 | 5.7; 5.6.4, point 3 | R2 (10.5) |
| L32, point 3 | 5.6.1, points 1 and 7 | D1 to D5 (10.5); L1 (10.5, SMB, later) |
| L32, point 4 | 5.6.3, point 4, for lookup, get attributes and access. Not kept for an open, which this draft has contact the cell: an amendment is needed (Q16) | R1, R5 (10.5) |
| L34, point 4 | 5.6.3, points 1 and 3; 5.6.5 | R3, Y1 to Y10 (10.5) |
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
| T2 | the empty target | empty | 5.4, point 2 |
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
one context does the lookups. A case that crosses a mount point or enters a
cell runs once the gate of 5.6 is lifted. Until then one case stands for them:
with a synthetic cell configured, opening its dynamic-root entry, or a lookup
inside it, fails with `not supported`, and nothing is sent. No mount-point
node can be reached while the gate is closed, so the same guard on a mount
point is a unit test with an injected node. A case that crosses into another
cell (V5's first target, V9, V12, V13, V15's crossing, N11) is a requirement
on Q12's answer: the caller then has a capability for each cell called.

**Depth and cycles (C11, point 8; the owner's bound):**

- **D1 crossing 32 is allowed.** A cell root (`root.cell`) holding mount
  point `m1` to `v1`, whose root holds `m2` to `v2`, and so on to `m32`
  to `v32`. A lookup of a file in `v32`'s root succeeds; that root's
  depth is 32 and its chain is `m1` to `m32` in order.
- **D2 crossing 33 is refused.** As D1, with `v32`'s root holding `m33`
  to `v33`. A lookup through `m33` fails with `MountDepthExceeded`, and
  no target fetch and no VL lookup for `m33` is sent.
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
  103 then failing: the crossing fails with `offline`; no RW fetch is
  sent.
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
- **V9 unknown cell.** `#unknown.example:v1`, with discovery off: fails
  with `not found`, no DNS query; with discovery on and a negative
  answer: one query, then the negative cache answers a repeat.
- **V12 failed discovery.** As V9 with discovery on, and the query times
  out: the crossing fails with `timed out`, never `not found`, and the
  negative cache stays empty.
- **V13 discoveries are bounded.** Thirty-two nested mount points, each
  naming another cell that only discovery finds: a request that crosses
  them all starts at most 33 discoveries, the cell root's own included,
  and a 33rd crossing starts none (D2). On SMB: 32 mount points and 32
  links in turn, each leading to a cell not seen before, the links through
  `/afs`: the 34th discovery is not started, and the request fails with
  `CellDiscoveryLimit`.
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

- **N1 per context.** Two contexts whose VL answers for `v1` differ (one
  sees a replicated `v1`, the other not): one mount point gives one
  mount-point node and two root nodes with different volume ids in their
  keys, and each context's binding holds its own version.
- **N2 nothing kept without a credential.** An anonymous context crosses
  `m1` twice: two target fetches and two VL lookups; an authenticated
  test context crosses it twice: one of each, while the entry lives.
- **N3 two paths, two nodes, two identities.** `v1` mounted by `m1` in
  `root.cell` and by `m2` in `v2`: its root has two root nodes with
  different anchors; the chain through `m1` holds `m1`, the chain
  through `m2` holds `m2`, and neither is a repeat (5.6.1, point 3). One
  mount point reached by two paths (`m1` reached again below `v2`
  through another mount point to `root.cell`) has one identity, and
  crossing it a second time in one chain is `MountCycle` (D3).
- **N4 ancestors stay.** At depth 20, the status and data of every
  directory and mount point above are evicted, every binding above has
  expired, and the OS has forgotten every node but one file in the
  depth-20 volume: the identity records of its parents, its containing
  root and every root node and mount-point node above stay in the table
  (5.6.1, point 8). With the path `/afs/<cell>/m1/…/m20/f` (no other
  directories), that is exactly 44 records: the dynamic root, the entry
  node, 20 mount-point nodes, 21 root nodes and the file, within the bound
  2n = 44 for n = 22 components. The depth-20 root's chain is unchanged
  (extended on to depth 32, D2's refusal of the 33rd still fires, with no
  call sent), and `..` from that file walks back to `/afs` without a
  server's `..` entry and without ever returning a root node. For a
  context without a credential, a crossing of a mount point in the
  depth-20 volume first resolves its 21 expired bindings again, the
  `/afs/<cell>` entry binding into the cell root and `m1` to `m20`, each
  checked to lead to the root node already on the path (5.6.2, point 9).
  Under a credential it fails with `NodeUnproven`: the evidence went with
  the directories. Once the file is unpinned and forgotten, the ancestors
  may be removed; a later walk makes each root node again with the same
  chain.
- **N5 `..`.** With `m1` in `root.cell`'s root directory, mounting
  `v1`: `/afs/<cell>/m1/..` is the `/afs/<cell>` entry node, never
  `root.cell`'s root node; `m1/f/..`, for a file `f` in `v1`'s root
  directory, is `m1`'s mount-point node, never `v1`'s root node, also
  when the root's own `..` entry names the root itself (12.1); a
  directory `d` below `v1`'s root gives `d/f/..` = `d`; `/afs/<cell>/..`
  is `/afs`; a directory object whose `..` entry names another vnode
  changes none of these answers.
- **N6 one node id per path.** A lookup of `m1` returns the same node id
  before the crossing, after it, and in a second context whose crossing
  reached another volume; the two contexts list different contents
  under it, and their root nodes differ (C11, point 9).
- **N7 cached target lifetime.** An authenticated test context crosses
  `m1`, then: a callback break on `m1`'s object makes the next step fetch
  the target again; an ACL change that removes the right the target read
  needs makes the next step fail with `access`; an incarnation change of
  the volume that holds `m1`, with the object's data version unchanged,
  makes the next step fetch the target again; a lookup grant lost on
  the directory holding `m1` makes the step fail before the target is
  used; `#v1` and `%v1` mount points in one directory each keep their
  own binding.
- **N8 no unauthenticated input on an authenticated path.** In the
  simulator, an authenticated context whose VL lookup can be made only
  without authentication: a lookup inside `/afs/<cell>` and a crossing
  of `m1` each fail with `LocationUnauthenticated`, reported as
  `SecurityFloor`; no null-class VL lookup is sent for that request,
  nothing is kept, and the same context with an authenticated VL model
  succeeds (5.6.2, point 10; C19, point 1).
- **N9 a version chosen by another context is never used.** `v1` is
  replicated, with read-only id x. An anonymous context crosses mount
  point `m` (target `#v1`) and receives a forged VL entry naming x as its
  read/write id and no read-only id, so its binding chooses RW for volume
  x. An authenticated context crosses the same `m` with an authenticated
  entry and chooses RO for x: both reach the one root node keyed by x. The
  authenticated context then crosses `#subvol` in `v1`, with `subvol`
  replicated: it reaches `subvol`'s RO version (its own containing
  version, row S5), never RW. Repeated with the anonymous crossing after
  the authenticated one, and with the authenticated context starting from
  a node of `v1` that the anonymous context's lookup made: it fails with
  `NodeUnproven` until the authenticated context has looked the name up
  itself, and then the result is the same (5.6.2, point 9). Then with
  `v1`'s read-only id x and read/write id y distinct: the anonymous
  context's forged entry (read/write id y, no read-only id) enters the
  root node keyed by y, and the OS keeps a directory `d` there; the
  authenticated context, starting from `d`, fails to cross a mount point
  in it with `NodeUnproven`. If its own earlier entry had named y, so that
  it has evidence for `d`, and its current one names x ≠ y, the crossing
  fails with `AnchorMismatch`. In both cases nothing is crossed, and no
  private entry of the authenticated context (no target, VL entry,
  binding, grant or data) is kept in the volume keyed by y. The shared
  identity records of `d` and of the root node keyed by y stay in the node
  table (5.6.1, point 8) and answer nothing under a credential. The same
  holds when the forged entry names another volume z of the cell. Last,
  with the right root: `v1`'s root holds `d` naming directory (11,1), and
  a forged anonymous reply maps `d` to the real directory (13,1) of `v1`.
  The authenticated context, with grants on both, crosses mount point `n`
  from the retained node (13,1): `NodeUnproven`, no call. After its own
  lookup of `d` it is at (11,1). The same when the forged entry names a
  real mount point instead of `d`. Then with a warm proof: `v1`'s root also
  holds `e`, which truly names (13,1), and the authenticated context has
  looked up `e`. The forged reply for `d` gives the same node (13,1). An
  operation of the authenticated context that comes through `d` fails with
  `NodeUnproven`, with no call; one that comes through `e` succeeds.
- **N10 no version kept across anonymous requests.** An anonymous
  context crosses `m` (target `#v1`) (request 1) and the OS keeps a
  subdirectory `d` of `v1`. Request 2 crosses `#subvol` in `d`: it
  fetches `m`'s target and asks the VL service for `v1` again before it
  chooses `subvol`'s version; nothing from request 1 decides it (C20,
  point 1). With `v1`'s read-only id x and read/write id y distinct, and
  request 1's forged entry having entered the root node keyed by y:
  request 2 resolves `m` to the root node keyed by x, and its crossing
  in `d` fails with `AnchorMismatch`.
- **N11 two cells, two identities.** A caller is A in `a.example` and B in
  `b.example`, and crosses `#b.example:v`. The target is read as A; the VL
  lookup and the root of `v` are asked as B; no call to `b.example` carries
  A. The request uses one capability for each cell, both from the one
  caller. With no token for `b.example` and its marker set, the crossing
  fails with `TokenRequired` and nothing is sent to `b.example`. With A
  alone unable to read `v`, the crossing still succeeds.
- **N12 a break before submission.** A reply to a lookup of `f` through
  `m` is ready. Before it is submitted, a break is recorded on `v1`'s
  root; then, in further runs, on the directory that holds `m`, on `m`,
  and on an ancestor resolved again. The reply is never delivered.
- **N13 a target that may not be kept.** The volume that holds `m` stays
  marked as being released. The site answers `#v1`, then `#v2` at the same
  data version. An authenticated context looks up `m` and a name inside it in
  one request, twice: the first reaches `v1`, the second `v2`. After each,
  the context holds no lookup result, target or binding for `m`.
- **N14 directory loops.** `v1`'s root names A as `a`, A names B as `b`,
  and B names A as `back`: the lookup of `back` fails with
  `DirectoryCycle`, and `a/b/..` is A. An entry in A that names `v1`'s
  root fails the same way. If the root also names B, and that name is
  looked up first, A's entry `b` fails with `ParentChanged`. After the
  layer forgets every node, none stays. Then across contexts: one context's
  reply places directory D under P1, and the layer keeps a file below D and
  forgets D. A second context's own fresh, authorised lookup finds `d` in P2
  naming D: it succeeds, and its `d/..` is P2. The same whether the first
  context is anonymous or authenticated.
- **N15 open binds.** An authenticated context opens `m` while it names
  `v1`; then `m` is changed to `v2`. While `v1`'s root, the rights and the
  incarnation stay valid, a read on the handle lists `v1`; a new open lists
  `v2`. In a second run, `v1` is restored and the context has recorded the
  incarnation change: a read on the old handle fails with `stale`. Both runs
  again for an open of `/afs/<cell>`, if Q16 allows it.
- **N16 undecided rights.** The evaluator cannot decide the target read, and
  the server returns the target: the crossing succeeds for that request, and
  the next one fetches again. With the read denied, no fetch is sent. An
  authenticated context whose lookup right on a directory stays undecided
  looks up `d` there and gets its attributes in one request: it succeeds,
  every time with a fresh lookup, and no evidence for `d` is kept.
- **N17 a rename under an open handle.** An authenticated context opens
  directory D as `P1/d`; the handle pins D's old record. The server renames D
  to `P2/d`. The same context's fresh lookup of `P2/d` succeeds by a verified
  move (Q13), and its `..` is P2, while the handle stays open and the old
  record stays in the table. When the move cannot be verified, the lookup
  fails with `ParentChanged`.

**The dynamic root (C12, L32, L34):**

- **R1 no contact.** A listing of `/afs`, and lookup, get attributes and
  access on `/afs/<cell>` and `/afs/.<cell>`, send no packet.
- **R2 unresolved mount point.** Get attributes on `m1` before crossing
  returns a directory's synthesised attributes, with no target fetch and
  no VL lookup; opening `m1` crosses it.
- **R3 both names.** A listing of `/afs` shows `<cell>` and `.<cell>`
  for each cell; `/afs/<cell>` reaches `root.cell` RO when replicated,
  `/afs/.<cell>` reaches its RW version.
- **R4 different nodes.** `/afs/<cell>` and `/afs/.<cell>` on an
  unreplicated `root.cell` reach one volume id with two anchors: two
  node ids.
- **R5 a refused cell.** The layer keeps `/afs/b.example` and a directory
  inside it; a reload then refuses the cell. Lookup, get attributes and
  access on the entry still answer, and `@cell` still reaches it when it is
  the home cell. Opening it, a lookup inside it, and a get-attributes or a
  read on the kept directory fail with the refusal's reason. `forget`,
  `reclaim` and `unpin` of the kept directory, and `release_directory` of a
  handle opened on it before the reload, complete as they always do, and the
  references are gone. No packet is sent.
- **R6 a capability for another cell.** `b.example` is configured with its
  servers. With a capability for `a.example` only, opening `/afs/b.example`
  and a lookup inside it fail with `CrossCellUnsettled`, and no packet is
  sent. A lookup of `b.example` in `/afs` and a get-attributes on its entry
  node still answer.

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
- **Y7 `@cell`.** With home cell `h`, `/afs/@cell` reaches `/afs/h`;
  with none configured, `not found`; `/afs/.@cell` is an ordinary name.
- **Y8 empty default.** With no administrator's list and the default
  still MISSING (5.6.5, point 10), `@sys` fails with `not found`.
- **Y9 not in targets.** A target `#@sys` is `MountTargetInvalid` (T7).
- **Y10 at the dynamic root.** List `[a, b]` with `b` a listed cell:
  `/afs/@sys` reaches `/afs/b` with no packet sent; with neither listed,
  `not found`, with no DNS query.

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

**SMB, later (L32, point 3):**

- **L1** (with the SMB specification) a link loop and a chain of 33 link
  hops are each refused with the loop error, and a crossing reached
  through a link keeps its depth count. Thirty-two links, each climbing
  with `..` back to the cell root and re-crossing one mount point: the
  second crossing of a mount point already in the request's visited set
  is refused, and no request crosses more than 32 mount points in all.

### 10.6 Gaps

- Every golden target, and the terminator cases T4: section 13, Q1.
- D1 to D6, V1 to V15 and N1 to N17 need the simulator's VL and
  fileserver models (#96) and the node table (#91).
- No case that crosses a mount point or enters a cell runs before the gate of
  5.6 is lifted.
- No crossing case passes against a real cell before Q1 and Q2 here, and
  Q8 of [vl-fs-read.md](vl-fs-read.md), are settled.
- L1: the SMB specification.

## 11. Revisit if

From the working decisions this rests on:

- **C11:** the M2a kernel tests show a kernel mishandles two node ids for
  one file under different anchors, or a layer needs node ids that
  outlive the daemon.
- **C12:** a supported desktop's indexer or file manager still contacts
  cells from a listing of `/afs`, measured in M2a.
- **C20:** measurements of anonymous reads of public cells show the
  refetch cost matters to users, and a design is shown that keeps C19.
- **C46:** a layer's error mapping cannot express a contract error
  without losing what the user needs to act on it (Q6).
- **L32:** an indexer or backup tool on a target OS ignores the
  exclusions, or acceptance tests find a traversal loop the bounds miss.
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
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md): constraint 4; A13; C4, C6, C8, C11, C12, C13, C16, C18, C19, C20, C22, C23, C24, C25, C27, C33, C40, C46 ([part 1](../adr/0004-architecture-1-core.md)); L5, L27, L32, L34, L35, L37, L41 ([part 2](../adr/0004-architecture-2-os-layers.md)); O23, O50 ([part 3](../adr/0004-architecture-3-operations.md)); N5 ([part 4](../adr/0004-architecture-4-negotiation.md)) | 1, 2, 5, 8, 9, 11 |
| D2 | DECISION | The owner's decision of 2026-11-20 on the mount-chain bound (crossing 32 allowed, 33 refused, a repeat refused at any depth), recorded in issue #80 | 1, 5.2, 5.6.1 |
| D3 | DECISION | [vl-fs-read.md](vl-fs-read.md), [directory-format.md](directory-format.md), [volume-incarnation.md](volume-incarnation.md), [dns-client.md](dns-client.md), [config-syntax.md](config-syntax.md), [config-schema.md](config-schema.md), [vfs-contract.md](vfs-contract.md) and [fuse-codec.md](fuse-codec.md) | 2, 4, 5, 7, 8, 10, 13 |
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
Q1 and Q2 block all code written from 5.1 and 5.4, and every crossing. Q12
to Q16 are the gate of 5.6: they block every crossing and every entry into a
cell until they are answered and every amendment the answers need has landed.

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
  they are the same in every volume. Blocks every root node (5.1, point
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
    decision: the owner's, through the ADR process.
  - **(c) Keep failing closed.** Authenticated users cannot cross mount
    points on real cells until rxgk or another authenticated location
    source exists.

  **Recommendation: (a)**, with the lab check scheduled as part of M2b's
  rxkad work (the VL lookups of vl-fs-read.md gain an authenticated
  variant in its M2b revision); take (b) to the owner as an ADR
  amendment only if the lab shows a supported VL server refusing
  authenticated lookups. (c) is the interim state, not a choice, since
  it blocks M2b's purpose.
- **Q11. The synthesised attributes.** C12, point 2, and L32, point 4,
  have the core answer for a mount point not yet crossed, and for a
  dynamic-root entry, with synthesised attributes. The contract has a
  kind for the first, but gives no value for the size, mode, owner, times
  or data version of either, and its 5.6, point 7, lets no field be filled
  with a default. Recommendation: the contract (#67) lists the synthesised
  values and marks them as such, so that no application takes them for a
  server's. It is a contract decision, not this specification's. No
  measurement is needed.
- **Q12. Entering a cell with the right capability.** The caller has one
  context per cell (C40, point 3), and a caller capability, a private entry
  and a submission ticket each name one context
  ([vfs-contract.md](vfs-contract.md), section 4, 5.3 and 5.9). The contract
  does not say for which cell it mints a capability. This covers a direct
  entry from the dynamic root and a crossing between two cells. The answer
  must meet these requirements:
  - the core mints the capability for the entered cell, from the operating
    system's statement of the caller; a layer never names the context (C8);
  - no call to a cell is made in the context of another cell; a request that
    calls two cells has a capability for each;
  - a binding between two cells has one owning context, and ends when either
    context's generation does;
  - a submission checks the generation of every context the reply used.

  Recommendation: one capability per cell, minted from the same statement,
  and the entered cell's context owns the binding. The contract's
  operations take one capability each ([vfs-contract.md](vfs-contract.md),
  5.4), so it must say how a request gets the second. It is a decision for
  the contract. No measurement is needed.
- **Q13. What the node table and the contract must provide** (#91, #67), for
  5.6.2, point 9 and 5.6.4, point 2. The answer must meet these requirements:
  - **the exact edge:** an operation under a credential can tell which edge
    it uses, also when two names lead to one node, and finds this context's
    evidence for that edge;
  - **use without keeping:** when a lookup result may not be kept (an
    undecided right, a volume being released or not recorded), the lookup and
    the use that depends on it are served in one request. A mark that
    authorises a later use is itself retained lookup evidence, whatever it
    holds, so it is not a way round this;
  - **a parent per context:** each context gets its own current parent, `..`
    and ancestors for a node, though one record and one node id are shared
    (5.6.2, points 6 and 9). If that needs a node per context, the answer
    says what becomes of C11, point 3 and of N6. It also says what a context
    without a credential may keep of an edge (C20, point 1);
  - **a move:** how a directory renamed on the server gets its new parent
    while its old record stays pinned, using only rights
    the caller has, and never placing a node below itself.

  No recommendation yet: it is the node table's design. No measurement is
  needed.
- **Q14. Submission through a mount point.** The contract's lock set and
  ticket name only the nodes a layer knows, not the ones 5.6.2, point 6
  requires. Recommendation: the contract (#67) adds every node whose cached
  state a reply used to both. It is a contract decision; no measurement is
  needed.
- **Q15. A directory handle without a credential.** C13, point 1 (Firm) binds
  every handle to the rights at open and the volume's incarnation. C20, point
  1 (Working) keeps nothing from an unauthenticated call beyond its request,
  and [volume-incarnation.md](volume-incarnation.md), 5.4, point 1, keeps its
  values nowhere. So the handle has nothing to be bound to, and a volume
  restored under the same root file id between open and read would not be
  noticed. It blocks every anonymous `open_directory` inside a cell, and with
  it the anonymous listing M2a needs. Options:
  - **(a)** the handle holds the rights and the incarnation values of its own
    open, for that handle only, and each read compares its own reply with
    them and fails with `stale` on a difference. It amends C20, point 1 and
    volume-incarnation.md. A forger on the path can still make them agree;
  - **(b)** the handle of a context without a credential is bound to less.
    It amends C13, point 1, a Firm point;
  - **(c)** such an open is refused. No amendment, and no anonymous listing.

  Recommendation: (a), since it leaves the Firm point as it is. The owner
  decides. No measurement is needed.
- **Q16. Contact when a cell's entry is opened.** C13, point 1 (Firm) binds a
  handle at open, which needs the cell root and so a call to the cell. L32,
  point 4 (Working) lets contact start only at a read of the cell's directory
  or a lookup of a name inside it. It blocks opening `/afs/<cell>`.
  Options: amend L32, point 4 to add the open of the cell's directory; or
  keep it, with a handle that is bound at its first read, which C13, point 1
  does not allow as it stands. Recommendation: amend L32, point 4. The cost
  is that a program that opens the entry and reads nothing contacts the cell.
  The amendment is the owner's to approve. No measurement is needed.

## 14. Review

The review record is
[2026-11-21-m2a-80-namespace](../reviews/2026-11-21-m2a-80-namespace.md).
