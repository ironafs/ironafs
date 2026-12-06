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
//! their canonical trait and self type (`resolve`). A role's count is part
//! of its operation's total here; which block serves which role, the role
//! arities and the operand restrictions are the operand proofs'.
//!
//! Every clause is either established here or in the operand proofs,
//! refused (`callback_problems`, `origin_problems`, a pending
//! prerequisite, a form this check does not read), or listed as a gap
//! (`unchecked`); a clause of a kind this check does not know fails
//! (`coverage_problems`). A path that does not resolve fails.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::contract::{Clause, Column, Contract, Operand, origins};
use super::inventory::Code;
use super::resolve::{Modules, module_path, normal};
use super::scan::{Imports, Scan, SiteKind};

#[cfg(test)]
mod tests;

/// One site of a row as the target's code holds it, with its file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Observed<'a> {
    /// The file, relative to the crate.
    pub(crate) file: &'a Path,
    /// The line of its `unsafe`.
    pub(crate) line: usize,
    /// The index of its `unsafe` among the file's tokens.
    pub(crate) at: usize,
    pub(crate) kind: &'a SiteKind,
    pub(crate) imports: &'a Imports,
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
    let mut found = coverage_problems(contract, target);
    let declared: Vec<&str> = contract.declarations(target);
    let mut held: BTreeSet<&str> = BTreeSet::new();
    for site in sites {
        let SiteKind::Extern { abi, link, items } = site.kind else {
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
        let SiteKind::Extern { items, .. } = site.kind else {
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
            (Some(key), Some(count)) => *required.entry(key).or_default() += count,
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
    match site.kind {
        SiteKind::Block { operation, .. } => {
            let Some(canonical) = modules.canonical(operation, site.file, site.imports) else {
                return Err(format!(
                    "holds a block of `{operation}`, whose path this check cannot resolve (an \
                     unreadable, renaming, glob or scoped import)"
                ));
            };
            if let Some(name) = decls.get(&canonical) {
                return Ok(Some((Kind::Call, name.clone())));
            }
            [Kind::Write, Kind::Read, Kind::Adopt]
                .into_iter()
                .map(|kind| (kind, canonical.clone()))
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
            let key = modules
                .canonical(trait_path, site.file, site.imports)
                .zip(modules.canonical(self_type, site.file, site.imports))
                .map(|(trait_path, self_type)| (Kind::Impl, impl_key(&trait_path, &self_type)));
            key.filter(|key| required.contains_key(key)).map(Some).ok_or_else(|| {
                format!(
                    "holds an unsafe impl of `{trait_path}` for `{self_type}`, which no term of \
                     the row allows here (point 7.1)"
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

fn impl_key(trait_path: &str, self_type: &str) -> String {
    format!("{trait_path} for {self_type}")
}

/// `arity` on a declaration, or on every call role of one alike: every
/// call block of that declaration has that many arguments. An `arity` on
/// some call roles of a declaration only, roles of differing arities, an
/// `arity` on a read, adoption or write role, or on anything else fails.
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
    // The call roles of each declaration given an arity.
    let mut roles_with_arity: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for clause in contract.on(Column::Foreign, target) {
        if clause.name != "arity" {
            continue;
        }
        let (Some(operation), Some(count)) = (clause.name_at(0), clause.number_at(1)) else {
            found.push(format!("names `{clause}`, which this check cannot read"));
            continue;
        };
        match role_terms.get(operation) {
            Some(term) if term.name == "call" => {
                let Some(declaration) = term.name_at(0) else {
                    found.push(format!("names `{clause}` for a role of no declaration"));
                    continue;
                };
                roles_with_arity
                    .entry(declaration)
                    .or_default()
                    .insert(operation);
                by_declaration.entry(declaration).or_default().insert(count);
            }
            Some(term) => found.push(format!(
                "names `{clause}` for the role of `{term}`, which is no call"
            )),
            None if declared.contains(&operation) => {
                by_declaration.entry(operation).or_default().insert(count);
            }
            None => found.push(format!(
                "names `{clause}` for an operation that is no declaration or call role here"
            )),
        }
    }
    // A role's arity binds every call of its declaration only when every
    // call role of that declaration has the same one; roles of differing
    // arities would need each call's role, which this check does not prove.
    for (declaration, with_arity) in &roles_with_arity {
        let all: BTreeSet<&str> = role_terms
            .iter()
            .filter(|(_, term)| term.name == "call" && term.name_at(0) == Some(declaration))
            .map(|(role, _)| *role)
            .collect();
        if all != *with_arity {
            found.push(format!(
                "gives an arity to some call roles of `{declaration}` but not all, which this \
                 check cannot bind to each call"
            ));
            by_declaration.remove(declaration);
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
            let SiteKind::Block { arguments, .. } = site.kind else {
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
pub(crate) fn fact_problems(contract: &Contract, target: &str, code: &Code) -> Vec<String> {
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
                    named.typed(kind.name_at(0));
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

/// Rust's primitive types, which a clause may name without a C fact.
const PRIMITIVES: &[&str] = &[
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

    fn typed(&mut self, name: Option<&str>) {
        match name {
            Some(name) if PRIMITIVES.contains(&name) => {}
            Some(name) if !name.contains("::") => {
                self.types.push((name.to_owned(), self.within.clone()));
            }
            Some(name) if RUST_ROOTS.iter().any(|root| name.starts_with(root)) => {}
            Some(name) if name.starts_with("crate::") => {}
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
/// the target compiles: the item is called at least once, and every use of
/// its name is a call of it or of another item, by canonical path. A use
/// that does not resolve, and a renaming import of the name, fail.
pub(crate) fn safe_call_problems(
    contract: &Contract,
    target: &str,
    files: &[(&Path, &Scan)],
    modules: &Modules<'_>,
    sites: &[Observed<'_>],
) -> Vec<String> {
    let decls = declared_paths(sites);
    let mut found = Vec::new();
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
        let short = item.rsplit("::").next().unwrap_or(item);
        let mut calls = 0;
        for (file, scan) in files {
            if scan.imports.renamed.iter().any(|name| name == short) {
                found.push(format!(
                    "renames `{short}` in {}, so `{clause}` cannot read its uses there",
                    file.display()
                ));
            }
            for usage in &scan.uses {
                if usage.path.rsplit("::").next() != Some(short) {
                    continue;
                }
                let at = format!("{}:{}", file.display(), usage.line);
                match modules.canonical(&usage.path, file, &scan.imports) {
                    None => found.push(format!(
                        "names `{}` at {at}, which this check cannot resolve, so `{clause}` \
                         cannot hold for that use",
                        usage.path
                    )),
                    Some(canonical) if wanted.contains(&canonical) => {
                        if usage.called {
                            calls += 1;
                        } else {
                            found.push(format!(
                                "names `{item}` without calling it, at {at}, so `{clause}` cannot \
                                 hold for that use"
                            ));
                        }
                    }
                    Some(_) => {}
                }
            }
        }
        if calls == 0 {
            found.push(format!(
                "never calls `{item}`, which `{clause}` requires here"
            ));
        }
    }
    found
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

/// The read and adoption origins this check cannot establish on an
/// implemented row: every origin of a read (reads are not assigned to their
/// roles, so a role's origin cannot be bound to its site), and an
/// adoption's `successful_out`, `from_read`, `from_return` and
/// `callback_param`. Each fails rather than passing unseen, as does an
/// origin operand this check cannot read; `reviewed` is evidence
/// (`unchecked`) and an adoption's `guarded_return` the operand proofs'.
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

/// The clauses of the row on `target` this check does not yet establish,
/// each with why: listed in `check-os`'s report as gaps, never counted as
/// held. The operand restrictions, the roles and an adoption's
/// `guarded_return` are the operand proofs' (`operand`); the other origins
/// are refused (`origin_problems`).
// TODO(#343): check the named obligations' evidence records (proof,
// reviewed, consumer_scope) and the automatic source rules.
pub(crate) fn unchecked(contract: &Contract, target: &str) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    for clause in contract.on(Column::Targets, target) {
        if clause.name == "consumer_scope" {
            found.push((clause.to_string(), EVIDENCE));
        }
    }
    for clause in contract.on(Column::Foreign, target) {
        let reason = match clause.name.as_str() {
            "proof" => EVIDENCE,
            "source_proof" => SOURCE_RULE,
            _ => continue,
        };
        found.push((clause.to_string(), reason));
    }
    for term in contract.on(Column::Counts, target) {
        if !matches!(term.name.as_str(), "read" | "adopt") {
            continue;
        }
        // The other origins are proved (`operand`) or refused
        // (`origin_problems`), never listed.
        for origin in term.clause_at(3).into_iter().flat_map(origins) {
            if origin.name == "reviewed" {
                found.push((format!("{origin} in {term}"), EVIDENCE));
            }
        }
    }
    found
}
