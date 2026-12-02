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
2. For A1 put the selected manifests under
   `selected/<runner-label>/<context>/` in this directory. The workflow uses
   the default PR checkout, with credentials persistence off, and a second
   read-only checkout of the pinned public base at 1212656. It produces one observation
   for each named handling body. Retain the actual job and checkout identity
   with the output. Batch the inputs per run so each job fits its deadline.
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

The Miri subcase remains open. Its default interpreter isolation changes
host file and environment access, and this fixture's native child observer
cannot supply the same in-interpreter operations. Keep that subcase
`MISSING` unless a reviewed in-context observation is available. Native
results apply to their recorded contexts.
