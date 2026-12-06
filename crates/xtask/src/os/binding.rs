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
//! blocks by the resolved path of their operation, and unsafe impls by
//! their resolved trait and self type. A role's count is part of its
//! operation's total here; which block serves which role, and the operand
//! restrictions, are the operand proofs' to establish. `arity` is checked
//! where it fixes every call block of a declaration alike.
//!
//! A path is resolved through the site's own file: a name its file-scope
//! imports bind, a path from a crate root (`core`, `std`, `alloc`,
//! `crate`), the standard prelude's `Send` and `Sync`, or an item of the
//! file's own module. A file with a glob or renaming import resolves no
//! name it does not bind plainly. A path that does not resolve matches no
//! term, so it fails as an operation the row does not allow.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use super::contract::{Clause, Column, Contract, Operand, origins};
use super::inventory::Code;
use super::scan::{Imports, Scan, SiteKind};

#[cfg(test)]
mod tests;

/// One site of a row as the target's code holds it, with its file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Observed<'a> {
    /// The file, relative to the crate.
    pub(crate) file: &'a Path,
    pub(crate) kind: &'a SiteKind,
    pub(crate) imports: &'a Imports,
}

/// The prelude names a site may use without importing them.
const PRELUDE: &[(&str, &str)] = &[
    ("Send", "core::marker::Send"),
    ("Sync", "core::marker::Sync"),
];

