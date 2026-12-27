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
   record it: CONFIRMED there). The reply to STATX carries a mask with a bit
   for each of these fields. The older one, used by LOOKUP and GETATTR, has
   three times and no such mask. What macOS and Windows can leave out of theirs
   is not established here.

## Decision

1. **A listing where nothing may be kept.** Where nothing may be kept between
   requests, the handle's snapshot is the directory's version and entry
   count. Each page is fetched afresh and served only while the directory
   still has that version; otherwise the listing fails with `Stale`.
   **Firm**, as an exception to C22, point 7, and to C20, point 1.
   - **When the snapshot is taken.** Opening takes none. A page asked for from
     the start (`Cookie::START`) brings one, from the fetch that serves that
     page. It takes effect, with the cookies of its page, in the step that
     claims the reply (vfs-contract.md, 5.9, point 2). A start that fails, is
     cancelled or comes too late leaves the earlier snapshot as it was.
   - **What is compared.** The version is the one in the status that came with
     the contents. The count is of every entry in the whole checked object,
     `.` and `..` included, before a page is cut from it. Each later page
     compares both before anything of it is delivered, and if either differs
     the listing fails with `Stale`. That holds when only the count differs: a
     version stands for one content, so this is not the directory that the
     listing began with. In the claiming step the handle's snapshot and mark
     must still be what they were when the page was made, for a page from the
     start too; if another start has replaced them, the page fails with `Stale`.
   - **The end.** The empty last page is fetched and compared like any other.
     The saved count alone never ends a listing.
   - **Cookies.** What the operating system gets is a number that means
     something to this handle only, and continues after the entry it came
     with. It names a mark and a position. The mark stands for one snapshot of
     one handle and is never used again while the daemon runs. The handle keeps
     its mark and the furthest position it has given out, and nothing per
     cookie, so its state does not grow however often a page is read. A number
     with another mark, or past that position, fails with `Stale`. The number
     is looked up in the handle's state, as C22, point 7, says, and so is bound
     to the context, generation, handle, directory incarnation and version.
   - **Starting over.** If the new snapshot has the same version and count, the
     mark and the furthest position stay, and earlier cookies stay good.
     Otherwise it gets a new mark, and every earlier cookie is refused from
     then on, also if the old version and count come back: none can come to
     mean another place. When no mark is left, a start fails with `Busy`.
   - **The volume's incarnation.** C13, point 1, stands. The open binds the
     handle to the location values that
     [volume-incarnation.md](../specs/volume-incarnation.md), 5.4, point 1,
     lists. Every later operation of the handle that asks a server compares its
     own with them: every page, one from the start included, and
     `get_information`. A difference fails it with `Stale` and finishes the
     handle: no start revives it, and it needs a new open. Missing evidence is
     never taken for a match. An open that lacks one of the values fails, so no
     handle is without them. A later operation that cannot get them all fails
     with the error of the location lookup and serves nothing; the handle stays,
     because nothing was seen to differ. This moves no other handle and no other
     context. What the values cannot show is under "Consequences".
   - **Rights.** Every page, the empty last one included, needs a current
     rights grant on the live directory (C22, point 6). An undecided grant may
     let the fetch go out, but not the page.
   - **What the handle keeps** is the version, the count, the location values,
     its mark and the furthest position. The first three are only compared. The
     last two refuse a cookie or find where it continues. None is served as an
     answer, shared, or taken as authority. No name, status or byte of an
     earlier page is kept.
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
| C20, point 1 (Working) | "Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse." | the same, only for what point 1 lets a directory handle keep |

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
  if nothing changes. The cost is the directory's size times the number of
  pages asked for. With pages of one size and names of like length, the number
  of pages grows with the directory too.
- **A long listing can fail.** If someone changes the directory while it is
  read page by page and the comparison shows it, the next page is answered with
  `ESTALE` on Linux. What `ls` prints for an error after a first page is not
  measured (fuse-codec.md, section 13, Q1, part 1). The listing must be started
  again, and a directory that changes all the time may never be listed whole.
- **What the comparison does not see.** Entries of two contents are mixed only
  if version, count and every compared location value agree. That can happen:
  - when a volume is restored in place under the same ids and repeats a
    version;
  - when a volume moves between two partitions of one server, or is released
    again with the same flags: the partition and the release clone id have no
    evidence in the location reply yet (vl-fs-read.md, section 13, Q8), so they
    are not compared, and neither is the backup id;
  - when the client still holds the location entry from before a change, which
    C33 allows. The comparison is then of the entry with itself;
  - when the client cannot tell which site of an entry a call went to, a switch
    between sites would be missed too; so such an operation is refused.
    volume-incarnation.md, section 13, Q11, has the same gap for kept data;
  - when someone on the path forges the values, as without authentication they
    can forge the names themselves.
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

**The same text repaired,** verified on 2026-12-26 at `b231675a` by both:

- `codex:gpt-6.2-sol` (xhigh, codex CLI, resumed): FAIL, 6 majors, 4 minors;
  security FAIL. Of its first twelve findings nine are fixed; the rest are in
  the table.
- `gemini:gemini-4-neon-high` (a new session): FAIL, 5 majors; security FAIL.

