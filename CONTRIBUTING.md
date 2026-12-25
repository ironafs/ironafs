<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Contributing

IronAFS is in its design phase, so the most useful contributions right now are
comments on the [decisions](docs/adr/README.md) and the
[research](docs/research/). Open an issue for design feedback or questions;
the maintainer routes any review it needs. Code contributions follow the
same path as the owner's own changes, described in
[docs/workflow.md](docs/workflow.md).

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).
Pull requests are reviewed with AI models from several vendors (see
[AI.md](AI.md)), so what you submit is sent to them for review.
Security problems go to [SECURITY.md](SECURITY.md), not to public issues.

## Pull requests

- Before you start on an issue, say so in a comment, so nobody else picks it
  up (`docs/workflow.md` §6). If you stop, comment again so it is free.
- One change per pull request. It is squash-merged: the PR title becomes the
  commit subject (short, lowercase), and the PR description becomes the
  commit body (what changed and why).
- For class P, S or R changes (`docs/workflow.md` §1), open an issue or a
  spec-only draft PR first. The maintainer arranges the required design or
  contract review before code is written.
- End the description with the trailer block from the PR template: `Class:`,
  `Assisted-by:` and `AI-Reviewed-by:` for each model review whose final
  verdict covers the change as it lands (ADR 0003, point 7).
  [AI.md](AI.md) explains each one.
- Put `Assisted-by:` on your branch commits too, and never
  `Signed-off-by:`: your sign-off goes in the description. If a model wrote
  an issue, a comment or a review you post, say so in a last line, such as
  `Written by <agent>:<model>.` (ADR 0003).
