<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #51 first observation campaign acceptance evidence

**EXECUTED.** The maintainer signed the passing record for
`P20261208T150938Z-c5e368826004` on 2026-12-08. The campaign ran from
15:09:38 UTC to about 15:43:48 UTC on that date. It used the stock
OpenAFS client in read-only, unshaped observation windows. The
[Rx specification §12.1](../specs/rx.md#121-observed-behaviour) cites
all three capture IDs and describes the wire observations they support.

## Isolation check

The proof and campaign used the same lab revision. The six disposable
VMs ran on two host-only segments with no uplink or NAT. Only the lab
hop forwarded between those segments. The checks exercised the boundary
with marked probes and observed zero matching packets on the host uplink.
The permission run confirmed the sensor could see its positive control.

| Check | Run ID | Result |
|---|---|---|
| Permission | `P20261208T141429Z-2e5d2c4af1ba` | PASS. The sensor saw its marked control. |
| Known-bad controls (point 7) | `P20261208T142454Z-0b2b8575da67` | PASS. The pre-boot check refused an extra VM adapter. The network check refused a client attached to the server segment. |
| Isolation proof | `P20261208T143521Z-31667ba318aa` | PASS on points 1–6 and 8. The marked echo reached both capture points. The final inventory and host-channel checks passed. |
| Campaign | `P20261208T150938Z-c5e368826004` | PASS on points 1–6 and 8, all three capture windows, and the import. Cleanup verified all six VMs reverted and powered off and the host adapters were restored. |

## Manifest extract

The database server (`openafs-dbserver`), both fileservers
(`openafs-fileserver`), and the stock client (`openafs-client`) used
Debian package version `1.8.16.1-1`. The stamps are capture start and
stop in UTC. The SHA-256 values identify the two retained captures for
each manifest ID. The manifest IDs are also the observation IDs in
the Rx specification.

| Manifest ID | Scenario ID | Capture start–stop (UTC) | Client-side SHA-256 | Server-side SHA-256 |
|---|---|---|---|---|
| `OBS-7122f0e01c5f4e22-001` | `lookup` | 2026-12-08 15:16:48–15:21:58 | `0d0a0f7a6cca4a44f714249610f3430fe764582115374a569b494767c5e144da` | `bc16c2411795b65ff6b01e6d086994c97e4c799ac32bea0801be665428365456` |
| `OBS-7122f0e01c5f4e22-002` | `read` | 2026-12-08 15:22:22–15:27:32 | `f3a7915fd2159c8b80a3125000a39e82de3c7ee9eab4f3ed5193dfb4eda77254` | `51b37c4b559dda64c0fa97ee5da33559735c618a4734fa1ac609c690db0934db` |
| `OBS-7122f0e01c5f4e22-003` | `idle` | 2026-12-08 15:27:56–15:40:06 | `30a0fd3650adfb61a27eee8766c84c0bf9aa511c6886bf6381ae58580b65e5db` | `8608d1f1c907b1d660c239091725e39db8f0b340bf8206da42bddbfe3454a338` |

The manifest and capture digests were checked against the import report
and recomputed from the retained files. OpenAFS 1.8.11 and 1.6.25
remain unrun in the observation matrix. AuriStorFS remains deferred
pending the licence and terms check in [ADR 0001](../adr/0001-licence-and-dont-copy.md#test-tools-and-test-data).

## Independent review

Class I. The review covered the campaign summary, isolation check and
manifest extract in `66d10a13e7487f7559580f01ffae693a696b763b` to
`ba26a9e91c98c34e3e70a9b369a867705b18d3f9` (tree
`d6b882fd680583fba437fcbf660853cb447e7b70`). It checked the draft against
the verified run results, manifest fields and Rx §12.1 excerpt.

| Round | Seat | Verdict | Quota headroom before and after |
|---|---|---|---|
| 1 | Gemini `gemini-4-neon-medium`, Medium (uncalibrated on IronAFS) | PASS, zero findings | Not reported |

The controller resolved the review's evidence questions locally. The
ADR link resolves to the required licence and terms check. Each manifest
labels the two capture sides and records no shaping. The pinned lab
revision's point 6 check requires the marked echo in both directions in
both captures.
