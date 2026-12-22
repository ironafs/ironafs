<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #269 and #356 evidence

## #356 macOS host measurement

[Public transcript](measure-356.txt) records 599 events from the
[probe](measure-356.sh) at revision `6a7c1e83`, run on macOS 27.2.1 build
26B131 arm64 on 2026-12-08 using `--local-directory`. The publication scan
set byte and length fields to null in records holding redacted values. The
home spelling is `/Users/<RUN-ACCOUNT>`. `<ACCOUNT-OR-GROUP>`, `<HOSTNAME>`
and `<UUID>` can each represent several different values. Re-running the
probe requires a fresh publication review and a privacy scan of its output.

Public SHA-256 digests:

    e006d554f1e1218c61c09c5e121dcbcf448ab4bf97f9864707a347af442e0ddd  measure-356.txt
    6a7c1e83c23ce649f70753a861a4e51470b8e1e7981bdc66a79044eaa116b9a1  measure-356.sh

## #269 macOS host baseline

[Public baseline transcript](macos-baseline.txt) and
[baseline probe](macos-baseline-probe.sh) were first archived at
`718688af` on branch `m2a-269-cell-trust`. The output was written on
macOS 27.2.1 build 26B131 arm64 at `2026-12-07T08:28:50Z` with empty
standard error. The exact invocation
and exit status were not recorded. The probe's usage text retains its
earlier filename. Its output needs a separate privacy review before
publication, including sanitization of numeric user and ACL identities.

Account and group UUIDs other than the public everyone group are shown as
`<UUID-n>` and the run UID as `<RUN-UID>`. The existing `<user>`, `<home>`
and `<fixture>` placeholders are retained.

Public SHA-256 digests:

    8d419c58ae3f0e69cc2858df6f1373cc7af551db69e0ef8b261db8fa379f3e36  macos-baseline.txt
    4e0dd6afb190906281afdd196c7d2a4049ec1560e7738f7bba861cc432579db9  macos-baseline-probe.sh

## Source inspected by ADR 0009

These byte-identical snapshots from `e05a7225` on branch
`m2a-269-cell-trust` preserve the line references used in decision 5.
They are review evidence stored as text.

| Snapshot | Original source path |
|---|---|
| [host.rs](e05a7225/host.rs.txt) | `crates/xtask/src/cell/measurement/host.rs` |
| [host_tools.rs](e05a7225/host_tools.rs.txt) | `crates/xtask/src/cell/measurement/host_tools.rs` |
| [runtime.rs](e05a7225/runtime.rs.txt) | `crates/xtask/src/cell/runtime.rs` |

## Bring-up measurement of the test cell

The [test cell specification](../../../specs/test-cell.md) cites these
entries as "step N" and "first run, step N". Both runs were made on
2026-12-22 (UTC), each on a new virtual machine with no other use that was
deleted afterwards: Ubuntu 24.04.5 x86_64, 2 CPUs, 4 GB of memory, Docker
29.1.3 from Ubuntu's own package. The servers were Debian's OpenAFS
1.8.13.2-1 packages, installed by the installer on `main` from the full
package list, in containers on a network with no route out. The cell was
synthetic, with no key and no real client. No traffic was captured.

| | First run | Corrected run |
|---|---|---|
| Harness commit, never merged | `57443038` | `b92611d3` |
| Order of start | All servers together | The database servers, a wait until both were ready, then the file servers |
| Set-ups | Default privileges; the same with an attempted random-key installation; seccomp off; `--privileged` | Default privileges; seccomp off; `--privileged`; no key in any |
| Entries here | [first run](cell-bring-up-first-run.txt) | [corrected run](cell-bring-up.txt) |
| SHA-256 of the complete record | `3effe961ddb0698050820d2b791b3e596865a779c946e814c6a15302726d3ad8` | `015751342a25651bcbe1619e09815401567709e7d0978642007be0c025677428` |

What the corrected run showed, once on one machine:

- The installer finished. The committed image held the base image's 78
  packages and the 49 pinned ones, all `install ok installed` (steps 37 and
  47).
- The builder stopped, its commit printed one image id, and the image
  started by that id (steps 40 to 45).
- With default privileges and no key, all four servers answered with their
  version (steps 71 to 87). The two wider set-ups gave the same answers.
- Both databases were ready after 4.3 seconds. `vos listaddrs` then showed
  the fileserver at the first try in all three set-ups (steps 89, 157 and
  225).
- The database and the fileserver both listed a volume made in the run. A
  volume never made gave `VLDB: no such entry` and exit 255 (steps 90 to
  93).
- A stopped fileserver gave no answer within 20 seconds (step 111).
- Nothing labelled with the run remained (steps 265 to 267).

What the first run adds: `vos listaddrs` printed nothing and exited with 0
in all four set-ups, both times it was asked. The random key was never
installed: the command that adds it ended with exit 1 in both containers
(steps 131 and 132), its output was withheld because it handles a key, and
no key file was there afterwards (steps 133 and 134). So a server with a
key was not measured.

**What is left out.** The complete records are kept privately; the second
is 61 MB, nearly all of it the Debian package index. Left out are the
installer's own steps, the address and routing entries, the second round's
other answers, the later set-ups' repeats, and the servers' logs. From the
logs the specification uses one fact (first run, step 102). At its start
the fileserver logged that registering its address failed with code 5376
and would be retried periodically, and that a lookup at the protection
server failed with the same code and would be tried again in 30 seconds;
it attached its volumes 30 seconds later. No such failure is in the
corrected run's logs. The entries here are otherwise whole. A script copied
them and replaced one value, the machine's boot id.

**Not measured:** a server with a key, arm64, Ubuntu 26.04, hosted runners,
Podman or another Docker version, and servers on a machine that has a
default route, which the harness removed first.

Public SHA-256 digests:

    2485272d51b2e158449b211125b6f99fc7a0811a46eb43ab8797b87a0d71fad2  cell-bring-up.txt
    264978bdcb3ac6794e9e211398348a0186071a8642fa7c6d371803ad2b5e849e  cell-bring-up-first-run.txt

## Install isolation, measured earlier for #269

The test cell does not isolate the install from the network and does not
rely on these runs. They are recorded for #463, whose isolation mechanism
they concern. Each ran on GitHub's hosted Ubuntu 24.04 and 26.04 runners,
x86_64 and arm64, at source revision `67a11eb7`. The job logs and their
digests are on the branch `m2a-269-cell-trust`.

| Run | Harness | Result |
|---|---|---|
| [47715025740](https://github.com/ironafs/ironafs/actions/runs/47715025740) | `61a9e735` | `decision=qualify` on all four |
| [47742796599](https://github.com/ironafs/ironafs/actions/runs/47742796599) | `d4bcc76a` | `decision=qualify` and `frame=verified` on all four |

Podman, a lasting guest and other engine modes are MISSING.
