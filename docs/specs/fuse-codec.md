<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The FUSE codec

Status: draft (2026-11-21). Raised in issue #92.

Kind: protocol. Class: S. The kernel's requests reach this decoder from
every local process that touches `/afs`, so it is a decoder of untrusted
input, and the INIT reply it builds decides which kernel caches and
privileges the mount has ([README](README.md), "Review class per kind").

Sections keep their numbers once the specification is reviewed. Labels
follow [README](README.md), "Labelling claims". Source ids (E70 to E74)
are rows of the register of editions; section 12 lists them.

## 1. What this implements

[ADR 0020](../adr/0020-personal-read-only-mount.md) provides for a mount without `allow_other` and its own kernel
qualification. This codec supplies the same wire checks.

ADR 0004, overview, constraint 4 (a constraint of the whole ADR; it
changes only with the ADR):

> **Untrusted input everywhere:** fileserver replies, callbacks, XDR,
> local IPC, configuration, requests from the operating system, and SMB
> messages before authentication. No panics, checked arithmetic and byte
> limits apply to all of it (coding standards rules 1 to 3).

ADR 0004, L1 (**Firm**), its first sentences up to the list, and point 2:

> Each OS layer decodes a request, attaches the caller the OS reports (or
> binds the request to an authority the core already checked), translates
> names and metadata, calls one core operation, and encodes the reply. On
> every OS a layer never:
>
> 2. turns an error into success, an empty or short listing, zero bytes or a
>    made-up attribute;

ADR 0004, L2 (**Working**), points 1 to 4 and 6:

> 1. The Linux layer speaks the FUSE kernel protocol directly over
>    `/dev/fuse`, in IronAFS's own code, and runs inside `ironafsd`.
> 2. The wire floor is protocol 7.23. The layer negotiates up to what the
>    kernel offers.
> 3. Features are detected from the INIT flags and from per-operation replies,
>    never from the minor number alone.
> 4. The layer never answers `ENOSYS` to ACCESS, nor to an operation that a
>    volume could later support.
> 6. FUSE passthrough is not used.

ADR 0004, L3, point 2 (**Firm**):

> 2. As a second barrier, the attribute mapping clears set-uid and set-gid
>    bits and never presents a device node.

ADR 0004, L4 (**Firm**), points 1 and 3, and the first sentences of
point 2:

> 1. The FUSE writeback cache is never enabled.
> 2. Shared writable mappings are refused. Shared read-only mappings are
>    refused too while direct I/O is set (context, point 5; L5).
> 3. The kernel's own permission checks are never used in place of the
>    core's: no `default_permissions`, and no POSIX ACL negotiation.

ADR 0004, L5 (**Working**), points 1 to 3:

> 1. The mount uses `allow_other`. Without `default_permissions`, LOOKUP is
>    where traversal is enforced, so entry and attribute timeouts start at
>    zero.
> 2. Every open uses direct I/O.
> 3. The layer never sets the keep-cache or cache-directory open flags.

ADR 0004, C38 (**Working**), points 1 and 3:

> 1. Inside IronAFS, wall time is one signed 64-bit type (seconds and
>    nanoseconds since 1970). Boot and awake time are 64-bit nanoseconds. No
>    32-bit time exists outside the wire codecs.
> 3. Conversion never sign-extends by accident and never wraps. A value the
>    wire field cannot carry is refused with the "out of range" error
>    (C46, point 1); for example, a file time the server cannot store is
>    refused at store, not truncated.

ADR 0004, C46 (**Working**), point 4:

> 4. **A failure never looks like success:** never an empty or short
>    listing, zero bytes or a made-up attribute.

ADR 0016, point 2, says how this and L1, point 2, read for access and
change times that the server does not supply.

ADR 0004, N43 (**Working**):

> 1. On Linux FUSE, no operation that a volume capability (N42) could enable
>    is answered `ENOSYS`.
> 2. Such a request is answered with a per-operation "not supported" error
>    instead.

ADR 0004, N46 (**Working**), point 1:

> 1. Reserved in the layer contract (C7), refused with "not supported"
>    until the volume's capability offers them: copy-range with a clone flag
>    (an atomic clone only with the capability); allocate and punch;
>    extended-attribute writes; the named-stream selector; rename flags
>    (no-replace only with an atomic capability).

ADR 0004, N47 (**Working**), point 6:

> 6. A creation time records whether the server supplied it. A layer
>    synthesises one from the modification time only when the server gives
>    none.

ADR 0004, O50 (**Working**), the heading of point 1, whose list does not
bear on the codec:

> 1. **Core and Linux, read-only and unauthenticated (M2a).**

The contract between the core and the layers (`vfs-contract.md`, issue
#67) leaves four points to this codec: the Linux error column's re-check
(its section 13, Q8), Linux's name and extended-attribute limits (its Q6),
the reply to an interrupt (its 5.8, point 7), and the kernel's answer to a
notification for an uncached entry (its 5.10, point 4). Sections 5.7,
5.8 and 13 take them up.

## 2. Scope

1. **Covered:** the request header; the opcode table and which requests
   take no reply; INIT: decoding, version negotiation, the INIT-flag
   allowlist and never-list, the function that selects the reply flags,
   and the reply; decoding of the requests a read-only mount needs
   (LOOKUP, FORGET, BATCH_FORGET, GETATTR, STATX, READLINK, OPEN, OPENDIR,
   READ, READDIR, RELEASE, RELEASEDIR, FLUSH, STATFS, ACCESS, INTERRUPT,
   DESTROY); the replies to those that take one, each reachable only
   through its request's reply token; the mapping of the contract's errors
   to Linux error numbers; and the error a read-only mount answers each
   opcode of 5.4, point 12.
2. **Not covered yet, and still this specification's** (section 13,
   Q1): the invalidation notifications,
   GETXATTR, LISTXATTR, FSYNC, FSYNCDIR, SYNCFS and LSEEK, the requests that
   change a volume, and the reserved operations (contract 5.6, point 8).
   Until they are written, the codec returns each of these opcodes
   as "known, not decoded" (5.4, point 9).
3. **Not covered here:** reading and writing `/dev/fuse`, the mount and its
   options, and which contract operation each request becomes: the Linux
   layer's (issues M2a-30 and M2a-31, planned). The codec is pure: bytes in,
   values out, and values in, bytes out. It reads no clock and does no I/O.

## 3. The design in short

1. One read of `/dev/fuse` holds one request. A session, the
   connection's state, decodes it and later writes its one reply, if it
   takes one. The decoder checks the header's length against the bytes
   read. If it decodes the opcode, it then checks the body against the
   opcode's layout at the negotiated minor. It returns a typed request
   that borrows nothing it has not checked.
2. Before INIT is answered only INIT is accepted. INIT negotiates the
   minor as the smaller of the kernel's and 46, refusing anything below
   7.23, and selects the reply flags as the kernel's offer intersected with
   one reviewed constant, `ALLOWED`. A second constant, `NEVER`, names the
   flags no reply may carry; the two are disjoint, which the compiler
   checks.
3. Replies are built from typed values, through a single-use reply token
   that only the decoder makes and that offers only the shapes its request
   allows. The encoders write the cache rules of L5 themselves (zero
   timeouts, direct I/O, no cache flags) and clear set-id bits (L3), so no
   caller can pass a value that breaks them, or bytes that skip them.
4. Every error the codec or the layer can answer is an `Errno` value, a
   type with no `ENOSYS` in it (N43).

## 4. Terms

- **Request:** what one read of `/dev/fuse` returns: the header and its
  body.
- **Body:** the bytes after the 40-byte header.
- **Minor:** the protocol's minor version. **The negotiated minor** is the
  one INIT settled.
- **Offer:** the INIT flags the kernel sent, as one 64-bit set (5.3,
  point 2). **Selection:** the flags the INIT reply carries.
- **Unique:** the request's `unique` field, which its reply repeats.
- **Frame error:** a request whose header cannot be trusted, so it gets no
  reply. **Request error:** a request whose header is sound and whose body
  is not.

## 5. Specification

### 5.1 Layout

1. **Byte order.** Every field is in the host's byte order: the protocol
   reserves byte-swapped INIT opcodes so that a mismatch can be detected
   `[E70 enum fuse_opcode: CONFIRMED]`. Every target IronAFS builds for
   Linux is little-endian (x86-64 and AArch64, ADR 0004 L42, point 3), so
   the codec reads and writes little-endian on every host, and its tests
   run the same on the development Mac [OWN].
2. **The request header** is 40 bytes `[E70 struct fuse_in_header;
   E71 the same struct: CONFIRMED]`:

   | Offset | Field | Type |
   |---|---|---|
   | 0 | `len`: the whole request, header included `[E73 "The basic protocol": CONFIRMED]` | u32 |
   | 4 | `opcode` | u32 |
   | 8 | `unique` | u64 |
   | 16 | `nodeid` | u64 |
   | 24 | `uid` | u32 |
   | 28 | `gid` | u32 |
   | 32 | `pid` | u32 |
   | 36 | `total_extlen` (u16, from 7.38) and padding (u16); before 7.38, padding (u32) | 4 bytes |

3. **The reply header** is 16 bytes: `len` (u32, the whole reply), `error`
   (i32), `unique` (u64) `[E70 struct fuse_out_header: CONFIRMED]`. An
   error is sent as the negative error number, and an error reply carries
   no payload `[E73 "The basic protocol", FUSE_ACCESS: CONFIRMED]`.
4. **Bodies decoded.** All sizes are in bytes, and each holds from 7.23 to
   7.46 `[E70; E71: CONFIRMED]`, because every change in that range kept
   the size (a field renamed from `unused` or `padding`):

   | Opcode | Number | Body |
   |---|---|---|
   | LOOKUP | 1 | a name and a terminating NUL |
   | FORGET | 2 | `nlookup` u64 (8) |
   | GETATTR | 3 | `getattr_flags` u32, `dummy` u32, `fh` u64 (16) |
   | STATX | 52 | `getattr_flags` u32, reserved u32, `fh` u64, `sx_flags` u32, `sx_mask` u32 (24); from 7.39 |
   | READLINK | 5 | empty |
   | OPEN | 14 | `flags` u32, then a u32: unused before 7.33, `open_flags` from it (8) |
   | READ | 15 | `fh` u64, `offset` u64, `size` u32, `read_flags` u32, `lock_owner` u64, `flags` u32, padding u32 (40) |
   | STATFS | 17 | empty |
   | RELEASE | 18 | `fh` u64, `flags` u32, `release_flags` u32, `lock_owner` u64 (24) |
   | FLUSH | 25 | `fh` u64, unused u32, padding u32, `lock_owner` u64 (24) |
   | INIT | 26 | `major`, then for major 7: `minor`, `max_readahead`, `flags` (u32 each) (16); with `FUSE_INIT_EXT`, from 7.36, also `flags2` u32 and eleven unused u32 (64) |
   | OPENDIR | 27 | as OPEN |
   | READDIR | 28 | as READ |
   | RELEASEDIR | 29 | as RELEASE |
   | ACCESS | 34 | `mask` u32, padding u32 (8) |
   | INTERRUPT | 36 | `unique` u64 of the interrupted request (8) |
   | DESTROY | 38 | empty |
   | BATCH_FORGET | 42 | `count` u32, `dummy` u32, then `count` records of `nodeid` u64 and `nlookup` u64 (8 + 16 × count) |

   STATX exists from 7.39 and its body has one layout `[E70 changelog
   7.39, struct fuse_statx_in: CONFIRMED]`. The empty bodies and LOOKUP's
   name are `[E73 FUSE_LOOKUP, FUSE_STATFS:
   CONFIRMED]` and E70's opcode table; DESTROY and READLINK have no input
   structure in E70, so their bodies are empty [E70: CONFIRMED by the
   absence of a structure; OWN reading].
