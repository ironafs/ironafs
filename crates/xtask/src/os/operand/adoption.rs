// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source edges that deliver the actual descriptor to a private adopter.

use super::{
    Call, CallFailures, CheckedCall, Fault, Reader, Refusal, Type, Values, bindings, enclosing,
    is_name, literal_free, path_at, plain_function, statement_end, strip_attributes, word,
};
use crate::os::CrateFile;
use crate::os::binding::{Kind, Observed};
use crate::os::contract::Clause;
use crate::os::grammar::{self, Def, Span};
use crate::os::resolve::{Resolved, Target};
use crate::os::scan::{self, CallSpan};
use crate::rust_source::{punct, punct_pair};
use std::collections::BTreeSet;

const OWNER: &str = "std::os::fd::OwnedFd";
const ADOPT: &str = "std::os::fd::OwnedFd::from_raw_fd";
const DESCRIPTOR: &str = "core::ffi::c_int";
pub(crate) const ADOPTER: &str = "adoption is outside the admitted descriptor helper form";
pub(crate) const PRODUCER: &str = "origin is outside the admitted guarded producer form";
pub(crate) const GUARD: &str = "producer has no immediate outer refusal";
pub(crate) const OTHER_GUARD: &str = "producer refusal guards a different binding";
pub(crate) const BOUND: &str = "producer refusal does not prove the required bound";
pub(crate) const OTHER_ADOPTER: &str = "guarded producer forwards to a different adopter";
pub(crate) const REVIEW_ORIGIN: &str = "reviewed origin is outside the admitted fdpass form";
pub(crate) const FORWARD: &str = "guarded producer does not forward its bound result";
pub(crate) const HANDOFF: &str = "reviewed adopter has no admitted receive_fd handoff";
pub(crate) const EXTRA_GUARDED: &str = "guarded adopter has an extra caller";
pub(crate) const INDIRECT_GUARDED: &str = "guarded adopter has an indirect or unresolved use";
pub(crate) const EXTRA_REVIEWED: &str = "reviewed adopter has an extra caller";
pub(crate) const INDIRECT_REVIEWED: &str = "reviewed adopter has an indirect or unresolved use";

type Sites<'a> = [(&'a Observed<'a>, (Kind, String))];

impl Reader<'_, '_> {
    pub(in crate::os) fn adoption(
        &self,
        site: &CheckedCall<'_>,
        term: &Clause,
        origins: &[&Clause],
        sites: &Sites<'_>,
    ) -> Result<(), CallFailures> {
        let call = &site.call;
        let problem = |file: &CrateFile, fault: Fault| CallFailures {
            excluded: fault.reason == OTHER_ADOPTER,
            problems: vec![format!(
                "{} origin for `{term}` at {}: {}",
                site.label,
                file.location(fault.at),
                fault.reason
            )],
        };
        let helper = self
            .adopter(site, term)
            .ok_or_else(|| problem(call.file, Fault::at(call.span.callee.0, ADOPTER)))?;
        let mut callers = BTreeSet::new();
        if let [origin] = origins
            && origin.name == "reviewed"
        {
            if origin.operands.len() != 1
                || origin.name_at(0) != Some("fdpass_message_and_adoption")
            {
                return Err(problem(
                    call.file,
                    Fault::at(call.span.callee.0, REVIEW_ORIGIN),
                ));
            }
            let edge = self
                .reviewed_handoff(call.file, &helper)
                .ok_or_else(|| problem(call.file, Fault::at(call.function.keyword, HANDOFF)))?;
            callers.insert(edge);
            return self
                .helper_uses(
                    call.file,
                    &callers,
                    &helper,
                    EXTRA_REVIEWED,
                    INDIRECT_REVIEWED,
                )
                .map_err(|(file, fault)| problem(file, fault));
        }
        for origin in origins {
            let Some(producer) = origin
                .name_at(0)
                .filter(|_| origin.name == "guarded_return")
            else {
                return Err(problem(call.file, Fault::at(call.span.callee.0, PRODUCER)));
            };
            let mut found = false;
            for (observed, (kind, operation)) in sites {
                if *kind != Kind::Call || operation != producer {
                    continue;
                }
                let file = self
                    .source(observed.file)
                    .ok_or_else(|| problem(call.file, Fault::at(call.span.callee.0, PRODUCER)))?;
                let edge = self
                    .guarded_edge(file, observed.site, origin, &helper)
                    .map_err(|fault| problem(file, fault))?;
                if !callers.insert(edge) {
                    return Err(problem(file, Fault::at(edge, PRODUCER)));
                }
                found = true;
            }
            if !found {
                return Err(problem(call.file, Fault::at(call.span.callee.0, PRODUCER)));
            }
        }
        self.helper_uses(
            call.file,
            &callers,
            &helper,
            EXTRA_GUARDED,
            INDIRECT_GUARDED,
        )
        .map_err(|(file, fault)| problem(file, fault))
    }

