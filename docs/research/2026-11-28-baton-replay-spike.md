<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Spike: a two-task baton scheduler and two-process replay

**This is a spike.** It ships nothing and no IronAFS crate holds its code.
Its code is not in the repository; if it is ever merged, it is under the
draft-specification exception ([specs README](../specs/README.md),
"Status": "Code that implements a `draft` specification does not merge,
except a spike that says so and is not shipped"). It answers the first part of the seams and scheduling
specification's section 13, Q11, and does not close it (section 5 below).
Labels follow this directory's [README](README.md). Section and point
numbers without a document name are those of
[seams-and-scheduling.md](../specs/seams-and-scheduling.md).

## 1. The question

Q11 asks that, before operation code is written on the seams, "the
scheduler and strict replay run on a minimal scripted operation with a
planted failing schedule, which must reproduce from its seed (10.5,
point 5)". If replay cannot be made byte-identical, ADR 0004 C3's trigger
fires ("the M2a simulator cannot replay a failing schedule from its seed").

## 2. What was built

A throwaway binary crate outside the repository, depending by path on
`ironafs-time` (the `Rng` trait) and `ironafs-test-support` (`SeededRng`).
Nothing else.

- **Tasks.** Two task threads, spawned with a stated stack size
  (256 KiB), ids 0 and 1 assigned before each spawn (5.6, points 1 and 4).
- **Hand-off protocol** (5.6, point 4), under one scheduler mutex: per
  task a grant count, a seen count and a state (starting, running,
  parked, ended); one holder field. The gate waits on the task's own
  condition variable until its grant count exceeds its seen count; a
  grant increments the count, sets the holder, notifies the task and
  waits until the holder is none; a yield parks, clears the holder and
  notifies the scheduler in one critical section, then waits as at the
  gate, re-checking the counts on every wake; the end runs the body in
  an unwind catcher, sets the task ended and clears the holder. Task code
  asserts it holds the baton.
- **Enabled list and choice** (5.6, points 5 and 6): tasks starting or
  parked, by id. Each decision draws 8 bytes from `SeededRng` seeded with
  the run's seed, takes their little-endian `u64` modulo the list's
  length, and logs the decision number, the whole list and the index. A
  one-entry draw is drawn and logged too.
- **The scripted operation**, on synthetic inputs only: each task reads a
  shared cell, yields, writes what it read plus one, yields, and ends.
  **The planted failing schedule** is the interleaving in which both
  tasks read before either writes: the end check "the cell is 2" fails as
  a lost update.
- **Trace:** text lines in a fixed form (a version line with the seed,
  each decision, each task event, a terminal event), written to standard
  output at the end. No time, address, thread id or host value enters it.
- **A replay command,** narrower than 5.6, point 11's strict replay: it
  reads the decision records from a trace, feeds the logged indices,
  compares each decision's enabled list with the record during the run,
  treats a decision past the end of the log or records left unused as a
  divergence, and compares the replayed trace with the original byte for
  byte at the end only, not after every step.
- **Control:** a flag that writes the process id into one task event, so
  the two-process comparison is shown to catch a host value.
- **Tests:** an integration test that runs every case as a child process
  of the built binary.

Source SHA-256, the evidence this record keeps: `main.rs`
`4223731f77b97a60044d3a008dbabc6126cd7bd58ef67d2bd39520334a44b580` and
the test `d87a4fa0b8462d32dc55769d05f7e48744901be29e9d3ac1f6c3598f0bfdd73c`.
The manifest names the two crates by path, with no revision. MISSING:
the lockfile is not kept with this record (its SHA-256 was
`589359debfec8c2dab3b6c1c72f77b76e5d839d6d249818dff97c1c23c3087e9`), and
no check recorded which revision the path dependencies' checkout was at
when the spike was built (section 3 gives the reported build base).

## 3. Results

EXECUTED on 2026-11-28, arm64 macOS 27.2.1, toolchain `rustc 1.100.0
(0ef1bc386 2026-11-09)`, `cargo 1.100.0 (3acc79c0c 2026-11-05)` (the
repository's pin), target `aarch64-apple-darwin`, release and dev
profiles. Reported build base: `d665f3a`, as reported, with the
dependency checkout's verification MISSING (section 2).

1. **Seed sweep** (`spike71 sweep 256`, in one process, so not evidence
   of determinism): 126 lost-update outcomes and 130 successful outcomes.
   First failing seeds: 0, 6, 7, 8; first passing: 1, 2, 3, 4. The sweep
   counts outcomes only, not interleavings.
2. **Two-process replay of the failing seed.** `spike71 run 0`, run twice
   as separate processes: both exit 1, both traces end
   `end FAIL lost-update cell=1`, `cmp` finds them identical, SHA-256
   `443b464d9dcbef8cb860ad1635eed13b0c5d1495dc8349a47b80507d7da85e3b`
   (427 bytes) for each. The trace:

   ```text
   spike71 trace v1 seed=0
   decision 0 enabled [t0,t1] pick 1 -> t1
   t1 read 0
   t1 yield after-read
   decision 1 enabled [t0,t1] pick 0 -> t0
   t0 read 0
   t0 yield after-read
   decision 2 enabled [t0,t1] pick 1 -> t1
   t1 write 1
   t1 yield after-write
   decision 3 enabled [t0,t1] pick 0 -> t0
   t0 write 1
   t0 yield after-write
   decision 4 enabled [t0,t1] pick 1 -> t1
   t1 end
   decision 5 enabled [t0] pick 0 -> t0
   t0 end
   end FAIL lost-update cell=1
   ```

3. **Repetition.** 200 separate processes of `spike71 run 0` gave one
   SHA-256, the one above. For every seed 0 to 255, two separate
   processes gave identical traces: 0 mismatches. The dev-profile binary
   gave the same bytes for seed 0.
4. **A different seed passes.** `spike71 run 1` exits 0 and ends
   `end ok cell=2`.
5. **The replay command.** `spike71 replay` of seed 0's trace exits 1 and
   prints the original bytes exactly. The same trace with its last
   decision record removed is refused as a divergence (exit 3).
6. **The control is caught.** Two processes of
   `spike71 run 0 --plant-host-read` differ (`cmp`: line 6).
7. **Tests.** `cargo test` and `cargo test --release`: 4 passed, 0
   failed (`failing_seed_reproduces_byte_identically_in_two_processes`,
   `a_different_seed_passes`,
   `strict_replay_of_the_failing_trace_matches`, which runs the replay
   command, not strict replay,
   `planted_host_read_breaks_two_process_replay`). The test finds its
   failing and passing seeds by running the binary, so it does not
   hard-code the seed stream.

**Finding** (EXECUTED, items 2 to 6): on this target and toolchain, a
thread-per-task baton scheduler with a seeded choice gave the same trace
bytes in separate processes for one seed, a planted lost update
included (a cross-process determinism check); and the replay command
reproduced that trace from its decision log, with the narrower checks
of section 2. This is not strict replay as 5.6, point 11, defines it.
C3's trigger is about the M2a simulator, and this spike leaves it
untested.

## 4. What carries into the simulator

INFERRED from the results:

- The hand-off protocol of 5.6, point 4 (gate, grant, yield, end, with
  the counts) is enough for two tasks to keep exactly one runner; task
  code asserting the baton never failed.
- The schedule stream can be `SeededRng`'s byte stream; drawing 8 bytes
  per decision, a one-entry draw included, keeps the stream aligned with
  the decision log. The modulo draw has a bias the simulator may replace;
  the replay claim does not depend on it.
- Logging the whole enabled list per decision is what lets a replay stop
  at the first differing decision rather than at the end.
- The two-process comparison needs its control: without one, a passing
  comparison does not show that a host value would have been caught.

## 5. What the spike does not show (MISSING)

Q11 stays open. These are met under a reviewed seams contract, or by a
spike merged under the draft-specification exception, one that says it
is a spike and is not shipped:

- **No seam in the loop.** The operation calls no `Clock`, `Rpc` or
  `Disk`, and no yield point of 5.6, point 3: its yields are explicit.
  Virtual time, step cost, deadlines and the mandatory deadline timers
  (5.6, points 6 and 7) are not exercised.
- **The hand-off cases of 10.5, point 6** are not planted: a grant
  before the gate is possible but not forced, there are no spurious
  notifications, no lost-wake case, no task ending during shutdown, no
  panic in a task, no watchdog, and no race between a task and a world
  event.
- **The replay plants of 10.5, point 5:** the one that ran is a log one
  record short, which the spike rejected. Not run: a changed chosen
  entry, a changed unchosen entry with the same length and choice, a
  changed reply byte, a log with one record extra, a seam error carrying
  an operating-system message, and a host read past the lint. Separately,
  a host-value control ran (the process id, out of the tree, where no
  lint applies); it is not that plant.
- **No fairness rule, no world events, no crash or restart** (5.6,
  points 6 and 8).
- **The trace is text, not the canonical encoding** of 5.6, point 11(c),
  and there is no error vocabulary. No golden fixture is committed.
- **The replay command compares the trace at the end,** not after every
  step; a divergence exits the process without tearing tasks down.
- **One target only** (`aarch64-apple-darwin`). Replay is claimed per
  target triple (section 13, Q7); the other targets are not run.
- **No race witness** (5.6, point 6): the sweep counts outcomes, and no
  order is read from a named critical window.
- The Rust panic and unwinding behaviour the simulator relies on
  (section 13, Q16) is not tested: no task panics.
