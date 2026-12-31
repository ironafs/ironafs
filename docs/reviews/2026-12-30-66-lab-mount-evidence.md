<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Lab mount evidence for idle service (#66)

Class S. This page records the evidence for [ADR 0015](../adr/0015-callback-admission.md)
rows 1, 1a and 2 and [first-read-only-mount.md](../specs/first-read-only-mount.md)
sections 5.10 and 5.11 on the exact revision built for the closed lab.
It follows the form of the
[earlier renewal](2026-12-28-613-lab-mount-evidence-renewal.md) and the
[first lab mount page](2026-12-28-591-lab-mount-evidence.md).

## Summary for the decision

- **What may run:** `ironafs-rx-mount` built from `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (SHA-256 `eebe5da4b0085eb7ade53221879b54af72bf977ff5daf87abe0d848e9ed9ec5a`), read-only, anonymous, one or two named RW volumes, in the isolated lab on synthetic data only. Decision: see [Review](#review).
- **What was shown on this code:** full local check (4,450 tests) and CI run `52815019316` on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (58 kernel cases on four Linux systems, 59th quiet-minute case on Ubuntu 24.04 x86-64; two further kernel cases are scheduled in both CI workflows at `2d00ae0aa2d8eb4b9da765631317190a52b2881f` and await this change's pull request CI); 91 of 91 recorded plants in `tests/planted-defects.txt` (`4fdb5bb98f51c451850d93d54cdfcc47b65c8969`); 171 of 171 local macOS Arm64 plants (154 on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`, 15 on `bc8bcab47e798020b5534fe0065b2f409ffa88ab`, and 2 on `bf156d81a881f6d9af0670de04129de057cd2fb7`); 10 of 10 Linux Arm64 container plants (`4fdb5bb98f51c451850d93d54cdfcc47b65c8969`); 45 of 45 hosted Linux kernel plants caught with 12 of 12 unmodified controls passing in GitHub Actions run `52847926242` on `913cc84cd64405d14ae2a2ac4432253ae3b9be3c` (42 prior faults — with `S02-notice-before-pipe` scoped to `io::pipe()` failure — plus 3 new start-failure faults), plus 60 of 60 F98e/F98f rounds and 12 of 12 controls on four systems; the `x86_64-unknown-linux-musl` release kernel run in `52847926242` (61 of 61 cases on Ubuntu 24.04 (`Linux 7.0.0-1020-azure`) with 241 wait returns and `11.6 ms` owner CPU in the quiet minute, 60 of 60 on Ubuntu 26.04 (`Linux 7.0.0-1021-aws`), F60 parent exit `1.12 ms` and child exit `1.14 ms` after `SIGKILL` on 24.04 vs 100 ms limit); real ACPI S3 suspend while serving in a disposable KVM guest (Ubuntu 24.04, kernel `6.8.0-155-generic`, x86-64, GitHub Actions run `52864297961` at `75cfb46af081b727e2e57bed6eb3fb796f3662fd`, 11 of 11 cases including 5 caught faults); the F98a finite model (32 of 32 faults, [#555](evidence/555/README.md)); and the external cut F61 on kernel `6.12.122+deb13-amd64` (2026-12-27, outside the client program).
- **What stays open:** the readers found the three rows met (see [Review](#review)). Each run still needs the owner's approval.
- **What is not a condition of an isolated lab run:** target-kernel direct-I/O mapping settlement (`first-read-only-mount.md` §5.11 point 2: a kernel with unsettled mappings does not qualify for use, which is why only isolated tests on synthetic data are allowed); the kernel UDP drop counter and network observer (ADR 0015 "Prerequisites"); dynamic step-b memory accounting (#633); and real-server loss measurement.
- **What each lab run owes:** arming and recording the external network cut (F61) on an independent clock with margin before the end, owner approval, host and network isolation, synthetic data, per-run host UUID disposal, and real-server traffic capture.

- **Build under test:** `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`
- **Previous evidence build:** `836dd6c29aa3724afca43445bd3ec242e72bde28`
  (its squash commit on `main` is `b8adbac89b3890241eaaf23d9cace75b403b350f`)
- **Program SHA-256:** `eebe5da4b0085eb7ade53221879b54af72bf977ff5daf87abe0d848e9ed9ec5a`
- **Toolchain:** `rustc 1.100.0 (0ef1bc386 2026-11-09)`
- **Build command:**
  `cargo build --release --locked -p ironafs-rx-lab --bin ironafs-rx-mount --target x86_64-unknown-linux-musl --config 'target.x86_64-unknown-linux-musl.linker="rust-lld"'`

Program files have not changed since `a00f8ea9f6df5fc7a3d31767a00eb26fd4768d1c`.
Between that commit and `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`, only
tests, a test fixture, CI workflows, `xtask` and documentation changed
(pull request #663, [review record](2026-12-30-66-lab-mount-cases.md)).
No program file changed after `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`
either (`git diff --stat 4fdb5bb98f51c451850d93d54cdfcc47b65c8969 HEAD`
touches only tests, one test fixture, CI workflows, `crates/xtask`,
`tests/planted-defects.txt` and documentation): `2b4dddc86b2bdabf26c4f63b07ce2d087bd66f5c`
added the line-325 fix and documentation; `4dd75188f0ee0129b95d439431135fd3b259d93a`,
`d4671e0d59a3a8dd7e940eeba3d9a0fa8772cf4d` and
`6f33dbcb5c048e35e1cec07522be1f3127b0c078` added tests and updates to
`socket_child.rs`; `4d36b96f` updated this page;
`bc8bcab47e798020b5534fe0065b2f409ffa88ab` added the remaining tests and
fixture checks; `2d00ae0aa2d8eb4b9da765631317190a52b2881f` scheduled the two
new kernel cases in both CI workflows and `crates/xtask`; `913cc84cd64405d14ae2a2ac4432253ae3b9be3c`
changed how the two new kernel tests report a failed start and moved one check
from the peer thread to the test; and `bf156d81a881f6d9af0670de04129de057cd2fb7`
added two client unit tests and two rows in one device unit test. No kernel
test changed after `913cc84cd64405d14ae2a2ac4432253ae3b9be3c`, so kernel tests
and hosted run `52847926242` stay on `913cc84cd64405d14ae2a2ac4432253ae3b9be3c`,
while the last unit tests are on `bf156d81a881f6d9af0670de04129de057cd2fb7`.
Every program file at `bf156d81a881f6d9af0670de04129de057cd2fb7` is
byte-for-byte identical to `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`.

## 1. Program difference

The table lists every changed, added or removed program file and manifest
between `b8adbac89b3890241eaaf23d9cace75b403b350f` (the squash of
`836dd6c29aa3724afca43445bd3ec242e72bde28`) and
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` across the thirteen workspace
crates compiled into `ironafs-rx-mount` on Linux. Source paths below
`crates/` omit that prefix. `rust-toolchain.toml`, `.cargo/config.toml`
and `ironafs-xdr` are unchanged. Non-production files (tests, Miri-only
stand-ins and `ironafs-rx-list`) are omitted from this table.

| Program file or group | Status | Change and issue |
|---|---|---|
| `Cargo.toml`, `Cargo.lock` | M | Add `ironafs-budget` (#633, #662) and `ironafs-clock` (#498) to the workspace, plus `ironafs-os` in `ironafs-net` (#626) and `ironafs-budget` edges in `ironafs-vfs`, `ironafs-rx`, `ironafs-client` and `ironafs-rx-lab`. |
| `ironafs-budget/Cargo.toml`, `src/lib.rs`, `src/sorted_map.rs` | NEW | Implement the process byte account (`Account`, `PROCESS_BYTES`, `Reservation`, `Allocation`, `fixed_vec`, `fixed_queue`, `allocate`) (#633, #662). Move `SortedMap` here from `ironafs-client/src/mount_tables/sorted_map.rs` and add fixed capacity funding (#662). |
| `ironafs-clock/Cargo.toml`, `src/lib.rs`, `src/driver.rs` | NEW | Move the production clock driver from `ironafs-rx-lab/src/clock.rs` into its own crate (#498), with #497 multi-clock fault detection in `wait`. |
| `ironafs-time/src/instant.rs`, `src/lib.rs`, `src/seam.rs`, `src/wait.rs` | M | Sample all three clocks and check doubt on every wait check (`Deadline::evaluate_wait`) (#497); update clock docs for `ironafs-clock` (#498), boot-clock request deadlines (#553/#240/#67) and the `Waker` callback contract (#66). |
| `ironafs-os/sites.json`, `src/lib.rs`, `src/clock.rs` | M | Register and export row 30 (`linux-poll-read`, #626) and row 31 (`linux-poll-mount`, #632); update `OsClock::Boot` doc (#553/#240/#67). |
| `ironafs-os/src/poll_read.rs`, `src/linux_poll_read.rs`, `src/linux_poll_read/abi.rs`, `abi/foreign.rs` | NEW | Add the 1 ms single-socket Linux `poll_read` wrapper and C ABI declarations (#626); share layout checks (#632). |
| `ironafs-os/src/linux_poll_layout.rs`, `src/poll_mount.rs`, `src/linux_poll_mount.rs`, `src/linux_poll_mount/abi.rs`, `abi/foreign.rs` | NEW | Add the 1–250 ms multi-descriptor Linux `poll_mount` wrapper over 3 or 4 descriptors and shared compile-time `pollfd` layout proof (#632). |
| `ironafs-net/Cargo.toml`, `src/lib.rs`, `src/udp4.rs` | M | Depend on `ironafs-os` on Linux; add `Udp4::wait_read` (#626) and `Udp4::wait_mount` / `wait_mount_with` passing three descriptors with the fourth set to `None` (#66). |
| `ironafs-vfs/Cargo.toml`, `src/lib.rs`, `src/error.rs`, `src/name.rs` | M | Re-export byte-account types and `WallTime` (#503, #633, #662); map `ReserveError` to `VfsError` (#633); add non-allocating `Name::check` for saturated FUSE `LOOKUP` validation (#662). |
| `ironafs-config/src/lib.rs`, `src/schema.rs`, `src/schema/{catalogue,diagnostic,reader,value}.rs`, `src/schema/policy.rs`, `policy/{composition,envelope}.rs` | M / NEW | Add whole-delivery multi-file policy evaluation (#93). Linked via `ironafs-client`; not called by `ironafs-rx-mount`. |
| `ironafs-proto/src/codec.rs`, `src/codec/fs.rs`, `src/codec/fs/bulk.rs`, `src/error.rs` | M / NEW | Add `fs.inline_bulk_status` request encoding, reply decoding and errors for listing kinds (#625). |
| `ironafs-rx/Cargo.toml`, `src/rpc.rs`, `src/packet.rs` | M | Add `ironafs-budget` (#662); add `NotSentCause::SocketGap` (#66); add single-decode borrowed `Packet` prefix inspection for before-drop counting (#631). |
| `ironafs-rx/src/machine.rs`, `src/machine/{call,types}.rs` | M | Add `Input::ReadFrame` (#631); update call expiry and clock-fault handling (#497, #66); replace B-trees with capped `SortedMap`, add `Machine::with_safety` funding the 4,160-slot ACK queue, `identities_spent` and `OpenError::Allocation` (#662). |
| `ironafs-rx/src/acceptor.rs` | M | Generalise `Acceptor` for connection-scoped idle mode (`IdleConnectionKey`, `IdleConnection`, `EmptyReceive`, `IdleReady`, boot-clock `ReplyExpiry`, `new_idle`, `connection_retired`, `tick_doubt`, `clock_fault`, attempt-time quota stamping) (#66); add `Acceptor::with_safety` funding the 4,096-entry slot table (#662). |
| `ironafs-fuse/src/opcode.rs`, `src/request.rs`, `src/session.rs`, `src/reply.rs`, `src/wire.rs` | M | Encode signed pre-1970 seconds in `statx` and refuse them in `fuse_attr` (#503); split READDIR fit count from encoding (#625); replace pending `BTreeSet` with funded `DirectSession` `SortedMap`, reserve slot 4,096 for serial terminal/malformed replies, validate saturated `LOOKUP` without allocating `Name`, and add the 16-byte terminal reply workspace (#662). |
| `ironafs-fuse/src/driver.rs`, `src/driver/{answer,convert,direct,driver_support,encoding}.rs` | M | Inject post-fit listing kinds before encoding (#625); handle pre-1970 time refusals (#503); add idle `DirectCore` methods (`idle`, `turn`, `stopped`, `stop`), `DirectEnded`, `StopCause`, nonblocking `WouldBlock`/`EINTR` handling, `Device::waiting`/`stopping` hooks, single shutdown order and `serve_direct_blocking` (#66); add funded `DirectStorage` and `serve_direct_prepared` (#662). |
| `ironafs-client/Cargo.toml`, `src/lib.rs`, `src/datagram.rs` | M | Add `ironafs-budget` (#662); add `WaitRead` (#626) and `MountEvents`, `WaitMount`, `IdleStep`, `IdleWaitFailure`, `OwnerStop`, `MountStopped` (#66); remove caller-supplied identity question export (#631). |
| `ironafs-client/src/mount.rs`, `src/mount/{error,operations}.rs` | M | Add `directory_kinds` and entry-ID retention (#625); map `NotSentCause::SocketGap` to `Stale` without lasting refusal (#66); add `MountStopped`, `idle_step`, `turn`, `check_idle`, `stopped`, `stop`, arrival-deadline retention across ordinary stops and reservation discard on stop (#66). |
| `ironafs-client/src/mount_tables.rs`, `src/mount_tables/{chains,handles,listing,nodes}.rs` | M | Build pages with unknown kinds until post-fit lookup (#625); remove local `sorted_map.rs` and import `SortedMap` from `ironafs-budget` (#662). |
| `ironafs-client/src/owner.rs`, `src/owner/callbacks.rs` | M / NEW | Add `ReadWait` pacing (#626), `KindRecords` (#625), fixed `IDENTITY_QUESTION` (#631), `with_idle_service`, `Callbacks` wrapper, `OwnerStop`, `stopped`, `request_stop`, `network_changed` and `closing_clean` (#66); replace `links` `BTreeMap` with `SortedMap`, add `Owner::with_safety` and separate `OpenRefusal::Allocation` from identity exhaustion (#662). |
| `ironafs-client/src/owner/idle.rs`, `src/owner/idle_wait.rs` | NEW | Hold idle-service run-wide count, doubt/episode/loss/change/1 s socket-gap accounting, `EmptyReceive` storage, `OwnerStop` rank precedence, `Owner::idle_step` with 250 boot-ms UDP schedule, bounded UDP-error receive retries and 1 ms `short_pause` (#66); guard against post-funding callback replacement (#662). |
| `ironafs-client/src/owner/kinds.rs` | NEW | Implement `KindRecords`, `fs.inline_bulk_status` batching, 1 s / half-interval kind deadline, deferred retirement and skip memo (#625); handle `SocketGap` and stop classification (#66); add `KindRecords::fixed` funding the 64-entry failure queue (#662). |
| `ironafs-client/src/owner/{calls,listing,send_limit,transport}.rs`, `src/owner/listing/crossing.rs` | M | Add 1 ms Linux socket wait and pacing (#626); wire listing kinds and deferred kind-call retirement (#625); add `Packet`-based `before_drop` and `raises_first_read_count` (#631); wire idle turns, freshness/expiry guards, post-attempt quota stamping, zero-receive restart cap, interruption pacing, `SocketGap` startup-repeat preservation, unified clock-fault/stop ordering and `ListingError::Allocation` (#66, #662). |
| `ironafs-rx-lab/Cargo.toml`, `src/lib.rs`, `src/link.rs`, `src/service.rs`, `src/listing.rs` | M | Add `ironafs-clock` (#498) and `ironafs-budget` (#662); delete `src/clock.rs` (#498); add `wait_read` on `Link` (#626) and `MountLink` over `Udp4::wait_mount` with `O_NONBLOCK` check and stop-byte resolution (#66); drop caller-supplied identity question from `Identity` (#631). |
| `ironafs-rx-lab/src/model.rs`, `src/model/{kernel,tree}.rs` | M | Serve `fs.inline_bulk_status` and add nested 128-name directory fixtures (#625); switch to `ironafs-clock` (#498). |
| `ironafs-rx-lab/src/mount/nonblocking.rs`, `src/mount/stop.rs` | NEW | Define `LINUX_O_NONBLOCK`, `/proc/self/fdinfo` parser and C11 target-header proof generator; implement `StopWatch`, `StopReader`, `StopWriter`, `channel` (#66) and `reserve_watch` (#662). |
| `ironafs-rx-lab/src/mount.rs`, `src/mount/{adapter,helper,limit,linux}.rs`, `src/mount/linux/timed.rs` | M | Wire `directory_kinds` (#625) and `ironafs-clock` (#498); switch `RunMode::Lab` to `open_fuse_nonblocking`, `stop::channel`, `MountLink`, `with_idle_service`, `serve_idle`, `Serving::Idle` watchdog and `idle_exit` (#66); fund startup safety storage against `PROCESS_BYTES` with fixed mutex/condvar watchdog and inline `ServeError` (#662); check `SIGCHLD`, move mount-table parsing and detach loops into `parent.rs`, redirect detach stdio to `/dev/null`, and report verdicts via `finish_mount_result` (#661). |
| `ironafs-rx-lab/src/mount/parent.rs` | NEW | Implement nonblocking timed-parent supervision, `SIGKILL` before `umount --force --lazy`, two-clock `WaitBudget`, whole-table `/proc/self/mountinfo` checks, `SIGCHLD` disposition check and bounded ordinary/untimed detach (#661). |
| `ironafs-rx-lab/src/bin/ironafs-rx-mount/{main.rs,linux.rs,linux/fixture.rs}` | M | Use `ironafs_clock::pause` (#498); add early-mark fixture mode, write `signals/end`, format timed-parent failures with `report_timed_verdict`, and exit via `finish_mount_result` (#661). |

## 2. What the mount can meet now, and old evidence that no longer counts

Four additions change what `ironafs-rx-mount mount-lab` can meet and do on a
live Linux run:

1. **Idle service (#66, #631, #632, #625, #626).** Between FUSE requests, the
   lab child now opens `/dev/fuse` with `O_NONBLOCK` and waits on one bounded
   Linux `poll_mount` call (1 to 250 ms) over the device, the UDP socket and
   the stop channel. It checks the UDP socket at least every 250 boot ms,
   counts socket receive errors and time/doubt/gap events, and answers eligible
   single-packet fileserver identity (65538) and reset (213) calls while no
   request of its own runs, using connection-scoped `Acceptor::new_idle` with
   fresh `< 1 s` empty-receive evidence and a 60 s boot-clock expiry. It leaves
   other calls (such as procedure 205) and ineligible calls unanswered. Before
   decoding or dropping any datagram, it applies the strict packet table of
   #631. During requests, it may also pause up to 1 ms in `poll_read` when due
   timers are at least 10 ms away (#626) and fetch optional listing kinds via
   `fs.inline_bulk_status` (#625).
2. **The stop (#66).** `serve_direct`, `MountRunner` and `Owner` enforce one
   shutdown order: re-arm the awake helper via `Device::stopping`, finish or
   discard in-hand work, enter `Closing`, revoke permits, purge queued ACKs
   and callback replies, and close the UDP socket before writing at most one
   owed ordinary device reply. On the idle-service owner, a failed full clock
   sample, a `ClockFailed` wait (including a doubt rise alone), an exhausted
   count or period, or a needed rebind is a **terminal stop**. Without a lab
   send limit, a clock failure gives both Rx roles `ClockFault` and latches the
   veto, while exhaustion and rebind cancel active work and close without
   writing any held reply. Under `SendLimit`, `record_clock_fault` calls
   `ProcessLimit::cutoff()` (`abort()`) before delivering `ClockFault` to Rx.
   Clean exit requires `DeviceEnd` or `Destroy` with clean `Closing` and every
   write accepted.
3. **The timed parent (#661).** The parent no longer blocks in `child.wait()`.
   Before opening `/dev/fuse`, it checks `/proc/self/status` `SigIgn:` so
   `SIGCHLD` is not ignored. During a timed run it polls child exit without
   blocking and checks the boot-clock sending mark. At the mark (or on a parent
   clock fault or boot doubt), if the child is still present, it requests
   `SIGKILL` without waiting and runs `umount --force --lazy` only after
   checking the whole `/proc/self/mountinfo` table against the recorded mount
   ID, path, type, source and absence of child mounts. Two-clock `WaitBudget`
   bounds ordinary and forced detach (10 awake seconds per attempt, capped by
   the boot end while boot time is valid and undoubted), names any unreaped
   command or child, and preserves exit status 1 even if stderr fails.
4. **The byte account (#633, #662).** Before the mount serves, the child
   creates one `Account` (`PROCESS_BYTES`) and funds fixed startup safety
   storage against it: `DirectStorage` (receive buffer, 4,096-slot
   `DirectSession` reserving slot 4,096 for serial terminal/malformed replies,
   16-byte terminal reply workspace, 1,024-entry handle table), `Owner::with_safety`
   (64-entry `KindRecords`, 4,160-slot Rx ACK queue, 4,096-slot Rx acceptor
   table), `WatchdogStorage` (fixed mutex/condvar replacing `sync_channel`),
   and `stop::reserve_watch`. B-trees in Rx, the client owner and the FUSE
   session are replaced by capped `SortedMap` tables.

Because of these changes, the following evidence from the
[first page](2026-12-28-591-lab-mount-evidence.md) and the
[renewal](2026-12-28-613-lab-mount-evidence-renewal.md) no longer counts for
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969`:

- **The earlier revision validity guard** (`836dd6c2`) fails; ADR 0015 requires
  evidence on the exact revision that runs.
- **All "silent while idle" claims, tests and plants** (`mount_lab_lists_stats_reads_without_answering_an_idle_call`,
  `idle-answered`, `L02`, `L62`, `limited_mount_drops_idle_identity_and_counts_a_possible_break`):
  `RunMode::Lab` now answers eligible 65538 and 213 calls between requests.
- **Old pre-drop packet-counting evidence and plants** (`A05`, `E04`, `L08`,
  `L49`, `before_drop_counts_possible_starts_except_the_exact_question`):
  replaced by `Packet` and `raises_first_read_count` (#631, #66).
- **Old F1, F2 and F36 fault-reply outcomes** (`TimedOut` or `Stale` replies on
  sample failure or count exhaustion): replaced on the idle-service owner by
  terminal stops with no device write (`first-read-only-mount.md` §5.10 point 3).
- **Old blocking-loop, watchdog and parent-wait evidence** for `serve_lab`
  (`Ended`, blocking `serve_direct`, `sync_channel` helper, blocking
  `child.wait()`): `RunMode::Lab` now runs `serve_idle`, `DirectEnded`,
  `Serving::Idle` with `WatchdogStorage`, `finish_stop` and `mount/parent.rs`.
- **Old clock-file citations** (`crates/ironafs-rx-lab/src/clock.rs`): moved to
  `crates/ironafs-clock/src/driver.rs` (#498) and updated for multi-clock wait
  faults (#497).
- **Old real-server observations** (`836dd6c2`, 2026-12-28): they ran a
  different binary without idle service, listing kinds, the timed parent or
  funded fixed storage. (By contrast, the 2026-12-27 synthetic external-cut
  recordings `mount-sender-1`, `mount-queued-1`, `mount-suspended-2` and red
  run `mount-late-1` in [2026-12-28-591-lab-mount-evidence.md](2026-12-28-591-lab-mount-evidence.md)
  are made outside the client program by the lab cut scripts and still stand;
  each live run arms and records the cut anew.)
- **Old `RunMode::Models` socket-cutoff tests**: the socket cutoff and
  parent-death kernel tests have been moved onto `RunMode::Lab` (#661) and
  re-verified with new hosted plants.

## 3. Case-by-case evidence (ADR 0015 rows 1, 1a and 2)

Every local plant number refers to the [Local fault appendix](#7-local-fault-appendix),
run on macOS Arm64, 2026-12-30: `local 1` to `local 77` caught 77 of 77 on
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969`; `local 101` to `local 121` caught
21 of 21 on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`; `container 201` to
`container 210` (Linux Arm64 container without a network, 2026-12-30) caught
10 of 10 on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`; `local 301` to
`local 343` caught 43 of 43 on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`;
`local 351` to `local 364` caught 14 of 14 (13 on
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969`; `358` in revised form caught
again on `bc8bcab47e798020b5534fe0065b2f409ffa88ab`); `local 371` to `local 373` caught 3 of 3 again on
`bc8bcab47e798020b5534fe0065b2f409ffa88ab`; `local 381` to `local 391`
caught 11 of 11 on `bc8bcab47e798020b5534fe0065b2f409ffa88ab`; and
`local 392` and `local 393` caught 2 of 2 on
`bf156d81a881f6d9af0670de04129de057cd2fb7` (171 of 171 local macOS Arm64
plants in total: 154 on `4fdb5bb9`, 15 on `bc8bcab4` and 2 on `bf156d81`).
All 91 of 91 recorded guards in
`tests/planted-defects.txt` were caught via `cargo xtask plant` on
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (local run on macOS Arm64,
2026-12-30, after correcting constant overflow at line 325). Hosted plant
names refer to GitHub Actions run `52847926242` on Ubuntu 24.04 x86-64 at the
tests of `913cc84cd64405d14ae2a2ac4432253ae3b9be3c` (program files equal
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969`), where 12 of 12 unmodified
control runs passed (before and after across six shards) and 45 of 45 faults
were caught (the 30 older hosted faults from run `52810754360`, re-run on the
final tests, plus `401`–`403`, nine startup and idle faults with
`S02-notice-before-pipe` scoped to `io::pipe()` failure, and three new
start-failure faults). Real ACPI S3 suspend while serving ran in GitHub Actions
run `52864297961` at `75cfb46af081b727e2e57bed6eb3fb796f3662fd` (11 of 11 cases, including 5 caught faults; see
section 4). Passing Linux suites refer to CI run `52815019316` on
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (58 + 1 cases) and the musl
release kernel run in `52847926242` on `913cc84cd64405d14ae2a2ac4432253ae3b9be3c` (61 + 60 cases).

### Group A: F56, F57, F58, F59, F60 and F61

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| A.F56.1 | Handoff refuses regressed or doubtful boot time, `start > now`, `now >= mark`, `mark >= end` and missing parent pipe before serving | `crates/ironafs-rx-lab/src/mount/limit/tests.rs`: `handoff_requires_order_and_a_clean_sample`; `crates/ironafs-rx-lab/src/mount/tests/kernel/cutoff.rs`: `refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Recorded `tests/planted-defects.txt` lines 513–532 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; CI `52815019316`) |
| A.F56.2 | Handoff refuses broken maximum total duration (`end - start > total`) alone | `crates/ironafs-rx-lab/src/mount/limit/tests.rs`: `handoff_refuses_each_bound_independently`; `cutoff.rs`: `refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Recorded `tests/planted-defects.txt` line 499 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F56.3 | Handoff refuses broken minimum detach reserve (`end - mark < reserve`) alone | `crates/ironafs-rx-lab/src/mount/limit/tests.rs`: `handoff_refuses_each_bound_independently`; `cutoff.rs`: `refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Recorded `tests/planted-defects.txt` line 506 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F56.4 | `disable_dumps` failure refuses startup before serving; valid child is non-dumpable | `crates/ironafs-rx-lab/src/mount/limit/tests.rs`: `dump_suppression_failure_refuses_to_start`; `cutoff.rs`: `refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Recorded `tests/planted-defects.txt` line 646 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F56.5 | Valid shortened times cap startup, request, drain and call deadlines and waits at the mark, including across suspend | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `silent_mount_start_caps_its_call_at_the_sending_mark`, `lab_mount_deadline_and_outgoing_poll_use_the_earlier_bound`, `lab_poll_wait_ends_at_the_boot_mark_across_suspend`, `lab_deadline_construction_checks_its_own_sample_before_returning_or_waiting`, `lab_poll_reaches_the_boot_bound_during_suspend_without_advancing_awake_time`; `crates/ironafs-client/tests/it/idle_wait.rs`: `f96b_pause_ends_on_the_boot_mark_under_one_millisecond` | Recorded `tests/planted-defects.txt` line 667, `local 301` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.1 | Owner refuses wrong role, address or port before transport for both server kinds; lab roles require distinct endpoints | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `lab_owner_refuses_wrong_role_address_and_port_before_the_transport`; `crates/ironafs-rx-lab/src/mount/lab/tests.rs`: `refuses_each_invalid_endpoint_in_either_role`; `crates/ironafs-rx-lab/tests/it/link.rs`: `neither_guard_hands_packets_to_the_wrong_address_or_port_for_either_server` | Recorded `tests/planted-defects.txt` lines 660, 674; `local 114` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.2 | Socket layer independently refuses wrong address or port against the two fixed endpoints | `crates/ironafs-net/src/udp4/tests.rs`: `a_checked_send_refuses_wrong_address_wrong_port_and_late_time`; `crates/ironafs-rx-lab/tests/it/link.rs`: `neither_guard_hands_packets_to_the_wrong_address_or_port_for_either_server` | `local 115` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.3 | First DATA checks owner and socket clocks before and after; `WouldBlock` waits for a fresh checked attempt without hand-off or hint | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `lab_socket_clock_refusal_stops_without_a_possible_handoff_or_hint`, `lab_owner_clock_checks_first_data_and_both_sides_of_answer_preparation`, `lab_blocked_first_data_uses_a_fresh_checked_attempt` | `local 38`, `local 40`, `local 302` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.4 | First DATA / outgoing send OS error or interruption: one same-hold repeat rechecking owner and socket clocks; refusal after indeterminate send preserves possible hand-off (`NoReply`) | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `lab_same_hold_repeat_rechecks_owner_after_error_or_interruption`, `lab_refusal_after_an_indeterminate_send_preserves_possible_handoff`, `refused_repeat_preserves_possible_data_handoff_and_ticket`, `destination_refusal_after_late_attempt_keeps_the_ticket_and_cause`; `crates/ironafs-net/src/udp4/tests.rs`: `a_checked_send_samples_around_one_attempt_even_on_interruption` | `local 40`, `local 303` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.5 | Pace ACK checks owner and socket clocks before and after, drops on `WouldBlock`, retries once on OS error with recheck, and does not send on an expired call | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `pace_ack_drops_on_would_block_and_retries_once_on_os_error`, `lab_pace_ack_checks_the_owner_and_socket_clock`; `crates/ironafs-client/src/owner/transport/tests.rs`: `silence_at_the_ack_guard_ends_the_call_before_its_later_deadline` | `local 304`, `local 360` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.6 | Reason-8 completion ACK checks owner and socket clocks before and after; refused final ACK ends crossed read without retrying; stops at mark on loopback sockets | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `lab_final_ack_checks_the_owner_and_socket_clock`, `lab_refused_final_ack_ends_a_crossed_read_without_retrying`; `crates/ironafs-client/tests/it/idle.rs`: `f96a_failed_completion_ack_guard_and_incoming_post_are_terminal`; `crates/ironafs-rx-lab/tests/it/link.rs`: `lab_loopback_drains_idle_input_and_stops_the_final_ack_at_the_mark` | `local 305`, `local 359` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.7 | Incoming server answer: before preparing, the owner checks destination and time (sponsored replies also recheck before `send_checked`); directly before the socket attempt, the socket layer checks the endpoint and calls the owner's hook inside the guarded send, which takes one newer clock sample and checks mark, expiry and freshness — so with idle service the owner's second clock check and the socket layer's are one sample, with nothing between it and the attempt; socket refusal drops the preparation without committing; an attempted answer is accounted before cutoff | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `lab_owner_clock_checks_first_data_and_both_sides_of_answer_preparation`, `lab_socket_refusal_of_an_answer_drops_the_preparation`, `lab_attempted_answer_is_accounted_before_cutoff`, `idle_answer_refuses_at_the_checked_sockets_newer_sample`, `idle_answer_expires_at_the_checked_sockets_newer_sample`, `idle_answer_uses_one_owner_guard_sample_before_socket_checks`, `idle_reply_quotas_start_at_the_socket_attempt`, `destination_refusal_after_late_attempt_keeps_the_ticket_and_cause`, `refused_idle_answer_keeps_the_final_location_verdict` | `local 21`, `local 39`, `local 306` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.8 | Late or doubtful post-send sample (distinguishing mark vs end, boot doubt/regression) starts cutoff before repeating or reading; owner post-sample catches time after socket sample | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `lab_post_sample_stops_before_repeating_or_reading`, `lab_owner_post_sample_catches_time_after_the_socket_sample`, `lab_boot_regression_and_doubt_each_require_cutoff` | `local 38`, `local 40` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.9 | Destination refusal is terminal without counting a socket error hint | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `lab_destination_refusal_is_terminal_without_counting_a_socket_error`, `lab_owner_refuses_wrong_role_address_and_port_before_the_transport` | `local 114` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F57.10 | Outgoing ACK queue and drain bounds (`rx.md` §6 points 10–11: 4,160 ACKs / 270,400 B queue cap; 65 ACKs / 4,225 B per drain; at most 130 attempts / 8,450 B with one OS-error repeat, timer ACK first, identical repeat bytes) | `crates/ironafs-rx/src/machine/tests.rs`: `full_ack_queue_ends_the_call_instead_of_growing`; `crates/ironafs-client/tests/it/transport.rs`: `peer_flood_yields_at_read_batch_and_runs_due_work_first`; `send_limit.rs`: `pace_ack_drops_on_would_block_and_retries_once_on_os_error`, `idle_ack_drain_bounds_socket_attempts_and_octets` | `local 304`, `local 307` (`4fdb5bb9`); `local 381`, `local 382` (`bc8bcab4`) | Caught (local run on macOS Arm64, 2026-12-30; `304`, `307` on `4fdb5bb9`; `381`, `382` on `bc8bcab4`) |
| A.F57.11 | Idle-service mode (`with_idle_service`) exercise of F57 outgoing sends (wrong role/address/port, same-hold error/interruption repeat, blocked first DATA retry, pace ACK, reason-8 final ACK) | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs`: `idle_service_checks_outgoing_sends` | `local 371`, `local 373` (`bc8bcab4`) | Caught (local run on macOS Arm64, 2026-12-30, `bc8bcab4`) |
| A.F58.1 | Full idle receive queue refused before starting a call (accounted before discard, 1,024 drain limit) | `send_limit.rs`: `lab_fetch_refuses_a_full_idle_queue_before_starting_a_call`, `lab_idle_input_is_accounted_even_if_its_sample_trips_cutoff`; `crates/ironafs-client/tests/it/mount/idle.rs`: `limited_mount_refuses_a_full_idle_queue_without_sending`; `crates/ironafs-client/tests/it/mount/verdicts.rs`: `drains_are_bounded` | `local 34` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F58.2 | Late or idle data cannot answer or supply a ticket for a new request on either server | `send_limit.rs`: `lab_idle_data_cannot_answer_the_next_call_on_either_server`, `lab_begin_and_fetch_finish_overdue_closing_before_reading_idle_input`; `mount/idle.rs`: `limited_mount_cannot_use_idle_data_for_the_next_location_call`, `limited_mount_discards_matching_idle_file_data_on_the_kept_connection` | `local 36` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F58.3 | Without idle service: incoming server calls during drain are counted and discarded without routing or sponsorship | `send_limit.rs`: `lab_idle_queue_is_counted_and_drained_before_a_call_can_sponsor_it`; `mount/idle.rs`: `limited_mount_drops_idle_identity_and_counts_a_possible_break`; `crates/ironafs-client/tests/it/fences.rs`: `publication_drain_counts_hints_and_pre_lookup_drops_without_routing` | `local 36`, `local 308` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F58.4 | With idle service: incoming calls allowed replies only under Rx 5.10 point 11 (205 silent, 65538 answered while idle) | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs`: `mount_lab_answers_a_fileserver_call_while_idle`; `crates/ironafs-client/tests/it/idle.rs`: `a33_idle_answers_after_completion_and_retires_the_watermark_with_the_link` | hosted `F-accept-proc-205` (run `52847926242`, `913cc84c`); `local 12` (`4fdb5bb9`) | Caught (GitHub Actions `52847926242`, `913cc84c`; local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F59.1 | Mark during startup (held start and silent start): child aborts without core, pending request fails, detach proved before end, run fails | `crates/ironafs-rx-lab/src/mount/tests/kernel/cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` (`startup`, `silent-start`) | hosted `H1-mark-watcher-no-cutoff`, `H3-early-child-abort-1s`, `H7-skip-parent-sigkill` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| A.F59.2 | Mark during idle receive (models and real loopback sockets, before and after idle answer) | `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` (`idle`); `lab.rs`: `mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches` (`idle`); `lab_shutdown.rs`: `mount_lab_mark_ends_idle_child_and_detaches`, `mount_lab_mark_ends_child_after_idle_answer_and_detaches` | hosted `H3-early-child-abort-1s`, `G-early-child-abort-250ms`, `C-cutoff-exit-1`, `H6-lose-final-250ms` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| A.F59.3 | Mark during silent call (models and real sockets, including pending crossing) | `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` (`silent`); `lab.rs`: `mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches` (`busy`), `sending_mark_ends_a_pending_crossing_and_detaches` | hosted `H3-early-child-abort-1s`, `H4a-busy-request-exits`, `H4b-crossing-request-exits` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| A.F59.4 | Mark during full drain | `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` (`drain`) | hosted `H1-mark-watcher-no-cutoff`, `H3-early-child-abort-1s` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| A.F59.5 | Mark during held reply / owed write (`RunMode::Models` fixture hold before device write with `SIGSTOP` forcing parent cutoff; F98a/b/e cover truly held writes) | `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` (`reply`) | hosted `H7-skip-parent-sigkill`, `H1-mark-watcher-no-cutoff` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| A.F59.6 | Mark during `INIT`, `DESTROY`, `RELEASE` and driver refusal | `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` (`init`, `release`, `refusal`), `destroy_reply_is_subject_to_the_mark` | hosted `H1-mark-watcher-no-cutoff`, `H3-early-child-abort-1s` (run `52847926242`, `913cc84c`); recorded `tests/planted-defects.txt` line 653 (`4fdb5bb9`) | Caught (GitHub Actions `52847926242`, `913cc84c`; local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F59.7 | Serving-thread check asking for cutoff directly (no device reply, no core dump, no parent device fd) | `limit/tests.rs`: `serving_thread_cuts_off_before_writing_at_mark_or_on_clock_fault`, `serving_thread_checks_before_receive_and_after_device_io`; `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` (`direct`, `assert_no_device_in_parent`) | Recorded `tests/planted-defects.txt` line 653 (`4fdb5bb9`); hosted `H1-mark-watcher-no-cutoff` (run `52847926242`, `913cc84c`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`) |
| A.F59.8 | Real ACPI S3 suspend while serving: short sleep before mark continues and serves an idle callback and read; idle sleep across mark cuts off child at once after wake with detach proved before end and no packet at/after mark; idle sleep across end cuts off child, fails run, detaches after wake and fails a new read without data; with a client command held in a file-server call, kernel `6.8.0-155-generic` refuses sleep after a ~20 s freeze (observed on one kernel version, not promised by any document) and thaw cuts off child, fails the command without data and detaches before end; parked serving child is ended by the boot-clock mark watcher. Sleep during a held write or claimed reply was not measured (remaining limits in section 5) | KVM ACPI S3 run `52864297961` (`75cfb46af081b727e2e57bed6eb3fb796f3662fd`, Ubuntu 24.04 kernel `6.8.0-155-generic`, x86-64, unchanged `x86_64-unknown-linux-musl` release binary from `913cc84c`): `clock_control`, `short`, `past_mark_idle`, `past_end_idle`, `freeze_across_mark_busy`, `watch_mark_uses_boot_clock` (section 4). Further scripted-clock evidence: `limit/tests.rs`: `mark_watcher_continues_after_a_suspend_that_ends_before_the_mark`, `mark_watcher_stops_after_a_suspend_crosses_the_mark`; `cutoff.rs`: `late_or_doubtful_detach_finishes_cleanup_and_fails_the_run`; `parent/tests/cutoff.rs`: `f98b_past_lab_end_drops_lab_cap_and_keeps_awake_bound`, `f98b_boot_doubt_drops_lab_cap_and_keeps_awake_bound` | KVM faults `suspend-ends-run`, `parent-skip-detach-before-end-idle`, `parent-skip-detach-before-end-busy`, `watch-mark-awake`, `parent-skip-detach-after-end` (run `52864297961`, `75cfb46af081b727e2e57bed6eb3fb796f3662fd`); recorded `tests/planted-defects.txt` line 541, `local 73` (`4fdb5bb9`) | Shown (GitHub Actions `52864297961`, `75cfb46af081b727e2e57bed6eb3fb796f3662fd`: 11 of 11 cases, 5 of 5 faults caught; scripted-clock proofs caught on macOS Arm64, 2026-12-30, `4fdb5bb9`; remaining limits in section 5) |
| A.F59.9 | Repeat after killing child (`SIGKILL` and `SIGTERM`): pending request fails, detach proved before end, run fails | `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` (`killed`); `lab.rs`: `mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches` (`killed`); `lab_shutdown.rs`: `mount_lab_sigterm_is_a_failed_run_and_detaches` | hosted `A-sigterm-as-success` (run `52847926242`, `913cc84c`); recorded `tests/planted-defects.txt` line 618 (`4fdb5bb9`) | Caught (GitHub Actions `52847926242`, `913cc84c`; local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F60.1 | Kill parent while child is idle, busy or blocked with helper alive (models): at most 100 ms awake bound and namespace releases mount | `cutoff.rs`: `parent_death_ends_idle_busy_and_blocked_child_with_helper_alive` | Recorded `tests/planted-defects.txt` lines 569–595 (`4fdb5bb9`); hosted `D-delay-parent-eof` (run `52847926242`, `913cc84c`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`) |
| A.F60.2 | Kill parent on Lab/socket mount (busy, idle and after idle answer): at most 100 ms awake bound, peer quiet after exit, namespace released (with namespace-keeper controls) | `lab.rs`: `killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount`; `lab_shutdown.rs`: `mount_lab_parent_death_ends_idle_child_and_releases_namespace`, `mount_lab_parent_death_ends_child_after_idle_answer_and_releases_namespace` | hosted `D-delay-parent-eof`, `H2-process-holds-namespace`, `H5-zombie-thread-holds-namespace` (runs `52810754360`, `52847926242`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`, `4fdb5bb9`); release musl on Ubuntu 24.04 (`52847926242`): parent exit `1.12 ms` and child exit `1.14 ms` after `SIGKILL`, last peer packet `3.64 ms` before `SIGKILL`, both peers quiet after exit fences (limit 100 ms) |
| A.F60.3 | Parent pipe watcher retries only `EINTR`, stops on EOF, unexpected byte or permanent read error, and does not drop a permanent error before cutoff | `limit/tests.rs`: `pipe_retries_only_an_interrupted_read`, `pipe_does_not_drop_a_permanent_read_error` | Recorded `tests/planted-defects.txt` lines 569–595, 639 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| A.F61.1 | External cut on an independent clock outside the test machine: armed before start, cuts after mark and before end, zero packets across after cut (including egress queue) | 2026-12-27 lab recordings on kernel `6.12.122+deb13-amd64` ([2026-12-28-591-lab-mount-evidence.md](2026-12-28-591-lab-mount-evidence.md)): `mount-sender-1` (SHA-256 `5956dc5c...`), `mount-queued-1` (SHA-256 `2ffa41cb...`) | Red run `mount-late-1` (cut moved to 125 s > 120 s end, SHA-256 `c60af755...`, 33 packets crossed and flagged; offline fault suite caught 2 s late cut) | Recorded 2026-12-27 outside the client program; program changes do not touch the cut; each live run arms and records the cut anew |
| A.F61.2 | External cut while test host is suspended across cut and end | 2026-12-27 lab recording on kernel `6.12.122+deb13-amd64` ([2026-12-28-591-lab-mount-evidence.md](2026-12-28-591-lab-mount-evidence.md)): `mount-suspended-2` (SHA-256 `130b379e...`, kernel `devices` suspend 97.00–129.99 s, 99 post-wake packets blocked, 0 crossed) | Red run `mount-late-1` qualifies the cut-time check | Recorded 2026-12-27 outside the client program (power-down suspend not recorded); each live run arms and records the cut anew |

### Group B: F93, F94, F95, F96a, F96b, F97a–F97h and F98a–F98f

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| B.F93 | Kernel mount with real nonblocking `/dev/fuse` opener: ready request withdraws before receive, returns `WouldBlock`, returns to idle owner step and serves next request (stand-in `Core` per #663) | `crates/ironafs-rx-lab/src/mount/tests/kernel/withdrawal.rs`: `withdrawn_ready_request_returns_driver_to_idle_before_next_request`; `crates/ironafs-fuse/src/driver/direct/tests.rs`: `f94_withdrawn_request_returns_to_idle_and_serves_the_next_frame`; `crates/ironafs-client/tests/it/idle_wait.rs`: `f93_withdrawn_device_hint_paces_before_polling_again` | hosted `withdrawal`, `receive-without-poll` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| B.F94.1 | Refuse unsupported idle transport at startup; hold device empty past helper interval and quiet minute within idle budget (at most 241 returns, 50 ms CPU, `< 1 s` boot gap, zero traffic) | `idle_wait.rs`: `f94_unsupported_refuses_before_device_receive`, `f94_quiet_minute_requests_at_most_250_ms_and_checks_udp`, `f94_boot_schedule_uses_boot_time_across_suspend`; `mount/adapter/tests.rs`: `f94_idle_binding_consumes_only_device_hints_and_refuses_unsupported`; `mount/tests.rs`: `helper_rests_while_idle`; `kernel/idle.rs`: `mount_lab_quiet_minute_stays_within_idle_budget`; `ironafs-sim`: `f94_idle_empty_device_does_not_arm_helper`, `f94_unsupported_wait_refuses_startup` | `local 22` (`4fdb5bb9`); hosted `idle-cost`, `idle-socket-gap`, `quiet-armed-traffic`, `quiet-late-traffic`, `quiet-silent-receive`, `quiet-clock-pair`, `quiet-last-wake-traffic`, `receive-without-poll` (run `52847926242`, `913cc84c`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| B.F94.2 | Splice quiet timeouts and UDP-only wakes into wait; return to device receive only on device readiness, never on timeout or UDP-only wake | `idle_wait.rs`: `f94_owner_turn_precedes_device_check_and_udp_only_serves_callbacks`, `f94_device_wake_preserves_the_scheduled_receive`, `f94_bad_datagram_readiness_and_repeated_interruptions_pause`, `f94_pre_wait_callback_progress_cannot_spare_post_wait_pause`, `f94_interruption_after_short_suspend_skips_the_pause_when_receive_is_due`, `f94_interruption_skips_the_pause_when_only_the_reply_timer_is_due`; `mount/adapter/tests.rs`: `f94_empty_and_interrupted_device_receives_pause_before_retry`, `f94_regression_during_an_empty_device_receive_returns_through_owner`; `ironafs-sim`: `f94_only_device_readiness_permits_a_receive` | `local 309`, `local 310` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F95 | Wake for READ, first DATA returns `WouldBlock`, retry keeps original arrival deadline, late reply after original deadline gives `TimedOut` and no bytes | `crates/ironafs-client/tests/it/idle.rs`: `f95_blocked_first_data_keeps_the_original_deadline`; `mount/adapter/tests.rs`: `f95_read_retry_keeps_the_arrival_deadline_and_the_next_request_waits`; `mount/adapter/tests/journal.rs`: `f95_claim_samples_after_the_request_deadline`, `f95_arrival_overflow_leaves_a_driver_local_error`; `ironafs-sim`: `f95_late_reply_after_blocked_retry_uses_arrival_deadline`, `f95_first_guard_expires_with_fresh_empty_evidence`, `f95_reply_crossing_deadline_during_receive_is_dropped_without_ack` | `local 311` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F96a | Fail boot, awake and wall reads separately; terminal stop beats ordinary stop and writes nothing; both Rx roles see `ClockFault` (without cutoff); exits even if clock recovers; inject exhaustion and rebind | `idle_wait.rs`: `f96a_each_clock_fault_stops_at_startup_and_before_the_descriptor_wait`, `f96a_each_clock_fault_during_descriptor_wait_or_pause_is_terminal`, `f96a_fault_on_return_outranks_ready_work_and_stop`; `idle.rs`: `f96a_clock_failure_beats_stop_before_a_read_and_cannot_recover`, `f96a_failed_completion_ack_guard_and_incoming_post_are_terminal`; `owner/tests.rs`: `f96a_missing_boot_awake_or_wall_faults_both_roles_in_place`, `f96a_exhaustion_during_stop_beats_ordinary_shutdown_without_wrapping`; `owner/transport/tests.rs`: `f96a_clock_fault_ends_both_rx_roles_before_closing`; `driver/direct/tests.rs`: `f96a_terminal_stop_and_terminal_escalation_discard_a_held_reply`; `mount/adapter/tests.rs`: `f96a_clock_fault_inside_closing_vetoes_the_owed_error`; `journal.rs`: `f96a_failed_ingress_samples_suppress_the_owed_reply`, `f96a_real_loop_checker_forbids_a_write_after_terminal_stop` | `local 13`, `local 30`, `local 31`, `local 339`, `local 340`, `local 341` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F96b | Return `ClockFailed` from short pause with sustained fault or doubt rise alone; exit without another wait | `idle_wait.rs`: `f96b_pause_clock_failure_ends_without_another_descriptor_wait`, `f96b_pause_doubt_rise_alone_is_terminal_even_with_a_good_return_sample`, `f96b_pause_clock_fault_outranks_the_lab_mark`; `idle.rs`: `f96b_live_clock_wait_failure_stops_without_recovery`; `owner/idle_wait/tests.rs`: `f96b_pause_fault_reaches_both_rx_roles_at_count_capacity`; `ironafs-sim`: `f96b_short_pause_fault_or_doubt_exits_without_another_wait` | `local 23`, `local 44`, `local 312` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F97a | Stage ACK and callback reply, fire stop while idle or with read held: no new packet, revocation, purge and socket close before device write | `mount/adapter/tests/sockets.rs`: `f97a_idle_stop_purges_the_callback_and_closes_the_socket`, `f97a_read_stop_purges_a_callback_and_completion_ack`; `owner/tests.rs`: `f97a_latched_signal_blocks_queued_ack_and_callback_until_purge`; `send_limit.rs`: `f97a_stop_at_checked_socket_prevents_the_attempt` | `local 43`, `local 116` (`4fdb5bb9`); `signal-turn-dispatch` ([2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md), `4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F97b | Stop while idle and hold Closing: armed helper ends child at its bound | `crates/ironafs-rx-lab/src/mount/tests.rs`: `f97b_helper_rests_then_bounds_held_idle_closing`; `ironafs-sim`: `f97b_idle_stop_arms_helper_for_held_closing` | `local 42` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F97c | Stop before claim (`Interrupted` before deadline, error after); finish received `RELEASE`/`FORGET`; policy refusal at last check writes `Stale` after closing; stop between claim and write writes claimed reply once then stops | `driver/direct/tests.rs`: `f97c_unclaimed_reply_is_replaced_after_closing`, `f97c_received_release_and_forget_finish_on_ordinary_stop`, `f97c_stop_during_release_or_forget_does_not_repeat_it`, `f97c_ordinary_stop_pairs_keep_the_first_cause`; `mount/adapter/tests.rs`: `f97c_last_sample_with_boot_doubt_replaces_a_held_error`, `f97c_an_already_latched_stop_takes_no_further_request`, `f97c_adapter_keeps_the_cause_selected_before_the_stop_hook`, `f97c_first_ordinary_cause_chooses_the_owed_error`, `f97c_core_local_refusal_turns_before_checking`, `f97c_f97d_stop_checks_time_after_close_and_closes_once`; `journal.rs`: `f97c_stop_during_arrival_sample_keeps_the_arrival_deadline`, `f97c_real_loop_records_a_signal_before_shutdown` | `local 10`, `local 43`, `local 313`, `local 314` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F97d | Call `stop` twice -> same result and one Closing; zero handle and node holds before child exit (both on owed `RELEASE`/`FORGET` and on runner drop via test-only record destructors) | `mount/adapter/tests.rs`: `f97c_f97d_stop_checks_time_after_close_and_closes_once`; `crates/ironafs-client/src/mount/tests.rs`: `f97d_stop_after_passed_check_discards_the_reservation_without_end`, `f97d_stop_keeps_holds_for_owed_release_or_runner_drop` (with `crates/ironafs-client/src/mount_tables/tests.rs`: `MountTables::observe_dropped_holds`); `journal.rs`: `f97d_runner_drop_follows_the_final_reply_without_resetting_wire_counts` | `local 10`, `local 43`, `local 119`, `local 120`, `local 121` (`4fdb5bb9`); `local 388`, `local 389`, `local 390` (`bc8bcab4`) | Caught (local run on macOS Arm64, 2026-12-30; `10`, `43`, `119`–`121` on `4fdb5bb9`; `388`–`390` on `bc8bcab4`) |
| B.F97e | Short/uncertain write for final device reply: attempted once and failed exit | `driver/direct/tests.rs`: `f97e_owed_write_is_attempted_once_after_closing`, `unclear_write_ends_mount`; `mount/adapter/tests.rs`: `f97e_failed_original_write_is_not_an_owner_refusal`, `short_write_rejects_original_and_stops_the_runner`; `mount/tests.rs`: `f97f_child_success_requires_a_clean_device_end_and_accepted_writes`; `lab_shutdown.rs`: `mount_lab_rejected_device_write_fails_after_outside_unmount` | `local 315` (`4fdb5bb9`); hosted `B-rejected-write-as-device-end` (run `52847926242`, `913cc84c`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`) |
| B.F97f.1 | Clean Closing + accepted writes + `0`/`ENODEV` succeeds; other receive error or latched stop fails child | `mount/tests.rs`: `f97f_child_success_requires_a_clean_device_end_and_accepted_writes`; `driver/direct/tests.rs`: `f97f_receive_end_and_error_preserve_an_observed_stop`, `f97f_prior_ordinary_stop_survives_a_driver_error`; `idle.rs`: `f97_stop_latch_precedes_wait_failure_and_terminal_rebind_beats_both`, `f97_unobserved_signal_beats_an_external_wait_error` | `local 41` (`4fdb5bb9`); hosted `E-clean-exit` (run `52847926242`, `913cc84c`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`) |
| B.F97f.2 | Require one receive after device error/hangup hint; each wait failure of seams 5.7a point 6 ends wait once without retry; device invalidity fails; set stop latch wins | `idle_wait.rs`: `f97f_stop_wins_over_every_wait_result`, `f97f_device_error_and_hangup_are_hints_and_invalidity_fails`, `f97f_udp_error_without_readability_takes_one_receive`, `f97f_udp_error_gets_one_receive_when_a_timer_matures_before_it`, `f97f_udp_error_can_receive_a_callback_and_answer_before_the_device_hint`, `f97f_udp_error_retry_bound_withholds_a_ready_device`, `f97f_wait_failure_is_named_and_never_retried`, `f97f_idle_misuse_is_distinct_from_wait_failure`, `f97f_latched_terminal_stop_outranks_an_active_call`; `mount/adapter/tests.rs`: `f97f_binding_wait_failure_stops_without_receiving_or_retrying` | `local 103`, `local 316` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F97g | Kernel mount: outside unmount with clean Closing and accepted writes succeeds; `SIGTERM` and rejected device write fail; six unreachable rows (`DESTROY`, in-process stop latch, refused `INIT`, terminal stop, failed `Closing`, short write) stay model-decided | `lab_shutdown.rs`: `mount_lab_clean_unmount_reaps_child_and_detaches`, `mount_lab_sigterm_is_a_failed_run_and_detaches`, `mount_lab_rejected_device_write_fails_after_outside_unmount`; `cutoff.rs`: `outside_unmount_observes_the_last_request_and_run_verdict`; model/adapter: `f97f_child_success_requires_a_clean_device_end_and_accepted_writes`, `loop_ends`, `f96a_terminal_stop_and_terminal_escalation_discard_a_held_reply` | hosted `E-clean-exit`, `clean-unreaped-zombie`, `A-sigterm-as-success`, `B-rejected-write-as-device-end` (run `52847926242`, `913cc84c`); `local 31`, `local 41` (`4fdb5bb9`) | Caught (GitHub Actions `52847926242`, `913cc84c`; local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; CI `52815019316`) |
| B.F97h | Stage callback reply and receive `DESTROY`: drop queued callback reply and close socket before replying to `DESTROY` | `mount/adapter/tests/sockets.rs`: `f97h_destroy_closes_the_socket_before_the_device_reply`, `f97h_fresh_evidence_sends_the_callback_held_before_destroy`; `mount/adapter/tests.rs`: `f97h_destroy_reply_is_after_the_transport_closes`; `owner/tests.rs`: `f97h_stale_evidence_direct_shutdown_purges_queued_ack_and_callback` | `local 116`, `local 117`, `local 118` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F98a.model | Model servers: hold claimed reply after `check`, latch test stop, write and settle reply once, then stop before another request | `driver/direct/tests.rs`: `f98a_claimed_reply_is_written_and_settled_before_stop`, `f98a_arrival_refusal_ends_after_the_write_attempt`, `f98a_continuing_arrival_refusal_ends_once`; `mount/adapter/tests.rs`: `f98a_finished_writes_do_not_sample_time_after_close`, `f98a_finished_arrival_refusals_do_not_sample_time_after_close`, `f98a_signal_during_a_short_arrival_refusal_write_keeps_precedence`; `journal.rs`: `f98a_real_loop_checker_allows_only_one_write_per_request` | `local 317` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F98a.finite | Finite model ([#555](evidence/555/README.md)): helper cutoff can leave child present at mark; no service while write is held; after effective kill no late return can record, serve or send | `docs/reviews/evidence/555/model555.py`: 3,040 mount states, 24,840 FUSE states, zero errors | 32 of 32 planted faults caught on `model555.py` ([#555](evidence/555/README.md)) | Passed (standalone finite model) |
| B.F98b | Parent with stubbed child and umount: unreapable child at mark, past lab end, failed sample, boot doubt dropping lab cap and keeping awake bound, kill before force, failed sample/wait during detach, single nonblocking final look, hung force command named at each bound | `crates/ironafs-rx-lab/src/mount/parent/tests/cutoff.rs` (all 10 tests); `cutoff_budget.rs` (all 9 tests); `reports.rs`: `f98b_f98c_report_retains_trigger_cause_kill_error_and_final_wait_error`, `f98b_f98c_awake_timeout_and_boot_end_proof_reported_independently` | `local 47`, `local 64`, `local 65`, `local 73`, `local 77`; recorded `tests/planted-defects.txt` line 597 (`4fdb5bb9`); hosted `H7-skip-parent-sigkill` (run `52847926242`, `913cc84c`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`) |
| B.F98c | Parent with stubs: clean exit before mark succeeds with ordinary or timely lazy detach; ordinary umount timeout fails and names unreaped even if lazy succeeds; late exit fails; child abort reports "cut off"; early helper failure and unproved detach fail | `ordinary_detach.rs` (all 26 tests); `process.rs`: `f98c_late_exit_and_early_helper_failure_fail_despite_timely_detach`; `reports.rs`: `f98c_child_abort_reports_cut_off_and_unproved_detach_fails`; `limit/tests.rs`: `parent_verdict_requires_both_timely_observations_and_success`, `final_diagnostics_ignore_sink_failure_and_preserve_exit_status` | `local 48`, `local 49`, `local 66`, `local 67`, `local 74`, `local 75`, `local 76`; recorded `tests/planted-defects.txt` lines 604–637 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| B.F98d | Parent with stubs: replaced, moved or child-bearing mount ID refuses detach; original ID detaches only its own target path; post-mount identify failure names target and reports unconfirmed | `mount_table.rs` (all 5 tests); `mount/linux/tests.rs`: `detach_requires_the_recorded_id_type_and_source`; `kernel.rs`: `replacement_mount_is_left_alone` | `local 68`, `local 69`, `local 70`, `local 71`; `container 210` (`4fdb5bb9`) | Caught (local run on macOS Arm64 and Linux Arm64 container, 2026-12-30, `4fdb5bb9`) |
| B.F98e | Outside kernel probe: withhold reply page, run `/usr/bin/umount --force --lazy` (flags `3`), record reader `EIO`, detach (`216 to 235 ms`) and reaping with server alive and dead, sibling mount intact | Outside hosted probe across 4 Linux systems (GitHub Actions runs `52810754360` and `52847926242`): 40 of 40 rounds passed | hosted controls `control-no-force`, `control-detach-sibling`: 8 of 8 caught across 4 systems (runs `52810754360`, `52847926242`) | Passed and controls caught (GitHub Actions `52847926242`, `913cc84c`; `52810754360`) |
| B.F98f | Outside kernel probe: FM26 with zero attribute lifetime in buffered mode; cached marker bytes readable on old descriptor and mapping after abort with server alive and dead | Outside hosted probe across 4 Linux systems (GitHub Actions runs `52810754360` and `52847926242`): 20 of 20 rounds passed | hosted control `control-abort-before-prime`: 4 of 4 caught across 4 systems (runs `52810754360`, `52847926242`) | Passed and controls caught (GitHub Actions `52847926242`, `913cc84c`; `52810754360`) |

### Group C: `docs/specs/callbacks.md`, "The single-threaded mount" (both tables)

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| C.T1.Receive | Packet rule at Rx 5.12 point 2 applied from every address before lookup, routing or drop | `crates/ironafs-client/tests/it/transport.rs`: `receive_counts_identity_question_near_misses`, `receive_exempts_only_the_listed_packet_types`, `receive_counts_data_with_initiator_or_high_flags`, `short_data_prefix_uses_direction_for_both_counts`; `fences.rs`: `publication_drain_counts_hints_and_pre_lookup_drops_without_routing` | `local 7`, `local 14`, `local 33` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T1.Loss | Receive error other than `WouldBlock` or `Interrupted` counted once per error, separate from receive/return-sample failure (loss source: socket receive errors; no kernel drop counter) | `idle.rs`: `loss_is_separate_from_failure_of_the_receive_return_sample`, `f92_final_drain_checks_loss_time_and_flood_before_grant`, `read_gate_waits_for_empty_across_full_batches_and_counts_errors`; `owner/idle_wait/tests.rs`: `receive_loss_at_count_capacity_still_faults_both_roles_once`; `ironafs-sim`: `plain_receive_error_crosses_a_ticket_and_counts_between_requests` | `local 15` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T1.Time | Rise in `Stamp.episodes` or `Stamp.doubt.boot` counts once per checked sample; socket-gap rule counts separately; short pause compares on owner return sample | `idle.rs`: `change_episode_and_boot_doubt_at_one_sample_count_once`, `change_and_time_count_each_event_once_even_between_periods`, `boot_doubt_clears_evidence_and_restarts_the_reference`, `read_gate_yields_after_two_restarts_without_a_receive`; `owner/tests.rs`: `change_helper_sample_applies_episodes_even_before_another_owner_sample`; `ironafs-sim`: `two_episodes_in_one_sample_count_once_plus_gap`, `pause_counts_changes_at_the_owner_return_sample` | `local 16`, `local 318`, `local 355`, `local 356` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T1.Change | Advance on `network_changed()`, checked 1-volume and 2-volume incarnation difference, entry to Closing and first stop (no OS network observer yet, #97) | `idle.rs`: `change_and_time_count_each_event_once_even_between_periods`; `mount/location.rs`: `change_counts_known_handle_differences_once_before_site_refusal`; `mount/crossings.rs`: `reached_entry_difference_finishes_only_that_open_and_its_cookies` (`idle = false` and `true`); `ironafs-sim`: `change_counts_only_qualified_difference_route_closing_and_stop` | `local 17`, `local 319`, `local 320`, `local 321`, `local 322` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.TwoResets | Start fresh validation after first reset; second reset crosses it, including silent 205 | `idle.rs`: `in_flight_first_ticket_survives_post_sample_and_two_resets`; `mount/verdicts.rs`: `final_read_drain_fences_breaks_and_resets_and_allows_harmless_packets`; `ironafs-sim`: `two_resets_second_crosses_fresh_validation`, `f92_clean_opening_repeat_discards_only_the_crossed_ticket` | `local 7`, `local 323` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.InFlight | Reject a result crossed by a break or clock change first seen after hand-off, also on a repeat; check every earlier ticket at draw and return | `idle.rs`: `in_flight_first_ticket_survives_post_sample_and_two_resets`, `in_flight_socket_error_repeat_keeps_the_hand_off_and_its_ticket`; `owner/calls/tests.rs`: `in_flight_every_earlier_ticket_checked_at_draw_and_return`; `send_limit.rs`: `refused_repeat_preserves_possible_data_handoff_and_ticket`, `destination_refusal_after_late_attempt_keeps_the_ticket_and_cause`; `ironafs-sim`: `in_flight_original_ticket_crosses_on_break_or_clock_change` | `local 324`, `local 351` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.RefusedInput | Vary every fixed identity field, unassigned reply flags, jumbo, each other type, continuation, missing type/direction, oversized initiator DATA, short prefix, wrong service/index -> crosses ticket before any Rx action | `transport.rs`: `receive_counts_identity_question_near_misses`, `receive_exempts_only_the_listed_packet_types`, `receive_counts_data_with_initiator_or_high_flags`, `short_data_prefix_uses_direction_for_both_counts`; `fences.rs`: `publication_drain_counts_hints_and_pre_lookup_drops_without_routing`; `ironafs-sim`: `refused_input_counts_before_route_or_drop` | `local 7`, `local 14`, `local 33` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.BreakCoverage | Break naming file, reset and 65540, including from alternate or translated addresses -> crosses held ticket even on silent discard | `mount/verdicts.rs`: `break_at_each_point`, `final_read_drain_fences_breaks_and_resets_and_allows_harmless_packets`; `mount/adapter/tests.rs`: `f92_final_drain_through_the_runner_fences_loss_breaks_and_floods`; `idle.rs`: `f92_final_drain_checks_loss_time_and_flood_before_grant`; `ironafs-sim`: `break_coverage_counts_silent_and_alternate_sources`, `f92_last_drain_crosses_break_and_report` | `local 7`, `local 33` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.HarmlessControl | Same read succeeds with exact 65538 question, late ACK, unmatched ABORT or exempt duplicate reply in final drain; count stays steady even on discard | `mount/verdicts.rs`: `final_read_drain_fences_breaks_and_resets_and_allows_harmless_packets`; `transport.rs`: `receive_exempts_only_the_listed_packet_types`; `mount/adapter/tests.rs`: `f92_final_drain_through_the_runner_fences_loss_breaks_and_floods`; `ironafs-sim`: `harmless_control_stays_exempt_in_last_drain_f92` | `local 325`, `local 352`, `local 353` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.Loss | Receive error other than `WouldBlock`/`Interrupted` advances before later empty receive and crosses held ticket; between requests count increases; model marks unreported loss and refuses stale success | `idle.rs`: `f92_final_drain_checks_loss_time_and_flood_before_grant`, `loss_is_separate_from_failure_of_the_receive_return_sample`, `read_gate_waits_for_empty_across_full_batches_and_counts_errors`; `mount/adapter/tests.rs`: `f92_final_drain_through_the_runner_fences_loss_breaks_and_floods`; `ironafs-sim`: `loss_q28_report_or_mark_lost_and_fetch_afresh`, `checker_keeps_other_losses_after_one_is_reported` | `local 15`, `local 101`, `local 102` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.Flood | A full drain (1,024 receives without `WouldBlock`) cannot claim a reply | `idle.rs`: `f92_final_drain_checks_loss_time_and_flood_before_grant`; `mount/verdicts.rs`: `drains_are_bounded`; `mount/adapter/tests.rs`: `f92_final_drain_through_the_runner_fences_loss_breaks_and_floods`; `ironafs-sim`: `f92_flood_at_limit_refuses_and_one_less_succeeds` | `local 34`, `local 354` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.ClockGap | After 1 s idle answer waking question after empty receive; 1 s draw-to-guard gives `NotSent(SocketGap)` and no packet; empty receive dated before receive; 1 s sample-to-empty is stale; two 0.99 s steps count a gap | `idle.rs`: `clock_gap_dates_empty_before_receive_and_rechecks_each_first_guard`, `boot_doubt_clears_evidence_and_restarts_the_reference`; `owner/transport/tests.rs`: `clock_gap_skips_a_handed_request_but_checks_an_unsent_one`, `f92_claim_requires_fresh_empty_even_with_uncrossed_count`; `owner/calls/tests.rs`: `socket_gap_stays_unsent_on_a_startup_repeat`; `ironafs-sim`: `clock_gap_requires_empty_before_draw_and_fresh_pre_receive_date` | `local 16`, `local 18`, `local 19`, `local 35`, `local 326` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.BlockedFirstSend | Idle service + valid planning ticket: first DATA `WouldBlock`, turn every 10 ms, at 100 ms answer eligible 65538 in same turn, retry at 1 s with count unchanged | `idle.rs`: `blocked_first_send_reads_and_answers_between_retries`; `ironafs-sim`: `blocked_first_send_keeps_receiving_and_retry_uses_current_evidence` | `local 327` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.BootDoubt | Regress boot clock after empty receive -> evidence cleared, count advances, regressed sample starts next gap, require empty receive with current boot doubt before new hand-off | `idle.rs`: `boot_doubt_clears_evidence_and_restarts_the_reference`, `f92_final_drain_checks_loss_time_and_flood_before_grant`; `owner/transport/tests.rs`: `empty_receive_applies_boot_doubt_before_returning`, `blocked_send_regression_starts_callback_recovery_at_its_post_stamp`; `ironafs-sim`: `boot_doubt_clears_evidence_and_starts_next_gap` | `local 16`, `local 328` (`4fdb5bb9`); `empty-on-boot-doubt`, `empty-across-boot-doubt` (#663, `4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.ReadGate | Send ACKs before and between batches; completion in batch 3 ends turn before `WouldBlock`; next request sends only after empty receive; expire due call at entry before reading; timer ACK at empty receive precedes idle reply; yield after two zero-receive restarts | `idle.rs`: `read_gate_waits_for_empty_across_full_batches_and_counts_errors`, `read_gate_ack_batches_precede_completion_without_waiting_for_empty`, `read_gate_timer_maturing_during_bad_packet_precedes_the_next_receive`, `read_gate_timer_before_receive_spends_no_receive_budget`, `read_gate_empty_returns_to_timer_ack_before_idle_answer`, `read_gate_ready_turn_ends_after_one_batch`, `read_gate_yields_after_two_restarts_without_a_receive`; `owner/transport/tests.rs`: `read_gate_drains_partial_and_full_carried_batches_before_reading`, `read_gate_completion_ack_skips_cancel_deadline_doubt_and_gap` | `local 329`, `local 361`, `local 362` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.ClockFault | Fail sample before work, at send guard or during idle wait -> stop before discard and send no further packet | `idle.rs`: `f96a_clock_failure_beats_stop_before_a_read_and_cannot_recover`, `f96a_failed_completion_ack_guard_and_incoming_post_are_terminal`, `f96b_live_clock_wait_failure_stops_without_recovery`; `idle_wait.rs`: `f96a_each_clock_fault_stops_at_startup_and_before_the_descriptor_wait`, `f96a_each_clock_fault_during_descriptor_wait_or_pause_is_terminal`; `owner/tests.rs`: `f96a_missing_boot_awake_or_wall_faults_both_roles_in_place` | `local 23`, `local 30`, `local 31`, `local 44`, `local 339` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| C.T2.Change | Qualified incarnation difference advances at location reply before use or rejection; equal or missing value raises nothing; route change, Closing or stop advances and rejects staged result | `mount/location.rs`: `change_counts_known_handle_differences_once_before_site_refusal` (changed RW -> 1, changed RO -> 1, missing 0 -> 0, equal -> 0); `mount/crossings.rs`: `reached_entry_difference_finishes_only_that_open_and_its_cookies`; `idle.rs`: `change_and_time_count_each_event_once_even_between_periods` | `local 17`, `local 319`, `local 320`, `local 321`, `local 322`, `local 363` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |

### Group D: `docs/specs/rx.md`, A33 (idle reply cases and quotas)

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| D.A33.1 | Outgoing call ends before first incoming request: answer still leaves while the same connection remains eligible | `crates/ironafs-rx/tests/it/acceptor_idle.rs`: `idle_reply_outlives_outgoing_call_and_matches_current_connection`; `idle.rs`: `a33_idle_answers_after_completion_and_retires_the_watermark_with_the_link`; `kernel/lab.rs`: `mount_lab_answers_a_fileserver_call_while_idle` | `local 12` (`4fdb5bb9`); hosted `F-accept-proc-205` (run `52847926242`, `913cc84c`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`) |
| D.A33.2 | Outgoing call ends while an incoming reply is queued (before `prepare`): answer still leaves on the same eligible connection. In the owner, `answer` and `send_once` (`crates/ironafs-client/src/owner/transport.rs`) run in one synchronous call on the single serving thread, so an outgoing call cannot end between `prepare` and the socket attempt | `acceptor_idle.rs`: `idle_reply_outlives_outgoing_call_and_matches_current_connection`; `owner/transport/tests.rs`: `a33_queued_reply_rechecks_the_connection_time_and_stop` (`"end"`); `ironafs-sim`: `a33_idle_reply_outlives_call_but_not_connection_or_send_fence` | `local 12` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.3a | Queued reply (or before incoming call): retiring the outgoing connection while admission stays Open purges queued and committed state and sends nothing | `acceptor_idle.rs`: `idle_retirement_period_and_generation_purge_queued_and_committed_state`, `idle_start_refuses_a_replacement_connection_until_retirement`; `idle.rs`: `a33_idle_answers_after_completion_and_retires_the_watermark_with_the_link`, `a33_handed_failure_retires_before_pending_answer`; `owner/transport/tests.rs`: `a33_queued_reply_rechecks_the_connection_time_and_stop` (`"retire"`, `"defer"`, `"close"`) | `local 330` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.3b | Prepared reply: in the owner, `answer` and `send_once` (`crates/ironafs-client/src/owner/transport.rs`) run in one synchronous call, so connection retirement, outgoing call end, admission close, period change and generation change cannot come between `prepare` and the socket attempt. At the `Acceptor` layer, `connection_retired` refuses (`DrainRequired`) until `sent` resolves the prepared reply, and `refuse_prepared` leaves identity, watermark, serial and quota uncommitted. What *can* come between `prepare` and the attempt — advancing time (mark, 60 s expiry, clock fault, boot doubt), a stop (`Watch` signal or count exhaustion) or a freshness loss (`>= 1 s` empty-receive age) seen by the newer sample in `send_once`'s hook — refuses via `refuse_prepared` without sending | `acceptor_idle.rs`: `idle_retirement_requires_an_unresolved_send_to_be_drained` (`DrainRequired` guard); `crates/ironafs-rx/tests/it/acceptor.rs`: `refused_preparation_leaves_identity_watermark_serial_and_quota_uncommitted`; `send_limit.rs`: `idle_answer_refuses_at_the_checked_sockets_newer_sample`, `idle_answer_expires_at_the_checked_sockets_newer_sample`, `lab_socket_refusal_of_an_answer_drops_the_preparation`, `f97a_stop_at_checked_socket_prevents_the_attempt` | `local 39` (`4fdb5bb9`); `local 383` (`bc8bcab4`) | Caught (local run on macOS Arm64, 2026-12-30; `39` on `4fdb5bb9`; `383` on `bc8bcab4`) |
| D.A33.4 | Wrong peer port or wrong local endpoint/generation: no send, no slot claimed, no quota spent | `acceptor_idle.rs`: `idle_start_requires_actual_acceptance_at_the_exact_endpoint`, `idle_guard_rejects_evidence_from_another_local_endpoint`; `idle.rs`: `a33_guard_refuses_stale_evidence_and_wrong_port_without_spending` | `local 11` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.5 | New connection before actual accepted DATA (blocked first contact or uncertain OS error) cannot authorize an idle reply | `acceptor_idle.rs`: `idle_start_requires_actual_acceptance_at_the_exact_endpoint`; `idle.rs`: `a33_blocked_first_contact_cannot_authorize_a_reply`; `exchange.rs`: `uncertain_send_repeats_the_bytes_but_cannot_sponsor_a_reply` | `local 331` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.6 | Deferred retirement refuses queued and new idle callback replies | `owner/transport/tests.rs`: `f74_f78_deferred_retirement_refuses_a_ready_callback_reply`, `deferred_retirement_refuses_a_new_idle_callback` | `local 332` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.7 | Closing, admission period change or local generation change purges queued and committed idle replies without sending | `acceptor_idle.rs`: `idle_retirement_period_and_generation_purge_queued_and_committed_state`; `owner/tests.rs`: `f97a_latched_signal_blocks_queued_ack_and_callback_until_purge`, `f97h_stale_evidence_direct_shutdown_purges_queued_ack_and_callback`; `owner/transport/tests.rs`: `a33_queued_reply_rechecks_the_connection_time_and_stop` | `local 116` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.8 | Expiry across suspend uses 60 s boot deadline even after a fresh empty receive | `acceptor_idle.rs`: `idle_guard_expires_at_boot_deadline_across_suspend`; `owner/transport/tests.rs`: `a33_boot_expiry_survives_a_fresh_empty_receive_after_suspend`; `ironafs-sim`: `a33_idle_reply_expires_on_boot_time_even_after_fresh_empty_receive` | `local 20`, `local 357` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.9 | Boot doubt purges queued replies without spending; failed guard sample or stale/missing/future/other-era empty-receive evidence refuses without spending | `acceptor_idle.rs`: `idle_guard_clock_doubt_and_fault_purge_without_spending`, `idle_guard_rejects_missing_stale_future_and_other_era_evidence`; `idle.rs`: `a33_guard_refuses_stale_evidence_and_wrong_port_without_spending`; `send_limit.rs`: `idle_answer_refuses_at_the_checked_sockets_newer_sample`, `idle_answer_expires_at_the_checked_sockets_newer_sample` | `local 11`, `local 30`, `local 39`, `local 364` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.10 | Full socket (`WouldBlock` or OS error on send attempt) spends one allowance, commits identity and watermark, and does not retry | `acceptor_idle.rs`: `idle_full_socket_spends_number_and_quota_without_retry`; `idle.rs`: `a33_full_socket_spends_one_reply_and_samples_before_return`; `ironafs-sim`: `a33_idle_reply_full_socket_spends_attempt_and_does_not_retry` | `local 333` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.11 | Reply quota window starts at socket attempt time (later of prepare and post-attempt sample), not preparation stamp | `send_limit.rs`: `idle_reply_quotas_start_at_the_socket_attempt`; `crates/ironafs-rx/tests/it/acceptor.rs`: `global_reply_quota_starts_at_the_attempt` | `local 21` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| D.A33.12 | Per-address packet and byte quotas (at most 4 packets, 552 octets/s, 1 identity/s) and global quotas (at most 32 packets, 14,976 octets/s); quota refusal preserves committed slot and frees new slot | `acceptor.rs`: `peer_byte_budget_refuses_before_packet_count_is_full`, `per_address_packet_quota_is_independent_of_byte_quota`, `identity_quota_applies_even_when_two_replies_fit_the_byte_budget`, `rolling_count_and_identity_limits_survive_port_generation_and_period`, `global_rate_can_fill_between_start_and_prepare`, `global_reply_quota_starts_at_the_attempt`; `acceptor_idle.rs`: `idle_quota_refusal_preserves_a_committed_slot_and_frees_a_new_slot`, `idle_identity_allowance_survives_every_slot_lifetime_boundary` | `local 334`–`337` (`4fdb5bb9`); `local 358` (`bc8bcab4`) | Caught (local run on macOS Arm64, 2026-12-30; `334`–`337` on `4fdb5bb9`, `358` on `bc8bcab4`) |
| D.A33.13 | Mixed `65538` (468 B) + `3 × 213` (84 B) = 552 B boundary on `Acceptor::new_idle`, and an eligible idle `213` answer on the real Linux kernel mount | `crates/ironafs-rx/tests/it/acceptor_idle.rs`: `idle_mixed_replies_fill_the_address_allowance_until_one_boot_second`; `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs`: `mount_lab_answers_a_fileserver_call_while_idle` | `local 372` (`bc8bcab4`); hosted `idle-reset-reply-wrong-status` (run `52847926242`, `913cc84c`) | `local 372` caught (local run on macOS Arm64, 2026-12-30, `bc8bcab4`); hosted `idle-reset-reply-wrong-status` caught (GitHub Actions `52847926242`, `913cc84c`) |
| D.A33.14 | Overlap, SC4 restart, 65-octet post-acceptance ACK, pre-/post-attempt ABORT and invalid starts (`2^31 - 1`, sequence 0, 205, wrong length) preserve attempt watermark and slot integrity | `acceptor_idle.rs`: `idle_overlap_restart_ack_and_abort_preserve_attempt_watermark`, `idle_invalid_start_cannot_claim_the_slot_or_advance_the_watermark`; `acceptor.rs`: `ready_overlap_then_lost_ack_and_restart_commit_only_at_attempt`, `ack_end_requires_full_plain_cumulative_ack_after_acceptance`, `initiator_abort_matches_before_body_and_preserves_only_used_numbers`, `invalid_start_at_signed_edge_changes_only_counts` | `local 338` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |

### Group E: `docs/specs/rx.md`, Q28 (applicable loss cases on models)

Reachable daemon loss, overload under strangers or one hostile known server
(ADR 0015 row 3), drop-counter delivery before Rx and unobserved `< 1 s`
suspend proof stay gated for reachable builds. For the isolated lab mount,
ADR 0015 "Prerequisites" requires the applicable Q28 loss cases on models.

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| E.Q28.1 | Idle loss (break dropped before Rx while idle, 64-packet harmless buffer): reported loss advances count between requests; next fresh request fetches afresh | `crates/ironafs-sim/tests/it/idle/cases/packets.rs`: `loss_q28_report_or_mark_lost_and_fetch_afresh` (`phase = 0`), `plain_receive_error_crosses_a_ticket_and_counts_between_requests` | `local 102` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| E.Q28.2 | In-flight loss (break dropped while call is handed): reported loss (direct or carried on later datagram) crosses held ticket (`Stale`); on unreported loss the model can write the old value under an expected-loss mark, while the checker attributes the loss and refuses an old value without that mark (a loss nobody reported can occur in the lab without any event at the owner) | `packets.rs`: `loss_q28_report_or_mark_lost_and_fetch_afresh` (`phase = 1`); `check/tests.rs`: `oracle_attributes_loss_at_claim` | `local 101`, `local 102` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| E.Q28.3 | Last-drain loss (break dropped at final drain): reported loss crosses held ticket (`Stale`); on unreported loss the model can write the old value under an expected-loss mark, while the checker attributes the loss and refuses an old value without that mark (a loss nobody reported can occur in the lab without any event at the owner) | `packets.rs`: `loss_q28_report_or_mark_lost_and_fetch_afresh` (`phase = 2`), `f92_last_drain_crosses_break_and_report`; `idle.rs`: `f92_final_drain_checks_loss_time_and_flood_before_grant`; `mount/adapter/tests.rs`: `f92_final_drain_through_the_runner_fences_loss_breaks_and_floods` | `local 15`, `local 101`, `local 102` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| E.Q28.4 | Short suspend (`0`, `20 ms`, `40 ms`) combined with idle, in-flight and last-drain loss (27-combination exhaustive sweep): empty receive proves only a drained socket, not loss-free; on unreported in-flight or last-drain loss the model can write the old value under an expected-loss mark while the checker attributes the loss and refuses an old value without that mark | `packets.rs`: `loss_q28_report_or_mark_lost_and_fetch_afresh`; `turn.rs`: `short_suspend_expires_boot_deadline_without_an_episode` | `local 101`, `local 102` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| E.Q28.5 | A loss report clears only the loss it names; the checker keeps other unreported losses attributed to the request and refuses an old value without a matching expected-loss mark | `crates/ironafs-sim/tests/it/idle/check/tests.rs`: `checker_keeps_other_losses_after_one_is_reported` | `local 101` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| E.Q28.6 | Real owner receive-error loss report (`Io::Error` other than `WouldBlock`/`Interrupted`) crosses held tickets and counts separately from return-sample failure; a loss nobody reported produces no event at the owner | `idle.rs`: `loss_is_separate_from_failure_of_the_receive_return_sample`, `f92_final_drain_checks_loss_time_and_flood_before_grant`, `read_gate_waits_for_empty_across_full_batches_and_counts_errors`; `owner/idle_wait/tests.rs`: `receive_loss_at_count_capacity_still_faults_both_roles_once` | `local 15` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| E.Q28.7 | Real-loop drop-counter reporting on the real `Owner` | Drop-counter reading is absent in this build (`crates/ironafs-net/src/udp4.rs` uses `UdpSocket::recv_from` without reading `SO_RXQ_OVFL`). A loss nobody reported can occur in the lab without any event at the owner; unreported-loss attribution stays on models and is named in section 5 | None | Drop-counter reporting absent (`udp4.rs`); unreported loss can occur in the lab (section 5) |

### Group F: `docs/specs/first-read-only-mount.md`, 5.10 point 3 (terminal stops and Rx roles)

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| F.1 | `ClockFailed` from a failed full sample (boot, awake or wall independently, without `SendLimit` cutoff): advances count before discard, latches `veto`, gives both Rx roles `ClockFault` (`Machine` `Input::ClockFault` and `Acceptor::clock_fault`), refuses new work, never recovers, discards held device reply | `owner/tests.rs`: `f96a_missing_boot_awake_or_wall_faults_both_roles_in_place`, `f96a_failed_deferred_record_sample_is_terminal`, `a_clock_failure_during_closing_prevents_clean_shutdown`; `owner/transport/tests.rs`: `f96a_clock_fault_ends_both_rx_roles_before_closing`; `idle.rs`: `f96a_clock_failure_beats_stop_before_a_read_and_cannot_recover`, `f96a_failed_completion_ack_guard_and_incoming_post_are_terminal`; `driver/direct/tests.rs`: `f96a_terminal_stop_and_terminal_escalation_discard_a_held_reply`; `mount/adapter/tests.rs`: `f96a_clock_fault_inside_closing_vetoes_the_owed_error` | `local 30`, `local 31`, `local 339` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| F.2 | `ClockFailed` from `Wait(ClockFailed)` (live clock wait or short pause fault / doubt rise alone, including at `count == u64::MAX`): advances count, latches `veto`, faults both Rx roles once, exits without another wait | `owner/idle_wait/tests.rs`: `f96b_pause_fault_reaches_both_rx_roles_at_count_capacity`, `receive_loss_at_count_capacity_still_faults_both_roles_once`; `idle_wait.rs`: `f96b_pause_clock_failure_ends_without_another_descriptor_wait`, `f96b_pause_doubt_rise_alone_is_terminal_even_with_a_good_return_sample`, `f96b_pause_clock_fault_outranks_the_lab_mark`; `idle.rs`: `f96b_live_clock_wait_failure_stops_without_recovery` | `local 23`, `local 44`, `local 312` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| F.3 | `CountExhausted` (`count` reaches `u64::MAX` on receive, ingress, time/gap, loss or stop): latches terminal `CountExhausted` and `veto`, beats ordinary `Shutdown` without wrapping, `stop_work()` sends `Input::Cancel` to `Machine`, `Close::Shutdown` purges `Acceptor` and closes links (`closing_clean == false`), discards held reply | `owner/tests.rs`: `f96a_exhaustion_during_stop_beats_ordinary_shutdown_without_wrapping`; `journal.rs`: `f96a_failed_ingress_samples_suppress_the_owed_reply`; `owner/transport/tests.rs`: `exhausting_the_suspect_count_drops_the_read_and_latches_the_fence`, `an_exhausted_count_outranks_the_end_of_a_call_at_the_same_read`, `count_exhaustion_stops_the_first_drain_at_that_receive`, `received_prefix_exhausts_count_before_doubt_purges_a_queued_answer`; `send_limit.rs`: `clock_gap_at_checked_socket_counts_before_post_and_stops_on_exhaustion`, `refused_repeat_preserves_possible_data_handoff_and_ticket` | `local 340` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| F.4 | `PeriodExhausted` (`period` reaches `u64::MAX` on `enter_closing`): latches terminal `PeriodExhausted` and `veto`, beats ordinary `Shutdown` without wrapping, retires links and purges `Acceptor` (`closing_clean == false`), refuses reopening | `owner/tests.rs`: `f96a_exhaustion_during_stop_beats_ordinary_shutdown_without_wrapping`, `admission_period_uses_the_last_value_then_fails_closed`; `ironafs-sim`: `f96a_exhaustion_and_rebind_are_terminal` | `local 341` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| F.5 | `Rebind`: latches terminal `Rebind`, beats ordinary `WaitFailure`/`Shutdown` even after clean purge (`closing_clean == false`), cancels active `Machine` call via `stop_work()`, purges `Acceptor`, discards held reply (never raised automatically in `serve_lab`, which binds one fixed local UDP socket) | `idle.rs`: `f97_stop_latch_precedes_wait_failure_and_terminal_rebind_beats_both`, `f97_unobserved_signal_beats_an_external_wait_error`; `owner/tests.rs`: `terminal_stop_replaces_shutdown_even_after_purge`, `idle_retirement_reports_failed_sample_or_prior_terminal_stop` | `local 13` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| F.6 | Process cutoff under `SendLimit` (`RunMode::Lab`): `record_clock_fault` (`owner.rs:768`) calls `self.stop(SendCutoff::Clock)` (`abort()`) before `deliver_clock_fault`, ending the process immediately without orderly `Closing` or Rx `ClockFault` delivery; precedes `Signal` and `CountExhausted` | `send_limit.rs`: `f96a_process_cutoff_precedes_signal_and_count_exhaustion`, `lab_boot_regression_and_doubt_each_require_cutoff`; `idle_wait.rs`: `f96b_pause_clock_fault_outranks_the_lab_mark` | `local 38`, `local 342` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |

### Group G: Timed program startup failures (in order), exit verdicts and target qualification

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| G.S01 | `RunTimes::new(&clock, mode)?` (`timed.rs:253`): boot sample failure, doubt or overflow refuses start before pipe or mount | `limit/tests.rs`: `parent_sets_absolute_times_and_refuses_overflow` | Recorded `tests/planted-defects.txt` lines 20, 527 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.S02 | `io::pipe()?` (`timed.rs:254`): lifetime pipe creation failure (`EMFILE` under `prlimit --nofile=4:4`) returns `Err` before notices or mounting | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs`: `lab_notice_follows_validation` (`lab_lifetime_pipe_failure_precedes_the_notices`) | hosted `S02-notice-before-pipe` (scoped to `io::pipe()` failure; run `52847926242`, `913cc84c`) | Caught at the `EMFILE` pipe case (GitHub Actions `52847926242`, `913cc84c`) |
| G.S03 | `check_namespace(outside)?` (`linux.rs:360`): outer namespace, unreadable mountinfo or shared/slave propagation refuses start before mount | `mount/linux/tests.rs`: `mountinfo_preserves_escaped_paths_and_detects_propagation`; `kernel.rs`: `isolation_is_checked`; `tests/it/lab.rs`: `mount_lab_refuses_outer_namespace_before_announcing_servers` | `container 207`, `container 208` (`4fdb5bb9`) | Caught (Linux Arm64 container, 2026-12-30, `4fdb5bb9`; CI `52815019316`) |
| G.S04 | `ids.check()?` (`linux.rs:361`): zero uid or zero gid refused before mount | `mount/linux/tests.rs`: `zero_uid_or_gid_is_refused` | `container 205` (`4fdb5bb9`) | Caught (Linux Arm64 container, 2026-12-30, `4fdb5bb9`) |
| G.S05 | `target.canonicalize()?` (`linux.rs:362`): nonexistent target path (`ENOENT`) returns `Err` before notice or mount | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs`: `mount_lab_watcher_failure_serves_nothing` (`lab-missing-target`) | hosted `S05-missing-target-made` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.S06 | `is_mounted(&target)?` (`linux.rs:363`): already-mounted target refused before mount | `kernel.rs`: `already_mounted_target_is_refused` (shared `with_mount`) | hosted `401-mounted-target` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| G.S07 | `check_sigchld_not_ignored(...)` (`linux.rs:369`): ignored `SIGCHLD` or bad `/proc/self/status` refused before mount | `parent/tests/process.rs`: `sigchld_disposition_check_accepts_only_unignored_valid_mask` | `local 72` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.S08 | `open_device()?` (`linux.rs:370`, `open_fuse_nonblocking`): `/dev/fuse` open failure (`ENXIO` over fixture-owned Unix socket) returns `Err` before notice or mount | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs`: `lab_notice_follows_validation` (`lab_device_open_failure_precedes_the_notices`) | hosted `S08-notice-on-open-failure` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.S09 | `before_mount()?` (`linux.rs:371`) and unauthenticated warning `writeln!` (`linux.rs:372`): notice follows validation, and warning write is required before `mount_fuse` | `kernel/lab.rs`: `lab_notice_follows_validation`; `tests/it/lab.rs`: `mount_lab_refuses_outer_namespace_before_announcing_servers`; `kernel.rs`: `mount_warning_is_required` | `container 209` (`4fdb5bb9`); hosted `402-no-warning` (run `52847926242`, `913cc84c`) | Caught (Linux Arm64 container, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`) |
| G.S10 | `ironafs_os::mount_fuse(...)?` (`linux.rs:376`): mount syscall failure (`ENOTDIR` on a regular file target) returns `Err` without spawning child or calling detach | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs`: `mount_lab_watcher_failure_serves_nothing` (`lab-file-target`) | hosted `S10-mount-failure-ignored` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.S11 | `identify_new_mount(...)` (`linux.rs:377`): post-mount mountinfo failure writes unconfirmed detach diagnostic naming target and returns `Err` | `parent/tests/mount_table.rs`: `post_mount_identify_failure_names_target_and_reports_unconfirmed` | `local 71` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.S12 | `command.spawn()` `Err(error)` (`timed.rs:277,301`): timed child spawn failure drops pipe writer, runs `run_ordinary_detach`, writes diagnostics and returns `Err` (plus `setpriv` exec failure on missing child) | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs`: `mount_lab_watcher_failure_serves_nothing` (`lab-spawn-error`, `lab-missing-child`) | hosted `S12-spawn-failure-wrong-detach` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.S13 | `ironafs_os::disable_dumps()` (`timed.rs:65`): dump suppression failure refuses start before watchers or serving | `limit/tests.rs`: `dump_suppression_failure_refuses_to_start` | Recorded `tests/planted-defects.txt` line 646 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.S14 | `serving_device(ids)?` (`timed.rs:75`): child uid/gid check, retained privilege check (`check_child_status`) and stdin clone | `mount/linux/tests.rs`: `zero_uid_or_gid_is_refused`, `child_status_refuses_any_retained_privilege`; `kernel.rs`: `isolation_is_checked` | `container 205`, `container 206` (`4fdb5bb9`) | Caught (Linux Arm64 container, 2026-12-30, `4fdb5bb9`) |
| G.S15 | `times.validate(...)` (`timed.rs:77-83`): invalid order, bounds or doubtful/failed clock refuses start | `limit/tests.rs`: `handoff_requires_order_and_a_clean_sample`, `handoff_refuses_each_bound_independently`; `cutoff.rs`: `refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Recorded `tests/planted-defects.txt` lines 499–532 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.S16 | `io::stdout()` clone and `is_fifo()` check (`timed.rs:84-90`): missing parent pipe refused before watchers or serving | `cutoff.rs`: `refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | hosted `403-handoff-not-a-pipe` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| G.S17 | `mount-parent` and `mount-mark` watcher thread spawn (`timed.rs:91-102`): failure serves nothing, parent detaches and fails | `lab_shutdown.rs`: `mount_lab_watcher_failure_serves_nothing` | hosted `omit-parent-watcher`, `omit-mark-watcher`, `watcher-detach-wait-failed`, `failed-start-serves-marker`, `watcher-stale-status` (runs `52810754360`, `52847926242`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| G.S18 | `limit.check()` (`timed.rs:110, 135`): boot clock at/past mark or fault aborts immediately | `limit/tests.rs`: `serving_thread_cuts_off_before_writing_at_mark_or_on_clock_fault`; `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies` | Recorded `tests/planted-defects.txt` line 653 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.S19 | `Link::bind(local, CALLBACK_PORT)` (`timed.rs:143`): UDP port 7001 bind failure (`EADDRINUSE`) returns `Err` from `serve_lab`, parent detaches and fails | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs`: `mount_lab_watcher_failure_serves_nothing` (`lab-port-taken`) | hosted `S19-port-taken-other-port` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.S20 | `SendLimit::new(...)` (`timed.rs:144-154`): invalid order or passed/doubtful handoff calls `limit.stop(reason)` | `send_limit.rs`: `lab_boot_regression_and_doubt_each_require_cutoff` | `local 38` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.S21 | `WatchdogStorage::new(&account)` (`timed.rs:177`) and `stop::reserve_watch(&account)` (`timed.rs:179`): byte-account reservation failure refuses start | `mount/helper/tests.rs`: `watchdog_refuses_startup_without_room_for_shared_state`; `mount/stop/tests.rs`: `stop_watch_charge_includes_counts_and_padding` | `local 55`, `local 56` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.S21b | `device.try_clone()?` (`timed.rs:181`): poll-device duplication failure (`EMFILE` under `prlimit --nofile=6:6` with descriptors 0–4 open and UDP bind taking slot 5) returns `Err` from `serve_lab`, zero peer traffic, parent detaches and fails | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs`: `mount_lab_descriptor_limits_refuse_start_before_service` (`lab-device-dup-limit`) | hosted `V-device-dup-failure-as-success` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.S21c | `stop::channel()?` (`timed.rs:182`, `stop.rs:230`): stop-channel creation failure (`EMFILE` under `prlimit --nofile=7:7` after UDP bind and poll-device clone) returns `Err` from `serve_lab`, zero peer traffic, parent detaches and fails | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs`: `mount_lab_descriptor_limits_refuse_start_before_service` (`lab-stop-channel-limit`) | hosted `V-stop-channel-failure-as-success` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.S22 | `watchdog.with_device(...)` helper thread spawn (`mount.rs:181`, `EAGAIN` under `RLIMIT_NPROC=3`) | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs`: `mount_lab_watcher_failure_serves_nothing` (`lab-helper-limit`) | hosted `S22-helper-failure-as-success` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.S23 | `MountLink::new(...)` (`timed.rs:188`): refuses blocking `/dev/fuse` fd or unreadable `/proc/self/fdinfo` | `link/tests.rs`: `require_nonblocking_device_accepts_set_and_rejects_clear_or_unreadable`; `tests/it/link.rs`: `mount_link_new_rejects_blocking_device_and_accepts_nonblocking_alias`; `nonblocking/tests.rs`: `fdinfo_parser_reads_octal_flags_and_rejects_malformed_or_zero_flag` | `local 105`, `local 107`, `container 204` (`4fdb5bb9`) | Caught (local run on macOS Arm64 and Linux Arm64 container, 2026-12-30, `4fdb5bb9`) |
| G.S24 | `Identity::draw` (`timed.rs:189`, `adapter::with_owner`), `with_idle_service` (`timed.rs:193-194`) and `adapter::prepare` (`timed.rs:195-196`): run-UUID draw failure, idle-service and safety-storage failures refuse start and refund prior charges (failure of the OS random call `ironafs_os::fill_random` on a running kernel remains a limit; section 5) | `crates/ironafs-rx-lab/src/mount/adapter/tests.rs`: `failed_uuid_draw_refuses_owner_before_start`; `ironafs-crypto`: `start_refuses_unavailable_source_with_its_code`; `owner/tests.rs`: `idle_setup_refuses_failed_clock_reselection_and_used_owner`, `safety_funding_refuses_used_closed_and_stopped_owners`, `funded_owner_refuses_to_replace_its_callback_storage`; `driver/direct/tests.rs`: `startup_refuses_each_driver_reservation_and_returns_prior_charges`; `mount/adapter/tests.rs`: `startup_refuses_each_network_reservation_and_returns_driver_charges` | `local 384` (`bc8bcab4`); recorded `tests/planted-defects.txt` line 110, `local 52`–`54`, `local 57`, `local 58` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30; `384` on `bc8bcab4`; `52`–`54`, `57`, `58` and recorded line 110 on `4fdb5bb9`) |
| G.S25 | `adapter::start(&mut owner, ...)` (`timed.rs:197-207`): both location refusal and root-call refusal (opcode 132 after location succeeds) in `serve_lab` call `device.stopping()`, `close_owner(&mut owner)` and exit 1 via `ServeError::Setup`, then parent detaches and fails. The root-refusal test checks that location DATA precedes root DATA and that a location ACK was sent, not the ACK's order before the root DATA; that order at the client's socket follows from the drain before the location result returns (`Owner::take_with`, `crates/ironafs-client/src/owner/calls.rs:330`), read in the code, not shown by this test | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs`: `mount_lab_watcher_failure_serves_nothing` (`lab-peer-refused`, location refusal), `mount_lab_root_refusal_after_location_fails_and_detaches` (root refusal) | hosted `S25-refused-start-hidden`, `V-root-refusal-as-success` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`) |
| G.E01 | Child exit verdicts (`mount.rs:idle_exit`, `exit_status`, `helper.rs`, `ProcessLimit::cutoff`): `0` only on `(DeviceEnd \| Destroy) && closing_clean && writes_accepted`; `1` on other `DirectEnded`/`ServeError`; `124` on armed helper expiry; `125` on a gone helper or an abandoned serving owner; `SIGABRT` on cutoff | `mount/tests.rs`: `f97f_child_success_requires_a_clean_device_end_and_accepted_writes`, `owner_closed_after_loop`, `helper_ends_what_hangs`; `mount/helper/tests.rs`: `signalling_a_gone_helper_exits_with_125`; `lab_shutdown.rs`: `mount_lab_clean_unmount_reaps_child_and_detaches`, `mount_lab_sigterm_is_a_failed_run_and_detaches`, `mount_lab_rejected_device_write_fails_after_outside_unmount`, `mount_lab_mark_ends_idle_child_and_detaches` | `local 41`, `local 42`, `local 63` (`4fdb5bb9`); hosted `E-clean-exit`, `A-sigterm-as-success`, `B-rejected-write-as-device-end`, `C-cutoff-exit-1` (runs `52810754360`, `52847926242`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; GitHub Actions `52847926242`, `913cc84c`) |
| G.E02 | Parent exit verdicts (`limit.rs:RunVerdict`, `parent.rs:supervise_timed_parent`): `Good` -> `0` only on `Success` before mark + detach proved before end + no detach timeout; `CutOff` -> `1`; `Failed` -> `1`; stderr sink failure never turns failure into `0` | `limit/tests.rs`: `parent_verdict_requires_both_timely_observations_and_success`, `final_diagnostics_ignore_sink_failure_and_preserve_exit_status`; `parent/tests/{reports,ordinary_detach,cutoff,process}.rs` | `local 47`, `local 48`, `local 49`, `local 64`–`67`, `local 73`–`77`; recorded `tests/planted-defects.txt` lines 611–637 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| G.QUAL.1 | Target kernel direct-I/O mapping settlement (`ADR 0004 C15.5`, `first-read-only-mount.md` §5.11 point 2) | Not a condition of an isolated lab run on synthetic data. `first-read-only-mount.md` §5.11 point 2 states: *"Isolated tests only: on a machine with no ordinary user and no real data, with accounts and sessions that the fixture makes, and ends only after the mount is gone ... By C15, point 5 (Firm), a kernel whose mappings are not settled 'does not qualify'."* Unsettled mappings bar ordinary use (and ADR 0020 item 20 confirms disposable synthetic tests may run while Q3 gates ordinary use). | None | Not a condition of an isolated lab run; noted in section 5 |
| G.QUAL.2 | Kernel mount cases built and run on the `x86_64-unknown-linux-musl` release binary target | All 61 kernel cases on Ubuntu 24.04 (`Linux 7.0.0-1020-azure`, quiet minute: 241 wait returns, `11.6 ms` owner CPU in 60 s) and 60 on Ubuntu 26.04 (`Linux 7.0.0-1021-aws`) in GitHub Actions run `52847926242` (built from untouched program source on `913cc84c`, with only a never-merged test-build gate lift on test code and `ironafs-os`'s descriptor-passing module) | Hosted plants on `913cc84c` in the same run (`52847926242`); see section 4 | Passed (GitHub Actions `52847926242`, `913cc84c`; binary SHA-256 differs from lab binary, see section 4) |

### Group H: `ADR 0015`, points 1 to 6

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| H.1a | Point 1 (incoming connection has no credentials and is never taken for an outgoing connection): incoming Rx connections live in `Acceptor` (no credential context, token, capability, grant or cache namespace, and no outgoing-call API), and `route_read` separates incoming initiator frames from outgoing `Machine` connections | `crates/ironafs-client/tests/it/transport.rs`: `closed_admission_counts_only_valid_starts_as_no_service`, `short_data_prefix_uses_direction_for_both_counts` | `local 1` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| H.1b | Point 1 (clock-era sharing): `open`, `start` and pre-open deadline claim share the first clock era with the acceptor | `transport.rs`: `open_and_start_share_the_first_clock_era_with_the_acceptor`, `pre_open_deadline_claim_starts_the_acceptors_clock_era`; `owner/transport/tests.rs`: `constructor_and_sponsored_answer_start_doubt_recovery_at_the_observation` | `local 343` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| H.2 | Point 2 (permission on both server kinds): null, anonymous and FIPS effective policy control both `Server::Location` and `Server::File`; denying anonymous or requiring FIPS closes open admission | `exchange.rs`: `null_permission_changes_apply_to_both_kinds`, `effective_policy_controls_each_server_kind`, `denying_anonymous_access_closes_open_admission`, `requiring_fips_closes_open_admission` | `local 2` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| H.3a | Point 3 (closed admission vs opening on fileserver open only): while `Closed`, valid callback starts count as `NoService` and draw no answer; opening `Server::Location` leaves admission `Closed`; only opening `Server::File` opens admission | `transport.rs`: `closed_admission_counts_only_valid_starts_as_no_service` | `local 3`, `local 8` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| H.3b | Point 3 (registration before first DATA): callback service is constructed on the local endpoint in `Owner::new` and admission opens on `Server::File` open before the first fileserver DATA hand-off leaves the socket; first-contact `65538` and `213` are answered on the wire immediately on first hand-off and one crossed-opening retry succeeds | `crates/ironafs-client/src/owner/tests.rs`: `first_fileserver_data_handoff_has_callback_registration`; `crates/ironafs-client/tests/it/exchange.rs`: `crossed_first_contact_retries_once_then_publishes_current_tickets`; `mount/crossings.rs`: `two_volume_start_survives_first_contact`, `limited_two_volume_start_survives_first_contact` | `local 4` (`4fdb5bb9`, startup retry); `local 385` (`bc8bcab4`, registration before first DATA); `local 392` (`bf156d81`, registration at first DATA hand-off) | Caught (local run on macOS Arm64, 2026-12-30; `4` on `4fdb5bb9`; `385` on `bc8bcab4`; `392` on `bf156d81`) |
| H.4 | Point 4 (closing triggers and 50 ms settlement): policy removal/tightening, `Close::ServiceLost`, `Close::Shutdown` and exhausted count enter `Closing`, retire file links, finish within 50 ms awake, veto location if late, spare location on clean service loss, settle each cut once and never restore location permit to a fenced link | `owner/tests.rs`: `callback_service_loss_retires_the_open_file_connection`, `failed_closing_entry_retires_location_before_finish`, `a_clean_finish_ends_a_location_call_at_its_deadline`, `an_unclean_closing_retires_the_location_connection`; `exchange.rs`: `each_policy_and_shutdown_cut_settles_once`, `late_closing_vetoes_location_even_after_policy_recovers`, `clean_service_loss_leaves_location_permitted`, `location_permit_never_returns_to_a_fenced_connection`; `fences.rs`: `closing_uses_the_same_bound_at_open_and_finish`, `begin_and_take_finish_an_overdue_closing_first`, `a_closing_outranks_a_call_that_ran_out_at_the_same_sample`, `an_overdue_closing_outranks_a_location_deadline_at_the_same_sample`, `a_location_call_ends_at_the_entry_of_a_closing_that_spares_it` | `local 5`, `local 9`, `local 116` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| H.5 | Point 5 (purge and ticket fencing before reopening): `period` advances on `Closing`, acceptor slots (queued and committed) and timers purge before reopening, pre-Closing tickets fail after reopening even with same count and link, and `Closing` keeps counting cut prefixes until `Closed` | `owner/transport/tests.rs`: `publication_fences_the_ticket_period_even_with_the_same_count_and_link`, `closing_counts_cut_prefixes_until_admission_is_closed`, `staged_reply_and_publication_check_current_generation`; `fences.rs`: `a_ticket_from_before_closing_is_refused_after_admission_reopens` | `local 6` (`4fdb5bb9`); `local 386`, `local 387` (`bc8bcab4`) | Caught (local run on macOS Arm64, 2026-12-30; `6` on `4fdb5bb9`; `386`, `387` on `bc8bcab4`) |
| H.6 | Point 6 (incoming-only trust lowering and pre-drop counting): every incoming datagram outside exact harmless controls advances the run-wide count before lookup, routing or drop and never grants, extends or restores trust | `transport.rs`: `receive_counts_identity_question_near_misses`, `receive_exempts_only_the_listed_packet_types`, `receive_counts_data_with_initiator_or_high_flags`, `short_data_prefix_uses_direction_for_both_counts`; `fences.rs`: `publication_drain_counts_hints_and_pre_lookup_drops_without_routing`; `mount/verdicts.rs`: `break_at_each_point`, `final_read_drain_fences_breaks_and_resets_and_allows_harmless_packets` | `local 7`, `local 14`, `local 33` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |

### Group I: Supporting properties not covered by Groups A to H

| Case | What must be seen | Deciding tests | Plant (revision) | Result |
|---|---|---|---|---|
| I.1 | Any server-backed object answer or refusal lacking its read check fails closed and discards its reservation (ADR 0015 row 2) | `crates/ironafs-client/src/mount/tests.rs`: `object_answers_without_checks_fail_closed` | Recorded `tests/planted-defects.txt` lines 483, 490 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| I.2 | Bounded 1–250 ms Linux `poll_mount` over `(device, udp, stop, None)` refuses out-of-range waits, never retries `EINTR`, verifies `O_NONBLOCK` via `/proc/self/fdinfo` and checks `O_NONBLOCK` against `<fcntl.h>` | `poll_mount/tests.rs`: `impossible_slots_and_unknown_bits_are_refused`; `udp4/tests.rs`: `wait_mount_forwards_three_roles_in_order_without_network_change`; `nonblocking/tests.rs`: `fdinfo_parser_reads_octal_flags_and_rejects_malformed_or_zero_flag`, `c11_proof_source_embeds_target_identity_and_o_nonblock_checks`; `link/tests.rs`: `require_nonblocking_device_accepts_set_and_rejects_clear_or_unreadable`, `map_mount_poll_translates_quiet_timeout_ready_and_interrupted`; `linux_poll_mount/tests/kernel.rs`: `native_wrapper_refuses_out_of_range_intervals`, `closed_stop_reports_hangup`; `mount/linux/tests.rs`: `nonblocking_opener_sets_flag_returns_would_block_and_keeps_mode_across_aliases`, `o_nonblock_matches_target_fcntl_header`; `tests/it/link.rs`: `mount_link_new_rejects_blocking_device_and_accepts_nonblocking_alias` | `local 103`–`108`, `container 201`–`204` (`4fdb5bb9`) | Caught (local run on macOS Arm64 and Linux Arm64 container, 2026-12-30, `4fdb5bb9`; CI `52815019316`) |
| I.3 | `StopWatch` and nonblocking stop channel latch atomically before waking up to 16 wakers, drop wakers after unlock, write wake byte on unwind and coalesce on `WouldBlock` | `crates/ironafs-rx-lab/src/mount/stop/tests.rs`: `stop_watch_latches_before_collecting_wakers`, `stop_watch_latches_wakes_registered_wakers_once_and_enforces_bound`, `deregister_and_full_register_drop_wakers_after_releasing_mutex`, `stop_close_and_drop_still_attempt_wake_byte_when_a_waker_unwinds`, `full_buffer_coalesces_without_closing_writer` | `local 109`–`113` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| I.4 | Bounded kept state between requests: at most 4,096 connection identities, two kept connections (location and file), thrown-away host UUID, distinct server endpoints | `crates/ironafs-rx/tests/it/machine/lifecycle.rs`: `identity_bound_counts_closed_pairs_before_drawing`; `mount/model.rs`: `connections_are_kept`; `mount/lab/tests.rs`: `refuses_each_invalid_endpoint_in_either_role` | `local 24`, `local 46`; recorded `tests/planted-defects.txt` line 674 (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| I.5 | Optional `fs.inline_bulk_status` listing kinds: 64-entry failure record, 1 s / half-interval window, second-silence skip, deferred retirement, no failure record on `SocketGap`, child breaks cross held tickets (F73–F91) | `mount/adapter/tests.rs`: `f76_f80_f87_nested_model_pages_measure_calls_and_recover_after_one_silence`; `owner/kinds/tests.rs`: `socket_gap_ends_kind_work_without_a_record_or_retirement`, `f84_f90_child_packet_in_last_drain_crosses_the_page_ticket`; `kernel/acceptance.rs`: `f80_nested_kernel_commands_get_kinds_within_call_bounds`, `f87_kernel_listing_continues_after_one_lost_kind_request` | `local 25`, `local 26`, `local 32` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; kernel F80/F87 passed CI `52815019316`) |
| I.6 | Link reuse and retirement on required calls (F37), single crossed first-root repeat (F72), deferred file-connection retirement (F67, F74, F78), and `NotSent(SocketGap)` preservation on startup repeat | `listing/reuse.rs`: `an_on_time_abort_or_reply_keeps_its_connection_after_a_late_verdict`; `mount/crossings.rs`: `two_volume_start_does_not_repeat_a_malformed_crossed_root`, `forgetting_a_refused_crossing_retires_its_file_connection`; `owner/calls/tests.rs`: `socket_gap_stays_unsent_on_a_startup_repeat` | `local 4`, `local 27`, `local 28`, `local 29`, `local 35` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| I.7 | 1 ms Linux IPv4 `poll_read` runs only with all due times at least 10 ms away and rechecks boot time on return (#626) | `owner/calls/tests/wait_read.rs`: `step2_and_step3_saved_only_near_due_blocks_socket_wait` | `local 37` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; `linux_poll_read` passed CI `52815019316`) |
| I.8 | Production clock crate multi-clock wait fault detection (#497, #498) and pre-1970 timestamp refusal with `EIO` in `fuse_attr` (#503) | `crates/ironafs-clock/src/driver/tests.rs`: `boot_wait_detects_awake_failure_before_accepting_a_signal`; `driver/direct/tests.rs`: `negative_lookup_and_getattr_refuse_with_eio_and_keep_serving` | `local 44`, `local 45` (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| I.9 | Time arithmetic, XDR, crypto, config, VFS bounds, FUSE codec, listing status and existing binding/crossing rules (F4–F17, F20–F33, F40–F47, F62–F71) | Full crate suites in `ironafs-time`, `ironafs-xdr`, `ironafs-crypto`, `ironafs-config`, `ironafs-vfs`, `ironafs-fuse`, `ironafs-proto`, `ironafs-client`, `ironafs-rx-lab`, plus `session::tests::a_no_reply_request_with_a_pending_id_is_refused` | `local 50`; all **91 of 91** recorded guards in `tests/planted-defects.txt` (`ironafs-time` lines 20–67, `ironafs-xdr` 72–91, `ironafs-crypto` 96–115, `ironafs-config` 120–139, `ironafs-vfs` 144–320, `ironafs-fuse` 325–446 with corrected line 325, `ironafs-client`/`ironafs-proto` 448–495, lab times and limits 499–679) | Caught: 91 of 91 recorded guards and `local 50` (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`; CI `52815019316`) |
| I.10 | Fixed startup safety storage under `PROCESS_BYTES` (`Account`, `DirectStorage`, `Owner::with_safety`, `WatchdogStorage`, `StopWatch` padding/accounting, `Machine`/`Acceptor` safety) and operation at the ceiling (slot 4,096, 16-byte terminal workspace, `OpenError::Allocation`, gone helper exit 125) (#662) | `ironafs-budget`: `fixed_capacity_is_charged_before_allocation_and_excess_is_refused`; `driver/direct/tests.rs`: `startup_refuses_each_driver_reservation_and_returns_prior_charges`, `direct_ingress_keeps_a_token_for_release`, `direct_loop_writes_terminal_success_and_refusal_from_the_startup_workspace`; `owner/tests.rs`: `safety_funding_refuses_used_closed_and_stopped_owners`, `funded_owner_refuses_to_replace_its_callback_storage`; `mount/helper/tests.rs`: `watchdog_refuses_startup_without_room_for_shared_state`, `signalling_a_gone_helper_exits_with_125`; `mount/stop/tests.rs`: `stop_watch_charge_includes_counts_and_padding`; `machine/tests.rs`: `machine_refuses_second_safety_installation`, `each_open_reservation_can_fail_without_spending_an_identity`; `acceptor.rs`: `acceptor_refuses_second_safety_installation`; `owner/listing/tests/prepared.rs`: `last_identity_opens_and_the_next_open_reports_exhaustion` | `local 51`–`63` (including `local 56` for `StopWatch` accounting) (`4fdb5bb9`) | Caught (local run on macOS Arm64, 2026-12-30, `4fdb5bb9`) |
| I.11 | Child boot-clock mark cutoff proved distinct from parent `SIGKILL` by earlier child mark, polled liveness with final observation gap bounded at `MAX_PRE_MARK_GAP = 250 ms` (polling cannot distinguish an exit inside the final 250 ms gap from an exit at the mark), and `SIGSTOP` parent-cutoff case | `cutoff.rs`: `mark_cuts_off_startup_idle_calls_and_owed_replies`; `lab.rs`: `mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches`, `sending_mark_ends_a_pending_crossing_and_detaches`; `lab_shutdown.rs`: `mount_lab_mark_ends_idle_child_and_detaches`, `mount_lab_mark_ends_child_after_idle_answer_and_detaches` | hosted `C-cutoff-exit-1`, `G-early-child-abort-250ms`, `H1-mark-watcher-no-cutoff`, `H3-early-child-abort-1s`, `H4a-busy-request-exits`, `H4b-crossing-request-exits`, `H6-lose-final-250ms`, `H7-skip-parent-sigkill` (run `52847926242`, `913cc84c`) | Caught (GitHub Actions `52847926242`, `913cc84c`; CI `52815019316`) |
| I.12 | One-volume lookup refusal checked on both sides of its deadline (`ENOENT` `-2` at 1 ns before, `ETIMEDOUT` `-110` at deadline); stop-time deadline re-sample after transport close on the `Legacy` branch (`Stale` 1 ns before, `TimedOut` at deadline, with `OwnerRefusal`) and device-side replacement (`-116` and `-110`), shown by two separate tests (core half and device half). Non-conditions and remaining limits: kernel UDP drop counter and network observer (ADR 0015 "Prerequisites"), dynamic step-b memory charging (#633), direct `MountRunner::stop` call in `CheckedAnswer`/`CheckedReplacement` (unreachable from `serve_direct`), OS random failure on a running kernel, and the remaining suspend limits in section 5 | `crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs`: `one_volume_lookup_refusal_is_replaced_at_its_deadline`; `crates/ironafs-client/src/owner/listing/tests/prepared.rs`: `legacy_lookup_stop_samples_deadline_after_transport_close` (core half); `crates/ironafs-fuse/src/driver/direct/tests.rs`: `f97c_unclaimed_reply_is_replaced_after_closing` (device half, two rows: `-116` and `-110`) | `local 391` (`bc8bcab4`); `local 393` (`bf156d81`); `local 313` (`4fdb5bb9`, device half: the shared check that the staged reply is replaced, planted before the two rows were added) | Caught (local run on macOS Arm64, 2026-12-30; `313` on `4fdb5bb9`; `391` on `bc8bcab4`; `393` on `bf156d81`); remaining non-conditions and limits recorded in section 5 |

### Owed by each lab run

- **Arming and recording the external network cut (F61)** (`first-read-only-mount.md` §5.11 points 5 and 7): the cut mechanism itself was qualified outside the client program on 2026-12-27 (`mount-sender-1`, `mount-queued-1`, `mount-suspended-2` and red run `mount-late-1` in [2026-12-28-591-lab-mount-evidence.md](2026-12-28-591-lab-mount-evidence.md)), and changes to the client binary do not touch it. Each live run must still arm the cut before startup on an independent clock with margin before the 120 s end and record both clocks and the capture.
- **Operational lab rules (`first-read-only-mount.md` §5.11 points 2 and 6; ADR 0015 "Prerequisites"):** owner approval for the run, network isolation from all other hosts, synthetic data only, one anonymous context, one or two named RW volumes on the fixed fileserver, and a per-run host UUID thrown away afterwards.
- **Real-server observations** on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (traffic only to the two named endpoints, no packet after the cut or end, idle answered and unanswered server calls, listing-kind counts). Real-server loss measurement is not a condition of a run and opens no gate (ADR 0015, "Prerequisites").

## 4. Kernel cases and hosted plants

### Linux kernel cases in CI (run `52815019316`)

CI run `52815019316` passed all jobs on the same tree as
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (alongside full local
`cargo xtask check` on macOS Arm64, exit 0, 4,450 tests;
[2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md)).
The `os-linux` matrix runs on four systems: Ubuntu 24.04 x86-64, Ubuntu 24.04
Arm64, Ubuntu 26.04 x86-64 and Ubuntu 26.04 Arm64 (each with glibc and musl
ABI/OS lanes, plus glibc 2.28 on x86-64 and Arm64 for `ironafs-os`).

On the four glibc systems, all 58 multi-system lab-mount kernel cases in
`crates/ironafs-rx-lab/src/mount/tests/kernel/` passed in CI run `52815019316`,
and the 59th case (`idle::mount_lab_quiet_minute_stays_within_idle_budget`)
passed on Ubuntu 24.04 x86-64 (the one lane where CI runs it). All native
`ironafs-os` tests, all `ironafs-fuse` kernel mount tests,
`o_nonblock_matches_target_fcntl_header` (across all eight native glibc and
musl lanes) and `check-abi` passed. Commit
`2d00ae0aa2d8eb4b9da765631317190a52b2881f` added the two new start-failure
kernel cases from `bc8bcab47e798020b5534fe0065b2f409ffa88ab`
(`lab_shutdown::mount_lab_descriptor_limits_refuse_start_before_service` and
`lab_shutdown::mount_lab_root_refusal_after_location_fails_and_detaches`) to
both CI workflows (`ci.yml` and `ci-main.yml`), bringing the inventory to
**61 cases in all** (60 on all four systems once CI has run them, plus the
61st quiet-minute case on Ubuntu 24.04 x86-64). Those two new cases have run
so far in the hosted musl release and fault runs (`52844233055` and
`52847926242`); this change's pull request CI will run them on all four glibc
lanes (not claimed yet).

- **Musl release target on a real mount (GitHub Actions run `52847926242`, `913cc84c`):**
  built `ironafs-rx-mount` and `mount-socket-child` as
  `x86_64-unknown-linux-musl` `--release` from the untouched program source
  (`rustc 1.100.0 (0ef1bc386 2026-11-09)`), and built the kernel cases for the
  same target and profile. The kernel cases are gated to `target_env = "gnu"`
  in the tracked source; for the test build only, the never-merged measurement
  branch lifted that gate on test code and on `ironafs-os`'s descriptor-passing
  module (which only tests call here). All **61 of 61** kernel cases passed on
  Ubuntu 24.04 x86-64 (`Linux 7.0.0-1020-azure`), including the quiet minute (`241` wait
  returns and `11.6 ms` of owner CPU in 60 s). All **60 of 60**
  multi-system kernel cases passed on Ubuntu 26.04 x86-64 (`Linux 7.0.0-1021-aws`; the
  quiet minute runs only on 24.04 by design). The SHA-256 of `ironafs-rx-mount`
  built on those runners
  (`5bdf71295d5c8ede1edd6b1f26381788dbce383caf696271d03c8da5dc25f854`) matches
  the earlier hosted musl builds and differs from the lab program's
  (`eebe5da4b0085eb7ade53221879b54af72bf977ff5daf87abe0d848e9ed9ec5a`); the
  build directories differ, and we did not prove that this is the only cause.
- **F60 passing exit and peer timestamps (GitHub Actions run `52847926242`, release `x86_64-unknown-linux-musl`):**
  on Ubuntu 24.04 (`Linux 7.0.0-1020-azure`), `SIGKILL` of the parent, parent exit observed
  `1.12 ms` and child exit `1.14 ms` after it, last peer packet
  `3.64 ms` before the `SIGKILL`, both peers quiet after the exit fences;
  limit `100 ms`. On Ubuntu 26.04 (`Linux 7.0.0-1021-aws`), parent exit `1.09 ms` and
  child exit `1.10 ms` after `SIGKILL`, last peer packet `2.96 ms`
  before the `SIGKILL`, both peers quiet after the exit fences; limit `100 ms`.

| Group (count) | Kernel cases in `mount::tests::kernel::` | Systems |
|---|---|---|
| Isolation, mount hygiene and watchdog (9) | `helper_ends_self_open`, `outside_unmount`, `dead_child_leaves_no_mount`, `isolation_is_checked`, `mount_ends_before_accounts`, `mount_warning_is_required`, `child_spawn_failure_detaches_mount`, `already_mounted_target_is_refused`, `replacement_mount_is_left_alone` | All 4 (CI `52815019316`; musl 24.04 & 26.04 in `52847926242`) |
| Cutoff and parent death on models (6) | `cutoff::late_or_doubtful_detach_finishes_cleanup_and_fails_the_run`, `cutoff::refuses_invalid_handoffs_before_start_and_aborts_without_a_core`, `cutoff::mark_cuts_off_startup_idle_calls_and_owed_replies`, `cutoff::destroy_reply_is_subject_to_the_mark`, `cutoff::outside_unmount_observes_the_last_request_and_run_verdict`, `cutoff::parent_death_ends_idle_busy_and_blocked_child_with_helper_alive` | All 4 (CI `52815019316`; musl 24.04 & 26.04 in `52847926242`) |
| Idle-service `RunMode::Lab` loopback and crossing (6) | `lab::lab_notice_follows_validation`, `lab::mount_lab_answers_a_fileserver_call_while_idle`, `lab::mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches`, `lab::killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount`, `lab::mount_lab_crosses_to_the_second_model_over_loopback`, `lab::sending_mark_ends_a_pending_crossing_and_detaches` | All 4 (CI `52815019316`; musl 24.04 & 26.04 in `52847926242`) |
| Idle-service `RunMode::Lab` shutdown and watchers (8) | `lab_shutdown::mount_lab_sigterm_is_a_failed_run_and_detaches`, `lab_shutdown::mount_lab_rejected_device_write_fails_after_outside_unmount`, `lab_shutdown::mount_lab_mark_ends_idle_child_and_detaches`, `lab_shutdown::mount_lab_mark_ends_child_after_idle_answer_and_detaches`, `lab_shutdown::mount_lab_parent_death_ends_idle_child_and_releases_namespace`, `lab_shutdown::mount_lab_parent_death_ends_child_after_idle_answer_and_releases_namespace`, `lab_shutdown::mount_lab_watcher_failure_serves_nothing`, `lab_shutdown::mount_lab_clean_unmount_reaps_child_and_detaches` | All 4 (CI `52815019316`; musl 24.04 & 26.04 in `52847926242`) |
| Idle-service `RunMode::Lab` descriptor-limit and root-refusal starts (2) | `lab_shutdown::mount_lab_descriptor_limits_refuse_start_before_service`, `lab_shutdown::mount_lab_root_refusal_after_location_fails_and_detaches` | Ubuntu 24.04 & 26.04 x86-64 in `52847926242` (and `52844233055`); scheduled on all 4 in CI from `2d00ae0a` (pending PR CI) |
| Nonblocking FUSE withdrawal (1) | `withdrawal::withdrawn_ready_request_returns_driver_to_idle_before_next_request` | All 4 (CI `52815019316`; musl 24.04 & 26.04 in `52847926242`) |
| Quiet-minute idle cost (1) | `idle::mount_lab_quiet_minute_stays_within_idle_budget` (241 returns, ~20–34 ms owner-thread CPU on glibc CI, `11.6 ms` on musl release vs 50 ms limit) | Ubuntu 24.04 x86-64 only (CI `52815019316`; musl `52847926242`) |
| Two-volume crossing (9) | `crossing::crossed_model_lists_reads_and_keeps_links`, `crossing::crossed_entrances_keep_linux_parents`, `crossing::both_locations_precede_roots_and_replacements_are_requalified`, `crossing::crossing_rights_and_text_refuse_before_the_target`, `crossing::checked_refusals_and_call_failures_settle_their_own_links`, `crossing::full_holders_replay_thirty_two_edges_and_refuse_the_next`, `crossing::crossed_handles_replay_and_release_independently`, `crossing::an_uncertain_crossed_open_write_ends_the_mount`, `crossing::a_reached_incarnation_difference_finishes_only_its_handle` | All 4 (CI `52815019316`; musl 24.04 & 26.04 in `52847926242`) |
| Acceptance, listing kinds, large reads and links (19) | `acceptance::listings_keep_kernel_order`, `acceptance::f80_nested_kernel_commands_get_kinds_within_call_bounds`, `acceptance::f87_kernel_listing_continues_after_one_lost_kind_request`, `acceptance::file_sizes_match_digests`, `acceptance::small_reads_fetch_each_content_octet_once`, `acceptance::middle_read_crosses_four_mib`, `acceptance::oversized_file_fails_without_bytes`, `acceptance::mutations_are_refused_without_model_calls`, `acceptance::later_read_sees_changed_model_bytes`, `acceptance::follows_a_relative_link`, `acceptance::dangling_link_is_listed_but_cannot_be_opened`, `acceptance::looping_link_gets_the_kernel_error`, `acceptance::readlink_returns_exact_model_octets`, `acceptance::mount_point_is_refused_without_showing_a_link`, `acceptance::set_uid_root_gains_nothing`, `acceptance::passed_descriptor_reads`, `acceptance::silent_reads_and_interrupt_end_within_queue_bound`, `acceptance::outside_unmount_ends_slow_read`, `acceptance::busy_mount_detaches_lazily` | All 4 (CI `52815019316`; musl 24.04 & 26.04 in `52847926242`) |

### Hosted plants (GitHub Actions run `52847926242`)

Run `52847926242` ran on Ubuntu 24.04 x86-64 at the tests of `913cc84cd64405d14ae2a2ac4432253ae3b9be3c` (program
files identical to `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`). All 45 hosted
plants — the 30 older plants (originally run in `52810754360` on
`60779582a5cd4879414adff01f1282572db74016`, now re-run on the final tests),
12 prior additions (`401`–`403`, `idle-reset-reply-wrong-status`, and
`S02`–`S25` with `S02-notice-before-pipe` scoped to `io::pipe()` failure),
and three new start-failure plants (`V-device-dup-failure-as-success`,
`V-stop-channel-failure-as-success` and `V-root-refusal-as-success`) — were
split across six shards. All 12 of 12 unmodified shard controls passed
(`control-start` before planting and `control-end` after restoring), and
**45 of 45** faults were caught.

The result column quotes the failing check's own output.

Earlier hosted runs (history only; `52847926242` is the evidence here):

- Run `52844233055` on `bc8bcab47e798020b5534fe0065b2f409ffa88ab` ran the same
  45 faults and caught all 45 before the final test-message commit `913cc84cd64405d14ae2a2ac4432253ae3b9be3c`.
- Run `52837623051` on `6f33dbcb5c048e35e1cec07522be1f3127b0c078` ran the
  earlier set before the last tests and caught 42 of 42.
- Run `52834819806` on `d4671e0d59a3a8dd7e940eeba3d9a0fa8772cf4d` passed all
  controls and caught 41 of 42 faults; the 42nd
  (`idle-reset-reply-wrong-status`) failed its intended check, but the runner
  script expected another text (corrected before `52837623051`).
- Run `52831712085` on `4dd75188f0ee0129b95d439431135fd3b259d93a` is **not
  evidence**: one unmodified case failed on one of six runners because the
  test's own probe took a process slot (repaired in
  `d4671e0d59a3a8dd7e940eeba3d9a0fa8772cf4d`), and one fault was red for that
  reason.

| Hosted plant | File | Fault in words | Deciding test(s) | Result |
|---|---|---|---|---|
| `idle-cost` | `crates/ironafs-client/src/owner/idle_wait.rs` | Shorten `IDLE_SLICE` from 250 ms to 100 ms | `idle::mount_lab_quiet_minute_stays_within_idle_budget` | Caught (`quiet budget:`) |
| `idle-socket-gap` | `crates/ironafs-client/src/owner/idle_wait.rs` | Repeat `wait_mount` up to 7 extra times on timeout without an owner turn | `idle::mount_lab_quiet_minute_stays_within_idle_budget` | Caught (`UDP empty receive gap`) |
| `quiet-armed-traffic` | `crates/ironafs-rx-lab/src/mount/tests/kernel/idle.rs` | Inject an idle callback answer after `quiet-armed` | `idle::mount_lab_quiet_minute_stays_within_idle_budget` | Caught (`quiet budget:`) |
| `quiet-late-traffic` | `crates/ironafs-rx-lab/src/mount/tests/kernel/idle.rs` | Inject an idle callback answer before final packet count check | `idle::mount_lab_quiet_minute_stays_within_idle_budget` | Caught (`traffic during quiet window`) |
| `quiet-silent-receive` | `crates/ironafs-rx-lab/src/mount/tests/kernel/idle.rs` | Send a silent procedure-205 probe after `quiet-started` | `idle::mount_lab_quiet_minute_stays_within_idle_budget` | Caught (`quiet transport traffic:`) |
| `quiet-clock-pair` | `crates/ironafs-rx-lab/src/mount/tests/kernel/idle.rs` | Add 300 ms skew to awake sample after `quiet-started` | `idle::mount_lab_quiet_minute_stays_within_idle_budget` | Caught (`suspend:`) |
| `quiet-last-wake-traffic` | `crates/ironafs-rx-lab/src/mount/tests/kernel/idle.rs` | Inject a silent procedure-205 datagram on the terminating wake | `idle::mount_lab_quiet_minute_stays_within_idle_budget` | Caught (`quiet transport traffic: 1 receives`) |
| `withdrawal` | `crates/ironafs-fuse/src/driver/direct.rs` | Treat `WouldBlock` on receive as `ReceiveError` instead of returning to idle | `withdrawal::withdrawn_ready_request_returns_driver_to_idle_before_next_request` | Caught (`cause: ReceiveError`) |
| `receive-without-poll` | `crates/ironafs-fuse/src/driver/direct.rs` | Bypass `core.idle(IdleProbe::First)` and read without poll readability | `withdrawal::withdrawn_ready_request_returns_driver_to_idle_before_next_request` | Caught (`post-INIT receive without device readability from poll`) |
| `omit-parent-watcher` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Omit spawning the `mount-parent` watcher thread | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`left: false`) |
| `omit-mark-watcher` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Omit spawning the `mount-mark` watcher thread | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`watcher control: both started`) |
| `watcher-detach-wait-failed` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Return `Other` error on `umount` exit | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`umount wait failed:`) |
| `failed-start-serves-marker` | `crates/ironafs-rx-lab/tests/fixtures/mount/socket_child.rs` | Serve models and write `child-pid` even when startup failed | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`lab-parent-limit-one: startup returned`) |
| `watcher-stale-status` | `crates/ironafs-rx-lab/tests/fixtures/mount/socket_child.rs` | Return an observation error after writing two watcher tasks | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`watcher observation failed`) |
| `A-sigterm-as-success` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Treat child exit by `SIGTERM` as success | `lab_shutdown::mount_lab_sigterm_is_a_failed_run_and_detaches` | Caught (`left: Some(0)`) |
| `B-rejected-write-as-device-end` | `crates/ironafs-fuse/src/driver/direct.rs` | Classify rejected device write as `DeviceEnd` instead of `UnacceptedWrite` | `lab_shutdown::mount_lab_rejected_device_write_fails_after_outside_unmount` | Caught (`left: Some(0)`) |
| `C-cutoff-exit-1` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Exit with code 1 instead of `abort()` on process cutoff | `lab_shutdown::mount_lab_mark_ends_idle_child_and_detaches`, `lab_shutdown::mount_lab_mark_ends_child_after_idle_answer_and_detaches` | Caught (`left: Some(2)`) |
| `D-delay-parent-eof` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Pause 1 s after parent pipe EOF before calling cutoff | `lab_shutdown::mount_lab_parent_death_ends_idle_child_and_releases_namespace`, `lab_shutdown::mount_lab_parent_death_ends_child_after_idle_answer_and_releases_namespace` | Caught (`child exceeded the parent-loss bound`) |
| `E-clean-exit` | `crates/ironafs-rx-lab/src/mount.rs` | Accept `Signal` instead of `DeviceEnd \| Destroy` as clean child exit | `lab::mount_lab_answers_a_fileserver_call_while_idle`, `lab_shutdown::mount_lab_clean_unmount_reaps_child_and_detaches` | Caught (`closing clean: true, writes accepted: true`) |
| `F-accept-proc-205` | `crates/ironafs-rx/src/acceptor/service.rs` | Answer procedure 205 as if it were procedure 65538 | `lab::mount_lab_answers_a_fileserver_call_while_idle` | Caught (`missing fileserver identity answer`) |
| `G-early-child-abort-250ms` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Abort the mark watcher 250 ms before the mark | `lab_shutdown::mount_lab_mark_ends_idle_child_and_detaches`, `lab_shutdown::mount_lab_mark_ends_child_after_idle_answer_and_detaches` | Caught (`exited before the mark`) |
| `H1-mark-watcher-no-cutoff` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Omit `ProcessLimit::cutoff()` after `watch_mark` returns | `cutoff::mark_cuts_off_startup_idle_calls_and_owed_replies` | Caught (`did not collect the parent between the child's and parent's marks`) |
| `H2-process-holds-namespace` | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs` | Spawn a `sleep 25` process holding the mount namespace | `lab::killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount` | Caught (`still holds mount namespace`) |
| `H3-early-child-abort-1s` | `crates/ironafs-rx-lab/src/mount/limit.rs` | Subtract 1 s from remaining time in `watch_mark` | `cutoff::mark_cuts_off_startup_idle_calls_and_owed_replies`, `lab::mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches`, `lab::sending_mark_ends_a_pending_crossing_and_detaches` | Caught (`exited `) |
| `H4a-busy-request-exits` | `crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs` | Kill the busy reader before the mark | `lab::mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches` | Caught (`request exited `) |
| `H4b-crossing-request-exits` | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs` | Kill the crossing reader before the mark | `lab::sending_mark_ends_a_pending_crossing_and_detaches` | Caught (`request exited `) |
| `H5-zombie-thread-holds-namespace` | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs` | Keep a zombie leader with a second thread holding the mount namespace | `lab::killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount` | Caught (`still holds mount namespace`) |
| `H6-lose-final-250ms` | `crates/ironafs-rx-lab/src/mount/tests/kernel/cutoff.rs` | Sleep 2 s before polling liveness so the final 250 ms gap fails | `lab_shutdown::mount_lab_mark_ends_idle_child_and_detaches` | Caught (`last live observation was `) |
| `H7-skip-parent-sigkill` | `crates/ironafs-rx-lab/src/mount/parent.rs` | Omit `child.kill()` in timed parent cutoff | `cutoff::mark_cuts_off_startup_idle_calls_and_owed_replies` | Caught (`did not settle after cutoff`) |
| `clean-unreaped-zombie` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Treat an unreaped zombie serving child as clean exit | `lab_shutdown::mount_lab_clean_unmount_reaps_child_and_detaches` | Caught (`clean parent returned with child`) |
| `401-mounted-target` | `crates/ironafs-rx-lab/src/mount/linux.rs` | Skip the `is_mounted(&target)?` check in `with_mount` | `already_mounted_target_is_refused` | Caught (`left: Other, right: AlreadyExists`) |
| `402-no-warning` | `crates/ironafs-rx-lab/src/mount/linux.rs` | Replace the unauthenticated-mode stderr warning text with an empty string | `mount_warning_is_required` | Caught (assertion on the warning line failed) |
| `403-handoff-not-a-pipe` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Skip the `is_fifo()` check on the parent lifetime pipe in `start_watchers` | `cutoff::refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Caught (`left: None, right: Some(1)`) |
| `idle-reset-reply-wrong-status` | `crates/ironafs-client/src/owner/transport.rs` | Flip `user_status` from `0` to `1` on a 28-byte idle reply | `lab::mount_lab_answers_a_fileserver_call_while_idle` | Caught (`user_status: 1` where `0` is due) |
| `S02-notice-before-pipe` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Print `"using real servers"` to stderr only when `io::pipe()` fails | `lab::lab_notice_follows_validation` | Caught (`24: unexpected lab startup notice: using real servers`) |
| `S05-missing-target-made` | `crates/ironafs-rx-lab/src/mount/linux.rs` | Create a missing target directory with `create_dir_all` instead of refusing `ENOENT` | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (the start did not fail within its bound) |
| `S08-notice-on-open-failure` | `crates/ironafs-rx-lab/src/mount/linux.rs` | Print the unauthenticated warning when `open_device()` fails | `lab::lab_notice_follows_validation` | Caught (`not authenticated`) |
| `S10-mount-failure-ignored` | `crates/ironafs-rx-lab/src/mount/linux.rs` | Discard the `ironafs_os::mount_fuse` error | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`file-target: could not identify the new mount`) |
| `S12-spawn-failure-wrong-detach` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Detach `target.parent()` instead of `target` when `command.spawn()` fails | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`recorded mount 395 is mounted at another path`) |
| `S19-port-taken-other-port` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Fall back to port `0` when binding `CALLBACK_PORT` fails | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`left: 127.0.0.1:37037, right: 127.0.0.1:7001`) |
| `S22-helper-failure-as-success` | `crates/ironafs-rx-lab/src/mount.rs` | Exit `0` instead of `1` when `watchdog.with_device` fails | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`left: Some(0), right: Some(2)`) |
| `S25-refused-start-hidden` | `crates/ironafs-rx-lab/src/mount.rs` | Map `ServeError::Setup` to exit `0` in `exit_status` | `lab_shutdown::mount_lab_watcher_failure_serves_nothing` | Caught (`left: Some(0), right: Some(2)`) |
| `V-device-dup-failure-as-success` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Exit `0` when `device.try_clone()` fails | `lab_shutdown::mount_lab_descriptor_limits_refuse_start_before_service` | Caught (`lab-device-dup-limit: startup failure must fail the run`, `left: Some(0), right: Some(2)`) |
| `V-stop-channel-failure-as-success` | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Exit `0` when `stop::channel()` fails | `lab_shutdown::mount_lab_descriptor_limits_refuse_start_before_service` | Caught (`lab-stop-channel-limit: startup failure must fail the run`, `left: Some(0), right: Some(2)`) |
| `V-root-refusal-as-success` | `crates/ironafs-rx-lab/src/mount.rs` | Skip treating `ServeError::Setup` as an error in `serve_idle` | `lab_shutdown::mount_lab_root_refusal_after_location_fails_and_detaches` | Caught (`root refusal must fail the run`, `left: Some(0), right: Some(2)`) |

### Outside F98e and F98f measurements (GitHub Actions runs `52810754360` and `52847926242`)

The outside kernel probes for F98e (`/usr/bin/umount --internal-only
--no-canonicalize --force --lazy`) and F98f (FM26 buffered zero-attribute-lifetime
control) ran on all four Linux systems (Ubuntu 24.04 x86-64, Ubuntu 24.04
Arm64, Ubuntu 26.04 x86-64 and Ubuntu 26.04 Arm64). Each system ran 5 `held`
rounds, 5 `dead` rounds, 5 `cached` rounds and 3 failing controls:

- **60 of 60 rounds passed** across all four systems. `umount2` was issued with
  flags `3` (`MNT_FORCE | MNT_DETACH`, matching #554). The held reader received
  `EIO` without bytes (both when killed while held and when the server was
  already dead), the sibling mount stayed readable (4,096 marker bytes), and
  detach completed in `216 to 235 ms`. In `cached` rounds, primed buffered
  pages remained readable through both the open descriptor and the shared
  mapping after abort, both while the server was alive and after it exited.
- **12 of 12 failing controls caught** (`control-no-force`,
  `control-detach-sibling`, `control-abort-before-prime`, exit 1 on all four
  systems).

### Real ACPI S3 suspend while serving (A.F59.8; GitHub Actions run `52864297961`)

Real host sleep while the mount serves ran in a disposable KVM guest (Ubuntu
24.04 cloud image `release-20261213`, kernel `6.8.0-155-generic`, x86-64, no
network device) on a GitHub runner, one fresh guest per case, using real ACPI
S3 via `rtcwake -m mem`. The guest ran the unchanged `ironafs-rx-mount` built
as `x86_64-unknown-linux-musl` `--release` from `913cc84c` (program files
identical to `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`) against loopback
model peers inside the guest, with the program's own 90 s mark and 120 s end
(`watch_mark_uses_boot_clock` used the model child with 14 s mark and 16 s
end). Evidence run `52864297961` at `75cfb46af081b727e2e57bed6eb3fb796f3662fd` (branch `measure-66-suspend`,
never merged) passed **11 of 11** cases as expected:

| Case | Kind | Setup and sleep | Observed result |
|---|---|---|---|
| `clock_control` | Untouched | Sleep without a mount, 6 s request | Boot minus awake grew by `7.34 s` |
| `short` | Untouched | Mount served a read, then slept `6.40 s` well before the 90 s mark | Answered an idle callback and a new read after wake; outside unmount, exit 0, detach proved before end |
| `past_mark_idle` | Untouched | Idle mount slept `95.74 s` across the 90 s mark, awake before the 120 s end (clock sample after the sleep helper completed: `6.030 s` after mark) | Child cut off, no core dump, run failed (exit 1), detach proved before end shortly after that sample (`6.030 s` after mark on boot clock); no packet at or after mark |
| `past_end_idle` | Untouched | Idle mount slept `125.95 s` across mark and 120 s end | Child cut off, run failed and reported detach was not proved before end, detach finished after wake, new client read failed without data; no packet at or after end |
| `freeze_across_mark_busy` | Untouched | One client command (`cat`) held in its first file-server call; `rtcwake -m mem` attempted across the mark | Kernel did not sleep: `"Freezing user space processes failed after 20.00x seconds (1 tasks refusing to freeze)"`, `rtcwake` `"write error"`, success counter `0`, fail counter `1` (the same refusal and write error in every attempt of runs `52852994842`, `52857165636`, `52858008605`, `52859771111` and `52862295641` too). Child and watcher stood frozen for ~20 s while both clocks ran (boot `20.08 s`, gap `0.00 s`) and the mark passed; after thaw, child cut off (`8.126 s` after mark), command failed without data (`"Transport endpoint is not connected"`), run failed, detach proved before end |
| `watch_mark_uses_boot_clock` | Untouched | Model child (14 s mark, 16 s end) with serving thread parked so only the mark watcher can end it; slept `17.96 s` across mark | Ended by `SIGABRT` `4.237 s` after mark, no core dump |
| `suspend-ends-run` | Fault (`crates/ironafs-rx-lab/src/mount/limit.rs`) | Any suspend counts as a clock fault and ends the run (`short`) | Caught (`"serving child exited during short sleep"`) |
| `parent-skip-detach-before-end-idle` | Fault (`crates/ironafs-rx-lab/src/mount/parent.rs`) | Parent skips detach while the run end has not passed (`past_mark_idle`) | Caught (`"mount still present after parent exit"`) |
| `parent-skip-detach-before-end-busy` | Fault (`crates/ironafs-rx-lab/src/mount/parent.rs`) | The same fault with a held client command (`freeze_across_mark_busy`) | Caught (`"mount still present after parent exit"`) |
| `watch-mark-awake` | Fault (`crates/ironafs-rx-lab/src/mount/limit.rs`) | Mark watcher waits on the awake clock instead of the boot clock (`watch_mark_uses_boot_clock`) | Caught (`"mark watcher did not abort child after suspend"`) |
| `parent-skip-detach-after-end` | Fault (`crates/ironafs-rx-lab/src/mount/parent.rs`) | Parent skips detach when the boot end has passed (`past_end_idle`) | Caught (`"mount still present after past-end wake"`) |

With a client command held on the mount, a real sleep is not reachable by this
path on kernel `6.8.0-155-generic`; what the client sees is a freeze of about
20 s. That freeze refusal is observed on one kernel version, not promised by
any document. What this measurement does not show: peers and client share one
guest, so F61's external cut is not shown by it; it covers one kernel and ACPI
S3 only; the target machine's own kernel is not measured; and sleep during a
held device write or a claimed reply was not measured.

Earlier measurement runs (history only; `52864297961` is the evidence here):
trials 1 to 3 (runs `52852994842`, `52857165636`, `52858008605`) shaped the
measurement. A second sleep in one guest returned at once, so each case uses a
fresh guest. In trial 3 the busy case's test passed but its record is
incomplete, because the guest's console was lost. Run `52859771111` passed the
six untouched cases and caught two faults; three more faults were
added after it. In run `52862295641` two of these stopped the client before any
sleep, so they decided nothing and were replaced.

## 5. What is not shown, and what it means for the run

### Named loss source and network observer

- **Loss source:** socket receive errors other than `WouldBlock` and
  `Interrupted`, counted once per error in `Owner::receive_at`
  (`crates/ironafs-client/src/owner/transport.rs`) through `Owner::idle_change`
  (`crates/ironafs-client/src/owner/idle.rs`). This build does **not** read the
  Linux kernel UDP drop counter (`SO_RXQ_OVFL`).
  *What this means for the run:* a break or reset dropped silently at a full
  kernel receive buffer is not reported to the owner and does not raise the
  suspect count. An in-progress request can therefore answer from server state
  just before that change. Every server-backed request started after the change
  still fetches afresh or fails.
- **Network observer:** **unavailable.** `MountLink::network_change_available`
  (`crates/ironafs-rx-lab/src/link.rs`) always returns `false`, and
  `Udp4::wait_mount` (`crates/ironafs-net/src/udp4.rs`) passes `None` as the
  fourth descriptor to `ironafs_os::poll_mount` (#97).
  *What this means for the run:* a change in the test machine's own IP address
  or routing table goes unseen by the mount. If a fileserver sends breaks to an
  old address, the mount will not count them until a request sees a gap or
  fails; the closed lab must keep the host's address and route fixed for the
  run.

### Other limits that a lab run can meet

- **Target kernel mappings and ordinary use (`first-read-only-mount.md` §5.11 point 2).**
  `first-read-only-mount.md` §5.11 point 2 states: *"Isolated tests only: on a
  machine with no ordinary user and no real data, with accounts and sessions
  that the fixture makes, and ends only after the mount is gone ... By C15,
  point 5 (Firm), a kernel whose mappings are not settled 'does not qualify'."*
  Because direct-I/O mapping settlement is not established, the kernel does not
  qualify for ordinary use, which is why only isolated tests on synthetic data
  are permitted. Mapping settlement is not a condition of an isolated lab run
  with synthetic data.
  *What this means for the run:* run only in the isolated lab on synthetic data
  with no ordinary users; end fixture sessions only after detach.
- **In-progress request, host sleep, stopped process and unread breaks (ADR
  0015, "Prerequisites"; `first-read-only-mount.md` §5.2, §5.11).** A break
  arriving after the last drain, a server sending no break (such as in-place
  volume restore), or a sleep or process stop under 1 s can leave the one
  in-progress request answering with pre-change state. If the process stops or
  the host sleeps between claim and `write`, the reply can be written late
  with no fixed bound, because neither the awake helper nor the boot watcher
  runs while stopped or asleep; sleep during a held write or a claimed reply
  was not measured. Real ACPI S3 suspend while serving is measured in section 4
  (run `52864297961`, `75cfb46af081b727e2e57bed6eb3fb796f3662fd`), with these remaining limits: peers and client
  shared one guest, so F61's external cut is not shown by that measurement; it
  tested one kernel (`6.8.0-155-generic`) and S3 only, not the target machine's
  own kernel or power-down suspend; and the ~20 s freeze refusal with a held
  read is observed on one kernel version, not promised by any document.
  *What this means for the run:* keep the test host awake, treat only requests
  begun after a server change as fresh, and rely on the external network cut
  (F61) to enforce the 120 s run limit even across host suspension.
- **Dynamic memory accounting is step a only (#662, #633).** Startup safety
  tables and workspaces are funded against `PROCESS_BYTES`, but ordinary
  request, proof, listing and reply buffers, geometrically grown tables
  (`Machine`, `Owner::links`, `MountTables`), shared-pointer control blocks,
  thread bookkeeping and completion disposal (A4) are not yet charged to the
  account.
  *What this means for the run:* the lab run does not test operation at a hard
  process memory ceiling; keep the workload shallow and synthetic.
- **Six F97g kernel rows stay model-decided (#663).** `DESTROY`, in-process
  stop latch, refused `INIT`, terminal owner stop, failed `Closing` and short
  uncertain write cannot be triggered honestly on a real Linux mount with the
  permitted fixtures and rest on model and adapter tests.
  *What this means for the run:* kernel verification on `RunMode::Lab` covers
  clean unmount, `SIGTERM`, rejected device write, mark cutoff, parent death
  and watcher startup failure; the other six exit causes rest on non-kernel
  evidence.
- **Quiet-minute test composition and lane scope (#663).** The quiet-minute
  case runs only on Ubuntu 24.04 x86-64 in CI, runs as root without the two
  timed watcher threads, and does not read `owner.suspect_count()` directly.
  *What this means for the run:* quiet-minute wake/CPU cost is measured on one
  hosted system without watcher-thread overhead; monitor host CPU and traffic
  in the lab recording.
- **F93 withdrawal uses a stand-in `Core` (#663).** The kernel withdrawal test
  proves `serve_direct` and the real nonblocking `/dev/fuse` opener, not
  `Owner` or `serve_lab`.
  *What this means for the run:* a real withdrawn `/dev/fuse` request in
  `serve_lab` is covered by composition of `serve_direct` plus model tests of
  `Owner::idle_step`, not one combined kernel case.
- **Persistent hard UDP receive errors do not pause (#66).** Per
  `seams-and-scheduling.md` §5.7a point 6, a socket returning hard errors on
  every receive counts as progress and skips the 1 ms pause.
  *What this means for the run:* a broken local UDP socket could spin until
  count exhaustion or the sending mark ends the child.
- **Empty receive crossing the 1 s boundary, clock recovery skew and local
  parent calls (#66, #661).** An empty receive that straddles the 1 s boundary
  advances the count by 1 (safe side, one extra `Stale`). A clock regression
  during a send ends the idle-service owner (fail-closed). In the timed parent,
  recovery-turn skew between awake and boot readings, intervals spanned by
  neither clock, a measuring clock stepping backwards, and plain local calls
  (`/proc/self/mountinfo`, `Command::spawn`) have no internal helper bound
  beyond the fixture's outside deadline.
  *What this means for the run:* keep the test machine's clocks steady; clock
  anomalies fail closed and end the run.
- **F98e/F98f outside probe and buffered pages (#663).** The outside probe
  measures Linux and `/usr/bin/umount --force --lazy`, not the client's own
  heap-backed reply write. Mapped-page purge and session-end retirement
  (C15 point 2, L4 point 2, C18 point 7) are not implemented.
- **Listing-kind cost, real cells and speed are not tested on this build.**
  `fs.inline_bulk_status` earns server promises for listed children (ADR 0015
  row 7 waits are unmeasured), and no real AFS server run or speed test has run
  on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`.
  *What this means for the run:* this run is the first real-server check of
  idle service, listing kinds, the timed parent and funded fixed storage; treat
  any unexpected stale reply or timing miss as a finding to record.
- **Secondary non-blocking limits.** Failure of the system's random call
  (`SystemRandom` -> `ironafs_os::fill_random` at
  `crates/ironafs-rx-lab/src/service.rs:86`) on a running Linux kernel is not
  injected (the nearest proof is `failed_uuid_draw_refuses_owner_before_start`
  with `local 384`, which fails the `Rng` seam inside `adapter::with_owner`);
  `MountRunner::stop` called directly in `CheckedAnswer`/`CheckedReplacement`
  is unreachable from `serve_direct`; a late signal inside `Device::stopping`
  after a failed local write leaves `owner.stopped()` as `Signal` while
  `DirectEnded` and exit status remain `UnacceptedWrite`/failure;
  `RLIMIT_NPROC` watcher counts share the user namespace;
  `o_nonblock_matches_target_fcntl_header` requires a C compiler (passes in
  CI's native Linux lanes). None allows stale data or a late send.

## 6. Validity

The lab binary is built from `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` itself.
This evidence applies only when the binary built for the lab matches
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` across the build inputs and all
thirteen crates compiled into `ironafs-rx-mount` on Linux. Replace
`BUILD_COMMIT` with the commit being built and require exit 0:

~~~sh
git diff --quiet 4fdb5bb98f51c451850d93d54cdfcc47b65c8969 BUILD_COMMIT -- \
  Cargo.toml Cargo.lock rust-toolchain.toml .cargo/config.toml \
  crates/ironafs-rx-lab crates/ironafs-budget crates/ironafs-client \
  crates/ironafs-clock crates/ironafs-config crates/ironafs-fuse \
  crates/ironafs-net crates/ironafs-os crates/ironafs-proto \
  crates/ironafs-rx crates/ironafs-time crates/ironafs-vfs crates/ironafs-xdr
~~~

Because this command checks whole crate directories, it also refuses later
commits (including this page's commit) that changed only tests and test
fixtures in these crates. That is stricter than needed and safe.

Build with the exact command and toolchain at the top of this page and confirm
program SHA-256
`eebe5da4b0085eb7ade53221879b54af72bf977ff5daf87abe0d848e9ed9ec5a`.
Decision: see [Review](#review).

## Review

| Reader | Revision of this page | Verdict (blocker/major/minor) |
|---|---|---|
| `codex:gpt-6.2-sol` (`xhigh`, read-only; wrote no word of this page) | `2b4dddc8` | FAIL 1/8/3, SECURITY FAIL, rows not met |
| | `4d36b96f` | FAIL 0/7/4, SECURITY FAIL, rows not met |
| | `e7b53c3d` | FAIL 0/3/1, SECURITY FAIL, rows not met |
| | `8def9bf0` | FAIL 0/1/3, SECURITY FAIL, rows not met |
| | `d27ff119` | FAIL 0/0/2, SECURITY PASS, rows met |
| | `88dbfb27` | FAIL 0/0/1, SECURITY PASS, rows met |
| | `e2cfa7f0fa7b42c70b888e77729a9cb097f3f477` | **PASS 0/0/0, SECURITY PASS, rows 1, 1a and 2 met** |
| `claude-code:claude-opus-5-6` (an extra reading; its family wrote parts of this page) | `2b4dddc8` | FAIL 0/1/2, SECURITY PASS, rows not met as recorded |
| | `4d36b96f` | PASS 0/0/4, SECURITY PASS, rows met |
| | `e7b53c3d` | PASS 0/0/1, SECURITY PASS, rows met |
| | `8def9bf0835e6e43e6661900f05f545707157ec7` | PASS 0/0/2, SECURITY PASS, rows met |

Every finding is closed. No reading found a fault in the program. The rows are
met for the build named at the top of this page, for an isolated run on
synthetic data, with the external cut (F61) armed and checked for that run and
the 120-second limit in force. The findings, their dispositions and the reviews
of the tests are in the
[review record](2026-12-30-66-lab-evidence-tests.md).

## 7. Local fault appendix

### Local plants 1 to 77 (macOS Arm64, 2026-12-30, `4fdb5bb9`)

All 77 local plants ran on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (local
run on macOS Arm64, 2026-12-30). Each plant was applied alone in an isolated
copy after a passing control run (exit 0), tested with `cargo nextest run
--offline --locked --retries 0 --no-tests fail`, and restored afterwards.
All 77 of 77 plants were caught (exit 100).

| # | Case | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 1 | H.1a | `crates/ironafs-client/src/owner/transport.rs` | Invert initiator-direction routing in `route_read` so incoming and outgoing frames swap paths | `transport::closed_admission_counts_only_valid_starts_as_no_service` | Caught (100) |
| 2 | H.2 | `crates/ironafs-client/src/owner.rs` | Skip context and wire-permit equality check when checking an outgoing connection | `exchange::null_permission_changes_apply_to_both_kinds` | Caught (100) |
| 3 | H.3a | `crates/ironafs-client/src/owner.rs` | Open callback admission on any server kind instead of fileserver connections only | `transport::closed_admission_counts_only_valid_starts_as_no_service` | Caught (100) |
| 4 | H.3b / I.6 | `crates/ironafs-client/src/owner/listing.rs` | Replace the first-root fence with the ordinary call fence, disabling the single first-contact repeat | `mount::crossings::two_volume_start_survives_first_contact` | Caught (100) |
| 5 | H.4 | `crates/ironafs-client/src/owner.rs` | Return early on `Close::ServiceLost` without recording service loss or closing admission | `owner::tests::callback_service_loss_retires_the_open_file_connection` | Caught (100) |
| 6 | H.5 | `crates/ironafs-client/src/owner/calls.rs` | Compare only the suspect count and ignore the admission period when fencing a file ticket | `owner::transport::tests::publication_fences_the_ticket_period_even_with_the_same_count_and_link` | Caught (100) |
| 7 | C.T1.Receive / H.6 | `crates/ironafs-client/src/owner/transport.rs` | Skip `before_drop` counting before classifying or dropping incoming packets | `transport::receive_counts_identity_question_near_misses` | Caught (100) |
| 8 | H.3a | `crates/ironafs-client/src/owner/transport.rs` | Bypass the closed-admission guard in `route_read` so incoming packets pass while admission is closed | `transport::closed_admission_counts_only_valid_starts_as_no_service` | Caught (100) |
| 9 | H.4 | `crates/ironafs-client/src/owner.rs` | Raise `CLOSE_BOUND` from 50 ms to 60 s so overdue closing does not veto location work | `exchange::late_closing_vetoes_location_even_after_policy_recovers` | Caught (100) |
| 10 | B.F97c / B.F97d | `crates/ironafs-client/src/mount.rs` | Ignore `self.stopped()` in `check_idle` before claiming a held reply | `mount::tests::f97d_stop_after_passed_check_discards_the_reservation_without_end` | Caught (100) |
| 11 | D.A33.4 / D.A33.9 | `crates/ironafs-rx/src/acceptor.rs` | Skip local-endpoint equality check on `EmptyReceive` evidence during idle `prepare` | `acceptor_idle::idle_guard_rejects_evidence_from_another_local_endpoint` | Caught (100) |
| 12 | D.A33.1 / D.A33.2 | `crates/ironafs-client/src/owner/transport.rs` | Withhold the eligible idle link from `Acceptor::prepare` so idle replies are never prepared | `idle::a33_idle_answers_after_completion_and_retires_the_watermark_with_the_link` | Caught (100) |
| 13 | B.F96a / F.5 | `crates/ironafs-client/src/owner/idle.rs` | Remove `OwnerStop::Rebind` from the terminal-stop classification | `idle::f97_stop_latch_precedes_wait_failure_and_terminal_rebind_beats_both` | Caught (100) |
| 14 | C.T1.Receive / H.6 | `crates/ironafs-client/src/owner/transport.rs` | Clear the high-flag bits (`0xf0`) from `SUSPECT_DATA_FLAGS` so high-flag acceptor DATA goes uncounted | `transport::receive_counts_data_with_initiator_or_high_flags` | Caught (100) |
| 15 | C.T1.Loss / E.Q28.6 | `crates/ironafs-client/src/owner/transport.rs` | Omit `idle_change()` when `receive_at` observes a socket receive error | `idle::loss_is_separate_from_failure_of_the_receive_return_sample` | Caught (100) |
| 16 | C.T1.Time / C.T2.ClockGap | `crates/ironafs-client/src/owner/idle.rs` | Widen the 1 s socket-gap threshold in `Idle::gap` to 10 s | `idle::boot_doubt_clears_evidence_and_restarts_the_reference` | Caught (100) |
| 17 | C.T1.Change / C.T2.Change | `crates/ironafs-client/src/owner/idle.rs` | Skip counting the first stop cause in the idle owner | `idle::change_and_time_count_each_event_once_even_between_periods` | Caught (100) |
| 18 | C.T2.ClockGap | `crates/ironafs-client/src/owner/transport.rs` | Suppress returning `NotSentCause::SocketGap` when first DATA lacks fresh empty-receive evidence | `idle::clock_gap_dates_empty_before_receive_and_rechecks_each_first_guard` | Caught (100) |
| 19 | C.T2.ClockGap | `crates/ironafs-client/src/owner/calls.rs` | Skip the fresh empty-receive check at claim for requests holding fileserver tickets | `owner::transport::tests::f92_claim_requires_fresh_empty_even_with_uncrossed_count` | Caught (100) |
| 20 | D.A33.8 | `crates/ironafs-rx/src/acceptor.rs` | Use `AwakeDeadline` instead of `BootDeadline` for idle reply 60 s expiry | `acceptor_idle::idle_guard_expires_at_boot_deadline_across_suspend` | Caught (100) |
| 21 | A.F57.7 / D.A33.11 | `crates/ironafs-rx/src/acceptor.rs` | Stamp rolling reply quotas at prepare time instead of `at.max(prepared.attempt.at)` | `owner::transport::tests::send_limit::idle_reply_quotas_start_at_the_socket_attempt` | Caught (100) |
| 22 | B.F94.1 | `crates/ironafs-client/src/owner/idle_wait.rs` | Return `IdleStep::ReadDevice` instead of failing on an unsupported mount-wait transport | `idle_wait::f94_unsupported_refuses_before_device_receive` | Caught (100) |
| 23 | B.F96b / F.2 | `crates/ironafs-client/src/owner/idle_wait.rs` | Sample the clock before checking `PauseOutcome::ClockFailed` so the lab mark outranks pause clock failure | `idle_wait::f96b_pause_clock_fault_outranks_the_lab_mark` | Caught (100) |
| 24 | I.4 | `crates/ironafs-client/src/owner/listing.rs` | Disable reuse of an existing open connection in the listing owner | `mount::model::connections_are_kept` | Caught (100) |
| 25 | I.5 | `crates/ironafs-client/src/owner/kinds.rs` | Treat the first kind-call silence as a second silence and immediately set the skip memo | `mount::adapter::tests::f76_f80_f87_nested_model_pages_measure_calls_and_recover_after_one_silence` | Caught (100) |
| 26 | I.5 | `crates/ironafs-client/src/owner/kinds.rs` | Restrict unsent local kind-call handling to `NotSentCause::Closed`, mishandling `SocketGap` | `owner::kinds::tests::socket_gap_ends_kind_work_without_a_record_or_retirement` | Caught (100) |
| 27 | I.6 | `crates/ironafs-client/src/owner/calls.rs` | Retire the connection on matched aborts as well as transport failures | `listing::reuse::an_on_time_abort_or_reply_keeps_its_connection_after_a_late_verdict` | Caught (100) |
| 28 | I.6 | `crates/ironafs-client/src/owner/calls.rs` | Ignore `bad_discard` so a malformed crossed first-root reply is repeated | `mount::crossings::two_volume_start_does_not_repeat_a_malformed_crossed_root` | Caught (100) |
| 29 | I.6 | `crates/ironafs-client/src/mount.rs` | Return after `tables.end_request()` before settling deferred file-connection retirement | `mount::crossings::forgetting_a_refused_crossing_retires_its_file_connection` | Caught (100) |
| 30 | B.F96a / F.1 | `crates/ironafs-client/src/owner.rs` | Omit delivering `clock_fault` to the Rx acceptor on an owner clock fault | `owner::transport::tests::f96a_clock_fault_ends_both_rx_roles_before_closing` | Caught (100) |
| 31 | B.F96a / F.1 | `crates/ironafs-fuse/src/driver/direct.rs` | Write owed replies even when the stop cause is terminal | `driver::direct::tests::f96a_terminal_stop_and_terminal_escalation_discard_a_held_reply` | Caught (100) |
| 32 | I.5 | `crates/ironafs-client/src/owner/kinds.rs` | Skip the pre-batch ticket drain before issuing a listing-kind call | `owner::kinds::tests::f84_f90_child_packet_in_last_drain_crosses_the_page_ticket` | Caught (100) |
| 33 | C.T1.Receive / H.6 | `crates/ironafs-client/src/owner/transport.rs` | Exempt any nonempty initiator body instead of only the exact `IDENTITY_QUESTION` | `mount::verdicts::server_repeat_only_refuses` | Caught (100) |
| 34 | A.F58.1 / C.T2.Flood | `crates/ironafs-client/src/owner/calls.rs` | Double `DRAIN_LIMIT` from 1,024 to 2,048 receives | `mount::verdicts::drains_are_bounded` | Caught (100) |
| 35 | C.T2.ClockGap / I.6 | `crates/ironafs-client/src/owner/calls.rs` | Convert `NotSentCause::SocketGap` into `NoReplyCause::Closed` on a startup repeat | `owner::calls::tests::socket_gap_stays_unsent_on_a_startup_repeat` | Caught (100) |
| 36 | A.F58.2 / A.F58.3 | `crates/ironafs-client/src/owner/listing.rs` | Skip the pre-request idle drain before starting a mount request | `mount::idle::limited_mount_discards_matching_idle_file_data_on_the_kept_connection` | Caught (100) |
| 37 | I.7 | `crates/ironafs-client/src/owner/calls.rs` | Lower `SOCKET_WAIT_MARGIN` from 10 ms to 0 ms so `poll_read` runs near due timers | `owner::calls::tests::wait_read::step2_and_step3_saved_only_near_due_blocks_socket_wait` | Caught (100) |
| 38 | A.F57.3 / A.F57.8 / F.6 | `crates/ironafs-client/src/owner/send_limit.rs` | Ignore boot-doubt changes in the send-limit clock guard | `owner::transport::tests::send_limit::lab_boot_regression_and_doubt_each_require_cutoff` | Caught (100) |
| 39 | A.F57.7 / D.A33.3b / D.A33.9 | `crates/ironafs-client/src/owner/transport.rs` | Skip deadline and freshness recheck at the checked socket's newer sample for an idle answer | `owner::transport::tests::send_limit::idle_answer_refuses_at_the_checked_sockets_newer_sample` | Caught (100) |
| 40 | A.F57.3 / A.F57.4 / A.F57.8 | `crates/ironafs-net/src/udp4.rs` | Drop the post-attempt clock sample in `Udp4::send_checked` | `udp4::tests::a_checked_send_samples_around_one_attempt_even_on_interruption` | Caught (100) |
| 41 | B.F97f.1 / G.E01 | `crates/ironafs-rx-lab/src/mount.rs` | Count `StopCause::Signal` alongside `DeviceEnd` and `Destroy` as a clean child exit | `mount::tests::f97f_child_success_requires_a_clean_device_end_and_accepted_writes` | Caught (100) |
| 42 | B.F97b / G.E01 | `crates/ironafs-rx-lab/src/mount/helper.rs` | Return from `GuardedDevice::stopping` without re-arming the awake helper | `mount::tests::f97b_helper_rests_then_bounds_held_idle_closing` | Caught (100) |
| 43 | B.F97a / B.F97c / B.F97d | `crates/ironafs-client/src/mount.rs` | Omit calling `close_mount_transport` during `MountRunner::stop` | `mount::adapter::tests::f97c_f97d_stop_checks_time_after_close_and_closes_once` | Caught (100) |
| 44 | B.F96b / I.8 | `crates/ironafs-clock/src/driver.rs` | Return `Waited::Signalled` before sampling all three clocks in `Driver::wait` | `driver::tests::boot_wait_detects_awake_failure_before_accepting_a_signal` | Caught (100) |
| 45 | I.8 | `crates/ironafs-fuse/src/reply.rs` | Convert negative pre-1970 timestamps via `unsigned_abs` instead of returning `NegativeTimestamp` | `driver::direct::tests::negative_lookup_and_getattr_refuse_with_eio_and_keep_serving` | Caught (100) |
| 46 | I.4 | `crates/ironafs-rx/src/machine.rs` | Allow one extra connection identity past `IDENTITIES` (4,096) | `machine::lifecycle::identity_bound_counts_closed_pairs_before_drawing` | Caught (100) |
| 47 | B.F98b / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Clamp remaining boot time to at least one poll step so cutoff detach can step past boot end | `mount::parent::tests::cutoff::f98b_hung_force_command_stops_at_each_bound_and_names_unreaped` | Caught (100) |
| 48 | B.F98c / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Clamp remaining awake detach budget to at least one poll step | `mount::parent::tests::ordinary_detach::f98c_ordinary_umount_timeout_fails_and_names_unreaped_even_if_lazy_succeeds` | Caught (100) |
| 49 | B.F98c / G.E02 | `crates/ironafs-rx-lab/src/mount/limit.rs` | Map `RunVerdict::Failed` to `ExitCode::SUCCESS` | `mount::limit::tests::final_diagnostics_ignore_sink_failure_and_preserve_exit_status` | Caught (100) |
| 50 | I.9 | `crates/ironafs-fuse/src/session.rs` | Skip duplicate-pending-ID rejection for `BATCH_FORGET` (opcode 41) | `session::tests::a_no_reply_request_with_a_pending_id_is_refused` | Caught (100) |
| 51 | I.10 | `crates/ironafs-budget/src/lib.rs` | Skip charging allocator excess capacity in `Account::allocate` | `tests::fixed_capacity_is_charged_before_allocation_and_excess_is_refused` | Caught (100) |
| 52 | G.S24 / I.10 | `crates/ironafs-fuse/src/driver/direct.rs` | Reserve zero entries instead of `MAX_HANDLES` when funding `DirectStorage` | `driver::direct::tests::startup_refuses_each_driver_reservation_and_returns_prior_charges` | Caught (100) |
| 53 | G.S24 / I.10 | `crates/ironafs-client/src/owner.rs` | Allow `Owner::with_safety` on an already-stopped owner | `owner::tests::safety_funding_refuses_used_closed_and_stopped_owners` | Caught (100) |
| 54 | G.S24 / I.10 | `crates/ironafs-client/src/owner/idle.rs` | Allow `with_idle_service` to replace callback storage after safety funding | `owner::tests::funded_owner_refuses_to_replace_its_callback_storage` | Caught (100) |
| 55 | G.S21 / I.10 | `crates/ironafs-rx-lab/src/mount/helper.rs` | Reserve zero slots instead of 1 for `WatchdogStorage` shared state | `mount::helper::tests::watchdog_refuses_startup_without_room_for_shared_state` | Caught (100) |
| 56 | G.S21 / I.10 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Charge only `size_of::<StopWatch>()` and omit `Arc` counts and alignment padding | `mount::stop::tests::stop_watch_charge_includes_counts_and_padding` | Caught (100) |
| 57 | G.S24 / I.10 | `crates/ironafs-rx/src/machine.rs` | Allow a second `Machine::with_safety` installation | `machine::tests::machine_refuses_second_safety_installation` | Caught (100) |
| 58 | G.S24 / I.10 | `crates/ironafs-rx/src/acceptor.rs` | Allow a second `Acceptor::with_safety` installation | `acceptor::acceptor_refuses_second_safety_installation` | Caught (100) |
| 59 | I.10 | `crates/ironafs-fuse/src/session.rs` | Stop reserving the 4,096th pending FUSE slot for serial terminal and malformed replies | `driver::direct::tests::direct_ingress_keeps_a_token_for_release` | Caught (100) |
| 60 | I.10 | `crates/ironafs-fuse/src/reply.rs` | Bypass the startup 16-byte terminal reply workspace when writing terminal replies | `driver::direct::tests::direct_loop_writes_terminal_success_and_refusal_from_the_startup_workspace` | Caught (100) |
| 61 | I.10 | `crates/ironafs-rx/src/machine.rs` | Report `OpenError::Bound` instead of `OpenError::Allocation` when map reservation fails | `machine::tests::each_open_reservation_can_fail_without_spending_an_identity` | Caught (100) |
| 62 | I.10 | `crates/ironafs-client/src/owner.rs` | Skip `identities_spent()` before growing `Owner::links` | `owner::listing::tests::prepared::last_identity_opens_and_the_next_open_reports_exhaustion` | Caught (100) |
| 63 | G.E01 / I.10 | `crates/ironafs-rx-lab/src/mount/helper.rs` | Skip exiting 125 when signalling a gone watchdog helper | `mount::helper::tests::signalling_a_gone_helper_exits_with_125` | Caught (100) |
| 64 | B.F98b / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Skip calling `child.kill()` on timed-parent cutoff | `mount::parent::tests::cutoff::f98b_unreapable_child_at_mark_requests_kill_before_forced_detach_without_waiting` | Caught (100) |
| 65 | B.F98b / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Accept a cutoff mount-table detach proof finished after the boot end limit | `mount::parent::tests::cutoff_budget::f98b_cutoff_mount_table_proof_finishing_after_end_is_late` | Caught (100) |
| 66 | B.F98c / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Ignore `timed_out` on confirmed ordinary detach so an untimed run passes after timeout | `mount::parent::tests::ordinary_detach::models_without_times_fail_after_ordinary_detach_times_out_and_lazy_succeeds` | Caught (100) |
| 67 | B.F98c / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Treat child exit as always observed before the sending mark | `mount::parent::tests::process::f98c_late_exit_and_early_helper_failure_fail_despite_timely_detach` | Caught (100) |
| 68 | B.F98d | `crates/ironafs-rx-lab/src/mount/parent.rs` | Ignore a recorded mount ID that moved to another path in `/proc/self/mountinfo` | `mount::parent::tests::mount_table::f98d_moved_mount_id_refuses_detach_and_names_path` | Caught (100) |
| 69 | B.F98d | `crates/ironafs-rx-lab/src/mount/parent.rs` | Ignore a child mount whose `parent_id` equals the recorded mount ID | `mount::parent::tests::mount_table::f98d_child_mount_below_recorded_id_refuses_detach` | Caught (100) |
| 70 | B.F98d | `crates/ironafs-rx-lab/src/mount/parent.rs` | Accept a replaced or stacked mount at the target path as a match | `mount::parent::tests::mount_table::f98d_replaced_mount_id_refuses_detach` | Caught (100) |
| 71 | B.F98d / G.S11 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Suppress writing unconfirmed-detach diagnostics when post-mount identification fails | `mount::parent::tests::mount_table::post_mount_identify_failure_names_target_and_reports_unconfirmed` | Caught (100) |
| 72 | G.S07 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Shift `SIGCHLD_BIT` by 17 instead of `17 - 1` when checking `SigIgn:` | `mount::parent::tests::process::sigchld_disposition_check_accepts_only_unignored_valid_mask` | Caught (100) |
| 73 | A.F59.8 / B.F98b | `crates/ironafs-rx-lab/src/mount/parent.rs` | Keep the lab-end cap active on boot doubt instead of dropping it | `mount::parent::tests::cutoff::f98b_boot_doubt_drops_lab_cap_and_keeps_awake_bound` | Caught (100) |
| 74 | B.F98c / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Drop `.max(elapsed)` so a late boot mark can shrink elapsed time measured by the awake clock | `mount::parent::tests::ordinary_detach::f98c_late_boot_mark_adopts_larger_elapsed_measured_by_awake` | Caught (100) |
| 75 | B.F98c / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Drop boot-clock fallback when the awake clock regresses during a slow poll | `mount::parent::tests::ordinary_detach::f98c_regressed_awake_falls_back_to_boot_on_slow_poll` | Caught (100) |
| 76 | B.F98c / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Ignore awake clock doubt during untimed model-mount wait | `mount::parent::tests::ordinary_detach::models_without_times_fail_on_a_clock_error_or_awake_doubt_during_wait` | Caught (100) |
| 77 | B.F98b / G.E02 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Skip the single nonblocking `final_look` after a failed sample or wait at cutoff trigger | `mount::parent::tests::cutoff::f98b_failed_sample_or_wait_at_trigger_kills_starts_force_checks_once_and_reports` | Caught (100) |

### Local plants 101 to 121 (macOS Arm64, 2026-12-30, `4fdb5bb9`)

These 21 plants ran on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (local run
on macOS Arm64, 2026-12-30). All 21 of 21 were caught (exit 100), with `101`
and `116` using the corrected target tests/faults listed below.

| # | Case | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 101 | E.Q28.2–E.Q28.5 | `crates/ironafs-test-support/src/mount_journal/check.rs` | Clear all unreported losses on a single report instead of removing only the reported version | `idle::check::tests::checker_keeps_other_losses_after_one_is_reported` | Caught (100) |
| 102 | E.Q28.1–E.Q28.4 | `crates/ironafs-sim/tests/it/idle/owner.rs` | Omit counting a receive error in the finite idle model | `idle::cases::packets::loss_q28_report_or_mark_lost_and_fetch_afresh` | Caught (100) |
| 103 | B.F97f.2 / I.2 | `crates/ironafs-os/src/poll_mount.rs` | Allow nonzero events in the excluded fourth slot when `active == 3` | `poll_mount::tests::impossible_slots_and_unknown_bits_are_refused` | Caught (100) |
| 104 | I.2 | `crates/ironafs-net/src/udp4.rs` | Swap the `device` and `udp` descriptor roles in `wait_mount_with` | `udp4::tests::wait_mount_forwards_three_roles_in_order_without_network_change` | Caught (100) |
| 105 | G.S23 / I.2 | `crates/ironafs-rx-lab/src/mount/nonblocking.rs` | Invert the `O_NONBLOCK` bit check in `fdinfo_has_nonblocking` | `mount::nonblocking::tests::fdinfo_parser_reads_octal_flags_and_rejects_malformed_or_zero_flag` | Caught (100) |
| 106 | I.2 | `crates/ironafs-rx-lab/src/mount/nonblocking.rs` | Drop the `!defined(__DEFINED_ssize_t)` musl check from the C11 header-proof generator | `mount::nonblocking::tests::c11_proof_source_embeds_target_identity_and_o_nonblock_checks` | Caught (100) |
| 107 | G.S23 / I.2 | `crates/ironafs-rx-lab/src/link.rs` | Accept `Ok(false)` in `require_nonblocking_device` instead of refusing a blocking device | `link::tests::require_nonblocking_device_accepts_set_and_rejects_clear_or_unreadable` | Caught (100) |
| 108 | I.2 | `crates/ironafs-rx-lab/src/link.rs` | Map quiet `MountPoll::TimedOut` to `WaitMount::Interrupted` | `link::tests::map_mount_poll_translates_quiet_timeout_ready_and_interrupted` | Caught (100) |
| 109 | I.3 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Acquire the `wakers` mutex before latching `StopWatch::fire` | `mount::stop::tests::stop_watch_latches_before_collecting_wakers` | Caught (100) |
| 110 | I.3 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Stop after waking the first registered waker in `StopWatch::fire` | `mount::stop::tests::stop_watch_latches_wakes_registered_wakers_once_and_enforces_bound` | Caught (100) |
| 111 | I.3 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Drop the removed waker while still holding the `StopWatch` mutex in `deregister` | `mount::stop::tests::deregister_and_full_register_drop_wakers_after_releasing_mutex` | Caught (100) |
| 112 | I.3 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Skip the wake-byte fallback in `WakeByteGuard::drop` when a waker unwinds | `mount::stop::tests::stop_close_and_drop_still_attempt_wake_byte_when_a_waker_unwinds` | Caught (100) |
| 113 | I.3 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Classify `WouldBlock` in `write_one_byte` as `StopWrite::Closed` instead of `Coalesced` | `mount::stop::tests::full_buffer_coalesces_without_closing_writer` | Caught (100) |
| 114 | A.F57.1 / A.F57.9 | `crates/ironafs-client/src/owner/transport.rs` | Bypass `check_lab_send` in `Owner::send_once` (A12) | `owner::transport::tests::send_limit::lab_owner_refuses_wrong_role_address_and_port_before_the_transport` | Caught (100) |
| 115 | A.F57.2 | `crates/ironafs-net/src/udp4.rs` | Match only the peer IP address and ignore port in `checked_send` (A13) | `udp4::tests::a_checked_send_refuses_wrong_address_wrong_port_and_late_time` | Caught (100) |
| 116 | B.F97a / B.F97h / D.A33.7 / H.4 | `crates/ironafs-client/src/owner.rs` | Return early on `Close::Shutdown` without closing admission or retiring links (`shutdown-ignored`) | `owner::tests::f97h_stale_evidence_direct_shutdown_purges_queued_ack_and_callback` | Caught (100) |
| 117 | B.F97h | `crates/ironafs-fuse/src/driver/direct.rs` | Submit the `DESTROY` reply before stopping the core and closing the socket (`destroy-before-close`) | `mount::adapter::tests::sockets::f97h_destroy_closes_the_socket_before_the_device_reply` | Caught (100) |
| 118 | B.F97h | `crates/ironafs-client/src/owner/transport.rs` | Withhold the idle link from `Callbacks::Idle::read` so incoming callbacks are refused before queueing (`callback-refused-before-queue`) | `mount::adapter::tests::sockets::f97h_fresh_evidence_sends_the_callback_held_before_destroy` | Caught (100) |
| 119 | B.F97d | `crates/ironafs-client/src/mount.rs` | Skip `owner.request_stop_resolved(cause)` in `MountRunner::stop` (`stop-latch`) | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100) |
| 120 | B.F97d | `crates/ironafs-client/src/mount.rs` | Skip `tables.release` in `MountRunner::release` (`release`) | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100) |
| 121 | B.F97d | `crates/ironafs-client/src/mount.rs` | Skip `tables.forget` in `MountRunner::forget` (`forget`) | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100) |

### Linux container plants 201 to 210 (Linux Arm64 container without a network, 2026-12-30, `4fdb5bb9`)

These 10 Linux-only plants ran on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`
in a Linux Arm64 container without a network (2026-12-30). All 10 of 10 were
caught (`209` in the compiling form listed below).

| # | Case | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 201 | I.2 | `crates/ironafs-os/src/linux_poll_mount.rs` | Allow a 0 ms timeout in `poll_fds` | `linux_poll_mount::tests::kernel::native_wrapper_refuses_out_of_range_intervals` | Caught |
| 202 | I.2 | `crates/ironafs-os/src/linux_poll_mount.rs` | Poll the device descriptor in the stop slot of `poll_fds` | `linux_poll_mount::tests::kernel::closed_stop_reports_hangup` | Caught |
| 203 | I.2 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Clear `O_NONBLOCK` in `open_nonblocking_rw` | `mount::linux::tests::nonblocking_opener_sets_flag_returns_would_block_and_keeps_mode_across_aliases` | Caught |
| 204 | G.S23 / I.2 | `crates/ironafs-rx-lab/src/link.rs` | Discard the `require_nonblocking_device` error in `MountLink::new` | `link::mount_link_new_rejects_blocking_device_and_accepts_nonblocking_alias` | Caught |
| 205 | G.S04 / G.S14 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Refuse `ChildIds` only when both UID and GID are zero instead of either | `mount::linux::tests::zero_uid_or_gid_is_refused` | Caught |
| 206 | G.S14 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Accept any present capability field in `check_child_status` without requiring zero (K29) | `mount::linux::tests::child_status_refuses_any_retained_privilege` | Caught |
| 207 | G.S03 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Disable the `/proc/self/ns/mnt` outer-namespace equality check in `check_namespace` (K11) | `lab::mount_lab_refuses_outer_namespace_before_announcing_servers` | Caught |
| 208 | G.S03 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Always report `has_optional_fields: false` when parsing `/proc/self/mountinfo` | `mount::linux::tests::mountinfo_preserves_escaped_paths_and_detects_propagation` | Caught |
| 209 | G.S09 | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Invoke `notice()` before `with_mount` so server endpoints print before namespace validation | `lab::mount_lab_refuses_outer_namespace_before_announcing_servers` | Caught |
| 210 | B.F98d | `crates/ironafs-rx-lab/src/mount/parent.rs` | Match only `entry.id == mount_id` in `inspect_mount_table`, ignoring `fuse` type and `ironafs` source | `mount::linux::tests::detach_requires_the_recorded_id_type_and_source` | Caught |

### Local plants 301 to 343 (macOS Arm64, 2026-12-30, `4fdb5bb9`)

All 43 plants ran on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (local run on
macOS Arm64, 2026-12-30) and all 43 of 43 were caught (exit 100), with `303`,
`308`, `324`, `342` and `343` using the corrected target tests/faults below.

| # | Case | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 301 | A.F56.5 | `crates/ironafs-client/src/owner/calls.rs` | Use `ClockKind::Awake` instead of `ClockKind::Boot` in `clock_wait` even under `SendLimit` | `owner::transport::tests::send_limit::lab_poll_wait_ends_at_the_boot_mark_across_suspend` | Caught (100) |
| 302 | A.F57.3 | `crates/ironafs-net/src/udp4.rs` | Skip the pre-attempt `time()` cutoff check in `checked_send` | `udp4::tests::a_checked_send_refuses_wrong_address_wrong_port_and_late_time` | Caught (100) |
| 303 | A.F57.4 | `crates/ironafs-client/src/owner/transport.rs` | Set `call.handed = true` in `outgoing_attempt` only on `Io::Accepted(())`, not on `Io::Error` | `owner::transport::tests::send_limit::lab_refusal_after_an_indeterminate_send_preserves_possible_handoff` | Caught (100) |
| 304 | A.F57.5 | `crates/ironafs-client/src/owner/transport.rs` | Skip the single OS-error same-hold repeat in `attempt` | `owner::transport::tests::send_limit::pace_ack_drops_on_would_block_and_retries_once_on_os_error` | Caught (100) |
| 305 | A.F57.6 | `crates/ironafs-client/src/owner/calls.rs` | Skip `drain_sends(&[])` in `take_with` before deciding a crossed-read retry | `owner::transport::tests::send_limit::lab_refused_final_ack_ends_a_crossed_read_without_retrying` | Caught (100) |
| 306 | A.F57.7 | `crates/ironafs-client/src/owner/transport.rs` | Skip `acceptor.sent(...)` when `cutoff.is_some()` in `finish_answer_attempt` | `owner::transport::tests::send_limit::lab_attempted_answer_is_accounted_before_cutoff` | Caught (100) |
| 307 | A.F57.10 | `crates/ironafs-rx/src/machine.rs` | Allow one extra ACK past `READ_BATCH + IDENTITIES` (4,160) in `queue_ack` | `machine::tests::full_ack_queue_ends_the_call_instead_of_growing` | Caught (100) |
| 308 | A.F58.3 | `crates/ironafs-client/src/owner/transport.rs` | Omit `drained.is_some() && self.idle.is_none()` from `discard` in `receive_at` | `fences::publication_drain_counts_hints_and_pre_lookup_drops_without_routing` | Caught (100) |
| 309 | B.F94.2 | `crates/ironafs-client/src/owner/idle_wait.rs` | Return `IdleStep::ReadDevice` instead of `TurnAgain` on `WaitMount::TimedOut` | `idle_wait::f94_quiet_minute_requests_at_most_250_ms_and_checks_udp` | Caught (100) |
| 310 | B.F94.2 | `crates/ironafs-client/src/owner/idle_wait.rs` | Return `IdleStep::ReadDevice` on `udp.readable` even without device readiness | `idle_wait::f94_owner_turn_precedes_device_check_and_udp_only_serves_callbacks` | Caught (100) |
| 311 | B.F95 | `crates/ironafs-rx/src/machine.rs` | Rebuild `call.deadline` from the post-send stamp when a request is accepted after retry | `idle::f95_blocked_first_data_keeps_the_original_deadline` | Caught (100) |
| 312 | B.F96b | `crates/ironafs-client/src/owner/idle_wait.rs` | Map `Waited::ClockFailed` in `short_pause` to `PauseOutcome::Turn` instead of `ClockFailed` | `idle_wait::f96b_pause_doubt_rise_alone_is_terminal_even_with_a_good_return_sample` | Caught (100) |
| 313 | B.F97c | `crates/ironafs-fuse/src/driver/direct.rs` | Write the staged reply instead of replacing it with the stop error in `finish_stop` | `driver::direct::tests::f97c_unclaimed_reply_is_replaced_after_closing` | Caught (100) |
| 314 | B.F97c | `crates/ironafs-fuse/src/driver/direct.rs` | Answer a received `RELEASE` with `EINTR` instead of finishing `self.release(...)` on ordinary stop | `driver::direct::tests::f97c_received_release_and_forget_finish_on_ordinary_stop` | Caught (100) |
| 315 | B.F97e | `crates/ironafs-fuse/src/driver.rs` | Retry `device.send(bytes)` once after a short write in `write_reply` | `driver::direct::tests::f97e_owed_write_is_attempted_once_after_closing` | Caught (100) |
| 316 | B.F97f.2 | `crates/ironafs-client/src/owner/idle_wait.rs` | Ignore `device.invalid` in `idle_step` | `idle_wait::f97f_device_error_and_hangup_are_hints_and_invalidity_fails` | Caught (100) |
| 317 | B.F98a.model | `crates/ironafs-fuse/src/driver/direct.rs` | Recheck `core.stopped()` before writing an already-claimed reply in `submit_answer` | `driver::direct::tests::f98a_claimed_reply_is_written_and_settled_before_stop` | Caught (100) |
| 318 | C.T1.Time | `crates/ironafs-client/src/owner/idle.rs` | Skip `advance(count)` when `changed` (episodes or boot doubt) is true in `Idle::observe` | `idle::change_episode_and_boot_doubt_at_one_sample_count_once` | Caught (100) |
| 319 | C.T1.Change / C.T2.Change | `crates/ironafs-client/src/owner/listing.rs` | Skip `idle_change()` on one-volume incarnation mismatch | `mount::location::change_counts_known_handle_differences_once_before_site_refusal` | Caught (100) |
| 320 | C.T1.Change / C.T2.Change | `crates/ironafs-client/src/owner/listing/crossing.rs` | Omit `idle_change()` on two-volume crossing incarnation mismatch | `mount::crossings::reached_entry_difference_finishes_only_that_open_and_its_cookies` | Caught (100) |
| 321 | C.T1.Change / C.T2.Change | `crates/ironafs-client/src/owner/idle.rs` | Skip `idle_change()` inside `Owner::network_changed` | `idle::change_and_time_count_each_event_once_even_between_periods` | Caught (100) |
| 322 | C.T1.Change / C.T2.Change | `crates/ironafs-client/src/owner.rs` | Omit `idle_change()` inside `Owner::enter_closing` | `idle::change_and_time_count_each_event_once_even_between_periods` | Caught (100) |
| 323 | C.T2.TwoResets | `crates/ironafs-client/src/owner/idle.rs` | Stop advancing `self.count` once `self.count > 0` (count only the first reset) | `idle::in_flight_first_ticket_survives_post_sample_and_two_resets` | Caught (100) |
| 324 | C.T2.InFlight | `crates/ironafs-client/src/owner/transport.rs` | Build the ticket after `attempt()` and the post-send sample instead of keeping the pre-attempt ticket | `idle::in_flight_socket_error_repeat_keeps_the_hand_off_and_its_ticket` | Caught (100) |
| 325 | C.T2.HarmlessControl | `crates/ironafs-client/src/owner/transport.rs` | Count ACK and ABORT packets in `raises_first_read_count` | `mount::verdicts::final_read_drain_fences_breaks_and_resets_and_allows_harmless_packets` | Caught (100) |
| 326 | C.T2.ClockGap | `crates/ironafs-client/src/owner/idle.rs` | Date `self.empty` with `post` instead of `pre` in `record_empty_receive` | `idle::clock_gap_dates_empty_before_receive_and_rechecks_each_first_guard` | Caught (100) |
| 327 | C.T2.BlockedFirstSend | `crates/ironafs-client/src/owner/transport.rs` | Stop reading in `mount_turn` whenever `self.unsent()` is true | `idle::blocked_first_send_reads_and_answers_between_retries` | Caught (100) |
| 328 | C.T2.BootDoubt | `crates/ironafs-client/src/owner/idle.rs` | Skip clearing `self.empty` and restarting the reference on `boot_doubt` | `idle::boot_doubt_clears_evidence_and_restarts_the_reference` | Caught (100) |
| 329 | C.T2.ReadGate | `crates/ironafs-client/src/owner/transport.rs` | Skip `drain_sends` in `start_batch` | `idle::read_gate_ack_batches_precede_completion_without_waiting_for_empty` | Caught (100) |
| 330 | D.A33.3a | `crates/ironafs-rx/src/acceptor.rs` | Skip dropping slots in `Acceptor::connection_retired` | `acceptor_idle::idle_retirement_period_and_generation_purge_queued_and_committed_state` | Caught (100) |
| 331 | D.A33.5 | `crates/ironafs-rx/src/acceptor.rs` | Accept `accepted == None` in `request_accepted` so unaccepted connections authorize replies | `acceptor_idle::idle_start_requires_actual_acceptance_at_the_exact_endpoint` | Caught (100) |
| 332 | D.A33.6 | `crates/ironafs-client/src/owner/transport.rs` | Ignore `self.deferred_file_retirement` in `idle_connection` | `owner::transport::tests::deferred_retirement_refuses_a_new_idle_callback` | Caught (100) |
| 333 | D.A33.10 | `crates/ironafs-rx/src/acceptor.rs` | Leave the live slot queued when `sent(..., accepted = false, ...)` reports a full socket | `acceptor_idle::idle_full_socket_spends_number_and_quota_without_retry` | Caught (100) |
| 334 | D.A33.12 | `crates/ironafs-rx/src/acceptor/rates.rs` | Raise the per-address byte cap from 552 to 553 octets | `acceptor::peer_byte_budget_refuses_before_packet_count_is_full` | Caught (100) |
| 335 | D.A33.12 | `crates/ironafs-rx/src/acceptor/rates.rs` | Raise the per-address packet cap from 4 to 5 packets | `acceptor::per_address_packet_quota_is_independent_of_byte_quota` | Caught (100) |
| 336 | D.A33.12 | `crates/ironafs-rx/src/acceptor/rates.rs` | Bypass the per-address 1/s identity-reply cap | `acceptor::identity_quota_applies_even_when_two_replies_fit_the_byte_budget` | Caught (100) |
| 337 | D.A33.12 | `crates/ironafs-rx/src/acceptor.rs` | Skip the `rates.vacancy(attempt)` recheck at `encode` | `acceptor::global_rate_can_fill_between_start_and_prepare` | Caught (100) |
| 338 | D.A33.14 | `crates/ironafs-rx/src/acceptor.rs` | Skip `NUMBER_MAX` and `slot.stale(head)` watermark refusal in `Acceptor::start` | `acceptor_idle::idle_overlap_restart_ack_and_abort_preserve_attempt_watermark` | Caught (100) |
| 339 | F.1 | `crates/ironafs-client/src/owner.rs` | Omit `step_machine(Input::ClockFault, None)` in `deliver_clock_fault` | `owner::tests::f96a_missing_boot_awake_or_wall_faults_both_roles_in_place` | Caught (100) |
| 340 | F.3 | `crates/ironafs-client/src/owner/idle.rs` | Omit `record_stop(OwnerStop::CountExhausted)` in `advance_count` | `owner::tests::f96a_exhaustion_during_stop_beats_ordinary_shutdown_without_wrapping` | Caught (100) |
| 341 | F.4 | `crates/ironafs-client/src/owner.rs` | Omit `latch(OwnerStop::PeriodExhausted)` when `period` overflows in `enter_closing` | `owner::tests::f96a_exhaustion_during_stop_beats_ordinary_shutdown_without_wrapping` | Caught (100) |
| 342 | F.6 | `crates/ironafs-client/src/owner.rs` | Omit `self.stop(SendCutoff::Clock)` in `record_clock_fault` | `idle_wait::f96b_pause_clock_fault_outranks_the_lab_mark` | Caught (100) |
| 343 | H.1b | `crates/ironafs-rx/src/acceptor.rs` | Skip `ClockState::Initial => ClockState::Good(now)` in `tick_doubt` | `transport::pre_open_deadline_claim_starts_the_acceptors_clock_era` | Caught (100) |

### Additional local plants 351 to 364, 371 to 373 and 381 to 393 (macOS Arm64, 2026-12-30)

Plants `351`–`357` and `359`–`364` ran on
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (13 of 13 caught, exit 100).
Plant `358` in its first form (`ATTEMPTS + 1`) did not compile; its revised
form, `371`–`373` (caught again), and `381`–`391` ran on
`bc8bcab47e798020b5534fe0065b2f409ffa88ab` (15 of 15 caught, exit 100; `390`
ran with `--lib` because adding a temporary `Drop` on `MountRunner` extends
owner borrows in unrelated integration tests). Plants `392` and `393` ran on
`bf156d81a881f6d9af0670de04129de057cd2fb7` (2 of 2 caught, exit 100; 30 of 30
caught in this table, 171 of 171 local macOS Arm64 plants in total).

| # | Case | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 351 | C.T2.InFlight | `crates/ironafs-client/src/owner/transport.rs` | Skip `check_earlier(earlier, now, handed)` before first DATA in `pre_send` | `owner::calls::tests::in_flight_every_earlier_ticket_checked_at_draw_and_return` | Caught (100, `4fdb5bb9`) |
| 352 | C.T2.HarmlessControl | `crates/ironafs-client/src/owner/transport.rs` | Count ACK packets alone (exempt only ABORT) in `raises_first_read_count` | `transport::receive_exempts_only_the_listed_packet_types` | Caught (100, `4fdb5bb9`) |
| 353 | C.T2.HarmlessControl | `crates/ironafs-client/src/owner/transport.rs` | Count ABORT packets alone (exempt only ACK) in `raises_first_read_count` | `transport::receive_exempts_only_the_listed_packet_types` | Caught (100, `4fdb5bb9`) |
| 354 | C.T2.Flood | `crates/ironafs-client/src/owner/calls.rs` | Return `Ok(())` when `receives == DRAIN_LIMIT` (treat the limit as empty) | `idle::f92_final_drain_checks_loss_time_and_flood_before_grant` | Caught (100, `4fdb5bb9`) |
| 355 | C.T1.Time | `crates/ironafs-client/src/owner/idle.rs` | Omit `episodes > self.episodes` from `changed` in `Idle::observe` | `idle::change_and_time_count_each_event_once_even_between_periods` | Caught (100, `4fdb5bb9`) |
| 356 | C.T1.Time | `crates/ironafs-client/src/owner/idle.rs` | Omit `boot_doubt` from `changed` in `Idle::observe` | `idle::read_gate_yields_after_two_restarts_without_a_receive` | Caught (100, `4fdb5bb9`) |
| 357 | D.A33.8 | `crates/ironafs-rx/src/acceptor.rs` | Raise `REPLY_TIME` from 60 s to 600 s | `acceptor_idle::idle_guard_expires_at_boot_deadline_across_suspend` | Caught (100, `4fdb5bb9`) |
| 358 | D.A33.12 | `crates/ironafs-rx/src/acceptor/rates.rs` | Entries of other addresses count as free | `acceptor::global_reply_quota_starts_at_the_attempt` | Caught (100, `bc8bcab4`) |
| 359 | A.F57.6 | `crates/ironafs-client/src/owner/transport.rs` | Skip the clock guard on completion ACKs even in idle-service mode | `idle::f96a_failed_completion_ack_guard_and_incoming_post_are_terminal` | Caught (100, `4fdb5bb9`) |
| 360 | A.F57.5 | `crates/ironafs-client/src/owner/transport.rs` | Skip `prepared_call_expired(now)` before sending an outgoing ACK | `owner::transport::tests::silence_at_the_ack_guard_ends_the_call_before_its_later_deadline` | Caught (100, `4fdb5bb9`) |
| 361 | C.T2.ReadGate | `crates/ironafs-client/src/owner/transport.rs` | Return immediately on `Io::WouldBlock` in `mount_turn`, skipping the empty-batch drain | `idle::read_gate_empty_returns_to_timer_ack_before_idle_answer` | Caught (100, `4fdb5bb9`) |
| 362 | C.T2.ReadGate | `crates/ironafs-client/src/owner/transport.rs` | Reset `restarts` to 0 on every iteration of `mount_turn` | `idle::read_gate_yields_after_two_restarts_without_a_receive` | Caught (100, `4fdb5bb9`) |
| 363 | C.T2.Change | `crates/ironafs-client/src/owner/listing.rs` | Advance the count unconditionally on every location reply, including equal or missing values | `mount::location::change_counts_known_handle_differences_once_before_site_refusal` | Caught (100, `4fdb5bb9`) |
| 364 | D.A33.9 | `crates/ironafs-rx/src/acceptor.rs` | Enter `ClockState::Waiting` on `new_doubt(now)` in `Acceptor::tick` without calling `purge_live()` | `acceptor_idle::idle_guard_clock_doubt_and_fault_purge_without_spending` | Caught (100, `4fdb5bb9`) |
| 371 | A.F57.11 | `crates/ironafs-client/src/owner/send_limit.rs` | Skip destination check in idle mode | `owner::transport::tests::send_limit::idle_service_checks_outgoing_sends` | Caught (100, `bc8bcab4`) |
| 372 | D.A33.13 | `crates/ironafs-rx/src/acceptor/rates.rs` | Refuse replies at the exact 552-byte boundary (`peer_bytes >= 552`) | `acceptor_idle::idle_mixed_replies_fill_the_address_allowance_until_one_boot_second` | Caught (100, `bc8bcab4`) |
| 373 | A.F57.11 | `crates/ironafs-client/src/owner/transport.rs` | Skip the owner's clock check on the retried first DATA in idle mode | `owner::transport::tests::send_limit::idle_service_checks_outgoing_sends` | Caught (100, `bc8bcab4`) |
| 381 | A.F57.10 | `crates/ironafs-rx/src/machine.rs` | Admit a 65th read into the ACK drain batch (`self.reads > READ_BATCH` instead of `>=`) | `owner::transport::tests::send_limit::idle_ack_drain_bounds_socket_attempts_and_octets` | Caught (100, `bc8bcab4`) |
| 382 | A.F57.10 | `crates/ironafs-client/src/owner/transport.rs` | Allow a second OS-error repeat on outgoing ACKs in `attempt` | `owner::transport::tests::send_limit::idle_ack_drain_bounds_socket_attempts_and_octets` | Caught (100, `bc8bcab4`) |
| 383 | D.A33.3b | `crates/ironafs-rx/src/acceptor.rs` | Invert the prepared-action ID check in `Acceptor::refuse_prepared` | `acceptor::refused_preparation_leaves_identity_watermark_serial_and_quota_uncommitted` | Caught (100, `bc8bcab4`) |
| 384 | G.S24 | `crates/ironafs-rx-lab/src/mount/adapter.rs` | Substitute a zero host UUID on `Identity::draw` failure instead of returning the error | `mount::adapter::tests::failed_uuid_draw_refuses_owner_before_start` | Caught (100, `bc8bcab4`) |
| 385 | H.3b | `crates/ironafs-client/src/owner.rs` | Require another existing fileserver link before opening callback admission on first `Server::File` open | `exchange::crossed_first_contact_retries_once_then_publishes_current_tickets` | Caught (100, `bc8bcab4`) |
| 386 | H.5 | `crates/ironafs-client/src/owner.rs` | Skip `self.acceptor.purge(None)` on `Closing` (treat purge as succeeded) | `owner::transport::tests::closing_counts_cut_prefixes_until_admission_is_closed` | Caught (100, `bc8bcab4`) |
| 387 | H.5 | `crates/ironafs-client/src/owner/transport.rs` | Count cut prefixes only when `self.admission == Admission::Open`, skipping `Closing` | `owner::transport::tests::closing_counts_cut_prefixes_until_admission_is_closed` | Caught (100, `bc8bcab4`) |
| 388 | B.F97d | `crates/ironafs-client/src/mount.rs` | Skip `self.tables.release` in `MountRunner::release` | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100, `bc8bcab4`) |
| 389 | B.F97d | `crates/ironafs-client/src/mount.rs` | Skip `self.tables.forget` in `MountRunner::forget` | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100, `bc8bcab4`) |
| 390 | B.F97d | `crates/ironafs-client/src/mount.rs` | Leak the original `MountTables` in a temporary `Drop` on `MountRunner` | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100, `bc8bcab4`, `--lib`) |
| 391 | I.12 | `crates/ironafs-client/src/owner/calls.rs` | Skip `check_times` at the final publication deadline sample | `mount::adapter::tests::journal::one_volume_lookup_refusal_is_replaced_at_its_deadline` | Caught (100, `bc8bcab4`) |
| 392 | H.3b | `crates/ironafs-client/src/owner.rs`, `crates/ironafs-client/src/owner/transport.rs` | Delay opening `Admission::Open` on first `Server::File` from `Owner::open` until after `CheckedSend::Attempted` | `owner::tests::first_fileserver_data_handoff_has_callback_registration` | Caught (100, `bf156d81`) |
| 393 | I.12 | `crates/ironafs-client/src/mount.rs` | Skip `check_stopping_deadline` in `MountRunner::stop` (return `Ok(())` when `stop_deadline` is `None`) | `owner::listing::tests::prepared::legacy_lookup_stop_samples_deadline_after_transport_close` | Caught (100, `bf156d81`) |

### Linux-only hosted mount plants 401 to 403 (GitHub Actions run `52847926242`, `913cc84c`)

These three faults ran as part of the 45 hosted plants in GitHub Actions run
`52847926242` (Ubuntu 24.04 x86-64, `913cc84cd64405d14ae2a2ac4432253ae3b9be3c`; see section 4).

| # | Case | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 401 | G.S06 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Skip the `is_mounted(&target)?` check in `with_mount` (`401-mounted-target`) | `mount::tests::kernel::already_mounted_target_is_refused` | Caught (run `52847926242`, `913cc84c`) |
| 402 | G.S09 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Replace the unauthenticated-mode stderr warning text with an empty string (`402-no-warning`) | `mount::tests::kernel::mount_warning_is_required` | Caught (run `52847926242`, `913cc84c`) |
| 403 | G.S16 | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Skip the `is_fifo()` check on the parent lifetime pipe in `start_watchers` (`403-handoff-not-a-pipe`) | `mount::tests::kernel::cutoff::refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Caught (run `52847926242`, `913cc84c`) |
