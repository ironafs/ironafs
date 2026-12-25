// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading `fuzz/decoders.tsv`.

use super::{Bound, Classification, Refusal, Registry, SiteTarget, parse};

const VALID: &str = "# A comment.\n\
                     \n\
                     crate\tone\tdecoders\n\
                     crate\ttwo\tnone\tNo decoder.\n\
                     crate\tthree\ttooling\tRepository automation.\n\
                     crate\tironafs-os\tsites\n\
                     decoder\tone\tcrates/one/src/lib.rs\tdecode\tone_decode\n\
                     site\tlinux-clock\tironafs-os_clock\tcrates/ironafs-os/src/clock.rs\n\
                     site\tmem-wipe\tnone\tWrites zeros (`zero`).\n\
                     target\tone_decode\tcap\t256\n\
                     target\tironafs-os_clock\tfixed_width\t18\n";

fn refusals(text: &str) -> Vec<(usize, Refusal)> {
    match parse(text) {
        Ok(_) => Vec::new(),
        Err(found) => found
            .into_iter()
            .map(|refused| (refused.line, refused.refusal))
            .collect(),
    }
}

#[test]
fn parse_reads_every_kind_of_row() {
    let registry: Registry = parse(VALID).unwrap();
    assert_eq!(registry.crates.len(), 4);
    assert_eq!(registry.crates[0].name, "one");
    assert_eq!(registry.crates[0].class, Classification::Decoders);
    assert_eq!(
        registry.crates[1].class,
        Classification::None("No decoder.".to_owned())
    );
    assert_eq!(
        registry.crates[2].class,
        Classification::Tooling("Repository automation.".to_owned())
    );
    assert_eq!(registry.crates[3].class, Classification::Sites);
    assert_eq!(registry.decoders.len(), 1);
    assert_eq!(registry.decoders[0].line, 7);
    assert_eq!(registry.decoders[0].krate, "one");
    assert_eq!(registry.decoders[0].path, "crates/one/src/lib.rs");
    assert_eq!(registry.decoders[0].item, "decode");
    assert_eq!(registry.decoders[0].target, "one_decode");
    assert_eq!(
        registry.sites[0].target,
        SiteTarget::Target("ironafs-os_clock".to_owned())
    );
    assert_eq!(
        registry.sites[0].validator.as_deref(),
        Some("crates/ironafs-os/src/clock.rs")
    );
    assert_eq!(
        registry.sites[1].target,
        SiteTarget::None("Writes zeros (`zero`).".to_owned())
    );
    assert_eq!(registry.bound("one_decode"), Some(Bound::Cap(256)));
    assert_eq!(
        registry.bound("ironafs-os_clock"),
        Some(Bound::FixedWidth(18))
    );
    assert_eq!(registry.bound("missing"), None);
}

#[test]
fn a_bound_s_engine_limit_is_n_plus_one_for_a_cap_and_n_for_a_fixed_width() {
    assert_eq!(Bound::Cap(256).engine_limit(), 257);
    assert_eq!(Bound::FixedWidth(18).engine_limit(), 18);
    assert_eq!(Bound::Cap(1 << 32).engine_limit(), (1 << 32) + 1);
}

