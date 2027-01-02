<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Volume location and file-service reads, and operation grants

Status: draft (2026-12-25). Raised in issue #65.

Kind: protocol, with one behaviour part (5.7, the operation grants).
Class: S. A hostile or broken volume location server or fileserver
controls every byte decoded here, and the grant rule decides what cached
data a user may read ([README](README.md), "Review class per kind": a
protocol specification, and a behaviour specification touching
authorisation).

Sections keep their numbers once the specification is reviewed. Labels
follow [README](README.md), "Labelling claims". Source ids (V1, D1 and so
on) are in section 12.

**The observations in 12.1 come from one lab and one server release.**
No admissible document gives the argument and result layouts of the
AFS-3 volume location and file-service procedures (section 12, "What was
not used"). Section 5 ties layouts to the observations in 12.1.
Section 13, Q1 says what may be coded, what is refused meanwhile, and
what each waiting claim needs.
This draft sets out which procedures M2a uses, their roles, the caps,
the hostile-input rule for every field, the fallback catalogue, the
error mapping and the grant rule.

## 1. What this implements

[ADR 0020](../adr/0020-personal-read-only-mount.md) adds personal-build limits on model endpoints,
volumes and keeping kind-call failure records.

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

ADR 0016, point 2, says how point 4 reads for access and change times.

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
     specification (#80). The kind-3 dispatch for the lab subset is in
     [the first mount](first-read-only-mount.md#58-operations);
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
   returns the count its own status and the requested range imply, and
   a whole-object read covers exactly the checked planning length and
   the length in the fetch status.
6. Rights come only from the caller's own status reply, item by item. A
   known bit grants the operations its letter allows; an unknown bit
   grants nothing. Mode bits only narrow a file's read and execute
   grants. For Q1, row 8, the evaluator grants directory lookup, listing
   and search on agreed masks with `l`, denies them on agreed masks
   without `l` and leaves them undecided on unequal masks (5.7, point 4).
   A fresh fetch can decide an undecided read (5.7, point 7; C22, point 2).
7. Three optional procedures have catalogue fallbacks: the 64-bit fetch
   falls back to the 32-bit fetch inside its range, the inline bulk
   status to the bulk status, and either bulk status to one status call
   per file. Each keeps the same guarantees, so each may be chosen on a
   hint: the server's "unknown procedure" abort, or a bulk reply that
   fails its checks. The first mount asks only for optional kinds (5.4,
   point 10).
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
  that describes the volume (#78): 24 octets in every recorded reply
  (5.1.3, point 4).
- **VL entry:** the volume location service's record for one volume: its
  name, the ids of its versions, and its sites.
- **Site:** one server and partition that holds a version of a volume
  `[V7: UNVERIFIED]`.
- **Variant memo:** a bounded record, per context, server and catalogue
  entry, that a server refused an entry's preferred procedure (5.6,
  point 2). No memo means "use the preferred procedure". The same
  table holds a distinct silence or skip record for listing kinds.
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
3. **A failure** can reach the caller as an Rx abort with a 32-bit code
   ([rx.md](rx.md), section 7, `Aborted`). Codes from the server are
   normally positive and codes from the Rx layer are negative `[V1
   errors.html, "AFS com_err tables": UNVERIFIED]`. Procedure 65536 also
   reported per-item failures inside its results in one run (12.1, B11).
   `[B11 §12.1: OBSERVED]` For other procedures it is MISSING (section 13,
   Q5).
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
   ([xdr.md](xdr.md), 5.1). The replies for counts 41, 42 and 43
   also had this exact length `[B6: OBSERVED (12.1, L14)]`.
   The role of the zero word and
   the layout of `fs.fetch_data` remain MISSING (section 13, Q3).
5. **Services.** The file service is Rx service 1 at UDP port 7000; the
   VL service is Rx service 52 at UDP port 7003 `[V1 rxservice.txt:
   UNVERIFIED]` `[DES-011]`. Calls to both were served at those ports
   under those service ids `[B4, B5: OBSERVED (12.1, L1)]`
   ([rx.md](rx.md), 12.1, SA18). The service id cannot change on a connection
   after its first call `[X1 "Rx Connections": UNVERIFIED]`; IronAFS opens
   one connection per service ([rx.md](rx.md), 5.6).

#### 5.1.2 The procedures M2a uses

Numbers are from the registry's procedure-number tables. The registry is
registered (row E7) but no passage of it is allowlisted yet (section 13,
Q2), so a number is UNVERIFIED until an observation shows it. The lab
received the expected replies under 132, 65537, 527 and 533
`[B2, B3: OBSERVED (12.1)]`. Volume ids, server addresses, object
attributes and file digests tie the stock client's replies to its
requests under those four numbers and 65536
`[B4, B5: OBSERVED (12.1, L1, L3, L4, L6, L7, L9, L10)]`.
None is taken from an interface definition or a generated definition
(ADR 0004, N31, point 2). The "Registry source" column is the registry's
own note of where each number came from.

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
   `[B4, B5: OBSERVED (12.1, L5)]`. The entry's words, read most
   significant octet first, match the logged vnode and uniquifier in
   that order `[B6: OBSERVED (12.1, L13)]`
   ([directory-format.md](directory-format.md), 12.1, P9).
   The signedness is IronAFS's reading and stays UNVERIFIED until a
   capture with values of 2³¹ and above (Q6); section 13, Q1, row 6
   says which values are sent meanwhile.
2. **Status record.** In B4 and B5 it was 21 words, 84 octets
   `[B4, B5: OBSERVED (12.1, L6)]`. The table combines L7 with
   the status values in L14 to L17.

   | Word | Seen | States |
   |---|---|---|
   | w1 | 1 for files, 2 for directories, 3 for mount objects and ordinary links | object kind (L7, L15) |
   | w3 | lengths from 10 to 4,194,304 in L7 | length below 2³¹; signedness UNVERIFIED |
   | w9 | 0o600 for regular files in L7; 0o600, 0o640, 0o444, 0o755 and 0o4755 in L16 | raw mode; 5.4, point 6 specifies the displayed permissions |
   | w4 | versions 1, 2 and 3 for equal-length files; 1 and 2 for the two versions of the same file | low data-version word (L7, L14); upper half MISSING (Q4) |
   | w2 | 2 for directories and 1 for files in L7; 2 for a file with a second link in L16 | link count |
   | w6 | owner 1001 in L16 | owner |
   | w13 | client modification time 981173106 in L16 | client modification time ([WT1](wire-time.md#511-identity-and-layout)) |
   | w14 | a time within the listing's minute in L7 | compare with an independently varied server modification time (Q7) |
   | w7, w8 | 9 in L7; L17 varies the two masks together | access masks; their order waits (Q7) |
   | w15 | group 1002 in L16 | group |
   | w16 to w20 | 0 in L7 and all 144 records of the later reduction (12.1, L16) | roles MISSING |
   | w0, w5, w10 to w12 | 1 in the root records of L7. Values below the root await Q5 | roles MISSING |

   The comparisons cover procedures 132, 65536 and 65537. The
   deliberately varied owner, group, link count, client modification
   time and modes occur in 65536 `[B6: OBSERVED (12.1, L16)]`.
   L16 cites the supplemental reduction for the `0o4755` word.

   The fields IronAFS uses, by role, follow. That the record
   carries a role is UNVERIFIED unless the table above ties it to a
   word (Q1):

   | Field (IronAFS name) | Internal type | Use here | Label |
   |---|---|---|---|
   | `file_type` | closed enumeration: file, directory, link or mount object | the object's wire kind; selects which grants apply (5.7) | w1: 1 file, 2 directory, 3 link or mount object (L7, L15) |
   | `link_count` | `u32` | attribute only | w2 (L7, L16) |
   | `length` | `u64` | the object's size; bounds the data a fetch reply may hold (5.4, point 9; section 6, A3). The planning length bounds the data cap for whole objects and clips the count requested for an exact range. The read proof has a fixed data cap of 1 (5.1.4, point 6) | w3 for lengths below 2³¹ `[B4, B5: OBSERVED (12.1, L7)]`; its signedness UNVERIFIED and an upper half MISSING (Q1, Q3) |
   | `data_version` | `u64` | the version of the bytes; compared for equality only | `[ADR 0004 N38.1: Firm]`; w4 for the observed low versions (L7, L14); the upper word waits (Q4) |
   | `author` | protection id, `i32` | attribute only | position MISSING (Q7) |
   | `owner` | protection id, `i32`, when resolved | display only; unresolved ids use the reserved unmapped display (5.4, point 4) | w6 (L16); `[ADR 0004 N38.3: Firm]` for the type; wire signedness waits (Q6) |
   | `group` | protection id, `i32`, when resolved | display only; same rule as `owner` | w15 (L16); same type and wire limit as `owner` |
   | `caller_access` | `u32`, raw | the caller's rights (5.7) | `[ADR 0004 C22.1: Firm]` that the reply carries the caller's mask; observed together (L17); word order waits (Q7) |
   | `anonymous_access` | `u32`, raw | recorded; grants nothing (5.7, point 6) | observed together (L17); word order waits (Q7) |
   | `mode` | `u32`, raw | displayed permissions follow 5.4, point 6; grant restrictions wait on Q7 | w9 (L7, L16) |
   | `parent_vnode`, `parent_unique` | `u32` each | recorded; grants nothing and identifies nothing (5.4, point 7) | carried: UNVERIFIED; layout MISSING (Q1) |
   | `client_mtime` | wire word passed to WT1 at receipt | the displayed modification time in the first listing | w13 (L16); [WT1](wire-time.md#511-identity-and-layout) specifies the range for review (#82) |
   | `server_mtime` | raw pending WT2 | server modification time; unused for the first listing | position waits (Q7) |
   | any other word of the record | wire words | decoded, type-checked, not interpreted | MISSING (Q1) |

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
   reads them. For kinds alone, see 5.4, point 10.
4. **Volume sync record.** In every recorded reply a record of six
   words, 24 octets, after the callback promise
   `[B4, B5: OBSERVED (12.1, L6, L8)]`. Its first word was a time in
   seconds, the same for every object of one volume; the other five
   were 0. Decoded as fixed
   words and handed unmodified to the volume incarnation logic (#78,
   C25). Nothing here reads it. For kinds alone, see 5.4, point 10.
5. **VL entry.** The fields IronAFS uses, by role
   `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]` `[ADR-008]`:

   | Field (IronAFS name) | Internal type | Use here |
   |---|---|---|
   | `name` | bytes | the volume's base name; checked against the request (5.4, point 12) |
   | `volume_ids` | one volume id per version: read/write, read-only, backup, and a release clone id | the ids of the versions; 0 means that version does not exist `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`. The page lists the release clone id among the lines it takes from the VL entry, not from the volume header; that the wire entry carries it is still UNVERIFIED (Q8), and M2a never calls it |
   | `sites` | a bounded list of sites | where each version lives |
   | `site.server` | an IPv4 address, or a server identity resolved through `vl.get_addrs` | the server to call (5.1.4, point 3) |
   | `site.partition` | `u32` | attribute (status and diagnostics); kept and compared as incarnation evidence by [volume-incarnation.md](volume-incarnation.md), 5.1.1 |
   | `site.flags` | `u32`, raw | which versions the site holds, and whether a read-only site is not released, of an old release or of a new release `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`. Selection uses the whole flag combinations in 5.4, point 11. Individual bit meanings wait for Q8 |
   | `entry_flags` | `u32`, raw | which versions exist; recorded |
   | any other word | wire words | decoded, type-checked, not interpreted |

   Which of these roles the wire entry carries is UNVERIFIED but
   where the layout below ties one to a word. Every recorded entry was
   262 words, 1,048 octets `[B4, B5: OBSERVED (12.1, L3)]`:

   | Words | Offset | Seen | States |
   |---|---|---|---|
   | w0 to w64 | 0 | the volume's name, one octet in the low octet of each word, then zero words | `name` (L3, L12). Its full extent and how high octets are carried remain UNVERIFIED |
   | w65 | 260 | 1, 2 or 3: the number of sites the lab's listing gave the volume | the count of site rows in use |
   | w66 + 11*i* | 264 + 44*i* | site row *i*: the eleven words of a server identity (point 6), which `vl.get_addrs` turned into the address of the server the listing named for that site; rows past the count were zero | `site.server`, by identity. A site that names its server by address was not recorded: MISSING |
   | w209 to w211 | 836 | 1 for each row in use, 0 otherwise | MISSING |
   | w212 to w234 | 848 | 0 | MISSING. Nothing shows where one table ends here and another begins. Every site was on its server's first partition, so `site.partition` fits the words at w209 if it counts from 1, or zero words here if it counts from 0 |
   | w235 + *i* | 940 + 4*i* | 0x14 for the site the listing called the read/write site, 0x12 for each it called a read-only site; 0 past the rows in use | `site.flags` as whole values (L3, L12). Individual bit meanings wait (Q8) |
   | w248 | 992 | the listing's read/write id | `volume_ids`, read/write |
   | w249 | 996 | the listing's read-only id for the three volumes that had a read-only version; the read/write id plus 1 for the volume that had none | `volume_ids`, read-only. A nonzero id here does not show that the version exists |
   | w250 | 1000 | the read/write id plus 2, for all four volumes; none had a backup version | fits `volume_ids`, backup: UNVERIFIED. A nonzero id here does not show that the version exists |
   | w251 | 1004 | 0 | MISSING |
   | w252 | 1008 | 0x3000 for the three volumes with a released read-only version, 0x1000 for the one without | `entry_flags` as whole values (L3, L12). Individual bit meanings wait (Q8) |
   | w253 to w261 | 1012 | 0 | MISSING |

   The offsets leave room for at most 13 site rows: 143 words lie
   between w66 and w209, and 13 between w235 and w248. No recorded
   volume used more than three, so the tables' true size is
   UNVERIFIED (Q8). This entry
   contradicts the lead that an id of 0 marks a version that does not
   exist `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`: the listing
   prints no id for such a version, and the wire entry carried one
   (12.1, L3). L12 records flag combinations for the added and
   released states. The words w209 to w234 and the release clone id
   remain MISSING (Q8).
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
   `[B4, B5: OBSERVED (12.1, L4)]`. Every site row held an identity
   that such a reply repeated `[B4, B5: OBSERVED (12.1, L3)]`. The rules
   below choose one form for requests in this specification and one for server replies `[OWN]`. The callback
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

   In both directions each 16-bit time field is at most 65 535 `[OWN]`,
   from V4's widths: 12.1 does not record those words.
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
     9 `[B4, B5: OBSERVED (12.1, L2)]`. L12 also records lookups of
     lengths 10 and 11. Encode with the same XDR rule (5.5).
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
     For the [evidence program](callbacks.md#511-framing-and-registration)
     and the [first read-only mount](first-read-only-mount.md#56-where-the-volume-is),
     ask for the explicit read/write root `(volume id, 1, 1)`, using the
     volume id from this request's own checked location entry or, in the
     route or combined trial, from a pair borrowed under first mount
     §5.6 points 9 and 10 `[OWN]`.
   - Mints: the grants of 5.7 for that file, in the caller's context and
     generation, subject to 5.7, point 9.
   - Errors: 5.9, rows FS.
5. **`fs.inline_bulk_status`, `fs.bulk_status`.**
   - Arguments: a list of 1 to `fs.bulk.fids_max` file ids, all in one
     volume `[OWN]` (a bulk call is made per volume, so its whole reply
     has one volume sync record to hand to #78).
   - For `fs.inline_bulk_status`, two recorded calls, of 3 and of 20
     file ids in one volume `[B4, B5: OBSERVED (12.1, L9)]`: the
     request was the number, a count *k* and *k* file ids, 8 + 12*k*
     octets. The reply was a count *k*, *k* status records, a count
     *k*, *k* callback
     promises and one volume sync record, 4 + 84*k* + 4 + 12*k* + 24
     octets. Item *i* was for file id *i*: its length word was that
     file's known size. No item failed. The first mount uses this
     form only for kinds (section 13, Q1, row 10). Nothing of
     `fs.bulk_status` was recorded.
   - Results: a list of status records and a list of callback promises,
     and a volume sync record; that the plain variant returns this
     composition is UNVERIFIED (Q1, Q5). That the lists stay positional
     when an item fails is UNVERIFIED (Q5); the inline variant reported
     per-item failures inside its results in one run (12.1, B11), while
     good-item alignment, other errors and other releases remain open
     (Q5). The
     release notes of one implementation record a correction of the
     inline variant's reply in error cases `[V5: UNVERIFIED]`, which is
     why one failed item discards the whole reply (5.4, point 10).
   - Sent after a listing under its read-directory grant `[ADR 0004 A8]`.
     The first mount's page and file ids are set by
     [first-read-only-mount.md](first-read-only-mount.md#59-listing-a-directory),
     5.9. That use mints nothing (5.4, point 10).
   - For status-bearing uses, see 5.4, point 10 for grants and 5.8,
     F2 and F3, and 5.9 for errors.
6. **`fs.fetch_data64`, `fs.fetch_data`.**
   - Arguments: one file id, an offset and a length. In L10, every
     `fs.fetch_data64` request was 32 octets: the number, the file
     id, a zero word, the offset, a zero word and the most octets
     wanted (w7) `[B4, B5: OBSERVED (12.1, L10)]`. IronAFS sends one
     request at offset 0 with w7 set to 999,999,999 for a directory or
     262,144 for an ordinary symbolic link `[OWN]` (Q1, row 7). Servers
     answered the directory form `[B6: OBSERVED (12.1, L18)]`
     `[B7: OBSERVED (12.1, L19)]` and the ordinary symbolic-link form
     `[B6: OBSERVED (12.1, L15)]`. For a no-execute kind-3 object
     inspected in the lab crossing, send one
     `fs.fetch_data64` at offset 0 with w7 set to 999,999,999
     `[OWN; B4, B5: OBSERVED (12.1, L10, L11)]`. For a whole regular
     file read into memory send w7 = 262,144 even for an empty file or
     the final request. Its length limit is 4,194,304 octets. Start at
     offset 0 and advance by 262,144 for each remaining chunk of the
     checked planning length `[OWN]` (Q1, row 7).

     **A read of a range** supports regular files up to 2,147,221,504
     octets. Clip the requested count to the planning length remaining
     at the requested offset, or to zero if that offset is at or beyond
     the end. For a nonempty result start at the requested offset and
     set w7 to the lesser of 262,144 and the clipped count still needed.
     Advance each offset by that call's count. An exact plan takes a
     positive w7 of at most 262,144 and at most the planning length
     remaining at its offset (5.5, point 2).
     **Read proof.** A range with no octets to return, including the
     mount's OPEN, sends offset 0 and w7 = 1 after the operation's
     fresh status to require a data decision for that caller
     (5.7, point 7). For a nonempty file the proof takes one octet.
     For an empty file it takes a zero count with the full status
     tail. Validate the proof under 5.4, point 9 and discard its
     data. In all cases the wire offset and its checked sum with w7
     are below 2³¹ `[OWN]`.

     The lab restriction and offset qualifications are in Q3 and Q3a.
     The approved lab run from the exact revision observed the direct
     reads and proofs in Q3a `[B10: OBSERVED (12.1)]`.
     A READ larger than 262,144 octets reaching the mount whole is
     MISSING. The kernel split the 1 MiB request into eight READs of
     131,072 octets each.
     That each zero word is the upper half of the word after it is
     UNVERIFIED. No offset or length of 2³² or more was recorded (Q3). In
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
     can be minted and the fetch itself decides (5.7, point 7). The same
     rules apply to a directory fetch for `lookup` or `read_directory`, and
     to `read_link` for an ordinary symbolic link. Mount text uses the
     inspection and fresh-fetch rule of 5.7, points 4 and 7.
   - Mints: the grants of 5.7 from the status record in the reply, and
     the data, bound to that record's data version (5.4, point 9).
   - The `fs.fetch_data64` data cap for a call is the checked planning
     length for a directory, link or mount text (5.4, point 9). For a
     whole-file piece it is the lesser of w7 and the planning length
     remaining at the wire offset. For an exact range it is w7. For
     the read proof it is 1 at every planning length, including zero.
     The Rx reply limit is this data cap plus 2 048, never above the
     message cap (5.2). For `fs.fetch_data` the data cap is the bytes asked.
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
| `vl.get_entry_by_name.request.name` | name | counted octets with zero fill (12.1, L2) | MISSING | 64 bytes | out | — | | a read/write name is at most 22 characters `[V7 vos_create(1): UNVERIFIED]`; with a version suffix it stays far below 64 |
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
| `fs.bulk_status.request`, `fs.inline_bulk_status.request` | message | message | MISSING | 512 bytes | out | — | | a number and the file id list (5.1.4, point 5) |
| `fs.bulk_status.request.fids`, `fs.inline_bulk_status.request.fids` | file ids | array | MISSING | 384 bytes | out | — | | `fs.bulk.fids_max` (32) file ids of 12 bytes |
| `fs.bulk_status.reply`, `fs.inline_bulk_status.reply` | message | message | MISSING | 16 384 bytes | in | 32 768 bytes | | two lists of at most 32 items and one volume sync record. For listing kinds set the Rx reply cap to the exact size from A13 |
| `fs.bulk_status.reply.statuses`, `fs.inline_bulk_status.reply.statuses` | status records | array | MISSING | 8 192 bytes, and no more items than file ids sent | in | — | | `fs.bulk.fids_max` × `fs.status_record_max`; the item count is checked against the request (5.4, point 10) |
| `fs.bulk_status.reply.callbacks`, `fs.inline_bulk_status.reply.callbacks` | callback promises | array | MISSING | 2 048 bytes, and no more items than file ids sent | in | — | | `fs.bulk.fids_max` × `fs.callback_record_max` |
| `fs.fetch_data.request`, `fs.fetch_data64.request` | message | message | MISSING | 64 bytes | out | — | | a number, a file id, an offset and a length |
| `fs.fetch_data.reply`, `fs.fetch_data64.reply` | message | message | MISSING | the call's data cap + 2 048, at most `fs.fetch.chunk_max` + 2 048 (1 050 624) bytes; set per call as the Rx reply limit (5.1.4, point 6) | in | 1 050 624 bytes | | the data, its two count words and the other records; for `fs.fetch_data64`, no padding (5.1.1, point 4) |
| `fs.fetch_data.reply.data`, `fs.fetch_data64.reply.data` | data | for `fs.fetch_data64`, counted octets with no fill, not an XDR opaque (5.1.1, point 4); for `fs.fetch_data`, MISSING (Q3) | MISSING | the call's data cap (5.1.4, point 6), at most `fs.fetch.chunk_max` | in | counted in the message's budget | | the decoder checks the count before slicing or allocating (5.4) |
| `fs.get_volume_status.request` | message | message | MISSING | 64 bytes | out | — | | a number and a volume id |
| `fs.get_volume_status.reply` | message | message | MISSING | 2 048 bytes | in | 2 048 bytes | | a record of counts (its fixed size UNVERIFIED, Q9) and three short strings |
| `fs.get_volume_status.reply.name` | volume name | string (Q9) | MISSING | 64 bytes | in | — | | as `vl.get_entry.reply.name` |
| `fs.get_volume_status.reply.offline_message` | text | string (Q9) | MISSING | 256 bytes | in | — | | an administrator's one-line message |
| `fs.get_volume_status.reply.motd` | text | string (Q9) | MISSING | 256 bytes | in | — | | as above |

Other limits `[OWN]`:

| Name | Value | Applies to | Why |
|---|---|---|---|
| `vl.name_max` | 64 bytes | a volume name IronAFS sends | the name cap above; a longer name is refused locally (5.5, point 2) |
| `fs.bulk.fids_max` | 32 file ids | one bulk status call | keeps the reply cap small; the server's own bound is unknown (Q5) |
| `fs.fetch.chunk_max` | 1 048 576 bytes | the data cap of one fetch | bounds one call's buffer; a larger read is several fetches |
| `fs.symlink.target_max` | 4 096 bytes | the length of a symbolic link's target | longer than any path the operating systems IronAFS serves accept; a longer link is refused (5.4, point 9) |
| `fs.status_record_max` | 256 bytes | one status record's encoded size, in every reply that carries one | one value for single and bulk replies, so a record that fits one fits the other (84 bytes observed, L6) |
| `fs.callback_record_max` | 64 bytes | one callback promise's encoded size | a common cap for single and bulk replies (12 bytes observed, L6) |
| `fs.variant_memo_ttl` | 3 600 s | how long a variant memo lasts (5.6, point 2) | a server can be tried again after an hour, including after a malformed reply or repeated silence that suppressed kind calls |
| `fs.variant_memo.per_context_max` | 64 records | F1, F2 and listing-kind records together for one credential context | a context talks to few fileservers at once; beyond the cap the least recently used memo is evicted |
| `fs.variant_memo.total_max` | 1 024 records | F1, F2 and listing-kind records together | beyond the cap evict the least recently used record. Each record is at most 128 bytes, so the table holds at most 128 KiB |

### 5.3 Versions

Not applicable as a format version: these are peer procedures IronAFS
does not control ([README](README.md), "Formats IronAFS does not
control"). Variants of a procedure are catalogue entries (5.8).

### 5.4 Decoding

Every reply is decoded with the strict rules of [xdr.md](xdr.md), 5.4.
No field relaxes the XDR rules (xdr.md, 5.4, point 11). The site
flags in point 11 below are a raw word. In `fs.fetch_data64`, XDR applies
to the words flanking the unpadded data (5.1.1, point 4; 12.1, L10).
Reject a reply under 128 octets as `ReplyInvalid` before reading any
word of it, and then one whose first word is not 0 (Q1, row 7). Next
return `FetchLengthMismatch` if the count, the second word, exceeds the
call's data cap (5.1.4, point 6). Finally, require the exact size in A12
(section 6) or return `ReplyInvalid`. Slice the reply or allocate a
buffer only after all four checks pass.
A framing or decode failure ends the decode and nothing from the
reply is used (xdr.md, 5.4, point 13) `[OWN]`. The field-specific
rules below state when an unresolved value stops an operation.

1. **Rx outcome.** Only a `Completed` outcome is decoded. Its reply bytes
   are within the reply cap, because the cap was the call's
   `rx.call.reply_max` ([rx.md](rx.md), 5.7, point 5).
2. **XDR decode,** with the message's caps (5.2). A reply that fails is
   `ReplyInvalid` (section 7).
3. **Closed enumerations.** `file_type` is closed. A status consumer
   that requires a known kind rejects other values (`UnknownFileType`).
   A single status reply can preserve the unsupported kind as a refusal
   after framing, so the mount can check its ticket before publishing it
   (first-read-only-mount.md, 5.2, point 7). The data-fetch check for a
   different kind is in point 9. In a bulk reply an unknown kind fails
   the whole reply (point 10). `[OWN]`: an object
   IronAFS cannot classify cannot be served as any kind without making
   up an attribute (C46, point 4).
4. **Identifiers.** A file id, volume id or vnode is decoded into its own
   type, never a bare integer `[ADR 0004 N38.2: Firm]`. A protection id
   has type `i32` `[ADR 0004 N38.3: Firm]`. Until Q6 settles
   signedness, convert owner and group words below 2³¹ with a checked
   conversion. Keep words at or above 2³¹ raw and treat each affected
   display id as unmapped. An unconfigured or prohibited mapping of a
   resolved id also uses the platform's reserved unmapped owner or
   group. Both cases preserve the reply, the listing and access
   ([L30 and L31](../adr/0004-architecture-2-os-layers.md#l30-a-displayed-owner-never-grants-anything)).
5. **Data version and length.** Each is assembled into a `u64` from its
   wire words with checked arithmetic (section 6, A1). While the upper
   words wait (Q3, Q4), only use w3 and w4 as a complete length and
   version in the narrowed form of Q1, row 6. Keep w16 through w20 raw.
   A nonzero word there leaves the length and version unresolved
   because the observations cannot rule out an upper half. A listing
   that needs the size and a fetch that needs the length or version
   fail with `ReplyInvalid` in that case or when w3 is at least 2³¹.
   This includes files of 2 GiB or more when their size cannot be read
   by this rule.
   Other decoded fields stand.
   The data version is compared for equality only. A data version
   lower than the one cached is C25, point 4's ambiguity, handed on
   `[ADR 0004 N29.2: Working]`.
6. **Access masks and mode.** Keep the wire words raw. The grant
   evaluator follows 5.7. For the first anonymous read, the core
   supplies `mode & 0o0777` as the permission part of `Attributes`
   `[OWN]`. This clears all 0o7000 bits, including sticky. It follows
   the VFS contract's 5.2, point 7, which permits twelve bits, and
   leaves the POSIX layer's set-id clearing in force (ADR 0004 L3,
   point 2 and [fuse-codec.md](fuse-codec.md), 5.5, point 8). Count
   bits above 0o7777 as `mode_high_bits`. The presence of any of these
   bits causes no attribute or read failure.
7. **Parent fields.** `parent_vnode` and `parent_unique` are recorded and
   used for nothing in this specification: not for a grant (C22,
   point 3), not for identity (C11), and not to find a directory `[OWN]`.
   A later specification that uses them states its own rule.
8. **Times, callback promise, volume sync record.** Convert WT1 at
   receipt using the [wire time table](wire-time.md#53-the-converter).
   A refusal fails the operation that needs the attribute as
   `Protocol` at the VFS boundary, with the conversion reason in the
   side channel (VFS contract 5.12, point 5). A read that needs only
   file data can still succeed. Carry the other time words, the
   promise and the volume sync record unmodified while their gates
   wait (5.1.3, points 2 to 4).
9. **Fetch consistency.** Before sending a fetch, apply the size caps
   and then the nonzero link check below to the planning length. For mount
   text the plan must use the matched file id and a qualified length of
   1 to 4,095 bytes. An invalid length gives `ReplyInvalid` before any
   fetch. For a data fetch with planned wire count w7 at `offset`
   and a reply status giving `length` `[OWN]`, apply the framing checks above,
   returning `FetchLengthMismatch` when the count exceeds the call's data
   cap (5.1.4, point 6). Then decode the status and require a qualified
   extent before the checks below. The first failure wins. Under Q1,
   row 7, a reply cannot give `BadLength`, `SymlinkTooLong`
   or `RangeNotSupported`. A bad directory length or oversized link fails
   an earlier count or consistency check. `RangeNotSupported` is a
   planning refusal.
   - the reply's data length equals `min(w7, length − offset)` when
     `offset < length`, and 0 when `offset ≥ length`. Anything else is
     `FetchLengthMismatch`. Use the status record in the same reply.
     The file may have changed since planning, and the reply's record
     says which version the bytes belong to;
   - the reply's `file_type` is the kind the fetch was planned for
     (file, directory or symbolic link); another kind, including an
     unknown kind, gives `FetchObjectMismatch`, and the reply is not used;
   - every single fetch meant to read a whole directory or whole regular
     file starts at offset 0 and must return a count equal to both the
     checked planning length and the checked `length` in its own status.
     A mismatch is `FetchLengthMismatch`.
     No bytes from such a reply reach the directory decoder or the file
     reader before this check passes;
   - the size caps are checked twice: on the status record the fetch was
     planned from, so no fetch is sent for an object over them, and again
     on the reply's own status record, so an object that grew, or a reply
     that claims more, is caught. A directory's `length` meets the
     directory format's length check ([directory-format.md](directory-format.md),
     5.4, point 2), including its nonzero minimum. A length outside
     those bounds fails planning with the format's `BadLength`.
     A symbolic link's `length` is at most `fs.symlink.target_max`, else
     planning fails with `SymlinkTooLong`.
     For a regular file in Q1, row 7, the cap is 4,194,304 octets for
     whole-file assembly into memory and 2,147,221,504 for a range. A
     planning length above the applicable cap is `RangeNotSupported`
     and a reply length above it is `FetchLengthMismatch`;
   - a symbolic link whose `length` is 0, on the planning record or on a
     fetch reply's record, is `ReplyInvalid`: a link with no target
     cannot be served, and no 0-byte fetch is ever asked for;
   - a symbolic link is read whole in one fetch. The count equals both
     the checked planning length and the checked `length` in its own
     status, or the read fails with `FetchLengthMismatch`. A prefix of
     a link is never served;
   - for mount text, after the framing, extent and count checks, require
     kind 3 with no execute bits (`FetchObjectMismatch` otherwise).
     Require the whole text: the count equals both the planning length
     and the reply status length, and both lengths are in the planning
     range (`FetchLengthMismatch` otherwise). Require the planning data
     version (`FetchObjectMismatch` on a change). After these checks, the
     mount uses the reply's own access decision (5.7, point 7) before
     checking NUL or selecting a name;
   - a whole regular file read in several fetches is assembled only from
     contiguous replies that agree on `data_version` and `length`.
     A disagreement discards the assembly with `FetchObjectMismatch`
     while Q1, row 7 is narrowed. Each count must fill its planned
     chunk. Finish only when the assembled bytes cover exactly both the
     checked planning length and the agreed length from offset 0. A
     length mismatch discards the assembly with `FetchLengthMismatch`;
   - for a nonempty exact range and for the read proof, check each
     reply on its own as above, including the reply-side size cap.
     Then require agreement with the planning `length` and
     `data_version`. Either difference gives `FetchObjectMismatch`
     at any planning length, with the connection kept. A coherent
     shorter reply reporting a shrink or a proof returning one octet
     after an empty file grows reaches this comparison. A count of
     zero with unchanged nonempty status fails the earlier
     same-reply count check with `FetchLengthMismatch`. For a
     nonempty range, finish only after every call passes and fills
     its planned w7, giving exactly the clipped contiguous bytes.
     For a proof, discard the payload and finish with zero bytes;
   - the data bytes are bound to the reply's `data_version`; nothing is
     cached under any other version.

   A whole-file piece can be shorter than w7 at the planned end.
   The read proof has count 0 at length 0. Serve a whole file only
   after complete assembly (C46, point 4).
10. **Bulk replies.** `[OWN]`, from C22, point 1:
    - the status list and the callback list each have exactly as many
      items as file ids were sent; otherwise the whole reply is
      `BulkCountMismatch` and unused;
    - each item is then checked, points 3 to 8. No item carries its file
      id, so a reply that is misaligned but complete cannot be detected
      item by item, and one implementation corrected its inline replies
      in error cases `[V5: UNVERIFIED]`. So, until Q5 shows that items
      stay positional when one fails, any rejected item, or any item that
      reports a failure, discards the whole reply, status records and
      callback promises alike. For listing kinds, the item-local size
      or time check below is an exception. The reply still decodes
      successfully and just that item's kind is unknown;
    - for status-bearing uses, 5.8, F3 handles a rejected reply. A
      reply that passes mints each item's grants from that item alone
      (C22, point 1), and hands callback promise i, with file id i, to
      #66 only together with status record i.

    **Kinds for the first mount (Q1, row 10).** For a request of *k*
    file ids, require exactly 32 + 96*k* octets and both counts equal
    to *k*. Check the length and counts at offsets set by the request
    before reading any item (section 6, A13). Decode the full fixed
    records as for single status (points 3 to 8). Apply the following
    success checks `[OWN]`. The rows cite the tracked observations
    that motivate them. Requiring this form beyond those observations,
    including below the root and for larger batches, is a conservative
    refusal rule pending Q5.

    | Record | Required words, numbered from its start | Evidence |
    |---|---|---|
    | status | w0 = 1; w1 is 1, 2 or 3; w2 is nonzero | L7 for the root records, L15 for ordinary links and L16 for a file with a second link |
    | status | w16 through w20 are each zero | L7 and L16, including the 144-record reduction across procedures |
    | callback | w0 = 1 and w2 = 2 | L8, the recorded root cases |
    | volume sync | w1 through w5 are each zero | L8, the recorded root cases |

    Carry w5, w10 through w12 and w14 of status raw, as in a single
    status. These words have no required value here. Keep the
    single-status rules for ids, raw masks, mode and low version.
    Accept the variable callback w1 and volume sync w0 as raw words
    (L8). They decide no lifetime or incarnation here.

    A failed check in the table discards the whole reply. Per-item
    failure decoding stays closed (12.1, B11; Q5). Accept no short
    record, alternative form or per-item error arm. An unsupported kind in a complete
    record gives `UnknownFileType`, a decoded success-check refusal.
    See first-read-only-mount.md, 5.10, point 2 for settlement.

    Only after all those checks pass, match status *i* to request id
    *i*. Map 1 to file, 2 to directory and 3 to unknown. Failure of
    the w3 length bound or of WT1 conversion of w13 (points 5 and 8;
    Q1, rows 6 and 8) leaves just that item unknown. The bound affects
    an attribute this reply never supplies. Its failure alone gives no reason
    to doubt the order of these complete records. Nonzero w16 through
    w20 still discard the batch, since their roles are unknown. One
    item that makes the whole reply doubtful hides up to 31 neighbours
    and the call has already been spent.

    Pass on just the kinds for this page and drop the reply. The
    server's promises for the requested children come with these
    replies. The mount drops their records as for single status
    (first-read-only-mount.md, 5.1, point 5). It keeps no expiry,
    trust or fence from them, and no incarnation from the volume
    record. For breaks see that specification's 5.10, point 3.
11. **VL entries, field rules.** `[OWN]`:
    - read the name from w0 through w64, stopping at the first zero word.
      Require a zero word within that range and require each word before
      it to be in 1 through 127 under Q1, row 3. A failure is
      `ReplyInvalid`. Ignore every word after the terminator in that range;
    - the count of site rows is at most 13, the rows the recorded
      entry has room for (5.1.3, point 5); a larger count is
      `ReplyInvalid`, before any row is read. Ignore unused site rows;
    - a volume id of 0 means the version is absent
      `[V7 vos_examine(1), "OUTPUT": UNVERIFIED]`; such a version is never
      called. The converse does not hold: a recorded entry carried
      nonzero ids for versions that did not exist (5.1.3, point 5), so
      a nonzero id is never taken as evidence that a version exists;
    - Keep the whole flag words. With entry flags 0x3000 and site rows
      in order 0x14, 0x12 or 0x14, 0x12, 0x12, qualify the 0x14 row
      with w248 for read/write and the 0x12 row or rows with w249 for
      read-only, as requested. With 0x1000 and one row 0x14 or two rows
      in order 0x14, 0x32, qualify only the 0x14 row with w248 for
      read/write.
      The namespace chooses the version. Check only the id used for that
      version. A zero id excludes it and an id at or above 2³¹ is
      `ReplyInvalid` under Q1, row 3. Leave w250 uninterpreted.
    - Other combinations have no selection rule yet (Q8). This includes
      four or more sites, RO-before-RW order, a backup-bearing entry and
      a row combining RW and RO. These combinations leave no usable site,
      so lookup fails with `offline`. Count an
      unusable site once in `site_unknown_flags` for an unrecognised
      flag word, bounded by the site cap (5.2). Exclude an old or
      unreleased read-only site before ranking (ADR 0004, C25, point 6).
      Read/write data can differ under those same flags (L12, L14).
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
      lookup with `offline` (5.9).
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
    All eight replies to the stock client carried
    the UUID asked for (12.1, L4). **Address lists** from `vl.get_addrs` follow point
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
   - a fetch whose `offset + len` overflows `u64` or whose wire `len`
     is 0, or a 32-bit fetch whose `len` is above `fs.fetch.chunk_max`:
     `RequestInvalid`. A 32-bit fetch whose `offset + len` is 2³¹ or
     more is `RangeNotSupported`, the catalogue's out-of-range case
     (5.8, F1).
   - an exact regular-file plan with w7 above 262,144 or above the
     planning length remaining at its offset: `RangeNotSupported`.
     The zero wire count refusal above also applies to this plan.

   Section 13, Q1 refuses more before sending while its rows are
   narrowed: row 6 for a file id and row 7 for a fetch.
3. Send the words as recorded: in `vl.get_addrs`, 4 and three zero
   words before the UUID (L4); in `fs.fetch_data64`, a zero word
   before the offset and one before the length (L10, L19). Use only
   5.1.4, point 6's offset and w7 forms (Q1, row 7).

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
   - for fallback selection, only a refusal is stored. A memo is
     created only by the "unknown procedure" abort code (5.9, row R6)
     delivered as `Aborted` for that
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

   **Record for listing kinds** `[OWN]`. Until the status-bearing F2
   table exists, the mount owns a kind-only table. It keys records by
   credential context and generation, cell, protocol, configuration
   generation and fileserver address and port. It admits one context
   at a time and clears the table when the permitted context changes.
   It holds up to 64 records of at most 128 bytes each and evicts the
   least recently used record at the cap. Once F2 is available, use a
   distinct kind entry under the shared bounds (5.2). Each record holds
   one recent silence or a skip memo for `fs.variant_memo_ttl` from the
   event that set it and survives link retirement. The fallback catalogue
   never reads it.

   Count a silence only after a handed kind call on an eligible
   connection times out as in first-read-only-mount.md, 5.10,
   point 2. The first silence records the event and allows the next
   request to try. A second before the record expires sets the
   skip memo unless a page in between cleared the first silence.
   Clear it only when every fitting batch on that page got a
   complete, decodable reply without silence and at least one reply
   was accepted at settlement and passed the whole success check.
   A well-framed reply discarded solely for late settlement counts
   as a completed batch for this rule. An unsent batch or an abort
   leaves the page incomplete for this rule.

   Each failure that defers kind-link retirement under
   first-read-only-mount.md, 5.10, point 2, except silence, sets the
   skip memo at once. This includes a malformed reply discarded at
   late settlement. A matched abort of any code leaves the kind record
   as it was, including at late settlement. ADR 0004 N19, points 1 to 3,
   confines remembered unknown-procedure replies to their connection,
   and the kind record can outlive it. Other outcomes leave the record
   alone.

   A live skip memo suppresses kind calls until expiry or eviction.
   In particular a malformed reply costs one link before the skip
   takes effect, and two silences under the rule above can cost two links.
   A whole reply with a doubtful item keeps the link and costs one
   call for its batch (the page and time bounds are in
   first-read-only-mount.md, 5.9 and section 6).
3. **Location cache** (C18.1, C19, C33.7). Retained location and address
   answers and in-flight lookups are private to the credential context.
   Key them by context and credential generation, cell, protocol,
   configuration generation, actual protection profile and lookup
   identity, including volume type where applicable. Null replies stay
   in the requesting operation (C20, ADR 0016), including in-flight
   lookups, subject to the [lab route trial](../adr/0021-kept-volume-routes-lab-trial.md)
   and the [combined trial](../adr/0022-kept-directory-names.md#what-it-supersedes).
   Share work only on the full key. Each waiter keeps its own
   deadline and cancellation.
   Replace evidence only with a qualified positive result under 5.4,
   points 11 to 13. An earlier-sent result cannot displace a later-sent
   accepted result for the same volume, also across name and id queries.
   An abort evicts nothing by itself (ADR 0006 D1.5). Outside the route
   and combined trials a refresh it prompts starts a new query. Neither
   trial refreshes on a file failure.

   Bind each use to the entry's selected site, release state, actual peer
   and provenance, and to the partition outside the route and combined
   trials. Compare
   the route under [volume-incarnation.md](volume-incarnation.md), 5.4, point 3.
   The first-read mount keeps its own run-wide ticket and location
   values (first-read-only-mount.md, 5.2 and 5.6). Bound entries, bytes
   and lookups per context and in all before enabling reuse. Use the
   bounded fresh path at capacity if no expired or unpinned entry can
   be reclaimed. A hit does not extend expiry or permission.

   The route and combined trials keep a qualified pair under
   [first mount §5.6](first-read-only-mount.md#56-where-the-volume-is).
   The 533 reply must still name the requested UUID and supply the
   configured peer. Q10 still governs abort meanings.

### 5.7 Operation grants

The evaluator that turns an access mask and mode bits into operation
grants is one pure function in one module of `ironafs-proto`
`[ADR 0004 N28.2: Firm]`. Its inputs are one status record's
`file_type`, access words and `mode`, and nothing else: no owner, no
caller id, no other record. For each **mask operation** of point 4 that
applies to that kind and mode, its output says one of three things:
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
2. **Known bits.** The anonymous cases in L17 give `r` = 1,
   `w` = 2, `i` = 4, `l` = 8, `d` = 16, `k` = 32 and `a` = 64.
   Bits for `A` to `H` wait (Q7). When w7 and w8 agree, their
   common value is available to the anonymous cases in Q1, row 8.
   When they differ, retain both words without assigning their roles.
   The server's successful status still supplies attributes under
   point 4. Rights remain undecided, no caller rights report or grant
   is derived from the pair, and needed directory or data reads use
   the caller's fresh request (point 7).
3. **Unknown bits grant nothing** `[ADR 0004 N28.3: Firm]`. A bit not in
   the known table, and each of `A` to `H` once their bits are known,
   adds no operation, whatever other bits are set. Setting or clearing
   an unknown bit in `caller_access` never changes an operation decision.
   The test is `unknown_bits_grant_nothing` (10.5, G1). In the anonymous
   case of Q1, row 8, while Q7 leaves w7 and w8 unordered, any difference
   between the raw masks leaves rights undecided, including a difference
   in unknown bits.
4. **The read-only M2a operations** `[OWN]`, each from point 1's lead
   and C22. For a mask operation, "needs" means the known bits of the
   object's own `caller_access`, from a status record fetched in the
   reader's own context and generation, and for a file also point 5's
   mode rule. With all the needed bits known: all set (and the mode rule
   met) is granted, any clear is denied. With any needed bit not yet in
   the known table, the operation is undecided.

   Under Q1, row 8, the `ironafs-proto` evaluator decides `lookup`,
   `read_directory` and `Operation::Search` on a directory by the same
   rule: agreed masks with `l` grant, agreed masks without `l` deny, and
   unequal masks leave the operation undecided. It also decides explicit
   denial for `read_mount_text`. File `read` and `execute`, and
   `read_link` on symbolic links, remain undecided (point 7).

   The one-shot anonymous reader has no access question. The mount asks
   for `search` on a directory in the execute-only access row
   ([first-read-only-mount.md](first-read-only-mount.md#58-operations),
   5.8, point 4).

   **Mask operations**, the evaluator's output:

   | Operation | Object | Needs | Lead |
   |---|---|---|---|
   | `lookup` (resolve a name in it, use a cached lookup result) | directory | `l` | `[V6 fs_setacl(1), "l": UNVERIFIED]`; C22, point 6 |
   | `read_directory` (open, list, resume a listing, fetch the directory object) | directory | `l` | as above; C22, points 6 and 7, and [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), point 1, where nothing may be kept between requests |
   | `read_mount_text` (lab crossing) | kind 3 without execute bits | denial only: denied when both masks agree and lack `l`; otherwise undecided | `[OWN]`, point 7 |
   | `search` (an `X_OK` access answer on a directory) | directory | `l` | as above |
   | `read` (an `R_OK` answer, open for reading, read cached data) | file | `r` and `l`, and the owner read bit | `[V8 HDRWQ580: UNVERIFIED]` `[ADR-017]` |
   | `execute` (an `X_OK` answer) | file | as `read`, and the owner execute bit | `[V8 HDRWQ580: UNVERIFIED]` |
   | `read_link` (read a symbolic link's target) | symbolic link | `l` | `[B8, 12.1: OBSERVED]`: lookup alone sufficed. The standard client refused with read alone before asking for the entry or its text. The server's answer with read alone is unobserved. In B9 the lab mount returned the exact targets of three public links. The first anonymous read still uses the caller's fresh fetch (point 7) |

   **Answers that are not mask operations** (not the evaluator's output,
   and not counted by G1):

   | Answer | Object | Rests on | Lead |
   |---|---|---|---|
   | attributes (serve a status record's attributes) | any | the server returned the record to this caller, in its context and generation; a cached record is served only under a current `lookup` on every directory consulted (C22, point 6) | C22, points 1 and 6 |
   | file-system statistics | volume | a `fs.get_volume_status` reply to this caller, used once and not cached | `[OWN]` |
   | the rights report (C7's `rights`) | any | the rights report function: the known letters set in `caller_access`, and whether unknown bits are present, without naming them as rights | `[OWN]`; N28, point 3 |

   **Mount-text inspection** `[OWN]` in the lab crossing uses `Lookup`
   from the holding directory's own fresh contents reply. This grant
   admits inspection of the entry; it grants no data and no right on the
   target volume. B8 observed the standard client fetching the text with
   lookup alone, and refusing read alone before inspecting the entry.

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
   decides a data or directory read `[OWN]`:
   - `read` and `read_link`: the reader's own data fetch (5.1.4,
     point 6);
   - **mount text** in the lab crossing: after inspection is admitted,
     use the evaluator's `read_mount_text` decision (point 4) on the entry
     status before fetching and on the fetch's own status before inspecting
     any text. An explicit denial from either gives `Access`. An undecided
     entry status permits the fetch; an undecided fetch status leaves the
     use of the text to this caller's own successful, checked fetch;
   - `read_directory` and `lookup`: the reader's own fetch of the
     directory object; a name is resolved from that fetch alone.

   The reply's status record is evaluated again. Data is delivered under
   a grant if that evaluation grants the operation; if it is still
   undecided, the data the server returned to this caller is delivered
   to that caller once, for that one request, and nothing from it is
   cached. **Names need a grant** (C22, point 6; ADR 0016, point 1).
   Require the fetch's own `lookup` grant for a name lookup or
   `read_directory` grant for a page, the empty last one included. A
   denial or an undecided decision on a checked fetch gives `Access`.
   A denial on the planning status stops the fetch. A server refusal of
   the call is the answer (5.9).

   The case where a server lets a file's owner read
   it without `r` in a directory where the owner has `l` and `i`
   `[V6 fs_setacl(1), "DROPBOXES": UNVERIFIED]` needs the owner and the
   caller's id, which the evaluator does not take. The full mask rule of
   point 4 would deny that read when the bits are known. In the first
   anonymous read the local decision stays undecided and the fetch
   decides. A yes to a requested right (`R_OK`, `X_OK`) needs a grant
   `[ADR 0004 N28.4: Firm]`. Undecided directory `search` and file
   `execute` give "not permitted" without a data fetch. A successful
   data fetch still leaves any undecided access right ungranted.
   M2a acceptance still requires settling Q7.
8. **What a grant binds.** The grant minted here carries, besides its
   operations, what C22, point 4, lists: the context and generation, the
   file id, the volume's incarnation (#78), the record's data version,
   and an expiry (C23, with the callback promise's validity from #66).
   This specification supplies the operations, the file id and the data
   version; the other parts come from those specifications.
9. **M2a and the null class.** Over the null class every reply is a hint
   (N5, point 2) and nothing unauthenticated is cached (C20). On a real
   cell in M2a, mint the grant from the request's own fresh replies and
   use it once before the request deadline, without relying on a promise.
   The rule above is exercised as written in the simulator's
   authenticated test profile (O50, point 1; #96).
   For trial listing grants see [cache §5.6.2](cache.md#562-evidence-and-comparison).
   The combined trial's exception under [ADR 0022 points 1–3](../adr/0022-kept-directory-names.md#decision)
   and [cache §§5.6.2–4](cache.md#562-evidence-and-comparison) permits
   retaining independently proved `Lookup` and `ReadDirectory` grants
   with qualified promises. Unqualified anonymous replies follow the
   single-use rule.

   The [evidence program](callbacks.md#511-framing-and-registration)
   evaluates `read_directory` from 132's own status before the fetch
   and from 65537's own status before use `[OWN]`. A denial by either
   refuses the listing. If 132's status leaves the operation undecided,
   the fetch is still sent (point 7). If 65537's own status leaves it
   undecided, refuse the listing: names need a grant (C22, point 6), so
   point 7's delivery without one does not apply here. When 65537's own
   status grants `read_directory`, mint a private grant for this request. Bind the context and its generation, the file id,
   the status record's data version, the operations, the endpoint
   generation, the request's volume incarnation and its deadline as
   expiry. Make the incarnation from the request's own checked
   location entry. Keep it only for this request and compare it only
   within this request. The grant ends when its ticket fails or on
   cancel. Return names only under a current grant, checked at
   publication (callbacks.md, 5.1.1, point 2).

### 5.8 The fallback catalogue

Entries of N20's static catalogue for these procedures. Each states what
announces the preferred variant, the fallback, whether the fallback keeps
the same guarantees, and what may choose it `[ADR 0004 N20.1: Working]`.
No other fallback exists for these procedures (N20, point 2).
F2 and F3 serve requests that need status. The first mount already
has the answer to READDIR before it asks for kinds. Unknown kinds
leave that answer usable, so neither fallback is used for them
([first-read-only-mount.md](first-read-only-mount.md#59-listing-a-directory),
5.9).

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

The catalogue draws on the registry's error tables
`[V1 errors.html: UNVERIFIED]`. L17 records three values with their
situations. The catalogue's meanings and actions remain gated by
Q1, row 9 and Q10. For the first mount's optional call, a matched abort of
any code sets no record (5.6, point 2).

| Row | Code | Registry table | Procedures | Meaning to IronAFS | Contract error (C46) | Action `[OWN]` |
|---|---|---|---|---|---|---|
| R1 | −1 | Rx | all | the peer's Rx considers the connection dead | `timed out` | none beyond the outcome; Rx's own timeout rules |
| R2 | −3 | Rx | all | the peer timed the call out | `timed out` | retry once under the call's deadline (reads only) |
| R3 | −5 | Rx | all | the peer saw a protocol error | the generic failure (Q11) | counted; not retried on that connection |
| R4 | −100 | Rx and volume | all | the server is restarting | `busy` | retry with jittered backoff to the deadline (C33, point 7); for the VL service, try the cell's next VL server |
| R5 | −450 to −454, −456, −457 | rxgen | all | a marshalling failure at either end | the generic failure (Q11) | counted; on a bulk call, 5.8, F3 |
| R6 | −455 | rxgen | all | the server does not know the procedure | per 5.8: fallback for F1, F2, F3; `not supported` for V1 and for a non-catalogue procedure | for F1 or F2, sets that entry's variant memo (5.6, point 2); for F3, V1 and listing kinds, no memo |
| R7 | 101 | volume | file service | the volume needs salvage | `offline` | a fresh uncached lookup may try an alternate read-only site. A handle returns this row's error and stays open (volume-incarnation.md, 5.6, point 7) |
| R8 | 102 | volume | file service | no such vnode | `stale` for a known handle; `not found` for a fresh lookup; on a bulk call, 5.8, F3 finds which file | none |
| R9 | 103 | volume | file service | the volume is not on this server, or not on line | `offline` | ask the VL service again (5.6, point 3); a fresh lookup can retry once at the qualified site. A handle returns the original failure unless the qualified evidence makes it stale (volume-incarnation.md, 5.4, point 1 and 5.6, point 7) |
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
| A2 | `offset + len` for a fetch request (5.5, point 2) | `offset` < 2⁶⁴; `len` is the wire length, capped for the 32-bit fetch by `fs.fetch.chunk_max` and set for `fs.fetch_data64` by Q1, row 7 | `checked_add` in `u64`; overflow is `RequestInvalid` |
| A3 | `length − offset` and `min(len, length − offset)` (5.4, point 9) | both `u64` | computed only when `offset < length`, so it cannot underflow; else the expected length is 0 |
| A4 | the 32-bit fallback's range test, `offset + len < 2³¹` (5.5, point 2) | from A2 | compared in `u64`; never narrowed before the test; the narrowing after it is `try_from` and cannot fail |
| A5 | the fetch reply limit, the call's data cap + 2048, at most `fs.fetch.chunk_max + 2048` (5.1.4, point 6) | the call's data cap ≤ `fs.fetch.chunk_max` (5.2) | `checked_add` in `u64`; cannot overflow within that cap; the bound is a compile-time constant assertion |
| A6 | a bulk list's byte size, `n × 12` (5.5, point 2) | n ≤ `fs.bulk.fids_max` | `checked_mul`; cannot overflow |
| A7 | bulk item counts compared with the request (5.4, point 10) | from the decoder, each ≤ its array cap | compared as `usize`; no arithmetic |
| A8 | protection ids, wire word to `i32` (5.4, point 4) | one 32-bit word | `try_from`; until Q6, a word outside the agreed range stays raw and its display id is unmapped |
| A9 | the variant memo's expiry, `now + fs.variant_memo_ttl` (5.6, point 2) | the monotonic clock's 64-bit nanoseconds (C37) | `checked_add`; overflow treats the memo as expired |
| A10 | a volume status count in bytes, `count × block size` (5.4, point 14) | count from the reply; block size from Q9 | `checked_mul` in `u64`, after a negative count is refused; overflow makes the count unusable |
| A11 | UUID octets (5.1.3, point 6) | request octet 0 to 255, reply word −128 to 127 | request widens with `u32::from`. Reply uses `i8::try_from` (`ReplyInvalid` on failure) then a bit-exact `u8` reinterpretation through `from_ne_bytes` |
| A12 | exact `fs.fetch_data64` frame size (5.4, first paragraph) | 128 fixed octets (8 before data, 120 after) and the 32-bit count *n*, at most the call's data cap | Widen *n* to `u64` and compute `128 + n` with `checked_add`. Overflow or a sum different from the byte count delivered by Rx is `ReplyInvalid` |
| A13 | inline reply length and callback count offset for kinds (5.4, point 10) | checked request count *k*, 1 to 32 | length 32 + 96*k* ≤ 3,104; callback count at 4 + 84*k* ≤ 2,692. Take checked slices; the first count is at 0 |

`[OWN]` for every row; each follows from the section it names.

The ACK bound uses the number of DATA packets actually received
([rx.md](rx.md), section 6, point 10). At 1,416 payload octets per packet
apart from the last, A12 gives 47 packets for 65,536 data octets. At
the regular-file per-call data cap of 262,144, A5 gives room for
187 packets with that packing
(`[OWN]`). A peer can use smaller packets within the same byte limit.

## 7. Errors and failure

1. **One closed error set for this layer** `[OWN]`; tests assert the
   exact kind (coding standards rule 15). Each carries the procedure's
   IronAFS name and the cap or field name; none carries a value read
   from the reply (xdr.md, section 7, point 2). For a call's outcome,
   the driver's settled outcome decides (#71, its 5.4, point 4), also
   where the machine returned another one; the table's last two rows give
   its error. For an optional kind call these are call verdicts.
   The mount settles the page and link under its 5.10, point 2.

   | Kind | When | Contract error (C46) |
   |---|---|---|
   | `ReplyInvalid` | the XDR decode failed (xdr.md, section 7), or a check in 5.4 gives this error, or a refusal of section 13, Q1, rows 3, 5, 6 and 7, while they are narrowed | the generic failure (Q11) |
   | `UnknownFileType` | 5.4, point 3 | `not supported` |
   | `FetchLengthMismatch` | 5.4, point 9: the count exceeds the call's data cap, disagrees with the fetch status and range, or the read fails a planned or agreed length check | the generic failure (Q11) |
   | `FetchObjectMismatch` | 5.4, point 9: the reply's file type differs from the planned kind, mount text differs in execute class or version, replies in a whole-object assembly differ in version or length, or an exact range or read proof differs from the planning length or version | `stale` |
   | `BadLength` | 5.4, point 9 applies the [directory format's length check](directory-format.md#54-decoding) (5.4, point 2) to the planning and reply lengths | the generic failure (Q11) |
   | `SymlinkTooLong` | 5.4, point 9: a link over `fs.symlink.target_max` | `not supported` |
   | `RangeNotSupported` | 5.5, point 2: a 32-bit fetch ending at 2³¹ or beyond (5.8, F1); a 64-bit fetch outside the scope of section 13, Q1, row 7; a file id whose volume id is 2³¹ or more (Q1, row 6) | `not supported` |
   | `NameInvalid` | 5.5, point 2: a volume name that cannot be sent | `not found` |
   | `BulkCountMismatch` | 5.4, point 10 | 5.8, F3 for status-bearing uses |
   | `VlEntryMismatch` | 5.4, point 12 | the generic failure (Q11) |
   | `Offline` | 5.4, point 11, and section 13, Q1, row 4 | `offline` |
   | `RequestInvalid` | 5.5, point 2 | the generic failure (Q11); a fault in IronAFS, counted and logged |
   | `Aborted` with a code | the Rx outcome; 5.9 classifies it | per 5.9 |
   | every other settled outcome | the driver's cause (#71, its 5.4, point 2); [rx.md](rx.md), section 7 gives the machine's outcomes, including `ReplyTooLarge` for a reply above the call's Rx reply limit (5.2) | `stale` for `NotSent(SocketGap)`, `timed out` for `NotSent(Deadline)`, `NoReply(Deadline)` and `NoReply(PeerLost)`; `unreachable` for `NotSent(Unreachable)`; `interrupted` for `Cancelled`; for `Closed`, the result C16 gives a fenced request; `Protocol` for `NoReply(ReplyTooLarge)` ([vfs-contract.md](vfs-contract.md), 5.12, point 7); the generic failure for the rest |

2. **The reads that fail without a call** `[OWN]` return `BadLength`
   when a directory's planning length fails the directory format's
   length check (5.4, point 9), `SymlinkTooLong` when the planning record
   already shows it, `ReplyInvalid` when a symbolic link's planning
   length is 0 or the mount-text planning extent is invalid (5.4, point 9),
   `RangeNotSupported` or `NameInvalid`, with
   the contract errors in the table.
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
| Exhausting memory with large lists, names or data | per-message reply caps enforced by Rx before storing excess payload, field caps and memory budgets (5.2). A fetch count above the call's data cap fails before slicing or allocating for the data (5.4) |
| Growing the variant memo table with failures from many addresses | per-context and total caps with least-recently-used eviction. Only the failures in 5.6, point 2 set a memo, and eviction allows another try (5.2) |
| Fanning out `vl.get_addrs` calls from one entry | `vl.get_addrs.per_lookup_max` (5.2; 5.4, point 11) |
| An object that grows between status and fetch, or a reply of another kind | caps and kind checked again on the reply's own record. Exact ranges and proof replies must agree with planning length and version. Whole reads require exact length coverage (5.4, point 9) |
| Server text with terminal escapes | volume status strings shown only escaped, never parsed (5.4, point 14) |
| Widening a user's rights with extra mask bits | unknown bits grant nothing (5.7, point 3); grants only from the caller's own record (5.7, point 6); only the bits of 5.7, point 2 |
| Using one user's reply for another | grants bind the context and generation (5.7, point 8; C22, point 4); variant memos are per context (5.6, point 2) |
| Mode bits that seem to allow more | mode bits only narrow (5.7, point 5) |
| A partial or oversized fetch served as the whole file or directory | the count is held to the data cap of its call (5.4, first paragraph), and the whole read to both the planned length and the length in the reply's own status (5.4, point 9) |
| A bulk reply with misaligned or missing items | count check; any rejected item discards the whole reply (5.4, point 10); complete clean misalignment is invisible. For status-bearing uses see 5.8, F3; for kinds see first-read-only-mount.md, 5.9 |
| A VL reply naming another volume, or steering to loopback, link-local, multicast or reserved addresses | 5.4, points 11 and 12 |
| A forged "unknown procedure" abort forcing the 32-bit fetch | the fallback keeps the same guarantees inside its range (5.8, F1); the effect is one context, one server, files of 2 GiB and more, for at most `fs.variant_memo_ttl` |
| A forged abort code used to make the client drop state or mark a server down | 5.9's preamble and ADR 0006, decision 1, point 5 |
| A forged VL entry or status over the null class steering a read to a hostile server, or changing data | not stopped in M2a: that is the null class's residual (N5; O23; A13). Nothing from it is cached (C20) or reaches an authenticated path (C19) |
| A data version that goes backwards to replay old bytes | never assumed monotonic; equality only; C25, point 4 handles a lower version (5.4, point 5) |
| Crashing the daemon | no panics, checked arithmetic (section 6); the fuzz targets (10.4) |

For exact ranges and the read proof the client trusts the following
properties of the qualified server release (Q3a):

- **Offset fidelity.** Whole pieces used offset 0 for small files and
  piece-aligned starts for larger ones, with the client slicing the
  returned piece. Exact requests trust the server to use the supplied
  offset without ignoring it or rounding it to a boundary. The reply
  echoes neither offset nor w7. A wrong slice of the correct length
  can pass framing, status and count checks. Offset 0 still requires
  no nonzero addressing. For a shifted start that produces an
  inconsistent count, the count check still refuses the reply.
- **End of file.** A whole-piece request past the planned tail consumed a
  short count as a second sign of EOF. Exact calls stop at the planning
  extent, so the reply's own status and count can agree even if bytes
  continue past the reported end. The one-octet proof can corroborate
  emptiness with a short count on an empty file.
- **Authorization on these request forms.** Each server-backed OPEN
  and READ requires fresh status and a successful data call for that
  caller. A refusal of either refuses the operation. Whether any
  server gives status and answers (0, 1) or a nonempty exact range
  to a caller without read permission is MISSING (Q3a). The client
  discards the proof payload,
  which can contain at most one octet. Delivering any file bytes
  requires another data call with its own fresh status (5.7, point 7).

Use black-box observations with independently known bytes and policy
for each qualified release. The null class gives the path power to
forge a count-consistent reply with any data.

## 9. How the invariants are kept

| Invariant (section 1) | Kept by | Test that fails if it is broken |
|---|---|---|
| Constraint 4 | 5.2; 5.4; 5.6, point 2; section 6; section 7, point 4 | fuzz targets (10.4); reject corpus (10.3); C5 (10.5) |
| C6, points 1 and 4 | every point labelled. Section 13, Q1 lists the layouts that the observations in 12.1 open | review of this specification (section 14); no codec for a MISSING layout merges (README, "Labelling claims", point 4) |
| C22, point 1 | 5.4, point 10; 5.7, points 4 and 6 | G3, G4 (10.5) |
| C22, point 2 | 5.7, point 7 | G6 (10.5) |
| ADR 0016, point 1: no page of names without a grant | 5.7, point 7 | G6 (10.5) |
| C22, point 3 | 5.4, point 7; 5.7, point 6 | G5 (10.5) |
| C46, point 3 | 5.9 | E1, E2 (10.5) |
| C46, point 4 | 5.4, points 9 and 10; 5.9; section 7, point 3 | R8, R9, R10 (10.3); E3 (10.5) |
| N5, points 2 and 3 | 5.6, point 2; 5.8 | C1, C3 (10.5) |
| N20, points 1 to 5 | 5.8 | C1 to C4 (10.5) |
| N28, points 1 and 2 | 5.7, preamble | `cargo xtask check-grants`: only the evaluator's module and the codecs name the raw masks' type and the evaluator |
| N28, point 3 | 5.7, point 3 | `unknown_bits_grant_nothing` (G1) |
| N28, point 4 | 5.7, point 5 | G2 (10.5) |
| N31, points 1 to 3 | section 12. The observations in 12.1 do not replace the fixtures Q1 requires | review; each fixture's provenance row (10.1) |
| N38, points 1 to 3 | 5.1.3; 5.4, points 4 and 5 | R11 (10.3), the attribute cases in 10.1 and the type checks of the compiler |
| O40, point 1 | 5.8, F1 | C1, C2 (10.5); the 2 GiB and 4 GiB boundary reads in the simulator (#96) |
| A8 | 5.8, F2 and F3 | C3 (10.5); Q5's capture |
| ADR 0006, decision 1, point 5 | 5.6, points 2 and 3; 5.9 | E2 (10.5) |

## 10. Tests

Paths: `crates/ironafs-proto/tests/it/vl.rs`, `crates/ironafs-proto/tests/it/fs.rs`,
`crates/ironafs-proto/src/grants/tests.rs`; fixtures under
`crates/ironafs-proto/tests/fixtures/vl/` and `.../fs/` (coding standards
rule 15).

### 10.1 Golden vectors

For each open layout, add request and reply fixtures reduced to what
the test needs, with synthetic names, ids and data, each with its fixture provenance (venue, server
release, date, scenario id) and a `docs/provenance.md` row if needed
([README](README.md), "Test vectors and fuzz targets", point 1). Each
vector varies one input from a known baseline (Q1).

For each clock-sequence and node octet, check the words by hand from
5.1.3, point 6. For octets 0, 127, 128 and 255 the request words are
0, 127, 128 and 255. The reply words are 0, 127, −128 and −1. Each
pair denotes the same octet.

Using a valid status fixture, exercise the listing and fresh-read
rules with these synthetic variations:

- w9 of `0o4755` and `0o7755` each supplies permissions `0o0755`.
- An owner word of `0x80000000` or an unmapped group uses the
  respective reserved display id. Both attributes remain available.
- Unequal w7 and w8 still allow attributes from a successful status
  call. A needed directory or data fetch goes to the server in the
  caller's context without a grant from those words (5.7, point 7).

### 10.2 Round-trip properties

Once the layouts are known: every request IronAFS encodes decodes, with a
test decoder written from this specification, to the values given (P1);
every accepted reply re-encodes, with a test encoder, to the bytes
received (P2, xdr.md, 5.4, point 8). For UUIDs the test decoder uses
the request form and the test encoder uses the reply form. Sending a
reply's UUID in `vl.get_addrs` preserves all 16 octets (5.1.3, point 6).
For a VL entry, exclude the words ignored by 5.4, point 11 from the
byte comparison and check that varying them preserves the decoded
result (S1).

### 10.3 Reject corpus

Each case is a reply or request that must fail, with the kind and the
section. The layout-dependent bytes are built from the fixtures once
they exist; the rules are fixed now. The bulk fallback results below
are for status-bearing uses. For listing kinds see first-read-only-mount.md,
section 7.

| Case | Input | Expected | Section |
|---|---|---|---|
| R1 | a reply one byte over its Rx cap, including a 4,097-octet reply to a directory fetch planned at 2,048 octets | Rx `ReplyTooLarge`; excess payload is not stored and nothing is decoded | 5.2; 5.4, point 1 |
| R2 | a reply with trailing bytes; a fetch reply whose first word is 1 and whose count is above the data cap | `ReplyInvalid` | 5.4, first paragraph and point 2 |
| R3 | a status record with an unknown file type | `UnknownFileType` | 5.4, point 3 |
| R4 | a VL entry with no zero word in w0 through w64, or a name word above 127 before the first zero | `ReplyInvalid` | 5.4, point 11 |
| R5 | a VL entry for a different name, or without the id asked | `VlEntryMismatch` | 5.4, point 12 |
| R6 | once Q8 names the bits, an otherwise eligible site at 0.0.0.1, 127.0.0.1, 169.254.1.1, 224.0.0.1, 240.0.0.1 or 255.255.255.255 (with the VL servers not at loopback) | the site unusable; no call to it | 5.4, point 11 |
| R7 | a reply UUID with a clock-sequence or node word of −129, 128, 255 or 256, or a 16-bit time field of 65 536 | `ReplyInvalid` | 5.1.3, point 6 and 5.4, point 13 |
| R8 | a fetch reply within the Rx limit with one byte more data than the call's data cap, such as a count of 2,049 for a directory planned at 2,048 | `FetchLengthMismatch` | 5.4, point 9 |
| R9 | a fetch reply one byte short of what its own status implies, a planned 262,144-octet whole-file read whose reply has that count but a status length of 262,145, or a whole-object read whose reply count and status length agree but fall short of the plan | `FetchLengthMismatch`; no bytes served and no call to the directory decoder | 5.4, point 9 |
| R10 | a bulk reply with one item fewer, or more, than asked | `BulkCountMismatch`; per-file calls | 5.4, point 10 |
| R11 | a size or version needed from a status record with w3 at or above 2³¹ or any of w16 through w20 nonzero | `ReplyInvalid`; the operation needing the size or version fails | 5.4, point 5; Q1, row 6 |
| R13 | a request: a 65-byte volume name (`NameInvalid`); a volume id of 0, an empty or 33-item bulk list, a fetch asking for 0 bytes, or a 32-bit fetch asking for over 1 MiB (`RequestInvalid`); a 32-bit fetch ending at 2³¹ or a directory fetch with w7 = 2,048 (`RangeNotSupported`) | refused before sending | 5.5, point 2; Q1, row 7 |
| R14 | a symbolic link whose planning status length is 4 097 | `SymlinkTooLong`; no fetch sent | 5.4, point 9 |
| R15 | a link planned at 4,096 bytes with a reply count and status length of 4,097 | `FetchLengthMismatch` at the data cap check; nothing served | 5.4, point 9 |
| R16 | a fetch planned for a 2,048-octet link whose reply's count and status length are both 2,048 but whose status kind is directory | `FetchObjectMismatch` | 5.4, point 9 |
| R17 | a link planned at 10 bytes whose reply has a count and status length of 5 | `FetchLengthMismatch`; only one fetch and no prefix served | 5.4, point 9 |
| R18 | a bulk reply with the right counts and one item of unknown file type | the whole reply discarded; per-file calls | 5.4, point 10 |
| R19 | a volume status reply with a negative count, a count whose bytes overflow, a string holding NUL, or another volume's id | the count unusable and the answer failed, or `ReplyInvalid` | 5.4, point 14 |
| R20 | once Q8 names the bits, a VL entry with 9 candidate sites of the version asked, each naming a different server identity | 8 `vl.get_addrs` calls; the ninth site unusable. Two candidate sites naming one identity: one call | 5.4, point 11 |

### 10.4 Fuzz targets

In the top-level `fuzz/` crate, `ironafs-proto_vl_decode` checks lookup,
address replies and resolution for both versions. `ironafs-proto_fs_decode`
checks status and 64-bit fetch replies, display fields, rights and file
assembly. Both compare accepted values and error kinds with test
references, check round trips and exercise caps without panics. The
memory budget still applies, and a bulk reply must have the count asked
when its decoder is enabled.
The evaluator's in-crate property tests under
`crates/ironafs-proto/src/grants/tests.rs` vary masks, modes and object
kinds and assert G1 and G2. The evaluator stays confined to its module
and the codecs.

### 10.5 Acceptance cases

The grant cases run on the evaluator alone, the site case on the VL
decoder and site selection, and the others in the simulator (#96).

- **S1 site flags.** Exercise each combination in 5.4, point 11
  against both requested versions. An unknown combination, a zero id
  for the selected version, or a site that cannot be resolved is
  unusable. Keep the raw flag words. Do not resolve an excluded site.
  With no usable site the lookup fails with
  `offline` (5.4, point 11).

  For lookup by name, vary words after the first zero in w0 through w64
  and words in unused site rows. The result is independent of those
  words. For a read/write lookup with a valid w248, set w249 and w250 at
  or above 2³¹. The lookup still succeeds. A selected id at or above
  2³¹ gives `ReplyInvalid`.

- **G1 `unknown_bits_grant_nothing`.** For every mask m and every bit b
  not in the known table, and every mode and type: the output for
  `m | b` equals the output for `m & !b`, for every mask operation
  (granted, denied or undecided). (N28, point 3.)
- **G2 mode narrows only.** For every mask, type and mode: the grant
  (the set of granted operations) with any mode is a subset of the grant
  with mode 0o7777. A file with the owner read bit clear gets neither
  `read` nor `execute`. A directory's whole output (granted, denied and
  undecided) does not depend on mode. For Q1, row 8, `read`, `execute`
  and `read_link` stay undecided even with both masks 9 and mode
  `0o000` or `0o777`. (N28, point 4.)
- **G3 per item.** A bulk reply that passes, where item 1 grants `read`
  and item 2 does not: file 1 gets its grant, file 2 none. A bulk reply
  where item 2 is rejected: neither file gets a grant from it, and both
  are asked again alone. (C22, point 1; 5.4, point 10.)
- **G4 own context.** Two contexts list one directory; only the context
  whose status reply carried the mask holds the grant. (C22, point 1.)
- **G5 no inference from the directory.** A directory whose record
  grants `l` and `r`, and a file in it whose own record lacks `r`: the
  file gets no `read`. (C22, point 3.)
- **G6 the fetch decides.** With the needed mask or mode rule undecided,
  a read, a link read and a listing each send a fresh fetch and cache
  nothing. A content read and a link read deliver what the server returned to
  that caller, once. The listing is delivered only if the fetch's own status
  grants `read_directory`; if that leaves it undecided too, the page is
  refused with `Access`, and so is the empty last page (5.7, point 7; ADR
  0016, point 1). On a directory, the evaluator's `search` decision agrees
  with `lookup`: agreed masks with `l` grant, agreed masks without `l`
  deny, and unequal masks leave it undecided. An undecided search gives
  `Access` on the mount. File `execute` stays undecided. Also exercise
  `read_link` with equal masks containing only `l`, and a file read with
  planning length zero. Each sends the reader's own data fetch and returns
  any refusal from it. A whole-file read
  at planning length zero has w7 of 262,144 and a data cap of zero. The
  read proof for OPEN or an empty range sends (0, 1) with a data cap of
  1, including at planning length zero. (C22, point 2; 5.1.4, point 6.)
- **Fetch request lengths.** A directory planned at 2,048 octets and a
  link planned at 5 octets each send one request at offset 0 with w7
  of 999,999,999 and 262,144 respectively. The data caps and the
  accepted counts are 2,048 and 5. For regular-file planning lengths
  of 40, 262,145 and 1,500,001 octets in a whole-file read, every
  request asks for 262,144 octets, including the last. The last data
  caps and counts are 40, 1 and 189,281 octets respectively when the
  files are unchanged (5.1.4, point 6).
- **Exact regular-file ranges** `[OWN]`. With a file of length
  524,293, a READ at offset 17 of
  length 1 asks for (17, 1), an 8 KiB READ at offset 8,192 for
  (8,192, 8,192), and a READ at offset 262,143 of length 2 for
  (262,143, 2). A READ from 524,290 of length 8,192 asks for
  (524,290, 3). At 524,293 or beyond, or for length 0, ask for
  (0, 1) and finish with no data only after that call passes. OPEN
  uses the same proof. An empty file returns count 0 in a 128-octet
  frame or the call's refusal.
  A proof with unchanged nonempty status and count 0 gives `Protocol`
  and retires the connection. A proof with unchanged length 0,
  count 0 and a changed version gives `Stale` and keeps the connection.
  A version or length change, unqualified status, malformed frame,
  excessive count or refusal serves no bytes (5.4, point 9).
- **C1 64-bit default.** A server that answers `fs.fetch_data64` is
  never sent `fs.fetch_data`. (O40, point 1.)
- **C2 32-bit fallback.** A server that answers `fs.fetch_data64` with
  code −455: a read below 2³¹ uses `fs.fetch_data`; a read at 2³¹ and at
  2³² fails with `not supported`; after `fs.variant_memo_ttl` the 64-bit
  call is tried again; another context still tries the 64-bit call
  first; the same server's inline bulk call is still tried first (the
  memo is per entry). (N20; O40, point 1.)
- **C3 bulk fallbacks for status-bearing uses (F2 and F3).** A
  server that answers the inline bulk call with −455 gets the bulk call; one that answers both with −455 gets one
  status call per file; one that returns a short bulk list, an
  undecodable one or one with a rejected item gets one status call per
  file; one that answers the bulk call with 103 gets no per-file calls,
  and the listing follows R9. (A8; N20.)
- **C5 record bounds.** −455 aborts from 2 000 distinct server addresses
  in one context leave at most `fs.variant_memo.per_context_max` records,
  and from many contexts at most `fs.variant_memo.total_max`. Mix
  fallback memos and kind-call records from silence or malformed replies
  under each bound. A matched kind abort adds no record. The fallback
  memo and kind-call record for the same server remain distinct.
  A decoded reply to the preferred fallback procedure deletes its
  fallback memo. (Constraint 4.)
- **C4 no fallback for the VL lookups.** A VL server answering −455 to
  `vl.get_entry_by_name` fails the lookup with `not supported`; no other
  lookup is sent. (N20, point 2.)
- **E1 classified by service.** Code 103 from a fileserver asks the VL
  service again; code 103 from a VL server is R23's generic failure.
  (C46, point 3.)
- **E2 an abort acts narrowly.** Code 111 on one context's fetch makes
  that context ask the VL service again; the cached entry stays until a
  valid VL reply replaces it, and another context's calls to that server
  are unchanged. Repeat with a null reply and with changed context,
  credential generation or protection profile: none shares the query.
  Delay a by-name result past a newer accepted by-id result. With two
  sites and unchanged VL evidence only an uncached lookup may try the
  alternate. A handle stays at its original site, and an alternate
  result cannot mint an open there (volume-incarnation.md, 5.6, point 7).
- **E3 failure never looks like success.** Code 102 on a fetch of an open
  file fails the read with `stale`; it never returns zero bytes. (C46,
  point 4.)

### 10.6 Gaps

- Fixtures for waiting claims follow section 13, Q1. S1's other
  flag combinations await Q8.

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
| B4 | OBSERVED | The stage A campaign of 2026-12-08, run `P20261208T150938Z-c5e368826004`, the first campaign of [rx.md](rx.md), 12.1; its layouts as a program read them on 2026-12-24 ([record](../reviews/2026-12-25-65-read-gates.md)) | 5.1, 5.4, 12.1, 12.2, 13 |
| B5 | OBSERVED | The stage A campaign of 2026-12-12, run `P20261212T115248Z-485b3400dc54`, the second campaign of [rx.md](rx.md), 12.1, read the same way (the same record) | 5.1, 5.4, 12.1, 12.2, 13 |
| B6 | OBSERVED | The stock client's volume and file results on 2026-12-26 UTC, with the count and word comparisons reduced from the same recordings | 5.1, 12.1, 12.2, 13 |
| B7 | OBSERVED | Server replies to the project's reader in the repeat of recording 001, in the same lab on 2026-12-26 UTC ([Rx SR2](rx.md#121-observed-behaviour), L19 below) | 5.1, 12.1, 12.2, 13 |
| B8 | OBSERVED | #80, 2026-12-27, isolated lab comparison of links and mount points (12.1) | 5.7, 12.1, 13 |
| B9 | OBSERVED | #592 and #593, 2026-12-28, isolated lab mount `mount-read-1`, scenario `read` (12.1) | 5.1.4, 5.7, 12.1, 12.2, 13 |
| B10 | OBSERVED | [#613 lab run](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md) on 2026-12-28 (12.1) | 5.1.4, 12.2, 13 |
| B11 | OBSERVED | Maintainer's [observe-1 lab record](../reviews/2026-12-28-observe-1.md), 2026-12-28, reduced inline bulk status replies (12.1 below) | 5.1.1, 5.1.4, 5.4, 12.1, 12.2, 13 |
| C | DECISION | [Claim record](../reviews/2026-11-20-adr-0004-claims.md) rows `[DES-011]`, `[DES-052]`, `[DES-055]`, `[DES-057]`, `[DES-058]`, `[DES-076]`, `[ADR-008]`, `[ADR-017]`, re-read against their sources on 2026-11-21, except `[DES-058]` (section 12.2) | 5 |
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md): constraint 4; A8, A13; C6, C7, C11, C16, C19, C20, C22, C23, C25, C33, C37, C38, C46 ([part 1](../adr/0004-architecture-1-core.md)); O23, O40, O50 ([part 3](../adr/0004-architecture-3-operations.md)); N5, N6, N19 points 1 to 3, N20, N27, N28, N29, N31, N38 ([part 4](../adr/0004-architecture-4-negotiation.md)) | 1, 2, 5, 8, 9, 11 |
| D2 | DECISION | [ADR 0006](../adr/0006-rx-unprotected-packets.md), decision 1, points 5 and 6 | 1, 5.6, 5.9, 8 |
| D3 | DECISION | [rx.md](rx.md) and [xdr.md](xdr.md) | 4, 5, 7 |
| D5 | DECISION | [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 to 3 | 1, 5.6, 5.7, 9, 10.5, 13 |
| D4 | DECISION | [ADR 0001](../adr/0001-licence-and-dont-copy.md), "Don't copy"; [coding standards](../coding-standards.md), rules 1 to 3, 8, 15 and 20 | 5.4, 6, 7, 10, 12 |
| D6 | DECISION | [first-read-only-mount.md](first-read-only-mount.md), 5.2, 5.6 and 5.8 | 5.4, 12.1, 13 |
| D7 | DECISION | [directory-format.md](directory-format.md), 5.4 and 12.1 | 5.4, 12.1, 13 |
| D8 | DECISION | [callbacks.md](callbacks.md), 5.1.1, 5.5 and Q1; [volume-incarnation.md](volume-incarnation.md), 5.1.1 | 5, 12.1, 13 |
| D9 | DECISION | [wire-time.md](wire-time.md), 5.1.1 and 5.3; [vfs-contract.md](vfs-contract.md), 5.7 and 5.12; [fuse-codec.md](fuse-codec.md), 5.5 | 5, 7, 13 |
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
meanings remain UNVERIFIED. B1 gives no
verified release number, client system or capture tool for the earlier
readings. So B1 is no fixture
under README, rule 14, and nothing is coded from it.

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

Their limits are the two records' own. The records mark the release and
the tools MISSING. The sessions' own logs, kept in the private campaign
record, hold most of it; INSPECTED on 2026-12-24 by fixed patterns, and
shown by neither record. In both runs of B2 the file server called, and
in all three of B3 both file servers, ran OpenAFS 1.8.16.1-1 (Debian
package). In all five the capture tool was tcpdump 4.99.6 with libpcap
1.10.6, and the client's kernel was 7.1.8+deb14-amd64. MISSING: the
version of the client's distribution in all five, and the release of the
volume location server in the three of B3. B3's checker had not passed
its last review, and the maintainer ruled that its result counts. One
file server release, one client address, no loss reported, the null
class. While anything here is MISSING, these runs are no fixture under
README, rule 14, and nothing is coded from a fact that rests on them.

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

**B4 and B5 (EXECUTED recordings, read on 2026-12-24).** These are the
two stage A campaigns of [rx.md](rx.md), 12.1, which records their
venue, releases, capture tool, windows and limits. The stock client ran
as a black box against one database server and two fileservers. The
releases are those of the signed records: no log of either run prints a
version line.

The known values are the lab's own logs of each run: its volume listing
(each volume's ids, its sites and their kinds), the name, size and
SHA-256 of every file it made, and the client's long listing (each
file's mode, link count, owner, group and minute). B4 had three volumes,
each with a read/write version and a released read-only version, over
two fileservers. B5 had those and a fourth with a read/write version
only, reached through a mount object the lab made as a read/write mount.

A program read the recordings with Python's standard library and no
protocol analyser. It joined each call's request and reply from the DATA
packets under the header of [rx.md](rx.md), 5.1, and printed reduced
tables: each call's lengths, and the words under study with their
offsets. A model wrote the program and read those tables. No model read
a recording, and file contents were compared by digest only. The same
program read the recordings of the five prototype sessions (B2, B3) for
what L3 and L4 take from them. The recordings, the program and its
tables are kept in the private campaign record, outside this repository.

Both capture sides gave the same request and reply bytes for every call
of all nine windows. All 292 calls were complete in both directions, and
no abort was recorded. "C" marks the client-facing side, and a number is
the one-based pcap record index of the call's first packet. Offsets are
decimal, from the start of the call's request or reply bytes. A word is
four octets, most significant first; w*N* is the word at offset 4*N*.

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

   The controller's reduction of the site order covers every complete
   procedure 527 reply in the earlier campaigns and B6's stock-client
   recordings. It counts eight sightings of 262-word replies with the
   three site flags 0x14, 0x12, 0x12 in that order. A reply can be
   counted at both capture ends.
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
    after the `%` object, its read/write id. See [the first mount's kind
    rule](first-read-only-mount.md#58-operations) for classification (#80).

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

**B6 (EXECUTED).** On 2026-12-26 UTC (2026-12-25 local), the closed lab
used three Debian 13 amd64 machines and synthetic cell data. The
server and stock client used OpenAFS 1.8.16.1-1 packages. Tcpdump
4.99.5-2 recorded both ends. No capture dropped a packet and all digests were checked.

1. **L12. Names and sites (002).** Lookups used 9, 10 and 11 octets.
   The seven entries below are in recording order; ids are in wire
   order. Masks and flag words are given as whole values.

   | Case | Packet | Volume ids | Site flags | Entry mask |
   |---|---:|---|---|---|
   | No read-only site | 52 | 0x20000006, 0x20000007, 0x20000008 | 0x14 | 0x1000 |
   | Site added | 72 | 0x20000009, 0x2000000a, 0x2000000b | 0x14, 0x32 | 0x1000 |
   | Released | 92 | 0x2000000c, 0x2000000d, 0x2000000e | 0x14, 0x12 | 0x3000 |
   | Read/write changed after release | 128 | 0x2000000f, 0x20000010, 0x20000011 | 0x14, 0x12 | 0x3000 |
   | Released again | 148 | 0x20000012, 0x20000013, 0x20000014 | 0x14, 0x12 | 0x3000 |
   | Re-created | 168 | 0x20000015, 0x20000016, 0x20000017 | 0x14 | 0x1000 |
   | Offline | 235 | 0x2000001e, 0x2000001f, 0x20000020 | 0x14 | 0x1000 |

2. **L13. Identifiers (003).** The 25-page directory had 1500 entries.
   Both entry words, read most significant octet first, matched the
   logged vnode and uniquifier in all 1500, including identifiers
   above 255 ([directory-format.md](directory-format.md), 12.1, P9).
   The table records one status item for such an identifier.
3. **L14. Data and versions (004).** Nine reads have digests: lengths
   41, 42, 43 and 1,500,001 at version 1; three lengths of 40 at
   versions 1, 2 and 3; and the two 40-octet reads of the same name,
   read-only at version 1 and read/write at version 2, with different
   contents. Procedure 65537 asked for 262,144 octets at offset 0
   for each of the 40-, 41-, 42- and 43-octet cases below. The
   1,500,001-octet file used the same request length six times:

   | Case | Offset | Count | Reply octets |
   |---|---:|---:|---:|
   | `once` | 0 | 40 | 168 |
   | `len41` | 0 | 41 | 169 |
   | `len42` | 0 | 42 | 170 |
   | `len43` | 0 | 43 | 171 |
   | `big` | 0, 262,144, 524,288, 786,432 and 1,048,576 | 262,144 each | 262,272 each |
   | `big`, final fetch | 1,310,720 | 189,281 | 189,409 |

   The counts sum to 1,500,001 for `big`. The version in the read
   summary is 1. The reduction gives no per-reply versions for this
   file; L7 and L10 give same-version multi-fetch reads.
4. **L15. Links (004).** Three ordinary symbolic links had kind 3
   and target lengths 5, 40 and 200 octets, with digests. For the
   5- and 40-octet counts, procedure 65537 asked for 262,144 octets
   at offset 0 and returned 133 and 168 reply octets respectively.
5. **L16. Metadata (004).** The listing exited 0. The table has 15
   regular-file records (kind 1, lengths 40, 41, 42, 43 and 1,500,001,
   versions 1 to 3) and 3 link records (kind 3, lengths as in L15,
   version 0). Regular files had modes 384, 416, 292 and 493
   (0600, 0640, 0444 and 0755 octal); the links had 493. The owner
   was 1 except in one record, 1001, and the group was 0 except in
   one, 1002. The link count was 1 except in one file, 2. Both
   modification times were 1798257913 except for one client time
   of 981173106. Both rights masks were 9 in all these records.

   The **unmatched mode record** is `lab.files/m4755` in window 004.
   The server's inline bulk status reply (65536) kept and sent
   `0o4755` in w9. The volume log shows `0o0755`, a difference of
   `0o4000`. The maintainer's correction records `0o0755` in the stock
   client display on both machines. This is one file on one release.
   Whether a client setting governs the display is open.
   [Campaign evidence](../reviews/2026-12-25-65-read-gates.md#round-3)

   In procedure 65536, the varied values were 1001 at w6 (owner),
   1002 at w15 (group), 2 at w2 (two status items for the file with
   two links), 981173106 at w13 (client modification time set to
   2001-02-03T04:05:06Z), and 416, 292 and 493 at w9 (the three
   changed ordinary modes). The unmatched mode record adds
   `0o4755` at w9.
   Comparing with the logged values wherever the reducer had a
   corresponding fact gave:

   | Procedure | Length w3, link count w2, owner w6, client modification time w13, group w15 (matches per word) | Mode w9 |
   |---|---:|---|
   | 132 | 27 of 27 | 27 of 27 |
   | 65536 | 37 of 37 | 36 of 37 exact; `lab.files/m4755` differs by `0o4000` |
   | 65537 | 38 of 38 | 38 of 38 |

   Each of w16 through w20 was zero in all 144 status records in the
   supplemental reduction, section 4. Their roles remain unknown.
   [Campaign evidence](../reviews/2026-12-25-65-read-gates.md#round-3)

6. **L17. Rights and refusals (002–004).** Both status masks were
   0 with no rights, and 1, 2, 4, 8, 16, 32 and 64 in the respective
   single-right cases `r`, `w`, `i`, `l`, `d`, `k` and `a`.
   Both were 9 with `r` and `l` together. With mask 9, listing and
   reading exited 0; with mask 8, listing exited 0 and reading
   exited 1 with abort 49733388. In the other seven cases including
   mask 0, listing exited 2 and reading exited 1, both refused
   locally. A missing volume gave abort 363524 and an offline volume
   gave 106. The public seeded directory listed (exit 0), with two
   file digests; the private one was refused locally. A local refusal
   sent no request that the server refused.

   Section 2 of the supplemental reduction locates the paired masks at
   w7 and w8 in window 004. The link records in that window all have
   the pair 9, 9. B8 compares link access under separate rights. The
   reduction leaves mask order unresolved.
   [Campaign evidence](../reviews/2026-12-25-65-read-gates.md#round-3)
7. **L18. Directory fetches (003).** Procedure 65537 asked for
   999,999,999 octets at offset 0 for each of the six directory
   objects in [directory-format.md](directory-format.md), 12.1, P9.
   Each returned its whole length in one fetch: 2,048 for each
   one-page object, and 4,096, 6,144 and 51,200 for the others.

**B7 (EXECUTED).** The repeat of recording 001 used the same lab and
server release as B6, with the project's reader. The client and server
recordings agree. [Completed reads (Rx SR2)](rx.md#121-observed-behaviour)

1. **L19. Fetches (repeat 001).** Three procedure 65537 calls completed
   without an abort. All requests were 32 octets, with w4 and w6 zero
   and offset 0. The replies had the following counts, lengths and
   status kind words.

   | Object | w7 | Reply count | Reply octets | Kind word |
   |---|---:|---:|---:|---:|
   | Directory | 999,999,999 | 2,048 | 2,176 | 2 |
   | 40-octet regular file | 262,144 | 40 | 168 | 1 |
   | 65,536-octet regular file | 262,144 | 65,536 | 65,664 | 1 |

#### B8 (EXECUTED)

On 2026-12-27, #80 compared anonymous access to nine entries in the
isolated lab, each in its own directory. The standard client and the one
server that answered both ran the OpenAFS 1.8.16.1-1 packages on Debian
13 amd64 with kernel 6.12.122+deb13-amd64. Tcpdump 4.99.5-2 recorded
both ends. No capture dropped a packet and all digests were checked. The
lab's second server saw no packet. Each entry was examined with an empty
cache in three rights windows: read and lookup together, lookup alone,
and read alone. The session table compares `lstat` and attempts to enter
the entries with the wire kind, mode, target fetch and volume lookup.

| Entries | Wire status | Client result with read and lookup, or lookup alone |
|---|---|---|
| Three mount points, created with umasks `000`, `022` and `077` | kind 3, mode `0644` | Fetched the text before answering `lstat`; then looked up the volume. The entries appeared as directories and could be entered. |
| Four symbolic links with exactly a mount point's text, created with umasks `000`, `022`, `077` and `133` | kind 3, mode `0644` | The same fetch, volume lookup and directory result. |
| One link to an ordinary path of the same length as a mount point's text and one with mount-point text without the final dot | kind 3, mode `0755` | The entries appeared as links. The client answered `lstat` without fetching the text. `readlink` fetched each target and returned its bytes verbatim, with both rights and with lookup alone. |

The first two windows agreed. With read alone, every access to an entry
was refused, including listing the entry's directory by name. The client
refused after fetching the status of the entry's directory, before
asking the server for the entry or its text. Only `0644` and `0755`
occurred.

#### B9 (EXECUTED)

On 2026-12-28, the approved isolated lab mount recording `mount-read-1`
ran scenario `read` for #592 and #593. Both servers and the machine of
the mount ran Debian 13 amd64 with kernel 6.12.122+deb13-amd64, and both
servers the OpenAFS 1.8.16.1-1 packages. The mount program was built from
`320c4958aeffcf58366b208f91a2a8218d084cb7`. Its executable SHA-256 was
`53833497e9795f01a214cbb1152254c797d58c35ec2931531604d110d42951ad`.
Tcpdump 4.99.5-2 recorded both sides of the cut. The maintainer keeps the
evidence archive, SHA-256
`121e62082791928e327c27dc443625f8a3ae9d109054cd0ae6a9fc49a699c792`.
The date, the versions, the capture counts and how the files were made
come from its logs, the build facts from the build's record, and the rest
from the table made from the archive.
The run exited 0. Before the mount started, the large file and three
links had been made through the standard client on the first server, open
to everyone. The listing showed exactly the 6 expected names
`large.bin`, `link.file`, `link.long`, `link.none`, `p64k.bin` and `small.txt`.

| Entry | Reported type | Octets | Mode | Link count | Target returned |
|---|---|---:|---:|---:|---|
| `large.bin` | regular file | 4,500,011 | `600` | 1 | — |
| `link.file` | symbolic link | 9 | `755` | 1 | `small.txt` |
| `link.none` | symbolic link | 12 | `755` | 1 | `no-such-name` |
| `link.long` | symbolic link | 200 | `755` | 1 | `0001/0002/0003/0004/0005/0006/0007/0008/0009/0010/0011/0012/0013/0014/0015/0016/0017/0018/0019/0020/0021/0022/0023/0024/0025/0026/0027/0028/0029/0030/0031/0032/0033/0034/0035/0036/0037/0038/0039/00040` |

The listing, all four stat steps and all three link reads exited 0.
Each target was exact.

| Read step | After the start | Exit | Octets read | Matching SHA-256 |
|---|---:|---:|---|---|
| `r1-tail-large.bin` | 0.46 s | 0 | 4,490,001 to 4,500,011 | `a06847d65d1c58ca731b4c0bc1d8ac26f58b0a1d7407d4d023bdbb280edf00e8` |
| `r1-large.bin` | 2.18 s | 0 | 0 to 4,500,011 | `25fea0825d51ef8a1bc6b0a2cc21cb08d7194d5f308208302d8beab03cfc4a13` |

The tail read began in the middle of a piece and ran before the whole-file
read. At offset 0, all 6 requests returned 262,144 correct octets each. At
each other piece offset through 4,194,304, both requests returned 262,144
correct octets each. At 4,456,448, the largest offset asked for, both returned
43,563 correct octets each. The table counts requests by offset and gives
no order.

Unmount exited 0 at 33.47 s. The mount was gone from the mount table.
The program ended at 33.53 s and sent nothing after that. The cut was
armed at -7.94 s. The clocks moved 0.001 s apart between readings, with
an error of 1.507 s in all. The cut started at 105.00 s and was done by
105.03 s, after the sending mark and before the end. Both recordings
showed the same 8,318 packets before the cut. The program sent 942 packets,
all to the two lab servers. No packet crossed at or after the end. No
packet crossed after the cut was done. Each recording captured 8,318
packets and dropped none.

Not exercised: following a link, opening a dangling one or a loop, a
mount point, a link with a mount point's text, and the program's own time
limits, since it ended well before its sending mark.

**B10 (EXECUTED).** On 2026-12-28 the lab mount read the final
262,144 octets of a 2,147,221,504-octet file. The digest matched.
There were two fetches of 131,072 octets, at offsets 2,146,959,360
and 2,147,090,432. The direct reads matched by count and digest.
They included exact unaligned and clipped requests, proofs on OPEN
and an empty READ, and a 1 MiB request split by the kernel. See Q3a
and the [run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).

**B11 (EXECUTED).** In `observe-1` one anonymous stock client watched two
servers of one release. A second stock client and the servers' administration
commands made the changes. The [run record](../reviews/2026-12-28-observe-1.md)
describes the venue.

1. **Failed items.** Fourteen 65536 replies across two steps carried as
   many items as there were requested file ids. Six replies carried
   15 failed items in the first step and eight carried 33 in the second,
   including failures for files and two links. For each failed item,
   only w0 (1) and w20 (49733388) of its 21 status words were nonzero.
   The failed items were at their request positions. The six-word volume
   sync carried a nonzero word at w0 and five zero words. Procedure 132
   returned abort 49733388 six times in the first window and eight in the other.
   One further 30-id reply, during a removal still in progress, had the
   same form at item index 2 with w20 set to 102. The table leaves the
   removal's effect and the good items' payload alignment undecided.
   The promise words are in [callbacks, CB3](callbacks.md#121-observed-behaviour).
   `[B11 §12.1: OBSERVED]`
2. **Offline volume.** One step retried a four-id 65536 request seven
   times after the volume went offline. Each returned a 104-word reply
   without a call abort. Each had a count of 4 at w0 and w85, four
   21-word status records with only w0 (1) and w20 (106) nonzero, twelve
   zero promise words and six zero volume-sync words. The reducer classified
   the reply as an unknown form. The same number occurs as the
   offline-volume abort in L17.
   `[B11 §12.1: OBSERVED]`

### 12.2 Every procedure and field, with its source

The acceptance table #65 asks for. "Register" is the row in
[README](README.md)'s register of editions; "Corroboration" is the
independent source or capture that would confirm the fact.

| Item | Fact | Source and register | Corroboration | Label |
|---|---|---|---|---|
| Framing | procedure number, then XDR arguments | X1 "RPC Layer", E5; B2 to B5, 12.1 | stage C capture of every other call (Q1) | OBSERVED for five procedures on one release |
| Framing | XDR results | X1 "RPC Layer", E5; B4 and B5, 12.1, L3, L4, L6, L9 and L10 | a second release | OBSERVED for the replies of five procedures: words, most significant octet first; the counted octets of a data reply are not an XDR opaque (5.1.1, point 4) |
| Framing | server errors positive, Rx errors negative | V1 errors.html, E7; `[DES-055]` | stage C error scenarios (Q10) | UNVERIFIED |
| Services | file service 1 at 7000, VL service 52 at 7003 | V1 rxservice.txt, E7; `[DES-011]`; B2 to B5, 12.1; [rx.md](rx.md), 12.1, SA18 | a second release | OBSERVED on one release |
| Numbers | 527, 533 (VL); 132, 65537 (file service) | V1 rx/VL.txt, rx/RXAFS.txt, E7; B2 to B5, 12.1 | a second release | OBSERVED on one release |
| Number | 65536 (file service) | V1 rx/RXAFS.txt, E7; B4 and B5, 12.1, L9 | a second release | OBSERVED on one release, two calls in L9 |
| Numbers | 526 (VL); 130, 149, 155 (file service) | V1 rx/VL.txt, rx/RXAFS.txt, E7 | stage C capture of each call; Q2 | UNVERIFIED |
| Number | −455, "unknown procedure" | V1 errors.html, E7 | a stage C call of an unassigned number (Q10) | UNVERIFIED |
| Abort codes | 363524 (missing volume), 106 (offline volume), 49733388 (lookup-only read) | B6, L17 | Q10 | OBSERVED in those situations |
| Abort codes | catalogue meanings and other values in 5.9 | V1 errors.html and et/VL.html, E7; `[DES-055]` | Q10 | UNVERIFIED |
| 64-bit fetch | the 64-bit fetch exists beside the 32-bit one, with 64-bit offsets | V1 rx/RXAFS.txt, E7; V2 §4, E9; L10, L14, L15, L18, L19; B9, B10 | stage C capture of both calls, past 2³² (Q3) | OBSERVED: the request and reply layout through offset 3,932,160, with counts up to 262,144, short final counts and all four residues without fill. B9 recorded correct data through fetch offset 4,456,448. The upper halves, signedness and 32-bit fetch remain UNVERIFIED. B10 adds exact ranges and a correct reply at 2,147,090,432 |
| File id | three unsigned 32-bit values | D1, N38.2 (decision); B2 to B6, 12.1, including L13 | Q6 | OBSERVED: three 32-bit words, volume id, vnode, uniquifier, in that order; signedness at the 2³¹ boundary UNVERIFIED |
| Status record | every field of 5.1.3, point 2 | L6, L7, L14 to L16, L17 | Q1, Q4, Q6, Q7 | OBSERVED: 21 words in L6; roles are limited by 5.1.3, point 2 |
| Data version | 64-bit | D1, N38.1 (decision); L14; `[DES-057]` via claim record | Q4 | OBSERVED: low versions (L14); upper word UNVERIFIED |
| Callback promise, volume sync | fixed-size records | 12.1, L6 and L8 | Q1, Q5 | OBSERVED: 3 words and 6 words, with the fixed values named in 5.4, point 10 in the root records. Meanings MISSING |
| VL entry | the roles of 5.1.3, point 5; a 0 id means no version | V7 vos_examine(1), E10; `[ADR-008]`; B4 and B5, 12.1, L3; B6, L12 | Q1, Q8 | OBSERVED: 262 words; the name, the count of sites, the site rows by identity, the flag words and the read/write and read-only ids at the offsets of 5.1.3, point 5. A nonzero id for a version that did not exist: OBSERVED, against the lead. The other words MISSING |
| Site flags | combinations in 5.4, point 11 | L3, L12 | Q8 | OBSERVED as whole values; individual bit meanings wait |
| Volume name | at most 22 characters for a read/write volume | V7 vos_create(1), E10 | not load-bearing: the cap is IronAFS's own | UNVERIFIED |
| UUID | eleven XDR integers. The client zero-extended the eight octets and the servers sign-extended them | V4 §§4.1, 4.2, E8 (layout). B1, 12.1 (directions); B3, B4 and B5, 12.1, L4 (zero-extended requests with octets of 128 and more, answered) | Q8 | OBSERVED: eleven words, the stock client's form in `vl.get_addrs`, and a VL server's acceptance of it. A sign-extended request UNVERIFIED |
| Address | four-octet IPv4 | `[DES-058]`, through the claim record only (a mailing-list post, rule 13; not re-read for this version, so no register row); B3, B4 and B5, 12.1, L4 | Q1 | OBSERVED for two servers' addresses: one word, most significant octet first |
| Inline bulk status | number, count, file ids; two counted lists and a volume sync record | B4 and B5, 12.1, L6 to L9 | Q5 | OBSERVED: the requests and successful root reply layouts for 3 and 20 ids (L9), with the status words qualified in 5.1.3. Sending up to 32 for listing kinds and the refusal checks are OWN (Q1, row 10) |
| Bulk errors and plain bulk status | failure encoding and position; plain request and reply | B11, 12.1; V1, E7; `[DES-076]`; V5, E12 | Q5, Q10 | `[B11 §12.1: OBSERVED]` for the failed inline items and offline reply. Good-item payload alignment in a mixed reply is MISSING. The plain layout and the meaning of −455 here remain UNVERIFIED; plain bulk is unsent under Q1 |
| Rights letters | the meanings of `r l i d w k a`, and `A` to `H` | V6 fs_setacl(1), E10; `[DES-052]` | Q7 | OBSERVED: anonymous standard-right masks (L17); other bits and wider rights semantics wait |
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

The observation lab (#51) supplies the evidence these questions name.

- **Q1. Gates for the first anonymous read and read-only mount.** Open,
  narrowed and waits mean what they mean in [rx.md](rx.md), section 13,
  Q1, and what no row names waits. The wire claims rest on the stock client's
  observations and the server replies in the repeat of 001 (12.1).
  B9 adds the offsets, attributes and link targets that the mount read. It
  opens no new wire layout. B10 adds the direct reads, proofs and
  high-offset fetches. B1, B2 and B3 open nothing.
  - No code of `ironafs-proto` is written before the table of wire time
    fields ([wire-time.md](wire-time.md)) is reviewed (ADR 0004, C6,
    point 3: Firm). So the rows say what that code may then hold.
  - A layout enters the code with its reduced fixture under
    `crates/ironafs-proto/tests/fixtures/` (README, rule 14). The
    location, single status and 64-bit fetch layouts have reduced
    fixtures. Row 10 needs a reduced successful inline request and
    reply before code uses their layout. Synthetic refused items
    test the acceptance limits without claiming an observed error
    layout.
  - A decoder reads a role only from a word that 5.1.3 ties to it with
    an OBSERVED label. It carries every other word uninterpreted.

  | Row | Claims | State | Evidence | Kept out | Opened by |
  |---|---|---|---|---|---|
  | 1 | IronAFS's own rules, which read no layout: 5.2; 5.3; 5.4, points 1 to 5, 7 to 9 and 12, as rules over decoded values; 5.5, points 1 and 2; 5.6, points 1 and 3; 5.7, points 3 and 6 to 9, and point 4's attribute and rights-report rules; section 6, A2 to A7; section 7, but for `Aborted` | open | `[OWN]` and decisions | — | — |
  | 2 | The framing of a request and of a reply, the two services, and the numbers 527, 533, 132 and 65537 (5.1.1, points 1, 2 and 5; 5.1.2) | open | L1, L3, L4, L6, L10; [rx.md](rx.md), SA18 | — | — |
  | 3 | Lookup by name (5.1.3, point 5 except flags; 5.1.4, point 1; 5.4, point 11's name, count and zero-id checks) | narrowed | L2, L3, L12 | Send the canonical XDR name including lengths 10 and 11. Require a zero name word within w0 through w64. Refuse a word above 127 before it or an id at or above 2³¹ for the version used. Ignore words after the zero and unused site rows (5.4, point 11) | High octets in volume names (Q8) and ids at or above 2³¹ (Q6) |
  | 4 | Select sites by the whole flag combinations in 5.4, point 11 | narrowed | L3, L12, [directory-format.md](directory-format.md), 12.1, P8 | Includes L3’s three-site case. Four or more sites, reordered rows, backup-bearing entries and combined RW/RO rows fail lookup with `offline`. Independent bit rules and freshness wait | Other site and release states (Q8) |
  | 5 | A server's address from its identity (5.1.3, points 6 and 7; 5.1.4, point 3; 5.4, point 13 and point 11's item on addresses; 5.5, point 3 for `vl.get_addrs`; section 6, A11) | narrowed | L4: 8 calls, 4 identities | `ReplyInvalid`: a reply that is not 60 bytes, or whose three words after the identity are not each 1. A multi-address server’s reply makes that site unusable. Lookup returns `offline` if no usable site remains | A server with two addresses (Q8) |
  | 6 | Read status (5.1.3, points 1 to 4; 5.1.4, point 4; section 6, A1 and A8). Read the two entry id words in order. In 132 and the status in 65537 read kind, length, low data version, link count, raw mode, owner and group words and the client modification-time word | narrowed | L5 to L8, L13 to L16. B9 gives mount attributes for a 4,500,011-octet file and three links. The word comparisons also cover successful 65536 items; sending that call is row 10 | Refuse a file id with a volume id at or above 2³¹. Use w3 and w4 as complete length and version only with w3 below 2³¹ and w16 through w20 zero. An ordinary file with w3 at or above 2³¹ or nonzero w16 through w20 fails a size-dependent listing or fetch with `ReplyInvalid` (5.4, point 5). Qualified lengths above the range fetch cap in row 7 can still be reported as attributes. Keep unknown words raw and apply the owner and group display rule of 5.4, point 4. Apply the first mount's kind-3 dispatch in the lab subset (section 2) | Upper version and length words, signedness, mask order, server modification-time position, parent and author, and wider namespace dispatch for kind 3 (Q3, Q4, Q6, Q7; #80) |
  | 7 | `fs.fetch_data64` (5.1.1, point 4; 5.1.4, point 6; 5.4, point 9; 5.5, point 3; section 6, A12). At offset 0, issue one logical call with w7 = 999,999,999 for a directory or lab mount text, or 262,144 for a symbolic link. For a whole regular file send w7 = 262,144 at piece offsets, with a short final reply where the length calls for it. For ranges and empty proofs follow 5.1.4, point 6 | narrowed | L7, L10, L11, L14, L15, L18, L19; directory Q1, row 5. B9 gives correct data at piece offsets through 4,456,448 and exact targets for three ordinary links. B10 gives count 0 for an empty regular file, smaller w7 values, misaligned starts and the largest observed offset of 2,147,090,432 (Q3 and Q3a) | The checked plan sets the per-call reply cap. Keep the zero first count word, exact reply length and no fill. Use 5.4, point 9's check order. A whole directory, link or file must match the checked planning length and its reply status length. Lab mount text also needs the kind, execute class and version checks of 5.4, point 9. An assembly must cover exactly the checked planning and agreed status lengths, with every reply agreeing on length and version. An invalid planning directory length gives `BadLength` before sending. Apply the earlier reply checks before testing its size bounds. Every exact range and proof reply must match the planning length and version. Unsupported request shapes, including reads of files above the fetch cap, fail with `RangeNotSupported`. The whole-file assembly cap is 4,194,304 octets. The range fetch cap is 2,147,221,504 octets, keeping both the offset and the offset plus w7 below 2³¹. Use the lab restriction and separate offset qualifications in Q3 and Q3a. Neither cap limits sizes in a listing | Upper words, 32-bit fetch, restart after a change during assembly, a later chunk requested first on the wire (Q3), and one READ larger than 262,144 reaching the mount whole (Q3a) |
  | 8 | Supply ordinary permissions (5.4, point 6), link count and the mapped or reserved unmapped owner and group. Supply the client modification time under reviewed WT1 (#82). For directory `lookup`, `read_directory` and `search`, the evaluator grants on agreed masks with `l`, denies on agreed masks without it and leaves unequal masks undecided. For lab mount text it decides explicit denial (5.7, points 1, 2, 4 and 7) | narrowed | L16, L17, B8. B9 gives exact link targets in the public lab case. | File `read` and `execute`, and `read_link`, stay undecided (5.7, point 4). File and ordinary link reads use the caller's fresh fetch. An undecided directory planning status permits a fresh fetch whose own grant decides. Lab mount-text inspection uses the caller's fresh fetch unless its own entry or fetch status explicitly denies it. An undecided access answer is “not permitted” (5.7, point 7). Special mode bits and unequal masks do not fail metadata. An out-of-range WT1 fails a time-dependent listing with `Protocol` (5.4, point 8). The access and change times have no source here and are reported as none ([ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), point 2) | Mask order, controlled mode and rights tests, and server modification-time evidence (Q7). WT1 signedness beyond its agreed range (#82). The contract carries the two times only if they are there ([VFS 5.7](vfs-contract.md#57-values)) |
  | 9 | Carry a matched live-call abort and its raw code to the generic failure (5.1.1, point 3; 5.9, R23) | narrowed | L17; [rx.md](rx.md), 12.1, SR1 and section 13, Q1, row 7 | Use no catalogue meanings, retries, variant memos or fallbacks for matched aborts | Removed file, other error scenarios and procedure-specific mappings (Q10) |
  | 10 | Send 65536 for the first mount's listing kinds (5.1.4, point 5; 5.4, point 10; first-read-only-mount.md, 5.9) | narrowed | L6 to L9, L16: same-volume requests, successful status layouts and order in L9. B11 (12.1) supports the whole-reply refusal for failed items and the offline reply | Encode 1 to 32 file ids in the page's order. Require the whole success form of 5.4, point 10. Use only the kinds. 5.6, point 2 gives the distinct listing-kind record; F2 and F3 are unused here. The evidence program still emits names without a per-entry call. Status-bearing listings still use single statuses. Numbers 526, 130, 149 and 155 remain unsent. A lookup by id is `not supported`; a statistics answer is the generic failure (Q11) | Q3, Q5, Q9, Q10 |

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
  width of the returned data length, and, for the 32-bit fetch, whether
  the data is padded and the order of the results. For the 64-bit one,
  L10 and L14 give the layout, short final counts and reply lengths
  for all four residues; L18 gives the directory request length.
  To open assembly restart, record each reply's version and length
  across a store between two fetches and on the repeat from offset 0.
  In B9 the tail read ran before the whole-file read and both digests
  matched. The counts by offset give no request order. To tell whether a
  server answers a later chunk without the earlier ones, fetch the last
  of five chunks first on a new connection. Record the request order and
  compare its bytes with a whole-file read (5.1.4, point 6). Until
  that is done, range reads run only against test servers in a lab.
  L10 and B9 observed whole-piece requests through offsets 3,932,160
  and 4,456,448 respectively. See Q3a for the exact requests within
  the 4,500,011-octet fixture. B10 reached the high end of the lab
  profile. Two fetches of 131,072 octets covered the final 262,144
  octets of the 2,147,221,504-octet file. The largest offset asked
  and answered was 2,147,090,432. See the [run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).
  Files of 2 GiB and more remain unobserved. For listing kinds a failed
  w3 size bound alone leaves only that name unknown (5.4, point 10).
  The upper words need fetches at offsets 0, 2³¹ − 1, 2³¹, 2³² − 1
  and 2³², of files across those sizes (O40, point 1's boundaries).
- **Q3a. Exact regular-file fetches and the one-octet proof.** Use
  direct reads through the isolated lab mount. Renew the evidence
  page for its exact running revision and obtain the owner's approval
  for each run ([ADR 0015](../adr/0015-callback-admission.md#prerequisites);
  [mount Q8](first-read-only-mount.md#13-open-questions)). Seed the
  readable files independently with byte i = 1 + (i mod 251).
  In the table, read pairs are (offset, count), and wire pairs are
  (offset, w7), in octets. B10 records the approved lab run.
  See the [run evidence](../reviews/2026-12-28-613-lab-mount-evidence-renewal.md).

  | File length | Operation through the mount | Expected target data call or calls | Server result |
  |---:|---|---|---|
  | 65,536 and 0 | OPEN each file. Read (0, 8,192) on the empty file if the kernel forwards it | Each operation sends (0, 1). Count 1 on the nonempty file and count 0 on the empty file | OBSERVED. The kernel forwarded the empty READ. It returned zero octets |
  | 65,536 | Read (0, 8,192) and (8,192, 8,192) | (0, 8,192) and (8,192, 8,192) | OBSERVED. Both counts and digests matched |
  | 4,500,011 | Read (4,490,001, 16,384) first after OPEN, then (262,143, 2), (4,194,293, 32) and (4,500,010, 1) | (4,490,001, 10,010), (262,143, 2), (4,194,293, 32) and (4,500,010, 1) | OBSERVED. All four requests, counts and digests matched |
  | 4,500,011 | Read (17, 1,048,576) | Four calls of 262,144 starting at 17, 262,161, 524,305 and 786,449 if the kernel submits one READ | MISSING for one READ. OBSERVED eight kernel READs, each with its own status and a fetch of 131,072 octets. The total count and digest matched |

  Record the kernel READs and actual wire order, including the OPEN
  proof before the first content fetch. Verify any kernel subdivision
  and record which wire shapes were exercised. Compare every returned
  interval and the discarded proof octet to the reference. Check the
  zero word, exact `128 + count` frame and agreement of qualified kind,
  length and version with the operation's fresh status. The
  first content fetch tests a later start after the OPEN proof.
  The first content fetch in B10 started near the end of the file
  after the one-octet OPEN proof. A later chunk as the first fetch on
  a new connection remains MISSING (Q3). The broader offset and width
  questions in Q3 also remain.

  SR1 in [rx.md](rx.md) records a lookup-only read refused on
  FetchStatus. Whether a server gives status and answers (0, 1) or a
  nonempty exact range to a caller without read permission remains
  MISSING. Optionally observe a file with read and lookup rights and
  the owner read bit cleared (5.7, point 5, UNVERIFIED). Also open a
  readable file, clear the read right and read (8,192, 8,192) on the
  same handle. Record which procedure refuses the operation and its
  matched abort code, or record success.

  If a read on the readable fixture is refused or returns different
  bytes in the run, the rule is wrong and the client goes back to
  whole pieces.
- **Q4. The 64-bit data version on the wire.** Whether, and how, the
  status record carries more than 32 bits of it. A version above 2³²
  cannot be reached by stores in a lab. Recommendation: craft a volume
  dump with a high data version from the registry's published dump
  format (`dump/dump_format.txt`, to be registered when used), restore
  it in the lab, and fetch the status.
- **Q5. The bulk calls.** L9 observed order in two inline replies with
  every item good. B11 records failed positions and the offline reply
  in one run (12.1). Measure good-item alignment in a mixed reply, plain
  bulk status (155) success and failure, the server's maximum batch and
  the same cases on a second release. These questions still gate
  status-bearing bulk use. The first mount asks for kinds
  under Q1, row 10. Check the success words and record the raw status
  words for a nested directory and a full batch of 32 in the approved
  run (first-read-only-mount.md, 10.5). The kinds use discards
  every doubtful reply, and a kind decides no operation.
- **Q6. Signedness of ids.** Volume ids and vnodes of 2³¹ and above (a
  volume created with a chosen id; a vnode number past 2³¹ may not be
  reachable, and if not, N38, point 2 keeps IronAFS's reading as
  stated); protection ids that are negative (a group as a file's owner
  or group, set by an administrator). Settles N38, point 2's
  confirmation before any format that stores them is frozen.
- **Q7. Status and grants.** Compare independently known server
  modification times with the raw w14 values when the client and
  server times differ. To identify author and parent fields, vary a
  file's author independently of its owner and log its parent id.
  Use unequal caller and anonymous masks to order the words. L16's
  unmatched mode record is `lab.files/m4755` (65536). Its w9 is
  `0o4755`, and the stock client's display and volume log give
  `0o0755` (L16). To measure the scope of that behaviour, compare wire
  modes and client display for set-user-id, set-group-id and sticky
  bits across releases, client settings and callers. Hold rights
  fixed while clearing the owner read or execute bit. Vary the
  rights of a named caller, including a dropbox
  owner. Repeat the link-read rights observation of 5.7 across versions and
  settle which access word belongs to the caller. Distinguish server results
  from local refusals.
- **Q8. Sites and server identity.** L3 and L12 cover the whole combinations
  in 5.4, point 11. Which individual bits name the version and release
  state? Compare one site's changes and several read-only replicas,
  including an old and a new replica at once. The partition, release
  clone id and limits of the site table also wait. Is raw `site.flags`
  incarnation evidence ([volume-incarnation.md](volume-incarnation.md),
  5.1.2)? To open high octets in volume names, record a lookup by a
  known name containing octets of 128 or more and compare the request
  bytes and reply name words with that name.

  What arguments and results does `vl.get_addrs` carry? Use a known
  server UUID with octets of 128 or more. Vary only their extension
  in paired requests. Check which forms return that server's known
  addresses. Compare UUIDs in VL replies with the known value. Do
  clock-sequence words ever exceed the signed 8-bit range (5.1.3,
  point 6)? A zero-extended request and a sign-extended reply are open
  under Q1, row 5; the sign-extended request, the width of the
  clock-sequence words, a server with two addresses and the other wire
  rules for sites wait on these fixtures.
- **Q9. Volume status.** Which fields `fs.get_volume_status` returns,
  their units (blocks of what size) and signedness, whether the reply
  names the volume id, and whether its strings are XDR strings.
- **Q10. Error scenarios.** L17 gives three values with their situations.
  B11 records one inline reply form during an unfinished removal and a
  different form for an offline volume (12.1). Measure the originating
  procedure for each L17 value and compare a completed removal, offline,
  moved and busy volumes, an unknown procedure and other refusals across
  releases. These settle any mapping beyond a generic failure (5.9).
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
The prototype's reads, B2 and B3, have
[their own record](../reviews/2026-12-24-55-rx-facts.md), and so have the
layouts with Q1's rows ([record](../reviews/2026-12-25-65-read-gates.md)).
