<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #632 evidence: readiness of the FUSE device

**EXECUTED** in [hosted run 52500872496](https://github.com/ironafs/ironafs/actions/runs/52500872496)
on `measure-632-hosted` at `e0f8d7fbd3453041607a9d87a2772186608f7bf9`.
The [probe](probe.py) asked for read readiness while the device was quiet,
had a request pending, had a request withdrawn after a readable report,
or had its connection ended by unmount or abort. It tried both device
modes, with the device alone, with readable UDP, with a readable pipe,
and with both. The diagnostic read used nonblocking mode in both cases.

A row counts as reached after all case and companion checks pass.
Quiet requires empty reads around the poll. Pending requires a matching
LOOKUP and confirmation that its reply reached the caller. Withdrawal
requires earlier readability, the caller's kill and exit, the outstanding
count falling to zero and an empty read. An end requires the action to
succeed and the next diagnostic read to show a terminal result. The
UDP and pipe controls must report readable when included.

| Hosted runner and raw JSONL | Kernel | Reached | Exit |
|---|---|---:|---:|
| [Ubuntu 24.04.5 x86-64](hosted-results/fuse-readiness-ubuntu-24.04/fuse-readiness.jsonl) | `7.0.0-1020-azure` | 40/40 | 0 |
| [Ubuntu 24.04.5 Arm64](hosted-results/fuse-readiness-ubuntu-24.04-arm/fuse-readiness.jsonl) | `7.0.0-1020-azure` | 40/40 | 0 |
| [Ubuntu 26.04.1 x86-64](hosted-results/fuse-readiness-ubuntu-26.04/fuse-readiness.jsonl) | `7.0.0-1024-azure` | 40/40 | 0 |
| [Ubuntu 26.04.1 Arm64](hosted-results/fuse-readiness-ubuntu-26.04-arm/fuse-readiness.jsonl) | `7.0.0-1024-azure` | 40/40 | 0 |

Each row below groups 16 cases. All included UDP and pipe companions
reported `POLLIN` (mask 1).

| Moment | Device mode at poll | Device mask | Diagnostic read | Device alone (ms) | Mixed max (ms) |
|---|---|---|---|---:|---:|
| Quiet | blocking | 0 | `EAGAIN` | 25.075–25.087 | 0.003 |
| Quiet | nonblocking | 0 | `EAGAIN` | 25.067–25.090 | 0.003 |
| Pending | blocking | 1 (`POLLIN`) | request | 0.006–0.010 | 0.009 |
| Pending | nonblocking | 1 (`POLLIN`) | request | 0.006–0.010 | 0.008 |
| Withdrawn | blocking | 0 | `EAGAIN` | 25.059–25.088 | 0.005 |
| Withdrawn | nonblocking | 0 | `EAGAIN` | 25.063–25.071 | 0.005 |
| Unmounted | blocking | 8 (`POLLERR`) | `ENODEV` | 0.008–0.013 | 0.006 |
| Unmounted | nonblocking | 8 (`POLLERR`) | `ENODEV` | 0.005–0.035 | 0.006 |
| Aborted | blocking | 8 (`POLLERR`) | `ENODEV` | 0.006–0.011 | 0.003 |
| Aborted | nonblocking | 8 (`POLLERR`) | `ENODEV` | 0.005–0.011 | 0.003 |

The four transcripts retain all 160 reached cases (56,922 bytes).
Run [the reducer](reduce632.py) with `python3 -B reduce632.py hosted-results`
from this directory. [Unit tests](test_probe.py) exercise the probe's
pure and mocked parts without mounting.

The issue says that the probe is never merged. Keeping its text here departs
from that, and the owner accepts it with the merge. The branch
`measure-632-hosted` with its workflow, the only thing that runs it, stays
unmerged. The script and its tests are kept here as evidence, so that the
measurement can be checked and repeated. No crate, workflow or check of the
repository runs them, and they add no Rust binding.

**Limits.** These are two Azure builds of one kernel line, with 25 ms
requested polls and no server load. The site's own wakes, timeout and
quiet-idle cost are in [its record](../../2026-12-29-632-mount-wait-site.md),
not here. The service-loop issue still owes proof of the actual device opener's nonblocking flag.
