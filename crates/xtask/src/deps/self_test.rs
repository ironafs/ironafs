// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// Keep whole: the dependency and purpose plants share the check-deps
// self-test entry point and its fixture vocabulary.

//! `check-deps --self-test`: plants each forbidden edge and each forbidden
//! name in a fixture workspace and proves the check fails on it with what
//! was planted, and passes on the clean fixture.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::purpose::{Algorithm, Grant, Purpose, Purposes};
use super::{
    DependencyScope, Rule, THIRD_PARTY, ThirdPartyLists, Violation, check, check_production,
};
use crate::Error;
use crate::fixture::{self, Fixture};
use crate::metadata::Workspace;

mod clock;
mod purpose_grants;

#[cfg(test)]
mod tests;

const CHECK: &str = "check-deps";

const CRYPTO: &str = "ironafs-crypto";
const OTHER: &str = "ironafs-config";
const PURPOSE_SOURCE: &str = "src/fixture_purpose_one.rs";
const ALGORITHM_SOURCE: &str = "src/fixture_algorithm.rs";
const LIBRARY: &str = "mod fixture_algorithm;\npub mod fixture_purpose_one;\n";
const PURPOSE_IMPORTS: &str = "use ironafs_crypto::fixture_purpose_one::*; use ironafs_crypto::r#fixture_purpose_one as w; fn f() { ironafs_crypto::fixture_purpose_one::digest(); }";
const FIXTURE_FUZZ: &str = "[package]\nname = \"fixture-fuzz\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[workspace]\n[[bin]]\nname = \"fixture_digest\"\npath = \"src/main.rs\"\n";
const IT_GRANT: Grant<'_> = Grant {
    manifest: "crates/ironafs-crypto/Cargo.toml",
    target: "it",
    kind: "test",
    root: "crates/ironafs-crypto/tests/it/main.rs",
};
const FUZZ_GRANT: Grant<'_> = Grant {
    manifest: "fuzz/Cargo.toml",
    target: "fixture_digest",
    kind: "bin",
    root: "fuzz/src/main.rs",
};
const FIXTURE_GRANTS: &[Grant<'_>] = &[IT_GRANT, FUZZ_GRANT];
const FIRST_PURPOSE: Purpose<'_> = Purpose {
    module: "fixture_purpose_one",
    file: "crates/ironafs-crypto/src/fixture_purpose_one.rs",
    algorithms: &["fixture_algorithm"],
    storage: &[("Hasher", "state")],
    production: Some("crates/xtask/src/owner.rs"),
    tests: FIXTURE_GRANTS,
};
const FIRST_ALGORITHM: Algorithm<'_> = Algorithm {
    module: "fixture_algorithm",
    file: "crates/ironafs-crypto/src/fixture_algorithm.rs",
    prerequisites: &[],
};
const FIXTURE_TABLE: Purposes<'_> = Purposes {
    purposes: &[FIRST_PURPOSE],
    algorithms: &[FIRST_ALGORITHM],
    joint_tests: &[],
};
const TWO_PURPOSES: Purposes<'_> = Purposes {
    purposes: &[
        FIRST_PURPOSE,
        Purpose {
            module: "fixture_purpose_two",
            file: "crates/ironafs-crypto/src/fixture_purpose_two.rs",
            algorithms: &[],
            storage: &[],
            production: None,
            tests: &[],
        },
    ],
    algorithms: FIXTURE_TABLE.algorithms,
    joint_tests: &[],
};

fn purpose_fixture() -> Fixture {
    let mut fixture = Fixture::default();
    fixture.add_crate(CRYPTO, &[]);
    fixture.add_crate(OTHER, &[]);
    fixture.add_crate("xtask", &[CRYPTO]);
    fixture.file(CRYPTO, "src/lib.rs", Some(LIBRARY));
    fixture.file(
        CRYPTO,
        ALGORITHM_SOURCE,
        Some("pub(crate) fn digest() {}\n"),
    );
    fixture.file(
        CRYPTO,
        PURPOSE_SOURCE,
        Some("pub fn digest() { crate::fixture_algorithm::digest(); }\n"),
    );
    fixture.file(
        CRYPTO,
        "tests/it/main.rs",
        Some("mod helper;\nuse ironafs_crypto::fixture_purpose_one as purpose;\n"),
    );
    fixture.file(
        CRYPTO,
        "tests/it/helper.rs",
        Some("use ironafs_crypto::fixture_purpose_one;\n"),
    );
    fixture.file("xtask", "src/lib.rs", Some("mod owner; mod deps;\n"));
    fixture.file(
        "xtask",
        "src/owner.rs",
        Some("fn run() { ironafs_crypto::fixture_purpose_one::digest(); }\n"),
    );
    fixture.file("xtask", "src/deps.rs", Some("mod purpose;\n"));
    fixture.file(
        "xtask",
        "src/deps/purpose.rs",
        Some("const PURPOSES: &[&str] = &[\"fixture_purpose_one\", \"fixture_algorithm\"];\n"),
    );
    fixture
}

fn algorithm_with_child(fixture: &mut Fixture) {
    fixture.file(
        CRYPTO,
        ALGORITHM_SOURCE,
        Some("#[path = \"child.rs\"] mod child;"),
    );
    fixture.file(CRYPTO, "src/child.rs", Some(""));
}

struct PurposePlant {
    case: &'static str,
    rule: Option<&'static str>,
    plant: fn(&mut Fixture),
}

