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

## Machine facts of the test cell

The [test cell specification](../../../specs/test-cell.md) rests its machine
check on platform facts. Q1 to Q5 were first measured on 2026-12-23
(UTC), on two new virtual machines with no other use that were deleted
afterwards: Ubuntu 24.04.5 x86_64, 2 CPUs, 4 GB of memory, Docker 29.1.3 and
Podman 4.9.3 from Ubuntu's own packages. The second machine served only Q5.
A script made the readings and wrote each result. It is not the program's own
check, which did not run then.

[Entries](cell-machine-facts.txt). The complete record is kept privately; its
SHA-256 is `95efa7782822f7d45fa60e7db7a0b5c615bca1976cffd1ce79665a46b7332bfb`.
Left out are the set-up and the checks of the two machines. The first two
values are the boot id and time that the script saved before the restart.

- **Q1:** the boot id and the boot time both changed over one restart, and a
  file under `/run` was gone. The script checked that file and stopped the
  answer if it was still there; the entries show the ids and times.
- **Q2:** a Docker container had `/.dockerenv` and no `/run/.containerenv`,
  a Podman container the reverse, and the host neither.
- **Q3:** the file belonged to root with mode 444. Two other users opened it
  for reading. While one held the lock, the other was refused (73); after it
  ended, the other took it (0). Both orders gave the same.
- **Q4:** Docker printed the version, a blank and an empty platform name. Its
  components were `Engine`, `containerd`, `runc` and `docker-init`, in that
  order. For Podman, a command named `docker` that runs Podman's own client
  was used: each call that asked for the platform or the components ended
  with exit 125, the first of them after it had printed the version. Check
  6's code expected the platform name `Docker Engine - Community` at the
  time and would have refused this Docker.
- **Q5:** a container on the second machine showed that machine's boot id,
  which was not the first machine's. The question and the answer were carried
  by hand between two logins. No remote engine connection was used.

Also seen: for a container without our label, the engine prints `<no value>`
where the label's value would stand, not an empty text.

**Not measured in this run:** the one call that check 6 now makes (Q6), on
any engine; what the engine answers about the id of an object that was
removed (Q7); the program's own checks; `cell pin` and `cell smoke`; a Docker
client on Podman's socket; Docker's own packages; a connection to a remote
engine; arm64, Ubuntu 26.04 and hosted runners. The second measurement, below,
adds Q6, Q7, the Docker client on Podman's socket, and one run of `cell pin`
with the program's own checks. The script expected an empty text for the
unlabelled container, so it stopped after the three label readings, before
the part that asks about removed objects. The later runs were not started,
because the name that the code expected in Q4 was not there.

Public SHA-256 digest:

    28e5a727dfb04371697afea13f5711e1a40d821d7b3f7aa90ed5e9d6e2e67b13  cell-machine-facts.txt

### Second measurement

Made later on the same day, after check 6 had changed, on two more new
machines of the same kind with the same packages, deleted afterwards. The
program was built at commit `c56ab950`, a branch that also holds `cell
smoke`. `cell pin` and `cell smoke` share one machine check.
[Entries](cell-machine-facts-2.txt). The complete record is kept privately;
its SHA-256 is
`77ccdd1c21dc3bd5ee4fe11ee2af4e1b3124eb82ea6a35d6a7d5c05b37827ff5`. Left out
are the set-up and the checks of the two machines. The runs of `cell smoke`
are in [their own section](#runs-of-cell-smoke).

- **Q1:** the boot id changed over one restart, and the boot time was 153
  seconds later. The script stops this answer if a file it had put under
  `/run` is still there; the entries do not show that check.
- **Q2, Q3:** the same results as before.
- **Q6:** the exact call of check 6, on three paths.
  - Ubuntu's Docker: exit 0, no error output, and `29.1.3 "Engine"`
    and a newline, 16 bytes in all. Accepted.
  - Podman's own client behind a command named `docker`: exit 125, after it
    had printed the version and a blank. Refused.
  - A Docker client on the socket of Podman's service: exit 0, no error
    output, and `4.9.3 "Podman Engine"` and a newline. Refused, by the name
    alone. This service also lists a component named exactly `Engine`, as its
    fourth. So a check that looked for the name anywhere in the list would
    have accepted it.
- **Q7:** a container, a network and an image were each removed by id, then
  asked for by id. The entries show what each removal printed, not its
  command. Each lookup by id ended with exit 1, printed one newline, and wrote
  `error: no such object: ` and the id to its error output. The names of the
  removed container and network gave the same answer.
- **`cell pin`** ran once, on the marked machine: exit 0. Its output has the
  same SHA-256 as the committed pin file. The lists of containers, networks
  and images were the same before and after. It took less than two minutes.

The script judged the two Podman paths. The `exit 0` after Q7 is its own
exit status, as the login that ran it reported. In these entries the program
itself has met only Ubuntu's Docker. Of Q4, only the list of components from
Podman behind a `docker` command was asked for again; Q5 was not asked again.
The times of day were taken out before publication.

**Not measured in either run:** a refusal by `cell pin` on a real machine;
Docker's own packages; a connection to a remote engine; arm64, Ubuntu 26.04
and hosted runners.

Public SHA-256 digest:

    d2de746ae6342656cc75780bff396cee104528118cb86ce3e1f6b04f0c7d4bf4  cell-machine-facts-2.txt

## Runs of `cell smoke`

Made right after the [second measurement](#second-measurement), on its first
machine and with the same program, commit `c56ab950`. The complete record is
the same one. [Entries](cell-smoke.txt): the clean run's own record is there
whole; of the other runs, what they add. The machine was restarted, and marked
again, before the run of two at once and before the killed run. Only the clean
run was started through Cargo; the others started the built program itself.

| Run | Result |
|---|---|
| On the machine without a mark | Refused, exit 1. No call to the engine. The lists of containers, networks and images did not change |
| Clean run | Exit 0: `passed: every answer was right and everything made is gone`. The last lookup of a removed object ended 54.3 seconds after the record's first line, which follows the machine check. Only the pinned base image was left |
| Two at once | While the first run was held at its first `exec` after it had made its network, the second was refused, exit 1, with no call to the engine. The first then passed, and left the same lists as before |
| Killed (SIGKILL) while it was held after the fileserver's registration | Exit 137. Five containers, one network and one image that it had made were left: four containers running, the builder stopped. The names of the containers and the network all held the same run id; the image had no name. The first try of the lock, made after these lists, found it free. After a further pause of three seconds the lists were the same |

In the clean run both databases were ready 4.6 seconds after their first
server was started, and `vos listaddrs` showed the fileserver at the first
try.

**What was not as in ordinary use.** A wrapper stood in for the `docker`
command, for the `cell pin` run above too. For each call it wrote down the
calling process's id and the `docker` subcommand, and it passed calls on with
their arguments unchanged. In these runs it also stepped in:

- during the two refused runs it would have refused, and written down, any
  call; there was none;
- just before it passed on the commit, it took the machine's default route
  away and checked that none was left, so the servers ran on a machine with
  no default route;
- it would have refused to make a network before that check had passed, or
  one without `--internal`;
- it held the first of the two runs at the point above, and the killed run at
  the call that makes the volume. That call was never passed on.

**Not measured:** the other refusals and failures of the specification's §10
on a real machine; a run on a machine that keeps its default route; Docker's
own packages; arm64, Ubuntu 26.04 and hosted runners.

Public SHA-256 digest:

    0e7c4a00271d718f41168995f53eb7c5442f214f1bd1a48f5ecb22441272c031  cell-smoke.txt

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
