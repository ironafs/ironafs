// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operand proofs from the complete source spans of resolved calls.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use super::CrateFile;
use super::binding::{Kind, Observed, SafeCall};
use super::contract::{Clause, Column, Contract, Operand};
use super::grammar::{self, Def, Item, Shape, Span};
use super::inventory::Code;
use super::resolve::{self, Class, Listed, Modules, Resolved, Target};
use super::scan::{CallSpan, plain_path};
use crate::abi::{self, CType, DataModel};
use crate::rust_source::{Token, TokenKind, closing, ident, integer_literal, punct, punct_pair};

pub(crate) mod adoption;
pub(crate) mod array_output;

#[cfg(test)]
mod tests;

pub(crate) const CALL_FORM: &str = "call is outside the admitted outer statement forms";
pub(crate) const OPERAND_FORM: &str = "operand is outside the admitted atom forms";
pub(crate) const TYPE_WITNESS: &str = "no admitted type witness";
pub(crate) const POINTEE_PROVENANCE: &str = "no admitted pointee provenance";
pub(crate) const OBJECT_FORM: &str = "object is outside the admitted initializer forms";
pub(crate) const VALUE_PROOF: &str = "no admitted value proof";
pub(crate) const LOCAL_DECLARATION: &str = "proof local is mutable or uninitialized";
pub(crate) const LOCAL_REBOUND: &str = "proof local is rebound";
pub(crate) const LOCAL_USE: &str = "proof local has an unadmitted use";
pub(crate) const REFUSAL_WINDOW: &str = "statement after refusal is outside the admitted forms";
pub(crate) const EMPTY_BOUND: &str = "refusals leave no representable operand value";
pub(crate) const SELECTOR: &str = "operand selector is empty, out of range or overflows";
pub(crate) const ABI_IDENTITY: &str = "no unique applicable ABI declaration";
pub(crate) const PREDICATE: &str = "proved operand does not meet the clause";

const PARTIAL_PREDICATE: &str = "operand values overlap the clause without proving it";

const VOLATILE: &str = "core::ptr::write_volatile";
const MAX_DECLARATIONS: usize = 16;

/// Which restrictions belong to this reader. Use the same selection for
/// checking a clause and for deciding whether to report a gap.
pub(crate) fn enforces(contract: &Contract, target: &str, clause: &Clause) -> bool {
    let Some(operation) = clause.name_at(0) else {
        return false;
    };
    if !matches!(clause.name.as_str(), "arg" | "operand_type" | "pointee") {
        return false;
    }
    !clause
        .clause_at(2)
        .is_some_and(|predicate| matches!(predicate.name.as_str(), "null" | "non_null"))
        || contract
            .on(Column::Foreign, target)
            .into_iter()
            .any(|term| term.name == "safe_call" && term.name_at(0) == Some(operation))
        || contract
            .on(Column::Counts, target)
            .into_iter()
            .any(|term| super::binding::role_name(term) == Some(operation))
}

/// A proved operation or selected operand clause on one target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) row: String,
    pub(crate) target: String,
    pub(crate) function: String,
    pub(crate) operation: String,
    pub(crate) ordinal: usize,
    pub(crate) subject: Option<usize>,
    subject_name: Option<String>,
    pub(crate) clause: Option<String>,
    pub(crate) proof: &'static str,
    pub(crate) location: String,
}

impl Record {
    pub(crate) fn key(&self) -> String {
        let subject = self.subject_name.clone().unwrap_or_else(|| {
            self.subject
                .map_or_else(|| "-".to_owned(), |index| index.to_string())
        });
        format!(
            "{}|{}|{}|{}|{}|{}|{}",
            self.row,
            self.target,
            self.function,
            self.operation,
            self.ordinal,
            subject,
            self.clause.as_deref().unwrap_or("-")
        )
    }
}

impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}|{}|{}", self.key(), self.proof, self.location)
    }
}

/// Target-selected source and the row's contract with the ABI check.
pub(crate) struct Reader<'a, 'm> {
    row: &'a str,
    target: &'a str,
    code: &'a Code,
    files: &'a [&'a CrateFile],
    pub(super) modules: &'a Modules<'m>,
    constants: RefCell<BTreeMap<(String, usize), Constant>>,
    declarations: OnceCell<Result<abi::Declarations, &'static str>>,
}

type Constant = (Type, Result<i128, &'static str>);

pub(super) type Ordinals = BTreeMap<(String, String), usize>;

pub(super) struct CheckedCall<'a> {
    call: Call<'a>,
    operation: String,
    pub(super) label: String,
    record: Record,
}

