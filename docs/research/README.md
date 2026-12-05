<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Research notes

The research that IronAFS's decisions rest on. Each note is dated, cites its
sources, and marks how each claim is known:

- **EXECUTED:** run, with the revision, the machine, the date and the result;
- **INSPECTED:** read in a cited primary source (documentation,
  specifications, release notes, licence texts);
- **RELAYED:** read only in a secondary source, such as a forum post, an
  issue on a third-party tracker or a mailing-list post;
- **MEASURED:** measured outside IronAFS's code by the maintainer, on
  disposable machines, with the
  conditions and date stated (and, for a note's own measurements, steps to
  repeat them); evidence for design, not proof that IronAFS works;
- **INFERRED:** a design conclusion drawn from labelled facts;
- **NOT VERIFIED:** stated, but not checked.

A note is re-checked by a second model family before a decision rests on it
(the `phase-lifecycle` skill).

**ADR 0001's don't-copy rule applies, with ADR 0007.** Public
specifications, documentation and observed behaviour are valid inputs for
IronAFS code. Anything a note learned by reading another AFS
implementation's source is marked "(from source)" and is background only,
never an input for writing IronAFS code. No note reads the Linux kernel's
FUSE implementation or libfuse's implementation files, or names their
files, functions or internal identifiers. A FUSE question the published
interface leaves open is measured, or recorded as an open question that
names the measurement that would settle it (ADR 0007).

## Notes

| Note | What it covers |
|---|---|
| [2026-12-03-stock-slurm-r4-ubuntu-24-04](2026-12-03-stock-slurm-r4-ubuntu-24-04.md) | Stock Slurm job grouping, hook placement and lifecycle on one Ubuntu 24.04 all-jobs profile (#314) |
| [2026-12-05-stock-slurm-r4-ubuntu-26-04](2026-12-05-stock-slurm-r4-ubuntu-26-04.md) | Stock Slurm job grouping, hook placement, and lifecycle on the companion Ubuntu 26.04 all-jobs profile (#315) |
| [2026-11-18-driverless-afs-clients](2026-11-18-driverless-afs-clients.md) | Why a client without kernel code is possible now; the macOS, Linux and Windows options; licences of the existing implementations; protocol documentation |
| [2026-11-18-project-layout-and-tests](2026-11-18-project-layout-and-tests.md) | Workspace and module layout, unit and integration test placement, fuzzing layout, checked against primary sources |
| [2026-11-18-platform-support](2026-11-18-platform-support.md) | Support floors for Linux (including RHEL 7), macOS and Windows, and a proposed support matrix |
| [2026-11-18-licence-options](2026-11-18-licence-options.md) | Licence options against the project's goals, compatibility, distribution, contribution models and precedents |
| [2026-11-19-macos-options](2026-11-19-macos-options.md) | macOS options using only what Apple ships: FSKit by version, File Provider, loopback NFSv3 and NFSv4, SMB and WebDAV; a comparison, a recommendation per macOS version and the acceptance cases |
| [2026-11-19-windows-cloud-files](2026-11-19-windows-cloud-files.md) | Cloud Files against ProjFS for an AFS client on Windows: caller identity, per-user access, hydration, writing, failure modes and open problems |
| [2026-11-19-windows-unc-without-a-driver](2026-11-19-windows-unc-without-a-driver.md) | A `\\afs` UNC path on Windows with no driver: why port 445 is the constraint, the candidates, and route 3 (Windows' port proxy beside its own SMB server) measured on Windows 10 22H2, 11 24H2 and 11 26H2 |
| [2026-11-20-kernel-code-and-user-space](2026-11-20-kernel-code-and-user-space.md) | The cost of shipping kernel code on Windows, macOS and Linux, how kernel and user-space file systems fail, and what is published about FUSE and FSKit speed |
| [2026-11-28-baton-replay-spike](2026-11-28-baton-replay-spike.md) | A spike, shipping nothing: a two-task baton scheduler with a seeded choice, a planted lost-update schedule giving the same trace bytes in two processes, and a narrow replay command (seams and scheduling, section 13, Q11, which stays open) |
| [2026-11-30-per-account-identities](2026-11-30-per-account-identities.md) | Separate AFS identities within one local account on Linux, without kernel code: PAGs in the clients in wide use, the Linux mechanisms that could tell processes of one account apart, login and batch integration, other filesystems with per-user credentials, deployment, and macOS (#276) |
| [2026-11-30-per-account-identities-criteria](2026-11-30-per-account-identities-criteria.md) | The decision criteria for that question: criteria from #275's properties, the Firm-decision trace and component inventory, the rules an experiment must keep, and what D needs. The experiment plan is a separate document, written against these criteria (#276) |
| [2026-12-03-per-account-identities-experiment-plan](2026-12-03-per-account-identities-experiment-plan.md) | Deciding observations and served arms, their review and approval gates, and the independent closure rules for Stage B (#276) |

**#276 status.** The owner accepted the criteria at `fe4eb49ae0db` and the plan at SHA-256 `876c06b328ec4e2717c52bfec76bfc64f5bffb7ea4838908fcabf7a94f0346ad`. The criteria's opening draft label records its pre-acceptance status. The criteria take effect when Stage A closes under #275. [Criteria acceptance](https://github.com/ironafs/ironafs/issues/276#issuecomment-7380774803) · [Plan acceptance](https://github.com/ironafs/ironafs/issues/276#issuecomment-7401707911)

For Stage B, use the accepted plan's §3 when identifying a working mount supplier. The criteria's row 15 observations in IC16.5 and OP-11 date from before #195. Its landed typed wrapper now supplies arms within that interface. Mounted briefs cite the actual working supplier and their own applicable approvals. [#195](https://github.com/ironafs/ironafs/pull/195)

The exclusions recorded in the plan's §1 apply across the ten #275 F24 result rows. IC16.13 assigns K4, K1-kr as a lookup, and K1-gl no experiment rows or arms. [OP-17 review and evidence](../reviews/2026-12-03-276-op17-verification.md)
