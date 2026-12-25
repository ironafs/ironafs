<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# State directory

Status: draft (2026-12-21). Raised in issue #61. Amended with the
`Disk` calls that name the root (issue #71): G02, G03, G09, G16, T03,
and section 13, Q1 and Q5 (both decided). Amended with O50.1's amendment
of 2026-12-24: I11, G01, section 11 and Q4.

Kind: format. Class: S. A wrong generation can reuse a credential or
serve cached bytes under the wrong identity. Freezing a version is class R.

## 1. What this implements

The following are the generation invariants of ADR 0004. S4 binds this
section to the firm rule N27.6. The quoted parts of N11 supply the commit
discipline and the boundary with whole-directory loss.

**I01 · S4 (specification item, N27.6 Firm)**

> The specification for the state directory settles how a
>    cell's first generation is committed with a record that the cell was
>    initialised, so first contact and the loss of both copies differ. It
>    must keep N27, point 6: an initialised cell fails closed and its
>    generation is never recreated automatically.

**I02 · N27.1–6 (Firm)**

> 1. Each cell has a provisioned protocol identifier. It is `afs3` by
>    default.
> 2. An unsupported value is refused before any network I/O.
> 3. The identifier is an input to the connection choke point (N7), part of
>    the cache namespace key (C27, C40), the scope of journal dependency bytes
>    (N32), and shown in IPC status.
> 4. Activating another protocol identifier for a cell separates
>    connection, credential, cache and journal identities and fences a
>    same-name reconfiguration, through the generation of point 6. A site
>    that needs a minimum client version for it states one with
>    `min_client_version` (O19). A cell whose protocol identifier changed can
>    never alias connections, credentials, cache or journal with its former
>    self.
> 5. The identifier is never learned from the network.
> 6. **Configuration generation.** Each cell has a configuration generation,
>    kept in the state directory and changed on every change of its protocol
>    identifier, so `afs3`, then another identifier, then `afs3` again is
>    three generations.
>    - (protocol identifier, generation) is part of the key of tokens and
>      credentials (C40), pin records (N9, N11), cache namespaces and pool
>      entries (C27, C40), per-volume capabilities (N42), connections (C30,
>      point 3) and journal record headers (N32).
>    - On a change, handles opened under the earlier generation fail with
>      `Stale`.
>    - The identifier and its generation are committed together, in two
>      checksummed copies with a commit counter (as N11, points 3 and 4).
>      A cell whose first generation was committed is never treated as new
>      again (S4). If neither copy can be read for such a cell, it fails
>      closed: no connection to
>      it is made, requests get `TokenRequired`, never anonymous data,
>      health is "failed" and an audit event is raised, until an
>      administrator resets the cell, which is audited. The generation is
>      never replaced automatically. N2, point 4's carve-out does not
>      extend to this record: only a lost state directory as a whole is
>      N11, point 6's case.
>    - After a deliberate change of identifier, a context that held a
>      marker under an earlier generation of the cell is treated as holding
>      one (N7, point 6's anonymous arm does not apply) until it runs
>      `aklog` or `unlog`.
>    - **Test:** corrupt both generation copies: the cell refuses with
>      `TokenRequired`; pins and markers are kept.

**I03 · N11.3,4,6 (Firm)**

> 3. A new or renewed pin is committed, and acknowledged, only after both
>    copies (point 4) are durably written (C29, point 9), each with a
>    commit counter. Repair takes the valid copy with the higher counter; a
>    lower counter never overwrites a higher one. On a write failure the
>    daemon reports a health error and keeps the active restriction while
>    persistence is uncertain.
> 4. The pin store keeps **two checksummed copies**. One unreadable copy is
>    repaired from the other, with health "degraded". […]
>
> 6. A lost state directory returns the machine to first contact (N14) for
>    pins. For markers (N4) it does so only for contexts created after a
>    verified fresh initialisation:
>    - The daemon creates a state directory only through an initialisation
>      it records in the audit log with the boot it happened in. That record
>      is the first-install or reset boundary. […]

**I04 · N8.3 (Firm)**

> 3. The state directory carries a format version from the first release
>    (M2a in the plan). A release refuses a newer one; upgrades follow O32
>    and O33. Later stores raise it: the marker, then the pin store.

**I05 · C27.1 (Working)**

> 1. **The data store** holds chunks keyed by namespace, then cell, volume
>    and its incarnation, the local file epoch, vnode, uniquifier, data
>    version and chunk index. The namespace is the credential context and
>    its generation, plus the security profile and suite (N39) of the
>    connection that fetched the entry; or the pool, with the cell, its
>    protocol identifier and configuration generation (N27). Through the
>    context (C40, point 3) a private namespace also carries the cell's
>    protocol identifier and configuration generation. A new data version
>    makes old chunks unreachable without touching them.

**I06 · C40.2,3,6 (Firm)**

> 2. A context's local parts are what the operating system **attests** for
>    a request or a connection, never what a caller asserts (C41).
> 3. The cell with its protocol identifier and configuration generation
>    (N27), the AFS identity and the effective identity list complete the
>    context's key. The security profile is not part of it: the profile
>    and suite a call actually ran at (N39) key the connection (C30,
>    point 3) and the cache entries it fetched (C27, point 1). The level
>    recorded there is the one used, never the configured one.
>
> 6. **The durable owner.** A context id and its generation do not survive
>    a daemon restart. What must survive is keyed by the context's
>    **durable owner**: the local account instance (the uid or SID, plus
>    the operating system's evidence that it is the same instance of that
>    account, C41, points 4 and 5), the cell with its protocol identifier and
>    configuration generation (N27), and the AFS identity. It holds no credential
>    generation and no security profile.

**I07 · C29.9 (Working)**

> 9. A record is made durable by writing the file, syncing it, and syncing
>    its directory. Removal is the reverse.

**I08 · O32.5 (Firm)**

> 5. A release that finds a state directory or journal format it does not
>    know (N8, N33) refuses to start, changes none of it, and names the
>    reason. The records are recovered with a release that reads them.

**I09 · O9.1,3–5 (Firm)**

> 1. Audit is a separate stream with its own ids. Only the daemon emits it,
>    and only for operations the daemon observes itself.
>
> 3. Each audit event carries a correlation id, the host, the local user (uid
>    or SID), the AFS principal, the outcome and a sequence number.
> 4. Audit is never dropped silently. When audit events are lost a gap
>    event says so: with the exact sequence ranges where sequences were
>    assigned (O10, points 1, 4 and 8), each marked as a known loss or,
>    where a sink may have received it, an uncertain outcome, and as a
>    possible-loss interval of unknown
>    count for events never admitted before a crash (O10, point 9).
> 5. The audited operations are at least: token set, renewal and loss;
>    authentication failures; ACL changes made through the client;
>    configuration and policy changes; daemon start and stop; adapter
>    authentication failures; journal discards; the start of a debug capture;
>    an administrator's removal of another user's token.

**I10 · O10.2–4,8–10 (Working)**

> 2. The daemon keeps a small checkpoint in its state directory: its instance
>    id, the audit sequence ranges admitted, and the sequence ranges
>    delivered to the sink. Delivery is tracked as ranges, not as one
>    highest value, so a delivery out of order neither hides a loss nor
>    shows a false one. The admitted range is written durably before any of
>    it is delivered. The checkpoint is written atomically, with a checksum,
>    as O19, point 8 says for the last good policy.
> 3. For token set, ACL change and configuration change, the audit event is
>    admitted before the operation's result is returned.
> 4. At the next start, any difference between admitted and delivered becomes
>    a gap event. The record separates confirmed delivery, possible duplicate
>    and possible loss.
>
> 8. Every audited operation whose effect outlives the call (O9, point 5:
>    token set, renewal and removal, ACL and configuration changes, journal
>    discards, the start of a debug capture, an administrator's removal of a
>    token) durably reserves its audit sequence, as an intent, before the
>    effect, and records the outcome after it. At the next start, an intent
>    with no outcome is reported as "outcome uncertain".
> 9. After an unclean shutdown, the next start emits a gap event marked
>    "possible loss" for events with no intent (authentication failures,
>    for example) that had not yet been admitted. Their number is unknown,
>    and the event says so.
> 10. If durable admission is unavailable, every operation that needs it
>     (points 3 and 8) is refused, and health is "degraded" with the reason.
>     Audit fails closed.

**I11 · O50.1 (Working)**

> Audit (O9, O10) for the audited operations M2a performs (O9,
>      point 5), among them the state directory's initialisation (N11,
>      point 6) and the loss and reset of a cell's configuration
>      generation record (N27, point 6): the audit checkpoint (O10,
>      point 2), and, for the initialisation and the reset, a durable
>      audit intent before the effect, which is refused if admission
>      fails (O10, points 8 and 10). The state directory itself comes
>      from outside the daemon: the installer or the service manager
>      makes it before the daemon starts, empty and so without a format
>      marker (N8, point 3). The daemon does not start without it, and
>      never makes one. The initialisation's checkpoint goes into that
>      directory, so the daemon's order is: write the checkpoint with
>      the intent durably, then write the marker, then record the
>      outcome. A directory found at start without its marker is treated
>      as missing (N11, point 6): an intent found in it is reported
>      "outcome uncertain" (O10, point 8), and it is initialised again.
>      A cell whose generation record is lost recovers by the
>      administrator's audited reset (N27, point 6); removing the whole
>      state directory is not the recovery path.

**I12 · N26.3 (Working)**

> 3. Each item in N27 to N31, and each open format in N32 to N47, is weighed
>    for cost **before** it is frozen, never after. Once a format's
>    specification freezes it under the `wire-format` rules, a cost found
>    later is a reason for a new format version, never for dropping a field
>    a released client writes or reads. The gate, for each milestone's
>    shared-core change:
>    - the comparison is the same milestone's build with and without the
>      provision under review, on the same seeded simulator scenarios and
>      the same test cell;
>    - packets, outcomes, errors and fallbacks are identical, except the
>      differences declared for the provision before the comparison;
>    - resource use stays inside the limits the milestone's benchmark
>      specification (O49) declares before the comparison.

## 2. Scope

1. **G01.** This section owns the configuration-generation table. Its
   callers supply a completed initialisation, a valid supported directory
   marker, exclusive `Disk` construction including the parent sync, the
   effective configuration, positive resolution for a new entry and
   audit admission. The marker section handles bootstrap and a directory
   without a marker. Where there is no directory the daemon does not
   start, so neither G01 nor G02 is reached (§13 Q5). Host identity,
   checkpoint, last good policy, authenticated intent, pins and stable
   object incarnations have their own records. No generation operation
   writes them directly.
   This separates the owners of directory entries. [I03, I04, I11, OWN]
2. **G02.** Only the marker section can invoke this hook for a fresh
   initialisation, including reinitialisation after a missing marker.
   Before any mutation, preflight all existing finals by G08–G09 and
   inspect the G16 temporary names. Refuse an unknown format, a link,
   a directory in a file slot or an inconclusive inspection untouched.
   The marker section reports any prior intent as “outcome uncertain”,
   applies N11.6's boot fence and secures a new durable directory
   intent. Refuse on failed admission. Only under that intent,
   sweep G16 temporaries and run W(A), W(B), W(Ea), W(Eb) with
   GA, GA, GE and GE
   (§10.1), even over existing or already empty v1 files. Never adopt
   them. Publish no marker until all four W3 steps succeed. After a
   cut with no marker, repeat from preflight. A valid marker and a
   missing generation file never invoke this hook.
   The daemon never creates the root (§13 Q5). [I03, I11, OWN]

## 3. The design in short

The evidence E names every committed cell and selects the last
committed change. Ea and Eb each hold a complete E. A and B each
contain the live pairs. Each payload can also
describe one change relative to the previous live set. The writer first
reserves a number in Ea and Eb, writes A and B, then changes Ea and
Eb to select the new pair. Losing A and B still leaves the list of
cells to refuse even if one evidence file is lost too.
The index cannot recreate any generation.

## 4. Terms

- **Name** means the configuration parser's `CellName`.
- **Pair** means the provisioned protocol identifier and 16 generation
  bytes. **Activation** is the first commit, a different identifier
  taking effect, or an administrator reset after loss.
- **Stamp** is the table commit number of a cell's last activation.
  **Live** means E requires its pair. **Lost** means E forbids it.
  **New** means positively absent from a valid, recovered E.
- **Base** is the complete live set before a proposed change. **Put**
  inserts or replaces one pair. Each file is a whole image.
- **Decision** is which roster and stamps E selects. **Acknowledgement**
  is success returned after all required barriers. A caller can miss
  the answer to a committed change. **Publication** includes returning
  bytes, granting authority, using a key or allowing a connection.

## 5. Specification

### 5.1 Layout

1. **G03.** In the state-directory root reserve exactly `cfggen-a` and
   `cfggen-b` for the payloads, `cfggen-e` and `cfggen-e2` for
   Ea and Eb respectively, and the `cfggen-t-`
   prefix for exclusive temporaries. Append the daemon's 16-byte
   instance id as 32 lower-case hex digits, a hyphen and a 16-digit
   zero-padded lower-case hex attempt number (58 bytes in all).
   Use validated, single-case names,
   no path from input, no links and no subdirectory. This is the
   durable location required by [D §5.5.6 and Q18]. `Disk` names
   these entries, and no others in the root, by the family
   `Generation` of [D §5.5.2]: the four finals are the records
   `GenerationA`, `GenerationB`, `GenerationEvidenceA` and
   `GenerationEvidenceB`, and a temporary is a `RootTemp` of the
   family, whose name [D §5.5.2] writes exactly so. No path of
   the clean tree reaches them. All unsigned integers are
   big-endian.
   All offsets count bytes from zero. Concatenate fields exactly, with
   no alignment, terminators, padding, flags or reserved bytes. [OWN]

#### 5.1.1 Generation copy

2. **G04.** A and B have the same format and the same bytes at rest
   after success. One change at a time keeps the old set recoverable
   without a second table of old generations. [I01–I03, OWN]

   | Offset | Width | Field |
   |---|---|---|
   | 0 | 4 | magic ASCII `IGEN` (`49 47 45 4e` hex) |
   | 4 | 2 | version `1` |
   | 6 | 8 | copy commit counter `t` |
   | 14 | 8 | base decision `b` |
   | 22 | 2 | base row count `n` |
   | 24 | 1 | operation `0` base only, `1` put |
   | 25 | variable | exactly `n` live rows, then one more row only for put |
   | end minus 8 | 8 | CRC of the preceding bytes |

   A live row is `k:u8`, `name:k`, `stamp:u64`, `p:u8`, `protocol:p`,
   `generation:16` in that order. The protocol is an opaque identifier
   spelled with lower-case ASCII letters and digits, starting with a
   letter. It has no aliases. The current provisioned value is the four
   ASCII bytes `afs3`. All 16-byte strings are representable.

   A row length counts octets only, excluding the length itself.
   All numeric bounds in this section are inclusive. The initial copy
   has `t=b=n=0`, operation 0. Otherwise `0 ≤ b < t`.
   Base stamps are distinct in `1..=b`. The put stamp is `t`. A put with
   an existing base name replaces just that row and must change both
   identifier and generation. A put without a base name adds one live
   row. This also covers a reset, since a lost name has no live row.
   The resulting set fits the live-row cap. A base-only image with
   `t>b` is a repair. It proposes no activation.

#### 5.1.2 Generation evidence

3. **G05.** Ea and Eb use this same complete IEVD layout and G06
   checksum separately. There is no slot field. At rest after success
   their bytes are identical. Their membership and high-water mark
   outlive A and B. Neither holds a pair. [I01, P, OWN]

   | Offset | Width | Field |
   |---|---|---|
   | 0 | 4 | magic ASCII `IEVD` (`49 45 56 44` hex) |
   | 4 | 2 | version `1` |
   | 6 | 8 | highest reserved copy counter `h` |
   | 14 | 8 | selected decision `c` |
   | 22 | 2 | roster count `m` |
   | 24 | variable | exactly `m` roster rows |
   | end minus 8 | 8 | CRC of the preceding bytes |

   A roster row is `k:u8`, `name:k`, `stamp:u64`, `state:u8` (0 live,
   1 lost), `q:u8`, `charge:q`. Zero length is administrator capacity.
   Otherwise `q` is 2–64 including a one-byte binding kind followed
   by an opaque, stable account label unique within that binding.
   Compare the complete charge. Kind 0 is invalid. Linux uses kind 1
   with `q=5` and the attested uid as four unsigned big-endian bytes,
   including uid zero. Refuse admission without a representable,
   trusted uid. Reusing a uid inherits the limit, never authority.
   Other nonzero kinds are structurally opaque. Each further binding
   requires its own distinct kind and canonical encoding before use.
   With a valid marker, a foreign or unknown kind in either valid image
   blocks local use and rewrite (ERR2), even for identical uid bytes.

   Initially `h=c=m=0`. Require `c ≤ h`, distinct stamps in `1..=c`,
   and `c` equal to the largest stamp or zero for no rows. All counts
   include lost names. A reservation can leave `h>c` even when empty.

   **G05a.** Order valid evidence by the unsigned tuple `(h,c,z)`,
   most significant first. Derive `z=1` for a nonempty roster with
   every row lost, otherwise `z=0`. W4 increases `h`. W7 keeps `h`
   and increases `c`. G21 keeps both and takes `z` from 0 to 1.
   From an all-lost roster W7 (including reset) takes `z` from 1
   to 0. The rank still rises because `c` takes precedence.
   Only an audited reset can clear a loss. There is no encoded
   `z`, extra counter or change to the CRC input. Apply G18's
   transition checks as well as this order. [OWN]

#### 5.1.3 Shared checksum

4. **G06.** The last eight bytes of each image are a non-secret CRC.
   Start a 64-bit register at zero. For each received byte exclusive
   of the trailer, XOR it into bits 63 through 56. Repeat eight times,
   saving bit 63, shifting left by one and discarding the outgoing bit,
   then XORing `0x42f0e1eba9ea3693` if the saved bit was one. No
   reflection, augmentation or final XOR. Store the register big-endian.
   This covers magic through the last field including all lengths.
   It detects accidental damage without using the installation key. [OWN]

### 5.2 Caps

1. **G07a.** The following hard limits bound permanent state, read
   buffers and work. The separate allowance for one put lets a full
   table change a pair. A cap applies before iteration, reservation,
   conversion to storage size or allocation driven by that field. [OWN]

   | Name | Limit | Byte consequence |
   |---|---|---|
   | `CELLS` | 4,096 each for `m`, `n` and resulting live count | 4,097 encoded live rows only with replacement |
   | `DISCOVERED` | 3,072 roster rows with non-empty charges | at least 1,024 slots protected from discovery |
   | `ACCOUNT` | 64 roster rows per equal non-empty charge | `q=0` rows count only towards `CELLS` |
   | `NAME`, `LABEL` | `k` 1–253, labels 1–63 | 254 input bytes only with the optional final dot, never on disk |
   | `PROTOCOL`, `GENERATION` | `p` 1–32, generation exactly 16 | live row 28–311 |
   | `CHARGE` | `q` 0 or 2–64, including kind when present | roster row 12–328 |
   | `COPY_BYTES` | 1,274,200 | 25 + 4,097 × 311 + 8, minimum 33 |
   | `EVIDENCE_BYTES` | 1,277,984 per evidence file | 24 + 4,096 × 264 + 3,072 × 64 + 8, minimum 32 |
   | `COUNTER` | 18,446,744,073,709,551,615 | unsigned 64-bit, no wrap |
   | `DECODE_BYTES` | 4,194,304 per decoder | includes its input and owned working storage, excludes caller's other images |

### 5.3 Versions

1. **G07.** Directory version 1 includes these records, host identity,
   checkpoint and last-good policy. The directory marker has its own
   section. The authenticated-intent marker and later the pin store
   raise the directory version. Readers and writers here support
   generation and evidence version 1 only. There is no older version.
   No extension is skippable. Preserve version 1 in later supported
   directories or migrate it by an explicit, tested, lossless version
   rule. Never drop and rebuild. The generation record is never
   retrofitted. No cache or connection key changes shape later to add
   this pair. This promise does not fix every other field forever.
   [I02, I04, I08, P]
2. **G08.** Preflight the directory and all final records before any
   mutation, repair, fresh commit, audit write or temporary sweep.
   A recognised record magic with a complete version other than 1,
   including zero, stops startup or use with `UnknownFormat` and its record
   and version. Stop even beside a good peer or a bad checksum. Leave
   all bytes untouched. The same holds for an unsupported directory
   version. Recover with a release that reads it. A damaged magic in a
   known version's reserved slot is corruption. All writers must raise
   the directory version before installing an incompatible layout, so
   a missing header cannot license a downgrade. [I04, I08, OWN]

### 5.4 Decoding

1. **G09.** Read fixed final names only: `Disk::read_root` takes a
   record and cannot be given a temporary. Use it with
   `ReadRange::Whole { max }` set to the corresponding byte cap. For
   preflight, request a six-byte `Part` at offset zero for each final
   file. Apply H1 immediately to every available prefix, including
   each whole read's. Otherwise classify by the whole read, subject
   to path hazards.
   On `Whole` returning `TooLarge`, even at run time, repeat that
   `Part` probe before classification. If it fails or is short, block
   mutation until the version can be checked. A probe is never a
   second vote. No read grows a buffer from a claimed length.
   Use this order for every input, including wrong-slot records.
   [I08, D §5.5.1, OWN]

   | Id | First applicable check | Result |
   |---|---|---|
   | H1 | At least six bytes, either `IGEN` or `IEVD`, big-endian version other than 1 | `UnknownFormat` by G08, regardless of slot, length or CRC |
   | H2 | Image exceeds the slot cap, including `Whole` returning `TooLarge` | `TooLarge` |
   | H3 | Shorter than the slot minimum | `Truncated` |
   | H4 | Magic differs from the slot's | `Magic` |
   | H5 | G06 CRC over all received bytes before the trailer differs from the stored CRC | `Checksum` |
   | H6 | Otherwise | Check the body by G10 |

2. **G10.** Validate counts, operation, counter relations and the
   minimum remaining bytes for all declared rows. Walk once with a
   checked cursor and borrowed slices, excluding the trailer. At each
   field check availability of the width, then any length against its
   cap and the remaining bytes before consuming its value. Check state,
   protocol syntax and exact exhaustion. Only after this structural
   pass materialise bounded rows, using `CellName::new` and demanding
   byte equality with `as_str()`. Require strictly increasing unsigned
   name-byte order in each base and roster. Validate the one separate
   put against its base. Check stamps, post-put count and G05 charge encodings,
   including both quotas. Use bounded sorted indices for uniqueness
   and charge totals. Reject the entire image on any error. Never
   skip a row, normalise disk input or accept a trailing byte. A
   structurally valid identifier unknown to this build is preserved.
   It cannot activate a connection. If the committed identifier is
   unsupported, hold that cell closed with `UnsupportedProtocol`.
   Never replace it just because the default is supported. [I02, C, OWN]

### 5.5 Encoding

1. **G11.** Apply G03–G10 to values before emission. Encode exactly
   one representation, in ascending order with the put last and the
   CRC over the emitted prefix. Reject every value the decoder would
   refuse, including unsorted input and impossible transitions.
   The storage codec can preserve an opaque protocol during repair.
   Only validated configuration can propose a new pair. These rules
   make byte comparison meaningful. [I02, OWN]

### 5.6 States and ordering

#### 5.6.1 Names and changes

1. **G12.** Accept only `CellName` at every boundary, including
   configuration, discovery, namespaces and connections. Its single
   constructor rejects empty input and two or more final dots, strips
   one optional final dot, requires 1–253 remaining bytes, splits at
   dots and requires labels of 1–63 ASCII letters, digits or inner
   hyphens. It folds ASCII letters to lower case. No underscore.
   Internationalised names must already be ASCII and receive no further
   IDN validation. Respect configuration's duplicate-spelling failures.
   Never key by a spelling, alias, address or DNS target. [C §5.7, P]
2. **G13.** Refuse unsupported effective identifiers before network I/O.
   The default and sole supported value is `afs3`. No network input
   sets it. Consult membership and the loss gate before discovery.
   For a new name require a current positive result yielding usable
   database server addresses from the effective configuration, classic
   inputs or permitted discovery in that order. A listing, a bare
   header, a denied or negative result, an expired answer, a timeout
   or an empty address set creates nothing. Resolution needs no
   connection to the cell. Recheck source, resolution and policy when
   serialising the insertion. [I02, C, P, OWN]
3. **G14.** Under the single writer, look up the canonical key again.
   Reuse one committed slot across all accounts. A trusted configured
   cell as defined by [C schema §5.2.2 point 1] uses administrator capacity
   on first insertion. Every other insertion must have a trusted
   charge. For `q=0` only `CELLS` applies. In this order reject a new
   row if it would exceed `CELLS`,
   `DISCOVERED` or `ACCOUNT`, with `GenerationTableFull(global)`,
   `GenerationTableFull(reserve)` or `GenerationTableFull(account)`.
   Raise a health warning and return `NoSpace` at the filesystem
   boundary. Neither the caller's privilege nor a hint confers
   configured status. The first charge never moves. Removal from
   configuration, a change of source, reset, cache eviction and
   loss free no slot. Existing rows can change at capacity. Permanent
   charges prevent cycling names to defeat a limit. [P, I01, OWN]
4. **G15.** Draw exactly 16 fresh bytes with one successful production
   `Rng::fill` per activation. Discard the startup probe. A failed
   probe refuses startup. A failed fill discards all bytes, including
   any prefix, fails the operation closed and commits no change to
   A, B, Ea or Eb. No fallback, truncation, counter derivation or automatic
   retry. Treat equality with a known current generation on change
   as an entropy failure. Keep all bits of a successful draw. A reset
   cannot compare with vanished data. Uniqueness against unavailable
   history relies on independent randomness. [P, R, OWN]

   A first resolved insertion, every effective identifier change
   (including return to an earlier identifier) and an authorised
   reset each require a draw. Ordinary restart, unchanged reload,
   repair, address or route changes, token renewal and an unchanged
   rewrite require none. Do not coalesce distinct effective changes.
   Serialise effective activation with the writer. Once a change is
   required, fence old use until the correct pair is available. A
   refused change cannot silently serve through the old configuration.

   Show the effective identifier in IPC status. Require the committed
   pair at the single connection check, including on failover.
   Bind the pair to the cell in credential contexts and durable
   owners, tokens, connections, private and pool namespaces, per-volume
   capabilities, pin scope and journal headers. Keep the separate
   credential and network generations. At the change fence, retire old
   authority, reject queued sends and late completions, exclude cached
   replies and make old handles `Stale`. Check again before publication.
   Apply the same separation on reset. Preserve pins and markers.
   Carry a prior marker's restriction across the change until that
   context runs `aklog` or `unlog`, still subject to the other marker
   rules. [I02, I05, I06]

#### 5.6.2 One writer and a decision

1. **G16.** One operation owner serialises recovery, repair, admission,
   loss, change and reset across the whole table. Keep readers behind
   the affected gate. No core lock spans a `Disk` call. The root's
   writer [D §5.5.6] holds the one `RootWriter` and runs every plan at
   the root one at a time across families, and this owner hands it each
   `W(X)`. A failed root sync leaves every
   uncovered change uncertain, including earlier plans' changes. Use
   only the following pure `RootPlan` for each replacement `W(X)`, which
   `RootPlan::durable_replace` builds, executed
   in order by operation code. [I07, D §5.5.3–7, OWN]

   | Step | Call and postcondition |
   |---|---|
   | W1 | With a fresh `RootTemp` per attempt, `create_root(tmp, bytes)` exclusively writes a new daemon-only file and syncs the writing handle. A short or failed write or failed sync never proceeds. |
   | W2 | `rename_root` of the `RootReplace` built from the record X and `tmp`'s instance id and attempt replaces the binding in the root. |
   | W3 | `sync_root()` on the held root handle must succeed before the next replacement. |

   Stop the plan on any error. A failed rename may have applied.
   Never retry a sync as proof. Ignore temporary files as evidence.
   Before preflight obtain the daemon's startup instance id [L].
   Use one checked u64 starting at 1 for that run, shared by all G16 calls.
   Spend a number before every W1, including retries, repairs and
   failed attempts. Never reuse a name within a boot, including
   across restarts or after cleanup. This relies on distinct random
   run ids across starts. Stop on missing id, detected reuse, counter
   exhaustion or `Exists`. No generation draw supplies a name.

   At startup after G08, page `list_root(page, 64)` from
   `RootPage::First(Generation)` by `RootPage::After` of the last
   returned temporary to exhaustion. The call returns only G03's
   exact temporary grammar, and no other entry of the root. Inspect
   before cleanup, refusing a path
   hazard (a kind other than `File`) or a name bearing this run's id.
   Never follow a link.
   Subject to G02 at bootstrap or G18 on open, sweep only regular
   matches in a second paged pass under the writer, each by
   `remove_root` then `sync_root`. A failed cleanup stops the plan. A removed name
   can reappear after a crash. No later create depends on its absence.

2. **G17.** Start from a recovered table. Check the pending operation,
   including G21–G24 for reset, and that `h+1` fits. Under the writer
   reserve a durable audit intent before any durable effect. Obtain
   G15's draw only after that intent is admitted, and before any table
   write. Let `s=h+1`. Perform exactly
   these steps. Each replacement requires a separate W1–W3. For
   W4, W7 and G21 use `D(R)` to install one complete evidence image
   R. Run `W(Ea,R)` then `W(Eb,R)` with identical bytes and stop
   on any error. Only start a logical change from matching freshly
   committed copies. G20 gives the recovery order. [I01–I03, I10, OWN]

   | Id | Image | After success |
   |---|---|---|
   | W4 | `D(Er)` with only `h=s` changed | Both reservations precede W5. `c`, charges, loss and membership are unchanged. |
   | W5 | `W(A)` with `t=s`, `b=c`, the full current live set and one put stamped `s` | The base remains selectable. |
   | W6 | `W(B)` byte-identical to W5 | Both payloads are durable. The put still has no authority. |
   | W7 | `D(E1)` with `h=c=s`, the target live at stamp `s`, its original charge or the new insertion charge, all other roster rows unchanged | Both decisions select the put. |

   W7 is the only transition that makes a name known or activates a
   new pair. It cannot even start until W5 and W6 have succeeded.
   One readable E1 can require completion, even after an uncertain
   rename. The activation commits only when both evidence files
   durably select it, in W7 or by G20. Until then it is tentative.
   An interrupted caller gets no success. Publication and a success
   reply require both evidence barriers, the subsequent audit outcome
   and the publication checks. After W7 withhold publication
   until the outcome or restart reconciliation is itself durable.
   Keep the full copy bytes, including the base, until a later
   numbered operation. Never edit a row in place. If a deadline ends
   the caller's wait, drain the writer before allowing a successor.
   Do not report a failed or uncertain plan as successful.
   A failed W4, W5 or W6 cannot select a put. Failure before the
   first W7 rename leaves only a proposal. Once either W7 rename
   may have applied, never give a definite rejection that recovery
   could contradict.

3. **G18.** At startup and after any uncertain write take a new
   snapshot under the writer. Preflight G08 across all four files.
   Read Ea and Eb independently by G09–G10, including CRC, canonical
   names, stamps and quotas. Record each result. For a single I/O
   error retry the affected read once before repair, applying G08
   again. Use any recovered image in the comparison. A path hazard,
   unresolved version probe or resource failure stops mutation. Apply
   ERR1 and binding refusals before repair, even beside a good peer.
   Use EV0 only when neither evidence file can supply a valid image.

   In the same incarnation reject any valid evidence image outside
   the writer's possible outcomes as `EvidenceConflict` before acting
   on EV1–EV4, even during an unfinished repair. Check each slot's
   exact bytes against prior observations and the replacements that
   could have applied to that slot. An uncertain rename permits its
   prior or intended binding until observation resolves it. Neither
   a read error nor a failed sync erases a known outcome.
   Reject an unexpected forward change, rollback to an old empty
   index or regression of a slot already seen at R, even if both
   files now agree. A previously unreadable peer may still be
   discovered before ER2 replaces it, subject to these checks.
   Recompare it under G18a.

   | Id | Evidence read | Selection before payload projection |
   |---|---|---|
   | EV0 | Neither file valid because each is missing, corrupt or unreadable | `EvidenceUnavailable`. ERR2 for the whole table. |
   | EV1 | One valid, peer absent or definitively invalid | Select the survivor. Degraded, repair by G20. |
   | EV2 | One valid, peer still hidden by a read error | Select the survivor subject to the checks below. Degraded, use G20's ER2 order. |
   | EV3 | Two valid and byte-identical | Select that image once. |
   | EV4 | Two valid, different ranks | Select the higher G05a rank only for a transition below. Degraded, repair by G20. |
   | EV5 | Equal rank with different bytes, or an impossible transition | `EvidenceConflict`. ERR2, no tie-break by path, merge or repair. |

   **G18a.** In EV4 require exactly one of these steps from the lower
   to the higher image. All fields other than the stated differences,
   derived counts and checksum must match. Check the ordered rows
   directly, without assuming the survival of either payload.

   | Id | Allowed difference |
   |---|---|
   | EA | W4 or EV2 reservation. Only `h` increases by one. |
   | EB | W7. Same `h`, old `c<h`, new `c=h`. Exactly one row becomes live at stamp `h` by insertion, change or reset. An existing charge is unchanged. |
   | EC | G21. Same `h,c`, at least one old live row, precisely all old live flags change to lost. |

   W4, W7 and G21 each start from matching evidence. Only recovery
   can act on a split. Repair never combines rows. In particular, no
   higher rank can remove a name or charge. On an interrupted repair
   or G21 loss write apply G20b.1 here, before the high-water check
   and G19. Use the resulting selection throughout. An impossible
   reservation (`t>h` in either well-formed payload against the
   selected E) is also `EvidenceConflict`.
   Check a single survivor too. Never use A or B to infer membership.
   On normal startup open, run G16's temporary sweep only after G08
   preflight, selection, binding-kind checks, the `t ≤ h` check and
   checkpoint availability all pass. Under ERR1 or ERR2 delete nothing.
   Also check the finals at run time. Before granting a new use of
   the table (including a connection, a cache hit or a mutation),
   compare all four bounded reads with the images established by the writer.
   Identical bytes in the same incarnation after successful barriers
   need no rewrite. A read fault or disagreement closes the gate and
   enters recovery on that observation. Never restore a missing pair
   from memory. Order the check with the writer, recheck the gate
   before replying and fence in-flight use on loss. The observation
   point is the read. There is no assumption of instant notification
   of damage between reads. Account for these reads in T19.
   With no live rows, compare E and apply G08 and the high-water
   check. There is then no expected pair image to compare or repair.
   For each structurally valid payload use exactly this projection.
   [I01–I03, D §5.5.7, OWN]

   | Id | Relation | Selected rows |
   |---|---|---|
   | V1 | Initial copy and `c=0` | Empty |
   | V2 | `t=c` and operation put | Base with the put applied once |
   | V3 | `b=c<t≤h` | Base alone, even if a put is present |
   | V4 | Anything else | Ineligible |

   Require exact equality of the projected names and stamps to E's
   live names and stamps, neither extras nor omissions. No lost name
   is live. Never fall back to a previous decision. When E has no
   live names it independently establishes an empty live set. Ignore
   all payloads for authority then, including remnants of a lost set.
   Keep the high-water check and version guard. Never infer that the
   roster is empty from this case.

4. **G19.** With live names, compare whole, structurally valid payloads
   of equal `t` before picking a side. Different bytes are
   `GenerationConflict`. There is no winner. Treat the set as
   unavailable under G21, preserving both files until an authorised
   later write. Otherwise take the greatest `t` among eligible
   images. Equal identical images are one choice. When none qualifies,
   enter G21. When only one qualifies, or counters differ, show
   degraded health and repair from the winner. An invalid checksum,
   a missing file, size or parse error or read error disqualifies that
   copy. A path hazard also blocks writes to it. An invalid peer never
   cancels G08. [I02, I03, OWN]

5. **G20.** A recovery read decides only what to commit. Determine
   G19's result from that snapshot and fence any loss immediately,
   before repair. Keep the observation even if reads later succeed.
   Withhold all use until the following steps succeed in this
   incarnation. Reread all finals after any failure. Recovery never
   acknowledges a failed plan.

   **G20a.** First establish both evidence files under fresh
   identities. Each call below runs a complete G16 replacement,
   including its own W3. Let S name the selected slot, P its peer
   and R the selected image. For equal images use Ea then Eb.

   | Id | Input | Replacement order |
   |---|---|---|
   | ER1 | EV1 or EV4 | `W(S,R)` then `W(P,R)`. Preserve every selected byte, including `h`. |
   | ER2 | EV2 | `W(S,R)`, then `W(P,R+)`, then `W(S,R+)`. R+ is R with only `h` advanced by one and CRC recomputed. Use R+ thereafter. |
   | ER3 | EV3 | `W(Ea,R)` then `W(Eb,R)`. Never treat agreement as proof of prior sync. |

   **G20b.** Always anchor the selected evidence slot first, even
   when its peer is missing. Replace atomically with identical bytes.
   Never unlink it. A failed plan leaves its old binding or another
   whole copy, subject to the original binding's durability. This
   fresh W3 protects the selection before it can spread. For example,
   one slot can show `h+1` after a failed sync over `h−1` while the
   other durably holds `h`. Repairing that other slot first would
   allow `h+1` beside `h−1` after a crash. Payload repair below has a
   different order because a proposal also carries the old base.

   ER2 handles a peer that could hide a later write. W4, W7 and
   G21 cannot advance just one slot twice. ER2 first stabilises S,
   then advances only P until its W3 succeeds.
   Thus a hidden peer can be at most one step ahead of S.
   At the same `h` it may be W7 or G21. At `h+1`
   it can only be the identical reservation R+ (EA). Neither W5
   nor any decision at that next number could have started. Spend
   that number even if the peer was merely unreadable. Check `h+1`
   before writing. Never wrap or write a lower or equal-but-different
   rank over that peer. A failed ER2 retry from R, with the advance
   hidden, produces the same R+. If R+ itself is selected, its slot
   must pass its own fresh W3 before any further advance.
   The bound assumes only G28's writer changes the files. Outside
   that model ER2 may overwrite a hidden equal-rank conflict that
   would give EV5 if readable.

   An unseen, single tentative update cannot have been published.
   A visible higher decision always wins under EV4. Never discard a
   remembered loss or roll back a known committed roster by invoking
   EV2. If another read reveals a peer before replacement, repeat
   selection with it. Loss of one file after a two-file commit
   cannot remove evidence of that commit from the other.

   **G20b.1.** Under the same writer retain the exact verified
   selection R and its source slot for an unfinished evidence repair.
   As soon as ER2's `W(P,R+)` passes W3, replace that selection with
   R+ and its source P, before attempting `W(S,R+)`. For an unfinished
   G21 `D(El)` retain El with original slot Ea from the start.
   On failure reread all finals and apply G18 first. If only the
   lower slot now validates, require it
   to be R's direct G18a predecessor. The writer must also know
   from the attempted steps that no image higher than R can be in
   the other slot. In this case keep R selected and use ER1 even
   under EV2, writing R at its original slot first. Otherwise a lower-only
   result gives `EvidenceConflict`. EV0, G08 and all other preflight
   refusals still stop the retry.
   Never carry this snapshot across a restart or use it to restore
   a payload.

   **G20c.** After both evidence barriers persist any G21 loss in
   both slots before unrelated work. Stabilise the checkpoint under
   the same fresh-commit rule and reconcile G22–G24. Before publishing
   any live row replace both payloads afresh. Use the resulting `h`
   for the following rule.
   With identical good images or a winner at `h`, preserve the winner
   byte for byte including any inert put. In every other case the
   winner is below `h` and a higher copy could exist, even behind
   a read error. Never copy the lower counter over it. Use W4 with
   `s=h+1`, then write the selected live base with `t=s,b=c`,
   operation 0, to both. Leave `c` unchanged. This consumes a counter,
   never a generation. Repair the ineligible or lower peer first, then
   the winner. For identical images use A then B. Never overwrite
   the sole good image before another durable image represents the
   same live set. No new activation reuses an inert put. [I03, D §5.5.4,6,7, OWN]

   A repair copies the winner's bytes or its exact projected base.
   It cannot change a stamp, charge, pair or loss flag. Never take the
   largest counter from one file and its proposed value from another.

   If no live rows exist, there is no pair to publish or repair.
   Establish both copies of E by G20a and reconcile losses once.
   The next authorised W4–W7
   starts from the empty live base. Before any such write account for
   all lost names. Never create pairs to fill holes. A cut during
   fresh commit repeats G18–G20. No decision based on volatile bytes
   can escape first. On a failed sync, even across a daemon restart,
   a new successful replacement is required for every relied-on
   record. Use a new G16 name and identity for each A, B, Ea or Eb attempt.
   A later directory sync alone cannot clear a failed sync.

#### 5.6.3 Loss and audit

1. **G21.** If G19 yields no unique usable image for E's live set,
   fence all those names immediately. No connection, reused transport,
   request, anonymous reply or cache hit is permitted. Requests get
   `TokenRequired` and health is failed. Change every live status in
   E to lost by `D(El)` after G20a, retaining `h`, `c`, all names, stamps and
   charges. This records observed damage, without manufacturing a
   generation or waiting for an audit sink. Never turn a lost row live
   by rereading an old copy. Enforce the same refusal from each
   existing lost flag at start, even when other rows are live.
   A crash with both payloads still damaged finds the same loss
   from the live roster or the lost flags. Commit both lost images
   before the receipt. A single visible lost image outranks its live
   predecessor and must be completed. On failure retain the fence,
   quiesce, reconcile and persist the loss before any unrelated
   mutation or publication. [I01, I02, I11]
   Apply G20b.1 if `D(El)` fails. With Ea unreadable or damaged
   and Eb still live, complete El by ER1 at Ea then Eb. Do not
   write a live R+ in between or repeat the completed loss write.
   After restart a hidden single-slot loss has the limit in Q2.

2. **G22.** Raise one logical loss audit event per affected cell per
   loss incident. Use the directory's audit scope and the lost stamp
   as the stable incident key. Stamps are globally unique within the
   roster and never reissued after activation. For each lost row,
   including at restart, require an atomic checkpoint operation
   admitting that key and its sequence once or returning the existing
   receipt. Store the receipt with the admitted range before dispatch.
   Bound retained receipts by `CELLS`. Prune only after both durable
   reset decisions and reconciliation, before admitting another loss
   for that slot. A full checkpoint applies backpressure. Repeated
   requests, crashes and a stalled sink never create a second
   admission for that key. [I02, I09–I11, OWN]

   A missing receipt is work still due. With admission unavailable,
   keep failed health and the audit degradation reason, retry admission
   from E, refuse reset and do not publish a recovery. Gaps report
   known or uncertain sequence ranges, possible duplicates and
   possible loss of unknown count as applicable. One durable admission
   does not promise one external delivery. A failure before any durable
   record of a transient observation has the limit in §13 Q2. A lost
   flag remains observable even on only one readable evidence file.
   No exception to the loss fence is assumed.

3. **G23.** Reset requires positive administrator authorisation at
   execution, a named lost row, its loss receipt, the current validated
   supported identifier and a new durable reset intent. Leave the
   fence up through both W7 barriers. Use a fresh draw even for the same identifier.
   Only the named row becomes live. Other lost rows keep their flags,
   receipts and charges. Repair, first use, reconfiguration, reboot,
   reappearing old bytes and cache removal cannot substitute for this
   operation. Never remove the state directory for recovery. A real
   whole-directory loss follows the marker section and N11.6, including
   the earlier-daemon boot rule. [I02, I03, I10, I11]

4. **G24.** Audit first activation, identifier change and reset as
   distinct operations. For each, reserve the sequence durably as
   an intent, bound to operation, target, actor and proposed number.
   Separate attempts have separate sequences, even before W4. Refuse
   on admission failure, with degraded audit health and its reason.
   Record the outcome after the effect and before a success reply.
   Record a definite refusal if neither decision write could have
   installed E1. After a possibly applied W7, report uncertainty until
   reconciliation. On restart report an intent lacking an outcome as
   “outcome uncertain”. Never replay an intent as a reset. An installed
   decision already required authorisation, durable intent and both
   payload syncs. Recovery can only complete the selected decision
   as a whole in both evidence files.
   It never claims the previous caller received success. A missing
   or inconsistent required checkpoint blocks use. [I09–I11, OWN]

   Only the daemon originates audit, through the catalogue. Require
   O9.3's trusted actor and correlation fields, with explicit absence
   where the daemon has no user or principal. Use typed, bounded
   incident identifiers. Never substitute raw runtime text for a
   static field. Keep charges, generation bytes and credentials out
   of diagnostics. Audit owns the encodings and sink accounting. [A]

#### 5.6.4 First insertion and crash cuts

1. **G25.** Let `E0` be the valid current index without target X,
   `Er` its reservation, `E1` the index with X live, `El` the result
   of latching all current live rows lost, `L` the old live set
   and `U` a payload containing `L` and the put for X. Initially
   `L` may be empty. An unqualified index in a cut stands for
   matching Ea and Eb. “Old” means E0 or Er still selects `L`,
   X has never committed, and a new attempt requires new admission
   and a draw. “New” means complete E1 and select the put. Both
   require G18–G24 before service. Check each cut also with an existing
   unrelated live and lost name. [I01–I03, D §5.5.7–8, OWN]

   | Cut | Same-boot daemon restart reads | Host crash can leave | Decision |
   |---|---|---|---|
   | K0 Before intent, during admission or draw, before W4 | E0, previous copies, possible intent | Same, with the checkpoint's old or new admission | Old. Reconcile intent. |
   | K1 During W4 | Follow KD0–KD4 with E0 → Er, previous payloads | Same subcuts | Old in every case. Keep a surviving reservation spent. |
   | K2 After W4 through A's file sync | Er, previous copies | Same | Old. Ignore temporary. |
   | K3 A rename through incomplete or failed A directory sync | Er, U at A if applied, B old | Er, A old or U, B old | Old. U wins by counter if present but supplies only L. |
   | K4 After A directory sync through B file sync | Er, U at A, B old | Same | Old. A is durable. |
   | K5 B rename through incomplete or failed B directory sync | Er, U at A, B old or U if applied | Er, U at A, B old or U | Old. Even two U images cannot decide. |
   | K6 After B directory sync through first W7 file sync | Er, both U | Same | Old. Both U are durable. |
   | K7 During W7 | Follow KD0–KD4 with Er → E1, both U | Same subcuts | Old if only Er survives. Complete any visible E1. No success on error. |
   | K8 After second W7 directory sync through outcome and reply | E1, both U | E1, both U | New. Missing outcome is uncertain. Never redraw. |
   | K9 During restart, repair, loss latch, receipt or outcome writes | Follow KR0–KR6 | Each covered binding plus legal later changes | Reapply G18–G24. No newly selected put without W7. |

   **G25a.** Expand each `D(N)` from matching O using this table.
   Pairs are in Ea, Eb order. Apply to W4, W7 and G21, also to
   W4 for a payload repair. This table assumes no additional read
   fault. Superimpose EV0–EV5 on the actual readable files.

   | Cut | Daemon restart | Host crash | Evidence choice |
   |---|---|---|---|
   | KD0 Before Ea rename, including failed file sync | O,O | O,O | O |
   | KD1 Ea rename through incomplete or failed directory sync | N,O if applied, else O,O | O,O or N,O if applied | N if present, otherwise O |
   | KD2 After Ea directory sync through Eb file sync | N,O | N,O | N. Finish Eb before use. |
   | KD3 Eb rename through incomplete or failed directory sync | N,N if applied, else N,O | N,O or N,N if applied | N. Never fall back to O. |
   | KD4 After Eb directory sync | N,N | N,N | N committed. Recovery still requires fresh barriers. |

   For an identifier change, Old retains the old stamp and pair,
   subject to G15's configuration fence. New selects the replacement.
   For reset, Old keeps the named row lost and its receipt, New
   selects only the authorised reset. For G21 use current E → El.
   A visible El keeps the fence. With no El apply G19 again and
   honour any remembered loss. Never infer loss from a mere split.
   A reservation alone never changes membership.

   **G25b.** Bootstrap under G02 uses these cuts. Each row starts
   after all earlier W3 steps. For the next file apply K.a–K.e below.
   No prefix without a valid marker is an open table.

   | Cut | Daemon restart | Host crash | Decision |
   |---|---|---|---|
   | KB0 Before or during W(A) | No completed prefix, A prior or GA | Same choices subject to rename | Markerless. Repeat G02. |
   | KB1 During W(B) | A=GA, B prior or GA | A=GA, B prior or GA | Repeat G02. |
   | KB2 During W(Ea) | A=B=GA, Ea prior or GE | Same choices for Ea | Repeat G02. |
   | KB3 During W(Eb) | A=B=GA, Ea=GE, Eb prior or GE | Same choices for Eb | Repeat G02. |
   | KB4 Four successful W3 steps through marker installation | Four empty files, marker as visible | Four empty files, marker as retained | M2a-36 resolves the marker and intent. Repeat G02 only if markerless. Open by G18 only after completed initialisation. |

   **G25c.** In recovery, `prior` below means the visible binding
   on restart. At a host crash it includes every legal earlier
   binding of that slot, including absence after a failed sync.
   A new binding requires an applied rename. A completed W3
   fixes that slot until the next replacement. In each row rerun
   selection from the resulting snapshot. G20b.1 ends at restart.

   | Cut | Daemon restart | Host crash | Decision |
   |---|---|---|---|
   | KR0 Before fresh writes, including cleanup | Current finals | Covered finals plus retained changes | G18. Cleanup never votes. |
   | KR1 ER1 source or ER3 Ea through its W3 | First slot prior or R, other untouched | First prior or R, other as retained | Recompare even if the earlier winner disappears. Include the G20b.1 retry from a missing first slot. |
   | KR2 ER1 peer or ER3 Eb through its W3 | First R, second prior or R | First R, second prior or R | R survives in the first slot. |
   | KR3 ER2 survivor through its first W3 | S still R, P untouched | S prior or R, P as retained | No advance yet. Retry both reads. |
   | KR4 ER2 peer through its W3 | S=R, P prior or R+ | S=R, P prior or R+ | R+ wins if present. If P becomes readable compare it even when it outranks R. |
   | KR5 ER2 survivor through its second W3 | P=R+, S=R or R+ | Same choices | R+ survives. |
   | KR6 After evidence repair and during loss, checkpoint or payload repair | Both selected images, modified only by the current step | Each covered binding plus retained effects of that step | For G21 and repair W4 expand KD0–KD4. For checkpoint and each payload apply K.a–K.e. Reconcile before service. |

   In KR6 a payload repair with a new number reserves both copies
   first. For either repair form use G20c's peer order. Until the
   first payload W3 its target can retain its prior binding or the
   repair. The other is untouched. Through the second W3 the first
   repair is durable and the second slot can retain its prior binding
   or the repair. Neither step changes the selected roster or `c`.
   Before both loss barriers there is no new receipt. Afterwards a
   receipt or outcome cut leaves its prior or installed checkpoint
   by K.a–K.e. G22 deduplicates it and G24 reconciles uncertainty.

   Apply the following subcuts to **each** physical replacement of
   Ea, Eb, A, B and checkpoint records in every applicable row.

   | Id | Cut or failure | Restart | Host crash |
   |---|---|---|---|
   | K.a | Before exclusive open, at open, during write, after write before file sync, failed file sync | Prior final. Temporary absent, empty, prefix or full as written. | Prior final. Temporary absent, empty, prefix, torn with zeros or junk, or whole. |
   | K.b | Successful file sync before rename | Prior final, whole temporary | Prior final, temporary absent or whole |
   | K.c | Rename attempted, including error after effect | If applied, new whole final and no temporary. Otherwise K.b. | If applied it may survive or be lost. If lost, K.b. If never applied, K.b. |
   | K.d | Applied rename before or during directory sync, including failed sync | New whole final visible, durability unproved | Prior or new whole final, temporary only as allowed by K.c |
   | K.e | Successful directory sync | New whole final | New whole final |

   A daemon restart resolves no marked change. A host crash preserves
   covered changes and a dependency-closed subset of the rest in log
   order, separately per directory. Include applied operations that
   returned errors. Do not assume a prefix across different names.
   Where a prior final was absent, “prior” includes absence. Stale
   temporary cleanup has no effect on selection. A later crash can keep
   an earlier temporary create and drop its rename or removal. Each
   later W1 used a different name, so the earlier binding cannot
   collide with the covered replacement.

   **Why the cut works.** W4 leaves both rosters intact. Every
   overwritten payload still describes L. Only after both U barriers
   can even one E1 appear. Until then deleting A and B loses only
   previously live cells. A readable E1 outranks Er even if its
   directory sync failed. If it vanishes at a second crash before
   a fresh barrier, Er can still win. At KD2 or later Ea survives
   a crash. A separate fault that hides the only tentative E1 can
   leave just Er. No activation or receipt depended on that E1.
   Once both decisions are durable, every surviving slot contains X.
   Each later step preserves X and its charge in both the old and
   the new roster. Either slot alone now distinguishes X from a new
   name, even if both payloads vanish. No interrupted reset clears a
   committed loss unless its authorised decision is completed.

## 6. Arithmetic

1. **G26.** Use checked addition, subtraction, multiplication and
   fallible conversion for every size, count, index and offset.
   Start with at most the file cap, subtract 8 only after the minimum,
   and advance a cursor by a field width only within the remaining
   prefix. Check `n + is_put ≤ 4097` and `m ≤ 4096` before multiplying
   by 28 or 12 for the minimum row areas. Check each actual row sum
   (`26+k+p` or `11+k+q`), the running sum, header and trailer against
   G07a. Check insertions against 4,096 including a full base with
   replacement. Name and protocol walks are bounded by 253 and 32.
   Bound every charge tally by the checked row count. Each evidence
   image includes at most 3,072 rows with a non-empty charge. Compare
   the two ordered images with bounded cursors. Check the aggregate
   input budget for four finals (at most 5,104,368 bytes) separately
   from the per-decoder budget. Allow at most one retained IEVD
   image for G20b.1, charged separately up to `EVIDENCE_BYTES`.
   Use checked increments for EA and ER2.

   Charge the input, index storage, row descriptors, copies of values
   and temporary allocations by bytes of capacity before reserving
   them. Use slices into the bounded image and sorted arrays of at
   most 4,097 checked offsets so simultaneous name and charge checks
   fit. Reuse scratch space. Check element count times element size,
   plus bytes already charged, against `DECODE_BYTES`. Bound encoding
   by the same field sums and image cap, one replacement buffer at a
   time. An impossible size or offset returns `Bounds`, insufficient
   working budget `ResourceLimit`. Only G06's shift deliberately
   discards a bit. At `h=COUNTER` refuse a required advance with
   `CounterExhausted`, preserve existing decisions and require a
   reviewed migration. Never wrap, saturate or recycle. [OWN]

## 7. Errors and failure

1. **G27.** Use the first applicable decoding check in G08–G10 and
   §6. Report the J identifier's error below with field and byte
   offset (first offending field, first surplus byte, or end for
   missing bytes). Count and length bounds take precedence over
   slicing their declared contents. Never panic, index unchecked,
   unwrap or assert on input. Errors from all four files remain observable.
   A failure of local resources is a service failure, never evidence
   of corruption. Keep the gate closed, report and retry recovery
   from disk when resources permit. [OWN]

   | Id | Result | Durable state and service |
   |---|---|---|
   | ERR1 | `UnknownFormat` | Refuse start or continued use by G08. No mutation. |
   | ERR2 | `EvidenceUnavailable` only for EV0. `EvidenceConflict` for EV5, impossible reservation, inconsistent retry or unexpected same-incarnation evidence change. Foreign binding and unavailable checkpoint retain their own causes. | Failed health, no connections or data, `TokenRequired` where requests reach the gate, no insertion or cell reset. Preserve all files. No in-place recovery from destruction of both evidence files (§13 Q4). |
   | ERR3 | `GenerationLost` or `GenerationConflict` | G21–G23. `TokenRequired` for affected names. An actually new name may proceed only with valid E and secured loss accounting. |
   | ERR4 | One bad evidence or payload copy, valid evidence split, stale counter or incomplete repair | Degraded with reason. No publication from uncertain state. Repair per G20, clear this reason only on success. |
   | ERR5 | `GenerationTableFull` | G14. Warn at the limit and on refusal, degrade health with scope, keep existing entries usable. No insertion, eviction or draw. |
   | ERR6 | `EntropyUnavailable`, `AuditUnavailable`, `CounterExhausted` or failed authorisation | Refuse effect, retain all restrictions, report reason. Failed outranks degraded. A refused reset leaves `TokenRequired`. |
   | ERR7 | `DiskError` on a write | Preserve native no-space or I/O cause, stop on first failure, report degraded or failed with cause. G18 before next commit. No acknowledgement. |
   | ERR8 | Unsupported protocol, unresolved name or missing trusted charge | Refuse unsupported protocol before network, retain configuration or discovery failure as applicable. No new row or use of a previous pair as fallback. |

## 8. Security

1. **G28.** The daemon exclusively owns the files. Treat every byte
   as untrusted. A requester can influence discovery, race a reload
   or attempt to exhaust permanent space. G12–G17 admit only a
   verified spelling and resolution under one owner and enforce
   permanent charges. Caches and tokens cannot supply lost pairs.
   Project status by authority. Keep quota labels private and never
   expose another user's entries. Keep secrets out of these files.
   CRCs confer no authority against an attacker able to rewrite the
   daemon's state. A coherent rollback of all checked state can evade
   detection. Apply the restore procedure and the independent stable
   object key rules. Never treat a declared restore as a cell reset.
   [I02, I06, B, OWN]

## 9. How the invariants are kept

| Invariant | Rules | Tests that expose a violation |
|---|---|---|
| I01 S4 | G02, G05, G17–G21, G25 | T01–T03, T09, T20–T23 |
| I02 N27 | G04, G12–G15, G17–G24 | T01, T03–T08, T12, T13, T15, T16, T20, T22 |
| I03 N11 | G01, G16–G20, G23, G25 | T03–T05, T09, T17, T20–T23 |
| I04 N8 | G02, G07–G08 | T14, T17 |
| I05 C27 | G15 | T13 |
| I06 C40 | G14–G15, G28 | T10, T13, T15 |
| I07 C29 | G16–G20, G25 | T03, T04, T18, T20, T21, T23 |
| I08 O32 | G07–G08, G27 | T14 |
| I09 O9 | G21–G24 | T01, T06, T07 |
| I10 O10 | G17, G20–G25 | T03, T06, T07, T20 |
| I11 O50 | G01–G02, G21–G24 | T01, T06, T17 |
| I12 N26 | G29 | T19 |

## 10. Tests

**G29.** Give each id below its own named assertion. Paths relative to
`crates/ironafs-cache/` are `tests/it/generation.rs` for codecs and
selection and `tests/fixtures/generation/v1/` for fixtures and their
expected results. Use `crates/ironafs-client/tests/it/generation.rs`
for composed T cases through injected drivers and
`crates/ironafs-sim/tests/it/generation.rs` for scripted cuts and
schedule replay. Use the owning crate's `tests/refusal-cases.txt` to
map every refusal to its case and full test name. Each refusal has
an allowed control. Plant each broken guard, show the named failure,
restore and pass. Count exact executed identities and outcome classes.
No skipped or empty selection passes. [T §§5.1–5.3]

### 10.1 Golden vectors

Use these independent fixtures under `golden/`. Construct the listed
fields by hand in G04 or G05 order. Fill any unmentioned header fields
with zero except magic and version. The names here are synthetic octets.
Append the stated trailer. Independently verify it as the remainder
of the prefix times x to the power 64 divided over binary coefficients
by the degree-64 polynomial whose low bits are G06's constant. Verify
both directions. Keep encoder snapshots separate.
Use the same evidence vectors in both slots. Pair GE/GR, GR/GD
and GD/GL in both orders. Require GR by EA, GD by EB and GL by EC.
On Linux GD and GQ give an equal-rank conflict. No additional field
or trailer distinguishes the slots.

| Id and file | Hand-constructed fields | Size | Trailer in hex |
|---|---|---|---|
| GA `empty-copy.bin` | Empty copy | 33 | `59adf38dbe5d2cee` |
| GE `empty-evidence.bin` | Empty E | 32 | `6f019d11e1260f74` |
| GR `reserved.bin` | GE with h=1 | 32 | `b74ddf29d425c0e0` |
| GU `first-put.bin` | t=1, operation 1, k=1, name hex 78, stamp 1, p=4, ASCII `afs3`, generation bytes 00 through 0f ascending | 64 | `8c470ee4ae3d3a9a` |
| GD `decided.bin` | h=c=m=1, k=1, name hex 78, stamp 1, state 0, q=0 | 44 | `2c832455caf3a5cf` |
| GL `lost.bin` | GD with state 1 | 44 | `83860e3e997d7ac6` |
| GQ `linux-charge.bin` | GD with q=5, kind 1, uid hex 01020304 | 49 | `9fe514bb533732ab` |

### 10.2 Round-trip properties

- **RT1** For both kinds every accepted value survives decode after
  encode. Every accepted byte string survives encode after decode
  byte for byte. There are no tolerated noncanonical encodings.
- **RT2** Generate minimum, maximum and adjacent values per field and
  both whole-image maxima. Include an insert, a replacement at 4,096,
  an unresolved proposal viewed under both decisions, repeated repairs,
  a zero generation and a non-symmetric multi-byte counter. Check
  encoder refusal on every invalid value as well as decoder refusal.
  Exercise every §6 arithmetic edge and byte budget with charged
  allocations. A huge declaration cannot trigger a reservation.

### 10.3 Reject corpus

Under `reject/` keep a case per alternative, named by id and variant.
Repair the CRC independently when testing deeper rules. Assert the
error, field, offset and unchanged input. G08 has precedence for
recognisable versions. Prefixes shorter than the minimum give
`Truncated`, longer proper prefixes of the golden images fail the CRC
unless a valid trailer remains, in which case check the body. Include
freshly checksummed short bodies. Run every prefix through 4 KiB, every
field boundary and 256 seeded cuts on pull requests, all prefixes nightly.

| Id | Inputs and expected error | Rule |
|---|---|---|
| J01 | After H1, cap plus one or larger → `TooLarge`, below minimum or insufficient remaining row bytes → `Truncated` | G07a, G09–G10 |
| J02 | Either recognised magic with version zero or any version other than 1 → `UnknownFormat`, including short (at least six bytes), oversized and swapped cases. Wrong magic at H4 → `Magic` | G03–G05, G08–G09 |
| J03 | Flip one bit at any offset ≥6 including the trailer, or reverse a non-palindromic CRC → `Checksum`. Mutate bytes 0–5 separately, check H1 or H4, and verify directly that G06's recomputed CRC changes. | G06, G09 |
| J04 | Count 4,097 or 65,535, or insert at full base → `Count` | G04, G07a, G10 |
| J05 | Unknown operation or state → `Discriminant` | G04–G05 |
| J06 | k=0, 254 or 255 → `NameLength`, bad label or noncanonical disk spelling → `Name` | G10, G12 |
| J07 | p=0, 33 or 255 → `ProtocolLength`, illegal initial or following byte → `Protocol` | G04, G10 |
| J08 | q=1, 65 or 255, or kind 1 with q≠5 → `ChargeLength`, kind 0 with non-empty charge → `ChargeKind`, 65 rows for one non-empty charge or 3,073 charged rows → `ChargeLimit` | G05, G14 |
| J09 | Unsorted or repeated base or roster key → `Order`, zero, duplicate or out-of-range stamp, or wrong maximum or put stamp → `Stamp` | G04–G05, G10 |
| J10 | Noninitial t≤b, bogus initial tuple or c>h → `Counter`, replacement reusing identifier or generation → `Put` | G04–G05 |
| J11 | Correct CRC after one surplus byte, extra row, alignment or padding → `Trailing` | G03, G10 |
| J12 | Inject conversion, size or offset overflow → `Bounds`, over-budget scratch → `ResourceLimit` in checked helpers, even where the disk widths cannot reach overflow | G26 |

### 10.4 Fuzz target

- **FU1** `fuzz/fuzz_targets/ironafs-cache_generation.rs` covers the
  copy decoder at `cap 1274200`.
- **FU2** `fuzz/fuzz_targets/ironafs-cache_generation_evidence.rs`
  covers the shared Ea and Eb decoder at `cap 1277984`.
- **FU3** Register both in `fuzz/decoders.tsv`. Seed
  `fuzz/seeds/<target>/` from golden and reject cases, plus cap and
  cap plus one. Set maximum length to cap plus one. Assert determinism,
  canonical re-encoding, no panic, bounded offsets and budget on success
  and failure. Also exercise bodies with a recomputed trailer to reach
  deeper checks. Replay seeds on stable and under sanitizers, run
  scheduled campaigns and record the target, revision and coverage.

### 10.5 Acceptance cases

The case name is the test name. A range means every member, with
individual outcomes. Observe the actual simulated wire, disk, namespace,
audit sequences and status. Confirm no unauthorised effect at its source.

| Id | Name | Start, action and required result |
|---|---|---|
| T01 | `both_copies_lost` | Commit X. Damage both payload files at startup and again on a fresh fixture while serving, then repeat with both missing, both I/O failures and mixed causes. Request X repeatedly across restarts, including a warm hit and anonymous request. Zero connections, sends or bytes, `TokenRequired`, failed health, one loss admission. Repeat with either evidence file missing. Only T06's successful reset restores eligibility. |
| T02 | `new_beside_lost` | Commit X, never configure Y, lose both payloads. Resolve Y after recording X's loss. Y can take its first pair. X remains lost after Y commits and restarts. Remove either evidence copy after X is lost, then remove both payloads again. X stays lost with its original charge. Repeat from matching empty evidence with no payloads. No invented loss. Remove the external log before both runs. |
| T03 | `every_replace_cut` | From empty and populated E run K0–K9, KB0–KB4, KD0–KD4 and KR0–KR6 × applicable K.a–K.e for first insertion, change, reset, fresh commit, repair, receipt and outcome. Run each as daemon restart and host crash, then daemon restart followed by host crash during recovery. Include file and directory sync failures, failed renames with either effect, no space, stale temporary and concurrent directory writers. Keep an old temporary create while dropping its rename or removal after a failed directory sync. Check fresh names across retries and restarts, paged selective cleanup beside the directory `clean` and a name no family reserved (both untouched), collision and exhaustion refusal, and no overlapping root mutations. Assert exact W order, no skipped barriers, selected state and audit outcome. Delete both payloads and either evidence file after each resolved decision. Check the provisional case separately by T20. Only committed names fail as lost. |
| T04 | `higher_wins` | Combine old and proposed payloads in both directions under Er. Corrupt either peer, then make the higher unreadable with h above the survivor. Recover L, never install the put. Repair at equal or greater counter with degraded health. Under E1 require the put, refuse a lone stale base. Check maximum counter without wrap. Test a higher valid but ineligible peer as well as one hidden by a read error. |
| T05 | `ties_and_mismatch` | Present identical payloads, then equally numbered different checksummed copies, swapping paths. First succeeds. Second reports conflict and closes the live set. Test an omitted live row, wrong stamp, extra name and t above selected h separately. The last is `EvidenceConflict`. No path-based winner or lower overwrite. |
| T06 | `reset_requires_intent` | Lose X and Y. Deny privilege, then fail durable admission with a valid administrator. Observe no draw or table write, reason visible and both failed. Admit once, check durable intent before W4, both W7 directory syncs before outcome or pruning. Start the successful reset with all rows lost. Require unchanged `h` across W7, higher `c` and `z` falling from 1 to 0. Only X has a fresh pair. Y stays lost. Reconfigure or retry without a new authorised reset after a predecision crash. No recovery of Y. Remove either evidence file after the reset and verify both names and charges. |
| T07 | `loss_receipt` | Lose two live rows, stall or exhaust audit, retry after each checkpoint cut and reboot. No request or reset bypass. Fail each leg of the loss write in turn, then restore both reads without restarting. In separate runs fail Eb before rename after Ea passes W3. Make Ea persistently unreadable in one run and corrupt it in the other. Restore payload reads under the same writer. Require ER1 to write El at Ea then Eb, no live R+, and one receipt per stamp only after both barriers. Cut again after the Ea barrier and verify a readable El still fences. Also restart over a visible sync-failed loss flag in either slot. After both barriers erase either evidence file and restore the old payloads. Require the fence through persistence and audited reset. Once writable, exactly one distinct receipt per stamp, no repeats from polling or sink retries. Check gap ranges, uncertain outcome, daemon-only origin and no secret fields. Reset one and lose it again. Only its new stamp adds a receipt. |
| T08 | `one_cell_name` | Pass hex 58 2e and 78 through configuration and lookup. Require one typed key, one slot and charge. Reject duplicate spellings where schema requires. Check lengths 0, 1, 253, 254 before and after optional dot, labels 1, 63, 64, empty labels, two final dots, edge and inner hyphens, digits, underscore, non-ASCII and an ASCII `xn--` label with a letter suffix. Reject uppercase or final dot on disk. |
| T09 | `evidence_is_mandatory` | With both payloads intact and again with neither, delete, truncate, corrupt or deny each evidence file separately, then both. One valid survivor requires degraded repair by ER1 or ER2, no draw, unchanged names, charges, stamps and flags, and both barriers before use. With no payloads then apply G21 to the live set. Two unusable files alone give `EvidenceUnavailable`. Assert ERR2 even for new names and authorised reset. No reconstruction, sweep or bootstrap. Test path and binding refusal separately. Replace both with old empty images at run time and require `EvidenceConflict`. Contrast G02. |
| T10 | `resolution_and_limits` | List or fail to resolve names, inject expired answers, race two accounts for one resolved spelling, restart. Zero unresolved rows and one winner. At 64 charged to one account refuse its 65th, allow another. At 3,072 across accounts refuse discovery but admit all 1,024 configured rows including the 65th. Verify uid zero remains charged. Change only the binding kind in GQ to 2 and recompute the CRC. Require ERR2 with no use or rewrite. At 4,096 refuse even configured additions. Check exact scope, health warning, no draw and unchanged bytes. |
| T11 | `no_recycling` | Fill, remove configuration, expire discovery, reuse a uid, wipe clean cache, restart and race two last-slot insertions on a separate nearly full table. No reclaimed slot or second winner. Change an existing row and reset a lost one at capacity. Charges and other stamps remain. |
| T12 | `draw_boundaries` | Fail the startup probe, then fail each activation fill after each possible prefix with a healthy probe. No partial use, fallback, table change or successful activation. Reject a known repeat on change. Count generation draws separately from the startup instance id. Require one full generation draw on success, zero on restart, repair, token, route or unchanged reload. |
| T13 | `generation_fence` | With a test-only second supported identifier, change from `afs3` and back. Three distinct scripted draws. Assert disjoint credential, connection, capability, journal and pool/private keys, old handles `Stale`, queued and late replies fenced. Verify the identifier in IPC status and at the connection check. In production reject the second identifier before network I/O. Preserve but refuse an unsupported committed id. Restart retains the pair. |
| T14 | `version_and_compatibility` | Read immutable v1 corpus and compare every field. Try newer directory and each newer record (Ea and Eb separately) beside good, missing and damaged peers, including six-byte, swapped and oversized newer records. Repeat at run time, checking the second prefix probe on `TooLarge`. Fail that probe and require no repair. Assert refusal, named reason, zero mutations including cleanup. Repeat after every upgrade. |
| T15 | `markers_kept` | Hold an authenticated-intent marker. Repeat T01 with the marker store, then reset and change identifier. Marker bytes survive generation operations. The earlier holder has no anonymous arm until its own `aklog` or `unlog`, subject to other holds. Test account reuse and same-boot restart. |
| T16 | `pins_kept` | Install a learned pin, repeat T01 and T06 with both later stores. No pin or marker erased or reassigned, no lower-profile connection on loss. Check old pin scope separately from the new pair. |
| T17 | `bootstrap_boundary` | Cut the verified install at KB0–KB4, including both sides of every sync and the marker. No supported completed start without G02. Restart markerless with partial, empty and populated v1 files. Verify prior intent handling, new durable intent, sweep, fresh GA/GA/GE/GE and marker last. Reject unknown versions and path hazards untouched. Deny intent and require zero replacements. With a same-boot predecessor require N11.6's `TokenRequired` fence. Loss of either or both evidence files or of both payloads with a valid marker never requests directory initialisation. |
| T18 | `durability_trace` | Compare production and simulator for the same paired evidence write, each ER1–ER3 order and injected failures, including failed sync followed by successful sync, different temporary names and identities across a daemon restart and a later power cut. Keep the earlier temporary alone and verify the covered final survives. Reject any plan missing a sync or trusting the old identity. |
| T19 | `provision_cost` | Predeclare allowed differences and limits. Run identical seeded scenarios and the same test cell with and without the provision in otherwise identical builds. Compare packets, outcomes, errors, fallbacks and costs as I12 requires. Count both evidence files, both legs of every update, ER2's extra replacement and G18's four bounded reads before each new use. |
| T20 | `evidence_selection` | Run EV0–EV5 and ER1–ER3 with swapped slots, one-shot and persistent read errors and every KD and KR cut. Check the paired vectors, impossible differences and changed charges. At maximum `h` repair a missing peer exactly, but refuse the required ER2 advance with `CounterExhausted` before writing. Hide the first W7 leg before the second, then expose it on retry. A readable E1 wins over Er even without payloads. A visible loss wins over its live predecessor. Fail its first fresh sync and hide the winner under the same writer. Check G20b.1 with the predecessor readable and EV0 with neither. Repeat after restart without retained bytes. With only Er and no observable E1 the put stays inert. In a separate run complete both W7 barriers, then destroy either slot and both payloads. Never admit X as new. Check no lower rank overwrites a higher one and no provisional result escapes. Separately restart at KD2 of G21 with El synced only in Ea and room to advance `h`. Keep Ea unreadable, Eb live and both payloads readable. Require ER2, live recovery after fresh barriers and zero loss receipts for that attempt (Q2). Reveal Ea before replacement in a control and require El and the fence. |
| T21 | `evidence_repair_restart` | Start with GE in both. Hide Ea, fail the ER2 peer sync after its rename to `h=1`. Restart, hide Eb, stabilise Ea, then fail the Eb sync after its rename to `h=2`. Restart seeing 1 and 2. Cut after the first ER1 barrier and drop all earlier failed changes at host crash. Require 1 and 2, then 2 and 2. Plant peer-first repair and observe the illegal 2 and 0. Repeat relative to a committed lost name's starting `h`, then with the other slot first. |
| T22 | `unexpected_evidence` | Without a writer transition inject a valid forward change in one slot and separately in both, including an apparent reset. Start ER1 with R (E1 or El) in Ea and its predecessor O in Eb. Fail the first replacement and present O,O to the same writer. Require `EvidenceConflict` in each case, no further writes, sweep or publication. Swap slots. Allow both possible results of a genuinely uncertain rename, and discovery of a previously unreadable peer before ER2 replaces it. |
| T23 | `reservation_retry` | In ER2 complete `W(P,R+)`, fail `W(S,R+)` before rename and remove or corrupt P. Retry under the same writer with S=R. Require ER1 with R+ at P then S. Neither write may reuse R. Repeat in both directions. |
| T24 | `four_final_budget` | Charge two maximum payload inputs and two maximum evidence inputs. Accept 5,104,368 bytes at the aggregate limit. Inject one extra byte in the accounting helper and require `ResourceLimit` before allocation. Check the retained IEVD buffer separately. |

**G30.** Freeze fixtures under `tests/fixtures/generation/v1/`,
keeping actual writer output under `compatibility/` separate from
goldens. Execute the case inventory including T03 and T20–T24 against [T] F1–F5.
Count each reachable scripted outcome class as well as seeded runs.
Plant a missing step so the trace assertion fails even when the cut
disappears. Exercise qualified storage before writes ship. The later
marker and pin integrations repeat the loss cases when their stores
exist. At the first freeze use recording stores to prove preservation
and the absence of writes outside this section. [I02, T, OWN]

## 11. Revisit if

The following are the working decisions' triggers.

- **C27.** “M2a measurements show the filesystem-as-index layout or the
  eviction policy misses its targets on a supported filesystem.”
- **C29.** “assumption A9 is settled the other way (AFS-3, or a later
  profile (N1), offers a conditional store or an operation id), or M3 use
  shows explicit recovery is needed often enough to burden users.”
- **O10.** “audit volume in real use makes the durable checkpoint a
  measurable cost, or a sink gains an acknowledgement the client can
  use.”
- **O50.** “a phase's gate fails, a specification route proves
  unavailable, an rxgk trigger in point 9 opens a scheduling review, a
  firm decision is found to need, in an earlier phase, work this order
  schedules later, or a platform has no step that can create the state
  directory before each daemon start (point 1).”
- **N26.** “issue #22 is decided, either way; or an item below is shown
  to change a packet, an outcome or a resource budget against an
  existing server.”

**G31.** Reopen before freeze on a rejected public name, ambiguous
restart, unsupported binding, uneconomic rewrite cost, inadequate
reserve or a missing root or checkpoint guarantee. After freeze,
extend with a new version beside this one. Keep its accepted bytes,
bounds and tolerance. Correct an implementation rejecting or accepting
bytes contrary to this text against the frozen text. [I12, OWN]

## 12. Sources

Internal decision locators refer to revision `05b46b54` unless dated.
No external wire document supplies this layout.

| Id | Kind | Source and reading | Used in |
|---|---|---|---|
| I01–I03 | DECISION | ADR 0004 S4, part 4 N27.1–6 and N11.3,4,6. The first-contact rule of N14 does not override generation loss. | §§1–5,7,9–10 |
| I04 | DECISION | ADR 0004 part 4 N8.3 fixes versioning from the first format. Read with N27.6 and P, the generation record is present then. The later marker is authenticated intent, followed by pins. | §§1,2,5.3,9–10 |
| I05–I07 | DECISION | ADR 0004 part 1 C27.1, C40.2,3,6 and C29.9 | §§1,5.6,9–10 |
| I08–I11 | DECISION | ADR 0004 part 3 O32.5, O9.1,3–5, O10.2–4,8–10 and O50.1 with the overview's amendments dated 2026-11-21 and 2026-12-24 | §§1,2,5–10 |
| I12 | DECISION | ADR 0004 part 4 N26.3 | §§1,9–11 |
| P | DECISION | Issue #61, owner's decisions of 2026-11-20 on first format, name, draw, table, capacity and audit, plus the subsequent approvals of P2 and two evidence copies under P3 | §§2–5,10,13 |
| C | DECISION | `config-syntax.md` §5.7 and §13, `config-schema.md` §5.2.2 points 1–5 and §7 | §§5,10,13 |
| D | DECISION | `seams-and-scheduling.md` §5.5 points 1–8 and §13 Q18 | §§2,5–7,10,13 |
| L | DECISION | `local-ipc.md` §4, Instance id, and §5.1.3 point 4 | §§5.1,5.6 |
| A | DECISION | `events.md` §§2,5.1–5.4, `opaque-reference-hmac.md` §§2,8 | §§2,5.6,8 |
| R | DECISION | `ironafs-crypto` production random source contract, `src/random.rs` lines 24–50 and 85–139, ADR 0004 C4.7 | §5.6 |
| B | DECISION | ADR 0004 O16.1–4, O22.6–7, O42.5–6, N38.8 and `volume-incarnation.md` §13 Q7 for scope boundaries | §§2,8 |
| T | DECISION | `testing.md` §§5.1,5.2.1,5.2.7–8,5.3,5.5–6 and specifications README, “Freezing” | §§9–11 |
| OWN | OWN | This section's paths, grammar, CRC, counters, selector, quotas and receipt interface, for the reasons given beside them | §§2–10 |

### 12.1 Observed behaviour

None. The crash outcomes describe the disk model. Platform qualification
and the public cell-list comparison remain evidence to collect.

## 13. Open questions

- **Q1 (#71, #61, decided).** `Disk` names the root's entries by a
  closed list of records and temporaries, one family per owner, and
  has six calls for them: read a record, create a synced temporary,
  rename a temporary onto a record of its family, sync the root,
  remove a temporary, and list one family's temporaries [D §5.5.1–2].
  No value names the root itself or its parent, so no call creates,
  removes or renames it. The root's writer, one operation owner in the
  composition crate, holds the one handle that changes or syncs the
  root and runs every plan there one at a time across families
  [D §5.5.3 and 5.5.6]. No subdirectory and no
  driver bypass is used. Each further record of the root adds its
  family to that list with its own section.
- **Q2 (#61).** Confirm the two empty evidence writes and the durable
  receipt contract with their owning sections. Issue #61 settles coverage
  of a transient double read error that vanishes after a crash before
  **any** durable trace. Test that limit separately from a loss
  visible in either slot or committed to both.
  A separate limit arises at KD2. Ea alone holds a synced El.
  If it stays unreadable across restart, Eb is live and payload
  reads recover, ER2 can overwrite that sole durable trace and
  recover live with no loss receipt. The two-file loss never
  committed. This case cannot excuse ignoring an observed flag,
  a same-writer fence or a loss already committed to both slots.
- **Q3 (#93, #61).** Does the name rule accept the recorded public
  lists? Do the caps and rewrite cost pass T19? Both block freezing.
- **Q4 (#61, decided).** Two checksummed evidence copies are required.
  Repair one from the survivor by G20. If neither is usable, all
  cells stay closed. A and B cannot reconstruct names or charges.
  No cell reset, blank index or directory removal is allowed. G02
  runs for one case alone: the directory is there and has no marker.
  With no directory there is no start (Q5).
- **Q5 (#61, decided).** The daemon never creates the state directory.
  The installer or the service manager creates it before the daemon
  starts: empty, owned by the daemon's account, open to no other, on
  the available data volume (ADR 0004 O41, point 1), in a place and in
  the way [D §5.5.6] requires. The daemon refuses to start without it
  (I11). It needs no write access to the parent, and never fills the
  path of a volume that is not mounted. While the volume is locked the
  daemon waits for it (O41, point 2) and does not take the directory
  as missing; the directory's maker waits for the volume too. [OWN]

  An empty directory has no marker, so I11 treats it as missing, and
  the audited initialisation (G02) makes it a state directory. That is
  the only way the daemon creates one (I03).

  After the directory is lost, its maker makes a new, empty one before
  the replacement daemon starts. An installer that runs once cannot do
  that, so on every platform the service manager, or a step of the
  package that it runs before each start, makes a missing directory
  again. The daemon finds no marker, and N11.6's rule for a missing
  directory applies: with the per-boot record present, a process older
  than the replacement daemon gets `TokenRequired` at its first
  request. The per-boot record is outside the state directory and is
  not made again. Until the directory is there the daemon refuses to
  start, and serves no request.

  The driver syncs the parent at every start, and a failed sync
  refuses the start. [D §5.5.6] says when that sync covers the
  directory's entry, and names what is left. It also fixes what the
  start checks on the directory's handle (owner, access, type and
  volume) before it takes the lock through that handle. A directory
  that fails a check is refused, never repaired, and is not taken as
  missing: G02 does not run on it.

## 14. Review

[Review record](../reviews/2026-12-21-61-generation-record.md). This is a draft.
The `Disk` calls that name the root: [their record](../reviews/2026-12-24-71-root-naming.md).