const PURPOSE_PLANTS: &[PurposePlant] = &[
    PurposePlant {
        case: "c01",
        rule: None,
        plant: |f| {
            f.file(
                CRYPTO,
                "tests/it/main.rs",
                Some(&format!("mod helper; {PURPOSE_IMPORTS}")),
            );
            f.file(CRYPTO, "tests/it/helper.rs", Some(PURPOSE_IMPORTS));
        },
    },
    PurposePlant {
        case: "c02",
        rule: None,
        plant: |f| {
            purpose_fuzz(
                f,
                FIXTURE_FUZZ,
                "#[path = \"../../crates/ironafs-crypto/tests/it/helper.rs\"] mod helper; use ironafs_crypto::fixture_purpose_one; fn main() {}",
            );
        },
    },
    PurposePlant {
        case: "c03",
        rule: None,
        plant: |f| {
            f.file("xtask", "src/owner.rs", Some("struct Owner; impl Owner { fn f() { ironafs_crypto::fixture_purpose_one::digest(); } } fn f<const N: usize>() -> [u8; { N }] where [(); { N }]: Sized { ironafs_crypto::fixture_purpose_one::digest(); [0; N] }"));
        },
    },
    PurposePlant {
        case: "c04",
        rule: None,
        plant: |f| {
            f.file(CRYPTO, PURPOSE_SOURCE, Some("pub struct Hasher { state: crate::fixture_algorithm::State } impl Hasher { fn f() { crate::fixture_algorithm::digest(); } }"));
        },
    },
    PurposePlant {
        case: "c05",
        rule: None,
        plant: |_| {},
    },
    PurposePlant {
        case: "c05/unreached-table",
        rule: Some("N1"),
        plant: |f| {
            f.file("xtask", "src/deps.rs", Some("fn f() {}"));
            f.file(
                "xtask",
                "src/deps/purpose.rs",
                Some("const NOTE: &str = \"fixture_purpose_one\";"),
            );
        },
    },
    PurposePlant {
        case: "c06",
        rule: None,
        plant: |f| {
            f.root_file("clippy.toml", "");
            f.root_file(".github/workflows/ci.yml", "");
            f.file(OTHER, "tests/it/main.rs", Some("const A: &str = include_str!(\"../../../../clippy.toml\"); const B: &str = include_str!(\"../../../../.github/workflows/ci.yml\"); const C: &str = include_str!(\"../../../xtask/src/lib.rs\");"));
        },
    },
    PurposePlant {
        case: "c07",
        rule: None,
        plant: |_| {},
    },
    PurposePlant {
        case: "c09",
        rule: None,
        plant: |f| {
            f.file(
                OTHER,
                "tests/fixtures/note.rs",
                Some("#![doc = concat!(\"text\")] pub use ironafs_crypto::*; \""),
            );
        },
    },
    PurposePlant {
        case: "c10",
        rule: Some("N1"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("fn f() { ironafs_crypto::fixture_purpose_one::digest(); }"),
            );
        },
    },
    PurposePlant {
        case: "c11",
        rule: Some("N1"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("struct F { pub inner: ::ironafs_crypto::fixture_purpose_one::Hasher }"),
            );
        },
    },
    PurposePlant {
        case: "c12",
        rule: Some("N1"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("use ironafs_crypto::fixture_purpose_one as h;"),
            );
        },
    },
    PurposePlant {
        case: "c13",
        rule: Some("N1"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("use ironafs_crypto::fixture_purpose_one as h; use self::h as extra;"),
            );
        },
    },
    PurposePlant {
        case: "c14",
        rule: Some("N1"),
        plant: |f| {
            f.file(OTHER, "src/lib.rs", Some("use ironafs_crypto::*; use ironafs_crypto::fixture_purpose_one::*; fn f() { fixture_purpose_one::digest(); }"));
        },
    },
    PurposePlant {
        case: "c15",
        rule: Some("N1"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("use ironafs_crypto::r#fixture_purpose_one;"),
            );
        },
    },
    PurposePlant {
        case: "c16",
        rule: Some("F3"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("extern crate ironafs_crypto as c;"),
            );
        },
    },
    PurposePlant {
        case: "c16/unrenamed",
        rule: Some("F3"),
        plant: |f| f.file(OTHER, "src/lib.rs", Some("extern crate ironafs_crypto;")),
    },
    PurposePlant {
        case: "c17",
        rule: Some("B5"),
        plant: |f| {
            f.dependency_line(
                OTHER,
                "crypto = { path = \"../ironafs-crypto\", package = \"ironafs-crypto\" }",
            );
        },
    },
    PurposePlant {
        case: "c17/library",
        rule: Some("B5"),
        plant: |f| f.manifest_tail(CRYPTO, "[lib]\nname = \"fixture_library\"\n"),
    },
    PurposePlant {
        case: "c17/fuzz",
        rule: Some("B5"),
        plant: |f| {
            purpose_fuzz(
                f,
                &format!(
                    "{FIXTURE_FUZZ}\n[dependencies]\nc = {{ path = \"../crates/ironafs-crypto\", package = \"ironafs-crypto\" }}\n"
                ),
                "fn main() {}",
            );
        },
    },
    PurposePlant {
        case: "c18",
        rule: Some("F3"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("use ironafs_crypto as c; pub use c::*;"),
            );
        },
    },
    PurposePlant {
        case: "c19",
        rule: Some("F1"),
        plant: |f| f.file(OTHER, "src/lib.rs", Some("pub use ironafs_crypto::*;")),
    },
    PurposePlant {
        case: "c19a",
        rule: Some("F1"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/bin/tool.rs",
                Some("pub use ironafs_crypto::*; fn main() {}"),
            );
        },
    },
    PurposePlant {
        case: "c20",
        rule: Some("F1"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("pub use ironafs_crypto::fixture_purpose_one;"),
            );
            f.file(
                "xtask",
                "src/lib.rs",
                Some("mod owner; mod deps; pub use ironafs_config::fixture_purpose_one as h;"),
            );
        },
    },
    PurposePlant {
        case: "c21",
        rule: Some("F2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "tests/it/helper.rs",
                Some("pub(crate) use super::purpose::Hasher;"),
            );
        },
    },
    PurposePlant {
        case: "c21/absolute",
        rule: Some("F2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "tests/it/helper.rs",
                Some("pub use ironafs_crypto::fixture_purpose_one::Hasher;"),
            );
        },
    },
    PurposePlant {
        case: "c22",
        rule: Some("X2"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("/// fixture_purpose_one\nfn f() {}"),
            );
        },
    },
    PurposePlant {
        case: "c22a",
        rule: Some("X2"),
        plant: |f| {
            f.file(
                CRYPTO,
                ALGORITHM_SOURCE,
                Some("#[path = \"../child.rs\"] mod child; pub(crate) fn digest() {}"),
            );
            f.file(
                CRYPTO,
                "child.rs",
                Some("/// fixture_algorithm\nstruct Child;"),
            );
        },
    },
    PurposePlant {
        case: "c23",
        rule: Some("X1"),
        plant: |f| f.file(OTHER, "src/lib.rs", Some("#![doc = concat!(\"text\")]")),
    },
    PurposePlant {
        case: "c24",
        rule: Some("N4"),
        plant: |f| {
            f.file(
                "xtask",
                "src/deps/purpose.rs",
                Some("const PURPOSES: &str = \"fixture_purpose_one\"; // fixture_purpose_one"),
            );
        },
    },
    PurposePlant {
        case: "c25",
        rule: Some("N1"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!("{LIBRARY}pub mod fixture_purpose_two;")),
            );
            f.file(
                CRYPTO,
                "src/fixture_purpose_two.rs",
                Some("pub fn digest() {}"),
            );
            f.file(
                CRYPTO,
                "tests/it/helper.rs",
                Some("use ironafs_crypto::{fixture_purpose_one, fixture_purpose_two};"),
            );
        },
    },
    PurposePlant {
        case: "c26",
        rule: Some("N1"),
        plant: |f| {
            f.file(
                OTHER,
                "tests/fixtures/note.txt",
                Some("fixture_purpose_one"),
            );
        },
    },
    PurposePlant {
        case: "c30",
        rule: Some("E2"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#[path = \"../../ironafs-crypto/src/fixture_algorithm.rs\"] mod outside;"),
            );
        },
    },
    PurposePlant {
        case: "c31",
        rule: Some("N5"),
        plant: |f| {
            purpose_fuzz(
                f,
                FIXTURE_FUZZ,
                "#[path = \"../../crates/ironafs-crypto/src/fixture_algorithm.rs\"] mod outside;",
            );
        },
    },
    PurposePlant {
        case: "c32",
        rule: Some("E3"),
        plant: |f| f.file(OTHER, "src/lib.rs", Some("include!(\"fixture.rs\");")),
    },
    PurposePlant {
        case: "c33",
        rule: Some("E2"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#[path = \"../src\"] mod inline { mod missing; }"),
            );
        },
    },
    PurposePlant {
        case: "c34",
        rule: Some("E2"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#[path = \"../src\"] mod directory;"),
            );
        },
    },
    PurposePlant {
        case: "c35",
        rule: Some("N2"),
        plant: |f| {
            purpose_fuzz(
                f,
                &FIXTURE_FUZZ.replace("fixture_digest", "different"),
                "#[path = \"../../crates/ironafs-crypto/tests/it/main.rs\"] mod it; fn main() {}",
            );
        },
    },
    PurposePlant {
        case: "c36",
        rule: Some("E4"),
        plant: |f| f.file(OTHER, "src/lib.rs", Some("macro_fixture!(include_str);")),
    },
    PurposePlant {
        case: "c37",
        rule: Some("N5"),
        plant: |f| {
            purpose_fuzz(
                f,
                FIXTURE_FUZZ,
                "#[cfg_attr(all(), cfg_attr(all(), path = \"../../crates/ironafs-crypto/src/fixture_algorithm.rs\"))] mod outside;",
            );
        },
    },
    PurposePlant {
        case: "c37/single",
        rule: Some("N5"),
        plant: |f| {
            purpose_fuzz(
                f,
                FIXTURE_FUZZ,
                "#[cfg_attr(all(), path = \"../../crates/ironafs-crypto/src/fixture_algorithm.rs\")] mod outside;",
            );
        },
    },
    PurposePlant {
        case: "c38",
        rule: Some("E2"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("fn f() { #[path = \"fixture.rs\"] mod outside; }"),
            );
        },
    },
    PurposePlant {
        case: "c39",
        rule: Some("E4"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("macro_rules! m { () => { mod fixture; } }"),
            );
        },
    },
    PurposePlant {
        case: "c40",
        rule: Some("E6"),
        plant: |_| {},
    },
    PurposePlant {
        case: "c40/module-link",
        rule: Some("E6"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#[path = \"../symbolic\"] mod linked;"),
            );
        },
    },
    PurposePlant {
        case: "c40/data-link",
        rule: Some("E6"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("const DATA: &str = include_str!(\"../symbolic\");"),
            );
        },
    },
    PurposePlant {
        case: "c40/spelling",
        rule: Some("E6"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#[path = \"fixture.rs\"] mod linked;"),
            );
            f.file(OTHER, "src/Fixture.rs", Some(""));
        },
    },
    PurposePlant {
        case: "c41",
        rule: Some("E5"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("const OUT: &str = include_str!(\"../../../../out.txt\");"),
            );
        },
    },
    PurposePlant {
        case: "c41/data-word",
        rule: Some("E5"),
        plant: |f| {
            f.root_file("data.txt", "fixture_purpose_one");
            f.file(
                OTHER,
                "src/lib.rs",
                Some("const DATA: &str = include_str!(\"../../../data.txt\");"),
            );
        },
    },
    PurposePlant {
        case: "c41/in-attribute",
        rule: Some("E5"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#![doc = include_str!(\"lib.rs\")]"),
            );
        },
    },
    PurposePlant {
        case: "c42",
        rule: Some("E8"),
        plant: |f| purpose_fuzz(f, FIXTURE_FUZZ, "#![feature(test)]"),
    },
    PurposePlant {
        case: "c43",
        rule: Some("E9"),
        plant: |f| f.file(OTHER, "src/lib.rs", Some("const S: &str = \"unterminated;")),
    },
    PurposePlant {
        case: "c44",
        rule: Some("X3"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("/// > - #[path = \"fixture.rs\"]\nfn f() {}"),
            );
        },
    },
    PurposePlant {
        case: "c44/text-file",
        rule: Some("X3"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#[path = \"fixture.txt\"] mod fixture;"),
            );
            f.file(
                OTHER,
                "src/fixture.txt",
                Some("/// > - #[path = \"fixture.rs\"]\nfn f() {}"),
            );
        },
    },
    PurposePlant {
        case: "c45",
        rule: Some("E1"),
        plant: |f| f.file(OTHER, "src/lib.rs", Some("mod missing;")),
    },
    PurposePlant {
        case: "c45/conditional-default",
        rule: Some("E1"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#[cfg_attr(any(), path = \"existing.rs\")] mod missing;"),
            );
            f.file(OTHER, "src/existing.rs", Some("fn f() {}"));
        },
    },
    PurposePlant {
        case: "c45/directional-whitespace",
        rule: Some("E8"),
        plant: |f| {
            f.file(
                OTHER,
                "src/lib.rs",
                Some("#[\u{200e}path = \"left-path.rs\"] mod\u{200e} left;\n#[\u{200f}path = \"right-path.rs\"] mod\u{200f} right;"),
            );
            f.file(OTHER, "src/left-path.rs", Some("#![feature(test)]"));
            f.file(OTHER, "src/right-path.rs", Some("#![feature(test)]"));
        },
    },
    PurposePlant {
        case: "c45/ambiguous",
        rule: Some("E1"),
        plant: |f| {
            f.file(OTHER, "src/lib.rs", Some("mod ambiguous;"));
            f.file(OTHER, "src/ambiguous.rs", Some(""));
            f.file(OTHER, "src/ambiguous/mod.rs", Some(""));
        },
    },
    PurposePlant {
        case: "c50",
        rule: Some("N2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "tests/other.rs",
                Some("#[path = \"it/helper.rs\"] mod helper;"),
            );
        },
    },
    PurposePlant {
        case: "c51",
        rule: Some("N2"),
        plant: |f| {
            f.manifest_tail(CRYPTO, "[[test]]\nname = \"it\"\npath = \"tests/it/main.rs\"\n[[test]]\nname = \"it2\"\npath = \"tests/it/main.rs\"\n");
        },
    },
    PurposePlant {
        case: "c51/outside",
        rule: Some("B1"),
        plant: |f| {
            purpose_fuzz(
                f,
                &FIXTURE_FUZZ.replace("src/main.rs", "../crates/ironafs-config/src/lib.rs"),
                "",
            );
        },
    },
    PurposePlant {
        case: "c51/example",
        rule: Some("N2"),
        plant: |f| {
            f.manifest_tail(
                CRYPTO,
                "[[example]]\nname = \"fixture\"\npath = \"tests/it/main.rs\"\n",
            );
        },
    },
    PurposePlant {
        case: "c51/bench",
        rule: Some("N2"),
        plant: |f| {
            f.manifest_tail(
                CRYPTO,
                "[[bench]]\nname = \"fixture\"\npath = \"tests/it/main.rs\"\n",
            );
        },
    },
    PurposePlant {
        case: "c51/build",
        rule: Some("N2"),
        plant: |f| f.package_line(CRYPTO, "build = \"tests/it/main.rs\""),
    },
    PurposePlant {
        case: "c51/autodiscovered",
        rule: Some("N2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "examples/x.rs",
                Some("#[path = \"../tests/it/helper.rs\"] mod helper;"),
            );
        },
    },
    PurposePlant {
        case: "c51/library",
        rule: Some("B1"),
        plant: |f| f.manifest_tail(OTHER, "[lib]\npath = \"../ironafs-crypto/src/lib.rs\"\n"),
    },
    PurposePlant {
        case: "c52",
        rule: Some("N2"),
        plant: |f| {
            purpose_fuzz(
                f,
                &FIXTURE_FUZZ.replace("fixture_digest", "fixture_digest_copy"),
                "#[path = \"../../crates/ironafs-crypto/tests/it/helper.rs\"] mod helper;",
            );
        },
    },
    PurposePlant {
        case: "c52/member",
        rule: Some("N2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/bin/fixture_digest.rs",
                Some("#[path = \"../../tests/it/helper.rs\"] mod helper;"),
            );
        },
    },
    PurposePlant {
        case: "c52/relocated",
        rule: Some("N2"),
        plant: |f| {
            f.root_file(
                "fuzz/Cargo.toml",
                &FIXTURE_FUZZ.replace("main.rs", "moved.rs"),
            );
            f.root_file(
                "fuzz/src/moved.rs",
                "#[path = \"../../crates/ironafs-crypto/tests/it/helper.rs\"] mod helper;",
            );
        },
    },
    PurposePlant {
        case: "c53",
        rule: Some("N3"),
        plant: |f| {
            f.file(
                "xtask",
                "src/lib.rs",
                Some("mod owner; mod deps; #[path = \"owner.rs\"] mod again;"),
            );
        },
    },
    PurposePlant {
        case: "c53/target",
        rule: Some("N3"),
        plant: |f| {
            f.file(
                "xtask",
                "tests/extra.rs",
                Some("#[path = \"../src/owner.rs\"] mod owner;"),
            );
        },
    },
    PurposePlant {
        case: "c54",
        rule: Some("N5"),
        plant: |f| {
            f.file(CRYPTO, "src/lib.rs", Some("mod fixture_algorithm; pub mod fixture_purpose_one; #[path = \"fixture_algorithm.rs\"] mod again;"));
        },
    },
    PurposePlant {
        case: "c54/purpose",
        rule: Some("N5"),
        plant: |f| {
            f.file(CRYPTO, "src/lib.rs", Some("mod fixture_algorithm; pub mod fixture_purpose_one; #[path = \"fixture_purpose_one.rs\"] mod again;"));
        },
    },
    PurposePlant {
        case: "c54/ambiguous",
        rule: Some("E1"),
        plant: |f| f.file(CRYPTO, "src/fixture_algorithm/mod.rs", Some("")),
    },
    PurposePlant {
        case: "c54/library-child",
        rule: Some("N5"),
        plant: |f| {
            algorithm_with_child(f);
            f.file(
                CRYPTO,
                "tests/extra.rs",
                Some("#[path = \"../src/child.rs\"] mod child;"),
            );
        },
    },
    PurposePlant {
        case: "c54/same-target-child",
        rule: Some("N5"),
        plant: |f| {
            algorithm_with_child(f);
            let exposed = format!("{LIBRARY}#[path = \"child.rs\"] pub mod leaked;\n");
            f.file(CRYPTO, "src/lib.rs", Some(&exposed));
        },
    },
    PurposePlant {
        case: "c54/package-child",
        rule: Some("N5"),
        plant: |f| {
            f.file(
                CRYPTO,
                ALGORITHM_SOURCE,
                Some("#[path = \"../child.rs\"] mod child;"),
            );
            f.file(CRYPTO, "child.rs", Some(""));
            f.file(
                CRYPTO,
                "tests/extra.rs",
                Some("#[path = \"../child.rs\"] mod child;"),
            );
        },
    },
    PurposePlant {
        case: "c55",
        rule: Some("B3"),
        plant: |f| f.file(OTHER, "tests/fixtures/Cargo.toml", Some("")),
    },
    PurposePlant {
        case: "c55/tracked",
        rule: Some("B3"),
        plant: |f| f.root_file("tools/x/Cargo.toml", ""),
    },
    PurposePlant {
        case: "c55/non-member",
        rule: Some("B2"),
        plant: |f| {
            f.add_outside_crate("local-helper", &[]);
            f.depend(OTHER, "local-helper");
        },
    },
    PurposePlant {
        case: "c55/path-dependency",
        rule: Some("B2"),
        plant: |f| {
            f.root_file(
                "fuzz/extra/Cargo.toml",
                "[package]\nname = \"extra\"\nversion = \"0.0.0\"\nedition = \"2024\"\n",
            );
            f.root_file("fuzz/extra/src/lib.rs", "");
            purpose_fuzz(
                f,
                &format!("{FIXTURE_FUZZ}\n[dependencies]\nextra = {{ path = \"extra\" }}"),
                "fn main() {}",
            );
        },
    },
    PurposePlant {
        case: "c56",
        rule: Some("B4"),
        plant: |f| f.manifest_tail(OTHER, "[lib]\nproc-macro = true\n"),
    },
    PurposePlant {
        case: "c56/fuzz",
        rule: Some("B4"),
        plant: |f| {
            purpose_fuzz(
                f,
                &format!("{FIXTURE_FUZZ}\n[lib]\nproc-macro = true\n"),
                "fn main() {}",
            );
            f.root_file("fuzz/src/lib.rs", "");
        },
    },
    PurposePlant {
        case: "c56/non-member",
        rule: Some("B4"),
        plant: |f| {
            f.add_outside_crate("local-proc", &[]);
            f.manifest_tail("local-proc", "[lib]\nproc-macro = true\n");
            f.depend(OTHER, "local-proc");
        },
    },
    PurposePlant {
        case: "c57",
        rule: Some("B6"),
        plant: |f| f.file(OTHER, "build.rs", Some("use std::{fs, env}; fn main() {}")),
    },
    PurposePlant {
        case: "c57/build-dependency",
        rule: Some("B6"),
        plant: |f| {
            f.file("xtask", "build.rs", Some("fn main() {}"));
            f.manifest_tail(
                "xtask",
                "[build-dependencies]\nironafs-crypto = { path = \"../ironafs-crypto\" }\n",
            );
        },
    },
    PurposePlant {
        case: "c57/control",
        rule: None,
        plant: |f| {
            f.file("xtask", "build.rs", Some("use std::ffi::OsString; use std::process::ExitCode; fn main() -> ExitCode { let name: Option<OsString> = std::env::var_os(\"TARGET\"); ExitCode::SUCCESS }"));
        },
    },
    PurposePlant {
        case: "c60",
        rule: Some("G3"),
        plant: |f| {
            f.file(
                CRYPTO,
                PURPOSE_SOURCE,
                Some("pub type Forward = crate::fixture_algorithm::State;"),
            );
        },
    },
    PurposePlant {
        case: "c61",
        rule: Some("G3"),
        plant: |f| {
            f.file(
                CRYPTO,
                PURPOSE_SOURCE,
                Some("pub struct Hasher { pub state: crate::fixture_algorithm::State }"),
            );
        },
    },
    PurposePlant {
        case: "c62",
        rule: Some("G6"),
        plant: |f| {
            f.file(
                CRYPTO,
                PURPOSE_SOURCE,
                Some("fn f() { fixture!(crate::fixture_algorithm::digest()); }"),
            );
        },
    },
    PurposePlant {
        case: "c63",
        rule: Some("G7"),
        plant: |f| f.file("xtask", "src/owner.rs", Some("mod child {}")),
    },
    PurposePlant {
        case: "c64",
        rule: Some("G4"),
        plant: |f| {
            f.file("xtask", "src/owner.rs", Some("struct Gate; fn f() { impl Gate { fn make() { ironafs_crypto::fixture_purpose_one::digest(); } } }"));
        },
    },
    PurposePlant {
        case: "c65",
        rule: Some("G3"),
        plant: |f| {
            f.file(
                CRYPTO,
                PURPOSE_SOURCE,
                Some("fn f() -> [u8; { crate::fixture_algorithm::LEN }] { [0; 0] }"),
            );
        },
    },
    PurposePlant {
        case: "c66",
        rule: Some("G8"),
        plant: |f| f.file(CRYPTO, PURPOSE_SOURCE, Some("impl SomeTrait for String {}")),
    },
    PurposePlant {
        case: "c67",
        rule: Some("G9"),
        plant: |f| f.file(CRYPTO, PURPOSE_SOURCE, Some("trait Gate { fn f() {} }")),
    },
    PurposePlant {
        case: "c68",
        rule: Some("G1"),
        plant: |f| f.file(CRYPTO, PURPOSE_SOURCE, Some("item_macro!();")),
    },
    PurposePlant {
        case: "c69",
        rule: Some("G5"),
        plant: |f| f.file(CRYPTO, PURPOSE_SOURCE, Some("pub(crate) use core::fmt;")),
    },
    PurposePlant {
        case: "c70",
        rule: Some("K2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some("pub mod fixture_algorithm; pub mod fixture_purpose_one;"),
            );
        },
    },
    PurposePlant {
        case: "c70/algorithm-child",
        rule: Some("K2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!(
                    "{LIBRARY} #[path = \"../extra.rs\"] pub mod extra;"
                )),
            );
            f.file(
                CRYPTO,
                "extra.rs",
                Some("pub use crate::fixture_algorithm;"),
            );
        },
    },
    PurposePlant {
        case: "c70/reexport-absolute",
        rule: Some("K2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!(
                    "{LIBRARY}pub use crate::fixture_algorithm::digest;"
                )),
            );
        },
    },
    PurposePlant {
        case: "c70/reexport-relative",
        rule: Some("K2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!("{LIBRARY}pub use fixture_algorithm::digest;")),
            );
        },
    },
    PurposePlant {
        case: "c70/type-alias",
        rule: Some("K2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!(
                    "{LIBRARY} pub type Exposed = fixture_algorithm::State;"
                )),
            );
        },
    },
    PurposePlant {
        case: "c70/crate-docs",
        rule: Some("K1"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!("//! fixture_purpose_one\n{LIBRARY}")),
            );
        },
    },
    PurposePlant {
        case: "c70/duplicate-word",
        rule: Some("K1"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!("{LIBRARY}// fixture_purpose_one\n")),
            );
        },
    },
    PurposePlant {
        case: "c70/algorithm-attribute",
        rule: Some("K2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!("#[cfg(test)] {LIBRARY}")),
            );
        },
    },
    PurposePlant {
        case: "c70/purpose-attribute",
        rule: Some("K1"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some("mod fixture_algorithm; #[cfg(test)] pub mod fixture_purpose_one;"),
            );
        },
    },
    PurposePlant {
        case: "c70/purpose-child",
        rule: Some("K1"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!(
                    "{LIBRARY} #[path = \"../extra.rs\"] pub mod extra;"
                )),
            );
            f.file(
                CRYPTO,
                "extra.rs",
                Some("pub use crate::fixture_purpose_one;"),
            );
        },
    },
    PurposePlant {
        case: "c71",
        rule: Some("K3"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!(
                    "{LIBRARY} pub mod forward {{ pub use crate::*; }}"
                )),
            );
        },
    },
    PurposePlant {
        case: "c71/child",
        rule: Some("K3"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!(
                    "{LIBRARY} #[path = \"../forward.rs\"] mod forward;"
                )),
            );
            f.file(CRYPTO, "forward.rs", Some("pub use crate as root;"));
        },
    },
    PurposePlant {
        case: "c72",
        rule: Some("K2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!(
                    "{LIBRARY} #[path = \"../extra.rs\"] pub mod extra;"
                )),
            );
            f.file(
                CRYPTO,
                "extra.rs",
                Some("pub fn f() { crate::fixture_algorithm::digest(); }"),
            );
        },
    },
    PurposePlant {
        case: "c72/sibling",
        rule: Some("K2"),
        plant: |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!("{LIBRARY} mod random;")),
            );
            f.file(
                CRYPTO,
                "src/random.rs",
                Some("fn f() { crate::fixture_algorithm::digest(); }"),
            );
        },
    },
    PurposePlant {
        case: "c73",
        rule: Some("G8"),
        plant: |f| {
            f.file(
                CRYPTO,
                ALGORITHM_SOURCE,
                Some("#[path = \"../child.rs\"] mod child; pub(crate) fn digest() {}"),
            );
            f.file(
                CRYPTO,
                "child.rs",
                Some("impl crate::EntropySource for [u8] {}"),
            );
        },
    },
    PurposePlant {
        case: "c73/library-child",
        rule: Some("G8"),
        plant: |f| {
            f.file(
                CRYPTO,
                ALGORITHM_SOURCE,
                Some("#[path = \"child.rs\"] mod child;"),
            );
            f.file(
                CRYPTO,
                "src/child.rs",
                Some("impl crate::EntropySource for [u8] {}"),
            );
        },
    },
    PurposePlant {
        case: "c80/clean",
        rule: None,
        plant: |f| purpose_fuzz(f, FIXTURE_FUZZ, "fn main() {}"),
    },
    PurposePlant {
        case: "c80",
        rule: Some("Z1"),
        plant: |f| {
            purpose_fuzz(f, FIXTURE_FUZZ, "fn main() {}");
            f.file(CRYPTO, "src/lib.rs", Some("pub mod fixture_purpose_one;"));
            f.file(CRYPTO, ALGORITHM_SOURCE, None);
        },
    },
];

