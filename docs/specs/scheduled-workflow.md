<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The scheduled workflow route

Status: draft (2026-12-24). Raised in issue #75.

Kind: behaviour. Class: S: it decides which definitions run on `main`
without a pull request, with a token and a public log.

## 1. What this implements

`cargo xtask check-workflows` admits two active workflow files, `ci.yml`
and `ci-main.yml`. It also recognises a few measurement workflows by their
exact bytes, for their own branches. It admits no file that uses the
`schedule` event. This page specifies the smallest change that admits one
scheduled workflow. It keeps:

- **ADR 0004, O49, point 3** (Working): "Pull requests run only on
  GitHub-hosted runners."
- **ADR 0004, O49, point 7** (Working): "Runners never hold repository
  write access or release-signing keys (O29)."
- **ADR 0004, O30, point 4** (Working), in part: "Embargoed work stays out
  of public issues until disclosure".
- **[Test strategy](testing.md) 1, decision 11:** "No seed, input or replay
  command is published from scheduled jobs".

Of the test strategy's 5.5, point 4, it carries out one part: the workflow
sets a concurrency group and never cancels a run in progress. The rest of
that point, and points 1, 2, 3, 5, 6 and 9, are not carried out here. They
belong to the later parts of section 2.

## 2. Scope

Covered: the policy change, the first workflow file, and their tests.

Each part below is a later change with its own review. Each one that edits
the workflow file also renews its pin (5.3).