impl CheckedCall<'_> {
    pub(super) fn arity(&self) -> usize {
        self.call.span.arguments.len()
    }

    pub(super) fn location(&self) -> &str {
        &self.record.location
    }

    pub(super) fn assignment(&self, subject: String, term: &Clause, proof: &'static str) -> Record {
        Record {
            subject_name: Some(subject),
            clause: Some(term.to_string()),
            proof,
            ..self.record.clone()
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct CallFailures {
    pub(super) excluded: bool,
    pub(super) problems: Vec<String>,
}

#[derive(Clone, Copy)]
struct Occurrence<'a, 'n> {
    file: &'a Path,
    at: usize,
    span: Option<&'a CallSpan>,
    operation: &'n str,
    subject: &'n str,
    verb: &'static str,
}

impl<'a, 'm> Reader<'a, 'm> {
    pub(crate) fn new(
        row: &'a str,
        target: &'a str,
        code: &'a Code,
        files: &'a [&'a CrateFile],
        modules: &'a Modules<'m>,
    ) -> Self {
        Self {
            row,
            target,
            code,
            files,
            modules,
            constants: RefCell::default(),
            declarations: OnceCell::new(),
        }
    }
}

impl Reader<'_, '_> {
    pub(crate) fn check(
        &self,
        contract: &Contract,
        identities: &[(&Observed<'_>, (Kind, String))],
        role_operations: &BTreeSet<&str>,
        producers: &BTreeSet<&str>,
        problems: &mut Vec<String>,
        records: &mut Vec<Record>,
    ) {
        let foreign = contract.on(Column::Foreign, self.target);
        let clauses: Vec<_> = foreign
            .iter()
            .copied()
            .filter(|clause| enforces(contract, self.target, clause))
            .filter(|clause| {
                !foreign
                    .iter()
                    .any(|term| term.name == "safe_call" && term.name_at(0) == clause.name_at(0))
                    && !contract
                        .on(Column::Counts, self.target)
                        .into_iter()
                        .any(|term| {
                            super::binding::role_name(term)
                                .is_some_and(|role| clause.name_at(0) == Some(role))
                        })
            })
            .collect();
        let seen: BTreeSet<_> = identities
            .iter()
            .map(|(_, (_, operation))| operation.as_str())
            .collect();
        for clause in &clauses {
            if clause
                .name_at(0)
                .is_some_and(|name| !seen.contains(resolve::normal(name).as_str()))
            {
                problems.push(format!(
                    "has no resolved occurrence for operand clause `{clause}`"
                ));
            }
        }
        let calls = identities.iter().filter_map(|(site, (kind, operation))| {
            (!role_operations.contains(operation.as_str())).then_some(Occurrence {
                file: site.file,
                at: site.site.at,
                span: site.site.call.as_ref(),
                operation,
                subject: operation,
                verb: kind.verb(),
            })
        });
        self.check_calls(calls, &clauses, producers, problems, records);
    }

    pub(crate) fn check_safe_calls(
        &self,
        contract: &Contract,
        calls: &[SafeCall<'_>],
        problems: &mut Vec<String>,
        records: &mut Vec<Record>,
    ) {
        let clauses: Vec<_> = contract
            .on(Column::Foreign, self.target)
            .into_iter()
            .filter(|clause| enforces(contract, self.target, clause))
            .collect();
        let calls = calls.iter().map(|call| Occurrence {
            file: call.file,
            at: call.usage.callee.0,
            span: call.usage.call.as_ref(),
            operation: &call.operation,
            subject: call.item,
            verb: "safe_call",
        });
        self.check_calls(calls, &clauses, &BTreeSet::new(), problems, records);
    }

    fn check_calls<'a, 'n>(
        &self,
        calls: impl Iterator<Item = Occurrence<'a, 'n>>,
        clauses: &[&Clause],
        producers: &BTreeSet<&str>,
        problems: &mut Vec<String>,
        records: &mut Vec<Record>,
    ) {
        let mut ordinals = BTreeMap::new();
        for occurrence in calls {
            let direct = occurrence.verb == "safe_call";
            let subject = resolve::normal(occurrence.subject);
            let applicable: Vec<_> = clauses
                .iter()
                .copied()
                .filter(|clause| {
                    clause
                        .name_at(0)
                        .is_some_and(|name| resolve::normal(name) == subject)
                })
                .collect();
            if applicable.is_empty() && !direct && !producers.contains(occurrence.operation) {
                continue;
            }
            match self.checked_call(occurrence, &mut ordinals) {
                Ok(call) => match self.prove(&call, applicable) {
                    Ok(proved) => records.extend(proved),
                    Err(failures) => problems.extend(failures.problems),
                },
                Err(problem) => problems.push(problem),
            }
        }
    }

    pub(super) fn role_call<'a>(
        &'a self,
        site: &Observed<'a>,
        kind: Kind,
        operation: &str,
        ordinals: &mut Ordinals,
    ) -> Result<CheckedCall<'a>, String> {
        self.checked_call(
            Occurrence {
                file: site.file,
                at: site.site.at,
                span: site.site.call.as_ref(),
                operation,
                subject: operation,
                verb: kind.verb(),
            },
            ordinals,
        )
    }

    fn checked_call<'a>(
        &'a self,
        occurrence: Occurrence<'a, '_>,
        ordinals: &mut Ordinals,
    ) -> Result<CheckedCall<'a>, String> {
        let Occurrence {
            file,
            at,
            span,
            operation,
            verb,
            ..
        } = occurrence;
        let file = self
            .source(file)
            .ok_or_else(|| format!("cannot find the source file of `{operation}`"))?;
        let function = enclosing(file, at);
        let name = function
            .and_then(|item| item.name.as_deref())
            .unwrap_or("<unknown>");
        let module = resolve::module_path(&file.path).unwrap_or_default();
        let qualified = if module.is_empty() {
            name.to_owned()
        } else {
            format!("{module}::{name}")
        };
        let operation_label = format!("{verb} {operation}");
        let ordinal = ordinals
            .entry((qualified.clone(), operation_label.clone()))
            .or_default();
        *ordinal += 1;
        let label = format!("{qualified}, {operation_label} occurrence {ordinal}");
        let call = function
            .zip(span)
            .and_then(|(function, span)| {
                if verb == "safe_call" {
                    Call::read_safe(file, function, span)
                } else {
                    Call::read(file, function, at, span)
                }
            })
            .ok_or_else(|| format!("{label} at {}: {CALL_FORM}", file.location(at)))?;
        let location = file.location(call.span.callee.0);
        Ok(CheckedCall {
            call,
            operation: operation.to_owned(),
            label,
            record: Record {
                row: self.row.to_owned(),
                target: self.target.to_owned(),
                function: qualified,
                operation: operation_label,
                ordinal: *ordinal,
                subject: None,
                subject_name: None,
                clause: None,
                proof: "closed call",
                location,
            },
        })
    }

    pub(super) fn prove(
        &self,
        site: &CheckedCall<'_>,
        clauses: Vec<&Clause>,
    ) -> Result<Vec<Record>, CallFailures> {
        self.prove_call(
            &site.call,
            clauses,
            &site.label,
            &site.operation,
            |subject, clause, proof, at| Record {
                subject,
                clause,
                proof,
                location: site.call.file.location(at),
                ..site.record.clone()
            },
        )
    }

    pub(super) fn role_signature(
        &self,
        call: &CheckedCall<'_>,
        restrictions: &[&Clause],
        term: &Clause,
    ) -> BTreeSet<String> {
        let file = call.call.file;
        let mut signature: BTreeSet<_> = restrictions
            .iter()
            .map(|clause| {
                let parts = clause
                    .operands
                    .iter()
                    .skip(1)
                    .map(|operand| self.signature_operand(file, operand))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{}({parts})", clause.name)
            })
            .collect();
        if let Some(owner) = term.name_at(2) {
            signature.insert(format!("owner({})", self.signature_name(file, owner)));
        } else if let Some(owner) = term.clause_at(2) {
            signature.insert(self.signature_clause(file, owner));
        }
        if let Some(origin) = term.clause_at(3) {
            signature.insert(self.signature_clause(file, origin));
        }
        signature
    }

    fn signature_operand(&self, file: &CrateFile, operand: &Operand) -> String {
        match operand {
            Operand::Name(name) => self.signature_name(file, name),
            Operand::Clause(clause) => self.signature_clause(file, clause),
            Operand::Number(number) => number.to_string(),
            Operand::Text(text) => format!("{text:?}"),
        }
    }

    fn signature_name(&self, file: &CrateFile, name: &str) -> String {
        // Keep the identity of constants and variants, and canonicalize
        // aliases to the same type endpoint as the predicate reader.
        if let Some(ty) = self.expected_type(file, name) {
            format!("{ty:?}")
        } else {
            let item = self
                .abi_item(name, &grammar::Kind::Const)
                .or_else(|| self.modules.resolve(name, &file.path).ok());
            item.map_or_else(|| resolve::normal(name), |item| item.path)
        }
    }

    fn signature_clause(&self, file: &CrateFile, clause: &Clause) -> String {
        let canonical = |operand: &Operand| self.signature_operand(file, operand);
        let literal_name = |operand: &Operand| match operand {
            Operand::Name(name) => name.clone(),
            _ => canonical(operand),
        };
        let mut parts: Vec<_> = if clause.name == "fields" {
            clause
                .operands
                .chunks(2)
                .filter_map(|pair| {
                    let [field, expected] = pair else { return None };
                    Some(format!("{}, {}", literal_name(field), canonical(expected)))
                })
                .collect()
        } else {
            clause
                .operands
                .iter()
                .enumerate()
                .map(|(index, operand)| {
                    if index == 0
                        && matches!(
                            clause.name.as_str(),
                            "reviewed" | "every_field" | "guarded_return"
                        )
                    {
                        literal_name(operand)
                    } else {
                        canonical(operand)
                    }
                })
                .collect()
        };
        if matches!(
            clause.name.as_str(),
            "one_of" | "bits" | "fields" | "all_origins"
        ) {
            parts.sort_unstable();
            parts.dedup();
        }
        format!("{}({})", clause.name, parts.join(", "))
    }

    pub(super) fn path_is(&self, file: &CrateFile, path: &str, wanted: &str) -> bool {
        self.modules
            .resolve(path, &file.path)
            .is_ok_and(|found| found.path == wanted)
    }

    /// Close a private helper's uses on the compiler-selected program.
    pub(super) fn helper_uses(
        &self,
        defining: &CrateFile,
        callers: &BTreeSet<usize>,
        helper: &Resolved,
        extra: &'static str,
        indirect: &'static str,
    ) -> Result<(), (&CrateFile, Fault)> {
        let name = helper.path.rsplit("::").next().unwrap_or(&helper.path);
        for &file in self.files {
            let shared = self.modules.class_of(&file.path) != Some(Class::Row);
            for import in &file.scan.facts.imports {
                if import.name == name
                    && import.in_effect(self.target)
                    && !self
                        .modules
                        .resolve(&import.name, &file.path)
                        .is_ok_and(|found| found != *helper)
                {
                    return Err((file, Fault::at(import.at, indirect)));
                }
            }
            if shared {
                let occurrences = file.scan.words.get(name).map_or(&[][..], Vec::as_slice);
                for import in crate::rust_source::use_items(&file.tokens) {
                    let (start, end) = import.tree;
                    let candidate = occurrences
                        .iter()
                        .map(|&(_, at)| at)
                        .find(|at| (start..end).contains(at));
                    let names_helper = import.paths.iter().any(|path| {
                        let Some((last, prefix)) = path.split_last() else { return false };
                        if last == name {
                            return !self.modules.resolve(&path.join("::"), &file.path)
                                .is_ok_and(|found| found != *helper);
                        }
                        if last == "*" {
                            let module_path = self.modules.resolve(&prefix.join("::"), &file.path);
                            return matches!(module_path, Ok(Resolved { target: Target::Module(module), .. })
                                if matches!(&helper.target, Target::Item { module: owner, .. } if module == *owner));
                        }
                        false
                    });
                    if names_helper || candidate.is_some() && (import.depth != 0 || !import.plain) {
                        return Err((file, Fault::at(candidate.unwrap_or(start), indirect)));
                    }
                }
            }
            for usage in &file.scan.uses {
                let at = usage.callee.0;
                if usage.path.rsplit("::").next() != Some(name)
                    || (file.path == defining.path && callers.contains(&at))
                    || (usage.path == name && file.grammar.binding_spans.contains(&at))
                    || (usage.path == name && plain_binding(file, at, name))
                {
                    continue;
                }
                match self.modules.resolve(&usage.path, &file.path) {
                    Ok(found) if found != *helper => {}
                    Ok(_) if usage.called => return Err((file, Fault::at(at, extra))),
                    _ => return Err((file, Fault::at(at, indirect))),
                }
            }
        }
        Ok(())
    }

    pub(crate) fn source(&self, path: &Path) -> Option<&CrateFile> {
        self.files.iter().copied().find(|file| file.path == path)
    }

    fn prove_call(
        &self,
        call: &Call<'_>,
        applicable: Vec<&Clause>,
        full_label: &str,
        operation: &str,
        record: impl Fn(Option<usize>, Option<String>, &'static str, usize) -> Record,
    ) -> Result<Vec<Record>, CallFailures> {
        let file = call.file;
        let mut selected = BTreeMap::<usize, Vec<&Clause>>::new();
        let mut failure = CallFailures::default();
        let mut records = Vec::new();
        for clause in applicable {
            if let Some(indices) = indices(clause.operands.get(1), call.span.arguments.len()) {
                for index in indices {
                    selected.entry(index).or_default().push(clause);
                }
            } else {
                failure.problems.push(format!(
                    "{full_label}, `{clause}` at {}: {SELECTOR}",
                    file.location(call.span.callee.0)
                ));
            }
        }
        let mut byte_pointer = false;
        let mut outputs = BTreeMap::new();
        for (index, &span) in call.span.arguments.iter().enumerate() {
            let clauses = selected.get(&index).map_or(&[][..], Vec::as_slice);
            let fail =
                |clause, fault: &Fault| fault.operand_problem(file, full_label, index, clause);
            let fact = match self.array_operand(call, span, &mut outputs) {
                Some(Ok(fact)) => Ok(fact),
                Some(Err((source, fault))) => {
                    failure.problems.push(fault.operand_problem(
                        source,
                        full_label,
                        index,
                        clauses.first().copied(),
                    ));
                    return Err(failure);
                }
                None => self.atom(
                    call,
                    span,
                    operation == VOLATILE && index == 1 && byte_pointer,
                ),
            };
            if index == 0 {
                byte_pointer = fact.as_ref().is_ok_and(|fact| {
                    matches!(&fact.ty, Type::Pointer { mutable: true, to }
                        if matches!(to.as_ref(), Type::Named(name) if name == "u8"))
                });
            }
            let fact = match fact {
                Ok(fact) => fact,
                Err(fault) => {
                    failure
                        .problems
                        .push(fail(clauses.first().copied(), &fault));
                    continue;
                }
            };
            let pointee = clauses
                .iter()
                .find(|clause| clause.name == "pointee")
                .and_then(|clause| match self.pointee(call, span.0, &fact.ty) {
                    Ok(pointee) => Some(pointee),
                    Err(fault) => {
                        failure.problems.push(fail(Some(clause), &fault));
                        None
                    }
                });
            for clause in clauses {
                let (result, proof) = if clause.name == "pointee" {
                    let Some(pointee) = &pointee else { continue };
                    let result = clause
                        .clause_at(2)
                        .ok_or_else(|| Fault::at(span.0, VALUE_PROOF))
                        .and_then(|predicate| self.meets_pointee(call, span.0, predicate, pointee));
                    (result, pointee.proof())
                } else {
                    (
                        self.meets(file, clause, &fact)
                            .map_err(|reason| Fault::at(span.0, reason)),
                        fact.proof,
                    )
                };
                match result {
                    Ok(()) => {
                        records.push(record(Some(index), Some(clause.to_string()), proof, span.0));
                    }
                    Err(fault) => {
                        failure.excluded |= fault.reason == PREDICATE;
                        failure.problems.push(fail(Some(clause), &fault));
                    }
                }
            }
        }
        if !failure.problems.is_empty() {
            return Err(failure);
        }
        records.insert(0, record(None, None, "closed call", call.span.callee.0));
        Ok(records)
    }

    fn file_in(&self, module: &str) -> Option<&CrateFile> {
        self.files
            .iter()
            .copied()
            .find(|file| resolve::module_path(&file.path).as_deref() == Some(module))
    }

    pub(super) fn declaration(&self, resolved: &Resolved) -> Option<(&CrateFile, &Item)> {
        let Target::Item { module, name, .. } = &resolved.target else {
            return None;
        };
        let file = self.file_in(module)?;
        let item = file
            .scan
            .facts
            .parsed
            .items
            .iter()
            .find(|item| item.name.as_ref() == Some(name))?;
        Some((file, item))
    }

    fn abi_files(&self) -> impl Iterator<Item = &CrateFile> {
        self.files
            .iter()
            .copied()
            .filter(|file| super::in_module_directory(&file.path, &self.code.module))
    }

    /// Resolve a C name through the declarations that check-abi selects.
    fn abi_item(&self, name: &str, kind: &grammar::Kind) -> Option<Resolved> {
        let mut files = self
            .abi_files()
            .filter(|file| file.scan.facts.defined.contains_key(name));
        let file = files.next()?;
        if files.next().is_some() {
            return None;
        }
        let resolved = self.modules.resolve(name, &file.path).ok()?;
        let (defined, item) = self.declaration(&resolved)?;
        (defined.path == file.path && &item.kind == kind).then_some(resolved)
    }

    pub(super) fn read_type(&self, file: &CrateFile, span: Span, depth: usize) -> Option<Type> {
        if depth >= MAX_DECLARATIONS {
            return None;
        }
        let (start, end) = span;
        match punct(file.tokens.get(start)) {
            Some('*') => {
                let mutable = match word(&file.tokens, start + 1)? {
                    "mut" => true,
                    "const" => false,
                    _ => return None,
                };
                let to = self.read_type(file, (start + 2, end), depth + 1)?;
                if matches!(to, Type::Reference { .. })
                    || matches!(&to, Type::Named(name) if name == "core::ffi::CStr")
                {
                    return None;
                }
                return Some(Type::Pointer {
                    mutable,
                    to: Box::new(to),
                });
            }
            Some('&') => {
                let mutable = word(&file.tokens, start + 1) == Some("mut");
                let to =
                    self.read_type(file, (start + 1 + usize::from(mutable), end), depth + 1)?;
                return Some(Type::Reference {
                    mutable,
                    to: Box::new(to),
                });
            }
            _ => {}
        }
        let path = path_at(&file.tokens, span)?;
        self.named_type(file, &path, depth)
    }

    fn named_type(&self, file: &CrateFile, path: &str, depth: usize) -> Option<Type> {
        let resolved = self.modules.resolve(path, &file.path).ok()?;
        self.resolved_type(resolved, depth)
    }

    fn resolved_type(&self, resolved: Resolved, depth: usize) -> Option<Type> {
        match &resolved.target {
            Target::Item { def: Def::Type, .. } => {
                let (file, item) = self.declaration(&resolved)?;
                if item.generics.is_some() || !unconditional(file, &item.attrs) {
                    return None;
                }
                let start = item.keyword + 2;
                (punct(file.tokens.get(start)) == Some('=')).then_some(())?;
                self.read_type(file, (start + 1, item.end - 1), depth + 1)
            }
            Target::Item {
                def: Def::Enum(_), ..
            } if self.unit_enum(&resolved).is_some() => Some(Type::Enum(resolved.path)),
            Target::Item {
                def: Def::Struct(Shape::Braced),
                ..
            } => {
                let (file, item) = self.declaration(&resolved)?;
                (item.generics.is_none()
                    && super::in_module_directory(&file.path, &self.code.module)
                    && Self::repr_c(file, item))
                .then_some(Type::Struct(resolved.path))
            }
            Target::Primitive if abi::scalar(&resolved.path, self.model()).is_some() => {
                Some(Type::Named(resolved.path))
            }
            Target::External
                if resolved
                    .path
                    .strip_prefix("core::ffi::")
                    .is_some_and(|name| {
                        name == "c_void"
                            || (name.starts_with("c_") && abi::scalar(name, self.model()).is_some())
                    }) =>
            {
                Some(Type::Named(resolved.path))
            }
            Target::External
                if matches!(resolved.path.as_str(), "core::ffi::CStr" | "std::ffi::CStr") =>
            {
                Some(Type::Named("core::ffi::CStr".to_owned()))
            }
            Target::External
                if resolve::listed(&resolved.path) == Some(Listed::Type)
                    && resolved.path == "core::sync::atomic::Ordering" =>
            {
                Some(Type::Enum(resolved.path))
            }
            _ => None,
        }
    }

    fn repr_c(file: &CrateFile, item: &Item) -> bool {
        unconditional(file, &item.attrs)
            && item
                .attrs
                .iter()
                .filter(|attr| word(&file.tokens, attr.open + 1) == Some("repr"))
                .map(|attr| {
                    grammar::text(
                        file.tokens
                            .get(attr.open + 1..attr.close)
                            .unwrap_or_default(),
                    )
                })
                .eq(["repr(C)".to_owned()])
    }

    fn unit_enum<'a>(&'a self, resolved: &'a Resolved) -> Option<&'a BTreeMap<String, Shape>> {
        let Target::Item {
            def: Def::Enum(variants),
            ..
        } = &resolved.target
        else {
            return None;
        };
        let (file, item) = self.declaration(resolved)?;
        let details = file.scan.facts.enum_variants.get(&item.start)?;
        (details.complete
            && item.generics.is_none()
            && unconditional(file, &item.attrs)
            && details
                .variant_attrs
                .values()
                .all(|attrs| unconditional(file, attrs))
            && variants.values().all(|shape| *shape == Shape::Unit))
        .then_some(variants)
    }

    fn model(&self) -> DataModel {
        DataModel::of(self.target)
    }

    fn scalar(&self, ty: &Type) -> Option<Integer> {
        let Type::Named(path) = ty else { return None };
        Integer::of(path, self.model())
    }

    fn constant(&self, resolved: &Resolved, depth: usize) -> Option<Constant> {
        if depth >= MAX_DECLARATIONS
            || !matches!(
                resolved.target,
                Target::Item {
                    def: Def::Const,
                    ..
                }
            )
        {
            return None;
        }
        // Keep the depth in the key so earlier proofs cannot extend the declaration limit.
        let key = (resolved.path.clone(), depth);
        if let Some(constant) = self.constants.borrow().get(&key) {
            return Some(constant.clone());
        }
        let (file, item) = self.declaration(resolved)?;
        if self.modules.class_of(&file.path) != Some(Class::Row)
            || !unconditional(file, &item.attrs)
        {
            return None;
        }
        let (equals, end) = item.initializer?;
        (punct(file.tokens.get(item.keyword + 2)) == Some(':')).then_some(())?;
        let ty = self.read_type(file, (item.keyword + 3, equals), depth + 1)?;
        let value = self
            .scalar(&ty)
            .ok_or(VALUE_PROOF)
            .and_then(|scalar| self.expression(file, (equals + 1, end), scalar, depth + 1));
        let constant = (ty, value);
        self.constants.borrow_mut().insert(key, constant.clone());
        Some(constant)
    }

    fn expression(
        &self,
        file: &CrateFile,
        span: Span,
        scalar: Integer,
        depth: usize,
    ) -> Result<i128, &'static str> {
        let tokens = file.tokens.get(span.0..span.1).ok_or(VALUE_PROOF)?;
        let terms = tokens.split(|token| punct(Some(token)) == Some('|'));
        let value = terms
            .map(|term| {
                let atoms = term.split(|token| punct(Some(token)) == Some('*'));
                let mut values = atoms.map(|atom| self.integer_atom(file, atom, scalar, depth));
                let first = values.next().ok_or(VALUE_PROOF)??;
                values.try_fold(first, |product, value| {
                    scalar
                        .in_range(product.checked_mul(value?).ok_or(VALUE_PROOF)?)
                        .ok_or(VALUE_PROOF)
                })
            })
            .try_fold(0, |bits, term| {
                scalar.in_range(bits | term?).ok_or(VALUE_PROOF)
            })?;
        if file
            .tokens
            .get(span.1)
            .is_some_and(|token| token.after_literal)
            || tokens
                .iter()
                .any(|token| token.after_literal && matches!(punct(Some(token)), Some('|' | '*')))
        {
            return Err(OPERAND_FORM);
        }
        Ok(value)
    }

    fn integer_atom(
        &self,
        file: &CrateFile,
        tokens: &[Token],
        scalar: Integer,
        depth: usize,
    ) -> Result<i128, &'static str> {
        if let Some(literal) = Literal::read(tokens) {
            return literal.value(scalar).ok_or(VALUE_PROOF);
        }
        let path = path_at(tokens, (0, tokens.len())).ok_or(VALUE_PROOF)?;
        let resolved = self
            .modules
            .resolve(&path, &file.path)
            .map_err(|_| VALUE_PROOF)?;
        let (ty, value) = self.constant(&resolved, depth).ok_or(VALUE_PROOF)?;
        if self
            .scalar(&ty)
            .is_some_and(|found| found.rust == scalar.rust)
        {
            value
        } else {
            Err(VALUE_PROOF)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Type {
    Named(String),
    Enum(String),
    Struct(String),
    Pointer { mutable: bool, to: Box<Self> },
    Reference { mutable: bool, to: Box<Self> },
}

impl Type {
    fn by_value(&self) -> bool {
        match self {
            Self::Named(name) => !matches!(name.as_str(), "core::ffi::c_void" | "core::ffi::CStr"),
            Self::Enum(_) | Self::Pointer { .. } => true,
            Self::Struct(_) | Self::Reference { .. } => false,
        }
    }
}

#[derive(Clone, Copy)]
struct Integer {
    rust: &'static str,
    min: i128,
    max: i128,
}

impl Integer {
    fn of(path: &str, model: DataModel) -> Option<Self> {
        let name = path.rsplit("::").next()?;
        let (_, bytes) = abi::scalar(name, model)?;
        let unsigned = abi::unsigned(name)?;
        let bits = bytes.checked_mul(8)?;
        let rust = match (name, bytes, unsigned) {
            ("usize", _, _) => "usize",
            ("isize", _, _) => "isize",
            (_, 1, false) => "i8",
            (_, 1, true) => "u8",
            (_, 2, false) => "i16",
            (_, 2, true) => "u16",
            (_, 4, false) => "i32",
            (_, 4, true) => "u32",
            (_, 8, false) => "i64",
            (_, 8, true) => "u64",
            _ => return None,
        };
        let magnitude = 1_i128.checked_shl(u32::try_from(bits - usize::from(!unsigned)).ok()?)?;
        Some(Self {
            rust,
            min: if unsigned { 0 } else { -magnitude },
            max: magnitude - 1,
        })
    }

    fn in_range(self, value: i128) -> Option<i128> {
        (self.min..=self.max).contains(&value).then_some(value)
    }
}

struct Literal<'a> {
    magnitude: u128,
    negative: bool,
    suffix: Option<&'a str>,
}

impl<'a> Literal<'a> {
    fn read(tokens: &'a [Token]) -> Option<Self> {
        let (token, negative) = match tokens {
            [token] => (token, false),
            [sign, token] if punct(Some(sign)) == Some('-') && !sign.after_literal => (token, true),
            _ => return None,
        };
        let (magnitude, _, suffix) = integer_literal(ident(Some(token))?)?;
        (!token.raw && !token.after_literal).then_some(Self {
            magnitude,
            negative,
            suffix,
        })
    }

    fn value(&self, scalar: Integer) -> Option<i128> {
        if self.suffix.is_some_and(|suffix| suffix != scalar.rust)
            || self.negative && scalar.min >= 0
        {
            return None;
        }
        let magnitude = i128::try_from(self.magnitude).ok()?;
        scalar.in_range(if self.negative { -magnitude } else { magnitude })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Values {
    Unknown,
    Range { min: i128, max: i128 },
    Set(BTreeSet<i128>),
    Variant(String),
}

impl Values {
    fn exact(value: i128) -> Self {
        Self::Range {
            min: value,
            max: value,
        }
    }

    fn narrow(&mut self, min: i128, max: i128) -> bool {
        match self {
            Self::Range {
                min: low,
                max: high,
            } => {
                *low = (*low).max(min);
                *high = (*high).min(max);
                low <= high
            }
            Self::Set(values) => {
                values.retain(|value| (min..=max).contains(value));
                !values.is_empty()
            }
            _ => false,
        }
    }

    fn bounds(&self) -> Option<(i128, i128)> {
        match self {
            Self::Range { min, max } => Some((*min, *max)),
            Self::Set(values) => Some((*values.first()?, *values.last()?)),
            _ => None,
        }
    }

    fn contains(&self, value: i128) -> bool {
        match self {
            Self::Range { min, max } => (*min..=*max).contains(&value),
            Self::Set(values) => values.contains(&value),
            _ => false,
        }
    }

    fn included_in(&self, allowed: &BTreeSet<i128>) -> bool {
        match self {
            Self::Set(values) => values.is_subset(allowed),
            Self::Range { min, max } => {
                max.checked_sub(*min)
                    .and_then(|span| span.checked_add(1))
                    .and_then(|size| usize::try_from(size).ok())
                    == Some(allowed.range(*min..=*max).count())
            }
            _ => false,
        }
    }
}

struct Fact {
    ty: Type,
    values: Values,
    proof: &'static str,
}

#[derive(Debug)]
pub(super) struct Fault {
    at: usize,
    reason: &'static str,
}

impl Fault {
    fn at(at: usize, reason: &'static str) -> Self {
        Self { at, reason }
    }
    fn operand_problem(
        &self,
        file: &CrateFile,
        label: &str,
        index: usize,
        clause: Option<&Clause>,
    ) -> String {
        let clause = clause.map_or_else(|| "type witness".to_owned(), ToString::to_string);
        format!(
            "{label}, operand {index}, `{clause}` at {}: {}",
            file.location(self.at),
            if self.reason == PARTIAL_PREDICATE {
                PREDICATE
            } else {
                self.reason
            }
        )
    }
}

/// A contradicted requirement excludes the conjunction even if another
/// requirement remains unproved.
fn conjunction(checks: impl Iterator<Item = Result<(), Fault>>) -> Result<(), Fault> {
    let mut unproved = None;
    for fault in checks.filter_map(Result::err) {
        if fault.reason == PREDICATE {
            return Err(fault);
        }
        unproved.get_or_insert(fault);
    }
    unproved.map_or(Ok(()), Err)
}

fn literal_free(tokens: &[Token], (start, end): Span) -> bool {
    tokens
        .get(start..end)
        .is_some_and(|tokens| tokens.iter().all(|token| !token.after_literal))
}

/// Resolve an unqualified spelling to a plain parameter or outer local
/// declared before this use.
fn plain_binding(file: &CrateFile, at: usize, name: &str) -> bool {
    let Some(function) = enclosing(file, at) else {
        return false;
    };
    let Some((params, _)) = function.params else {
        return false;
    };
    let Some((open, close)) = function.body else {
        return false;
    };
    if file
        .grammar
        .parameter_spans
        .get(&params)
        .is_some_and(|params| {
            params.iter().any(|&(start, _)| {
                let binding = start + usize::from(word(&file.tokens, start) == Some("mut"));
                word(&file.tokens, binding) == Some(name)
                    && punct(file.tokens.get(binding + 1)) == Some(':')
                    && file.grammar.binding_spans.contains(&binding)
            })
        })
    {
        return true;
    }
    let mut start = open + 1;
    while start < at {
        let Some(head) = strip_attributes(&file.tokens, start, close) else {
            return false;
        };
        let Some(end) = statement_end(&file.tokens, head, close) else {
            return false;
        };
        if end > at {
            return false;
        }
        let binding = head + 1 + usize::from(word(&file.tokens, head + 1) == Some("mut"));
        if word(&file.tokens, head) == Some("let")
            && word(&file.tokens, binding) == Some(name)
            && file.grammar.binding_spans.contains(&binding)
            && Initializer::read(&file.tokens, binding, end).is_some()
        {
            return true;
        }
        start = end;
    }
    false
}

fn word(tokens: &[Token], at: usize) -> Option<&str> {
    let token = tokens.get(at)?;
    (!token.raw).then(|| ident(Some(token))).flatten()
}

fn path_at(tokens: &[Token], (start, end): Span) -> Option<String> {
    if start >= end
        || tokens
            .get(start..end)?
            .iter()
            .any(|token| token.raw || token.after_literal)
    {
        return None;
    }
    let (path, after) = plain_path(tokens, start)?;
    (after == end).then_some(path)
}

// Operand proofs use their own attribute list to exclude target-dependent declarations.
fn unconditional(file: &CrateFile, attrs: &[grammar::Attr]) -> bool {
    attrs.iter().all(|attr| {
        matches!(
            word(&file.tokens, attr.open + 1),
            Some("doc" | "derive" | "expect" | "repr")
        )
    })
}

pub(super) fn enclosing(file: &CrateFile, at: usize) -> Option<&Item> {
    file.scan.facts.parsed.items.iter().find(|item| {
        item.kind == grammar::Kind::Fn
            && item
                .body
                .is_some_and(|(open, close)| open < at && at < close)
    })
}

fn indices(selector: Option<&Operand>, count: usize) -> Option<std::ops::Range<usize>> {
    let range = match selector? {
        Operand::Number(index) => {
            let index = usize::try_from(*index).ok()?;
            index..index.checked_add(1)?
        }
        Operand::Name(name) if name == "every" => 0..count,
        Operand::Clause(after) if after.name == "after" => {
            let [Operand::Number(index)] = after.operands.as_slice() else {
                return None;
            };
            usize::try_from(*index).ok()?.checked_add(1)?..count
        }
        _ => return None,
    };
    (!range.is_empty() && range.end <= count).then_some(range)
}

pub(super) struct Call<'a> {
    pub(super) file: &'a CrateFile,
    pub(super) function: &'a Item,
    pub(super) span: &'a CallSpan,
    pub(super) before: Vec<Span>,
}

impl<'a> Call<'a> {
    pub(super) fn read(
        file: &'a CrateFile,
        function: &'a Item,
        at: usize,
        span: &'a CallSpan,
    ) -> Option<Self> {
        if function.vis != grammar::Vis::Private
            || closing(&file.tokens, at + 1)? != span.end
            || span.callee.0 != at + 2
        {
            return None;
        }
        Self::read_outer(file, function, at, span, false)
    }

    fn read_safe(file: &'a CrateFile, function: &'a Item, span: &'a CallSpan) -> Option<Self> {
        let call = Self::read_outer(file, function, span.callee.0, span, true)?;
        let path = path_at(&file.tokens, span.callee)?;
        (path.contains("::") || call.bindings(&path).is_empty()).then_some(call)
    }

    fn read_outer(
        file: &'a CrateFile,
        function: &'a Item,
        at: usize,
        span: &'a CallSpan,
        direct: bool,
    ) -> Option<Self> {
        if !plain_function(file, function) {
            return None;
        }
        let (open, close) = function.body?;
        let tokens = &file.tokens;
        let mut before = Vec::new();
        let mut start = open + 1;
        while start <= at {
            let head = strip_attributes(tokens, start, close)?;
            let bound = word(tokens, head) == Some("let")
                && (head + 3 == at && file.grammar.binding_spans.contains(&(head + 1))
                    || head + 4 == at
                        && punct(tokens.get(head + 1)) == Some('(')
                        && punct(tokens.get(head + 2)) == Some(')'))
                && punct(tokens.get(at - 1)) == Some('=');
            let complete = if direct {
                head == at && punct(tokens.get(span.end)) == Some(';')
            } else {
                (head == at && span.end + 1 == close)
                    || (bound && punct(tokens.get(span.end + 1)) == Some(';'))
            };
            if complete {
                if tokens.get(at)?.after_literal || tokens.get(span.end)?.after_literal {
                    return None;
                }
                return Some(Self {
                    file,
                    function,
                    span,
                    before,
                });
            }
            let end = statement_end(tokens, head, close)?;
            if end <= head || end > at {
                return None;
            }
            before.push((head, end));
            start = end;
        }
        None
    }

    fn bindings(&self, name: &str) -> Vec<usize> {
        bindings(self.file, self.function, name)
    }

    fn uses(
        &self,
        name: &str,
        start: usize,
        operand: usize,
        admitted: &BTreeSet<usize>,
    ) -> Result<(), Fault> {
        self.uses_in(name, (start, operand), admitted)?;
        self.uses_in(name, (operand + 1, self.span.end), admitted)
    }

    fn uses_in(
        &self,
        name: &str,
        (start, end): Span,
        admitted: &BTreeSet<usize>,
    ) -> Result<(), Fault> {
        if let Some(at) = (start..end)
            .find(|at| ident(self.file.tokens.get(*at)) == Some(name) && !admitted.contains(at))
        {
            return Err(Fault::at(at, LOCAL_USE));
        }
        Ok(())
    }

    /// A single identifier bound by a destructuring let before the call.
    fn pattern_binding(&self, (start, end): Span) -> Option<(&str, usize, usize, Span)> {
        let tokens = &self.file.tokens;
        if start + 1 != end || tokens.get(end).is_some_and(|token| token.after_literal) {
            return None;
        }
        let name = word(tokens, start)?;
        let bindings = self.bindings(name);
        let [binding] = bindings.as_slice() else {
            return None;
        };
        if self.local_statement(*binding).is_some() {
            return None;
        }
        self.before
            .iter()
            .copied()
            .enumerate()
            .find(|&(_, (start, end))| {
                word(tokens, start) == Some("let")
                    && *binding > start
                    && grammar::first_at_depth(tokens, start + 1, end, &['='])
                        .is_some_and(|equals| *binding < equals)
            })
            .map(|(index, statement)| (name, *binding, index, statement))
    }

    fn parameter(&self, at: usize) -> Option<Span> {
        let (open, _) = self.function.params?;
        self.file
            .grammar
            .parameter_spans
            .get(&open)?
            .iter()
            .copied()
            .find(|(start, end)| *start == at && at + 2 < *end)
            .and_then(|(start, end)| {
                (punct(self.file.tokens.get(start + 1)) == Some(':')).then_some((start + 2, end))
            })
    }

    fn local_statement(&self, at: usize) -> Option<(usize, Span)> {
        let tokens = &self.file.tokens;
        self.before
            .iter()
            .copied()
            .enumerate()
            .find(|&(_, (start, _))| {
                word(tokens, start) == Some("let")
                    && (start + 1 == at
                        || start + 2 == at && word(tokens, start + 1) == Some("mut"))
            })
    }

    fn local(&self, at: usize) -> Result<(Local, usize), &'static str> {
        let tokens = &self.file.tokens;
        let (index, (start, end)) = self.local_statement(at).ok_or(TYPE_WITNESS)?;
        if at == start + 2
            || punct(tokens.get(at + 1)) == Some(';')
            || punct(tokens.get(at + 1)) == Some(':')
                && grammar::first_at_depth(tokens, at + 2, end, &['=']).is_none()
        {
            return Err(LOCAL_DECLARATION);
        }
        let local = Local::read(tokens, (start, end)).ok_or(TYPE_WITNESS)?;
        Ok((local, index))
    }
}

/// The start of the statement after admitted outer attributes.
pub(super) fn plain_function(file: &CrateFile, function: &Item) -> bool {
    let start = function
        .attrs
        .last()
        .map_or(function.start, |attr| attr.close + 1);
    function.kind == grammar::Kind::Fn
        && function.generics.is_none()
        && function
            .params
            .is_some_and(|(open, _)| open == function.keyword + 2)
        && grammar::visibility(&file.tokens, start).1 == function.keyword
}

fn bindings(file: &CrateFile, function: &Item, name: &str) -> Vec<usize> {
    file.grammar
        .binding_spans
        .range(function.keyword..function.end)
        .copied()
        .filter(|at| word(&file.tokens, *at) == Some(name))
        .collect()
}

pub(super) fn strip_attributes(tokens: &[Token], mut at: usize, end: usize) -> Option<usize> {
    while punct(tokens.get(at)) == Some('#') {
        let attr = grammar::attribute(tokens, at)?;
        if attr.inner || attr.close >= end || word(tokens, attr.open + 1) != Some("expect") {
            return None;
        }
        at = attr.close + 1;
    }
    Some(at)
}

fn is_name(tokens: &[Token], at: usize) -> bool {
    word(tokens, at)
        .is_some_and(|name| name != "_" && !name.starts_with(|ch: char| ch.is_ascii_digit()))
}

/// Delimit a statement, skipping every nested delimiter group whole.
/// Only an outer control expression or block can end without a semicolon.
// Operand windows need whole outer control statements as well as semicolon boundaries.
fn statement_end(tokens: &[Token], head: usize, limit: usize) -> Option<usize> {
    let block = if punct(tokens.get(head)) == Some('{') {
        Some(head)
    } else if matches!(
        word(tokens, head),
        Some("if" | "while" | "for" | "loop" | "match" | "unsafe")
    ) {
        grammar::first_at_depth(tokens, head + 1, limit, &['{', ';'])
            .filter(|open| punct(tokens.get(*open)) == Some('{'))
    } else {
        None
    };
    if let Some(open) = block {
        let mut end = closing(tokens, open)? + 1;
        while word(tokens, end) == Some("else") {
            let open = if word(tokens, end + 1) == Some("if") {
                grammar::first_at_depth(tokens, end + 2, limit, &['{'])?
            } else {
                end + 1
            };
            if punct(tokens.get(open)) != Some('{') {
                return None;
            }
            end = closing(tokens, open)? + 1;
        }
        match punct(tokens.get(end)) {
            Some(';') => return Some(end + 1),
            Some(
                '.' | '?' | '+' | '-' | '*' | '/' | '%' | '&' | '|' | '^' | '<' | '>' | '=' | '['
                | '(',
            ) => {}
            _ if word(tokens, end) != Some("as") => return Some(end),
            _ => {}
        }
    }
    grammar::first_at_depth(tokens, head, limit, &[';']).map(|semi| semi + 1)
}

pub(super) struct Local {
    pub(super) ty: Span,
    pub(super) init: Span,
    end: usize,
}

impl Local {
    pub(super) fn read(tokens: &[Token], (start, end): Span) -> Option<Self> {
        let name = start + 1;
        if word(tokens, start) != Some("let") || !is_name(tokens, name) {
            return None;
        }
        let initializer = Initializer::read(tokens, name, end)?;
        Some(Self {
            ty: initializer.ty?,
            init: initializer.expr,
            end,
        })
    }
}

struct Initializer {
    ty: Option<Span>,
    expr: Span,
}

impl Initializer {
    fn read(tokens: &[Token], name: usize, end: usize) -> Option<Self> {
        if punct(tokens.get(end.checked_sub(1)?)) != Some(';') {
            return None;
        }
        let delimiter = name + 1;
        let (ty, equals) = match punct(tokens.get(delimiter))? {
            ':' => {
                let first = delimiter + 1;
                let equals = grammar::first_at_depth(tokens, first, end - 1, &['='])?;
                if equals == first {
                    return None;
                }
                (Some((first, equals)), equals)
            }
            '=' => (None, delimiter),
            _ => return None,
        };
        (equals + 1 < end - 1).then_some(Self {
            ty,
            expr: (equals + 1, end - 1),
        })
    }
}

impl Reader<'_, '_> {
    fn atom(&self, call: &Call<'_>, span: Span, infer_byte: bool) -> Result<Fact, Fault> {
        let file = call.file;
        let at = span.0;
        if file
            .tokens
            .get(span.1)
            .is_some_and(|token| token.after_literal)
        {
            return Err(Fault::at(at, OPERAND_FORM));
        }
        if let Some(literal) = file.tokens.get(at..span.1).and_then(Literal::read) {
            let suffix = literal.suffix.or(infer_byte.then_some("u8"));
            let ty = Type::Named(
                suffix
                    .ok_or_else(|| Fault::at(at, TYPE_WITNESS))?
                    .to_owned(),
            );
            let value = self
                .scalar(&ty)
                .and_then(|scalar| literal.value(scalar))
                .ok_or_else(|| Fault::at(at, VALUE_PROOF))?;
            return Ok(Fact {
                ty,
                values: Values::exact(value),
                proof: "integer",
            });
        }
        let path = path_at(&file.tokens, span).ok_or_else(|| Fault::at(at, OPERAND_FORM))?;
        if !path.contains("::") {
            let bindings = call.bindings(&path);
            if !bindings.is_empty() {
                return self.local(call, at, &path, &bindings);
            }
        }
        let resolved = self
            .modules
            .resolve(&path, &file.path)
            .map_err(|_| Fault::at(at, TYPE_WITNESS))?;
        if let Some((ty, value)) = self.constant(&resolved, 0)
            && ty.by_value()
        {
            let values = match value {
                Ok(value) => Values::exact(value),
                Err(OPERAND_FORM) => return Err(Fault::at(at, OPERAND_FORM)),
                Err(_) => Values::Unknown,
            };
            return Ok(Fact {
                ty,
                values,
                proof: "constant",
            });
        }
        if let Some(enum_path) = self.variant(&resolved) {
            return Ok(Fact {
                ty: Type::Enum(enum_path),
                values: Values::Variant(resolved.path),
                proof: "unit variant",
            });
        }
        Err(Fault::at(at, TYPE_WITNESS))
    }

    fn variant(&self, resolved: &Resolved) -> Option<String> {
        let (parent, _) = resolved.path.rsplit_once("::")?;
        match &resolved.target {
            Target::External
                if resolve::listed(&resolved.path) == Some(Listed::Variant(Shape::Unit)) =>
            {
                Some(parent.to_owned())
            }
            Target::Variant(Shape::Unit) => {
                // The canonical parent path is crate-relative, so resolve it from the crate root.
                let parent = self.modules.resolve(parent, Path::new("src/lib.rs")).ok()?;
                self.unit_enum(&parent)?;
                Some(parent.path)
            }
            _ => None,
        }
    }

    fn local(
        &self,
        call: &Call<'_>,
        operand: usize,
        name: &str,
        bindings: &[usize],
    ) -> Result<Fact, Fault> {
        let file = call.file;
        let (declaration, previous) = match bindings {
            [only] => (*only, None),
            [first, second] if call.parameter(*first).is_some() => (*second, Some(*first)),
            [_, second, ..] => return Err(Fault::at(*second, LOCAL_REBOUND)),
            _ => return Err(Fault::at(operand, TYPE_WITNESS)),
        };
        if let Some(param) = call.parameter(declaration) {
            let ty = self
                .read_type(file, param, 0)
                .filter(Type::by_value)
                .ok_or_else(|| Fault::at(declaration, TYPE_WITNESS))?;
            call.uses(name, param.1, operand, &BTreeSet::new())?;
            return Ok(Fact {
                ty,
                values: Values::Unknown,
                proof: "parameter type",
            });
        }
        let (local, index) = call.local(declaration).map_err(|reason| {
            Fault::at(
                declaration,
                if previous.is_some() && reason == TYPE_WITNESS {
                    LOCAL_REBOUND
                } else {
                    reason
                },
            )
        })?;
        let ty = self
            .read_type(file, local.ty, 0)
            .filter(Type::by_value)
            .ok_or_else(|| Fault::at(declaration, TYPE_WITNESS))?;
        if let Some(previous) = previous {
            self.pointer_shadow(call, previous, declaration, name, &local, &ty)?;
        }
        let Some(scalar) = self.scalar(&ty) else {
            call.uses(name, local.end, operand, &BTreeSet::new())?;
            return Ok(Fact {
                ty,
                values: Values::Unknown,
                proof: "local type",
            });
        };
        let (values, proof) = match self.expression(file, local.init, scalar, 0) {
            Ok(value) => (Values::exact(value), "local integer"),
            Err(OPERAND_FORM) => return Err(Fault::at(local.init.0, OPERAND_FORM)),
            Err(_) => match self.enum_match(call, local.init, scalar) {
                Some(Ok(set)) => (Values::Set(set), "enum match"),
                Some(Err(OPERAND_FORM)) => return Err(Fault::at(local.init.0, OPERAND_FORM)),
                _ => (Values::Unknown, "local type"),
            },
        };
        let mut fact = Fact { ty, values, proof };
        self.refusals(call, operand, (name, local.end, index), scalar, &mut fact)?;
        Ok(fact)
    }

    fn pointer_shadow(
        &self,
        call: &Call<'_>,
        previous: usize,
        declared: usize,
        name: &str,
        local: &Local,
        ty: &Type,
    ) -> Result<(), Fault> {
        let fail = || Fault::at(declared, LOCAL_REBOUND);
        let param = call.parameter(previous).ok_or_else(fail)?;
        let Type::Reference { mutable, to } =
            self.read_type(call.file, param, 0).ok_or_else(fail)?
        else {
            return Err(fail());
        };
        let tokens = &call.file.tokens;
        let init = tokens.get(local.init.0..local.init.1).ok_or_else(fail)?;
        let exact =
            *ty == Type::Pointer {
                mutable,
                to: to.clone(),
            } && init.len() == 1
                && word(init, 0) == Some(name);
        let c_str = !mutable
            && *to == Type::Named("core::ffi::CStr".to_owned())
            && *ty
                == Type::Pointer {
                    mutable: false,
                    to: Box::new(Type::Named("core::ffi::c_char".to_owned())),
                }
            && init.len() == 5
            && word(init, 0) == Some(name)
            && punct(init.get(1)) == Some('.')
            && word(init, 2) == Some("as_ptr")
            && punct(init.get(3)) == Some('(')
            && punct(init.get(4)) == Some(')');
        if !(exact || c_str)
            || tokens
                .get(local.init.1)
                .is_some_and(|token| token.after_literal)
        {
            return Err(fail());
        }
        let (open, _) = call.function.body.ok_or_else(fail)?;
        // Apart from the new declaration, only the initializer may use
        // the parameter. The new binding takes effect after that use.
        call.uses_in(
            name,
            (open + 1, local.end),
            &BTreeSet::from([declared, local.init.0]),
        )
    }

    fn enum_match(
        &self,
        call: &Call<'_>,
        (start, end): Span,
        scalar: Integer,
    ) -> Option<Result<BTreeSet<i128>, &'static str>> {
        let file = call.file;
        let tokens = &file.tokens;
        let input = word(tokens, start + 1)?;
        let open = start + 2;
        let [param] = call.bindings(input).try_into().ok()?;
        if word(tokens, start) != Some("match")
            || punct(tokens.get(open)) != Some('{')
            || closing(tokens, open)? + 1 != end
        {
            return None;
        }
        if tokens.get(end).is_some_and(|token| token.after_literal) {
            return Some(Err(OPERAND_FORM));
        }
        let Type::Enum(enum_path) = self.read_type(file, call.parameter(param)?, 0)? else {
            return None;
        };
        let resolved = self.modules.resolve(&enum_path, &file.path).ok()?;
        let variants = self.unit_enum(&resolved)?;
        let arms = file.grammar.match_arm_spans.get(&start)?;
        if variants.len() < 2 || arms.len() != variants.len() {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut values = BTreeSet::new();
        for arm in arms {
            let path = path_at(tokens, arm.pattern)?;
            if tokens
                .get(arm.pattern.1)
                .is_some_and(|token| token.after_literal)
            {
                return Some(Err(OPERAND_FORM));
            }
            let resolved = self.modules.resolve(&path, &file.path).ok()?;
            let (parent, name) = resolved.path.rsplit_once("::")?;
            if resolved.target != Target::Variant(Shape::Unit)
                || parent != enum_path
                || !variants.contains_key(name)
                || !seen.insert(name.to_owned())
            {
                return None;
            }
            let value = match self.integer_atom(
                file,
                tokens.get(arm.expression.0..arm.expression.1)?,
                scalar,
                0,
            ) {
                Ok(value) => value,
                Err(reason) => return Some(Err(reason)),
            };
            if tokens
                .get(arm.expression.1)
                .is_some_and(|token| token.after_literal)
            {
                return Some(Err(OPERAND_FORM));
            }
            values.insert(value);
        }
        Some(Ok(values))
    }

    fn refusals(
        &self,
        call: &Call<'_>,
        operand: usize,
        local: (&str, usize, usize),
        scalar: Integer,
        fact: &mut Fact,
    ) -> Result<(), Fault> {
        let (name, end, index) = local;
        let mut admitted = BTreeSet::new();
        let mut guarded = false;
        // Keep a separate window error so an actual illegal use can name
        // its token, including one inside an opaque/nested statement.
        let mut window_error = None;
        for &statement in call
            .before
            .iter()
            .skip(index + 1)
            .take_while(|(_, end)| *end <= operand)
        {
            if let Some(guard) = Refusal::read(&call.file.tokens, statement) {
                if guard.name == name {
                    let comparisons = guard
                        .tests
                        .iter()
                        .map(|test| self.complement(call, test, scalar))
                        .collect::<Result<Vec<_>, _>>();
                    if comparisons == Err(OPERAND_FORM) {
                        return Err(Fault::at(statement.0, OPERAND_FORM));
                    }
                    if let Ok(comparisons) = comparisons {
                        if fact.values == Values::Unknown {
                            fact.values = Values::Range {
                                min: scalar.min,
                                max: scalar.max,
                            };
                        }
                        for (test, (min, max)) in guard.tests.iter().zip(comparisons) {
                            if !fact.values.narrow(min, max) {
                                return Err(Fault::at(test.at, EMPTY_BOUND));
                            }
                            admitted.insert(test.at);
                        }
                        guarded = true;
                        fact.proof = "refusal";
                        continue;
                    }
                } else if guarded && self.other_refusal(call, &guard) {
                    continue;
                }
            }
            if guarded && !self.exact_local(call.file, statement) {
                window_error.get_or_insert(statement.0);
            }
        }
        call.uses(name, end, operand, &admitted)?;
        if let Some(at) = window_error {
            return Err(Fault::at(at, REFUSAL_WINDOW));
        }
        Ok(())
    }

    fn exact_local(&self, file: &CrateFile, statement: Span) -> bool {
        Local::read(&file.tokens, statement).is_some_and(|local| {
            self.read_type(file, local.ty, 0)
                .and_then(|ty| self.scalar(&ty))
                .is_some_and(|scalar| self.expression(file, local.init, scalar, 0).is_ok())
        })
    }

    fn other_refusal(&self, call: &Call<'_>, guard: &Refusal<'_>) -> bool {
        let bindings = call.bindings(guard.name);
        let [declaration] = bindings.as_slice() else {
            return false;
        };
        call.local(*declaration).is_ok_and(|(local, _)| {
            guard.tests.first().is_some_and(|test| local.end <= test.at)
                && self
                    .read_type(call.file, local.ty, 0)
                    .and_then(|ty| self.scalar(&ty))
                    .is_some_and(|scalar| {
                        guard
                            .tests
                            .iter()
                            .all(|test| self.complement(call, test, scalar).is_ok())
                    })
        })
    }

    fn complement(
        &self,
        call: &Call<'_>,
        test: &Test,
        scalar: Integer,
    ) -> Result<(i128, i128), &'static str> {
        let (start, end) = test.value;
        let tokens = &call.file.tokens;
        if tokens
            .get(test.at + 1)
            .is_some_and(|token| token.after_literal)
            || tokens.get(end).is_some_and(|token| token.after_literal)
        {
            return Err(OPERAND_FORM);
        }
        let tokens = tokens.get(start..end).ok_or(VALUE_PROOF)?;
        if Literal::read(tokens).is_none() {
            let path = path_at(tokens, (0, tokens.len())).ok_or(VALUE_PROOF)?;
            if !path.contains("::") && !call.bindings(&path).is_empty() {
                return Err(VALUE_PROOF);
            }
        }
        let value = self.integer_atom(call.file, tokens, scalar, 0)?;
        Ok(match test.operator {
            Compare::Lt => (value, scalar.max),
            Compare::Le => (value.checked_add(1).ok_or(VALUE_PROOF)?, scalar.max),
            Compare::Gt => (scalar.min, value),
            Compare::Ge => (scalar.min, value.checked_sub(1).ok_or(VALUE_PROOF)?),
            Compare::Ne => (value, value),
        })
    }
}

