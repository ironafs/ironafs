// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pinned HMAC-SHA-256 generation cases through the public purpose API.

use ironafs_crypto::opaque_reference_hmac::{Key, Wipe, compute};

use super::hmac_vectors::{erase, streaming};
use super::support::{CorpusFile, IntegrityError, MacCase, decode_hex};

mod reader;
use reader::{Invalid, Reader};

const FILE: CorpusFile = CorpusFile {
    path: "tests/conformance/wycheproof-hmac-sha256/hmac_sha256_test.json",
    manifest: "tests/conformance/wycheproof-hmac-sha256/SOURCE.md",
    sha256: "2d201cfa61d1bf95e6f5d07d96634b4a348b31e8eaa277ad7c8d09677b7a743f",
    run: 54,
    skip: 120,
    inventory: &[
        "run ids: 1-27,82-108",
        "verification-only ids: 28-81,109-162",
        "key-width ids: 163-174",
    ],
};

#[derive(Debug, PartialEq, Eq)]
enum Disposition {
    Generate,
    VerificationOnly,
    OtherKeyWidth,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Inventory {
    generate: Vec<MacCase>,
    verification_only: Vec<usize>,
    other_key_width: Vec<usize>,
}

struct Group {
    key_bits: usize,
    tag_bits: usize,
    first: usize,
    last: usize,
}

const GROUPS: [Group; 6] = [
    Group {
        key_bits: 256,
        tag_bits: 256,
        first: 1,
        last: 81,
    },
    Group {
        key_bits: 256,
        tag_bits: 128,
        first: 82,
        last: 162,
    },
    Group {
        key_bits: 128,
        tag_bits: 256,
        first: 163,
        last: 165,
    },
    Group {
        key_bits: 128,
        tag_bits: 128,
        first: 166,
        last: 168,
    },
    Group {
        key_bits: 520,
        tag_bits: 256,
        first: 169,
        last: 171,
    },
    Group {
        key_bits: 520,
        tag_bits: 128,
        first: 172,
        last: 174,
    },
];

fn parse(bytes: &[u8]) -> Result<Inventory, Invalid> {
    let mut reader = Reader::new(core::str::from_utf8(bytes).map_err(|_| Invalid::Syntax)?);
    reader.punct('{')?;
    reader.field("algorithm")?;
    reader.value("HMACSHA256")?;
    reader.next_field("schema")?;
    reader.value("mac_test_schema_v1.json")?;
    reader.next_field("numberOfTests")?;
    if reader.number()? != 174 {
        return Err(Invalid::Inventory);
    }
    reader.next_field("header")?;
    reader.array(2, |reader| reader.string().map(|_| ()))?;
    reader.next_field("notes")?;
    read_notes(&mut reader)?;
    reader.next_field("testGroups")?;
    let mut inventory = Inventory::default();
    let mut groups = GROUPS.iter();
    reader.array(GROUPS.len(), |reader| {
        read_group(
            reader,
            groups.next().ok_or(Invalid::Inventory)?,
            &mut inventory,
        )
    })?;
    reader.end_object()?;
    reader.finish()?;
    if !inventory
        .generate
        .iter()
        .map(|case| case.id)
        .eq((1..=27).chain(82..=108))
        || !inventory
            .verification_only
            .iter()
            .copied()
            .eq((28..=81).chain(109..=162))
        || !inventory.other_key_width.iter().copied().eq(163..=174)
    {
        return Err(Invalid::Inventory);
    }
    Ok(inventory)
}

fn read_notes(reader: &mut Reader<'_>) -> Result<(), Invalid> {
    reader.punct('{')?;
    reader.field("ModifiedTag")?;
    read_note(reader, "AUTH_BYPASS")?;
    reader.next_field("Pseudorandom")?;
    read_note(reader, "FUNCTIONALITY")?;
    reader.end_object()
}

fn read_note(reader: &mut Reader<'_>, bug_type: &str) -> Result<(), Invalid> {
    reader.punct('{')?;
    reader.field("bugType")?;
    reader.value(bug_type)?;
    reader.next_field("description")?;
    reader.string()?;
    reader.end_object()
}

fn read_group(
    reader: &mut Reader<'_>,
    group: &Group,
    inventory: &mut Inventory,
) -> Result<(), Invalid> {
    reader.punct('{')?;
    reader.field("type")?;
    reader.value("MacTest")?;
    reader.next_field("source")?;
    reader.punct('{')?;
    reader.field("name")?;
    reader.value("google-wycheproof")?;
    reader.next_field("version")?;
    reader.value("0.9")?;
    reader.end_object()?;
    reader.next_field("keySize")?;
    if reader.number()? != group.key_bits {
        return Err(Invalid::Length);
    }
    reader.next_field("tagSize")?;
    if reader.number()? != group.tag_bits {
        return Err(Invalid::Length);
    }
    reader.next_field("tests")?;
    let mut ids = group.first..=group.last;
    reader.array(ids.clone().count(), |reader| {
        let (case, disposition) = read_case(reader, group)?;
        if ids.next() != Some(case.id) {
            return Err(Invalid::Inventory);
        }
        match disposition {
            Disposition::Generate => inventory.generate.push(case),
            Disposition::VerificationOnly => inventory.verification_only.push(case.id),
            Disposition::OtherKeyWidth => inventory.other_key_width.push(case.id),
        }
        Ok(())
    })?;
    reader.end_object()
}

fn read_case(reader: &mut Reader<'_>, group: &Group) -> Result<(MacCase, Disposition), Invalid> {
    reader.punct('{')?;
    reader.field("tcId")?;
    let id = reader.number()?;
    reader.next_field("comment")?;
    reader.string()?;
    reader.next_field("flags")?;
    reader.punct('[')?;
    let flag = reader.string()?;
    reader.punct(']')?;
    reader.next_field("key")?;
    let key = decode_hex(reader.string()?).ok_or(Invalid::Hex)?;
    reader.next_field("msg")?;
    let message = decode_hex(reader.string()?).ok_or(Invalid::Hex)?;
    reader.next_field("tag")?;
    let tag = decode_hex(reader.string()?).ok_or(Invalid::Hex)?;
    if key.len() != group.key_bits / 8 || tag.len() != group.tag_bits / 8 {
        return Err(Invalid::Length);
    }
    reader.next_field("result")?;
    let disposition = match (flag, reader.string()?) {
        ("ModifiedTag", "invalid") => Disposition::VerificationOnly,
        ("Pseudorandom", "valid") if group.key_bits == 256 => Disposition::Generate,
        ("Pseudorandom", "valid") => Disposition::OtherKeyWidth,
        _ => return Err(Invalid::Disposition),
    };
    reader.end_object()?;
    Ok((
        MacCase {
            id,
            key,
            message,
            tag,
        },
        disposition,
    ))
}

#[test]
fn wycheproof_integrity_and_inventory() {
    let inventory = verified_inventory();
    assert_eq!(
        (
            inventory.generate.len(),
            inventory.verification_only.len(),
            inventory.other_key_width.len()
        ),
        (54, 108, 12)
    );
    assert_eq!(
        inventory
            .generate
            .iter()
            .filter(|case| case.tag.len() == 16)
            .count(),
        27
    );
    assert_eq!(
        inventory
            .generate
            .iter()
            .filter(|case| case.tag.len() == 32)
            .count(),
        27
    );
}

#[test]
fn wycheproof_changed_file_and_manifest_fail_integrity() {
    let (manifest, mut bytes) = FILE.read();
    bytes[0] ^= 1;
    assert_eq!(FILE.verify(&manifest, &bytes), Err(IntegrityError::Digest));
    bytes[0] ^= 1;
    let wrong = manifest.replace("run 54  skip 120", "run 55  skip 119");
    assert_eq!(FILE.verify(&wrong, &bytes), Err(IntegrityError::Manifest));
    let wrong = manifest.replace("run ids: 1-27,82-108", "run ids: 2-28,82-108");
    assert_eq!(FILE.verify(&wrong, &bytes), Err(IntegrityError::Manifest));
    let wrong = manifest.replace(FILE.sha256, &"0".repeat(64));
    assert_eq!(FILE.verify(&wrong, &bytes), Err(IntegrityError::Manifest));
}

#[test]
fn wycheproof_parser_rejects_schema_encoding_and_inventory_changes() {
    let (_, bytes) = FILE.read();
    let text = core::str::from_utf8(&bytes).unwrap();
    let generation_flag = "\"flags\": [\n            \"Pseudorandom\"\n          ]";
    let verification_flag = "\"flags\": [\n            \"ModifiedTag\"\n          ]";
    for (from, to, invalid) in [
        (
            "\"algorithm\": \"HMACSHA256\"",
            "\"algorithm\": \"HMACSHA512\"",
            Invalid::Profile,
        ),
        ("mac_test_schema_v1.json", "unknown.json", Invalid::Profile),
        (
            "\"numberOfTests\": 174",
            "\"numberOfTests\": 173",
            Invalid::Inventory,
        ),
        ("\"tcId\": 1,", "\"tcId\": 01,", Invalid::Syntax),
        ("\"tcId\": 1,", "\"tcId\": 1, \"tcId\": 1,", Invalid::Field),
        ("\"tcId\": 2,", "\"tcId\": 1,", Invalid::Inventory),
        ("\"tcId\": 2,", "\"tcId\": 175,", Invalid::Inventory),
        (
            "\"comment\": \"empty message\"",
            "\"extra\": \"empty message\"",
            Invalid::Field,
        ),
        (
            "\"comment\": \"empty message\"",
            "\"comment\": \"\\q\"",
            Invalid::Syntax,
        ),
        ("\"msg\": \"\"", "\"msg\": \"f\"", Invalid::Hex),
        ("\"msg\": \"\"", "\"msg\": \"ffGG\"", Invalid::Hex),
        ("\"keySize\": 256", "\"keySize\": 255", Invalid::Length),
        (
            "\"result\": \"valid\"",
            "\"result\": \"acceptable\"",
            Invalid::Disposition,
        ),
        (
            generation_flag,
            "\"flags\": [\"Unclassified\"]",
            Invalid::Disposition,
        ),
    ] {
        assert!(text.contains(from), "{from}");
        assert_eq!(
            parse(text.replacen(from, to, 1).as_bytes()),
            Err(invalid),
            "{from}"
        );
    }
    assert_eq!(
        parse(format!("{text} false").as_bytes()),
        Err(Invalid::Syntax)
    );
    assert_eq!(parse(&[0xff]), Err(Invalid::Syntax));

    let (prefix, tag) = text.split_once("\"tag\": \"").unwrap();
    let truncated_tag = format!("{prefix}\"tag\": \"{}", tag.get(2..).unwrap());
    assert_eq!(parse(truncated_tag.as_bytes()), Err(Invalid::Length));

    let (prefix, first) = text
        .split_once("        {\n          \"tcId\": 1,")
        .unwrap();
    let (_, tail) = first
        .split_once("        {\n          \"tcId\": 2,")
        .unwrap();
    let missing_id = format!("{prefix}        {{\n          \"tcId\": 2,{tail}");
    assert_eq!(parse(missing_id.as_bytes()), Err(Invalid::Inventory));

    // Swap the dispositions at IDs 1 and 28. Overall counts still agree.
    let swapped = text
        .replacen(generation_flag, verification_flag, 1)
        .replacen("\"result\": \"valid\"", "\"result\": \"invalid\"", 1);
    let (first, from_28) = swapped.split_once("\"tcId\": 28,").unwrap();
    let swapped = format!(
        "{first}\"tcId\": 28,{}",
        from_28
            .replacen(verification_flag, generation_flag, 1)
            .replacen("\"result\": \"invalid\"", "\"result\": \"valid\"", 1)
    );
    assert_eq!(parse(swapped.as_bytes()), Err(Invalid::Inventory));
}

#[test]
fn wycheproof_runner_refuses_one_changed_expected_byte() {
    let mut cases = verified_inventory().generate;
    for tag_len in [16, 32] {
        let case = cases
            .iter_mut()
            .find(|case| case.tag.len() == tag_len)
            .unwrap();
        let mut actual = [0; 32];
        actual[..tag_len].copy_from_slice(&case.tag);
        assert!(case.matches_tag(&actual));
        case.tag[0] ^= 1;
        assert!(!case.matches_tag(&actual));
    }
}

#[test]
fn wycheproof_generation_vectors_match_both_public_modes() {
    let rows = verified_inventory().generate;
    let mut one_shot = Vec::new();
    let mut streamed = Vec::new();
    for case in rows {
        let mut bytes = case.key.clone();
        let key = Key::new(&mut bytes, Wipe::new(erase)).unwrap();
        assert_eq!(bytes, [0; 32], "case {} handover", case.id);
        if !case.matches_tag(compute(&key, &case.message).unwrap().as_bytes()) {
            one_shot.push(case.id);
        }
        let mut bytes = case.key.clone();
        let key = Key::new(&mut bytes, Wipe::new(erase)).unwrap();
        assert_eq!(bytes, [0; 32], "case {} handover", case.id);
        if !case.matches_tag(streaming(&key, &case.message).unwrap().as_bytes()) {
            streamed.push(case.id);
        }
    }
    assert_eq!(
        (one_shot, streamed),
        (vec![], vec![]),
        "Wycheproof generation tag mismatches (one-shot, streaming)"
    );
}

#[track_caller]
fn verified_inventory() -> Inventory {
    let (_, bytes) = FILE.read();
    parse(&bytes).unwrap()
}