fn purpose_fuzz(fixture: &mut Fixture, manifest: &str, code: &str) {
    fixture.root_file("fuzz/Cargo.toml", manifest);
    fixture.root_file("fuzz/src/main.rs", code);
}

fn run_purpose_fixtures(dir: &Path, output: &mut dyn Write) -> Result<(), Error> {
    for (index, plant) in PURPOSE_PLANTS.iter().enumerate() {
        let mut fixture = purpose_fixture();
        (plant.plant)(&mut fixture);
        if plant.case != "c17" {
            fixture.depend(OTHER, CRYPTO);
        }
        let home = dir.join(format!("purpose-{index}"));
        let manifest = fixture.write(&home)?;
        let root = manifest
            .parent()
            .ok_or(Error::UnexpectedOutput("fixture manifest path"))?;
        let workspace =
            crate::metadata::load_in(Some(&manifest), &fixture.config(&home), |command| {
                command.env("CARGO_TARGET_DIR", root.join("target"));
            })?;
        fixture::git(&workspace.root, &["init", "-q"])?;
        if plant.case == "c55/tracked" {
            fixture::git(&workspace.root, &["add", "--", "tools/x/Cargo.toml"])?;
        }
        if matches!(plant.case, "c40" | "c40/module-link" | "c40/data-link") {
            let link = workspace.root.join("crates/ironafs-config/symbolic");
            fixture_symlink(&workspace.root.join("Cargo.toml"), &link)?;
        }
        let table = if plant.case == "c25" {
            &TWO_PURPOSES
        } else {
            &FIXTURE_TABLE
        };
        let findings = if matches!(plant.case, "c80" | "c80/clean") {
            super::purpose::check_table(&workspace, table, true)?
        } else {
            super::purpose::check(&workspace, table)?
        };
        let required: &[(&str, &str)] = match plant.case {
            "c05/unreached-table" => &[("N1", "crates/xtask/src/deps/purpose.rs")],
            "c20" => &[
                ("F1", "crates/ironafs-config/src/lib.rs"),
                ("N1", "crates/ironafs-config/src/lib.rs"),
                ("N1", "crates/xtask/src/lib.rs"),
            ],
            "c21/absolute" => &[
                ("F1", "crates/ironafs-crypto/tests/it/helper.rs"),
                ("F2", "crates/ironafs-crypto/tests/it/helper.rs"),
            ],
            "c34" => &[("E2", "crates/ironafs-config/src/lib.rs")],
            "c45/conditional-default" => &[("E1", "crates/ironafs-config/src/lib.rs")],
            "c45/directional-whitespace" => &[
                ("E8", "crates/ironafs-config/src/left-path.rs"),
                ("E8", "crates/ironafs-config/src/right-path.rs"),
            ],
            "c54/same-target-child" => &[("N5", "crates/ironafs-crypto/src/child.rs")],
            "c80" => &[("Z1", "crates/ironafs-crypto/src/fixture_algorithm.rs")],
            _ => &[],
        };
        if !required.is_empty() {
            for &(rule, file) in required {
                let Some(found) = findings
                    .iter()
                    .find(|finding| finding.rule == rule && finding.file == Path::new(file))
                else {
                    return Err(Error::self_test_findings(CHECK, plant.case, &findings));
                };
                report(output, format!("caught: {}: {found}", plant.case))?;
            }
            continue;
        }
        let expected = if plant.case == "c40/spelling"
            && !workspace
                .root
                .join("crates/ironafs-config/src/fixture.rs")
                .exists()
        {
            Some("E2")
        } else {
            plant.rule
        };
        if let Some(rule) = expected {
            if let Some(found) = findings.iter().find(|finding| {
                finding.rule == rule
                    && (!matches!(plant.case, "c40/module-link" | "c40/data-link")
                        || finding.file.ends_with("src/lib.rs"))
            }) {
                report(output, format!("caught: {}: {found}", plant.case))?;
                continue;
            }
        } else if findings.is_empty() {
            report(output, format!("passed: {}", plant.case))?;
            continue;
        }
        return Err(Error::self_test_findings(CHECK, plant.case, &findings));
    }
    purpose_grants::run(dir, output)
}

fn fixture_symlink(source: &Path, link: &Path) -> Result<(), Error> {
    #[cfg(unix)]
    let result = std::os::unix::fs::symlink(source, link);
    #[cfg(windows)]
    let result = std::os::windows::fs::symlink_file(source, link);
    result.map_err(Error::path_io("plant purpose fixture symbolic link", link))
}

/// The third-party lists the fixtures replace. These admit the bindings
/// the clean fixture uses and the relay with an inactive dependency used
/// by the graph-walk fixtures.
const FIXTURE_THIRD_PARTY: ThirdPartyLists<'static> = &[
    ("ironafs-os", &["libc"]),
    ("ironafs-gss", &["gss-ffi", "libc"]),
    ("ironafs-sim", &["relay"]),
];

/// A workspace the rules allow, with one crate of each kind, a layer crate
/// that reaches `ironafs-time` only through the crates its list allows, a
/// development dependency on a test-only crate, a foreign-function crate in
/// `ironafs-os` and, through a crate its list names, in `ironafs-gss`, a
/// pure crate whose source this check does not read, the
/// `ironafs-client` of `clean_sources`, `ironafs-disk` in its gate-only
/// phase with the fault feature off by default, and `xtask` asking for
/// that feature in its dependency's feature list.
fn clean() -> Fixture {
    let mut fixture = Fixture::default();
    for (name, dependencies) in [
        ("ironafs-time", &[][..]),
        ("ironafs-xdr", &[]),
        ("ironafs-crypto", &[]),
        (
            "ironafs-rx",
            &["ironafs-xdr", "ironafs-time", "ironafs-crypto"],
        ),
        ("ironafs-rxkad", &["ironafs-rx", "ironafs-crypto"]),
        (
            "ironafs-proto",
            &["ironafs-rx", "ironafs-xdr", "ironafs-time"],
        ),
        ("ironafs-vfs", &["ironafs-time", "ironafs-budget"]),
        ("ironafs-budget", &[]),
        (
            "ironafs-cache",
            &["ironafs-proto", "ironafs-vfs", "ironafs-time"],
        ),
        ("ironafs-ipc", &["ironafs-vfs"]),
        ("ironafs-events", &[]),
        ("ironafs-auth", &["ironafs-time"]),
        ("ironafs-config", &[]),
        (
            "ironafs-client",
            &[
                "ironafs-cache",
                "ironafs-proto",
                "ironafs-rx",
                "ironafs-vfs",
                "ironafs-events",
            ],
        ),
        ("ironafs-os", &["libc"]),
        ("ironafs-net", &["ironafs-rx", "ironafs-os"]),
        ("ironafs-gss", &["ironafs-time", "gss-ffi"]),
        (
            "ironafs-fuse",
            &[
                "ironafs-vfs",
                "ironafs-events",
                "ironafs-ipc",
                "ironafs-os",
                "ironafs-crypto",
            ],
        ),
        (
            "ironafsd",
            &[
                "ironafs-client",
                "ironafs-net",
                "ironafs-fuse",
                "ironafs-os",
            ],
        ),
        ("ironafs-test-support", &[]),
        ("ironafs-sim", &["ironafs-client", "ironafs-time"]),
        ("xtask", &["ironafs-sim"]),
        ("ironafs-disk", &[]),
    ] {
        fixture.add_crate(name, dependencies);
    }
    fixture.lints("ironafs-disk", DISK_LINTS_AND_FEATURES);
    fixture.dependency_line("xtask", XTASK_ASKS_FOR_FAULT);
    fixture.add_third_party("libc", &[]);
    fixture.add_third_party("gss-ffi", &["libc"]);
    fixture.lints("ironafs-os", OS_LINTS);
    fixture.manifest_tail(
        "ironafs-cache",
        "\n[dev-dependencies]\nironafs-sim = { path = \"../ironafs-sim\" }\n\
         ironafs-test-support = { path = \"../ironafs-test-support\" }\n",
    );
    fixture.manifest_tail(
        "ironafs-budget",
        "\n[dev-dependencies]\nironafs-test-support = { path = \"../ironafs-test-support\" }\n",
    );
    clean_sources(&mut fixture);
    fixture
}

/// The clean fixture's source files: `ironafs-client` uses threads, a
/// method of its own named like a file method, allowed standard-library
/// paths, an import of its own item named like a built-in macro, a raw
/// identifier spelled like a keyword, and gated unit-test modules that name
/// forbidden paths. The pure crates are not read: `check-pure` builds them.
fn clean_sources(fixture: &mut Fixture) {
    fixture.file(
        "ironafs-client",
        "src/lib.rs",
        Some(
            "//! Uses std::net only in this comment.\n\
             mod codec;\n#[cfg(test)]\nmod tests;\n\
             use std::thread::{self, JoinHandle};\n\
             pub fn run(f: fn()) -> JoinHandle<()> { thread::spawn(f) }\n\
             pub struct Node;\nimpl Node { pub fn exists(&self) -> bool { true } }\n\
             pub fn present(node: &Node) -> bool { node.exists() }\n",
        ),
    );
    fixture.file(
        "ironafs-client",
        "src/codec.rs",
        Some(
            "use std::io::Read;\nuse std::collections::BTreeMap;\nuse core::time::Duration;\n\
             use crate::report::show;\nuse self::inner::asm;\nlet r#unsafe = 1;\n\
             #[cfg(test)]\nmod tests;\n\
             pub fn f(_: Duration) -> &'static str { \"std::fs\" }\n",
        ),
    );
    fixture.file(
        "ironafs-client",
        "src/tests.rs",
        Some("use std::fs;\nuse std::time::Instant;\n"),
    );
    fixture.file(
        "ironafs-client",
        "src/codec/tests.rs",
        Some("mod helper;\nuse std::net::UdpSocket;\n"),
    );
    fixture.file(
        "ironafs-client",
        "src/codec/tests/helper.rs",
        Some("fn f() { std::thread::sleep(d); println!(\"x\"); }\n"),
    );
    fixture.file(
        "ironafs-proto",
        "src/lib.rs",
        Some("extern crate std;\nuse std::net::UdpSocket;\n"),
    );
}

/// The gate-only `ironafs-disk`'s inherited lints and its features in the
/// fixture. A case adds a feature by appending its line to the manifest,
/// which follows this table.
const DISK_LINTS_AND_FEATURES: &str = "\n[lints]\nworkspace = true\n\n[features]\nfault = []\n";

/// `xtask`'s request for the fault feature, the one C4 allows.
const XTASK_ASKS_FOR_FAULT: &str =
    "ironafs-disk = { path = \"../ironafs-disk\", features = [\"fault\"] }";

/// A dependency line on `ironafs-disk` from another crate under
/// `crates/`, with the rest of its entry.
macro_rules! on_disk {
    ($rest:literal) => {
        concat!("ironafs-disk = { path = \"../ironafs-disk\"", $rest, " }")
    };
}

/// `ironafs-os`'s own lint table in the fixture: the fixture workspace's
/// one lint, with unsafe code denied instead of forbidden.
pub(super) const OS_LINTS: &str = "\n[lints.rust]\nunsafe_code = \"deny\"\n";

/// The file a planted source case writes, in `ironafs-client`.
const PLANTED_CRATE: &str = "ironafs-client";
const PLANTED: &str = "crates/ironafs-client/src/planted.rs";

fn plant_source(fixture: &mut Fixture, source: &str) {
    fixture.file(PLANTED_CRATE, "src/planted.rs", Some(source));
}

pub(super) fn is_edge(violation: &Violation, from: &str, to: &str, rule: Rule) -> bool {
    matches!(violation, Violation::Edge { from: found_from, to: found_to, rule: found_rule, .. }
        if found_from == from && found_to == to && *found_rule == rule)
}

/// Whether the violation is a forbidden name in `file`, at or below `name`.
fn is_source(violation: &Violation, in_file: &str, name: &str) -> bool {
    matches!(violation, Violation::ForbiddenSource { file, name: found, .. }
        if file == Path::new(in_file)
            && found.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with("::")))
}

fn is_planted(violation: &Violation, name: &str) -> bool {
    is_source(violation, PLANTED, name)
}

fn is_planted_unreadable(violation: &Violation) -> bool {
    matches!(violation, Violation::Unreadable { file, .. } if file == Path::new(PLANTED))
}

/// Whether the violation is `word` found in the raw text of the planted
/// file at `line`.
fn is_planted_text(violation: &Violation, line: usize, word: &str) -> bool {
    matches!(violation, Violation::NamedInText { file, line: at, word: found }
        if file == Path::new(PLANTED) && *at == line && *found == word)
}

fn is_gate_only_table(violation: &Violation, declared: &str) -> bool {
    matches!(violation, Violation::DependencyTable { name, line, .. }
        if name == "ironafs-disk" && line == &format!("declares the {declared}"))
}

fn is_linked(violation: &Violation, from: &str, to: &str) -> bool {
    is_edge(violation, from, to, Rule::RealAndSimulatedLinked)
}

/// Whether the violation is the layer `ironafs-fuse` reaching `to`, which
/// is behind the core, through exactly `via`.
fn is_layer_bypass(violation: &Violation, via: &[&str], to: &str) -> bool {
    matches!(violation, Violation::Edge { from, via: path, to: found, rule }
        if *rule == Rule::LayerBypassesCore && from == "ironafs-fuse"
            && path == via && found == to)
}

/// Whether the violation is a namesake `name`. Its id is compared exactly,
/// with the loaded non-member it names, by `run_named`.
fn is_namesake(violation: &Violation, name: &str) -> bool {
    matches!(violation, Violation::Namesake { name: found, .. } if found == name)
}

fn is_requested(violation: &Violation, from: &str, feature: &str) -> bool {
    matches!(violation, Violation::FaultRequested { from: found, feature: asked, .. }
        if found == from && asked == feature)
}

