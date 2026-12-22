<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Specifications

A specification says exactly how one part of IronAFS behaves, or how one
format is laid out, in enough detail to implement and test it. Code is
written from the specification, and tests check the code against it.

| Spec | Kind | Class | Status | Implements |
|---|---|---|---|---|
| [AFS directory format](directory-format.md) | protocol | S | draft (2026-11-21) | ADR 0004, C4 point 1, C6 points 1, 3 and 4, L1 points 2 and 5, L25 point 2, L29 point 1, N31 points 1 to 3; constraint 4 |
| [The callback service: procedures and the allowlist](callbacks.md) | protocol | S | draft (2026-11-21) | ADR 0004, constraint 4, A14, C6 points 1 and 4, C16 points 1 and 2, C24 points 2, 3, 6 and 7, C26 points 2, 3 and 5, C30 point 1, C31, C32 points 1 to 5, C34 points 2 and 6, C39 point 3, C46 point 3, O15 points 1 to 5, N5 points 2 and 3, N21, N22 points 1 and 7, N29, N31 points 1 and 2; ADR 0006, decision 1 points 5, 6, 8 and 9, decision 2 points 3 and 5 |
| [Configuration schema: M2a's keys, layers and unknown-key rules](config-schema.md) | behaviour | S | draft (2026-11-21) | ADR 0004, O17 points 1 to 4, O18 points 1 and 3 to 5, O19 points 1 to 3 and 5 to 7, N3 points 1 to 5, N8 point 2, N27 points 1, 2 and 5, C12 point 1, C27 points 4 and 8, C33 points 1, 4, 5 and 8, C34 points 1 and 2 (point 2 as #53, point 4, amends it), L34 point 4; issue #93, part (b); [config-syntax.md](config-syntax.md), section 2, point 2 |
| [Configuration syntax: the strict TOML subset, and the cell name](config-syntax.md) | format | S | draft (2026-11-21) | ADR 0004, C4 point 1 (as #53, point 7, amends it), O18 points 1 and 2, O47 point 3; the canonical cell name (owner's decision of 2026-11-20, issue #93); coding standards rules 1 to 3 |
| [Events: catalogue, redaction, limits and sink encodings](events.md) | protocol | S | draft (2026-11-21) | ADR 0004, C4 point 1, O1 points 1 to 4, O2 point 6, O3 points 2 and 3, O4 points 2, 4 and 5, O5 points 1 to 4, O6 points 1 and 5, O7 points 1 to 3, O8 points 1 and 4, O9 points 1, 2 and 4, O11 points 1 and 6; ADR 0005, point 1.7 |
| [Fileserver keepalive, callback trust and server time](keepalive-and-server-time.md) | protocol | S | draft (2026-11-21) | ADR 0004, constraint 4, A14, C6 points 1 and 4, C23 point 2, C24 point 7, C26 point 2, C30 points 1 and 3, C32 points 1, 2, 4, 5 and 6, C37 points 1, 4, 5 and 6, C38 points 1 to 4, N5 points 2 and 3, N31 points 1 and 2, O12 points 1, 2, 4 and 5, O40 point 2, O50 point 1 (O12 points 1 and 2, O40 point 2 and O50 point 1 as amended on 2026-11-21), and O12 point 3 and O50 point 3 (cited for the KDC check, which is not this specification's); ADR 0006, decision 1 points 5, 6 and 9, decision 2 points 1 and 4 |
| [First-party DNS client](dns-client.md) | protocol | S | draft (2026-11-21) | ADR 0004, C4 point 6, C12 point 3, C33 points 1, 3 to 6 and 8, C34 point 3, C37 point 1; ADR 0005, Decision, point 6 |
| [The FUSE codec](fuse-codec.md) | protocol | S | draft (2026-11-21) | ADR 0004, L2 points 1 to 4 and 6, L3 point 2, L4 points 1 to 3, L5 points 1 to 3, N43; constraint 4 |
| [Local IPC framework](local-ipc.md) | format | S | draft (2026-11-21) | ADR 0004, C43 points 1 and 2, C44 points 1 to 6, C45 points 1 to 3, N41 points 1 to 9, C16 point 6 (what a catalogue declares), C5 point 5 as amended by ADR 0005; constraint 4 |
| [Local IPC framework: resources and scheduling](local-ipc-resources.md) | behaviour | S | draft (2026-11-21) | ADR 0004, C39 points 2 and 3, O28 points 2 and 3, C16 point 6 (the reserved space and the order); constraint 4 |
| [Local IPC framework: the Windows named pipe](local-ipc-windows.md) | behaviour | S | draft (2026-11-21) | ADR 0004, C45 point 1, C5 point 5 as amended by ADR 0005; ADR 0005, sheets 17 to 20 |
| [Opaque reference HMAC](opaque-reference-hmac.md) | behaviour | S | draft (2026-12-21) | ADR 0004, C4 points 1, 4 and 7, C5 points 1 and 5, O6 point 2, O28 points 2 and 3, ADR 0005 row and sheet 24, #77 and owner decisions of 2026-11-22 and 2026-12-21 |
| [The `Rpc` and `Disk` seams and the scheduling model](seams-and-scheduling.md) | behaviour | S | draft (2026-11-21) | ADR 0004, C3 points 1 and 3 to 6, C4 points 1, 3, 4 and 7, C16 points 2 and 3, C24 point 1, C27 point 2, C28 points 3, 4 and 6, C29 point 9, C32 points 1, 4 and 5, C37 points 4 and 5, C39 points 3 and 4, C46 points 3 and 4, N7 point 2, N32 point 6, O45 point 5 |
| [The contract between the core and the layers](vfs-contract.md) | behaviour | S | draft (2026-11-21) | ADR 0004, C7 points 1 to 6, C8, C9, C11 points 2, 4 and 10, C13, C14 points 1 and 3, C15 point 6, C16, C17, C37 points 1, 4 and 5, C39 points 1 to 4, C46, L1, L2 point 4, L6, L29 points 1 and 2, N41 points 1 to 4, 7, 9 and 10, N43, N46 points 1, 2 and 4, N47 points 3 and 5, O45 point 3 |
| [Rx transport and the null security class](rx.md) | protocol | S | draft (2026-12-08) | ADR 0004, C3 point 1, C4 points 1, 3 and 4, C5 point 1, C6 points 1 and 4, C19 point 1, C24 point 7, C30 points 1 and 2, C31, C32 points 1 and 5, C39 point 3, N5 point 2, N6 point 3, N7 point 5, N31 points 1 and 2, N45; constraint 4; ADR 0006, decisions 1 and 2 and specification items 1 to 10 |
| [Test strategy](testing.md) | procedure | P | draft (2026-11-21) | ADR 0004, constraint 4, C3 points 2 and 6, C4 points 3, 4 and 7, O22, O45 points 3 and 6, O46 points 1 and 3, O47 points 1 to 3, O48 point 5, O49 points 1 to 3; coding standards rules 7 and 15 |
| [Volume incarnation evidence and the restore discriminator](volume-incarnation.md) | behaviour | S | draft (2026-11-21) | ADR 0004, constraint 4; C6 point 3, C16 point 1, C20 point 1, C24 points 2 to 6, C25 points 1 to 6, C26 points 3 and 4, C28 point 3, N38 point 8, O13 point 1; ADR 0006, decision 1, point 5 |
| [Volume location and file-service reads, and operation grants](vl-fs-read.md) | protocol | S | draft (2026-11-21) | ADR 0004, constraint 4; A8; C6 points 1 and 4, C22 points 1 to 3, C46 points 3 and 4, N5 points 2 and 3, N20, N28 points 1 to 4, N31, N38 points 1 to 3, O40 point 1; ADR 0006, decision 1, points 5 and 6 |
| [Wire time fields](wire-time.md) | protocol | S | draft (2026-11-21) | ADR 0004, C6 points 3 and 4, C26 point 2, C37 points 1 and 6, C38 points 1 to 5, C46 points 1 and 4, N31 points 1 and 2, O12 point 2 and O40 point 2 (both as amended on 2026-11-21); constraint 4 |
| [XDR profile](xdr.md) | protocol | S | draft (2026-11-20) | ADR 0004, C3 point 1, C4 points 1 and 4, C6 points 1, 2 and 4, N31 points 1 and 2, O47 points 2 to 4; constraint 4 |

## Frozen formats

A format listed here is one IronAFS promises to keep reading. Changing its
layout is class R ([docs/workflow.md](../workflow.md) §1).

| Format | Spec and section | Magic | Versions read | Versions written | Frozen |
|---|---|---|---|---|---|
| *(none yet)* | | | | | |

## What a specification is, and is not

- **It is** the mechanism: layouts, field types and order, caps, states,
  orderings, error results, and the tests that prove them.
- **It is not an ADR.** An ADR decides, with alternatives and a review
  ([docs/adr/README.md](../adr/README.md)). A specification carries a
  decision out. It makes no architecture choice and weakens none.
- **It is not research.** Findings about platforms and protocols live in
  `docs/research/`. A specification cites them; it does not repeat their
  argument.
- **It is not a plan.** Tasks are issues. A specification describes the
  thing as it must be, never when or by whom it is built.
- **It is not code documentation.** Doc comments describe the code as it
  is. Where code and specification differ, one of them has a defect, and
  the pull request that finds it says which.

When writing a specification turns up a choice that an ADR has not made,
stop. A choice between designs that is hard to change later goes to an ADR,
or to an amendment of a working decision. A detail that follows from the
decisions already made is the specification's own, and is written with its
reason.

## Kinds

Each specification is one kind. The kind sets its sections and its least
review class.

| Kind | Describes | Examples |
|---|---|---|
| **protocol** | Bytes and exchanges with a peer IronAFS does not control | Rx packets, XDR, an RPC interface, callbacks, SMB messages |
| **format** | Bytes IronAFS itself defines: those it stores or sends, and those it only reads, written by people or produced by another system | A state directory record, a cache format, the local IPC messages, a configuration file |
| **behaviour** | What a component does, where no byte layout is the point | An ordering of events, a state machine, a layer's handling of a case |
| **procedure** | Steps a person or a package follows | Packaging, key rotation, a restore |

A specification that needs two kinds is split, or takes the kind with the
higher class and says so.

## Naming and numbering

- **One file per subject:** `docs/specs/<subject>.md`, lower case, words
  joined by hyphens, named for the thing it specifies:
  `stable-object-key.md`, `rx-packet.md`. The name never carries a
  milestone, a task or an ADR item id.
- **Specifications are not numbered.** They describe things that live side
  by side, not a sequence of decisions. The file name is the identifier.
- **Sections are numbered,** and the numbers are stable once the
  specification is reviewed. Code, tests and other documents cite
  `stable-object-key §4.3`. A removed section keeps its number, with one
  line saying where the content went. New sections take new numbers.
- **Requirements that tests cite are numbered points** within a section,
  cited as `§4.3, point 2`, the way ADR decisions are cited.
- **A large subject is split by subject,** not by size: one file per
  interface or per record, with a short parent that lists them.
- **Vectors and corpora** live with the tests, under the crate that owns
  the format or interface (coding standards rule 15), not in
  `docs/specs/`. The specification names their paths. A published conformance corpus has a
  directory of its own ("Published conformance corpora", below).

## Status

The status line is the first line after the title, with a date.

| Status | Meaning | What may change |
|---|---|---|
| `draft` | Being written or still awaiting promotion under T1. Nothing rests on it. | Anything |
| `reviewed` | Passed the applicable review and landed under T1. | Any part, by a pull request of the same class and review. For a later wording fix that changes no requirement see P6c. |
| `frozen` | A format IronAFS promises to keep. Formats only. | Nothing in the frozen layout. A new version is added beside it (below). A versionless read-only format changes only by accepting more input, or by correcting an implementation that accepted input outside its specification ("Freezing", below). |
| `superseded by <spec>` | Replaced. Kept for the versions that used it. | Only the status line and links |

Rules:

- **T1.** The maintainer's controller promotes a `draft` specification
  revision or individual format version to `reviewed` when an
  owner-approved pull request squash-merges its dated status, matching
  index row and Review links to `main`. The linked records must establish
  T3–T4 on the substantive text that lands. The promoting pull request
  may supply its own qualifying record in that squash. Apply the
  reviewer procedure below to the proposed squash and check what lands.
  A stopped, partial, stale or missing required review leaves that
  revision `draft`. Neither a record nor a matching row promotes it.
- **T2.** Code implementing a `draft` specification does not merge.
  Check the revision and its evidence on `main` under T5. Only the next
  three exceptions apply to this hold (owner update on #41). ADR-backed
  merges may proceed unless their code implements a draft specification.
  Records and specification text may merge. A spike may merge if it
  declares itself and ships nothing. Every independent gate still applies.
- `frozen` applies per format version, not per file. A file may hold a
  frozen version 1 and a draft version 2. The status line names each.
  A versionless read-only format ("Formats IronAFS defines", below) is
  frozen once: its status line names the specification revision (the
  commit) and the date of the freeze. The input that revision admits,
  with its meaning, is the baseline. Later approved changes only add to
  it, and input the baseline or an approved extension admits is never
  rejected again.
- Freezing is the owner's decision (class R). It is recorded on the status
  line with its date and in the frozen formats table.
- A `frozen` or `superseded` specification is never deleted while any
  released version reads or writes its format.
- A specification of the kind `behaviour` or `procedure` is never frozen.
  It stays `reviewed` and changes by its class.

### Evidence for a status change

**T3. Review the specification itself.** Apply "Review class per kind"
and [workflow](../workflow.md) §§1–3. Take the highest applicable class.
Protocols, security mechanisms, untrusted decoders and unfrozen formats
start at S. Behaviour involving tokens, authorisation, callbacks, the
cache, locking, concurrency or shutdown starts at S, as do procedures
on trust, keys or updates. Other behaviour and procedures start at P.
Freezing or changing a frozen format takes R under "Freezing". A pure
wording fix supplies no review of the contract. The class E wording
exception in "Freezing" remains as written.

- **T3a.** At P require the first review and non-author review of
  the written contract before code. At S and R require the non-author
  design review before code, the first review of the specification,
  a second distinct non-author family for tokens, the wire or cache
  coherency, and the security review. R also needs the owner's decision.
  Check each role's explicit scope. Require an explicit security verdict
  even if its eligible family also held another role. One read counts for
  compatible roles only if it meets each requirement. Preserve §2's
  author exclusions, first-seat order, distinctness, security eligibility,
  tier precedence and stop rule. A strongest-row seat cannot run lower.
  Check the served model and effort under workflow §§2 and 4 as in P5. The
  pull request keeps all other class requirements under §§1–2, including
  the reproducing test for S and R where there is a failure to reproduce.
- **T3b.** Require a conclusive PASS for each required role covering the
  revision. Resolve findings under §3 step 7, including any required
  independent ruling and fix verification. Meet every explicit condition
  for leaving draft, including those outside the file. Keep the pull
  request's own class checks and §3 step 8, including any whole-change
  read. A passing review of code, an earlier design alone or a trailer
  cannot supply a missing verdict on the specification.

**T4. Pin what passed.** Link the records in `docs/reviews/` that
together establish coverage. New evidence records the repository path,
the format and version where applicable, the SHA-256 of the reviewed
substantive bytes under B1–B5, the seats and their scopes and verdicts,
and the disposition of each finding. Bind each verdict to its input
and show how the coverage reaches the final substantive digest. Include
the evidence for any permitted differences. This must be verifiable
from a clean clone of `main` after branch deletion.

- **T4a.** A record can identify the bytes in its own squash by path,
  version and digest. It need not predict that commit's id. A later
  check uses the landed record and the bytes in the history of `main`.
- **T4b.** For a pre-rule branch pin the promotion record may cite
  landed evidence tying the passing verdict to the exact substantive
  bytes at a reachable `main` revision. Give that commit, path, version
  if any, evidence location and recomputed digest. A landed record
  explicitly identifying the file as reviewed through the exact text
  in its own squash can supply the tie only at the squash that first
  added that record with the statement. For a statement added later
  about its own landing, prove which squash introduced that statement
  and which exact text it covers under P5a. An unchanged copy in a
  descendant cannot move the verdict forward. A branch id alone, coexistence
  in a commit or a digest computed later without that tie cannot.
  The promotion record must point to evidence independent of its
  own claim about the old verdict.

**T5. Check the consumer separately.** Before merging dependent code
identify every revision and format version it implements. Subject to
T2, require the revision already `reviewed` or `frozen` with its
qualifying record on the target `main`. For a superseded revision
check the prior contract for the versions that used it under P4 and
P8. Check new reliance against the replacement. A combined
specification and code candidate cannot supply that proof from its own
unmerged squash. Preserve specification-before-code requirements and
all separate source, observation, capture, test-cell, implementation,
freeze and release gates. Passing a status check clears only that check.

### Which bytes the review covers

**B1.** Start with the exact specification blob at the pinned path.
Use bytes in order, beginning at offset zero. Keep line endings, spaces,
spelling, comments and the final byte. Use no checkout, rendering,
Unicode conversion or whitespace folding. For each identity take the
SHA-256 of the concatenation left after B2–B4. Keep live citations in
this digest as reviewed. B5 tells how to compare a later citation.

**B2.** In the unique status paragraph after the title omit just the
validated dated status value or list described in P3, after `Status: `
through the last byte of the last value. Use the original byte span
including any wraps inside that list. Keep the prefix, following
punctuation, issue reference, qualifications and all continuation
text outside the list, including its line endings. Match the
omitted identities, labels and dates separately against the index and
evidence. Never omit the kind, class, reason, version rules or title.

**B3.** Keep the unique terminal `## 14. Review` heading and its line
ending. Require a real heading outside examples, comments and fences.
In the result omit only the checked L1 list and blank lines after the
heading. No policy, gate or requirement may occur even in a label.
On the old side a documented repair may also remove an
obsolete no-record notice, link introductions or duplicated review
bookkeeping (attribution, rounds, result and pointers to findings).
Check each removal at its source. A finding, condition or restriction
must survive at the named governing location with the same force.
Never discard a requirement or the sole statement of a gate. Extra
prose in the resulting section cannot be excluded as a link.

**B4.** For separate format versions, identify in the record the full
numbered sections exclusive to each other version. Omit
only those sections, from the first byte of the heading to just before
the next heading of equal or higher level, or the end of the file.
Count only real headings outside examples, comments and fences when
finding either boundary. Refuse an ambiguous boundary.
Check the map against the version provisions and the previous map.
Keep the subject version and all shared text, including interactions
between versions. Unassigned text is shared. A new section for another
version cannot take over previously covered text. A changed boundary,
shared rule or uncertain attribution needs proof of coverage for every
affected version. Do not infer a version from an example or a release.

**B5.** Between review and promotion allow only the following edits
without new substantive review. Each needs recorded approval and an
exact before and after comparison showing that meaning is preserved.

- **B5a.** Set the dated status for the named unit and mirror it in
  its row. Add or repair the corresponding record links under B3.
  The index is checked separately. Nothing in another cell can excuse
  a change in the specification.
- **B5b.** In a live, descriptive reference made stale by a promotion,
  replace just `draft` with `reviewed` and, if present, its status date
  with the matching new date. Identify the target path and version.
  Prove the old value from the target in the citing text's reviewed
  tree U and the new value from that target in the resulting tree V
  (P6). Use M and T only when they are those trees. Preserve the
  evidence for U under B5c if its branch will disappear. Keep any
  locator, historical citation, example, condition, quoted text,
  rule or evidence date untouched. If the reference selects a
  revision or affects meaning it is substantive. For comparison restore
  just these approved tokens to their reviewed bytes. Never replace
  every occurrence of a word.
- **B5c.** Record the old and new blob identities, exact changes by
  location and value, reason, approval and applicable section map.
  Use the pinned plan where one is required. Give the evidence in
  the landed records or cite the exact reachable inputs there. Check
  each intervening change. If a branch will disappear, preserve any
  needed before bytes and their locations in the record. For other
  changes establish review through the changed bytes under T3–T4,
  including verified fixes. An approval cannot extend this list.
  P6c checks later editorial squashes separately.

### Reviewer procedure

**P1. Pin the question.** Record whether the check is for a proposed
promotion, a landed status or dependent code. Pin the full target main
commit M. For a candidate pin its base M, head H and exact proposed
squash tree T independently. Verify the proposed result against the
intended changes on M. For a landed check use the tree of the named
commit on main and identify the squash that made each claim. Use a
complete local history. Check the current main pin against the target
supplied for review. A local branch name alone cannot establish it.
In the commands substitute full object ids and
literal repository paths for the capitalised arguments. Use the
supplied pinned main commit in place of a moving ref for a historical
check, after checking it as A against the target M below. Use the
current target for code.

For a candidate, before reading T run
`git --no-replace-objects merge-base M H`. If the result differs
from M, prepare a disposable repository with both complete histories.
Only there run `git --no-replace-objects merge-tree --write-tree M H`
to reproduce the proposed tree. Require exit 0 and the exact id pinned
as T. Refuse a conflict (exit 1) or a different tree. Treat any other
failure to reproduce T as unreadable under P1a and refuse.
Continue the read-only checks in the disposable repository.

    git --no-replace-objects rev-parse --verify 'refs/heads/main^{commit}'
    git --no-replace-objects rev-parse --verify 'M^{commit}'
    git --no-replace-objects rev-parse --verify 'H^{commit}'
    git --no-replace-objects rev-parse --verify 'T^{tree}'
    git --no-replace-objects merge-base --is-ancestor A M
    git --no-replace-objects diff --no-ext-diff --no-textconv --no-renames --name-status M T --

A is any claimed historical main commit. Require ancestry exit 0 and
A in the first column of P5a's unfiltered first-parent log of M.
Refuse exit 1 or absence from that chain. Other failures are unreadable.
Check the recorded lineage and approval for each landing. Do not use H
in place of T. Omit candidate-only reads in a landed check. Accept these
pins only for this question. Refuse wrong or moved pins and repeat on
refresh.

**P1a.** At every step accept means continue for that scope. Refuse a
disproved or absent requirement. A failed required read, a truncated
result or bytes that cannot be parsed as required are **unreadable**.
Record that outcome and refuse. Check each command's exit independently,
including each pipeline stage. Use a shell that exposes both statuses.
Except for specified comparison results require exit 0 and the expected
output. An absent path proved by a complete listing is a refusal when
required. Failure to obtain the listing is unreadable. Continue other
readable rows for the report. No later success clears a refusal.

**P2. Establish the inventory.** For each tree X under test, including
M for code, first read any submitted inventory directly by path with
the second command below, before any listing of its directory. A failed
read is unreadable under P1a. Read the complete entries and the index.
Compare by path with the base and the planned additions, removals and
moves. Account for each difference. Read a listed blob with the second
command wherever these steps call for a file.

    git --no-replace-objects ls-tree -r --full-tree X -- docs/specs/
    git --no-replace-objects cat-file blob X:PATH

Require regular tracked blobs, never links or submodules. Require both
the index and the template. Exclude just
`docs/specs/README.md` and `docs/specs/template.md` from the specification
set. Identify every other entry by full path under "Naming and
numbering". Refuse an unexpected type, duplicate, empty set or
unaccounted difference. Parse the entire top index table, including
all five cells of every row. Resolve each Spec link to one exact path.
Require exactly one row per path and no extras. Check any submitted
inventory the same way, expanding per-version rows under P3. Compare
the actual names even when the counts match. Accept only a complete
set. An unparseable entry or table is unreadable.

**P3. Match each row.** Read every file as UTF-8 and inspect the title,
first nonblank paragraph after it and following Kind and Class paragraph.
Read wrapped text through the end of its paragraph. After the literal
`Status: ` prefix, for parsing and index comparison only, read a wrap
(LF or CRLF plus any indentation spaces) between tokens as one space.
Never split a token. Keep the original offsets for B2. Require one
unambiguous declaration of each. Match I1. Derive all format identities
from the specification and reconcile them one for one with the status
values. A single unambiguous unit can omit its label. For several, give
the format if needed and the version before each value, separating
entries with ` / `, as in `v1 frozen (2026-11-21) / v2 draft (2026-12-21)`.
Use the same labels in the row and records. Compare the title text
after `# ` with the link text and the exact basename with its target.
Read the declared kind and class independently of any explanation.
Check Implements against the decisions and items the file names.

**P3a.** After `Status: ` read each label where needed, then `draft`,
`reviewed`, `frozen` or `superseded by <spec>`. Here `<spec>` is the
exact basename of the replacement specification in the same directory,
matching `[a-z0-9]+(-[a-z0-9]+)*\.md` in full. Check its index entry.
Read one space and a real calendar date `(YYYY-MM-DD)`. For a versionless
read-only freeze also read ` at COMMIT` with the full baseline id in
place of COMMIT. Consume a complete value before looking for ` / `
and the next entry. Dots in basenames and versions are part of their
tokens. Only after the final complete value may a sentence stop, a
comma introducing a qualification or the paragraph end terminate the
list. Reject a second status assertion, stray version, unknown
state or missing field. Malformed or undated text that cannot be
parsed is unreadable. Refuse conflicting declarations, a mismatched
cell (date included), an unaccounted version or a class below the
applicable minimum. Accept well-formed matches one unit at a time.

**P4. Follow Review links.** Read §14 under L1. List the records in
X and inspect the actual targets there, using P2's blob read. Find
earlier versions, relevant amendments and any contrary or stopping
evidence in the history leading to M and the proposed diff. Inspect
the full relevant records, including later dispositions. Reconcile
each link and scope with the records for that path and version. Never
search all refs for a missing target.

    git --no-replace-objects ls-tree -r --full-tree X -- docs/reviews/
    git --no-replace-objects log --format=%H M -- PATH
    git --no-replace-objects diff --no-ext-diff --no-textconv --no-renames M T -- PATH

Repeat the history read for the specification, index and relevant
records. Include the records directory in the history search. Account
for changed, renamed and removed records and earlier names of the
specification. Read the record at the cited reachable commit when a
path has been reused. Require direct relative links to regular record
blobs with the exact spelling listed in X. Refuse missing required
links, dangling targets and redirects outside the records directory.
For reviewed, frozen or superseded claims also refuse non-link prose
and concealed contrary evidence. P5 tests coverage for the named unit.

**P4a.** A new draft without a record needs no link. A matching draft
with a linked stopped review is valid. On a draft report non-link
prose or a no-record notice as a defect under P9. The wording alone
does not refuse the draft or inventory. Still check every present
link. If an applicable record exists and its required link is missing,
report that separate failure even when a notice denies its existence.
Record missing evidence and gates without demanding a PASS. Skip
P5–P7 for the draft. No draft grants reliance.

**P4b.** For a frozen unit check its own R review under P5–P7. Keep
the baseline, extension and table checks under "Freezing" and "The
index". For a superseded unit locate the last status immediately
before replacement in the history of the same path and version.
Check retention and that only status and links changed. Apply P5–P7
to any prior reviewed or frozen claim at that revision, including
the freeze checks where applicable. A prior draft stays unqualified.
Refuse breaches. Record the prior result separately for P8.

**P5. Prove scope and seats.** For each reviewed claim, including one
retained across an edit, derive the class and required roles under T3
from the content. List the authors of retained work and designs. Check
independence and assignment against workflow §2. For each run read
`docs/workflow.md` on main at the time of the run (P1, P2). Check the
attested run, served model and effort against the tier and pin then in
force under §§2 and 4, including any applicable owner routing choice
stated with its date in the record. Keep T3a's tier precedence. Never
apply a later table retroactively. A lower tier or a void run cannot count.
Make a line for each required role giving the path, version, scope, pin,
verdict, later fixes and evidence location. Reject any missing or
different identity even if the digest matches. Follow each role from
the full reviewed scope through its amendments in order. An earlier
PASS cannot override a later unresolved stop, failure or incomplete
required check. Where a seat gives a complete PASS with a finding,
decide the finding's disposition at P7. Count a replacement review
only if its coverage and resolution of earlier findings are shown.
Refuse a missing, ineligible, stopped, partial, inconclusive or failing
role. A PASS on a fix alone cannot replace an absent original review.
For an old branch pin require T4b and verify the cited landing by P1,
P2 and P5a. Refuse a tie that depends on recovering the branch. Accept
only a complete chain for this identity.

**P5a.** For an own-squash assertion identify the introducing main
commit A from the record's history under P4. Check it on the first
parent history of M. Inspect the change at A and read the record
and specification there. RECORD is the exact record path.

    git --no-replace-objects log --first-parent --format='%H %P' M
    git --no-replace-objects diff-tree --root --no-commit-id -p --no-ext-diff --no-textconv --no-renames A -- RECORD

For the record's own squash require its addition there with the
statement. For a later statement explicitly covering its own squash
require the change there to introduce that assertion. Check the parent
where one exists, tracing earlier names, moves and copies. For a root
compare with the empty tree. Refuse an inherited assertion, a mere
rewording or an ambiguous origin. If evidence names a different exact
commit, verify that explicit tie instead. Start P6 at the proven
revision, then account for every change through the proposed result.

**P6. Recompute the bytes.** Check each qualifying landing at its
own tree under P6–P6b. For later wording fixes or edits confined to
another version use P6c before deciding the current status. For the
reviewed input, every claimed bridge and the result, read the blobs,
check B1–B5 against the changes and compare with the approved edit
list. Compare the original and resulting bytes at each retained
interval in order. Use this diff where both objects are available.
U is the tree of the reviewed input for this comparison. V is the tree
of its result. For B5b read the referenced file and index at both pins too.

    git --no-replace-objects diff --no-ext-diff --no-textconv --no-color --no-renames --full-index U V -- PATH

For a new record covering its own squash, check its digest directly on
that tree. For an older landing, recompute there first. Require the
recorded coverage of every intervening substantive change, including
what each fix changed and its verification. Recheck against the final
tree even if a prior inventory passed.

**P6a.** Use this read-only SHA-256 command on each input. Supply one
argument `start:end:` for each B2–B4 omission and `start:end:hex` for
each B5b reversal, in increasing non-overlapping order. Replace RANGES
with these arguments, or omit it for an unsliced hash. Offsets count
bytes from zero, end exclusive. Hex is the exact old token in
lower-case byte pairs. Use a separate range for each changed word or
date. First run without ranges to see line starts as byte offsets.
Mark the boundaries against the full blob. Check every
printed range, its bytes in hexadecimal and its position against the
source and approved comparison. No arbitrary exclusions or substitutions count.

    git --no-replace-objects cat-file blob X:PATH |
    perl -MDigest::SHA=sha256_hex -e '
      use strict; use warnings; binmode STDIN; binmode STDOUT;
      my ($b,$n,$s) = ("",0,"");
      while (1) {
        my $r = read(STDIN,my $part,65536);
        die "read" unless defined $r;
        last unless $r;
        $b .= $part;
      }
      die "empty" unless length $b;
      print "blob ",length($b)," ",sha256_hex($b),"\n";
      unless (@ARGV) {
        my $line = 1;
        print "line 1 at 0\n";
        while ($b =~ /\n(?=.)/sg) {
          print "line ",++$line," at ",pos($b),"\n";
        }
      }
      for (@ARGV) {
        /\A([0-9]+):([0-9]+):((?:[0-9a-f]{2})*)\z/ or die "range";
        my ($a,$z,$h) = ($1,$2,$3);
        die "bounds" unless $n <= $a && $a < $z && $z <= length $b;
        $s .= substr($b,$n,$a-$n);
        print "at ",length($s)," $_ hex ",unpack("H*",substr($b,$a,$z-$a)),"\n";
        $s .= pack("H*",$h);
        $n = $z;
      }
      $s .= substr($b,$n);
      die "empty" unless length $s;
      print "covered ",length($s)," ",sha256_hex($s),"\n";
    ' RANGES

**P6b.** The first hash covers the full blob. The last covers B1's
bytes. Preserve the range list with the result. Use no B5b reversals
on the original. Compare like for like on the result, restoring the
approved old tokens for that pin only. Check the locations as well as
the hashes so that moving text across an omitted boundary cannot pass.
Refuse a wrong digest, unsupported range, unapproved edit, different
meaning or unexplained gap. An unreadable input or hash output refuses
under P1a. Accept only proven coverage of what lands.

**P6c. Later edits.** First prove the reviewed or frozen
contract and original digest at the qualifying landing A under P5–P7.
Locate A in P5a's first-parent log of M. Require one parent for A
unless it is the root. List the entire interval without a path filter.

    git --no-replace-objects log --first-parent --reverse --format='%H %P' A..M

Start at A. Require each listed commit C to have exactly one parent,
the preceding commit, and finish at M. An empty interval requires A = M.
For every C in that order run the first command below. For every change
to PATH or the index file read the approved message and whole diff with
the next two commands. Account for every touch of PATH and every change
to its index or frozen rows, including reversions, regardless of class.

    git --no-replace-objects diff --no-ext-diff --no-textconv --no-renames --name-status C^ C -- PATH docs/specs/README.md
    git --no-replace-objects log -1 --format=%B C
    git --no-replace-objects diff --no-ext-diff --no-textconv --no-color --no-renames --full-index C^ C --

Let D(X) be P6a's covered SHA-256 for this path and unit at X. Recheck
B2–B4 ranges on each blob. Keep the actual words and use no B5b
reversals in D. Verify any B5b comparison separately under P6b.
Start with D(A). For each C touching PATH or its rows recompute and
report D(C^) and D(C). Require D(C^) to equal D(A) for the first such
C and the previous D(C) thereafter. Advance to D(C) only after checking
that change under the rules below. Require the result to equal a fresh
D(M) even if no change was found. Refuse a gap, duplicate, broken
lineage, digest mismatch or unproved change. Apply P1a to failed reads.

For a proposed edit check the proposed message and append the
whole M-to-T diff as the last change. Apply the same checks from D(M)
through D(T) and compare the result with a fresh D(T). At landing
verify the squash has sole parent M and tree T and repeat under P9.

    git --no-replace-objects diff --no-ext-diff --no-textconv --no-color --no-renames --full-index M T --

For a non-editorial change, no new review of this unit is needed if
both blobs and the diff prove under B2–B4 that every edit to the file
lies outside this unit's covered bytes, its section map is unchanged
and D is identical. Otherwise require proof under B1–B5 and P5–P7
through the changed bytes. In either case check the metadata and each
affected unit under its own rules.

For every class E squash check the classification, owner's reread and
link checks under workflow §§1–2. Refuse an editorial squash that
edits status, kind, class, B4 boundaries or section assignments,
Review links, index rows or frozen rows, even if D is unchanged.
Verify every hunk in context against the prior contract. A class
trailer alone proves nothing. For formats check the explanation
required by "Freezing".

If a claimed wording fix changes or leaves uncertain any claim,
requirement, gate, review evidence, behaviour, format byte or accepted
input, refuse the correction and any claim of review for the edited
bytes. If landed on a `reviewed` unit, report the resulting revision
as `draft` under T1. A `frozen` version stays `frozen`. Its contract
remains the bytes last proven. Reject any claim that the edited bytes
state that contract. Report them as unreviewed under P9 and leave the
status line and frozen row unchanged. In both cases refuse reliance
on the edited bytes until the applicable class review and any freeze
rules are satisfied.

Accept a wording correction only after explaining how it preserves the
contract and completing the chain. For an accepted correction keep the
established status, class and original review pin. A class E change
needs no new review seat or seat record. Never mask these edits in P6a
or credit the old verdict with the new bytes. This check cannot bridge
a difference between review and promotion.

**P7. Check closure.** Reconcile every finding with its disposition
and evidence under workflow §3 step 7 and ADR 0002. Check the fix
scope, any recorded own-minor exception, refutations, judgements,
round permissions and required step 8 reads. Read the specification,
its sources and open questions, the edition register, governing
decisions, owner conditions and relevant records for explicit draft
exit conditions. Cite each and its satisfaction or record that there
are none. For example, E77 requires the updates and errata check before
the events specification leaves draft. Refuse an unresolved finding,
missing required verification or unmet exit condition. List separate
consumer gates with their sources even on acceptance.

**P8. Check dependent code.** Run this step once for a code proposal.
Read the proposed change against M. Identify what the code actually
implements, including partial implementations. Test T2's exceptions
against the contents. Apply each exception only to the work it covers.
For an ADR-backed change judge draft dependence on M, before the
proposed squash. A missing revision on M cannot qualify by appearing
in T. For each dependency outside an exception run P2–P7 on M itself.
Match the exact path, version, substantive revision and qualifying
evidence used by the code to what is already there, accounting for
any P6c corrections. For a superseded unit require evidence that
the use is for a version that used it and that P4b proves the prior
review or freeze for the retained contract. Refuse new reliance on
superseded text. For new uses verify that the code implements the
qualifying replacement on M. Check the candidate too for changes
that affect the dependency. Refuse the code if the only qualifying
bundle is in T, a different version passed or any applicable gate is
unmet. Recheck the cited sources and working decisions, ADR 0004 C6
points 3–4, missing and unverified facts, capture requirements and
ADR 0006 test 14 where applicable. Under the #41 owner update, #90
can start only after #55's capture-backed revision of `rx.md` and
completion of ADR 0006 test 14 at the test cell, including every
mandatory trial and the keepalive receipt. #65 blocks #92 because
the STATFS decision in #92 requires #65's Q9 evidence. Record any
exception with its evidence. Accept only for the checked dependencies
and gates.

**P9. Reconcile and report.** List the pins, command statuses, decisive
evidence, status decision, separate code decision if applicable and
outstanding gates for each path and version. Compare the completed
results one for one with P2 and P3. Refuse any omission, duplicate,
extra, unreadable input or failed requirement in the checked scope.
Report the inventory result separately from individual permissions.
List P4a prose and notice defects separately. They do not fail a
draft verdict or the inventory. A missing required or broken link
remains a refusal.
An unrelated draft's lack of passing review holds only work depending
on it. Never use an incomplete inventory to claim a complete check.
Accept a complete valid draft as draft. Accept a qualifying candidate
only as ready on this check. Promotion takes effect at T1. On landing,
compare the squash with the approved candidate and repeat on main.
If the base or head moves refresh the pins, checks and applicable
reviews under workflow §3 step 8.

## How a specification cites ADR decisions

A specification starts by naming what it implements.

1. **Cite by id and point:** `ADR 0004, N38, point 8`. Cite the
   specification item too, where the ADR names one (`ADR 0004, S5`).
2. **Quote each invariant it must keep,** word for word, under the id. A
   paraphrase drifts; a quotation can be compared.
3. **Say whether each cited decision is firm or working.** A specification
   resting on a working decision copies that decision's "Revisit if"
   trigger into its own "Revisit if" list.
4. **Show the invariant is kept.** For each quoted invariant, the
   specification names the section that keeps it and the test that would
   fail if it were broken.
5. **Never restate a decision as the specification's own.** The ADR stays
   the one place a decision is made.

When an ADR is amended or superseded, its supersession sweep
([docs/adr/README.md](../adr/README.md), "Changing a decision") covers
`docs/specs/`. Every specification that quotes the changed decision is
updated in the same pull request, or gets an issue that names it.

A specification that cannot keep an invariant does not work around it. Its
author stops and raises a design issue, as for any contradiction of a
decision.

Before a task implements a specification, it re-checks each cited source
and each working decision the section rests on. A source that has changed
is raised as an issue first.

## Sources and provenance (ADR 0001, ADR 0007)

Every specification ends with a Sources section. The rules come from
[ADR 0001](../adr/0001-licence-and-dont-copy.md) and
[ADR 0007](../adr/0007-fuse-sources-not-read.md), and are not relaxed here.

1. **Every source is named.** Title, publisher or author, version or date,
   and a link or other locator, down to the section used. "Common
   knowledge" is not a source.
2. **Every source is labelled by kind:**
   - **SPECIFICATION:** a published standard, draft or protocol document;
   - **DOCUMENTATION:** a vendor's or project's published user or
     administrator documentation, or an operating system's own interface
     documentation and headers;
   - **OBSERVED:** behaviour IronAFS's contributors watched (rule 4);
   - **DECISION:** an IronAFS ADR or another IronAFS specification;
   - **OWN:** IronAFS's own design, where no outside source applies. The
     format of a record IronAFS invents is OWN.
3. **No other implementation's source.** Nothing in a specification is
   copied, ported, translated or derived from the source code of another
   AFS implementation or of an Rx implementation outside this project, and
   no such file or function name appears. This includes their tests, test
   data, comments and interface definition files.
   - Published specifications and observation come first. Facts from
     permissive or unnamed other implementations reach a specification
     only through ADR 0001's isolated specification-from-source procedure
     below. GPL, IPL and proprietary AFS source (OpenAFS, AuriStor, and
     the Linux kernel's AF_RXRPC and kafs) stays barred (ADR 0001).
   - Where a permissive or unnamed implementation's source is genuinely the only route to a
     behaviour, ADR 0001's specification-from-source procedure is used,
     with all of its isolation:
     - a separate, fresh session reads the source and writes a facts-only
       specification;
     - that session has no memory or transcript shared with any other
       session, and no write access to the repository; the controller
       places its text;
     - a different model family reviews it for copied expression;
     - neither that session nor its reviewer writes or reviews IronAFS
       code, and the session that wrote a specification does not
       implement it;
     - no one has another implementation's source open while writing
       IronAFS code.

     The result is still only a lead for a wire fact: rule 14 applies to
     it. Until that is done, the gap is recorded under "Open questions" as
     MISSING.
   - That procedure is not used for OpenAFS, AuriStor, or the Linux
     kernel's AF_RXRPC or kafs while `AGENTS.md` bars their source
     ("nothing generated from their files"): no person or model reads
     their source to write a specification or code. ADR 0001's similarity
     audit is separate and follows ADR 0001.
     A protocol fact that no other admissible source answers stays
     MISSING until observation settles it.
   - The Linux kernel's FUSE implementation and libfuse's implementation
     files (all of libfuse but its public headers and documentation) are
     not read at all, for any IronAFS work, and that procedure is never
     used on them (ADR 0007). A FUSE fact comes from the kernel's UAPI
     tree as registered here (its headers, the build manifests in that
     tree that say which headers an architecture uses, and the tree's
     directory layout, which the owner ruled on 2026-11-30 is part of it,
     as row E74 records), its
     `Documentation/` tree, the man pages, or libfuse's public headers and
     documentation (all DOCUMENTATION, rule 2), or from
     observation (rule 4). A behaviour those leave open is measured, or
     stays an open question that names the measurement that would settle
     it. No similarity audit runs against them (ADR 0007, decision 2).
   - A wire fact is never taken from interface-definition files or
     generated definitions, by any route (ADR 0004, N31, point 2). ADR
     0007, decision 3, partly supersedes that point for one class of
     file: an interface header an operating system publishes to user
     space, or a manifest published with such headers that says which of
     them an architecture uses, once registered here with allowlisted
     passages and not recorded as "not a source of wire facts" (as row
     E63 is; E70, E71 and E74 at this writing). Such a file is
     DOCUMENTATION (rule 2), and its allowlisted passages are a route for
     a wire fact, as rule 14 says. Every other interface-definition file stays barred,
     AFS and Rx interface definitions among them, and so do the
     type-definition sections of published AFS and Rx drafts (row E54).
4. **Observed behaviour is recorded,** so that someone else can repeat it:
   - what was done, and what was seen;
   - the venue: the kind of peer and its released version, the client's
     operating system and version, and the tool used to observe;
   - the date;
   - the evidence label EXECUTED
     ([docs/workflow.md](../workflow.md) §3c), and where the reduced
     capture or log is kept, if it is kept.

   The venue is described, never identified: no hostnames, cell names,
   addresses, user names or keys (AGENTS.md, "Public by default"). An
   observation from one venue says so. It is not written as a rule for all
   peers until a second venue or a published source agrees.

   A layout learned from captures:
   - records the operation, the server release, the security class and
     the cases exercised, and claims nothing beyond those cases;
   - varies one input at a time against known values;
   - keeps a field that more than one reading fits as an open question;
   - is drafted from the raw bytes. A protocol analyser's decoded view is
     that tool's interpretation, not an observation: it may be used only
     as a cross-check after the draft, with the tool and its version
     recorded, and a disagreement is settled by fresh wire evidence.

   Raw captures stay out of the repository and out of model prompts. A
   checked-in fixture holds only the bytes a test needs, with synthetic
   data (ADR 0001, "Test tools and test data").

   Captures are made only against a test venue with synthetic cell
   names, users, keys and data. A capture from a live cell, or one
   holding credentials or private data, is never made for a
   specification and never used, however it is reduced (ADR 0004, N31,
   point 2). A reduced capture counts as an independently generated
   black-box fixture (rule 14) only when IronAFS's contributors produced
   it by running released software as a black box, and its fixture
   provenance (venue, versions, date, what was exercised) is recorded.
5. **Each requirement traces to a source.** A numbered point that states a
   fact about a peer or a platform names its source inline or by a
   reference to the Sources table. A point that is IronAFS's own choice
   says so, with its reason.
6. **Facts only, in IronAFS's own words.** A specification states what
   holds. It does not reproduce a source's text beyond a short, marked
   quotation where the exact words matter. A source with no licence
   notice, or an unclear one, is cited for its facts and not quoted in a
   specification at all; short attributed quotations of it belong in
   research notes and review records. A figure under a licence IronAFS
   cannot take in (for example an IPL-1.0 figure inside an Internet-Draft)
   is never copied; its field facts are cited and described independently.
7. **Sources disagree sometimes.** The specification says which it
   follows and why, and tests the case.
8. **Old evidence keeps its date.** It is carried forward with one line
   saying why it still applies.
9. **Third-party material** that is included under a permissive licence,
   such as a table from a standard, keeps its notice and gets a
   `docs/provenance.md` row in the same commit.
10. **Older published AFS documents** (for example the 1991 AFS-3
    programmer's references) are used only as a verified public edition
    whose provenance is established independently of any implementation's
    source repository (ADR 0004, N31, point 3):
    - the edition is in the register of editions below before any
      specification uses it, with its origin and licence status;
    - functional facts only, in IronAFS's own words;
    - a fact that affects interoperability or correctness is corroborated
      by an independent source or a reproducible observation, and the
      corroboration is named in the register;
    - a claim that would fix wire or on-disk behaviour is labelled
      UNVERIFIED until it is corroborated, and nothing is coded from it.

    A copy held in, or relocated from, an implementation's repository is
    never used. Until a qualifying edition is found, observation decides.
    Counsel reviews this citation policy before the first release
    (ADR 0004, N31, point 3).
11. **Documents kept inside another implementation's repository** are
    assessed one by one, by origin, revision, contents and licence. An
    independently published copy is preferred. A document whose prose
    cannot be read without opening source, headers or interface
    definitions is skipped.
12. **The community Rx specification draft**
    ([claim record](../reviews/2026-11-20-adr-0004-claims.md),
    `[DRV-084]`) is cited by its
    exact revision and the date read; the retrieval URL and any reuse
    statement obtained from its editor or registrar are recorded. Its
    section "Historical Implementation Notes" contains fragments of
    another implementation's code: it is excluded by name. That section is never
    read, never put in a model's prompt, and never cited. Every
    specification that cites the draft says so in its Sources section.
13. **Mailing-list archives:** attributable public prose only. A post
    that mixes prose and a patch is read through a separately available
    prose-only copy, or skipped. The message is cited, and any claim used
    as a protocol requirement is corroborated by a specification or a
    reproducible observation.
14. **Every wire fact takes one of ADR 0004 N31's two routes** (point 1,
    Firm): an allowlisted specification passage, or an independently
    generated black-box fixture (rule 4), recorded with its edition and
    section, or its fixture provenance.
    - An allowlisted passage is a section of a registered edition that
      the register's "Allowlisted passages" column lists.
    - A source under rules 3 and 10 to 13 (a specification written from
      source, an older AFS document, a document kept in another
      implementation's repository, the community Rx draft, a mailing-list
      post) is not enough on its own. It is a lead: the fact it gives is
      labelled UNVERIFIED, and nothing is coded from it, until an
      allowlisted passage or such a fixture confirms it.
    - Implementation history, interface-definition files, generated
      definitions, and live-cell captures holding credentials or private
      data are never a route (N31, point 2), except the registered
      operating-system interface headers, and the manifests published
      with them, of rule 3, E63's excluded (ADR 0007, decision 3), whose
      allowlisted passages are allowlisted passages under this rule.

## Labelling claims

Every numbered point is labelled, so a reader can tell a fact from a
choice without asking.

1. **A fact about a peer, a standard or a platform** ends with a tag
   naming its source row and section, and its verdict:
   `[X1 §4.10: CONFIRMED]`.
   - CONFIRMED: the cited section of the registered edition states it,
     and the register allowlists that section (Sources, rule 14); or an
     independently generated black-box fixture shows it.
   - UNVERIFIED: no reachable source settles it yet. Nothing is coded
     from it (ADR 0004, C6, point 4, and N31, point 3).
   - OBSERVED: an observation in the specification's "Observed behaviour"
     section shows it, in the cases recorded there.
2. **A decision** ends with the ADR id and point, and whether it is firm
   or working: `[ADR 0004 C6.1: Firm]`.
3. **IronAFS's own choice,** where no ADR decides and no source applies,
   ends with `[OWN]`, and the point or its paragraph gives the reason.
4. **Evidence labels** from [docs/workflow.md](../workflow.md) §3c are
   used where a claim is about work rather than about the protocol:
   EXECUTED, INSPECTED, PROPOSED, MISSING or NOT INSPECTED. A requirement
   resting on a MISSING fact is marked, and the code for it does not merge
   until the fact is found or the requirement is removed.

## Register of editions

Every edition of an outside document that a specification cites is
registered here before a specification uses it. ADR 0004, N31, point 3,
requires this for older published AFS documents; IronAFS registers every
cited edition, so one table answers "which text did we read". A
specification's Sources table names the register id.

- **Document and edition:** title, author or editor, number, revision and
  date.
- **Origin:** where the copy was obtained. For an older AFS document, how
  its provenance is independent of every implementation's repository
  (rule 10).
- **Retrieved:** the date the copy was read.
- **Licence status:** what reuse of its text is allowed, or "none
  assumed". This sets whether a specification may quote it (rule 6).
- **Updates checked:** errata, updates and obsoleting documents, with the
  date they were checked.
- **Corroboration:** for an older AFS document, the independent source or
  observation that corroborates each load-bearing fact, or "none yet".
- **Allowlisted passages:** the sections a wire fact may be taken from
  (Sources, rule 14), and any section excluded by name.
- **Cited by:** the specifications that cite it.

A new edition of a document gets a new row. A row stays while any
specification cites it.

| Id | Document and edition | Origin | Retrieved | Licence status | Updates checked | Corroboration | Allowlisted passages | Cited by |
|---|---|---|---|---|---|---|---|---|
| E1 | RFC 4506, "XDR: External Data Representation Standard", M. Eisler (ed.), May 2006; STD 67, Internet Standard; obsoletes RFC 1832 | RFC Editor, <https://www.rfc-editor.org/rfc/rfc4506.txt>, DOI 10.17487/RFC4506 | 2026-11-20 | © The Internet Society (2006), under BCP 78. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). Its examples' schemas, values and byte tables are not reused; a specification's vectors are its own. | 2026-11-20: updated by none, obsoleted by none. Errata 76 (held, editorial), 6382 and 7101 (reported): all concern the description language or typing errors; none changes an encoding rule. | Not an AFS document. Which AFS fields use which XDR type is corroborated in each protocol specification. | §§2 to 6 and §8; §7 as a cross-check of method only | [xdr.md](xdr.md) |
| E2 | The Rust standard library documentation for `std::vec::Vec` and `std::boxed::Box`, Rust 1.100.0 (the workspace's pinned toolchain) | The Rust project, <https://doc.rust-lang.org/1.100.0/std/vec/struct.Vec.html> and <https://doc.rust-lang.org/1.100.0/std/boxed/struct.Box.html>; the same text ships with the toolchain's `rust-src` component | 2026-11-20 | MIT OR Apache-2.0. Cited for facts only, and not quoted. | 2026-11-20: read for the pinned release; 2026-11-21: `Vec::into_boxed_slice` and `Box`'s conversion from a `Vec<T>` read for the same release; a toolchain bump re-checks the cited sections. | Not an AFS document, and not a source of wire facts. | `Vec`'s "Guarantees" section, `Vec::capacity`, `Vec::try_reserve_exact` and `Vec::into_boxed_slice`, and `Box`'s conversion from a `Vec<T>` into a `Box<[T; N]>`, for facts about allocation behaviour only | [xdr.md](xdr.md) |
| E3 | T. Keiser, "AFS-3 Directory Object Type Definition", Internet-Draft draft-keiser-afs3-directory-object-00, 23 April 2012; individual submission, Informational, expired 25 October 2012 | IETF Internet-Draft archive, <https://www.ietf.org/archive/id/draft-keiser-afs3-directory-object-00.txt> (SHA-256 of the text read: `93fee4f06561e815940bdebd55107e289b46d808153c00b3585f09db71de9582`); record <https://datatracker.ietf.org/doc/draft-keiser-afs3-directory-object/>. Published through the IETF, not obtained from any implementation's repository. | 2026-11-21 | © 2012 IETF Trust and the authors, under BCP 78 and the IETF Trust Legal Provisions. No licence for reuse of its prose or figures is assumed: cited for facts only, and not quoted (rule 6). Its Appendix B is a code component; nothing is taken from it. | 2026-11-21: -00 is the only revision; no replacement, no working-group adoption (datatracker). The AFS-3 standardisation group's draft list shows its comment period as pending, with no target date (<https://afs3-stds.central.org/drafts.html>). | None yet. Not self-consistent on the name hash (directory-format.md, section 13, Q5), and differs from E4 on the name octets one record holds (Q7). Treated under rule 10's discipline: every load-bearing fact is UNVERIFIED until a black-box fixture confirms it. | None: a lead only (rule 14), pending corroboration and the owner's decision (directory-format.md, section 13, Q11). Appendix B ("C Implementation of Directory Hash Function") is excluded by name: it is code, it is never read for a specification, never put in a model's prompt, and never cited. Appendix A (a worked example) is never reused as a vector. | [directory-format.md](directory-format.md) |
| E4 | OpenAFS, `fileserver(8)` reference page, section "Cautions", as served on the retrieval date (the page carries no release number) | <https://docs.openafs.org/Reference/8/fileserver.html> (SHA-256 of the page read: `61a499c142408fcd58309250b001443d1003918beb2c7858d3fee530b86804f1`). Published documentation built from an implementation's repository: assessed under rule 11; its prose is readable without opening source, headers or interface definitions. | 2026-11-21 | The page states © IBM Corporation 2000, under the IBM Public License 1.0. Cited for facts only, and not quoted (rule 6). | 2026-11-21: the current page only; earlier editions not compared. | Not an independent source for E3's layout. Its 15-octet first-record figure is a lead; its entry count is consistent with E3's page limits, which corroborates neither. | None: a lead only (rules 11 and 14) | [directory-format.md](directory-format.md) |
| E5 | "Rx protocol specification draft", Nickolai Zeldovich, updated by Jeffrey Altman, dated 24 July 2026 (no revision number; no section numbers, so it is cited by heading) | AFS Assigned Numbers Registry, <https://registrar.central.org/rx-spec.txt>; claim record row `[DRV-084]`. No reuse statement has been obtained from its editor or registrar. Read only as a copy with the section "Historical Implementation Notes" removed mechanically before reading (rule 12) | 2026-11-20 (copy retrieved); 2026-11-21 (read for [rx.md](rx.md); a copy retrieved again and excerpted the same way, whose "Introduction" and "RPC Layer" were read for [callbacks.md](callbacks.md)) | No licence notice: cited for facts only, and not quoted in a specification (rule 6) | 2026-11-21: the copy read is the revision the claim record names; no later revision was looked for, because this edition's readers do not fetch the draft; the next revision is registered as a new row | Not an older AFS document (rule 10 does not apply). Every fact taken from it is a lead under rule 14 and stays UNVERIFIED until an independently generated black-box fixture confirms it | None: the draft is a lead (rules 12 and 14), so no passage is allowlisted. Sections read: "Introduction", "Protocol Overview", "Rx Connections", "Packet Types", "Call Layer", "Debugging", "Jumbograms", "RPC Layer", "Packet Formats and Protocol Constants". **Excluded by name: "Historical Implementation Notes"**, never read or cited; also not used: the references in "Debugging" and "References" to another implementation's files and structures | [callbacks.md](callbacks.md), [rx.md](rx.md), [vl-fs-read.md](vl-fs-read.md) |
| E6 | RFC 4291, "IP Version 6 Addressing Architecture", R. Hinden and S. Deering, February 2006; Draft Standard; obsoletes RFC 3513 | RFC Editor, <https://www.rfc-editor.org/rfc/rfc4291.txt>, DOI 10.17487/RFC4291 | 2026-11-21; §2.2 read 2026-11-23 for [config-schema.md](config-schema.md) | © The Internet Society (2006), under BCP 78. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6) | 2026-11-21, rechecked 2026-11-23: obsoleted by none; updated by RFC 5952, 6052, 7136, 7346, 7371 and 8064 (text form, translation prefixes, interface identifiers and multicast scopes and flags; §2.4 and §2.5.5 unchanged). Errata 3480 (verified, §2.7, interface-local multicast), 6848 (verified, appendix A), 5716 and 8373 (reported, §2.5 and §2.5.6 wording), 1627 (held, editorial, §2.7): none changes the address blocks cited. Erratum 6596 (held, technical, §2.2) would stop `::` standing for one leading or trailing zero piece; RFC 5952 (E59), section 4, requires a reader to accept every form RFC 4291 allows, so [config-schema.md](config-schema.md) reads §2.2 as published and says so | Not an AFS document | §2.2, §2.4, §2.5.5.1, §2.5.5.2 | [rx.md](rx.md), [dns-client.md](dns-client.md), [config-schema.md](config-schema.md) |
| E7 | AFS Assigned Numbers Registry: the procedure-number tables `rx/VL.txt`, `rx/RXAFS.txt` and `rx/RXAFSCB.txt` (each last modified 2023-06-15), the Rx service list `rxservice.txt`, the error tables `errors.html` (last modified 2024-03-16) and `et/VL.html`, and the fileserver and client capability lists `cap/viced.txt` and `cap/client.txt` (both last modified 2011-04-27), as served on the retrieval date | <https://registrar.central.org/> (SHA-256 of the pages read: `rx/VL.txt` `043ee8df87732beb6e8f2ab85c5e951feca9296c1a545d7fed3d67afc2e84729`; `rx/RXAFS.txt` `08f694b5f64c847aef6447284bf24541bbf5e2b958cd9562cbf9f977029885f2`; `rx/RXAFSCB.txt` `0bb37f14b9e5c6aa7d46fef3e1694804e6206b3424d0f90e143341be11f82f0f`; `rxservice.txt` `4dba1763f39362e49c07f0746ccf538946fa79edbd755461c2b746bcbbede707`; `errors.html` `adba06dbff02f7f8e8355c9f5a96bd6e05fbf555bf8c5e8704ed62b3763cf9a1`; `et/VL.html` `de386652fe7cba038d171060dabab26b78cf07f56c14ca55a0ccfe65b0d10221`; `cap/viced.txt` `06a4ffd6eac5d9b00d18f225c814de62b11c65c630594e6da326491a9c2c80c7`; `cap/client.txt` `8442d5c4314eb9a7b9b5d71fd5022fa000469dbd01881daf22220c730f805bc3`). A registry kept by the AFS registrar, not an implementation's repository; claim record rows `[DES-011]`, `[DES-055]` and `[ADR-046]` cite it. Some table rows name an implementation's change history as their source; those rows are not used | 2026-11-21 | No licence notice: cited for facts only, and not quoted (rule 6) | 2026-11-21: the pages as served; the registry keeps no editions, so a later change is registered as a new row | Not an older AFS document. The numbers used are corroborated only by the stage C captures, pending ([vl-fs-read.md](vl-fs-read.md), section 13, Q1 and Q10); the numbers and codes [callbacks.md](callbacks.md) uses, only by the observation lab's stage B captures and the test cell, pending ([callbacks.md](callbacks.md), section 13, Q1 and Q2); the number [keepalive-and-server-time.md](keepalive-and-server-time.md) uses (153), only by the observation lab's captures, pending ([keepalive-and-server-time.md](keepalive-and-server-time.md), section 13, Q1) | None yet: allowlisting the procedure and error numbers is the owner's decision ([vl-fs-read.md](vl-fs-read.md), section 13, Q2; [callbacks.md](callbacks.md), section 13, Q3; allowlisting the `rx/RXAFS.txt` "Code" column, [keepalive-and-server-time.md](keepalive-and-server-time.md), section 13, Q2). Rows whose source column names an implementation's change history are never allowlisted | [callbacks.md](callbacks.md), [keepalive-and-server-time.md](keepalive-and-server-time.md), [vl-fs-read.md](vl-fs-read.md) |
| E8 | T. Keiser and A. Deason (ed.), "AFS-3 Rx RPC XDR Primitive Type Definitions", Internet-Draft draft-keiser-afs3-xdr-primitive-types-01, 10 September 2012; Informational, expired 14 March 2013 | IETF Internet-Draft archive, <https://www.ietf.org/archive/id/draft-keiser-afs3-xdr-primitive-types-01.txt> (SHA-256 of the text read: `f7d3f8c0252933ae02512742c951515191a719914b4c3f99d9c6c9e33b5201bd`). Published through the IETF, not obtained from any implementation's repository | 2026-11-21 | © 2012 IETF Trust and the authors, under BCP 78 and the IETF Trust Legal Provisions. No licence for reuse of its prose or figures is assumed: cited for facts only, and not quoted (rule 6). The C structure shown in §4 carries a notice under the IBM Public License 1.0: it is excluded by name, and nothing is taken from it | 2026-11-21: -01 is the latest revision (datatracker); listed as "comment period pending" by the AFS-3 standardisation group | None yet; the UUID encoding is a lead for [vl-fs-read.md](vl-fs-read.md), section 13, Q8 | None: an expired individual draft is a lead only (rule 14), as row E5's reasoning and the directory format's question on its draft. Sections read: 1 to 4 and Appendix A. **Excluded by name:** the C structure in §4 | [vl-fs-read.md](vl-fs-read.md) |
| E9 | T. Keiser et al., "AFS-3 Protocol Capabilities Query Mechanism", Internet-Draft draft-keiser-afs3-capabilities-00, September 2012; expired 14 March 2013 | IETF Internet-Draft archive, <https://www.ietf.org/archive/id/draft-keiser-afs3-capabilities-00.txt> (SHA-256 of the text read: `d67d7162df9db6ed594eff6b6bed423b3c4f4addbe2a90cfce6ce5a26e786b0b`). Published through the IETF | 2026-11-21 | © 2012 IETF Trust and the authors, under BCP 78. Cited for facts only, and not quoted (rule 6) | 2026-11-21: -00 is the only revision (datatracker); the AFS-3 standardisation group's draft list shows its comment period as pending (<https://afs3-stds.central.org/drafts.html>) | None. The draft says it records interfaces as one implementation built them, so its facts are leads under rule 3's spirit, never corroboration of the registry | None: a lead only (rule 14). Prose read and used: §1 to §4 for [vl-fs-read.md](vl-fs-read.md), §1 to §10 for [callbacks.md](callbacks.md), and §4, §4.1, §5, §5.1, §6, §6.1 and §10 for [keepalive-and-server-time.md](keepalive-and-server-time.md). **Excluded by name: Appendices A, B and C.** The draft states that A and B are excerpts of an implementation's interface definitions under the IBM Public License; all three hold sample interface definitions, none was opened for [callbacks.md](callbacks.md) or [keepalive-and-server-time.md](keepalive-and-server-time.md), and nothing is taken from them | [callbacks.md](callbacks.md), [keepalive-and-server-time.md](keepalive-and-server-time.md), [vl-fs-read.md](vl-fs-read.md) |
| E10 | OpenAFS reference pages `fs_setacl(1)`, `vos_create(1)`, `vos_examine(1)`, `vos_restore(1)`, `vos_release(1)`, `vos_move(1)`, `vos_backup(1)`, `afsd(8)` and `fs_checkservers(1)`, as served on the retrieval date (the pages carry no release number) | <https://docs.openafs.org/Reference/1/fs_setacl.html>, <https://docs.openafs.org/Reference/1/vos_create.html>, <https://docs.openafs.org/Reference/1/vos_examine.html>, <https://docs.openafs.org/Reference/1/vos_restore.html>, <https://docs.openafs.org/Reference/1/vos_release.html>, <https://docs.openafs.org/Reference/1/vos_move.html>, <https://docs.openafs.org/Reference/1/vos_backup.html>, <https://docs.openafs.org/Reference/8/afsd.html>, <https://docs.openafs.org/Reference/1/fs_checkservers.html> (SHA-256 of the pages read: `af262786da852ff0f59305b00032995ba7a3403f94740cabf8e8e1c03e7aeef9`, `b050337acea297b5eed1227598727acd6643728149e1a5eea5d517542b9da024`, `c7d4588a6a41a19a9be1a0b9d74a2f1f5efc1176a43518f15968aa812562dae8`, `0853099c98c4f207aff610918c7a8140a12cb6435185bec393edfffb53ca8c8f`, `5ac1ff7fd64bfb4aae8d7f4c694c3b43e7436519c3f552d573ee968a083b0749`, `77f1a9b6739c99d33511626f3224a2448432700c74e0ad8a126dea2b21d31eca`, `b250a24f2dc5eb80e925b6bc03542822acdd9838919171b6f4cae72e7e5b8d6e`, `3ca1aebe7eee0d4cfeb0f8888c8c7cdc37e67f2b9c52c11c88bcc1963bde686d`, `b767fc54b63b8d5aa0ed1e22b20c6a2fe5039c249474858297ab987d6efaa0b9`). Published documentation built from an implementation's repository: assessed under rule 11; the prose is readable without opening source, headers or interface definitions | 2026-11-21 | The pages state they are covered by the IBM Public License 1.0. Cited for facts only, and not quoted (rule 6) | 2026-11-21: the current pages only | Behaviour leads: claim record rows `[DES-052]` and `[ADR-008]` cite pages of the same set. Each load-bearing fact waits on [vl-fs-read.md](vl-fs-read.md), section 13, Q7 and Q8; the `vos_create(1)` and `vos_examine(1)` facts [volume-incarnation.md](volume-incarnation.md) uses also wait on its section 13, Q1 and Q9. The `vos_restore(1)`, `vos_release(1)`, `vos_move(1)` and `vos_backup(1)` pages are behaviour leads only. On the creation date a restore sets, `vos_restore(1)`'s description agrees with row E11's page "Dumping and Restoring Volumes" (the restore time), and its `-creation` option lets the administrator keep the dump's date or the old volume's instead. [volume-incarnation.md](volume-incarnation.md), 5.7, point 3, relies on that option's existence (it is what rules the creation date out as a discriminator), not on which date a restore keeps. Each load-bearing fact waits on that specification's section 13, Q1 and Q9. The `afsd(8)` and `fs_checkservers(1)` facts [keepalive-and-server-time.md](keepalive-and-server-time.md) uses are leads under rule 14, never corroboration of a wire fact: they describe one client's behaviour (its probes of fileservers, a fileserver's probes of it, its optional clock setting from a fileserver, and firewall advice), which IronAFS does not copy | None: a lead only (rules 11 and 14). Used: `fs_setacl(1)` on the `-acl` option and "DROPBOXES"; `vos_create(1)` on the name length, and on the `-id` option and the ids it allocates; `vos_examine(1)` "OUTPUT"; `vos_restore(1)`, `vos_release(1)`, `vos_move(1)` and `vos_backup(1)`: "DESCRIPTION" and "OPTIONS" of each page; `afsd(8)`: "DESCRIPTION" from the `-settime` paragraph to the end of the daemon list, "CAUTIONS", and the `-nosettime` and `-settime` options; `fs_checkservers(1)` whole | [keepalive-and-server-time.md](keepalive-and-server-time.md), [vl-fs-read.md](vl-fs-read.md), [volume-incarnation.md](volume-incarnation.md) |
| E11 | OpenAFS Administration Guide (from the IBM AFS Administration Guide, revision 3.6, first IBM edition April 2000), pages "How AFS Interprets the UNIX Mode Bits" (HDRWQ580), "About Volumes" (HDRWQ177) and "Dumping and Restoring Volumes" (HDRWQ240), as served on the retrieval date | <https://docs.openafs.org/AdminGuide/HDRWQ580.html>, <https://docs.openafs.org/AdminGuide/HDRWQ177.html>, <https://docs.openafs.org/AdminGuide/HDRWQ240.html> (SHA-256 of the pages read: `9be64bce29798a89952366c02fd0acd37055e168704ae4a60c1efe96a46cb78b`, `394b8157900fc5d583bd0ec4ba653277654f2909b3462bf2d9aa89febf0d5565`, `3266b61e13c5aaba9a1ccf697d37623b99994e5b57923e7ca3a54ed3b544fc05`). Published documentation; assessed under rule 11 as row E10 | 2026-11-21 | The guide's front page states © 2000 IBM Corporation, all rights reserved, and names no licence. No reuse of its text is assumed: cited for facts only, and not quoted (rule 6) | 2026-11-21: the current pages only | Claim record rows `[ADR-017]` and `[ADR-008]` cite these pages. The mode rule waits on [vl-fs-read.md](vl-fs-read.md), section 13, Q7. The page "Dumping and Restoring Volumes" is a behaviour lead only; see row E10 on the creation date. Waits on [volume-incarnation.md](volume-incarnation.md), section 13, Q1 and Q9 | None: a lead only (rules 11 and 14). Used for [volume-incarnation.md](volume-incarnation.md): the section "About Restoring Volumes" of HDRWQ240 | [vl-fs-read.md](vl-fs-read.md), [volume-incarnation.md](volume-incarnation.md) |
| E12 | OpenAFS 1.8.1 release notes (RELNOTES-1.8.1) | <https://www.openafs.org/dl/openafs/1.8.1/RELNOTES-1.8.1> (SHA-256 of the file read: `1f82b3e11b9f1906037e43c4d59a0ab1070a6df8525913eae71a6ed1902c1998`). A release's published notes, not source; claim record row `[DES-076]` cites it | 2026-11-21 | No licence notice in the file: cited for facts only, and not quoted (rule 6) | 2026-11-21: this release's notes only | Not corroboration of any layout: it records only that one release corrected the inline bulk status reply in error cases | None: a lead only (rule 14) | [vl-fs-read.md](vl-fs-read.md) |
| E13 | RFC 1035, "Domain names - implementation and specification", P. Mockapetris, November 1987; STD 13, Internet Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc1035.txt>, DOI 10.17487/RFC1035 | 2026-11-21 | The text carries no copyright notice. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by 29 RFCs (RFC Editor metadata), of which RFC 2181, 2308, 4343, 7766 and 9619 are registered here (E15, E16, E20, E27, E29) and the rest concern zone transfer, update, notify, DNSSEC, IQUERY or the master file, none used. Errata: 2130 (verified, technical) makes §3.2.1's TTL unsigned, as §4.1.3 already says and E15 §8 settles; 8101 (held) adds an example to §4.1.2; 1813, 3421, 5626 (held, technical) concern the master file; the rest are editorial. | Not an AFS document. | §2.3.2, §2.3.4, §3.1, §3.2.4, §3.3.1, §3.3.13, §3.4.1, §4.1 to §4.1.4, §4.2, §4.2.1, §4.2.2 | [dns-client.md](dns-client.md) |
| E14 | RFC 1183, "New DNS RR Definitions", C. Everhart, L. Mamakos, R. Ullmann, P. Mockapetris (ed.), October 1990; Experimental | RFC Editor, <https://www.rfc-editor.org/rfc/rfc1183.txt>, DOI 10.17487/RFC1183 | 2026-11-21 | No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 5395, 5864, 6195 and 6895 (RFC 5864 is E22; the others are IANA procedures). Erratum 1478 (held, editorial, §2, not used). | Defines the AFSDB record. Its AFS meaning is corroborated by E22 §5 and claim record row `[DES-008]`. | §1 only | [dns-client.md](dns-client.md) |
| E15 | RFC 2181, "Clarifications to the DNS Specification", R. Elz, R. Bush, July 1997; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc2181.txt>, DOI 10.17487/RFC2181 | 2026-11-21 | The text carries no copyright notice. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 2535, 4033 to 4035 (DNSSEC), 4343 (E20), 5452 (E21) and 8767 (serving stale data, not used). Erratum 6446 rejected. | Not an AFS document. | §5.2, §8, §9, §11 | [dns-client.md](dns-client.md) |
| E16 | RFC 2308, "Negative Caching of DNS Queries (DNS NCACHE)", M. Andrews, March 1998; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc2308.txt>, DOI 10.17487/RFC2308 | 2026-11-21 | © The Internet Society (1998), under BCP 78. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 4033 to 4035 (DNSSEC), 6604, 8020, 8499 and 9499 (terminology) and 9520 (E35). Errata 461 and 4489 (verified) and 4627, 4628, 4632, 4983 (held) are editorial. | Not an AFS document. | §2.1, §2.2, §2.2.1, §3, §5, §7.2 | [dns-client.md](dns-client.md) |
| E17 | RFC 2782, "A DNS RR for specifying the location of services (DNS SRV)", A. Gulbrandsen, P. Vixie, L. Esibov, February 2000; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc2782.txt>, DOI 10.17487/RFC2782 | 2026-11-21 | © The Internet Society (2000), under BCP 78. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 6335 and 8553 (service-name and underscore registries; no change to the record). Errata 6600 (verified, editorial) and 8120 (held, technical) are in the fictional example, not used; 2984 rejected. | Not an AFS document. Its use for AFS is RFC 5864 (E22); claim record row `[DES-009]`. | the sections "The format of the SRV RR" and "Usage rules" | [dns-client.md](dns-client.md) |
| E18 | RFC 3596, "DNS Extensions to Support IP Version 6", S. Thomson, C. Huitema, V. Ksinant, M. Souissi, October 2003; Internet Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc3596.txt>, DOI 10.17487/RFC3596 | 2026-11-21 | © The Internet Society (2003), under BCP 78. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none; no errata. | Not an AFS document. | §2.1, §2.2 | [dns-client.md](dns-client.md) |
| E19 | RFC 3597, "Handling of Unknown DNS Resource Record (RR) Types", A. Gustafsson, September 2003; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc3597.txt>, DOI 10.17487/RFC3597 | 2026-11-21 | © The Internet Society (2003), under BCP 78. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 4033 to 4035, 5395, 6195 and 6895 (DNSSEC and IANA procedures; §4 unchanged). | Not an AFS document. | §4 | [dns-client.md](dns-client.md) |
| E20 | RFC 4343, "Domain Name System (DNS) Case Insensitivity Clarification", D. Eastlake 3rd, January 2006; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc4343.txt>, DOI 10.17487/RFC4343 | 2026-11-21 | © The Internet Society (2006), under BCP 78. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 5890 (internationalised names, not used). | Not an AFS document. | §3, §4 | [dns-client.md](dns-client.md) |
| E21 | RFC 5452, "Measures for Making DNS More Resilient against Forged Answers", A. Hubert, R. van Mook, January 2009; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc5452.txt>, DOI 10.17487/RFC5452 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2009), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none; no errata. | Not an AFS document. | §3, §5, §6, §9.1 to §9.3 | [dns-client.md](dns-client.md) |
| E22 | RFC 5864, "DNS SRV Resource Records for AFS", R. Allbery, April 2010; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc5864.txt>, DOI 10.17487/RFC5864 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2010), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 8553 (underscore registry). Errata: 2260 (verified, editorial, §4, wording only); 2767 (held, technical) corrects the §6 example, not used. | A published standard; claim record rows `[DES-008]` and `[DES-010]`. | §2, §4, §4.1, §5, §7 | [dns-client.md](dns-client.md) |
| E23 | RFC 6761, "Special-Use Domain Names", S. Cheshire, M. Krochmal, February 2013; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc6761.txt>, DOI 10.17487/RFC6761 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2013), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none. | Not an AFS document. | §6.2 | [dns-client.md](dns-client.md) |
| E24 | RFC 6840, "Clarifications and Implementation Notes for DNS Security (DNSSEC)", S. Weiler (ed.), D. Blacka (ed.), February 2013; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc6840.txt>, DOI 10.17487/RFC6840 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2013), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 8749 (DLV, not used). | Not an AFS document. | §5.7, §5.8 | [dns-client.md](dns-client.md) |
| E25 | RFC 6891, "Extension Mechanisms for DNS (EDNS(0))", J. Damas, M. Graff, P. Vixie, April 2013; STD 75, Internet Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc6891.txt>, DOI 10.17487/RFC6891 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2013), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none. Errata: 3604 (verified, editorial); 8348 (held, technical) renames the CLASS field of §6.1.2 to the sender's payload size, which this register's citing specification follows; 6982 rejected. | Not an AFS document. | §6.1.1 to §6.1.4, §6.2.2, §6.2.3, §6.2.5, §7, §9 | [dns-client.md](dns-client.md) |
| E26 | RFC 6895, "Domain Name System (DNS) IANA Considerations", D. Eastlake 3rd, April 2013; BCP 42 | RFC Editor, <https://www.rfc-editor.org/rfc/rfc6895.txt>, DOI 10.17487/RFC6895 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2013), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none. | Not an AFS document. | §2, §2.1, §2.2 | [dns-client.md](dns-client.md) |
| E27 | RFC 7766, "DNS Transport over TCP - Implementation Requirements", J. Dickinson, S. Dickinson, R. Bellis, A. Mankin, D. Wessels, March 2016; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc7766.txt>, DOI 10.17487/RFC7766 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2016), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 8490 and 9103 (stateful operations and zone transfer over TLS, not used); no errata. | Not an AFS document. | §5, §6.2.1, §6.2.3, §7, §8 | [dns-client.md](dns-client.md) |
| E28 | RFC 8200, "Internet Protocol, Version 6 (IPv6) Specification", S. Deering, R. Hinden, July 2017; STD 86, Internet Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc8200.txt>, DOI 10.17487/RFC8200 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2017), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 9673 (hop-by-hop options; §5 unchanged). | Not an AFS document. | §5 | [dns-client.md](dns-client.md) |
| E29 | RFC 9619, "In the DNS, QDCOUNT Is (Usually) One", R. Bellis, J. Abley, July 2024; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc9619.txt>, DOI 10.17487/RFC9619 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2024), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none. | Not an AFS document. | §4 | [dns-client.md](dns-client.md) |
| E30 | RFC 9715, "IP Fragmentation Avoidance in DNS over UDP", K. Fujiwara, P. Vixie, January 2025; Informational | RFC Editor, <https://www.rfc-editor.org/rfc/rfc9715.txt>, DOI 10.17487/RFC9715 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2025), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none; no errata. | Not an AFS document. | §3.2, §5 | [dns-client.md](dns-client.md) |
| E31 | "Use of Bit 0x20 in DNS Labels to Improve Transaction Identity", P. Vixie, D. Dagon, draft-vixie-dnsext-dns0x20-00, March 2008; an Internet-Draft, expired September 2008 | IETF archive, <https://www.ietf.org/archive/id/draft-vixie-dnsext-dns0x20-00.txt> | 2026-11-21 | © The IETF Trust (2008). No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: no later revision and no RFC found; it is a work in progress and is cited only for the method, never as a requirement on peers. | Not an AFS document. Whether a given resolver keeps letter case is an observation (the citing specification's 12.1). | §5.1, §5.4, §5.5, §6.3 | [dns-client.md](dns-client.md) |
| E32 | resolv.conf(5), Linux man-pages project, release 6.19, page dated 2026-08-22 | man7.org, <https://man7.org/linux/man-pages/man5/resolv.conf.5.html> (rendered 2026-09-09 from the man-pages 6.19 tarball) | 2026-11-21 | No licence for reuse of its text is assumed: cited for facts only, and not quoted. | 2026-11-21: read for this release; a new man-pages release re-checks the cited parts. | Not an AFS document, and not a source of wire facts: it documents the resolver configuration file's format. | DESCRIPTION, the `nameserver`, `search` and `options` entries, the comment and line rules, SYNOPSIS | [dns-client.md](dns-client.md) |
| E33 | systemd-resolved.service(8), systemd 262 | freedesktop.org, <https://www.freedesktop.org/software/systemd/man/latest/systemd-resolved.service.html> | 2026-11-21 | No licence for reuse of its text is assumed: cited for facts only, and not quoted. | 2026-11-21: the "latest" page, for systemd 262; a supported release's own page is checked by the observation of the citing specification's 12.1. | Not an AFS document. Claim record row `[DES-002]`. | the description of the stub listener, and "/etc/resolv.conf" (the four modes) | [dns-client.md](dns-client.md) |
| E34 | NetworkManager.conf(5), NetworkManager 1.58.0 | networkmanager.dev, <https://networkmanager.dev/docs/api/latest/NetworkManager.conf.html> | 2026-11-21 | No licence for reuse of its text is assumed: cited for facts only, and not quoted. | 2026-11-21: the "latest" page, for 1.58.0. Red Hat's own dnsconfd page (claim record row `[DES-007]`) refused the request on 2026-11-21. | Not an AFS document. | the `dns` key of the `[main]` section (its `dnsmasq`, `systemd-resolved` and `dnsconfd` values and the note on caching local name servers) | [dns-client.md](dns-client.md) |
| E35 | RFC 9520, "Negative Caching of DNS Resolution Failures", D. Wessels, W. Carroll, M. Thomas, December 2023; Proposed Standard | RFC Editor, <https://www.rfc-editor.org/rfc/rfc9520.txt>, DOI 10.17487/RFC9520 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2023), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none. | Not an AFS document. | §3.1, §3.2 | [dns-client.md](dns-client.md) |
| E36 | RFC 6890, "Special-Purpose IP Address Registries", M. Cotton, L. Vegoda, R. Bonica (ed.), B. Haberman, April 2013; BCP 153; obsoletes RFC 4773, 5156, 5735 and 5736 | RFC Editor, <https://www.rfc-editor.org/rfc/rfc6890.txt>, DOI 10.17487/RFC6890 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2013), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by RFC 8190, which renames "Global" and changes the limited broadcast block's "Reserved-by-Protocol" and the TEREDO row; no "Destination" value cited here changes. Errata 6404 (verified) splits 0.0.0.0/8 into "this network" and 0.0.0.0/32, both still not a destination; 3921 (verified) is the TEREDO row; 6881 and 6882 (verified, editorial). | Not an AFS document. | §2.2.2 and §2.2.3: the rows for 0.0.0.0/8, 127.0.0.0/8, 169.254.0.0/16, 240.0.0.0/4, 255.255.255.255/32 and ::ffff:0:0/96 | [dns-client.md](dns-client.md) |
| E37 | RFC 5771, "IANA Guidelines for IPv4 Multicast Address Assignments", M. Cotton, L. Vegoda, D. Meyer, March 2010; BCP 51 | RFC Editor, <https://www.rfc-editor.org/rfc/rfc5771.txt>, DOI 10.17487/RFC5771 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2010), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | 2026-11-21: obsoleted by none; updated by none. Errata 2733 and 2734 (held, editorial) concern reference names. | Not an AFS document. | §3, the table of the IPv4 multicast space (224.0.0.0 to 239.255.255.255) | [dns-client.md](dns-client.md) |
| E38 | nextest documentation, "Machine-readable output: test lists" (current, unversioned page) | The nextest project, <https://nexte.st/docs/machine-readable/list/> | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: the page says a JSON schema for the list is planned and not yet published; re-read when the workspace's pinned nextest version changes. | Not an AFS document, and not a source of wire facts. | The whole page, for facts about the list's command and fields only | [testing.md](testing.md) |
| E39 | The rustc book, "Instrumentation-based Code Coverage", Rust 1.100.0 (the workspace's pinned toolchain) | The Rust project, <https://doc.rust-lang.org/1.100.0/rustc/instrument-coverage.html> | 2026-11-21 | MIT OR Apache-2.0. Cited for facts only, and not quoted. | 2026-11-21: read for the pinned release; a toolchain bump re-checks it. | Not an AFS document, and not a source of wire facts. | The statistics a report gives, and the profiler runtime and LLVM tools it needs | [testing.md](testing.md) |
| E40 | cargo-llvm-cov 0.9.1: its README at the tag `v0.9.1` and its release page | The cargo-llvm-cov project, <https://github.com/taiki-e/cargo-llvm-cov/blob/v0.9.1/README.md>, <https://github.com/taiki-e/cargo-llvm-cov/releases/tag/v0.9.1> | 2026-11-21 | Apache-2.0 OR MIT, as the project states. Cited for facts only, and not quoted. | 2026-11-21: the README read is the one at the pinned release's tag. | Not an AFS document, and not a source of wire facts. | JSON export; running tests through nextest; the default report exclusions; excluding files by a file-name pattern; branch and doc-test coverage needing a nightly compiler; prebuilt binaries | [testing.md](testing.md) |
| E41 | cargo-mutants user guide, pages "nextest", "Sharding", "mutants.out", "Filtering functions and mutants" and "Hangs and timeouts" (current, unversioned pages) | The cargo-mutants project, <https://mutants.rs/nextest.html>, <https://mutants.rs/shards.html>, <https://mutants.rs/mutants-out.html>, <https://mutants.rs/filter_mutants.html>, <https://mutants.rs/timeouts.html> | 2026-11-21 | None assumed for the guide: cited for facts only, and not quoted. The tool is MIT-licensed, as its repository states. | 2026-11-21: the issue that pins the tool re-reads the pages for the pinned version. | Not an AFS document, and not a source of wire facts. | Selecting nextest; `--shard`, and its use with `--in-diff`; the four outcome files; name filters in the configuration file; what happens to a mutant whose tests time out | [testing.md](testing.md) |
| E42 | GitHub Docs, "Events that trigger workflows" (current page) | GitHub, <https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows> | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: a current page; re-read by the issue that builds the scheduled workflows. | Not an AFS document, and not a source of wire facts. | The `schedule` section | [testing.md](testing.md) |
| E43 | GitHub Docs, "Dependency caching reference" (current page) | GitHub, <https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching> | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: a current page; re-read by the issue that builds the scheduled workflows. | Not an AFS document, and not a source of wire facts. | Restrictions for accessing a cache, including the caches a pull request's run can restore | [testing.md](testing.md) |
| E44 | LLVM documentation, "libFuzzer – a library for coverage-guided fuzz testing" (current page) | The LLVM project, <https://llvm.org/docs/LibFuzzer.html> | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: a current page; re-read by the issue that adopts the fuzzing engine's binding (O47, point 5). 2026-12-15: the allocation and RSS options were re-read. | Not an AFS document, and not a source of wire facts. | The options `-max_len`, `-max_total_time`, `-merge` and `-artifact_prefix`, and where crash inputs are written. `-malloc_limit_mb` applies to one `malloc` call and uses the `-rss_limit_mb` limit at zero. The default RSS limit is 2048 MB. | [testing.md](testing.md) |
| E45 | nextest documentation, pages "Test groups for mutual exclusion", "Slow tests and timeouts" and "Retries and flaky tests" (current, unversioned pages) | The nextest project, <https://nexte.st/docs/configuration/test-groups/>, <https://nexte.st/docs/features/slow-tests/>, <https://nexte.st/docs/features/retries/> | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: re-read when the workspace's pinned nextest version changes. | Not an AFS document, and not a source of wire facts. | A group's thread limit; terminating a test after a number of slow periods, per test; where retries are set (command line, environment variable, profile, per-test overrides) | [testing.md](testing.md) |
| E46 | GitHub Docs, "Control the concurrency of workflows and jobs" (current page) | GitHub, <https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency> | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: a current page; re-read by the issue that builds the scheduled workflows. | Not an AFS document, and not a source of wire facts. | What `cancel-in-progress` does, and what happens without it | [testing.md](testing.md) |
| E47 | GitHub REST API documentation, "List workflow runs for a workflow", API version 2022-11-28 | GitHub, <https://docs.github.com/en/rest/actions/workflow-runs?apiVersion=2022-11-28#list-workflow-runs-for-a-workflow> | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: re-read by the issue that builds the freshness check. | Not an AFS document, and not a source of wire facts. | The page size limit, the 1,000-result limit of a filtered search, and the run's attempt number | [testing.md](testing.md) |
| E48 | Microsoft Learn, "CreateNamedPipeW function", page dated 2022-08-05 (updated 2024-11-20) | Microsoft, <https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-createnamedpipew> | 2026-11-21 | None assumed: cited for facts only, not quoted (rule 6) | 2026-11-21: the live page is the current edition | Not an AFS document; a platform fact, checked again at the Windows gate | Parameters `dwPipeMode` and `nMaxInstances`; Remarks | [local-ipc.md](local-ipc.md), [local-ipc-windows.md](local-ipc-windows.md) |
| E49 | Microsoft Learn, "ImpersonateNamedPipeClient function", page dated 2018-12-05 (updated 2025-07-01) | Microsoft, <https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-impersonatenamedpipeclient> | 2026-11-21 | None assumed: facts only, not quoted | 2026-11-21: the live page is the current edition | Not an AFS document; the Windows gate runs the sequence | Remarks | [local-ipc.md](local-ipc.md), [local-ipc-windows.md](local-ipc-windows.md) |
| E50 | Microsoft Learn, "System Error Codes (1300-1699)", page dated 2025-07-14 | Microsoft, <https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1300-1699-> | 2026-11-21 | None assumed: facts only, not quoted | 2026-11-21: the live page is the current edition | Not an AFS document; the Windows gate records the error | The entry for error 1368 | [local-ipc.md](local-ipc.md), [local-ipc-windows.md](local-ipc-windows.md) |
| E51 | unix(7), Linux man-pages 6.19, page dated 2026-02-08 | The Linux man-pages project, <https://man7.org/linux/man-pages/man7/unix.7.html> | 2026-11-21 | None assumed: facts only, not quoted | 2026-11-21: 6.19 is the edition served | Not an AFS document | Socket option `SO_PEERCRED` | [local-ipc.md](local-ipc.md) |
| E52 | unix(4), macOS 26.7 | A manual-page mirror, <https://man.freebsd.org/cgi/man.cgi?query=unix&sektion=4&manpath=macOS+26.7>, not Apple's own site | 2026-11-21 | None assumed: facts only, not quoted | 2026-11-21: the macOS 26.7 page; the macOS gate checks the behaviour on each supported release | Not an AFS document; the macOS gate observes it | `LOCAL_PEERCRED`; the list of supported socket types | [local-ipc.md](local-ipc.md) |
| E53 | FIPS 180-4, "Secure Hash Standard (SHS)", NIST, August 2015 | NIST, <https://doi.org/10.6028/NIST.FIPS.180-4>; CSRC edition record, <https://csrc.nist.gov/pubs/fips/180-4/upd1/final> | 2026-11-21; edition record rechecked 2026-12-21 | None assumed: facts only, not quoted | 2026-11-21: in force, not withdrawn. Rechecked for #77 on 2026-12-21: the August 2015 edition supersedes the 2012 edition and remains in force. The 2023-03-07 planning note records NIST's decision to revise it | Not an AFS document | Section 1, Figure 1 (digest sizes). For #77: sections 1, 3, 4.1.2, 4.2.2, 5.1.1, 5.2.1, 5.3.3 and 6.2 for SHA-256 | [local-ipc.md](local-ipc.md), [opaque-reference-hmac.md](opaque-reference-hmac.md) |
| E54 | M. Benjamin, "AFS Callback Extensions (Draft 14)", Internet-Draft draft-benjamin-extendedcallbackinfo-02, 10 December 2011; Informational, expired 10 June 2012 | IETF Internet-Draft archive, <https://www.ietf.org/archive/id/draft-benjamin-extendedcallbackinfo-02.txt> (SHA-256 of the text read: `ec0e6608849440b315f6c412191b842bc1d45d99809390efe9184027b492bde2`). Published through the IETF, not obtained from any implementation's repository; claim record row `[DES-057]` cites the draft | 2026-11-21 | © 2011 IETF Trust and the persons identified as the document authors, under BCP 78. No licence for reuse of its prose or figures is assumed: cited for facts only, and not quoted (rule 6). No part of it carries another licence's notice | 2026-11-21: -02 is the latest revision (datatracker); the AFS-3 standardisation group's draft list shows its comment period as pending | None. Two remarks in §3.1 and §3.2 rest on another implementation's source or code; they are not used | None: a lead only (rule 14). Read and used: §1, §2, §3, §4.1, §4.2.1, the prose of §4.5 before §4.5.1, and §5 to §7. **Excluded by name: §4.2.2 to §4.4, §4.5.1, §4.5.2 and Appendix A**, the draft's type definitions, constants and grammar; they were not read, and no wire fact is taken from a type definition by any route (ADR 0004, N31, point 2) | [callbacks.md](callbacks.md) |
| E55 | J. Altman, "AFS Dump Stream Format", last updated 4 August 2024 | AFS Assigned Numbers Registry, <https://registrar.central.org/dump/dump_format.txt> (SHA-256 of the file read: `14e5d5ab74fbeed85e771953e7e8f04b8ab0e1af8cbbc6d8fc7776b232de8d2c`). A document kept by the AFS registrar, as row E7, not an implementation's repository; prose and tables, with no code. [vl-fs-read.md](vl-fs-read.md), section 13, Q4, names it as a lead to be registered when used | 2026-11-21 | No licence notice in the file: cited for facts only, and not quoted (rule 6) | 2026-11-21: the file as served; the registry keeps no editions, so a later change is registered as a new row | Not an older AFS document. Behaviour leads only: what a dump carries, and so what a restore can repeat. Waits on [volume-incarnation.md](volume-incarnation.md), section 13, Q1 and Q9 | None: a lead only (rule 14). Used: "Summary", "Volume ID", "Volume Name", "Volume IDs", "Volume Timestamps", "Volume Next Uniquifier", "Full vs Incremental Volume dumps", "Vnode Data Version". Not used: its statements on one vendor's extensions (wider ids, finer timestamps, other header fields) | [volume-incarnation.md](volume-incarnation.md) |
| E56 | RFC 4787, "Network Address Translation (NAT) Behavioral Requirements for Unicast UDP", F. Audet (ed.) and C. Jennings, January 2007; BCP 127, Best Current Practice | RFC Editor, <https://www.rfc-editor.org/rfc/rfc4787.txt> (SHA-256 of the text read: `5db82ec5f0d6b9b0fc0a37ce7d5b40592e4e6f41562ba8fbc55f1daa52648405`); ADR 0004, C32, "Why", cites its REQ-5 | 2026-11-21 | © The IETF Trust (2007), under BCP 78. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6) | 2026-11-21: obsoleted by none; updated by RFC 6888 and RFC 7857 (the RFC Editor's record), which were not read, and none is cited; the RFC Editor's errata page, as served, listed no entry | Not an AFS document, and not a source of AFS wire facts: it states requirements on NATs, which the keepalive's interval rests on | §4.3 (REQ-5 and REQ-6) and §5, for facts about NAT mapping timers, refresh and filtering only | [keepalive-and-server-time.md](keepalive-and-server-time.md) |
| E57 | "TOML: Tom's Obvious, Minimal Language", v1.0.0, Tom Preston-Werner, Pradyun Gedam, et al., published 2021-01-11 | toml.io, <https://toml.io/en/v1.0.0> (SHA-256 of the page read: `728a5c13aef1c14d9e3f2ef7ec7f6bcc9f06f51d770101e50ab365307eb219fe`) | 2026-11-21; rechecked 2026-11-23 | The toml-lang/toml repository's `LICENSE` at tag 1.0.0 is the MIT License. Cited for facts only, and not quoted in a specification (rule 6) | 2026-11-23: v1.1.0 (2025-12-18) is listed on toml.io and was not read; v1.0.0 is the edition cited. No errata page. The publisher's changelog, <https://github.com/toml-lang/toml/blob/main/CHANGELOG.md>, read 2026-11-23: its unreleased entries clarify that a parser may read a byte order mark (allowed but discouraged) and must never write one. That postdates v1.0.0. Its prose says nothing of a byte order mark; its formal grammar, `toml.abnf` at tag 1.0.0, <https://github.com/toml-lang/toml/blob/1.0.0/toml.abnf> (SHA-256 of the file read: `a5d3f9979fd651a878634d404efbdfbc935a68550c0b19520a19c77ba5250e3e`, read 2026-11-23), admits none: its document starts with `expression`, which starts with `ws`, zero or more spaces or tabs, and no production admits U+FEFF before it. IronAFS's refusal of a byte order mark, with its own error, is its own choice | Not an AFS document, and not a source of AFS wire facts | Sections "Spec", "Comment", "Keys", "String", "Integer", "Boolean", "Array" and "Table", and the productions `toml`, `expression`, `ws` and `wschar` of `toml.abnf` at tag 1.0.0, for facts about TOML documents only | [config-syntax.md](config-syntax.md) |
| E58 | Unicode Character Database 18.0.0, `PropList.txt` (dated 2026-08-07), Unicode, Inc. | Unicode, Inc., <https://www.unicode.org/Public/18.0.0/ucd/PropList.txt> (SHA-256 of the file read: `f438f532e8737bb8a2702126cdf9c4af5e357c58c7acf9d9eb2fc7c1a1d955d6`) | 2026-11-23 | © 2026 Unicode, Inc., under the Unicode License v3, <https://www.unicode.org/license.txt>, which permits copying the data files provided its copyright and permission notice appears with the copies or in their documentation. Cited for facts only, and not quoted or copied in a specification (rule 6) | 2026-11-23: 18.0.0 is the latest version served; Unicode's errata page, <https://www.unicode.org/errata/>, listed no current errata for 18.0 | Not an AFS document | The property `Bidi_Control` (its four ranges) | [config-syntax.md](config-syntax.md) |
| E59 | RFC 5952, "A Recommendation for IPv6 Address Text Representation", S. Kawamura, M. Kawashima, August 2010; Proposed Standard; updates RFC 4291 | RFC Editor, <https://www.rfc-editor.org/rfc/rfc5952.txt>, DOI 10.17487/RFC5952 | 2026-11-23 | © 2010 IETF Trust and the persons identified as the document authors, under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6) | 2026-11-23: obsoleted by none; updated by none. Errata: 2498 (verified, editorial, §6); 6272 (held, technical, §4.2.1, which form a writer uses); 3218 and 3219 (held, editorial, §3.1.4, wording); 8554 (held, technical, throughout: a reference to RFC 4007's format for scoped addresses, which [config-schema.md](config-schema.md) does not accept, since it refuses a zone index); the rest rejected. None concerns the opening of section 4 | Not an AFS document | Section 4, its opening paragraph only (a reader accepts every RFC 4291 form); the output rules of 4.1 to 4.3 are not used | [config-schema.md](config-schema.md) |
| E60 | errno(3), Linux man-pages 6.19, page dated 2026-05-28 | The man-pages project, <https://man7.org/linux/man-pages/man3/errno.3.html> | 2026-11-21 | None assumed: cited for facts only, and not quoted beyond the symbolic names and their short descriptions. | 2026-11-21: the current release read. | Not an AFS document, and not a source of wire facts. | The list of error names and their descriptions; the notes that `EAGAIN` and `EWOULDBLOCK`, and `ENOTSUP` and `EOPNOTSUPP`, are one value on Linux | [vfs-contract.md](vfs-contract.md) |
| E61 | fuse(4), Linux man-pages 6.19, page dated 2026-02-08 | The man-pages project, <https://man7.org/linux/man-pages/man4/fuse.4.html> | 2026-11-21 | None assumed: cited for facts only. | 2026-11-21: the current release read. The page lists FUSE_FORGET and FUSE_BATCH_FORGET as not yet documented. | Its interrupt rule differs from row E62's; vfs-contract.md (5.8, point 7) leaves the choice to the FUSE codec's specification. | DESCRIPTION: the request header (`unique`, `uid`), the reply header (`unique`, `error`), FUSE_INTERRUPT | [vfs-contract.md](vfs-contract.md) |
| E62 | The Linux kernel documentation, "FUSE" (Documentation/filesystems/fuse/fuse.rst), the page rendered for kernel 7.4.0-rc3 | kernel.org, <https://www.kernel.org/doc/html/latest/filesystems/fuse/fuse.html> | 2026-11-21 | GPL-2.0 documentation of the kernel; none assumed for reuse: cited for facts only, not quoted. Not the kernel's FUSE implementation, which is not read (ADR 0007), nor its AF_RXRPC or kafs, which stay barred (ADR 0001). | 2026-11-21: the rendered "latest" page; a release-candidate rendering, so the FUSE codec's specification re-reads it at a released kernel. | Row E61 for the interrupt's existence. | "Interrupting filesystem operations" | [vfs-contract.md](vfs-contract.md) |
| E63 | macOS 27.2 SDK headers (Xcode's MacOSX27.2.sdk): `usr/include/sys/errno.h` (SHA-256 109ace10e79b…), `usr/include/sys/syslimits.h` (170629c923b4…), FSKit's `FSKitFunctions.h` (256608a6d043…), `FSVolume.h` (bee3eeefdb28…), `FSTask.h` (7a5bd22b65a7…) | Apple, the SDK installed with Xcode on the development Mac | 2026-11-21 | Apple's SDK licence; none assumed for reuse: cited for facts only, and only symbolic names are reproduced. | 2026-11-21: the 27.2 SDK; a new SDK re-checks the cited declarations. | Not an AFS document, and not a source of wire facts. | `sys/errno.h`: the error names; `sys/syslimits.h`: `NAME_MAX`, `PATH_MAX`; `FSKitFunctions.h`: `fs_errorForPOSIXError`; `FSVolume.h`: `maximumNameLength`, `truncatesLongNames`; `FSTask.h`: `cancellationHandler`, and the absence of any other cancellation in the FSKit headers (searched) | [vfs-contract.md](vfs-contract.md) |
| E64 | [MS-ERREF]: Windows Error Codes, Microsoft: 2.3 "NTSTATUS" (page updated 2024-10-30) and 2.3.1 "NTSTATUS Values" (page updated 2024-11-20) | Microsoft Learn, <https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-erref/87fba13e-bf06-450e-83b1-9241dc81e781> and <https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-erref/596a1078-e883-4972-9bbc-49e60bebca55> | 2026-11-21 | Microsoft Open Specifications terms; none assumed for reuse: cited for facts only. | 2026-11-21: the live pages. Only the first 100,000 characters of 2.3.1 were read; every name cited was found there. | Not an AFS document. | 2.3: the severity field; 2.3.1: the values of the NTSTATUS names cited | [vfs-contract.md](vfs-contract.md) |
| E65 | [MS-SMB2]: Server Message Block (SMB) Protocol Versions 2 and 3, Microsoft: 2.2.30 "SMB2 CANCEL Request" (page updated 2026-03-06) | Microsoft Learn, <https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-smb2/91913fc6-4ec9-4a83-961b-370070067e63> | 2026-11-21 | Microsoft Open Specifications terms; none assumed for reuse: cited for facts only. | 2026-11-21: the live page. The server's processing of a cancel (3.3.5) was not read; it is S2's. | Not an AFS document. | 2.2.30: the cancel names its target by `MessageId` on the same connection | [vfs-contract.md](vfs-contract.md) |
| E70 | Linux kernel `include/uapi/linux/fuse.h` at tag v7.3, declaring FUSE protocol 7.46 (SHA-256 51b9f0f650fb…) | The Linux kernel's repository, <https://raw.githubusercontent.com/torvalds/linux/v7.3/include/uapi/linux/fuse.h> | 2026-11-21 | `(GPL-2.0 WITH Linux-syscall-note) OR BSD-2-Clause`, as the header states. Read as the interface definition the kernel publishes to user space; cited for facts (layouts, numbers, flag names), not copied. Not the kernel's FUSE implementation, which is not read (ADR 0007). | 2026-11-21: v7.3 is the newest release tag read; a newer header is registered as a new row before `MAX_MINOR` rises. | Not an AFS document. Cross-checked against fuse(4) (E73) for the header, INIT and the structures E73 shows. | The protocol changelog; "Version negotiation"; the structures, flags and opcode table | [fuse-codec.md](fuse-codec.md) |
| E71 | Linux kernel `include/uapi/linux/fuse.h` at tag v3.15, declaring FUSE protocol 7.23 (SHA-256 2f5739b9d183…) | The Linux kernel's repository, <https://raw.githubusercontent.com/torvalds/linux/v3.15/include/uapi/linux/fuse.h> | 2026-11-21 | As E70. | 2026-11-21: the release that introduced 7.23 (claim record `[PLT-M02]`). | Read to confirm that the structures the codec decodes have the same sizes at 7.23 as at 7.46. | The structures and the opcode table | [fuse-codec.md](fuse-codec.md) |
| E72 | Linux kernel documentation at tag v7.3: `Documentation/filesystems/fuse/fuse.rst` (SHA-256 519cc724f650…) and `fuse-io.rst` (1e4bb002b6ad…) | The Linux kernel's repository, <https://raw.githubusercontent.com/torvalds/linux/v7.3/Documentation/filesystems/fuse/> | 2026-11-21 | GPL-2.0, as the files state; none assumed for reuse: cited for facts only, not quoted beyond a few words. | 2026-11-21: the released v7.3 text, replacing a release-candidate rendering. | Not an AFS document. | `fuse.rst`: "Mount options", "Interrupting filesystem operations"; `fuse-io.rst`: the direct-I/O mode | [fuse-codec.md](fuse-codec.md) |
| E73 | fuse(4), Linux man-pages 6.19, page dated 2026-02-08 | The man-pages project, <https://man7.org/linux/man-pages/man4/fuse.4.html> | 2026-11-21 | None assumed: cited for facts only, quoted only in a few words. | 2026-11-21: the current release read. The page says it was written at protocol 7.26 and lists many messages as undocumented. | Not an AFS document. Its interrupt rule and E72's are reconciled in fuse-codec.md 5.6. | DESCRIPTION: "The basic protocol", FUSE_INIT, FUSE_GETATTR, FUSE_ACCESS, FUSE_OPEN, FUSE_READ, FUSE_INTERRUPT, FUSE_LOOKUP, FUSE_FLUSH, FUSE_RELEASE, FUSE_STATFS; ERRORS | [fuse-codec.md](fuse-codec.md) |
| E74 | Linux kernel uapi headers at tag v7.3: `include/uapi/linux/limits.h` (SHA-256 5c047eb319a6…), `include/uapi/linux/stat.h` (c900a05e031d…), `include/uapi/asm-generic/errno-base.h` (2c148e92b831…), `include/uapi/asm-generic/errno.h` (66a5ad60566f…), and `include/uapi/asm-generic/Kbuild` with the x86 and arm64 uapi `asm` directories | The Linux kernel's repository, <https://github.com/torvalds/linux/tree/v7.3/include/uapi> | 2026-11-21 | `GPL-2.0 WITH Linux-syscall-note`, as the headers state. The four headers are read as interface headers, cited for their declarations (names and numbers) only. `Kbuild` is read as a build manifest, and the listing of the x86 and arm64 uapi `asm` directories as the evidence that neither has an `errno.h` of its own; together they say which errno header each architecture uses, and are cited for that fact only. `Kbuild` is admitted by ADR 0007, decision 1, point 2, and decision 3, point 1. The directory listing is part of the registered UAPI tree, as its directory layout, which decision 1, point 2, admits: the owner ruled so on 2026-11-30. | 2026-11-21: v7.3. | Not an AFS document. | `limits.h`: `NAME_MAX`, `XATTR_NAME_MAX`, `XATTR_SIZE_MAX`; `stat.h`: the file type and set-id bits; the errno headers: names, numbers and comments; `Kbuild`: `errno.h` is mandatory; the x86 and arm64 uapi `asm` directory listings: neither has an `errno.h` of its own | [fuse-codec.md](fuse-codec.md) |
| E75 | systemd project, "Native Journal Protocol" (current, unversioned page) | systemd.io, <https://systemd.io/JOURNAL_NATIVE_PROTOCOL/>; claim record row `[DES-043]` | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: a current page with no version; the citing specification's 11 re-checks it if journald refuses a name it allows. Not re-checked since. | Not an AFS document. Read-back through journald is the observation that corroborates it, with the transport ([events.md](events.md), 12.1). | The field forms (a value with and without a newline, the length prefix), the field-name rules, and trusted fields beginning with `_` | [events.md](events.md) |
| E76 | systemd.journal-fields(7), systemd project ("latest" page) | freedesktop.org, <https://www.freedesktop.org/software/systemd/man/latest/systemd.journal-fields.html>; claim record row `[ADR-037]` | 2026-11-21 | None assumed: cited for facts only, and not quoted. | 2026-11-21: the "latest" page; a supported release's own page is checked by the observation of the citing specification's 12.1. Not re-checked since. | Not an AFS document. | `MESSAGE`, `MESSAGE_ID` (128-bit identifier as 32 lower-case hex digits), `PRIORITY` (the syslog severity numbers), `SYSLOG_IDENTIFIER`, and the trusted fields | [events.md](events.md) |
| E77 | RFC 5424, "The Syslog Protocol", R. Gerhards, March 2009; Proposed Standard; obsoletes RFC 3164 | RFC Editor, <https://www.rfc-editor.org/rfc/rfc5424.txt>, DOI 10.17487/RFC5424 | 2026-11-21 | © IETF Trust and the persons identified as the document authors (2009), under BCP 78 and the IETF Trust's Legal Provisions. No licence for reuse of its text is assumed: cited for facts only, and not quoted in a specification (rule 6). | Not yet checked for updates and errata: to be checked before [events.md](events.md) leaves draft. | Not an AFS document. Whether a receiver keeps `MSG-ANY` text as written is an observation ([events.md](events.md), 11 and 12.1). | §6 (the message layout and the nil value), §6.1 (the 480-octet minimum), §6.2.1 (facilities and severities), §6.4 (`MSG`) | [events.md](events.md) |
| E78 | NIST, FIPS 198-1, The Keyed-Hash Message Authentication Code (HMAC), July 2008 | NIST, <https://nvlpubs.nist.gov/nistpubs/fips/nist.fips.198-1.pdf>; CSRC edition record, <https://csrc.nist.gov/pubs/fips/198-1/final> | 2026-12-21 (edition record) | Facts only, no text reused | 2026-12-21: supersedes FIPS 198 (2002) and remains in force. The 2025-06-23 planning note records a Federal Register request for feedback by 2025-07-23 on the proposed withdrawal and transfer to a NIST Special Publication | Not an AFS document | §§2.3–6 | [opaque-reference-hmac.md](opaque-reference-hmac.md) |
| E79 | H. Krawczyk, M. Bellare and R. Canetti, RFC 2104, HMAC, February 1997; Informational, IETF stream | RFC Editor, <https://www.rfc-editor.org/info/rfc2104> and <https://www.rfc-editor.org/errata_search.php?rfc=2104> | 2026-12-21 (metadata and errata only) | Facts only, no text reused | 2026-12-21: obsoleted by none. Updated by RFC 6151 for MD5 and HMAC-MD5 security considerations. Errata: 501 (verified, editorial, appendix), 2794 (held, technical, appendix), 4809 (held, technical, §2, proposed restriction on long keys left unverified), 3694 (held, editorial, references), 4459, 8185 and 8296 (rejected). The update and errata leave the construction in §§2–5 as used here intact | Not an AFS document | §§2–5, prose only; appendix excluded | [opaque-reference-hmac.md](opaque-reference-hmac.md) |
| E80 | M. Nystrom, RFC 4231, December 2005; Standards Track | RFC Editor, <https://www.rfc-editor.org/rfc/rfc4231.txt>, <https://www.rfc-editor.org/info/rfc4231> and <https://errata.rfc-editor.org/search/?rfc_number=4231> | 2026-12-21 | No prose reused. See the corpus provenance row for values | 2026-12-21: updated by none, obsoleted by none. Errata: 3853 (held, editorial, §4.4) supplies the missing equals sign in the key label and changes no values | Not an AFS document | §§4.1–4.8 for identifying test cases only | [opaque-reference-hmac.md](opaque-reference-hmac.md) |

E53 and E78–E80 support #77 and its owner decisions of 2026-11-22 and
2026-12-21, under ADR 0004 C5 and O28 and ADR 0005 row and sheet 24.

## Formats: versions and freezing

These rules apply to the kinds `protocol` and `format`. The
`wire-format` skill (`.claude/skills/wire-format/SKILL.md`) and coding
standards rules 1 to 3 and 9 apply with them.

### What every format specification states

1. **Layout:** every field, in order, with its type, width, byte order and
   alignment or padding.
2. **Caps:** a hard, named cap for every length and count read from input,
   checked before any allocation or loop. Limits are in bytes.
3. **Tolerance, per field:** unknown flags, extra padding, future enum
   values, trailing bytes. Each is accepted, ignored or rejected, with the
   reason. Tolerance is a decision, never a default.
4. **Canonical form,** for a format IronAFS writes: the one encoding the
   encoder produces. The encoder refuses what the decoder rejects. A
   format IronAFS only reads says that IronAFS has no encoder.
5. **Reserved fields:** their required value on encode, and what the
   decoder does with any other value. A reserved field is never
   repurposed.
6. **Integrity:** what is checked, over which received bytes, and before
   which use of the content.
7. **Arithmetic:** every sum, product and offset on untrusted values, and
   what happens at overflow.
8. **Errors:** the result of each rejection, with no panic reachable.

### Formats IronAFS defines

Who produces the bytes decides which rules a format follows.

**A format IronAFS writes,** stored or sent on the wire, follows all of
these, with no exception:

- starts with a magic value and a version;
- states which versions the current code reads and which it writes;
- states, per older version, whether it is decoded, migrated, or dropped
  and rebuilt, and what a user loses in each case;
- states what the code does on a version newer than it knows: it refuses
  and leaves the bytes untouched, unless the specification says otherwise;
- says how it can be extended without a new version (reserved space,
  skippable records), if it can.

**A format IronAFS only reads,** written by people or produced by
another system, follows the same points, or, if its specification opts
in by stating each of these, these instead (a configuration file is an
example):

- that it carries no version;
- that it only ever grows, by accepting input it refuses today, never by
  changing the meaning of input its specification admits or refusing
  it again ("Freezing", below, says the one correction allowed);
- what a reader does with input newer than it knows: it refuses it, and
  writes nothing;
- which released versions read which inputs.

### Freezing

- A format is frozen when the first release that writes it ships (for a
  format IronAFS only reads, the first release that reads it), or
  earlier when another party starts to depend on it. Until then it is
  `reviewed` and may still change.
- Freezing is class R. It needs everything class S needs, and the owner's
  decision. The review covers the whole format, not the last diff.
- Before a freeze: the golden vectors, the reject corpus and the fuzz
  target exist and pass; every Open question that touches the layout is
  closed; and the row for the frozen formats table is in the same pull
  request.
- After a freeze of a versioned format, the frozen version's layout,
  caps on what is accepted, and tolerance never change. A defect is
  fixed by a new version. The one exception is a change that only
  rejects input the frozen text already called invalid.
- After a freeze of a versionless read-only format (the versionless
  points above), its accepted input only grows: a defect is fixed by
  accepting more input, or by a specification change made under these
  freeze rules, never by changing the meaning of input already
  accepted. Its one exception is narrower than a versioned format's: a
  change may reject only input an implementation accepted outside the
  applicable specification (the frozen baseline and its approved
  extensions). Input the baseline or any approved extension admits keeps
  its meaning and is never rejected again. It has no versions, and no
  new version is ever added.
- For a versioned format, a new version is a new section beside the old
  one. The old section stays, marked with the versions that used it.
- A correction to wording that changes no byte and no accepted input is
  class E, and its pull request says why no byte changes.

### Formats IronAFS does not control

A `protocol` specification describes a peer's format. IronAFS cannot
freeze it. Its status stays `reviewed`, and it records per field what
IronAFS sends and what it accepts. A change in what IronAFS sends or
accepts is class S.

## Test vectors and fuzz targets

Every `protocol` and `format` specification has a Tests section that
names, with paths:

1. **Golden vectors** with independent expected bytes. They are derived by
   hand from the specification, or from independently generated
   black-box captures (Sources, rule 4) reduced to what the test needs,
   with synthetic identities and keys, inspected before they are added.
   Each vector states its derivation or its fixture provenance. Never
   from another implementation's test files, and never a standard's
   example values or byte tables reused as the vector itself (they may
   cross-check the method).
2. **Snapshots made by IronAFS's own encoder** are regression tests only.
   They are kept apart from golden vectors and are never cited as evidence
   of interoperability.
3. **Round-trip property tests,** where an encoder exists: every accepted
   value survives encode then decode, and every canonical input survives
   decode then encode. Accepted non-canonical inputs are tested for their
   decoded value and their canonical re-encoding.
4. **A reject corpus:** inputs that must fail, each with the reason and
   the section it breaks.
5. **A fuzz target** for each decoder, in the top-level `fuzz/` crate
   (coding standards rule 20), with the invariants it asserts.
6. **Invariant tests:** one named test per quoted ADR invariant.

A `behaviour` specification names its acceptance cases instead: the
start state, the events in order, and the result that must be seen. A
`procedure` specification names how each step is checked.

A requirement with no test is listed as a gap, with its issue. A frozen
format has no gaps.

### Published conformance corpora

A published conformance corpus is a set of test vectors that a standards
body or a conformance project publishes for others to test their code
against. For mainstream cryptography, and for nothing else, IronAFS runs
such corpora as a separate conformance layer, apart from every
specification's golden vectors and reject corpus. A corpus that does not
meet every rule below stays out of the tree. Widening these rules beyond
mainstream cryptography is the owner's decision, in a pull request of its
own.

1. **What qualifies.** A corpus qualifies only if all of these hold:
   - **Mainstream cryptography.** It tests an algorithm that coding
     standards rule 21 and ADR 0004, C5, treat as mainstream cryptography
     (AES, SHA-2, HMAC and the like), which IronAFS implements or puts
     behind `ironafs-crypto`. rxkad's cipher is not mainstream (ADR 0004,
     C5) and has no conformance corpus. Vectors for XDR, Rx, the AFS-3
     RPCs, callbacks, SMB, FUSE or a format IronAFS defines never qualify,
     whoever published them: those are tested only as the list above sets
     out.
   - **Published as conformance material.** A standards body publishes it
     (NIST's CAVP and ACVP vectors, an RFC's test cases), or a project
     whose purpose is to publish vector sets for others to test against
     (Project Wycheproof), at a stable locator.
   - **Not from an implementation's source.** Vectors taken from an
     implementation's source tree, its tests or its test data are not a
     published corpus, whatever their licence. Nothing from OpenAFS,
     AuriStor, or the Linux kernel's AF_RXRPC or kafs ever qualifies, nor
     anything generated from them (ADR 0001; Sources, rule 3), and nothing
     from the kernel's FUSE implementation or libfuse's implementation
     files (ADR 0007).
   - **Its licence is settled** (point 2).
2. **Licence and provenance, before the files enter the tree.** The pull
   request that adds a corpus records, in the same commit as the files:
   - **The terms, read at their source:** the locator and the date read,
     and a verdict. CONFIRMED: the publisher states terms that cover these
     files, quoted or linked. UNVERIFIED: no stated terms are found, or
     they may not cover the files (for example a document licence that
     may not reach values extracted from it).
   - **The licence is on ADR 0001's allowlist and compatible with
     GPL-3.0-or-later.** Anything else, an UNVERIFIED verdict included, is
     the owner's decision for that corpus, recorded with its date in the
     provenance row; until then the corpus does not enter (ADR 0001,
     "Third-party material that is copied in").
   - **The licence text** in `LICENSES/`, under its SPDX id, or under a
     `LicenseRef-` id holding the publisher's own statement where SPDX
     has none. For a corpus the owner admits with an UNVERIFIED verdict,
     the `LicenseRef-` file holds what was found: the publisher's
     statement as published, or a line saying that none was found, with
     the locators read and the date, and the owner's decision with its
     date.
   - **A `REUSE.toml` annotation** over the corpus's files and their
     notices (not `SOURCE.md`, which carries its own header), with the
     publisher's copyright or public-domain statement, or the publisher's
     name where it states none, and that licence id, so that the files
     stay unmodified and `reuse lint` covers them.
   - **A `docs/provenance.md` row:** the IronAFS path, the source pinned
     as point 3 sets out, the licence, and what was taken.
   - **Every notice the licence requires** (an Apache-2.0 `NOTICE` file,
     an attribution the publisher asks for), kept beside the files and
     carried into the release notices file (ADR 0001, "Releases").
   - **A published crate** either leaves the corpus, and the conformance
     tests that read it, out of its package, or declares the combined
     licence expression (ADR 0001).

   Missing or unresolved provenance blocks the merge (ADR 0001).
3. **Pinned.** A corpus is one exact published version, never "the
   latest".
   - **Its place:** `crates/<crate>/tests/conformance/<publisher>-<set>/`
     in the crate whose tests run it, one directory per corpus. It is not
     under `tests/fixtures/`: coding standards rule 15 keeps fixtures
     synthetic or reduced, and a corpus is neither.
   - **Unmodified:** files published as files are copied byte for byte. A
     whole file may be left out of an archive; no file is edited, trimmed,
     reformatted or given a header. Test cases published only inside a
     document, such as an RFC's, are transcribed into one data file whose
     values are those of the document, with the document, its sections and
     the errata checked named in the manifest. A second, independent
     reading of every value against the document is made before the
     merge: who or what made it and its result are recorded in the
     manifest and in the change's review record in `docs/reviews/`.
   - **A manifest,** `SOURCE.md` in the directory (IronAFS's own file,
     with its own SPDX header), records: the publisher and the set's name;
     its version, release or commit; the retrieval locator and date; the
     SHA-256 of what was fetched (the archive, or the document a
     transcription was read from) and of each file kept or transcribed;
     each file left out and why; the number of vectors per file that the
     tests expect to run and to skip; the second reading of a
     transcription; and the licence verdict and provenance row.
   - **A new version** is a pull request of its own: the new files,
     digests, manifest and provenance row together, and the old ones
     removed. Point 2 is done again for the new version: its terms read
     again, its notices checked, and any owner's decision taken again for
     that version. Nothing fetches a corpus at build or test time.
4. **Cited.** A specification names each corpus in its Tests section,
   under a heading of its own after the reject corpus (after the
   acceptance cases, in a specification that has no reject corpus): the
   directory, the manifest, the provenance row, and the requirements the
   corpus exercises.
   - A corpus is never a specification's golden vector, never the
     derivation of one, and never the only check of a requirement. Point 1
     of the list above stands: a standard's example values are not reused
     as golden vectors.
   - A corpus is not a source of requirements: it is not in the Sources
     table, and no point is labelled CONFIRMED from it. It is never cited
     as evidence of interoperability with an AFS peer.
   - The document that publishes a corpus (an RFC, a NIST publication) is
     in the register of editions when a specification cites it for facts,
     as any other edition is.
5. **How tests use it.**
   - Conformance tests are integration tests of the owning crate, in
     `tests/it/<subject>.rs` (coding standards rule 20), named for the
     corpus. They read the files from their stable path, and run in the
     normal test run, offline and deterministic (coding standards rule
     15).
   - The test checks each vector file's SHA-256 against the manifest
     before it reads the file, so a file edited in place fails.
   - Every vector in every vector file kept is run. A vector that the
     interface under test cannot express (for example a verification
     case, where the crate has no verification interface) is skipped by a
     rule written in the test, with its reason. The test counts the
     vectors it ran and skipped, per file, and fails unless both counts
     match the manifest, so an empty, truncated or misread file fails
     instead of passing.
   - A vector whose expected result the corpus leaves to the
     implementation's policy (Project Wycheproof's `acceptable`) is run,
     and the test asserts the one result that IronAFS's specification
     requires for it, by a rule written in the test that cites the
     specification's point. It never passes on either result.
   - A vector file that does not parse fails the test. A corpus file is
     never edited to make a test pass: a mismatch is a defect in IronAFS,
     or a question about the corpus raised as an issue.
   - The code that reads a corpus is test code: in the crate's
     `tests/it/support.rs`, or in `ironafs-test-support` once a second
     crate needs it (rule 20).
   - The specification's own tests (its golden vectors, property tests,
     acceptance cases and any independent vectors it names) check every
     requirement a corpus exercises, so the conformance layer can be
     removed without leaving a requirement untested.

