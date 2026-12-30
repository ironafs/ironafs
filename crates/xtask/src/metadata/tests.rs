// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the workspace graph from `cargo metadata` output.

use std::path::{Path, PathBuf};

use super::{Declaration, Member, Package, Target, Workspace, parse_source_roots, parse_workspace};
use crate::Error;

const METADATA: &str = r#"{
  "packages": [
    {"name": "ironafs-a", "id": "path+file:///w/crates/ironafs-a#0.0.0", "source": null,
     "features": {}, "links": null, "manifest_path": "/w/crates/ironafs-a/Cargo.toml",
     "dependencies": [{"name": "ironafs-b", "kind": null, "rename": "bee", "optional": false,
                       "features": ["std"], "target": null},
                      {"name": "ironafs-c", "kind": "dev", "rename": null, "optional": false, "features": [],
                       "target": null},
                      {"name": "outside", "kind": "build", "rename": null, "optional": false, "features": [],
                       "target": null},
                      {"name": "ironafs-d", "kind": "dev", "rename": null, "optional": false, "features": [],
                       "target": null},
                      {"name": "ironafs-d", "kind": null, "rename": null, "optional": true,
                       "features": [], "target": "cfg(windows)"}],
     "targets": [{"kind": ["lib"], "name": "lib", "src_path": "/w/crates/ironafs-a/src/lib.rs", "edition": "2024"}]},
    {"name": "ironafs-b", "id": "path+file:///w/crates/ironafs-b#0.0.0",
     "features": {"std": [], "default": ["std"]}, "links": null, "manifest_path": "/w/crates/ironafs-b/Cargo.toml",
     "dependencies": [{"name": "outside", "kind": null, "rename": null, "optional": false, "features": [],
                       "target": null}],
     "targets": [{"kind": ["lib"], "name": "lib", "src_path": "/w/crates/ironafs-b/src/lib.rs", "edition": "2024"}]},
    {"name": "ironafs-c", "id": "path+file:///w/crates/ironafs-c#0.0.0",
     "features": {}, "links": null, "manifest_path": "/w/crates/ironafs-c/Cargo.toml", "dependencies": [],
     "targets": [{"kind": ["bin"], "name": "bin", "src_path": "/w/crates/ironafs-c/src/main.rs", "edition": "2024"}]},
    {"name": "ironafs-d", "id": "path+file:///w/crates/ironafs-d#0.0.0",
     "features": {}, "links": "native", "manifest_path": "/w/crates/ironafs-d/Cargo.toml", "dependencies": [],
     "targets": [{"kind": ["lib"], "name": "lib", "src_path": "/w/crates/ironafs-d/src/lib.rs", "edition": "2024"},
                 {"kind": ["custom-build"], "name": "custom-build", "src_path": "/w/crates/ironafs-d/build.rs", "edition": "2018"}]},
    {"name": "outside", "id": "registry+https://example.invalid#outside@1.0.0",
     "source": "registry+https://example.invalid", "manifest_path": "/r/outside/Cargo.toml", "dependencies": [],
     "features": {}, "links": null,
     "targets": [{"kind": ["proc-macro"], "name": "outside", "src_path": "/r/outside/src/lib.rs"}]}
  ],
  "workspace_members": [
    "path+file:///w/crates/ironafs-a#0.0.0",
    "path+file:///w/crates/ironafs-b#0.0.0",
    "path+file:///w/crates/ironafs-c#0.0.0",
    "path+file:///w/crates/ironafs-d#0.0.0"
  ],
  "resolve": {"nodes": [
    {"id": "path+file:///w/crates/ironafs-a#0.0.0", "deps": [
      {"name": "bee", "pkg": "path+file:///w/crates/ironafs-b#0.0.0",
       "dep_kinds": [{"kind": null, "target": null}]},
      {"name": "ironafs_c", "pkg": "path+file:///w/crates/ironafs-c#0.0.0",
       "dep_kinds": [{"kind": "dev", "target": null}]},
      {"name": "outside", "pkg": "registry+https://example.invalid#outside@1.0.0",
       "dep_kinds": [{"kind": "build", "target": null}]},
      {"name": "ironafs_d", "pkg": "path+file:///w/crates/ironafs-d#0.0.0",
       "dep_kinds": [{"kind": "dev", "target": null}, {"kind": null, "target": "cfg(windows)"}]}
    ]},
    {"id": "path+file:///w/crates/ironafs-b#0.0.0", "deps": [
      {"name": "outside", "pkg": "registry+https://example.invalid#outside@1.0.0",
       "dep_kinds": [{"kind": null, "target": null}]}
    ]},
    {"id": "path+file:///w/crates/ironafs-c#0.0.0", "deps": []},
    {"id": "path+file:///w/crates/ironafs-d#0.0.0", "deps": []},
    {"id": "registry+https://example.invalid#outside@1.0.0", "deps": []}
  ]},
  "target_directory": "/w/target",
  "workspace_root": "/w"
}"#;

