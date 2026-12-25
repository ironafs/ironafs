<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The disposable test cell

Status: reviewed (2026-12-22). Raised in issue #269.

Kind: behaviour. Class: S: it sets what the test cell may be trusted for.
Implements ADR 0004, L40, point 1 (Working); section 12 quotes it. Read
against `main` at `a38c34ae`. The command is `cargo xtask cell smoke`.

The sections follow the reviewed design, not the order of the
[template](template.md): the design was written and reviewed as one
argument. The template's parts are here under other numbers: what it
implements and its limits in 12, the specification in 3 to 7, security in 2
and 8, tests in 10, sources and open facts in 13. It defines no format, so
the template's layout, versions and arithmetic do not apply. The two small
readings that decide whether a command may run, a boot id and the engine's
version answer, have their exact form and limit in section 3, checks 2, 6
and 7.

**Evidence.** "Step N" is an entry in the [record of the bring-up
measurement](../reviews/evidence/269/cell-bring-up.txt) at commit
`b92611d3`: measured once, Ubuntu 24.04 x86_64, Docker 29.1.3. "First run,
step N" is [the run before
it](../reviews/evidence/269/cell-bring-up-first-run.txt), at commit
`57443038`, on the same kind of machine. Both used main's installer. What
neither shows is listed in §8.

## 1. What it is for

IronAFS needs a real AFS server to be tested against. One command,
`cargo xtask cell smoke`, installs the pinned Debian 13 packages into a
container image, starts a database server and a fileserver from it, asks
them questions from a third container, and removes everything. It runs as
one process. It has no option to keep, name, push or reuse a cell. The
Kerberos server, a second fileserver, seeded volumes and replicas come later
under #353, on the same rules.

## 2. What could be harmed, and by whom

| At risk | By what | What protects it |
|---|---|---|
| The test result | A wrong package version; a server that is not ready or answers wrongly; our own mistakes | Pinned hashes, the check of the finished image, a fixed start order, answers that only this run can give (§5) |
| A developer's computer: files, credentials, home network | A bad package running as root; our clean-up removing the wrong thing | The command refuses to run there (§3); it removes only what it can prove it made (§6) |
| The hosted runner and its read-only token | The same bad package | The runner is destroyed after the job. The token can only read a public repository. The job has no secret |
| Later jobs | Anything left behind | The command caches and uploads nothing, and reuses only a base image that the engine already holds; no workflow restores a cache. A bad package could still write to the hosted cache service (§11) |

Someone who can already run code on the machine, or who controls its
container engine, is outside this design. The host, the engine, the running
builder and the pinned base image, with its tools and keyring, are trusted
as they are.

## 3. The boundary: a single-use machine

The machine is the boundary, not the container. It is a Linux virtual
machine that holds nothing of value and is destroyed afterwards. **To mark
it,** root writes `/run/ironafs-cell-machine`, containing the kernel's boot
id. On a hosted runner a job step writes it, only when `RUNNER_ENVIRONMENT`
is `github-hosted`. On any other machine the script that creates the virtual
machine writes it. The mark is meant to die with the boot: the boot id
changed over the restart measured in each run `[Q1, T6, T7: OBSERVED]`.

