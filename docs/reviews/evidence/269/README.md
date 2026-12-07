<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #269 isolation measurement: hosted job logs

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
