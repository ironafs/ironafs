<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The texts after the first mount on real servers (#591)

Class P: this changes what the project says about itself. Part of [#591](https://github.com/ironafs/ironafs/issues/591). No code changes.

- Base: `main` at `320c4958aeffcf58366b208f91a2a8218d084cb7`
- Reviewed texts: `09e9d6df31040e0de9fe49a5ba8f02a1b40b6573`
- `claude-code:claude-opus-5-6`, the controller, wrote all of the text. Google wrote none of it and holds the one required seat.

## What changes

- `AGENTS.md`, `README.md` and open question Q6 of `docs/specs/first-read-only-mount.md` say that one read-only test mount has run on real servers, and what it showed. The facts are in the [run report](https://github.com/ironafs/ironafs/issues/591#issuecomment-8141336560).
- `README.md` lists every client crate with what it holds today. Four were missing and four entries were out of date.
- Sentences that the run or landed code had overtaken are corrected in the mount page (the runner, 5.14), `docs/specs/testing.md` (the simulator) and `CONTRIBUTING.md` (the design phase is over).
- The conditions for a further run are those of 5.11 and ADR 0015, as before.

## Rounds

`gemini:gemini-4-neon-high`, uncalibrated on IronAFS for documentation.

| Round | Head | Verdict |
|---|---|---|
| 1 | `5d003b4a` | FAIL 0/4/9, SECURITY FAIL |
| 2 | `d332dea6` | FAIL 0/1/2, SECURITY FAIL |
| 3 | `09e9d6df` | PASS 0/0/0, SECURITY PASS |

The counts are blocker, major and minor. All sixteen findings were confirmed against the code and pages.

- **Round 1.** The new Q6 named only two of the conditions for a further run. That was a fault of this change. The simulator's entry claimed too much. The others were older sentences that no longer held.
- **Round 2.** One sentence of the repaired Q6 could be read as opening ADR 0015's rows 3 to 7 inside the lab. It now says that they hold as written. Two README sentences were imprecise.
- **Repaired in part, with the reviewer's knowledge:** `CONTRIBUTING.md` no longer says "design phase", but does not invite more code contributions. That is the maintainer's decision.

The reviewer had the reduced table of the run. It could not check the date, the built commit or the kind of server, which the table does not name; the controller took them from the run's own record.

## Evidence

EXECUTED at `09e9d6df31040e0de9fe49a5ba8f02a1b40b6573` on macOS Arm64: `cargo xtask check` ends with exit 0 (3643 passed, 3 skipped).
