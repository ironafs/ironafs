<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Volume location and file-service reads, and operation grants

Status: draft (2026-12-24). Raised in issue #65.

Kind: protocol, with one behaviour part (5.7, the operation grants).
Class: S. A hostile or broken volume location server or fileserver
controls every byte decoded here, and the grant rule decides what cached
data a user may read ([README](README.md), "Review class per kind": a
protocol specification, and a behaviour specification touching
authorisation).

Sections keep their numbers once the specification is reviewed. Labels
follow [README](README.md), "Labelling claims". Source ids (V1, D1 and so
on) are in section 12.

**The observations in 12.1 come from one lab.** They cover site flags
and UUID octets (B1), what one server release accepted and sent in
five recorded reads by a lab prototype (B2, B3), and the layouts a
program read out of two recorded campaigns of the stock client against
that release (B4, B5).
No admissible document gives the argument and result layouts of the
AFS-3 volume location and file-service procedures (section 12, "What was
not used"). A layout is stated here only where 12.1 shows it, for the
cases recorded there; the rest remain MISSING or UNVERIFIED, and
nothing is coded from a MISSING or UNVERIFIED point. Section 13, Q1 says
for each group of claims what may be coded, what is refused meanwhile,
and what waits for which observation. This draft
sets out which procedures M2a uses, their roles, the caps, the hostile-input
rule for every field, the fallback catalogue, the error mapping and the
grant rule.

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

ADR 0004, C22, points 1 to 3 (**Firm**):

> 1. Cached data is read only with a **grant**. A read grant is minted only
>    from a status reply for that file, fetched in the reader's own context
>    and generation, carrying the server's access mask for that caller. Each
>    item of a bulk status reply counts on its own. A shared-pool grant is
>    minted only from authoritative evidence (C21, point 6).
> 2. The decision that a mask and mode bits allow reading follows the ACL
>    specification (C6). Where it cannot be made reliably, the reader's own
>    data fetch decides.
> 3. The client never infers a file's rights from its directory.

ADR 0004, C46, points 3 and 4 (**Working**):

> 3. **An AFS abort code is classified by the RPC and the server that
>    returned it, never by its number alone.**
> 4. **A failure never looks like success:** never an empty or short
>    listing, zero bytes or a made-up attribute.

ADR 0004, N5, points 2 and 3 (**Firm**):

> 2. Everything else is a **hint**: DNS answers, rxnull replies, rxkad
>    replies, Rx aborts, timeouts, capability words read without that
>    protection, and anything `aklog` reports.
> 3. A hint may lower trust, or choose between RPC variants the catalogue
>    lists as equivalent (N20). A hint never raises or satisfies a floor,
>    never learns or renews a pin, and never authorises an exception.

ADR 0004, N20, points 1 to 5 (**Working**):

> 1. The protocol crate holds one static catalogue. For each optional RPC it
>    states: what announces it, its fallback, and whether the fallback keeps
>    the same guarantees.
> 2. A fallback is used only where the catalogue lists one.
> 3. Abort codes are classified by RPC and server (C46).
> 4. Example: the bulk status call after a listing, and its fallback, is a
>    catalogue entry whose order of use rests on A8.
> 5. A fallback that keeps the same guarantees may be chosen on a hint
>    (N5, point 3). One that does not requires evidence (N5, point 1); where
>    the caller asked for the stronger guarantee, the operation fails
>    instead.

ADR 0004, N28, points 1 to 4 (**Firm**):

> 1. AFS-3's caller access and mode restrictions are normalised at the
>    protocol boundary into **operation grants**: one internal type, a set
>    of operations. The core never interprets AFS rights letters.
> 2. The AFS-3 mask-to-operations evaluator is confined to one module plus
>    the codecs. An `xtask` check enforces it.
> 3. **Unknown bits grant nothing.** A test proves it.
> 4. Every access answer an OS layer gives (L1) is backed, **per
>    right**, by a current server-derived grant. Mode bits are metadata
>    only.

ADR 0004, N31, points 1 to 3 (**Firm**); point 2 partly superseded by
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
> 3. Older published AFS documents are cited for facts only, in IronAFS's
>    own words, each edition registered before use, with corroboration for
>    anything that affects interoperability or correctness. A claim that
>    would fix wire or on-disk behaviour stays unverified until
>    corroborated. Counsel reviews this citation policy before the first
>    release. A registered edition can settle assumption A9 as the overview
>    states.

ADR 0004, N38, points 1 to 3 (**Firm**):

> 1. **The data version is unsigned 64-bit** in every internal type, cache
>    key, IPC field and journal field.
> 2. **Volume, vnode and uniquifier are typed unsigned 32-bit** under the
>    `afs3` protocol identifier. They are distinct types, not bare integers.
>    The signedness is IronAFS's reading; the file-service specification
>    (C6) confirms it against its sources before any format that stores
>    them is frozen.
> 3. **Legacy protection ids are typed signed 32-bit**, with checked
>    conversions and tests for negative ids.

ADR 0004, O40, point 1 (**Working**):

> 1. IronAFS assumes the file service offers 64-bit fetch and store calls
>    beside 32-bit ones; the specification work (C6) confirms it. The client
>    uses the 64-bit calls by default, and the 32-bit calls only when a
>    server lacks them. Files
>    across the 2 GiB and 4 GiB boundaries are tested.

ADR 0004, assumption A8 (an assumption of the overview; it changes with
the ADR):

> We assume an AFS-3 fileserver accepts InlineBulkStatus after a directory
> listing, and that BulkStatus is the fallback when a server refuses it.
> Both RPCs exist; their order of use is our assumption `[DES-076]`.

ADR 0006, decision 1, point 5, its last list (**Firm**), the part that
binds an abort code's effect here:

> Whatever its code says (C46, point 3), it never:
> - marks a server down for other calls or other contexts;
> - discards, expires or marks unusable a token or credential; […]
> - changes a negotiation profile, floor or pin (N5, point 3; N6,
>   point 1);

Section 9 shows where each is kept and which test fails if it is broken.

## 2. Scope

1. **Covered:**
   - the procedures M2a calls on the volume location service and the
     file service, for reads only (5.1.2), each with its arguments, its
     results, its caps, the hostile-input rule for every decoded field,
     the error mapping and the grants it needs or mints;
   - the common values those procedures carry: the file id, the status
     record, the callback promise and the volume sync record, as far as
     their decoding and their hostile-input rules go (5.1.3);
   - the static fallback catalogue entries for these procedures (5.8,
     ADR 0004 N20);
   - the mapping of AFS-3 caller access and mode restrictions to the
     core's operation grants for the read-only M2a operations (5.7, ADR
     0004 N28, points 1 and 3);
   - the classification of abort codes for these procedures (5.9, C46,
     point 3).
