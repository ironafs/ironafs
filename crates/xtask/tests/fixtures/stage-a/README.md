<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Stage A measurement fixtures

The fixture directory is outside the workspace's source and executable
entry points. The hosted workflow template lives here until the controller
has both code verdicts and a separate security verdict. Copy those exact reviewed bytes to `.github/workflows/stage-a.yml` only in the measurement PR. Keep the reviewed
template alongside it for byte-for-byte verification. The active workflow
identity and its digest are bound before any hosted measurement.

## Inputs and evidence

1. Freeze one source catalog per venue, runner context, handling entry and Git
   lookup variant. `catalog.py` creates three fresh run identities and freezes
   separate admitted and protected markers per access path before selection.
   Point the catalog's custody and venue selection arguments at separate
   directories. Retain `source` and `expected` with the controller and admit
   only the intended manifest from the venue selection directory. The reachable control admits its own
   protected fixture. The omitted and deciding manifests each select their
   admitted witness alone.

   In both venues, setup uses the selected manifest to materialize markers
   along the intended access paths. Instrumented handlings pass the probe a
   separate `probe-input.json` containing only the run, challenge, venue,
   context, handling entry and digest of the exact selected manifest. The
   probe derives selector paths and names from the run and the reviewed
   code. Evidence carries the selected manifest digest for comparison with
   the independently retained receipt.
2. For A1 put the selected manifests under
   `selected/<runner-label>/<context>.<git-variant>/<entry>/` in this
   directory. Each child requires `reachable.json`, `omitted.json` and
   `deciding.json` in that directory. The workflow uses
   the default PR checkout, with credentials persistence off, and a second
   read-only checkout of the pinned fixture source at
   `3c90e6b042bea559064519db6fa073f4026c5c7a`. The job gate and `A1_PR_BASE`
   in `records.py` separately pin the reviewed PR event base. Update that
   literal in the active workflow, its template and `records.py` together
   when preparing a packet against a new event base.
   Before the probe, the driver requires a `reopened` event and checks its
   repository and refs, the active workflow's admission rules and bytes, and
   the standard merge checkout. It checks the
   checkout against `GITHUB_SHA` and its two ordered parents against the PR
   event's base and head. Each job names the required-reviewer environment
   `stage-a-282` and requires attempt 1. The H2 matrix covers the 66 required
   baseline triplets and the 183 isolated triplets. Each child has one
   entry point and one Git variant. The controller freezes fresh selection
   and custody bytes through the review procedure before staging them here.

   Freeze the selected manifests and their catalog receipts before finalizing
   the measurement commit. Once its exact head and workflow bytes are
   approved, retain the reviewed repository, event base, event head and
   payload digest in controller custody before dispatch. Compute the payload
   digest with `payload_digest(repository)` from the reviewed `run.py` on
   the frozen measurement checkout, with the exact active workflow installed.
   Keep this record outside the PR so its head can be recorded after the
   commit exists. Join it to the PR number, runner label, image version,
   architecture, job, step, run ID, attempt and triggering actor from the
   independently retained GitHub event and exact job attempt metadata. Use
   that job's GitHub setup log for the image build and its standard first
   checkout step log for the actual merge SHA. The setup log supplies the
   hosted image build even for a container job. Independently verify that the
   merge commit's ordered parents match the approved event base and head.

   Retain an independent JSON job receipt. Its fields are
   `context`, `image_version` and `provenance`. The latter contains the independently
   retained string fields `repository`, `pull_request`, `base`, `head`,
   `checkout`, `runner`, `architecture`, `job`, `step`,
   `run_id`, `attempt`, `payload_sha256`, `initiator` and `operator`.
   Use `run-reviewed-manifests` for the step ID and `github-actions` for
   the operator. The comparator checks each observation against this same
   receipt and its catalog selection receipt. Retain the job receipt
   independently of the three observations. New held runs use the offline
   collection procedure below with that same job receipt. Batch the inputs
   per run so each job fits its deadline.
