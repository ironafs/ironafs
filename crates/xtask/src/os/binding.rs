// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two-way comparison of a row's code on one target with the row's
//! clauses (ADR 0005, point 2): every item and operation the clauses
//! require must be found, and every item and operation found must be one
//! the clauses allow on that target.
//!
//! What it compares: the declared foreign items, each one's safety and
//! calling convention (Declarations), each extern block's link (Link),
//! and the exact count of each kind of site by its identity (Site counts):
//! call blocks by the declaration they call, write, read and adoption
//! blocks by the canonical path of their operation, and unsafe impls by
//! their canonical trait and self type (`resolve`). Operand predicates
//! and source origins identify roles, each with its own required count.
//!
//! Every clause is either established here, refused (`callback_problems`,
//! `origin_problems`, a pending prerequisite, a form this check does not
//! read), or listed as a gap (`unchecked`); a clause of a kind this check
//! does not know fails (`coverage_problems`). A path that does not resolve
//! fails, and one outside the crate must be on the external-item list.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::contract::{Clause, Column, Contract, Operand, origins};
use super::grammar::Def;
use super::inventory::{Code, Row};
use super::operand::{self, Reader, Record};
use super::resolve::{Class, Listed, Modules, Target, listed, module_path, normal};
use super::scan::{PathUse, Scan, Site, SiteKind};

#[cfg(test)]
mod tests;

/// One site of a row as the target's code holds it, with its file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Observed<'a> {
    /// The file, relative to the crate.
    pub(crate) file: &'a Path,
    pub(crate) site: &'a Site,
}

/// One file a target compiles, with what it holds and whether it is a
/// row's own file (under the grammar) or a shared one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Compiled<'a> {
    pub(crate) path: &'a Path,
    pub(crate) scan: &'a Scan,
    pub(crate) row: bool,
}

/// One direct safe call resolved by the scan of all compiled files.
pub(crate) struct SafeCall<'a> {
    pub(crate) file: &'a Path,
    pub(crate) usage: &'a PathUse,
    pub(crate) operation: String,
    pub(crate) item: &'a str,
}

/// The clause kinds of each column this check establishes, refuses or
/// lists; anything else fails (`coverage_problems`).
const KNOWN: &[(Column, &[&str])] = &[
    (Column::Targets, &["targets", "withheld", "consumer_scope"]),
    (
        Column::Foreign,
        &[
            "decl",
            "callback",
            "safe_call",
            "arg",
            "pointee",
            "arity",
            "operand_type",
            "source_proof",
            "proof",
            "abi_names",
            "qualified_abi_name",
        ],
    ),
    (Column::Link, &["items", "none"]),
    (
        Column::Declarations,
        &["items", "unsafe_items", "safe", "none"],
    ),
    (
        Column::Counts,
        &["call", "read", "adopt", "write", "impl", "none"],
    ),
];