fn is_forwarded(violation: &Violation, from: &str, feature: &str, enabled: &str) -> bool {
    matches!(violation, Violation::FaultForwarded { from: found, feature: own, enables }
        if found == from && own == feature && enables == enabled)
}

/// The third-party lists the fixtures are checked with: the repository's,
/// with only the entries in `FIXTURE_THIRD_PARTY` replaced, so a case on any
/// other crate is checked under the list production uses.
fn fixture_third_party() -> Vec<(&'static str, &'static [&'static str])> {
    THIRD_PARTY
        .iter()
        .map(|(name, allowed)| {
            FIXTURE_THIRD_PARTY
                .iter()
                .find(|(replaced, _)| replaced == name)
                .copied()
                .unwrap_or((*name, *allowed))
        })
        .collect()
}

pub(super) fn is_third_party(violation: &Violation, from: &str, to: &str) -> bool {
    matches!(violation, Violation::ThirdParty { from: found_from, to: found_to }
        if found_from == from && found_to == to)
}

fn is_without_lints(violation: &Violation, name: &str) -> bool {
    matches!(violation, Violation::NoWorkspaceLints { name: found, manifest }
        if found == name && manifest == Path::new(&format!("crates/{name}/Cargo.toml")))
}

fn is_own_lints(violation: &Violation, name: &str) -> bool {
    matches!(violation, Violation::OwnLints { name: found, manifest, differences }
        if found == name
            && manifest == Path::new(&format!("crates/{name}/Cargo.toml"))
            && differences.len() == 1)
}

fn is_without_edition(violation: &Violation, name: &str) -> bool {
    matches!(violation, Violation::NoWorkspaceEdition { name: found, manifest }
        if found == name && manifest == Path::new(&format!("crates/{name}/Cargo.toml")))
}

fn is_edition(violation: &Violation, name: &str, edition: &str) -> bool {
    matches!(violation, Violation::Edition { name: found, edition: at }
        if found == name && at == edition)
}

/// A planted case: what it plants, and what it must produce. Each
/// predicate must match at least one violation, and each violation at
/// least one predicate.
struct Case {
    name: &'static str,
    plant: fn(&mut Fixture),
    expect: &'static [fn(&Violation) -> bool],
}

const CASES: &[Case] = &[
    Case {
        name: "ironafs-crypto on a second workspace crate",
        plant: |fixture| fixture.depend("ironafs-crypto", "ironafs-xdr"),
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-crypto",
                "ironafs-xdr",
                Rule::CryptoBeyondTime,
            )
        }],
    },
    Case {
        name: "ironafs-crypto on a third-party crate",
        plant: |fixture| {
            fixture.add_third_party("outside-crypto-fixture", &[]);
            fixture.depend("ironafs-crypto", "outside-crypto-fixture");
        },
        expect: &[|found| is_third_party(found, "ironafs-crypto", "outside-crypto-fixture")],
    },
    Case {
        name: "ironafs-crypto on a workspace build dependency beyond ironafs-time",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-crypto",
                "[build-dependencies]\nironafs-xdr = { path = \"../ironafs-xdr\" }\n",
            );
        },
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-crypto",
                "ironafs-xdr",
                Rule::CryptoBeyondTime,
            )
        }],
    },
    Case {
        name: "B12: ironafs-crypto on a normal OS dependency",
        plant: |fixture| fixture.depend("ironafs-crypto", "ironafs-os"),
        expect: &[
            |found| is_edge(found, "ironafs-crypto", "ironafs-os", Rule::PureOnNonPure),
            |found| is_edge(found, "ironafs-cache", "ironafs-os", Rule::PureOnNonPure),
            |found| is_edge(found, "ironafs-proto", "ironafs-os", Rule::PureOnNonPure),
            |found| is_edge(found, "ironafs-rx", "ironafs-os", Rule::PureOnNonPure),
            |found| is_edge(found, "ironafs-rxkad", "ironafs-os", Rule::PureOnNonPure),
            |found| is_edge(found, "ironafs-client", "ironafs-os", Rule::CoreOnDriver),
        ],
    },
    Case {
        name: "B11: a shipped normal dependency on test support",
        plant: |fixture| fixture.depend("ironafsd", "ironafs-test-support"),
        expect: &[|found| {
            is_edge(
                found,
                "ironafsd",
                "ironafs-test-support",
                Rule::ShippedOnTestOnly,
            )
        }],
    },
    Case {
        name: "an unclassified workspace crate",
        plant: |fixture| fixture.add_crate("ironafs-new", &[]),
        expect: &[|found| matches!(found, Violation::Unclassified(name) if name == "ironafs-new")],
    },
    Case {
        name: "a pure crate on a driver",
        plant: |fixture| fixture.depend("ironafs-auth", "ironafs-os"),
        expect: &[|found| is_edge(found, "ironafs-auth", "ironafs-os", Rule::PureOnNonPure)],
    },
    Case {
        name: "a pure crate on ironafs-client",
        plant: |fixture| fixture.depend("ironafs-config", "ironafs-client"),
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-config",
                "ironafs-client",
                Rule::PureOnNonPure,
            )
        }],
    },
    Case {
        name: "a layer crate on ironafs-client",
        plant: |fixture| fixture.depend("ironafs-fuse", "ironafs-client"),
        // ironafs-client brings ironafs-cache, ironafs-proto and ironafs-rx
        // with it: each is reported.
        expect: &[
            |found| {
                is_edge(
                    found,
                    "ironafs-fuse",
                    "ironafs-client",
                    Rule::LayerBypassesCore,
                )
            },
            |found| is_layer_bypass(found, &["ironafs-client"], "ironafs-cache"),
            |found| is_layer_bypass(found, &["ironafs-client"], "ironafs-proto"),
            |found| is_layer_bypass(found, &["ironafs-client"], "ironafs-rx"),
        ],
    },
    Case {
        name: "a layer crate reaching ironafs-cache through a pure crate",
        plant: |fixture| fixture.depend("ironafs-ipc", "ironafs-cache"),
        expect: &[
            |found| is_layer_bypass(found, &["ironafs-ipc"], "ironafs-cache"),
            |found| is_layer_bypass(found, &["ironafs-ipc", "ironafs-cache"], "ironafs-proto"),
            |found| {
                is_layer_bypass(
                    found,
                    &["ironafs-ipc", "ironafs-cache", "ironafs-proto"],
                    "ironafs-rx",
                )
            },
        ],
    },
    Case {
        name: "a layer crate on ironafs-cache under another name",
        plant: |fixture| {
            fixture.dependency_line(
                "ironafs-fuse",
                "state = { package = \"ironafs-cache\", path = \"../ironafs-cache\" }",
            );
        },
        expect: &[
            |found| {
                is_edge(
                    found,
                    "ironafs-fuse",
                    "ironafs-cache",
                    Rule::LayerBypassesCore,
                )
            },
            |found| is_layer_bypass(found, &["ironafs-cache"], "ironafs-proto"),
            |found| is_layer_bypass(found, &["ironafs-cache", "ironafs-proto"], "ironafs-rx"),
        ],
    },
    Case {
        name: "a layer crate on a workspace crate outside its list",
        plant: |fixture| fixture.depend("ironafs-fuse", "ironafs-auth"),
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-fuse",
                "ironafs-auth",
                Rule::LayerOutsideList,
            )
        }],
    },
    Case {
        name: "a layer crate on ironafs-time",
        plant: |fixture| fixture.depend("ironafs-fuse", "ironafs-time"),
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-fuse",
                "ironafs-time",
                Rule::LayerOutsideList,
            )
        }],
    },
    Case {
        name: "a layer crate on each protocol client",
        plant: |fixture| {
            fixture.add_crate("ironafs-rxgk", &[]);
            fixture.depend("ironafs-fuse", "ironafs-rx");
            fixture.depend("ironafs-fuse", "ironafs-rxkad");
            fixture.depend("ironafs-fuse", "ironafs-rxgk");
            fixture.depend("ironafs-fuse", "ironafs-proto");
        },
        // Each is reported as behind the core, and not also as outside the
        // layer's list.
        expect: &[
            |found| is_layer_bypass(found, &[], "ironafs-rx"),
            |found| is_layer_bypass(found, &[], "ironafs-rxkad"),
            |found| is_layer_bypass(found, &[], "ironafs-rxgk"),
            |found| is_layer_bypass(found, &[], "ironafs-proto"),
        ],
    },
    Case {
        name: "a layer crate reaching each protocol client and ironafs-xdr through ironafs-ipc",
        plant: |fixture| {
            fixture.add_crate("ironafs-rxgk", &[]);
            fixture.depend("ironafs-ipc", "ironafs-rx");
            fixture.depend("ironafs-ipc", "ironafs-rxkad");
            fixture.depend("ironafs-ipc", "ironafs-rxgk");
            fixture.depend("ironafs-ipc", "ironafs-proto");
            fixture.depend("ironafs-ipc", "ironafs-xdr");
        },
        // The IPC messages are XDR: ironafs-xdr is not behind the core.
        expect: &[
            |found| is_layer_bypass(found, &["ironafs-ipc"], "ironafs-rx"),
            |found| is_layer_bypass(found, &["ironafs-ipc"], "ironafs-rxkad"),
            |found| is_layer_bypass(found, &["ironafs-ipc"], "ironafs-rxgk"),
            |found| is_layer_bypass(found, &["ironafs-ipc"], "ironafs-proto"),
        ],
    },
    Case {
        name: "ironafs-rx on an AFS crate",
        plant: |fixture| fixture.depend("ironafs-rx", "ironafs-events"),
        expect: &[|found| is_edge(found, "ironafs-rx", "ironafs-events", Rule::RxKnowsAfs)],
    },
    Case {
        name: "a protocol crate on a client-side crate",
        plant: |fixture| fixture.depend("ironafs-proto", "ironafs-vfs"),
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-proto",
                "ironafs-vfs",
                Rule::ProtocolOnClientSide,
            )
        }],
    },
    Case {
        name: "ironafs-client on a driver",
        plant: |fixture| fixture.depend("ironafs-client", "ironafs-net"),
        // ironafs-net brings ironafs-os with it: both are reported. The
        // simulator, which uses ironafs-client, then reaches ironafs-net.
        expect: &[
            |found| is_edge(found, "ironafs-client", "ironafs-net", Rule::CoreOnDriver),
            |found| is_edge(found, "ironafs-client", "ironafs-os", Rule::CoreOnDriver),
            |found| is_linked(found, "ironafs-sim", "ironafs-net"),
        ],
    },
    Case {
        name: "a shipped crate on ironafs-sim",
        plant: |fixture| fixture.depend("ironafsd", "ironafs-sim"),
        expect: &[|found| is_edge(found, "ironafsd", "ironafs-sim", Rule::ShippedOnTestOnly)],
    },
    Case {
        name: "B11: a build dependency on ironafs-test-support",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafsd",
                "\n[build-dependencies]\nironafs-test-support = { path = \"../ironafs-test-support\" }\n",
            );
        },
        expect: &[|found| {
            is_edge(
                found,
                "ironafsd",
                "ironafs-test-support",
                Rule::ShippedOnTestOnly,
            )
        }],
    },
    Case {
        name: "a shipped crate on xtask",
        plant: |fixture| fixture.depend("ironafsd", "xtask"),
        // xtask brings ironafs-sim with it: both are reported.
        expect: &[
            |found| is_edge(found, "ironafsd", "xtask", Rule::OnAutomation),
            |found| is_edge(found, "ironafsd", "ironafs-sim", Rule::ShippedOnTestOnly),
        ],
    },
    Case {
        name: "an edge behind an optional feature",
        plant: |fixture| {
            fixture.dependency_line(
                "ironafs-config",
                "ironafs-os = { path = \"../ironafs-os\", optional = true }",
            );
            fixture.manifest_tail(
                "ironafs-config",
                "\n[features]\nhost = [\"dep:ironafs-os\"]\n",
            );
        },
        expect: &[|found| is_edge(found, "ironafs-config", "ironafs-os", Rule::PureOnNonPure)],
    },
    Case {
        name: "an edge on another platform only",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-auth",
                "\n[target.'cfg(windows)'.dependencies]\nironafs-os = { path = \"../ironafs-os\" }\n",
            );
        },
        expect: &[|found| is_edge(found, "ironafs-auth", "ironafs-os", Rule::PureOnNonPure)],
    },
    Case {
        name: "a local crate outside the workspace between a pure crate and a driver",
        plant: |fixture| {
            fixture.add_outside_crate("helper", &["ironafs-net"]);
            fixture.depend("ironafs-config", "helper");
        },
        // ironafs-net brings ironafs-os with it: both are reported.
        expect: &[
            |found| matches!(found, Violation::NotAMember { name, .. } if name == "helper"),
            |found| {
                matches!(found, Violation::ThirdParty { from, to }
                    if from == "ironafs-config" && to == "helper")
            },
            |found| {
                matches!(found, Violation::Edge { from, via, to, rule: Rule::PureOnNonPure }
                    if from == "ironafs-config" && to == "ironafs-net" && via == &["helper"])
            },
            |found| {
                matches!(found, Violation::Edge { from, via, to, rule: Rule::PureOnNonPure }
                    if from == "ironafs-config" && to == "ironafs-os" && via == &["helper", "ironafs-net"])
            },
        ],
    },
    Case {
        name: "a workspace crate outside crates/",
        plant: |fixture| {
            fixture.add_crate_at("tools/ironafs-cloudfiles", "ironafs-cloudfiles", &[]);
            fixture.depend("ironafsd", "ironafs-cloudfiles");
        },
        expect: &[
            |found| matches!(found, Violation::OutsideCrates { name, .. } if name == "ironafs-cloudfiles"),
        ],
    },
    Case {
        name: "a pure crate on a third-party crate",
        plant: |fixture| {
            fixture.add_third_party("bytes", &[]);
            fixture.depend("ironafs-config", "bytes");
        },
        expect: &[
            |found| matches!(found, Violation::ThirdParty { from, to } if from == "ironafs-config" && to == "bytes"),
        ],
    },
    Case {
        name: "the simulator and its test support on an async runtime",
        plant: |fixture| {
            fixture.add_third_party("tokio", &[]);
            fixture.depend("ironafs-sim", "tokio");
            fixture.depend("ironafs-test-support", "tokio");
        },
        expect: &[
            |found| is_third_party(found, "ironafs-sim", "tokio"),
            |found| is_third_party(found, "ironafs-test-support", "tokio"),
        ],
    },
    Case {
        name: "a layer crate on a third-party crate",
        plant: |fixture| {
            fixture.add_third_party("fuser", &[]);
            fixture.depend("ironafs-fuse", "fuser");
        },
        expect: &[
            |found| matches!(found, Violation::ThirdParty { from, to } if from == "ironafs-fuse" && to == "fuser"),
        ],
    },
    Case {
        name: "ironafs-client on a third-party crate",
        plant: |fixture| {
            fixture.add_third_party("socket2", &[]);
            fixture.depend("ironafs-client", "socket2");
        },
        expect: &[|found| is_third_party(found, "ironafs-client", "socket2")],
    },
    Case {
        name: "a driver on a third-party crate",
        plant: |fixture| {
            fixture.add_third_party("socket2", &[]);
            fixture.depend("ironafs-net", "socket2");
        },
        expect: &[|found| is_third_party(found, "ironafs-net", "socket2")],
    },
    Case {
        name: "a binary on a third-party crate",
        plant: |fixture| {
            fixture.add_third_party("clap", &[]);
            fixture.depend("ironafsd", "clap");
        },
        expect: &[|found| is_third_party(found, "ironafsd", "clap")],
    },
    Case {
        name: "ironafs-gss on a foreign-function crate its list does not name",
        plant: |fixture| {
            fixture.add_third_party("openssl-sys", &[]);
            fixture.depend("ironafs-gss", "openssl-sys");
        },
        expect: &[
            |found| is_third_party(found, "ironafs-gss", "openssl-sys"),
            |found| {
                matches!(found, Violation::CryptoOutsideHome { from, via, to }
                    if from == "ironafs-gss" && via.is_empty() && to == "openssl-sys")
            },
        ],
    },
    Case {
        name: "ironafs-os on a workspace crate outside its list",
        plant: |fixture| fixture.depend("ironafs-os", "ironafs-proto"),
        // A layer uses ironafs-os, so what ironafs-os reaches, a layer
        // reaches too.
        expect: &[
            |found| {
                is_edge(
                    found,
                    "ironafs-os",
                    "ironafs-proto",
                    Rule::DriverOutsideList,
                )
            },
            |found| is_layer_bypass(found, &["ironafs-os"], "ironafs-proto"),
            |found| is_layer_bypass(found, &["ironafs-os", "ironafs-proto"], "ironafs-rx"),
        ],
    },
    Case {
        name: "a cryptography crate outside ironafs-crypto and ironafs-os",
        plant: |fixture| {
            fixture.add_third_party("ring", &[]);
            fixture.depend("ironafs-client", "ring");
        },
        expect: &[
            |found| {
                matches!(found, Violation::CryptoOutsideHome { from, via, to }
                    if from == "ironafs-client" && via.is_empty() && to == "ring")
            },
            |found| is_third_party(found, "ironafs-client", "ring"),
        ],
    },
    Case {
        name: "a foreign-function crate reached through another third-party crate",
        plant: |fixture| {
            fixture.add_third_party("wrapper", &["libc"]);
            fixture.depend("ironafsd", "wrapper");
        },
        expect: &[
            |found| {
                matches!(found, Violation::CryptoOutsideHome { from, via, to }
                    if from == "ironafsd" && via == &["wrapper"] && to == "libc")
            },
            |found| is_third_party(found, "ironafsd", "wrapper"),
        ],
    },
    Case {
        name: "ironafs-budget with a production dependency",
        plant: |fixture| fixture.depend("ironafs-budget", "ironafs-time"),
        expect: &[|found| {
            matches!(found, Violation::DependencyTable { name, line, scope: DependencyScope::Production, .. }
                if name == "ironafs-budget" && line == "declares the normal ironafs-time")
        }],
    },
    Case {
        name: "ironafs-time with a dependency",
        plant: |fixture| fixture.depend("ironafs-time", "ironafs-crypto"),
        expect: &[|found| {
            matches!(found, Violation::HasDependency { name, dependency }
                if name == "ironafs-time" && dependency == "ironafs-crypto")
        }],
    },
    Case {
        name: "ironafs-events with a dependency",
        plant: |fixture| fixture.depend("ironafs-events", "ironafs-time"),
        expect: &[|found| {
            matches!(found, Violation::HasDependency { name, dependency }
                if name == "ironafs-events" && dependency == "ironafs-time")
        }],
    },
    Case {
        name: "ironafs-client with no library target",
        plant: |fixture| {
            fixture.file("ironafs-client", "src/lib.rs", None);
            fixture.file("ironafs-client", "src/main.rs", Some("fn main() {}\n"));
        },
        expect: &[
            |found| matches!(found, Violation::NoLibrary(name) if name == "ironafs-client"),
            |found| {
                matches!(found, Violation::ShippedTarget { name, target }
                    if name == "ironafs-client" && target == "bin")
            },
        ],
    },
    Case {
        name: "ironafs-client with a build script",
        plant: |fixture| fixture.file("ironafs-client", "build.rs", Some("fn main() {}\n")),
        expect: &[|found| {
            matches!(found, Violation::ShippedTarget { name, target }
                if name == "ironafs-client" && target == "custom-build")
        }],
    },
    Case {
        name: "a module named tests without #[cfg(test)]",
        plant: |fixture| {
            fixture.file(
                PLANTED_CRATE,
                "src/lib.rs",
                Some("mod codec;\nmod tests;\n"),
            );
        },
        expect: &[
            |found| is_source(found, "crates/ironafs-client/src/tests.rs", "std::fs"),
            |found| {
                is_source(
                    found,
                    "crates/ironafs-client/src/tests.rs",
                    "std::time::Instant",
                )
            },
        ],
    },
    Case {
        name: "a socket",
        plant: |fixture| {
            plant_source(
                fixture,
                "fn f() { let _ = std::net::UdpSocket::bind(a); }\n",
            );
        },
        expect: &[|found| is_planted(found, "std::net::UdpSocket::bind")],
    },
    Case {
        name: "std::fs imported",
        plant: |fixture| plant_source(fixture, "use std::fs;\n"),
        expect: &[|found| is_planted(found, "std::fs")],
    },
    Case {
        name: "std::fs through raw identifiers",
        plant: |fixture| plant_source(fixture, "fn f() { r#std::r#fs::read(p); }\n"),
        expect: &[|found| is_planted(found, "std::fs::read")],
    },
    Case {
        name: "std::fs in a grouped import",
        plant: |fixture| plant_source(fixture, "use std::{io::Read, fs::{self, File}};\n"),
        expect: &[|found| is_planted(found, "std::fs")],
    },
    Case {
        name: "a path's file-system method",
        plant: |fixture| {
            plant_source(
                fixture,
                "fn f(p: &std::path::Path) -> bool { p.exists() }\n",
            );
        },
        expect: &[|found| is_planted(found, "std::path::Path")],
    },
    Case {
        name: "a path type imported for its methods",
        plant: |fixture| {
            plant_source(
                fixture,
                "use std::path::PathBuf;\nfn f(p: PathBuf) -> bool { p.is_dir() }\n",
            );
        },
        expect: &[|found| is_planted(found, "std::path::PathBuf")],
    },
    Case {
        name: "std::os",
        plant: |fixture| plant_source(fixture, "use std::os::unix::net::UnixStream;\n"),
        expect: &[|found| is_planted(found, "std::os")],
    },
    Case {
        name: "std::process",
        plant: |fixture| plant_source(fixture, "fn f() { std::process::exit(1); }\n"),
        expect: &[|found| is_planted(found, "std::process")],
    },
    Case {
        name: "std::env",
        plant: |fixture| plant_source(fixture, "fn f() { let _ = std::env::var(\"X\"); }\n"),
        expect: &[|found| is_planted(found, "std::env")],
    },
    Case {
        name: "a standard stream",
        plant: |fixture| plant_source(fixture, "use std::io::{Write, stdout};\n"),
        expect: &[|found| is_planted(found, "std::io::stdout")],
    },
    Case {
        name: "std::io imported as a module",
        plant: |fixture| plant_source(fixture, "use std::io;\n"),
        expect: &[|found| is_planted(found, "std::io")],
    },
    Case {
        name: "a printing macro",
        plant: |fixture| plant_source(fixture, "fn f() { eprintln!(\"x\"); }\n"),
        expect: &[|found| is_planted(found, "eprintln!")],
    },
    Case {
        name: "the monotonic clock read directly",
        plant: |fixture| plant_source(fixture, "fn now() { std::time::Instant::now(); }\n"),
        expect: &[|found| is_planted(found, "std::time::Instant::now")],
    },
    Case {
        name: "the wall clock imported beside Duration",
        plant: |fixture| plant_source(fixture, "use std::time::{Duration, SystemTime};\n"),
        expect: &[|found| is_planted(found, "std::time::SystemTime")],
    },
    Case {
        name: "a glob of std::time",
        plant: |fixture| plant_source(fixture, "use std::time::*;\n"),
        expect: &[|found| is_planted(found, "std::time::*")],
    },
    Case {
        name: "a sleep",
        plant: |fixture| plant_source(fixture, "fn f(d: D) { std::thread::sleep(d); }\n"),
        expect: &[|found| is_planted(found, "sleep")],
    },
    Case {
        name: "a wait with a timeout",
        plant: |fixture| {
            plant_source(
                fixture,
                "fn f(r: &R, d: D) { let _ = r.recv_timeout(d); }\n",
            );
        },
        expect: &[|found| is_planted(found, "recv_timeout")],
    },
    Case {
        name: "a standard hash map",
        plant: |fixture| {
            plant_source(
                fixture,
                "use std::collections::HashMap;\nfn f() { let _ = HashMap::<u8, Vec<u8>>::new(); }\n",
            );
        },
        expect: &[|found| is_planted(found, "HashMap")],
    },
    Case {
        name: "a hash map with a fixed hasher",
        plant: |fixture| {
            plant_source(
                fixture,
                "fn f() { let _: HashMap<u8, u8, Fixed> = Default::default(); }\n",
            );
        },
        expect: &[|found| is_planted(found, "HashMap")],
    },
    Case {
        name: "a hash map behind a type alias",
        plant: |fixture| {
            plant_source(
                fixture,
                "type M = std::collections::HashMap<u8, u8>;\nfn f() -> M { M::new() }\n",
            );
        },
        expect: &[|found| is_planted(found, "HashMap")],
    },
    Case {
        name: "a hash set in a derived default",
        plant: |fixture| {
            plant_source(
                fixture,
                "#[derive(Default)]\npub struct S { seen: HashSet<u8> }\n",
            );
        },
        expect: &[|found| is_planted(found, "HashSet")],
    },
    Case {
        name: "the standard library's random hasher state",
        plant: |fixture| plant_source(fixture, "use std::hash::RandomState;\n"),
        expect: &[|found| is_planted(found, "RandomState")],
    },
    Case {
        name: "a backtrace",
        plant: |fixture| {
            plant_source(
                fixture,
                "fn f() { let _ = std::backtrace::Backtrace::capture(); }\n",
            );
        },
        expect: &[|found| is_planted(found, "std::backtrace")],
    },
    Case {
        name: "include! renamed by an import",
        plant: |fixture| plant_source(fixture, "use std::include as pull;\npull!(\"x.rs\");\n"),
        expect: &[
            |found| is_planted_text(found, 1, "include"),
            |found| is_planted(found, "std::include"),
            |found| is_planted(found, "include"),
        ],
    },
    Case {
        name: "println! renamed by an import",
        plant: |fixture| {
            plant_source(
                fixture,
                "use std::println as say;\nfn f() { say!(\"x\"); }\n",
            );
        },
        expect: &[
            |found| is_planted(found, "std::println"),
            |found| is_planted(found, "println"),
        ],
    },
    Case {
        name: "include! imported from a renamed core",
        plant: |fixture| {
            plant_source(
                fixture,
                "extern crate core as c;\nuse c::include as pull;\npull!(\"x.rs\");\n",
            );
        },
        expect: &[
            |found| is_planted_text(found, 2, "include"),
            |found| is_planted(found, "c::include"),
            |found| is_planted(found, "include"),
        ],
    },
    Case {
        name: "assembly renamed by an import",
        plant: |fixture| {
            plant_source(
                fixture,
                "use core::arch::global_asm as go;\ngo!(\"nop\");\n",
            );
        },
        expect: &[
            |found| is_planted(found, "core::arch::global_asm"),
            |found| is_planted(found, "global_asm"),
        ],
    },
    Case {
        name: "unsafe foreign functions",
        plant: |fixture| {
            plant_source(
                fixture,
                "unsafe extern \"C\" { safe fn getpid() -> i32; }\npub fn pid() -> i32 { getpid() }\n",
            );
        },
        expect: &[
            |found| is_planted(found, "unsafe"),
            |found| is_planted(found, "extern"),
        ],
    },
    Case {
        name: "assembly without an unsafe block",
        plant: |fixture| plant_source(fixture, "core::arch::global_asm!(\"nop\");\n"),
        expect: &[|found| is_planted(found, "global_asm!")],
    },
    Case {
        name: "a foreign-function definition",
        plant: |fixture| plant_source(fixture, "pub extern \"C\" fn callback() {}\n"),
        expect: &[|found| is_planted(found, "extern")],
    },
    Case {
        name: "the standard library renamed",
        plant: |fixture| plant_source(fixture, "use std as host;\n"),
        expect: &[|found| is_planted(found, "std")],
    },
    Case {
        name: "the standard library passed to a macro",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! v { ($($t:tt)*) => { std $($t)* }; }\nfn f() { v!(::fs::read(p)); }\n",
            );
        },
        expect: &[|found| is_planted(found, "std")],
    },
    Case {
        name: "a macro path fragment",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! v { ($i:ident) => { use $i::fs as mfs; }; }\nv!(core);\n",
            );
        },
        expect: &[|found| is_planted(found, "$i::")],
    },
    Case {
        name: "include! called through a macro fragment",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! call { ($m:ident) => { $m!(\"../../ironafs-net/src/lib.rs\"); }; }\n\
                 call!(include);\n",
            );
        },
        expect: &[
            |found| is_planted_text(found, 2, "include"),
            |found| is_planted(found, "$m!"),
            |found| is_planted(found, "include"),
        ],
    },
    Case {
        name: "include! joined to its bang by a macro",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! pull { ($bang:tt $name:ident) => { $name $bang(\"../../ironafs-net/src/lib.rs\"); }; }\n\
                 pull!(! include);\n",
            );
        },
        expect: &[
            |found| is_planted_text(found, 2, "include"),
            |found| is_planted(found, "include"),
        ],
    },
    Case {
        name: "global_asm! joined to its bang by a macro",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! pull { ($bang:tt $name:ident) => { $name $bang(\"nop\"); }; }\n\
                 pull!(! global_asm);\n",
            );
        },
        expect: &[|found| is_planted(found, "global_asm")],
    },
    Case {
        name: "println! joined to its bang by a macro",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! pull { ($bang:tt $name:ident) => { $name $bang(\"x\"); }; }\n\
                 fn f() { pull!(! println); }\n",
            );
        },
        expect: &[|found| is_planted(found, "println")],
    },
    Case {
        name: "a path attribute whose brackets are a macro fragment",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! load { ($group:tt) => { # $group mod net; }; }\n\
                 load!([path = \"../../ironafs-net/src/lib.rs\"]);\n",
            );
        },
        expect: &[|found| is_planted(found, "#")],
    },
    Case {
        name: "a path attribute built from a macro fragment",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! load { ($a:meta) => { #[$a] mod net; }; }\n\
                 load!(path = \"../../ironafs-net/src/lib.rs\");\n",
            );
        },
        expect: &[|found| is_planted(found, "#[$")],
    },
    Case {
        name: "a module loaded by a path attribute",
        plant: |fixture| {
            plant_source(
                fixture,
                "#[path = \"../../ironafs-net/src/lib.rs\"]\nmod net;\n",
            );
        },
        expect: &[|found| is_planted(found, "#[path]")],
    },
    Case {
        name: "source pulled in by include!",
        plant: |fixture| {
            plant_source(fixture, "include!(\"../../ironafs-net/src/lib.rs\");\n");
        },
        expect: &[
            |found| is_planted_text(found, 1, "include"),
            |found| is_planted(found, "include!"),
        ],
    },
    Case {
        name: "include! hidden behind a string with a suffix",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! drop_all { ($($t:tt)*) => {}; }\n\
                 drop_all!(\"\"r\"\\\" \");\n\
                 include!(\"../../ironafs-net/src/lib.rs\"); // \"\n",
            );
        },
        expect: &[
            |found| is_planted_text(found, 3, "include"),
            is_planted_unreadable,
        ],
    },
    Case {
        name: "include! after a lifetime spelled like a raw string's prefix",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! drop_all { ($($t:tt)*) => {}; }\n\
                 drop_all!('r\"\\\" \");\n\
                 include!(\"../../ironafs-net/src/lib.rs\"); // \"\n",
            );
        },
        expect: &[
            |found| is_planted_text(found, 3, "include"),
            |found| is_planted(found, "include!"),
        ],
    },
    Case {
        name: "a shebang line the compiler skips unread",
        plant: |fixture| plant_source(fixture, "#!/usr/bin/env x \"\nfn f() {} // \"\n"),
        expect: &[is_planted_unreadable],
    },
    Case {
        name: "a frontmatter fence whose content the compiler skips unread",
        plant: |fixture| plant_source(fixture, "\n---\nx = \"\n---\nfn f() {} // \"\n"),
        expect: &[is_planted_unreadable],
    },
    Case {
        name: "a file read at compile time by include_str!",
        plant: |fixture| {
            plant_source(
                fixture,
                "const KEY: &str = include_str!(\"../../../deploy/secret.key\");\n",
            );
        },
        expect: &[
            |found| is_planted(found, "include_str!"),
            |found| is_planted_text(found, 1, "include_str"),
        ],
    },
    Case {
        name: "include_bytes! joined to its bang by a macro",
        plant: |fixture| {
            plant_source(
                fixture,
                "macro_rules! pull { ($bang:tt $name:ident) => { $name $bang(\"/etc/passwd\"); }; }\n\
                 pull!(! include_bytes);\n",
            );
        },
        expect: &[
            |found| is_planted(found, "include_bytes"),
            |found| is_planted_text(found, 2, "include_bytes"),
        ],
    },
    Case {
        name: "a file-reading macro named in a file the scan does not compile",
        plant: |fixture| {
            fixture.file(
                PLANTED_CRATE,
                "tests/it/main.rs",
                Some("// include_bytes!(\"x\")\n"),
            );
        },
        expect: &[|found| {
            matches!(found, Violation::NamedInText { file, line: 1, word: "include_bytes" }
                if file == Path::new("crates/ironafs-client/tests/it/main.rs"))
        }],
    },
    Case {
        name: "include! hidden by a C string prefix an older edition does not have",
        plant: |fixture| {
            fixture.edition(PLANTED_CRATE, "edition = \"2018\"");
            plant_source(
                fixture,
                "macro_rules! drop_all { ($($t:tt)*) => {}; }\n\
                 drop_all!(cr\"\\\" \");\n\
                 include!(\"../../ironafs-net/src/lib.rs\"); // \"\n",
            );
        },
        expect: &[
            |found| is_without_edition(found, PLANTED_CRATE),
            |found| is_edition(found, PLANTED_CRATE, "2018"),
            |found| is_planted_text(found, 3, "include"),
        ],
    },
    Case {
        name: "a target in an older edition than its package",
        plant: |fixture| {
            fixture.manifest_tail("ironafs-xdr", "\n[lib]\nedition = \"2021\"\n");
        },
        expect: &[
            |found| is_without_edition(found, "ironafs-xdr"),
            |found| is_edition(found, "ironafs-xdr", "2021"),
        ],
    },
    Case {
        name: "a package in the workspace's edition named outright",
        plant: |fixture| fixture.edition("ironafs-cache", "edition = \"2024\""),
        expect: &[|found| is_without_edition(found, "ironafs-cache")],
    },
    Case {
        name: "a pure crate with an empty lints table",
        plant: |fixture| fixture.lints("ironafs-auth", "\n[lints]\n"),
        expect: &[|found| is_without_lints(found, "ironafs-auth")],
    },
    Case {
        name: "a binary that overrides the workspace lints",
        plant: |fixture| {
            fixture.lints("ironafsd", "\n[lints.rust]\nunsafe_code = \"allow\"\n");
        },
        expect: &[|found| is_without_lints(found, "ironafsd")],
    },
    Case {
        name: "a lints table only inside a multi-line string",
        plant: |fixture| {
            fixture.lints(
                "ironafsd",
                "\n[package.metadata.notes]\ntext = \"\"\"\n[lints]\nworkspace = true\n[notes]\n\"\"\"\n",
            );
        },
        expect: &[
            |found| is_without_edition(found, "ironafsd"),
            |found| is_without_lints(found, "ironafsd"),
        ],
    },
    Case {
        name: "ironafs-os allowing unsafe code in its own table",
        plant: |fixture| fixture.lints("ironafs-os", "\n[lints.rust]\nunsafe_code = \"allow\"\n"),
        expect: &[|found| is_own_lints(found, "ironafs-os")],
    },
    Case {
        name: "ironafs-os lowering a lint the workspace sets",
        plant: |fixture| {
            fixture.lints(
                "ironafs-os",
                &format!("{OS_LINTS}unsafe_op_in_unsafe_fn = \"allow\"\n"),
            );
        },
        expect: &[|found| is_own_lints(found, "ironafs-os")],
    },
    Case {
        name: "ironafs-os inheriting the workspace table, which forbids its sites",
        plant: |fixture| fixture.lints("ironafs-os", "\n[lints]\nworkspace = true\n"),
        expect: &[|found| is_own_lints(found, "ironafs-os")],
    },
    Case {
        name: "a target-scoped lints table",
        plant: |fixture| {
            fixture.lints(
                "ironafs-net",
                "\n[lints]\nworkspace = true\n\n[target.'cfg(unix)'.lints.rust]\nunsafe_code = \"allow\"\n",
            );
        },
        expect: &[|found| is_without_lints(found, "ironafs-net")],
    },
    Case {
        name: "the gate-only ironafs-disk with a normal dependency",
        plant: |fixture| fixture.depend("ironafs-disk", "ironafs-time"),
        // Its driver list is empty in this phase: both rules report it.
        expect: &[
            |found| is_gate_only_table(found, "normal ironafs-time"),
            |found| {
                is_edge(
                    found,
                    "ironafs-disk",
                    "ironafs-time",
                    Rule::DriverOutsideList,
                )
            },
        ],
    },
    Case {
        name: "the gate-only ironafs-disk with a build dependency",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-disk",
                "\n[build-dependencies]\nironafs-time = { path = \"../ironafs-time\" }\n",
            );
        },
        expect: &[
            |found| is_gate_only_table(found, "build ironafs-time"),
            |found| {
                is_edge(
                    found,
                    "ironafs-disk",
                    "ironafs-time",
                    Rule::DriverOutsideList,
                )
            },
        ],
    },
    Case {
        name: "the gate-only ironafs-disk with a development dependency",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-disk",
                "\n[dev-dependencies]\nironafs-test-support = { path = \"../ironafs-test-support\" }\n",
            );
        },
        expect: &[|found| is_gate_only_table(found, "dev ironafs-test-support")],
    },
    Case {
        name: "the gate-only ironafs-disk with a target-specific development dependency",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-disk",
                "\n[target.'cfg(all(unix, windows))'.dev-dependencies]\nironafs-time = { path = \"../ironafs-time\" }\n",
            );
        },
        expect: &[|found| is_gate_only_table(found, "dev ironafs-time")],
    },
    Case {
        name: "the gate-only ironafs-disk with a third-party development dependency",
        plant: |fixture| {
            fixture.add_third_party("plain", &[]);
            fixture.manifest_tail("ironafs-disk", "\n[dev-dependencies]\nplain = \"1\"\n");
        },
        expect: &[|found| is_gate_only_table(found, "dev plain")],
    },
    Case {
        name: "the gate-only ironafs-disk with a third-party dependency",
        plant: |fixture| {
            fixture.add_third_party("plain", &[]);
            fixture.depend("ironafs-disk", "plain");
        },
        expect: &[
            |found| is_gate_only_table(found, "normal plain"),
            |found| is_third_party(found, "ironafs-disk", "plain"),
        ],
    },
    Case {
        name: "ironafs-disk with its own lints table",
        plant: |fixture| {
            fixture.lints(
                "ironafs-disk",
                "\n[lints.rust]\nunsafe_code = \"allow\"\n\n[features]\nfault = []\n",
            );
        },
        expect: &[|found| is_without_lints(found, "ironafs-disk")],
    },
    Case {
        name: "ironafs-test-support with a featureless development dependency on ironafs-disk",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-test-support",
                concat!("\n[dev-dependencies]\n", on_disk!(""), "\n"),
            );
        },
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-test-support",
                "ironafs-disk",
                Rule::SupportOnDisk,
            )
        }],
    },
    Case {
        name: "ironafs-test-support depending on ironafs-disk",
        plant: |fixture| fixture.depend("ironafs-test-support", "ironafs-disk"),
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-test-support",
                "ironafs-disk",
                Rule::SupportOnDisk,
            )
        }],
    },
    Case {
        name: "ironafs-net with a development dependency on ironafs-disk",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-net",
                concat!("\n[dev-dependencies]\n", on_disk!(""), "\n"),
            );
        },
        expect: &[|found| is_linked(found, "ironafs-net", "ironafs-disk")],
    },
    Case {
        name: "ironafs-disk with a development dependency on ironafs-net",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-disk",
                "\n[dev-dependencies]\nironafs-net = { path = \"../ironafs-net\" }\n",
            );
        },
        // The gate-only phase refuses every dependency as well.
        expect: &[
            |found| is_linked(found, "ironafs-disk", "ironafs-net"),
            |found| is_gate_only_table(found, "dev ironafs-net"),
        ],
    },
    Case {
        name: "ironafs-disk with a development dependency on ironafs-sim",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-disk",
                "\n[dev-dependencies]\nironafs-sim = { path = \"../ironafs-sim\" }\n",
            );
        },
        expect: &[
            |found| is_linked(found, "ironafs-disk", "ironafs-sim"),
            |found| is_gate_only_table(found, "dev ironafs-sim"),
        ],
    },
    Case {
        name: "ironafs-sim on ironafs-disk",
        plant: |fixture| fixture.depend("ironafs-sim", "ironafs-disk"),
        expect: &[|found| is_linked(found, "ironafs-sim", "ironafs-disk")],
    },
    Case {
        name: "ironafs-sim with a development dependency on ironafs-net",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-sim",
                "\n[dev-dependencies]\nironafs-net = { path = \"../ironafs-net\" }\n",
            );
        },
        expect: &[|found| is_linked(found, "ironafs-sim", "ironafs-net")],
    },
    Case {
        name: "ironafs-net with a development dependency on ironafs-sim",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-net",
                "\n[dev-dependencies]\nironafs-sim = { path = \"../ironafs-sim\" }\n",
            );
        },
        expect: &[|found| is_linked(found, "ironafs-net", "ironafs-sim")],
    },
    Case {
        name: "ironafs-sim reaching ironafs-net through a binary",
        plant: |fixture| fixture.depend("ironafs-sim", "ironafsd"),
        expect: &[|found| {
            matches!(found, Violation::Edge { from, via, to, rule: Rule::RealAndSimulatedLinked }
                if from == "ironafs-sim" && to == "ironafs-net" && via == &["ironafsd"])
        }],
    },
    Case {
        name: "a pure crate on ironafs-disk",
        plant: |fixture| fixture.depend("ironafs-auth", "ironafs-disk"),
        expect: &[|found| is_edge(found, "ironafs-auth", "ironafs-disk", Rule::PureOnNonPure)],
    },
    Case {
        name: "a layer crate on ironafs-disk",
        plant: |fixture| fixture.depend("ironafs-fuse", "ironafs-disk"),
        expect: &[|found| {
            is_edge(
                found,
                "ironafs-fuse",
                "ironafs-disk",
                Rule::LayerBypassesCore,
            )
        }],
    },
    Case {
        name: "ironafs-client on ironafs-disk",
        plant: |fixture| fixture.depend("ironafs-client", "ironafs-disk"),
        // The simulator, which uses ironafs-client, then reaches it too.
        expect: &[
            |found| is_edge(found, "ironafs-client", "ironafs-disk", Rule::CoreOnDriver),
            |found| is_linked(found, "ironafs-sim", "ironafs-disk"),
        ],
    },
    Case {
        name: "ironafs-disk without the fault feature",
        plant: |fixture| {
            fixture.remove_dependency_line("xtask", XTASK_ASKS_FOR_FAULT);
            fixture.lints(
                "ironafs-disk",
                "\n[lints]\nworkspace = true\n\n[features]\nother = []\n",
            );
        },
        expect: &[
            |found| matches!(found, Violation::FaultUndeclared(name) if name == "ironafs-disk"),
        ],
    },
    Case {
        name: "the fault feature on by default",
        plant: |fixture| fixture.manifest_tail("ironafs-disk", "default = [\"fault\"]\n"),
        expect: &[|found| {
            matches!(found, Violation::FaultByDefault { name, via }
                if name == "ironafs-disk" && via.is_empty())
        }],
    },
    Case {
        name: "the fault feature on by default through another feature",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-disk",
                "default = [\"extra\"]\nextra = [\"fault\"]\n",
            );
        },
        expect: &[|found| {
            matches!(found, Violation::FaultByDefault { name, via }
                if name == "ironafs-disk" && via == &["extra"])
        }],
    },
    Case {
        name: "a test-only crate the graph rules allow asking for the fault feature",
        plant: |fixture| {
            fixture.add_crate("ironafs-bans-canary", &[]);
            fixture.dependency_line("ironafs-bans-canary", on_disk!(", features = [\"fault\"]"));
        },
        expect: &[|found| is_requested(found, "ironafs-bans-canary", "fault")],
    },
    Case {
        name: "a shipped crate asking for the fault feature",
        plant: |fixture| fixture.dependency_line("ironafsd", on_disk!(", features = [\"fault\"]")),
        expect: &[|found| is_requested(found, "ironafsd", "fault")],
    },
    Case {
        name: "a shipped crate asking for the fault feature in a development dependency",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-cache",
                concat!(on_disk!(", features = [\"fault\"]"), "\n"),
            );
        },
        expect: &[|found| is_requested(found, "ironafs-cache", "fault")],
    },
    Case {
        name: "a shipped crate asking for a feature that turns the fault feature on",
        plant: |fixture| {
            fixture.manifest_tail("ironafs-disk", "extra = [\"fault\"]\n");
            fixture.dependency_line("ironafsd", on_disk!(", features = [\"extra\"]"));
        },
        expect: &[|found| is_requested(found, "ironafsd", "extra")],
    },
    Case {
        name: "a shipped crate asking for the fault feature under another name",
        plant: |fixture| {
            fixture.dependency_line(
                "ironafsd",
                "disk = { package = \"ironafs-disk\", path = \"../ironafs-disk\", features = [\"fault\"] }",
            );
        },
        expect: &[|found| is_requested(found, "ironafsd", "fault")],
    },
    Case {
        name: "xtask forwarding the fault feature from its own features",
        plant: |fixture| {
            fixture.manifest_tail(
                "xtask",
                "\n[features]\nexercise = [\"ironafs-disk/fault\"]\n",
            );
        },
        expect: &[|found| is_forwarded(found, "xtask", "exercise", "ironafs-disk/fault")],
    },
    Case {
        name: "xtask turning on an optional dependency that asks for the fault feature",
        plant: |fixture| {
            fixture.remove_dependency_line("xtask", XTASK_ASKS_FOR_FAULT);
            fixture.dependency_line(
                "xtask",
                on_disk!(", optional = true, features = [\"fault\"]"),
            );
            fixture.manifest_tail("xtask", "\n[features]\nexercise = [\"dep:ironafs-disk\"]\n");
        },
        expect: &[|found| is_forwarded(found, "xtask", "exercise", "dep:ironafs-disk")],
    },
    Case {
        name: "a shipped crate forwarding the fault feature from its own features",
        plant: |fixture| {
            fixture.dependency_line("ironafsd", on_disk!(""));
            fixture.manifest_tail(
                "ironafsd",
                "\n[features]\nfaults = [\"ironafs-disk/fault\"]\n",
            );
        },
        expect: &[|found| is_forwarded(found, "ironafsd", "faults", "ironafs-disk/fault")],
    },
    Case {
        name: "a test-only crate forwarding the fault feature weakly under another name",
        plant: |fixture| {
            fixture.add_crate("ironafs-bans-canary", &[]);
            fixture.dependency_line(
                "ironafs-bans-canary",
                "d = { package = \"ironafs-disk\", path = \"../ironafs-disk\", optional = true }",
            );
            // Turning the dependency on asks for nothing; the weak request does.
            fixture.manifest_tail(
                "ironafs-bans-canary",
                "\n[features]\nx = [\"dep:d\"]\ny = [\"d?/fault\"]\n",
            );
        },
        expect: &[|found| is_forwarded(found, "ironafs-bans-canary", "y", "d?/fault")],
    },
    Case {
        name: "a layer crate reaching ironafs-disk through a crate its list allows",
        plant: |fixture| fixture.depend("ironafs-ipc", "ironafs-disk"),
        expect: &[
            |found| is_edge(found, "ironafs-ipc", "ironafs-disk", Rule::PureOnNonPure),
            |found| is_layer_bypass(found, &["ironafs-ipc"], "ironafs-disk"),
        ],
    },
    Case {
        name: "a shipped crate asking for the fault feature on an optional dependency",
        plant: |fixture| {
            fixture.dependency_line(
                "ironafsd",
                on_disk!(", optional = true, features = [\"fault\"]"),
            );
            fixture.manifest_tail("ironafsd", "\n[features]\ndisk = [\"dep:ironafs-disk\"]\n");
        },
        expect: &[
            |found| is_requested(found, "ironafsd", "fault"),
            |found| is_forwarded(found, "ironafsd", "disk", "dep:ironafs-disk"),
        ],
    },
    Case {
        name: "xtask turning on an asking optional dependency through a strong feature path",
        plant: |fixture| {
            fixture.remove_dependency_line("xtask", XTASK_ASKS_FOR_FAULT);
            fixture.manifest_tail("ironafs-disk", "harmless = []\n");
            fixture.dependency_line(
                "xtask",
                "d = { package = \"ironafs-disk\", path = \"../ironafs-disk\", optional = true, features = [\"fault\"] }",
            );
            fixture.manifest_tail("xtask", "\n[features]\nx = [\"d/harmless\"]\n");
        },
        // Cargo also gives the optional dependency its implicit feature.
        expect: &[
            |found| is_forwarded(found, "xtask", "x", "d/harmless"),
            |found| is_forwarded(found, "xtask", "d", "dep:d"),
        ],
    },
    Case {
        name: "a third-party crate asking for the fault feature through a patch",
        plant: |fixture| {
            fixture.add_third_party("helper", &[]);
            fixture.dependency_line(
                "helper",
                "ironafs-disk = { version = \"0.0.0\", features = [\"fault\"] }",
            );
            fixture.depend("xtask", "helper");
            fixture.workspace_tail(
                "\n[patch.crates-io]\nironafs-disk = { path = \"crates/ironafs-disk\" }\n",
            );
        },
        expect: &[|found| is_requested(found, "helper", "fault")],
    },
    Case {
        name: "a shipped crate asking for the fault feature of a custom-named rlib",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-disk",
                "\n[lib]\nname = \"gate\"\ncrate-type = [\"rlib\"]\n",
            );
            fixture.dependency_line("ironafsd", on_disk!(", features = [\"fault\"]"));
        },
        expect: &[|found| is_requested(found, "ironafsd", "fault")],
    },
    Case {
        name: "a shipped crate asking for the fault feature under its own name as a rename",
        plant: |fixture| {
            fixture.manifest_tail("ironafs-disk", "\n[lib]\nname = \"gate\"\n");
            fixture.dependency_line(
                "ironafsd",
                "ironafs-disk = { package = \"ironafs-disk\", path = \"../ironafs-disk\", features = [\"fault\"] }",
            );
        },
        expect: &[|found| is_requested(found, "ironafsd", "fault")],
    },
    Case {
        name: "a binary-only crate asking for the fault feature in a development dependency",
        plant: |fixture| {
            fixture.add_crate("ironafs-cli", &[]);
            fixture.file("ironafs-cli", "src/lib.rs", None);
            fixture.file("ironafs-cli", "src/main.rs", Some("fn main() {}\n"));
            fixture.manifest_tail(
                "ironafs-cli",
                concat!(
                    "\n[dev-dependencies]\n",
                    on_disk!(", features = [\"fault\"]"),
                    "\n"
                ),
            );
        },
        expect: &[|found| is_requested(found, "ironafs-cli", "fault")],
    },
    Case {
        name: "a shipped crate declaring ironafs-disk twice, the development one asking for fault",
        plant: |fixture| {
            fixture.dependency_line("ironafsd", on_disk!(""));
            fixture.manifest_tail(
                "ironafsd",
                concat!(
                    "\n[dev-dependencies]\n",
                    on_disk!(", features = [\"fault\"]"),
                    "\n"
                ),
            );
        },
        expect: &[|found| is_requested(found, "ironafsd", "fault")],
    },
    Case {
        name: "ironafs-disk asking itself for the fault feature in a development dependency",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-disk",
                "\n[dev-dependencies]\nironafs-disk = { path = \".\", features = [\"fault\"] }\n",
            );
        },
        expect: &[
            |found| is_gate_only_table(found, "dev ironafs-disk"),
            |found| is_requested(found, "ironafs-disk", "fault"),
        ],
    },
    Case {
        name: "a shipped crate forwarding a feature of ironafs-disk that turns fault on",
        plant: |fixture| {
            fixture.manifest_tail("ironafs-disk", "extra = [\"fault\"]\n");
            fixture.dependency_line("ironafsd", on_disk!(""));
            fixture.manifest_tail("ironafsd", "\n[features]\nf = [\"ironafs-disk/extra\"]\n");
        },
        expect: &[|found| is_forwarded(found, "ironafsd", "f", "ironafs-disk/extra")],
    },
    Case {
        name: "xtask turning on an optional dependency that asks for a feature turning fault on",
        plant: |fixture| {
            fixture.remove_dependency_line("xtask", XTASK_ASKS_FOR_FAULT);
            fixture.manifest_tail("ironafs-disk", "extra = [\"fault\"]\n");
            fixture.dependency_line(
                "xtask",
                on_disk!(", optional = true, features = [\"extra\"]"),
            );
            fixture.manifest_tail("xtask", "\n[features]\ngo = [\"dep:ironafs-disk\"]\n");
        },
        expect: &[|found| is_forwarded(found, "xtask", "go", "dep:ironafs-disk")],
    },
    Case {
        name: "a shipped crate asking for the fault feature in a build dependency",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafsd",
                concat!(
                    "\n[build-dependencies]\n",
                    on_disk!(", features = [\"fault\"]"),
                    "\n"
                ),
            );
        },
        expect: &[|found| is_requested(found, "ironafsd", "fault")],
    },
    Case {
        name: "a shipped crate asking for the fault feature on a platform no build targets",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafsd",
                concat!(
                    "\n[target.'cfg(all(unix, windows))'.dependencies]\n",
                    on_disk!(", features = [\"fault\"]"),
                    "\n"
                ),
            );
        },
        expect: &[|found| is_requested(found, "ironafsd", "fault")],
    },
    Case {
        name: "ironafs-sim on ironafs-net on a platform no build targets",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-sim",
                "\n[target.'cfg(all(unix, windows))'.dependencies]\n\
                 ironafs-net = { path = \"../ironafs-net\" }\n",
            );
        },
        expect: &[|found| is_linked(found, "ironafs-sim", "ironafs-net")],
    },
];

