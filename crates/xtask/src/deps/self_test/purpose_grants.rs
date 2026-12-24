// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared test grants and private prerequisite edges in fixture workspaces.

use std::io::Write;
use std::path::Path;

use super::{
    CHECK, CRYPTO, FIRST_ALGORITHM, FIRST_PURPOSE, FIXTURE_FUZZ, FIXTURE_GRANTS, FUZZ_GRANT,
    IT_GRANT, OTHER, purpose_fixture, purpose_fuzz, report,
};
use crate::Error;
use crate::deps::purpose::{self, Algorithm, Grant, JointGrant, Purpose, Purposes, TABLE};
use crate::fixture::{self, Fixture};

#[cfg(test)]
mod tests;

const SECOND_FILE: &str = "crates/ironafs-crypto/src/fixture_purpose_two.rs";
const KEYED: &str = "src/fixture_keyed.rs";
const SECOND: &str = "src/fixture_purpose_two.rs";
const IT: &str = "crates/ironafs-crypto/tests/it/main.rs";
const FUZZ: &str = "fuzz/src/main.rs";
const HELPER: &str = "crates/ironafs-crypto/tests/it/helper.rs";
const LIB: &str = "mod fixture_algorithm; mod fixture_keyed; pub mod fixture_purpose_one; pub mod fixture_purpose_two;";
const SECOND_SOURCE: &str = "pub struct Key { storage: crate::fixture_keyed::Core }\npub struct Computation { core: crate::fixture_keyed::Core }\npub struct Wipe;\nimpl Wipe { pub fn new(_: fn(&mut [u8])) -> Self { Self } }";
const KEYED_SOURCE: &str =
    "pub(crate) struct Core;\npub(crate) fn run() { crate::fixture_algorithm::digest(); }";
const MEMBERS: [&str; 2] = ["fixture_purpose_one", "fixture_purpose_two"];
const JOINT_IT: JointGrant<'_> = JointGrant {
    members: MEMBERS,
    grant: IT_GRANT,
};
const JOINT_FUZZ: JointGrant<'_> = JointGrant {
    members: MEMBERS,
    grant: FUZZ_GRANT,
};
const FIRST: Purpose<'_> = Purpose {
    production: None,
    tests: &[],
    ..FIRST_PURPOSE
};
const SECOND_ROW: Purpose<'_> = Purpose {
    module: "fixture_purpose_two",
    file: SECOND_FILE,
    algorithms: &["fixture_keyed"],
    storage: &[("Key", "storage"), ("Computation", "core")],
    production: None,
    tests: &[],
};
const KEYED_ALGORITHM: Algorithm<'_> = Algorithm {
    module: "fixture_keyed",
    file: "crates/ironafs-crypto/src/fixture_keyed.rs",
    prerequisites: &["fixture_algorithm"],
};
const TABLE_PAIR: Purposes<'_> = Purposes {
    purposes: &[FIRST, SECOND_ROW],
    algorithms: &[FIRST_ALGORITHM, KEYED_ALGORITHM],
    joint_tests: &[JOINT_IT, JOINT_FUZZ],
};
const BOTH: &str = "use ironafs_crypto::{fixture_purpose_one, fixture_purpose_two};";
const IT_LOADER: &str = "mod helper;";
const FUZZ_LOADER: &str =
    "#[path = \"../../crates/ironafs-crypto/tests/it/helper.rs\"] mod helper; fn main() {}";
const DIRECT: &str = "fn f(_: ironafs_crypto::fixture_purpose_two::Key) {}";
const ALIAS: &str = "use ironafs_crypto::fixture_purpose_two as local; fn f(_: local::Key) {}";
const GLOB: &str = "use ironafs_crypto::fixture_purpose_two::*; fn f(_: Key) {}";

