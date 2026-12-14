<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the simulator's VL and fileserver models, part 2: callback calls, A14 and the model front end

## The change

Class I. Issue #96 (plan id M2a-38), its second pull request, based on
part 1 ([record](2026-11-21-m2a-96-simmodels.md)). The contract is the
callback service's specification (`docs/specs/callbacks.md`, issue #66):
its allowlist (5.1.2), C31's table restated (5.6, point 9) and what the
sources say on assumption A14 (5.8). Also ADR 0004, O45, points 1 and 3,
and C16, points 3 and 6, and the seams specification's `accept` and
`respond` (5.4, point 1) and scheduling model (5.6). The models are
written from those documents and nothing else (ADR 0001).

- **A path for server-initiated calls in the scheduler:**
  - a `World` trait accepts the existing server closure through an adapter;
  - the world may start calls toward a task's `accept`;
  - the world's network admits or loses each attempt, and a lost attempt
    is sent again;
  - a call with no answer by its timeout fails;
  - the world may hold a task's call and answer or drop it later.
  Every decision is a trace line, and latencies come from the seeded
  network stream.
- **A callback envelope:** the break, the three resets and the probe, by
  their IronAFS names. It is the simulator's own encoding, since 5.1.3
  and 5.5 mark every layout MISSING.
- **The fileserver sends breaks, resets and probes on demand.** Forged
  calls come from the network's own address, and the cell can lose the
  first attempts of a kind of call.
- **A14 as 5.8 states it.** A break that never reaches its client makes
  that client's next call wait for a reset. If no reset reaches it, the
  call is dropped.
- **Two invariant checks of O45, point 3:** continuity after a failed
  break, and break order at in-process and out-of-process bindings.
- **A model front end:** its own task applies epoch advances, and
  discards stale replies, one item per step.
- **Trace format 3:** this branch adds kinds of line after part 1's move
  to 2.
- **Shared code with the client: none.** Part 1's check that
  `ironafs-sim` depends on no client codec crate still covers it.
- **Authorship.** `claude-code:claude-opus-5-5` wrote the original
  change, test first. `codex:gpt-6.3-astra` adapted it to the merged
  scheduler and wrote both reuse fixes. Neither Anthropic nor OpenAI
  held a required review seat.

### Merge of main

At `896770d1`, the branch merged `dfb62f42` into `e5f51b87`.
The merge kept the landed scheduler's clock, waits, teardown and
strict replay. `Setup::server` still calls `server_may_drop`. A
`World` adapter preserves the optional reply bytes, so dropping a
call remains distinct from replying with zero bytes. The cell keeps
part 1's UUID move refusal and zero-call busy handling. Callback
scenarios use `boot_deadline` and `pause`. Task requests and callback
answers share the scheduler's latency calculation.

The callback and hold records and the `Arrive`, `Answer` and `Expire`
events move the trace format from 2 to 3 under the `VERSION_LINE`
rule. The sample scenarios emit the same events as before.

Left on #96: the test strategy's additions (M2a-76), which move as the
issue says.

## Decisions

Made by the controller on the implementer's questions:

- **The trace version moves to 3.** The two parts land separately, so
  each new kind of line gets its own move, by the rule `VERSION_LINE`
  states.
- **The network's own address.** A forged call is started by
  `sim.forge` sent to `NETWORK`, an address no server holds. That keeps
  part 1's rule that bytes to an absent server are dropped unread.
- **Reset before the answer.** This is the model's way of telling a
  client that a break was lost (A14): the client's next call is held
  until a reset has reached it, and is dropped if none does.
  - The reset is the one mechanism the sources name for a server to
    tell a client of a loss (the capabilities draft, §6.1).
  - Which reply or code a real server uses is A14's open question,
    answered by the test cell's case TC2.
  - So this is the model's choice pending TC2, not a wire fact, and no
    abort code is invented.

## Rounds

GLM held the required class I seat. Round 1 ran read-only on
2026-11-21 UTC. Round 2 followed the merge of `main`. It used the class I
default in [workflow §2](../workflow.md), `glm-5.3` high, departing from
the owner's standing preference for `glm-5.4`. The owner authorised
DeepSeek to check the consistency verdicts at peak, a departure from
the off-peak rule. Its role was a second-family check. The lanes
reported no quota headroom figures.

