// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The paths `check-os` binds to the row clauses (ADR 0005, point 2): a
//! path written in a row's file resolves to one canonical path, or it
//! fails. There is no fallback.
//!
//! - **First segment.** `crate`, `super`, `self`, a crate root (`core`,
//!   `std`, `alloc`, bare or after `::`), a name the file's imports bind
//!   (a cfg pair's by the target's side), a child module, a depth-zero
//!   item of the file, or a reserved prelude name. The grammar keeps
//!   these apart; a name that is two of them fails.
//! - **Steps inside the crate.** In a row's file: its depth-zero items,
//!   children and imports (followed, at most 16 hops). In a shared file:
//!   its depth-zero items only; a step through its `use` fails. A module
//!   the target does not compile, an approved-only row's or an unknown
//!   one fails, as does a name defined twice, or both imported and
//!   defined, in its file. Into an item, only an enum's variants.
//! - **External items.** A path from `core`, `std` or `alloc` is kept to
//!   the item; where an identity reads it, it must be on the
//!   external-item list (`listed`), `std` normalized to `core` only for
//!   the list's re-exports.
//! - A qualified path or a turbofish fails.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use super::grammar::{Def, Facts, Shape};

#[cfg(test)]
mod tests;

/// How many imports resolution follows before it gives up.
const HOPS: usize = 16;

/// The crate roots a path may start from.
const ROOTS: &[&str] = &["core", "std", "alloc"];

/// A file's class for the target: a row's own file, under the grammar, or
/// a shared one, read for its depth-zero items only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    Row,
    Shared,
}

/// Why a path does not resolve.
pub(crate) const UNBOUND: &str = "is bound by nothing in the file";
pub(crate) const SHARED_IMPORT: &str = "follows an import of a shared module";
pub(crate) const NOT_COMPILED: &str = "names a module this target does not compile";
pub(crate) const QUALIFIED: &str = "is a qualified path or a turbofish";
pub(crate) const TWICE: &str = "is defined twice in its file";
pub(crate) const TWO_WAYS: &str = "is both imported and defined, or bound two ways, in its file";
pub(crate) const CLOSED: &str = "names a module of a row only approved, or of no row";
pub(crate) const NO_ITEM: &str = "names no item there";
pub(crate) const INTO_ITEM: &str = "enters an item other than an enum";
pub(crate) const TOO_DEEP: &str = "follows more than 16 imports";
pub(crate) const NO_PAIR_SIDE: &str = "is bound by a cfg pair with no side for this target";

/// What a path resolves to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Module(String),
    /// A depth-zero item of the crate's file of `module`.
    Item {
        module: String,
        name: String,
        def: Def,
    },
    Variant(Shape),
    /// An item outside the crate, by its path.
    External,
    Primitive,
}

/// A resolved path: its canonical spelling and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub(crate) path: String,
    pub(crate) target: Target,
}

/// One file's place in resolution.
#[derive(Clone, Copy, Debug)]
struct Entry<'a> {
    facts: &'a Facts,
    class: Class,
}

/// The files of the crate a target compiles, by module path, with their
/// facts and classes: what resolution follows.
#[derive(Debug, Default)]
pub(crate) struct Modules<'a> {
    files: BTreeMap<String, Entry<'a>>,
    /// Modules both `src/<d>.rs` and `src/<d>/mod.rs` give.
    conflicts: BTreeSet<String>,
    /// The modules of rows only approved, which no path may enter.
    closed: BTreeSet<String>,
    target: String,
}

impl<'a> Modules<'a> {
    /// The modules of `files` (each relative to the crate) on `target`;
    /// `closed` names the modules of rows only approved.
    pub(crate) fn new(
        target: &str,
        files: impl IntoIterator<Item = (&'a Path, &'a Facts, Class)>,
        closed: BTreeSet<String>,
    ) -> Self {
        let mut modules = Self {
            target: target.to_owned(),
            closed,
            ..Self::default()
        };
        for (file, facts, class) in files {
            if let Some(module) = module_path(file) {
                if modules.files.contains_key(&module) {
                    modules.conflicts.insert(module.clone());
                }
                modules.files.insert(module, Entry { facts, class });
            }
        }
        modules
    }