#[test]
fn source_roots_keeps_manifest_target_and_unresolved_declarations() {
    let source = r#"{
      "packages": [{"id":"fuzz", "name":"ironafs-fuzz", "manifest_path":"/w/fuzz/Cargo.toml",
        "targets":[{"name":"test_fuzz", "kind":["bin"], "edition":"2024", "src_path":"/w/fuzz/target.rs"}],
        "dependencies":[
          {"name":"ironafs-crypto", "rename":"crypto", "kind":null, "optional":false, "features":[], "path":"/w/crates/ironafs-crypto"},
          {"name":"registry-fixture", "rename":null, "kind":"build", "optional":false, "features":[]}
        ]}],
      "workspace_members":["fuzz"], "resolve":null
    }"#;
    let packages = parse_source_roots(source).unwrap();
    let [package] = packages.as_slice() else {
        panic!("expected one package: {packages:?}")
    };
    assert_eq!(package.manifest, Path::new("/w/fuzz/Cargo.toml"));
    assert_eq!(package.targets[0].name, "test_fuzz");
    let declarations: Vec<_> = package
        .declarations
        .iter()
        .map(|d| {
            (
                d.kind.as_str(),
                d.package.as_str(),
                d.name.as_str(),
                d.path.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        declarations,
        [
            (
                "normal",
                "ironafs-crypto",
                "crypto",
                Some(Path::new("/w/crates/ironafs-crypto"))
            ),
            ("build", "registry-fixture", "registry-fixture", None),
        ]
    );
}

fn package(name: &str, path: bool, member: bool, dependencies: &[&str]) -> Package {
    Package {
        id: id(name),
        name: name.into(),
        path: path.then(|| PathBuf::from(format!("/w/crates/{name}"))),
        member,
        dependencies: dependencies.iter().map(|name| id(name)).collect(),
        dev_dependencies: Vec::new(),
        target_kinds: vec!["lib".into()],
        links: None,
        features: Vec::new(),
        declarations: Vec::new(),
    }
}

fn id(name: &str) -> String {
    if name == "outside" {
        "registry+https://example.invalid#outside@1.0.0".into()
    } else {
        format!("path+file:///w/crates/{name}#0.0.0")
    }
}

fn member(name: &str, lib: Option<&str>, target_kinds: &[&str]) -> Member {
    Member {
        name: name.into(),
        id: id(name),
        dir: PathBuf::from(format!("/w/crates/{name}")),
        lib_root: lib.map(|file| PathBuf::from(format!("/w/crates/{name}/{file}"))),
        targets: target_kinds
            .iter()
            .map(|&kind| {
                let file = match kind {
                    "lib" => lib.unwrap(),
                    "bin" => "src/main.rs",
                    _ => "build.rs",
                };
                Target {
                    name: kind.into(),
                    kinds: vec![kind.into()],
                    root: PathBuf::from(format!("/w/crates/{name}/{file}")),
                    required_features: Vec::new(),
                }
            })
            .collect(),
        target_kinds: target_kinds.iter().map(|kind| (*kind).into()).collect(),
        editions: target_kinds.iter().map(|_| "2024".into()).collect(),
        build_script: None,
        renamed: Vec::new(),
    }
}

fn declaration(
    kind: &str,
    package: &str,
    name: &str,
    optional: bool,
    features: &[&str],
    target: Option<&str>,
) -> Declaration {
    Declaration {
        kind: kind.into(),
        package: package.into(),
        name: name.into(),
        optional,
        features: features.iter().map(|feature| (*feature).into()).collect(),
        target: target.map(str::to_owned),
        path: None,
    }
}

fn a_declarations() -> Vec<Declaration> {
    vec![
        declaration("normal", "ironafs-b", "bee", false, &["std"], None),
        declaration("dev", "ironafs-c", "ironafs-c", false, &[], None),
        declaration("build", "outside", "outside", false, &[], None),
        declaration("dev", "ironafs-d", "ironafs-d", false, &[], None),
        declaration(
            "normal",
            "ironafs-d",
            "ironafs-d",
            true,
            &[],
            Some("cfg(windows)"),
        ),
    ]
}

#[test]
fn parse_workspace_follows_package_ids_and_keeps_development_edges_apart() {
    let workspace = parse_workspace(METADATA).unwrap();

    assert_eq!(
        workspace,
        Workspace {
            root: PathBuf::from("/w"),
            target_dir: PathBuf::from("/w/target"),
            members: vec![
                // `bee` is ironafs-b under another name.
                Member {
                    renamed: vec!["bee".into()],
                    ..member("ironafs-a", Some("src/lib.rs"), &["lib"])
                },
                member("ironafs-b", Some("src/lib.rs"), &["lib"]),
                member("ironafs-c", None, &["bin"]),
                Member {
                    editions: vec!["2024".into(), "2018".into()],
                    build_script: Some(PathBuf::from("/w/crates/ironafs-d/build.rs")),
                    ..member("ironafs-d", Some("src/lib.rs"), &["lib", "custom-build"])
                },
            ],
            packages: vec![
                Package {
                    dev_dependencies: vec![id("ironafs-c")],
                    declarations: a_declarations(),
                    ..package(
                        "ironafs-a",
                        true,
                        true,
                        &["ironafs-b", "outside", "ironafs-d"],
                    )
                },
                Package {
                    features: vec![
                        ("std".into(), Vec::new()),
                        ("default".into(), vec!["std".into()]),
                    ],
                    declarations: vec![declaration(
                        "normal",
                        "outside",
                        "outside",
                        false,
                        &[],
                        None
                    )],
                    ..package("ironafs-b", true, true, &["outside"])
                },
                Package {
                    target_kinds: vec!["bin".into()],
                    ..package("ironafs-c", true, true, &[])
                },
                Package {
                    target_kinds: vec!["lib".into(), "custom-build".into()],
                    links: Some("native".into()),
                    ..package("ironafs-d", true, true, &[])
                },
                Package {
                    target_kinds: vec!["proc-macro".into()],
                    ..package("outside", false, false, &[])
                },
            ],
        }
    );
    assert_eq!(
        workspace.members[0].lib_dir(),
        Some(Path::new("/w/crates/ironafs-a/src"))
    );
}

#[test]
fn parse_workspace_rejects_output_without_a_resolved_graph() {
    for text in [
        "not json",
        r#"{"packages": [], "workspace_members": [], "target_directory": "/t", "workspace_root": "/w"}"#,
        &METADATA.replace(
            "\"pkg\": \"path+file:///w/crates/ironafs-b#0.0.0\"",
            "\"pkg\": \"path+file:///w/crates/unknown#0.0.0\"",
        ),
        &METADATA.replace(
            "{\"id\": \"path+file:///w/crates/ironafs-c#0.0.0\", \"deps\": []},",
            "",
        ),
        &METADATA.replace("\"source\": null", "\"source\": 1"),
        &METADATA.replace(
            "\"features\": {}, \"links\": null, \"manifest_path\": \"/w/crates/ironafs-c",
            "\"manifest_path\": \"/w/crates/ironafs-c",
        ),
        &METADATA.replace("\"links\": \"native\"", "\"links\": 1"),
        &METADATA.replace(", \"edition\": \"2018\"", ""),
        &METADATA.replace("\"rename\": \"bee\"", "\"rename\": 1"),
        &METADATA.replace("\"optional\": true", "\"optional\": null"),
        &METADATA.replace("\"features\": [\"std\"]", "\"features\": [1]"),
        &METADATA.replace("\"target\": \"cfg(windows)\"", "\"target\": 1"),
        &METADATA.replace("\"default\": [\"std\"]", "\"default\": \"std\""),
    ] {
        assert!(
            matches!(
                parse_workspace(text),
                Err(Error::UnexpectedOutput("cargo metadata"))
            ),
            "input {text}"
        );
    }
}

#[test]
fn metadata_command_turns_every_feature_on_with_no_platform_filter() {
    // ADR 0004, C4, point 3: the dependency rules read the packages Cargo
    // reports with every feature on and for every platform.
    for manifest in [None, Some(Path::new("/w/Cargo.toml"))] {
        let command = super::command(manifest, &[]);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args.iter().any(|arg| arg == "--all-features"), "{args:?}");
        assert!(
            !args.iter().any(|arg| arg.starts_with("--filter-platform")
                || arg.starts_with("--features")
                || arg == "--no-default-features"),
            "{args:?}"
        );
    }
}