enum Pointee<'a> {
    Integer(Type, Values),
    Struct(StructLiteral<'a>),
    Array(Vec<StructLiteral<'a>>),
    Reference(&'a Type),
    CString(&'a Type, &'a str),
}

impl Pointee<'_> {
    const fn proof(&self) -> &'static str {
        match self {
            Self::Integer(..) => "raw borrow of local integer",
            Self::Struct(_) => "raw borrow of local struct",
            Self::Array(_) => "raw borrow of local array",
            Self::Reference(_) => "reference parameter",
            Self::CString(..) => "C string literal",
        }
    }

    fn ty(&self) -> Option<&Type> {
        match self {
            Self::Integer(ty, _) => Some(ty),
            Self::Reference(ty) | Self::CString(ty, _) => Some(ty),
            Self::Struct(object) => Some(&object.ty),
            Self::Array(_) => None,
        }
    }
}

struct StructLiteral<'a> {
    ty: Type,
    layout: &'a abi::Struct,
    offsets: Vec<usize>,
    fields: BTreeMap<usize, Span>,
}

impl StructLiteral<'_> {
    fn field(&self, name: &str) -> Option<(&CType, Span)> {
        self.layout
            .fields
            .iter()
            .zip(&self.offsets)
            .find(|((field, _), _)| field == name)
            .and_then(|((_, ty), offset)| Some((ty, *self.fields.get(offset)?)))
    }
}