    /// What `path`, written in `file`, resolves to.
    pub(crate) fn resolve(&self, path: &str, file: &Path) -> Result<Resolved, String> {
        let fail = |why: &str| Err(format!("`{path}` {why}"));
        if path.contains(['<', '>']) {
            return fail(QUALIFIED);
        }
        let Some(module) = module_path(file) else {
            return fail(NO_ITEM);
        };
        let (rooted, rest) = match path.strip_prefix("::") {
            Some(rest) => (true, rest),
            None => (false, path),
        };
        let segments: Vec<&str> = rest.split("::").collect();
        let Some((first, after)) = segments.split_first() else {
            return fail(NO_ITEM);
        };
        let mut hops = 0;
        let start = if rooted {
            if ROOTS.contains(first) {
                Ok(external(first))
            } else {
                Err(NO_ITEM)
            }
        } else {
            self.first(first, &module, &mut hops)
        };
        let mut current = match start {
            Ok(current) => current,
            Err(why) => return fail(why),
        };
        for segment in after {
            current = match self.step(current, segment, &mut hops) {
                Ok(next) => next,
                Err(why) => return fail(why),
            };
        }
        Ok(current)
    }

    /// The class of `file` on this target, if the target compiles it.
    pub(crate) fn class_of(&self, file: &Path) -> Option<Class> {
        module_path(file)
            .and_then(|module| self.files.get(&module))
            .map(|entry| entry.class)
    }

    /// The class of the file of `module` on this target, if it compiles it.
    pub(crate) fn module_class(&self, module: &str) -> Option<Class> {
        self.files.get(module).map(|entry| entry.class)
    }

    /// Whether `file` imports a name that resolves to `trait_path`.
    pub(crate) fn imports_trait(&self, file: &Path, trait_path: &str) -> bool {
        let Some(entry) = module_path(file).and_then(|module| self.files.get(&module)) else {
            return false;
        };
        entry.facts.imports.iter().any(|import| {
            import.in_effect(&self.target)
                && self
                    .resolve(&import.name, file)
                    .is_ok_and(|resolved| resolved.path == trait_path)
        })
    }

    fn entry(&self, module: &str) -> Result<Entry<'a>, &'static str> {
        let top = module.split("::").next().unwrap_or_default();
        if self.closed.contains(top) {
            return Err(CLOSED);
        }
        if self.conflicts.contains(module) {
            return Err(TWO_WAYS);
        }
        self.files.get(module).copied().ok_or(NOT_COMPILED)
    }

    /// The first segment `name` of a path written in `module`'s file.
    fn first(&self, name: &str, module: &str, hops: &mut usize) -> Result<Resolved, &'static str> {
        match name {
            "crate" => return Ok(module_target("")),
            "self" => return Ok(module_target(module)),
            "super" => return parent(module).map(module_target).ok_or(NO_ITEM),
            root if ROOTS.contains(&root) => return Ok(external(root)),
            _ => {}
        }
        let entry = self.entry(module)?;
        let bound = self.import_of(entry, name, module, hops)?;
        let defined = entry.facts.defined.get(name);
        let prelude = prelude(name);
        let ways = usize::from(bound.is_some())
            + usize::from(defined.is_some())
            + usize::from(prelude.is_some());
        if ways > 1 {
            return Err(TWO_WAYS);
        }
        if let Some(resolved) = bound {
            return Ok(resolved);
        }
        if let Some(defs) = defined {
            return item(module, name, defs);
        }
        prelude.ok_or(UNBOUND)
    }

    /// The import of `name` in effect in a row's file, followed.
    fn import_of(
        &self,
        entry: Entry<'_>,
        name: &str,
        module: &str,
        hops: &mut usize,
    ) -> Result<Option<Resolved>, &'static str> {
        if entry.class != Class::Row {
            return Ok(None);
        }
        let bound: Vec<_> = entry
            .facts
            .imports
            .iter()
            .filter(|import| import.name == name)
            .collect();
        if bound.is_empty() {
            return Ok(None);
        }
        let mut effective = bound.iter().filter(|import| import.in_effect(&self.target));
        let Some(import) = effective.next() else {
            return Err(NO_PAIR_SIDE);
        };
        if effective.next().is_some() {
            return Err(TWO_WAYS);
        }
        *hops += 1;
        if *hops > HOPS {
            return Err(TOO_DEEP);
        }
        let (first, rest) = import.path.split_first().ok_or(NO_ITEM)?;
        let mut current = match first.as_str() {
            "crate" => module_target(""),
            "super" => parent(module).map(module_target).ok_or(NO_ITEM)?,
            root if ROOTS.contains(&root) => external(root),
            child => match entry.facts.defined.get(child).map(Vec::as_slice) {
                Some([Def::Mod]) => module_target(&within(module, child)),
                Some([_, _, ..]) => return Err(TWICE),
                _ => return Err(NO_ITEM),
            },
        };
        for segment in rest {
            current = self.step(current, segment, hops)?;
        }
        Ok(Some(current))
    }

    /// One more segment after `current`.
    fn step(
        &self,
        current: Resolved,
        segment: &str,
        hops: &mut usize,
    ) -> Result<Resolved, &'static str> {
        match current.target {
            Target::Module(module) => {
                let entry = self.entry(&module)?;
                let bound = self.import_of(entry, segment, &module, hops)?;
                let defined = entry.facts.defined.get(segment);
                match (bound, defined) {
                    (Some(_), Some(_)) => Err(TWO_WAYS),
                    (Some(resolved), None) => Ok(resolved),
                    (None, Some(defs)) => item(&module, segment, defs),
                    (None, None)
                        if entry.class == Class::Shared
                            && entry.facts.use_names.contains(segment) =>
                    {
                        Err(SHARED_IMPORT)
                    }
                    (None, None) => Err(NO_ITEM),
                }
            }
            Target::Item {
                def: Def::Enum(variants),
                ..
            } => variants
                .get(segment)
                .map(|shape| Resolved {
                    path: format!("{}::{segment}", current.path),
                    target: Target::Variant(*shape),
                })
                .ok_or(NO_ITEM),
            Target::External => Ok(external(&format!("{}::{segment}", current.path))),
            Target::Item { .. } | Target::Variant(_) | Target::Primitive => Err(INTO_ITEM),
        }
    }
}

