<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0007: The don't-copy rule for FUSE: the kernel's implementation is not read

Status: accepted (2026-11-30), by the owner, after the review rounds
recorded below up to the accepted head `ec4ce49`; the rounds after
acceptance are recorded below too. Raised in issue #279. Class P, with the owner's decision.
Partly supersedes [ADR 0001](0001-licence-and-dont-copy.md) and
[ADR 0004](0004-architecture.md) (N31, point 2): the parts named under
"What it supersedes", 2026-11-30. Everything else in ADR 0001 and ADR
0004 stands.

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
- **ADR 0004, N31 (Firm), "Evidence for any wire fact",** point 2: a wire
  fact is "never from implementation history, interface-definition files,
  generated definitions, or live-cell captures holding credentials or
  private data" (`docs/adr/0004-architecture-4-negotiation.md`). The
  point has no qualifier. `docs/specs/README.md`, rule 14, applies it to
  every wire fact, and register row E54 applies it to a published draft's
  type-definition sections. Since 2026-11-21 the FUSE codec has taken its
  layouts from E70 and E71, and names and numbers from E74 (with which
  errno headers each architecture uses); the register calls those
  headers interface definitions the kernel publishes to user space: a
  tension with N31's wording on `main` before this proposal. Decision 3 resolves it.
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
   - the kernel's UAPI tree, as the register of editions records it
     (E70, E71, E74): its headers, and the build manifests in that tree
     that say which headers an architecture uses; a new edition is registered as a new row before it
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
   with web access is not sent to them. No IronAFS text names their
   files, functions or internal identifiers either. Naming the two
   excluded categories, as this ADR and a brief's exclusion do, names
   nothing inside them. Records written before this ADR was accepted (the
   review records in `docs/reviews/`, the research notes in
   `docs/research/`, and the Review sections of earlier ADRs) are not
   rewritten; where one names such a file, it stays as written, and new
   text does not repeat or quote the name.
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

### 3. The kernel's UAPI headers are a route for FUSE wire facts

**Firm** (it changes a Firm decision, ADR 0004, N31).

1. ADR 0004, N31, point 2, does not bar one class of files: the interface
   headers an operating system publishes to user space, and the
   manifests published with them that say which of them an architecture
   uses, each once the
   register of editions records it with allowlisted passages and does not
   record it as "not a source of wire facts" (as row E63 does, point 3).
   The class is open: a header of that kind becomes a member when it is
   so registered. Its members at this writing are rows E70, E71 and E74. They are DOCUMENTATION
   (`docs/specs/README.md`, "Sources and provenance", rule 2), and their
   allowlisted passages are allowlisted specification passages under
   N31, point 1.
2. Every other part of N31, point 2, stands as written: implementation
   history, every interface-definition file outside that class (AFS and
   Rx interface definitions among them, and the type-definition sections
   of published AFS and Rx drafts, as register row E54 excludes them),
   generated definitions, and live-cell captures holding credentials or
   private data are never a route for a wire fact. N31's points 1 and 3
   are unchanged.
3. The macOS SDK headers of register row E63 are registered, but that
   row records them as "not a source of wire facts", so they are outside
   the class of point 1 and no wire fact is taken from them.

Why: the owner's decision of 2026-11-30. Decision 1, point 2, names the
UAPI headers as an allowed source of FUSE facts, and the FUSE codec has
used them since 2026-11-21 (layouts from E70 and E71, names and numbers
from E74); N31, point 2, read as
written, bars them. A Firm decision changes only by a superseding ADR
(`docs/adr/README.md`), so this ADR states the change rather than reading
a qualifier into N31.

### What it supersedes

In ADR 0004, part 4, N31, point 2, to the extent decision 3, point 1,
says: it no longer bars the interface headers an operating system
publishes to user space, or the manifests published with them that say
which of them an architecture uses, once the register records them as
point 1 describes (E63's headers stay outside). Everything else in N31
stands (decision 3, points 2 and 3).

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
- **N31** (Firm): point 2 is partly superseded by decision 3, and the
  rest stands. `docs/specs/README.md` says so beside its two restatements
  of N31 (rules 3 and 14). ADR 0004's status line and its index row say
  so at acceptance.
- **The constraint on sources** (overview, constraint 5) and, in part 3,
  the project rules of the Context and O22, point 8, point to this ADR
  beside ADR 0001. Those pointers are a correction that changes no
  decision of ADR 0004; decision 3 separately supersedes N31, point 2,
  as ADR 0004's overview records.

## Consequences

- The rule is stated where agents and contributors read it: `AGENTS.md`,
  `CONTRIBUTING.md`, `AI.md`, the pull request and design-question
  templates, the `review-lanes`, `rust-review`, `phase-lifecycle`,
  `land-change` and `wire-format` skills, `docs/specs/README.md`,
  `docs/research/README.md`, `docs/adr/README.md`, and ADRs 0002 and
  0004 at the points that state the source rule. Register row E70's
  note and the FUSE codec's source list now point to it. The Review
  section lists every file and its disposition.
- A FUSE question the published interface does not answer costs a
  measurement on a Linux venue (`docs/workflow.md` §5), not a lookup. The
  FUSE codec's open questions Q1 to Q4 (`docs/specs/fuse-codec.md`,
  section 13) each name the observation that would settle them; Q1's
  entry-type values and Q4's answer to a refused INIT gain theirs in this
  change.
- Where a measurement gates work, the measurement issue is linked as a
  blocker of the first work that depends on it (`docs/workflow.md` §3,
  step 3).
- It rules out a mechanical or read-through similarity audit of the FUSE
  layer against these sources (decision 2), the specification-from-source
  route for them, and any brief or text that names their internals.
- The statements that IronAFS "contains no code from" other
  implementations (`README.md`, `LICENSING.md`, `docs/provenance.md`) also
  name the kernel's FUSE implementation and libfuse.
- The FUSE codec's layouts from E70 and E71, and its names and numbers
  from E74, rest on decision 3. AFS
  and Rx wire facts keep N31 as it was.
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
- **Read N31, point 2, as covering only AFS and Rx interface
  definitions,** without superseding it. Not taken: N31 states no such
  limit, register row E54 applies the point beyond any implementation's
  files, and a Firm decision changes only by a superseding ADR.
- **Rest the rule on the code's licence.** Not taken: the licence is NOT
  INSPECTED, and ADR 0001's reasons hold whatever it is.

## Review