/// Where a case's namesake comes from.
enum Source {
    /// The fixture's registry copy.
    Registry,
    /// A local crate outside the workspace.
    Outside,
}

/// A planted case with a namesake of `name` from `place`: the runner finds
/// that one non-member in the loaded graph and requires every `Namesake`
/// violation to carry its id exactly.
struct Named {
    case: Case,
    name: &'static str,
    place: Source,
}

const NAMED: &[Named] = &[
    Named {
        case: Case {
            name: "a crate asking a registry namesake of ironafs-disk for a feature the home's \
                   turns fault on with",
            plant: |fixture| {
                // The workspace disk, renamed `d`, has a library named `d` too.
                fixture.manifest_tail(
                    "ironafs-disk",
                    "extra = [\"fault\"]\n\n[lib]\nname = \"d\"\n",
                );
                fixture.add_third_party("ironafs-disk", &[]);
                fixture.third_party_tail("ironafs-disk", "\n[features]\nextra = []\n");
                fixture.add_crate("ironafs-bans-canary", &[]);
                fixture.dependency_line(
                    "ironafs-bans-canary",
                    "d = { package = \"ironafs-disk\", path = \"../ironafs-disk\" }",
                );
                fixture.dependency_line(
                    "ironafs-bans-canary",
                    "ironafs-disk = { version = \"1\", features = [\"extra\"] }",
                );
            },
            // The namesake is refused, and the declaration is read as one of the
            // workspace crate, whose `extra` turns `fault` on.
            expect: &[
                |found| is_namesake(found, "ironafs-disk"),
                |found| is_requested(found, "ironafs-bans-canary", "extra"),
            ],
        },
        name: "ironafs-disk",
        place: Source::Registry,
    },
    Named {
        case: Case {
            name: "ironafs-test-support on a registry namesake of ironafs-disk",
            plant: |fixture| {
                fixture.add_third_party("ironafs-disk", &[]);
                fixture.dependency_line("ironafs-test-support", "ironafs-disk = \"1\"");
            },
            expect: &[
                |found| is_namesake(found, "ironafs-disk"),
                |found| is_third_party(found, "ironafs-test-support", "ironafs-disk"),
                |found| {
                    is_edge(
                        found,
                        "ironafs-test-support",
                        "ironafs-disk",
                        Rule::SupportOnDisk,
                    )
                },
            ],
        },
        name: "ironafs-disk",
        place: Source::Registry,
    },
    Named {
        case: Case {
            name: "ironafs-net with a development dependency on a registry namesake of ironafs-sim",
            plant: |fixture| {
                fixture.add_third_party("ironafs-sim", &[]);
                fixture.manifest_tail("ironafs-net", "\n[dev-dependencies]\nironafs-sim = \"1\"\n");
            },
            expect: &[
                |found| is_namesake(found, "ironafs-sim"),
                |found| is_linked(found, "ironafs-net", "ironafs-sim"),
            ],
        },
        name: "ironafs-sim",
        place: Source::Registry,
    },
    Named {
        case: Case {
            name: "xtask on a registry namesake of ironafs-sim",
            plant: |fixture| {
                fixture.add_third_party("ironafs-sim", &[]);
                fixture.dependency_line(
                    "xtask",
                    "sim = { package = \"ironafs-sim\", version = \"1\" }",
                );
            },
            expect: &[|found| is_namesake(found, "ironafs-sim")],
        },
        name: "ironafs-sim",
        place: Source::Registry,
    },
    Named {
        case: Case {
            name: "xtask on a local namesake of ironafs-net outside the workspace",
            plant: |fixture| {
                fixture.add_outside_crate("ironafs-net", &[]);
                // Cargo refuses two local packages of one name and version.
                fixture.outside_version("ironafs-net", "9.0.0");
                fixture.dependency_line(
                    "xtask",
                    "net = { package = \"ironafs-net\", path = \"../../../outside/ironafs-net\" }",
                );
            },
            expect: &[
                |found| matches!(found, Violation::NotAMember { name, .. } if name == "ironafs-net"),
                |found| is_namesake(found, "ironafs-net"),
            ],
        },
        name: "ironafs-net",
        place: Source::Outside,
    },
    Named {
        case: Case {
            name: "a layer crate whose declaration of ironafs-net resolves to a registry namesake",
            plant: |fixture| {
                fixture.add_third_party("ironafs-net", &[]);
                fixture.dependency_line("ironafs-fuse", "ironafs-net = \"1\"");
            },
            // The declaration is one of the workspace ironafs-net, which is
            // outside a layer's list, whatever Cargo resolved it to, and
            // takes the layer on to ironafs-rx.
            expect: &[
                |found| is_namesake(found, "ironafs-net"),
                |found| is_third_party(found, "ironafs-fuse", "ironafs-net"),
                |found| is_edge(found, "ironafs-fuse", "ironafs-net", Rule::LayerOutsideList),
                |found| is_layer_bypass(found, &["ironafs-net"], "ironafs-rx"),
            ],
        },
        name: "ironafs-net",
        place: Source::Registry,
    },
];

