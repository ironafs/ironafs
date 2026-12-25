<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0012: Credit bot proposals in the commit body, not in `Assisted-by:`

Status: proposed (2026-12-25). Class P; awaiting owner decision. Partly
supersedes [ADR 0002](0002-ai-use-and-attribution.md) (bot credit in
"Agent ids" and "Other cases: Bot PRs") and completes
[ADR 0003](0003-branch-work-and-ai-disclosure.md)'s "What it supersedes"
list for point 8.

## Context

- **INSPECTED.** [ADR 0002](0002-ai-use-and-attribution.md) requires bot
  credit in `Assisted-by:` in two places:
  - under **"The commit message"**, **"Agent ids"**: "Outside contributors
    and bots name their own tool, as `<tool>:<model or version>`; CI
    checks only the format."
  - under **"Other cases"**, **"Bot PRs"**: "**Bot PRs** (dependency
    updates) carry `Assisted-by: <bot>:<version>` and the owner's
    sign-off, which certifies the change under DCO clause (b) or (c).
    Git may name the bot as author; the owner's sign-off is the statement
    that counts."

  Under [docs/adr/README.md](README.md) ("Firm and working decisions"),
  ADRs 0001 to 0003 carry no mark and count as firm, so their rules change
  only by a superseding ADR.
