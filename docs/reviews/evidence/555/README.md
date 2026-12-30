<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #555 evidence: finite model of binding end

[model555.py](model555.py) checks the [first mount's F98 model and parent
cases](../../../specs/first-read-only-mount.md#105-acceptance-cases) and the
[VFS closing properties](../../../specs/vfs-contract.md#105-acceptance-cases).
It explores claim, close, device entry, abort, late return, purge and
revocation. It distinguishes an owed purge awaiting acknowledgement from
a case with no purge owed. The mount cases cover stop, early or late
child exit, the mark or a clock fault, and kill request and effect.

**EXECUTED.** From the repository root, run
`python3 -B docs/reviews/evidence/555/model555.py`. Exit 0 covered 3,040 mount
states and 24,840 FUSE states. All 32 planted faults failed their intended
assertions.

The model uses only the Python standard library. It makes no kernel calls
to mount or detach, and gives no evidence about syscall flags, timing,
actual bytes delivered, or reaping. F98's kernel probes and Q1–Q3 owe that
evidence. Daemon wait and empty-wait-set behaviour remain in seams Q20.
See the [review record](../../2026-12-29-555-binding-end.md).
