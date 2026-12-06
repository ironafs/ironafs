// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The closed source grammar of a row's own files (ADR 0005, point 2).

pub(crate) const USE_GLOB: &str = "a glob import: a row's file imports each name by name";
pub(crate) const USE_RENAME: &str = "a renaming import (`as`): a row's file imports each name \
                                     under its own name";
pub(crate) const USE_NESTED: &str = "a nested import group: a row's file groups names one \
                                     level deep only";
pub(crate) const USE_SELF: &str = "`self` in an import: a row's file imports items, not modules \
                                   by `self`";
pub(crate) const USE_SCOPE: &str = "a `use` that is not an item of the file's own scope: a row's \
                                    file imports at file scope only";
pub(crate) const USE_FORM: &str = "an import a row's file may not hold: one of `use crate::..`, \
                                   `use core::..`, `use std::..`, `use alloc::..`, `use super::..` \
                                   or `use <child module>::..`, ending in a name or a group of \
                                   names";
pub(crate) const USE_TWICE: &str = "two imports that bind one name, other than a cfg pair";
pub(crate) const INLINE_MOD: &str = "an inline module (`mod name { .. }`): a row's modules are \
                                     files";
pub(crate) const P1_FORM: &str = "a cfg-gated `mod` or `use` outside the four-item cfg pairs a \
                                  row's file may hold (`miri`, `target_arch`, `target_env`)";
pub(crate) const P1_NAMES: &str = "a cfg pair whose two imports bind different names";
pub(crate) const P1_SITE: &str = "a cfg pair in a file that holds a site";
pub(crate) const CFG_FORM: &str = "a cfg or cfg_attr a row's file may not hold: only `#[cfg(test)] \
                                   mod tests;`, the cfg pairs, and on an item of a file without \
                                   a site `#[cfg_attr(not(miri), expect(dead_code, reason = \
                                   \"..\"))]`";
pub(crate) const CFG_ATTR: &str = "a cfg_attr other than `#[cfg_attr(not(miri), \
                                   expect(dead_code, reason = \"..\"))]`";
pub(crate) const ATTRIBUTE: &str = "an attribute a row's file may not hold: only doc, expect, \
                                    repr, must_use, inline, derive and, on an extern block, link";
pub(crate) const DERIVE: &str = "a derive of anything but Debug, Clone, Copy, PartialEq, Eq, \
                                 Default and Hash";
pub(crate) const LINK_FORM: &str = "a #[link] other than `#[link(name = \"..\")]` or \
                                    `#[link(name = \"..\", kind = \"raw-dylib\" | \"framework\" | \
                                    \"static\")]` on an extern block";
pub(crate) const RAW: &str = "a raw identifier (`r#name`) in a row's file";
pub(crate) const INNER_ITEM: &str = "an item inside a function body or block: a row's file \
                                     declares items at file scope only";
pub(crate) const EXTERN_VIS: &str = "an extern item visible beyond its row's module: private, \
                                     `pub(super)` or `pub(in crate::<row module>..)` only";
pub(crate) const MACRO: &str = "a macro a row's file may not invoke: only `assert!`, `format!` \
                                and `core::mem::offset_of!`";
pub(crate) const ITEM_FORM: &str = "an item a row's file may not hold or this check cannot read \
                                    (a trait, `extern crate`, an item macro)";
pub(crate) const TRAIT_ITEM: &str = "a trait item in a row's file, whose methods could shadow an \
                                     operation";
pub(crate) const IMPL_TRAIT: &str = "an impl of a trait that does not resolve to Drop, Debug, \
                                     Display, Clone, Copy, Default, PartialEq, Eq, Hash, Send or \
                                     Sync";
pub(crate) const RESERVED: &str = "a declared or imported name that is reserved: a primitive \
                                   type, a prelude name, a crate root or a macro of the list";
pub(crate) const BINDING_SHADOWS: &str = "a binding that shadows a value name of the file or a \
                                          reserved name";
pub(crate) const GENERIC_SHADOWS: &str = "a generic parameter that shadows a name of the file \
                                          or a reserved name";
pub(crate) const PATTERN_FORM: &str = "a pattern outside the forms a row's file may use (`_`, \
                                       `()`, a binding, a path, a tuple, a slice, a \
                                       constructor, a literal)";
pub(crate) const PATTERN_ALT: &str = "an alternation outside a constructor's parentheses";
pub(crate) const PATTERN_KIND: &str = "a pattern name or path that resolves to a static, a \
                                       function or the wrong kind of struct or variant";
pub(crate) const MATCH_GUARD: &str = "a match arm with an `if` guard";
pub(crate) const PARAM_FORM: &str = "a parameter other than a `self` form, `name: Type` or \
                                     `_: Type`";
pub(crate) const CLOSURE_POSITION: &str = "a closure, or an or after a block, where this check \
                                           does not read one: closures stand only as a call's \
                                           arguments";
pub(crate) const CLOSURE_FORM: &str = "a `move` or `async` closure, or a closure parameter other \
                                       than `_` or a binding";
pub(crate) const CLOSURE_TYPED: &str = "a closure parameter with a type";
pub(crate) const DEFINED_TWICE: &str = "a name defined twice at file scope";
pub(crate) const IMPORTED_AND_DEFINED: &str = "a name both imported and defined at file scope";
