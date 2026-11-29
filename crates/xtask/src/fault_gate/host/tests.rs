// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The host stage over resolved edges, and the step-1 diagnostic.

use super::{diagnostic, host_path};
use crate::metadata::{Workspace, parse_workspace};

fn id(name: &str) -> String {
    format!("path+file:///w/crates/{name}#0.0.0")
}

/// One package: its name, its target kind, and its resolved edges, each a
/// dependency's name and its kind (`normal`, `build` or `dev`).
struct Node<'a> {
    name: &'a str,
    kind: &'a str,
    edges: &'a [(&'a str, &'a str)],
}

/// `cargo metadata` output for `nodes`, all members.
fn graph(nodes: &[Node<'_>]) -> Workspace {
    let packages: Vec<String> = nodes
        .iter()
        .map(|node| {
            let declared: Vec<String> = node
                .edges
                .iter()
                .map(|(to, kind)| {
                    let kind = if *kind == "normal" {
                        "null".to_owned()
                    } else {
                        format!("\"{kind}\"")
                    };
                    format!(
                        r#"{{"name":"{to}","kind":{kind},"rename":null,"optional":false,"features":[],"target":null}}"#
                    )
                })
                .collect();
            let file = if node.kind == "bin" { "main" } else { "lib" };
            format!(
                r#"{{"name":"{}","id":"{}","source":null,"features":{{}},"links":null,"manifest_path":"/w/crates/{}/Cargo.toml","dependencies":[{}],"targets":[{{"kind":["{}"],"name":"{}","src_path":"/w/crates/{}/src/{file}.rs","edition":"2024"}}]}}"#,
                node.name,
                id(node.name),
                node.name,
                declared.join(","),
                node.kind,
                if node.kind == "bin" { "afs" } else { node.name },
                node.name
            )
        })
        .collect();
    let nodes_text: Vec<String> = nodes
        .iter()
        .map(|node| {
            let deps: Vec<String> = node
                .edges
                .iter()
                .map(|(to, kind)| {
                    let kind = if *kind == "normal" {
                        "null".to_owned()
                    } else {
                        format!("\"{kind}\"")
                    };
                    format!(
                        r#"{{"name":"{}","pkg":"{}","dep_kinds":[{{"kind":{kind},"target":null}}]}}"#,
                        to.replace('-', "_"),
                        id(to)
                    )
                })
                .collect();
            format!(r#"{{"id":"{}","deps":[{}]}}"#, id(node.name), deps.join(","))
        })
        .collect();
    let members: Vec<String> = nodes
        .iter()
        .map(|node| format!("\"{}\"", id(node.name)))
        .collect();
    parse_workspace(&format!(
        r#"{{"packages":[{}],"workspace_members":[{}],"resolve":{{"nodes":[{}]}},"target_directory":"/w/target","workspace_root":"/w"}}"#,
        packages.join(","),
        members.join(","),
        nodes_text.join(",")
    ))
    .unwrap()
}

const DISK: Node<'static> = Node {
    name: "ironafs-disk",
    kind: "lib",
    edges: &[],
};

#[test]
fn host_path_finds_a_build_edge_to_the_disk() {
    let workspace = graph(&[
        DISK,
        Node {
            name: "x",
            kind: "lib",
            edges: &[("ironafs-disk", "build")],
        },
    ]);
    assert_eq!(
        host_path(&workspace, &id("ironafs-disk")).unwrap(),
        Some(vec!["x".to_owned(), "ironafs-disk".to_owned()])
    );
}

#[test]
fn host_path_finds_a_transitive_build_path() {
    let workspace = graph(&[
        DISK,
        Node {
            name: "y",
            kind: "lib",
            edges: &[("ironafs-disk", "normal")],
        },
        Node {
            name: "x",
            kind: "lib",
            edges: &[("y", "build")],
        },
    ]);
    assert_eq!(
        host_path(&workspace, &id("ironafs-disk")).unwrap(),
        Some(vec![
            "x".to_owned(),
            "y".to_owned(),
            "ironafs-disk".to_owned()
        ])
    );
}

#[test]
fn host_path_finds_a_proc_macro_that_reaches_the_disk() {
    let workspace = graph(&[
        DISK,
        Node {
            name: "m",
            kind: "proc-macro",
            edges: &[("ironafs-disk", "normal")],
        },
    ]);
    assert_eq!(
        host_path(&workspace, &id("ironafs-disk")).unwrap(),
        Some(vec!["m".to_owned(), "ironafs-disk".to_owned()])
    );
}

#[test]
fn host_path_passes_a_development_edge_and_no_edge() {
    let dev = graph(&[
        DISK,
        Node {
            name: "x",
            kind: "lib",
            edges: &[("ironafs-disk", "dev")],
        },
    ]);
    assert_eq!(host_path(&dev, &id("ironafs-disk")).unwrap(), None);
    let normal = graph(&[
        DISK,
        Node {
            name: "ironafs-cli",
            kind: "bin",
            edges: &[("ironafs-disk", "normal")],
        },
    ]);
    assert_eq!(host_path(&normal, &id("ironafs-disk")).unwrap(), None);
}

#[test]
fn diagnostic_reports_an_unreached_binary_and_never_counts_it_a_pass() {
    let unreached = graph(&[
        DISK,
        Node {
            name: "ironafs-cli",
            kind: "bin",
            edges: &[],
        },
    ]);
    assert_eq!(
        diagnostic(&unreached, &id("ironafs-disk")),
        [
            "afs: no Cargo-managed dependency path from `ironafs-cli` (no dependency declared, no \
          dependency in its lock entry); graph unreachable; not built"
        ]
    );
    let declared = graph(&[
        DISK,
        Node {
            name: "other",
            kind: "lib",
            edges: &[],
        },
        Node {
            name: "ironafs-cli",
            kind: "bin",
            edges: &[("other", "normal")],
        },
    ]);
    assert_eq!(
        diagnostic(&declared, &id("ironafs-disk")),
        ["afs: graph unreachable; not built"]
    );
    let reached = graph(&[
        DISK,
        Node {
            name: "ironafs-cli",
            kind: "bin",
            edges: &[("ironafs-disk", "normal")],
        },
    ]);
    assert_eq!(
        diagnostic(&reached, &id("ironafs-disk")),
        [
            "afs: reaches ironafs-disk in the graph (ironafs-cli → ironafs-disk); a diagnostic, no \
          credit"
        ]
    );
}
