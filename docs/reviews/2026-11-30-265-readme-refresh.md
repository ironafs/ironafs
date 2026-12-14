<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The README describes what is on `main`

Class P, part of [#174](https://github.com/ironafs/ironafs/issues/174)
(outcomes 1 to 3), [PR #265](https://github.com/ironafs/ironafs/pull/265).
The change is `README.md` and `TRADEMARKS.md` only; the branch's other
commits are merges of `main`. Written by Claude Opus 5.5, with text from a
GLM 5.4 accuracy check of the earlier README kept in it, so neither family
holds a seat.

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| Review | `codex:gpt-6.2-sol` High, codex CLI, read-only, on a tracked-only clone | `eaab3eb..e634e44` | FAIL (uncalibrated on IronAFS): three majors, seven minors |
| Verification of fix round 1 | the same seat, a fresh session given its findings | `e634e44..c3e221f` | FAIL (uncalibrated on IronAFS): seven fixed; one major and two minors partly fixed |
| Verification of fix round 2 | the same seat, a fresh session given its open findings | `c3e221f..a9c531e` | PASS (uncalibrated on IronAFS): all three fixed, nothing introduced |
| Check of the identities sentence | the same seat, a fresh session | `a9c531e..a3d6e2f` | PASS (uncalibrated on IronAFS) |
| Review, second family | `deepseek:deepseek-flash` Max, read-only repository tools | `eaab3eb..c3e221f` | FAIL (uncalibrated on IronAFS): three majors |
| Verification | the same seat, a fresh session given its findings | `c3e221f..a3d6e2f` | PASS (uncalibrated on IronAFS): all three fixed, nothing introduced |

Quota headroom was not reported. Each lane log attests the served model,
the effort and the check code.

Before review, the controller checked the README's claims against the tree
at `27a9536` in a table of 81 rows (a Claude self-check, not a seat): 70
held, none was wrong, three were overstated and two had no tracked source.
All five were fixed in `e634e44`: the FUSE client's "experimental,
read-only" label is credited to Debian's package, the fuzzing exception
counts the nine crates it brings, the reviews line says what the records
hold, a Windows sentence says "is planned", and an unsourced sentence about
lowering the Rust minimum is dropped.

## Findings

All are of origin pre-existing (in the change under review) unless marked.

| Id | Seat | Severity | Kind | Finding | Disposition |
| --- | --- | --- | --- | --- | --- |
| G1 | GPT | major | correctness | The identities paragraph had a second login or batch job replace the token, without C41's condition (another identity in the same cell) and without the linked Windows sessions of one sign-in | Fixed in `c3e221f`, verified |
| G2 | GPT | major | correctness | The README presented the specifications' `draft` labels as the normal status of specifications whose code has landed | Fixed in part in `c3e221f`, which added a claim that promotion is unsettled (origin: introduced by fix round 1); that claim was removed in `10af078`, verified |
| G3 | GPT | major | correctness | Windows targets named by architecture only; `ironafs-os` admits only the MSVC triples, by exact target | Fixed in `c3e221f`, verified |
| G4 | GPT | minor | correctness | M2b listed without its prerequisite, a specification route for rxkad that meets ADR 0001 (O50 point 3) | Fixed in `c3e221f`, verified |
| G5 | GPT | minor | correctness | The FUSE codec said to decode every request; some opcodes are recognised and not decoded. The caching paragraph read as current behaviour | Fixed in part in `c3e221f`; the caching paragraph in `10af078`, verified |
| G6 | GPT | minor | correctness | The server target generalised to "OpenAFS servers"; O39 names the maintained 1.8 line, its exclusions and the interoperability suite | Fixed in `c3e221f`, verified |
| G7 | GPT | minor | correctness | The model table gave each family one fixed role | Fixed in `c3e221f`: a main role, with AI.md for the others, verified |
| G8 | GPT | minor | correctness | The trailer sentence stated a property of every commit, against the commit-message errata | Fixed in part in `c3e221f`; stated as merge policy with the errata linked in `10af078`, verified |
| G9 | GPT | minor | correctness | Contributors were not told where their sign-off goes | Fixed in `c3e221f`, verified |
| G10 | GPT | minor | correctness | The fuzz replay command lacked its `cargo-fuzz` prerequisite and its hosts | Fixed in `c3e221f`, verified |
| D1 | DeepSeek | major | correctness | As G5's caching paragraph, at `c3e221f` | Fixed in `10af078`, verified |
| D2 | DeepSeek | major | correctness | As G2's added claim, at `c3e221f` | Fixed in `10af078`, verified |
| D3 | DeepSeek | major | correctness | As G8, at `c3e221f` | Fixed in `10af078`, verified |

## Owner decisions and departures

- The logo is shown now, by URL from the website, through `<picture>` for
  light and dark themes: the owner's decision of 2026-11-29, a departure
  from #174's outcome 3, whose prerequisite (the website naming these URLs
  as stable in a committed file) is still pending on the website side.
  Both URLs answered 200 with `image/svg+xml` on 2026-11-29 and 2026-11-30.
- The identities sentence names the planned work and links
  [#275](https://github.com/ironafs/ironafs/issues/275), in the owner's
  wording of 2026-11-30.
- The second-family review was dispatched on the live worktree rather than
  a frozen clone, and `10af078` was pushed while it ran. Its transcript
  shows it read `README.md` before that push and compared against
  `c3e221f` explicitly, so the round stands; later lanes read frozen
  clones. It reached its turn limit once and was resumed in its own
  session before giving its verdict.