| Round | Range | Seat | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|---|
| 1, review | `e62f61f..4ab48e5` | glm | glm-5.3 (calibrated on IronAFS, #48) | high | PASS, 3 minor, 5 uncertain | not reported |
| 2, review and whole-change read | `dfb62f42..896770d1` | glm | glm-5.3 | high | PASS, 0 findings, 5 uncertain | not reported |
| 2, consistency verdicts | `dfb62f42..896770d1` | deepseek | deepseek-flash | default | 2 major, 4 minor (uncalibrated on IronAFS) | not reported |
| Fix 1, re-read | `896770d1..951e8395` | glm | glm-5.3 | high | PASS, 0 findings | not reported |
| Fix 1, verification | `896770d1..951e8395` | deepseek | deepseek-flash | default | F1–F6 fixed, one further finding W1 (uncalibrated on IronAFS) | not reported |
| Fix 2, re-read | `951e8395..29a40cb5` | glm | glm-5.3 | high | PASS, 0 findings | not reported |
| Fix 2, verification | `951e8395..29a40cb5` | deepseek | deepseek-flash | default | W1 fixed, no further findings (uncalibrated on IronAFS) | not reported |

### Whole-change read

**INSPECTED.** GLM read the change from target base
`dfb62f42e8e2e747cd9a2a0eb1189952ab86df72` to PR head
`896770d15c5aced5b7df9df91f3eec0e7cf6192d`. The base was the merge's
second parent, so the candidate squash tree was the head's tree,
`721ac301bed390204009a33e3c605dd9a5aa7ea9`. **PASS.**

The substantive diff covered 33 paths under `crates/ironafs-sim/`.

- In `src/`, the files were `child/tests.rs`, `model.rs`,
  `replay/tests.rs`, `sched.rs`, `sched/task.rs`, `sched/tests.rs`,
  `trace.rs` and `trace/tests.rs`.
- In `src/model/`, they were `callback.rs`, `cell.rs`, `check.rs`,
  `envelope.rs`, `front.rs` and `fs.rs`, each with its `tests.rs`,
  plus `types.rs`.
- In `tests/`, they were `it/callbacks.rs`, `it/main.rs`, `it/models.rs`,
  `it/support.rs` and the eight golden traces listed below.

The other two paths were this record and `docs/reviews/README.md`.
With the same target base, the candidate trees for the two fixes were
`7d13926fdea80fca229af219be13d71afad60624` at `951e8395` and
`46772a34ea4c56d574bb0209cb694a941c870d28` at
`29a40cb5bfe1e24f854fd05a631a50fe71c9df07`. The whole-change PASS
covers the merge. GLM read each subsequent diff separately. The fixes
consolidate helpers and fixtures while preserving the tested behaviour.
The final consistency pass covers both. No fresh whole-change read of
the second fix head is recorded.

## Findings

### Round 1

- **Minor, fixed (`995c18f`):** origin: pre-existing; kind:
  correctness. A failed reset dropped the held calls only if the
  fileserver itself had started that reset. So a reset started by a
  scenario dropped nothing when it failed. And with two resets in
  flight, the first failure dropped the calls even if the other reset
  then succeeded.
  - The server now counts the resets in flight per client, whoever
    started them. A held call waits on any of them. The calls are
    dropped only once every reset in flight has failed.
  - The two new tests failed first.
- **Minor, fixed (`2c51afa`):** origin: pre-existing; kind: consistency
  between parts. The world path copied the cell's serving policy for
  envelope bytes instead of sharing it.
  - Both paths now call one function. Only the hold depends on the
    path.
  - A test compares the two paths on fifteen inputs, with a server up
    and down. It failed against a copy changed on purpose before the
    refactor, and passes after.
- **Minor, fixed (`d7c7910`):** origin: pre-existing; kind: missing
  mechanism. The scheduler's guard against a world releasing a call it
  never held had no test.
  - The test failed with the guard removed.

Of GLM's five uncertain items:

- Two noted that the lane could not run the tests or read the issue.
  The evidence below, and the pull request's map of each acceptance
  item to its scenario, cover them.
- One asked whether the golden fixtures are deterministic across
  targets. The version-3 fixtures differ from part 1's in their version
  line only, and CI's Ubuntu run checks the Linux set.
- One asked whether the scenarios' timing works for every seed. Each
  scenario's trace assertions show it does, for seeds 1 to 3: every
  attempt lost, the expiry, then the hold, the reset and the reply, in
  that order.
- One noted that a task could build a simulator `Incoming` it never
  accepted. Tasks are the code under test, and the client will reach the
  scheduler only through the simulator's `Rpc` adapter. So this is a
  limit below, not a defect.

Round 1 stopped after the three minors were fixed and recorded. The
merge of `main` prompted the whole-change read in round 2.

### Round 2

GLM raised no findings. Its five uncertainties led to no code change.

1. The seat could not run Cargo. The implementer's build, replay,
   nextest and Clippy runs are recorded below.
2. GLM compared the golden files by inspection. Only the version line
   changed. Both sets were generated on macOS, leaving a native Linux
   comparison open.
3. The timing argument covers the tested seeds 1 to 3. The network
   latency is at most 5 ms, the retry interval 1 s and the timeout 5 s.
   The scenarios check the resulting order for those seeds only.
4. `Cell::serve_bytes` maps a hold to no reply. A cell installed as a
   `server_may_drop` closure would never be polled for outgoing or
   forged calls. `serve_in` installs `CellWorld`, so callback scenarios
   use the path that polls and releases held calls.
5. The public fields of `Incoming` let a task construct an unaccepted
   call or answer twice. `respond` checks for a live push, and only
   the first answer or expiry can settle it. GLM checked this by
   inspection. The hardening remains in the limits below.

### Second-family check

DeepSeek found six reuse problems in the first consistency pass.
All six were present in the original branch at `e5f51b87`, before the
merge. The first fix, `951e8395`, addressed each one.

- **F1, major** (origin: pre-existing, kind: missing reuse).
  `CellWorld::cell` copied the lock and poison recovery in
  `scenario::lock`. It now calls that helper, as do scheduler
  `Shared::lock` and both supervisor trace locks. Condition-variable
  waits keep their own recovery.
- **F2, major** (origin: pre-existing, kind: missing reuse).
  The front end copied the same step. `Shared::stream` and the
  break-order check in `run_front_end` now call `scenario::lock`.
- **F3, minor** (origin: pre-existing, kind: missing reuse).
  `tests/it/callbacks.rs` defined another `lock`. The test-only simulator
  now exposes `scenario::lock` so the integration binary can import it.
- **F4, minor** (origin: pre-existing, kind: consistency between parts).
  The callback and model tests each ran their own determinism loop.
  Both call `support::deterministic`. It runs a fresh scenario twice
  per seed for seeds 1 to 3, checks both runs succeeded and ended
  with `end ok`, compares traces and returns seed 1's first result.
  The model tests still check for `world reply c0` on each seed.
- **F5, minor** (origin: pre-existing, kind: missing reuse).
  The check tests repeated the cell tests' `FS2`. Both import the
  address from `model::fixtures`.
- **F6, minor** (origin: pre-existing, kind: missing reuse).
  The check and front-end tests each repeated the cell tests' `fid()`.
  All three now use `fixtures::small()`, the same file as in the
  fileserver tests.

The check counted both `fid` rows under F6. The other verdict
corrections concerned the cross-binary departures below and two
world-path tests. Those tests exercise the down-server, malformed
envelope and unread-drop cases through `World::serve`. They are new
tests alongside the byte-path cases.

GLM passed the first fix. DeepSeek verified F1–F6 and found one more
copy in the regenerated pass.

- **W1, fixed in `29a40cb5`** (origin: pre-existing, kind: missing reuse).
  `tests/it/callbacks.rs` and `tests/it/models.rs` both defined
  `Shared = Arc<Mutex<Cell>>` in the same binary at `e5f51b87`.
  Both now import the one alias from `tests/it/support.rs`.
  GLM passed the second fix. DeepSeek verified W1 and found no
  further wrong verdict in the regenerated rows.

### Convergence

Neither seat reported a blocker. GLM reported no majors in either
review or either re-read. Its round 1 correctness finding was fixed
before the merge. DeepSeek's major count went from two to zero at
the first verification and stayed there at the second. Both fixes
introduced zero findings. W1 was an earlier copy missed on the first
pass. The findings stayed within reuse and consistency. No confirmed
correctness or contract finding remains open.

## Correction to the #126 record

The [landed record](2026-11-21-m2a-96-simmodels.md#consistency-pass)
stands as written. At `a5243cb0`, 25 rows marked `[new]` had a top
candidate scoring at least 100. The pass missed identical fixtures in
`src/model/{cell,fs}/tests.rs` and `tests/it/models.rs`, including the
same file under `fid` and `small`. The scores also picked up distinct
`cell` builders and `fetch64` helpers. The unit helper runs a request
and the integration helper constructs one.

In `951e8395` the unit tests share one `#[cfg(test)]` module,
`src/model/fixtures.rs`. **Named departure.** The integration binary
links the library without `cfg(test)`. Under rules 15 and 20 it keeps
one copy in `tests/it/support.rs` so these fixtures stay out of the
public API. The eleven pairs are `VL`, `FS1`, `FS2`, `GIB2`, `GIB4`,
`ME`, `PEER`, `small`, `big`, `lookup` and `status_call`. The cell
builders keep their different file sizes and server layouts. Both
integration builders call `support::file_server`.

## Limits

- The client side of the scenarios is a toy written in the tests. The
  client's callback service and cache are M2a-27's and M2a-39's.
- At round 1 the keepalive specification was still to be written. The
  A14 run uses a status fetch as the client's call to the server.
- The network loses requests, never answers.
- The retransmission count, interval and timeout (3, 1 s, 5 s) are the
  model's own values: no specification states a server's.
- `ironafs_sim::sched::Incoming` has public fields. Making them private,
  so that only `accept` builds one, is a later hardening.

## Evidence

### Round 1

- At `4ab48e5` and at the fix head `d7c7910` with this record, all exit 0
  (EXECUTED, macOS 27, Apple silicon, 2026-11-21 UTC):
  - `cargo xtask check`;
  - `cargo nextest run --workspace --retries 0 --no-tests fail`, with 466
    and 470 tests passed;
  - `cargo test --doc --workspace`;
  - `cargo clippy --all-targets --workspace`, with no warnings.
- Red before green:
  - the scheduler's push tests, against stubs of `accept` and `respond`;
  - the callback envelope's tests, against stub decoders;
  - the fileserver's delivery and A14 tests, and the cell's world tests,
    against stubs;
  - the continuity, break-order and front-end tests, against stubs;
  - the seven scenarios: five against a cell hook that never starts a
    callback call, and the two front-end ones against a front end that
    returns at once;
  - the version-3 literals, before the constant moved;
  - the three fixes' tests, as above.
- The envelope's round-trip entries for the new simulator procedures
  were first seen failing only as a compile error.
- Each scenario runs twice per seed, for seeds 1 to 3, and asserts
  identical traces.

### Merge and fixes

**EXECUTED** offline on macOS arm64. The implementer ran the checks
on the working trees that became the commits below. Each nextest run
exited 0 and skipped the one supervisor subprocess fixture.

| Commit | Command | Passed |
|---|---|---:|
| `896770d1` | `cargo nextest run --workspace --retries 0 --no-tests fail --locked` | 2,160 |
| `951e8395` | `cargo nextest run --workspace --retries 0 --no-tests fail --locked` | 2,160 |
| `29a40cb5` | `cargo nextest run -p ironafs-sim --retries 0 --no-tests fail --locked` | 154 |

At all three commits `cargo clippy --all-targets --workspace --locked`
passed without warnings and `cargo fmt --all --check` passed. At the
merge and first fix, `cargo build --workspace --locked` and
`cargo --locked xtask check-seams` passed. At the merge,
`cargo test --doc --workspace --locked` passed 80 tests. All exited 0.

- At the merge, `golden_traces_match_the_committed_fixtures` failed
  first on the version 2 fixtures (exit 100). The documented
  `cargo run -q -p ironafs-sim -- run sample <seed>` generated both
  target sets for seeds 1 to 4 on macOS (eight exits of 0). The test
  then passed (exit 0). Only `VERSION_LINE` changed in each file.
- **Fix 1, F1–F6.** After expanding fixture calls and normalising
  formatting, all 72 affected test bodies matched the merge, including
  293 direct assertions. `cargo --locked xtask reuse-report --worktree`
  exited 0. Of 20 added rows, all 17 scoring at least 100 against a
  candidate matched fixtures across the two test builds. The
  pre-existing `Shared` aliases were outside that fix's added rows.
- **Fix 2, W1.** All function bodies and assertions matched `951e8395`
  byte for byte. `cargo --locked xtask reuse-report --worktree` showed
  two removals and one addition with no candidates. The same command
  with base `dfb62f42` found only the eleven named cross-binary copies
  in `tests/it` at scores of 100 or more. Both runs exited 0.

**EXECUTED** The maintainer's `cargo xtask check` passed at `951e8395`
and again at `29a40cb5` (exit 0 both times, macOS arm64, 2026-12-13).

## Consistency pass

Commit: 29a40cb5bfe1e24f854fd05a631a50fe71c9df07

**INSPECTED.** The `glm` seat resumed the round 2 session with
`glm-5.3` high. It covered the report in four parts and regenerated
part 4 after W1. The report for `dfb62f42..29a40cb5` used
`floor=40 cap=5`. Its 220 added and 70 changed definitions have
290 verdicts. GLM compared the scored candidates listed per row and
the corresponding items on `main`. For the regenerated part, GLM
compared candidates outside `ironafs-sim` by kind and context and
used DeepSeek's earlier checks without reopening those files.

DeepSeek checked the verdicts against the code and candidate sites,
verified the six fixes, raised W1 and then verified the alias move.
The final check covered the regenerated `tests/it` and `front.rs`
rows. The two families agreed on the eight `[new]` rows with a top
score of at least 100. Four are sibling `World` implementations of
`serve` or `admit`. `FrontEnd::default` delegates to its own constructor.
`Continuity::check` and `BreakOrder::check` have the same result shape
but report different invariants. `Reader::new` constructs the simulator's
envelope reader. The other constructors build different types.

Under `crates/ironafs-sim/` each pair below gives the definition's line
and its `cut` count at the reviewed commit. All other counts were zero.

- `src/model/callback.rs` 50→5, 60→23.
- `src/model/cell.rs` 157→4, 232→1, 251→60, 255→21, 261→2, 265→1, 274→3,
  292→13.
- `src/model/cell/tests.rs` 23→3, 196→1, 201→4, 255→3.
- `src/model/check.rs` 57→33, 67→22, 116→22.
- `src/model/envelope.rs` 335→4, 343→2, 444→61.
- `src/model/envelope/tests.rs` 102→1.
- `src/model/front.rs` 34→5, 96→8, 102→14, 108→24, 121→15, 129→70, 139→23,
  145→8, 187→59.
- `src/model/fs.rs` 174→59, 406→2, 418→2, 476→2, 529→23.
- `src/model/fs/tests.rs` 289→4, 376→6, 442→6, 484→3, 501→4, 516→3, 547→4,
  570→1.
- `src/model/types.rs` 372→27, 395→17.
- `src/sched.rs` 128→3, 136→2, 663→59.
- `src/sched/tests.rs` 48→4, 667→3, 684→2, 700→2, 704→2, 747→4, 828→1,
  847→1, 867→21, 870→2, 878→2.
- `src/supervisor.rs` 94→7.
- `src/trace.rs` 94→11, 98→27.
- `tests/it/callbacks.rs` 156→3, 182→4, 264→4, 356→2, 431→13.
- `tests/it/models.rs` 36→2.

The ten manual comparisons cover two module lists and eight fixtures.
In `src/model.rs`, `callback`, `check` and `front` sit with the cell and
fileserver modules. Only the unit tests see `fixtures`.
`tests/it/main.rs` registers `callbacks` alongside `models` in the same
integration binary. Under `tests/fixtures/golden/`, `aarch64-macos/` and
`x86_64-linux-gnu/` each contain `sample-1.trace`, `sample-2.trace`,
`sample-3.trace` and `sample-4.trace`. They match the seeds in
`scenario::SCENARIOS`. Each pair is byte-identical and differs from
`main` only in the version line.

In `src/model/envelope.rs`, naming the lifetime of `Reader<'a>` moved
`take`, `array`, `u64`, `count`, `bytes`, `fid`, `kind`, `id`, `site`,
`status`, `promise` and `sync` without changing their bodies. Seven
removed rows belong to the old `Reader<'_>` implementation. The new
one exposes `end`, `u8`, `u32`, `i32`, `addr` and `fids` to its sibling
codec. Its private `results` also decodes the count of started calls.

The other 23 removed rows concern fixtures and the cell handle.
`src/model/cell/tests.rs` gave up `VL`, `FS1`, `FS2`, `fid`, `lookup`
and `status`. `src/model/fs/tests.rs` gave up `GIB2`, `GIB4`, `ME`,
`PEER`, `small` and `big`. Both use `model::fixtures`, with `small`
for `fid` and `status_call` for `status`. In `tests/it/models.rs`
the three addresses, two sizes, two client IDs, `small`, `big` and
`lookup` moved to `support.rs`. The two `Shared` rows removed by
fix 2 were in `models.rs` and `callbacks.rs`. Only the former existed
on `main`, so only that removal appears in the whole report. Both
modules use `support::Shared`.

The four declarations in `src/sched.rs` are `World::serve`, `admit`,
`settled` and `poll`. The scheduler calls them for requests, delivery
attempts, settlements and new work. The server closure and `CellWorld`
implement the same interface as the scheduler tests' `SharedWorld` and
`BadRelease`.

- [extends] crates/ironafs-sim/src/child/tests.rs:41 - run_streams_the_trace_and_passes	fn	1121..1380 | literal 2→3 in the existing assertion; no call added.
- [extends] crates/ironafs-sim/src/child/tests.rs:63 - replay_refuses_missing_wrong_version_partial_and_oversized_traces	fn	1880..2503 | refusal list extended with the now-wrong trace-2 input.
- [new] crates/ironafs-sim/src/model/callback.rs:24 - Reset	enum	969..1138 | no in-crate target; plain tag enum like types.rs's.
- [new] crates/ironafs-sim/src/model/callback.rs:35 - CbProc	enum	1196..1482 | mirrors types.rs Procedure's shape; nothing called.
- [new] crates/ironafs-sim/src/model/callback.rs:50 impl(CbProc) kind	fn	1527..1759 | classifier; the 43/40 `kind` candidates (events/xtask/config/os) are unrelated.
- [new] crates/ironafs-sim/src/model/callback.rs:60 impl(CbProc) name	fn	1799..2169 | matches the crate's name() vocabulary (catalogue/xtask at 80-81, trace EventKind::name); no call.
- [new] crates/ironafs-sim/src/model/callback.rs:73 - CbKind	enum	2236..2417 | fault-plan discriminator.
- [new] crates/ironafs-sim/src/model/callback.rs:84 - CbRequest	struct	2464..2696 | mirrors types.rs Request; separate codec by design.
- [new] crates/ironafs-sim/src/model/callback.rs:95 - CbAnswer	enum	2763..2944 | mirrors types.rs Answer.
- [reuses] crates/ironafs-sim/src/model/callback.rs:104 - encode_cb_request	fn	2983..3217 | calls envelope's shared Writer (addr/u32/u8) rather than duplicating it; the 65-score encode_request is a sibling, not a callee.
- [new] crates/ironafs-sim/src/model/callback.rs:113 - write_cb_proc	fn	3291..3745 | shared with envelope's SimForge arm; callers write_cb_proc←encode_cb_request and encode_request.
- [new] crates/ironafs-sim/src/model/callback.rs:132 - read_cb_proc	fn	3799..4270 | strict mirror of write_cb_proc; caller decode_request.
- [reuses] crates/ironafs-sim/src/model/callback.rs:153 - decode_cb_request	fn	4390..4711 | calls the shared Reader (new/u32/addr/end); decode_request is a sibling, not a callee.
- [reuses] crates/ironafs-sim/src/model/callback.rs:168 - encode_cb_answer	fn	4749..5035 | calls the shared Writer; encode_answer sibling only.
- [reuses] crates/ironafs-sim/src/model/callback.rs:185 - decode_cb_answer	fn	5153..5465 | calls the shared Reader; decode_answer sibling only.
- [new] crates/ironafs-sim/src/model/callback/tests.rs:15 - requests	fn	511..979 | fixture list; compared envelope/tests requests (80→55), a sibling, not a call.
- [new] crates/ironafs-sim/src/model/callback/tests.rs:36 - every_request_and_answer_round_trips	fn	981..1326 | compared envelope/tests round-trip twins (70/55), style only.
- [new] crates/ironafs-sim/src/model/callback/tests.rs:47 - every_truncation_and_a_trailing_byte_are_refused	fn	1328..2169 | compared envelope/tests decode_rejects_truncated_and_trailing (52).
- [new] crates/ironafs-sim/src/model/callback/tests.rs:72 - an_unknown_tag_and_a_count_past_the_bytes_are_refused	fn	2171..2889 | compared envelope/tests decode_rejects_unknown_tags (56).
- [new] crates/ironafs-sim/src/model/callback/tests.rs:87 - each_procedure_has_its_specification_name	fn	2891..3296 | pins 5.1.2 names; no equivalent to call.
- [extends] crates/ironafs-sim/src/model/cell.rs:29 - Cell	struct	1014..1629 | five new fields (pushes, next_token, forged, forged_answers, faults) beside the old ones.
- [new] crates/ironafs-sim/src/model/cell.rs:48 - Origin	struct	1739..1837 | events syslog Origin (40) unrelated.
- [new] crates/ironafs-sim/src/model/cell.rs:138 impl(Cell) drop_callbacks	fn	4635..4768 | fault-plan setter in the set_down style; calls nothing.
- [new] crates/ironafs-sim/src/model/cell.rs:145 impl(Cell) forged_answers	fn	4864..4981 | accessor beside file_server.
- [extends] crates/ironafs-sim/src/model/cell.rs:150 impl(Cell) reaches	fn	5061..5266 | one NETWORK arm; `reserved` candidate noise.
- [extends] crates/ironafs-sim/src/model/cell.rs:157 impl(Cell) serve	fn	5333..6410 | NETWORK forge branch prepended, old routing untouched; callers below.
- [reuses] crates/ironafs-sim/src/model/cell.rs:194 impl(Cell) serve_bytes	fn	6731..6958 | body is now a match over Cell::serve_envelope — the one shared policy (fix 2c51afad).
- [new] crates/ironafs-sim/src/model/cell.rs:205 impl(Cell) serve_envelope	fn	7249..8066 | the extracted policy; calls reaches, decode_request, encode_answer and FileServer::serve_call; Closure::serve (42) is the scheduler analogue, not a callee.
- [new] crates/ironafs-sim/src/model/cell.rs:228 - NETWORK	const	8262..8307 | reserved all-zero address, documented.
- [new] crates/ironafs-sim/src/model/cell.rs:232 - PUSH_ATTEMPTS	const	8444..8477 | model-own value; abi-const candidates unrelated.
- [new] crates/ironafs-sim/src/model/cell.rs:236 - PUSH_INTERVAL	const	8575..8634 | model-own value.
- [new] crates/ironafs-sim/src/model/cell.rs:240 - PUSH_TIMEOUT	const	8751..8809 | model-own value.
- [new] crates/ironafs-sim/src/model/cell.rs:246 - CellWorld	struct	9019..9075 | Arc<Mutex<Cell>> newtype.
- [new] crates/ironafs-sim/src/model/cell.rs:251 impl(CellWorld) new	fn	9127..9225 | Arc-clone constructor; generic-new candidates noise (crypto `started` included).
- [reuses] crates/ironafs-sim/src/model/cell.rs:255 impl(CellWorld) cell	fn	9231..9299 | body now calls crate::scenario::lock (scenario.rs:166) — the ds-findings fix — instead of its own poison copy; SharedWorld::settled (43) noise.
- [reuses] crates/ironafs-sim/src/model/cell.rs:261 impl(World,for,CellWorld) serve	fn	9334..9450 | body delegates to Cell::serve_envelope; the 80s are sibling impls.
- [new] crates/ironafs-sim/src/model/cell.rs:265 impl(World,for,CellWorld) admit	fn	9456..9777 | faults-map lookup only; Closure::admit and siblings are not callees.
- [reuses] crates/ironafs-sim/src/model/cell.rs:274 impl(World,for,CellWorld) settled	fn	9783..10470 | calls decode_cb_answer (MARSHALLING fallback) and FileServer::settled to route settlement.
- [reuses] crates/ironafs-sim/src/model/cell.rs:292 impl(World,for,CellWorld) poll	fn	10476..11849 | composed of calls to FileServer::take_outgoing/take_released and encode_cb_request; sibling polls at 80-83 are not callees.
- [extends] crates/ironafs-sim/src/model/cell.rs:334 - serve_in	fn	12064..12166 | rewired to call Setup::world with CellWorld::new instead of a server_may_drop closure.
- [extends] crates/ironafs-sim/src/model/cell/tests.rs:23 - cell	fn	978..1665 | fixture swap only: add_file(fid())→fixtures small(); cell build otherwise unchanged.
- [extends] crates/ironafs-sim/src/model/cell/tests.rs:47 - request	fn	1667..1861 | client ClientId(0)→fixtures ME; body unchanged.
- [extends] crates/ironafs-sim/src/model/cell/tests.rs:58 - requests_reach_the_server_and_service_they_name	fn	1863..2807 | status()→fixtures status_call() substitutions; assertions unchanged.
- [extends] crates/ironafs-sim/src/model/cell/tests.rs:84 - a_down_server_drops_every_request_until_it_is_back	fn	2809..3246 | same substitution, assertions unchanged.
- [extends] crates/ironafs-sim/src/model/cell/tests.rs:98 - a_moved_volume_is_served_by_its_new_server_and_refused_as_moved_by_the_old	fn	3248..4193 | same substitution, assertions unchanged (UUID-refusal case intact).
- [extends] crates/ironafs-sim/src/model/cell/tests.rs:138 - envelope_bytes_are_answered_or_dropped	fn	4816..5232 | same substitution, assertions unchanged.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:174 - shared	fn	6163..6231 | Arc-new-Mutex fixture helper; xtask `shared` candidates noise.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:178 - bytes_from	fn	6233..6456 | encode_request fixture; from_bytes candidates unrelated.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:189 - reply	fn	6458..6652 | Served→Answer helper; sched Run::reply and front/tests reply are unrelated namesakes.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:196 - started	fn	6654..6745 | Started-answer fixture helper; crypto `started` noise.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:201 - the_world_holds_a_lost_clients_call_until_its_reset_is_answered	fn	6747..8518 | world-level A14 walkthrough; integration twin at 50.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:255 - a_forged_call_is_pushed_by_the_network_and_no_server_hears_its_answer	fn	8520..9401 | unit twin of the callbacks scenario (67).
- [new] crates/ironafs-sim/src/model/cell/tests.rs:281 - callback_faults_lose_the_attempts_they_name_for_their_kind_and_client	fn	9403..10570 | fault-plan case; siblings are its own twins.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:308 callback_faults_lose_the_attempts_they_name_for_their_kind_and_client admitted	closure	10218..10359 | local fixture closure.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:317 - the_world_drops_calls_to_a_down_server_and_answers_garbage_with_a_marshalling_abort	fn	10572..11037 | re-covers part 1's down/marshalling cases through the world path.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:331 - the_world_drops_bytes_to_an_absent_or_down_server_unread	fn	11039..11479 | the unread-drop policy restated for the world path (65 twin).
- [new] crates/ironafs-sim/src/model/cell/tests.rs:344 - only_the_network_address_forges_and_it_serves_nothing_else	fn	11481..12308 | NETWORK exclusivity case.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:347 only_the_network_address_forges_and_it_serves_nothing_else forge	closure	11627..11739 | local fixture closure.
- [new] crates/ironafs-sim/src/model/cell/tests.rs:376 - the_world_and_the_bytes_path_serve_alike	fn	12476..14056 | the two-path equivalence test added with the serve_envelope extraction.
- [new] crates/ironafs-sim/src/model/check.rs:18 - CONTINUITY	const	550..596 | terminal-label const, paired with BREAK_ORDER.
- [new] crates/ironafs-sim/src/model/check.rs:21 - BREAK_ORDER	const	649..693 | sibling of CONTINUITY.
- [new] crates/ironafs-sim/src/model/check.rs:25 - Since	enum	762..973 | two-state tracker.
- [new] crates/ironafs-sim/src/model/check.rs:36 - Continuity	struct	1189..1301 | Default-derive checker.
- [new] crates/ironafs-sim/src/model/check.rs:43 impl(Continuity) break_failed	fn	1393..1497 | candidates 40-noise.
- [new] crates/ironafs-sim/src/model/check.rs:48 impl(Continuity) call_completed	fn	1568..1729 | candidates 40-noise.
- [new] crates/ironafs-sim/src/model/check.rs:57 impl(Continuity) read	fn	1892..2161 | the xtask/os `read` candidates are file reads, unrelated.
- [new] crates/ironafs-sim/src/model/check.rs:67 impl(Continuity) check	fn	2251..2371 | returns the shape sched::Setup::check_each_step takes; vocabulary-level, no call; BreakOrder::check sibling at 105.
- [new] crates/ironafs-sim/src/model/check.rs:74 - Binding	enum	2434..2745 | xtask seams Binding (40) is a different concept with a coincidental name.
- [new] crates/ironafs-sim/src/model/check.rs:87 - BreakOrder	struct	2901..3095 | no equivalent.
- [new] crates/ironafs-sim/src/model/check.rs:96 impl(BreakOrder) effective	fn	3203..3397 | Settings::effective unrelated.
- [new] crates/ironafs-sim/src/model/check.rs:103 impl(BreakOrder) submitted	fn	3500..3755 | sibling of effective, not a call.
- [new] crates/ironafs-sim/src/model/check.rs:116 impl(BreakOrder) check	fn	3852..4015 | same Check-shape vocabulary; Continuity::check sibling at 105.
- [new] crates/ironafs-sim/src/model/check/tests.rs:11 - a_stale_read_under_trust_passes_until_the_next_completed_call	fn	343..1026 | checker case; siblings are its own twins.
- [new] crates/ironafs-sim/src/model/check/tests.rs:33 - a_completed_call_before_any_failure_allows_nothing_new	fn	1028..1386 | sibling case.
- [new] crates/ironafs-sim/src/model/check/tests.rs:45 - a_reply_submitted_after_its_break_is_effective_breaks_the_order	fn	1388..1892 | sibling case, both bindings.
- [new] crates/ironafs-sim/src/model/check/tests.rs:58 - a_break_effective_at_one_binding_does_not_bind_the_other	fn	1894..2205 | sibling case.
- [extends] crates/ironafs-sim/src/model/envelope.rs:38 - encode_request	fn	1356..3644 | four Sim arms added; the SimForge arm calls write_cb_proc rather than duplicating the layout.
- [extends] crates/ironafs-sim/src/model/envelope.rs:139 - decode_request	fn	4066..6128 | symmetric arms calling read_cb_proc.
- [extends] crates/ironafs-sim/src/model/envelope.rs:211 - encode_answer	fn	6166..8742 | one Started arm.
- [extends] crates/ironafs-sim/src/model/envelope.rs:332 - Writer	struct	9472..9525 | body unchanged; visibility widened to pub(super) so callback.rs shares this one writer.
- [new] crates/ironafs-sim/src/model/envelope.rs:335 impl(Writer) into_bytes	fn	9545..9609 | named-constructor convention (Encoded/Reply into_bytes at 80); candidates are other types, no call.
- [extends] crates/ironafs-sim/src/model/envelope.rs:339 impl(Writer) u8	fn	9615..9689 | body unchanged; pub(super) only.
- [extends] crates/ironafs-sim/src/model/envelope.rs:343 impl(Writer) u32	fn	9695..9799 | body unchanged; pub(super) only; sibling-method candidates.
- [extends] crates/ironafs-sim/src/model/envelope.rs:347 impl(Writer) i32	fn	9805..9909 | body unchanged; pub(super) only.
- [extends] crates/ironafs-sim/src/model/envelope.rs:370 impl(Writer) addr	fn	10418..10494 | body unchanged; pub(super) only; candidates 40-noise.
- [extends] crates/ironafs-sim/src/model/envelope.rs:380 impl(Writer) fids	fn	10636..10783 | body unchanged; pub(super) only.
- [departure] crates/ironafs-sim/src/model/envelope.rs:441 - Reader	struct	12446..12485 | widened to pub(super) with a named lifetime; the fuse wire Reader candidate is a client codec the envelope deliberately shares nothing with (recorded rule).
- [new] crates/ironafs-sim/src/model/envelope.rs:444 impl(<,'a,>,Reader,<,'a,>) new	fn	12513..12589 | constructor added because the field went private; the 140/100 candidates (xdr Borrowed*, time Registration) are other types, per ds-findings' check.
- [new] crates/ironafs-sim/src/model/envelope.rs:462 impl(<,'a,>,Reader,<,'a,>) end	fn	13025..13204 | re-add of the removed Reader<'_> end, body verbatim, visibility widened.
- [new] crates/ironafs-sim/src/model/envelope.rs:470 impl(<,'a,>,Reader,<,'a,>) u8	fn	13210..13329 | re-add of the removed twin; Writer::u8 scored 40, not a call.
- [new] crates/ironafs-sim/src/model/envelope.rs:475 impl(<,'a,>,Reader,<,'a,>) u32	fn	13335..13447 | re-add of the removed twin.
- [new] crates/ironafs-sim/src/model/envelope.rs:479 impl(<,'a,>,Reader,<,'a,>) i32	fn	13453..13565 | re-add of the removed twin.
- [new] crates/ironafs-sim/src/model/envelope.rs:502 impl(<,'a,>,Reader,<,'a,>) addr	fn	14270..14370 | re-add of the removed twin.
- [new] crates/ironafs-sim/src/model/envelope.rs:514 impl(<,'a,>,Reader,<,'a,>) fids	fn	14592..14750 | re-add of the removed twin.
- [extends] crates/ironafs-sim/src/model/envelope.rs:591 impl(<,'a,>,Reader,<,'a,>) results	fn	16979..19273 | the removed results reader plus the Started arm.
- [extends] crates/ironafs-sim/src/model/envelope/tests.rs:16 - requests	fn	668..2550 | four Sim cases appended; callback/tests requests is the mirror sibling (55).
- [extends] crates/ironafs-sim/src/model/envelope/tests.rs:102 - answers	fn	2968..5066 | Started case appended; 40-scores are sibling fixtures.
- [departure] crates/ironafs-sim/src/model/fixtures.rs:9 - VL	const	328..376 | cross-binary copy of tests/it/support.rs VL (100): the integration test binary cannot import a cfg(test) module; a shared dev-crate would need sim's types and cycle, per ds-findings' G5 note.
- [departure] crates/ironafs-sim/src/model/fixtures.rs:11 - FS1	const	429..478 | same cross-binary boundary as VL; unit tests now share this one const.
- [departure] crates/ironafs-sim/src/model/fixtures.rs:13 - FS2	const	519..568 | same cross-binary boundary.
- [new] crates/ironafs-sim/src/model/fixtures.rs:15 - ABSENT	const	606..659 | no integration twin; unit-only.
- [departure] crates/ironafs-sim/src/model/fixtures.rs:17 - GIB2	const	682..719 | cross-binary copy of support.rs GIB2 (100).
- [departure] crates/ironafs-sim/src/model/fixtures.rs:19 - GIB4	const	743..780 | cross-binary copy of support.rs GIB4 (100); xtask MAX_BOUND noise.
- [departure] crates/ironafs-sim/src/model/fixtures.rs:21 - ME	const	808..852 | cross-binary copy of support.rs ME (100).
- [departure] crates/ironafs-sim/src/model/fixtures.rs:23 - PEER	const	905..951 | cross-binary copy of support.rs PEER (100).
- [departure] crates/ironafs-sim/src/model/fixtures.rs:26 - small	fn	990..1046 | same fid as support.rs small (140), cross-binary; now the one unit-side copy replacing five module-local ones.
- [departure] crates/ironafs-sim/src/model/fixtures.rs:31 - big	fn	1083..1137 | cross-binary copy of support.rs big (140).
- [departure] crates/ironafs-sim/src/model/fixtures.rs:36 - lookup	fn	1172..1285 | byte-equal to support.rs lookup (140), the cross-binary departure ds-findings named.
- [departure] crates/ironafs-sim/src/model/fixtures.rs:43 - status_call	fn	1333..1423 | byte-equal to support.rs status_call (140), same boundary.
- [new] crates/ironafs-sim/src/model/front.rs:34 - FRONT_CAP	const	1280..1312 | bounded cap citing C39; the 60-score caps in events/fuse/os are other crates' constants.
- [new] crates/ironafs-sim/src/model/front.rs:38 - Item	enum	1342..1963 | stream item; no candidate.
- [new] crates/ironafs-sim/src/model/front.rs:63 - Step	enum	2007..2220 | outcome record; no candidate.
- [new] crates/ironafs-sim/src/model/front.rs:74 - FrontStream	struct	2288..2392 | own ordered bounded deque; the scheduler's inboxes are internal.
- [new] crates/ironafs-sim/src/model/front.rs:81 impl(FrontStream) push	fn	2472..2650 | capped push; len twin (60) and Lexer::push are not callees.
- [new] crates/ironafs-sim/src/model/front.rs:90 impl(FrontStream) pop	fn	2686..2762 | deque pop; no candidate.
- [new] crates/ironafs-sim/src/model/front.rs:96 impl(FrontStream) len	fn	2795..2870 | accessor pair with is_empty; compared fuse ForgetBatch::len (80), vocabulary only.
- [new] crates/ironafs-sim/src/model/front.rs:102 impl(FrontStream) is_empty	fn	2907..2991 | same pair (ForgetBatch::is_empty 80); Replay::is_exhausted etc unrelated.
- [new] crates/ironafs-sim/src/model/front.rs:108 impl(FrontStream) close	fn	3081..3146 | sets the close flag; Shared::close (40) calls it, not the reverse.
- [new] crates/ironafs-sim/src/model/front.rs:115 - FrontEnd	struct	3210..3294 | applied epoch + compare flag.
- [new] crates/ironafs-sim/src/model/front.rs:121 impl(Default,for,FrontEnd) default	fn	3328..3376 | default-delegates idiom; Session/LimitConfig/Loud candidates are other types.
- [new] crates/ironafs-sim/src/model/front.rs:129 impl(FrontEnd) new	fn	3432..3558 | const constructor; the 80-score news are other types.
- [new] crates/ironafs-sim/src/model/front.rs:139 impl(FrontEnd) plant_no_compare	fn	3718..3796 | plant_* vocabulary shared with fs.rs plant_no_a14 (66); no call.
- [new] crates/ironafs-sim/src/model/front.rs:145 impl(FrontEnd) applied	fn	3836..3915 | accessor; events metrics accessors noise.
- [reuses] crates/ironafs-sim/src/model/front.rs:150 impl(FrontEnd) step	fn	3987..4720 | calls BreakOrder::effective and BreakOrder::submitted as it applies or writes each item.
- [new] crates/ironafs-sim/src/model/front.rs:179 - Shared	struct	4837..4929 | Arc<Mutex<FrontStream>> newtype; sched/child Shared are namesakes.
- [new] crates/ironafs-sim/src/model/front.rs:187 impl(Shared) new	fn	5005..5181 | Arc constructor taking the signal; candidates generic.
- [reuses] crates/ironafs-sim/src/model/front.rs:194 impl(Shared) stream	fn	5187..5280 | body calls crate::scenario::lock (scenario.rs:166), the ds-findings fix.
- [reuses] crates/ironafs-sim/src/model/front.rs:199 impl(Shared) send	fn	5355..5535 | calls FrontStream::push via stream() then TaskCx::raise; fs.rs send is a different seam.
- [reuses] crates/ironafs-sim/src/model/front.rs:208 impl(Shared) close	fn	5584..5686 | calls FrontStream::close then TaskCx::raise — its 40 candidate is the callee.
- [reuses] crates/ironafs-sim/src/model/front.rs:218 - run_front_end	fn	5919..7610 | calls scenario::boot_deadline, TaskCx::wait, FrontEnd::step, scenario::lock and TaskCx::op in the scenario-task loop shape.
- [new] crates/ironafs-sim/src/model/front/tests.rs:11 - reply	fn	400..524 | item fixture, twin of advance (83); uses fixtures small().
- [new] crates/ironafs-sim/src/model/front/tests.rs:19 - advance	fn	526..654 | twin of reply.
- [new] crates/ironafs-sim/src/model/front/tests.rs:28 - a_reply_older_than_the_applied_epoch_is_discarded	fn	656..1157 | front-end case; the 48-siblings are the checker tests it feeds.
- [new] crates/ironafs-sim/src/model/front/tests.rs:40 - without_the_comparison_a_stale_reply_is_written_and_the_order_breaks	fn	1159..1516 | plant-off counterpart (59 twin).
- [new] crates/ironafs-sim/src/model/front/tests.rs:50 - the_stream_is_ordered_and_bounded	fn	1518..1987 | FRONT_CAP case; no candidate.
- [new] crates/ironafs-sim/src/model/fs.rs:49 - Outgoing	struct	1993..2158 | id+request record; no candidate.
- [extends] crates/ironafs-sim/src/model/fs.rs:139 - FileServer	struct	4262..4965 | ten callback/A14 fields added.
- [new] crates/ironafs-sim/src/model/fs.rs:164 - Held	struct	5016..5142 | held-call record; fdpass/xdr Helds unrelated.
- [extends] crates/ironafs-sim/src/model/fs.rs:174 impl(FileServer) new	fn	5213..5901 | initialises the new fields only; generic-new candidates noise.
- [new] crates/ironafs-sim/src/model/fs.rs:334 impl(FileServer) data_version	fn	10514..10648 | scenario accessor in the promise_holders style.
- [new] crates/ironafs-sim/src/model/fs.rs:357 impl(FileServer) deliver_breaks	fn	11369..11916 | grouping logic; take_* twins at 45, not callees.
- [reuses] crates/ironafs-sim/src/model/fs.rs:375 impl(FileServer) reset	fn	12034..12158 | body delegates to FileServer::send (probe at 70 is the mirror, not a callee).
- [reuses] crates/ironafs-sim/src/model/fs.rs:382 impl(FileServer) probe	fn	12254..12362 | body delegates to FileServer::send; xtask probe unrelated.
- [new] crates/ironafs-sim/src/model/fs.rs:387 impl(FileServer) send	fn	12368..12948 | numbers and queues a call; front.rs Shared::send (42) is a different seam, not a callee.
- [new] crates/ironafs-sim/src/model/fs.rs:406 impl(FileServer) take_outgoing	fn	13010..13109 | mem::take drain; take_released twin (65), Counter::take unrelated.
- [new] crates/ironafs-sim/src/model/fs.rs:418 impl(FileServer) settled	fn	13587..14631 | the A14 settlement core; CellWorld::settled (47) calls it, not the reverse.
- [new] crates/ironafs-sim/src/model/fs.rs:449 impl(FileServer) reset_settled	fn	14726..15072 | in-flight counting; reset/probe siblings 66/40.
- [reuses] crates/ironafs-sim/src/model/fs.rs:463 impl(FileServer) release	fn	15135..15572 | answers each held call by calling FileServer::serve at release time; xtask release candidates unrelated.
- [new] crates/ironafs-sim/src/model/fs.rs:476 impl(FileServer) take_released	fn	15664..15776 | twin of take_outgoing (65).
- [new] crates/ironafs-sim/src/model/fs.rs:484 impl(FileServer) serve_call	fn	16036..16701 | the hold decision; calls serve/send on the unheld path, `reserved` candidate noise.
- [new] crates/ironafs-sim/src/model/fs.rs:511 impl(FileServer) delivered	fn	16807..16903 | accessor; os fdpass delivered unrelated.
- [new] crates/ironafs-sim/src/model/fs.rs:517 impl(FileServer) failed_breaks	fn	16981..17075 | accessor beside owed_breaks (60).
- [new] crates/ironafs-sim/src/model/fs.rs:523 impl(FileServer) lost_clients	fn	17149..17260 | accessor; candidates noise.
- [new] crates/ironafs-sim/src/model/fs.rs:529 impl(FileServer) plant_no_a14	fn	17412..17476 | plant_* vocabulary shared with front.rs plant_no_compare (66); vocabulary-level, no call.
- [extends] crates/ironafs-sim/src/model/fs.rs:548 impl(FileServer) answer	fn	18125..20759 | four Sim arms added to the dispatch; fuse InitReply::answer unrelated.
- [extends] crates/ironafs-sim/src/model/fs/tests.rs:20 - server	fn	838..1093 | FileServer::new(Addr([10,0,0,1]))→fixtures VL (same value); body otherwise unchanged.
- [extends] crates/ironafs-sim/src/model/fs/tests.rs:55 - fetch_status_returns_the_record_a_promise_and_records_the_holder	fn	1727..2587 | Procedure literals→fixtures status_call(); assertions unchanged.
- [extends] crates/ironafs-sim/src/model/fs/tests.rs:277 - a_busy_spell_answers_its_calls_then_ends	fn	8207..8553 | same substitution, assertions unchanged.
- [extends] crates/ironafs-sim/src/model/fs/tests.rs:289 - a_peer_write_bumps_the_data_version_changes_the_bytes_and_owes_breaks	fn	8555..9581 | same substitution, assertions unchanged.
- [extends] crates/ironafs-sim/src/model/fs/tests.rs:316 - a_write_past_the_end_of_u64_is_refused_and_changes_nothing	fn	9583..10064 | same substitution, assertions unchanged.
- [new] crates/ironafs-sim/src/model/fs/tests.rs:363 - peer_write	fn	10800..11023 | write fixture helper.
- [new] crates/ironafs-sim/src/model/fs/tests.rs:376 - owed_breaks_are_sent_on_demand_one_call_per_client	fn	11025..12135 | delivery test; siblings are its own twins plus the scenario (52).
- [new] crates/ironafs-sim/src/model/fs/tests.rs:412 - resets_and_probes_are_sent_on_demand	fn	12137..12796 | twin of the owed-breaks test (58).
- [new] crates/ironafs-sim/src/model/fs/tests.rs:442 - a_break_never_delivered_makes_the_next_call_wait_for_a_reset	fn	13010..14613 | core A14 case; its 55-62 twins are the follow-ons.
- [new] crates/ironafs-sim/src/model/fs/tests.rs:484 - a_reset_that_fails_too_drops_the_held_call_and_the_client_stays_lost	fn	14615..15329 | failure-side case.
- [new] crates/ironafs-sim/src/model/fs/tests.rs:501 - with_a14_planted_off_a_lost_break_is_forgotten	fn	15331..15864 | plant-off counterpart.
- [new] crates/ironafs-sim/src/model/fs/tests.rs:516 - simulator_procedures_start_deliveries_through_serve	fn	15866..16532 | serve-path twin of the delivery tests.
- [new] crates/ironafs-sim/src/model/fs/tests.rs:536 - the_data_version_is_readable_without_a_call	fn	16534..16890 | accessor test.
- [new] crates/ironafs-sim/src/model/fs/tests.rs:547 - lost_server	fn	16991..17264 | fixture composed of server() (66).
- [new] crates/ironafs-sim/src/model/fs/tests.rs:558 - a_scenario_reset_in_flight_stands_for_the_reset_a_held_call_waits_on	fn	17266..17738 | fix 995c18f1's case.
- [new] crates/ironafs-sim/src/model/fs/tests.rs:570 - held_calls_are_dropped_only_when_every_reset_in_flight_has_failed	fn	17740..18903 | fix 995c18f1's second case.
- [extends] crates/ironafs-sim/src/model/types.rs:242 - Procedure	enum	7165..9758 | four documented Sim variants.
- [extends] crates/ironafs-sim/src/model/types.rs:338 - ProcName	enum	9807..10588 | four names.
- [extends] crates/ironafs-sim/src/model/types.rs:372 impl(ProcName) name	fn	10660..11498 | four arms in the crate's name() vocabulary (84s); no call.
- [extends] crates/ironafs-sim/src/model/types.rs:395 impl(Procedure) name	fn	11553..12557 | four arms; CbProc::name sibling at 43.
- [extends] crates/ironafs-sim/src/model/types.rs:433 - Results	enum	13034..14417 | one Started variant.
- [extends] crates/ironafs-sim/src/model/vl/tests.rs:47 - lookup_by_name_returns_the_entry	fn	1251..1407 | inline lookup literal→fixtures lookup(); assertion unchanged.
- [extends] crates/ironafs-sim/src/model/vl/tests.rs:102 - a_move_is_seen_by_the_next_lookup	fn	2677..3056 | same substitution, assertions unchanged.
- [extends] crates/ironafs-sim/src/model/vl/tests.rs:113 - refused_and_file_service_procedures_are_unknown	fn	3058..3671 | same substitution, assertions unchanged.
- [extends] crates/ironafs-sim/src/model/vl/tests.rs:134 - a_zero_call_busy_spell_leaves_the_first_lookup_unaffected	fn	3673..3984 | same substitution; #126's zero-call case intact.
- [extends] crates/ironafs-sim/src/model/vl/tests.rs:146 - a_busy_spell_answers_its_calls_then_ends	fn	3986..4387 | same substitution, assertions unchanged.
- [extends] crates/ironafs-sim/src/replay/tests.rs:9 - TRACE	const	220..447 | version literal bump only.
- [extends] crates/ironafs-sim/src/scenario.rs:166 - lock	fn	5182..5307 | body unchanged, widened to pub: sched.rs:450, cell.rs:255, front.rs:195/253 and supervisor.rs now call this one helper instead of copying it.
- [new] crates/ironafs-sim/src/sched.rs:60 - Served	enum	2267..2537 | no in-crate call target; generalises the `Server` alias.
- [new] crates/ironafs-sim/src/sched.rs:72 - Push	struct	2665..3266 | no equivalent; model constants live in cell.rs.
- [new] crates/ironafs-sim/src/sched.rs:91 - Polled	struct	3330..3575 | no equivalent.
- [departure] crates/ironafs-sim/src/sched.rs:117 - Incoming	struct	4485..4652 | name-equal to ironafs-rx rpc.rs:152 Incoming but kept separate: ironafs-sim must not depend on a client codec crate (recorded rule); public fields noted as later hardening.
- [new] crates/ironafs-sim/src/sched.rs:125 - Closure	struct	4726..4749 | newtype over the `Server` closure.
- [new] crates/ironafs-sim/src/sched.rs:128 impl(World,for,Closure) serve	fn	4780..4907 | the old run_event inline closure logic moved in, not a call; CellWorld::serve (80) is a sibling impl, not a callee.
- [new] crates/ironafs-sim/src/sched.rs:132 impl(World,for,Closure) admit	fn	4913..4989 | always-true stub; the 140 candidate is BadRelease::admit (sibling impl), RateLimiter::admit unrelated.
- [new] crates/ironafs-sim/src/sched.rs:136 impl(World,for,Closure) settled	fn	4995..5060 | no-op stub; siblings, not callees.
- [new] crates/ironafs-sim/src/sched.rs:138 impl(World,for,Closure) poll	fn	5066..5128 | empty-Polled stub; siblings, not callees.
- [extends] crates/ironafs-sim/src/sched.rs:353 - Setup	struct	12424..12569 | one field retyped Server→Box<dyn World>.
- [extends] crates/ironafs-sim/src/sched.rs:384 impl(Setup) server_may_drop	fn	13539..13713 | body unchanged from main; row shifted by its neighbours, boxed-fn candidates noise.
- [new] crates/ironafs-sim/src/sched.rs:393 impl(Setup) world	fn	13866..13971 | setter shaped like server/server_may_drop beside it; calls nothing reusable.
- [reuses] crates/ironafs-sim/src/sched.rs:450 impl(Shared) lock	fn	15636..15709 | body now calls crate::scenario::lock (scenario.rs:166) instead of its own poison copy.
- [extends] crates/ironafs-sim/src/sched.rs:478 - Pending	struct	16272..16356 | Delivery field widened to Action.
- [new] crates/ironafs-sim/src/sched.rs:485 - Action	enum	16387..16769 | wraps the old Delivery plus three push actions.
- [new] crates/ironafs-sim/src/sched.rs:505 - LivePush	struct	16947..17066 | no equivalent.
- [extends] crates/ironafs-sim/src/sched.rs:513 - State	struct	17068..18357 | four new fields; xtask State (40) unrelated.
- [new] crates/ironafs-sim/src/sched.rs:602 impl(State) queue	fn	20236..20588 | event-insertion logic extracted from task.rs schedule_delivery; callers schedule_delivery, arrive, take_polled.
- [new] crates/ironafs-sim/src/sched.rs:616 impl(State) latency	fn	20643..20801 | latency draw extracted from schedule_delivery, now also called by take_polled.
- [new] crates/ironafs-sim/src/sched.rs:622 impl(State) inbox_signal	fn	20879..21164 | lazily allocates via the existing new_signal; callers accept and arrive.
- [new] crates/ironafs-sim/src/sched.rs:633 impl(State) take_incoming	fn	21281..21671 | dequeue-and-lower; caller accept.
- [extends] crates/ironafs-sim/src/sched.rs:663 impl(Run) new	fn	22171..23766 | initialises the new maps; generic-new candidates noise.
- [extends] crates/ironafs-sim/src/sched.rs:792 impl(Run) drive	fn	26674..29893 | captures `now` and passes it to run_event; rest unchanged.
- [extends] crates/ironafs-sim/src/sched.rs:1037 impl(Run) run_event	fn	36078..37667 | Action dispatch; Delivery arm keeps prior behaviour via deliver.
- [new] crates/ironafs-sim/src/sched.rs:1073 impl(Run) deliver	fn	37741..38484 | old run_event delivery body extracted, plus Hold; self-similarity with take_polled is structural.
- [new] crates/ironafs-sim/src/sched.rs:1096 impl(Run) reply	fn	38490..38776 | old reply block extracted; the 40-42 candidates are unrelated test helpers.
- [new] crates/ironafs-sim/src/sched.rs:1106 impl(Run) arrive	fn	38993..40231 | push admission/retry; calls State::queue; candidates structural.
- [new] crates/ironafs-sim/src/sched.rs:1141 impl(Run) take_polled	fn	40311..42159 | starts pushes, applies releases; calls State::queue and State::latency.
- [extends] crates/ironafs-sim/src/sched/task.rs:188 impl(TaskCx) call	fn	6258..7371 | scheduling now builds Action::Deliver; wait path unchanged.
- [new] crates/ironafs-sim/src/sched/task.rs:228 impl(TaskCx) accept	fn	7617..8455 | waits through the pre-existing TaskCx::wait on the inbox signal; fdpass accept unrelated.
- [extends] crates/ironafs-sim/src/sched/task.rs:259 impl(TaskCx) respond	fn	8639..9384 | calls the shared schedule_delivery path with an Answer action; FakeRun::respond is a stub.
- [reuses] crates/ironafs-sim/src/sched/task.rs:305 - schedule_delivery	fn	10272..10605 | now calls State::latency and State::queue instead of inlining both.
- [extends] crates/ironafs-sim/src/sched/tests.rs:48 - one_task_runs_to_its_end	fn	1456..2101 | literal 2→3 only.
- [new] crates/ironafs-sim/src/sched/tests.rs:648 - PushWorld	struct	22594..22779 | test fixture; no equivalent.
- [new] crates/ironafs-sim/src/sched/tests.rs:657 - SharedWorld	struct	22781..22849 | Arc<Mutex<PushWorld>> wrapper.
- [new] crates/ironafs-sim/src/sched/tests.rs:660 impl(SharedWorld) losing	fn	22874..23021 | constructor variant.
- [new] crates/ironafs-sim/src/sched/tests.rs:667 impl(SharedWorld) settled	fn	23027..23130 | assertion bookkeeping helper.
- [new] crates/ironafs-sim/src/sched/tests.rs:672 - push_to_zero	fn	23134..23365 | fixture builder.
- [new] crates/ironafs-sim/src/sched/tests.rs:684 impl(World,for,SharedWorld) serve	fn	23400..23892 | implements the new trait; the 140/80s are sibling impls, not callees.
- [new] crates/ironafs-sim/src/sched/tests.rs:700 impl(World,for,SharedWorld) admit	fn	23898..24006 | sibling impls only.
- [new] crates/ironafs-sim/src/sched/tests.rs:704 impl(World,for,SharedWorld) settled	fn	24012..24353 | sibling impls only.
- [new] crates/ironafs-sim/src/sched/tests.rs:713 impl(World,for,SharedWorld) poll	fn	24359..24584 | sibling impls only.
- [new] crates/ironafs-sim/src/sched/tests.rs:725 - caller_and_acceptor	fn	24782..25670 | two-task setup helper in the file's helper style.
- [new] crates/ironafs-sim/src/sched/tests.rs:747 - a_world_push_reaches_an_accepting_task_and_its_answer_settles_it	fn	25672..26762 | new behaviour, the file's trace-assertion style; siblings are its own twins.
- [new] crates/ironafs-sim/src/sched/tests.rs:764 a_world_push_reaches_an_accepting_task_and_its_answer_settles_it scenario	closure	26359..26455 | the file's run_with closure idiom.
- [new] crates/ironafs-sim/src/sched/tests.rs:774 - a_lost_attempt_is_retried_and_every_attempt_lost_expires_as_failed	fn	26764..27976 | sibling tests.
- [new] crates/ironafs-sim/src/sched/tests.rs:804 - a_held_call_is_answered_when_the_world_releases_it_and_dropped_on_none	fn	27978..29084 | sibling tests.
- [new] crates/ironafs-sim/src/sched/tests.rs:828 - a_push_no_task_accepts_expires_and_the_run_still_ends	fn	29086..29867 | sibling tests.
- [new] crates/ironafs-sim/src/sched/tests.rs:847 - a_late_respond_after_expiry_changes_nothing	fn	29869..30681 | sibling tests.
- [new] crates/ironafs-sim/src/sched/tests.rs:867 - BadRelease	struct	30750..30768 | unit-stub shape like Teardown/RefuseTerminal (vocabulary-level, per ds-findings).
- [new] crates/ironafs-sim/src/sched/tests.rs:870 impl(World,for,BadRelease) serve	fn	30802..30906 | minimal stub; siblings, not callees.
- [new] crates/ironafs-sim/src/sched/tests.rs:874 impl(World,for,BadRelease) admit	fn	30912..30988 | minimal stub.
- [new] crates/ironafs-sim/src/sched/tests.rs:878 impl(World,for,BadRelease) settled	fn	30994..31059 | minimal stub.
- [new] crates/ironafs-sim/src/sched/tests.rs:880 impl(World,for,BadRelease) poll	fn	31065..31215 | the stub returning the bad release.
- [new] crates/ironafs-sim/src/sched/tests.rs:889 - a_world_releasing_a_call_it_never_held_is_a_misuse	fn	31219..31797 | mirrors the *_is_a_misuse neighbours.
- [reuses] crates/ironafs-sim/src/supervisor.rs:94 - supervise	fn	3092..5485 | its two lock sites now call crate::scenario::lock; no other change.
- [reuses] crates/ironafs-sim/src/supervisor.rs:113 supervise read_trace	closure	3770..4244 | sink locking now via scenario::lock.
- [extends] crates/ironafs-sim/src/trace.rs:31 - VERSION_LINE	const	1263..1316 | value 2→3 under the constant's own rule, goldens in the same commit.
- [extends] crates/ironafs-sim/src/trace.rs:82 - EventKind	enum	2945..3282 | three variants added in enabled-list order.
- [extends] crates/ironafs-sim/src/trace.rs:94 impl(EventKind) ALL	const	3305..3387 | array grown in the same order; other ALL consts unrelated.
- [extends] crates/ironafs-sim/src/trace.rs:98 impl(EventKind) name	fn	3429..3679 | three match arms; follows the sibling How::name (84), not a call.
- [extends] crates/ironafs-sim/src/trace/tests.rs:135 - identities_ignore_metadata	fn	4011..4549 | literals 2→3 twice only.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:33 - Seen	type	1449..1488 | calls-log alias; the former Shared alias beside it moved to support.rs.
- [reuses] crates/ironafs-sim/tests/it/callbacks.rs:37 - cell	fn	1539..1660 | calls support::file_server instead of rebuilding the server (models.rs cell the slimmer twin, 122/115).
- [reuses] crates/ironafs-sim/tests/it/callbacks.rs:44 - ask	fn	1720..1954 | calls support::model_call, as models.rs ask does (63).
- [new] crates/ironafs-sim/tests/it/callbacks.rs:56 - version_of	fn	1956..2166 | status_of pattern from unit fs/tests (65), not callable cross-binary.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:65 - owe_a_break	fn	2290..2680 | poll-until helper calling this file's ask; daemon twin (40).
- [reuses] crates/ironafs-sim/tests/it/callbacks.rs:85 - service	fn	2864..3288 | calls TaskCx::accept/respond with decode_cb_request/encode_cb_answer around them.
- [reuses] crates/ironafs-sim/tests/it/callbacks.rs:95 - runs	fn	3290..3531 | calls model::cell::serve_in and sched::run; models.rs simulate analogue (40) is a sibling.
- [reuses] crates/ironafs-sim/tests/it/callbacks.rs:110 - deterministic	fn	3644..4320 | calls support::deterministic and scenario::lock; keeps first-run (cell, trace, seen) semantics.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:131 - on_demand	fn	4322..5104 | scenario body in the setup.task shape; forged twin (80).
- [new] crates/ironafs-sim/tests/it/callbacks.rs:156 - breaks_resets_and_probes_reach_the_callback_service_on_demand	fn	5106..6044 | scenario wrapper; unit twins 43-52.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:182 - forged	fn	6046..6637 | scenario body; on_demand twin (80).
- [new] crates/ironafs-sim/tests/it/callbacks.rs:203 - a_forged_break_reaches_the_service_and_no_server_hears_its_answer	fn	6639..7139 | scenario wrapper; cell/tests twin (67).
- [new] crates/ironafs-sim/tests/it/callbacks.rs:218 - a_dropped_break_is_retransmitted_and_arrives_once	fn	7141..8205 | retransmission scenario; a14 sibling (53).
- [new] crates/ironafs-sim/tests/it/callbacks.rs:249 - Toy	struct	8358..8452 | toy cache; no candidate.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:264 - a14_run	fn	9044..12759 | the A14 driver feeding Continuity via check_each_step; front_run twin (60).
- [new] crates/ironafs-sim/tests/it/callbacks.rs:356 - a14_every_retransmission_of_a_break_dropped_while_calls_succeed	fn	12761..14643 | A14-on case with trace-order assertions.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:396 - without_a14_a_stale_read_after_the_next_call_fails_the_continuity_check	fn	14645..15119 | plant-off counterpart.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:419 - daemon	fn	15543..17182 | daemon-side script calling this file's ask; owe_a_break twin (40).
- [new] crates/ironafs-sim/tests/it/callbacks.rs:431 daemon read	closure	15871..15950 | local closure; xtask abi/allowlist closures noise.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:483 - front_run	fn	17184..18396 | front-end driver; a14_run twin (60).
- [new] crates/ironafs-sim/tests/it/callbacks.rs:514 - the_front_end_applies_an_advance_on_its_own_step	fn	18398..20160 | step-order assertions via trace::ops.
- [new] crates/ironafs-sim/tests/it/callbacks.rs:560 - a_front_end_that_skips_the_comparison_or_a_late_in_process_reply_breaks_the_order	fn	20162..20646 | both plant directions in one test.
- [reuses] crates/ironafs-sim/tests/it/models.rs:36 - cell	fn	1319..1909 | server build replaced by a call to support::file_server; entry contents unchanged.
- [reuses] crates/ironafs-sim/tests/it/models.rs:59 - ask	fn	2018..2319 | body now delegates to support::model_call (callbacks ask twin 63).
- [extends] crates/ironafs-sim/tests/it/models.rs:89 - simulate	fn	2826..3466 | failure/terminal asserts moved into the runner; returns (Outcome, state); called only via support::deterministic.
- [reuses] crates/ironafs-sim/tests/it/models.rs:105 - deterministic	fn	3554..3951 | calls support::deterministic, keeping the per-seed " world reply c0 " check via check_trace.
- [extends] crates/ironafs-sim/tests/it/models.rs:143 - vl_lookups_follow_a_move_and_an_offline_server_drops_its_calls	fn	4730..6860 | literals→support status_call/lookup; assertions unchanged, UUID-refusal move case intact.
- [extends] crates/ironafs-sim/tests/it/models.rs:201 - fs_serves_status_data_and_a_refused_inline_bulk_leaves_bulk_status	fn	6862..9389 | same substitution, assertions unchanged.
- [extends] crates/ironafs-sim/tests/it/models.rs:317 - a_busy_server_answers_busy_then_serves	fn	11012..11931 | same substitution, assertions unchanged.
- [new] crates/ironafs-sim/tests/it/support.rs:24 - Shared	type	813..855 | the one shared alias this round extracted: models.rs and callbacks.rs now import it instead of each defining a copy; an alias defines, it calls nothing.
- [new] crates/ironafs-sim/tests/it/support.rs:65 - deterministic	fn	2166..2878 | the extracted twice-per-seed runner; asserts failure None, terminal end ok and byte-identical traces; crypto/xtask candidates noise.
- [new] crates/ironafs-sim/tests/it/support.rs:69 deterministic run	closure	2318..2560 | the runner's per-seed inner closure.
- [departure] crates/ironafs-sim/tests/it/support.rs:89 - VL	const	2912..2960 | cross-binary copy of model/fixtures.rs VL (100): a cfg(test) module is not importable from the integration binary; a shared dev-crate would cycle (ds-findings, G5).
- [departure] crates/ironafs-sim/tests/it/support.rs:91 - FS1	const	3013..3062 | same boundary as VL.
- [departure] crates/ironafs-sim/tests/it/support.rs:93 - FS2	const	3103..3152 | same boundary.
- [departure] crates/ironafs-sim/tests/it/support.rs:95 - GIB2	const	3175..3212 | same boundary.
- [departure] crates/ironafs-sim/tests/it/support.rs:97 - GIB4	const	3236..3273 | same boundary.
- [departure] crates/ironafs-sim/tests/it/support.rs:99 - ME	const	3301..3345 | same boundary.
- [departure] crates/ironafs-sim/tests/it/support.rs:101 - PEER	const	3398..3444 | same boundary.
- [departure] crates/ironafs-sim/tests/it/support.rs:104 - small	fn	3483..3539 | same fid as unit fixtures small (140), cross-binary.
- [departure] crates/ironafs-sim/tests/it/support.rs:109 - big	fn	3600..3654 | cross-binary copy of fixtures big (140).
- [departure] crates/ironafs-sim/tests/it/support.rs:114 - lookup	fn	3689..3802 | byte-equal to fixtures lookup (140), cross-binary.
- [departure] crates/ironafs-sim/tests/it/support.rs:121 - status_call	fn	3850..3940 | byte-equal to fixtures status_call (140), cross-binary.
- [departure] crates/ironafs-sim/tests/it/support.rs:127 - file_server	fn	3981..4284 | parameterised twin of unit fs/tests server (74): different shape (big_length argument), same cross-binary boundary.
- [reuses] crates/ironafs-sim/tests/it/support.rs:137 - model_call	fn	4362..4896 | calls envelope encode_request/decode_answer, scenario::boot_deadline and TaskCx::call; boot_in (60) is style only.