#[test]
fn parse_refuses_every_malformed_row_with_its_line_and_never_skips_one() {
    for (row, refusal) in [
        ("crate\tone", Refusal::FieldCount),
        ("crate\tone\tdecoders\textra\tmore", Refusal::FieldCount),
        ("decoder\tone\tpath\titem", Refusal::FieldCount),
        ("target\tt\tcap", Refusal::FieldCount),
        ("site\tid", Refusal::FieldCount),
        ("decoders\tone\tdecoders", Refusal::UnknownKind),
        ("Crate\tone\tdecoders", Refusal::UnknownKind),
        ("crate\t\tdecoders", Refusal::EmptyField),
        ("crate\tone\tdecoders\t", Refusal::UnexpectedReason),
        ("crate\tone\tnone\t", Refusal::EmptyField),
        ("crate\tone \tdecoders", Refusal::Space),
        ("crate\tone\tnone\t Reason.", Refusal::Space),
        ("crate\tone\tdecoders\r", Refusal::Space),
        (" crate\tone\tdecoders", Refusal::Space),
        ("crate\tone\tsome", Refusal::Classification),
        ("crate\tone\tnone", Refusal::MissingReason),
        ("crate\tone\ttooling", Refusal::MissingReason),
        ("crate\tone\tdecoders\tA reason.", Refusal::UnexpectedReason),
        ("crate\tone\tsites\tA reason.", Refusal::UnexpectedReason),
        ("site\tid\tnone", Refusal::MissingReason),
        ("site\tid\tt", Refusal::FieldCount),
        ("site\tid\tt\t", Refusal::EmptyField),
        ("site\tid\tt\tv.rs\tA reason.", Refusal::FieldCount),
        ("target\tt\tlimit\t5", Refusal::BoundKind),
        ("target\tt\tcap\t0", Refusal::BoundValue),
        ("target\tt\tcap\t4294967297", Refusal::BoundValue),
        ("target\tt\tcap\t+5", Refusal::BoundValue),
        ("target\tt\tcap\t5k", Refusal::BoundValue),
        ("target\tt\tfixed_width\t-1", Refusal::BoundValue),
    ] {
        let text = format!("# first\ncrate\tlater\tdecoders\n{row}\n");
        assert_eq!(refusals(&text), vec![(3, refusal)], "{row:?}");
    }
}

#[test]
fn parse_lists_every_refusal_and_refuses_a_duplicate_key() {
    let text = "crate\tone\tdecoders\n\
                crate\tone\tdecoders\n\
                decoder\tone\tp\ti\tt\n\
                decoder\tone\tp\ti\tu\n\
                decoder\tone\tp\tj\tt\n\
                site\ts\tnone\tR.\n\
                site\ts\tnone\tS.\n\
                target\tt\tcap\t1\n\
                target\tt\tfixed_width\t1\n\
                nonsense\n";
    assert_eq!(
        refusals(text),
        vec![
            (2, Refusal::Duplicate { first: 1 }),
            (4, Refusal::Duplicate { first: 3 }),
            (7, Refusal::Duplicate { first: 6 }),
            (9, Refusal::Duplicate { first: 8 }),
            (10, Refusal::UnknownKind),
        ]
    );
}

#[test]
fn parse_reads_a_site_s_targets_and_refuses_none_beside_one() {
    let registry = parse("site\ts\tt\tt.rs\nsite\ts\tu\tu.rs\n").unwrap();
    let names: Vec<_> = registry.sites.iter().map(|row| row.target.name()).collect();
    assert_eq!(names, ["t", "u"]);
    assert_eq!(
        refusals("site\ts\tt\tt.rs\nsite\ts\tu\tu.rs\nsite\ts\tt\tt.rs\n"),
        [(3, Refusal::Duplicate { first: 1 })]
    );
    let beside = [(2, Refusal::NoneBesideTarget { first: 1 })];
    assert_eq!(refusals("site\ts\tt\tt.rs\nsite\ts\tnone\tR.\n"), beside);
    assert_eq!(refusals("site\ts\tnone\tR.\nsite\ts\tt\tt.rs\n"), beside);
}

#[test]
fn parse_accepts_the_largest_bound() {
    let registry = parse("target\tt\tcap\t4294967296\n").unwrap();
    assert_eq!(registry.bound("t"), Some(Bound::Cap(4_294_967_296)));
}

#[test]
fn a_refusal_names_its_file_and_line() {
    let found = parse("crate\tone\n").unwrap_err();
    assert_eq!(
        found[0].to_string(),
        "fuzz/decoders.tsv:1: a crate row has the wrong number of tab-separated fields"
    );
}
