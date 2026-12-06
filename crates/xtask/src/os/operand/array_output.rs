// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The closed array-return transfer from one helper into a governed call.

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

use super::{
    Call, Fact, Fault, Initializer, Reader, TYPE_WITNESS, Type, Values, bindings, is_name, method,
    object_parts, plain_function, plain_path, return_body, word,
};
use crate::os::CrateFile;
use crate::os::grammar::{self, Item, Span};
use crate::os::resolve::{Class, Resolved};
use crate::rust_source::{Token, closing, punct, punct_pair};

pub(crate) const OUTPUT_FORM: &str = "array helper output binding is outside the admitted form";
pub(crate) const HELPER_BODY: &str = "array helper body is outside the admitted form";
pub(crate) const EXTRA_CALL: &str = "array helper has an extra caller";
pub(crate) const INDIRECT_USE: &str = "array helper has an indirect or unresolved use";

const LONG: &str = "core::ffi::c_long";
const OPTION: &str = "core::option::Option";
const SOME: &str = "core::option::Option::Some";

pub(super) struct Output {
    names: [usize; 6],
    values: [Values; 6],
}

impl Output {
    pub(super) fn fact(&self, binding: usize) -> Option<Fact> {
        let position = self.names.iter().position(|&at| at == binding)?;
        Some(Fact {
            ty: Type::Named(LONG.to_owned()),
            values: self.values.get(position)?.clone(),
            proof: "array helper output",
        })
    }
}

struct Transfer {
    names: [usize; 6],
    path: String,
    callee: usize,
    operand: usize,
}

