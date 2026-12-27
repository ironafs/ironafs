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
   - **Every page,** the empty last one included, is fetched afresh. Its
     version and its count of entries are both compared with the snapshot, and
     a difference in either is `Stale`. A page from the start is not compared
     with an earlier snapshot: it begins a new one.
   - **Cookies.** The last sentence of C22, point 7, stands. A cookie is bound
     to its context, generation, handle, directory incarnation and version, and
     one that is not good there is refused. The state kept for cookies is
     bounded.
   - **The volume's incarnation.** C13, point 1, stands: the open binds the
     handle to it, or fails. A known difference ends the handle, also when
     other evidence is missing. Missing evidence is never taken for a match;
     alone, it refuses the operation and leaves the handle.
   - **Rights.** Every page needs a current rights grant on the live directory
     (C22, point 6).
   - **Left to the specification of each such mount:** how cookies are told
     apart, when a handle's state changes, and which location values are
     compared and where they may come from (C24, points 3 and 4, bind here
     too). No mount of this kind is built until its specification says all of
     it.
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
3. **What a node or an open handle may keep.** **Working,** as an exception to
   C20, point 1. Revisit if: the specification of such a mount shows that it
   needs something else, or can do with less. While it lives, a node or an open
   handle, of a file or a directory, may keep:
   - the identity of its object;
   - the location evidence that binds it (C13, point 1);
   - for a directory handle, also the snapshot and the state of its cookies.

   This serves to name the object in a new call, to compare, and to refuse. It
   is never served as an answer, never shared and never authority. No request
   made under a credential uses it (C19, point 1), and kept location evidence
   chooses no server: that stays with C33, point 7.

   Why: without it there can be no such mount. The operating system comes back
   with a node or a handle and no name, so the client has to know which object
   that stands for.

### What it supersedes

| Line | Its words | Now |
|---|---|---|
| C22, point 7 (Firm) | "the cookie is checked against the handle's own snapshot, not against the directory's live version." | point 1, only where nothing may be kept between requests |
| C20, point 1 (Working) | "Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse." | the same, but for what points 1 and 3 let a node or an open handle keep |

Read, not superseded:

| Line | Its words | How it reads |
|---|---|---|
| L1, point 2 (Firm) | "a made-up attribute" | point 2 says what is none |
| C46, point 4 (Working) | "a made-up attribute" | the same |

No other firm line changes. C13, point 1, C19, C22, point 6, and the last
sentence of C22, point 7, are applied.

## Consequences

- **Every page costs the whole directory.** The first read path fetches a
  directory in one piece, so a long listing fetches all of it for each page,
  and once more for the empty page that ends it.
- **A long listing can fail.** If the directory is seen to have changed, the
  next page is answered with `ESTALE` on Linux. What `ls` then prints is not
  measured (fuse-codec.md, section 13, Q1, part 1). A directory that changes
  all the time may never be listed whole.
- **Not every change is seen.** Two contents can be mixed if version, count and
  the compared location values all agree: after a restore in place that repeats
  a version, after a change that shows only in values with no evidence yet
  (vl-fs-read.md, section 13, Q8; volume-incarnation.md, section 13, Q11), while
  an old location entry is still held (C33), or when someone on the path forges
  the replies.
- **`ls -lu` and `ls -lc` can show the modification time.** A program that looks
  for a new change time, such as a backup, misses a change of mode or owner.
  STATX's reply says that the two times are missing, LOOKUP's and GETATTR's
  cannot, so two programs on one machine can be told different things. Linux
  sends STATX only from protocol 7.39, and which reply answers a given program
  is not measured. The user documentation will say all this.
- **macOS and Windows.** The rules hold there too. Each layer's specification
  establishes whether its replies can leave a time out; if not, the
  modification time is shown.
- **The code does not do this yet.** `Attributes` in `ironafs-vfs` requires
  both times, and `ironafs-fuse` sets every basic bit of the mask. Both change
  with the first code that serves attributes from a server. No core serves such
  a listing yet.
- **Nothing here opens a gate.** ADR 0015, "Prerequisites", stays as it is.

## Alternatives considered

- **Keep the directory's contents in the handle until it is closed.** One
  unauthenticated reply would then serve several requests, which C20, point 1,
  excludes.
- **Serve later pages whatever the version.** Names could be missing or appear
  twice, with no sign of it.