/// How the row's code on `target` departs from its clauses.
pub(crate) fn problems(contract: &Contract, target: &str, sites: &[Observed<'_>]) -> Vec<String> {
    let mut found = Vec::new();
    let declared: Vec<&str> = contract.declarations(target);
    let mut held: BTreeSet<&str> = BTreeSet::new();
    for site in sites {
        if let SiteKind::Extern { abi, link, items } = site.kind {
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
    }
    for name in &declared {
        if !held.contains(name) {
            found.push(format!(
                "does not declare `{name}`, which the row requires here"
            ));
        }
    }
    found.extend(count_problems(contract, target, sites, &held));
    found.extend(arity_problems(contract, target, sites, &held));
    found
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
    let clauses = contract.on(Column::Declarations, target);
    let refined = clauses
        .iter()
        .find(|clause| clause.name == "safe" && clause.name_at(0) == Some(name));
    let expected = match refined {
        Some(clause) => clause.name_at(1).map(|abi| (abi, true)),
        None => clauses
            .iter()
            .find_map(|clause| match clause.name.as_str() {
                "items" => clause
                    .name_at(0)
                    .map(|abi| (abi, clause.name_at(1) == Some("safe"))),
                "unsafe_items" => clause.name_at(0).map(|abi| (abi, false)),
                _ => None,
            }),
    };
    let Some((expected_abi, expected_safe)) = expected else {
        return vec![format!(
            "declares `{name}`, which no Declarations clause covers here"
        )];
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

const fn safety(safe: bool) -> &'static str {
    if safe { "safe" } else { "unsafe" }
}

/// An extern block's `#[link]` against the origin the Link cell gives on
/// `target`: the C library and libSystem are linked by default, with no
/// `#[link]`; a raw DLL, a framework and the static shim each by its own
/// name and kind.
fn link_problems(contract: &Contract, target: &str, link: Option<&str>) -> Vec<String> {
    let origins: Vec<&Clause> = contract
        .on(Column::Link, target)
        .into_iter()
        .filter(|clause| clause.name == "items")
        .collect();
    let [origin] = origins.as_slice() else {
        return vec![format!(
            "has an extern block linked as {link:?}, where the row gives no link origin here"
        )];
    };
    let expected: Option<BTreeSet<String>> = match origin.operands.first() {
        Some(Operand::Name(_)) => None,
        Some(Operand::Clause(kind)) => {
            let library = match kind.operands.first() {
                Some(Operand::Text(library)) => library.clone(),
                _ => String::new(),
            };
            let kind = match kind.name.as_str() {
                "raw_dylib" => "raw-dylib",
                "framework" => "framework",
                _ => "static",
            };
            Some(BTreeSet::from([
                format!("name={library}"),
                format!("kind={kind}"),
            ]))
        }
        _ => {
            return vec![format!(
                "has a link origin `{origin}` this check does not read"
            )];
        }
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

/// The kinds of counted site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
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
/// identity, against the sites found: both directions, so a missing, an
/// extra and a miscounted operation each fail.
fn count_problems(
    contract: &Contract,
    target: &str,
    sites: &[Observed<'_>],
    held: &BTreeSet<&str>,
) -> Vec<String> {
    let mut required: BTreeMap<(Kind, String), u64> = BTreeMap::new();
    for term in contract.on(Column::Counts, target) {
        let (kind, key) = match term.name.as_str() {
            "call" => (Kind::Call, term.name_at(0).map(str::to_owned)),
            "read" => (Kind::Read, term.name_at(0).map(normal)),
            "adopt" => (Kind::Adopt, term.name_at(0).map(normal)),
            "write" => (Kind::Write, term.name_at(0).map(normal)),
            "impl" => (
                Kind::Impl,
                term.name_at(0)
                    .zip(term.name_at(1))
                    .map(|(trait_path, self_type)| {
                        impl_key(&normal(trait_path), &normal(self_type))
                    }),
            ),
            _ => continue,
        };
        let count = match term.operands.last() {
            Some(Operand::Number(count)) => *count,
            _ => 0,
        };
        if let Some(key) = key {
            *required.entry((kind, key)).or_default() += count;
        }
    }
    let mut observed: BTreeMap<(Kind, String), u64> = BTreeMap::new();
    let mut found = Vec::new();
    for site in sites {
        let identity = match site.kind {
            SiteKind::Block { operation, .. } => {
                let callee = operation.rsplit("::").next().unwrap_or_default();
                let identity = if held.contains(callee) {
                    Some((Kind::Call, callee.to_owned()))
                } else {
                    let resolved = resolve(operation, site.file, site.imports);
                    [Kind::Write, Kind::Read, Kind::Adopt]
                        .into_iter()
                        .find_map(|kind| {
                            let key = (kind, resolved.clone()?);
                            required.contains_key(&key).then_some(key)
                        })
                };
                identity.or_else(|| {
                    found.push(format!(
                        "holds a block of `{operation}`, which no term of the row allows here \
                         (point 7.1)"
                    ));
                    None
                })
            }
            SiteKind::Impl {
                trait_path,
                self_type,
            } => {
                let resolved = resolve(trait_path, site.file, site.imports)
                    .zip(resolve(self_type, site.file, site.imports))
                    .map(|(trait_path, self_type)| (Kind::Impl, impl_key(&trait_path, &self_type)));
                resolved
                    .filter(|key| required.contains_key(key))
                    .or_else(|| {
                        found.push(format!(
                        "holds an unsafe impl of `{trait_path}` for `{self_type}`, which no term \
                         of the row allows here (point 7.1)"
                    ));
                        None
                    })
            }
            SiteKind::Extern { .. } | SiteKind::StandInFn => None,
        };
        if let Some(key) = identity {
            *observed.entry(key).or_default() += 1;
        }
    }
    for (key, count) in &required {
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
        if !required.contains_key(key) {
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

/// `arity` where it fixes every call block of a declaration alike: on the
/// declaration itself, or on each of its roles with one count. A role
/// arity that differs between roles needs the role of each block, which
/// the operand proofs establish.
fn arity_problems(
    contract: &Contract,
    target: &str,
    sites: &[Observed<'_>],
    held: &BTreeSet<&str>,
) -> Vec<String> {
    let roles = contract.roles();
    let mut by_declaration: BTreeMap<&str, BTreeSet<u64>> = BTreeMap::new();
    let mut with_arity: BTreeMap<&str, usize> = BTreeMap::new();
    let mut whole: BTreeSet<&str> = BTreeSet::new();
    for clause in contract.on(Column::Foreign, target) {
        let (Some(operation), Some(count)) = (
            clause.name_at(0).filter(|_| clause.name == "arity"),
            clause.number_at(1),
        ) else {
            continue;
        };
        let declaration = match roles.get(operation) {
            Some(term) if term.name == "call" => {
                let declaration = term.name_at(0).unwrap_or_default();
                *with_arity.entry(declaration).or_default() += 1;
                declaration
            }
            Some(_) => continue,
            None => {
                whole.insert(operation);
                operation
            }
        };
        by_declaration.entry(declaration).or_default().insert(count);
    }
    let mut found = Vec::new();
    for (declaration, counts) in by_declaration {
        let role_count = roles
            .values()
            .filter(|term| term.name == "call" && term.name_at(0) == Some(declaration))
            .count();
        let every_role = role_count > 0 && with_arity.get(declaration) == Some(&role_count);
        let fixed = whole.contains(declaration) || every_role;
        let Some(expected) = counts.first().filter(|_| fixed && counts.len() == 1) else {
            continue;
        };
        for site in sites {
            let SiteKind::Block {
                operation,
                arguments,
            } = site.kind
            else {
                continue;
            };
            let callee = operation.rsplit("::").next().unwrap_or_default();
            if callee == declaration && held.contains(callee) {
                let length = u64::try_from(arguments.len()).unwrap_or(u64::MAX);
                if length != *expected {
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

/// A path written in a clause, normalized as `resolve` normalizes: `std`
/// re-exports `core`'s items, so the two roots compare alike.
fn normal(path: &str) -> String {
    let path = path.strip_prefix("::").unwrap_or(path);
    match path.strip_prefix("std::") {
        Some(rest) => format!("core::{rest}"),
        None => path.to_owned(),
    }
}

/// The full path a path written in `file` stands for, or `None` if this
/// check cannot tell.
fn resolve(path: &str, file: &Path, imports: &Imports) -> Option<String> {
    let rooted = path.starts_with("::");
    let path = path.strip_prefix("::").unwrap_or(path);
    let (first, rest) = match path.split_once("::") {
        Some((first, rest)) => (first, Some(rest)),
        None => (path, None),
    };
    let base = if rooted || matches!(first, "core" | "std" | "alloc" | "crate") {
        first.to_owned()
    } else if let Some(bound) = imports.names.get(first) {
        bound.clone()?
    } else if let Some((_, prelude)) = PRELUDE.iter().find(|(name, _)| *name == first) {
        (*prelude).to_owned()
    } else if imports.opaque {
        return None;
    } else {
        let module = module_path(file)?;
        if module.is_empty() {
            format!("crate::{first}")
        } else {
            format!("crate::{module}::{first}")
        }
    };
    let full = match rest {
        Some(rest) => format!("{base}::{rest}"),
        None => base,
    };
    Some(normal(&full))
}

/// The module path of a file of the crate: `src/linux_udp6/abi.rs` is
/// `linux_udp6::abi`, `src/lib.rs` the crate root (empty).
fn module_path(file: &Path) -> Option<String> {
    let inside = file.strip_prefix("src").ok()?;
    let mut parts = Vec::new();
    for component in inside.components() {
        let Component::Normal(part) = component else {
            return None;
        };
        parts.push(part.to_str()?.to_owned());
    }
    let last = parts.pop()?;
    let stem = last.strip_suffix(".rs")?;
    if !(parts.is_empty() && stem == "lib") {
        parts.push(stem.to_owned());
    }
    Some(parts.join("::"))
}

/// The named C constants and types a row's restrictions and ABI-name
/// clauses use, against the facts its record holds for the ABI check
/// (point 5): each named constant among the constants `check-abi` asserts
/// on every implemented target, each named C type among its structs and
/// aliases, and each qualified name among its qualified constants.
pub(crate) fn fact_problems(contract: &Contract, target: &str, code: &Code) -> Vec<String> {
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
    let mut found = Vec::new();
    for clause in contract.on(Column::Foreign, target) {
        let mut named = Names::default();
        match clause.name.as_str() {
            "abi_names" => named.constants.extend(names(&clause.operands)),
            "qualified_abi_name" => {
                if let Some(name) = clause.name_at(0) {
                    named.constants.push(name);
                    if !code.qualified.iter().any(|qualified| qualified == name) {
                        found.push(format!(
                            "names `{name}` in `{clause}`, which the record does not qualify for \
                             the ABI check (`qualified`)"
                        ));
                    }
                }
            }
            "arg" | "pointee" => {
                if let Some(predicate) = clause.clause_at(2) {
                    named.predicate(predicate);
                }
            }
            _ => continue,
        }
        for name in named.constants {
            if !constants.contains(name) {
                found.push(format!(
                    "names the C constant `{name}` in `{clause}`, which no ABI assertion of the \
                     row proves here (point 5)"
                ));
            }
        }
        for name in named.types {
            if !types.contains(name) {
                found.push(format!(
                    "names the C type `{name}` in `{clause}`, which no ABI assertion of the row \
                     proves here (point 5)"
                ));
            }
        }
    }
    found
}

/// Rust's primitive types, which a clause may name without a C fact.
const PRIMITIVES: &[&str] = &[
    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
];

/// The C constants and types a predicate names: plain names, not paths
/// (a path is a Rust item, such as `core::ffi::c_int`).
#[derive(Default)]
struct Names<'a> {
    constants: Vec<&'a str>,
    types: Vec<&'a str>,
}

impl<'a> Names<'a> {
    fn predicate(&mut self, predicate: &'a Clause) {
        match predicate.name.as_str() {
            "eq" | "ne" => self.value(predicate.operands.first()),
            "one_of" => {
                for member in &predicate.operands {
                    self.member(member);
                }
            }
            "bits" => self.constants.extend(names(&predicate.operands)),
            "type" => self.typed(predicate.name_at(0)),
            "fields" => {
                for value in predicate.operands.iter().skip(1).step_by(2) {
                    self.member(value);
                }
            }
            "every_field" => {
                if let Some(inner) = predicate.clause_at(1) {
                    self.predicate(inner);
                }
            }
            _ => {}
        }
    }

    fn value(&mut self, value: Option<&'a Operand>) {
        match value {
            Some(Operand::Clause(size)) if size.name == "size_of" => self.typed(size.name_at(0)),
            Some(other) => self.member(other),
            None => {}
        }
    }

    fn member(&mut self, member: &'a Operand) {
        match member {
            Operand::Name(name) if !name.contains("::") => self.constants.push(name),
            Operand::Clause(inner) => self.predicate(inner),
            _ => {}
        }
    }

    fn typed(&mut self, name: Option<&'a str>) {
        if let Some(name) = name.filter(|name| !name.contains("::") && !PRIMITIVES.contains(name)) {
            self.types.push(name);
        }
    }
}

/// The plain names among `operands`.
fn names(operands: &[Operand]) -> impl Iterator<Item = &str> {
    operands.iter().filter_map(|operand| match operand {
        Operand::Name(name) if !name.contains("::") => Some(name.as_str()),
        _ => None,
    })
}

/// Each `safe_call` of the row on `target` against the module's files
/// the target compiles: the item is called there at least once, and
/// named only to be called, so no use escapes as a function value. A
/// declared item is matched by its name, a Rust item by its resolved path.
pub(crate) fn safe_call_problems(
    contract: &Contract,
    target: &str,
    files: &[(&Path, &Scan)],
) -> Vec<String> {
    let mut found = Vec::new();
    for clause in contract.on(Column::Foreign, target) {
        let Some(item) = clause.name_at(0).filter(|_| clause.name == "safe_call") else {
            continue;
        };
        let declared = !item.contains("::");
        let wanted = normal(item);
        let mut calls = 0;
        for (file, scan) in files {
            for usage in &scan.uses {
                let matches = if declared {
                    usage.path.rsplit("::").next() == Some(item)
                } else {
                    resolve(&usage.path, file, &scan.imports).as_deref() == Some(wanted.as_str())
                };
                if !matches {
                    continue;
                }
                if usage.called {
                    calls += 1;
                } else {
                    found.push(format!(
                        "names `{item}` without calling it, at {}:{}, so `{clause}` cannot hold \
                         for that use",
                        file.display(),
                        usage.line
                    ));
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

/// Why a clause of an implemented row is not yet checked.
pub(crate) const EVIDENCE: &str = "evidence not yet checked";
pub(crate) const SOURCE_RULE: &str = "source rule not yet checked";
pub(crate) const OPERAND: &str = "operand predicate not yet checked";
pub(crate) const ROLE: &str = "role assignment not yet checked";
pub(crate) const ORIGIN: &str = "operand origin not yet checked";

/// Whether a role's `arity` is one `arity_problems` checks: every role of
/// its declaration has an `arity`, all with one count.
fn role_arity_fixed(contract: &Contract, target: &str, arity: &Clause) -> bool {
    let roles = contract.roles();
    let Some(declaration) = arity
        .name_at(0)
        .and_then(|role| roles.get(role))
        .and_then(|term| term.name_at(0))
    else {
        return false;
    };
    let role_names: Vec<&str> = roles
        .iter()
        .filter(|(_, term)| term.name == "call" && term.name_at(0) == Some(declaration))
        .map(|(role, _)| *role)
        .collect();
    let arities: Vec<(&str, Option<u64>)> = contract
        .on(Column::Foreign, target)
        .into_iter()
        .filter(|clause| clause.name == "arity")
        .filter_map(|clause| clause.name_at(0).map(|name| (name, clause.number_at(1))))
        .filter(|(name, _)| role_names.contains(name))
        .collect();
    let counts: BTreeSet<Option<u64>> = arities.iter().map(|(_, count)| *count).collect();
    arities.len() == role_names.len() && counts.len() == 1
}

/// The clauses of the row on `target` this check does not yet establish,
/// each with why: listed in `check-os`'s report as gaps, never counted as
/// held.
// TODO(#180): check the named obligations' evidence records (proof,
// reviewed, consumer_scope), the automatic source rules, the operand
// predicates, the role assignment and the operand origins.
pub(crate) fn unchecked(contract: &Contract, target: &str) -> Vec<(String, &'static str)> {
    let roles = contract.roles();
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
            "arg" | "pointee" | "operand_type" => OPERAND,
            "arity"
                if clause
                    .name_at(0)
                    .is_some_and(|name| roles.contains_key(name)) =>
            {
                if role_arity_fixed(contract, target, clause) {
                    continue;
                }
                ROLE
            }
            _ => continue,
        };
        found.push((clause.to_string(), reason));
    }
    for term in contract.on(Column::Counts, target) {
        match term.name.as_str() {
            "call" if term.operands.len() == 3 => found.push((term.to_string(), ROLE)),
            "read" | "adopt" => {
                for origin in term.clause_at(3).into_iter().flat_map(origins) {
                    let reason = if origin.name == "reviewed" {
                        EVIDENCE
                    } else {
                        ORIGIN
                    };
                    found.push((format!("{origin} in {term}"), reason));
                }
            }
            _ => {}
        }
    }
    found
}
