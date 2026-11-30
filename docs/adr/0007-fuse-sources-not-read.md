<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0007: The don't-copy rule for FUSE: the kernel's implementation is not read

Status: proposed (2026-11-30). Raised in issue #279. Class P, with the
owner's decision. Proposes to partly supersede
[ADR 0001](0001-licence-and-dont-copy.md): the parts named under "What it
supersedes". Everything else in ADR 0001 stands.

## Context

Each fact below is INSPECTED at `8c0cbad` (`main`, 2026-11-30), in the
file named, unless it says otherwise.

- **IronAFS writes its own `/dev/fuse` layer** (coding standards rule 21;
  ADR 0004, L2, point 1). Its specification, `docs/specs/fuse-codec.md`,
  cites the kernel's UAPI headers (register rows E70, E71 and E74), the
  kernel's FUSE documentation (E72) and the fuse(4) man page (E73).
  `docs/specs/vfs-contract.md` cites fuse(4) (E61) and the kernel's FUSE
  documentation page (E62). The rows are in `docs/specs/README.md`,
  "Register of editions".
- **ADR 0001 does not name the kernel's FUSE implementation.**
  - "Don't copy" bars "OpenAFS, AuriStor, the Linux kernel's AF_RXRPC or
    kafs, or any other GPL, IPL or proprietary AFS source".
  - "Facts, not expression" takes facts "from documents, other
    implementations and observed behaviour".
  - "AI models" keeps "OpenAFS, AuriStor or kernel AFS/Rx source" out of
    briefs, and allows a specification from source "when unavoidable".
    Its similarity audit compares protocol code with OpenAFS and the
    kernel's AF_RXRPC and kafs.

  The kernel's FUSE implementation is not AFS source, and none of these
  names it.