fn module_target(module: &str) -> Resolved {
    Resolved {
        path: within("crate", module),
        target: Target::Module(module.to_owned()),
    }
}

fn external(path: &str) -> Resolved {
    Resolved {
        path: normal(path),
        target: Target::External,
    }
}

/// The item `name` of `module`'s file, defined there by `defs`.
fn item(module: &str, name: &str, defs: &[Def]) -> Result<Resolved, &'static str> {
    match defs {
        [Def::Mod] => Ok(module_target(&within(module, name))),
        [def] => Ok(Resolved {
            path: format!("{}::{name}", within("crate", module)),
            target: Target::Item {
                module: module.to_owned(),
                name: name.to_owned(),
                def: def.clone(),
            },
        }),
        _ => Err(TWICE),
    }
}

/// The module above `module`, `None` at the crate root.
fn parent(module: &str) -> Option<&str> {
    if module.is_empty() {
        return None;
    }
    Some(module.rsplit_once("::").map_or("", |(parent, _)| parent))
}

fn within(base: &str, name: &str) -> String {
    if name.is_empty() {
        base.to_owned()
    } else if base.is_empty() {
        name.to_owned()
    } else {
        format!("{base}::{name}")
    }
}

/// The reserved prelude names, each with its path.
pub(crate) const PRELUDE: &[(&str, &str)] = &[
    ("Some", "core::option::Option::Some"),
    ("None", "core::option::Option::None"),
    ("Ok", "core::result::Result::Ok"),
    ("Err", "core::result::Result::Err"),
    ("Option", "core::option::Option"),
    ("Result", "core::result::Result"),
    ("Send", "core::marker::Send"),
    ("Sync", "core::marker::Sync"),
    ("Copy", "core::marker::Copy"),
    ("Drop", "core::ops::Drop"),
    ("Clone", "core::clone::Clone"),
    ("Default", "core::default::Default"),
    ("PartialEq", "core::cmp::PartialEq"),
    ("Eq", "core::cmp::Eq"),
    ("size_of", "core::mem::size_of"),
];

/// The primitive types.
pub(crate) const PRIMITIVES: &[&str] = &[
    "u8", "u16", "u32", "u64", "u128", "i8", "i16", "i32", "i64", "i128", "usize", "isize", "bool",
    "char", "f32", "f64", "str",
];

fn prelude(name: &str) -> Option<Resolved> {
    if PRIMITIVES.contains(&name) {
        return Some(Resolved {
            path: name.to_owned(),
            target: Target::Primitive,
        });
    }
    PRELUDE
        .iter()
        .find(|(prelude, _)| *prelude == name)
        .map(|(_, path)| external(path))
}

/// What an entry of the external-item list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Listed {
    Function,
    /// A trait an impl may name.
    ImplTrait,
    /// A trait a method entry needs in scope.
    Trait,
    Type,
    Variant(Shape),
    /// A trait's method on a type, which needs the trait imported.
    Method(&'static str),
}

/// The compiler fence's canonical path for call binding.
pub(super) const COMPILER_FENCE: &str = "core::sync::atomic::compiler_fence";

