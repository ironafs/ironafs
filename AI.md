<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# How IronAFS uses AI

IronAFS is written by one person working with AI models from five families:
Anthropic (Claude), OpenAI (GPT), Google (Gemini), Zhipu (GLM) and DeepSeek.
Nothing about that is hidden. This file, the
[workflow](docs/workflow.md), the [decisions](docs/adr/README.md) with their
review records, and the instructions the agents follow are all in this
repository. The rules here come from
[ADR 0002](docs/adr/0002-ai-use-and-attribution.md).

**Why five families.** Models from different families miss different
things. So no *required* review is done by the family that wrote the change,
and important changes are reviewed by two families. The first never wrote
any of the change. Nor did the second, except as `docs/workflow.md` §2,
"The second seat", allows and the review record then says.
Outside that exception, a same-family check may run as an extra; it never
counts as a required review. The review records show the effect: in the reviews of this
repository's first commit, the GPT, GLM, Gemini and Claude (Mythos) seats
each caught defects the others had missed.

The instructions the agents follow:

- `AGENTS.md`, the rules for every agent;
- `CLAUDE.md` and `.claude/`, for Claude Code.

The maintainer's own controller session also follows private instructions:
how they personally run the lanes and land changes. The rules those
instructions carry out are all public, in ADR 0002, `docs/workflow.md` and
this file.

The review lanes run through the maintainer's local tooling, described in
`docs/workflow.md` and the `review-lanes` skill. That tooling is not published,
because it is the maintainer's personal setup.

## Who does what

One human owns the project and approves every commit that lands on `main`. The
models come from five families and have fixed roles. No family does a
required review of its own family's work.

### The families and models

