<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Lab mount evidence renewal (#613)

Class S. This adds to the [earlier evidence](2026-12-28-591-lab-mount-evidence.md)
for ADR 0015 rows 1, 1a and 2. The earlier build was
`e6e3ef2d63c7fd9ee3182bb489bcbfe1b63fb5f0`. The next build is
`51fc96de6c58149e223e8c3efc93a1268475deb3`.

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
| `ironafs-client/src/owner/calls.rs` | #594 binds tickets to their calls and supplies request fences and retry selection for crossing. |
| `ironafs-client/src/owner/listing.rs` | #594 shares the reader with crossing and records its observations. #616 holds deciding ACCESS status and search grants. |
| `ironafs-client/src/owner/listing/crossing.rs` | #594 qualifies both roots, follows and replays edges, and checks held results. #616 adds the search decisions. |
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

## Changes to earlier evidence

Comparing the diff with the deciding code and tests in each earlier table
showed that the other properties take the same paths and checks.

A fault marked **here** made its test fail in a copy of `51fc96de` on macOS Arm64.
Other tests listed alongside these witnesses give supporting coverage.
**Kernel pending** marks a Linux mount and fault replay still due on this build.

| Earlier property | What changed | Test on this build | Fault caught and revision |
|---|---|---|---|
| Row 1 point 2, row 1a, ACK and ABORT, F57 | The new pace ACK uses the current send fence. | `take_refuses_queued_pace_acks_on_cancel_deadline_or_clock_doubt` | Ignore cancellation for ACKs, **here**. |
| Row 1 point 3, location and file DATA | Two location lookups and address checks precede both root checks and attachment. The binding root stays the first root. | `start_checks_root_before_attaching`, `startup_qualifies_both_names_before_either_root`, `two_volume_start_attaches_the_binding_identity` | Allow a file at the single-volume root, skip the second root, or attach the second volume as the binding, **here**. |
| Row 1 points 5 and 6, incoming identity and control, first DATA, final ACK, incoming answer and call verdict | A file connection held for retirement cannot send a queued call or an incoming answer. A faster outgoing ACK still checks the clock and cutoff. | `deferred_retirement_refuses_a_ready_callback_reply`, `checked_retirement_holds_the_link_and_suppresses_sends_until_settlement`, `lab_pace_ack_checks_the_owner_and_socket_clock` | Omit both retirement send checks or both owner cutoff checks for a pace ACK, **here**. |
| Row 2 binding, F2, F7, F18, F21, F33 and F36 | Checked answers and refusals can now carry a replay proof and deciding search status. The claim checks the earlier tickets again after draining. Lasting refusal still stops the mount. | `held_check_samples_again_after_drain`, `target_location_refusal_needs_the_holder_at_claim`, `publication_binds_one_volume_search_ticket_verdict_and_grant`, `held_crossing_stops_on_policy_or_permit_loss` | Skip the plain read drain, the crossed drain or the deciding status binding, **here**. See F66 and F68. |
| Valid file DATA, outgoing ACKs, receive turns | Each two-packet advance without a gap can queue an ACK before the delay expires. | `gap_repeat_delays_and_final_gap_completes_at_once`, `growing_window_187_packets_complete_without_ack_timer` | Wait for the old timer, **here**. |
| F5, F6, F42 and F45 | A crossed answer can reserve a chain user as well as a node, handle or page. Settlement still follows acceptance. | `crossed_open_and_page_settlement_leave_no_ghost_capability_or_cookie`, `failed_claim_does_not_publish_crossed_node_or_reuse_its_id`, `an_uncertain_crossed_open_write_ends_the_mount` (kernel) | Publish a failed claim or record a refused write, **here**. Short device write, **kernel pending**. |
| F8 to F11, F13 to F16 | Nodes and handles can refer to a chain. Release checks its capability and node and drops a user. FORGET can remove the node while the handle survives. ACCESS uses the same caller slot. | `full_tables_allow_existing_lookups_releases_and_continuations`, `node_lifetimes`, `root_and_counts_survive_forget_with_the_expected_faults`, `handle_and_node_must_match_for_every_use`, `release_checks_first_and_can_remove_a_finished_open`, `records_are_compared_for_capabilities_lookups_and_handles`, `one_caller_record` | Admit one node past the cap, keep a dead node, remove the root, ignore the handle node or capability binding, or bypass caller admission on ACCESS, **here**. See F69 for chain lifetime. |
| F20, F23 and F24, valid file DATA, large reads | Exact spans clip at EOF. Each reply has its own count, extent and version check. OPEN and empty READ use a one-octet proof. | `identity_range_fetches_exact_spans_and_clips_at_eof` replaces `large_reads_clip_to_eof_and_only_fetch_intersecting_pieces`. `a_changed_or_malformed_second_span_refuses_the_whole_range` replaces `a_changed_second_piece_refuses_the_whole_range`. Also `next_request_next_version`, `exact_read_checks_frame_count_extent_and_kind_before_publication` and `mount_reads_exact_spans_and_requires_a_proof_at_eof`. | Ask for an unclipped tail, skip both range agreement checks, ignore the count prefix or ask for zero proof octets, **here**. |
| F22 and F40 | A crossed page reacquires the directory grant and compares its fresh version and count. | `names_need_grant`, `continuation_claim_checks_the_fresh_directory_version_and_count`, `page_after_replay_checks_version_before_grant_or_invalid_contents` | Accept an undecided listing grant, compare only the saved version, or check the fetch grant before version agreement, **here**. |
| F25 to F27 | Search follows current status and the lookup bit. It qualifies the extent and can refuse kind 3 without fetching text. The empty mask still checks the data bounds. | `access_answers`, `access_lengths_not_served`, `empty_and_search_access_ignore_attribute_time_in_both_modes`, `no_execute_link_refusals_are_checked` | Omit the final search grant, check kind before extent, or check attribute time on search, **here**. See F71 for replay. |
| F28 | Both read paths check the retained handle right before fetching. | `kept_right_narrows` | Ignore that retained right, **here**. |
| F29 to F32 | An open compares all values at each reached location, even if it cannot use the route. | `known_difference_decides`, `missing_evidence_ends_nothing`, `each_incarnation_value_in_either_volume_finishes_only_the_used_handle`, `missing_values_binding_failure_and_rights_recover_with_cookies` | Check completeness before a known difference or accept incomplete evidence, **here**. See F70 for the reached-volume rule. |
| F3, F34, F37 and F38 | A disqualified crossing cannot cause a file call. The held refusal has its own retirement path. | `startup_rejects_disallowed_file_port_before_either_root`, `checked_retirement_holds_the_link_and_suppresses_sends_until_settlement`, `malformed_target_location_is_a_call_failure_even_if_holder_breaks` | Drop both send checks during held retirement or keep a malformed location link, **here**. |
| F56, F58 and F59, idle input | Two-volume startup takes the same deadline and drains before calling. Cutoff can stop a pending crossing. | `startup_refuses_expiry_while_draining_after_both_roots`, `waiting_break_is_counted_before_the_first_send_and_cannot_cross_new_tickets`, `sending_mark_ends_a_pending_crossing_and_detaches` (kernel) | Skip the first drain or skip the final startup claim, **here**. Misreport cutoff as a normal exit, **kernel pending**. |
| Large reads (kernel) | The device trace checks the proof and each forwarded READ against the wire tuples and counted bytes. | `file_sizes_match_digests`, `middle_read_crosses_four_mib`, `small_reads_fetch_each_content_octet_once` | Whole-piece content or proof, padded or short content, **kernel pending**. |
| Symbolic links | The shared fetch parser checks link class and extent. Only the two-volume path reads supported mount text as an edge. | `link_refuses_a_zero_octet`, `link_rechecks_the_data_reply_kind_and_version`, `crossed_model_lists_reads_and_keeps_links` (kernel) | Sanitize a NUL or ignore the link's fetched version, **here**. Accept the read-only selector, **kernel pending**. |

## Crossing and search

Section 7 ends at F71 on this build. The kernel cases also cover section 10.5.

| Case | Deciding check | Test on this build | Fault caught and revision |
|---|---|---|---|
| F62 | Qualify both locations before either root. A known wrong ID or server identity stops the address call. A qualified new second ID can be followed. | `startup_qualifies_both_names_before_either_root`, `startup_rejects_duplicate_id_and_wrong_uuid_before_second_address`, `live_crossed_node_checks_replaced_id_before_site` | Skip the second root or trust another server identity before the address call, **here**. |
| F63 | The holder needs its own lookup grant. Check the fetch version before its grant and contents. The target needs its own rights. | `holder_denial_and_version_refusals_stop_before_target`, `page_after_replay_checks_version_before_grant_or_invalid_contents`, `holder_grant_cannot_authorize_a_target_file_fetch` | Skip the holder's planning denial or check the page grant before its version, **here**. |
| F64 | Check mount text length, kind, execute class, extent and version. Parse only supported text. Ask for a directory at the new root. | `mount_text_plan_checks_length_and_encodes_the_whole_text_count`, `text_fetch_checks_kind_execute_extent_and_version_and_keeps_ordinary_links`, `mount_text_lengths_grants_and_root_kinds_stop_at_the_deciding_call` | Encode the link count word for mount text or admit an invalid planning length, **here**. |
| F65 | Check live edges, full file identities and repeated observations. Refuse a repeat or edge 33 before calling the target. | `depth_32_uses_169_tickets_for_an_unaligned_mebibyte`, `replay_after_a_completed_prefix_rejects_removed_replaced_and_retargeted_edges`, `repeated_crossed_root_kind_is_checked_for_each_status_operation` | Count depth from one or omit the kind comparison, **here**. |
| F66 | Bind the location pairs, all file tickets and each exact span to this request. A break still fences a held refusal. | `target_location_refusal_needs_the_holder_at_claim`, `every_ticket_substitution_is_refused_even_when_both_tickets_are_live`, `each_location_relation_and_grant_binding_is_rechecked_at_claim`, `range_claim_binds_each_exact_span_to_its_plan_call_count_ticket_and_volume` | Omit the drain on a held target refusal, accept another live ticket, or omit the range claim's planning call, **here**. |
| F67 | Refuse before a second location query when the holder denies lookup. Separate failures of the two server links. Hold a checked retirement through the write. | `denied_holder_stops_before_silent_or_aborting_target`, `malformed_target_location_is_a_call_failure_even_if_holder_breaks`, `checked_retirement_holds_the_link_and_suppresses_sends_until_settlement` | Keep a malformed location link or send while retirement is held, **here**. |
| F68 | Four exact fetches at depth 32 for an unaligned 1 MiB read. Enforce reservations and the original deadline. Stop on a lasting refusal. | `depth_32_uses_169_tickets_for_an_unaligned_mebibyte`, `records_and_bytes_refuse_one_past_and_recover_after_last_user`, `user_reservations_include_a_new_prefix_and_recover_on_release`, `tickets_and_fixed_proof_slots_refuse_one_past_then_release`, `later_edge_obeys_the_original_deadline`, `held_crossing_stops_on_policy_or_permit_loss` | Split at old piece boundaries, refuse the last legal edge, extend the original deadline, or accept one extra ticket or chain record, **here**. |
| F69 | A handle replays its own chain after FORGET. Release frees only unused prefixes. A failed claim or write gives away no user or cookie. | `handles_replay_after_forgetting_the_non_root_holder_and_open_nodes`, `seeded_crossing_lifetimes_match_reference_after_every_transition`, `crossed_open_and_page_settlement_leave_no_ghost_capability_or_cookie` | Keep a dead holder node or leak a chain user at release, **here**. |
| F70 | A reached disagreement finishes the used handle and its cookies. Missing evidence or lost rights alone allow recovery. | `each_incarnation_value_in_either_volume_finishes_only_the_used_handle`, `reached_entry_difference_finishes_only_that_open_and_its_cookies`, `missing_values_binding_failure_and_rights_recover_with_cookies` | Let missing evidence win over a known difference or skip the binding comparison, **here**. |
| F71 | Replay each edge. The final directory's current status decides search. A break or substituted deciding status spoils a held success or refusal. | `crossed_search_answers`, `repeated_crossed_root_kind_is_checked_for_each_status_operation`, `claim_rejects_substituted_search_status_on_grant_and_denial` | Omit the final grant, kind agreement or deciding status binding, **here**. |
| F62 to F64 (kernel) | Observe both roots, crossing and rights before the target. | `both_locations_precede_roots_and_replacements_are_requalified`, `crossed_model_lists_reads_and_keeps_links`, `crossing_rights_and_text_refuse_before_the_target` | Accept a foreign server identity or ignore mount-text planning rights, **kernel pending**. |
| F65, F66 and F68 (kernel) | Replay live entrances and qualify independent links through depth 32. | `crossed_entrances_keep_linux_parents`, `full_holders_replay_thirty_two_edges_and_refuse_the_next`, `checked_refusals_and_call_failures_settle_their_own_links` | Merge entrances, reject depth 32 or omit the claim drain, **kernel pending**. |
| F67, F69 and F70 (kernel) | Observe connection retirement, independent handles, failed writes and the end of a stale handle. | `checked_refusals_and_call_failures_settle_their_own_links`, `crossed_handles_replay_and_release_independently`, `an_uncertain_crossed_open_write_ends_the_mount`, `a_reached_incarnation_difference_finishes_only_its_handle` | Keep a malformed location link, trust a removed edge, accept a short write or revive a finished handle, **kernel pending**. |
| F71 (kernel) | Enter and leave ordinary and crossed directories. Refuse entry or a fresh relative lookup after the relevant grant is withdrawn. | `crossed_entrances_keep_linux_parents`, `crossing_rights_and_text_refuse_before_the_target`, `listings_keep_kernel_order` | Refuse search, reuse a prior lookup grant or substitute the holder's grant, **kernel pending**. |

## Pending observations

Each item below is pending for the next real-server run.

- All recordings. Confirm the non-loopback bind and the two allowed destinations.
- All recordings. Record both clocks, the sending mark, the independent cut, exit, detach and silence at the applicable bounds.
- Files. Verify the fixture sizes and digests and whether the largest sparse file can be made.
- Files. Check the listing and the largest file's type, size and mode.
- Files. Verify the 65,536-octet file, the tail and the whole-file digest.
- Files. Record the request and reply for 262,144 octets at offset 2,146,959,360.
- Direct reads. Check bytes and exact spans against the kernel READ boundaries, including unaligned and clipped requests.
- Direct reads. Check the one-octet OPEN and empty READ proofs, including the discarded first byte of the nonempty file and a count of zero on the empty file.
- ACKs. Check for client waits of 50 ms or more at both fetch sizes and whether the whole file takes less than 26.3 seconds.
- Crossing. Verify qualification order, stable location values, mount text and the advertised rights.
- Crossing. Check the first listing, the second root's mode and the refusal of readlink on the crossing.
- Crossing. Check holder lookup and read rights independently, and confirm no mount-text call when lookup is denied.
- Crossing. Check the denied target directory and whether a process can change into the crossed directory.
- Crossing. Check names and digest before and after the pause, and observe traffic during it.
- Cutoff. Check the file after about 50 idle seconds and through repeated reads up to the mark.
- Cutoff. Record the first refused read, the cutoff verdict, self-exit and the last outgoing packet.
- Comparison. Verify both clients' outputs and the test fixtures for each command.
- Comparison. Check cold traffic, the standard client's shutdown and silence before the mount starts.
- Comparison. Record cold, warm and lab times, calls, packets and octets for each command, including stopped trials.

Watcher spawn failure still rests on inspection. Suspension of the mount
itself across the cut and power-down remain unrecorded. Ordinary mount point
refusal on real servers and longer idle or unanswered calls remain open.
The mount specification records the earlier small file, large file and link
runs. Its section 10.5 accepts model evidence for an ordinary symbolic link
with mount-point text.

## Review and validity

| Venue | Result |
|---|---|
| Local checks | `cargo xtask check` on macOS Arm64 at the evidence commit: exit 0, 3,753 tests passed, 3 skipped. |
| Linux | Linux Arm64 container at the evidence commit: 1,092 passed, 23 ignored, exit 0 across the seven crates. |
| Linux kernel cases and red runs | @@KERNEL@@ |
| Reviews | @@REVIEW@@ |

The decision on rows 1, 1a and 2 is pending the runs and reviews above.
The earlier page gives the build record and approval requirements. Use the
same build command, resolved toolchain, target and build inputs. Replace
`BUILD_COMMIT` with the commit to build and require exit 0.

~~~sh
git diff --quiet 51fc96de6c58149e223e8c3efc93a1268475deb3 BUILD_COMMIT -- \
  Cargo.toml Cargo.lock rust-toolchain.toml .cargo/config.toml \
  crates/ironafs-rx-lab crates/ironafs-client crates/ironafs-config \
  crates/ironafs-fuse crates/ironafs-net crates/ironafs-os crates/ironafs-proto \
  crates/ironafs-rx crates/ironafs-time crates/ironafs-vfs crates/ironafs-xdr
~~~
