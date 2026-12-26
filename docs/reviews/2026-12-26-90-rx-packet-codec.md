<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The Rx packet codec and the null class (#90)

Class S. The first part of [#90](https://github.com/ironafs/ironafs/issues/90): the packet codec with its fuzz target, and the null security class. Connections, calls, timers and sockets stay open there.

- Base: `main` at `40afa528117202bc87edbadef924dd727085fa05`
- `codex:gpt-6.2-sol` wrote the codec, its tests, the reduced samples' test and three rounds of repairs. `claude-code:claude-opus-5-6` wrote the samples' tool, the last two repairs, the join with `main` and this record. Claude and GPT wrote the contract. So the seats are Gemini's and GLM's.

## What changes

- **Decoding** (`src/packet.rs`): `Frame::decode` checks a datagram's size, source, header, type and call number, and `Frame::decode_body` reads DATA, ACK and ABORT. It allocates nothing, and each refusal has one named reason.
- **Encoding**: a request in one packet, and the two forms of ACK that Q1, row 6, allows. A field outside those rules is refused and the buffer stays as it was.
- **The null class** (`src/security.rs`) passes a payload through unchanged.
- **Abort codes are signed** in `src/rpc.rs` and in the seams page, as `rx.md` 5.1, point 4, reads them.
- **`rx.md`** says in 10.1 and 10.3 which vectors and refusals differ while Q1 holds, and in Q1, rows 5 and 7, which refusal comes first. No rule for the wire changes.
- **Ten samples** of observed packets (`tests/fixtures/packet`), and a fuzz target with seven seeds.

## What it does not do

Nothing calls it yet. It does not match a packet to a connection or a call: the comment on `decode_body` names what its caller must have checked. It cannot send an ABORT or a BUSY, or an ACK that reports packets out of order, and it refuses the extended ACK. It has no encryption.

## The sections

The code implements sections of [rx.md](../specs/rx.md), a `draft` specification, and rests on others of it (docs/specs/README.md, "Status"):

- implemented: 5.1 to 5.5 as Q1 narrows them, for one packet at a time; 5.8, for the null class; 5.9, point 1, for the shape of an ABORT; 6; 7, for the refusals of one packet; and Q1, rows 1, 3, 5, 6, 7 and 9;
- tested by: 10.1, 10.2 and 10.3.

GLM read 5.1 to 5.5, 5.8, 5.9 point 1, 6, 7, 10.1 to 10.3 and the six rows of Q1 whole, as a reviewer of the draft. Gemini opened the whole page in round 1, and these sections again in round 4 (its transcript shows the ranges).

## The samples

Ten files hold 54 packets: 23 DATA, 26 ACK, 4 ABORT and one of a type that Rx does not use. A program of the project cut them from the lab's recordings and replaced the connection identity and every payload by made-up octets; no model read a recording. Gemini checked their form and that nothing in them names a machine, a network, a cell, a user or a key (three rounds, the last PASS). The owner was asked to look at them and allowed their publication on 2026-12-26: "The ten packet samples may be published" (docs/specs/README.md, rule 14).

## Evidence

EXECUTED on macOS Arm64:

- `cargo xtask check` at `cfaf59cb` ends with exit 0, with 2,974 tests passed and 2 skipped.
- 27 tests of the crate, and 10,000 runs of the fuzz target. The tests compare every result with a second decoder, written from the page for the tests.
- Each of 19 faults planted one at a time made a named test fail, among them a swapped pair of ACK words, a refused later DATA packet, an ABORT refused for a field that must be ignored, and an ACK that acknowledges less than it echoes.
- A reviewer's own decoder agreed with the codec on 3,000,000 generated datagrams.

## Seats

| Round | Seat | What | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1 | `gemini:gemini-4-neon-high`, with the repository, read-only | the whole change at `bef84607` | FAIL 0/6/3 |
| 1, extra | `claude-code:claude-opus-5-6`, a fresh session; not a required seat, for Claude wrote part of the contract | the same, with 3,000,000 datagrams against a decoder of its own | FAIL 0/1/3; security PASS |
| 2 | the seat of round 1, a new session | the repairs at `96bf2042` and the whole change | PASS 0/0/3 |
| 3 | `glm:glm-5.3` at max, with the repository, read-only | the whole change at `6ef1419e`, with its security | 0/1/2; security PASS |
| 4 | `glm:glm-5.3`, the session of round 3 | the repair of its findings, and whether its verdict holds at `03fb9a73` | PASS 0/0/0; security PASS |
| 4 | `gemini:gemini-4-neon-high`, a new session | the same, with its security | PASS 0/0/1 |
| 5 | `gemini:gemini-4-neon-high`, a new session | the repair of that minor, the whole change at `cfaf59cb`, with its security, and three notes | PASS 0/0/0; security PASS |

No reviewer found a packet that the codec reads wrongly.

Round 1. Both reviews found the tests too weak: a decoder that refuses later DATA packets, or swaps two words of an ACK, passed them. The second decoder of the tests now checks every field and every refusal in order. The other findings of Gemini and their ends:

1. `decode_body` chose the null class itself. The caller passes it now, and the comment names the checks that come before. Gemini asked for a type that proves them; the maintainer left that to the connection table, the next part of #90. Gemini accepted this in round 2, and GLM was asked in round 3 and confirmed it.
2. The order of refusals for a short extended ACK, and the reason of a dropped ABORT, were not written down. Q1, rows 5 and 7, say them now.
3. Two scoped IPv6 addresses were said to compare as equal. Refuted by a run: they differ, and a test holds that.
4. Three contradictions between Q1 and the test vectors: 10.1 and 10.3 name the overriding rows now.
5. Abort codes were unsigned in `rpc.rs`. Repaired.
6. Names that no caller needs are private now, `encode_ack` refuses an ACK that acknowledges less than it echoes, and the shared assertion names its caller.

Round 2, three minors, all repaired in `d7b547af`: a sentence of 10.3 that took in ACK by mistake, the seams page's unsigned abort code, and a check of the two decoding steps apart.

Round 3, one major and two minors, all in text, repaired in `03fb9a73`: the page did not say that Q1, row 6, forbids sending golden vector G4; it called G2 and G3 vectors to send, though the codec has no encoder for them, and no test held G6's own octets; and a comment named the ABORT's length check as the caller's.

Round 4, one minor from Gemini: the listed octets of G3, G4 and G5 stood in no test either. `cfaf59cb` tests G3 to G6 at their own octets. It changes tests and one sentence of 10.1, so GLM's pass of round 4 carries over (docs/workflow.md §3, step 7).

There were five rounds of repairs, counting the one that brought in the samples. The maintainer decided them under the owner's standing word that fix rounds are the maintainer's to decide; the approval of the merge covers rounds 3 to 5.

## Consistency pass

Commit: cfaf59cb161fae7de092124fb2644d76b9d6358a

`cargo xtask reuse-report 40afa528117202bc87edbadef924dd727085fa05..cfaf59cb161fae7de092124fb2644d76b9d6358a`, floor 40, cap 5: 89 definitions, one line for each. `codex:gpt-6.2-sol` wrote the notes. `gemini:gemini-4-neon-high` checked 86 of them against the code and the report and corrected 38, most of which had called new code old. `claude-code:claude-opus-5-6` checked those 38 and corrected the text of four. The three notes on the tests of G3 to G6 are Claude's, and Gemini checked them. The owner allows Claude and GPT to write these notes, though both have a part in the change (2026-12-25). No finding is open.

- [departure] crates/ironafs-rx/src/packet.rs:11 - HEADER_SIZE	const	312..346 | FUSE request and reply sizes describe different headers; 28 also matches an OS address size by value alone.
- [new] crates/ironafs-rx/src/packet.rs:13 - PACKET_MAX	const	399..434 | Compared XDR limits and FUSE request caps. These are the Rx datagram and DATA bounds.
- [new] crates/ironafs-rx/src/packet.rs:15 - PAYLOAD_MAX	const	481..537 | Compared XDR limits and FUSE request caps. These are the Rx datagram and DATA bounds.
- [departure] crates/ironafs-rx/src/packet.rs:17 - DATA	const	539..558 | The score-100 descriptor-data byte has no role in Rx type dispatch.
- [new] crates/ironafs-rx/src/packet.rs:18 - ACK	const	559..577 | Compared Rx type and flag siblings and the equal-valued OS/event constants. Values are defined per Rx type and flag field.
- [new] crates/ironafs-rx/src/packet.rs:19 - ABORT	const	578..598 | Compared Rx type and flag siblings and the equal-valued OS/event constants. Values are defined per Rx type and flag field.
- [new] crates/ironafs-rx/src/packet.rs:20 - INITIATOR	const	599..626 | Compared Rx type and flag siblings and the equal-valued OS/event constants. Values are defined per Rx type and flag field.
- [new] crates/ironafs-rx/src/packet.rs:21 - REQUEST_ACK	const	627..656 | Compared Rx type and flag siblings and the equal-valued OS/event constants. Values are defined per Rx type and flag field.
- [new] crates/ironafs-rx/src/packet.rs:22 - LAST	const	657..679 | Compared Rx type and flag siblings and the equal-valued OS/event constants. Values are defined per Rx type and flag field.
- [new] crates/ironafs-rx/src/packet.rs:23 - EXTENDED	const	680..706 | Compared Rx type and flag siblings and the equal-valued OS/event constants. Values are defined per Rx type and flag field.
- [new] crates/ironafs-rx/src/packet.rs:24 - JUMBO	const	707..730 | Compared Rx type and flag siblings and the equal-valued OS/event constants. Values are defined per Rx type and flag field.
- [new] crates/ironafs-rx/src/packet.rs:25 - ACK_FIXED	const	731..759 | Compared FUSE fixed-prefix and padding sizes and the adjacent Rx size rules. These are the fixed, padding and advertisement lengths or values of an Rx ACK.
- [new] crates/ironafs-rx/src/packet.rs:26 - ACK_RESERVED	const	760..790 | Compared FUSE fixed-prefix and padding sizes and the adjacent Rx size rules. These are the fixed, padding and advertisement lengths or values of an Rx ACK.
- [new] crates/ironafs-rx/src/packet.rs:27 - ACK_TRAILERS	const	791..842 | Compared FUSE fixed-prefix and padding sizes and the adjacent Rx size rules. These are the fixed, padding and advertisement lengths or values of an Rx ACK.
- [new] crates/ironafs-rx/src/packet.rs:28 - ACK_BODY_MIN	const	843..901 | Compared FUSE fixed-prefix and padding sizes and the adjacent Rx size rules. These are the fixed, padding and advertisement lengths or values of an Rx ACK.
- [departure] crates/ironafs-rx/src/packet.rs:32 - Header	struct	970..1696 | The FUSE header carries different values. Rx keeps the raw identity fields on read and exposes only caller-chosen metadata for canonical sends.
- [new] crates/ironafs-rx/src/packet.rs:60 impl(Header) from_initiator	fn	1779..1880 | Compared the adjacent flag readers and FUSE Opcode::needs_reply. Each predicate answers a separate Rx header question.
- [new] crates/ironafs-rx/src/packet.rs:66 impl(Header) requests_ack	fn	1949..2092 | Compared the adjacent flag readers and FUSE Opcode::needs_reply. Each predicate answers a separate Rx header question.
- [new] crates/ironafs-rx/src/packet.rs:72 impl(Header) is_last	fn	2154..2271 | Compared the adjacent flag readers and FUSE Opcode::needs_reply. Each predicate answers a separate Rx header question.
- [new] crates/ironafs-rx/src/packet.rs:79 - DropReason	enum	2324..3213 | Compared RpcError and FUSE malformed/encode errors. These represent packet refusal with tag-only data.
- [new] crates/ironafs-rx/src/packet.rs:111 impl(fmt,::,Display,for,DropReason) fmt	fn	3254..4009 | Compared RpcError and the ranked Display implementations. The text names this specific Rx refusal without peer fields.
- [new] crates/ironafs-rx/src/packet.rs:139 - normalize_peer	fn	4287..4607 | Validates Peer against IPv4-mapped IPv6 addresses and port zero for Frame::decode. Compared the independent test oracle tests/it/decode_invariants.rs::expected_header (score 40) and ironafs-os, which has no peer-address normaliser.
- [new] crates/ironafs-rx/src/packet.rs:153 - Frame	struct	4672..4797 | Compared FUSE Session::decode and XDR borrowed views. This is the checked Rx header/body boundary before lookup.
- [departure] crates/ironafs-rx/src/packet.rs:167 impl(<,'a,>,Frame,<,'a,>) decode	fn	5113..6918 | Compared FUSE Session::decode, request::decode and XDR decode. Rx has a different header, endian, source checks and dispatch.
- [new] crates/ironafs-rx/src/packet.rs:218 impl(<,'a,>,Frame,<,'a,>) header	fn	6997..7076 | Compared neighboring accessors and the FUSE header helper. These expose fields already validated by the Rx prefix.
- [new] crates/ironafs-rx/src/packet.rs:224 impl(<,'a,>,Frame,<,'a,>) peer	fn	7133..7206 | Exposes the normalised source Peer validated by normalize_peer during Frame::decode. Compared adjacent Frame::header and FUSE request header helpers.
- [new] crates/ironafs-rx/src/packet.rs:238 impl(<,'a,>,Frame,<,'a,>) decode_body	fn	7702..8543 | Dispatches Rx DATA, ACK, and ABORT bodies using NullClass::open and Frame::decode_ack. Compared ranked ironafs-fuse/src/request.rs::decode_body, which decodes FUSE opcodes under session rules.
- [new] crates/ironafs-rx/src/packet.rs:261 impl(<,'a,>,Frame,<,'a,>) decode_ack	fn	8549..9896 | Compared FUSE Reader and XDR scalar views. The count and three reserved octets produce an unaligned Rx-specific trailer start.
- [new] crates/ironafs-rx/src/packet.rs:299 - Body	enum	9939..10149 | Compared FUSE request and XDR borrowed values. These retain the Rx body and table in the receive buffer.
- [new] crates/ironafs-rx/src/packet.rs:310 - AckBody	struct	10209..10814 | Compared FUSE request and XDR borrowed values. These retain the Rx body and table in the receive buffer.
- [new] crates/ironafs-rx/src/packet.rs:331 impl(AckBody,<,'_,>) reports	fn	10895..11024 | Compared raw ACK entries and xtask's reports name match. This yields one low-bit Rx selective report per entry.
- [departure] crates/ironafs-rx/src/packet.rs:338 - SendHeader	struct	11086..11455 | The FUSE header carries different values. Rx keeps the raw identity fields on read and exposes only caller-chosen metadata for canonical sends.
- [new] crates/ironafs-rx/src/packet.rs:354 - OutgoingAck	enum	11603..12232 | Compared the adjacent receive AckBody and FUSE reply forms. This restricts sends to Q1's three ACK forms.
- [new] crates/ironafs-rx/src/packet.rs:378 - EncodeRefused	struct	12299..12369 | Zero-sized unit error signalling refused Rx packet encoding without mutating the output buffer. Compared RpcError, FUSE EncodeError, and the four score-60 unit error structs (ironafs-crypto TooLong/WrongKeyLength and ironafs-test-support TimeOverflow).
- [new] crates/ironafs-rx/src/packet.rs:381 impl(fmt,::,Display,for,EncodeRefused) fmt	fn	12413..12515 | Compared RpcError and the ranked Display implementations. The text names this specific Rx refusal without peer fields.
- [reuses] crates/ironafs-rx/src/packet.rs:404 - encode_request	fn	13082..13721 | Uses the Rx shared send header and output checks and NullClass::seal. The sim envelope match frames a different request contract.
- [reuses] crates/ironafs-rx/src/packet.rs:430 - encode_ack	fn	13956..15429 | Uses packet_output, send_header, and write_header shared with encode_request, and enforces Q1's Requested bound (1 <= previous_packet < first_packet) before writing.
- [new] crates/ironafs-rx/src/packet.rs:475 - packet_output	fn	15431..15786 | Compared XDR encode_into and FUSE wire output. This validates a fixed caller buffer and Rx identity before writing.
- [new] crates/ironafs-rx/src/packet.rs:488 - send_header	fn	15788..16208 | Compared the Rx receive header, sim envelope and FUSE write helpers. Together these write one canonical Rx header for both forms.
- [new] crates/ironafs-rx/src/packet.rs:504 - write_header	fn	16210..16876 | Compared the Rx receive header, sim envelope and FUSE write helpers. Together these write one canonical Rx header for both forms.
- [new] crates/ironafs-rx/src/packet/tests.rs:9 - source_is_unchanged_or_refused_before_type	fn	201..1503 | Unit-tests crate-private normalize_peer and Frame::decode source acceptance, refusal, and precedence over unknown type using the octets of G1, written inline because a pure crate reads no file (ADR 0004, C4, point 1). Compared tests/it/reject.rs (which cannot call normalize_peer) and ranked ironafs-sim/src/sched/tests.rs::boot_in (unrelated test helper).
- [extends] crates/ironafs-rx/src/rpc.rs:172 - Response	enum	5624..5775 | Keeps the existing RPC response enum and gives its ABORT arm the signed code type of Body::Abort.
- [extends] crates/ironafs-rx/src/rpc.rs:182 - RpcError	enum	5925..6606 | Keeps the existing RPC error and its formatter, with the signed code type of Body::Abort.
- [new] crates/ironafs-rx/src/security.rs:10 - SecurityLevel	enum	264..394 | Protection-level enum for Rx security classes (currently None). Compared rpc::SecurityFailure and borrowed ironafs-xdr types.
- [new] crates/ironafs-rx/src/security.rs:17 - NullClass	struct	428..503 | Unit struct representing the null Rx security class. Compared rpc::SecurityFailure and borrowed ironafs-xdr types.
- [new] crates/ironafs-rx/src/security.rs:21 - SealedData	struct	568..809 | Crate-private borrowed output of NullClass::seal holding payload and security_specific. Compared packet::Body, rpc::SecurityFailure, and borrowed ironafs-xdr views.
- [new] crates/ironafs-rx/src/security.rs:29 impl(SecurityObject,for,NullClass) index	fn	851..890 | Implements SecurityObject::index for NullClass returning 0. Compared zero-valued sibling NullClass::overhead (score 60) and ranked ironafs-events index/version methods, which have separate meanings.
- [new] crates/ironafs-rx/src/security.rs:33 impl(SecurityObject,for,NullClass) level	fn	896..964 | Implements SecurityObject::level for NullClass returning SecurityLevel::None. Compared ranked ironafs-events HealthReason::level/Health::level and ironafs-os cmsghdr::level, which have unrelated meanings.
- [new] crates/ironafs-rx/src/security.rs:37 impl(SecurityObject,for,NullClass) overhead	fn	970..1015 | Implements SecurityObject::overhead for NullClass returning 0. Compared zero-valued sibling NullClass::index (score 60) and ranked ironafs-config/ironafs-crypto getters, which have separate meanings.
- [new] crates/ironafs-rx/src/security.rs:45 impl(NullClass) seal	fn	1105..1329 | Crate-private inherent method on NullClass returning SealedData in place with security_specific 0 for packet::encode_request. Compared NullClass::open and ironafs-crypto helpers, none of which implement Rx null sealing.
- [new] crates/ironafs-rx/src/security.rs:55 impl(NullClass) open	fn	1406..1554 | Crate-private inherent method on NullClass returning the DATA slice unchanged for Frame::decode_body. Compared NullClass::seal, the ranked FUSE and ScriptedCore open methods, and the free function ironafs-os::linux_udp6::open, which do distinct work.
- [new] crates/ironafs-rx/src/security/tests.rs:11 - null_class_has_no_protection_or_overhead	fn	257..486 | Compared the existing RpcError unit tests. Verifies metadata via the existing dynamic seam.
- [new] crates/ironafs-rx/src/security/tests.rs:19 - null_seal_and_open_borrow_any_data	fn	488..1196 | Compared the G1 public packet and existing Rx seam tests. Verifies sufficient in-place null behavior without a call.
- [new] crates/ironafs-rx/tests/it/decode_invariants.rs:13 - PEER	const	396..512 | Shared synthetic Peer constant (192.0.2.1:7000) for Rx integration tests and fuzz/fuzz_targets/ironafs-rx_packet.rs. Compared ranked ironafs-sim PEER constants, which hold ClientId(1) for simulator state.
- [departure] crates/ironafs-rx/tests/it/decode_invariants.rs:18 - word	fn	514..636 | The FUSE test helper is little-endian. The Rx oracle independently reads a big-endian word at a specified offset.
- [departure] crates/ironafs-rx/tests/it/decode_invariants.rs:23 - expected_header	fn	714..1677 | Independently checks datagram length, IPv4-mapped IPv6 and port-zero source rules, type, context, and jumbo precedence instead of calling Frame::decode or normalize_peer so the oracle verifies production header decoding without circularity.
- [departure] crates/ironafs-rx/tests/it/decode_invariants.rs:52 - expected_body	fn	1758..2340 | Independent body-stage oracle taking only raw input, packet type, and flags instead of calling Frame::decode_body or Frame::decode_ack so production body decoding cannot supply its own expected result.
- [new] crates/ironafs-rx/tests/it/decode_invariants.rs:69 - check_input	fn	2342..5877 | Shared Rx decode and re-encode oracle for integration tests and fuzz/fuzz_targets/ironafs-rx_packet.rs, calling expected_header, expected_body, word, and check_ack. Compared ranked check_input oracles in ironafs-crypto, ironafs-config, ironafs-fuse, and ironafs-os, which check other crates.
- [departure] crates/ironafs-rx/tests/it/decode_invariants.rs:166 - check_ack	fn	5879..8117 | Independently checks ACK wire fields, trailer words (via word), and the low-bit report predicate instead of sharing AckBody::reports's logic so tests verify AckBody::reports and encode_ack without circularity.
- [new] crates/ironafs-rx/tests/it/fixtures.rs:13 - Outcome	enum	315..403 | Names the Q1 packet and refusal outcomes. The ranked xtask Outcome records the status of a test run.
- [new] crates/ironafs-rx/tests/it/fixtures.rs:20 - Fixture	struct	405..508 | Holds a reduced-text file name, checksum and line expectations. The ranked peer fixture holds read outcomes and the xtask fixture represents a generated workspace.
- [new] crates/ironafs-rx/tests/it/fixtures.rs:29 - FIXTURES	const	637..2841 | Table of the ten reduced-observation files under tests/fixtures/packet/ with each file's FNV-1a checksum, physical line numbers, and Q1 Outcome. Compared tests/it/seed_replay.rs's seed list and the ironafs-crypto CorpusFile records (type in tests/it/support.rs, FILE constants in rfc4231.rs and wycheproof.rs), which pin one file each by SHA-256 and run counts, not packet lines and outcomes.
- [new] crates/ironafs-rx/tests/it/fixtures.rs:117 - reduced_packets_decode_from_crate_fixtures	fn	2843..4472 | Verifies the exact inventory and FNV-1a checksums of the ten files in tests/fixtures/packet/ and passes each nonblank, non-comment line to check_packet. Compared packet_seeds_replay, ironafs-xdr/tests/it/support.rs::read_decode_seed, ironafs-sim::stream::stream_seed (the same FNV-1a fold over a label, but returned only after mixing with a run seed and incarnation, so it gives no plain file checksum), and the other ranked helpers.
- [reuses] crates/ironafs-rx/tests/it/fixtures.rs:162 - check_packet	fn	4474..6618 | Calls decode_invariants::check_input with PEER to check each hex-decoded fixture packet before verifying Frame::header().sequence and Body fields against the text notes; hex decoding is local because ranked ironafs-crypto::hmac256::tests::rfc_hex and the unranked test helpers ironafs-crypto/tests/it/support.rs::decode_hex and ironafs-xdr/tests/it/support.rs::hex are private to other crates' tests.
- [new] crates/ironafs-rx/tests/it/golden.rs:14 - G1	const	416..593 | Compared section 10.1 and nearby synthetic fixtures. These hold independent Rx octets or the corresponding input metadata.
- [new] crates/ironafs-rx/tests/it/golden.rs:18 - SEND	const	595..759 | Compared section 10.1 and nearby synthetic fixtures. These hold independent Rx octets or the corresponding input metadata.
- [new] crates/ironafs-rx/tests/it/golden.rs:27 - ACK_HEADER	const	832..990 | Compared section 10.1 and nearby synthetic fixtures. These hold independent Rx octets or the corresponding input metadata.
- [new] crates/ironafs-rx/tests/it/golden.rs:31 - ADVERTISEMENTS	const	992..1100 | Compared section 10.1 and nearby synthetic fixtures. These hold independent Rx octets or the corresponding input metadata.
- [reuses] crates/ironafs-rx/tests/it/golden.rs:35 - request_matches_g1_and_borrows_payload	fn	1102..2342 | Uses shared fixtures G1, SEND, and PEER and calls decode_invariants::check_input on the noncanonical status/index/security_specific variation.
- [new] crates/ironafs-rx/tests/it/golden.rs:76 - request_ack_delay_and_ping_response_match_q1_bytes	fn	2344..4074 | Golden test encoding all three Q1 OutgoingAck forms and decoding them back with NullClass, using shared fixtures SEND, ACK_HEADER, ADVERTISEMENTS, and PEER. Compared adjacent golden.rs tests, which exercise receive-only ACKs, ABORTs, and DATA.
- [reuses] crates/ironafs-rx/tests/it/golden.rs:137 - g4_decodes_to_its_listed_fields	fn	4076..4677 | Uses ACK_HEADER, ADVERTISEMENTS and check_input. The candidate request_ack_delay_and_ping_response_match_q1_bytes checks what the encoder writes; this one decodes the listed octets of G4, which the encoder may not write.
- [new] crates/ironafs-rx/tests/it/golden.rs:158 - plain_ack_preserves_unaligned_words_and_ignores_extras	fn	4679..6139 | Golden test decoding a noncanonical plain ACK with unaligned trailers, excess octets, and two report entries using ACK_HEADER and PEER. Compared adjacent golden.rs tests, which cover canonical outgoing ACKs and 255-entry ACKs.
- [new] crates/ironafs-rx/tests/it/golden.rs:198 - plain_ack_reads_all_255_base_entries	fn	6141..6893 | Golden test decoding a 255-entry plain ACK using ACK_HEADER, ADVERTISEMENTS, and PEER. Compared adjacent golden.rs ACK tests and reject.rs::encoding_refuses_invalid_arguments_without_touching_output.
- [new] crates/ironafs-rx/tests/it/golden.rs:220 - abort_reads_g2_g7_and_sr4_as_signed	fn	6895..7577 | Golden test decoding five signed ABORT bodies (G2, G7, and SR4) from inline bytes with PEER. Compared adjacent golden.rs tests and reject.rs::abort_needs_acceptor_direction_nonzero_call_and_four_octets.
- [reuses] crates/ironafs-rx/tests/it/golden.rs:241 - abort_ignores_non_direction_flags_and_advisory_fields	fn	7579..8100 | Uses Frame::decode and the shared oracle on G2 with ignored fields and the request-ack bit set.
- [reuses] crates/ironafs-rx/tests/it/golden.rs:252 - nonfinal_data_keeps_full_nonzero_sequence_and_payload	fn	8102..8490 | Uses the G1 bytes and the shared oracle to check that the decoder preserves later full sequence words with payload.
- [new] crates/ironafs-rx/tests/it/golden.rs:263 - reply_data_is_opaque_even_when_empty	fn	8492..9124 | Golden test decoding 0-byte and 440-byte final reply DATA built from G1[..28] with PEER. Compared adjacent golden.rs DATA tests and reject.rs::size_precedes_source_and_cap_is_inclusive.
- [new] crates/ironafs-rx/tests/it/golden.rs:279 - data_advisory_and_reserved_bits_do_not_reject	fn	9126..9802 | Golden test decoding a mutated copy of G1 with epoch bit 31, flags 0xdf, and all-0xff advisory/class bytes using PEER. Compared adjacent golden.rs DATA tests and reject.rs::size_precedes_source_and_cap_is_inclusive.
- [new] crates/ironafs-rx/tests/it/reject.rs:17 - size_precedes_source_and_cap_is_inclusive	fn	414..974 | Tests TooShort/TooLong precedence over BadSource and inclusive 1444-byte acceptance using G1 and PEER. Compared adjacent reject.rs precedence tests and golden.rs DATA tests.
- [new] crates/ironafs-rx/tests/it/reject.rs:33 - types_are_classified_before_context_or_body	fn	976..1635 | Tests packet_type classification across all 256 values and type-13 refusal using G1 and PEER. Compared adjacent reject.rs precedence tests and ironafs-xdr/tests/it/reject.rs.
- [new] crates/ironafs-rx/tests/it/reject.rs:55 - context_precedes_jumbo_and_data_requires_valid_sequence_and_shape	fn	1637..2331 | Tests BadContext-before-Jumbo precedence, BadSequence, and EmptyData on mutated copies of G1 with PEER. Compared adjacent reject.rs tests.
- [new] crates/ironafs-rx/tests/it/reject.rs:80 - ack_requires_full_plain_body_and_extended_flag_always_refuses	fn	2333..3227 | Tests AckShort length boundaries and AckTrailerCount when EXTENDED is set on an ACK built from G1[..28] with PEER. Compared adjacent reject.rs tests.
- [new] crates/ironafs-rx/tests/it/reject.rs:111 - g3_g5_and_g6_are_refused_at_their_listed_octets	fn	3229..4616 | Compared with plain_ack_reads_all_255_base_entries at crates/ironafs-rx/tests/it/golden.rs:198, which accepts a plain ACK with 255 entries. This one feeds the listed octets of G3, G5 and G6 and expects a refusal for each.
- [new] crates/ironafs-rx/tests/it/reject.rs:147 - body_refusal	fn	4618..4786 | The report ranks no candidate. It shortens the decode_body refusals of g3_g5_and_g6_are_refused_at_their_listed_octets; the older tests of the file write the same three calls out inside their own comparison.
- [new] crates/ironafs-rx/tests/it/reject.rs:155 - abort_needs_acceptor_direction_nonzero_call_and_four_octets	fn	4788..5407 | Tests AbortLength and Unmatched (initiator flag or zero call) on an ABORT built from G1 with PEER. Compared adjacent reject.rs tests.
- [new] crates/ironafs-rx/tests/it/reject.rs:175 - encoding_refuses_invalid_arguments_without_touching_output	fn	5409..7183 | Tests EncodeRefused cases for encode_request and encode_ack (including Requested bounds) and checks that the output sentinel stays untouched, using SEND and PEER. Compared adjacent reject.rs and golden.rs tests and ironafs-xdr/tests/it/reject.rs.
- [new] crates/ironafs-rx/tests/it/reject.rs:234 - refusal_messages_match_counter_names	fn	7185..8128 | Compared the adjacent RpcError vocabulary table and codec reject cases. Checks all 14 DropReason names and EncodeRefused defined by rx.md 5.11 through their Display implementations in packet.rs.
- [reuses] crates/ironafs-rx/tests/it/roundtrip.rs:13 - encoded_fields_round_trip	fn	393..2987 | Uses ironafs_test_support::Source, decode_invariants::PEER, and decode_invariants::check_input to round-trip 256 seeded encode_request and encode_ack cases, generating Requested ACKs with 1 <= previous_packet < first_packet.
- [reuses] crates/ironafs-rx/tests/it/seed_replay.rs:13 - packet_seeds_replay	fn	282..1214 | Calls decode_invariants::check_input with PEER to replay the seven tracked seeds under fuzz/seeds/ironafs-rx_packet/ with exact lengths and outcomes, matching the pattern of the ranked ironafs-crypto and ironafs-os replay_seed functions.
