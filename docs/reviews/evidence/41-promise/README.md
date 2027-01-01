<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Reduced promise evidence

The closed lab recorded these facts on 2026-12-31 UTC with synthetic
objects and the standard Linux client. `client`, `srv1` and `srv2` are
labels for the client, location host and fileserver. Times use the
location host's boot clock, relative to recording start. Each table's
Clock facts supply the wall-to-boot offsets and uncertainty.

| Fileserver release | Control and scope | Forward step |
|---|---|---|
| 1.8.16.1-1 | [new-base.txt](new-base.txt) | [new-fwd.txt](new-fwd.txt) |
| 1.8.13.2-1 | [old-base.txt](old-base.txt) | [old-fwd.txt](old-fwd.txt) |

Grants gives the request offset, requested length, returned length and
status length in octets. `whole=yes` marks a fetch from offset zero
that returned the full length in its status. A dash marks a field
that does not apply. The five columns were added after the readings,
using the same recordings. No reading or row position changed.

The four run IDs were removed. Object and volume names and FIDs refer
to synthetic data.
The [reading rule](RULE.md) includes the post-recording type 13 passage.
The [lab record](../../2026-12-31-41-promise-measurement.md) gives the
readings and their limits.

Written by codex:gpt-6.2-sol.