struct Borrow<'a> {
    name: &'a str,
    at: usize,
    cast: bool,
    mutable: bool,
}

impl<'a> Borrow<'a> {
    fn read(tokens: &'a [Token], (start, end): Span, mutable: bool) -> Option<Self> {
        let cast = end.checked_sub(start)? == 10
            && punct(tokens.get(start)) == Some('(')
            && punct(tokens.get(start + 5)) == Some(')')
            && method(tokens.get(start + 6..end)?, "cast");
        if !cast && end - start != 4 {
            return None;
        }
        let borrow = start + usize::from(cast);
        let at = borrow + 3;
        let mode = if mutable { "mut" } else { "const" };
        (punct(tokens.get(borrow)) == Some('&')
            && word(tokens, borrow + 1) == Some("raw")
            && word(tokens, borrow + 2) == Some(mode)
            && is_name(tokens, at))
        .then_some(Self {
            name: word(tokens, at)?,
            at,
            cast,
            mutable,
        })
    }
}

fn method(tokens: &[Token], name: &str) -> bool {
    tokens.len() == 4
        && punct(tokens.first()) == Some('.')
        && word(tokens, 1) == Some(name)
        && punct(tokens.get(2)) == Some('(')
        && punct(tokens.get(3)) == Some(')')
}