/// A planted case whose declaration Cargo leaves without an edge: the
/// package `from` declares `to`, and before the rules run the loaded graph
/// is shown to hold that declaration and no edge from `from` to the member
/// `to`, so what the case proves is the declaration rule, not the graph.
struct Inactive {
    case: Case,
    from: &'static str,
    to: &'static str,
}

const INACTIVE: &[Inactive] = &[
    Inactive {
        case: Case {
            name: "a third-party crate asking for the fault feature behind a feature no one turns on",
            plant: |fixture| {
                fixture.add_third_party("helper", &[]);
                fixture.dependency_line(
                    "helper",
                    "ironafs-disk = { version = \"0.0.0\", optional = true, features = [\"fault\"] }",
                );
                fixture.manifest_tail("helper", "\n[features]\nx = [\"dep:ironafs-disk\"]\n");
                fixture.depend("xtask", "helper");
                fixture.workspace_tail(
                    "\n[patch.crates-io]\nironafs-disk = { path = \"crates/ironafs-disk\" }\n",
                );
            },
            expect: &[
                |found| is_requested(found, "helper", "fault"),
                |found| is_forwarded(found, "helper", "x", "dep:ironafs-disk"),
            ],
        },
        from: "helper",
        to: "ironafs-disk",
    },
    Inactive {
        case: Case {
            name: "ironafs-sim reaching ironafs-net through a third-party crate's inactive dependency",
            plant: |fixture| {
                fixture.add_third_party("relay", &[]);
                fixture.dependency_line(
                    "relay",
                    "ironafs-net = { version = \"0.0.0\", optional = true }",
                );
                fixture.depend("ironafs-sim", "relay");
                fixture.workspace_tail(
                    "\n[patch.crates-io]\nironafs-net = { path = \"crates/ironafs-net\" }\n",
                );
            },
            expect: &[|found| {
                matches!(found, Violation::Edge { from, via, to, rule: Rule::RealAndSimulatedLinked }
                    if from == "ironafs-sim" && to == "ironafs-net" && via == &["relay"])
            }],
        },
        from: "relay",
        to: "ironafs-net",
    },
    Inactive {
        case: Case {
            name: "ironafs-sim reaching ironafs-net through a third-party crate's inactive build \
                   dependency",
            plant: |fixture| {
                fixture.add_third_party("relay", &[]);
                fixture.manifest_tail(
                    "relay",
                    "\n[build-dependencies]\nironafs-net = { version = \"0.0.0\", optional = true }\n",
                );
                fixture.depend("ironafs-sim", "relay");
                fixture.workspace_tail(
                    "\n[patch.crates-io]\nironafs-net = { path = \"crates/ironafs-net\" }\n",
                );
            },
            expect: &[|found| {
                matches!(found, Violation::Edge { from, via, to, rule: Rule::RealAndSimulatedLinked }
                    if from == "ironafs-sim" && to == "ironafs-net" && via == &["relay"])
            }],
        },
        from: "relay",
        to: "ironafs-net",
    },
];

