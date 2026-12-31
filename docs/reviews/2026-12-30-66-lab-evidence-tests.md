<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Lab mount evidence and tests for idle service (#66): reviews

Class S. This record covers the review of the idle-service lab mount evidence
page, specification clarifications, stale recorded-fault fix, additional unit,
integration and Linux kernel tests, fixture updates, CI workflow lists and
`xtask` workflow pins for #66. No program file changes.

Base is `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (`main`). Final substantive
head is `3588b8316788eee95156abe9b26e46838462fe6f`, tree
`19d836c735e4d84f71bcb315d63ca40da88b4ead` (27 files changed, 2,514 insertions, 204 deletions).

## What it covers

- **Evidence page (`docs/reviews/2026-12-30-66-lab-mount-evidence.md`):**
  renews the closed-lab mount evidence for `ironafs-rx-mount` built from
  `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (ADR 0015 rows 1, 1a and 2;
  `docs/specs/first-read-only-mount.md` §§5.10–5.11). Maps every required case
  (Groups A–I) to its deciding tests, planted faults, revisions and results,
  states build validity and remaining limits, and records the local, container,
  hosted, musl release, F98e/F98f and real ACPI S3 suspend runs.
- **Specification clarifications (`docs/specs/first-read-only-mount.md`):**
  - Section 5.11 ("Each send"): adds that with idle service the second owner
    clock check and the socket layer's clock check are one sample taken by the
    owner's hook inside the checked send, directly before the attempt.
  - Section 5.14 ("What the code lacks"): removes the stale sentence that the
    two-volume crossing has run on models alone, and updates the second
    paragraph to match the implemented mount-table detach checks, absent kernel
    UDP drop counter and host network observer, step-a byte accounting scope,
    and outside F98e/F98f probes.
- **Stale recorded fault (`tests/planted-defects.txt`):** changes line 325's
  `MAX_DATA` fault from `u32::MAX` to `ironafs_vfs::MAX_DATA_BYTES + 1` so the
  planted file compiles and fails its target test.
- **Client, Rx and FUSE tests (`crates/ironafs-client`, `crates/ironafs-rx`,
  `crates/ironafs-fuse`):** adds `idle_service_checks_outgoing_sends` and
  `idle_ack_drain_bounds_socket_attempts_and_octets` (65-ACK / 130-attempt /
  8,450 B drain bounds) in `owner/transport/tests/send_limit.rs`;
  `idle_mixed_replies_fill_the_address_allowance_until_one_boot_second`
  (468 + 3 × 28 = 552 B boundary) in `acceptor_idle.rs`;
  `closing_counts_cut_prefixes_until_admission_is_closed` in
  `owner/transport/tests.rs`; `first_fileserver_data_handoff_has_callback_registration`
  in `owner/tests.rs` and tightened first-contact identity-answer ordering in
  `tests/it/exchange.rs`; `legacy_lookup_stop_samples_deadline_after_transport_close`
  in `owner/listing/tests/prepared.rs` with two `OwnerRefusal` device-reply
  rows (`-116`, `-110`) in `crates/ironafs-fuse/src/driver/direct/tests.rs`
  (`f97c_unclaimed_reply_is_replaced_after_closing`); and test-only
  `HandleRecord`/`NodeRecord` drop witnesses
  (`MountTables::observe_dropped_holds`) for `F97d` in `mount/tests.rs` and
  `mount_tables/tests.rs`.
- **Lab adapter, kernel and fixture tests (`crates/ironafs-rx-lab`):** adds
  `failed_uuid_draw_refuses_owner_before_start` (`mount/adapter/tests.rs`),
  `one_volume_lookup_refusal_is_replaced_at_its_deadline`
  (`mount/adapter/tests/journal.rs`), idle procedure-213 answer checks
  (`mount/tests/kernel/lab.rs`, `peers.rs`), timed startup-failure coverage
  for `EMFILE` on the lifetime pipe, `ENOENT`, `ENXIO`, `ENOTDIR`, child spawn
  failure, occupied port, helper thread limit, descriptor limits (`device.try_clone`
  and `stop::channel`) and location/root refusal (`kernel.rs`, `lab.rs`,
  `lab_shutdown.rs`, `peers.rs`, `tests/fixtures/mount/socket_child.rs`), and
  shared helpers (`remove_witnesses`, `watcher_witnesses`, `reset_question`,
  `same_call`).
- **CI workflows and `xtask` pins (`.github/workflows/ci.yml`,
  `.github/workflows/ci-main.yml`, `crates/xtask/src/workflows/`):** adds
  `lab_shutdown::mount_lab_descriptor_limits_refuse_start_before_service` and
  `lab_shutdown::mount_lab_root_refusal_after_location_fails_and_detaches` to
  both kernel case lists (61 cases total) with unchanged capabilities, rotates
  the SHA-1 workflow pins (`fd419858...`, `574d024b...`, `f5d06d29...`; bases
  `e7b70f29...`, `75a71d19...`), and refuses the never-merged previous
  compatibility-free PR blob (`83fa7cd2...`) in every role.

## Authors and branch history

- **Tests, fixtures, CI workflows and `xtask` pins (`codex:gpt-6.2-sol`):**
  `4dd75188` (initial idle-send, mixed-reply and start-failure tests),
  `d4671e0d` (fix round 1 after Gemini's first read), `6f33dbcb` (shared
  helpers settling four comparison-list findings), `bc8bcab4` (ACK drain,
  Closing, first-contact, F97d drop-witness, UUID, one-volume deadline,
  descriptor-limit and root-refusal tests), `2d00ae0a` (CI case lists and
  `xtask` pins), `913cc84c` (diagnostic and peer-slice fixes after Gemini's
  fourth read), and `bf156d81a881f6d9af0670de04129de057cd2fb7` (callback
  registration at first DATA hand-off and Legacy lookup stop-time deadline
  tests).
- **Evidence page, specification edits and line-325 fix:**
  `2b4dddc8` (`Assisted-by: gemini:gemini-4-neon-high`,
  `Assisted-by: claude-code:claude-opus-5-6` — initial page, §5.14 update and
  `tests/planted-defects.txt` line 325), `4d36b96f`
  (`Assisted-by: gemini:gemini-4-neon-high`,
  `Assisted-by: claude-code:claude-opus-5-6` — case-by-case page rewrite),
  `ff3c22fb` (`Assisted-by: gemini:gemini-4-neon-high` — second-reading page
  corrections and §5.11 sentence), `0054b278`
  (`Assisted-by: gemini:gemini-4-neon-high` — hosted run `52847926242`),
  `8def9bf0835e6e43e6661900f05f545707157ec7`
  (`Assisted-by: gemini:gemini-4-neon-high` — real ACPI S3 suspend run
  `52859771111`, `bf156d81` tests, local faults `392`–`393`, and `G.S25`
  wording), and `d27ff119c576aee33241ada6b901cabeea88e16d`
  (`Assisted-by: gemini:gemini-4-neon-high`,
  `Assisted-by: claude-code:claude-opus-5-6` — 11-of-11 ACPI S3 suspend run
  `52864297961` and fourth-reading wording/citation fixes), and `88dbfb27`,
  `e2cfa7f0` and `3588b831` (`Assisted-by: claude-code:claude-opus-5-6` — three
  wordings, then the readers' verdicts). Claude Opus 5.6 is
  one of the page's writers (having written sentences in `2b4dddc8` and
  `4d36b96f` and the page changes of `d27ff119`), and wrote no line of the
  tests, fixtures, workflows or `xtask`.
- **Merge commits:** `e7b53c3d` (`Assisted-by: none`, merges `0054b278` and
  `913cc84c`) and `d93af6c3` (merges `e7b53c3d` and `bf156d81`).
- **Separate measurement branch (never merged):** the real ACPI S3 suspend
  measurement programs live on branch `measure-66-suspend`, written by
  `gemini:gemini-4-neon-high`, with one kernel option, three of the five
  faults and small runner changes by `claude-code:claude-opus-5-6`. None of
  those files lands in this change.

## Seats and rounds

| Read | Revision | Seat, model, effort and route | Verdict |
| --- | --- | --- | --- |
| Page read 1 (independent seat for the page) | `2b4dddc8` | `codex:gpt-6.2-sol`, `xhigh`, codex CLI, read-only | FAIL 1/8/3, SECURITY FAIL (`ROWS NOT MET`) |
| Page read 1 (extra read) | `2b4dddc8` | `claude-code:claude-opus-5-6`, default effort, read-only | FAIL 0/1/2*, SECURITY PASS* (`ROWS NOT MET`) |
| Tests read 1 (first independent seat & security) | `4dd75188` | `gemini:gemini-4-neon-high`, `high`, read-only | FAIL 1/3/1, SECURITY FAIL* |
| Tests read 2 (fix verification) | `d4671e0d` | `gemini:gemini-4-neon-high`, `high`, read-only | PASS 0/0/0*, SECURITY PASS* |
| Tests read 3 (reuse-fix verification) | `6f33dbcb` | `gemini:gemini-4-neon-high`, `high`, read-only | PASS 0/0/0*, SECURITY PASS* |
| Page read 2 (independent seat for the page) | `4d36b96f` | `codex:gpt-6.2-sol`, `xhigh`, codex CLI, read-only | FAIL 0/7/4, SECURITY FAIL (`ROWS NOT MET`); rulings (a) and (b) confirmed |
| Page read 2 (extra) & tests/list read (second seat & security for tests) | `4d36b96f` (tests `2b4dddc8..6f33dbcb`) | `claude-code:claude-opus-5-6`, default effort, read-only | Page PASS 0/0/4*, SECURITY PASS* (`ROWS MET`); tests PASS 0/0/0*, SECURITY PASS*; 69-row comparison list PASS 0/0/21* (21 corrected); rulings (a) and (b) confirmed |
| Tests & CI read 4 (`6f33dbcb..2d00ae0a`) | `2d00ae0a` | `gemini:gemini-4-neon-high`, `high`, read-only | PASS 0/0/3*, SECURITY PASS* |
| Tests read 5 (`2d00ae0a..913cc84c`) | `913cc84c` | `gemini:gemini-4-neon-high`, `high`, read-only | PASS 0/0/0*, SECURITY PASS* |
| Page read 3 (independent seat for the page) | `e7b53c3d` | `codex:gpt-6.2-sol`, `xhigh`, codex CLI, read-only | FAIL 0/3/1, SECURITY FAIL (`ROWS NOT MET`; refuted suspend limit) |
| Page read 3 (extra) & tests/list read (second seat & security for tests) | `e7b53c3d` (tests `6f33dbcb..913cc84c`) | `claude-code:claude-opus-5-6`, default effort, read-only | Page PASS 0/0/1*, SECURITY PASS* (`ROWS MET`; agreed suspend limit, minor on stated reason); tests CODE PASS 0/0/0*, SECURITY PASS*; 79-row comparison list PASS 0/0/11* (11 corrected) |
| Tests read 6 (whole test change `4fdb5bb9..bf156d81` outside `docs/`) | `bf156d81` | `gemini:gemini-4-neon-high`, `high`, read-only | PASS 0/0/0*, SECURITY PASS* |
| Page read 4 (independent seat for the page) | `8def9bf0` | `codex:gpt-6.2-sol`, `xhigh`, codex CLI, read-only | FAIL 0/1/3, SECURITY FAIL (`ROWS NOT MET`; all four `e7b53c3d` findings closed) |
| Page read 4 (extra) & final tests/list read (second seat, security & 111-row list verifier for tests) | `8def9bf0` (tests `913cc84c..bf156d81`, completing whole test change since `4fdb5bb9`) | `claude-code:claude-opus-5-6`, default effort, read-only | Page PASS 0/0/2*, SECURITY PASS* (`ROWS MET`); tests CODE PASS 0/0/0*, SECURITY PASS* (whole test change); 111-row comparison list PASS 0/0/0* (final; no test or list row changed after `8def9bf0`) |
| Page read 5 (independent seat for the page: delta `8def9bf0..d27ff119` and whole page) | `d27ff119` | `codex:gpt-6.2-sol`, `xhigh`, codex CLI, read-only | FAIL 0/0/2, SECURITY PASS (`ROWS MET`; all findings of `8def9bf0` closed but the wake wording) |
| Wording check | `88dbfb27` | `codex:gpt-6.2-sol`, `xhigh`, codex CLI, read-only | FAIL 0/0/1, SECURITY PASS (`ROWS MET`) |
| Final check, whole page | `e2cfa7f0` | `codex:gpt-6.2-sol`, `xhigh`, codex CLI, read-only | PASS 0/0/0, SECURITY PASS (`ROWS MET`) |

Counts are blockers, majors and minors. `*` means uncalibrated on IronAFS
(`gemini-4-neon-high` is calibrated for ordinary class S code reviews with
repository access, not for security reviews, fix verifications or the
consistency pass; `claude-opus-5-6` was pinned on 2026-12-22 without
calibration). Quota headroom was not recorded for these reads. No reading
found a fault in the program.

**Seat eligibility, fallbacks and differences from `docs/workflow.md` §2.**
Because the combined PR holds retained writing from three families — tests,
fixtures, CI workflows and `xtask` pins by `codex:gpt-6.2-sol`; the evidence
page and spec text by `gemini:gemini-4-neon-high` and
`claude-code:claude-opus-5-6` (`2b4dddc8`, `4d36b96f`, `d27ff119`) — no single
one of the three families is independent of the whole PR, so seat independence
was applied per part (GPT wrote no word of the page and stays its independent
seat; Gemini and Claude wrote no line of the tests, fixtures, CI workflows or
`xtask`). Every place where these seats differ from `docs/workflow.md` §2
("Seats by class", "The second seat", "Security review", "Model routing" and
"Precedence") and §3 step 5:

1. **Per-part independence across a combined PR:** `docs/workflow.md` §2
   excludes any family that wrote retained text in the change. Here, OpenAI
   wrote no word of the evidence page (holding the independent page seat) while
   Google and Anthropic wrote none of the tests, fixtures, CI or `xtask`
   (holding the test review and consistency-pass seats).
2. **GPT security-verdict pin on the page:** `docs/workflow.md` §2's **Strongest**
   row pins `gpt-6.3-astra` at `xhigh` (codex CLI) for GPT security reviews,
   while `gpt-6.2-sol` at `xhigh` is the ordinary Class S review pin. Using
   `gpt-6.2-sol` at `xhigh` (codex CLI) for the page's required seat including
   its `SECURITY` verdict departs from the strongest-row pin (and Precedence).
3. **Claude security-verdict pin:** `docs/workflow.md` §2 pins Mythos 5.2
   (`claude-mythos-5-2`) for every Claude security review (**Strongest** row).
   Using `claude-opus-5-6` for the second security read (and on its extra page
   reads) departs from that pin; `gemini:gemini-4-neon-high` (the Gemini
   strongest-row pin, uncalibrated on IronAFS for security) holds the required
   independent security seat for the tests.
4. **Consistency-pass seats (fallback under §2 "The second seat" and
   departure under §3 step 5):** `docs/workflow.md` §2's consistency-pass row
   pins `gemini-4-neon-high` and `claude-opus-5-6`, and both match those model
   pins and wrote no Rust definition in the diff. However, §3 step 5 excludes
   the controller's family (Claude) from both consistency-pass seats in Class S
   except as a **fallback verifier under §2 "The second seat"** when no other
   independent family can verify at its pin without using scarce quota: here,
   GLM — the only family without authorship in this PR — had nearly used up its
   quota (91% on 2026-12-29). Additionally, both Gemini and Claude wrote
   retained documentation lines elsewhere in the PR (per-part authorship split),
   and the final list was finished after the review rounds rather than before
   the first seat.
5. **Claude on the evidence page:** Because Claude Opus 5.6 is one of the
   page's writers (`2b4dddc8`, `4d36b96f`, `d27ff119`, plus parts of the
   never-merged `measure-66-suspend` branch), its page reads are extra reads
   rather than required independent page seats; its `AI-Reviewed-by:` credit
   comes from its independent second-seat review of the tests, fixtures, CI
   and `xtask` (`8def9bf0`, final for tests and list).

