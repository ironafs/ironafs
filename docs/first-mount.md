<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The first read-only mount

This lab program uses model servers inside the serving process. It cannot
reach a real AFS cell. The test fixture runs it in isolation, with test
accounts, on a machine with no ordinary users or real data. The contents it
shows are unauthenticated.

The server does not supply access or change times. When a reply has either
field, it holds the modification time instead. STATX marks both times as
absent, but a program can print the values anyway. `ls -lu` and `ls -lc`
can therefore show the modification time. A backup that looks for a new
change time can miss a change of owner or mode. If the server reports a
directory change during a listing, the next page fails with `ESTALE`.

One request runs at a time. Each operation served by the client gets a
20-second deadline on the boot clock from receipt, including time spent
asleep. If three requests are ahead of yours, it may wait through four such
deadlines, plus the work between calls. The helper ends the serving process
if startup through INIT, one request, or shutdown takes 30 seconds of running
time. Time spent asleep does not count against the helper. An interrupt is
read and ignored after the request in progress has finished.