/// A list with all parts present. The delimiter reader permits one trailing comma.
fn object_parts(tokens: &[Token], start: usize, end: usize) -> Option<Vec<Span>> {
    let parts = grammar::split(tokens, start, end);
    let mut next = start;
    for &(first, last) in &parts {
        if next != first {
            return None;
        }
        next = last + usize::from(last < end);
    }
    (next == end).then_some(parts)
}

impl Reader<'_, '_> {
    fn pointee<'a>(
        &'a self,
        call: &Call<'a>,
        at: usize,
        ty: &'a Type,
    ) -> Result<Pointee<'a>, Fault> {
        let missing = || Fault::at(at, POINTEE_PROVENANCE);
        let Type::Pointer { mutable, to } = ty else {
            return Err(missing());
        };
        let tokens = &call.file.tokens;
        let name = word(tokens, at).ok_or_else(missing)?;
        let [declaration] = call.bindings(name).try_into().map_err(|_| missing())?;
        let (local, _) = call.local(declaration).map_err(|_| missing())?;
        let (start, end) = local.init;
        if tokens
            .get(start..=end)
            .ok_or_else(missing)?
            .iter()
            .any(|token| token.after_literal)
        {
            return Err(missing());
        }
        if let Some(borrow) = Borrow::read(tokens, local.init, *mutable) {
            return self.borrowed_object(call, &borrow, to);
        }
        if end - start == 1
            && let Some(parameter) = word(tokens, start)
        {
            let [binding] = call.bindings(parameter).try_into().map_err(|_| missing())?;
            let param_type = call.parameter(binding).ok_or_else(missing)?;
            let reference = Type::Reference {
                mutable: *mutable,
                to: to.clone(),
            };
            if self.read_type(call.file, param_type, 0) != Some(reference) {
                return Err(missing());
            }
            let (open, _) = call.function.body.ok_or_else(missing)?;
            call.uses_in(
                parameter,
                (open + 1, call.span.end),
                &BTreeSet::from([start]),
            )?;
            if let Type::Struct(path) = to.as_ref() {
                self.struct_size(path)
                    .map_err(|reason| Fault::at(start, reason))?;
            }
            return Ok(Pointee::Reference(to));
        }
        if !mutable
            && matches!(to.as_ref(), Type::Named(name) if name == "core::ffi::c_char")
            && let Some(TokenKind::CStr(text)) = tokens.get(start).map(|token| &token.kind)
            && method(tokens.get(start + 1..end).ok_or_else(missing)?, "as_ptr")
            && text
                .bytes()
                .all(|byte| byte.is_ascii() && !matches!(byte, 0 | b'"' | b'\\' | b'\r'))
        {
            return Ok(Pointee::CString(to, text));
        }
        Err(missing())
    }

    fn borrowed_object<'a>(
        &'a self,
        call: &Call<'a>,
        borrow: &Borrow<'_>,
        to: &Type,
    ) -> Result<Pointee<'a>, Fault> {
        let bindings = call.bindings(borrow.name);
        let declaration = match bindings.as_slice() {
            [only] => *only,
            [_, second, ..] => return Err(Fault::at(*second, LOCAL_REBOUND)),
            [] => return Err(Fault::at(borrow.at, OBJECT_FORM)),
        };
        let file = call.file;
        let tokens = &file.tokens;
        let invalid = || Fault::at(declaration, OBJECT_FORM);
        let (_, (start, end)) = call.local_statement(declaration).ok_or_else(invalid)?;
        if end > borrow.at || borrow.mutable && declaration != start + 2 {
            return Err(invalid());
        }
        call.uses_in(
            borrow.name,
            (end, call.span.end),
            &BTreeSet::from([borrow.at]),
        )?;
        let init = Initializer::read(tokens, declaration, end).ok_or_else(invalid)?;
        if let Some(annotation) = init.ty {
            let ty = self.read_type(file, annotation, 0).ok_or_else(invalid)?;
            let scalar = self.scalar(&ty).ok_or_else(invalid)?;
            let value = self
                .expression(file, init.expr, scalar, 0)
                .map_err(|reason| Fault::at(init.expr.0, reason))?;
            if !borrow.cast && ty != *to {
                return Err(invalid());
            }
            return Ok(Pointee::Integer(ty, Values::exact(value)));
        }
        let (start, end) = init.expr;
        if punct(tokens.get(start)) == Some('[') {
            if !borrow.cast
                || closing(tokens, start) != Some(end - 1)
                || tokens.get(start).is_some_and(|token| token.after_literal)
                || tokens.get(end).is_some_and(|token| token.after_literal)
            {
                return Err(invalid());
            }
            let entries = object_parts(tokens, start + 1, end - 1).ok_or_else(invalid)?;
            let mut objects = Vec::new();
            for entry in entries {
                let object = self.struct_literal(file, entry)?;
                if object.ty != *to {
                    return Err(invalid());
                }
                objects.push(object);
            }
            if objects.is_empty() {
                return Err(invalid());
            }
            return Ok(Pointee::Array(objects));
        }
        let object = self.struct_literal(file, init.expr)?;
        if !borrow.cast && object.ty != *to {
            return Err(invalid());
        }
        Ok(Pointee::Struct(object))
    }

    fn struct_literal(
        &self,
        file: &CrateFile,
        (start, end): Span,
    ) -> Result<StructLiteral<'_>, Fault> {
        let tokens = &file.tokens;
        let invalid = || Fault::at(start, OBJECT_FORM);
        let open = grammar::first_at_depth(tokens, start, end, &['{']).ok_or_else(invalid)?;
        if closing(tokens, open) != Some(end - 1)
            || tokens.get(open).is_some_and(|token| token.after_literal)
            || tokens.get(end).is_some_and(|token| token.after_literal)
        {
            return Err(invalid());
        }
        let path = path_at(tokens, (start, open)).ok_or_else(invalid)?;
        // A literal names the constructor, which must be a resolved struct.
        let ty = self.named_type(file, &path, 0).ok_or_else(invalid)?;
        let Type::Struct(path) = &ty else {
            return Err(invalid());
        };
        let (declarations, layout) = self
            .abi_struct(path)
            .map_err(|reason| Fault::at(start, reason))?;
        let (_, _, offsets) = abi::struct_layout(layout, declarations, self.model(), 0)
            .map_err(|_| Fault::at(start, ABI_IDENTITY))?;
        let parts = object_parts(tokens, open + 1, end - 1).ok_or_else(invalid)?;
        let mut fields = BTreeMap::new();
        for (at, end) in parts {
            let name = word(tokens, at).ok_or_else(invalid)?;
            let (index, _) = layout
                .fields
                .iter()
                .enumerate()
                .find(|(_, (field, _))| field == name)
                .ok_or_else(invalid)?;
            let offset = offsets.get(index).ok_or_else(invalid)?;
            if punct(tokens.get(at + 1)) != Some(':')
                || at + 2 >= end
                || tokens
                    .get(at..at + 2)
                    .ok_or_else(invalid)?
                    .iter()
                    .any(|token| token.after_literal)
                || fields.insert(*offset, (at + 2, end)).is_some()
            {
                return Err(invalid());
            }
        }
        if fields.len() != layout.fields.len() {
            return Err(invalid());
        }
        Ok(StructLiteral {
            ty,
            layout,
            offsets,
            fields,
        })
    }

    fn meets_pointee(
        &self,
        call: &Call<'_>,
        at: usize,
        predicate: &Clause,
        pointee: &Pointee<'_>,
    ) -> Result<(), Fault> {
        let file = call.file;
        let fault = |reason| Fault::at(at, reason);
        let agrees = |holds: bool| holds.then_some(()).ok_or_else(|| fault(PREDICATE));
        match (predicate.name.as_str(), pointee) {
            ("type", _) => {
                let expected = predicate
                    .name_at(0)
                    .and_then(|name| self.expected_type(file, name))
                    .ok_or_else(|| fault(ABI_IDENTITY))?;
                agrees(pointee.ty() == Some(&expected))
            }
            ("eq", Pointee::Integer(ty, values)) => self
                .scalar(ty)
                .ok_or(VALUE_PROOF)
                .and_then(|scalar| self.meets_integer(file, predicate, scalar, values))
                .map_err(fault),
            ("c_string", Pointee::CString(_, actual)) => {
                let [Operand::Text(expected)] = predicate.operands.as_slice() else {
                    return Err(fault(VALUE_PROOF));
                };
                agrees(actual == expected)
            }
            ("length", Pointee::Array(entries)) => {
                let [Operand::Number(count)] = predicate.operands.as_slice() else {
                    return Err(fault(VALUE_PROOF));
                };
                agrees(usize::try_from(*count) == Ok(entries.len()))
            }
            ("fields", Pointee::Struct(object)) => self.meets_fields(call, predicate, object),
            ("every_field", Pointee::Array(entries)) => {
                let [Operand::Name(name), Operand::Clause(test)] = predicate.operands.as_slice()
                else {
                    return Err(fault(VALUE_PROOF));
                };
                conjunction(entries.iter().map(|entry| {
                    let (scalar, values, field) = self.field_values(call, entry, name)?;
                    self.meets_integer(file, test, scalar, &values)
                        .map_err(|reason| Fault::at(field, reason))
                }))
            }
            _ => Err(fault(VALUE_PROOF)),
        }
    }

    fn meets_fields(
        &self,
        call: &Call<'_>,
        predicate: &Clause,
        object: &StructLiteral<'_>,
    ) -> Result<(), Fault> {
        conjunction(predicate.operands.chunks(2).map(|pair| {
            let [Operand::Name(name), expected] = pair else {
                return Err(Fault::at(call.span.callee.0, VALUE_PROOF));
            };
            let (scalar, values, at) = self.field_values(call, object, name)?;
            let result = match expected {
                Operand::Clause(test) if test.name == "one_of" => {
                    self.meets_integer(call.file, test, scalar, &values)
                }
                _ => self.clause_value(call.file, expected).and_then(|value| {
                    (values.bounds() == Some((value, value)))
                        .then_some(())
                        .ok_or(if values.contains(value) {
                            PARTIAL_PREDICATE
                        } else {
                            PREDICATE
                        })
                }),
            };
            result.map_err(|reason| Fault::at(at, reason))
        }))
    }

    fn field_values(
        &self,
        call: &Call<'_>,
        object: &StructLiteral<'_>,
        name: &str,
    ) -> Result<(Integer, Values, usize), Fault> {
        let (ty, (at, end)) = object
            .field(name)
            .ok_or_else(|| Fault::at(call.span.callee.0, ABI_IDENTITY))?;
        let fail = || Fault::at(at, VALUE_PROOF);
        let declarations = self
            .abi_declarations()
            .map_err(|reason| Fault::at(at, reason))?;
        let scalar = self.field_scalar(ty, declarations, 0).ok_or_else(fail)?;
        let tokens = &call.file.tokens;
        if tokens.get(end).is_some_and(|token| token.after_literal) {
            return Err(fail());
        }
        if at + 1 == end
            && let Some(name) = word(tokens, at)
        {
            let bindings = call.bindings(name);
            if !bindings.is_empty() {
                let fact = self.local(call, at, name, &bindings)?;
                if self
                    .scalar(&fact.ty)
                    .is_some_and(|found| found.rust == scalar.rust)
                    && fact.values.bounds().is_some()
                {
                    return Ok((scalar, fact.values, at));
                }
                return Err(fail());
            }
        }
        let value = self
            .integer_atom(call.file, tokens.get(at..end).ok_or_else(fail)?, scalar, 0)
            .map_err(|reason| Fault::at(at, reason))?;
        Ok((scalar, Values::exact(value), at))
    }

    fn field_scalar(
        &self,
        ty: &CType,
        declarations: &abi::Declarations,
        depth: usize,
    ) -> Option<Integer> {
        let CType::Named(name) = ty else {
            return None;
        };
        if depth >= MAX_DECLARATIONS {
            return None;
        }
        match abi::resolve(name, declarations).ok()? {
            abi::Resolved::Scalar(name) => Integer::of(name, self.model()),
            abi::Resolved::Alias(_, aliased) => self.field_scalar(aliased, declarations, depth + 1),
            abi::Resolved::Struct(_) => None,
        }
    }
}

