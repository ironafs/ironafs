<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The page of the first read-only mount (#90)

Class S. Part of [#90](https://github.com/ironafs/ironafs/issues/90). The page: [first-read-only-mount.md](../specs/first-read-only-mount.md).

- `claude-code:claude-opus-5-6` alone wrote the page, its repairs and this record. So the seats are GPT's and Gemini's. Both only read.
- No code changes. The page says in 5.14 which code is missing.

## What the page decides

It specifies the smallest mount with which a program can list a directory and read a file: Linux, one volume, one anonymous user, nothing kept as an answer from one request to the next. One thread serves it. What a reply gives away is recorded only after the kernel took the reply whole; if that is not certain, the mount ends. It is for isolated tests with model servers, whatever a measurement shows. Only another reviewed change can lift that.

## Rounds

Every seat read the repository, without tools that change it. `codex:gpt-6.2-sol` ran at `xhigh` through the Codex CLI. Counts are blocker/major/minor.

| Text | `codex:gpt-6.2-sol` | `gemini:gemini-4-neon-high` |
|---|---|---|
| an earlier design, with two serving threads | FAIL 4/11/3; security FAIL | FAIL 0/9/4; security FAIL |
| the present design, at `363f5762` | FAIL 3/10/2; security FAIL | FAIL 0/9/2; security FAIL |
| after repair 1, at `d112e19a` | FAIL 2/8/4; security FAIL | FAIL 0/3/1; security PASS |
| after repair 2, at `df030ad8` | FAIL 0/5/6; security FAIL | FAIL 0/1/0; security PASS |
| after repair 3, at `15646408` | FAIL 0/1/2; security FAIL | PASS 0/0/0; security PASS |
| after repair 4, at `c9699e6e` | FAIL 0/0/1; security PASS | PASS 0/0/0; security PASS |
| the last correction, at `8eeb4067` | PASS 0/0/0; security PASS | not asked again: one row of the tests changed |

These verdicts are uncalibrated on IronAFS, except that `gemini-4-neon-high` has passed a calibration for ordinary reviews of specifications (docs/workflow.md §2).

**The first design was given up.** Its two threads needed an order between the last check, the write and what other threads end, and a way to take back what a lost reply had given away. The reviews found no end of cases. With one thread, and with recording after the write, both questions are gone.

**What the rounds changed most:**

1. Any result of a device write but the whole length ends the mount.
2. The last check comes after the encoding, and an error can take the place of the held reply, for the same request.
3. A small privileged parent mounts and unmounts, and an unprivileged child serves. The parent refuses to mount where the mount could be seen outside.
4. A handle compares three known values of its volume's location. A missing value is neither a match nor a difference.
5. A destination outside the list of the test's servers is refused before anything is sent.
6. A server's abort ends its call and never its connection. Gemini asked to end the connection after every abort, GPT to keep it. ADR 0006, decision 1, point 5 (Firm) settles it.

**The last point** was minor: the test of a late abort did not say which error it expects. It is repaired, and GPT confirmed it. No finding is open.

**More than two repairs.** The present design had four, and the small one after the last reading. The counts fell each time, the last three readings found no blocker, and the last repair was of a few sentences.

## Consistency pass

The change is prose: `cargo xtask reuse-report` lists no definition. Both seats compared the page with the decisions and the pages that it names, and with the code that lands before it. The page departs from C39, point 2 (Working), and says so in 5.3. C15, point 2, and C18, point 7 (Firm) are not relaxed: the mount cannot keep them where users and sessions come and go, and so 5.11 keeps it to isolated tests.
