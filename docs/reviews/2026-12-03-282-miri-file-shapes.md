<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Stage A Miri qualification: file diagnostic shapes

## Qualification evidence

Draft PR #311, [run 47241335184](https://github.com/ironafs/ironafs/actions/runs/47241335184),
attempt 1, completed all 30 jobs at
`37d45f2455f496ef9ea60c1dec8d41330a31671c` against the pinned base
`121265617d2ab9ff4247c4301160169f836f089c`. The checked merge was
`f1f56f8ee74177d8a4cf1449323702521bdd9073`, with ordered parents
of the pinned base followed by the qualification head.

The controller joined the logs to the independent job and runner-image
receipts, exact checkout, saved selection manifest and phase custody,
reconstructed test-only source snapshots and per-phase payload digests.
The offline comparison retained 18 file qualification candidates and
12 completed variable observations. Each of the three phases agreed
on the file diagnostic shape for each selector and target. The stable
summary SHA-256 was
`d593c70f123d875454bb904ab9b61930055359472d643e4798748c7f37d2cdea`.

The six selector and target shape files each have SHA-256
`0326e5bea48cea81c80e3b03575ee8a66d6b2bb6d2c302b6d0d1178c6f1ce2ce`.
They retain the exact diagnostic, standard-library and fixture frames,
source call-site start and abort terminal. Each file keeps the scope
that its own three phase receipts supplied.

## Toolchain

All hosted receipts carried the same installed Rustup manifest digest,
`1dd0222368835b5633b23c46cc14b4f194dc93f1bb6997daa76d5cc547227dc4`.
An independent local installation of the pinned nightly has the same
installed manifest bytes. The upstream raw
[Rust nightly manifest](https://static.rust-lang.org/dist/2026-11-01/channel-rust-nightly.toml)
matches its [published checksum](https://static.rust-lang.org/dist/2026-11-01/channel-rust-nightly.toml.sha256),
`db0a946b5b05360f2c75a74ee585dc512c29a017a4f9efaf882892aa7a546dd3`.
The raw distribution and installed representations have different
digests. Their release date, manifest version, and versions, artifact
URLs and artifact hashes of the pinned Cargo, rustc, Miri, Rust standard
library and Rust source components agree. Offline comparison of the
next hosted run must require the approved installed digest.
The version-output digests in all 30 receipts also match the pinned
Miri version and the pinned compiler's verbose version with the Linux
x86-64 host field.

## Review and next measurement

GLM 5.4 max passed the review of
`37d45f2455f496ef9ea60c1dec8d41330a31671c..eb9c16899cfba56a372054af770a2df508927834`
with zero findings. The review confirmed all eight changed files and
the shape packet digest
`fcec3decc20551702a38b02fe12e9b62f28a9957803e918f3a21162d35f0af9f`.
It was a read-only review. The controller separately checked the
published and installed aarch64 Linux standard-library artifact metadata,
which also match. The controller verified on a disposable checkout that
a selected variable reaches and rejects a misplaced file diagnostic shape.

All 33 focused Python tests passed. The digest test permits the shape
directory to exist in its temporary replica, so it still verifies a
digest change with the frozen shapes present.

A disposable checkout with the six candidate files loaded each one
through the existing receiver. The 18 file payload digests changed
and the 12 variable payload digests stayed identical. The selected
manifests, probe code, workflows and ordinary CI settings are unchanged.

This is a qualification record. It does not award executed denial.
The subsequent file measurement must use the frozen shapes and
independently bound toolchain and job receipts. The absent variable
observations and the unsupported selectors remain MISSING for denial.

Written by codex:gpt-6.2-sol for the maintainer.
