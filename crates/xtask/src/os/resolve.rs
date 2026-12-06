// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The paths `check-os` binds to the row clauses (ADR 0005, point 2): each
//! path written in a file of the crate made absolute through that file's
//! imports, then followed through the `use` re-exports of the modules it
//! names to the item it stands for (its canonical path). A call, a use and
//! a declaration are matched by canonical path, never by last segment.
//!
//! A path is made absolute from: a crate root (`::core`, `crate`), `self`
//! and `super`, a name the file's imports bind plainly, the crates `core`,
//! `std` and `alloc` and the prelude names `Send`, `Sync` and `size_of`
//! (each only where the file's imports cannot shadow it), or an item of the
//! file's own module. A file with a glob or renaming import, at any depth,
//! resolves no name it does not bind plainly; a name a scoped `use` binds
//! resolves to nothing (`scan::Imports`). What does not resolve is `None`,
//! and its callers fail it.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use super::scan::Imports;

#[cfg(test)]
mod tests;

/// The prelude names a file may use without importing them.
const PRELUDE: &[(&str, &str)] = &[
    ("Send", "core::marker::Send"),
    ("Sync", "core::marker::Sync"),
    ("size_of", "core::mem::size_of"),
];

/// The crates a path may start from.
const CRATES: &[&str] = &["core", "std", "alloc"];

/// How many re-exports canonical resolution follows before it gives up.
const HOPS: usize = 16;

/// The files of the crate a target compiles, by module path, with their
/// imports: what canonical resolution follows re-exports through.
#[derive(Debug, Default)]
pub(crate) struct Modules<'a> {
    files: BTreeMap<String, (&'a Path, &'a Imports)>,
}

impl<'a> Modules<'a> {
    /// The modules of `files` (each relative to the crate).
    pub(crate) fn new(files: impl IntoIterator<Item = (&'a Path, &'a Imports)>) -> Self {
        let mut modules = Self::default();
        for (file, imports) in files {
            if let Some(module) = module_path(file) {
                modules.files.entry(module).or_insert((file, imports));
            }
        }
        modules
    }

    /// The canonical path of `path` written in `file`, or `None` if this
    /// check cannot tell what it stands for.
    pub(crate) fn canonical(&self, path: &str, file: &Path, imports: &Imports) -> Option<String> {
        let first = path.split("::").next()?;
        let mut current = match self.alternative(first, file, imports) {
            Some(chosen) => match path.split_once("::") {
                Some((_, rest)) => format!("{chosen}::{rest}"),
                None => chosen,
            },
            None => absolute(path, file, imports)?,
        };
        for _ in 0..HOPS {
            let Some((module, name)) = current.rsplit_once("::") else {
                return Some(normal(&current));
            };
            let local = module
                .strip_prefix("crate::")
                .or_else(|| (module == "crate").then_some(""));
            let Some((module_file, module_imports)) = local.and_then(|local| self.files.get(local))
            else {
                return Some(normal(&current));
            };
            if let Some(chosen) = self.alternative(name, module_file, module_imports) {
                current = chosen;
                continue;
            }
            match module_imports.names.get(name) {
                Some(Some(bound)) => current = absolute_use(bound, module_file)?,
                Some(None) => return None,
                None if module_imports.opaque => return None,
                None => return Some(normal(&current)),
            }
        }
        None
    }
}

impl Modules<'_> {
    /// For a name `file` binds more than once (`cfg`-gated `use` items),
    /// the absolute path of the one binding whose module this target
    /// compiles; `None` if the name has no such alternatives or not
    /// exactly one is compiled.
    fn alternative(&self, name: &str, file: &Path, imports: &Imports) -> Option<String> {
        let paths = imports.alternatives.get(name)?;
        let mut compiled = paths.iter().filter_map(|path| {
            let path = absolute_use(path, file)?;
            let (module, _) = path.rsplit_once("::")?;
            let local = module.strip_prefix("crate::")?;
            self.files.contains_key(local).then_some(path)
        });
        let one = compiled.next()?;
        compiled.next().is_none().then_some(one)
    }
}

/// A path written in a clause, normalized as resolution normalizes: `std`
/// re-exports `core`'s items, so the two roots compare alike.
pub(crate) fn normal(path: &str) -> String {
    let path = path.strip_prefix("::").unwrap_or(path);
    match path.strip_prefix("std::") {
        Some(rest) => format!("core::{rest}"),
        None => path.to_owned(),
    }
}

/// The absolute path a path written in `file` stands for, before
/// re-exports are followed, or `None` if this check cannot tell.
pub(crate) fn resolve(path: &str, file: &Path, imports: &Imports) -> Option<String> {
    absolute(path, file, imports).map(|path| normal(&path))
}

fn absolute(path: &str, file: &Path, imports: &Imports) -> Option<String> {
    // A qualified path (`<T as Trait>::f`) names an item through a type no
    // import binds.
    if path.contains(['<', '>']) {
        return None;
    }
    if let Some(rooted) = path.strip_prefix("::") {
        let first = rooted.split("::").next()?;
        return CRATES.contains(&first).then(|| rooted.to_owned());
    }
    let (first, rest) = match path.split_once("::") {
        Some((first, rest)) => (first, Some(rest)),
        None => (path, None),
    };
    let module = module_path(file)?;
    let base = match first {
        "crate" => "crate".to_owned(),
        "self" => within("crate", &module),
        "super" => return relative(path, &module),
        _ => match imports.names.get(first) {
            Some(Some(bound)) => absolute_use(bound, file)?,
            Some(None) => return None,
            None if imports.opaque => return None,
            None if CRATES.contains(&first) => first.to_owned(),
            None => match PRELUDE.iter().find(|(name, _)| *name == first) {
                Some((_, prelude)) => (*prelude).to_owned(),
                None => within(&within("crate", &module), first),
            },
        },
    };
    Some(match rest {
        Some(rest) => format!("{base}::{rest}"),
        None => base,
    })
}

/// The absolute path a `use` path written in `file` stands for: from a
/// crate, `crate`, `self`, `super`, or an item of the file's own module.
fn absolute_use(path: &str, file: &Path) -> Option<String> {
    let module = module_path(file)?;
    let (first, rest) = match path.split_once("::") {
        Some((first, rest)) => (first, Some(rest)),
        None => (path, None),
    };
    let base = match first {
        "crate" => "crate".to_owned(),
        "self" => within("crate", &module),
        "super" => return relative(path, &module),
        crate_name if CRATES.contains(&crate_name) => crate_name.to_owned(),
        local => within(&within("crate", &module), local),
    };
    Some(match rest {
        Some(rest) => format!("{base}::{rest}"),
        None => base,
    })
}

/// `path`, which starts with `super`, made absolute from `module`.
fn relative(path: &str, module: &str) -> Option<String> {
    let mut segments: Vec<&str> = module.split("::").filter(|part| !part.is_empty()).collect();
    let mut rest = path.split("::").peekable();
    while rest.peek() == Some(&"super") {
        rest.next();
        segments.pop()?;
    }
    let mut full = String::from("crate");
    for segment in segments.into_iter().chain(rest) {
        full.push_str("::");
        full.push_str(segment);
    }
    Some(full)
}

fn within(base: &str, name: &str) -> String {
    if name.is_empty() {
        base.to_owned()
    } else {
        format!("{base}::{name}")
    }
}

/// The module path of a file of the crate: `src/linux_udp6/abi.rs` is
/// `linux_udp6::abi`, `src/lib.rs` the crate root (empty).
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
    if !(parts.is_empty() && stem == "lib") {
        parts.push(stem.to_owned());
    }
    Some(parts.join("::"))
}