/// The external-item list: what a path outside the crate may resolve to
/// where an identity, an impl's trait or a pattern reads it.
const LIST: &[(&str, Listed)] = &[
    ("core::ptr::write_volatile", Listed::Function),
    ("core::ptr::read_unaligned", Listed::Function),
    (COMPILER_FENCE, Listed::Function),
    ("core::sync::atomic::Ordering", Listed::Type),
    (
        "core::sync::atomic::Ordering::Relaxed",
        Listed::Variant(Shape::Unit),
    ),
    (
        "core::sync::atomic::Ordering::Release",
        Listed::Variant(Shape::Unit),
    ),
    (
        "core::sync::atomic::Ordering::Acquire",
        Listed::Variant(Shape::Unit),
    ),
    (
        "core::sync::atomic::Ordering::AcqRel",
        Listed::Variant(Shape::Unit),
    ),
    (
        "core::sync::atomic::Ordering::SeqCst",
        Listed::Variant(Shape::Unit),
    ),
    ("core::mem::size_of", Listed::Function),
    ("core::marker::Send", Listed::ImplTrait),
    ("core::marker::Sync", Listed::ImplTrait),
    ("core::marker::Copy", Listed::ImplTrait),
    ("core::ops::Drop", Listed::ImplTrait),
    ("core::clone::Clone", Listed::ImplTrait),
    ("core::default::Default", Listed::ImplTrait),
    ("core::cmp::PartialEq", Listed::ImplTrait),
    ("core::cmp::Eq", Listed::ImplTrait),
    ("core::hash::Hash", Listed::ImplTrait),
    ("core::fmt::Debug", Listed::ImplTrait),
    ("core::fmt::Display", Listed::ImplTrait),
    ("std::os::fd::FromRawFd", Listed::Trait),
    ("std::os::windows::io::FromRawHandle", Listed::Trait),
    ("core::ffi::c_char", Listed::Type),
    ("core::ffi::c_schar", Listed::Type),
    ("core::ffi::c_uchar", Listed::Type),
    ("core::ffi::c_short", Listed::Type),
    ("core::ffi::c_ushort", Listed::Type),
    ("core::ffi::c_int", Listed::Type),
    ("core::ffi::c_uint", Listed::Type),
    ("core::ffi::c_long", Listed::Type),
    ("core::ffi::c_ulong", Listed::Type),
    ("core::ffi::c_longlong", Listed::Type),
    ("core::ffi::c_ulonglong", Listed::Type),
    ("core::ffi::c_void", Listed::Type),
    (
        "std::os::fd::OwnedFd::from_raw_fd",
        Listed::Method("std::os::fd::FromRawFd"),
    ),
    (
        "std::os::windows::io::OwnedHandle::from_raw_handle",
        Listed::Method("std::os::windows::io::FromRawHandle"),
    ),
    ("core::option::Option::Some", Listed::Variant(Shape::Tuple)),
    ("core::option::Option::None", Listed::Variant(Shape::Unit)),
    ("core::result::Result::Ok", Listed::Variant(Shape::Tuple)),
    ("core::result::Result::Err", Listed::Variant(Shape::Tuple)),
];

/// The list's entry for `path`, if it has one.
pub(crate) fn listed(path: &str) -> Option<Listed> {
    let path = normal(path);
    LIST.iter()
        .find(|(entry, _)| *entry == path)
        .map(|(_, listed)| *listed)
}

/// The modules `std` re-exports from `core` that the list names by their
/// `core` path.
const RE_EXPORTS: &[&str] = &["fmt", "hash", "cmp"];

/// A path written in a clause or resolved outside the crate, normalized
/// as the list is: a leading `::` dropped, and `std::fmt`, `std::hash` and
/// `std::cmp` read as `core`'s.
pub(crate) fn normal(path: &str) -> String {
    let path = path.strip_prefix("::").unwrap_or(path);
    if let Some(rest) = path.strip_prefix("std::") {
        let module = rest.split("::").next().unwrap_or_default();
        if RE_EXPORTS.contains(&module) {
            return format!("core::{rest}");
        }
    }
    path.to_owned()
}

/// The module path of a file of the crate: `src/linux_udp6/abi.rs` is
/// `linux_udp6::abi`, `src/<d>/mod.rs` is `<d>`, `src/lib.rs` the crate
/// root (empty).
pub(crate) fn module_path(file: &Path) -> Option<String> {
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
    let root = parts.is_empty() && stem == "lib";
    let directory = stem == "mod" && !parts.is_empty();
    if !root && !directory {
        parts.push(stem.to_owned());
    }
    Some(parts.join("::"))
}
