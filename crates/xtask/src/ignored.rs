// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Proves coverage of the workspace's ignored tests from the CI workflow.
//!
//! Direct evidence joins a workflow row to the identity of a test compiled
//! for that row. A child can inherit evidence from a directly selected
//! parent only on a row that also compiles the child.

mod child;
mod self_test;
mod shell;
mod source;
mod workflow;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;

use crate::Error;
use crate::metadata::{self, Workspace};
use crate::os::allowlist::{self, Cfg, Expression};
use crate::os::pin::{self, Pinned};

use self::shell::{Binary, Filter, Invocation, Mode};
use self::source::{Inventory, Test};
use self::workflow::{Selection, Site};

const CHECK: &str = "check-ignored";
const WORKFLOW: &str = ".github/workflows/ci.yml";
const CHILD_PREFIX: &str = "run only as a child of ";

pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    let workspace = metadata::load(None, &[])?;
    let compiler = pin::resolve(&workspace.root)?.map_err(|why| rules(vec![why]))?;
    if self_test {
        return self_test::run(&workspace.target_dir, &compiler, output);
    }
    for line in inspect(&workspace, &compiler)? {
        writeln!(output, "{line}").map_err(Error::io("report check-ignored"))?;
    }
    Ok(())
}

fn rules(violations: Vec<String>) -> Error {
    Error::Rules {
        check: CHECK,
        violations,
    }
}

fn inspect(workspace: &Workspace, compiler: &Pinned) -> Result<Vec<String>, Error> {
    let path = workspace.root.join(WORKFLOW);
    let workflow = fs::read_to_string(&path).map_err(Error::path_io("read CI workflow", &path))?;
    let selections =
        workflow::selections(&workflow).map_err(|why| rules(vec![format!("{WORKFLOW}: {why}")]))?;
    let inventory = source::inventory(workspace)?;
    let mut configs = BTreeMap::new();
    for selection in &selections {
        if !configs.contains_key(&selection.target) {
            configs.insert(
                selection.target.clone(),
                source::target_cfg(compiler, &workspace.root, &selection.target)?,
            );
        }
    }
    prove(&inventory, &selections, &configs)
}

type InvocationKey<'a> = (&'a Site, usize);
type Routes<'a> = BTreeMap<&'a Site, BTreeSet<&'a str>>;

#[derive(Default)]
struct Direct<'a> {
    routes: Vec<Routes<'a>>,
    steps: BTreeSet<&'a Site>,
    violations: Vec<String>,
}

impl<'a> Direct<'a> {
    fn check(
        inventory: &'a Inventory,
        selections: &'a [Selection],
        cfgs: &BTreeMap<String, Cfg>,
    ) -> Self {
        let mut evidence = Self {
            routes: vec![Routes::new(); inventory.tests.len()],
            ..Self::default()
        };
        let mut parents = BTreeSet::new();
        for test in &inventory.tests {
            if let Some(names) = test
                .ignored
                .as_deref()
                .and_then(|reason| reason.strip_prefix(CHILD_PREFIX))
            {
                parents.extend(
                    parent_names(names).split(", ").filter_map(|name| {
                        find_parent(test, name, inventory).map(|(index, _)| index)
                    }),
                );
            }
        }
        let mut filters = BTreeMap::new();
        let mut exact = BTreeMap::new();
        for selection in selections {
            evidence.select(
                inventory,
                selection,
                cfgs,
                &parents,
                &mut filters,
                &mut exact,
            );
        }
        for ((site, ordinal), matches) in filters {
            if !matches {
                evidence.violations.push(format!(
                    "{site}: invocation {}: filter matches no eligible tests",
                    ordinal + 1
                ));
            }
        }
        for (((site, ordinal), name), matches) in exact {
            if !matches {
                evidence.violations.push(format!(
                    "{site}: invocation {}: unresolved exact selector {name}",
                    ordinal + 1
                ));
            }
        }
        evidence
    }

