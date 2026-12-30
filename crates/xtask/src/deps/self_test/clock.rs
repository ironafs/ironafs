// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Self-test fixtures for `ironafs-clock`'s C4.3 dependency rule.

use std::io::Write;
use std::path::Path;

use super::super::{
    CRATES, DependencyScope, Kind, NO_DEPENDENCY_TABLES, Rule, THIRD_PARTY, Violation, check_with,
    clock, purpose::Purposes,
};
use super::{CHECK, OS_LINTS, is_edge, is_third_party, report};
use crate::Error;
use crate::fixture::Fixture;

const CLOCK: &str = "ironafs-clock";

fn clean_clock() -> Fixture {
    let mut fixture = Fixture::default();
    for (name, dependencies) in [
        ("ironafs-time", &[][..]),
        ("ironafs-os", &[]),
        ("ironafs-test-support", &[]),
        ("ironafs-xdr", &[]),
        ("ironafs-config", &[]),
        ("ironafs-client", &[]),
        ("ironafs-fuse", &[]),
        ("ironafs-net", &[]),
        ("ironafs-sim", &[]),
        ("ironafs-cli", &[]),
        ("xtask", &[]),
        (CLOCK, &["ironafs-time"]),
        ("ironafs-rx-lab", &[CLOCK]),
        ("ironafsd", &[CLOCK]),
    ] {
        fixture.add_crate(name, dependencies);
    }
    fixture.lints("ironafs-os", OS_LINTS);
    fixture.manifest_tail(
        CLOCK,
        "\n[target.'cfg(target_os = \"linux\")'.dependencies]\n\
         ironafs-os = { path = \"../ironafs-os\" }\n\
         \n[dev-dependencies]\n\
         ironafs-test-support = { path = \"../ironafs-test-support\" }\n",
    );
    fixture.file("ironafs-xdr", "benches/timing.rs", Some("fn main() {}\n"));
    fixture.manifest_tail(
        "ironafs-xdr",
        "\n[dev-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
    );
    fixture
}

fn check_clock_workspace(
    fixture: &Fixture,
    crates: &[(&str, Kind)],
    dir: &Path,
    case: &'static str,
) -> Result<Vec<Violation>, Error> {
    let workspace = fixture.load(dir, CHECK, case)?;
    let (found, _) = check_with(
        &workspace,
        crates,
        THIRD_PARTY,
        NO_DEPENDENCY_TABLES,
        &Purposes::NONE,
    )?;
    Ok(found)
}

struct ClockPlant {
    id: &'static str,
    name: &'static str,
    plant: fn(&mut Fixture),
    expect: fn(&[Violation]) -> bool,
}

fn has_clock_driver_dep(found: &[Violation]) -> bool {
    found.iter().any(|v| {
        matches!(
            v,
            Violation::Clock(clock::Violation::DriverDependency { .. })
        )
    })
}

fn has_clock_caller_dep(found: &[Violation], caller: &str) -> bool {
    found.iter().any(|v| {
        matches!(
            v,
            Violation::Clock(clock::Violation::CallerDependency { from, .. }) if from == caller
        )
    })
}

fn has_edge(found: &[Violation], from: &str, to: &str, rule: Rule) -> bool {
    found.iter().any(|v| is_edge(v, from, to, rule))
}