fn shared_fixture() -> Fixture {
    let mut f = purpose_fixture();
    f.file(CRYPTO, "src/lib.rs", Some(LIB));
    f.file(CRYPTO, SECOND, Some(SECOND_SOURCE));
    f.file(CRYPTO, KEYED, Some(KEYED_SOURCE));
    f.file(CRYPTO, "tests/it/main.rs", Some(IT_LOADER));
    f.file(CRYPTO, "tests/it/helper.rs", Some(BOTH));
    f.file("xtask", "src/lib.rs", Some("mod deps;"));
    f.file("xtask", "src/owner.rs", None);
    f.file(
        "xtask",
        "src/deps/purpose.rs",
        Some("const PURPOSES: &[&str] = &[\"fixture_purpose_one\", \"fixture_purpose_two\"];"),
    );
    f.depend(OTHER, CRYPTO);
    purpose_fuzz(
        &mut f,
        &format!(
            "{FIXTURE_FUZZ}\n[dependencies]\nironafs-crypto = {{ path = \"../crates/ironafs-crypto\" }}\n"
        ),
        FUZZ_LOADER,
    );
    f
}

fn set_source(fixture: &mut Fixture, path: &str, source: &str) {
    if let Some((package, file)) = path
        .strip_prefix("crates/")
        .and_then(|path| path.split_once('/'))
    {
        fixture.file(package, file, Some(source));
    } else {
        fixture.root_file(path, source);
    }
}

struct Cases<'a> {
    dir: &'a Path,
    output: &'a mut dyn Write,
}

impl Cases<'_> {
    fn check(
        &mut self,
        case: &'static str,
        fixture: &Fixture,
        table: &Purposes<'_>,
        expected: &[(&str, &str)],
    ) -> Result<(), Error> {
        let workspace = fixture.load(&self.dir.join(case), CHECK, case)?;
        fixture::git(&workspace.root, &["init", "-q"])?;
        let findings = purpose::check_table(&workspace, table, true)?;
        if expected.is_empty() && findings.is_empty() {
            return report(self.output, format_args!("passed: {case}"));
        }
        for &(rule, path) in expected {
            let mut matching = findings
                .iter()
                .filter(|found| found.rule == rule && found.file == Path::new(path));
            let Some(finding) = matching.next() else {
                return Err(Error::self_test_findings(CHECK, case, &findings));
            };
            if matches!(rule, "Z1" | "Z2") && matching.next().is_some() {
                return Err(Error::self_test_findings(CHECK, case, &findings));
            }
            report(self.output, format_args!("caught: {case}: {finding}"))?;
        }
        if expected.is_empty() {
            return Err(Error::self_test_findings(CHECK, case, &findings));
        }
        Ok(())
    }

    fn plant(
        &mut self,
        case: &'static str,
        plant: impl FnOnce(&mut Fixture),
        expected: &[(&str, &str)],
    ) -> Result<(), Error> {
        let mut fixture = shared_fixture();
        plant(&mut fixture);
        self.check(case, &fixture, &TABLE_PAIR, expected)
    }
}

pub(super) fn run(dir: &Path, output: &mut dyn Write) -> Result<(), Error> {
    let mut cases = Cases { dir, output };
    cases.check("B01/shared", &shared_fixture(), &TABLE_PAIR, &[])?;
    purpose_access(&mut cases)?;
    forwarding(&mut cases)?;
    grant_components(&mut cases)?;
    grant_members(&mut cases)?;
    grant_declarations(&mut cases)?;
    private_paths(&mut cases)?;
    guarded_surface(&mut cases)?;
    shipped_bindings(&mut cases)?;
    Ok(())
}