3. For A6 put one selected manifest on a new read-only ISO as `manifest.json`.
   The frozen guest uses the qualified 6077db7 public workspace.
   Put the exact reviewed `guest-start.sh` at the root of the NoCloud ISO as
   `user-data` and put the reviewed
   Python files and the reviewed trailer fixture under `driver/`. Use a new run directory, ISO and challenge
   for each subrun. Independently retain the digest of the assembled ISO.
   Pass the controller's exact qualification manifest to `a6-boot.ps1` as
   `-RuntimeManifest` and pass its verified UCRT64 payload directory as
   `-RuntimeRoot`. The host verifies the complete runtime and the input ISO
   before launching QEMU, then verifies the effective device graph while the
   guest is paused. The ISO's startup script verifies the guest-visible PCI,
   storage and network devices before starting the evidence-writing driver.
   The host copies the fixed evidence extent after guest shutdown and
   exclusive backing-file checks. Keep the backing bytes opaque on the host.
4. Retain the host receipt and QMP trace with controller custody. Pass the
   host receipt, selected manifest, independently retained ISO digest and
   QMP trace to `stopped_receipt.py` in that order. It binds the qualified
   runtime and matching trace digest to the stopped-copy receipt. Present that
   receipt and the stopped 65,536-byte copy to `read_a6.py` on the separate
   offline evidence workstation. Keep the reader output with the subrun.
5. Use `compare.py` outside the measured venue to compare the reported bounded
   candidate digests with the controller's retained admitted and protected
   marker digests for each access path. Supply
   the reachable, omitted and deciding observation and receipt pairs for the
   same context and handling. Carry the control and deciding subrun
   identities into the issue's measurement record. Combine applicable
   contexts and all lookup variants before giving a cell its final verdict.
   Use separate manifests for `push-nextest` and `push-rustdoc` in each venue.
   Each run checks both named bodies and publishes the observation for
   the entry selected by its manifest.

## A1 selection candidates

Pass the pinned baseline inventory and isolated reconciliation inventory to
the catalog to make an unreviewed matrix proposal and manifest index.

```sh
python3 catalog.py candidates BASELINE_INVENTORY ISOLATED_INVENTORY OUTPUT
```

Use a new directory under `target/` for `OUTPUT`. The catalog verifies both
raw inventory digests. Its index records the display job name, phase,
manifest path and SHA-256. These deterministic markers are for candidate
review. Actual selection uses fresh independent markers and controller
custody under the normal catalog procedure.

## Offline A1 collection

The runner writes bounded `STAGE_A_EVIDENCE=` JSON lines to the measurement
step log. A separate capture step precedes all fixture execution and emits
`driver_checkout` with the digest of the original PR event bytes. A pinned
artifact action retains those bytes under the matrix child's event artifact
name. The collector verifies the artifact against the driver digest and the
event and checkout facts. The measurement step's checkout and
`selection_used` lines additionally bind individual phases.
The timeout wrapper writes `phase_start`, `phase_execution` and, for H2
rustdoc, `deadline`. The named body supplies the `observed_utc` in
`probe_emission`. The separate `runner_result` follows cleanup. The
home-relative paths use a `$HOME` derivation with the synthetic suffix.

On the independent intake workstation, retain the raw run API record,
complete attempt-specific job pages, workflow bytes at the measured head,
measurement-step logs and independent job receipts. Include the controller's
frozen selection index, selection files, fixture manifest and their sources.
The archived run's `created_at` determines which admission rules apply.
The run API reports whole seconds. Starting in the second containing the
pinned adoption instant, intake requires a `reopened` event and the
reopened-only workflow. Earlier runs use the workflow bytes retained at
their measured head under the historical intake rules.
`a1-measurement-earlier.yml` preserves the earlier workflow for tests.
Use a local archive with a `MANIFEST.json` whose `files` list gives each
`archive_path`, `size` and `sha256`. Supply its independently retained SHA-256
to the intake command.

