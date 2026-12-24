<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The scheduled workflow route

Status: draft (2026-12-24). Raised in issue #75.

Kind: behaviour. Class: S: it decides which definitions run on `main`
without a pull request, with a token and a public log.

## 1. What this implements

`cargo xtask check-workflows` admits two workflow files, `ci.yml` and
`ci-main.yml`, and refuses the `schedule` event. This page specifies the
smallest change that admits one scheduled workflow. It keeps:

- **ADR 0004, O49, point 3** (Working): "Pull requests run only on
  GitHub-hosted runners."
- **ADR 0004, O49, point 7** (Working): "Runners never hold repository
  write access or release-signing keys (O29)."
- **ADR 0004, O30, point 4** (Working), in part: "Embargoed work stays out
  of public issues until disclosure".
- **[Test strategy](testing.md) 1, decision 11:** "No seed, input or replay
  command is published from scheduled jobs".

It carries out the test strategy's 5.5, point 4, for this workflow. It does
not yet carry out 5.5, points 1, 3, 5 and 9 (section 2).

## 2. Scope

Covered: the policy change, the first workflow file, and their tests.

Each part below is a later change with its own review. Each one that edits
the workflow file also renews its pin (5.3).

| Order | Later part | What it needs first |
|---|---|---|
| 1 | The `cargo xtask freshness` command, the nightly manifest, and the test that the two agree (section 5.5) | This change |
| 2 | The hosted freshness check of the test strategy's 5.5, point 3 | Part 1, and a design of its own: it needs a token with `actions: read`, which rules 5 and 8 of the policy refuse |
| 3 | The coverage job (#74) and the mutation jobs (#73) | This change. Neither may print test output |
| 4 | `cache-mode: none` | A pinned actionlint that accepts the key (5.4, point 3) |
| 5 | The runner that captures and classifies test output, then the jobs with fresh seeds and the fuzz jobs | Part 4 |
| 6 | The reporter, with issue write access | Part 5, and an answer to the test strategy's question Q3 |
| 7 | A weekly workflow | Part 5. It is a second scheduled file, so it needs a new policy change |

## 3. The design in short

1. One file name, `nightly.yml`, may use one event, `schedule`, with one
   fixed time.
2. The whole file is pinned by its Git blob id. Any other byte is refused.
3. The structural rules name what is wrong with a file. They never admit
   one: only the pin does.
4. Nobody can choose what the workflow runs. There is no manual trigger,
   no input and no ref other than `main`.
5. The first job only builds the workspace. It runs no test, so it has no
   seed or test output to leak.

## 4. Terms

- **Policy:** the rules in `crates/xtask/src/workflows/policy.rs`. Its
  refusals carry a number, such as "(5)". This page adds number 14.
- **Pin:** the blob id of a reviewed workflow file.
- **Snapshot:** the workflow files of one commit, in one role (candidate,
  merge, base, default, prior or other), as `check-workflows --manifest`
  reads them.

## 5. Specification

### 5.1 What a scheduled run can reach

1. **The code.** A scheduled run uses the last commit on the default
   branch, and only a file on that branch starts one `[E42: CONFIRMED]`.
   So it runs code that has already landed, which `ci-main.yml` also runs,
   with the same token. Dependencies' build scripts run too.
2. **The token.** Every job gets a repository token, whether the file names
   it or not. Scopes a `permissions` map leaves out are set to none
   `[E81: CONFIRMED]`. With `contents: read` alone the token reads what a
   public repository already shows.
3. **Secrets.** A job's repository code could send anything it holds to the
   network. So the job holds no secret.
4. **The caches.** A `schedule` run may write caches in the default
   branch's scope by default, and a pull request, one from a fork included,
   may restore them `[E43: CONFIRMED]`. The `permissions` map has no scope
   for this. Whether a plain `run` step can get hold of the cache token is
   UNVERIFIED, so this page assumes that it can.
5. **The log.** Any GitHub account that can read the repository can read
   the log of a run `[E81: CONFIRMED]`. This page treats the job summary
   as public too.
6. **The trigger.** The clock starts a run. Nobody outside the project
   supplies any input to it. A run can be repeated for 30 days, on the same
   commit and with the first actor's privileges, and with debug logging
   switched on `[E81: CONFIRMED]`. Which role may repeat a run is
   UNVERIFIED; nothing here rests on it.
7. **Not running.** GitHub may delay or drop a run under load, and disables
   the schedule after 60 days without activity in a public repository
   `[E42: CONFIRMED]`. Another workflow that names the same concurrency
   group can cancel a run `[E46: CONFIRMED]`; whether one in a fork's pull
   request can is UNVERIFIED, and assumed. These lose a run. They never
   give a false pass.

### 5.2 What is accepted

A file is accepted as the scheduled workflow only if all of these hold.

1. Its name is exactly `nightly.yml`.
2. Its `on` map holds `schedule` alone. That holds one entry, with `cron`
   alone, equal to `17 3 * * *`. A second time or a `timezone` is refused.
   `[OWN: a fixed daily time keeps a run inside the two days that the
   freshness rule allows, and avoids the start of the hour, which is a
   busy time.]`
3. Its top-level keys are `name`, `on`, `permissions`, `concurrency`,
   `defaults`, `env` and `jobs`, and no other.
4. `concurrency` is the literal group `nightly` with `cancel-in-progress:
   false`, and nothing else. `[OWN: the test strategy asks for a group; a
   literal one can be compared.]`
5. Each job's keys are `name`, `runs-on`, `timeout-minutes`,
   `permissions`, `env` and `steps`, and no other. `timeout-minutes` and
   `name` are present, and `name` equals the job's id. `[OWN: this closed
   list keeps out if, needs, strategy, continue-on-error, services,
   container, outputs and job-level concurrency at once. Each of them can
   skip a job, hide its failure, or move data in or out.]`
6. No job is called `ci-ok`, `ci-pr-ok` or `ci-main-ok`. `[OWN: those are
   the names that a merge waits for.]`
7. Each step's keys are `name`, `uses`, `with`, `env` and `run`, and no
   other.
8. Every rule that `ci-main.yml` meets on permissions, secrets, contexts,
   caches, artefacts, actions, checkout and runner labels holds here too.
   All jobs count as jobs that run repository code: each has exactly one
   checkout, by the approved action pin, of `github.sha`, with
   `persist-credentials: false`. There is no aggregate job, so the
   policy's rules on aggregate jobs do not run on this file.
9. Its bytes are the pinned bytes (5.3).

The first file is this one:

```yaml
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# The nightly tier. docs/specs/scheduled-workflow.md says what may be here.
name: Nightly

