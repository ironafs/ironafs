<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR 0015: the evidence for the listing program (#90)

Class S. Part of [#90](https://github.com/ironafs/ironafs/issues/90).

[ADR 0015](../adr/0015-callback-admission.md), "Prerequisites", closes three gates to any code that opens a connection: rows 1, 1a and 2. For one program they are met "when the full evidence for their properties is recorded and reviewed on that program's own code". The program is the one of [callbacks.md](../specs/callbacks.md), 5.1.1, point 2: it lists the root of one volume in a lab and ends. This page is that record.

- **Covers:** `ironafs-rx-list` in `ironafs-rx-lab`, with `ironafs-client`, `ironafs-rx` and `ironafs-net` under it, at `3f8992c46f5ea9b1299d09e477d96ef423ac71b3` on `main`. This change adds tests. It does not change the program's code.
- **Covers no other build.** A later program, a mount or a change of this code needs its own evidence. `main` has already moved on: `d58dcc82` (#577) changes how `ironafs-client` lists. A build from there is not covered, so the lab run builds the program from `3f8992c4`.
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
| 3. Admission opens with the first permitted fileserver connection, and with nothing else | The walk. `closed_admission_counts_only_valid_starts_as_no_service`: closed at the start, after a location connection opens, after a refused fileserver connection and after a closing |
| 4. Admission closes when nothing is permitted to anyone, and for nothing else | The walk: loss of the service, a policy taken away, shutdown, and the end of a connection, which closes nothing. From an open admission: `denying_anonymous_access_closes_open_admission`, `requiring_fips_closes_open_admission`, `each_policy_and_shutdown_cut_settles_once`. What closes nothing: `null_permission_changes_apply_to_both_kinds` |
| 5. A closing runs to its end before anything opens again | The walk, with a later policy inside a closing. The mixes, with closings in time and late. `late_closing_vetoes_location_even_after_policy_recovers`, `location_permit_never_returns_to_a_fenced_connection`, `closing_counts_cut_prefixes_until_admission_is_closed`. A ticket from before the closing is refused after it: `a_ticket_from_before_closing_is_refused_after_admission_reopens` |
| 6. What peers send can only lower trust | The walk checks the count of possible server calls after every step, and that an answer leaves only while admission is open and one of our calls to that server is live. `before_drop_counts_possible_starts_except_the_exact_question`, `incoming_candidate_refused_before_attempt_does_not_commit`, `the_identity_answer_is_the_accepted_one_octet_for_octet`, `both_questions_have_the_recorded_shape` |

## Row 1a: point 2 for servers of every kind, also while admission is closed

| Property | Shown by |
|---|---|
| Nothing is handed to the transport on a connection that is not permitted | The walk judges each datagram. `each_ack_form_obeys_its_send_fence`, `handoff_checks_generation_and_closing_on_prepared_action` |
| Every connection that is no longer permitted ends | The walk and the mixes. `each_policy_and_shutdown_cut_settles_once`, `location_permit_never_returns_to_a_fenced_connection`. After a closing that failed or came too late: `an_unclean_closing_retires_the_location_connection` |
| The program's own end: after any outcome both connections are closed and nothing is sent | The `root_` tests of the client and the `run_` tests of the program, against model servers |

## Row 2: a closing always ends, within its bound

| Property | Shown by |
|---|---|
| It ends within 50 ms, or refuses everything from then on | The walk reaches both ends. `closing_uses_the_same_bound_at_open_and_finish`, `begin_and_take_finish_an_overdue_closing_first`, `an_unclean_closing_retires_the_location_connection` |
| The clock fails or steps back in it | The walk and the mixes. `failed_closing_entry_retires_location_before_finish`, `failed_closing_entry_after_an_exhausted_count_faults_the_acceptor`, `a_failed_finish_sample_faults_the_acceptor` |
| The count of possible server calls, or of admission periods, is exhausted | `exhausting_the_suspect_count_drops_the_read_and_latches_the_fence`, `an_exhausted_count_outranks_the_end_of_a_call_at_the_same_read`, `admission_period_uses_the_last_value_then_fails_closed` |
| No listing leaves once a closing has begun | The `publication_` tests of the client. `run_refuses_output_if_the_clock_fails_after_listing_acceptance` |

## The other inputs, events and failures

The rules are in [rx.md](../specs/rx.md), 5.7, 5.10 and Q1, and in [seams-and-scheduling.md](../specs/seams-and-scheduling.md), 5.4.

| What happens | Shown by |
|---|---|
| **A server's own calls.** The two identity questions are answered | `run_lists_names_after_acknowledging_first_contact_and_split_reply` |
| Procedure 205, "forget everything", is dropped without a word and counted | `run_drops_procedure_205_silently_and_counts_it` |
| Any possible server call makes the listing's tickets stale. During the last check nothing is routed or answered | `publication_drain_counts_hints_and_pre_lookup_drops_without_routing`, `exhausting_the_suspect_count_drops_the_read_and_latches_the_fence` |
| **Limits of our answers:** at most twice the octets of the question, with the one stated exception | `service_shape_and_wire_send_budget_are_bounded`, `identity_quota_applies_even_when_two_replies_fit_the_byte_budget` |
| One identity answer and four replies in a second to an address, 552 octets | `rolling_count_and_identity_limits_survive_port_generation_and_period`, `per_address_packet_quota_is_independent_of_byte_quota`, `peer_byte_budget_refuses_before_packet_count_is_full` |
| 32 answers in a second to all, checked again at the send | `global_rate_can_fill_between_start_and_prepare` |
| A repeated or old question gets no second run | `ready_overlap_then_lost_ack_and_restart_commit_only_at_attempt`, `attempt_error_spends_and_commits_and_pending_result_blocks_mutation`, `clock_fault_retires_ready_candidate_without_erasing_prior_watermark` |
| An answer ends after 60 s. After doubt about the clock, none starts for a second | `expiry_and_boot_doubt_have_exact_boundaries`, `a_clock_that_goes_back_ends_calls_and_waits_one_second`, `quotas_and_waits_use_boot_time_and_expiry_uses_awake_time`, `a_missing_start_or_pre_send_sample_faults_the_acceptor` |
| The server aborts its own call | `initiator_abort_matches_before_body_and_preserves_only_used_numbers` |
| Our call to that server dies of silence at the very read that brings its question | `silence_at_the_read_sample_ends_the_callback_sponsor` |
| **Our own packets.** The time after a send is late or cannot be read | `failed_send_stamp_has_a_fixed_late_verdict`, `regressed_or_missing_send_clock_faults_both_roles` |
| The system reports an error, or has no room | `uncertain_send_repeats_the_bytes_but_cannot_sponsor_a_reply`, `would_block_rechecks_before_redrawing_a_serial`, `blocked_retry_uses_writable_or_backoff_and_a_new_serial` |
| A call fails after its packet left: the connection is not used again | `handed_failure_retires_the_connection` |
| Less than 50 ms of the listing's time are left when a request is due to leave. The call ends and nothing is sent | `run_hands_off_at_fifty_milliseconds_but_refuses_inside_the_margin` |
| The call is cancelled before anything left | `a_call_cancelled_before_begin_is_unsent` |
| **The loop.** A flood, or a timer that falls due, does not hold back other work | `peer_flood_yields_at_read_batch_and_runs_due_work_first`, `a_delay_ack_due_during_a_read_ends_the_batch`, `an_idle_poll_waits_at_most_one_millisecond` |
| **The start.** The host UUID cannot be drawn, or the first reading of the clock fails. Nothing is sent and nothing is printed | `run_refuses_failed_clock_and_random_draw_without_output` |
| **The clocks:** a failed read, a step back, a suspend, a jump of the wall clock, the order of what ends a wait | The `clock::` tests of the program, one of them on the real clocks of Linux |

## The whole program

- **In one process,** with model servers and a scripted clock: `seeded_troubles_leave_every_run_within_the_rules` runs 2,000 listings with up to three troubles each. `run_lists_names_after_acknowledging_first_contact_and_split_reply` replays the order in which two recorded servers made first contact.
- **On real sockets,** in a Linux container without a network: `process_lists_on_one_socket_and_reports_success_failures_and_closed_stdout`, now with that recorded first contact too (the ping before the first question, our two answers, a reply in two parts), and `process_under_a_strangers_flood_lists_rightly_or_refuses_and_never_answers_it`.
- **The socket itself** was measured on Linux in [its own record](2026-12-26-90-net-udp4.md).

EXECUTED at `a55fc8865f56e3f4b3ba9d3808d03b4561ae4e95`, the commit with the new tests:

- macOS Arm64: `cargo xtask check` ends with exit 0, with 3,301 tests passed and 2 skipped. Neither of the two concerns this program: one is a helper process of the simulator's tests, the other needs an installed secret scanner. Among those that passed are the 282 tests of the four crates: `ironafs-client` 129, `ironafs-rx-lab` 45, `ironafs-rx` 99, `ironafs-net` 9.
- Linux 7.1.4 (Arm64), in containers without a network: all 283 plain tests of the four crates pass. That is the same 282 and one on the real clocks. The two whole runs on real sockets pass too, and so do the two of `ironafs-net` that measure the system's socket.

## Each test fails on a planted fault

The ADR asks this of every test. A script made every fault it could in the four crates by changing one line: a comparison turned round, a condition dropped, a call removed, a number changed. Each was planted alone. For tests that no such fault broke, a fault was aimed at the rule the test names.

EXECUTED on macOS Arm64 but for the last two rows. The first runs were at `3f8992c4`. The faults that they had not reached, that no test caught or that only ran into a time limit were planted again at `a55fc886`, against the tests of all four crates. The program is the same at both.

| Tests | Number | Broken by a fault of the script | By an aimed fault | Neither |
|---|---|---|---|---|
| `ironafs-client` and `ironafs-rx-lab` | 174 | 163 | 10 | 1 |
| `ironafs-rx` and `ironafs-net` | 108 | 99 | 8 | 1 |
| `ironafs-rx-lab`, Linux only | 3 | 2 | 1 | |
| `ironafs-net`, Linux only | 2 | 1 | 1 | |

- **The two without a fault test no code of ours, and are not counted as evidence.** `the_answer_differs_from_the_stock_one_only_where_the_page_says` compares two recorded samples. `the_closed_port_is_reported_to_a_socket_that_asks` checks the operating system.
- **The five on Linux.** The clock test fails when the system's awake clock cannot be read. Both process tests fail when the program skips its first argument. Of the two of the socket, `a_datagram_refused_for_room_never_arrives` fails when a full send buffer is reported as sent. `a_send_without_a_route_is_an_error_and_the_next_one_leaves` fails, and the other passes, when every other system error of a send is reported as a full buffer.

### The faults that no test caught

| Faults the script made | Do not compile | A test fails on macOS | Only on Linux | No test fails |
|---|---|---|---|---|
| 1,208 | 177 | 966 | 2 | 63 |

The two on Linux are the skipped argument, and a full send buffer reported as sent, which `a_datagram_refused_for_room_never_arrives` catches.

At `3f8992c4` the tests had missed more. Among those faults were real gaps: rules of this page that no test held. The new tests of this change hold them.

**63 remain.** Each was read against the code (INSPECTED). They are named here by file and line, so that a reader can judge them:

| What the fault does | Number | Where |
|---|---|---|
| Nothing that an input can show: a check made a second time, a starting value that is overwritten, a number that only has to be the same everywhere | 32 | `ironafs-client`: `owner.rs` 192, 206, 355; `owner/calls.rs` 214, 262, 401, 458, 461; `owner/transport.rs` 94, 124, 143, 149 (two), 181, 221, 271, 273, 299, 319. `ironafs-rx-lab`: `clock.rs` 111; `listing.rs` 195, 196 (two), 237. `ironafs-rx`: `acceptor.rs` 26; `machine.rs` 96, 214, 272, 343, 407; `machine/call.rs` 214; `machine/types.rs` 237 |
| Something only in a state that this program cannot reach, such as a second call at the same time | 16 | `ironafs-client`: `owner.rs` 115; `owner/calls.rs` 430; `owner/transport.rs` 102, 203 (two), 204 (two), 206, 313. `ironafs-rx-lab`: `listing.rs` 279. `ironafs-rx`: `acceptor.rs` 25, 28, 473; `machine.rs` 171, 488 (two) |
| Costs a little memory or keeps an empty slot longer, within the stated limits | 8 | `ironafs-client`: `owner/transport.rs` 319. `ironafs-rx`: `acceptor.rs` 296, 413, 450, 507, 582; `machine.rs` 102; `machine/counts.rs` 32 |
| Refuses sooner, never later | 3 | `ironafs-rx`: `acceptor.rs` 169, 384; `acceptor/service.rs` 111 |
| Names the other of two true causes | 1 | `ironafs-client`: `owner.rs` 447 |
| Reads the clock once more or once less | 3 | `ironafs-client`: `owner/transport.rs` 179. `ironafs-rx-lab`: `listing.rs` 219, 220 |

**The last three are not harmless by construction, so here is what they do.**

- `listing.rs` 219 leaves out the program's own closing at its end, and 220 the finish of it. By then the listing is accepted or refused, both connections have ended and nothing more is sent. What is lost is two readings of the clock, or one. If only such a reading had failed, the program would have refused a listing that it now prints. The reading after them is still made and still checked.
- `transport.rs` 179 can read the clock once more after a send that was already refused. The refusal stands. If the extra reading fails, the client refuses more.

None of the 63 puts a wrong name into a listing, sends on a connection that is not permitted, or keeps a closing from ending in this program.

## What this does not show

- **No real server has been asked by this program.** The model servers follow recordings of one server release. What another release does is unknown.
- **A server with more than one address.** The client answers a server's call only when it comes from the address and port that our own call went to. A fileserver that calls back from another of its addresses gets no answer, its call counts as a stranger's, and the listing fails. The lab's servers have one address each.
- **A second run against a server that still knows the client's address** is not measured. It may be slow or fail. Each lab run therefore starts from the same saved state of the servers.
- **Strangers.** The flood test shows a right listing or a refusal under a load that one other process can make. The bound for any load is row 3, which stays closed.
- **The 50 ms bound of a closing** is shown with scripted clocks. Its length on a real Linux machine was not measured. A closing that takes longer refuses everything, as row 2 asks.
- **Where the faults ran.** The sweep ran on macOS Arm64, the program's own system is Linux. The crates' logic is the same code on both. What differs is the socket and the clocks, and those have the Linux tests above.
- **One refusal skips the last check.** When the directory's rights deny the listing, or leave it open, the program says so without reading the socket once more for a server's call. It prints no name either way. What can be out of date is the reason it gives. `d58dcc82` (#577) repairs this for later builds.
- **The decoders** of the location, status, data and directory replies are not part of these rows. Their evidence is in the records of [the read calls](2026-12-26-483-read-calls.md), [the directory decoder](2026-12-26-56-directory-decoder.md) and [the listing](2026-12-26-90-listing.md).

## Review

- `claude-code:claude-opus-5-6` wrote this page and the first new test. `codex:gpt-6.2-sol` wrote the other tests. Claude and GPT wrote the contract. So the seats are Gemini's and GLM's.

| Round | Seat | What | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1 | `gemini:gemini-4-neon-high`, with the repository, read-only | the first text of this page and its one test, at `301b473f` | FAIL 2/6/0; security FAIL |
| 2 | `gemini:gemini-4-neon-high`, a new session | the page written anew, all tests of this change, the 63 remaining faults one by one against the code, and the notes, at `9a93cced` | FAIL 0/1/2; security PASS |
| 3 | `gemini:gemini-4-neon-high`, a new session | the repairs of round 2 and the whole page again, at `d36dd072` | PASS 0/0/2; security PASS |
| 3 | `glm:glm-5.3`, effort max, with the repository, read-only | the whole page, its tests and 33 of the remaining faults against the code, at `d36dd072` | PASS 0/0/2; security PASS |
| 4 | `gemini:gemini-4-neon-high`, a new session | what changed after round 3, with the join of `main`, at `5827b902` | PASS 0/0/2; security PASS |

These verdicts are uncalibrated on IronAFS for a page of evidence.

**Round 1.** It found no defect in the program. It found that the page claimed too much:

1. The page called all faults that no test caught harmless. Fifteen of them broke rules that no test held: a location connection permitted again inside a closing, server calls handled during the last check, and others. One more rule had no test, that a closing which failed leaves no connection open. Tests hold all of these now, and each was seen to fail on its fault.
2. Three rows named tests that did not show them. The rows name others now, and three tests are new: a policy that denies anonymous access, one that requires FIPS mode, and a ticket from before a closing.
3. Procedure 205 had no test, and the recorded first contact had not run on real sockets. Both have now. The limits of our answers, the send results and the clocks were tested but not named here. They have a section of their own.
4. The counts of tests did not agree with each other, faults that do not compile were mixed with faults not reached, and the limits on addresses, on Linux and on time were not stated. The tests were counted again, the rest of the faults was run, and the limits are listed.
5. The consistency notes lacked their writer and checker, and three did not name what they extend.

**Round 2.** All eight are answered, and none of the 63 judgments was found wrong. The major was about the notes: five had the wrong label, and their checker was not named. The minors: the table of planted faults left out the two Linux tests of the socket, and the text on `listing.rs` 219 counted one reading of the clock too few. All are corrected. For one of the two Linux tests a fault was planted for this, and it fails.

**Round 3.** Both pass. Gemini's two: the table counted the skipped argument as an aimed fault, and the sentence on the two tests of the socket did not say which fault breaks which test. GLM's two: the 50 ms that must be left before a request is sent, and a host UUID that cannot be drawn, each had a test but no row here. All four are corrected. GLM reached its limit of turns while reading and gave its verdict when the session was resumed. It listed what it had taken from the judgments without opening the code: about half of the remaining faults, all of which Gemini had checked in round 2.

After these verdicts `main` (`d58dcc82`, #577) was joined into this change. The page says since then that a build from there is not covered. At the join, `50652c66`, `cargo xtask check` ends with exit 0 on macOS Arm64 (3,325 passed, the same 2 skipped). A wrong reason for the two skipped tests was corrected too.

**Round 4.** The join lost no test. Two minors, both corrected: the notes below still gave positions and counts from before the join, and the new row on the 50 ms spoke of every packet, where the rule holds for requests only.

## Consistency pass

Commit: 50652c6609dacd8531ea271ff7be207c938dfa5d

`cargo xtask reuse-report d58dcc826f34920c274da5404481ed75394f5aeb..50652c6609dacd8531ea271ff7be207c938dfa5d`, floor 40, cap 5: 45 definitions, all in tests, one line for each. `codex:gpt-6.2-sol` and `claude-code:claude-opus-5-6` wrote the notes; `gemini:gemini-4-neon-high` checked every line against the code and the report at `9a93cced` and found five wrong labels, which are corrected. After the join the report was made again. The best candidate of each note stayed the same, and its position and count were refreshed. Four definitions of `main` appear newly among the candidates, in five places: `publication_checks_every_ticket_including_the_middle`, `nested_listing_checks_ancestor_tickets_and_the_publication_drain`, `Tree::new` and `CancelOnSample::wait`. Each was read; none does what a definition of this change does, so no label changed. The owner allows Claude and GPT to write these notes, though both have a part in the change (2026-12-25). Each line names the best ranked candidate, how many more the cap cut, and what was compared by hand.

- [extends] crates/ironafs-client/src/owner/tests.rs:19 - Socket	struct	586..719 | No ranked match. Cut 0. Extends the unit Socket fixture with the next receive's bytes. Compared the integration Script's FIFO and the existing zero-filled Received-only unit cases. One optional byte vector suffices for the single-read unit fixture. Default still supplies no datagram or prefix.
- [extends] crates/ironafs-client/src/owner/tests.rs:26 impl(Datagram,for,Socket) receive	fn	752..954 | Rank 88 at crates/ironafs-rx-lab/tests/it/listing/troubles.rs:239 impl(Datagram,for,Rough,<,'_,>) receive. Cut 6. Extends Socket::receive to copy and consume the pending prefix before returning its metadata. Compared Rough::receive and Script::receive, which pop whole queued datagrams and set metadata. Existing unit callers supply only metadata and continue to read the zero-filled owner buffer. The exhaustion test supplies bytes and their matching length.
- [new] crates/ironafs-client/src/owner/tests.rs:274 - an_unclean_closing_retires_the_location_connection	fn	8438..9703 | Rank 60 at crates/ironafs-client/src/owner/tests.rs:112 - failed_closing_entry_retires_location_before_finish. Cut 26. Compared failed_closing_entry_retires_location_before_finish, a_clean_finish_ends_a_location_call_at_its_deadline and closing_uses_the_same_bound_at_open_and_finish. The added test needs unit access to both link stores at an unclean exit after a good entry. It reuses Site, open and SeededClock.
- [new] crates/ironafs-client/src/owner/tests.rs:311 - admission_period_uses_the_last_value_then_fails_closed	fn	9705..10386 | Rank 49 at crates/ironafs-client/src/owner/transport/tests.rs:215 - closing_counts_cut_prefixes_until_admission_is_closed. Cut 20. Compared closing_counts_cut_prefixes_until_admission_is_closed and the adjacent location-retirement test. The period ceiling is set directly on the same Site owner so one close reaches the final value and one exhausts it.
- [extends] crates/ironafs-client/src/owner/transport/tests.rs:287 - exhausting_the_suspect_count_drops_the_read_and_latches_the_fence	fn	9685..10874 | Rank 51 at crates/ironafs-client/src/owner/transport/tests.rs:382 - an_exhausted_count_outranks_the_end_of_a_call_at_the_same_read. Cut 55. Extends exhausting_the_suspect_count_drops_the_read_and_latches_the_fence with a routable frame and exact drop classification. Compared an_exhausted_count_outranks_the_end_of_a_call_at_the_same_read, which retains the truncated-frame path, and queue_candidate, which also supplies a real header. Reuses encode_request and the unit Socket.
- [new] crates/ironafs-client/src/owner/transport/tests.rs:477 - the_earliest_due_time_in_either_role_is_used	fn	15665..16448 | Rank 52 at crates/ironafs-client/src/owner/transport/tests.rs:427 - a_retired_connection_refuses_only_a_reply_that_is_still_in_time. Cut 36. Compared a_retired_connection_refuses_only_a_reply_that_is_still_in_time and a_failed_finish_sample_faults_the_acceptor. They exercise one role's boundary individually. This test supplies competing role timers on each clock using queue_candidate and the existing Acceptor tick.
- [new] crates/ironafs-client/src/owner/transport/tests.rs:499 - a_sponsor_is_ineligible_as_soon_as_its_cancel_fires	fn	16450..17010 | Rank 54 at crates/ironafs-client/tests/it/fences.rs:769 - a_cancel_during_a_read_ends_the_incoming_call_before_its_datagram_is_judged. Cut 57. Compared a_cancel_during_a_read_ends_the_incoming_call_before_its_datagram_is_judged and incoming_candidate_refused_before_attempt_does_not_commit. The unit case isolates the owner choosing a sponsor immediately after an external flag fires, before another Tick.
- [extends] crates/ironafs-client/tests/it/exchange.rs:19 - crossed_first_contact_retries_once_then_publishes_current_tickets	fn	572..2371 | Rank 56 at crates/ironafs-client/tests/it/listing.rs:158 - root_retries_crossed_first_status_then_sends_one_planned_fetch. Cut 99. Extends crossed_first_contact_retries_once_then_publishes_current_tickets to check the receive queue after the answer turn. Compared root_retries_crossed_first_status_then_sends_one_planned_fetch, which asserts the complete listing RPC sequence. This assertion uses the existing Script unread count.
- [new] crates/ironafs-client/tests/it/exchange.rs:305 - a_blocked_crossed_read_retry_stays_queued	fn	10875..11525 | Rank 51 at crates/ironafs-client/tests/it/exchange.rs:19 - crossed_first_contact_retries_once_then_publishes_current_tickets. Cut 89. Compared crossed_first_contact_retries_once_then_publishes_current_tickets and would_block_rechecks_before_redrawing_a_serial. The new combination crosses an accepted read first, then blocks that call's retry and checks the receive queue while the retry remains unsent.
- [extends] crates/ironafs-client/tests/it/exchange.rs:467 - would_block_rechecks_before_redrawing_a_serial	fn	16976..18124 | Rank 52 at crates/ironafs-client/tests/it/exchange.rs:211 - completion_ack_may_leave_at_deadline_but_result_cannot. Cut 92. Extends would_block_rechecks_before_redrawing_a_serial with a reply already queued during WouldBlock. Compared completion_ack_may_leave_at_deadline_but_result_cannot and the adjacent retry test. The prior script still tests the second arbitration and new serial after the additional unread check.
- [new] crates/ironafs-client/tests/it/exchange.rs:497 - a_call_cancelled_before_begin_is_unsent	fn	18126..18782 | Rank 58 at crates/ironafs-client/tests/it/listing.rs:592 - root_refuses_before_opening_location_when_a_call_is_active. Cut 102. Compared root_refuses_before_opening_location_when_a_call_is_active, which checks open arbitration, and the pre-fired flag added to Walk::begin. The small directed case checks the yield signal, exact NotSent cause and empty writes.
- [extends] crates/ironafs-client/tests/it/exchange.rs:515 - location_permit_never_returns_to_a_fenced_connection	fn	18784..19747 | Rank 55 at crates/ironafs-client/tests/it/exchange.rs:195 - late_closing_vetoes_location_even_after_policy_recovers. Cut 96. Extends location_permit_never_returns_to_a_fenced_connection by starting Closing with ServiceLost before revocation. Compared late_closing_vetoes_location_even_after_policy_recovers and clean_service_loss_leaves_location_permitted. This test checks revocation while the original permit would otherwise survive.
- [reuses] crates/ironafs-client/tests/it/exchange.rs:540 - effective_policy_controls_each_server_kind	fn	19749..20777 | Rank 52 at crates/ironafs-client/tests/it/exchange.rs:154 - each_policy_and_shutdown_cut_settles_once. Cut 87. Reuses effective_policy, the parser that was cut out of this test, for each of its cases. Compared each_policy_and_shutdown_cut_settles_once, which changes policy on an already-open link, and the two new closing cases. The source strings, typed values and original per-kind predictions are preserved.
- [new] crates/ironafs-client/tests/it/exchange.rs:565 - effective_policy	fn	20779..22173 | Rank 66 at crates/ironafs-client/tests/it/script.rs:322 - policy. Cut 0. Moves the policy parsing body and its unchanged local `value` closure out of effective_policy_controls_each_server_kind. Compared script::policy, which sets the default values only. The original test and check_restrictive_policy_closes_admission both call the same parser and retain the same effective context.
- [reuses] crates/ironafs-client/tests/it/exchange.rs:615 - denying_anonymous_access_closes_open_admission	fn	22175..22301 | No ranked match. Cut 0. Calls check_restrictive_policy_closes_admission with the deny setting. Compared requiring_fips_closes_open_admission and the deny row in effective_policy_controls_each_server_kind. The two independent test names use the same live-closing assertions.
- [reuses] crates/ironafs-client/tests/it/exchange.rs:620 - requiring_fips_closes_open_admission	fn	22303..22423 | No ranked match. Cut 0. Calls check_restrictive_policy_closes_admission with the require setting. Compared denying_anonymous_access_closes_open_admission and the require row in effective_policy_controls_each_server_kind.
- [new] crates/ironafs-client/tests/it/exchange.rs:624 - check_restrictive_policy_closes_admission	fn	22425..23324 | Rank 56 at crates/ironafs-client/tests/it/exchange.rs:195 - late_closing_vetoes_location_even_after_policy_recovers. Cut 94. Compared late_closing_vetoes_location_even_after_policy_recovers and effective_policy_controls_each_server_kind. The former checks a late finish and the latter starts closed. This helper applies a typed restriction to a live link, then verifies the intervening refusal and later clean reopen. Both new tests use the same sequence.
- [new] crates/ironafs-client/tests/it/exchange.rs:777 - failed_wait_ends_the_call_though_every_sample_is_good	fn	28197..28916 | Rank 59 at crates/ironafs-client/tests/it/exchange.rs:758 - doubt_at_a_poll_ends_the_call_without_a_wait. Cut 87. Compared doubt_at_a_poll_ends_the_call_without_a_wait and an_idle_poll_waits_at_most_one_millisecond. The inherited case holds good samples and makes only wait fail, then offers a reply too late to win.
- [new] crates/ironafs-client/tests/it/exchange.rs:794 - an_idle_poll_waits_at_most_one_millisecond	fn	28918..29604 | Rank 49 at crates/ironafs-client/tests/it/exchange.rs:758 - doubt_at_a_poll_ends_the_call_without_a_wait. Cut 99. Compared doubt_at_a_poll_ends_the_call_without_a_wait and failed_wait_ends_the_call_though_every_sample_is_good. This positive case lets one wait end normally and measures the awake step with the existing next-read hook and Time.
- [new] crates/ironafs-client/tests/it/fences.rs:318 - a_stale_plan_does_not_start_callback_clock_doubt	fn	11545..12628 | Rank 54 at crates/ironafs-client/tests/it/listing.rs:869 - root_does_not_restart_a_crossed_planned_fetch. Cut 101. Compared root_does_not_restart_a_crossed_planned_fetch and foreign_tickets_are_stale_after_local_refusal_cancel_and_time_checks. The latter supplies a foreign ticket and checks refusal precedence. The new test checks that two valid-clock Stale paths leave a subsequent local callback eligible.
- [new] crates/ironafs-client/tests/it/fences.rs:347 - a_ticket_from_before_closing_is_refused_after_admission_reopens	fn	12630..13505 | Rank 54 at crates/ironafs-client/tests/it/exchange.rs:497 - a_call_cancelled_before_begin_is_unsent. Cut 101. Compared a_call_cancelled_before_begin_is_unsent for the precise unsent verdict pattern and foreign_tickets_are_stale_after_local_refusal_cancel_and_time_checks for the ticket fixture. The added case uses a real earlier-period proof from the same owner and a new live connection.
- [extends] crates/ironafs-client/tests/it/fences.rs:421 - publication_drain_counts_hints_and_pre_lookup_drops_without_routing	fn	15454..17565 | Rank 53 at crates/ironafs-client/tests/it/listing.rs:449 - root_refuses_crossed_fetch_and_publication_without_retry. Cut 99. Extends publication_drain_counts_hints_and_pre_lookup_drops_without_routing with a second drain containing a decodable wrong-service start. Compared root_refuses_crossed_fetch_and_publication_without_retry and the earlier wrong-generation and exact-question cases within this test. This checks the pre-lookup counters and Stale together.
- [extends] crates/ironafs-client/tests/it/script.rs:185 - Time	struct	5396..5514 | No ranked match. Cut 0. Extends Time with the inherited failed-wait flag. Compared its sample queue and SeededClock::set_failing, which also affects clock reads. This fixture must be able to leave each sample good.
- [extends] crates/ironafs-client/tests/it/script.rs:198 impl(Time) new	fn	5613..5942 | Rank 120 at crates/ironafs-client/src/owner/tests.rs:45 impl(Site) new. Cut 147. Extends Time::new to initialize the failed-wait flag unset. Compared Site::new and Draw::new. Ordinary Time callers still begin with the default clock behavior and the failed-wait case explicitly sets the flag.
- [new] crates/ironafs-client/tests/it/script.rs:223 impl(Time) fail_next_wait	fn	6416..6509 | Rank 63 at crates/ironafs-client/tests/it/script.rs:282 impl(Clock,for,Time) wait. Cut 9. Compared the consumer Time::wait, the sample-queue methods Time::scripted and Time::clear, and SeededClock::set_failing. The one-shot flag keeps sample scripting independent of the failed wait.
- [extends] crates/ironafs-client/tests/it/script.rs:282 impl(Clock,for,Time) wait	fn	8196..8457 | Rank 117 at crates/ironafs-client/src/owner/transport/tests.rs:348 impl(Clock,for,FailsSecond,<,'_,>) wait. Cut 5. Extends Time's Clock::wait with a requested one-shot failure. Compared FailsSecond::wait and SeededClock::wait. Existing Time callers still delegate and failed_wait_ends_the_call_though_every_sample_is_good opts into the failure.
- [extends] crates/ironafs-client/tests/it/transport.rs:22 - before_drop_counts_possible_starts_except_the_exact_question	fn	620..3406 | Rank 49 at crates/ironafs-client/tests/it/transport.rs:347 - an_unreadable_turn_sample_ends_the_turn_before_reading. Cut 84. Extends before_drop_counts_possible_starts_except_the_exact_question with a cut, type-only control prefix. Compared an_unreadable_turn_sample_ends_the_turn_before_reading for good versus missing receive stamps, and the existing short and non-DATA rows. Only the new row isolates the type octet on its own.
- [new] crates/ironafs-client/tests/it/transport.rs:314 - a_missing_start_or_pre_send_sample_faults_the_acceptor	fn	12455..13591 | Rank 60 at crates/ironafs-client/tests/it/exchange.rs:227 - failed_pre_sample_refuses_request_and_retains_no_ticket. Cut 101. Compared failed_pre_sample_refuses_request_and_retains_no_ticket and regressed_or_missing_send_clock_faults_both_roles. The new test measures the answering role after a missing Start or pre-send sample with valid time afterward.
- [new] crates/ironafs-client/tests/it/transport.rs:347 - an_unreadable_turn_sample_ends_the_turn_before_reading	fn	13593..14236 | Rank 60 at crates/ironafs-client/tests/it/transport.rs:607 - deadline_seen_after_an_ack_ends_the_call_before_the_next_read. Cut 92. Compared deadline_seen_after_an_ack_ends_the_call_before_the_next_read. Its check is after an ACK hand-off. This case requires yielding before the turn sends or reads when its first sample fails.
- [new] crates/ironafs-client/tests/it/transport.rs:364 - silence_at_the_read_sample_ends_the_callback_sponsor	fn	14238..15028 | Rank 57 at crates/ironafs-client/tests/it/exchange.rs:107 - failed_read_counts_once_and_ends_both_roles. Cut 93. Compared failed_read_counts_once_and_ends_both_roles and handed_failure_retires_the_connection. The new case observes a good receive sample and an expired silence timer before callback lookup with the boot deadline still ahead.
- [new] crates/ironafs-client/tests/it/transport.rs:511 - a_delay_ack_due_during_a_read_ends_the_batch	fn	19748..20466 | Rank 63 at crates/ironafs-client/tests/it/fences.rs:805 - a_cancel_during_a_failed_read_ends_the_turn. Cut 89. Compared a_cancel_during_a_failed_read_ends_the_turn and peer_flood_yields_at_read_batch_and_runs_due_work_first. This case makes only a delayed ACK due inside a short batch and asserts that the current turn yields.
- [extends] crates/ironafs-client/tests/it/walk.rs:250 impl(Walk,<,'_,>) begin	fn	7643..10123 | Rank 56 at crates/ironafs-client/src/owner/calls.rs:118 impl(<,'a,,,D,:,Datagram,>,Owner,<,'a,,,D,>) begin. Cut 3. Extends Walk::begin and its independent Read model with pre-fired flags on a fixed subset of seeds. Compared Owner::begin and the existing flag-fire branch in Walk::step. The existing caller Walk::step supplies the same begin inputs and the take oracle checks the resulting send side.
- [new] crates/ironafs-rx-lab/tests/it/clock.rs:136 - the_first_sample_can_start_a_failure_episode	fn	3991..4309 | Rank 56 at crates/ironafs-rx-lab/tests/it/clock.rs:169 - the_second_boot_read_of_a_sample_may_not_fall_below_the_first. Cut 10. Compared the_second_boot_read_of_a_sample_may_not_fall_below_the_first and each_failed_read_adds_doubt_and_a_run_of_them_is_one_episode. This exercises one initial failure before the fixture has recorded any good sample.
- [new] crates/ironafs-rx-lab/tests/it/listing.rs:239 - run_drops_procedure_205_silently_and_counts_it	fn	6866..7365 | Rank 59 at crates/ironafs-rx-lab/tests/it/listing.rs:218 - run_lists_names_after_acknowledging_first_contact_and_split_reply. Cut 7. Compared run_lists_names_after_acknowledging_first_contact_and_split_reply and run_lists_names_in_order_and_draws_a_new_identity_each_time. The listing, fixtures and model harness are reused. The new case offers 205 and checks silence and the separate suspect increment.
- [new] crates/ironafs-rx-lab/tests/it/listing/model.rs:23 - INIT_STATE_CALL	const	797..828 | Rank 60 at crates/ironafs-config/src/schema/catalogue/suggestion.rs:13 - SUGGESTIONS_MAX. Cut 7. Compared the equal literal in the ranked SUGGESTIONS_MAX and the recorded callback call numbers in question_header and Model::serve. The constant pairs the 205 input and its silence assertion and stays distinct from the recorded calls 1 and 2.
- [extends] crates/ironafs-rx-lab/tests/it/listing/model.rs:26 - Reply	enum	830..989 | Rank 40 at crates/ironafs-vfs/src/operation.rs:269 - Reply. Cut 0. Extends the listing model's Reply outcomes with InitState. Compared FirstContact and Directory in the same enum and the unrelated ranked VFS Reply type. Existing outcomes keep their reply order. The new case uses the ordinary directory path after inserting 205 before the first identity question.
- [extends] crates/ironafs-rx-lab/tests/it/listing/model.rs:117 impl(Model) receive	fn	4247..5372 | Rank 80 at crates/ironafs-rx-lab/tests/it/listing/model.rs:159 impl(Model) serve. Cut 8. Extends Model::receive with a no-datagram assertion on the 205 tuple. Compared Model::serve, which tolerates disturbances, and Model::receive's existing exact caller checks. Transport::send and process::serve still use the strict path. The new assertion applies only to the InitState case.
- [reuses] crates/ironafs-rx-lab/tests/it/listing/model.rs:143 impl(Model) assert_acks_sent	fn	5378..5484 | Rank 40 at crates/ironafs-client/tests/it/script.rs:223 impl(Time) fail_next_wait. Cut 8. Reuses awaiting_ack for the check that it made itself before. Compared Model::receive and the in-process assertion after the recorded run. They check the same ACK queue as before. The ranked Time::fail_next_wait sets a clock flag and shares no predicate.
- [new] crates/ironafs-rx-lab/tests/it/listing/model.rs:147 impl(Model) awaiting_ack	fn	5490..5569 | Rank 40 at crates/ironafs-config/src/schema/catalogue.rs:84 impl(Row) requirable. Cut 28. One question, whether an ACK is still owed, for assert_acks_sent and the Linux serve loop. Compared the original assertion's is_empty check and the ranked catalogue Row::requirable, which tests unrelated configuration kinds.
- [extends] crates/ironafs-rx-lab/tests/it/listing/model.rs:159 impl(Model) serve	fn	5942..9799 | Rank 80 at crates/ironafs-rx-lab/tests/it/listing/model.rs:117 impl(Model) receive. Cut 10. Extends Model::serve by moving the opening question sequence to first_questions. Compared Model::receive and the original branch in this definition. The existing smoke, trouble and stranger-flood callers retain their outcomes. Only InitState adds the 205 datagram.
- [new] crates/ironafs-rx-lab/tests/it/listing/model.rs:255 impl(Model) first_questions	fn	9886..10455 | No ranked match. Cut 0. Holds the opening-status branch cut out of Model::serve, with a case for procedure 205. Compared the original opening-status arm, Model::ping and question_packet. Model::serve is the sole caller and still queues the pending status and sends PING before identity under FirstContact.
- [extends] crates/ironafs-rx-lab/tests/it/listing/process.rs:53 - serve	fn	1603..2079 | Rank 60 at crates/ironafs-os/src/linux_udp6/tests/kernel.rs:26 - port. Cut 7. Extends the Linux process serve loop to account for pending model ACKs before moving to the next socket. Compared the pre-existing call-count loop and the ranked port helper, which reads a local address only. The Directory and Missing modes have an empty ACK queue, and the added FirstContact row keeps reading until it is empty.
- [extends] crates/ironafs-rx-lab/tests/it/listing/process.rs:66 - process_lists_on_one_socket_and_reports_success_failures_and_closed_stdout	fn	2081..4484 | Rank 47 at crates/ironafs-net/tests/it/loopback.rs:141 - the_closed_port_is_reported_to_a_socket_that_asks. Cut 0. Extends process_lists_on_one_socket_and_reports_success_failures_and_closed_stdout with the FirstContact success row. Compared the_closed_port_is_reported_to_a_socket_that_asks and run_lists_names_after_acknowledging_first_contact_and_split_reply. The new row uses the existing same-port and teardown checks and the same model as the in-process test.
- [extends] crates/ironafs-rx/tests/it/acceptor.rs:400 - expiry_and_boot_doubt_have_exact_boundaries	fn	12994..14265 | Rank 55 at crates/ironafs-rx/tests/it/acceptor.rs:775 - quotas_and_waits_use_boot_time_and_expiry_uses_awake_time. Cut 16. Extends expiry_and_boot_doubt_have_exact_boundaries to admit a fresh sponsor at an endpoint just after an uncommitted reply expires. Compared quotas_and_waits_use_boot_time_and_expiry_uses_awake_time and slot_caps_release_and_unmatched_source_counts_stay_bounded. The same fixture and timestamps isolate slot reuse from clock recovery.
- [extends] crates/ironafs-rx/tests/it/machine/receive.rs:502 - implicit_data_ack_moves_the_cumulative_position	fn	17077..17647 | Rank 45 at crates/ironafs-rx/tests/it/machine/receive.rs:187 - ack_checks_ranges_before_backwards_and_mismatches_after_acceptance. Cut 0. Extends implicit_data_ack_moves_the_cumulative_position with successful cumulative ACKs before and after kept reply DATA. Compared ack_checks_ranges_before_backwards_and_mismatches_after_acceptance and duplicate_and_window_feedback_hear_without_overwriting_or_acking. Reuses call, data and peer_ack, preserving the earlier first-packet 1 backward assertion after kept DATA.
