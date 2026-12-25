<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The read path's layouts, from the stock client's recordings (#65, #56)

Draft record. Class S. Part of
[#65](https://github.com/ironafs/ironafs/issues/65) and
[#56](https://github.com/ironafs/ironafs/issues/56). It uses the evidence of
[#51](https://github.com/ironafs/ironafs/issues/51) and follows the
[gate by claim](2026-12-24-55-gates-by-claim.md), whose row 6 of
`vl-fs-read.md` Q1 named this as its first step, without a new lab run.

The observation lab recorded the stock client against released servers
twice: the stage A campaign of 2026-12-08, already in `rx.md` 12.1 for its
packets, and a second campaign on 2026-12-12 that nobody had analysed. This
change reads the procedure bodies and the directory pages out of both and
writes what they show into `vl-fs-read.md` (5.1, 12.1, 12.2 and the rows of
Q1 that change) and `directory-format.md` (5.1, 12.1 and Q1). Only
specification text changes. No code and no fixture is added.

**Nothing here is reviewed.** Seats, findings, fix rounds, the security
seat and the whole-change read are all open. The author is
`claude-code:claude-mythos-5-2`, so every seat must come from another
family. This change sits on the gate-by-claim change, which is itself
unreviewed; if that change's rows move, these must be read again.

## How the recordings were read

- A program read the raw recordings: Python's standard library, no
  protocol analyser. It joined each call's request and reply from the DATA
  packets under `rx.md` 5.1's header and printed reduced tables: call
  lengths, the words under study with their offsets, a table of each
  directory page's header fields, chains and entries, and the SHA-256 of
  the counted octets of each fetched file.
- The model that wrote the program read those tables and the lab's own
  logs of what it did. No model read a recording. File contents were
  compared by digest only. The contents of five mount objects, of 10 to
  20 octets, and the names in seven directory pages were printed, as
  fields under study; all are the lab's synthetic names.
- Each layout was derived from the tables against the lab's known
  values before the two earlier readings of the first campaign were
  opened. The comparison followed: they agree with this reading at every
  position they cover. The second campaign had no earlier reading.
- Both capture sides gave the same bytes for every call in all nine
  windows. All 292 calls were complete, and no abort was recorded.
- The maintainer allowed models to read this lab's recordings on
  2026-12-08, and repeated it for this work on 2026-12-24. ADR 0001 and
  the specifications' README, rule 4, still state the stricter rule.
  The route used here keeps raw captures out of every model prompt, as
  rule 4 says; the reduced tables are kept privately, outside the
  repository.
- No source, header, file name or identifier of another AFS or Rx
  implementation was used, and no web source. Where a word's likely role
  could only be guessed, the specification names it by position and
  labels its role MISSING.

## What the recordings contradict

| Specification | Text | Recorded |
|---|---|---|
| `vl-fs-read.md` 5.1.3, point 5; 5.4, point 11 | a volume id of 0 means the version does not exist (a lead) | An entry carried nonzero second and third ids for versions that did not exist. A flag word differed between the volume with a read-only version and the one without (L3) |
| `vl-fs-read.md` 5.4; Q1, row 5 | every reply follows XDR's strict rules; a count that is not a multiple of four is refused | The counted octets of a data reply have no fill: counts of 10 and 11 (L10) |
| `vl-fs-read.md` 5.4, point 11 | a site with an unnamed flag bit is unusable | One bit is set on every recorded site, eight sites, and tracks nothing the lab varied (L3). Known before for seven |
| `vl-fs-read.md` 5.1.3, point 5 | a site names its server by address or by identity | Every recorded site row held an identity; the address form was not seen (L3) |
| `directory-format.md` 5.4, point 13 | a `..` that names the directory itself is `SelfEntry` unless the caller knows it is a root | `.` and `..` both name the directory itself in all seven pages, four roots (P6). Known before for three |
| `directory-format.md` 5.1, point 14 | the leads disagree on how many records a name of 16 to 19 octets takes | One 17-octet name ended in its first record and had two slots marked: the reference page's count, not the draft's field layout (P7) |

None of these loosens a rule. The first adds a sentence to 5.4, point 11:
a nonzero id is never taken as evidence that a version exists. The second
narrows row 5's refusal to the one case still unseen. The others are
recorded where they bear, and their refusals stand.

## What changed

**`vl-fs-read.md`.**

- 12.1 gains B4 and B5, the two campaigns, with their windows, known
  values, how they were read, and eleven numbered observations L1 to L11
  with window and record locators.
- 5.1.1: the data reply is a zero word, a count, the counted octets with no
  fill, and 120 octets.
- 5.1.2: 65536 is OBSERVED beside the four numbers already shown.
- 5.1.3: the status record is 21 words, with the kind, the length and the
  mode tied to words, and every other word named by position; the callback
  promise is 3 words and the volume sync record 6; the VL entry is 262
  words, with a layout table; the stock client's identity form in
  `vl.get_addrs` is recorded, with octets of 128 and more.
- 5.1.4: the request and reply of each of the five recorded procedures.
- 5.4: the counted octets are not an XDR opaque; a nonzero id is no
  evidence of a version; the eighth site.
- 12.2: eleven rows relabelled, and one added for 65536.
- Q1: row 3 gains 65536, and row 4 loses it. Row 5 stays narrowed with
  smaller refusals. Row 6 moves from waits to narrowed. Rows 7 and 8 gain
  evidence and keep their states. Section 7 widens the "When" of
  `RangeNotSupported` for row 6's refusal; no error kind is added.

**`directory-format.md`.**

- 12.1 gains B3, the seven pages, with observations P1 to P7.
- 5.1, point 15 gains a second part, what the seven pages bear out, and a sentence in
  point 14.
- 5.4, point 13 counts four roots.
- Q1: rows 1, 3, 4 and 6 gain evidence. Row 5, the bucket rule, moves from
  waits to narrowed: both branches are shown for 30 names, and a name with
  an octet of 128 or more is refused as `WrongBucket`. Q5, Q6 and Q7 say
  what is now seen.

## Each position, and how many cases bear it

"Cases" are calls unless said otherwise. One lab, one server release, the
null class, an anonymous caller, IPv4.

| Position | Cases | Varied against a known value | Would settle the rest |
|---|---|---|---|
| Lookup request: number, length, name, zero fill | 17 calls, 5 names | lengths 8 and 9 | names of 10 and 11 octets |
| VL entry: name words, site count, identity rows, ids | 17 replies, 4 volumes | names; 1, 2 and 3 sites; two servers; four pairs of ids | a name with a high octet |
| VL entry: the flag word's two values for the read/write and a read-only site; the entry flag word's two values | 15 site rows; 1 volume without a read-only version against 3 with | the site's kind in the lab's listing; that volume also had one site and was never released | one volume before a read-only site is added, after, and after release; a backup version |
| VL entry: the words w209 to w234, the 0x10 in every flag word, w9 to w64, w251 | 17 replies | nothing | the same, and a site on a second partition |
| `vl.get_addrs` request and reply | 8 calls, 4 identities | the identity; two servers' addresses | a server with two addresses; a sign-extended request |
| File id as three words | 229 single requests, 23 bulk items | 4 volumes, 39 objects | values of 2³¹ and above (Q6) |
| Records of 21, 3 and 6 words | 252 copies | bulk calls of 3 and of 20 | — |
| Status w1 (kind) | 39 objects | 27 files, 7 directories, 5 mount objects | one ordinary symbolic link |
| Status w3 (length) | 39 objects | 12 lengths | an object past 2³² octets |
| Status w9 (mode) | 39 objects | 0o600 on 27 files, by the client's listing; one value for each kind | each mode bit set in turn (Q7) |
| Status w4 | 39 objects | 5 values over 7 directories | one file rewritten once |
| Status w0, w2, w5 to w8, w10 to w20 | 252 copies | nothing separates them | a second link, another owner and group, set times, a directory below a root; one ACL right at a time; another caller |
| Promise and volume record words | 252 copies | read-only against read/write volume; seconds elapsed | #66's and #78's own experiments |
| Fetch request: offset and length words | 191 calls | 16 offsets; 2 lengths | an offset past 2³² |
| Fetch reply: zero word, count, octets, 120 octets | 191 calls | 11 counts; digests of 25 files | a count of 4*k* + 1; an object past 2³² |
| Inline bulk request and reply (stated; not sent after fix round 1) | 2 calls, 23 items | 3 and 20 items | an item that fails; a list over two volumes; the server's limit (Q5) |
| Directory page: sizes, count, tag, heads, `next`, two words, name | 7 pages, 48 entries | 30 names; 3 chains of two | several pages; values of 256 and more |
| Bucket rule | 30 names | both branches | high octets; a result of 128 |
| `.` and `..` | 7 pages, 4 roots | nothing below a root | a directory below a root |
| Records per name | 1 name of 17 octets, 5 of 15 | — | names of 16, 19, 20, 21 and 40 octets |

## What still needs a lab run

1. One campaign of small changes to one file and one volume: a rewrite, a
   second link, a new owner, group and mode, set times, a file in a
   directory below a root, an ordinary symbolic link, a file of 41 octets,
   volumes named with 10 and 11 octets. It ties the remaining status words
   to roles and closes row 5.
2. Site and release states: one volume before a read-only site is added,
   after, after release, with a backup version, on a second partition; a
   server with two addresses (Q8). Until then no site qualifies and a
   lookup that reaches site selection fails with `offline`.
3. Access: one ACL right at a time, each mode bit, a second caller (Q7).
4. Refused calls, for the abort codes (Q10).
5. Crafted directories: several pages, long names, high octets, the name
   whose rule result is 128, an empty directory, a directory below a root.
6. Past 2³²: one sparse file, one read (Q3).
7. The numbers 526, 155, 130 and 149, if a stock client still sends them.

Without a run: the version line of the servers, read from a session's own
log, which every fixture's provenance still lacks.

## Limits

- The release is the lab's build record's and the two signed records':
  Debian's OpenAFS 1.8.16.1-1 packages. Neither run's logs print a version
  line. Q1's condition 3 keeps that a merge condition.
- The capture tool's version was not re-read for the second campaign.
- No reduced fixture is in the repository. A set is proposed privately,
  with synthetic names, identities, addresses, times and contents put into
  recorded bodies, and two directory pages as recorded; a person inspects
  each before it is added. Until then Q1's condition 2 lets nothing merge.
- The calls a file service makes to the client (65538, 213, 214) and the
  client's 65540 were recorded and counted (L1). `callbacks.md` owns them
  and is not changed here.
- Mount objects (L11) are recorded for the namespace specification (#80).
  This change gives them no rule, and row 6 refuses kind 3.
- `rx.md` is not touched. The second campaign's packets are another
  reading's work.

## What the author is least sure of

1. **Row 6's refusal of status words 15 to 20.** It keeps a decoder
   inside the recorded cases, where those six words were zero, because an
   upper half of the length may lie there. It also refuses any object with
   a nonzero word there for another reason, a group id perhaps. A reviewer
   may prefer no merge of the status decoder until the words have roles.
2. **Refusing kind 3.** It is all the recordings support, and it means no
   mount object can be read, so no path crosses a volume. The other
   reading takes 3 as the symbolic-link kind on five mount objects.
3. **Reading the bucket rule as OBSERVED for octets below 128.** Thirty
   names is a small sample of a 32-bit rule. The check that rests on it
   fails closed, and a wrong rule would refuse real directories, not
   accept false ones.
4. **Narrowing row 5 from the absence of fill at counts of 10 and 11.**
   Three replies. The case 4*k* + 1 stays refused.
5. **Whether the first campaign's facts needed a third reading.** They did
   not change. The second campaign's are read once, by one program and one
   model family.
6. **Row 6's consequence for the data version.** With no word tied to
   it for a file, 5.4, point 9 lets nothing be cached and no object be
   read in more than one fetch. That is a statement of what the existing
   rule implies, and a reviewer should check it is not a new one.
7. **Sentences that mix labels.** Several points now hold an OBSERVED
   sentence beside an UNVERIFIED one. Row citations are by point, so a
   point may be cited too widely.

## Checks

`reuse lint` and the text checks that need no build were run by the author;
their results are in the pull request. The full local check is the
controller's.

## Seats

| Seat | Agent, served model | Read | Verdict |
|---|---|---|---|
| Design, first read | `agy`:`gemini-4-neon-high` | 2cbde2da, with the reduced tables | FAIL: 2 blockers, 7 majors, 3 minors |

The second design seat, the security seat and the verification of fix
round 1 are open.

## Fix round 1

Each finding was checked at the specification's text and against the
reduced tables. All twelve hold. Origin: all introduced by this change.

| # | Severity, kind | Finding | Disposition |
|---|---|---|---|
| 1 | blocker, missing mechanism | The count of site rows in a VL entry had no bound, so a hostile count could index past the tables | Fixed. 5.4, point 11 bounds the count at 13, the rows the recorded entry has room for, before any row is read; Q1, row 6 refuses a nonzero word in a row at or past the count; 5.2's sites row is the fixed table. Recorded counts: 1, 2 and 3 in 17 replies |
| 2 | blocker, contract | The inline bulk call was opened although how an item reports a failure is MISSING, so a reply hiding one would pass 5.4, point 10 | Fixed. Q1, row 6 keeps `fs.inline_bulk_status` unsent; the number stays in row 3 and the recorded layout stays stated. 23 items recorded, none failing |
| 3 | major, missing mechanism | Taking the counted octets out of the XDR opaque dropped its length checks | Fixed. 5.4's first paragraph and section 6, A12: the count is at most the length asked (the existing rule of 5.4, point 9, cited) and the reply is exactly 8 + *n* + 120 bytes, by checked arithmetic, before anything is sliced or sized. 5.2 no longer speaks of padding. 191 of 191 recorded replies had that length |
| 4 | major, missing mechanism | The UUID in a `vl.get_addrs` reply was not compared with the one asked for | Fixed. 5.4, point 13, by 5.1.3, point 6's comparison. 11 of 11 recorded replies carried the UUID asked for |
| 5 | major, correctness | "64 or 65 name words" excluded shorter readings; name words were not bounded | Fixed. 5.1.3, point 5 says at most 65 words (w9 to w64 were zero); Q1, row 6 refuses a name word above 127 and a nonzero word after a zero one; 5.2's name row gives 64 bytes in 260 on the wire. The no-NUL and cap rule is 5.4, point 11's own and is not restated |
| 6 | major, correctness | Thirteen rows, and a table at w222, were stated as layout | Fixed. "Room for at most 13 rows", capacity UNVERIFIED; w209 to w211 and w212 to w234 are listed as seen, with no boundary claimed; `site.partition` fits either |
| 7 | major, contract | A fetch up to 2³² was allowed while the offset's signedness is MISSING | Fixed, more narrowly than asked: Q1, row 6 sends a fetch only at offset 0 for at most `fs.fetch.chunk_max` bytes (see 8), so the offset word is zero and the length word below 2³¹. Section 7 and 5.5, point 2 follow. A4 is the 32-bit fetch's and is unchanged |
| 8 | major, missing mechanism | No error named for a refused multi-fetch read; the summary promised objects below 2³²; reads at two offsets could mix versions | Fixed. With no word for a file's data version, row 6 refuses every fetch but one at offset 0, with `RangeNotSupported`; the summary says one fetch of at most `fs.fetch.chunk_max` |
| 9 | major, correctness | The promise's second word was said to fall within a client's lifetime; the tables show it standing higher again after longer gaps | Fixed in 5.1.3, point 3 and 12.1, L8, with the three pairs of values the finding names, checked in the tables |
| 10 | minor, correctness | The mode word was tied to w9 without saying that only one value for each kind was seen | Fixed in 5.1.3, point 2 and 12.2 |
| 11 | minor, correctness | Flag words were split into single bits | Fixed. 5.1.3, point 5, 12.2 and Q1, row 7 give the whole values 0x14, 0x12, 0x3000 and 0x1000; single bits are UNVERIFIED, and the one volume without a read-only version also had one site and no release |
| 12 | minor, consistency | Five slips: a count in this record, missing locators in L2, a stale sentence in `directory-format.md` 5.4, point 11, "six numbers" against "five procedures", and section 7's `ReplyInvalid` row | Fixed, each where named |

The reviewer's own limits stand: the lab's logs were not among the
tables it read, so the claims that compare with them were checked for
consistency on the wire only; the second campaign has one reading; the
three counts that are not a multiple of four were all mount objects.

After this round the open code of `vl-fs-read.md` is smaller than this
record's first version said: four procedures, not five, and one fetch at
offset 0 for an object of at most `fs.fetch.chunk_max` bytes.

## Join with the gate change's fix rounds

The gate-by-claim change answered two review rounds while this one was
written (its head 4d6b3022). It was merged in, as a merge commit, after
fix round 1, and the rows both changes touch were settled once. Its
conditions and its citations of points by row are kept as it wrote them.

**`vl-fs-read.md`.**

| Row | The gate change's state | After the join | What decides it |
|---|---|---|---|
| 2 | open, for a request's framing only | open; B4 and B5 added | The framing of a reply is row 6's |
| 3 | open, four numbers | open, with 65536 | L1, L9 |
| 4 | waits, five procedures | waits, four | 65536 is observed; its call stays unsent by row 6 |
| 5 | narrowed; no file id encoded or sent | narrowed; a file id is sent only as a directory entry's two words in the entry's order, and no code depends on which is the vnode | L5: that order was served for 24 files and one mount object whose two words differ. Its "settled by" asked for a vnode and uniquifier that are known: they are known from the directory page alone, so the naming stays a lead |
| 6 | waits | narrowed, with refusals (a) to (h) of fix round 1 | L3, L4, L6, L7, L10 |
| 7 | waits | waits; evidence added | No release state varied |
| 8 | waits; no UUID encoded, `vl.get_addrs` not sent | narrowed: zero-extended in a request, sign-extended only in a reply | Its "settled by" asked for a request and reply with octets of 128 and more: L4 has eight, and three more from the prototype. Its reduced fixture is approved and not yet in the repository (below) |
| Condition 3 | B1 to B3 | names what B4 and B5 lack: the release's and the capture tool's version lines from the runs themselves, and the owner's resolution of the rule on raw captures | — |

Read for condition 3 on 2026-12-24: the logs of all five prototype
sessions print the package line of each file server read from,
`openafs-fileserver 1.8.16.1-1`, and open with the kernel string. 12.1
records it. The capture tool's version line is in no log.

**`directory-format.md`.**

| Row | The gate change's state | After the join | What decides it |
|---|---|---|---|
| 1 | narrowed: 5.1, point 5 not shown | narrowed; evidence added | Seven pages show the first entry in slot 13 and slots 0 to 12 marked; none was full, which is what the row asks for |
| 2 | waits | waits | No object of two pages |
| 3 | narrowed: no `next` other than 0; no naming of the two words | narrowed: the `next` refusal is lifted; no code names either word | Three chains of two entries (P2). The naming rests on a lead, as in row 5 of `vl-fs-read.md` |
| 4 | waits: a name is searched for 16 octets | waits; evidence added | One name of 17 octets is not enough to move the bound |
| 5 | waits | narrowed: a name with an octet of 128 or more, or a rule result of 128, is `WrongBucket` | 30 names, both branches (P5) |
| 6 | narrowed | narrowed; evidence added | Four roots, nothing below one |
| Condition 3 | B1, B2 | adds B3, as above | — |

5.2, point 5 loses its clause on `next`. The observations of the seven
pages now stand as the second part of 5.1, point 15, not as a point of
their own, so the numbering of 5.1 is unchanged.

**Completeness pass.** The gate change's own script was copied
unchanged and run on the joined specifications. It checks that every
numbered point of the sections each Q1 covers is in exactly one row, or
is split into named clauses each in one row, and that the row cites the
section. Result at the join: exit 0.

| Specification | Units | Whole | Split | Clauses | Rows | Missing | Extra | Bad | Rows citing nothing |
|---|---|---|---|---|---|---|---|---|---|
| `rx.md` | 102 | 87 | 15 | 33 | 17 | 0 | 0 | 0 | 0 |
| `vl-fs-read.md` | 71 | 63 | 8 | 16 | 10 | 0 | 0 | 0 | 0 |
| `directory-format.md` | 54 | 52 | 2 | 4 | 8 | 0 | 0 | 0 | 0 |

The script's map is the gate change's and was not edited, so it does not
know section 6's new row A12; row 6 of `vl-fs-read.md` cites it by hand.
Its map still files 5.1.4, point 5 and 5.4, point 10 under row 4; row 6
now names both as stated and closed, and row 4 keeps the plain bulk
call.

**The reduced fixtures are not added.** The owner approved the 18
proposed samples on 2026-12-24, and the controller compared each with
the recordings. Their place is `crates/ironafs-proto/tests/fixtures/`,
and that crate does not exist. The workspace takes every directory
under `crates/` as a member, so a directory there without a manifest
makes cargo refuse the whole workspace (EXECUTED: `cargo metadata` with
a probe directory, removed again). They go in with the change that
creates the crate. Until then condition 2 of both Q1s lets nothing
merge from these rows.

## Fix round 2

The joined branch (257efbd2) was read by `agy`:`gemini-4-neon-high`:
FAIL, 0 blockers, 4 majors, 3 minors. It also found the twelve findings
of round 1 fixed but for part of the fifth, which is its finding 1. Each
finding was checked at the text and against the reduced tables. All
seven hold; none is refuted. The owner's permission for fix rounds of
wording and small changes, 2026-12-24: "And I believe I said that if
it's wording and other stuff like that, you have my permission to do it?
and smaller ones..."

| # | Severity, kind, origin | Finding | Disposition |
|---|---|---|---|
| 1 | major, consistency between parts; introduced by the join | Rows 6 and 8 of `vl-fs-read.md` Q1 opened decoders whose guards sat in 5.4, point 11, held whole by waiting row 7; row 6(e) did not require a zero word in the name | Fixed. 5.4, point 11 is split in Q1: its first three items (the name, the count of site rows, a volume id of 0) are row 6's; its item on a site's address is row 8's, which point 13 applies; the rest stays in row 7. Row 6(e) now requires a zero word among w0 to w64. The check of every open and narrowed row follows below |
| 2 | major, contract; pre-existing in part | No refusal for an id of 2³¹ or more while signedness is UNVERIFIED; `directory-format.md` row 3 misstated Q2 | Fixed. Row 5 does not send a file id with a word of 2³¹ or more (`RangeNotSupported`, whose "When" is widened); row 6(e) refuses such a volume id in an entry. In `directory-format.md` the two identifier words are carried as four octets each and compared for equality only; nothing orders or prints them (5.4, point 13 compares; section 7 bars values from errors), so values above 255 are not refused. Row 3's reference to Q2 is corrected |
| 3 | major, consistency; introduced by fix round 1's row 5 | Golden vector G6 held a high-octet name that narrowed row 5 refuses | Fixed. G6's high-octet name waits on Q5 and is a reject case meanwhile; its other names stand |
| 4 | major, consistency; introduced by the join | 5.1.1, point 2 kept its UNVERIFIED label while row 6 and 12.2 treated reply framing as observed | Fixed. 5.1.1, point 2 states what the five recorded replies showed, with the exception of point 4 |
| 5 | minor, correctness; introduced by this change | "27 files whose two words differ" | Fixed. Counted from the tables by a script, `wordcount.py`, kept with the private tables: 34 entries besides `.` and `..`; 32 answered by the file service (27 files, 5 mount objects); 25 of the 32 have words that differ (24 files, one mount object); the two not asked for are one name in each campaign. The three places are corrected |
| 6 | minor, consistency; introduced by the join | The prototype sessions' provenance differed between the two specifications; B3's limits contradicted L3 and L4; the reading of the sessions' recordings was not disclosed | Fixed. `directory-format.md` 12.1 and condition 3 take the same log reading, and say that every role's log, the client machine's among them, opens with the kernel string. `vl-fs-read.md` 12.1 says that the same program read the sessions' recordings under the same permission, and condition 3 names it |
| 7 | minor, consistency | Four slips: Q8's last sentence, row 4's citation of 5.4, point 10, 12.2's Services row, "no padding" said of the 32-bit fetch | Fixed, each where named |

Two of the reader's notes were taken as well: row 6(b) now says that
5.5, point 2's own refusals stand beside it. Its note on the mode word
is fix round 1's finding 10, already qualified.

**No approved sample is touched.** The samples' ids are below 2³¹, their
names are of octets below 128 with zero words after them, their site
counts are 1 to 3, and no directory page among them holds a high octet,
so every new refusal accepts them. None of the 18 files was changed.

**Every open or narrowed row, checked by hand** for a rule it needs
that sits in a waiting row. The completeness script only checks that
each point is in a row; "rests on" is not a few lines of script, so
this was read.

| Specification, row | Needs | Where that sits | Result |
|---|---|---|---|
| vl, 1 | 5.4, point 9: the length and the data version; point 12: the entry's name | row 6, narrowed: the length open; the data version without a word, under refusal (b); the name open | holds, by a stated refusal |
| vl, 2 and 3 | nothing of a peer but the number and the framing | themselves | holds |
| vl, 5 | the two identifier words; a volume id for the call | `directory-format.md` row 3, narrowed; the VL entry (row 6) through site selection, row 7, which waits | the codec holds. No call can be composed from a lookup while row 7 waits: stated in row 8 and in the summary |
| vl, 6 | the entry's structure rules; the fetch checks; who calls `vl.get_addrs`; how a failure arrives | now row 6 itself; row 1; 5.4, point 11's fan-out, row 7, waits; row 10, waits | holds after the split. `vl.get_addrs` is called by nothing but tests while row 7 waits; a refused call ends as `Timeout` while row 10 waits, as row 10 says |
| vl, 8 | the address rule for the reply | now row 8 itself | holds after the split |
| dr, 1 | 5.4, point 6 | row 8, open | holds |
| dr, 3 | the range of an index; `dir.pages_max` | row 8; row 2's refusal, through 5.2, point 5 | holds, by a stated refusal |
| dr, 5 | where a name ends | row 4, waits: 16 octets, through 5.2, point 5 | holds, by a stated refusal |
| dr, 6 | whether the directory is a root | the namespace specification, MISSING | holds, by the row's own refusal |
| dr, 8 | page 0's header | row 1, narrowed | holds |

The completeness pass after the round: the same counts as at the join,
exit 0.

## Fix round 3

`agy`:`gemini-4-neon-high` verified fix round 2 at f93fa718: FAIL, 0
blockers, 2 majors, 3 minors. It found findings 1, 3, 4 and 5 of round 2
fixed and 2, 6 and 7 partly fixed; what was left is below. All five
hold; none is refuted. They are wording and one narrower refusal, under
the owner's permission quoted above.

| # | Severity, kind, origin | Finding | Disposition |
|---|---|---|---|
| 1 | major, consistency; introduced by fix round 2 | It was not clear what of rows 6 and 8 may merge while row 7 waits; this record said the summary stated it, and it did not | Fixed, once, in Q1's summary: rows 5, 6 and 8 open the codecs and rules of four procedures with their tests and nothing that joins them; a lookup ends with `offline` at site selection and replaces no location-cache entry; no `vl.get_addrs` or file-service call is composed from a lookup. Rows 6(f) and 8 point there. Row 8 says what its address rule returns: an empty usable list, as 5.4, point 13 already says, not `ReplyInvalid`. Row 6(a): the inline bulk call is neither coded nor sent |
| 2 | major, contract; introduced by fix round 2 | Row 5 compared and sent words that `directory-format.md` row 3 said no open code orders | Fixed where the word is sent. Row 5 states the conversion (four octets read most significant first) and does not send an identifier word of 256 or more until Q2 and Q6 are settled; a volume id of 2³¹ or more stays refused. The directory decoder still carries four octets, and its row now speaks of the decoder only and points to row 5. Every recorded identifier word was at most 40 |
| 3 | minor, consistency | 5.5, point 2 pointed to row 6's refusals only; row 6(e) did not name the id words; Q6 was missing from row 6's "settled by" and from "Not exercised" | Fixed: one closing sentence in 5.5, point 2 for rows 5 and 6; w248, w249 and w250 named; Q6 added in both places |
| 4 | minor, correctness; introduced by fix round 2 | A stray word, and the release line attributed to the program that read the recordings | Fixed. The release line and the kernel string came from the sessions' logs, read as text; the program read the recordings for L3 and L4 only. 12.1 now says "every role's log, the client machine's among them" |
| 5 | minor, consistency | The next row of 5.2 still said "no fill" of the 32-bit fetch | Fixed |

After the round every changed sentence was read again against its
section and against Q1. Two neighbours were changed with it: the
summary's "look a volume up by name", which read as a working lookup,
and 5.1.3, point 1, which now points to row 5 for the values sent.

**No approved sample is touched.** Their identifier words are at most
40 and their volume ids below 2³¹, so the narrower refusal accepts
them. None of the 18 files was changed.

The completeness pass after the round: the counts of the join, exit 0.

