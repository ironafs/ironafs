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
   `selected/<runner-label>/<context>/` in this directory. The workflow uses
   the default PR checkout, with credentials persistence off, and a second
   read-only checkout of the pinned source at 1212656. The job gate pins the
   reviewed PR event base separately, at the same SHA for this measurement.
   Before the probe, the driver checks the event's repository and refs, the
   active workflow bytes, and the standard merge checkout. It checks the
   checkout against `GITHUB_SHA` and its two ordered parents against the PR
   event's base and head.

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

   Supply a JSON job receipt to `compare.py --a1-receipt`. Its fields are
   `context`, `image_version` and `provenance`. The latter contains the independently
   retained string fields `repository`, `pull_request`, `base`, `head`,
   `checkout`, `runner`, `architecture`, `job`, `step`,
   `run_id`, `attempt`, `payload_sha256`, `initiator` and `operator`.
   Use `run-reviewed-manifests` for the step ID and `github-actions` for
   the operator. The comparator checks each observation against this same
   receipt and its catalog selection receipt. Retain the job receipt
   independently of the three observations. The comparison output carries
   the verified job receipt with the subruns. Each observation records its
   own handling times and telemetry. Batch the inputs per run so each job
   fits its deadline.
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

## Separate Miri measurement amendment

`miri-measurement.yml` is byte-identical to the active measurement
workflow. The ordinary route has 24 jobs for `credential-variable`,
`service-variable`, `credential-file` and `private-file`. The literal PR
labels `stage-a-282-miri-variable`, `stage-a-282-miri-file` and
`stage-a-282-miri-d` select the variable, file and prerequisite pairs,
respectively. Each pair has 12 jobs across both interpreted targets and
all three phases. Use at most one of these labels. Before toolchain setup,
each job cross-checks the event label against the reviewed `miri-route.json`.
The controller uses `miri_catalog.freeze` with separate private
custody and selection directories. It copies the selected manifests under
`selected/miri/` in the measurement branch and retains the protected
marker files and expected receipts in custody.

Each matrix child runs on Ubuntu 24.04 x86-64 in the `stage-a-282`
environment on attempt 1. The workflow verifies the default PR merge
checkout and records the event base's `ci.yml` digest. The separate pinned
fixture-source checkout supplies the source tree and the CI definition
that pins the nightly, flags, command and named test list. Each child runs
the uninstrumented matched Miri baseline, adds the reviewed test module to
a disposable snapshot, runs native reachable and omitted controls, and
runs the interpreter command.
For interpreted trials, the receiver directs stdout and stderr into one
bounded pipe, retaining their write order through the pre-operation marker.
Native controls use their pinned single-test source order. It verifies the
installed nightly manifest and rejects command-routing environment overrides
and ambient Cargo configuration.
The receiver writes `miri_checkout` before the baseline. It follows with
`miri_trial` on emission or `miri_failure` if execution stops after preflight. The trial
records the named body and selected manifest digest. The receiver stamps
the returning marker or qualified file diagnostic as it receives the
complete line. The source offset is the zero-based byte position in the
bounded merged output. The reported record preserves digests and synthetic
locators. The source snapshot is identical across targets and phases for
a selector. A failed baseline, control, binding or deadline leaves that
trial `MISSING`.

The variable receipt links the exact-name input submitted at launch to
the completed lookup for the interpreted command and each native control.
Each native control runs on x86-64 and binds its associated interpreted
target and phase. Scoped denial requires completed interpreted absence in
all three phases, actual admission for the reachable phase, actual
omission for the other phases, and both verified native controls per
phase. A qualified deciding match to the protected marker establishes
reach. These results apply to the pinned launch route and direct lookup.

The independent hosted receipt binds each job's identity, checkout tree,
image build and timing to the exact selector, target and phase. Use
`miri_custody.py` to open each deciding record before the job and close it
afterward with that job's independent receipt. It verifies the protected
stand-in against the frozen selection and checks exclusion from the
exported tree. Pin the opening digest in the controller approval and give
the closing receipt to `miri_compare.py --deciding-custody`. Its
`--approval` input binds the head, checkout tree, dispatch run and
attempt, source tree and delta, per-phase payloads and installed toolchain
manifest. Qualification without an approved installed manifest leaves the
verdict `MISSING`.