    fn select(
        &mut self,
        inventory: &'a Inventory,
        selection: &'a Selection,
        cfgs: &BTreeMap<String, Cfg>,
        parents: &BTreeSet<usize>,
        filters: &mut BTreeMap<InvocationKey<'a>, bool>,
        exact: &mut BTreeMap<(InvocationKey<'a>, &'a str), bool>,
    ) {
        let invocation = &selection.invocation;
        let site = &selection.site;
        let key = (site, selection.ordinal);
        let Some(cfg) = cfgs.get(&selection.target) else {
            self.violations.push(format!(
                "{site}: missing target cfg for {}",
                selection.target
            ));
            return;
        };
        if !matches!(invocation.filter, Filter::All) {
            filters.entry(key).or_insert(false);
        }
        if let Filter::Exact(names) = &invocation.filter {
            for name in names {
                exact.entry((key, name)).or_insert(false);
            }
        }
        for (index, (test, routes)) in inventory.tests.iter().zip(&mut self.routes).enumerate() {
            if !selected(invocation, test) {
                continue;
            }
            match available(test, cfg) {
                Err(why) if test.ignored.is_some() || parents.contains(&index) => {
                    let violation = format!("{site}: {}: {why}", test.id);
                    if !self.violations.contains(&violation) {
                        self.violations.push(violation);
                    }
                    continue;
                }
                Ok(false) | Err(_) => continue,
                Ok(true) => (),
            }
            if let Some(found) = filters.get_mut(&key) {
                *found = true;
            }
            if let Some(found) = exact.get_mut(&(key, test.id.name.as_str())) {
                *found = true;
            }
            if test.ignored.is_some() {
                self.steps.insert(site);
            }
            routes
                .entry(site)
                .or_default()
                .insert(selection.target.as_str());
        }
    }
}

fn selected(invocation: &Invocation, test: &Test) -> bool {
    (invocation.packages.is_empty() || invocation.packages.contains(&test.id.package))
        && invocation.binaries.iter().any(|binary| {
            binary.matches(&test.id.kind, &test.id.binary)
                && (!matches!(binary, Binary::All) || test.default)
        })
        && match invocation.mode {
            Mode::Ordinary => test.ignored.is_none(),
            Mode::Only => test.ignored.is_some(),
            Mode::All => true,
        }
        && invocation.filter.matches(&test.id.name)
}

fn target_condition(expr: &Expression) -> bool {
    match expr {
        Expression::All(items) | Expression::Any(items) => items.iter().all(target_condition),
        Expression::Not(item) => target_condition(item),
        Expression::Name(name) => matches!(
            name.as_str(),
            "test"
                | "unix"
                | "windows"
                | "miri"
                | "debug_assertions"
                | "proc_macro"
                | "doc"
                | "doctest"
        ),
        Expression::Equals(key, _) => matches!(
            key.as_str(),
            "target_arch"
                | "target_endian"
                | "target_env"
                | "target_family"
                | "target_os"
                | "target_pointer_width"
                | "target_vendor"
                | "target_abi"
                | "target_has_atomic"
                | "target_feature"
                | "panic"
        ),
    }
}

fn available(test: &Test, cfg: &Cfg) -> Result<bool, &'static str> {
    if test
        .cfg
        .iter()
        .any(|expr| target_condition(expr) && !allowlist::accepts(expr, cfg))
    {
        return Ok(false);
    }
    if !test.required_features.is_empty() || !test.cfg.iter().all(target_condition) {
        return Err("unresolved test cfg or required features");
    }
    Ok(true)
}

