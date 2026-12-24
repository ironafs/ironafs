<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Project Wycheproof HMAC-SHA-256 conformance data

Project Wycheproof is a C2SP community project. The controller retrieved
the raw 69,111-byte data file through the GitHub contents API at 10:01
UTC on 2026-12-21. The pinned revision is
`e0df04e0c033f2d25c5051dd06230336c7822358` (2025-10-07).
The sole retained upstream data file is unmodified.
<https://github.com/C2SP/wycheproof/blob/e0df04e0c033f2d25c5051dd06230336c7822358/testvectors_v1/hmac_sha256_test.json>

The controller inspected the schema at the same revision. Its SHA-256
is `c237935c2b8fefaad5c0afe8571e19a43b67281d4ccc0abb5c19a70af39a7ac5`.
Only the HMAC-SHA-256 set enters this directory. The reader follows
the schema at its pinned locator. That schema and the data file define
the inventory below.
<https://github.com/C2SP/wycheproof/blob/e0df04e0c033f2d25c5051dd06230336c7822358/schemas/mac_test_schema_v1.json>

Terms CONFIRMED under ADR 0001's allowlist. The controller checked
the repository licence on 2026-12-21. The upstream licence SHA-256 is
`58d1e17ffe5109a7ae296caafcadfdbe6a7d176f0bc4ab01e12a689b0499d8bd`.
The revision has no NOTICE file and the checked licence and README
carry no copyright line. IronAFS records the publisher's name.
Publication must carry the Apache 2.0 text and attribution if it
ships the corpus.
<https://github.com/C2SP/wycheproof/blob/e0df04e0c033f2d25c5051dd06230336c7822358/LICENSE>
[Licence](../../../../../LICENSES/Apache-2.0.txt)
[Provenance](../../../../../docs/provenance.md)

The file has 174 cases in six groups. The runner generates tags for
the 54 valid cases with a 32-byte key. The first range compares 256
bits and the second compares the leftmost 128 bits. The 108
ModifiedTag cases exercise verification and are skipped. The
remaining 12 valid cases have a 16- or 65-byte key and are skipped
under the public key-width rule. No other dispositions occur.

```text
crates/ironafs-crypto/tests/conformance/wycheproof-hmac-sha256/hmac_sha256_test.json  SHA-256 2d201cfa61d1bf95e6f5d07d96634b4a348b31e8eaa277ad7c8d09677b7a743f  run 54  skip 120
run ids: 1-27,82-108
verification-only ids: 28-81,109-162
key-width ids: 163-174
```
