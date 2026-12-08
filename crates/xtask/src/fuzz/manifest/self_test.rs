// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `check-fuzz-manifest --self-test`: proves, on planted git repositories,
//! that the judgement the real run uses passes a registry that reconciles
//! and fails each way one can drift: every refused registry line, every
//! numbered check of the design (crates, decoders, their sources, sites,
//! ADR 0008's appendix, targets, binaries, seeds and bounds), and a fuzz
//! manifest it cannot read.

use std::io::Write;
use std::path::Path;

use super::{CHECK, Gap, Violation, check};
use crate::Error;
use crate::fixture::{self, write_file};
use crate::fuzz::registry::Refusal;

/// The planted workspace's members.
const MEMBERS: &[&str] = &["alpha", "ironafs-os", "quiet", "tools"];

const REGISTRY: &str = "fuzz/decoders.tsv";
const MANIFEST: &str = "fuzz/Cargo.toml";
const SOURCE: &str = "crates/alpha/src/lib.rs";
const SITES: &str = "crates/ironafs-os/sites.json";
const ADR: &str = "docs/adr/0008-os-validator-fuzz-targets.md";

const PLANTED_REGISTRY: &str = "# A planted registry.\n\
crate\talpha\tdecoders\n\
crate\tironafs-os\tsites\n\
crate\tquiet\tnone\tNo decoder.\n\
crate\ttools\ttooling\tRepository automation.\n\
decoder\talpha\tcrates/alpha/src/lib.rs\tdecode\talpha_decode\n\
site\tlinux-clock\tironafs-os_clock\n\
site\tmem-wipe\tnone\tWrites zeros locally (`zero`).\n\
target\talpha_decode\tcap\t4\n\
target\tironafs-os_clock\tfixed_width\t3\n";

const PLANTED_MANIFEST: &str = "[package]\nname = \"planted-fuzz\"\nautobins = false\n\n\
[[bin]]\nname = \"alpha_decode\"\npath = \"fuzz_targets/alpha_decode.rs\"\n\n\
[[bin]]\nname = \"ironafs-os_clock\"\npath = \"fuzz_targets/ironafs-os_clock.rs\"\n";

const PLANTED_SITES: &str = r#"{"rows": [
{"row": 1, "id": "linux-clock", "targets": "", "foreign_item": "", "linked_from": "", "declared": "", "blocks": "", "status": {"x86_64-unknown-linux-gnu": "implemented"}},
{"row": 2, "id": "darwin-clock", "targets": "", "foreign_item": "", "linked_from": "", "declared": "", "blocks": "", "status": {"aarch64-apple-darwin": "approved"}},
{"row": 3, "id": "mem-wipe", "targets": "", "foreign_item": "", "linked_from": "", "declared": "", "blocks": "", "status": {"x86_64-unknown-linux-gnu": "implemented", "aarch64-apple-darwin": "approved"}}
]}
"#;

const PLANTED_ADR: &str = "# 0008: planted\n\n## Appendix: site rows for #45\n\n\
| Site ID | Classification | Fixture bound | Reason for `none` and pinned code |\n\
|---|---|---|---|\n\
| `linux-clock` | `ironafs-os_clock` | `fixed_width 3` | |\n\
| `mem-wipe` | `none` | — | Writes zeros locally (`zero`). |\n";

/// Writes the passing tree under `dir`.
fn plant(dir: &Path) -> Result<(), Error> {
    write_file(&dir.join(REGISTRY), PLANTED_REGISTRY)?;
    write_file(&dir.join(MANIFEST), PLANTED_MANIFEST)?;
    write_file(&dir.join(SOURCE), "pub fn decode(bytes: &[u8]) {}\n")?;
    write_file(&dir.join(SITES), PLANTED_SITES)?;
    write_file(&dir.join(ADR), PLANTED_ADR)?;
    write_file(&dir.join("fuzz/fuzz_targets/alpha_decode.rs"), "// alpha\n")?;
    write_file(
        &dir.join("fuzz/fuzz_targets/ironafs-os_clock.rs"),
        "// clock\n",
    )?;
    write_file(&dir.join("fuzz/seeds/alpha_decode/four"), "four")?;
    write_file(&dir.join("fuzz/seeds/alpha_decode/five"), "five!")?;
    write_file(&dir.join("fuzz/seeds/alpha_decode/empty"), "")?;
    write_file(&dir.join("fuzz/seeds/ironafs-os_clock/three"), "333")
}