/// A plant the rules allow: its fixture must still pass.
struct Control {
    name: &'static str,
    plant: fn(&mut Fixture),
}

const CONTROLS: &[Control] = &[
    Control {
        name: "B12: ironafs-crypto on development dependencies",
        plant: |fixture| {
            fixture.manifest_tail("ironafs-crypto", "[dev-dependencies]\nironafs-test-support = { path = \"../ironafs-test-support\" }\nironafs-os = { path = \"../ironafs-os\" }\n");
        },
    },
    Control {
        name: "ironafs-test-support reaching ironafs-disk through a binary it depends on",
        plant: |fixture| {
            fixture.depend("ironafsd", "ironafs-disk");
            fixture.depend("ironafs-test-support", "ironafsd");
        },
    },
    Control {
        name: "ironafs-sim reaching itself back through a third-party crate's inactive dependency",
        plant: |fixture| {
            fixture.add_third_party("relay", &[]);
            fixture.dependency_line(
                "relay",
                "ironafs-sim = { version = \"0.0.0\", optional = true }",
            );
            fixture.depend("ironafs-sim", "relay");
        },
    },
    Control {
        name: "ironafs-sim with a development dependency on itself",
        plant: |fixture| {
            fixture.manifest_tail(
                "ironafs-sim",
                "\n[dev-dependencies]\nironafs-sim = { path = \".\" }\n",
            );
        },
    },
];

