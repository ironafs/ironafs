<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Opaque reference HMAC

Status: draft (2026-12-21). Raised in issue #77.

Kind: behaviour. Class: S. This crate computes opaque references and
holds and erases installation key material.

## 1. What this implements

[ADR 0004, C4](../adr/0004-architecture-1-core.md#c4-crates-and-their-dependency-rules),
points 1, 4 and 7 (**Working**), the parts that apply:

> Every pure crate is `#![no_std]` with `extern crate alloc`,
> unconditionally: it has no `std` feature, no Cargo features, no build
> script, and its normal dependencies are pure crates only, or crates
> an ADR names on the pure allowlist (empty today), each itself
> unconditionally `no_std` with no build script, procedural macro,
> `links` key or features.

> - no shipped crate reaches `ironafs-sim` or `ironafs-test-support`
>   through normal or build dependencies, directly or through other
>   crates.

> The `Clock` and `Rng` interfaces and the time types are in
> `ironafs-time` (point 1). The production clocks are in `ironafs-os`
> (C37), and the production `Rng` is the cryptographic random source
> behind `ironafs-crypto` (C5, point 1).

[ADR 0004, C5](../adr/0004-architecture-1-core.md#c5-the-cryptography-boundary-and-the-operating-system-bindings),
points 1 and 5 (**Working**), the parts that apply:

> `ironafs-crypto` is an interface in the pure layer. Protocol crates
> call only it.

> It offers no comparison or verification, and no session, token or
> packet key passes through it. Its key material is zeroed through the
> volatile wipe of point 5, which the composition supplies, since a
> pure crate cannot depend on `ironafs-os` (O28, point 2).

> At the provider's adoption the provider takes its
> place and it leaves the shipped build; it may stay in the tests as
> a cross-check.

> the volatile wipe that zeroes key
> material and token buffers (O28, point 2)

C5.1's dated exception limits the in-house implementation to the
control IPC schema digest and the installation key's opaque references.
It ends at adoption of a provider for both functions. A provider adopted
for other operations alone does not end it. C5.1 also requires
independent SHA vectors and individually named RFC 4231 cases before
shipping.

[ADR 0004, O5](../adr/0004-architecture-3-operations.md#o5-no-secret-in-a-log-a-capture-or-a-support-bundle),
point 1 (**Firm**):

> Secret types (tokens, keys, session keys, Kerberos tickets) cannot
> become event fields. The type system refuses them, and formatting a
> secret type prints a redaction marker.

[ADR 0004, O6](../adr/0004-architecture-3-operations.md#o6-default-redaction-and-opaque-references),
points 2 and 3 (**Working**), the parts that apply:

> Where records must be correlated, the daemon computes an opaque
> reference: HMAC-SHA-256 under a protected installation key, over a
> canonical encoding of the object kind, the cell and the native id.

> The key never appears in a support bundle or in configuration output.
> The daemon keeps no reverse table.

[ADR 0004, O28](../adr/0004-architecture-3-operations.md#o28-constant-time-comparison-and-zeroisation-at-named-places),
points 2 and 3 (**Firm**), the parts that apply:

> Key material is zeroed when its use ends.

> The places are named in code and listed in the specification for each
> component, so a review can check the list is complete.

[ADR 0005, row and sheet 24](../adr/0005-ironafs-os.md#2-the-closed-list)
set the contract of `wipe(&mut [u8])`, its limits and its per-target
release gate. The volatile stores enforce the addressed-byte guarantee.

[Issue #77](https://github.com/ironafs/ironafs/issues/77) records the
owner's 2026-11-22 RFC 4231 transcription decision and the 2026-12-21
decisions on test-wiper placement, the rule 21 development edge, vector
evidence, release assembly and RFC 4231 placement and execution.

## 2. Scope

1. This specification covers key handover and custody, one-shot and
   streamed opaque references, the wipe boundary and its evidence.
2. The caller supplies the canonical bytes under O6.2. The daemon's
   composition binds the wiper beside the production Rng. The
   state-directory format owns persistence, including its own wipe
   places. The caller writes the fill buffer before handover and hands
   over the decoder buffer on reload.
3. ADR 0004 C5.1 and O31 govern FIPS policy. The daemon omits the
   reference with the reason “FIPS policy: no approved HMAC” under
   `require`. Under `auto` the reference operation still runs on a
   host with the FIPS switch on. The public schema digest stays under
   the [local IPC specification](local-ipc.md). The primitive supplies
   no tag comparison, truncation or verification service.

## 3. The design in short

1. The caller hands over one slice. The constructor checks its length
   and wipes it before returning. An accepted key retains a single
   fixed allocation and lends its bytes only to the private operation.
2. Each computation owns its pads and two hash states. A caller can
   finish a live computation after dropping its key. Each owner wipes
   its own places at retirement.
3. Only the purpose module exposes the reference API. The dependency
   checker confines test access to two named targets until a production
   caller is granted.

## 4. Terms

- **Installation key.** The daemon's protected 32-byte key.
- **Computation.** The owner of the state of one reference operation.
- **Reference.** The final 32 output bytes, lent to the caller for use
  as an opaque reference.
- **Wiper.** A trusted synchronous function over an exclusive byte
  slice. It clears that slice, returns normally and retains no bytes
  or borrow.
- **Place.** One addressed slice with a named owner and lifetime.
- **K0.** The 64-byte normalized key block, stored in place B.

## 5. Specification

### 5.1 Layout

This component defines no wire or on-disk record.

### 5.2 Caps

1. Key input must have exactly 32 bytes. The reference has 32 bytes.
   The message byte limit is given in §6. [OWN]

### 5.3 Versions

This component defines no versioned format.

### 5.4 Decoding

The caller decodes the state record and supplies an exclusive slice.
This component performs the handover in §5.6.

### 5.5 Encoding

The caller encodes the object input under O6.2 and persists the key
before handover. This component supplies only the reference bytes.

### 5.6 States and ordering

1. The caller hands over one exclusive byte slice. The key exists only
   for a 32-byte input. The constructor wipes even a rejected slice,
   since a failed load can contain key material. [OWN]
2. A computation initializes both hashes, accepts zero or more updates,
   then finishes once or is abandoned. Each live computation owns fresh
   storage so concurrent computations never share keyed state. [OWN]
3. Each owner wipes the following places when its use ends.
   [ADR 0004 O28.2–3: Firm]
   Each row names one whole slice. Hash fields are separate slices
   of one box per hash so each field is accessible in safe Rust. [OWN]

| Id | Owner and place | Bytes | Paths holding it | Wipe site |
|---|---|---:|---|---|
| Q | caller, input slice | supplied length | R, K and every fresh key | Key::new before return, including error |
| K | Key.storage.bytes | 32 | K and all paths with a live key | KeyStorage::drop when Key drops |
| B | Core.padded | 64 | C | Core::drop, first |
| I | Core.inner_pad | 64 | C | Core::drop, second |
| O | Core.outer_pad | 64 | C | Core::drop, third |
| IH | Core.inner.chaining | 32 | C, also long-key digest in U2 | inner.wipe at U2 reset and at Core::drop |
| IB | Core.inner.block | 64 | C, also long-key blocks in U2 | inner.wipe at U2 reset and at Core::drop |
| IN | Core.inner.byte_count | 8 | C, also long-key count in U2 | inner.wipe at U2 reset and at Core::drop |
| OH | Core.outer.chaining | 32 | C | Core::drop via outer.wipe |
| OB | Core.outer.block | 64 | C | Core::drop via outer.wipe |
| ON | Core.outer.byte_count | 8 | C | Core::drop via outer.wipe |

4. R is rejection. K is construction followed by key drop. C means
   each computation path below, including private unit paths U1–U3.
   A list gives the exact order of wipe calls, once per use. Brackets
   denote the nine calls on one Core at drop in table order. U paths
   borrow public test inputs directly and hold no Q or K. [OWN]

| Path | Events | Calls (fresh public key dropped last) |
|---|---|---|
| R | reject a length other than 32 | Q |
| K | accept, return, drop key | Q K |
| C1 | compute in one call | Q [B I O IH IB IN OH OB ON] K |
| C2 | stream, finish | Q [B I O IH IB IN OH OB ON] K |
| C3 | drop before finish | Q [B I O IH IB IN OH OB ON] K |
| C4 | return early with a live computation | Q [B I O IH IB IN OH OB ON] K |
| C5 | unwind during update | Q [B I O IH IB IN OH OB ON] K |
| C6 | propagate refusal or fail during finish | Q [B I O IH IB IN OH OB ON] K |
| U1 | private key length 0 through 64, finish or abandon | [B I O IH IB IN OH OB ON] |
| U2 | private longer key hashed, inner reset, finish or abandon | IH IB IN [B I O IH IB IN OH OB ON] |
| U3 | private longer key refused by SHA length preflight | [B I O IH IB IN OH OB ON] |

5. Each new key adds Q once and K at its own drop. Each completed
   allocation of a Core adds one bracket at its own drop. If the key
   drops first, K precedes that bracket. Reusing a key adds no Q or K.
   A refused update alone keeps the computation live. It wipes on
   subsequent finish or drop. Before Core exists, partial allocations
   hold only public constants. These rules cover interleaved lifetimes.
   On U2 the first IH IB IN end the key hash before resetting those
   same three regions for the inner hash. Every exit after reset has
   both groups, including a later error or unwind. An exit before that
   first wipe has only the drop group. The eraser returns normally and
   reset writes fixed constants with no intervening fallible step. [OWN]
6. On U2 the key digest goes straight from IH to the first 32 bytes
   of B. The inner digest stays in IH and is read into OB (§5.8). Padding
   uses IB and OB in place. The only result copied out of keyed storage
   is the final opaque reference. Each owner calls the supplied wipe
   before freeing any of its boxes. [ADR 0004 C5.1: Working]

### 5.7 Purpose API and handover

1. The `opaque_reference_hmac` module exposes `KEY_LEN` and `LEN` (both 32),
   `Wipe`, `Key`, `Computation`, `Reference`, `WrongKeyLength` and
   `TooLong`. The four value types have private fields, implement
   `Debug` and implement no `Display` or other formatting trait:
   - `Key` and `Computation` are secret-bearing types (holding the
     installation key and keyed HMAC-SHA-256 state). Every formatting
     trait they implement (`Debug`, including alternate `Debug`
     `{:#?}`) prints only the exact literal redaction marker
     `[redacted]`, with identical output across differing contents
     ([events.md](events.md) §5.2, point 5). Because `ironafs-crypto`
     may not depend on `ironafs-events` (point 5), the literal is
     written locally rather than through `ironafs_events::write_redacted`.
     Neither type can become an event field (sealed `FieldSource` in
     `ironafs-events`). `[ADR 0004 O5.1: Firm]`
   - `Reference` (the public opaque reference pseudonym, O6, point 2,
     outside the key wipe in §8, point 1) and `Wipe` (the eraser
     callback handle) are classified separately as non-secret types.
     Their `Debug` (including alternate `Debug` `{:#?}`) shows only
     their type name in non-exhaustive struct form (`Reference { .. }`
     and `Wipe { .. }`), hiding output bytes and function addresses
     (§8, point 1). `[OWN]`

   The two unit errors implement Copy, Clone, Debug,
   PartialEq, Eq, Display and core::error::Error, and are Send, Sync
   and `'static`. `[OWN]`
2. `Wipe::new` is a const constructor for a `fn(&mut [u8])`. Wipe
   implements Copy and Clone. The function must wipe all bytes even
   when the slice is empty, retain no bytes or borrow, log no contents
   and return normally. Neither its type nor its address proves origin.
   The production composition supplies `ironafs_os::wipe` beside the
   Rng. There is no fallback or default. [ADR 0004 C5.1: Working]
3. `Key::new` takes `&mut [u8]` and a Wipe and returns
   `Result<Key, WrongKeyLength>`. It proves the length on
   a reborrow. On failure it wipes the original slice once without
   allocating. On success it installs a zeroed box and its eraser in
   KeyStorage before copying directly into the box. It ends the borrow
   and wipes the original slice once before returning the owner. [OWN]
4. `compute` takes a borrowed Key and message slice. It performs
   `Computation::new`, one update and `finish`. New borrows the key
   without retaining it. Update takes `&B` for
   `B: AsRef<[u8]> + ?Sized` and calls `as_ref` once. Finish consumes
   the computation. The success values of new and update are a
   Computation and `()` respectively. Compute and finish return
   Reference on success. All four return TooLong on refusal.
   `Reference::as_bytes` lends `&[u8; LEN]`. Key,
   Computation and Reference have no copy, clone, default, conversion,
   dereference, serialization, equality, ordering or hashing
   operations. Key has no bytes accessor. [OWN]
5. The crypto library stays pure with `ironafs-time` its only normal
   dependency. The OS wipe can be linked by the named integration
   test on supported OS targets through the approved development
   edge. Both recording and checking helpers live in dev-only test
   support. No production caller has a grant for this purpose.
   The integration target `it` and the fuzz binary
   `ironafs-crypto_sha256_split` share the two purpose grants. The
   private HMAC algorithm uses the private SHA state. Its prerequisite
   edge grants access to the declaring file only. Review covers uses
   constructed by macro expansion. [OWN]

### 5.8 Computation

RFC 2104 §2 (E79) and FIPS 198-1 §4 (E78) define key normalization,
the two pad bytes and the inner and outer hash steps.

1. Allocate B, I, O and the two states at final size before loading
   the key. For a borrowed key up to 64 bytes, copy directly into
   zeroed B. For a longer private test key, hash it into IH, copy
   the borrowed digest into B, wipe IH, IB and IN, and reset the
   inner state in the same box before use. The rest of B stays zero.
   Production supplies only the 32-byte key from KeyStorage. The
   normalization branch depends on length alone. [OWN]
2. Write I and O byte by byte from B using XOR with 0x36 and 0x5c,
   respectively. Absorb I in the inner state and O in the outer state.
   All message updates go to the inner state. [OWN]
3. Finalize each hash in place. Begin the tail with 0x80 and clear the
   rest. A pending count of 56 bytes or more requires a second block.
   Store the big-endian bit count in the final eight bytes. The inner
   result stays borrowed in IH while it is fed to the outer state.
   Copy only the final outer digest into Reference. The schema digest
   retains its allocation-free public path, separate from keyed data.
   [OWN]

## 6. Arithmetic

1. Reject any SHA total above `(1_u64 << 61) - 1` bytes before
   absorbing input. The bit count is then exact when shifted left
   by three. The inner total starts at 64, so the message cap is
   `(1_u64 << 61) - 1 - 64` bytes. The outer total is 96 bytes.
   These limits include the pads described in §5.8. [OWN]
2. The pending block offset is the accepted byte count modulo 64.
   All pad, digest and key writes use fixed equal lengths or lengths
   proved before splitting a slice. [OWN]

## 7. Errors and failure

1. An input slice of any length other than 32 yields WrongKeyLength
   (“installation key must be 32 bytes”) after its wipe. [OWN]
2. If a hash operation refuses the byte count, propagate TooLong
   (“input longer than HMAC-SHA-256 allows”). An update refusal
   leaves the accepted prefix and count intact. The caller can
   finish it, retry or drop it. Finish consumes the computation on
   either result, and one-shot calculation propagates the first
   refusal. [OWN]

## 8. Security

1. Only the reference operation uses this key. The caller supplies
   canonical input and controls the lifetime of the reference. The
   message and the final reference are outside the key wipe. No key,
   intermediate or address is written to logs. [ADR 0004 O6.2–3: Working]
2. Keep the key, padded key, two pads and two states each in its own fixed-size heap allocation
   from before its first secret write until its wipe. Pass by reference.
   Move only the handles. Never resize, reallocate or move out contents.
   The constructor accepts no owned key array. The trusted eraser must
   return normally. Production supplies only the volatile wipe. [OWN]
3. The guarantee is for addressed bytes on paths that run destructors.
   It covers normal return and unwinding. A leak, forgotten owner,
   abort, power loss or process kill can prevent destruction. A failing
   or panicking eraser violates its contract. [OWN]
4. The tests cannot find a copy missing from the list, including one
   left by moving or reallocating storage. They never read freed memory.
   Public tests alone cannot bind private roles to distinct equal-size
   addresses. Unit tests check those bindings separately. Neither proves
   erasure of compression's stack message schedule,
   initial words, working variables or intermediate word values,
   registers, spills, compiler temporaries, or the operating system's
   copies, including the page cache and the file itself. Source review
   checks every buffer, owner, transfer and exit against this list.
   The volatile wipe covers the addressed buffer alone. [OWN]
5. The state-directory format accounts separately for the random fill,
   encoder, decoder and Disk read and write buffers. Wipe after I/O
   completion where the operating system retains a buffer. A caller's
   other copies are outside this component's reach. [OWN]

## 9. How the invariants are kept

| Decision | Requirement | Evidence |
|---|---|---|
| C4.1, C4.4, C4.7 | §5.7 keeps the pure closure and injection boundary | `check-pure`, `check-deps` and their self-tests, B01–B13. The production composition proof belongs to its first caller. |
| C5.1 | §§2, 5.7–5.8 and 8 confine the purpose, keep the algorithm private and limit the surface | B01–B13, compiler refusal probes, both independent and published vector layers, and review of the first caller and sunset. |
| C5.5, ADR 0005 row and sheet 24 | §§5.6 and 8 use only the supplied eraser on the named slices | W01–W13, including release read-back, and per-target release-assembly evidence. |
| O5.1 | §5.7, point 1 prints only `[redacted]` for `Key` and `Computation` (`Debug` and `{:#?}`), with identical output across differing contents, and keeps both unusable as event fields | `tests/it/hmac_vectors.rs` (`debug_redacts_secrets_and_hides_non_secret_fields`); `ironafs-events` sealed `FieldSource` `compile_fail` doc-tests |
| O6.2–3 | §§2, 5.7 and 8 restrict the input and output contract | Independent reference outputs and compiler probes. Canonical encoding and event policy are checked at the daemon caller. |
| O28.2–3 | §§5.6–5.8 and 7 bind the wipes to the owners and exit paths | W01–W13, both ordered traces and private field identities, plus source review for unlisted copies. |

## 10. Tests

Paths in this section are relative to `crates/ironafs-crypto/`
unless stated otherwise. The cases specify evidence required for #77.
The execution record belongs in the review record.

### 10.1 Golden vectors

The independent synthetic file is `tests/fixtures/vectors/hmac_seeded.txt`.
It covers 260 message sizes (0–257, 1,048,576 and 1,048,577) and seven
key widths (0, 1, 32, 63, 64, 65 and 131). Require 1,820 validated rows.
OpenSSL and Perl Digest::SHA agree on every expected tag outside Cargo.
`tests/it/hmac_vectors.rs` checks all 260 32-byte rows through both public
modes, and checks refusal and erasure for the other widths. The tests in
`src/hmac256/tests.rs` run both modes on every row using the original keys.
The integration test checks the private expected tag projection against
the file. `tests/it/support.rs` owns inventory, encoding and seed checks.

### 10.2 Round-trip properties

The operation is one-way. The split property in
`tests/it/sha256_split_invariants.rs` requires the same reference from
one call and from a split stream, including empty, repeated and end
cuts and cuts at 55, 56, 63, 64 and 65. Replay must reproduce both
successful results. The 512-case property retains the SHA assertions
and requires at least 48 cases with multiple nonempty parts and at
least 32 with internal block-boundary cuts.

### 10.3 Reject corpus

There is no input decoder. The refusal cases in §10.5 cover key length
and byte count. The independent vector reader rejects missing, empty,
reordered, duplicate, extra and malformed rows, including wrong seeds,
key bytes and tag widths. A changed expected byte must fail comparison.

### 10.4 Fuzz target

The existing split property target at
`fuzz/fuzz_targets/ironafs-crypto_sha256_split.rs` exercises both
algorithms. Keep the 4,096- and 4,097-byte seeds, the 4,097-byte engine
limit and stable replay in `tests/it/seed_replay.rs`. Require both
seed identities and entry into the HMAC assertion on stable and Linux
sanitizer replay.

### 10.5 Acceptance cases

| Case | Start and event | Required result |
|---|---|---|
| W01 | Hand over a slice of 0, 1, 31, 33, 64 or 131 bytes, including an interior slice | R, WrongKeyLength, caller slice erased with canaries intact |
| W02 | Hand over an interior nonzero 32-byte slice, move and drop the key | K, Q erased before return with canaries intact |
| W03–W04 | Start with a live key, compute in one call or stream empty and split chunks, including no updates | C1 or C2, expected independent output |
| W05–W07 | Drop an unused or partially updated stream, return an early error, or unwind inside update | C3, C4 or C5, exact error or panic marker where applicable and all due wipes |
| W08 | Refuse an update or outer finish with a reduced cap in a disposable build | C6, exact TooLong and all due wipes |
| W09 | Unwind after successful or refused handover | Q precedes return and marker, K only on success, all due wipes before catch completes |
| W10–W11 | Interleave streams, drop the first key while streams are live, and test two keys plus successive calls | Exact brackets by lifetime, live ranges disjoint, outputs match and each K wiped once |
| W12 | Borrow actual private fields before setup, initialize and retire the owners | Exact saved address, length, order and phase for every private place including U1–U3 |
| W13 | Bind a no-op to the checking wiper for nonzero regions | Exact nonzero read-back failures |

W01–W11 and W13 use `tests/it/wipe.rs`. W01–W11 pair recording with
checking against the real OS wipe. W12 uses `src/hmac256/tests.rs`
to bind K and both sets of fields independently of the calls. The test
support wipers and their controls live in
`crates/ironafs-test-support/src/wipe/tests.rs`. Check return, error,
unwind and retirement checkpoints against the trace. The independent
comparator controls and M1–M7 (including M5K) exercise missing,
misordered, repeated and substituted wipes and failed read-back.

The SHA tests `padding_encodes_the_full_big_endian_bit_count` and
`finalize_leaves_state_available_to_its_owner` in `src/sha256/tests.rs`
check in-place padding, retained state and the returned borrow. The
true-limit tests in `src/hmac256/tests.rs` check the last accepted
byte, an excess byte with no state change, an empty update after refusal
and forced outer refusal. Compiler controls cover accepted usage and
rejected key extraction, owned input, clone, Reference equality and
verification. B01–B13 live in the existing xtask dependency fixtures
and purpose unit tests.

### 10.6 RFC 4231 conformance

The [RFC manifest](../../crates/ironafs-crypto/tests/conformance/ietf-rfc4231/SOURCE.md)
records the file digest and inventory. The sole
transcription is `src/hmac256/rfc4231.rs`, a data-only test child.
The dated decisions are in §12. The provenance row, terms, notices and
licence evidence are required at intake. `tests/it/rfc4231.rs` checks the
whole-file digest and exact inventory first. On the same revision the
seven private tests in `src/hmac256/tests.rs` exercise §§5.7–5.8:
`rfc4231_case_1`, `rfc4231_case_2`, `rfc4231_case_3`,
`rfc4231_case_4`, `rfc4231_case_5`, `rfc4231_case_6` and
`rfc4231_case_7`. Require seven runs and zero skips. Compare the
first 128 bits for case 5 in the test, with prefix and suffix controls.
Cases 6 and 7 exercise the long-key path.

### 10.7 Project Wycheproof conformance

The [Wycheproof manifest](../../crates/ironafs-crypto/tests/conformance/wycheproof-hmac-sha256/SOURCE.md)
pins the unmodified HMAC-SHA-256 file and its provenance row.
`tests/it/wycheproof.rs` validates the digest and full inventory before
running each 32-byte generation case through both public modes. This
exercises §§5.7–5.8. Count verification-only cases and other key
widths as skips with distinct reasons. Require a nonempty run set
and reconcile exact run and skip ids, not just counts, to the manifest.

## 11. Revisit if

- C4: a boundary forces a forbidden dependency, the first crate
  implementation shows it has no content of its own, no log sink
  outside Linux still needs a site in `ironafs-os`, or a measured need
  for a standard-library type cannot be met by the seams.
- C5: a mainstream crate offers rxkad's cipher, FIPS mode is scheduled,
  a safe operating-system interface removes a site, the closed site list
  gains a kind of call, or adoption of a provider ends the exception.
  Revisit point 5 if a new A6 role transition or namespace operation
  needs a site or a safe interface replaces one.
- O6: support cases show the default cannot diagnose common failures
  without a policy change, or a privacy review finds references
  re-identify users.
- ADR 0005 sheet 24: the slice traversal, helper or fence placement changes.
- This component: a caller or provider changes, or a new buffer,
  transfer or exit changes the places or traces in §5.6. Change the
  list, tests and code together.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| D1 | DECISION | ADR 0004, C4 points 1, 4 and 7 and C5 points 1 and 5, including the dated #77 exception | §§1–3, 5.6–5.8, 8–11 |
| D2 | DECISION | ADR 0004, O5 point 1, O6 points 2 and 3, O28 points 2 and 3, and O31 point 4; [events.md](events.md) §5.2 point 5 | §§1–3, 5.6–5.7, 8–9, 11 |
| D3 | DECISION | ADR 0005, row and sheet 24, `mem-wipe` | §§1, 5.6, 8–11, 13 |
| D4 | DECISION | #77, owner decisions of 2026-11-22 and 2026-12-21 on transcription, wipers, rule 21, vectors, assembly and test placement | §§1, 5.7, 9–10, 13 |
| O | OWN | This specification's API, state and place contracts | §§3–10 |

The external edition entries E53 and E78–E80 are in the
[register](README.md#register-of-editions). Section 13 records the dated
edition checks. Sections 10.6 and 10.7 record the conformance sets.

### 12.1 Observed behaviour

None. Native runs and release assembly are acceptance evidence.

## 13. Open questions

On 2026-12-21 the controller checked the NIST CSRC records for E53 and
E78 and the RFC Editor records for E79 and E80. Both FIPS editions
remained in force. RFC 6151 and the RFC 2104 errata leave the cited
construction intact. RFC 4231 has no updates or obsoletions, and its
editorial erratum leaves the test values unchanged. The
[register](README.md#register-of-editions) records the locators.

- #77: native venue evidence and per-target release assembly remain
  outstanding. Missing macOS Arm64 and Windows x64 and Arm64 assembly
  gates block shipping there. Native read-back and hosted test deferral
  leave the assembly requirement in force.
- #77: the first production grant requires composition and caller
  evidence for the bound wipe and uses of the reference.

## 14. Review

[Review record](../reviews/2026-12-21-77b-opaque-reference-hmac.md).
