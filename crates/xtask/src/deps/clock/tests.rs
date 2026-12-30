// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unit tests for the dedicated `ironafs-clock` dependency rule.

use std::path::PathBuf;

use super::{CLOCK_DRIVER, Violation, violations};
use crate::metadata::{Declaration, Member, Package, Workspace};

fn id(name: &str) -> String {
    format!("id {name}")
}

fn dir(name: &str) -> PathBuf {
    PathBuf::from(format!("/w/crates/{name}"))
}

fn decl(
    kind: &str,
    package: &str,
    target: Option<&str>,
    optional: bool,
    workspace_path: bool,
) -> Declaration {
    Declaration {
        kind: kind.into(),
        package: package.into(),
        name: package.into(),
        optional,
        features: Vec::new(),
        target: target.map(str::to_owned),
        path: workspace_path.then(|| dir(package)),
    }
}

fn member_pkg(
    name: &str,
    target_kinds: &[&str],
    features: &[&str],
    declarations: Vec<Declaration>,
) -> (Member, Package) {
    let build_script = target_kinds
        .contains(&"custom-build")
        .then(|| dir(name).join("build.rs"));
    let member = Member {
        name: name.into(),
        id: id(name),
        dir: dir(name),
        lib_root: Some(dir(name).join("src/lib.rs")),
        build_script,
        targets: Vec::new(),
        target_kinds: target_kinds.iter().map(|kind| (*kind).into()).collect(),
        editions: target_kinds.iter().map(|_| "2024".into()).collect(),
        renamed: Vec::new(),
    };
    let package = Package {
        id: id(name),
        name: name.into(),
        path: Some(dir(name)),
        member: true,
        dependencies: Vec::new(),
        dev_dependencies: Vec::new(),
        target_kinds: target_kinds.iter().map(|kind| (*kind).into()).collect(),
        links: None,
        features: features
            .iter()
            .map(|feature| ((*feature).into(), Vec::new()))
            .collect(),
        declarations,
    };
    (member, package)
}

fn workspace(items: Vec<(Member, Package)>) -> Workspace {
    let (members, packages) = items.into_iter().unzip();
    Workspace {
        root: PathBuf::from("/w"),
        target_dir: PathBuf::from("/w/target"),
        members,
        packages,
    }
}

fn allowed_workspace() -> Workspace {
    workspace(vec![
        member_pkg("ironafs-time", &["lib"], &[], Vec::new()),
        member_pkg("ironafs-os", &["lib", "custom-build"], &[], Vec::new()),
        member_pkg("ironafs-test-support", &["lib"], &[], Vec::new()),
        member_pkg(
            CLOCK_DRIVER,
            &["lib", "test"],
            &[],
            vec![
                decl("normal", "ironafs-time", None, false, true),
                decl(
                    "normal",
                    "ironafs-os",
                    Some("cfg(target_os = \"linux\")"),
                    false,
                    true,
                ),
                decl("dev", "ironafs-test-support", None, false, true),
            ],
        ),
        member_pkg(
            "ironafs-rx-lab",
            &["lib"],
            &[],
            vec![decl("normal", CLOCK_DRIVER, None, false, true)],
        ),
        member_pkg(
            "ironafsd",
            &["bin"],
            &[],
            vec![decl("normal", CLOCK_DRIVER, None, false, true)],
        ),
        member_pkg(
            "ironafs-xdr",
            &["lib", "bench"],
            &[],
            vec![decl("dev", CLOCK_DRIVER, None, false, true)],
        ),
    ])
}

#[test]
fn allowed_clock_graph_passes() {
    assert_eq!(violations(&allowed_workspace()), []);
}

#[test]
fn clock_build_script_and_features_are_refused() {
    let mut graph = allowed_workspace();
    let clock_member = graph
        .members
        .iter_mut()
        .find(|m| m.name == CLOCK_DRIVER)
        .unwrap();
    clock_member.target_kinds.push("custom-build".into());
    clock_member.build_script = Some(dir(CLOCK_DRIVER).join("build.rs"));
    let clock_pkg = graph
        .packages
        .iter_mut()
        .find(|p| p.name == CLOCK_DRIVER)
        .unwrap();
    clock_pkg.target_kinds.push("custom-build".into());
    clock_pkg.features.push(("extra".into(), Vec::new()));

    let found = violations(&graph);
    assert!(
        found
            .iter()
            .any(|v| matches!(v, Violation::Target { target } if target == "custom-build")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|v| matches!(v, Violation::Feature { feature } if feature == "extra")),
        "{found:?}"
    );
}

#[test]
fn clock_os_target_predicate_and_driver_dependencies_are_checked() {
    for bad in [
        decl("normal", "ironafs-os", None, false, true),
        decl("normal", "ironafs-os", Some("cfg(all())"), false, true),
        decl("normal", "ironafs-sync", None, false, true),
        decl("build", "ironafs-time", None, false, true),
        decl("dev", "ironafs-xdr", None, false, true),
        decl("normal", "ironafs-test-support", None, false, true),
        decl("build", "ironafs-test-support", None, false, true),
        decl("normal", "ironafs-time", None, false, false),
    ] {
        let mut graph = allowed_workspace();
        let clock_pkg = graph
            .packages
            .iter_mut()
            .find(|p| p.name == CLOCK_DRIVER)
            .unwrap();
        clock_pkg.declarations = vec![bad];
        let found = violations(&graph);
        assert!(
            matches!(found.as_slice(), [Violation::DriverDependency { .. }]),
            "{found:?}"
        );
    }
}

#[test]
fn callers_are_restricted_by_role_kind_and_benchmark_target() {
    for (caller, kinds, dep_kind) in [
        ("ironafs-config", &["lib"][..], "normal"),
        ("ironafs-client", &["lib"], "normal"),
        ("ironafs-fuse", &["lib"], "normal"),
        ("ironafs-net", &["lib"], "normal"),
        ("ironafs-test-support", &["lib"], "normal"),
        ("ironafs-sim", &["lib"], "normal"),
        ("ironafs-cli", &["bin"], "normal"),
        ("xtask", &["lib"], "normal"),
        ("ironafs-rx-lab", &["lib"], "build"),
        ("ironafsd", &["bin"], "build"),
        ("ironafs-rx-lab", &["lib"], "dev"),
        ("ironafs-config", &["lib"], "dev"),
        ("ironafs-test-support", &["lib", "bench"], "dev"),
        ("ironafs-sim", &["lib", "bench"], "dev"),
        ("ironafs-cli", &["bin", "bench"], "dev"),
        ("xtask", &["lib", "bench"], "dev"),
    ] {
        let graph = workspace(vec![
            member_pkg("ironafs-time", &["lib"], &[], Vec::new()),
            member_pkg("ironafs-os", &["lib"], &[], Vec::new()),
            member_pkg(
                CLOCK_DRIVER,
                &["lib"],
                &[],
                vec![decl("normal", "ironafs-time", None, false, true)],
            ),
            member_pkg(
                caller,
                kinds,
                &[],
                vec![decl(dep_kind, CLOCK_DRIVER, None, false, true)],
            ),
        ]);
        let found = violations(&graph);
        assert!(
            matches!(
                found.as_slice(),
                [Violation::CallerDependency { from, .. }] if from == caller
            ),
            "{caller} ({dep_kind}, {kinds:?}): {found:?}"
        );
    }
}