All fifteen were checked at their source, and all are answered in fix round 2.
None is refuted whole. One repair that was offered is not taken: evidence that
is missing on a later operation refuses that operation but does not finish the
handle, since nothing was seen to differ.

| Finding | Severity | From | Origin | Kind | Answer |
|---|---|---|---|---|---|
| The handle was bound to an incarnation at its first page, not at the open, and a start could take it over to another | major | both | fix round 1 | correctness | confirmed. Point 1, "The volume's incarnation": bound at the open, compared on every later operation |
| Nothing said when a new snapshot takes effect, or what a page in flight is checked against | major | codex | fix round 1 | missing mechanism | confirmed. Point 1, first two sub-points; vfs-contract.md, 5.9, point 2 |
| Some location values to be compared have no evidence in the reply, and the pages disagreed on what missing evidence means | major | both | fix round 1 | contract | confirmed. volume-incarnation.md, 5.4, point 1, lists the values and the rule; "Consequences" names what is not compared and Q11 |
| Cookies could add state without end, and the notes named only values to compare | major | both | fix round 1 | correctness | confirmed. Point 1, "Cookies" and "Starting over"; the notes at C20 and in callbacks.md, 5.1.1 |
| A test case still let a listing through undecided | major | both | pre-existing; the sweep missed it | consistency between parts | confirmed. vl-fs-read.md, 10.5, G6 |
| STATX's reply was told what to hold in a time it leaves out, which no source supports, and a header's comment was quoted that the register does not admit | major | both | fix round 1 | contract | confirmed. Rule and quote are gone, with the citation of that comment in 5.4, point 10, which is older. The question is open (fuse-codec.md, section 13, Q1). Row E74 admits the names and numbers of the mask's bits |
| The STATX mask was still given without its condition | major | gemini | pre-existing; fix round 1 missed it | consistency between parts | confirmed. fuse-codec.md, 5.5, point 8 |
| C20, point 1, stood without its exception in more places, and volume-incarnation.md did not cite this ADR | major, minor | both | pre-existing; the sweep missed them | consistency between parts | confirmed. callbacks.md, 5.6, point 3; volume-incarnation.md, sections 1, 9 and 12 |
| The term "holder" and case AC15 still covered the uncached handle | minor | codex | fix round 1 | consistency between parts | confirmed. volume-incarnation.md, section 4 and 10.5 |
| wire-time.md opened as if the code did this already | minor | codex | fix round 1 | consistency between parts | confirmed |
| The cost and the certainty of `ESTALE` were stated without their conditions | minor | codex | fix round 1 | other | confirmed. "Consequences" |

**Convergence.** `codex:gpt-6.2-sol`: 10 majors and 2 minors; then 6 majors and
4 minors. `gemini:gemini-4-neon-high`: 2 blockers and 6 majors; then 5 majors.
Of the eleven rows above, eight come from the first repair, most of them from
the mechanism it added for cookies and incarnation, and three are older text
that the sweep had missed. The kind has moved from what the rules leave out to
how the added parts fit the specifications. Two fix rounds are complete.

**The supersession sweep** (2026-12-26), over the whole repository but for the
review records and research notes. Searched: "C22" with points 6 and 7, "C20",
"C46" with point 4, "L1, point 2", "made-up attribute", "snapshot", "cookie",
"enumeration", "access time", "change time", "atime", "ctime", "Q5", and "ADR
0016". Then the sections of each file below that state a changed rule were read
whole.

| File | What was done |
|---|---|
| ADR 0004 and its parts 1 and 2; the index | status lines; notes at C20, C22, C46 and L1 |
| callbacks.md | 5.1.1, "What a fresh read means"; 5.6, point 3 |
| vfs-contract.md | section 1's table and quotes; 5.5, point 3; 5.6, point 7; 5.7, point 1; 5.9, point 2; section 9 |
| volume-incarnation.md | section 1; section 4, "Holder"; 5.2, point 5; 5.4, point 1; 5.6, point 1; section 9; 10.5, AC13 and AC15; section 12 |
| vl-fs-read.md | section 1; 5.7, points 4 and 7; section 9; 10.5, G6; Q1, row 8 |
| directory-format.md | section 2; 5.6, point 2 |
| fuse-codec.md | section 1; 5.1, point 5; 5.4, point 10; 5.5, point 8; section 9; Q1 |
| wire-time.md | the opening; section 1; 5.5; sections 8 and 9; 10.5, T6; Q5 |
| section 12 of the seven specifications above | this ADR as a source |
| the specifications' index | the "Implements" column of these seven; row E74 |
| Quotes of L1, point 2, in directory-format.md, and of C46, point 4, in seams-and-scheduling.md | read; left as they are, since neither page carries file times |
| `ironafs-vfs` (`attributes.rs`), `ironafs-fuse` (`reply.rs`, `driver/convert.rs`) and their tests | state the old rule for the two times, as the code still does. They change with it ("Consequences") |
| `ironafs-vfs` (`listing.rs`), `ironafs-test-support` (the scripted core and the contract tests) | cookies are looked up and refused as point 1 says. The scripted core keeps a record for every cookie, which is a test's convenience and no model for a mount; no change |

**For each actor:** both rules bind the client's code and its specifications.
They ask nothing of the maintainer's session, of contributors and their agents,
or of bots, so no instruction to any of them changes.