#[derive(Clone, Copy)]
enum Compare {
    Lt,
    Le,
    Gt,
    Ge,
    Ne,
}

struct Test {
    at: usize,
    operator: Compare,
    value: Span,
}

struct Refusal<'a> {
    name: &'a str,
    tests: Vec<Test>,
}

fn return_body(tokens: &[Token], open: usize) -> Option<usize> {
    let close = closing(tokens, open)?;
    (punct(tokens.get(open)) == Some('{')
        && word(tokens, open + 1) == Some("return")
        && open + 3 < close
        && grammar::first_at_depth(tokens, open + 2, close, &[';'])? + 1 == close)
        .then_some(close)
}

impl<'a> Refusal<'a> {
    fn read(tokens: &'a [Token], (start, end): Span) -> Option<Self> {
        if word(tokens, start) != Some("if") {
            return None;
        }
        let open = grammar::first_at_depth(tokens, start + 1, end, &['{'])?;
        let close = return_body(tokens, open)?;
        if !(close + 1 == end || close + 2 == end && punct(tokens.get(close + 1)) == Some(';')) {
            return None;
        }
        let at = start + 1;
        let name = word(tokens, at)?;
        let first_bar = grammar::first_at_depth(tokens, at, open, &['|']);
        let mut tests = vec![Self::test(tokens, (at, first_bar.unwrap_or(open)), name)?];
        if let Some(bar) = first_bar {
            if !punct_pair(tokens, bar, '|', '|') {
                return None;
            }
            tests.push(Self::test(tokens, (bar + 2, open), name)?);
        }
        Some(Self { name, tests })
    }