5. **Replies encoded** `[E70: CONFIRMED]`:
   - `fuse_attr` (88): `ino`, `size`, `blocks`, `atime`, `mtime`,
     `ctime` (u64 each); `atimensec`, `mtimensec`, `ctimensec`, `mode`,
     `nlink`, `uid`, `gid`, `rdev`, `blksize`, `flags` (u32 each). The
     last is padding before 7.32 `[E71]`; the codec writes zero.
   - LOOKUP: `fuse_entry_out` (128): `nodeid`, `generation`,
     `entry_valid`, `attr_valid` (u64 each), `entry_valid_nsec`,
     `attr_valid_nsec` (u32 each), `fuse_attr`.
   - GETATTR: `fuse_attr_out` (104): `attr_valid` u64,
     `attr_valid_nsec` u32, `dummy` u32, `fuse_attr`.
   - STATX: `fuse_statx_out` (288): `attr_valid` u64, `attr_valid_nsec`
     u32, `flags` u32, two spare u64, then `fuse_statx` (256): `mask`,
     `blksize` (u32 each), `attributes` u64, `nlink`, `uid`, `gid` (u32
     each), `mode` u16, a spare u16, `ino`, `size`, `blocks`,
     `attributes_mask` (u64 each), the times `atime`, `btime`, `ctime`,
     `mtime` (each `fuse_sx_time`, 16: `tv_sec` i64, `tv_nsec` u32, a
     reserved i32), `rdev_major`, `rdev_minor`, `dev_major`, `dev_minor`
     (u32 each), fourteen spare u64. The mask's bits are `STATX_BASIC_STATS`
     (`0x7ff`) and `STATX_BTIME` (`0x800`). The first is a set of single
     bits, among them `STATX_ATIME` (`0x20`), `STATX_MTIME` (`0x40`) and
     `STATX_CTIME` (`0x80`) `[E74 stat.h: CONFIRMED]`.
   - OPEN, OPENDIR: `fuse_open_out` (16): `fh` u64, `open_flags` u32,
     and a u32 that is padding before 7.40 and `backing_id` from it; the
     codec writes zero.
   - STATFS: `fuse_kstatfs` (80): `blocks`, `bfree`, `bavail`, `files`,
     `ffree` (u64 each); `bsize`, `namelen`, `frsize`, padding (u32 each);
     six spare u32.
   - READ: the data; READLINK: the target's bytes, with no NUL
     `[E73 FUSE_READ: CONFIRMED]`; the target carries no NUL [OWN: the
     reply's length bounds it].
   - READDIR: records. Each is `fuse_dirent`: `ino`,
     `off` (u64 each), `namelen`, `type` (u32 each), then `namelen` bytes
     of name, so the name starts at 24; the record is padded to the next
     multiple of 8, which `namelen` does not count. 7.23 has the same
     layout and padding `[E70; E71: CONFIRMED]`. No registered passage says
     more than the record's layout. A reply is such records one after
     another, and `off` is the position after the entry: the kernel gives
     it back as a later READDIR's `offset` [OBSERVED: 12.1, FM1 and FM2].
     `type` is 4 for a directory, 8 for a regular file and 10 for a
     symbolic link, and a program reads the byte as it was sent [OBSERVED:
     12.1, FM6]. It is 0 when the kind is absent [OWN: 5.5, point 12].
   - FLUSH, RELEASE, RELEASEDIR, ACCESS and DESTROY on success: the
     header alone `[E73 FUSE_FLUSH, FUSE_RELEASE, FUSE_ACCESS:
     CONFIRMED]`; DESTROY likewise [OWN: E73 says every request is
     answered unless documented otherwise, and documents none for
     DESTROY].
   - INIT: `fuse_init_out` (64) for every minor from 7.23: `major`,
     `minor`, `max_readahead`, `flags` (u32 each), `max_background`,
     `congestion_threshold` (u16 each), `max_write`, `time_gran` (u32
     each); from 7.28 `max_pages` u16; from 7.31 `map_alignment` u16; from
     7.36
     `flags2` u32; from 7.40 `max_stack_depth` u32; from 7.43
     `request_timeout` u16; the rest unused. Below each field's minor its
     bytes are unused, and the codec writes zero in every field it does
     not set (5.5, point 6) `[E70; E71: CONFIRMED]`.
6. **File type bits** in `mode`: directory `0o040000`, regular file
   `0o100000`, symbolic link `0o120000`; set-uid `0o4000`, set-gid
   `0o2000` `[E74 stat.h: CONFIRMED]`.

### 5.2 Caps

| Value | Cap | Over the cap | Label |
|---|---|---|---|
| A request | the bytes one read returned; `len` must equal them | frame error | [E73 ERRORS: a request larger than the buffer fails the read; OWN: the equality] |
| A name in LOOKUP | as `Name`: 1 to 255 bytes, no `/`, no NUL, not `.` or `..` | `ENAMETOOLONG` if long, else `EINVAL` | [vfs-contract 5.12, point 4]; Linux's `NAME_MAX` is 255 `[E74 limits.h: CONFIRMED]` |
| READ `size` | 1,048,576 bytes | `EINVAL` | [vfs-contract 5.2, point 3; OutOfRange] |
| READ `offset`, and `offset + size` | at most `i64::MAX`, by checked addition | `EINVAL` | [vfs-contract 5.2, point 4] |
| READDIR `size` | 1,048,576 bytes | `EINVAL` | [vfs-contract 5.2, read-directory budget] |
| BATCH_FORGET `count` | the body: `8 + 16 × count` must equal its length (6, point 4) | `EIO`, but no reply (5.6) | [OWN] |
| INIT `max_write` replied | 1,048,576 bytes | refused when the configuration is built | [vfs-contract 5.2, point 3] |
| READ reply data | the request's `size`, at most 1,048,576 bytes | refused by the encoder | [vfs-contract 5.2, point 3] |
| READDIR reply | whole records, padding included, in at most the request's `size` | the reply stops before the record; if it is the first, the encoder refuses (5.5, point 12) | [vfs-contract 5.5, point 3]; [OWN: the refusal] |
| READLINK reply | 1 to 4,095 bytes, no NUL | refused by the encoder | [vfs-contract 5.2, link target] |

READDIR's `offset` is the layer's own cookie, not a byte offset, so it
has no cap [OWN]. Nothing is allocated from a decoded length but one
thing: a LOOKUP's name is copied into its `Name`, only after its 255-byte
cap is checked. Every other part of a decoded request borrows the read
buffer, and BATCH_FORGET's records are walked in place. A reply's buffer
is sized by its payload, which its encoder caps first (for READ and
READDIR, at the size the request asked for).

### 5.3 Versions

1. **Negotiation** `[E70 "Version negotiation"; E73 FUSE_INIT:
   CONFIRMED]`. The codec's own version is 7.46, `MAX_MINOR`, the minor of
   the header it is written from (E70). For the kernel's INIT:
   - the major is read first, and decides the rest: for a major other than
     7 nothing past it is read, since its layout is not 7.x's [OWN: E73's
     rule that the kernel sends a new INIT after the major-only reply];
   - major 7, minor 23 or higher: the negotiated minor is the smaller of
     the kernel's and 46;
   - major 7, minor below 23: refused (L2, point 2), the reply `EPROTO`
     [OWN: no source names the error; the layer aborts the connection
     after it, section 13, Q4];
   - a major above 7: the reply is the header and one u32, the major 7,
     and the codec waits for a new INIT `[E73 FUSE_INIT: CONFIRMED]`;
   - a major below 7: refused, `EPROTO` [OWN].

   The INIT request's token holds its checked offer, and one call,
   `InitReply::answer`, negotiates with that offer and encodes the one
   reply its result allows: the INIT reply, the major-only reply, or
   `EPROTO`. No INIT reply can carry another offer's result, and the
   major-only reply cannot be chosen for a major-7 offer [OWN: 5.5,
   point 11's rule, for INIT].
2. **The offer** is the `flags` field, plus, when `flags` holds
   `FUSE_INIT_EXT` (bit 30), `flags2` shifted up by 32 bits `[E70 "bits
   32..63 get shifted down 32 bits into the flags2 field": CONFIRMED]`.
   `FUSE_INIT_EXT` marks the extended request `[E70: "extended
   fuse_init_in request"]`, so a major-7 body is exactly 16 bytes without
   it and exactly 64 with it; any other size, trailing bytes included, is
   a request error (`EIO`). The eleven unused words of the 64 are not read
   [OWN: E70 names them unused]. An allowlisted flag offered by a minor
   below the one that defines it (`FUSE_INIT_EXT` before 7.36,
   `FUSE_NO_EXPORT_SUPPORT` before 7.40 `[E70 changelog]`) is a request
   error too (`EIO`) [OWN: the offer contradicts its own version]. Because
   the negotiated minor is the kernel's when the kernel's is at most 46,
   and 46 is above both, every selected flag exists at the negotiated
   minor. Only the decoder builds the `InitRequest` that negotiation
   takes, so negotiation sees only checked offers.
3. **Features come from flags** (L2, point 3). The codec branches on the
   negotiated minor only where E70 gives a field a meaning from a minor on:
   the header's `total_extlen` (5.4, point 3) and OPEN's second word (5.4,
   point 6), and where E70 adds a request: STATX (5.4, point 11). Every
   request it decodes has the same size from the minor that defines it to
   7.46 (5.1, point 4).

### 5.4 Decoding

In this order; the first failure is the result.

1. **Frame.** Fewer than 40 bytes is a frame error. A `len` that differs
   from the number of bytes read is a frame error. A frame error has no
   trusted `unique` and gets no reply; the layer treats it as a broken
   connection [OWN: a reply under a wrong `unique` could answer another
   request].
2. **Phase.** The phase is the session's (5.6, point 3). Before a minor
   is negotiated, a request other than INIT is a request error (`EIO`),
   since INIT is "the first request sent by the kernel" `[E73 FUSE_INIT:
   CONFIRMED]`. After it, a second INIT is a request error (`EIO`) [OWN].
   A request id still owed a reply is refused before anything else of its
   body is read, with no reply (5.6, point 3).
3. **Extensions.** At a negotiated minor of 38 or more, a non-zero
   `total_extlen` is a request error (`EIO`): extensions are sent only for
   flags this codec never selects (`FUSE_SECURITY_CTX`,
   `FUSE_CREATE_SUPP_GROUP`, 5.5's table) `[E70 changelog 7.36, 7.38:
   CONFIRMED]`. Below 38, and before INIT, those four bytes are padding
   and are ignored [OWN: a kernel of that minor defines no meaning for
   them].
4. **Body length.** A fixed body (5.1, point 4) must have exactly its
   size; an empty one must be empty; INIT's as 5.3, point 2, says. Anything
   else is
   a request error (`EIO`) [OWN: a body of another size means the two
   sides disagree on the layout, and guessing would read the wrong
   fields].
5. **Names.** LOOKUP's body must end in a NUL and hold no other; the bytes
   before it become a `Name` through the Linux name codec, and its
   refusal is answered as vfs-contract 5.12, point 4 says.
6. **Flags fields the codec reads.** `getattr_flags` may hold only
   `FUSE_GETATTR_FH` (bit 0), which says `fh` is set; `read_flags` only
   `FUSE_READ_LOCKOWNER` (bit 1); `release_flags` only
   `FUSE_RELEASE_FLUSH` (bit 0) and `FUSE_RELEASE_FLOCK_UNLOCK` (bit 1)
   `[E70: CONFIRMED]`; STATX's `getattr_flags` as GETATTR's. OPEN's and
   OPENDIR's second word is unused below 7.33 and ignored there; from 7.33
   it is `open_flags`, whose one defined bit, `FUSE_OPEN_KILL_SUIDGID`,
   comes only with `FUSE_HANDLE_KILLPRIV_V2`, never selected `[E70
   changelog 7.33: CONFIRMED]`, so from 7.33 any bit in it is refused. Any
   other bit is a request error (`EIO`) [OWN: a bit the negotiated minor
   does not define means the layouts disagree]. Fields the codec hands on
   whole (the `open(2)` flags, ACCESS's `mask`, STATX's `sx_flags` and
   `sx_mask`) are checked by the layer that gives them meaning. Padding,
   `dummy` and reserved words are ignored.
7. **Ranges.** READ's and READDIR's caps (5.2), by checked arithmetic.
   Over a cap: `EINVAL`.
8. **BATCH_FORGET's count** (5.2).
9. **Opcodes.** An opcode of E70's table that this specification does not
   decode yet is returned as "known, not decoded" with its name; an opcode
   not in the table is returned as unknown with its number. Neither is an
   error of the codec. NOTIFY_REPLY is known too, and its body is not read;
   it takes no reply, so it is returned as itself and not answered (5.6,
   point 1). The layer answers an unknown opcode with `EOPNOTSUPP`
   and a "known, not decoded" one as point 12 says, never
   with `ENOSYS` (N43; L2, point 4) [OWN: neither E72 nor E73 says how to answer
   an opcode a daemon does not know; `ENOSYS` is permanent for some kinds
   (ADR 0004 part 2, context point 4), and N43 asks for a per-operation
   error instead; what the kernel makes of one is point 12's].
   `CUSE_INIT` and the byte-swapped INIT opcodes are not FUSE requests
   and count as unknown.
10. **A request the kernel may fall back from is served, not refused
    with `ENOSYS`.** The negotiated minor can be 7.39 or above, so the
    kernel may send STATX. `ENOSYS` is not an answer to it: L2, point 4,
    forbids `ENOSYS` "to an operation that a volume could later support",
    and STATX carries the birth time a volume can supply (N47, point 6).
    Lowering `MAX_MINOR` below 7.39 instead would give up
    `FUSE_NO_EXPORT_SUPPORT` (7.40, 5.5, point 1). So the codec decodes
    STATX and encodes its reply: the basic fields, but for an access or
    change time that the layer does not have (5.5, point 8), and the birth
    time only when the layer has one. The mask has a bit for each of these
    fields `[E74 stat.h: CONFIRMED]`, and the codec sets those of the times
    that the layer has [OWN; what one kernel does with a clear bit: 12.1,
    FM21]. No registered source says how the kernel
    treats any other error to STATX, so the layer answers STATX and never
    refuses it as not decoded. Before the Linux layer ships, each other
    opcode a kernel may send at the negotiated minor is likewise decoded
    and answered, or refused per operation as the contract says (section
    13, Q1, which says which parts block it) [OWN].
11. **An opcode above the negotiated minor.** STATX at a negotiated minor
    below 7.39, where E70 does not define it, is refused before its token
    is made, with `EOPNOTSUPP` (`Malformed::AboveMinor`), the per-operation
    "not supported" error of N43 [OWN].
12. **A known opcode that is not decoded, on a read-only mount.** M2a's
    mount is read-only (ADR 0004, O50, point 1). Its answer needs the
    opcode alone, never the body:

    | Opcodes | Contract value | Linux |
    |---|---|---|
    | SETATTR, SYMLINK, MKNOD, MKDIR, UNLINK, RMDIR, RENAME, LINK, WRITE, CREATE | `ReadOnly` | `EROFS` |
    | RENAME2 | `NotSupported`, from a rename with flags | `EINVAL` |
    | FSYNC, SETXATTR, GETXATTR, LISTXATTR, REMOVEXATTR, FSYNCDIR, GETLK, SETLK, SETLKW, BMAP, IOCTL, POLL, FALLOCATE, READDIRPLUS, LSEEK, COPY_FILE_RANGE, SETUPMAPPING, REMOVEMAPPING, SYNCFS, TMPFILE, COPY_FILE_RANGE_64 | `NotSupported` | `EOPNOTSUPP` |

    The opcodes are E70's table `[E70: CONFIRMED]`, and the three errors
    E74's (5.7). **IronAFS's choices** [OWN, each for the reason given]:

    - The first row holds the requests that, by their opcodes' names,
      change a volume through an operation the contract offers
      (vfs-contract 5.4 and 5.5): on this mount each is refused because the
      mount is read-only, and "not supported" would name the wrong cause.
      MKNOD is there as the create of a file; for any other kind of node
      the refusal is as true.
    - A RENAME2 is answered as a rename with flags, as on any mount: "not
      supported" (N46, point 1), shown as `EINVAL` (vfs-contract 5.6,
      point 9). Whether a read-only mount may answer `EROFS` instead is
      open, and an amendment settles it (vfs-contract section 13, Q10).
      Its flags are not read, so one that carries none would get `EINVAL`
      too, though the mount is what refuses it. Whether a kernel sends one
      is section 13, Q10's to observe; if it does, RENAME2 has to be
      decoded, or the amendment accepted, before the Linux layer ships.
    - The changes the contract reserves whole stay `NotSupported`, as N46,
      point 1, and vfs-contract 5.6, point 8, say: FALLOCATE,
      COPY_FILE_RANGE, COPY_FILE_RANGE_64, SETXATTR and REMOVEXATTR. So
      does TMPFILE, for which the contract has no operation.
    - No field of the body is read. For a change, vfs-contract 5.6, point 8,
      allows this on a read-only mount only, for each request by itself. The
      other opcodes are no changes: the same point allows their refusal on
      any mount, because the codec does not decode them.
    - GETLK, SETLK and SETLKW wait on L33, and the layer does not ask for
      their flags (5.5). An IOCTL is no `control`: the layer builds none
      from it [OWN].
    - For the opcodes of section 13, Q1, parts 3 to 5, this answer is for
      now only: the contract offers their operations, so the Linux layer
      does not ship with it.
    - READDIRPLUS is a form of `read_directory` that the contract does not
      offer: an entry carries no attributes (vfs-contract 5.5).
    - An opcode leaves this rule when the codec decodes it (section 13,
      Q1). On a writable mount no change is answered by this table, in
      whichever row it stands; one the contract names is decoded first
      (vfs-contract 5.6, point 8).

    **What the kernel does is not known from a registered source,** and the
    table does not rest on it:

    - an `open` with `O_RDONLY` and `O_CREAT` sent no CREATE for a file that
      was there, just looked up or not. On a mount with the read-only
      option it sent none for an absent file either, and `mkdir` and
      `unlink` sent nothing [OBSERVED: 12.1, FM16; other kernels: section
      13, Q11]. No other flags were tried;
    - after `EOPNOTSUPP` to an FSYNC, an FSYNCDIR or an LSEEK, the next
      request of the same kind still came [OBSERVED: 12.1, FM14 and FM15;
      other kernels: section 13, Q11]; for every other opcode, and for
      `EROFS` and `EINVAL`, that a refusal holds for that request only is [UNVERIFIED:
      section 13, Q10];
    - which system call sends a MKNOD or a RENAME2, and with which flags
      [UNVERIFIED: section 13, Q10];
    - that each error is one its system call documents [UNVERIFIED: section
      13, Q7].

    `errno::for_read_only_mount` is this table. It takes a
    `NotDecodedOpcode`, a type that holds the 32 opcodes above and no
    other, and the decoder returns that type for each of them. So an
    opcode that is decoded, or that takes no reply (5.6, point 1), cannot
    be given a second answer here. The match is exhaustive, so an opcode
    added to the type does not compile until it is placed; a test compares
    the type with what the decoder returns, so one that becomes decoded
    has to leave it [OWN].

    **NOTIFY_REPLY is not in the table,** because it takes no reply (5.6,
    point 1). The decoder returns it by name, with its body unread.

### 5.5 Encoding

1. **The INIT-flag allowlist** is `ALLOWED`, a named constant of the
   crate. Each flag in it, with its reason:

   | Flag (bit) | Why it is accepted |
   |---|---|
   | `FUSE_INIT_EXT` (30) | The reply's `flags2` field is read only with it `[E70 "FUSE_INIT_EXT: extended fuse_init_in request"; changelog 7.36]`, and `FUSE_NO_EXPORT_SUPPORT` lives there. It changes nothing else. |
   | `FUSE_NO_EXPORT_SUPPORT` (38) | "Explicitly disable export support" `[E70]`. A node reached through a file handle (`open_by_handle_at`) arrives without a LOOKUP, and LOOKUP is where traversal is enforced (L5, point 1) [OWN]. Kernels below 7.40 cannot be asked this (section 13, Q2). |

2. **The never-list** is `NEVER`, a second constant. No selection ever
   holds one of its flags; a compile-time check refuses a build in which
   `ALLOWED` and `NEVER` share a bit.

   | Flag (bit) | Why it is never accepted |
   |---|---|
   | `FUSE_WRITEBACK_CACHE` (16) | L4, point 1 (Firm). |
   | `FUSE_POSIX_ACL` (20) | L4, point 3 (Firm): it turns the kernel's own checks on `[DES-026]`. |
   | `FUSE_DIRECT_IO_ALLOW_MMAP` (36) | L4, point 2 (Firm): it allows shared mappings in direct-I/O mode `[E72 fuse-io.rst: CONFIRMED]`. |
   | `FUSE_PASSTHROUGH` (37) | L2, point 6. |

   `default_permissions` is a mount option, not a flag `[E72 fuse.rst
   "Mount options": CONFIRMED]`; it stays off by L4, point 3, which the
   mount applies.

3. **Every other flag is not accepted** now. Each is named here so that a
   later change adds it on purpose, with its own review and test: the
   read path's `FUSE_ASYNC_READ` (0), `FUSE_PARALLEL_DIROPS` (18),
   `FUSE_MAX_PAGES` (22, which needs the page size, a mount fact) and
   `FUSE_ABORT_ERROR` (21) are candidates; the cache flags
   (`FUSE_AUTO_INVAL_DATA` 12, `FUSE_DO_READDIRPLUS` 13,
   `FUSE_READDIRPLUS_AUTO` 14, `FUSE_CACHE_SYMLINKS` 23,
   `FUSE_EXPLICIT_INVAL_DATA` 25) wait on L5's evidence; the write path's
   flags (`FUSE_ATOMIC_O_TRUNC` 3, `FUSE_BIG_WRITES` 5, `FUSE_DONT_MASK` 6,
   `FUSE_HANDLE_KILLPRIV` 19, `FUSE_HANDLE_KILLPRIV_V2` 28,
   `FUSE_SETXATTR_EXT` 29) wait on M3; `FUSE_POSIX_LOCKS` (1) and
   `FUSE_FLOCK_LOCKS` (10) wait on L33; `FUSE_EXPORT_SUPPORT` (4) is the
   opposite of the allowlist's choice; `FUSE_SECURITY_CTX` (32) and
   `FUSE_CREATE_SUPP_GROUP` (34) add request extensions this codec refuses
   (5.4, point 3); `FUSE_ALLOW_IDMAP` (40) changes what the header's uid
   and gid mean `[E70 FUSE_INVALID_UIDGID]`, and the caller's identity is
   what the core authorises; `FUSE_HAS_RESEND` (39) changes what `unique`
   means `[E70 FUSE_UNIQUE_RESEND]`; the splice, ioctl, DAX, mapping,
   submount, io-uring and timeout flags serve nothing a read-only mount
   needs; `FUSE_INIT_RESERVED` (31) is "reserved, do not use" `[E70]`.
   The flags the kernel only reports (`FUSE_NO_OPEN_SUPPORT` 17,
   `FUSE_NO_OPENDIR_SUPPORT` 24, `FUSE_HAS_EXPIRE_ONLY` 35,
   `FUSE_HAS_IO_URING_BUFPOOL` 43) are not echoed [OWN: echoing a report
   asks for nothing this codec uses]. Bits E70 does not define are never
   selected.
4. **The selection function**, `select_flags(offer)`, returns exactly
   `offer & ALLOWED`. It is the one production path to the reply's flags:
   the INIT reply encoder takes only a value it returned (the type
   `Negotiated` holds it and is built only by negotiation) [OWN: the
   issue's requirement that the mount uses this function and no other].
5. **The INIT reply** carries the negotiated minor, the selection (low 32
   bits in `flags`, high in `flags2`), `max_readahead` as the smaller of
   the kernel's and the layer's, and the layer's `max_background`,
   `congestion_threshold`, `max_write` and `time_gran`. `max_pages` is
   zero, since `FUSE_MAX_PAGES` is not selected.
6. **Fields IronAFS never sets** are written as zero: padding, `dummy`,
   unused and spare words, `rdev`, `fuse_attr.flags`, `backing_id`,
   `map_alignment`, `max_stack_depth`, `request_timeout` [OWN].
7. **Cache rules written by the encoder** (L5): every entry and
   attribute timeout is zero, seconds and nanoseconds (L5, point 1); the
   OPEN reply's `open_flags` is exactly `FOPEN_DIRECT_IO` (bit 0) (L5,
   point 2); the OPENDIR reply's is zero, so neither `FOPEN_KEEP_CACHE`
   nor `FOPEN_CACHE_DIR` is ever set (L5, point 3) `[E70 open flags:
   CONFIRMED]`. A later relaxation changes the encoder, with its evidence
   and test.
8. **Attributes** (L3, point 2): the type is a directory, a regular file
   or a symbolic link and nothing else, so no device node can be shown;
   the mode's permission bits are the low twelve with set-uid and set-gid
   always cleared.
   **Timestamps** (ADR 0004 C38, points 1 and 3; C46, point 4; L1, point 2;
   ADR 0007). Replies carry `ironafs_vfs::WallTime` (re-exported from
   `ironafs-time`), which holds signed 64-bit seconds since 1970 (`i64`)
   and nanoseconds below 1,000,000,000 (counting forward from `seconds`, so
   half a second before 1970 is `(-1, 500_000_000)`); nanoseconds of
   1,000,000,000 or more cannot be built.
   `ReplyTo::statx` encodes every `WallTime` directly into `fuse_sx_time`'s
   signed `tv_sec` (`i64`) and `tv_nsec` (`u32`, 5.1, point 5), including
   pre-1970 `atime`, `mtime`, `ctime` and `btime`.
   `ReplyTo::entry` and `ReplyTo::attr` write `fuse_attr`, where E70 types
   `atime`, `mtime` and `ctime` as `u64` (5.1, point 5) and no allowed
   source (ADR 0007) settles how Linux reads a value above `i64::MAX`: they
   convert each written time (after substituting `mtime` for an absent
   `atime` or `ctime`, below) with `u64::try_from`, refusing any negative
   seconds with `EncodeError::NegativeTimestamp` and returning the unused
   reply token in `Refused<S>` (point 11; 7, point 4). Never clamp to `0`
   (1970) and never cast negative seconds to `u64` without measurement: an
   unsigned cast alone proves nothing about what an application sees, and
   clamping or serving an unverified bit pattern would turn an
   unrepresentable time into a made-up attribute (C46, point 4; L1,
   point 2). A birth time has no field in `fuse_attr` and does not affect
   LOOKUP or GETATTR (ADR 0016, point 2). Neither this rule nor any later
   relaxation ever reads an unsigned server time as signed (`wire-time.md`
   5.3, points 3, 6 and 7).
   **What an application sees** [OWN]: when the core supplies a node whose
   `atime`, `mtime` or `ctime` is before 1970, LOOKUP and GETATTR fail at
   the ordinary encoder and the layer answers `EIO` (`VfsError::Protocol`,
   7, point 4; vfs-contract 5.12, point 5), and any unused LOOKUP node
   reference is given back once; any answer can still be replaced by the
   final check (for example with `ETIMEDOUT` or `ESTALE`). When the parent's
   enumeration succeeds, a long listing names the entry from `READDIR`
   (since `fuse_dirent` carries no timestamps) and then reports `EIO` for
   it, with no attributes. Because LOOKUP uses `fuse_attr` and entry
   timeouts are zero (L5, point 1), an entry reached through a LOOKUP with
   such a time cannot be opened through a path (nor reached by path-based
   `stat`, `lstat` or `statx`) until Q13's relaxation gate is met; the
   signed `WallTime` constructor accepts the value, and the ordinary
   encoder refuses it. When the refused node is a directory, paths that
   need a successful LOOKUP of it fail with the same error, putting healthy
   descendants out of reach along them, while a caller that already holds
   the directory open can still look up a child in it; its name still
   appears in its parent's listing and its siblings are not affected.
   `STATX` succeeds with the exact
   signed seconds and nanoseconds only if the core supplies the signed time
   (today's lab core refuses a high-bit server word earlier, `wire-time.md`
   5.3), the final check accepts the answer, and the kernel reaches
   `FUSE_STATX` without a failing `LOOKUP` (on the mount root, via
   `AT_EMPTY_PATH` on an already-open descriptor, or when only the birth
   time is before 1970, in which case `LOOKUP` and `GETATTR` also succeed).
   STATFS's `namelen` is 255 (5.2). STATX's reply
   follows the same mode and device rules: its `mode` carries the same bits,
   `rdev` and `dev` are zero, `attributes` and `attributes_mask` are zero,
   and its mask is `STATX_BASIC_STATS`, less the bit of an access or change
   time that is absent (below), with `STATX_BTIME` only when a birth time
   is given (N47, point 6); a birth time it does not fill is zero.
   **An absent access or change time** (vfs-contract.md 5.7, point 1;
   ADR 0016, point 2). Each is judged by itself. In STATX's reply the
   mask lacks `STATX_ATIME` or `STATX_CTIME` for the one that is absent.
   The field itself then holds the modification time (signed `i64` seconds).
   A kernel was seen to pass the field on although its bit was clear, and
   `stat` printed it (12.1, FM21), so a zero there would be shown as 1970.
   `fuse_attr` has no mask, so there the modification time stands in for it
   too [OWN].
9. **Errors** are sent as the negative of an `Errno`; `Errno` is a closed
   set of values from E74, none of them `ENOSYS` (N43). A success reply
   has error zero.
10. **Length.** Every reply's `len` is its byte count, by checked
    conversion; no reply exceeds 16 + 1,048,576 bytes.
11. **Only through the encoders.** The session (5.6, point 3) gives each request that
    takes a reply one reply token, `ReplyTo<S>`, whose type parameter names
    the shapes that request allows (an entry for LOOKUP, a handle with
    direct I/O for OPEN, data for READ, and so on), and gives none to a
    request that takes no reply (5.6, point 1). A token cannot be built
    from a request id, cloned or copied, and each encoder consumes it, so
    a request is answered at most once and only in its shapes; every
    token can also answer with an error. READ's and READDIR's tokens carry
    the size the request asked for, and their encoders write no more. An encoder's
    refusal hands the token back in `Refused<S>`, so the layer can still answer
    with an error: `ReplyTo::entry` and `ReplyTo::attr` return
    `Result<Reply, Refused<S>>` with `EncodeError::NegativeTimestamp` when any
    time written to `fuse_attr` is before 1970 (point 8), just as `data`,
    `directory` and `readlink` return their tokens on refusal. Encoders return a
    `Reply`, which the layer can neither build
    nor read; its bytes come only from the issuing session's `finish`.
    Raw decoding is not public. The compiler shows each of these rules
    (the compile-fail examples of `reply.rs`) [OWN: a layer that could
    write its own bytes, or reuse a request id, could skip L3, L5 and the
    allowlist].
12. **A directory listing** is one call with the entries in order and
    whether the listing ended after them, both as the core's completion
    gives them (vfs-contract 5.5, point 3). Each entry has an inode
    number, the cookie of the position after it, an optional kind, and a
    `Name`.
    What it says of the kernel was observed on one kernel (12.1); section
    13, Q11, names the others.
    - Records are written until one does not fit the size the request
      asked for [vfs-contract 5.5, point 3]. The entries after it are not
      lost: after replies that held only some of the entries, the kernel
      asked for the rest [OBSERVED: 12.1, FM2, where the server chose how
      many to send]. The first mount borrows the READDIR token to find
      the prefix length before asking for kinds (first-read-only-mount.md,
      5.5, point 2). Walk the entries in order and add each checked record
      length (24 plus the name, rounded up to 8) against the token's
      payload limit. Stop before the first that does not fit. Use the
      same size and empty-reply rules as the encoder. This walk writes
      no bytes and leaves the token available for the one encoding.
    - **Every entry's cookie is a place to resume, not only the last
      one's.** When a program's buffer takes only part of a reply, the
      next READDIR carries the cookie of the last entry the program took,
      and the server sends the rest again [OBSERVED: 12.1, FM2]. The same cookie
      can come more than once (the end of the listing, below). Cookies need
      not rise, and all 64 bits come back.
    - **An empty reply is the end, and only the end is one.** A program
      reads it as the end of the listing [OBSERVED: 12.1, FM3]. The encoder
      writes it only for no entries and a listing that ended. If the
      listing goes on and no entry can be sent, it refuses, and the layer
      answers `EINVAL`. That is so when the first entry does not fit, and
      when the core returned none because its budget kept the next one out.
      An empty reply there would show an unfinished listing as a finished
      one, which ADR 0004, C46, point 4, and L1, point 2, forbid [OWN: the
      refusal and its error]. An `EINVAL` written by hand to the first
      READDIR of a listing reached the program as its error [OBSERVED:
      12.1, FM5]; for a later READDIR this was not tried (section 13, Q1,
      part 1). The longest record is 280 bytes, and the kernel asked for
      4,096 each time [OBSERVED: 12.1, FM4], so the case is not expected.
    - A reply with entries is not the end, even if the listing ended with
      them: the kernel asks again, and it asks again after the end each
      time the program does [OBSERVED: 12.1, FM3].
    - `type` is the entry's kind: 4, 8 or 10 when known, and 0 when absent
      (5.1, point 5). A program may act on a kind without a look at the
      node: `find -type d`, of GNU findutils 4.9.0, looked up the
      entries sent as 0 and 4, and not those sent as 8 and 10 [OBSERVED:
      12.1, FM6]. So a wrong kind can be a false answer, while 0 asks a
      program that cares to look the node up. The encoder writes 0
      for an absent kind (vfs-contract 5.5, point 9) [OWN].
    - `.` and `..` are never written: a `Name` cannot hold them
      [vfs-contract 5.2], and the layer leaves those of a listing out
      [OWN]. The kernel adds none, so a program that lists the
      directory does not see them; `ls`, `find`, and `stat` of either name
      work [OBSERVED: 12.1, FM7].

### 5.6 States and ordering

1. **No reply** to FORGET `[E70 "no reply": CONFIRMED]`, to INTERRUPT
   `[E73 FUSE_INTERRUPT: CONFIRMED]`, to BATCH_FORGET [OWN reading of
   E70: its records are FORGET's, `fuse_forget_one`; OBSERVED: 12.1, FM17],
   or to NOTIFY_REPLY. The kernel observed did not count a NOTIFY_REPLY as
   waiting, and refused each answer written to one with `ENOENT` [OBSERVED:
   12.1, FM12, for well-formed ones; other kernels: section 13, Q11]. None
   of the four gets a reply when its body is malformed either: it would be
   one that nobody waits for [OWN]. These requests, and refusals of them,
   come with no reply token
   (5.5, point 11), and their ids are not recorded (point 3). Every other
   opcode's request comes with one.
   A NOTIFY_REPLY's `unique` is not an id the kernel chose: it is the tag of
   the retrieve notification it answers [OBSERVED: 12.1, FM12]. IronAFS
   sends no such notification, so none is expected. A change that sends one
   must first keep its tags apart from the ids of pending requests, since
   point 3 refuses a request whose id is recorded, whatever its opcode [OWN].
2. **The interrupt** (vfs-contract 5.8, point 7). The codec has no
   encoder for a reply to INTERRUPT, so the layer follows E73: "requires
   no response". E72 describes an `EAGAIN` reply for an interrupt that
   arrives before its target; that cannot happen to a layer that reads the
   device from one thread and records each request before reading the
   next, because the kernel queues an interrupt only after its target was
   transferred to user space `[E72 "Interrupting filesystem operations":
   CONFIRMED]`. An interrupt for a request already answered is ignored,
   which E72 allows. The layer's single reader is M2a-30's to keep [OWN].

3. **The session** is one connection's codec state, and the only public
   decoder. It holds the phase and the ids of the requests owed a reply.
   - **One reply per id.** Decoding a request that takes a reply, or
     refusing one with a reply, records its id. A request whose id is
     already recorded is refused, whatever its opcode, with no token and
     no reply (`Malformed::DuplicateUnique`), since a reply under that id
     would answer the earlier request [OWN: E73, the reply repeats the
     request's `unique`].
   - **One INIT at a time.** Before the protocol is settled, while any
     INIT's token is outstanding (a decoded INIT's, or the error token of
     an INIT that was refused), another INIT is refused with an error
     reply (`Malformed::InitPending`, `EIO`), which settles nothing. Once
     that token's reply is finished, a new INIT is decoded as usual (E73's
     new INIT after a major-only reply) [OWN].
   - **A cap.** At most `MAX_PENDING`, 4,096, ids are recorded. Past it, a
     request that takes a reply is refused with no token and no reply
     (`Malformed::Overloaded`), and the layer ends the connection [OWN:
     above the contract's 1,024-entry request table (vfs-contract 5.8), so
     the table's own `Busy` answers, each needing a token, can always be
     issued; reaching it means replies were lost, a layer fault].
   - **Finishing.** `Session::finish` is the only way to a reply's bytes.
     A reply whose token another session issued, or whose id is not
     recorded, is handed back unwritten (`Unfinished`), and changes
     nothing. Otherwise the id is retired; finishing an INIT reply that
     settled the protocol moves the session to the negotiated minor. A
     reply's `Debug` shows its id and length, never its bytes.
   - **Dropped tokens and replies.** A token or reply dropped without
     `finish` leaves its id recorded until the session ends; the kernel's
     request it answers stays waiting, which is a layer fault either way.
     The cap bounds what such leaks hold [OWN: releasing on drop would
     need shared state between each token and the session].
   - **Cancellation and teardown.** A layer that cancels a request still
     answers it (with `EINTR`, E72) through `finish`; tearing the
     connection down drops the session and every token with it.
   - **Boundary: the session trusts its bytes.** The session cannot tell
     the kernel's bytes from bytes a caller made. It gives a token to any
     well-formed frame of an opcode that takes a reply whose id is not
     recorded, while the cap allows; a request that takes no reply gets
     none, and past the cap none is given. Once a reply is finished, the
     same frame decodes again, as the kernel's own reuse of an answered id
     requires. Authority over what reaches the session is
     the transport's: the device descriptor, which only the device reader
     holds (the Linux layer, M2a-30) [OWN].

### 5.7 Errors mapped to Linux

`errno::for_error` maps each contract error by an exhaustive match, with
the numbers of `asm-generic/errno-base.h` and `asm-generic/errno.h`,
which x86-64 and AArch64 both use (neither has its own `errno.h`, and
the generic header list makes one mandatory) `[E74: CONFIRMED]`. That
neither has its own comes from the listing of the x86 and arm64 uapi
`asm` directories. The listing is part of the registered UAPI tree, as
its directory layout, which ADR 0007, decision 1, point 2, admits; the
owner ruled so on 2026-11-30. The mandatory list is `Kbuild`'s:

| `VfsError` | Linux | Number |
|---|---|---|
| `NotFound` | `ENOENT` | 2 |
| `Exists` | `EEXIST` | 17 |
| `Access`, `TokenRequired`, `TokenExpired`, `TokenRevoked`, `SecurityFloor` | `EACCES` | 13 |
| `ReadOnly` | `EROFS` | 30 |
| `NoSpace` | `ENOSPC` | 28 |
| `QuotaExceeded` | `EDQUOT` | 122 |
| `CrossDevice` | `EXDEV` | 18 |
| `Stale` | `ESTALE` | 116 |
| `Busy`, `WouldBlock` | `EAGAIN` | 11 |
| `Offline` | `ENETDOWN` | 100 |
| `TimedOut` | `ETIMEDOUT` | 110 |
| `NotYetStored`, `Protocol` | `EIO` | 5 |
| `Interrupted` | `EINTR` | 4 |
| `NotSupported` | `EOPNOTSUPP` | 95 |
| `Unreachable` | `EHOSTUNREACH` | 113 |
| `Conflict` | `EBUSY` | 16 |
| `OutOfRange` | `EINVAL` | 22 |
| `NotADirectory` | `ENOTDIR` | 20 |
| `IsADirectory` | `EISDIR` | 21 |
| `NotEmpty` | `ENOTEMPTY` | 39 |
| `NoAttribute` | `ENODATA` | 61 |
| `TooSmall` | `ERANGE` | 34 |
| `PastEnd` | `ENXIO` | 6 |

The names are vfs-contract 5.12, point 2's Linux column; the names and
numbers are E74's. What each of the seven values vfs-contract 5.12,
point 9 adds (`NotADirectory`, `IsADirectory`, `NotEmpty`,
`NoAttribute`, `TooSmall`, `PastEnd` and `Protocol`) means for an
operation comes from vfs-contract 5.12, points 2 and 9, not from E74:
each is a condition the core decides, and each fails, never succeeds.
`PastEnd` is `ENXIO` because point 2 chooses lseek(2)'s answer for data
or a hole past the end, and `Protocol` shares `EIO` with `NotYetStored`
by point 2, which leaves telling them apart to the side channel.
`errno::for_read_only_mount` takes an opcode that is not decoded, not a
contract error: it is 5.4, point 12's table, and answers through `for_error`,
or for a RENAME2 through `for_rename_with_flags`.
`errno::for_rename_with_flags` is the one per-operation row:
`NotSupported` is `EINVAL` there (vfs-contract 5.6, point 9), and every
other value, the seven included, maps as the table says. The codec
adds `ENAMETOOLONG` (36) for a name over 255 bytes, `EINVAL` for every
other name refusal (vfs-contract 5.12, point 4), and `EPROTO` (71) for
a refused INIT.

**The Linux column's re-check** (vfs-contract Q8), in part. Each row's
name and number were checked against E74. E74's comments are generic
descriptions of each number, not evidence of what an operation means by
it, so the check establishes no row's operation-specific condition; that
condition is the contract's (vfs-contract 5.12, points 2 and 9). For
`ENODATA` ("No data available") and `ERANGE` ("Math result not
representable") the check confirms only the name and the number. The
check changes no row. The re-check against each operation's documented
errors (the system-call pages) is not done here: it needs those pages
registered, and stays open (section 13, Q7) [OWN].

### 5.8 Notifications

Not written yet (section 2, point 2). What was observed of them is in 12.1,
FM8 to FM11: the header's form, the name's NUL, and `ENOENT` for an entry
or an inode that the kernel does not hold (vfs-contract 5.10, point 4).
Section 13, Q1, part 2, says what is missing.

## 6. Arithmetic

1. `len` against the bytes read: an equality of a u32 widened to `usize`
   and the buffer's length, by `try_from`.
2. Body offsets are constants under 40 bytes; every field is read through
   a checked slice (`get`), never by index.
3. READ: `offset + size` by `checked_add` in u64, then compared with
   `i64::MAX`.
4. BATCH_FORGET: the body after its 8-byte head is split into whole
   16-byte records; a remainder is refused, and the number of records must
   equal `count`, converted by `try_from`, so no product is formed (5.2).
   Each record's two fields are read from its own array, never with a
   default.
5. Replies: each length is a sum of constants and one payload length
   capped at 1 MiB, converted to u32 by `try_from`. A directory record's
   end is a checked sum of the bytes before it, 24, the name's length and
   the padding, compared with the size asked for before a byte is written.
6. The negated error number: positive values below 4,096, negated by
   `checked_neg` (5.5, point 9).

## 7. Errors and failure

1. **Frame error:** no reply; the layer ends the connection.
2. **Request error:** the error 5.4 names, sent under the request's
   `unique`, except where no reply is sent: an opcode that takes none
   (5.6, point 1), a request whose id is still owed a reply
   (`DuplicateUnique`), and a request past the session's cap
   (`Overloaded`), after which the layer ends the connection (5.6,
   point 3).
3. **INIT refused by negotiation** (a major below 7, a minor below 23):
   `EPROTO`, and the phase stays "awaiting INIT". An INIT refused by the
   decoder (its body, its flags, or another INIT's reply still owed,
   `InitPending`) gets the request error's `EIO`, and the phase stays
   too.
4. **Encoder refusals** (data over the size the READ asked for, a link
   target outside its cap, or a pre-1970 timestamp in `fuse_attr` for
   LOOKUP or GETATTR, `EncodeError::NegativeTimestamp`, 5.5, point 8) are
   errors returned to the layer with the unused reply token (`Refused<S>`),
   which answers `EIO` instead (vfs-contract 5.12, `Protocol`) [OWN]. For
   a listing that goes on with no entry that fits it answers `EINVAL`
   (5.5, point 12).
5. No path panics; the crate inherits the workspace lints that deny
   `unwrap`, `expect`, `panic!` and indexing.

## 8. Security

Any local process that can reach `/afs` chooses the operations the kernel
sends, and through them the names, sizes and offsets; it cannot choose the
header's uid, gid and pid, which the kernel fills `[DES-022]`. A broken or
hostile kernel module is outside the threat model: it owns the machine.

- A request length trusted before it is checked: 5.4, point 1.
- An over-long or path-shaped name: 5.4, point 5, through `Name`.
- A read size that would size an allocation: 5.2; no allocation is
  sized by a READ or READDIR size, and the one copy sized by a decoded
  length is a LOOKUP's name, after its 255-byte cap (5.2).
- A duplicate, stale or wrong-shape reply: 5.5, point 11, and 5.6,
  point 3. Bytes a caller makes are outside what the codec can tell
  apart; the device descriptor is the authority (5.6, point 3,
  "Boundary").
- A cache or privilege flag accepted: 5.5, points 1 to 4; L4 and L5's
  flags are on the never-list or not accepted.
- A set-id bit or device node shown from a cell: 5.5, point 8.
- A permanent refusal: no `Errno` is `ENOSYS` (5.5, point 9).

## 9. How the invariants are kept

| Invariant | Section | Test (`crates/ironafs-fuse`) |
|---|---|---|
| Constraint 4 | 5.2, 5.4, 6 | `request::tests` reject cases; `tests/it/decode.rs` properties `decode_never_panics_on_any_bytes`, `decode_reports_framed_requests_faithfully` |
| L2, point 2 | 5.3 | `init::tests::negotiate_refuses_minor_below_floor`, `negotiate_takes_the_smaller_minor` |
| L2, point 3 | 5.3, point 3; 5.5, point 4 | `init::tests::select_*` |
| L2, point 4; N43 | 5.4, point 9; 5.5, point 9 | `errno::tests::no_errno_is_enosys`, `errno::tests::every_value_maps_to_an_error` |
| L2, point 6; L4, points 1 to 3 | 5.5, points 1 and 2 | `init::tests::never_list_flags_are_never_selected`, the compile-time disjointness check |
| L3, point 2 | 5.5, point 8 | `reply::tests::attr_clears_set_id_bits`, `statx_clears_set_id_bits`, the `Kind` type |
| L2, point 4; N47, point 6 | 5.4, point 10 | `request::tests::statx_decodes`, `reply::tests::statx_reply_layout_without_birth_time`, `statx_reply_reports_a_birth_time_it_has` |
| ADR 0016, point 2: an absent access or change time | 5.5, point 8 | `reply::tests::statx_marks_an_absent_time_and_shows_the_modification_time`, `driver::convert::tests::lookup_and_getattr_substitute_modified_for_each_missing_time` |
| C38, points 1 and 3; C46, point 4; L1, point 2; ADR 0007: signed `WallTime`, direct STATX bytes, checked `fuse_attr` refusal with token preservation and no clamping | 5.5, points 8 and 11; 7, point 4 | `reply::tests::statx_encodes_negative_timestamps`, `reply::tests::entry_and_attr_refuse_negative_timestamps_and_keep_token`, `ironafs-time` `wall::tests::from_unix_keeps_seconds_and_nanos` and `from_unix_rejects_a_whole_second_of_nanos`, `reply::tests::entry_attr_and_statx_encode_non_negative_boundaries`, `driver::convert::tests::*`, `driver::tests::plan_answer_handles_lookup_success_and_refusals_with_undo`, `driver::tests::plan_answer_refuses_negative_getattr_and_serves_negative_statx`, `driver::direct::tests::negative_lookup_and_getattr_refuse_with_eio_and_keep_serving` |
| L2, point 3 (flags checked against their minor) | 5.3, point 2 | `init::tests::decode_init_refuses_flags_before_their_minor`, `decode_init_refuses_bodies_of_other_sizes`, `decode_init_other_major_reads_only_the_major`, `negotiated_flags_are_defined_at_the_negotiated_minor` |
| L3, L5 and the allowlist reached only through the encoders | 5.5, point 11 | the compile-fail examples of `reply.rs`; `reply::tests::data_over_the_request_size_refused`; `request::tests::refused_requests_reply_only_when_owed` |
| One reply per pending request, on its own connection | 5.6, point 3 | `session::tests::a_frame_decoded_twice_is_refused_the_second_time`, `a_duplicate_of_a_refused_request_is_refused_too`, `a_no_reply_request_with_a_pending_id_is_refused`, `a_request_that_is_not_decoded_is_owed_its_refusal`, `requests_without_a_reply_take_no_id`, `a_notify_reply_takes_no_reply_and_no_id`, `finish_refuses_a_reply_of_another_session`, `a_wrong_session_finish_hands_the_reply_back`, `the_phase_moves_only_when_a_settled_init_is_finished`, `a_second_init_while_one_is_pending_is_refused`, `a_malformed_init_owed_a_reply_holds_the_init_guard`, `a_new_init_may_follow_a_finished_major_only_reply`, `decode_refuses_past_the_pending_cap`; `reply::tests::reply_debug_shows_no_bytes` |
| vfs-contract 5.5, point 3; C46, point 4; L1, point 2: whole entries, never a false end | 5.5, point 12 | `reply::tests::directory_reply_layout`, `directory_reply_holds_whole_records_only`, `a_later_entry_never_takes_the_place_of_one_that_does_not_fit`, `a_first_entry_that_does_not_fit_is_not_an_end`, `no_entries_are_an_end_only_when_the_listing_ended`; `session::tests::a_cookie_comes_back_as_a_later_offset`, `the_end_of_a_listing_is_the_recorded_empty_reply`, `a_refused_listing_can_be_answered_with_the_recorded_einval`; `tests/it/directory.rs` |
| L1, point 2: no made-up kind | 5.5, point 12 | `session::tests::a_recorded_readdir_is_answered_with_the_recorded_records`, `reply::tests::directory_reply_writes_unknown_kind_as_zero` |
| INIT answered from its own offer, in its major's shape | 5.3, point 1 | `session::tests::init_answers_in_the_shape_its_major_allows`; `reply::tests::init_major_only_reply_for_a_newer_major`, `init_refusal_is_eproto` |
| L2, point 4; N43; N46, point 1; O50, point 1: a request that is not decoded | 5.4, point 12 | `errno::tests::a_read_only_mount_refuses_each_opcode_by_its_cause`; `request::tests::each_opcode_not_decoded_is_answered_by_its_cause`, `an_opcode_is_decoded_or_listed_as_not_decoded` |
| N43 for an opcode above the minor | 5.4, point 11 | `session::tests::statx_needs_7_39` |
| L5, points 1 to 3 | 5.5, point 7 | `reply::tests::entry_and_attr_timeouts_are_zero`, `open_reply_is_direct_io_only`, `opendir_reply_sets_no_cache_flag` |
| vfs-contract 5.6, point 9 | 5.7 | `errno::tests::rename_flags_is_einval` |

## 10. Tests

### 10.1 Golden vectors

Each vector is written by hand from section 5.1's tables, byte by byte,
in the test that uses it (`crates/ironafs-fuse/src/*/tests.rs`), with
IronAFS's own values: a LOOKUP of `b"cell"` under node 1, a GETATTR with
and without `FUSE_GETATTR_FH`, a READ of 4,096 bytes at offset 8,192, a
BATCH_FORGET of two records, an INIT at 7.23 (16 bytes) and at 7.46 (64
bytes with `flags2`), a STATX with and without `FUSE_GETATTR_FH`, and
one reply of each kind in 5.1, point 5, STATX's with and without a birth
time, and STATX with pre-1970 timestamps: `(-1, 0)` (`ff ff ff ff ff ff ff ff
00 00 00 00 00 00 00 00`), `(-1, 500_000_000)` (`ff ff ff ff ff ff ff ff
00 65 cd 1d 00 00 00 00`), the 1901 signed 32-bit minimum `(-2_147_483_648, 0)`
(`00 00 00 80 ff ff ff ff 00 00 00 00 00 00 00 00`) and
`(-2_147_483_648, 999_999_999)` (`00 00 00 80 ff ff ff ff ff c9 9a 3b 00 00 00 00`),
`(i64::MIN, 0)` (`00 00 00 00 00 00 00 80 00 00 00 00 00 00 00 00`), zero
`(0, 0)` and `(i64::MAX, 999_999_999)` (`ff ff ff ff ff ff ff 7f ff c9 9a 3b
00 00 00 00`), including absent `atime`/`ctime` carrying a negative `mtime`
and absent `btime` carrying zero; and, carried by both `fuse_attr` and
`fuse_sx_time`, the 2038 and 2106 boundaries `(2_147_483_647, 999_999_999)`
(`ff ff ff 7f 00 00 00 00` seconds, `ff c9 9a 3b` nanoseconds) and
`(4_294_967_295, 0)` (`ff ff ff ff 00 00 00 00` seconds, `00 00 00 00`
nanoseconds).

`src/session/tests.rs` also holds bytes of the run in 12.1: a
NOTIFY_REPLY (FM12), and READDIRs with what the kernel accepted: the records
(FM6), the empty reply (FM3) and the `EINVAL` (FM5). They check bytes, not
a kernel: the test supplies each request, one of them with a made-up size of
279 bytes, and names the `EINVAL` itself. That the layer picks that error is
to be tested with the layer.

### 10.2 Round-trip properties

The codec decodes requests and encodes replies, which are different
messages, so there is no round trip. Its properties instead
(`tests/it/decode.rs`): for every byte string `Session::decode` returns a value or
an error and never panics (`decode_never_panics_on_any_bytes`); a
request with a well-formed header and a random body is decoded with that
header, or refused with it; a READDIR, an opcode that is not decoded, a
NOTIFY_REPLY and an unknown number are each accepted or refused as the test
works out from the input alone; a decoded LOOKUP's name is the body
without its NUL, a decoded READDIR's fields are the body's and its size is
at most its cap, and an opcode that is not decoded is the header's and is
answered `EROFS` or `EOPNOTSUPP`, or `EINVAL` for a RENAME2
(`decode_reports_framed_requests_faithfully`, which requires a least number
of READDIRs to accept, with and without a lock owner, of READDIRs to refuse,
and of opcodes that are not decoded); the
selection for every 64-bit offer is `offer & ALLOWED`
(`init::tests::select_is_offer_and_allowed`); and a directory reply is the
entries that fit, in order and whole, and is empty only at the listing's
end; otherwise it is a refusal (`tests/it/directory.rs`,
`a_directory_reply_is_the_entries_that_fit_in_order`).

### 10.3 Reject corpus

In `src/request/tests.rs`: fewer than 40 bytes; `len` one more and one
less than the bytes read; a GETATTR before INIT; a second INIT; a
`total_extlen` of 1 at minor 38 (and accepted at 37); each fixed body one
byte short and one long; LOOKUP without its NUL, with a byte after it,
with a `/`, with 256 bytes, of `.` and `..`; unknown bits in each flags
field, for a READDIR beside the defined one; a READ and a READDIR of 1,048,577 bytes (and accepted at
1,048,576); a READ at offset `i64::MAX`, and with `offset +
size` over `i64::MAX`; a BATCH_FORGET whose count does not match, and one
whose count is `u32::MAX`; a STATX body one byte short and one long; an
OPEN or OPENDIR with a bit in its second word at 7.33 (and ignored at
7.32). In `src/session/tests.rs`: a frame decoded twice, and a refused one
decoded twice; a FORGET, an INTERRUPT and a NOTIFY_REPLY with a pending id; a NOTIFY_REPLY before INIT, and one
with a `total_extlen` of 1; a second
INIT while the first is unanswered, and while a refused first INIT is
owed its error reply; the 4,097th pending request; a reply
finished on another session; STATX at 7.38. In `src/init/tests.rs`: a major-7 INIT of 15 or 17 bytes without
`FUSE_INIT_EXT`, of 16, 20, 63 or 65 bytes with it, and of 64 without it;
`FUSE_INIT_EXT` offered at 7.35 and `FUSE_NO_EXPORT_SUPPORT` at 7.39; a
newer major's body of 4 bytes, read for its major alone, and of 3 bytes,
refused. In `crates/ironafs-time/src/wall/tests.rs`
(`from_unix_rejects_a_whole_second_of_nanos`): `WallTime::from_unix` with
`nanos` of `1_000_000_000` and `u32::MAX` (for negative, zero and positive
`seconds`). In `src/reply/tests.rs`: `ReplyTo::entry` and `ReplyTo::attr`
with a negative `atime`, `mtime` or
`ctime` (including `(-1, 0)`, `(-1, 500_000_000)`, `(-2_147_483_648, 0)`,
`(i64::MIN, 0)`, and absent `atime`/`ctime` paired with negative `mtime`),
each returning `Err(Refused { error: EncodeError::NegativeTimestamp, reply })`
whose returned token encodes `Errno::EIO` (`10 00 00 00 fb ff ff ff` plus
`unique`).

### 10.4 Fuzz target

`ironafs-fuse_codec` is added to the top-level `fuzz/` crate by #247.
It decodes the input at each phase and asserts no panic, and 10.2's checks
of a decoded LOOKUP, a decoded READDIR and an opcode that is not decoded.
Its tracked seeds, which `tests/it/seed_replay.rs` replays, are a LOOKUP of
a name that is not UTF-8, a BATCH_FORGET at and over the budget, a READDIR
at its size cap, and a MKDIR, which is not decoded. Its
4,096-byte harness budget is `cap 4096` in `fuzz/decoders.tsv`, enforced
by `check-fuzz-manifest` and `xtask fuzz`. The budget bounds fuzz inputs only. The protocol limits are in
5.2. #75 adds the scheduled job (section 13, Q5).

### 10.5 Acceptance cases

None in the codec; the mount's are M2a-30's.

## 11. Revisit if

- L2: "assumption A1 fails or the RHEL 7.9 candidate row lapses (the floor
  may then rise to the oldest remaining target's level), or a target kernel
  lacks a notification this part depends on."
- L5: "the acceptance suite shows a relaxed setting keeps two-user
  isolation and callback freshness on every tier 1 kernel; each setting is
  relaxed separately, with its test."
- C46: "a layer's error mapping cannot express a contract error without
  losing what the user needs to act on it."
- N46: "the M3 check of point 3 finds that the kernel or common tools do
  not fall back when copy-range is unsupported; or a supported cell offers
  one of the reserved operations."
- O50: "a phase's gate fails, a specification route proves unavailable, an
  rxgk trigger in point 9 opens a scheduling review, or a firm decision is
  found to need, in an earlier phase, work this order schedules later."
- N43: "the kernel's handling of `ENOSYS` for these requests changes so
  that it is no longer permanent for the mount."
- N47 (point 6): "a specification written for M2a or M2b shows one of these
  fields cannot be populated from what an AFS-3 server returns."
- A kernel above 7.46 is a tier 1 target: `MAX_MINOR` rises only after its
  header is registered and read for layout changes in what the codec
  decodes.
- A big-endian Linux target is added (5.1, point 1).

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| E70 | DOCUMENTATION | Linux `include/uapi/linux/fuse.h` at v7.3 (protocol 7.46); register row E70 | 5.1, 5.3, 5.4, 5.5, 5.6 |
| E71 | DOCUMENTATION | Linux `include/uapi/linux/fuse.h` at v3.15 (protocol 7.23); register row E71 | 5.1 |
| E72 | DOCUMENTATION | Linux `Documentation/filesystems/fuse/fuse.rst` and `fuse-io.rst` at v7.3; register row E72 | 5.4, 5.5, 5.6 |
| E73 | DOCUMENTATION | fuse(4), Linux man-pages 6.19, 2026-02-08; register row E73 | 5.1, 5.3, 5.4, 5.6 |
| ADR 0016 | DECISION | [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), point 2 | 1, 5.4, 5.5, 9 |
| E74 | DOCUMENTATION | Linux `include/uapi/linux/limits.h`, `stat.h`, `asm-generic/errno-base.h`, `asm-generic/errno.h` and `asm-generic/Kbuild` at v7.3, and the listing of the x86 and arm64 uapi `asm` directories there; register row E74 | 5.1, 5.2, 5.7 |
| ADR 0004 | DECISION | L1 to L6, C38, C46, N42, N43, N46, N47, O50, constraint 4; the claim record's DES-019, DES-022, DES-026 and DES-033 | 1, 5, 8, 9, 10, 13 |
| wire-time | DECISION | [wire-time.md](wire-time.md) (issue #82): 5.3, 5.4, 13 (Q5) | 5.5, 13 |
| vfs-contract | DECISION | `vfs-contract.md` (issue #67): 5.2, 5.4, 5.5, 5.6, 5.8, 5.10, 5.12, 13 | 1, 5.2, 5.4, 5.5, 5.6, 5.7, 13 |
| FM1 to FM20 | OBSERVED | The run of 12.1, on one kernel | 5.1, 5.2, 5.4, 5.5, 5.6, 5.8, 13 |
| FM22 to FM26 | OBSERVED | The later runs of 12.1, on the four GitHub-hosted Ubuntu runners and on nine kernel images in emulated guests ([#554 evidence](../reviews/evidence/554/README.md)) | 12.1, 13; vfs-contract.md 5.8 point 9, 5.9 point 4, 12.1 and 13, Q11 |
| OWN | OWN | IronAFS's choices, each with its reason where it is stated | throughout |

No FUSE library's source and no part of the kernel's FUSE implementation
was read; the uapi headers are read as interface definitions, the way the
kernel publishes them to user space. Neither the kernel's FUSE
implementation nor libfuse's implementation files are ever read for this
specification ([ADR 0007](../adr/0007-fuse-sources-not-read.md)); a
question the sources above leave open is measured (section 13).

### 12.1 Observed behaviour

**EXECUTED** in one run on 2026-12-25 UTC. The venue was a virtual machine
with Ubuntu 24.04.5 LTS on x86-64 and its kernel `6.8.0-147-generic`
(build #147), which offers protocol 7.39.

The tool was a program written for this run (Python 3.12.3, standard
library only). As root, in a mount namespace of its own, it mounted FUSE
file systems with synthetic content, read each request from the device,
and wrote replies and notifications built by hand, right and wrong ones.
A second process made the system calls and reported what it saw. `ls` and
`stat` were of GNU coreutils 9.4, `find` of GNU findutils 4.9.0. The log
holds every request and every write in hex. It is kept in the project's
private records, outside this repository (SHA-256 47e4963d3efa…).

Unless a row says otherwise, minor 7.39 was negotiated with
`FUSE_INIT_EXT` alone, the mount had the read-only option, all timeouts
were zero, and OPEN's reply asked for direct I/O. The controls and FM19
ran on mounts without the read-only option.

**Controls.** For INIT, LOOKUP, GETATTR, OPEN, READ, READLINK, OPENDIR,
READDIR, GETXATTR, LISTXATTR, LSEEK, FSYNC and FSYNCDIR, the reply was first
written with a header `len` one too large. Each such write failed with
`EINVAL`; the right reply was then accepted, and the program got its value
(for INIT, the right reply was that of the run's other mounts). A
notification with a wrong `len`, and one with the unknown code 99, failed
with `EINVAL` and changed nothing.

| Id | Done | Seen |
|---|---|---|
| FM1 | READDIR answered with three records in one reply | `getdents64` gave all three in order, with the `ino`, `off` and type sent |
| FM2 | Twelve entries, four in each reply, with cookies in no order; 200 entries of 64 bytes, read with program buffers of 32,768 and 1,024 bytes; four entries with cookies from 2^63 + 17 down | The first `offset` was 0. With the large buffer, each later one was the `off` of the last record sent. With the small one, the program took 16 of a reply's 64 entries, and the next `offset` was the 16th entry's `off`: the server sent the rest again. Every name came once and in order. The cookies over 2^63 came back unchanged |
| FM3 | An empty directory, and one of three entries, each with two calls after the first that returned 0 | An empty reply made `getdents64` return 0. After the reply with three entries another READDIR came, with the third's `off`. Each further call sent the same READDIR again |
| FM4 | Three names of 255 bytes, read with program buffers of 24, 64, 300, 4,096, 32,768 and 1,048,576 bytes | Every READDIR of the run asked for 4,096 bytes. With 24 and 64 bytes, `getdents64` failed with `EINVAL` though the reply held the entries; with 300, it gave one entry a call |
| FM5 | The first READDIR of a listing answered `EINVAL` | `getdents64` failed with `EINVAL`; `ls` reported the error and exited with 2 |
| FM6 | `getdents64` on a local ext2/ext3 directory; then a listing with types 0, 4, 8 and 10, and a regular file sent as 4 | Local: 4 for a directory, `.` and `..`, 8 for a regular file, 10 for a symbolic link. Each byte sent was read back unchanged, the false one too. `find -type d` looked up the entries of type 0 and 4, and not those of 8 and 10 |
| FM7 | A listing without `.` and `..`, and one with them | Without: neither name in `getdents64` or `ls -a`; `ls`, `find`, and `stat` of `.` and `..` worked. With: both names, as sent |
| FM8 | An inode notification (code 2) with four fillings of the header; entry and attribute timeouts of 3,600 s | `error` = the code and `unique` = 0: accepted, and the next `stat` sent a GETATTR. `error` = the negative code, or the code with `unique` = 1,000,001: `EINVAL`. `error` = 0 and `unique` = the code: `ENOENT`. After those three, `stat` sent nothing |
| FM9 | An entry notification (code 3): parent u64, name length u32, a zero u32, the name; timeouts as FM8 | The length without the NUL, and the NUL sent: accepted, and the name was looked up again. No NUL sent, or the NUL counted: `EINVAL`, and nothing was looked up |
| FM10 | An inode notification with five pairs of `off` and `len`, for a file whose one page of 4,096 bytes and attributes were cached; timeouts as FM8, OPEN's reply with the keep-cache flag | The attributes were asked for again each time. The data was read again after (0, 0), (0, -1) and (0, 4096), and not after (-1, 0) and (4096, 0) |
| FM11 | Notifications for an entry invalidated just before, one never looked up, a name that does not exist, an unknown parent, a forgotten inode, and one never given to the kernel; timeouts as FM8 | Each write failed with `ENOENT`. For the cached entry, the write was accepted and a FORGET came |
| FM12 | A retrieve notification (code 5) for a cached page (twice), for a file never read, and for an unknown inode; each NOTIFY_REPLY answered with `error` 0, `EOPNOTSUPP`, or both | A NOTIFY_REPLY came for the first three, and none before them. Its `unique` was the notification's tag, and its body 40 bytes and then the page, or no more for the unread file. The connection's count of waiting requests did not rise, as it did for a GETATTR held back. Every answer failed with `ENOENT`, and the mount went on. For the unknown inode the notification failed with `ENOENT` |
| FM13 | `getxattr` and `listxattr` with sizes 0, 2, 100, 65,536 and 70,000 | GETXATTR's body was the size as a u32, a zero u32, the name and a NUL; LISTXATTR's the first 8 bytes alone. For size 0, a reply of a u32 size and a zero u32 gave the program that size, and five raw bytes failed (FM19). For the rest, the reply's bytes were the value or the list. `ENODATA`, `ERANGE` and `EOPNOTSUPP` reached the program. 70,000 arrived as 65,536. `system.posix_acl_access` arrived, with size 4,096 where the program gave 100 |
| FM14 | `lseek` with `whence` 0 to 6, at 7.39; with 3 and 4 also on a mount that negotiated 7.23 | LSEEK came for 3 and 4 only, on both mounts, with the program's offset and that `whence`: `fh` u64, `offset` u64, `whence` u32, a zero u32. 5 and 6 failed with `EINVAL`. The reply's u64 reached the program as sent, past the file's size too. `ENXIO` and `EOPNOTSUPP` reached the program, and each came again for a second call |
| FM15 | `fsync` and `fdatasync` on a file and on a directory, and `syncfs`, on a mount with the read-only option and on one without | FSYNC and FSYNCDIR came on both: `fh` u64, a u32 that was 0 for `fsync` and 1 for `fdatasync`, a zero u32. On each mount, FSYNC and FSYNCDIR were each answered `EIO` for two `fsync` calls and then `EOPNOTSUPP` for two: every call sent a request, the one after an `EOPNOTSUPP` too, and the program got the error each time. `syncfs` returned success and sent nothing |
| FM16 | `open` with `O_RDONLY` and `O_CREAT` of a file present, one present and just looked up, and one absent; `mkdir`; `unlink`; on both kinds of mount | Present: LOOKUP and OPEN, no CREATE, and the open succeeded. Absent, with the read-only option: LOOKUP, then `EROFS` from the kernel. Absent, without it: LOOKUP and CREATE. MKDIR and UNLINK came only on the mount without the read-only option; on the other the program got `EROFS`. An `EROFS` answer to CREATE, MKDIR and UNLINK reached the program |
| FM17 | A reply written to a FORGET and to a BATCH_FORGET of 11 records | Both writes failed with `ENOENT`, and the mount went on |
| FM18 | INIT answered with `EPROTO` | The write was accepted. An `lstat` of the mount point failed with `ECONNREFUSED`, and no second INIT came |
| FM19 | A LOOKUP, an OPEN and a GETATTR answered with eight bytes more than the reply's structure; a GETXATTR of size 0 answered with five raw bytes, and one of size 2 with five bytes; each then answered again | Each first write failed with `EINVAL` and ended the request: the program got `EIO`, and the second write failed with `ENOENT`. After a wrong header `len` (Controls) the request was still open |
| FM20 | `lseek` on a local file of 1 MiB with one byte written at 524,288 | `whence` 3 gives data and 4 a hole: from 0, 3 gave 524,288 and 4 gave 0. From the end of the file on, both failed with `ENXIO` |

**What this run cannot show.** Each row holds for that kernel build, that
architecture and the cases listed. The run says nothing of a kernel that
speaks another minor: FM14's mount at 7.23 shows how this kernel acts
after negotiating 7.23, not how a kernel of that time acts. Where a table
row is one case, another reading may fit it too; section 13 names those that
matter. Section 13, Q11, lists the kernels still to be measured.

**A second run, for STATX alone.** **EXECUTED** on 2026-12-27 UTC, in a
container on a virtual machine with Fedora's kernel `7.1.4-200.fc44.aarch64`,
protocol 7.45 negotiated. The tool is the ignored test
`driver::mount_tests::measure_statx_times_with_clear_mask_bits` of
`ironafs-fuse`, on a fresh mount for each of seven cases. `stat` was of GNU
coreutils 9.7, called with `--cached=never`.

| Id | Case | Observed |
|---|---|---|
| FM21 | STATX answered with the bit of the access time, of the change time or of both clear, and in those fields zero or a telling time | `stat` succeeded and printed each field as it was sent: 1970-01-01 for zero, the telling time otherwise. The fields whose bit was set were not affected. A `stat(2)` before and after each was served by GETATTR and showed GETATTR's times. The mask that statx(2) returned to the program was not recorded |

**Later runs, for a reply write and an abort.** **EXECUTED** on 2026-12-29
UTC, on the four GitHub-hosted runners of ADR 0004, L37, point 1, in workflow run
[52498741063](https://github.com/ironafs/ironafs/actions/runs/52498741063), revision `aa90fc8a3d74aab6b92b6dabef6da249a41ae645`. They ran:

- Ubuntu 24.04, x86-64 and Arm64: `7.0.0-1020-azure`;
- Ubuntu 26.04, x86-64: `7.0.0-1021-aws`;
- Ubuntu 26.04, Arm64: `7.0.0-1024-azure`.

Beside them, nine kernel images were run, each in an emulated guest:
`7.0.0-1027-azure` and `6.8.0-163-generic` of Ubuntu 24.04, `7.0.0-1027-azure`
and `7.0.0-56-generic` of Ubuntu 26.04, all four on x86-64 and on Arm64, and
`6.12.122+deb13-amd64` of Debian 13 on x86-64. The tool, its reduced results,
the method and what was not observed are in the
[#554 evidence](../reviews/evidence/554/README.md). The reply was one page of 4 KiB,
mapped from a file on a second FUSE mount whose server held it back. The
abort was `umount2` with `MNT_FORCE` and `MNT_DETACH`, or a write to the
connection's `abort` file; both gave the same.

| Id | Case | Observed |
|---|---|---|
| FM22 | A reply write whose payload page was held back, without an abort; the same with a `unique` that names no request | The write waited until the holder of the page had been told to give it, then returned its whole length, and the program got the bytes. With the unknown `unique` the write failed with `ENOENT` while the page was withheld, and the page was not asked for |
| FM23 | An abort while that write waited; the page was given some time after the abort had returned | The abort call returned, and the program that waited for the reply got an error, while the write still waited. The write ended only after the holder of the page had been told to give it, with `ENOENT`. On the hosted kernels it was still waiting about 0.3 s after the abort, and in other rounds about 3 s after; on the emulated ones at least 0.17 s and 1.52 s |
| FM24 | The abort first, then the reply write | The write failed with `ENOENT`. After each abort, FM23's and FM26's too, the server's next read from the device failed with `ENODEV` |
| FM25 | The read that waited in FM23 and FM24, and a later read on the same descriptor | Both returned an error and no bytes. Through the page cache, both failed with `EIO` on the 7.0.0 kernels, hosted and emulated, and with `ENOTCONN` on `6.8.0-163-generic` and `6.12.122+deb13-amd64`. With direct I/O, on every kernel, the first failed with `ECONNABORTED` and the later one with `ENOTCONN` |
| FM26 | A page read twice before the abort, and once more after it on the same descriptor; attributes valid for 100,000 s, or for zero; no direct I/O | The read after the abort got the page. So did the first touch, after the abort, of a `MAP_SHARED` mapping made before it |

These rows hold for those builds and cases. They do not show a write that
waits for another reason, an abort while a reply's bytes are being copied, a
private mapping, or a new `open` after the abort. What FM25 says of
`6.8.0-163-generic` and `6.12.122+deb13-amd64` rests on emulated guests alone. A
runner label does not fix the kernel: in another run the same label can boot
another build.

## 13. Open questions

- **Q1. The rest of the codec.** Each opcode a kernel may send at the
  negotiated minor must be decoded and answered, or refused per operation,
  before the Linux layer ships (5.4, point 10). READDIR and STATX are
  done. Whether statx(2) hands a clear bit on to the program is not measured
  (12.1, FM21), and other kernels are left to Q11. On a read-only mount 5.4,
  point 12, refuses the rest, parts 3 to 5 for now
  only.
  What each remaining part needs, in the order the mount needs it:
  1. **READDIR's reply.** Observed (12.1, FM1 to FM7) and specified in 5.5,
     point 12, and encoded. Open, and not blocking it:
     what a program sees when a READDIR after the first is answered with an
     error, and whether any kernel asks for less than 280 bytes (Q11).
  2. **The invalidation notifications**, for an inode and for an entry.
     Observed: the header's form, the name's NUL, and `ENOENT` for what the
     kernel does not hold (12.1, FM8, FM9 and FM11). MISSING: their codes and
     layouts, from E70 and E71, in section 5.1. Open:
     - **`off` and `len`.** FM10's file had one page, so it does not tell
       "to the end of the file" from "the page that holds `off`" for a
       `len` of 0. It needs a file of several pages, invalidated from the
       second one.
     - **The sender's acceptance test** tells `ENOENT` for a purge that
       found nothing from `ENOENT` for a wrongly encoded one (FM8 and FM11),
       as vfs-contract 5.10, point 4, asks.
     - **The codec's own settings.** The run cached entries, attributes and
       data on purpose. What the kernel holds, and answers, with the zero
       timeouts and direct I/O of 5.5, point 7, was not observed.
  3. **GETXATTR and LISTXATTR.** Observed: the requests, the size-only reply
     and one size over 65,536: 70,000 arrived as 65,536 (12.1, FM13).
     Whether that is the limit for every call is open. MISSING: the same layouts from
     E70 and E71, in section 5.1; and the values of Linux's two
     limits, from `limits.h` in row E74, which vfs-contract Q6 waits for.
     POSIX ACL names are then refused by name (N42, point 7); the kernel
     does send them.
  4. **LSEEK.** Observed: the layouts, and `whence` 3 for data and 4 for a
     hole (12.1, FM14 and FM20). MISSING: the layouts from E70, in section
     5.1. E71 cannot have them if the opcode came with 7.24, as the claim
     record's DES-033 says. This kernel sent it after 7.23 was negotiated
     (FM14), and an older one may send it too (ADR 0004,
     part 2, context, point 9; its source is pending under #287), so its
     minor alone must not refuse it (L2, point 3), unlike 5.4, point 11's
     STATX.
  5. **FSYNC, FSYNCDIR and SYNCFS.** Observed: FSYNC's and FSYNCDIR's layout
     and flag (12.1, FM15). MISSING: the layouts from E70, and from E71
     where it has them, in section 5.1. FSYNC and
     FSYNCDIR become the contract's `commit` (L6, point 2) and SYNCFS its
     `volume_sync` (vfs-contract 5.6, point 1) [OWN: by the names of the
     opcodes]. Open: what sends a SYNCFS. In the run, `syncfs` sent none
     and reported success. The run does not say what it does while data
     waits to be stored. If it is the same, it promises what no server was
     asked for; that is to be measured, with such data, before M3.
  6. **The requests that change a volume, and the reserved operations,**
     wait for the first writable mount (M3). Until then 5.4, point 12,
     refuses them.

  Parts 2 to 5 block shipping the Linux layer (M2a-30): the contract asks
  for each of them on a read-only mount too, and `EOPNOTSUPP` is not its
  answer. Part 6 does not block it, with one exception: if a target kernel
  sends a RENAME2 that carries no flags, the layer does not ship before
  RENAME2 is decoded or the amendment of vfs-contract section 13, Q10, is
  accepted (5.4, point 12). That holds on a read-only mount, and does not
  wait for M3.
- **Q2. Export below 7.40.** On a kernel that does not offer
  `FUSE_NO_EXPORT_SUPPORT`, a process allowed to call `open_by_handle_at`
  may reach a node without a LOOKUP. Whether the kernel offers export on a
  FUSE mount without `FUSE_EXPORT_SUPPORT` is to be observed on the RHEL
  7.9 and 8 rows (M2a-30); until then it is a stated residual for those
  rows, limited to processes privileged enough to call it.
- **Q3. BATCH_FORGET takes no reply.** Settled for the kernel of 12.1
  (FM17): a reply to it fails with `ENOENT`. Q11 names the others.
- **Q4. A refused INIT.** Settled for the kernel of 12.1 (FM18): the error
  reply is accepted, and the mount then fails every call seen. The layer
  aborts the connection after sending it (M2a-30), so the outcome does not
  depend on the answer elsewhere.
- **Q5. Fuzzing.** The target `ironafs-fuse_codec` exists, with its bound
  in `fuzz/decoders.tsv` (10.4). The scheduled job is pending #75.
- **Q6. Register rows.** E73 and E72 overlap rows E61 and E62 of
  vfs-contract's register entries; when both land, the duplicates are
  merged into one row each.
- **Q7. The per-operation error check** of vfs-contract Q8: each Linux
  row against the documented errors of the operations M2a serves
  (`stat`, `open`, `read`, `readlink`, `access`), once those pages are
  registered; and each error of 5.4, point 12's table against the
  documented errors of the system calls that send its 32 opcodes (which
  call sends a MKNOD or a RENAME2 is Q10's to observe). It is settled by
  reading, not on a mount. It can change a row of 5.7 or of that table,
  not the codec's structure.
- **Q8. CREATE for a name that exists.** Settled for the kernel of 12.1
  (FM16) and for `open` with `O_RDONLY` and `O_CREAT`: it sent LOOKUP
  and OPEN when the file was there, so 5.4, point 12's `EROFS` to every
  CREATE refused no such open. Not observed: other flags, and a file that
  another client creates between the LOOKUP and the CREATE. The second
  matters only where the kernel sends CREATE, which this one did only on a
  mount without the read-only option.
  On a kernel that does send a CREATE for a file that exists (Q11), it has
  to be decoded, and the layer looks the name up before it refuses.
- **Q9. NOTIFY_REPLY.** Settled for the kernel of 12.1 (FM12): it came only
  after a retrieve notification, the kernel did not count it as waiting, and
  each answer written was refused. Q11 names the other kernels. It takes no reply (5.6, point 1).
- **Q10. The refusals of 5.4, point 12, on a mount.** Observed for
  `EOPNOTSUPP` to FSYNC, FSYNCDIR and LSEEK: the next request came (12.1,
  FM14 and FM15), on that one kernel (Q11). To be observed for the rest at
  the first mount (M2a-30): for each opcode a program can cause, whether the
  same call made again after the refusal arrives again, and what the
  program sees; which calls arrive as MKNOD and as RENAME2, and a rename
  with each flag and with none. A repeat that does not arrive proves a
  lasting refusal only beside a control, since a call can stop short of
  FUSE for another reason, such as a name now known to be absent. The
  control makes the same two calls in the same state, with the first
  request answered by another error, or with success, and shows that the
  second call then arrives. A lasting refusal is what N43 rules out, and
  changes that opcode's answer.

- **Q11. The other kernels.** FM1 to FM20 of 12.1 are one kernel, x86-64,
  at 7.39, and FM21 is one other. FM22 to FM26 were seen on more, but only for a
  reply write and an abort. Before the Linux layer claims a Linux row of ADR
  0004, L37 or L39, **each case of FM1 to FM26 that applies to the row is to be
  shown on the row's own kernel, at the venue that the ADR gives the row.** A
  case does not apply only if something that it needs is absent there. Then the
  row's record says "does not apply", with the reason. FM21 is one: STATX is
  defined from 7.39 (5.4, point 11), and the RHEL 7.9 row rests on 7.23 (L39,
  point 3). A case that applies but was not shown is recorded as unresolved.
  - tier 1: Ubuntu 24.04 and 26.04, x86-64 and AArch64, on the exact
    qualified hosted builds (L37, point 1). FM22 to FM26 were seen on
    the builds 12.1 names: three runners booted an `-azure` kernel and one an
    `-aws` kernel, so they did not all have one flavour. FM1 to FM20 had a
    generic kernel, `6.8.0-147-generic`, and FM21 a Fedora one;
  - candidates: Ubuntu's `-generic` kernels, on a native kernel (L37, point 1);
    RHEL 9 and 10 and Debian 13, on a booted kernel of a named self-hosted host
    (L39, point 1); RHEL 8.10 and Debian 12, on booted release venues (point 2);
    RHEL 7.9, in a named guest (point 3); static musl, on named guest kernels
    (point 5). None of these venues has run yet. The emulated guests of 12.1
    were not among them, so FM22 to FM26 are still to be shown there too.

  What the codec rests on there: FM1 to FM7 for a listing, FM12 and FM17
  for the requests that take no reply, and FM16 for CREATE. The contract
  rests on FM11, for a notification about an entry or inode that is not
  cached (vfs-contract 5.10, point 4). A different answer on one of them
  changes the specification that rests on it, not only that row.
- **Q12. FORGET of the mount's root.** Does a kernel ever send FORGET or
  BATCH_FORGET for node 1, at unmount or before, and with what count? No
  registered source says so. The core counts a `forget` it cannot match as
  a layer fault (vfs-contract 5.6, point 4). Until a healthy mount is seen
  to send one, the driver passes it on, so that the count shows it; once
  one is, the layer leaves it out. Observed at the first mount, on Linux 7.1.4,
  Arm64: after listing the root and an unmount the core had counted no
  fault, so none came that it could not match. Not observed: other kernels
  (Q11).
- **Q13. Pre-1970 times in ordinary FUSE attributes
  (`negative_attribute_round_trip`).** This measurement matters because
  5.5, point 8's refusal on a directory fails paths that need a successful
  LOOKUP of it, blocking healthy descendants; a caller that already holds
  the directory open can still look up a child in it. On #485's Linux VM
  (and before any relaxation is claimed for another Linux row of ADR 0004,
  L37 or L39, on that row's kernel per Q11), mount a synthetic read-only FUSE filesystem
  over `/dev/fuse` with zero timeouts and direct I/O (5.5, point 7),
  logging every request and reply in hex, and read application-visible
  `st_atim`, `st_mtim` and `st_ctim` (exact signed `tv_sec` and `tv_nsec`)
  through approved interfaces (`lstat(2)`, `stat(2)`, `fstat(2)`, and
  `statx(2)` as a signed cross-check from 7.39):
  - **Paths:** send each candidate `i64` seconds as its two's-complement
    `u64` bit pattern with `u32` nanoseconds in `fuse_entry_out`'s
    `fuse_attr` (`LOOKUP`, with a control run answering any follow-up
    `GETATTR` with distinct positive sentinel times to isolate `LOOKUP`,
    plus a run answering both with the candidate) and in `fuse_attr_out`'s
    `fuse_attr` (`GETATTR`, on an open descriptor via `fstat(2)` or on
    node 1, confirming from the trace that `FUSE_GETATTR` served the call).
  - **Vectors** (tested for `atime`, `mtime` and `ctime` individually and
    together, beside controls `(0, 0)` and `(1_700_000_000, 123_456_789)`):
    `(-1, 0)`, `(-1, 500_000_000)`, `(-2_147_483_648, 0)`,
    `(-2_147_483_648, 999_999_999)`, `(-2_147_483_649, 0)` and
    `(i64::MIN, 0)`, each checked against the identical application-visible
    `(tv_sec, tv_nsec)` (recording whether 64-bit pre-1901 instants
    round-trip, clamp or fail).
  - **Relaxation gate:** `ReplyTo::entry` and `ReplyTo::attr` keep 5.5,
    point 8's refusal until `negative_attribute_round_trip` matches every
    tested `(tv_sec, tv_nsec)` for both `LOOKUP` and `GETATTR` across the
    relaxed range on #485's Linux VM and each claimed row's kernel (Q11),
    WT1 and WT2 signedness and full-range rules are settled in
    `wire-time.md` (#82) after #51 Stage B, and a revision of 5.5, point 8,
    records the measured range and its 12.1 observation.
  - The current codec fix (5.5, point 8) is independent of this
    measurement, #485, #82 and #51 Stage B.

## 14. Review

The review records are
[2026-11-21-m2a-92-fuse-codec](../reviews/2026-11-21-m2a-92-fuse-codec.md)
and, for 5.4, point 12,
[2026-12-24-92-fuse-read-only-refusals](../reviews/2026-12-24-92-fuse-read-only-refusals.md).