    fn adopter(&self, site: &CheckedCall<'_>, term: &Clause) -> Option<Resolved> {
        let call = &site.call;
        let file = call.file;
        let (open, close) = call.function.body?;
        let (params, after_params) = call.function.params?;
        let &[(parameter, _)] = file.grammar.parameter_spans.get(&params)?.as_slice() else {
            return None;
        };
        let &[argument] = call.span.arguments.as_slice() else {
            return None;
        };
        let name = word(&file.tokens, parameter)?;
        let signature = (term.name_at(0) == Some(ADOPT) && term.name_at(2) == Some(OWNER))
            && self.return_path(file, (after_params + 1, open))?.path == OWNER
            && self.read_type(file, call.parameter(parameter)?, 0)?
                == Type::Named(DESCRIPTOR.to_owned());
        let tail = call.before.is_empty() && call.span.end + 1 == close;
        let operand = argument.1 == argument.0 + 1
            && word(&file.tokens, argument.0) == Some(name)
            && call.bindings(name) == [parameter];
        if !signature || !tail || !operand {
            return None;
        }
        let helper = self
            .modules
            .resolve(call.function.name.as_deref()?, &file.path)
            .ok()?;
        matches!(helper.target, Target::Item { def: Def::Fn, .. }).then_some(helper)
    }

    fn return_path(&self, file: &CrateFile, (start, end): Span) -> Option<Resolved> {
        if !punct_pair(&file.tokens, start, '-', '>') {
            return None;
        }
        let name = path_at(&file.tokens, (start + 2, end))?;
        self.modules.resolve(&name, &file.path).ok()
    }

    fn descriptor_result(&self, file: &CrateFile, span: &CallSpan) -> Option<()> {
        let path = path_at(&file.tokens, span.callee)?;
        let resolved = self.modules.resolve(&path, &file.path).ok()?;
        let Target::Item {
            module,
            name,
            def: Def::ExternFn,
        } = resolved.target
        else {
            return None;
        };
        let file = self.file_in(&module)?;
        let declaration = file
            .scan
            .facts
            .parsed
            .items
            .iter()
            .filter(|item| item.kind == grammar::Kind::ExternBlock)
            .filter_map(|item| item.body)
            .flat_map(|(open, close)| grammar::items(&file.tokens, open + 1, close).items)
            .find(|item| item.name.as_deref() == Some(&name))?;
        let (_, params) = declaration.params?;
        let ty = self.return_path(file, (params + 1, declaration.end.checked_sub(1)?))?;
        (self.resolved_type(ty, 0)? == Type::Named(DESCRIPTOR.to_owned())).then_some(())
    }

    fn guarded_edge(
        &self,
        file: &CrateFile,
        site: &scan::Site,
        origin: &Clause,
        helper: &Resolved,
    ) -> Result<usize, Fault> {
        let fail = || Fault::at(site.at, PRODUCER);
        let Target::Item { module, .. } = &helper.target else {
            return Err(fail());
        };
        let (_, predicate) = origin
            .name_at(0)
            .zip(origin.clause_at(1))
            .ok_or_else(fail)?;
        if self
            .file_in(module)
            .is_none_or(|source| source.path != file.path)
            || predicate.name != "at_least"
            || predicate.operands.len() != 1
            || predicate.number_at(0) != Some(0)
        {
            return Err(fail());
        }
        let span = site.call.as_ref().ok_or_else(fail)?;
        let function = enclosing(file, site.at).ok_or_else(fail)?;
        let call = Call::read(file, function, site.at, span).ok_or_else(fail)?;
        self.descriptor_result(file, span).ok_or_else(fail)?;
        let tokens = &file.tokens;
        let keyword = site.at.checked_sub(3).ok_or_else(fail)?;
        let binding = keyword + 1;
        let name = word(tokens, binding)
            .filter(|_| is_name(tokens, binding))
            .ok_or_else(fail)?;
        if word(tokens, keyword) != Some("let")
            || call.bindings(name) != [binding]
            || punct(tokens.get(span.end + 1)) != Some(';')
        {
            return Err(fail());
        }
        let (_, close) = function.body.ok_or_else(fail)?;
        let guard = strip_attributes(tokens, span.end + 2, close)
            .ok_or_else(|| Fault::at(span.end + 2, GUARD))?;
        let next = statement_end(tokens, guard, close).ok_or_else(|| Fault::at(guard, GUARD))?;
        let refusal =
            Refusal::read(tokens, (guard, next)).ok_or_else(|| Fault::at(guard, GUARD))?;
        if name != refusal.name {
            return Err(Fault::at(guard, OTHER_GUARD));
        }
        let scalar = self
            .scalar(&Type::Named(DESCRIPTOR.to_owned()))
            .ok_or_else(fail)?;
        let mut values = Values::Range {
            min: scalar.min,
            max: scalar.max,
        };
        let mut reads = BTreeSet::new();
        for test in &refusal.tests {
            let (min, max) = self
                .complement(&call, test, scalar)
                .map_err(|_| Fault::at(test.at, BOUND))?;
            if !values.narrow(min, max) {
                return Err(Fault::at(test.at, BOUND));
            }
            reads.insert(test.at);
        }
        self.meets_integer(file, predicate, scalar, &values)
            .map_err(|_| Fault::at(guard, BOUND))?;
        let tail = strip_attributes(tokens, next, close).ok_or_else(|| Fault::at(next, FORWARD))?;
        let (edge, operand, destination) = self
            .forwarded_edge(file, (tail, close), name)
            .ok_or_else(|| Fault::at(tail, FORWARD))?;
        reads.insert(operand);
        call.uses_in(name, (binding + 1, close), &reads)?;
        if destination != *helper {
            return Err(Fault::at(edge, OTHER_ADOPTER));
        }
        Ok(edge)
    }