## Findings and fix evidence

### Page read 1 (`2b4dddc8`) — GPT-6.2 Sol and Claude Opus 5.6

| Read and finding | Origin | Kind | Disposition and evidence |
| --- | --- | --- | --- |
| GPT read 1, blocker 1: F61 external cut was listed only under "Owed by the run" with no pre-run qualification record, suspend-across-end result or failing late-cut control. | Pre-existing (`2b4dddc8`) | Contract (evidence) | Settled by maintainer-session ruling (a) and `4d36b96f`: cited the tracked 2026-12-27 recordings (`mount-sender-1`, `mount-queued-1`, `mount-suspended-2`, red run `mount-late-1`) in `2026-12-28-591-lab-mount-evidence.md` with the per-run arming/check condition. Confirmed by both GPT and Claude at `4d36b96f`. |
| GPT read 1, major 2: Target kernel and `x86_64-unknown-linux-musl` release binary lacked a qualification record (only glibc kernel lanes had run; §5.11 point 2 direct-I/O mappings unsettled). | Pre-existing (`2b4dddc8`) | Contract / missing mechanism (evidence) | Split: mapping settlement settled by maintainer-session ruling (b) (not a condition of an isolated synthetic run; ordinary use stays barred; confirmed by GPT and Claude at `4d36b96f`). Musl release kernel run executed in hosted runs `52832064111` and `52847926242` (61/61 on 24.04, 60/60 on 26.04) and recorded in `4d36b96f` and `0054b278`. |
| GPT read 1, major 3: P40 and P48 overclaimed the full send contract (missing idle-mode outgoing send matrix, per-attempt ACK/repeat checks and outgoing ACK queue/drain bounds). | Pre-existing (`2b4dddc8`) | Contract / missing mechanism (evidence & test) | Closed across `4dd75188`/`4d36b96f` (`idle_service_checks_outgoing_sends`, local `301`–`307`, `359`–`360`, `371`, `373`), `ff3c22fb` (§5.11 clarification), and `bc8bcab4` (`idle_ack_drain_bounds_socket_attempts_and_octets`, local `381`–`382`). Verified closed by GPT at `e7b53c3d`. |
| GPT read 1, major 4: P12–P13 and P21–P22 omitted full-socket no-retry, watermark, mixed 552 B per-address quota, eligible idle procedure-213 reply and connection retirement between preparation and send. | Pre-existing (`2b4dddc8`) | Missing mechanism (evidence & test) | Closed across `4dd75188`/`4d36b96f` (`idle_mixed_replies_fill_the_address_allowance_until_one_boot_second`, idle 213 kernel probe, local `330`–`338`, `357`–`358`, `364`, `372`, hosted `idle-reset-reply-wrong-status`), `ff3c22fb` and `bc8bcab4` (local `383`). Verified closed by GPT at `e7b53c3d`. |
| GPT read 1, major 5: Counter and claim evidence did not close both `callbacks.md` tables (missing incarnation plants on both mount paths, final-drain break/loss/flood/harmless plants, Q28 attribution). | Pre-existing (`2b4dddc8`) | Contract / missing mechanism (evidence) | Closed in `4d36b96f` (Group C and Group E case-by-case tables with local `318`–`329`, `351`–`356`, `361`–`363` all caught; verified by GPT and Claude at `4d36b96f`). |
| GPT read 1, major 6: P01–P09 proved narrower admission and Closing properties than claimed (registration before first DATA, permission on both server kinds, purge and ticket fencing before reopening). | Pre-existing (`2b4dddc8`) | Contract / missing mechanism (evidence & test) | Closed across `4d36b96f` (Group H), `ff3c22fb` (split `H.1a`/`H.3a`/`H.3b`), `bc8bcab4` (`exchange.rs`, `closing_counts_cut_prefixes_until_admission_is_closed`, local `385`–`387`), and `bf156d81` (`first_fileserver_data_handoff_has_callback_registration`, local `392`). Verified closed by GPT at `8def9bf0`. |
| GPT read 1, major 7: Reachable startup failures on the timed path lacked planted kernel/unit coverage (device open, notices, missing/file target, child spawn, UDP bind, device dup, stop channel, helper spawn, UUID draw, peer refusal). | Pre-existing (`2b4dddc8`) | Missing mechanism (evidence & test) | Closed across `4dd75188` (`G.S02`, `G.S05`, `G.S08`, `G.S10`, `G.S12`, `G.S19`, `G.S22`, `G.S25` location refusal), `bc8bcab4` (`G.S21b`, `G.S21c`, `G.S24` UUID draw `local 384`, `G.S25` root refusal), hosted runs `52837623051`/`52847926242` (`401`–`403`, `S02`–`S25`, `V-*`), and `0054b278`. Verified closed by GPT at `e7b53c3d`. |
| GPT read 1, major 8: Exit and final-reply matrix conflated `SendLimit` cutoff with orderly terminal stops, relied on injected `DirectEnded` in P50, and excluded reachable one-volume refusal deadline checks. | Pre-existing (`2b4dddc8`) | Contract / missing mechanism (evidence & test) | Closed across `4d36b96f` (Group F, `B.F97c`–`B.F97f`, local `313`–`317`, `339`–`342`), `bc8bcab4` (`one_volume_lookup_refusal_is_replaced_at_its_deadline`, local `391`), and `bf156d81` (`legacy_lookup_stop_samples_deadline_after_transport_close`, two `OwnerRefusal` rows in `f97c_unclaimed_reply_is_replaced_after_closing`, local `393`). Verified closed by GPT at `8def9bf0`. |
| GPT read 1, major 9: F59/F60/F98 evidence lacked the F98a finite-model record, passing F60 exit and peer timestamps, and explicit F59 suspend coverage. | Pre-existing (`2b4dddc8`) | Missing mechanism (evidence) | F98a finite model (32/32, `#555`) and passing F60 timestamps added in `4d36b96f` (updated to `52847926242` in `0054b278`); real ACPI S3 suspend while serving measured in `52859771111` (`8def9bf0`) and expanded to 11 of 11 cases (5 faults caught) in `52864297961` (`75cfb46a`, recorded in `d27ff119`). |
| GPT read 1, minor 10: `60779582..4fdb5bb9` delta omitted the mount-cases review record alongside `xtask`. | Pre-existing (`2b4dddc8`) | Consistency (docs) | Fixed in `4d36b96f` (cites `2026-12-30-66-lab-mount-cases.md`). Verified by GPT at `4d36b96f`. |
| GPT read 1, minor 11: P26 misattributed local plant 56 (`StopWatch` byte charge) instead of keeping it under P63 (`I.10`). | Pre-existing (`2b4dddc8`) | Consistency (docs) | Fixed in `4d36b96f` (plant 56 under `I.10` only; `109`–`113` under `I.3`). Verified by GPT at `4d36b96f`. |
| GPT read 1, minor 12: P69 overstated polled liveness without noting the 250 ms final observation gap. | Pre-existing (`2b4dddc8`) | Consistency (docs) | Fixed in `4d36b96f` (`I.11` states polled liveness and `250 ms` bound). Verified by GPT at `4d36b96f`. |
| Claude read 1, major 1: Page did not map both `callbacks.md` tables, A33 idle reply cases or send/quota limits required by ADR 0015; seven rows overstated their plant. | Pre-existing (`2b4dddc8`) | Contract (evidence) | Fixed in `4d36b96f` (Groups A–I with local `301`–`343`, `351`–`364` all caught, including the three cases Claude flagged as unplanted). Verified closed by Claude at `4d36b96f`. |
| Claude read 1, minor 2: P54 still reported "90 of 91" recorded guards without naming the relied-upon guard sections. | Pre-existing (`2b4dddc8`) | Consistency (docs) | Fixed in `4d36b96f` (`I.9` reports 91 of 91 and names every guard section). Verified closed by Claude at `4d36b96f`. |
| Claude read 1, minor 3: P62 called ingress count exhaustion "not a condition of the run" even though the lab mount can meet it. | Pre-existing (`2b4dddc8`) | Contract (docs) | Fixed in `4d36b96f` (moved to `F.3` with local `340`; `I.12` points to `F.3`). Verified closed by Claude at `4d36b96f`. |

### Tests read 1 (`4dd75188`) and reuse pass — Gemini 4 Neon

| Read and finding | Origin | Kind | Disposition and evidence |
| --- | --- | --- | --- |
| Gemini tests read 1 (`4dd75188`), blocker 1: `observe_failed_start` for `lab-helper-limit` (`G.S22`) spawned `/usr/bin/cat` as UID 12345 as soon as `is_mounted` became true, stealing one of UID 12345's 3 `RLIMIT_NPROC` slots while `socket_child` was still in `start_timed_child` (also reproduced as a control failure in hosted run `52831712085`). | Pre-existing (`4dd75188`) | Correctness (test race) | Fixed in `d4671e0d`: deferred client probe until after the timed parent exits and is reaped. Verified by Gemini read 2 (`PASS 0/0/0*`), Claude at `4d36b96f`, and hosted runs `52834819806`–`52847926242`. |
| Gemini tests read 1 (`4dd75188`), major 2: In `check_lab_blocked_first_data_uses_a_fresh_checked_attempt(true)` (`A.F57.11`), advancing 1 s expired empty-receive evidence so `OnSample::at(&site, 3)` tripped inside `mount_turn`'s refresh before `send()`/`check_lab_send()` ran. | Pre-existing (`4dd75188`) | Correctness / contract (test) | Fixed in `d4671e0d`: refreshed empty-receive evidence before installing `OnSample`, asserted ready state, 3 samples, 1 prior attempt and 0 socket refusals. Local plant `373` passed old test (0), failed repaired test (100 at `send_limit.rs:493`), passed restored (0). Verified by Gemini read 2 (`PASS 0/0/0*`). |
| Gemini tests read 1 (`4dd75188`), major 3: `mount_lab_start_failures_serve_nothing` ran after `assert_watcher_failures` without clearing `watcher-tasks`/`watcher-status` or checking `watcher-status`'s `Pid:` against `child-pid`. | Pre-existing (`4dd75188`) | Correctness (test hygiene) | Fixed in `d4671e0d`: cleared both watcher files before `lab-helper-limit` and asserted `watcher_pid(&status) == Some(pid)`. Verified by Gemini read 2 (`PASS 0/0/0*`). |
| Gemini tests read 1 (`4dd75188`), major 4: `mount_lab_start_failures_serve_nothing` and `observe_failed_start` lacked `catch_unwind` + `fixture.cleanup`, a `Drop` guard for `/usr/bin/setpriv` bind-mounts, per-row timeouts, and parent-status checks before blocking on the probe. | Pre-existing (`4dd75188`) | Correctness (test cleanup & timing) | Fixed in `d4671e0d`: added `FixtureBind` `Drop` guard, `catch_unwind` + `fixture.cleanup`, per-row timeouts (10 s pre-mount, 30 s mount rows, 10 s probe), and parent output reporting on probe timeout. Verified by Gemini read 2 (`PASS 0/0/0*`). |
| Gemini tests read 1 (`4dd75188`), minor 5: `with_mount_refuses_a_failed_device_open_before_notice` (`G.S08`) called `with_mount` in-process without capturing stderr, so it could not catch an emitted `"not authenticated"` warning. | Pre-existing (`4dd75188`) | Contract (test) | Fixed in `d4671e0d`: replaced with private-namespace Unix-socket bind over `/dev/fuse` running `mount-lab` via `FixtureBind`, asserting `ENXIO` and neither notice on stderr. Hosted plant `S08-notice-on-open-failure` caught in runs `52834819806`–`52847926242`. Verified by Gemini read 2 (`PASS 0/0/0*`). |
| Comparison list (`2b4dddc8..d4671e0d`), 4 reuse findings: `clear_watcher_witnesses` repeated `cutoff.rs::remove_witnesses`; `assert_helper_failed` repeated `assert_watcher_failures`'s witness checks; `peers.rs::reset_question` repeated `adapter/tests.rs::claim_break_packet`; `Packet::idle_reset` repeated `callback_trace.rs::same_call`. | Pre-existing (`4dd75188`) / fix round 1 (`d4671e0d`) | Consistency / reuse (test) | Fixed in `6f33dbcb` (17 net Rust lines removed): shared `remove_witnesses`, `watcher_witnesses`, `reset_question` and `same_call`. Verified by Gemini read 3 (`PASS 0/0/0*, SECURITY PASS*`), Claude at `4d36b96f` (`CODE PASS 0/0/0*`), and hosted run `52837623051` (42/42). |

### Page read 2 (`4d36b96f`) — GPT-6.2 Sol and Claude Opus 5.6