Current file comparisons require the target-specific frozen isolation
diagnostic at the direct `File::open` call, its natural abort in all three
phases for an executed denial, both native controls per phase, and bound
deciding custody. Historical file comparisons use their recorded source,
payload and target-specific diagnostic shape pins. The prerequisite route
covers `home-relative` via ordinary home discovery and `service-socket`
via a path-based Unix stream. Its native controls use the ordinary host
home and a fixture-only Unix listener, respectively. The interpreted test
records the absence of forwarded `HOME` before starting its operation.
The Git and absolute-home selectors remain outside the active matrix.

### Prerequisite qualification and measurement

For either D packet, set `selectors` in `miri-route.json` to
`["home-relative", "service-socket"]` and include the packet's single
`miri_evidence_mode`. Include the exact route bytes in the payload
manifest and freeze the twelve selected manifests in the packet's index.
Generate fresh manifests and separate protected custody using the catalog
for each packet. The runner requires no shape files in
`qualification-only` mode. It requires the controller's reviewed frozen
shape file for each selected target and selector in
`earlier-stop-measurement` mode. Copy the original freeze output bytes to
`miri-shapes/<selector>/<target>.json` and bind them in the payload manifest.

The runner preserves the primary diagnostic's receiver UTC stamp and byte
offset, the named test's preceding emission, the actual diagnostic lines,
and the invocation's process status. A downstream prerequisite stop leaves
the attempted path null. Its `observed_utc_source` points to the original
diagnostic's `/observed_utc`. A returning operation remains available for
independent reach evaluation in either mode.

After collecting the qualification receipt, use
`python3 miri_freeze.py ARCHIVE INPUTS OUTPUT` to write the qualification
and per-identity shapes. The inputs are `archive_manifest`, `run_receipt`,
`recorded_utc` and `recorded_utc_source`. The freeze requires three distinct
bound phase receipts with matching diagnostics and provenance for an
identity. The measurement packet references the finished freeze and each
selection-review lane explicitly approves its full digest.

### Offline SI-L collection

Run `python3 miri_collect.py ARCHIVE INPUTS OUTPUT` with the reviewed branch
code and the archived evidence. `OUTPUT` is a new archive-relative directory.
`INPUTS` is a JSON object with `run_api`, `jobs_pages`, `workflow_at_head`,
`access_paths_at_head`, `dispatch_receipt`, `selection_review`,
`frozen_manifest`, `method` and `trials`. Archive references have `path`,
`member`, `locator` and `sha256`. `jobs_pages` lists every attempt-specific
API page. `access_paths_at_head` points to the exact table lines. The
controller supplies its dispatch and selection review references, or null
when those records are unavailable.

Each `trials` entry identifies `target`, `selector` and `phase`. For an
emission, supply `selection`, `selected_manifest`, `checkout_log`,
`trial_log` and `hosted`. The log references cite individual lines of the
same archived measurement step. `hosted` cites the independent job binding
used by `miri_compare.py`, including the verified primary checkout SHA,
tree and parents. Supply `failure_log` with `checkout_log` for a bound
failure. For intake, supply each phase's `expected` custody-selection
record and the deciding entry's `approval`, `custody_opening` and
`custody_closing`. The output receipt references each standalone
observation and intake comparison by its raw file digest. Missing evidence
remains pending. `reviewed_route` cites the exact route file when a dispatch
packet is available. For the held route, `archive_manifest` is the
independently pinned input archive manifest. Set `ci_equivalence` to cite
`equivalent-revisions-r4.json` at `/equivalent_revisions/3` for the current
event base. Use the SHA-256 of the whole registry file in the reference.

Preserve the contents of each runner evidence artifact at the embedded
archive-relative paths. `runner_original` cites the original `miri_trial`
JSON when available. For each evidenced deciding job, `held_checkout`
supplies the original `event_payload`, the verified primary `checkout_log`
line range and the original `driver_checkout` record. To write
`held-run-evidence.json` with the run receipt, also supply `held_run_evidence`
with `dispatch_log_entry`, `settings`, `clock`, `workflow_run_pages`,
`latest_run`, `later_attempts`, `authorization`, `fresh_pending` and
`deployment_review`. Use `python3 miri_held.py ARCHIVE COMMENT_REF OUTPUT`
at authorization readback to preserve its timestamp and original response
binding. The controller supplies the dispatch, release and settings
sources and the original API request and pagination evidence.
