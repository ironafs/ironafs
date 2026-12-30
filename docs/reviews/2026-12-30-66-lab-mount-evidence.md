<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Lab mount evidence for idle service (#66)

Class S. This page records the evidence for [ADR 0015](../adr/0015-callback-admission.md)
rows 1, 1a and 2 and [first-read-only-mount.md](../specs/first-read-only-mount.md)
sections 5.10 and 5.11 on the exact revision built for the closed lab.
It follows the form of the
[earlier renewal](2026-12-28-613-lab-mount-evidence-renewal.md) and the
[first lab mount page](2026-12-28-591-lab-mount-evidence.md).
Decision: see [Review](#review).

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
   count or period, or a needed rebind is a **terminal stop**: both Rx roles
   receive `ClockFault`, the veto latches, and the child exits without writing
   any held reply. Clean exit requires `DeviceEnd` or `Destroy` with clean
   `Closing` and every write accepted.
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
- **Old real-server observations and external-cut recordings** (`836dd6c2`,
  2026-12-28): they ran a different binary without idle service, listing kinds,
  the timed parent or funded fixed storage.
- **Old `RunMode::Models` socket-cutoff tests**: the socket cutoff and
  parent-death kernel tests have been moved onto `RunMode::Lab` (#661) and
  re-verified with new hosted plants.

## 3. ADR 0015 rows 1, 1a and 2, and properties P01 to P69

Every local plant number (`local 1` to `local 77`) refers to the
[Local fault appendix](#7-local-fault-appendix), run on
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (local run on macOS Arm64,
2026-12-30; 77 of 77 caught, each with a passing control before it).
Every hosted plant name refers to GitHub Actions run `52810754360`
(30 of 30 caught, each shard with passing start and end controls; ran on
`60779582a5cd4879414adff01f1282572db74016`, whose landed tree differs only in
`crates/xtask/src/workflows/`). Every passing test suite on Linux refers to
CI run `52815019316` on the same tree as
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969`. The 91 recorded plants in
`tests/planted-defects.txt` ran via `cargo xtask plant` on
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (local run on macOS Arm64,
2026-12-30): 90 of 91 were caught, while line 325 (`crates/ironafs-fuse/src/lib.rs`,
`MAX_DATA = u32::MAX`) failed to compile by constant overflow and was corrected
to `ironafs_vfs::MAX_DATA_BYTES + 1`. The 21 additional local plants (`local 101`
to `local 121`, macOS Arm64, 2026-12-30) caught 19 of 21, while `local 101` (P23,
deciding test missed) and `local 116` (P59, fault masked by link retirement in
`close`) needed corrected entries; the 10 Linux container plants (`container 201`
to `container 210`, Linux Arm64 container without a network, 2026-12-30) caught
9 of 10, while `container 209` (P43, notice ordering) failed to compile on an
unconstrained `Result` error type and needed a corrected one-line fault.
The four were repeated on the same day and on the same code, `101` with its
deciding test and the others with a corrected fault: all four were caught.
A full repeat of the recorded plants with the corrected entry caught 91 of 91.

| Id (ADR row) | Property | Deciding test (path and name) | Plant caught | Result |
|---|---|---|---|---|
| P01 (Row 1, pt 1) | An incoming connection holds no credential, capability, grant or cache namespace, starts no outgoing call and is never taken for one. | `crates/ironafs-client/tests/it/transport.rs` `transport::closed_admission_counts_only_valid_starts_as_no_service` | local 1 | Caught (local run on macOS Arm64, 2026-12-30) |
| P02 (Row 1, pt 2; Row 1a) | Every outgoing open, start, hand-off and final use requires current permission for every server kind, including location while admission is closed. | `crates/ironafs-client/tests/it/exchange.rs` `exchange::null_permission_changes_apply_to_both_kinds` | local 2 | Caught (local run on macOS Arm64, 2026-12-30) |
| P03 (Row 1, pt 3) | Admission starts closed and opens only on a permitted fileserver connection, never on a location open, refused open or policy change. | `crates/ironafs-client/tests/it/transport.rs` `transport::closed_admission_counts_only_valid_starts_as_no_service` | local 3 | Caught (local run on macOS Arm64, 2026-12-30) |
| P04 (Row 1, pt 3) | Before the first fileserver packet leaves on a local endpoint generation, the callback service and server address are registered and first-contact callbacks are answered. | `crates/ironafs-client/tests/it/mount/crossings.rs` `mount::crossings::two_volume_start_survives_first_contact` | local 4 | Caught (local run on macOS Arm64, 2026-12-30) |
| P05 (Row 1, pt 4) | Admission closes on permanent refusal, callback service loss, shutdown or policy loss, not on the end of a single call or incoming record. | `crates/ironafs-client/src/owner/tests.rs` `owner::tests::callback_service_loss_retires_the_open_file_connection` | local 5 | Caught (local run on macOS Arm64, 2026-12-30) |
| P06 (Row 1, pt 5) | Closing runs to its end before reopening, bars fileserver opens, counts breaks until closed, ends incoming work and fences tickets from that period. | `crates/ironafs-client/src/owner/transport/tests.rs` `owner::transport::tests::publication_fences_the_ticket_period_even_with_the_same_count_and_link` | local 6 | Caught (local run on macOS Arm64, 2026-12-30) |
| P07 (Row 1, pt 6) | Incoming calls only lower trust, and every possible break or reset is counted before validation, routing or drop, including strangers and cut prefixes. | `crates/ironafs-client/tests/it/transport.rs` `transport::receive_counts_identity_question_near_misses` | local 7 | Caught (local run on macOS Arm64, 2026-12-30) |
| P08 (Row 1, pt 6) | Only allowed single-packet 65538 and 213 calls are answered, and nothing is accepted or answered while admission is closed or after closing ends a call. | `crates/ironafs-client/tests/it/transport.rs` `transport::closed_admission_counts_only_valid_starts_as_no_service` | local 8 | Caught (local run on macOS Arm64, 2026-12-30) |
| P09 (Row 2, closing) | Closing finishes within 50 ms awake without waiting for Rx; failure or overrun latches the veto and retires every link including location. | `crates/ironafs-client/tests/it/exchange.rs` `exchange::late_closing_vetoes_location_even_after_policy_recovers` | local 9 | Caught (local run on macOS Arm64, 2026-12-30) |
| P10 (Row 2, binding) | Any server-backed object answer or refusal that lacks its read check fails closed and discards its reservation. | `crates/ironafs-client/src/mount/tests.rs` `mount::tests::object_answers_without_checks_fail_closed` | Two recorded guards in `tests/planted-defects.txt` (`mount/operations.rs`) | Caught (local run on macOS Arm64, 2026-12-30); test passed (CI run `52815019316`) |
| P11 (Row 2, binding) | Service loss, veto, exhaustion, closing, clock fault or doubt, crossed read or lost permit bars submission of a held reply and discards reservations. | `crates/ironafs-client/src/mount/tests.rs` `mount::tests::f97d_stop_after_passed_check_discards_the_reservation_without_end` | local 10 | Caught (local run on macOS Arm64, 2026-12-30) |
| P12 | With idle service, fileserver calls (65538 and 213) between requests are answered when eligible and unanswered when ineligible at Rx and owner layers. | `crates/ironafs-rx/tests/it/acceptor_idle.rs` `acceptor_idle::idle_guard_rejects_evidence_from_another_local_endpoint`; `crates/ironafs-client/tests/it/idle.rs` `idle::a33_idle_answers_after_completion_and_retires_the_watermark_with_the_link`; `crates/ironafs-client/src/owner/transport/tests.rs` `owner::transport::tests::deferred_retirement_refuses_a_new_idle_callback` | local 11, local 12; `admit-during-deferred-retirement` ([2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md)) | Caught (local run on macOS Arm64, 2026-12-30; #663 macOS Arm64 run) |
| P13 | End-to-end Linux kernel mount (`mount-lab`) over real loopback UDP shows fileserver calls between FUSE requests both answered (65538) and unanswered (205). | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs` `mount::tests::kernel::lab::mount_lab_answers_a_fileserver_call_while_idle` | hosted `E-clean-exit`, `F-accept-proc-205` | Caught (GitHub Actions run `52810754360`); passed on 4 Linux systems (CI run `52815019316`) |
| P14 | The mount uses one socket and one local endpoint for the run, and a needed rebind ends the run as a terminal stop without writing a reply. | `crates/ironafs-client/tests/it/idle.rs` `idle::f97_stop_latch_precedes_wait_failure_and_terminal_rebind_beats_both` | local 13 | Caught (local run on macOS Arm64, 2026-12-30) |
| P15 | The before-drop packet table exempts only exact 65538, ACK, ABORT and clean acceptor DATA, counting all other types, high/initiator flags, near-misses and short prefixes. | `crates/ironafs-client/tests/it/transport.rs` `transport::receive_counts_data_with_initiator_or_high_flags` | local 14 | Caught (local run on macOS Arm64, 2026-12-30) |
| P16 | Socket receive errors other than `WouldBlock` and `Interrupted` advance the run-wide count once, even if the return clock sample fails. | `crates/ironafs-client/tests/it/idle.rs` `idle::loss_is_separate_from_failure_of_the_receive_return_sample` | local 15 | Caught (local run on macOS Arm64, 2026-12-30) |
| P17 | Episode or boot-doubt rises count once, boot doubt clears empty evidence and restarts the reference, and a 1 s boot gap counts independently. | `crates/ironafs-client/tests/it/idle.rs` `idle::boot_doubt_clears_evidence_and_restarts_the_reference` | local 16; `empty-on-boot-doubt`, `empty-across-boot-doubt` ([2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md)) | Caught (local run on macOS Arm64, 2026-12-30; #663 macOS Arm64 run) |
| P18 | Known incarnation differences, `network_changed()`, entry into `Closing` and first stop each advance the run-wide count once. | `crates/ironafs-client/tests/it/idle.rs` `idle::change_and_time_count_each_event_once_even_between_periods` | local 17 | Caught (local run on macOS Arm64, 2026-12-30) |
| P19 | First DATA requires fresh empty-receive evidence (`NotSent(SocketGap)` otherwise), handed calls keep their ticket across two resets, and the read gate bounds batches and restarts. | `crates/ironafs-client/tests/it/idle.rs` `idle::clock_gap_dates_empty_before_receive_and_rechecks_each_first_guard` | local 18 | Caught (local run on macOS Arm64, 2026-12-30) |
| P20 | The final drain checks breaks, loss, time, fresh empty-receive evidence and the 1,024 cap before grant while leaving harmless control exempt when the drain rests (F92). | `crates/ironafs-client/src/owner/transport/tests.rs` `owner::transport::tests::f92_claim_requires_fresh_empty_even_with_uncrossed_count` | local 19 | Caught (local run on macOS Arm64, 2026-12-30) |
| P21 | Idle replies outlive outgoing calls, retire with their outgoing connection, expire at 60 s boot time across suspend and require endpoint- and era-bound `< 1 s` empty evidence (A33). | `crates/ironafs-rx/tests/it/acceptor_idle.rs` `acceptor_idle::idle_guard_expires_at_boot_deadline_across_suspend` | local 20 | Caught (local run on macOS Arm64, 2026-12-30) |
| P22 | A full socket spends quota and commits watermark without retry, rolling quotas stamp at attempt time, and boot doubt or fault purges replies without spending (A33). | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs` `owner::transport::tests::send_limit::idle_reply_quotas_start_at_the_socket_attempt` | local 21 | Caught (local run on macOS Arm64, 2026-12-30) |
| P23 | Applicable Q28 loss cases on models mark unreported loss and refuse stale success while reported receive-error loss crosses tickets and fresh requests fetch afresh. | `crates/ironafs-sim/tests/it/idle/check/tests.rs` `idle::check::tests::checker_keeps_other_losses_after_one_is_reported`; `crates/ironafs-sim/tests/it/idle/cases/packets.rs` `loss_q28_report_or_mark_lost_and_fetch_afresh`; `crates/ironafs-client/tests/it/idle.rs` `idle::loss_is_separate_from_failure_of_the_receive_return_sample` | local 15; local 101, local 102 | local 15 and local 102 caught (local run on macOS Arm64, 2026-12-30); local 101 repeat: see above; tests passed (CI run `52815019316`) |
| P24 | Real-mount kernel UDP drop counter (`SO_RXQ_OVFL`) and fourth-descriptor network-change observer (#97). | Not a condition of the lab run. ADR 0015 ("Prerequisites") requires only that the evidence "names the build's loss source and network observer" and accepts both as residuals ("as at a full receive buffer where no drop counter exists... Or the mount's own address or route changes unseen"); `first-read-only-mount.md` §5.11 point 7 asks to "name the build's loss source and network observer." | None | Not implemented; named in section 5 |
| P25 | Bounded 1–250 ms Linux `poll_mount` over `(device, udp, stop, None)` refuses out-of-range waits, never retries `EINTR`, checks `O_NONBLOCK` via `/proc/self/fdinfo` and proves `O_NONBLOCK` against `<fcntl.h>`. | `crates/ironafs-os/src/poll_mount/tests.rs` `impossible_slots_and_unknown_bits_are_refused`; `crates/ironafs-net/src/udp4/tests.rs` `wait_mount_forwards_three_roles_in_order_without_network_change`; `crates/ironafs-rx-lab/src/mount/nonblocking/tests.rs` `fdinfo_parser_reads_octal_flags_and_rejects_malformed_or_zero_flag`, `c11_proof_source_embeds_target_identity_and_o_nonblock_checks`; `crates/ironafs-rx-lab/src/link/tests.rs` `require_nonblocking_device_accepts_set_and_rejects_clear_or_unreadable`, `map_mount_poll_translates_quiet_timeout_ready_and_interrupted`; `crates/ironafs-os/src/linux_poll_mount/tests/kernel.rs` `native_wrapper_refuses_out_of_range_intervals`, `closed_stop_reports_hangup`; `crates/ironafs-rx-lab/src/mount/linux/tests.rs` `nonblocking_opener_sets_flag_returns_would_block_and_keeps_mode_across_aliases`, `o_nonblock_matches_target_fcntl_header`; `crates/ironafs-rx-lab/tests/it/link.rs` `mount_link_new_rejects_blocking_device_and_accepts_nonblocking_alias` | local 103–108; container 201–204 | local 103–108 caught (local run on macOS Arm64, 2026-12-30); container 201–204 caught (Linux Arm64 container without a network, 2026-12-30); tests passed on 4 Linux systems (CI run `52815019316`) |
| P26 | `StopWatch` and the nonblocking stop channel latch atomically before waking up to 16 wakers, drop wakers after unlock, write a wake byte even on unwind and keep `as_fd` crate-private. | `crates/ironafs-rx-lab/src/mount/stop/tests.rs` `stop_watch_latches_before_collecting_wakers`, `stop_watch_latches_wakes_registered_wakers_once_and_enforces_bound`, `deregister_and_full_register_drop_wakers_after_releasing_mutex`, `stop_close_and_drop_still_attempt_wake_byte_when_a_waker_unwinds`, `full_buffer_coalesces_without_closing_writer` (plus two `compile_fail` doctests) | local 56; local 109–113 | Caught (local run on macOS Arm64, 2026-12-30); tests passed (CI run `52815019316`) |
| P27 | `Owner::idle_step` refuses unsupported transport before any device receive, runs the 250 boot-ms UDP schedule across suspend, paces 1 ms via guarded `short_pause` and treats pause `ClockFailed` as terminal outranking the lab mark (F94, F96b, F97f). | `crates/ironafs-client/tests/it/idle_wait.rs` `idle_wait::f94_unsupported_refuses_before_device_receive`, `idle_wait::f96b_pause_clock_fault_outranks_the_lab_mark` | local 22, local 23; `cargo xtask check-seams --self-test` | Caught (local run on macOS Arm64, 2026-12-30; CI run `52815019316`) |
| P28 | Caller-level quiet minute on the running mount loop stays within 241 wait returns, 50 ms owner-thread CPU, strict `< 1 s` boot empty-receive gaps and zero quiet traffic (`seams-and-scheduling.md` §5.7a point 8 criterion 4). | `crates/ironafs-rx-lab/src/mount/tests/kernel/idle.rs` `mount::tests::kernel::idle::mount_lab_quiet_minute_stays_within_idle_budget` | hosted `idle-cost`, `idle-socket-gap`, `quiet-armed-traffic`, `quiet-late-traffic`, `quiet-silent-receive`, `quiet-clock-pair`, `quiet-last-wake-traffic` | Caught (GitHub Actions run `52810754360`); passed on Ubuntu 24.04 x86-64 (CI run `52815019316`: 241 returns, ~20–34 ms CPU) |
| P29 | Between requests the mount keeps only bounded connections, tables, crossing chains, kind records and idle state, with a thrown-away host UUID and one or two distinct RW volumes. | `crates/ironafs-rx/tests/it/machine/lifecycle.rs` `machine::lifecycle::identity_bound_counts_closed_pairs_before_drawing` | local 46; recorded guards in `tests/planted-defects.txt` (`lab.rs`, `nodes.rs`, `chains.rs`, `proof.rs`) | Caught (local run on macOS Arm64, 2026-12-30) |
| P30 | Process byte-account step b charging of ordinary request/proof/listing/reply buffers and table growth, completion disposal (A4) and whole-client anonymous-memory measurement (#633). | Not a condition of the lab run. Fixed startup safety storage (step a) is proved under P63–P64. Neither ADR 0015 ("Prerequisites") nor `first-read-only-mount.md` §5.10–§5.11 requires step b charging or A4 before a lab run; §5.1 notes only that the idle loop will charge storage against the byte account. | None | Step b unimplemented; listed in section 5 |
| P31 | The owner keeps two connections (location and file), caps connection identities at 4,096 (`Busy` with counter) and checks policy at open, call and claim. | `crates/ironafs-client/tests/it/mount/model.rs` `mount::model::connections_are_kept` | local 24 | Caught (local run on macOS Arm64, 2026-12-30) |
| P32 | Optional `fs.inline_bulk_status` listing kinds use a bounded 64-entry failure record, 1 s / half-interval window, second-silence skip memo, deferred retirement and no failure record on `SocketGap` or local ends (F73–F91). | `crates/ironafs-rx-lab/src/mount/adapter/tests.rs` `mount::adapter::tests::f76_f80_f87_nested_model_pages_measure_calls_and_recover_after_one_silence`; `crates/ironafs-client/src/owner/kinds/tests.rs` `owner::kinds::tests::socket_gap_ends_kind_work_without_a_record_or_retirement` | local 25, local 26 | Caught (local run on macOS Arm64, 2026-12-30); kernel F80 and F87 passed on 4 Linux systems (CI run `52815019316`) |
| P33 | Required calls retire their link on broken frames, undecodable replies, handed unanswered calls, permit loss or moves, and keep it on decoded refusals and matched aborts including late-settled aborts (F37). | `crates/ironafs-client/tests/it/listing/reuse.rs` `listing::reuse::an_on_time_abort_or_reply_keeps_its_connection_after_a_late_verdict` | local 27 | Caught (local run on macOS Arm64, 2026-12-30) |
| P34 | Two-volume startup repeats the first root status at most once after first-contact 65538/213 under the original deadline and guards, never repeating a malformed crossed reply or the second root (F72). | `crates/ironafs-client/tests/it/mount/crossings.rs` `mount::crossings::two_volume_start_does_not_repeat_a_malformed_crossed_root` | local 28 | Caught (local run on macOS Arm64, 2026-12-30) |
| P35 | Deferred retirement holds the live file link only through claim and write, suppresses all sends and retires immediately after write or request discard/forget (F67, F74, F78). | `crates/ironafs-client/tests/it/mount/crossings.rs` `mount::crossings::forgetting_a_refused_crossing_retires_its_file_connection` | local 29 | Caught (local run on macOS Arm64, 2026-12-30) |
| P36 | On the idle-service owner, a failed sample, `ClockFailed` wait, exhausted count or period, or rebind faults both Rx roles, latches the veto and exits without writing any reply (F96a, F96b). | `crates/ironafs-client/src/owner/transport/tests.rs` `owner::transport::tests::f96a_clock_fault_ends_both_rx_roles_before_closing`; `crates/ironafs-fuse/src/driver/direct/tests.rs` `driver::direct::tests::f96a_terminal_stop_and_terminal_escalation_discard_a_held_reply` | local 30, local 31 | Caught (local run on macOS Arm64, 2026-12-30) |
| P37 | Child breaks from `fs.inline_bulk_status` advance the run-wide suspect count and cross held fileserver tickets (F84, F90). | `crates/ironafs-client/src/owner/kinds/tests.rs` `owner::kinds::tests::f84_f90_child_packet_in_last_drain_crosses_the_page_ticket` | local 32 | Caught (local run on macOS Arm64, 2026-12-30) |
| P38 | A repeated server call applies the before-drop fence before looking up any call-number record (F39). | `crates/ironafs-client/tests/it/mount/verdicts.rs` `mount::verdicts::server_repeat_only_refuses` | local 33 | Caught (local run on macOS Arm64, 2026-12-30) |
| P39 | Drains read in 64-receive batches until `WouldBlock`, checking deadline, then tickets, then the 1,024 receive cap (errors included), leaving excess for the next request (F18, F19). | `crates/ironafs-client/tests/it/mount/verdicts.rs` `mount::verdicts::drains_are_bounded` | local 34 | Caught (local run on macOS Arm64, 2026-12-30) |
| P40 | Both the owner and the transport refuse any foreign server role, address or port before hand-off (F34, F35). | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs` `owner::transport::tests::send_limit::lab_owner_refuses_wrong_role_address_and_port_before_the_transport`; `crates/ironafs-net/src/udp4/tests.rs` `udp4::tests::a_checked_send_refuses_wrong_address_wrong_port_and_late_time`; `crates/ironafs-client/tests/it/listing/reuse.rs` `foreign_destinations_never_reach_the_transport_for_any_call` | Recorded guard in `tests/planted-defects.txt` (`owner/send_limit.rs`); local 114 (A12), local 115 (A13) | Caught (local run on macOS Arm64, 2026-12-30); tests passed (CI run `52815019316`) |
| P41 | `NotSent(SocketGap)` maps to `Stale` without closing the link or latching a lasting refusal, and stays `NotSent(SocketGap)` on the startup repeat. | `crates/ironafs-client/src/owner/calls/tests.rs` `owner::calls::tests::socket_gap_stays_unsent_on_a_startup_repeat` | local 35 | Caught (local run on macOS Arm64, 2026-12-30) |
| P42 | Idle input is counted before discard and cannot answer new calls, draw sponsored replies or validate results (F58). | `crates/ironafs-client/tests/it/mount/idle.rs` `mount::idle::limited_mount_discards_matching_idle_file_data_on_the_kept_connection`; `crates/ironafs-client/tests/it/idle.rs` `idle::read_gate_waits_for_empty_across_full_batches_and_counts_errors` | local 36; `idle-answer-direction-counts` ([2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md)) | Caught (local run on macOS Arm64, 2026-12-30; #663 macOS Arm64 run) |
| P43 | `ironafs-rx-lab` is unpublished and excluded from shipped crates, the mount announces unauthenticated mode before mounting, drops privilege, checks namespace isolation and removes the mount before test accounts end (F54, F55). | `crates/ironafs-rx-lab/src/mount/linux/tests.rs` `zero_uid_or_gid_is_refused`, `child_status_refuses_any_retained_privilege`, `mountinfo_preserves_escaped_paths_and_detects_propagation`, `detach_requires_the_recorded_id_type_and_source`; `crates/ironafs-rx-lab/tests/it/lab.rs` `lab::mount_lab_refuses_outer_namespace_before_announcing_servers`; `crates/ironafs-rx-lab/src/mount/tests/kernel.rs` `isolation_is_checked`, `mount_ends_before_accounts`; `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs` `lab_notice_follows_validation`; `cargo xtask check-deps` | `cargo xtask check-deps --self-test` (CI run `52815019316`); container 205–210 | container 205–208 and 210 caught (Linux Arm64 container without a network, 2026-12-30); container 209 repeat: see above; tests passed on 4 Linux systems (CI run `52815019316`); operational isolation, synthetic data and approval stay with the run |
| P44 | Parent sets absolute boot times (`<= 120 s` total, `>= 30 s` reserve), child validates handoff order and bounds, caps deadlines at the mark and calls `disable_dumps` before serving (F56). | `crates/ironafs-rx-lab/src/mount/limit/tests.rs` `parent_sets_absolute_times_and_refuses_overflow`, `handoff_refuses_each_bound_independently`, `dump_suppression_failure_refuses_to_start`; `crates/ironafs-rx-lab/src/mount/tests/kernel/cutoff.rs` `refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Eight recorded guards in `tests/planted-defects.txt` (`limit.rs`, `owner.rs`) | Caught (local run on macOS Arm64, 2026-12-30); tests passed on 4 Linux systems (CI run `52815019316`) |
| P45 | The 1 ms Linux IPv4 socket read wait (`poll_read`) runs only when all due times are at least 10 ms away and rechecks boot time on return (#626). | `crates/ironafs-client/src/owner/calls/tests/wait_read.rs` `owner::calls::tests::wait_read::step2_and_step3_saved_only_near_due_blocks_socket_wait` | local 37 | Caught (local run on macOS Arm64, 2026-12-30); `linux_poll_read` kernel tests passed (CI run `52815019316`) |
| P46 | Independent boot watcher (`<= 10 ms` awake steps, `abort()` on mark/fault/regression/doubt) and parent-loss pipe (`EINTR`-only retry, 100 ms awake bound) end the child without locks or logs (F59, F60). | `crates/ironafs-rx-lab/src/mount/limit/tests.rs` `mark_watcher_stops_on_a_failed_or_regressed_read`, `pipe_retries_only_an_interrupted_read` (plus kernel tests in P57 and P69) | Ten recorded guards in `tests/planted-defects.txt` (`limit.rs`); hosted `C-cutoff-exit-1`, `D-delay-parent-eof`, `G-early-child-abort-250ms`, `H1-mark-watcher-no-cutoff`, `H3-early-child-abort-1s` | Recorded unit guards caught (local run on macOS Arm64, 2026-12-30); hosted plants caught (GitHub Actions run `52810754360`); passed on 4 Linux systems (CI run `52815019316`) |
| P47 | If either watcher thread (`mount-parent` or `mount-mark`) cannot be started, the child serves nothing, sends no packet and the parent fails cleanly and detaches. | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs` `mount::tests::kernel::lab_shutdown::mount_lab_watcher_failure_serves_nothing` | hosted `omit-parent-watcher`, `omit-mark-watcher`, `watcher-detach-wait-failed`, `failed-start-serves-marker`, `watcher-stale-status` | Caught (GitHub Actions run `52810754360`); passed on 4 Linux systems (CI run `52815019316`) |
| P48 | Owner and socket guards check kind, address, port and mark before every send and sample boot time after every attempt, refusing without committing state (F57, F59). | `crates/ironafs-client/src/owner/transport/tests/send_limit.rs` `lab_boot_regression_and_doubt_each_require_cutoff`, `idle_answer_refuses_at_the_checked_sockets_newer_sample`; `crates/ironafs-net/src/udp4/tests.rs` `udp4::tests::a_checked_send_samples_around_one_attempt_even_on_interruption` | local 38, local 39, local 40 | Caught (local run on macOS Arm64, 2026-12-30) |
| P49 | A cut-off run fails and reports "cut off", success requires timely child exit and detach proof without timeout, and detach polls obey both boot end and awake bounds. | `crates/ironafs-rx-lab/src/mount/parent/tests/cutoff.rs` `f98b_hung_force_command_stops_at_each_bound_and_names_unreaped`; `crates/ironafs-rx-lab/src/mount/parent/tests/ordinary_detach.rs` `f98c_ordinary_umount_timeout_fails_and_names_unreaped_even_if_lazy_succeeds`; `crates/ironafs-rx-lab/src/mount/limit/tests.rs` `final_diagnostics_ignore_sink_failure_and_preserve_exit_status` | local 47, local 48, local 49 | Caught (local run on macOS Arm64, 2026-12-30) |
| P50 | Idle child exit succeeds only on `DeviceEnd` or `Destroy` with `closing_clean == true` and `writes_accepted == true` (F97f). | `crates/ironafs-rx-lab/src/mount/tests.rs` `mount::tests::f97f_child_success_requires_a_clean_device_end_and_accepted_writes` | local 41; hosted `E-clean-exit` | Caught (local run on macOS Arm64, 2026-12-30; GitHub Actions run `52810754360`) |
| P51 | Shutdown follows one order: re-arm helper, close owner and UDP socket before at most one owed ordinary reply, purge staged callbacks and ACKs, and bound held idle closing (F48–F50, F97a–F97f, F98a). | `crates/ironafs-rx-lab/src/mount/tests.rs` `mount::tests::f97b_helper_rests_then_bounds_held_idle_closing`; `crates/ironafs-rx-lab/src/mount/adapter/tests.rs` `mount::adapter::tests::f97c_f97d_stop_checks_time_after_close_and_closes_once`; `crates/ironafs-client/src/owner/tests.rs` `f97a_latched_signal_blocks_queued_ack_and_callback_until_purge` | local 42, local 43; `signal-turn-dispatch` ([2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md)) | Caught (local run on macOS Arm64, 2026-12-30; #663 macOS Arm64 run) |
| P52 | The single production clock crate (`ironafs-clock`) samples all three clocks and detects awake-clock failures during boot waits before accepting a signal (#497, #498). | `crates/ironafs-clock/src/driver/tests.rs` `driver::tests::boot_wait_detects_awake_failure_before_accepting_a_signal` | local 44 | Caught (local run on macOS Arm64, 2026-12-30) |
| P53 | Pre-1970 timestamps are refused with `EIO` in `fuse_attr` replies without stopping the mount and encoded signed in `statx` (#503). | `crates/ironafs-fuse/src/driver/direct/tests.rs` `driver::direct::tests::negative_lookup_and_getattr_refuse_with_eio_and_keep_serving` | local 45 | Caught (local run on macOS Arm64, 2026-12-30) |
| P54 | Existing binding, crossing, exact-range, symlink, listing and FUSE codec rules (F4–F17, F20–F33, F40–F47, F62–F71) still hold after `SortedMap` and `DirectSession` changes. | `crates/ironafs-fuse/src/session/tests.rs` `session::tests::a_no_reply_request_with_a_pending_id_is_refused` (plus F4–F71 suites in `ironafs-client`, `ironafs-fuse`, `ironafs-rx-lab`) | local 50; recorded guards in `tests/planted-defects.txt` | local 50 and 90 of 91 recorded guards caught (local run on macOS Arm64, 2026-12-30); line 325 repeat: see above; full suites passed (CI run `52815019316`) |
| P55 | With the real nonblocking `/dev/fuse` opener, a ready request that withdraws before `read` returns `WouldBlock`, returns the driver to idle service and serves the next request (F93). | `crates/ironafs-rx-lab/src/mount/tests/kernel/withdrawal.rs` `mount::tests::kernel::withdrawal::withdrawn_ready_request_returns_driver_to_idle_before_next_request` | hosted `withdrawal`, `receive-without-poll` | Caught (GitHub Actions run `52810754360`); passed on 4 Linux systems (CI run `52815019316`) |
| P56 | On a real kernel mount running idle service, clean outside unmount succeeds with reaped child and detach, while `SIGTERM` and a rejected device write fail and detach (F97g; six unreachable rows stay model-decided). | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs` `mount_lab_clean_unmount_reaps_child_and_detaches`, `mount_lab_sigterm_is_a_failed_run_and_detaches`, `mount_lab_rejected_device_write_fails_after_outside_unmount` | hosted `E-clean-exit`, `clean-unreaped-zombie`, `A-sigterm-as-success`, `B-rejected-write-as-device-end` (model rows: local 31, 41) | Caught (GitHub Actions run `52810754360`; local 31, 41 on macOS Arm64, 2026-12-30); passed on 4 Linux systems (CI run `52815019316`) |
| P57 | Real-kernel mark cutoff and parent-death tests run on idle-service `RunMode::Lab` (idle, post-idle-answer, busy and pending crossing), proving child exit, detach and namespace teardown (F59, F60). | `crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs` `mount_lab_mark_ends_idle_child_and_detaches`, `mount_lab_mark_ends_child_after_idle_answer_and_detaches`, `mount_lab_parent_death_ends_idle_child_and_releases_namespace`, `mount_lab_parent_death_ends_child_after_idle_answer_and_releases_namespace`; `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs` `mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches`, `killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount`, `sending_mark_ends_a_pending_crossing_and_detaches` | hosted `C-cutoff-exit-1`, `D-delay-parent-eof`, `G-early-child-abort-250ms`, `H2-process-holds-namespace`, `H3-early-child-abort-1s`, `H4a-busy-request-exits`, `H4b-crossing-request-exits`, `H5-zombie-thread-holds-namespace`, `H6-lose-final-250ms` | Caught (GitHub Actions run `52810754360`); passed on 4 Linux systems (CI run `52815019316`) |
| P58 | Outside forced-lazy detach (`umount --force --lazy`, flags `3`) frees a held reader with `EIO` (also with server dead) while leaving a sibling mount intact (F98e), and buffered zero-lifetime pages stay readable after abort (F98f); parent F98b–F98d stand in P65–P69. | Outside hosted kernel measurement of `/usr/bin/umount --force --lazy` and FM26 buffered control (review evidence, not tracked in-crate tests; [2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md)) | hosted failing controls `control-no-force`, `control-detach-sibling`, `control-abort-before-prime` (12 of 12 caught across 4 systems) | Passed 60 of 60 rounds and caught 12 of 12 controls across 4 Linux systems (GitHub Actions run `52810754360`) |
| P59 | Receiving `DESTROY` with a callback reply staged drops the queued callback reply and closes the socket before writing the `DESTROY` reply (amended `first-read-only-mount.md` §10.5 row F97h). | `crates/ironafs-rx-lab/src/mount/adapter/tests/sockets.rs` `f97h_destroy_closes_the_socket_before_the_device_reply`, `f97h_fresh_evidence_sends_the_callback_held_before_destroy`; `crates/ironafs-client/src/owner/tests.rs` `f97h_stale_evidence_direct_shutdown_purges_queued_ack_and_callback` | local 116 (`shutdown-ignored`), local 117 (`destroy-before-close`), local 118 (`callback-refused-before-queue`) | local 117 and local 118 caught (local run on macOS Arm64, 2026-12-30); local 116 repeat: see above; tests passed (CI run `52815019316`) |
| P60 | `MountRunner::stop` retains live handle and lookup holds for owed `release`/`forget` (reaching `(0, 0)`) or drops them when the runner drops after the final reply (F97d). | `crates/ironafs-client/src/mount/tests.rs` `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop`; `crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs` `f97d_runner_drop_follows_the_final_reply_without_resetting_wire_counts` | local 119 (`stop-latch`), local 120 (`release`), local 121 (`forget`) | Caught (local run on macOS Arm64, 2026-12-30); tests passed (CI run `52815019316`) |
| P61 | Independent external network cut (F61, including test machine suspended across end) and real-server recordings on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`. | **Owed by the run** (see below). Real-server loss measurement is not a condition of a run (`ADR 0015`, "Prerequisites": "That measurement is no condition of a run, and its record opens no gate"). | Owed by the run (external cut) | Pending lab execution |
| P62 | Three secondary edge cases: calling `MountRunner::stop` directly in `CheckedAnswer`/`CheckedReplacement` (unreachable from `serve_direct`), real-adapter ingress count exhaustion (covered at owner layer) and saving `deadline_checked` on one-volume owner refusal. | Not a condition of the lab run. None is an unmet requirement of ADR 0015 ("Prerequisites") or `first-read-only-mount.md` §5.10–§5.11; owner-layer count exhaustion is proved by `f96a_exhaustion_during_stop_beats_ordinary_shutdown_without_wrapping` and `f96a_failed_ingress_samples_suppress_the_owed_reply`. | None | Recorded in section 5 |
| P63 | Fixed startup safety storage charges requested bytes before `try_reserve_exact`, reconciles excess capacity, refuses start and refunds prior charges on shortage, and refuses re-funding or post-funding callback replacement (#662). | `crates/ironafs-budget/src/tests.rs` `fixed_capacity_is_charged_before_allocation_and_excess_is_refused`; `crates/ironafs-fuse/src/driver/direct/tests.rs` `startup_refuses_each_driver_reservation_and_returns_prior_charges`; `crates/ironafs-client/src/owner/tests.rs` `safety_funding_refuses_used_closed_and_stopped_owners`, `funded_owner_refuses_to_replace_its_callback_storage`; `crates/ironafs-rx-lab/src/mount/helper.rs` `watchdog_refuses_startup_without_room_for_shared_state`; `crates/ironafs-rx-lab/src/mount/stop/tests.rs` `stop_watch_charge_includes_counts_and_padding`; `crates/ironafs-rx/src/machine/tests.rs` `machine_refuses_second_safety_installation`; `crates/ironafs-rx/tests/it/acceptor.rs` `acceptor_refuses_second_safety_installation` | local 51, 52, 53, 54, 55, 56, 57, 58 | Caught (local run on macOS Arm64, 2026-12-30) |
| P64 | Safety paths operate at the byte-account ceiling: reserved 4,096th FUSE slot, non-allocating `LOOKUP` validation, 16-byte terminal workspace, `OpenError::Allocation` distinct from 4,096 identity exhaustion, and fixed watchdog exiting 125 on gone helper or abandoned device (#662). | `crates/ironafs-fuse/src/driver/direct/tests.rs` `direct_ingress_keeps_a_token_for_release`, `direct_loop_writes_terminal_success_and_refusal_from_the_startup_workspace`; `crates/ironafs-rx/src/machine/tests.rs` `each_open_reservation_can_fail_without_spending_an_identity`; `crates/ironafs-client/src/owner/listing/tests/prepared.rs` `last_identity_opens_and_the_next_open_reports_exhaustion`; `crates/ironafs-rx-lab/src/mount/helper.rs` `signalling_a_gone_helper_exits_with_125` | local 59, 60, 61, 62, 63 | Caught (local run on macOS Arm64, 2026-12-30) |
| P65 | Timed parent polls child exit without blocking, requests `SIGKILL` before `umount --force --lazy`, runs bounded ordinary then lazy detach, fails on late exit, timeout or post-end proof, names unreaped commands and preserves exit 1 on stderr failure (F98b, F98c). | `crates/ironafs-rx-lab/src/mount/parent/tests/cutoff.rs` `f98b_unreapable_child_at_mark_requests_kill_before_forced_detach_without_waiting`; `crates/ironafs-rx-lab/src/mount/parent/tests/cutoff_budget.rs` `f98b_cutoff_mount_table_proof_finishing_after_end_is_late`; `crates/ironafs-rx-lab/src/mount/parent/tests/ordinary_detach.rs` `models_without_times_fail_after_ordinary_detach_times_out_and_lazy_succeeds`; `crates/ironafs-rx-lab/src/mount/parent/tests/process.rs` `f98c_late_exit_and_early_helper_failure_fail_despite_timely_detach` | local 64, 65, 66, 67; hosted `H7-skip-parent-sigkill` | Caught (local run on macOS Arm64, 2026-12-30; GitHub Actions run `52810754360`) |
| P66 | Before every detach the parent parses the whole `/proc/self/mountinfo` table, refuses replaced, moved, stacked or child-bearing mounts, leaves sibling mounts alone and reports unconfirmed detach if post-mount identification fails (F98d). | `crates/ironafs-rx-lab/src/mount/parent/tests/mount_table.rs` `f98d_moved_mount_id_refuses_detach_and_names_path`, `f98d_child_mount_below_recorded_id_refuses_detach`, `f98d_replaced_mount_id_refuses_detach`, `post_mount_identify_failure_names_target_and_reports_unconfirmed` | local 68, 69, 70, 71 | Caught (local run on macOS Arm64, 2026-12-30) |
| P67 | Before opening `/dev/fuse` or spawning the child, the parent parses `/proc/self/status` `SigIgn:` and refuses to start if `SIGCHLD` is ignored or the field is missing or malformed. | `crates/ironafs-rx-lab/src/mount/parent/tests/process.rs` `mount::parent::tests::process::sigchld_disposition_check_accepts_only_unignored_valid_mask` | local 72 | Caught (local run on macOS Arm64, 2026-12-30) |
| P68 | On a parent clock fault or boot doubt, cutoff triggers, boot doubt or past end drops the lab-end cap while keeping the 10 s awake bound, failed wait/sample runs one nonblocking `final_look`, and `WaitBudget` finishes ordinary detach across clock faults and regressions (F98b, F98c). | `crates/ironafs-rx-lab/src/mount/parent/tests/cutoff.rs` `f98b_boot_doubt_drops_lab_cap_and_keeps_awake_bound`, `f98b_failed_sample_or_wait_at_trigger_kills_starts_force_checks_once_and_reports`; `crates/ironafs-rx-lab/src/mount/parent/tests/ordinary_detach.rs` `f98c_late_boot_mark_adopts_larger_elapsed_measured_by_awake`, `f98c_regressed_awake_falls_back_to_boot_on_slow_poll`, `models_without_times_fail_on_a_clock_error_or_awake_doubt_during_wait` | local 73, 74, 75, 76, 77 | Caught (local run on macOS Arm64, 2026-12-30) |
| P69 | The child's own boot-clock mark cutoff is proved distinct from parent `SIGKILL` using an earlier child mark, continuous liveness within 250 ms of the mark and a `SIGSTOP` held-reply case for parent `SIGKILL`. | `crates/ironafs-rx-lab/src/mount/tests/kernel/cutoff.rs` `mark_cuts_off_startup_idle_calls_and_owed_replies` (plus `lab.rs` and `lab_shutdown.rs` mark cases) | hosted `C-cutoff-exit-1`, `G-early-child-abort-250ms`, `H1-mark-watcher-no-cutoff`, `H3-early-child-abort-1s`, `H4a-busy-request-exits`, `H4b-crossing-request-exits`, `H6-lose-final-250ms`, `H7-skip-parent-sigkill` | Caught (GitHub Actions run `52810754360`); passed on 4 Linux systems (CI run `52815019316`) |

### Owed by the run

Only the closed lab run itself can show **P61**:

- **The external network cut (F61)** (`first-read-only-mount.md` §5.11 points 5
  and 7): armed before startup on an independent clock outside the test
  machine, set after the sending mark and before the end limit with margin for
  clock-relation error, drift and boot-clock step, and shown to block traffic
  including while the test machine is suspended across the end.
- **Operational lab rules (P43, ADR 0015 "Prerequisites"):** owner approval
  for each run, network isolation from all hosts outside the lab, synthetic
  data only, one anonymous context, one or two named RW volumes on the one
  named fileserver, and a per-run host UUID thrown away after the run.
- **Real-server observations** on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`
  (traffic only to the two named endpoints, no packet after the cut or end,
  idle answered and unanswered server calls, listing-kind counts). Real-server
  loss measurement is explicitly not a condition of a run and opens no gate
  (ADR 0015, "Prerequisites").

## 4. Kernel cases and hosted plants

### Linux kernel cases in CI (run `52815019316`)

CI run `52815019316` passed all jobs on the same tree as
`4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (alongside full local
`cargo xtask check` on macOS Arm64, exit 0, 4,450 tests;
[2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md)).
The `os-linux` matrix runs on four systems: Ubuntu 24.04 x86-64, Ubuntu 24.04
Arm64, Ubuntu 26.04 x86-64 and Ubuntu 26.04 Arm64 (each with both glibc and
musl ABI/OS lanes, plus glibc 2.28 on x86-64 and Arm64 for `ironafs-os`).

On the four glibc systems, all 58 multi-system lab-mount kernel cases in
`crates/ironafs-rx-lab/src/mount/tests/kernel/` passed, and the 59th case
(`idle::mount_lab_quiet_minute_stays_within_idle_budget`) passed on Ubuntu
24.04 x86-64 (the one lane where CI runs it). All native `ironafs-os` tests
(including `linux_poll_read`, `linux_poll_mount`, `linux_mount` and
`poll_mount_wakes_for_real_device_requests`), all `ironafs-fuse` kernel mount
tests, `o_nonblock_matches_target_fcntl_header` (across all eight native
glibc/musl lanes) and `check-abi` passed.

| Group (count) | Kernel cases in `mount::tests::kernel::` | Systems |
|---|---|---|
| Isolation, mount hygiene and watchdog (9) | `helper_ends_self_open`, `outside_unmount`, `dead_child_leaves_no_mount`, `isolation_is_checked`, `mount_ends_before_accounts`, `mount_warning_is_required`, `child_spawn_failure_detaches_mount`, `already_mounted_target_is_refused`, `replacement_mount_is_left_alone` | All 4 |
| Cutoff and parent death on models (6) | `cutoff::late_or_doubtful_detach_finishes_cleanup_and_fails_the_run`, `cutoff::refuses_invalid_handoffs_before_start_and_aborts_without_a_core`, `cutoff::mark_cuts_off_startup_idle_calls_and_owed_replies`, `cutoff::destroy_reply_is_subject_to_the_mark`, `cutoff::outside_unmount_observes_the_last_request_and_run_verdict`, `cutoff::parent_death_ends_idle_busy_and_blocked_child_with_helper_alive` | All 4 |
| Idle-service `RunMode::Lab` loopback and crossing (6) | `lab::lab_notice_follows_validation`, `lab::mount_lab_answers_a_fileserver_call_while_idle`, `lab::mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches`, `lab::killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount`, `lab::mount_lab_crosses_to_the_second_model_over_loopback`, `lab::sending_mark_ends_a_pending_crossing_and_detaches` | All 4 |
| Idle-service `RunMode::Lab` shutdown and watchers (8) | `lab_shutdown::mount_lab_sigterm_is_a_failed_run_and_detaches`, `lab_shutdown::mount_lab_rejected_device_write_fails_after_outside_unmount`, `lab_shutdown::mount_lab_mark_ends_idle_child_and_detaches`, `lab_shutdown::mount_lab_mark_ends_child_after_idle_answer_and_detaches`, `lab_shutdown::mount_lab_parent_death_ends_idle_child_and_releases_namespace`, `lab_shutdown::mount_lab_parent_death_ends_child_after_idle_answer_and_releases_namespace`, `lab_shutdown::mount_lab_watcher_failure_serves_nothing`, `lab_shutdown::mount_lab_clean_unmount_reaps_child_and_detaches` | All 4 |
| Nonblocking FUSE withdrawal (1) | `withdrawal::withdrawn_ready_request_returns_driver_to_idle_before_next_request` | All 4 |
| Quiet-minute idle cost (1) | `idle::mount_lab_quiet_minute_stays_within_idle_budget` (241 returns, ~20–34 ms owner-thread CPU vs 50 ms limit) | Ubuntu 24.04 x86-64 only |
| Two-volume crossing (9) | `crossing::crossed_model_lists_reads_and_keeps_links`, `crossing::crossed_entrances_keep_linux_parents`, `crossing::both_locations_precede_roots_and_replacements_are_requalified`, `crossing::crossing_rights_and_text_refuse_before_the_target`, `crossing::checked_refusals_and_call_failures_settle_their_own_links`, `crossing::full_holders_replay_thirty_two_edges_and_refuse_the_next`, `crossing::crossed_handles_replay_and_release_independently`, `crossing::an_uncertain_crossed_open_write_ends_the_mount`, `crossing::a_reached_incarnation_difference_finishes_only_its_handle` | All 4 |
| Acceptance, listing kinds, large reads and links (19) | `acceptance::listings_keep_kernel_order`, `acceptance::f80_nested_kernel_commands_get_kinds_within_call_bounds`, `acceptance::f87_kernel_listing_continues_after_one_lost_kind_request`, `acceptance::file_sizes_match_digests`, `acceptance::small_reads_fetch_each_content_octet_once`, `acceptance::middle_read_crosses_four_mib`, `acceptance::oversized_file_fails_without_bytes`, `acceptance::mutations_are_refused_without_model_calls`, `acceptance::later_read_sees_changed_model_bytes`, `acceptance::follows_a_relative_link`, `acceptance::dangling_link_is_listed_but_cannot_be_opened`, `acceptance::looping_link_gets_the_kernel_error`, `acceptance::readlink_returns_exact_model_octets`, `acceptance::mount_point_is_refused_without_showing_a_link`, `acceptance::set_uid_root_gains_nothing`, `acceptance::passed_descriptor_reads`, `acceptance::silent_reads_and_interrupt_end_within_queue_bound`, `acceptance::outside_unmount_ends_slow_read`, `acceptance::busy_mount_detaches_lazily` | All 4 |

### Hosted plants (GitHub Actions run `52810754360`)

Run `52810754360` ran on `60779582a5cd4879414adff01f1282572db74016`. The landed
code (`4fdb5bb98f51c451850d93d54cdfcc47b65c8969`) differs from it only in
`crates/xtask/src/workflows/`, which no kernel test or hosted plant reads
([2026-12-30-66-lab-mount-cases.md](2026-12-30-66-lab-mount-cases.md)). All 30
hosted plants were split across four shards; every shard passed `control-start`
before planting and `control-end` after restoring, and all 30 plants failed
with their expected diagnostic (exit 101).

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

### Outside F98e and F98f measurements (GitHub Actions run `52810754360`)

The outside kernel probes for F98e (`/usr/bin/umount --internal-only
--no-canonicalize --force --lazy`) and F98f (FM26 buffered zero-attribute-lifetime
control) ran on all four Linux systems (Ubuntu 24.04 x86-64, Ubuntu 24.04
Arm64, Ubuntu 26.04 x86-64 and Ubuntu 26.04 Arm64). Each system ran 5 `held`
rounds, 5 `dead` rounds, 5 `cached` rounds and 3 failing controls:

- **60 of 60 rounds passed** across all four systems. `umount2` was issued with
  flags `3` (`MNT_FORCE | MNT_DETACH`, matching #554). The held reader received
  `EIO` without bytes (both when killed while held and when the server was
  already dead), the sibling mount stayed readable (4,096 marker bytes), and
  detach completed in about 220 to 240 ms. In `cached` rounds, primed buffered
  pages remained readable through both the open descriptor and the shared
  mapping after abort, both while the server was alive and after it exited.
- **12 of 12 failing controls caught** (`control-no-force`,
  `control-detach-sibling`, `control-abort-before-prime`, exit 1 on all four
  systems).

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

- **In-progress request, host sleep, stopped process and unread breaks
  (ADR 0015, "Prerequisites"; `first-read-only-mount.md` §5.2, §5.11).** A
  break arriving after the last drain, a server sending no break (such as
  in-place volume restore), or a sleep or process stop under 1 s can leave the
  one in-progress request answering with pre-change state. If the process stops
  or the host sleeps between claim and `write`, the reply can be written late
  with no fixed bound, because neither the awake helper nor the boot watcher
  runs while stopped or asleep.
  *What this means for the run:* keep the test host awake, treat only requests
  begun after a server change as fresh, and rely on the external network cut
  (F61) to enforce the 120 s run limit even across host suspension.
- **Dynamic memory accounting is step a only (#662, #633).** Startup safety
  tables and workspaces are funded against `PROCESS_BYTES`, but ordinary
  request, proof, listing and reply buffers, geometrically grown tables
  (`Machine`, `Owner::links`, `MountTables`), shared-pointer control blocks,
  thread bookkeeping and completion disposal (A4) are not yet charged to the
  account. No in-tree test catches an accidental allocation on a safety path
  outside the detached allocation probe patch.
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
- **F98e/F98f outside probe, direct-I/O mappings and buffered pages (#663).**
  The outside probe measures Linux and `/usr/bin/umount --force --lazy`, not
  the client's own heap-backed reply write. Mapped pages and session-end
  retirement (C15 point 2, L4 point 2, C18 point 7) are not implemented.
  *What this means for the run:* run only in the isolated lab on synthetic data
  with no ordinary users; end fixture sessions only after detach.
- **Listing-kind cost, real cells and speed are not tested on this build.**
  `fs.inline_bulk_status` earns server promises for listed children (ADR 0015
  row 7 waits are unmeasured), and no real AFS server run or speed test has run
  on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`.
  *What this means for the run:* this run is the first real-server check of
  idle service, listing kinds, the timed parent and funded fixed storage; treat
  any unexpected stale reply or timing miss as a finding to record.
- **Secondary non-blocking limits.** `MountRunner::stop` called directly in
  `CheckedAnswer`/`CheckedReplacement` is unreachable from `serve_direct`;
  count exhaustion at the exact new-ingress boundary is tested in the owner
  rather than an adapter fixture; one-volume owner refusal repeats a stop-time
  sample (at most changing `Stale` to `TimedOut`); a late signal inside
  `Device::stopping` after a failed local write leaves `owner.stopped()` as
  `Signal` while `DirectEnded` and exit status remain `UnacceptedWrite`/failure;
  `F97d` has no external post-drop witness of `MountTables`; `RLIMIT_NPROC`
  watcher counts share the user namespace; `o_nonblock_matches_target_fcntl_header`
  requires a C compiler (passes in CI's native Linux lanes). None allows stale
  data or a late send.

## 6. Validity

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

Build with the exact command and toolchain at the top of this page and confirm
program SHA-256
`eebe5da4b0085eb7ade53221879b54af72bf977ff5daf87abe0d848e9ed9ec5a`.
Decision: see [Review](#review).

## Review

@@REVIEW@@

## 7. Local fault appendix

### Local plants 1 to 77 (macOS Arm64, 2026-12-30)

All 77 local plants ran on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (local
run on macOS Arm64, 2026-12-30). Each plant was applied alone in an isolated
copy after a passing control run (exit 0), tested with `cargo nextest run
--offline --locked --retries 0 --no-tests fail`, and restored afterwards.
All 77 of 77 plants were caught (exit 100).

| # | Property | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 1 | P01 | `crates/ironafs-client/src/owner/transport.rs` | Invert initiator-direction routing in `route_read` so incoming and outgoing frames swap paths | `transport::closed_admission_counts_only_valid_starts_as_no_service` | Caught (100) |
| 2 | P02 | `crates/ironafs-client/src/owner.rs` | Skip context and wire-permit equality check when checking an outgoing connection | `exchange::null_permission_changes_apply_to_both_kinds` | Caught (100) |
| 3 | P03 | `crates/ironafs-client/src/owner.rs` | Open callback admission on any server kind instead of fileserver connections only | `transport::closed_admission_counts_only_valid_starts_as_no_service` | Caught (100) |
| 4 | P04 | `crates/ironafs-client/src/owner/listing.rs` | Replace the first-root fence with the ordinary call fence, disabling the single first-contact repeat | `mount::crossings::two_volume_start_survives_first_contact` | Caught (100) |
| 5 | P05 | `crates/ironafs-client/src/owner.rs` | Return early on `Close::ServiceLost` without recording service loss or closing admission | `owner::tests::callback_service_loss_retires_the_open_file_connection` | Caught (100) |
| 6 | P06 | `crates/ironafs-client/src/owner/calls.rs` | Compare only the suspect count and ignore the admission period when fencing a file ticket | `owner::transport::tests::publication_fences_the_ticket_period_even_with_the_same_count_and_link` | Caught (100) |
| 7 | P07 | `crates/ironafs-client/src/owner/transport.rs` | Skip `before_drop` counting before classifying or dropping incoming packets | `transport::receive_counts_identity_question_near_misses` | Caught (100) |
| 8 | P08 | `crates/ironafs-client/src/owner/transport.rs` | Bypass the closed-admission guard in `route_read` so incoming packets pass while admission is closed | `transport::closed_admission_counts_only_valid_starts_as_no_service` | Caught (100) |
| 9 | P09 | `crates/ironafs-client/src/owner.rs` | Raise `CLOSE_BOUND` from 50 ms to 60 s so overdue closing does not veto location work | `exchange::late_closing_vetoes_location_even_after_policy_recovers` | Caught (100) |
| 10 | P11 | `crates/ironafs-client/src/mount.rs` | Ignore `self.stopped()` in `check_idle` before claiming a held reply | `mount::tests::f97d_stop_after_passed_check_discards_the_reservation_without_end` | Caught (100) |
| 11 | P12 | `crates/ironafs-rx/src/acceptor.rs` | Skip local-endpoint equality check on `EmptyReceive` evidence during idle `prepare` | `acceptor_idle::idle_guard_rejects_evidence_from_another_local_endpoint` | Caught (100) |
| 12 | P12 | `crates/ironafs-client/src/owner/transport.rs` | Withhold the eligible idle link from `Acceptor::prepare` so idle replies are never prepared | `idle::a33_idle_answers_after_completion_and_retires_the_watermark_with_the_link` | Caught (100) |
| 13 | P14 | `crates/ironafs-client/src/owner/idle.rs` | Remove `OwnerStop::Rebind` from the terminal-stop classification | `idle::f97_stop_latch_precedes_wait_failure_and_terminal_rebind_beats_both` | Caught (100) |
| 14 | P15 | `crates/ironafs-client/src/owner/transport.rs` | Clear the high-flag bits (`0xf0`) from `SUSPECT_DATA_FLAGS` so high-flag acceptor DATA goes uncounted | `transport::receive_counts_data_with_initiator_or_high_flags` | Caught (100) |
| 15 | P16 | `crates/ironafs-client/src/owner/transport.rs` | Omit `idle_change()` when `receive_at` observes a socket receive error | `idle::loss_is_separate_from_failure_of_the_receive_return_sample` | Caught (100) |
| 16 | P17 | `crates/ironafs-client/src/owner/idle.rs` | Widen the 1 s socket-gap threshold in `Idle::gap` to 10 s | `idle::boot_doubt_clears_evidence_and_restarts_the_reference` | Caught (100) |
| 17 | P18 | `crates/ironafs-client/src/owner/idle.rs` | Skip counting the first stop cause in the idle owner | `idle::change_and_time_count_each_event_once_even_between_periods` | Caught (100) |
| 18 | P19 | `crates/ironafs-client/src/owner/transport.rs` | Suppress returning `NotSentCause::SocketGap` when first DATA lacks fresh empty-receive evidence | `idle::clock_gap_dates_empty_before_receive_and_rechecks_each_first_guard` | Caught (100) |
| 19 | P20 | `crates/ironafs-client/src/owner/calls.rs` | Skip the fresh empty-receive check at claim for requests holding fileserver tickets | `owner::transport::tests::f92_claim_requires_fresh_empty_even_with_uncrossed_count` | Caught (100) |
| 20 | P21 | `crates/ironafs-rx/src/acceptor.rs` | Use `AwakeDeadline` instead of `BootDeadline` for idle reply 60 s expiry | `acceptor_idle::idle_guard_expires_at_boot_deadline_across_suspend` | Caught (100) |
| 21 | P22 | `crates/ironafs-rx/src/acceptor.rs` | Stamp rolling reply quotas at prepare time instead of `at.max(prepared.attempt.at)` | `owner::transport::tests::send_limit::idle_reply_quotas_start_at_the_socket_attempt` | Caught (100) |
| 22 | P27 | `crates/ironafs-client/src/owner/idle_wait.rs` | Return `IdleStep::ReadDevice` instead of failing on an unsupported mount-wait transport | `idle_wait::f94_unsupported_refuses_before_device_receive` | Caught (100) |
| 23 | P27 | `crates/ironafs-client/src/owner/idle_wait.rs` | Sample the clock before checking `PauseOutcome::ClockFailed` so the lab mark outranks pause clock failure | `idle_wait::f96b_pause_clock_fault_outranks_the_lab_mark` | Caught (100) |
| 24 | P31 | `crates/ironafs-client/src/owner/listing.rs` | Disable reuse of an existing open connection in the listing owner | `mount::model::connections_are_kept` | Caught (100) |
| 25 | P32 | `crates/ironafs-client/src/owner/kinds.rs` | Treat the first kind-call silence as a second silence and immediately set the skip memo | `mount::adapter::tests::f76_f80_f87_nested_model_pages_measure_calls_and_recover_after_one_silence` | Caught (100) |
| 26 | P32 | `crates/ironafs-client/src/owner/kinds.rs` | Restrict unsent local kind-call handling to `NotSentCause::Closed`, mishandling `SocketGap` | `owner::kinds::tests::socket_gap_ends_kind_work_without_a_record_or_retirement` | Caught (100) |
| 27 | P33 | `crates/ironafs-client/src/owner/calls.rs` | Retire the connection on matched aborts as well as transport failures | `listing::reuse::an_on_time_abort_or_reply_keeps_its_connection_after_a_late_verdict` | Caught (100) |
| 28 | P34 | `crates/ironafs-client/src/owner/calls.rs` | Ignore `bad_discard` so a malformed crossed first-root reply is repeated | `mount::crossings::two_volume_start_does_not_repeat_a_malformed_crossed_root` | Caught (100) |
| 29 | P35 | `crates/ironafs-client/src/mount.rs` | Return after `tables.end_request()` before settling deferred file-connection retirement | `mount::crossings::forgetting_a_refused_crossing_retires_its_file_connection` | Caught (100) |
| 30 | P36 | `crates/ironafs-client/src/owner.rs` | Omit delivering `clock_fault` to the Rx acceptor on an owner clock fault | `owner::transport::tests::f96a_clock_fault_ends_both_rx_roles_before_closing` | Caught (100) |
| 31 | P36 | `crates/ironafs-fuse/src/driver/direct.rs` | Write owed replies even when the stop cause is terminal | `driver::direct::tests::f96a_terminal_stop_and_terminal_escalation_discard_a_held_reply` | Caught (100) |
| 32 | P37 | `crates/ironafs-client/src/owner/kinds.rs` | Skip the pre-batch ticket drain before issuing a listing-kind call | `owner::kinds::tests::f84_f90_child_packet_in_last_drain_crosses_the_page_ticket` | Caught (100) |
| 33 | P38 | `crates/ironafs-client/src/owner/transport.rs` | Exempt any nonempty initiator body instead of only the exact `IDENTITY_QUESTION` | `mount::verdicts::server_repeat_only_refuses` | Caught (100) |
| 34 | P39 | `crates/ironafs-client/src/owner/calls.rs` | Double `DRAIN_LIMIT` from 1,024 to 2,048 receives | `mount::verdicts::drains_are_bounded` | Caught (100) |
| 35 | P41 | `crates/ironafs-client/src/owner/calls.rs` | Convert `NotSentCause::SocketGap` into `NoReplyCause::Closed` on a startup repeat | `owner::calls::tests::socket_gap_stays_unsent_on_a_startup_repeat` | Caught (100) |
| 36 | P42 | `crates/ironafs-client/src/owner/listing.rs` | Skip the pre-request idle drain before starting a mount request | `mount::idle::limited_mount_discards_matching_idle_file_data_on_the_kept_connection` | Caught (100) |
| 37 | P45 | `crates/ironafs-client/src/owner/calls.rs` | Lower `SOCKET_WAIT_MARGIN` from 10 ms to 0 ms so `poll_read` runs near due timers | `owner::calls::tests::wait_read::step2_and_step3_saved_only_near_due_blocks_socket_wait` | Caught (100) |
| 38 | P48 | `crates/ironafs-client/src/owner/send_limit.rs` | Ignore boot-doubt changes in the send-limit clock guard | `owner::transport::tests::send_limit::lab_boot_regression_and_doubt_each_require_cutoff` | Caught (100) |
| 39 | P48 | `crates/ironafs-client/src/owner/transport.rs` | Skip deadline and freshness recheck at the checked socket's newer sample for an idle answer | `owner::transport::tests::send_limit::idle_answer_refuses_at_the_checked_sockets_newer_sample` | Caught (100) |
| 40 | P48 | `crates/ironafs-net/src/udp4.rs` | Drop the post-attempt clock sample in `Udp4::send_checked` | `udp4::tests::a_checked_send_samples_around_one_attempt_even_on_interruption` | Caught (100) |
| 41 | P50 | `crates/ironafs-rx-lab/src/mount.rs` | Count `StopCause::Signal` alongside `DeviceEnd` and `Destroy` as a clean child exit | `mount::tests::f97f_child_success_requires_a_clean_device_end_and_accepted_writes` | Caught (100) |
| 42 | P51 | `crates/ironafs-rx-lab/src/mount/helper.rs` | Return from `GuardedDevice::stopping` without re-arming the awake helper | `mount::tests::f97b_helper_rests_then_bounds_held_idle_closing` | Caught (100) |
| 43 | P51 | `crates/ironafs-client/src/mount.rs` | Omit calling `close_mount_transport` during `MountRunner::stop` | `mount::adapter::tests::f97c_f97d_stop_checks_time_after_close_and_closes_once` | Caught (100) |
| 44 | P52 | `crates/ironafs-clock/src/driver.rs` | Return `Waited::Signalled` before sampling all three clocks in `Driver::wait` | `driver::tests::boot_wait_detects_awake_failure_before_accepting_a_signal` | Caught (100) |
| 45 | P53 | `crates/ironafs-fuse/src/reply.rs` | Convert negative pre-1970 timestamps via `unsigned_abs` instead of returning `NegativeTimestamp` | `driver::direct::tests::negative_lookup_and_getattr_refuse_with_eio_and_keep_serving` | Caught (100) |
| 46 | P29 | `crates/ironafs-rx/src/machine.rs` | Allow one extra connection identity past `IDENTITIES` (4,096) | `machine::lifecycle::identity_bound_counts_closed_pairs_before_drawing` | Caught (100) |
| 47 | P49 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Clamp remaining boot time to at least one poll step so cutoff detach can step past boot end | `mount::parent::tests::cutoff::f98b_hung_force_command_stops_at_each_bound_and_names_unreaped` | Caught (100) |
| 48 | P49 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Clamp remaining awake detach budget to at least one poll step | `mount::parent::tests::ordinary_detach::f98c_ordinary_umount_timeout_fails_and_names_unreaped_even_if_lazy_succeeds` | Caught (100) |
| 49 | P49 | `crates/ironafs-rx-lab/src/mount/limit.rs` | Map `RunVerdict::Failed` to `ExitCode::SUCCESS` | `mount::limit::tests::final_diagnostics_ignore_sink_failure_and_preserve_exit_status` | Caught (100) |
| 50 | P54 | `crates/ironafs-fuse/src/session.rs` | Skip duplicate-pending-ID rejection for `BATCH_FORGET` (opcode 41) | `session::tests::a_no_reply_request_with_a_pending_id_is_refused` | Caught (100) |
| 51 | P63 | `crates/ironafs-budget/src/lib.rs` | Skip charging allocator excess capacity in `Account::allocate` | `tests::fixed_capacity_is_charged_before_allocation_and_excess_is_refused` | Caught (100) |
| 52 | P63 | `crates/ironafs-fuse/src/driver/direct.rs` | Reserve zero entries instead of `MAX_HANDLES` when funding `DirectStorage` | `driver::direct::tests::startup_refuses_each_driver_reservation_and_returns_prior_charges` | Caught (100) |
| 53 | P63 | `crates/ironafs-client/src/owner.rs` | Allow `Owner::with_safety` on an already-stopped owner | `owner::tests::safety_funding_refuses_used_closed_and_stopped_owners` | Caught (100) |
| 54 | P63 | `crates/ironafs-client/src/owner/idle.rs` | Allow `with_idle_service` to replace callback storage after safety funding | `owner::tests::funded_owner_refuses_to_replace_its_callback_storage` | Caught (100) |
| 55 | P63 | `crates/ironafs-rx-lab/src/mount/helper.rs` | Reserve zero slots instead of 1 for `WatchdogStorage` shared state | `mount::helper::tests::watchdog_refuses_startup_without_room_for_shared_state` | Caught (100) |
| 56 | P63 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Charge only `size_of::<StopWatch>()` and omit `Arc` counts and alignment padding | `mount::stop::tests::stop_watch_charge_includes_counts_and_padding` | Caught (100) |
| 57 | P63 | `crates/ironafs-rx/src/machine.rs` | Allow a second `Machine::with_safety` installation | `machine::tests::machine_refuses_second_safety_installation` | Caught (100) |
| 58 | P63 | `crates/ironafs-rx/src/acceptor.rs` | Allow a second `Acceptor::with_safety` installation | `acceptor::acceptor_refuses_second_safety_installation` | Caught (100) |
| 59 | P64 | `crates/ironafs-fuse/src/session.rs` | Stop reserving the 4,096th pending FUSE slot for serial terminal and malformed replies | `driver::direct::tests::direct_ingress_keeps_a_token_for_release` | Caught (100) |
| 60 | P64 | `crates/ironafs-fuse/src/reply.rs` | Bypass the startup 16-byte terminal reply workspace when writing terminal replies | `driver::direct::tests::direct_loop_writes_terminal_success_and_refusal_from_the_startup_workspace` | Caught (100) |
| 61 | P64 | `crates/ironafs-rx/src/machine.rs` | Report `OpenError::Bound` instead of `OpenError::Allocation` when map reservation fails | `machine::tests::each_open_reservation_can_fail_without_spending_an_identity` | Caught (100) |
| 62 | P64 | `crates/ironafs-client/src/owner.rs` | Skip `identities_spent()` before growing `Owner::links` | `owner::listing::tests::prepared::last_identity_opens_and_the_next_open_reports_exhaustion` | Caught (100) |
| 63 | P64 | `crates/ironafs-rx-lab/src/mount/helper.rs` | Skip exiting 125 when signalling a gone watchdog helper | `mount::helper::tests::signalling_a_gone_helper_exits_with_125` | Caught (100) |
| 64 | P65 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Skip calling `child.kill()` on timed-parent cutoff | `mount::parent::tests::cutoff::f98b_unreapable_child_at_mark_requests_kill_before_forced_detach_without_waiting` | Caught (100) |
| 65 | P65 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Accept a cutoff mount-table detach proof finished after the boot end limit | `mount::parent::tests::cutoff_budget::f98b_cutoff_mount_table_proof_finishing_after_end_is_late` | Caught (100) |
| 66 | P65 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Ignore `timed_out` on confirmed ordinary detach so an untimed run passes after timeout | `mount::parent::tests::ordinary_detach::models_without_times_fail_after_ordinary_detach_times_out_and_lazy_succeeds` | Caught (100) |
| 67 | P65 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Treat child exit as always observed before the sending mark | `mount::parent::tests::process::f98c_late_exit_and_early_helper_failure_fail_despite_timely_detach` | Caught (100) |
| 68 | P66 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Ignore a recorded mount ID that moved to another path in `/proc/self/mountinfo` | `mount::parent::tests::mount_table::f98d_moved_mount_id_refuses_detach_and_names_path` | Caught (100) |
| 69 | P66 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Ignore a child mount whose `parent_id` equals the recorded mount ID | `mount::parent::tests::mount_table::f98d_child_mount_below_recorded_id_refuses_detach` | Caught (100) |
| 70 | P66 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Accept a replaced or stacked mount at the target path as a match | `mount::parent::tests::mount_table::f98d_replaced_mount_id_refuses_detach` | Caught (100) |
| 71 | P66 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Suppress writing unconfirmed-detach diagnostics when post-mount identification fails | `mount::parent::tests::mount_table::post_mount_identify_failure_names_target_and_reports_unconfirmed` | Caught (100) |
| 72 | P67 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Shift `SIGCHLD_BIT` by 17 instead of `17 - 1` when checking `SigIgn:` | `mount::parent::tests::process::sigchld_disposition_check_accepts_only_unignored_valid_mask` | Caught (100) |
| 73 | P68 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Keep the lab-end cap active on boot doubt instead of dropping it | `mount::parent::tests::cutoff::f98b_boot_doubt_drops_lab_cap_and_keeps_awake_bound` | Caught (100) |
| 74 | P68 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Drop `.max(elapsed)` so a late boot mark can shrink elapsed time measured by the awake clock | `mount::parent::tests::ordinary_detach::f98c_late_boot_mark_adopts_larger_elapsed_measured_by_awake` | Caught (100) |
| 75 | P68 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Drop boot-clock fallback when the awake clock regresses during a slow poll | `mount::parent::tests::ordinary_detach::f98c_regressed_awake_falls_back_to_boot_on_slow_poll` | Caught (100) |
| 76 | P68 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Ignore awake clock doubt during untimed model-mount wait | `mount::parent::tests::ordinary_detach::models_without_times_fail_on_a_clock_error_or_awake_doubt_during_wait` | Caught (100) |
| 77 | P68 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Skip the single nonblocking `final_look` after a failed sample or wait at cutoff trigger | `mount::parent::tests::cutoff::f98b_failed_sample_or_wait_at_trigger_kills_starts_force_checks_once_and_reports` | Caught (100) |

### Local plants 101 to 121 (macOS Arm64, 2026-12-30)

These 21 plants ran on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (local run
on macOS Arm64, 2026-12-30) with `cargo nextest run --offline --locked
--retries 0 --no-tests fail`. Nineteen of 21 were caught (exit 100). Plants
101 and 116 missed on the first run and were corrected for the repeat
(see section 3).

| # | Property | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 101 | P23 | `crates/ironafs-test-support/src/mount_journal/check.rs` | Clear all unreported losses on a single report instead of removing only the reported version (first run missed under `loss_q28_report_clears_only_the_loss_it_names`; corrected to the checker test) | `idle::check::tests::checker_keeps_other_losses_after_one_is_reported` | Caught in the repeat (see section 3) |
| 102 | P23 | `crates/ironafs-sim/tests/it/idle/owner.rs` | Omit counting a receive error in the finite idle model | `idle::cases::packets::loss_q28_report_or_mark_lost_and_fetch_afresh` | Caught (100) |
| 103 | P25 | `crates/ironafs-os/src/poll_mount.rs` | Allow nonzero events in the excluded fourth slot when `active == 3` | `poll_mount::tests::impossible_slots_and_unknown_bits_are_refused` | Caught (100) |
| 104 | P25 | `crates/ironafs-net/src/udp4.rs` | Swap the `device` and `udp` descriptor roles in `wait_mount_with` | `udp4::tests::wait_mount_forwards_three_roles_in_order_without_network_change` | Caught (100) |
| 105 | P25 | `crates/ironafs-rx-lab/src/mount/nonblocking.rs` | Invert the `O_NONBLOCK` bit check in `fdinfo_has_nonblocking` | `mount::nonblocking::tests::fdinfo_parser_reads_octal_flags_and_rejects_malformed_or_zero_flag` | Caught (100) |
| 106 | P25 | `crates/ironafs-rx-lab/src/mount/nonblocking.rs` | Drop the `!defined(__DEFINED_ssize_t)` musl check from the C11 header-proof generator | `mount::nonblocking::tests::c11_proof_source_embeds_target_identity_and_o_nonblock_checks` | Caught (100) |
| 107 | P25 | `crates/ironafs-rx-lab/src/link.rs` | Accept `Ok(false)` in `require_nonblocking_device` instead of refusing a blocking device | `link::tests::require_nonblocking_device_accepts_set_and_rejects_clear_or_unreadable` | Caught (100) |
| 108 | P25 | `crates/ironafs-rx-lab/src/link.rs` | Map quiet `MountPoll::TimedOut` to `WaitMount::Interrupted` | `link::tests::map_mount_poll_translates_quiet_timeout_ready_and_interrupted` | Caught (100) |
| 109 | P26 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Acquire the `wakers` mutex before latching `StopWatch::fire` | `mount::stop::tests::stop_watch_latches_before_collecting_wakers` | Caught (100) |
| 110 | P26 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Stop after waking the first registered waker in `StopWatch::fire` | `mount::stop::tests::stop_watch_latches_wakes_registered_wakers_once_and_enforces_bound` | Caught (100) |
| 111 | P26 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Drop the removed waker while still holding the `StopWatch` mutex in `deregister` | `mount::stop::tests::deregister_and_full_register_drop_wakers_after_releasing_mutex` | Caught (100) |
| 112 | P26 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Skip the wake-byte fallback in `WakeByteGuard::drop` when a waker unwinds | `mount::stop::tests::stop_close_and_drop_still_attempt_wake_byte_when_a_waker_unwinds` | Caught (100) |
| 113 | P26 | `crates/ironafs-rx-lab/src/mount/stop.rs` | Classify `WouldBlock` in `write_one_byte` as `StopWrite::Closed` instead of `Coalesced` | `mount::stop::tests::full_buffer_coalesces_without_closing_writer` | Caught (100) |
| 114 | P40 | `crates/ironafs-client/src/owner/transport.rs` | Bypass `check_lab_send` in `Owner::send_once` (A12) | `owner::transport::tests::send_limit::lab_owner_refuses_wrong_role_address_and_port_before_the_transport` | Caught (100) |
| 115 | P40 | `crates/ironafs-net/src/udp4.rs` | Match only the peer IP address and ignore port in `checked_send` (A13) | `udp4::tests::a_checked_send_refuses_wrong_address_wrong_port_and_late_time` | Caught (100) |
| 116 | P59 | `crates/ironafs-client/src/owner.rs` | Return early on `Close::Shutdown` without closing admission or retiring links (`shutdown-ignored`; first run planted `finish_close`'s `acceptor.purge`, which was masked by link retirement in `close`) | `owner::tests::f97h_stale_evidence_direct_shutdown_purges_queued_ack_and_callback` | Caught in the repeat (see section 3) |
| 117 | P59 | `crates/ironafs-fuse/src/driver/direct.rs` | Submit the `DESTROY` reply before stopping the core and closing the socket (`destroy-before-close`) | `mount::adapter::tests::sockets::f97h_destroy_closes_the_socket_before_the_device_reply` | Caught (100) |
| 118 | P59 | `crates/ironafs-client/src/owner/transport.rs` | Withhold the idle link from `Callbacks::Idle::read` so incoming callbacks are refused before queueing (`callback-refused-before-queue`) | `mount::adapter::tests::sockets::f97h_fresh_evidence_sends_the_callback_held_before_destroy` | Caught (100) |
| 119 | P60 | `crates/ironafs-client/src/mount.rs` | Skip `owner.request_stop_resolved(cause)` in `MountRunner::stop` (`stop-latch`) | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100) |
| 120 | P60 | `crates/ironafs-client/src/mount.rs` | Skip `tables.release` in `MountRunner::release` (`release`) | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100) |
| 121 | P60 | `crates/ironafs-client/src/mount.rs` | Skip `tables.forget` in `MountRunner::forget` (`forget`) | `mount::tests::f97d_stop_keeps_holds_for_owed_release_or_runner_drop` | Caught (100) |

### Linux container plants 201 to 210 (Linux Arm64 container without a network, 2026-12-30)

These 10 Linux-only plants ran on `4fdb5bb98f51c451850d93d54cdfcc47b65c8969`
in a Linux Arm64 container without a network (2026-12-30) with `cargo nextest
run --offline --locked --retries 0 --no-tests fail`. Nine of 10 were caught.
Plant 209 failed to compile on the first run and was corrected for the repeat
(see section 3).

| # | Property | File | Fault in words | Deciding test | Result |
|---|---|---|---|---|---|
| 201 | P25 | `crates/ironafs-os/src/linux_poll_mount.rs` | Allow a 0 ms timeout in `poll_fds` | `linux_poll_mount::tests::kernel::native_wrapper_refuses_out_of_range_intervals` | Caught |
| 202 | P25 | `crates/ironafs-os/src/linux_poll_mount.rs` | Poll the device descriptor in the stop slot of `poll_fds` | `linux_poll_mount::tests::kernel::closed_stop_reports_hangup` | Caught |
| 203 | P25 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Clear `O_NONBLOCK` in `open_nonblocking_rw` | `mount::linux::tests::nonblocking_opener_sets_flag_returns_would_block_and_keeps_mode_across_aliases` | Caught |
| 204 | P25 | `crates/ironafs-rx-lab/src/link.rs` | Discard the `require_nonblocking_device` error in `MountLink::new` | `link::mount_link_new_rejects_blocking_device_and_accepts_nonblocking_alias` | Caught |
| 205 | P43 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Refuse `ChildIds` only when both UID and GID are zero instead of either | `mount::linux::tests::zero_uid_or_gid_is_refused` | Caught |
| 206 | P43 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Accept any present capability field in `check_child_status` without requiring zero (K29) | `mount::linux::tests::child_status_refuses_any_retained_privilege` | Caught |
| 207 | P43 | `crates/ironafs-rx-lab/src/mount/linux.rs` | Disable the `/proc/self/ns/mnt` outer-namespace equality check in `check_namespace` (K11) | `lab::mount_lab_refuses_outer_namespace_before_announcing_servers` | Caught |
| 208 | P43 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Always report `has_optional_fields: false` when parsing `/proc/self/mountinfo` | `mount::linux::tests::mountinfo_preserves_escaped_paths_and_detects_propagation` | Caught |
| 209 | P43 | `crates/ironafs-rx-lab/src/mount/linux/timed.rs` | Invoke `notice()` with an explicit `io::Result<()>` before `with_mount` so server endpoints print before namespace validation (first run failed to compile on unconstrained `Result` error type) | `lab::mount_lab_refuses_outer_namespace_before_announcing_servers` | Caught in the repeat (see section 3) |
| 210 | P43 | `crates/ironafs-rx-lab/src/mount/parent.rs` | Match only `entry.id == mount_id` in `inspect_mount_table`, ignoring `fuse` type and `ironafs` source | `mount::linux::tests::detach_requires_the_recorded_id_type_and_source` | Caught |
