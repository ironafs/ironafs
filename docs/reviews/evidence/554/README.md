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
   itself was not there yet. The write waited until that page came. No other
   reason was tried.
2. **Does an abort make such a write return?** Not within the 3 seconds or
   so watched, on any kernel here. The abort call itself returned while the
   write still waited. When the page came, the write failed with `ENOENT`.
3. **Does such a write still deliver its reply?** It was not seen to. No read
   got the reply's bytes, and a later read of the page failed too. But a page
   that was in the page cache **before** the abort could still be read after
   it.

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
| control | The write is held, then released. No abort | two samples of the server's system call, at least 50 ms apart, show the same write |
| unknown id | A held write that names a request that does not exist | the write ended |
| A | Abort while the write is held; the page is released about 0.3 s later | as control, and one sample shows the same write after the abort call was seen running or had returned |
| C | What the reading program of the same round A got | as A, and both reads ended |
| B | As A, but the page is released about 3 s after the abort | as A, and both reads ended |
| D | The abort first, then the reply write | the abort call returned before the write began |
| cached | The page is read twice, then the abort, then a third read. No write is held. Attributes stay valid for 100,000 s | the second read got the marker with one READ in all, and the third began after the abort had returned and the server had read `ENODEV` |
| cached attr 0 | The same, with attributes valid for 0 s; names stay valid | as cached |

In both `cached` scenarios the program also maps the file with `MAP_SHARED`
before the first read, and touches the mapping for the first time after the
third read. In each scenario with an abort, the abort call must have succeeded.
A round that does not reach its moment is `not observed`, never a clean one.

The system call of a process is read from `/proc/PID/task/TID/syscall`. The
record holds only requests, replies, errors and results of system calls.

There were three runs on each kernel, each of three rounds for a scenario and
a way to abort:

- `write`: the reply is one buffer. The file is opened without a flag, so
  reads use the page cache;
- `writev`: the reply is two buffers, header and page;
- `write, direct I/O`: OPEN's reply asks for direct I/O. The two `cached`
  scenarios do not apply.

## Venues

### The hosted runners