/// How the row's code on `target` departs from its clauses.
pub(crate) fn problems(
    contract: &Contract,
    target: &str,
    sites: &[Observed<'_>],
    modules: &Modules<'_>,
) -> Vec<String> {
    checked(contract, target, sites, modules, None)
}

/// Compare operation identities once, then apply the selected operand obligations.
pub(crate) fn checked(
    contract: &Contract,
    target: &str,
    sites: &[Observed<'_>],
    modules: &Modules<'_>,
    operands: Option<(&Reader<'_, '_>, &mut Vec<Record>, Reviewed<'_>)>,
) -> Vec<String> {
    let mut found = coverage_problems(contract, target);
    let declared: Vec<&str> = contract.declarations(target);
    let mut held: BTreeSet<&str> = BTreeSet::new();
    for site in sites {
        let SiteKind::Extern { abi, link, items } = &site.site.kind else {
            continue;
        };
        if items.is_empty() {
            found.extend(empty_block_problems(contract, target, abi));
        }
        for item in items {
            if !held.insert(&item.name) {
                found.push(format!("declares `{}` twice", item.name));
            }
            if !declared.contains(&item.name.as_str()) {
                found.push(format!(
                    "declares `{}`, which the row does not allow here (point 7.1)",
                    item.name
                ));
                continue;
            }
            found.extend(declaration_problems(
                contract, target, &item.name, item.safe, abi,
            ));
        }
        found.extend(link_problems(contract, target, link.as_deref()));
    }
    for name in &declared {
        if !held.contains(name) {
            found.push(format!(
                "does not declare `{name}`, which the row requires here"
            ));
        }
    }
    let decls = declared_paths(sites);
    let (required, mut term_problems) = required_counts(contract, target);
    found.append(&mut term_problems);
    let mut identities = Vec::new();
    for site in sites {
        match identity(site, modules, &decls, &required) {
            Ok(Some(key)) => identities.push((site, key)),
            Ok(None) => {}
            Err(problem) => found.push(problem),
        }
    }
    found.extend(count_problems(&required, &identities));
    found.extend(arity_problems(contract, target, &identities));
    if let Some((reader, records, reviewed)) = operands
        && found.is_empty()
    {
        found.extend(role_problems(
            contract,
            target,
            &identities,
            reader,
            &reviewed,
            records,
        ));
    }
    found
}

/// Every clause of the row on `target` is of a kind this check knows; a
/// pending prerequisite refuses implementation (points 2 and 6.7).
fn coverage_problems(contract: &Contract, target: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (column, kinds) in KNOWN {
        for clause in contract.on(*column, target) {
            if clause.name == "pending" {
                found.push(format!(
                    "names `{clause}`, a prerequisite still open, so the row cannot be \
                     implemented (point 6.7)"
                ));
            } else if !kinds.contains(&clause.name.as_str()) {
                found.push(format!(
                    "names `{clause}`, a clause of the {} column this check does not establish",
                    column.heading()
                ));
            }
        }
    }
    found
}

/// The calling convention and safety the Declarations cell gives on
/// `target` to the items it does not refine: `Err` if no single clause
/// gives them.
fn default_declaration(contract: &Contract, target: &str) -> Result<(String, bool), String> {
    let defaults: Vec<&Clause> = contract
        .on(Column::Declarations, target)
        .into_iter()
        .filter(|clause| matches!(clause.name.as_str(), "items" | "unsafe_items"))
        .collect();
    let [clause] = defaults.as_slice() else {
        return Err(format!(
            "has {} Declarations defaults here, where the row gives exactly one",
            defaults.len()
        ));
    };
    let abi = clause
        .name_at(0)
        .ok_or_else(|| format!("names `{clause}` without a calling convention"))?;
    let safe = match (clause.name.as_str(), clause.name_at(1)) {
        ("items", Some("safe")) => true,
        ("unsafe_items", None) | ("items", Some("unsafe")) => false,
        _ => {
            return Err(format!(
                "names `{clause}`, a safety this check does not read"
            ));
        }
    };
    Ok((abi.to_owned(), safe))
}

/// The safety and calling convention the row's Declarations cell gives
/// `name` on `target`, against the declaration found.
fn declaration_problems(
    contract: &Contract,
    target: &str,
    name: &str,
    safe: bool,
    abi: &str,
) -> Vec<String> {
    let refinements: Vec<&Clause> = contract
        .on(Column::Declarations, target)
        .into_iter()
        .filter(|clause| clause.name == "safe" && clause.name_at(0) == Some(name))
        .collect();
    let expected = match refinements.as_slice() {
        [] => default_declaration(contract, target),
        [clause] => clause
            .name_at(1)
            .map(|abi| (abi.to_owned(), true))
            .ok_or_else(|| format!("names `{clause}` without a calling convention")),
        _ => Err(format!("refines `{name}` more than once here")),
    };
    let (expected_abi, expected_safe) = match expected {
        Ok(expected) => expected,
        Err(problem) => return vec![problem],
    };
    let mut found = Vec::new();
    if expected_abi != abi {
        found.push(format!(
            "declares `{name}` in an extern \"{abi}\" block, where the row gives `{expected_abi}`"
        ));
    }
    if expected_safe != safe {
        found.push(format!(
            "declares `{name}` {}, where the row declares it {}",
            safety(safe),
            safety(expected_safe)
        ));
    }
    found
}

/// An extern block that declares nothing still has its calling convention
/// checked, and is refused on a row that declares nothing.
fn empty_block_problems(contract: &Contract, target: &str, abi: &str) -> Vec<String> {
    if contract.declarations(target).is_empty() {
        return vec!["has an extern block, where the row declares nothing here".to_owned()];
    }
    match default_declaration(contract, target) {
        Ok((expected, _)) if expected == abi => Vec::new(),
        Ok((expected, _)) => vec![format!(
            "has an empty extern \"{abi}\" block, where the row gives `{expected}`"
        )],
        Err(problem) => vec![problem],
    }
}

const fn safety(safe: bool) -> &'static str {
    if safe { "safe" } else { "unsafe" }
}

/// The `#[link]` arguments a link origin requires: none for the C
/// library and libSystem, which are linked by default; the name and kind
/// for a raw DLL, a framework and the static shim.
fn expected_link(origin: &Clause) -> Result<Option<BTreeSet<String>>, String> {
    let link = |name: &str, kind: &str| {
        Some(BTreeSet::from([
            format!("name={name}"),
            format!("kind={kind}"),
        ]))
    };
    match origin.operands.as_slice() {
        [Operand::Name(name)] if matches!(name.as_str(), "c_library" | "libSystem") => Ok(None),
        [Operand::Clause(kind)] => match (kind.name.as_str(), kind.operands.as_slice()) {
            ("raw_dylib", [Operand::Text(name)]) => Ok(link(name, "raw-dylib")),
            ("framework", [Operand::Text(name)]) => Ok(link(name, "framework")),
            ("static_shim", [Operand::Text(name), Operand::Name(system)])
                if system == "libSystem" =>
            {
                Ok(link(name, "static"))
            }
            _ => Err(format!(
                "names the link origin `{origin}`, which this check does not read"
            )),
        },
        _ => Err(format!(
            "names the link origin `{origin}`, which this check does not read"
        )),
    }
}

/// An extern block's `#[link]` against the one link origin the Link cell
/// gives on `target`.
fn link_problems(contract: &Contract, target: &str, link: Option<&str>) -> Vec<String> {
    let origins: Vec<&Clause> = contract
        .on(Column::Link, target)
        .into_iter()
        .filter(|clause| clause.name == "items")
        .collect();
    let [origin] = origins.as_slice() else {
        return vec![format!(
            "has an extern block linked as {link:?}, where the row gives no single link origin \
             here"
        )];
    };
    let expected = match expected_link(origin) {
        Ok(expected) => expected,
        Err(problem) => return vec![problem],
    };
    let found: Option<BTreeSet<String>> =
        link.map(|link| link.split(';').map(str::to_owned).collect());
    if found == expected {
        Vec::new()
    } else {
        vec![format!(
            "has an extern block linked as {link:?}, where the row gives `{origin}`"
        )]
    }
}

/// The canonical path of each foreign item the row's extern blocks
/// declare, with its name.
pub(crate) fn declared_paths(sites: &[Observed<'_>]) -> BTreeMap<String, String> {
    let mut paths = BTreeMap::new();
    for site in sites {
        let SiteKind::Extern { items, .. } = &site.site.kind else {
            continue;
        };
        let Some(module) = module_path(site.file) else {
            continue;
        };
        for item in items {
            let path = if module.is_empty() {
                format!("crate::{}", item.name)
            } else {
                format!("crate::{module}::{}", item.name)
            };
            paths.insert(path, item.name.clone());
        }
    }
    paths
}

/// The kinds of counted site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Call,
    Read,
    Adopt,
    Write,
    Impl,
}

impl Kind {
    pub(crate) fn verb(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::Read => "read",
            Self::Adopt => "adopt",
            Self::Write => "write",
            Self::Impl => "impl",
        }
    }

    /// `count` sites of this kind, in words.
    fn counted(self, count: u64) -> String {
        let noun = match self {
            Self::Call => "call block",
            Self::Read => "read block",
            Self::Adopt => "adoption block",
            Self::Write => "write block",
            Self::Impl => "unsafe impl",
        };
        let plural = if count == 1 { "" } else { "s" };
        format!("{count} {noun}{plural}")
    }
}

/// The exact counts the Site counts cell requires on `target`, by kind and
/// identity, and the terms it cannot read.
fn required_counts(
    contract: &Contract,
    target: &str,
) -> (BTreeMap<(Kind, String), u64>, Vec<String>) {
    let mut required: BTreeMap<(Kind, String), u64> = BTreeMap::new();
    let mut problems = Vec::new();
    for term in contract.on(Column::Counts, target) {
        let key = match term.name.as_str() {
            "call" => term.name_at(0).map(|name| (Kind::Call, name.to_owned())),
            "read" | "adopt" | "write" => {
                let kind = match term.name.as_str() {
                    "read" => Kind::Read,
                    "adopt" => Kind::Adopt,
                    _ => Kind::Write,
                };
                match term.name_at(0) {
                    Some(path) if path.contains("::") => Some((kind, normal(path))),
                    _ => {
                        problems.push(format!(
                            "names `{term}`, whose operation is no path this check can bind"
                        ));
                        continue;
                    }
                }
            }
            "impl" => term
                .name_at(0)
                .zip(term.name_at(1))
                .map(|(trait_path, self_type)| {
                    (
                        Kind::Impl,
                        impl_key(&normal(trait_path), &normal(self_type)),
                    )
                }),
            // `none()` requires nothing; `pending` and unknown kinds are
            // `coverage_problems`'.
            _ => continue,
        };
        let count = match term.operands.last() {
            Some(Operand::Number(count)) => Some(*count),
            _ => None,
        };
        match (key, count) {
            (Some(key), Some(count)) => {
                let total = required.entry(key).or_default();
                match total.checked_add(count) {
                    Some(sum) => *total = sum,
                    None => problems.push(format!(
                        "names `{term}`, whose counts overflow when added to the others of its \
                         operation"
                    )),
                }
            }
            _ => problems.push(format!("names `{term}`, which this check cannot count")),
        }
    }
    (required, problems)
}

/// What a site is, by kind and canonical identity: a call of one of the
/// row's declarations, or a write, read or adoption a term names, or an
/// unsafe impl; `Err` if it resolves to nothing or to nothing the row
/// allows.
fn identity(
    site: &Observed<'_>,
    modules: &Modules<'_>,
    decls: &BTreeMap<String, String>,
    required: &BTreeMap<(Kind, String), u64>,
) -> Result<Option<(Kind, String)>, String> {
    match &site.site.kind {
        SiteKind::Block { operation, .. } => {
            let resolved = modules.resolve(operation, site.file).map_err(|why| {
                format!("holds a block of `{operation}`, whose path does not resolve: {why}")
            })?;
            if let Some(name) = decls.get(&resolved.path) {
                return Ok(Some((Kind::Call, name.clone())));
            }
            if resolved.target == Target::External {
                match listed(&resolved.path) {
                    Some(Listed::Function) => {}
                    Some(Listed::Method(trait_path)) => {
                        if !modules.imports_trait(site.file, trait_path) {
                            return Err(format!(
                                "holds a block of `{operation}`, `{}`, without its trait imported \
                                 (`{trait_path}`) in {}",
                                resolved.path,
                                site.file.display()
                            ));
                        }
                    }
                    _ => {
                        return Err(format!(
                            "holds a block of `{operation}`, `{}`, which is not on the \
                             external-item list",
                            resolved.path
                        ));
                    }
                }
            }
            [Kind::Write, Kind::Read, Kind::Adopt]
                .into_iter()
                .map(|kind| (kind, resolved.path.clone()))
                .find(|key| required.contains_key(key))
                .map(Some)
                .ok_or_else(|| {
                    format!(
                        "holds a block of `{operation}`, which no term of the row allows here \
                         (point 7.1)"
                    )
                })
        }
        SiteKind::Impl {
            trait_path,
            self_type,
        } => {
            let unresolved = |what: &str, path: &str, why: String| {
                format!(
                    "holds an unsafe impl of `{trait_path}` for `{self_type}`, whose {what} \
                     `{path}` does not resolve: {why}"
                )
            };
            let trait_resolved = modules
                .resolve(trait_path, site.file)
                .map_err(|why| unresolved("trait", trait_path, why))?;
            let type_resolved = modules
                .resolve(self_type, site.file)
                .map_err(|why| unresolved("type", self_type, why))?;
            let listed_trait = trait_resolved.target == Target::External
                && listed(&trait_resolved.path) == Some(Listed::ImplTrait);
            let local_type = matches!(
                type_resolved.target,
                Target::Item {
                    def: Def::Struct(_) | Def::Enum(_) | Def::Union | Def::Type,
                    ..
                }
            );
            let key = (
                Kind::Impl,
                impl_key(&trait_resolved.path, &type_resolved.path),
            );
            (listed_trait && local_type && required.contains_key(&key))
                .then_some(Some(key))
                .ok_or_else(|| {
                    format!(
                        "holds an unsafe impl of `{trait_path}` for `{self_type}`, which no term \
                         of the row allows here (point 7.1)"
                    )
                })
        }
        SiteKind::Extern { .. } | SiteKind::StandInFn => Ok(None),
    }
}

/// The counts found against the counts required, both ways, so a missing,
/// an extra and a miscounted operation each fail.
fn count_problems(
    required: &BTreeMap<(Kind, String), u64>,
    identities: &[(&Observed<'_>, (Kind, String))],
) -> Vec<String> {
    let mut observed: BTreeMap<&(Kind, String), u64> = BTreeMap::new();
    for (_, key) in identities {
        *observed.entry(key).or_default() += 1;
    }
    let mut found = Vec::new();
    for (key, count) in required {
        let held_count = observed.get(key).copied().unwrap_or_default();
        if held_count != *count {
            found.push(format!(
                "holds {} of `{}` where the row requires {count}",
                key.0.counted(held_count),
                key.1
            ));
        }
    }
    for (key, count) in &observed {
        if !required.contains_key(*key) {
            found.push(format!(
                "holds {} of `{}`, which the row does not count here",
                key.0.counted(*count),
                key.1
            ));
        }
    }
    found
}

pub(super) fn role_name(term: &Clause) -> Option<&str> {
    match term.name.as_str() {
        "call" if term.operands.len() == 3 => term.name_at(1),
        "adopt" | "read" => term.name_at(1),
        _ => None,
    }
}

/// Current evidence is supplied by the caller for the whole implemented
/// group, even when this run only built part of that group.
pub(crate) type CurrentEvidence = BTreeSet<(String, String, String)>;

pub(super) struct Reviewed<'a> {
    pub(super) row: &'a Row,
    pub(super) current: &'a CurrentEvidence,
}

impl Reviewed<'_> {
    fn current_for(&self, obligation: &str) -> bool {
        let mut targets = self
            .row
            .status
            .keys()
            .filter(|target| self.row.implemented_on(target))
            .peekable();
        targets.peek().is_some()
            && targets.all(|target| {
                self.current
                    .contains(&(self.row.id.clone(), target.clone(), obligation.to_owned()))
            })
    }
}

fn missing_review(origin: &Clause, reviewed: Option<&Reviewed<'_>>) -> bool {
    origin.name == "reviewed"
        && !origin
            .name_at(0)
            .is_some_and(|name| reviewed.is_some_and(|reviewed| reviewed.current_for(name)))
}

struct Role<'a> {
    term: &'a Clause,
    name: &'a str,
    restrictions: Vec<&'a Clause>,
    origins: Vec<&'a Clause>,
    count: u64,
}

