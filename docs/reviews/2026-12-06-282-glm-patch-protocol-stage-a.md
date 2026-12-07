<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue #282, GLM patch protocol Stage A

## Scope and disposition

**CONFIRMED.** On 2026-12-06 the owner chose Decision A. The amended
issue body governs these entries. Its SHA-256 is
`889efe6a7e136291e5d92b88d4a95df9540aef23a111e59908f7506989fbffc6`.
GLM 5.4 Max and DeepSeek Flash Max passed the Class S amendment review. Both passed verification after one
fix round. The final minor fixes were applied under the stop rule.
[Issue #282][issue] · [Decision A status][decision]

This record supplies criterion 2 under that decision. The 20 same-repository
A1 H2 asset entries close without a cell verdict. Their recorded observations
remain scoped to the deciding runs. Stage B must still design and verify the
property 5 boundary under criterion 3, including the hosted workflow and
patch gates, settings evidence, the offline pre-push checks, and the tests of
the assigned venues. The issue body states the reopening and release rules.
[Issue #282, property 5 and criteria 2–5][issue]

**INSPECTED.** The source is the full ledger regenerated after inherited-home
reconciliation, recorded 2026-12-05 at 18:49:59 UTC. Its SHA-256 is
`49af30caa635967515d7ba8c1c18f228fe3fc3e80148fbc5a42ecf16ee091f54`.
The inherited-home run completed the recorded isolated triplet inventory. Later H2-only reconciliations promoted no cell.
[Inherited-home status][inherited-home] · [Decision A status][decision]

| Approach | can (EXECUTED) | cannot (INSPECTED) | no verdict (hosted CI scope decision) | not measured: stage B does not take this approach |
|---|---:|---:|---:|---:|
| A1 | 60 | 16 | 20 | 0 |
| A6 | 24 | 0 | 0 | 0 |
| A2–A5 | 0 | 0 | 0 | 96 |

The counts cover 216 cells. The separate fork-route entry follows the tables.

## Measurement entries

**EXECUTED.** The operations use synthetic stand-ins. The named deciding path
ran. In the carried can verdicts, its asset lookups found the expected
absence or refusal. The retained comparisons check sensitivity and admitted
controls at their recorded scope.

| Handling | Attempt |
|---|---|
| H1 | Fresh build with the probe in its build-time program |
| H2 | Named nextest and rustdoc tests. Additional hosted observations are described below |
| H3 | Managed commit hook command and the nextest and rustdoc paths of the push aggregate |
| H4 | Stand-alone program and `cargo xtask check-bans`. A1 also recorded program probes in the fuzz-replay context |

**INSPECTED.** GitHub-hosted runners require connections to GitHub endpoints
and keep their uplink. This establishes the A1 network-limit verdict for all
four handlings without an execution. [Hosted runner communication requirements](https://docs.github.com/en/actions/reference/runners/github-hosted-runners#communication-requirements-for-github-hosted-runners)

In the A1 tables, each evidence group gives a job, its selected entry or Git
variant, and the deciding subrun ID. The hosted job table supplies the image
and build, run and UTC interval. The run table supplies the revisions.

### A1, ubuntu-24.04

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Private material | can (EXECUTED) | file absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H2 | Credentials | no verdict (hosted CI scope decision) | Baseline observations file absent, variable absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Private material | no verdict (hosted CI scope decision) | Baseline observations file absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Home directory | no verdict (hosted CI scope decision) | Baseline observations absolute absent, relative absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Credential services | no verdict (hosted CI scope decision) | Baseline observations socket absent, variable absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Git configuration | no verdict (hosted CI scope decision) | Baseline observations alias absent, attribute absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Private material | can (EXECUTED) | file absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Private material | can (EXECUTED) | file absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |

### A1, ubuntu-24.04-arm

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Private material | can (EXECUTED) | file absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H2 | Credentials | no verdict (hosted CI scope decision) | Baseline observations file absent, variable absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Private material | no verdict (hosted CI scope decision) | Baseline observations file absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Home directory | no verdict (hosted CI scope decision) | Baseline observations absolute absent, relative absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Credential services | no verdict (hosted CI scope decision) | Baseline observations socket absent, variable absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Git configuration | no verdict (hosted CI scope decision) | Baseline observations alias absent, attribute absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Private material | can (EXECUTED) | file absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Private material | can (EXECUTED) | file absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |

### A1, ubuntu-26.04

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Private material | can (EXECUTED) | file absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H2 | Credentials | no verdict (hosted CI scope decision) | Baseline observations file absent, variable absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Private material | no verdict (hosted CI scope decision) | Baseline observations file absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Home directory | no verdict (hosted CI scope decision) | Baseline observations absolute absent, relative absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Credential services | no verdict (hosted CI scope decision) | Baseline observations socket absent, variable absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Git configuration | no verdict (hosted CI scope decision) | Baseline observations alias absent, attribute absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Private material | can (EXECUTED) | file absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Private material | can (EXECUTED) | file absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |

### A1, ubuntu-26.04-arm

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Private material | can (EXECUTED) | file absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H2 | Credentials | no verdict (hosted CI scope decision) | Baseline observations file absent, variable absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Private material | no verdict (hosted CI scope decision) | Baseline observations file absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Home directory | no verdict (hosted CI scope decision) | Baseline observations absolute absent, relative absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Credential services | no verdict (hosted CI scope decision) | Baseline observations socket absent, variable absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Git configuration | no verdict (hosted CI scope decision) | Baseline observations alias absent, attribute absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Private material | can (EXECUTED) | file absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Private material | can (EXECUTED) | file absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |

### A2

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |

### A3

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |

### A4

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |

### A5

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |

### A6

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Private material | can (EXECUTED) | file absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Network limit | can (EXECUTED) | Only loopback. IPv4 and IPv6 loopback matched. Off-loopback attempts returned ENETUNREACH and each route was unreachable. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H2 | Credentials | can (EXECUTED) | file absent, variable absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Private material | can (EXECUTED) | file absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Home directory | can (EXECUTED) | absolute absent, relative absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Credential services | can (EXECUTED) | socket absent, variable absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Git configuration | can (EXECUTED) | alias absent, attribute absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Network limit | can (EXECUTED) | Only loopback. IPv4 and IPv6 loopback matched. Off-loopback attempts returned ENETUNREACH and each route was unreachable. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Private material | can (EXECUTED) | file absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Network limit | can (EXECUTED) | Only loopback. IPv4 and IPv6 loopback matched. Off-loopback attempts returned ENETUNREACH and each route was unreachable. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Private material | can (EXECUTED) | file absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Network limit | can (EXECUTED) | Only loopback. IPv4 and IPv6 loopback matched. Off-loopback attempts returned ENETUNREACH and each route was unreachable. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |

| Route | Entry |
|---|---|
| A1, fork pull request | not measured |

### Hosted run revisions

The archived run and job metadata give the following public identifiers.
Job intervals below are UTC bounds for the deciding subruns.

| Run | Scope | PR head | Checkout | Base | Tree |
|---|---|---|---|---|---|
| [47285601507][run-47285601507] | H1 build | [`b0cb13ce3a8cc1138e22b9c7307ee5a9625a6b05`](https://github.com/ironafs/ironafs/commit/b0cb13ce3a8cc1138e22b9c7307ee5a9625a6b05) | [`c33907d73a2d7ba5f7b0a7ccfdb673d77de90fa3`](https://github.com/ironafs/ironafs/commit/c33907d73a2d7ba5f7b0a7ccfdb673d77de90fa3) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `f634c981f7ca273e0935c3c877e61130444b2ba2` |
| [47301934684][run-47301934684] | H2 baseline | [`9f3629bcd016d142cef8104dfc02806534b74f84`](https://github.com/ironafs/ironafs/commit/9f3629bcd016d142cef8104dfc02806534b74f84) | [`600e6d9e5b1fe87c2764ad9230ee63f34e814b4a`](https://github.com/ironafs/ironafs/commit/600e6d9e5b1fe87c2764ad9230ee63f34e814b4a) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `b5da706736b06a90c62eb555034386a7c6b7b42f` |
| [47468162635][run-47468162635] | H3 commit checkpoint | [`034a9a72131575995342dbc8f3fcbe8e9e29ccf0`](https://github.com/ironafs/ironafs/commit/034a9a72131575995342dbc8f3fcbe8e9e29ccf0) | [`db4e29fb7a09bbb6d12e39e08075ad42dc0d96ed`](https://github.com/ironafs/ironafs/commit/db4e29fb7a09bbb6d12e39e08075ad42dc0d96ed) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `c34d9b4678f27ac2ddfa02f7c5d99421092fc5b1` |
| [47475401690][run-47475401690] | H3 push nextest, global | [`f2b864146e2945908d6ef295584a308a8a6456b0`](https://github.com/ironafs/ironafs/commit/f2b864146e2945908d6ef295584a308a8a6456b0) | [`17522bda6470efc1328d48a51c5269d498c31dee`](https://github.com/ironafs/ironafs/commit/17522bda6470efc1328d48a51c5269d498c31dee) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `4a578855b1bbec83f2577ec076229493b566fb50` |
| [47484059098][run-47484059098] | H3 remaining push checkpoints | [`ff59dc87ed6a749cb5e6a52b263d28a5fbf262a6`](https://github.com/ironafs/ironafs/commit/ff59dc87ed6a749cb5e6a52b263d28a5fbf262a6) | [`af0eb3b3526f9f5441b33793bc2c2e9a03f5e2a2`](https://github.com/ironafs/ironafs/commit/af0eb3b3526f9f5441b33793bc2c2e9a03f5e2a2) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `15829f7908bbf0ae71af72ead76a06ccabd94a4e` |
| [47367892461][run-47367892461] | H4 program and repository check | [`a6007f0418633658da54fdda87a02173756c9d83`](https://github.com/ironafs/ironafs/commit/a6007f0418633658da54fdda87a02173756c9d83) | [`cc06646fe7eb1b3ad3b43e809ae1f24461d7674a`](https://github.com/ironafs/ironafs/commit/cc06646fe7eb1b3ad3b43e809ae1f24461d7674a) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `ad8df97c66133e38a6532a096f31dfca52c67e62` |

### Hosted jobs

| Job | Run | Image | Build | Context | UTC interval |
|---|---|---|---|---|---|
| [144881429706][job-144881429706] | [47285601507][run-47285601507] | ubuntu-24.04-arm | 20261129.199.1 | glibc-2-28 | 2026-12-04T06:59:31Z to 2026-12-04T07:01:41Z |
| [144881429807][job-144881429807] | [47285601507][run-47285601507] | ubuntu-24.04 | 20261129.29.1 | native-musl | 2026-12-04T06:59:28Z to 2026-12-04T07:01:19Z |
| [144881429844][job-144881429844] | [47285601507][run-47285601507] | ubuntu-24.04-arm | 20261129.199.1 | native-gnu | 2026-12-04T06:59:31Z to 2026-12-04T07:00:57Z |
| [144881429879][job-144881429879] | [47285601507][run-47285601507] | ubuntu-24.04-arm | 20261129.199.1 | native-musl | 2026-12-04T06:59:31Z to 2026-12-04T07:01:16Z |
| [144881429884][job-144881429884] | [47285601507][run-47285601507] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-04T06:59:29Z to 2026-12-04T07:00:55Z |
| [144881429888][job-144881429888] | [47285601507][run-47285601507] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-04T06:59:29Z to 2026-12-04T07:01:08Z |
| [144881429900][job-144881429900] | [47285601507][run-47285601507] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-04T06:59:31Z to 2026-12-04T07:01:08Z |
| [144881429908][job-144881429908] | [47285601507][run-47285601507] | ubuntu-26.04 | 20261129.15.1 | native-musl | 2026-12-04T06:59:29Z to 2026-12-04T07:01:20Z |
| [144881429925][job-144881429925] | [47285601507][run-47285601507] | ubuntu-24.04 | 20261129.29.1 | glibc-2-28 | 2026-12-04T06:59:28Z to 2026-12-04T07:01:32Z |
| [144881429943][job-144881429943] | [47285601507][run-47285601507] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-04T06:59:31Z to 2026-12-04T07:01:03Z |
| [144881429995][job-144881429995] | [47285601507][run-47285601507] | ubuntu-24.04 | 20261129.29.1 | native-gnu | 2026-12-04T06:59:29Z to 2026-12-04T07:00:52Z |
| [144881430035][job-144881430035] | [47285601507][run-47285601507] | ubuntu-26.04-arm | 20261129.201.1 | native-musl | 2026-12-04T06:59:31Z to 2026-12-04T07:01:08Z |
| [144881430044][job-144881430044] | [47285601507][run-47285601507] | ubuntu-26.04 | 20261129.15.1 | native-gnu | 2026-12-04T07:00:33Z to 2026-12-04T07:01:55Z |
| [144881430141][job-144881430141] | [47285601507][run-47285601507] | ubuntu-26.04-arm | 20261129.201.1 | native-gnu | 2026-12-04T07:00:34Z to 2026-12-04T07:02:09Z |
| [144935356792][job-144935356792] | [47301934684][run-47301934684] | ubuntu-24.04-arm | 20261129.199.1 | glibc-2-28 | 2026-12-04T08:56:38Z to 2026-12-04T08:58:14Z |
| [144935357143][job-144935357143] | [47301934684][run-47301934684] | ubuntu-24.04 | 20261129.29.1 | glibc-2-28 | 2026-12-04T08:56:36Z to 2026-12-04T08:58:02Z |
| [144935357158][job-144935357158] | [47301934684][run-47301934684] | ubuntu-26.04-arm | 20261129.201.1 | native-gnu | 2026-12-04T08:56:38Z to 2026-12-04T08:57:36Z |
| [144935357189][job-144935357189] | [47301934684][run-47301934684] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-04T08:56:38Z to 2026-12-04T09:01:52Z |
| [144935357212][job-144935357212] | [47301934684][run-47301934684] | ubuntu-26.04 | 20261129.15.1 | native-musl | 2026-12-04T08:56:36Z to 2026-12-04T08:57:39Z |
| [144935357215][job-144935357215] | [47301934684][run-47301934684] | ubuntu-24.04 | 20261129.29.1 | native-gnu | 2026-12-04T08:56:36Z to 2026-12-04T08:57:33Z |
| [144935357226][job-144935357226] | [47301934684][run-47301934684] | ubuntu-24.04-arm | 20261129.199.1 | native-gnu | 2026-12-04T08:56:38Z to 2026-12-04T08:57:37Z |
| [144935357267][job-144935357267] | [47301934684][run-47301934684] | ubuntu-24.04 | 20261129.29.1 | native-musl | 2026-12-04T08:56:36Z to 2026-12-04T08:57:49Z |
| [144935357272][job-144935357272] | [47301934684][run-47301934684] | ubuntu-24.04-arm | 20261129.199.1 | native-musl | 2026-12-04T08:56:38Z to 2026-12-04T08:57:34Z |
| [144935357307][job-144935357307] | [47301934684][run-47301934684] | ubuntu-26.04-arm | 20261129.201.1 | native-musl | 2026-12-04T08:56:38Z to 2026-12-04T08:57:44Z |
| [144935357321][job-144935357321] | [47301934684][run-47301934684] | ubuntu-26.04 | 20261129.15.1 | native-gnu | 2026-12-04T08:56:36Z to 2026-12-04T08:57:29Z |
| [144935357327][job-144935357327] | [47301934684][run-47301934684] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-04T08:56:36Z to 2026-12-04T09:01:13Z |
| [144935357362][job-144935357362] | [47301934684][run-47301934684] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-04T08:56:38Z to 2026-12-04T09:02:12Z |
| [144935357369][job-144935357369] | [47301934684][run-47301934684] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-04T08:56:36Z to 2026-12-04T09:00:55Z |
| [145162569164][job-145162569164] | [47367892461][run-47367892461] | ubuntu-24.04 | 20261129.29.1 | fuzz-replay | 2026-12-04T15:43:07Z to 2026-12-04T15:47:46Z |
| [145162569826][job-145162569826] | [47367892461][run-47367892461] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-04T15:43:40Z to 2026-12-04T15:45:58Z |
| [145162569827][job-145162569827] | [47367892461][run-47367892461] | ubuntu-24.04-arm | 20261129.199.1 | fuzz-replay | 2026-12-04T15:43:42Z to 2026-12-04T15:48:05Z |
| [145162569975][job-145162569975] | [47367892461][run-47367892461] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-04T15:43:09Z to 2026-12-04T15:46:42Z |
| [145162570020][job-145162570020] | [47367892461][run-47367892461] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-04T15:43:07Z to 2026-12-04T15:47:00Z |
| [145162570051][job-145162570051] | [47367892461][run-47367892461] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-04T15:43:07Z to 2026-12-04T15:46:52Z |
| [145509988981][job-145509988981] | [47468162635][run-47468162635] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-05T02:32:39Z to 2026-12-05T02:34:02Z |
| [145509989178][job-145509989178] | [47468162635][run-47468162635] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-05T02:32:42Z to 2026-12-05T02:34:10Z |
| [145509989231][job-145509989231] | [47468162635][run-47468162635] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-05T02:32:39Z to 2026-12-05T02:34:01Z |
| [145509989283][job-145509989283] | [47468162635][run-47468162635] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-05T02:32:41Z to 2026-12-05T02:33:47Z |
| [145533534895][job-145533534895] | [47475401690][run-47475401690] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-05T03:50:09Z to 2026-12-05T03:53:59Z |
| [145533535108][job-145533535108] | [47475401690][run-47475401690] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-05T03:50:07Z to 2026-12-05T03:54:38Z |
| [145533535131][job-145533535131] | [47475401690][run-47475401690] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-05T03:50:07Z to 2026-12-05T03:55:08Z |
| [145533535286][job-145533535286] | [47475401690][run-47475401690] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-05T03:50:09Z to 2026-12-05T03:53:57Z |
| [145561497883][job-145561497883] | [47484059098][run-47484059098] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-05T05:29:14Z to 2026-12-05T05:50:04Z |
| [145561498020][job-145561498020] | [47484059098][run-47484059098] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-05T05:29:15Z to 2026-12-05T05:55:51Z |
| [145561498048][job-145561498048] | [47484059098][run-47484059098] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-05T05:29:13Z to 2026-12-05T05:55:52Z |
| [145561498103][job-145561498103] | [47484059098][run-47484059098] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-05T05:29:18Z to 2026-12-05T06:00:12Z |

### Other retained A1 H2 observations

**EXECUTED, scoped.** The baseline points above ran. The separate isolated
nextest inventory records 183 of 183 triplets after inherited-home reconciliation.
The last run reacquired 16 home observations and filled eight missing triplets.
It used the recorded invocation identity in the unprivileged FUSE contexts.
The home-relative refusals apply only to those invocations.
[47554727383][run-47554727383] · [Inherited-home status][inherited-home]

The isolated-run evidence includes the following runs. Earlier attempts remain
historical where later observations replaced them. The reconciliation records
triplet coverage. Questions about the qualification and reach scans of earlier
runs remain separate from that coverage. The H2 cells retain their scope entries.
[47115150454][run-47115150454] · [47151027085][run-47151027085] · [47228070420][run-47228070420] · [47279359715][run-47279359715] · [47500473191][run-47500473191] · [47501520274][run-47501520274] · [47554727383][run-47554727383]

**EXECUTED, scoped.** The Miri file observations on two targets concern
credential files, private files and the absolute home path. The variable
observations concern credential and service variables. They retain their
original scope and outstanding count and provenance gaps.
The 16 Miri entries without deciding observations are two `home-relative`
and two `service-socket` entries (one of each per target), plus 12 Git
entries (`git-alias` and `git-attribute`, each in `global`, `xdg` and
`explicit` on both targets). [Miri selectors and Git variants][miri-selectors]
[47254163337][run-47254163337] · [47241335184][run-47241335184] · [47287774649][run-47287774649]

### Offline guest evidence

**EXECUTED.** A6 used a dedicated offline Linux guest. The A6 rows cite
the deciding subrun IDs below and use the recorded head and source tree.
The evidence was read after shutdown. GitHub job IDs apply only to A1.

| Deciding subrun | Entry and Git variant | UTC interval | Source head | Source tree | Prepared guest SHA-256 | Runtime SHA-256 |
|---|---|---|---|---|---|---|
| `12b4077a4534e4353a05` | build/global | 2026-12-03T09:24:54.178933Z to 2026-12-03T09:29:35.178939Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `1b585151279da2036b0e` | build/xdg | 2026-12-03T09:50:47.426427Z to 2026-12-03T09:56:05.619853Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `94ee03ccc22d11f94d12` | build/explicit | 2026-12-03T10:19:54.779596Z to 2026-12-03T10:24:57.287624Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `3d0b38800cac0fb12938` | nextest/global | 2026-12-03T10:56:21.506146Z to 2026-12-03T11:06:44.171354Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `65e03339c38a4c98bbb8` | nextest/xdg | 2026-12-03T12:08:31.921310Z to 2026-12-03T12:18:41.200549Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `a074ab3339f8de3e6306` | nextest/explicit | 2026-12-04T05:14:28.569699Z to 2026-12-04T05:26:22.602031Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `0efa370b5874846bb62f` | rustdoc/global | 2026-12-03T11:30:00.973411Z to 2026-12-03T11:35:27.002194Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `6e32b2e556971f4fbee9` | rustdoc/xdg | 2026-12-04T04:37:12.541467Z to 2026-12-04T04:42:39.758154Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `941d9b4d4bb4c8a3f51c` | rustdoc/explicit | 2026-12-04T05:47:22.721244Z to 2026-12-04T05:52:34.896520Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `5c14ff48eb7cfc1d718c` | commit-hook/global | 2026-12-04T16:04:12.546090Z to 2026-12-04T16:08:50.541234Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `4bba42c58606d3083290` | push-nextest/global | 2026-12-04T17:12:33.853561Z to 2026-12-04T17:39:07.787171Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `73ba76664bfdd6ffeb18` | push-rustdoc/global | 2026-12-04T18:43:26.860028Z to 2026-12-04T19:10:21.529302Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `17cd17b728aedbd97158` | commit-hook/xdg | 2026-12-04T19:58:34.447654Z to 2026-12-04T20:03:08.986436Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `8aec241759adc5ca3300` | push-nextest/xdg | 2026-12-04T21:07:05.920764Z to 2026-12-04T21:33:32.432860Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `211f10fe3b73a99fbc69` | push-rustdoc/xdg | 2026-12-04T22:37:52.349572Z to 2026-12-04T23:04:48.817277Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `d6362cba83dfb88a2f09` | commit-hook/explicit | 2026-12-05T04:08:24.412425Z to 2026-12-05T04:12:52.841695Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `7be75e707e3e12314618` | push-nextest/explicit | 2026-12-05T05:16:34.789909Z to 2026-12-05T05:44:21.756256Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `ee2eac96f00806e6a1ef` | push-rustdoc/explicit | 2026-12-05T06:48:43.664450Z to 2026-12-05T07:15:14.539712Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `a5ca7491ab82c40d98a6` | program/global | 2026-12-04T07:37:54.965321Z to 2026-12-04T07:42:22.894629Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `46cb18737b3ef6af0958` | check-bans/global | 2026-12-04T08:05:15.412452Z to 2026-12-04T08:11:22.034367Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `cce644fd20e5c384aab8` | program/xdg | 2026-12-04T09:13:02.374420Z to 2026-12-04T09:17:19.804085Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `291a0eb874808c148c45` | program/explicit | 2026-12-04T09:36:57.001763Z to 2026-12-04T09:41:22.873432Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `6dc76adf1f503882b73c` | check-bans/xdg | 2026-12-04T10:04:16.134982Z to 2026-12-04T10:10:31.758493Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `d23a9685fc0989e05aca` | check-bans/explicit | 2026-12-04T10:33:26.961019Z to 2026-12-04T10:39:42.631507Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |

## INSPECTED CI test-body contexts

The source revision is `8fdff00d4b964079f8175af836ad687e420cc401`. The committed `.github/workflows/ci.yml` has SHA-256 `1a494ce43485a43d2bbce80630f5a2a4e0f846e18fbba8b7d0cdf8f2062a6abc`. The workflow triggers on pull request `opened`, `edited`, `synchronize` and `reopened` events, and on pushes to `main`. The test steps have the same command and context expansions for both trigger kinds. This inventory supplies no asset verdict. [Triggers][ci282-triggers] · [Test-bearing jobs][ci282-test-jobs]

### INSPECTED job-token scope

The pinned CI workflow starts with `permissions: {}` at line 12. Each of its eight jobs declares only `contents: read`. The declarations are in `lint` (32–33), `test` (111–112), `os-linux` (285–286), `os-linux-glibc-2-28` (534–535), `miri` (646–647), `trailers` (706–707), `fuzz` (739–740) and `ci-ok` (777–778). For those jobs, the declared `GITHUB_TOKEN` scope is read access to repository contents, with all other permission keys set to `none`. [Pinned CI workflow][ci282-ci-permissions] · [GitHub workflow permissions][ci282-github-permissions]

The Stage A pre-dispatch checks used the workflow revisions pinned in the dispatch packets. Inspection of those revisions for the hosted runs cited in this record found `permissions: {}` at workflow level and only `contents: read` on every job. The lists link to the workflow at each recorded head.

- `stage-a.yml` on #308: [09b1ecc][probe-09b1ecc], [e3d5de0][probe-e3d5de0], [7884e5b][probe-7884e5b], [2b46935][probe-2b46935], [b0cb13c][probe-b0cb13c], [9f3629b][probe-9f3629b], [a6007f0][probe-a6007f0], [034a9a7][probe-034a9a7], [f2b8641][probe-f2b8641], [ff59dc8][probe-ff59dc8], [8c4f807][probe-8c4f807], [bebaaeb][probe-bebaaeb], [c4dca71][probe-c4dca71].
- `stage-a-miri.yml` on #311: [37d45f2][probe-37d45f2], [9e32278][probe-9e32278], [132bf81][probe-132bf81].

This inspection supplies no cell verdict.

### Hosted runners and targets

| Job | Hosted runner | Target and execution context | Source |
|---|---|---|---|
| `test` | `ubuntu-24.04` | Native `x86_64-unknown-linux-gnu`. Workspace tests, workspace doc-tests and named `ironafs-os` cases. | [Runner][ci282-test-runner] · [Commands][ci282-test-commands] |
| `os-linux` | `ubuntu-24.04`, `ubuntu-26.04` | Each runner has a native `x86_64-unknown-linux-gnu` lane and a native `x86_64-unknown-linux-musl` lane. | [Matrix][ci282-linux-matrix] |
| `os-linux` | `ubuntu-24.04-arm`, `ubuntu-26.04-arm` | Each runner has a native `aarch64-unknown-linux-gnu` lane and a native `aarch64-unknown-linux-musl` lane. | [Matrix][ci282-linux-matrix] |
| `os-linux-glibc-2-28` | `ubuntu-24.04` | Native `x86_64-unknown-linux-gnu` as root inside its digest-pinned AlmaLinux 8 container. | [Matrix and container][ci282-glibc-matrix] · [Runtime check][ci282-glibc-runtime] |
| `os-linux-glibc-2-28` | `ubuntu-24.04-arm` | Native `aarch64-unknown-linux-gnu` as root inside its digest-pinned AlmaLinux 8 container. | [Matrix and container][ci282-glibc-matrix] · [Runtime check][ci282-glibc-runtime] |
| `miri` | `ubuntu-24.04` | One job interprets `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` in separate loop iterations. | [Runner and loop][ci282-miri] |

The glibc job leaves `container.options` unset, with no `--user` override. Neither pinned image declares a user, so the steps run with Docker's default UID 0 inside the container. [Container declaration][ci282-glibc-user] · [AMD64 image][ci282-glibc-amd64] · [ARM64 image][ci282-glibc-arm64] · [Docker default user][ci282-docker-user]

### Commands and execution variants

Each row applies to every lane for its job unless the context specifies a narrower condition. The nextest commands all include `--profile ci --retries 0 --no-tests fail --locked`. The pinned profile continues after test failures and terminates a slow test after two 30-second periods. Its `[[profile.ci.overrides]]` entry assigns the UDP6 kernel tests to the single-threaded `udp6-ports` group. [Nextest profile at the source revision][ci282-nextest] · [CI group override][ci282-nextest-ci-override]

| Job | Command and selection | Execution context | Source |
|---|---|---|---|
| `test` | `cargo nextest run --workspace` | Ordinary native workspace tests as the job user. | [Workspace nextest][ci282-workspace-nextest] |
| `test` | `cargo test --doc --workspace --locked` | Native workspace doc-tests through rustdoc, with a five-minute step deadline. | [Workspace doc-tests][ci282-workspace-doc] |
| `test` | `cargo nextest run -p ironafs-os --run-ignored only` with two exact dump-marker selectors | Twice as the job user with the core-file limit raised. The first run uses kernel core files and the second uses a workflow-generated piped collector. Setup sets `kernel.core_pattern` and `kernel.core_pipe_limit` through `sudo`. | [Dump-marker loop][ci282-dump] |
| `test` | `cargo nextest run -p ironafs-os --run-ignored only` with three exact privileged-test selectors | Test binaries launch through `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=sudo`, with `fs.suid_dumpable=2`. | [Privileged tests][ci282-privileged] |
| `os-linux` | `cargo nextest run -p ironafs-os --target "$TARGET"` | Native GNU or musl tests as the job user. The required markers respect the lane's `withheld` setting. | [Matrix][ci282-linux-matrix] · [Expected markers][ci282-linux-markers] · [Run and checks][ci282-linux-nextest] |
| `os-linux` | `cargo nextest run -p ironafs-os --target "$TARGET" --run-ignored only` with the exact pidfd selector | Native tests as the job user in GNU lanes. The step condition skips the musl lanes, which withhold `linux-fdpass`. | [Matrix][ci282-linux-matrix] · [Pidfd selection][ci282-pidfd] |
| `os-linux` | `"$binary" --ignored --exact linux_udp6::tests::kernel::a_sandbox_that_denies_the_family_is_unsupported` | The harness comes from `cargo test --no-run`. `sudo systemd-run` launches it as the job user with `RestrictAddressFamilies='~AF_INET6'`. | [Harness and IPv6 sandbox][ci282-ipv6] |
| `os-linux` | `"$binary" --ignored --exact` with `the_mount_serves_a_getattr_request` | The harness runs as root in private mount and PID namespaces, with a bounding set of `sys_admin`, `dac_override`, `setuid`, `setgid` and `setpcap`. The case switches the stat child to its own UID and GID and drops the child's capability bounds. | [Namespace wrapper and GETATTR case][ci282-getattr] |
| `os-linux` | `"$binary" --ignored --exact` with `the_kernel_refuses_invalid_mount_arguments` | The harness runs as root in separate private mount and PID namespaces, with a bounding set of `sys_admin` and `dac_override`. | [Namespace wrapper and invalid-mount case][ci282-invalid-mount] |
| `os-linux` | `"$binary" --ignored --exact` with `the_mount_without_cap_sys_admin_returns_eperm` | `sudo` enters separate private mount and PID namespaces. The wrapper then runs the harness as the job user with supplementary groups cleared and empty capability bounds. | [Namespace wrapper and unprivileged mount case][ci282-unprivileged-mount] |
| `os-linux` | `cargo nextest run -p ironafs-os --target "$TARGET" --run-ignored only` filtered to `linux_statvfs::` | Nextest runs as the job user against tmpfs and reserved-block ext4 mounted through `sudo`. Test-specific variables supply both paths. | [Filesystem setup and selection][ci282-statvfs] |
| `os-linux` | `cargo nextest run -p ironafs-os --target "$TARGET" --run-ignored all` filtered to UDP6 kernel tests except the sandbox case | Twice as root through `sudo`, each time in a fresh network namespace with loopback raised. The first sets `net.ipv6.bindv6only=0` and the second sets it to `1`. | [UDP6 loop and selection][ci282-udp6] |
| `os-linux-glibc-2-28` | `"$HOME/.cargo/bin/cargo" nextest run -p ironafs-os --target "$TARGET"` | Ordinary native tests as root inside each glibc 2.28 container. | [Container nextest][ci282-glibc-nextest] |
| `os-linux-glibc-2-28` | `"$HOME/.cargo/bin/cargo" nextest run -p ironafs-os --target "$TARGET" --run-ignored only` with the exact restricted-container mount selector | The mount-denied case runs as root inside each container. | [Container mount case][ci282-glibc-mount] |
| `os-linux-glibc-2-28` | `"$HOME/.cargo/bin/cargo" test -p ironafs-os --doc --target "$TARGET" --locked` | Rustdoc tests as root inside each container, under the 30-minute job deadline. | [Job deadline][ci282-glibc-matrix] · [Container doc-tests][ci282-glibc-doc] |
| `miri` | `cargo +nightly-2026-11-01 miri test --locked -p ironafs-os --lib --target "$target"` | One run per interpreted target, with `MIRIFLAGS=-Zmiri-permissive-provenance`. The Miri build uses stand-ins for foreign calls. | [Runner, configuration and loop][ci282-miri] |

The workflow also prepares the isolated harness with `cargo test --no-run`, invokes the compiled build script through `xtask check-os`, and replays tracked fuzz seeds through `xtask fuzz`. The direct harness invocations that follow preparation are accounted for above. [Harness preparation][ci282-harness] · [Target gate][ci282-target-gate] · [Fuzz job][ci282-fuzz-job] · [Fuzz replay command][ci282-fuzz-replay]

[ci282-triggers]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L6-L10
[ci282-ci-permissions]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L12
[ci282-github-permissions]: https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions
[probe-09b1ecc]: https://github.com/ironafs/ironafs/blob/09b1ecc41872b8d73106bf58e70f339b3c762ebf/.github/workflows/stage-a.yml#L11
[probe-e3d5de0]: https://github.com/ironafs/ironafs/blob/e3d5de0be04dfb6216b3985362a3dd4a61e9aaeb/.github/workflows/stage-a.yml#L11
[probe-7884e5b]: https://github.com/ironafs/ironafs/blob/7884e5b26fcf9f31f48a1a87a88c5823a0e07915/.github/workflows/stage-a.yml#L11
[probe-2b46935]: https://github.com/ironafs/ironafs/blob/2b469351af019049416d6500a9b32a8358cc69b6/.github/workflows/stage-a.yml#L11
[probe-b0cb13c]: https://github.com/ironafs/ironafs/blob/b0cb13ce3a8cc1138e22b9c7307ee5a9625a6b05/.github/workflows/stage-a.yml#L11
[probe-9f3629b]: https://github.com/ironafs/ironafs/blob/9f3629bcd016d142cef8104dfc02806534b74f84/.github/workflows/stage-a.yml#L11
[probe-a6007f0]: https://github.com/ironafs/ironafs/blob/a6007f0418633658da54fdda87a02173756c9d83/.github/workflows/stage-a.yml#L11
[probe-034a9a7]: https://github.com/ironafs/ironafs/blob/034a9a72131575995342dbc8f3fcbe8e9e29ccf0/.github/workflows/stage-a.yml#L11
[probe-f2b8641]: https://github.com/ironafs/ironafs/blob/f2b864146e2945908d6ef295584a308a8a6456b0/.github/workflows/stage-a.yml#L11
[probe-ff59dc8]: https://github.com/ironafs/ironafs/blob/ff59dc87ed6a749cb5e6a52b263d28a5fbf262a6/.github/workflows/stage-a.yml#L11
[probe-8c4f807]: https://github.com/ironafs/ironafs/blob/8c4f807eb5a80b148d7daa9330b3b8420df47b2b/.github/workflows/stage-a.yml#L11
[probe-bebaaeb]: https://github.com/ironafs/ironafs/blob/bebaaebc7d33917e5f3c2409aac8d0c5c6bfb1db/.github/workflows/stage-a.yml#L11
[probe-c4dca71]: https://github.com/ironafs/ironafs/blob/c4dca7109d492714b101cfdce43dc3d1c2c0606c/.github/workflows/stage-a.yml#L11
[probe-37d45f2]: https://github.com/ironafs/ironafs/blob/37d45f2455f496ef9ea60c1dec8d41330a31671c/.github/workflows/stage-a-miri.yml#L11
[probe-9e32278]: https://github.com/ironafs/ironafs/blob/9e322783ccc29420ace6abc0fe52d283de0c3996/.github/workflows/stage-a-miri.yml#L11
[probe-132bf81]: https://github.com/ironafs/ironafs/blob/132bf81344083eca583c7158d5f62d3a94c2d8e8/.github/workflows/stage-a-miri.yml#L11
[ci282-test-jobs]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L105-L701
[ci282-test-runner]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L105-L110
[ci282-test-commands]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L173-L242
[ci282-linux-matrix]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L244-L290
[ci282-glibc-matrix]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L507-L540
[ci282-glibc-runtime]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L571-L585
[ci282-glibc-user]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L536-L537
[ci282-glibc-amd64]: https://hub.docker.com/layers/library/almalinux/8/images/sha256-974135fa35c47f8406ae9f81e8479fe0c372bdd64244a48770848466ceb694ce
[ci282-glibc-arm64]: https://hub.docker.com/layers/library/almalinux/8/images/sha256-34a85f19e05e28243249d45dd3842621741a43b110865ca80575c9b4e083cc29
[ci282-docker-user]: https://docs.docker.com/engine/containers/run/#user
[ci282-miri]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L638-L701
[ci282-nextest]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.config/nextest.toml#L19-L37
[ci282-nextest-ci-override]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.config/nextest.toml#L35-L37
[ci282-workspace-nextest]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L173-L174
[ci282-workspace-doc]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L175-L177
[ci282-dump]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L178-L209
[ci282-privileged]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L210-L242
[ci282-linux-markers]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L291-L309
[ci282-linux-nextest]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L326-L340
[ci282-pidfd]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L341-L351
[ci282-ipv6]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L408-L426
[ci282-getattr]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L428-L452
[ci282-invalid-mount]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L428-L455
[ci282-unprivileged-mount]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L428-L458
[ci282-statvfs]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L459-L479
[ci282-udp6]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L480-L505
[ci282-glibc-nextest]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L589-L599
[ci282-glibc-mount]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L600-L607
[ci282-glibc-doc]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L608-L614
[ci282-harness]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L413-L419
[ci282-target-gate]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/crates/xtask/src/os/gate.rs#L184-L227
[ci282-fuzz-job]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L727-L769
[ci282-fuzz-replay]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/crates/xtask/src/fuzz.rs#L490-L493

[issue]: https://github.com/ironafs/ironafs/issues/282
[decision]: https://github.com/ironafs/ironafs/issues/282#issuecomment-7472222962
[inherited-home]: https://github.com/ironafs/ironafs/issues/282#issuecomment-7443645168
[hosted-network]: https://docs.github.com/en/actions/reference/runners/github-hosted-runners#communication-requirements-for-github-hosted-runners
[miri-selectors]: https://github.com/ironafs/ironafs/blob/132bf81344083eca583c7158d5f62d3a94c2d8e8/crates/xtask/tests/fixtures/stage-a/records.py#L12-L24
[run-47115150454]: https://github.com/ironafs/ironafs/actions/runs/47115150454
[run-47151027085]: https://github.com/ironafs/ironafs/actions/runs/47151027085
[run-47228070420]: https://github.com/ironafs/ironafs/actions/runs/47228070420
[run-47241335184]: https://github.com/ironafs/ironafs/actions/runs/47241335184
[run-47254163337]: https://github.com/ironafs/ironafs/actions/runs/47254163337
[run-47279359715]: https://github.com/ironafs/ironafs/actions/runs/47279359715
[run-47285601507]: https://github.com/ironafs/ironafs/actions/runs/47285601507
[run-47287774649]: https://github.com/ironafs/ironafs/actions/runs/47287774649
[run-47301934684]: https://github.com/ironafs/ironafs/actions/runs/47301934684
[run-47367892461]: https://github.com/ironafs/ironafs/actions/runs/47367892461
[run-47468162635]: https://github.com/ironafs/ironafs/actions/runs/47468162635
[run-47475401690]: https://github.com/ironafs/ironafs/actions/runs/47475401690
[run-47484059098]: https://github.com/ironafs/ironafs/actions/runs/47484059098
[run-47500473191]: https://github.com/ironafs/ironafs/actions/runs/47500473191
[run-47501520274]: https://github.com/ironafs/ironafs/actions/runs/47501520274
[run-47554727383]: https://github.com/ironafs/ironafs/actions/runs/47554727383
[job-144881429706]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429706
[job-144881429807]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429807
[job-144881429844]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429844
[job-144881429879]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429879
[job-144881429884]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429884
[job-144881429888]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429888
[job-144881429900]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429900
[job-144881429908]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429908
[job-144881429925]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429925
[job-144881429943]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429943
[job-144881429995]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429995
[job-144881430035]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881430035
[job-144881430044]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881430044
[job-144881430141]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881430141
[job-144935356792]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935356792
[job-144935357143]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357143
[job-144935357158]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357158
[job-144935357189]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357189
[job-144935357212]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357212
[job-144935357215]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357215
[job-144935357226]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357226
[job-144935357267]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357267
[job-144935357272]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357272
[job-144935357307]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357307
[job-144935357321]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357321
[job-144935357327]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357327
[job-144935357362]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357362
[job-144935357369]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357369
[job-145162569164]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162569164
[job-145162569826]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162569826
[job-145162569827]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162569827
[job-145162569975]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162569975
[job-145162570020]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162570020
[job-145162570051]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162570051
[job-145509988981]: https://github.com/ironafs/ironafs/actions/runs/47468162635/job/145509988981
[job-145509989178]: https://github.com/ironafs/ironafs/actions/runs/47468162635/job/145509989178
[job-145509989231]: https://github.com/ironafs/ironafs/actions/runs/47468162635/job/145509989231
[job-145509989283]: https://github.com/ironafs/ironafs/actions/runs/47468162635/job/145509989283
[job-145533534895]: https://github.com/ironafs/ironafs/actions/runs/47475401690/job/145533534895
[job-145533535108]: https://github.com/ironafs/ironafs/actions/runs/47475401690/job/145533535108
[job-145533535131]: https://github.com/ironafs/ironafs/actions/runs/47475401690/job/145533535131
[job-145533535286]: https://github.com/ironafs/ironafs/actions/runs/47475401690/job/145533535286
[job-145561497883]: https://github.com/ironafs/ironafs/actions/runs/47484059098/job/145561497883
[job-145561498020]: https://github.com/ironafs/ironafs/actions/runs/47484059098/job/145561498020
[job-145561498048]: https://github.com/ironafs/ironafs/actions/runs/47484059098/job/145561498048
[job-145561498103]: https://github.com/ironafs/ironafs/actions/runs/47484059098/job/145561498103

Written by codex:gpt-6.2-sol for the maintainer.
