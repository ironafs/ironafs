<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# RFC 4231 HMAC-SHA-256 conformance data

The RFC Editor published RFC 4231 in December 2005. The controller
retrieved the text at 10:01 UTC on 2026-12-21. Its SHA-256 is
`72178527ce93500e730bc8eb182b857e583096d652b64ece0879c52ba1df973b`.
<https://www.rfc-editor.org/rfc/rfc4231.txt>

The sole transcription contains the key, input and HMAC-SHA-256
output from each case in §§4.2–4.8. Case 5 supplies the leftmost
128 bits. All seven cases run and none are skipped. Identifiers,
prose and values for the other algorithms are outside this set.
The controller checked the errata at 10:02 UTC on 2026-12-21.
Editorial erratum 3853 supplies the missing equals sign in the key
label of §4.4 and changes no value.
<https://errata.rfc-editor.org/search/?rfc_number=4231>

The controller transcribed the seven cases independently and checked
all expected tags using OpenSSL 4.1.1 and Perl Digest::SHA 6.02,
including the retained prefix for case 5. Codex independently read
§§4.2–4.8 and wrote the sole transcription on 2026-12-21 before
consulting the controller's comparison data. All five fields of each
case agreed. [Review record](../../../../../docs/reviews/2026-12-21-77b-opaque-reference-hmac.md)

The rights statement concerns the RFC text and the intake found no
terms that reach the extracted values. Verdict UNVERIFIED. On
2026-11-22 the owner approved carrying the values in IronAFS's fixture
format on #77 and reaffirmed the terms decision on 2026-12-21. The
owner also approved P5 on 2026-12-21, allowing this one test-only data
child with integrity and computation checks on the same revision.
[Terms and decision](../../../../../LICENSES/LicenseRef-RFC4231-Values.txt)
[Provenance](../../../../../docs/provenance.md)

The accompanying NOTICE reproduces the statement with SHA-256
`9ee1ff2fc0b677e06dff4a95b55edec630d0e4c3a0978af50b517d145ed80420`.
The crate is unpublished. If distributed, carry the publisher's
statement and the terms record with the data. Apply the package
contents and licence check in ADR 0001 before publication.

```text
crates/ironafs-crypto/src/hmac256/rfc4231.rs  SHA-256 d3c4cc6762a3d614541b0b2fcc6b87fa4e346eb51c23742379b2f56cc6a0887e  run 7  skip 0
run ids: 1-7
```