**RFC 4231 cases 1–7** (#77, owner decisions of 2026-11-22 and
2026-12-21). For RFC 4231 cases 1–7 only, permit the one transcription in
`crates/ironafs-crypto/src/hmac256/rfc4231.rs`, a data-only child
compiled solely under `#[cfg(test)]`. Keep its manifest and notices
under `crates/ironafs-crypto/tests/conformance/ietf-rfc4231/`.
Require the transcription's own licence header, REUSE entry,
provenance row and whole-file digest in that manifest. Retain the
independent reading and all other admission requirements.
The integration test checks the file digest and inventory. The
seven named unit tests decode the compiled rows and run the
original inputs on the private core because none fits the public
key length. Require both on the same revision. This exception
covers no other corpus.

## Review class per kind

The class is the highest that fits ([docs/workflow.md](../workflow.md)
§1). The table gives the least class for each kind; the issue that raises
a specification carries at least that class, raised to the highest
plausible consequence. The specification's second line states its class
and why. A specification that mixes parts (for example a configuration
specification with a public schema, an untrusted decoder and a durable
record) takes the class of its highest part, or is split.

| Specification | Least class | Why |
|---|---|---|
| A `protocol` specification, a protocol or security-mechanism specification, or any decoder of untrusted input | S | Hostile or broken peers send this data |
| A `format` specification, not yet frozen | S | A mistake loses data or serves it wrong |
| Freezing a format, or changing a frozen one | R | Users' data depends on it from then on |
| A `behaviour` specification touching tokens, authorisation, callbacks, the cache, locking, concurrency or shutdown | S | The mistake is a security or consistency failure |
| Any other `behaviour` specification | P | It sets a contract a user, admin or peer sees |
| A `procedure` specification on trust, keys or updates | S | A mistake installs or trusts the wrong thing |
| Any other `procedure` specification | P | Admins follow it |
| A wording fix that changes no requirement | E | Nothing the project claims changes |

