<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review records

IronAFS is built with AI models from five families ([AI.md](../../AI.md)).
These records are the evidence of how each change was reviewed: which models
reviewed it, what they found, and what was done about the findings. Records
are redacted summaries: findings are listed one by one where it matters, and
some rounds group small fixes together. A refuted finding is recorded with
the evidence that refutes it.

## Finding a record

Records are named `YYYY-MM-DD-<slug>.md`, so the directory listing is in
date order. A record that reviews an issue names it (`#123`) in its
opening paragraph; `git grep -lw '#123' docs/reviews/` lists that issue's
records, with any record that only mentions it. Two early records name no
issue: `2026-11-19-research-refute-check.md` reviews #16 and
`2026-11-20-adr-0004-claims.md` reviews #20. Records of owner decisions,
errata, ADRs and probes may review no issue.

ADRs record their rounds in their own Review sections
([docs/adr/](../adr/README.md)). Companion reviews of probes or
evidence can also have a record here.

## The format

Use `YYYY-MM-DD-<slug>.md` for a review record. It lands in the same squash
commit as the change ([ADR 0002](../adr/0002-ai-use-and-attribution.md)). A
record that reviews an issue names it (`#123`) in its opening paragraph.
Each record lists:

- **every seat:** agent id, served model, effort and verdict, and for a
  GPT seat its route (the codex CLI or the API, `docs/workflow.md` §2);
- **a second seat that is not independent**: what `docs/workflow.md` §2,
  "The second seat", asks for;
- **every finding:** what it was, its `origin:` (pre-existing, or
  introduced by fix round N) and `kind:` (correctness, contract,
  consistency between parts, missing mechanism, or other), and whether it
  was fixed, refuted (with the evidence) or deferred (with where it is
  tracked);
- **every round:** each dispatch's quota headroom where the lane reports
  it (no cost figures), and "uncalibrated on IronAFS" beside each verdict
  from an uncalibrated pin ([workflow](../workflow.md) §2, "Model routing");
- **from round 3 on:** the convergence note ([workflow](../workflow.md) §3,
  step 7), and for each fix round past the second, the controller's
  request, its recommendation, the owner's answer with its date, and the
  controller's check of the updated note before that round;
- **every fix round:** each fix's acceptance evidence ([workflow](../workflow.md)
  §3, step 7);
- **a whole-change read** ([workflow](../workflow.md) §3, step 8): its pins
  (target base, pull request head, candidate squash tree), the files read,
  the verdict, and any basis for carrying it forward to a later candidate.

Records are written from the lanes' output and redacted: no paths outside the
repository, hostnames, cell names, keys or other projects. Raw transcripts are
not published, because they can contain secrets and personal data.

## Recording the consistency pass

Use a level 2 or 3 heading with the exact title `Consistency pass`. The
section ends at the next heading of the same or a higher level.
`Consistency pass backfill` is a separate title. Write the lines outside
code fences, as in this example.

```text
## Consistency pass

Commit: 0123456789abcdef0123456789abcdef01234567

- [reuses] crates/example/src/lib.rs:7 - read	fn	90..135 | Calls the existing decode helper.
```

Give exactly one `Commit:` line per section, with the reviewed commit's
40 lowercase hex digits. Use the pull request head or an ancestor.
The paths in [scope](../workflow.md#3a-reuse-and-consistency) must agree
at that commit and the head, and at their respective merge bases with
the pull request base. Record edits alone leave the pass current.

For each `added` or `changed` row, copy the three fields after the status
from `cargo xtask reuse-report <merge-base>..<commit>`. Keep both tabs in
`path:line owner name<TAB>kind<TAB>start..end`. Write one list item on
one line, with one of these labels and text after ` | `.

- `[reuses]` names the item reused and where it is used.
- `[extends]` names the item extended.
- `[new]` names the sites compared when no equivalent was found.
- `[departure]` names the difference and gives the reason.
- `[finding]` names the item to reuse or extend and gives the disposition.

Cover functions, constants, statics, types and named closures, even
when there are no candidates. You may split the pass across records.
Give each identity exactly one verdict across all sections in records
the pull request adds or modifies. CI refuses missing, duplicate or
unrelated verdicts. With no added or changed definitions CI requires
no record.

CI refuses `[new]` when that identity's highest score is **100 or more**.
Name and types alone reach 80. An equal name and initializer reach 100.
The threshold includes tests, doubles, simulators, fuzz targets and
sibling trait methods. Use `[departure]` to explain why separate
implementations are necessary. Below 100 or without hits, `[new]` still
needs a comparison. A low score can hide a partial copy.

Name the verdict writer and the verifier from a second family, chosen under
workflow §3, step 5.
Give both consistency pass pins from workflow §2. Refer to the single
list above for the identities each covered. The verifier checks each
label and reason against the pinned diff, code and full candidate report,
including rows without hits. A relabelled copy fails the actual-use check.
Record findings and corrections. Regenerate after scoped changes and
verify the final set including revised reasons. Missing coverage, an
unavailable seat or an open finding blocks finalisation. Apply §3 step 5's
exclusions and §2's embargo rule.

State which candidates each seat inspected. Give the report's floor and
cap and note any cut count by item. Account for the manual comparisons
in [§3a](../workflow.md#3a-reuse-and-consistency), including the sites
compared and the result. Use ordinary prose for manual, moved, removed,
declaration and context rows. Scores and counts guide the search.
