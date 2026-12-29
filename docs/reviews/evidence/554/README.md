<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #554 evidence: a reply write when the FUSE connection is aborted

**EXECUTED** on 2026-12-29 UTC, on the four GitHub-hosted Ubuntu runners that
ADR 0004, L37, point 1, names, and on nine kernel images in emulated guests.
The hosted run is the evidence for the claimed systems. The emulated runs stand
beside it and show other kernels. The [probe](probe.py) made every result. One
row for each result line is kept here, made by [reduce.py](reduce.py):
[rounds-hosted.tsv](rounds-hosted.tsv) and [rounds.tsv](rounds.tsv), the
emulated ones. This is what these kernels did in these cases. It is not a rule
for another kernel or another case.

## Answers to the three questions

1. **Is a reply write seen to block?** Yes, for one reason: a page of the reply
   itself was not there yet. The write waited until H, which holds
   that page (see Method), had been told to give it. No other reason was tried.
2. **Does an abort make such a write return?** It was not seen to, on any kernel
   here. The abort call itself returned while the write still waited. Once H
   had been told to give the page, the write failed with `ENOENT`. On the hosted kernels the write
   still waited about 0.3 s and, in other rounds, 3 s after the abort. For the
   emulated ones only 0.17 s and 1.52 s are certain.
3. **Does such a write still deliver its reply?** It was not seen to. The read
   that waited for the reply and a later read both returned errors and no bytes.
   But a page that was in the page cache **before** the abort could still be
   read after it.

## Method

The probe mounts two FUSE file systems, M and H, each with its own server
process. M's server answers a READ with one write of 4,112 bytes: the
16-byte header, then a page of 4,096 bytes that is mapped from a file on H.
H's server does not answer the READ for that page until it is told to. So the
write to M's device waits for as long as the probe chooses. The bytes of
the page are a marker of the round, so that a read can be recognised.

The connection of M is aborted in two ways: `umount2` with `MNT_FORCE` and
`MNT_DETACH` (`umount` in the table), and a write to the connection's `abort`
file in the FUSE control file system (`file`).

| Scenario | What is done | The moment under test counts as reached if |
|---|---|---|
| control | The write is held, then released. No abort | two samples of the server's system call, at least 50 ms apart, show the same write; H got the READ for the page before the release, and could answer it; after the release the write returned 4,112 and the waiting read got the marker |
| unknown id | A write is tried that names a request that does not exist, while H would withhold the page | the write ended while H still withheld the page |
| A | Abort while the write is held; the page is released about 0.3 s after the abort returned | the write was held before the abort, as in control; the last sample before the release still shows it, and began at least 0.29 s after the abort's return; it ended after the release; the waiting read had ended by the release |
| C | What the reading program of the same round A got | as A; the waiting read ended after the abort began and before the release, and the later read began after the write had ended, and ended |
| B | As A, but the page is released about 3 s after the abort returned | as A and C, but the last sample began at least 2.9 s after the abort's return |
| D | The abort first, then the reply write | the abort call returned before the write began, the waiting read ended after the abort began, the later read began after the write had ended, and all calls ended |
| cached | The page is read twice, then the abort, then a third read. No write is held. Attributes stay valid for 100,000 s | the first read, and after it the second, got the marker before the abort began, with one READ in all; the third read, and then the first touch of the mapping, each began after the one before had ended, and after the abort had returned and the server had read `ENODEV`; the mapping gave bytes or a signal |
| cached attr 0 | The same, with attributes valid for 0 s; names stay valid | as cached, and the `fstat` before the first read sent a request for attributes |

**In every scenario with an abort,** the abort call must have succeeded in full
(`umount2` returned 0, or the write to the `abort` file its one byte), and the
server's next read from the device must have failed with `ENODEV`. **In every
scenario** no process of the probe may have ended before its time. In both
`cached` scenarios the program also maps the file with `MAP_SHARED` before the
first read, and touches the mapping for the first time after the third read.

A sample counts as "after the abort" by the time from just before it was read,
and as "before the abort" or "before the release" by the time from just after.
The 0.3 s and the 3 s run from when the probe received the abort's end.

A round that does not reach its moment is `not observed`, never a clean one. So a
kernel on which the abort does end the write would show as `not observed`, and
not as a repeat of these results. The complete files then give the first rule
that was not met. That can be that the last sample no longer shows the write, or
that the write ended before the release. They also hold the samples, the
release, and the write's end and result. Only the control must give a certain
result. What the calls return elsewhere is a result, not a condition.

