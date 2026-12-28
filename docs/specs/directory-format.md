<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AFS directory format

Status: draft (2026-12-25). Raised in issue #56.

Kind: protocol. Class: S. A fileserver, or anyone on the path while the
null security class is in use, controls every byte of a directory object,
and the client turns those bytes into names and file identifiers that the
whole namespace rests on ([README](README.md), "Review class per kind").

Sections keep their numbers once the specification is reviewed. Labels
follow [README](README.md), "Labelling claims". Source ids (I1, F1, D1 and
so on) are in section 12.

**Section 13, Q1 lists the layout facts that may be coded from the
stock client's observations in 12.1.** Other layout facts remain
UNVERIFIED (ADR 0004, C6, point 4; N31, point 3). The decoder's checks
in 5.4 are IronAFS's own.

## 1. What this implements

ADR 0004, overview, constraint 4 (a constraint of the whole ADR; it
changes only with the ADR):

> **Untrusted input everywhere:** fileserver replies, callbacks, XDR,
> local IPC, configuration, requests from the operating system, and SMB
> messages before authentication. No panics, checked arithmetic and byte
> limits apply to all of it (coding standards rules 1 to 3).

ADR 0004, C4, point 1 (**Working**), the sentence and the table row:

> **Pure crates** have no I/O and no `unsafe`, and are fuzzed where they
> decode:
>
> | `ironafs-proto` | volume location, file service, callback and protection types and their generated codecs; the AFS directory format; wire time conversion (C38) |

ADR 0004, C6, point 1 (**Firm**):

> Each protocol component is written from a behaviour specification in
> `docs/specs/` that names its sources, under ADR 0001. No specification, no code.

ADR 0004, C6, point 3 (**Firm**), the lead-in and the item this
specification answers:

> **Specification gates.** These are written and reviewed before the code
> that depends on them:
>
> […]
>
> - before the cache: what evidence identifies a volume's incarnation
>   (C25), the directory format and the callback procedures;

ADR 0004, C6, point 4 (**Firm**):

> A fact about the AFS protocols that this ADR could not tie to a public
> source is an input to a specification, never something to code from.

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

ADR 0004, L1 (**Firm**), the lead-in and points 2 and 5:

> On every OS a layer never:
>
> […]
>
> 2. turns an error into success, an empty or short listing, zero bytes or a
>    made-up attribute;
>
> […]
>
> 5. rewrites or normalises a name on the server, or presents a name it cannot
>    reverse;

ADR 0004, L25, point 2 (**Firm**):

> **Never silently partial.** No entry is omitted from a listing. If an
> entry cannot be presented safely, the listing fails explicitly.

ADR 0004, L29, point 1 (**Firm**):

> The core keeps a name's raw bytes and never normalises.

L1 binds the layers and L25 the Windows layer. This specification keeps
the same rules one step earlier, in the decoder, so that no layer is ever
handed a listing that a hostile page has already made short or ambiguous
(5.4, point 13).

Section 9 shows where each is kept and which test fails if it is broken.

## 2. Scope

1. **Covered:** the bytes of one AFS directory object as the client
   receives it, the layout as far as published documents describe it
   (5.1), the caps (5.2), every check the reader applies and their order
   (5.4), the decoded result and how lookup and enumeration use it (5.6),
   the arithmetic (6), the errors (7), and the tests (10).