    fn test(tokens: &[Token], (at, end): Span, name: &str) -> Option<Test> {
        if word(tokens, at) != Some(name) {
            return None;
        }
        let op = at + 1;
        let (operator, width) = match punct(tokens.get(op))? {
            '<' if punct_pair(tokens, op, '<', '=') => (Compare::Le, 2),
            '>' if punct_pair(tokens, op, '>', '=') => (Compare::Ge, 2),
            '!' if punct_pair(tokens, op, '!', '=') => (Compare::Ne, 2),
            '<' => (Compare::Lt, 1),
            '>' => (Compare::Gt, 1),
            _ => return None,
        };
        (op + width < end).then_some(Test {
            at,
            operator,
            value: (op + width, end),
        })
    }
}

impl Reader<'_, '_> {
    fn meets(&self, file: &CrateFile, clause: &Clause, fact: &Fact) -> Result<(), &'static str> {
        if clause.name == "operand_type" {
            let name = clause.name_at(2).ok_or(TYPE_WITNESS)?;
            let expected = self.expected_type(file, name).ok_or(TYPE_WITNESS)?;
            return (fact.ty == expected).then_some(()).ok_or(PREDICATE);
        }
        let predicate = clause.clause_at(2).ok_or(VALUE_PROOF)?;
        if let Values::Variant(actual) = &fact.values {
            let mut equal = false;
            for name in &predicate.operands {
                let Operand::Name(name) = name else {
                    return Err(VALUE_PROOF);
                };
                let resolved = self
                    .modules
                    .resolve(name, &file.path)
                    .map_err(|_| VALUE_PROOF)?;
                let expected_enum = self.variant(&resolved).ok_or(VALUE_PROOF)?;
                if !matches!(&fact.ty, Type::Enum(name) if *name == expected_enum) {
                    return Err(VALUE_PROOF);
                }
                equal |= *actual == resolved.path;
            }
            let holds = match predicate.name.as_str() {
                "eq" | "one_of" => equal,
                "ne" => !equal,
                _ => return Err(VALUE_PROOF),
            };
            return holds.then_some(()).ok_or(PREDICATE);
        }
        let scalar = self.scalar(&fact.ty).ok_or(VALUE_PROOF)?;
        self.meets_integer(file, predicate, scalar, &fact.values)
    }

    fn meets_integer(
        &self,
        file: &CrateFile,
        predicate: &Clause,
        scalar: Integer,
        values: &Values,
    ) -> Result<(), &'static str> {
        let (min, max) = values.bounds().ok_or(VALUE_PROOF)?;
        let mut expected = predicate.operands.iter().map(|operand| match operand {
            Operand::Clause(bits) if bits.name == "bits" => self.clause_bits(file, bits, scalar),
            _ => self.clause_value(file, operand),
        });
        let mut first = || expected.next().ok_or(VALUE_PROOF)?;
        let (holds, possible) = match predicate.name.as_str() {
            "eq" => {
                let value = first()?;
                (min == value && max == value, values.contains(value))
            }
            "ne" => {
                let value = first()?;
                (!values.contains(value), min != value || max != value)
            }
            "at_least" => {
                let bound = first()?;
                (min >= bound, max >= bound)
            }
            "at_most" => {
                let bound = first()?;
                (max <= bound, min <= bound)
            }
            "one_of" => {
                let allowed = expected.collect::<Result<BTreeSet<_>, _>>()?;
                (
                    values.included_in(&allowed),
                    allowed.iter().any(|&value| values.contains(value)),
                )
            }
            "bits" => {
                let bits = self.clause_bits(file, predicate, scalar)?;
                (min == bits && max == bits, values.contains(bits))
            }
            _ => return Err(VALUE_PROOF),
        };
        holds.then_some(()).ok_or(if possible {
            PARTIAL_PREDICATE
        } else {
            PREDICATE
        })
    }

    fn clause_bits(
        &self,
        file: &CrateFile,
        clause: &Clause,
        scalar: Integer,
    ) -> Result<i128, &'static str> {
        clause.operands.iter().try_fold(0, |bits, operand| {
            let value = scalar
                .in_range(self.clause_value(file, operand)?)
                .ok_or(VALUE_PROOF)?;
            Ok(bits | value)
        })
    }

    fn clause_value(&self, file: &CrateFile, operand: &Operand) -> Result<i128, &'static str> {
        match operand {
            Operand::Number(value) => Ok(i128::from(*value)),
            Operand::Name(name) => {
                if !self.code.constants.iter().any(|entry| entry == name)
                    && !self.code.expressions.iter().any(|(entry, _)| entry == name)
                {
                    return Err(ABI_IDENTITY);
                }
                let resolved = self
                    .abi_item(name, &grammar::Kind::Const)
                    .ok_or(ABI_IDENTITY)?;
                let (_, value) = self.constant(&resolved, 0).ok_or(VALUE_PROOF)?;
                let value = value?;
                let declarations = self.abi_declarations()?;
                let mut matches = declarations
                    .constants
                    .iter()
                    .filter(|(declared, _)| declared == name);
                let (_, declared) = matches.next().ok_or(ABI_IDENTITY)?;
                (matches.next().is_none() && declared.parse::<i128>() == Ok(value))
                    .then_some(value)
                    .ok_or(ABI_IDENTITY)
            }
            Operand::Clause(clause) if clause.name == "size_of" => {
                let name = clause.name_at(0).ok_or(ABI_IDENTITY)?;
                let ty = self.expected_type(file, name).ok_or(ABI_IDENTITY)?;
                let size = match ty {
                    Type::Named(path) => abi::layout(
                        &CType::Named(path),
                        self.abi_declarations()?,
                        self.model(),
                        0,
                    )
                    .map(|(size, _)| size)
                    .map_err(|_| ABI_IDENTITY)?,
                    Type::Struct(path) => self.struct_size(&path)?,
                    _ => return Err(ABI_IDENTITY),
                };
                i128::try_from(size).map_err(|_| ABI_IDENTITY)
            }
            _ => Err(VALUE_PROOF),
        }
    }

    fn abi_declarations(&self) -> Result<&abi::Declarations, &'static str> {
        self.declarations
            .get_or_init(|| {
                let declarations = abi::row_declarations(
                    self.abi_files()
                        .map(|file| (file.path.as_path(), file.tokens.as_slice())),
                    self.target,
                )
                .map_err(|_| ABI_IDENTITY)?;
                // The shared layout uses unqualified names inside this view.
                let mut names = BTreeSet::new();
                for structure in &declarations.structs {
                    let selected = self
                        .abi_item(&structure.name, &grammar::Kind::Struct(Shape::Braced))
                        .ok_or(ABI_IDENTITY)?;
                    self.resolved_type(selected, 0).ok_or(ABI_IDENTITY)?;
                    if !names.insert(&structure.name) {
                        return Err(ABI_IDENTITY);
                    }
                }
                if !declarations
                    .aliases
                    .iter()
                    .all(|(name, _)| names.insert(name))
                {
                    return Err(ABI_IDENTITY);
                }
                Ok(declarations)
            })
            .as_ref()
            .map_err(|reason| *reason)
    }

    fn abi_struct(&self, path: &str) -> Result<(&abi::Declarations, &abi::Struct), &'static str> {
        let declarations = self.abi_declarations()?;
        let name = path.rsplit("::").next().ok_or(ABI_IDENTITY)?;
        let selected = self
            .abi_item(name, &grammar::Kind::Struct(Shape::Braced))
            .ok_or(ABI_IDENTITY)?;
        if selected.path != path {
            return Err(ABI_IDENTITY);
        }
        if !matches!(
            abi::resolve(name, declarations),
            Ok(abi::Resolved::Struct(_))
        ) {
            return Err(ABI_IDENTITY);
        }
        let structure = declarations
            .structs
            .iter()
            .find(|item| item.name == name)
            .ok_or(ABI_IDENTITY)?;
        Ok((declarations, structure))
    }

    fn struct_size(&self, path: &str) -> Result<usize, &'static str> {
        let (declarations, structure) = self.abi_struct(path)?;
        abi::layout(
            &CType::Named(structure.name.clone()),
            declarations,
            self.model(),
            0,
        )
        .map(|(size, _)| size)
        .map_err(|_| ABI_IDENTITY)
    }

    pub(super) fn expected_type(&self, file: &CrateFile, name: &str) -> Option<Type> {
        if name.contains("::") || resolve::PRIMITIVES.contains(&name) {
            return self.named_type(file, name, 0);
        }
        let kind = if self.code.structs.iter().any(|entry| entry == name) {
            grammar::Kind::Struct(Shape::Braced)
        } else if self.code.aliases.iter().any(|entry| entry == name) {
            grammar::Kind::Type
        } else {
            return None;
        };
        let resolved = self.abi_item(name, &kind)?;
        self.resolved_type(resolved, 0)
    }
}