The owner accepted this ADR's text on 2026-11-30, at SHA-256
`3b0916468352` (head `ec4ce49`). The dated acceptance edits (this ADR's
status; ADR 0001's status line and its index row, "partly superseded by
0007"; ADR 0004's status line and its index row, "partly superseded by
0007 (N31, point 2)") are made in the commit that follows that head
(`81514f7`); ADR 0004, part 4's status line and its note at N31 are
made in the commit after it (`a3b665a`).
Correction (fix round 6): the status line said the owner accepted this
ADR "after the review rounds recorded below", but the whole-change reads
and the fix rounds that follow them came after acceptance. It now says
the acceptance followed the rounds up to `ec4ce49`; the acceptance date
is unchanged.
The review rounds (issue #279, criterion 2) and the supersession sweep
repeated before landing, on the head that carries those edits (criterion
3), are recorded here.

### Review rounds

Class P (`docs/workflow.md` §1). The author is Claude (one Claude Opus
5.5 subagent), so the required seats are GLM, the first reviewer for
Claude's work, and GPT read-only, the family that did not write the
contract. Both ran on the standard tier for class P reviews (§2, "Model
routing"): GLM 5.4, high, through the GLM lane; GPT-6.2 Sol, high,
through the codex CLI. The judgement seat ran on the strongest row:
DeepSeek Flash, max. Every run up to and including the first
whole-change read passed its did-it-run check (served model and effort
read from the lane's log, check code and end marker echoed).
GLM 5.4 at high is calibrated on IronAFS for document review
([record](../reviews/2026-11-27-48-glm54-document-calibration.md));
GPT-6.2 Sol at high and DeepSeek Flash at max are not, and their
verdicts below carry "uncalibrated on IronAFS". No lane reported quota
headroom.

| Round | Seat, served model, effort, route | Range | Verdict (blockers, majors, minors) |
|---|---|---|---|
| Review | GLM, `glm-5.4`, high, GLM lane | `8c0cbad..76e1709` | FAIL (0, 1, 2) |
| Review | codex, `gpt-6.2-sol`, high, codex CLI | `8c0cbad..76e1709` | FAIL (0, 7, 1), uncalibrated on IronAFS |
| Fix round 1, verification | GLM, as above | `76e1709..3f013ce` | PASS (0, 0, 3) |
| Fix round 1, verification | codex, as above | `76e1709..3f013ce` | FAIL (0, 2, 2), uncalibrated on IronAFS |
| Judgement (N31) | deepseek, `deepseek-flash`, max | at `3f013ce` | ruling A, uncalibrated on IronAFS |
| Fix round 2, verification | GLM | `3f013ce..40328ba` | PASS (0, 0, 6) |
| Fix round 2, verification | codex | `3f013ce..40328ba` | FAIL (0, 2, 3), uncalibrated on IronAFS |
| Fix round 3, verification | GLM | `40328ba..bda0508` | FAIL (0, 2, 3) |
| Fix round 3, verification | codex | `40328ba..bda0508` | FAIL (0, 1, 2), uncalibrated on IronAFS |
| Fix round 4 (record only), verification | GLM | `bda0508..d325e13` | PASS (0, 0, 2) |
| Fix round 4 (record only), verification | codex | `bda0508..d325e13` | FAIL (0, 1, 3), uncalibrated on IronAFS |
| Fix round 5 (record only), verification | GLM | `d325e13..b83fb8d` | PASS (0, 0, 2; both fixed in round 5) |
| Fix round 5 (record only), verification | codex | `d325e13..b83fb8d` | FAIL (0, 1, 0), uncalibrated on IronAFS |
| Scoped check of group A5's clause | codex | `b83fb8d..eeb5c52` | FAIL (0, 3, 0), uncalibrated on IronAFS |
| Scoped check of the per-line hit list | codex | `eeb5c52..ec4ce49` | PASS (0, 0, 0), uncalibrated on IronAFS |
| Whole-change read, fresh session | codex | `15e3f40..5a07493`, tree `81558efa` | FAIL (1, 5, 1), uncalibrated on IronAFS |
| Refutation (H5, the move to #287) | deepseek, `deepseek-flash`, max | on H5, after the whole-change read | the move STANDS, with one condition (below), uncalibrated on IronAFS |
| Fix of the whole-change read's findings, verification | GLM | `b83fb8d..6e3cf75` | FAIL (0, 2, 4) |
| Whole-change read, second fresh session | codex | `15e3f40..6e3cf75`, tree `b46406c8` | FAIL (1, 5, 1), uncalibrated on IronAFS |
| Fix round 6, verification | GLM | `6e3cf75..f15c018` | PASS (0, 0, 6), and one more minor inside a finding it marked fixed |
| Whole-change read, third fresh session | codex | `15e3f40..f15c018`, tree `b70b819d` | FAIL (0, 5, 1), uncalibrated on IronAFS |
| Fix round 7, verification by the third whole-change reader, in that reader's session | codex | `f15c018..bc6da05`, tree `be97ed8e` | FAIL (0, 1, 1): its five majors and its minor fixed or plainly stated; the one major is step 8's, a fresh whole-change read is owed after a change of substance; uncalibrated on IronAFS |
| Fix round 7, verification, in the session of GLM's round 6 verification | GLM | `f15c018..bc6da05` | PASS (0, 0, 2) |
| Fix round 8 (record only, owner-permitted), check | GLM | `bc6da05..1dd2386` | PASS (0, 0, 3) |
| Whole-change read, fourth fresh session | codex | `15e3f40..1dd2386`, tree `227af2e3` | FAIL (0, 4, 2), uncalibrated on IronAFS |
| Fix round 9 (owner-permitted), check | GLM | `1dd2386..b57d6c4` | PASS (0, 0, 3) |
| Whole-change read, fifth fresh session | codex | `15e3f40..b57d6c4`, tree `0ba4605d` | FAIL (0, 2, 2), uncalibrated on IronAFS |
| Fix round 10 (owner-permitted), verification by the fifth whole-change reader, in that read's session; closes step 8's gate by the owner's decision (below) | codex | `b57d6c4..7df670b`, tree `3f158142` | PASS (0, 0, 1): its four findings fixed, the second major by the owner's disposition; uncalibrated on IronAFS |
| Fix round 10, verification; closes the gate with the row above | GLM | `b57d6c4..7df670b` | PASS (0, 0, 1): its three round-9 minors fixed |

Fix round 9 (owner-permitted) answers the findings of the fourth
whole-change read and of GLM's check of fix round 8; fix round 10
(owner-permitted) answers those of GLM's check of fix round 9 and of
the fifth whole-change read. No whole-change read follows fix round 10:
by the owner's decision of 2026-11-30 (below), a named departure from
`docs/workflow.md` §3, step 8, the gate closes on the last two rows,
two verifications of round 10's diff. Both passed, each with one
minor: the reader's, that this section spoke of those two results as
already in; GLM's, that the owner's disposition (below) named rounds 3
to 7 where the stated gap reaches further. Both are fixed in the
record-only commit that records these results, which is review-only
bookkeeping (ADR 0002). Every other part of this section that mentions
the reads after the last fix round points here.

The rows after the first whole-change read ran on the same models and
effort as the rows above them for the same seat (GLM 5.4, high; GPT-6.2
Sol, high; DeepSeek Flash, max). Their did-it-run checks are not
recorded here. The second and third whole-change reads' pins (base,
head and tree) are those their briefs gave, from the controller's
retained round records. The fourth read's pins, and the range of GLM's
check of fix round 8, are those given with their findings to fix
round 9; the fifth read's pins, and the range of GLM's check of fix
round 9, are those given with their findings to fix round 10.

**How the findings are tagged.** Each finding below carries its
severity, its origin and its kind (`docs/workflow.md` §3, step 7).
Origin: *raised*, in text the round's reader saw for the first time;
*new in round N*, in text that fix round N wrote; *carried*, a finding
still open from an earlier round. Kind: *contract* (a rule or decision
this change sets), *consistency* (a restatement or part that disagrees
with another), *record* (this Review section's account of its own
searches, reads and reviews; "other" in the workflow's list). No
finding of kind correctness or missing mechanism was recorded. The kinds
were assigned in fix round 6, and for the third whole-change read in fix
round 7, from the findings as recorded here. The origins of GLM's
findings in fix rounds 1 to 5 are GLM's own: its output marks each
finding introduced, fixed or partly fixed (the controller's retained
round records); fix round 7 recovered round 3's from them. GPT's output
in those records carries no such mark: an origin given for a GPT
finding is inferred from what the finding says about the round's text,
and where that does not show it, the origin reads "not recorded".

**Acceptance evidence.** Every fix in this ADR is a wording or record
fix with no runtime change, so its evidence is the corrected text and
the source or disposition that establishes it (step 7). For each
concluded fix round, the verifying seats were given the round's diff
(the range in the table) and the findings it answered. The controller's
retained round records hold each seat's brief; this record establishes
what those briefs gave (the range and the findings answered) and each
seat's verdict, but not the seats' own reading beyond what their outputs
cite. The question each brief put is not recorded here. The per-fix
evidence each verifying seat received beyond the diff and the findings
was not retained, and the owner accepted the round record as it stands
with that gap (the owner's disposition of 2026-11-30, below). What each
seat's verdict says about each answered finding, from the controller's
retained round records; where a seat's output gives no verdict on a
finding, it is said here that none is recorded:

- fix round 1, `76e1709..3f013ce`: GLM, PASS; its retained findings are
  three new minors, so its verdict on each review finding is not
  recorded, and GLM raised none of its own review findings again. GPT,
FAIL: its review major on
  the interface-definition rule stays open in a new form (the round's
  reading of N31), and GLM's review major on full reads stays open
  (GPT's second major); its verdict on each other review finding is not
  recorded, and none was raised again;
- fix round 2, `3f013ce..40328ba`: GLM, PASS: each of its three round-1
  minors marked fixed. GPT, FAIL: its N31 major is answered by decision
  3, whose wording it then finds wanting (new major); its verdict on
  each other round-1 finding is not recorded;
- fix round 3, `40328ba..bda0508`: GLM, FAIL: GPT's round-2 search major
  marked partly fixed (the nine N31 keys done, ADR 0004's number not
  searched). GPT, FAIL: the nine-key search accounts for the paths it
  returned (accepted), the number search is missing (open); the PLT-M10
  disposition now names the evidence still needed (accepted), and
  PLT-031's does not (open). Each other verdict is not recorded;
- fix round 4, `bda0508..d325e13`: GLM, PASS, two new minors. GPT, FAIL:
  both ADR 0004 number searches reproduce (accepted), but the hit
  groups do not cover every hit (open). Each other verdict is not
  recorded;
- fix round 5, `d325e13..b83fb8d`: GLM, PASS: both its round-4 minors
  marked fixed at `b83fb8d`. GPT, FAIL: group A5 still omits general
  references to ADR 0004 (open). The scoped check of A5's one added
  line (`b83fb8d..eeb5c52`), FAIL, three more kinds of hit unnamed; the
  scoped check of the per-line hit list (`eeb5c52..ec4ce49`), PASS,
  which closed the finding;
- the fix of the whole-change read's findings, `b83fb8d..6e3cf75`: GLM,
  FAIL (0, 2, 4), and the second whole-change read, FAIL (1, 5, 1),
  merged into the ten findings below: H1 and H3 stay open (items 2 and
  5), and edits B and C stand but were not carried into the
  restatements (item 3). The verdict on each of H2, H4, H6 and H7 is
  not recorded, and none was raised again;
- fix round 6, `6e3cf75..f15c018`: GLM, PASS: item 3 marked fixed, with
  a minor inside it; its verdict on each other item is not in the
  retained records this round used. The third whole-change read, FAIL:
  items 2, 3 (as it reaches the supersession summary and the seven
  quotation headings), 4, 5 and 6 stay open in the forms its findings
  give (below); its verdict on items 1 and 7 to 10 is not recorded;
- fix round 7, `f15c018..bc6da05`: the third whole-change reader, in
  its own session, FAIL: its five majors and its minor fixed or plainly
  stated; one major stays, step 8's gate (item 1). GLM, PASS. The three
  minors (below) were fixed in fix round 8;
- fix round 8, `bc6da05..1dd2386`: GLM, PASS, with three new minors;
  it marks both of its own round 7 minors fixed. The fourth
  whole-change read, FAIL, four majors and two minors (below); its
  verdict on each earlier finding is not recorded;
- fix round 9, `1dd2386..b57d6c4`: GLM, PASS, with three new minors
  (below); its verdict on each answered finding is not in the findings
  given to fix round 10. The fifth whole-change read, FAIL, two majors
  and two minors (below); its verdict on each earlier finding is not
  recorded.

Fix round 9's evidence is its corrected text and the owner's ruling on
E74 (below). Fix round 10's is its corrected text, the owner's ruling on
E74, the owner's decision of 2026-11-30 (below) and the source checks
its entries name; both of its verifications passed ("Review rounds",
above). The briefs themselves are held with the
maintainer's records, not here.

**Findings and their dispositions,** by round:

- **Review.** All *raised*. GLM: the read record overclaimed full reads
  and did not name the discovery readers (major, record); the
  per-actor sentence named a skill that states no rule (minor,
  consistency); the register rows were not read in full (minor,
  record). GPT: the guide's interface-definition rule against the UAPI
  allowance (major, contract); the FUSE codec's Q1 and Q4 without a
  named measurement (major, contract); ADR 0004's broad source
  instructions not pointed to this ADR, the brief template's naming
  rule, and the provenance checks in `AI.md` and `rust-review` (majors,
  consistency); the discovery record's gaps (excluded data files, the
  reader unnamed), the per-actor trace and the bots' claim (majors,
  record); the search commands and the discovery-only list (minor,
  record). All answered in round 1 (its verdicts, above). The
  interface-definition finding's first fix read a qualifier into N31
  and was reopened below, and GLM's major on full reads was carried
  (below).
- **Fix round 1.** GLM: three minors, *new in round 1*: the
  historical-records sentence and the platform-support note (record),
  an incidental hit left unnamed (record), two readings of N31, point 2
  (consistency); all fixed in round 2. GPT: the round narrowed Firm N31
  by reading (major, *new in round 1*, contract), sent to the judgement
  seat; the read record still deferred full reads (major, *carried*
  from GLM's review major, record), recorded as owed by criterion 3 and
  done there; the cargo-fuzz step missing from the bots' trace, and the
  search marker (minors, origin not recorded, record), fixed.
- **Judgement (N31).** The question: does N31, point 2, bar the
  kernel's registered UAPI headers? Position B, the round-1 fix, which
  GLM's verification passed with a minor on the two readings: point 2
  concerns AFS and Rx interface-definition files, so the registered
  UAPI headers fall outside it and no supersession is needed. Position
  A, GPT's major on that fix: point 2 states no qualifier, so the fix
  narrowed a Firm decision by reading. Ruling A. The owner then decided
  to supersede the point: decision 3. A check of the sources by the
  controller before the ruling, or before asking the owner, is not
  recorded. The controller's check, made on 2026-11-30 during fix
  round 7, at `main`'s `15e3f40`: it read N31 in
  `docs/adr/0004-architecture-4-negotiation.md` (heading "N31. Evidence
  for any wire fact"), whose point 2 reads "Never from implementation
  history, interface-definition files, generated definitions, or
  live-cell captures holding credentials or private data", with no
  qualifier, and whose point 3 concerns older published AFS documents;
  register rows E70 and E74 in `docs/specs/README.md`, each of which
  describes its headers as read as interface definitions; and row E54,
  which excludes a published draft's type definitions by name, citing
  ADR 0004, N31, point 2. These support ruling A. Before that, the
  author of fix round 6 re-checked the sources at `6e3cf75`:
  N31, point 2 (`docs/adr/0004-architecture-4-negotiation.md`, "N31.
  Evidence for any wire fact") reads "Never from implementation
  history, interface-definition files, generated definitions, or
  live-cell captures holding credentials or private data", with no
  qualifier; register row E54 applies the point to the type-definition
  sections of a draft published through the IETF, which are no
  implementation's files. Both support ruling A.
- **Fix round 2.** GLM: six minors; three already fixed, and three *new
  in round 2* (the correction sentence about ADR 0004, consistency; the
  reject fixtures' reader, record; E54's attribution, record), fixed in
  round 3. GPT: decision 3 dropped N31's capture qualifier and left
  other interface definitions implicit (major, *new in round 2*: decision
  3 was written in that round, contract); no search for N31 or ADR
  0004's number (major, *new in round 2*, the searches decision 3 needs,
  record), partly fixed in round 3, which added the nine N31 searches,
  and closed in round 4, which added the ADR 0004 number searches (the
  hit groups round 4 wrote are a separate finding, fix round 4, below;
  correction, fix round 10: this entry said "fixed in round 3"); three
  minors (read categories, record;
  E74's role, consistency; A1's wording, record; origin not recorded),
  fixed in round 3.
- **Fix round 3.** GLM: the seven annotated specifications recorded as
  unchanged and read in full (major, *new in round 3*, record); no
  search for ADR 0004's number (major, *carried*, record), fixed in
  round 4; three minors (E63 against the open class, consistency; a
  pointer, record; A1's wording, record; each *new in round 3*), fixed
  in round 4. GPT: the ADR 0004 number search (major, *carried*, record),
  fixed in round 4; two minors (PLT-031, record; the seven
  specifications' read scope, record; origin not recorded), fixed in
  round 4.
- **Fix round 4.** GLM: two minors (the catch-all disposition of the
  `0004` hits; two inventory rows against the files' content; both
  record, *new in round 4*, as the hit groups were first written in
  that round), fixed in round 5. GPT: the hit groups did not cover every
  hit (major, *new in round 4*, record); three minors (Dependabot and
  decision 3; E63's membership test; PLT-031's two claims; record and
  consistency; origin not recorded), fixed in round 5.
- **Fix round 5.** GLM: its two minors were confirmed fixed. GPT: group
  A5 did not name general references to ADR 0004 (major, *carried*,
  record). One line was added and checked (FAIL: three more kinds of
  hit unnamed, *carried*, record); by the owner's decision, group A5
  became a rule by exclusion, backed by the per-line hit list, which the
  next check passed.
- **Whole-change read.** All *raised*, since the read covered the whole
  change for the first time. H1, the review rounds were not recorded
  (blocker, record): this subsection. H2, the candidate comparison was
  not recorded (major, record): "Candidate comparison", below. H3,
  criterion 4's run inventory and the follow-up without the exclusion
  (major, record): corrected below, and the owner accepted the FAIL as
  recorded (below). H4, the historical records that name barred files
  (major, contract): closed by edit A (below). H5, ADR 0004's PLT-031
  and PLT-M10 (major, consistency): moved to a follow-up issue, #287,
  not changed here; a refutation seat (DeepSeek Flash, max,
  uncalibrated on IronAFS) ruled that the move STANDS, since this ADR's
  decisions hold however the follow-up settles the two claims, with one
  condition: the follow-up keeps the split between what a registered
  header declares and what a running kernel offers. H6, row E74's build
  metadata (major, contract): closed by edits B and C (below). H7, rule
  3's scope and the `AGENTS.md` and `CONTRIBUTING.md` summaries (minor,
  consistency): fixed in that round. The severities given here for H1
  to H7 are inferred in fix round 6 from the read's counts (1, 5, 1)
  and the order in which this record lists them; the read's own
  severity for each is not recorded in this text.
- **Fix of the whole-change read's findings** (`f73cdb5` to
  `6e3cf75`), checked by GLM's verification and by the second
  whole-change read. The two reads' findings, merged into ten for fix
  round 6:
  1. no seat has passed the final tree (blocker from the second read,
     a minor from GLM; *raised*, record);
  2. the round history lacked finding tags and acceptance evidence,
     the convergence note its full data, and the N31 judgement its
     positions and source check (major; *carried* from H1; record);
  3. edits B and C were not carried into the live restatements of
     decisions 1 and 3 (major; *new in that fix*, as edits B and C were;
     consistency);
  4. the criterion 3 record stopped at `5a07493` though later commits
     changed paths, and the squash message described the 336 files
     inexactly (major; *new in that fix*, record);
  5. the criterion 4 inventory omitted runs (major from both; *carried*
     from H3, record);
  6. the sweep let a registered header settle the running kernel's
     LSEEK support, against the H5 condition (major; *raised*: no
     earlier round had it open, and the text predates the condition;
     consistency);
  7. criterion 4, item 6, said the ADR 0004 claim record names barred
     files (major from GLM; *raised*: the text dates from `4ea3074`;
     record);
  8. the status line's account of the review sequence (minor; *raised*;
     record);
  9. the acceptance-edits sentence omitted `a3b665a`, and the
     convergence note counted H4 to H6 but not H7 (minor; the first
     *raised*, the second *new in that fix*; record);
  10. the squash message's decision 1 paragraph, `AGENTS.md`'s naming
      rule, and the research guidance's measurement rule were narrower
      or stricter than decision 1 (minor; *raised*; consistency).
- **Fix round 6** (the owner's permission below), dispositions:
  1. open: it closes only when the reads that follow this round pass
     (Credit, below); the squash message names no reviewer credit until
     then;
  2. this subsection: the tags, the acceptance evidence, the N31
     judgement's positions and source check, the convergence note and
     this round's row;
  3. the manifests are named in `docs/specs/README.md`, rules 3 and 14,
     and row E74; ADR 0004, part 4's note at N31; the per-actor table;
     `AGENTS.md`; `CONTRIBUTING.md`;
  4. "Paths changed after the merge", below; the squash message
     describes the 336 files as the union they are;
  5. criterion 4's run list, with its scope (below);
  6. the PLT-031 and PLT-M10 entries ("Read by the author", below);
  7. criterion 4, item 6, with a correction note;
  8. the status line, with a correction note (above);
  9. the acceptance edits' commits (above), and the convergence note's
     count of H4 to H7;
  10. the squash message; `AGENTS.md`'s naming rule; the open-question
      option in `docs/research/README.md` and the `phase-lifecycle`
      skill.
- **Fix round 6's reads.** The third whole-change read (GPT): "What it
  supersedes" and the seven N31 quotation headings describe only
  headers, though decision 3 also admits the manifests (major, *carried*
  from item 3, contract); the PLT-M10 entry let the kernel's INIT offer
  establish LSEEK support (major, *new in round 6*, consistency); the
  N31 judgement's record lacks the controller's check (major, *carried*
  from item 2, record); the round record lacks per-fix acceptance
  evidence, some origins, and the controller's requests for rounds past
  the second (major, *carried* from item 2, record); criterion 3's
  per-actor result, dated at `cbfe22d`, covers manifest wording added
  later (major, *new in round 6*, record); criterion 4 said the record
  gives what each later run read (minor, *new in round 6*, record).
  GLM's verification, all minors and all *new in round 6*: the
  convergence note's account of the second read's majors leaves out
  item 6's kind (record); the acceptance-evidence paragraph read as if
  fix round 6 had its evidence (record); criterion 4's scope dates the
  item 6 correction too early (record); criterion 4's later-runs list
  (record; the same as GPT's minor); the inventory rows for the
  research guide and `phase-lifecycle` leave out the open-question
  option (consistency); item 6's origin tag (record); the note at N31
  and the `AGENTS.md` and `CONTRIBUTING.md` summaries leave out the
  allowlisted passages (consistency).
- **Fix round 7** (the owner's permission below), dispositions, in the
  same order: "What it supersedes" carries the owner-approved wording
  (edit D, below), and the seven headings refer to decision 3, point 1,
  for the class; the PLT-M10 and PLT-031 entries ("Read by the
  author"), and the squash message; the controller's check, recorded
  with its date (above); the acceptance evidence per round and the
  recovered origins (above), and the permissions (below); "Per actor,
  by revision" (below); criterion 4's scope and later-runs list (below),
  and the squash message. GLM's minors: the convergence note; the
  acceptance-evidence paragraph; the scope; the later-runs list; the two
  inventory rows; item 6's tag (raised); the note at N31, `AGENTS.md`
  and `CONTRIBUTING.md` name the allowlisted passages.
- **Fix round 7's reads.** The third whole-change reader's verification:
  one major, that step 8 owes a fresh whole-change read after a change
  of substance (*carried* from item 1, record), and one minor
  (*new in round 7*, record): the record called the earlier rounds
  concluded without saying that the retained records establish only the
  diff, the findings answered and the verdicts, not what each seat
  received. GLM's verification: two minors, both *new in round 7*,
  record: fix round 1's "none was raised again" read against the next
  bullet, and the third read's tree was not recorded. Fix round 8 fixed
  all three (from the controller's retained round records). Correction
  (fix round 10): fix round 9 tagged the first of the three minors
  *carried* from item 4, which is criterion 3's record, and the other
  two *raised*. Checked by fix round 10's author with `git grep` at
  `f15c018` and `bc6da05`: the words "concluded fix round", "none was
  raised again" and the table row of the third whole-change read are
  each absent at `f15c018` and present at `bc6da05`, so each minor lies
  in text fix round 7 wrote.
- **Fix round 8** (record only; the owner's permission below). GLM's
  check, three minors, each *new in round 8*, kind record: round 7's
  three minors were counted but not named; "same session" in GLM's
  round 7 row could mean two sessions; the acceptance evidence said the
  record establishes the question each brief put, which it does not
  record. The fourth whole-change read: row E74 cites the listing of
  the x86 and arm64 uapi `asm` directories, attributes it to decisions 1
  and 3, which name headers and manifests, and its allowlist gives the
  listing's fact to `Kbuild` (major, *new in round 6*, which wrote that
  attribution; the listing itself is on `main` since 2026-11-21;
  contract); the acceptance evidence still called round 7's reads
  pending, left out the minors of the new verdicts, and the convergence
  note stopped at round 6 (major, *new in round 7*, record); criterion
  4's later-runs list gave the second read's base as not recorded and
  round 7's verifications as pending (major, *new in round 7*, record);
  ADR 0004, part 2, Context point 9 and L2's "Why" cite PLT-031 and
  PLT-M10 with no pointer to #287 (major, *raised*: the text predates
  this ADR; consistency); two minors on the proposed squash message, its
  decision 3 summary leaves out the register's general exclusion, and
  its criterion 4 summary says more about the brief reviewer than the
  checked-channel record does (consistency and record; origin not
  recorded, the message being outside the tree). The origins of the
  fourth read's majors were checked by fix round 9's author with `git
  grep` at `15e3f40`, `6e3cf75`, `f15c018` and `bc6da05`.
- **Fix round 9** (the owner's permission and ruling below),
  dispositions, in the same order. GLM's minors: round 7's three minors
  are named, with their dispositions (above); GLM's
  row names the session; the acceptance evidence no longer claims the
  question. The fourth read's: row E74, the codec's section 5.7 and its
  section 12 say the listing is part of the registered UAPI tree, its
  directory layout, which decision 1, point 2, admits by the owner's
  ruling, and E74's allowlist gives the listing's fact to the listing;
  the evidence and the fact are unchanged, and no decision's text
  changes; the acceptance evidence, these entries and the convergence
  note, through the fourth read; criterion 4's later-runs list (below);
  a dated note at ADR 0004, part 2, Context point 9 and at L2's "Why",
  each pointing to #287, with the rule's text unchanged; the squash
  message.
- **Fix round 9's reads.** GLM's check, PASS, three minors, each *new
  in round 9*, kind record, in text fix round 9 wrote (its naming of
  round 7's minors, its convergence sentence, absent at `1dd2386` by
  `git grep`, and its own paths entry): the first of round 7's minors
  was tagged *carried* from item 4, which is criterion 3's record; the
  convergence note said the origins of round 7's three minors were not
  established, while the round 7 entry gave tags for them; the paths
  entry for fix rounds 8 and 9 said each changed passage adds nothing decision 1,
  point 2, and the ruling do not say, though the notes in ADR 0004, part
  2, add a pointer to #287, which neither says. The fifth whole-change
  read (GPT): `AGENTS.md`, `CONTRIBUTING.md` and `docs/specs/README.md`,
  rule 3, describe the registered UAPI tree as headers and manifests
  without the owner's ruling that it includes its directory layout, and
  "Per actor, by revision" stops at fix round 7 (major, *new in round
  9*: the guidance is fix rounds 6 and 7's text, and round 9 recorded
  the ruling without carrying it there; consistency and record); the
  record calls the fix rounds concluded while it establishes only that
  the verifying seats received the diff and the findings, not the
  source or disposition behind each fix, and it leaves out the
  controller's requests and recommendations for rounds past the second
  (major, *carried* from item 2, through the third read's major on the
  round record and round 7's minor; record); criterion 4's later-runs
  list leaves out the controller's candidate searches at `5a07493` and
  its N31 source check in fix round 7 (minor, record; origin not
  established: the list is fix round 6's text, extended in rounds 7 and
  9); the round 2 entry closed the search major in round 3, though the
  ADR 0004 number searches came in round 4 (minor, record; the entry's
  tagged form is fix round 6's text, by `git grep` at `6e3cf75` and
  `f15c018`; whether its closure round is older was not checked).
- **Fix round 10** (the owner's permission and decision below),
  dispositions, in the same order. GLM's minors: the three minors of
  round 7's reads carry their origins after a source check, with a
  correction note (above); the convergence note counts them under round
  7 and drops the sentence; "Fix rounds 8 to 10's paths" (below) scopes
  round 9's sentence to row E74 and the codec's section 5.7, and checks
  the ADR 0004 notes against #287's disposition. The fifth read's:
  `AGENTS.md`, `CONTRIBUTING.md` and `docs/specs/README.md`, rule 3's
  FUSE source bullet, name the tree's directory layout by the owner's
  ruling, each in its file's voice, and rule 3's bullet on N31 (decision
  3) and rule 14 are unchanged; "Per actor, by revision", rows A and H,
  run through fix round 10; the record-evidence major is closed by the
  owner's disposition (below), not by recovered evidence; criterion 4's
  later-runs list names the controller's two later runs, and the squash
  message follows it; the round 2 entry, with a correction note
  (above).

**Convergence.** Majors per round, GPT and GLM: 7 and 1 at review; 2 and
none after round 1; 2 and none after round 2; 1 and 2 after round 3; 1
and none after round 4; 1 and none after round 5, a description of the
hit groups that converged once the per-line list replaced it. The first
whole-change read found one blocker and five majors; after its fix, the
second found one blocker and five majors again, and GLM's verification
two majors; after fix round 6, the third found no blocker and five
majors, and GLM's verification none; after fix round 7, the third
reader's verification one major (step 8's gate), and GLM's none; after
fix round 8, GLM's check none, and the fourth whole-change read no
blocker and four majors; after fix round 9, GLM's check none, and the
fifth whole-change read no blocker and two majors. Open confirmed
findings of kind contract, by the tags above: 2 at review (the interface-definition rule; Q1 and Q4);
1 after round 1 (N31, by reading); 1 after round 2 (decision 3's
wording); none after rounds 3, 4 and 5; 2 at the first whole-change
read (H4, H6); none at the second; 1 at the third (the supersession
summary, which fix round 7 answers with the owner's wording); none at
round 7's verifications, as far as their named findings show; 1 at the
fourth (E74's directory listing, which fix round 9 answers with the
owner's ruling, not a decision edit); none at the fifth. No finding of
kind correctness was recorded in any round. Introduced by each latest fix, by the tags
above: round 1, four (one major, three minors); round 2, five (two
majors, three minors); round 3, four (one major, three minors); round 4,
three (one major, two minors); the fix of the whole-change read's
findings, two majors and one minor (items 3, 4 and part of 9); round 6,
three majors (the third, E74's attribution, found by the fourth read)
and seven minors (GPT's minor and GLM's matching one counted once);
round 7, two majors (both found by the fourth read) and three minors
(found by its verifications; their origins as corrected in fix round
10, above); round 8, three minors; round 9, one major (found by the
fifth read) and three minors (found by GLM's check). For round 5, no
recorded finding has an origin in that round.
The kinds narrowed from rules and decisions (rounds 1 to 3) to the
record's description of its own searches (rounds 4 and 5). The
whole-change reads then found gaps in the record of the review, the
candidate and criteria 3 and 4, and four points of substance (H4 to
H7). The second read found no open contract finding: its majors are the
record's completeness, the sweep of the owner-approved edits into the
restatements, and one consistency finding (item 6, the LSEEK claim).
The third read's majors are the supersession summary (contract), the
LSEEK entry (consistency), and three on the record. The fourth read's
majors are E74's directory listing (contract), the #287 deferral in ADR
0004, part 2 (consistency), and two on the record, both in text that
fix round 7 wrote about reads still to come. The fifth read's majors
are the ruling's sweep into the general source guidance (consistency
and record) and the round record's evidence (record), which the owner
closed by disposition.

**The owner's permissions and decisions,** verbatim, all 2026-11-30:

- fix round 3: "Permit round 3, scoped (Recommended)", the option the
  controller's retained round records describe as: Opus fixes GPT's two
  majors and both seats' minors; a major that remains goes to the
  judgement seat or is recorded; no round 4;
- decision 3's list: "Open: any registered OS header (Recommended)";
- fix round 4: "Permit round 4, record-only (Recommended)";
- fix round 5: "Opus, record-only (Recommended)";
- group A5: "One-line fix + GPT check (Recommended)", then "Rule +
  per-line list (Recommended)";
- N31: "Supersede N31 point 2 (Recommended)", after the judgement seat's
  ruling;
- the text: "Accept ADR 0007's text (Recommended)", at SHA-256
  `3b0916468352`;
- after the whole-change read: "Fix round + 2 text edits (Recommended)";
- the three text edits below: "Approve A, B and C (Recommended)";
- criterion 4: "Accept the FAIL as recorded (Recommended)";
- fix round 6, after the second whole-change read and GLM's
  verification: "permit one more round on ADR 0007 (#281) for the 10
  findings". The permission covers this one round;
- fix round 7, after the third whole-change read and GLM's verification
  of round 6: "permit fix round 7 on ADR 0007 (#281), approve the "What
  it supersedes" wording as shown". The permission covers this one
  round, and the approval covers edit D (below);
- fix round 8, after round 7's verifications: "permit record-only fix
  round 8 on ADR 0007, then a fresh whole-change read; stop if it finds
  a major". The fourth read found four majors;
- fix round 9, after the fourth whole-change read and GLM's check of
  round 8: "permit round 9 on ADR 0007 as proposed; E74: the UAPI tree
  as registered includes its directory layout". The permission covers
  this one round and the controller's proposal for it, in four parts:
  this section's record, written last and made consistent; the
  acceptance evidence, convergence note and criterion 4 inventory, with
  the minors named; the dated notes in ADR 0004, part 2; and E74 under
  the ruling (below);
- fix round 10, after the fifth whole-change read and GLM's check of
  round 9: "permit round 10 on ADR 0007; accept the round record's
  stated evidence gap; close the gate with GPT and GLM verifying round
  10's diff instead of a sixth whole-change read". The permission covers
  this one round; the rest of the answer is the disposition and the
  departure below.

"(Recommended)" marks the option the controller recommended. For fix
rounds 3 to 8 and the fix of the whole-change read's findings, the
controller's request, its recommendation beyond that mark (round 3's
option, above, aside), and the convergence evidence the request cited
are not in the controller's retained round records: they are not
established here. For fix round 9, the proposal's four parts are as its
author's brief gives them; the convergence evidence the request cited
is not recorded. For fix round 10, its author's brief gives the owner's
answer and the fixes; the controller's request, its recommendation and
the convergence evidence it cited are not recorded here. The
convergence each request could rest on is the per-round data above, as
it stood before that round.

**The owner's disposition of the evidence gap, and a departure from
step 8** (2026-11-30, with fix round 10's permission, above):

1. *The evidence gap.* The per-fix evidence each verifying seat
   received, and the controller's requests and recommendations for fix
   rounds 3 to 8 and for the unnumbered fix of the whole-change read's
   findings, were not retained. The owner's words accept "the round
   record's stated evidence gap": the gap as this record states it, all
   of it. The owner accepts the round record as it stands, with that
   gap. This closes the fifth whole-change read's second major by
   disposition, not by recovered evidence.
2. *A named departure from `docs/workflow.md` §3, step 8.* Step 8
   repeats the whole-change read in a fresh session when the
   substantive diff changes, and fix round 10 changes text outside this
   section. The whole-change read is not repeated after fix round 10.
   Instead, by the owner's choice, two seats verify round 10's diff:
   the fifth whole-change reader (GPT-6.2 Sol, high), in that read's
   session, and GLM 5.4, high. The gate closes on those two
   verifications, which both passed ("Review rounds", above). The reason: each fresh read found the record one
   step behind the latest round, and fix round 10 changes no decision.

**The owner's ruling on E74** (2026-11-30, with fix round 9's
permission; a ruling, not a decision edit). "The kernel's UAPI tree as
the register records it", in decision 1, point 2, includes the
published tree's directory layout. The listing of the x86 and arm64
uapi `asm` directories, which row E74 cites as the evidence that neither
architecture has an `errno.h` of its own, is part of that layout, so
decision 1, point 2, admits it. No decision's text changes, and E74's
evidence and the fact it supports are unchanged.

**Text edits after acceptance.** The owner accepted the text at SHA-256
`3b0916468352`, then approved, on 2026-11-30, the exact wording of three
edits, made in `bc1a394`, and later the same day of a fourth, made in
fix round 7:

- A, decision 1, point 5: records written before this ADR was accepted
  (`docs/reviews/`, `docs/research/` notes, earlier ADRs' Review
  sections) are not rewritten where they name a barred file, and new
  text does not repeat or quote the name;
- B, decision 1, point 2: the allowed source is the kernel's UAPI tree as
  registered, its headers and the build manifests in that tree that say
  which headers an architecture uses;
- C, decision 3, point 1: the class includes the manifests published
  with those headers;
- D (2026-11-30, owner-approved, fix round 7), "What it supersedes",
  its paragraph on ADR 0004: the summary names the manifests as well as
  the headers, once the register records them as decision 3, point 1,
  describes, so that it matches decision 3 after edit C. The words are
  the owner's, used exactly. No other decision or accepted text changes.

This file's SHA-256 at `bc1a394`:
`2f83de12b79048ea85fa5d0fdd2d2fdf35f2c0be2b25e214ae1113ff7473b5d5`.

**Credit.** Both required seats' final verdicts cover the landed tree
under ADR 0002. GPT-6.2 Sol's fifth whole-change read covered the whole
change at `b57d6c4`; every change after it is fix round 10, a fix of
that read's findings which the same reader verified, PASS; the commit
that records the results fixes that seat's own minor and is review-only
bookkeeping. GLM 5.4 reviewed the change at `b83fb8d` and verified every
later change, the last its verification of fix round 10, PASS; the
same commit fixes GLM's own minor. The squash message therefore credits
`codex:gpt-6.2-sol` and `glm:glm-5.4`. Before fix round 10, GLM's
verdicts covered `f15c018..bc6da05`, `bc6da05..1dd2386` and
`1dd2386..b57d6c4`, all five of GPT's whole-change reads were FAILs,
and its verification of fix round 7 was a FAIL on step 8's gate alone.
Fix round 10 changes text outside this section (`AGENTS.md`,
`CONTRIBUTING.md` and `docs/specs/README.md`, rule 3), which under step
8 would require a fresh whole-change read of the final tree; by the
owner's departure (above), the gate closed instead on the two
verifications of round 10's diff, which both passed.

**The second merge of `main`** (2026-11-30, after the gate closed).
`main` moved from `15e3f40` to `8b36738` (#289, #290: the test cell's
code under `crates/xtask/src/cell/` and two review records). The merge
`aedf7dd` had one conflict, the review index's rows in
`docs/reviews/README.md`, resolved by keeping both sides. Step 3's
re-check on the merged tree: none of the 12 paths `main` changed is a
contract this ADR relies on or a place its sweep restates a rule; the
43 keys of the pre-landing sweep, searched at `15e3f40` and `8b36738`
over those paths, give the same counts: 40 hits summed over the keys,
on 29 distinct lines, at each revision. None states a rule this ADR
changes: some use a key in another sense (such as "supported"), and
some are references, such as the pointer to ADR 0001 in
`crates/xtask/src/cell.rs` and the index rows naming ADR 0004's review
records. This change's own diff against the new base is unchanged apart
from the index rows, so the two verifications that closed the gate
still cover it, and the credit above stands. The refreshed pins are
those of the merge packet: base `8b36738`, the head that carries this
entry, and its tree. This entry and its later corrections are
review-only bookkeeping (ADR 0002).

**Found while proposing.** On `main` at `8c0cbad`, the FUSE codec's use
of E70 and E71 for its layouts and of E74 for names and numbers (since
2026-11-21) conflicts with the
wording of ADR 0004, N31, point 2, and with `docs/specs/README.md`, rule
14, which applies it to every wire fact. The first round of this proposal
read a qualifier into N31; review rejected that reading, the judgement
seat ruled that a superseding decision is needed, and the owner decided
(2026-11-30) that this ADR partly supersedes N31, point 2. Resolved by
decision 3.

### The supersession sweep at the proposal

The sweep of `docs/adr/README.md`, "Changing a decision", run on `main` at
`8c0cbad`. Superseded rules: R1, the barred list; R2, the facts-source
list; R3, no source in prompts; R4, specifications from source. Also
searched: the "not read" notes, the "contains no code from" statements,
the similarity audit, and pointers to ADR 0001.

**Searches.** Three runs, each `git grep -n -i -F -e '<key>'`, once per
key:

- EXECUTED by the maintainer's session at `8c0cbad`, in its worktree of
  this branch, at 2026-11-30T14:32:47Z, with the path scope `-- .
  ':!*.rs'` (Rust source files left out), for the keys `AF_RXRPC`,
  `kafs`, `AuriStor`, `don't copy`, `dont-copy`, `Facts, not
  expression`, `other implementations and observed behaviour`, `source
  in prompts`, `model's prompt`, `in a prompt`, `Specs from source`,
  `specification from source`, `specifications from source`, `from
  source`, `not read`, `was read`, `ADR 0001`, `0001`, `contains no
  code`, `no code from`, `ported`, `translated`, `clean-room`, `clean
  room`, `similarity audit`, `IPL`. Result: 154 files with a hit.
- EXECUTED by the author at 2026-11-30T14:42Z on the same development
  machine, `git grep -n -i -F -e '<key>' 8c0cbad` for the same 26 keys,
  over every tracked file. 20 keys gave the same lines; the other six
  (`not read`, `was read`, `ADR 0001`, `0001`, `ported`, `IPL`) added
  lines in Rust files only. Of those, one points to ADR 0001
  (`crates/xtask/src/cell.rs`, line 9, "Test tools and test data"); the
  rest use the words in another sense.
- EXECUTED by the maintainer's session at `76e1709` (this proposal's
  first head) at 2026-11-30T14:53:57Z, over all tracked files, with the
  26 keys and five more: `don't-copy`, `were read`, `implementation's
  source`, `ADR 0007` and `libfuse`. The new keys hit no file outside
  this inventory except in another sense (`crates/xtask/cell/pins.txt`,
  `crates/xtask/src/cell/definition.rs`, `crates/ironafs-fuse/src/request.rs`
  and `crates/xtask/src/abi/self_test.rs`: "were read" of image digests,
  bytes or C declarations) or in historical records. They also hit the
  passages the first run missed (below).

The output of each run is held for the pre-landing record (criterion 3).
The keys `ported`, `IPL` and `0001` also match inside other words and
numbers ("supported", "multiple", hex values); a file whose only hits are
of that kind is listed under "Other search hits".

**The N31 searches,** for decision 3. EXECUTED by the author at
2026-11-30T17:13:43Z on the development machine, `git grep -n -i -F -e
'<key>' 40328ba2b45b` (this proposal's round-2 head, every tracked file),
for the keys `N31`, `interface-definition`, `interface definition`,
`type definition`, `generated definition`, `implementation history`,
`allowlisted specification passage`, `Evidence for any wire fact` and
`black-box fixture`. Each hit outside `docs/reviews/`, the notes in
`docs/research/` and this ADR, with its disposition:

- `docs/specs/README.md`: rule 3's and rule 14's restatements of N31,
  point 2: updated (decision 3, E54 kept express in rule 3). Its other
  hits (N31, point 3, the capture rule, rule 14's routes, the register's
  exclusions, rows E3, E8 and E54 among them) restate parts decision 3
  leaves as they are: unchanged.
- `docs/specs/callbacks.md`, `directory-format.md`,
  `keepalive-and-server-time.md`, `rx.md`, `vl-fs-read.md`, `wire-time.md`
  and `xdr.md`: each quotes N31, points 1 and 2 (or 1 to 3) word for
  word. Annotated in the heading of each quotation: point 2 is partly
  superseded by decision 3, for headers the specification does not use
  (fix round 7 points the headings to decision 3, point 1, for the
  class, manifests included).
  Their other hits (sources rows, "What was not used", invariant rows,
  "qualified under N31") concern AFS and Rx sources: unchanged.
- ADR 0004, part 4 (N31 itself, the part's scope, N25): partly
  superseded, status line at acceptance (above). Overview (assumption A9's
  settlement through N31, point 3, the decision index, the M2a amendment's
  evidence note) and part 3 (four uses of "qualified under N31", all for
  a fileserver's time): AFS wire facts, unchanged. The overview's
  correction entry for ADR 0007 is new in this change: annotated.
- `docs/specs/fuse-codec.md`, line 783 ("read as interface
  definitions"), and the code comments in `crates/ironafs-fuse/src/init.rs`
  and `opcode.rs` ("the kernel's interface definition"): describe the
  registered UAPI headers, which decision 3 admits: unchanged.
- Another sense (IronAFS's own interface definitions, the GPL's text, a
  list of formats): ADR 0001, line 249; `.claude/skills/wire-format/SKILL.md`;
  `docs/workflow.md`; `docs/specs/xdr.md`, section 3 and Q4;
  `LICENSE` and `LICENSES/GPL-3.0-or-later.txt`: unchanged.
- "Not read" records of AFS and Rx sources in `docs/specs/local-ipc.md`,
  `local-ipc-windows.md` and `volume-incarnation.md`: unchanged.
  `docs/specs/template.md`, line 134, restates N31, point 1's two routes,
  which decision 3 does not change, and points to the sources rules,
  which are updated: unchanged.
- Historical: `docs/reviews/2026-11-20-adr-0004-review.md`,
  `2026-11-20-adr-0004-claims.md`, `2026-11-21-adr-0005-review.md`,
  `2026-11-21-m2a-01-xdr-spec.md`, `2026-11-21-m2a-55-rx.md`,
  `2026-11-21-m2a-56-directory-format.md`, `2026-11-21-m2a-65-vl-fs-read.md`,
  `2026-11-21-m2a-66-callbacks.md`, `2026-11-21-m2a-78-incarnation.md`
  and `2026-11-21-m2a-81-keepalive.md`: not rewritten.

Each file with a hit above was read at its hits by the author, and in
full by the discovery readers where it is on their list; the full reads
criterion 3 owes cover them.

**The ADR 0004 number searches,** for decision 3. EXECUTED by the author
at 2026-11-30T17:45:13Z on the development machine, `git grep -n -i -F
-e 'ADR 0004' bda05088e814` and `git grep -n -i -F -e '0004'
bda05088e814` (this proposal's round-3 head, every tracked file): 1,005
lines in 147 files, and 1,103 lines in 163 files. Each hit falls in one
group:

- **A1, near N31 or interface-definition text:** the N31 hits above (the
  seven annotated quotations; the restatements in `docs/specs/README.md`;
  "taken from an interface definition ... (ADR 0004, N31, point 2)" in
  `callbacks.md` and `vl-fs-read.md`), with the dispositions given there;
  the index rows of `docs/specs/README.md` and the source rows of the
  specifications that list N31 among what they implement or cite:
  unchanged, since each still holds for AFS and Rx as decision 3 leaves
  N31.
- **A2,** `docs/adr/README.md`, line 47 ("From ADR 0004 on, each numbered
  decision is marked"): a general reference to when marking began.
  Unchanged.
- **A3,** `docs/specs/xdr.md`, line 98 (the name codec, ADR 0004, L24 and
  L25): a citation of decisions decision 3 does not touch. Unchanged.
- **A4,** `docs/adr/README.md`'s index row for ADR 0004: its status column
  gained "partly superseded by 0007 (N31, point 2)" at acceptance
  (`81514f7`, 2026-11-30).
- **A5, by exclusion:** every hit in none of A1 to A4, B or C names ADR
  0004 or a part of it and does not cite or restate N31, point 2.
  Unchanged.
- **B, not references (the key inside a number):** seed values in
  `crates/ironafs-test-support/src/property/tests.rs` (lines 128, 129,
  159, 383, 384); the compile-fail code `E0004` in
  `crates/ironafs-vfs/src/error.rs`, line 13; hex inputs in seven reject
  fixtures under `crates/ironafs-xdr/tests/fixtures/reject/` (`r01a`,
  `r05`, `r05b`, `r10`, `r11`, `r16`, `r17`) and in
  `crates/ironafs-xdr/tests/it/golden.rs`, `reject.rs` and `roundtrip.rs`;
  hex values in the tables of `docs/specs/local-ipc.md` (line 1562),
  `rx.md` (line 1620) and `xdr.md` (lines 1380 and 1385); and a SHA-256
  digest in register row E7 of `docs/specs/README.md`. No decision needed.
- **C,** `docs/reviews/`, the notes in `docs/research/`, and this ADR:
  historical records not rewritten, and this ADR's own text.

Every matching line is listed, with its path, line number and group, in
[docs/reviews/2026-11-30-adr-0007-n31-sweep-hits.md](../reviews/2026-11-30-adr-0007-n31-sweep-hits.md):
both searches, EXECUTED at `eeb5c526028f` at 2026-11-30T18:25:54Z, with
each line assigned to exactly one group by a script, and each A5 line
checked to contain no "N31". At that revision: `ADR 0004`, 1,019 lines
(A1 31, A2 1, A3 1, A5 814, C 172); `0004`, 1,122 lines (A1 34, A2 1, A3
1, A4 1, A5 857, B 24, C 204). Criterion 3's pre-landing sweep
regenerates that file at the inspected revision.

**Discovery pass.** INSPECTED at `8c0cbad`, on 2026-11-30, by Claude
Code subagents on the Sonnet tier, dispatched by the maintainer's
session: seven readers, one per size-balanced slice of a list of 89
files. The slice-4 reader scanned seven of its twelve files by keyword
instead of reading them; its report was voided, and that slice was read
again in full by four further readers, each recording the last line it
read of every file. Every report states that its files were read to the
end and lists each file's hits. The list was built from `git ls-files` at
`8c0cbad`, leaving out Rust source, `Cargo.lock`, images and binaries,
shell and Python scripts, fixture and corpus directories,
`docs/reviews/`, the notes in `docs/research/` (its `README.md` kept),
`LICENSES/`, and these data files: `fuzz/seeds/**`,
`crates/ironafs-os/sites.json`, `crates/ironafs-xdr/tests/refusal-cases.txt`,
`crates/xtask/cell/pins.txt` and `LICENSE`. The 89 files:
`.cargo/config.toml`, `.claude/settings.json`, the six skills under
`.claude/skills/`, `.config/nextest.toml`, `.editorconfig`,
`.gitattributes`, `.github/CODEOWNERS`, the four files in
`.github/ISSUE_TEMPLATE/`, `.github/dependabot.yml`,
`.github/pull_request_template.md`, `.github/workflows/ci.yml`,
`.gitignore`, `AGENTS.md`, `AI.md`, `CLAUDE.md`, `CODE_OF_CONDUCT.md`,
`CONTRIBUTING.md`, `Cargo.toml`, `LICENSING.md`, `README.md`,
`REUSE.toml`, `SECURITY.md`, `TRADEMARKS.md`, `clippy.toml`, the fifteen
`Cargo.toml` and `clippy.toml` files under `crates/`, `deny.toml`,
`docs/README.md`, every file in `docs/adr/`, `docs/coding-standards.md`,
`docs/provenance.md`, `docs/research/README.md`, every file in
`docs/specs/`, `docs/workflow.md`, `fuzz/Cargo.toml`, `fuzz/deny.toml`,
`fuzz/rust-toolchain.toml` and `rust-toolchain.toml`.

**Read by the author.** INSPECTED at `8c0cbad`, by the author of this
proposal:

- Read in full: every file this change edits, except the specifications
  `docs/specs/fuse-codec.md`, `docs/specs/vfs-contract.md` and the seven
  whose N31 quotations are annotated (`callbacks.md`,
  `directory-format.md`, `keepalive-and-server-time.md`, `rx.md`,
  `vl-fs-read.md`, `wire-time.md`, `xdr.md`), and ADRs 0002 and 0004
  (below); `docs/specs/README.md` with every row
  of its register, `README.md`, ADR 0001, `docs/adr/template.md`,
  `crates/xtask/src/cell.rs`, the two commit-message fixtures under
  `crates/xtask/tests/fixtures/trailers/`, the eleven fixtures under
  `crates/ironafs-xdr/tests/fixtures/reject/` that the searches hit, and
  the five data files the
  discovery pass left out: `crates/ironafs-os/sites.json`,
  `crates/ironafs-xdr/tests/refusal-cases.txt`,
  `crates/xtask/cell/pins.txt`, `LICENSE` (byte for byte
  `LICENSES/GPL-3.0-or-later.txt`, the licence text) and the 30 seeds
  under `fuzz/seeds/` (as bytes). None of the data files states or points
  to a superseded rule; `pins.txt` pins the OpenAFS packages the test
  cell runs, under "Test tools and test data", unchanged.
- Read at each hit and its section only, with the discovery pass's full
  read behind them: ADRs 0002, 0004 (all five files), 0005 and 0006,
  `docs/specs/fuse-codec.md` (sections 1 to 4 and 11 to 14),
  `docs/specs/vfs-contract.md` (section 12), the seven specifications
  just named (their N31 quotation and its heading, and each hit of the
  searches: source rows, "What was not used", invariant rows), and the
  other specifications in the inventory. The discovery readers read all
  of these in full at `8c0cbad`, before this change edited them.
- Read in full by the discovery readers, and at each hit by the author:
  `.github/workflows/ci.yml`, `SECURITY.md`, `Cargo.toml`, the three
  `clippy.toml` files, `crates/ironafs-os/Cargo.toml` and
  `rust-toolchain.toml` (from "Other search hits"; the eleven reject
  fixtures there were read in full by the author only, above).
- Read at each hit only, with no full read by anyone for this proposal:
  the historical records (`docs/reviews/` and the notes in
  `docs/research/`, about 1.8 MB). Their disposition, historical and not
  rewritten, does not depend on their content; what they say is not
  checked by this record, and a paraphrase in them is not excluded. One
  is reported to cite a barred source: a review seat of round 2 reported
  that `docs/research/2026-11-18-platform-support.md`, line 359, lists
  among the sources it read a file of a vendor kernel's FUSE
  implementation. The author read that line only to its first 80
  characters, which name that kernel's UAPI header, and read section A4
  (lines 148 to 173), which says it is RELAYED from that kernel's
  source. The note predates this rule and is not rewritten. ADR 0004,
  part 2, Context, point 9, uses two facts on that kernel, through claim
  record rows whose stated source is that kernel's UAPI header, an
  allowed kind of source (decision 1, point 2) that the register of
  editions does not yet record:
  - PLT-031, that the kernel's header declares protocol minor 23 and
    defines the writeback-cache flag: pending. Assumption A1's check (ADR
    0004, overview: a RHEL 7.9 guest passing the common smoke test, with
    the negotiated FUSE flags recorded) records the flags, not the minor.
    Registering that header edition with an allowlisted passage
    establishes only what the header declares. The minor and flags the
    running kernel sends in INIT, recorded on that kernel, establish
    only what it offers, not which operations it carries out;
  - PLT-M10, corrected form, that the kernel carries LSEEK from 7.24:
    A1's check as stated does not establish it. Registering that header
    edition would establish only what the header declares, and the INIT
    minor and flags only the offer: the claim is that a kernel reporting
    7.23 carries an operation of 7.24, and no flag in the record says it
    supports LSEEK. LSEEK support on that kernel needs operation-level
    evidence there: an LSEEK request from it observed and its result
    recorded.

  Both claims moved to #287 (H5, above), on the refutation seat's
  condition that the follow-up keeps that split. #287 stays the blocker
  of the first work that relies on either claim, linked as such
  ("Consequences", above). From fix round 9, ADR 0004, part 2, says so
  in a dated note at Context point 9 and at L2's "Why", where the two
  claims are cited.

**Criterion 3.** The full reads this proposal's record did not do,
historical records included, were done on the inspected revision after
acceptance: "Pre-landing sweep (criterion 3)", at the end of this
section.

**Inventory.** Put there by: S, a hit of the first search run (at
`8c0cbad`, Rust files left out) on the passage concerned, or for
`crates/xtask/src/cell.rs` of the second; S*, first-run hits on other
passages only (another sense, or inside other words), so the first run
missed the passage concerned; K, property 7's list of known restatements
in issue #279; D, the discovery pass. Rules:
R1 to R4 as above; NR, a "not read" note; NC, a "contains no code from"
statement; SA, the similarity audit; P, a pointer to ADR 0001.

*Active instructions and descriptions, changed in this pull request.*
Each edit is in the file's own voice. Accepted with this ADR on
2026-11-30.

| File | Put there by | What it states or points to | Disposition |
|---|---|---|---|
| `AGENTS.md` | S, K, D | R1, R2, R3, P: "Don't copy" and the "Start here" pointer | Updated: the "Don't copy" rule gains the two sources, the no-read rule, the allowed sources and measurement; "Start here" points to ADR 0007 too. From fix round 10, the registered UAPI tree's description names its directory layout (the owner's ruling, above) |
| `CONTRIBUTING.md` | S, K, D | R1, R2, R3, P: "Don't copy" | Updated: the stricter rule for the two sources, with their files, functions and internal identifiers named in no IronAFS text; people who know the kernel's FUSE code stay welcome. From fix round 10, as `AGENTS.md` |
| `AI.md` | S, K, D | R1, P: the owner's provenance check | Updated: nothing from the two sources goes in, and they were not read for the change |
| `.github/pull_request_template.md` | S, K, D | R1, P: the contributor's statement | Updated: the statement covers the two sources |
| `.github/ISSUE_TEMPLATE/design.yml` | S, K, D | R1, R3, P | Updated: do not quote or name the two sources' internals |
| `docs/specs/README.md` | S, K, D | R1 to R4, NR, P: "Sources and provenance" (heading, opening, rule 3, rule 14), register rows E62 and E70, published conformance corpora, point 1 | Updated: heading and opening name ADR 0007; rule 3 gains a bullet; rule 3's and rule 14's restatements of ADR 0004, N31, point 2, say that decision 3 partly supersedes it for the registered operating-system interface headers (and, from fix round 6, the manifests published with them), and rule 3 keeps E54's exclusion express; from fix round 6, row E74 says which of its files are headers and which say what an architecture uses, and from fix round 9, that its directory listing is part of the registered UAPI tree (the owner's ruling, above), and from fix round 10, rule 3's FUSE source bullet names the tree's directory layout under the same ruling (its bullet on N31 and rule 14 unchanged); rows E62 and E70 point to ADR 0007; the corpora's "Nothing from" list gains the two sources. The other register rows (read in full) hold only exclusions of AFS material and retrieval notes |
| `docs/specs/fuse-codec.md` | S, K, D | NR: section 12; section 13, Q1 and Q4 | Annotated: the two sources are never read for it (ADR 0007). Q1 names what settles the entry-type values, and Q4 the observation of a refused INIT (decision 1, point 7). From fix round 9, section 5.7 and section 12's E74 row name the directory listing as part of the registered UAPI tree (the owner's ruling, above) |
| `docs/specs/vfs-contract.md` | S, K, D | NR: section 12 | Annotated: the two sources are never read for it (ADR 0007) |
| `docs/research/README.md` | S, K, D | R1, R2, R4, P | Updated: no note reads the two sources or names their files, functions or internal identifiers; a FUSE question is measured, or (from fix round 6) recorded as an open question that names the measurement |
| `docs/adr/README.md` | S, K, D | R1, NC, P: the firm rule's wording; ADR 0001's index row | Updated: the firm rule names ADRs 0001 and 0007; a row for 0007, accepted 2026-11-30. ADR 0001's index title is unchanged: it describes ADR 0001's own content, which is not rewritten; the status columns of the rows for 0001 and 0004 changed at acceptance (`81514f7`) |
| `docs/adr/0002-ai-use-and-attribution.md` | S, K, D | R3, R4, P: "Provenance of AI output", the brief rule | Annotated: one sentence after the brief rule points to ADR 0007; a correction entry in its Review section. Its decision is unchanged |
| `.claude/skills/review-lanes/SKILL.md` | S, K, D | R1, R3, SA, P: brief template, item 7 | Updated: no seat is given, sent to or reads the two sources, and no brief names their files, functions or internal identifiers; a FUSE brief names the two categories, which names nothing inside them; no audit against them |
| `.claude/skills/rust-review/SKILL.md` | S, K, D | R1, P: item 5, and the opening pointer | Updated: item 5, nothing from the two sources, which are not read either; the opening names ADR 0007. Item 18's "never C Rx, ADR 0001" is linking, unchanged |
| `.claude/skills/phase-lifecycle/SKILL.md` | S, K, D | R2, R4, P: research | Updated: research never reads the two sources; a FUSE question is measured, or (from fix round 6) recorded as an open question that names the measurement |
| `.claude/skills/land-change/SKILL.md` | S, D | R1, P: the contributor's statement | Updated, as the pull request template |
| `.claude/skills/wire-format/SKILL.md` | S, D | R2, P: the spec's sources | Annotated: "ADRs 0001 and 0007". Its test-data pointer (line 53) is "Test tools and test data", unchanged |
| `README.md` | S, K, D | NC, R1, P: the Licence section | Updated: the statement names the kernel's FUSE implementation and libfuse. The order-of-work pointer (line 164) is rxkad's specification route, AFS source, unchanged |
| `LICENSING.md` | S, K, D | NC, R1, R2, P | Updated, as `README.md`; the dependency pointer (line 72) is unchanged |
| `docs/provenance.md` | S, K, D | NC, R1, P | Updated, as `README.md` |
| `docs/specs/callbacks.md`, `directory-format.md`, `keepalive-and-server-time.md`, `rx.md`, `vl-fs-read.md`, `wire-time.md`, `xdr.md` (all in `docs/specs/`) | S, D | the quotation of ADR 0004, N31, points 1 and 2 (or 1 to 3); R1, R2, R4, NR, P: citations of C6, a "Don't copy" source row, and a not-read statement in section 12 (headed "What was not used" in `callbacks.md`, `keepalive-and-server-time.md`, `vl-fs-read.md` and `wire-time.md`; a closing paragraph in `directory-format.md`, `rx.md` and `xdr.md`) | Annotated: the quotation's heading says point 2 is partly superseded by decision 3; from fix round 7, for the files its point 1 admits (registered operating-system interface headers and the manifests published with them), none of which the specification uses. The quotation's body, the source rows and the not-read statements are unchanged: each records what was read for an AFS, Rx or XDR specification and stays true |
| `docs/adr/0004-architecture.md` | S, D | R1, R2, P: constraint 5 ("never from another implementation's code"); anti-goals; the clean-room rule as a Firm class; Review entries | Annotated: constraint 5 names ADR 0007; a correction entry in its Review section, changing no decision. The anti-goal ("from another AFS implementation") is AFS source, unchanged; the Firm class names the rule, not its content; Review entries: historical |
| `docs/adr/0004-architecture-3-operations.md` | S, D | R1, R2, R4, P: Context, "Project rules that bind this part"; O15; O22, point 8; O45; O48; O50 | Annotated: the Context's project rule and O22, point 8, name ADR 0007 beside ADR 0001. O15, O45 and O48 (published material, observed behaviour, nothing from another implementation's source) stay true; O50's rxkad route is AFS source; unchanged |

*Not changed.* Each states or points to a part of ADR 0001 this ADR
leaves unchanged, states the rule in terms that stay true under it, or is
a record of what was read for one document.

| File | Put there by | What it states or points to | Disposition, with reason |
|---|---|---|---|
| `docs/adr/0001-licence-and-dont-copy.md` | S, K, D | R1 to R4, SA, NC: the superseded ADR | Annotated by its status line at acceptance (property 6; `81514f7`, 2026-11-30). Its text is not otherwise rewritten |
| `docs/adr/0004-architecture-1-core.md` | S, D | R2, R4, P: C6; libfuse material | Unchanged: C6, point 3's route is for rxkad (AFS source); C6, points 1 and 2, point to ADR 0001 as a whole. The libfuse uses rest on allowed sources ("libfuse material in live use", below) |
| `docs/adr/0004-architecture-2-os-layers.md` | S, D | P (distribution, test tools), L19, point 1 (SMB); libfuse material | Unchanged: the pointers are to unchanged parts; L19 concerns SMB implementations. The libfuse uses rest on allowed sources ("libfuse material in live use", below); line 2039 is a rejected alternative, rule 21. Fix round 9 adds a dated note at Context point 9 and at L2's "Why": PLT-031 and PLT-M10 are pending under #287; no decision's text changes |
| `docs/adr/0004-architecture-4-negotiation.md` | S, D | R2, R4, NR, P: N25, point 5; N31 | Partly superseded: N31, point 2, by decision 3. Annotated at acceptance: its status line and a one-line note at N31 (`a3b665a`; fix round 6 adds the manifests to it, and fix round 7 the allowlisted passages), with ADR 0004's overview status line and index row (`81514f7`); N31's own text is not rewritten. N25, point 5, concerns observation of AFS servers: unchanged |
| `docs/adr/0005-ironafs-os.md` | S, D | P: System Libraries, "Out of scope" (the kernel is not linked), "Releases"; "not read for this ADR" about documents | Unchanged: unchanged parts of ADR 0001; the platform classification stays whole (decision 1, point 3) |
| `docs/adr/0006-rx-unprotected-packets.md` | D; S* only | R2: facts-only citation of the Rx draft | Unchanged: a citation practice for an AFS document, no rule about these sources |
| `docs/adr/template.md` | D | "the don't-copy rule" as an example of a Firm decision | Unchanged: it names the rule's class, not its content; `docs/adr/README.md`'s wording, which it points to, is updated |
| `docs/specs/template.md` | D | "No other implementation's source" (sources section) | Unchanged: true and general, and it points to `docs/specs/README.md`, "Sources and provenance", which is updated |
| `TRADEMARKS.md` | D | a pointer to `README.md`'s Licence section | Unchanged: the section it points to is updated |
| `docs/workflow.md` | S, D | P: "no C Rx: ADR 0001"; rxkad's specification route | Unchanged: linking and AFS source |
| `docs/coding-standards.md` | S, D | P: fixtures "reduced under ADR 0001" | Unchanged: "Test tools and test data" |
| `.gitignore` | S, D | P: raw test material | Unchanged: "Test tools and test data" |
| `deny.toml`, `fuzz/deny.toml`, `.claude/skills/add-dependency/SKILL.md` | S, D | P: the dependency policy | Unchanged: "Dependencies" |
| `crates/xtask/src/cell.rs` | S (the all-file runs only) | P: "Test tools and test data" (line 9) | Unchanged: an unchanged part. Read in full by the author |
| `docs/specs/dns-client.md` | S, D | R2, R4, NR, P: a quotation of ADR 0004, C6, point 1; a "Don't copy" source row; a not-read statement in section 12 (no N31 quotation) | Unchanged: a DNS specification's record of what was read for it, and the decisions it keeps; none concerns FUSE, and each statement stays true |
| `docs/specs/volume-incarnation.md` | S, D | R2, R4, NR, P: a quotation of ADR 0004, C6, point 3; a "Don't copy" source row; "What was not used" (no N31 quotation) | Unchanged: as `dns-client.md`, for an AFS specification |
| `docs/specs/testing.md` | S, D | P, NR: corpora and synthetic inputs; its source list | Unchanged: "Test tools and test data" and "Third-party material"; a record of what was read |
| `docs/specs/local-ipc.md`, `local-ipc-resources.md`, `local-ipc-windows.md`, `seams-and-scheduling.md`, `config-schema.md` (all in `docs/specs/`) | D; S* only | NR: "no other implementation's source" was read or used; config-schema's source list | Unchanged: records of what was read for each; none concerns FUSE |
| `crates/xtask/tests/fixtures/trailers/41c3ab1.txt`, `ce1cb25.txt` | S | NC, P: copies of commit messages | Unchanged: test fixtures that hold historical commit messages. Read in full by the author |

*Historical records,* never rewritten. Search hits with a match in the
sense searched for: `docs/research/2026-11-18-driverless-afs-clients.md`,
`2026-11-18-licence-options.md`, `2026-11-19-macos-options.md`,
`2026-11-19-windows-cloud-files.md`,
`2026-11-19-windows-unc-without-a-driver.md`,
`2026-11-20-kernel-code-and-user-space.md`, and
`2026-11-18-platform-support.md`, whose first-run hits are inside other
words (the third run's `libfuse` key hits it at lines 65, 127 and 361)
and which is reported to cite a barred source ("Read by the author",
above) (all in `docs/research/`);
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
`docs/research/2026-11-18-project-layout-and-tests.md` and
`2026-11-28-baton-replay-spike.md` (in `docs/research/`), and the
`docs/reviews/` records whose only hits are "supported", "reported" and
the like: the other 46 files with a hit there. No decision needed beyond
this one; none states or points to a superseded rule.

**Missed by the first searches, found by the discovery pass.** For each,
the first run's keys either did not hit the file or hit it only on other
passages (S* above). Each is a sign the search keys need widening; the
third run (at `76e1709`) added the keys named and hit the passage in
each, except `TRADEMARKS.md`; the pre-landing sweep keeps those keys:
`docs/adr/template.md` (no hit; "don't-copy", hyphenated);
`docs/specs/template.md` (no hit; "implementation's source");
`local-ipc.md`, `local-ipc-resources.md`, `local-ipc-windows.md` and
`seams-and-scheduling.md` in `docs/specs/` (hits on other passages only;
"implementation's source", and for the source notes of the first three
also "were read"); `TRADEMARKS.md` (no hit; a
pointer to the README's Licence section, which no key names); and
`docs/adr/0006-rx-unprotected-packets.md` (hits on other passages only,
"ported" inside other words; its facts-only citation is hit by "were
read", line 57). Also, the first run left out Rust source files (above).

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

**Per actor.** For each changed rule, the instruction that carries it to
each actor, at this proposal's head (the revision each row's check rests
on: "Per actor, by revision", in the pre-landing sweep). The rules: C, not copied, ported,
translated or generated from (decision 1, point 3); N, not read for any
IronAFS work (point 4); A, the allowed sources and measurement (points 2
and 7); P, never in a prompt, and no file, function or internal
identifier named (point 5); S, no specification from source (point 6);
D, no similarity audit (decision 2); H, the allowlisted passages of a
registered operating-system interface header, or of a registered
manifest published with such headers that says which of them an
architecture uses, are a route for a wire fact, and every other
interface-definition file stays barred (decision 3).

| Rule | The maintainer's session | Contributors and their agents |
|---|---|---|
| C | `AGENTS.md`; `rust-review`, item 5; the owner's check in `AI.md` | `AGENTS.md`; `CONTRIBUTING.md`; the pull request template and `land-change` (the statement); `rust-review`, item 5 |
| N | `AGENTS.md`; `review-lanes`, brief template item 7 (every seat); `phase-lifecycle` (research) | `AGENTS.md`; `CONTRIBUTING.md`; the pull request template and `land-change` (the statement) |
| A | `AGENTS.md`; `docs/specs/README.md`, rules 3 and 14; `phase-lifecycle`; `docs/research/README.md`; `wire-format` | the same files, `CONTRIBUTING.md`, and the design-question form's "Sources" field |
| P | `AGENTS.md`; `review-lanes`, item 7 | `AGENTS.md`; `CONTRIBUTING.md`; the design-question form |
| S | `docs/specs/README.md`, rule 3; `phase-lifecycle` | the same |
| D | `review-lanes`, item 7; `docs/specs/README.md`, rule 3 | `docs/specs/README.md`, rule 3; audits are the maintainer's seats |
| H | `docs/specs/README.md`, rules 3 and 14, and the register of editions (a header or manifest is registered, with its allowlisted passages, before use); ADR 0004, part 4's note at N31; the seven specifications that quote N31, point 2 | the same |

- **The maintainer's session** loads `AGENTS.md` through `CLAUDE.md`. Of
  the six skills, `review-lanes`, `rust-review`, `phase-lifecycle`,
  `land-change` and `wire-format` state or point to the rule;
  `add-dependency` concerns the dependency policy, which is unchanged,
  and needs none. Its private instructions are not tracked and NOT
  INSPECTED here; `AI.md` says the rules they carry out are the public
  ones.
- **Contributors' agents** follow `AGENTS.md` (Claude Code through
  `CLAUDE.md`, `CONTRIBUTING.md` says) and the same skills, except
  `review-lanes`, which is the maintainer's.
- **Bots,** INSPECTED in `.github/workflows/ci.yml` and
  `.github/dependabot.yml` at `8c0cbad`:
  - CI checks out IronAFS's own repository (`actions/checkout`, pinned by
    commit), downloads two tools as pinned release binaries checked by
    SHA-256 (`cargo-deny`, `cargo-nextest`), installs the Rust toolchain
    with rustup, installs `musl-tools` from the runner's package archive
    and `gcc` in AlmaLinux 8 containers pinned by digest, builds the
    workspace and its pinned dependencies, and runs
    the tests on the runner's own kernel. Its checks read IronAFS's tree.
    The fuzz job also installs the toolchain the fuzz crate pins and runs
    `cargo install --locked --version =0.13.2 cargo-fuzz`, which fetches
    and compiles cargo-fuzz and its locked dependencies from crates.io,
    and the fuzz crate builds `libfuzzer-sys` and the crates it brings.
    Those dependency sets were not inspected for this record (NOT
    INSPECTED); they are compiled, not read for IronAFS work, and both
    tools are fuzzing tools, not FUSE code. On what was inspected, nothing
    CI does fetches, reads or briefs the kernel's FUSE implementation or
    libfuse's implementation files: rules C, N, P and S are not at stake,
    and A and D are not CI's to apply. Nor is H: CI takes no wire fact
    from any source; it runs the tests the specifications set. No change.
  - Dependabot proposes version updates of the existing Cargo
    dependencies and GitHub actions, each a pull request under the
    unchanged dependency policy. The workspace has no third-party crate;
    the fuzz crate pins `libfuzzer-sys` and the crates it brings, none of
    them libfuse. A new dependency is the owner's decision with the
    `add-dependency` checklist, whose hand check of bundled C would read
    the bundled files: a crate that bundled libfuse's implementation
    files could not be checked without the reading decision 1 bars.
    Decision 3 does not apply: Dependabot takes no wire fact from any
    header or document, and its updates change no specification's
    sources. No change.

### Pre-landing sweep (criterion 3)

**The inspected revision** is `cbfe22d`: the accepted text (`ec4ce49`),
the dated acceptance edits (`81514f7`, `a3b665a`), and one fix of a
stale sentence in ADR 0004's correction entry (`cbfe22d`). The diff from
`cbfe22d` to the commit that adds this record changes only this Review
section and the per-line hit list
[docs/reviews/2026-11-30-adr-0007-n31-sweep-hits.md](../reviews/2026-11-30-adr-0007-n31-sweep-hits.md),
which is part of this record (EXECUTED by the author before committing:
`git diff --stat cbfe22d`, two files; every changed line of this file
lies after the "Review" heading).

**Searches.** EXECUTED by the maintainer's session on the development
machine, over every tracked file, `git grep -n -i -F -e '<key>' <rev>`
for 43 keys: the first run's 26, the five widened keys (`don't-copy`,
`were read`, `implementation's source`, `ADR 0007`, `libfuse`), `0007`,
the nine N31 keys, `ADR 0004` and `0004`. Run at `a3b665a`
(2026-11-30T18:33:36Z) and at `cbfe22d` (2026-11-30T19:11:20Z); the two
runs differ only by the stale line `cbfe22d` removed (`ADR 0007` 59 and
58 lines, `0007` 185 and 184). Lines (files) at `cbfe22d`: `AF_RXRPC` 22
(9); `kafs` 21 (9); `AuriStor` 45 (21); `don't copy` 21 (13);
`don't-copy` 25 (15); `dont-copy` 26 (21); `Facts, not expression` 5
(2); `other implementations and observed behaviour` 1 (1); `source in
prompts` 3 (2); `model's prompt` 6 (5); `in a prompt` 3 (1); `Specs from
source` 3 (2); `specification from source` 4 (1); `specifications from
source` 2 (1); `from source` 16 (7); `not read` 152 (68); `was read` 68
(42); `were read` 37 (29); `implementation's source` 45 (29); `ADR 0001`
200 (58); `0001` 271 (80); `ADR 0007` 58 (30); `0007` 184 (38);
`contains no code` 6 (4); `no code from` 13 (10); `ported` 912 (193);
`translated` 17 (10); `clean-room` 26 (14); `clean room` 9 (5);
`similarity audit` 16 (4); `IPL` 290 (66); `libfuse` 99 (26); `N31` 125
(19); `interface-definition` 19 (11); `interface definition` 43 (26);
`type definition` 10 (7); `generated definition` 19 (11);
`implementation history` 13 (10); `allowlisted specification passage`
12 (10); `Evidence for any wire fact` 4 (3); `black-box fixture` 20
(12); `ADR 0004` 1,019 (148); `0004` 1,185 (164). The output is kept with
the maintainer's records. The per-line hit list of `ADR 0004` and
`0004` was regenerated at `cbfe22d` (EXECUTED by the author at
2026-11-30T19:14:16Z; its commands are in it): `ADR 0004`, 1,019 lines
(A1 32, A2 1, A3 1, A5 813, C 172); `0004`, 1,185 lines (A1 35, A2 1, A3
1, A4 1, A5 856, B 24, C 267). Every line is in exactly one group, and
no A5 line contains "N31".

**Read in full.** INSPECTED, every line to the last, of 336 files, the union of: every
file with a search hit (316, matches in another sense included), every
path changed since `8c0cbad` (33), and the 89 files of the discovery
list. The readers, given only their
slice and the exclusion of the barred sources:

- GLM 5.4, high effort, through the GLM lane, 14 slices, 217 files, each
  run passing the lane's gate (served model `glm-5.4`), at `a3b665a`;
- Claude Sonnet subagents of the maintainer's session, 13 slices, 119
  files, at `a3b665a`;
- `docs/adr/0004-architecture.md` read again in full at `cbfe22d` by a
  Claude Sonnet subagent, for the one changed line.

Each report lists every file with the last line read, checked by the
maintainer's session against the files' line counts, and every hit with
whether it is consistent with this ADR. No report shows content from the
barred sources. The reports are kept with the maintainer's records.

**Inventory, on full reads.** Every file of the inventory above,
historical records included, now rests on a full read. Its dispositions
stand, except for what acceptance did:

- ADR 0001: annotated by its status line (`81514f7`), no other change.
- ADR 0004: the overview's status line names this ADR (`81514f7`); its
  correction entry is dated and its stale sentence fixed (`cbfe22d`);
  part 4's status line and a one-line note at N31 (`a3b665a`).
- ADR 0002: its correction entry is dated (`81514f7`).
- `docs/adr/README.md`: the rows for 0001, 0004 and 0007 (`81514f7`).
- `docs/reviews/2026-11-30-adr-0007-n31-sweep-hits.md`, new: part of
  this record; `docs/reviews/README.md`: its index row. Both are
  historical records.

The readers marked no inconsistent hit in a file outside the inventory.
Their hits in the files under "Other search hits", and in the Rust files
of the all-file runs, are matches in another sense, as recorded above.

**libfuse material in live use,** at `cbfe22d`. Each rests on an allowed
source (decision 1, point 2), so none carries a measurement gap and none
needs a blocker link. The lines that cite libfuse or a claim record row
sourced from it (DES-023, DES-024, DES-026, DES-029 to DES-032 from its
public header files; DES-035 from the mount.fuse3(8) man page; DRV-065,
DRV-066, DRV-069 and DRV-070 from its published API documentation;
DRV-072 from its published README): ADR 0004, part 1, lines 20 to 22,
570, 624, 905, 1059, 1061, 1063 and 2086; part 2, lines 17, 39, 41, 46,
48, 52, 53, 57, 58, 60, 73, 77, 81, 257, 280, 303, 325, 328, 345, 348,
376, 377, 412, 2032 and 2034; part 3, line 843; part 4, lines 91, 93,
1489, 1502 and 1803; `docs/specs/fuse-codec.md`, lines 404 and 778. Every
other mention of libfuse in an active file states this ADR's rule (the
barred implementation files, or the allowed public headers and
documentation), or says IronAFS contains no code from it. The research
notes' mentions are historical: package versions, and the mount.fuse3(8)
man page.

**What the readers marked, and how each is resolved.**

1. This ADR's sweep record still said "proposed" and "PROPOSED" after
   acceptance: corrected in this commit (the sweep heading, group A4,
   "Criterion 3", the changed-files table's lead, and the rows for
   `docs/adr/README.md`, ADR 0001 and ADR 0004, part 4).
2. The 2026-11-18 platform-support research note names, among the
   sources it read, a file of a vendor kernel's FUSE implementation
   (line 359). A historical record that predates the rule: not
   rewritten. Its place in the inventory and the status of the two
   claims that use facts from that kernel (PLT-031 and PLT-M10) stand as
   recorded above; a full read confirms it.
3. ADR 0004's overview, lines 823 to 827: the evidence of the
   2026-11-21 amendment summarises N31 without decision 3. A dated
   Review entry: not rewritten. The overview's and part 4's status lines
   and the note at N31 carry the change.
4. Cross-references checked: part 1's status line need not name this
   ADR, because part 1 holds no N31; the ADR 0004 decisions that the
   seams specification, the coding standards and ADR 0006 cite are not
   N31; the claim ids part 1 cites for FUSE behaviour are those of the
   libfuse list above, or the kernel's UAPI header (DES-022).
5. A reader found `docs/reviews/README.md`, line 106, absent from the
   hit list made at `eeb5c52`, before that line existed: the list
   regenerated at `cbfe22d` holds it, in group C.
6. Readers could not confirm from historical records alone whether an
   interface header they cite is registered: registration is what
   decision 3 requires before use, and the one unregistered edition in
   live use is recorded under PLT-031 and PLT-M10 above.

**Per actor,** at `cbfe22d`, for decisions 1 to 3, as the readers saw
it there. Every instruction the table under "Per actor" names was read
in full (at `a3b665a`, and `docs/adr/0004-architecture.md` again at
`cbfe22d`), and each was marked consistent with this ADR: `AGENTS.md`,
`CONTRIBUTING.md`, `AI.md`, the pull request and design-question
templates, the `review-lanes`, `rust-review`, `phase-lifecycle`,
`land-change` and `wire-format` skills, `docs/specs/README.md` and
`docs/research/README.md`. At `cbfe22d` that wording was narrower than
the table now gives: rule A named the kernel's UAPI headers, not the
tree's manifests, and `AGENTS.md`, `CONTRIBUTING.md`, the research guide
and `phase-lifecycle` said an open FUSE question is measured; rule H,
in rules 3 and 14, the note at N31, the seven quotation headings and
the table's own definition, named registered operating-system interface
headers only; and `AGENTS.md` barred naming the sources' internals in a
prompt only. The bots' configuration (`.github/workflows/ci.yml`,
`.github/dependabot.yml`) is unchanged since `8c0cbad` and was read in
full; the dispositions above stand.

**Per actor, by revision.** The revision each row's result rests on:

| Rule | Its result rests on | Wording changed later, and what checked it |
|---|---|---|
| C, S, D | `cbfe22d` | none in the instructions this ADR changed. `AI.md` and `review-lanes` changed with `main`'s #280, read in full at `5a07493` (candidate comparison) |
| N | `cbfe22d` | none in its instructions, but for `review-lanes` (#280, as above) |
| A | `cbfe22d` for headers and measurement; later commits for the rest | `f73cdb5`: `AGENTS.md`, `CONTRIBUTING.md` (registered headers; the open-question option). `bc1a394`: decision 1, point 2 (edit B). Fix round 6: the manifests in `AGENTS.md`, `CONTRIBUTING.md` and rule 3; the open-question option in `docs/research/README.md` and `phase-lifecycle`. Fix round 7: the allowlisted passages in `AGENTS.md` and `CONTRIBUTING.md`. Checked by fix round 6's post-merge path record (below), GLM's verification of round 6 (PASS; the sweep of edits B and C marked fixed, with the allowlisted-passages minor that round 7 answers) and the third whole-change read (no finding on these instructions); round 7's change, by its record below, and neither round 7's verifications (in the findings they name) nor the fourth whole-change read has a finding on these instructions. Fix rounds 8 and 9: no change to these instructions; the fifth whole-change read found that `AGENTS.md`, `CONTRIBUTING.md` and rule 3 did not carry the owner's ruling on E74. Fix round 10: those three name the registered tree's directory layout under the ruling, and nothing more: its record below (the verifications after fix round 10: "Review rounds", above) |
| P | `cbfe22d` for prompts and briefs; fix round 6 for all other IronAFS text in `AGENTS.md` | checked as rule A's fix round 6 change |
| H | `cbfe22d` for registered headers; later commits for the manifests | `f73cdb5`: rule 3's route sentence (a wire fact, as rule 14 says). Fix round 6: the manifests in rules 3 and 14, row E74, the note at N31, and the table's definition of H. Fix round 7: the seven quotation headings refer to decision 3, point 1, for the class, and the note at N31 names the allowlisted passages. Fix round 6's change: checked as rule A's; the third whole-change read found the headings and "What it supersedes" still headers-only (answered in fix round 7). Fix round 7's change: its record below; round 7's verifications (in the findings they name) and the fourth whole-change read have no finding on it. The fourth read found row E74's attribution of its directory listing to decisions 1 and 3 wanting (fix round 6's wording). Fix round 9: row E74 and the codec's section 5.7 record the owner's ruling on the listing: its record below; neither GLM's check of round 9 nor the fifth whole-change read has a finding on them, and the fifth read's finding on the ruling concerns rule A's instructions. Fix round 10: no change to rule H's instructions (rule 3's bullet on N31 and rule 14 unchanged) |

### Candidate comparison

`main` was merged into the branch as `5a07493`, after the inspected
revision `cbfe22d`. The merge had one conflict, ADR 0002's correction
entries, resolved by keeping both, in date order (2026-11-29, then
2026-11-30). EXECUTED by the author: `git diff --stat
cbfe22d 5a07493`, 45 paths: this ADR, ADR 0002, the per-line hit list
and `docs/reviews/README.md`, and from `main` #280 (`docs/workflow.md`,
`AI.md`, `README.md`, the `review-lanes` skill and its review record)
and #47 (the test cell under `crates/xtask/`, its fixtures,
`Cargo.lock`, `REUSE.toml` and its review record).

- **Read in full.** INSPECTED at `5a07493`, every line to the last, by
  four Claude Sonnet subagent readers, the 45 paths in four slices. Every
  hit they found is consistent with this ADR; the text merged from
  `main` states no rule about the two barred sources, N31 or the
  audit.
- **Searches.** EXECUTED by the maintainer's session at `5a07493`
  (2026-11-30T19:19:46Z to 19:19:47Z), the same 43 keys over every
  tracked file. Against `cbfe22d`, the added lines are this ADR's own
  records and the paths merged from `main`; every file with a new hit is
  one of the 45 paths read in full.
- **Contracts re-checked** (`docs/workflow.md` §3, step 8). INSPECTED by
  the author: the diff `cbfe22d..5a07493` of `docs/workflow.md`,
  `AI.md`, `README.md` and the `review-lanes` skill (#280) changes who
  may implement and how a family counts as an author; brief template
  item 7, the source rules and the seats this ADR relies on are
  unchanged. #47 changes the test cell's package pins and APT trust, adds
  a dev-dependency on IronAFS's own `ironafs-test-support`, and fetches
  no kernel or libfuse source. No contract this ADR relies on changes.

### Paths changed after the merge (criterion 3, continued)

The counts and reads above stay pinned to their revisions (`cbfe22d`
and `5a07493`). After `5a07493` and up to fix round 6, seven paths
changed (fix round 7's are recorded after this table): EXECUTED by the
author of fix round 6 before committing, `git diff --name-only 5a07493`
on the round's working tree. For each path, the commits that changed it
and what was read at fix round 6's head (the commit that adds this
subsection):

| Path | Changed in | What changed | Read at the round's head |
|---|---|---|---|
| `docs/adr/0007-fuse-sources-not-read.md` (this ADR) | `f73cdb5`, `bc1a394`, `caf9460`, `6e3cf75`, fix round 6 | `bc1a394`: decision 1, points 2 and 5, and decision 3, point 1 (edits A to C, the owner's wording). The other commits: the status line (fix round 6) and this Review section only | In full, at `6e3cf75` in chunks to its last line, and each passage fix round 6 changed again after the change |
| `AGENTS.md` | `f73cdb5`, fix round 6 | the FUSE source list: registered headers only, and the open-question option (`f73cdb5`); the manifests, and the naming rule for all IronAFS text (fix round 6) | In full |
| `CONTRIBUTING.md` | `f73cdb5`, fix round 6 | the FUSE source list, as `AGENTS.md` | In full |
| `docs/specs/README.md` | `f73cdb5`, fix round 6 | rule 3's route sentence (`f73cdb5`); rules 3 and 14 name the manifests, and row E74 says which of its files are headers and which say what an architecture uses (fix round 6) | "Sources and provenance", rules 1 to 14, in full, and register rows E41 to E74 |
| `docs/adr/0004-architecture-4-negotiation.md` | fix round 6 | the note at N31 names the manifests | the status line and N31 in full |
| `docs/research/README.md` | fix round 6 | the open-question option | In full |
| `.claude/skills/phase-lifecycle/SKILL.md` | fix round 6 | the open-question option | In full |

**Searches.** EXECUTED by the author of fix round 6 at
2026-12-01T01:15:20Z, on the development machine: the 43 keys of the
pre-landing sweep over the six paths other than this ADR, at `5a07493`
(`git grep -n -i -F -e '<key>' 5a07493 -- <path>`) and on the round's
working tree (`grep -n -i -F -e '<key>' <path>`). Summed over the keys,
lines at `5a07493` and at the round's head: `phase-lifecycle` 11 and
11; `AGENTS.md` 26 and 27 (`libfuse`, the naming sentence);
`CONTRIBUTING.md` 15 and 15; ADR 0004, part 4, 44 and 44;
`docs/research/README.md` 10 and 10; `docs/specs/README.md` 194 and 196
(`ADR 0007` in row E74, and in rule 14, where a reflowed line now holds
the whole name; `0007` in row E74; one fewer `interface definition`, in
row E74). Every new hit is in a passage this table names. This
ADR's own hits are its text (group C).

**Against the decisions.** Each changed restatement was read against
decision 1, point 2, and decision 3, point 1, at the round's head: it
names the registered UAPI tree's headers and the manifests that say
which headers an architecture uses, and adds nothing the decisions do
not say. "What it supersedes" was left unchanged in fix round 6; in fix
round 7 its paragraph on ADR 0004 was aligned with decision 3 by an
owner-approved edit (edit D, above).

**Fix round 7's paths.** Fix round 7 changed, besides this ADR,
`AGENTS.md` and `CONTRIBUTING.md` (the allowlisted passages), the note
at N31 in ADR 0004, part 4 (the same), and the quotation headings of
the seven specifications named in the N31 searches (they refer to
decision 3, point 1, for the class). Read by the round's author: each
changed passage and the passages around it, after the change; this ADR
in full, in chunks to its last line, before the change. EXECUTED by the
author of fix round 7 at 2026-12-01T01:55:43Z on the development
machine: the 43 keys over those ten paths, at `5a07493`, at `f15c018`
and on the round's working tree. Summed over the keys, the lines are the
same at `f15c018` and on the working tree for each path (`AGENTS.md`
27, `CONTRIBUTING.md` 15, ADR 0004, part 4, 44, `callbacks.md` 194,
`directory-format.md` 79, `keepalive-and-server-time.md` 100, `rx.md`
101, `vl-fs-read.md` 126, `wire-time.md` 95, `xdr.md` 90), and at
`5a07493` for all but `AGENTS.md` (26, as above). Each changed passage
was read against decision 3, point 1: it adds nothing the decision does
not say.

**Fix rounds 8 to 10's paths.** Fix round 8 changed this ADR only:
INSPECTED by the author of fix round 9 from the tree objects of
`bc6da05` and `1dd2386` (`git cat-file -p`), in which only
`docs/adr/0007-fuse-sources-not-read.md` differs. Fix round 9 changed,
besides this ADR, ADR 0004, part 2 (a dated note at Context point 9 and
at L2's "Why"), row E74 in `docs/specs/README.md`, and
`docs/specs/fuse-codec.md`, section 5.7 and section 12's E74 row. Read
by the round's author: this ADR in full, in chunks to its last line,
before the change; in ADR 0004, part 2, the opening, the Context to
point 12, L2 in full and N31 in part 4 (the form of its note); row E74
and its neighbours; the codec's opening, section 5.7 and section 12;
each changed passage again after the change. EXECUTED by the author of
fix round 9 on the development machine: the 43 keys in one `git grep -c
-i -F` run over those three paths, at `1dd2386` and on the round's
working tree. Lines with a hit of any key: ADR 0004, part 2, 25 and 27;
`docs/specs/README.md` 99 and 99; `fuse-codec.md` 19 and 20. The new
lines are the two notes and one line of section 5.7, each naming ADR
0007. The line numbers this record gives for ADR 0004, part 2, are
those at their revisions; from fix round 9, that file's lines after
Context point 9 move by three, and those after L2's "Why" by seven.
Each changed passage was read against decision 1, point 2, and the
owner's ruling on E74: it adds nothing the decision and the ruling do
not say.
Correction (fix round 10): that sentence holds for row E74 and the
codec's section 5.7 and section 12. The two notes in ADR 0004, part 2,
are not about E74: they add a pointer to #287, which decision 1 and the
ruling do not say. Checked by fix round 10's author against #287's
disposition here (H5, and "Read by the author", above): each note says
PLT-031 and PLT-M10 are pending under #287 and the cited text is
unchanged, and the note at Context point 9 adds that #287 blocks the
first work that relies on either, as that disposition records.

Fix round 10 changed, besides this ADR, `AGENTS.md` and
`CONTRIBUTING.md` (the FUSE source sentence of "Don't copy") and
`docs/specs/README.md` (rule 3's FUSE source bullet): each names the
registered UAPI tree's directory layout, by the owner's ruling on E74.
Read by the round's author: this ADR in full, in chunks to its last
line, before the change; `AGENTS.md`, lines 45 to 79, `CONTRIBUTING.md`,
lines 70 to 104, and `docs/specs/README.md`, lines 195 to 244 and row
E74; `docs/workflow.md`, §3, steps 6 to 8; `docs/specs/fuse-codec.md`,
section 5.7; the two notes in ADR 0004, part 2; each changed passage
again after the change. EXECUTED by
the author of fix round 10 on the development machine: the 43 keys in
one `git grep -c -i -F` run over those three paths, at `b57d6c4` and on
the round's working tree. Lines with a hit of any key: `AGENTS.md` 14
and 15; `CONTRIBUTING.md` 9 and 10; `docs/specs/README.md` 99 and 99.
Each new line is the pointer to ADR 0007 in the changed sentence. Each
changed passage was read against decision 1, point 2, and the owner's
ruling on E74: it names the directory layout as part of the registered
tree and adds nothing else; rule 3's bullet on N31 (decision 3) and
rule 14 are unchanged.

### No reading of barred source (criterion 4)

INSPECTED by the maintainer's session: each lane's run record and
transcript, and its own session. EXECUTED by the maintainer's session on
the development machine, 2026-11-30: a pattern scan of every transcript
for file names of the barred sources and for web-tool calls. This
record names the barred sources by category only.

**Scope.** The checks below are those this record has held since it
was first written (`4ea3074`), before `main` was merged, except item
6's correction, which is new in fix round 6 (an inspection by that
round's author at `6e3cf75`). They cover the runs listed under "Checked
runs", the controller's up to that commit. The runs that came later
are listed under "Later runs, not covered by these checks": for each,
this record gives its read scope where one is recorded and says where
none is, and makes no claim about its channels.

**Sessions and lanes that worked on issue #279.** Checked runs:

- the controller: the maintainer's Claude Code session
  (`claude-opus-5-5`), across two sessions on 2026-11-29 and 2026-11-30;
- the issue brief, before filing: GPT-6.2 Sol, high, through the codex
  CLI, 7 runs (the review and six verifications); GLM 5.4, high,
  through the GLM lane, 4 runs (the review and the verifications of v3,
  v4 and v8);
- the proposal, its fix rounds and its records: one Claude Opus 5.5
  subagent, the author;
- the discovery pass: 7 Claude Sonnet subagent readers, and 4 more that
  read slice 4 again (the keyword scan of the first slice-4 reader was
  voided);
- the review seats: GLM 5.4, high, 6 runs (the review and the
  verifications of fix rounds 1 to 5); GPT-6.2 Sol, high, through the
  codex CLI, 8 runs (the review, the verifications of fix rounds 1 to 5,
  and the two scoped checks of group A5 and of the per-line hit list);
  DeepSeek Flash, max, 1 judgement run (on N31);
- the pre-landing sweep: 13 Claude Sonnet subagent readers and 14 GLM
  5.4 high reader runs at `a3b665a`, and 1 Claude Sonnet reader at
  `cbfe22d`.

Later runs, not covered by these checks:

- the controller, after `4ea3074`, in the work this section records:
  the candidate comparison's searches at `5a07493` (the 43 keys over
  every tracked file, "Candidate comparison", above), and its N31
  source check during fix round 7, at `15e3f40` (N31 in ADR 0004, part
  4, and register rows E54, E70 and E74, "Findings and their
  dispositions", Judgement, above). Each read scope is the one given
  there; any other work of the controller's after `4ea3074` is not
  recorded here;
- GPT-6.2 Sol, high, through the codex CLI, five whole-change reads,
  each in a fresh session, of the change's diff at its head:
  `15e3f40..5a07493`, `15e3f40..6e3cf75`, `15e3f40..f15c018`,
  `15e3f40..1dd2386` and `15e3f40..b57d6c4`; and the third reader's
  verification of fix round 7, `f15c018..bc6da05`, in that reader's
  session. What each opened beyond its range is not recorded. With
  GPT's 8 checked runs, 14 GPT review-seat runs before fix round 10's
  verification, 15 with it;
- 4 Claude Sonnet subagent readers of the candidate comparison: the 45
  paths of `cbfe22d..5a07493`, read in full at `5a07493`;
- DeepSeek Flash, max: the refutation run on H5, which read the
  findings and the move of PLT-031 and PLT-M10 to #287;
- GLM 5.4, high: the verifications of `b83fb8d..6e3cf75`,
  `6e3cf75..f15c018` and `f15c018..bc6da05`, and the checks of fix
  round 8, `bc6da05..1dd2386`, and fix round 9, `1dd2386..b57d6c4` (the
  ranges; what each opened beyond them is not recorded);
- the authors of the fixes after `4ea3074`, all Claude Opus 5.5 (subagents
  of the maintainer's session through fix round 7; fix round 8, the
  maintainer's session itself; fix rounds 9 and 10, headless sessions on
  the API lane):
  their read scopes are not recorded here, except fix round 6's (the
  paths its record names, above), fix round 7's, a fresh subagent
  (this ADR in full, the passages its record names, and the controller's
  retained round records and the findings in its brief), and fix round
  9's, a headless Claude Code session on the API lane (the passages its record names, above, fix
  rounds 7 and 8's commit messages, and the findings, permission,
  proposal and proposed squash message in its brief; not the
  controller's retained round records), and fix round 10's, a fresh
  session (the passages its record names, above, and the findings,
  the owner's decision and the proposed squash message in its brief;
  not the controller's retained round records). Fix round 8's
  author's read scope is not recorded.

The two verifications of fix round 10 ("Review rounds", above): the
fifth whole-change reader, in that read's session, read the round's
diff `b57d6c4..7df670b` and its brief; GLM read the same diff in the
session of its round 6 verification, with its brief. Neither read the
controller's retained round records.

This record names no other run on issue #279 after `4ea3074`: no
review of a follow-up issue's text, #287's included, is recorded here.

**Each channel, checked:**

1. **Files opened.** Every lane read only tracked files, in a frozen
   clone or the worktree, and the briefs and reports written for it. No
   lane opened a file of the barred sources.
2. **Web.** No lane of the proposal, review or sweep stages made a web
   call: no transcript holds a web-tool call, and every brief forbade
   search. One lane of the brief stage did: GPT verification v4 searched
   the web for libfuse's public API documentation, and reported that the
   results showed indexed excerpts of libfuse's implementation files,
   which it had not asked for and did not open or quote. It was logged
   privately on 2026-11-30, and the owner ruled the same day that it
   counts under this criterion, recorded with its containment.
3. **Material supplied in briefs.** Every written brief carried the
   exclusion and named register row E70.
4. **A follow-up without the exclusion,** a lapse in what was supplied:
   one short follow-up message to the author (asking for part 4's status
   line) carried the two opening lines on credentials but not the
   exclusion. The author had the exclusion from its earlier briefs in
   the same session. No content reached the author through it.
5. **Context loaded into every Claude session.** The maintainer's
   private session notes, loaded into each Claude Code session and
   subagent, named three files of the kernel's FUSE implementation, in
   an entry about an earlier exposure logged in register row E70's
   context. Names only, no content. Removed on 2026-11-30: the notes now
   name the category only.
6. **Tool results.** Lanes that read the tracked historical records saw
   the name of a file of a vendor kernel's FUSE implementation that one
   of them cites: the 2026-11-18 platform-support research note, line
   359, among the sources it read. Names only, from IronAFS's own
   tracked text. Correction (fix round 6): this item said a second
   record, the ADR 0004 claim record, names such files too. It does
   not. INSPECTED by the author at `6e3cf75`, by the paths of every
   FUSE link and file name it cites, without opening any cited file: its
   FUSE sources are UAPI headers (upstream and a vendor kernel's),
   FreeBSD's FUSE interface header, the kernel's FUSE documentation,
   libfuse's public headers, change log and published documentation,
   man pages, and other projects' public pages.
7. **Model output.** No verdict or answer of any seat names a file of
   the barred sources. One Sonnet sweep reader's private report quoted a
   file name of the kernel's FUSE implementation from that research
   note. In three GLM runs, the model's private reasoning named file
   names of both barred sources from its own knowledge while checking
   that the diff names none; none reached its output.

No content of the kernel's FUSE implementation or of libfuse's
implementation files reached any checked session or run by any channel,
except the unopened search-result excerpts of item 2. For the later
runs listed above, this is not established by this record.

**Result: FAIL** on item 2, counted by the owner's ruling, and reported
to the owner. Item 4 is a lapse in a brief, and items 5 to 7 are names,
not content; they are reported to the owner, for acceptance, alongside
it. On 2026-11-30 the owner accepted the FAIL as recorded, with its
containment: "Accept the FAIL as recorded (Recommended)".