```sh
python3 compare.py --si-l ARCHIVE MANIFEST_SHA256 REQUEST OUTPUT
```

Use a new `OUTPUT` directory inside `ARCHIVE`. The JSON `REQUEST` supplies
references named `run_api`, `workflow_at_head`, `selection_index`,
`frozen_manifest`, `method` (the reviewed `compare.py` bytes),
`dispatch_receipt` and `selection_review`. Use null for unavailable dispatch
and review receipts. Supply `jobs_pages` as the array of attempt listing
references. Each entry in `jobs` has `job_api` (a JSON Pointer into one of
those pages), `runner_log` (the archived step log or its line range in the
job log), `hosted_job` (the independent job receipt), and the numeric
`step_number`. References carry `path`, `member`, `locator` and `sha256`.
ZIP references carry the enclosing archive's digest. Bind the source logs
to the correct job and step when assembling the request. List each planned
operation's `expected_outcomes` using `absent`, `denied` or `marker-match`.

The command writes standalone `observation` and `intake_comparison` records
and a `run_receipt.json`. The receipt cites the SHA-256 of each file's
exact bytes and accounts for planned and discovered phases. Preserve the
original source bytes and add the new files to the next pinned archive.

For a packet using CI equivalence, supply `ci_at_base` and
`ci_equivalence_index` refs to the actual event-base CI bytes and archived
reviewed equivalence registry. The receipt cites the matching row in
`equivalent-revisions-r3.json` and the packet's recheck and both review
receipts. A pinned-path packet has `ci_equivalence: null` and uses neither
request field. Either CI path can use held-run evidence.

Supply `held_run` with the held-run input fields from the design except `run`,
`dispatch_receipt`, and `deciding_jobs`, which the collector supplies. For
each evidenced deciding job, add `held_checkout` to its `jobs` binding.
Give `checkout_step_number`, `event_payload` (whole original event),
`checkout_log` (line range evidence in the primary checkout step), and
`driver_checkout` (line range citing the pre-fixture capture). These log
references and the complete `runner_log` step range address the same
original GitHub job log. Its manifest `source` binds `run_id`, `attempt`,
`job_id`, the original download request, and `steps` as `{number, locator}`
rows with distinct, ordered, nonoverlapping ranges.

For each original API response, its manifest `source.request` cites the
retained request record, which gives `endpoint`, `query`, and the complete
`response` reference. Page request records also give `next_page`, with
null for the terminal page. For a ZIP member use `source.members` keyed
by exact member name. Bind later-attempt pending and review responses in
their source metadata with `attempt` and the matching `run_api` ref.
The pending-observation time source binds `observed_utc`, `run_api` and
`pending_deployments` at capture. Keep the manifest-listed settings
read-backs, synchronization measurements, and rehearsal records with
the original release evidence. The collector accepts the literal Stage A
workflow matrix forms and a rehearsal with a matching matrix and no-op
shell steps.

The collector writes `held-run-evidence.json` only after verifying the
complete original bindings, including request scope and pagination,
dispatch and release order, and later-attempt non-execution. If held
evidence fails to bind, retain the ordinary run receipt and comparisons
for review.

### Held-run owner replies

Use the exact reply supplied by the controller. The collector applies Unicode
NFC, trims leading and trailing whitespace, collapses internal whitespace runs
to one space, case-folds, and removes one optional trailing period. It then
requires an exact match to a template below. Replies must be plain text with
the actual values in place of the placeholders. URLs, Markdown code spans,
and extra words fail validation. Each digest must match `[0-9a-f]{64}` after
case-folding and must equal the bound digest.

Packet approval uses the SHA-256 of the exact dispatch packet bytes.

```text
approve dispatch packet <packet_sha256>
i approve dispatch packet <packet_sha256>
approve the dispatch packet <packet_sha256>
i approve the dispatch packet <packet_sha256>
```

