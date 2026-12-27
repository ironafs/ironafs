<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0016: Listings and file times of a mount that keeps nothing

Status: accepted (2026-12-26), by the owner. Part of issue #90; it has no
design issue of its own. Class S. Where nothing may be kept between requests,
it partly supersedes C22, point 7 (Firm), and C20, point 1 (Working), of
[ADR 0004](0004-architecture.md). It also says how L1, point 2 (Firm), and
C46, point 4 (Working), read for two file times; neither is superseded.
Numbers 0012 to 0014 are held by drafts that have not landed.

## Context

Read from the project's own text (INSPECTED at `3f8992c4`), except point 4.

1. **The first mount keeps no answers.** Until the client may rely on a
   server's promises, every status, name, listing and byte comes from calls
   made for the request at hand, and nothing is kept for another
   ([callbacks.md](../specs/callbacks.md), 5.1.1, point 2, "What a fresh read
   means"; C20, point 1). Volume locations are apart: they keep C33's rules.
2. **C22, point 7, asks for something kept.** A resumed cookie "is checked
   against the handle's own snapshot, not against the directory's live
   version". Such a mount has no contents to check it against. callbacks.md,
   5.1.1, already lets a changed directory fail with `Stale`, which the firm
   line does not allow.
3. **Two times have no source.** The contract's `Attributes` requires access,
   modification and change times
   ([vfs-contract.md](../specs/vfs-contract.md), 5.7, point 1). The evidence
   of the AFS-3 status reply supplies the modification time only
   ([wire-time.md](../specs/wire-time.md), Q5). Two lines of ADR 0004 speak of
   "a made-up attribute". By L1, point 2, a layer never "turns an error into
   success, an empty or short listing, zero bytes or a made-up attribute". By
   C46, point 4, "A failure never looks like success". Both are about a
   failure that is hidden.
4. **Linux has two replies for them** (the kernel's UAPI header, as
   [fuse-codec.md](../specs/fuse-codec.md), 5.1, point 5, and 5.4, point 10,
   record it: CONFIRMED there). The reply to STATX says by a mask which fields
   are filled. The older one, used by LOOKUP and GETATTR, has three times and
   no such mask. What macOS and Windows can leave out of theirs is not
   established here.

## Decision

1. **A listing where nothing may be kept.** Where nothing may be kept between
   requests, the handle's snapshot is the directory's version and entry
   count. Each page is fetched afresh and served only while the directory
   still has that version; otherwise the listing fails with `Stale`.
   **Firm**, as an exception to C22, point 7, and to C20, point 1.
   - **When the snapshot is taken.** Opening takes none. A page asked for from
     the start (`Cookie::START`) takes it, from the fetch that serves that
     page, and it replaces an earlier one. Cookies of the earlier one then
     fail with `Stale`, unless version and count are the same.
   - **What is compared.** The version is the one in the status that came with
     the contents. The count is of every entry in the whole checked object,
     `.` and `..` included, before a page is cut from it. Each later page
     compares both before anything of it is delivered, and if either differs
     the listing fails with `Stale`. That holds when only the count differs: a
     version stands for one content, so this is not the directory that the
     listing began with.
   - **The end.** The empty last page is fetched and compared like any other.
     The saved count alone never ends a listing.
   - **Cookies.** What the operating system gets is a number that means
     something to this handle only, and continues after the entry it came
     with. The handle looks it up in state of its own, as C22, point 7, says.
     One from another handle, or never given out by this one, fails with
     `Stale`. A cookie stays bound to the context, generation, handle,
     directory incarnation and version.
   - **The volume's incarnation.** C13, point 1, stands: the handle is bound to
     it. The first page records what the client knows of it, which is the
     values of the location entry and site it used that
     [volume-incarnation.md](../specs/volume-incarnation.md), 5.1.1, compares.
     Each later page compares its own. If they differ or cannot be compared,
     the page fails with `Stale` and the handle is finished: starting over
     needs a new open. This moves no other handle and no other context. What
     it cannot see is under "Consequences".
   - **Rights.** Every page, the empty last one included, needs a current
     rights grant on the live directory (C22, point 6). An undecided grant may
     let the fetch go out, but not the page.
   - **What the handle keeps** is the version, the count, the incarnation's
     values and the numbers that tell its cookies apart. They are compared,
     and never served, shared or taken as authority. No name, status or byte of
     an earlier page is kept.
   - Wherever the directory's contents may be kept, C22, point 7, stands as it
     is.
2. **Times that the server does not supply.** Where the server supplies no
   access or change time, the core reports none. A reply that can leave a
   time out does so. A reply that cannot shows the modification time in its
   place, and the documentation says so. This is not a made-up attribute.
   **Firm**, as a reading of L1, point 2, and with it of C46, point 4: no
   failure is hidden, since the server was asked and has no such time.
   - Each of the two times is judged by itself. It holds for them and no other
     attribute. The creation time keeps N47, point 6.
   - A time that the server did send, that the reply at hand carries and that
     cannot be represented is still an error. A time the reply has no field
     for fails nothing.

### What it supersedes

| Line | Its words | Now |
|---|---|---|
| C22, point 7 (Firm) | "the cookie is checked against the handle's own snapshot, not against the directory's live version." | point 1, only where nothing may be kept between requests |
| C20, point 1 (Working) | "Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse." | the same, only for the values that point 1 lets a directory handle keep and compare |

Read, not superseded:

| Line | Its words | How it reads |
|---|---|---|
| L1, point 2 (Firm) | "a made-up attribute" | point 2 says what is none |
| C46, point 4 (Working) | "a made-up attribute" | the same |

No other firm line changes. C13, point 1, and C22, point 6, are applied, and so
is the last sentence of C22, point 7.

## Consequences

- **Every page costs the whole directory.** The first read path fetches a
  directory in one piece. A listing of many pages therefore fetches and decodes
  all of it for each page, and once more for the empty page that ends it, even
  if nothing changes. The cost grows with the square of the directory's size.
- **A long listing can fail.** If someone changes the directory while it is
  read page by page, the next page is answered with `ESTALE` on Linux. What
  `ls` prints for an error after a first page is not measured (fuse-codec.md,
  section 13, Q1, part 1). The listing must be started again, and a directory
  that changes all the time may never be listed whole.
- **What the comparison does not see.** Two versions are mixed only if version,
  count and every compared incarnation value agree. That can happen when a
  volume is restored in place under the same ids and repeats a version, or when
  the client still holds the location entry from before a change. Without
  authentication, someone on the path can also forge all of them, as they can
  forge the names themselves.
- **`ls -lu` and `ls -lc` can show the modification time.** So a change of mode
  or owner alone does not show as a new change time, and a program that looks
  for one, such as a backup, misses it. STATX's reply says that the two times
  are missing, LOOKUP's and GETATTR's cannot, so two programs on one machine
  can be told different things. Linux sends STATX only from protocol 7.39, and
  which of the replies answers a given program is not measured. The user
  documentation will say all this.
- **macOS and Windows.** The rule holds there too. Whether their replies can
  leave a time out is for each layer's specification to establish before that
  layer ships; if not, the modification time is shown.
- **The code does not do this yet.** `Attributes` in `ironafs-vfs` requires
  both times, and `ironafs-fuse` sets every basic bit of the mask. Both change
  with the first code that serves attributes from a server. Until then
  vfs-contract.md, fuse-codec.md and wire-time.md mark the difference. No core
  serves such a listing yet; the scripted core of the tests already ends a
  cookie when the directory changes.
- **File handles** of such a mount are bound to an incarnation as well (C13,
  point 1). How they record it is not decided here, and the mount's
  specification has to say.
- **Nothing here opens a gate.** ADR 0015, "Prerequisites", stays as it is.

## Alternatives considered

- **Keep the directory's contents in the handle until it is closed.** C22,
  point 7, would stand. But one unauthenticated reply would then serve several
  requests, which callbacks.md, 5.1.1, excludes.
- **Serve later pages whatever the version.** Names could be missing or appear
  twice, with no sign of it.
- **Give the operating system the entry's position as it is.** The same number
  would be good on every handle, so a cookie from another one could not be
  refused.
- **Show 1 January 1970 for a missing time.** It looks like a date somebody
  set.
- **Refuse attributes without all three times.** Then no file can be looked up
  on any server that we have evidence for.

## Review

**Who decides.** The owner decided both rules on 2026-12-26: the first
paragraphs of points 1 and 2, but for the words after "Firm". The points under
them were written by `claude-code:claude-opus-5-6` and are what the readings
below judge.

**The first text,** read on 2026-12-26 at `67af3213` by two families, neither of
which disputes the two rules:

- `codex:gpt-6.2-sol` (xhigh, codex CLI): FAIL, 10 majors, 2 minors; security
  FAIL.
- `gemini:gemini-4-neon-high`: FAIL, 2 blockers, 6 majors; security FAIL. The
  pin is calibrated on IronAFS for design reviews with repository access.

All were checked at their source. All are answered in fix round 1, in our own
words.

| Finding | Severity | From | Kind | Answer |
|---|---|---|---|---|
| A bare position as cookie cannot be told from another handle's, and can repeat its entry | blocker, major | both | correctness | confirmed. Point 1, "Cookies". The last sentence of C22, point 7, is no longer superseded |
| A volume that moves or is restored between pages can pass version and count | blocker, major | both | correctness | confirmed. Point 1, "The volume's incarnation"; what stays is under "Consequences"; volume-incarnation.md, 5.2, point 5; 5.4, point 1; 5.6, point 1 |
| No rule for a count that differs alone, for the empty last page, or for when the snapshot is taken | major | both | contract | confirmed. Point 1, first three sub-points; callbacks.md, 5.1.1; directory-format.md, 5.6, point 2 |
| The contract let an uncached handle use the rule for kept contents | major | codex | contract | confirmed. vfs-contract.md, 5.5, point 3, has the two cases apart |
| A page could leave with its grant undecided | major | codex | contract | confirmed. Point 1, "Rights"; vl-fs-read.md, 5.7, point 7 |
| C20, point 1, was contradicted and not named | major | codex | consistency between parts | confirmed. "What it supersedes"; a note at C20 |
| C46, point 4, was not named, and L1, point 2, was called superseded in one place and standing in another | major | both | consistency between parts | confirmed. "Read, not superseded", and the same in ADR 0004, its parts and the index |
| The error for a time that cannot be represented reached fields the reply does not have | minor | codex | contract | confirmed. Point 2, second sub-point |
| Specifications still treated the time decision as open, or still stated the old rules | major | both | consistency between parts | confirmed. The sweep below |
| The citation for the two replies was wrong, and the mask's two bits had no recorded source | major | gemini | other | confirmed. Context, point 4; the bits read in the registered header (E74, digest checked) |
| fuse-codec.md and wire-time.md read as if the code did this already | major | both | consistency between parts | confirmed. Both now say that it does not |
| Costs were missing, and what programs see was promised beyond the evidence | major, minor | both | other | confirmed. "Consequences" |

The repair found one more: STATX's reply was to hold zero in a time it leaves
out, and the header's comment says that such fields still serve `stat()`. It
now holds the modification time, with the bit clear (fuse-codec.md, 5.5,
point 8).

**The supersession sweep** (2026-12-26), over the whole repository but for the
review records and research notes. Searched: "C22" with points 6 and 7, "C20",
"C46" with point 4, "L1, point 2", "made-up attribute", "snapshot", "cookie",
"enumeration", "access time", "change time", "atime", "ctime", "Q5", and "ADR
0016". Then the sections of each file below that state a changed rule were read
whole.

| File | What was done |
|---|---|
| ADR 0004 and its parts 1 and 2; the index | status lines; notes at C20, C22, C46 and L1 |
| callbacks.md | 5.1.1, "What a fresh read means" |
| vfs-contract.md | section 1's table and quotes; 5.5, point 3; 5.6, point 7; 5.7, point 1 |
| volume-incarnation.md | 5.2, point 5; 5.4, point 1; 5.6, point 1 |
| vl-fs-read.md | section 1; 5.7, points 4 and 7; Q1, row 8 |
| directory-format.md | section 2; 5.6, point 2 |
| fuse-codec.md | section 1; 5.1, point 5; 5.4, point 10; 5.5, point 8; section 9; Q1 |
| wire-time.md | the opening; section 1; 5.5; sections 8 and 9; 10.5, T6; Q5 |
| the specifications' index | the "Implements" column of these seven; row E74 |
| Quotes of L1, point 2, in directory-format.md, and of C46, point 4, in seams-and-scheduling.md | read; left as they are, since neither page carries file times |
| `ironafs-vfs` (`attributes.rs`), `ironafs-fuse` (`reply.rs`, `driver/convert.rs`) and their tests | state the old rule for the two times, as the code still does. They change with it ("Consequences") |
| `ironafs-vfs` (`listing.rs`), `ironafs-test-support` (the scripted core and the contract tests) | cookies are looked up and refused as point 1 says; no change |

**For each actor:** both rules bind the client's code and its specifications.
They ask nothing of the maintainer's session, of contributors and their agents,
or of bots, so no instruction to any of them changes.
