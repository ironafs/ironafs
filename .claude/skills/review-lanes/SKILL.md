---
name: review-lanes
description: MAINTAINER'S CONTROLLER SESSION ONLY (the maintainer's own session, set up by their private instructions; it needs the maintainer's local lane tooling). Other agents never use it. Use before dispatching any review, design, research or refutation seat in this repository (codex/GPT, GLM, Gemini via agy, DeepSeek, Claude subagents) — which lane takes which seat per change class, the approvals for this repo, model pins and effort, the brief template, the did-it-run checks, and how the result becomes a docs/reviews record. Triggers on "review", "second opinion", "cross-model", "codex", "gemini", "glm", "deepseek", or a class P/S/R change reaching its review step.
---

# Review lanes for IronAFS

**For the maintainer's controller session only** (set up by the maintainer's
private instructions).
It relies on the maintainer's local lane tooling. Other contributors' agents
skip it; a contributor's PR is reviewed by the maintainer's lanes after it is
opened.

This skill says **which** seat runs and **what it must contain** for this
repository. **How** to run each lane is in the global skills: `codex-review`,
`gemini-review`, `glm-review` and `deepseek-review`. Use their commands; do
not copy them here.

## Approvals for this repository

All four outside families are approved for IronAFS source (owner,
2026-11-18). CLIs first. Use `openai_lane.py` on the owner's OpenAI API
credit (owner, 2026-11-23) only for GPT read-only seats at pins listed in
its tables. For `gpt-6.2-sol` read-only seats, use whichever route has quota at
the pinned effort. Run `gpt-6.3-astra` only through the codex CLI until a route check
confirms that `openai_lane.py` serves that pin at `xhigh`. GPT implementation
always uses the codex CLI. Credit both routes as `codex` and name the route
in the record (`docs/workflow.md` §2). The global `openai-lane` skill
explains how to run the API route.

## Which seat, by class

Use "Seats by class" in `docs/workflow.md` §2; it is authoritative, and
`AI.md` explains it. Required seats come from a family that did
not write the change, as §2 defines it (any of its retained text or code,
or the design or contract it was built from), counting outside
contributors' declared tools. The one exception is "The second seat" in
the same section. Record what it asks for when its fallback is used.

Security reviews go to GPT read-only, a
Claude seat, GLM or Gemini (at `gemini-4-neon-high`, or
`gemini-4-carbon-high` under the fallback), whichever family wrote none of
the change under the same rule, never to DeepSeek. Prefer a Claude seat
when Anthropic wrote none of the change and the seat is available at
Claude's pin, Mythos 5.2 (`docs/workflow.md` §2, "Security review").
Embargoed security work goes only to the Anthropic and OpenAI lanes until
disclosure (`docs/workflow.md` §2). A same-family review is an extra
self-check, never a required seat, outside that exception.

## Model pins and effort

The model and effort for every seat come from the routing table in
`docs/workflow.md` §2, "Model routing", after the seat's family is chosen.
Family choice checks availability at each candidate's pin for the
judgement seat (step 1 below), and at Claude's pin, Mythos 5.2, for the
security-review preference (above). In short:

| Lane | Light | Standard | Ordinary class S and R reviews | Strongest |
|---|---|---|---|---|
| codex (GPT) | `gpt-6.2-sol` medium | `gpt-6.2-sol` high | `gpt-6.2-sol` xhigh | `gpt-6.3-astra` xhigh |
| gemini | `gemini-3.8-flash-medium` (helpers), `gemini-4-argon-medium` (gathering) | `gemini-4-neon-medium` | `gemini-4-neon-high` | `gemini-4-neon-high`, also for security reviews and security disputes |
| glm | `glm-5.3-flash` (helpers), `glm-5.3` high (gathering) | `glm-5.3` high | `glm-5.3` high | `glm-5.3` max |
| deepseek | `deepseek-flash` default | `deepseek-flash` default | `deepseek-flash` default | `deepseek-flash` max |
| Claude | Haiku (helpers), Sonnet (gathering) | Opus 5.6 | Opus 5.6 | Mythos 5.2 (`fable` alias, serves `claude-mythos-5-2`) |

- Light models never hold a required review seat. Fix verification uses the
  pin that `docs/workflow.md` §2, "Fix verification", gives.
- Research gathering stays light or standard; a load-bearing question's
  view is formed on the strongest tier, reading the gathered dossier
  inlined, without web access; any other view on the standard tier. Claude Code
  subagents for gathering pass a lighter `model` explicitly instead of
  inheriting the session's.