    fn forwarded_edge(
        &self,
        file: &CrateFile,
        tail: Span,
        name: &str,
    ) -> Option<(usize, usize, Resolved)> {
        let function = enclosing(file, tail.0)?;
        let (ok, returned) = sole_call(file, tail)?;
        if !self.path_is(file, &ok, "core::result::Result::Ok")
            || (!ok.contains("::") && !bindings(file, function, &ok).is_empty())
        {
            return None;
        }
        let (path, (start, end)) = sole_call(file, returned)?;
        let destination = self.modules.resolve(&path, &file.path).ok()?;
        let unshadowed = path.contains("::") || bindings(file, function, &path).is_empty();
        (unshadowed
            && matches!(destination.target, Target::Item { def: Def::Fn, .. })
            && start + 1 == end
            && word(&file.tokens, start) == Some(name))
        .then_some((returned.0, start, destination))
    }

    fn reviewed_handoff(&self, file: &CrateFile, helper: &Resolved) -> Option<usize> {
        let function = file.scan.facts.parsed.items.iter().find(|item| {
            item.name.as_deref() == Some("receive_fd") && plain_function(file, item)
        })?;
        let (open, close) = function.body?;
        let tokens = &file.tokens;
        let mut start = open + 1;
        let mut before = Vec::new();
        while start < close {
            let head = strip_attributes(tokens, start, close)?;
            if let Some((path, end)) = scan::plain_path(tokens, head)
                && let Some(call) = scan::direct_call(tokens, (head, end))
                && call.end == close
                && self.modules.resolve(&path, &file.path).is_ok_and(|item| {
                    item.path == "crate::fdpass::accept"
                        && matches!(item.target, Target::Item { def: Def::Fn, .. })
                })
                && literal_free(tokens, (head, close + 1))
                && (path.contains("::") || bindings(file, function, &path).is_empty())
            {
                let &[constant, message, adopter] = call.arguments.as_slice() else {
                    return None;
                };
                let name = path_at(tokens, (constant.0 + 1, constant.1))?;
                let resolved = self.modules.resolve(&name, &file.path).ok()?;
                let received = word(tokens, message.0)?;
                let [binding] = bindings(file, function, received).try_into().ok()?;
                let context = Call {
                    file,
                    function,
                    span: &call,
                    before,
                };
                let (_, statement) = context.local_statement(binding)?;
                let helper_path = path_at(tokens, adopter)?;
                let tail = punct(tokens.get(constant.0)) == Some('&')
                    && matches!(
                        resolved.target,
                        Target::Item {
                            def: Def::Const,
                            ..
                        }
                    )
                    && (name.contains("::") || bindings(file, function, &name).is_empty())
                    && message.0 + 1 == message.1
                    && binding == statement.0 + 1
                    && super::Initializer::read(tokens, binding, statement.1).is_some()
                    && (helper_path.contains("::")
                        || bindings(file, function, &helper_path).is_empty())
                    && self.modules.resolve(&helper_path, &file.path).ok()? == *helper;
                return tail.then_some(adopter.0);
            }
            start = statement_end(tokens, head, close)?;
            before.push((head, start));
        }
        None
    }
}

fn sole_call(file: &CrateFile, (start, end): Span) -> Option<(String, Span)> {
    let (path, callee_end) = scan::plain_path(&file.tokens, start)?;
    let call = scan::direct_call(&file.tokens, (start, callee_end))?;
    let &[argument] = call.arguments.as_slice() else {
        return None;
    };
    (call.end == end && literal_free(&file.tokens, (start, end + 1))).then_some((path, argument))
}
