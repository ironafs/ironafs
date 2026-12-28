<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Lab mount evidence renewal (#613)

Class S. This adds to the [earlier evidence](2026-12-28-591-lab-mount-evidence.md)
for ADR 0015 rows 1, 1a and 2. The earlier build was
`e6e3ef2d63c7fd9ee3182bb489bcbfe1b63fb5f0`. The final build is
`836dd6c29aa3724afca43445bd3ec242e72bde28`.

## Program difference

The source paths below are relative to `crates/`. The comparison used the
Git trees for both builds. `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`
and `.cargo/config.toml` match.

| Program file | Change |
|---|---|
| `ironafs-rx/src/machine.rs` | #612 remembers the first missing packet reported by the last queued ACK. |
| `ironafs-rx/src/machine/call.rs` | #612 queues an ACK as soon as the gap-free prefix advances by two packets. |
| `ironafs-rx/src/packet.rs` | #612 shares the first-packet value between queuing and encoding. |
| `ironafs-client/src/mount.rs` | #594 starts and checks a two-volume binding and settles its held proof. #616 recognizes search refusals at settlement. |
| `ironafs-client/src/mount/operations.rs` | #594 dispatches and checks crossed operations with their caller or handle authority. #616 selects directory search for execute-only ACCESS. |
| `ironafs-client/src/mount_tables.rs` | #594 reserves and settles chain users with nodes and handles. |
| `ironafs-client/src/mount_tables/chains.rs` | #594 stores bounded chains and tracks shared prefixes. |
| `ironafs-client/src/mount_tables/handles.rs` | #594 records each reached volume and retains the chain for a live handle. |
| `ironafs-client/src/mount_tables/nodes.rs` | #594 keys nodes by chain and full file ID. |
| `ironafs-client/src/mount_tables/sorted_map.rs` | #594 adds bounded reservations for the chain indexes. |
| `ironafs-client/src/owner.rs` | #594 records a file connection awaiting retirement. #616 adjusts shared reader exports. |
| `ironafs-client/src/owner/calls.rs` | #594 binds tickets to their calls and supplies request fences and retry selection for crossing. Only the startup binding root can repeat once after a first-contact reset, with the original tickets and deadline. |
| `ironafs-client/src/owner/listing.rs` | #594 shares the reader with crossing and records its observations. #616 holds deciding ACCESS status and search grants. It selects the first-root exception separately from later checked calls. |
| `ironafs-client/src/owner/listing/crossing.rs` | #594 qualifies both roots, follows and replays edges, and checks held results. #616 adds the search decisions. Startup selects the binding-root retry before switching to the second root. |
| `ironafs-client/src/owner/listing/error.rs` | Converts the shared fence refusal to a listing refusal. |
| `ironafs-client/src/owner/listing/crossing/proof.rs` | #594 records the bounded proof. #616 records deciding search status and compares repeated kinds. |
| `ironafs-client/src/owner/listing/crossing/proof/claim.rs` | #594 derives the verdict again before submission. #616 checks search status and grant. |
| `ironafs-client/src/owner/transport.rs` | #594 suppresses sends on the retiring file connection until settlement. |
| `ironafs-proto/src/codec/fs.rs` | #594 qualifies mount point text and volume names. #616 exposes the qualified extent of a status record. |
| `ironafs-proto/src/codec/fs/fetch.rs` | #594 checks mount text. #613 adds exact spans and a one-octet proof and checks the counted reply. |
| `ironafs-proto/src/directory.rs` | #594 exposes the decoded record count for a resumed page. |
| `ironafs-proto/src/grants.rs` | #594 bounds mount-text authority. #616 derives search from agreed lookup rights. |
| `ironafs-rx-lab/src/bin/ironafs-rx-mount/linux.rs` | #594 shows the optional second volume in the invocation. |
| `ironafs-rx-lab/src/model.rs` | #594 serves two volumes. #616 changes model directory rights. #613 serves exact spans. |
| `ironafs-rx-lab/src/model/kernel.rs` | #594 supplies crossing fixtures. #616 models rights changes and traces search. #613 traces exact fetches and byte counts. |
| `ironafs-rx-lab/src/model/tree.rs` | #594 adds entrances and the target tree. #616 adds fixtures for lookup rights and search. |
| `ironafs-rx-lab/src/mount/adapter.rs` | #594 selects the two-volume runner when a second name is present. |
| `ironafs-rx-lab/src/mount/lab.rs` | #594 validates and stores the optional second name. |
| `ironafs-rx-lab/src/mount/linux.rs` | #594 passes the name through model mode and socket mode. |
| `ironafs-rx-lab/src/mount/linux/timed.rs` | #594 passes the second name to the timed child. |

The comparison also included tests, the shared test pattern in
ironafs-test-support and the workflow checks in xtask.

The program files of `0b4ceeb5` and `836dd6c2` are identical, checked again
with `git diff --name-only 0b4ceeb5 836dd6c2`, so runs made at `0b4ceeb5`
count for `836dd6c2`. `git diff --stat 0b4ceeb5 836dd6c2` reports only the
six test files below and `docs/specs/first-read-only-mount.md`: seven files,
268 insertions and 94 deletions.

| Test file that differs |
|---|
| `crates/ironafs-client/tests/it/mount.rs` |
| `crates/ironafs-client/tests/it/mount/crossings.rs` |
| `crates/ironafs-client/tests/it/mount/crossings/depth.rs` |
| `crates/ironafs-client/tests/it/mount/idle.rs` |
| `crates/ironafs-client/tests/it/script.rs` |
| `crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs` |

`git diff --stat dc9858bb 836dd6c2` contains exactly three test files:
`crates/ironafs-client/tests/it/mount/crossings.rs`,
`crates/ironafs-client/tests/it/script.rs` and
`crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs`;
106 insertions and 42 deletions.

## Changes to earlier evidence

The fault appendix distinguishes the retained host results from the new
executions. **A** means
`51fc96de6c58149e223e8c3efc93a1268475deb3`; **B** means
`836dd6c29aa3724afca43445bd3ec242e72bde28`. Both venues are macOS Arm64;
the host runs are dated 2026-12-28. The B results retain the predecessor's
433 client controls, three lab controls and 40 caught fault variants,
plus the three F72 faults and seven restored controls run at `dc9858bb`.
At B, three selected controls passed before and after the fault runs.
Two cancellation faults and two range faults were caught; nine cancellation
variants and the range-planning survivor passed their tests.
The retained record selected A results only when the fault's program file
and deciding test file were unchanged at its original comparison; every
affected earlier host fault was replanted there. Supporting tests are
named beside the deciding witnesses. **Kernel, caught** means that the
named kernel test failed with the planted fault on all four Linux systems.

`git diff --name-only 51fc96de 836dd6c2` gives exactly these twelve files:

| File | Rows touched |
|---|---|
| `crates/ironafs-client/src/owner/calls.rs` | Row 1 point 3, row 1 points 5–6 and row 2; F18, F19, F33, F39, F56, F58, F59, F62, F66 and F68. The fence moves here without changing its checks; first-root retry eligibility is separate from checked calls. |
| `crates/ironafs-client/src/owner/listing.rs` | Root selection, checked-call fences and their errors: row 1 point 3, row 2, F18, F22–27, F33, F56, F58, F59 and F62–68. Shared callers retain the legacy path. |
| `crates/ironafs-client/src/owner/listing/crossing.rs` | Two-root startup and the shared claim fence: row 1 point 3, row 2, F56, F58, F59 and F62–71. |
| `crates/ironafs-client/src/owner/listing/error.rs` | The fence error conversion used by the preceding listing and crossing rows. |
| `crates/ironafs-client/src/owner/listing/crossing/proof/tests.rs` | Claim, policy, ticket, range, kind and search witnesses for row 2 and F62–71; includes expiry before stale-ticket precedence. |
| `crates/ironafs-client/tests/it/mount.rs` | Shares the send-limited owner setup for F72 and the idle witnesses. |
| `crates/ironafs-client/tests/it/mount/crossings.rs` | Startup, crossed lookup, retirement and search witnesses for row 1 point 3, row 2 and F62–72. Adds malformed-reply, send-limited first-contact, sending-mark and cancellation witnesses. |
| `crates/ironafs-client/tests/it/mount/crossings/depth.rs` | Uses the shared cutoff witness for the existing deep-prefix test. |
| `crates/ironafs-client/tests/it/mount/idle.rs` | Uses the shared send-limited owner setup for the existing idle tests. |
| `crates/ironafs-client/tests/it/script.rs` | The post-send hook fires cancellation after the first root's completion ACK for F72. |
| `crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs` | First-contact socket peers, the second-name path and cutoff. The file peer sends the opening PING and uses a callback epoch with bit 31 set. The idle probe waits for the address allowance to refill; the trace requires exactly the two first-contact answers. The kernel cases passed at B. |
| `docs/specs/first-read-only-mount.md` | Section 5.10 point 2 states the single startup retry exception; F72 specifies first contact, malformed replies, the original deadline and the sending mark. |

| Earlier property | What changed | Test on this build | Fault caught and revision |
|---|---|---|---|
| Row 1 point 2, row 1a, ACK and ABORT, F57 | The new pace ACK uses the current send fence. | `take_refuses_queued_pace_acks_on_cancel_deadline_or_clock_doubt` | Ignore cancellation for ACKs, **appendix**. |
| Row 1 point 3, location and file DATA | Two location lookups and address checks precede both root checks and attachment. The binding root stays the first root. At first contact, 65538 then 213 (rx.md SR5) can spoil its status; only that root repeats once, retaining both location pairs and the original deadline. A break on the repeat or second root refuses startup. | `start_checks_root_before_attaching`, `startup_qualifies_both_names_before_either_root`, `two_volume_start_attaches_the_binding_identity` | Allow a file at the single-volume root, skip the second root, or attach the second volume as the binding, **appendix**. |
| Row 1 point 3, F56, F58, F59 and F62, first root | First-contact reset invalidates the first status; retry only once. Preserve the startup deadline and refuse a reset at the second root. | `two_volume_start_survives_first_contact`; `two_volume_start_refuses_a_break_during_the_repeat`; `two_volume_start_refuses_a_reset_during_the_second_root`; `first_root_repeat_keeps_the_startup_deadline` | `no-first-root-repeat`; `repeat-first-root-twice`; `repeat-second-root`; `fresh-first-root-deadline`, **B**, appendix. |
| Row 1 points 5 and 6, row 2, crossed-call retry and fence | Later checked calls never retry after a break. Before each call and fetch decode, fence all earlier tickets. The shared fence uses `requires_open=false`; the final claim also checks file policy. The first-root exception above retains both location pairs. | `a_break_during_each_later_file_call_stops_at_that_call`; `earlier_tickets_are_checked_before_call_and_fetch_decoding`; `checked_call_reports_expiry_before_an_earlier_stale_ticket` | `retry-checked-calls`; `skip-between-call-fence`; `drop-later-edge-deadline-precedence`, **B**, appendix. |
| Second-name input and child startup, F62 | Validate both names and reject duplicates. Carry the optional name through model mode, socket mode and the timed child into the two-volume runner; an unavailable second name must refuse startup. | `both_crossing_names_must_fit_the_mount_grammar_and_differ`; `child_start_does_not_drop_an_unavailable_second_name`; `child_start_qualifies_the_second_volume_before_serving_crossings`; `mount_lab_crosses_to_the_second_model_over_loopback` (kernel) | `accept-duplicate-name`; `drop-second-name`, **B**, appendix. `drop-child-second-name` in the kernel loopback case is **kernel, caught**, including its first-contact exchange. |
| Row 1 points 5 and 6, incoming identity and control, first DATA, final ACK, incoming answer and call verdict | A file connection held for retirement cannot send a queued call or an incoming answer. A faster outgoing ACK still checks the clock and cutoff. | `deferred_retirement_refuses_a_ready_callback_reply`, `checked_retirement_holds_the_link_and_suppresses_sends_until_settlement`, `lab_pace_ack_checks_the_owner_and_socket_clock` | Omit both retirement send checks or both owner cutoff checks for a pace ACK, **appendix**. |
| Row 2 binding, F2, F7, F18, F21, F33 and F36 | Checked answers and refusals can now carry a replay proof and deciding search status. The claim checks the earlier tickets again after draining. Lasting refusal still stops the mount. | `held_check_samples_again_after_drain`, `target_location_refusal_needs_the_holder_at_claim`, `publication_binds_one_volume_search_ticket_verdict_and_grant`, `held_crossing_stops_on_policy_or_permit_loss` | Skip the plain read drain, the crossed drain or the deciding status binding, **appendix**. See F66 and F68. |
| Valid file DATA, outgoing ACKs, receive turns | Each two-packet advance without a gap can queue an ACK before the delay expires. | `gap_repeat_delays_and_final_gap_completes_at_once`, `growing_window_187_packets_complete_without_ack_timer` | Wait for the old timer, **appendix**. |
| F5, F6, F42 and F45 | A crossed answer can reserve a chain user as well as a node, handle or page. Settlement still follows acceptance. | `crossed_open_and_page_settlement_leave_no_ghost_capability_or_cookie`, `failed_claim_does_not_publish_crossed_node_or_reuse_its_id`, `an_uncertain_crossed_open_write_ends_the_mount` (kernel) | Publish a failed claim or record a refused write, **appendix**. Short device write, **kernel, caught**. |
| F8 to F11, F13 to F16 | Nodes and handles can refer to a chain. Release checks its capability and node and drops a user. FORGET can remove the node while the handle survives. ACCESS uses the same caller slot. | `full_tables_allow_existing_lookups_releases_and_continuations`, `node_lifetimes`, `root_and_counts_survive_forget_with_the_expected_faults`, `handle_and_node_must_match_for_every_use`, `release_checks_first_and_can_remove_a_finished_open`, `records_are_compared_for_capabilities_lookups_and_handles`, `one_caller_record` | Admit one node past the cap, keep a dead node, remove the root, ignore the handle node or capability binding, or bypass caller admission on ACCESS, **appendix**. See F69 for chain lifetime. |
| F20, F23 and F24, valid file DATA, large reads | Exact spans clip at EOF. Each reply has its own count, extent and version check. OPEN and empty READ use a one-octet proof. | `mount_reads_exact_spans_and_requires_a_proof_at_eof` replaces `large_reads_clip_to_eof_and_only_fetch_intersecting_pieces`, and `identity_range_fetches_exact_spans_and_clips_at_eof` replaces `identity_range_fetches_only_intersecting_pieces_and_clips_at_eof`. `a_changed_or_malformed_second_span_refuses_the_whole_range` replaces `a_changed_second_piece_refuses_the_whole_range`. Also `next_request_next_version`, `exact_read_checks_frame_count_extent_and_kind_before_publication` and `mount_reads_exact_spans_and_requires_a_proof_at_eof`. | Ask for an unclipped tail, skip both range agreement checks, ignore the count prefix or ask for zero proof octets, **appendix**. |
| F22 and F40 | A crossed page reacquires the directory grant and compares its fresh version and count. | `names_need_grant`, `continuation_claim_checks_the_fresh_directory_version_and_count`, `page_after_replay_checks_version_before_grant_or_invalid_contents` | Accept an undecided listing grant, compare only the saved version, or check the fetch grant before version agreement, **appendix**. |
| F25 to F27 | Search follows current status and the lookup bit. It qualifies the extent and can refuse kind 3 without fetching text. The empty mask still checks the data bounds. | `access_answers`, `access_lengths_not_served`, `empty_and_search_access_ignore_attribute_time_in_both_modes`, `no_execute_link_refusals_are_checked` | Omit the final search grant, check kind before extent, or check attribute time on search, **appendix**. See F71 for replay. |
| F28 | Both read paths check the retained handle right before fetching. | `kept_right_narrows` | Ignore that retained right, **appendix**. |
| F29 to F32 | An open compares all values at each reached location, even if it cannot use the route. | `known_difference_decides`, `missing_evidence_ends_nothing`, `each_incarnation_value_in_either_volume_finishes_only_the_used_handle`, `missing_values_binding_failure_and_rights_recover_with_cookies` | Check completeness before a known difference or accept incomplete evidence, **appendix**. See F70 for the reached-volume rule. |
| F3, F34, F37 and F38 | A disqualified crossing cannot cause a file call. The held refusal has its own retirement path. | `startup_rejects_disallowed_file_port_before_either_root`, `checked_retirement_holds_the_link_and_suppresses_sends_until_settlement`, `malformed_target_location_is_a_call_failure_even_if_holder_breaks` | Drop both send checks during held retirement or keep a malformed location link, **appendix**. |
| F56, F58 and F59, idle input | Two-volume startup takes the same deadline and drains before calling. The model file peer sends the opening PING and uses callback epoch `0x800002bc`, with bit 31 set. First-contact 65538 then 213 permits one binding-root repeat within that deadline, never a second-root repeat. Cutoff can stop startup or a pending crossing. The kernel idle probe waits until the address allowance has refilled, 1,010 ms after the recorded first-contact identity answer. Its trace must contain exactly the two first-contact answers, in order, with no duplicate or idle answer. | The four first-root witnesses above, `startup_refuses_expiry_while_draining_after_both_roots`, `waiting_break_is_counted_before_the_first_send_and_cannot_cross_new_tickets`; `mount_lab_lists_stats_reads_without_answering_an_idle_call` and `sending_mark_ends_a_pending_crossing_and_detaches` (kernel) | Skip the first drain, skip the final startup claim or give the first-root repeat a fresh deadline, **B**, appendix. Kernel idle execution, removal of the first-root repeat, and misreporting cutoff as a normal exit are **kernel, caught**; see the Linux kernel row below. |
| Row 1 points 5 and 6, row 2, F3 and F67, abandoned refusal | Forgetting a refused crossing settles its held retirement; the next request must use a new file connection. | `forgetting_a_refused_crossing_retires_its_file_connection` | `discard-keeps-retirement`, **B**, appendix. |
| F1, F4, F12, F17, F19, F35, F39, F41, F43, F44, F46–F55, F60 and F61 | F1 and F17: arrival in `ironafs-client/src/mount.rs` and extension checks in `src/mount/operations.rs` retain their checks before calls; startup and settlement do not bypass them. F4, F12 and F46–F52: `ironafs-fuse/src/driver.rs` and its `driver/` modules, plus `ironafs-rx-lab/src/mount.rs`, retain interruption, header-node, read-only, loop, helper and detach checks. F19: `ironafs-client/src/owner/calls.rs` retains `drain` and `check_drain`, including the cap and time precedence; the new fence caller does not change them. F35: `ironafs-net/src/udp4.rs` and `src/model.rs` retain destination guards; model content and rights changes do not change that guard. F39: receive classification and suspect counting in `ironafs-client/src/owner/transport.rs` retain their checks; the first-root retry change in `owner/calls.rs` has the four B witnesses above. F41, F43 and F44: `ironafs-client/src/mount_tables/listing.rs` and `ironafs-fuse/src/driver/encoding.rs` retain cookie validation, output accounting and name construction. F53–F55 and F60: `ironafs-rx-lab/src/mount/linux.rs` and `linux/timed.rs` pass the optional name without changing spawn, isolation, teardown or parent-pipe checks; the B second-name tests above cover that handoff into startup. F61: the independent external cut and its lab recording do not depend on these program changes. | The earlier page's witnesses remain applicable to these checks; F39 and second-name startup additionally have the B red runs above. | No carried fault is credited as a B execution. The appendix states each revision. Real-server observations remain pending where listed. |
| Large reads (kernel) | The device trace checks the proof and each forwarded READ against the wire tuples and counted bytes. | `file_sizes_match_digests`, `middle_read_crosses_four_mib`, `small_reads_fetch_each_content_octet_once` | Whole-piece content or proof, padded or short content, **kernel, caught**. |
| Symbolic links | The shared fetch parser checks link class and extent. Only the two-volume path reads supported mount text as an edge. | `link_refuses_a_zero_octet`, `link_rechecks_the_data_reply_kind_and_version`, `crossed_model_lists_reads_and_keeps_links` (kernel) | Sanitize a NUL or ignore the link's fetched version, **appendix**. Accept the read-only selector, **kernel, caught**. |

## Crossing and search

Section 7 ends at F72 on this build. The kernel cases also cover section 10.5.

| Case | Deciding check | Test on this build | Fault caught and revision |
|---|---|---|---|
| F62 | Qualify both locations before either root. A known wrong ID or server identity stops the address call. A qualified new second ID can be followed. First-contact 65538 then 213 permits one binding-root retry with both location pairs and the original deadline. A further break, including on the second root, refuses. | `startup_qualifies_both_names_before_either_root`, `startup_rejects_duplicate_id_and_wrong_uuid_before_second_address`, `live_crossed_node_checks_replaced_id_before_site` | Skip the second root or trust another server identity before the address call, **B**, appendix. The four first-root faults below also apply. |
| F63 | The holder needs its own lookup grant. Check the fetch version before its grant and contents. The target needs its own rights. | `holder_denial_and_version_refusals_stop_before_target`, `page_after_replay_checks_version_before_grant_or_invalid_contents`, `holder_grant_cannot_authorize_a_target_file_fetch` | Skip the holder's planning denial or check the page grant before its version, **appendix**. |
| F64 | Check mount text length, kind, execute class, extent and version. Parse only supported text. Ask for a directory at the new root. | `mount_text_plan_checks_length_and_encodes_the_whole_text_count`, `text_fetch_checks_kind_execute_extent_and_version_and_keeps_ordinary_links`, `mount_text_lengths_grants_and_root_kinds_stop_at_the_deciding_call` | Encode the link count word for mount text or admit an invalid planning length, **appendix**. |
| F65 | Check live edges, full file identities and repeated observations. Refuse a repeat or edge 33 before calling the target. | `depth_32_uses_169_tickets_for_an_unaligned_mebibyte`, `replay_after_a_completed_prefix_rejects_removed_replaced_and_retargeted_edges`, `repeated_crossed_root_kind_is_checked_for_each_status_operation` | Count depth from one, omit the kind comparison or accept a replaced point, **B**, appendix. |
| F66 | Bind the location pairs, all file tickets and each exact span to this request. A break still fences a held refusal. | `target_location_refusal_needs_the_holder_at_claim`, `every_ticket_substitution_is_refused_even_when_both_tickets_are_live`, `each_location_relation_and_grant_binding_is_rechecked_at_claim`, `range_claim_binds_each_exact_span_to_its_plan_call_count_ticket_and_volume` | Omit the drain on a held target refusal, accept another live ticket, or omit the range claim's planning call, **appendix**. |
| F67 | Refuse before a second location query when the holder denies lookup. Separate failures of the two server links. Hold a checked retirement through the write. | `denied_holder_stops_before_silent_or_aborting_target`, `malformed_target_location_is_a_call_failure_even_if_holder_breaks`, `checked_retirement_holds_the_link_and_suppresses_sends_until_settlement` | Keep a malformed location link or send while retirement is held, **appendix**. |
| F68 | Four exact fetches at depth 32 for an unaligned 1 MiB read. Enforce reservations and the original deadline. Stop on a lasting refusal. | `depth_32_uses_169_tickets_for_an_unaligned_mebibyte`, `records_and_bytes_refuse_one_past_and_recover_after_last_user`, `user_reservations_include_a_new_prefix_and_recover_on_release`, `tickets_and_fixed_proof_slots_refuse_one_past_then_release`, `later_edge_obeys_the_original_deadline`, `held_crossing_stops_on_policy_or_permit_loss` | Split at old piece boundaries, refuse the last legal edge, extend the original deadline, skip the claim drain or accept one extra ticket or chain record, appendix. |
| F69 | A handle replays its own chain after FORGET. Release frees only unused prefixes. A failed claim or write gives away no user or cookie. | `handles_replay_after_forgetting_the_non_root_holder_and_open_nodes`, `seeded_crossing_lifetimes_match_reference_after_every_transition`, `crossed_open_and_page_settlement_leave_no_ghost_capability_or_cookie` | Keep a dead holder node or leak a chain user at release, **appendix**. |
| F70 | A reached disagreement finishes the used handle and its cookies. Missing evidence or lost rights alone allow recovery. | `each_incarnation_value_in_either_volume_finishes_only_the_used_handle`, `reached_entry_difference_finishes_only_that_open_and_its_cookies`, `missing_values_binding_failure_and_rights_recover_with_cookies` | Let missing evidence win over a known difference or skip the binding comparison, **appendix**. |
| F71 | Replay each edge. The final directory's current status decides search. A break or substituted deciding status spoils a held success or refusal. | `crossed_search_answers`, `repeated_crossed_root_kind_is_checked_for_each_status_operation`, `claim_rejects_substituted_search_status_on_grant_and_denial` | Omit the final grant, kind agreement or deciding status binding, **appendix**. |
| F72 | At a two-volume start, first-contact 65538 then 213 permits one repeat of a valid crossed binding-root reply on the same link, for seven calls total, including with the lab send limit. Keep the original deadline and cancellation watch. A malformed crossed reply gives `Stale` after five calls; a crossed repeat or second root gives `Stale` after six. Reaching the sending mark or firing cancellation during the first reply's final ACK stops before a repeat, after five calls. Cancellation gives `Interrupted`, no sends after the flag fires and two unread replies. Location-ticket and link preservation rests on inspection, as explained below. | `two_volume_start_survives_first_contact`; `two_volume_start_refuses_a_break_during_the_repeat`; `two_volume_start_refuses_a_reset_during_the_second_root`; `first_root_repeat_keeps_the_startup_deadline`; `two_volume_start_does_not_repeat_a_malformed_crossed_root`; `limited_two_volume_start_survives_first_contact`; `sending_mark_cuts_off_the_first_root_repeat`; `cancellation_stops_the_first_root_repeat` | The seven earlier faults and controls are retained. At **B**, the cancellation control passed; `bypass-all-five-cancel-checks` and `first-root-never-cancel-watch` failed on seven and six calls respectively, appendix. Each of the five cancellation checks alone is masked by the others; no individual-check catch is claimed. |
| F62 to F64 (kernel) | Observe both roots, crossing and rights before the target. | `both_locations_precede_roots_and_replacements_are_requalified`, `crossed_model_lists_reads_and_keeps_links`, `crossing_rights_and_text_refuse_before_the_target` | Accept a foreign server identity or ignore mount-text planning rights, **kernel, caught**. |
| F65, F66 and F68 (kernel) | Replay live entrances and qualify independent links through depth 32. | `crossed_entrances_keep_linux_parents`, `full_holders_replay_thirty_two_edges_and_refuse_the_next`, `checked_refusals_and_call_failures_settle_their_own_links` | Merge entrances, reject depth 32 or omit the claim drain, **kernel, caught**. |
| F67, F69 and F70 (kernel) | Observe connection retirement, independent handles, failed writes and the end of a stale handle. | `checked_refusals_and_call_failures_settle_their_own_links`, `crossed_handles_replay_and_release_independently`, `an_uncertain_crossed_open_write_ends_the_mount`, `a_reached_incarnation_difference_finishes_only_its_handle` | Keep a malformed location link, trust a removed edge, accept a short write or revive a finished handle, **kernel, caught**. |
| F71 (kernel) | Enter and leave ordinary and crossed directories. Refuse entry or a fresh relative lookup after the relevant grant is withdrawn. | `crossed_entrances_keep_linux_parents`, `crossing_rights_and_text_refuse_before_the_target`, `listings_keep_kernel_order` | Refuse search, reuse a prior lookup grant or substitute the holder's grant, **kernel, caught**. |

For F72, both location pairs have completed before the first root call.
Their retained tickets have owner and link checks, but no fileserver count
or period fence. A file break therefore does not invalidate them. The
owner runs one call at a time under its mutable borrow: after the completed
root reply it drains sends, checks those tickets and starts the repeat on
the same link; the next turn drains the repeat send before receiving.
Late location datagrams have no live location call to match, and expiry
acts only on active calls. Location replacement, explicit close or policy
change needs another owner operation; veto or shutdown also fences the
file link. No input can independently invalidate the location tickets or
their link between these attempts. This part is inspection evidence,
without a location-loss test or fault witness.

## Observations on 2026-12-28

**EXECUTED.** The approved run used revision
`836dd6c29aa3724afca43445bd3ec242e72bde28`.
The checker matched the program SHA-256 in all three recordings:
`496ec2797d70681c1f66935a4d6795081db16edecfdc8a41a66f343a9dc0830c`.
The recorded file and location server packages were both at 1.8.16.1-1.

### All three recordings

The packet tables show non-loopback traffic to the two allowed
destinations only. The two recordings of the network agreed before the
cut in each case. The cut was armed before startup. The two clocks
drifted apart by at most 2 ms between readings. The largest reported
error bound for the cut was 1.508 s. The independent cut finished
after the sending mark and before the end limit. No packet crossed after
the cut was complete or at or after the end limit.

The file and crossing runs exited 0. The program sent nothing after it
ended in either. At exit the file and crossing runs had about 79 s and
73 s left before the sending mark, and about 109 s and 103 s left before
the end limit. All three mounts were gone when checked. The cutoff
recording has no separate detach timestamp. The exact local socket bind
is MISSING from the reduced tables.

### Files and direct reads

The servers’ tools made the 0-, 65,536- and 4,500,011-octet direct-read
fixtures and the 2,147,221,504-octet file. The listing had the six
expected names. The largest file was regular, with the expected size
and mode 600. Its physical allocation is MISSING.

The digests matched for the 65,536-octet file, the tail of the largest
file and the whole 4,500,011-octet file. The largest file's final
262,144 octets came in two 131,072-octet fetches. The first started at
2,146,959,360. The second started at 2,147,090,432, the largest offset
asked and answered. A single 262,144-octet fetch from the tail start
was not observed.

All eight direct reads matched by count and digest. Each of the three
OPENs sent a status request and a one-octet request at offset 0, with
the expected answer. The kernel forwarded the empty-file READ. Its
one-octet request at offset 0 returned count zero and the READ returned
no data. OPEN returned no file data. The discarded proof octet and
individual status-tail fields are not shown separately in the tables.

| Direct READ (offset, count) | Fetch (offset, count) | READ result in octets |
|---|---|---:|
| (0, 8,192), nonempty file | (0, 8,192) | 8,192 |
| (8,192, 8,192) | (8,192, 8,192) | 8,192 |
| (0, 8,192), empty file | (0, 1) | 0 |
| (4,490,001, 16,384) | (4,490,001, 10,010) | 10,010 |
| (262,143, 2) | (262,143, 2) | 2 |
| (4,194,293, 32) | (4,194,293, 32) | 32 |
| (4,500,010, 1) | (4,500,010, 1) | 1 |
| (17, 1,048,576) | Eight adjacent fetches of 131,072, starting at 17 | 1,048,576 |

The 1 MiB request reached the mount as eight READs, each with its own
status. The checker had the fetch offsets, while the kernel READ offsets
for those eight requests were not recorded. One READ larger than
262,144 octets reaching the mount whole remains MISSING. Outside the
direct reads, the checker found each requested octet fetched once after
status, with the right answer.

### Acknowledgements

The 65,536-octet fetch waited at most 1.4 ms for the client. Across 44
fetches of 131,072 octets, the longest client wait was 1.9 ms. Each
was below 50 ms by the checker’s measure. The whole 4,500,011-octet
file took 0.7 s, against about 26.3 s in the previous run.

### Crossing

Both volumes were on the same file server. The two name lookups
preceded the root calls. The location replies kept the expected IDs
and placement. In the crossing and cutoff recordings the file server
sent 65538 and 213 before its first root reply. Both got answers before
that reply. The startup status calls show one repeat of the binding root
and one check of the second root.

The first volume listed the seven expected names. The crossing
appeared as a directory with the second root's mode, 777. The link
read failed with an invalid argument. The server returned the mount
text as made and the client then asked for the second root. The rights
matched those set. Lookup with or without read allowed crossing. Read
alone and neither right refused it, with no call about the mount point.
Listing a closed directory in the target was refused. A program could
`cd` into the crossed directory and list it. The second volume's
listing and the file digest matched before and after the pause. No
packets arrived or left during that pause.

MISSING: a crossing to another file server, a move, restore or
replacement of a volume, and late breaks from either volume.

### Cutoff

The crossed file read correctly after 59.3 s idle. There were 51
correct reads in all. The last success was 0.58 s before the mark.
The first failure was `ETIMEDOUT` 50 ms before the mark. All four
later reads failed. The program reported cutoff and exited 1 on its
own about 50 ms after the mark, before the end limit. The checker placed
the last outgoing packet about 50 ms before the mark, with up to 1.61 s
of clock uncertainty. No packet left more than 2.5 s after the mark.

The checker first said “no” for “Reads went on until the sending mark.”
Its rule omitted the client's own 50 ms send margin. The rule was
corrected after the run. Reading the same recording again gave “yes.”
The pause has no confirmed calls. Two near its edges could not be
placed inside or outside it.

### Refused comparison and other gaps

The fourth recording was refused because the packet recorder lost
packets. IronAFS did not run in it. Comparison outputs and fixture
checks, cold traffic, standard-client shutdown and silence before the
mount, and per-command cold, warm and lab times, calls, packets and
octets remain MISSING. There is no speed result against the standard
client.

Watcher spawn failure still rests on inspection. Suspension of the
mount across the cut, power-down, ordinary mount-point refusal on real
servers, longer idle periods and unanswered calls remain MISSING. The
earlier small-file, large-file and link runs are in the mount
specification. Section 10.5 accepts model evidence for an ordinary
symbolic link with mount-point text.

## Review and validity

| Venue | Result |
|---|---|
| Local checks | `cargo xtask check` on macOS Arm64 at the final build: exit 0, 3,763 tests passed, 3 skipped. |
| Linux | Linux Arm64 container without a network at the final build: the tests of seven crates, 1,055 passed, none failed, 7 ignored. |
| B host controls and faults | Retained: 433 client controls, three lab controls, and the seven F72 controls and three additional faults from `dc9858bb`. Executed at B: three selected controls passed before and after fault runs, plus a final restored cancellation control. Four plants failed: two cancellation variants and the two range variants. Nine cancellation variants and the range-planning survivor passed. Controls and survivors exited 0; caught plants exited 100. Faults and individual results are in the appendix. |
| Linux kernel cases and red runs | At B, 48 of 48 kernel cases passed on four systems: Ubuntu 24.04 and 26.04, each on x86-64 and Arm64. 26 faults were planted, 13 of them at B and 13 at `51fc96de`, whose planted files and deciding test files are the same at B. Each made its named test fail on all four systems. The kernel fault table names each one. |
| Reviews | A fresh session of `claude-code:claude-opus-5-6` (second seat; its family wrote parts of this page) first found the missing first contact, FAIL 1/3/3, and then passed the page, PASS 0/0/4. `gemini:gemini-4-neon-high` found contradictions and a claim without a test, FAIL 0/2/1, then the kernel faults that had not run at B, FAIL 0/1/0, and passed the repaired page, PASS 0/0/0. All findings are repaired but one: Gemini called three line numbers wrong that are right at B, and did not repeat it. Both passed its security each time. The counts are blocker, major and minor. |

Before the merge with main, the validity command below ran with
`BUILD_COMMIT=HEAD` and exited 0. The real-server observations above
are for the program identified by the revision and digest in those
recordings.

The decision on rows 1, 1a and 2 is in the reviews row above.
The earlier page gives the build record and approval requirements. Use the
same build command, resolved toolchain, target and build inputs. Replace
`BUILD_COMMIT` with the commit to build and require exit 0.

~~~sh
git diff --quiet 836dd6c29aa3724afca43445bd3ec242e72bde28 BUILD_COMMIT -- \
  Cargo.toml Cargo.lock rust-toolchain.toml .cargo/config.toml \
  crates/ironafs-rx-lab crates/ironafs-client crates/ironafs-config \
  crates/ironafs-fuse crates/ironafs-net crates/ironafs-os crates/ironafs-proto \
  crates/ironafs-rx crates/ironafs-time crates/ironafs-vfs crates/ironafs-xdr
~~~


## Host fault appendix

Each fault is planted alone in an isolated copy of its stated revision.
A controls and caught runs exited 0 and 101 with `cargo test --offline -j 4`;
B controls and caught runs exited 0 and 100 with
`cargo nextest run --offline --locked -j 4 --retries 0 --no-tests fail --no-fail-fast`.
Select the row's package with `-p`, its integration binary with `--test it`
or unit binary with `--lib`, and the test name with `-E 'test(NAME)'` for
nextest (a positional filter for `cargo test`). Test names below omit module
prefixes. A deciding message is quoted or shortened to the deciding values.
All positions, including retained A rows, were checked against B for the
quoted statement or edited expression. Prefixes are repository-relative:
`C` = `crates/ironafs-client/src`, `P` = `crates/ironafs-proto/src`,
`R` = `crates/ironafs-rx/src`, `L` = `crates/ironafs-rx-lab/src`.
Use package `ironafs-client` and `--test it` unless noted.
Unit tests in `C/mount_tables`, `C/owner/listing/tests.rs` and
`C/owner/listing/crossing/proof/tests.rs` use `--lib`; the latter two test
files also contain the claim, ticket and range witnesses. Protocol and Rx
rows use their own package, except fetch faults caught by client tests.

The A record has 68 caught runs for 59 fault ids. A retains 29 faults
(33 distinct fault/test pairs); the affected earlier witnesses were
replaced by B runs. B has 47 caught fault variants: 40 retained from the
predecessor record, three additional F72 variants from `dc9858bb`, and four
executed at the final B build (two cancellation and two range variants).
The limited-owner plant repeats the no-first-root-repeat edit with another
witness; labelled variants are not independent defects. Survivors are
listed separately below.

### B results

| Fault id | File:line | Change | Test that caught it | Deciding message |
|---|---|---|---|---|
| `skip-second-root` | `C/owner/listing/crossing.rs:83` | Omit the second root status. | `startup_qualifies_both_names_before_either_root` | got [527, 533, 527, 533, 132]; expected [527, 533, 527, 533, 132, 132] |
| `skip-held-drain` | `C/owner/listing.rs:722` | Return success without the plain-read publication drain. | `held_check_samples_again_after_drain` | Ok(()) instead of Publish(Refused(ClockFailed)) |
| `known-difference-loses-to-missing` | `C/mount_tables/handles.rs:62` | Require completeness before checking known differences. | `known_difference_decides`, `reached_entry_difference_finishes_only_that_open_and_its_cookies` | got TimedOut; expected Stale |
| `accept-undecided-listing` | `C/owner/listing.rs:1780` | Decode a listing despite an undecided grant. | `names_need_grant` | got TimedOut; expected Access |
| `allow-marked-link-nul` | `C/owner/listing.rs:1291` | Replace NUL with a nonzero octet. | `link_refuses_a_zero_octet` | unwrap_err on Ok(LinkTarget), embedded NUL changed |
| `holder-planning-grant-denial-skipped` | `C/owner/listing.rs:1691` | Ignore the holder’s planning grant denial. | `holder_denial_and_version_refusals_stop_before_target` | got TimedOut; expected Access |
| `count-depth-from-one` | `C/owner/listing/crossing.rs:751` | Refuse at depth 31 instead of 32. | `depth_32_uses_169_tickets_for_an_unaligned_mebibyte` | called `Result::unwrap()` on an `Err` value: NotSupported |
| `crossing-claim-ignores-held-tickets` | `C/owner/listing/crossing.rs:607` | Omit the crossed claim drain. | `target_location_refusal_needs_the_holder_at_claim` | got Ok(()); expected Err(Stale) |
| `omit-search-status-binding` | `C/owner/listing/crossing/proof/claim.rs:208` | Ignore the deciding search status binding. | `claim_rejects_substituted_search_status_on_grant_and_denial` (client `--lib`) | got Ok(()); expected Err(Stale) |
| `omit-preparation-kind` | `C/owner/listing/crossing/proof.rs:487` | Omit the repeated kind comparison in preparation. | `repeated_crossed_root_kind_is_checked_for_each_status_operation` | got Ok(()); expected Err(Stale) |
| `withhold-final-search-grant` | `C/owner/listing/crossing.rs:419` | Require no grant for final directory search. | `crossed_search_answers`, `access_answers` | got Ok(()); expected Err(Access) |
| `drop-search-status-proof` | `C/owner/listing.rs:740` | Accept any retained search-access proof. | `publication_binds_one_volume_search_ticket_verdict_and_grant` (client `--lib`) | Ok(()) instead of Publish(Rights) |
| `skip-held-retirement-send-guards` | `C/owner/transport.rs:207`, `:314` | Remove both pre-send and attempt retirement guards. | `checked_retirement_holds_the_link_and_suppresses_sends_until_settlement`, `deferred_retirement_refuses_a_ready_callback_reply` (client `--lib`) | extra send; 2 instead of 1; held-link packets differ |
| `omit-claim-planning-call` | `C/owner/listing/crossing/proof/claim.rs:234` | Ignore the range fetch’s planning-call binding. | `range_claim_binds_each_exact_span_to_its_plan_call_count_ticket_and_volume` (client `--lib`) | got Ok(()); expected Err(Stale) |
| `first-drain-skipped` | `C/owner/listing.rs:887` | Skip the drain before the first request call. | `waiting_break_is_counted_before_the_first_send_and_cannot_cross_new_tickets` | got 7; expected 5 |
| `discarded-crossing-reservations-published` | `C/mount.rs:415` | Settle a failed claim as accepted. | `failed_claim_does_not_publish_crossed_node_or_reuse_its_id` | TimedOut instead of Stale |
| `skip-link-version-comparison` | `C/owner/listing.rs:1296` | Skip fetched link extent/version agreement. | `link_rechecks_the_data_reply_kind_and_version` | unwrap_err on Ok(LinkTarget) |
| `skip-crossed-root-placement` | `C/owner/listing/crossing.rs:85` | Return the second root as the binding root. | `two_volume_start_attaches_the_binding_identity` | called `Result::unwrap()` on an `Err` value: Stale |
| `late-completion-ignore-crossing-deadline` | `C/owner/listing/crossing.rs:609` | Ignore expiry after the crossed claim drain. | `claim_deadline_outranks_a_simultaneous_drain_refusal` (client `--lib`) | got Err(Refused(Closed)); expected Err(Refused(Deadline)) |
| `kept-crossing-final-page-count` | `C/owner/listing/crossing.rs:439` | Use the saved count instead of the fresh count. | `continuation_claim_checks_the_fresh_directory_version_and_count` (client `--lib`) | got Ok(()); expected Err(VolumeMismatch) |
| `crossed-search-checks-attribute-time` | `C/owner/listing/crossing.rs:389` | Apply attribute-time checks to directory search. | `empty_and_search_access_ignore_attribute_time_in_both_modes` | got Err(Protocol); expected Ok(()) |
| `unchecked-status-retirement-on-refusal` | `C/owner/listing.rs:1057` | Keep a connection after an invalid decoded reply. | `malformed_target_location_is_a_call_failure_even_if_holder_breaks`, `malformed_address_reply_during_crossing_retires_location_link` | called `Result::unwrap()` on an `Err` value: TimedOut |
| `skip-crossing-entry-uuid-check` | `C/owner/listing/crossing.rs:329` | Accept a different server UUID. | `startup_rejects_duplicate_id_and_wrong_uuid_before_second_address` | got TimedOut; expected Stale |
| `omit-crossing-grant-version-ahead-of-authority` | `C/owner/listing.rs:1750` | Check fetch authority before extent agreement. | `page_after_replay_checks_version_before_grant_or_invalid_contents` | got Access; expected Stale |
| `one-more-crossing-ticket` | `C/owner/listing/crossing/proof.rs:26` | Raise the ticket cap from 170 to 171. | `tickets_and_fixed_proof_slots_refuse_one_past_then_release` (client `--lib`) | got Ok(()); expected Err(CallLimit) |
| `forget-startup-claim` | `C/owner/listing/crossing.rs:84` | Omit the final two-volume startup claim. | `startup_refuses_expiry_while_draining_after_both_roots` | unwrap_err on Ok(MountRunner) |
| `use-another-live-file-ticket` | `C/owner/listing/crossing/proof/claim.rs:54` | Accept an observation without its exact ticket binding. | `every_ticket_substitution_is_refused_even_when_both_tickets_are_live` (client `--lib`) | got Ok(()); expected Err(Stale) |
| `check-search-kind-before-extent` | `C/owner/listing.rs:221` | Decide search kind without qualifying extent. | `access_lengths_not_served` | got Err(Access); expected Err(Protocol) |
| `no-first-root-repeat` | `C/owner/listing.rs:1481` | Select Checked instead of FirstRoot for the binding root. | `two_volume_start_survives_first_contact` | called `Result::unwrap()` on an `Err` value: Stale |
| `repeat-malformed-first-root` (retained from `dc9858bb`) | `C/owner/calls.rs:285` | Remove the `!bad_discard` retry guard. | `two_volume_start_does_not_repeat_a_malformed_crossed_root` | unwrap_err on Ok(MountRunner) |
| `no-first-root-repeat-limited` (retained from `dc9858bb`) | `C/owner/listing.rs:1481` | Select Checked instead of FirstRoot for the binding root under the lab send limit. | `limited_two_volume_start_survives_first_contact` | called `Result::unwrap()` on an `Err` value: Stale |
| `ignore-first-root-sending-mark` (retained from `dc9858bb`) | `C/owner/send_limit.rs:104` | Ignore the sending-mark branch in `check_boot`. | `sending_mark_cuts_off_the_first_root_repeat` | sending mark did not cut off startup: () |
| `repeat-first-root-twice` | `C/owner/calls.rs:288` | Allow an already retried first-root call to repeat again. | `two_volume_start_refuses_a_break_during_the_repeat` | unwrap_err on Ok(MountRunner) |
| `repeat-second-root` | `C/owner/listing.rs:1483` | Use Legacy for the second root status. | `two_volume_start_refuses_a_reset_during_the_second_root` | got [527, 533, 527, 533, 132, 132, 132]; expected [527, 533, 527, 533, 132, 132] |
| `fresh-first-root-deadline` | `C/owner/calls.rs:302` | Assign a new 20-second deadline before repeating. | `first_root_repeat_keeps_the_startup_deadline` | got 0; expected 1 |
| `retry-checked-calls` | `C/owner/calls.rs:284` | Make all fences eligible for retry. | `a_break_during_each_later_file_call_stops_at_that_call` | got Protocol; expected Stale |
| `skip-between-call-fence` | `C/owner/listing.rs:1075` | Omit the earlier-ticket fence before checked calls. | `earlier_tickets_are_checked_before_call_and_fetch_decoding` (client `--lib`) | got Some(NoReply(FetchStatus, PeerLost)); expected Some(Publish(Stale)) |
| `accept-replaced-point` | `C/owner/listing/crossing.rs:701` | Ignore the recorded mount point when selecting its child. | `replay_after_a_completed_prefix_rejects_removed_replaced_and_retargeted_edges` | got TimedOut; expected Stale |
| `skip-claim-drain` | `C/owner/listing/crossing.rs:607` | Omit the crossed claim drain. | `held_crossing_stops_on_policy_or_permit_loss` (client `--lib`) | assertion failed: matches!(claim(owner, check), Err(PublishError::Refused(_))) |
| `discard-keeps-retirement` | `C/mount.rs:471` | Omit settlement from request discard. | `forgetting_a_refused_crossing_retires_its_file_connection` | called `Result::unwrap()` on an `Err` value: Stale |
| `accept-duplicate-name` | `L/mount/lab.rs:49` | Accept equal first and second names. | `both_crossing_names_must_fit_the_mount_grammar_and_differ` (lab `--lib`) | unwrap_err on Ok(LabMount) |
| `drop-second-name` | `L/mount/adapter.rs:108` | Select the one-volume runner regardless of the optional name. | `child_start_does_not_drop_an_unavailable_second_name`, `child_start_qualifies_the_second_volume_before_serving_crossings` (lab `--lib`) | None instead of Some(TimedOut); child reply bytes differ |
| `drop-later-edge-deadline-precedence` | `C/owner/listing.rs:1073` | Omit the deadline claim before the earlier-ticket fence. | `checked_call_reports_expiry_before_an_earlier_stale_ticket` (client `--lib`) | got Some(Publish(Stale)); expected Some(Publish(Refused(Deadline))) |
| `bypass-all-five-cancel-checks` (executed at final B) | `C/owner/calls.rs:346`, `:634`, `:226`; `C/owner/transport.rs:81`, `:236` | Bypass cancellation in the verdict, publication fence, repeat start, cancellation tick and pre-send check together. | `cancellation_stops_the_first_root_repeat` | got [527, 533, 527, 533, 132, 132, 132]; expected [527, 533, 527, 533, 132] |
| `first-root-never-cancel-watch` (executed at final B) | `C/owner/listing.rs:1085` | For FirstRoot only, construct the Call with a watch that never fires. | `cancellation_stops_the_first_root_repeat` | got [527, 533, 527, 533, 132, 132]; expected [527, 533, 527, 533, 132] |
| `skip-range-planning-agreement` (executed at final B) | `P/codec/fs/fetch.rs:648` | Omit the planning extent and version comparison. | `identity_range_rejects_growth_shrinkage_and_version_change_at_each_span` | got NoReply(FetchData64, PeerLost); expected Protocol(Error { kind: FetchObjectMismatch, procedure: FetchData64, field: "planning extent" }) |
| `skip-both-range-agreements` (executed at final B) | `P/codec/fs/fetch.rs:648`, `:654` | Omit both planning and assembly agreement checks. | `a_changed_or_malformed_second_span_refuses_the_whole_range` | unwrap_err on Ok(Data), length 262146 |

### A results

| Fault id | File:line | Change | Test that caught it | Deciding message |
|---|---|---|---|---|
| `unclipped-tail-count` | `P/codec/fs/fetch.rs:578` | Use the requested length without clipping it to EOF. | `identity_range_fetches_exact_spans_and_clips_at_eof` | unwrap on RangeNotSupported, exact range |
| `zero-wire-proof` | `P/codec/fs/fetch.rs:167` | Request zero proof octets instead of one. | `mount_reads_exact_spans_and_requires_a_proof_at_eof`, `read_right_is_asked` | called `Result::unwrap()` on an `Err` value: Protocol |
| `ignore-prefix` | `P/codec/fs/fetch.rs:373` | Ignore the high count word. | `exact_read_checks_frame_count_extent_and_kind_before_publication` | called `Result::unwrap_err()` on an `Ok` value: Data(ReadData { len: 2, extensions: Extensions { items: [], bytes: 0 }, .. }) |
| `forget-keeps-a-dead-node` | `C/mount_tables/nodes.rs:138` | Keep zero-reference non-root nodes. | `node_lifetimes`, `handles_replay_after_forgetting_the_non_root_holder_and_open_nodes` | got TimedOut; expected Stale |
| `release-ignores-the-node` | `C/mount_tables/handles.rs:259` | Release without comparing the node. | `release_checks_first_and_can_remove_a_finished_open` (client `--lib`) | got Ok(()); expected Err(Stale) |
| `ignore-handle-release-user` | `C/mount_tables.rs:400` | Do not drop the released handle’s chain user. | `seeded_crossing_lifetimes_match_reference_after_every_transition` (client `--lib`) | seed 0x594c69666574696d, step 42, action 5: chain users differ |
| `required-location-incomplete` | `C/mount_tables/handles.rs:71` | Return success instead of requiring complete compared evidence. | `missing_evidence_ends_nothing` | got TimedOut; expected Offline |
| `wrong-mount-text-count` | `P/codec/fs/fetch.rs:218` | Encode the chunk count instead of the mount-text count. | `mount_text_plan_checks_length_and_encodes_the_whole_text_count` (proto `--lib`) | got [0, 4, 0, 0]; expected [59, 154, 201, 255] |
| `ignore-ack-cancel` | `C/owner/transport.rs:236` | Exclude ACK from cancellation checks. | `take_refuses_queued_pace_acks_on_cancel_deadline_or_clock_doubt` (client `--lib`) | got 3; expected 1 |
| `skip-caller-before-search` | `C/mount/operations.rs:208` | Skip execute-only caller admission. | `access_answers` | got Ok(()); expected Err(Access) |
| `permit-over-limit-file` | `P/codec/fs/fetch.rs:399` | Raise the supported file cap by one. | `identity_range_checks_both_size_caps_before_data` | got 4; expected 3 |
| `split-at-old-boundary` | `P/codec/fs/fetch.rs:532` | Split a range at old chunk boundaries. | `unaligned_mount_mebibyte_uses_four_contiguous_fetches`, `mount_reads_exact_spans_and_requires_a_proof_at_eof` | called `Result::unwrap()` on an `Err` value: Protocol |
| `release-ignores-the-binding` | `C/mount_tables/handles.rs:141` | Ignore the capability’s binding. | `records_are_compared_for_capabilities_lookups_and_handles` (client `--lib`) | got None; expected Some(Stale) |
| `allow-one-more-node` | `C/mount_tables/nodes.rs:95` | Allow one node past the cap. | `full_tables_allow_existing_lookups_releases_and_continuations` (client `--lib`) | got None; expected Some(Busy) |
| `forget-removes-root` | `C/mount_tables/nodes.rs:138` | Remove the root when its reference count is zero. | `root_and_counts_survive_forget_with_the_expected_faults` (client `--lib`) | called `Option::unwrap()` on a `None` value |
| `short-write-accepts-reservation` | `C/mount.rs:426` | Publish reservations on a refused write. | `crossed_open_and_page_settlement_leave_no_ghost_capability_or_cookie` | got false; expected true |
| `ready-callback-on-held-retiring-link` | `C/owner/transport.rs:314` | Remove the attempt retirement guard. | `deferred_retirement_refuses_a_ready_callback_reply` (client `--lib`) | got 2; expected 1 |
| `ignore-kept-read-right` | `C/mount_tables/handles.rs:377` | Accept every retained read right. | `kept_right_narrows` | got TimedOut; expected Access |
| `read-proof-as-whole-piece` | `P/codec/fs/fetch.rs:167` | Request a whole chunk for the proof. | `exact_plan_checks_bounds_and_proof_keeps_its_cap_at_zero` (proto `--test it`) | encoded proof count 262144 instead of 1 |
| `old-ack-rule` | `R/machine/call.rs:274` | Queue only final ACKs; omit two-packet pace ACKs. | `growing_window_187_packets_complete_without_ack_timer`, `gap_repeat_delays_and_final_gap_completes_at_once` (rx `--test it`) | 187 packets, window ending at 2, ACK first 1 |
| `wrong-node-accepted-by-handle` | `C/mount_tables/handles.rs:327` | Ignore node agreement when using a handle. | `handle_and_node_must_match_for_every_use` (client `--lib`) | got None; expected Some(Stale) |
| `substitute-open-binding-incarnation` | `C/mount_tables/handles.rs:96` | Skip the binding-volume incarnation comparison. | `each_incarnation_value_in_either_volume_finishes_only_the_used_handle` | got TimedOut; expected Stale |
| `skip-mount-text-bound` | `P/codec/fs/fetch.rs:213` | Accept length zero and the excluded upper bound. | `mount_text_plan_checks_length_and_encodes_the_whole_text_count` (proto `--lib`) | unwrap_err on Ok(FetchPlan), length 4096 |
| `erase-caller-for-execute-only` | `C/mount/operations.rs:208` | Refuse execute-only ACCESS before caller admission. | `one_caller_record` | assertion failed: matches!(answer.outcome, Ok(Reply::Done)) |
| `single-volume-root-may-be-file` | `C/mount.rs:245` | Accept a file as the single-volume root. | `start_checks_root_before_attaching` | unwrap_err on Ok(MountRunner) |
| `bypass-caller-admission-for-access` | `C/mount/operations.rs:166` | Skip caller checking on ACCESS. | `one_caller_record` | got TimedOut; expected Stale |
| `allow-chain-record-65537` | `C/mount_tables/chains.rs:15` | Raise the chain-record cap to 65,537. | `records_and_bytes_refuse_one_past_and_recover_after_last_user` (client `--lib`) | got 65537; expected 65536 |
| `ack-preflight-cutoff-skipped` | `C/owner/transport.rs:240`, `:317` | Skip both owner cutoff checks for ACKs. | `lab_pace_ack_checks_the_owner_and_socket_clock` (client `--lib`) | got 1; expected 0 |
| `lengthen-original-request-deadline` | `C/mount.rs:28` | Give requests 40 seconds instead of 20. | `later_edge_obeys_the_original_deadline` | got 40000000000; expected 20000000000 |

### Kernel fault table

Each row was planted in a copy of its stated revision, alone or with up to two
others that other tests decide; the build numbers in the last column show which
shared one. The named kernel test (`mount::tests::kernel::`) failed with the
message on Ubuntu 24.04 and 26.04, on x86-64 and Arm64. Positions are at B:
`C` is `ironafs-client/src`, `P` is `ironafs-proto/src`, `D` is
`ironafs-fuse/src` and `L` is `ironafs-rx-lab/src`. A row ran again at B when
the planted file or the deciding test file had changed since `51fc96de`.

| Fault | Place and change | Deciding test | Message | Revision, build |
|---|---|---|---|---|
| `accept-hash-selector` | Accept every selector of mount text, `P/codec/fs.rs:173` | `crossing::crossed_model_lists_reads_and_keeps_links` | `mount: expected errno 95` | `51fc96de`, 5 |
| `accept-short-device-write` | Treat any device write as whole, `D/driver.rs:537` | `crossing::an_uncertain_crossed_open_write_ends_the_mount` | `uncertain crossed OPEN did not stop serving` | `51fc96de`, 2 |
| `allow-hash` | Accept the read-only selector too, `P/codec/fs.rs:173` | `crossing::crossed_model_lists_reads_and_keeps_links` | `mount: expected errno 95` | `51fc96de`, 1 |
| `drop-child-second-name` | Give the timed child no second name, `L/mount/linux/timed.rs:162` | `lab::mount_lab_crosses_to_the_second_model_over_loopback` | `Operation not supported` | B, 16 |
| `expose-mount-text` | Treat every link status as an ordinary link, `P/codec/fs.rs:97` | `crossing::crossed_model_lists_reads_and_keeps_links` | `crossing did not return a directory` | `51fc96de`, 6 |
| `holder-grants-target-search` | Ask nothing of the target on a search, `C/owner/listing/crossing.rs:419` | `crossing::crossing_rights_and_text_refuse_before_the_target` | `chdir admitted on target without lookup permission` | B, 23 |
| `idle-answered` | Answer calls that arrive while idle, `C/owner/transport.rs:459` | `lab::mount_lab_lists_stats_reads_without_answering_an_idle_call` | `expected exactly the two first-contact answers` | B, 14 |
| `keep-malformed-location-connection` | Keep the location connection after a failed reply, `C/owner/listing.rs:1057` | `crossing::checked_refusals_and_call_failures_settle_their_own_links` | `second-malformed: location connection retirement` | B, 20 |
| `merge-descendants` | Leave the chain out of the node key below a root, `C/mount_tables/nodes.rs:152` | `crossing::crossed_entrances_keep_linux_parents` | `crossed descendants share an inode: /one` | `51fc96de`, 9 |
| `merge-entrances` | Leave the chain out of the node key, `C/mount_tables/nodes.rs:152` | `crossing::crossed_entrances_keep_linux_parents` | `crossed entrances share an inode` | `51fc96de`, 7 |
| `misreport-cutoff-as-normal-exit` | Exit 1 at the cutoff in place of the abort, `L/mount/linux/timed.rs:114` | `lab::sending_mark_ends_a_pending_crossing_and_detaches` | `left: Some(2)` | B, 15 |
| `mode-grants-search` | Let the mode bits decide a search, `P/grants.rs:112` | `acceptance::listings_keep_kernel_order` | `chdir admitted without lookup permission` | `51fc96de`, 6 |
| `no-first-repeat` | Never repeat the first root status, `C/owner/calls.rs:284` | `lab::mount_lab_crosses_to_the_second_model_over_loopback` | the mount was not connected | B, 14 |
| `omit-claim-drain` | Skip the drain before the last claim, `C/owner/listing/crossing.rs:607` | `crossing::checked_refusals_and_call_failures_settle_their_own_links` | `second-break-foreign` | B, 18 |
| `refuse-crossed-search` | Refuse every search through a crossing, `C/owner/listing/crossing.rs:388` | `crossing::crossed_entrances_keep_linux_parents` | `PermissionError: [Errno 13] Permission denied` | B, 22 |
| `refuse-execute` | Refuse the question for execute alone, `C/mount/operations.rs:208` | `acceptance::listings_keep_kernel_order` | `PermissionError: [Errno 13] Permission denied` | `51fc96de`, 5 |
| `reject-depth-thirty-two` | Refuse one level too early, `C/owner/listing/crossing.rs:751` | `crossing::full_holders_replay_thirty_two_edges_and_refuse_the_next` | `depth 32 was refused` | B, 19 |
| `retain-finished-handle` | Keep a finished handle when crossed, `C/mount/operations.rs:540` | `crossing::a_reached_incarnation_difference_finishes_only_its_handle` | `restoration revived a finished handle` | `51fc96de`, 4 |
| `reuse-lookup-grant` | Take the lookup grant from the earlier status, `C/owner/listing.rs:291`, `C/owner/listing.rs:1775` | `acceptance::listings_keep_kernel_order` | `relative lookup reused an earlier grant` | B, 20 |
| `short-slice` | Drop the last octet of a read, `C/mount/operations.rs:426` | `acceptance::small_reads_fetch_each_content_octet_once` | `small READ bytes` | `51fc96de`, 12 |
| `skip-text-planning-grant` | Ignore the refusal in the mount text planning status, `C/owner/listing/crossing.rs:726` | `crossing::crossing_rights_and_text_refuse_before_the_target` | `text-status-denied` | B, 19 |
| `trust-foreign-uuid` | Compare the server identity at start only, `C/owner/listing/crossing.rs:331` | `crossing::both_locations_precede_roots_and_replacements_are_requalified` | `startup call order for second-uuid` | B, 17 |
| `trust-removed-edge` | Use the recorded edge when the name is gone, `C/owner/listing/crossing.rs:692` | `crossing::crossed_handles_replay_and_release_independently` | `holder-removed: handle skipped its crossing replay` | B, 20 |
| `whole-content-piece` | Fetch whole pieces and cut out the range, `P/codec/fs/fetch.rs:514`, `P/codec/fs/fetch.rs:530`, `P/codec/fs/fetch.rs:600`, `P/codec/fs/fetch.rs:663` | `acceptance::small_reads_fetch_each_content_octet_once` | `READ exact fetch tuples` | `51fc96de`, 11 |
| `whole-proof-piece` | Ask for a whole piece as the proof, `P/codec/fs/fetch.rs:167` | `acceptance::small_reads_fetch_each_content_octet_once` | `OPEN proof tuple` | `51fc96de`, 10 |
| `zero-filled-slice` | Return zeros of the right length, `C/mount/operations.rs:426` | `acceptance::small_reads_fetch_each_content_octet_once` | `small READ bytes` | `51fc96de`, 13 |

### Surviving variants

A passing test on a plant is not a red witness. The following list includes
the nine earlier surviving entries in the host fault record, the independent
first-guard, two-target-check and discard variants, and all nine cancellation
variants. Reasons concern the
specified plant and test; a fault caught by another test is not harmless in
every path. The retained B replays returned 0 for the three original
surviving variants in changed files and for the two-target-check variant.
At the final B build, all nine cancellation variants below and the
range-planning survivor returned 0. None receives red credit.

| Fault and surviving test | Why that run still refuses, or what it does not exercise (B code positions) |
|---|---|
| `skip-checking-new-target-text`, `replay_after_a_completed_prefix_rejects_removed_replaced_and_retargeted_edges`; also `skip-both-target-text-checks` at B | The first plant removes `C/owner/listing/crossing.rs:748`; the second removes that check and `C/owner/listing/crossing/proof/claim.rs:376`. The recorded root still has to match at `C/owner/listing/crossing.rs:769` and `C/owner/listing/crossing/proof/claim.rs:387`. The two configured volumes cannot have the same root volume ID (`C/owner/listing/crossing.rs:315`), so retargeting still refuses. Both variants passed their B test; neither is credited as a catch. |
| `omit-the-crossing-policy-fence`, `held_crossing_stops_on_policy_or_permit_loss` | Remove the shared fence and file-policy check at `C/owner/listing/crossing.rs:622`. The unchanged earlier drain at `:607` calls `C/owner/calls.rs:588` and `:590`, which check current policy, permit and each ticket link through `publication_fence` at `:623` and `check_ticket_link` at `:485`. Thus this test's policy close, changed file/location credential and veto are refused before the omitted checks. Replayed at B, exit 0. Omitting the drain instead is caught by this test (`skip-claim-drain`). |
| `drop-later-edge-deadline`, `later_edge_obeys_the_original_deadline` | Remove the early deadline claim at `C/owner/listing.rs:1073`. The request still supplies its original deadline to the call at `:1084`; `C/owner/calls.rs:211` retains it and `C/owner/transport.rs:255` checks it before sending. The final crossed claim checks it at `C/owner/listing/crossing.rs:609`. The test therefore still sees the original 20-second limit. Replayed at B, exit 0. This omission changes expiry-versus-stale precedence: the B unit test `checked_call_reports_expiry_before_an_earlier_stale_ticket` catches it, reporting Publish(Stale) instead of Publish(Refused(Deadline)); see `drop-later-edge-deadline-precedence`. |
| `one-more-crossing-chain`, `records_and_bytes_refuse_one_past_and_recover_after_last_user` | Only the record reservation at `C/mount_tables/chains.rs:154` gets a limit of MAX_RECORDS + 1. The independent edge-index reservation at `:156` retains MAX_RECORDS. `C/mount_tables/sorted_map.rs:85` refuses when that index is full, before `reserve_edge` can return an update. The plant can reserve one extra record slot but cannot publish another chain. Raising the shared constant instead is caught by `allow-chain-record-65537` at A. |
| `ignore-ack-attempt-mark`, `lab_pace_ack_checks_the_owner_and_socket_clock` | Skip `check_lab_send` for ACKs at `C/owner/transport.rs:317`. The owner pre-send check at `:240` still checks cutoff, and `:320` still uses `send_checked` with the fixed endpoints and the fresh per-attempt time check at `:324`. Removing both owner cutoff checks is caught at A by `ack-preflight-cutoff-skipped`. |
| `skip-range-planning-agreement`, `a_changed_or_malformed_second_span_refuses_the_whole_range` | Remove the planning comparison at `P/codec/fs/fetch.rs:648`. The second span is still compared with the first span by the assembly check at `:654`, which rejects its changed extent or version. Replayed at final B, exit 0. At final B the identity-range test catches disagreement already on the first span; removing both comparisons is caught by this mount test (`skip-both-range-agreements`). |
| `required-location-incomplete`, `missing_values_binding_failure_and_rights_recover_with_cookies` | The plant removes completeness from `C/mount_tables/handles.rs:71`. The crossed route independently calls `evidence.require_complete()` at `C/owner/listing/crossing.rs:324` for opens and held handles before file calls; missing values still refuse without finishing the handle. The same omission is caught in the single-volume `missing_evidence_ends_nothing` at A. |
| `release-ignores-the-node`, `records_are_compared_for_capabilities_lookups_and_handles` | The plant drops the node term at `C/mount_tables/handles.rs:259`. This test exercises caller, lookup and handle records and guessed capabilities (`C/mount_tables/tests.rs:374` through `:406`); it does not release a handle. The node requirement is tested directly by `release_checks_first_and_can_remove_a_finished_open`, which caught this fault at A. This survivor is a test pairing, not evidence that unchecked release is safe. |
| `skip-held-retirement-send-guards`, single-guard variant, `checked_retirement_holds_the_link_and_suppresses_sends_until_settlement` | Removing only `C/owner/transport.rs:207` leaves the attempt guard at `:314`, which refuses every file send while retirement is held. The combined two-guard omission is caught at B by this test and `deferred_retirement_refuses_a_ready_callback_reply`. The first-guard-only variant has the same reason. |
| Discard without settlement, surviving the earlier client suite | `C/owner/transport.rs:314` keeps file sends blocked while `deferred_file_retirement` remains set; this fails closed but prevents recovery. It is caught at B by `discard-keeps-retirement` and `forgetting_a_refused_crossing_retires_its_file_connection`. `C/mount.rs:471` invokes `settle_crossing`, and `C/owner/listing/crossing.rs:640` takes the flag and retires the old connection. |
| Five individual cancellation bypasses, `cancellation_stops_the_first_root_repeat` | Each check alone is masked by the others. Bypassing the original verdict's cancellation check at `C/owner/calls.rs:346` leaves the retry's publication fence at `:634`. Bypassing only that fence, the repeat-start check at `:226`, the cancellation tick supplied by `C/owner/transport.rs:81`, or pre-send at `:236` leaves the original verdict. All five individual runs passed at final B; they do not independently witness each check. |
| Cumulative cancellation bypasses, `cancellation_stops_the_first_root_repeat` | Bypass the verdict and publication fence together: repeat start still refuses. Also bypass repeat start: the next turn's cancellation tick still refuses. Also bypass that tick: pre-send still refuses. All three variants passed at final B. Only bypassing all five checks sends the repeat and second root, caught above. |
| Replace the watch only on the repeat, `cancellation_stops_the_first_root_repeat` | Replace `call.cancel` immediately before `self.start(call)` at `C/owner/calls.rs:306`. The original verdict has already observed the fired watch and refuses before this replacement. Passed at final B. Constructing the initial FirstRoot Call with a never-set watch instead is caught by `first-root-never-cancel-watch`. |

Unmatched plants, compiler failures and setup failures receive no red credit.
There is no red credit for the unmatched `skip-qualified-extent` and
`prepare-later-page-without-snapshot` plants. Only caught variants in the
tables count as witnesses.