The seats for each class are in [docs/workflow.md](../workflow.md) §2.
Review a specification before the code written from it.

**L1.** Put review records in `docs/reviews/`. In the specification's
Review section link the applicable records, including amendments and
any record needed to establish T4. Use local links of the form
`[Review record](../reviews/YYYY-MM-DD-subject.md)`. Use one link per
line, optionally preceded by `- ` and followed by a final stop. Use
plain labels identifying only the record, scope or stage. Keep rounds,
attribution, findings and dispositions in the records. An empty
section is allowed on a draft with no record yet.
A link reports where the review is recorded, whatever its result.

## What every specification contains

Start from [template.md](template.md). House style: short sentences, plain
words, the present tense. A specification describes the thing as it must
be. It carries no development history, no task ids other than a public
issue in an open question, and no reviewer or model attribution.

## The index

**I1.** The table at the top lists every specification once, in
alphabetical order by title. Its pull request adds or updates its row.
Match by exact file path, including for a draft.

- **Spec** gives the title linked to the file.
- **Kind** gives the declared protocol, format, behaviour or procedure.
- **Class** gives the applicable class declared for review on a draft
  and the class established by review for a reviewed specification.
- **Status** repeats the full dated value or list on the status line,
  including each format version and any required baseline commit.
- **Implements** identifies the ADR decisions and specification items
  the specification carries out.

The frozen formats table gains a row in the pull request that freezes a
format. The magic value and version in the row are the bytes in the
specification, and a check compares them. A versionless read-only
format's row records the magic value its specification defines, or
"none" when it defines none, and the check compares the recorded value
with the specification's. Its row has "none" for the versions written,
and names, under the versions read, the frozen specification revision
on its status line; the check also compares that revision with the
baseline commit the specification's status line names.
