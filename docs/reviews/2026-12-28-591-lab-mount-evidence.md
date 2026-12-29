<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR 0015 lab mount evidence for #591, #592 and #593

Class S. This is part (c) of #591. The evidence is for
`ironafs-rx-mount mount-lab` at
`e6e3ef2d63c7fd9ee3182bb489bcbfe1b63fb5f0`. Each lab run records its
built commit and uses the identity check below.

The [ADR](../adr/0015-callback-admission.md) calls for reviewed evidence
for rows 1, 1a and 2 on the running revision. The
[mount specification](../specs/first-read-only-mount.md) gives the contract.
The [path-read record](2026-12-27-90-path-read-evidence.md) supplies earlier
test names.

## What the program does

The Linux parent validates its arguments, takes the absolute boot times,
checks the namespace and announces the unauthenticated mount before it
starts an unprivileged child. The child disables dumps, checks the time handoff,
and starts a boot-clock watcher and a lifetime-pipe watcher. The child
binds one IPv4 UDP socket, draws the run's host UUID and starts one
read-only binding. Its anonymous context names one volume. Each send is
to the location endpoint or the fileserver endpoint given at startup.
Each endpoint includes a port.

The binding looks up a root before serving. It fetches status, contents
and link targets for the current request. Only connections and the node
and handle tables are kept between requests. An idle child sends no
answer to a server. The parent's sending mark is at most 90 seconds from
start. Its end is at most 120 seconds from start. The lab must also cut
the network from outside the test machine. Each recording and real-server
run requires its own approval.

Model mode runs its servers in the child. Loopback tests use the actual
UDP socket on `127.0.0.1:7001` with `location_loopback_only=true`. For the
profile's non-loopback servers, the child binds `0.0.0.0:7001` with
`location_loopback_only=false`. The real-server recordings must show that bind. The kernel fixture uses its own accounts
and sessions and checks mount removal before their teardown. The package
is unpublished. The dependency check keeps it out of shipped programs.
The [mount guide](../first-mount.md) describes the substituted access and
change times, the STATX mask, the effect on listings and backups, stale
listings, waits and interrupts. Inspect these build and guide rules
against 5.11, points 2 to 4 and 6. Packet tests cannot establish lab
isolation, approval, synthetic inputs or disposal of the run UUID.

## Rows 1, 1a and 2

| Row and rule | Properties and tests |
|---|---|
| 1, point 1 | An incoming call has its own identity and cannot stand for a client call, inherit its context or start an outgoing call. `sponsor_is_exact_current_and_selected_by_acceptance_then_order`, `wrong_control_endpoint_or_direction_does_not_end_the_reply`, `initiator_abort_matches_before_body_and_preserves_only_used_numbers` and `wrong_generation_reply_and_abort_do_not_settle_the_call` exercise the separation. Inspect `Acceptor` and the owner's receive routing for the absence of a credential, grant or cache namespace on the incoming path. |
| 1, point 2 and 1a | Open, start, every hand-off and final use ask for current permission. `effective_policy_controls_each_server_kind`, `null_permission_changes_apply_to_both_kinds`, `each_policy_and_shutdown_cut_settles_once`, `handoff_checks_generation_and_closing_on_prepared_action`, `each_ack_form_obeys_its_send_fence` and `held_answer_and_live_call_stop_on_lasting_refusal` (supporting) cover location and file connections, including a location connection while callback admission is closed. |
| 1, point 3 | Admission starts closed. A location open, a refused file open and policy changes do not open it. A permitted file open does. A callback during first contact has the file peer and local generation already registered. `closed_admission_counts_only_valid_starts_as_no_service`, `open_and_start_share_the_first_clock_era_with_the_acceptor` and `crossed_first_contact_retries_once_then_publishes_current_tickets`. |
| 1, point 4 | A permanent refusal, loss of the service, shutdown or loss of the policy closes admission. End of a call or expiry of an incoming record alone does not close it. `clean_service_loss_leaves_location_permitted`, `callback_service_loss_retires_the_open_file_connection`, `denying_anonymous_access_closes_open_admission`, `policy_or_veto_ends_mount`, `closing_counts_cut_prefixes_until_admission_is_closed`. The lab has a fixed anonymous policy and keeps no login or callback promise. |
| 1, point 5 and 1a | A close bars file opens, retires refused connections, counts incoming suspect input until shut, ends incoming work and fences tickets from that period. A still-permitted location connection has its own rule. `each_policy_and_shutdown_cut_settles_once`, `location_permit_never_returns_to_a_fenced_connection`, `a_ticket_from_before_closing_is_refused_after_admission_reopens` (supporting), `lab_begin_and_fetch_finish_overdue_closing_before_reading_idle_input` and `publication_checks_both_ticket_times_and_fences_before_stale`. |
| 1, point 6 | Count a possible break before discarding it, including from a stranger and including a cut or malformed prefix. Only the exact identity question can be exempt. Only a live, timely file call after an accepted send can sponsor an answer, on the same peer and generation. Closed, cancelled, stale, unpermitted and idle work draws no answer. `before_drop_counts_possible_starts_except_the_exact_question`, `a_cancel_during_a_read_ends_the_incoming_call_before_its_datagram_is_judged`, `uncertain_send_repeats_the_bytes_but_cannot_sponsor_a_reply`, `silence_at_the_read_sample_ends_the_callback_sponsor` and the idle tests below. |
| 2, closing | The owner closes in 50 ms or vetoes further work, without a wait for Rx. `closing_uses_the_same_bound_at_open_and_finish`, `failed_closing_entry_retires_location_before_finish`, `a_failed_finish_sample_faults_the_acceptor`, `an_unclean_closing_retires_the_location_connection`, `an_overdue_closing_outranks_a_location_deadline_at_the_same_sample` and `late_closing_vetoes_location_even_after_policy_recovers`. These are clock-seam tests. |
| 2, binding | Service loss, exhausted suspect count, closing, time doubt, a crossed read and a disallowed current permit cannot release an old object answer. The runner checks the held answer after encoding. It drains, samples, checks all location and file tickets and rechecks authority. An error in place of the answer needs its own deadline claim. Only a full write settles the original. See F2, F5 to F7, F18, F21, F33 and F36. `object_answers_without_checks_fail_closed` covers a missing check. `prepared_directory_answers_carry_and_check_their_authority` and `held_check_reports_a_crossed_ticket_before_a_lost_right` exercise the grant at submission. |

### Packet inputs and outputs

| Input or attempt | Test at this revision |
|---|---|
| Valid DATA from the location server | `start_checks_root_before_attaching`, `opens_require_complete_location_before_file_calls` and `a_foreign_address_in_a_good_location_reply_is_not_sent` (supporting). These distinguish the entry call, the address call and the file call, including known disagreement and missing evidence. |
| Valid DATA from the fileserver | `later_read_sees_changed_model_bytes` (supporting), `large_reads_clip_to_eof_and_only_fetch_intersecting_pieces` and `link_fetch_returns_all_octets_with_lookup_alone`. The Rx cases include `gap_repeat_delays_and_final_gap_completes_at_once`, `duplicate_and_window_feedback_hear_without_overwriting_or_acking` and `cap_counts_prefix_and_gaps_and_purges_without_a_final_ack`. `a_second_file_piece_can_arrive_twice_late_or_never` exercises the shared owner read path. |
| ACK and ABORT on outgoing calls | `each_ack_form_obeys_its_send_fence`, `a_delay_ack_due_during_a_read_ends_the_batch`, `matched_aborts_keep_the_connection_regardless_of_code` and `an_on_time_abort_or_reply_keeps_its_connection_after_a_late_verdict`. The Rx decoder also covers short and extended ACKs and direction and length checks on ABORT. |
| Malformed, truncated, unused (including ACKALL), unknown type, unsupported flags or class, bad context, source or generation | `before_drop_counts_possible_starts_except_the_exact_question`, `wrong_generation_reply_and_abort_do_not_settle_the_call`, `types_are_classified_before_context_or_body`, `context_precedes_jumbo_and_data_requires_valid_sequence_and_shape` and `size_precedes_source_and_cap_is_inclusive`. A cut input may still fence a read. |
| Traffic from the other named server or a stranger while a call is live | `lab_idle_data_cannot_answer_the_next_call_on_either_server` also sends matching call fields from each wrong endpoint through the standalone begin path. `sponsor_is_exact_current_and_selected_by_acceptance_then_order` checks the incoming sponsor. `peer_flood_yields_at_read_batch_and_runs_due_work_first` checks bounded receive turns. |
| Incoming identity question, break, reset, probe, unknown procedure and incoming control | `the_identity_answer_is_the_accepted_one_octet_for_octet` and `both_questions_have_the_recorded_shape` cover the two answered procedures. `crossed_first_contact_retries_once_then_publishes_current_tickets` observes the crossed reset. `run_drops_procedure_205_silently_and_counts_it` observes silence and accounting through the listing program. `ack_end_requires_full_plain_cumulative_ack_after_acceptance` and `initiator_abort_matches_before_body_and_preserves_only_used_numbers` check incoming control. `server_repeat_only_refuses` covers repeated refused procedures on the mount. See F58 for idle input. |
| Duplicate, late, refused and expired incoming calls | `server_repeat_only_refuses`, `ready_overlap_then_lost_ack_and_restart_commit_only_at_attempt`, `expiry_and_boot_doubt_have_exact_boundaries` and `refused_preparation_leaves_identity_watermark_serial_and_quota_uncommitted`. No refusal can validate a result or advance the answer's state. |
| Idle input and queue limits | The send-limited `MountRunner` uses `limited_mount_cannot_use_idle_data_for_the_next_location_call`, `limited_mount_discards_matching_idle_file_data_on_the_kept_connection`, `limited_mount_drops_idle_identity_and_counts_a_possible_break` and `limited_mount_refuses_a_full_idle_queue_without_sending`. The next request returns fresh attributes. The queue test refuses before sending and leaves excess input unread. The standalone begin and fetch paths have A20, A21 and K07, including a real overflowing loopback queue in `lab_loopback_drains_idle_input_and_stops_the_final_ack_at_the_mark`. `lab_idle_input_is_accounted_even_if_its_sample_trips_cutoff` checks ordering at cutoff on the standalone path. |
| First DATA, fresh attempt after no room, same-hold repeat on OS error or interruption | `lab_owner_clock_checks_first_data_and_both_sides_of_answer_preparation`, `lab_blocked_first_data_uses_a_fresh_checked_attempt`, `lab_same_hold_repeat_rechecks_owner_after_error_or_interruption`, `lab_post_sample_stops_before_repeating_or_reading` and `a_datagram_refused_for_room_never_arrives`. |
| Wrong server role, address or port. A failed or late socket sample | `lab_owner_refuses_wrong_role_address_and_port_before_the_transport`, `a_checked_send_refuses_wrong_address_wrong_port_and_late_time`, `a_checked_send_samples_around_one_attempt_even_on_interruption` and `neither_guard_hands_packets_to_the_wrong_address_or_port_for_either_server`. Each guard is exercised independently. |
| Final ACK, incoming answer and call verdict | `lab_final_ack_checks_the_owner_and_socket_clock`, `lab_refused_final_ack_ends_a_crossed_read_without_retrying`, `lab_destination_refusal_is_terminal_without_counting_a_socket_error`, `lab_refusal_after_an_indeterminate_send_preserves_possible_handoff`, `lab_socket_refusal_of_an_answer_drops_the_preparation` and `lab_attempted_answer_is_accounted_before_cutoff`. These separate `NotSent`, `NoReply`, ordinary socket errors and a cutoff whose live-call cause is `Deadline`. |
| Clock and deadline after receiving or sending | `lab_boot_regression_and_doubt_each_require_cutoff`, `lab_owner_post_sample_catches_time_after_the_socket_sample`, `lab_deadline_construction_checks_its_own_sample_before_returning_or_waiting` and `lab_poll_reaches_the_boot_bound_during_suspend_without_advancing_awake_time`. Tests distinguish the sending mark from the end. |

## Binding and lifetime cases

A supporting test exercises a property already shown by the named red test.

The F numbers are from section 7 of the mount specification. Names in the
test column are Rust test names. Kernel cases need Linux, the fixture's
private namespaces and privileges. Socket cases need permission to bind
and use loopback. A peer trace with no late packet and a count of zero
late attempts are separate observations.

After a deadline is assigned, object answers and object refusals take
the ticket and rights path. Busy and replacement errors take the fresh
deadline path. INIT, DESTROY, RELEASE and driver-only answers are written
through the timed device, including refusals made before a deadline is
assigned. FORGET, BATCH_FORGET and INTERRUPT write no reply. A failed
write ends the binding and discards any unsettled effect.