`older` is the verdict for a line that an earlier probe made. The line meets
every rule that it can answer. But it does not say whether a process of the probe
ended early, and gives only the time from just after a sample was read. So it is
not called `reached`. The minimum times of A and B are not asked of it. The column
`held_at_least` has the time that is certain: the probe slept 10 ms between
two samples, which bounds when the last one can have begun.

M's server gives the marker for the first READ only. Any later READ gets other
bytes, `fallback` in the table. So the marker can only come from the reply under
test, or from a page of the page cache that this reply filled. The probe of the
emulated runs did not do this yet: it gave the marker for every READ.

The system call of a process is read from `/proc/PID/task/TID/syscall`. The
record holds only requests, replies, errors and results of system calls.
The probe works with pages of 4 KiB. The hosted runners' memory pages had that
size. In the emulated guests the size was not recorded; none ran one of Ubuntu's
`-64k` kernels.

There were three runs on each kernel, each of three rounds for a scenario and
a way to abort. That is 96 rounds on a kernel, and 114 rows, because a round of A
gives two: A for the server, C for the reader.

- `write`: the reply is one buffer. OPEN's reply sets no flag, so reads use the
  page cache;
- `writev`: the reply is two buffers, header and page;
- `write, direct I/O`: OPEN's reply asks for direct I/O. The two `cached`
  scenarios do not apply.

## Venues

### The hosted runners

