// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent seeded tags for the private computation at all key widths.

use alloc::fmt::Write;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use ironafs_test_support::Source;

fn clear(bytes: &mut [u8]) {
    bytes.fill(0);
}

const SHA_BYTE_LIMIT: u64 = (1 << 61) - 1;

#[test]
fn inner_limit_preserves_the_accepted_prefix_after_refusal() {
    let key = [0xa5; 32];
    let mut trial = super::Core::for_key(&key, clear).unwrap();
    let mut control = super::Core::for_key(&key, clear).unwrap();
    trial.inner.set_test_count(SHA_BYTE_LIMIT - 1);
    control.inner.set_test_count(SHA_BYTE_LIMIT - 1);
    assert_eq!(trial.update(&[0x5a]), Ok(()));
    assert_eq!(control.update(&[0x5a]), Ok(()));
    assert_eq!(trial.update(&[0xe1]), Err(super::LengthError));
    assert_eq!(trial.update(&[]), Ok(()));
    assert_eq!(trial.finish().unwrap(), control.finish().unwrap());
}

#[test]
fn outer_limit_refuses_the_inner_digest_during_finish() {
    let mut core = super::Core::for_key(&[0xa5; 32], clear).unwrap();
    core.outer.set_test_count(SHA_BYTE_LIMIT - 31);
    assert_eq!(core.finish(), Err(super::LengthError));
}

fn seeded(seed: u64, length: usize) -> Vec<u8> {
    Source::from_choices(alloc::vec![0, seed]).bulk_bytes(length..=length)
}

#[test]
fn private_seeded_vectors_match_at_all_key_widths() {
    let widths = [0, 1, 32, 63, 64, 65, 131];
    let mut tags = EXPECTED_TAGS.lines().skip(1);
    assert_eq!(tags.clone().count(), 1_820);
    let mut failures = widths.map(|_| ([0, 0], None));
    for length in (0..=257).chain([1_048_576, 1_048_577]) {
        let n = u64::try_from(length).unwrap();
        let message = seeded(1 + n, length);
        for (width, (mismatches, first)) in widths.into_iter().zip(&mut failures) {
            let key_seed = (1 << 40) + 256 * n + u64::try_from(width).unwrap();
            let key = seeded(key_seed, width);
            let expected = tags.next().unwrap();
            let mut one = super::Core::for_key(&key, clear).unwrap();
            one.update(&message).unwrap();
            let mut stream = super::Core::for_key(&key, clear).unwrap();
            stream.update(&[]).unwrap();
            for chunk in message.chunks(37) {
                stream.update(chunk).unwrap();
            }
            stream.update(&[]).unwrap();
            for (actual, count) in [one.finish().unwrap(), stream.finish().unwrap()]
                .into_iter()
                .zip(mismatches)
            {
                let mut hex = String::with_capacity(64);
                for byte in actual {
                    write!(hex, "{byte:02x}").unwrap();
                }
                if hex != expected {
                    *count += 1;
                    first.get_or_insert((length, hex, expected));
                }
            }
        }
    }
    assert_eq!(tags.next(), None);
    let failed: Vec<_> = widths
        .into_iter()
        .zip(failures)
        .filter(|(_, (counts, _))| *counts != [0, 0])
        .collect();
    assert_eq!(
        failed,
        [],
        "seeded tag mismatches by key width (one-shot, streaming)"
    );
}

#[track_caller]
fn rfc_row(id: usize) -> [&'static str; 4] {
    let row = super::rfc4231::CASES.lines().skip(1).nth(id - 1).unwrap();
    let fields: Vec<_> = row.split('\t').collect();
    let [number, key, message, bits, expected] = fields.as_slice() else {
        panic!("RFC 4231 case {id}: invalid row");
    };
    assert_eq!(number.parse::<usize>(), Ok(id));
    [key, message, bits, expected]
}

#[track_caller]
fn check_rfc4231_case(id: usize, key_len: usize, message_len: usize, tag_bits: usize) {
    let [key, message, bits, expected] = rfc_row(id);
    assert_eq!(bits.parse::<usize>(), Ok(tag_bits));
    let key = rfc_hex(key);
    let message = rfc_hex(message);
    let expected = rfc_hex(expected);
    assert_eq!(
        (key.len(), message.len(), expected.len() * 8),
        (key_len, message_len, tag_bits)
    );

    let mut one = super::Core::for_key(&key, clear).unwrap();
    one.update(&message).unwrap();
    let mut stream = super::Core::for_key(&key, clear).unwrap();
    stream.update(&[]).unwrap();
    for chunk in message.chunks(37) {
        stream.update(chunk).unwrap();
    }
    stream.update(&[]).unwrap();
    let one_tag = one.finish().unwrap();
    let stream_tag = stream.finish().unwrap();
    assert_eq!(
        (
            rfc_matches(&one_tag, &expected),
            rfc_matches(&stream_tag, &expected)
        ),
        (true, true),
        "RFC 4231 case {id}: tag mismatch (one-shot {one_tag:02x?}, streaming {stream_tag:02x?}, expected {expected:02x?})"
    );
}

fn rfc_matches(actual: &[u8; 32], expected: &[u8]) -> bool {
    actual.get(..expected.len()) == Some(expected)
}

#[test]
fn rfc4231_computation_comparator_detects_retained_bits() {
    let [_, _, _, full] = rfc_row(1);
    let mut expected = rfc_hex(full);
    let mut actual: [u8; 32] = expected.clone().try_into().unwrap();
    assert!(rfc_matches(&actual, &expected));
    expected[0] ^= 1;
    assert!(!rfc_matches(&actual, &expected));

    let [_, _, _, prefix] = rfc_row(5);
    let mut expected = rfc_hex(prefix);
    actual.get_mut(..16).unwrap().copy_from_slice(&expected);
    assert!(rfc_matches(&actual, &expected));
    expected[0] ^= 0x80;
    assert!(!rfc_matches(&actual, &expected));
    expected[0] ^= 0x80;
    expected[15] ^= 1;
    assert!(!rfc_matches(&actual, &expected));
    expected[15] ^= 1;
    actual[16] ^= 0x80;
    assert!(rfc_matches(&actual, &expected));
}