- Outside the strongest row, promotion is only for implementation, after
  two completed attempts on the same defect fail at the seat's pinned
  tier, each recorded. Codex implementation starts at `gpt-6.2-sol` at
  `xhigh` in fast mode, or at `gpt-6.3-astra` at `xhigh` in fast mode when
  the brief records that the difficulty warrants it (owner's decision,
  2026-12-18, confirmed 2026-12-19; it replaces the Astra default of
  2026-12-11). See "Promotion" in `docs/workflow.md` §2.
- DeepSeek runs off-peak only. Check `agy models` before pinning a Gemini
  id; ids change.
- Gemini runs Neon first. Carbon at the same effort only in the two cases
  `docs/workflow.md` §2 "Gemini: Neon first" gives (a void or INCONCLUSIVE
  Neon run; a reason recorded before the seat's first Gemini run), with
  the record linking both runs; where Neon is unavailable, Carbon at the
  same effort counts as Gemini's availability. A Gemini
  verdict carries "uncalibrated on IronAFS" unless a calibration covers its
  pin, effort and kind of seat. Today Neon High and Neon Medium are
  calibrated with repository access for code reviews and design or
  specification reviews at their ordinary review pins. Refutations, fix
  verifications, the strongest tier and the consistency pass are not
  covered. Carbon Medium is calibrated for code and security reviews,
  inlined with tools disabled (`docs/workflow.md` §2, "Calibration"). Every Gemini run with repository access passes
  `--settings '{"allowNonWorkspaceAccess":false}'`.
- At high, `glm-5.3` passed the IronAFS code-review suite
  ([calibration record](../../../docs/reviews/2026-11-21-lane-calibration.md#what-the-pass-covers)).
  Verdicts from every other `glm-5.3` seat, including max-effort seats and
  document reviews, carry "uncalibrated on IronAFS" until a calibration on
  IronAFS material covering the pin, effort and kind of seat passes
  (`docs/workflow.md` §2, "GLM: 5.3").
- A resumed codex session does not keep its model and may not keep its
  service tier. On every `codex exec resume`, pass `-m` and the effort
  again and check the served model and effort in the lane's log. For
  implementation, also pass the service tier for fast mode on every
  resume and recheck all three in the resumed run's rollout.

## Judgement seat

The rules are in `docs/workflow.md` §2, "Judgement seat". Use it when two
seats disagree on a point the work depends on and checked evidence does not
settle it, for any finding still disputed after the fix rounds, and for a
single seat's tail of one or two majors (below, "After the run"). For a
tail, A is the finding as the seat wrote it and B is the change's own text
it concerns, both quoted from their sources, never written by you.

1. **Choose the seat.** Exclude the work's authors, both disputing
   families, any family that took a side, and the controller's family if
   the controller argued a position, and any family unavailable at the
   pin `docs/workflow.md` §2, "Model routing", assigns to this seat.
   Security disputes: only GPT read-only, Claude, GLM or
   Gemini (at `gemini-4-neon-high`, or `gemini-4-carbon-high` under the
   fallback).
   Embargoed work: only Anthropic and OpenAI, and nothing about the dispute
   goes elsewhere. Then take the first remaining in the order GPT
   read-only, Gemini, Claude, GLM, DeepSeek. None left: the change waits and the
   blocker is recorded.
2. **Write the brief.** Open it with the two lines of the brief template
   below. Inline both positions as A and B. Check the whole
   brief, and anything it points to, for anything that shows who took
   either position (family, model or lane names used that way, trailers,
   transcripts, review records of the dispute); send none. Keep a technical
   name only when it does not reveal who took a side; otherwise use a
   neutral label and a source excerpt. Apply the same anonymity check to
   every file in the scope manifest. If the evidence cannot be shared
   anonymously, the judgement stays pending.
3. **Give it the evidence path.** Ask for each disputed fact checked at a
   primary source and labelled CONFIRMED with its link or UNVERIFIED. Give
   web access where the lane has it. For a seat without tools, inline the
   primary-source passages with their citations. If they cannot be inlined,
   use another family.
4. **Ask for a verdict:** A, B, a named alternative, or INCONCLUSIVE, with
   the exact rules or fix that follow.
5. **Check it.** Run the did-it-run checks below. Confirm every factual
   premise of the ruling at its source yourself. A premise that fails or
   stays UNVERIFIED keeps the dispute open: back to the seat with the
   evidence. Meanwhile the owner may choose a course of action, never a
   fact. If the work is changed so it no longer depends on the disputed
   fact, before or after the seat runs, record the judgement as moot once
   you have checked that, and keep every other review and merge gate.
6. **Record** the positions, the seat, the served model and effort, the
   deciding facts and your check. Contested rulings and owner decisions go
   to the owner. Until the dispute is settled, the merge waits.

## Brief template

Every brief starts with "Run no credential command. Run no command that
lists or prints git remotes or configuration." (`docs/workflow.md` §4).
That holds for review, design, research, refutation and judgement briefs,
and for implementer and fix-round briefs. A seat's brief then gives:

1. **What:** a commit range pinned by sha at both ends: for a first
   review, from the merge base (`$(git merge-base main <head>)..<head>`,
   written out as shas); for a fix verification, the fix's own commits and
   each fix's acceptance evidence; for step 8's whole-change read, the
   target base, the pull request head and the candidate squash tree, the
   entire substantive diff, in a fresh session.
   For a design in the working tree, the file and its sha256 prefix. And
   one bounded question.
2. **Context:** the one-line repository description, decisions that are fixed
   and must not be argued, and what is already known.
3. **The consistency pass** (`docs/workflow.md` §3a), named in the step 5
   briefs whenever any file is in scope. Apply §2's embargo rule and step
   5's exclusions. Use §2's consistency pass row for both seats in every
   class. Inline the full output of
   `cargo xtask reuse-report <merge-base>..<head>` in both briefs.
   Ask the verdict writer to check
   the inventory against the diff and make the comparisons in `rust-review`.
   Ask for a `## Consistency pass` section with `Commit: <full head SHA>`
   and one `- [label] <identity> | <text>` line for each added or changed
   definition. Copy the three tab-separated identity fields. Use `reuses`,
   `extends`, `new`, `departure` or `finding` as in `docs/reviews/README.md`.
   CI refuses `[new]` for every top score of 100 or more. Ask which
   candidates the writer inspected and what it compared by hand.
   Give the verifier (chosen under `docs/workflow.md` §3, step 5), distinct
   from the writer, the list,
   pinned diff, code and candidates. Ask it to check every label and
   reason, including rows without hits. Require actual reuse for
   `[reuses]`, the item extended for `[extends]`, compared sites for
   `[new]`, necessity and difference for `[departure]`, and a reuse
   target and disposition for `[finding]`. A relabelled copy fails.
   Obtain this check before finalisation, after disclosure under embargo.
   For prose that changes a contract, design or review rule, the brief
   names what it governs
   (decisions, specs, skills, code and tests) and asks for the check
   against each.
4. **Output rules:** findings with location, defect, consequence and fix; no
   style nits; unverifiable claims go in `uncertain`.
5. **Exclusions and scope**, before the artefact: "Do not read
   `CLAUDE.local.md`, `ironafs.code-workspace` or `.claude/skills/local-*/`;
   read only the files in scope." For a seat reading the repository, the
   scope manifest gives the expected files and any wider read rule, such
   as any tracked file in the snapshot. For a seat without tools, list the
   inlined parts in the manifest.
6. **Verified facts**, when a round follows earlier ones: the things already
   executed (commands, results, revisions), given as evidence, never as a
   list of what not to raise.
7. **No other implementation's source**, also before the artefact: never
   include OpenAFS, AuriStor or kernel AFS/Rx source, or name their files, functions or internal
   identifiers (ADR 0001, "AI models"). The Linux kernel's FUSE
   implementation and libfuse's implementation files are never included,
   fetched or read, by any seat, and none of their files, functions or
   internal identifiers is named (ADR 0007). A brief for FUSE work names
   the two excluded categories as such, which names nothing inside them,
   states the allowed sources, and tells a lane with web access not to
   fetch them. The protocol-milestone similarity
   audit is a separate seat, run outside the repository; none runs against
   those two (ADR 0007, decision 2).
8. **The check code goes last**, after the inlined artefact or file list, with
   an end marker the lane must confirm it saw. Placed before the artefact, it
   cannot detect a prompt that was silently cut short.

**A fix-round brief** (for the implementer) opens with the same two
lines, names the findings to fix, quoted as the seat wrote them, and says:
"Fix only what each finding names. Add no new mechanism; a needed
mechanism becomes a specification item or a change of its own, and is
reported, not written." Require the implementer to isolate each fix commit,
run `cargo xtask reuse-report --worktree HEAD` before committing and rerun
after edits. Retain the whole-change check against the merge base. Inspect
matches and neighbours and reuse equivalents or justify departures. Ask
for the command, base, comparisons and expected versus observed behaviour
at each caller, including unchanged callers. Check these against the commit.

**An issue brief before it is filed or dispatched** gets one non-author
review and one focused pass by a second non-author family on the same
revision (the draft file and its sha256 prefix). After two fix rounds the
stop rule below applies to the brief: a further fix round needs the
owner's permission for that brief alone (`docs/workflow.md` §3, step 3).
Defer a design point only as that step allows.

**When round 3 concludes**, write the convergence note (`docs/workflow.md`
§3, step 7), and bring it up to date after each later verification round.
Check it against the stop rule below before the next fix round is
written; no fix round past the second is written or dispatched before the
owner's answer.

For a seat reading the repository, use the snapshot and CLI setup in
`docs/workflow.md` §2, "Repository access". The controller can also inline
the artefact with tools disabled. Split inlined material at file boundaries,
keeping each part under a measured size (about 100 KB). A single file over
the cap stops the run. Never send a truncated file. Send nothing private,
and no memory notes.

Every run has an explicit timeout, and its transcript is kept as the record
of which files the lane opened.

## Did it run?

Check before believing any verdict. A run that fails any check is void, never
a pass:

- **Served model and effort:** they are the ones pinned, read from the lane's
  own log (the codex transcript header or rollout, the GLM gate line), not
  from the flags passed. Unknown provenance is INCONCLUSIVE; a default
  effort can silently mean no reasoning. For Gemini, the envelope plus the
  pinned id, as before; a Carbon run is checked against the Carbon pin of
  the fallback that dispatched it, or of the conversation it continues.
- **Completion:** the turn completed. A stream with no completion event is
  void, even if it holds a well-formed "PASS".
- **Check code and end marker:** both were echoed.
- **Output:** it parses and has a verdict. A lane that hit its output limit
  is retried once, then reported INCONCLUSIVE.
- **Gemini's thinking tokens** are above a measured floor: refusals and empty
  runs have shown about a quarter of a real review's count.
- **Real files:** every finding cites a file that exists in the reviewed
  range or tree. A report citing missing files is refused.
- **Full scope seen:** check repository reads in the transcript against
  the scope manifest's named files and any wider read rule. A repository
  read outside the brief's scope voids the run. The CLI's own output from
  a step in the same run is in scope. Any other read outside the snapshot
  voids the run, including reads of CLI sign-in material or files in
  another project. For an inline run, compare the inlined parts with the
  manifest. An unexplained gap is INCONCLUSIVE.
- **Input size and turns:** for a seat reading the repository, check the
  input size against the scope manifest and the turn count against the
  budget (`docs/workflow.md` §4).
- **Unchanged input:** for a working-tree review, the reviewed tree id or file
  hash still matches.
- **Implementer reports:** read which tests actually ran. A sandbox without
  network access can report "passed" with the deciding socket test never
  run. Grant network access only to an implementer run that needs it, set
  per run.
- **Rounds that don't count:** an inconclusive round never becomes the
  baseline that the next, diff-scoped round starts from. Each lane's
  last-reviewed commit advances only on a conclusive round. An inconclusive
  round's findings are still verified and recorded.
- **Frozen during a round:** neither the reviewed files nor the lane
  tooling change while a round runs; the tooling runs from a copy taken at
  dispatch. A change to either voids the round.

## After the run

- Verify every finding against the files before acting. Fix, refute with
  evidence, or defer with where it is tracked. Never accept or reject
  wholesale, and never count votes.
- **Your own rulings get a refutation seat.** Before your refutation,
  downgrade or deferral closes a blocker or major, or a move of a confirmed
  finding of any severity into a specification item (a deferral) closes
  it, a family that wrote none of the change, did not raise the finding
  and is not yours reviews it. The move stands only if that seat agrees
  the finding asks for mechanism the change need not decide. A
  disputed claim about what code does at run time goes to a seat that runs
  it; reading alone never settles it.
- For a fallback seat's finding about its own family's work, an independent
  family decides it and verifies any repair, minor ones included
  (`docs/workflow.md` §2, "The second seat").
- Write the record: in the ADR's Review section for an ADR, otherwise in
  `docs/reviews/YYYY-MM-DD-<slug>.md`. Give the seat, served model, effort,
  verdict (and a GPT seat's route: codex CLI or API), and each finding with its disposition. Redact paths outside the
  repository, hostnames, cell names and keys. Also:
  - record both consistency seats and their pins, identities covered by
    reference to the single verdict list, inspected candidates, floor,
    cap, cut counts, manual results, findings and corrections. Regenerate
    after scoped changes and verify the final set including revised
    reasons. Missing coverage, an unavailable seat or any open finding
    blocks finalisation.
  - tag each finding `origin:` (pre-existing, or introduced by fix round
    N) and `kind:` (correctness, contract, consistency between parts,
    missing mechanism, or other);
  - give each round a row that notes each dispatch's quota headroom
    before and after, where the lane reports it, or "not reported"; no
    cost figures (`AI.md`);
  - for a Gemini seat, the Carbon fallback's case and reason, and, where a
    Neon run exists, the link between it and the Carbon run (`docs/workflow.md` §2, "Gemini: Neon
    first");
  - put "uncalibrated on IronAFS" beside each verdict from a pin that has
    not passed a calibration on IronAFS material (`docs/workflow.md` §2,
    "Model routing");
  - from round 3 on, the convergence note: each seat's trend of blocker and
    major counts and of open confirmed correctness or contract findings of
    any severity, how many of the last round's findings the last fix
    introduced, and any drift in the kind of defect found;
  - for each fix round past the second: your request, your recommendation,
    and the owner's answer with its date;
  - for a fallback second seat: what `docs/workflow.md` §2, "The second
    seat", asks for;
  - for each fix round, each fix's acceptance evidence (`docs/workflow.md`
    §3, step 7);
  - for a whole-change read (step 8): its pins (target base, pull request
    head, candidate squash tree), the files read, the verdict, and any
    basis for carrying it forward to a later candidate.
- Only independent seats whose final verdict covers the landed tree go into
  `AI-Reviewed-by:` (ADR 0002; ADR 0003, point 7).
- Stop rule: stop patching when no blocker or major remains open, every
  confirmed correctness or contract finding is resolved at any severity,
  and no judgement is pending or inconclusive. Before landing, apply step 8,
  including any whole-change read it requires. After two fix
  rounds on one change, split it, move the mechanism into specification
  items, redesign it, or record the blocker. A further fix round needs the
  owner's permission for that change alone: you ask, with the latest
  convergence note and a recommendation, and recommend another round only
  when the note shows the counts falling, few findings introduced by the
  fixes, and the kinds narrowing (`docs/workflow.md` §3, step 7). A
  permission covers the fix rounds the owner names (one, unless they say
  more) for that change and never carries to another; before each, check
  the updated note and ask again if it no longer shows convergence. A convergence note alone never
  extends the limit. A scoped fix of an upheld tail, or of a finding still
  disputed after the fix rounds, counts as a fix round. A part split off
  unconverged keeps the parent's count; a redesign starts a new count. If
  too few eligible families are available, the change waits.
- A single seat's tail (one or two majors, no blocker, from one seat
  alone) goes to the judgement seat or, through the refutation seat, into
  specification items; never into another full round. The judgement seat
  rules whether each major holds as a correctness or contract defect in
  what the change decides:
  one that holds is fixed by a scoped fix verified under §2, "Fix
  verification" (a fix round, under the stop rule above), or
  the change is split, redesigned or its blocker recorded; one that does
  not hold is closed as ruled and recorded, and any mechanism it asks for
  becomes a specification item. Once the tail is closed, complete any
  whole-change read step 8 still requires; that read is not another full
  round.
- A part is converged when each required seat's last conclusive verdict
  covered its files at a pinned sha and no finding in them is open. Split
  it from the latest sha every required seat's verdict covers for those
  files (a verdict covers a later sha only if every change to the files
  since was a fix verified under §2, "Fix verification"), as a change of its
  own, with its own class and merge; its record carries the part's
  findings and their dispositions. The rest keeps the change's fix-round
  count.
- Apply both merge gates of `docs/workflow.md` §3, step 8: an
  independent required seat's verdict that covers the landed tree, and, when triggered, the
  whole-change read by an independent required seat in a fresh session. Check the record for its pins,
  files read and verdict, and that every fix verification concluded
  with its step 7 evidence.