/// Replaces the one `from` in the planted `file` with `to`; a stale plant
/// whose `from` is gone fails the self-test rather than passing silently.
fn edit(dir: &Path, file: &str, from: &str, to: &str) -> Result<(), Error> {
    let path = dir.join(file);
    let text =
        std::fs::read_to_string(&path).map_err(Error::path_io("read planted file", &path))?;
    if text.matches(from).count() != 1 {
        return Err(Error::self_test(
            CHECK,
            "a planted edit whose text is not in its file exactly once",
            vec![format!("{file}: {from:?}")],
        ));
    }
    write_file(&path, &text.replacen(from, to, 1))
}

/// Appends `line` to the planted registry.
fn add_row(dir: &Path, line: &str) -> Result<(), Error> {
    let path = dir.join(REGISTRY);
    let mut text =
        std::fs::read_to_string(&path).map_err(Error::path_io("read planted file", &path))?;
    text.push_str(line);
    text.push('\n');
    write_file(&path, &text)
}

fn remove(dir: &Path, file: &str) -> Result<(), Error> {
    let path = dir.join(file);
    std::fs::remove_file(&path).map_err(Error::path_io("remove planted file", &path))
}

/// When a planted change is made: before git's index takes the tree, or
/// after, so the working tree differs from it.
#[derive(Clone, Copy)]
enum When {
    Before,
    After,
}

/// A planted case: the change, the members, and the violation it must
/// produce among those found.
struct Case {
    name: &'static str,
    when: When,
    change: fn(&Path) -> Result<(), Error>,
    members: &'static [&'static str],
    expect: fn(&Violation) -> bool,
}

fn refused(found: &Violation, line: usize, refusal: Refusal) -> bool {
    matches!(found, Violation::Registry(refused) if refused.line == line && refused.refusal == refusal)
}

/// The line a row appended to the planted registry gets.
const ADDED: usize = 11;

