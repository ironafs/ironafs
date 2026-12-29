<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Anonymous read fixtures

The volume location and file-service frames come from the stock client's
anonymous lab calls in windows 001, 002 and 004. The peer ran the Debian
1.8.16.1-1 package as recorded by the lab. See the observations and venue
in [VL and file-service reads, 12.1](../../../../docs/specs/vl-fs-read.md#121-observed-behaviour).

The published reductions use synthetic volume names, UUIDs, an IPv4 address
and file contents. They replace the status and volume times while preserving
the observed difference between the status time words. Each hex file holds
the complete reduced body. The fuzz seeds contain the same reply octets.

| Fixture | Observation |
|---|---|
| 8- and 9-octet lookup requests | L2 |
| Two-site, three-site and writable-only volume entries | L3 |
| Address request and single-address reply | L4 |
| Status request and directory status reply | L5–L7 |
| Whole-object request and 10- and 11-octet link-shaped replies | L10 |
| File request and 40-octet file reply | L10 |

The historical whole-object request is a framing vector for the directory
request form. The current profile asks for 262,144 octets when fetching a
link.


The inline bulk request and reply are independent reductions of the successful
layout in L9. Their file ids and all variable words are made up. The refused
forms in the tests do not describe a server's error layout.