| Family | Models used here (id as recorded in trailers) | Reached through | Agent ids |
|---|---|---|---|
| Anthropic (Claude) | Claude Opus 5.6 (`claude-opus-5-6`), default; Claude Mythos 5.2 (`claude-mythos-5-2`, what Claude Code's `fable` alias serves) for the strongest seats; Claude Haiku 5.5 (`claude-haiku-5-5`) and Sonnet for light work, including Claude Code's own background steps | Claude Code CLI, Claude subscription | `claude-code` |
| OpenAI (GPT) | GPT-6.2 Sol (`gpt-6.2-sol`) for implementation by default and for other read-only seats, GPT-6.3 Astra (`gpt-6.3-astra`) for implementation when the difficulty warrants it and for the strongest seats | codex CLI on the ChatGPT subscription. Sol read-only seats may also use the Responses API on the owner's OpenAI API credit. Astra read-only seats use the codex CLI only until a route check verifies that pin on the API ([docs/workflow.md](docs/workflow.md) §2). | `codex` |
| Google (Gemini) | Gemini 4 Neon (`gemini-4-neon-medium` for class I and P seats; `gemini-4-neon-high` for class S and R, strongest and security seats), Gemini 4 Carbon at the same effort when a Neon run is void or inconclusive, or the controller records beforehand why a seat needs it; Neon High and Neon Medium are calibrated on IronAFS for code and design reviews at their ordinary review pins, with repository access, and Carbon Medium for code reviews and security reviews, inlined with tools disabled ([docs/workflow.md](docs/workflow.md) §2); Gemini Flash and Argon for light work only | Antigravity CLI (`agy`) | `gemini`, `agy` |
| Zhipu / Z.ai (GLM) | GLM 5.3 (`glm-5.3`) for high- and max-effort seats; GLM 5.3 Flash (`glm-5.3-flash`) for small helper steps | Claude Code CLI on Z.ai's endpoint, GLM Coding Plan | `glm` |
| DeepSeek | DeepSeek V4.1 Flash (`deepseek-flash`) | Claude Code CLI on DeepSeek's endpoint, DeepSeek API | `deepseek` |

Which model and effort each seat uses is set by the routing table in
[docs/workflow.md](docs/workflow.md) §2, "Model routing": light models only
for helpers and research gathering, standard tiers for required reviews,
the strongest tiers for the named seats, except where that section's
"Precedence" rule says otherwise.

Model versions change. A trailer always records the model that actually
served the request, read from the lane's own log, not the one asked for. When
the defaults above change, this table changes in the same commit.

### The roles

| Role | Family | Agent id |
|---|---|---|
| Controller: plans, briefs, routes, verifies findings, drafts commits | Anthropic | `claude-code` |
| Default implementer | OpenAI | `codex` |
| Implementer when needed | Anthropic | `claude-code` (subagents the controller dispatches) |
| Implementer when codex is out of quota | Google | `agy` |
| Implementer, not yet in use (the patch protocol issue, #282, comes first) | Zhipu | `glm` |
| Design, research, rulings (read-only) | OpenAI | `codex` |
| First reviewer of implemented code it did not write | the first eligible family in the order of `docs/workflow.md` §2: OpenAI, Google, Anthropic, Zhipu, DeepSeek | `codex` (read-only), `gemini`, `claude-code`, `glm`, `deepseek` |
| Second review family where the class needs two | the first eligible family in the same order, other than the first reviewer's | `codex` (read-only), `gemini`, `claude-code`, `glm`, `deepseek` |
| Claude review seats (never the only reviewer of Claude's work) | Anthropic | `claude-code` |

The accounts are flat-rate subscriptions or usage-billed, and not all of them
report cost per run, so no cost is published per change.

## Change classes: how careful each change must be

Every change gets a class, chosen by asking "if this change has a plausible
mistake, what goes wrong?". The higher the class, the more checks and the
more independent reviewers it needs. When in doubt, the higher class wins.

| Class | Name | A plausible mistake… | AFS examples |
|---|---|---|---|
| **E** | Editorial | changes nothing the project claims or does | a typo, a broken link |
| **I** | Internal | changes internals only; no input, output or stored byte differs | a refactor, new tests, a test harness |
| **P** | Public | changes what a user, an admin or a server sees | a new `afs` subcommand, a config key, an error message, `fs` output that scripts parse |
| **S** | Safety | breaks security, data, consistency or concurrency | parsing fileserver replies, callbacks and cache invalidation, token storage, locking |
| **R** | Irreversible | cannot be taken back | an on-disk format we promise to read forever, a release, going public, a licence change |

### Who writes and who must review

No model family reviews its own family's work, with one exception for a
second reviewer (`docs/workflow.md` §2, "The second seat"). Every other
required review comes from a family that did not write the change: any of its retained text
or code, or a contract or design it implements. Having reviewed an earlier draft, or
gathered research it draws on without its text entering the change, does
not make a family an author (`docs/workflow.md` §2).

| Class | Usually written by | Required reviews before merge | Other checks |
|---|---|---|---|
| **E** | Claude or the owner | none; the owner re-reads it | links resolve |
| **I** | codex | one other family: the first eligible reviewer under `docs/workflow.md` §2, including its fallback order | tests and lints pass |
| **P** | codex | as I, and the written contract (what users will see) is reviewed before any code | contract first |
| **S** | codex, from a design | the design is reviewed before code; the code by the first eligible family in the order of `docs/workflow.md` §2, plus a second family when tokens, the wire or cache coherency are involved; a security review by GPT, Claude, GLM or Gemini, whichever family wrote none of the change. See the [Mythos preference in §2, "Security review"](docs/workflow.md#seats-by-class). | a test that reproduces the failure |
| **R** | as S | as S | the owner's decision |

If too few eligible families are available, a change waits; the bar is
never lowered. Every class ends the same way: the owner sees the change and
its exact commit message, and nothing lands without their approval.

### What each model can do here

| Model (family) | Controller | Writes code | Design and research | Reviews others' code | Security review |
|---|---|---|---|---|---|
| Claude Opus 5.6 (Anthropic) | yes | when needed, as subagents | yes | yes (default Claude seat) | no: Mythos takes Claude's security seats |
| Claude Mythos 5.2 (Anthropic) | | promoted implementation only | the strongest seats: judgements, class R designs, architecture ADRs, load-bearing research synthesis | judgements | yes, every Claude security review. See the [Mythos preference in §2, "Security review"](docs/workflow.md#seats-by-class). |
| GPT-6.2 Sol (OpenAI, via codex; read-only seats also via the API) | | default implementer (codex CLI only, `xhigh` in fast mode) | yes, read-only | yes, read-only, never codex's own work | no: Astra takes GPT's security seats |
| GPT-6.3 Astra (OpenAI, codex CLI only pending the API route check) | | when the difficulty warrants it, and promoted implementation (codex CLI only, `xhigh` in fast mode) | the strongest seats: judgements, class R designs, architecture ADRs, load-bearing research synthesis | judgements | yes, the default GPT security seat |
| Gemini 4 Neon (Google, via agy; Carbon at the same effort under the fallback in `docs/workflow.md` §2) | | when codex is out of quota | second view | yes | yes, at `gemini-4-neon-high`, when its family wrote none of the change under `docs/workflow.md` §2 (Neon High is not yet calibrated for it; Carbon Medium's [security calibration](docs/reviews/2026-11-22-gemini-security-seat.md) does not cover Neon) |
| GLM (Zhipu) | | not yet: only after the patch protocol issue (#282) lands its change | | yes, as an optional extra, or when no family ahead of it can take the seat | yes, when its family wrote none of the change under `docs/workflow.md` §2 |
| DeepSeek V4.1 Flash (DeepSeek) | | | research | yes, when no family ahead of it can take the seat, off-peak (paid) | |

When two seats disagree and the evidence does not settle it, a third
family rules on the evidence, using the model that §2's "Model routing"
assigns to the seat, its strongest except where that section's
"Precedence" rule says otherwise (the judgement seat,
[docs/workflow.md](docs/workflow.md) §2).

The authoritative rules are in [docs/workflow.md](docs/workflow.md) §1 and
§2.

## Reading a commit on `main`

Each commit on `main` is one validated change, squash-merged from a pull
request after the owner's approval. The one exception is the first commit of
the public history, which had no `main` to merge into (ADR 0002 gives its
checklist). Every commit on `main` ends with a trailer block:

```
Class: S
Assisted-by: claude-code:claude-opus-5-5
Assisted-by: codex:gpt-6.2-sol
AI-Reviewed-by: glm:glm-5.3
AI-Reviewed-by: gemini:<served model id>
Signed-off-by: Adrian Ana <adrian@adrianana.com>
```

- `Class:` is the change's class.
- `Assisted-by:` names a model whose writing remains in the change: code,
  tests, docs or the message. The id is the model that actually served the
  request. `Assisted-by: none` means no model wrote any of it.
- `AI-Reviewed-by:` names a review whose final verdict covers the change as
  it landed: what it reviewed, plus verified fixes or recorded fixes of its
  own minor findings. Earlier rounds are in the review record.
- `Signed-off-by:` is the human's [Developer Certificate of
  Origin](https://developercertificate.org/) sign-off. The owner sees every
  merge's diff and exact message before it lands. Only after approving it
  is their sign-off added, so the certification is always the human's.
  Outside contributors write their own.
- Models never get `Co-authored-by:`. That trailer is for people.

To list the models behind each commit:

```sh
git log --format='%h %s%n  %(trailers:key=Assisted-by,valueonly,separator=%x2C )'
```

Working commits on a branch carry `Assisted-by:` too. Issues, pull request
descriptions, comments and reviews written by a model end with a line naming
it, such as `Written by codex:gpt-6.2-sol.`, adding for whom when it is
written for someone else's account
(`Written by claude-code:claude-opus-5-5 for the maintainer.`)
([ADR 0003](docs/adr/0003-branch-work-and-ai-disclosure.md)).

The pull request behind each commit keeps the full story: the working commits,
each review verdict and the fix rounds. Review records are also kept in
[docs/reviews/](docs/reviews/). Raw agent transcripts are not published,
because they can contain secrets and personal data.

## What the owner checks before approving a commit

- The change does what its description says, and its class is right.
- The class's checks passed, and every confirmed finding is fixed, refuted
  with evidence, or closed as [docs/workflow.md](docs/workflow.md) §3, step
  7 allows (a deferral to a specification item agreed by a refutation seat,
  or a judgement that it does not hold).
- The trailers are true: the right models, served ids, no stale reviews.
- Provenance: nothing from OpenAFS, AuriStor or the kernel's AFS/Rx code
  goes in (the don't-copy rule in [ADR 0001](docs/adr/0001-licence-and-dont-copy.md)),
  nothing from the kernel's FUSE implementation or libfuse's
  implementation files goes in, and they were not read for it
  ([ADR 0007](docs/adr/0007-fuse-sources-not-read.md)),
  and permissive third-party material keeps its notices and is listed in
  [docs/provenance.md](docs/provenance.md), whoever or whatever copied it.

## Copyright

The project's licences cover what is copyrightable in it. The US Copyright
Office's position is that purely AI-generated material is not protected, while
a human's creative selection, arrangement and modification can be. Using AI
does not change who is responsible for the code: the human who signs off is.

## Contributing with AI

Welcome, under the same rules: see [CONTRIBUTING.md](CONTRIBUTING.md).
