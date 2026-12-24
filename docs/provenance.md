<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Provenance

IronAFS contains no code from OpenAFS, AuriStor, the Linux kernel's AFS, Rx
and FUSE implementations, or libfuse (the don't-copy rule, ADRs 0001 and
0007). This file lists any
third-party material copied into the repository under a licence compatible
with GPL-3.0-or-later, one row per file or portion, added in the same commit as
the material. A file not listed here is IronAFS's own.

| IronAFS file | Source (project, path @ revision) | Licence | What was taken |
|---|---|---|---|
| `LICENSE`, `LICENSES/GPL-3.0-or-later.txt` | The GNU General Public License, version 3, from the Free Software Foundation (via the REUSE tool) | Verbatim copying permitted by the FSF | The standard licence text, unmodified |
| `LICENSES/Apache-2.0.txt` | The Apache License, version 2.0, from the SPDX licence list via the REUSE tool | Apache-2.0 text | The standard licence text |
| `crates/ironafs-crypto/src/hmac256/rfc4231.rs` | RFC Editor, RFC 4231 §§4.2–4.8, December 2005, SHA-256 `72178527ce93500e730bc8eb182b857e583096d652b64ece0879c52ba1df973b` | LicenseRef-RFC4231-Values, UNVERIFIED, owner decision #77 on 2026-11-22 reaffirmed 2026-12-21 | Sole transcription of HMAC-SHA-256 cases 1–7 in IronAFS notation, test only, P5 approved 2026-12-21 |
| `crates/ironafs-crypto/tests/conformance/wycheproof-hmac-sha256/hmac_sha256_test.json` | Project Wycheproof, `testvectors_v1/hmac_sha256_test.json` at `e0df04e0c033f2d25c5051dd06230336c7822358` | Apache-2.0, CONFIRMED 2026-12-21 | Unmodified HMAC-SHA-256 conformance data |
| `crates/ironafs-crypto/tests/conformance/ietf-rfc4231/NOTICE` | RFC Editor, RFC 4231, Full Copyright Statement, December 2005 | LicenseRef-RFC4231-Values, owner decision #77 on 2026-11-22 reaffirmed 2026-12-21 | Publisher's copyright and terms statement accompanying the case values |
| `LICENSES/LicenseRef-RFC4231-Values.txt` | RFC Editor, RFC 4231, Full Copyright Statement, December 2005 | LicenseRef-RFC4231-Values, UNVERIFIED, owner decision #77 on 2026-11-22 reaffirmed 2026-12-21 | Publisher's statement in the dated terms record |
