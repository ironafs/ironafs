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
