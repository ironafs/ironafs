<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Hosted isolation logs for #269 and macOS evidence for #269 and #356

The complete GitHub Actions job logs of run 47715025740 (workflow `cell-isolation-measure.yml`, harness revision `61a9e735f9eb79e0421c3a536b188233a1793576`, source revision `67a11eb7`), one per venue. Each venue ended `decision=qualify`. Design revision 7 of #269 accepts this run as criterion-2 evidence once these logs are committed with their digests.

Checked before committing: each log is complete (1,171 lines, ending with GitHub's `Complete job` step); the only masked values (`***`) are the checkout step's token, none in the measurement step; the only filesystem paths are the hosted runner's `/home/runner`; the handoff path is already printed as `<private-handoff>`.

SHA-256 of each file:

    76dafd35f2292c1d0c1e9fe2b7b5cc5165adc70803cfcb4d99f8011ad2b10b13  run-47715025740-ubuntu-24.04-arm.log
    2b15fce0a142de1b9e68b3af6109d411cf0c1a8e7aa21b558becd559a0dd6b0d  run-47715025740-ubuntu-24.04.log
    1f37aa8da83288666d2ebbc2582da5ed444132b158f3386b1d5b94dc1587dd02  run-47715025740-ubuntu-26.04-arm.log
    d8a4e4d20a4c77246e6343b684ed43bea93d9fe3a989ded0a7da6e6d535e9010  run-47715025740-ubuntu-26.04.log

## Run 47742796599: the first framed run

The complete job logs of run 47742796599 (harness revision `d4bcc76ab1364eab14160f8a2074b50d26c515e9`, source revision `67a11eb7`), one per venue. From this harness revision on, the measurement prints one evidence block per job: an `evidence-begin` header naming the format, harness revision and venue; sanitized `key=value` lines, including the derived pin rows (`derived_pin`) and the checked archive digests (`checked_archive`); and an `evidence-sha256` footer, the SHA-256 of the header and every evidence line with its line feed. The job checks the frame and fails if it does not verify.

Each venue ended `decision=qualify`, and each job printed `frame=verified`. Checked again before committing, outside GitHub: each log is complete (1,042 lines, ending with `Complete job`); each block has exactly one header naming `d4bcc76a` and its own venue; the recomputed digest equals the footer; every line inside the block matches the frame grammar; no masked value (`***`) is inside a block (the only ones are the checkout step's token and the verifier's own source text); the only filesystem paths are the hosted runner's `/home/runner`.

Run 47739908647 at `f4b00e4b` also measured `decision=qualify` everywhere but is inconclusive: its frames were intact, but the harness wrote two keys with hyphens (`bytes-control`, `inodes-control`) that the frame grammar rejects, so every job reported `frame=inconclusive reason=interleaved`. `d4bcc76a` renamed the keys and made the writer refuse any record the verifier would reject. Its logs are not committed.

Evidence-block footers:

    ae49a25099e49275224e52931bdb793fcd50452c9057498679383b02252f87f9  ubuntu-24.04
    29e325582a079dad1c3349e7b16938d5d4a27b8a32aaccee61ad388f11bd9fbf  ubuntu-24.04-arm
    74ed861aca5a373ec06e79978eaed13f38e8390c84edeb543fc0ac34d8f618b5  ubuntu-26.04
    53a071253062daa673043dc6ad2465a51fda1fe4cb440b744f88c5e2a076e23f  ubuntu-26.04-arm

SHA-256 of each file:

    8630c481803733600a1412bb4b835c06cececc50f99edefdcca47c7d531876dc  run-47742796599-ubuntu-24.04-arm.log
    08bb19aafdefbfa0e24d41e14ba2c7936a0e6c44cc8190ed22d78c16b03b80ed  run-47742796599-ubuntu-24.04.log
    8cd1edda4f872ffc49bf7b95ed0bf5ff8997e901beb0353c41368a8c620bf8cf  run-47742796599-ubuntu-26.04-arm.log
    4d262bdb3e1957623e6c51bba177328ac4dd304d52c27f3d9c488b7a16f39b48  run-47742796599-ubuntu-26.04.log

## Run 47769697201: image identity, snapshot routes and the signed-snapshot quota replay

The complete job logs of run 47769697201 (harness revision `0520f6efba42a69a70d94bf43d329ee95bd819af`, source revision `67a11eb7`), one per venue. The workflow file is unchanged from run 47742796599. Besides the criterion-2 isolation measurement, this harness revision records, as evidence that cannot change `decision=`: the engine versions, storage driver and its status report; cold and warm `RepoDigests`, inspect `Id` and its relation to the pinned manifest and index digests; the saved-image descriptor, manifest and config digests, hashed on the host with a cleared environment and three controls; the launched container's `Image`; the redirect hops of the CA, InRelease, compressed index, by-hash index and pool URLs; and a replay of the signed `apt-get update` in a 512 MiB, 8,192-inode work store with byte and inode boundary runs.

Each venue ended `decision=qualify`, and each job printed `frame=verified`. Checked again before committing, outside GitHub: each log is complete (1,536 lines, ending with GitHub's orphan-process cleanup); each block has exactly one header naming `0520f6ef` and its own venue; the recomputed digest equals the footer; every line inside the block matches the frame grammar; no masked value (`***`) is inside a block (the only ones are the checkout step's token and the verifier's own source text); the only filesystem paths are the hosted runner's `/home/runner`. GitHub's terminal colour codes, which are outside the blocks, are removed.

Evidence-block footers:

    93b17243e92b8b1426e74520f86a12da93b87c51dd147bfbd969a392f7dfa2ec  ubuntu-24.04
    accf2b0c18c96319fce0db2fac84642e1aac7adecd9334760eeed398ae597703  ubuntu-24.04-arm
    f206fc59327f6b97425eb2e6cafe9e5b159ffbf4bdf0ce1597afb6f23ba88d5e  ubuntu-26.04
    c6f73feefef081e3a34a28334f3d0d94179259af6f5b1201a18797d599ac8d74  ubuntu-26.04-arm

SHA-256 of each file:

    bef5aafdf75bb2550ea99b4c25843678f6733e11ba285b0e6c12436616fe166f  run-47769697201-ubuntu-24.04-arm.log
    c166f9517b3e07243dd5290088af4d1f578ebbe525025ceabee1ddf1908e64a4  run-47769697201-ubuntu-24.04.log
    14d1522377ee11c9c9d9f5c9c486150eaa57698c41de27ea2bbcd4ac623b3d29  run-47769697201-ubuntu-26.04-arm.log
    60189b58c03a8422cbdc454dd70be1cd650096d205a504e8dd38b00a63f81479  run-47769697201-ubuntu-26.04.log

## Run 47783450998: byte-limit ladder and redirect capture diagnostic

The complete job logs of run 47783450998 (harness revision `0edb8bc35ef7690b52c52ce34e6876c7771ec40f`, source revision `67a11eb7`), one per venue. This harness revision replays the signed update twice at each byte limit of 64, 80, 96 and 128 MiB. It adds a bounded `redirect_capture` diagnostic on refused hops with response metadata and an escaped header prefix.

All four venues ended `decision=qualify` and printed `frame=verified`. Each log ends with GitHub's orphan-process cleanup. Both Ubuntu 24.04 logs have 2,091 lines and both Ubuntu 26.04 logs have 2,081 lines. The workflow's `verify_frame` function passed offline for each block. Each block has exactly one header naming `0edb8bc3` and its own venue. The recomputed SHA-256 equals the footer, every evidence line matches the frame grammar and no masked value (`***`) occurs inside a block. All home-directory paths are under the hosted runner's `/home/runner`. System, GitHub Actions and test-container paths also appear. The five `redirect_capture` lines on each Ubuntu 24.04 venue contain no cookie, token or credential values. The Ubuntu 26.04 venues produced no capture lines. Only GitHub's terminal colour codes outside the blocks were removed.

Evidence-block footers:

    87f2f8f2643b0ed005c5b0634fc83cee6c43538537c2046818cea7b654c73509  ubuntu-24.04
    a864ba0d176833958400222b14ca62a8d03d8ba644f84618d4fa7dc69d13a612  ubuntu-24.04-arm
    6a7a1eca11ec188350dfeb07637fbbd4186d8f1860eabd00897c2350a0a4adde  ubuntu-26.04
    1d95349e898e5d2569d7c4418a7c17ad0b6558a8e7c78d9440b9668b127bd047  ubuntu-26.04-arm

SHA-256 of each file:

    d77b9990806fc19fb3dd86ede0c5fa118ae1816e5bc2ae1367473e575bead0f9  run-47783450998-ubuntu-24.04.log
    1bf02fce2a192d69a2990c69e188182f12fce23ef1a76acba03041c9589ea4b1  run-47783450998-ubuntu-24.04-arm.log
    b3531f24a32095dcc86f6c424de91c8b4c1a8a49a0c322b988b3e4e91f4d39d1  run-47783450998-ubuntu-26.04.log
    3db3641c7477226da5028d76e320b81632c1e627be3a469b224ee7d696919df6  run-47783450998-ubuntu-26.04-arm.log

## #356 macOS host measurement

[Public transcript](measure-356.txt) records 599 events from the
[probe](measure-356.sh) at revision `6a7c1e83`, run on macOS 27.2.1 build
26B131 arm64 on 2026-12-08 using `--local-directory`. The publication scan
set byte and length fields to null in records holding redacted values. The
home spelling is `/Users/<RUN-ACCOUNT>`. `<ACCOUNT-OR-GROUP>`, `<HOSTNAME>`
and `<UUID>` can each represent several different values. Re-running the
probe requires a fresh publication review and a privacy scan of its output.

SHA-256 of the original transcript, kept privately.

    a9b082f0c89b6548523d6fa6e819f5d962e2e2fdf317e0670605daf43eb76f87  measure-356.txt (original)

Public SHA-256 digests:

    e006d554f1e1218c61c09c5e121dcbcf448ab4bf97f9864707a347af442e0ddd  measure-356.txt
    6a7c1e83c23ce649f70753a861a4e51470b8e1e7981bdc66a79044eaa116b9a1  measure-356.sh

## #269 macOS host baseline

[Public baseline transcript](macos-baseline.txt) and
[baseline probe](macos-baseline-probe.sh) were first archived at
`718688af` on branch `m2a-269-cell-trust`. The probe wrote 411 `key=value`
records on macOS 27.2.1 build 26B131 arm64 at `2026-12-07T08:28:50Z` with
empty standard error. The exact invocation and exit status were not
recorded. The probe's usage text retains its
earlier filename. Its output needs a separate privacy review before
publication, including sanitization of numeric user and ACL identities.

Account and group UUIDs other than the public everyone group are shown as
`<UUID-n>` and the run UID as `<RUN-UID>`. The existing `<user>`, `<home>`
and `<fixture>` placeholders are retained.

SHA-256 of the original transcript, kept privately.

    2ee083290187574425527b05be837331065f84d1e39d779b094584cd1ca05d57  macos-baseline.txt (original)

Public SHA-256 digests:

    8d419c58ae3f0e69cc2858df6f1373cc7af551db69e0ef8b261db8fa379f3e36  macos-baseline.txt
    4e0dd6afb190906281afdd196c7d2a4049ec1560e7738f7bba861cc432579db9  macos-baseline-probe.sh

## Source inspected by ADR 0009

These byte-identical snapshots from `e05a7225` on branch
`m2a-269-cell-trust` preserve the line references used in decision 5.
They are review evidence stored as text.

| Snapshot | Original source path |
|---|---|
| [host.rs](e05a7225/host.rs.txt) | `crates/xtask/src/cell/measurement/host.rs` |
| [host_tools.rs](e05a7225/host_tools.rs.txt) | `crates/xtask/src/cell/measurement/host_tools.rs` |
| [runtime.rs](e05a7225/runtime.rs.txt) | `crates/xtask/src/cell/runtime.rs` |