impl<'a> Role<'a> {
    fn operands(&self) -> Vec<&'a Clause> {
        self.restrictions
            .iter()
            .copied()
            .filter(|clause| clause.name != "arity")
            .collect()
    }
}

struct RoleGroup<'a> {
    roles: Vec<Role<'a>>,
    required: u64,
    assigned: u64,
    location: Option<String>,
}

fn role_problems(
    contract: &Contract,
    target: &str,
    sites: &[(&Observed<'_>, (Kind, String))],
    reader: &Reader<'_, '_>,
    reviewed: &Reviewed<'_>,
    records: &mut Vec<Record>,
) -> Vec<String> {
    let foreign = contract.on(Column::Foreign, target);
    let counts = contract.on(Column::Counts, target);
    let terms: Vec<_> = counts
        .iter()
        .copied()
        .filter(|term| role_name(term).is_some())
        .collect();
    let operations: BTreeSet<_> = terms
        .iter()
        .filter_map(|term| term.name_at(0))
        .map(normal)
        .collect();
    let producers: BTreeSet<_> = terms
        .iter()
        .filter_map(|term| term.clause_at(3))
        .flat_map(origins)
        .filter(|origin| origin.name == "guarded_return")
        .filter_map(|origin| origin.name_at(0))
        .collect();
    let mut problems = Vec::new();
    reader.check(
        contract,
        sites,
        &operations.iter().map(String::as_str).collect(),
        &producers,
        &mut problems,
        records,
    );
    for operation in operations {
        let mut ordinals = operand::Ordinals::new();
        let mut calls = Vec::new();
        for (site, (kind, _)) in sites
            .iter()
            .filter(|(_, (kind, name))| *kind != Kind::Impl && *name == operation)
        {
            match reader.role_call(site, *kind, &operation, &mut ordinals) {
                Ok(call) => calls.push((*kind, call)),
                Err(problem) => problems.push(problem),
            }
        }
        let applicable = terms.iter().copied().filter(|term| {
            term.name_at(0)
                .is_some_and(|name| normal(name) == operation)
        });
        let mut groups = group_roles(reader, &calls, applicable, &foreign, &mut problems);
        let common: Vec<_> = foreign
            .iter()
            .copied()
            .filter(|clause| {
                clause
                    .name_at(0)
                    .is_some_and(|name| normal(name) == operation)
                    && operand::enforces(contract, target, clause)
            })
            .collect();
        for (kind, call) in calls {
            match reader.prove(&call, common.clone()) {
                Ok(proved) => {
                    records.extend(proved);
                    match assign_role(reader, &call, kind, &mut groups, sites, reviewed) {
                        Ok(proved) => records.extend(proved),
                        Err(failure) => problems.extend(failure),
                    }
                }
                Err(failure) => problems.extend(failure.problems),
            }
        }
        for group in groups
            .iter()
            .filter(|group| group.required != group.assigned)
        {
            problems.push(format!(
                "`{operation}` roles {} at {}: assigned {} occurrences, expected {}",
                group_names(group),
                group.location.as_deref().unwrap_or("<unknown>"),
                group.assigned,
                group.required
            ));
        }
    }
    problems
}

fn group_roles<'a>(
    reader: &Reader<'_, '_>,
    calls: &[(Kind, operand::CheckedCall<'_>)],
    terms: impl Iterator<Item = &'a Clause>,
    foreign: &[&'a Clause],
    problems: &mut Vec<String>,
) -> Vec<RoleGroup<'a>> {
    let mut groups = BTreeMap::<_, RoleGroup<'_>>::new();
    let location = calls.first().map(|(_, call)| call.location().to_owned());
    for term in terms {
        let Some(name) = role_name(term) else {
            continue;
        };
        let restrictions: Vec<_> = foreign
            .iter()
            .copied()
            .filter(|clause| {
                clause.name_at(0) == Some(name)
                    && matches!(
                        clause.name.as_str(),
                        "arg" | "pointee" | "operand_type" | "arity"
                    )
            })
            .collect();
        let origin_clauses = term.clause_at(3).map_or_else(Vec::new, origins);
        let Some(Operand::Number(count)) = term.operands.last() else {
            continue;
        };
        let Some((_, first)) = calls.iter().find(|(kind, _)| term.name == kind.verb()) else {
            // The structural count or call-form check already failed.
            continue;
        };
        let signatures: Vec<_> = calls
            .iter()
            .filter(|(kind, _)| term.name == kind.verb())
            .map(|(_, call)| reader.role_signature(call, &restrictions, term))
            .collect();
        let signature = (term.name.as_str(), signatures);
        let group = groups.entry(signature).or_insert_with(|| RoleGroup {
            roles: Vec::new(),
            required: 0,
            assigned: 0,
            location: location.clone(),
        });
        if let Some(total) = group.required.checked_add(*count) {
            group.required = total;
            group.roles.push(Role {
                term,
                name,
                restrictions,
                origins: origin_clauses,
                count: *count,
            });
        } else {
            problems.push(format!(
                "role count overflows for `{term}` at {}",
                first.location()
            ));
        }
    }
    groups.into_values().collect()
}

fn assign_role(
    reader: &Reader<'_, '_>,
    call: &operand::CheckedCall<'_>,
    kind: Kind,
    groups: &mut [RoleGroup<'_>],
    sites: &[(&Observed<'_>, (Kind, String))],
    reviewed: &Reviewed<'_>,
) -> Result<Vec<Record>, Vec<String>> {
    let mut matched = Vec::new();
    let mut undecided = Vec::new();
    let mut rejected = Vec::new();
    for group in groups {
        let Some(role) = group
            .roles
            .first()
            .filter(|role| role.term.name == kind.verb())
        else {
            continue;
        };
        match assess_role(reader, call, role, kind, sites) {
            Ok(proved) => matched.push((group, proved)),
            Err(failure) => {
                let diagnosis = format!("{}: {}", group_names(group), failure.problems.join("; "));
                if failure.excluded {
                    rejected.push(diagnosis);
                } else {
                    undecided.push(diagnosis);
                }
            }
        }
    }
    if undecided.is_empty()
        && let [(group, proved)] = matched.as_mut_slice()
    {
        let mut index = group.assigned;
        group.assigned += 1;
        // Identical signatures share a count. Give their records
        // deterministic terms by consuming the declared quotas.
        let selected = group.roles.iter().enumerate().find(|(_, role)| {
            if index < role.count {
                true
            } else {
                index -= role.count;
                false
            }
        });
        let mut records = Vec::new();
        if let Some((index, role)) = selected {
            if index != 0 {
                *proved = reader
                    .prove(call, role.operands())
                    .map_err(|failure| failure.problems)?;
            }
            records.extend(proved.drain(..).skip(1));
            emit_assignment(call, role, reviewed, &mut records);
        }
        return Ok(records);
    }
    let reason = match matched.as_slice() {
        [] => {
            let reason = if undecided.is_empty() {
                "meets no role"
            } else {
                "role assignment unproved"
            };
            rejected.extend(undecided);
            format!("{reason}: {}", rejected.join("; "))
        }
        [(group, _)] => format!(
            "role uniqueness unproved: {} holds; {}",
            group_names(group),
            undecided.join("; ")
        ),
        _ => {
            let overlap = matched
                .iter()
                .map(|(group, _)| group_predicates(group))
                .collect::<Vec<_>>()
                .join("; ");
            format!("meets multiple distinct roles: {overlap}")
        }
    };
    Err(vec![format!(
        "{} at {}: {reason}",
        call.label,
        call.location()
    )])
}

fn group_predicates(group: &RoleGroup<'_>) -> String {
    let predicates = group
        .roles
        .first()
        .into_iter()
        .flat_map(|role| {
            role.restrictions
                .iter()
                .chain(&role.origins)
                .map(ToString::to_string)
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{} ({predicates})", group_names(group))
}

fn group_names(group: &RoleGroup<'_>) -> String {
    group
        .roles
        .iter()
        .map(|role| role.name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn assess_role(
    reader: &Reader<'_, '_>,
    call: &operand::CheckedCall<'_>,
    role: &Role<'_>,
    kind: Kind,
    sites: &[(&Observed<'_>, (Kind, String))],
) -> Result<Vec<Record>, operand::CallFailures> {
    let arity = role
        .restrictions
        .iter()
        .filter(|clause| clause.name == "arity")
        .find(|clause| {
            clause.number_at(1).and_then(|n| usize::try_from(n).ok()) != Some(call.arity())
        });
    if let Some(clause) = arity {
        return Err(operand::CallFailures {
            excluded: true,
            problems: vec![format!("arity does not meet `{clause}`")],
        });
    }
    let proof = reader.prove(call, role.operands());
    if role.origins.is_empty() || proof.as_ref().is_err_and(|failure| failure.excluded) {
        return proof;
    }
    let source = if kind == Kind::Adopt {
        reader.adoption(call, role.term, &role.origins, sites)
    } else {
        Err(operand::CallFailures {
            excluded: false,
            problems: vec![format!("unsupported origin proof for `{}`", role.term)],
        })
    };
    match source {
        Ok(()) => proof,
        Err(mut origin) => {
            if let Err(operands) = proof {
                origin.problems.extend(operands.problems);
            }
            Err(origin)
        }
    }
}

fn emit_assignment(
    call: &operand::CheckedCall<'_>,
    role: &Role<'_>,
    reviewed: &Reviewed<'_>,
    records: &mut Vec<Record>,
) {
    let mut proof = "operand predicates";
    for origin in &role.origins {
        match origin.name.as_str() {
            "reviewed" => {
                if missing_review(origin, Some(reviewed)) {
                    return;
                }
                proof = "reviewed adopter handoff and current evidence";
            }
            "guarded_return" => {
                proof = "guarded adopter";
                records.push(call.assignment(origin.to_string(), role.term, "guarded producer"));
            }
            _ => return,
        }
    }
    records.push(call.assignment(format!("role({})", role.name), role.term, proof));
}

fn impl_key(trait_path: &str, self_type: &str) -> String {
    format!("{trait_path} for {self_type}")
}

/// A declaration's `arity` applies to every call block of that
/// declaration. Role-specific arity is checked with the role predicates.
fn arity_problems(
    contract: &Contract,
    target: &str,
    identities: &[(&Observed<'_>, (Kind, String))],
) -> Vec<String> {
    let role_terms: BTreeMap<&str, &Clause> = contract
        .on(Column::Counts, target)
        .into_iter()
        .filter_map(|term| match term.name.as_str() {
            "call" | "read" | "adopt" if term.operands.len() >= 3 => {
                term.name_at(1).map(|role| (role, term))
            }
            _ => None,
        })
        .collect();
    let declared = contract.declarations(target);
    let mut found = Vec::new();
    let mut by_declaration: BTreeMap<&str, BTreeSet<u64>> = BTreeMap::new();
    let mut by_role = BTreeMap::<&str, BTreeSet<u64>>::new();
    for clause in contract.on(Column::Foreign, target) {
        if clause.name != "arity" {
            continue;
        }
        let (Some(operation), Some(count)) = (clause.name_at(0), clause.number_at(1)) else {
            found.push(format!("names `{clause}`, which this check cannot read"));
            continue;
        };
        match role_terms.get(operation) {
            Some(_) => {
                by_role.entry(operation).or_default().insert(count);
            }
            None if declared.contains(&operation) => {
                by_declaration.entry(operation).or_default().insert(count);
            }
            None => found.push(format!(
                "names `{clause}` for an operation that is no declaration or call role here"
            )),
        }
    }
    for (role, term) in &role_terms {
        let Some(declaration) = term.name_at(0).filter(|_| term.name == "call") else {
            continue;
        };
        if let Some(counts) = by_role.get(role) {
            for &count in counts {
                if role_terms
                    .iter()
                    .filter(|(_, term)| term.name == "call" && term.name_at(0) == Some(declaration))
                    .all(|(role, _)| {
                        by_role
                            .get(role)
                            .is_some_and(|counts| counts.contains(&count))
                    })
                {
                    by_declaration.entry(declaration).or_default().insert(count);
                }
            }
        }
    }
    for (declaration, counts) in by_declaration {
        let [expected] = counts.iter().copied().collect::<Vec<_>>()[..] else {
            found.push(format!(
                "gives `{declaration}` or its roles more than one arity, which this check cannot \
                 bind to each call"
            ));
            continue;
        };
        for (site, (kind, name)) in identities {
            let SiteKind::Block { arguments, .. } = &site.site.kind else {
                continue;
            };
            if *kind == Kind::Call && name == declaration {
                let length = u64::try_from(arguments.len()).unwrap_or(u64::MAX);
                if length != expected {
                    found.push(format!(
                        "calls `{declaration}` with {length} arguments where the row requires \
                         {expected}"
                    ));
                }
            }
        }
    }
    found
}

/// The named C constants and types the row's clauses use, against the
/// facts its record holds for the ABI check (point 5): each named constant
/// among the constants `check-abi` asserts on every implemented target,
/// each named C type among its structs and aliases, and each qualified
/// name among its qualified constants. Every predicate, type and origin
/// form is read; one this reader does not know fails.
pub(crate) fn fact_problems(
    contract: &Contract,
    target: &str,
    code: &Code,
    modules: &Modules<'_>,
) -> Vec<String> {
    let mut named = Names::default();
    for clause in contract.on(Column::Foreign, target) {
        named.within = clause.to_string();
        match clause.name.as_str() {
            "abi_names" => named.constants(&clause.operands),
            "qualified_abi_name" => match clause.operands.as_slice() {
                [Operand::Name(name), Operand::Name(_)] => {
                    named.constant(name);
                    if !code.qualified.iter().any(|qualified| qualified == name) {
                        named.problems.push(format!(
                            "names `{name}` in `{clause}`, which the record does not qualify for \
                             the ABI check (`qualified`)"
                        ));
                    }
                }
                _ => named
                    .problems
                    .push(format!("names `{clause}`, which this check cannot read")),
            },
            "arg" | "pointee" => match clause.clause_at(2) {
                Some(predicate) => named.predicate(predicate),
                None => named
                    .problems
                    .push(format!("names `{clause}` without a predicate")),
            },
            "operand_type" => named.typed(clause.name_at(2)),
            _ => {}
        }
    }
    for term in contract.on(Column::Counts, target) {
        if !matches!(term.name.as_str(), "read" | "adopt") {
            continue;
        }
        named.within = term.to_string();
        if term.name == "read" {
            match term.operands.get(2) {
                Some(Operand::Name(name)) => named.typed(Some(name)),
                Some(Operand::Clause(kind))
                    if matches!(kind.name.as_str(), "abi_type" | "abi_integer") =>
                {
                    named.c_typed(kind.name_at(0));
                }
                _ => named
                    .problems
                    .push(format!("names `{term}` with a type this check cannot read")),
            }
        }
        match term.clause_at(3) {
            Some(origin) => {
                for origin in origins(origin) {
                    if origin.name == "guarded_return" {
                        match origin.clause_at(1) {
                            Some(predicate) => named.predicate(predicate),
                            None => named
                                .problems
                                .push(format!("names `{origin}` without a predicate")),
                        }
                    }
                }
            }
            None => named
                .problems
                .push(format!("names `{term}` without an origin")),
        }
    }
    let constants: BTreeSet<&str> = code
        .constants
        .iter()
        .map(String::as_str)
        .chain(code.expressions.iter().map(|(name, _)| name.as_str()))
        .collect();
    let types: BTreeSet<&str> = code
        .structs
        .iter()
        .chain(&code.aliases)
        .map(String::as_str)
        .collect();
    let mut found = named.problems;
    found.extend(crate_type_problems(&named.crate_types, modules));
    for (name, within) in named.constants {
        if !constants.contains(name.as_str()) {
            found.push(format!(
                "names the C constant `{name}` in `{within}`, which no ABI assertion of the row \
                 proves here (point 5)"
            ));
        }
    }
    for (name, within) in named.types {
        if !types.contains(name.as_str()) {
            found.push(format!(
                "names the C type `{name}` in `{within}`, which no ABI assertion of the row \
                 proves here (point 5)"
            ));
        }
    }
    found
}

/// Each crate path a clause names as a type (`type`, `size_of`, a read's
/// type), with its clause or term, against what it resolves to: a struct,
/// union or alias at depth zero of a row's own file, never exempt.
fn crate_type_problems(named: &[(String, String)], modules: &Modules<'_>) -> Vec<String> {
    let mut found = Vec::new();
    for (path, within) in named {
        // A crate path a clause names as a type must be a struct, union or
        // alias at depth zero of a row's own file.
        let resolved = modules.resolve(path, std::path::Path::new("src/lib.rs"));
        let why = match &resolved {
            Ok(resolved) => match &resolved.target {
                Target::Item {
                    module,
                    def: Def::Struct(_) | Def::Union | Def::Type,
                    ..
                } if modules.module_class(module) == Some(Class::Row) => continue,
                _ => format!("it resolves to `{}`", resolved.path),
            },
            Err(why) => why.clone(),
        };
        found.push(format!(
            "names the type `{path}` in `{within}`, which is no struct, union or alias of a \
             row's own file here ({why})"
        ));
    }
    found
}

/// Rust's integer types, which a clause may name without a C fact.
pub(crate) const INTEGERS: &[&str] = &[
    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
];

/// The crates a Rust path in a clause may start from without a C fact.
const RUST_ROOTS: &[&str] = &["core::", "std::", "alloc::"];

/// The C constants and types the clauses name, in order, and the forms
/// this reader could not read.
#[derive(Default)]
struct Names {
    /// Each constant named, with the clause or term that names it.
    constants: Vec<(String, String)>,
    /// Each C type named, with the clause or term that names it.
    types: Vec<(String, String)>,
    /// Each crate path named as a type, with the clause or term.
    crate_types: Vec<(String, String)>,
    problems: Vec<String>,
    /// The clause or term being read.
    within: String,
}

impl Names {
    fn predicate(&mut self, predicate: &Clause) {
        match predicate.name.as_str() {
            "eq" | "ne" => self.value(predicate.operands.first()),
            "one_of" => {
                for member in &predicate.operands {
                    self.value(Some(member));
                }
            }
            "bits" => self.constants(&predicate.operands),
            "type" => self.typed(predicate.name_at(0)),
            "fields" => {
                for value in predicate.operands.iter().skip(1).step_by(2) {
                    self.value(Some(value));
                }
            }
            "every_field" => match predicate.clause_at(1) {
                Some(inner) => self.predicate(inner),
                None => self
                    .problems
                    .push(format!("names `{predicate}` without a predicate")),
            },
            // Numbers, a text or nothing: no C fact.
            "at_least" | "at_most" | "length" | "c_string" | "null" | "non_null" => {}
            _ => self.problems.push(format!(
                "names the predicate `{predicate}`, which this check's ABI-fact reader does not \
                 read"
            )),
        }
    }

    fn value(&mut self, value: Option<&Operand>) {
        match value {
            Some(Operand::Clause(clause)) if clause.name == "size_of" => {
                self.typed(clause.name_at(0));
            }
            Some(Operand::Clause(clause)) => self.predicate(clause),
            Some(Operand::Name(name)) => self.constant(name),
            Some(Operand::Number(_)) => {}
            Some(Operand::Text(_)) | None => self
                .problems
                .push("a value this check's ABI-fact reader does not read".to_owned()),
        }
    }

    fn constants(&mut self, operands: &[Operand]) {
        for operand in operands {
            match operand {
                Operand::Name(name) => self.constant(name),
                other => self
                    .problems
                    .push(format!("names `{other:?}`, which is no constant")),
            }
        }
    }

    /// A plain name is a C constant; a path from a Rust crate is a Rust
    /// item; any other path fails, since no ABI fact binds it.
    fn constant(&mut self, name: &str) {
        if !name.contains("::") {
            self.constants.push((name.to_owned(), self.within.clone()));
        } else if !RUST_ROOTS.iter().any(|root| name.starts_with(root)) {
            self.problems.push(format!(
                "names `{name}`, a path no ABI fact of the row can bind"
            ));
        }
    }

    /// A name `abi_type` or `abi_integer` reads: a plain C name only,
    /// never a Rust primitive or a path.
    fn c_typed(&mut self, name: Option<&str>) {
        match name {
            Some(name) if super::resolve::PRIMITIVES.contains(&name) => {
                self.problems.push(format!(
                    "names `{name}` in `{}`, a Rust primitive, where only a C name is read",
                    self.within
                ));
            }
            Some(name) if name.contains("::") => self.problems.push(format!(
                "names `{name}` in `{}`, a path, where only a C name is read",
                self.within
            )),
            Some(name) => self.types.push((name.to_owned(), self.within.clone())),
            None => self
                .problems
                .push("a type this check cannot read".to_owned()),
        }
    }

    fn typed(&mut self, name: Option<&str>) {
        match name {
            Some(name) if INTEGERS.contains(&name) => {}
            Some(name) if !name.contains("::") => {
                self.types.push((name.to_owned(), self.within.clone()));
            }
            Some(name) if RUST_ROOTS.iter().any(|root| name.starts_with(root)) => {}
            Some(name) if name.starts_with("crate::") => {
                self.crate_types
                    .push((name.to_owned(), self.within.clone()));
            }
            Some(name) => self.problems.push(format!(
                "names the type `{name}`, a path no ABI fact of the row can bind"
            )),
            None => self
                .problems
                .push("a type this check cannot read".to_owned()),
        }
    }
}

/// Each `safe_call` of the row on `target` against every file of the crate
/// the target compiles. In a row's own file, every path whose last
/// segment names the item must resolve, and every one that resolves to it
/// must be a direct call (`PATH (`, no turbofish), with the arity the row
/// gives it, if it gives one; the item is called at least once. A shared
/// file is not under the grammar, so its uses cannot be resolved: any
/// occurrence of the item's name in one fails.
pub(crate) fn safe_call_problems(
    contract: &Contract,
    target: &str,
    files: &[Compiled<'_>],
    modules: &Modules<'_>,
    sites: &[Observed<'_>],
    operands: Option<(&Reader<'_, '_>, &mut Vec<Record>)>,
) -> Vec<String> {
    let decls = declared_paths(sites);
    let mut found = Vec::new();
    let mut occurrences = Vec::new();
    for clause in contract.on(Column::Foreign, target) {
        if clause.name != "safe_call" {
            continue;
        }
        let Some(item) = clause.name_at(0) else {
            found.push(format!("names `{clause}`, which this check cannot read"));
            continue;
        };
        let wanted: BTreeSet<String> = if item.contains("::") {
            BTreeSet::from([normal(item)])
        } else {
            decls
                .iter()
                .filter(|(_, name)| name.as_str() == item)
                .map(|(path, _)| path.clone())
                .collect()
        };
        if wanted.is_empty() {
            found.push(format!(
                "has no declaration of `{item}`, which `{clause}` calls"
            ));
            continue;
        }
        let arity = safe_call_arity(contract, target, item);
        let short = item.rsplit("::").next().unwrap_or(item);
        let start = occurrences.len();
        let reader = operands.as_ref().map(|(reader, _)| *reader);
        let unproved = safe_call_restrictions(reader, contract, target, item);
        for file in files {
            if !file.row {
                for &(line, at) in file.scan.words.get(short).into_iter().flatten() {
                    let location = safe_call_location(reader, file.path, line, at);
                    found.push(format!(
                        "names `{short}` at {location}, a shared file, whose uses this check \
                         cannot resolve, so `{clause}` cannot hold there{unproved}"
                    ));
                }
                continue;
            }
            for usage in &file.scan.uses {
                if usage.path.rsplit("::").next() != Some(short) {
                    continue;
                }
                let at = safe_call_location(reader, file.path, usage.line, usage.callee.0);
                match modules.resolve(&usage.path, file.path) {
                    Err(why) => found.push(format!(
                        "names `{}` at {at}, whose path does not resolve ({why}), so `{clause}` \
                         cannot hold for that use",
                        usage.path
                    )),
                    Ok(resolved) if wanted.contains(&resolved.path) => {
                        if !usage.called {
                            found.push(format!(
                                "names `{item}` without calling it directly, at {at}, so \
                                 `{clause}` cannot hold for that use"
                            ));
                            continue;
                        }
                        found.extend(safe_call_arity_problems(item, &at, usage, &arity));
                        occurrences.push(SafeCall {
                            file: file.path,
                            usage,
                            operation: if item.contains("::") {
                                resolved.path
                            } else {
                                item.to_owned()
                            },
                            item,
                        });
                    }
                    Ok(resolved)
                        if resolved.target == Target::External
                            && listed(&resolved.path).is_none() =>
                    {
                        found.push(format!(
                            "names `{}` at {at}, `{}`, which is not on the external-item list, so \
                             `{clause}` cannot hold for that use",
                            usage.path, resolved.path
                        ));
                    }
                    Ok(_) => {}
                }
            }
        }
        if occurrences.len() == start {
            found.push(format!(
                "never calls `{item}`, which `{clause}` requires here"
            ));
        }
    }
    if let Some((reader, records)) = operands {
        reader.check_safe_calls(contract, &occurrences, &mut found, records);
    }
    found
}

fn safe_call_location(
    reader: Option<&Reader<'_, '_>>,
    path: &Path,
    line: usize,
    at: usize,
) -> String {
    reader.and_then(|reader| reader.source(path)).map_or_else(
        || format!("{}:{line}", path.display()),
        |file| file.location(at),
    )
}

fn safe_call_restrictions(
    reader: Option<&Reader<'_, '_>>,
    contract: &Contract,
    target: &str,
    item: &str,
) -> String {
    if reader.is_none() {
        return String::new();
    }
    let restrictions: Vec<_> = contract
        .on(Column::Foreign, target)
        .into_iter()
        .filter(|clause| {
            clause.name_at(0) == Some(item) && operand::enforces(contract, target, clause)
        })
        .map(ToString::to_string)
        .collect();
    if restrictions.is_empty() {
        String::new()
    } else {
        format!("; unproved restrictions: {}", restrictions.join(", "))
    }
}

fn safe_call_arity_problems<'a>(
    item: &'a str,
    at: &'a str,
    usage: &PathUse,
    arity: &'a [u64],
) -> impl Iterator<Item = String> + 'a {
    let passed = usage
        .call
        .as_ref()
        .and_then(|call| u64::try_from(call.arguments.len()).ok());
    arity
        .iter()
        .filter(move |&&expected| passed != Some(expected))
        .map(move |expected| {
            format!(
                "calls `{item}` at {at} with {} arguments where the row requires {expected}",
                passed.map_or_else(|| "unreadable".to_owned(), |count| count.to_string())
            )
        })
}

/// The arities the row gives the safe-call item `item` on `target`: its
/// own (`arity(item, n)`) and its call roles' (`arity(role, n)` with
/// `call(item, role, n)`).
fn safe_call_arity(contract: &Contract, target: &str, item: &str) -> Vec<u64> {
    let roles: Vec<&str> = contract
        .on(Column::Counts, target)
        .into_iter()
        .filter(|term| {
            term.name == "call" && term.operands.len() == 3 && term.name_at(0) == Some(item)
        })
        .filter_map(|term| term.name_at(1))
        .collect();
    contract
        .on(Column::Foreign, target)
        .into_iter()
        .filter(|arity| {
            arity.name == "arity"
                && arity
                    .name_at(0)
                    .is_some_and(|operation| operation == item || roles.contains(&operation))
        })
        .filter_map(|arity| arity.number_at(1))
        .collect()
}

/// Each `callback` of the row on `target`: the site reader refuses every
/// foreign-callable function definition (`scan::UNSAFE_ITEM`), so no
/// callback the row names can yet be found, and an implemented row that
/// names one fails here rather than passing unseen.
pub(crate) fn callback_problems(contract: &Contract, target: &str) -> Vec<String> {
    contract
        .on(Column::Foreign, target)
        .into_iter()
        .filter(|clause| clause.name == "callback")
        .map(|clause| {
            format!(
                "names `{clause}`, which this check cannot establish: the site reader refuses \
                 foreign-callable function definitions"
            )
        })
        .collect()
}

/// Refuse origin kinds outside the admitted source proofs.
/// A guarded descriptor return and the reviewed fdpass handoff are
/// established by the role check.
pub(crate) fn origin_problems(contract: &Contract, target: &str) -> Vec<String> {
    let mut found = Vec::new();
    for term in contract.on(Column::Counts, target) {
        let read = match term.name.as_str() {
            "read" => true,
            "adopt" => false,
            _ => continue,
        };
        let alternatives = term.clause_at(3).map_or_else(Vec::new, origins);
        if alternatives.is_empty() {
            found.push(format!(
                "names `{term}`, whose origin this check cannot read"
            ));
        }
        for origin in alternatives {
            let refused = match origin.name.as_str() {
                "reviewed" => false,
                "guarded_return" => read,
                _ => true,
            };
            if refused {
                found.push(format!(
                    "names the origin `{origin}` of the {} `{term}`, which this check cannot \
                     establish",
                    if read { "read" } else { "adoption" }
                ));
            }
        }
    }
    found
}

/// Why a clause of an implemented row is not yet checked.
pub(crate) const EVIDENCE: &str = "evidence not yet checked";
pub(crate) const SOURCE_RULE: &str = "source rule not yet checked";
pub(crate) const OPERAND: &str = "operand predicate not yet checked (Part B, #348)";

/// The clauses of the row on `target` this check does not yet establish,
/// each with why: listed in `check-os`'s report as gaps, never counted as
/// held. The reviewed adopter's role requires current evidence for its
/// whole group before the checker reports it as established.
// TODO(#343): check the named obligations' evidence records (proof,
// reviewed, consumer_scope) and any remaining automatic source rules.
// TODO(#348): release the received_fd role when its evidence is current.
pub(super) fn unchecked(
    contract: &Contract,
    target: &str,
    reviewed: Option<&Reviewed<'_>>,
) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    for clause in contract.on(Column::Targets, target) {
        if clause.name == "consumer_scope" {
            found.push((clause.to_string(), EVIDENCE));
        }
    }
    let clauses = contract.on(Column::Foreign, target);
    let operands_required = super::source_proof::requires_operands(&clauses);
    for clause in clauses {
        let reason = match clause.name.as_str() {
            "proof" => EVIDENCE,
            "source_proof" if !super::source_proof::enforces(clause) => SOURCE_RULE,
            "arg" | "pointee" | "operand_type"
                if !operands_required && !operand::enforces(contract, target, clause) =>
            {
                OPERAND
            }
            _ => continue,
        };
        found.push((clause.to_string(), reason));
    }
    for term in contract.on(Column::Counts, target) {
        if let Some(role) = role_name(term)
            && term
                .clause_at(3)
                .into_iter()
                .flat_map(origins)
                .any(|origin| missing_review(origin, reviewed))
            && term.name == "adopt"
        {
            found.push((format!("role({role}) in {term}"), OPERAND));
        }
        if term.name != "adopt" && term.name != "read" {
            continue;
        }
        // Evidence is listed separately from the checked source edge.
        for origin in term.clause_at(3).into_iter().flat_map(origins) {
            if origin.name == "reviewed" {
                found.push((format!("{origin} in {term}"), EVIDENCE));
            }
        }
    }
    found
}
