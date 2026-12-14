<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #278: XDR production dependency declaration check

## Approved decision and independent design review

The maintainer selected zero production dependencies for XDR, with its
existing development dependency allowed. ADR 0004 C3.1 sets the purity
requirement, C4.1 permits eligible pure workspace edges in general, and
C4.4 separately limits what pure crates can reach. XDR's rule covers
normal and build declarations, including target-specific, optional and
renamed declarations.

The base was `121265617d2ab9ff4247c4301160169f836f089c`. GLM 5.4 high
timed out on the first draft without a verdict. DeepSeek Flash high
confirmed the proposed mechanism, then verified the closure of seven
clarifications on the specification rows, fixture assertions and the
scope of the diagnostic. The maintainer approved the reviewed design
with SHA-256
`37bc5386ba09fe9cc05038cf53a02a8706bf9fe5d1efab90dc4876c35939f01a`.

## Consistency and scope

- `crates/xtask/src/deps.rs` extends the existing declaration check and
  diagnostic. Both policies share Cargo's declaration reader and the
  manifest path. Existing all-kinds and graph behavior is preserved.
- `crates/xtask/src/deps/self_test.rs` uses the existing fixture loader
  and production checker. The old third-party case uses another pure
  crate because XDR would now also trigger the new declaration rule.
- `crates/xtask/src/deps/tests.rs` verifies the same all-kinds violation
  with its explicit scope. The graph-only allowed shape is unchanged.
- `crates/ironafs-xdr/Cargo.toml` changes only its comment.
  `docs/specs/xdr.md` sections 3, 5.1, 9 and 10.6 align the declared
  guarantee, the graph rule and the standard-library restriction with
  their checks. No wire layout or XDR runtime code changes.

## Executed evidence

These runs were on macOS on December 3, 2026.

- Pinned base, `cargo test --locked --offline -p xtask graph_violations_pass_the_allowed_shape`:
  one passed. The graph alone accepts an ordinary XDR dependency on
  `ironafs-time`. A disposable workspace confirmed that Cargo metadata
  preserves target-scoped, optional and renamed declarations and
  distinguishes development dependencies.
- Before the checker change, `cargo --locked xtask check-deps --self-test`
  reached the direct normal plant after the clean XDR fixture passed, and
  reported zero violations instead of the expected one.
- Candidate `9619bb23f12f4b4877cfaf9460cf2f4c0204882f` passed
  `cargo --locked xtask check`. This includes 1,465 workspace tests, zero
  skipped, 57 doc tests, REUSE and cargo-deny. The dependency self-test
  passed the clean fixture and five controls, and caught 153 planted
  cases. The XDR tests verify the development control and five production
  declaration shapes. The older all-kinds control checks the original
  diagnostic.
- `cargo clippy --all-targets --workspace -- -D warnings` and strict
  `cargo doc --locked -p xtask --no-deps` passed. Strict workspace
  rustdoc link errors in unchanged FUSE and XDR source were reproduced
  at the pinned base. Workspace doc tests passed.
- `git diff --check` and the outgoing candidate secret scan passed.

## Candidate review

Review range:
`121265617d2ab9ff4247c4301160169f836f089c..9619bb23f12f4b4877cfaf9460cf2f4c0204882f`.

| Seat | Served model and effort | Result |
|---|---|---|
| First code review and consistency pass | GLM 5.4 high | Pass, zero findings after resuming the same session from its turn limit. |
| Second code review | DeepSeek Flash high | Pass, zero findings after resuming the same session from its turn limit. |
| Security review | GLM 5.4 max | Pass, zero findings. |

The controller reconciled the five changed paths and their changed sites
with the first code review's inventory. The read-only seats did not
execute tests. Both dependency commands run in the existing CI lint job.
The check trusts Cargo's manifest parse; Cargo failure or malformed
metadata fails the check. The current dependency statement describes the
manifest, and the XDR-specific policy covers production declarations.

The security review left artifact dependencies as an uncertainty. A
disposable fixture used a renamed binary artifact build dependency on a
non-host target. The pinned stable Cargo rejected the manifest because
`-Z bindeps` is required. With that option on the installed nightly, the
same metadata command reported the artifact dependency as a build
declaration. This check would reject that kind if Cargo admitted it.

The first code review identified a cross-reference to the live section 3
rule in section 5.1 that still used the old wording. Commit
`c16a3f5bb9132b95ead5ceb52a9b94938e1a4ef3` aligns that sentence with the
production dependency guarantee. GLM 5.4 high verified the
documentation-only range and passed with zero findings.

Written by codex:gpt-6.2-sol for the maintainer.
