<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Workflow

How changes are made, checked and reviewed in IronAFS. Change it by commit,
with the reason in the commit body.

**The idea in one paragraph.** Every change gets a *class* that says how much
damage a plausible mistake in it could do. The class decides everything else:
what must be checked, which models review it, and who may merge it. Routine
changes stay fast; risky ones get more eyes. Claude Code runs the work as the
controller. By default, codex (GPT) writes most of the code, and Claude Code
subagents implement when needed. Other model families review the code, so
that no model is the only one checking its own work.

## 1. Classes: the ranking

Ask: *if this change has a plausible mistake, what goes wrong?* Pick the
highest class that fits. When unsure, pick the higher one and say so. Split a
change so most of it lands in a lower class.

| Class | A plausible mistake… | Needs before merge |
|---|---|---|
| **E** (editorial) | changes nothing the project claims or does | Links resolve; re-read the diff |
| **I** (internal) | changes internals only: refactors, tests, fixtures, harnesses | Tests and clippy green; one review by the first reviewer for the change's author (§2, "Seats by class") |
| **P** (public) | changes what a user, admin or peer *sees*: a CLI flag or output, a config key, an error message, a documented contract | Everything for I, plus the contract written first and one review by a family that did not write the change |
| **S** (safety) | breaks security, data, consistency or concurrency: untrusted input gets past a check, data is lost or served stale, a token leaks or reaches the wrong user, a task wedges or races | Everything for P, plus the design reviewed by another family *before* coding, the failure reproduced in a test, `/security-review`, and two families when it touches tokens, the wire or cache coherency: both non-author, but for "The second seat" in §2 |
| **R** (irreversible) | can't be undone: a wire or on-disk format we promise to keep, a release, making the repository public, a licence change | Everything for S, plus the owner's decision |

### What that means for an AFS client

| Change | Class | Why |
|---|---|---|
| Fix a typo in a doc | E | Nothing changes |
| Rename a private helper, extract a function unchanged | I | No input, output or stored byte can differ |
| Add tests for the XDR decoder | I | Tests never inherit the class of what they test |
| New `afs` subcommand or `--json` field | P | Users and scripts see it |
| Output of the `fs`/`tokens` compatibility aliases | P | Old scripts parse it |
| Config schema or a registry/plist key | P | Admins depend on it |
| Rx or XDR parsing, anything decoding fileserver replies | S | Hostile or broken servers send this data |
| Callback handling, cache invalidation, data cache | S | A mistake serves stale or wrong data |
| Token storage, per-user token lookup, the local IPC caller check | S | A mistake leaks a token or lets one user act as another |
| `unsafe` code, FSKit, SSPI or other OS bindings (no C Rx: ADR 0001) | S | Memory safety rests on hand-checked invariants |
| SMB message parsing, SMB session authentication and identity mapping | S | Local processes send this data, and a mistake lets one user act as another |
| Locking, async tasks, shutdown | S | Races and deadlocks |
| A cache format on disk we promise to read in later versions | R | Users' caches depend on it forever |
| First public release, going public, relicensing | R | Can't be taken back |

## 2. Roles and lanes

The lanes, dispatch and merges below are run by the maintainer's controller
session. A contributor does not dispatch lanes: they open an issue or a PR,
and the maintainer arranges the reviews the class needs (`CONTRIBUTING.md`).