ADR 0004, L37, point 1, names Ubuntu 24.04 and 26.04 on x86-64 and Arm64, on
the hosted runners' kernel flavour. All four were measured in one workflow run,
[52491345018](https://github.com/ironafs/ironafs/actions/runs/52491345018), at
revision `81136a76a14ff75305ad2480ea1c2c0572edf3c5` of a branch that is only for
this measurement and is not merged.

| Runner label | System | Kernel | Package version | Runner image | Rows |
|---|---|---|---|---|---|
| `ubuntu-24.04` | Ubuntu 24.04.5, x86-64 | `7.0.0-1020-azure` | 7.0.0-1020.21~24.04.2 | ubuntu24 20261129.29.1 | 114 |
| `ubuntu-24.04-arm` | Ubuntu 24.04.5, Arm64 | `7.0.0-1020-azure` | 7.0.0-1020.21~24.04.2 | ubuntu24-arm64 20261213.212.1 | 114 |
| `ubuntu-26.04` | Ubuntu 26.04.1, x86-64 | `7.0.0-1021-aws` | 7.0.0-1021.22 | ubuntu26 20261214.36.1 | 114 |
| `ubuntu-26.04-arm` | Ubuntu 26.04.1, Arm64 | `7.0.0-1024-azure` | 7.0.0-1024.25 | ubuntu26-arm64 20261213.214.1 | 114 |

- **A label does not fix the kernel.** The `ubuntu-26.04` runner booted an
  `-aws` kernel here. A day earlier the same label had booted
  `7.0.0-1024-azure` ([first-read-only-mount.md](../../../specs/first-read-only-mount.md),
  12.1, B10). The results are those of the builds in the table.
- **The Ubuntu release does not tell the kernel either.** Both 24.04 runners ran
  a 7.0.0 kernel. No hosted runner ran 6.8.
- Every runner could mount FUSE, so no refusal is recorded and no fallback was
  needed. The probe ran as root through `sudo`, with 4 CPUs and AppArmor
  among the active security modules. Python was 3.12.3 on 24.04 and 3.14.4 on
  26.04.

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

None of these builds is one that a hosted runner booted. The guests stand in
for no runner.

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

**All 456 hosted rows and all 1,026 emulated rows reached their moment.** The
counts below are for one kernel on one architecture. x86-64 and Arm64 agreed
in every cell, and so did the two ways to abort. "7.0.0, hosted" are
`7.0.0-1020-azure`, `7.0.0-1021-aws` and `7.0.0-1024-azure`. "7.0.0, emulated"
are `7.0.0-1027-azure`, on 24.04 and on 26.04, and `7.0.0-56-generic`. "6.8,
6.12, emulated" are `6.8.0-163-generic` and `6.12.122+deb13-amd64`.

| Scenario | Seen | Rounds | 7.0.0, hosted | 7.0.0, emulated | 6.8, 6.12, emulated |
|---|---|---|---|---|---|
| control | The write was held until the release, then returned 4,112; the program got the marker | 9 of 9 | yes | yes | yes |
| unknown id | The write failed with `ENOENT`, and H was never asked for the page | 9 of 9 | yes | yes | yes |
| A | The abort call returned while the write was held. The write ended only after the release, with `ENOENT` | 18 of 18 | yes | yes | yes |
| B | The write was still held about 3 s after the abort. It ended only after the release, with `ENOENT` | 18 of 18 | yes | yes | yes |
| D | The write failed with `ENOENT` | 18 of 18 | yes | yes | yes |
| C, B, D, page cache | The waiting read failed, and so did a later one | 36 of 36 | both `EIO` | both `EIO` | both `ENOTCONN` |
| C, B, D, direct I/O | The waiting read failed, and so did a later one | 18 of 18 | `ECONNABORTED`, then `ENOTCONN` | the same | the same |
| cached | The third read got the marker | 12 of 12 | yes | yes | yes |
| cached attr 0 | The third read got the marker | 12 of 12 | yes | yes | yes |
| both cached | The mapping, first touched after the abort, held the marker; no signal | 24 of 24 | yes | yes | yes |
| each with an abort | The server's next read from the device failed with `ENODEV` | 78 of 78 | yes | yes | yes |

- In A and B the program that waited for the reply got its error while the
  write was still held. The abort freed the program, not the server.
- With attributes valid for 0 s, the `fstat` before the first read sent one
  GETATTR. No read sent one, before the abort or after it.
- **Hosted against emulated.** The tables were compared cell by cell, but for
  the times. Each hosted table agrees with every emulated 7.0.0 table in all
  1,710 cells. Against 6.8.0-163 and 6.12.122 it differs in 72 cells: the
  two errors of a page cache read, in 36 rounds. No other cell differs.
- So the only difference between the kernels is the error of a page cache read.
  Among these builds it does not follow the architecture, the flavour or the
  Ubuntu release: 24.04 gave `EIO` on its 7.0.0 kernels and `ENOTCONN` on 6.8.0.
  Why it differs was not looked for.
- In B the hosted runners held the write for 3.00 to 3.01 s after the abort had
  returned. It ended less than 1 ms after the release.
- The times in `rounds.tsv` come from emulation on a busy machine. They show the
  order of events and say nothing of how fast a kernel is.

## Not observed and not measured

That something was not seen here does not prove that it never happens.

- **A reply copied in part.** No abort was shown to fall while the kernel was
  copying a reply's bytes, and no reply had more than one page. Whether part of
  a reply can be delivered is not known.
- **A held write that succeeded after the abort.** None did. That is what
  these rounds showed, not a guarantee.
- **A write that waits for another reason** than its own page.
- **A private mapping** (`MAP_PRIVATE`), a mapping made after the abort, and
  `cached attr 0` without a mapping of the file.
- **A cached page while a write is held,** a cached page of a file with direct
  I/O, names valid for 0 s, a new `open` after the abort, and how long a
  cached page stays readable.
- **A signal to the server** while its write is held.
- **Other kernels,** also those that a hosted runner boots on another day;
  native hardware, the hardware-enablement `-generic` kernel of 24.04, and
  Debian on Arm64.

## What an allowed source says

The kernel's FUSE documentation says that the `abort` file aborts all waiting
requests and returns an error for them and for new ones (claim record
[DES-036](../../2026-11-20-adr-0004-claims.md)). It gives no error by name. No
guarantee was found there, or in another source that this project has
registered, that a reply write under way ends at an abort, or that it
delivers nothing. So none is cited.

## The program and the kept results

**The hosted rows were made by the probe kept here,** SHA-256 `7d051b8fa2`….
Its 37 unit tests passed on each runner before it measured.

The emulated rows for Ubuntu were made by an earlier probe, `115fcc8afc`…, those
for Debian by one before that, `df26d08aaf`…. The probe kept here is stricter in
two points: a touch of the mapping that hangs, or a device that ends with another
error than `ENODEV`, is now `not observed`. Its rules were applied to the
emulated results again, and no verdict changed.

The complete files hold each sample and each argument. Their SHA-256 digests are
at the head of the two tables. Those of the hosted run are the artifacts
`abort-probe-LABEL` of the workflow run, which GitHub keeps until 2027-03-29. This
command makes `rounds-hosted.tsv` from them, byte for byte, with each artifact
unpacked into a folder of its own name:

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
- `first_read`, `cached_read`, `later_read`, `mapped_read`: `marker` for all
  4,096 bytes of the round's marker, or the error or signal.
- `read_requests`: READs that M's server got. `attr_requests_in_fstat` and
  `attr_requests_else`: GETATTR and STATX requests during the `fstat`, and at
  any other time.
- `device_end`: the error of the server's next read from the device.

Round C is the reader's side of round A, so its other columns are empty.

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