fn prove(
    inventory: &Inventory,
    selections: &[Selection],
    cfgs: &BTreeMap<String, Cfg>,
) -> Result<Vec<String>, Error> {
    let mut direct = Direct::check(inventory, selections, cfgs);
    let ignored = inventory
        .tests
        .iter()
        .filter(|test| test.ignored.is_some())
        .count();
    if ignored == 0 {
        direct.violations.push("zero ignored tests".to_owned());
    }
    if direct.steps.is_empty() {
        direct.violations.push("zero selecting steps".to_owned());
    }
    let mut lines = Vec::new();
    let mut children = 0;
    for (test, routes) in inventory.tests.iter().zip(&direct.routes) {
        let Some(reason) = &test.ignored else {
            continue;
        };
        let location = format!("{} {}", test.id, test.location(test.line));
        if let Some(parents) = reason.strip_prefix(CHILD_PREFIX) {
            let proof = child_routes(test, parents, inventory, &direct.routes, cfgs);
            match proof {
                Ok(proof) => {
                    children += 1;
                    lines.extend(
                        proof
                            .into_iter()
                            .map(|proof| format!("{location} -> {proof}")),
                    );
                }
                Err(problems) => direct.violations.extend(problems),
            }
        } else if routes.is_empty() {
            direct
                .violations
                .push(format!("unselected ignored test {location}"));
        }
        lines.extend(
            routes
                .iter()
                .map(|(site, targets)| format!("{location} -> {site} {}", show_targets(targets))),
        );
    }
    if !direct.violations.is_empty() {
        return Err(rules(direct.violations));
    }
    lines.push(format!(
        "{CHECK}: {ignored} ignored tests covered by {} selecting steps and {children} child role{}",
        direct.steps.len(), if children == 1 { "" } else { "s" }
    ));
    Ok(lines)
}

fn show_targets(targets: &BTreeSet<&str>) -> String {
    format!(
        "[{}]",
        targets.iter().copied().collect::<Vec<_>>().join(", ")
    )
}

fn parent_names(parents: &str) -> String {
    // Rust uses a backslash followed by a line break to continue a string.
    // The token reader preserves the spelling; only that escape is needed
    // by the fixed annotation.
    let parents = parents.replace("\\\r\n", "\\\n");
    let mut segments = parents.split("\\\n");
    let mut parents = segments.next().unwrap_or_default().to_owned();
    for segment in segments {
        parents.push_str(segment.trim_start());
    }
    parents
}

fn find_parent<'a>(
    child: &Test,
    name: &str,
    inventory: &'a Inventory,
) -> Option<(usize, &'a Test)> {
    inventory.tests.iter().enumerate().find(|(_, parent)| {
        parent.id.package == child.id.package
            && parent.id.kind == child.id.kind
            && parent.id.binary == child.id.binary
            && parent.id.name == name
    })
}

fn child_routes(
    test: &Test,
    parents: &str,
    inventory: &Inventory,
    direct: &[Routes<'_>],
    cfgs: &BTreeMap<String, Cfg>,
) -> Result<Vec<String>, Vec<String>> {
    let mut had_selected = false;
    let mut found = Vec::new();
    let mut problems = Vec::new();
    for name in parent_names(parents).split(", ") {
        if !shell::test_name(name) {
            problems.push(format!("{}: unsupported child reason", test.id));
            continue;
        }
        let Some((index, parent)) = find_parent(test, name, inventory) else {
            problems.push(format!("{}: missing child parent {name}", test.id));
            continue;
        };
        let mut compatible = Routes::new();
        for (site, targets) in direct.get(index).into_iter().flatten() {
            for target in targets {
                let Some(cfg) = cfgs.get(*target) else {
                    continue;
                };
                match available(test, cfg) {
                    Ok(true) => {
                        compatible.entry(site).or_default().insert(target);
                    }
                    Ok(false) => (),
                    Err(why) => problems.push(format!("{}: {why} on {target}", test.id)),
                }
            }
        }
        if compatible.is_empty() {
            continue;
        }
        had_selected = true;
        for launch in child::launches(inventory, parent, test) {
            for (site, targets) in &compatible {
                found.push(format!(
                    "child of {name} at {} (role {}) via {site} {}",
                    parent.location(launch.line),
                    launch.role,
                    show_targets(targets)
                ));
            }
        }
    }
    if found.is_empty() && problems.is_empty() {
        let reason = if had_selected {
            "no matching launch"
        } else {
            "no selected parent"
        };
        problems.push(format!("{reason} for {}", test.id));
    }
    if problems.is_empty() {
        Ok(found)
    } else {
        Err(problems)
    }
}