/// Whether the violations are what the case planted.
fn as_planted(case: &Case, found: &[Violation]) -> bool {
    case.expect.iter().all(|expect| found.iter().any(expect))
        && found
            .iter()
            .all(|violation| case.expect.iter().any(|expect| expect(violation)))
}

/// Runs the clean fixture, every planted case, and the empty workspace.
///
/// # Errors
///
/// Returns the first case that did not end as planted.
pub(super) fn run(target_dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    fixture::with_fresh_dir(target_dir, CHECK, |dir| run_in(dir, output))
}

/// Writes one line of the self-test's report.
pub(super) fn report(output: &mut dyn Write, line: impl std::fmt::Display) -> Result<(), Error> {
    writeln!(output, "{line}").map_err(Error::io("report check-deps self-test"))
}

fn run_in(dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    let case = "the clean fixture";
    let (found, mut scanned) = check_fixture(&clean(), &dir.join("clean"), case)?;
    scanned.sort();
    if !found.is_empty() || scanned != clean_scanned_files() {
        return Err(Error::self_test_findings(CHECK, case, &found));
    }
    report(
        output,
        format!("passed: {case} ({} source files read)", scanned.len()),
    )?;

    for (index, case) in CASES.iter().enumerate() {
        let mut planted = clean();
        (case.plant)(&mut planted);
        let (found, _) = check_fixture(&planted, &dir.join(format!("case-{index}")), case.name)?;
        match found.first() {
            Some(first) if as_planted(case, &found) => {
                report(output, format!("caught: {}: {first}", case.name))?;
            }
            _ => return Err(Error::self_test_findings(CHECK, case.name, &found)),
        }
    }

    for (index, control) in CONTROLS.iter().enumerate() {
        let mut planted = clean();
        (control.plant)(&mut planted);
        let (found, _) = check_fixture(
            &planted,
            &dir.join(format!("control-{index}")),
            control.name,
        )?;
        if !found.is_empty() {
            return Err(Error::self_test_findings(CHECK, control.name, &found));
        }
        report(output, format!("passed: {}", control.name))?;
    }

    let (clock_controls, clock_plants) = run_own_fixtures(dir, output)?;
    let xdr_cases = run_xdr_fixtures(dir, output)?;
    run_purpose_fixtures(dir, output)?;

    // A third-party crate declares ironafs-net, behind a feature no one turns
    // on, in a workspace with no member of that name.
    let mut no_member = Fixture::default();
    no_member.add_crate("xtask", &["helper"]);
    no_member.add_third_party("helper", &[]);
    no_member.dependency_line(
        "helper",
        "ironafs-net = { version = \"1\", optional = true }",
    );
    let case = "a declaration of ironafs-net with no such member";
    let workspace = no_member.load(&dir.join("no-member"), CHECK, case)?;
    let (found, _) = check(
        &workspace,
        &fixture_third_party(),
        &[],
        &super::purpose::Purposes::NONE,
    )?;
    let as_planted = matches!(found.as_slice(), [Violation::NoMemberForName { from, name }]
        if from == "helper" && name == "ironafs-net");
    if !as_planted {
        return Err(Error::self_test_findings(CHECK, case, &found));
    }
    report(output, format!("caught: {case}"))?;

    // None of the three crates, and no declaration of any: nothing to refuse.
    let mut absent = Fixture::default();
    absent.add_crate("ironafs-time", &[]);
    absent.add_crate("xtask", &["ironafs-time"]);
    let workspace = absent.load(&dir.join("absent"), CHECK, "the three crates absent")?;
    let (found, _) = check(
        &workspace,
        &fixture_third_party(),
        &[],
        &super::purpose::Purposes::NONE,
    )?;
    if !found.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "the three crates absent",
            &found,
        ));
    }
    report(output, "passed: the three crates absent".to_owned())?;

    let empty = Workspace {
        root: dir.to_path_buf(),
        target_dir: dir.to_path_buf(),
        members: Vec::new(),
        packages: Vec::new(),
    };
    let (found, _) = check_production(&empty, &super::purpose::Purposes::NONE)?;
    if found != [Violation::EmptyWorkspace] {
        return Err(Error::self_test_findings(
            CHECK,
            "an empty workspace",
            &found,
        ));
    }
    report(output, "caught: an empty workspace".to_owned())?;
    report(
        output,
        format!(
            "check-deps --self-test: the clean fixture and {} controls passed and {} planted \
             cases failed as planted",
            CONTROLS.len() + clock_controls + 2,
            CASES.len() + NAMED.len() + INACTIVE.len() + xdr_cases + clock_plants + 5
        ),
    )
}

/// The `NAMED` cases, each namesake's id compared with the one loaded
/// non-member of its name and place.
///
/// # Errors
///
/// Returns the first case that did not end as planted.
fn run_named(dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    for (index, named) in NAMED.iter().enumerate() {
        let name = named.case.name;
        let mut planted = clean();
        (named.case.plant)(&mut planted);
        let workspace = planted.load(&dir.join(format!("named-{index}")), CHECK, name)?;
        let candidates: Vec<&str> = workspace
            .packages
            .iter()
            .filter(|found| !found.member && found.name == named.name)
            .filter(|found| match named.place {
                Source::Registry => found.path.is_none() && found.id.starts_with("registry+"),
                Source::Outside => found.path.is_some(),
            })
            .map(|found| found.id.as_str())
            .collect();
        let [id] = candidates.as_slice() else {
            return Err(Error::self_test(
                CHECK,
                name,
                vec![format!(
                    "{} non-members named {} from that place, not one",
                    candidates.len(),
                    named.name
                )],
            ));
        };
        let (found, _) = check(
            &workspace,
            &fixture_third_party(),
            &[],
            &super::purpose::Purposes::NONE,
        )?;
        let exact = found.iter().all(
            |violation| !matches!(violation, Violation::Namesake { id: found, .. } if found != id),
        );
        match found.first() {
            Some(first) if exact && as_planted(&named.case, &found) => {
                report(output, format_args!("caught: {name}: {first}"))?;
            }
            _ => return Err(Error::self_test_findings(CHECK, name, &found)),
        }
    }
    Ok(())
}

/// The `INACTIVE` cases, each shown to leave its declaration without an
/// edge before the rules run on it.
///
/// # Errors
///
/// Returns the first case that did not end as planted.
fn run_inactive(dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    for (index, inactive) in INACTIVE.iter().enumerate() {
        let name = inactive.case.name;
        let mut planted = clean();
        (inactive.case.plant)(&mut planted);
        let workspace = planted.load(&dir.join(format!("inactive-{index}")), CHECK, name)?;
        let from = workspace
            .packages
            .iter()
            .find(|found| found.name == inactive.from);
        let member = workspace
            .packages
            .iter()
            .find(|found| found.member && found.name == inactive.to);
        let unresolved = from.zip(member).is_some_and(|(from, member)| {
            from.declarations
                .iter()
                .any(|declared| declared.package == inactive.to)
                && !from.dependencies.contains(&member.id)
                && !from.dev_dependencies.contains(&member.id)
        });
        if !unresolved {
            return Err(Error::self_test(
                CHECK,
                name,
                vec![format!(
                    "{} does not declare {} with no edge to it",
                    inactive.from, inactive.to
                )],
            ));
        }
        let (found, _) = check(
            &workspace,
            &fixture_third_party(),
            &[],
            &super::purpose::Purposes::NONE,
        )?;
        match found.first() {
            Some(first) if as_planted(&inactive.case, &found) => {
                report(output, format!("caught: {name}: {first}"))?;
            }
            _ => return Err(Error::self_test_findings(CHECK, name, &found)),
        }
    }
    Ok(())
}

/// The cases that need a fixture of their own rather than the clean one.
///
/// # Errors
///
/// Returns the first case that did not end as planted.
fn run_own_fixtures(dir: &Path, output: &mut impl Write) -> Result<(usize, usize), Error> {
    run_named(dir, output)?;
    run_inactive(dir, output)?;
    let clock_counts = clock::run(dir, output)?;

    // The production-policy fixtures run through `check_production`, the
    // entry point `run` uses, on a workspace clean under the production
    // lists; the cases above substitute lists on purpose. ironafs-os with a
    // development dependency is caught by the rule that it has no
    // dependency table at all.
    let mut tables = Fixture::default();
    tables.add_crate("ironafs-os", &[]);
    tables.add_crate("ironafs-time", &[]);
    tables.lints("ironafs-os", OS_LINTS);
    tables.manifest_tail(
        "ironafs-os",
        "\n[dev-dependencies]\nironafs-time = { path = \"../ironafs-time\" }\n",
    );
    let workspace = tables.load(&dir.join("tables"), CHECK, "dependency tables")?;
    let (found, _) = check_production(&workspace, &super::purpose::Purposes::NONE)?;
    let case = "ironafs-os with a dependency table";
    let [
        violation @ Violation::DependencyTable {
            scope: DependencyScope::All,
            ..
        },
    ] = found.as_slice()
    else {
        return Err(Error::self_test_findings(CHECK, case, &found));
    };
    let manifest = Path::new("crates").join("ironafs-os").join("Cargo.toml");
    let expected = format!(
        "{}: ironafs-os has no dependencies in any table (ADR 0005, point 1.4, and, for \
         ironafs-disk's gate-only phase, ADR 0004, C4, point 3), but its manifest says \
         `declares the dev ironafs-time`",
        manifest.display()
    );
    if violation.to_string() != expected {
        return Err(Error::self_test_findings(CHECK, case, &found));
    }
    report(output, format!("caught: {case}"))?;

    // A development dependency under an escaped quoted key, which no text
    // search for "dependencies" finds, and which the resolved graph drops.
    let mut escaped = Fixture::default();
    escaped.add_crate("ironafs-os", &[]);
    escaped.add_crate("ironafs-time", &[]);
    escaped.lints("ironafs-os", OS_LINTS);
    escaped.manifest_tail(
        "ironafs-os",
        "\n[\"dev-depend\\u0065ncies\"]\nironafs-time = { path = \"../ironafs-time\" }\n",
    );
    let workspace = escaped.load(&dir.join("escaped"), CHECK, "an escaped dependency key")?;
    let (found, _) = check_production(&workspace, &super::purpose::Purposes::NONE)?;
    let as_planted = matches!(found.as_slice(), [Violation::DependencyTable { name, line, .. }]
        if name == "ironafs-os" && line == "declares the dev ironafs-time");
    if !as_planted {
        return Err(Error::self_test_findings(
            CHECK,
            "ironafs-os with a dev-dependency under an escaped key",
            &found,
        ));
    }
    report(
        output,
        "caught: ironafs-os with a dev-dependency under an escaped key".to_owned(),
    )?;

    // The fault feature's home moved out of the workspace, still reached by
    // path and turning the feature on by default, is refused, so its rules
    // cannot be escaped that way.
    let mut outside = Fixture::default();
    outside.add_crate("xtask", &[]);
    outside.add_outside_crate("ironafs-disk", &[]);
    outside.manifest_tail(
        "ironafs-disk",
        "\n[features]\ndefault = [\"fault\"]\nfault = []\n",
    );
    outside.dependency_line(
        "xtask",
        "ironafs-disk = { path = \"../../../outside/ironafs-disk\", features = [\"fault\"] }",
    );
    let workspace = outside.load(
        &dir.join("outside"),
        CHECK,
        "ironafs-disk outside the workspace",
    )?;
    let (found, _) = check(
        &workspace,
        &fixture_third_party(),
        &[],
        &super::purpose::Purposes::NONE,
    )?;
    // It is a local crate outside the workspace, a namesake, and what xtask
    // declares has no member of that name: each rule reports it.
    let as_planted = matches!(found.as_slice(), [
        Violation::NotAMember { name, .. },
        Violation::Namesake { name: namesake, .. },
        Violation::NoMemberForName { from, name: declared },
    ] if name == "ironafs-disk" && namesake == "ironafs-disk" && from == "xtask"
        && declared == "ironafs-disk");
    if !as_planted {
        return Err(Error::self_test_findings(
            CHECK,
            "ironafs-disk outside the workspace",
            &found,
        ));
    }
    report(
        output,
        "caught: ironafs-disk outside the workspace".to_owned(),
    )?;

    Ok(clock_counts)
}

/// Checks the XDR rule and returns the number of rejected plants.
/// # Errors
/// Returns the first case that did not end as planted.
fn run_xdr_fixtures(dir: &Path, output: &mut dyn Write) -> Result<usize, Error> {
    const XDR: &str = "ironafs-xdr";
    const TIME: &str = r#"ironafs-time = { path = "../ironafs-time" }"#;
    const RENAMED_TIME: &str =
        r#"time = { package = "ironafs-time", path = "../ironafs-time", optional = true }"#;

    let mut clean = Fixture::default();
    clean.add_crate(XDR, &[]);
    clean.add_crate("ironafs-time", &[]);
    clean.add_crate("ironafs-test-support", &[]);
    clean.file(XDR, "src/lib.rs", Some("#![no_std]\nextern crate alloc;\n"));
    clean.manifest_tail(
        XDR,
        "\n[dev-dependencies]\nironafs-test-support = { path = \"../ironafs-test-support\" }\n",
    );
    let case = "XDR with only a development dependency";
    let workspace = clean.load(&dir.join("xdr-clean"), CHECK, case)?;
    let (found, _) = check_production(&workspace, &super::purpose::Purposes::NONE)?;
    if !found.is_empty() {
        return Err(Error::self_test_findings(CHECK, case, &found));
    }
    report(output, format_args!("passed: {case}"))?;

    let cases = [
        ("XDR normal dependency", "normal", None, TIME),
        (
            "XDR build dependency",
            "build",
            Some("build-dependencies"),
            TIME,
        ),
        (
            "XDR target normal dependency",
            "normal",
            Some(r#"target.'cfg(target_os = "none")'.dependencies"#),
            TIME,
        ),
        (
            "XDR target build dependency",
            "build",
            Some(r#"target.'cfg(target_os = "none")'.build-dependencies"#),
            TIME,
        ),
        (
            "XDR optional renamed dependency",
            "normal",
            None,
            RENAMED_TIME,
        ),
    ];
    for (case, kind, table, declaration) in cases {
        let mut fixture = clean.clone();
        if let Some(table) = table {
            fixture.manifest_tail(XDR, &format!("\n[{table}]\n{declaration}\n"));
        } else {
            fixture.dependency_line(XDR, declaration);
        }
        let workspace = fixture.load(&dir.join(case), CHECK, case)?;
        let (found, _) = check_production(&workspace, &super::purpose::Purposes::NONE)?;
        let [
            violation @ Violation::DependencyTable {
                name,
                manifest,
                line,
                scope: DependencyScope::Production,
            },
        ] = found.as_slice()
        else {
            return Err(Error::self_test_findings(CHECK, case, &found));
        };
        let message = violation.to_string();
        if name != XDR
            || manifest != &Path::new("crates").join(XDR).join("Cargo.toml")
            || line != &format!("declares the {kind} ironafs-time")
            || !message.contains("has no production dependencies")
            || message.contains("ADR 0005")
        {
            return Err(Error::self_test_findings(CHECK, case, &found));
        }
        report(output, format_args!("caught: {case}: {message}"))?;
    }
    Ok(cases.len())
}

/// The files the scan must read in the clean fixture, sorted: the library
/// root of `ironafs-client` and the module beside it, but no gated
/// unit-test file and no file of a pure crate.
fn clean_scanned_files() -> Vec<PathBuf> {
    vec![
        PathBuf::from("crates/ironafs-client/src/codec.rs"),
        PathBuf::from("crates/ironafs-client/src/lib.rs"),
    ]
}

/// Writes a fixture, reads it back through `cargo metadata`, confirms every
/// crate was read, and runs the check on it.
fn check_fixture(
    fixture: &Fixture,
    dir: &Path,
    case: &'static str,
) -> Result<(Vec<Violation>, Vec<PathBuf>), Error> {
    let workspace = fixture.load(dir, CHECK, case)?;
    check(
        &workspace,
        &fixture_third_party(),
        &[],
        &super::purpose::Purposes::NONE,
    )
}