const CASES: &[Case] = &[
    // Section 1: each refused registry line.
    Case {
        name: "a row of an unknown kind",
        when: When::Before,
        change: |dir| add_row(dir, "decoders\talpha\tdecoders"),
        members: MEMBERS,
        expect: |found| refused(found, ADDED, Refusal::UnknownKind),
    },
    Case {
        name: "a row with the wrong number of fields",
        when: When::Before,
        change: |dir| add_row(dir, "target\tbeta_decode\tcap"),
        members: MEMBERS,
        expect: |found| refused(found, ADDED, Refusal::FieldCount),
    },
    Case {
        name: "a row with an empty field",
        when: When::Before,
        change: |dir| add_row(dir, "decoder\talpha\t\tparse\talpha_decode"),
        members: MEMBERS,
        expect: |found| refused(found, ADDED, Refusal::EmptyField),
    },
    Case {
        name: "a row with a trailing empty field",
        when: When::Before,
        change: |dir| add_row(dir, "crate\tbeta\tnone\t"),
        members: MEMBERS,
        expect: |found| refused(found, ADDED, Refusal::EmptyField),
    },
    Case {
        name: "a field with a stray space",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "crate\tquiet\tnone", "crate\tquiet \tnone"),
        members: MEMBERS,
        expect: |found| refused(found, 4, Refusal::Space),
    },
    Case {
        name: "an unknown crate classification",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "tools\ttooling", "tools\ttool"),
        members: MEMBERS,
        expect: |found| refused(found, 5, Refusal::Classification),
    },
    Case {
        name: "a none crate without its reason",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "none\tNo decoder.", "none"),
        members: MEMBERS,
        expect: |found| refused(found, 4, Refusal::MissingReason),
    },
    Case {
        name: "a tooling crate without its reason",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "tooling\tRepository automation.", "tooling"),
        members: MEMBERS,
        expect: |found| refused(found, 5, Refusal::MissingReason),
    },
    Case {
        name: "a none site without its reason",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "none\tWrites zeros locally (`zero`).",
                "none",
            )
        },
        members: MEMBERS,
        expect: |found| refused(found, 8, Refusal::MissingReason),
    },
    Case {
        name: "a reason on a decoders crate",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "alpha\tdecoders",
                "alpha\tdecoders\tIt decodes.",
            )
        },
        members: MEMBERS,
        expect: |found| refused(found, 2, Refusal::UnexpectedReason),
    },
    Case {
        name: "a reason on a site with a target",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "ironafs-os_clock\n",
                "ironafs-os_clock\tIt is.\n",
            )
        },
        members: MEMBERS,
        expect: |found| refused(found, 7, Refusal::UnexpectedReason),
    },
    Case {
        name: "an unknown bound kind",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "cap\t4", "max_len\t4"),
        members: MEMBERS,
        expect: |found| refused(found, 9, Refusal::BoundKind),
    },
    Case {
        name: "a bound of zero",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "cap\t4", "cap\t0"),
        members: MEMBERS,
        expect: |found| refused(found, 9, Refusal::BoundValue),
    },
    Case {
        name: "a bound over 2^32",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "cap\t4", "cap\t4294967297"),
        members: MEMBERS,
        expect: |found| refused(found, 9, Refusal::BoundValue),
    },
    Case {
        name: "a duplicate key",
        when: When::Before,
        change: |dir| add_row(dir, "target\talpha_decode\tfixed_width\t4"),
        members: MEMBERS,
        expect: |found| refused(found, ADDED, Refusal::Duplicate { first: 9 }),
    },
    // Item 1.
    Case {
        name: "a workspace member without a crate row",
        when: When::Before,
        change: |_| Ok(()),
        members: &["alpha", "beta", "ironafs-os", "quiet", "tools"],
        expect: |found| matches!(found, Violation::CrateWithoutRow { member } if member == "beta"),
    },
    Case {
        name: "a crate row naming no workspace member",
        when: When::Before,
        change: |dir| add_row(dir, "crate\tghost\tnone\tGone."),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::CrateNotMember { line: ADDED, .. }),
    },
    // Item 2.
    Case {
        name: "a decoders crate without a decoder row",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "quiet\tnone\tNo decoder.", "quiet\tdecoders"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::NoDecoder { krate } if krate == "quiet"),
    },
    Case {
        name: "a decoder row of a crate not classified decoders",
        when: When::Before,
        change: |dir| {
            add_row(
                dir,
                "decoder\tquiet\tcrates/quiet/src/lib.rs\tdecode\tquiet_decode",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderCrate { line: ADDED, .. }),
    },
    Case {
        name: "no crate classified sites",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "ironafs-os\tsites",
                "ironafs-os\tnone\tMoved.",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::SitesCrate { found } if found.is_empty()),
    },
    Case {
        name: "a second crate classified sites",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "tools\ttooling\tRepository automation.",
                "tools\tsites",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::SitesCrate { found } if found.len() == 2),
    },
    // Item 3.
    Case {
        name: "a decoder source that git does not track",
        when: When::After,
        change: |dir| {
            write_file(&dir.join("crates/alpha/src/new.rs"), "pub fn decode() {}\n")?;
            edit(dir, REGISTRY, "src/lib.rs", "src/new.rs")
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderPath { line: 6, .. }),
    },
    Case {
        name: "a decoder source changed in the working tree",
        when: When::After,
        change: |dir| write_file(&dir.join(SOURCE), "pub fn decode(bytes: &[u8]) { }\n"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderPath { line: 6, .. }),
    },
    Case {
        name: "a decoder source outside its crate's src/",
        when: When::Before,
        change: |dir| {
            write_file(&dir.join("crates/quiet/src/lib.rs"), "pub fn decode() {}\n")?;
            edit(
                dir,
                REGISTRY,
                "crates/alpha/src/lib.rs",
                "crates/quiet/src/lib.rs",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderPath { line: 6, .. }),
    },
    Case {
        name: "a decoder source that climbs out of its crate's src/",
        when: When::Before,
        change: |dir| {
            write_file(&dir.join("crates/quiet/src/lib.rs"), "pub fn decode() {}\n")?;
            edit(
                dir,
                REGISTRY,
                "crates/alpha/src/lib.rs",
                "crates/alpha/src/../../quiet/src/lib.rs",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderPath { line: 6, .. }),
    },
    Case {
        name: "a decoder item the source does not declare",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "\tdecode\t", "\tparse\t"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderItem { line: 6, item, .. } if item == "parse"),
    },
    Case {
        name: "a decoder item that is private",
        when: When::Before,
        change: |dir| write_file(&dir.join(SOURCE), "fn decode(bytes: &[u8]) {}\n"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderItem { line: 6, .. }),
    },
    Case {
        name: "a decoder item that is a trait declaration",
        when: When::Before,
        change: |dir| {
            write_file(
                &dir.join(SOURCE),
                "pub trait Decode {\n    fn decode(bytes: &[u8]);\n}\n",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderItem { line: 6, .. }),
    },
    Case {
        name: "an associated decoder named only by a different impl",
        when: When::Before,
        change: |dir| {
            edit(dir, REGISTRY, "\tdecode\t", "\tDecoder::decode\t")?;
            write_file(
                &dir.join(SOURCE),
                "impl Decoder {}\nimpl Other {\n    pub(super) fn decode(bytes: &[u8]) {}\n}\n",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::DecoderItem { line: 6, item, .. } if item == "Decoder::decode"),
    },
    // Item 4.
    Case {
        name: "an implemented site without a site row",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "site\tmem-wipe\tnone\tWrites zeros locally (`zero`).\n",
                "",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::SiteWithoutRow { id } if id == "mem-wipe"),
    },
    Case {
        name: "a site row naming an approved-only site",
        when: When::Before,
        change: |dir| add_row(dir, "site\tdarwin-clock\tnone\tNot yet."),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::SiteNotImplemented { line: ADDED, .. }),
    },
    Case {
        name: "a site list that cannot be read",
        when: When::Before,
        change: |dir| write_file(&dir.join(SITES), "{\"rows\": 1}\n"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::SiteList(_)),
    },
    // Item 4a.
    Case {
        name: "a none reason that differs from the appendix's",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "locally (`zero`).", "locally."),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::AppendixMismatch { id, .. } if id == "mem-wipe"),
    },
    Case {
        name: "a site classified otherwise than the appendix says",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "site\tlinux-clock\tironafs-os_clock",
                "site\tlinux-clock\tnone\tNo fixture.",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::AppendixMismatch { id, .. } if id == "linux-clock"),
    },
    Case {
        name: "a site target's bound that differs from the appendix's",
        when: When::Before,
        change: |dir| {
            edit(dir, REGISTRY, "fixed_width\t3", "cap\t3")?;
            write_file(&dir.join("fuzz/seeds/ironafs-os_clock/four"), "4444")
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::AppendixMismatch { id, .. } if id == "linux-clock"),
    },
    Case {
        name: "an appendix site with no site row",
        when: When::Before,
        change: |dir| {
            let path = dir.join(ADR);
            let mut text = PLANTED_ADR.to_owned();
            text.push_str("| `linux-udp6` | `none` | — | Opens a socket. |\n");
            write_file(&path, &text)
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::AppendixMismatch { id, .. } if id == "linux-udp6"),
    },
    Case {
        name: "a site row with no appendix row",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                ADR,
                "| `mem-wipe` | `none` | — | Writes zeros locally (`zero`). |\n",
                "",
            )
        },
        members: MEMBERS,
        expect: |found| {
            matches!(found, Violation::AppendixMismatch { id, what }
                if id == "mem-wipe" && what == "it is not in the appendix")
        },
    },
    Case {
        name: "an appendix row of three columns",
        when: When::Before,
        change: |dir| edit(dir, ADR, "`fixed_width 3` | |", "`fixed_width 3` |"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Appendix(_)),
    },
    Case {
        name: "an appendix with a site twice",
        when: When::Before,
        change: |dir| edit(dir, ADR, "| `mem-wipe` |", "| `linux-clock` |"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Appendix(_)),
    },
    // Item 5.
    Case {
        name: "a decoder row whose target is not registered",
        when: When::Before,
        change: |dir| edit(dir, REGISTRY, "decode\talpha_decode", "decode\talpha_other"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::UnregisteredTarget { line: 6, .. }),
    },
    Case {
        name: "a site row whose target is not registered",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "linux-clock\tironafs-os_clock",
                "linux-clock\tironafs-os_other",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::UnregisteredTarget { line: 7, .. }),
    },
    Case {
        name: "a decoder row whose target is named for another crate",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "decode\talpha_decode",
                "decode\tironafs-os_clock",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Misnamed { line: 6, .. }),
    },
    Case {
        name: "a site row whose target is not named for the sites crate",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "linux-clock\tironafs-os_clock",
                "linux-clock\talpha_decode",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Misnamed { line: 7, .. }),
    },
    // Item 6.
    Case {
        name: "a [[bin]] without a target row",
        when: When::Before,
        change: |dir| {
            write_file(&dir.join("fuzz/fuzz_targets/alpha_more.rs"), "// more\n")?;
            let mut manifest = PLANTED_MANIFEST.to_owned();
            manifest.push_str(
                "\n[[bin]]\nname = \"alpha_more\"\npath = \"fuzz_targets/alpha_more.rs\"\n",
            );
            write_file(&dir.join(MANIFEST), &manifest)
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::BinWithoutRow { target } if target == "alpha_more"),
    },
    Case {
        name: "a target row naming no [[bin]]",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                MANIFEST,
                "\n[[bin]]\nname = \"alpha_decode\"\npath = \"fuzz_targets/alpha_decode.rs\"\n",
                "",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::RowWithoutBin { line: 9, .. }),
    },
    Case {
        name: "a registered target no decoder or site row names",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                REGISTRY,
                "decode\talpha_decode",
                "decode\tironafs-os_clock",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Unpaired { target, rows: 0 } if target == "alpha_decode"),
    },
    Case {
        name: "a registered target two rows name",
        when: When::Before,
        change: |dir| {
            write_file(
                &dir.join(SOURCE),
                "pub fn decode(bytes: &[u8]) {}\npub fn decode_all(bytes: &[u8]) {}\n",
            )?;
            add_row(
                dir,
                "decoder\talpha\tcrates/alpha/src/lib.rs\tdecode_all\talpha_decode",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Unpaired { target, rows: 2 } if target == "alpha_decode"),
    },
    // Item 7.
    Case {
        name: "a [[bin]] path that is not fuzz_targets/<target>.rs",
        when: When::Before,
        change: |dir| {
            write_file(&dir.join("fuzz/src/alpha.rs"), "// alpha\n")?;
            edit(
                dir,
                MANIFEST,
                "fuzz_targets/alpha_decode.rs",
                "src/alpha.rs",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::BinPath { target, .. } if target == "alpha_decode"),
    },
    Case {
        name: "a target source changed in the working tree",
        when: When::After,
        change: |dir| {
            write_file(
                &dir.join("fuzz/fuzz_targets/alpha_decode.rs"),
                "// changed\n",
            )
        },
        members: MEMBERS,
        expect: |found| matches!(found, Violation::BinPath { target, .. } if target == "alpha_decode"),
    },
    Case {
        name: "a registered target with no tracked seed",
        when: When::Before,
        change: |dir| remove(dir, "fuzz/seeds/ironafs-os_clock/three"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Fuzz(crate::fuzz::Violation::NoSeeds { target }) if target == "ironafs-os_clock"),
    },
    Case {
        name: "an untracked seed",
        when: When::After,
        change: |dir| write_file(&dir.join("fuzz/seeds/alpha_decode/stray"), "four"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Fuzz(crate::fuzz::Violation::UntrackedSeed { target, .. }) if target == "alpha_decode"),
    },
    Case {
        name: "a seed directory named for no target",
        when: When::Before,
        change: |dir| write_file(&dir.join("fuzz/seeds/ghost/one"), "one"),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::StraySeeds { name } if name == "ghost"),
    },
    Case {
        name: "a fuzz manifest whose target name cannot be read",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                MANIFEST,
                "name = \"alpha_decode\"",
                "name = alpha_decode",
            )
        },
        members: MEMBERS,
        expect: |found| {
            matches!(
                found,
                Violation::Fuzz(crate::fuzz::Violation::UnreadableTarget { line: 6 })
            )
        },
    },
    Case {
        name: "a fuzz manifest whose target path cannot be read",
        when: When::Before,
        change: |dir| {
            edit(
                dir,
                MANIFEST,
                "path = \"fuzz_targets/alpha_decode.rs\"\n",
                "",
            )
        },
        members: MEMBERS,
        expect: |found| {
            matches!(
                found,
                Violation::Fuzz(crate::fuzz::Violation::UnreadablePath { line: 5 })
            )
        },
    },
    Case {
        name: "a fuzz manifest that lets Cargo find targets of its own",
        when: When::Before,
        change: |dir| edit(dir, MANIFEST, "autobins = false\n", ""),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Fuzz(crate::fuzz::Violation::AutoBins)),
    },
    // Item 8.
    Case {
        name: "a cap with no seed of exactly N bytes",
        when: When::Before,
        change: |dir| remove(dir, "fuzz/seeds/alpha_decode/four"),
        members: MEMBERS,
        expect: |found| {
            matches!(
                found,
                Violation::Bound {
                    gap: Gap::NoSeedOf(4),
                    ..
                }
            )
        },
    },
    Case {
        name: "a cap with no seed of exactly N+1 bytes",
        when: When::Before,
        change: |dir| remove(dir, "fuzz/seeds/alpha_decode/five"),
        members: MEMBERS,
        expect: |found| {
            matches!(
                found,
                Violation::Bound {
                    gap: Gap::NoSeedOf(5),
                    ..
                }
            )
        },
    },
    Case {
        name: "a cap with a seed longer than N+1 bytes",
        when: When::Before,
        change: |dir| write_file(&dir.join("fuzz/seeds/alpha_decode/six"), "sixsix"),
        members: MEMBERS,
        expect: |found| {
            matches!(
                found,
                Violation::Bound {
                    gap: Gap::LongerThan(5),
                    ..
                }
            )
        },
    },
    Case {
        name: "a fixed width with no seed of exactly N bytes",
        when: When::Before,
        change: |dir| write_file(&dir.join("fuzz/seeds/ironafs-os_clock/three"), "22"),
        members: MEMBERS,
        expect: |found| {
            matches!(
                found,
                Violation::Bound {
                    gap: Gap::NoSeedOf(3),
                    ..
                }
            )
        },
    },
    Case {
        name: "a fixed width with a seed longer than N bytes",
        when: When::Before,
        change: |dir| write_file(&dir.join("fuzz/seeds/ironafs-os_clock/four"), "4444"),
        members: MEMBERS,
        expect: |found| {
            matches!(
                found,
                Violation::Bound {
                    gap: Gap::LongerThan(3),
                    ..
                }
            )
        },
    },
    Case {
        name: "a registry that cannot be read",
        when: When::Before,
        change: |dir| remove(dir, REGISTRY),
        members: MEMBERS,
        expect: |found| matches!(found, Violation::Unreadable { file, .. } if file == REGISTRY),
    },
];