on:
  schedule:
    - cron: '17 3 * * *'

permissions: {}

concurrency:
  group: nightly
  cancel-in-progress: false

defaults:
  run:
    shell: bash

jobs:
  build:
    name: build
    runs-on: ubuntu-24.04
    timeout-minutes: 30
    permissions:
      contents: read
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
          ref: ${{ github.sha }}
      - name: Install Rust
        run: |
          rustup toolchain install --profile minimal --no-self-update --no-update
          rustc --version
          cargo --version
      - name: run build
        run: |
          cargo build --workspace --all-targets --locked
          # Name each binary: a build that made nothing proves nothing.
          for binary in afs xtask; do
            test -x "target/debug/$binary"
            printf 'built: %s\n' "$binary"
          done
```

### 5.3 The pin

1. The policy holds one pin for the scheduled file. The file's exact bytes
   must match it. The trigger is not normalised first, as it is for the
   other two files. `[OWN: there is one spelling to accept.]`
2. A change to the file changes the pin in the same pull request. That
   pull request is class S, whatever the class of the job it adds.
3. When the pin changes, the one before it may stay listed, but it is
   accepted in the base, default and prior snapshots only. It is never
   accepted in a candidate, merge or other snapshot.
4. The file may be absent from any snapshot. Absence gives nobody access.
   Finding a missing run is the freshness check's work.
5. A snapshot that holds the pinned file is admitted for a pull request as
   before, whoever wrote the change. A branch or a pull request does not
   start the schedule (5.1, point 1).

**What the pin does not do.** It fixes the definition, not the code that
the definition runs: a later change to a crate changes what `cargo build`
does, and that change has its own review. And a pull request that edits
both the policy and the file is checked by its own edited policy. For that
pull request the class S review is the protection, not the check.

### 5.4 What is refused

1. The refusals of today stay as they are for every other file:
   `schedule` in `ci.yml`, in `ci-main.yml` or in an unknown file, and
   `workflow_dispatch` in every file, `nightly.yml` included. `[OWN: a
   dispatch runs on a branch or tag that its sender names, so it would run
   code that has not landed. A repository token may also send one
   [E42, E81: CONFIRMED].]`
2. The hosted run of `check-workflows` keeps refusing the event `schedule`.
   So no scheduled job may run `check-workflows` or `cargo xtask check`;
   the pull request and the push to `main` have run them.
3. `cache-mode` is refused for now. GitHub has the key, and `none` would
   take away the access of 5.1, point 4 `[E43: CONFIRMED]`. The pinned
   actionlint 1.7.12 rejects it as an unknown key (EXECUTED, 2026-12-24, on
   the file above with the key added), and `lint-workflows` must pass.
   Until it can be set, no scheduled job may hold a seed, an input or test
   output. The first job holds none.

### 5.5 The freshness check of draft #120

| Part of the draft | Outcome |
|---|---|
| The verdict: a run counts only if it is a `schedule` run of the file on `main`, on its first attempt, with every manifest id run | Kept, in part 1 of section 2 |
| Reading `gh api` page by page, with caps, and refusing a list cut short | Kept, in part 1 |
| The manifest `tests/tiers/nightly.txt`, its reader, and the `--self-test` | Kept, in part 1, for the nightly tier only |
| The tests that read the workflow file for permissions, secrets, caches and artefacts | Dropped: the policy does this. The test that jobs and manifest ids are the same is kept |
| `nightly.yml` | Kept in part: no manual trigger, a concurrency group, and an explicit checkout ref |
| `freshness.yml` | Not kept here: part 2 |
| `weekly.yml` and its manifest | Not kept here: part 7 |

Between this change and part 2, nothing in CI notices a schedule that has
stopped. After part 1 the maintainer runs the command by hand, and a phase
gate requires it. That gap is known, and the test strategy's 5.5, point 3,
stays unmet until part 2.

### 5.6 States and ordering

Not applicable: the check reads files and keeps no state.

## 6. Arithmetic

None beyond the existing limits on file size and count.

## 7. Errors and failure

1. A file that does not parse, or that breaks any rule, is refused, and the
   command exits 1. There is no warning level.
2. The new class of file is matched by name wherever the policy treats the
   classes differently. No branch for "any other class" may accept it.
3. A failed or lost nightly run blocks no pull request.

## 8. Security

| Threat | What stops it |
|---|---|
| A branch or fork runs its own code on the schedule | The event uses the default branch only (5.1, point 1); no manual trigger (5.4, point 1) |
| A pull request adds a second scheduled file, or changes this one | The file name (5.2, point 1) and the pin (5.3) |
| Someone from outside supplies input | There is none; the contexts of rule 8 of the policy stay the only ones |
| Repository code or a build script misuses the token | `contents: read` only, and no secret |
| A scheduled run poisons a cache that another run restores | No admitted workflow restores a cache (rule 11). The write access itself stays until part 4 |
| A pull request reads what a scheduled run cached | No job holds anything private until part 4 |
| A seed or input reaches the public log | No job runs a test until part 5. Coverage and mutation runs keep test output off the log; the pin's review checks it |
| A changed action or tool | Full commit ids for actions (rule 6); a version and SHA-256 for each downloaded tool, checked in review |
| A failure shown as success | The closed key lists (5.2, points 5 and 7); no aggregate job |
| A run that never happens | Not stopped here (5.5) |

## 9. How the invariants are kept

| Invariant | Kept by | Test that fails if it is broken |
|---|---|---|
| O49, point 3 | 5.2, point 8; pull requests keep `ci.yml` alone | `scheduled runner outside the list`; `pull request added to the scheduled file` |
| O49, point 7 | 5.2, point 8 | `scheduled write grant`; `scheduled secret` |
| O30, point 4 | No job files an issue; the write scope is refused | `scheduled write grant`, which grants `issues: write` |
| Decision 11 | No job runs a test (sections 2 and 3); rules 4, 11 and 12 | `scheduled cache`; `scheduled artefact`. That a new job prints no test output is a gap: only the review of its pin checks it, until the runner exists (#75) |

## 10. Tests

All are planted cases of `check-workflows --self-test`, in
`crates/xtask/src/workflows/self_test.rs`, unless a row says otherwise. Each
starts from the accepted file, changes one thing, and expects the exact
refusal, so another refusal does not count as a catch.

| Planted change | Expected refusal |
|---|---|
| none | accepted, as the scheduled class |
| none, with a pull request's manifest and all three files in every snapshot | accepted |
| no scheduled file in any snapshot | accepted |
| the file saved as `other.yml`, and as `nightly.yaml` | "(2) selectable event may run a candidate" |
| `schedule` added to `ci.yml`, and to `ci-main.yml` | "(2) selectable event may run a candidate" |
| `workflow_dispatch` added; `workflow_dispatch` in place of `schedule` | "(2) selectable event may run a candidate" |
| `pull request added to the scheduled file` | "(2) alternate PR route" |
| `push` added | "(2) alternate push route" |
| `workflow_call` added | "(14) sole schedule trigger required" |
| another time; a second time; a `timezone`; no time | "(14) schedule differs from the approved time" |
| `concurrency` removed; another group; `cancel-in-progress: true`; a `queue` key | "(14) scheduled concurrency differs" |
| `cache-mode: none` at the top | "(14) scheduled workflow key is not approved" |
| `if`, `needs`, `strategy`, `continue-on-error`, `services` and `outputs` on the job, one case each | "(14) scheduled job key is not approved" |
| `timeout-minutes` removed; `name` removed; a `name` that is not the id | "(14) scheduled job name or limit is missing or differs" |
| the job renamed `ci-ok`, `ci-pr-ok` and `ci-main-ok`, id and name | "(14) scheduled job takes a required check's name" |
| `if`, `continue-on-error` and `shell` on a step, one case each | "(14) scheduled step key is not approved" |
| `scheduled write grant`: `issues: write`; also `contents: write` and `actions: read` | "(5) effective permissions exceed the approved scopes" |
| the top-level `permissions` removed | "(5) missing effective permissions" |
| the checkout's ref changed to `github.ref`; `persist-credentials` removed | "(6) checkout inputs" |
| an action at another commit id | "(6) unapproved action" |
| the checkout step removed | "(6) candidate job requires one reviewed checkout" |
| `scheduled secret`; the token through `github.token` | "(7) secret reference"; "(8) token or whole context" |
| `scheduled cache`; `scheduled artefact` | "(11) cache action or input"; "(4) independent run output consumer" |
| `scheduled runner outside the list` | "(13) runner label" |
| a `run` line changed; a comment changed; `cron` in double quotes | "unreviewed workflow definition" |
| a changed file in the default, merge and other snapshots, one case each | the same, with that snapshot's name |
| `hosted_event` given `schedule` on `main` (unit test in `workflows/tests.rs`) | the existing refusal |

With the first renewal of the pin comes one more pair: the earlier file is
accepted in the base, default and prior snapshots, and refused in a
candidate.

### 10.1 Golden vectors

Not applicable: no format. The accepted file is the fixture.

### 10.2 Round-trip properties

Not applicable.

### 10.3 Reject corpus

The table above.

### 10.4 Fuzz target

None new: the file is read by the existing reader.

### 10.5 Acceptance cases

1. **Start:** `nightly.yml` as in 5.2, in the pull request that adds it.
   **Result:** `check-workflows`, its self-test and `lint-workflows` pass
   on the hosted runner, and the file starts no run.
2. **Start:** that pull request has landed. **Result:** after the next
   03:17 UTC the run list shows one `schedule` run on `main`, whose log
   shows no write permission for the token, and names `afs` and `xtask` as
   built. The run is linked in #75.

## 11. Revisit if

- **O49:** "GitHub's hosted runners gain an OS target the plan needs, or a
  self-hosted runner cannot be isolated as required."
- **O30:** "GitHub changes private vulnerability reporting, or legal advice
  changes the disclosure defaults."
- An actionlint release accepts `cache-mode`.
- GitHub lets another event or ref start a scheduled file.
- A second scheduled file is needed.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| T1 | DECISION | [ADR 0004, part 3](../adr/0004-architecture-3-operations.md), O30 and O49 | 1, 9, 11 |
| T2 | DECISION | [Test strategy](testing.md), 1, 5.5 and 13 | 1, 2, 5 |
| E42 | DOCUMENTATION | GitHub Docs, "Events that trigger workflows", `schedule` and `workflow_dispatch`, register row E42 | 5.1, 5.4 |
| E43 | DOCUMENTATION | GitHub Docs, "Dependency caching reference", register row E43 | 5.1, 5.4 |
| E46 | DOCUMENTATION | GitHub Docs, "Control the concurrency of workflows and jobs", register row E46 | 5.1 |
| E81 | DOCUMENTATION | GitHub Docs, the pages on workflow syntax, the repository token, repeated runs and run logs, register row E81 | 5.1, 5.4 |
| O | OWN | Every point tagged `[OWN]`, with its reason in place | 5 |

Each page was read on 2026-12-24 for facts about the service only.

### 12.1 Observed behaviour

None. The first scheduled run gives the first observation (10.5).

## 13. Open questions

- **Q1. Where the hosted freshness check runs.** It needs `actions: read`
  and the token in its environment. Blocks part 2 of section 2 (#75).
- **Q2. Whether a `run` step can reach the cache token.** Assumed yes. It
  blocks nothing, because part 4 closes the case either way (#75).

## 14. Review

None yet. The record goes in `docs/reviews/`.
