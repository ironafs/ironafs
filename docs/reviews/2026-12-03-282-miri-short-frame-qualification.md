<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Stage A Miri qualification: short fixture frame names

## Observation and scope

Draft PR #311, run `47228089806` attempt 1, used head
`755f8d7d1c788f93d15ce676b4dc9b50324d97b3` and the pinned base
`121265617d2ab9ff4247c4301160169f836f089c`. Twelve variable jobs passed.
All eighteen file jobs, across three selectors, two targets and three
phases, reached the same isolation diagnostic rejection. The hosted
tracebacks locate the gate but do not include the captured diagnostic.

Local reproduction on macOS on December 3, 2026 used the pinned
`nightly-2026-11-01` and the exact baseline command with both Linux
targets. Both uninstrumented baselines passed. A synthetic omitted file
probe in a disposable archive at the pinned source base exited with the
expected isolation error, but its two fixture frames omitted the
`ironafs_os::` prefix. Both local transcripts failed at the same parser
gate. This is a local reproduction of the rejection, not a hosted receipt.

## Fix and evidence

Commit `e7c88c74fdd0dbe7d7b30ecc7408a216c95b3aba` accepts the two
exact fixture names, each bare or with the crate qualifier. It rejects
arbitrary crate qualifiers. The parser still checks the unique
call-site span, ordering, error, terminal and test identity, and retains
the displayed frame spelling for exact comparison to any approved shape.

The new test failed on the old code and passed with the change. It
checks qualification-only output, preservation of the short spelling,
exact frozen shape comparison and rejection of unrelated qualifiers.
All 33 focused Python tests and `cargo --locked xtask check` passed.
The original local transcripts from both Linux targets pass on replay
as qualification-only. Replacing either short frame with an unrelated
crate's name makes the captured transcript fail independently of the
other frame. The replay does not award a receipt. No shape file,
selected manifest, workflow or ordinary CI setting changes.

## Independent verification

DeepSeek Flash max passed code fix verification with zero findings.
GLM 5.4 max passed security fix verification with zero findings.
Both reviewed the two changed files at the candidate commit. The GLM
transcript's abbreviated candidate was resolved and checked against
the full commit ID. Neither lane executed the probes.

The result remains qualification only. A new hosted run must verify
whether the same correction covers the hosted file jobs. No file
observation is promoted by local evidence or by this review.

Written by codex:gpt-6.2-sol for the maintainer.