const PLANTS: &[ClockPlant] = &[
    ClockPlant {
        id: "build-script",
        name: "ironafs-clock with a build script",
        plant: |f| f.file(CLOCK, "build.rs", Some("fn main() {}\n")),
        expect: |found| {
            matches!(
                found,
                [Violation::Clock(clock::Violation::Target { target })] if target == "custom-build"
            )
        },
    },
    ClockPlant {
        id: "feature",
        name: "ironafs-clock with a feature",
        plant: |f| f.manifest_tail(CLOCK, "\n[features]\nextra = []\n"),
        expect: |found| {
            matches!(
                found,
                [Violation::Clock(clock::Violation::Feature { feature })] if feature == "extra"
            )
        },
    },
    ClockPlant {
        id: "os-ungated",
        name: "ironafs-clock with an ungated ironafs-os dependency",
        plant: |f| f.depend(CLOCK, "ironafs-os"),
        expect: |found| found.len() == 1 && has_clock_driver_dep(found),
    },
    ClockPlant {
        id: "os-cfg-all",
        name: "ironafs-clock with ironafs-os under cfg(all())",
        plant: |f| {
            f.manifest_tail(
                CLOCK,
                "\n[target.'cfg(all())'.dependencies]\nironafs-os = { path = \"../ironafs-os\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_driver_dep(found),
    },
    ClockPlant {
        id: "driver-build-dep",
        name: "ironafs-clock with a build dependency",
        plant: |f| {
            f.manifest_tail(
                CLOCK,
                "\n[build-dependencies]\nironafs-time = { path = \"../ironafs-time\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_driver_dep(found),
    },
    ClockPlant {
        id: "second-dev-dep",
        name: "ironafs-clock with a second development dependency",
        plant: |f| {
            f.manifest_tail(CLOCK, "ironafs-time = { path = \"../ironafs-time\" }\n");
        },
        expect: |found| found.len() == 1 && has_clock_driver_dep(found),
    },
    ClockPlant {
        id: "test-support-normal",
        name: "ironafs-clock with ironafs-test-support in dependencies",
        plant: |f| f.depend(CLOCK, "ironafs-test-support"),
        expect: |found| {
            has_clock_driver_dep(found)
                && has_edge(
                    found,
                    CLOCK,
                    "ironafs-test-support",
                    Rule::DriverOutsideList,
                )
                && has_edge(
                    found,
                    CLOCK,
                    "ironafs-test-support",
                    Rule::ShippedOnTestOnly,
                )
        },
    },
    ClockPlant {
        id: "test-support-build",
        name: "ironafs-clock with ironafs-test-support in build-dependencies",
        plant: |f| {
            f.manifest_tail(
                CLOCK,
                "\n[build-dependencies]\nironafs-test-support = { path = \"../ironafs-test-support\" }\n",
            );
        },
        expect: |found| {
            has_clock_driver_dep(found)
                && has_edge(
                    found,
                    CLOCK,
                    "ironafs-test-support",
                    Rule::DriverOutsideList,
                )
                && has_edge(
                    found,
                    CLOCK,
                    "ironafs-test-support",
                    Rule::ShippedOnTestOnly,
                )
        },
    },
    ClockPlant {
        id: "os-to-time",
        name: "ironafs-os depending on ironafs-time remains refused",
        plant: |f| f.depend("ironafs-os", "ironafs-time"),
        expect: |found| {
            found.iter().any(|v| {
                matches!(
                    v,
                    Violation::DependencyTable {
                        name,
                        scope: DependencyScope::All,
                        ..
                    } if name == "ironafs-os"
                )
            }) && has_edge(found, "ironafs-os", "ironafs-time", Rule::DriverOutsideList)
        },
    },
    ClockPlant {
        id: "caller-pure",
        name: "pure crate with a normal dependency on ironafs-clock",
        plant: |f| f.depend("ironafs-config", CLOCK),
        expect: |found| {
            has_clock_caller_dep(found, "ironafs-config")
                && has_edge(found, "ironafs-config", CLOCK, Rule::PureOnNonPure)
        },
    },
    ClockPlant {
        id: "caller-core",
        name: "ironafs-client with a normal dependency on ironafs-clock",
        plant: |f| f.depend("ironafs-client", CLOCK),
        expect: |found| {
            has_clock_caller_dep(found, "ironafs-client")
                && has_edge(found, "ironafs-client", CLOCK, Rule::CoreOnDriver)
        },
    },
    ClockPlant {
        id: "caller-layer",
        name: "layer crate with a normal dependency on ironafs-clock",
        plant: |f| f.depend("ironafs-fuse", CLOCK),
        expect: |found| {
            has_clock_caller_dep(found, "ironafs-fuse")
                && has_edge(found, "ironafs-fuse", CLOCK, Rule::LayerOutsideList)
        },
    },
    ClockPlant {
        id: "caller-driver",
        name: "another driver with a normal dependency on ironafs-clock",
        plant: |f| f.depend("ironafs-net", CLOCK),
        expect: |found| {
            has_clock_caller_dep(found, "ironafs-net")
                && has_edge(found, "ironafs-net", CLOCK, Rule::DriverOutsideList)
        },
    },
    ClockPlant {
        id: "caller-test-support",
        name: "ironafs-test-support with a normal dependency on ironafs-clock",
        plant: |f| f.depend("ironafs-test-support", CLOCK),
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-test-support"),
    },
    ClockPlant {
        id: "caller-sim",
        name: "ironafs-sim with a normal dependency on ironafs-clock",
        plant: |f| f.depend("ironafs-sim", CLOCK),
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-sim"),
    },
    ClockPlant {
        id: "caller-cli",
        name: "ironafs-cli with a normal dependency on ironafs-clock",
        plant: |f| f.depend("ironafs-cli", CLOCK),
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-cli"),
    },
    ClockPlant {
        id: "caller-xtask",
        name: "xtask with a normal dependency on ironafs-clock",
        plant: |f| f.depend("xtask", CLOCK),
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "xtask"),
    },
    ClockPlant {
        id: "build-from-lab",
        name: "ironafs-rx-lab with a build dependency on ironafs-clock",
        plant: |f| {
            f.manifest_tail(
                "ironafs-rx-lab",
                "\n[build-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-rx-lab"),
    },
    ClockPlant {
        id: "build-from-daemon",
        name: "ironafsd with a build dependency on ironafs-clock",
        plant: |f| {
            f.manifest_tail(
                "ironafsd",
                "\n[build-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafsd"),
    },
    ClockPlant {
        id: "dev-from-lab-no-bench",
        name: "ironafs-rx-lab with a non-benchmark development dependency on ironafs-clock",
        plant: |f| {
            f.manifest_tail(
                "ironafs-rx-lab",
                "\n[dev-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-rx-lab"),
    },
    ClockPlant {
        id: "dev-eligible-no-bench",
        name: "eligible crate without a benchmark target declaring dev ironafs-clock",
        plant: |f| {
            f.manifest_tail(
                "ironafs-config",
                "\n[dev-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-config"),
    },
    ClockPlant {
        id: "bench-dev-test-support",
        name: "ironafs-test-support with a benchmark dev dependency on ironafs-clock",
        plant: |f| {
            f.file(
                "ironafs-test-support",
                "benches/timing.rs",
                Some("fn main() {}\n"),
            );
            f.manifest_tail(
                "ironafs-test-support",
                "\n[dev-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-test-support"),
    },
    ClockPlant {
        id: "bench-dev-sim",
        name: "ironafs-sim with a benchmark dev dependency on ironafs-clock",
        plant: |f| {
            f.file("ironafs-sim", "benches/timing.rs", Some("fn main() {}\n"));
            f.manifest_tail(
                "ironafs-sim",
                "\n[dev-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-sim"),
    },
    ClockPlant {
        id: "bench-dev-cli",
        name: "ironafs-cli with a benchmark dev dependency on ironafs-clock",
        plant: |f| {
            f.file("ironafs-cli", "benches/timing.rs", Some("fn main() {}\n"));
            f.manifest_tail(
                "ironafs-cli",
                "\n[dev-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-cli"),
    },
    ClockPlant {
        id: "bench-dev-xtask",
        name: "xtask with a benchmark dev dependency on ironafs-clock",
        plant: |f| {
            f.file("xtask", "benches/timing.rs", Some("fn main() {}\n"));
            f.manifest_tail(
                "xtask",
                "\n[dev-dependencies]\nironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "xtask"),
    },
    ClockPlant {
        id: "registry-namesake-time",
        name: "ironafs-clock declaring a registry namesake of ironafs-time",
        plant: |f| {
            f.add_third_party("ironafs-time", &[]);
            f.dependency_line(CLOCK, "t = { package = \"ironafs-time\", version = \"1\" }");
        },
        expect: |found| {
            has_clock_driver_dep(found)
                && found
                    .iter()
                    .any(|v| is_third_party(v, CLOCK, "ironafs-time"))
        },
    },
    ClockPlant {
        id: "registry-namesake-clock",
        name: "ironafs-rx-lab declaring a registry namesake of ironafs-clock",
        plant: |f| {
            f.add_third_party(CLOCK, &[]);
            f.dependency_line(
                "ironafs-rx-lab",
                "clock_ext = { package = \"ironafs-clock\", version = \"1\" }",
            );
        },
        expect: |found| has_clock_caller_dep(found, "ironafs-rx-lab"),
    },
    ClockPlant {
        id: "target-gated-unresolved-dev",
        name: "ironafs-client declaring ironafs-clock under cfg(all(unix, windows)) dev-dependencies",
        plant: |f| {
            f.manifest_tail(
                "ironafs-client",
                "\n[target.'cfg(all(unix, windows))'.dev-dependencies]\n\
                 ironafs-clock = { path = \"../ironafs-clock\" }\n",
            );
        },
        expect: |found| found.len() == 1 && has_clock_caller_dep(found, "ironafs-client"),
    },
];

/// Runs the allowed clock fixture and every planted C4.3 break.
/// Returns `(controls_passed, plants_caught)`.
///
/// # Errors
///
/// Returns the first fixture that did not end as expected.
pub(super) fn run(dir: &Path, output: &mut dyn Write) -> Result<(usize, usize), Error> {
    let base = dir.join("clock");
    let clean = clean_clock();

    let case = "allowed ironafs-clock graph with timed benchmark dev edge";
    let found = check_clock_workspace(&clean, CRATES, &base.join("allowed"), case)?;
    if !found.is_empty() {
        return Err(Error::self_test_findings(CHECK, case, &found));
    }
    report(output, format_args!("passed: {case}"))?;

    let mut caught = 0;

    // 1. New member with the lab's normal edge under the old policy.
    let old_policy: Vec<(&str, Kind)> = CRATES
        .iter()
        .copied()
        .filter(|(name, _)| *name != CLOCK)
        .collect();
    let case = "ironafs-clock with lab normal edge under the old policy";
    let found = check_clock_workspace(&clean, &old_policy, &base.join("old-policy"), case)?;
    let Some(first) = found.first() else {
        return Err(Error::self_test_findings(CHECK, case, &found));
    };
    if !matches!(found.as_slice(), [Violation::Unclassified(name)] if name == CLOCK) {
        return Err(Error::self_test_findings(CHECK, case, &found));
    }
    report(output, format_args!("caught: {case}: {first}"))?;
    caught += 1;

    // 2. ironafs-clock -> ironafs-sync normal edge with ironafs-sync classified in the fixture.
    let mut sync_fixture = clean.clone();
    sync_fixture.add_crate("ironafs-sync", &["ironafs-time"]);
    sync_fixture.depend(CLOCK, "ironafs-sync");
    let mut with_sync = CRATES.to_vec();
    with_sync.push(("ironafs-sync", Kind::Composition));
    let case = "ironafs-clock normal edge to classified ironafs-sync";
    let found = check_clock_workspace(&sync_fixture, &with_sync, &base.join("to-sync"), case)?;
    let sync_ok = has_clock_driver_dep(&found)
        && has_edge(&found, CLOCK, "ironafs-sync", Rule::DriverOutsideList)
        && !found
            .iter()
            .any(|v| matches!(v, Violation::Unclassified(_)));
    match found.first() {
        Some(first) if sync_ok => {
            report(output, format_args!("caught: {case}: {first}"))?;
        }
        _ => return Err(Error::self_test_findings(CHECK, case, &found)),
    }
    caught += 1;

    // 3. Every single-mutation plant against the clean clock workspace.
    for plant in PLANTS {
        let mut fixture = clean.clone();
        (plant.plant)(&mut fixture);
        let found = check_clock_workspace(&fixture, CRATES, &base.join(plant.id), plant.name)?;
        match found.first() {
            Some(first) if (plant.expect)(&found) => {
                report(output, format_args!("caught: {}: {first}", plant.name))?;
            }
            _ => return Err(Error::self_test_findings(CHECK, plant.name, &found)),
        }
        caught += 1;
    }

    // 4. Forbidden edge hidden behind an unresolved declaration (proven unresolved in Cargo's graph).
    let mut unresolved = clean.clone();
    unresolved.add_third_party("relay", &[]);
    unresolved.dependency_line(
        "relay",
        "ironafs-clock = { version = \"0.0.0\", optional = true }",
    );
    unresolved.depend("xtask", "relay");
    unresolved.workspace_tail(
        "\n[patch.crates-io]\nironafs-clock = { path = \"crates/ironafs-clock\" }\n",
    );
    let case = "forbidden edge to ironafs-clock behind an unresolved declaration";
    let workspace = unresolved.load(&base.join("unresolved"), CHECK, case)?;
    let relay = workspace.packages.iter().find(|p| p.name == "relay");
    let clock_pkg = workspace
        .packages
        .iter()
        .find(|p| p.member && p.name == CLOCK);
    let is_unresolved = relay.zip(clock_pkg).is_some_and(|(relay, clock_pkg)| {
        relay.declarations.iter().any(|d| d.package == CLOCK)
            && !relay.dependencies.contains(&clock_pkg.id)
            && !relay.dev_dependencies.contains(&clock_pkg.id)
    });
    if !is_unresolved {
        return Err(Error::self_test(
            CHECK,
            case,
            vec!["relay does not declare ironafs-clock with no resolved edge".into()],
        ));
    }
    let (found, _) = check_with(
        &workspace,
        CRATES,
        THIRD_PARTY,
        NO_DEPENDENCY_TABLES,
        &Purposes::NONE,
    )?;
    match found.first() {
        Some(first) if has_clock_caller_dep(&found, "relay") => {
            report(output, format_args!("caught: {case}: {first}"))?;
        }
        _ => return Err(Error::self_test_findings(CHECK, case, &found)),
    }
    caught += 1;

    Ok((1, caught))
}