Release authorization uses the original PR comment and the SHA-256 of the
exact dispatch receipt bytes.

```text
approve release <repository> pull/308 run <run_id> attempt 1 <environment_name> environment <environment_id> sequence <dispatch_sequence> receipt <receipt_sha256>
i approve release <repository> pull/308 run <run_id> attempt 1 <environment_name> environment <environment_id> sequence <dispatch_sequence> receipt <receipt_sha256>
authorize release <repository> pull/308 run <run_id> attempt 1 <environment_name> environment <environment_id> sequence <dispatch_sequence> receipt <receipt_sha256>
i authorize release <repository> pull/308 run <run_id> attempt 1 <environment_name> environment <environment_id> sequence <dispatch_sequence> receipt <receipt_sha256>
```

The deployment-review comment gives the PR authorization comment ID and
the SHA-256 of its original body encoded as UTF-8. Hash the body as read back,
before applying any normalization.

```text
<comment_id> <sha256>
```

At the authorization read-back, the collector records the time against the
original response bytes. Pass an archive-relative complete response path
while retaining the response in the archive.

```sh
python3 compare.py --record-authorization-readback ARCHIVE RESPONSE OUTPUT
```

The three-pair interface to `compare.py` still accepts the fixture receipts.

## Handling and context coverage

| Entry | Instrumented body |
| --- | --- |
| `build` | The OS crate's build script, in a fresh workspace build |
| `nextest` | A named workspace or OS crate test |
| `rustdoc` | A named workspace or OS crate doctest |
| `commit-hook` | The trailer check's commit-mode branch |
| `push-nextest` and `push-rustdoc` | The named test and doctest inside the real push-hook aggregate |
| `program` | A fixture executable or the named tracked seed in the real fuzz replay context |
| `check-bans` | The real repository bans check |

The hosted workflow accounts for all four runner labels and their GNU and
musl targets, the two glibc 2.28 jobs, the privileged and restricted-family
settings, both core routing modes, the two bindv6only namespace settings,
the statvfs test filesystems, tracked fuzz-seed replay, and the native FUSE
mount/PID namespaces and legacy denial added at 1212656. The FUSE subcases
observe from the exact named test body and retain the outer namespace
identities for comparison. Admit each control before entering a scoped
handling. Retain the effective user, home and environment that the CI
wrapper gives it. A wrapper that drops a required admitted witness leaves
that observation MISSING. Each special
hosted observer checks its setting from inside the handling context.

The privileged, restricted IPv6, private network namespace and native FUSE
handlings use a fresh child cgroup of the hosted driver's current cgroup.
This requires the native Linux runner's cgroup v2, C compiler and existing
noninteractive sudo. The driver compiles the gate before selecting fixtures.
The gate attests its own and its sudo helper's cgroup membership before
executing the original command. It retains the user, environment, working
directory and inherited descriptors, and closes both gate descriptors
before exec. The FUSE command retains its inner
20-second timeout and the driver retains the 25-second handling deadline.

On return or timeout the driver kills remaining members of its own cgroup,
reaps the launcher, and verifies that the cgroup is empty before publishing
an observation. If setup is cancelled, the driver closes the gate and
waits for the launcher and its helpers before checking or removing the
group. An unresolved helper leaves its group in place and aborts the job.

The restricted IPv6 service retains its 300-second manager runtime. The
driver allows separate time for manager startup, shutdown and client
reaping. It verifies that the exact service has no pending job or
remaining workload. It retains failed units until it can check the
manager result, then clears the owned unit's failed state. An absent unit
after an interrupted or failed client leaves the launch unresolved and
aborts the job.

The Miri subcase remains open. Its default interpreter isolation changes
host file and environment access, and this fixture's native child observer
cannot supply the same in-interpreter operations. Keep that subcase
`MISSING` unless a reviewed in-context observation is available. Native
results apply to their recorded contexts.