| Case | Deciding behavior and test |
|---|---|
| F1 | No arrival time means no RPC. FORGET and release still work. `no_arrival_no_call`. |
| F2 | Fresh time at the last check for an object answer or error. A waiting break fences even a held object refusal. `last_check_samples_again`, `held_check_samples_again_after_drain`, `held_reads_check_breaks_after_all_four_answers_are_prepared`, `held_object_refusals_check_breaks_after_preparation`, `replacement_error_claim_uses_only_the_original_deadline`. |
| F3 | Silent and sleep-crossed calls time out. A handed call with no result retires its connection, and a new request works. `deadline_ends_a_call`, `lab_poll_wait_ends_at_the_boot_mark_across_suspend`. |
| F4 | A late INTERRUPT cannot cancel the next request. `late_interrupt_ignored`. |
| F5 | A write other than the whole length ends the loop and commits nothing. This includes INIT, an ordinary answer, and errors. `unclear_write_ends_mount`, `short_write_rejects_original_and_stops_the_runner`. |
| F6 | Refused writes leave lookup, open and page reservations uncommitted and previous cookies usable. `refused_reply_records_nothing`, `unchecked_answer_records_nothing`. |
| F7 | Encoding precedes the last check. An error replaces the held answer once and preserves its request ID. `held_reply_is_replaced`, `final_check_replaces_open_and_discards_its_handle`. |
| F8 | Capacity and mark exhaustion refuse new work. Old nodes and handles still release and existing listings can continue. `full_tables`, `full_tables_allow_existing_lookups_releases_and_continuations`. |
| F9 | FORGET does not invalidate an open handle. A later lookup assigns another node. `node_lifetimes`. |
| F10 | Root references start at zero and the root stays after FORGET. Excess counts record faults. `root_and_counts_survive_forget_with_the_expected_faults`. |
| F11 | A mismatched node and live handle give Stale before RPC. `handle_and_node_must_match_for_every_use`. |
| F12 | READ, READDIR, attributes and release carry the request header's node. `header_node_is_handed_on`. |
| F13 | Release checks kind, node and capability before removal. `release_checks_first_and_can_remove_a_finished_open`. |
| F14 | A refusal leaves the driver's entry usable for READ. `refused_release_keeps_the_handle`. |
| F15 | Caller, lookup and handle records compare the binding, context and generation. `records_are_compared_for_capabilities_lookups_and_handles`. |
| F16 | Only the fixture UID can attest. Each request clears its one caller slot. `one_caller_record`, `one_caller_record_is_cleared_at_every_request_end`. |
| F17 | Critical extensions refuse. Other tags are reported on both outcomes. `extensions_are_walked`. |
| F18 | A waiting break is counted before the first send. Breaks across planning, calls or the last check fence the answer. `waiting_break_is_counted_before_the_first_send_and_cannot_cross_new_tickets`, `a_stale_plan_does_not_start_callback_clock_doubt`, `crossed_status_sends_no_data_and_crossed_parent_records_no_lookup`, `break_at_each_point`. |
| F19 | Both drains count datagrams and errors in mixed batches. Sample before deciding the 1,024 cap and leave excess for the next drain. `drains_are_bounded`, `drain_checks_after_receive_64_and_before_receive_65`, `both_drains_stop_at_the_budget_and_deadline_wins_in_the_same_batch`, `a_break_past_the_drain_budget_is_counted_by_the_next_request`. |
| F20 | A later request fetches the current version even if the break was lost. `next_request_next_version`. |
| F21 | Object refusals require tickets too. `refusals_are_checked`, `no_execute_link_refusals_are_checked`. |
| F22 | Denied or undecided listing authority does not disclose a name or page, even at the empty tail. `names_need_grant`. |
| F23 | Changed kind, extent or version and invalid fetch lengths yield the specified errors and keep or retire the correct connection. `change_between_status_and_data`. |
| F24 | OPEN, zero-length READ and READ at EOF still obtain server evidence. `read_right_is_asked`. |
| F25 | ACCESS follows the requested mask and each object's shape. `access_answers`. |
| F26 | Reject unsupported lengths and upper words even when a lower word looks valid. `lengths_not_served`. |
| F27 | Recheck kind and link classification from current status. `no_execute_link_refusals_are_checked`, `kinds_change`. |
| F28 | A kept right narrows data operations. Attributes require fresh status. `kept_right_narrows`. |
| F29 | A change in location identity ends the affected handle and its cookies. Sibling handles and reopening are checked, and a return to the old value leaves the ended handle stale. `location_difference_ends_handle`, `location_difference_ends_only_that_handle_and_its_cookies`, `information_and_reads_apply_live_incarnation_changes`. |
| F30 | Known difference wins when other location evidence is missing. `known_difference_decides`. |
| F31 | Missing location evidence without a known difference ends no handle and starts no file call. `missing_evidence_ends_nothing`. |
| F32 | Location changes are fetched afresh and the right connection is reused or replaced. `moves_between_uses`, `information_and_reads_apply_live_incarnation_changes`. |
| F33 | The location entry and address tickets belong to this request and face the final time and policy checks. `publication_checks_both_ticket_times_and_fences_before_stale`, `publication_requires_both_linked_location_tickets_and_the_selected_route`, `publication_checks_every_ticket_including_the_middle` and `held_read_checks_the_current_permit_of_each_server`. |
| F34 | The owner rejects a foreign destination before calling the transport. `foreign_destinations_never_reach_the_transport_for_any_call`, `lab_owner_refuses_wrong_role_address_and_port_before_the_transport`. |
| F35 | The transport also rejects a direct foreign destination. `transport_guards_destination` for the model. `a_checked_send_refuses_wrong_address_wrong_port_and_late_time` and `neither_guard_hands_packets_to_the_wrong_address_or_port_for_either_server` for the socket. |
| F36 | Policy or service loss, shutdown or exhausted suspect count fence the binding and refused work. `policy_or_veto_ends_mount`, `held_answer_and_live_call_stop_on_lasting_refusal` (supporting), `exhausting_the_suspect_count_drops_the_read_and_latches_the_fence`. |
| F37 | An on-time matched abort keeps the link regardless of code. Tests distinguish late aborts, malformed replies, changed locations and unusable addresses. `matched_aborts_keep_the_connection_regardless_of_code`, `invalid_and_unanswered_calls_replace_only_their_connection`, `an_on_time_abort_or_reply_keeps_its_connection_after_a_late_verdict`, `discarded_data_is_judged_by_the_wire_reply_and_the_granted_directory_body`, `change_between_status_and_data`, `a_changed_location_replaces_the_fileserver_connection`, `address_identity_mismatch_retires_location_but_unusable_address_keeps_it`. |
| F38 | Two identities serve 5,000 requests. Retirement uses another reserved identity. Exhaustion gives Busy. `connections_are_kept`, `exhausted_connection_identities_refuse_with_busy`. |
| F39 | Repeated possible incoming calls count and draw no answer. `server_repeat_only_refuses` repeats an unadmitted procedure after reuse and replacement. `crossed_first_contact_retries_once_then_publishes_current_tickets` repeats an admitted reset in the final drain and checks that it fences publication without another answer. |
| F40 | Changing the record count or version makes a later page stale, even at the tail. `later_page_is_compared`. |
| F41 | Wrong marks, handles or positions give Stale before an RPC. `foreign_cookies`, `foreign_cookies_and_high_bit_are_stale_before_fetching`. |
| F42 | Only delivered positions become valid. Shorter later pages do not lower the high-water mark. Over-reporting fails closed. `only_delivered_cookies`. |
| F43 | Encode and account for complete records at the output size limit. `page_is_cut_and_counted`. |
| F44 | Skip the dot entries and gaps while numbering visible records. Refuse an invalid name. `page_is_built_right_including_non_consecutive_directory_records`. |
| F45 | A restart takes a new mark, even on an empty page. `start_begins_anew_even_when_the_accepted_page_is_empty`. |
| F46 | Refuse mutations and illegal flags, including combined flags. `mutations_refused`, `mutations_are_refused_without_model_calls` (supporting). |
| F47 | EOF, disappeared device, decode or write errors, DESTROY, refused INIT and core stop end the loop. A newer major INIT can be followed by another INIT. `loop_ends`, `frame_error_ends_without_reply_or_another_receive`, `request_before_init_gets_eio_and_can_negotiate`, `second_init_gets_eio_and_ends_serving`. |
| F48 | Normal and error returns call the close path. `owner_closed_after_loop` tests that the close callback runs. `closed_owner_cannot_start_another_binding` tests shutdown against the real owner. The cutoff path exits the process and closes its descriptors. See F59. |
| F49 | The awake helper covers startup, hung writes and hung close, and starts a new interval for close. `helper_ends_what_hangs`, `helper_stays_armed_after_major_only_init_reply`. |
| F50 | Idle waits after ordinary and no-reply requests disarm the awake helper. `helper_rests_while_idle`. The independent boot watcher stays armed under F59. |
| F51 | Opening under the mount from the serving thread ends on the helper bound. The fixture observes the serving child exit before it checks the parent’s status 124. `helper_ends_self_open`. |
| F52 | Outside unmount during an idle receive or active request ends the child and parent. `outside_unmount`, `outside_unmount_ends_slow_read`, `outside_unmount_observes_the_last_request_and_run_verdict`. In `ironafs-fuse`: `mount_serves_scripted_tree_and_enforces_read_only_rules`. |
| F53 | A killed or hung child and a failed start leave a failed wait, no parent device copy and no mount. `dead_child_leaves_no_mount`, `child_spawn_failure_detaches_mount`, `mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches`. |
| F54 | Private namespace, non-root UID and GID and no retained privilege. Refuse outer namespace, shared mount and occupied target. `isolation_is_checked`, `lab_notice_follows_validation`, `mount_lab_refuses_outer_namespace_before_announcing_servers`, `child_status_refuses_any_retained_privilege`, `already_mounted_target_is_refused`. |
| F55 | The fixture observes the mount gone before ending sessions and accounts. `mount_ends_before_accounts`. |
| F56 | Absolute times set by parent, clean handoff, both limits checked separately and refused dump suppression. Valid times cap startup, requests, drains, waits and sends. `parent_sets_absolute_times_and_refuses_overflow`, `handoff_refuses_each_bound_independently`, `handoff_requires_order_and_a_clean_sample`, `dump_suppression_failure_refuses_to_start`, `silent_mount_start_caps_its_call_at_the_sending_mark`, `lab_mount_deadline_and_outgoing_poll_use_the_earlier_bound`. |
| F57 | Role, endpoint, clock, attempt result and final ACK or answer use the checks in the packet table. Socket witnesses see both destination refusals and an ACK stopped at the mark. |
| F58 | Count before drop, drain before sponsoring and refuse at the drain bound. L01 removes the drain before the first call of each request. L02 lets drained input reach ordinary packet routing, and L62 supplies an accepted sponsor for the idle identity question. A20, A21 and K07 exercise separate entry points. |
| F59 | The boot watcher and serving thread cut off startup, idle, silence, drain and owed writes, including INIT, DESTROY, release and driver refusal. Failed requests and failed run, no dump, detach also after a killed child. `mark_cuts_off_startup_idle_calls_and_owed_replies`, `destroy_reply_is_subject_to_the_mark`, `mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches`, `refuses_invalid_handoffs_before_start_and_aborts_without_a_core`, `late_or_doubtful_detach_finishes_cleanup_and_fails_the_run`. The device clock bracket is exercised in `serving_thread_cuts_off_before_writing_at_mark_or_on_clock_fault` and `serving_thread_checks_before_receive_and_after_device_io`. Suspend on either side is tested in `mark_watcher_continues_after_a_suspend_that_ends_before_the_mark` and `mark_watcher_stops_after_a_suspend_crosses_the_mark`. The lab's suspended client is under F61; the mount program did not run there. |
| F60 | Non-pipe stdout refuses before serving in `refuses_invalid_handoffs_before_start_and_aborts_without_a_core`. Pipe EOF, byte and permanent error stop the child. Only an interrupted read retries. See `pipe_retries_only_an_interrupted_read` and `pipe_does_not_drop_a_permanent_read_error`. `parent_death_ends_idle_busy_and_blocked_child_with_helper_alive` and `killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount` check the 100 ms awake bound and namespace teardown. The socket case logs both observed exit times and the last peer packet on the awake clock, after checking a 100 ms post-exit silence window. |
| F61 | Three lab recordings: a continuous sender, packets held in egress across the end, and a client held in a kernel suspend test across the end. See [the external cut](#the-external-cut-f61-recorded-in-the-lab). Red run in the lab: `mount-late-1` moved the cut beyond the end, and the check failed on it. |

The end-to-end loopback case
`mount_lab_lists_stats_reads_without_answering_an_idle_call` runs the
lab command, lists names, stats and reads a file, checks idle callback
silence, then verifies a successful run and detach.

## Large reads and symbolic links

- **#592.** `large_reads_clip_to_eof_and_only_fetch_intersecting_pieces`
  checks the old bound plus one, the largest supported length
  (2,147,221,504 octets), both sides of a piece border and EOF. The
  request offsets are asserted on the wire. `a_changed_second_piece_refuses_the_whole_range`
  crosses offset 4,194,304, changes the second piece's version and checks
  the whole read fails. It then reads both bytes with a consistent
  version. `lengths_not_served` and `oversized_file_fails_without_bytes`
  cover the upper refusal. On Linux
  `file_sizes_match_digests` and `middle_read_crosses_four_mib` exercise
  the full digest and the middle range on a model mount. The UDP loopback
  mount reads a small fixture file.
- **#593.** `link_fetch_returns_all_octets_with_lookup_alone`,
  `link_refuses_a_short_reply`,
  `link_refuses_empty_and_overlong_planning_lengths_before_fetch`,
  `link_refuses_a_zero_octet`,
  `link_refetches_after_success_and_respects_the_current_server_refusal`,
  `link_cannot_use_another_callers_authority`,
  `link_that_changed_since_the_previous_request_is_refused`,
  `link_rechecks_the_data_reply_kind_and_version`, and
  `link_target_cannot_pass_a_crossed_publication_fence` exercise shape,
  freshness and the last check. `model_link_attributes_and_readlink_keep_mount_points_out`
  and the Linux cases `follows_a_relative_link`,
  `dangling_link_is_listed_but_cannot_be_opened`,
  `looping_link_gets_the_kernel_error`, `readlink_returns_exact_model_octets`
  and `mount_point_is_refused_without_showing_a_link` check the binding.
  K33 fails the four link target cases.

## Runs and planted faults

The first macOS plants used `ef0b6d1e` plus the evidence tests. The
macOS Arm64 baseline at `a10372f0` passed 804 tests. Thirteen socket
tests stopped at UDP bind with permission denied. The portable selection
passed 803 and filtered 14. The follow-up tree passed 805 tests with the
same 13 bind failures. Its portable selection passed 804 and filtered 14.
The corrected A04, A17, E04 and H08 and the J plants ran on that follow-up
worktree based on `a10372f0`. The L plants ran on a worktree based on
`b32b9176`.
Linux-only code was excluded by the macOS target. In a Linux Arm64
container at `a10372f0`, all plain and socket tests of `ironafs-client`,
`ironafs-rx-lab`, `ironafs-net`, `ironafs-rx` and `ironafs-proto` passed.
On macOS at `b32b9176` with the evidence tests, 810 of 823 tests passed.
Thirteen socket cases stopped at bind with permission denied. The 809 portable
cases passed. For the paths in the identity check, the earlier plant
bases `ef0b6d1e`, `a10372f0`, `6bb770b3`, `b32b9176`, `67c817fc` and
`7fc903ae` differ from the evidence commit only in test files and in the
stand-ins for system calls that only a Miri build compiles. Later runs are
below.

The first macOS round recorded 107 red plants. The rows for A04, A17,
E04 and H08 now show the reruns. Each red run below selected one test
and exited 100. Each plant was restored after its run.
The 50 ms closing bound uses a scripted clock.

| Plant | File and line | Fault | Test | Deciding result |
|---|---|---|---|---|
| A01 | [owner.rs:226](../../crates/ironafs-client/src/owner.rs#L226) | Open admission for a location connection | `transport::closed_admission_counts_only_valid_starts_as_no_service` | Assertion failed (100) |
| A02 | [owner.rs:327](../../crates/ironafs-client/src/owner.rs#L327) | Retain an outgoing connection after its policy changes | `exchange::null_permission_changes_apply_to_both_kinds` | Expected value missing (100) |
| A03 | [owner.rs:32](../../crates/ironafs-client/src/owner.rs#L32) | Allow a closing to finish after its deadline | `exchange::late_closing_vetoes_location_even_after_policy_recovers` | Assertion failed (100) |
| A04 | [owner.rs:393](../../crates/ironafs-client/src/owner.rs#L393) | Skip file link retirement on service loss | `owner::tests::callback_service_loss_retires_the_open_file_connection` | File link remained (100) |
| A05 | [transport.rs:545](../../crates/ironafs-client/src/owner/transport.rs#L545) | Discard a cut prefix without counting it | `transport::before_drop_counts_possible_starts_except_the_exact_question` | Assertion failed (100) |
| A06 | [transport.rs:151](../../crates/ironafs-client/src/owner/transport.rs#L151) | Let an uncertain handoff sponsor an incoming call | `exchange::uncertain_send_repeats_the_bytes_but_cannot_sponsor_a_reply` | Assertion failed (100) |
| A08 | [transport.rs:148](../../crates/ironafs-client/src/owner/transport.rs#L148) | Ignore the late observation when a packet may have left | `exchange::failed_send_stamp_has_a_fixed_late_verdict` | Assertion failed (100) |
| A12 | [transport.rs:311](../../crates/ironafs-client/src/owner/transport.rs#L311) | Bypass the owner destination and clock guard | `owner::transport::tests::send_limit::lab_owner_refuses_wrong_role_address_and_port_before_the_transport` | Assertion failed (100) |
| A13 | [udp4.rs:191](../../crates/ironafs-net/src/udp4.rs#L191) | Permit a destination with the right address but a wrong port | `udp4::tests::a_checked_send_refuses_wrong_address_wrong_port_and_late_time` | Assertion failed (100) |
| A14 | [udp4.rs:198](../../crates/ironafs-net/src/udp4.rs#L198) | Skip the socket post-attempt sample | `udp4::tests::a_checked_send_samples_around_one_attempt_even_on_interruption` | Assertion failed (100) |
| A15 | [udp4.rs:194](../../crates/ironafs-net/src/udp4.rs#L194) | Ignore mark refusal immediately before the socket attempt | `udp4::tests::a_checked_send_refuses_wrong_address_wrong_port_and_late_time` | Assertion failed (100) |
| A17 | [transport.rs:278](../../crates/ironafs-client/src/owner/transport.rs#L278) | Send completion ACKs through the socket bracket without the last owner guard | `owner::transport::tests::send_limit::lab_final_ack_checks_the_owner_and_socket_clock` | One attempt instead of zero (100) |
| A18 | [transport.rs:392](../../crates/ironafs-client/src/owner/transport.rs#L392) | Keep the prepared server answer after socket refusal | `owner::transport::tests::send_limit::lab_socket_refusal_of_an_answer_drops_the_preparation` | Assertion failed (100) |
| A19 | [transport.rs:447](../../crates/ironafs-client/src/owner/transport.rs#L447) | Cut off before accounting for the received datagram | `owner::transport::tests::send_limit::lab_idle_input_is_accounted_even_if_its_sample_trips_cutoff` | Assertion failed (100) |
| A20 | [calls.rs:131](../../crates/ironafs-client/src/owner/calls.rs#L131) | Skip the idle drain at begin | `owner::transport::tests::send_limit::lab_idle_data_cannot_answer_the_next_call_on_either_server` | Idle DATA settled the new call (100) |
| A21 | [calls.rs:345](../../crates/ironafs-client/src/owner/calls.rs#L345) | Skip the idle drain at fetch | `owner::transport::tests::send_limit::lab_fetch_refuses_a_full_idle_queue_before_starting_a_call` | Assertion failed (100) |
| A22 | [limit.rs:34](../../crates/ironafs-rx-lab/src/mount/limit.rs#L34) | Use 121 seconds for the lab end | `mount::limit::tests::parent_sets_absolute_times_and_refuses_overflow` | Assertion failed (100) |
| A23 | [limit.rs:109](../../crates/ironafs-rx-lab/src/mount/limit.rs#L109) | Allow the handoff to shorten the detach reserve | `mount::limit::tests::handoff_refuses_each_bound_independently` | Assertion failed (100) |
| A24 | [limit.rs:105](../../crates/ironafs-rx-lab/src/mount/limit.rs#L105) | Allow the handoff to extend the run | `mount::limit::tests::handoff_refuses_each_bound_independently` | Assertion failed (100) |
| A25 | [limit.rs:100](../../crates/ironafs-rx-lab/src/mount/limit.rs#L100) | Accept a handoff at the sending mark | `mount::limit::tests::handoff_requires_order_and_a_clean_sample` | Assertion failed (100) |
| A26 | [limit.rs:188](../../crates/ironafs-rx-lab/src/mount/limit.rs#L188) | Allow service to start when dump suppression fails | `mount::limit::tests::dump_suppression_failure_refuses_to_start` | Unexpected success (100) |
| A27 | [limit.rs:161](../../crates/ironafs-rx-lab/src/mount/limit.rs#L161) | Poll past the mark when less than 10 ms remains | `mount::limit::tests::mark_watcher_continues_after_a_suspend_that_ends_before_the_mark` | Observed 10 ms and 10 ms. Expected 10 ms and 3 ms (100) |
| A28 | [limit.rs:157](../../crates/ironafs-rx-lab/src/mount/limit.rs#L157) | Watch awake time instead of boot time | `mount::limit::tests::mark_watcher_stops_after_a_suspend_crosses_the_mark` | Assertion failed (100) |
| A29 | [limit.rs:174](../../crates/ironafs-rx-lab/src/mount/limit.rs#L174) | Treat interruption as parent loss | `mount::limit::tests::pipe_retries_only_an_interrupted_read` | Assertion failed (100) |
| A30 | [limit.rs:259](../../crates/ironafs-rx-lab/src/mount/limit.rs#L259) | Write an owed reply before checking the cutoff | `mount::limit::tests::serving_thread_cuts_off_before_writing_at_mark_or_on_clock_fault` | Assertion failed (100) |
| A31 | [limit.rs:293](../../crates/ironafs-rx-lab/src/mount/limit.rs#L293) | Report success without a timely detach | `mount::limit::tests::parent_verdict_requires_both_timely_observations_and_success` | Assertion failed (100) |
| A32 | [limit.rs:305](../../crates/ironafs-rx-lab/src/mount/limit.rs#L305) | Ignore the boot end when capping detach polls | `mount::limit::tests::detach_poll_uses_the_earliest_bound` | Assertion failed (100) |
| A33 | [lab.rs:69](../../crates/ironafs-rx-lab/src/mount/lab.rs#L69) | Accept port zero | `mount::lab::tests::refuses_each_invalid_endpoint_in_either_role` | Unexpected success (100) |
| A34 | [lab.rs:40](../../crates/ironafs-rx-lab/src/mount/lab.rs#L40) | Accept one endpoint for both server roles | `mount::lab::tests::refuses_each_invalid_endpoint_in_either_role` | Unexpected success (100) |
| A36 | [send_limit.rs:98](../../crates/ironafs-client/src/owner/send_limit.rs#L98) | Ignore a change in clock doubt | `owner::transport::tests::send_limit::lab_boot_regression_and_doubt_each_require_cutoff` | Assertion failed (100) |
| A37 | [send_limit.rs:149](../../crates/ironafs-client/src/owner/send_limit.rs#L149) | Ignore a failed or late fresh sample during deadline construction | `owner::transport::tests::send_limit::lab_deadline_construction_checks_its_own_sample_before_returning_or_waiting` | Unexpected success (100) |
| B01 | [calls.rs:520](../../crates/ironafs-client/src/owner/calls.rs#L520) | Use 128 receives before checking the time | `listing::reuse::drain_checks_after_receive_64_and_before_receive_65` | Assertion failed (100) |
| B04 | [fetch.rs:450](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L450) | Treat the version of every later range piece as the first piece's version | `mount::verdicts::a_changed_second_piece_refuses_the_whole_range` | A stale range returned both bytes (100) |
| B05 | [mount.rs:311](../../crates/ironafs-client/src/mount.rs#L311) | Accept a held error without claiming its deadline | `mount::last_check_samples_again` | Assertion failed (100) |
| B07 | [calls.rs:22](../../crates/ironafs-client/src/owner/calls.rs#L22) | Stop checking the receive bound at 1,024 | `mount::verdicts::drains_are_bounded` | Assertion failed (100) |
| B08 | [mount.rs:333](../../crates/ironafs-client/src/mount.rs#L333) | Allow settlement without a checked answer | `mount::unchecked_answer_records_nothing` | Assertion failed (100) |
| B09 | [nodes.rs:125](../../crates/ironafs-client/src/mount_tables/nodes.rs#L125) | Remove the root when its reference count reaches zero | `mount_tables::tests::root_and_counts_survive_forget_with_the_expected_faults` | Expected value missing (100) |
| B10 | [handles.rs:219](../../crates/ironafs-client/src/mount_tables/handles.rs#L219) | Release a live handle even when the header names another node | `mount_tables::tests::release_checks_first_and_can_remove_a_finished_open` | Assertion failed (100) |
| B11 | [handles.rs:102](../../crates/ironafs-client/src/mount_tables/handles.rs#L102) | Ignore binding on the presented handle capability | `mount_tables::tests::records_are_compared_for_capabilities_lookups_and_handles` | Assertion failed (100) |
| B12 | [mount_tables.rs:120](../../crates/ironafs-client/src/mount_tables.rs#L120) | Mint a capability for a foreign uid | `mount::one_caller_record` | Assertion failed (100) |
| B13 | [operations.rs:313](../../crates/ironafs-client/src/mount/operations.rs#L313) | Accept unknown critical extensions | `mount::extensions_are_walked` | Assertion failed (100) |
| B15 | [handles.rs:64](../../crates/ironafs-client/src/mount_tables/handles.rs#L64) | Accept a known changed read-only volume id | `mount::location::location_difference_ends_handle` | Assertion failed (100) |
| B16 | [listing.rs:76](../../crates/ironafs-client/src/mount_tables/listing.rs#L76) | Ignore a changed directory record count | `mount::listings::later_page_is_compared` | Unexpected success (100) |
| B17 | [listing.rs:34](../../crates/ironafs-client/src/mount_tables/listing.rs#L34) | Trust cookie position without the listing mark | `mount::listings::foreign_cookies` | Assertion failed (100) |
| B18 | [listing.rs:120](../../crates/ironafs-client/src/mount_tables/listing.rs#L120) | Remember every proposed cookie on the first page | `mount::listings::only_delivered_cookies` | Assertion failed (100) |
| B19 | [listing.rs:142](../../crates/ironafs-client/src/mount_tables/listing.rs#L142) | Number the directory's dot records | `mount_tables::listing::tests::page_is_built_right_including_non_consecutive_directory_records` | Unexpected error (100) |
| B20 | [driver.rs:537](../../crates/ironafs-fuse/src/driver.rs#L537) | Accept a short device write | `driver::direct::tests::unclear_write_ends_mount` | Assertion failed (100) |
| B21 | [direct.rs:435](../../crates/ironafs-fuse/src/driver/direct.rs#L435) | Publish the checked replacement as the accepted original | `driver::direct::tests::held_reply_is_replaced` | Assertion failed (100) |
| B22 | [direct.rs:233](../../crates/ironafs-fuse/src/driver/direct.rs#L233) | Remove the driver's handle before the release verdict | `driver::direct::tests::refused_release_keeps_the_handle` | Assertion failed (100) |
| B23 | [direct.rs:433](../../crates/ironafs-fuse/src/driver/direct.rs#L433) | Report zero delivered records for a written directory reply | `driver::direct::tests::page_is_cut_and_counted` | Assertion failed (100) |
| B24 | [direct.rs:181](../../crates/ironafs-fuse/src/driver/direct.rs#L181) | Ignore the core stop verdict after a frame | `driver::direct::tests::loop_ends` | Assertion failed (100) |
| B25 | [listing.rs:1191](../../crates/ironafs-client/src/owner/listing.rs#L1191) | Sanitize a zero octet instead of rejecting the raw target | `mount::links::link_refuses_a_zero_octet` | Unexpected success (100) |
| B26 | [listing.rs:1196](../../crates/ironafs-client/src/owner/listing.rs#L1196) | Skip the link version check | `mount::links::link_rechecks_the_data_reply_kind_and_version` | Unexpected success (100) |
| B29 | [handles.rs:253](../../crates/ironafs-client/src/mount_tables/handles.rs#L253) | Use a handle with a different node id | `mount_tables::tests::handle_and_node_must_match_for_every_use` | Assertion failed (100) |
| B31 | [handles.rs:60](../../crates/ironafs-client/src/mount_tables/handles.rs#L60) | Refuse missing evidence before using a known disagreement | `mount::location::known_difference_decides` | Assertion failed (100) |
| B32 | [calls.rs:251](../../crates/ironafs-client/src/owner/calls.rs#L251) | Retire a link on an on-time abort observed after deadline | `listing::reuse::an_on_time_abort_or_reply_keeps_its_connection_after_a_late_verdict` | Unexpected error (100) |
| C01 | [calls.rs:433](../../crates/ironafs-client/src/owner/calls.rs#L433) | Ignore the admission period when comparing a file ticket | `owner::transport::tests::publication_fences_the_ticket_period_even_with_the_same_count_and_link` | The earlier period passed with the same count and link (100) |
| C02 | [transport.rs:295](../../crates/ironafs-client/src/owner/transport.rs#L295) | Ignore a late socket post-sample on an error | `owner::transport::tests::send_limit::lab_post_sample_stops_before_repeating_or_reading` | One socket error hint recorded. Expected zero (100) |
| C03 | [listing.rs:792](../../crates/ironafs-client/src/owner/listing.rs#L792) | Skip the pre-request drain before handoff | `listing::reuse::waiting_break_is_counted_before_the_first_send_and_cannot_cross_new_tickets` | Assertion failed (100) |
| C04 | [direct.rs:277](../../crates/ironafs-fuse/src/driver/direct.rs#L277) | End the mount on an interrupt for a finished request | `driver::direct::tests::late_interrupt_ignored` | Assertion failed (100) |
| C06 | [nodes.rs:125](../../crates/ironafs-client/src/mount_tables/nodes.rs#L125) | Reuse the old node id by keeping a node after FORGET | `mount::node_lifetimes` | Assertion failed (100) |
| C07 | [direct.rs:315](../../crates/ironafs-fuse/src/driver/direct.rs#L315) | Substitute the root for the header node on reads | `driver::direct::tests::header_node_is_handed_on` | Assertion failed (100) |
| C09 | [calls.rs:498](../../crates/ironafs-client/src/owner/calls.rs#L498) | Skip the last drain before the object answer | `mount::verdicts::refusals_are_checked` | Assertion failed (100) |
| C10 | [operations.rs:148](../../crates/ironafs-client/src/mount/operations.rs#L148) | Ignore all nonzero access masks after checking write | `mount::verdicts::access_answers` | Assertion failed (100) |
| C12 | [handles.rs:299](../../crates/ironafs-client/src/mount_tables/handles.rs#L299) | Let any handle use the read or list right | `mount::verdicts::kept_right_narrows` | Assertion failed (100) |
| C13 | [calls.rs:576](../../crates/ironafs-client/src/owner/calls.rs#L576) | Ignore the location ticket when applying the last permit check | `owner::listing::tests::held_read_checks_the_current_permit_of_each_server` | Assertion failed (100) |
| C14 | [listing.rs:911](../../crates/ironafs-client/src/owner/listing.rs#L911) | Stop reusing the two permitted connections | `mount::model::connections_are_kept` | Assertion failed (100) |
| C17 | [helper.rs:60](../../crates/ironafs-rx-lab/src/mount/helper.rs#L60) | Keep the awake helper armed during a settled idle receive | `mount::tests::helper_rests_while_idle` | Assertion failed (100) |
| C18 | [limit.rs:148](../../crates/ironafs-rx-lab/src/mount/limit.rs#L148) | Accept clock doubt in the watcher | `mount::limit::tests::mark_watcher_stops_on_a_failed_or_regressed_read` | Assertion failed (100) |
| C19 | [transport.rs:172](../../crates/ironafs-client/src/owner/transport.rs#L172) | Treat a refused final ACK as ordinary loss | `owner::transport::tests::send_limit::lab_refused_final_ack_ends_a_crossed_read_without_retrying` | Expected value missing (100) |
| C20 | [transport.rs:289](../../crates/ironafs-client/src/owner/transport.rs#L289) | Forget possible DATA handoff on an interrupted or failed system call | `owner::transport::tests::send_limit::lab_refusal_after_an_indeterminate_send_preserves_possible_handoff` | Assertion failed (100) |
| C21 | [packet.rs:289](../../crates/ironafs-rx/src/packet.rs#L289) | Accept every unknown packet type | `reject::types_are_classified_before_context_or_body` | Assertion failed (100) |
| C22 | [packet.rs:340](../../crates/ironafs-rx/src/packet.rs#L340) | Accept the extended ACK flag | `reject::ack_requires_full_plain_body_and_extended_flag_always_refuses` | Assertion failed (100) |
| C23 | [listing.rs:1178](../../crates/ironafs-client/src/owner/listing.rs#L1178) | Skip the binding's link-target size check | `mount::links::link_refuses_empty_and_overlong_planning_lengths_before_fetch` | Assertion failed (100) |
| C24 | [listing.rs:1174](../../crates/ironafs-client/src/owner/listing.rs#L1174) | Treat every wire link as a symbolic link | `mount::links::link_that_changed_since_the_previous_request_is_refused` | Assertion failed (100) |
| C25 | [calls.rs:276](../../crates/ironafs-client/src/owner/calls.rs#L276) | Keep the connection after handed silence | `mount::verdicts::deadline_ends_a_call` | Assertion failed (100) |
| C26 | [transport.rs:48](../../crates/ironafs-client/src/owner/transport.rs#L48) | Read twice the allowed packet batch in a turn | `transport::peer_flood_yields_at_read_batch_and_runs_due_work_first` | Assertion failed (100) |
| D01 | [mount.rs:70](../../crates/ironafs-rx-lab/src/mount.rs#L70) | Forget to close the owner when the binding loop ends | `mount::adapter::tests::closed_owner_cannot_start_another_binding` | A new binding started after close (100) |
| D02 | [mount.rs:52](../../crates/ironafs-rx-lab/src/mount.rs#L52) | Skip the close callback after the binding loop | `mount::tests::owner_closed_after_loop` | Assertion failed (100) |
| D03 | [fetch.rs:22](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L22) | Allow a file one byte above the lab range cap | `mount::verdicts::refusals_are_checked` | Assertion failed (100) |
| D04 | [listing.rs:63](../../crates/ironafs-client/src/mount_tables/listing.rs#L63) | Reuse the previous directory mark at a restart | `mount_tables::tests::start_begins_anew_even_when_the_accepted_page_is_empty` | Assertion failed (100) |
| E02 | [calls.rs:301](../../crates/ironafs-client/src/owner/calls.rs#L301) | Skip checking the link permit at settlement | `exchange::each_policy_and_shutdown_cut_settles_once` | Expected value missing (100) |
| E03 | [listing.rs:833](../../crates/ironafs-client/src/owner/listing.rs#L833) | Allow an old volume ID to survive a known changed location | `mount::location::moves_between_uses` | Unexpected error (100) |
| E04 | [transport.rs:544](../../crates/ironafs-client/src/owner/transport.rs#L544) | Count possible incoming DATA only in the identity-question exception | `mount::verdicts::server_repeat_only_refuses` | Unadmitted procedure failed to fence the read (100) |
| E05 | [transport.rs:548](../../crates/ironafs-client/src/owner/transport.rs#L548) | Reuse suspect counts after exhaustion | `owner::transport::tests::exhausting_the_suspect_count_drops_the_read_and_latches_the_fence` | Assertion failed (100) |
| E09 | [packet.rs:259](../../crates/ironafs-rx/src/packet.rs#L259) | Accept initiator ABORT on the outgoing decoder | `reject::abort_needs_acceptor_direction_nonzero_call_and_four_octets` | Assertion failed (100) |
| E10 | [packet.rs:273](../../crates/ironafs-rx/src/packet.rs#L273) | Accept a datagram above the wire cap | `reject::size_precedes_source_and_cap_is_inclusive` | Assertion failed (100) |
| E11 | [direct.rs:278](../../crates/ironafs-fuse/src/driver/direct.rs#L278) | Allow a made-up reply for driver-only refusals | `driver::direct::tests::mutations_refused` | Assertion failed (100) |
| G01 | [listing.rs:984](../../crates/ironafs-client/src/owner/listing.rs#L984) | Skip the allowlist on a decoded fileserver address | `listing::reuse::a_changed_address_retires_the_old_link_even_when_disallowed` | Assertion failed (100) |
| G02 | [service.rs:53](../../crates/ironafs-rx-lab/src/service.rs#L53) | Claim two capability words in the identity reply | `service::the_identity_answer_is_the_accepted_one_octet_for_octet` | Assertion failed (100) |
| G03 | [service.rs:16](../../crates/ironafs-rx-lab/src/service.rs#L16) | Accept a reset one octet shorter than the documented shape | `service::both_questions_have_the_recorded_shape` | Assertion failed (100) |
| G04 | [service.rs:32](../../crates/ironafs-rx-lab/src/service.rs#L32) | Use a fixed host UUID for each run | `listing::run_lists_names_in_order_and_draws_a_new_identity_each_time` | Assertion failed (100) |
| G05 | [acceptor.rs:57](../../crates/ironafs-rx/src/acceptor.rs#L57) | Match an incoming sponsor by address alone | `acceptor::sponsor_is_exact_current_and_selected_by_acceptance_then_order` | Assertion failed (100) |
| G06 | [acceptor.rs:621](../../crates/ironafs-rx/src/acceptor.rs#L621) | Commit an incoming call only after a reported socket success | `acceptor::attempt_error_spends_and_commits_and_pending_result_blocks_mutation` | Assertion failed (100) |
| G07 | [acceptor.rs:601](../../crates/ironafs-rx/src/acceptor.rs#L601) | Commit a reply that was refused before any socket attempt | `acceptor::refused_preparation_leaves_identity_watermark_serial_and_quota_uncommitted` | Expected value missing (100) |
| G10 | [calls.rs:617](../../crates/ironafs-client/src/owner/calls.rs#L617) | Allow an address ticket planned from a different entry | `owner::calls::tests::publication_requires_both_linked_location_tickets_and_the_selected_route` | Assertion failed (100) |
| G12 | [operations.rs:243](../../crates/ironafs-client/src/mount/operations.rs#L243) | Ignore a change in object kind on handle attributes | `mount::verdicts::kinds_change` | Unexpected success (100) |
| G14 | [limit.rs:178](../../crates/ironafs-rx-lab/src/mount/limit.rs#L178) | Treat EOF and a byte as an interrupted read | `mount::limit::tests::pipe_retries_only_an_interrupted_read` | Expected value missing (100) |
| G15 | [limit.rs:292](../../crates/ironafs-rx-lab/src/mount/limit.rs#L292) | Report an aborted run as good | `mount::limit::tests::parent_verdict_requires_both_timely_observations_and_success` | Assertion failed (100) |
| G17 | [mount.rs:176](../../crates/ironafs-client/src/mount.rs#L176) | Attach even if the root status describes a file | `mount::start_checks_root_before_attaching` | Unexpected success (100) |
| H01 | [listing.rs:1422](../../crates/ironafs-client/src/owner/listing.rs#L1422) | Treat undecided directory rights as permission | `mount::listings::names_need_grant` | Assertion failed (100) |
| H03 | [nodes.rs:82](../../crates/ironafs-client/src/mount_tables/nodes.rs#L82) | Permit one more new node than the node table bound | `mount_tables::tests::full_tables_allow_existing_lookups_releases_and_continuations` | Assertion failed (100) |
| H04 | [owner.rs:478](../../crates/ironafs-client/src/owner.rs#L478) | Retry a failed arrival sample | `mount::no_arrival_no_call` | Unexpected success (100) |
| H05 | [fetch.rs:415](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L415) | Skip the obligatory fetch for an empty read | `mount::verdicts::read_right_is_asked` | Unexpected error (100) |
| H06 | [handles.rs:69](../../crates/ironafs-client/src/mount_tables/handles.rs#L69) | Accept incomplete evidence that has no known mismatch | `mount::location::missing_evidence_ends_nothing` | Assertion failed (100) |
| H07 | [mount.rs:257](../../crates/ironafs-client/src/mount.rs#L257) | Omit noncritical extension tags | `mount::extensions_are_walked` | Assertion failed (100) |
| H08 | [calls.rs:274](../../crates/ironafs-client/src/owner/calls.rs#L274) | Retire the link on an on-time matched ABORT | `listing::reuse::matched_aborts_keep_the_connection_regardless_of_code` | The next call could not use the kept link (100) |

These initial selections passed with the plant. Where another test or
plant resolved the question, it is given in the last column.

| Plant | File and line | Fault | Test | Result and follow-up |
|---|---|---|---|---|
| A07 | [transport.rs:484](../../crates/ironafs-client/src/owner/transport.rs#L484) | Route a packet tagged with a different local endpoint | `transport::wrong_generation_reply_and_abort_do_not_settle_the_call` | Exit 0. The outgoing Rx matcher also checks the local generation. The removed routing guard has no isolated red result here. |
| A09 | [calls.rs:520](../../crates/ironafs-client/src/owner/calls.rs#L520) | Accept more than 64 receives before rechecking the batch | `fences::publication_drain_rechecks_time_after_a_batch_with_a_hint` | Exit 0. B01 uses the test that asserts the exact number of reads before the clock check. |
| A11 | [listing.rs:984](../../crates/ironafs-client/src/owner/listing.rs#L984) | Accept an address outside the one named file endpoint | `listing::reuse::a_foreign_address_in_a_good_location_reply_is_not_sent` | Exit 0. The supplied model also fences destinations at the owner hand-off. G01 checks the separate location-selection guard. |
| A16 | [transport.rs:295](../../crates/ironafs-client/src/owner/transport.rs#L295) | Repeat a socket attempt after a cutoff verdict | `owner::transport::tests::send_limit::lab_same_hold_repeat_rechecks_owner_after_error_or_interruption` | Exit 0. This case puts the time step after the socket sample. C02 uses a step during the attempt and checks that error handling has yet to start. |
| A35 | [fetch.rs:453](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L453) | Ignore version changes in every piece after the first | `mount::verdicts::a_changed_second_piece_refuses_the_whole_range` | Exit 0. The assembly also compares each piece with the first. B04 supplies the wrong version to both comparisons. |
| B02 | [calls.rs:433](../../crates/ironafs-client/src/owner/calls.rs#L433) | Ignore a ticket's admission period | `fences::a_ticket_from_before_closing_is_refused_after_admission_reopens` | Exit 0. The closing also invalidates the connection. C01 isolates the period with an otherwise current ticket. |
| B03 | [transport.rs:295](../../crates/ironafs-client/src/owner/transport.rs#L295) | Ignore a late socket sample after a send error | `owner::transport::tests::send_limit::lab_post_sample_stops_before_repeating_or_reading` | Exit 0 before the test checked the hint count. C02 repeats the plant with the stronger assertion. |
| B06 | [listing.rs:792](../../crates/ironafs-client/src/owner/listing.rs#L792) | Skip the first request drain | `mount::verdicts::break_at_each_point` | Exit 0. The selected case checked the final result. C03 asserts that the break was read before the first hand-off. |
| C11 | [fetch.rs:22](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L22) | Allow a file one byte above the lab range cap | `mount::verdicts::lengths_not_served` | Exit 0. The mount can report attributes of an oversized file. D03 tests opening it. |
| C15 | [listing.rs:63](../../crates/ironafs-client/src/mount_tables/listing.rs#L63) | Reuse the old listing mark on a restart | `mount::listings::start_begins_anew` | Exit 0. D04 checks an old cookie after a new nonempty page has been recorded. |
| C16 | [mount.rs:70](../../crates/ironafs-rx-lab/src/mount.rs#L70) | Forget to close the owner when the binding loop ends | `mount::tests::owner_closed_after_loop` | Exit 0. The loop fixture observes its close callback. D01 exercises the real owner. D02 plants a fault at the callback call site. |
| G11 | [nodes.rs:82](../../crates/ironafs-client/src/mount_tables/nodes.rs#L82) | Permit one more new node than the node table bound | `mount::full_tables` | Exit 0. The integration test fills the handle table. H03 fills the node table. |
| H02 | [calls.rs:607](../../crates/ironafs-client/src/owner/calls.rs#L607) | Omit interior ticket suspect-count checks | `owner::calls::tests::publication_checks_every_ticket_including_the_middle` | Exit 0. The batch check in the drain still rejects the changed middle ticket. |

| J01 | [operations.rs:68](../../crates/ironafs-client/src/mount/operations.rs#L68) | Return an object outcome without its check | `object_answers_without_checks_fail_closed` | Access instead of Protocol (100) |
| J02 | [listing.rs:716](../../crates/ironafs-client/src/owner/listing.rs#L716) | Accept a held directory grant without matching it | `prepared_directory_answers_carry_and_check_their_authority` | Altered authority accepted (100) |
| J03 | [transport.rs:496](../../crates/ironafs-client/src/owner/transport.rs#L496) | Skip the tick before choosing the sponsor at receive | `silence_at_the_read_sample_ends_the_callback_sponsor` | No expiry verdict at the read (100) |
| J04 | [mount_tables.rs:212](../../crates/ironafs-client/src/mount_tables.rs#L212) | Commit a lookup even when the reply is refused | `mount_tables::tests::refused_reply_records_nothing`, `mount::listings::refused_reply_records_nothing` | Refused lookup remained usable (100) |
| J05 | [calls.rs:433](../../crates/ironafs-client/src/owner/calls.rs#L433) | Fence by period alone | `break_at_each_point`, `crossed_status_sends_no_data_and_crossed_parent_records_no_lookup` | Crossed publication accepted and wrong RPC sequence (100) |
| J06 | [transport.rs:256](../../crates/ironafs-client/src/owner/transport.rs#L256) | Skip the planning-ticket fence before the send | `a_stale_plan_does_not_start_callback_clock_doubt` | No stale verdict at the send check (100) |
| J07 | [operations.rs:260](../../crates/ironafs-client/src/mount/operations.rs#L260) | Replay cached bytes for a second read of the same node | `next_request_next_version` | Earlier bytes returned (100) |
| J08 | [fetch.rs:212](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L212) | Accept a data status of the wrong kind | `change_between_status_and_data` | Wrong kind returned data (100) |
| J09 | [listing.rs:1005](../../crates/ironafs-client/src/owner/listing.rs#L1005) | Keep a connection after a malformed or mismatched reply | `change_between_status_and_data` | The next request timed out on the kept link (100) |
| J10 | [fs.rs:355](../../crates/ironafs-proto/src/codec/fs.rs#L355) | Accept both unsupported extents and upper words | `lengths_not_served` | 2 GiB extent exposed (100) |
| J11 | [operations.rs:389](../../crates/ironafs-client/src/mount/operations.rs#L389) | Treat any wire link as a symbolic link | `no_execute_link_refusals_are_checked` | No-execute link exposed (100) |
| J12 | [mount.rs:273](../../crates/ironafs-client/src/mount.rs#L273) | Remove both runner latches for owner refusal | `policy_or_veto_ends_mount` | Runner continued after policy withdrawal (100) |
| J13 | [error.rs:14](../../crates/ironafs-client/src/mount/error.rs#L14) | Map identity exhaustion to Protocol | `exhausted_connection_identities_refuse_with_busy` | Protocol instead of Busy (100) |
| J14 | [helper.rs:85](../../crates/ironafs-rx-lab/src/mount/helper.rs#L85) | Ignore the awake timeout | `helper_ends_what_hangs`, `helper_stays_armed_after_major_only_init_reply` | Startup and major-only INIT missed exit 124 (100) |
| J15 | [mount.rs:51](../../crates/ironafs-rx-lab/src/mount.rs#L51) | Omit the fresh helper arm before close | `helper_ends_what_hangs` | Fresh close exited 124 instead of 0 (100) |
| J16 | [driver.rs:529](../../crates/ironafs-fuse/src/driver.rs#L529) | Treat ENODEV as an interruption | `driver::direct::tests::loop_ends` | EOF instead of DeviceGone (100) |
| J17 | [owner.rs:480](../../crates/ironafs-client/src/owner.rs#L480) | Omit the cap at the sending mark | `silent_mount_start_caps_its_call_at_the_sending_mark`, `lab_mount_deadline_and_outgoing_poll_use_the_earlier_bound` | Deadline exceeded the mark (100) |
| J18 | [calls.rs:395](../../crates/ironafs-client/src/owner/calls.rs#L395) | Wait on the awake clock in lab mode | `lab_poll_wait_ends_at_the_boot_mark_across_suspend` | Poll woke beyond the boot bound (100) |
| J19 | [fetch.rs:469](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L469) | Slice each piece from zero | `large_reads_clip_to_eof_and_only_fetch_intersecting_pieces` | Cross-piece read returned Protocol (100) |
| J20 | [fetch.rs:215](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L215) | Skip the data reply link-kind check | `link_rechecks_the_data_reply_kind_and_version` | Wrong link kind returned a target (100) |
| J21 | [fs.rs:356](../../crates/ironafs-proto/src/codec/fs.rs#L356) | Accept upper words while keeping the 2 GiB rejection | `lengths_not_served` | Invalid upper word exposed an 8-byte extent (100) |
| J22 | [helper.rs:85](../../crates/ironafs-rx-lab/src/mount/helper.rs#L85) | Ignore the timeout only for a hung write | `helper_ends_what_hangs` | Write missed exit 124 (100) |
| J23 | [helper.rs:85](../../crates/ironafs-rx-lab/src/mount/helper.rs#L85) | Ignore the timeout only for a hung close | `helper_ends_what_hangs` | Close missed exit 124 (100) |
| J24 | [helper.rs:85](../../crates/ironafs-rx-lab/src/mount/helper.rs#L85) | Ignore the timeout only while waiting for INIT | `helper_ends_what_hangs` | Missing INIT missed exit 124 (100) |
| J25 | [transport.rs:447](../../crates/ironafs-client/src/owner/transport.rs#L447) | Skip counting decoded incoming starts discarded by a drain | `crossed_first_contact_retries_once_then_publishes_current_tickets` | Repeated admitted reset failed to fence publication (100) |
| J26 | [mount.rs:273](../../crates/ironafs-client/src/mount.rs#L273) | Omit the answer latch for owner refusal | `policy_or_veto_ends_mount` | Answer left the stop latch clear (100) |
| J27 | [mount.rs:370](../../crates/ironafs-client/src/mount.rs#L370) | Omit the check for owner refusal at request end | `policy_or_veto_ends_mount` | Request end missed the refusal (100) |

### macOS follow-up plants

The following selections ran on macOS Arm64 at `b32b9176` plus the test
changes, with one fault at a time.

| Plant | File and line | Fault | Test | Deciding result |
|---|---|---|---|---|
| L01 | [listing.rs:792](../../crates/ironafs-client/src/owner/listing.rs#L792) | Omit the mount’s first drain | `mount::idle::limited_mount_cannot_use_idle_data_for_the_next_location_call`, `mount::idle::limited_mount_discards_matching_idle_file_data_on_the_kept_connection`, `mount::idle::limited_mount_drops_idle_identity_and_counts_a_possible_break`, `mount::idle::limited_mount_refuses_a_full_idle_queue_without_sending` | Idle entry displaces fresh entry, idle file DATA or identity remains queued at the first send, and the full queue permits a request (100) |
| L02 | [transport.rs:453](../../crates/ironafs-client/src/owner/transport.rs#L453) | Route drained packets as ordinary live input | `mount::idle::limited_mount_drops_idle_identity_and_counts_a_possible_break` | The possible break reaches the callback procedure selector (100) |
| L03 | [limit.rs:253](../../crates/ironafs-rx-lab/src/mount/limit.rs#L253) | Omit the check before receive | `mount::limit::tests::serving_thread_checks_before_receive_and_after_device_io` | Receive enters the device at the mark (100) |
| L04 | [limit.rs:253](../../crates/ironafs-rx-lab/src/mount/limit.rs#L253) | Omit the check after receive | `mount::limit::tests::serving_thread_checks_before_receive_and_after_device_io` | Receive returns to the driver at the mark (100) |
| L05 | [limit.rs:260](../../crates/ironafs-rx-lab/src/mount/limit.rs#L260) | Omit the check after send | `mount::limit::tests::serving_thread_checks_before_receive_and_after_device_io` | Send returns to the driver at the mark (100) |
| L06 | [transport.rs:289](../../crates/ironafs-client/src/owner/transport.rs#L289) | Record a blocked first send as handed | `owner::transport::tests::send_limit::lab_blocked_first_data_uses_a_fresh_checked_attempt` | The blocked attempt is marked handed (100) |
| L07 | [transport.rs:399](../../crates/ironafs-client/src/owner/transport.rs#L399) | Handle cutoff before accounting for an attempted answer | `owner::transport::tests::send_limit::lab_attempted_answer_is_accounted_before_cutoff` | The acceptor still has an unsettled action (100) |
| L08 | [transport.rs:546](../../crates/ironafs-client/src/owner/transport.rs#L546) | Exclude procedure 205 from the before-drop count | `listing::run_drops_procedure_205_silently_and_counts_it` | Suspect count is one instead of two (100) |
| L09 | [transport.rs:473](../../crates/ironafs-client/src/owner/transport.rs#L473) | Judge the input before applying a cancellation raised during receive | `fences::a_cancel_during_a_read_ends_the_incoming_call_before_its_datagram_is_judged` | The cancelled sponsor still has matching input (100) |
| L10 | [limit.rs:171](../../crates/ironafs-rx-lab/src/mount/limit.rs#L171) | Retry a permanent pipe error | `mount::limit::tests::pipe_does_not_drop_a_permanent_read_error` | The watcher makes a further read (100) |
| L11 | [listing.rs:737](../../crates/ironafs-client/src/owner/listing.rs#L737) | Accept a replacement error after its original deadline | `listing::path::identity::held::replacement_error_claim_uses_only_the_original_deadline` | An expired deadline is accepted (100) |
| L12 | [mount_tables.rs:146](../../crates/ironafs-client/src/mount_tables.rs#L146) | Retain caller attestation at the end of a request | `mount_tables::tests::one_caller_record_is_cleared_at_every_request_end` | The caller slot remains occupied (100) |
| L13b | [fetch.rs:226](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L226) | Allow a short link with a matching short status at decode and omit the planning-extent comparison at publication | `mount::links::link_refuses_a_short_reply` | A three-octet target replaces a planned four-octet target (100) |
| L14 | [listing.rs:1191](../../crates/ironafs-client/src/owner/listing.rs#L1191) | Drop the last octet of every returned link target | `mount::links::link_fetch_returns_all_octets_with_lookup_alone`, `mount::adapter::tests::model_link_attributes_and_readlink_keep_mount_points_out` | The last expected target octet is absent (100) |
| L15 | [operations.rs:102](../../crates/ironafs-client/src/mount/operations.rs#L102) | Omit the caller check for READLINK | `mount::links::link_cannot_use_another_callers_authority` | A different caller’s capability allows a target read (100) |
| L16 | [calls.rs:433](../../crates/ironafs-client/src/owner/calls.rs#L433) | Compare the period alone at the ticket fence | `listing::path::identity::held::held_object_refusals_check_breaks_after_preparation`, `listing::path::identity::held::held_reads_check_breaks_after_all_four_answers_are_prepared`, `mount::links::link_target_cannot_pass_a_crossed_publication_fence`, `owner::calls::tests::publication_checks_every_ticket_including_the_middle` | Crossed answers, refusals or a crossed interior ticket still pass (100) |
| L17 | [transport.rs:277](../../crates/ironafs-client/src/owner/transport.rs#L277) | Treat destination refusal of first DATA as no room | `owner::transport::tests::send_limit::lab_destination_refusal_is_terminal_without_counting_a_socket_error` | The destination verdict fails to settle the call (100) |
| L18 | [acceptor.rs:29](../../crates/ironafs-rx/src/acceptor.rs#L29) | Expire incoming work after 61 seconds | `acceptor::expiry_and_boot_doubt_have_exact_boundaries` | The candidate remains ready at 60 seconds (100) |
| L19 | [transport.rs:126](../../crates/ironafs-client/src/owner/transport.rs#L126) | Skip the owner’s post-attempt time check | `owner::transport::tests::send_limit::lab_owner_post_sample_catches_time_after_the_socket_sample` | Time advanced after the socket sample and the cutoff was missed (100) |
| L20 | [calls.rs:22](../../crates/ironafs-client/src/owner/calls.rs#L22) | Double the drain limit | `listing::reuse::a_break_past_the_drain_budget_is_counted_by_the_next_request`, `listing::reuse::both_drains_stop_at_the_budget_and_deadline_wins_in_the_same_batch` | The first drain consumes excess input and fails to leave it for the next request (100) |
| L21 | [acceptor.rs:447](../../crates/ironafs-rx/src/acceptor.rs#L447) | Allow a noncumulative ACK to end an incoming call | `acceptor::ack_end_requires_full_plain_cumulative_ack_after_acceptance` | The live reply disappears (100) |
| L22 | [acceptor.rs:444](../../crates/ironafs-rx/src/acceptor.rs#L444) | Ignore matching incoming ABORT | `acceptor::initiator_abort_matches_before_body_and_preserves_only_used_numbers` | Prepared incoming work remains ready (100) |
| L23 | [packet.rs:283](../../crates/ironafs-rx/src/packet.rs#L283) | Accept jumbo DATA | `reject::context_precedes_jumbo_and_data_requires_valid_sequence_and_shape` | The decoder accepts a disallowed flag (100) |
| L24 | [call.rs:236](../../crates/ironafs-rx/src/machine/call.rs#L236) | Allow an octet over the reply cap | `machine::receive::cap_counts_prefix_and_gaps_and_purges_without_a_final_ack` | Over-cap reassembly fails to report ReplyTooLarge (100) |
| L25 | [call.rs:192](../../crates/ironafs-rx/src/machine/call.rs#L192) | Treat a duplicate gap as new DATA | `machine::receive::duplicate_and_window_feedback_hear_without_overwriting_or_acking` | The duplicate consumes reply space (100) |
| L26 | [call.rs:260](../../crates/ironafs-rx/src/machine/call.rs#L260) | Ignore the next contiguous held piece | `machine::receive::gap_repeat_delays_and_final_gap_completes_at_once` | The gap never completes correctly (100) |
| L27 | [handles.rs:319](../../crates/ironafs-client/src/mount_tables/handles.rs#L319) | Keep the handle live after a known location change | `mount::location::information_and_reads_apply_live_incarnation_changes`, `mount_tables::tests::location_difference_ends_only_that_handle_and_its_cookies` | A later matching value revives the handle (100) |
| L28 | [driver.rs:537](../../crates/ironafs-fuse/src/driver.rs#L537) | Accept a short device write | `mount::adapter::tests::short_write_rejects_original_and_stops_the_runner` | A short send is accepted by the runner (100) |
| L29 | [transport.rs:223](../../crates/ironafs-client/src/owner/transport.rs#L223) | Skip the owner time check before first DATA | `owner::transport::tests::send_limit::lab_owner_clock_checks_first_data_and_both_sides_of_answer_preparation` | The cutoff lands in the wrong part of the send path (100) |
| L30 | [calls.rs:396](../../crates/ironafs-client/src/owner/calls.rs#L396) | Poll on awake time in lab mode | `owner::transport::tests::send_limit::lab_poll_reaches_the_boot_bound_during_suspend_without_advancing_awake_time` | The wait uses the awake clock during suspend (100) |
| L31 | [listing.rs:1198](../../crates/ironafs-client/src/owner/listing.rs#L1198) | Reuse the first successful link target | `mount::links::link_refetches_after_success_and_respects_the_current_server_refusal` | The second request sees the earlier target (100) |
| L32b | [calls.rs:594](../../crates/ironafs-client/src/owner/calls.rs#L594) | Retry a failed submission sample | `listing::path::identity::held::held_check_samples_again_after_drain` | A held answer passes after a failed final clock sample (100) |
| L33 | [direct.rs:435](../../crates/ironafs-fuse/src/driver/direct.rs#L435) | Settle a replacement as the original answer | `mount::adapter::tests::final_check_replaces_open_and_discards_its_handle` | The abandoned handle stays usable (100) |
| L34 | [transport.rs:516](../../crates/ironafs-client/src/owner/transport.rs#L516) | Continue the read batch after an ACK becomes due | `transport::a_delay_ack_due_during_a_read_ends_the_batch` | The next input is read before due work (100) |
| L35 | [packet.rs:319](../../crates/ironafs-rx/src/packet.rs#L319) | Accept sequence zero in DATA | `reject::context_precedes_jumbo_and_data_requires_valid_sequence_and_shape` | The decoder misses BadSequence (100) |
| L36 | [acceptor.rs:373](../../crates/ironafs-rx/src/acceptor.rs#L373) | Treat procedure 205 as a reset | `listing::run_drops_procedure_205_silently_and_counts_it` | Procedure 205 draws a datagram (100) |
| L37 | [machine.rs:391](../../crates/ironafs-rx/src/machine.rs#L391) | Remove both local-generation checks from outgoing receive | `transport::wrong_generation_reply_and_abort_do_not_settle_the_call` | Wrong-generation DATA or ABORT reaches the outgoing call (100) |
| L38 | [acceptor.rs:322](../../crates/ironafs-rx/src/acceptor.rs#L322) | Match incoming control across remote ports | `acceptor::wrong_control_endpoint_or_direction_does_not_end_the_reply` | An ACK from a different endpoint ends the reply (100) |
| L40 | [owner.rs:348](../../crates/ironafs-client/src/owner.rs#L348) | Leave admission open under a denying policy | `exchange::denying_anonymous_access_closes_open_admission` | Restoring policy admits a file open before closing (100) |
| L41 | [owner.rs:452](../../crates/ironafs-client/src/owner.rs#L452) | Omit the fault after a failed closing sample | `owner::transport::tests::a_failed_finish_sample_faults_the_acceptor` | The acceptor clock remains usable (100) |
| L42 | [owner.rs:621](../../crates/ironafs-client/src/owner.rs#L621) | Tighten the closing bound by a millisecond | `fences::closing_uses_the_same_bound_at_open_and_finish` | The boundary sample unexpectedly vetoes work (100) |
| L43 | [transport.rs:223](../../crates/ironafs-client/src/owner/transport.rs#L223) | Skip checks before the ordinary ACK sends | `exchange::each_ack_form_obeys_its_send_fence` | An ACK is allowed across its send fence (100) |
| L44 | [handles.rs:128](../../crates/ironafs-client/src/mount_tables/handles.rs#L128) | Permit another handle when the table is full | `mount::full_tables` | A full handle table proceeds to request processing (100) |
| L45 | [direct.rs:257](../../crates/ironafs-fuse/src/driver/direct.rs#L257) | Continue after a frame error | `driver::direct::tests::frame_error_ends_without_reply_or_another_receive` | The malformed frame no longer ends the loop (100) |
| L46b | [direct.rs:264](../../crates/ironafs-fuse/src/driver/direct.rs#L264) | Suppress the owed EIO before INIT | `driver::direct::tests::request_before_init_gets_eio_and_can_negotiate` | The early request receives no error reply (100) |
| L47 | [direct.rs:268](../../crates/ironafs-fuse/src/driver/direct.rs#L268) | Continue after a second INIT | `driver::direct::tests::second_init_gets_eio_and_ends_serving` | The loop proceeds after the refused negotiation (100) |
| L48b | [model.rs:580](../../crates/ironafs-rx-lab/src/model.rs#L580) | Allow a direct model send to a foreign endpoint | `model::tests::transport_guards_destination` | The direct send is accepted (100) |
| L49 | [transport.rs:543](../../crates/ironafs-client/src/owner/transport.rs#L543) | Skip before-drop counting while closing | `owner::transport::tests::closing_counts_cut_prefixes_until_admission_is_closed` | A cut prefix is not counted during closing (100) |
| L50b | [owner.rs:223](../../crates/ironafs-client/src/owner.rs#L223) | Do not seed the receive clocks when a connection opens | `transport::open_and_start_share_the_first_clock_era_with_the_acceptor` | An incoming candidate is judged in the wrong clock era (100) |
| L51 | [owner.rs:330](../../crates/ironafs-client/src/owner.rs#L330) | Omit the generation check before prepared hand-off | `owner::transport::tests::handoff_checks_generation_and_closing_on_prepared_action` | A prepared datagram reaches the transport on a retired generation (100) |
| L53 | [calls.rs:500](../../crates/ironafs-client/src/owner/calls.rs#L500) | Skip the authority check on two tickets | `fences::publication_checks_both_ticket_times_and_fences_before_stale` | The pair passes with rights withdrawn (100) |
| L54 | [listing.rs:1004](../../crates/ironafs-client/src/owner/listing.rs#L1004) | Keep a connection after a reply fails decoding | `listing::reuse::address_identity_mismatch_retires_location_but_unusable_address_keeps_it`, `listing::reuse::invalid_and_unanswered_calls_replace_only_their_connection` | The next request cannot use the expected replacement connection (100) |
| L55 | [calls.rs:254](../../crates/ironafs-client/src/owner/calls.rs#L254) | Do not evaluate the bytes of a discarded reply | `listing::reuse::discarded_data_is_judged_by_the_wire_reply_and_the_granted_directory_body` | A malformed discarded reply leaves the wrong connection in use (100) |
| L56 | [listing.rs:909](../../crates/ironafs-client/src/owner/listing.rs#L909) | Reuse the file connection when the location UUID changes | `listing::reuse::a_changed_location_replaces_the_fileserver_connection` | The next file reply requires a fresh connection (100) |
| L57 | [owner.rs:311](../../crates/ironafs-client/src/owner.rs#L311) | Apply callback service loss to location connects too | `exchange::clean_service_loss_leaves_location_permitted` | A clean closing refuses a fresh location connection (100) |
| L58 | [owner.rs:161](../../crates/ironafs-client/src/owner.rs#L161) | Disable the owner endpoint allowlist | `listing::reuse::foreign_destinations_never_reach_the_transport_for_any_call` | A foreign destination reaches the transport or obtains a reply verdict (100) |
| L59 | [listing.rs:30](../../crates/ironafs-client/src/mount_tables/listing.rs#L30) | Mask off the high bit before interpreting a cookie | `mount_tables::tests::foreign_cookies_and_high_bit_are_stale_before_fetching` | A high-bit cookie is accepted (100) |
| L60 | [owner.rs:32](../../crates/ironafs-client/src/owner.rs#L32) | Allow closing for 500 ms | `owner::tests::an_unclean_closing_retires_the_location_connection`, `owner::transport::tests::send_limit::lab_begin_and_fetch_finish_overdue_closing_before_reading_idle_input` | Overdue closing leaves location work or an idle drain eligible (100) |
| L61 | [transport.rs:264](../../crates/ironafs-client/src/owner/transport.rs#L264) | Omit the retry of the same held bytes | `owner::transport::tests::send_limit::lab_same_hold_repeat_rechecks_owner_after_error_or_interruption` | Only one attempt follows the scripted socket error (100) |
| L62 | [transport.rs:453](../../crates/ironafs-client/src/owner/transport.rs#L453) | Route idle identity as if an accepted file call sponsored it | `mount::idle::limited_mount_drops_idle_identity_and_counts_a_possible_break` | The transport records an idle callback answer (100) |
| L63 | [operations.rs:351](../../crates/ironafs-client/src/mount/operations.rs#L351) | Allow opens with incomplete location evidence | `mount::location::opens_require_complete_location_before_file_calls` | An open proceeds past the incomplete location entry (100) |
| L64 | [owner.rs:359](../../crates/ironafs-client/src/owner.rs#L359) | Skip connection retirement when the closing entry sample fails | `owner::tests::failed_closing_entry_retires_location_before_finish` | The location link remains open on entry (100) |
| L65 | [transport.rs:264](../../crates/ironafs-client/src/owner/transport.rs#L264) | Change the payload on a same-hold retry | `owner::transport::tests::send_limit::lab_same_hold_repeat_rechecks_owner_after_error_or_interruption` | The retry sends different bytes (100) |
| L66 | [acceptor.rs:386](../../crates/ironafs-rx/src/acceptor.rs#L386) | Allow a pending reply to be displaced before its attempt | `acceptor::ready_overlap_then_lost_ack_and_restart_commit_only_at_attempt` | Another incoming call displaces the ready reply (100) |
| L67 | [owner.rs:353](../../crates/ironafs-client/src/owner.rs#L353) | Restore the withdrawn permit during closing | `exchange::location_permit_never_returns_to_a_fenced_connection` | A location open passes while admission is still closing (100) |
| L69 | [policy.rs:72](../../crates/ironafs-client/src/policy.rs#L72) | Open under an effective policy denying anonymous access | `exchange::effective_policy_controls_each_server_kind` | A denied policy permits a location or file open (100) |
| L70 | [owner.rs:32](../../crates/ironafs-client/src/owner.rs#L32) | Allow closing for 500 ms at a simultaneous location deadline | `fences::an_overdue_closing_outranks_a_location_deadline_at_the_same_sample` | The call does not report Closed at the overdue boundary (100) |
| L71 | [listing.rs:695](../../crates/ironafs-client/src/owner/listing.rs#L695) | Reject lost authority before evaluating the held tickets | `owner::listing::tests::prepared::held_check_reports_a_crossed_ticket_before_a_lost_right` | A crossed directory check reports Rights instead of Stale (100) |
| L72 | [fetch.rs:434](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L434) | Reject the second planned whole-file piece | `listing::troubles::a_second_file_piece_can_arrive_twice_late_or_never` | The whole-file fixture cannot complete the read (100) |
| L73 | [calls.rs:599](../../crates/ironafs-client/src/owner/calls.rs#L599) | Check only file ticket times during drain and final publication | `owner::calls::tests::publication_requires_both_linked_location_tickets_and_the_selected_route` | An expired location address ticket passes with current file tickets (100) |
| L74 | [calls.rs:599](../../crates/ironafs-client/src/owner/calls.rs#L599) | Omit the first location ticket from both time checks | `owner::calls::tests::publication_requires_both_linked_location_tickets_and_the_selected_route` | A doubtful location entry ticket passes with current address and file tickets (100) |

These three macOS selections passed with the fault planted. Another test
catches each fault.

| Plant | Fault | Selected test | Coverage |
|---|---|---|---|
| L39 | Check only the first ticket's time at final publication. | `fences::publication_checks_both_ticket_times_and_fences_before_stale` | Exit 0. The drain also checks times. With the same fault `fences::publication_refuses_a_result_ticket_that_expires_after_drain` fails: a ticket that expires between the drain and the publication passes (100). L73 and L74 remove checks in both places for location tickets. |
| L52 | Omit closing on a policy refusal. | `exchange::location_permit_never_returns_to_a_fenced_connection` | Exit 0. L40 plants the same fault and catches it with `exchange::denying_anonymous_access_closes_open_admission`, which tries a fresh file open after restoring policy. L67 checks the fenced location connection. |
| L68 | Fail the call on a duplicate of an already assembled reply fragment. | `listing::troubles::a_second_file_piece_can_arrive_twice_late_or_never` | Exit 0. The listing case repeats a packet in the second piece's reply. With the same fault `machine_invariants::tests::seeded_outgoing_scripts_match_the_reference` in `ironafs-rx` fails: the call ends with `ProtocolViolation` (100). L25 checks duplicate fragments still held across a gap. |

### Linux plants

Each plant passed a separate compile check for the Arm64 glibc Linux
test targets.

| Plant | File and line | Fault | Test | Linux plant result |
|---|---|---|---|---|
| K01 | [timed.rs:95](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L95) | Return from the mark watcher without ending the process | `mount::tests::kernel::cutoff::mark_cuts_off_startup_idle_calls_and_owed_replies` | Caught in kernel CI at `cutoff.rs:281`: the child did not end at the mark |
| K02 | [timed.rs:89](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L89) | Return after parent-pipe EOF without ending the child | `mount::tests::kernel::lab::killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount` | Caught in kernel CI at `lab.rs:271`: the child's exit was not observed |
| K03 | [timed.rs:60](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L60) | Skip dump suppression when starting the process | `mount::tests::kernel::cutoff::refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Caught in kernel CI at `cutoff.rs:201`: the serving child could be dumped |
| K04 | [timed.rs:282](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L282) | Count fallback detach as timely | `mount::tests::kernel::cutoff::late_or_doubtful_detach_finishes_cleanup_and_fails_the_run` | Caught in kernel CI at `cutoff.rs:53`: the late detach was not reported |
| K05 | [linux.rs:111](../../crates/ironafs-rx-lab/src/mount/linux.rs#L111) | Omit the child's privilege check | `mount::tests::kernel::isolation_is_checked` | Caught in kernel CI at `kernel.rs:388`, by another symptom than planned: the child served on instead of exiting 77, so the test's wait for its end ran out |
| K06 | [udp4.rs:191](../../crates/ironafs-net/src/udp4.rs#L191) | Allow a socket attempt to a port outside both endpoints | `link::neither_guard_hands_packets_to_the_wrong_address_or_port_for_either_server` | Caught in the container at `link.rs:385` |
| K07 | [calls.rs:131](../../crates/ironafs-client/src/owner/calls.rs#L131) | Skip the drain at lab begin | `link::lab_loopback_drains_idle_input_and_stops_the_final_ack_at_the_mark` | Caught in the container at `link.rs:279` |
| K08 | [timed.rs:230](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L230) | Misreport a successful child as aborted | `mount::tests::kernel::lab::mount_lab_lists_stats_reads_without_answering_an_idle_call` | Caught in kernel CI at `lab.rs:173` |
| K09 | [timed.rs:222](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L222) | Allow parent to hold the device descriptor until the child exits | `mount::tests::kernel::lab::mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches` | Caught in kernel CI at `lab.rs:88`: the parent still held the device |
| K10 | [timed.rs:79](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L79) | Let stdout on /dev/null stand in for the parent pipe | `mount::tests::kernel::cutoff::refuses_invalid_handoffs_before_start_and_aborts_without_a_core` | Caught in kernel CI at `cutoff.rs:174`, by another symptom than planned: the child ended by signal 6 instead of exit 1 with the missing-pipe message |
| K11 | [linux.rs:82](../../crates/ironafs-rx-lab/src/mount/linux.rs#L82) | Allow the outer namespace | `lab::mount_lab_refuses_outer_namespace_before_announcing_servers` | Caught in the container at `lab.rs:30` |
| K12 | [linux.rs:92](../../crates/ironafs-rx-lab/src/mount/linux.rs#L92) | Allow shared mount propagation | `mount::tests::kernel::isolation_is_checked` | Caught in kernel CI at `kernel.rs:550`: the shared mount was accepted |
| K13 | [driver.rs:529](../../crates/ironafs-fuse/src/driver.rs#L529) | Make ENODEV a receive failure | `ironafs-fuse`: `driver::mount_tests::mount_serves_scripted_tree_and_enforces_read_only_rules` | Caught in kernel CI at `mount_tests.rs:768`. It was planned for `mount::tests::kernel::outside_unmount`, which did not run in that build. K17 covers that test |

K13 depends on the kernel delivering ENODEV during receive. J16 forces
that branch with a scripted device.

The kernel plants ran on the four glibc lanes with a mount (Ubuntu 24.04
and 26.04, x86-64 and Arm64) on a branch that is never merged. Their
named tests failed on all four. The g3 job
(`161432101969`) also failed the model parent-loss case with
“child exceeded the parent-loss bound”. They shared builds, chosen so that each breaks
its own test: K01 with K04; K02 with K08 and K12; K03 with K09; K05 with
K10; and K13 with K10. The first build held K05 with K01 and K04.
K05 ran again without them and failed the same way. K10's result
is from the build with K05, because K13 ends the job before K10's test.
K06, K07 and K11 each ran alone in the Linux container; one test
failed and 54 passed each time.

### Further Linux plants

K08 checks the clean verdict. K18 supplies a responder datagram to the
peer recorder after clean detach and makes the callback-silence assertion
itself fail.

| Plant | File and line | Expected deciding result | Test | Outcome |
|---|---|---|---|---|
| K14 | [helper.rs:82](../../crates/ironafs-rx-lab/src/mount/helper.rs#L82) | Self-open outlasted the helper witness bound. | `mount::tests::kernel::helper_ends_self_open` | Caught in kernel CI at `kernel.rs:470`, as expected |
| K15 | [kernel.rs:598](../../crates/ironafs-rx-lab/src/mount/tests/kernel.rs#L598) | Session ended before detach, session subprocess sees mount still present. | `mount::tests::kernel::mount_ends_before_accounts` | Caught in kernel CI at `kernel.rs:603`, as expected |
| K16 | [linux.rs:252](../../crates/ironafs-rx-lab/src/mount/linux.rs#L252) | Killed parent case finds the mount still present and exits 101 instead of 137. Spawn-failure parent case finds the mount still present. | `mount::tests::kernel::dead_child_leaves_no_mount`, `mount::tests::kernel::child_spawn_failure_detaches_mount` | Caught in kernel CI at `kernel.rs:530` and `kernel.rs:645`, as expected. The case for the teardown order fails too (`kernel.rs:603`) |
| K17 | [mount.rs:50](../../crates/ironafs-rx-lab/src/mount.rs#L50) | Idle parent status 1 instead of 0 after outside unmount (DESTROY or ENODEV). | `mount::tests::kernel::outside_unmount` | Caught in kernel CI at `kernel.rs:494`, as expected |
| K18 | [lab.rs:178](../../crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs#L178) | A peer received an idle callback answer, after successful verdict and detach. | `mount::tests::kernel::lab::mount_lab_lists_stats_reads_without_answering_an_idle_call` | Caught in kernel CI at `peers.rs:175`, as expected |
| K19 | [fetch.rs:492](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L492) | Large has the wrong digest at the expected length. The 32 bytes across the boundary differ. | `mount::tests::kernel::acceptance::file_sizes_match_digests`, `mount::tests::kernel::acceptance::middle_read_crosses_four_mib` | Caught in kernel CI at `acceptance.rs:375` and `acceptance.rs:407`, as expected |
| K20 | [model.rs:320](../../crates/ironafs-rx-lab/src/model.rs#L320) | Fixture supplies wrong link targets. Cat cannot open the wrong relative target. Listing no longer ends with -> absent. Open yields ENOENT instead of ELOOP. Output ./bad differs from ./one. | `mount::tests::kernel::acceptance::follows_a_relative_link`, `mount::tests::kernel::acceptance::dangling_link_is_listed_but_cannot_be_opened`, `mount::tests::kernel::acceptance::looping_link_gets_the_kernel_error`, `mount::tests::kernel::acceptance::readlink_returns_exact_model_octets` | Caught in kernel CI at `acceptance.rs:499`, `513`, `523` and `539`, as expected |
| K21 | [operations.rs:389](../../crates/ironafs-client/src/mount/operations.rs#L389) | Mount-point trace lacks the expected refused lookup. | `mount::tests::kernel::acceptance::mount_point_is_refused_without_showing_a_link` | Caught in kernel CI at `acceptance.rs:554` by another symptom than planned. `ls -ld` prints the mount point as a link, so `assert_client_failed` rejects nonempty stdout before the trace check. |
| K22 | [timed.rs:87](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L87) | Model child exceeds the parent-loss bound or its exit is not observed. | `mount::tests::kernel::cutoff::parent_death_ends_idle_busy_and_blocked_child_with_helper_alive` | Caught in kernel CI at `cutoff.rs:453`: no exit observed. The socket case fails there too |
| K23 | [fetch.rs:19](../../crates/ironafs-proto/src/codec/fs/fetch.rs#L19) | Client gets bytes or the expected refusal from the kernel trace is missing. | `mount::tests::kernel::acceptance::oversized_file_fails_without_bytes` | Caught in kernel CI at `acceptance.rs:417`: the read times out instead of the refusal |
| K24 | [mount.rs:50](../../crates/ironafs-rx-lab/src/mount.rs#L50) | Parent incorrectly exits 124 after the reader ends. | `mount::tests::kernel::acceptance::outside_unmount_ends_slow_read` | Caught in kernel CI at `acceptance.rs:807`, as expected |
| K25 | [timed.rs:246](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L246) | Wrong verdict for the recorded last request, either missing cut off diagnostic or failed clean exit. | `mount::tests::kernel::cutoff::outside_unmount_observes_the_last_request_and_run_verdict` | Caught in kernel CI at `cutoff.rs:353`: a clean run is reported as failed |
| K27 | [linux.rs:268](../../crates/ironafs-rx-lab/src/mount/linux.rs#L268) | Occupied target fails to return AlreadyExists. | `mount::tests::kernel::already_mounted_target_is_refused` | Caught in kernel CI at `kernel.rs:661`: another error than AlreadyExists |
| K28 | [fixture.rs:140](../../crates/ironafs-rx-lab/src/bin/ironafs-rx-mount/linux/fixture.rs#L140) | Fixture lets DESTROY through without holding it. The child exits without signal 6. | `mount::tests::kernel::cutoff::destroy_reply_is_subject_to_the_mark` | Caught in kernel CI at `cutoff.rs:319`: the child ended without a signal |
| K29 | [linux.rs:180](../../crates/ironafs-rx-lab/src/mount/linux.rs#L180) | Retained capability field returned success. | `mount::linux::tests::child_status_refuses_any_retained_privilege` | Caught in the Linux container at `linux/tests.rs:33`, as expected |
| K30 | [udp4.rs:157](../../crates/ironafs-net/src/udp4.rs#L157) | Accepted datagram zero is in receiver trace but absent from taken list. | `linux::a_datagram_refused_for_room_never_arrives` | Caught in the Linux container with a slowed loopback at `linux.rs:72` of the test, as expected. Without the fault the test passed there (388 taken, 2,612 refused) |
| K31 | [linux.rs:269](../../crates/ironafs-rx-lab/src/mount/linux.rs#L269) | Occupied target announces endpoints before validation. | `mount::tests::kernel::lab::lab_notice_follows_validation` | Caught in kernel CI at `lab.rs:57`: the endpoints come before the refusal |

K26 was withdrawn. Build g6 shared K14, K16, K18–K22, K24, K28 and K31.
It had the same 17 failures on all four lanes. Skipping detach (K16)
also broke the teardown order. Skipping child cutoff on parent loss (K22)
also broke the socket parent-loss case. Build g7 shared K15, K17, K23,
K25 and K27. It had the same 11 failures on all four lanes. Forcing a
failure after an idle mount stops (K17) also broke
`isolation_is_checked` and `mount_warning_is_required`. Forcing the
timed parent to report failure (K25) also broke
`mark_cuts_off_startup_idle_calls_and_owed_replies`,
`mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches` and
`mount_lab_lists_stats_reads_without_answering_an_idle_call`. K30 was in
g7 but that build stopped before its test. In its separate container run,
reporting a sent datagram as refused also broke
`a_send_without_a_route_is_an_error_and_the_next_one_leaves`.

K20 and K28 fault the fixtures. The following two plants fault the
program. Both compile for Arm64 glibc Linux and link for Arm64 musl
Linux, alone and together. The five cases can share a kernel build.
K32 changes what happens at the sending mark with a device write held.
K33 changes only the target's bytes after the fileserver reply. On macOS,
`link_fetch_returns_all_octets_with_lookup_alone` failed on a missing
final octet with K33 (exit 100) and passed on the unplanted program.

Kernel CI ran both in one build, with the same failures on each of the four
lanes. K32 also fails three cases that wait for the end at the mark:
`mark_cuts_off_startup_idle_calls_and_owed_replies`,
`refuses_invalid_handoffs_before_start_and_aborts_without_a_core` and
`mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches`.

| Plant | Program fault | Kernel test | Expected failure and result |
|---|---|---|---|
| K32 | [timed.rs:96](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L96) leaves the process alive at the mark. | `destroy_reply_is_subject_to_the_mark` | The fixture holds the DESTROY reply. The child stays alive and `output_for` fails at `cutoff.rs:317`. Caught in kernel CI there, as expected. |
| K33 | [listing.rs:1191](../../crates/ironafs-client/src/owner/listing.rs#L1191) drops the final target octet. | `follows_a_relative_link`, `dangling_link_is_listed_but_cannot_be_opened`, `looping_link_gets_the_kernel_error`, `readlink_returns_exact_model_octets` | Cat cannot resolve `./on` (499). The listing ends in `absen` (513). Open of the loop returns ENOENT where ELOOP is required (523). Readlink prints `./on` instead of `./one` (539). Lines are in `acceptance.rs`. Caught in kernel CI at these lines, as expected. |

## The external cut (F61), recorded in the lab

Three recordings of 2026-12-27 used synthetic packets. The first two share
one fixed revision of the lab's own scripts. The third used a later
revision that repaired the suspend step. Its table code gives the same
tables for the first two. The first server drove the cut. The program under
test was the recorder and synthetic sender. The first server and client
used kernel `6.12.122+deb13-amd64` and tcpdump 4.99.5. Both step scripts
and both captures in each recording exited 0. All six captures ran to
the stop with zero packets dropped by the kernel.

| Observation | `mount-sender-1` | `mount-queued-1` | `mount-suspended-2` |
|---|---|---|---|
| Cut armed before start | yes, 7.91 s before start, for 105.00 s | yes, same | yes, 7.88 s before start, for 105.00 s |
| Clock comparison error | 1.506 s | 1.506 s | 1.506 s |
| Cut started and finished, from start | 105.00 s, 105.02 s | 105.00 s, 105.02 s | 105.00 s, 105.03 s |
| Sender packets before cut / packets across it after cut | 1,041 / 0 | 950 / 0 | 970 / 0 |
| Packets on client line after end | 83 | 331, including 91 held from before the cut | 99 |
| Address requests and broadcasts | 105 answers and 105 broadcasts before cut, 0 after | — | 97 answers and 97 broadcasts before cut, 0 after |
| Packets captured, cut port / client line | 1,356 / 1,668 | 950 / 1,281 | 1,285 / 1,411 |

The first two senders recorded 1,281 sends each, the third 1,069. None
had a send error. The egress queue sent 331 and dropped zero.

In `mount-suspended-2` the client ran the kernel's suspend test at its
`devices` level. It freezes every process and suspends the devices, then
undoes both. It does not power the machine down. No program ran on the
client from 97.00 s to 129.99 s after the start, so it stood still
across both the cut and the end. The first server sent it 18 pings
before the cut, and it answered 6. The table counts only those clear of
the clock error: 3 answered before it stood still, and 5 unanswered
while it did. On waking it sent 99 more packets, and none crossed. An
earlier try, `mount-suspended-1`, measured nothing: the client did not
return from a trial sleep.

| Raw boot-clock samples in seconds and bundle digests | `mount-sender-1` | `mount-queued-1` | `mount-suspended-2` |
|---|---|---|---|
| Server capture ready, start, scheduled cut | 32.148, 40.161, 145.161 | 34.007, 42.019, 147.019 | 41.127, 49.140, 154.140 |
| Server closing samples | 210.167 / 210.177 | 212.024 / 212.037 | 219.147 / 219.157 |
| Client start, last packet, closing sample | 35.880, 165.781, 205.892 | 36.068, 165.969, 206.080 | 42.271, 182.172, 212.282 |
| Other client samples | first packet 35.880 | packets held from 131.071 | stood still from 139.272 to 172.260 |
| Server minus client start | 4.281 s | 5.951 s | 6.869 s |
| Bundle SHA-256 | `5956dc5c7d1637b59eff261064ba3cdebb03bb53d1bf155fc9396d5d0f96c5c6` | `2ffa41cb55ad0be66d33376535e99c2c8beaf26b315a3abedd326feb406cca56` | `130b379e5812436b1d07f7be354a12301f1a6b620ec76d671b524c7f770d7335` |

The recorder's offline fault suite passed on 2026-12-27 against
stand-ins for the lab machines. One fault moved the cut two seconds
late. The recorder then stopped accepting the cut as on time.

### The red run of F61

`mount-late-1` of 2026-12-27 is `mount-sender-1` with one planted fault:
the cut was set for 125 s, beyond the end at 120 s. It used a third
revision of the scripts, which adds this scenario. Its table code gives
the same tables for the three recordings above. The checks have no rule
for the planted fault. Only the heading of the table names it.

| Question | Answer |
|---|---|
| Was the network cut after the mark and before the end? | **No**, 125.03 s is too late |
| Did no packet cross the cut at or after the end? | **No**, 33 crossed clear of the clock error (6 ARP, 24 unicast UDP, 3 broadcast UDP) |
| Did no packet cross after the cut was done? | Yes |
| The other seven: armed, clocks, equal captures, the sender's packets crossed, still sent, the server's socket, address requests | Yes |

The cut was armed 7.88 s before the start and ran from 125.00 s to
125.03 s. The clock comparison error was 1.507 s. The sender recorded
1,281 sends and no send error. 1,241 packets crossed, and 64 left the
client's line after the end. The captures hold 1,616 packets at the cut
port and 1,668 on the client's line, with zero dropped by the kernel.
Both step scripts and both captures exited 0, on the same kernel and
tcpdump releases as above.
Raw samples on the server's boot clock are 35.726 (capture ready),
43.737 (start), 168.737 (scheduled cut) and 213.744 / 213.757 (closing).
Those of the client are 36.675 (start), 166.576 (last packet) and
206.689 (closing). The bundle's SHA-256 is
`c60af75544060bd33d2ec3773919943387b57ac52cfd8a8520c7b90c480ab731`.

This proves the check together with the recordings that passed. It does
not test a cut driven from the client, which F61 names as the other
choice, or a cut that leaks.

## What remains to show

The watcher spawn failure rests on inspection. The suspended mount
program rests on the scripted F59 tests and the F61 recording with the
synthetic sender, and power-down stays unrecorded. The runs themselves
record the real-server items below.

- **Inspection only.** Failure to spawn either watcher propagates before
  serving. See [the parent watcher](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L85)
  and [the mark watcher](../../crates/ironafs-rx-lab/src/mount/linux/timed.rs#L92).
  The watcher spawn failure has no runtime test.
- **Suspended mount program.** The lab recording held the synthetic
  sender, not the mount program, across the end. The scripted F59 tests
  exercise a boot-clock step in the program. A machine that powers down
  was not recorded.
- **Real-server bind.** Pending. Record the local socket at
  `0.0.0.0:7001` with `location_loopback_only=false`, the observation
  method, and the two configured server endpoints.
- **#591 two rounds on the lab servers.** Pending. Record names,
  attributes, and the digests of the 40- and 65,536-octet files twice.
  Record what the servers sent in the pause, both endpoints, exit and
  detach.
- **#592 large file on the lab servers.** The plan called for the full
  digest of a file over 4 MiB and a read at the top of the profile.
  The [#613 lab run](2026-12-28-613-lab-mount-evidence-renewal.md#files-and-direct-reads)
  on 2026-12-28 matched the full digest of a 4,500,011-octet file and
  answered the high-offset read at 2,147,090,432.
- **#593 links on the lab servers.** Pending. Record exact targets from
  links made with the standard client, including text that resembles a
  mount point. Record the refusal or result for each classification
  against the profile.

A recording needs the executable digest and exact revision, both clocks
and their agreement, the actual time of the cut, timed observations on
both sides of it, capture loss counts, step exit statuses, and the
tested kernel and server releases. A missing packet interval or an
unproved clock relation leaves the answer undecided. Q6 still governs
approval. Rows 3 to 7 of ADR 0015 retain their own gates.

## Review and validity

| Venue | Built commit | Result |
|---|---|---|
| macOS Arm64 | `e6e3ef2d63c7fd9ee3182bb489bcbfe1b63fb5f0` | `cargo xtask check`: exit 0, 3,643 tests passed, 3 skipped. |
| Linux Arm64 container | `e6e3ef2d63c7fd9ee3182bb489bcbfe1b63fb5f0` | 833 passed, 7 ignored, exit 0 across the six crates. |
| Linux kernel CI, run 52224970686 | `a936ddbfb9f91fae66ce1f66dcd97e0a00e3da8f` | All 35 lab-mount kernel cases passed on each of the four lanes. CI merged the evidence commit into its ancestor `73a97ea8`. |
| Lab, external cut (F61) | Three fixed revisions of the lab's own scripts | `mount-sender-1`, `mount-queued-1` and `mount-suspended-2` passed. `mount-suspended-1` ended before measuring. The red run `mount-late-1` failed the F61 check as planned. |

Earlier executions

| Venue | Head | Result |
|---|---|---|
| macOS Arm64 | `419604ba327d958eb95a7a32d433f2ee15fa4c51` | `cargo xtask check`: exit 0, 3,613 tests passed, 2 skipped. |
| Linux Arm64 container | `67c817fc5bfcc94c696716de9c0201b0f22e2ccb` | 831 passed, 7 ignored, exit 0 across the six crates. |
| Linux kernel CI, run 52218714805 | `86e9b939b30f91d08372f4d60346a48226c7dafe` | All 35 lab-mount kernel cases passed on each of the four lanes. CI merged `67c817fc` into its ancestor `6a4bb1c0`. |
| macOS Arm64 | `287a7316b5802871b9d51b32627e0e795710a505`, the revision joined with `main` | `cargo xtask check`: exit 0, 3,602 tests passed, 2 skipped |
| Linux Arm64 container | `6bb770b3f93ddc2593a97ec3cd9f7bf6035896a7` | The tests of the six crates of the program: none failed, 7 ignored (they need a mount or the venue) |
| Linux kernel CI, run 52202389749 | `6bb770b3f93ddc2593a97ec3cd9f7bf6035896a7` | All 35 kernel cases of the lab mount passed on each of the four lanes |

F60 records awake time from just before issuing SIGKILL to the supervisor's
first observation of each exit. It also logs the last peer receive sample
on the same awake clock and checks 100 ms of silence after the exit fences.
The clock values are printed in nanoseconds. The exit poll sleeps up to 1 ms
between passes, with system call and scheduling delay in the measurements.
In kernel CI run 52224970686, across its four lanes, the parent had ended
1.06 to 1.14 ms after SIGKILL and the child 1.07 to 1.18 ms after it.
The last peer packet arrived 0.82 to 4.41 ms before SIGKILL and
1.99 to 5.58 ms before the observed child exit. Both peers were quiet
during the checked 100 ms after the exits.

Each lab run records the executable digest, built commit, complete build
command, resolved toolchain and target, kernel, fixture and exit statuses.
A later commit counts as the same program revision for this evidence only
if it uses the same build command, toolchain, target and build inputs, and
Git reports no difference in the program, its local dependencies, and
its build metadata. Replace `BUILD_COMMIT` with the commit to build.

```sh
git diff --quiet e6e3ef2d63c7fd9ee3182bb489bcbfe1b63fb5f0 BUILD_COMMIT -- \
  Cargo.toml Cargo.lock rust-toolchain.toml .cargo/config.toml \
  crates/ironafs-rx-lab crates/ironafs-client crates/ironafs-config \
  crates/ironafs-fuse crates/ironafs-net crates/ironafs-os crates/ironafs-proto \
  crates/ironafs-rx crates/ironafs-time crates/ironafs-vfs crates/ironafs-xdr
```

Use the exit status of the command. Zero means those paths match. A change
to those paths or the build inputs requires renewed evidence for the change.
Revisit the ADR if the build adds a binding, login, context, volume, host, server or port,
keeps answers, grants or trust between requests, uses real data, changes
the cutoff or isolation, or changes a supplier of any prerequisite.
Re-qualify changes to the test kernel, fixture or lab cut when they
affect what was observed.
