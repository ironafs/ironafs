<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The root node of a binding (#67)

Class S. Part of [#67](https://github.com/ironafs/ironafs/issues/67). It changes [vfs-contract.md](../specs/vfs-contract.md) 5.4, point 6, 5.6, point 4, section 8 and Q12, and two comments of the trait `Core`.

## What was open

An open of a directory needs an earlier lookup of it by the same caller. A FUSE mount's root has no parent and no name, so nothing can look it up, and `ls` of a mount's root would always be refused. The contract left the root open, and let no core open a file or directory by node, the tests' scripted core included, so no layer could be tested with a listing.

## What is decided

- The root of a binding is held from attach to detach and needs no lookup before `open_directory`. Every other check stays, with the caller's own context. This holds for a root that is one node in every context; the other case stays in Q12.
- The tests' scripted core may open by node, because it checks and claims under one lock. `ironafs-client` may not until Q11 and Q12 are settled, as before.

No Firm line of ADR 0004 changes: C18, point 1, and C19, point 1, are kept, since rights and routing come from the caller's own context.

## Reviews

| Round | Seat | Commit | Verdict (blocker/major/minor) |
| --- | --- | --- | --- |
| 1 | MISSING | | |