**Labels.** Each numbered point ends with its source, as the
[specification rules](README.md#labelling-claims) ask. `[OWN]` is this
design's choice; its reason stands beside it, in the paragraphs after the
list, or in §2. Q1 to Q7 are platform facts, measured with one version of
Docker and one of Podman: Q4 and Q5 once (T6), Q6 and Q7 once (T7), and Q1
to Q3 in both runs. §13 gives what was found and its limits. Code
that rests on a MISSING fact does not merge before its measurement.

**Every cell command that uses the engine makes these checks, at one shared
entry: `cell smoke` and today's `cell pin`.** The first five come before it
writes a file or calls the engine. A refusal there leaves nothing behind.

1. It was built for Linux. On macOS and Windows it refuses at once. `[OWN]`
2. The mark is a regular file, not a link, owned by root and writable only
   by root. It holds this boot's id. Both ids must be well-formed UUIDs in
   lowercase, as the kernel writes them, so two empty readings never match:
   8, 4, 4, 4 and 12 hexadecimal digits with a hyphen between the groups. One
   newline (0x0a) may follow. A file of more than 64 bytes is refused. `[OWN; Q1, T6, T7: OBSERVED]`
3. Neither `/.dockerenv` nor `/run/.containerenv` exists: it is not inside
   a container that has one of them. The threat assumed is a tool that
   replays hosted jobs on a laptop, in a container given the laptop's engine
   socket. `[OWN; Q2, T6, T7: OBSERVED]`
4. None of these variables is set: `DOCKER_HOST`, `DOCKER_CONTEXT`,
   `DOCKER_CONFIG`, `DOCKER_TLS_VERIFY`, `DOCKER_CERT_PATH`,
   `IRONAFS_CELL_ENGINE`. It never clears one and goes on. It uses Docker on
   the local socket. `[OWN]`
5. It takes an exclusive lock on the mark and holds it until it exits:
   `flock` on the file opened for reading, so that a user without the right
   to write it can take the lock. The lock belongs to the file, not to its
   path, so root must not replace the mark during the boot: a second run
   would lock the new file. `[OWN; Q3, T6, T7: OBSERVED]`

Then it creates its private run directory with an empty engine
configuration, and only now calls the engine:

6. The first component that the engine's server reports is named exactly
   `Engine`. One call asks for it, and for the server's version:

   ```sh
   docker version --format '{{.Server.Version}} {{json (index .Server.Components 0).Name}}'
   ```

   The name is asked for as JSON, so its quotes show where it ends. The
   reply is accepted only if the call succeeds, its error output is empty,
   and its output is exactly this: a version of one or more ASCII bytes
   from 0x21 to 0x7e, one space (0x20), and `"Engine"` with its quotes. One
   newline (0x0a) may follow. For this call and that of check 7, an answer
   of more than 16 MiB on either stream is refused. Everything else is a refusal
   too: no version,
   another name or an empty one, no component, any further text, and a call
   that fails or reaches its deadline, whatever it printed before. A refusal
   removes the run directory; if that fails too, both are reported.
   `[OWN; this exact call Q6, T7: OBSERVED]`

   This refuses Podman on both paths that were measured. Behind a `docker`
   command the call fails. A Docker client on Podman's socket is told
   `Podman Engine`. Podman lists a component named `Engine` there too, but
   later, so only the first one is asked for. `[Q6, T7: OBSERVED]` The
   server's platform name is not used: the Docker measured, from Ubuntu's
   package, leaves it empty, and names its first component `Engine`. An
   engine from Docker's own packages was not asked; if its first component
   has another name, the check refuses it. `[Q4, T6: OBSERVED]`
7. The builder container reports the same boot id as the host, in the form
   of check 2, before any package is fetched in it. `cell pin` makes two builders, one after the
   other, on the same engine, and checks each. A container on the local engine does: the record's
   entry "the host's boot id" and steps 39 and 46 show one value. A remote
   engine should report another: a container on a second machine, asked
   there, reported that machine's. No remote connection was tried. By now
   the builder runs from the base image, pulled if it was absent. After a
   refusal the command tries to remove the builder and then the run
   directory; the base image is not part of that clean-up, but `cell pin`
   still removes one that it pulled itself (#333). `cell pin` keeps its run
   directory if an object could not be removed; it then tries to delete the
   keys in it, and to rewrite its record to name only what is left.
   `cell smoke` tries to delete its run directory in every case. Apart from
   that, a step of the clean-up that fails stops none of the others. Each
   failure is reported beside the refusal. `[OWN; local engine T1: OBSERVED; a container
   on a second machine Q5, T6: OBSERVED]`

**What this proves:** the filesystem this command runs in holds a mark that
root owns, that only root may write and that names this boot, and the builder
reported the same boot id. The mark
alone says nothing about the engine. Check 7 does, if no other machine has
this boot id: the two measured, each booted on its own, had different ones.
Virtual machines resumed from one snapshot of a running machine were not
measured, and may share one. **What it cannot prove:** that the
machine is really disposable, holds no secret, has no login agent forwarded
to it, or cannot reach a private network. Root can mark a laptop by hand.
A container that has neither of the two files of check 3 is not noticed: its
own filesystem can hold a mark, and it can report the host's boot id.
Another engine that shares the kernel and names its first component `Engine`
is not told from Docker.
Leftovers of an earlier killed run on the same machine are not looked for:
the machine is single-use. The checks stop accidents, not a determined
owner.

## 4. The flow

1. Make checks 1 to 5 of §3. Draw a run id of 128 random bits. Create the
   private run directory and make check 6. `[OWN]`
2. Pull the base image by its pinned digest, start the builder, and make
   check 7. `[ADR 0004 L40, point 1: Working, for the pin; OWN]`
3. Run the existing installer: the dated snapshot's release must match its
   pinned hash; every package must match its size in the signed index and
   its pinned SHA-256; exactly those checked files are installed. This step
   makes no image: steps 4 and 5 do. `[ADR 0004 L40, point 1: Working, for
   the pins; OWN]`
4. Stop the builder. Check that the engine reports it stopped:
   `exited false 0` (step 41). Commit it, untagged, with the run id as a
   label. `[OWN; the state shown, T1: OBSERVED]`
5. Take the image id **from the commit's own output**, which is that id
   alone (step 42). Check that the image with that id carries this run's
   label (step 43). From here on the image is only ever named by that id,
   with pulling disabled; it starts by it (step 45). `[OWN; what the engine
   does, T1: OBSERVED]`
6. Start a container from the id with no network, and check the installed
   packages (§5). `[OWN]`
7. Create a private network with no route out. Start three containers on it
   from the same id: database server, fileserver, client. Publish no port.
   Overwrite the packaged cell settings in all three, so that no real cell's
   name or address remains. `[OWN]`
8. Start the services and ask the questions of §5, in this order.
   **Databases first:** in the database container, `bosserver`, then
   `ptserver` and `vlserver`. **Then wait** until both answer with a version
   and both coordinators, on ports 7002 and 7003, say "I am sync site" and
   "Recovery state 1f"; the first alone is not enough, since it was already
   said at recovery state 0 (step 76). **Only then the file servers:** in
   the file container, `bosserver` and the file servers, with
   `/vicepa/AlwaysAttach` in place. `bosserver` is started detached (steps
   71 and 80), so its call returns at once. `[OWN; the answers, T1:
   OBSERVED]`
9. Remove what the run created (§6). Exit with success only if every check
   and every removal succeeded. **After any failure** past the first created
   object and before the clean-up, the command prints the diagnostics of §7
   and removes every object made so far. If that fails too, both failures
   are reported. `[OWN]`

**Why the order matters.** A fileserver registers its address as it starts.
When both containers' servers started together, that call failed and
start-up also waited 30 seconds for the protection server (the fileserver's
log: first run, step 102). `vos listaddrs` then printed nothing and exited
with 0, in every set-up and both rounds (first run, steps 83, 93, 149, 159,
212, 222, 275 and 285). With the databases ready first it showed the
fileserver at the first try, three times out of three (steps 89, 157 and
225). The order was the change between the runs that bears on this; it is
the likely cause, not a proven one. Asking again helps when registration is
slow. If it failed, the server retries at an interval that was not measured,
and the run may reach its deadline.

**Privileges.** Containers get the engine's defaults, and no option adds to
them. All four servers started and answered with these (steps 71 to 93). The
machine stays the boundary either way. **Keys.** There is none; a set-up
with a key was not measured. The servers run in their
no-authorization mode, and did so without a key (steps 71 to 93; the server
directories held no key file, steps 105 and 107). The design treats every
container on the private network, and the host, as an administrator. That is
acceptable only because both belong to the run.

**Time limits.** Every engine call has a deadline enforced by the command on
the host, never longer than what is left of the whole run. At the deadline
the command ends the engine client and stops waiting, even if another
process still holds its output open. The limit inside a container (steps 74
to 93) stays as a second one: a stopped server gives no answer at all, not
an error (step 111). Diagnostics and clean-up after the run have a limit of
their own, so a run that used up its time is still cleaned up. Each
container's main process ends by itself after 30 minutes, and the run's
limit and the clean-up's together are shorter than that. As a guide, the
databases were ready after 4.3 seconds, and from the first server's start to
the last answer took about 8 (steps 71 to 93).

## 5. What is checked, and when

| When | Check | On failure |
|---|---|---|
| Before any package is fetched | The checks of §3 | Refuse; remove what was made |
| Before install | Release hash, index signature, package sizes and hashes | Stop; nothing is installed |
| Before commit | The builder is stopped (step 41) | Stop; no image |
| After commit, before any service | In the committed image: each pinned package has exactly one row, with its pinned version and architecture and the status `install ok installed`; the base image's other packages are unchanged; nothing else is installed (steps 37 and 47: 78 packages, then 127) | Stop; no service starts |
| Databases ready | `ptserver` and `vlserver` each answer with a non-empty `AFS version:` line, which is recorded; both coordinators are the sync site with recovery state 1f (steps 74 to 79) | A question that ends without exit status 0 is asked again until the deadline, and so is a coordinator's answer that does not show this, if it is text with nothing on the error output. Anything else that goes wrong: fail at once. No file server starts |
| File servers ready | `fileserver` and `volserver` answer the same way (steps 86 and 87); **`vos listaddrs` prints one line, this fileserver's address; blanks after it are ignored** (step 89) | A question that ends without exit status 0, or a `vos listaddrs` that exits with 0 and prints nothing at all, is asked again until the deadline. Anything else that goes wrong: fail at once |
| Right answers | The client creates a volume whose name was drawn at random for this run, on this fileserver. The database then lists that name, and its site line names this fileserver, by the container's own name or its address; the rest of that answer is not compared. The fileserver lists the volume too (steps 90 to 92). A second random name, never created, must be reported as absent: `VLDB: no such entry` and exit 255 (step 93) | Fail: a server answered wrongly |
| End | The engine no longer knows any recorded id | Fail, and list what remains |

The random name makes a stale or foreign server fail. The absent name makes
a server that agrees with everything fail. A tool's exit status alone is
never enough, as the empty `vos listaddrs` shows: its output must hold the
expected values. An expected value is itself checked first: an address must
parse as IPv4 and an engine id must be 64 hex digits, after `sha256:` for an
image, so empty never equals empty. The package table, not a server's
answer, proves the version.

## 6. Ownership of everything created

- These rules are `cell smoke`'s; `cell pin` still removes by name (#333).
  Every container and network name contains the run id, and each of them and
  the image, which has no name, carries it as a label. The random id means
  two checkouts, or a reused process number, cannot share a name.
- The process keeps the list: the name before an object is created, the id
  once the engine returns it. The design relies on no copy on disk.
- Removal is by engine id only. If there is no id, because creation failed
  or was cut short, the object is looked up by its name and removed only if
  its label holds this run's id. Otherwise it is reported and kept. A name
  alone never allows a removal. The image has no name: if its commit is cut
  short, one may stay that cannot be found, and the run fails and says so.
- After removal, the engine is asked for each id and must answer that there
  is no such object. `[OWN; that answer, Q7, T7: OBSERVED]`
- The base image is never removed. It is pinned by digest, so a copy left
  behind is the same bytes. If the process is killed, its objects stay.
  Seen once: after a SIGKILL that followed the fileserver's registration,
  the containers, the network and the image were still there
  `[T8: OBSERVED]`. There is no recovery command: destroy the machine.

## 7. What each run records

Each entry is printed to the job log **as it completes**, so a run that is cut
short still shows how far it came. First come the date, source revision,
SHA-256 of the pin file, base image digest, snapshot date, operating system,
kernel, architecture and engine version. Then comes each pinned package,
checked in the committed image, with version, architecture and SHA-256, and the
image id. Then comes each question, its captured output, exit status and time,
and the result of each removal. In text from the engine or a container, control
characters and what a hosted runner would take for a command to itself are
printed escaped, and at most the first 4096 bytes of a line are printed, cut
between characters, which the line then says.

**On a failure found before the clean-up starts**, and before anything is
removed: each container's state and exit code, and at most the last 16 KiB
of each of the servers' logs, under a line that says so. A removal that fails
is only reported (§4, step 9): other containers may be gone by then. The
first run's cause was visible only in such a log (first run, step 102). The
logs of a container that has already stopped may be out of reach; its state
and exit code then remain. The
addresses shown belong to the run's own containers, but the printed answers
and logs may hold others (R29). The cell has no key, so none can be printed;
servers with keys (#353) need their own rule first. A run used as evidence for
a protocol fact has this record copied into the repository with the finding,
because job logs expire.

**In a scheduled job** none of this is printed or copied. There
[testing.md](testing.md) §5.5, point 2, decides what may leave the runner.

## 8. What is not claimed

- That Debian's packages are honest. A package that matches its pinned hash
  runs as root here, during install and afterwards.
- That the committed image equals the sum of its packages. An install
  script, or a process it leaves running, can write in the builder until the
  builder stops. Only the package table is checked, and with the image's own
  tools: that catches a mistake, not a hostile script.
- That installation is isolated from the network, that the download cannot
  fill the disk, or that odd paths and package-manager settings inside the
  throwaway builder are confined.
- That a container holds back a hostile server (the single-use machine does
  that), or that the cell is safe to share, keep running, or expose.
- **What was not measured:** servers with a key, and authentication; arm64;
  Ubuntu 26.04; hosted runners; another Docker version or package; the cell
  on Podman; a connection to a remote engine; the deadlines on engine calls;
  a real client, IronAFS's or any other; reading or writing file contents;
  the refusals and failures of §10 on a real machine, except R1 and R14 by
  `cell smoke` (T8); and servers on a machine that has a default route,
  because each measurement removed it first. The command has passed on one
  venue, Ubuntu 24.04 x86_64 with Ubuntu's Docker 29.1.3 (T8). A venue on
  which it has not passed is MISSING.

**Changing the pins.** The pull request shows the old and new snapshot date,
release hash and image digests; the generated list and how it was
reproduced; and which packages changed and why. A non-author family checks
the hashes against the signed index. A different release, even if validly
signed, is refused until its hash is reviewed.

## 9. Protections dropped from the earlier design

| Dropped | Why it is not needed here |
|---|---|
| Guarded run directory, `latest` lock and handoff journal | Nobody else uses the machine, and one process does everything. A private directory, one lock and a random id remain |
| Separate trust file with approved signers | The exact release hash is pinned, so no other signed release is accepted anyway |
| Exporting and matching the image across engine storage types | Only the id this run's own commit returned is started; nothing is looked up |
| Disk quota during update; path and package-manager guards inside the builder | A full disk fails the job, and each file is still capped. The builder is thrown away, and what it installs is checked by hash |
| Installing without a network, and a full file inventory of the image | The same packages run as root straight afterwards, so this would delay a bad package by a minute |

## 10. Cases that must fail, and the one that must pass

Each id is one refusal or failure that a test claims (testing.md §5.2.8,
N1), by a line in `crates/xtask/tests/refusal-cases.txt`. R1 to R14 hold for
`cell smoke` and for `cell pin`. For R1 to R11, and for the refused run of
R14, their tests show that the engine was never called. On a real machine,
`cell smoke` has shown R1, R14 and P1 (T8).

| Id | Case | Required result |
|---|---|---|
| R1 | No mark | Refused |
| R2 | Mark from an earlier boot | Refused |
| R3 | Mark or boot id that is not a UUID in lowercase, or cannot be opened or read, or both empty | Refused |
| R4 | Mark not owned by root | Refused |
| R5 | Mark owned by root but writable by group or others | Refused |
| R6 | Mark that is a link | Refused |
| R7 | Mark that is not a regular file | Refused |
| R8 | `/.dockerenv` or `/run/.containerenv` present, each on its own | Refused |
| R9 | macOS | Refused |
| R10 | Windows | Refused |
| R11 | Any variable of check 4 set, each on its own | Refused |
| R12 | The version call of check 6 fails, or its reply is not the one that check 6 accepts | Refused before any package is fetched; the run directory is removed, and a removal that fails is reported beside the refusal |
| R13 | A builder reports another boot id | Refused before any package is fetched in it; the clean-up of check 7 (§3) follows, and each failure in it is reported beside the refusal (R25) |
| R14 | Second run while one is active, the mark not replaced | Second refused; the first finishes |
| R15 | Wrong package hash | Stops before install |
| R16 | Builder still running at commit | Stops; no image |
| R17 | Pinned package installed at the wrong version | Stops before any service starts |
| R18 | Pinned package of the wrong architecture | Stops before any service starts |
| R19 | Second row for a pinned package | Stops before any service starts |
| R20 | Pinned package half-installed | Stops before any service starts |
| R21 | Another package added, or one of the base image's changed | Stops before any service starts |
| R22 | An older cell image is present under any name | Never started |
| R23 | Object with our name but another label | Reported and kept |
| R24 | An engine call hangs, or a process keeps its output open | Ends at the deadline, and still cleans up |
| R25 | A failure at any step after the first object is created | Every object made so far is removed; a failed removal is reported beside the first failure |
| R26 | A server never answers | Fails within the deadline, and still cleans up |
| R27 | A coordinator never reaches recovery state 1f | Fails within the deadline, and still cleans up |
| R28 | `vos listaddrs` stays empty with exit 0 | Fails within the deadline, and still cleans up |
| R29 | `vos listaddrs` shows another address | Fails within the deadline, and still cleans up |
| R30 | A server answers without a version | Fails |
| R31 | An answer lacks the new volume | Fails |
| R32 | An answer claims the absent volume exists | Fails |
| R33 | An expected address or id is empty or malformed | Fails |
| R34 | A removal fails | The run fails, even if every answer was right |
| P1 | **Clean run on a marked machine** | **Passes, with a full record and nothing left but the base image** |

## 11. When the parked work comes back

Any one of these stops this design from being enough. The parked issue
(#463) must be settled first:

1. An image is kept, pushed, cached, or used by another run, or any workflow
   in this repository restores a cache. `[OWN]`
2. The machine holds a secret or a token that can write. `[OWN]`
3. The machine is shared or long-lived, or a cell stays up after the command
   ends. `[OWN]`
4. A package comes from outside the signed Debian snapshot. `[OWN]`
5. The macOS cell guard is built: it needs the guarded directory, the
   `latest` lock and the handoff record. `[ADR 0009 decision 5: Firm]`

Each of the first four removes something §2 or §9 relies on.

## 12. What this implements

ADR 0004, L40 (**Working**), point 1:

> 1. **Test cell:** a disposable Debian 13 fixture with OpenAFS 1.8.13.2
>    (Debian package 1.8.13.2-1) file, volume and database services
>    ([fileserver package](https://packages.debian.org/trixie/openafs-fileserver),
>    [database package](https://packages.debian.org/trixie/openafs-dbserver))
>    and MIT Kerberos 1.21.3 (package 1.21.3-5+deb13u1,
>    [KDC package](https://packages.debian.org/trixie/krb5-kdc)). The image
>    and exact package builds are pinned. Built and run under ADR 0001's
>    test-tool rule.

| Part of the point | Kept by | Shown by |
|---|---|---|
| Disposable | §3, §4 step 9, §6 | §10: R1 to R14, R23 to R25, R34, P1 |
| The file, volume and database services at that build | §4 steps 3 to 8, §5 | §10: R17, R30, P1 |
| "The image and exact package builds are pinned" | The base image by digest, every package by version and SHA-256 (§4 steps 2 and 3, §5). The finished image is built in the run and is not pinned: it is started only by the id its own commit returned | §10: R15, R17 to R22 |
| MIT Kerberos | Not here: #353 (§1) | — |

L40's points 2 to 6, and ADR 0004's O48, are not implemented here. Point 2's
lasting guest needs #463 first (§11, trigger 3).

Revisit if, from L40: "the maintained OpenAFS 1.8 line moves on (the fixture
follows it, and the minimum tested patch level is published), or a layer's
documented freshness bound changes." Also when any trigger of §11 fires.

## 13. Sources

| Id | Kind | Source, date, locator | Used in |
|---|---|---|---|
| T1 | OBSERVED (EXECUTED) | Bring-up measurement, 2026-12-22, commit `b92611d3`: Debian's OpenAFS 1.8.13.2-1 packages in containers, Ubuntu 24.04 x86_64, Docker 29.1.3, no real client. [Entries](../reviews/evidence/269/cell-bring-up.txt), [what was run](../reviews/evidence/269/README.md#bring-up-measurement-of-the-test-cell) | §3 to §5, §8, §13 |
| T2 | OBSERVED (EXECUTED) | The first run, 2026-12-22, commit `57443038`, same kind of machine. [Entries](../reviews/evidence/269/cell-bring-up-first-run.txt) | §4, §7 |
| T3 | DECISION | [ADR 0004](../adr/0004-architecture-2-os-layers.md), L40, points 1 and 2 | §1, §4, §12 |
| T4 | DECISION | [ADR 0009](../adr/0009-bind-macos-cell-host-guard-to-directory-descriptors.md), decision 5 (Firm) | §11 |
| T5 | OWN | The choices: the machine check, the order of the checks, ownership, the record, the limits. The platform facts they rest on are T1, T2 or Q1 to Q7 | §2 to §11 |
| T6 | OBSERVED (EXECUTED) | Machine facts, 2026-12-23, one run: Ubuntu 24.04 x86_64, Docker 29.1.3 and Podman 4.9.3 from Ubuntu's own packages, on two virtual machines. [Entries](../reviews/evidence/269/cell-machine-facts.txt), [what was run](../reviews/evidence/269/README.md#machine-facts-of-the-test-cell) | §3, §13 |
| T7 | OBSERVED (EXECUTED) | Machine facts and one run of `cell pin`, later on 2026-12-23, program at commit `c56ab950`, on two more machines of the same kind. [Entries](../reviews/evidence/269/cell-machine-facts-2.txt), [what was run](../reviews/evidence/269/README.md#second-measurement) | §3, §6, §8, §13 |
| T8 | OBSERVED (EXECUTED) | `cell smoke` in four situations, five starts of the program, 2026-12-23, commit `c56ab950`, on the first machine of T7: no mark, clean, two at once (two starts), killed. [Entries](../reviews/evidence/269/cell-smoke.txt), [what was run](../reviews/evidence/269/README.md#runs-of-cell-smoke) | §6, §8, §10 |

No other implementation's source was read for this.

**Platform facts.** The change that builds a check records its measurement
first, on Linux. "Holds" is for the runs of T6 and T7 that the row names.

| Id | Fact | Used in | Measurement | State |
|---|---|---|---|---|
| Q1 | The boot id differs after a restart | §3, the mark and check 2 | Read it, restart the machine, read it again | Holds: OBSERVED, over one restart in each of T6 and T7 |
| Q2 | Docker puts `/.dockerenv` in a container, and Podman `/run/.containerenv` | §3, check 3 | Look for both in a container of each engine | Holds: OBSERVED, T6 and T7. Each engine makes only its own file |
| Q3 | An exclusive `flock` on a file opened only for reading, by a user who may not write it, keeps a second one out | §3, check 5 | Take it from two processes | Holds: OBSERVED, T6 and T7, in both orders, with two users |
| Q4 | What the version call names as the server, for Docker and for Podman behind a `docker` command | §3, check 6 | Record both | OBSERVED, T6. Docker: the platform name is empty; the components are `Engine`, `containerd`, `runc`, `docker-init`, in that order. Podman: neither field exists, and each separate call for one ends with exit 125 |
| Q5 | A container on a second machine reports that machine's boot id, not the first one's | §3, check 7 | Compare them | Holds: OBSERVED, T6, for one container, asked on its own machine. No remote connection was tried |
| Q6 | The call of check 6 gives an acceptable reply for Ubuntu's Docker, and a refused one for Podman behind a `docker` command and for a Docker client on Podman's socket | §3, check 6 | Run that call on each of the three | Holds: OBSERVED, T7. Docker: `29.1.3 "Engine"`. Behind a `docker` command: exit 125. On the socket: `4.9.3 "Podman Engine"` |
| Q7 | Asked for the id of a container, a network or an image that was removed, the engine fails and says that there is no such object | §6 | Remove one of each by its id, and ask for that id | Holds: OBSERVED, T7, for one of each: exit 1, one newline, and `error: no such object: ` with the id as error output |

## 14. Review

[Review record](../reviews/2026-12-22-269-test-cell-design.md).
