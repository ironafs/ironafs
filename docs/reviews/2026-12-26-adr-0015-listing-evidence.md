<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR 0015: the evidence for the listing program (#90)

Class S. Part of [#90](https://github.com/ironafs/ironafs/issues/90).

[ADR 0015](../adr/0015-callback-admission.md), "Prerequisites", closes three gates to any code that opens a connection: rows 1, 1a and 2. For one program they are met "when the full evidence for their properties is recorded and reviewed on that program's own code". The program is the one of [callbacks.md](../specs/callbacks.md), 5.1.1, point 2: it lists the root of one volume in a lab and ends. This page is that record.

- **Covers:** `ironafs-rx-list` in `ironafs-rx-lab`, with `ironafs-client`, `ironafs-rx` and `ironafs-net` under it, at `3f8992c46f5ea9b1299d09e477d96ef423ac71b3` on `main`. One test is added here. The program's code does not change.
- **Covers no other build.** A later program, a mount or a change of this code needs its own evidence.
- **Opens nothing by itself.** Rows 3 to 7 stay as they are. The program runs only in a lab cut off from all other hosts, with a host UUID thrown away after the run, and each run needs the maintainer's word.

## What the program can meet

- **Servers:** one volume location server and the fileservers that the operator names. Anything else on the lab network is a stranger.
- **Its own shape:** one process, one thread, one IPv4 socket, one listing, then the end. It is anonymous and keeps nothing.
- **What it does not have,** and the ADR therefore does not ask of it: cached entries, reusable grants, a mount, a reload of the configuration, the wider callback service, rxkad and the host's FIPS switch.

The policy never changes during a run. The tests of the owner change it all the same.

## Row 1: points 1 to 6 hold in every order of events

Tests are named without their module. Two of them carry most orders:

- **The walk,** `seeded_steps_keep_every_connection_call_and_ticket_within_the_rules`: 2,000 scripts of 240 steps, each step judged by a model of the rules.
- **The mixes,** `every_mix_of_refusal_cancel_clock_deadline_and_silence_ends_a_call_in_the_one_order`: 1,344 combinations of causes that fall together.

| Point | Shown by |
|---|---|
| 1. An incoming connection has no credential context and is never taken for ours | By construction: the answering side holds an endpoint, a call number and a reply, no context, and has no operation that starts a call. `initiator_data_is_unmatched_and_close_purges_completion_ack`, `wrong_control_endpoint_or_direction_does_not_end_the_reply` |
| 2. Every connection the client opens is permitted at that moment | Row 1a below |
| 3. Admission opens with the first permitted fileserver connection, and with nothing else | The walk. `refusal_table_orders_each_action_and_datagram`, `clean_service_loss_leaves_location_permitted`, `closed_admission_counts_only_valid_starts_as_no_service` |
| 4. Admission closes when nothing is permitted to anyone, and for nothing else | The walk: loss of the service, change of policy, shutdown, and the end of a connection, which closes nothing. `null_permission_changes_apply_to_both_kinds`, `effective_policy_controls_each_server_kind` |
| 5. A closing runs to its end before anything opens again | The walk, with a later policy inside a closing. The mixes, with closings in time and late. `late_closing_vetoes_location_even_after_policy_recovers`, `closing_counts_cut_prefixes_until_admission_is_closed`, `foreign_tickets_are_stale_after_local_refusal_cancel_and_time_checks` |
| 6. What peers send can only lower trust | The walk checks the count of possible server calls after every step, and that an answer leaves only while admission is open and one of our calls to that server is live. `before_drop_counts_possible_starts_except_the_exact_question`, `incoming_candidate_refused_before_attempt_does_not_commit`, `the_identity_answer_is_the_accepted_one_octet_for_octet`, `both_questions_have_the_recorded_shape` |

## Row 1a: point 2 for servers of every kind, also while admission is closed

| Property | Shown by |
|---|---|
| Nothing is handed to the transport on a connection that is not permitted | The walk judges each datagram. `each_ack_form_obeys_its_send_fence`, `handoff_checks_generation_and_closing_on_prepared_action` |
| Every connection that is no longer permitted ends | The walk and the mixes. `each_policy_and_shutdown_cut_settles_once`, `location_permit_never_returns_to_a_fenced_connection` |
| The program's own end: after any outcome both connections are closed and nothing is sent | The `root_` tests of the client and the `run_` tests of the program, against model servers |

## Row 2: a closing always ends, within its bound

| Property | Shown by |
|---|---|
| It ends within 50 ms, or refuses everything from then on | The walk reaches both ends. `closing_uses_the_same_bound_at_open_and_finish`, `begin_and_take_finish_an_overdue_closing_first` |
| The clock fails or steps back in it | The walk and the mixes. `failed_closing_entry_retires_location_before_finish`, `failed_closing_entry_after_an_exhausted_count_faults_the_acceptor`, `a_failed_finish_sample_faults_the_acceptor` |
| The count of possible server calls is exhausted | `exhausting_the_suspect_count_drops_the_read_and_latches_the_fence`, `an_exhausted_count_outranks_the_end_of_a_call_at_the_same_read` |
| No listing leaves once a closing has begun | The `publication_` tests of the client. `run_refuses_output_if_the_clock_fails_after_listing_acceptance` |

## The whole program

- **In one process,** with model servers and a scripted clock: `seeded_troubles_leave_every_run_within_the_rules` runs 2,000 listings with up to three troubles each. `run_lists_names_after_acknowledging_first_contact_and_split_reply` replays the order in which two recorded servers made first contact.
- **On real sockets,** in a Linux container without a network: `process_lists_on_one_socket_and_reports_success_failures_and_closed_stdout`, and `process_under_a_strangers_flood_lists_rightly_or_refuses_and_never_answers_it`.
- **The socket itself** was measured on Linux in [its own record](2026-12-26-90-net-udp4.md).

EXECUTED at `edfdf8fb14554a63d7efba512e16cfe266e9a6a7`, which is the commit above with the new test: all 114 tests of the client pass on macOS Arm64. In the Linux container the 39 tests of the program's crate pass, and so do the two on real sockets.

## Each test fails on a planted fault

The ADR asks this of every test. Faults were planted in the four crates one at a time, each a change of one line made by a script in random order: a comparison turned round, a condition dropped, a call removed, a number changed. For tests that no such fault broke, a fault was aimed at the rule the test names.

EXECUTED at `3f8992c4`, on macOS Arm64 but for the last row:

| Tests | Number | Broken by a fault of the script | By an aimed fault | Neither |
|---|---|---|---|---|
| `ironafs-client` and `ironafs-rx-lab` | 156 | 148 | 7 | 1 |
| `ironafs-rx` and `ironafs-net` | 108 | 99 | 8 | 1 |
| The new test | 1 | | 1 | |
| `ironafs-rx-lab`, Linux only | 3 | | 3 | |

- **The two without a fault test no code of ours, and are not counted as evidence.** `the_answer_differs_from_the_stock_one_only_where_the_page_says` compares two recorded samples. `the_closed_port_is_reported_to_a_socket_that_asks` checks the operating system.
- **The three on Linux.** The clock test fails when the system's awake clock cannot be read. Both process tests fail when the program skips its first argument.
- Two further Linux tests of `ironafs-net` run on request. They measure the operating system's socket, not the program, and are not counted here.

### The faults that no test caught

| Script | Ran, of all | A test failed | Only a time limit | No test failed |
|---|---|---|---|---|
| `ironafs-client` and `ironafs-rx-lab` | 512 of 590 | 442 | 3 | 67 |
| `ironafs-rx` and `ironafs-net` | 519 of 618 | 472 | 3 | 44 |

The others did not compile or were not reached in the time given.

Of the 111 that no test caught at first:

- **One was a real gap.** When a wait reports a failed clock, the owner ends the call. No test held it to that. `failed_wait_ends_the_call_though_every_sample_is_good` now does, and it alone fails when the line is removed.
- **15** in `ironafs-rx` fail tests of the client or the program, which the first run on that crate did not include. Nine of them are in the check for possible server calls.
- **Two** fail on Linux: the skipped argument above, and a full send buffer reported as sent, which the socket's record covers.
- **93 remain.** Each was read against the code (INSPECTED). None can put a wrong name into a listing, send on a connection that is not permitted, or keep a closing from ending in this program:
  - checks made a second time: another check on the same path gives the same refusal;
  - starting values that are overwritten, and numbers that only have to differ;
  - how long an idle turn waits, by a millisecond or a turn;
  - which of two errors is named when both hold, and counters that only the report shows;
  - limits of memory that one run never nears, and empty slots kept longer, which can only refuse more;
  - the program's last closing, at a point where every connection is already closed.

## What this does not show

- **No real server has been asked by this program.** The model servers follow recordings of one server release. What another release does is unknown.
- **A second run against a server that still knows the client's address** is not measured. It may be slow or fail. Each lab run therefore starts from the same saved state of the servers.
- **Strangers.** The flood test shows a right listing or a refusal under a load that one other process can make. The bound for any load is row 3, which stays closed.
- **The decoders** of the location, status, data and directory replies are not part of these rows. Their evidence is in the records of [the read calls](2026-12-26-483-read-calls.md), [the directory decoder](2026-12-26-56-directory-decoder.md) and [the listing](2026-12-26-90-listing.md).

## Consistency pass

Commit: edfdf8fb14554a63d7efba512e16cfe266e9a6a7

`cargo xtask reuse-report 3f8992c46f5ea9b1299d09e477d96ef423ac71b3..edfdf8fb14554a63d7efba512e16cfe266e9a6a7`, floor 40, cap 5: five definitions, all in tests, one line for each.

- [new] crates/ironafs-client/tests/it/exchange.rs:695 - failed_wait_ends_the_call_though_every_sample_is_good	fn	25570..26289 | Rank 59 at crates/ironafs-client/tests/it/exchange.rs:676 - doubt_at_a_poll_ends_the_call_without_a_wait. Cut 67. Compared doubt_at_a_poll_ends_the_call_without_a_wait, where the sample before the wait is in doubt. Here every sample is good and only the wait reports the failed clock; a reply that arrives after it must not count.
- [extends] crates/ironafs-client/tests/it/script.rs:185 - Time	struct	5396..5514 | No ranked match. Cut 0. Adds one flag to the scripted integration clock: whether its next wait reports a failed clock.
- [extends] crates/ironafs-client/tests/it/script.rs:198 impl(Time) new	fn	5613..5942 | Rank 120 at crates/ironafs-client/src/owner/tests.rs:39 impl(Site) new. Cut 144. Starts the new flag unset. Compared Site::new, the unit tests' fixture, which has no scripted clock.
- [new] crates/ironafs-client/tests/it/script.rs:223 impl(Time) fail_next_wait	fn	6416..6509 | Rank 63 at crates/ironafs-client/tests/it/script.rs:282 impl(Clock,for,Time) wait. Cut 9. Compared Time::scripted and Time::clear beside it, which change the queue of samples. A wait's outcome is no sample, so it has a flag of its own.
- [extends] crates/ironafs-client/tests/it/script.rs:282 impl(Clock,for,Time) wait	fn	8196..8457 | Rank 117 at crates/ironafs-client/src/owner/transport/tests.rs:326 impl(Clock,for,FailsSecond,<,'_,>) wait. Cut 4. Reports the one failed wait that a test asked for, and otherwise calls SeededClock::wait as before. Compared FailsSecond::wait in the unit tests, which only forwards.