- **INSPECTED.** [ADR 0003](0003-branch-work-and-ai-disclosure.md),
  point 8 ("Bot pull requests are proposals"), states: "Dependabot creates
  and rebases its own branches, so points 3 and 4 cannot apply to them.
  Before the maintainer sponsors one, its candidate head is pinned and
  scanned, and any review or approval lapses if the head moves. The squash
  credits the bot in its body (\"Proposed by dependabot[bot]\").
  `Assisted-by:` stays for model writing." However, ADR 0003's **"What it
  supersedes"** section omits both ADR 0002 bot-credit passages and states
  that "Everything else in ADR 0002 stands", and ADR 0002 carries no
  supersession annotation on either passage.
- **INSPECTED.** `crates/xtask/src/trailers.rs` enforces the trailer
  format in CI (`.github/workflows/ci.yml` runs `cargo --locked xtask
  trailers pr`; `.github/workflows/ci-main.yml` runs `cargo --locked xtask
  trailers main`):
  - `run_pr` passes pull requests authored by `dependabot[bot]` with a
    notice that the maintainer's squash message is checked on `main`
    (matching ADR 0002, "Enforcement").
  - `valid_model_id` requires `<agent>:<model>` where each side is
    non-empty and uses only ASCII letters, digits, dots, underscores or
    hyphens. An id containing square brackets, such as
    `dependabot[bot]:1.0`, fails the syntax check.
  - `Trailers::add` requires `Assisted-by: none` to be the only
    `Assisted-by:` trailer, so a maintainer sponsoring a bot proposal with
    no retained model writing cannot declare both `Assisted-by: none` and
    a bot `Assisted-by:` trailer.
  - `valid_model_id` checks syntax only so outside contributors can name
    their own AI tools; a syntactically valid trailer such as
    `Assisted-by: dependabot:1.0` therefore passes the syntax check
    without resolving the policy conflict.
- **INSPECTED.** `docs/workflow.md` §6 ("Dependabot") describes Dependabot
  pull requests as proposals that the maintainer classifies, checks
  against the `add-dependency` checklist and sponsors with their sign-off
  and approval, without yet recording ADR 0003 point 8's head pinning,
  body credit and `Assisted-by:` boundary.

**What forces a decision now.** Two accepted firm ADRs state incompatible
rules for crediting a bot proposal on `main`, so a maintainer cannot
describe a dependency-update squash commit consistently.

## Decision

All decisions below are **proposed** for the owner.

1. **Firm. Bot proposals are credited in the commit body, not in
   `Assisted-by:`.** A bot pull request (such as a Dependabot dependency
   or GitHub Actions update) is a proposal, not retained AI model writing.
   The squash commit on `main` credits the proposal in its body (for
   example, `Proposed by dependabot[bot].`).
2. **Firm. `Assisted-by:` is reserved for retained AI model writing.**
   On a bot-proposed change, `Assisted-by:` follows the same rule as on
   every other commit on `main`:
   - if one or more AI models wrote code, tests, documentation or the
     commit message that remains in the landed change, carry one
     `Assisted-by: <agent>:<model-id>` trailer per model (and the visible
     disclosure line of ADR 0003, point 6, when a model wrote the
     message);
   - if no AI model wrote any retained part of the change, carry
     `Assisted-by: none`.

   No bot id or bot version is placed in `Assisted-by:`.
3. **Firm. Human certification, review, head pinning and CI enforcement
   stand.** Superseding ADR 0002's bot-trailer rule preserves every other
   safeguard for bot pull requests:
   - **Human certification (ADR 0002, "Other cases: Bot PRs" and "The
     commit message"):** the squash commit carries the owner's
     `Signed-off-by:` trailer after the owner approves the exact subject,
     body, base and head, certifying the change under DCO clause (b) or
     (c). Git may name the bot as author; the owner's sign-off is the
     statement that counts.
   - **Class and required review (ADR 0002; `docs/workflow.md` §1 and
     §6):** the maintainer classifies the proposal (`Class:`), checks it
     against the `add-dependency` checklist, and obtains the class's
     required review (`AI-Reviewed-by:` for classes I, P, S and R; if the
     class needs a contract or design review before code, the update is
     redone from that reviewed contract in a new pull request).
   - **Head pinning and secret scanning (ADR 0003, point 8):** Dependabot
     creates and rebases its own branches, so ADR 0003 points 3 and 4 do
     not apply to its branch commits. Before the maintainer sponsors a bot
     pull request, its candidate head is pinned and scanned for secrets,
     and any review or approval lapses if the head moves.
   - **CI enforcement (ADR 0002, "Enforcement";
     `crates/xtask/src/trailers.rs`):** `cargo xtask trailers pr` passes
     `dependabot[bot]` pull requests with its notice, and `cargo xtask
     trailers main` checks the landed squash commit on `main`.
     `valid_model_id` keeps its ASCII character set (refusing square
     brackets) and `Trailers::add` keeps `Assisted-by: none` exclusive.

### What it supersedes

In [ADR 0002](0002-ai-use-and-attribution.md):

- under **"The commit message"**, **"Agent ids"**: the words "and bots"
  and "or version" in "Outside contributors and bots name their own tool,
  as `<tool>:<model or version>`; CI checks only the format." Outside
  contributors continue to name their own AI tool as `<tool>:<model>`, and
  CI still checks only the format; bots do not appear in `Assisted-by:`.
- under **"Other cases"**, **"Bot PRs"**: the requirement that bot PRs
  "carry `Assisted-by: <bot>:<version>`". The owner's `Signed-off-by:` DCO
  certification and the Git author note in that bullet stand.

In [ADR 0003](0003-branch-work-and-ai-disclosure.md), point 8 stands in
full; this ADR completes its **"What it supersedes"** section by naming
the two superseded ADR 0002 passages above explicitly. Everything else in
ADR 0002 and ADR 0003 stands.

## Consequences

- A maintainer sponsoring a bot update has one unambiguous rule for both
  cases: retained model writing (`Assisted-by: <agent>:<model-id>`) and
  no model writing (`Assisted-by: none`), with body credit in both.
- Future usage reports (`docs/ai-usage.md`, ADR 0002 "Usage record")
  count only AI model activity under `Assisted-by:`, without mixing
  dependency-update bots into model writing counts.
- No production change is needed in `crates/xtask/src/trailers.rs`,
  `.github/workflows/ci.yml` or `.github/workflows/ci-main.yml`.
- Two complete example squash messages
  (`crates/xtask/tests/fixtures/trailers/with-model.txt` and
  `crates/xtask/tests/fixtures/trailers/without-model.txt`) and unit tests
  in `crates/xtask/src/trailers/tests.rs` exercise both cases through
  `trailers::run` (`cargo xtask trailers main <file>`) alongside the
  bracketed-id and mixed-`none` failure cases.
- **Honest limit:** because `valid_model_id` checks syntax only so outside
  contributors can name their own AI tools, CI cannot mechanically refuse
  a syntactically valid bot trailer such as `Assisted-by: dependabot:1.0`.
  Review and the maintainer's merge approval enforce the body-credit rule.

## Alternatives considered

- **Keep bot trailers in `Assisted-by:` and supersede ADR 0003 point 8.**
  Rejected:
  - it blurs proposing a dependency update with writing retained text or
    code;
  - it conflicts with `Assisted-by: none` whenever no AI model wrote any
    retained part of the change, since `none` must be the sole
    `Assisted-by:` trailer;
  - GitHub's bot login (`dependabot[bot]`) fails `valid_model_id` because
    of square brackets, so this option would also require defining and
    maintaining a separate bot id and version convention even though
    Dependabot exposes no stable version string on its pull requests.
- **Reject bot names or parse commit-body credit in
  `crates/xtask/src/trailers.rs`.** Rejected: unnecessary mechanism; the
  trailer checker validates trailer block structure and syntax rather than
  body prose or an open-ended list of bot names, and superseding ADR
  0002's conflicting text resolves the policy contradiction directly.

## Review

Model review rounds and owner acceptance are pending. Upon owner
acceptance, update this ADR's `Status:` line to `accepted` with the date,
and update the proposed supersession notes in
[ADR 0002](0002-ai-use-and-attribution.md),
[ADR 0003](0003-branch-work-and-ai-disclosure.md),
[docs/adr/README.md](README.md), [AI.md](../../AI.md),
[docs/workflow.md](../workflow.md) and
[.claude/skills/land-change/SKILL.md](../../.claude/skills/land-change/SKILL.md).

### Supersession sweep

Searched and read in full the ADRs, index, workflow, agent instructions,
skills, CI workflows and trailer checker for every statement of bot
credit, `Assisted-by:`, Dependabot handling, ADR 0002 and ADR 0003.

| File read in full | Hit and disposition |
|---|---|
| [ADR 0002](0002-ai-use-and-attribution.md) | Status, "Agent ids" and "Other cases: Bot PRs" annotated for proposed partial supersession by ADR 0016; accepted text preserved. "Enforcement" (Dependabot PR notice) and DCO certification stand unchanged. |
| [ADR 0003](0003-branch-work-and-ai-disclosure.md) | Status, point 8 and "What it supersedes" annotated to reference proposed ADR 0016 completing the supersession of ADR 0002's bot-credit rule; accepted text preserved. |
| [docs/adr/README.md](README.md) | Index rows for ADR 0002 and ADR 0003 updated and ADR 0016 added as proposed. |
| [AI.md](../../AI.md) | `Assisted-by:` bullet in "Reading a commit on `main`" updated to note that bot proposals are credited in the body, not in `Assisted-by:`. |
| [docs/workflow.md](../workflow.md) | §6 "Dependabot" updated to record head pinning and secret scanning before sponsoring, body credit and `Assisted-by:` reserved for retained model writing or `none`. |
| [.claude/skills/land-change/SKILL.md](../../.claude/skills/land-change/SKILL.md) | Section 2 ("The message") updated with the bot-proposal bullet (body credit, `Assisted-by:` for model writing or `none`, head pinning and scanning, owner sign-off). |
| `crates/xtask/src/trailers.rs` | Already enforces `<agent>:<model>` ASCII syntax (refusing square brackets), exclusive `Assisted-by: none`, required `AI-Reviewed-by:` for non-E classes on `main`, maintainer `Signed-off-by:` on `main`, and the `dependabot[bot]` PR notice. No production code edit needed. |
| `crates/xtask/src/trailers/tests.rs` | Added tests covering `with-model.txt` and `without-model.txt` through `trailers::run` (`TrailerMode::Main`), body-credit and `Assisted-by: none` invariants, bracketed bot id rejection (`dependabot[bot]:1.0`) and mixed `Assisted-by: none` rejection. |
| `crates/xtask/tests/fixtures/trailers/{with-model,without-model}.txt` | Added complete example squash messages for both cases; covered by `REUSE.toml`'s `crates/xtask/tests/fixtures/trailers/*.txt` rule. |

| Related files read in full | Disposition |
|---|---|
| `.github/workflows/ci.yml` and `.github/workflows/ci-main.yml` | Already run `cargo --locked xtask trailers pr` and `cargo --locked xtask trailers main`; blob-pinned in `crates/xtask/src/workflows/policy.rs`. No edit needed. |
| `.github/dependabot.yml` | Points to `docs/workflow.md` and `add-dependency`; consistent. |
| `.github/pull_request_template.md` | Trailer comments already restrict `Assisted-by:` to models or `none`; consistent. |
| `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `README.md` | Already state `Assisted-by:` for retained model writing or `none`; no bot-trailer claim. |
| `.claude/skills/{add-dependency,review-lanes,rust-review,phase-lifecycle,wire-format}/SKILL.md` | No bot-trailer claim; consistent. |
| `docs/reviews/2026-11-21-commit-message-errata.md` | Historical errata record; no bot-trailer rule. |
| `crates/xtask/src/{args.rs,lib.rs,hooks.rs}` and `crates/xtask/src/args/tests.rs` | Trailer mode routing and callers unchanged and consistent. |

| Actor | Credit and trailer rule | Pinning, review and certification |
|---|---|---|
| Maintainer's session | Credit bot proposals in the squash body (`Proposed by dependabot[bot].`). Use `Assisted-by:` only for retained model writing (with ADR 0003 point 6's disclosure line if a model wrote the message), or `Assisted-by: none`. | Pin and scan the candidate head before sponsoring (lapse review/approval if head moves); classify, check `add-dependency`, obtain required `AI-Reviewed-by:`, and append owner `Signed-off-by:` only after owner approval of exact base, head, subject and body. |
| Contributors and their agents | Unchanged: name own AI coding tool as `<tool>:<model>` in `Assisted-by:` (or `Assisted-by: none`); add contributor's own `Signed-off-by:`. | Unchanged under ADRs 0002 and 0003. |
| Bots and CI | Dependabot branch commits are exempt from ADR 0003 points 3 and 4; `cargo xtask trailers pr` notices `dependabot[bot]` and defers to `main`; `cargo xtask trailers main` validates the landed squash block, rejecting bracketed ids and mixed `Assisted-by: none`. | Review and owner approval enforce body credit because `valid_model_id` validates syntax only. |
