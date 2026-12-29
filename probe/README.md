<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue 632 FUSE readiness probe

Run only on disposable, dedicated hosted Linux VMs approved by the
controller. Use Ubuntu 24.04 and 26.04, each on x86-64 and Arm64. Each
runner needs Python 3.11 or later, mount namespace privileges, working
`/dev/fuse` and no other FUSE connections. Keep the probe outside the PR.

On each VM, create the root-owned marker and collect the probe's JSON lines.

```sh
printf 'ironafs-632 disposable runner\n' |
  sudo install -m 600 /dev/stdin /run/ironafs-632-throwaway
sudo timeout -k 5s 15m python3 probe.py > fuse-readiness.jsonl
sudo rm /run/ironafs-632-throwaway
```

Each worker enters a private mount namespace before mounting. A case
uses a fresh read-only filesystem and keeps the same device descriptor
open through its observation. All substantive polls use the requested
device mode. Diagnostic reads temporarily use nonblocking mode even in
the blocking cases. Every main result gives elapsed awake time, masks
and named bits by role, and whether the intended moment was corroborated.
Python's `poll` reports descriptor-mask pairs. The output reports their
length rather than a raw C return code.

- Idle is bracketed by empty nonblocking reads after INIT with no client.
- Pending is corroborated by the one matching, unanswered LOOKUP.
- Withdrawal needs a pre-kill readable report, the client's SIGKILL
  exit, the outstanding count dropping to zero, and an empty device
  read. No request is read between that report and the kill.
- Unmount uses an ordinary unmount while retaining the device descriptor.
  The probe answers a DESTROY frame if it sees one during teardown.
  Abort writes to the isolated connection's candidate control endpoint.
  Both require a successful action and a subsequent terminal read to
  corroborate the connection end. The poll observation is between them.
- The UDP and pipe controls are primed before the snapshot and remain
  unread. Each moment is measured alone, with each control separately,
  and with both together.

The minimal frames use the registered layouts in E70/E71 and INIT and
LOOKUP from E73. Mount options are from E72. The control mount and its
`waiting` and `abort` entries are tried as measurement hypotheses. The
worker checks for a sole fresh connection and cross-checks those controls
with device I/O and the lookup process.

Preserve all 40 result lines and the runner metadata, including failures.
A missed state or a failed control gives exit 1. Guard or invocation
failure gives exit 2. An exit zero still requires review of the masks and
timing on each runner. Bring missing states and unexpected results to
the owner. Discard the VM after collection.

If a runner has another FUSE connection, the matrix stops with one
refusal record. Use a fresh VM for that lane. An unreadable OS release
file is recorded in the metadata, and the matrix still runs.

For the hosted run, put the two Python files in `probe/` and copy
`hosted.yml` to `.github/workflows/hosted.yml` on the dedicated
`measure-632-hosted` branch. The job uploads unit-test output, JSONL
and probe diagnostics from each lane even if a step fails. The artifact
pin comes from the repository's Stage A workflow fixtures.

Pure tests use `python3 -B -m unittest discover -s . -v`.