- **Decide the mechanism here as well.** Tried and taken out; see "Review".
- **Show 1 January 1970 for a missing time.** It looks like a date somebody
  set.
- **Refuse attributes without all three times.** Then no file can be looked up
  on any server that we have evidence for.

## Review

**Who decides.** The owner decided the first paragraphs of points 1 and 2 on
2026-12-26, but for the words after "Firm". Point 3 is the maintainer's
controller session's proposal, and the owner's to approve with the merge. The
rest was written by `claude-code:claude-opus-5-6`.

**Three texts were read** on 2026-12-26 by two families, `codex:gpt-6.2-sol`
(xhigh, codex CLI) and `gemini:gemini-4-neon-high`. Neither disputes the
owner's two rules. Counts are blockers/majors/minors; every verdict is FAIL.

| Text | codex | gemini | Mostly about |
|---|---|---|---|
| `67af3213` | 0/10/2 | 2/6/0 | what the rules left out: cookies, incarnation, count, rights; other pages that still said the old thing |
| `b231675a` | 0/6/4 | 0/5/0 | the mechanism added for cookies and incarnation; places the sweep had missed |
| `26a773de` | 0/6/0 | 0/3/0 | that mechanism only |

**Why the mechanism left.** Each repair added rules on how cookies are marked,
when a handle's state changes and which location values count, and each next
reading found faults in those rules and none in the decisions. They depend on
the submission fence, the order of entries and the source of the location
entry, which a decision record does not specify. So this record now says what
must hold, and the specification of each such mount says how. What the first
two readings found in the rest (the times, the grant for every page, C20 and
C46, STATX's mask, the citations) stays repaired; the third found no fault in
it.

**The nine last findings:**

| Finding | From | Disposition |
|---|---|---|
| A page from the start was compared with the old snapshot | codex | confirmed; fixed in point 1, vfs-contract.md, 5.5, and callbacks.md, 5.1.1 |
| Evidence can be missing and show a difference at once | codex | confirmed; fixed in point 1: the known difference ends the handle |
| volume-incarnation.md, Q11, said that it blocks nothing yet | gemini | confirmed; fixed there. The choice of error goes to the mount's specification |
| A start displaced by another is retried instead of refused (two findings) | both | confirmed; rule removed, for the mount's specification |
| The furthest position can fall, or stay behind (two findings) | both | confirmed; rule removed, for the mount's specification |
| A furthest position does not prove that a cookie was issued | codex | confirmed; rule removed, for the mount's specification |
| A location entry from another context could end a handle | codex | confirmed; list of values removed. Point 1 names C24 and leaves the source to the mount's specification |

This text has not been read by a reviewer yet.

**The supersession sweep** (2026-12-26) covered the whole repository but for the
review records and research notes. Searched: "C22" with points 6 and 7, "C20",
"C46" with point 4, "L1, point 2", "made-up attribute", "snapshot", "cookie",
"enumeration", "access time", "change time", "atime", "ctime", "Q5" and "ADR
0016".

| File | What was done |
|---|---|
| ADR 0004 and its parts 1 and 2; the index | status lines; notes at C20, C22, C46 and L1 |
| callbacks.md | 5.1.1, "What a fresh read means"; 5.6, point 3 |
| vfs-contract.md | section 1; 5.5, point 3; 5.6, point 7; 5.7, point 1; section 9 |
| volume-incarnation.md | section 1; section 4, "Holder"; 5.2, point 5; 5.4, point 1; section 9; 10.5, AC15; Q11 |
| vl-fs-read.md | section 1; 5.7, points 4 and 7; section 9; 10.5, G6; Q1, row 8 |
| directory-format.md | section 2; 5.6, point 2 |
| fuse-codec.md | section 1; 5.1, point 5; 5.4, point 10; 5.5, point 8; section 9; Q1 |
| wire-time.md | the opening; section 1; 5.5; sections 8 and 9; 10.5, T6; Q5 |
| section 12 of these seven; the specifications' index | this ADR as a source; row E74 |
| `ironafs-vfs`, `ironafs-fuse` and their tests | state the old rule for the two times, as the code still does ("Consequences") |
| `ironafs-test-support` (the scripted core) | already ends a cookie when the directory changes; no change |

**For each actor:** the rules bind the client's code and its specifications.
They ask nothing of the maintainer's session, of contributors and their agents,
or of bots, so no instruction to any of them changes.