fn purpose_access(cases: &mut Cases<'_>) -> Result<(), Error> {
    for (form, passing, library, other_test, crypto_test) in [
        (
            DIRECT,
            ["B01/it-direct", "B01/fuzz-direct", "B01/helper-direct"],
            "B02d",
            "B03d/other",
            "B03d/crypto",
        ),
        (
            ALIAS,
            ["B01/it-alias", "B01/fuzz-alias", "B01/helper-alias"],
            "B02a",
            "B03a/other",
            "B03a/crypto",
        ),
        (
            GLOB,
            ["B01/it-glob", "B01/fuzz-glob", "B01/helper-glob"],
            "B02g",
            "B03g/other",
            "B03g/crypto",
        ),
    ] {
        let both =
            format!("{form}\nfn first() {{ ironafs_crypto::fixture_purpose_one::digest(); }}");
        for (case, path) in passing.into_iter().zip([IT, FUZZ, HELPER]) {
            cases.plant(
                case,
                |f| {
                    let source = match path {
                        IT => format!("{IT_LOADER}\n{both}"),
                        FUZZ => format!("{FUZZ_LOADER}\n{both}"),
                        _ => both.clone(),
                    };
                    set_source(f, path, &source);
                },
                &[],
            )?;
        }
        cases.plant(
            library,
            |f| f.file(OTHER, "src/lib.rs", Some(form)),
            &[("N1", "crates/ironafs-config/src/lib.rs")],
        )?;
        cases.plant(
            other_test,
            |f| f.file(OTHER, "tests/other.rs", Some(form)),
            &[("N1", "crates/ironafs-config/tests/other.rs")],
        )?;
        cases.plant(
            crypto_test,
            |f| f.file(CRYPTO, "tests/other.rs", Some(form)),
            &[("N1", "crates/ironafs-crypto/tests/other.rs")],
        )?;
    }
    for (source, production, test) in [
        (
            "pub use ironafs_crypto::fixture_purpose_two;",
            "B04p/module",
            "B04t/module",
        ),
        (
            "pub use ironafs_crypto::fixture_purpose_two::Key;",
            "B04p/key",
            "B04t/key",
        ),
        (
            "pub use ironafs_crypto::fixture_purpose_two::*;",
            "B04p/glob",
            "B04t/glob",
        ),
    ] {
        let library = "crates/ironafs-config/src/lib.rs";
        let unlisted = "crates/ironafs-crypto/tests/other.rs";
        cases.plant(
            production,
            |f| set_source(f, library, source),
            &[("N1", library), ("F1", library)],
        )?;
        cases.plant(
            test,
            |f| set_source(f, unlisted, source),
            &[("N1", unlisted), ("F1", unlisted)],
        )?;
    }
    Ok(())
}

fn forwarding(cases: &mut Cases<'_>) -> Result<(), Error> {
    for (path, loader, names) in [
        (
            IT,
            IT_LOADER,
            ["B05/it-alias", "B05/it-restricted", "B05/it-direct"],
        ),
        (
            FUZZ,
            FUZZ_LOADER,
            ["B05/fuzz-alias", "B05/fuzz-restricted", "B05/fuzz-direct"],
        ),
    ] {
        for (case, (source, expected)) in names.into_iter().zip([
            ("use ironafs_crypto::fixture_purpose_two as local;\npub use local::Key as Renamed;", &[("F2", path)][..]),
            ("use ironafs_crypto::fixture_purpose_two as local;\npub(crate) use local::Key as Renamed;", &[("F2", path)][..]),
            ("pub use ironafs_crypto::*;", &[("F1", path), ("F2", path)][..]),
        ]) {
            cases.plant(case, |f| set_source(f, path, &format!("{loader}\n{source}")), expected)?;
        }
    }
    cases.plant(
        "B05/outside-glob",
        |f| f.file(OTHER, "src/lib.rs", Some("pub use ironafs_crypto::*;")),
        &[("F1", "crates/ironafs-config/src/lib.rs")],
    )
}

fn grant_components(cases: &mut Cases<'_>) -> Result<(), Error> {
    cases.plant(
        "B06/shared-unlisted",
        |f| {
            f.file(
                CRYPTO,
                "tests/other.rs",
                Some("#[path = \"it/helper.rs\"] mod helper;"),
            );
        },
        &[("N2", HELPER)],
    )?;
    for (case, grant) in [
        (
            "B06/manifest",
            Grant {
                manifest: "Cargo.toml",
                ..IT_GRANT
            },
        ),
        (
            "B06/target",
            Grant {
                target: "elsewhere",
                ..IT_GRANT
            },
        ),
        (
            "B06/kind",
            Grant {
                kind: "bin",
                ..IT_GRANT
            },
        ),
        (
            "B06/root",
            Grant {
                root: HELPER,
                ..IT_GRANT
            },
        ),
    ] {
        let table = Purposes {
            joint_tests: &[
                JointGrant {
                    members: MEMBERS,
                    grant,
                },
                JOINT_FUZZ,
            ],
            ..TABLE_PAIR
        };
        cases.check(
            case,
            &shared_fixture(),
            &table,
            &[("N2", HELPER), ("Z1", TABLE)],
        )?;
    }
    cases.plant(
        "B06/renamed",
        |f| {
            f.add_crate("ironafs-events", &[]);
            f.dependency_line(
                "ironafs-events",
                "renamed = { package = \"ironafs-crypto\", path = \"../ironafs-crypto\" }",
            );
        },
        &[("B5", "crates/ironafs-events/Cargo.toml")],
    )
}