ADR 0004, L37, point 1, names Ubuntu 24.04 and 26.04 on x86-64 and Arm64, on
the hosted runners' kernel flavour. All four were measured in one workflow run,
[52498741063](https://github.com/ironafs/ironafs/actions/runs/52498741063), at
revision `aa90fc8a3d74aab6b92b6dabef6da249a41ae645` of a branch that is only for
this measurement and is not merged.

| Runner label | System | Kernel | Package version | Runner image | Rows |
|---|---|---|---|---|---|
| `ubuntu-24.04` | Ubuntu 24.04.5, x86-64 | `7.0.0-1020-azure` | 7.0.0-1020.21~24.04.2 | ubuntu24 20261129.29.1 | 114 |
| `ubuntu-24.04-arm` | Ubuntu 24.04.5, Arm64 | `7.0.0-1020-azure` | 7.0.0-1020.21~24.04.2 | ubuntu24-arm64 20261213.212.1 | 114 |
| `ubuntu-26.04` | Ubuntu 26.04.1, x86-64 | `7.0.0-1021-aws` | 7.0.0-1021.22 | ubuntu26 20261214.36.1 | 114 |
| `ubuntu-26.04-arm` | Ubuntu 26.04.1, Arm64 | `7.0.0-1024-azure` | 7.0.0-1024.25 | ubuntu26-arm64 20261213.214.1 | 114 |

- **The runners did not all have one kernel flavour.** Three booted an `-azure`
  kernel and `ubuntu-26.04` an `-aws` one.
- **A label does not fix the kernel.** In another run of the same day, with the
  same image version, `ubuntu-26.04` booted `7.0.0-1024-azure`. The results are
  those of the builds in the table.
- **The Ubuntu release does not tell the kernel either.** Both 24.04 runners ran
  a 7.0.0 kernel. No hosted runner ran 6.8.
- Every runner could mount FUSE, so no refusal is recorded and no fallback was
  needed. The probe ran as root through `sudo`, with 4 CPUs and AppArmor
  among the active security modules. Python was 3.12.3 on 24.04 and 3.14.4 on
  26.04.

Two earlier hosted runs, both of 2026-12-29 UTC,
[52491345018](https://github.com/ironafs/ironafs/actions/runs/52491345018) and
[52495300969](https://github.com/ironafs/ironafs/actions/runs/52495300969), are
superseded, because their probes had looser rules; no result on this page comes
from them, and judged again, all their 912 rows are `older` and none is `not
observed`.

### The emulated guests

Each of the four Ubuntu systems was also run with one `-azure` and one
`-generic` kernel. Debian 13 is an extra and no Tier 1 venue.

| System | Kernel | Package version | Architectures | Rows |
|---|---|---|---|---|
| Ubuntu 24.04.5 | `7.0.0-1027-azure` | 7.0.0-1027.28~24.04.1 | x86-64, Arm64 | 228 |
| Ubuntu 24.04.5 | `6.8.0-163-generic` | 6.8.0-163.163 | x86-64, Arm64 | 228 |
| Ubuntu 26.04.1 | `7.0.0-1027-azure` | 7.0.0-1027.28 | x86-64, Arm64 | 228 |
| Ubuntu 26.04.1 | `7.0.0-56-generic` | 7.0.0-56.56 | x86-64, Arm64 | 228 |
| Debian 13.8 | `6.12.122+deb13-amd64` | 6.12.122-1 | x86-64 | 114 |

These machines were neither hardware nor hosted runners. They were guests of
QEMU in software emulation, without a network. The Ubuntu guests had QEMU
10.0.13 and 2 CPUs, the Debian guest 3 CPUs. An Ubuntu guest held only
the kernel package, `base-files`, the C library, Python and its libraries, as
an initial RAM disk. The probe ran as root, with no service manager and
no AppArmor profile loaded. The Arm64 `-generic` kernel of 26.04 was started
through UEFI firmware. Python was 3.12.3 on Ubuntu 24.04, 3.14.4 on 26.04
and 3.13.5 on Debian.

None of these builds is one that a hosted runner booted, and none is an `-aws`
kernel. The guests stand in for no runner.

SHA-256 of the guests' Ubuntu kernel packages:

    a0c64140d02334aa5aa7b816a3700cdc6471fdcb854fc1e5b25f11c937f3e687  24.04 x86-64 azure
    07741986fc8aad7d1450f87edd40e229835d71f171110d3a632884ce60af6ddd  24.04 Arm64 azure
    465838cf413229ec3fef3d7626d7029ec265c53bcb2cb3ce8ff347f967673292  24.04 x86-64 generic
    99bb9af04b3355d9ecaf61748057ed62b4b4c300e7881a6df80d486db6973133  24.04 Arm64 generic
    d896f2fe54adbfdd0bf45a2409a96c585c6b1b6e916f804f63bed9922f92cb6c  26.04 x86-64 azure
    df373c536120ac28e4372bf9e7bb42925c026f5c1eb438a84009f2c134b09986  26.04 Arm64 azure
    8151b2f53785fdd46b228b1765ab64bc4ba43e6f5b700e83357f5844a3bbfdba  26.04 x86-64 generic
    02c75c9598a8cb1c7cb8b662ac8fde2cb08a6f47cbb2cdd57372fa00d64f902f  26.04 Arm64 generic

## Results

**All 456 hosted rows (384 rounds) reached their moment**. All
1,026 emulated rows (864 rounds) are `older`: none failed a rule that it can
answer. The counts below are for one kernel on one architecture.
x86-64 and Arm64 agreed in every one of the nine columns named below, and so did
the two ways to abort. "7.0.0, hosted" are `7.0.0-1020-azure`,
`7.0.0-1021-aws` and `7.0.0-1024-azure`. "7.0.0, emulated" are
`7.0.0-1027-azure`, on 24.04 and on 26.04, and `7.0.0-56-generic`. "6.8, 6.12,
emulated" are `6.8.0-163-generic` and `6.12.122+deb13-amd64`.

| Scenario | Seen | Rounds | 7.0.0, hosted | 7.0.0, emulated | 6.8, 6.12, emulated |
|---|---|---|---|---|---|
| control | The write was held until the release, then returned 4,112; the program got the marker | 9 of 9 | yes | yes | yes |
| unknown id | The write failed with `ENOENT` while H withheld the page, and H was not asked for it | 9 of 9 | yes | yes | yes |
| A | The write was still held after the abort had returned. It ended only after the release, with `ENOENT` | 18 of 18 | yes | yes | yes |
| B | The same, with a later release: the write was still held after the abort had returned. It ended only after the release, with `ENOENT` | 18 of 18 | yes | yes | yes |
| D | The write failed with `ENOENT` | 18 of 18 | yes | yes | yes |
| D, the page | H was not asked for the page | 18 of 18 | yes | not recorded | not recorded |
| C, B, D, page cache | The waiting read failed, and so did a later one | 36 of 36 | both `EIO` | both `EIO` | both `ENOTCONN` |
| C, B, D, direct I/O | The waiting read failed, and so did a later one | 18 of 18 | `ECONNABORTED`, then `ENOTCONN` | the same | the same |
| cached | The third read got the marker | 12 of 12 | yes | yes | yes |
| cached attr 0 | The third read got the marker | 12 of 12 | yes | yes | yes |
| both cached | The mapping, first touched after the abort, held the marker; no signal | 24 of 24 | yes | yes | yes |
| each with an abort | The server's next read from the device failed with `ENODEV` | 78 of 78 | yes | yes | yes |

- In A and B the program that waited for the reply got its error while the
  write was still held (`first_read_end` is before `release`). The abort freed
  the program, not the server.
- With attributes valid for 0 s, the `fstat` before the first read sent one
  GETATTR. No read sent one, before the abort or after it.
- **Hosted against emulated.** For each pair of a hosted and an emulated kernel,
  the rows with the same run, scenario, way to abort and round were compared in
  nine columns: `write`, `first_read`, `cached_read`, `later_read`,
  `mapped_read`, `read_requests`, `attr_requests_in_fstat`,
  `attr_requests_else` and `device_end`. That is 1,026 cells for each pair.
  The times and the verdict are
  left out, and `slow_page_asked`, which the emulated runs did not
  record everywhere. Against 6.8.0-163 and 6.12.122,
  72 cells differ because of the kernel: the two errors of a page cache read, in
  36 rows. In every pair 3 cells differ because of the probe: the later read of
  the control with direct I/O is a second READ, so it now gets `fallback`. No
  other cell differs.
- So the only difference between the kernels is the error of a page cache read.
  Among these builds it does not follow the architecture, the flavour or the
  Ubuntu release: 24.04 gave `EIO` on its 7.0.0 kernels and `ENOTCONN` on 6.8.0.
  Why it differs was not looked for.
- After the abort had returned, the hosted runners held the write for 0.31 to
  0.32 s in A and 3.01 to 3.02 s in B. It ended less than 1 ms after the release.
- In the emulated rounds the last sample was noted 0.29 to 0.32 s after the
  abort's return in A, and 2.99 to 3.01 s in B. When its reading began was not
  noted. It is certain that the write was held for 0.17 s in every round of A and
  for 1.52 s in every round of B.
- The times in `rounds.tsv` come from emulation on a busy machine. They show the
  order of events and say nothing of how fast a kernel is.

### What rests on which machines

- **On the hosted runners and on the emulated guests:** every row of the table
  above, but for the points that follow.
- **On the hosted runners alone:** that H was not asked for the page in D, that
  the control's marker came from the very reply under test, that no process of
  the probe ended early, and that the held write was seen for the whole minimum
  time. The probes of the emulated runs did not record these, and gave every
  reply the same bytes.
  Every result for an `-aws` kernel is from one hosted runner, on x86-64.
- **On emulated guests alone:** everything said of `6.8.0-163-generic`,
  `6.12.122+deb13-amd64`, `7.0.0-56-generic` and `7.0.0-1027-azure`. So the
  `ENOTCONN` of a failed page cache read was seen only there, and so was every
  result for a `-generic` or a Debian kernel. No hosted runner has confirmed them.

## Not observed and not measured

That something was not seen here does not prove that it never happens.

- **A reply copied in part.** No abort was shown to fall while the kernel was
  copying a reply's bytes, and no reply had more than one page. Whether part of
  a reply can be delivered is not known.
- **A held write that succeeded after the abort.** None did. That is what
  these rounds showed, not a guarantee.
- **A write that waits for another reason** than its own page.
- **The end of the server's process.** Each abort was made with the server
  alive. What a cached page does after the server has died was not tried.
- **A private mapping** (`MAP_PRIVATE`), a mapping made after the abort, and
  either `cached` scenario without a mapping of the file.
- **A cached page while a write is held,** a cached page of a file with direct
  I/O, names valid for 0 s, a new `open` after the abort, and how long a
  cached page stays readable.
- **Pages of another size** than 4 KiB.
- **A signal to the server** while its write is held.
- **Other kernels,** also those that a hosted runner boots on another day;
  native hardware, the hardware-enablement `-generic` kernel of 24.04, and
  Debian on Arm64.

## What an allowed source says

The kernel's FUSE documentation says that a write to the `abort` file aborts the
connection: the waiting requests are aborted, and they and new requests get an
error (row E72 of the [register](../../../specs/README.md), "Control
filesystem"; claim record [DES-036](../../2026-11-20-adr-0004-claims.md)). It
gives no error by name, and does not speak of a reply write under way or of pages
already cached. No guarantee was found there, or in another source that this
project has registered, that such a write ends at an abort, or that it delivers
nothing. So none is cited.

## The program and the kept results

**The hosted rows** were collected by the probe at the run's revision, SHA-256
`080b80cce9`…. Its 54 unit tests passed on each runner before it measured. The
judging was tightened after the run, and the kept files were judged again by the
probe kept here, `cc4402b091`…: no verdict and no other cell changed.

The emulated rows for Ubuntu were made by an earlier probe, `115fcc8afc`…, those
for Debian by one before that, `df26d08aaf`…. Both had weaker conditions. The
verdicts in [rounds.tsv](rounds.tsv) are those of the probe kept here:
`reduce.py` applies its conditions to the complete files. Every line that the
earlier probes called `reached` is now `older`, and none is `not observed`.

**What the tables do not show.** They are a reduction. A table has the last
sample that shows the held write, not every sample, and not the arguments of the
system calls. In `rounds.tsv`, `slow_page_asked` is `-` for D and the `cached`
scenarios, because those probes did not record it. The complete files of the
emulated runs are not public, so nobody outside the project can check those rows.
Anybody can make the hosted rows again, as follows, while GitHub keeps the files.

The complete files hold the samples, equal ones in a row as one entry with the
times of the first and the last one and their number, and the arguments. Their
SHA-256 digests are
at the head of the two tables. Those of the hosted run are the artifacts
`abort-probe-LABEL` of the workflow run, which GitHub keeps until
2027-03-29. This command makes `rounds-hosted.tsv` from them, byte for byte,
with each artifact unpacked into a folder of its own name:

    python3 -B reduce.py \
      ubuntu-24.04=abort-probe-ubuntu-24.04 \
      ubuntu-24.04-arm=abort-probe-ubuntu-24.04-arm \
      ubuntu-26.04=abort-probe-ubuntu-26.04 \
      ubuntu-26.04-arm=abort-probe-ubuntu-26.04-arm

The project's private records, outside this repository, hold a copy of them, and
the complete files of the emulated runs. In three Arm64 guests the clock was not
set, so the dates in those files are wrong.

Columns of both tables, with times in ms from just before the reply write:

- `abort_start`, `abort_end`: the abort call. `last_seen_held`: the last sample
  that shows the write held after the abort. `release`: when H was told to
  answer. `write_end` and `write`: the end of the write, and its result.
  `first_read_end`: the end of the read that waited for the reply.
- `first_read`, `cached_read`, `later_read`, `mapped_read`: `marker` for all
  4,096 bytes of the round's marker, `fallback` for the bytes of a later reply,
  or the error or signal.
- `read_requests`: READs that M's server got. `attr_requests_in_fstat` and
  `attr_requests_else`: GETATTR and STATX requests during the `fstat`, and at
  any other time.
- `device_end`: the error of the server's next read from the device.
- `slow_page_asked`: whether H got a READ for the withheld page.
- `held_at_least`: from the abort's end to the beginning of the last sample that
  shows the write held. For an `older` row, the least that it can have been.

C is the reader's side of round A. It repeats A's `release`; its other columns are
empty. The reader's end is in the row of C.

## To repeat it

Use a machine that is thrown away afterwards: x86-64 or Arm64 Linux with Python
3.12 or later. As root:

    modprobe fuse
    touch /etc/ironafs-throwaway-machine
    python3 -B probe.py --out main.jsonl --rounds 3 --wait 20 --limit 300
    python3 -B probe.py --out extra-writev.jsonl --rounds 3 --wait 20 --limit 300 --arrangement writev
    python3 -B probe.py --out extra-direct.jsonl --rounds 3 --wait 20 --limit 300 --direct
    python3 -B reduce.py NAME=FOLDER

The probe refuses to start without that file. It works in namespaces of its
own. It exits with 0 if no round failed, 1 if it refused, a round failed or no
control passed, and 3 if the time limit or a signal ended it. An exit of 0 can
still hide a `not observed`: read the verdicts. The unit tests need no FUSE
and run on any system: `python3 -B test_probe.py`.