impl Reader<'_, '_> {
    pub(super) fn array_operand<'a>(
        &'a self,
        call: &Call<'a>,
        span: Span,
        outputs: &mut BTreeMap<usize, Output>,
    ) -> Option<Result<Fact, (&'a CrateFile, Fault)>> {
        let (name, binding, index, statement) = call.pattern_binding(span)?;
        Some((|| {
            let output = match outputs.entry(index) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => entry.insert(self.array_output(call, statement)?),
            };
            let missing = || (call.file, Fault::at(span.0, TYPE_WITNESS));
            let mut fact = output.fact(binding).ok_or_else(missing)?;
            let scalar = self.scalar(&fact.ty).ok_or_else(missing)?;
            self.refusals(call, span.0, (name, statement.1, index), scalar, &mut fact)
                .map_err(|fault| (call.file, fault))?;
            Ok(fact)
        })())
    }

    /// Read the whole let-else, the helper it resolves to, and the helper's
    /// complete use set on this target before transferring any facts.
    fn array_output<'a>(
        &'a self,
        call: &Call<'a>,
        statement: Span,
    ) -> Result<Output, (&'a CrateFile, Fault)> {
        let file = call.file;
        let Transfer {
            names,
            path,
            callee,
            operand,
        } = self
            .array_binding(call, statement)
            .map_err(|fault| (file, fault))?;
        let fail = || (file, Fault::at(callee, OUTPUT_FORM));
        let resolved = self
            .modules
            .resolve(&path, &file.path)
            .map_err(|_| fail())?;
        let (_, helper) = self
            .declaration(&resolved)
            .filter(|(defined, _)| defined.path == file.path)
            .ok_or_else(fail)?;
        let values = self
            .array_body(file, helper)
            .map_err(|fault| (file, fault))?;
        self.sole_array_use(file, callee, &resolved)?;
        let (open, _) = call.function.body.ok_or_else(fail)?;
        let param = word(&file.tokens, operand).ok_or_else(fail)?;
        call.uses_in(param, (open + 1, call.span.end), &BTreeSet::from([operand]))
            .map_err(|fault| (file, fault))?;
        Ok(Output { names, values })
    }

    fn array_binding(&self, call: &Call<'_>, (start, end): Span) -> Result<Transfer, Fault> {
        let file = call.file;
        let tokens = &file.tokens;
        let parse = || {
            let (some, open) = plain_path(tokens, start + 1)?;
            let close = closing(tokens, open)?;
            let array = sole_argument(tokens, open)?;
            let parts = array_parts(tokens, array)?;
            let names = parts.map(|(first, _)| first);
            if !self.path_is(file, &some, SOME)
                || parts.iter().any(|&(first, last)| {
                    last != first + 1
                        || !is_name(tokens, first)
                        || word(tokens, first).is_none_or(|name| call.bindings(name) != [first])
                })
                || punct(tokens.get(close + 1)) != Some('=')
            {
                return None;
            }
            let callee = close + 2;
            let (path, arguments) = plain_path(tokens, callee)?;
            if !path.contains("::") && !call.bindings(&path).is_empty() {
                return None;
            }
            let (operand, last) = sole_argument(tokens, arguments)?;
            let param = Self::byte_slice_parameter(file, call.function)?;
            let name = word(tokens, param)?;
            let otherwise = closing(tokens, arguments)? + 1;
            if last != operand + 1
                || word(tokens, operand) != Some(name)
                || call.bindings(name) != [param]
                || word(tokens, otherwise) != Some("else")
                || return_body(tokens, otherwise + 1)? + 2 != end
                || punct(tokens.get(end - 1)) != Some(';')
                || !literal_free(tokens, (start, otherwise + 2))
                || tokens.get(end - 1)?.after_literal
            {
                return None;
            }
            Some(Transfer {
                names,
                path,
                callee,
                operand,
            })
        };
        parse().ok_or_else(|| Fault::at(start, OUTPUT_FORM))
    }

    fn array_body(&self, file: &CrateFile, helper: &Item) -> Result<[Values; 6], Fault> {
        let fail = || Fault::at(helper.keyword, HELPER_BODY);
        let tokens = &file.tokens;
        let (open, close) = helper.body.ok_or_else(fail)?;
        let (_, params_end) = helper.params.ok_or_else(fail)?;
        let param = Self::byte_slice_parameter(file, helper).ok_or_else(fail)?;
        let name = word(tokens, param).ok_or_else(fail)?;
        if !plain_function(file, helper)
            || helper.vis != grammar::Vis::Private
            || !super::unconditional(file, &helper.attrs)
            || !self.array_return_type(file, (params_end + 1, open))
            || !literal_free(tokens, (open, close + 1))
        {
            return Err(fail());
        }

        let (address, first, next) = helper_local(tokens, open + 1, close).ok_or_else(fail)?;
        let (length, second, tail) = helper_local(tokens, next, close).ok_or_else(fail)?;
        let (some, arguments) = plain_path(tokens, tail).ok_or_else(fail)?;
        let array = sole_argument(tokens, arguments).ok_or_else(fail)?;
        let [a, l, c2, c3, c4, c5] = array_parts(tokens, array).ok_or_else(fail)?;
        let address_name = word(tokens, address).ok_or_else(fail)?;
        let length_name = word(tokens, length).ok_or_else(fail)?;
        if closing(tokens, arguments) != Some(close - 1)
            || !self.path_is(file, &some, SOME)
            || a.1 != a.0 + 1
            || word(tokens, a.0) != Some(address_name)
            || l.1 != l.0 + 1
            || word(tokens, l.0) != Some(length_name)
            || bindings(file, helper, name) != [param]
            || bindings(file, helper, address_name) != [address]
            || bindings(file, helper, length_name) != [length]
            || !self.array_conversion(
                file,
                first,
                name,
                "from_ne_bytes",
                &["as_mut_ptr", "expose_provenance", "to_ne_bytes"],
            )
            || !self.array_conversion(file, second, name, "try_from", &["len"])
        {
            return Err(fail());
        }

        let scalar = self
            .scalar(&Type::Named(LONG.to_owned()))
            .ok_or_else(fail)?;
        let value = |span: Span| {
            let atom = tokens.get(span.0..span.1).ok_or_else(fail)?;
            self.integer_atom(file, atom, scalar, 0)
                .map(Values::exact)
                .map_err(|_| Fault::at(span.0, HELPER_BODY))
        };
        Ok([
            Values::Unknown,
            Values::Unknown,
            value(c2)?,
            value(c3)?,
            value(c4)?,
            value(c5)?,
        ])
    }

    fn path_is(&self, file: &CrateFile, path: &str, wanted: &str) -> bool {
        self.modules
            .resolve(path, &file.path)
            .is_ok_and(|found| found.path == wanted)
    }

    fn byte_slice_parameter(file: &CrateFile, function: &Item) -> Option<usize> {
        let (open, _) = function.params?;
        let &[(name, end)] = file.grammar.parameter_spans.get(&open)?.as_slice() else {
            return None;
        };
        let tokens = &file.tokens;
        (end == name + 7
            && is_name(tokens, name)
            && punct(tokens.get(name + 1)) == Some(':')
            && punct(tokens.get(name + 2)) == Some('&')
            && word(tokens, name + 3) == Some("mut")
            && punct(tokens.get(name + 4)) == Some('[')
            && word(tokens, name + 5) == Some("u8")
            && punct(tokens.get(name + 6)) == Some(']')
            && literal_free(tokens, (name, end + 1)))
        .then_some(name)
    }

    fn array_return_type(&self, file: &CrateFile, (start, end): Span) -> bool {
        let tokens = &file.tokens;
        let read = || {
            let (option, angle) = plain_path(tokens, start + 2)?;
            let open = angle + 1;
            let close = closing(tokens, open)?;
            let semi = grammar::first_at_depth(tokens, open + 1, close, &[';'])?;
            let greater = close + 1 + usize::from(punct(tokens.get(close + 1)) == Some(','));
            let ty = self.read_type(file, (open + 1, semi), 0)?;
            Some(
                punct_pair(tokens, start, '-', '>')
                    && self.path_is(file, &option, OPTION)
                    && punct(tokens.get(angle)) == Some('<')
                    && punct(tokens.get(open)) == Some('[')
                    && close == semi + 2
                    && word(tokens, semi + 1) == Some("6")
                    && greater + 1 == end
                    && punct(tokens.get(greater)) == Some('>')
                    && ty == Type::Named(LONG.to_owned())
                    && literal_free(tokens, (start, end)),
            )
        };
        read() == Some(true)
    }

    /// The two landed conversions on a byte slice, including their entire
    /// suffix and a resolved `c_long` receiver.
    fn array_conversion(
        &self,
        file: &CrateFile,
        (start, end): Span,
        param: &str,
        conversion: &str,
        methods: &[&str],
    ) -> bool {
        let tokens = &file.tokens;
        let read = || {
            let (path, open) = plain_path(tokens, start)?;
            let (receiver, name) = path.rsplit_once("::")?;
            let (first, last) = sole_argument(tokens, open)?;
            let close = closing(tokens, open)?;
            let suffix = tokens.get(close + 1..end)?;
            let chain = tokens.get(first + 1..last)?;
            let suffix_matches = if conversion == "try_from" {
                let (ok, question) = suffix.split_last().map(|(question, ok)| (ok, question))?;
                method(ok, "ok") && punct(Some(question)) == Some('?')
            } else {
                suffix.is_empty()
            };
            Some(
                name == conversion
                    && self.named_type(file, receiver, 0)? == Type::Named(LONG.to_owned())
                    && word(tokens, first) == Some(param)
                    && chain.len() == 4 * methods.len()
                    && chain
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(methods)
                        .all(|(tokens, name)| method(tokens, name))
                    && suffix_matches,
            )
        };
        read() == Some(true)
    }

    fn sole_array_use(
        &self,
        defining: &CrateFile,
        caller: usize,
        helper: &Resolved,
    ) -> Result<(), (&CrateFile, Fault)> {
        let name = helper.path.rsplit("::").next().unwrap_or(&helper.path);
        for &file in self.files {
            if self.modules.class_of(&file.path) != Some(Class::Row) {
                if let Some(&(_, at)) = file.scan.words.get(name).and_then(|uses| uses.first()) {
                    return Err((file, Fault::at(at, INDIRECT_USE)));
                }
                continue;
            }
            for import in &file.scan.facts.imports {
                if import.name == name
                    && import.in_effect(self.target)
                    && !self
                        .modules
                        .resolve(&import.name, &file.path)
                        .is_ok_and(|found| found != *helper)
                {
                    let at = file
                        .scan
                        .words
                        .get(name)
                        .into_iter()
                        .flatten()
                        .find(|&&(line, _)| line == import.line)
                        .map_or(0, |&(_, at)| at);
                    return Err((file, Fault::at(at, INDIRECT_USE)));
                }
            }
            for usage in &file.scan.uses {
                let at = usage.callee.0;
                if usage.path.rsplit("::").next() != Some(name)
                    || (file.path == defining.path && at == caller)
                    || file.grammar.binding_spans.contains(&at)
                {
                    continue;
                }
                match self.modules.resolve(&usage.path, &file.path) {
                    Ok(found) if found != *helper => {}
                    Ok(_) if usage.called => return Err((file, Fault::at(at, EXTRA_CALL))),
                    _ => return Err((file, Fault::at(at, INDIRECT_USE))),
                }
            }
        }
        Ok(())
    }
}

fn literal_free(tokens: &[Token], (start, end): Span) -> bool {
    tokens
        .get(start..end)
        .is_some_and(|tokens| tokens.iter().all(|token| !token.after_literal))
}

fn sole_argument(tokens: &[Token], open: usize) -> Option<Span> {
    if punct(tokens.get(open)) != Some('(') {
        return None;
    }
    let [argument] = object_parts(tokens, open + 1, closing(tokens, open)?)?
        .try_into()
        .ok()?;
    Some(argument)
}

fn array_parts(tokens: &[Token], (start, end): Span) -> Option<[Span; 6]> {
    let close = closing(tokens, start)?;
    if punct(tokens.get(start)) != Some('[') || close + 1 != end {
        return None;
    }
    object_parts(tokens, start + 1, close)?.try_into().ok()
}

fn helper_local(tokens: &[Token], start: usize, close: usize) -> Option<(usize, Span, usize)> {
    let end = grammar::first_at_depth(tokens, start, close, &[';'])? + 1;
    let name = start + 1;
    if word(tokens, start) != Some("let") || !is_name(tokens, name) {
        return None;
    }
    let init = Initializer::read(tokens, name, end)?;
    init.ty.is_none().then_some((name, init.expr, end))
}
