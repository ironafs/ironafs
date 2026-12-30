<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The first read-only mount

The model mount uses servers inside the serving process. The test
fixture runs it in isolation with test accounts, on a machine with no
ordinary users or real data. The contents it shows are unauthenticated.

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
time. Time spent asleep does not count against the helper, and it cannot act
while the process is stopped. An interrupt is
read and ignored after the request in progress has finished.
The lab mode also has a separate process cutoff under the lab limits.


## Real-server lab mode

Run only in the isolated Linux lab with synthetic data, reviewed evidence on
the exact revision, an independently timed network cut, and the owner's
approval for the run. See the [lab limits](specs/first-read-only-mount.md#511-where-it-may-run).

From the fixture's private mount namespace, use an existing mount point and
supply the outer mount namespace and the serving account's nonzero UID and GID.

```text
ironafs-rx-mount mount-lab MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID CELL VOLUME [SECOND-VOLUME] LOCATION-IP:PORT FILE-IP:PORT
```

Use a base read/write volume name and two individual IPv4 endpoints with
nonzero ports. The serving child binds one IPv4 socket on callback port 7001.
It can answer eligible fileserver callbacks while idle.
Standard error identifies the real endpoints and warns that the contents are
unauthenticated. The sending mark is 90 seconds after the parent starts its
boot-clock budget. The run's outer limit is 120 seconds, including detach.
A cutoff is a failed run.

For the two-volume lab case, give the second volume name before the endpoints.

```text
ironafs-rx-mount mount-lab MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID CELL ROOT-VOLUME SECOND-VOLUME LOCATION-IP:PORT FILE-IP:PORT
```

Both names must identify distinct read/write volumes in the same cell on the
fixed fileserver. The first is the mount's root. A kind-3 entry without execute
bits can cross to either volume with `%name.` using the exact configured
name. The `#name.` form is refused. A crossing appears as a directory on the
same Linux device, so `find -xdev` crosses it. `..` leads back through the
entrance used. Each server-backed request through an entrance checks its
whole chain again. A deep path can time out within the same 20-second
deadline. The lab cutoff applies at every depth.