2. **Not covered, and where it is covered:**
   - how the bytes are fetched, from which call, in how many ranges, and
     how the client knows they all belong to one data version: the
     specification of the volume location and file service read
     procedures (#65). This specification takes one complete object at
     one data version as its input (5.4, point 1);
   - caching the decoded result, directory snapshots, enumeration cookies
     and the rights needed to use them: ADR 0004, C22, points 6 and 7, and
     the cache's specifications; where nothing may be kept between requests,
     [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), point 1,
     and the mount's own specification;
   - how a name is presented on each operating system, and whether it can
     be reversed: the name codec, specified with the contract (#67; ADR
     0004, L24, L25 and L29). The decoder hands the codec raw bytes;
   - what `.` and `..` resolve to, mount points, and crossing a volume
     root: the namespace specification (#80), with the lab subset in
     [the first mount](first-read-only-mount.md#58-operations);
   - producing or editing a directory object: not covered. M2a is
     read-only. If IronAFS ever edits a cached directory, that is a new
     revision with its own review;
   - the format a fileserver uses on its own disk: not IronAFS's concern.
3. **The legacy format** that an older page-count value marks (5.3) is
   not described by any registered source. It is rejected, not specified
   (5.4, point 3; section 13, Q3).

## 3. The design in short

1. A directory is fetched as an object of bytes, and the client looks
   names up in it itself. The object is a sequence of fixed-size pages,
   each a sequence of fixed-size records. One page holds a header that
   points to chains of entries by a hash of their names. An entry is one
   record, followed by more records when its name is long
   `[I1 §§1, 4 to 9: UNVERIFIED]`.
2. Every layout fact above and in 5.1, points 1 to 14, comes from one
   expired Internet-Draft, which disagrees with another lead on one
   point (5.1, point 14). Recorded pages bear out what 5.1, point 15
   lists; the rest is UNVERIFIED. So the layout is a set of named
   constants and offsets.
3. The reader is written so that its safety does not depend on those
   values being right, as long as the relations among them that 5.2,
   point 4 asserts at build time hold. Every index read from the object is range-checked
   before use; every chain walk is bounded and detects a record reached
   twice; every entry and its name stay inside one page and inside the
   object; no two entries share a record.
4. The reader decodes the whole object once into one set of entries,
   reached through the hash chains, and both lookup and enumeration use
   that set, so they can never disagree.
5. Names are raw bytes. An empty name, a name with `/`, a misplaced or
   repeated `.` or `..`, a name that appears twice, and a name on the
   wrong chain each make the whole object invalid. The reader never drops
   an entry to make the rest usable: an invalid object is an error, never
   a shorter listing.
6. Fields only a writer needs (free-space bookkeeping, allocation bits,
   flag bits, reserved octets) are not read at all.

## 4. Terms

- **Directory object:** the bytes of one directory at one data version, as
  fetched from the fileserver.
- **Page:** a fixed-size slice of the object, `dir.page_size` octets,
  starting at a multiple of `dir.page_size`.
- **Record:** a fixed-size slice of a page, `dir.record_size` octets.
- **Record index:** a record's position in the whole object, counted in
  records from the start of the object.
- **Slot:** a record's position within its page, from 0.
- **Page header:** the record in slot 0 of every page.
- **Directory header:** the records of page 0 after its page header that
  hold the bucket heads.
- **Bucket:** one of `dir.buckets` hash chains. Its **head** is the record
  index of the first entry on the chain, or 0 for an empty chain.
- **Entry:** one name and the file identifier it maps to. Its **first
  record** holds the fixed fields and the start of the name; its
  **continuation records** hold the rest of a long name.
- **Span:** the records an entry occupies, from its first record through
  the record that holds its name's terminating zero octet.
- **Name:** the octets of an entry's name before the first zero octet.
- **Own identifier:** the vnode and uniquifier of the directory being
  decoded, from the file id used to fetch it.

## 5. Specification

### 5.1 Layout

The layout in points 1 to 14 is UNVERIFIED except where section 13,
Q1 opens a point using observations in 12.1. The constant names are
IronAFS's own.

1. I1 gives a format limit of 1023 pages `[I1 §4: UNVERIFIED]`.
   The reader accepts 1 through `dir.pages_max` pages (5.2).
2. A page is `dir.page_size` = 2048 octets, made of
   `dir.records_per_page` = 64 records of `dir.record_size` = 32 octets
   `[I1 §§3, 5: UNVERIFIED]`.
3. Record index *r* is at object offset *r* × 32, so it lies in page
   ⌊*r* ÷ 64⌋, slot *r* mod 64 `[I1 §5.1: UNVERIFIED]`.
4. **Page header,** slot 0 of every page, 32 octets
   `[I1 §5.2: UNVERIFIED]`:

   | Offset | Width | Field | Meaning |
   |---|---|---|---|
   | 0 | 2 | page count | Meaningful in page 0 only: the number of pages in the object, unsigned, most significant octet first. Zero marks the legacy format (5.3). |
   | 2 | 2 | tag | The constant `dir.tag` = 1234, unsigned, most significant octet first. |
   | 4 | 1 | reserved | |
   | 5 | 8 | allocation bits | One bit per slot of the page, for a writer's use. |
   | 13 | 19 | reserved | |

5. **Page 0** holds its page header in slot 0, the directory header in
   slots 1 to 12 (`dir.header_records` = 12 records, 384 octets), and
   entries' records in slots 13 to 63 `[I1 §§3, 6: UNVERIFIED]`.
6. **Directory header,** object offsets 32 to 415 `[I1 §6.1: UNVERIFIED]`:

   | Offset | Width | Field | Meaning |
   |---|---|---|---|
   | 32 | 128 × 1 | page map | A writer's free-record count for each of the first 128 pages. |
   | 160 | 128 × 2 | bucket heads | `dir.buckets` = 128 record indexes, one per bucket; 0 for an empty chain. |

7. **Every other page** holds its page header in slot 0 and entries'
   records in slots 1 to 63 `[I1 §7: UNVERIFIED]`.
8. **An entry's first record,** 32 octets `[I1 §8.1: UNVERIFIED]`:

   | Offset in record | Width | Field | Meaning |
   |---|---|---|---|
   | 0 | 1 | flags | A writer's marker; I1 says it should not be relied on. |
   | 1 | 1 | reserved | |
   | 2 | 2 | next | Record index of the next entry on the same chain; 0 ends the chain. |
   | 4 | 4 | vnode | The target's vnode number, unsigned. |
   | 8 | 4 | uniquifier | The target's uniquifier, unsigned. |
   | 12 | 20 | name | The start of the name, including the terminator if it fits. |

9. **A continuation record** is 32 octets of name. The last record of a
   span holds the name's terminating zero octet `[I1 §8.2: UNVERIFIED]`.
10. An entry's records are contiguous and never cross a page boundary
    `[I1 §8: UNVERIFIED]`.
11. **Byte order.** The page count, tag, `next`, bucket heads, vnode
    and uniquifier are read most significant octet first
    `[B3, B4: OBSERVED (12.1, P1 to P3, P9)]`. Q2 names the remaining
    index comparisons.
12. **The bucket of a name.** The recorded rule agrees with the
    arithmetic of `[I1 §9: UNVERIFIED]` through the remainder step.
    An unsigned 32-bit
    value starts at 0; for each octet of the name, in order and before the
    terminator, it is multiplied by 173 and the octet's value is added,
    both modulo 2³². Take the remainder modulo 128. Use that remainder
    when the result is below 2³¹ or the remainder is zero. Otherwise
    subtract the remainder from 128. For octets below 0x80, add their
    value from 0 to 127 `[B3, B4: OBSERVED (12.1, P5, P10)]`.
    For higher octets, compute both readings, unsigned 128 to 255 and
    signed −128 to −1. Use the bucket only if they agree `[OWN]`
    (P10, Q5).
13. **Derived, not stated by any source:** the longest name that fits in
    one span is 2003 octets (a first record in slot 1 and 62 continuation
    records give 20 + 62 × 32 = 2004 octets, less the terminator), and
    1619 octets in page 0; an object holds at most 51 + 1022 × 63 =
    64,437 entries. These follow from points 1 to 10 and fall with them
    `[OWN]`.
14. **Where the leads disagree.** F1 says a name of up to 15 octets
    needs one record, and that each further record adds 32 octets of
    name `[F1, "Cautions": UNVERIFIED]`. Point 8 gives the first record
    20 octets of name and terminator, so a name of 16 to 19 octets would
    need one record by I1's field layout and two by F1. I1's own worked
    example (its Appendix A) agrees with F1: a name of 18 octets there
    occupies two records. A writer may allocate more records than the
    name needs. The reader in 5.4 does not depend on which is right: it
    finds a name's end by its terminator, and a span is only the records
    the name reaches (5.4, point 9). Which rule writers follow is
    section 13, Q7. F1's count of about 64,000 entries is consistent
    with point 13's figure, but F1 is itself a lead, so it corroborates
    nothing. One recorded page bears on it: a name of 17 octets lay
    whole in its first record, zero octet included, and the page's
    allocation bits and free count showed two slots taken for it,
    while five names of 15 octets took one slot each
    `[B3: OBSERVED (12.1, P7)]`. That is F1's count, and the reader
    needs neither.
15. **What the recorded pages bear out** `[B3: OBSERVED (12.1)]`. In
    seven one-page objects, the roots of four volumes, with 48 entries
    and 30 distinct names:
    - points 2 and 4: the object is 2,048 octets, its page count 1 and
      its tag 1234, most significant octet first (P1);
    - points 6 and 8: every entry is reached from a bucket head by
      `next`, each a two-octet index, most significant octet first, and
      every chain ends in 0 (P2);
    - point 8: the file service answered the two words at offsets 4 and
      8, sent in that order after the volume id, with the object of that
      name (P3). Both words match the known vnode and uniquifier in
      that order in the later recordings (P9);
    - point 8: a name starts at offset 12 and ends with a zero octet
      (P4);
    - point 12: the rule gives the bucket of all 30 names, by both of
      its branches (P5);
    - point 5: the first entry is in slot 13 (P6).

    P8 to P10 also show the root requests and parent targets, page
    counts and cross-page links, name spans and crafted name buckets.
    The prototype's reads agree for one page and one entry
    `[B2: OBSERVED (12.1)]` and open nothing.

### 5.2 Caps

Each cap is a named constant. The reader limits come from Q1, row 5,
and the sizes used to derive caps come from 5.1 `[OWN]`. A cap that
rests on an UNVERIFIED value is UNVERIFIED with it.

| Cap | Bounds | Value | Checked |
|---|---|---|---|
| `dir.pages_max` | pages per object | 25 (Q1, row 5) | against the object length and page 0's count (5.4, points 2 and 3) |
| `dir.object_max` | the object's length | `dir.pages_max` × `dir.page_size` = 51,200 octets | before anything is read (5.4, point 2) |
| `dir.records_max` | record indexes in any object, chain steps, entries | `dir.pages_max` × `dir.records_per_page` = 1,600 | by the records present, which never exceed it (6, point 3; 5.4, point 6) |
| `dir.name_max` | name octets before the terminator | 255 (Q1, row 5) | each name, searching through the next octet within the page (5.4, point 9) |
| `dir.budget` | bytes the decoder requests for one decode: the result and its working state | what the largest valid object needs, from the reservations of point 3 | before each request (6, point 6) |

1. No cap is read from the input, and every cap is a constant. The
   records present in an object are a bound computed from its length,
   which point 2 of 5.4 has already checked against `dir.object_max`;
   the page count is only compared with that length (5.4, point 3)
   `[OWN]`: a hostile page count must not size anything.
2. Chain walks are bounded by the records present, so by
   `dir.records_max`, in steps in total across all chains, since 5.4,
   point 7 refuses any record reached twice `[OWN]`.
3. `dir.budget` is the decoder's ledger, in the manner of the XDR
   profile's memory budget ([xdr.md](xdr.md), 5.2, point 9): every heap
   request, for the result or for working state (the records reached,
   the spans, the index of names seen), goes through one reservation
   routine that counts requested bytes, cumulatively for the decode, and
   checks the new total before the request is made; nothing is
   subtracted when memory is freed `[OWN]`. So that the count never
   meets growth, each buffer is reserved once, fallibly, for a bound
   computed from the length, after the header checks of 5.4, points 2
   to 4 and before the walk of points 6 to 13 (5.4, point 4): entries
   and the working state for the records present, name octets for the
   length itself. A request that would pass `dir.budget` is
   `BudgetExceeded`; a reservation within it that the allocator refuses is
   `AllocationFailed`. The value of `dir.budget` is a constant, fixed
   with the decoded type in the capture-backed revision as what these
   reservations need for an object of `dir.object_max` octets, so the
   largest valid object decodes within it (10.1, G12).
4. **The layout's constants hold together.** The reader's safety holds
   whatever values 5.1 is confirmed to have only while these relations
   hold among them, so each is a compile-time assertion beside the
   constants, and a revision that breaks one does not build `[OWN]`:
   - `dir.record_size`, `dir.records_per_page`, `dir.pages_max` and
     `dir.buckets` are above zero;
   - `dir.page_size` = `dir.records_per_page` × `dir.record_size`;
   - the page header's fields (5.1, point 4) and an entry's fixed fields
     (5.1, point 8) end within one record, and the name's offset in a
     first record is below `dir.record_size`;
   - page 0 keeps at least one slot for entries: 1 +
     `dir.header_records` < `dir.records_per_page`;
   - the bucket heads (5.1, point 6) end within the directory header, at
     or before object offset (1 + `dir.header_records`) ×
     `dir.record_size`;
   - `dir.object_max` and `dir.budget` fit in `usize` on every target,
     and `dir.records_max` is at most 65,536, since no record index the
     object can hold is larger.

### 5.3 Versions

1. This is a peer's format. IronAFS defines no version of it and freezes
   nothing (README, "Formats IronAFS does not control").
2. I1 names two variants: the format it describes, marked by a non-zero
   page count in page 0, and an older format marked by a page count of
   zero, which it does not describe `[I1 §5.2: UNVERIFIED]`.
3. The reader accepts only the first. An object whose page count is zero
   is rejected with `LegacyFormat` (5.4, point 3) `[OWN]`: no admissible
   source describes the older format, so it cannot be read safely. Whether
   supported fileservers still send it is section 13, Q3.

### 5.4 Decoding

The caller passes the object's bytes, the directory's own identifier
and `is_volume_root`. It compares the file id used for the fetch with
the root file id for that volume in the same cell. The namespace
specification (#80, D5) owns the root's identity outside the callers
named in Q1, row 4. Pass true only for the full root file id in that
cell. The first mount uses the freshly qualified read/write id of the
volume being fetched and the pair (1, 1), for either volume and through
any entrance, including a self-mount. Pass false if the root is unknown
(Q6). No directory entry establishes the root `[OWN]`.

Points 1 to 5 apply to the object once. Points 6 to 13 then apply to one
record index at a time, in the walk order of point 7: each index, and
the entry it starts, passes every check in point order before the walk
reads the next index. The first check that fails ends decoding with its
error (section 7), and nothing decoded so far is returned `[OWN]`. The
order is part of the contract. The same inputs give the same error in
every implementation. No octet is read before the checks that guard it.

1. **One whole object.** The caller passes the complete object of one
   data version. In the first anonymous read, the caller fetches once
   at offset 0 with w7 set to 999,999,999. The checked planning length
   sets the reply cap. Before calling this decoder the caller applies
   the ordered fetch checks, including equality of the count with the
   planning length and the reply's checked status length, and the
   length bounds in point 2. [Fetch consistency](vl-fs-read.md#54-decoding)
2. **Length.** The length is at least `dir.page_size`, a whole multiple of
   it, and at most `dir.object_max`. Otherwise `BadLength` `[OWN]`.
3. **Page 0's header.** Its tag is `dir.tag`, or `BadTag` with page 0. Its
   page count is not zero (`LegacyFormat`), not above `dir.pages_max`, and
   equal to the length divided by `dir.page_size` (`PageCountMismatch`)
   `[OWN]`. The equality is strict until observation shows a supported
   server sends pages past the count (section 13, Q4); a count above the
   pages present must always fail, since it would index past the object.
4. **Every page's header.** Each page's tag is `dir.tag`, or `BadTag` with
   that page `[OWN]`. Strict for the same reason and with the same
   question as point 3. Only when every page's header has passed, and
   before the walk of point 7 reads any bucket head, does the decoder
   make the reservations of 5.2, point 3; one that fails ends decoding
   with `BudgetExceeded` or `AllocationFailed` `[OWN]`. So an object of
   `dir.object_max` octets meets the header checks before any buffer is
   sized from its length, and a header error always comes before a
   budget or allocation error.
5. **Ignored fields.** The count field after page 0, the page map, the
   allocation bits, the flags, every reserved octet, and the octets of a
   span after the terminating zero are never read `[OWN]`.
   They are a writer's bookkeeping or undefined
   (I1's example shows undefined octets after a name). The reader's
   safety rests on its own checks (points 6 to 10), and its tolerance of
   these fields is total: any value is accepted. Their bit order and
   meaning are unconfirmed, and trusting them would buy nothing.
6. **Each record index** read from the object, as a bucket head or a
   `next`, is checked before use `[OWN]`:
   - 0 is the end of a chain, never a record;
   - otherwise it is below the records present (6, point 3), or
     `IndexOutOfRange`;
   - its slot is not 0 (a page header), and in page 0 not within the
     directory header (slots 1 to `dir.header_records`), or
     `IndexIntoHeader`.
7. **Chains.** The decoder walks the bucket heads in bucket order, and
   each chain through `next`. A record index reached a second time, on
   the same chain or another, is `RecordReused` `[OWN]`: it stops a
   cycle, and a chain that joins another, in at most `dir.records_max`
   steps. Then, before any octet of its record is read, an index that
   lies inside the span of an entry already decoded is `SpanOverlap`
   (point 9). An entry's `next` is read with its fixed fields (point 8),
   and the walk takes it, through point 6, only after the entry has
   passed points 9 to 13.
8. **Each entry's fixed fields** are read from its first record: `next`,
   the vnode and the uniquifier, at the offsets of 5.1, point 8, in the
   byte order of 5.1, point 11.
9. **Each entry's name and span.** The name starts at offset 12 of the
   first record. The decoder searches for the first zero octet one record
   at a time, within that page and within `dir.name_max` + 1 octets of the
   name's start. Before it reads any octet
   of a continuation record, that record must not lie inside the span
   of an entry already decoded:
   otherwise `SpanOverlap` `[OWN]`. No zero octet in the checked range:
   `NameUnterminated` `[OWN]`. While Q7 is open, a terminator in a page's
   last octet gives `NameUnterminated`. This check precedes the name
   checks in point 10. The span is the first record through the
   record holding that zero octet; the octets after it are never read
   (point 5). With point 7's check of the first record, this keeps every
   record in at most one span, whichever entry was reached first. Because
   the search stops at the page's end, a span never crosses a page or
   leaves the object.
10. **Each name** `[OWN]`, from ADR 0004, L1, point 5, and L29, point 1:
    - empty (the zero octet is the first octet): `NameEmpty`;
    - contains `/` (0x2F): `NameHasSlash`, since no layer could present
      it as one path component;
    - an embedded zero octet cannot occur here, since the name ends at
      the first; lookup applies the same rule to the name it is given and
      refuses one that contains a zero octet with `NameHasZero` (5.6,
      point 3);
    - the octets are kept exactly as they are: never normalised, case
      folded, trimmed or decoded as text.
11. **The chain is the name's chain.** The bucket of each name, computed
    as 5.1, point 12 says, equals the bucket whose chain reached it.
    Otherwise `WrongBucket` `[OWN]`: an entry on the wrong chain is one
    that a client looking it up by hash would not find, so a listing and a
    lookup would disagree. An out-of-range bucket, or a high-octet name
    whose two readings disagree, also gives `WrongBucket` (Q1, row 3).
12. **Names are unique.** A name, compared as raw octets, that appears in
    two entries is `DuplicateName` `[OWN]`: lookup could not choose, and
    the exact-match rules of ADR 0004, L25, point 4 and L29, point 4 rest
    on an exact name naming one entry.
13. **`.` and `..`** `[OWN]`:
    - more than one entry named `.`, or more than one named `..`:
      `DuplicateName` (point 12);
    - an entry named `.` whose identifier is not the own identifier:
      `DotWrong`;
    - At all four recorded roots, `..` names the directory itself;
      in the two nested directories it names the parent
      `[B3, B4: OBSERVED (12.1, P6, P9)]`. If
      `..` carries the own identifier,
      accept it when `is_volume_root` is true and return `SelfEntry`
      when false. Q1, row 4 limits when the caller may mark a root.
    - A name other than `.` or `..` with the own identifier is
      `SelfEntry` even at a root. A directory cannot be its own child.
    - Neither `.` nor `..` is required (section 13, Q6). Keep each
      when present. How they resolve is outside the decoder (5.6,
      point 3). The chain walk still checks `next` (points 6 and 7).
14. **The result** is the set of entries, each its name's octets, its
    vnode and its uniquifier, ordered by the record index of its first
    record (5.6, point 2). Records no chain reaches are not entries and
    are not read `[OWN]`.
15. **What is not checked here:** whether a vnode or uniquifier value is
    one a fileserver could issue (section 13, Q9), and whether a name can
    be presented and reversed on an operating system: the name codec
    decides that, and an entry it cannot present makes the listing fail
    explicitly (ADR 0004, L1, point 5; L25, point 2), never vanish.

### 5.5 Encoding

Not applicable: the client does not produce directory objects (section 2,
point 2). Tests build objects with a test-only builder written from 5.1,
whose output is checked by hand (10.1).

### 5.6 States and ordering

1. **One decode per object.** A directory object is decoded once, as a
   whole, before any name in it is used. Lookup and enumeration both use
   the one decoded set, never the raw bytes `[OWN]`: so a name that a
   listing shows is a name a lookup finds, and the reverse.
2. **Enumeration order** is by the record index of each entry's first
   record, which is stable for a given object and needs no hash `[OWN]`.
   Cookies and snapshots are specified elsewhere (section 2). The entry
   count that ADR 0016, point 1, compares is the number of entries in the
   decoded set, `.` and `..` included.
3. **Lookup** takes a name as raw octets and checks it before any
   search, by the rules of 5.4, point 10, in this order: an empty name
   is `NameEmpty`, a name containing a zero octet is `NameHasZero`, and
   a name containing `/` is `NameHasSlash`. So the decoder and lookup
   apply one rule `[OWN]`. Otherwise the result is the one entry whose
   name is equal octet for octet, or none. `.` and `..` are entries like
   any other when the object holds them, so lookup finds them and point
   1 holds for them too. The check in 5.4, point 13 does not verify a
   parent. The namespace specification (#80) decides how `.` and `..`
   resolve, including at a volume root. The first mount leaves ascent to
   Linux (first-read-only-mount.md, 5.7). A tree walk never follows either
   stored target `[OWN]`.
4. **Nothing partial survives an error.** A failed decode leaves no
   entries behind, and the object is not used for lookup or listing
   (section 7) `[OWN]`.

## 6. Arithmetic

Every value below comes from the object. Each operation is checked; none
wraps, except the hash, whose wrapping is the defined behaviour `[OWN]`.

1. **Record index to offset:** *r* × `dir.record_size`. *r* is at most
   65,535 (a 16-bit field), so the product is below 2²¹ and fits a 32-bit
   value; it is computed with checked multiplication in `usize`, after
   *r* is checked against the records present (5.4, point 6), so the
   record ends within the length.
2. **Page and slot:** *r* ÷ `dir.records_per_page` and *r* mod
   `dir.records_per_page`. The divisor is a non-zero constant.
3. **Pages and records present:** the pages present are the length ÷
   `dir.page_size`, after 5.4, point 2; the records present are the
   pages present × `dir.records_per_page`, computed with checked
   multiplication in `usize`. Both come from the length, never from the
   page count, and the records present are at most `dir.records_max`
   (5.2, point 1).
4. **Name search end:** the end of the first record's page, (page + 1) ×
   `dir.page_size`, checked against the length and bounded by Q1,
   row 5. A span's last record is the offset of the zero octet ÷
   `dir.record_size`.
5. **The bucket of a name:** multiplication by 173 and addition, modulo
   2³², with explicit wrapping operations, since 5.1, point 12 defines the
   value that way. The final step's subtraction, 128 minus a nonzero
   remainder of at most 127, stays in range. The chosen result is
   checked against `dir.buckets` (5.4, point 11).
6. **The ledger:** each allocation request is added with checked addition
   and compared with `dir.budget` before the allocation (5.2, point 3).
   An overflow is `BudgetExceeded`.
7. **Reads:** every read of a header field, a record or a name octet
   takes a bounds-checked slice of the object (`get`, never indexing),
   so a fault in any check above becomes an error, never a read past the
   object (coding standards rules 1 to 3).

## 7. Errors and failure

1. Every rejection is a value of one error type, `DirError`, with these
   kinds: `BadLength`, `LegacyFormat`, `PageCountMismatch`, `BadTag`,
   `IndexOutOfRange`, `IndexIntoHeader`, `RecordReused`,
   `NameUnterminated`, `SpanOverlap`, `NameEmpty`, `NameHasZero`,
   `NameHasSlash`, `WrongBucket`, `DuplicateName`, `DotWrong`,
   `SelfEntry`, `BudgetExceeded` and `AllocationFailed` `[OWN]`.
   `NameHasZero` comes from lookup only (5.6, point 3).
2. An error carries the kind and the location where the check failed, as
   the table below sets. A location is a position, never a value: a page
   number, a record index that has passed 5.4, point 6, or the object
   offset of a field. An error never carries octets of a name, an index
   that failed 5.4, point 6, a vnode, a uniquifier, a page count or any
   other value read from the object `[OWN]`: names can be sensitive (I1
   §12 says as much), and errors reach logs and events. The `Debug`
   output of a decoded directory or of an entry carries no name either
   `[OWN]`.

   | Kinds | Location |
   |---|---|
   | `BadLength`, `BudgetExceeded`, `AllocationFailed` | none |
   | `LegacyFormat`, `PageCountMismatch` | page 0 |
   | `BadTag` | the page whose tag is wrong |
   | `IndexOutOfRange`, `IndexIntoHeader`, `RecordReused` | the object offset of the bucket head or `next` field that held the index |
   | `NameUnterminated`, `SpanOverlap`, `NameEmpty`, `NameHasSlash`, `WrongBucket`, `DuplicateName`, `DotWrong`, `SelfEntry` | the record index of the first record of the entry being checked: for `SpanOverlap` and `DuplicateName`, the entry reached second |
   | `NameEmpty`, `NameHasZero`, `NameHasSlash` from lookup | none: they describe the caller's name, not the object |
3. No panic is reachable from any input (coding standards rules 1 to 3).
4. A failed decode fails closed: the caller gets the error, and every
   lookup and listing that needed the object fails explicitly; none
   returns an empty or short listing or a made-up entry (ADR 0004, L1,
   point 2) `[OWN]`. What the cache then does (fetching again, marking
   the directory unusable, raising an event) is the cache's
   specification's choice; it never retries the same bytes in a loop.

## 8. Security

Who can change the input: the fileserver; anyone on the network path
while the null security class is in use (M2a reads unauthenticated, so
this is the case at first); and, for a cached copy, whatever the cache's
own integrity rules allow (the cache's specifications).

| What a hostile object tries | What it could gain | What stops it |
|---|---|---|
| An index past the object, into a header, or a page count larger than the object | Out-of-bounds read, a panic, a crash of the daemon | 5.4, points 2, 3 and 6 |
| A cycle in a chain, or two chains joined | An endless walk, a hang | 5.4, point 7; 5.2, point 2 |
| A name with no terminator, or one that runs past its page | A read past the page or the object | 5.4, point 9 |
| Two entries sharing records | One name's octets read as another's fields | 5.4, points 7 and 9 |
| A huge object or many entries | Memory exhaustion | 5.2, points 1 and 3; 5.4, point 2; 6, point 6 |
| A name with `/`, an empty name | A path that means something else to a layer or a tool | 5.4, point 10 |
| A repeated name, a name on the wrong chain | A listing and a lookup that disagree; an ambiguous lookup that a destructive operation could hit | 5.4, points 11 and 12; 5.6, point 1 |
| A `.` naming another directory or an entry naming the directory itself | A loop or a walk into another directory | 5.4, point 13 rejects a `.` naming another directory and a directory as its own child. A walk never follows the stored `.` or `..` (5.6, point 3) |
| A name that cannot be presented on one operating system | An entry silently hidden from one platform | 5.4, point 15; ADR 0004, L25, point 2 |
| A bucket value outside the table | An index past the bucket table | 5.4, point 11; 6, point 5 |
| Names in errors and logs | Leaking a private file name | 7, point 2 |

What the format cannot protect: a server, or an attacker on an
unprotected path, can send a different, well-formed directory. That is
the security class's concern, not this decoder's. The decoder guarantees
only that a well-formed object is read safely and that a malformed one is
refused.

## 9. How the invariants are kept

| Invariant | Kept by | Test that fails if it is broken |
|---|---|---|
| Constraint 4: no panics, checked arithmetic, byte limits | 5.2, 5.4, 6, 7; the compile-time assertions of 5.2, point 4 | the fuzz target (10.4); `decode_rejects_*` cases of 10.3 |
| C4, point 1: `ironafs-proto` is pure, has no I/O and no `unsafe`, and is fuzzed | the decoder is a function of bytes, the own identifier and `is_volume_root` (5.4) | the pure-crate check of `cargo xtask check` (#46); the fuzz target (10.4) |
| C6, points 1 and 3: no code before the text it rests on is reviewed | Status line; ADR 0004, C6, point 3 | review: no decoder merges before the sections it rests on are reviewed |
| C6, point 4, and N31, points 1 to 3: nothing coded from an unconfirmed fact | 5.1's labels and its point 15; section 13, Q1 | review of the capture-backed revision: each constant in 5.1 cites a fixture or an allowlisted passage before code uses it |
| L1, point 2, and L25, point 2: no empty or short listing in place of an error | 5.4, points 13 to 15; 5.6, point 4; 7, point 4 | `decode_rejects_whole_object_on_one_bad_entry` (10.3, R23) |
| L1, point 5, and L29, point 1: raw octets, never normalised | 5.4, point 10; 5.6, point 3 | `decode_keeps_name_octets_exactly` (10.1, G6) |

## 10. Tests

All paths are in the `ironafs-proto` crate, laid out as coding standards
rules 15 and 20 set out. The tests build objects with a test-only
builder, `crates/ironafs-proto/tests/it/directory/builder.rs`, written
from 5.1. The builder and the reference in
`crates/ironafs-proto/tests/it/directory/invariants.rs` write the layout
constants of 5.1 and 5.2 out a second time and take none from the decoder,
so a wrong value in the decoder fails a test. A capture-backed revision
changes both copies `[OWN]`.

These tests prove only that the decoder meets this specification.
Interoperability is shown by fixtures alone. The
capture-backed revision adds reduced, inspected fixtures under
`crates/ironafs-proto/tests/fixtures/directory/`, each with its fixture
provenance (README, "Sources and provenance", rule 4). No fixture or
vector is ever taken from an implementation's test data, and none from
I1's worked example (README, "Test vectors and fuzz targets", point 1).

### 10.1 Golden vectors

In `crates/ironafs-proto/tests/it/directory/golden.rs`. Each object is
built by hand from 5.1 at the offsets given; the derivation is a comment
beside the vector. Names and identifiers are IronAFS's own.

| Id | Object | Expected result | Proves |
|---|---|---|---|
| G1 | One page: page count 1 at offset 0, tag at offset 2, all bucket heads 0 | an empty set | the smallest valid object; 5.4, points 2 to 4 |
| G2 | One page, one entry in slot 13 (record index 13) named `a` (bucket 97: 0x61), head of bucket 97 = 13, `next` 0, vnode 7, uniquifier 9 | `{a → (7, 9)}` | the first record's offsets; the bucket rule's first branch |
| G3 | As G2, plus `ab` (bucket 111) in slot 14 | two entries, `a` then `ab` | enumeration order by first record (5.6, point 2) |
| G4 | Two entries in one bucket, linked by `next` | both, in first-record order | chain walking (5.4, point 7) |
| G5 | One entry with a 40-octet name: first record plus continuation records to the terminator | the full name | spans and continuation records (5.4, point 9) |
| G6 | Names with octets 0x01 and 0x7F, a name with a trailing space and one with a trailing `.`; `caf\xC3\xA9` in bucket 82 and `x\xFF` in bucket 23 (P10) | each name's octets unchanged | raw names (5.4, point 10) |
| G7 | Two pages, page count 2, an entry in page 0 whose `next` points to page 1 slot 1 (record index 65) | both entries | a chain across pages (5.1, point 3) |
| G8 | The name `hello`, whose 32-bit value is 0xCFFB95C8 (at least 2³¹), in bucket 56 | the entry | the bucket rule's second branch |
| G9 | Names of 20, 21, 40 and 255 octets, with the terminator in record 2, 2, 2 and 9 of the span | the four full names | the observed span boundaries (P10) |
| G10 | Non-zero page map, allocation bits, flags and reserved octets, and octets after a terminator | the same set as without them | 5.4, point 5: these fields are ignored |
| G11 | Below a root, `.` naming the own identifier and `..` naming another directory. At a volume root, both naming the own identifier | both entries listed, lookup finds each | 5.4, point 13 and 5.6, point 3 |
| G12 | 25 pages, every entry slot holding an entry of one record, tag 1234 on every page and zero count fields on later pages | the full set, with the ledger within `dir.budget` | 5.2, point 3; 5.4, points 3 to 5; Q1, row 5 |
| G13 | `baacy` on bucket 0's chain | the entry | zero remainder with the high bit set (P10) |

Every vector with an entry places it on its name's chain (5.1, point 12).

### 10.2 Round-trip properties

In `crates/ironafs-proto/tests/it/directory/props.rs`, with the
project's own seeded generator.

1. **P1:** for either value of `is_volume_root`, the builder pairs each
   distinct, valid name with a target allowed by 5.4, point 13.
   Decoding gives exactly those pairs.
2. **P2:** decoding the same bytes twice with the same own identifier
   and `is_volume_root` gives the same result or the same error.
3. **P3:** changing any one octet of a valid object gives either a valid
   set or one of the errors of section 7, never a panic, and a valid set
   only if every check of 5.4 still holds for it.
4. **P4:** changing only ignored fields (5.4, point 5) never changes the
   result.
5. **P5:** lookup of every listed name finds that entry, and lookup of a
   name not listed finds nothing (5.6, points 1 and 3).

### 10.3 Reject corpus

In `crates/ironafs-proto/tests/it/directory/reject.rs`, each as
`decode_rejects_<case>`, asserting the exact error kind and its location
(section 7, point 2).

| Id | Input | Error | Breaks |
|---|---|---|---|
| R1 | 0 octets; 2047 octets; 2049 octets | `BadLength` | 5.4, point 2 |
| R2 | 26 pages (53,248 octets), one over the reader cap | `BadLength` | 5.4, point 2 |
| R3 | page count 0 | `LegacyFormat` | 5.4, point 3 |
| R4 | page count 2, one page present; page count 1, two pages present | `PageCountMismatch` | 5.4, point 3 |
| R5 | page 0's tag 1235 | `BadTag`, page 0 | 5.4, point 3 |
| R6 | page 1's tag wrong in a two-page object | `BadTag`, page 1 | 5.4, point 4 |
| R7 | a bucket head of 64 in a one-page object | `IndexOutOfRange` | 5.4, point 6 |
| R8 | a bucket head of 5 (inside the directory header); of 64 in a two-page object (page 1's header) | `IndexIntoHeader` | 5.4, point 6 |
| R9 | an entry whose `next` is itself, including the root's `..` in G11 | `RecordReused` | 5.4, point 7 |
| R10 | two buckets whose chains reach the same record | `RecordReused` | 5.4, point 7 |
| R11 | a chain of three that loops to its first | `RecordReused` | 5.4, point 7 |
| R12 | a name with no zero octet by its page's end or within the first 256 octets of its name field, whichever comes first, or a terminator in the page's last octet while Q7 is open | `NameUnterminated` before the name checks | 5.4, point 9 |
| R13 | an entry whose first record lies inside another entry's span, once with that entry reached first and once with it reached second | `SpanOverlap` | 5.4, points 7 and 9 |
| R14 | an entry whose span covers another entry's first record | `SpanOverlap` | 5.4, point 9 |
| R15 | a first octet of zero | `NameEmpty` | 5.4, point 10 |
| R16 | `a/b` | `NameHasSlash` | 5.4, point 10 |
| R17 | `a` placed on bucket 98's chain | `WrongBucket` | 5.4, point 11 |
| R18 | The name with octets 0xC3 0xA9 alone (unsigned bucket 112, signed bucket 16) | `WrongBucket` | 5.4, point 11; section 13, Q5 |
| R19 | the name `x` twice, on one chain | `DuplicateName` | 5.4, point 12 |
| R20 | two entries named `.` or two named `..`, including two `..` entries naming the root itself at a volume root | `DuplicateName` | 5.4, points 12 and 13 |
| R21 | `.` naming another identifier | `DotWrong` | 5.4, point 13 |
| R22 | `sub` naming the own identifier with either value of `is_volume_root`. `..` naming the own identifier with `is_volume_root` false (same bytes and identifier as G11's root) | `SelfEntry` | 5.4, point 13 |
| R23 | one valid entry and one entry with `/`, on different chains | `NameHasSlash`, and no entries returned | 5.4, points 10 and 14; 5.6, point 4 |
| R24 | a budget set below what a valid object needs | `BudgetExceeded` | 5.2, point 3; 6, point 6 |
| R25 | lookup of an empty name; of `a\0b`; of `a/b` | `NameEmpty`; `NameHasZero`; `NameHasSlash`; each with no location | 5.6, point 3; section 7, point 2 |

R22 and G11 check both sides of the exception in 5.4, point 13.

### 10.4 Fuzz target

`fuzz/fuzz_targets/ironafs-proto_directory.rs`, named `<crate>_<subject>`
under coding standards rule 20; where `fuzz/` sits rests on ADR 0004's
assumption A12. It decodes arbitrary bytes with an own identifier taken
from the input and each value of `is_volume_root`, and asserts:

1. no panic, no overflow, no out-of-bounds access;
2. the ledger stays within `dir.budget`;
3. on success: every span lies inside one page of the object; no two
   spans share a record; every name is non-empty, without `/`, and
   unique; every name's bucket is the bucket that reached it. Only `.`
   and, when `is_volume_root` is true, `..` may carry the own identifier.
4. the same input always gives the same result.

Its seed corpus is the golden vectors and the reject corpus.

### 10.5 Acceptance cases

Not applicable: this is a protocol specification; sections 10.1 to 10.4
are its tests. Interoperability is shown by the capture-backed revision's
fixtures (section 13, Q1).

### 10.6 Gaps

- Section 13, Q1 governs which vectors can check observed layouts (#51).
- Two one-page fixtures from B3 are tracked under `crates/ironafs-proto/tests/fixtures/directory/`.
- Write vectors and cases for a waiting claim when its Q1 row opens.
  Until then its tests assert the refusal.

## 11. Revisit if

From the working decisions this rests on:

- ADR 0004, C4: "a boundary below forces a dependency that point 4
  forbids, or the first implementation of a crate shows it has no content
  of its own."

This specification's own choices:

- a capture shows any value in 5.1 is other than stated: 5.1, the caps of
  5.2 and the vectors of 10.1 change together;
- a supported fileserver sends a page count of zero (Q3), pages past the
  page count (Q4), or a page within the count whose tag is not `dir.tag`
  (Q4): 5.4, points 3 and 4 gain a tolerance, with its source;
- a supported fileserver sends an entry on a chain other than its name's
  bucket, or two entries with one name: 5.4, points 11 and 12 are
  reconsidered, since rejecting them would make a real directory
  unreadable;
- a supported fileserver sends `..` naming its own directory outside a
  volume root (Q6). Revisit 5.4, point 13 and R22.
- an independently provenanced edition of an older AFS document that
  describes the format is found (Q10), or I1's passages are allowlisted
  (Q11).

## 12. Sources

The ids are this page's own. B2 here is B3 of [vl-fs-read.md](vl-fs-read.md).

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| I1 | SPECIFICATION | T. Keiser, "AFS-3 Directory Object Type Definition", Internet-Draft draft-keiser-afs3-directory-object-00, 2012-04-23, expired, register of editions row E3 ([README](README.md)), <https://datatracker.ietf.org/doc/draft-keiser-afs3-directory-object/>. A lead only: no passage is allowlisted (register row E3), so every fact taken from it is UNVERIFIED. Its Appendix B is excluded by name. | 3, 5.1, 5.3, 5.4, 7 |
| F1 | DOCUMENTATION | OpenAFS, `fileserver(8)` reference page, section "Cautions", register of editions row E4 ([README](README.md)), <https://docs.openafs.org/Reference/8/fileserver.html>. A lead only (README, "Sources and provenance", rules 11 and 14). | 5.1, point 14 |
| D1 | DECISION | [ADR 0004](../adr/0004-architecture.md): constraint 4; C4, C6, C22 ([part 1](../adr/0004-architecture-1-core.md)); L1, L24, L25, L29 ([part 2](../adr/0004-architecture-2-os-layers.md)); N31 ([part 4](../adr/0004-architecture-4-negotiation.md)); A12 | 1, 2, 5.4, 7, 9, 10, 11 |
| D6 | DECISION | [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), point 1 | 2, 5.6 |
| D2 | DECISION | [ADR 0001](../adr/0001-licence-and-dont-copy.md), "Don't copy" and "Test tools and test data" | 10, 12 |
| D3 | DECISION | [Coding standards](../coding-standards.md), rules 1 to 3, 15 and 20 | 6, 7, 10 |
| D4 | DECISION | [XDR profile](xdr.md), 5.2, point 9, for the ledger's method | 5.2 |
| D5 | DECISION | The namespace specification (#80) owns the root's identity (Q1, row 4; Q6). | 5.4, 5.6, 13 |
| B1 | OBSERVED | [First file read by the lab prototype](../reviews/2026-12-22-462-first-file-read.md#contradictions-found-earlier-not-by-these-runs), 2026-12-22, directory row and “Limits” | 5.4, 12.1, 13 |
| B2 | OBSERVED | [Second lab session](../reviews/2026-12-23-462-second-read.md), 2026-12-23, “Runs”, “How it was checked”, the directory rows of “What the runs say about the specifications” and “Limits”: three recorded reads by name | 5.1, 12.1, 13 |
| B3 | OBSERVED | The stock client's first two recorded campaigns, 2026-12-08 and 2026-12-12, whose venue and reading [vl-fs-read.md](vl-fs-read.md), 12.1 records as its B4 and B5 ([record](../reviews/2026-12-25-65-read-gates.md)): seven fetched directory pages | 5.1, 5.4, 12.1, 13 |
| B4 | OBSERVED | The stock client's directory and first-request results on 2026-12-26 UTC, with page, entry and bucket comparisons reduced from the same recordings | 5.1, 5.4, 12.1, 13 |
| O | OWN | Every point tagged `[OWN]`, with its reason in place | 5, 6, 7 |

No source code, test data or interface definitions of any AFS
implementation were read for this specification, and none are cited. No
copy of the 1991 AFS-3 programmer's references was used: the only copies
found sit in, or were relocated from, an implementation's repository,
which README rule 10 bars (section 13, Q10). I1 and F1 are cited for
facts only, in IronAFS's own words; neither is quoted, and no figure,
constant name, example or code from either is reproduced. The constant
names in this specification are IronAFS's own.

### 12.1 Observed behaviour

**B1 (record INSPECTED).** Two models read the stock client's
2026-12-08 recordings with the maintainer's permission and agreed on
these findings, while ADR 0001 and the specifications' README still
state the stricter rule
([B1](../reviews/2026-12-22-462-first-file-read.md#contradictions-found-earlier-not-by-these-runs)).
In all three directories, each a volume root, `..` names the directory
itself `[B1: OBSERVED]`.

The EXECUTED file reads of 2026-12-22 used one server release and did
not exercise directories. B1 gives no verified release number, client
system or capture tool for the earlier readings. A reduced directory
fixture is MISSING (Q1). So B1 is no fixture under README, rule 14, and
nothing is coded from it.

**B2 (EXECUTED).** In the night after 2026-12-22, a program that is
never shipped and never merges read one known file by a volume name
and a file name, in three recorded runs in the same lab, each from
freshly reset machines. It fetched the whole directory, 2,048
octets, before it first asked for the file. The file server
was released software run as a black box, so the directory's bytes
are that server's. A separate checker compared each recording with
the program's log: the identifier the program asked for is the one
the checker itself found in the recorded page. No model read a
recording.

Its limits are the record's own. The record marks the release and the
tools MISSING. The session's own logs, kept in the private campaign
record, hold most of it; INSPECTED on 2026-12-24 by fixed patterns, and
not shown by the record. It is the same in all three runs: both file
servers ran OpenAFS 1.8.16.1-1 (Debian package), the capture tool was
tcpdump 4.99.6 with libpcap 1.10.6, and the client's kernel was
7.1.8+deb14-amd64. The version of the client's distribution is MISSING.
The checker had not passed its last review, and the maintainer ruled
that its result counts. One page, one server release, and names of at
most 19 octets in the program's own tests. Neither the program nor the
checker applies the rules for `.` and `..`. While the version is
MISSING, these runs are no fixture under README, rule 14, and nothing is
coded from them.

**B3 (EXECUTED recordings, read on 2026-12-24).** The runs are
`P20261208T150938Z-c5e368826004` and `P20261212T115248Z-485b3400dc54`.
Their venue, releases, known
values, the program that read the recordings and the limits of that
reading are those of [vl-fs-read.md](vl-fs-read.md), 12.1, B4 and B5,
and its locators are used here: a window, then "C" and the pcap
record index of the first packet of the call that fetched the page.
No model read a recording; a model read the program's table of
header fields, bucket heads and entries. The names are the lab's
synthetic file and mount names. B1's earlier readings of the first
run agree with this one at every position.

| Page | Fetched in | Entries besides `.` and `..` |
|---|---|---|
| 1 | first run, 001 C24 | 2 mount objects: names of 8 and 9 octets |
| 2 | first run, 001 C58 | 1 mount object: a name of 4 octets |
| 3 | first run, 001 C75 | 3 files: names of 7, 7 and 9 octets |
| 4 | second run, 001 C24 | as page 1, the same volume made again |
| 5 | second run, 001 C58 | 2 mount objects: names of 4 and 5 octets |
| 6 | second run, 001 C75 | 20 files: names of 7 to 15 octets |
| 7 | second run, 004 C20566 | 4 files: three names of 12 octets and one of 17 |

Pages 1, 2, 4 and 5 are the roots of two volumes that hold mount
objects; pages 3, 6 and 7 the roots of the volumes the lab filled with
files. Each was the root directory of its volume, and each was fetched
whole in one reply of 2,048 octets.

1. **P1. Header.** Octets 0 to 3 of each page were 00 01 04 D2: a
   count of 1 and the tag 1234. Seven pages.
2. **P2. Chains.** Walking from each nonzero bucket head by `next`
   reached 4, 3, 5, 4, 4, 22 and 6 entries, which is every record
   that holds a name, each once. Three chains held two entries
   (page 3: record 17 then 16; page 6: 33 then 20, and 29 then 19); in each
   the entry made later came first. Every other chain held one.
3. **P3. Identifier words.** Entries took records in the order the
   lab made them, from record 15 on, and their two words were (2, 2),
   (4, 3), (6, 4) and so on in that order. The file service's replies
   to those words, in that order after the volume id, had the logged
   size of the file of that name, for the 27 files of pages 3, 6 and 7;
   the same held for the 5 mount objects, by the length of their
   contents.
4. **P4. Names.** 30 distinct names of 1, 2, 4, 5, 7, 8, 9, 11, 12, 15
   and 17 octets, all of octets below 128. Each ended with a zero
   octet in its first record, and the rest of the record was zero.
   Every record no entry holds was zero throughout.
5. **P5. The bucket rule.** For all 48 entries the rule of 5.1, point
   12, with each octet taken as its value from 0 to 127, gave the
   bucket whose chain reached the entry. 16 of the 30 names had a
   32-bit value of 2³¹ or more, among them names of 5, 9, 11, 12, 15
   and 17 octets. No name gave 128.
6. **P6. `.` and `..`.** In all seven pages record 13 held `.` and
   record 14 held `..`, on buckets 46 and 68, and both held the words
   1 and 1. The file ids the client used to fetch these pages ended
   in the words 1 and 1.
7. **P7. A writer's fields.** Octet 4 of each page header was 0x33.
   The allocation bits were set, lowest bit first, for slots 0 to 12
   and for one slot for each entry, in six pages; in page 7 one slot
   more was set, the one after the 17-octet name's record. The first
   octet of the page map was 47, 48, 46, 47, 47, 29 and 44: 64 less
   the slots marked. Octets 0 and 1 of each entry's first record were
   1 and 0.

Not exercised in B3: an object of more than one page; a name past its
first record; a name with an octet of 128 or more; a rule result of
128; an index or word of 256 or more; a directory below a volume's
root; an empty directory; a second server release.

The capture-backed revision uses synthetic cell names, users, keys and
data in the observation lab (#51). Read raw bytes first. Use a protocol
analyser only as a later cross-check.

**B4 (EXECUTED).** On 2026-12-26 UTC (2026-12-25 local), the closed lab
used three Debian 13 amd64 machines and synthetic cell data. The
server and stock client used OpenAFS 1.8.16.1-1 packages. Tcpdump
4.99.5-2 recorded both ends. No capture dropped a packet and all digests were checked.

1. **P8. First root requests (002).** The stock client's first
   fileserver request for each of seven roots used procedure 132 and
   a file id ending in 1, 1. In the table's order the packet numbers
   were 55, 75, 111, 131, 151, 171 and 238, with volume ids
   536870918, 536870921, 536870925, 536870928, 536870931, 536870933
   and 536870942. The table gives procedure 132 at request 20 for a
   child directory and 65536 at request 28 for its child. It gives no
   file ids for those two requests.
2. **P9. Directory objects (003).** The reply count, the status length
   word and the object length agreed in each single fetch (see
   [vl-fs-read.md](vl-fs-read.md), 12.1, L18). The count field in
   page 0 agreed with length divided by 2,048. Section 3 of the
   supplemental reduction records tag 1234 at octets 2 and 3 of every
   page of each 1-, 2-, 3- and 25-page directory. Every page after
   page 0 had a zero count field.
   [Campaign evidence](../reviews/2026-12-25-65-read-gates.md#round-3)

   | Object | Octets | Page-count fields from page 0 | Links to a higher page | Entries besides dots | Both words match the log | With an identifier above 255 |
   |---|---:|---|---:|---:|---:|---:|
   | `one` | 2,048 | 1 | 0 | 1 | 1 | 0 |
   | `one/two` | 2,048 | 1 | 0 | 1 | 1 | 0 |
   | `p2` | 4,096 | 2, 0 | 10 | 100 | 100 | 0 |
   | `p3` | 6,144 | 3, 0, 0 | 21 | 150 | 150 | 124 |
   | `many` | 51,200 | 25, then 24 zeros | 986 | 1500 | 1500 | 1500 |
   | `names` | 2,048 | 1 | 0 | 10 | 10 | 10 |

   The four-octet words at offsets 4 and 8, read most significant
   octet first, matched the server log's vnode and uniquifier,
   respectively. The names were digested. A file in the deeper
   directory and a file in the 25-page directory were each read with
   procedure 65537, with digests. For an identifier above 255 the table reports
   one status item.

   In volume 536870936 the logged root pair was (1, 1); the two
   nested directories' own pairs were (3, 2) and (5, 3). In each
   the first dot entry was in record 13 on bucket 46 and named the
   own pair. Record 14, on bucket 68, named (1, 1) in `one` and
   (3, 2) in `one/two`: each named its logged parent.
3. **P10. Names and buckets (003).** The crafted listing exited 0.
   Names of 16 and 19 octets ended in the first record. Names of 20,
   21 and 40 octets used one continuation record each; 255 octets
   used eight. None of these spans crossed a page. These are the
   records the name reached through its zero terminator (Q7).

   | Name octets | Recorded bucket | With unsigned octets | With signed high octets |
   |---|---:|---:|---:|
   | `baacy` | 0 | 0 | 0 |
   | `caf\xC3\xA9` | 82 | 82 | 82 |
   | `x\xFF` | 23 | 23 | 23 |

   Both readings use the zero-remainder rule of 5.1, point 12.
   The two calculations agreed with every recorded bucket in the
   six directories, including all 12 entries with dots in `names`.

## 13. Open questions

The questions block the points they name. The lab (#51) supplies
observations unless a question says otherwise.

- **Q1. What the first anonymous read may rest on.** The states and
  what holds beside every row are those of [vl-fs-read.md](vl-fs-read.md),
  section 13, Q1: the hold on `ironafs-proto` and the fixtures, here
  under `crates/ironafs-proto/tests/fixtures/directory/`. The decoder
  also waits for the review of this specification (ADR 0004, C6, points
  1 and 3). The rows rest on B3 and B4. B1 and B2 open nothing (12.1).

  | Row | Claims | State | Evidence | Kept out | Opened by |
  |---|---|---|---|---|---|
  | 1 | Page 0 layout, including offset `r * 32` for its records (5.1, points 2, 3 and 4 to 6; 5.3; 5.4, points 3 and 4) | open | P1, P2, P6 | — | — |
  | 2 | Read the vnode and uniquifier as four-octet big-endian values at offsets 4 and 8. Read the start of the name at offset 12 (5.1, points 8 and 11; 5.4, points 8 and 9) | open | P2 to P4, P9, P10 | — | — |
  | 3 | Bucket check including the zero case of `baacy`, and high-octet names where the two readings agree (5.1, point 12; 5.4, point 11; section 6, point 5) | narrowed | P5, P10 | `WrongBucket` if the signed and unsigned readings differ or the entry is on a different chain. An ordinary non-ASCII UTF-8 name can give different readings. In that case the entire directory fails lookup and listing with `WrongBucket` (section 7, point 4) | An observed bucket that distinguishes the two readings (Q5) |
  | 4 | Check `.` and `..` at roots and below them (5.4, point 13). The caller may mark the full qualified root (volume id, 1, 1) in its cell. A nested `..` may carry the parent pair | narrowed | P6, P8, P9 | A self-naming `..` is `SelfEntry` below the root. The decoder imposes no slot or presence rule and follows neither stored target. The [evidence program](callbacks.md#511-framing-and-registration) marks the directory as a root itself when it asked for the root specified in [vl-fs-read.md](vl-fs-read.md#514-arguments-and-results-per-procedure), point 4 `[OWN]`. The [first read-only mount](first-read-only-mount.md#56-where-the-volume-is) uses this check for either qualified volume, even at an alias or self-mount | Namespace review (#80) for wider namespace use; other releases or different placements (Q6) |
  | 5 | Read through 25 pages, including links to later pages and contiguous name records within one page through 255 name octets (5.1, points 1, 3, 7, 9 and 10; 5.4, points 2 to 9 as they apply to these pages and spans; section 6, points 1 to 4) | narrowed | P1, P2, P9 (including all page tags), P10 | The decoder rejects a length outside 5.4, point 2 with `BadLength`. Fetches apply the ordered checks in VL/FS 5.4, point 9 before decoding the directory. Search through the octet after the first 255 name octets within the page. A longer name or a span without a terminator within that range fails lookup and listing with `NameUnterminated`. While Q7 is open, a terminator in a page's last octet gives `NameUnterminated` before the name checks. Check page 0's count against the length, tag 1234 on every page, and record indexes. Ignore the count field on later pages | Objects above 25 pages, longer or page-edge spans, and unusual headers (Q2, Q4, Q7) |
  | 6 | The reader's own checks, results and errors (5.2; 5.4, points 1, 2, 5 to 7, 10, 12, 14 and 15; 5.5; 5.6; section 6, points 1 to 3, 6 and 7; section 7) | open | `[OWN]` | — | — |

- **Q2. Index byte order.** Both identifier words match the known
  values, including above 255 (P9). The chain walks use big-endian
  heads and links (P2, P9). For separate high-index examples, retain
  a raw bucket head and a raw `next` above 255, each with the record
  index it reached.
- **Q3. The legacy format.** Does any supported fileserver send an object
  whose page count is zero, for example a directory created long ago and
  never rewritten? If so, 5.3 needs a source for that format; until one
  exists, such a directory cannot be read and fails explicitly.
- **Q4. Length and page count.** P9 establishes the equality in the
  recorded objects, tag 1234 on every page and zero in every later count field.
  For a wider limit, record length and all headers in an object of
  more than 25 pages. To change the header checks, show a supported
  server sending pages past page 0's count or an uninitialised page
  within it. Fetching a directory is #65's. Raising the page limit needs
  a name index that does not insert into a sorted vector.
- **Q5. High-octet bucket rule.** The crafted name `baacy` uses bucket
  0 (P10), where I1's subtraction gives 128. Both readings predict
  82 and 23 for the two high-octet
  names. Record the bucket of a name whose readings differ, for
  example the two octets 0xC3 0xA9 alone (unsigned 112, signed 16).
- **Q6. `.` and `..`.** P6 and P9 give the placement and targets at
  roots and below them. To generalise, compare known directory and
  parent ids on another release, recording any absent dot entry or
  different placement. Traversal and namespace root identification
  beyond the lab subset of Q1, row 4 await the namespace review (#80).
- **Q7. Records per name.** Which rule do writers follow: I1's field
  layout or F1's 15-octet rule (5.1, point 14)? The reader does not
  depend on it; a future writer would. One recorded name of 17
  octets had two slots marked, and five of 15 octets one each
  (P7). P10 gives the reader's spans through 255 name octets. The
  writer question needs the allocation bits and free counts for the
  crafted lengths, including 16 and 19. For a wider reader span,
  record a longer name or one ending at a page boundary.
- **Q8. Name contents.** Which octets do supported fileservers accept in a
  name a client creates (control octets, `/`, octets of 0x80 and more)?
  The reader's rules stand either way; the answer tells how often 5.4,
  point 10 fires on real directories.
- **Q9. Identifier values.** Is a vnode or uniquifier of 0 ever valid in
  an entry? Is there a parity or range rule? Until settled, the decoder
  accepts any value (5.4, point 15), and the file service's status reply
  for the target decides.
- **Q10. Older AFS documents.** The 1991 AFS-3 programmer's reference for
  the file server and cache manager interface may describe directories.
  No copy whose provenance is independent of every implementation's
  repository has been found, so none is registered or read (README,
  "Sources and provenance", rule 10). A qualifying edition, if found, is
  registered and corroborated before use.
- **Q11. Allowlisting I1.** I1 is a published Internet-Draft, but an
  expired individual draft at revision -00, never adopted (the AFS-3
  standardisation group's draft list shows its comment period as
  pending), whose own text is not self-consistent (Q5) and disagrees with
  F1 (Q7). This specification therefore allowlists none of it. Whether
  its passages may be allowlisted once fixtures agree with them, or
  fixtures alone are cited, is the owner's decision on clean-room policy
  (ADR 0001; README, "Sources and provenance"). Either way no code waits
  on it: a confirming fixture is itself a route (ADR 0004, N31, point 1).

## 14. Review

The review record is
[2026-11-21-m2a-56-directory-format](../reviews/2026-11-21-m2a-56-directory-format.md).
The prototype's read, B2, has
[its own record](../reviews/2026-12-24-55-rx-facts.md), and so have the
recorded pages with Q1's rows ([record](../reviews/2026-12-25-65-read-gates.md)).
