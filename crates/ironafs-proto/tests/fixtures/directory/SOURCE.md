<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Directory fixture provenance

These are complete 2,048-octet pages from anonymous reads in the
synthetic observation lab. The fileserver ran from a released Debian
package. The fixture comments locate the reads in the published
observation record. The hexadecimal bodies retain the received octets.
See [directory format §12.1, B3](../../../../../docs/specs/directory-format.md#121-observed-behaviour)
for the venue and evidence.

The two like-named fuzz seeds preserve those pages after a synthetic
12-octet file id used by the fuzz harness. The other fuzz seeds and the
test builder's pages, names and identifiers are IronAFS's own.

`model-root.hex` and `model-many.hex` are the synthetic root and 768-name
directory produced by the lab model's `mount_tree` and directory builder.
The combined mount model uses the same directory bytes and file identities.