- Sign off with your own `Signed-off-by: Your Name <email>` line. It
  certifies the [Developer Certificate of Origin 1.1](https://developercertificate.org/)
  for your change. The owner's sign-off is added after yours at merge.

## Before each commit

Isolate the intended change and run `cargo xtask reuse-report --worktree HEAD`,
including for fixes. Rerun after edits. Check the full change against the
merge base too. Inspect matches and neighbours, trace callers even in
unchanged files, and give the command, base, comparisons and expected and
observed behaviour at each caller. Reuse equivalents or explain departures
in your handoff and pull request. A low score can miss a partial copy.

The controller checks this evidence against each commit. CI refuses
`[new]` at a top score of 100 or more. A second non-author family checks
every label and reason against the pinned code, diff and full report before
the record is final. See [the workflow](docs/workflow.md#3a-reuse-and-consistency)
for the two seats and the embargo rule.

## Before you open a pull request

`rustup` installs the pinned toolchain and targets from
`rust-toolchain.toml` on first use. Install [cargo-nextest](https://nexte.st/)
separately, then run `cargo xtask check`. Run `cargo xtask hooks install` to
opt in to the `pre-push` hook for a secret scan and the local checks, and the
`commit-msg` hook for branch commit trailers. Run it again to bring hooks it
installed earlier up to date. Use
`cargo xtask hooks install --force` to replace a hook that xtask did not
install, or that was edited since. This moves the existing hook to
`pre-push.xtask-backup` or `commit-msg.xtask-backup` in the hooks directory
and prints the backup path. The command refuses if that path is already in
use. Use `cargo xtask hooks uninstall` to remove the managed hooks. It
refuses a hook that was edited since.

The `pre-push` hook needs [gitleaks](https://github.com/gitleaks/gitleaks) on
`PATH` and refuses a push that sends commits or tags without it. It scans the
commits after the ones Git says the remote's updated refs hold, with their
messages, authors and committers, annotated tags and what a merge makes that
no parent holds, and refuses the push if it finds a secret or cannot finish.
Tracking branches are not trusted to say what the remote holds: a new branch
is scanned from its first commit, except for what the other refs of the same
push show the remote has. Take the secret out of the commits, and first revoke
one that was already pushed. If a finding in a file is not a secret, add the
fingerprint the hook prints to `.gitleaksignore`, with the reason. A finding
in what a merge makes has no fingerprint. A `gitleaks:allow` comment and a
`.gitleaks.toml` file have no effect. Outside merges, the scan does not read
files that Git treats as binary, and does not find a secret whose parts come
in different commits. It never looks for secrets in the names of files,
branches and lightweight tags, or in other commit headers such as a signature.

To run the checks individually, use the following commands.

- `cargo fmt` to apply formatting, or `cargo fmt --all --check` to check it.
- `cargo clippy --all-targets --workspace`, with
  `CARGO_BUILD_WARNINGS=deny`. If you touched code behind an OS `cfg`, run
  clippy with `--target` for Linux, macOS and Windows too.
- `cargo nextest run --workspace --retries 0 --no-tests fail` and
  `cargo test --doc --workspace`.
- `cargo xtask inventory` (optional) runs the same tests and compares them by
  name with `tests/inventory/`. Nothing enforces these lists yet, so they can
  lag behind the tests. `cargo xtask inventory update` adds the tests your
  machine lists. `target=<triple>` marks a test that only one target has, and
  `venue=hosted-setup` an ignored test that its CI job sets a runner up for.
  A test removed from a list gets a line at the end of
  `tests/inventory/removed.txt`:
  `<binary id> <test name> #<pull request> <reason>`.
- `cargo xtask lint-workflows actionlint shellcheck` checks every workflow.
  Append `--self-test` to exercise the same invocation on planted cases.
  The local batch skips these two runs if either tool is absent. CI requires
  both tools and verifies the pinned archives before use.
- `reuse lint` and `cargo deny check`. The local batch reports missing
  optional tools by name. CI requires both checks.
  A new dependency needs the owner's decision first (ADR 0001).
- `cargo xtask plant`, if you added or changed a guard on class S or R
  code: first add the guard's planted defect to `tests/planted-defects.txt`.
  The command works on a copy of your files. It runs the named tests first,
  then applies each defect whose test was green, alone, and at the end runs
  those green tests again without a defect. It fails unless every named test
  is green without its defect and turns red with it. It runs the build and the
  test again for each defect it applies, so the local batch runs only its
  `--self-test`.

## AI-assisted contributions

Welcome. Using a model is not a problem; hiding it is. Coding agents read
`AGENTS.md` (Claude Code through `CLAUDE.md`), which holds these rules in a form
agents follow.

- Disclose every model whose writing remains in the change with
  `Assisted-by: <agent>:<model id>`, or write `Assisted-by: none`.
- You are the author and answer for all of it. Read and understand
  everything you submit.
- Never let an agent write your `Signed-off-by:`. Add it yourself.
- Don't copy (ADR 0001, ADR 0007). Everyone is welcome, including people who
  know OpenAFS, AuriStor or the kernel's AFS, Rx or FUSE code well. When you
  write IronAFS code:
  - write it from your own understanding and the specifications;
  - don't have another implementation's source open;
  - port or translate nothing;
  - never paste that source into a model's prompt.

  The Linux kernel's FUSE implementation and libfuse's implementation files
  (all of libfuse but its public headers and documentation) go further:
  don't read them for any IronAFS work, and don't name their files,
  functions or internal identifiers in an issue, a review, a prompt or any
  other IronAFS text. FUSE facts come from the
  kernel's UAPI tree once registered, with allowlisted passages, in
  `docs/specs/README.md` (its headers, the manifests that say which
  headers an architecture uses, and the tree's directory layout, as the
  owner ruled on 2026-11-30; see ADR 0007), its documentation, the man
  pages, libfuse's public headers and documentation, and what you observe;
  a question those leave open is measured, or recorded as an open question
  naming the measurement.

  Say so in your pull request, and mention any familiarity that helps
  reviewers. If you are under an NDA or employment duty covering non-public
  AFS source, ask first. If a model's output looks copied from anywhere, say
  so. Permissive third-party material keeps its notices and gets a row in
  [docs/provenance.md](docs/provenance.md). A change whose origin or licence
  is unclear will not be merged.

## Licence

Your contributions to IronAFS's own files are made under `GPL-3.0-or-later`
and certified with your DCO sign-off. Approved third-party material keeps its
own licence (ADR 0001). Every file starts with the SPDX header set out in
[LICENSING.md](LICENSING.md#file-headers), or has a `REUSE.toml` entry, and
`reuse lint` passes.