All lanes were approved for this repository by the owner on 2026-11-18.
**CLIs first**: Claude Code, the codex CLI and the agy CLI. GLM and
DeepSeek run through headless Claude Code on their own endpoints. GPT has
two routes (owner, 2026-11-23). The codex CLI uses the ChatGPT
subscription. Read-only seats may also use the maintainer's
`openai_lane.py` on the owner's OpenAI API credit (the Responses API, with
read-only tools confined to the repository, a cost cap per run and a
did-it-run gate). Use the API only for pins listed in the lane's tables.
A `gpt-6.2-sol` read-only seat takes whichever route has quota at the pinned effort.
Run `gpt-6.3-astra` only through the codex CLI until a route check confirms
that `openai_lane.py` serves that pin at `xhigh`. Check the served model
and effort in the lane's own log and name the route in the review
record. Trailers credit both routes as `codex`, and
either counts as the OpenAI lane wherever a rule names it (embargoed work
included). GPT code is written only through the codex CLI. GLM may also
implement code (owner, 2026-11-29), but it implements nothing until a
separate change sets out how its code is received, checked and run. That
change is tracked in the patch protocol issue (#282). Until it lands, no
implementation task goes to GLM: its cells in the implementation rows of
"Model routing" below show "—", and the GLM pin in the strongest row does
not cover promoted implementation.

| Role | Who | How |
|---|---|---|
| **Controller** | the maintainer's Claude Code session (following the maintainer's private instructions) | Plans, briefs, routes, verifies findings, asks the owner for any fix round past the second (§3, step 7), lands changes after the owner's approval. Writes code itself only for work only it can run; other code comes from the implementers it dispatches. |
| **Implementer** | codex CLI, `gpt-6.2-sol` by default; `gpt-6.3-astra` when the difficulty warrants it | `codex exec` with a written brief, `xhigh` effort and fast mode. The brief names its pin, and a brief on Astra gives the reason. Reviewer eligibility follows "Seats by class". See "Security review" in "Seats by class" for how the controller keeps an eligible family free. |
| **Implementer when needed** | Claude Code subagents, Opus 5.6 | Dispatched by the controller, one task at a time, with a written brief, test first. |
| **Implementer when codex is out of quota** | agy CLI (Gemini) | Same brief; a session allowlist that denies git. It writes in its own worktree with `--sandbox --mode accept-edits --settings '{"allowNonWorkspaceAccess":false}'`, run from the worktree. Every `--add-dir` root lies inside that worktree, and brief paths sit inside them. In the test of 2026-12-19, its file tools wrote inside the working directory and were refused two writes outside it. Its terminal commands are limited by the sandbox and the allowlist. A run ended by a refused write is void. After each run, the controller keeps the run's tool-call transcript and checks its paths. It checks `git status` and `git diff` against the brief's paths, and looks for files changed outside the worktree. It then runs the checks and commits under §3 itself. |
| **Implementer (GLM), not yet in use** | GLM | No task goes to GLM until the patch protocol issue (#282) lands its change (above). When one does, its required seats follow "Seats by class", which skips Zhipu, and it goes to GLM only if Zhipu held none of its pre-code contract or design seats. |
| **First reviewer of implemented code** | The first eligible family in the family order under "Seats by class" | Lanes: `codex-review` (GPT read-only), `gemini-review` (Gemini Neon via agy), Claude Code subagents, `glm-review`, `deepseek-review`. The model and effort come from §2, "Model routing". |
| **Second family when the class needs two** | As "The second seat" under "Seats by class" says | DeepSeek off-peak only (not Mon–Fri 01–04 or 06–10 UTC). |
| **Design, rulings, research, refutations on work codex did not write** | GPT read-only on `gpt-6.2-sol` via `codex exec -s read-only -m gpt-6.2-sol - < brief.md` or `openai_lane.py`. For the strongest row (§2, "Model routing"), use `-m gpt-6.3-astra -c model_reasoning_effort=xhigh` through the codex CLI only until the API route check above passes. | When a second view is needed, the next eligible independent family in the family order under "Seats by class", at the model and effort for that seat in §2, "Model routing". |
| **Claude seats** (review, reproduction, hard judgement, security) | Claude Code subagents: Opus by default; Mythos 5.2 (`claude-mythos-5-2`, Claude Code's `fable` alias) for the strongest row of §2's "Model routing", including every Claude security review | Never a required seat on Claude-written work, except as "The second seat" ("Seats by class") allows. |

**A same-family review** (for example `/code-review` on Claude-written work,
or a GPT seat on codex-written code) may run as an extra self-check. It
counts as a required seat only under "The second seat" ("Seats by class").
A finding raised by one family is refuted, if at all, by a family that
neither wrote the change nor raised it.

- **The controller's rulings are reviewed.** When the controller refutes,
  downgrades or defers a blocker or major, or moves a confirmed finding of
  any severity into a specification item (§3, step 7; such a move is a
  deferral), a refutation seat reviews that ruling before it closes the
  finding: a family that wrote none of the change, did not raise the
  finding, and is not the controller's.
- **Runtime claims are settled by running code.** A disputed claim about
  what code does when it runs is settled by a seat that runs it (a
  reproduction, §3c's EXECUTED), never by reading alone.

### Seats by class

**Rule:** every required seat comes from a family that did not write the
change. The one exception is "The second seat" below. A family *wrote* a change if it wrote any retained text or code,
including fixes, or wrote a contract or design the change implements,
even when that contract or design is outside the diff. Drafting a brief,
commit message or review record alone does not count. Nor does having reviewed an earlier
draft, gathered or synthesised research the change draws on, or proposed
fixes that another family wrote in, as long as none of that family's text
is in the change; such a family may hold a required seat, and the review
record says what its earlier part was. Outside contributors' declared
tools count. By default, codex (GPT) writes most of the code. The controller
dispatches Claude Code subagents to implement when needed. GLM may implement
only after the patch protocol issue (#282) lands.

**Family order** (owner's decision, 2026-12-22). A required review goes to
the first available family in this order that wrote none of the change:
GPT read-only, Gemini, a Claude seat, GLM, DeepSeek. This covers the first
reviewer, the review of a contract or design before code, and the choice of
an independent family for the second seat. The fallback for that seat is
under "The second seat" below. A family that is to write the code does not
review its contract or design, and one that has reviewed them does not then
write the code unless another family reviews them first. So codex's work
goes to Gemini first, and Claude's to GPT read-only. Security reviews and
embargoed fixes follow their own rules below.

**The second seat** (owner's decision, 2026-12-27; #351). Where a review or
pass needs two families, the first seat goes to an independent one: a family
that wrote none of the change, nor of a design or contract it implements.
The second goes to another independent family if one is available at its pin
without using scarce quota. Otherwise a fresh Claude Code or Codex review
session of a family other than the first seat's may take the second seat, if
its family did not write most of the change, counting the design or contract
it implements. For this fallback:

- **Its family's own work.** An independent family decides findings about
  that work, and verifies every repair to it or written by that family. The judgement and refutation rules
  still apply. A ruling does not complete a required review or consistency
  check.
- **The first seat.** Its final verdict covers its required scope at landing.
- **The record** says that the fallback was used, what its family wrote, if
  anything, and why no independent family could take the seat at its pin
  without using scarce quota. A same-family review is not listed in
  `AI-Reviewed-by:` (ADR 0003, point 7).
- **Where it applies.** The second code seat, the second review of an ADR or
  of its amendment, and the verifier of the consistency pass (§3, step 5).
  Every other seat stays independent: the review of a design or contract
  before code, the whole-change read (§3, step 8), security reviews, and
  judgement and refutation seats. So do all seats for embargoed work and for
  work whose own plan is stricter.

**GLM as an extra.** GLM may also read any change its family did not write
as an optional extra. Such a read fills no required seat, and no change
waits for it, but its findings are checked like any other.

**Security review** (class S and R): GPT read-only, a Claude seat (always
Mythos 5.2), GLM, or Gemini at its security pin (Model routing),
whichever family wrote none of the change under "Seats by class" (no
retained text or code, and no contract or design it implements). Choose it
when the contract or design is assigned, so that one stays free, and
recheck it if the change's authors change. Prefer a Claude seat when
Anthropic wrote none of the change and the seat is available at Claude's
pin, Mythos 5.2 (owner's decision, 2026-12-11). Gemini first held this seat at
`gemini-4-carbon-medium`, on the evidence of its security-framed
calibration runs ([record](reviews/2026-11-22-gemini-security-seat.md));
its Neon pin has no such calibration yet (Model routing, "Gemini: Neon
first").

**Embargoed security fixes.** Until a vulnerability is disclosed, its report,
design, fix, tests and review records go only to the Anthropic and OpenAI
lanes (`SECURITY.md`):

- One of the two families writes the design and the fix; the other wrote
  neither and reviews both, including the security review and the
  consistency pass (§3a). During the embargo this reviewer may belong to
  the controller's family. Keep the pass private. After disclosure the
  controller obtains the second non-author family's check of every verdict
  under §3 step 5 before finalising the record.
- Seats that need another family (GLM, Gemini, DeepSeek) run after
  disclosure, before the fix is recorded as done. If a fix cannot ship safely
  without them, it waits.
- **Where the work lives:** before the repository is public, a local branch
  that is never pushed. Once it is public, an unpushed local branch, or a
  private GitHub security advisory's temporary private fork used only for
  preparing the fix. At disclosure the fix lands through a normal, approved
  squash PR, never the advisory's merge button, and the advisory is published
  with it. No public issue, comment, branch, commit message or review
  record mentions it until disclosure. At disclosure, the public issue and
  the review record are written (§6).

| Class | Required review seats | Also required |
|---|---|---|
| **E** | none (the owner re-reads it) | links resolve |
| **I** | the first reviewer | tests and clippy green |
| **P** | the first reviewer, and the contract reviewed by a non-author family before code | the contract written first |
| **S** | the design reviewed before code by a non-author family; the code by the first reviewer, plus a second family when it touches tokens, the wire or cache coherency; a security review | a test that reproduces the failure |
| **R** | as S | the owner's decision |

**Stop rule:** if too few eligible families are available (quota, an
outage), the change waits and the blocker is recorded. The bar is never
lowered to fit.

### Judgement seat

Disagreements are settled on evidence, never by counting.

- **When it runs.** Two seats disagree on something the work depends on (a
  finding, a design choice, a research conclusion), and the controller cannot
  settle it from evidence it has checked itself. Also for a finding still
  disputed after the fix rounds, and for a single seat's tail of one or two
  majors (§3, step 7), where it rules whether each one holds. **A pending
  or inconclusive judgement blocks the merge**, like an open confirmed finding (§3, step 8), and a reproduced
  failure blocks whatever the ruling says (§4).
- **Who sits it.** A family that is independent of the dispute: it wrote
  neither the work nor either position, and has not taken a side in it. The
  controller's family is excluded when the controller argued a position.
  Filter every family first, then take the first that remains in the
  family order ("Seats by class"). The filters
  are independence (above), availability at the pin "Model routing"
  assigns to this seat, and:
  - **Security disputes** (whether a security finding holds, or anything
    that would overturn part of a security review): only the
    security-review families (GPT read-only, a Claude seat, GLM, Gemini
    at its security pin), never DeepSeek.
  - **Embargoed work:** only the Anthropic and OpenAI lanes, and nothing
    about the dispute leaves them (brief, source lookups, record).

  If no family passes, the change waits (the stop rule), and the blocker is
  recorded, privately under an embargo. A ruling never removes a seat the
  class requires.
- **How it rules.** The brief inlines both positions as A and B. For a
  single seat's tail, A is the finding as the seat wrote it and B is the
  change's own text it concerns, both quoted from their sources, never
  written by the controller. The whole
  brief, and anything it points to, carries nothing that shows who took
  either position: no family, model or lane name used that way, and no
  trailer, transcript or review record of the dispute; the controller checks
  it before sending. A technical name stays only when it does not reveal
  who took a side; otherwise a neutral label and a source excerpt replace
  it. If the evidence cannot be shared anonymously, the judgement stays
  pending. The seat checks each
  disputed fact at a primary source and labels it CONFIRMED, with the link,
  or UNVERIFIED. A seat without tools gets the primary-source passages
  inlined with their citations. If they cannot be inlined, another family
  takes the seat. The verdict is A, B, a named alternative, or
  INCONCLUSIVE.
- **After it rules.** The controller confirms every factual premise the
  ruling rests on at its source before acting on it. A premise that fails
  or stays UNVERIFIED leaves the dispute open, and it goes back to the seat
  with the evidence. Facts are settled only by evidence, whoever settles
  them. While a factual dispute stays open, the owner may choose a course
  of action within the owner's authority, such as changing the work so it
  no longer depends on the fact; the owner also decides when the ruling is
  itself contested, or when the question is the owner's to decide.
- **Moot.** When the work changes so that it no longer depends on the
  disputed fact, before or after the seat runs, the controller checks that
  and records the judgement as moot; every other review and merge gate
  still applies.
- **The record** (§4, "After the run") gives both positions, the seat, the
  served model and effort (and a GPT seat's route), the deciding facts with their sources, and the
  controller's check.

### Model routing

**Seat first, then model.** The family for a seat comes from the rules
above: who wrote the work, the family order, the security-review
families (GPT read-only, a Claude seat, GLM, Gemini; never DeepSeek),
embargoed work (Anthropic and OpenAI only) and the judgement seat's order.
The table gives the model and effort for the chosen family. Family choice
also checks availability at each candidate family's pin for the judgement
seat, and at Claude's pin, Mythos 5.2, for the security-review preference.
The table governs over every other model pin in this file, `AI.md` and the
skills.

| Seat | GPT | Claude | Gemini | GLM | DeepSeek |
|---|---|---|---|---|---|
| **Light:** optional helpers | `gpt-6.2-sol`, medium | Haiku (`claude-haiku-5-5`) | `gemini-3.8-flash-medium` | `glm-5.3-flash` | `deepseek-flash`, default |
| **Light:** research gathering | `gpt-6.2-sol`, medium | Sonnet (`claude-sonnet-5-5`) | `gemini-4-argon-medium` | `glm-5.3`, high | `deepseek-flash`, default |
| Class I and P implementation | `gpt-6.2-sol`, xhigh in fast mode by default; `gpt-6.3-astra`, xhigh in fast mode, when the brief records that the difficulty warrants it | Opus (`claude-opus-5-6`), when needed | `gemini-4-neon-medium` (when codex is out of quota) | — | — |
| Class I and P required reviews, P contracts, refutations and verifications on I and P work, research synthesis that is not load-bearing | `gpt-6.2-sol`, high | Opus (`claude-opus-5-6`) | `gemini-4-neon-medium` | `glm-5.3`, high | `deepseek-flash`, default |
| Class S and R implementation | `gpt-6.2-sol`, xhigh in fast mode by default; `gpt-6.3-astra`, xhigh in fast mode, when the brief records that the difficulty warrants it | Opus (`claude-opus-5-6`), when needed | `gemini-4-neon-high` (when codex is out of quota) | — | — |
| Ordinary class S and R reviews, S design review before code, refutations on S and R work, reproduction, the consistency pass (both seats in every class) | `gpt-6.2-sol`, xhigh | Opus (`claude-opus-5-6`) | `gemini-4-neon-high` | `glm-5.3`, high | `deepseek-flash`, default |
| **Strongest:** the judgement seat, security reviews, class R designs, format freezes, architecture ADRs, promoted implementation, synthesis of a load-bearing research question | `gpt-6.3-astra`, xhigh | Mythos 5.2 (`claude-mythos-5-2`) | `gemini-4-neon-high`, where eligible, also for security reviews and security disputes | `glm-5.3`, max | `deepseek-flash`, max, where eligible |

- **Precedence.** A seat in the strongest row never runs on a lower tier; if
  no eligible family is available at that tier, the change waits (the stop
  rule). Every required review starts at the standard tier or above. Light
  models only take optional helper seats and research gathering.
- **Gemini: Neon first** (owner's decision, 2026-12-06). Every Gemini
  review, verification, refutation and judgement seat, and Gemini
  implementation, runs on the Neon pin the table gives; the light rows
  (Flash, Argon) are unchanged.
  - **Carbon fallback.** The controller dispatches Carbon at the same
    effort (`gemini-4-carbon-medium` for Neon medium, `gemini-4-carbon-high`
    for Neon high) in two cases only: (a) a Neon run for the seat was void
    or INCONCLUSIVE under the `review-lanes` skill's "Did it run?" checks;
    (b) before the seat's first Gemini run, the controller records why the
    seat needs Carbon (for example, Neon missed a defect of the same kind
    on the same artefact). The record links the Neon run, if any, to the
    Carbon run. A Neon run that reached PASS or FAIL is not followed by
    a Carbon run for case (a); its findings stand and are dispositioned. If the Carbon run is also void
    or INCONCLUSIVE, the seat is handled like any failed run. Where Neon is
    unavailable at its pin, Carbon at the same effort counts as the
    family's availability, including for the judgement seat and the
    security-review families. A review conversation started on Carbon
    before 2026-12-06 may finish on Carbon, its verification rounds
    included.
  - **Calibration.** A Gemini verdict carries "uncalibrated on IronAFS"
    unless a calibration on IronAFS material covers its pin, effort and
    kind of seat. Calibrated today:
    - `gemini-4-neon-high`, with repository access, for code reviews and
      design or specification reviews in ordinary class S and R reviews
      and S design review before code;
    - `gemini-4-neon-medium`, with repository access, for code reviews and
      design or specification reviews in class I and P required reviews
      and P contract reviews;
    - `gemini-4-carbon-medium`, with the artefact inlined and tools
      disabled, for code reviews and security reviews
      ([record](reviews/2026-11-22-gemini-security-seat.md)).

    The Neon cases were class S. Extending them to class R at High and to
    I and P at Medium is the owner's ruling (2026-12-20). Every other Neon
    verdict carries the label: refutations, fix verifications, the
    strongest tier (security reviews included), reproduction, the
    consistency pass and the inline form
    ([record](reviews/2026-12-20-48-neon-real-history-calibration.md)).
    So does every other Carbon verdict.
  - **Live trial.** #180's Class S code review is the first in which Neon
    High holds a required code-review seat under these pins (it held a
    required read on #57 with the owner's approval). Its review record
    gives each seat's findings and misses, as evidence for #48.
- **Repository access** (owner's decision, 2026-12-13). Gemini seats in the
  review lane read the repository like codex, GLM and DeepSeek seats. The
  controller runs the CLI from a tracked-only snapshot of the repository
  with its normal sign-in. The run uses no dedicated OS user or extra
  sandbox. The brief's scope manifest gives the expected files and any
  wider read rule for the snapshot. After the run, the controller checks
  reads against the manifest and the snapshot under the `review-lanes`
  skill's "Did it run?" rules. The controller checks the input size against
  the manifest and the turn count against the budget (§4). Each run passes
  `--settings '{"allowNonWorkspaceAccess":false}'`, run from the snapshot
  with no `--add-dir` outside it. With that setting, agy's file tools were
  observed to stay inside the working directory, and to be refused writes
  outside it. `--sandbox` covers only terminal commands. The controller
  keeps the run's tool-call transcript and checks its paths.
  The controller may instead inline the artefact with tools disabled. This decision
  replaces the plan for a dedicated operating-system account in the
  [2026-12-06 Neon record](reviews/2026-12-06-workflow-gemini-neon.md).
- **GLM: 5.3** (owner's decision, 2026-12-11). Use `glm-5.3` for GLM seats
  at the table's high and max efforts to allow more parallel lanes.
  At high, `glm-5.3` passed the IronAFS code-review suite
  ([calibration record](reviews/2026-11-21-lane-calibration.md#what-the-pass-covers)).
  Verdicts from every other `glm-5.3` seat, including max-effort seats and
  document reviews, carry "uncalibrated on IronAFS" until a calibration on
  IronAFS material covering the pin, effort and kind of seat passes. Use
  `glm-5.4` only when the owner chooses it for that seat.
- **Fix verification** runs at the pin of the seat whose finding it
  verifies, scoped to the fix's diff. A Gemini finding raised on Carbon is
  verified on Carbon; on Neon it is verified on Neon, and on Carbon only in
  case (a) or (b) above. This holds wherever this file asks for the
  finding seat's pin (the tail and split rules of §3). Under
  "The second seat", every repair to the fallback family's work or written
  by that family requires independent verification, including minor fixes.
  Use the finding seat's pin if that seat is independent. Otherwise an
  independent family verifies at its own pin.
- **Research has two steps.** Gathering (web searches, reading sources,
  collecting facts) runs on a light or standard tier and ends in a dossier
  that gives, for each claim, its source, a short excerpt, its uncertainty
  and any counter-evidence found. Forming a view on a **load-bearing**
  question (one an ADR, a class S or R design or a format freeze will rest
  on) runs on the strongest tier, reading the dossier inlined, without web
  access; any other view-forming runs on the standard tier. Refute and
  source-verification seats keep web access, since checking sources is
  their job. A seat without tools gets the primary excerpts inlined.
  Embargoed work keeps its limits on the brief, the dossier, the
  lookups and the record. The controller checks the deciding facts at their
  sources before a design relies on them.
- **Promotion.** Outside the strongest row, promotion is only for
  implementation, after two completed attempts on the same defect fail at
  the seat's pinned tier, each recorded. Codex implementation starts at
  `gpt-6.2-sol` at `xhigh` in fast mode, or at `gpt-6.3-astra` at `xhigh`
  in fast mode when the brief records that the difficulty warrants it
  (owner's decision, 2026-12-18, confirmed 2026-12-19; it replaces the Astra
  default of 2026-12-11).
- **Changing a pin** needs a recorded benchmark: known defects and clean
  cases, misses, false findings, refusals and cost, a pass threshold, and a
  comparison with the current pin. Check `agy models` and the other lanes'
  model lists before pinning; ids change. Only the owner can change a pin
  without one; that decision is dated in this section, and the pin's
  verdicts carry "uncalibrated on IronAFS" until a calibration passes (the
  Gemini pins, 2026-12-06, then the GLM pin and `gpt-6.3-astra`, 2026-12-11,
  then `claude-opus-5-6`, 2026-12-22).
- **Uncalibrated pins.** Until a pin has passed a calibration on IronAFS
  material, measured as "Changing a pin" requires, every verdict from it is
  recorded with "uncalibrated on IronAFS" beside it.
- **The standing calibration suite.** A calibration runs the controller's
  standing suite: real changes from this repository's review history whose
  confirmed blockers and majors are the expected defects, plus accepted
  changes as controls. Each run gets the repository as it stood at the
  reviewed head, with no later history, and the brief a seat of that kind
  gets. Hits match by location and mechanism. Every unmatched blocker or
  major is checked at source, and only a refuted one counts as false.
  Each kind of seat and access form whose label is to lift is scored
  separately, on the cases of that kind. For each one, the pin must find
  at least as many expected defects as the baseline, with no false blocker
  and at most one false major. The baseline is a pin already calibrated
  for that kind of seat and access form. Where no pin
  is calibrated for that kind of seat and access form, the owner names
  the baseline, as for
  the first run. Replacing a pin also needs the comparison with the
  current pin that "Changing a pin" requires. The suite stays unchanged so that results compare; every
  pin's scores go into its results ledger, and each calibration has a
  short record in `docs/reviews/`
  ([first run](reviews/2026-12-20-48-neon-real-history-calibration.md)).
- **Claude seats** run at the lane's default effort, which is recorded with
  the served model; the other lanes pass their effort as pinned.
- **Every dispatch and resume** passes the model and effort explicitly, and
  the served model and effort are read from the lane's own log. For codex
  implementation, also pass the service tier for fast mode on every dispatch
  and resume. Check the served model, effort and service tier in each run's
  rollout.

`AI.md` explains these rules for readers new to the project. This file is
authoritative.

## 3. How a change runs

1. **Class it** (§1) and name what it touches. Text is classed by what it
   governs, not by its form: a copy edit is class E, while text that sets a
   contract, a design, or what review or merge require keeps its class's
   gates. Code, wire and on-disk formats, and security keep §2's seats and
   this section's closure rules in full.
2. **Spec first** for P and above: the contract (P) or design (S, R) is
   written and reviewed by another family before code.
3. **Brief the implementer** in four parts:
   - **Outcome:** what is true when it is done.
   - **Contracts:** which ones the change touches, plus the class and the
     files.
   - **Failure cases:** at least one plausible wrong implementation the work
     must avoid.
   - **Acceptance evidence:** the commands and results that prove it.

   Settle open design questions before dispatch, not during it. Every brief
   opens with the two lines of §4, carries the reuse rule (§3a), and then
   starts with a **re-check**: the claims
   and ADR decisions the task rests on are re-read at their sources first.
   A contradiction stops the task and is raised as a design issue, which
   leads to an amendment of a working decision or a superseding ADR
   ([docs/adr/README.md](adr/README.md)); it is never worked around.

   **Issue briefs before they are filed or dispatched:** one non-author
   family reviews the brief, and a second non-author family does one
   focused pass on the same revision (the draft file, pinned by its sha256
   prefix). Each acceptance criterion names the evidence that proves it,
   its prerequisites, and the issue that supplies each prerequisite. Fix
   rounds re-check only the changed text and what depends on it. Step 7's
   closure rules apply, and editorial minors are fixed and recorded. After
   two fix rounds a brief is split, redesigned, or its blocker recorded and
   the work kept gated. Step 7's rule after two fix rounds applies to a
   brief as to a change: a further fix round needs the owner's permission
   for that brief alone. A brief's permission never
   covers the code change implemented from it, nor the reverse. The review
   record in `docs/reviews/` for the batch of briefs filed together holds
   these reviews, two counts (review runs per brief filed, and acceptance
   defects found later at pickup or in code review), and, for a brief past
   two fix rounds, its convergence notes and permissions (step 7). Such a
   brief is filed only once that record holds them.

   **Deferring a design point** is allowed only if the current work is
   correct whichever way the point is decided: its acceptance criteria,
   interfaces and safety invariants hold either way. The deferral is a
   named issue, giving the decision needed and the evidence that settles
   it, linked as a blocker on the first issue that depends on it. For
   unmeasured operating-system behaviour, the measurement is the blocker.
   A specification item (step 7) is such a deferral.
4. **Author self-check.** Every implementer follows §3a before each commit,
   fixes included. Run the `rust-review` checklist and also check every
   path in the whole change with
   `cargo xtask reuse-report --worktree <merge-base>`. The controller
   verifies the implementer's evidence against each commit.
5. **Consistency pass** (§3a) by the controller, before any review seat
   starts. The controller runs `cargo xtask reuse-report <merge-base>..<head>`
   to the pull request head. A non-author seat repeats the pass and writes
   the verdicts. A second non-author family, or one that "The second seat"
   (§2) allows, verifies them before the record
   is final. Inline the full report in both briefs.
   - For I, the writer is the first eligible family in §2's family
     order, with its authorship check and fallback.
   - For P, S and R, exclude the controller's family from both seats,
     except that a fresh Claude Code session may verify under "The second
     seat" (§2) when no other independent family can verify at its pin
     without using scarce quota.
     Apply §2's authorship exclusions and embargo rule. In every class,
     use the §2 model routing row for the consistency pass for both seats,
     including verification.
   - The controller reconciles the two inventories by path and changed-site
     identity. The pass stays open until every expected path and changed
     site is accounted for and each missing comparison has been supplied or
     shown not to apply.
   - The controller records the single verdict list and both seats'
     coverage under
     [Consistency pass](reviews/README.md#recording-the-consistency-pass).
     Apply §3a to every label and reason, including later corrections.
     CI runs `cargo xtask reuse-report --require <base_sha> <head_sha>`
     with the pull request's base and head. It checks the report against
     the diff and requires one labelled verdict per added or changed
     definition at the reviewed commit. It refuses `[new]` at a top score
     of 100 or more. Both seats judge the reasoning.
6. **Review seats** for the class (§1, §2), each with a bounded brief: the
   commit range pinned by sha (from the merge base for a first review; the
   fix's own commits for a fix verification), the question, what is
   already known. Neither the reviewed files nor the lane tooling change
   while a round runs. For the whole-change read of step 8, the brief pins
   the target base, the pull request head and the candidate squash tree,
   and asks for the entire substantive diff from that base to that tree, in
   a fresh session. For a step 7 fix verification, it pins the fix's own
   commits and includes each fix's acceptance evidence.
7. **Fix rounds**: fix confirmed correctness and contract findings; review
   only the fix's changes (step 8 names when a whole-change read is also
   required; it never replaces a fix round's scoped verification, which
   keeps its acceptance evidence). Round 1 is the first review. One set of fixes
   submitted together is one fix round, even when several seats verify it;
   it counts once all its required verifications are conclusive and hold
   the acceptance evidence below. In the ordinary sequence, review round 3
   completes the second fix round. A verification counts even if it covers
   only minor fixes. A fix handled only by recording the disposition of the
   seat's own minor finding (ADR 0002) has no verification round to count; this
   route is available only where §2 does not require independent
   verification of the fix.
   The split and redesign rules below govern inherited counts. Step 8's
   whole-change read is not itself a fix round.

   Before a fix round concludes, its verifying seats are given the
   acceptance evidence for each fix. Include step 4's report and caller
   checks for each fix commit. Refresh step 5 for scoped changes and have
   the second family check the final list, including revised reasons.
   Where coding standards rule 15 requires
   a red and green run, that is the output of the named test failing on the
   intended assertion against the baseline rule 15 names (the code without
   the fix; for a new API with no earlier version, a compiling stub or a
   deliberately wrong implementation) and passing with the fix; a build,
   setup or selection failure does not supply it. For a compiler-enforced
   contract, a coverage-only change or a behaviour-preserving refactor, it
   is the evidence rule 15 names for that case. For a wording or
   review-record fix with no runtime change, it is the corrected text and
   the source or disposition that establishes it. The evidence is recorded
   with the round. The verification finishes before another fix round
   starts or the change merges.
   - **Fix rounds add no mechanism.** A fix does only what its finding
     names. A mechanism the finding shows is needed becomes a specification
     item (an open item named in the change and tracked in an issue,
     reviewed when its specification is written) or a change of its own.
     A fix-round brief says so.
   - **A specification item never takes a defect in what the change does
     decide.** Moving a confirmed finding into one is a deferral: it closes
     the finding only after the refutation seat (§2) agrees that the
     finding asks for mechanism the change need not decide.
   - **Every finding is tagged** in the review record by origin
     (pre-existing, or introduced by fix round N) and by kind
     (correctness, contract, consistency between parts, missing
     mechanism, or other).
   - **A convergence note is written when round 3 concludes**, and
     brought up to date after each later verification round; the
     controller checks it before the next fix round is written. It gives
     each seat's trend of blocker and major counts and of open confirmed
     correctness or contract findings of any severity, how many of the
     last round's findings the last fix introduced, and whether the kind
     of defect found has drifted. It goes in the review record.
   - **After two fix rounds, stop patching**: split the change, move the
     mechanism into specification items, redesign it, or record the
     blocker. A further fix round needs the owner's permission for that
     change alone. The controller asks for it with the latest note and a
     recommendation, and recommends another round only when the note shows
     the counts falling, few findings introduced by the fixes, and the
     kinds narrowing. A permission covers the fix rounds the owner names
     (one, unless they say more) for that change, and never carries to
     another; before each of them the controller checks the updated note,
     and asks again if it no longer shows convergence. The
     request, the recommendation, the owner's answer and its date go in the
     review record. A convergence note alone never extends the limit.
   - **What counts.** A scoped fix of an upheld tail, or of a finding still
     disputed after the fix rounds, counts as a fix round. A part split off
     unconverged keeps the parent's fix-round count; a redesign starts a
     new count. Any part split off, converged or not, is a change of its
     own: the parent's permission does not carry to it.
   - **A single seat's tail**, one or two majors and no blocker from one
     seat alone, goes to the judgement seat (§2) or, through the
     refutation seat (the specification-item rule above), into
     specification items; never into another full round. The
     judgement seat rules whether each major holds as a correctness or contract defect in
     what the change decides. One that holds is fixed by a fix scoped to
     it and verified at its seat's pin (a fix round, under the stop rule
     above), or the change is split, redesigned or its blocker recorded.
     One that does not hold is closed as ruled, like a refuted finding,
     and recorded with the ruling; any mechanism it asks for becomes a
     specification item. Once the tail is closed, complete any
     whole-change read step 8 still requires; that read is not another
     full round.
   - **Converged parts are split off.** A part is converged when each
     required seat's last conclusive verdict covered the part's files at a
     pinned sha and no finding in them is open. It is split off from the
     latest sha that every required seat's verdict covers for those files
     (a verdict covers a later sha only if every change to the files since
     was a fix verified at its finding seat's pin), as a change of its own,
     with its own class, merge (step 8) and review record, which carries
     the part's findings and their dispositions; the rest continues with
     the change's fix-round count.
8. **Merge** when the class's checks are met, no confirmed correctness or
   contract finding is open (one closed by the refutation seat as a
   specification item, or by a ruling that it does not hold, is closed; a
   specification item stays open in its issue), no judgement is pending or
   inconclusive (one recorded as moot is closed), every fix round past the
   second has the owner's permission in the review record, and, for class
   I and above, at least one independent required seat's final verdict covers the
   landed tree under ADR 0002's `AI-Reviewed-by:` rule (if none does, a
   verification round on the final diff comes first).

   **The whole-change read.** For class I and above, an independent
   required seat reads
   the whole change in a fresh session if the branch merged `main` after
   substantive review began, or if the change has completed two fix rounds
   under step 7. This is a merge gate even when a seat already qualifies for
   `AI-Reviewed-by:`. It pins the target base, the pull request head and the
   candidate squash tree, and reads the full substantive diff from that base
   to that tree. The record gives the pins, the files read and the verdict.
   If the PR head or target base moves,
   refresh the squash candidate and record its new pins. Repeat step 3's
   contract re-check when the target base moves. Repeat the whole-change
   read in a fresh session if the substantive diff or a contract it relies
   on changed. Otherwise, record why the prior read still covers the
   candidate, including any review-only bookkeeping allowed by ADR 0002.
   Splitting off a converged part does not clear a read already required
   for that part. Its findings follow step 7, including its closure and
   owner-permission rules. Trailer credit stays governed by ADR 0002
   and ADR 0003, point 7.

   After any merge of `main` into the branch, step 3's re-check is repeated
   on the merged tree before the next substantive review or before landing,
   whichever comes first. Any changed contract the change relies on is
   recorded and the candidate checked against it. A contradiction stops the
   change and is resolved under step 3 first; an amendment gets its class's
   contract or design review.

   The change lands as a pull request, squash-merged after the owner's
   approval, with the trailer block and sign-off of ADR 0002 (the root
   commit of the public history is the one exception; ADR 0002 gives its
   checklist). R also needs the owner's decision.

## 3a. Reuse and consistency

New code reuses what exists and reads like its neighbours.

- **Before each commit**, every implementer, human or model, isolates the
  intended contents and runs `cargo xtask reuse-report --worktree HEAD`,
  including on fix rounds. This includes non-ignored untracked files.
  Rerun after edits and retain step 4's whole-change check. Inspect
  matches and neighbours. The advisory `# strong` lines show displayed
  matches scoring at least 100. The uncapped `# caller` lines flag possible
  references to edited functions, methods and named closures even in
  unchanged or inactive code. Check behaviour at every caller. Trace
  ambiguous bindings, indirection, renames and generated calls by hand.
  Report the command, base, comparisons and expected versus observed
  behaviour at each caller. The controller verifies this against the commit.
- **Reuse.** Before writing a helper, find the item that already does the job
  and call it. A second copy of a step drifts from the first, and the copy is
  where a later fix gets missed. If the existing item is private, widen it
  only as far as the new caller needs.
- **Match the neighbours.** New code follows the module around it: naming,
  error and refusal style, lock and check order, doc comments and test
  layout.
- **Name departures.** A deliberate departure is named, with its reason, in
  the change's description. The implementer names it in its report, and the
  controller carries it into the description.
- **Someone else checks.** An author's own check misses this, so an
  independent family writes the consistency verdicts and a second family
  verifies them under §3, step 5: the consistency pass in the
  `rust-review` skill. The pass covers changed source, tests, test doubles,
  simulators, workflows and operational configuration wherever they live,
  `.claude/settings.json`, `fuzz/fuzz_targets/` and tooling configuration
  included. Prose, `LICENSE`, `LICENSES/`, generated lockfiles,
  `fuzz/seeds/` and `fuzz/corpus/` are outside its inventory; when prose
  changes a contract, design or review rule, the class's review checks it
  against the decisions, specs, skills, code and tests it governs. The pass
  includes:
  - tests;
  - test doubles and simulators, since a fake that copies a production
    sequence drifts the same way;
  - entry points implementing the same input contract. They share a reader.
    If they stay separate, the departure is named with its reason, and a
    test CI runs feeds each reader the same accepted, refused and
    missing-input cases the contract requires and asserts the expected
    outcome for each; the record names that test and shows it ran;
  - workflow steps doing the same job: they reuse shared logic where it
    exists. Each affected step is checked against its expected inputs,
    outputs, and success and failure behaviour, then compared with its
    siblings; a test-and-log step fails when its command fails and prints
    its log before exiting. A deliberate difference is named with its
    reason.
- **Verify the verdicts.** Before finalising, the controller gives a
  verifier selected under §3, step 5, distinct from the verdict writer, the pinned
  diff, code, full `cargo xtask reuse-report <merge-base>..<head>` output
  and the verdict list. Apply §2 and step 5's exclusions and consistency
  pass pins to both seats. Under embargo only Anthropic and OpenAI see
  the work. Obtain the extra check after disclosure before finalisation.
  The verifier checks every label and reason against the code and
  candidates, even when there are no hits. Check actual use for
  `[reuses]`, the item extended for `[extends]`, the sites compared for
  `[new]`, the difference and necessity for `[departure]`, and the reuse
  target and disposition for `[finding]`. A copy labelled `[reuses]`
  fails review even if CI accepts the label.
- **Record coverage.** Record both seats and their pins, the identities
  each covered by reference to one verdict list, candidates inspected,
  floor, cap, cuts, manual comparisons and results, findings and
  corrections. Regenerate after scoped changes. Verify the final set,
  including revised reasons. Missing coverage, an unavailable seat or
  an open finding blocks finalisation.
- **No tool replaces the pass.** CI refuses `[new]` for every added or
  changed definition whose highest score is at least 100, including tests
  and sibling trait methods. Reuse equivalents or explain necessary
  departures in the handoff and PR. Low scores and absent matches cannot
  clear a partial copy that drops a step of its original.

## 3b. Checks that earn trust

- **Clippy for every target.** A change that touches code behind an OS
  `cfg` runs `cargo clippy --all-targets --target <triple>` for Linux, macOS
  and Windows before review seats start. Clippy on the development machine
  (macOS) does not see Linux- or Windows-only code.
- **A check passes only on proof of success.** A script that cannot run, or
  cannot parse a result, reports failure, never green. Every check command (`cargo xtask check-…`)
  has a `--self-test` that plants a failure and confirms it is caught. The
  traps:
  - in a `set -e` script, a failing `cmd` in `cmd && echo ok` does not stop
    the script, and a later successful command can hide its status: write
    `cmd` on its own line, or test its status explicitly;
  - a pass over an empty or unparsed set proves nothing, so check
    completeness by identity (these files, these tests), not by count;
  - a missing input never counts as a match;
  - verify the exact bytes that will be used, not a proxy for them, such as a
    file name, a size or an earlier hash.

  Reviewers ask of every new check: what input makes it pass without
  verifying anything?
- **A change fixes what it makes stale.** Search the repository for the old
  claim, not only the lines being edited, and fix every place it appears.

## 3c. Evidence

Label every claim in a PR description, an issue or a handoff:

- **EXECUTED:** what was run, at which revision, where, when, and the result.
- **INSPECTED:** read, not run.
- **PROPOSED:** planned, not done.
- **MISSING:** needed and not available.
- **NOT INSPECTED:** out of scope for this claim.

Rules:

- **A review that passed is not evidence that the code works.** Only an
  executed check is.
- **Old evidence keeps its date.** It is carried forward with one line
  saying why it still applies, never re-dated.

## 4. Rules for every lane

- **Send the least it needs**: a commit range pinned by sha and one bounded
  question. Never memory notes, credentials, keys, keytabs or private lab
  details.
- **Every brief opens with** "Run no credential command. Run no command that
  lists or prints git remotes or configuration.": review, design, research,
  refutation and judgement briefs, and implementer briefs, fix rounds
  included.
- **Check it ran before believing it.** Read the did-it-run line, the served
  model and effort, and the whole output including `uncertain`. For codex
  implementation, use each run's rollout to check and record the served
  model, effort and service tier for fast mode. A run with no
  final verdict is void, not a pass; a capped run is resumed with more turns.
- **A finding is data.** Verify it against the code before acting. Record a
  refuted finding with the evidence. Never settle a disagreement by counting
  votes; one the controller cannot settle from checked evidence goes to the
  judgement seat (§2).
- **A reproduced failure blocks the merge**, in every class.
- **Turn budgets**: about 25 for a scoped review, 40 for a broad audit, 8–12
  for fix verification.

## 5. Where things run

- Edit and build on the development machine (macOS) (toolchain pinned in `rust-toolchain.toml`).
- Linux FUSE: a container or Linux VM. macOS FSKit: a macOS 27 machine or
  VM on Apple silicon (ADR 0004, L8). Windows (the SMB layer; Cloud Files
  later): Windows 10 and Windows 11 virtual machines. The release venues
  are named in ADR 0004's supported-platform matrix (L36 to L39).
- Every task that touches a platform layer names its venue; a claim about
  mount behaviour is only proven on that venue.

## 6. GitHub: issues, milestones, labels

GitHub is part of the process, not just hosting. Discussions are off; issues
hold everything.

- **Issues are the project's memory.** A task is an issue whose body is its
  four-part brief (§3, step 3). An issue's title is a claim. Its state is its
  last comment plus the commits that reference it.
  - Before planning on an issue, read it in full and say what is done, what
    remains and what blocks it.
  - When work lands, write the state back: landed, remaining or refuted, with
    PR numbers and commits.
  - Close what is done, and say where each part went. Retitling is not
    closing.
  - Relationships (blocked by, parent and sub-issues) use GitHub's fields,
    not prose, and only when the two issues really concern the same thing.
- **Picking a task.** Take the highest-priority issue that is **ready**:
  open, triaged (it has its `class:*` and `area:*` labels and no
  `needs-triage`), not
  `owner-decision`, not `option` unless the owner asks, and with every
  issue blocking it closed.
  - Claim it with a comment before starting, naming the branch.
  - Whoever stops before finishing says so in a comment: the branch, the last
    pushed commit and what remains. The task is then free to pick up.
- **At most two active pull requests per author** at a time. The
  maintainer's own pull requests never use up a contributor's.
  - Dependabot's pull requests and parked ones do not count.
  - The limit stops new claims only. Finishing, repairing or landing a pull
    request within the limit is never blocked by it.
  - A pull request opened over the limit stays a draft until one of its
    author's other pull requests is merged, parked or closed. Its author can
    always close one of their own to free a slot.
- **Parking** is for a blocker outside the author's reach, such as an owner
  decision or another pull request, or for an author who has not answered
  (below). The pull request gets the `parked`
  label and a comment with two lines:
  - `Blocker:` what blocks it, and who acts;
  - `Recheck:` when it is looked at again.

  A `parked` label without that comment still counts towards the limit. A
  failing check the author can fix is not a blocker.
- **No silent abandonment.** When a pull request has had no push or comment
  by its author for 14 days, the author is asked in a comment and has seven
  days to answer. Without an answer, it is parked as above, or closed with a
  comment that says what happens to its task.
- **Settling an issue.** A task is done when its change is on `main` and its
  acceptance evidence holds there.
  - A pull request that completes an issue says `Closes #N`; one that does
    only part of it says `Part of #N`.
  - Before a merge, the pull request's title, description and commit messages
    are searched for closing keywords. GitHub ignores negation: "does not
    close #N" closes #N.
  - After a merge, every issue the pull request mentions is checked. One left
    open in error is closed by hand, naming the merge commit; one closed
    early is reopened with a comment.
  - Closing a pull request unmerged never closes its task: its comment says
    what happens to the task instead.
  - An issue settled without a change to the repository (a question
    answered, a refuted report, a decision recorded in the issue) is closed
    by hand, with the record and why. Changes to the repository always land
    by pull request.
- **After a merge, clean up.** GitHub deletes the merged branch (a
  repository setting). Local branches and worktrees are removed once
  `git fetch` shows the work is on `main`; nothing holding work that is not
  on `main` is deleted blind.
- **The queue is reviewed at least every 30 days.** Each `option` and `p3`
  issue is scheduled, closed with a reason, or kept with its trigger (the
  event or date that would make it worth doing) still valid.
- **Milestones are phases.** A phase's plan is the issues in its milestone
  (the `phase-lifecycle` skill). The phases follow ADR 0004, part 3, O50,
  which gives their order and reasons, and promises no dates:
  - M0, public foundation;
  - M1, architecture;
  - M2a, the core and Linux, read-only and unauthenticated. The small
    Windows SMB identity spike (O50, point 2) runs beside it, and its
    issues sit in this milestone;
  - M2b, rxkad, gated on a specification route under ADR 0001;
  - M3, Linux writes and locks;
  - M4, macOS, starting with the macOS gate (L13);
  - M5, Windows, starting with the rest of the Windows gate (L22, L41);
  - M6, rxgk and other security work;
  - M7, proposed later work (O51). Each item is scheduled only once its
    issue is approved.

  Where ADR 0004 says "M2", it means M2a and M2b together; each test is
  placed in one of them by its issue.
- **Labels.** Every issue has exactly one `type:*` label and, once
  triaged, at least one `area:*` label, normally one. Every PR and every
  triaged task issue has exactly one `class:*` label, from triage on. An
  issue has at most one priority label.
  `needs-triage` and a `class:*` label are never on the same issue.
  - **Class:** `class:E`, `class:I`, `class:P`, `class:S`, `class:R` (§1).
  - **Type:**
    - `type:bug`: something does not work as specified;
    - `type:design`: a design question, ADR or specification;
    - `type:task`: a unit of work, written as a brief;
    - `type:research`: research to answer a question.
  - **Area:**
    - `area:rx`: the Rx transport and its security classes;
    - `area:xdr`: XDR encoding and the interface definitions;
    - `area:cache`: the client core: the cache manager and its state;
    - `area:auth`: tokens, credentials and authentication;
    - `area:cli`: the `afs` commands and their output;
    - `area:fuse`: the Linux FUSE layer;
    - `area:fskit`: the macOS FSKit layer;
    - `area:smb`: the Windows SMB layer;
    - `area:cloudfiles`: the Windows Cloud Files layer;
    - `area:os`: the shared operating-system bindings; each front end keeps
      its own platform label;
    - `area:ops`: events, the shared control IPC and configuration;
    - `area:test`: the simulator, test support, fuzzing, the test cell and
      the harnesses;
    - `area:docs`: documentation;
    - `area:process`: how the project works: workflow, automation, CI and
      repository settings.
  - **Status:**
    - `needs-triage`: new, its class not yet confirmed. The issue forms set
      it; the maintainer removes it when applying the `class:*` label.
    - `owner-decision`: waits on the owner;
    - `option`: an idea not yet decided. Its body names its trigger: the
      event or date that makes it worth deciding;
    - `debt`: known shortcuts to repay;
    - `parked`: paused, with a two-line comment saying why and what unblocks
      it.
  - **Priority:** `p1`, take next; `p2`, soon; `p3`, when convenient.
  - **Dependencies:** `dependencies`, set on Dependabot's pull requests by
    `.github/dependabot.yml`. They still get a `class:*` label at triage.
  - **For contributors:** `good first issue`, `help wanted`.
- **Embargoed security work is the one exception** to "issues hold
  everything". It stays in the private advisory or an unpushed branch (§2,
  "Embargoed security fixes"), and gets its public issue and its review
  record at disclosure.
- **Templates:** bug report, design question and task
  (`.github/ISSUE_TEMPLATE/`). The chooser hides blank issues from public
  contributors; maintainers can still open one, and a task still follows the
  four-part brief. Security reports go to `SECURITY.md`, never to an issue.
- **Triage:** the maintainer confirms each new issue's or PR's class,
  applies exactly one `class:*` label and at least one `area:*` label, and
  removes `needs-triage`, before anyone plans from it.
- **Dependabot** opens update PRs weekly for Cargo and GitHub Actions. They
  are proposals: the maintainer classifies each one, checks it against the
  `add-dependency` checklist, and sponsors it with their sign-off and
  approval. If its class needs a review before code, the update is redone
  from that reviewed contract in a new PR.
- **`CODEOWNERS`** requests the maintainer's review when a pull request is
  ready for review (GitHub waits while a PR is a draft). A spec-only draft
  that wants early review mentions the maintainer.
