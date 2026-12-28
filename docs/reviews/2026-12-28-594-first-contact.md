<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Start a two-volume mount through a server's first contact (#594)

Class S: this changes when an answer that a callback made doubtful may be asked for again. Refs [#594](https://github.com/ironafs/ironafs/issues/594).

- Base: `main` at `d4bd7ffa368a41e78410d87ebfa8aac7d5389d5a`
- Reviewed commit: `a7ba75b2ddcd619d06194dc748058a847d2eb7f3`
- `codex:gpt-6.2-sol` wrote the change, its tests, the specification text and the consistency notes. `claude-code:claude-opus-5-6`, the controller, resolved the join with #616, corrected and extended the notes and wrote this page. Google wrote none of it, and holds the first seat and the security review.
- **The second seat** is a fresh session of `claude-code:claude-opus-5-6`, under "The second seat" in `docs/workflow.md`. Its family wrote what the line above says. The quota of the independent family left, GLM, was scarce until 2026-12-31. This seat is therefore not listed in `AI-Reviewed-by:`.

## The fault

When a file server meets a client for the first time, it sends two calls of its own before its first answer (`rx.md`, 12.1, SR5; seen in all four answered first contacts). The second one makes every earlier promise void, so the client treats the answer that follows as doubtful. A start with one volume then asks again, once. A start with two volumes used the rule for crossings, which never ask again, and gave up with `Stale`.

It failed closed: nothing doubtful was accepted and nothing was sent where it should not go. It is on `main` since `ce5fb4b0`. The reviewer of the evidence for the next lab run found it, not a test: the model servers of the two-volume tests did not send the two calls.

## What changes

- The first root status of a two-volume start may be asked once more, if a whole and valid answer was made doubtful. The repeat keeps the first deadline and the cancel flag, and the location answers are checked again before it leaves.
- No other call of a two-volume mount repeats: not the second root, not a crossing, not a malformed answer.
- `first-read-only-mount.md`: 5.10 point 2, section 6 and the new row F72.
- The model servers of the kernel tests now send both calls, and the opening PING, as recorded.
- Two gaps in older tests are closed: a refused crossing gives up its held connection, and an expired request is refused before a checked call.

**Changed tests.** No expectation was loosened. The idle test of the kernel suite now waits 1,010 ms before its question, because the client answers one such question per address and second; without the wait the limit alone would keep it silent. It also asks for exactly the two answers of the first contact, where it asked for none before the peers sent these calls.

## Rounds

Both reviewers are uncalibrated on IronAFS for this kind of change.

| Round | What | `gemini:gemini-4-neon-high` | Second seat |
|---|---|---|---|
| 1 | `94d01eb3` | | FAIL 0/1/4, SECURITY PASS |
| 2 | `b0e3eff7` | FAIL 0/1/2, SECURITY PASS | PASS 0/0/1, SECURITY PASS |
| 3 | `7238ccf1` | closed, SECURITY PASS | |
| 4 | the join with #616 and all notes, `a7ba75b2` | FAIL 0/0/2, SECURITY PASS | PASS 0/0/1, SECURITY PASS |
| 5 | the two older sentences | PASS 0/0/0, SECURITY PASS | |

The counts are blocker, major and minor. Nobody found a fault in the program change. Gemini read this change together with the evidence page of the next lab run; its counts here leave out the findings on that page, which has its own record. In round 3 its only finding was on that page.

- **Round 1.** The new first contact had made the idle test of the kernel suite unable to fail (see above). Tests were missing for a malformed first answer and for the sending mark between the two attempts, and three sentences were too wide. All repaired.
- **Round 2.** One note called a copied check a reuse; the check now exists once. The evidence page claimed a test of the cancel flag between the attempts that did not exist; it exists now. The model servers left out the PING and the high bit of the recorded epoch; they send both. Four notes had wrong labels or wording.
- **Round 3** found every point of round 2 closed.
- **Round 4.** The join holds the reviewed change and nothing else. Four sentences that the controller had added to the notes were wrong, and two older ones. All six are corrected.

## Evidence

EXECUTED:

- macOS Arm64: `cargo xtask check` ends with exit 0 (3,755 passed, 3 skipped), on the same tree as the reviewed commit.
- Linux Arm64, in a container without network, at `836dd6c2`, which holds this change and #616 and #613: 1,055 tests passed, none failed, 7 ignored.
- **Kernel tests** in CI at `7238ccf1`, on Ubuntu 24.04 and 26.04, each on x86-64 and Arm64: 48 of 48 on each (run 52301020143). They run again on the pull request.
- **Planted faults:** without the repeat, `two_volume_start_survives_first_contact` fails with `Stale`, and so does the crossing case over real sockets on all four kernel systems. A second repeat, a repeat for the second root, a fresh deadline, a repeat after a malformed answer and an ignored sending mark each fail their named test. The client tests see a lost cancel flag only when all five places that check it are removed, or when the repeat gets another flag: each place alone is covered by the others.

NOT TESTED: real servers. That the location answers are checked again before the repeat rests on reading the code: no test fails without that check, because a later one refuses too.

## Consistency pass

Commit: a7ba75b2ddcd619d06194dc748058a847d2eb7f3

`cargo xtask reuse-report d4bd7ffa368a41e78410d87ebfa8aac7d5389d5a..a7ba75b2ddcd619d06194dc748058a847d2eb7f3`, floor 40, cap 5: 50 definitions, one line for each. Gemini checked the labels and reasons in rounds 2 to 5; the second seat checked all of them after the join.

- [extends] crates/ironafs-client/src/owner/calls.rs:128 - ListingFence	enum	3837..4037 | Moves the existing listing fence to the owner call module. Its FirstRoot variant retains the earlier tickets and selects the existing retry.
- [reuses] crates/ironafs-client/src/owner/calls.rs:264 impl(<,'a,,,D,:,Datagram,>,Owner,<,'a,,,D,>) take	fn	8465..8642 | Calls take_with with Legacy, which preserves the former true argument and the same settling path.
- [extends] crates/ironafs-client/src/owner/calls.rs:270 impl(<,'a,,,D,:,Datagram,>,Owner,<,'a,,,D,>) take_with	fn	8730..10913 | The existing one-shot retry performs the same settlement, validation and requeue. FirstRoot additionally calls the existing crossing_fence before requeueing.
- [reuses] crates/ironafs-client/src/owner/calls.rs:382 impl(<,'a,,,D,:,Datagram,>,Owner,<,'a,,,D,>) fetch	fn	13108..13666 | Calls fetch_with_link with Legacy after the same send-limit drain. `begin` (40) starts a call without waiting for its reply.
- [extends] crates/ironafs-client/src/owner/calls.rs:397 impl(<,'a,,,D,:,Datagram,>,Owner,<,'a,,,D,>) fetch_with_link	fn	13743..14400 | Carries the fence choice through the same begin, turn, settle and poll loop.
- [reuses] crates/ironafs-client/src/owner/calls.rs:605 impl(<,'a,,,D,:,Datagram,>,Owner,<,'a,,,D,>) crossing_fence	fn	20693..20989 | Moves the existing helper and returns its native PublishError. The same fence_ticket and publication_fence calls run in the same order.
- [extends] crates/ironafs-client/src/owner/listing.rs:52 - ReadMode	enum	1797..1904 | The existing Startup mode carries the already defined VolumeSlot. Mount and Standalone keep their meaning.
- [extends] crates/ironafs-client/src/owner/listing.rs:1015 impl(<,'a,,,D,:,Datagram,>,Owner,<,'a,,,D,>) site_reply	fn	35255..36522 | The existing GetAddrs decode match treats both checked fence variants alike. resolve_site supplies Legacy and qualify_crossing supplies Checked. `entry_reply` (43) asks for a location entry by name through the same listing_call, and this one asks for the addresses of a server.
- [extends] crates/ironafs-client/src/owner/listing.rs:1063 impl(<,'a,,,D,:,Datagram,>,Owner,<,'a,,,D,>) listing_call	fn	36858..37949 | Uses the current deadline claim and crossing_fence for both checked variants and passes the same Call through fetch_with_link. `prepare_crossing` (40) prepares a whole crossing and sends through this function.
- [extends] crates/ironafs-client/src/owner/listing.rs:1455 impl(VolumeRead,<,'_,>) status_record_with_extent	fn	51709..54099 | Chooses FirstRoot only in the binding startup phase. FetchStatus decoding, reservation, post-call checks and recording use the existing code. `call_fence` (42) is what it calls for every other status.
- [extends] crates/ironafs-client/src/owner/listing.rs:1624 impl(VolumeRead,<,'_,>) call_fence	fn	57691..57930 | Recognizes both Startup slots while selecting the same checked fence as before. The status call selects the single exception explicitly. `status_record_with_extent` (42) is one of its callers.
- [reuses] crates/ironafs-client/src/owner/listing.rs:1632 impl(VolumeRead,<,'_,>) reserve_ticket	fn	57936..58464 | Both startup slots call reserve_startup_ticket. Crossed reads still use Ledger::reserve and one-volume mount and standalone reads keep the former reserve path.
- [extends] crates/ironafs-client/src/owner/listing/crossing.rs:39 impl(<,D,:,Datagram,>,Owner,<,'_,,,D,>) start_crossing	fn	1195..2891 | Uses the same two qualify_crossing and crossing_root calls in order, switching the Startup slot after the binding root succeeds. `prepare_crossing` (60) qualifies the binding volume for one request and then replays its edges; here both volumes are qualified at start.
- [reuses] crates/ironafs-client/src/owner/listing/crossing.rs:598 impl(<,D,:,Datagram,>,Owner,<,'_,,,D,>) check_crossing	fn	20305..21734 | Propagates the native PublishError from crossing_fence directly where the former adapter unwrapped the same error. `qualify_crossing` (60) makes the location calls that this check follows.
- [reuses] crates/ironafs-client/src/owner/listing/crossing/proof/tests.rs:1199 - checked_call_reports_expiry_before_an_earlier_stale_ticket	fn	44680..45780 | Uses prepared, the real checked listing_call and the deadline construction from claim_deadline_outranks_a_simultaneous_drain_refusal. The new assertion covers expiry against stale tickets at the call boundary. `earlier_tickets_are_checked_before_call_and_fetch_decoding` (60) uses the same set-up with a live deadline.
- [extends] crates/ironafs-client/src/owner/listing/error.rs:112 impl(From,<,PublishError,>,for,ListingError) from	fn	3902..3975 | Matches this module's adjacent Error and DirError conversions. It wraps the error in the existing ListingError::Publish variant. `from` (40) of OpenRefusal converts another pair of types.
- [new] crates/ironafs-client/tests/it/mount.rs:45 - LIMITED_MARK	const	1612..1685 | Names the five-second mark that the idle fixture wrote as a literal, so that the startup timing test can advance to the same instant. The transport tests have a constant of the same value for their own fixture, in another test target. That constant is `MARK` (86).
- [reuses] crates/ironafs-client/tests/it/mount.rs:95 impl(Rig) limited_owner	fn	2935..3351 | Moves the idle fixture’s SendLimit setup into Rig. Its endpoints and mark/end are the same. The caller supplies the existing stop policy. `sample` (48) is a clock test helper and builds no owner.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:37 - queue_start_locations	fn	791..1000 | Extracts the location setup from qualified_start and keeps Rig::location, Rig::queue_location and second_entry.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:43 - qualified_start	fn	1002..1150 | Calls queue_start_locations and queues the same two root replies, preserving the existing scripts.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:50 - two_volume_start_survives_first_contact	fn	1152..1764 | Uses the existing start, callback, Rig::fs and requests_on_wire fixtures to check seven calls and both root identities. `limited_two_volume_start_survives_first_contact` (76) runs the same start under the lab limits and checks the callback answers.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:69 - two_volume_start_refuses_a_break_during_the_repeat	fn	1766..2302 | Uses the same startup and callback fixtures with a second reset on the repeat and counts sent and unread packets. `two_volume_start_refuses_a_reset_during_the_second_root` (86) has its only reset during the second root. Both tests stop at the sixth call.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:87 - two_volume_start_does_not_repeat_a_malformed_crossed_root	fn	2304..2794 | Uses the same queue_start_locations, callback, Rig::fs and call list check as the nearby reset cases. Truncates the first status by four octets and leaves two valid replies queued. `two_volume_start_refuses_a_reset_during_the_second_root` (71) has whole replies.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:103 - limited_two_volume_start_survives_first_contact	fn	2796..3485 | Uses the first-contact startup script with Rig::limited_owner and the existing expected callback answer bytes. Verifies both answers and seven calls. `two_volume_start_survives_first_contact` (76) runs without the lab limits.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:129 impl(Cutoff,for,Stop) stop	fn	3528..3613 | Moves the existing typed cutoff panic from crossings/depth.rs to the parent module for both cutoff tests. `stop` (80) of the transport send-limit tests has the same shape in another test target.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:135 - sending_mark_cuts_off_the_first_root_repeat	fn	3617..4730 | Uses the deadline test’s read and send hooks and the depth test’s typed cutoff. It crosses the sending mark at the first final ACK and checks for five calls and an unread repeat reply. `cancellation_stops_the_first_root_repeat` (62) ends the start by the cancel flag and not by the mark.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:165 - two_volume_start_refuses_a_reset_during_the_second_root	fn	4732..5211 | Uses the existing startup fixture and injects 213 before the second root reply. The neighbouring final-claim test injects after both root replies. `two_volume_start_refuses_a_break_during_the_repeat` (86) has resets during the first root and its repeat. Both tests stop at the sixth call.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:180 - first_root_repeat_keeps_the_startup_deadline	fn	5213..6082 | Uses after_queued_reads, during_next_send and the scripted boot clock to cross the deadline during the repeat hand-off. `two_volume_start_refuses_a_reset_during_the_second_root` (65) ends by a reset and not by time.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:203 - cancellation_stops_the_first_root_repeat	fn	6084..7266 | Uses the startup location and 213 fixtures, the existing two-volume start with a Flag, and the deadline test's after_queued_reads hook. The post-send hook fires after the completion ACK. Checks Interrupted, five calls, the complete send count and two unread replies. `first_root_repeat_keeps_the_startup_deadline` (64) ends by time and not by the cancel flag.
- [reuses] crates/ironafs-client/tests/it/mount/crossings.rs:581 - forgetting_a_refused_crossing_retires_its_file_connection	fn	19160..20315 | Uses the admitted NUL refusal from mount_text_denial_precedes_nul_and_version_precedes_denial, abandons via MountRunner::forget and witnesses the next link through the existing Rig and wire probes. `malformed_address_reply_during_crossing_retires_location_link` (50) looks at the location link and not at the file link.
- [reuses] crates/ironafs-client/tests/it/mount/idle.rs:31 - limited_mount_cannot_use_idle_data_for_the_next_location_call	fn	793..1586 | Uses the moved limit setup with UnexpectedCutoff. The location drain and accepted fresh attributes checks are the same. `limited_mount_discards_matching_idle_file_data_on_the_kept_connection` (67) queues file data on the kept connection instead of a location reply.
- [reuses] crates/ironafs-client/tests/it/mount/idle.rs:50 - limited_mount_discards_matching_idle_file_data_on_the_kept_connection	fn	1588..2653 | Uses the moved limit setup with UnexpectedCutoff. Keeps the file DATA timing and the fresh attributes checks. `limited_mount_cannot_use_idle_data_for_the_next_location_call` (67) queues a location reply instead of file data.
- [reuses] crates/ironafs-client/tests/it/mount/idle.rs:78 - limited_mount_drops_idle_identity_and_counts_a_possible_break	fn	2655..3922 | Uses the moved limit setup with UnexpectedCutoff. Keeps the exact idle inputs, no-answer check and suspect-count assertion. `limited_mount_refuses_a_full_idle_queue_without_sending` (56) fills the queue to its limit; here two packets are dropped and the request goes on.
- [reuses] crates/ironafs-client/tests/it/mount/idle.rs:116 - limited_mount_refuses_a_full_idle_queue_without_sending	fn	3924..4516 | Uses the moved limit setup with UnexpectedCutoff. Still refuses after exactly 1,024 receives with one unread and zero sends. `limited_mount_drops_idle_identity_and_counts_a_possible_break` (56) stays below the queue limit and still sends.
- [extends] crates/ironafs-client/tests/it/script.rs:74 - Packets	struct	1920..2289 | Adds a one-shot post-send effect to the existing scripted datagram state.
- [departure] crates/ironafs-client/tests/it/script.rs:122 impl(Script) after_next_send	fn	3537..3679 | The 107-point during_next_send hook runs before the attempt is recorded. Cancellation must follow the recorded completion ACK, so the test adds a separate post-send hook.
- [extends] crates/ironafs-client/tests/it/script.rs:195 impl(Datagram,for,Script) send	fn	5678..6452 | Keeps the existing send effect, address checks, logging and result accounting. Releases the script borrow before running the new effect so it can inspect the recorded writes. Compared the 113-point Socket::send of owner/tests.rs, which only appends the sent bytes and accepts them, with no hooks, address checks or scripted results.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:34 - FIRST_CONTACT	const	972..1119 | Compared the existing idle question and the listing model's question_header. The synthetic identity has bit 31 set and distinguishes the first-contact connection. A duplicate can match the identity, and the trace assertion rejects it as an extra answer.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:41 - IDLE_QUESTION	const	1120..1208 | Keeps the existing separate connection 8 and inherits the first-contact epoch, service and initial call and serial.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:46 - opening_ping	fn	1210..1728 | Reads the same registered SR3 PING as the listing integration model through the existing fixture decoder. Rebinds the epoch, connection, call and service in place to preserve the recorded serial, flags and body. `frame` (47) of the test support builds frames of other tests and reads no recorded PING.
- [departure] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:60 - FirstContact	enum	1730..1832 | The listing integration Model uses a fixed list of requests and is compiled into another test binary. The loopback peer stages only the opening root reply and delegates dynamic requests to its existing Models.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:67 impl(FirstContact) answer_call	fn	1858..2398 | Extracts this peer's answer predicate from exchange and the trace matcher. Compared the listing integration model's answer_question, which checks the recorded body and tracks its own outstanding question in a separate test binary. Both peer callers now share the same identity, header and length predicate.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:83 impl(FirstContact) exchange	fn	2404..4651 | Delegates to Models::exchange, uses the model packet writer for callback DATA, and keeps the reason-8 ACK encoder. It restores the high-bit epoch after ACK encoding. Compared the integration model's first_questions, ping and answer_question for ordering and uses answer_call to advance each stage.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:144 - Packet	struct	4655..4831 | Records the received datagram length alongside the header so the trace can apply the same answer predicate as exchange. `Packet` (40) of the listing troubles test is a different type of a separate test binary.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:154 impl(Packet) first_contact_answer	fn	4851..5048 | Calls FirstContact::answer_call with the recorded header and datagram length after checking the receiving file port.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:171 impl(Trace) identity_allowance_ready	fn	5229..5721 | Uses Packet::first_contact_answer to find call 1 and BootDeadline::after for the existing one-second allowance plus 10 ms.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:182 impl(Trace) assert_no_callback_answers	fn	5727..6215 | Preserves the peer trace check and requires exactly one properly shaped responder DATA packet for each first-contact call in order on the file socket. The initiator PING response remains outside the responder trace. `assert_no_callback_answers` (40) of Peers is its caller.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:340 impl(Peers) queue_idle	fn	10734..11376 | Keeps the idle question and file socket and uses the model packet writer for the high-bit epoch. It follows fence_before_mark's boot-clock deadline and bounded sleep loop, waiting through the allowance deadline. `assert_no_callback_answers` (82) of Peers shares only the port lookup and the lock.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:359 impl(Peers) assert_no_callback_answers	fn	11382..11572 | Passes the file port to Trace::assert_no_callback_answers under the existing trace lock. `queue_idle` (82) shares only the port lookup and the lock.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:460 - record	fn	15061..17708 | Keeps the receive, trace, silence gates and reply send loop. Records the datagram length and routes the file socket's opening exchange through FirstContact::exchange. `new` (48) of InitReply only stores its three fields and calls nothing.