2. **Not covered, and where it is covered:**
   - Rx, the call lifecycle, abort delivery and which aborts are matched:
     [rx.md](rx.md) (#55) and ADR 0006;
   - the XDR codec, its caps model and strictness: [xdr.md](xdr.md);
   - the directory object fetched with these procedures: the directory
     format specification (#56);
   - the callback promise's meaning and the callback procedures,
     including the procedure that gives callbacks up: the callback
     specification (#66). This specification only decodes the promise and
     hands it over;
   - the conversion of every wire time field: the wire time-field table
     (#82, C38). This specification names the fields and hands them over;
   - what in a reply identifies a volume's incarnation (the volume sync
     record among others): the volume incarnation specification (#78,
     C25);
   - mount points, volume selection and `@sys`: the namespace
     specification (#80);
   - how cell database servers are found: C33 and its DNS specification;
   - writes, stores, creates, locks, ACL reads and writes, and the token
     procedures: later specifications (M2b, M3). The grant rule for write
     operations is theirs;
   - the full ACL and mode-bit rule that the rxkad gate requires (C6,
     point 3; O50, point 3): the ACL specification. 5.7 states the M2a
     subset and is written so that the ACL specification can only narrow
     the grants it mints, or turn a denied case into one the server
     decides on a fresh, uncached call (5.7, point 7);
   - the simulator's volume location and fileserver models: #96, which
     implements this specification's behaviour.
3. **Procedures deliberately not used in M2a** (each `[OWN]`, with its
   reason):
   - the file-service name lookup procedure (registry number 161): names
     are resolved from the directory object (#56), and the status of the
     target comes from a status call in the reader's own context (C22,
     point 1); a second route to the same answer is a second decoder to
     fuzz;
   - the file-service time procedure (153): the keepalive and the server
     probe are C32's and the callback specification's;
   - the file-service capability query (65540): the 64-bit fetch is
     announced by its own answer (5.8, entry F1), so the query adds a
     round trip and a decoder for no decision M2a makes;
   - the volume location capability query (65537) and the older volume
     location lookups (503, 504, 518, 519): see 5.8, entry V1.

## 3. The design in short

1. Every procedure is an Rx call: a 32-bit procedure number, then the
   arguments in XDR; the reply is the results in XDR, or an abort with a
   32-bit code `[X1 "RPC Layer": UNVERIFIED]`.
2. M2a uses nine procedures: two volume location lookups and the
   address list (volume location service), and the status, bulk status,
   inline bulk status, 32-bit and 64-bit data fetch and volume status
   procedures (file service) (5.1.2).
3. Every reply has a byte cap that is also the Rx call's reply limit, so
   no reply larger than the cap is ever buffered. Every variable-length
   field has its own cap. Fixed-size records are decoded strictly, with
   no trailing bytes.
4. Every decoded field has a stated use and a hostile-input rule. A field
   that no decision here depends on is decoded, checked for type, and
   not interpreted.
5. A reply is checked against its own request before anything is minted
   from it: the bulk reply has one item per file asked for, a fetch
   returns no more than was asked and no less than the reply's own status
   says the file holds.
6. Rights come only from the caller's own status reply, item by item. A
   known bit grants the operations its letter allows; an unknown bit
   grants nothing. Mode bits only narrow a file's read and execute
   grants. Where the mask and the mode bits cannot settle it, no grant is
   minted and the server decides on a fresh fetch (C22, point 2).
7. Three optional procedures have catalogue fallbacks: the 64-bit fetch
   falls back to the 32-bit fetch inside its range, the inline bulk
   status to the bulk status, and either bulk status to one status call
   per file. Each keeps the same guarantees, so each may be chosen on a
   hint: the server's "unknown procedure" abort, or a bulk reply that
   fails its checks.
8. An abort code is classified by procedure and service before it means
   anything, and whatever it means, it acts only on the call and the
   context that received it.

## 4. Terms

- **VL service, file service:** the volume location service and the file
  service of an AFS-3 cell, reached as Rx services (5.1.2).
- **Procedure number:** the 32-bit number that starts a request and
  selects the procedure `[X1 "RPC Layer": UNVERIFIED]`.
- **File id (FID):** a volume id, a vnode number and a uniquifier, each a
  distinct unsigned 32-bit type (ADR 0004, N38, point 2).
- **Status record:** the file service's description of one file for one
  caller: type, length, data version, owner, mode, access masks, times
  and the rest (5.1.3).
- **Caller access mask:** the 32-bit word of a status record that gives
  the rights of the caller who made the call. **Anonymous access mask:**
  the word that gives the rights of an unauthenticated caller.
- **Rights letter:** one of the server-defined rights `r l i d w k a`,
  and the auxiliary rights `A` to `H` (5.7, point 1).
- **Known bit:** a bit of an access mask whose rights letter this
  specification names with a source (5.7, point 2). Every other bit is an
  **unknown bit**.
- **Operation grant:** the core's internal type, a set of operations a
  context may perform on one object (ADR 0004, N28, point 1). The
  operations named here are the M2a read operations of 5.7, point 4.
- **Callback promise:** the record a file service returns with a status,
  promising to notify the client of a change (#66).
- **Volume sync record:** a record returned with file-service results
  that describes the volume (#78); that it is of fixed size is
  UNVERIFIED (5.1.3, point 4).
- **VL entry:** the volume location service's record for one volume: its
  name, the ids of its versions, and its sites.
- **Site:** one server and partition that holds a version of a volume
  `[V7: UNVERIFIED]`.
- **Variant memo:** a bounded record, per context, server and catalogue
  entry, that a server refused an entry's preferred procedure (5.6,
  point 2). No memo means "use the preferred procedure".
- **Request cap, reply cap:** the byte caps of 5.2 for a message, which
  are also the Rx call's `rx.call.request_max` and `rx.call.reply_max`
  ([rx.md](rx.md), 5.7, point 1).

## 5. Specification

### 5.1 Layout

#### 5.1.1 Framing

1. **A request** is the procedure number as a 32-bit integer, then the
   procedure's arguments, XDR-encoded, carried as the Rx call's request
   bytes `[X1 "RPC Layer": UNVERIFIED]`. Requests in this form were
   served for four procedures `[B2, B3: OBSERVED (12.1)]`, and the
   stock client's requests under six numbers had this form, one of
   them, 65540, with no arguments and outside this specification
   `[B4, B5: OBSERVED (12.1, L1)]`. Whether the
   number is signed or unsigned on the wire does not matter for the
   values used here, which are all below 2³¹ (5.1.2).
2. **A reply** is the procedure's results, XDR-encoded, carried as the Rx
   call's reply bytes `[X1 "RPC Layer": UNVERIFIED]`. The replies of the
   five recorded procedures were words of four bytes, most significant
   first, and ended with their last result: no reply held a byte more
   than its layout in 5.1.3 and 5.1.4 gives
   `[B4, B5: OBSERVED (12.1, L3, L4, L6, L9, L10)]`. One part is not
   XDR: the counted bytes of a data reply (point 4). The receiver checks
   that the sender sent no more than expected `[X1 "RPC Layer":
   UNVERIFIED]`: here, the decoder rejects trailing bytes ([xdr.md](xdr.md),
   5.4, point 10) and the reply cap bounds what Rx accepts.
3. **A failure** reaches the caller as an Rx abort with a 32-bit code
   ([rx.md](rx.md), section 7, `Aborted`). Codes from the server are
   normally positive and codes from the Rx layer are negative `[V1
   errors.html, "AFS com_err tables": UNVERIFIED]`. Whether a procedure
   can also report a failure inside its results (for example per item of
   a bulk status) is MISSING (section 13, Q5).
4. **A data fetch** returns, after any fixed results, a length, then that
   many bytes of file data, then the rest of the results: X1 names this
   as one convention for streaming calls `[X1 "RPC Layer": UNVERIFIED]`.
   Every recorded reply to `fs.fetch_data64` held a zero word, a
   count *n*, *n* octets of the object and 120 further octets, 8 + *n*
   + 120 in all `[B2, B3: OBSERVED (12.1)]`
   `[B4, B5: OBSERVED (12.1, L10)]`. The 120 octets are the three
   records of 5.1.3, points 2 to 4, in that order
   `[B4, B5: OBSERVED (12.1, L6)]`. No fill follows the counted
   octets: after counts of 10 and of 11 the 120 octets began at once,
   off the four-octet boundary `[B4, B5: OBSERVED (12.1, L10)]`. So
   the counted octets are not an XDR opaque
   ([xdr.md](xdr.md), 5.1). A count that is one more than a multiple
   of four was not recorded. Whether the zero word is the upper half
   of a 64-bit count is MISSING, as is everything about
   `fs.fetch_data` (section 13, Q3).
5. **Services.** The file service is Rx service 1 at UDP port 7000; the
   VL service is Rx service 52 at UDP port 7003 `[V1 rxservice.txt:
   UNVERIFIED]` `[DES-011]`. Calls to both were served at those ports
   under those service ids `[B2, B3: OBSERVED (12.1)]`; a stock
   client's calls carried the same two ids ([rx.md](rx.md), 12.1,
   SA18). The service id cannot change on a connection
   after its first call `[X1 "Rx Connections": UNVERIFIED]`; IronAFS opens
   one connection per service ([rx.md](rx.md), 5.6).

#### 5.1.2 The procedures M2a uses

Numbers are from the registry's procedure-number tables. The registry is
registered (row E7) but no passage of it is allowlisted yet (section 13,
Q2), so a number is UNVERIFIED until an observation shows it. Five
have been shown: a server answered a request under each of 132, 65537,
527 and 533 with a reply that fits the procedure
`[B2, B3: OBSERVED (12.1)]`, and the stock client's calls under those
four and under 65536 were answered with replies whose known values
are those of the objects asked for
`[B4, B5: OBSERVED (12.1, L1, L3, L4, L6, L7, L9, L10)]`. None is
taken from an interface definition or a generated definition (ADR 0004,
N31, point 2). The "Registry source" column is the registry's own note of
where each number came from.

| IronAFS name | Registry name | Service | Number | Registry source | Purpose in M2a | Label |
|---|---|---|---|---|---|---|
| `vl.get_entry_by_name` | GetEntryByNameU | VL | 527 | IBM AFS 3.4 | the VL entry for a volume name (#80 picks the name) | `[V1 rx/VL.txt: UNVERIFIED]` `[B3: OBSERVED (12.1)]` `[B4, B5: OBSERVED (12.1, L1)]` |
| `vl.get_entry_by_id` | getEntryByIDU | VL | 526 | IBM AFS 3.4 | the VL entry for a volume id and version (read/write, read-only or backup) | `[V1 rx/VL.txt: UNVERIFIED]` |
| `vl.get_addrs` | GetAddrsU | VL | 533 | IBM AFS 3.4 | the addresses of a server named in an entry by identity rather than address (5.1.4, point 3) | `[V1 rx/VL.txt: UNVERIFIED]` `[B3: OBSERVED (12.1)]` `[B4, B5: OBSERVED (12.1, L1)]` |
| `fs.fetch_status` | FetchStatus | file | 132 | IBM AFS 3.0 | one file's status record, callback promise and volume sync record | `[V1 rx/RXAFS.txt: UNVERIFIED]` `[B2, B3: OBSERVED (12.1)]` `[B4, B5: OBSERVED (12.1, L1)]` |
| `fs.bulk_status` | BulkStatus | file | 155 | IBM AFS 3.0 | the status records of several files in one volume | `[V1 rx/RXAFS.txt: UNVERIFIED]` |
| `fs.inline_bulk_status` | InlineBulkStatus | file | 65536 | a registration request (`shadow (#600)`) | as `fs.bulk_status`, preferred (5.8, F2) | `[V1 rx/RXAFS.txt: UNVERIFIED]` `[DES-076]` `[B4, B5: OBSERVED (12.1, L1)]` |
| `fs.fetch_data` | FetchData | file | 130 | IBM AFS 3.0 | a byte range of a file, directory or symbolic link, 32-bit offsets | `[V1 rx/RXAFS.txt: UNVERIFIED]` |
| `fs.fetch_data64` | FetchData64 | file | 65537 | a registration request (`reuter (#720)`) | as `fs.fetch_data`, 64-bit offsets, preferred (5.8, F1) | `[V1 rx/RXAFS.txt: UNVERIFIED]` `[V2 §4: UNVERIFIED]` `[B2, B3: OBSERVED (12.1)]` `[B4, B5: OBSERVED (12.1, L1)]` |
| `fs.get_volume_status` | GetVolumeStatus | file | 149 | IBM AFS 3.0 | a volume's quota and usage, for the operating system's file-system statistics | `[V1 rx/RXAFS.txt: UNVERIFIED]` |

`[OWN]` The registry's names are used only to identify the procedure;
the IronAFS names in the first column are the ones code and tests use.
The registry lists the 3.4-era volume location lookups as the latest; the
choice of those over the older ones is 5.8, entry V1.

The registry's source column for the file service's capability query
(65540), not used here, names an implementation's change history; the
procedures used here are noted as IBM releases or as registration
requests, so none of their numbers rests on implementation history as
the registry records it.

#### 5.1.3 Common values

The order, width and signedness of the fields in each record below are
MISSING unless a point says otherwise: no admissible document gives them
(section 12, "What was not used"). This revision states the positions
that the recordings of 12.1 show, from raw bytes, against values the
lab's own logs give ([README](README.md), "Sources and provenance",
rule 4; section 13, Q1). In each layout table a word is four octets,
most significant first, "w*N*" is the word at offset 4*N* of the
record, and a word no input varied is named by its position only.
What follows is also each field IronAFS needs or must tolerate, its
internal type, and its use. The hostile-input rule for each is in 5.4.
The role tables are the roles IronAFS needs (ADR 0004, C22, C25, N38,
and the leads named), not a statement of the wire layout: a role is
tied to a position only where a layout table says so. A role the
captures do not find is removed, and its use is redesigned, before any
code that reads it merges.

1. **File id.** A volume id, a vnode number and a uniquifier, decoded
   into three distinct unsigned 32-bit types `[ADR 0004 N38.2: Firm]`.
   A file service served requests that carried a file id as three
   32-bit words with the volume id first `[B2: OBSERVED (12.1)]`. In
   the reads by name the second and third words were the two
   identifier words of the name's directory entry, in the entry's
   order `[B3: OBSERVED (12.1)]`. The stock client sent the same
   form in 229 single requests and 23 items of two bulk requests, and
   for each of the 27 files the reply's length word was the size the
   lab logged for the file of that name
   `[B4, B5: OBSERVED (12.1, L5)]`. Which of the two is the vnode rests
   on the directory format's lead alone
   ([directory-format.md](directory-format.md), 5.1, point 8).
   The signedness is IronAFS's reading and stays UNVERIFIED until a
   capture with values of 2³¹ and above (Q6); section 13, Q1, row 5
   says which values are sent meanwhile.
2. **Status record.** In every recorded reply the record was 21 words,
   84 octets `[B4, B5: OBSERVED (12.1, L6)]`. What the words showed
   `[B4, B5: OBSERVED (12.1, L7)]`:

   | Word | Seen | States |
   |---|---|---|
   | w1 | 1 for every file, 2 for every directory, 3 for every mount object | the object's kind. Whether an ordinary symbolic link is 3 is MISSING: none was recorded |
   | w3 | the object's length in octets, for twelve distinct lengths from 10 to 4,194,304 | the length, as far as 32 bits carry it |
   | w9 | 0o600 for every file, as the client's listing showed; 0o777 for the directories, 0o644 for the mount objects | the mode bits, for these three values only: one value for each kind, never varied on one object, and no bit of 0o7000 seen (Q7). No kind bits were in this word |
   | w4 | 1 for every file, 0 for every mount object, and for a directory one more than the number of entries it held besides `.` and `..` | fits a count of the changes made to a directory. Its role as `data_version` for a file is UNVERIFIED: no file was written twice |
   | w2 | 2 for directories, 1 otherwise | fits `link_count`; never varied on one object: UNVERIFIED |
   | w13, w14 | two times in seconds, equal or one second apart, in the minute the listing showed | which is which is MISSING |
   | w0, w5, w10, w11, w12 | 1 in every record | MISSING |
   | w6 | 0 for directories, 1 otherwise | MISSING |
   | w7, w8 | 9 in every record | MISSING: the caller was anonymous and every object was open to anyone for reading and listing, so the two words, and the two bits, cannot be told apart |
   | w15 to w20 | 0 in every record | MISSING. An upper half of the length or of w4, if the record has one, was not seen |

   Each object's 21 words were the same in every reply that carried
   them. The fields IronAFS uses, by role, follow. That the record
   carries a role is UNVERIFIED unless the table above ties it to a
   word (Q1):

   | Field (IronAFS name) | Internal type | Use here | Label |
   |---|---|---|---|
   | `file_type` | closed enumeration: file, directory, symbolic link | the object's kind; selects which grants apply (5.7) | w1: 1 a file, 2 a directory `[B4, B5: OBSERVED (12.1, L7)]`; 3 seen for mount objects only, so the value of an ordinary symbolic link is MISSING (Q1) |
   | `link_count` | `u32` | attribute only | carried: UNVERIFIED; layout MISSING (Q1) |
   | `length` | `u64` | the object's size; bounds the data a fetch reply may hold (5.4, point 9; section 6, A3), never the length a request asks for, which is never 0 (5.5, point 2) | w3 for lengths below 2³² `[B4, B5: OBSERVED (12.1, L7)]`; an upper half MISSING (Q1, Q3) |
   | `data_version` | `u64` | the version of the bytes; compared for equality only | `[ADR 0004 N38.1: Firm]`; wire carriage MISSING (Q4); a 64-bit data version appears in published extension material `[DES-057]` |
   | `author`, `owner` | protection id, `i32` | attribute only; mapped by the layer | `[ADR 0004 N38.3: Firm]` for the type; carried: UNVERIFIED; wire signedness MISSING (Q1, Q6) |
   | `group` | protection id, `i32` | attribute only | as `owner` |
   | `caller_access` | `u32`, raw | the caller's rights (5.7) | `[ADR 0004 C22.1: Firm]` that the reply carries the caller's mask; layout MISSING (Q1, Q7) |
   | `anonymous_access` | `u32`, raw | recorded; grants nothing (5.7, point 6) | carried: UNVERIFIED; layout MISSING (Q1) |
   | `mode` | `u32`, raw; bits 0o7777 used | metadata, and the owner bits narrow a file's grants (5.7, point 5) | w9, for one value of each kind `[B4, B5: OBSERVED (12.1, L7)]`; a mode changed on one object, and the bits of 0o7000, UNVERIFIED (Q7); the rule for its bits `[V8 HDRWQ580: UNVERIFIED]` |
   | `parent_vnode`, `parent_unique` | `u32` each | recorded; grants nothing and identifies nothing (5.4, point 7) | carried: UNVERIFIED; layout MISSING (Q1) |
   | `client_mtime`, `server_mtime` | wire words, handed to the time table | modification times, converted by #82's table (C38) | carried: UNVERIFIED; layout MISSING (Q1; #82) |
   | any other word of the record | wire words | decoded, type-checked, not interpreted | MISSING (Q1) |

   That the access masks are 32-bit words is UNVERIFIED (Q1): the
   capabilities draft's prose describes a flag that depends on the
   insert right `[V3 §4: UNVERIFIED]`, which names the right but not its
   bit.
3. **Callback promise.** In every recorded reply a record of three
   words, 12 octets, after the status record
   `[B4, B5: OBSERVED (12.1, L6, L8)]`. Its first word was 1 and its
   third 2 in every record; its second was a number of a few thousand
   that fell by one each second over short spans and stood higher
   again after longer ones (12.1, L8). What they mean is #66's to
   state. This specification
   decodes it as fixed words and hands them unmodified, with the file id
   and the context, to the callback service (#66), which owns their
   meaning, their caps on time and their trust (C31, C32). Nothing here
   reads them.
4. **Volume sync record.** In every recorded reply a record of six
   words, 24 octets, after the callback promise
   `[B4, B5: OBSERVED (12.1, L6, L8)]`. Its first word was a time in
   seconds, the same for every object of one volume; the other five
   were 0. Decoded as fixed
   words and handed unmodified to the volume incarnation logic (#78,
   C25). Nothing here reads it.
5. **VL entry.** The fields IronAFS uses, by role
   `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]` `[ADR-008]`:

   | Field (IronAFS name) | Internal type | Use here |
   |---|---|---|
   | `name` | bytes | the volume's base name; checked against the request (5.4, point 12) |
   | `volume_ids` | one volume id per version: read/write, read-only, backup, and a release clone id | the ids of the versions; 0 means that version does not exist `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`. The page lists the release clone id among the lines it takes from the VL entry, not from the volume header; that the wire entry carries it is still UNVERIFIED (Q8), and M2a never calls it |
   | `sites` | a bounded list of sites | where each version lives |
   | `site.server` | an IPv4 address, or a server identity resolved through `vl.get_addrs` | the server to call (5.1.4, point 3) |
   | `site.partition` | `u32` | attribute (status and diagnostics); kept and compared as incarnation evidence by [volume-incarnation.md](volume-incarnation.md), 5.1.1 |
   | `site.flags` | `u32`, raw | which versions the site holds, and whether a read-only site is not released, of an old release or of a new release `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`. Only bits whose meanings Q8 establishes count for either (5.4, point 11) |
   | `entry_flags` | `u32`, raw | which versions exist; recorded |
   | any other word | wire words | decoded, type-checked, not interpreted |

   Which of these roles the wire entry carries is UNVERIFIED but
   where the layout below ties one to a word. Every recorded entry was
   262 words, 1,048 octets `[B4, B5: OBSERVED (12.1, L3)]`:

   | Words | Offset | Seen | States |
   |---|---|---|---|
   | w0 to w64 | 0 | the volume's name, one octet in the low octet of each word, then zero words | `name`, for names of 8 and 9 octets below 128. At most 65 words can hold the name: w9 to w64 were zero in every entry, so how many of them belong to it is MISSING, as is how an octet of 128 or more is carried |
   | w65 | 260 | 1, 2 or 3: the number of sites the lab's listing gave the volume | the count of site rows in use |
   | w66 + 11*i* | 264 + 44*i* | site row *i*: the eleven words of a server identity (point 6), which `vl.get_addrs` turned into the address of the server the listing named for that site; rows past the count were zero | `site.server`, by identity. A site that names its server by address was not recorded: MISSING |
   | w209 to w211 | 836 | 1 for each row in use, 0 otherwise | MISSING |
   | w212 to w234 | 848 | 0 | MISSING. Nothing shows where one table ends here and another begins. Every site was on its server's first partition, so `site.partition` fits the words at w209 if it counts from 1, or zero words here if it counts from 0 |
   | w235 + *i* | 940 + 4*i* | 0x14 for the site the listing called the read/write site, 0x12 for each it called a read-only site; 0 past the rows in use | `site.flags`, as two whole values. That they are three independent bits (0x04, 0x02 and a 0x10 on every row) is UNVERIFIED: no other value was seen. Every read-only site was released, so no release state is shown (Q8) |
   | w248 | 992 | the listing's read/write id | `volume_ids`, read/write |
   | w249 | 996 | the listing's read-only id for the three volumes that had a read-only version; the read/write id plus 1 for the volume that had none | `volume_ids`, read-only. A nonzero id here does not show that the version exists |
   | w250 | 1000 | the read/write id plus 2, for all four volumes; none had a backup version | fits `volume_ids`, backup: UNVERIFIED. A nonzero id here does not show that the version exists |
   | w251 | 1004 | 0 | MISSING |
   | w252 | 1008 | 0x3000 for the three volumes with a released read-only version, 0x1000 for the one without | `entry_flags`, as two whole values. The volume without a read-only version also had one site only and was never released, so what 0x2000 follows is UNVERIFIED (Q8) |
   | w253 to w261 | 1012 | 0 | MISSING |

   The offsets leave room for at most 13 site rows: 143 words lie
   between w66 and w209, and 13 between w235 and w248. No recorded
   volume used more than three, so the tables' true size is
   UNVERIFIED (Q8). This entry
   contradicts the lead that an id of 0 marks a version that does not
   exist `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`: the listing
   prints no id for such a version, and the wire entry carried one
   (12.1, L3). The release states of a read-only site, the meaning of
   the flag values and of the words from w209 to w234, and a release
   clone id
   remain MISSING (Q1, Q8). No site flag bit is named as a rule yet
   (5.4, point 11).
6. **Server identity.** Where a site names its server by identity, the
   identity is a UUID. V4 gives eleven XDR integers. The first three
   are unsigned, the time-low word then two 16-bit time fields. V4
   describes the two clock-sequence octets and six node octets as
   sign-extended to 32 bits. Its decoding text gives the clock-sequence
   fields a 16-bit range `[V4 §§4.1, 4.2: UNVERIFIED]`.

   The stock client sent the eight octets zero-extended. The servers
   sent them sign-extended `[B1: OBSERVED]`. In `vl.get_addrs` the
   stock client sent each of the eight octets as a word from 0 to
   255, octets of 128 and more among them, and the VL server answered
   with the same identity, sign-extended, and that server's address
   `[B4, B5: OBSERVED (12.1, L4)]`. Every identity a server sent, in
   an entry or in that reply, had the eight octets sign-extended and
   its second and third words below 65,536
   `[B4, B5: OBSERVED (12.1, L3, L4)]`. The rules below choose one
   form for requests in this
   specification and one for server replies `[OWN]`. The callback
   specification owns the client's reply form
   ([callbacks.md](callbacks.md), 5.5, point 3 and Q1).

   - In a `vl.get_addrs` request, send each octet zero-extended, as a
     word from 0 to 255. Use zero extension because it is the only
     client form observed. V4 describes sign extension. Never copy
     the reply words into the request.
     A VL server served such requests, with octets of 128 and more,
     from the stock client and from the prototype
     `[B3, B4, B5: OBSERVED (12.1, L4)]`. Whether a VL server also
     accepts the sign-extended form in a request is MISSING, and
     nothing here sends it (Q8).
   - In a reply, accept only sign extension. Check each signed word
     is in −128 to 127 before taking its value modulo 256. This keeps
     the clock-sequence fields to one octet each (Q8).

   In both directions each 16-bit time field is at most 65 535.
   Compare UUIDs by the 16 octets they denote, never by the eleven words.
7. **Server address.** An IPv4 address, four octets `[DES-058]`. One
   address arrived as one word, most significant octet first
   `[B3: OBSERVED (12.1)]`; so did the addresses of both of the lab's
   fileservers, in eight replies `[B4, B5: OBSERVED (12.1, L4)]`.

#### 5.1.4 Arguments and results, per procedure

For each procedure: what IronAFS sends, what it decodes, the grants it
needs before it is sent, what it mints, and its error rows (5.9). Field
order within a message is MISSING (Q1) unless its point states it.
Offsets count from the start of the request, whose first word is the
procedure number (5.1.1, point 1), or of the reply. Caps are in 5.2.

1. **`vl.get_entry_by_name`.**
   - Arguments: the volume name, as bytes. IronAFS sends only names it
     has validated: 1 to `vl.name_max` bytes, none NUL or `/` `[OWN]`;
     a server served a request that carried one 8-byte name as a
     length and then the bytes `[B3: OBSERVED (12.1)]`. The stock
     client's requests were the number, the name's length, the name's
     octets and then zero octets up to a multiple of four: no fill
     for two names of 8 octets, three zero octets for three names of
     9 `[B4, B5: OBSERVED (12.1, L2)]`. A length that leaves 2 or 3
     over a multiple of four was not recorded, so such a name waits
     (Q1, row 5).
   - Results: one VL entry (5.1.3, point 5), and nothing else: the
     reply was the entry's 1,048 octets
     `[B4, B5: OBSERVED (12.1, L3)]`.
   - Needs no grant: the location of a volume is not data (C22 binds
     reads of cached data). The answer is a hint over the null class
     (N5, point 2).
   - Mints nothing. The entry feeds the location cache (C33, point 7).
   - Errors: 5.9, rows VL.
2. **`vl.get_entry_by_id`.**
   - Arguments: a volume id, and which version it names (read/write,
     read-only, backup) `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`. The
     encoding of the version selector is MISSING (Q1).
   - Results, grants and errors: as point 1.
3. **`vl.get_addrs`.**
   - Called only for a site that names its server by identity (5.1.3,
     point 5).
   - Arguments: every recorded request was 64 octets: the number; a
     word 4; three zero words; then the identity's eleven words in
     the request form of 5.1.3, point 6
     `[B4, B5: OBSERVED (12.1, L4)]`. What the word 4 and the three
     zero words are is MISSING: nothing varied them (Q8).
   - Results: every recorded reply was 60 octets: the identity's
     eleven words in the reply form; three words that were each 1;
     and one address word (5.1.3, point 7)
     `[B4, B5: OBSERVED (12.1, L4)]`. Which of the three words counts
     the addresses is MISSING: each recorded server had one address
     (Q8). So the layout of a reply with more or fewer addresses is
     MISSING.
   - Needs no grant; mints nothing. Errors: 5.9, rows VL.
4. **`fs.fetch_status`.**
   - Arguments: one file id: the request is the number and the three
     words of 5.1.3, point 1, 16 octets
     `[B4, B5: OBSERVED (12.1, L5)]`.
   - Results: the file's status record, a callback promise and a volume
     sync record, in that order, 120 octets
     `[B4, B5: OBSERVED (12.1, L6)]`.
   - Sent for an object the caller holds a lookup grant on, through its
     directory (C22, point 6), or for a root the namespace names (#80).
     The server is the authority: the call is always allowed to be sent.
   - Mints: the grants of 5.7 for that file, in the caller's context and
     generation.
   - Errors: 5.9, rows FS.
5. **`fs.inline_bulk_status`, `fs.bulk_status`.**
   - Arguments: a list of 1 to `fs.bulk.fids_max` file ids, all in one
     volume `[OWN]` (a bulk call is made per volume, so its whole reply
     has one volume sync record to hand to #78).
   - For `fs.inline_bulk_status`, two recorded calls, of 3 and of 20
     file ids in one volume `[B4, B5: OBSERVED (12.1, L9)]`: the
     request was the number, a count *k* and *k* file ids; the reply
     was a count *k*, *k* status records, a count *k*, *k* callback
     promises and one volume sync record, 4 + 84*k* + 4 + 12*k* + 24
     octets. Item *i* was for file id *i*: its length word was that
     file's known size. No item failed, so how a failed item shows
     is not in this layout, and the call is not sent meanwhile
     (section 13, Q1, row 6). Nothing of `fs.bulk_status` was
     recorded.
   - Results: a list of status records and a list of callback promises,
     and a volume sync record; that the plain variant returns this
     composition is UNVERIFIED (Q1, Q5). That the lists stay positional
     when an item fails is UNVERIFIED (Q5); whether the inline variant
     reports a
     per-item failure inside the item, and how, is MISSING (Q5). The
     release notes of one implementation record a correction of the
     inline variant's reply in error cases `[V5: UNVERIFIED]`, which is
     why one failed item discards the whole reply (5.4, point 10).
   - Sent after a listing, for the entries of one directory the caller
     holds a read-directory grant on (5.7) `[ADR 0004 A8]`.
   - Mints: the grants of 5.7 for each item on its own, from that item
     only `[ADR 0004 C22.1: Firm]`, once the whole reply has passed 5.4,
     point 10.
   - Errors: 5.9, rows FS, and 5.8, F2 and F3, which say which failures
     lead to which fallback.
6. **`fs.fetch_data64`, `fs.fetch_data`.**
   - Arguments: one file id, an offset and a length. Every recorded
     `fs.fetch_data64` request was 32 octets: the number, the file
     id, a zero word, the offset, a zero word and the most octets
     wanted `[B4, B5: OBSERVED (12.1, L10)]`. The offset word took
     sixteen values up to 3,932,160, and the pieces it placed joined
     into files with the digests the lab logged. That each zero word
     is the upper half of the word after it is UNVERIFIED: no offset
     or length of 2³² or more was recorded (Q3). In
     `fs.fetch_data64` both are 64-bit; in `fs.fetch_data` they are
     32-bit `[V2 §4: UNVERIFIED]`; their signedness is MISSING (Q3), so
     IronAFS sends in `fs.fetch_data` only offsets and lengths whose sum
     is below 2³¹, which every reading of a 32-bit field carries `[OWN]`.
   - Results: the data length, the data, then the file's status record,
     a callback promise and a volume sync record (5.1.1, point 4), in
     that order for `fs.fetch_data64`
     `[B4, B5: OBSERVED (12.1, L10)]`. The count was the lesser of
     the octets wanted and the length less the offset in every
     recorded reply. For `fs.fetch_data` the composition is UNVERIFIED
     and the order MISSING (Q1, Q3).
   - Sent only with a read grant from a status reply in the caller's own
     context (5.7), except under C22, point 2's fallback, where no grant
     can be minted and the fetch itself decides (5.7, point 7). Directories
     and symbolic links are fetched the same way: a read-directory grant
     for a directory, a read-link grant for a link.
   - Mints: the grants of 5.7 from the status record in the reply, and
     the data, bound to that record's data version (5.4, point 9).
   - Its Rx reply limit is set per call to the bytes asked plus 2 048,
     never above the message cap (5.2).
   - Errors: 5.9, rows FS.
7. **`fs.get_volume_status`.**
   - Arguments: a volume id.
   - Results: a record (whether of fixed size is UNVERIFIED, Q1, Q9) of
     the volume's quota, blocks in use, and
     the partition's free and total blocks, and short strings: the
     volume's name, an offline message and a message of the day. These
     fields are the ones the reference documentation's quota and
     examination commands display; whether this procedure carries all of
     them, their units, widths and order are MISSING (Q1, Q9).
   - Sent for file-system statistics on a volume the caller has reached
     through a lookup grant. Gives a statistics answer only, used once
     and not cached; it is not a grant of the evaluator (5.7, point 4).
   - Its hostile-input rules are 5.4, point 14.
   - Errors: 5.9, rows FS.

### 5.2 Caps

Each cap is IronAFS's own `[OWN]`, with its reason, in the columns of
[xdr.md](xdr.md), 5.2, point 5. "Declared bound" is MISSING for every
field: no admissible document states one (section 12, "What was not
used"). The capture-backed revision records each declared bound found by
observation, and lowers a cap that exceeds it (xdr.md, 5.2, point 4).
Every message's reply cap is passed to Rx as `rx.call.reply_max`, and its
request cap as `rx.call.request_max`, so Rx never buffers more
([rx.md](rx.md), 5.7, point 1; xdr.md, 5.2, point 9.6).

The memory budgets assume the generator's proof (xdr.md, 5.2, point 9.3)
holds with these values; if it fails on a target once the layouts are
known, this table is amended at class S before the codec merges.

| Cap name | Field | Kind | Declared bound | Cap | Direction | Memory budget | Secret | Why |
|---|---|---|---|---|---|---|---|---|
| `vl.get_entry_by_name.request` | message | message | MISSING | 128 bytes | out | — | | a number and one short name |
| `vl.get_entry_by_name.request.name` | name | string or fixed (Q1) | MISSING | 64 bytes | out | — | | a read/write name is at most 22 characters `[V7 vos_create(1): UNVERIFIED]`; with a version suffix it stays far below 64 |
| `vl.get_entry_by_id.request` | message | message | MISSING | 64 bytes | out | — | | a number, an id and a selector |
| `vl.get_entry.reply` | message | message | MISSING | 4 096 bytes | in | 8 192 bytes | | one entry with a bounded site table; the reply of both lookups |
| `vl.get_entry.reply.name` | name | fixed: one octet a word, in at most 65 words (5.1.3, point 5) | MISSING | 64 bytes of name, in 260 on the wire | in | — | | as the request's name |
| `vl.get_entry.reply.sites` | sites | fixed: at most 13 rows of 11 words (5.1.3, point 5) | MISSING | 13 rows, 572 bytes | in | — | | the room the recorded entry has; bounds the loop (5.4, point 11) |
| `vl.get_addrs.request` | message | message | MISSING | 256 bytes | out | — | | a number, a UUID of eleven words and a few fixed words |
| `vl.get_addrs.reply` | message | message | MISSING | 2 048 bytes | in | 4 096 bytes | | one server's address list and fixed words |
| `vl.get_addrs.reply.addrs` | addresses | array | MISSING | 1 024 bytes | in | — | | 256 IPv4 addresses for one server |
| `vl.get_addrs.per_lookup_max` | calls | count | — | 8 calls | out | — | | the `vl.get_addrs` calls one VL entry may cause; sites beyond them stay unresolved and unusable (5.4, point 11), so a hostile entry cannot fan out |
| `fs.fetch_status.request` | message | message | MISSING | 64 bytes | out | — | | a number and one file id |
| `fs.fetch_status.reply` | message | message | MISSING | 1 024 bytes | in | 2 048 bytes | | a status record of at most `fs.status_record_max`, a callback promise of at most `fs.callback_record_max`, and a volume sync record; the decoder rejects trailing bytes |
| `fs.bulk_status.request`, `fs.inline_bulk_status.request` | message | message | MISSING | 512 bytes | out | — | | a number and the file id list |
| `fs.bulk_status.request.fids`, `fs.inline_bulk_status.request.fids` | file ids | array | MISSING | 384 bytes | out | — | | `fs.bulk.fids_max` (32) file ids of 12 bytes |
| `fs.bulk_status.reply`, `fs.inline_bulk_status.reply` | message | message | MISSING | 16 384 bytes | in | 32 768 bytes | | two lists of at most 32 items and one volume sync record (its fixed size UNVERIFIED, 5.1.3, point 4) |
| `fs.bulk_status.reply.statuses`, `fs.inline_bulk_status.reply.statuses` | status records | array | MISSING | 8 192 bytes, and no more items than file ids sent | in | — | | `fs.bulk.fids_max` × `fs.status_record_max`; the item count is checked against the request (5.4, point 10) |
| `fs.bulk_status.reply.callbacks`, `fs.inline_bulk_status.reply.callbacks` | callback promises | array | MISSING | 2 048 bytes, and no more items than file ids sent | in | — | | `fs.bulk.fids_max` × `fs.callback_record_max` |
| `fs.fetch_data.request`, `fs.fetch_data64.request` | message | message | MISSING | 64 bytes | out | — | | a number, a file id, an offset and a length |
| `fs.fetch_data.reply`, `fs.fetch_data64.reply` | message | message | MISSING | the bytes asked + 2 048, at most `fs.fetch.chunk_max` + 2 048 (1 050 624) bytes; set per call as the Rx reply limit (5.1.4, point 6) | in | 1 050 624 bytes | | the data, its two count words and the other records; for `fs.fetch_data64`, no padding (5.1.1, point 4) |
| `fs.fetch_data.reply.data`, `fs.fetch_data64.reply.data` | data | for `fs.fetch_data64`, counted octets with no fill, not an XDR opaque (5.1.1, point 4); for `fs.fetch_data`, MISSING (Q3) | MISSING | the length requested, at most `fs.fetch.chunk_max` | in | counted in the message's budget | | a reply never holds more than was asked (5.4, point 9) |
| `fs.get_volume_status.request` | message | message | MISSING | 64 bytes | out | — | | a number and a volume id |
| `fs.get_volume_status.reply` | message | message | MISSING | 2 048 bytes | in | 2 048 bytes | | a record of counts (its fixed size UNVERIFIED, Q9) and three short strings |
| `fs.get_volume_status.reply.name` | volume name | string (Q9) | MISSING | 64 bytes | in | — | | as `vl.get_entry.reply.name` |
| `fs.get_volume_status.reply.offline_message` | text | string (Q9) | MISSING | 256 bytes | in | — | | an administrator's one-line message |
| `fs.get_volume_status.reply.motd` | text | string (Q9) | MISSING | 256 bytes | in | — | | as above |

Other limits `[OWN]`:

| Name | Value | Applies to | Why |
|---|---|---|---|
| `vl.name_max` | 64 bytes | a volume name IronAFS sends | the name cap above; a longer name is refused locally (5.5, point 2) |
| `fs.bulk.fids_max` | 32 file ids | one bulk status call | keeps the reply cap small; the server's own bound is unknown (Q5), and a server that refuses a size is handled by 5.8, F3 |
| `fs.fetch.chunk_max` | 1 048 576 bytes | the length of one fetch | bounds one call's buffer; a larger read is several fetches |
| `fs.symlink.target_max` | 4 096 bytes | the length of a symbolic link's target | longer than any path the operating systems IronAFS serves accept; a longer link is refused (5.4, point 9) |
| `fs.status_record_max` | 256 bytes | one status record's encoded size, in every reply that carries one | one value for single and bulk replies, so a record that fits one fits the other; the capture-backed revision checks the captured size against it and amends both caps together |
| `fs.callback_record_max` | 64 bytes | one callback promise's encoded size | as above |
| `fs.variant_memo_ttl` | 3 600 s | how long a variant memo lasts (5.6, point 2) | a server upgraded in place is found again within an hour, and a forged "unknown procedure" abort costs at most that long |
| `fs.variant_memo.per_context_max` | 64 memos | variant memos one credential context holds | a context talks to few fileservers at once; beyond the cap the least recently used memo is evicted |
| `fs.variant_memo.total_max` | 1 024 memos | variant memos the daemon holds | bounds the table whatever the number of contexts; beyond it the least recently used memo is evicted. Each memo is a fixed record of at most 128 bytes, so the table holds at most 128 KiB |

### 5.3 Versions

Not applicable as a format version: these are peer procedures IronAFS
does not control ([README](README.md), "Formats IronAFS does not
control"). Variants of a procedure are catalogue entries (5.8).

### 5.4 Decoding

Every reply is decoded with the strict rules of [xdr.md](xdr.md), 5.4.
No field relaxes the XDR rules (xdr.md, 5.4, point 11). The site
flags in point 11 below are a raw word. In a `fs.fetch_data64` reply,
the counted octets are taken as they stand, with no fill after them
(5.1.1, point 4): they are not an XDR opaque, and the words before
and after them follow the XDR rules. So the checks an opaque would
bring are made here: before any octet is taken or any buffer sized,
the count is at most the length asked (point 9) and the reply is
exactly 8 bytes, the count and 120 bytes long (section 6, A12);
otherwise `FetchLengthMismatch` for the first and `ReplyInvalid` for
the second. The checks run in this order.
The first failure ends the decode and nothing from the reply is used
(xdr.md, 5.4, point 13) `[OWN]`.

1. **Rx outcome.** Only a `Completed` outcome is decoded. Its reply bytes
   are within the reply cap, because the cap was the call's
   `rx.call.reply_max` ([rx.md](rx.md), 5.7, point 5).
2. **XDR decode,** with the message's caps (5.2). A reply that fails is
   `ReplyInvalid` (section 7).
3. **Closed enumerations.** `file_type` is closed: a value outside the
   three known kinds rejects the record (`UnknownFileType`). In a bulk
   reply it fails the whole reply (point 10). `[OWN]`: an object
   IronAFS cannot classify cannot be served as any kind without making
   up an attribute (C46, point 4).
4. **Identifiers.** A file id, volume id or vnode is decoded into its own
   type, never a bare integer `[ADR 0004 N38.2: Firm]`. A protection id
   is decoded as a signed 32-bit value `[ADR 0004 N38.3: Firm]`; its
   wire word is read with a checked conversion, so a wire form other
   than the one captured is an error, not a wrapped value (Q6).
5. **Data version and length.** Each is assembled into a `u64` from its
   wire words with checked arithmetic (section 6, A1). The data version
   is compared for equality only. A data version lower than the one
   cached is never rejected here: it is C25, point 4's ambiguity, handed
   on `[ADR 0004 N29.2: Working]` (the client does not assume that a
   change moves the data version upward).
6. **Access masks and mode.** Kept raw. They are interpreted only by the
   grant evaluator (5.7). Mode bits above 0o7777 are ignored and counted
   (`mode_high_bits`), and never shown `[OWN]`: no source gives them a
   meaning, and a bit IronAFS cannot name is never metadata a user acts
   on.
7. **Parent fields.** `parent_vnode` and `parent_unique` are recorded and
   used for nothing in this specification: not for a grant (C22,
   point 3), not for identity (C11), and not to find a directory `[OWN]`.
   A later specification that uses them states its own rule.
8. **Times, callback promise, volume sync record.** Handed on unmodified
   (5.1.3, points 2 to 4). A failure in #82's conversion fails the
   attribute that needs it (C38, point 3), not the decode.
9. **Fetch consistency.** For a data fetch of `len` bytes at `offset`,
   with the reply's own status record giving `length` `[OWN]`:
   - the reply's data length is at most `len`; more is
     `FetchLengthMismatch`, and the reply is not used;
   - it equals `min(len, length − offset)` when `offset < length`, and 0
     when `offset ≥ length`; anything else is `FetchLengthMismatch`. The
     check is against the status record in the same reply, never a cached
     one: the file may have changed since the request was planned, and
     the reply's own record says which version the bytes belong to;
   - the reply's `file_type` is the kind the fetch was planned for
     (file, directory or symbolic link); otherwise `FetchObjectMismatch`,
     and the reply is not used;
   - the size caps are checked twice: on the status record the fetch was
     planned from, so no fetch is sent for an object over them, and again
     on the reply's own status record, so an object that grew, or a reply
     that claims more, is caught. A directory's `length` meets the
     directory format's caps (#56); a symbolic link's `length` is at most
     `fs.symlink.target_max`, else `SymlinkTooLong`;
   - a symbolic link whose `length` is 0, on the planning record or on a
     fetch reply's record, is `ReplyInvalid`: a link with no target
     cannot be served, and no 0-byte fetch is ever asked for;
   - a file or directory whose planning `length` is 0 needs no data
     fetch: it is empty under that record's data version. An undecided
     read of it (5.7, point 7) asks for status again in the reader's own
     context instead, which decides it;
   - a symbolic link is read whole: one fetch at offset 0 for its whole
     `length`. If the reply's `length` differs from the planned one and
     is still within `fs.symlink.target_max`, the link is fetched once
     more with the new length; a second difference fails the read with
     `FetchLengthMismatch`. A prefix of a link is never served;
   - an object read in several fetches (a directory, or a file read
     whole) is assembled only from replies with one `data_version`; a
     reply with another version restarts the assembly once from offset
     0, and a second change fails the read with `stale`;
   - the data bytes are bound to the reply's `data_version`; nothing is
     cached under any other version.

   A short fetch is never served as the file's content (C46, point 4).
10. **Bulk replies.** `[OWN]`, from C22, point 1:
    - the status list and the callback list each have exactly as many
      items as file ids were sent; otherwise the whole reply is
      `BulkCountMismatch` and unused, and the files are asked again one
      by one (5.8, F3);
    - each item is then checked, points 3 to 8. No item carries its file
      id, so a reply that is misaligned but complete cannot be detected
      item by item, and one implementation corrected its inline replies
      in error cases `[V5: UNVERIFIED]`. So, until Q5 shows that items
      stay positional when one fails, any rejected item, or any item that
      reports a failure, discards the whole reply, status records and
      callback promises alike, and the files are asked again one by one
      (5.8, F3);
    - a reply that passes mints each item's grants from that item alone
      (C22, point 1), and hands callback promise i, with file id i, to
      #66 only together with status record i.
11. **VL entries, field rules.** `[OWN]`:
    - `name` is at most its cap and holds no NUL; otherwise
      `ReplyInvalid`;
    - the count of site rows is at most 13, the rows the recorded
      entry has room for (5.1.3, point 5); a larger count is
      `ReplyInvalid`, before any row is read;
    - a volume id of 0 means the version is absent
      `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`; such a version is never
      called. The converse does not hold: a recorded entry carried
      nonzero ids for versions that did not exist (5.1.3, point 5), so
      a nonzero id is never taken as evidence that a version exists;
    - Each of the seven sites in 12.1 carried a bit with no name
      `[B1: OBSERVED]`, and so did the eighth, recorded since: every
      flag word held 0x10 (5.1.3, point 5)
      `[B4, B5: OBSERVED (12.1, L3)]`. Keep
      `site.flags` raw. Count each site with
      unnamed bits once in `site_unknown_flags`. This separate count
      is per lookup and bounded by the number of sites that fit
      the `vl.get_entry.reply.sites` byte cap (5.2).
    - A site with an unnamed bit is unusable and counted as such until
      Q8 has named or shown irrelevant every bit seen set on supported
      releases.
      After that, ignore only unnamed bits shown irrelevant when
      selecting and ranking sites. A site with any other unnamed bit
      is unusable and counted as such, even if it holds only other
      versions.
    - Before resolving or ranking a site, establish that it holds the
      version asked and, for a read-only site, establish its release
      state (5.1.3, point 5). Skip a valid site that holds only other
      versions without counting it as unusable if it passes the rule
      for unnamed bits above.
      Count a site as unusable if required evidence is missing, known
      release-state bits conflict or its server cannot be resolved.
      The other sites stand.
    - a read-only site that is not released or of an old release is
      excluded before replicas are ranked `[ADR 0004 C25.6: Working]`;
    - a site address in 0.0.0.0/8 (this network), 127.0.0.0/8
      (loopback), 169.254.0.0/16 (link-local), 224.0.0.0/4 (multicast)
      or 240.0.0.0/4 (reserved, which holds the limited broadcast
      address) is unusable: none is a fileserver a cell's VL service can
      meaningfully name, and loopback would point the client at the
      local machine. The one exception is loopback when the cell's own
      VL servers are configured at loopback addresses (a test venue);
    - resolve a site named by identity with `vl.get_addrs` only if it
      holds the version asked and passes the flag checks above. Each
      distinct server identity is resolved once per lookup, at most
      `vl.get_addrs.per_lookup_max` calls per lookup (a value to revisit
      once Q8 settles the site table's size); a site whose `vl.get_addrs` call fails, by any abort or
      decode failure, is unusable and counted, and the other sites
      stand;
    - an entry with no usable site for the version asked fails the
      lookup with `offline` (5.9). Until Q8 names the version and
      release bits, no site qualifies and every lookup that reaches
      site selection fails with `offline`. This is the safe state.
12. **VL entries, against the request.** `[OWN]`: for a lookup by name,
    the entry's base name equals the name asked, with the version suffix
    the namespace stripped (#80); for a lookup by id, the entry holds
    that id for the version asked. Otherwise the reply is
    `VlEntryMismatch` and unused. An entry for another volume is never
    cached under the one asked for.
13. **UUIDs** follow 5.1.3, point 6's reply checks. A failure is
    `ReplyInvalid`. The UUID in a `vl.get_addrs` reply is the one
    asked for, compared as 5.1.3, point 6 compares UUIDs; another is
    `ReplyInvalid`, and the site is unusable (point 11) `[OWN]`: an
    answer about another server must not give this one its address.
    All 11 recorded replies carried the UUID asked for (12.1, L4). **Address lists** from `vl.get_addrs` follow point
    11's address rule; an empty usable list makes the site unusable.
14. **Volume status.** `[OWN]`, for `fs.get_volume_status`:
    - if the reply names a volume id, it equals the one asked; otherwise
      `ReplyInvalid`;
    - every count (quota, blocks in use, partition free and total) is
      read as the captured type (Q9); a negative value, where the type
      is signed, makes that count unusable;
    - a count is turned into bytes only by checked multiplication with
      the block size Q9 settles (section 6, A10); an overflow makes that
      count unusable;
    - an unusable count fails the statistics answer (C46, point 4: no
      made-up attribute), with the generic failure (Q11);
    - the three strings are at most their caps; a NUL in one is
      `ReplyInvalid`. They are text for display only: never parsed,
      never used as a name or a path, and shown only with control
      characters escaped: octets below 0x20 and 0x7F, the code points
      U+0080 to U+009F where the text is valid UTF-8, and every octet of
      a string that is not valid UTF-8, so a server cannot write
      terminal escapes into the command line's output.

### 5.5 Encoding

1. Requests are encoded in the canonical form of [xdr.md](xdr.md), 5.5,
   with the request caps of 5.2 `[OWN]`. The UUID in `vl.get_addrs`
   uses the request form of 5.1.3, point 6.
2. The encoder refuses, before anything is sent `[OWN]`:
   - a volume name of 0 or more than `vl.name_max` bytes, or one holding
     NUL or `/`: `NameInvalid`, and the lookup fails with `not found`;
   - a volume id of 0, in a file id, in `vl.get_entry_by_id` or in
     `fs.get_volume_status`, or a bulk list that is empty, longer
     than `fs.bulk.fids_max`, or spans two volumes: a fault in the caller,
     `RequestInvalid`;
   - a fetch whose `offset + len` overflows `u64`, whose `len` is 0 or
     above `fs.fetch.chunk_max`, or, for `fs.fetch_data`, whose
     `offset + len` is 2³¹ or more (5.1.4, point 6): `RequestInvalid`,
     except the last, which is `RangeNotSupported`, the catalogue's
     out-of-range case (5.8, F1).

   Section 13, Q1 refuses more before sending while its rows are
   narrowed: row 5 for a volume name and for a file id, row 6 for a
   fetch.
3. No request carries a reserved field whose value IronAFS chooses until
   the capture-backed revision shows one; that revision states each
   reserved field's value on encode (README, "What every format
   specification states", point 5). The recordings show two
   requests with words that nothing varied, and they are sent as
   recorded `[B4, B5: OBSERVED (12.1, L4, L10)]`: in `vl.get_addrs`
   the word 4 and three zero words before the UUID; in
   `fs.fetch_data64` the zero word before the offset and the one
   before the length.

### 5.6 States and ordering

1. **Order of a read** `[OWN]`, from C22: status first, in the reader's
   own context (point 4 of 5.1.4); then the grant (5.7); then the fetch.
   A fetch's reply mints again from its own status record, and the data
   is delivered only under a grant minted from that record or one with
   the same data version (C22, point 4), except under 5.7, point 7, where
   the server's own answer to this caller is delivered once and nothing
   is cached.
2. **Variant memo** `[OWN]`, for 5.8's entries F1 and F2:
   - keyed by the catalogue entry (F1 or F2), the credential context,
     the cell with its protocol identifier and configuration generation
     (N27, point 6), and the server's address; entries never share a
     memo, so a refusal of one procedure says nothing about another;
   - only a refusal is stored. A memo is created only by the "unknown
     procedure" abort code (5.9, row R6) delivered as `Aborted` for that
     entry's preferred procedure on an eligible connection ([rx.md](rx.md),
     section 4, "Eligible connection"). No memo means "preferred"; a
     decoded reply to the preferred procedure deletes the memo, and
     creates nothing;
   - a memo lasts `fs.variant_memo_ttl`. The table is bounded by
     `fs.variant_memo.per_context_max` per context and
     `fs.variant_memo.total_max` in all (5.2); at either cap the least
     recently used memo is evicted first. An evicted memo only makes the
     next call try the preferred procedure again, so eviction never
     weakens anything and a flood of memos costs at most the table's
     fixed size;
   - it is a hint (N5, point 2): it chooses only between variants that
     keep the same guarantees (N5, point 3), it is never shared with
     another context (ADR 0006, decision 1, point 5), and it never
     changes a profile, a floor or a pin (N6, point 1);
   - when it expires, the next call tries the preferred variant again.
3. **Location cache.** A VL entry replaces the cached entry for that
   volume only when it passes 5.4, points 11 and 12. An abort code that
   asks for a fresh location (5.9) makes the client ask the VL service
   again; it never removes the cached entry by itself `[OWN]`, from ADR
   0006, decision 1, point 5: an unprotected abort evicts nothing.

### 5.7 Operation grants

The evaluator that turns an access mask and mode bits into operation
grants is one pure function in one module of `ironafs-proto`
`[ADR 0004 N28.2: Firm]`. Its inputs are one status record's
`file_type`, `caller_access` and `mode`, and nothing else: no owner, no
caller id, no other record. For each **mask operation** of point 4 that
applies to that `file_type`, its output says one of three things:
**granted**, **denied**, or **undecided** (the server decides, point 7).
The grant is the set of granted operations. The core sees only that
output `[ADR 0004 N28.1: Firm]`. The same module holds one more pure
function, the rights report (point 4), which reads only `caller_access`.

1. **The rights the server defines** for a directory's ACL `[V6
   fs_setacl(1), "-acl": UNVERIFIED]`, in IronAFS's own words:
   - `r`: read the contents of files in the directory, and see their
     attributes;
   - `l`: list the directory, see the directory's own attributes, and
     see its ACL;
   - `i`: add entries; `d`: remove or move entries out; `w`: change the
     contents and mode of files in it; `k`: set locks on files in it
     `[DES-052]`; `a`: change the ACL;
   - `A` to `H`: no meaning to the server; for applications
     `[V6 fs_setacl(1), "-acl": UNVERIFIED]`.
2. **Known bits.** The bit position of each letter in an access mask is
   MISSING (Q7). The evaluator's table of known bits is filled only from
   a capture that sets one right at a time and reads the mask back
   (Q7). Until it is filled, the table is empty, so every bit is unknown
   and the evaluator grants nothing: every mask operation is undecided,
   and goes to the server (point 7). This is the safe state, not a
   placeholder that guesses.
3. **Unknown bits grant nothing** `[ADR 0004 N28.3: Firm]`. A bit not in
   the known table, and each of `A` to `H` once their bits are known,
   adds no operation, whatever other bits are set. Setting or clearing
   an unknown bit never changes the output, granted, denied or
   undecided. The test is `unknown_bits_grant_nothing` (10.5, G1).
4. **The read-only M2a operations** `[OWN]`, each from point 1's lead
   and C22. For a mask operation, "needs" means the known bits of the
   object's own `caller_access`, from a status record fetched in the
   reader's own context and generation, and for a file also point 5's
   mode rule. With all the needed bits known: all set (and the mode rule
   met) is granted, any clear is denied. With any needed bit not yet in
   the known table, the operation is undecided.

   **Mask operations**, the evaluator's output:

   | Operation | Object | Needs | Lead |
   |---|---|---|---|
   | `lookup` (resolve a name in it, use a cached lookup result) | directory | `l` | `[V6 fs_setacl(1), "l": UNVERIFIED]`; C22, point 6 |
   | `read_directory` (open, list, resume a listing, fetch the directory object) | directory | `l` | as above; C22, points 6 and 7 |
   | `search` (an `X_OK` access answer on a directory) | directory | `l` | as above |
   | `read` (an `R_OK` answer, open for reading, read cached data) | file | `r` and `l`, and the owner read bit | `[V8 HDRWQ580: UNVERIFIED]` `[ADR-017]` |
   | `execute` (an `X_OK` answer) | file | as `read`, and the owner execute bit | `[V8 HDRWQ580: UNVERIFIED]` |
   | `read_link` (read a symbolic link's target) | symbolic link | `r` and `l` | `[OWN]`: no source states it; the stricter of the file rules, without mode bits (point 5); Q7 checks it |

   **Answers that are not mask operations** (not the evaluator's output,
   and not counted by G1):

   | Answer | Object | Rests on | Lead |
   |---|---|---|---|
   | attributes (serve a status record's attributes) | any | the server returned the record to this caller, in its context and generation; a cached record is served only under a current `lookup` on every directory consulted (C22, point 6) | C22, points 1 and 6 |
   | file-system statistics | volume | a `fs.get_volume_status` reply to this caller, used once and not cached | `[OWN]` |
   | the rights report (C7's `rights`) | any | the rights report function: the known letters set in `caller_access`, and whether unknown bits are present, without naming them as rights; with the table empty it reports no letters and "unknown bits present" for any non-zero mask | `[OWN]`; N28, point 3 |

   No other operation is granted in M2a. Every write-side operation
   (`i d w k a`) is outside M2a and outside these tables; M2a is
   read-only (O50, point 1), and the write grants are the M3
   specification's.
5. **Mode restrictions** `[V8 HDRWQ580: UNVERIFIED]` `[ADR-017]`:
   - for a directory, mode bits narrow nothing;
   - for a file, only the owner's bits count: without the owner read bit
     no one reads the file, whatever the ACL, and without the owner
     execute bit `execute` is not granted;
   - for a symbolic link, mode bits narrow nothing `[OWN]`: no source
     says the server applies them to a link;
   - mode bits never add an operation `[ADR 0004 N28.4: Firm]`.
6. **Masks that grant nothing.** `anonymous_access` is recorded and
   shown in diagnostics; it grants nothing to anyone `[OWN]`, because a
   grant comes only from the caller's own mask (C22, point 1). Rights are
   never taken from a directory's mask for a file in it (C22, point 3):
   a file's grants come from the file's own status record, even where
   that record's mask was computed by the server from the directory's
   ACL (Q7).
7. **Undecided operations** `[ADR 0004 C22.2: Firm]`. No grant is
   minted for an undecided operation, and the reader's own fresh call
   decides `[OWN]`:
   - `read` and `read_link`: the reader's own data fetch (5.1.4,
     point 6);
   - `read_directory` and `lookup`: the reader's own fetch of the
     directory object; a name is resolved from that fetch alone;
   - `search` and `execute`: these are access answers, and no call can
     decide them, so they are not granted (the closing paragraph of this
     point).

   The reply's status record is evaluated again. Data is delivered under
   a grant if that evaluation grants the operation; if it is still
   undecided, the data the server returned to this caller is delivered
   to that caller once, for that one request, and nothing from it is
   cached. A denied operation sends no call. A server refusal of the
   call is the answer (5.9).

   An undecided case exists today only while the known-bit table is
   unfilled (point 2). The case where a server lets a file's owner read
   it without `r` in a directory where the owner has `l` and `i`
   `[V6 fs_setacl(1), "DROPBOXES": UNVERIFIED]` needs the owner and the
   caller's id, which the evaluator does not take; in M2a such a read is
   denied when the bits are known, and the ACL specification (M2b)
   decides whether it becomes undecided. An access answer
   (`R_OK`, `X_OK`) is given only from a grant `[ADR 0004 N28.4: Firm]`,
   so where this point applies the access answer is "not permitted",
   even though a read may then succeed. Q7 must be settled before M2a's
   acceptance, or every access answer on a real cell is "not permitted".
8. **What a grant binds.** The grant minted here carries, besides its
   operations, what C22, point 4, lists: the context and generation, the
   file id, the volume's incarnation (#78), the record's data version,
   and an expiry (C23, with the callback promise's validity from #66).
   This specification supplies the operations, the file id and the data
   version; the other parts come from those specifications.
9. **M2a and the null class.** Over the null class every reply is a hint
   (N5, point 2) and nothing unauthenticated is cached (C20). So on a
   real cell in M2a a grant is minted for one request and used once.
   The rule above is exercised as written in the simulator's
   authenticated test profile (O50, point 1; #96).

### 5.8 The fallback catalogue

Entries of N20's static catalogue for these procedures. Each states what
announces the preferred variant, the fallback, whether the fallback keeps
the same guarantees, and what may choose it `[ADR 0004 N20.1: Working]`.
No other fallback exists for these procedures (N20, point 2).

| Entry | Preferred | Announced by | Fallback | Same guarantees? | Chosen on |
|---|---|---|---|---|---|
| F1 | `fs.fetch_data64` | a decoded reply to it from that server (5.6, point 2). A capability flag in the file service's capability query also announces it `[V2 §4: UNVERIFIED]` `[V1 cap/viced.txt: UNVERIFIED]`; M2a does not read it (section 2, point 3) | `fs.fetch_data`, for ranges whose end is below 2³¹ (5.5, point 2) | yes, inside that range: the same data, the same status record, the same grant rule. Beyond it there is no fallback: the read fails with `not supported` (`RangeNotSupported`) | a hint: the "unknown procedure" abort (5.9, R6) on `fs.fetch_data64`; nothing else |
| F2 | `fs.inline_bulk_status` | a decoded reply to it from that server | `fs.bulk_status` | yes: every item still counts on its own (C22, point 1), and the reply is checked as a whole (5.4, point 10) | a hint, as F1: the "unknown procedure" abort on `fs.inline_bulk_status`, and nothing else `[ADR 0004 A8]`. Other failures of the inline call go to F3 or to 5.9, as F3 says |
| F3 | either bulk call: `fs.bulk_status`, or `fs.inline_bulk_status` when its failure is not F2's | always available as a request; no announcement | `fs.fetch_status`, once per file | yes: a single status call is the base case of C22, point 1 | any of: the "unknown procedure" abort on `fs.bulk_status`; `BulkCountMismatch`, `ReplyInvalid` or any rejected item of either bulk reply (5.4, point 10); an abort of either bulk call in rows R5, R8, R21 or R22, which concern one file or the encoding and so may not apply to the others. Every other abort of a bulk call is classified by 5.9 for the whole listing, and the per-file calls are not made: a volume or server failure would fail each of them the same way |
| V1 | `vl.get_entry_by_name`, `vl.get_entry_by_id` | — | none in M2a | — | — |

Entry V1 `[OWN]`: the registry marks these lookups as from IBM AFS 3.4
`[V1 rx/VL.txt: UNVERIFIED]`, older than every server in the capture
matrix (#51). An older lookup would add decoders for entries without the
server-identity form, for servers IronAFS does not support. A VL server
that answers "unknown procedure" fails the lookup with `not supported`.

On F1: [O40](../adr/0004-architecture-3-operations.md), point 1, makes the
64-bit fetch the default and the 32-bit fetch the fallback, "only when a
server lacks" the 64-bit one. That a server lacks it is learned only from
its abort (5.6, point 2); that the 64-bit procedures exist beside the
32-bit ones is UNVERIFIED (Q3). A forged "unknown procedure" abort can at
most make files of 2 GiB and more unreadable from one server, for one
context, for `fs.variant_memo_ttl` (section 8).

### 5.9 Abort codes

Every abort code is classified by the procedure and the service that
returned it, never by its number alone `[ADR 0004 C46.3: Working]`. Every
code is a hint (N5, point 2). Whatever it means, it acts only on the call
that received it, in the context that owns the connection, within ADR
0006, decision 1, point 5: it never marks a server down for other
contexts, never touches a token, never changes a profile, floor or pin,
and never removes a cached entry. An abort on a connection that is not
eligible changes only counters (ADR 0006, decision 1, point 6).

Values are from the registry's error tables `[V1 errors.html: UNVERIFIED]`;
which of them each procedure returns, and when, is UNVERIFIED until the
lab's error scenarios (Q10). The descriptions are IronAFS's own.

| Row | Code | Registry table | Procedures | Meaning to IronAFS | Contract error (C46) | Action `[OWN]` |
|---|---|---|---|---|---|---|
| R1 | −1 | Rx | all | the peer's Rx considers the connection dead | `timed out` | none beyond the outcome; Rx's own timeout rules |
| R2 | −3 | Rx | all | the peer timed the call out | `timed out` | retry once under the call's deadline (reads only) |
| R3 | −5 | Rx | all | the peer saw a protocol error | the generic failure (Q11) | counted; not retried on that connection |
| R4 | −100 | Rx and volume | all | the server is restarting | `busy` | retry with jittered backoff to the deadline (C33, point 7); for the VL service, try the cell's next VL server |
| R5 | −450 to −454, −456, −457 | rxgen | all | a marshalling failure at either end | the generic failure (Q11) | counted; on a bulk call, 5.8, F3 |
| R6 | −455 | rxgen | all | the server does not know the procedure | per 5.8: fallback for F1, F2, F3; `not supported` for V1 and for a non-catalogue procedure | for F1 or F2, sets that entry's variant memo (5.6, point 2); for F3 and V1, no memo |
| R7 | 101 | volume | file service | the volume needs salvage | `offline` | try another usable site of a read-only version, else fail |
| R8 | 102 | volume | file service | no such vnode | `stale` for a known handle; `not found` for a fresh lookup; on a bulk call, 5.8, F3 finds which file | none |
| R9 | 103 | volume | file service | the volume is not on this server, or not on line | `offline` | ask the VL service again (5.6, point 3), then retry once at the new site |
| R10 | 106 | volume | file service | the volume is off line | `offline` | as R7 |
| R11 | 110 | volume | file service | the volume is busy for a while | `busy` | as R4 |
| R12 | 111 | volume | file service | the volume has moved | `offline` | as R9 |
| R13 | 112 | volume | file service | a temporary I/O failure at the server | `busy` | as R4 |
| R14 | 113 | volume | file service | the volume is being salvaged | `busy` | as R4 |
| R15 | 105 | volume | file service | the volume is not in service | `busy` | as R4 |
| R16 | 120 | volume | file service | the volume's residency is restricted | `offline` | as R7 |
| R17 | 363 524 | VL | the two VL lookups | no such entry | `not found` | none; a negative entry is not cached unauthenticated (C20) |
| R18 | 363 527 | VL | the two VL lookups | the name is not a valid volume name | `not found` | none |
| R19 | 363 521, 363 547, 363 552 | VL | VL service | the VL server's own I/O, memory or database failure | `busy` | try the cell's next VL server (C33) |
| R20 | any other code in the VL table (363 520 to 363 552) | VL | VL service | a failure that a read-only lookup does not expect | the generic failure (Q11) | counted |
| R24 | any code, and any decode failure | any | `vl.get_addrs` | that one server cannot be resolved | none for the lookup: only that site is unusable (5.4, point 11) | counted; R4 and R19 also try the cell's next VL server for that call |
| R21 | 1, 13 | system range (below 256) | file service | permission refused | `access`; on a bulk call, 5.8, F3 finds which file | none; no grant is minted (5.7) |
| R22 | 2 | system range | file service | no such object | `not found`, or `stale` for a known handle; on a bulk call, 5.8, F3 finds which file | none |
| R23 | any other code | — | any | not classified | the generic failure (Q11) | counted with procedure and code, never retried in a loop |

`[OWN]`, and the reasons:

- Rows R4, R7 to R16, R21 and R22 apply to every file-service procedure
  in 5.1.2, whole bulk calls included; rows R19 and R20 to every VL
  procedure; R17 and R18 to the two lookups, and R24 to `vl.get_addrs`,
  which comes first for that procedure.
- Rows R7 to R16 are classified as volume codes only for file-service
  procedures, because volume codes collide with system error numbers
  `[DES-055]` `[V1 errors.html, "AFS Volume Package Errors": UNVERIFIED]`.
  The same number from another service falls to R23.
- Rows R21 and R22 read a code below 256 as a system error number
  `[V1 errors.html, "Reserved codes": UNVERIFIED]`. System error numbers
  differ between operating systems, and a server may translate them
  `[V3 §4: UNVERIFIED]`; only the three numbers above are read, as the
  values the capture matrix's Linux servers are expected to return, and
  each is UNVERIFIED until a scenario shows it (Q10). Every other number
  in that range falls to R23.
- No row turns an abort into success, an empty listing or zero bytes
  (C46, point 4).
- A code that IronAFS's M2b and later token work will see (the rxkad and
  token tables) is outside M2a; it falls to R23 here.

## 6. Arithmetic

Every value from a reply is untrusted. Checked arithmetic and fallible
conversions throughout (coding standards rule 2); nothing saturates.

| Id | Operation | Operands' range | Bound and result at overflow |
|---|---|---|---|
| A1 | assembling `length` or `data_version` into a `u64` from wire words (5.4, point 5) | two 32-bit words, or one 64-bit word (Q3, Q4) | shift and `checked_add` in `u64`; cannot overflow for two 32-bit halves; a signed word is converted with `try_from`, failure is `ReplyInvalid` |
| A2 | `offset + len` for a fetch request (5.5, point 2) | `offset` < 2⁶⁴, `len` ≤ `fs.fetch.chunk_max` | `checked_add` in `u64`; overflow is `RequestInvalid` |
| A3 | `length − offset` and `min(len, length − offset)` (5.4, point 9) | both `u64` | computed only when `offset < length`, so it cannot underflow; else the expected length is 0 |
| A4 | the 32-bit fallback's range test, `offset + len < 2³¹` (5.5, point 2) | from A2 | compared in `u64`; never narrowed before the test; the narrowing after it is `try_from` and cannot fail |
| A5 | the fetch reply limit, `len + 2048`, at most `fs.fetch.chunk_max + 2048` (5.1.4, point 6) | `len` ≤ `fs.fetch.chunk_max` (5.5, point 2) | `checked_add` in `u64`; cannot overflow after 5.5's check; the bound is a compile-time constant assertion |
| A6 | a bulk list's byte size, `n × 12` (5.5, point 2) | n ≤ `fs.bulk.fids_max` | `checked_mul`; cannot overflow |
| A7 | bulk item counts compared with the request (5.4, point 10) | from the decoder, each ≤ its array cap | compared as `usize`; no arithmetic |
| A8 | protection ids, wire word to `i32` (5.4, point 4) | one 32-bit word | `try_from` or a bit-exact reinterpretation chosen by Q6, never `as` |
| A9 | the variant memo's expiry, `now + fs.variant_memo_ttl` (5.6, point 2) | the monotonic clock's 64-bit nanoseconds (C37) | `checked_add`; overflow treats the memo as expired |
| A10 | a volume status count in bytes, `count × block size` (5.4, point 14) | count from the reply; block size from Q9 | `checked_mul` in `u64`, after a negative count is refused; overflow makes the count unusable |
| A11 | UUID octets (5.1.3, point 6) | request octet 0 to 255, reply word −128 to 127 | request widens with `u32::from`. Reply uses `i8::try_from` (`ReplyInvalid` on failure) then a bit-exact `u8` reinterpretation through `from_ne_bytes` |
| A12 | a `fs.fetch_data64` reply's length, `8 + n + 120`, against the bytes Rx delivered (5.4, first paragraph) | *n* one 32-bit word, already at most `len` ≤ `fs.fetch.chunk_max` (5.4, point 9) | a reply under 128 bytes is `ReplyInvalid` before *n* is read; then `checked_add` in `u64`, compared with the reply's length for equality; a difference is `ReplyInvalid`. Nothing is sliced or allocated before it |

`[OWN]` for every row; each follows from the section it names.

## 7. Errors and failure

1. **One closed error set for this layer** `[OWN]`; tests assert the
   exact kind (coding standards rule 15). Each carries the procedure's
   IronAFS name and the cap or field name; none carries a value read
   from the reply (xdr.md, section 7, point 2):

   | Kind | When | Contract error (C46) |
   |---|---|---|
   | `ReplyInvalid` | the XDR decode failed (xdr.md, section 7), or a check in 5.4 gives this error, or a refusal of section 13, Q1, rows 5 and 6, while they are narrowed | the generic failure (Q11) |
   | `UnknownFileType` | 5.4, point 3 | `not supported` |
   | `FetchLengthMismatch` | 5.4, point 9 | the generic failure (Q11) |
   | `FetchObjectMismatch` | 5.4, point 9: the reply's file type is not the kind planned | `stale` |
   | `SymlinkTooLong` | 5.4, point 9: a link over `fs.symlink.target_max` | `not supported` |
   | `RangeNotSupported` | 5.5, point 2: a 32-bit fetch ending at 2³¹ or beyond (5.8, F1); while section 13, Q1, row 6 is narrowed, a 64-bit fetch that is not at offset 0; while row 5 is narrowed, a file id whose volume id is 2³¹ or more or whose other words are 256 or more | `not supported` |
   | `NameInvalid` | 5.5, point 2: a volume name that cannot be sent | `not found` |
   | `BulkCountMismatch` | 5.4, point 10 | none: the files are asked again one by one (5.8, F3) |
   | `VlEntryMismatch` | 5.4, point 12 | the generic failure (Q11) |
   | `RequestInvalid` | 5.5, point 2 | the generic failure (Q11); a fault in IronAFS, counted and logged |
   | `Aborted` with a code | the Rx outcome; 5.9 classifies it | per 5.9 |
   | the other Rx outcomes | [rx.md](rx.md), section 7 | `timed out` for `Timeout` and `DeadlineExceeded`; `interrupted` for `Cancelled`; for `Fenced`, the result C16 gives a fenced request; the generic failure for the rest |

2. **The reads that fail without a call** `[OWN]`: `SymlinkTooLong` when
   the planning record already shows it, `RangeNotSupported` and
   `NameInvalid`, with the contract errors in the table.
3. **Fail closed.** A rejected reply mints nothing, caches nothing and
   serves nothing. The operation fails or takes a listed fallback
   (5.8, C46, point 4). Site exclusions apply to individual sites
   (5.4, point 11). If none is usable, the lookup fails with `offline`.
4. **No panic** is reachable from any reply (coding standards rule 1).

## 8. Security

Who can send what this specification decodes: the cell's VL servers and
fileservers; and, because M2a runs over the null class, anyone on the
path, who can forge or change any reply (N5, point 2; ADR 0004, A13 and
O23). Unprotected aborts are matched by Rx first ([rx.md](rx.md), 5.9;
ADR 0006). They can try:

| Threat | What stops it |
|---|---|
| Exhausting memory with large lists, names or data | per-message reply caps enforced by Rx while it buffers, field caps and memory budgets (5.2); the fetch data never more than asked (5.4, point 9) |
| Growing the variant memo table with forged aborts from many addresses | only refusals are stored, per catalogue entry; per-context and total caps with least-recently-used eviction, which only restores the preferred procedure (5.2; 5.6, point 2) |
| Fanning out `vl.get_addrs` calls from one entry | `vl.get_addrs.per_lookup_max` (5.2; 5.4, point 11) |
| A link or directory that grows between status and fetch, or a reply of another kind | caps and kind checked again on the reply's own record; links read whole (5.4, point 9) |
| Server text with terminal escapes | volume status strings shown only escaped, never parsed (5.4, point 14) |
| Widening a user's rights with extra mask bits | unknown bits grant nothing (5.7, point 3); grants only from the caller's own record (5.7, point 6); an empty known-bit table until captures fill it (5.7, point 2) |
| Using one user's reply for another | grants bind the context and generation (5.7, point 8; C22, point 4); variant memos are per context (5.6, point 2) |
| Mode bits that seem to allow more | mode bits only narrow (5.7, point 5) |
| A short or long fetch served as the file | 5.4, point 9, against the reply's own status record |
| A bulk reply with misaligned or missing items | count check; any rejected item discards the whole reply; per-file fallback (5.4, point 10; 5.8, F3) |
| A VL reply naming another volume, or steering to loopback, link-local, multicast or reserved addresses | 5.4, points 11 and 12 |
| A forged "unknown procedure" abort forcing the 32-bit fetch | the fallback keeps the same guarantees inside its range (5.8, F1); the effect is one context, one server, files of 2 GiB and more, for at most `fs.variant_memo_ttl` |
| A forged abort code used to make the client drop state or mark a server down | 5.9's preamble and ADR 0006, decision 1, point 5 |
| A forged VL entry or status over the null class steering a read to a hostile server, or changing data | not stopped in M2a: that is the null class's residual (N5; O23; A13). Nothing from it is cached (C20) or reaches an authenticated path (C19) |
| A data version that goes backwards to replay old bytes | never assumed monotonic; equality only; C25, point 4 handles a lower version (5.4, point 5) |
| Crashing the daemon | no panics, checked arithmetic (section 6); the fuzz targets (10.4) |

## 9. How the invariants are kept

| Invariant (section 1) | Kept by | Test that fails if it is broken |
|---|---|---|
| Constraint 4 | 5.2; 5.4; 5.6, point 2; section 6; section 7, point 4 | fuzz targets (10.4); reject corpus (10.3); C5 (10.5) |
| C6, points 1 and 4 | every point labelled. The observations in 12.1 leave the procedure layouts open (section 13, Q1) | review of this specification (section 14); no codec for a MISSING layout merges (README, "Labelling claims", point 4) |
| C22, point 1 | 5.4, point 10; 5.7, points 4 and 6 | G3, G4 (10.5) |
| C22, point 2 | 5.7, point 7 | G6 (10.5) |
| C22, point 3 | 5.4, point 7; 5.7, point 6 | G5 (10.5) |
| C46, point 3 | 5.9 | E1, E2 (10.5) |
| C46, point 4 | 5.4, points 9 and 10; 5.9; section 7, point 3 | R8, R9, R10 (10.3); E3 (10.5) |
| N5, points 2 and 3 | 5.6, point 2; 5.8 | C1, C3 (10.5) |
| N20, points 1 to 5 | 5.8 | C1 to C4 (10.5) |
| N28, points 1 and 2 | 5.7, preamble | PROPOSED: an `xtask` check that only the evaluator's module and the codecs read `caller_access` and `mode` (gap, section 10.6) |
| N28, point 3 | 5.7, point 3 | `unknown_bits_grant_nothing` (G1) |
| N28, point 4 | 5.7, point 5 | G2 (10.5) |
| N31, points 1 to 3 | section 12. The observations in 12.1 do not replace the fixtures Q1 requires | review; each fixture's provenance row (10.1) |
| N38, points 1 to 3 | 5.1.3; 5.4, points 4 and 5 | R11, R12 (10.3); the type checks of the compiler |
| O40, point 1 | 5.8, F1 | C1, C2 (10.5); the 2 GiB and 4 GiB boundary reads in the simulator (#96) |
| A8 | 5.8, F2 and F3 | C3 (10.5); Q5's capture |
| ADR 0006, decision 1, point 5 | 5.6, points 2 and 3; 5.9 | E2 (10.5) |

## 10. Tests

Paths: `crates/ironafs-proto/tests/vl.rs`, `crates/ironafs-proto/tests/fs.rs`,
`crates/ironafs-proto/tests/grants.rs`; fixtures under
`crates/ironafs-proto/tests/fixtures/vl/` and `.../fs/` (coding standards
rule 15).

### 10.1 Golden vectors

No complete message vectors yet. For each procedure the capture-backed
revision adds request and reply fixtures from the lab's stage C
captures, reduced to what the test needs, with synthetic
names, ids and data, each with its fixture provenance (venue, server
release, date, scenario id) and a `docs/provenance.md` row if needed
([README](README.md), "Test vectors and fuzz targets", point 1). Each
vector varies one input from a known baseline (Q1).

For each clock-sequence and node octet, check the words by hand from
5.1.3, point 6. For octets 0, 127, 128 and 255 the request words are
0, 127, 128 and 255. The reply words are 0, 127, −128 and −1. Each
pair denotes the same octet.

### 10.2 Round-trip properties

Once the layouts are known: every request IronAFS encodes decodes, with a
test decoder written from this specification, to the values given (P1);
every accepted reply re-encodes, with a test encoder, to the bytes
received (P2, xdr.md, 5.4, point 8). For UUIDs the test decoder uses
the request form and the test encoder uses the reply form. Sending a
reply's UUID in `vl.get_addrs` preserves all 16 octets (5.1.3, point 6).

### 10.3 Reject corpus

Each case is a reply or request that must fail, with the kind and the
section. The layout-dependent bytes are built from the fixtures once
they exist; the rules are fixed now.

| Case | Input | Expected | Section |
|---|---|---|---|
| R1 | a reply one byte over its cap | Rx `ReplyTooLarge`; nothing decoded | 5.2; 5.4, point 1 |
| R2 | a reply with trailing bytes | `ReplyInvalid` | 5.4, point 2 |
| R3 | a status record with an unknown file type | `UnknownFileType` | 5.4, point 3 |
| R4 | a VL entry name over 64 bytes, or holding NUL | `ReplyInvalid` | 5.4, point 11 |
| R5 | a VL entry for a different name, or without the id asked | `VlEntryMismatch` | 5.4, point 12 |
| R6 | once Q8 names the bits, an otherwise eligible site at 0.0.0.1, 127.0.0.1, 169.254.1.1, 224.0.0.1, 240.0.0.1 or 255.255.255.255 (with the VL servers not at loopback) | the site unusable; no call to it | 5.4, point 11 |
| R7 | a reply UUID with a clock-sequence or node word of −129, 128, 255 or 256, or a 16-bit time field of 65 536 | `ReplyInvalid` | 5.1.3, point 6 and 5.4, point 13 |
| R8 | a fetch reply with one byte more than asked | `FetchLengthMismatch` | 5.4, point 9 |
| R9 | a fetch reply one byte short of what its own status record implies | `FetchLengthMismatch` | 5.4, point 9 |
| R10 | a bulk reply with one item fewer, or more, than asked | `BulkCountMismatch`; per-file calls | 5.4, point 10 |
| R11 | a status record whose data version or length words exceed the captured form | `ReplyInvalid` | 5.4, point 5 |
| R12 | a protection id word outside the captured form | `ReplyInvalid` | 5.4, point 4 |
| R13 | a request: a 65-byte volume name (`NameInvalid`); a volume id of 0, an empty or 33-item bulk list, a fetch of 0 bytes or over 1 MiB (`RequestInvalid`); a 32-bit fetch ending at 2³¹ (`RangeNotSupported`) | refused before sending | 5.5, point 2 |
| R14 | a symbolic link whose planning status length is 4 097 | `SymlinkTooLong`; no fetch sent | 5.4, point 9 |
| R15 | a link planned at 10 bytes whose fetch reply's own status says 4 097 | `SymlinkTooLong`; nothing served | 5.4, point 9 |
| R16 | a fetch planned for a link whose reply's status says directory | `FetchObjectMismatch` | 5.4, point 9 |
| R17 | a link planned at 10 bytes whose reply says 20, then 30 | one re-fetch, then `FetchLengthMismatch`; no prefix served | 5.4, point 9 |
| R18 | a bulk reply with the right counts and one item of unknown file type | the whole reply discarded; per-file calls | 5.4, point 10 |
| R19 | a volume status reply with a negative count, a count whose bytes overflow, a string holding NUL, or another volume's id | the count unusable and the answer failed, or `ReplyInvalid` | 5.4, point 14 |
| R20 | once Q8 names the bits, a VL entry with 9 candidate sites of the version asked, each naming a different server identity | 8 `vl.get_addrs` calls; the ninth site unusable. Two candidate sites naming one identity: one call | 5.4, point 11 |

### 10.4 Fuzz targets

In the top-level `fuzz/` crate (coding standards rule 20):
`ironafs-proto_vl_decode` and `ironafs-proto_fs_decode` decode arbitrary
bytes as each reply of 5.1.2, and assert: no panic; no allocation past
the memory budget (xdr.md's ledger); an accepted fetch reply holds at
most the length asked; an accepted bulk reply has the count asked.
`ironafs-proto_grants` runs the evaluator (5.7) on arbitrary masks,
modes and types, and asserts G1 and G2's properties on every input.

### 10.5 Acceptance cases

The grant cases run on the evaluator alone, the site case on the VL
decoder and site selection, and the others in the simulator (#96).

- **S1 site flags.** Before Q8 names the bits, no site qualifies and a
  lookup with a well-formed VL entry fails with `offline`. The remaining
  cases await the version and release bits in Q8. Set an unnamed bit
  on an otherwise usable site. It is unusable until Q8 accounts for
  every bit seen set on supported releases and shows that bit
  irrelevant. Once both conditions hold, its rank and the unusable-site
  count are the same as with the bit clear. In both cases keep the raw
  word and count the site in `site_unknown_flags`. A site with unknown
  version or a read-only site with unknown or conflicting release
  state is counted as unusable. Old and unreleased read-only sites are
  excluded. None is resolved or ranked. Skip a valid site holding only
  other versions without counting it as unusable if it passes the
  rule for unnamed bits. Otherwise count it as unusable. Other usable
  sites stand. With no usable site the lookup fails with
  `offline` (5.4, point 11).

- **G1 `unknown_bits_grant_nothing`.** For every mask m and every bit b
  not in the known table, and every mode and type: the output for
  `m | b` equals the output for `m & !b`, for every mask operation
  (granted, denied or undecided). With the table empty, every mask gives
  no granted operation, and every mask operation of the type is
  undecided. (N28, point 3.)
- **G2 mode narrows only.** For every mask, type and mode: the grant
  (the set of granted operations) with any mode is a subset of the grant
  with mode 0o7777. A file with the owner read bit clear gets neither
  `read` nor `execute`. A directory's whole output (granted, denied and
  undecided) does not depend on mode. (N28, point 4.)
- **G3 per item.** A bulk reply that passes, where item 1 grants `read`
  and item 2 does not: file 1 gets its grant, file 2 none. A bulk reply
  where item 2 is rejected: neither file gets a grant from it, and both
  are asked again alone. (C22, point 1; 5.4, point 10.)
- **G4 own context.** Two contexts list one directory; only the context
  whose status reply carried the mask holds the grant. (C22, point 1.)
- **G5 no inference from the directory.** A directory whose record
  grants `l` and `r`, and a file in it whose own record lacks `r`: the
  file gets no `read`. (C22, point 3.)
- **G6 the fetch decides.** With the known-bit table empty, a read, a
  link read and a listing each send a fresh fetch every time, deliver
  what the server returned to that caller once, and cache nothing; an
  `X_OK` answer is "not permitted". (C22, point 2.)
- **C1 64-bit default.** A server that answers `fs.fetch_data64` is
  never sent `fs.fetch_data`. (O40, point 1.)
- **C2 32-bit fallback.** A server that answers `fs.fetch_data64` with
  code −455: a read below 2³¹ uses `fs.fetch_data`; a read at 2³¹ and at
  2³² fails with `not supported`; after `fs.variant_memo_ttl` the 64-bit
  call is tried again; another context still tries the 64-bit call
  first; the same server's inline bulk call is still tried first (the
  memo is per entry). (N20; O40, point 1.)
- **C3 bulk fallbacks.** A server that answers the inline bulk call with
  −455 gets the bulk call; one that answers both with −455 gets one
  status call per file; one that returns a short bulk list, an
  undecodable one or one with a rejected item gets one status call per
  file; one that answers the bulk call with 103 gets no per-file calls,
  and the listing follows R9. (A8; N20.)
- **C5 memo bounds.** −455 aborts from 2 000 distinct server addresses
  in one context leave at most `fs.variant_memo.per_context_max` memos,
  and from many contexts at most `fs.variant_memo.total_max`; a decoded
  reply to the preferred procedure deletes its memo. (Constraint 4.)
- **C4 no fallback for the VL lookups.** A VL server answering −455 to
  `vl.get_entry_by_name` fails the lookup with `not supported`; no other
  lookup is sent. (N20, point 2.)
- **E1 classified by service.** Code 103 from a fileserver asks the VL
  service again; code 103 from a VL server is R23's generic failure.
  (C46, point 3.)
- **E2 an abort acts narrowly.** Code 111 on one context's fetch makes
  that context ask the VL service again; the cached entry stays until a
  valid VL reply replaces it, and another context's calls to that server
  are unchanged. (ADR 0006, decision 1, point 5.)
- **E3 failure never looks like success.** Code 102 on a fetch of an open
  file fails the read with `stale`; it never returns zero bytes. (C46,
  point 4.)

### 10.6 Gaps

- Every complete message vector and every reject case's bytes await
  the capture-backed revision (section 13, Q1).
- Every S1 case after the first, along with R6 and R20, awaits the
  version and release bits (Q8).
- The `xtask` check that confines the evaluator (N28, point 2): to be
  added with the evaluator's code; its issue is to be filed with the
  first `ironafs-proto` pull request that adds the evaluator.

## 11. Revisit if

From the working decisions this rests on:

- **N20:** an optional RPC needed for a supported cell has a fallback
  that cannot be described by the catalogue's fields.
- **O40:** the specification work for the file service (C6) shows a
  server behaviour that contradicts a point here (for example, no 64-bit
  fetch on a server in the capture matrix).
- **C46:** a layer's error mapping cannot express a contract error
  without losing what the user needs to act on it.
- **N29:** the specification for the callback service finds a callback
  whose effect cannot be stated as grant revocation plus scope.
- **C25:** the specification gate (C6) shows no reply field tells a
  restored volume from the original, or shows one that makes point 3
  unnecessarily broad.
- **C33:** (point 7, the location cache) the M2 tests show an
  out-of-scope query on any supported configuration.
- **A8:** the capture of a listing shows a different order of use.

This specification's own choices are reopened if:

- a supported release sets a bit Q8 has neither named nor shown
  irrelevant, a bit shown irrelevant proves to disqualify a site, or
  a fully released site is indicated only by the absence of other
  release bits (5.4, point 11 and Q8);
- a capture shows a server whose access mask already applies the owner
  mode bits, or one that does not apply them at all (5.7, point 5);
- a server in the capture matrix answers a bulk call larger than 32 file
  ids, or refuses one smaller (`fs.bulk.fids_max`);
- a server needs the older VL lookups (5.8, V1);
- fetch chunks of 1 MiB measurably slow reads (`fs.fetch.chunk_max`).

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| X1 | SPECIFICATION | "Rx protocol specification draft", N. Zeldovich, updated by J. Altman, 24 July 2026, register of editions row E5 ([README](README.md)). Cited by heading: "RPC Layer", "Rx Connections". Read only as the mechanically excerpted copy; its section "Historical Implementation Notes" was not read and is not cited (README, "Sources and provenance", rule 12). A lead only: every fact from it is UNVERIFIED (rule 14) | 3, 4, 5.1.1 |
| V1 | DOCUMENTATION | AFS Assigned Numbers Registry, register of editions row E7: procedure-number tables `rx/VL.txt` and `rx/RXAFS.txt`, the Rx service list `rxservice.txt`, the error tables `errors.html` and `et/VL.html`, the fileserver capability list `cap/viced.txt`, retrieved 2026-11-21. A lead until a passage is allowlisted (section 13, Q2) | 5.1.1, 5.1.2, 5.8, 5.9 |
| V2 | SPECIFICATION | T. Keiser et al., "AFS-3 Protocol Capabilities Query Mechanism", draft-keiser-afs3-capabilities-00, register of editions row E9: §3, §3.1, §3.2 and §4 prose only. Appendices A and B are excluded by name. A lead only | 5.1.2, 5.1.4, 5.8 |
| V3 | SPECIFICATION | as V2, §4, on the insert right named by one capability flag, and on error translation | 5.1.3, 5.9 |
| V4 | SPECIFICATION | T. Keiser and A. Deason (ed.), "AFS-3 Rx RPC XDR Primitive Type Definitions", draft-keiser-afs3-xdr-primitive-types-01, register of editions row E8: §3, §4.1 and §4.2 prose only; the structure shown in §4 is excluded by name. A lead only | 5.1.3 |
| V5 | DOCUMENTATION | OpenAFS 1.8.1 release notes, register of editions row E12. A lead only | 5.1.4 |
| V6 | DOCUMENTATION | OpenAFS reference page `fs_setacl(1)`, sections on the `-acl` option and "DROPBOXES", register of editions row E10. A lead only (rule 11) | 5.7 |
| V7 | DOCUMENTATION | OpenAFS reference pages `vos_examine(1)` ("OUTPUT") and `vos_create(1)` (the name length), register of editions row E10. A lead only | 5.1.3, 5.1.4, 5.2, 5.4 |
| V8 | DOCUMENTATION | OpenAFS Administration Guide, "How AFS Interprets the UNIX Mode Bits" (HDRWQ580) and "About Volumes" (HDRWQ177), register of editions row E11. A lead only | 5.7 |
| B1 | OBSERVED | [First file read by the lab prototype](../reviews/2026-12-22-462-first-file-read.md#contradictions-found-earlier-not-by-these-runs), 2026-12-22, VL rows and “Limits” | 5.1.3, 5.4, 12.1, 12.2, 13 |
| B2 | OBSERVED | The same record, “Runs”, “How it was checked”, “What the runs say about the specifications” and “Limits”: two recorded reads by identifier | 5.1, 12.1, 12.2, 13 |
| B3 | OBSERVED | [Second lab session](../reviews/2026-12-23-462-second-read.md), 2026-12-23, the same sections: three recorded runs, each a read by identifier and a read by name | 5.1, 12.1, 12.2, 13 |
| B4 | OBSERVED | The stage A campaign of 2026-12-08, run `P20261208T150938Z-c5e368826004`, whose venue [rx.md](rx.md), 12.1 records; its layouts as a program read them on 2026-12-24 ([record](../reviews/2026-12-24-65-read-layouts.md)) | 5.1, 5.4, 12.1, 12.2, 13 |
| B5 | OBSERVED | A second campaign in the same lab, 2026-12-12, run `P20261212T115248Z-485b3400dc54`, read the same way (the same record) | 5.1, 5.4, 12.1, 12.2, 13 |
| C | DECISION | [Claim record](../reviews/2026-11-20-adr-0004-claims.md) rows `[DES-011]`, `[DES-052]`, `[DES-055]`, `[DES-057]`, `[DES-058]`, `[DES-076]`, `[ADR-008]`, `[ADR-017]`, re-read against their sources on 2026-11-21, except `[DES-058]` (section 12.2) | 5 |
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md): constraint 4; A8, A13; C6, C7, C11, C16, C19, C20, C22, C23, C25, C33, C37, C38, C46 ([part 1](../adr/0004-architecture-1-core.md)); O23, O40, O50 ([part 3](../adr/0004-architecture-3-operations.md)); N5, N6, N20, N27, N28, N29, N31, N38 ([part 4](../adr/0004-architecture-4-negotiation.md)) | 1, 2, 5, 8, 9, 11 |
| D2 | DECISION | [ADR 0006](../adr/0006-rx-unprotected-packets.md), decision 1, points 5 and 6 | 1, 5.6, 5.9, 8 |
| D3 | DECISION | [rx.md](rx.md) and [xdr.md](xdr.md) | 4, 5, 7 |
| D4 | DECISION | [ADR 0001](../adr/0001-licence-and-dont-copy.md), "Don't copy"; [coding standards](../coding-standards.md), rules 1 to 3, 8, 15 and 20 | 5.4, 6, 7, 10, 12 |
| O | OWN | every point tagged `[OWN]`, with its reason in place | 5, 6, 7 |

**What was not used.** No source code, test data, interface definition or
generated definition of any AFS or Rx implementation was read for this
specification, and none is cited. No copy of the 1991 AFS-3 programmer's
references was used: the drafts above cite them as donated developer
documentation `[V4 §1]`, but no copy whose provenance is independent of
every implementation's repository has been found, so none is registered
(README, "Sources and provenance", rule 10; section 13, Q12). The
registry's tables, the drafts and the documentation pages are cited for
facts only, in IronAFS's own words; none is quoted, and no figure,
structure, constant name or example from any of them is reproduced. The
names of caps, fields, grants and errors here are IronAFS's own; the
procedure names in 5.1.2's second column are the registry's names for
the procedures, used only to identify them. Two drafts embed code
fragments under another licence: the structure in V4 §4, and V2's
Appendices A and B. They are excluded by name in the register.

### 12.1 Observed behaviour

**B1 (record INSPECTED).** Two models read the stock client's
2026-12-08 recordings with the maintainer's permission and agreed on
these findings, while ADR 0001 and the specifications' README still
state the stricter rule
([B1](../reviews/2026-12-22-462-first-file-read.md#contradictions-found-earlier-not-by-these-runs)).
Each of the seven sites carried a bit with no name. The client
zero-extended the eight UUID octets and the servers sign-extended them
`[B1: OBSERVED]`. B1 does not name the client message; L4 below does.

The offline test took its expected flags from the same recordings.
The EXECUTED file reads of 2026-12-22 (B2) used one server release and
did not exercise VL; those of the night after (B3) did. The flag
meanings remain UNVERIFIED but for what L3 records. B1 gives no
verified release number, client system or capture tool for the earlier
readings; B4 below is the same campaign, with its venue. The reduced
fixtures are MISSING (Q1, Q8).

**B2 and B3 (EXECUTED).** On 2026-12-22 and in the night after it, a
program that is never shipped and never merges read one known 40-byte
file from released servers in the same lab: by its identifier in two
recorded runs (B2), and by its identifier and by a volume name and a
file name in three more (B3). Every run started from freshly reset
machines. The servers were released software run as a black box. The
sender was IronAFS's own, so only what a server accepted or sent is an
observation here, and that a program decoded a reply states no layout.
A separate checker compared each recording with the program's log, and
no model read a recording. "(program)" marks what rests on the
program's own checks alone.

Their limits are the two records' own. The records give the expected
server release from the lab's build record; the version line of the
sessions' own logs was not read, so the release is MISSING as fixture
provenance. Neither record gives the client's operating system and
version or the capture tool and its version: MISSING. Read since, on
2026-12-24: in each of the five sessions the log of every file
server read from prints the package line
`openafs-fileserver 1.8.16.1-1`, and every role's log, the client
machine's among them, opens with the kernel string of Debian's Linux
7.1.8 package. The capture tool's version
line is in no log. B3's checker had not passed its last review, and the
maintainer ruled that its result counts. One server release, one
client address, no loss reported, the null class.

- The file service answered at UDP port 7000 under service 1
  (the service id: program), and the VL service at port 7003 under
  service 52.
- Requests under 132 and 65537 were answered for a file and for a
  directory, and requests under 527 and 533 by the VL service.
- A file id went as three 32-bit words, the volume id first. By name,
  the second and third words were those the checker itself found in
  the recorded directory page for that name.
- A status record gave the type and the length of one file and one
  directory (program). No other field was read.
- A data reply held a zero word, a count, the data and 120 further
  bytes. Requests for more than the object's length returned 40 bytes
  of the file and 2,048 bytes of the directory, with matching counts.
- One 8-byte volume name, sent as a length and then the bytes, was
  answered with that volume's entry (the name: program).
- In the entry, the site count, the server identity, the flags and
  the read-only id were where the program expects them. No record
  states those positions.
- A `vl.get_addrs` request with the identity's octets zero-extended
  was answered. The two records do not print whether an octet was 128
  or more, or the reply's own form: checker and program take both.
  The reading of 2026-12-24 gives both, from these sessions'
  recordings (L3, L4).
- One address came as one word, most significant octet first.

Not exercised by B2 and B3: the numbers 526, 155, 65536, 130 and 149;
5.4, point 11's site rule, since the program chose a site by a rule of
its own; padding; the width of a data reply's length.

**B4 and B5 (EXECUTED recordings, read on 2026-12-24).** B4 is run
`P20261208T150938Z-c5e368826004`, the stage A campaign of 2026-12-08
whose venue, tools and windows [rx.md](rx.md), 12.1 records. B5 is
run `P20261212T115248Z-485b3400dc54`, a second campaign in the same
lab on 2026-12-12 UTC, from 11:52:47Z to about 12:36:42Z, whose record
the owner signed that day. In both, the stock client ran as a black
box against one database server and two fileservers, on Linux 7.1.8
guests, with a synthetic realm, cell, users and data, an anonymous
caller and the null security class, and both sides of the forwarding
hop were captured. The lab's build record and both signed records
give the servers and the client as Debian's OpenAFS 1.8.16.1-1
packages. No log of either run prints a version line, so the release
read from the run itself is MISSING as fixture provenance (Q1,
condition 3). The capture tool's version was not re-read for B5.

| Run | Window | Observation id | What the lab did |
|---|---|---|---|
| B4 | 001 | `OBS-7122f0e01c5f4e22-001` | a cold client start, then a long listing of a directory of 3 files, reached through two mount objects |
| B4 | 002 | `OBS-7122f0e01c5f4e22-002` | reads of files of 40, 65,536 and 1,048,576 octets |
| B4 | 003 | `OBS-7122f0e01c5f4e22-003` | 600 s idle |
| B5 | 001 | `OBS-bdb283d303cc1df5-001` | a cold client start, then a long listing of a directory of 20 files |
| B5 | 002 | `OBS-bdb283d303cc1df5-002` | reads of files of 704, 2,128, 3,536, 10,624 and 65,536 octets |
| B5 | 003 | `OBS-bdb283d303cc1df5-003` | six reads of 10,624-octet files around two restarts of the client |
| B5 | 004 | `OBS-bdb283d303cc1df5-004` | ten reads of 4,194,304-octet files, in two parallel batches; three of the files were in a fourth volume |
| B5 | 005 | `OBS-bdb283d303cc1df5-005` | one read of 65,536 octets while the hop's MTU was lowered |
| B5 | 006 | `OBS-bdb283d303cc1df5-006` | one read of 65,536 octets from a fileserver that was held frozen for a time |

The known values are the lab's own logs of each run: its volume
listing (each volume's ids, its sites and their kinds), the name,
size and SHA-256 of every file it made, and the client's long listing
(each file's mode, link count, owner, group and minute). B4 had three
volumes, each with a read/write version and a released read-only
version, over two fileservers. B5 had those and a fourth with a
read/write version only, reached through a mount object the lab made
as a read/write mount.

A program read the raw recordings: Python's standard library, and no
protocol analyser. It joined each call's request and reply from the
DATA packets by connection, call number and sequence, under the header
layout of [rx.md](rx.md), 5.1, and printed reduced tables: each call's
lengths, and the words under study with their offsets. A model wrote
the program and read those tables. No model read a recording, and
file contents were compared by digest only. The maintainer allowed
this reading on 2026-12-08 and 2026-12-24 while ADR 0001 and the
specifications' README state the stricter rule, as for B1. The
same program read the recordings of the five prototype sessions
(B2, B3) under the same permission, for what L3 and L4 take from
them. Two
earlier readings of B4 by other models (B1's) agree with this one at
every position; nobody had read B5. The recordings, the program and
its tables are kept in the private campaign record, outside this
repository.

Both capture sides gave the same request and reply bytes for every
call of all nine windows. All 292 calls were complete in both
directions, and no abort was recorded. "C" marks the client-facing
side, and a number is the one-based pcap record index of the call's
first packet. Offsets are decimal, from the start of the call's
request or reply bytes. A word is four octets, most significant
first; w*N* is the word at offset 4*N*.

1. **L1. Calls.** The stock client's calls, by first request word:

   | From, to | First word | Calls | Request octets | Reply octets |
   |---|---|---|---|---|
   | client to the VL service (service 52, port 7003) | 527 | 17 | 16 or 20 | 1,048 |
   | client to the VL service | 533 | 8 | 64 | 60 |
   | client to the file service (service 1, port 7000) | 132 | 38 | 16 | 120 |
   | client to the file service | 65537 | 191 | 32 | 8 + *n* + 120 |
   | client to the file service | 65536 | 2 | 8 + 12*k* | 4 + 84*k* + 4 + 12*k* + 24 |
   | client to the file service | 65540 | 10 | 4 | 8 |
   | file service to the client (port 7001) | 65538, 213, 214 | 17, 8, 1 | 4, 48, 48 | 440, 0, 0 |

   B4 001 C1 to C80, 002 C5 to C1014, 003 C77; B5 001 C1 to C80, 002
   C3 to C40, and windows 003 to 006. The last two rows are outside
   this specification: [callbacks.md](callbacks.md) owns the calls a
   file service makes, and nothing here uses 65540, whose reply was
   the words 1 and 7.
2. **L2. The lookup request.** w0 527, w1 the name's length, then the
   name and zero octets up to a multiple of four. Two names of 8
   octets (8 calls, no fill) and three of 9 (9 calls, three zero
   octets); B4 001 C1, C18, C35, C69; B5 001 the same records; B5 003
   C37, C57, C66, C93, C142, C160, C169, C196; B5 004 C20462. One of the 9-octet names was a volume's read-only id
   written in decimal, and the reply was that volume's entry (4
   calls).
3. **L3. The VL entry.** Every reply to L2 was 262 words, at the
   offsets of 5.1.3, point 5: 17 replies, for four volumes in B5 and
   three of them in B4. Against the lab's listing: w65 was the
   listing's number of sites (2, 3, 2 and 1); the site rows in use
   were in the listing's order, 15 rows over the seven entries, and
   each row's
   identity was the one L4 resolved to the address of the server the
   listing named; w235 + *i* was 0x14 for the read/write site and
   0x12 for a read-only site, in all 15; w248 and w249 were the
   listing's read/write and read-only ids. For the volume with no
   read-only version (B5 004 C20462) the listing gives no read-only
   id, w249 was the read/write id plus 1, and w252 was 0x1000 where
   the other three volumes had 0x3000. w250 was the read/write id
   plus 2 for all four, and no volume had a backup version.
   The prototype's three recorded entries (B3) had the same layout.
4. **L4. `vl.get_addrs`.** Eight calls, four distinct identities (the
   lab's two fileservers, in each campaign): B4 001 C4, C38; B5 001
   C4, C38; B5 003, four more. Request: w0 533, w1 4, w2 to w4 zero,
   w5 to w15 the identity. Its eight single octets were words from 0
   to 255, and each identity had four or more octets of 128 and
   above. Reply: the identity in w0 to w10, with those octets as
   words from −128 to 127; w11, w12 and w13 each 1; w14 the address
   of the server the listing named, most significant octet first.
   The prototype's three recorded requests (B3) also held octets of
   128 and more, zero-extended, and were answered the same way.
5. **L5. File ids.** In every request under 132, 65537 and 65536 a
   file id was three words: the volume id, then the two identifier
   words of the object's directory entry in the entry's order
   ([directory-format.md](directory-format.md), 12.1). The volume ids
   were the listing's read-only ids for three volumes and the
   read/write id for the fourth. Of the 32 entries asked for, 25
   had two words that differ: 24 files and one mount object. For each
   of the 27 files, the reply
   to the id taken from the entry of a name gave the length the lab
   logged for that name.
6. **L6. Three records.** The two replies to 65536 (L9) hold a count
   *k*, then 21 words for each of *k* files, a count *k*, then 3
   words for each, then 6 words. So the 30 words that are the whole
   reply to 132, and the last 30 words of every reply to 65537, are
   a record of 21 words, one of 3 and one of 6: 252 copies, for 39
   objects (an object counted once in each campaign).
7. **L7. The status record's words.** Each object's 21 words were
   the same in every reply that carried them. Against the lab's
   values: w1 was 1 for the 27 files, 2 for the 7 directories and 3
   for the 5 mount objects; w3 was the logged size of every file,
   2,048 for every directory and the length of each mount object's
   contents (10, 11 or 20); w9 was 0o600 for every file, which the
   listing showed as `-rw-------`, and 0o777 and 0o644 for the
   directories and mount objects; w4 was 1 for every file, 0 for
   every mount object, and 2, 3, 4, 5 or 21 for a directory that held
   1, 2, 3, 4 or 20 entries besides `.` and `..`. w2 was 2 for
   directories and 1 otherwise, and the listing showed 1 for every
   file. w13 and w14 were times within the minute the listing
   showed. w0, w5, w10, w11 and w12 were 1, w7 and w8 were 9, and
   w15 to w20 were 0, in all 252 copies; w6 was 0 for directories
   and 1 otherwise. The listing showed one owner and one group for
   every file, every object was in a volume's root directory, and
   the lab changed no file after making it, so nothing separates
   the roles of those words.
8. **L8. Promise and volume record.** The 3 words: 1; a number from
   7,204 to 7,317 for objects of the three read-only volumes and
   from 14,478 to 14,515 for the read/write volume; 2. The number
   was lower by one for each second later over short spans (B5 002
   C3 to C40: 7,216, 7,213, 7,210, 7,207, 7,204 at reads three
   seconds apart; B5 003: 7,267 down to 7,239 over 27 s, across two
   restarts of the client). Over longer gaps it stood higher again,
   within one lifetime of the client: 7,263 in B4 001 and 7,313 in
   B4 002; 7,239 in B5 003 and 7,317 in B5 004; 14,478 in B5 004 and
   14,515 in B5 006. So it is no count-down from the client's
   start. The 6 words: a time in seconds, one value for each volume in
   each campaign, within the seconds in which the lab made and
   released its volumes; then five zero words.
9. **L9. `fs.inline_bulk_status`.** B4 001 C80, *k* = 3; B5 001 C80,
   *k* = 20. Request: w0 65536, w1 *k*, then *k* file ids, all of one
   volume. Reply: as L6, and its length was 4 + 84*k* + 4 + 12*k* +
   24 both times. Item *i*'s w3 was the logged size of the file whose
   entry held file id *i*'s words, for all 23 items, and 21 items
   were equal, word for word, to the status record a later single
   call returned for the same file. No item failed.
10. **L10. `fs.fetch_data64`.** 191 calls. Request: w0 65537; w1 to w3
    the file id; w4 zero; w5 the offset; w6 zero; w7 the most octets
    wanted, 262,144 for a file and 999,999,999 for a directory or a
    mount object. Reply: w0 zero; w1 a count *n*; *n* octets; then
    the 30 words of L6. The reply was 8 + *n* + 120 octets, and *n*
    was the lesser of w7 and the object's length less w5, in all 191.
    w5 took the sixteen multiples of 262,144 from 0 to 3,932,160
    (B4 002 C88 to C1014; B5 004). The counted octets of each file,
    joined by w5, had the SHA-256 the lab logged: 25 files, 11 of
    them read in 4 or 16 pieces. *n* was a multiple of four in 188
    replies; 10 in two (B4 001 C66; B5 001 C66) and 11 in one (B5
    004 C20444), and in those three the 30 words followed the
    counted octets with no fill.

11. **L11. Mount objects.** The five objects of kind 3 (L7) were the
    ones the lab made with the stock mount command, and the client
    fetched their contents with L10's call. The contents were `#`,
    a volume name and `.` (10 octets; B4 001 C66, B5 001 C66); `#`, a
    cell name, `:`, a volume name and `.` (20 octets; B4 001 C32,
    B5 001 C32); and `%`, a volume name and `.` (11 octets; B5 004
    C20444), the last for the mount the lab made as a read/write
    mount. After each `#` object, which lay in a read-only volume,
    the client's next calls carried the named volume's read-only id;
    after the `%` object, its read/write id. What a mount object is,
    and how one is told from a symbolic link, is the namespace
    specification's to state (#80).

Not exercised by B4 and B5: a volume id of 2³¹ or more, or an
identifier word of 256 or more; the numbers 526, 155, 130 and 149; any
abort; a failed item of a bulk call; an object that is not in a
volume's root directory; an ordinary symbolic link; a file changed
after it was made, or with a second link, another owner or group; a
caller other than the anonymous one, or rights other than read and
list for anyone; an object, offset or length of 2³² octets or more; a
count one more than a multiple of four; a volume name of 10 or 11
octets, or with an octet of 128 or more; a backup version; a
read-only site not yet released; a site on a second partition; a
server with more than one address; a second server release.

Stage C uses synthetic cell names, users, keys and data in the
observation lab (#51). Read raw bytes first. Use a protocol analyser
only as a later cross-check. Record each observation's venue, server
release, date, scenario and EXECUTED label.

### 12.2 Every procedure and field, with its source

The acceptance table #65 asks for. "Register" is the row in
[README](README.md)'s register of editions; "Corroboration" is the
independent source or capture that would confirm the fact, and its state.

| Item | Fact | Source and register | Corroboration | Label |
|---|---|---|---|---|
| Framing | procedure number, then XDR arguments | X1 "RPC Layer", E5; B2 to B5, 12.1 | stage C capture of every other call (Q1) | OBSERVED for five procedures on one release |
| Framing | XDR results | X1 "RPC Layer", E5; B4 and B5, 12.1, L3, L4, L6, L9 and L10 | a second release | OBSERVED for the replies of five procedures: words, most significant octet first; the counted octets of a data reply are not an XDR opaque (5.1.1, point 4) |
| Framing | server errors positive, Rx errors negative | V1 errors.html, E7; `[DES-055]` | stage C error scenarios (Q10) | UNVERIFIED |
| Services | file service 1 at 7000, VL service 52 at 7003 | V1 rxservice.txt, E7; `[DES-011]`; B2 to B5, 12.1; [rx.md](rx.md), 12.1, SA18 | a second release | OBSERVED on one release |
| Numbers | 527, 533 (VL); 132, 65537 (file service) | V1 rx/VL.txt, rx/RXAFS.txt, E7; B2 to B5, 12.1 | a second release | OBSERVED on one release |
| Number | 65536 (file service) | V1 rx/RXAFS.txt, E7; B4 and B5, 12.1, L9 | a second release | OBSERVED on one release, two calls |
| Numbers | 526 (VL); 130, 149, 155 (file service) | V1 rx/VL.txt, rx/RXAFS.txt, E7 | stage C capture of each call; Q2 | UNVERIFIED |
| Number | −455, "unknown procedure" | V1 errors.html, E7 | a stage C call of an unassigned number (Q10) | UNVERIFIED |
| Abort codes | every other code in 5.9 (Rx −1, −3, −5, −100; rxgen −450 to −457; volume 101 to 120; VL 363 520 to 363 552; system 1, 2, 13) | V1 errors.html and et/VL.html, E7; `[DES-055]` | stage C error scenarios (Q10) | UNVERIFIED |
| 64-bit fetch | the 64-bit fetch exists beside the 32-bit one, with 64-bit offsets | V1 rx/RXAFS.txt, E7; V2 §4, E9; B4 and B5, 12.1, L10 | stage C capture of both calls, past 2³² (Q3) | OBSERVED: the request's and the reply's layout for offsets up to 3,932,160 and counts up to 262,144. The upper halves, the signedness and the 32-bit fetch UNVERIFIED |
| File id | three unsigned 32-bit values | D1, N38.2 (decision); B2 to B5, 12.1 | Q1, Q6 | OBSERVED: three 32-bit words, the volume id first. Which of the other two is the vnode, and signedness: UNVERIFIED |
| Status record | every field of 5.1.3, point 2 | B4 and B5, 12.1, L6 and L7 | Q1, Q4, Q6, Q7 | OBSERVED: 21 words; the kind in w1 for a file and a directory, the length in w3, the mode in w9 for one value of each kind. Every other role MISSING |
| Data version | 64-bit | D1, N38.1 (decision). `[DES-057]` is cited through the claim record only: its source draft is not cited for any fact here, so it has no register row | Q4 | UNVERIFIED (wire) |
| Callback promise, volume sync | fixed-size records | B4 and B5, 12.1, L6 and L8 | Q1 | OBSERVED: 3 words and 6 words, after the status record. Meanings MISSING |
| VL entry | the roles of 5.1.3, point 5; a 0 id means no version | V7 vos_examine(1), E10; `[ADR-008]`; B4 and B5, 12.1, L3 | Q1, Q8 | OBSERVED: 262 words; the name, the count of sites, the site rows by identity, the flag words and the read/write and read-only ids at the offsets of 5.1.3, point 5. A nonzero id for a version that did not exist: OBSERVED, against the lead. The other words MISSING |
| Site flags | a bit with no name on each of eight sites; the word 0x14 on the read/write site and 0x12 on a read-only site | B1, B4 and B5, 12.1, L3 | Q1, Q8 | OBSERVED as two whole values, for released volumes. That they are single bits, and release states, UNVERIFIED |
| Volume name | at most 22 characters for a read/write volume | V7 vos_create(1), E10 | not load-bearing: the cap is IronAFS's own | UNVERIFIED |
| UUID | eleven XDR integers. The client zero-extended the eight octets and the servers sign-extended them | V4 §§4.1, 4.2, E8 (layout). B1, 12.1 (directions); B3, B4 and B5, 12.1, L4 (zero-extended requests with octets of 128 and more, answered) | Q8 | OBSERVED: eleven words, the stock client's form in `vl.get_addrs`, and a VL server's acceptance of it. A sign-extended request UNVERIFIED |
| Address | four-octet IPv4 | `[DES-058]`, through the claim record only (a mailing-list post, rule 13; not re-read for this version, so no register row); B3, B4 and B5, 12.1, L4 | Q1 | OBSERVED for two servers' addresses: one word, most significant octet first |
| Bulk calls | both exist; inline preferred; per-item checks | V1, E7; `[DES-076]`; V5, E12; B4 and B5, 12.1, L9 | Q5 | OBSERVED: the inline call's request and reply for 3 and 20 files, none failing. The plain call and a failed item UNVERIFIED; neither call is sent (Q1, rows 4 and 6) |
| Rights letters | the meanings of `r l i d w k a`, and `A` to `H` | V6 fs_setacl(1), E10; `[DES-052]` | Q7 | UNVERIFIED (meaning); MISSING (bits) |
| Mode rule | owner bits only; read needs `r`, `l` and the owner read bit | V8 HDRWQ580, E11; `[ADR-017]` | Q7 | UNVERIFIED |
| Dropbox reads | an owner may read a file without `r` | V6 "DROPBOXES", E10 | Q7 | UNVERIFIED |
| Volume status | quota, usage, partition sizes, name, messages | V7 (the reference pages' displays), E10 | Q9 | MISSING (layout) |

**Re-check of the cited claims (2026-11-21).** `[DES-011]`, `[DES-055]`
and `[DES-076]` were re-read at their sources (the registry's service
list and error page, and the 1.8.1 release notes): each still says what
the claim record states. `[DES-057]`: the extended callback draft
(draft-benjamin-extendedcallbackinfo-02) still shows a 64-bit data
version in its own records; it does not define the file service's status
record, so it does not settle Q4. `[DES-052]`, `[ADR-008]`, `[ADR-017]`:
the `fs_setacl(1)` page and the two Administration Guide pages still say
what the claim record states. `[DES-058]` (a mailing-list post) was not
re-read; it is a lead either way (rule 13). No contradiction with ADR
0004 N28, N31, C22 or O40 was found.

## 13. Open questions

Each is settled by the observation lab's stage C (#51) unless it says
otherwise. Q1 says which code written from this specification may
merge, and which waits for what.

- **Q1. The gate, claim by claim.** Section 12.1 holds B1, the
  prototype's runs, B2 and B3, and the stock client's two recorded
  campaigns, B4 and B5. The table below says what code written
  from this specification may hold for each group of claims. A row is
  in one of three states:
  - **open:** every wire fact its code reads or writes is OBSERVED in
    12.1 and stated in section 5, or the row is IronAFS's own choice
    or an ADR's decision and needs no fact about a peer. Its code may
    be written, and may merge only once the conditions below are met
    (including README, "Status").
  - **narrowed:** part of it is OBSERVED and stated. That part is
    open. The rest is kept out by the refusal in the row, which is a
    rule of this specification for as long as the row is narrowed
    `[OWN]`: each refusal fails closed, and none reads a field or
    sends a value that rests on a MISSING or UNVERIFIED claim.
  - **waits:** no observation covers it, or this specification does
    not state it. None of it is coded, and the refusal in the row
    holds meanwhile `[OWN]`.

  A row changes state only by a revision of this specification, at
  class S, that records the new observation in 12.1, states the
  layout in 5.1 and relabels the claims it settles. Evidence may
  narrow a refusal. Nothing else may.

  These conditions hold for every row:

  1. An OBSERVED claim holds for its recorded cases: one lab, one
     server release, the null class (README, "Sources and provenance",
     rule 4). Code written from it claims no more, and every trigger
     of section 11 stands.
  2. Code merges together with a reduced, synthetic fixture for each
     wire fact it reads or writes, under
     `crates/ironafs-proto/tests/fixtures/`, inspected by a person
     before it is added, with its fixture provenance (README, rules 4
     and 14; ADR 0001, "Test tools and test data"). Nothing merges
     from a fact that has no such fixture.
  3. A fact that rests on B2 to B5 also needs what 12.1 marks MISSING
     for them (README, rule 4). For B2 and B3: the capture tool's
     version line; their release line and kernel string are now
     recorded there. For B4 and
     B5: the version lines of the server release and of the capture
     tool read from the run itself; 12.1 has them from the lab's
     build record and the signed records only. A fact that rests on
     B1, B4 or B5, or on what L3 and L4 take from B2 and B3, also
     needs the difference between the written rule
     on raw captures and the permission they were read under resolved
     by the owner.
  4. That a program decoded a reply is no statement of its layout. A
     codec merges for a field only once 5.1.3 or 5.1.4 states the
     field's position, width and order with an OBSERVED label (ADR
     0004, C6, point 1: no specification, no code).
  5. This gate stands beside README, "Status", and lifts no part of
     it.
  6. ADR 0004, C6, point 3 (Firm) stands beside this gate: the table
     of wire time fields ([wire-time.md](wire-time.md)) is written and
     reviewed before any code of `ironafs-proto` merges, whatever the
     state of a row here.

  | Row | Claims | Evidence | State | Refusal while narrowed or waiting | Settled by |
  |---|---|---|---|---|---|
  | 1 | IronAFS's own rules, which read no layout: the caps and limits (5.2) and the absence of versions (5.3); the canonical encoding and the encoder's refusals (5.5, point 1 but for its UUID clause, and point 2); the checks of 5.4, points 1 to 9 and 12, as rules over decoded values; the order of a read and the location cache (5.6, points 1 and 3); the evaluator and the rights report with an empty table of known bits (5.7, but for points 1, 2 and 5 and the letters point 4 needs, which row 9 holds); section 6, A2 to A7; the error set (section 7, but for its `Aborted` row) | decisions and `[OWN]` points | open | none | — |
  | 2 | Framing of a request: a procedure number, then XDR arguments; the two services and their ports (5.1.1, points 1 and 5) | B2 to B5; [rx.md](rx.md), 12.1, SA18 for the two service ids from a stock client | open | none. The framing of a reply (5.1.1, point 2) is row 6's, and how a failure arrives (5.1.1, point 3) waits with row 10 | — |
  | 3 | The numbers 132, 65537, 65536, 527 and 533 (their rows of 5.1.2) | B2 to B5; 65536 by B4 and B5 alone | open | none | — |
  | 4 | The numbers 526, 155, 130 and 149, and everything of those four procedures (their rows of 5.1.2; 5.1.4, points 2 and 7, point 5 for `fs.bulk_status` and point 6 for `fs.fetch_data`; 5.4, point 10 for `fs.bulk_status` and point 14; section 6, A10) | none: the registry alone, a lead (Q2) | waits | None of the four is sent. A lookup by id fails with `not supported`. A listing asks for each file's status with `fs.fetch_status`, F3's base case (row 6 keeps the inline call unsent as well). Where a server refuses the 64-bit fetch there is no fallback and the read fails. A statistics answer fails with the generic failure (Q11). | A stock client's capture of each: a lookup by volume id, the quota command, and the plain bulk call and a 32-bit fetch if a supported release still sends one (Q3, Q5, Q9) |
  | 5 | The layouts this specification stated first, with the prototype's observation: a server address as one word, most significant octet first; a volume name as a length, its bytes and zero fill; a `fs.fetch_data64` reply as a zero word, a count, that many data bytes with no fill, and 120 further bytes; a file id as three 32-bit words with the volume id first (5.1.1, point 4; 5.1.3, points 1 and 7; the arguments of 5.1.4, points 1 and 4) | B2 to B5 | narrowed | A volume name whose length leaves 2 or 3 over a multiple of four is refused before sending (`NameInvalid`): names of 8 and 9 bytes were sent, so the fill for those lengths is not shown. A fetch reply whose first word is not zero, or whose count is one more than a multiple of four, is `ReplyInvalid`: the count's upper half is MISSING, and the absence of fill is shown for counts that leave 0, 2 and 3 (Q3). A file id's last two words are sent only as the two identifier words of a directory entry, in the entry's order, as the directory decoder hands them on ([directory-format.md](directory-format.md), section 13, Q1, row 3): that order was served for 24 files and one mount object whose two words differ (12.1, L5). Which of the two is the vnode and which the uniquifier still rests on a lead alone, so no code depends on which is which, and a file id from any other origin is not sent. The directory decoder hands each of the two as four octets; here each is read as one number, most significant octet first, and sent as that word. An identifier word of 256 or more, one whose first three octets are not all zero, is not sent (`RangeNotSupported`): every recorded word was below 256, so the byte order of a larger one is UNVERIFIED ([directory-format.md](directory-format.md), section 13, Q2), and its signedness too (Q6). A volume id of 2³¹ or more is not sent either (`RangeNotSupported`): its signedness is UNVERIFIED (Q6). | For the file id: a file whose vnode and uniquifier are known from a record of the lab's own, not from the directory page; entries with identifier words of 256 and more (directory-format.md, Q2); and ids of 2³¹ and above (Q6). For the rest: a fetch of a file one byte longer than a multiple of four, a lookup of volumes with names of 10 and 11 bytes, and a fetch past 2³² (Q3) |
  | 6 | The layouts 5.1.3 and 5.1.4 now state from the stock client's recordings: the framing of a reply; the status record, the callback promise and the volume sync record as 21, 3 and 6 words, and their order after the data; in the status record, the kind (a file or a directory), the length and the mode; the VL entry's words; the arguments and results of `vl.get_addrs` for a server with one address; the offset and length words of a fetch request; the reserved words of those two requests (5.1.1, point 2; 5.1.3, points 2 to 4, and point 5 but for the meaning of its flags; the results of 5.1.4, points 1 and 4; 5.1.4, point 3, and point 6 for `fs.fetch_data64`; 5.5, point 3; section 6, A1, A8 and A12), with the rules of 5.4, point 11 that guard an entry's structure: its first three items, on the name, the count of site rows and a volume id of 0. The recorded layout of `fs.inline_bulk_status` (5.1.4, point 5; 5.4, point 10) is stated and stays closed | B4, B5; B2 and B3 for one file, one directory and one volume | narrowed | A decoder reads a role only from a word that 5.1.3 ties to it with an OBSERVED label, and carries every other word as a wire word that nothing interprets (5.1.3, point 2, last row; point 5, last row). While this row is narrowed: (a) `fs.inline_bulk_status` is neither coded nor sent, since how an item reports a failure is MISSING and a reply that hid one would pass 5.4, point 10 (Q5); (b) a fetch is sent only at offset 0 and for at most `fs.fetch.chunk_max` bytes, so its two upper words and its offset word are zero and its length word is below 2³¹; a fetch at another offset is `RangeNotSupported` before sending, 5.5, point 2's own refusals stand, and an object longer than that cannot be read: with no word for a file's data version, 5.4, point 9 lets nothing be assembled from two fetches or cached, and two reads at different offsets could not be shown to be of one version; (c) a status record whose words 15 to 20 are not all zero is `ReplyInvalid`, since no such record was seen and an upper half of the length is MISSING; (d) a status record of kind 3 is `UnknownFileType`, since only mount objects were seen with it; (e) in a VL entry, each of these is `ReplyInvalid`: a name word above 127; no zero word among w0 to w64, so that the name is at most 64 bytes; a nonzero name word after a zero one; a count of site rows above 13; a nonzero word in a site row at or past the count; a volume id of 2³¹ or more in w248, w249 or w250, whose signedness is UNVERIFIED (Q6); (f) a `vl.get_addrs` reply that is not 60 bytes, or whose three words after the identity are not each 1, is `ReplyInvalid`, and the call is open as a codec only (the summary below); (g) a role with no word (the access masks, the owner and group, the times, the parent) is not read, so A8's conversion of a protection id is not coded: with no mask, 5.7, point 2 leaves every mask operation undecided (row 9); (h) the length is read from one word, and A1's second half is not coded. | Stage C for what the recordings do not hold, as 12.1 lists under "Not exercised by B4 and B5": first a file rewritten once, for the data version's word, and a bulk call with an item that fails (Q5); then a file linked, re-owned and in a directory below a root; an object past 2³² bytes; a server with two addresses; a volume whose ids are 2³¹ and above (Q6). For kind 3: one recorded ordinary symbolic link, or the namespace specification's rule for mount objects (#80), which L11 bears on |
  | 7 | The meaning of each site flag, and so which site holds which version in which release state (the flags of 5.1.3, point 5; 5.4, point 11 but for its first three items, which are row 6's, and its item on a site's address, which is row 8's) | B1 and B3 for presence. B4 and B5: one whole value on the read/write site and another on a read-only site, in fully released volumes only; no other value, and no release state, varied | waits | As 5.4, point 11 says: no site qualifies, and a lookup that reaches site selection fails with `offline`. | One site's version or release state changed at a time, with the VL entries compared (Q8) |
  | 8 | The UUID: its eleven words and the form of its octets in a request and in a reply (5.1.3, point 6; 5.4, point 13, and the item of 5.4, point 11 on a site's address, which point 13 applies to the reply's address; the UUID clause of 5.5, point 1; section 6, A11) | B1 for the two directions. B4 and B5: eight `vl.get_addrs` requests and replies, four UUIDs, each with octets of 128 and more, zero-extended in the request and sign-extended in the reply and in every site row (12.1, L3 and L4); B3 for three more answered requests. The meaning of the first three words is V4's alone, a lead | narrowed | As 5.1.3, point 6 says: a request is zero-extended, and a reply is accepted only sign-extended. No code reads the three leading words but to compare and to carry them. What is open is the UUID's codec and comparison, and 5.4, point 11's address rule as a rule over the reply's address: an address it excludes leaves an empty usable list, as 5.4, point 13 says, and is not `ReplyInvalid`. Which site that makes unusable, and every caller, are row 7's (the summary below). | Q8's paired requests, for the sign-extended form in a request, which nothing sends |
  | 9 | The bit and the meaning of each rights letter, and the mode rule (5.7, points 1, 2 and 5, and the letters point 4 needs) | none: V6 and V8, leads | waits | As 5.7, point 2 says: the table of known bits is empty, every mask operation is undecided, and the server decides on a fresh call. | One ACL right at a time, then each mode bit, as one user, on a file, a directory and a link (Q7) |
  | 10 | Abort codes, how a failure arrives, the variant memo and the choice of a fallback on an abort (5.1.1, point 3; 5.9; 5.6, point 2; 5.8, F1 to F3 and V1; section 6, A9; section 7's `Aborted` row) | none: the registry alone | waits | Rx reports no `Aborted` while rx.md's row 3 waits: a refused call ends as `Timeout`. Once Rx does report one, and for as long as this row waits, every `Aborted` outcome is classified as 5.9's row R23, whatever its code: the generic failure, counted, with no memo, no fallback and no retry. | The refused reads of rx.md's row 3 give the codes for a missing volume, a missing file and a refused permission. #236's crafted request gives the answer to an unknown procedure (Q10) |

  So today the open code is the rules of row 1, the request framing
  and numbers of rows 2 and 3, and, under the refusals of rows 5, 6
  and 8, the requests and reply decoders of four of the five
  procedures of row 3, all but the inline bulk call: enough, each by
  itself, to ask for a volume's entry by name and decode it, to ask for
  a server's one address, and to read the status of a file or a
  directory named by a directory entry and, in one fetch, the bytes of
  one no longer than `fs.fetch.chunk_max`.
  Site selection still fails with `offline` (row 7), every mask
  operation is still undecided (row 9), no object is read in more
  than one fetch, and no symbolic link or mount object can be read
  (row 6), so no path can be walked across a volume boundary on these
  rows alone.

  What rows 5, 6 and 8 open is the codecs and rules of those four
  procedures, with their tests, and nothing that joins them. While
  row 7 waits, a lookup by name ends with `offline` at site selection
  (5.4, point 11), and it replaces no entry in the location cache
  (5.6, point 3). So no `vl.get_addrs` call and no file-service call is
  composed from a lookup, and the checks that row 7 holds before such
  a call, the flag rules and `vl.get_addrs.per_lookup_max` among them,
  are not passed by. Each open part still needs its inspected fixture
  and what condition 3 names before its code merges, and none of it
  merges before conditions 5 and 6 are met.

  **What stage C still owes.** Derive each remaining layout from raw
  bytes of the capture matrix's baseline (#51), varying one input at
  a time against known values: a file changed after it was made, and
  one with a second link, another owner and another group; a
  directory below a volume's root; an ordinary symbolic link; one ACL
  right at a time; a volume with a backup version; a read-only site
  not yet released; a site on a second partition; a server with two
  addresses; an object and an offset past 2³².
  Site selection needs evidence for the requested version and any
  required release state. A bit with no name supplies neither (Q8).
  Every field more than one reading fits stays open. #65 stays open
  until that revision is accepted (its "Order" paragraph).
  Recommendation: run it as one campaign with Q3 to Q10.
- **Q2. Allowlisting the registry.** The registry (E7) is a published
  list of assigned numbers, kept apart from any implementation's
  repository, and the issue's failure case names "a published source"
  as acceptable for procedure numbers. But some of its rows name an
  implementation's change history as their source, and the register's
  rule 14 needs an allowlisted passage. This version allowlists nothing,
  as the directory format did for its draft. Recommendation: allowlist
  the "Code" column of `rx/VL.txt` and `rx/RXAFS.txt` for rows whose
  source column names a release or a registration request (every row
  used here), the service ids and ports in `rxservice.txt`, and the code
  values in `errors.html` and `et/VL.html`, for those numbers only; keep rows that cite implementation history as
  leads. It is the owner's decision on clean-room policy (ADR 0001);
  either way the captures confirm each number used.
- **Q3. The two fetches.** Do both exist on every server in the matrix?
  The width and signedness of their offset and length arguments, the
  width of the returned data length, whether the data is padded to a
  unit, and the order of the results around the data. Settled by
  fetches at offsets 0, 2³¹ − 1, 2³¹, 2³² − 1 and 2³², of files across
  those sizes (O40, point 1's boundaries).
- **Q4. The 64-bit data version on the wire.** Whether, and how, the
  status record carries more than 32 bits of it. A version above 2³²
  cannot be reached by stores in a lab. Recommendation: craft a volume
  dump with a high data version from the registry's published dump
  format (`dump/dump_format.txt`, to be registered when used), restore
  it in the lab, and fetch the status.
- **Q5. The bulk calls.** Are reply items positional? How does the inline
  variant report a failed item, and the plain variant a failed call?
  What is each server's bound on the list (`fs.bulk.fids_max`)? Is the
  inline call accepted after a listing on every server in the matrix
  (A8)?
- **Q6. Signedness of ids.** Volume ids and vnodes of 2³¹ and above (a
  volume created with a chosen id; a vnode number past 2³¹ may not be
  reachable, and if not, N38, point 2 keeps IronAFS's reading as
  stated); protection ids that are negative (a group as a file's owner
  or group, set by an administrator). Settles N38, point 2's
  confirmation before any format that stores them is frozen.
- **Q7. The access mask.** The bit of each rights letter, and of `A` to
  `H`, in `caller_access` and `anonymous_access`; whether a file's mask
  is the caller's rights on its directory's ACL; whether the server
  already applies the owner mode bits to it; what a dropbox owner's mask
  shows; and, for a symbolic link, which rights its target read needs
  and whether its mode bits matter (5.7, point 4's `read_link` row).
  Settled by one ACL right at a time, then each mode bit, as one user,
  on a file, a directory and a link. Until settled the known-bit table
  is empty (5.7, point 2).
- **Q8. Sites and server identity.** How does a site name its server?
  How large is the table, how are valid slots counted and does the
  entry carry a release clone id? Compare VL entries as one site's
  version or release state changes at a time. Include unreleased, old,
  new and fully released sites. Which bits track each change? Does
  fully released have its own bit or is it shown by the absence of
  other release bits? For every bit seen set on supported releases,
  what does it mean or what shows it is irrelevant? Is the raw
  `site.flags` word compared as incarnation evidence
  ([volume-incarnation.md](volume-incarnation.md), 5.1.2)?
  Until the version and release bits are named, no site qualifies and
  every lookup that reaches site selection fails with `offline`.
  This is the safe state (5.4, point 11).

  What arguments and results does `vl.get_addrs` carry? Use a known
  server UUID with octets of 128 or more. Vary only their extension
  in paired requests. Check which forms return that server's known
  addresses. Compare UUIDs in VL replies with the known value. Do
  clock-sequence words ever exceed the signed 8-bit range (5.1.3,
  point 6)? A zero-extended request and a sign-extended reply are open
  under Q1, row 8; the sign-extended request, the width of the
  clock-sequence words and the wire rules for sites wait on these
  fixtures.
- **Q9. Volume status.** Which fields `fs.get_volume_status` returns,
  their units (blocks of what size) and signedness, whether the reply
  names the volume id, and whether its strings are XDR strings.
- **Q10. Error scenarios.** Which codes each procedure returns for: a
  missing vnode, a missing volume, an off-line volume, a moved volume, a
  busy volume, a refused permission, an unknown procedure number, and an
  unknown VL entry. Confirms or corrects 5.9's rows and their UNVERIFIED
  labels.
- **Q11. The generic failure.** C46's list "includes" its values, and
  names none for "the server failed in a way the contract cannot
  classify". Several rows here need one. Recommendation: the contract
  specification (C7) adds an I/O failure value, reported as `EIO`, an
  `NSError` with POSIX `EIO`, or `STATUS_UNEXPECTED_IO_ERROR`, with the
  procedure and code in the side channel. It is a contract decision, not
  this specification's.
- **Q12. The 1991 references.** The AFS-3 programmer's references for
  the file server and cache manager interface and for the volume server
  and volume location server interface may state the 1991-era layouts.
  No copy whose provenance is independent of every implementation's
  repository has been found, so none is registered or read (README rule
  10). A qualifying edition, if found, is registered and corroborated
  before use; until then observation decides. This does not block Q1.

## 14. Review

The review record is
[2026-11-21-m2a-65-vl-fs-read](../reviews/2026-11-21-m2a-65-vl-fs-read.md).
The gate by claim has
[its own record](../reviews/2026-12-24-55-gates-by-claim.md).