| Order | Later part | What it needs first |
|---|---|---|
| 1 | The `cargo xtask freshness` command, the nightly manifest, and the test that the two agree | This change |
| 2 | The hosted freshness check of the test strategy's 5.5, point 3 | Part 1, and a design of its own (Q1) |
| 3 | No cache access for the scheduled jobs: `cache-mode: none` | A pinned actionlint that accepts the key (5.4, point 3) |
| 4 | The runner that captures and classifies test output | Part 3 |
| 5 | Every job that runs a test or a fuzz target: coverage (#74), mutation (#73), fresh seeds and fuzzing | Part 4. Coverage and mutation belong here too: both run the tests, and a failing test prints its seed |
| 6 | The reporter, with issue write access | Part 4, and an answer to the test strategy's question Q3 |
| 7 | A weekly workflow | Part 5. It is a second scheduled file, so it needs a new policy change |

## 3. The design in short

1. One file name, `nightly.yml`, may use one event, `schedule`, with one
   fixed time.
2. The whole file is pinned by its Git blob id. Any other byte is refused.
3. The structural rules never admit a file: only the pin does. They limit
   what a new pin alone can bring in (5.3).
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
3. Its top level has exactly these six keys, each with the value given:

   | Key | Value |
   |---|---|
   | `name` | `Nightly` |
   | `on` | point 2 |
   | `permissions` | an empty map |
   | `concurrency` | `group: nightly` and `cancel-in-progress: false`, and nothing else |
   | `defaults` | `run`, holding `shell: bash`, and nothing else |
   | `jobs` | a map of one or more jobs |

   `[OWN: the test strategy asks for a group, and a literal one can be
   compared. The value of defaults matters as much as the key: a shell of
   true {0} makes every step succeed.]`
4. Each job is a map with exactly these five keys:

   | Key | Value |
   |---|---|
   | `name` | the job's id |
   | `runs-on` | `ubuntu-24.04` |
   | `timeout-minutes` | a whole number from 1 to 360, in decimal digits, with no sign and no leading zero |
   | `permissions` | `contents: read`, and nothing else |
   | `steps` | a list of one or more steps |

   `[OWN: this keeps out if, needs, strategy, continue-on-error, services,
   container, env, outputs, defaults and job-level concurrency at once.
   Each can skip a job, hide its failure, change what its commands do, or
   move data in or out. GitHub's own limit is 360 minutes when the key is
   absent [E81: CONFIRMED], so a larger number limits nothing.]`
5. No job is called `ci-ok`, `ci-pr-ok` or `ci-main-ok`. `[OWN: those are
   the names that a merge waits for.]`
6. Each step is a map of one of two forms, with exactly the keys shown:
   - `uses` and `with`: the approved checkout action at its commit id, with
     `ref` set to `github.sha` and `persist-credentials: false`, and no
     other input. Each job has exactly one such step;
   - `name` and `run`, both text that is not empty.

   `[OWN: a step cannot set env, shell, working-directory, if or
   continue-on-error. A variable such as BASH_ENV or PATH changes what a
   command does as surely as the command's own text.]`
7. The checkout's `ref` is the only value in the file that holds an
   expression, `${{ ... }}`. `[OWN: every other value then reads the same
   in review as when it runs.]`
8. Every rule that `ci-main.yml` meets on permissions, secrets, contexts,
   caches, artefacts, actions, checkout and runner labels holds here too.
   All jobs count as jobs that run repository code. There is no aggregate
   job, so the policy's rules on aggregate jobs do not run on this file.
9. Its bytes are the pinned bytes (5.3).

Points 1 to 7 are the new number 14. A later part that needs another key or
value changes this section, the policy and the tests with it.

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

**What the structural rules add to the pin.** Under a correct pin, nothing:
no other file passes. They matter when the pin is renewed. Then a pull
request that changes only the file and its pin still cannot bring in
anything that points 1 to 8 refuse. It must change a rule too, which a
reviewer sees as a rule change. They also name the fault, where the pin can
only say that the bytes differ.

They do not read what a `run` script does. A script that ends in `|| true`,
or that writes to `$GITHUB_ENV`, passes them. Comments pass them too. Only
the review of the new pin looks at those.

**What the pin does not do.**

1. It fixes the definition, not the code that the definition runs. A later
   change to a crate changes what `cargo build` does, and that change has
   its own review.
2. The hosted `check-workflows` is built from the pull request's own
   merge commit. A pull request that edits both the policy and the file is
   therefore checked by its own edited policy, and only its class S review
   protects against it. That review comes before the schedule can start the
   file, since only a file on `main` is started (5.1, point 1).
3. A pull request that gives the file a `pull_request` trigger could run
   it before review, as an edit of `ci.yml` can today. The publisher's
   check before a push (`check-workflows --manifest`) refuses it, as long
   as the publisher runs a build of reviewed code. This change makes that
   neither better nor worse.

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
   actionlint 1.7.12 rejects it as an unknown key `[12.1: OBSERVED]`, and
   `lint-workflows` must pass. Until it can be set, no scheduled job may
   run a test or a fuzz target, or hold a seed or an input. The first job
   does neither.

### 5.5 A schedule that stops

Until part 2 lands, nothing in CI notices a schedule that has stopped, and
the test strategy's 5.5, point 3, stays unmet. Once part 1 has landed, the
maintainer can run the command by hand, and a phase gate requires it.

### 5.6 States and ordering

Not applicable: the check reads files and keeps no state.

## 6. Arithmetic

None beyond the existing limits on file size and count.

## 7. Errors and failure

1. A file that does not parse, or that breaks any rule, is refused, and the
   command exits 1. There is no warning level.
2. The rules run in this order, and the first breach is the one reported:
   the rules on routes (2 to 4), the trigger (5.2, point 2), the shared
   rules on content (5.2, point 8), points 3 to 7, and the pin.
3. The new class of file is named wherever the policy treats the classes
   differently. No branch for "any other class" may accept a file.
4. A failed or lost nightly run blocks no pull request.

## 8. Security

| Threat | What stops it |
|---|---|
| A branch or fork runs its own code on the schedule | The event uses the default branch only (5.1, point 1); no manual trigger (5.4, point 1) |
| A pull request adds a second scheduled file, or changes this one | The file name (5.2, point 1) and the pin (5.3) |
| Someone from outside supplies input | The event carries none (5.1, point 6), and the checkout's `github.sha` is the file's only expression (5.2, point 7). Rule 8 alone would not do: it limits the `github` context and no other |
| Repository code or a build script misuses the token | `contents: read` only (5.2, point 4), and no secret (rule 7) |
| A scheduled run poisons a cache that another run restores | No admitted workflow restores a cache (rule 11). The write access itself stays until part 3 |
| A pull request reads what a scheduled run cached | No job holds anything private (5.4, point 3) |
| A seed or input reaches the public log | No job runs a test before part 5, which needs the capturing runner. Only the review of the pin holds a new job to this |
| A changed action or tool | Full commit ids for actions (rule 6); a version and SHA-256 for each downloaded tool, checked in review |
| A failure shown as success | The closed keys and values (5.2, points 3, 4 and 6); no aggregate job. A `run` script that hides its own failure is left to the review of the pin (5.3) |
| A run that never happens | Not stopped here (5.5) |

## 9. How the invariants are kept

| Invariant | Kept by | Test that fails if it is broken |
|---|---|---|
| O49, point 3 | 5.2, points 2 and 4; pull requests keep `ci.yml` alone | `scheduled runner outside the list`; `pull request added to the scheduled file` |
| O49, point 7 | 5.2, points 4 and 8 | `scheduled write grant`; `scheduled secret` |
| O30, point 4 | No job files an issue; the write scope is refused | `scheduled write grant`, which grants `issues: write` |
| Decision 11 | No job runs a test (sections 2 and 3); rules 4, 11 and 12 | `scheduled cache`; `scheduled artefact`; `scheduled artefact by another owner`. That a new job runs no test is a gap: only the review of its pin checks it, until the runner exists (#75) |

## 10. Tests

All are planted cases of `check-workflows --self-test`, in
`crates/xtask/src/workflows/self_test.rs`, unless a row says otherwise. Each
starts from the accepted file, changes one thing, and expects the exact
refusal, so another refusal does not count as a catch.

Each case marked **J** runs twice: on the job `build`, and on a second job
`second`, a copy of `build` with its own id and name, while `build` stays
correct. So a check that reads one job only fails.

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
| another time; a second time; a `timezone`; no time; `on: schedule` with no map | "(14) schedule differs from the approved time" |
| `env`, `run-name` and `cache-mode: none` at the top, one case each | "(14) scheduled workflow keys differ" |
| `concurrency` and `defaults` removed, one case each | "(14) scheduled workflow keys differ" |
| another `name` | "(14) scheduled workflow name differs" |
| top-level `permissions` of `contents: read` | "(14) scheduled permissions differ" |
| another group; `cancel-in-progress` set to `true`, and absent; a `queue` key | "(14) scheduled concurrency differs" |
| `defaults.run.shell` set to `true {0}`, to `sh`, and absent; a `working-directory` beside it; a second key beside `run` | "(14) scheduled defaults differ" |
| **J** `if`, `needs`, `strategy` with a valid matrix, `continue-on-error`, `services`, the approved `container`, `env`, `outputs`, `defaults` and `concurrency` on the job, one case each | "(14) scheduled job keys differ" |
| **J** `timeout-minutes`, `name` and `permissions` removed, one case each | "(14) scheduled job keys differ" |
| **J** a `name` that is not the id | "(14) scheduled job name differs" |
| **J** `timeout-minutes` empty, `0`, `-5`, `1.5`, `030`, `361`, `nope` and an expression | "(14) scheduled job limit is not 1 to 360 minutes" |
| **J** `timeout-minutes` of `1` and of `360` | the pin's refusal, "unreviewed workflow definition" |
| **J** job `permissions` of `contents: none`, and of `contents: read` with `issues: none` | "(14) scheduled permissions differ" |
| **J** `runs-on: ubuntu-26.04`, which rule 13 allows | "(14) scheduled runner differs" |
| **J** the job renamed `ci-ok`, `ci-pr-ok` and `ci-main-ok`, id and name | "(14) scheduled job takes a required check's name" |
| **J** `if`, `continue-on-error`, `shell`, `env`, `working-directory` and `timeout-minutes` on a `run` step; `if`, `continue-on-error` and `env` on the checkout step, one case each | "(14) scheduled step keys differ" |
| **J** a step with `name` alone; one with `uses`, `with` and `run`; `with` on a `run` step; a `run` step with no `name`; an empty `name`; an empty `run`; a step that is not a map | "(14) scheduled step keys differ" |
| **J** `${{ env.X }}`, `${{ vars.X }}`, `${{ github.ref }}` and `${{ github.sha }}` in a `run` script; `${{ vars.X }}` and `${{ github.sha }}` in a `run` step's `name`, one case each | "(14) scheduled expression is not approved" |
| **J** `scheduled write grant`: `issues: write`; also `contents: write` and `actions: read` | "(5) effective permissions exceed the approved scopes" |
| the top-level `permissions` removed | "(5) missing effective permissions" |
| **J** the checkout's ref changed to `github.ref`; `persist-credentials` removed; `fetch-depth: 0` added | "(6) checkout inputs" |
| **J** an action at another commit id | "(6) unapproved action" |
| **J** the checkout step removed; a second checkout step added | "(6) candidate job requires one reviewed checkout" |
| **J** `scheduled secret`; the token through `github.token` | "(7) secret reference"; "(8) token or whole context" |
| **J** an `environment` on the job | "(9) job environment is refused" |
| **J** `scheduled cache` | "(11) cache action or input" |
| **J** `scheduled artefact`: `actions/upload-artifact` | "(4) independent run output consumer" |
| **J** `scheduled artefact by another owner`: `example/upload-artifact` at a full commit id | "(12) artifact flow" |
| **J** `scheduled runner outside the list` | "(13) runner label" |
| a second job that breaks no rule; a `run` line changed; a comment changed; `cron` in double quotes | "unreviewed workflow definition" |
| a changed `run` line in each of the six snapshots, one case each | the same, with that snapshot's name |
| `hosted_event` given `schedule` on `main` (unit test in `workflows/tests.rs`) | the existing refusal |
| the pinned blob id asked for under every other class, in every role (unit test in `policy/tests.rs`) | not a reviewed blob |

With the first renewal of the pin comes one more set, one case per
snapshot: the earlier file is accepted in the base, default and prior
snapshots, and refused in the candidate, merge and other snapshots.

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
- The pinned actionlint accepts `cache-mode`.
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
| E81 | DOCUMENTATION | GitHub Docs, the pages on workflow syntax, the repository token, repeated runs and run logs, register row E81 | 5.1, 5.2, 5.4 |
| 12.1 | OBSERVED | actionlint 1.7.12 on the file of 5.2, below | 5.4 |
| O | OWN | Every point tagged `[OWN]`, with its reason in place | 5 |

The rows E42 to E81 were read on 2026-12-24, for facts about the service
only.

### 12.1 Observed behaviour

**actionlint and `cache-mode`.** EXECUTED, 2026-12-24.

- **Venue:** actionlint 1.7.12 as Homebrew packages it, with ShellCheck
  0.12.0, on macOS 27.2.1 (arm64). CI uses the same actionlint release on
  Linux, with ShellCheck 0.11.0. That pair was not run.
- **Command:** `actionlint -no-color -oneline -config-file /dev/null
  -shellcheck <path> <file>`.
- **The file of 5.2:** no finding, exit 0. A control with an unquoted `$1`
  in a `run` script gave ShellCheck's SC2086, so ShellCheck did run.
- **The same file with `cache-mode: none` at the top:** exit 1, `unexpected
  key "cache-mode" for "workflow" section`.
- **The same file with `cache-mode: none` in the job:** exit 1, `unexpected
  key "cache-mode" for "job" section`.
- **What it does not catch:** `shell: 'true {0}'` under `defaults`, and
  `timeout-minutes` of 1.5 and of 9999, each gave no finding and exit 0.

No log is kept: the file and the commands above are enough to repeat it.

GitHub has not run the file. The first scheduled run gives the first
observation of that (10.5).

## 13. Open questions

- **Q1. How the hosted freshness check runs.** It needs a token with
  `actions: read`, which rule 5 refuses. Passing the token to the command
  is refused by rule 7 (`secrets.GITHUB_TOKEN`) or rule 8 (`github.token`).
  The test strategy also wants it on its own schedule, which is a second
  scheduled file, and 5.2, point 1, refuses that. Blocks part 2 of
  section 2 (#75).
- **Q2. Whether a `run` step can reach the cache token.** Assumed yes. It
  blocks nothing, because part 3 closes the case either way (#75).

## 14. Review

The [review record](../reviews/2026-12-24-75-scheduled-workflow-design.md).