- **Two tracked texts say it was not read,** each about one source or one
  specification, and neither states a rule: register row E70 ("Not the
  kernel's FUSE implementation, which is not read") and
  `docs/specs/fuse-codec.md`, section 12 ("No FUSE library's source and no
  part of the kernel's FUSE implementation was read").
  `docs/specs/vfs-contract.md`, section 12, says for its own page that no
  other implementation's source was read. No ADR, `AGENTS.md`, skill or
  brief template states it as a rule.
- **The specification-from-source procedure** is kept away from the barred
  AFS sources (`docs/specs/README.md`, "Sources and provenance", rule 3:
  "no person or model reads their source to write a specification or
  code"). The kernel's FUSE implementation is not in that set, so the
  procedure's exclusion does not name it.
- **ADR 0001's "Dependencies"** classes as platform, not dependencies, the
  operating system itself and what IronAFS talks to rather than links
  ("the FUSE kernel interface and its mount helper"), and the system
  libraries that come with the operating system and are linked
  dynamically.
- **libfuse's public header files** are the source of seven rows of the
  ADR 0004 claim record (`docs/reviews/2026-11-20-adr-0004-claims.md`):
  DES-023, DES-024, DES-026 and DES-029 to DES-031 CONFIRMED, and DES-032
  AMEND. ADR 0004's Firm decision L4 relies on DES-026. Other rows the
  ADR 0004 text cites rest on libfuse's published API documentation pages
  (DRV-065, DRV-066, DRV-069 and DRV-070), its published README (DRV-072)
  and the mount.fuse3(8) man page (DES-035).
- **Models** have very likely been trained on the Linux kernel, and keeping
  source out of a prompt does not stop a model reproducing what it has
  memorised (ADR 0001, Context). Facts are kept apart from expression for
  that reason (ADR 0001, "Facts, not expression" and "AI models").
- **ADR 0001's decisions carry no mark,** so they count as firm, and a
  firm decision changes only by a superseding ADR (`docs/adr/README.md`,
  "Firm and working decisions"). Naming a further body of source in the
  rule changes it.
- NOT INSPECTED: the source of the kernel's FUSE implementation itself,
  its licence headers included, and libfuse's implementation files and
  their licences. This ADR does not rest on them.

**What forces a decision now.** The Linux layer is being written from the
FUSE codec's specification (M2a), and that specification leaves questions
open that its sources do not answer (`docs/specs/fuse-codec.md`, section
13). The "not read" practice is recorded on one register row and one
specification's source list, not where agents and contributors read the
rules. Without a rule, a lane or a contributor could settle such a
question from the implementation.

## Decision

### 1. The kernel's FUSE implementation and libfuse's implementation files are not read

**Firm** (the don't-copy rule).

1. **What is barred.**
   - **The Linux kernel's FUSE implementation:** the kernel source that
     implements the FUSE device and the FUSE file system. It is not the
     published interface (point 2).
   - **libfuse's implementation files:** every file of libfuse that is
     not a public header file or its documentation. Its tests, examples
     and the source of its mount helper are implementation files.
2. **The allowed sources for FUSE facts** (the published interface):
   - the kernel's UAPI headers, as the register of editions records them
     (E70, E71, E74); a new edition is registered as a new row before it
     is used;
   - the kernel's `Documentation/` tree (E62, E72);
   - the man pages, such as fuse(4) (E61, E73) and mount.fuse3(8);
   - libfuse's public documentation, which includes its public header
     files (their declarations and comments, from which libfuse generates
     its published API documentation) and that published documentation;
   - observed behaviour (point 7).

   Each is DOCUMENTATION or OBSERVED under `docs/specs/README.md`,
   "Sources and provenance", rule 2. Interface names and constants from
   the UAPI headers stay usable as facts, as protocol names are under
   ADR 0001, "Facts, not expression". Copying their expression stays
   barred.
3. **Not copied.** Nothing is copied, ported or translated from the
   barred sources, and no code is generated from their files. ADR 0001's
   ban on linking does not arise for the kernel, because IronAFS links
   nothing of it; ADR 0001's "Out of scope" classification of the
   operating system, the FUSE kernel interface and its mount helper as
   platform stays whole. Linking any part of libfuse stays under ADR
   0001's "Dependencies" and coding standards rule 21, unchanged.
4. **Not read, by anyone working on IronAFS.** No person or model reads
   the barred sources for any IronAFS work: writing, reviewing,
   researching or auditing IronAFS code, specifications or documents.
5. **Models.** The barred sources are never in a prompt, and their files,
   functions and internal identifiers are never named in a brief. A lane
   with web access is not sent to them. No IronAFS text names them
   either.
6. **No specification from source.** ADR 0001's specification-from-source
   procedure is never used on the barred sources, by any session.
7. **What the allowed sources leave open is measured.** A behaviour the
   allowed sources do not settle is observed on a test venue and recorded
   as `docs/specs/README.md`, "Sources and provenance", rule 4, requires,
   or recorded as an open question that names the measurement that would
   settle it. Observation records what crosses the published interface:
   requests, replies, errors and the results of system calls. Released
   software is run to observe it, as ADR 0001, "Test tools and test data",
   allows; its source is not read. A kernel log or trace that names the
   implementation's internal functions or files is not quoted in IronAFS
   text or a brief.

Why: the owner's decision (issue #279), and ADR 0001's own reasons for its
rule: models have very likely been trained on this code, and facts are
kept apart from expression. A rule that only bars copying would leave the
specification-from-source procedure, review and research open to this
source; one that bars reading closes them, and the published interface
plus measurement covers what the Linux layer needs. The licence of the
kernel's FUSE implementation is NOT INSPECTED here and is not a ground of
this decision.

### 2. No similarity audit against these sources

**Firm** (the don't-copy rule: it follows from decision 1, point 4).

1. No similarity audit compares IronAFS's code with the kernel's FUSE
   implementation or libfuse's implementation files. Both parts of
   ADR 0001's audit need the compared code: the reviewer's read, and the
   mechanical comparison's input, which IronAFS work would have to fetch
   and handle. Decision 1, point 4, forbids both.
2. ADR 0001's similarity audit of the protocol code, against OpenAFS and
   the kernel's AF_RXRPC and kafs, is unchanged.

Why: an audit would itself be the reading that decision 1 bars. The FUSE
layer's assurance is that every FUSE fact in a specification cites an
allowed source or an observation (`docs/specs/README.md`, "Sources and
provenance", rule 5), which a review seat checks without reading the
barred code. This ADR proposes no other FUSE-layer assurance.

### What it supersedes

In ADR 0001, as they apply to the kernel's FUSE implementation and
libfuse's implementation files:

- **"Don't copy",** the barred list: it gains both, with decision 1's
  stricter rule (not read at all, not only not copied). For each, every
  part of ADR 0001's bar holds as decision 1, point 3, states it.
- **"Facts, not expression",** the source list ("documents, other
  implementations and observed behaviour"): for FUSE facts, these two are
  not among the "other implementations", and the sources are decision 1,
  point 2's.
- **"AI models", "No source in prompts":** it covers both (decision 1,
  point 5).
- **"AI models", "Specs from source":** never used on them (decision 1,
  point 6).

### What it leaves unchanged

- **"People"** holds unchanged. Anyone may contribute to any part of
  IronAFS, including people who know the kernel's FUSE code or libfuse
  well, or have worked on them: knowing how a system works is not a
  reason to exclude anyone. Nobody has another implementation's source
  open while writing IronAFS code, and nobody reads the barred sources
  for IronAFS work (decision 1, point 4). The obligation behind the pull
  request's statement, and the exception for confidentiality duties, stay
  as they are. The statement's wording in the pull request template and
  the `land-change` skill is updated so it covers these sources (Review,
  the sweep).
- **"Dependencies"**, its "Out of scope" classification included, kept
  whole (decision 1, point 3).
- The licence, "Test tools and test data", "Third-party material that is
  copied in", "Releases", "Contributions", "Changing the licence later",
  and ADR 0001's similarity audit of the protocol code (decision 2,
  point 2).
- Every rule of ADR 0001 about OpenAFS, AuriStor, the kernel's AF_RXRPC
  and kafs, and other GPL, IPL or proprietary AFS source.
- Any other FUSE implementation's source stays under ADR 0001's existing
  rules; this ADR names only the two above.

### How this relates to ADR 0004

- **The claim record's rows sourced from libfuse's public header files**
  rest on an allowed source (decision 1, point 2) and stay as they are:
  DES-023, DES-024, DES-026 and DES-029 to DES-031 CONFIRMED, and DES-032
  AMEND. ADR 0004, L4's reliance on DES-026 stands.
- **The other live uses of libfuse material** in ADR 0004's text rest on
  allowed sources too: its published API documentation (DRV-065, DRV-066,
  DRV-069, DRV-070), its published README (DRV-072) and the mount.fuse3(8)
  man page (DES-035). None needs a measurement gap. The Review section's
  inventory lists each use with its document line.
- **C6** (Firm) keeps its meaning. Its point 3 names ADR 0001's
  specification-from-source session as the only route for rxkad's
  behaviour; that is AFS source, which this ADR does not touch.

## Consequences

- The rule is stated where agents and contributors read it: `AGENTS.md`,
  `CONTRIBUTING.md`, `AI.md`, the pull request and design-question
  templates, the `review-lanes`, `rust-review`, `phase-lifecycle`,
  `land-change` and `wire-format` skills, `docs/specs/README.md`,
  `docs/research/README.md` and `docs/adr/README.md`. Register row E70's
  note and the FUSE codec's source list now point to it. The Review
  section lists every file and its disposition.
- A FUSE question the published interface does not answer costs a
  measurement on a Linux venue (`docs/workflow.md` §5), not a lookup. The
  FUSE codec's open questions are already written that way
  (`docs/specs/fuse-codec.md`, section 13, Q1 to Q4).
- Where a measurement gates work, the measurement issue is linked as a
  blocker of the first work that depends on it (`docs/workflow.md` §3,
  step 3).
- It rules out a mechanical or read-through similarity audit of the FUSE
  layer against these sources (decision 2), the specification-from-source
  route for them, and any brief or text that names their internals.
- The statements that IronAFS "contains no code from" other
  implementations (`README.md`, `LICENSING.md`, `docs/provenance.md`) also
  name the kernel's FUSE implementation and libfuse.
- No new seat, tool or check. A mechanical check of this rule is not
  proposed: a brief that names an internal identifier could only be
  caught by a list of those identifiers, and making that list would need
  the reading this ADR bars.

## Alternatives considered

- **Keep the note on register row E70 and the FUSE codec's source list.**
  Not taken: neither is a rule, neither is where agents and contributors
  read the rules, and the specification-from-source procedure stays open
  to this source.
- **Amend ADR 0001 in place.** Not possible: its decisions count as firm,
  and a firm decision changes only by a superseding ADR
  (`docs/adr/README.md`).
- **Bar copying only, as for the AFS sources.** Not taken: it leaves
  review, research and the specification-from-source procedure open, and
  the owner decided the source is not read.
- **Bar all of libfuse, its public headers included.** Not taken (the
  owner's decision of 2026-11-30): its public headers are documentation;
  barring them would cut off claim record rows that ADR 0004's Firm L4
  relies on.
- **A similarity audit against the kernel's FUSE implementation.** Not
  taken: it needs the code that decision 1 bars (decision 2).
- **Rest the rule on the code's licence.** Not taken: the licence is NOT
  INSPECTED, and ADR 0001's reasons hold whatever it is.

## Review

This ADR is proposed. Its review rounds (issue #279, criterion 2), the
dated acceptance edits (ADR 0001's status line, this ADR's status, and
the index row's "partly superseded by 0007"; criterion 3) and the
supersession sweep repeated before landing, on the head that carries
those edits (criterion 3), come later and are recorded here. The index
row for this ADR says `proposed` until then.

### The supersession sweep, as proposed

The sweep of `docs/adr/README.md`, "Changing a decision", run on `main` at
`8c0cbad`. Superseded rules: R1, the barred list; R2, the facts-source
list; R3, no source in prompts; R4, specifications from source. Also
searched: the "not read" notes, the "contains no code from" statements,
the similarity audit, and pointers to ADR 0001.

**Searches.** EXECUTED by the maintainer's session at `8c0cbad`, in its
worktree of this branch, at 2026-11-30T14:32:47Z: `git grep -n -i -F -e
'<key>'` for each key: `AF_RXRPC`, `kafs`, `AuriStor`, `don't copy`,
`dont-copy`, `Facts, not expression`, `other implementations and
observed behaviour`, `source in prompts`, `model's prompt`, `in a
prompt`, `Specs from source`, `specification from source`,
`specifications from source`, `from source`, `not read`, `was read`,
`ADR 0001`, `0001`, `contains no code`, `no code from`, `ported`,
`translated`, `clean-room`, `clean room`, `similarity audit`, `IPL`.
Result: 154 files with a hit, the output held for the pre-landing record
(criterion 3). The search left out Rust source files: re-run by the author
at 2026-11-30T14:42Z over every tracked file at `8c0cbad`, 20 of the 26
keys gave the same lines, and the other six (`not read`, `was read`,
`ADR 0001`, `0001`, `ported`, `IPL`) added lines in Rust files only. Of
those, one points to ADR 0001 (`crates/xtask/src/cell.rs`, line 9, "Test
tools and test data"); the rest use the words in another sense. That
file is in the inventory below. The keys `ported`, `IPL` and `0001` also
match inside other words and numbers ("supported", "multiple", hex
values); a file whose only hits are of that kind is listed under "Other
search hits".

**Discovery pass.** INSPECTED at `8c0cbad`: a read in full of every
tracked text file other than source code, fixtures and historical records,
in seven slices (the fourth redone in four parts): 89 files, each with its
hits. The files: `.cargo/config.toml`, `.claude/settings.json`, the six
skills under `.claude/skills/`, `.config/nextest.toml`, `.editorconfig`,
`.gitattributes`, `.github/CODEOWNERS`, the four files in
`.github/ISSUE_TEMPLATE/`,
`.github/dependabot.yml`, `.github/pull_request_template.md`,
`.github/workflows/ci.yml`, `.gitignore`, `AGENTS.md`, `AI.md`,
`CLAUDE.md`, `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `Cargo.toml`,
`LICENSING.md`, `README.md`, `REUSE.toml`, `SECURITY.md`,
`TRADEMARKS.md`, `clippy.toml`, the fifteen `Cargo.toml` and `clippy.toml`
files under `crates/`, `deny.toml`, `docs/README.md`, every file in
`docs/adr/`, `docs/coding-standards.md`, `docs/provenance.md`,
`docs/research/README.md`, every file in `docs/specs/`,
`docs/workflow.md`, `fuzz/Cargo.toml`, `fuzz/deny.toml`,
`fuzz/rust-toolchain.toml` and `rust-toolchain.toml`.

**Read by the author.** INSPECTED at `8c0cbad`, read in full: every file
this change edits, `README.md`, ADR 0001 and `docs/adr/template.md`. Read at
each hit and its section, with the discovery pass's full read: every
other file of the inventory. `docs/specs/README.md`: read in full except
the register rows, of which E61, E62 and E70 to E74 were read.

**Inventory.** Put there by: S, a search hit (its keys); K, property 7's
list of known restatements in issue #279; D, the discovery pass. Rules:
R1 to R4 as above; NR, a "not read" note; NC, a "contains no code from"
statement; SA, the similarity audit; P, a pointer to ADR 0001.

*Active instructions and descriptions, changed in this pull request.*
Each edit is in the file's own voice. PROPOSED until the review rounds
close.

| File | Put there by | What it states or points to | Disposition |
|---|---|---|---|
| `AGENTS.md` | S, K, D | R1, R2, R3, P: "Don't copy" and the "Start here" pointer | Updated: the "Don't copy" rule gains the two sources, the no-read rule, the allowed sources and measurement; "Start here" points to ADR 0007 too |
| `CONTRIBUTING.md` | S, K, D | R1, R2, R3, P: "Don't copy" | Updated: the stricter rule for the two sources; people who know the kernel's FUSE code stay welcome |
| `AI.md` | S, K, D | R1, P: the owner's provenance check | Updated: the check covers the two sources |
| `.github/pull_request_template.md` | S, K, D | R1, P: the contributor's statement | Updated: the statement covers the two sources |
| `.github/ISSUE_TEMPLATE/design.yml` | S, K, D | R1, R3, P | Updated: do not quote or name the two sources' internals |
| `docs/specs/README.md` | S, K, D | R1 to R4, NR, P: "Sources and provenance" (heading, opening, rule 3), register rows E62 and E70, published conformance corpora, point 1 | Updated: heading and opening name ADR 0007; rule 3 gains a bullet; rows E62 and E70 point to ADR 0007; the corpora's "Nothing from" list gains the two sources |
| `docs/specs/fuse-codec.md` | S, K, D | NR: section 12 | Annotated: the two sources are never read for it (ADR 0007), and open questions are measured |
| `docs/specs/vfs-contract.md` | S, K, D | NR: section 12 | Annotated: the two sources are never read for it (ADR 0007) |
| `docs/research/README.md` | S, K, D | R1, R2, R4, P | Updated: no note reads or names the two sources; FUSE questions are measured |
| `docs/adr/README.md` | S, K, D | R1, NC, P: the firm rule's wording; ADR 0001's index row | Updated: the firm rule names ADRs 0001 and 0007; a row for 0007, `proposed`. ADR 0001's index title is unchanged: it describes ADR 0001's own content, which is not rewritten; the row's status column changes at acceptance (criterion 3, PROPOSED) |
| `docs/adr/0002-ai-use-and-attribution.md` | S, K, D | R3, R4, P: "Provenance of AI output", the brief rule | Annotated: one sentence after the brief rule points to ADR 0007; a correction entry in its Review section. Its decision is unchanged |
| `.claude/skills/review-lanes/SKILL.md` | S, K, D | R1, R3, SA, P: brief template, item 7 | Updated: briefs never include, name or send a lane to the two sources; a FUSE brief states the exclusion; no audit against them |
| `.claude/skills/rust-review/SKILL.md` | S, K, D | R1, P: item 5, and the opening pointer | Updated: item 5 covers the two sources; the opening names ADR 0007. Item 18's "never C Rx, ADR 0001" is linking, unchanged |
| `.claude/skills/phase-lifecycle/SKILL.md` | S, K, D | R2, R4, P: research | Updated: research never reads the two sources; FUSE questions are measured |
| `.claude/skills/land-change/SKILL.md` | S, D | R1, P: the contributor's statement | Updated, as the pull request template |
| `.claude/skills/wire-format/SKILL.md` | S, D | R2, P: the spec's sources | Annotated: "ADRs 0001 and 0007". Its test-data pointer (line 53) is "Test tools and test data", unchanged |
| `README.md` | S, K, D | NC, R1, P: the Licence section | Updated: the statement names the kernel's FUSE implementation and libfuse. The order-of-work pointer (line 164) is rxkad's specification route, AFS source, unchanged |
| `LICENSING.md` | S, K, D | NC, R1, R2, P | Updated, as `README.md`; the dependency pointer (line 72) is unchanged |
| `docs/provenance.md` | S, K, D | NC, R1, P | Updated, as `README.md` |

*Not changed.* Each states or points to a part of ADR 0001 this ADR
leaves unchanged, states the rule in terms that stay true under it, or is
a record of what was read for one document.

| File | Put there by | What it states or points to | Disposition, with reason |
|---|---|---|---|
| `docs/adr/0001-licence-and-dont-copy.md` | S, K, D | R1 to R4, SA, NC: the superseded ADR | Annotated by its status line at acceptance (property 6; criterion 3, PROPOSED). Its text is not rewritten |
| `docs/adr/0004-architecture.md` | S, D | R1, R2, P: anti-goals, constraint 5, the clean-room rule as a Firm class; Review entries | Unchanged: it states the rule for AFS implementations, or in general terms ("never from another implementation's code") that stay true; its pointers reach ADR 0001, whose status line names ADR 0007 at acceptance. Review entries: historical |
| `docs/adr/0004-architecture-1-core.md` | S, D | R2, R4, P: C6; libfuse material | Unchanged: C6, point 3's route is for rxkad (AFS source); C6, points 1 and 2, point to ADR 0001 as a whole. The libfuse uses rest on allowed sources ("libfuse material in live use", below) |
| `docs/adr/0004-architecture-2-os-layers.md` | S, D | P (distribution, test tools), L19, point 1 (SMB); libfuse material | Unchanged: the pointers are to unchanged parts; L19 concerns SMB implementations. The libfuse uses rest on allowed sources ("libfuse material in live use", below); line 2039 is a rejected alternative, rule 21 |
| `docs/adr/0004-architecture-3-operations.md` | S, D | R1, R2, R4, P: Context, O15, O22, point 8, O45, O48, O50 | Unchanged: "ADR 0001's rule" and the test-data and rxkad pointers reach ADR 0001; none states a closed list of barred sources |
| `docs/adr/0004-architecture-4-negotiation.md` | S, D | R2, R4, NR, P: N25, point 5; N31 | Unchanged: both concern AFS sources and observation of AFS servers |
| `docs/adr/0005-ironafs-os.md` | S, D | P: System Libraries, "Out of scope" (the kernel is not linked), "Releases"; "not read for this ADR" about documents | Unchanged: unchanged parts of ADR 0001; the platform classification stays whole (decision 1, point 3) |
| `docs/adr/0006-rx-unprotected-packets.md` | D | R2: facts-only citation of the Rx draft | Unchanged: a citation practice for an AFS document, no rule about these sources |
| `docs/adr/template.md` | D | "the don't-copy rule" as an example of a Firm decision | Unchanged: it names the rule's class, not its content; `docs/adr/README.md`'s wording, which it points to, is updated |
| `docs/specs/template.md` | D | "No other implementation's source" (sources section) | Unchanged: true and general, and it points to `docs/specs/README.md`, "Sources and provenance", which is updated |
| `TRADEMARKS.md` | D | a pointer to `README.md`'s Licence section | Unchanged: the section it points to is updated |
| `docs/workflow.md` | S, D | P: "no C Rx: ADR 0001"; rxkad's specification route | Unchanged: linking and AFS source |
| `docs/coding-standards.md` | S, D | P: fixtures "reduced under ADR 0001" | Unchanged: "Test tools and test data" |
| `.gitignore` | S, D | P: raw test material | Unchanged: "Test tools and test data" |
| `deny.toml`, `fuzz/deny.toml`, `.claude/skills/add-dependency/SKILL.md` | S, D | P: the dependency policy | Unchanged: "Dependencies" |
| `crates/xtask/src/cell.rs` | S (author's re-run only) | P: "Test tools and test data" (line 9) | Unchanged: an unchanged part |
| `docs/specs/callbacks.md`, `keepalive-and-server-time.md`, `directory-format.md`, `dns-client.md`, `rx.md`, `wire-time.md`, `vl-fs-read.md`, `volume-incarnation.md`, `xdr.md` (all in `docs/specs/`) | S, D | R1, R2, R4, NR, P: quotations of ADR 0004, C6 and N31; a "Don't copy" source row; "What was not used" | Unchanged: each is an AFS, Rx or DNS specification's record of what was read for it, and the decisions it keeps; none concerns FUSE, and each statement stays true |
| `docs/specs/testing.md` | S, D | P, NR: corpora and synthetic inputs; its source list | Unchanged: "Test tools and test data" and "Third-party material"; a record of what was read |
| `docs/specs/local-ipc.md`, `local-ipc-resources.md`, `local-ipc-windows.md`, `seams-and-scheduling.md`, `config-schema.md` (all in `docs/specs/`) | D (search hits on other lines only) | NR: "no other implementation's source" was read or used; config-schema's source list | Unchanged: records of what was read for each; none concerns FUSE |
| `crates/xtask/tests/fixtures/trailers/41c3ab1.txt`, `ce1cb25.txt` | S | NC, P: copies of commit messages | Unchanged: test fixtures that hold historical commit messages |

*Historical records,* never rewritten. Search hits with a match in the
sense searched for: `docs/research/2026-11-18-driverless-afs-clients.md`,
`2026-11-18-licence-options.md`, `2026-11-19-macos-options.md`,
`2026-11-19-windows-cloud-files.md`,
`2026-11-19-windows-unc-without-a-driver.md`,
`2026-11-20-kernel-code-and-user-space.md` (all in `docs/research/`);
and in `docs/reviews/`: `2026-11-18-first-public-tree.md`,
`2026-11-19-research-refute-check.md`, `2026-11-20-adr-0004-claims.md`,
`2026-11-20-kernel-code-research.md`, `2026-11-20-pre-public-tidy.md`,
`2026-11-21-commit-message-errata.md`, `2026-11-21-m1-close-sweep.md`,
`2026-11-21-m2a-01-xdr-spec.md`, `2026-11-21-m2a-07-wire-time.md`,
`2026-11-21-m2a-11-remainder.md`, `2026-11-21-m2a-14-xdr.md`,
`2026-11-21-m2a-45-fuzz.md`, `2026-11-21-m2a-55-rx.md`,
`2026-11-21-m2a-56-directory-format.md`,
`2026-11-21-m2a-57-os-parts-bc.md`, `2026-11-21-m2a-64-corpora.md`,
`2026-11-21-m2a-65-vl-fs-read.md`, `2026-11-21-m2a-66-callbacks.md`,
`2026-11-21-m2a-71-seams.md`, `2026-11-21-m2a-78-incarnation.md`,
`2026-11-21-m2a-81-keepalive.md`, `2026-11-21-m2a-93-config-schema.md`,
`2026-11-22-gemini-security-seat.md`,
`2026-11-27-173-seam-fixture-errors.md`,
`2026-11-27-213-c4-disk-amendment.md`,
`2026-11-27-48-sol-xhigh-code-calibration.md`,
`2026-11-28-consistency-rescan.md`, `2026-11-28-m2a-71-c1-wake-bound.md`,
`2026-11-28-spec-status-issue-briefs.md` and
`2026-11-30-265-readme-refresh.md`. ADR Review sections (ADRs 0001, 0002,
0004, 0005 and 0006) are historical in the same way. The claim record's
libfuse rows are kept (decision 1, point 2; "How this relates to ADR
0004").

*Other search hits,* where a key matched inside another word or number,
or in another sense: `.github/workflows/ci.yml`, `SECURITY.md`,
`Cargo.toml`, `clippy.toml`, `crates/ironafs-time/clippy.toml`,
`crates/ironafs-xdr/clippy.toml` (the names in `doc-valid-idents`),
`crates/ironafs-os/Cargo.toml`, `rust-toolchain.toml`, the eleven
fixtures under `crates/ironafs-xdr/tests/fixtures/reject/` (hex values),
`docs/research/2026-11-18-platform-support.md`,
`2026-11-18-project-layout-and-tests.md` and
`2026-11-28-baton-replay-spike.md` (in `docs/research/`), and the
`docs/reviews/` records whose only hits are "supported", "reported" and
the like: the other 46 files with a hit there. No decision needed beyond
this one; none states or points to a superseded rule.

**Found by the discovery pass and by no search.** Each is a sign the
search keys need widening, and the pre-landing sweep adds the keys named:
`docs/adr/template.md` and the hyphenated "don't-copy"; `docs/specs/template.md`,
`local-ipc.md`, `local-ipc-resources.md`, `local-ipc-windows.md` and
`seams-and-scheduling.md` ("implementation's source", "were read", "is
used"); `TRADEMARKS.md` (a pointer to the README's Licence section, which
no key names); `docs/adr/0006-rx-unprotected-packets.md` ("for facts
only"). Also, the searches left out Rust source files (above).

**libfuse material in live use.** Every use found rests on an allowed
source (decision 1, point 2), so none carries a measurement gap and none
needs a blocker link. The lines that cite those rows or name libfuse:
ADR 0004, part 1, lines 20 to 22, 570, 624, 905, 1059 to 1063 and 2086;
part 2, lines 17, 39 to 60, 73 to 81, 257, 280, 303, 325 to 328, 345 to
348, 376, 377, 412, 2032, 2034 and 2039 (a rejected alternative); part 3,
line 841; part 4, lines 91 to 93, 1484, 1497 and 1798; and
`docs/specs/fuse-codec.md`, lines 404 and 778. The rows they cite: DES-023, DES-024, DES-026,
DES-029 to DES-032 (public header files), DES-035 (man page), DRV-065,
DRV-066, DRV-069, DRV-070 (published API documentation) and DRV-072
(published README). Research notes and the claim record that cite libfuse
are historical. The pre-landing sweep checks this list again (criterion
3).

**Per actor.** For each changed rule (R1 to R4 for the two sources, and
decision 2):

- **The maintainer's session** reads `AGENTS.md` (through `CLAUDE.md`), the
  skills, `docs/specs/README.md` and `docs/research/README.md`: each
  states the new rule. Its briefs follow the `review-lanes` template, which
  now carries the exclusion. Its private instructions are not tracked and
  NOT INSPECTED here; `AI.md` says the rules they carry out are the public
  ones.
- **Contributors and their agents** read `AGENTS.md`, `CONTRIBUTING.md`,
  the pull request and design-question templates and the `land-change`,
  `rust-review`, `phase-lifecycle` and `wire-format` skills: each states
  or points to the new rule. The statement a contributor makes in a pull
  request covers the two sources.
- **Bots:** Dependabot proposes dependency updates under the unchanged
  dependency policy (`.github/dependabot.yml`), and CI runs the checks
  (`.github/workflows/ci.yml`); neither reads, fetches or briefs any
  source, and no `xtask` check implements the barred list. No change.
