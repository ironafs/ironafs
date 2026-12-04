<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Ubuntu 26.04 stock Slurm issue-brief review

Class S. The proposed R4/M2h issue is a Stage B child of #275 in M2b.
The exact issue body SHA-256 is
`68f51a857e89ee36cf9ae9eef64af25ecf261a543d2c78d33bbebd2915713cd3`.
Its labels are `class:S`, `type:research`, `area:os` and `p2`, with
an empty blocker list. Its stock procedure starts from the corrected
#314 revision and uses its own never-merged experiment branch.
[Accepted plan](https://github.com/ironafs/ironafs/blob/9246220158fe21fade1b589b52205778a965d4db/docs/research/2026-12-03-per-account-identities-experiment-plan.md#47-one-min2-procedure)
· [Corrected Ubuntu 24.04 results](https://github.com/ironafs/ironafs/issues/314#issuecomment-7404781947)

## Review, 2026-12-04 Pacific

| Seat | Served variant | Verdict | Receipt SHA-256 prefix |
| --- | --- | --- | --- |
| Full issue-brief review | GLM 5.4 High | PASS | `248095af761b` |
| Focused issue-brief review | Gemini 4 Carbon High | PASS | `8d59b9b59f29` |
| Additional focused review | DeepSeek Flash High | PASS | `8b0b8eb0f14c` |

Three completed review runs on one issue brief. No fix rounds. Acceptance
defects at pickup are pending the experiment's pickup. Each reviewer saw
the same exact issue body, governing excerpts and the scoped 24.04
control summary. The controller verified each completed verdict's
served model, variant or effort, packet digest, check code and end
marker. Reviewer scope covered the brief. The controller verified live
tracker fields and source pins.

Both focused reviewers checked the actual supplier fields, case controls
and timeout override handling. The full review checked the approved R4
scope and how the prerequisite and result evidence is bounded. The
brief keeps observer readings, independent administrator ground truth
and later mounted or served results distinct.

The Ubuntu archive files for the arm64 Slurm candidate matched the
published package index. The package manual documents `PrologTimeout`
and `EpilogTimeout` as per-hook overrides of `PrologEpilogTimeout`.
Canonical's AArch64 image matched its signed release checksum.
Booted venue qualification and measurements remain pending.
[Ubuntu package index](https://ports.ubuntu.com/ubuntu-ports/dists/resolute/universe/binary-arm64/Packages.xz)
· [Ubuntu release images](https://cloud-images.ubuntu.com/releases/resolute/release/)

Written by codex:gpt-6 for the maintainer.
