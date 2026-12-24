<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Three specification corrections after the first file read (#56, #65)

Class S. Part of [#56](https://github.com/ironafs/ironafs/issues/56) and
[#65](https://github.com/ironafs/ironafs/issues/65). Three statements in the
draft specifications were contradicted by a real server
([record](2026-12-22-462-first-file-read.md#contradictions-found-earlier-not-by-these-runs)).
This change corrects them, and what depends on them. Both specifications stay
drafts, and nothing is coded from them.

## What changed

- **directory-format.md 5.4, point 13.** A volume's root directory may carry
  a `..` that names itself. The caller says whether the directory is a root,
  by comparing file ids, and no byte a peer controls establishes that. How the
  root's identity becomes known is MISSING (#80, Q6). Until it is settled, a
  real root with such a `..` is unreadable, which is the safe state.
- **vl-fs-read.md 5.4, point 11.** A site with an unnamed flag bit is no
  longer refused for ever. It is unusable, and counted, until Q8 has named or
  shown irrelevant every bit seen set on supported releases. Until Q8 names
  the version and release bits, no site qualifies and each lookup fails with
  `offline`. That is also the safe state.
- **vl-fs-read.md 5.1.3, point 6.** In a `vl.get_addrs` request the client
  sends each identity octet zero-extended, the only client form observed. In a
  reply it accepts only sign extension. That a server accepts the request form
  in this call is UNVERIFIED (Q8).

## Review

B, M and m are blockers, majors and minors. The text was written by
`codex:gpt-6.3-astra` (first draft) and `codex:gpt-6.2-sol` (all fixes), both
at xhigh. "Opus" is `claude-code:claude-opus-5-6`. "Mythos" is
`claude-code:claude-mythos-5-2`, the security seat. "Gemini" is
`gemini:gemini-4-neon-high`, inline and without tools. Every verdict is
uncalibrated on IronAFS: Neon's calibration does not cover the inline form.
Quota headroom was not collected. The seats follow the owner's routing
of 2026-12-22, which puts Claude and Gemini ahead of GLM.

| Round | Range | Verdicts (B/M/m) |
|---|---|---|
| 1 | `40cc7203..4a617399` | Opus PASS 0/0/5; Gemini FAIL 0/4/4 |
| Fix 1 verified | `4a617399..80c65242` | Gemini PASS 0/0/1, fixed at `7363e9ec` |
| Security | `40cc7203..7363e9ec` | Mythos PASS 0/0/4 |
| Fix 2 verified | `7363e9ec..26477cea` | Mythos PASS 0/0/0, with two wording notes |
| Whole-change read, fresh session | `40cc7203..26477cea` | Opus PASS 0/0/2, with one editorial note |
| Fix 3 verified | `26477cea..274a519d` | Mythos PASS 0/0/0; Opus PASS 0/0/0 |
| Final read | `40cc7203..274a519d` | Gemini PASS 0/0/1 |

### Findings

All were accepted. Except where noted, each was introduced by the first
draft and is fixed.

Round 1, where both reviewers raised points 1 and 2:

1. **Major; contract.** `is_volume_root` rested on a root file id that no
   cited passage supplies. #80 now owns it, and Q6 records it as MISSING.
2. **Major; contract.** The text did not say that no site qualifies before
   Q8. It now does, and S1, R6 and R20 are marked as waiting on Q8.
3. **Major; missing mechanism.** Contradictory release bits, and a release
   state shown only by the absence of a bit, were not covered. The first makes
   a site unusable. The second is a question in Q8 and reopens the rule.
4. **Major; correctness.** The limits of the evidence were incomplete. Both
   sections 12.1 now say that models read the recordings with the maintainer's
   permission while the written rule is still stricter, and that the record
   does not name the client's message.
5. **Minor; correctness.** "One server release" was the limit of other runs,
   and "the unnamed bit" implied one shared bit.
6. **Minor; contract.** A site that validly holds only other versions was
   counted as unusable.
7. **Minor; contract.** The two identity forms were not limited to this
   specification's messages.
8. **Minor; other.** Vector G11 asserted a tree walk that the decoder does
   not do.
9. **Minor; consistency between parts.** `callbacks.md` 5.5, point 3 refers
   to the identity encoding of `vl-fs-read.md` for what the client sends. It
   is outside this change and blocked by its own Q1. Deferred to #66.

The verification of fix 1 found that one line of 10.6 was narrower than S1
(minor; introduced by fix round 1; consistency between parts).

Security review:

1. **Minor; contract.** Unnamed bits were tolerated before the evidence
   supported it. Fixed by the rule above.
2. **Minor; contract.** The ban on peer-supplied root identity named only two
   sources. It is now general.
3. **Minor; consistency between parts.** The owner of the client's form in
   callback replies was not named.
4. **Minor; contract.** `site_unknown_flags` had no scope or bound.

Whole-change read and the notes on fix 2:

1. **Minor; introduced by fix round 2; consistency between parts.** It was
   unclear whether a site refused for an unnamed bit counts as unusable.
2. **Minor; contract.** The zero-extended request form had no stated reason.
3. **Editorial.** The threat table no longer named the wrong `.`, and a byte
   cap was described as a number of sites.

Final read:

1. **Minor; pre-existing; consistency between parts.** `vl-fs-read.md` 5.4
   says that its checks run in order, but point 11 selects and resolves sites
   before points 12 and 13 check the entry against the request. Not part of
   the three corrections. It stays open in #65.

### Third fix round

Two fix rounds were complete. The counts of blockers and majors were 4, 0 and
0. The two open minors were wording: one came from fix round 2, one from the
first draft. The controller asked for one more round, for wording only, and
recommended it. The owner answered on 2026-12-22: "specs: one more round". The
round changed those lines only.

### Whole-change read

- **Pins:** target base `40cc7203a4cd2e272ee785aab847cd1d0535f875`, head
  `26477cea07dab436fc6a28ceaeaf11078d3a7af6`, tree
  `a0b8fd859daff56c3c3cd5d9b4eade884fbd592d`.
- **Read:** both specifications in full, the index, and the passages of other
  specifications that they cite.
- **Carried forward** to head `274a519d10f88902ce27d0b3c7a6973b54dddbd2`,
  tree `65f6b85efd4928c1b396e4ef1e376b2d559ce4e5`: the same reviewer read the
  whole difference, which touches only the four corrected passages. This
  record is the only later file.

No definition in code was added or changed, so there is no consistency pass.

Written by claude-code:claude-opus-5-6 for the maintainer.