| Read and finding | Origin | Kind | Disposition and evidence |
| --- | --- | --- | --- |
| GPT read 2, major 1: Send matrix overclaimed two checks — `A.F57.7` said the owner checked an idle answer again before `send_checked` (in code the hook inside `send_checked` is one sample), and `A.F57.10` had no test at the 65-ACK / 130-attempt / 8,450 B drain boundary. | Pre-existing (`2b4dddc8` / `4d36b96f`) | Contract / missing mechanism (spec, evidence & test) | Fixed in `ff3c22fb` (clarified §5.11 "Each send" and `A.F57.7`), `bc8bcab4` (`idle_ack_drain_bounds_socket_attempts_and_octets`, local `381`–`382` caught on 65-ACK and 130-attempt boundaries), and `0054b278`. Verified closed by GPT at `e7b53c3d`. |
| GPT read 2, major 2: `D.A33.2`–`.3` conflated queued and prepared replies and credited `local 330` to transitions unreachable between synchronous `prepare` and `send_once`. | Pre-existing (`4d36b96f`) | Contract (evidence & test) | Fixed in `ff3c22fb` (split `D.A33.3a` queued vs `D.A33.3b` prepared and explained synchronous execution), `bc8bcab4` (`local 383` on `Acceptor::refuse_prepared` caught by `refused_preparation_leaves_identity_watermark_serial_and_quota_uncommitted`), and `0054b278`. Verified closed by GPT at `e7b53c3d`. |
| GPT read 2, major 3: Hosted plant `S02-notice-before-pipe` failed at an earlier validation assertion (`lab.rs:58`) before reaching the `EMFILE` lifetime-pipe case (`lab.rs:76`). | Introduced by tests round 1 (`4dd75188`) | Correctness (plant) | Fixed: scoped `S02-notice-before-pipe` to `io::pipe()`'s error path only; caught at `24: unexpected lab startup notice: using real servers` in hosted runs `52844233055` and `52847926242`, recorded in `0054b278`. Verified closed by GPT at `e7b53c3d`. |
| GPT read 2, major 4: Reachable startup branches borrowed evidence (`G.S22` for `device.try_clone`/`stop::channel`, `G.S24` citing `ironafs-crypto` instead of `SystemRandom`/UUID draw, `G.S25` testing location refusal but not root-call refusal). | Pre-existing (`2b4dddc8` / `4d36b96f`) | Missing mechanism (test & evidence) | Fixed in `bc8bcab4` + `2d00ae0a` (`mount_lab_descriptor_limits_refuse_start_before_service`, `mount_lab_root_refusal_after_location_fails_and_detaches`, `failed_uuid_draw_refuses_owner_before_start`), local `384` and hosted `V-device-dup-failure-as-success`, `V-stop-channel-failure-as-success`, `V-root-refusal-as-success` caught in `52844233055` and `52847926242`, recorded in `0054b278`. Verified closed by GPT at `e7b53c3d`. |
| GPT read 2, major 5: `H.1a` / `H.5` lacked faults for callback registration before first fileserver hand-off and for Closing purge and cut-prefix counting; ADR 0015 point 1 and point 3 were combined. | Pre-existing (`4d36b96f`) | Contract / missing mechanism (test & evidence) | Partly closed in `ff3c22fb` (separated `H.1a` point 1 from `H.3a`/`H.3b` point 3) and `bc8bcab4` (`closing_counts_cut_prefixes_until_admission_is_closed`, local `385`–`387`); remaining `H.3b` hand-off boundary closed in `bf156d81` (verified closed by GPT at `8def9bf0`). |
| GPT read 2, major 6: `B.F97d` had no witness that runner drop released table holds, and `I.12` had no planted test of the one-volume refusal result on both sides of its deadline. | Pre-existing (`4d36b96f`) | Missing mechanism (test & evidence) | `B.F97d` and `I.12` publication deadline closed in `bc8bcab4` (`MountTables::observe_dropped_holds` with local `388`–`390`; `one_volume_lookup_refusal_is_replaced_at_its_deadline` with local `391`); remaining `I.12` Legacy stop-time sample closed in `bf156d81` (verified closed by GPT at `8def9bf0`). |
| GPT read 2, major 7: F59 suspend outcomes on each side of run end were not demonstrated on a serving mount. | Pre-existing (`2b4dddc8` / `4d36b96f`) | Contract (evidence) | Moved to a recorded limit in `0054b278`, which GPT refuted at `e7b53c3d`; measured in real ACPI S3 runs `52859771111` (`8def9bf0`) and `52864297961` (`d27ff119`, 11 of 11 cases, 5 faults caught). |
| GPT read 2, minor 8: Several `tests/planted-defects.txt` line numbers on the page were stale. | Pre-existing (`4d36b96f`) | Consistency (docs) | Fixed in `ff3c22fb` (corrected all 14 cited line ranges). Verified closed by GPT at `e7b53c3d`. |
| GPT read 2, minor 9: `G.E01` swapped helper exit codes 124 and 125. | Pre-existing (`4d36b96f`) | Correctness (docs) | Fixed in `ff3c22fb` (`124` armed expiry, `125` gone helper or abandoned owner). Verified closed by GPT at `e7b53c3d`. |
| GPT read 2, minor 10 and Claude read 2, minor 4: Section 6 validity command checks whole crate directories and therefore exits 1 at HEAD because test files changed. | Pre-existing (`4d36b96f`) | Consistency (docs) | Fixed in `ff3c22fb` (pinned to `4fdb5bb9` itself and explained the stricter-than-needed refusal). Verified closed by GPT and Claude at `e7b53c3d`. |
| GPT read 2, minor 11: `E.Q28.2`–`.7` wording conflated model behaviour with checker attribution and understated unreported loss on the lab mount. | Pre-existing (`4d36b96f`) | Contract (docs) | Fixed in `ff3c22fb`. Verified closed by GPT at `e7b53c3d`. |
| Claude read 2, minor 1: `G.S22` misattributed `device.try_clone()?` and `stop::channel()?` to the helper-exit path instead of `serve_lab`'s `Err` path (`G.S19`). | Pre-existing (`4d36b96f`) | Correctness (docs) | Moved to `G.S19` in `ff3c22fb`, then given dedicated rows `G.S21b` and `G.S21c` in `0054b278`. Verified closed by Claude at `e7b53c3d`. |
| Claude read 2, minor 2: Page history paragraph credited the line-325 `tests/planted-defects.txt` fix to `4dd75188`–`6f33dbcb` instead of `2b4dddc8`. | Pre-existing (`4d36b96f`) | Consistency (docs) | Fixed in `ff3c22fb`. Verified closed by Claude at `e7b53c3d`. |
| Claude read 2, minor 3: Group G line numbers in `timed.rs` and `mount.rs` were off by 1 to 9 lines. | Pre-existing (`4d36b96f`) | Consistency (docs) | Fixed in `ff3c22fb`. Verified closed by Claude at `e7b53c3d`. |
| Claude read 2, comparison list: 21 of 69 rows at `4d36b96f` needed corrections (11 `[new]` -> `[extends]` labels, 11 stale line numbers, one row carrying both; no missed reuse). | Introduced by list draft (`4d36b96f`) | Consistency (record) | Taken into the list; later superseded by the 79-row and final 111-row lists (`PASS 0/0/0*` at `8def9bf0`). |

### Tests & CI read 4 (`2d00ae0a`) — Gemini 4 Neon

| Read and finding | Origin | Kind | Disposition and evidence |
| --- | --- | --- | --- |
| Gemini tests read 4 (`2d00ae0a`), minor 1: `mount_lab_descriptor_limits_refuse_start_before_service` unwrapped reading and splitting `fd-limit` without printing captured parent `status` and `stderr` if startup failed before writing `fd-limit` (`lab_shutdown.rs:269-270`). | Introduced by fix round 4 (`bc8bcab4`) | Consistency (test diagnostics) | Fixed in `913cc84c`: `fd-limit` read prints action, witness name, read error, status and stderr. Verified by Gemini read 5 (`PASS 0/0/0*, SECURITY PASS*`) and hosted run `52847926242`. |
| Gemini tests read 4 (`2d00ae0a`), minor 2: `mount_lab_root_refusal_after_location_fails_and_detaches` called `peers.assert_startup_refusal_exchange(Server::File)` before inspecting `output.status` and `output.stderr` (`lab_shutdown.rs:305`). | Introduced by fix round 4 (`bc8bcab4`) | Consistency (test diagnostics) | Fixed in `913cc84c`: checks captured status (`root refusal must fail the run`) and setup diagnostic with stderr before checking the peer exchange. Verified by Gemini read 5 (`PASS 0/0/0*`) and hosted run `52847926242`. |
| Gemini tests read 4 (`2d00ae0a`), minor 3: `peers.rs:690-692` sliced `&bytes[HEADER_SIZE..HEADER_SIZE + 4]` on the full receive buffer instead of `&bytes[..len]` and asserted opcode 132 inside the background peer thread (risking stale buffer bytes and a 10 s `fence()` timeout hiding the panic). | Introduced by fix round 4 (`bc8bcab4`) | Correctness (test slicing & diagnostics) | Fixed in `913cc84c`: records `Option<[u8; 4]>` from `&bytes[..len]` in `Trace` and checks opcode 132 on the test thread after the peer fence. Verified by Gemini read 5 (`PASS 0/0/0*`) and hosted run `52847926242`. |

### Page read 3 (`e7b53c3d`) — GPT-6.2 Sol and Claude Opus 5.6

At `e7b53c3d`, the two readers disagreed on the suspended-serving-mount limit:
GPT-6.2 Sol refuted the limit (major 1), while Claude Opus 5.6 accepted it for
an isolated run with a minor on its stated reason (minor 1). No judgement seat
was needed because the real ACPI S3 suspend measurement removed the limit.

| Read and finding | Origin | Kind | Disposition and evidence |
| --- | --- | --- | --- |
| GPT read 3 (`e7b53c3d`), major 1 and Claude read 3 (`e7b53c3d`), minor 1: F59 real suspend while serving was never measured (GPT refuted the recorded limit; Claude accepted it as a limit of an isolated run but noted `ProcessLimit<SystemClock>` excludes only a scripted clock step, not a real VM suspend). | Pre-existing (`2b4dddc8` / `4d36b96f` / `0054b278`) | Contract (evidence) | Measured with real ACPI S3 sleep (`rtcwake -m mem`) in a disposable KVM guest (Ubuntu 24.04, kernel `6.8.0-155-generic`, x86-64, unchanged `x86_64-unknown-linux-musl` release binary from `913cc84c`) on never-merged branch `measure-66-suspend`: initial 8-of-8 run `52859771111` (`8def9bf0`, closing Claude minor 1 and the "not measured" half of GPT major 1), then 11-of-11 run `52864297961` at `75cfb46af081b727e2e57bed6eb3fb796f3662fd` (5 of 5 faults caught, recorded in `d27ff119`). With a held client command, kernel `6.8.0-155-generic` refuses sleep after a ~20 s freeze, so a freeze across the mark was measured instead. |
| GPT read 3 (`e7b53c3d`), major 2: `H.3b` (`exchange.rs:19`) inspected writes after two turns, so fault `385` would still pass if callback registration moved to just after the first DATA hand-off. | Incomplete repair in fix round 4 (`bc8bcab4`) | Missing mechanism (test) | Fixed in `bf156d81` (`crates/ironafs-client/src/owner/tests.rs`: `first_fileserver_data_handoff_has_callback_registration`, unwinding inside `Script::after_next_send` at the accepted first DATA hand-off to assert open admission and registered peer/generation) and local fault `392` (moving `Admission::Open` across `CheckedSend::Attempted` in `owner.rs` and `owner/transport.rs`; passed old test, exit 100 on new test, exit 0 restored; `385` also re-verified). Verified closed by Gemini read 6 (`PASS 0/0/0*`), GPT read 4 (`8def9bf0`) and Claude read 4 (`8def9bf0`). |
| GPT read 3 (`e7b53c3d`), major 3: `I.12` (`mount.rs:664`) left the stop-time deadline re-sample on the one-volume `Legacy` branch after a lasting owner refusal untested. | Pre-existing (`2b4dddc8` / `4d36b96f` / `0054b278`) | Missing mechanism (test) | Fixed in `bf156d81` (`crates/ironafs-client/src/owner/listing/tests/prepared.rs`: `legacy_lookup_stop_samples_deadline_after_transport_close`, checking `Stale` 1 ns before and `TimedOut` at deadline with `OwnerRefusal`, plus two `OwnerRefusal` rows `-116` and `-110` in `crates/ironafs-fuse/src/driver/direct/tests.rs`: `f97c_unclaimed_reply_is_replaced_after_closing`; core and device halves tested separately under existing seams) and local fault `393` (replacing `check_stopping_deadline` with `Ok(())` in `mount.rs`; exit 100 planted, 0 restored). Verified closed by Gemini read 6 (`PASS 0/0/0*`), GPT read 4 (`8def9bf0`) and Claude read 4 (`8def9bf0`). |
| GPT read 3 (`e7b53c3d`), minor 4: `G.S25` (`peers.rs:426`) overstated ACK ordering (trace requires location DATA before root DATA and accepts a location ACK anywhere in the trace). | Introduced in fix round 5 (`0054b278`) | Consistency (docs) | Fixed in `8def9bf0`: `G.S25` states that the test checks location DATA precedes root DATA and that a location ACK was sent, not its order before root DATA; client-side ordering follows from `Owner::take_with` draining allowed ACKs (`crates/ironafs-client/src/owner/calls.rs:330`), read in code. Verified closed by GPT read 4 (`8def9bf0`). |
| Claude read 3 (`e7b53c3d`), comparison list: 11 of 79 rows needed corrections (3 `[new]` -> `[extends]` labels, 7 stale line numbers, 1 missing extended-item name; no missed reuse). | Introduced by list draft (`e7b53c3d`) | Consistency (record) | Taken into the list and superseded by the final 111-row list (`PASS 0/0/0*` at `8def9bf0`). |

### Page read 4 (`8def9bf0`) — GPT-6.2 Sol and Claude Opus 5.6

| Read and finding | Origin | Kind | Disposition and evidence |
| --- | --- | --- | --- |
| GPT read 4 (`8def9bf0`), major 1: Three sleep cases (`short`, `past_mark_idle`, `freeze_across_mark_busy`) had no planted fault reaching their deciding checks (run `52859771111` tested faults only on `watch_mark_uses_boot_clock` and `past_end_idle`; ADR 0015 requires each deciding test to fail on a planted fault). | Incomplete repair in fix round 6 (`8def9bf0` / `52859771111`) | Missing mechanism (evidence) | Fixed in `d27ff119` with run `52864297961` at `75cfb46af081b727e2e57bed6eb3fb796f3662fd`: added three faults (`suspend-ends-run` on `short`, caught on `"serving child exited during short sleep"`; `parent-skip-detach-before-end-idle` on `past_mark_idle` and `parent-skip-detach-before-end-busy` on `freeze_across_mark_busy`, both caught on `"mount still present after parent exit"`), passing 11 of 11 cases with 5 of 5 faults caught. |
| GPT read 4 (`8def9bf0`), minor 2: `past_mark_idle`'s reported wake figure (`6.372 s` in `52859771111`) was the first boot-clock sample after the helper reported completion rather than the instant of wake (`docs/reviews/2026-12-30-66-lab-mount-evidence.md:607`). | Introduced in fix round 6 (`8def9bf0`) | Consistency (docs) | Fixed in `d27ff119`: labelled `"first clock sample after the wake 6.030 s after mark"` for run `52864297961`. |
| GPT read 4 (`8def9bf0`), minor 3 and Claude read 4 (`8def9bf0`), minor 1: Exact freeze counters (`success 0, fail 1`) were claimed for every attempt of earlier trials 1 to 3, although trial 1 shared one guest without recording counters and trial 3's busy test exited 0 with an incomplete record after losing its console (`docs/reviews/2026-12-30-66-lab-mount-evidence.md:609, 622-626`). | Introduced in fix round 6 (`8def9bf0`) | Correctness / consistency (docs) | Fixed in `d27ff119`: attributed exact `0`/`1` counters to `52864297961`, stated that the same refusal and `"write error"` occurred across earlier runs, and described trial 3's busy case as a passing test with an incomplete record. |
| GPT read 4 (`8def9bf0`), minor 4: `I.12`'s plant column omitted the device half's fault (`local 313` in `crates/ironafs-fuse/src/driver/direct.rs`, line 416). | Introduced in fix round 6 (`8def9bf0`) | Consistency (docs) | Fixed in `d27ff119`: cited `local 313` (`4fdb5bb9`) in `I.12` as the earlier run of the shared check that the staged reply is replaced. |
| Claude read 4 (`8def9bf0`), minor 2: `"One client read held"` in `freeze_across_mark_busy` (lines 609, 614–616) was looser than the measurement, because the test starts `cat` and holds its first file-server call without asserting which device request waited. | Introduced in fix round 6 (`8def9bf0`) | Consistency (docs) | Fixed in `d27ff119`: reworded to `"One client command (\`cat\`) held in its first file-server call"` and `"client command held on the mount"`. |

