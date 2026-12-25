<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0012: Reversible collision forms for canonically equivalent macOS names

Status: proposed (2026-12-25). Class S, owner decision required. Proposes
partly superseding [ADR 0004](0004-architecture.md)
([part 2](0004-architecture-2-os-layers.md), Firm L29, points 4 and 5)
and amending specification item S3
([overview](0004-architecture.md#specification-items)).

## Context

Each repository fact below is **INSPECTED** at `main`.

- **AFS directory entries are raw byte strings.** The core keeps a name's
  raw bytes and never normalises (`ADR 0004`, L29, point 1, **Firm**;
  `crates/ironafs-vfs/src/name.rs` and `src/name/tests.rs`,
  `name_never_normalises_unicode`). The directory decoder rejects only
  raw-octet duplicates (`docs/specs/directory-format.md`, 5.4, points 10
  and 12), so one AFS directory may legally contain two distinct entries
  whose UTF-8 bytes differ only in Unicode canonical equivalence, such as
  composed NFC `caf\u{00e9}` (`63 61 66 c3 a9`) and decomposed NFD
  `cafe\u{0301}` (`63 61 66 65 cc 81`).
- **Existing Firm layer invariants.** Every OS layer must never turn an
  error into an empty or short listing (`ADR 0004`, L1, point 2, **Firm**;
  O22, point 3, **Firm**), and must never rewrite or normalise a name on
  the server, or present a name it cannot reverse (`ADR 0004`, L1, point
  5, **Firm**).
- **The gap in ADR 0004 L29.** On Windows, `ADR 0004`, L25, points 1 to 5
  (**Firm**) pair the case-collision ambiguity rule with distinct, stable,
  reversible collision forms, a reserved alias namespace derived from raw
  bytes rather than listing order, explicit listing failure when safe
  presentation is impossible, and permission to perform destructive
  operations by exact name or reversible alias. On macOS, L29, point 3
  (**Working**) selects a case-sensitive volume with a
  normalisation-insensitive lookup fallback, and L29, points 4 and 5
  (**Firm**) adopt L25's ambiguity and non-destructive rules without
  authorising collision forms or reversible aliases:
  - L29, point 4 states that exact bytes win only when no other entry in
    the directory is canonically equivalent; otherwise a unique equivalent
    match is used and an ambiguous one is not found.
  - L29, point 5 requires an exact match for every destructive and
    write-granting operation and every component of its path, and gives no
    route through a reversible alias.
  - Consequently, when two canonically equivalent raw names coexist in one
    directory, returning both raw names unchanged leaves neither entry
    uniquely selectable under L29, point 4 (each has a canonically
    equivalent sibling, so exact bytes win for neither and both bare
    lookups return not found), violating L1, point 5. Dropping one entry
    violates L1, point 2 and O22, point 3.
- **Why letting exact bytes win during a collision is unsafe.** macOS
  frameworks, shells and applications can normalise a path component
  (for example between NFC and NFD) before submitting it to a lookup,
  open, truncate, rename or unlink call. If exact raw bytes won while a
  sibling existed, an application holding a name from one sibling could
  normalise it into the other sibling's exact bytes and silently read,
  overwrite or delete the wrong file.
- **Why S3 alone cannot settle this.** `ADR 0004`, S3 is a specification
  item that must keep Firm L29, points 4 to 6. A specification carries an
  ADR out and cannot authorise names or mutation paths that a Firm
  decision excludes (`docs/specs/README.md`; `docs/adr/README.md`,
  "Changing a decision").
- **Platform name length cap (INSPECTED).** macOS `NAME_MAX` is 255 bytes
  (`sys/syslimits.h`, register row E63, CONFIRMED), and FSKit's
  `FSVolume.h` exposes `maximumNameLength` and `truncatesLongNames` (E63,
  CONFIRMED; `docs/specs/vfs-contract.md`, 5.2, point 2). The macOS layer
  declares a 255-byte component limit and never truncates.
- **Unobserved macOS 27 FSKit behaviour (UNVERIFIED / MISSING).** No
  measurement yet records how macOS 27 Apple silicon FSKit delivers,
  normalises, caches, reuses and submits bytes across `enumerateDirectory`,
  lookup, rename, truncation, `reclaimItem` item reuse and
  `DataCacheHandler` access upgrade when canonically equivalent siblings
  exist. Decision 4 specifies `normalised_siblings` to measure this before
  the fallback is enabled.

## Decision

All decisions below are **proposed** for the owner.

### 1. Supersede ADR 0004 L29, points 4 and 5, for macOS normalisation collisions and reversible forms

**Firm.**

Within the scope below, this decision supersedes **Firm** `ADR 0004`,
part 2, L29, points 4 and 5. `ADR 0004`, L1, points 2 and 5, and L29,
points 1, 2, 3 (**Working**), 6 and 7 stand unchanged.

| ADR 0004 L29 text | Change in effect |
|---|---|
| Point 4: "Exact bytes win only when no other entry in the directory is canonically equivalent. Otherwise a unique equivalent match is used, and an ambiguous one is not found." | Kept for bare lookups; extended to authorise distinct, stable, reversible collision forms and reserved-spelling escaping. While a canonical-equivalence collision exists, bare lookups (even byte-exact) stay unresolved (`NotFound`), and only the distinct reversible collision forms or aliases resolve, each uniquely to its own raw name. |
| Point 5: destructive and write-granting operations, and every component of their paths, "need an exact match." | Extended to permit destructive and write-granting operations, and every path component leading to them, by **unambiguous exact match** (when no collision exists) **or by reversible alias** (collision form or escaped literal lookalike). Lookup-fallback items and fallback-reached parents remain strictly read-only and non-destructive. |

The replacement rules for L29, points 4 and 5, are:

1. **Total reversible presentation or explicit listing failure** (keeps
   L1, points 2 and 5, and mirrors L25, points 1 to 3):
   - No entry is omitted from a macOS directory listing, and no name on
     the fileserver is rewritten or normalised.
   - Every entry in a directory is presented either as its raw name (when
     unambiguous and not in the reserved spelling namespace) or as a
     distinct, stable, reversible macOS form within `MAX_NAME_BYTES` (255
     bytes, E63).
   - If any entry cannot be presented safely and reversibly within the
     length limit (for example, a server name over 255 bytes or invalid as
     a contract `Name`, an unresolvable alias conflict, or reverse-binding
     exhaustion), the entire directory listing fails explicitly
     (`VfsError::Protocol` -> `EIO`, `docs/specs/vfs-contract.md`, 5.12,
     point 5).
2. **Reserved spelling and stability against real names:**
   - Reversible collision forms and escaped lookalikes occupy one reserved
     ASCII spelling namespace on macOS. Any real raw AFS name whose
     spelling lies in that namespace (a literal alias lookalike) is
     escaped reversibly when listed, so no real name can impersonate a
     collision form or be hidden by one.
   - Every collision form and alias is derived deterministically from the
     entry's own raw bytes, **never from directory listing order**, vnode
     or uniquifier, or the set of unrelated siblings. Adding, removing or
     reordering directory entries never causes an alias to select a
     different raw name.
   - An alias names a raw name, not a file: if the raw entry is removed,
     lookup of its alias fails with `NotFound` (`ENOENT`) and never falls
     back to a remaining sibling; if an entry with the same raw bytes is
     later created or renamed into place, the same alias resolves to the
     new entry. Operations through an open handle continue to use that
     open's identity and authority (C13).
   - Where a self-describing reversible form would exceed 255 bytes, a
     deterministic raw-name-derived short alias from the same reserved
     namespace is used, backed by a verified reverse binding to the exact
     raw bytes in that directory. A missing or stale short-alias binding
     fails lookup (`NotFound`), never selecting another entry.
3. **Unambiguous lookup; ambiguous bare lookups stay unresolved** (replaces
   L29, point 4):
   - When no other entry in the directory is canonically equivalent to a
     non-lookalike raw entry, an exact byte match resolves as **exact**,
     and a unique canonically equivalent match resolves through the
     **lookup fallback** (read-only).
   - While two or more entries in the directory are canonically
     equivalent, every member of that equivalence class is presented only
     in its reversible collision form. Any bare lookup in that equivalence
     class — including one whose bytes exactly match one of the raw
     siblings — is ambiguous and resolves to `NotFound` (`ENOENT`). Exact
     bytes never win during a collision.
   - Only the distinct reversible collision forms or aliases resolve
     members of a colliding class, each decoding uniquely to its own exact
     raw name.
   - A canonical reversible alias (self-describing collision form or
     verified short alias) also resolves uniquely to its exact raw name
     if that exact raw entry is still present after a colliding sibling is
     removed, preventing a race between listing and follow-up lookup; it
     never falls back to any other raw name.
4. **Destructive operations only by unambiguous exact name or reversible
   alias** (replaces L29, point 5):
   - An unlink, a removal (`rmdir`), an open that truncates (`O_TRUNC`),
     any open that grants write access (including write access requested
     later through `DataCacheHandler` access upgrade or through a
     descriptor), both names of a rename that replaces its target, and any
     other rename's source require an **unambiguous exact match** or a
     **reversible alias** (never a lookup-fallback match).
   - An open reached through the lookup fallback is granted read access
     only; an access upgrade on a fallback-reached item is refused
     (`Access` / `EACCES`).
   - **Every component of a destructive operation's path, not only the
     last,** must be resolved by unambiguous exact match or reversible
     alias. Write, truncate, create, unlink, remove or rename operations
     under a fallback-reached parent directory are refused (`Access` /
     `EACCES`). Where the layer cannot tell, for an item it reuses,
     whether that item or an ancestor used to reach it came from the
     lookup fallback, it offers no fallback (S3).
   - A create (`O_CREAT`) that would make a new entry, and a rename that
     does not replace, fail (`Exists` / `EEXIST`) if the requested target
     name is canonically equivalent to any existing entry in the
     directory, rather than creating an equivalent sibling.
   - Creating a new entry directly under a collision-alias spelling or an
     unrecognised reserved spelling is refused (`OutOfRange` / `EINVAL`)
     so macOS callers cannot spoof aliases or bypass the no-new-collision
     rule.
   - Lookup and mutation still use the same resolved raw name (L29, point
     6, **Firm**, unchanged).

### 2. Amend the S3 remit in ADR 0004

**Working** until S3 is reviewed and accepted for M4. Revisit if: M4's
`normalised_siblings` observation shows that FSKit or macOS requires a
different reserved spelling, or that fallback tracking across item reuse
is impossible (in which case the lookup fallback stays disabled under L29,
point 3 and Decision 4).

Amend `ADR 0004`, S3 (`docs/adr/0004-architecture.md#specification-items`)
so that the macOS layer specification settles:

1. How an item tracks whether it (or any ancestor directory used to reach
   it) was reached by unambiguous exact name, reversible alias or lookup
   fallback across item reuse (`reclaimItem`), relative operations and
   `DataCacheHandler` access upgrades.
2. The exact reversible macOS collision-form and alias grammar (starting
   from Decision 3's proposal), including the pinned registered Unicode
   edition for canonical equivalence, non-UTF-8 handling, reserved-prefix
   lookalike escaping, the 255-byte short-alias digest and reverse-binding
   lifetime, refusal of malformed or non-canonical alias spellings, and
   explicit listing failure whenever safe reversible presentation is
   impossible.
3. The create and rename refusal rules for canonically equivalent targets
   and reserved spellings.
4. Keeping `ADR 0004`, L1, points 2 and 5, L29, points 1 and 6, and L29,
   points 4 and 5 as superseded by this ADR, with the normalisation
   lookup fallback kept disabled until `normalised_siblings` (Decision 4)
   passes on macOS 27 Apple silicon.

### 3. Proposed reversible mapping grammar and table for S3

**Working** (proposed input to S3; becomes **Firm** when S3 is frozen for
the first macOS release that enables the lookup fallback, parallel to L24,
point 5 and L25). Revisit if: `normalised_siblings` (Decision 4) or S3
review finds that a common macOS tool mishandles the `~ironafs~` prefix,
or that non-UTF-8 entries need escaping in the same namespace.

#### Proposed grammar

Reserve one visible, pure-ASCII prefix of 9 bytes: `~ironafs~`. Every byte
in `~ironafs~`, its single-letter form tag, its delimiter `~` and its
lowercase hexadecimal digits (`0`–`9`, `a`–`f`) is invariant under Unicode
NFC, NFD, NFKC and NFKD, contains neither `/` nor NUL, is not `.` or `..`,
and is not dot-hidden in POSIX shells or Finder.

Three disjoint forms live under `~ironafs~` (each header is 11 bytes):

| Form | Syntax | Max raw length | Presented length | Purpose |
|---|---|---|---|---|
| Literal lookalike escape (`L`) | `~ironafs~L~<raw>` | 244 bytes | `11 + raw.len()` (at most 255) | Real raw name starting with `~ironafs~` that has no canonically equivalent sibling in the directory. Decoding strips one leading `~ironafs~L~`. |
| Self-describing collision form (`X`) | `~ironafs~X~<lower-hex(raw)>` | 122 bytes | `11 + 2 × raw.len()` (at most 255) | Any entry in a canonical-equivalence collision (including a colliding lookalike) whose raw length is at most 122 bytes. Pure ASCII; decoding converts canonical lowercase hex directly back to exact raw bytes with no directory-state lookup. |
| Digest short alias (`H`) | `~ironafs~H~<64-lower-hex-digest(raw)>` | 255 bytes | 75 bytes (fixed) | Any colliding entry of 123 to 255 raw bytes, or any non-colliding literal lookalike of 245 to 255 raw bytes. Pure ASCII; S3 fixes the 256-bit cryptographic digest via `ironafs-crypto` (adopted before M4; C5, point 1's in-house SHA-256 exception is not widened here). Resolved through a verified per-directory reverse binding to the exact raw bytes present in the current directory snapshot. |

Any entry that does not start with `~ironafs~` and has no canonically
equivalent sibling in the directory is listed as `<raw>` unchanged.

**Canonical decode and refusal rules:**

- Only canonical lowercase hex (`[0-9a-f]`) of even length decoding to a
  valid contract `Name` (`1..=122` bytes for `X`; exact 64 lowercase hex
  digits for `H`) is accepted. Uppercase hex, odd lengths, non-hex
  characters, invalid decoded `Name` bytes, out-of-range lengths, unknown
  tags after `~ironafs~`, or a bare `~ironafs~` name are refused with
  `OutOfRange` (`EINVAL`).
- `~ironafs~L~<rest>` is accepted only when `<rest>` is a valid `Name` of
  at most 244 bytes starting with `~ironafs~`; otherwise refused with
  `OutOfRange` (`EINVAL`). Its `<rest>` is then resolved under the same
  collision/fallback rule as a bare name, so a colliding lookalike cannot
  bypass `X`/`H` through `L`.
- Canonical equivalence is defined over valid UTF-8 names using one
  registered Unicode edition selected in S3. Non-UTF-8 raw names are not
  canonically equivalent to any other name; whether FSKit passes non-UTF-8
  bytes through or requires `X`/`H` escaping is settled by S3 and M4
  observation.
- **Exact round-trip or explicit listing failure:** every listed name
  must decode back to the exact raw bytes of its one directory entry. If
  an entry's raw bytes are not a valid contract `Name` (for example over
  255 bytes), if two distinct entries map to the same presented name (such
  as a digest collision), or if the reverse-binding table cannot hold a
  required `H` binding within its byte budget, the entire listing fails
  explicitly with `VfsError::Protocol` (`EIO`).

#### Proposed mapping table

UTF-8 bytes used below: NFC `caf\u{00e9}` = `63 61 66 c3 a9` (5 bytes);
NFD `cafe\u{0301}` = `63 61 66 65 cc 81` (6 bytes); `~ironafs~` =
`7e 69 72 6f 6e 61 66 73 7e` (9 bytes). `<H(raw)>` denotes the 64
lowercase hex digits of `digest(raw)`.

| Case | Directory raw entries (hex / length) | Listed macOS name(s) | Submitted lookup / mutation input | Outcome and exact round-trip check |
|---|---|---|---|---|
| 1. Single composed entry (no collision) | `caf\u{00e9}` (`63 61 66 c3 a9`, 5 B) | `caf\u{00e9}` | `caf\u{00e9}` (exact); `cafe\u{0301}` (NFD) | `caf\u{00e9}` -> **Exact** (reads and mutations allowed, round trips to `63 61 66 c3 a9`). `cafe\u{0301}` -> **Fallback** (read-only; write, truncate, unlink, rename and access upgrade refused with `EACCES`). |
| 2. Composed + decomposed siblings (short, `<= 122` B) | `caf\u{00e9}` (5 B) and `cafe\u{0301}` (6 B) | `~ironafs~X~636166c3a9` (21 B) and `~ironafs~X~63616665cc81` (23 B) | Bare `caf\u{00e9}` or bare `cafe\u{0301}`; `~ironafs~X~636166c3a9`; `~ironafs~X~63616665cc81` | Both bare lookups -> **`ENOENT`** (ambiguous; exact bytes do not win). `~ironafs~X~636166c3a9` -> **Alias** -> exact `63 61 66 c3 a9` (reads and mutations allowed). `~ironafs~X~63616665cc81` -> **Alias** -> exact `63 61 66 65 cc 81` (reads and mutations allowed). Independent of listing order. |
| 3. Literal alias lookalike (non-colliding, `<= 244` B) | `~ironafs~X~636166c3a9` (21 B), with or without `caf\u{00e9}` and `cafe\u{0301}` | `~ironafs~L~~ironafs~X~636166c3a9` (32 B) | `~ironafs~L~~ironafs~X~636166c3a9`; `~ironafs~X~636166c3a9` | `~ironafs~L~~ironafs~X~636166c3a9` -> strips `~ironafs~L~` -> **Exact** raw `~ironafs~X~636166c3a9` (reads and mutations allowed). `~ironafs~X~636166c3a9` decodes to `63 61 66 c3 a9` (`caf\u{00e9}` if present, else `ENOENT`), never selecting the lookalike. |
| 4. Literal alias lookalike in a collision (`<= 122` B) | `~ironafs~caf\u{00e9}` (14 B) and `~ironafs~cafe\u{0301}` (15 B) | `~ironafs~X~7e69726f6e6166737e636166c3a9` (39 B) and `~ironafs~X~7e69726f6e6166737e63616665cc81` (41 B) | `~ironafs~L~~ironafs~caf\u{00e9}`; either `~ironafs~X~...` | `L`-form lookup is ambiguous -> **`ENOENT`**. Each `X`-form -> **Alias** -> its exact raw bytes. |
| 5. Length boundary: colliding pair straddling 122 / 123 B | `a`×120 + `\u{00e9}` (122 B) and `a`×120 + `e\u{0301}` (123 B) | `~ironafs~X~<244-hex>` (255 B) and `~ironafs~H~<H(raw123)>` (75 B) | Bare either form; `~ironafs~X~<244-hex>`; `~ironafs~H~<H(raw123)>` | Bare lookups -> **`ENOENT`**. `X`-form (255 B) -> **Alias** -> exact 122 B raw name. `H`-form (75 B) -> verified reverse binding -> **Alias** -> exact 123 B raw name. Both fit `MAX_NAME_BYTES` (255). |
| 6. Length boundary: long colliding pair (`254` B and `255` B) | `a`×252 + `\u{00e9}` (254 B) and `a`×252 + `e\u{0301}` (255 B) | `~ironafs~H~<H(raw254)>` (75 B) and `~ironafs~H~<H(raw255)>` (75 B) | Bare either form; either `H`-form | Bare lookups -> **`ENOENT`**. Each `H`-form -> verified reverse binding -> **Alias** -> its exact raw bytes. |
| 7. Length boundary: lookalike at 244 B vs 245–255 B (non-colliding) | `~ironafs~` + `a`×235 (244 B); separately `~ironafs~` + `a`×246 (255 B) | `~ironafs~L~<244 B>` (255 B); `~ironafs~H~<H(raw255)>` (75 B) | `~ironafs~L~<244 B>`; `~ironafs~H~<H(raw255)>`; bare 244/255 B lookalike | `L`-form (255 B) -> **Exact** 244 B raw name. `H`-form (75 B) -> verified reverse binding -> **Alias** -> 255 B raw name. Bare reserved spelling -> **`EINVAL`**. |
| 8. Unpresentable entry (over cap or unsafe) | Raw entry of 256 B (over `MAX_NAME_BYTES`), or invalid `Name` bytes, or duplicate `H`-digest, or reverse-binding table exhausted | *(none: listing fails)* | `readdir` / `enumerateDirectory` | **Explicit listing failure** (`VfsError::Protocol` -> `EIO`). No partial listing is returned and no entry is truncated or dropped. |
| 9. Removal of one colliding sibling | Start with Case 2; unlink `~ironafs~X~63616665cc81` (NFD) | After removal: `caf\u{00e9}` (bare) | `~ironafs~X~63616665cc81`; `~ironafs~X~636166c3a9`; bare `caf\u{00e9}`; bare `cafe\u{0301}` | Unlink removes only raw `63 61 66 65 cc 81` (L29.6). Afterwards: `~ironafs~X~63616665cc81` -> **`ENOENT`** (never selects `caf\u{00e9}`). `~ironafs~X~636166c3a9` -> **Alias** -> still resolves to `caf\u{00e9}`. Bare `caf\u{00e9}` -> **Exact**. Bare `cafe\u{0301}` -> **Fallback** (read-only). |
| 10. Recreation of removed sibling | From Case 9, another client creates raw `cafe\u{0301}` (6 B), or a macOS caller tries `O_CREAT` `cafe\u{0301}` | After remote recreation: `~ironafs~X~636166c3a9` and `~ironafs~X~63616665cc81` (same spellings as Case 2) | macOS `O_CREAT` `cafe\u{0301}`; after remote recreation, lookup `~ironafs~X~63616665cc81` and bare `caf\u{00e9}` | macOS `O_CREAT` of equivalent sibling -> **`EEXIST`** (L29.5). After remote recreation: `~ironafs~X~63616665cc81` -> **Alias** -> new `cafe\u{0301}` entry (alias names a raw name, not a file); bare `caf\u{00e9}` -> **`ENOENT`**. Open handles to prior files keep their own handle identity (C13). |
| 11. Removal and recreation of long short-alias (`H`) entry | From Case 6, unlink `~ironafs~H~<H(raw255)>`, then recreate same 255 B raw name (or different 255 B sibling) | Absent while deleted; same `~ironafs~H~<H(raw255)>` once same raw bytes recreated | `~ironafs~H~<H(raw255)>` while deleted, then after recreation | While deleted -> **`ENOENT`** (stale binding never resolves to `raw254`). After recreating exact `raw255` -> **Alias** -> new `raw255` entry. Creating any other raw bytes gets a different digest, leaving `<H(raw255)>` at **`ENOENT`**. |
| 12. Fallback parent guard | Directory `dir\u{00e9}` (NFC, non-colliding) containing `file.txt` | `dir\u{00e9}` / `file.txt` | Resolve parent via NFD `dire\u{0301}`, then open `file.txt` for read vs write/truncate/unlink/rename | Read open succeeds (fallback read-only). Write open, truncate, create, unlink or rename under fallback-reached parent -> **`EACCES`**, even though `file.txt` is pure ASCII. Resolving parent via exact `dir\u{00e9}` (or reversible alias if colliding) permits destructive child ops. |

### 4. Specify `normalised_siblings` for the M4 FSKit gate on macOS 27 Apple silicon

**Firm** for the gate rule (the macOS lookup fallback is not enabled
until `normalised_siblings` passes and validates the choice); **Working**
for the exact harness details until M4 begins. Revisit the harness
details if: macOS 27 FSKit changes its handler signatures or a newer
macOS release enters the matrix (each release re-runs `normalised_siblings`
as part of L13).

1. **Venue and prerequisites.** Runs on **macOS 27 on Apple silicon**
   (`aarch64-apple-darwin`, L8, L13, L37 point 2) against the future M4
   FSKit implementation mounted over a synthetic test volume / disposable
   test cell (L40; ADR 0001). Every run records the macOS build, FSKit
   SDK version, hardware architecture, client revision and full hex byte
   transcripts.
2. **Byte-level recording requirement.** For every sub-case below, the
   FSKit extension and test harness record, as exact hexadecimal byte
   sequences (never lossy UTF-8 strings alone):
   - **Bytes listed:** each entry's raw AFS bytes from the core and the
     exact `FSFileName` bytes emitted by `enumerateDirectory`, plus any
     listing error returned;
   - **Bytes submitted:** the exact `FSFileName` bytes received by the
     FSKit handler (`lookupItem`, `renameItem`, `setAttributes`,
     `open`/`DataCacheHandler`, `createItem`, `removeItem`), the client
     caller's raw input bytes (exercising both POSIX syscalls and
     normalising macOS APIs such as `Foundation` / `FileManager`), the
     layer's decoded resolution class (`Exact`, `Alias`, `Fallback`,
     `Ambiguous`, `Invalid`), the raw AFS bytes acted on (or `none`), and
     the POSIX error returned to the caller.
3. **Required sub-cases of `normalised_siblings`:**
   - **Lookup:**
     - coexisting NFC (`caf\u{00e9}`) and NFD (`cafe\u{0301}`) siblings:
       bytes listed show both reversible aliases (never bare, never
       dropped); bare NFC and bare NFD lookups both fail (`ENOENT`);
       each alias resolves uniquely to its own raw sibling and reads its
       distinct marker content;
     - literal alias lookalike (`~ironafs~X~636166c3a9`) coexisting with
       both siblings: listed escaped (`~ironafs~L~...`); alias lookup
       reaches NFC, escaped lookup reaches the lookalike;
     - length boundaries (122 B / 123 B colliding pair, 254 B / 255 B
       colliding pair, 244 B / 255 B lookalike, and an unpresentable
       entry): exact round trips for all presentable cases, explicit
       listing failure (`EIO`) with zero partial entries for the
       unpresentable case;
     - removal of one sibling by alias, verification that the removed
       alias returns `ENOENT` and never selects the surviving sibling,
       then remote recreation of the same raw bytes and verification that
       the same alias resolves to the recreated entry (independent of
       directory entry order);
     - non-colliding NFC entry alone: exact lookup resolves `Exact`, NFD
       lookup resolves `Fallback` (read-only).
   - **Rename:**
     - rename by bare ambiguous source or target while siblings coexist ->
       refused (`ENOENT`), both siblings unchanged;
     - rename by fallback source or fallback replacing target (non-colliding)
       -> refused (`EACCES`), entry unchanged;
     - rename of an exact ASCII child reached through a fallback-reached
       parent directory -> refused (`EACCES`), child and parent unchanged;
     - non-replacing rename whose target is canonically equivalent to an
       existing entry -> refused (`EEXIST`), no sibling created;
     - rename by reversible alias (with exact or alias-reached parent) ->
       renames only the targeted raw sibling (`L29.6`), leaving the other
       sibling intact; bytes submitted and raw target verified.
   - **Truncation:**
     - `open(..., O_WRONLY | O_TRUNC)` and `truncate()` / `setAttributes`
       size change by bare ambiguous name -> refused (`ENOENT`), neither
       sibling modified;
     - truncation by fallback name or through a fallback-reached parent ->
       refused (`EACCES`), size and contents unchanged;
     - truncation by unambiguous exact name or by reversible alias ->
       truncates only the exact resolved raw entry, leaving any sibling
       intact.
   - **Item reuse:**
     - lookup and open a non-colliding entry via fallback (read-only),
       close and force `reclaimItem` / kernel cache purge (`setCacheState`
       `.revoke` / pressure), then re-lookup by exact name (and in the
       reverse order: exact lookup/open, reclaim, then fallback lookup);
     - repeat with colliding siblings via alias -> reclaim -> bare lookup
       and via alias -> reclaim -> sibling's alias;
     - record `FSItem` identity, reclaim callbacks, bytes submitted and
       item fallback-state transitions at every step, proving that item
       reuse neither grants write/mutate authority to a fallback-reached
       lookup nor misroutes a reused item to the wrong sibling.
   - **Access upgrade:**
     - open a non-colliding entry through the lookup fallback (read-only),
       then request a write-capable open / `DataCacheHandler` access
       upgrade on the same item -> refused (`EACCES`), bytes unchanged;
     - paired positive control: open by unambiguous exact name (and, for
       colliding siblings, by reversible alias) and upgrade / open for
       write -> succeeds on the exact resolved raw entry;
     - verify that a fallback-reached parent cannot be upgraded to allow
       child mutations.
4. **Validation gate before enabling fallback.** Observed macOS 27
   normalisation and collision results from `normalised_siblings` must
   validate both the reversible alias spelling (proving macOS/FSKit does
   not normalise, mangle or refuse the chosen ASCII forms) and
   fallback-state tracking across item reuse and access upgrades before
   L29, point 3's lookup fallback is enabled in any shipped macOS build.
   If `normalised_siblings` fails or cannot prove fallback tracking across
   item reuse, the macOS layer ships with the normalisation lookup
   fallback **disabled** (exact bytes only, still obeying L1, points 2
   and 5).

## Consequences

- **What changes if accepted.**
  - `ADR 0004`, L29, points 4 and 5 are partly superseded for macOS so
    canonically equivalent siblings are both listable and uniquely
    selectable without violating L1, points 2 and 5, and destructive
    operations can target them safely by reversible alias.
  - `ADR 0004`, S3 gains the explicit remit for reversible collision
    forms, lookalike escaping, length-limit short aliases, explicit
    listing failure and `normalised_siblings` gating.
  - No Rust code or crate boundary changes in this ADR: `ironafs-vfs`
    keeps its pure `#![no_std]` Linux codec today; the macOS name codec
    and FSKit layer arrive only after S3 is reviewed and M4's
    `normalised_siblings` gate runs.
- **Costs.**
  - Colliding entries on macOS appear under machine-readable ASCII
    `~ironafs~X~...` or `~ironafs~H~...` names rather than their raw
    Unicode strings, and literal `~ironafs~...` names incur escaping.
  - Short aliases (`H`) for 123–255-byte colliding names and 245–255-byte
    lookalikes require a bounded per-directory reverse-binding table in
    the macOS layer/core and a cryptographic digest via `ironafs-crypto`
    (available before M4).
  - Running `normalised_siblings` adds a required native macOS 27 Apple
    silicon measurement to the M4 gate before the lookup fallback can be
    enabled.
- **What is ruled out.**
  - Letting exact bytes win when a canonically equivalent sibling exists
    in the same directory.
  - Listing-order or counter-based collision suffixes.
  - Dropping or hiding one sibling from a directory listing.
  - Granting write, truncate, unlink, create or rename access through a
    lookup-fallback item or a fallback-reached parent directory.
  - Enabling the macOS normalisation lookup fallback without executed
    `normalised_siblings` evidence on macOS 27 Apple silicon.
- **Next (tracked when M4 opens).**
  - Owner decision on this proposed ADR after Class S review on the
    Strongest row (`docs/workflow.md` §2).
  - Write and review S3 (the macOS layer and name-codec specification),
    including golden vectors, round-trip property tests, reject corpus
    and fuzz target (`docs/specs/testing.md`, 5.2.1), choosing the
    registered Unicode edition and digest function.
  - Execute `normalised_siblings` on macOS 27 Apple silicon during M4
    before enabling the lookup fallback.

## Alternatives considered

- **Let exact bytes win during a collision.** Simpler and requires no
  alias grammar. Rejected because macOS applications and frameworks can
  normalise a path component between NFC and NFD before submitting a
  mutation, silently turning an exact match for one sibling into a
  destructive operation on the other.
- **Listing-order or numeric suffixes (`café (1)`, `café (2)`).**
  Familiar to desktop users, but unstable: adding, removing or reordering
  entries shifts which file gets `(1)` vs `(2)`, causing a saved path or
  in-flight operation to silently select or delete the wrong file.
- **Drop or hide one colliding entry from listings.** Violates **Firm**
  L1, point 2 and O22, point 3 (no silently partial listings).
- **Normalise or rename colliding entries on the fileserver.** Violates
  **Firm** L1, point 5 and L29, point 1, and breaks Linux and other AFS
  clients sharing the cell.
- **Authorise collision forms inside S3 without a superseding ADR.**
  Refused by `docs/adr/README.md` and `docs/specs/README.md`: L29, points
  4 and 5 are **Firm**, so S3 cannot change them.
- **Include a human-readable non-ASCII stem in collision forms (such as
  `café~ironafs~<tag>`).** Rejected for colliding entries because macOS
  or an application can normalise the non-ASCII stem, breaking byte-exact
  round trips unless the decoder ignores the stem (which would admit
  multiple spellings for one alias). Pure ASCII `~ironafs~X~<hex>` and
  `~ironafs~H~<digest>` are invariant under Unicode normalisation.
- **Dot-prefixed reserved namespace (such as `.ironafs-raw-...`).**
  Rejected because a leading `.` hides colliding user files from `ls` and
  Finder on macOS.
- **Disable the macOS normalisation lookup fallback permanently.**
  Avoids collision forms entirely, at the cost of breaking macOS
  applications that normalise names on single-entry directories. Kept as
  the safe gated default if `normalised_siblings` fails to validate
  fallback tracking across item reuse.

## Review

Status: `proposed` (2026-12-25). Class S review on the Strongest row
(`docs/workflow.md` §2) and owner decision are pending.

### Supersession sweep

Searched and read in full every document and source file in the
repository stating or citing `ADR 0004`, L29, points 4 and 5, S3, or the
macOS name presentation and fallback rules.

| Old-rule file read in full | Hit and disposition |
|---|---|
| [ADR 0004 overview](0004-architecture.md) | Status line gains a proposed partial-supersession pointer to ADR 0012. `S3` in `Specification items` is amended to add the reversible collision-form remit, explicit listing failure and `normalised_siblings` gate, citing proposed ADR 0012. |
| [ADR 0004, part 2](0004-architecture-2-os-layers.md) | Status line gains a proposed partial-supersession pointer to ADR 0012. `L29` keeps its accepted Firm text intact with a parenthetical reciprocal pointer to proposed ADR 0012 for points 4 and 5 (matching N31's ADR 0007 annotation). `L13` gains a cross-reference note pointing to proposed ADR 0012's `normalised_siblings` gate before enabling L29, point 3's fallback. `L1`, `L25`, `L29` points 1–3, 6–7 and Consequences remain consistent. |
| [ADR index](README.md) | Adds the row for proposed ADR 0012 and cross-references the proposed partial supersession of L29, points 4 and 5, and S3 on ADR 0004's row. |
| [VFS contract spec](../specs/vfs-contract.md) | Section 2, point 2 (S3 and macOS name codec scope) and section 5.2, point 2 (255-byte `NAME_MAX` / `FSVolume` cap) updated to reference proposed ADR 0012 beside L29, points 3 to 6. Section 1 (cites L29, points 1 and 2 only), section 5.12, point 5 (`Protocol` -> `EIO`) and section 11 (L29, point 3 trigger) remain consistent. |
| [Directory format spec](../specs/directory-format.md) | Section 5.4, point 12 (raw-octet uniqueness citing L29, point 4) and point 15 (explicit listing failure when a name cannot be presented and reversed) updated to reference proposed ADR 0012. Section 1, section 2, point 2 and section 9 (L1, points 2 and 5; L29, point 1) remain consistent. |
| [`crates/ironafs-vfs/src/name.rs`](../../crates/ironafs-vfs/src/name.rs) | Module doc comment updated to cite `L29, points 3 to 6; proposed ADR 0012` for the unimplemented macOS lookup fallback and reversible collision forms. No runtime code changes. |

| Related files read and checked | Disposition |
|---|---|
| [ADR 0004, part 1](0004-architecture-1-core.md) | `C4`, point 1 (`ironafs-vfs` holds the name codec for L24, L25, L29), `C7`, `C10`, `C13` remain consistent; unchanged. |
| [ADR 0004, part 3](0004-architecture-3-operations.md) | `O22`, point 3 (no silent wrong answer / partial listing), `O46`, `O48`, `O50`, point 5 (M4 macOS) remain consistent; unchanged. |
| [ADR 0004, part 4](0004-architecture-4-negotiation.md) | `N42` (per-volume capabilities) and `N46` remain consistent; unchanged. |
| [`crates/ironafs-vfs/src/lib.rs`](../../crates/ironafs-vfs/src/lib.rs), `src/name/linux.rs`, `src/name/tests.rs`, `tests/it/name.rs` | Cover raw `Name` and the Linux codec (L29, points 1 and 2) only; unchanged. |
| [Test strategy spec](../specs/testing.md), [Specs README](../specs/README.md), [macOS options note](../research/2026-11-19-macos-options.md), `AGENTS.md`, `docs/coding-standards.md`, `docs/workflow.md` | State general ADR/spec/gate rules, E63 macOS SDK limits, or historic research; no old L29.4–5 rule restated; unchanged. |

| Actor | L29.4–5 supersession and S3 remit | `normalised_siblings` gate |
|---|---|---|
| Maintainer's session | Reviews this ADR on the Strongest row (`docs/workflow.md` §2) before accepting it and dating the partial supersession in ADR 0004 and `docs/adr/README.md`. Blocks S3 or macOS name-codec code until accepted. | Requires executed macOS 27 Apple silicon byte transcripts and Class S review of `normalised_siblings` before enabling L29, point 3's lookup fallback in M4. |
| Contributors and agents | Must not implement macOS reversible aliases or relax L29.4–5 from S3 alone; must preserve exact round trips or explicit listing failure and refuse fallback-parent mutations. | Must implement and run `normalised_siblings` on macOS 27 Apple silicon as part of M4's gate, recording raw hex bytes listed and submitted across all five operation families. |
| Bots and CI | Existing `reuse lint`, `cargo xtask check` and `check-fuzz-manifest` apply unchanged today; when M4 adds the macOS name codec, its decoder joins `fuzz/decoders.tsv` and `testing.md`, 5.2.1's checks. | M4's private macOS 27 Apple silicon venue (O49, point 4; L37, point 2) runs `normalised_siblings` as a required gate check before fallback is enabled. |