fn grant_members(cases: &mut Cases<'_>) -> Result<(), Error> {
    let first_only = Purposes {
        purposes: &[
            Purpose {
                tests: FIXTURE_GRANTS,
                ..FIRST
            },
            SECOND_ROW,
        ],
        joint_tests: &[],
        ..TABLE_PAIR
    };
    cases.check(
        "B07/one-row",
        &shared_fixture(),
        &first_only,
        &[("N1", HELPER)],
    )?;
    let mut third = shared_fixture();
    third.file(CRYPTO, "src/fixture_purpose_three.rs", Some(""));
    third.file(
        CRYPTO,
        "src/lib.rs",
        Some(&format!("{LIB}\npub mod fixture_purpose_three;")),
    );
    third.file(
        CRYPTO,
        "tests/it/main.rs",
        Some("mod helper; use ironafs_crypto::fixture_purpose_three;"),
    );
    third.file("xtask", "src/deps/purpose.rs", Some("const PURPOSES: &[&str] = &[\"fixture_purpose_one\", \"fixture_purpose_two\", \"fixture_purpose_three\"];"));
    let third_table = Purposes {
        purposes: &[
            FIRST,
            SECOND_ROW,
            Purpose {
                module: "fixture_purpose_three",
                file: "crates/ironafs-crypto/src/fixture_purpose_three.rs",
                algorithms: &[],
                storage: &[],
                production: None,
                tests: &[],
            },
        ],
        ..TABLE_PAIR
    };
    cases.check("B07/third-row", &third, &third_table, &[("N1", IT)])
}

fn grant_declarations(cases: &mut Cases<'_>) -> Result<(), Error> {
    for (case, table) in [
        (
            "B08/duplicate-joint",
            Purposes {
                joint_tests: &[JOINT_IT, JOINT_FUZZ, JOINT_IT],
                ..TABLE_PAIR
            },
        ),
        (
            "B08/duplicate-per-purpose",
            Purposes {
                purposes: &[
                    Purpose {
                        tests: &[IT_GRANT],
                        ..FIRST
                    },
                    SECOND_ROW,
                ],
                ..TABLE_PAIR
            },
        ),
        (
            "B08/repeated-member",
            Purposes {
                joint_tests: &[
                    JointGrant {
                        members: [MEMBERS[0]; 2],
                        grant: IT_GRANT,
                    },
                    JOINT_FUZZ,
                ],
                ..TABLE_PAIR
            },
        ),
        (
            "B08/missing-member",
            Purposes {
                joint_tests: &[
                    JointGrant {
                        members: [MEMBERS[0], "absent"],
                        grant: IT_GRANT,
                    },
                    JOINT_FUZZ,
                ],
                ..TABLE_PAIR
            },
        ),
        (
            "B08/shared-purpose",
            Purposes {
                purposes: &[
                    FIRST,
                    Purpose {
                        file: FIRST.file,
                        ..SECOND_ROW
                    },
                ],
                ..TABLE_PAIR
            },
        ),
        (
            "B08/shared-production",
            Purposes {
                purposes: &[
                    Purpose {
                        production: Some("crates/xtask/src/lib.rs"),
                        ..FIRST
                    },
                    Purpose {
                        production: Some("crates/xtask/src/lib.rs"),
                        ..SECOND_ROW
                    },
                ],
                ..TABLE_PAIR
            },
        ),
    ] {
        cases.check(case, &shared_fixture(), &table, &[("Z2", TABLE)])?;
    }
    cases.plant(
        "B08/stale",
        |f| {
            purpose_fuzz(
                f,
                &FIXTURE_FUZZ.replace("fixture_digest", "elsewhere"),
                FUZZ_LOADER,
            );
        },
        &[("Z1", TABLE), ("N2", HELPER)],
    )
}