### Page reads 5 and 6 (`d27ff119`, `88dbfb27`) — GPT-6.2 Sol

| Read and finding | Origin | Kind | Disposition and evidence |
| --- | --- | --- | --- |
| GPT read 5 (`d27ff119`), minor 1: the summary still counted 8 sleep cases and 2 caught faults. | Fix round 7 (`d27ff119`) | Consistency (docs) | Fixed in `88dbfb27`: 11 cases, 5 caught faults. |
| GPT read 5 (`d27ff119`), minor 2: the record does not show that the `6.030 s` sample was the first after the wake. | Fix round 7 (`d27ff119`) | Correctness (docs) | Fixed in `88dbfb27`: "clock sample after the sleep helper completed". |
| GPT read 6 (`88dbfb27`), minor 1: the detach was seen 144 µs after that sample, not at it. | Fix round 8 (`88dbfb27`) | Correctness (docs) | Fixed in `e2cfa7f0`: "shortly after that sample". Verified closed at `e2cfa7f0`. |

## Rulings

- **Ruling (a) — F61 external cut (maintainer's session; confirmed by GPT-6.2 Sol and Claude Opus 5.6 at `4d36b96f`):** F61 is answered by the tracked 2026-12-27 external-cut recordings (`mount-sender-1`, `mount-queued-1`, `mount-suspended-2`, red run `mount-late-1`) in `docs/reviews/2026-12-28-591-lab-mount-evidence.md`, because the cut runs outside the client program, under the page's condition that each live lab run arms and checks the cut on an independent clock with margin before the end.
- **Ruling (b) — Target-kernel mapping settlement (maintainer's session; confirmed by GPT-6.2 Sol and Claude Opus 5.6 at `4d36b96f`):** `docs/specs/first-read-only-mount.md` §5.11 point 2's direct-I/O mapping settlement is not a condition of an isolated synthetic lab run; unsettled mappings bar ordinary use (ADR 0004 C15 point 5), which is why only isolated tests on synthetic data are allowed.
- **Suspended serving mount (disagreement resolved by measurement):** At `e7b53c3d`, GPT-6.2 Sol refuted the recorded limit on a suspended serving mount while Claude Opus 5.6 accepted it for an isolated run. Rather than invoking a judgement seat, the maintainer ran real ACPI S3 measurements in disposable KVM guests (`52859771111` at `8def9bf0`, then `52864297961` at `75cfb46af081b727e2e57bed6eb3fb796f3662fd` with 11 of 11 cases and 5 faults caught), retiring the blanket limit and leaving only the narrower measured scope in section 5 of the evidence page.
- **Specification edits (`docs/specs/first-read-only-mount.md`):** §5.11 ("Each send") records the single-sample idle-answer hook inside `send_checked`, and §5.14 ("What the code lacks") reflects the current mount-table checks, absent drop counter and network observer, step-a byte accounting and outside F98e/F98f probes; both are quoted in full in the PR description for the owner to accept with the merge.

## Rounds, convergence and departures

| Track and round | Revision | Verdict | Repair | Findings introduced by prior repair |
| --- | --- | --- | --- | --- |
| Page read 1 | `2b4dddc8` | GPT `1/8/3, SECURITY FAIL`; Claude `0/1/2*, SECURITY PASS*` | First tests (`4dd75188`–`6f33dbcb`) and page rewrite (`4d36b96f`) | None (initial draft) |
| Tests read 1 | `4dd75188` | Gemini `1/3/1, SECURITY FAIL*` | Fix round 1 (`d4671e0d`) | None (initial test commit) |
| Tests read 2 | `d4671e0d` | Gemini `0/0/0*, SECURITY PASS*` | Fix round 2 (`6f33dbcb`, 4 comparison-list findings) | 1 reuse repeat in `d4671e0d` (`clear_watcher_witnesses`); 3 pre-existing from `4dd75188` |
| Tests read 3 | `6f33dbcb` | Gemini `0/0/0*, SECURITY PASS*` | — (carried into `4d36b96f`) | None |
| Page read 2 & tests/list read | `4d36b96f` | GPT `0/7/4, SECURITY FAIL`; Claude page `0/0/4*`, tests `0/0/0*`, list `0/0/21*`, `SECURITY PASS*` | Fix round 3/4: new tests + CI (`bc8bcab4`, `2d00ae0a`) and page updates (`ff3c22fb`, `0054b278`) | 1 major from `4dd75188` (`S02-notice-before-pipe` early failure); remaining majors pre-existing coverage gaps; 21 list-draft row edits |
| Tests & CI read 4 | `2d00ae0a` | Gemini `0/0/3*, SECURITY PASS*` | Fix round 5 (`913cc84c`, merged with `0054b278` at `e7b53c3d`) | 3 minor diagnostic/slicing findings in `bc8bcab4` |
| Tests read 5 | `913cc84c` | Gemini `0/0/0*, SECURITY PASS*` | — (merged at `e7b53c3d`) | None |
| Page read 3 & tests/list read | `e7b53c3d` | GPT `0/3/1, SECURITY FAIL`; Claude page `0/0/1*`, tests `0/0/0*`, list `0/0/11*`, `SECURITY PASS*` | Fix round 6: unit tests (`bf156d81`, merged at `d93af6c3`), KVM ACPI S3 run (`52859771111`), page update (`8def9bf0`) | 1 incomplete major from `bc8bcab4` (`H.3b` hand-off boundary); 1 minor wording overclaim from `0054b278` (`G.S25` ACK order); 1 minor from `0054b278` (suspend reason); 2 majors pre-existing; 11 list-draft edits |
| Tests read 6 (whole test change) | `bf156d81` | Gemini `0/0/0*, SECURITY PASS*` | — (merged at `d93af6c3`) | None |
| Page read 4 & final tests/list read | `8def9bf0` | GPT `0/1/3, SECURITY FAIL`; Claude page `0/0/2*`, tests `0/0/0*` (final), 111-row list `0/0/0*` (final), `SECURITY PASS*` | Fix round 7: three new sleep faults in run `52864297961` (`75cfb46a`) and page update (`d27ff119`) | 1 incomplete major from fix round 6 (three sleep cases lacked planted faults); 4 wording/citation minors from `8def9bf0` |
| Page read 5 (`8def9bf0..d27ff119` & whole page) | `d27ff119` | GPT `0/0/2, SECURITY PASS` | Fix round 8: two wordings (`88dbfb27`), then one (`e2cfa7f0`) | 2 wording minors from `d27ff119` |
| Wording check | `88dbfb27` | GPT `0/0/1, SECURITY PASS` | `e2cfa7f0` | 1 wording minor from `88dbfb27` |
| Final page check (whole page) | `e2cfa7f0` | GPT `0/0/0, SECURITY PASS` | — | None |

**Fix-round count and permission.** Counting from the commits and verification
reports across the change, **eight fix rounds** ran (five verified test/CI
repair steps — `d4671e0d`, `6f33dbcb`, `bc8bcab4`+`2d00ae0a`, `913cc84c`, and
`bf156d81` — alongside five page repair rounds at `4d36b96f`,
`ff3c22fb`+`0054b278`/`e7b53c3d`, `8def9bf0`, `d27ff119`, and the wordings of `88dbfb27` and `e2cfa7f0`). Fix
rounds 3 to 8 (past the second) rest on the owner's standing permission of 2026-12-24,
which names no change (a departure under `docs/workflow.md` §3 step 7).

**Convergence note.**

- **Blocker and major trends:** on the tests track, Gemini went
  `1/3 -> 0/0 -> 0/0 -> 0/0 -> 0/0 -> 0/0` (whole test change `4fdb5bb9..bf156d81`),
  with `SECURITY PASS*` from `d4671e0d` onward, and Claude went `0/0 -> 0/0 -> 0/0`
  (final `CODE PASS 0/0/0*, SECURITY PASS*` covering `4fdb5bb9..bf156d81` and
  111-row list `PASS 0/0/0*` at `8def9bf0`). On the page track, GPT's blockers
  and majors fell monotonically across every reading:
  `1/8 -> 0/7 -> 0/3 -> 0/1 -> 0/0 -> 0/0 -> 0/0`; Claude's extra page reads went
  `0/1 -> 0/0 -> 0/0 -> 0/0`.
- **Findings introduced by repairs:** `d4671e0d` left one repeated helper
  removed in `6f33dbcb`; `bc8bcab4` introduced three minor diagnostic/slicing
  items (closed in `913cc84c`) and left `H.3b`'s hand-off boundary partly open
  (closed in `bf156d81`); `0054b278` introduced two minor wording issues
  (closed in `8def9bf0`); `8def9bf0` left three sleep cases without planted
  faults plus four wording/citation minors (all closed in `d27ff119` with run
  `52864297961`).
- **Narrowing of kinds:** findings narrowed monotonically from missing case
  tables and a test process-slot race down to one remaining sleep-fault gap
  and wording/citation precision. Zero defects were found in client program
  code.

**Departures for the owner to accept.**

1. Fix rounds ran past the second: eight fix rounds across the change (fix
   rounds 3 to 8 resting on the owner's standing permission of 2026-12-24,
   which names no change).
2. Per-part independence across one PR whose retained files have three author
   families (OpenAI wrote all tests/fixtures/CI/`xtask` and holds the
   independent seat on the page; Google and Anthropic wrote the page and hold
   the independent seats on the tests/fixtures/CI/`xtask`).
3. `codex:gpt-6.2-sol` (`xhigh`, codex CLI) held the evidence page's required
   seat including its `SECURITY` verdict instead of the strongest-row GPT pin
   `gpt-6.3-astra` (`xhigh`).
4. `claude-code:claude-opus-5-6` held its security read instead of Mythos 5.2
   (`claude-mythos-5-2`); `gemini:gemini-4-neon-high` (uncalibrated on IronAFS
   for security) holds the required independent security seat for the tests.
5. Consistency-pass seats and timing: the 111-row comparison list was finished
   after the review rounds rather than before the first review seat started,
   written by `gemini:gemini-4-neon-high` (uncalibrated for the pass; wrote
   the page, none of the tests) and verified by `claude-code:claude-opus-5-6`
   as a fallback under `docs/workflow.md` §2 ("The second seat") and §3 step 5
   (controller's family; one of the page's writers, none of the tests) because
   GLM — the only family without authorship here — had nearly used up its
   quota (91% on 2026-12-29).
6. Two passages of `docs/specs/first-read-only-mount.md` (§5.11 and §5.14)
   changed; the owner accepts the exact new words with the merge.

## Whole-change read

Target base `4fdb5bb98f51c451850d93d54cdfcc47b65c8969` (`main`), pull request
head `3588b8316788eee95156abe9b26e46838462fe6f`, candidate tree without this record
`19d836c735e4d84f71bcb315d63ca40da88b4ead` (27 files changed, 2,514 insertions, 204 deletions: evidence page, spec,
recorded-fault list, client/Rx/FUSE/lab tests, `socket_child.rs`, CI workflows
and `xtask` workflow policy/tests).

- **GPT-6.2 Sol** (`codex:gpt-6.2-sol`, `xhigh`, codex CLI, read-only;
  independent seat for the page, whole page at `e2cfa7f0`): PASS 0/0/0,
  SECURITY PASS, `ROWS MET`. The one later page commit only fills in the
  readers' verdicts
- **Claude Opus 5.6** (`claude-code:claude-opus-5-6`, default effort,
  read-only; second independent seat, security read and 111-row
  comparison-list verifier for the tests): final verdict at `8def9bf0` — tests
  `CODE PASS 0/0/0*, SECURITY PASS*` (whole test change since `4fdb5bb9`),
  111-row comparison list `PASS 0/0/0*` (and extra page read `PASS 0/0/2*`).
  Its test and comparison-list verdicts carry forward to `d27ff119` because no
  test file, fixture, workflow, `xtask` file or list row changed after
  `8def9bf0`.
- **Gemini 4 Neon** (`gemini:gemini-4-neon-high`, `high`, read-only; first
  independent seat and security seat for the tests, fixtures, CI and `xtask`):
  whole test change `4fdb5bb9..bf156d81` (outside `docs/`):
  `PASS 0/0/0*, SECURITY PASS*`. It carries forward to `d27ff119` for every
  test, fixture, CI and `xtask` file because only
  `docs/reviews/2026-12-30-66-lab-mount-evidence.md` (and this review record)
  changed after `bf156d81`.

## Planted faults and hosted runs

Full case-by-case tables, fault descriptions and deciding test names are in
[docs/reviews/2026-12-30-66-lab-mount-evidence.md](2026-12-30-66-lab-mount-evidence.md)
(sections 3, 4 and 7). Summary:

- **Recorded guards (`tests/planted-defects.txt`):** 91 of 91 caught via
  `cargo xtask plant` on `4fdb5bb9` (after fixing line 325).
- **Local macOS Arm64 plants:** 171 of 171 caught (154 on `4fdb5bb9`, 15 on
  `bc8bcab4` — `358` revised, `371`–`373`, `381`–`391` with `390` on `--lib`
  — and 2 on `bf156d81`: `392` and `393`).
- **Linux Arm64 container plants (offline):** 10 of 10 caught (`201`–`210`,
  `4fdb5bb9`).
- **F98a finite model (`model555.py`, `#555`):** 32 of 32 faults caught.
- **Hosted Linux kernel runs (GitHub Actions; no kernel test changed after `913cc84c`):**
  - `52831712085` (`4dd75188`): **not evidence** — one unmodified control
    failed because the test probe raced `RLIMIT_NPROC` (fixed in `d4671e0d`).
  - `52832064111`: earlier `x86_64-unknown-linux-musl` release kernel run.
  - `52834819806` (`d4671e0d`): 41 of 42 faults counted (all controls passed;
    the 42nd, `idle-reset-reply-wrong-status`, hit its assertion with a
    different text than the runner script expected).
  - `52836733524`: re-run of the 42nd group after updating the runner text.
  - `52837623051` (`6f33dbcb`): 42 of 42 faults caught, all controls passed.
  - `52844233055` (`bc8bcab4`): 45 of 45 faults caught before the final
    diagnostic commit `913cc84c`.
  - `52847926242` (`913cc84c`, **the evidence**): 45 of 45 kernel plants
    caught with 12 of 12 shard controls passing; `x86_64-unknown-linux-musl`
    release kernel run 61 of 61 on Ubuntu 24.04 (`Linux 7.0.0-1020-azure`,
    quiet minute 241 returns and `11.6 ms` owner CPU) and 60 of 60 on Ubuntu
    26.04 (`Linux 7.0.0-1021-aws`), F60 parent/child exit `1.12`/`1.14 ms`
    (24.04) and `1.09`/`1.10 ms` (26.04) after `SIGKILL` (limit 100 ms);
    F98e/F98f outside probes 60 of 60 rounds and 12 of 12 controls across four
    systems (detach `216 to 235 ms`).
- **Real ACPI S3 suspend measurement (`measure-66-suspend`, never merged):**
  - Earlier runs (history only): trials `52852994842`, `52857165636`,
    `52858008605` (trial 3 busy test passed with an incomplete record after
    losing its console); `52859771111` (8 of 8 with two faults, the evidence at
    `8def9bf0`); `52862295641` (9 of 11: two new planted faults stopped the
    client before any sleep and were replaced).
  - Evidence run `52864297961` (second attempt; the first attempt ended while
    installing packages, before any measurement) at
    `75cfb46af081b727e2e57bed6eb3fb796f3662fd`: **11 of 11** cases passed in
    fresh disposable KVM guests (Ubuntu 24.04, kernel `6.8.0-155-generic`,
    x86-64, unchanged `x86_64-unknown-linux-musl` release binary from
    `913cc84c`) — six untouched cases (`clock_control`, `short`,
    `past_mark_idle`, `past_end_idle`, `freeze_across_mark_busy` where the
    kernel refuses sleep after a ~20 s freeze when a client command is held,
    and `watch_mark_uses_boot_clock`) and five caught faults
    (`watch-mark-awake`, `parent-skip-detach-after-end`, `suspend-ends-run`,
    `parent-skip-detach-before-end-idle`, `parent-skip-detach-before-end-busy`).
- **CI runs:** CI run `52815019316` passed 58 + 1 kernel cases on `4fdb5bb9`
  across four glibc systems; pull request CI runs the 61 cases (60 + 1) on the
  pull request head.

## Checks

- **Final head (`3588b831`):** `cargo xtask check` on macOS Arm64 exited 0 at `8def9bf0` (4,457 tests passed, 3 skipped). Later commits change only the page and this record. The same full check runs again at the pull request head before each push, and a failure stops the push.
- **Branch-commit checks (macOS Arm64, offline):** each test commit
  (`4dd75188`, `d4671e0d`, `6f33dbcb`, `bc8bcab4`, `2d00ae0a`, `913cc84c`,
  `bf156d81`) passed `cargo fmt --all --check`, `git diff --check`, doctests,
  `cargo clippy --all-targets` with `-D warnings` on macOS and
  `--target x86_64-unknown-linux-gnu` (plus `aarch64-unknown-linux-gnu` and
  `x86_64-pc-windows-msvc` at `4dd75188`), and offline `xtask` checks
  (`check-deps`, `check-seams`, `check-pure`, `check-os`, `check-bans`,
  `check-workflows` and `check-workflows --self-test`). In the implementer's
  offline sandbox, the ten existing loopback UDP socket tests in
  `ironafs-rx-lab` fail at bind with `EPERM` and all other selected tests
  passed (1,027/1,037 at `4dd75188`–`6f33dbcb`; 1,030/1,040 at `bc8bcab4`;
  250/260 in `ironafs-rx-lab` at `913cc84c`; 1,251/1,261 across
  `ironafs-client`, `ironafs-rx`, `ironafs-fuse` and `ironafs-rx-lab` plus 20
  doctests at `bf156d81`). At `2d00ae0a`, `cargo test -p xtask` hit a
  pre-existing parallel scratch-name collision in two unrelated `on_server`
  tests and passed all 1,551 unit tests and 1 doctest with `--test-threads=1`
  (and all 53 `workflows::` tests).

## Limits

1. **Remaining scope of real ACPI S3 suspend (`52864297961` at
   `75cfb46af081b727e2e57bed6eb3fb796f3662fd`):** real host sleep while serving
   is now measured on one kernel (`6.8.0-155-generic`, Ubuntu 24.04 x86-64) and
   ACPI S3 only, not on the target machine's own kernel or power-down suspend.
   Peers and client shared one guest, so F61's external cut is not shown by
   that measurement. With a client command held on the mount, the ~20 s freeze
   refusal was observed on one kernel version and is not promised by any
   document. Sleep during a held device write or a claimed reply was not
   measured.
2. **No program code changes:** residual items from `4fdb5bb9` remain
   unchanged — no kernel UDP drop counter (`SO_RXQ_OVFL`), no host network
   observer (#97), dynamic byte accounting is step a only (#633, #662), six
   F97g kernel rows stay model-decided, F93 kernel withdrawal uses a stand-in
   `Core`, the quiet minute runs without watcher threads on Ubuntu 24.04
   x86-64 only, F98e/F98f run as outside hosted probes, and a real AFS cell
   and speed are not tested.
3. **Secondary limits:** failure of the OS random call (`SystemRandom` /
   `ironafs_os::fill_random`) on a running Linux kernel is not injected
   (covered at the `Rng` seam by `failed_uuid_draw_refuses_owner_before_start`,
   local `384`; Gemini read 4 noted a `seccomp`-BPF fixture launcher could
   exercise `ENOSYS`/`EPERM` if approved); for `I.12`, the `Legacy` stop-time
   deadline sample (`ironafs-client`) and the single final device reply write
   (`ironafs-fuse`) are exercised in two separate tests under existing seams;
   `G.S25` black-box port rebind cannot distinguish `close_owner` from process
   exit and checks that a location ACK was sent without proving its order
   before root DATA on the wire; and each live lab run still owes arming and
   recording the external network cut (F61), host/network isolation, synthetic
   data and owner approval.

## Consistency seats

Writer `gemini:gemini-4-neon-high` (`high` effort, uncalibrated on IronAFS for
the consistency pass; wrote no line of the tests, fixtures, CI workflows or
`xtask` code) wrote the 111-row comparison list (base `4fdb5bb9` to
`bf156d81`, report floor 40, cap 5). Verifier `claude-code:claude-opus-5-6`
(default effort, uncalibrated on IronAFS; wrote no line of the tests,
fixtures, CI workflows or `xtask` code) checked every line against the pinned
diff, code and full candidate report (`PASS 0/0/0*` at `8def9bf0`, final: no
test file or list row changed afterwards) as a fallback verifier under
`docs/workflow.md` §2 ("The second seat") and §3 step 5 because GLM — the only
family without authorship in this PR — had nearly used up its quota (91% on
2026-12-29); both Gemini and Claude wrote documentation lines elsewhere in the
PR (see [Seats and rounds](#seats-and-rounds) and
[Departures for the owner to accept](#rounds-convergence-and-departures)).

Earlier passes settled four reuse findings on `2b4dddc8..d4671e0d`
(`clear_watcher_witnesses`, `assert_helper_failed`, `reset_question`,
`Packet::idle_reset`, all fixed in `6f33dbcb`), 21 of 69 row edits at
`4d36b96f` (11 `[new]` -> `[extends]` labels and 11 stale line numbers, one
row carrying both; no missed reuse), and 11 of 79 row edits at `e7b53c3d`
(3 `[new]` -> `[extends]` labels, 7 stale line numbers and 1 missing
extended-item name; no missed reuse). Manual comparisons cover
`.github/workflows/ci.yml`, `.github/workflows/ci-main.yml`,
`tests/planted-defects.txt` and `docs/specs/first-read-only-mount.md`.

## Consistency pass

Commit: 3588b8316788eee95156abe9b26e46838462fe6f

- [extends] crates/ironafs-client/src/mount/tests.rs:269 - f97d_stop_keeps_holds_for_owed_release_or_runner_drop	fn	8535..10934 | Checks both owed-release and unowed branches after stopping a runner, asserting holds stay at (1, 1) until owed release/forget or runner drop via MountTables::observe_dropped_holds. Top candidate crates/ironafs-client/src/mount/tests.rs:248 (score 48, cut 75) checks discarding an unsettled lookup reservation on idle-check stop rather than retaining settled handle and node holds through stop and drop.
- [new] crates/ironafs-client/src/mount_tables/tests.rs:24 std::thread_local! DROPPED_HOLDS	static	667..774 | Thread-local Cell<Option<(usize, u64)>> recording handle and node-reference counts destroyed while drop observation is armed. It has no ranked candidates; neighbouring test_holds at crates/ironafs-client/src/mount_tables/tests.rs:50 inspects live counts before drop and cannot tally counts released inside Drop.
- [departure] crates/ironafs-client/src/mount_tables/tests.rs:29 impl(Drop,for,super,::,handles,::,HandleRecord) drop	fn	827..945 | Increments the armed DROPPED_HOLDS handle count by 1 when a HandleRecord is dropped. Top candidate crates/ironafs-client/src/mount_tables/tests.rs:35 (score 120, cut 118) is NodeRecord::drop, which must remain a separate Drop impl for a distinct record type and adds self.references to the node count instead.
- [departure] crates/ironafs-client/src/mount_tables/tests.rs:35 impl(Drop,for,super,::,nodes,::,NodeRecord) drop	fn	994..1139 | Adds self.references to the armed DROPPED_HOLDS node count when a NodeRecord is dropped. Top candidate crates/ironafs-client/src/mount_tables/tests.rs:29 (score 120, cut 118) is HandleRecord::drop, which must remain a separate Drop impl for a distinct record type and increments the handle count by 1 instead.
- [new] crates/ironafs-client/src/mount_tables/tests.rs:42 impl(MountTables) observe_dropped_holds	fn	1166..1377 | Arms DROPPED_HOLDS to (0, 0), runs the caller's drop closure, and returns the handle and node-reference counts destroyed during that closure. It has no ranked candidates; neighbouring test_holds at crates/ironafs-client/src/mount_tables/tests.rs:50 and test_last_ids at :61 only inspect live table state on &self.
- [reuses] crates/ironafs-client/src/owner/listing/tests/prepared.rs:632 - legacy_lookup_stop_samples_deadline_after_transport_close	fn	22624..25353 | Reuses kind_page_frames, owner_with_budget, and start_scripted_mount to hold a NotFound lookup answer, close the fileserver connection, trigger OwnerStop::OwnerRefusal in check_idle, and advance 1 ns or 2 ns inside stop's close callback to verify VfsError::Stale before deadline and VfsError::TimedOut at deadline. Top candidate crates/ironafs-client/tests/it/listing/path/identity/held.rs:203 (score 51, cut 84) exercises Owner::check_read sampling on status and range reads without stopping MountRunner or sampling during transport close.
- [reuses] crates/ironafs-client/src/owner/tests.rs:190 - first_fileserver_data_handoff_has_callback_registration	fn	4944..6228 | Reuses script::owner, script::open, script::call, and Script::after_next_send to unwind inside the first fileserver DATA socket call and assert that the exact DATA frame and destination were handed off while Admission::Open and the fileserver link are already registered. Top candidate crates/ironafs-client/src/owner/tests.rs:587 (score 47, cut 76) is queued_ack_and_callback, a helper that completes owner.turn() and reads follow-up packets rather than interrupting the opening DATA hand-off to inspect pre-return registration.
- [new] crates/ironafs-client/src/owner/tests.rs:191 first_fileserver_data_handoff_has_callback_registration FirstHandoff	struct	5019..5039 | Local unit struct panicked via resume_unwind inside after_next_send and matched with is::<FirstHandoff>() so catch_unwind accepts only that deliberate send-boundary unwind. Top candidate crates/ironafs-client/src/owner/idle_wait.rs:296 (score 60, cut 28) is Unraised, a Watch implementation for Clock::wait rather than a test-local unwind sentinel.
- [extends] crates/ironafs-client/src/owner/transport/tests.rs:386 - closing_counts_cut_prefixes_until_admission_is_closed	fn	13541..13706 | Loops over uncommitted and committed callback states and delegates each case to check_closing_counts_and_purges. It has no ranked candidates; neighbouring tests at crates/ironafs-client/src/owner/transport/tests.rs:371 and :468 test ticket period fencing and suspect-count saturation instead.
- [extends] crates/ironafs-client/src/owner/transport/tests.rs:392 - check_closing_counts_and_purges	fn	13708..15656 | Extends the former body of the test closing_counts_cut_prefixes_until_admission_is_closed (now a wrapper at crates/ironafs-client/src/owner/transport/tests.rs:386) with a `committed` parameter, an uncommitted queued call and a reopening after the close: tests suspect counting during Admission::Closing, stop of counting after finish_close, and purge of queued or committed incoming state upon reopening. Top candidate crates/ironafs-client/src/owner/transport/tests/send_limit.rs:685 (score 89, cut 120) tests pacing-ACK socket retries and WouldBlock handling under SendLimit rather than Closing suspect counting and reopen purges.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:97 - Script	struct	2683..2943 | Extends the local scripted `Datagram` test double in `send_limit.rs` with `change_at_attempt` to target a specific checked send attempt. Top candidate `crates/ironafs-client/tests/it/script.rs:78` (score 40, cut 2) is an `Rc<RefCell<Packets>>` integration-test wrapper rather than this `Site`-bound socket double.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:121 impl(Datagram,for,Script,<,'_,>) send_checked	fn	3366..4777 | Extends `Script::send_checked` (reusing `checked_send` at `send_limit.rs:45`) to gate `before_socket` on `change_at_attempt` while recording outcomes and refusals. Top candidate `crates/ironafs-rx-lab/src/mount/adapter/tests/sockets.rs:236` (score 96, cut 10) wraps a loopback `Link` and drives `peer_exchange` rather than scripted `Change` hooks.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:168 - owner	fn	4781..5330 | Extends `owner` in `send_limit.rs` to initialize `Script::change_at_attempt` to `None` when building a send-limited `Owner<'_, Script<'_>>` via `Site::owner_with`. Top candidate `crates/ironafs-test-support/src/clock/tests.rs:154` (score 48, cut 4) only calls `clock.sample().unwrap()`, and `crates/ironafs-client/src/owner/tests.rs:127` builds a plain `Socket` owner without `SendLimit`.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:202 - checked_owner	fn	5642..5956 | Reuses `owner` at `send_limit.rs:168`, optionally attaching idle service and verifying an initial `WouldBlock` receive for parameterized tests. Top candidate `crates/ironafs-client/tests/it/script.rs:479` (score 48, cut 18) builds an integration `script::Script` owner without a `SendLimit` or initial receive drain.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:214 - idle_service_checks_outgoing_sends	fn	5958..6514 | Reuses the six parameterized `check_*` helpers in `send_limit.rs` (lines 230, 385, 457, 572, 621, and 709) with `idle = true` to exercise outgoing checked sends under idle service. No reuse-report candidates; neighbouring `#[test]` wrappers in `send_limit.rs` run the `idle = false` cases individually.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:226 - lab_owner_refuses_wrong_role_address_and_port_before_the_transport	fn	6516..6684 | Reuses `check_lab_owner_refuses_wrong_role_address_and_port_before_the_transport` at `send_limit.rs:230` with `idle = false`. No reuse-report candidates; sibling test `idle_service_checks_outgoing_sends` at `send_limit.rs:214` calls the same helper with `idle = true`.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:230 - check_lab_owner_refuses_wrong_role_address_and_port_before_the_transport	fn	6686..7726 | Extends the body of the test `lab_owner_refuses_wrong_role_address_and_port_before_the_transport` (now a wrapper at `send_limit.rs:226`) with an `idle` parameter and a wrong address and port for each server kind, checking that wrong role, IP, or port destinations are refused with `Admission` before calling the transport, using `checked_owner` and `begin`. Top candidate `crates/ironafs-client/src/owner/transport/tests/send_limit.rs:385` (score 90, cut 60) tests same-hold repeat rechecks after socket errors rather than destination admission checks.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:381 - lab_same_hold_repeat_rechecks_owner_after_error_or_interruption	fn	11531..11693 | Reuses `check_lab_same_hold_repeat_rechecks_owner_after_error_or_interruption` at `send_limit.rs:385` with `idle = false`. No reuse-report candidates; sibling `idle_service_checks_outgoing_sends` at `send_limit.rs:214` calls the same helper with `idle = true`.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:385 - check_lab_same_hold_repeat_rechecks_owner_after_error_or_interruption	fn	11695..14219 | Extends the body of the test `lab_same_hold_repeat_rechecks_owner_after_error_or_interruption` (now a wrapper at `send_limit.rs:381`) with an `idle` parameter and further cutoff sites, verifying that same-hold repeats after `Other` or `Interrupted` errors recheck owner and socket cutoffs and destination refusal using `checked_owner` and `begin`. Top candidate `crates/ironafs-client/src/owner/transport/tests/send_limit.rs:230` (score 90, cut 71) tests wrong-destination refusal before any socket attempt.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:453 - lab_blocked_first_data_uses_a_fresh_checked_attempt	fn	14221..14359 | Reuses `check_lab_blocked_first_data_uses_a_fresh_checked_attempt` at `send_limit.rs:457` with `idle = false`. No reuse-report candidates; sibling `idle_service_checks_outgoing_sends` at `send_limit.rs:214` calls the same helper with `idle = true`.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:457 - check_lab_blocked_first_data_uses_a_fresh_checked_attempt	fn	14361..16295 | Extends the body of the test `lab_blocked_first_data_uses_a_fresh_checked_attempt` (now a wrapper at `send_limit.rs:453`) with an `idle` parameter, checking that a `WouldBlock` first DATA retries with a fresh checked attempt and stops at the owner or socket guard, using `checked_owner` and `OnSample`. Top candidate `crates/ironafs-client/src/owner/transport/tests/send_limit.rs:773` (score 91, cut 36) tests a refused final ACK on a crossed read rather than a blocked initial DATA retry.
- [new] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:509 - AckCutoff	enum	16297..16406 | Four-variant enum naming the owner and socket clock-check cutoff sites (`BeforeOwner`, `BeforeSocket`, `AfterSocket`, `AfterOwner`) for ACK tests. No reuse-report candidates; no equivalent cutoff-site enum exists in `send_limit.rs` or `crates/ironafs-client/src/owner/transport/tests.rs`.
- [new] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:516 - ACK_CUTOFFS	const	16408..16560 | Constant array listing all four `AckCutoff` variants for iteration in `check_lab_ack_checks_the_owner_and_socket_clock`. No reuse-report candidates; no equivalent constant exists in `send_limit.rs` or its neighbours.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:524 - assert_ack_stops_at_mark	fn	16562..17931 | Extends the earlier `assert_ack_stops_at_mark`, which took `socket_late: bool`, to four `AckCutoff` sites: it arms the chosen `AckCutoff` site on `Owner<'_, Script<'_>>`, runs an ACK send and asserts `SendCutoff::Mark`, refusal and attempt counts, and stored deadline refusal. Top candidate `crates/ironafs-client/src/owner/transport/tests/send_limit.rs:1356` (score 49, cut 3) tests clock-gap counting and count exhaustion on a first DATA send rather than ACK cutoff sites.
- [new] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:529 assert_ack_stops_at_mark late	closure	16727..16774 | Local closure constructing `Change::Advance(MARK.as_nanos())` for each arm of `assert_ack_stops_at_mark`. Top candidate `crates/ironafs-client/tests/it/walk.rs:220` (score 40) checks whether a `Closing` state exceeded its regression count or duration bound.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:568 - lab_final_ack_checks_the_owner_and_socket_clock	fn	17933..18063 | Reuses `check_lab_ack_checks_the_owner_and_socket_clock` at `send_limit.rs:572` with `idle = false` and `completion = true`. No reuse-report candidates; sibling `lab_pace_ack_checks_the_owner_and_socket_clock` at `send_limit.rs:764` calls the same helper with `completion = false`.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:572 - check_lab_ack_checks_the_owner_and_socket_clock	fn	18065..19777 | Extends the bodies of the tests `lab_final_ack_checks_the_owner_and_socket_clock` and `lab_pace_ack_checks_the_owner_and_socket_clock` (now wrappers at `send_limit.rs:568,764`) with `idle` and `completion` parameters, checking both completion and pace ACKs across all `ACK_CUTOFFS` via `checked_owner`, `read_reply`, and `assert_ack_stops_at_mark`. Top candidate `crates/ironafs-client/src/owner/transport/tests/send_limit.rs:230` (score 59, cut 56) checks wrong-destination refusal before transport rather than ACK clock cutoffs.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:617 - pace_ack_drops_on_would_block_and_retries_once_on_os_error	fn	19779..19931 | Reuses `check_pace_ack_drops_on_would_block_and_retries_once_on_os_error` at `send_limit.rs:685` with `idle = false`. No reuse-report candidates; sibling `idle_service_checks_outgoing_sends` at `send_limit.rs:214` calls the same helper with `idle = true`.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:622 - idle_ack_drain_bounds_socket_attempts_and_octets	fn	19933..22301 | Reuses checked_owner, open_idle_ack_call, read_reply, Script, and Attempt to stage a due delay ACK plus 63, 64, or 65 DATA reads with and without OS errors and assert exact socket attempt counts, byte totals, and ACK payloads. Top candidate crates/ironafs-client/src/owner/transport/tests/send_limit.rs:572 (score 54, cut 33) checks clock-cutoff enforcement on a single final or pacing ACK rather than worst-case batch drain bounds.
- [departure] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:673 - open_idle_ack_call	fn	22303..22698 | Opens a fileserver connection on Script, raises call.reply_cap to 128 before owner.begin, runs one turn, and asserts one attempted send; it departs from neighbouring begin at crates/ironafs-client/src/owner/transport/tests/send_limit.rs:193 because begin submits immediately with Site::read's reply_cap of 4 without running the opening turn. Top candidate crates/ironafs-client/src/owner/transport/tests/send_limit.rs:904 (score 59, cut 31) is a full idle-queue test rather than a connection-opening helper.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:685 - check_pace_ack_drops_on_would_block_and_retries_once_on_os_error	fn	22700..25527 | Extends the body of the test `pace_ack_drops_on_would_block_and_retries_once_on_os_error` (now a wrapper at `send_limit.rs:617`) with an `idle` parameter, using checked_owner, begin, read_reply, and stopped to verify pacing-ACK drop on WouldBlock with delay-timer resend, single retry on OS error, and mark-cutoff refusal for both non-idle and idle owners. Top candidate crates/ironafs-client/src/owner/transport/tests.rs:392 (score 89, cut 37) tests Admission::Closing suspect counts and reopen purges rather than pacing-ACK retries.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:764 - lab_pace_ack_checks_the_owner_and_socket_clock	fn	25529..25659 | Reuses `check_lab_ack_checks_the_owner_and_socket_clock` at `send_limit.rs:572` with `idle = false` and `completion = false`. Top candidate `crates/ironafs-test-support/src/scripted/stream.rs:204` (score 40) drops FUSE node reference counts in a scripted stream.
- [reuses] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:769 - lab_refused_final_ack_ends_a_crossed_read_without_retrying	fn	25661..25813 | Reuses `check_lab_refused_final_ack_ends_a_crossed_read_without_retrying` at `send_limit.rs:773` with `idle = false`. No reuse-report candidates; sibling `idle_service_checks_outgoing_sends` at `send_limit.rs:214` calls the same helper with `idle = true`.
- [extends] crates/ironafs-client/src/owner/transport/tests/send_limit.rs:773 - check_lab_refused_final_ack_ends_a_crossed_read_without_retrying	fn	25815..26938 | Extends the body of the test `lab_refused_final_ack_ends_a_crossed_read_without_retrying` (now a wrapper at `send_limit.rs:769`) with an `idle` parameter, verifying that a refused final ACK after a crossed read ends the call with `NotSentCause::Admission` and no retry, using `checked_owner` and `queued_call`. Top candidate `crates/ironafs-client/src/owner/transport/tests/send_limit.rs:457` (score 91, cut 106) tests a `WouldBlock` initial DATA retry rather than a refused completion ACK.
- [extends] crates/ironafs-client/tests/it/exchange.rs:19 - crossed_first_contact_retries_once_then_publishes_current_tickets	fn	572..2532 | Drives a crossed first-contact exchange on Owner, asserting immediately after two turns that the first request and identity callback answer are already written before checking retries, reply publication, and post-callback staleness. Top candidate crates/ironafs-client/tests/it/listing.rs:178 (score 56, cut 210) runs a full list_root sequence and checks callback answers only after listing completes rather than testing raw Owner hand-off timing and publish rules.
- [extends] crates/ironafs-fuse/src/driver/direct/tests.rs:908 - f97c_unclaimed_reply_is_replaced_after_closing	fn	28475..29529 | Drives serve_direct with core.stop_on_check across five (cause, owed, status) cases—including StopCause::OwnerRefusal with Some(VfsError::Stale) (-116) and Some(VfsError::TimedOut) (-110)—verifying one replacement reply and the Check, Arm, Close, Settle(NotAccepted), Write, End sequence. Top candidate crates/ironafs-fuse/src/driver/direct/tests.rs:559 (score 61, cut 25) is held_reply_is_replaced, which checks ordinary submission replacements without closing or stopping the driver.
- [reuses] crates/ironafs-rx-lab/src/mount/adapter/tests.rs:183 - failed_uuid_draw_refuses_owner_before_start	fn	5128..5749 | Reuses with_owner, ModelLink, Models, and SeededClock with FailUuid to assert that a failing 16-byte UUID draw prevents entering the owner closure and returns ErrorKind::Other wrapping RngError after one draw. Top candidate crates/ironafs-rx-lab/src/mount/adapter/tests.rs:1515 (score 50, cut 19) tests a failed device write after owner startup via with_idle_owner rather than startup refusal before owner creation.
- [new] crates/ironafs-rx-lab/src/mount/adapter/tests.rs:201 - FailUuid	struct	5751..5788 | Test Rng wrapper holding &AtomicUsize to count failing 16-byte UUID draw attempts. It has no ranked candidates; neighbouring RegressOnAttest at crates/ironafs-rx-lab/src/mount/adapter/tests.rs:1318 and AdvanceOnOpen at :497 mutate a SeededClock, and SeededRng at crates/ironafs-test-support/src/rng.rs:38 does not record call count or requested slice length.
- [departure] crates/ironafs-rx-lab/src/mount/adapter/tests.rs:204 impl(Rng,for,FailUuid,<,'_,>) fill	fn	5822..6042 | Asserts out.len() == 16, increments the call counter, and returns Err(RngError::new()). Top candidate crates/ironafs-rx-lab/src/mount/adapter/tests.rs:1320 (score 93, cut 8) is RegressOnAttest::fill, which regresses a SeededClock without asserting buffer length or counting calls, and SeededRng::fill at crates/ironafs-test-support/src/rng.rs:73 (score 87) cannot witness draw count or size.
- [reuses] crates/ironafs-rx-lab/src/mount/adapter/tests.rs:1149 - claim_break_packet	fn	37562..37629 | Reuses `reset_question` at `crates/ironafs-rx-lab/src/mount/tests/callback_trace.rs:37` with the local `CALLBACK` header (`adapter/tests.rs:1137`) to build the procedure-213 break packet. Top candidate `crates/ironafs-client/src/mount_tables/tests.rs:120` (score 40, cut 4) reads a hex directory-page fixture from disk rather than encoding an Rx callback reset packet.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:24 - Scenario	enum	546..818 | Enumerates scripted real-loop journal test scenarios including LegacyRefusal { expires: bool }. It has no ranked candidates; neighbouring ArrivalAction at crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:39 only configures arrival-phase sub-actions nested inside Scenario::Arrival.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:63 - Journal	struct	1279..1782 | Holds recorded journal observations, per-request calls, checks, opcodes, countdown flags, legacy_deadline, and drop counts for one scripted run. It has no ranked candidates; neighbouring JournalClock at crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:120 and JournalLink at :239 are wrappers around &Mutex<Journal>.
- [new] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:129 impl(JournalClock,<,'_,>) approach_legacy_deadline	fn	3510..4253 | Advances self.clock toward journal.legacy_deadline on request READ in Scenario::LegacyRefusal, stopping 500 ms before deadline on CoreEntered and 2 ns before deadline on Checking. Top candidate crates/ironafs-client/src/owner/calls/tests.rs:140 (score 60, cut 5) is CancelOnSample::boot, which only delegates Clock::boot without computing remaining deadline duration from submission events.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:155 impl(JournalClock,<,'_,>) after_sample	fn	4482..5612 | Decrements journal.after_empty and injects the scenario's post-empty clock event, including advancing by 1 ns or 2 ns for Scenario::LegacyRefusal { expires }. Top candidate crates/ironafs-client/src/owner/tests.rs:321 (score 47) is a standalone unit test checking boot-regression propagation across owner entry points rather than a journal countdown injector.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:252 impl(Datagram,for,JournalLink,<,'_,>) receive	fn	7760..9017 | Logs world-time and ModelLink receive observations and arms journal.after_empty = Some(2) on the first WouldBlock during request READ for deadline, gap, doubt, clock-failure, and LegacyRefusal scenarios. Top candidate crates/ironafs-rx-lab/src/mount/adapter/tests.rs:292 (score 95, cut 36) is SilentPeers::receive, which only forwards self.link.receive(bytes) with no journal logging or countdown arming.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:358 impl(Device,for,JournalDevice,<,'_,>) receive	fn	11784..14063 | Receives scripted FUSE frames, records legacy_deadline for request READ in Scenario::LegacyRefusal, triggers arrival faults or overflows, and appends Request or NoReply observations to Journal. Top candidate crates/ironafs-rx-lab/src/mount/tests/kernel/acceptance.rs:50 (score 120, cut 52) is ObservedDevice::receive, which reads a real kernel device and writes text traces and signal-file actions rather than driving an in-memory Script and SeededClock.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:435 - scenario_frames	fn	15049..16255 | Extends the frame selection taken out of the former body of observe_real_loop (crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:467, which now calls it) with one branch for Scenario::LegacyRefusal, looking up "absent" on request READ. Top candidate crates/ironafs-rx-lab/src/mount/adapter/tests.rs:456 (score 40, cut 1) is an end-to-end test with one fixed refusal frame list rather than a per-Scenario builder for observe_real_loop.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:467 - observe_real_loop	fn	16257..19122 | Runs the real adapter loop for a Scenario using scenario_frames, JournalClock, JournalDevice, and JournalLink, and asserts journal.clock_action and the exact -2 or -110 reply for Scenario::LegacyRefusal. Top candidate crates/ironafs-rx-lab/src/mount/adapter/tests.rs:2149 (score 46, cut 27) tests Account budget ceiling enforcement in run_idle_prepared rather than journal trace collection.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:488 observe_real_loop observe	closure	16953..17536 | Submission observer inside observe_real_loop that calls clock.approach_legacy_deadline, records world samples on claims, fires stop on Scenario::Signal checking, and logs each boundary event. Top candidate crates/ironafs-rx-lab/src/mount/adapter/tests.rs:1396 (score 61) only fires a stop flag on Submission::Claim for one phase without journal logging or deadline stepping.
- [extends] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:625 - check_target	fn	21296..23140 | Calls observe_real_loop, runs check::check on the trace, and compares written device status codes against each Scenario's expected slice including LegacyRefusal (-2 before expiry, -110 at expiry). Top candidate crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:467 (score 41) is observe_real_loop itself, which executes the loop and returns the Journal rather than verifying its trace and status sequence.
- [reuses] crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:788 - one_volume_lookup_refusal_is_replaced_at_its_deadline	fn	26441..27593 | Reuses check_target(Scenario::LegacyRefusal { expires }) for false and true, asserting one check, peer calls on READ, and that the final claim sample lands 1 ns before or exactly at legacy_deadline. Top candidate crates/ironafs-xdr/tests/it/support.rs:84 (score 45) is an unrelated XDR encoding helper, and neighbouring f95_claim_samples_after_the_request_deadline at crates/ironafs-rx-lab/src/mount/adapter/tests/journal.rs:775 tests a file read expiring by 20 s rather than a 1 ns lookup refusal boundary.
- [new] crates/ironafs-rx-lab/src/mount/tests/callback_trace.rs:37 - reset_question	fn	861..1063 | Shared helper building a 48-byte zero-padded procedure-213 callback reset request packet via `crate::model::packet`, called by `adapter/tests.rs:1150` and `peers.rs:120,387`. No reuse-report candidates; neighbouring helpers in `callback_trace.rs` inspect reply headers rather than encoding requests, and `adapter/tests.rs:1145` (`claim_packet`) fixes the `CALLBACK` header.
- [extends] crates/ironafs-rx-lab/src/mount/tests/callback_trace.rs:43 - same_call	fn	1065..1265 | Extends the existing `same_call` predicate in `callback_trace.rs` to `pub(super)` visibility so `Packet::idle_reset` (`peers.rs:145`) shares the `(epoch, connection, call)` comparison with `is_answer` (`callback_trace.rs:49`) and `matches_callbacks` (`callback_trace.rs:85`). No reuse-report candidates; neighbouring `is_answer` additionally checks service, packet type, sequence, flags, and length.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel.rs:57 - FixtureBind	struct	1764..1838 | RAII guard holding a `&Fixture` and target `&Path` for a temporary `--bind` mount inside the fixture's private mount namespace. No reuse-report candidates; neighbouring `Fixture` at `kernel.rs:50` manages the fixture directory and mountpoint without a scoped bind-mount guard.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel.rs:64 impl(<,'a,>,FixtureBind,<,'a,>) attach	fn	1871..2962 | Asserts `target` is unmounted, runs `/usr/bin/timeout --signal=KILL 5s /usr/bin/mount --internal-only --bind` via `fixture.spawn` and `retained_output` with panic cleanup, and returns `FixtureBind`. Top candidate `crates/ironafs-cache/src/store_path.rs:90` (score 60, cut 16) only constructs a `StorePath` value; neighbour `Fixture::mount_tmpfs` at `kernel.rs:336` mounts a tmpfs on `self.mount` without timeout or panic cleanup.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel.rs:97 impl(<,'a,>,FixtureBind,<,'a,>) unbind	fn	2968..3127 | Reuses `is_mounted` and `Fixture::unmount_at` at `kernel.rs:301` to lazily detach `self.target` when still mounted. Top candidate `crates/ironafs-client/tests/it/mount/listings.rs:15` (score 45, cut 40) fires a test cancellation flag.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel.rs:105 impl(Drop,for,FixtureBind,<,'_,>) drop	fn	3167..3399 | Runs `self.unbind()` inside `catch_unwind` on drop and resumes unwinding only when not already panicking. Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:605` (score 96, cut 118) stops and joins peer reader threads on drop rather than detaching a bind mount.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel.rs:296 impl(Fixture) unmount	fn	9347..9453 | Reuses `Fixture::unmount_at` at `kernel.rs:301` to unmount `self.mount` with the given flags. Top candidate `crates/xtask/src/prepush/tests.rs:332` (score 40) invokes `git` in a temporary repository.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel.rs:301 impl(Fixture) unmount_at	fn	9459..10685 | Extends the former body of `Fixture::unmount` (now a wrapper at `kernel.rs:296`) from `self.mount` to any `target`: runs timed `umount --internal-only --no-canonicalize`, retrying exit status 32 on `: target is busy.` when `flags` is empty, and asserts `!is_mounted(target)`. Top candidate `crates/ironafs-xdr/tests/it/support.rs:84` (score 45, cut 2) encodes an XDR `Sealed` value, and `crates/ironafs-rx-lab/src/mount/linux.rs:399` (score 40) builds a null-stdio production detach command without timeout or busy-retry handling.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel.rs:302 impl(Fixture)::unmount_at unmount	closure	9541..10067 | Extends the closure of the same name in the former `Fixture::unmount` (listed as removed) from `self.mount` to `target`, running one `/usr/bin/timeout --signal=KILL 5s /usr/bin/umount` invocation with `LC_ALL=C` and `bounded_output` so the initial call and busy-retry loop share command setup. No reuse-report candidates; no other closure in `kernel.rs` runs `umount`.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/cutoff.rs:259 - remove_witnesses	fn	9681..9962 | Extends `remove_witnesses` in `cutoff.rs` to `pub(super)` and parameterizes it by `names: &[&str]` so `cutoff.rs:366` and `lab_shutdown.rs:62,217,266` share signal-file cleanup that tolerates `ErrorKind::NotFound`. Top candidate `crates/xtask/src/files.rs:128` (score 50) is `Disk::remove_file`, a one-line `fs::remove_file` trait method returning `io::Result<()>` without signal-directory joining or `NotFound` handling.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/cutoff.rs:350 - mark_cuts_off_startup_idle_calls_and_owed_replies	fn	12946..17114 | Updated model-mount cutoff test reusing the parameterized `remove_witnesses` (`cutoff.rs:259`) alongside `observe_mark_exit`, `assert_child_cut_off`, and `assert_cut_off` across twelve mark-cutoff actions. Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:296` (score 52, cut 16) exercises three loopback-socket `Peers` actions (`idle`, `busy`, `killed`) rather than the twelve model-backed `timed_parent` cutoff paths.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:43 - lab_notice_follows_validation	fn	1460..2929 | Extends `lab_notice_follows_validation` in `lab.rs` to also call `lab_device_open_failure_precedes_the_notices` and `lab_lifetime_pipe_failure_precedes_the_notices` after the UID, occupied-mountpoint, and `/dev/full` checks. Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:107` (score 48, cut 25) is the shared assertion helper called by those two new sub-checks.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:76 - lab_lifetime_pipe_failure_precedes_the_notices	fn	2931..3581 | Runs `mount-lab` under `/usr/bin/prlimit --nofile=4:4` so lifetime pipe creation fails with `EMFILE` (24) and checks the failure via `assert_lab_failed_before_notices` (`lab.rs:107`). Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:91` (score 83) injects `ENXIO` (6) by bind-mounting a Unix socket over `/dev/fuse` with `FixtureBind` instead of limiting open file descriptors.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:91 - lab_device_open_failure_precedes_the_notices	fn	3583..4331 | Bind-mounts a Unix listener socket over `/dev/fuse` via `FixtureBind::attach`, runs `mount-lab`, and verifies `ENXIO` (6) before startup notices via `assert_lab_failed_before_notices` (`lab.rs:107`). Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:76` (score 83, cut 7) triggers `EMFILE` (24) via `prlimit --nofile=4:4` rather than replacing `/dev/fuse`.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:107 - assert_lab_failed_before_notices	fn	4333..4985 | Shared assertion verifying exit code 1, "mount failed:" with the expected os error number, absence of startup notices, unmounted target, and zero peer packets for pre-notice lab startup failures. Top candidate crates/ironafs-rx-lab/tests/it/lab.rs:13 (score 52, cut 16) invokes the built binary outside a private namespace without Fixture or Peers and checks only the outer-namespace error string.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:144 - short_parent	fn	5750..9336 | Subprocess test harness that maps ACTION values to timed parent options and runs run_timed_parent, including wrapping socket-child in /usr/bin/prlimit --nofile=6:6 or --nofile=7:7 with --lab-check-fd-limit for descriptor-limit actions. Top candidate crates/ironafs-rx-lab/src/mount/tests/kernel.rs:440 (score 40) is serving_case, the child-side non-socket FUSE device server rather than the timed parent launcher.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:240 - mount_lab_answers_a_fileserver_call_while_idle	fn	9338..11094 | Extends `mount_lab_answers_a_fileserver_call_while_idle` in `lab.rs` to also call `peers.witness_idle_reset_answer()` and verify `reset_probed = true` in `peers.assert_callback_exchange`. Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/idle.rs:377` (score 55, cut 29) measures a quiet 60-second idle budget with `measured_server` and sends no callback probes.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:22 - WATCHER_WITNESSES	const	605..677 | Constant slice naming the two watcher witness signal files (`"watcher-tasks"`, `"watcher-status"`) passed to `remove_witnesses` at `lab_shutdown.rs:62,217`. No reuse-report candidates; neighbouring constants in `lab_shutdown.rs:23-26` hold durations and a test path, and `cutoff.rs:366` clears a distinct five-file model-cutoff witness list.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:50 - mount_lab_watcher_failure_serves_nothing	fn	1798..2099 | Creates one fixture namespace and delegates to `assert_watcher_failures` (`lab_shutdown.rs:56`) and `mount_lab_start_failures_serve_nothing` (`lab_shutdown.rs:155`). No reuse-report candidates; neighbouring tests in `lab_shutdown.rs` cover clean unmount, SIGTERM, and outside-unmount failures.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:56 - assert_watcher_failures	fn	2101..5086 | Extends the former body of `mount_lab_watcher_failure_serves_nothing` (now a wrapper at `lab_shutdown.rs:50`) with removal of old witnesses and shared parsing: runs `lab-parent-limit-one`, `two`, and `three` via `launch_socket`, reusing `remove_witnesses` (`cutoff.rs:259`) and `watcher_witnesses` (`lab_shutdown.rs:127`) to verify watcher thread sets, `Uid:` line, child reaping, detach complaints, EAGAIN/control diagnostics, zero peer packets, and unmounted target. Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:91` (score 80, cut 10) bind-mounts a Unix socket over `/dev/fuse` to test `ENXIO` device-open failure rather than `RLIMIT_NPROC` watcher failures.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:127 - watcher_witnesses	fn	5088..6168 | Shared helper called by `assert_watcher_failures` (`lab_shutdown.rs:70`) and `assert_helper_failed` (`lab_shutdown.rs:257`) to read `watcher-tasks` and `watcher-status`, assert watcher thread count and `mount-parent`/`mount-mark` presence, and parse the non-zero `Pid:` field. Top candidate `crates/ironafs-fuse/src/driver/mount_tests.rs:200` (score 40, cut 5) checks PID-1 namespace setup, `CapEff:`, and mountpoint permissions rather than saved watcher witness files.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:133 watcher_witnesses read	closure	5243..5420 | Local closure in `watcher_witnesses` reading a file under `fixture.signals` and panicking with `action`, filename, error, and child `diagnostic` stderr context. Top candidate `crates/xtask/src/fixture/tests.rs:153` (score 56, cut 21) is an `xtask` test closure calling `.unwrap()` on `dir.join(path)` without fixture signal paths or child stderr diagnostics.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:140 watcher_witnesses has	closure	5616..5672 | Local closure in `watcher_witnesses` checking whether `tasks.lines()` contains an exact thread name, used at `lab_shutdown.rs:141-142` for `mount-parent` and `mount-mark`. No reuse-report candidates; no equivalent line-matching helper exists in `lab_shutdown.rs` or `kernel.rs`.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:155 - mount_lab_start_failures_serve_nothing	fn	6170..9408 | Reuses observe_failed_start, assert_failed_start, Peers, witnessed_pid, and observe_detached_before_end across seven lab startup-failure actions covering target, child, port, helper-limit, location-refusal, and spawn errors. Top candidate crates/ironafs-rx-lab/src/mount/tests/kernel/cutoff.rs:725 (score 64, cut 5) only writes /proc/self/ns/mnt to a file rather than orchestrating failed startup runs.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:255 - assert_helper_failed	fn	9410..9697 | Reuses `watcher_witnesses` at `lab_shutdown.rs:127` with `watchers = 2` for the `lab-helper-limit` case (`lab_shutdown.rs:243`), additionally checking `(os error 11)` on stderr and matching the recorded watcher PID to `pid`. No reuse-report candidates; sibling `assert_watcher_failures` (`lab_shutdown.rs:56`) shares `watcher_witnesses` for the 0-, 1-, and 2-watcher parent-limit runs.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:263 - mount_lab_descriptor_limits_refuse_start_before_service	fn	9699..11601 | Reuses observe_failed_start, assert_failed_start, witnessed_pid, and observe_detached_before_end to run lab-device-dup-limit (6) and lab-stop-channel-limit (7) and assert the fd-limit witness, exit code 2, EMFILE diagnostic, reaped child, and timely detach. Top candidate crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:155 (score 57) exercises the seven non-fd-limit startup failures without reading or checking the fd-limit witness layout.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:306 - mount_lab_root_refusal_after_location_fails_and_detaches	fn	11603..12735 | Reuses observe_failed_start, Peers::refuse_start, Peers::assert_startup_refusal_exchange(Server::File), assert_no_detach_complaints, witnessed_pid, and observe_detached_before_end to verify a fileserver root refusal after location lookup fails with status 2 and detaches cleanly. Top candidate crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:30 (score 58, cut 5) tests a clean unmount with exit status 0 rather than a refused startup after location exchange.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:331 - observe_failed_start	fn	12737..16368 | Shared failed-startup harness that optionally bind-mounts a missing-interpreter /usr/bin/setpriv, spawns launch_socket, launches a cat probe around mount or parent exit, runs assert_parent, requires the probe to fail, and cleans up both children on panic. Top candidate crates/ironafs-client/src/owner/tests.rs:190 (score 40, cut 9) is an in-process client unit test unwinding inside Script::after_next_send rather than a Linux mount-namespace subprocess harness.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:370 observe_failed_start launch_probe	closure	14287..14463 | Local closure calling `super::acceptance::launch` to spawn `/usr/bin/cat` on `fixture.mount.join("one")` from two branches of `observe_failed_start`. No reuse-report candidates; directly wraps the existing `acceptance::launch` helper.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:404 observe_failed_start ended	closure	15753..15960 | Local closure checking `request.as_mut().unwrap().child.try_wait().unwrap().is_some()` so `observe_failed_start` can poll once immediately even if `request_deadline` elapsed during `assert_parent`, before falling back to `poll_until`. Top candidate `crates/xtask/src/cell/runtime/tests.rs:884` (score 40) returns a constant `Ok(Some(ExitStatus::default()))` for unit-testing `after_kill`.
- [departure] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:426 - assert_failed_start	fn	16370..17169 | Checks a failed startup output's exit status, unmounted target, absence of detach complaints, and either location startup refusal or zero peer packets. Top candidate crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:331 (score 62, cut 1) is assert_failed_socket_run, which fixes exit status 2 and requires a started child PID and end witness without peer-traffic checks, so it cannot cover pre-child startup failures.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:498 - check_mark	fn	18918..20612 | Extends check_mark only by the new second argument `false` (no reset probe) in its call of peers.assert_callback_exchange; it still uses start_socket, observe_mark_exit, observe_detached_before_end, and assert_cut_off_with to prove that lab-parent-short stops at the mark and detaches both when idle and after an idle callback answer. Top candidate crates/ironafs-client/src/owner/transport/tests.rs:392 (score 56, cut 19) is check_closing_counts_and_purges, an in-process client transport unit test unrelated to kernel mount mark cutoff.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/lab_shutdown.rs:552 - parent_loss_inside_namespace	fn	20996..22127 | Subprocess test entrypoint reusing `start_socket`, `observe_socket_parent_loss` (`lab.rs:383`), and `peers.assert_callback_exchange(idle, false)` for idle and post-idle-answer parent-loss runs. Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/lab.rs:349` (score 75, cut 8) runs a busy `socket-parent` with `peers.hold_file_read` and writes `parent-loss.log` instead of testing `lab-parent` idle callback exchanges.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:37 - IDLE_RESET	const	1225..1319 | Defines the `SendHeader` (`call: 2, serial: 3, ..IDLE_QUESTION`) for an idle callback reset probe on connection 8. No reuse-report candidates; `RESET_QUESTION` in `crates/ironafs-rx-lab/src/mount/tests/callback_trace.rs:22` targets first-contact connection 4 rather than idle connection 8.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:42 - EMPTY_RESET_REPLY	const	1320..1454 | Hardcoded 28-byte expected Rx DATA reply header for `IDLE_RESET` decoded in `Peers::witness_idle_reset_answer` (`peers.rs:383`). No reuse-report candidates; no equivalent constant exists in `peers.rs` or `callback_trace.rs`.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:80 impl(FirstContact) exchange	fn	2490..4434 | Runs the first-contact callback handshake on the file peer, building its reset probe with `reset_question` (`callback_trace.rs:37`) and delegating model requests to `Models::exchange`. Top candidate `crates/ironafs-rx-lab/src/model.rs:456` (score 42) is `Models::exchange` itself, which does not inject the `FirstContact` opening ping and callback sequence.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:145 impl(Packet) idle_reset	fn	4667..4746 | Reuses `same_call` at `crates/ironafs-rx-lab/src/mount/tests/callback_trace.rs:43` with `IDLE_RESET` (`peers.rs:37`) to match idle reset replies in `witness_idle_reset_answer` (`peers.rs:383`) and `assert_callback_exchange` (`peers.rs:491`). Top candidate `crates/ironafs-budget/src/sorted_map.rs:39` (score 40, cut 59) is `SortedMap::is_empty`, unrelated to Rx packet headers.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:151 - Trace	struct	4750..5097 | Holds recorded packets, refuse_start, startup_abort, refused_file_opcodes, silence and held-call state, and fence indices for the loopback peer threads. It has no ranked candidates; neighbouring Packet at crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:133 stores one datagram and Peers at :174 owns the sockets, threads, and mutex.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:383 impl(Peers) witness_idle_reset_answer	fn	12574..13561 | Sends `reset_question(IDLE_RESET)` to the client callback port, waits via `poll_awake` for a matching `Packet::idle_reset`, and asserts a single 28-byte reply matching `EMPTY_RESET_REPLY`. Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:332` (score 90, cut 44) is `send_silent_idle_probe`, which sends a procedure-205 probe expecting silence, and `peers.rs:342` waits for the identity allowance and probes `IDENTITY_QUESTION`.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:408 impl(Peers) refuse_start	fn	13567..13851 | Selects the location or file socket by Server and stores its local port in trace.refuse_start so record answers opening calls on that peer with an ABORT. Top candidate crates/ironafs-os/src/linux_udp6/tests/kernel.rs:26 (score 60) only returns a UdpSocket's bound port without selecting a peer role or arming Trace refusal state.
- [new] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:417 impl(Peers) assert_root_refusal_exchange	fn	13857..15752 | Inspects the locked Trace to assert a location call and ACK preceded the first fileserver call, startup_abort matched that call, every refused_file_opcodes entry is opcode 132, and no distinct fileserver call followed. Top candidate crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:383 (score 80, cut 51) is witness_idle_reset_answer, which sends an idle reset request and waits for one 28-byte reply rather than auditing recorded startup refusal traffic.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:470 impl(Peers) assert_startup_refusal_exchange	fn	15758..16634 | Reuses assert_quiet_after_exit, rebinds CLIENT, delegates Server::File to assert_root_refusal_exchange, and checks single-call location refusal for Server::Location. Top candidate crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:408 (score 54) is refuse_start, which only arms the refused peer port before the run rather than verifying post-exit peer traffic.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:491 impl(Peers) assert_callback_exchange	fn	16640..17490 | Extends `Peers::assert_callback_exchange` with `reset_probed: bool`, asserting the `idle_reset` packet count and filtering `idle_reset` packets before calling `matches_callbacks`. Top candidate `crates/ironafs-os/src/linux_udp6/tests/kernel.rs:26` (score 53) only returns a bound UDP socket's local port.
- [reuses] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:529 impl(Peers) assert_quiet	fn	17970..18436 | Reuses `Peers::assert_quiet_after_exit` at `crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:541` (score 66) for exit and mark fence checks, then requires traffic on both peer sockets, verifies `CLIENT` can be rebound, and returns the last awake timestamp. It stays separate from `peers.rs:541` because startup-refusal runs do not contact the file peer.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:541 impl(Peers) assert_quiet_after_exit	fn	18442..20258 | Extends the fence checks taken from the former `Peers::assert_quiet` for runs in which a peer saw no packet: sends `EXIT_FENCE` to both peer sockets, sleeps 100 ms, runs `self.fence()`, verifies no post-exit traffic and pre-mark arrival timestamps when `mark` is set, and returns the optional last awake timestamp. Top candidate `crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:529` (score 66) calls this helper and adds the both-sockets-active requirement that a location refusal in `assert_startup_refusal_exchange` (`peers.rs:470`) cannot meet.
- [extends] crates/ironafs-rx-lab/src/mount/tests/kernel/peers.rs:617 - record	fn	21059..25422 | Loopback peer UDP reader loop that timestamps packets, processes fence markers, records refused_file_opcodes and startup_abort while replying with ABORT when refuse_start matches, or delegates to Models and FirstContact. Top candidate crates/ironafs-rx-lab/src/mount/parent/tests.rs:58 (score 52, cut 31) is record_event, which only pushes an Event into two in-memory logs without socket I/O or protocol replies.
- [extends] crates/ironafs-rx-lab/tests/fixtures/mount/socket_child.rs:22 linux run	fn	619..4007 | Fixture child entry point that parses test options including --lab-check-fd-limit, validates loopback endpoints, runs start_timed_child, writes mark/end/child-pid and optional fd-limit witnesses, and enters serve_lab. Top candidate crates/ironafs-rx-lab/src/bin/ironafs-rx-mount/linux.rs:27 (score 80, cut 80) is the production binary dispatcher without fixture-only prlimit, early-mark rewriting, or signal-directory witness writes.
- [departure] crates/ironafs-rx-lab/tests/fixtures/mount/socket_child.rs:103 linux record_fd_limit	fn	4013..4962 | Reads "Max open files" from /proc/self/limits and the live descriptor numbers from /proc/self/fd (excluding the closed directory descriptor via read_link) and writes signals/fd-limit. Top candidate crates/ironafs-rx-lab/tests/fixtures/mount/socket_child.rs:126 (score 96, cut 6) is record_watchers, which polls /proc/self/task/*/comm with a 5 s clock deadline and copies /proc/self/status rather than recording limits and open file descriptors.
- [extends] crates/ironafs-rx-lab/tests/fixtures/mount/socket_child.rs:162 linux limit_threads	fn	6186..7155 | Extends `limit_threads` in `socket_child.rs` to map `--lab-limit-helper` to `--nproc=3:3` and `IRONAFS_WATCHER_LIMIT="helper"` before execing `/usr/bin/prlimit`. No reuse-report candidates; `lab.rs:80` spawns a child under `prlimit --nofile=4:4` from the test parent rather than execing self with `--nproc`.
- [new] crates/ironafs-rx/tests/it/acceptor_idle.rs:646 - idle_mixed_replies_fill_the_address_allowance_until_one_boot_second	fn	20317..22310 | Tests that an idle `Acceptor` allows one 468-byte identity reply plus three 28-byte reset replies (552 bytes) in one boot second, drops a fifth reply from either port at 999 ms with `OverloadDropped`, keeps the first port's watermark at 1000 ms, and leaves no slot claimed on the refused port. Top candidate `crates/ironafs-rx/tests/it/acceptor_idle.rs:87` (score 48, cut 25) tests exact-endpoint acceptance and invalid headers before the first reply, and `crates/ironafs-rx/tests/it/acceptor.rs:733` (score 47) tests the non-idle identity count quota rather than mixed-size idle replies across two ports.
- [extends] crates/xtask/src/workflows/policy.rs:18 - PR_BLOBS	const	647..774 | Lists the two approved current PR workflow blob hashes for ci.yml with and without the compatibility job. It has no ranked candidates; neighbouring PR_BASE_BLOBS at crates/xtask/src/workflows/policy.rs:23 holds historical base-only PR hashes and MAIN_BLOB at :33 pins ci-main.yml.
- [extends] crates/xtask/src/workflows/policy.rs:23 - PR_BASE_BLOBS	const	852..1272 | Lists the eight historical PR workflow blob hashes accepted only in Base, Default, and Prior inventories. It has no ranked candidates; neighbouring PR_BLOBS at crates/xtask/src/workflows/policy.rs:18 pins active PR blobs and MAIN_BASE_BLOBS at :34 holds historical ci-main.yml base hashes.
- [extends] crates/xtask/src/workflows/policy.rs:33 - MAIN_BLOB	const	1273..1340 | Pins the single approved current ci-main.yml workflow blob hash. It has no ranked candidates; neighbouring PR_BLOBS at crates/xtask/src/workflows/policy.rs:18 pins PR workflows and MAIN_BASE_BLOBS at :34 lists historical main-push base hashes.
- [extends] crates/xtask/src/workflows/policy.rs:34 - MAIN_BASE_BLOBS	const	1341..1763 | Lists the eight historical ci-main.yml workflow blob hashes accepted only in Base, Default, and Prior inventories. It has no ranked candidates; neighbouring MAIN_BLOB at crates/xtask/src/workflows/policy.rs:33 pins the active main blob and PR_BASE_BLOBS at :23 holds historical PR base hashes.
- [extends] crates/xtask/src/workflows/policy/tests.rs:73 - unmerged_workflows_are_refused_in_every_role	fn	2228..4097 | Verifies that reconstructed pre-scan workflows and listed unmerged or no-compatibility blob hashes are rejected by reviewed_blob in all six roles. It has no ranked candidates; neighbouring reviewed_blob_refuses_an_unapproved_pr_blob_as_prior at crates/xtask/src/workflows/policy/tests.rs:64 checks one synthetic hash in Role::Prior only and merge_parents_are_reviewed_only_in_their_baseline_roles at :137 checks accepted baseline parents.
- [extends] crates/xtask/src/workflows/policy/tests.rs:137 - merge_parents_are_reviewed_only_in_their_baseline_roles	fn	4099..7051 | Reconstructs historical parent workflows from PR and MAIN starting with without_start_failure_cases and asserts each parent is accepted in Role::Base, refused in Role::Candidate, and matches the pinned main and prior hashes. Top candidate crates/xtask/src/workflows/policy/tests.rs:42 (score 45) checks raw MAIN_BASE_BLOBS strings directly without reconstructing parent texts from the current YAML files.
- [extends] crates/xtask/src/workflows/policy/tests.rs:249 - classify_refuses_changed_mount_test_steps	fn	8239..10690 | Verifies classify accepts current PR and MAIN workflows and rejects each listed mount-test step mutation including removing START_FAILURE_CASES. Top candidate crates/xtask/src/workflows/policy/tests.rs:476 (score 40) replaces actions/checkout with an absent local action to test inventory metadata refusal rather than mount-test step edits.
- [new] crates/xtask/src/workflows/self_test.rs:654 - START_FAILURE_CASES	const	25138..25351 | Stores the two-line workflow case snippet for mount_lab_descriptor_limits_refuse_start_before_service and mount_lab_root_refusal_after_location_fails_and_detaches, shared by without_start_failure_cases and classify_refuses_changed_mount_test_steps. It has no ranked candidates; neighbouring MISSING_MOUNT_CASES at crates/xtask/src/workflows/self_test.rs:668 and LAB_SHUTDOWN_CASES at :697 hold distinct earlier case blocks.
- [reuses] crates/xtask/src/workflows/self_test.rs:659 - without_start_failure_cases	fn	25413..25616 | Reuses replace to strip START_FAILURE_CASES from a workflow string to recover its immediate parent. Top candidate crates/xtask/src/workflows/self_test.rs:683 (score 60, cut 5) is without_missing_mount_cases, which calls this helper and then removes MISSING_MOUNT_CASES and rewrites the quiet-minute loop.
- [extends] crates/xtask/src/workflows/self_test.rs:683 - without_missing_mount_cases	fn	26415..26833 | Chains without_start_failure_cases before calling replace to remove MISSING_MOUNT_CASES and revert QUIET_MINUTE_LOOP to the plain run_lab_mount_test loop. Top candidate crates/xtask/src/workflows/self_test.rs:763 (score 64, cut 5) is without_poll_mount, which strips the mount-poll device test and ABI/Miri entries via without_poll_entries instead.