/// Runs `git` with `args` in `dir`, which must succeed.
fn git(dir: &Path, args: &[&str]) -> Result<(), Error> {
    let status = crate::fuzz::git_in(dir)
        .args(args)
        .stdout(std::process::Stdio::null())
        .status()
        .map_err(Error::io("run git"))?;
    Error::check_status("git in the planted repository", status)
}

/// The judgement on a planted repository under `dir`, `change` made before
/// or after git's index takes the tree.
fn judge(
    dir: &Path,
    when: When,
    change: impl Fn(&Path) -> Result<(), Error>,
    members: &[&str],
) -> Result<Result<super::Census, Vec<Violation>>, Error> {
    fixture::remove_dir(dir)?;
    plant(dir)?;
    if matches!(when, When::Before) {
        change(dir)?;
    }
    git(dir, &["init", "-q"])?;
    git(dir, &["add", "-A"])?;
    if matches!(when, When::After) {
        change(dir)?;
    }
    let members: Vec<String> = members.iter().map(|member| (*member).to_owned()).collect();
    check(dir, &members)
}

/// Runs the self-test, its planted repositories under `target_dir`.
///
/// # Errors
///
/// Returns the first case that did not end as planted.
pub(super) fn run(target_dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    let root = fixture::fresh_dir(target_dir, CHECK)?;
    let result = run_cases(&root, output);
    fixture::remove_dir(&root)?;
    result
}