fn private_paths(cases: &mut Cases<'_>) -> Result<(), Error> {
    cases.plant("B09/forward", |_| {}, &[])?;
    for (case, source, path) in [
        (
            "B09/reverse",
            "pub(crate) fn digest() { crate::fixture_keyed::run(); }",
            "crates/ironafs-crypto/src/fixture_algorithm.rs",
        ),
        (
            "B09/purpose",
            "pub fn digest() { crate::fixture_keyed::run(); }",
            "crates/ironafs-crypto/src/fixture_purpose_one.rs",
        ),
        (
            "B09/random",
            "fn f() { crate::fixture_algorithm::digest(); }",
            "crates/ironafs-crypto/src/random.rs",
        ),
        (
            "B09/child",
            "fn f() { crate::fixture_algorithm::digest(); }",
            "crates/ironafs-crypto/src/fixture_keyed/tests.rs",
        ),
    ] {
        cases.plant(
            case,
            |f| {
                set_source(f, path, source);
                if case == "B09/random" {
                    f.file(CRYPTO, "src/lib.rs", Some(&format!("{LIB}\nmod random;")));
                }
                if case == "B09/child" {
                    f.file(
                        CRYPTO,
                        KEYED,
                        Some(&format!("{KEYED_SOURCE}\n#[cfg(test)] mod tests;")),
                    );
                }
            },
            &[("K2", path)],
        )?;
    }
    for (case, prerequisites) in [
        ("B09/missing", &["missing"][..]),
        (
            "B09/repeated",
            &["fixture_algorithm", "fixture_algorithm"][..],
        ),
        ("B09/self", &["fixture_keyed"][..]),
    ] {
        let table = Purposes {
            algorithms: &[
                FIRST_ALGORITHM,
                Algorithm {
                    prerequisites,
                    ..KEYED_ALGORITHM
                },
            ],
            ..TABLE_PAIR
        };
        cases.check(case, &shared_fixture(), &table, &[("Z2", TABLE)])?;
    }

    Ok(())
}

fn guarded_surface(cases: &mut Cases<'_>) -> Result<(), Error> {
    for (case, field, replacement) in [
        ("B10/storage-name", "storage:", "wrong:"),
        ("B10/key-public", "storage:", "pub storage:"),
        ("B10/core-public", "core:", "pub core:"),
    ] {
        cases.plant(
            case,
            |f| {
                f.file(
                    CRYPTO,
                    SECOND,
                    Some(&SECOND_SOURCE.replace(field, replacement)),
                );
            },
            &[("G3", SECOND_FILE)],
        )?;
    }
    cases.plant(
        "B10/export",
        |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!("{LIB}\npub use fixture_purpose_two::Key;")),
            );
        },
        &[("K1", "crates/ironafs-crypto/src/lib.rs")],
    )?;
    cases.plant(
        "B10/second-edge",
        |f| {
            f.file(
                CRYPTO,
                "src/lib.rs",
                Some(&format!(
                    "{LIB}\n#[path = \"fixture_purpose_two.rs\"] mod alias;"
                )),
            );
        },
        &[("N5", SECOND_FILE)],
    )?;
    cases.plant(
        "B10/doc",
        |f| {
            f.file(
                CRYPTO,
                "tests/it/main.rs",
                Some("mod helper;\n/// fixture_purpose_two\nfn f() {}"),
            );
        },
        &[("X2", IT)],
    )
}

fn shipped_bindings(cases: &mut Cases<'_>) -> Result<(), Error> {
    for (case, wiper) in [
        ("B11/local", "|_| {}"),
        ("B11/record", "ironafs_test_support::wipe::record"),
        ("B11/check", "ironafs_test_support::wipe::check"),
        ("B11/real", "::ironafs_os::wipe"),
    ] {
        cases.plant(case, |f| {
            f.add_crate("ironafs-test-support", &[]);
            f.add_crate("ironafs-os", &[]);
            f.depend(OTHER, "ironafs-test-support");
            f.depend(OTHER, "ironafs-os");
            f.file("ironafs-test-support", "src/lib.rs", Some("pub mod wipe { pub fn record(_: &mut [u8]) {} pub fn check(_: &mut [u8]) {} }"));
            f.file("ironafs-os", "src/lib.rs", Some("pub fn wipe(_: &mut [u8]) {}"));
            f.file(OTHER, "src/bin/binding.rs", Some(&format!("fn main() {{ let _ = ironafs_crypto::fixture_purpose_two::Wipe::new({wiper}); }}")));
        }, &[("N1", "crates/ironafs-config/src/bin/binding.rs")])?;
    }
    Ok(())
}