#[test]
fn shown_keeps_nested_paths_and_leaves_outside_paths_intact() {
    let workspace = parse_workspace(METADATA).unwrap();
    for (path, expected) in [
        ("/w/crates/a/src/lib.rs", "crates/a/src/lib.rs"),
        ("/w/crates/b/src/lib.rs", "crates/b/src/lib.rs"),
        ("/w", ""),
        ("/w-other/src/lib.rs", "/w-other/src/lib.rs"),
        ("/outside/lib.rs", "/outside/lib.rs"),
    ] {
        assert_eq!(
            workspace.shown(Path::new(path)).as_os_str(),
            Path::new(expected).as_os_str(),
            "{path}"
        );
    }
}

#[cfg(unix)]
#[test]
fn shown_preserves_non_utf8_components_inside_and_outside_the_workspace() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let workspace = parse_workspace(METADATA).unwrap();
    for (path, expected) in [
        (&b"/w/src/\xff/lib.rs"[..], &b"src/\xff/lib.rs"[..]),
        (b"/outside/\xff/lib.rs", b"/outside/\xff/lib.rs"),
    ] {
        assert_eq!(
            workspace
                .shown(Path::new(OsStr::from_bytes(path)))
                .as_os_str(),
            OsStr::from_bytes(expected)
        );
    }
}