fn run_cases(root: &Path, output: &mut impl Write) -> Result<(), Error> {
    let mut report = |line: String| {
        writeln!(output, "{line}").map_err(Error::io("report check-fuzz-manifest self-test"))
    };
    let dir = root.join("planted");
    let clean = "a registry that reconciles with its planted repository";
    match judge(&dir, When::Before, |_| Ok(()), MEMBERS)? {
        Ok(_) => report(format!("passed: {clean}"))?,
        Err(found) => {
            return Err(Error::self_test(
                CHECK,
                clean,
                found.iter().map(ToString::to_string).collect(),
            ));
        }
    }
    let mut missing = Vec::new();
    for (name, item, source) in [
        (
            "a decoder with restricted visibility",
            "decode",
            "pub(super) fn decode(bytes: &[u8]) {}\n",
        ),
        (
            "an associated decoder in an inherent impl",
            "Decoder::decode",
            "impl<'a> Decoder<'a> {\n    pub(crate) fn decode(bytes: &'a [u8]) {}\n}\n",
        ),
    ] {
        let plant_anchor = |dir: &Path| {
            edit(dir, REGISTRY, "\tdecode\t", &format!("\t{item}\t"))?;
            write_file(&dir.join(SOURCE), source)
        };
        match judge(&dir, When::Before, plant_anchor, MEMBERS)? {
            Ok(_) => report(format!("passed: {name}"))?,
            Err(found) => {
                missing.extend(found.iter().map(|violation| format!("{name}: {violation}")));
            }
        }
    }
    if !missing.is_empty() {
        return Err(Error::self_test(
            CHECK,
            "registered decoder anchors",
            missing,
        ));
    }
    for case in CASES {
        match judge(&dir, case.when, case.change, case.members)? {
            Err(found) => match found.iter().find(|violation| (case.expect)(violation)) {
                Some(violation) => report(format!("caught: {}: {violation}", case.name))?,
                None => {
                    return Err(Error::self_test(
                        CHECK,
                        case.name,
                        found.iter().map(ToString::to_string).collect(),
                    ));
                }
            },
            Ok(_) => return Err(Error::self_test(CHECK, case.name, Vec::new())),
        }
    }
    report(format!(
        "{CHECK} --self-test: the clean case passed and all {} planted cases failed as planted",
        CASES.len()
    ))
}