fn rfc_hex(text: &str) -> Vec<u8> {
    let (pairs, tail) = text.as_bytes().as_chunks::<2>();
    assert_eq!(tail, []);
    pairs
        .iter()
        .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn rfc4231_case_1() {
    // RFC 4231 §4.2.
    check_rfc4231_case(1, 20, 8, 256);
}

#[test]
fn rfc4231_case_2() {
    // RFC 4231 §4.3.
    check_rfc4231_case(2, 4, 28, 256);
}

#[test]
fn rfc4231_case_3() {
    // RFC 4231 §4.4.
    check_rfc4231_case(3, 20, 50, 256);
}

#[test]
fn rfc4231_case_4() {
    // RFC 4231 §4.5.
    check_rfc4231_case(4, 25, 50, 256);
}

#[test]
fn rfc4231_case_5() {
    // RFC 4231 §4.6.
    check_rfc4231_case(5, 20, 20, 128);
}

#[test]
fn rfc4231_case_6() {
    // RFC 4231 §4.7.
    check_rfc4231_case(6, 131, 54, 256);
}

#[test]
fn rfc4231_case_7() {
    // RFC 4231 §4.8.
    check_rfc4231_case(7, 131, 152, 256);
}

const TRACE_CAPACITY: usize = 32;
static TRACE_ADDRESS: [AtomicUsize; TRACE_CAPACITY] =
    [const { AtomicUsize::new(0) }; TRACE_CAPACITY];
static TRACE_LENGTH: [AtomicUsize; TRACE_CAPACITY] =
    [const { AtomicUsize::new(0) }; TRACE_CAPACITY];
static TRACE_NEXT: AtomicUsize = AtomicUsize::new(0);
static TRACE_OVERFLOW: AtomicBool = AtomicBool::new(false);

fn record_private(bytes: &mut [u8]) {
    let at = TRACE_NEXT.fetch_add(1, Relaxed);
    if let (Some(address), Some(length)) = (TRACE_ADDRESS.get(at), TRACE_LENGTH.get(at)) {
        address.store(bytes.as_ptr().addr(), Relaxed);
        length.store(bytes.len(), Relaxed);
    } else {
        TRACE_OVERFLOW.store(true, Relaxed);
    }
    clear(bytes);
}

fn identity(bytes: &[u8]) -> (usize, usize) {
    (bytes.as_ptr().addr(), bytes.len())
}

fn core_regions(core: &super::Core) -> [(usize, usize); 9] {
    let [ih, ib, ic] = core.inner.regions();
    let [oh, ob, oc] = core.outer.regions();
    [
        identity(core.padded.as_slice()),
        identity(core.inner_pad.as_slice()),
        identity(core.outer_pad.as_slice()),
        ih,
        ib,
        ic,
        oh,
        ob,
        oc,
    ]
}

const CORE_PLACES: [&str; 9] = ["B", "I", "O", "IH", "IB", "IN", "OH", "OB", "ON"];
const INNER_PLACES: [&str; 3] = ["IH", "IB", "IN"];

#[track_caller]
fn check_private_trace(begin: usize, places: &[&str], regions: &[(usize, usize)]) {
    assert!(!TRACE_OVERFLOW.load(Relaxed));
    assert_eq!(
        TRACE_NEXT.load(Relaxed),
        begin + regions.len(),
        "private wipe count"
    );
    let mut wrong_addresses = Vec::new();
    for (offset, (&place, &(address, length))) in places.iter().zip(regions).enumerate() {
        let at = begin + offset;
        if TRACE_ADDRESS[at].load(Relaxed) != address {
            wrong_addresses.push(place);
        }
        assert_eq!(
            TRACE_LENGTH[at].load(Relaxed),
            length,
            "wrong length for {place} at {at}"
        );
    }
    assert!(
        wrong_addresses.is_empty(),
        "wrong addresses for {wrong_addresses:?}"
    );
}

#[test]
fn w12_private_wipes_match_independently_borrowed_fields() {
    TRACE_NEXT.store(0, Relaxed);
    TRACE_OVERFLOW.store(false, Relaxed);
    let mut key = super::KeyStorage::allocate(record_private);
    let k = identity(key.bytes.as_slice());
    key.load(&[0xa5; 32]);
    assert!(
        identity(key.bytes.as_slice()) == k,
        "K moved during loading"
    );
    assert_eq!(TRACE_NEXT.load(Relaxed), 0, "K wiped during loading");
    let moved = Some(key);
    drop(moved);
    check_private_trace(0, &["K"], &[k]);

    let mut first = super::Core::allocate(record_private);
    let first_regions = core_regions(&first);
    first.initialize(&[0x55; 64]).unwrap();
    assert!(
        core_regions(&first) == first_regions,
        "first core moved during setup"
    );
    let mut second = super::Core::allocate(record_private);
    let second_regions = core_regions(&second);
    second.initialize(&[0x56; 32]).unwrap();
    assert!(
        core_regions(&second) == second_regions,
        "second core moved during setup"
    );
    assert_eq!(TRACE_NEXT.load(Relaxed), 1, "setup wiped a live field");

    let regions: Vec<_> = first_regions.into_iter().chain(second_regions).collect();
    for (at, &(begin, length)) in regions.iter().enumerate() {
        let end = begin.checked_add(length).unwrap();
        assert!(length > 0, "empty field {at}");
        for (other, &(other_begin, other_length)) in regions.iter().take(at).enumerate() {
            let other_end = other_begin.checked_add(other_length).unwrap();
            assert!(
                end <= other_begin || other_end <= begin,
                "overlap at fields {other} and {at}"
            );
        }
    }
    assert!(
        core_regions(&second) == second_regions,
        "second core moved before finish"
    );
    let _answer = second.finish().unwrap();
    check_private_trace(1, &CORE_PLACES, &second_regions);
    assert!(
        core_regions(&first) == first_regions,
        "first core moved before abandonment"
    );
    drop(first);
    check_private_trace(10, &CORE_PLACES, &first_regions);

    for (length, finish) in [(65, true), (131, false)] {
        TRACE_NEXT.store(0, Relaxed);
        let mut core = super::Core::allocate(record_private);
        let regions = core_regions(&core);
        let inner = core.inner.regions();
        core.initialize(&[0xa5; 131][..length]).unwrap();
        check_private_trace(0, &INNER_PLACES, &inner);
        assert!(core_regions(&core) == regions, "a field moved during reset");
        if finish {
            let _answer = core.finish().unwrap();
        } else {
            drop(core);
        }
        check_private_trace(3, &CORE_PLACES, &regions);
    }

    TRACE_NEXT.store(0, Relaxed);
    let mut core = super::Core::allocate(record_private);
    let regions = core_regions(&core);
    core.inner.set_test_count(SHA_BYTE_LIMIT - 64);
    assert_eq!(core.initialize(&[0xa5; 65]), Err(super::LengthError));
    assert_eq!(TRACE_NEXT.load(Relaxed), 0, "wipes before refusal returned");
    assert!(core_regions(&core) == regions, "a field moved on refusal");
    drop(core);
    check_private_trace(0, &CORE_PLACES, &regions);

    TRACE_NEXT.store(0, Relaxed);
    let mut core = super::Core::for_key(&[0xa5; 32], record_private).unwrap();
    let regions = core_regions(&core);
    core.outer.set_test_count(SHA_BYTE_LIMIT - 31);
    assert_eq!(core.finish(), Err(super::LengthError));
    check_private_trace(0, &CORE_PLACES, &regions);
}

const EXPECTED_TAGS: &str = "
b613679a0814d9ec772f95d778c35fc5ff1697c493715653c6c712144292c5ad
bc35d1b231de42a09ef7a76955e6d168d27faa6af8ed3771f879a4c996da4fc0
fb1881089670d02ec610096a5f08f5f8d75c6be4dc056200cba8844afe59bf89
900e666418a054978edc95364b5fe9fe9e9f55006cb3c327fe74368088aeb6b0
091f727b162af59eef60bdff8f8d62464b02e424c94c79f15cce59589f4ef9e8
42bf63af6daeccd9b232055dea209e79a315572060367b15288a9c915d407057
9c3ed9f1077906235d5f418ea6f9ae303659e40addeb85eb931e68bd80ca9647
a1c25ed432f046faec90e4f0c492f0af79a4382d596c29bf79869301e6d1de01
79cffbb2f7b5d452f0f89bfc793c6234be874112e7b3d743ff6978fb872d2c58
e01e7bac673fae5377612930fd504edf518205336f0faf095babe1c186344a96
6b284d1c542285ec6da601a12248a1df873c147d5be3798a53e7986025caff19
85d98608d685da7fd887c2f1fd3c0ece2de512001c0a5af6b0150954721a256e
5a83cfd9dd48bcae0f5a2c9271657a0ac51fe11920d5be70c88633552be51aad
1e462f7a2cf2d810958cfc69577564a96c93dbeef3778df493e9bbaf33b6df09
855d303cd12752bcb4375537d4a70ee9a8117eaf01634b9191da71521f89a7e9
2d72eaf09b6a8f71fbd7db4e23cb97ae1b8ea2caed5ab23fc345a7cbb70e5d48
d3fd5728af64131f84a207f8377d28f76adf808f6548f76b668a9df96a25481c
d2ecf5f14e429d49acfbd05fbc114272e959a37df1e01e13b954126cff4e895c
afde4ebf9623cdb47b76347fdd99eb4befaf4bcb0ab2c39d648700ecef1b01ac
647a1c4ab35cf0ee80487bb065b6dfc8cd98779f2f41e418d54d667290bc9442
8c01f85eaee75cf263d0b4360d0ec20e96ecfc53da2034c713bbb350eb77ee4c
e410817c291ad6b96006fd5902f3732670be030bf97d280f8c1865b68ff741b0
284da9827956af3e418335915fdf3da91b7cc5041082ac042bbf6d8f81b5f5e7
95567c31b2b065043c55c0c5d0eb91cfa037e78dda186ba0dd2e27697a3c5545
01ec54c0e7c98dfd1272febbffb66886da5d3c0a072ac5bccb8fe7057f351a2f
377284bfc8121d7bbd939840ced3067a7cd0bcfa1c2183578e0dc7b9b7e68f87
b171871ee44a21a6f70d181645506c59fbc5f3edc71c505d01c9d2b21f24b4de
34b6df208b272467db81859f00e731c02819cb1f26d2ca20082875582cd0c5c5
3e6f85cabfc414ed1ee898fb774930f4f8c64dfb2d560433898a65f2e43be638
ada20956b0d7463e5823acfedd7eee065a3b3e19bbba3450d0da5b80aeb4fc34
46b7fae563b4303f1066cc935ca01fcd732f59897571291d25cf1a69272feaee
45a68aafc90eb94be30c9efeedc69d40479b77230812dc00c63a4a86bb37c91e
c214eedded8f40758393d34bb767a4511d9889ef92f7209b995e8df208513b58
2d83967f6d6c31e251dbc42b83f6664159e59b43127f181a674a2c60bb028da0
6e930ce189a0ab988b696f172307e24ebac0a050272de7d242e35f283ae4becd
d3bc170013bd572df0be526f0b7c6771f17a30c82804b1e1a298c8555a7c8571
53642f6221cbe9977d9659008b7c7d4d0326b5ae259f7037604b17b24d14c68b
57c7ab14311885de81160edf9e2f6ba38198bd3e64c7a438c6e12882a6cea76d
6d7f44b8787e05058f579e9167dcf3be0707fcb62ee8a2faf962fa3108594746
a35cdb0ad39dfab0a6c2d10e19676a624d86a3240d0ba6e4df862674122164b5
7db969dfbcd0f821ba5af5dfadfe14aa304b77679a7d259fd05aebd463994c7e
be3102752d4f49dadaad5987b56b2d91db3f45ded8e31de0ed84afa010c97082
ed24410476b84ac4cb2951cfbd8bdf1a96da8b341617513bcc30c7ed233712a2
484fce05d9e183fa1dc7a2cb299f699da5a4af2d40aca6a5954bf10b3dff4569
c73fb170811a26ccaa0abbb63d9c78bf1353052c8a96a5d4db9ea67fbed77031
3a8a58f4ccadc4ee4cbf5f452ab395eff172ce2e964ed386bee020d602580da5
e8f71a90c01f62687644218a3693573d0f3d15a8a5f0dd4054818d6284c35301
1b38947fc22c0d5e2414a3450d23af37c05b6f61705d20bfc58bd790c26c62ac
a4f669f3f73619b5c2cc68d853708c2dc5e2f89072c35e5cceb64d728a51d73a
ef4f9891475c77fd61be6997f94fad2b43aaca40fcd56651fd1bd1859514d2f3
a8cb12fa2dbf720715eada6376e26bb6a28e59f7b884f1dce8fc798c0d1bd56c
4499b351293dcd20cf0a1cfcb00bd0dc0d4a796cc8190aedadb85cac936c65d5
07bad09b6fc01279612153ad5132315391673c680c028fb5f99b12e0aa111227
e1cfd31ddf4489f7f41cb73992cbea761a37c75ba05a2bbf567ae9d99cfb2532
767ceed2e2099aea3c77d0598059e751e55fcae906aede9f20072a973152c817
64ec5fcab67c1c929acaf703ab9a03e9aca2102ff8a3ce5508d0569ef9836426
86664773743e09c70e1c41426ddd69c0e0664a68cdf0ab66bbe579424a2d7068
0d94c85270562123876764c1c85943fd9588ac07527068329079d62885697105
c60587ee8c75618500e543d3dc4032289ff4e68a5e7b7781c5b970b9c95a44a2
68b7d3edfba08ef48a4a391a1b19ca1b7858613170fe19d246d973ceb27b1afb
7fdf52b0a1ba0a08220f50ce7bafbc5b3678804802f5d90c08867f66defd6ed5
c10bbbc449628b2a3110fd9d4f4f6d1eb854d8aadd98dba88d8114c2c4b5b59e
42f673b82a2dc79992876f038e9def3d6d5329135d8e29b861ddbc52e6d14299
b0aad8e76ac81e79f97224501226afb0e3feb74a15c68d9b28ca9c25fd7acd15
0f789dddb724694f970495f2d7555f191ffb25edf2e55d2d9faa2eeefcaf78fe
f0851588e5364f6cc86cec5c90dde5ee925e520b05116a1673e0c239941a23f0
91ae89bcf4584a96d7187f0af73d5fee482f278805e28ade7632b35afab7df7d
22c8dea80cd66d6f9708650b8c580b550cda03c13a713b024e6a2dbba7df6675
04e6bdae08b1c775ad3479443894fedc4437178353ca9502e3684dd97362967c
42cc82807a8b8395627c65107953fe47821cec27f6acdb7e6400530d652034d8
f516d7c34571befa0a77d409993b8d94dcb4719600a836766fbc031a1969707d
e0f5eae3acfc1d667051840762cdf979ed7e2ed96f0b5ffb6ca61a680a9bd116
3fd31e4fcb41ccb22605267c5ecbb2cf3cbebf3218b4812168be11b3e3db4d20
b8ee9b4e350e724d034cff7616c742f4283d12f2c274f4830f93af4c4f01bd2e
49e5e10871ac3acbca75de60a65664da05628dcbee64e1b46257d01dd4505b30
b63012024a772e322b8b33b46b620153237d802208b57f7bd91e6664034aa6d4
6ec6e9db286f9560adafe7925437e9281ca7635c9ff53a02291d069b4fe4f5b9
ec9eab6b9858a2c4e43b7bd67c4645ff6d0c32fbe9105a527ca4c24f02422d13
9a62498960dff44529959114c042fabeb562b18d2cc1a100f002aaf97be41823
b153389c111547ab092880366e07cb6ce27e475cf53b658c853a6240e8ffcd00
de88cc1fbf2bba25da137862ab8e642b69fe2fdc28baa9f1c1659b9b9feefa7b
cfe1c0810de6c3ede5ac2ff99e5028613ca092cdeddeebc831e8d0d1abf6f7c4
b610256ab6f1cb32eab2baeeec8b66a5d151da8eab5507ea29b77bab7dedefc2
b3ee8f1fefb58f7cde03272fceb4cc4f34607d0e353d425b12fa2432157572e0
a80a912ab046bc8b51546928facb57ef9024e3f0901cfb1504411f978a765126
6fce318b1570e5cda104e29c2e75ba9df49d7ef02f770404ce59c9941e2fbd3b
58145e58d95dd407d356fd57e4acb5a74bee23a273d9ac73375af1b77822d20f
73e4bd00887d088f235593e0e4be2419e74384c15e4760e1d7778e00acd2d184
8783e08723dcfaaf2a6239aabf4699a162a3148429eec723e166078f7fa7de1b
027fe53a867bc9526829ac22ed5e49b75158d5d99fea5125b47e4107b6e7f3d5
02fe7ecc4a9ae294c8e5acde76e4e6023b3684ef6ecc43bd3da2a3fd6d8032e5
2b67bc6ab8719d338f8241a597919ed77bfe9600030369e2da734ac5758abc0d
2bfb7f1f1519d1684abf4713700257b176f2d6031f36f6baf51bf25c60a8e7c7
92639b57f70b500ad60bc1fd7f04c9a1fed6cf33413f8fe6018eca7a4914f126
f632a1da3e5219f906b1a0cbf6f4857a723d546cb2b4bf21140236ce6d17fc67
5cf98757a61eeb51d9e9c97550ae80187808efa09421598c0075d71f9c08e5c1
da805b24fecce97a87d6cf21a74877ecdb45bb062654675a5288a46b4125131d
d966d0c04129c13f9e525bfaa94b49c9039c2843422afa413267b44a549cfb05
cd9657e61ac257491564483ee223a4bead005c19a7961084edf78d447c2947bd
66440cdb7bbe96bd487046dd5ab936a1e75cc4b5a4b109e99d3d8db4b16fb87d
db93bf05d3c209716b3186ecdf9e6715f5dd6b6180787b20e9285d0ac313654c
c2dd5f186564ddc9faf8b9b1c11bc1a9d69c0c0a93d19add4553e7e6989f4dcd
67cbf6916812962fa1aadca507c6c15c5147fd82b078ae23b24f0665dde04b8f
47f5f71a7c483a2e10b6ba3e6bba26d5904d87a82272a112a293d9acb795a9a7
e2a0968c03d17d662c73e77a6d720ed0d0395c96be20744d6d09dd38961a2e3e
16d3e695198138fcef2700b256ef98dd68e59e06277048409c99acf328a84a41
60594dee98996d32b676a069f3e5a2c061c3373e13f142e6837fc98d301a31aa
10ea44c189668ea4387a9197f8e621b2092880fa4ac4ce1b5251c69982c02278
8cdc37ca52e8e740d9e30de6e3de8f83e98d27c7995602f94be965e75884970f
8761c3245c0e29c86de2d060bb91f3ef9b3644f12237f78cb839fc5a63766d52
790f0800e018ee9f1357194fb53bb50b343da040aa2235132b1520488304fcd1
e5c94b96587045cfd00150421ddb5ee5ca1c067c3da1163b6f21fb98a2de2df6
d6af4d08c90dd21159e08ed4ab4759de3c1b11ed70c7142eebd8b21a865b8497
b7d31dbd6fe807f7159dc8fef90181088b8edfd11fbbf84d7a3e8096376f963e
97532fce1d1fe447253b516aa4be2f119dce92a4f4bc71613bf3a5a3195430c5
1c8809d96919b7b6e8c36c258cdae7d15e64804743229063fcf166b83c69c805
74b0180008ac0cf86b6b21be7b42ab2781003dfd0308b726f3d98048057e018f
d043e859e3f47da05d5f7dca8031613c6cb349dd6914edf22600cb18168bcab9
0a460e4bb5cc8fedc4db81d397eba1ce7fe11467c577ae8257d86dd694c37708
d6aa462bcd3f992e45831233e24cd712c3e65eb1380870a9c1d8d339583c24bc
788e9f1b8374f981558e6e60fd2884ed26b044b5c371b23356b56bb5253b7593
d85104c0144296fc7db6bc13227de57f6f7fa8cd2f1d2e1bc515ef32bb42a405
8aeba653047bc8a0f90716d32702164fa648416398c3c3538cf228d7c56d179b
db945bb1b8317cac82f8bfef88e8f1b35c5a77bae31f238184d937fae577d134
cb9bbf6604e74398c75ee559998bd4805f69c2a15d889ec3abad54a83f8814f9
fc5d29ce3e80d4b6f889b6a2ceb79fe7894d04d8317901b00589e608d5f787bb
5ff7b7c485f8be2cc01a72d480ca5aef833605069e1f3911a6f870beadd0f0a6
4d0d41bb7e766705bef47b1007576cdecc2f3ad51952345d43d6ce3f564c1ba9
8528ff1eb05780e93ca09ba11e6427d25ebd6970e934f1134afe7a4053051e42
566ece896fc444ee212a6218c75104eb2c8f56fe79565f5ed131e15abc9f72ff
37e897d454a77d5f656aeb20ff32a75599b1e8f53d0e54a4947af80ed31af1ae
2ab07a8d059e0411fd934d133fb38f6247c2af62780915121fdc71fbb21becf6
659a007b1070f93f7637e72da0cb86948427b4589e3f085e851c8fe168c3cc32
5437a1825d42aba7f2ea3f11deef49986178b8f73f3d420658f24c7b9950f7d3
5d38ddea165b07e71e4f9eb11e38f4bedb33cdf46411446f13c65cdbd3042e26
9f609bf1039d49de0218cfacf9df4df25f3a8060781bb381aa0277561e92e8b6
ea19c59983e63fbd24f6003a531b3433f695345b81f35a771fa5f2e17a9ca9e3
171b4e413480a9c939c8efc3550e4648e9b2adc7117e25d62a30672d8353391a
738f67a2b29a8e03c31b7a04b6f9681a7a2319d43c75387697f72beba25d7ff4
5daf7d2ebcb9826e7466d486141cd72338c4b786df50c5e3b4517034a0982859
d5f2fbc392a09e4bc1181c2873a8b4f1c1bf091856814fe2ef98c99b4af9a9fa
a9d96de385443942b38408580402861b3c504a8d08679feb160a3ceee108577c
289803110fa864ebd492f20990c8d95f4b7e7cb44f8b846c41b3b40812ef8e72
8f3224cb99b4f70b5d306f920465e162a1a64c24a1203f943fb3de48d4db8eec
80b8152fcf70ca7263194c49bf61761591b155b7fe63bb7ef5e40d65437b971e
b5c457f972b3ce89c67ed05683cf8d92e647e033604989fb8f573e8d110d5e8c
c49716bd6fa397860a9722879ad36316589f4862ae6bae5e46a2894bf3b4f0b6
27c20e2a2490f38717c832d8114b7b9f2b43cd99e1e1bd0bc55467c6cadc7d25
14e82006664a91bb4230c70c6141d924032fac38a4b2a817f74222de4edd9d35
c5034731f6a5dc2c6c3fc9eb9fdc8d65dc1c6574765fa28603bd096fa4d142c5
1c902cba2719f4459508d39a83e7463ca7cc0dcd998121dfe8c25929fa0b7ae0
e8761e31a41e529f01b6864da4a2c862c801c55a72c87c7f2542652d79fcaec2
bba0e6f7956b63272243c2f9f6c79a01d7638eb9d357aae14b3a0fe0e336caf2
fa4afe7f6ab4b4908b62b5b660c179fa3203b74ffb2a5dfc6bb84b7da6035bb6
d528735644c54151e0f7af7d93affb8d16b078e25015ce011a40d5c5a246797a
63f903f84acff1f09b47a2c27912a5e2468c78a2ecfa2d5223f0f70ac96da4cb
3d5d4f367f7b75313ba2f24467842e52f7fedcafb203ec441f1b2dba5d62098d
94334daf2e6f8d34ec55292931881438b19be5b9869394e70c58e10d77905e22
ea8afd6219155a2c589f976deaf10b8e13b5db40a4c926c8651d9309b89440e5
95c9459df939702acc84e6d5abe891123f2f4522502aaa8f92b7ff67e3d37807
e4d148999dfd7cf3cd85451b3874b34cc3f5eade8bb47d88f71e9bd9b42f7977
503bdee3bd56e0d37ba762194c6cb6ec4c40f641e294181e308efbddf902fca3
b19b2478beb616090971dd7f7feb95f6f1ebde287f974d57d428207cd3f08d89
b2525a867098508b1798658a01b9b20f35c9f82eba9968394ca971f6dc32ced3
2e9be0fae2ba2c3706e2529b87ae0bf4b727ee210190f1c69eacb3152839d661
3070a39712c185fa7cc4b529a81edf6d37d0191b61cd3e6e057b99f31a129da3
bbd593d16e56729c242f497742fb2003700d57c131429ebaf30a48d89ba81217
4f7575908566683d8085c9327ee52b53d0e9ed6bf47d47353496c81a2b65c480
0ca5f4d40371928998de11988a01146438683e50b8c98030f3b67cdf74c22a7e
65355135df9381914fb950af5f1a455539a86baa4653f6a8343f1610e2e72240
fc46d37d9973fdae724adbf620184a173d01fc4fc47b07420ed00fbe78024367
ab34676124ac0fad5c3af00ba206ca4face5d0406ae8b4b82ecc016c7622e744
73ffb005435db4dedbb91ac0d9b576649b5911df2b771b5daa37e851df6ecbbb
b9cbacd039e9388a75cf4774308c700caa4f22d2715cd22735537cc470df135d
d057dede03aa64be8da418c97d7757dad9138b40d86ba601b55a9681363ca993
ca5503083389144b7efd7cc4950d4796894b572bc4e7fc79edf5f033f9a79bd0
4fc01ac4e93438d05d2252e430b3a905a40ce796f6b93877b8482e0677ef80f4
b34d740f7eee57605de27ef25390363d1e997e668a05659ea695631bc22939a7
357f8f6d14927d9fef26595306f8d89851322373156cfdfb3cabe50e350e8f60
6a16ef38483948e0861ff2fd137d25b7c0787edcecd6ee2bc7b65b9099bc2261
e8b9f7dcc8d7c7401ac2ee6f37e6c3b742a8ca1818e2be9fdb912e56627f8073
fedde8dd091cd34ee070dbff21185aaf84652f55d5183dcc370d63b0a25877ea
abc2db17d622b6ae6c8ff45e14c0e2d3b4e7395ae686c79e053f6ca6abea3e05
57bf471c0971a7c37f73ccc4868dd5c39f4fbb366ef8e492e38ee90aeac1cb76
50f0aaf27a6e893f11804bac0fed501b394803648518a2885251f09b60aa1e7b
94bffacec1e6cc9bc1727db05bfd8ee97ffc55cc6e5202d08cb577c04c685678
cccb49e169570d15df02abf636362d8d1a911f83226d50215d35bea6ae6aeacf
26b593293b020b0335686b69a4a8dc845f23006e4af41f1d8bb940e2c0972bdb
c43b915c35443b1f63f0e672f3643170f328584247416cbdeca37bd8e127e93a
d1f9c3e1a6691838feb9390c1eb35a7713980c8112d3044045339b8a7fd7f381
74e4554f9a99e92e1be72c665a6e4f8b54f60fee978a69d1b3e12a6ca0a96571
109c8e07b1102e01081642eb0596065bc732f209c1684f0581315cbd8e46e1f6
0a1d291340b95368dab1a793a0f4b0509e32c5c18feb7f884d05e21636efec72
2045954db3811c2d90ac38e68fc8d23d78c22699c006bdba6dd4c1939014f71a
a2de14389fbb349b2836a9ea21115757e58c0344dbfc30092abb2373b430999f
3678485ae6f2890acb825afb2c748798b0f2e91c64d8726883351631a963c86a
ec5e3472ec7b8a6426be0b8998f9b4fe1f6b4cea5088dc9934f4eb48b65d1dd0
ea41246da42b89abfb359f4f9c5e64240d4c88db4a98e5f9d0347288944a68dd
84af9b043dc5a05a6057241af56075292585598bbe0389654223f7ba01dbe3bc
59bf8cb1da236c1f1e19dac0c97fb98c6cdc0053ecb0535a04f0eea2f4adc72f
7fafd571a364390cf912f9038c688c5bd747628a12f500b87a6df053188ebbe1
e5c8ccdb40f07b0002de723b624eb86bf6296b3453a83be89983d10c97fff468
a8ebe256dd8ad157e0a05ba69959e9e5aed537aeed49542ee005c362b0e65baa
02b49e92179e3f43a70ce2b2153b3216c8894b37e77724ff63daf1367277c3f3
d514f425a954f514ccf1aab7eb8ab1a8e72d55d68a6076c7b173f7b138ab3ffd
a535fba230e1bcf1bbf1a6bfb5e361b008774e729b78247b775779b78a94414c
e95828369f63c08cb5d3ef4e8c53c4771ec8c20f9740731843628998b8be5633
30441ba7b59199b51427a26df74faa7c4a9e80a34a8fd52e24273a55630e7ff3
c036856e620d20de89b57fd3ab57c92383b4e2b0ae5e4de1b3428b94934a5542
e91546048b7e22dcc48834c82fb1a31a2b952cd15bcc913a116ef15335bba8ae
7b81922c5721e90acf8e1b517b5d4587e7fdae2e4c47c0fa842491146e85f381
8160aa5b5e6b1f19f03d52954b09f128445e3341a362dbe4f5636332480ab16d
b5ec49e7282568b0df5df95d486304c36a5086c626b2c10faa6d156f9d2f2eec
2ce77264a16461fa2bf8424658eb75f26b54eacab3f6f0641d3ab4061d29deea
57ad5fccd90a695237bc75b02666f13ced9b0292cce92e7c8b6070c655b3b9d7
c330a0bbdf6708b9a6858e0bc4d0f233facf4bd31f91960c4fb81f1ba27fec0c
ca0a4b625ba1e70118849986365419ae37f530610ee896f382d2184b093bfa4c
b940b03af056c59179b70f328cd8574daddac990c21e0e94d3513fcf7852c0d1
a0e04b95c10b9e66620ca9d7d29e18d54252818c215a4ad949b96e006b4d460c
26070d5ae249b2e68dcff1b06ccf5fd8e44602b8b3593a607aa9d79737804401
bf636c75cd6f00b4fc7782977c034f06ef446aea131f3686946b51f4ab45de39
61026369632b3ad88216e3c4eada6a0beafb458e6d388833fc28f244479adc5b
62be972144b16cf409d3087a9f42d8264379de42a14706c7fc2c698fb2946593
da2202cd16bc5051d067522a96c196d443da484c8d425f8f09129bffe0c0454c
1907e3e4916c061a1d4c6595d2ae428b1995e0d484ce139b84131f6f0cfc5efc
8520a6164e9da36130a32fd123c68ee1ff8f8d046313f20bc934a6692e989ae6
398b709d7247423d4f5ba329da678e27f9b3e22afef895174760810ba0fc5261
6d2f6ad5fd7f1c7307e0f08e38629e51bf006ecf0ed93d4a2273c5d702375177
fe061791bff6ef1ef4370634c1bb118c752e794d7c9cb29e4a57e36dd86f6e4b
ef99797bd932dc16ec567a8e28e9560c285c80d479f199ad9807383d01697f86
ff9643bc152aad9734ea430d6d3e9c03b8cbd752db9d2a44fa98ef6037413680
1269e5622a2fe475139899aa49800bcf4e214b36185340a5bcf251270b983780
98a9ad5c30fe318b289fa69a76f111434c57707987e7f02123cf784ce93f40aa
5df54bb0b07563681463fa5d79a7e242f88ac8fc18dfe8fefc684c088993d495
107246e031884083a0dcd25a1e6b37892f044731f3be64534722c3925f42363e
ec0cc5871d30f9ff7ece715561792b6e00ce71a270a8d3b77b3dff176c6d7356
54b069a6400a72aa1bb1462dbea13bf133454eb9d43924c741c2e7bdb084fdb0
49818bc39c71068afb192ff478763102817d65ce30320eba1aa7997132abc365
62c6d86584a3b6a74301cdb1205016c5185bd31df1bf18d1ade08e11dc3e902f
37a32774a8f4e94144e79b4e3dc078f4f24a75676b63e1c7eee934757cc2f1d0
04ac4a0d5578dc1fd31e6f5f040ff6cb3f2d5ad02911dce6bb86b4d58307e9d3
dd9008fabcf95c24b14e9aaf0e2ff5f7ddcdf33798f64d7ee3fbecc92a3f3e69
29d8a44563142186e919f6acaaeb8cc648e9c06264b1ad407888ed56cfce8d68
f07c5791cfa4bb56c60049102f8827d823cd639a02072c991132609ef252e895
d36fc9a8992e95c32d65e24724bcff1839f390a36805b22ec8bd9dfd466edbef
ab55bf665f6dbf3b3388966e0dfd99440110200d4219d6eab820cbb628a7570e
fefa85df14ecf355ff293fcc096ed5d60c0a68a380464f8188baf4411959d623
42c6e4fb4f1a0461055c92dadcca940eaa0ad8420a41c5feb2e9d4338ded347a
5970f534631b542342ab61d91c5c4449338e400a4c90c7f59429314859688e73
2844c45cc3a42a73df0a705135e4d63a2d4211562716939c4907cdec9b119209
27f642d0395524244248c8781642144d0b762a527019083c46dce85622baf88b
54df1ea340c1fa48d96a5e6bc7b6ef7c4620e62ba06ed15502457b5d1ea46b53
1c896da14e22bd4e7301e80a3fd5ac31c001d6b17a9e5f6c486dc0b291d6da9e
db44d30fbd1d49f2832448b1b68ff44ab86118a722e0306d771415380cb12a41
0bee773b6c2bb1f937b918b2b78a8eb19be804fd948e75527923b7e40a35a16c
baa6fa8c879a76e06c1c872fa6b7c90ed5f9736224929422ff6aa18e494e5272
a73bfdf03207c93ae20d52063bbaf0193aa276cddcec266b655224d30ed72571
c9218ed43439fe08fab24148995214f24c5feb07a057b5f73913e3c28ba9fdef
f8245a2d2815b3a6047272a838c70ebed17d944e247b2755b5a2aff1a16535b3
d1a71e0521d2bcd9e139f6ab780da01d763d6b2d850817bc7bb7ad8eed7c7964
5b9673656d1adfb9c4a6cfdc3c9e8b5abb9ee985d097b988fee5779715f4cc3a
a9a1d1ba091b9d5641e5c06a22705f80e14e2ab4a4a77588a499e88ac51dac93
a8db6973f1479d9ef36dd4877e629fc78c15be666fbf08e03be8bc635b1876ec
a2fe5ac4a2df725e942f1365ac1e9c11bac2f5b72ab7b19e5b728e578dfcc3a1
148aca40320598a400ef192304a2ffbff40528651588e7adc6f5f50e8d80f946
72fb61ca171a1a1ab8f26eb5218e706924732e60426447029ac1b2923f75178b
9267bc3d2484f481d0d54788998e4771e06971248718b4f00e546004556ce1ba
bae305c80781857cbd20481f3db45d3e1d680f07c457d3c26f03a7a25274c1d9
a4d8ab3bf60504b28592292de65545f26db8d7dad253aa9e893753a1d4449bef
d10f28a4e466e178644fc53ae54d4288cdc851f48194eb186c6062b57594d2c0
81c3062a716673b3f1cdb0308330d2cbbd11b03caaddc97c218ddd801e56f809
5e7005d96adc01d1b00379d9de591586dd0110a5e2dc074ddb5301f30903d355
77935eee4068177f73159bcccbdfba4629a9e06922e6a7f4e156aa2759ebc3d3
eedd5bf37de82e13714566ab8355994d2a6b72678ac5c5b1ab46303ba51cd95a
443139f644b8220cd636be6e05f56149bea78ab17af47fcb3f9cd8d586be3f7f
2e9f6d37361236a7af4c574f866217ec0a4877e1d5eda0824e031a7cc071a091
21e49bfc225ecf32ee601aff97fd2536c772066e9df3bb13a8b17fd7f446f276
b690af332a138bf46151d1a0d0814fd5cd1545cd01294a0e55f1fbaa08dd479a
caf00d3009a834d72a87ca2f393126896a7df5a0cfe8779488b1a0648a5b2432
dd673347ad49a8787c2a53ed791956268eae01ff575b2a8f194a953ae923f032
3549ec75005b84eca3b5af1dbfe28a6faed0c8db0303c8baeddba1b4f0c3f0d9
f0f3f75fea909f03fca81e27ebb20b5d0eba9e9d8ea233e0f108f654064546a0
84416581649c98070762c05772119358154d6c2718bf613faa0c8a55fefad1ce
be02f7e6e242cee92c9c88f283dda833f6749cbf6ee14a044722773d5174cac0
903fb7d8a2a0467f8694f28fbb12b0854dabf3c0aaceff7e90ac4d4405e38fa7
bd314b658bae5214f9569eea0a851ae2e51e418ee846f546547d5566850ad50a
1f8d0c3bcb66f2c4611b0d0591799f98a35bf9b2cfb316b29bb7c0711551df43
317969b9ddc55c8f54326dbd4ed3b10265ba6ee623967e3cffba91fefe0791b6
f8f9a5b64afb19fccfa725217f873c37cafa02ce1400021317e62de638788390
c398e18532c76acfbab69f140f1b06232d1b7e70a9b88d8d6e46fd64c2a28437
c97d8172bef8ad7d563ee0fdc82cc19d77841455a51eb4bd66d0e67236bcc2ee
be4ef9abbcfb1c886551707878c8ef49db7b7c515a4789994963a2893183060f
bc33c601cd1e2e637704eb2f52bed527e3f7bb3c9e312cfeb673e2e88e58884c
5a4847ba6a277a4b29948a6c4dd2539061bbdc789da6267d6f26a81e7b542fa1
ed0141e5ddd30a265d0cc7e4887949a95a012a4d1a21f5837d6cf72c890fbba5
84f5920bca02b28429e943393ba2defe668544bc17c77fe7f907fe35780d5a2b
45b89e51f3a3a6d42da9a5cd086b746242207c72978745f7ec2293dc68659bd5
1bfe6b5246287d2054a49f714e23f935f21b86584d5ffa05483e6e770e546091
b39c2c94e46c1a10d81d1f5a05715e5a7d33d5efc51fd74f1717055fd0850d44
6a29223826d956644be7819f5c4b4e595eba0fc55cb61ffd3c3e0edd64f4f01f
9be314344fa1c44361b77ea153ac6480d61f571290211fe8fbb3b5c910b79f70
1785a2933a9ed1a3a94e1c0b4dd28d57368b03ca4e3f07117a1bedeb9f692480
de6d517bf0cfa4339659a743af30034afd2e60d63ddadbd21519b8f8b4190b0a
50b2aa175b659da74112c83b45bef79e74269a4331b514f72e2aec71249083f8
cae16ba11148bc3d9c276a079bbe06e0100a9bbfa496eb6f63f64d2f02192c66
a662a6ad4685162f60941d14b074b00e360644a9f89e11ab1d14af351b30a516
1a907570634ceb0061d747b3c8d077361655183421231eaeb378ecce0f746f2c
a7aad60cc31e9a8d235f5462761a7018cbb1ea2f3ed612b6d26a7220f11d8d26
f19024c99e9244f556a6dffef6516687c777acf6d9b7d6e4d700e1a520b37dd5
13952fd3ca0df664a5c6a9ca4c83131a0e8abf4020bcfdd27660fa2624980d8e
bcc808f6036eb393c127356db6b8025cb10ce0d710b937492745033c7794d031
dc87bcae864f0767ba2761b5433971975a03542e589d44c336b0ed15a764dd71
27a710417dc9cdbee5223c74435bdcc4849c3f43c72536f429e0478e5f0f54cc
510e1f36d9fc26ea04f784788f52bed3fffac9fb86225df86186c703fc6d1bf0
0f293bde2f83895ee620ae9a4df76230a6d0bdb0cc0ab8908711e3c7f29ec290
8362a2d73f1f0e26f3e9e6450375ac2ce3a2b910e013f9689b5697ead1083af3
e6bc8a62f1344312594828e064a23570f1d743b8ec9923522b44718d8b25479b
6c9af1759d037f721c3fc61eb09bafdc8847961124d36762f89639378b9cf3a8
94e8c5d438ad1a674fbc560c9e7e7d264186909a0272a3c272ac022d7d055dc6
8f984eb24d834f21859bdd50a02783bb205ee18fc63d1dd80163e75d3ae2dacf
4cfa1d10c131090a42929086ce35b5373eba5c6449f7d2bcbc7d06c98221b36b
1f03c1fb151f769397c0036a2720219b12e720b2d40b0f315d8f4aca043528a5
68ca56644d2cf642457ddeb62608a88d502476558b0837375de2e0ba67a0413d
60b0a06585793b4172d36a842aa3451f760a0de5061f24c58991c10fe89786e5
0a10c3d058d36d32fa703a005106f681807482df42d746a6d4dee054dacb5838
3c0d395ed1764325040a398b72e3d8c47fc099a14064efe7b66b8366f7f278d7
41219b85c827e30d93a0405dca3913aeeaa074e7b50f40341c09b938a9f1c7e9
ad875a0e3e7622fffadf674e6a412139bd89d3d47676c96f66a06ef1070a16dd
5b1158e17edc0581998c78dfd27043e6f35af93f793a41db00b4e71ec4ca6a0f
33cb0968c037d82b9e009e014c31a3c3a4e9db371b63518e7c5a6ee18125145c
bce6f81f68efd96342928eb93fa4cc964c16ef3f0b8fde1449b11a5305a30b50
6a7aa4fe8c526b2263adf687939a9238a207e247dfaf777a1255e3bf34e5ac21
b0b5515412bec88eeff78f4f027f8822f49d75bdc7bea168feb1ab2e77fcda0c
b8fdd068dd81ed819261eca261378dd9dd30610a63b9b60ae726428969742901
f6907f13adc01b3ff063c56a28a6d79cae6433f357922b0b8a33d40b6765a5e2
c5dc5df4097d251c68dea5a3202771e050c7be245f99e92b3dee2ed750921187
d0a8b9fc3a12755d9672c56035ea3b4650e57c4338bea4d0d75e5a131a592afa
8b9750403cb967d143377e2f8ec3001c16449273c226d235eba54b24aec1042f
5d346828e08013f95d882502f5a374394ed0a322394ff533d811cb8e5c454f2d
fdbb8608e99a18d75a10e3777eb764a028cee5320f3cddb32966aab3ea9ea5d7
156c6b8b8358cf7f063b3144852a487879fa9b52f1deccfdde203d2a759baf64
78714c056dafe9c6cf81b1fb3d9d49dfd8258c47033925d96fa62747fabd7f37
4e7b4c9046c334ddbf1275adbc9586237d558e0b92d9fba38016ca06d5a68f48
0b1b3bbac848aa4cffabc15d9892a507e2951fbfb2824d75717f8689bcd19e71
d99240b453354d42085bc2b295006ba40c12aba19dcd2ba7f5461600611a5aa3
46605edc8babf6ddd62d8e340c9b00862a52f9281f130ac3a8d1540571e3e2c2
fb8a8fe663b2aa5e35c0fdb6f0c7e6267da99d60292d772e5aacf101cdb2b947
2d566c52aa089e72101f0b07b02e8a1b92260e95cdcf74a375e7c0aad817df19
cceba02b2652816cd33a7820341c0fe8cfce09d53bbdb23e2394360d5e969d45
cb5f71aa7dae3f2c31e9078f4ae4bf34808723b3f98763b27ffbc77a88833fe8
529f494967a8d4ff61b900a90e9f2d7fe3074aee202a5e12e67b0f752f5184db
adb0bcbec1072a4febf849b70a4599614de270e90dad8bf4b3c62b8d86ecc3bc
7b48f0a86512cbd2846a9589edf2eb3c435e5775b820011554adf88ab673615a
eca49290d2651f2b4524b5dc597a0d75a186b284b028a1063c1b28148c893ceb
1010f0379a819ee39bada94957be52e91088b5202f523fbadb4af0d5b994a7f5
f02989ca058a4c0f08925be3bb3af92cd55445dd404f0ec2569879501d57f446
18de8cd73ff91059a945f819a27058204b6b086dc14a495cd4bbf5cdc0ed71af
567b6d739859690b4c7f29dfc0a88614d3daab2b64bde5abe681e47c4b48e2e8
600cec2603bc21bfbac0a40f54da4c8d3254b1ab02a5a3e52b1f21cea9fc521e
d0701514520cea904c5b6a4015f49f23093aa099dea4f92a13b79d44db30e68d
5cfa89306474fed320b010b8ee89cfe52f3c377a452dea2a22d1dcf9b5e07dd8
42714d336982ce830b0f48039097ce8c6544afb783b65d07994552dcdca23bb4
e220ed24d42f5cf8260b6624f0ef3d72767bc5d29bf9dfd78ec5582e84a19f77
96e12190eac4df7b4547e092d2e09016dc3993347ea150d00442e1ff86180080
8b4f7378aff10f56e5750adff54b98207ae57705d0f21317077629f980d84020
789c808fdc45e235b707cc4b6f1c5cfb995f9c13fadc47667da964949226b0d0
f3cd7f0beb30598b8c8a4e7a217ce1872426bd8f10605a334e5845c522324e63
62a8006a0a58e11c1ee55849e61fea64f6229d419576e005df7ee51b6da56ec5
875b2b58ecc48088fee04d532e57bb4a0f2c2fb5a7011b3f098e70339b62df38
5a7d1d30f3774a5c2e6857547155e00b7caae1d53f18d115913eb7d9a358f466
425a35cc4c0e54732e7c9ff0e6becb38d372e4bbce8b1f4a9c2789f606c4d787
d8fa6e85508b9908b5f7e10a369e16363292c7b0da2f5f3078c3bee45ca5b6d7
2af858afe3af71a06e5591413d6cde1b1dfefa0445164a9f89c20f7ca99ae4cb
f17ba5c55ddb26bc58eed4a151a5c762d16c6820cc57d2e122b18825a004c1a5
fc10d8762c2a158989e1f604384fb782a3e5758cb9f17ff2f56702a5ce08dcea
0e95ec1a43bbb821bafec5239a5c77ae2a93eb98ee17ce834100e1e432dfb3db
9991872e30afcc7bc6afbd25a55fee0f35fdd52f73cabdf2e033addbcfbe40f3
88884b84105d24f232d02627202c68e029449de563626963bcae8818caad820d
0995d6bd8eecebc7c7916c34a2cccb7901a10e6355f3ef2d5af8b20c0d5e5514
c24d509a5721ac6306365106a63d916a076555afa6cda2f124957412ca00e224
2e71cfd8775a4edb8e3de8140a589a7e972621f3f9de9a3d9fd37d7c7a6f6dd5
4ebbe6aab16511a03de8a6057cc352778a5b2be150cbaeedc34e4b8ca3580301
04700d22ae08f324d6a6801784b8ff57620832f332363fa0dee55b601eb7e723
45129cb26b457953c258d0910f28cbdcd5a9c0568e16bedeb5da052145cd409f
86cdfd65d8b1b6e3688cb125ff7b0c1dd4e5c3088427c846a74e9c8082241134
70e77f49882eef97856a9c40153b05098dd115ef1608048e2f473e27308af41b
2520e8d863181ea98a85a553863ec3a3a0f369f6976e404974ff3efcb97d767b
580a142f8fd61ae74740740b6a3e52c6a8153f6fb613de69783652246e4bfc65
e9360d9cbcda55105548dd76d845d1f22d80d36c706bb9056e404cfb5a8f3f06
ef6fc6a7a2c5059dd6b440a46e2e984c55abf66003d1dffbed97a1dc5be446d1
f98b5d6d23e8ed42237d752f1b3ffad82799bfb2f1d2de9003bdb1e75db68b9f
7e9579d5f6cecb7d191358ca732777b58987c8782641cb6115647681890d07f5
5eee21e7607ec636cf0f9db75f9124fb544d8f56367083d3b8778d67c6a0d526
cab1032844808a8b28e5bb431d6cc950fcbc8a830db4d00cfa73c55fd9e6da40
7c3379b195fed573f3ef3f50709870799505fd6f52c5be3ebaf3f52c844c3f06
011ecbff6c3cbb96567d852d04ed7b5bc04ee5457d72179c5cec4035e9daf9a6
01e7c558710597311d65bd2f78dbf7acbc42d23f9ac6e3c4482d56bf0c1052a8
5b34535033df1e264d02a6885eb2a1e8cb235fd915dfc4f8edc524a00b97b3af
91066981bfacc5089bf70f80bf2d38575da1a3c243129a99f2b38b64ec8b8f83
38168fb49ee1e7a2bb6aa6fa1d298cd49e8a52d7c3239ab1eb63532f206abab9
9f896d21d97f6f8b19338c1114cfae5f388b42baf52e896d99b85476ca141064
25ed4a80e62eed2e7f3fc3817c423e3bd7c3714d9900d0849305278bed6942ff
305cf42d93b2fdfa0d0546c3eea24bb6e436967bb8319b71bbe5569469787a2a
e32f18116f5eacff86bf3c8a80d1e537660a83d51fbe7e63499b884f72156043
1eeae3a462ad4ce1e1dce48f94f6e908d92fc54c4c5bb78448e04449756195bf
b876fdc3e42888669348063f5b11a06f13c84ed9c3eebdd642b7b116d5a2a4a7
a10ef9cc151385805dfd9c1c7553bf2ae9cc23a14e2692f4fa1adf1814d896e6
61eda353d26379fcf934ffc863ca5dcfd859e093fe51e0a461f237f6e03920df
45cd375a710e208d1e60390bb49a98d56311e1cfb99c30d5bbc59970575bfa6d
26f2fe5e94d7b6fe96725d70ea4b8776a9146783e4b8a9aa765d46bc4457e87c
489a9da74bd63df5cb2a618ec6d4fd70eb3f100250ea0fd29a21bc9bd308e467
e7d78ef0e91e6ceb9a1be2da3202210ee4f1e1df1644bb2243e9c425e55b75a7
900f02313728e600113fbfea7bfbc6d617e33d630d2724f33905369c449da0e4
c16ea0ba4af5bbe04c2e49b1bac6418002579f3361f514cdd93eb7749f729054
8741145e70dad757ea335f58de1b65a58400249461690dfeebd61269f404b2a5
c5aaaa16dffdbd60af0ae4fb30f01bc802466e93822582df37d28217a0648617
7cecc94a38a464be91997c87e72fc02631caf745cbdafdfe266bd382ae189255
70581725b5379899a668b63ae9ede1d5795e71a209e0a51cbe8f6a65df26d402
0b047bb27de6e0e544cd88175ecd3280e9a0d645d601275fc074fa579127bf8b
bf4dc5d6251ccac3365df6094c3f7d38dcabdb4276cfcf3cc96465a258731dee
a2596b7531a31e889396bbb902460f39f4803c3acbe83d19d860532c2247ef36
a0a0bf60eedacf4e9d2aefc20104ff73a4fd9fa7249f5d4188946b2c8c438bf2
e2123435e4945038571c9d2d2a016021f00bb612e21a4066c534364971355465
0e5bb310db5d471ab6af9270cf6636c2e00e9dc48b21dff918e9ed903db950fa
b223990bbc67953de00fc7921765cfe1fe1f52b3102eb78707313fdae94fc35b
c1f64cfda3143127421f2e5519d6a6327be70787d0fe5db5ea792e50b61880e7
87f3a1c47dc8a5b0486f2679aa06c44ed2d5d8d9e5b54b06c710c1641d959587
9d1f93ed4965d7a7163c7404a8a3ab34bbc4bfe56e7f809e4380df88d57a8f3e
e8b062d98eec6847409d0beb8ae44d8abc176ae4559de4e9fec2a6109651a57f
1099246902d8c235652bfa85055614d34446724357574163875fb66c0218236d
2d4c77b8b7e140efcf73a824db6e5f304a823e316926c4590b2cc86559edd3e9
078c10c4d858225b206572b7029f7609fc2d004dff0188205d37d469bf1ba322
b77025ab381bdc3b7cf69313791fc924c838912aecd2f2662e67cbfaedd6f3fa
e62f6ffc0af5a3e9ebc70c2f92a6574c65612dad3e6c6c54903f888452fdaf41
3bcf62e44b27cd0991ddf64474650c5ca1333e750b8e285dc9fb6de3a571068b
8ad77cc1673e18f2ca943af85264054faaad62c51ad0cedcf8817555ac1d0882
ca1a61975ed7d91af87dc9eed65405c35ce22f255b7ee40831eb098dd988c958
11761bee58b36bd75fe5f97555fcd037b23aef052a8fa34017e08cf4290e416c
002e01bdd5a10db8b200369af334b89fab33cef52b9dc07cdc96fdabd26db87b
fe45b70ef19920eb133d64bcf2c3ac0062a5da944765e113bf70cb31c4f695ae
cad2d7f99c4a2248776e925c58acd044e93ae6b94dc7e3d02ae0e9ca62ad16ab
6e86a5e214f9a6c2b1bc846e0c273d26a36bd2c0055986b07abfabd413e604b7
dbd19c8adc72f0a93eb1fb0737ad7f10771c890a1ff9f60d91a524c64419dc2b
1fd4279ae2124ccf35f7bce296353ecd06c805ce1b1acab081eaab8cdeef37f8
8105c0266187cdb0163fa8061e586726d5b7395897d7c03ab6a4513aa1ed3a18
d970633858a4dfefe596518be2103909183176d14c7ac3b5d38299e30b9634d7
99de12a6850294c9815be076202e95d2382c26fe06a36e01e69652e44e40b176
601a7e9c562920af76101cf13775aee0991fa81b10008985683ed21287b750d0
0ba247997ef284892af4707cfda57e6902160c2844c67c0064874050c740ab75
5d12c2347ecc5068ddd9a840302f66425b7a3d75aa0bee0b5d0990a13c1407d7
661e56ae6ff242cad20989ac7b533818d349906275f0e93699f8e1102c68dd11
d64f8ba08b7f17eccfb6776ecf40d1791a10ff921573d44eb1365c4b01180ff8
8c81068e3f78d70856f193a4e793b04abd72403d28bbac2b389b95178904948b
83a0a1cec992c0da54a6780e3c373847f0c9602abdd4e888af78b3a7a2926d94
f83a0f002b0d924db4f52512798e7bd81449a15a1ee06f34a426705b35afecee
4dc50f71ce57232dc54dfc40e3a070626e9726f67ee206686f2e98ca6901f816
6504e7c0893016b650bc68672d28a4de5f598d93e115b0503c59b5f902822ac8
497a4c1366b43ee3755233c1221d6c7095fe1c104c35ef59f6eca2bdf6736438
f1505e182d510e7261230fe8176cadc42fa12b21776b958e168b1b7c96953446
b8ec11b6b4e12aaad327464030b468f71f4e348fa3714505289bef3001034d29
4dc79c884ae8ca840aa979330800e8476d79b8bc4d5582048032f3f60ad1a338
99f85652792e2dec529d6f4a601d807cb6884177b3babd343de968deed45a9b2
5fb7a1138e2a76989d7b3b104fefd231429a330ea41c10af6cccf40bb7cfe7f9
5d2e43a196e668a854dedf5a72f21fb6fce1d4201483784179ca898b0602d489
d9f8e2fdb71c7ac621551b637fa8aa4a920af512064c94913093d760d5b5c864
6a2ff0dbaf41a9016237c14a58af9ae95c570bfd6e03041328bbe4cba5fc1776
b11e90adb879ab1cc200266fa68674ca395da94ea21022b3b5d9b08d12845e7e
7d34a72387b529e10be2cf56d36abcba10200198131ed4aa80e7e7c16b0d61a5
59882c844ed29556fdbb56378b95922ebff72e484daaadc68989d580bad48afe
90e12f677873e8c49f1276eb83b1a831c7a228d287e70edf41c42c4d96f19fe4
c3e94c4c043a184f345843182fc00aaee453fa3dda9b59714581ba3dc2b9e016
cc853a43456bcbf5901c43a608e3bbed6441bf10d87530b6a9de98bd35cbcc59
bed868253762e05f08dc40424fc3b7b387c787b6187e61eafc72ce885c018b01
e37dddf732bfd4da99a36db8d7be51605edd5a8d81fc00a568e835fe27b0179d
83c3ccc8029be4d40b629abea43d342db9e694da15064c56f2c320b2c52a13cc
91e8e16b1fa71ef6ec9a952c70a9dd48996f7495e01ed45de764853878548035
93798c708999a7e3ca568fe80fa489f28743c3e81aee894b342069c80f92a8a0
b41e8eba5926c2a8fb6b6f27a5b384fdb4d4353ae101e00ebc91dc8ae6e662d8
6f86c38720b200bb375e8b78c67845b02dc04950696995efd3542ee60de72886
8e5006841fc000ab8584e2dc5eeb4f05760c2c7439c83dbb2ccd460efb009f71
41e2087cbbbf46439d89acf04d6c7481d93ae380e4d6cc46f5e2a8a797ecd911
6fb53514b9fa42213c142e79d85e74b10c100cb63cf344eda42bb8a2bebb3e3b
fdbdae2a326af0d0596d32788d97cce1a69b0d8795f88cec4966341ec601eaee
667c34d8c6cd598965ba68bad5b7c5686b288479248c6bd47a29f8a453833a1c
75dbb812a82c05058c615bfaa2e64139084d3afe78c8566d44b2da0afbff5fb4
5a32e59ef9eb5cd80176c197883f227804843b66a4b435f24563a832ebc9deef
02d067bb716929f6d959fa393565440be4da8566f17c145d428dbd125ac05147
61b0bcc67a3cb20c60f82bfdb0cba0ca9309dd03ed87a302f652bb95cd41562b
96ab2e7c858bce21713cf870af2d36416a9552aa1dd4cfd14a7947fedb18b964
3621157e49831190000b047a2694e58fb04a7c8db81432c23cb1a44d45a7db7a
7a7c2f5a9d934ab09ba13ebd4c2507e8eb1bd325d41098ce1663b299d9b9dd6b
6d2e1ac2694fcf321c2d8343f3f1b93b8a261764f36246e1964499f05f5c9827
ec439488311cfb280ab4fb80f0d68babae6608e5939e8ff095b3d0b7d1d0b450
a80d0eacbcf736e1f5140d5153a1ac7a8c5921e24f15f6657cecc883206c642c
53f7d6fb2f19f838586ad40732d2868365cde0e56a66dadf40781de9fa4a4af3
bacdc012cdcc53e8a08e8edb5b022717fd53b8b01e308a9ab2928714722713bb
6391df30ce412fa2d3209424412015e761bf9729cd88719a04c2eb64189e6dfe
8d456213b5bdfcbd4b118172a5bb035f26ddb6a59060af9f43dddc0e9d2b02bd
2150cc390a6b81c8de5e56c07a0d58c264dedc13deaf29fd2c4ad2c7c759adfb
c38e4d511d30a8501d59a17486570957d59e4c8fd36e25755c5a293082e22946
1e50d6c8133ce27fb745e6f04d81c093d261fb2be5bf99d9462ccbda501c33e8
292f8ca45d03ad5248f8eeb0169a42426de8f98157046a7055f76e1081f5e337
10d2f71fdb7c70de4984d59ddd50223adbb3470bc9feb14cf7f3587c59c9884b
1d34f8ca7cf28f1f685aec1f1d84941e65a5497bdad5cf2eba48e61ad0e2b282
8b67cb92081a82309d723230bbb024179dda4658a9dae49518da94482f4d3959
f13e0f31c2cd240b6fbd39864e9926683b596824323f145d14b355f5f58caeb9
7735f94d1a1338953ec47b5b55bcd5d950d9b8ee746ec5e29bad0c1e78341772
a8b9690ade2875faf268b8bcee347e738f6af8d349650da6e7567a3a0f18df80
93215baa6013b23871d3c97ea9f2e6c7246b08f180b7b4ad8d20513a9179b8f2
71133e638f54cd4ff4c25b063aca89f0f22174687d40a0cd38e38c838839bf12
8064eb9e5e90955186bb31b987199836ccba0dfa82b3d2fa23090e6f41a072cb
7750e6e702fbe244cd9cbe46ef26c891467865f271c7809b3e6f04b9ef0c49e9
ea9bdbd092fb16bd692b87c45b2300ad8e77012232eadeac09459f312b357106
95a91f7e74139fbf70b99d8e7385a183342f1c09dd5c90da87c999f99b91f5ff
33740475d83cc305102751f28de71389a64fb795ef72c3901e42e83b6c826172
538d26621d4b9b2a1e1eea2baf1b03f5c50e6e89073d9279341db834db684978
47094001a67ea60b7bae5cc71ed41709e7e016a87469a2de0de09ab518196f30
f70ae526b029932d83ab58c95fa98bbc398aad8f9f4e1d035dc1357618d2d866
a82c24b42f8c4ec78c7f292caab1088f5ffd072c84ab7fca839dcac8a9560e71
c1919f1e946395e523ae9a64dfdc059a436232884af3e118917562c92f2ad2ac
07140bd8e4aafaae817c70c3e0e6ef5df04c6ccc7949f02ec93a5d90f0ec3979
56ada3cc87f1b81747dc419611e791b482f6d2ddc03eae2d8f4fdc4db87b7819
4b2ad7c986f0f703cd247450c4877111d4a00fb3c189658435c5238bc97f5883
fc76ace27c173f00bb26af0acb4361ed6f41483ef8a2678630e60ad66bd56848
5c8dbd7c1fc7cb68b26e4b0f768a1aef1c9fa57d778cc3511476c6f2c9a30df9
5514841d323f61c8038f164c5b9b318f38146c091b376940affbd32c887d87ae
907aac5a6cb4b32a4514f024aa4bc7964dda5c0c82c77886a7427089742e42bb
99792bf026d5e3a5c6922830e2436ea50ff5c91d7abf1dcd49f727cd92973720
aa125a219ee1b9a6171966e16919c4371ff50adfdc8b563f4cb7c6991db92242
a29e4451204704cfcb5cecd90bdaac68ff23857f00cdd61b2e08b561bc264696
af9f5fdd33f7b4607894de3d67e33885677fab0aeb8036e0e9b6e5b6fe01b1e5
f985d625d999ae3add433389b740e78841f2fa23a05628237220c2b3d0a6b688
0ce37d6d0b54b95cb2ebe7df30852af688e0dab53c9d6fcaa3ebe773669bcdf6
299a538dcd0bc54f6c3e8998f3bbc4a79b9f05ec76bbff721b32ffd1f34aab66
51398d87277d04cc252e8ab2dddb18c9ab4bb323f34102ca7e74bce6c786013a
09053ff17d0af446fa59afa024f786e603a1193b5525a87a1f83f4163f071e36
7029cecebbbfaeb6ce0925dafedaab59a1f0a67ec710636bb43b155aacb67633
961b6cb12c22b1feca5caa85b255e83497544e97dc8ac2a118eda5fc9b21991d
af72a5a774ca6dfe5783040f06eb04c2b48aa29540926d572159c2722e0ce6d0
ed010c676ccebf93052d8ca02026c6e33031a98c2fc6104b3f0ee4a0860ba0cf
0128e0a95860d18ba6b234cfe4e976871d234645fb499e7c621c541cc1a2597d
8f8db85245649029cccdd051225e4d000faf8371721abbe8438cec624ab7afc9
4d0652bf6ba98fdc275e6ab2aeab05bc9c6b7068f6dd56ed6458017a2bd7c5b6
015957e5db0eeade7b2354ce5a6276d61fcc36b937475c7007704a0e959b4a80
795be5b8173ed60fa81e1e4e6b678ffc5b6bf194f1099e44cd69975c58586a8e
6960d0ff65c6581f5188f6f1fef67f16d06d1accfc29ec91561ec862bf8789b2
725b1f9f44d58f11d131e9544c8f384821790e70256bb022535a63bba8dad7d4
617fd0d06526af93720ec360d44462f8090a09fc5a5a0ef245a76cf330c7549d
17411d7b9a197b0726dfafc61129c70520d9e397b79488cd96bd39b8a5b996df
e9ebc7cdbe99507e224e67ad4e455a56afdc2beb9698e0c89d41ee5fad321262
fab4914537c19b339b08a8a44fd49f7dfe0917e53238ff7d1ef3e60250b4311c
74483d4c3161879c5857cf61ebb87fba46c7a5b4d80ff3f079f9a2fb66b55378
8318060cb7b080d8f8969cf10a7da9c2d1dffab881aadf44a26eeb1517b31aac
c633347a5a7d711f6ee913d46d42d574b0a4ced82386f10d3ca4b1e52321cfee
94af23f8075032298cf3f36f29d508e292d3c3c4d2de9677d740fdbb1e57504e
2a464cd047f6b29d9354b1c4e1c46abe9180625211aae4e051ab0ca26efeb2e0
14e5ff2ffee6e42777bf199f32f19559d86ffc47e8510277572ca5b3e7101601
c3d244e27f9c653f2ba68efbfee07722a5eab1ed1c736e80f249cba46337d86d
239fc0ad606e5224a059f8688fca617103bfd99adf7d8159abb2af918bec63a2
cfaba541391989d53aab48b58b1858437bdd629f04bc2da345e3f3aeec4412c3
2940be182b5a8b3d21c7b9f9990fc3eccb9732bc007ebafcf553c694815aa0b7
463f8cb7bc4276321fbe5627c760078a3e9dd6ee10914f6c040e2bc2f5e2551d
e44d227cff496fb4a4eec8a7399a34020e91eb80908ec98ab4e3cf70716ff771
7fa09ff7d3e92e7568a0e9647717d917b89f6daa78f1ac3f93f2d3c7655291e8
b69ffd3ce49d444dc4b709077e919106f339cc6309b53cd4a63b431353a4531c
3da8eeb1a2d0934326540211a4030e7954aa1145cd3ecae1e6515ee562773213
53000bad0101128fd97ffaf02329622b460fdc941e5bb3b6c36865588a96b82e
84de1187486ca3efadc8e67285c73aedfb0ab5223aad3d2f4bebb2d454bb2d31
fc932d16436c1e30bf773db6b83022d13fd53678a6fd98b70130d51ff16a2baa
241c70113f558c226b11da48e287efcd3caa19da4677ad42bf1ada57777281b3
b810b5dbce1ace0774a438f39069437171126b9598e0532155b1845b835ae0b3
d5e5de9e4265de4f5acf7c55e720e0f27211feb31eb7d8a682e92645c20f2ad1
83b8dc991cfdb03c81d7b054adec3a817cc6045d08726f40a22a59e5201f8bdb
8fc996efb8fd8f8ecf3ffc43bd47d8a9234c2e48707526645cae48193db51fe9
c61654d467897014a028c361ebf7ff1c7dfba57c24fca7dadb66f26c43737e8b
fea8fd93289033fe8030dbcc9bc4ad537e98dcdae34c435ecf176640ac4acbb3
48404e30c8c044bf3181e5001686a1928a460f9e777d513a16d2187e7fa1faf6
91f6459fcae090d61a81cdb9a2c268c75fc76c0894d8829a0e8938358f7c34cc
ce26ceb9d3cc5c368af7d0df10646b72bebb0c0c2542f9b4488c7be58e4a80ea
a6f4e26e8dfe3ac696eb02761487198eba2a4536dd93f970565b20c771376dab
134d53cd98c05e17219cf0172233b54e490574fb491caed98a86aa0a0f2689f6
f04b220e00c28ffbc0b4855a1340fa69d5b06f581714e5d7ee5443552e5cc9be
b2036844f5a0d6cd8e3475dfef0b32bfce74720cbf5983cd62c858b627638d7a
28b7b7e3f4c0a86774d667014b170a0b384050ec2e19977d51503f9ebfb0e052
b3efb735f8e8bf969dc23d8eca211e90cb51ef9f9642d18886db44cf90bf249b
89b050739664fe9522695b757db9d13c495cd80c5a4d89e7e5dd95ff52780d64
1b55b6dec86f4a1af1cb648ebd86c0cf6ef94707f5fef80541e653150c4c3420
7b5a272363130b6bb73543b822a037ce3bd149959a461e86589ff9732da603a4
7044f21275f0aca98f4760bb2414af0ff941bd71f8c5f3ad0ac656a9f133baa7
90aa6f6801e57b065b61b888cd3b3b619dbfe931624e38b2ad5b31658a45901c
5f6b9b07386ae8db3a34bc184b78ace3f47e91a88cfa657622b89daf4019063b
1869ea1fe8dd3c5e07eefa7766f4256aeabf206617a4083d69d1d1c9d8fe8027
beab66e773332029e9e62158b05d3c51596cf28d033de9ebe433caecd5cd02f4
7687ae3150925fd61d461efd80cd8a6e60defa669b0b8a53e5a1e078ac3af4f0
8ea514ec7571e712c593848a8aff725ed00a55814726a4a2c1c719ee5eb935bf
7a1ee560ecddd5bdff1f086fa99fc06601b24d9bf7435624ae3f7cb625d008e6
451ac0086cc00f2b6787bfbdbdaf44c880ae76f0633386c8eb5e65fed8c90811
796a66ed3645a072ec2dc92b452bb302ac64dbfba23cb0dca0ce570a259b4eab
2b4243c3d2820e159d4f928e7840d54daf2e5be3bf3e6340a474d195c0101ed6
8afd45dff073c1e873ac75c64c90fc7a278ace2d267cc1503b87fdfdd1f97d42
d343c529727a9dbfc85f97d6d126f9c2bbb979b156610ac7be056b533408556f
68551b21ca0dfa1ae6b50eadaaab4603debac4fbca5ac20ede7260f7dc62bc5f
35eb20159a9c3df0f49b1afd43115d32c4736f7a62cf68151985953bddae9fe6
85636402bba894b67c141ebf91d61b8679181730c2d5a7f0d04235e60049151c
b50649d37d0117d3f816c749321fa797c5579805bde0ec69ca6ba6ccb2515d94
0574a1c9191a8fdcaac94859583a636c59f4ac72903efe661fd11180264c3a60
768b8401d0100d424d66159e4a74b12356607691c149951726ad46ac9b900f3e
0e285cf8548f6c950befb281f3886554841215852a8023e68d1c2170adda50ae
a0aaae18fb614d16a69cff25028d73455ee0c4f7038caa1a71e65d3c72fe84b4
dc517e2ba42c22999df18fd4b495aa77f834d47930f5fc9c33dd048a4052a40d
4a53c0db6856cbb44cc3aacfe667c2b0509f5b86d2b63c737ab8abd852485473
f5abdf67e37df9b9bea973ae742ecc131fb33e8afd1fc8f05f92d445220a17d9
a97caa180880068fea595ddb7a314e608b4d9d79f8f825dcb3e06e70228d8ff8
39874edbe4f28278cd064dd65cfe5b191e35640a70cd046a0c0e3ebea566c594
2ac75ea7d3660d26cb4e8ffadb3d58924a68b958d0566bd05bc97e51f387d468
eba6a7e9d5147a8bdc9a4966e6fe4a06c71af864660ba057e5c3bc0a5eb01f73
ff9718475032a30220c11471fc2e98d0aaefdb4840110044b817fb32b50c5349
36a1d489e663fdd6840c9145bd13a91d6c8651a92cf61f439eca8395865af7b3
fbdc0c12b232d2c1ae8f41b63fda91be7ad7d2c1ca60de4e14f4f3fa550d1d43
16a51ce15157c1861f45a31b81b5211056f1c236d751845d5505f398744ff461
03e94724ea8cc8b2e6f17cd262b305f40367e46e14c3c55439aa4d8650188c5e
223c04bae359712d0b514a119d707f3fad7f087f5e817b93104dc6d09d50d02d
a7697d82e86b723e2e5b17b1655df825b212862e6ad34a4e6af018d641ea80ef
56488a6c96cc18bf8a9179aafc1d8c3efe96ae400096d3821e273a62306da1c3
dfb31ba3aef3403f2ee9f478b4161df2c73a66d15a34bbb4023c6809fc00b05c
ae26d123b8001f5dac383d0196e5bd4454854b78f92c6055496fc1837aba9677
e3682db9bd9c41872930bdb9b3a42dded4f4140c1df925596f5dee5f9d8c4108
b970a8849b4b2b34af8ec04468e7987a883ab6eabf2094fb6553d3cba1c821d8
7b5aca68d0f19ad6f9511810b812b189562b91802068f6a871931a75e41d8339
d89ae5713aad456f161be053221c42a98eb6d1e3bd3fe108fc58dbe37e437f8d
7bcc08b4e8b939e546b4dc2c97a2cd0f5fb80e4a0174c16e07573433fa1e45e4
e10b0fc3206958cfed87c4e223dea671e89ffce250c392a4f889e447dead8002
25cce0b8d3752688dd7321027eb52f674bae8143a90275fdf8dae31351642c37
ec1fcae0f0287a2fbf88ef0688ca11743fed9ee4bc96a6200a52a082219bc4e5
06a38f9fe2de5015ca6ba0cbc0d6f2767a865d21048c2c82a7ecfa35292dc23f
47ec897472905d9bc6f236d32bc7b5fa5d7310052a3f03cbf94bb8882b1af9e3
4686809804aac3087e6e9c89199404aa51f2e1ae05f115eddefc74892c5fbf35
4b0d735a2025ad94c3b6d372e9a39e00f111baaba33ce61c5894ba8086033208
3a1a83ad8deb5918689b2ac053f7405ed0607624646ae58c219eca5e64515867
a737d5cdf34cbfc2f15ccfa81ad89f44bbc1379fe72083c32aaf23c568079692
846a9b667e579892b447408d1fbdc3c1924e6597648cabc887b4d9e4cbc8ad99
0d5c1c474c55049443307c0d6617751daf840fe52d329f122c1833a9a4e7b0f4
9bd0d3b9560b3d0aca1970f40cf64834a008a952e0376a88f75dc4621c39e37e
6d204b1852359fb15a5f3cc1c0d1f5bf31a802b610cfa3192ed1bf33f0ea57bf
2e489aef3b2160282a642325e488488d99e4ec4ad9e209d16d9f2667b8d883f6
76ea5d0bb9980786fc1f6fc854fd8ac699c964cb6864c1f507bee8991bc3b104
24fd557b80905e7da89f5d2b1010585dd18282dd9d2af850629d15dc14d44182
298c0d0bbb4c066de90b37b5358f146cc0431a603bc81c6a83f560184a51cdf6
c17ba1ffd2ce9707c4cc94af951d2d5dc54789dbd245a292a40e7dbfcfc49b53
43ca84591cbd0e31fe893aa3e76549532556ed1780711d40fbc4b783a2a9f5c2
cc6761e21f66b43c67df6810d9c0f66f72f9c8656a5ef8485ed9b75531c67830
ca5c959f24225b29848dab9c451f8bfe3ba31e55c035bc063261e1d787e35371
01daff6ebaa088b57390e592401922fbc45223f3504531f062f592f36ada7668
a5a4aeffd05ccbba57b5a94ff0224cabd1bbe17e2eba27873cfaed487e831f65
8ae64710907262c1945a76b3db37d0c6018b1d465fae4b46d62df62563257d72
914f219e5a3cc0c70a600a56a38ec7866ba550ffd96aa5838589055b1ff6f360
260ffe4f385130a73182b63cd02ecd6f4f82baffa1a027b885c5fe48f7e7a0f4
3c4d0c004c051ad6f4dc122f77e96fd73f901984381087e8cd73e69a0dd5b0a8
c2bedfb8805aad13afbe3015562eea0cac0a7dfd1f75fd7d22e6a210c2ff7afe
15ef523fe0cd9691198ebfa6c5c82445a20a15fb7ea4484f931f1c2925d411b1
5acf621f9d15ddf518995e1d96ac143ad1bd505c8cc64cc9afc175ca6e20f736
8e2d0840793306aaaaadabc02c0525073793a2c9c6350a828dde06616fb900ac
01e503ea3086f5d4da7e3615dd03482388d87afeee595a114a7d033ae060cd34
079ba3398e14aec9c8422b8a3a0a5e8a3601dd58b4c1d8c0b34bd41f908af95a
0ec74f03fd73c9e29ca7ef1c159559fce8e17773e6724e0d8650d91a3ebf52c5
830ab65c3e9a0bffdb7ddf7160244740eb70959a875a5557580d6603c8a97a18
4e98a0ff20dff947e8b00d5c4eac59e213011857f4bd9af147d8a298d6a42ae1
031424ff5724f5f295e355f03b041e2c47b11512c79c278677826c9c96e3bfaf
2756f7081ad7f467a4f4b4a071470136dd966621f78f61a2c51800544aa0f6fd
7123906eb0a46fca56ec06a3f2caa0ee4ffc343d373a867e5cd697ae5046c5c7
c71ba2c034824c16f3f39a194b2663a69784e4d3ea176a13e5b8e5e177b2f9a5
4d1da06213f9ba3efaeb57b7e9c047a06e40da389ba0243404652bfe5d64d634
6a25d0ab070e13ede47044e27a570177ef4daf1f3005624997c7e85be1b0eff4
785ca2447a295f6b2c23dd6e184c8d148492558ed7a7e0eeeb79bf70dab1ba0d
b9d6c78db1a112d2e19d3fe0ba3a1cb0525471f700f92eda9e3549e672c9cc2b
e6fdf38999554c97656b1c41c5e4c5ed3ef9d24b9aae04e695321ba9a0b56c6d
ea87adfaac32c32049c39595203df30bdbfd990e0cfae3c0bf880d1b650d80da
de5f6129a6d361953f2276bf3b69ea9a706b28ca12e048582a9c8f05b1e2feb3
7f4c2460cb068ad9fc378c10eb6fd5787a9cceede62b3389df504cfb9a3d9174
0c8158f78fba300632d2ff68cc74632479abe617ddc1790d8f43d1de9b57fee3
695be8d861317b36195c1d4af834f23006d3da3fc7ffb2ae1736ee9e39e6ea3a
6ef604f744091f9e7f7057c5be29989c5161f8e7b1d8cda7c1a3140fd6714c38
cca8676c1957e05075dc4c577d867fa6439e40e5ef2105f34970571a1d25de06
b19020d1334302fff22ac0a9bf638d3f15af3c63791919341b6ce1f88d31ffc3
3447457f4ed00faf898a4042a78a7813c9f4db5622b8b681709acf3f39f68371
e0b195c0965af1418415ecc24513095f432fcdcad78230d80803bfc7df0a8273
4fb9de2c96ed67c9fe5fea3de9d84e8a1f42056bd688656bc774af8ce82bca78
9cce0d9d8c1f3a6ce22f76e589442adfb5e8bc8b54af4bb5b5c0ecf2475c95fb
fc244a826e10c93daaad0490cdf06a4fa86455ee0551c0b222e0fe9c5b584949
5d38e93335aa7733db677c314c31c04ec03e2a722e0bff6b65a431e94b4c1ba6
89446c6704918a8781843a7c1dce54dea6e90952662ba155ce51579c1a742559
437e1bb9725cfa10f5ae52f0effa4cea491c6fe74f65e16d785e012ef0259019
af8abb9eff8ad2655fc1e56da4f276e4993b73a3ab44be13e429489ed0f4d988
19ac17ca1161c9b32bcda3f3369a921db685d2a713463e44b908ca41a886c1dc
a0c15ef26bab8867c195e3b676ff1dd08d03eef27f9bf9da6947b3b88aaf84e6
1ac0fd11888ef074902c09ee9f60b0b496d90d294fc9192a903e8b77b9a9ede0
7719738dd6a990bd2b44d13213b1877f8776d86904bf8cd5d4ffc78fe31b163c
1fb362bb24e68cd1223caa5ed1c512be01c9fa91fa4125ec47f6058c62e9a843
8a9ee2f0a709a42dca4985ea2d31566fa1cbe65c4d0266f02b60e2c58cb81569
6ff2c935dea1a9508760982a97d17db2fff664268b8689715148e2e28e644131
c0983cf45230a72f743ec6e412472b95e95c17c7b55eb4f475b62a1e623fee5b
df408a35bf90915ac85429e23b6a462da557d1956338b827619a2dfbefbcc3d9
92a1b28e304d522c7dff802a8c65dc184de3f76498a48b5d49b0a8f733d75e37
c22925089c83234a9ae8f59b1cdb6f72b968f8ddc5bff7a934dac8ab55e8ddce
388ec975d6371403a6d09710f3c21d6563e39b09f458a37ca4575f767edbee7a
1bebf7bd4afd7d2deba62ce6fbcde14fdde63677ca6212943ec782a74343b875
f73bf809669cbdeefb1bc792246ab4b8c682face560c208e84399b35d46f7a8b
ec4c489cb945ae25dc8a9323f6350a64341152f72de3307b5c0ec98585d056db
fa521946672b9400d0603fe157b792d6757d7720bf12d038b722f1504f3b7dbb
46a083ba2b87ac673ad6bcc8f8fe6ce6378b2d3daeda8ca04c0467992a3d12a7
ef023d2c8e8861fc555dcf27df47bd66c581030f4a58be1795d134dc36aaf436
46f75326d3c955965bb47cdfb3a761145d6d3369c69c3cc3a755bd2da5595e9f
6083bcd927a5819007dac308a650e30241145faa1fc7c87326a808063281dd9b
6407e0117eac510118c980af9ca2525b4fd2741899fc6a7a828b5e3879f9160a
404d281c77dfebd4261d60aee3f9822a59266a89bd09abb7fa55c2a386f87bc9
9c860b0b540b0f6326eebf7d0ea19222e7bdf2166554d7a4a4d78a5f8c161f1d
a26a4e97f57b4d4c3c288851e1d27d1b7e5052c621b0dc684922380facdf2547
d70bca5930ec6538f0543b97e9919fc6a6322ed8b198db8c01a003d0a3e234cc
0e65a465a853a7b7e99830343771649c9ba3221aacbe01a16b22189fcadc3515
9589ac72ece4d5bdbee894536c475d13b08d74784ff709517a4c0afee96e0eb2
d3233a5e496ff5039b12a3f5096a2121c272c840d3b47af0abe2b6b08939990b
ac94dbda3f21fa1bdd54fe69e4d1f85138dd57a2829c6b4bb943c91061f2fa71
b92e4f85eb7d6480bd1f4b3ec01265f005afa983fe38e02b4c4b8d56433f9270
308a4823e9e2aacbf197a88fc5cfd8074edd2fe333a432c6fe410a74e477c326
df8913b1cc393244faf66e8b4fc998cd3301154410cc32e6a5c373b974237d5a
d96a290e96cdbd7a01ed2caed11207e2fb4ce08d6af26c2d81b2f53c6070b204
7cc2d138b570231ac9f4f5dcd8848a80ce6261eb73cf6e1d9ebe426235e40af7
1d101ade3ac32b908258e74841b7b6432c2e5f59b1ce1fb8a23f9c61526b7dea
63e822bafe013b8bbd94c63619d0c41384db44aff98a4d54bd1d7faa2798c9c8
8bb2668b2b35c2a5fa95bcb25dfaa899ffadd18f27428d38bb00a5e2652a8f8b
64a3c88a6b2dbd119a0259599b6202fcb1d274d72782332c87006462aca33047
a977bfcb7e611f42cb60ac10d93e7a7ebaf1308f5c5089d4752c5482e5379d21
8e1373103321cba7803980bad8450d9ae7b119d02d1bac5bf98c3f9a890f9494
d594ec84493adef5c14f82c83f2cccfa2bd2aa25af6ce8bf99a8b40fa13b1984
a9ae7a7687633b231e1ddd69f089695983ac85b018d795325c1748e1d6f558e9
1eec6713e0a581949cf09fe620ccc53d929f9fa456e58c2e0c61ace6f3d4e9b3
51dd8c935c11a97ba0e2c0f950b57a994ad91e2d53740b06b8df111ea0a71fc8
73b97d93c39ed3928e4ecc83c746d155d33d4123c3499698b3972fb61de4943b
3e55822154159cf66c479a711d29003553ba6bf4d859bb3b46fd5cccf49d8568
08f27ccdde28108a5da262279c9b9beb0383699492d7f94af5aaeff937e63bb3
23427dae84487df267052fdc7b05aad7333ec7b30d66c46e258ac04b02b29452
5e23cb69881a53410132392725de5314e9862f4821982f5503cc19a91b7c20a0
305f73443ec621e847c64b6c2b16b6c4ec0bf1403d146b2472b6743d81ca81c0
12e3fb3f86303699fdfea3e4dd9289f34b49fd72bdf4e793dce6090a1a7b78de
6f97355bb2ac4f5569584b5c57e06a214fe0886219e2713cd804d56b8c6a843f
fe5fcf1a3f70192c0921379ae27de6a80db58c0beeec99ad4a730acac2d50969
dac449f15ba6087b4da869b1833e0618be4ce4d3cbcc15b854234c308680233f
b0c280d9e51dbf3dbf784112023d2801c74bf9f240c72a3d1d4afcee8e8907da
856091ae28d9421d7f30d99ba9b5de922d6c618b51f484bc61dcd82a504ecf9d
9ae03fafbd503bfdc38d5acca7a9178cf8c101328dca539ceb1d445193a67b81
ed2caa1217cc3837e0ad3976c2b4ff8bddc176ba27a658d85200e54035313caa
a99ee9d1b4b7a7d2c096f3ed0716f6da5a7ff95d14a1e01142c2a123e690ef88
f93622227c07648956657b83ae2c92e76760e8fe4a6e6cb662da115835c6a4b2
67b62a96e22d6459b94a595ff48edef6988888d0a87039f96f90b0f08889a41b
acda9dd7f1bc0b96051d8551f49c0afc69d894840a39f9a4ea02abe8e379d940
872b4a1669ae81066aec518286cc63314a5303c01710ace18ef5fee7a6a9c9ad
78dcef5c07d4af4e4c4f89691c3d4f5c5e0aaf8e2cf2c7ec89c408c76fcc8939
1a26ead1787a5eb7f4de1e641b1b3271929e51589bef520dcddf31624945f5b7
e97242184de60aa7fbc5c675328bf268333f5818f03a8f33c3f528e71cf0ecbc
caa21c0d259450aa9c8988ea78ebb400d143f2e601c6a84843880255af5d410c
b0879d1952f3bc7b2e4d312554d21c16cecbcf02d0153dc13cae2b5f10771c99
33e3ed17277f8666b1e60eb10776880478b0086df4bac7507d024ef12a7fdd6e
05d10989a6437f36e42a4fd6c9ddc748d2a20967c3f894de4e8e056f60fe4085
7e243c2ae1f7ebd33f226bc2418fb34b85d9bbe3c07d3c739b0e5ef486694769
e9ce6ffe81f41d4210eaabcb7b7bdbe9bcd1aff788f7321c304c39c4c6021867
a1bf1de66a91a0bf12d8af31b965d6339f913f0b4487959c2cceba69a9ded6d4
ec74c03e2eb6d35109978a8b08fceb43ae018c05cdd27b2140c48fc9e71a157c
d2fc18a2a0eb4e366cfcfdfece746ee377e357fb3a7a7659e5c878f187755885
9202a05594c957520628ecf5ac24ab6ed3cdd891680240dded3184a5fcdc89f7
aa09396ed968cef0afc750bcc07fc66400b4966a6b4717ca9ab2fcb873caa916
6ac8e583fc45cc3a3b9f4083112893aa8d3c7af2c69bd7e18adc13a14190fbdc
0f55534155da6010b508a8554417a8887b0ada1511039a71fb1e76e5bde3d456
931e19b81936d05c7f60a82d706422516478785ee7c635c8a2b4d2036d0e1299
2898e2a185fcb2452414e96569b4dd87b76a8624c677b9473a4f465ab2ab7bb8
fbbb31184304a83b735869809e1cf435ebaca5db2c5ba261ce82a493cd1848a2
cbedeb2926cfd0e227e2c6df7f5beb78012ddb6a10b1751c0cb0388eff961ec9
d9cf82349a223f9ca2b6069a731f433dca82552ce0caeb08252a6d7d74f3f11a
e0f226e76231cc2fca185297c19714d777051945ba757989a6d70144e13d600e
e352dde5239703e0cdea03c64443649e27d5a5ef258a189fced05d0a2bb6b8ed
150cb70c7262b310d5153eb3ab1f59ace93c3c49ca60a05fc2457e4b4983dd7b
f596994b4365d5dc02191e7d3a7eb19610fdbb2936ca3e870ee046dc2acd317f
807fd2ef8f29792f82c92dd2bae6aa9ecc3cf2498320446e0e6964df1903718e
6cf68f84b60e107f4d5bc749db9480e606582468ebeec2303e3890ed663efcb3
c0dce321bdd0e7191c5d937ac24098df3f1efe6afd00eb789d36ed64abf060b0
a0d8cd384618cd4ba28ccb00afbada5e41a1573319c9e45f7123f8cd52e5176f
16c7e1326b121a739e565145f330b0122f775e317443b24ef62d68b9d7668071
e0a1994175c534156d9fc8aa7f07ab12f417ebd4c294f98dffed8f3d3a6edfb8
96cd4af376173ace514bbcd994e82dd33ff48d8f1ab595b06d8661bd87fd0c0a
458cb4fc44ee96faf86bdccd4d5f64ada190c0239183e9722dc308d2c4555c7c
826fe5d2d6ee8370e489dbb03dc3298b3e21d9b2b5adcc426b2fde9592bdacaa
cb4b7a816378d601a57b02e930c184fb9401f6227fe78b5d523e60620fe109c7
c58e46193f6e3b62bc413dbb28cfbee35de81b1e3c3933debcb5b67deb75db69
33b4f495d494a2109644903be4ebb14bce5dabf78e7acb84c8f61f8d113fc2cf
7fe685cef6ecd2126ebd4acb2b11a84c595afc14bb05d9af9a9624e62afbed7e
aaa797b09d078c9360af742c3dcbae0d37169446372613cdd8d73801e4367285
fe17589cbdef7ac70821d492ed3a295d63bc174726f51f71d573539e3499c241
1c8a8b2ba9375975ab32ddc3b69acd11da32d0f56435c24ab229512c1db99f4a
33b2ae920347660e759845d98755e4378d5b399fc45fd1f539b49299b200ef78
ca6adb70b7f43813d6b318d4e08184e37d24c6be4b802c2b5120c2a94c8e6487
c9f80ae03c2441e3b3a970186ac38146c99a7c8c08ad0f886c9e0c6be97698f7
3d617668ba49b70da574018e0b97c199f3a7eeeafbee9f3f5aed9f737bf3aee7
28f43569f6e376303abc10174dcb6c8105a8cc9baa7fc63c025f3500ce378415
ab27891df0b13ab53da468cba848dec9304b0defb010ec8446f55211a31a0b4f
9c98f8cfddda38d4a9e7baab3bb56aed564c10dc60b95b505d1361fd1cabc1c5
8a6e70301cf749ffcd32d5dc379f51d452971123ab7015330c3d5f7d8cae68f4
a7be735cc9c262da80245b4f421d8ccb6a9988978c310607bb93a05cc3abc9bf
7139bf81857238cf1d885122bb9608573c76907ccdeb2b332a271d7b05ab4f84
3741d4d9140b123a5dea0f896ee2ba8e3e5723906ca12417b526b1a0afa8f69e
fa6884d379e09fdd75fa256e3c8a693815fd3676a34044f40b68fddad8b19268
545ec0c4019a942ef53adea6cf49a5a301626821931e6200ee55e6e4021dd667
f9f4f3b75b3b62f21d9a73de3867c3c75f732f6437e847c5c37ed385423d9b84
ec4680a60509c33926f04ed31c13a223493ea1781bc12726b0d7aca5c6a8a925
998a5ebc2f61b0306a91e1dbfbe8b9de6be5250006ad5d8c8ab830f86e7b1768
31b01dea77950a4489bfbead41d8c29eb498a2f2061c341f3a7fb422410d6765
fac77975085359a9aa9d7cfc48e97eb023e563efa5e2b518dbbd5f8dbcbc9f26
b64729444b85017c9a7837f0a53e08bcad0e79a5b4b955a5fc4118a546f5a39f
89ece83edfd69102bbb61ead5ec183f6340bd6184cf8d39aa2d3e3855558cbd5
0f93fdc7b6d0721e04e1c2a9dbefcdbabfbbac4c8240b07e4a19845e39934b87
02341071ce33f8197d8cc71235cd089fbb7f7ac04807a943735938f970a2c054
1641c4ee5f8bb3de42aaff7d9d605b0454fc63e3056efa5b67d6902c819ad2a4
4e646450eeaee8425d1ea7e9f343ea735898863795fe5a63456e8bb3eaeda3c3
48b3af86f04736057bc8b1ac5b404cea25ac020dcbcbb198c0c7b26e8112db79
d3e5380daa61733c3d72141e2390fb9367bbbaa557dc1f4209cba535f9b1effd
792c3c8f07c39c81cc05dbb3b416c8d134b6171c0eb000f83ffe14e10e0b8384
0eaa242213216bd86fcdd14768e1d5960c9de9e8f13dfae1e672a34fa925d46d
0e4af6ea4eb35884fa13052218432b9231665ff42feb2eafdcc69f91cbe490a0
b055ed3b631a223ecfb73e9af77dab6315c5e23b1b3594cb310e53bcbb556d2c
b18d56c2a8075a63c4ba07044a7c264198fbac358d4890b849c1349bc94de164
196161e857143d258d980ffbefaf6f996f5338a8424b9fe280f492b8bb2894a0
c69f907965dff37afcdf3aa3c1e177f280089c97beccf84172ca83fb8167bc99
3f7a680ae3a452303c3d9ac6506c49559aefe920c521cb30e8adf4c41afd3618
964328d6b7c08d6b64b0e252bd21526f423198d15a2ed5a5be89926b66f41db8
aabf30854d58c12305c2bf54b9638b96fffa9f54a605bc81399ac32267e11ac8
311dcc3412d403048a68cedca75a64e3e3b72c2cf224da37a862c604bc8e8942
861c4dc42dbbc08efc21ca8c7e532ef2a6000e5c49cd5b15d6707bfec353d81a
d83aa8ddc5558152b0ba91f300b66eca800178e55cfb2693a3262ac0a2e60469
663da2405817acb9cbd5ece35a90dfceba3cc6b71c87a924fdceeb14041aa7c8
f633b0f9dcf636639496953c1ab20fd6d43cfa127afa170be91b843e642ecc55
f7d7bfb16cb9c2f279cc941457d6076fbdc6b6b4d02096d2c2ed3fa599a04a56
de6c17f3b202f26f4c25e3adc97f2aa68ff093fb50277e3cbb8ac41777ee6e70
55550bc097c9b943b02fa26825f793a3ac51b18ad4bd31674d77f25f9c277bf5
1811bcd616da35b51a26ec2f38e1c49fae82325df324981ce7de165acf2ec5a3
65ab9f127e7981680b735b478b196713db9761d561d46174d31df1b6111ba58e
bef6be5941774b8cf011e5861ea4a87496bab453fe1b0f1360cc55b58a52fa08
ec3c752e0d3ac2ff4285f24d86e13f80f306efaaa43c09e9f1acc8c2a5dd99d7
4927dd271364b54f8564e6d48e00cd92f4d3e295468d805d340ef737311d7204
64d00b7d3c5586d01d1b94b710651dbc36527b8d1dfdd9c6b7edfa11be9b003f
5e4c28fae7c5bd1a291d495045f847142529873a481ed81272a4764d206422d9
68bffdf9b20304f4dec42f3ded9eb446de629a3669eb38ff29ac8f6139388559
5c46793e4deee9319a50d7e34116bf7660f2c843fae1e106927cf65976ea4d5b
709550682a838d4fc6faf6aa010916150de242d52bb97729f243547bade39afc
3683964481b782e07e7fd8daf913c8f85f7aa85f23695a897ac842392d55bd7a
e33fdaca31ac0d603dd19ed6d0c84dbe5da05bab7578d5ec058af8afd31c7b46
0fea05976c7ddac794063833e590b0d380a37dad7fb9aa01e96c5bcfd809ff07
d72fdeaf7280d8ed3b3b51c25d9e20c1c0e78b88bf3a4f6a1c58dffdb2bfbe3c
10233d78057b9301b24b8f5da1a1667f0a2e1e3e139a699f4f972580a4853eb3
4ea855d1e39d4e95cc07d187d76c1522195a68b6dea0302a72fa9d5df210eb90
d2b53464bd7e132fb5d21c3f315f2754d5d7a094fa0bc8cf9be7703ede02d812
978e61e2902428450e2e9e84230b9a0b3a4bee4fdb47fb01e77d6118fddcc4c4
7d177988a04ec214eae9377032dd5399527a64750670381aa985730bb747abc0
049dc29faf19661a4333f54c0c08a64163326325f30d757a3ee91ce7fa51882f
1dcc8d72b770672ed78587859ed8515a1c5298f10687d37e99e2fd5a8c7cc638
128e4274e82978f3ad173e5b31fbc3055c8588beae9af465c3a7046e8b8b454b
ea8f25cb48fd35128a9b38ed27d32b71dac5c67909b277e956e42e37fdc1fa4a
7941d705af192cbd50e29e258b4172cba1f217ad09d266ec5a193c79ccd4a098
d835aaf7a694e5141ab2309f9279f84d940e065468fd132bbc92852460dc5ec4
68b945c03aee44879dbbc5f480f43723f5da8314351b3737e104f50354390e10
d52339e08f4152b8a55d231a2b71116ca6baa47e2de0de9c1c4f9472c45b7e82
8d3422b6fef0bc90228e254dfe6120115b248c79deb8f0f0f8044532d58e4ef7
0ec1d99e2f41bc25fe5ac33f0bcf3e31bdcf7d11055cfe3503bf6a159d285124
8015b6b0dd15c731888c0a89d4776ce1339c27ae0f2b2f463dbc4b2f60679657
6e8cca51669d913c8cefb2e452371787e58bcd930fefd06143b812a3f7076c63
65dc28ac261179e06c4d6597694a16fa611c578402e409de317b8334948fca7b
633fe4e0cbd1f222bfb06f9f50b322074e366fc01412453b799bbb32296ed821
69ddb1d6bec62d0cd1f555e7e0e376e557ae9a9927971a0282638846274bacf1
5297041775e2fbb178a2462fc44854d846e6bad5fb28cb2d7ee84553f4ba4c6a
ac29a2ad5242d418044032ba63dff746951b634d47b5e69fe18c14a957734387
dda1cf3430b89cb43f574b329e0966377720650484ffe061fe031b34ff3bfca6
d14dde22094200f48abcc70d35a3cd6a7f556e8f7a3a7114b88228326b8f57fc
eff1e593f69023179e8a94240ad8e26087dc1b4404719d58c571c23cef4654af
d3fe8a23514b7babf982be869e256331341626656115dfed1aacc19c7940a30e
3d9806d810549b0ed90c55de341a947853c713407b24dd33b93b5e18d389fc3a
fce92dabcd534b252540a224eced4d5148d7d6fd3f6ae5b501d6df7195a55297
fa2e8447e82e73543fba46c19f0a09f36da618443a17775a703f3f9b457f6cd6
219203fb2c3b5ba8bb0da8618a576b56a147e00f91e9ae080a4f957327ea74ca
55f8373154e085be08814ed864399ded5c51da5f9673d3f613b8f7d882587ddc
05724ac4b30629886b3d24c43f8dcdea4b0dd6240e76279f602835e4bafc99a5
034d805c30bf0cae88be0977425e748585278d59b66dcc9fb0c6862961b127fe
aefeced1e1b5801cdfa9570d476602ca526badb77cc635ab792e0c1a8069f942
9a5998f2989a49d270ba9361a323e182aad3f3b526adf48c2b0d420fc3690278
17bffc1aa4e7d11d3ed52fd73917da3697c3dc41f1851617e86f3887dc8bed0f
0513ee13b80c677ea8b02c96dbc8d611d319955dd6c377c4c0df358de6655597
cdf0e2fa4afa2c0a4cedbd0d40db5533fde3fa520e0f70fd66b8815277917186
d74b25f522893d81f33bf15681cbc4d4906785e59c2bcaa1fac5987057743e20
75f6c54b54be1979fd9e95e4b3816be402374b2d5f1152a19a42d57a70ed6731
4778043acd7b1624e4f0e1b30c41c5da87796c5a961da8e1235e4a6aa1afbe53
23caf706aaa89de585253ab5050c3edbf0b80fe0ccdba7620fe2d87e7360ff67
a8876ab12cb67799315a4e98a33fe17ca086421fe9c07d992805defc03e61d1f
b44430d0610b0e2ee426eabb4e6a105ba87d246a5b1d3f05d75b3ea48d7f3309
f094b18863eb54127860551b2ffe7578ca1389d93a96cdc0e31e27e8a45b2848
c7df84f87f5c67ef6e325c6284f94058f19eeaded38cae5db452dd2d1d4b24bd
f8240a5d6cd6fee6fd081aaa89d3a71b8693facda364b738948f8a7ad499ceeb
e40f16161a6a1504728d06dd960e4aa68c747e18d997c6ef40afa864a53fc7db
7becde806f1c180400ac221fb13659b603652d5354e707ccda3153002404d7c0
5ff2edd9903c8807ff64dbfb1275d074f8749477c3c7fd91fed5c61a5b18b19b
056c7244297fba3c7a2b139d792cdcc35f5f8daea38e45dd7a1d86aa3799d54a
f0cd54fca3742c06cb5f43d93ad9671e8c5b6ff5f4b4e3887c5594db9b8c7815
0da5fd667fb7903bed9336e014b064e32c20ecf2b0c3c90ca73e2c54dc565de1
dcc3911ff967c285e5be6a95498ff44c7d32a37cbf63bc165326c7e4fd6800b0
5e371c0c3f0c1107b8ea5fb5cdfdd9e5dc1531d64e068223ada35213238e64fe
a224292a451540419eca229928fb37d0cde555b904dbeb5fb0fbc3f523d1801b
90f59e788e31c32bd5bd380562d9c190ec2632722a0f69c58ae6ed91ba1f5f0b
d1acd39e402b6781668e87b5a393cdb8148cf0ee80d982787e70a09c61bdcee7
7a2d9c5428b032c6b570f513ec8f8b6b4c1e55e09c5bc7f41b91b4bcba83a264
3c8b7b4b2b62d3d668c16c10d491ce166d1ffa5922902076ca615f1f024ccc4a
13e0ed3c0ebb97f997564f25f766d0533da77508d5447a9e9c193539b1e50adb
03aada48effe6c552c6dc90e0cfedcd09a77c640ac0d19d222cff416de70ef6d
ab7164aab7c11cfde8ebbbe29a84ea66fbb4ebd5f2aa0cd05c7a88adfb5ed15e
61ffd5c712840b87be5976d53457945f1df66e92fbf853c36b5fd214e34f814d
cc6c2c4c70e34b388e18e2c8ded1df6df61b75f490beb83cebdf6a28ac2ff2e1
8ff32dc23877ea7ec2a6d01d216d01edd897c51ff6e474748b6b72ef2364fff9
1f9a35c3bd7828ebcc51f9bb283db1b21596b2dd73916d50e2ab5084ea81e53d
a4219cca70f5b5b25c3c91f6cfe4519f1e0feb37efe7943a6c53328696e778e2
beb22de09a096dac1dabcc1adadfea966ec74bb42a836d234130df874f309413
2d2f5ab222f298aad091604a6f60c2ab84337048ac8d7fb8940344a12b769b6b
bd03ae5a478b575d5403fcb1840b807f121b3a90c99155f82c08e71662a4bc13
56d71d4d94b83f4b0e298774f04bbf705d1fb09515e013ffbb55df0b57214902
87dbd63b07988665ea9db8378be72aefbbbddd14d2ab4c9b9dca87d127e02763
b07a5160437e06271b164fef7a48953e581b0517ea12dce363076c4244b7d120
de6786563acd32cbd0c7108c087d65128bc597e52e73982f80a42df998fa0589
5b337f4fc8a90a16bdc50738f7a584f54cae4cc1482b6ce9408c89a7077214b4
49348ca760aba18ca1e26aa139d7867fd8219318a779ca2d745c06a0d95fedac
4cf3219b1a39a0ea2f0995450a95846b5a159717208502936b03792266ec36c0
8a4c3d8e4d2012ad9cb759c94db9b6d62b70af1739857950650362232841bcbd
625cdbdc3a0a1a66eca1a0f73d6cb1442b2f20a508db470dc94092b48f77a444
61de2c51ce762b1353cb0d1805a88266642ac08152d039aeadaa2644fc1f0c44
a20e5d43fea9f20d359f79c647086ee062820fd01d501002721e6c4133ec21f0
4482e63a6b985e5eb6df3f4ff0c01126f115b34d9608569eae7a1f9aaa70bca5
e105dbb1a7348399c3ed487ada59078b2a46fc611ca0cb08b5fac82ec01d0eac
95d28f37ca80ebb398a3017b299ee0b559bd0e9ee24f7623b981b1221fad7e69
e63f61ba24b6d83287130da2f9e3df988f84244d1427bafcb60d77c6a715f724
8101bfc62596cccfa48481e37a6d65fb9ebcd45e9c8c9bfbddc8a85413fff5c3
0799cbec47a04be13f7bc733239b1d3b89e86448d99a997f729edaac36f6478f
14b46769dd5ea5a973add5db3622b8a200fef7bef74c8f9ede42730d9fcf0a76
548eb9daadfcae922e364cf2465cc2480c1e8808fbef3257c42122dd63db3d1b
19bc0ef0e5fc6233630b623164e9ff91f16b1f7f19d6caf82d01f08d75c73e2e
8eeebab49204ab3228e7aefcacc81ffdfc520b509240efe5a2aac8b9d1edf847
955eb77c6fdbaf558ddb93081e3e979c9693fac349b0b37fbb351d1edc5cabd2
e207aaa1564c09937898ea258b8223d788e996cacbba8377d8391dd94269eead
7b75c5381d8b64107e2e7d3e32253e7ee559d8ea03cd663fa252c7abed427858
98365b2e0502b072617073dd590b737051962702f1d30e52bcc4079c29f8f617
bd8f003db70775a2717342c4ecaa11d35bd9cf10ed56a13763d8395614e04f76
7ddcb59edd22e20409150005c8c836aae9ff6c5c372c4cb140c371992916b250
ad57b51934fabfbc4fbe5124b90a104b14a9566647d7fea7feb767e504ee042b
ebc31406c504aafa331e2651d35b3c3cfb7f7bf051e57b96e212149181d0f6fe
79285982262d007f6413e24613e82d1a5b00b3bd877dd02f0939669f62264624
3f1c73c3475b22bfc3ad2b05e787078d8533ceb4c539cfd82aff49f3e4721be9
a5fb4e43129c23fc386ca33ff82398688f6f1b4a60632a6873890bc69171f5f0
51f8e55226352c27d435bc583132d28beb2f9744ba467f427762ab4adac27542
4264573d1cb677a87022b1b36c3b14b8b136ae57b90eacae770f7ef67cb71ae9
e8368517f62a8abc46b283cb6c676bcd23c8590a02487b723d4193e9425e44cf
28a91ecdf5b70f6b2b46363ce632e50e026af61c14b58a67bd1c4089445248c1
74cb4b602a43bf85b3e676994495dc3b2d91439ca16481c0d3925aa94f9f8e85
be06b40fe2e5f8da33f7c6d88b33a8b55addc0dd3c4f606288b6f42848a2bca0
0999ebf43ede43cf418f92402c18f81848211575f833afbfcdd06600bf62abf6
a86966c0d2a3ac3db1ee24621eec9a2b94d74568e517a06d6156257756193218
2e248d0e63ac788bd582578f20c65904604dbafb088517f7b0b47e476df68bae
8522fa8a7b77d4bbaba86588a1f90515dfa12576f365fbe20e0da3cf52a6b1ef
d5867be3b21b01091228e5f9cfecf359540049f2959bc08813502b34b408bf40
3321efc9be6506d9a61f9af81e56cfa8ca4f4c9bca67d620f6f30ac7e963196e
caad9d365d9e40466cd29b658ea87b39d8e1cdd54433b6e98a526fb3f87c5982
ee9841d481e6587fe8b427b129835a5b64d92c5a2c4148df3a1eaec0155db38f
6e177d18f27733cdec7a32a688aae3fae534f356163ba2048bfbb3a6665d386c
38c9c91d5a5f7ccc7de6e699c1205e08b4d268ffabc6256c3ee4028a4cf1d93d
33219d1e34d4a7872687f60d979ac267f9253d771517c120900de0b3972f2262
c45eca2b56b187c031420aa5728db7b444e372ea9058d4295d2b959ee9ac2d22
908e313bcca934346ed577e6f0374c1d5204702fcd90db9192fc73cabfe2dc5b
939c9d6b3644fd515b031181da93aa24a12ad6023a9f1593f6226bae177ce2ae
aa95898acdebf36313865d8407e4c6b39d29e459e56f7666187f3ec87f6b729c
d1e20bbd94991bd736836e63a51e2629bdc827eba59568b638fffb85f0e724a2
970b98513f3f1ff77dac9e9322ba4ba56622dbed15f5fc178fcce2be2ab236c3
722cada31f09f61aada403291c6453660280c50aa6ee0a3e8e8f254ed620ad01
8176a113d12032b8e3c0ad7088b8b45b518f0d42a21d66bcd557211a3fbba8c3
6c90477e7ddc4fd6eafcd4198748e1c868676fdf742ee7e945d91338db57a3e3
0f61b49a5ccd01d2f0796488a295425ce91e3b5c08bc06635dd0798469294d44
3a9ace640b06d4665d02ae85732b817094fad04cbc1f9c021b07d80d4542251d
cbabd6b666bd693b4785ba03304098a8b67b287c0e02cf3cbab6b8a43ccf4276
252d84006cdd58a514ccc8a0c0455dcfa19d3095558a36ea806064c3ae0d1b2e
15db718fa9afcc920c1559d3683fe21f6f680939ed97b3dae99c4ddb367acf59
8eb98bda890d8e957907c1ff2fbb4cdf097403168ea7093eb4c331f12bc31658
d8e583364e15526eed8888adbcd8d037888a98aff0e29536d93e599a1bf8f982
c681d67826bbce60e67f9333a99b1a7f37b05787abfd5c7c618791248a44ae26
8b57de14f6e2af7718c682fae4586a2e157af071db0305bb3afd9bf3dffb1c00
4f09541602a311051a7401b3394054b37bc44695843b70ed05bcba61f1750485
06570497a300b772461de0dd39839010a00443c35ecd292f68725ff782c48ce3
03474b39d1b0aa9d3ceae4988150e8adfa2504a2e86636ad12288173e28cf7fc
03c1b0203e8a6d5fe70c6a6d57417abfbf60f41f69f10105066975ec114913fb
1f2276e95bd53c277cfe09012374b286e5795d694aca0d48adab6c2ee3024858
d20d901496917dd05e0a9476557b4f7498512ceb82d2ca3bfe5b3f1d4f32a555
3f1871d6140c23110e84468baad32516fb98379a4830bfdfe2cc45dbbab20da1
dcfa8c46dde14ea5a0665fbad29ba128006fa506a19942ad50b59b09a531a61c
94aca00c6855b40a816d751c909ab3b36a4e9848a57f808bfdeaf3e5da9db421
612197519552fe08d9a20961b46ec1a336e7f7dbe84a4a08d2d34737c90475ef
1d3c59b9f687c4fa728a7b206572771a576a1513ecf9f22696fa7125aacfffa9
147a0bd57c117c087423bc001adc37b0ce33006510c4f4f50c64bf75734eccc3
df48e3aa7e2b4d99d7b57c1374a75b3ff6ed05015413051d9e70f9cb8f2c4d47
7733f92962d3c43805e1ef65e5516f4fae343001fc1b2f4331702309d61939f5
783280b15f6308c7771da0ebb3816b5e0a5aeab54c46af48ee11e7d14fce8597
4bd2f627633c8fca2f08953c8973fcbaebced0dee55851a0d83c607b12a73e94
09d7e8d448d78d68b1f83d7d091bdd3b190021200e6995dcf4189735f19dc0b6
f7f9903ad644cde9ce635cc9b233272b52a926121eedf9a22eb54dba3991ef2e
020c5ad37356914c10957409792f61158f6f626618d440dbcfcb0a015d381e3f
6e15fc0564d131c3b1a2b6dfdc7613ae64f7d2ecb36456ef16b07e97720abcf8
e62a5337d6d1bad2b432e650738501a9f61c39a1c0b6bdd72b79fb56173c23a9
3c40d79db5e443f6e867ce0886b6ba1991d28652ab330c8ddddf6075d5d280b5
5f2ad8558052252dc1df7497d4dc1f92a4361b4384cb98bd0045d9616671df85
746fa0da9da150c87c75e18c2655548f8e822f6012a95932c4a2ef94f88078b8
04b046d3d17b5622e7f8ec1f1294f05ed283ba79417d3ba0b9d2b62a81be94e4
ca5f314aff08e4f1c621f3f147fd863723894c0f76213c33628f3b4e7dd938a6
f57c3142154f9f32ce19969956620623c76f891b810e0c7fb2541c9b290832a2
84dd2c2209c31242cd8c4d2add105e3fbcf99ed68b0d46f17db99ca1fe5c5524
7e15b8eab65613c7d674632ace0ae8769d24881f804175a8d6eee4e3a6c32bf5
1b866eb10c1c6f567a80f7f093c5edfcd0f8d315f28aeb2d86d7bac90b65b74b
7c343b1c76d98af75b7a2cb71cb613ea48e5b51463bd5bb62b291002809f61fb
7322ac2b7eedbf6a15f98a6f21d72c2bfa0d4328346d5b22e4a19ba3077b41b0
ea8d147026ab3ea241cd0f9da780ee4212c71be4e1dbcf81074551410412a533
044b6ae05c2a06294c41fa7052806aafa1fb1ccf02424569328f3205ccc6bdba
3dbf5a324f04c5693077c84bf27bd4ade4d1e33565b8e3190bd9ace441594aae
526c2dd054b6f32168a6c0746f1550202afcf1c91f1acc545e1fc92ed0e6971c
48139109786c1fa6cb0d1e879f6066caded66e251172c52dc53d44edf43dee45
720b2af02c502632baf47241b270c6405428b2aaf60613d7253ca904a57e3e66
f6cec3e08951767a27aafb954a558a0c2c9900484148f5e4175e8cf0396c24d4
0274f896b04625863c4343fd6e6d31f3cd88a412bc9a659b792db9a18a21ebaa
8a2751dbd4f52ab19ff067a5235baef49c57b9ca241e111894319913c570aa56
208af8bac8494ccfd0a05804022a827a93dd60c367c9e1888a47a2471651acb9
28859ad7f374d591affaf18cac7f66cdcf0659360a5aee75a037301e7dd1dafe
6d5d86712066d05e40f96abc3aa520ede6e9646db45ae8b27be97c7e87d00672
c15f471931895865c23da06ac4768aeda06ab898c652d17abcc090b2e5c0f4bd
4c4543155aaca7c5a85c02246ee78aa04e2a76596684f8c9016651c3c7a2a807
89ea8650567fc3c35faa4ae648176b3ca0a00fde771ed03a3f15b76e1ad5978e
ce90df3add9f5bf847387642e7eebc5c6ef569624f1e5eb6abcf99c87cb92b62
1d4d9b2cc467d839fd9183d2eeedf5ebb234533bd76dc7a41a5f5d5f094f367e
5ae370a7ccd76b35f0228dc17619515ba3b7ef6decec171897e9dd27860151a6
bd901fa3138ec2e5c9fd1e2da618a60c417a004f52293953d9ea00164c1f9581
14dd9c243110a0bcdf4d0c011712b22272a00e7a15fdfcff1838aefd2f3544a5
4db27dd2ae0247f9f0e38b4631a3c7cc13aeaf497b885eee193e4c9931b49ab7
c2f57b7c7f10a6e9f6aa3a6e1666a68a334f6475325e70d945e4e3c8955dea60
313a597eef2e1dbefa0336795ebf5e5e292d9c6cb815417c32ab8dff6be591bd
a702a2266e58863c9d9d183380c3a21bc22477bd470fe79093087a2d9e323f6d
a4f5b42cd6750d012944547ebf0c6beafb3e3cd208a71e744af9a0b2c04a5479
b5f3a63c09bd77bfc9e25ed8a5ae08cdf5a80c08f70838212d7ce491275000e1
197429dbecf17967a008ca3eaae069e66908676ff1d01c7b2ffd11978df0942a
dbce4f50851016adabf3727778986eb20b5c3c601069c5a114f6f63c891f74e7
c89c441fa5a3896299aa3a7e1653de0ab50b7b6bacde4842fcec7104439885e5
f6627d7e5eeb4c87b3c490e5d57c49ba281cdfb9e1cf24056a5b66a54b38eae3
860acf3b4c55dd8c27639a3f7ac946660c17aca076448324a8bbdd230b9f19ab
5a498fb7917fd611c4b5b737a8e1fcbfade868e9cf2f18db9eba08e1a9813b8e
4da133547c56c379ddf96c26252044fdab4bbb41ff36ff41796e8b676c3bb03c
cf7e5d8fb74693e63e4c5d5eb4d34e67f269bcc5e2f41ddc15144dac78822ec4
83454f881ba88f1cae293d9201ed2cb1db3f63814104011f4afa56a166c81120
1d7058a8960f5b7f9e6cb831d2d6f81f27e7c09c4bd8cbd87607c8d35ea78bcb
7d74b876f7824a7f8d306f7bccc305c2a2b2c055fb1f3fbfc318d04c5c1d382a
54e4215e76466f9b83bf9c0aaabba66e1b30696fae2516929774e6160a6dcfc3
92d33968d53cd4bcdcf4bbcabc98933863a90d7546267da87c741f74ff7b7c8a
a91785341dee4abdf2f1559e827c54b2160c455f7539630530c6f55856e8cd02
18051cee705fe7fa8af2fb36f99fdddd58006985b995321d0d8947d4bcdfc1e4
cd8ac934060c07a0a9b0ab7034ac5c4de84000c317b5610033090cf8bd6bf40b
b831905da89516df00d272d9626fc9ad675a1fc5f5f3ff0d8bf33c85c101fab2
3dbdc2ad596db36e212f56c424025ca884fddbe189d11d9e14cc884745c2fc6c
828f4f78a9f9cff56f7d28e2e36ec3e4efab1296920d33ed66c7e98dc572bcd5
243725c9d00ebbc15f5757ff8c7d94cea9d60eb00e9872e61c7d9acaf6d5278c
32be4b899a09da0c40dcb814bfe4c545aa57e6f1f7382728998d02229a626fbf
1eb046f88dd889c47b4f3d389f30cf027fcd55b09b23b5bd5c1466707cf0ad85
81205d67a5f013b376225b0933f8c72503ac0115edec3bd36f0e9e0b91f8f4e2
9456280f24105bf136f2eb878a7528d298bc4c00762851f4e6db9bc4543470bc
13bc2d670527d4437b27f80da201ba33963179107f758b998e3955ae08b6f84a
d8ec577b2916455e3609c9cf2d4cbb362baa45af2476877a0019e4c6a83a01d1
b6d1e9f97b24f4724eb5585e282238ad990f362cf20a1e8b090095abbbaf04b1
5f8653fc2d499f8dc889f974c2bdda3a6888094ea04e0615ab632f6466755bac
1904bcbc1480ee9843c45182461e0bcd7cacac543207ecb2045f6be40c858b16
c4910ce10c4e19f7e6b4916960c19b7c35858a317420473b7489d5def59b3ef1
fbf312ec92fa0d168002a911a5c0c0fc391946564dd1bf9e0b8754b787450631
79c5a3da80bb063f2ab7f9818d7c84a9f5110689a6a6a990a7958c6c3e99c526
d2b81caef4a3a7cd34adb3eee0d36ae910120dc61da54816d7f9a5f5cfbfcc1b
7ce5323790b1d91c37f9aeb794f70ec1469752530d89d4868c8589fecfefd3f1
5bead8d744dde280a894b97adc1b5fad3afd46ef56c49aaec81952e34e10fb80
d3ebec28165542dc7c5a36695a5e8ffecdefd1c481bb2e47ba39e897e8d93d4c
75d52e4023f1d91d8aa42ebaadaeb3ffc0fc4c9185fd08d517846d9ced2ff3f4
4e1a2307a57bba46b12491770d948a6791c0d05f56f0fecb3085226750d58f6d
64cf314eec05368e06052cd0e6b70ad17664289411244b7d866e3c4b5826acc4
c1ee8dcc0fd22b36c3b4897e83fec6c987005e63c440566ac03a67b4ebbe9db8
4ec3f269b0e9b4a92d19219d7e7f6def5deafedcacd4a181034bd338b8b36d80
050f3b55bbb5035fc92c52acb42baff91e12fad072e6d9dac66accb35afc56b3
18ce249d828e52b734b787706489bb7f47baa5382788553526d642f90dd9244a
13530a6988c01c1d70cbd33cd9a1275fa6fd2b21031eb3dc39110cde4e16a7e7
195646d246ae8c1668893c303bc559867ef67392119ed527958ed9b1db4f56a9
598905f724a22b31b11c7d2f20c41dc07d8d1c6213d49ed9bbbcbcb3a5d83e24
84015d7e3d8c7cea78d79fc52a4c97f9d4f3ec3a16c49d78611e8a7cf7893e90
f93993b6057dcddbc8fcd8e99f58266af11ee7e27d42810a23dbf32fcd1c7667
6b90148ced1986c403a5e091a629228171902fb2279bbe20163836e4050de5af
ce5bc3efebba156d3099958c86c472223e21da49a9121359cba0c11bac1fc0c6
140921153fc09ee52fc7246c2b4d2a6477fc232cb70893f51c0c32528c2341f9
23a6ab7882bf2d2adaba5d0a8f43164f2d5c2819f9e4c33aceed611b8569eece
d2d80b4369686dec095cebf50c7eb560b849b847362a73128ab13d2cc51e8d47
accb390fff7fa39384184766b22f56112eda8d77164ffb46421176de995dd685
7e007464cde3b91d09ce869982828d18e733b763c04f1605bde7062d5d10f2fa
f7d092e479998159a0a3ab9a0097d55b6813c97eab163f3a11814d4740887f8d
672ea611e2c8ddaafc0d28affce3ca00ef1739d36140cd326d5a7bd7ec0a95d6
a072ed74d7be25ced22c6b8c48b657cf5d0c1e3ce5b0747e1cfe398737392797
bb119a873e67f85f62ceb3519b6a462da943144fef94f693844b425e49d04491
cb8a31b0b554cc72a16a869f9710865dc0e6536af7769d2284a95d4f82e78b6c
8bb9e246a97b1264f429b0ace555299122aaad02c45309de8741e984c67ddcb3
f6a764d1ef2fc88d0b25bc45b370737417f4932585ef4016b69300cf01aee67f
ed48596865390bfc2002cf74d84d745b82be4247fc0b26e7f099a0d3d85eeb7e
a8b5fd1bcf6551d1cbb5347434d65738396258ee62eb5ec6b86b935947274a59
63731499339a3a3e397924f161731bb04be07a425d0e2bfc1f26d3c0d4ed767e
8a230b8b0ef83873029890b415696c5ab15312d675687e182721924c58cf42da
757d550e71b667ae8dfa81136db4f5483774cb121a8692ef344c7a0ca7aa6bec
6d3279177c87863c81e811c62234b0f317afa43a13e75bcfe4c97d08edd24469
3865e3ecfe2dee815d25b002683aa4c1ec50b8f8cc4d49b17117cc87fe532c8f
1154576d339e95e83c961ee124eafe030b8f7949ee68a6cf73a41e9ae1d00aab
35de2bf6ea7026e08fa84aabf6551e6c077452fe3e70503901125aa18465264f
718695853104eb7da2285226a04e1bd2824dd64cb84a3af1eb574179bfbeb606
b0710cd3ae0b927686127556bd278fb06fc2a35ea245454557edf8d7e55eeb09
48052e9bf0294e6d1742b1bbf20f9b89a830930db0c4a28754e4efd923cc381a
a0304706af5ba6cf15403b9bb9773623804e1eced4dbdf109be3ae202f6fee5c
6afe5054c8915f06ac301b6a098bf7bc497059cf288a598c8a93b7bb647fd13d
890c953815668ac1932f95941992c4e3d28712afa4719ccf44cebe8959732ce7
723cf8cd89f175d2b21b7098d9b4f7bd5db88e3a47ecef1e391c3ffff6613b5a
7d82aa23f377445cebf8db8dad626cca239c38fffe29b6c94fc36cf3e9952727
182acbbfbad9b7a60f913cae9062288d89106f9983b8f57c7330c824e7880814
d3cd5fb6efd3040730d7a1ea1d26fe9107df4023d13c8987da64614af6ae95ad
f80c2a6fa3c3ec6900956dad1d1dfccd1c7a524d39f7f3a2826d68d2a945c254
f01dc0b90c8d45488c4bb5a71487712ad98711a0e80ada8f49271f167aff1758
fe021180c5b1ff51459dfcaaf97075d43cf351fe76dc2996548a9d859206771e
d65cc01b439229f9042a0bef8ea5130fa0ae3a361ee9fbfc4f5b38deda458dc9
47cb7eb433813327bb7757a8ebd1062099b4cafcdad66624798f15cf091d8b98
7a9fa0f9adbadfbb5411d9086a17dd1c3180aa9d51801a217544f9829b375266
02fc61bc05fbb70fce26d5f4378d9352587e75e8343d150c68202acf1789378e
436d6d40bda1cf15b37a51d18f0c0485182aee19fb7906bbc53f59bb80fe34c1
e220908333d4715cfe2769a0a345eed033ae3941c19c4c28a0769178c84a35b3
8359afc3a5302bcf01cb1bc3c777c8f9fec59e09d1d40da035a2c5d9b328702e
fe5ff821fd2b6e2e0a138b2c597f468476207d63abcd577ec15cb50d074c1c81
501229bc3a39d892278ba79c3c3e4c5aafaf4c9ad0f29cdaee5e581f88ae6b0f
0b41a7e5f16cbae289792a634c0fdf0e54f2350873d49edb05b187ab9f288239
2d013ad261a7f04b45589674f4bfbd02e1f17d96ef672e3856086c8300a34515
3dcd9934d7a1f455ede4619d49172e1637ab3c9c8c121da0aca3ddefdc27225a
4a97476d9cb4256bcae52057870f02c7a7657800a34b2537d3142c734a582c03
ddb87c95abea3dd87676625655c07aa4c2767ca08c74bfff3421c87e7d0bd07c
2de938195814703c9ffeeb4657f8d69f2dd273537cfee74923b2e63f201a4eb4
25cb1f8a9f7a17e2341a374f482adae5ecf7aef29083ff27229ede4ab9d87067
92fbb3179a067d7a47b2782e1ffca0d8596220e3cfa242932bb3bdeb103fba02
487875eac18e794941fc1d2b54ddf91bf85e5163b96495d39e3c9c1c80f98348
522b31a78c9d505c393bf7a7c18d8c770a6ce30f4908a668dc0065171eb91689
41453d406c44a0793a831dd75b13ca85db8929dc2b0dab6621066337c4673caf
22be1f6689b7d5fb2d937141c8d09ab8f14ef59cf327eb96ad578d564cf6e9cf
3b2cfea5b39ea642015400f405054270879a46785ae47817ddff7c82c107b915
30ac71794d78aa48139af9761ad29088ed1341c6aa889ee1e572418761f8d7ce
b400b14cd5552dc7595dceef6c69a4bb147a4843c0b8b615b530a94a637ed229
e579c02623ffd3c3aaa8a0396cb5aee870182eaaf668216c05ea5770b42256df
7a08503c5633f53fd4f3330fce274e9f7e8ca6bb5821cec5f2dc92d10f3395b3
2f8ea1deb51d8d82db6954df94f0265f6af6b9d04d77b34d24312d84e2cbaae5
65d6bb221ac647e681ed014a48213ecfb1ecd6accd6d0f40257ba669bab619d3
543c9bb9e0eaa1aa211693d092c76f07a7f8ba1b44ff6252dd8aa18df01aa952
10af918dd8d8aa6b406ba75ec27fcae41d72b2d15233e707b5b5a6ee6a803d79
6ca11b0662ecb391fe5c669eedfdde2560e6ca4b14d23f5da4d73045dee358fb
82ae9538e462a5057dcfd70a84b947148b4ce4916b53810ea620235e0d18b3d8
6df2a6e03585f9d15fa5e038f996589fa665666ec5baaf3f150115df8060cfa5
2323485328f370a4376ce41962fb263caf1209b302e2305930d7807df002661d
d548f1bde84fa16a1aa9f2742cd88470e2b4b1e276be1f52110956de19632226
2e320b4c372343a4c0d13bb5e4b733e7a30ab60b3daa8c2fa3ca9eb1cfb472b1
3956f7b67f634ba3e845b6d57a39d815dd667b28fb1976cf33e9fb28e9b89d34
0d3444610b5ab07feb5b3a3cb3b18c7dc6169924fc9b5ae7e61381724d07c747
c60c66c4a3d019c2e6a4e4af3764f7e80147dbfe106de316663d78871f6c2cdf
2d6b8a3c3585671f4a6f73f210faf53421e49816b2ebb5f99f263e60827d34eb
72aa04862e88433343c7e32caa26fcf396c02125293dc776fa29035471b0e173
4acdde4de34dc5f5336e0d8b74c54ddcdbb53acca7bf50a3317f0f6625d8b1ed
acb592a6197a6608a16515178f5929f25012dc6ddeb418c3a9410fba1d95811c
8aae7f90b857edcd84cdff90071cdc55b23ad94c090e1e5a00f967b021cabea7
7f796f5173f1f85ea92506ee9b51df0522299772c0c93feda27fa7427cd56497
d2956f1c9e95209ed9a55ed411a9e1f871f9b381fa8e2fa4e3ce1c8b91d84a54
ca7f73105c18ad4afde0c857806a53d947e581035256615fceb9367a5b1940c1
09a959a68c3124f1f37a0ce792fd3b3fcf355d7ed949511b3db9f5e7641a560b
2da781744a9df8eaaf77e2b35d76af16d8556daa828d34973f602354a574580b
aa5b2119154d0a7d6452f59e787a36343ed2733781c4073a1358bb5bbb88098c
4de1db1fdda3908e5a14ef284a14dc2c23475b7ab2783116ea269c68b7236f87
7e8ef337cb741c241cbd79313c17953e39e7aa7dac4bb0305f253a5889210a64
94b6223bc0d4e414ade5f6d7eecd96a1215ca1e7875fbd56763192f6bb62911f
7bdb8836a5afde3c638a3955092511b67a068f97d62a3f718df5190953e9b26c
d8ce67fea5d1bf53ac77f518e6755d6de5da8cb9bf17c47b67f0af520f6e7557
1e46166c37c38b74b935c1f89899c9414c1593145f89cf8a21893f0da8b57cfa
0c0d05dee5426e714c744980cd7dabbc3989052c3dbe14a6e57c19156a89f3b7
0dbd1a8d0de532f695d5528e27b5a13262c372ba66526882b249db213f1ce1d0
b53ae1a2503c9b4704b17f1ed48e2451b68c3a294233820fd262b6f906e8a391
e07ea7813c408663e5e1a22a1bba51cae63eec5b1a084ca60f01b7809d7d40c3
20be2b62c232775f5580bd6840f12645cd134b156daadb9b664ce4c3a842a46a
4a86a8a804a8a4702abd124a333cdb7f818af91b57802e914090c86b829d6f3c
fdb717bfe64a00d5006554f06acc32f55f85f77828611b557d85d70cf9d1e9d4
be0b44bc70ac9a14292901db26cc7dc7a1d3e069bd9ebe9f60456706247a1a98
54f91037f244872e317f93db5368b916c47a8fee59a1aa387abfc661f743bc39
d79acec47e9fa2a688b1626d1b00793c3d982b049a71385c33d1c9bd76c8de5e
9448b1230565ffbc7ce0566279fdb860f550d867a14a231c7eed58f8bf32fd62
e885ba0596b3bab6b1b6c35545c10f95d64d7e77118cabb962eaa9938156173f
e35b51e0a83e5eaa548f719e397cbfc97224313375f13fd7c06d6fd692e4a76e
168876fb13f4f6fe939e59a075085a7c30f4afd35e6719b02832ff48d2fff576
03b0633cc5e1fde5f16d1e9f3c6e180f4ab9a8233431db2a26d44ba2fe1de14f
22446f5676c4d28be642987ea3549a0a880f6babab2837ba68c513cd89577099
68d58b8f27c715712c8c89f5087e1491d8e3c70ab3d405039717fde9a6977549
41845f7a5bf79496c68664e9e301417bad02878c6d3c8884ac7279a6cd195e1a
cbc25544d44ac8d9adc1cd2a2fb3f59cd5a9581ef603a450d3c288443c800d70
76676fa6fa421a05eb71f7c1362f751551490010559841297402aab8335fa9c6
fba02ab978213b227572aee5dbeaf9a816490a7fa3f72a640d1861206c89164a
0eca10d072e64aa5cbe4d96d95c110adb404c26a44d808d15b89c588a52b8e2b
d62d412d6a9ec9e22bd8210e43851e99d34f6c69e18da70487110a382e092f6f
349ad9ba667ab4b2fb9f1c9c6d84eea4cf4a7cac29a863cd5d9c80e8dbdc010e
c6c7c77035de2eb81c7bdfb60307c302812af7aa8f78ff457dc27f89a81b2f51
3652c4616a1cede17dd7eabb3a161a9d43fd5eb21b7776bfe68330ea45c335c9
cc07ad1d0988bbc98e447a66920c343d69125abf2988c5eb92137738f13033c8
2e94b8cb26142bc1c7665abcce08b0c59f985b0c3a1d670e188ad78422afbe59
1528d336b098bf31dc72ea01b33782dfb244b548f6fa498c5d1454da5a09fa64
e93dc432e861c1c09c3e8a0c046aec6fe1b9dbd6f658d82f11a688cf5ea67228
cf0d1be1b4ff09e542490bbc0a8ab5436050b807f5a677ab61f8cc1b917a76ef
bf4525c9dc042ff8553d6bb5e696e5ef0eba5d70d986acc4aa0ec96cfda4ca1a
d5cbdf39e78f598c721963f9cfc0a804ecbc4a0a40bb09ed24b975397280daad
f3c6a6b90516ddbe50cdd5059d695d24ef68459bcd6dd47dbb85582d0f64a5a4
8cce91cc67d15719db658427ad4cec63cce42acb6053e2c2e57101ebf3b72116
da90edb3079a3dc13fd21114b8efea7baa46b8eb7e915b9c34777a227120fefe
8036612d77f85376f81c6c1c26547053e62ed8013eea68424eed0757d049a9b1
ff627b0efc9c11a74f73dadc88ae3f397e82cf836d7eafa7265bd7ebb552a57a
81137a4f2db4991992302f88e44dab89d90608fc438ed428dc07c6c5ca8dfdd5
f82bdf00b65f90f6f0229241c45d8cb7665a1d0c340001af78e4a8ab18392ead
83c506ec10b33870edb05c3dc5f4393d34243b8dedbf0d9d7a49a20c1200cd22
f975cec91ee032f2d3cc5cd15a184be70ef71ac4a68ff92e5cf4d08ad8d040c8
01e1930710371b6a6ef028feaf0dbce0c9dcc337dd52ae9bc8970cb5ad52dc47
8184b34b5a93116375bb7225b340e3551f9326ef875deef575aa26e3c49011fc
4cd03cc3f6ad5f8ac09a7c62738ccff4bb2c4e9f2058c6648d9325563e517736
fd649628bc20e3e9d1bccc7defc5ae18ff8bf9e4d2fe9c1c3cd01f614e700e82
76ffc511c57f9b3db3e12d1a9703a44922d565962b261fea9e86bab669f0cc88
07491d00e0a7863d5cb831b338fecab5cee0a884e3e9332b0e910f7789dad8b1
b8eb007e1739faa9d4efa5fbca00e582451a2c29c589913875264bc71abeae0f
065d0d90388768199f8fe5d799f4e0ca00a942c2c0eaf99dd6d1b71125fd4fe7
d0c43a9dabd3fd7ca61a80f08574050784318174969aaf41770e44d32f6077dc
5b98189240f6a6db0b65e7ae56675a1edda325476835fe59fdf22c9cc1d150db
078152e7f7d4bd86bbb3b557379f6c4e28baadb6c7d07de6cd018957a46ff2d7
c647fa4995de6868d588f23a8e75d4182093ecbfded83446878a14a4c23d2f72
1131659e14b3caa5d1330193a9e17c50946e1d1933ecd38a4556cdec08696563
aeb30dd4361dc184c223c56456310c8f1c1643fab46afefa129898f619419a27
841910baff78bb8473e4ebe93576d0a300b87c543fe08aeae07a58b849b3f1f7
36c3e1c7f08e43a4147618fc98108c93d8ba07f759757785d1dff5906c9be638
00665d1094643b35d8cfcceaab2d5eb0bff6bc8619ea89488cff1ba042941e3e
44d4388dc39592fb9e3206cbec4951ac03826aef6edddb4c50ff6c25c4d927f8
cab371d0a018a8c2a146e7e8124df665d1029d226186fa3afc60daf2cc186a8e
49831178891779edd170cca8b11a7df004c77bf9bd38fa1a2235e15c17de153a
f8f1747ca7c9f90f27fb20a9a376792ecdee23045ae7af3d44b3c2edca109f65
e8e9f4ae6ded2100ae9f7bcbe0a1446b0f95d718f1ad611c01360518d8cdd247
5acf4e8948a181cfa4f806dae38d791bd764beb3ced667cafa8eb6349674c8d4
63486d8695a3927b6da35edee6ebf95a7564fee4ccaf686ad10cd967a9468d88
0190e1ae9314bf1ff323d77508ca8b042d18d329f0f745e7b392d78d4ce2dee3
c9d3787865ded49b8473eff240f7f36962acd75e8e5bcc58f250328b449baa12
3f26d3a96552ba38ad4c58c6aed8c1119c395008ae8c681f1cdab6a57be9d54c
6c46751ebfa02f15f092ab1b5d722e535e1e9988a23865f98dbba55cc987e349
116da28b76586d27d7629dfa19484e9f02c2041a4c503af85a6567fb49a8da35
abed1bdb4921f8b687732202822e640afb2ca9a7c1a0263c77238fab91664318
16a1322923abcc65097f53252b5a2b306abe710a2511af3701ebb44d622b78db
5211f04b5be4edc000751780e1d38f46cadbed3cf9fe37d1adedcd800b44f70f
8352648f1ca4356ecbd99d909314f891d05ae62735bf51e810c362d12d73c16a
b004e2ffe1299378f0eb14a9613d7fdcb28af9f2e950f155571fb3b4d2a91dd2
355032d7384d82f4480a34b00dc219015723d830e9f2a53a6c7f5ec91bdf9ca6
75a5d6ca29330fa6512dbb472435df30ce2528fa2276b4fd966e93a70e89baff
f647e4d6bc431b17257105a12b80b1dd1b3c877dd8c52a08755e5bbd9d520933
95f4765bd9972258cd395acb4abcdf3f9decab7c348597becefd328686dc379d
083f7003f9222f5249f160287396fd7067c1ac371716e3c55f569795b85d9227
a339187cae144fd2a7e5ace25e793818973788ff8f4aed141af3ec7fdb980f5a
1d5bf330dd844a96dd7632685e18db36e9b83388c93637b2a2bf531efb56a64b
77ab4e643076cb459217c97309762e5261272b2d37f01d7e9a79dd43479ab1c3
722823c7202b7401526b8288a2cd27d4e3a03c5fea38894f2305a3b152053cb2
49fc477278c50ed053a1dc7c624169eca7e1bc959359812dd2ffcb0a6d78e706
8f417a6aea22f9a695bc419f4562f0b766643483345bcfa45a4d0ca0e1af240b
71ec4e74a837643b222c218fdac787274ccaa0f1e4ae655b040de990cc0d1f22
5f3aa8938e281aa3f33f31fdd53d37a84dc7ff5f87e7635e939b00df62906d07
548e9f3f70cac3e55de73bede96d80cdfd116dcf204cef50199234f3619f18c9
878189a89564c128e86a198b865d06f3c32805c9dca83f7f95e331a8005bcc0a
0d8adab6cb33e745fe50330216b2cb537dabcca310f73b49fce2085c8c262606
ce9aae6a2dbd3784e897e04b51ff4d111d849fa3a415182a387a8f474c83a713
8a7b6a2da557db8dcdd4dfa4b2ce1430405ad2f01fdb1bed538b8854a78213d3
448760cd9fb842250075b67051514bfb08ba17b05a28a56181615a19eafd4d79
788ceebe878e476b0a80e822e93282c83bbef6d46c9dd4057f7314282df8e516
5587013ba4a88397cafe895cb39982daaabc10b054e434c81859d367c7bd4508
93314c6b95a11300aa4540e6080e2cb417926f4a390d1e1488a77536d9b50177
394a58e5e1d8ad8a40e3d02653d8b862f62f150e180118b211b4b42ec272d0e6
ca5f2e3f7a9ea3c3e887295c9cc1e269a15e990e564363083d1c018adb2722ad
50075eea4e5df09b95c783bdc4669554a47b900ba5977b2ecf93d0755bc7d5d7
6de16a84548360a1fa88559249fad263dd5d8d4352587ebd05d05730b35e5a18
fb76cbb68b2022e0dd710f9523b8ba393b85643ee6d392d6008c8a68f194100f
9d90612d49f6de223839a2c4d55e891f9082f470e9a7a1c44f0d6efaa980a100
2d410594a139bb7181b30793b6e9f6e17bb5ad5cb3e6d163dec5d20c0bb104e1
bfb9eeb42cb55bce244f1b7498e1f71333add2ad48f99ebbbbe39ff4b702c6d6
6b70d09baf448acda042523ec6d0e9d1e30baf53655cfa51526cf8f52887cf8a
c5bcb6c9a3ea9b8962fa014a190923ce92497e70fbcb60894ebf037c4bb00480
eacc95aea6876697fd5139afc4b0dabe6259e20d627bb9816170874bcf1d56dd
e898589a2430f1d4d6f3b15efa07a076485614d3c9ff40454f88c9857f15540b
87cd7720a8659581ba9d716fc048f87540f2fb3a2b41219a9695941c68eece49
52a56ea12a4f417b1c0a65f21fe53afce30b22130e8ff0ec24ec794ac68b46de
52a56ea12a4f417b1c0a65f21fe53afce30b22130e8ff0ec24ec794ac68b46de
1598800c720dea68d1e3927e9f89aa5864499cd0c984cd886ac9d21c3e5356ec
8b78041f4de17b127e40c57dce06ee957d04c67b804e6c2726020dc6133ce4bf
fa0ce55acf606d9aadaad288c5cac2f9c4fe6dfededaa0ac41d5351d283c2212
b20adfbc12da19bebb801201a47b83b93b0a9b5b9b3d72b0a5e9a3ffa7b5ebbb
3e3b3c9212ad330e89c6de88db821b3d93097e05907ee42020e2da35cc46a8db
0530c22cfbcf62b3849c216e82277a6c78d748f3ff3e684e6106f73761e043b7
1db8bb2156226c6b6fb24d94ee39cb2cf585ed3fe9300a12b0ab9e3b8694877b
755a89ac5aa79a716fd37999dfdff65eeb8ea526f3d183e7491e7168c32f7493
6d6b8ff567cd3abbc1a46c220778bf00dc687ad90f316cdc8858360ca8c8a14e
dbc542199c414277fa0bae18682c92b1a3dbbdc8a4c332e0a96efaa9c401b2a5
acd2bd3945a549518ccc577da20e545c8924bb3962e8682a44b1ea08eac433cd
5fd8f924330491bc24f0d0d783dabc51501463defd57200d6cf72486972b7fca
6767bd310b70c6c4885763028c87dda083143542ed5210580d28bbcde89d82b2
8efef00bf41957b92e7d54be79b00cb179afe7b94c37a1881dfe8ac10b06dbcb
ad527cd93f3a8a8396226705c7bffab8ee36eda0b1858bc772497ab3236f125a
0c02c7f57eb5de7eb8958810c0b25fbe7671c47c77947bce8b48cd87ca740f7d
2c3a150311cfe412b50210985af67b72cb79f3c3c428d7931298d35279f859ba
ce8e70f27b96655257e8bc8e14d8706ee1f5311a46f819de21cfe2ddfc6ef22a
94c363374131bba7f3cfab68dab4d86cce9f82bda6ade5d5b0423bee2313fd05
c98e09d22c50304753021e9ed4e205d955b28aa7528b5748472d52268e3be40a
f023809fd0bd59560ac47d0be12ee668e7e548a693144b0cdb3f7e3e3803682e
75f6f7748fd860305ee7e69efcbba5042c12f9764a618126f4d90272a788fa92
d4accfcc8da6b5ead5867897bd67279dd13b4d7bb512499363d82f51638eafde
6ffb2c24b433be985767ed3702c64ec8452c77619bc3b15475f7993f9a8696e8
0b97754e60762b815417b2bc24190f23ad86baad380e926bdc2f242ffd47903e
388070af29bb24fa27d3a142605bf8fda669dda466256c77563164d8b129473e
1cd50503840242de858b2276cffba02a4253531030c10aa434ef1908cda78cd3
f7b84143fcdb871f7a4b6a20851a437736ede309ce8ea6aaac70be2c506d9614
9227a0a3f95bef20f63344e5831b52b25c327e2a1f258bbd86388f11a7571e4e
c6e1df2cd5edfdccc56cf799a1b96db3c4a500001c7d9777cdc2763cf9b65545
ec312305de4266fc92d1d26aaaebfd2679b658eb45b8d3da06a1654293a1e500
0a2140300825a25bfb828476d7c414b10adac8cc515fb6a1027a5bf3373618ac
e8cbeb6c8463fc99a2e34d563f92445f7943cb09d242758c8f550ec3a681b4a7
1ca64e7bb606f9028d8b2f6d2bb92c7b2808d2e1fb387c47bdbd771651adde99
1c8c745d08fbdd21802722faeb9d54194c0dbd67c3b0c4314a0af3e0eb07c5f1
0f5131e45185dc9d6f5fdde05a2dfd99f1f86099fe2535790dda0de44e5cb5ab
f494fae2e9c74c761e76d64a5f9457188748a0b151b0f194d90cafba4a7680eb
e4bf16a98cc7019ae97155433cdbfeae999e99128d3d048942918d07558cda0d
91eaaacd1c1d6ad45255feac58d73fb372bf3da985687c0c282ed67555169b35
fc2b8404b9bdbfd52da10014b36eba2f052f335903fad417b590b1599ede3481
b344db7b744dc9eafce971d5f65c4b2d5af79563fc5eeacfdedf035ea6cd45cf
8f80ac7dbcdf26c5d912ccff07a973ff9f858a6c5524c98cc87aea9e18292131
1261c673f96f1e4a8869f60bf6604531b54d228488ae0ff78c1bc5aeb5fe125b
fd33f143bf82bb0c4b2fa1ef75899eea58bd06fc2133493b3a492f59e1b1e83a
ae97fe78ed2f86d4fd1e7fe9137073b359b8c5fcb92d1560403eb6ccd846843b
ba9d3fe10aab516b98460fcd66b4cf4275cb575998b4cac0e25c3902ce0a885f
972fc3211f9a09c9c93dcf400fa97177b9d4bf78b8d1e1a7e841c2e8ce1db0f6
fdaefec68e308aaee0137859eda96ac1e1a00397248d231f720feecc8877bb66
55ad58aadc8d71423fd5f92ee707b10d714b0bbfa515011cd722e8cc70ae908a
548125859cb1bd7b963b4d2ba24d0fb4f7cac2b058527a9a40d0caf056bc0292
606597663a6e63072ae0f0d3173a8fa0560a8608eca4802712e2635868d3822d
8c7b1b0aa4d50de7ed4dd21977b972be72db66e3f883509df684529bc4ef728a
ac5abe6c9e12cc3135e7d7339ec8ba81108f9d5595a6e8dbc6d56116cc04f1ba
4247780689a9536ea233b61bdf3b9fb19280aa731e9bee63cf0d2a5bdef75099
aad3d710952f2e7a2153e74b496866a0ade5ebd91f81cc9b1975ea8710417a57
755db8afb2ea5a731a9322280a87a5287928b701d6e0f03dabcb0a0c6655f051
7ee99eac184fff0bd850cdb540ca4356659201ad7a54e4ac94fcb4c2b56a1117
08ce2bf395b5f6478eb30e69dae74b0dd68d2a5391f51969b81daf9d7289ade2
b1399844ab0bd2197f11d5278880a287b99a8872ace634e420b539e7b86733e1
a7abd4caaad81d79c7f21ae305468d3347f3626123310fa66bbacf0625911124
756e4400ff41fd2a48c95a24705c9e74ed2c6bb12863b53eecc3d57bb0248a10
76e35015fa1dd866c5117762455c01fa7bdbb9f03d4da1377f84abe924878a2b
57ad836ec5e3c53314fcf5e11cf8a6c62bb5ff217f1e3b839a328fdf98d2f506
9dd2f2c994943740a5c35dfc0ad63fb2c851d954866a894361ea7f2b6021ec38
fbdd46ed3336def48f429fbc4462ec7b4540261a57eada08a531f9846db831fc
7ddc93a0384730516c0c2c23df442217ad747f785286b78dc992e2f297945e3a
70695e1e97d4f8958212f08cf0516ede4dda17e8fa5f95a9d5a5647ce6d790ff
81c4d131b2b8df86aeba5c71f753b4fee774b98ffbf0bcc120eda0a9e675f428
a00302b123fad7afa4abb499ad8106a56c690c277e4ab7152dc408bdebdd238e
b901bf7b33cc5dea10c7de0d4d2b3cbbf1bb92cea48b0041da612dd7785262b1
01826ab7c4fce5b21cbd4f3845f4cb970c599310c03a7e1004ce2fef5f6a1893
61567e6646b0e3f7e626972ec46ac0e463d313a2bdbeac5cec238d37056baa15
2b0a0f74a66fbfa49a6a2d0297e7afe707a0b6413ed5590bea86ab7b7febcef4
15bfdb3c443f517fc79aab3f33e77b33606b0aab659a771549cb94cdc7057611
8393e36041f03dad6745cdd60de28ce89941dbe342f0952209f2e4917f95b97d
068b9006626b049aca5c45fcad52fd99edcfd8afdde0c31a8ad4ab6ec54797ef
55007b42ab66917740d4d1d0a8c98aae5c3821b3508f9fceb658899fa2d10e5c
50097c4088bf5b88b01218db2dd6e89558abc7898ff1ae6811466ec7bad37ff8
04ef2c513b12fedd4f323e6d0ea07a602c73466264ef558c06c1899e4e005dbf
b21207e2adf8533cd8dffcee0d13323408b5f4166a3637eb1f275d3f5838f9f4
1eb1662e17f7d980259244467b95db90d00208d5603740f737f656f1e3fb9952
10288d4a29746a7c6bfef2aa38409d90bb207c7329250d7ba6e9cc5ebedeeb91
4236a80cb3728d76d9c796d74de1d8e1ef8269f3dd063e39c446ed37311d7790
bc4c4cef33c0edbe302d19cea8c5ec9860943efaf1e948750f34a6da46e55682
bc6589166150eda7a666120097134c1964703c288c8a1a60f2e681ddb3fbfd2d
988285708c4e333d364b98f26a16cf3eda968b95450a870e4684dc83ae5d3106
e7bd56d49a0e4df993bcb062d5bdb98b5e317445e764742d8d3d07e54a286761
991cea01898d8a0bbaf2796277d884edb0ea36f6ea862849be0b4fef913fb163
fb9436d34b9ce7b4f8d6f3b833a1bc5d05aa4ce4076231159abe9872e95bdd7c
01fe7955409e642d5293e838c9a97ea5ebc93e9ac9fe5f1430d989df7762d896
eed47fa048f95748b802ee61fc17469cde95af775eb6a513d01828e428d2a6f1
98999d5956774748a0f916fecbdb91634ff164d11ca193618d707c0d71a1e067
3d0261c6c5a610a1985be63c3c0aa96f4bcdbd1721dec90a177dfe7ad21f1f90
4891ed8860d7ea96c87b3c6ab1b17f543f2a84e0600af2fe4692e60fa58c8c63
a2c2c77239972305879a8931be05965cdaa94b1ff3bac2647af17d032d448067
7ba594b2f763fc54c746afdffce6eea30b1abeccf5b97b1cd3dd154ea2a5835b
fb9a022795d1689e32977a84592fcaea8a90a874d3f9b1cb207a381c61e8897e
93cb71f54ca450f48a0a163dcef1bf38a0c398006325c3964c86d5710ddbac9e
e816400fb6356ef7c211929e078cc4e03f5245104bc8043c76532fecc6538699
c3e99298e46cf65f94fd49ddde4c3866772606355ee78c65bc391b888b99cd77
e0518a3fbd81605c2b7bc37050afa815059df6a400ce51d2dcb4f52ea3aad7bf
949845e4f8d3f824c54464995fe4c2744761cd87c87f1e6943cbf1e1fdd6a495
1c58596bc0545e2542ccda4452469b0ab0ae9671bc9228b78b0473d5c3d96727
0cb38154d42632f45ecbf18687483cc63bf8134c4a7c5827f0200da569ec5282
2858b7efc82e3ee18a9e70c0779ddae3c5cfe720b316670682f5ad13ab46a9b3
b80814a2f6fca5bf555e482febb8b035c576ab8155bc77ba3c5a1286f618f98f
344e1d13cdfb9f9e2519910e40e8aa5b39e7fcb6836d7bac988afca193311712
95c52c2dd3e9ca3290353944956a8b92ceb9ed5467e155e8a2152826e26772ae
2d380b95ce56634945bb301618c37879255f6747c8b12ccdd3ef1dcab2943161
89ab35be41c05f746915361da6797a7e48937af5a28cbd535de591abd794aa01
2d3791cea26dc97c6735e3750d5523672c93930c48a2b0031baffdd874ff38f3
e0d28c14a6d1836277eb3905199b5dcc0a00676dce9a3a69e6a2a8815277c62f
4b1cba1861b8525ab751a2c7df0dea6a4b6ecbdd94a19c97b9460ea852198df8
ee3d11cabdff0a7f9c1de443c8263429b89302a1e9845c0c7cf273acc6b0a808
4f4b4bbd4c25ef38c20deb05ded331b805104ebc37845cc15647a7d027039a4e
c1bc887a702096c95f60cf6452f017ffb465667393307a4d883d3c8fd7945d83
d7eb5c97bdb6e8407bbff551211473bd46abde448fc6364fb4522184fad43ed6
8be17e2860b311e26a7e48199587670869a806c98f36fa48246c598233983f4a
bb87c7dfb742af4e000386d7221e402f9e29c8a02c7814d581813d726036e262
2a6865b729c168c0c0cf538a802d9f1485091dbe13d0f8395bccbf106ec243ea
88b3b9e260b72fb90c4e35e367cb92a2e7383620341ecc2b24fde9bf21dbdaec
765a1f802fb6ff31266de7d294904f76d892dbe385e5e2811c3dfcfac6515da6
bc60f8acdaf8e6bee53e8eda75333cb770640afca9f69b31f2abde50213a34ec
008c6b2df2c52da64381e13dcb43341e3aa7bcfc7df25a2ec374f49c24681051
c011b9161c7b4f06f4ed91d780bf53077e9473210aae9688eacc909eed603a47
122883acc16216390cef0e8bd5484fd604424f2c9abb4be81472555de08109ab
75ec7f599d0b174627ee004848f2d08bfbf1fdad3d9fadb3d30ea44ef1392c22
ddee2b1951cb53482738046c72a8c643f0f6aea4d235c8a14318fc8a43b06031
64c92c408469306ccc364d94926afc680c960a84b1454d285e22274eba68eef3
0cc22e3e90a24df16fcdf1e17d62d626a808e2538f24e9667a226760b9c1b407
c07a66144159af707013769cc9e6046d2937faa8638de95accedac5751782b32
d792533a2de5d18819b08b3d1d78e39c99bd29dece0fdc6442d34032b6bbdc79
138c3477592680164851daa6a98668517715ef4f8013dd853c2a5bf3b7b21907
fe75ff2583cec37b7316a5000f8277212ddd8b3c5c3ac8803c1c973f6ff5fd2e
014a041c3faa609351c35ddf586b67ca67619231705ba6fd8244cc0a574465cd
ce6d867972abe957aa34f5414bb86b1ea100fe2f5ac58904b79e0fb52ed2ffc8
65bbda4b792d771edf67ef53cf4840fbbbe9a16c80f7c3a4193455b16e6bad13
92500fbeca3a6a1a0268ea9ee4fe3b219a57a86aedad8ff2e147f82cdf41444e
caa2f0ad9695e4defdcb716bde78e6d545859b1599c47e5580ae3f8d6b64d79a
cab4ab886b9c2f972f2e9ac17aafe905cbf3dabf701c2aea45065f79352af526
eaa7091ea653f4c0b87e42353166995feea09f45882eb180ef75b60a115e3871
fe9db7b7fadcb1ce498fc8bad76e6a535ecfe41e45d84dbe14fd07db362793c4
78889b996d2c7e668150e59c958ddccf07c3e70fc2e3d0e29922ea06eebc1c04
d3ee18beb7b317479c1c71e1205cc808545d846acb901c496adc04ce2036e398
f5affbd5625b26a91ede5cdd3e1e602eac6eefa7bf80fcd93b6d161ee17a507a
6eaa341cab72a3089eb7d9544c3bce7c0b8ac4d66fb32ba2dcc1c462d767e0e8
f793459c01241a9af9232479ca86fcfa35f8191a42b3f06e8020f22df84af4fa
f5cd6292f5f047f13a2d10f1d3f5feccfce72d426ec4c3f9fa24573b30558adb
46c9d3af709234f193b5983bf3eb386d710e852dc5b72cdadf721cf8b1abebea
c8be8f6fdd816df7fe1e35b6cb7d20e110f9525ab39d72d453b3c529fa86ddec
fcc1eb4be54aacd56c72119ad5cae5876ec72da7e09b7d7008e72c94dbe6ee70
f9c6aa3bd22c0f2bce6df0228813a218194f81ee0b78889ac47fecdd7075d6be
9097c7a7d629c66aef823bbb262556efdfdda5cb166b77a225dc909fd106c39c
03a0107a2256de00b3ebc8ef43cbb065b8c697238ccba66749f9712e657bdd69
ff5b3a4eaa970e80ff9750aa228ac68ed1773cfd690f89858872b0a47c783d3d
b4fecddde40d6bbfcf877fc4566c62c90ab60e42aaeeac324b63bfa4eb3879e6
92fb52f0226fd4e41d67d63b7ec6eb8ada28bdf56695d7f92afb45cafa4a580e
a5f1da49c43e607d92e8b14db3156fb2e8373724c2207b010414dcc880b104b8
313cc5947a11be363ba0fb98584ef47e558f33b2530ca4aebd3717a185cf5bdc
a4f2e999f1f971f323ea3cf3d95a251143ce089b1197024ba361e5e45a7f58d7
f6b15f094b05d59c841c008a4a888151a35c27cb6cf1fdaf77c8dedb01a8b5d2
3cda9306e82e7b948d57b5d0030d0298b3f1caa754881f5e4f6ca91023f642f8
7fb4ae5b9e1c18bd5877fed7628c55a461154fef9f37a74b1b76ab27fb47c31e
aa508b3303da43b04fe94e7bb0e6c7ff193c8de0195e68fcd65997669d6d0ca7
5c0dfd95b23b6968c05d3f3ab59e25570a2e7e8ec0dacb60e1de5390dbba1b85
0d6120bf4404f804099f5e5e1b6920835908b9cd1e31a6c7ad6ec65b41ab75f5
67e8e683ea82e1db3223d3eb54946f22964304a7eb5316064a63a15f3264b755
02d03fdc7f76e788c80c979c9d4fc058f5995e0bef9a70eae492a90b913bc628
991f5072a132959e700a0289b59a48dda27f93029dbb966b3cc73c707bef52db
2e92dfdf3ce040af1a20bdf6d1d66ec2054b8d9e4d203d08c8b63970311e567f
914fb2b31f54b3cd44469ca3ed59e5a66c1c102d7c4141a25ee34a659b4f97bf
27628d4ab0a26a4cabef1da54fa1af21a44e60a2894c4057ca803f9047b8bceb
7420b2effb9dbc3dc45c9d5f7b620d2fb746e4dd4339798e0445555947d591e4
80ea3bfd4665c3ec6fd8b3a8903010b959b1ee7b6e26fb791d08bcb5820c85b8
0dea1e06df79f4a3aa002f27cf282e620a1765e44016f6c71f064baef50d96a1
8a2c33918dbc47906afbb8e3500b3cb8f5bacf352bddb3a2e15cf33a671a00a7
7c415a9bc1390af17ccfc49a06df9a4b32c52181d3cd46fdf9334c186d77d676
2c75e516576bde8d6fc7d1651eb3d30ac2b446085cb09293494257fadc5a21ec
391ec1dd1fd30ec8bfdf01061b071040f07033ed728f5a33e5149122912f3ed7
96ef5fc362e43ea6a7905f4553a5bb33aaf9af7a2d1917d178a2bc9c55bb8848
35bac292983237db0e05343b2390b0f6987db3d631878623065cff667562f3b5
0536329ff070b49e2daf65da9e0a171d8c84a032fbdcd68dfc0dbdd91db04167
76dbddb1d2fd5e94b27cb095d7cdb84d115fffd435abb55ef3af8aa961a127a2
287a5589fc5dd191d2ecee62a8068934ccf79d59bb91cf2d4d8e314802ca4352
697ccc51bc48d5cf8bbb3c5a1499e2c065e9075c0f9746bed8f5519cf3c3b869
a8ab3a2e6fc7f0564fae8c8e179f122c409ea15c279863226dc3376b4c44aed0
639beab5d1fd41a071e3b6453c19f9d0dbf45cd0a276fbd68b51e37aea1ecdff
dca585f7ded9ed63e4e5843941cca265c73f9f44a920912f71aef3f0f9f5f6de
72937d04fba18c33a50638486bfbb09048070955020a5ddb6889966c80d6fbad
008b92da44d9d336cff74decacef34570e4094eff8b4cbd547f512d685c57aae
e9b318fd0d38cb75a9e9eeb1aabe150f5eeb65bdb3cf3968ceb0b733a91e4ec4
22fd08f77e68f35146f00953029d9c99493761a3f2bcd880d670b106bb24dd9d
a8e47b728dfcb2b314355b83d4daabc1a56aa76c264d5456a14b8f4f886df51f
c271bd320e1550a7fef547fdab9dc71cd4a1590e6f7c1537b3ead622963542b5
c682b3faa06ec0aeb45f94c62c1f392606a1aaa24541c494ec29470b7fc51c35
04c1e413ab10989ef178eb2f17eb8ca6a89efa06b56e95110542e4d58b3ec195
b067b74119cde9872e305fbe85ae7fccc37a1243750f27a1093053fbd04e9bae
8a9b443561039576ef321b2efc6b8e67c7e132778c824e5c166d0ce45a78d764
ba4e77b0498f5b5dcf38af6a6cf9c3fe90838454c7114bdad6e11a4395767b94
05be2d4a6851ecdb9d01358039b37a8fd35aa978914e7d33dbef93258d45bdd4
f88c1bb31c665651aecf84ce4a7359bdb6696e05b80dfb27ddb8d4c6160a0747
e6ccc2e89d826dd6e1fdf3027fc53272353a0e132eb3bfe3e0c27824c812ef7c
adc5622a971d8504ef257d49503dc4684d832ee76b79e8892b8e19014054ea81
4f34cbd0d878a88d1ecf14272bde7f2eb646e695e234f9913509db91c388597e
19af70897fa2e6986841dd5f8b9a239cf1a711076a1878d80566a7aa63079f6b
c78147cfa193ceafe3caa0f9ae8803a1acca49be35c176349ac48dab8ef8b955
bff03e274cd11969476cc76804e43450f77c199a595c299dbd97fef0d52ae1b5
fdc2ba821e6ab3c88b4c90a6a1c6cce2011663620d3a12e6cebd53d7eede8bf3
2cfc35d623c31e79aed474dfb62bf8e98b9558f859f581f09675f95fe8c69b54
3332d02df1a5a90e4b01f93b17c9f66371f3e4753236d5b15cf20d5a515ebcc7
b1e4a23637fff9eaa3ea589f179900960eb8f7dbcba0ddb27420e29dedae1cac
6b321154b4954e255718d4772986e554375127f1bc25b4e27acf31ed196c54c0
512f70ad20319bc4ec4526f296a26aca6717bc0b93ed8b584644512877d8a92c
2c45e84335e72a934191102d115aa6bbab8fd12deb19e772b40bb5519f447c6f
524c33b15722166fd6381f4958e1bda34b13a063e8e4377bf173ee20700101a2
be1850cd0cfe49b429327e7d17d6f8a5a9623c357a26606e6eb266fbe55b208e
eb3dc26cf1ec19eaf9a342d9963ff5f863f1cc76f59cbf7ec7a8df74a290d895
b2f870113a52279f128918d09f97e462a848ba69bcb81092349f5c526650ea3f
4b6996a5fe1e895c2830f30727f0788589d0e21d6fbd806d01ba1e8f5e981c03
a61d443128c87e07a14a21e84b4a78e7407fbc7e4b601d1acc67ff61e82b8f2f
2c52fcc7a73fd1ff13641250a1eb87718b1fdc8d737eb089a585dc57797ef725
cf752cba3fa600faf368e5e907f10d33271ba6e2e5799c22c0777b8551893e92
bd911b78ac1e90fc113bf9b36e09d380f476bba469c03f12b7178295908f0f91
7971d39ac8dba10f8c61335a40e1c5a1cd8249bcf70beaa6a8b8b79cf25767de
633e1fd6b7ea525f8ac409ae531b23899fa722f8b09684886035dc2e2d06b18c
1b6cbdba47c36bba62fc80fa094a090a6b4b0ccd467b7debab950b0ef7e47f2d
3e30903ed62bed42566833baf5c97624b0a94652459a952f84af096d780df85f
b44367b2932d87456f06ee8fe94b9d039de0bf737ef4af88fa6ea2f466e08578
e069d0dc1f0aacc86cd4073a3916f1d10c16e0178dabc2a3eaa849b44135d5d0
2fa18808f8ff0edb67b299d64a9be2c6e367ed2130b605fcb3774008ed6ac4f8
b6ce0a43380711a061ed054262bd3ff46596e50aa7f73863c844e1066a1c9aa2
1d1321066815a1925ebfc81367ab7f4797ab122fd6b2962503bfa886260e2307
4e2d6c1c62314d80565347cf22c78280af3864dcd1830a9e9897ac7d52d1c417
2f9c25bb12ce86704c28dc41fc71fd1dfbf0795cb3784faae06a62b9c3875c37
cafe0ccdcfa22d05a7351e3eb070099859fee243aff9a8f5075e32a5c35bf645
ef73d11fa2b7132b52261b71c865706069548ad6628de9396bac7f45b5d25dfb
7ad6e78cae3a14a2b0febcce54e0a9fc8357c9178fa227298802dde2e44c7365
aea51713329c7211e6484f39984d55351be419ff59f15a20e8c97438c6122e0e
1a86fdaba54c8afb4d4c4b69f9c11e214c2442aef4afd9d268560e749aad6ae8
60b891dce1388cf817a509472b5ffd4e37fe362cb9c78bb1e2cefa0c497217bd
d3654605cf701d0a929bc77db13c787f45f070673c1e7756c00ca54da4078d4a
fe410d9b7afe22bf1ac120bac2f865c02647ebd55862c5e1d4d747468b7bbab0
be150e64e830f3afdc9d36138172d7e66b66d02d8552060e8f0d036ef9b0593a
97c9f66135b6dec032dda54e00d98861a36e20b99716f1a864280dedaf61f1c9
56c82d042a33a95f875fd5072a429fbe8bc1b4eaa51cfd307148fbf61d425dec
9b5ba71d07eaed0764d057bec9f5d80c3d262fcd3fb811c86655b2b025dcba3d
7b1a25ea7b32bbd33bf36fa2a3d091ee0f16cfe8408b54625bedde0fcf087bb8
b42ec62a111a66425356fd18aabf11f34ad460b183762e65ec8e9614e14c2e95
b6e6a312808113d4d56173ffd58c5f5588f500d238146c4fb76c0fc437b8730b
44b9fd88f9539b36998299f1fe9b66a4698052421468ec005cd51b20b6fb670a
d69c98bb46fd6ce58cdfb5348f790c97a937b02090b65447a4ae120fab7aec7b
72f173ddb34bb063a36d8aaca11b0ca9e1c2481942354652a7cad5fb3cb5f5ba
089426ae42260652ac81159a3f34707adda462ecd9e1e89e643b3533053432e2
15e107c8f572d03f34c50fc191b6845127165359ba6d90de0930bf371fb59829
0676165c48a768402ebbf4858310205878624d4e3296ac2282e0e1337993a86e
93d05a1732d1bfc7e95f7b75e7a38cb6f4b37997ebeefbb355a9a0b43dc7d146
f8e437005f462a23ad0d3e20018788f29d9b87e71a0b549431d4be47c66ddcef
e019d400a2f611650bf23aacf3fb1a416ac24fd1cab8e7bef310a6ae593c9e55
a6babd9396a9f9e194fdd128fd41797faebc503ddef2b09f4614a333718c0872
32eb57e3826e180825d8141a18c8e1c86ba02b013d16e1efdaf0ec36a7074fa9
76693d4fbba862069af2f0f8dbcc58fec2b0f9b9cce54b38fcac3515502a2d23
38e01613f81fa69172de606deca2416d69e8a59f25ed71c9e690ab502b1452bc
281f7129f2cd7b34c42837045fd4b084c7d7ba434743ac755855d2447245938a
d51072f8213e271d5e081a29b197caa329d056c5afcc60a12ac51c4fc940bbec
47e99c6ede76335b80764ba0cecfd1be3dd02610f9d5abbc3476a9ecc6e42621
a75f5be4b653078489946d826d02811527d1cd329f102dca0d77bd1aaea08ad9
039783494e2f063c4a398043430bd66e1fc349ec9bfe83304b0940605f091e99
8a9af82c6f10ead58c9a799e0d143551c584b2522806df1adacae6d75fb3d156
5e95e4abf6a46c0f2258089e596aa73e8a8639f1e1423fdb1ff5a869d2b47364
cec005585d2ed66daace85c735f4a03037947081b98e5686e2ba37673dd699e8
d23b400f0e513de614b777a2d471fa8b5332c3b1a4f3340331318f52e7e05ca5
9e7347f334b52e4e1447ad9ab3db153ce458c948806051e629d104c6778757f2
553f414df8095626f536d9aca08c58302ad42b2103f7bb2b1b012351a6eea871
9f824815121b4064e2456cd62b134f3e98e13b1e07ff4fbc4fe1497bdf53f5bc
be70a5ed084fc04dff31179899e5de3b49d37c75959c57d8d189d5fb46e5f168
516f94312831aff268e6ea86fe97982e56ce26642d9994ee6fd245c95f318cfb
0909b505561e3601478fc9e38ce076472ae6fb82af03ecef93a2287766bb5c09
6b997b8f32c14c843e24eed153444564c20b508983353b477467df75c96d9103
d62b99b53c2e3bd6f2c2641213cb9c4b9065413623815e6d9fc6f612368314a0
806245c3d434d9d28e60b5b926df0d2e946b63f1cb0acec635a57945f46263f5
e1c23efd1a5cef14d47c80a685b0ed87e33c1b4eb780c024d59da369888d0934
7d01ed697a622fc94bea44df4fc4dda51259784afc07e27cab0394c5a76c3dd8
1891348db7dd7fb1387ed327e8daba2f0793f8ab64bba7e60572fd10fab9d824
dc79d11f80998dff60ed3c38308a6441bf1b122a4c3a36cdd50b06100c3b1ae7
6aee9667e0edaffc8689f1bd778cebce5a5e0bb152d45a68b86746ec86bb2510
4a2e3eedc16733efba70f8bf972286ac5dc51292bcd9bdb189966711ab7b47a0
186e7b2ba3a7d59906911277a7a7fc63b3608c5525937f11333c1c913fdcdcac
0c2ee78223f4944043ad836563b3a624b9437cdca5bcdaab43aec16c23936fde
7553f8b405f62e459ca3c69e992a3b521c5cd93c033398ac6ccb7df7c72abc0d
2d83bcb6a9e63cbd57a59e189fabe5f2f824941961f53be9141b33e48815660c
94d13052900488cf1bff32f43b8bcf03da5e4978d3577728674aa7042e39e745
8d263d3cc04ca1fb46879442d5c392c4bc6b61a7774f79c1c7b537d96ce45e24
b2ba7f2a11534d999e3ad7c7e60cacafd83daabdbace8ad0d79e961f6206c582
a37ab9f4ca5f62087b03951d104c9f1542d60bab7ecf0fb9826b696541c4d845
00de264a9f10cbc7b1c94cd72ace83df6809edfb02ac00049e7acbfa478af7b5
5198e6a4b350c3a03dd292bad7cbe33a127e04c69fbed9f8d8cd607b28561e4e
20d2cae2041d3b0be189608de5e7da5e66012895eb8c9747c301a9b33ec1ed18
91d77d48db4543bb0f2fc8b177a8d4dfc32054557f56a5349764dfe723e4bc36
aa46187735067f176015672023307973d625ccee76ca1da82aca6556a85cf7ca
203c154ee4915d058e614539acca13110a2258caa7f51afd0953d1bdd47d93c2
5ab155211775509b51f506739b1c0c1ed5aa54f40924be9fd4b2cc0b02e617c9
598315de6cd38549533cbca94aa147e558f59316220e89a889613803d21442e6
da5e23c5defff489cee430abf7e14b4f79221f0d2f28d47031665a6c3b8e6b33
dd85947f1843216a157cc0f769f2e69acc408b01714e30a9d64f65add7af1e2f
9eab204c0a00e6111739c912c6ff23a4396ad8bccfb807dff318246931f6a1d7
8c7b590cd7a13c631d24bf126a474907bca11445b07bbedb44beb522ba515d26
36308e58ab10a050a533c44877413d8ce4958dd6706e3cf7c442f8d3eefad053
fe654bcf171a2ab9ea3059314b538225c5db5cdd0a783efdee4450552f1218c8
014022c097f74d23706617c058b717be670af384a96cf34baeddc0b7a3f8a4fd
9b87967b21c96603ec2e1ea23cea04fd4c0141599bd5cc0550462b8587e1a1b7
178727178903194fe3b61fb694823393e1fdf5aeaf247daab91366ac7d9c9f15
c43e05d6371a31d8b0e94bf6fafb465ac311ef4ef02cf02c12d7eda26d5af21d
ea43e1d284663db0a4396d4b2dc54bed5875fd242764912b5fe41d4bc5d4b2d1
7145c85ce2992eb32b8f865ab95d9011a13856f21312c82f896886e3d1318b6f
56e1dda32c145b12bcb1983900fe4bca77c837a7c86e3b9188cdca80a28e5ab9
30d3a7520950a2bcb0bf738837a34ffe7b5d8d2d097ef17f56c40aef9b2bbce6
0ba88f18e528c5be6f4b2ab278ccd634de46c4f26dea67439bc382d4b916fbfc
434942d28f9e88867b0efeafa0da3ec40157f6a52df4d44418fe61ddd36986bd
89a075031b84754eb2828c37a078b166a763902bf79e3248cd5f868d768db946
55c1cf596e249236316f158c16b2205032d12b77a3aac8d912b416ca99d097e6
5534ef46c117bd563106cb7569d254fb31bd9eaf741cc9de210d1bf3fce01250
853f4b9047fab0a03967846686cadf656162635667611722044d83d46a2892c2
4199064aa2cc64af30f712341561af3f85ebd20c6b14a4ca6ef8a87745b1c5c9
6a13cc512178d12dbff18ab30351fdf8c58e85ef92b93a4c305cc625073911f2
f26772b96e65c34e6ca45a8da7439ef4fe79ad55fb12812b74861d0f4121c872
3006d51010423525258399d5292ef6adb1d35587225f70e3983d575612f11372
7279b17dd7c0e6ec513fbefb45a53cbde8b9ccab9fe11d1788b76e27ff6644de
b058f94edb829752cddb0c585ca5962d70892080999bd22fcd396bb175a2120c
7fbdc66f5036d3664b0905c2a6c1631d744f820bae06038053cf5023a88403f9
7f17e36aeab7c7cd17c7243c6712806893957b04255a28e0af539064b0828ccc
9ed725edfa040fc8299634a00659defa4e8bf1d3d5c732d38a7479a96648fdec
03daa5bb65cf286a47cb752c01a2e70773f9dc05939a0eee4f0c9f44dd363766
5eaf346430d3273e0fef94f2812b6a5a3b43834912855861104378aca85f249d
5e47a32bcfa433fc51302c8eac4317491e3342eab3d8922f118726cf17e0ca0a
ba7181d8621427baec03c618cd0dc97d1e558d08009ff6125d91d3fd573f8f45
1699b114fd4ab1f54333bc4b73809999af79dcdf067796aa285d31b078155d29
4ef1e00dc0aaa17694b74c6235c7038c6ff24086bca7a79daad8692365f99558
6306f4e7184e4b778b7b921dcf7552dce0664df8513be091ecd3528dc6eac5a9
2a3c4b7eee64abbb3ca1e6ca9ea65dfcfba7009d97f4942277396b72f1f2a4ea
9f749c00aa2c876327bcef8a659eb24862220b377e7e24afff3485bd69618c03
943c42396c5925d2d8dd69e221142aa2f2946999f47081978fd589c9742f32f8
c6154cccb046ffc498d601776660ad8c036ea581322c367b16171a1f13d57ab5
3a1de37697e19329618552eed1ea90fb480f468382922cbe134da2ad4ea31551
7a9339a1cf669f33aefa366c75bb0627889d219cb48b47298308efc70a010386
928bc5beb9aff3bcb2f4295f5631d71ae99b3d43aa945735ff1da4538eb7eaf7
ad60d5840891ab13c60daf78e29d171e4be84e426855199bd02dea73e432cc42
56c2e52705e76b00cf17e3dd6a4e93d5ebb319f47f924fdff4a13379e8457163
cce63e2ce362f9cbc48e1ff61ec3049fc6af93d0ecee374165d0618c0e1731b2
5f8fef3569f831789feee7a4af48cfdc8b0f408200dafeb7b7620c755ac46834
86bce7eb07f7a9ccca2289a9cc60ddae4052d7fd04399e43b8b14271f41a44ad
b5820a9ec5d1216cf03e5414aac7dc72cdff3f1cefd76082ebdebed417db3e07
45cc881e2fef4621f07b449a24497bfd2a4640796842fce6f4b3f55a37b5981d
85cb82aeb4b5dc5dceac023deb8082eccf448555087bd8a791f6238bdbde0a59
bc5735fe2230622974d760b021f0180008efaba118721bbb663c4d7092c99599
abd6a19e272270724be8c2403a1083617fc3eea66d1ba9f4d97c8a024d19845d
75b5580601012c8d9216a56e6b2f4d7a0627e06683fbef59b481b2308164fc36
c4220b6184e17317fe62423ec3bb2b61561f83440516e02edb2acbe09d7dd9c1
3a875fc4782cd10be9ff1c0aa552cd245b7c60c3c4f95f77a14a4e041a4e7c7c
b446ba3d52e17bae2297436c8a7d51bd80b2a6b0d485283a6e32445a883d434b
9748433bd88795ffa0ea67860a85693287292c5a7cc21aa5f8e8a3edf1bc14f5
da0eca49a7abf4907e8e30cb9019141a9ee306025f2eae34dd6c7516f7955f6b
b99f062fafa15d736cd4db35f36f36fe880b4df3637f86ad4bec173a3876b310
f70e606b8900c0d74443daeb14d5d4c028f0be5a11b09a4988cf854bdbc0c91f
e5f2858dfbd14cbf7d84395c7d2daf29da59b1bbf8ff2550f4256565b1d07579
3b58e0cdfbd19eec178cad8c57e7803939948824333cb8c9f09fc49a0e009f29
c5916150f48b47c2823fccabe6bc72dcd7865e2b3b22d9a3e27e9895ffe3197f
6ca4d260ec7083277a91e0d7b0478d51e407bb548f51286cea4270c6bba39b42
0ca5e5008df5840a19a382a96ab69c062ce06e0f8040a8793f0a287b80b75eff
48bb880918a241f6f77c206775973842cd2e5bf454550475a5774a9337288595
5cad5c0efe0cc61833f097ad204a4bc6af345d167885a7aaf3ca35159592338f
bdd1e358b644d302a915d5db1fe0bfeb3c1156d8036c9d7c8610e6f86c7b13a9
193cda73aeb545f6b3c8407f863c773f9090cc36d01dab4fd0100ca163aa94b0
6d510f68588efec125a4e281265cfef85bf754e6cdc64bd5bd61fbfb98bc4412
a95901e3296e4205879a5b3283ad88e2e324e439893d6e2555ac69039d77d367
9e6b0a700b81b2b4c49e95927d1f8e85fd3dcf4adf327bacdb3e1e9d8b8a9879
a97ad06e43743095e95e83e92b67bf8f3443f6a887160965dc895ad3bebdec18
912bf9bc8464cfe683343bfe43149bf87091cf288a04b661410b64cc17a43357
2a85032d33c92e04f836040e2d7e25cc1e288c3bf2813fd619a9ab2fe95822b9
80cd0b68f32175b075a34322314f49b33e37cdbfd0a4aa97a73ec98a0ebea104
6f4fb6acc861b8f45a293fad61a76825ee946f305be06fe0fecfb976353630b6
47fd2d17e7b9eccf3fde2769fee8eb4c0cf1826c8400ca764c1e24e71f80abf8
951f98ec70c853df30f39301c6e609244ae77db7ace689cb114fb1cacbfb74df
6567ae35df1080d77be79c366b8bdd75b8579904088b9a5eed5ba3340bb03fdf
1009e1f51b7634e8dc459da2b7b793a95c1044e74aa02cdfbefc71cf045a907b
59bddb06619314db21df3817921e709fe75ec3c0a0ed45b28a48c96ebc49b0d7
f8e6ba9e9b1575e51274144621529defab143f98c659a69535b02a82653c6ebd
4696686c6ea64dad6099aa62ddd33c91d5aec7708f11ae15c78a5fe144199b09
4ee6aa11ddbd2191a91df583b3240e75a2dd544d360bc51360eea3cfce95f451
09c27220325747b1b9c8fdacaef3d96f474a498f679b34cc683b41b460a62abb
9208eb36ad0bc98e961b8f41f2a15e793cd9b76b579a872ada93d15ba7522c90
0c0cafa14b328683d9f8e5a43f5552c954315a4af0e259267aedc8bf2183e19b
42133e3fa4703ce79284a29edfedf74add891921ece50d215135167736d37a40
89b745f8113982e51a4e4d4632b97da1a7997037a2a7882992b29b1dc258d5ab
c9a6018406e21aa4f0066e2eec09e35c0d811f75dcb848ffb476965255cf200a
1a2adfc066d3108c43b907cc7afce27c2b697fd18ff454d413eebb56844068af
b6181688858028ef11677fa5635bbe2b2480bf29027478c90f21cb9d9a4ecfcf
3f7b0621276d0a7c8a5d587eaf9ee055bd08e981f75d385300baa5de422926a1
6545144b9270788f0791abfdfee93fd384e842139e9b7708916d91e7d3e7ed62
27951b361114dcd2ca4680e90339dbd953945ec06d0c7d2d0336f4adb11c9d35
565ebf11757c23208b57339dc1d59b8e6fc145e274e4cbe2d2849da5f2475eea
8ea3d11a6e1deae86397e5131a5905fb3971818c4eebe39b505823ac19e4bd98
96cfd34544a7c76bc0e2c120c67b838f7f02dc9e973e02e1ee09e7cfea87ef1c
bb0732cea153e1b366730b59d7ff670dab8675791dd64e3c69f3d6b355812361
6bf0be779ee914728e145a2d78c1879530d3aecaa1df6811eb555170b5829b60
28d09ebfc84dd7a8bc1b027a2d3274a205ce36fa350fae036ed101f9dee9663e
f3c2acaaf9b7d446b51a83679d1cede75bb5008f7ad3a5b21142a758accc307d
a1491c5f31f9ba3a338dc86ba07d7bb4eaf270e78f693e71cd9fa9c3a3a47d9b
a39ca064d3eab2f1c4153292884cc72fce644065d8661cf1203c4c70a90921bd
86bcb97be7026aab86090337099d8716444ef56af908b67d42ca9b7d6c53e520
588eac613f9690d975503a3edbf41ff987bf8fa9e0bb01abecee39dcb25a639b
2b065e3b23656a564fe1389f80d5c3f16f4320c01dc95039064857560e89311c
c31cb1b655ed9ae5bbbd0feba04c8546130685b74ffd9f64f7fe19466e1779de
e2edde023640d301c834b1894ecf1b3f71d6c8fdce259eaca91ee54cf8996bdf
adf2f65a739bb744d3325c78a4e45c4aa66bea437b7cd86474c33841e8c14ff6
622700e2b348a0f5022c8d8f6f643c55416be108db5fa383eac067daa90c2ffd
d67c17880b676d59415708c65a04210789597ae82d410b87b2cc43b2db076f70
c50a4ead90a76d27d3ad085c8c50490ca64f2570b7a92b421e3b753bbf46f057
67ce8e76bf51295ebf4b47cea9315b6e92ddba35ed4eddf9259e5412e2c2bfd8
1e179ed220a3c3628b7eea2903b47b94ddaf7c4aba51afcd6ccc069bc79edbba
9c842cfca52ffd0193b453047ce5b37a430d7347a51c392abc00a0be1f17d3a4
e4e6c7f44c9d688e80ef3d6b3428c167678a70100b24811aad5c459e6db7f8b1
ef2e98975423c9da0cce7c742a8f57cfb675108b0e2b146f9991587e7895ac7e
6aa69d0d9977ad485c9f3f80b970b016e517be5fef3db523fb4efc7625c65a1a
813ac87902bc751c8b0e0e3c0a877087b15fb91ad9f2ef10a8600d2c1b8d8aec
b4dcf2d88e3f15bdef3c6501736dc730cddeaca23d4596a438037b4c1eeebd8e
6288711e13e30c595436ce3df6ca6118e3cf9ef10376e282c5c92716b8f4147d
e2bc05d10d535f2a8b63c7a610d2cd2e05ec0f5b2c2a1da7430d03b13808c037
4f93656051bac649566d83fd0c721a6916a6ac471453aaa5e65409e1429283a4
5425bf771f15565b443a5fa28500717c46edcb7db093c020ebf6f49c05ae838f
735227487a4a2ec33fce414ef76c9f7dce0ae7fde59c4b4a0eeb76f402ee520a
dc7d75b2d77abe78543bfa2dd7bfe815ff4a55ac4c2e17b7bd7ebf24cc0695be
5155cb5ea14abd92662a55df6f903b477a0441aae767976c3f3c5a84fc1f3091
a78c18e1f162eeeb9ad466be24237c8e7fd36852aaefb001a2425eddff73574a
8daf99df647ebab8826235a9a80bf9fbb7e96684ed2f3cc7dc993de246ad9f3a
bfbd8f0f1d305f060e5be0bd6187f0ffd35e4c199632c9ea0e41cdfe588529f1
f39d172eb0b3988ef44ec88c21235adc640a9bc5a521a1656e584731b622fcfe
d06855bbdfb99c9ffd0041e13df3d71d89f1a06025986278bdc1f5ce015f9f8a
c59c8c9f7b5aae5d3f240a51708ae29e9df800c7183cb5326b4b0a19695e2b59
cba1279631a793ae3ec9871c6a60d8f3ecd75810d4c5b3fbfb3deafe4a6b3c76
22167ed0b253900186cc9be168ce5174fc06314366c7e9a23745d9d74e725c5d
74ac9a22321929418fff64d74dd11029650f0928d9fe31bd08a895aabac67c7a
61f6a2ec900d99ccdfb069839d19a9ad9b701f1709855ff46d70881558d4007e
8404ca0c5238a6c676fbc53b97c9964a7b7e65321da8e57fae4bed45fa202e60
7aa1275bb22bc951d30fcaa3cc8ff01856ad7c052d3242561c4967facc462813
6f8248afc1811d8903d9a9c465a5ff90104a2617bb902310cde31919c59ecc0e
40bf4fb31a4ef1d29fd7b50f6c1ac90fc513770b405407b4e67af7eb4be71be3
5c59def473023b7ce8cde15e3d137100d8ec95ddcdb0209bd64addf4f1955627
54a27ed1e9c2ac57f62390f2eaf8106855f379f183ea58bc2d9cbe3d1cb7be5c
17422823d65d72f1286049fcd94d3443c4fff04662fcb5d5f0286f82dffe6455
aff9a92502b56e8e84fd5f7dbc4a34fc62694602d4074ce7603932824034f501
7a648a3274592873b12f56a2694bdf63fea15814ad2e0cad09018bfaa36c892d
bce50a88048028eb0dce7f8d266f6609e56567c2e3c5d7d829f02f4f2018002a
0a092e1d3f331e5f7dbc85dc33fdff12311438da0a94cdc36622bd05df36a166
a79fc3839604a93c1d431430467b591bd11a5c92a75af86171c65f22b3d280e6
4bd00060d0f97ac914106565a28a3d5d01d7585f6d4c2459fe0e5146c0163784
e7fa65a52fe1bcad3b68c389e556d64188693a467f5bbbeceb014a2c697187ee
65b249603dc7b2236ab77d4db6fab872ac0a84ff6e740b1e36391a232aa80f46
2a41bc7daeef9e158c5c62238c6ffb3502fbd8d197b4eec7fcdcb0b209f3d54a
43806b22809d5e74824a28998d68cfc89d8e41e39a86cd32a4c02a33bd90334a
f53b3b708a1b71402c2e31c98579df26a9849ccb1b061539e0b762bc86e6ba73
b8edf7c402407bb7322b81fe498e639b19df2d1319e50e96c94101425edf749f
8aa469ca1b61f6e6c529520f3f7b19e6a6114ec443afb1ce68bbdea6e840efaa
9d71cca155d281de91d79c5fa89cfd3994c245de76b025bf5d18d5c64aedfb59
b85ee82045a84ecf6e57627792e0a55e643329f39748ce60cfc7c5f4350d0045
bc450814b4e9b5cda1bfca9b41508d7b4b259c9726dbd46b0f3661dc616759f2
ba53489d4043c3d4278fec05c297e17d7a991c3cd2dd47036f5553ce838b6568
54d363bff0df9d2110f5c04554461c5c38ed89866dcc39b9b4962b58b7180b82
2620be8633a943e21d9e172779a01e67302a3c6f075a39bb5d4848b568b736fd
28c738e9999bc492e581c45f1eca4b9919ede8a7fed7508369e1de687992f8c1
5cf06c5adb847cff7b2f33e0fcc466827b3f47f14acacd64fd034dcbc1a7282a
a849dd51236318d6d2eac58c068b9bed2c3c4b92285dfbd20e637dad520da11f
bac645386bfb99b9cf5300fd27d54412190b9a577e30dd294a76128014019319
3e6dd5d2ec27234597eed921f5e051ddee58e032b5ec0e4b38f28bd08ba92ac4
5757ab0aef5774e95472c27451ef4731f9bcb8ee43f402810ec54ac0c6f3a449
76a090f0ec460cd25d579c6a8667d34c184791b18277b3d9ed8dbc5a855d960c
e74f4d843a8fab5f07727f8187bcab306e49341251c65b4a062dc937bf02c17c
9c46d37bc395208c5fd564084d47b8c304bab624ac1f1d454ff406dbe195f2f1
68a2646f160e945c32ed26b936d5a4680aedfc27dbc9e4a2702f990d1af5d5ff
a48897fa8427e72b299e772fe91927027097165fab85bcc3788584577e82cb5e
320a83be3bebebff88ffcee0ce61e6b8fadff8fb775e78bbc06f9c653a522749
1e4553d521472c05be652602af9cb5ad32204bfbb2264d5269e57580f618756a
2f4ff71fb62f934f6e25a3b61aa88179a25559ee9a86a4671d76cfb0908d2c67
615e5df397d0700b04f5c752ffae9b38385f7a157364ee5a4ca80b4867774611
81d0264b3f0718cfe7fce49f2b0c5b1c95164b4872f1178eb3699096f76436a9
eeddf1f13015ee3b3fec68da9032babe692138e2db5fd7b0d90e934554a99d40
c1e3b702f68b92ab89d01d5a890b07a0232a755b07a85089e1090c2b747e99be
d445626b15e7956311e5a1efe29134badf3537c0c4abd7a56c7b523f17430041
490d192b9e847b340c224df64ecda9b559696a41aed2fee43abc662eb0ef4912
cdccbf2f8910cbd408dcc2d5c2c82430ca9ce7c70a3187c8ae2bc912f7f81d79
cdccbf2f8910cbd408dcc2d5c2c82430ca9ce7c70a3187c8ae2bc912f7f81d79
fbd5a3e474bc08a094b0ba81945665a5f486fef88c1c053e290c854a5e8b95be
3d8d0acd239df96dcb383fda06447ac770ebc9db80ff9aa1ae30161888fa05dd
22e3af9778123aa9d69fb494f1c44efbda76ad4790b8eaf49944a25182d9a9df
22ea8c6b43a13468dcf268de722cb7297c7c5e849ce7c11e06152d75cbb18549
63ea051e21b9d04fda791be68364331980562cd92d3202f91c93aa4e92176e3a
bc52d9f9fe6efa5d700f25d4f3aefb77f5095ae73134386a7a255127ce5ab4bb
77ca37ac372a16a42523dcd02c08db7cf3ad7da97851d8d51431c2417aeb607c
ef9ca70a22cfd7b6f05d384b3e009ec2c9d24ea278c621143572f15dc7c5b8ff
59d60a8d32643dc007b51a4d0449ce59f64ce459196d132faff73ddc70709189
1eca8f2c70eb317cca85a8f9acbbe559a833888986dd164a271f3b944016a036
c9f144850a168ab2a3bfb523efc3658715f32e62273c6a780b8c05f81407b574
5497ceb82985a4cd871e3daa24a8c941d5c4e1b6dbf1838b0ce5e8ea96103cc0
821065c8b3d6d384c8e5a3662a25f36be1db6c3185a3d2b88857ea6805d42385
327556f657b4e98659665e4e6489c5116946949e4a93a14b36094405e10d41b7
709808873dc1058aa02a127ff75de629a287eee87a1cdd77737c982bb85b6635
e67e30d3f59e2379c1196cfbd2953b306b8803839c3560b72058a2531b2318c7
c22006b8cfee1c31c88f3a5cd0133660bb0cb90fa4ae232c6714123d671cd138
351a05f382a95b8bbb352108d4b087de7043b5dfe9bbaaaa38083fe26964e3af
a3ea3edb63034d1e4b859ee400268a6cfe20e004df82ba1c4a9c7cb8854baf66
993ad7becbf4877328df340935faa610c770e1488408c55f3111fa20598abae8
b89bafeb3af2b586d760e33fc3c796c166ff9750a317339b9e006a5d7e390ffc
8d37a2d57d192b83ee4bbdeba647befa7a596a1c14ad8e9acebe52859b9588e7
cdf741b231669ff22fe0bfc468793d1867113cc2ae0f729a92bf5c68a6a754a7
cd347448366eb08d047f8364106476625406efda6fdc985afb75562da7cdbfdb
c1d10ef38639ba1423c17aaf16ccc55303f62251da03e9c7d81beea09aeee8ce
d9f2411a77e689fd2c5657bef78df611472a2db166864df71f26921d632f4729
";
