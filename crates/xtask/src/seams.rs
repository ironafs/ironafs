// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The seam rules the compiler cannot see (seams and scheduling
//! specification, 5.2, point 5, and 5.3, point 2), checked on the
//! workspace's own source as tokens.
//!
//! - **`pure_crate_calls_no_seam`.** A pure crate holds formats, decisions
//!   and plans, and calls no seam and holds no seam value. In each pure
//!   crate's library source, a seam trait's name (`Clock`, `Rng`, `Rpc`,
//!   `Disk`) appears only where its home crate defines it (`trait Name`),
//!   where its home crate's library root re-exports it (`pub use`, not
//!   renamed), in the pure crate that implements it in production (5.2,
//!   point 3; `IMPLEMENTERS`) as its private `use` from the home crate and
//!   the trait of its `impl Name for Type`, and as an enum variant at its
//!   declaration in an `enum` body or as `Self::Name` in a file that
//!   declares it. No path is resolved, so
//!   every other path to a variant with a seam's name is refused: a token
//!   rule cannot tell what `Owner` in `Owner::Name` reaches. A `use` or
//!   `extern crate` item naming a home crate with `as` or `*`, an item
//!   named like a home crate, and a dependency named otherwise than its
//!   package (read from cargo's resolved graph, so every manifest spelling
//!   of a rename is seen) are refused too. A seam trait's body provides no
//!   method.
//! - **`deadline_built_from_a_fresh_sample`.** Every source of every crate
//!   but check-bans' canary (`PLANTED_ONLY`)
//!   builds a `Deadline` only inside its one named sampling function; in
//!   `ironafs-time` the constructors' names appear only where they are
//!   defined. The one exception (`MOUNT_PAUSE`) is private, called only from
//!   `Owner::idle_step`, takes no `&mut`/`Stamp`/`Deadline`/generic parameter,
//!   returns a clean local enum, and keeps its fixed `clock`/`now`/`deadline`
//!   shape; review holds `now` via shared references. The sampling function is found by its full path, at the top
//!   level of the module file the path names. Inside it: one fresh sample,
//!   bound by `let now = clock.sample().map_err(DeadlineError::Clock)?;`
//!   from a parameter whose type names `Clock`, a name that appears nowhere
//!   else in the body; each constructor called directly, after that
//!   binding, as
//!   `Deadline::boot_after(&now, from, ...)`, with `from` the function's
//!   own parameter; and the two names appear nowhere else in the body (no
//!   parameter, pattern, shadowing, use or assignment of either). The
//!   function holds no closure, no nested function, and no constructor
//!   inside a macro call. Every call of it passes, as its `from`, a
//!   request's recorded `.arrival` or a reply's `first_sent` unwrapped with
//!   `.as_ref()`. An allowance of `clippy::disallowed_methods` sits on no
//!   module, `impl` or trait of a crate that names a constructor, and on no
//!   other function that does.
//!
//! Both checks refuse an attribute holding `path = ...` (directly or in
//! `cfg_attr`) and the source-inclusion macro anywhere (a `use` can rename
//! the macro), so every compiled file is where the walk reads it, as what
//! it is, and none passes as test code under another name. `#[cfg(test)]`
//! items, a file-level `#![cfg(test)]`, test modules their parent gates
//! (coding standards rule 15) and `tests/` directories are left out; a
//! `#[cfg(test)]` on anything but an item, and a `#![cfg(test)]` inside a
//! module, leave out nothing, so the check fails closed where the token
//! reader cannot find what they gate. Both
//! checks read source as written and expand no macro; the second trusts
//! that only the ingress writes a request's `arrival` and only the call
//! owner a reply's `first_sent` (5.3, point 2, "Limits"): review covers
//! both, and the self-test records them as passes. Clippy's ban on the two
//! constructors (`check-bans`) is the second net.

mod census;
mod clock;
mod fixtures;
mod self_test;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::Error;
use crate::deps::{self, Kind};
use crate::metadata::{self, Member, Workspace};
use crate::rust_source::{
    self, Token, TokenKind, closing, ident, is_path_sep, is_punct, line, punct,
};

#[cfg(test)]
mod tests;

const CHECK: &str = "check-seams";

/// The four seams of ADR 0004, C3, point 3, each with its home crate.
const SEAMS: &[(&str, &str)] = &[
    ("Clock", "ironafs-time"),
    ("Rng", "ironafs-time"),
    ("Rpc", "ironafs-rx"),
    ("Disk", "ironafs-cache"),
];

/// Each seam's production implementation, by crate, as the seams and
/// scheduling specification, 5.2, point 3, names it. Only a pure crate
/// here gains anything: in it, and for its own seam only, the seam's name
/// may appear in a private `use` of the trait from its home crate, not
/// renamed, and as the trait of an `impl Seam for Type` item.
const IMPLEMENTERS: &[(&str, &str)] = &[
    ("Clock", "ironafs-clock"),
    ("Rng", "ironafs-crypto"),
    ("Rpc", "ironafs-client"),
    ("Disk", "ironafs-disk"),
];

/// The one crate `deadline_built_from_a_fresh_sample` does not read, by
/// package name: check-bans' canary. Its tracked files are held byte for
/// byte to what check-bans writes from its ban list (an altered canary is
/// a check-bans violation), so its content is fixed by that list, and it
/// exists only to plant the banned calls, the two constructors among
/// them, so that the workspace's lint is proved to ban them. No other rule
/// exempts it.
const PLANTED_ONLY: &[&str] = &["ironafs-bans-canary"];

/// The crate whose deadline constructors are checked, and the constructors.
const TIME_CRATE: &str = "ironafs-time";
const CONSTRUCTORS: &[&str] = &["boot_after", "awake_after"];

/// The lint the constructors would be listed under.
const ALLOWANCE: &str = "disallowed_methods";

/// A crate's one sampling function, named by its full path.
#[derive(Debug)]
pub(crate) struct Sampling {
    pub(crate) krate: &'static str,
    pub(crate) path: &'static str,
}

impl Sampling {
    fn name(&self) -> &'static str {
        self.path.rsplit("::").next().unwrap_or(self.path)
    }

    /// Whether `file` is the module the path names: the library root for
    /// `krate::name`, else `a/b.rs` or `a/b/mod.rs` under the crate's
    /// library directory for `krate::a::b::name`. A file elsewhere in the
    /// package (an example, a binary's own `src`) never is.
    fn in_module_file(&self, file: &SourceFile) -> bool {
        let segments: Vec<&str> = self.path.split("::").collect();
        let Some(modules) = segments.get(1..segments.len().saturating_sub(1)) else {
            return false;
        };
        if modules.is_empty() {
            return file.lib_root;
        }
        let Some(in_lib) = &file.in_lib else {
            return false;
        };
        let mut flat = PathBuf::new();
        let mut nested = PathBuf::new();
        for (at, module) in modules.iter().enumerate() {
            nested.push(module);
            if at + 1 == modules.len() {
                flat.push(format!("{module}.rs"));
            } else {
                flat.push(module);
            }
        }
        nested.push("mod.rs");
        *in_lib == flat || *in_lib == nested
    }

    /// The listed function's definitions in `file`: in the module file its
    /// path names, at that file's top level (not in a nested module, an
    /// `impl` or a trait). A function of that name anywhere else is not
    /// the sampling function.
    fn definitions(&self, file: &SourceFile) -> Vec<Found> {
        if file.krate != self.krate || !self.in_module_file(file) {
            return Vec::new();
        }
        definitions(&file.tokens, self.name())
            .into_iter()
            .filter(|found| depth(&file.tokens, found.at) == 0)
            .collect()
    }
}

/// The direct mount's separate, local pause constructor site.
const MOUNT_PAUSE: Sampling = Sampling {
    krate: "ironafs-client",
    path: "ironafs_client::owner::idle_wait::short_pause",
};
const MOUNT_PAUSE_CALLER: (&str, &str) = ("Owner", "idle_step");

/// The workspace's sampling functions: at most one per crate.
const SAMPLING: &[Sampling] = &[
    Sampling {
        krate: "ironafs-client",
        path: "ironafs_client::time::deadline_after",
    },
    Sampling {
        krate: "ironafs-sim",
        path: "ironafs_sim::scenario::scripted_deadline",
    },
];

/// One source file, its test items removed.
#[derive(Debug)]
pub(crate) struct SourceFile {
    krate: String,
    path: PathBuf,
    pure: bool,
    lib_root: bool,
    /// The file's path under its crate's library directory, if it is there.
    in_lib: Option<PathBuf>,
    tokens: Vec<Token>,
}

/// One broken seam rule.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Violation {
    /// A seam named in a pure crate outside its definition and re-export.
    SeamInPure {
        file: PathBuf,
        line: usize,
        name: &'static str,
    },
    /// A renamed or glob import of a seam's home crate in a pure crate,
    /// which could bring a seam in under another name.
    HomeImport { file: PathBuf, line: usize },
    /// An item in a pure crate named like a seam's home crate, which a
    /// path could take for the crate.
    HomeShadow { file: PathBuf, line: usize },
    /// A pure crate names a dependency by a name that is not its
    /// package's, so a crate could be named in source by any name.
    RenamedDependency { krate: String, name: String },
    /// The source-inclusion macro, which brings in source from another file,
    /// named anywhere (a `use` can rename it).
    IncludeMacro { file: PathBuf, line: usize },
    /// A seam trait that provides a method.
    ProvidedMethod {
        file: PathBuf,
        line: usize,
        name: &'static str,
    },
    /// A constructor outside the crate's sampling function.
    Outside {
        file: PathBuf,
        line: usize,
        name: &'static str,
    },
    /// A constructor or sampling function used as a value, not called.
    AsValue {
        file: PathBuf,
        line: usize,
        name: String,
    },
    /// A sampling function given another name.
    Renamed { file: PathBuf, line: usize },
    /// A constructor inside a macro call.
    InMacro { file: PathBuf, line: usize },
    /// A closure or a nested function in a sampling function.
    Hides {
        file: PathBuf,
        line: usize,
        what: &'static str,
    },
    /// No single fresh-sample binding in the sampling function, or its
    /// clock parameter named anywhere else in the body.
    NoFreshSample { file: PathBuf, line: usize },
    /// The fresh sample's binding is reassigned or shadowed.
    Reassigned { file: PathBuf, line: usize },
    /// A constructor whose `now` is not the fresh sample's binding.
    NowNotFresh { file: PathBuf, line: usize },
    /// A sampling function with no parameter named `from`.
    NoFrom { file: PathBuf, line: usize },
    /// A sampling function's parameters, or a call's arguments, that the
    /// reader cannot split as the compiler does.
    UnsplitList {
        file: PathBuf,
        line: usize,
        list: &'static str,
        reason: &'static str,
    },
    /// A call whose `from` is not a recorded arrival or `first_sent`.
    BadFrom { file: PathBuf, line: usize },
    /// A constructor whose `from` is not the sampling function's `from`
    /// parameter.
    NotFromParameter { file: PathBuf, line: usize },
    /// A rule of the direct mount's local pause function (5.3, point 2).
    MountPause {
        file: PathBuf,
        line: usize,
        reason: &'static str,
    },
    /// A module filename attribute, which can bring in a file the walk does not
    /// read as what it is.
    PathAttribute { file: PathBuf, line: usize },
    /// An allowance of the constructors' lint where it may not sit.
    Allowance {
        file: PathBuf,
        line: usize,
        on: &'static str,
    },
    /// A listed sampling function defined more than once in its crate.
    Duplicate { path: &'static str },
    /// A listed sampling function missing from its crate.
    Missing { path: &'static str },
    /// A source file the token reader could not read.
    Unreadable { file: PathBuf, error: String },
    /// Nothing was read.
    NothingScanned,
}

impl fmt::Display for Violation {
    #[expect(
        clippy::too_many_lines,
        reason = "one message per violation, in the enum's order"
    )]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = |formatter: &mut fmt::Formatter<'_>, file: &Path, line: &usize| {
            write!(formatter, "{}:{line}: ", file.display())
        };
        match self {
            Self::SeamInPure { file, line, name } => {
                at(formatter, file, line)?;
                write!(
                    formatter,
                    "a pure crate names the seam {name}: pure crates call no seam and hold no \
                     seam value (seams spec 5.2, point 5)"
                )
            }
            Self::HomeImport { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str(
                    "a pure crate renames or glob-imports a seam's home crate, which could name \
                     a seam out of this check's sight",
                )
            }
            Self::HomeShadow { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str(
                    "a pure crate declares an item named like a seam's home crate, which a path \
                     could take for the crate",
                )
            }
            Self::RenamedDependency { krate, name } => write!(
                formatter,
                "{krate} names a dependency `{name}`, not its package's name: a pure crate \
                 renames no dependency, so source could not name a crate by any name"
            ),
            Self::IncludeMacro { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str(
                    "`include` is named: `include!` brings in source from a file the walk does \
                     not read as what it is, and a `use` can rename it",
                )
            }
            Self::ProvidedMethod { file, line, name } => {
                at(formatter, file, line)?;
                write!(
                    formatter,
                    "the seam {name} provides a method: a seam is a trait with no logic"
                )
            }
            Self::Outside { file, line, name } => {
                at(formatter, file, line)?;
                write!(
                    formatter,
                    "Deadline::{name} outside the crate's named sampling function (seams spec \
                     5.3, point 2)"
                )
            }
            Self::AsValue { file, line, name } => {
                at(formatter, file, line)?;
                write!(formatter, "{name} used as a value, not called directly")
            }
            Self::Renamed { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str("a sampling function is given another name")
            }
            Self::InMacro { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str("a deadline constructor inside a macro call")
            }
            Self::Hides { file, line, what } => {
                at(formatter, file, line)?;
                write!(formatter, "a sampling function holds {what}")
            }
            Self::NoFreshSample { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str(
                    "a sampling function must bind one fresh sample as \
                     `let now = clock.sample().map_err(DeadlineError::Clock)?;`",
                )
            }
            Self::Reassigned { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str("the fresh sample's binding is reassigned or shadowed")
            }
            Self::NowNotFresh { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str(
                    "a deadline constructor's `now` must be `&` and the fresh sample's binding",
                )
            }
            Self::NoFrom { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str("a sampling function has no parameter named `from`")
            }
            Self::UnsplitList {
                file,
                line,
                list,
                reason,
            } => {
                at(formatter, file, line)?;
                write!(
                    formatter,
                    "check-seams cannot read {list} as the compiler splits it: {reason}; write \
                     it without that form (seams and scheduling, 5.3, point 2)"
                )
            }
            Self::BadFrom { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str(
                    "a sampling function's `from` must be a request's recorded `.arrival` or a \
                     reply's `first_sent.as_ref()`",
                )
            }
            Self::NotFromParameter { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str(
                    "a deadline constructor's `from` must be the sampling function's own `from` \
                     parameter",
                )
            }
            Self::MountPause { file, line, reason } => {
                at(formatter, file, line)?;
                write!(formatter, "mount pause: {reason} (seams spec 5.3, point 2)")
            }
            Self::PathAttribute { file, line } => {
                at(formatter, file, line)?;
                formatter.write_str(
                    "a `#[path]` attribute: a module's file must be where the walk reads it, so \
                     no file escapes these checks or passes as test code",
                )
            }
            Self::Allowance { file, line, on } => {
                at(formatter, file, line)?;
                write!(
                    formatter,
                    "an allowance of clippy::{ALLOWANCE} on {on} of a crate that builds \
                     deadlines: it may sit only on the named sampling function"
                )
            }
            Self::Duplicate { path } => write!(formatter, "{path} is defined more than once"),
            Self::Missing { path } => {
                write!(
                    formatter,
                    "the listed sampling function {path} is not defined"
                )
            }
            Self::Unreadable { file, error } => {
                write!(
                    formatter,
                    "{}: not readable as Rust: {error}",
                    file.display()
                )
            }
            Self::NothingScanned => formatter.write_str("no source file was read"),
        }
    }
}

/// Reads `source` as one file of `krate`, with its test items removed.
/// The library directory of a planted `path` is `src`.
///
/// # Errors
///
/// Returns [`Violation::Unreadable`] if the source is not readable as Rust
/// tokens.
pub(crate) fn source_file(
    krate: &str,
    path: &str,
    pure: bool,
    lib_root: bool,
    source: &str,
) -> Result<SourceFile, Violation> {
    let read = rust_source::tokens(source).map_err(|error| error.to_string());
    let in_lib = Path::new(path)
        .strip_prefix("src")
        .ok()
        .map(Path::to_path_buf);
    file_from(krate, PathBuf::from(path), pure, lib_root, in_lib, read)
}

/// One file of `krate` from what the token reader gave, with its test
/// items removed: the workspace walk and the self-test's plants both come
/// through here.
fn file_from(
    krate: &str,
    path: PathBuf,
    pure: bool,
    lib_root: bool,
    in_lib: Option<PathBuf>,
    read: Result<Vec<Token>, String>,
) -> Result<SourceFile, Violation> {
    match read {
        Ok(tokens) => Ok(SourceFile {
            krate: krate.to_owned(),
            path,
            pure,
            lib_root,
            in_lib,
            tokens: without_test_items(tokens),
        }),
        Err(error) => Err(Violation::Unreadable { file: path, error }),
    }
}

/// Each dependency a pure crate names otherwise than its package's name,
/// from cargo's resolved graph: so every spelling of a rename (inline,
/// quoted or dotted key, a dependency table, or inherited from the
/// workspace's table) is seen, and so is a library target named otherwise.
pub(crate) fn renamed_dependencies(members: &[Member]) -> Vec<Violation> {
    members
        .iter()
        .filter(|member| deps::kind_of(&member.name) == Some(Kind::Pure))
        .flat_map(|member| {
            member
                .renamed
                .iter()
                .map(|name| Violation::RenamedDependency {
                    krate: member.name.clone(),
                    name: name.clone(),
                })
        })
        .collect()
}

/// Runs both checks over `files`, with `sampling` as the sampling
/// functions.
pub(crate) fn check(files: &[SourceFile], sampling: &[Sampling]) -> Vec<Violation> {
    let mut violations = Vec::new();
    if files.is_empty() {
        violations.push(Violation::NothingScanned);
    }
    for file in files {
        for index in 0..file.tokens.len() {
            if let Some(end) = attribute_end(&file.tokens, index) {
                // `path = ...` anywhere in the attribute, `cfg_attr`
                // included.
                if (index..end).any(|at| {
                    is_ident(&file.tokens, at, "path") && is_punct(&file.tokens, at + 1, '=')
                }) {
                    violations.push(Violation::PathAttribute {
                        file: file.path.clone(),
                        line: line(&file.tokens, index),
                    });
                }
            }
            // The name anywhere, not only before `!`, as `check-pure` and
            // `check-deps` refuse it: a `use` can rename the macro.
            if is_ident(&file.tokens, index, "include") {
                violations.push(Violation::IncludeMacro {
                    file: file.path.clone(),
                    line: line(&file.tokens, index),
                });
            }
        }
    }
    for file in files.iter().filter(|file| file.pure) {
        pure_crate_calls_no_seam(file, &mut violations);
    }
    deadline_built_from_a_fresh_sample(files, sampling, &mut violations);
    violations
}

fn kind(tokens: &[Token], index: usize) -> Option<&TokenKind> {
    tokens.get(index).map(|token| &token.kind)
}

fn is_ident(tokens: &[Token], index: usize, word: &str) -> bool {
    ident(tokens.get(index)) == Some(word)
}

/// The index just past the item that starts at `start`: its `;` at depth
/// zero, or the block that closes it. It never runs past a closing
/// delimiter it did not open, so it never takes the enclosing one. `None`
/// if a delimiter in it does not close (unclosed, or crossed with another
/// kind) or the file ends first: the item's end cannot be established.
fn item_end(tokens: &[Token], start: usize) -> Option<usize> {
    let mut index = start;
    while let Some(token) = tokens.get(index) {
        match &token.kind {
            TokenKind::Punct(';') => return Some(index + 1),
            TokenKind::Punct(')' | ']' | '}') => return Some(index),
            TokenKind::Punct('{' | '(' | '[') => {
                let close = closing(tokens, index)?;
                if is_punct(tokens, index, '{') {
                    // A block ends the item unless a `;` follows directly,
                    // as after a `static` or `const` initialiser block.
                    return Some(if is_punct(tokens, close + 1, ';') {
                        close + 2
                    } else {
                        close + 1
                    });
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    // The file ended before the item did.
    None
}

/// The index just past an attribute that starts at `start` (`#[...]` or
/// `#![...]`), or `None` if none starts there.
fn attribute_end(tokens: &[Token], start: usize) -> Option<usize> {
    if !is_punct(tokens, start, '#') {
        return None;
    }
    let open = if is_punct(tokens, start + 1, '!') {
        start + 2
    } else {
        start + 1
    };
    if !is_punct(tokens, open, '[') {
        return None;
    }
    closing(tokens, open).map(|close| close + 1)
}

/// A keyword at `index`: an identifier not written raw.
fn keyword(tokens: &[Token], index: usize) -> Option<&str> {
    tokens
        .get(index)
        .filter(|token| !token.raw)
        .and_then(|token| ident(Some(token)))
}

/// Advances past item qualifiers (`const`, `async`, `unsafe`, `extern`,
/// `default`), stopping at a `const` item (`const NAME`), an `extern crate`
/// item, or an `extern { ... }` block.
fn skip_item_qualifiers(tokens: &[Token], mut index: usize) -> usize {
    while keyword(tokens, index)
        .is_some_and(|word| ["const", "async", "unsafe", "extern", "default"].contains(&word))
    {
        if keyword(tokens, index) == Some("const")
            && !keyword(tokens, index + 1)
                .is_some_and(|word| ["fn", "async", "unsafe", "extern"].contains(&word))
        {
            break;
        }
        if keyword(tokens, index) == Some("extern")
            && (keyword(tokens, index + 1) == Some("crate") || is_punct(tokens, index + 1, '{'))
        {
            break;
        }
        index += 1;
    }
    index
}

/// Whether the tokens from `start`, after an outer attribute, are an item
/// (after its other attributes, a visibility and the qualifiers `const`,
/// `async`, `unsafe`, `extern` and `default`): not a field, a variant, a
/// match arm, a parameter, an expression or a statement, whose ends the
/// token reader cannot find for certain.
fn starts_item(tokens: &[Token], start: usize) -> bool {
    let mut index = start;
    while let Some(next) = attribute_end(tokens, index) {
        index = next;
    }
    if keyword(tokens, index) == Some("pub") {
        index += 1;
        if is_punct(tokens, index, '(') {
            index = closing(tokens, index).map_or(index, |close| close + 1);
        }
    }
    index = skip_item_qualifiers(tokens, index);
    let named = |at: usize| ident(tokens.get(at + 1)).is_some();
    match keyword(tokens, index) {
        // `fn(...)` with no name is a function pointer type.
        Some(
            "fn" | "mod" | "struct" | "enum" | "union" | "trait" | "type" | "static" | "const",
        ) => named(index),
        Some("use" | "impl") => true,
        // An `extern` block (the ABI string is not a token) or `extern crate`.
        Some("extern") => {
            is_punct(tokens, index + 1, '{') || keyword(tokens, index + 1) == Some("crate")
        }
        Some("macro_rules") => is_punct(tokens, index + 1, '!'),
        _ => false,
    }
}

/// Whether every token before `index` belongs to an inner attribute, so an
/// inner attribute at `index` is the file's own.
fn at_file_level(tokens: &[Token], index: usize) -> bool {
    let mut at = 0;
    while at < index {
        if !is_punct(tokens, at + 1, '!') {
            return false;
        }
        match attribute_end(tokens, at) {
            Some(end) => at = end,
            None => return false,
        }
    }
    at == index
}

/// The tokens with every `#[cfg(test)]` item satisfying `removable` removed;
/// none at all under a file-level `#![cfg(test)]`. It fails closed: a
/// `#![cfg(test)]` inside a module, and a `#[cfg(test)]` on an item
/// `removable` rejects or whose end cannot be established, remove nothing.
fn without_cfg_test_items(
    tokens: Vec<Token>,
    removable: fn(&[Token], usize) -> bool,
) -> Vec<Token> {
    let mut removed = vec![false; tokens.len()];
    let mut index = 0;
    while index < tokens.len() {
        if let Some(gate) = rust_source::cfg_test_attribute(&tokens, index) {
            if gate.inner {
                if at_file_level(&tokens, index) {
                    return Vec::new();
                }
                index += 1;
                continue;
            }
            let mut end = gate.end;
            if !removable(&tokens, end) {
                index = end;
                continue;
            }
            while let Some(next) = attribute_end(&tokens, end) {
                end = next;
            }
            // An item whose end cannot be established is kept, and so is
            // everything after it: read as non-test code, never a suffix
            // dropped, and never scanned again for another test item.
            let Some(end) = item_end(&tokens, end) else {
                break;
            };
            for flag in removed.iter_mut().take(end).skip(index) {
                *flag = true;
            }
            index = end;
        } else {
            index += 1;
        }
    }
    tokens
        .into_iter()
        .zip(removed)
        .filter_map(|(token, removed)| (!removed).then_some(token))
        .collect()
}

/// The tokens with every `#[cfg(test)]` item removed; none at all under a
/// file-level `#![cfg(test)]`. It fails closed: a `#![cfg(test)]` inside a
/// module, and a `#[cfg(test)]` on anything but an item (a field, a
/// variant, an arm, a parameter, a statement), remove nothing, so the
/// tokens they gate are read as non-test code.
fn without_test_items(tokens: Vec<Token>) -> Vec<Token> {
    without_cfg_test_items(tokens, starts_item)
}

/// The seam a token names, if any.
fn seam(tokens: &[Token], index: usize) -> Option<(&'static str, &'static str)> {
    let word = ident(tokens.get(index))?;
    SEAMS.iter().copied().find(|(name, _)| *name == word)
}

/// The crate names of the seams' home crates, as source writes them.
fn home_crate_idents() -> impl Iterator<Item = String> {
    SEAMS.iter().map(|(_, home)| home.replace('-', "_"))
}

/// Item keywords whose name a path could take for a crate's.
const NAMING: &[&str] = &[
    "mod", "enum", "struct", "union", "type", "trait", "fn", "const", "static",
];

fn pure_crate_calls_no_seam(file: &SourceFile, violations: &mut Vec<Violation>) {
    let tokens = &file.tokens;
    // A `use` or `extern crate` item that names a home crate and renames
    // or globs, so the crate's name keeps meaning the crate.
    let homes: Vec<String> = home_crate_idents().collect();
    for index in 0..tokens.len() {
        if !(is_ident(tokens, index, "use") || is_ident(tokens, index, "extern")) {
            continue;
        }
        // An item whose end is unknown is read to the end of the file.
        let end = item_end(tokens, index).unwrap_or(tokens.len());
        let names_home = (index..end).any(|at| {
            ident(tokens.get(at)).is_some_and(|word| homes.iter().any(|home| home == word))
        });
        let renames =
            (index..end).any(|at| is_ident(tokens, at, "as") || is_punct(tokens, at, '*'));
        if names_home && renames {
            violations.push(Violation::HomeImport {
                file: file.path.clone(),
                line: line(tokens, index),
            });
        }
    }
    // An item named like a home crate, which a path could take for it.
    for index in 1..tokens.len() {
        if ident(tokens.get(index)).is_some_and(|word| homes.iter().any(|home| home == word))
            && ident(tokens.get(index - 1)).is_some_and(|word| NAMING.contains(&word))
        {
            violations.push(Violation::HomeShadow {
                file: file.path.clone(),
                line: line(tokens, index),
            });
        }
    }
    // The token ranges of `pub use ... ;` items of a home crate's root.
    let mut reexport = vec![false; tokens.len()];
    if file.lib_root {
        let mut index = 0;
        while index < tokens.len() {
            if is_ident(tokens, index, "pub") && is_ident(tokens, index + 1, "use") {
                // A re-export whose end is unknown exempts nothing.
                let Some(end) = item_end(tokens, index) else {
                    index += 1;
                    continue;
                };
                for flag in reexport.iter_mut().take(end).skip(index) {
                    *flag = true;
                }
                index = end;
            } else {
                index += 1;
            }
        }
    }
    let declared: Vec<(String, String, usize)> = declared_variants(tokens);
    for index in 0..tokens.len() {
        let Some((name, home)) = seam(tokens, index) else {
            continue;
        };
        // An enum variant with a seam's name, such as
        // `DeadlineError::Clock`, is not the seam in two places only: its
        // declaration, and `Self::Name` in a file that declares a variant
        // `Name`. `Self` is a type, so `Self::Name` is never a trait. Any
        // other path to the variant is refused, so no path is resolved by
        // name.
        let declaration = declared.iter().any(|(_, _, at)| *at == index);
        let through_self = variant_path_owner(tokens, index) == Some("Self")
            && declared.iter().any(|(_, variant, _)| variant == name);
        if declaration || through_self {
            continue;
        }
        let at_home = file.krate == home;
        let defined = at_home && index > 0 && is_ident(tokens, index - 1, "trait");
        let reexported = at_home
            && reexport.get(index).copied().unwrap_or(false)
            && !is_ident(tokens, index + 1, "as");
        let production = IMPLEMENTERS
            .iter()
            .any(|(seam, krate)| *seam == name && file.krate == *krate);
        let implemented =
            production && (imports_from_home(tokens, index, home) || implements(tokens, index));
        if defined {
            check_trait_body(file, index, name, violations);
        } else if !reexported && !implemented {
            violations.push(Violation::SeamInPure {
                file: file.path.clone(),
                line: line(tokens, index),
                name,
            });
        }
    }
}

/// Whether the seam's name at `index` is in a private `use` item rooted at
/// its home crate, not renamed: `use home_crate::Name;` or
/// `use home_crate::{..., Name, ...};`.
fn imports_from_home(tokens: &[Token], index: usize, home: &str) -> bool {
    let mut at = index;
    let start = loop {
        let Some(before) = at.checked_sub(1) else {
            return false;
        };
        at = before;
        match kind(tokens, at) {
            Some(TokenKind::Ident(word)) if word == "use" => break at,
            // The name is a rename's target (`x as Name`), not the trait.
            Some(TokenKind::Ident(word)) if word == "as" => return false,
            Some(TokenKind::Ident(_) | TokenKind::PathSep | TokenKind::Punct('{' | ',')) => {}
            _ => return false,
        }
    };
    let private =
        start == 0 || !(is_ident(tokens, start - 1, "pub") || is_punct(tokens, start - 1, ')'));
    let root = if is_path_sep(tokens, start + 1) {
        start + 2
    } else {
        start + 1
    };
    private
        && ident(tokens.get(root)) == Some(home.replace('-', "_").as_str())
        && !is_ident(tokens, index + 1, "as")
}

/// Whether the seam's name at `index` is the trait of an `impl Name for`
/// item, written exactly so (no generics, no path).
fn implements(tokens: &[Token], index: usize) -> bool {
    index > 0
        && keyword(tokens, index - 1) == Some("impl")
        && keyword(tokens, index + 1) == Some("for")
}

/// The variants declared directly in each `enum` body, as `(enum,
/// variant, index of the variant's name)`: the first identifier of the
/// body and each after a comma at the body's own depth.
fn declared_variants(tokens: &[Token]) -> Vec<(String, String, usize)> {
    let mut declared = Vec::new();
    for index in 0..tokens.len() {
        if !is_ident(tokens, index, "enum") {
            continue;
        }
        let Some(enumeration) = ident(tokens.get(index + 1)) else {
            continue;
        };
        let Some(open) = (index..tokens.len()).find(|at| is_punct(tokens, *at, '{')) else {
            continue;
        };
        let close = closing(tokens, open).unwrap_or(tokens.len());
        let mut at = open + 1;
        let mut expecting = true;
        while at < close {
            match kind(tokens, at) {
                Some(TokenKind::Punct('(' | '{' | '[')) => {
                    at = closing(tokens, at).map_or(close, |end| end + 1);
                    continue;
                }
                Some(TokenKind::Punct('#')) => {
                    at = attribute_end(tokens, at).unwrap_or(at + 1);
                    continue;
                }
                Some(TokenKind::Punct(',')) => expecting = true,
                Some(TokenKind::Ident(variant)) if expecting => {
                    declared.push((enumeration.to_owned(), variant.clone(), at));
                    expecting = false;
                }
                _ => {}
            }
            at += 1;
        }
    }
    declared
}

/// The segment before `::` ahead of the identifier at `index`, if any.
fn variant_path_owner(tokens: &[Token], index: usize) -> Option<&str> {
    if index < 2 || !is_path_sep(tokens, index - 1) {
        return None;
    }
    ident(tokens.get(index - 2))
}

/// Reports a provided method in the body of the seam trait named at
/// `name_at`: any block inside the trait's own braces.
fn check_trait_body(
    file: &SourceFile,
    name_at: usize,
    name: &'static str,
    violations: &mut Vec<Violation>,
) {
    let tokens = &file.tokens;
    let Some(open) = (name_at..tokens.len()).find(|index| is_punct(tokens, *index, '{')) else {
        return;
    };
    let close = closing(tokens, open).unwrap_or(tokens.len());
    if let Some(inner) = (open + 1..close).find(|index| is_punct(tokens, *index, '{')) {
        violations.push(Violation::ProvidedMethod {
            file: file.path.clone(),
            line: line(tokens, inner),
            name,
        });
    }
}

/// A sampling function found in a file.
struct Found {
    /// Its `fn`.
    at: usize,
    /// Its parameter list's delimiters.
    params: (usize, usize),
    /// Its body's braces.
    body: (usize, usize),
}

/// The definitions of `name` in `tokens`: `fn name (...) ... { ... }`.
fn definitions(tokens: &[Token], name: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for index in 0..tokens.len() {
        if !(is_ident(tokens, index, "fn") && is_ident(tokens, index + 1, name)) {
            continue;
        }
        let Some(open) = (index + 2..tokens.len()).find(|at| is_punct(tokens, *at, '(')) else {
            continue;
        };
        let Some(close) = closing(tokens, open) else {
            continue;
        };
        let Some(body) = (close..tokens.len()).find(|at| is_punct(tokens, *at, '{')) else {
            continue;
        };
        let Some(end) = closing(tokens, body) else {
            continue;
        };
        found.push(Found {
            at: index,
            params: (open, close),
            body: (body, end),
        });
    }
    found
}

/// The depth of braces at `index`: zero at a file's top level.
fn depth(tokens: &[Token], index: usize) -> usize {
    tokens
        .iter()
        .take(index)
        .fold(0_usize, |depth, token| match token.kind {
            TokenKind::Punct('{') => depth + 1,
            TokenKind::Punct('}') => depth.saturating_sub(1),
            _ => depth,
        })
}

/// Which list `split_list` reads: a sampling function's parameters, or a
/// call's arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Parameters,
    Arguments,
}

/// One item of a list: its token range, and whether an attribute (`#[`)
/// stands at its own level, outside every bracketed group (so not one in a
/// macro's tokens).
#[derive(Debug, PartialEq, Eq)]
struct Item {
    range: (usize, usize),
    attributed: bool,
}

/// What a position in a list's item holds: a parameter's pattern (before
/// its first `:`), a type, or an expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Context {
    Pattern,
    Type,
    Expression,
}

/// Keywords after which an operand starts, so a `<` or `|` after one opens
/// a qualified path or a closure rather than standing between operands.
const OPERAND_STARTS: &[&str] = &[
    "as", "async", "box", "break", "const", "continue", "do", "dyn", "else", "for", "if", "impl",
    "in", "let", "loop", "match", "move", "mut", "ref", "return", "static", "unsafe", "where",
    "while", "yield",
];

const UNCLOSED: &str = "a bracket that is not closed inside the list";
const ANGLE_UNCLOSED: &str = "an angle bracket that is not closed inside the list";
const STRAY: &str = "a `>` that closes nothing";
const PATTERN_ANGLE: &str = "a `<` in a parameter's pattern";
const CAST: &str = "a cast whose type may hold generic arguments";
const UNPLACED: &str = "a `<` the reader cannot place";
const CLOSURE_OPEN: &str = "a closure whose parameters do not close";
const RETURN_TYPE: &str = "a closure return type without its block";
const ARROW: &str = "an arrow outside a closure's return type";
const PATTERN: &str =
    "a pattern (after `let` or `for`) in an argument, whose `|` the reader cannot place";

/// The tokens before `close`: a matcher reading a list's item never reads
/// past the list's end, so a list it cannot read costs no more than its
/// own length.
fn within(tokens: &[Token], close: usize) -> &[Token] {
    tokens.get(..close).unwrap_or(tokens)
}

/// The index just past the bracketed group at `at`, which must close
/// before `close`.
fn group_end(tokens: &[Token], at: usize, close: usize) -> Result<usize, &'static str> {
    closing(within(tokens, close), at)
        .filter(|end| *end < close)
        .map(|end| end + 1)
        .ok_or(UNCLOSED)
}

/// The index just past the angle bracket at `at` in a type, which must
/// close before `close`.
fn angle_end(tokens: &[Token], at: usize, close: usize) -> Result<usize, &'static str> {
    rust_source::angle_closing(within(tokens, close), at)
        .filter(|end| *end < close)
        .map(|end| end + 1)
        .ok_or(ANGLE_UNCLOSED)
}

/// Whether a `::` stands right before `at`: its `<` starts a turbofish.
fn after_path_separator(tokens: &[Token], at: usize) -> bool {
    at.checked_sub(1)
        .is_some_and(|before| is_path_sep(tokens, before))
}

/// The index just past a qualified path's `<...>` at `at` and the `::`
/// after it: its `>` must close inside the list, hold no comma at its own
/// level (a qualified path's type is one type), and be followed by `::`.
fn qualified_end(tokens: &[Token], at: usize, close: usize) -> Result<usize, &'static str> {
    let end = rust_source::angle_closing(within(tokens, close), at)
        .filter(|end| *end < close)
        .ok_or(UNPLACED)?;
    let mut index = at + 1;
    while index < end {
        match punct(tokens.get(index)) {
            Some('(' | '[' | '{') => index = group_end(tokens, index, close)?,
            Some('<') => index = angle_end(tokens, index, close)?,
            Some(',') => return Err(UNPLACED),
            _ => index += 1,
        }
    }
    if is_path_sep(tokens, end + 1) {
        Ok(end + 1)
    } else {
        Err(UNPLACED)
    }
}

/// A closure that starts with the `|` at `at`: the index just past its
/// parameters (and past its return type and block, if it has one), and
/// whether a block ended it. Its parameters are patterns, each with a type
/// after its `:`; they close at the next `|` at their own level.
fn closure_end(tokens: &[Token], at: usize, close: usize) -> Result<(usize, bool), &'static str> {
    let mut index = at + 1;
    let mut context = Context::Pattern;
    loop {
        if index >= close {
            return Err(CLOSURE_OPEN);
        }
        match punct(tokens.get(index)) {
            Some('|') => break,
            Some('(' | '[' | '{') => {
                index = group_end(tokens, index, close)?;
                continue;
            }
            Some('#') if is_punct(tokens, index + 1, '[') => {
                index = attribute_end(within(tokens, close), index)
                    .filter(|end| *end <= close)
                    .ok_or(UNCLOSED)?;
                continue;
            }
            Some('<') if context == Context::Type || after_path_separator(tokens, index) => {
                index = angle_end(tokens, index, close)?;
                continue;
            }
            Some('<') => return Err(PATTERN_ANGLE),
            Some(':') => context = Context::Type,
            Some(',') => context = Context::Pattern,
            Some('>') if context == Context::Type && rust_source::ends_arrow(tokens, index) => {}
            Some('>') => return Err(STRAY),
            _ => {}
        }
        index += 1;
    }
    index += 1;
    if !(is_punct(tokens, index, '-') && rust_source::ends_arrow(tokens, index + 1)) {
        return Ok((index, false));
    }
    index += 2;
    loop {
        if index >= close {
            return Err(RETURN_TYPE);
        }
        match punct(tokens.get(index)) {
            Some('{') => return Ok((group_end(tokens, index, close)?, true)),
            Some('(' | '[') => index = group_end(tokens, index, close)?,
            Some('<') => index = angle_end(tokens, index, close)?,
            Some(',') => return Err(RETURN_TYPE),
            _ => index += 1,
        }
    }
}

/// Whether the `<` or `|` at `at` touches the standalone operator of the
/// same character at `standalone`, so the two are one operator (`<<`,
/// `||`), as the compiler joins them only when they touch. A joined second
/// character is never standalone, so a run is read two at a time.
fn joins(tokens: &[Token], standalone: Option<usize>, at: usize) -> bool {
    standalone.is_some_and(|first| {
        punct(tokens.get(first)) == punct(tokens.get(at))
            && tokens
                .get(first)
                .zip(tokens.get(at))
                .is_some_and(|(first, second)| second.start == first.start + 1)
    })
}

/// The items of the list between the delimiters at `open` and `close`,
/// split at the commas the compiler splits it at, each in its original
/// position (an empty item keeps its place; a trailing one is no item
/// unless a literal stands there); or why the reader cannot split it so
/// (the seams and scheduling specification, 5.3, point 2). Bracketed groups are skipped whole. In a
/// parameter's type, a turbofish, a qualified path and a closure's
/// parameter and return types, `<` and `>` are brackets (not an arrow's
/// `>`); elsewhere in an expression they are operators, and so is a `|`
/// that does not start a closure.
#[expect(
    clippy::too_many_lines,
    reason = "one walk over the list, each token's rule in one place"
)]
fn split_list(
    tokens: &[Token],
    open: usize,
    close: usize,
    list: List,
) -> Result<Vec<Item>, &'static str> {
    let initial = match list {
        List::Parameters => Context::Pattern,
        List::Arguments => Context::Expression,
    };
    let mut items = Vec::new();
    let mut start = open + 1;
    let mut at = open + 1;
    let mut context = initial;
    let mut cast = false;
    let mut attributed = false;
    // Whether the token before ends an operand.
    let mut operand_end = false;
    // The `<` or `|` just read as a standalone operator.
    let mut standalone = None;
    while let Some(token) = tokens.get(at).filter(|_| at < close) {
        let follows_operand = operand_end || token.after_literal;
        match &token.kind {
            TokenKind::Punct('(' | '[' | '{') => {
                at = group_end(tokens, at, close)?;
                operand_end = true;
                standalone = None;
                continue;
            }
            TokenKind::Punct('#') if is_punct(tokens, at + 1, '[') => {
                attributed = true;
                at = attribute_end(within(tokens, close), at)
                    .filter(|end| *end <= close)
                    .ok_or(UNCLOSED)?;
                standalone = None;
                continue;
            }
            TokenKind::Punct(',') => {
                items.push(Item {
                    range: (start, at),
                    attributed,
                });
                start = at + 1;
                context = initial;
                cast = false;
                attributed = false;
                operand_end = false;
            }
            TokenKind::Punct(':') if context == Context::Pattern => {
                context = Context::Type;
                operand_end = false;
            }
            TokenKind::Punct('<') => {
                let bracket = match context {
                    Context::Type => true,
                    Context::Pattern if after_path_separator(tokens, at) => true,
                    Context::Pattern => return Err(PATTERN_ANGLE),
                    Context::Expression => after_path_separator(tokens, at),
                };
                if bracket {
                    at = angle_end(tokens, at, close)?;
                    operand_end = true;
                    standalone = None;
                    continue;
                }
                if joins(tokens, standalone, at) {
                    operand_end = false;
                    standalone = None;
                    at += 1;
                    continue;
                }
                if cast {
                    return Err(CAST);
                }
                if follows_operand {
                    operand_end = false;
                    standalone = Some(at);
                    at += 1;
                    continue;
                }
                at = qualified_end(tokens, at, close)?;
                operand_end = true;
                standalone = None;
                continue;
            }
            TokenKind::Punct('>') => {
                let arrow = rust_source::ends_arrow(tokens, at);
                match context {
                    Context::Type if arrow => {}
                    Context::Type | Context::Pattern => return Err(STRAY),
                    Context::Expression if arrow => return Err(ARROW),
                    Context::Expression => {}
                }
                operand_end = false;
            }
            TokenKind::Punct('|') if context == Context::Expression => {
                if joins(tokens, standalone, at) {
                    operand_end = false;
                    standalone = None;
                    at += 1;
                    continue;
                }
                if follows_operand {
                    operand_end = false;
                    standalone = Some(at);
                    at += 1;
                    continue;
                }
                let (next, block) = closure_end(tokens, at, close)?;
                at = next;
                operand_end = block;
                standalone = None;
                continue;
            }
            TokenKind::Punct('?') | TokenKind::Str(_) | TokenKind::CStr(_) => operand_end = true,
            // A pattern at the argument's own level (`if let`, `while let`,
            // a let chain, a `for` loop) can hold a `|` the tokens cannot
            // tell from a closure's (`2.. | 0`): the argument is refused.
            // Every `for` is, a closure's `for<...>` binder included, since
            // a loop's pattern can start with `<` too. A `match`'s patterns
            // stand inside its braces, skipped whole.
            TokenKind::Ident(word)
                if !token.raw
                    && context == Context::Expression
                    && matches!(word.as_str(), "let" | "for") =>
            {
                return Err(PATTERN);
            }
            TokenKind::Ident(word) if !token.raw && word == "as" => {
                cast = context == Context::Expression;
                operand_end = false;
            }
            TokenKind::Ident(word) => {
                operand_end = token.raw || !OPERAND_STARTS.contains(&word.as_str());
            }
            TokenKind::Punct(_) | TokenKind::PathSep | TokenKind::Lifetime => operand_end = false,
        }
        standalone = None;
        at += 1;
    }
    // A last item holding only a literal has no token, but the list's
    // closer is marked as following it.
    if start < close || tokens.get(close).is_some_and(|token| token.after_literal) {
        items.push(Item {
            range: (start, close),
            attributed,
        });
    }
    Ok(items)
}

/// What a parameter binds, read from its pattern (the tokens before its
/// first top-level `:`, or all of them for a `self` parameter): `Ok(Some)`
/// for one name (`name`, `mut name`, `ref name`, `ref mut name`, or a
/// `self` form), `Ok(None)` for none (`_`, `()`), and `Err` for any other
/// pattern, whose bindings this reader does not establish.
fn parameter_binding(tokens: &[Token], (start, end): (usize, usize)) -> Result<Option<&str>, ()> {
    let mut colon = start;
    while colon < end && !is_punct(tokens, colon, ':') {
        colon = match punct(tokens.get(colon)) {
            Some('(' | '[' | '{') => closing(tokens, colon).map_or(end, |close| close + 1),
            _ => colon + 1,
        };
    }
    let pattern: Vec<&Token> = tokens
        .get(start..colon.min(end))
        .unwrap_or_default()
        .iter()
        .collect();
    let word = |at: usize| pattern.get(at).and_then(|token| ident(Some(token)));
    let keyword = |at: usize, name: &str| {
        pattern
            .get(at)
            .is_some_and(|token| !token.raw && ident(Some(token)) == Some(name))
    };
    let mut at = 0;
    // A `self` parameter: `self`, `mut self`, `&self`, `&'a mut self`.
    if punct(pattern.first().copied()) == Some('&') {
        at = 1;
        if matches!(
            pattern.get(at).map(|token| &token.kind),
            Some(TokenKind::Lifetime)
        ) {
            at += 1;
        }
        if keyword(at, "mut") {
            at += 1;
        }
        return if keyword(at, "self") && at + 1 == pattern.len() {
            Ok(Some("self"))
        } else {
            Err(())
        };
    }
    if keyword(at, "ref") {
        at += 1;
    }
    if keyword(at, "mut") {
        at += 1;
    }
    match (pattern.len() - at, word(at)) {
        (1, Some("_")) => Ok(None),
        (1, Some(name)) => Ok(Some(name)),
        (2, None)
            if at == 0
                && punct(pattern.first().copied()) == Some('(')
                && punct(pattern.get(1).copied()) == Some(')') =>
        {
            Ok(None)
        }
        _ => Err(()),
    }
}

/// The binding of the one fresh sample, as `(name, index of let)`:
/// `let NAME = PARAM . sample ( ) . map_err ( DeadlineError :: Clock ) ? ;`
/// with PARAM one of `params`, the parameters whose type names `Clock`.
fn fresh_bindings<'a>(
    tokens: &'a [Token],
    body: (usize, usize),
    params: &[&str],
) -> Vec<(&'a str, usize)> {
    let mut found = Vec::new();
    for index in body.0..body.1 {
        if !is_ident(tokens, index, "let") {
            continue;
        }
        let Some(name) = ident(tokens.get(index + 1)) else {
            continue;
        };
        let shape: [(usize, &str); 15] = [
            (2, "="),
            (4, "."),
            (5, "sample"),
            (6, "("),
            (7, ")"),
            (8, "."),
            (9, "map_err"),
            (10, "("),
            (11, "DeadlineError"),
            (12, "::"),
            (13, "Clock"),
            (14, ")"),
            (15, "?"),
            (16, ";"),
            (3, ""),
        ];
        let matches = shape.iter().all(|(offset, expected)| {
            let at = index + offset;
            match (expected, kind(tokens, at)) {
                (&"", Some(TokenKind::Ident(param))) => params.contains(&param.as_str()),
                (&"::", Some(TokenKind::PathSep)) => true,
                (word, Some(TokenKind::Ident(found))) => found == word,
                (word, Some(TokenKind::Punct(found))) => word.chars().eq(std::iter::once(*found)),
                _ => false,
            }
        });
        if matches {
            found.push((name, index));
        }
    }
    found
}

/// Whether a bang at or after `from` follows a name accepted by the
/// caller and opens a macro invocation enclosing `at`.
pub(crate) fn inside_macro(
    tokens: &[Token],
    from: usize,
    at: usize,
    name: fn(Option<&Token>) -> Option<&str>,
) -> bool {
    let mut index = from;
    while index < at {
        let opens_macro = is_punct(tokens, index, '!')
            && index > 0
            && name(tokens.get(index - 1)).is_some()
            && matches!(punct(tokens.get(index + 1)), Some('(' | '[' | '{'));
        if opens_macro && let Some(close) = closing(tokens, index + 1) {
            if at < close {
                return true;
            }
            index = close + 1;
            continue;
        }
        index += 1;
    }
    false
}

/// Whether the argument tokens are a recorded arrival or `first_sent`:
/// `[&] a.b.arrival`, or `a.b.first_sent.as_ref()` followed by `?` or by
/// `.ok_or(...)?`.
fn is_recorded_from(tokens: &[Token], (start, end): (usize, usize)) -> bool {
    let start = if is_punct(tokens, start, '&') {
        start + 1
    } else {
        start
    };
    // A field path: ident (. ident)*, at least one dot.
    let mut index = start;
    let mut last = None;
    let mut dots = 0;
    while index < end {
        let Some(word) = ident(tokens.get(index)) else {
            return false;
        };
        last = Some((word, index));
        if is_punct(tokens, index + 1, '.') && ident(tokens.get(index + 2)).is_some() {
            if ident(tokens.get(index + 2)) == Some("as_ref") && word == "first_sent" {
                break;
            }
            dots += 1;
            index += 2;
        } else {
            break;
        }
    }
    let Some((field, at)) = last else {
        return false;
    };
    if dots == 0 {
        return false;
    }
    match field {
        "arrival" => at + 1 == end,
        "first_sent" => {
            let unwrapped = is_punct(tokens, at + 1, '.')
                && is_ident(tokens, at + 2, "as_ref")
                && is_punct(tokens, at + 3, '(')
                && is_punct(tokens, at + 4, ')');
            if !unwrapped {
                return false;
            }
            let rest = at + 5;
            if is_punct(tokens, rest, '?') {
                return rest + 1 == end;
            }
            is_punct(tokens, rest, '.')
                && is_ident(tokens, rest + 1, "ok_or")
                && is_punct(tokens, rest + 2, '(')
                && closing(tokens, rest + 2)
                    .is_some_and(|close| is_punct(tokens, close + 1, '?') && close + 2 == end)
        }
        _ => false,
    }
}

/// What an attribute at `start` sits on: the keyword of the next item,
/// after further attributes and a visibility.
fn attribute_target(tokens: &[Token], end: usize) -> (Option<&str>, usize) {
    let mut index = end;
    while let Some(next) = attribute_end(tokens, index) {
        index = next;
    }
    if is_ident(tokens, index, "pub") {
        index += 1;
        if is_punct(tokens, index, '(') {
            index = closing(tokens, index).map_or(index, |close| close + 1);
        }
    }
    while ident(tokens.get(index))
        .is_some_and(|word| ["const", "async", "unsafe", "extern", "default"].contains(&word))
    {
        index += 1;
    }
    (ident(tokens.get(index)), index)
}

#[expect(
    clippy::too_many_lines,
    reason = "the rules of 5.3, point 2, read as one pass in their written order"
)]
fn deadline_built_from_a_fresh_sample(
    files: &[SourceFile],
    sampling: &[Sampling],
    violations: &mut Vec<Violation>,
) {
    let files: Vec<&SourceFile> = files.iter().collect();
    // Every sampling function's definitions, the index of its `from`, and
    // whether its parameters could not be read (then its calls are not
    // read either: the check has already failed).
    let mut from_index: Vec<(&Sampling, Option<usize>, bool)> = Vec::new();
    for listed in sampling {
        let in_crate: Vec<&&SourceFile> = files
            .iter()
            .filter(|file| file.krate == listed.krate)
            .collect();
        let mut count = 0;
        let mut from = None;
        let mut unreadable = false;
        for file in &in_crate {
            for found in listed.definitions(file) {
                count += 1;
                let split = split_list(
                    &file.tokens,
                    found.params.0,
                    found.params.1,
                    List::Parameters,
                );
                let reason = match &split {
                    Ok(items) if items.iter().any(|item| item.attributed) => Some(
                        "an attribute on a parameter, which could remove it in a configuration \
                         the check does not read",
                    ),
                    Ok(_) => None,
                    Err(reason) => Some(*reason),
                };
                let Some(params) = split.ok().filter(|_| reason.is_none()) else {
                    violations.push(Violation::UnsplitList {
                        file: file.path.clone(),
                        line: line(&file.tokens, found.params.0),
                        list: "the parameters of the sampling function",
                        reason: reason.unwrap_or_default(),
                    });
                    unreadable = true;
                    continue;
                };
                let params: Vec<(usize, usize)> = params.iter().map(|item| item.range).collect();
                // Each parameter's binding, read from its pattern.
                let Ok(bindings) = params
                    .iter()
                    .map(|range| parameter_binding(&file.tokens, *range))
                    .collect::<Result<Vec<Option<&str>>, ()>>()
                else {
                    violations.push(Violation::UnsplitList {
                        file: file.path.clone(),
                        line: line(&file.tokens, found.params.0),
                        list: "the parameters of the sampling function",
                        reason: "a parameter whose pattern is not one of the forms the reader \
                                 reads as a binding (it assumes an identifier pattern is a \
                                 binding)",
                    });
                    unreadable = true;
                    continue;
                };
                let names: Vec<&str> = bindings.iter().flatten().copied().collect();
                // By position among all the parameters: one that binds no
                // name (`(): ()`) still takes a place.
                from = bindings.iter().position(|binding| *binding == Some("from"));
                if from.is_none() {
                    violations.push(Violation::NoFrom {
                        file: file.path.clone(),
                        line: line(&file.tokens, found.params.0),
                    });
                }
                // The parameters whose type names `Clock`: the only
                // receivers of the fresh sample.
                let clocks: Vec<&str> = params
                    .iter()
                    .zip(&bindings)
                    .filter(|((start, end), _)| {
                        let colon = (*start..*end).find(|at| is_punct(&file.tokens, *at, ':'));
                        colon.is_some_and(|colon| {
                            (colon..*end).any(|at| is_ident(&file.tokens, at, "Clock"))
                        })
                    })
                    .filter_map(|(_, binding)| *binding)
                    .collect();
                check_sampling_body(file, &found, &names, &clocks, violations);
            }
        }
        if count > 1 {
            violations.push(Violation::Duplicate { path: listed.path });
        }
        if count == 0 && !in_crate.is_empty() {
            violations.push(Violation::Missing { path: listed.path });
        }
        from_index.push((listed, from, unreadable));
    }

    check_mount_pause(&files, violations);

    for file in &files {
        if PLANTED_ONLY.iter().any(|name| file.krate == *name) {
            continue;
        }
        let tokens = &file.tokens;
        let found: Vec<Found> = sampling
            .iter()
            .chain(core::iter::once(&MOUNT_PAUSE))
            .flat_map(|listed| listed.definitions(file))
            .collect();
        let bodies: Vec<(usize, usize)> = found.iter().map(|found| found.body).collect();
        let builds = tokens
            .iter()
            .any(|token| matches!(&token.kind, TokenKind::Ident(word) if CONSTRUCTORS.contains(&word.as_str())));
        let crate_builds = builds
            || files.iter().any(|other| {
                other.krate == file.krate
                    && other.tokens.iter().any(|token| {
                        matches!(&token.kind, TokenKind::Ident(word) if CONSTRUCTORS.contains(&word.as_str()))
                    })
            });
        for index in 0..tokens.len() {
            // Constructors outside the sampling function.
            // In `ironafs-time` a constructor's name may appear only where
            // it is defined.
            let definition =
                file.krate == TIME_CRATE && index > 0 && is_ident(tokens, index - 1, "fn");
            if let Some(name) = ident(tokens.get(index))
                .and_then(|word| CONSTRUCTORS.iter().copied().find(|c| *c == word))
                && !definition
                && !bodies
                    .iter()
                    .any(|(open, close)| *open < index && index < *close)
            {
                violations.push(Violation::Outside {
                    file: file.path.clone(),
                    line: line(tokens, index),
                    name,
                });
            }
            // Allowances of the constructors' lint.
            if let Some(end) = attribute_end(tokens, index)
                && (index..end).any(|at| is_ident(tokens, at, ALLOWANCE))
            {
                let inner = is_punct(tokens, index + 1, '!');
                let (target, at) = attribute_target(tokens, end);
                let on = if inner {
                    Some("a module or the crate")
                } else {
                    match target {
                        Some("mod") => Some("a module"),
                        Some("impl") => Some("an impl"),
                        Some("trait") => Some("a trait"),
                        Some("fn") => {
                            let sampling_here = found.iter().any(|found| found.at == at);
                            let item = (at, item_end(tokens, at).unwrap_or(tokens.len()));
                            let names_constructor = (item.0..item.1).any(|i| {
                                ident(tokens.get(i)).is_some_and(|w| CONSTRUCTORS.contains(&w))
                            });
                            (!sampling_here && names_constructor).then_some("another function")
                        }
                        _ => None,
                    }
                };
                if let Some(on) = on
                    && crate_builds
                {
                    violations.push(Violation::Allowance {
                        file: file.path.clone(),
                        line: line(tokens, index),
                        on,
                    });
                }
            }
            // Calls of a sampling function.
            for (listed, from, unreadable) in &from_index {
                if !is_ident(tokens, index, listed.name())
                    || (index > 0 && is_ident(tokens, index - 1, "fn"))
                {
                    continue;
                }
                let shown = file.path.clone();
                let at_line = line(tokens, index);
                if is_ident(tokens, index + 1, "as") {
                    violations.push(Violation::Renamed {
                        file: shown,
                        line: at_line,
                    });
                } else if is_punct(tokens, index + 1, '(') {
                    let Some(close) = closing(tokens, index + 1) else {
                        violations.push(Violation::UnsplitList {
                            file: shown,
                            line: at_line,
                            list: "the arguments of a call of the sampling function",
                            reason: "a call whose parentheses do not close",
                        });
                        continue;
                    };
                    let arguments = match split_list(tokens, index + 1, close, List::Arguments) {
                        Ok(arguments) => arguments,
                        Err(reason) => {
                            violations.push(Violation::UnsplitList {
                                file: shown,
                                line: at_line,
                                list: "the arguments of a call of the sampling function",
                                reason,
                            });
                            continue;
                        }
                    };
                    if *unreadable {
                        continue;
                    }
                    // An attribute up to `from` could move it.
                    if from.is_some_and(|from| {
                        arguments
                            .iter()
                            .take(from + 1)
                            .any(|argument| argument.attributed)
                    }) {
                        violations.push(Violation::UnsplitList {
                            file: shown,
                            line: at_line,
                            list: "the arguments of a call of the sampling function",
                            reason: "an attribute on an argument at or before `from`",
                        });
                        continue;
                    }
                    let recorded = from
                        .and_then(|from| arguments.get(from))
                        .is_some_and(|argument| is_recorded_from(tokens, argument.range));
                    if !recorded {
                        violations.push(Violation::BadFrom {
                            file: shown,
                            line: at_line,
                        });
                    }
                } else if !in_use_item(tokens, index) {
                    violations.push(Violation::AsValue {
                        file: shown,
                        line: at_line,
                        name: listed.name().to_owned(),
                    });
                }
            }
        }
    }
}

/// Whether the token at `index` is inside a `use` item.
fn in_use_item(tokens: &[Token], index: usize) -> bool {
    let mut at = index;
    while let Some(before) = at.checked_sub(1) {
        at = before;
        match kind(tokens, at) {
            Some(TokenKind::Ident(word)) if word == "use" => return true,
            Some(TokenKind::Ident(_) | TokenKind::PathSep | TokenKind::Punct('{' | ',' | '*')) => {}
            _ => return false,
        }
    }
    false
}

/// The rules inside one sampling function's body.
fn check_sampling_body(
    file: &SourceFile,
    found: &Found,
    params: &[&str],
    clocks: &[&str],
    violations: &mut Vec<Violation>,
) {
    let tokens = &file.tokens;
    let (open, close) = found.body;
    let shown = || file.path.clone();
    for index in open + 1..close {
        if is_punct(tokens, index, '|') {
            violations.push(Violation::Hides {
                file: shown(),
                line: line(tokens, index),
                what: "a closure (or a `|`)",
            });
            break;
        }
    }
    for index in open + 1..close {
        if is_ident(tokens, index, "fn") {
            violations.push(Violation::Hides {
                file: shown(),
                line: line(tokens, index),
                what: "a nested function",
            });
        }
    }
    let bindings = fresh_bindings(tokens, found.body, clocks);
    let now = if let [(name, _)] = bindings.as_slice() {
        Some(*name)
    } else {
        violations.push(Violation::NoFreshSample {
            file: shown(),
            line: line(tokens, open),
        });
        None
    };
    let bound_at = bindings.first().map(|(_, at)| *at);
    if let Some(now) = now
        && params.contains(&now)
    {
        violations.push(Violation::Reassigned {
            file: shown(),
            line: line(tokens, open),
        });
    }
    names_only_in_constructor_arguments(file, found.body, now, bound_at, violations);
    // The clock's name appears only as the fresh sample's receiver, so no
    // binding can stand in for the parameter before the sample.
    for index in open + 1..close {
        if ident(tokens.get(index)).is_some_and(|word| clocks.contains(&word))
            && Some(index) != bound_at.map(|at| at + 3)
        {
            violations.push(Violation::NoFreshSample {
                file: shown(),
                line: line(tokens, index),
            });
        }
    }
    for index in open + 1..close {
        let Some(name) = ident(tokens.get(index)) else {
            continue;
        };
        if !CONSTRUCTORS.contains(&name) {
            continue;
        }
        let at_line = line(tokens, index);
        if inside_macro(tokens, open + 1, index, ident) {
            violations.push(Violation::InMacro {
                file: shown(),
                line: at_line,
            });
            continue;
        }
        let path_call =
            index > 0 && is_path_sep(tokens, index - 1) && is_punct(tokens, index + 1, '(');
        if !path_call {
            violations.push(Violation::AsValue {
                file: shown(),
                line: at_line,
                name: name.to_owned(),
            });
            continue;
        }
        // `now` is the fresh binding, used after it is bound.
        let fresh = now.is_some_and(|now| {
            is_punct(tokens, index + 2, '&')
                && is_ident(tokens, index + 3, now)
                && is_punct(tokens, index + 4, ',')
                && bound_at.is_some_and(|at| at < index)
        });
        if !fresh {
            violations.push(Violation::NowNotFresh {
                file: shown(),
                line: at_line,
            });
        }
        let from = is_ident(tokens, index + 5, "from") && is_punct(tokens, index + 6, ',');
        if !from {
            violations.push(Violation::NotFromParameter {
                file: shown(),
                line: at_line,
            });
        }
    }
}

/// Reports every appearance, in a sampling function's body, of the fresh
/// binding's name or of `from` outside the constructor arguments they
/// fill: another binding, a use or an assignment. So the constructor's
/// arguments can only be the fresh sample, after it is bound, and the
/// parameter.
fn names_only_in_constructor_arguments(
    file: &SourceFile,
    (open, close): (usize, usize),
    now: Option<&str>,
    bound_at: Option<usize>,
    violations: &mut Vec<Violation>,
) {
    let tokens = &file.tokens;
    // The constructor arguments the fresh binding and `from` may fill:
    // `CONSTRUCTOR ( & now , from ,`, by position.
    let in_constructor = |index: usize, offset: usize| {
        index >= offset
            && ident(tokens.get(index - offset)).is_some_and(|word| CONSTRUCTORS.contains(&word))
    };
    // Every other appearance of either name in the body is another
    // binding, a use or an assignment: refused, so the constructor's
    // arguments can only be the fresh sample and the parameter.
    for index in open + 1..close {
        if let Some(now) = now
            && is_ident(tokens, index, now)
            && Some(index) != bound_at.map(|at| at + 1)
            && !(in_constructor(index, 3) && is_punct(tokens, index - 1, '&'))
        {
            violations.push(Violation::Reassigned {
                file: file.path.clone(),
                line: line(tokens, index),
            });
        }
        if is_ident(tokens, index, "from") && !in_constructor(index, 5) {
            violations.push(Violation::NotFromParameter {
                file: file.path.clone(),
                line: line(tokens, index),
            });
        }
    }
}

const MP_PRIVATE: &str = "must be private";
const MP_CALLER: &str = "may be called directly only from Owner::idle_step";
const MP_MUT_PARAM: &str = "may not take an `&mut` parameter";
const MP_STAMP_PARAM: &str = "may not take a `Stamp` parameter";
const MP_DEADLINE_PARAM: &str = "may not take a `Deadline` parameter";
const MP_RETURN: &str = "must return a clean same-file enum";
const MP_SAMPLE: &str = "must bind one fresh `clock.sample()` via `let Ok(now) = ... else {`";
const MP_CTOR: &str = "constructor must be `Deadline::*_after(&now, &now,` in deadline `let`";
const MP_DEADLINE: &str = "deadline may be used only in its binding and one `clock.wait(`";
const MP_MACRO: &str = "macro may not name `clock`, `now`, `deadline`, or a constructor";
const MP_TIME: &[&str] = &[
    "Deadline",
    "Stamp",
    "BootInstant",
    "AwakeInstant",
    "WallTime",
    "BootDeadline",
    "AwakeDeadline",
];

fn seq(t: &[Token], at: usize, want: &[&str]) -> bool {
    want.iter()
        .enumerate()
        .all(|(k, &w)| match kind(t, at + k) {
            Some(TokenKind::PathSep) => w == "::",
            Some(TokenKind::Ident(s)) => s == w,
            Some(TokenKind::Punct(c)) => w.len() == 1 && w.starts_with(*c),
            _ => false,
        })
}

fn check_mount_pause(files: &[&SourceFile], violations: &mut Vec<Violation>) {
    let mut in_crate = false;
    let mut defs = Vec::new();
    for file in files {
        if PLANTED_ONLY.contains(&file.krate.as_str()) {
            continue;
        }
        in_crate |= file.krate == MOUNT_PAUSE.krate;
        let t = &file.tokens;
        let file_defs = MOUNT_PAUSE.definitions(file);
        let mut callers = Vec::new();
        if file.krate == MOUNT_PAUSE.krate && MOUNT_PAUSE.in_module_file(file) {
            let skip = |i| {
                if is_punct(t, i, '<') {
                    rust_source::angle_closing(t, i).map(|c| c + 1)
                } else {
                    Some(i)
                }
            };
            let impls: Vec<_> = (0..t.len())
                .filter_map(|i| {
                    let a = (keyword(t, i) == Some("impl") && depth(t, i) == 0)
                        .then(|| skip(i + 1))
                        .flatten()
                        .filter(|&ty| ident(t.get(ty)) == Some(MOUNT_PAUSE_CALLER.0))
                        .and_then(|ty| skip(ty + 1))?;
                    let o = (is_punct(t, a, '{') || keyword(t, a) == Some("where"))
                        .then(|| rust_source::type_stop(t, a, t.len(), &['{']))
                        .flatten()?;
                    closing(t, o).map(|c| (o, c))
                })
                .collect();
            callers.extend(
                definitions(t, MOUNT_PAUSE_CALLER.1)
                    .into_iter()
                    .filter(|f| {
                        depth(t, f.at) == 1 && impls.iter().any(|&(o, c)| o < f.at && f.at < c)
                    })
                    .map(|f| f.body),
            );
        }
        for i in 0..t.len() {
            if !is_ident(t, i, MOUNT_PAUSE.name())
                || file_defs.iter().any(|d| i == d.at + 1)
                || (i > 0 && is_punct(t, i - 1, '.'))
            {
                continue;
            }
            let direct = is_punct(t, i + 1, '(')
                && callers.iter().any(|&(o, c)| {
                    o < i
                        && i < c
                        && !inside_macro(t, o + 1, i, ident)
                        && !(o + 1..i).any(|j| {
                            keyword(t, j) == Some("fn")
                                && (j + 1..i)
                                    .find(|&p| is_punct(t, p, '{'))
                                    .and_then(|b| closing(t, b))
                                    .is_some_and(|e| i < e)
                        })
                });
            if !direct {
                violations.push(Violation::MountPause {
                    file: file.path.clone(),
                    line: line(t, i),
                    reason: MP_CALLER,
                });
            }
        }
        defs.extend(file_defs.into_iter().map(|d| (*file, d)));
    }
    if defs.len() > 1 {
        violations.push(Violation::Duplicate {
            path: MOUNT_PAUSE.path,
        });
    }
    if defs.is_empty() && in_crate {
        violations.push(Violation::Missing {
            path: MOUNT_PAUSE.path,
        });
    }
    for (file, found) in defs {
        check_mount_pause_def(file, &found, violations);
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "checks the fixed mount-pause signature and body in one pass"
)]
fn check_mount_pause_def(file: &SourceFile, found: &Found, violations: &mut Vec<Violation>) {
    let (t, (open, close)) = (&file.tokens, found.body);
    let mut fail = |i, reason| {
        violations.push(Violation::MountPause {
            file: file.path.clone(),
            line: line(t, i),
            reason,
        });
    };
    let mut v = found.at;
    while v > 0
        && matches!(
            keyword(t, v - 1),
            Some("const" | "async" | "unsafe" | "extern")
        )
    {
        v -= 1;
    }
    let pub_at = v.checked_sub(1).and_then(|p| {
        if is_punct(t, p, ')') {
            rust_source::opening(t, p)?.checked_sub(1)
        } else {
            Some(p)
        }
    });
    if pub_at.is_some_and(|p| keyword(t, p) == Some("pub")) {
        fail(found.at, MP_PRIVATE);
    }
    if is_punct(t, found.at + 2, '<')
        && (found.at + 3..found.params.0).any(|i| ident(t.get(i)).is_some())
    {
        fail(found.at + 2, "generic parameter");
    }
    let ret = found.params.1 + 3;
    let ok_ret = is_punct(t, ret - 2, '-')
        && rust_source::ends_arrow(t, ret - 1)
        && ret + 1 == open
        && ident(t.get(ret)).is_some_and(|n| {
            (0..t.len()).any(|i| {
                keyword(t, i) == Some("enum")
                    && depth(t, i) == 0
                    && seq(t, i + 1, &[n, "{"])
                    && closing(t, i + 2).is_some_and(|c| {
                        !(i + 3..c).any(|j| {
                            keyword(t, j) == Some("mut")
                                || ident(t.get(j)).is_some_and(|w| MP_TIME.contains(&w))
                        })
                    })
            })
        });
    if !ok_ret {
        fail(ret.min(open), MP_RETURN);
    }
    let Some(items) = split_list(t, found.params.0, found.params.1, List::Parameters)
        .ok()
        .filter(|xs| xs.iter().all(|i| !i.attributed))
    else {
        return fail(found.params.0, "unreadable parameters");
    };
    let Ok(binds) = items
        .iter()
        .map(|i| parameter_binding(t, i.range))
        .collect::<Result<Vec<_>, _>>()
    else {
        return fail(found.params.0, "unsupported parameter");
    };
    let mut has_clock = false;
    for (it, b) in items.iter().zip(&binds) {
        let (s, e) = it.range;
        let colon = (s..e).find(|&i| is_punct(t, i, ':'));
        for i in colon.map_or(s, |c| c + 1)..e {
            if (colon.is_some() || is_punct(t, s, '&')) && keyword(t, i) == Some("mut") {
                fail(i, MP_MUT_PARAM);
            } else if is_ident(t, i, "Stamp") {
                fail(i, MP_STAMP_PARAM);
            } else if is_ident(t, i, "Deadline") {
                fail(i, MP_DEADLINE_PARAM);
            } else if *b == Some("clock") && colon.is_some() && is_ident(t, i, "Clock") {
                has_clock = true;
            }
        }
    }
    let names: Vec<_> = binds.into_iter().flatten().collect();
    if names.contains(&"now") || names.contains(&"deadline") {
        fail(open, MP_SAMPLE);
    }
    let else_end = |i| {
        if seq(t, i, &["else", "{"])
            && let Some(e) = closing(t, i + 1)
            && is_punct(t, e + 1, ';')
        {
            Some(e + 2)
        } else {
            None
        }
    };
    let (mut samples, mut waits) = (Vec::new(), Vec::new());
    for i in open + 1..close {
        if is_ident(t, i, "fn") {
            fail(i, "nested `fn` not allowed");
        }
        if ident(t.get(i))
            .is_some_and(|w| ["clock", "now", "deadline"].contains(&w) || CONSTRUCTORS.contains(&w))
            && inside_macro(t, open + 1, i, ident)
        {
            fail(i, MP_MACRO);
        } else if seq(t, i, &["clock", ".", "sample", "(", ")"]) {
            samples.push(i);
        } else if seq(t, i, &["clock", ".", "wait", "("]) {
            waits.push(i);
        }
    }
    let sample_at = match samples.as_slice() {
        [at] if has_clock => Some(*at),
        _ => {
            fail(samples.get(1).copied().unwrap_or(open), MP_SAMPLE);
            None
        }
    };
    let wait_at = (waits.len() == 1 && has_clock)
        .then(|| waits.first().copied())
        .flatten();
    let wait_dl = wait_at.and_then(|i| {
        split_list(
            t,
            i + 3,
            closing(t, i + 3).filter(|&c| c < close)?,
            List::Arguments,
        )
        .ok()?
        .get(1)
        .filter(|x| x.range.0 + 2 == x.range.1 && seq(t, x.range.0, &["&", "deadline"]))
        .map(|x| x.range.0 + 1)
    });
    if wait_dl.is_none() {
        fail(
            waits.get(1).copied().or(wait_at).unwrap_or(open),
            MP_DEADLINE,
        );
    }
    let local = sample_at.and_then(|s| {
        if s >= 3
            && depth(t, s - 3) == 1
            && is_ident(t, s - 3, "let")
            && is_punct(t, s - 1, '=')
            && is_punct(t, s + 5, ';')
        {
            ident(t.get(s - 2)).map(|v| (v, s - 2))
        } else {
            None
        }
    });
    let (mut now_bind, mut now_n, mut dl_let, mut dl_unwrap, mut dl_span) =
        (None, 0_usize, None, None, None);
    for i in open + 1..close {
        if depth(t, i) != 1 {
            continue;
        }
        if seq(t, i, &["let", "Ok", "(", "now", ")", "="]) {
            let after = if sample_at == Some(i + 6) {
                else_end(i + 11)
            } else if let Some((v, b)) = local
                && b < i + 6
                && is_ident(t, i + 6, v)
                && !names.contains(&v)
                && !(b + 1..i + 6).any(|j| is_ident(t, j, v) && is_ident(t, j - 1, "let"))
            {
                else_end(i + 7)
            } else {
                None
            };
            if let Some(a) = after {
                (now_bind, now_n) = (Some((i + 3, a)), now_n + 1);
            }
        } else if dl_let.is_none() && dl_unwrap.is_none() && seq(t, i, &["let", "deadline", "="]) {
            dl_let = Some(i + 1);
        } else if dl_unwrap.is_none() && seq(t, i, &["let", "Ok", "(", "deadline", ")", "="]) {
            if let Some(b) = dl_let
                && b < i
                && is_ident(t, i + 6, "deadline")
                && let Some(a) = else_end(i + 7)
            {
                (dl_unwrap, dl_span) = (Some((i + 3, Some(i + 6), a)), Some((b + 2, i)));
            } else if dl_let.is_none()
                && seq(t, i + 6, &["Deadline", "::"])
                && ident(t.get(i + 8)).is_some_and(|w| CONSTRUCTORS.contains(&w))
                && is_punct(t, i + 9, '(')
                && let Some(c) = closing(t, i + 9)
                && let Some(a) = else_end(c + 1)
            {
                (dl_unwrap, dl_span) = (Some((i + 3, None, a)), Some((i + 6, c + 1)));
            }
        }
    }
    let now_bind = now_bind.filter(|_| now_n == 1);
    if sample_at.is_some() && now_bind.is_none() {
        fail(open, MP_SAMPLE);
    }
    if let Some(w) = wait_at
        && dl_unwrap.is_none_or(|(_, _, r)| r > w)
    {
        fail(w, MP_DEADLINE);
    }
    let ok_dl = [
        dl_let,
        dl_unwrap.map(|(b, _, _)| b),
        dl_unwrap.and_then(|(_, r, _)| r),
        wait_dl,
    ];
    for i in open + 1..close {
        if inside_macro(t, open + 1, i, ident) {
            continue;
        }
        let bad_clock = is_ident(t, i, "clock") && Some(i) != sample_at && Some(i) != wait_at;
        let bad_now = is_ident(t, i, "now")
            && Some(i) != now_bind.map(|(b, _)| b)
            && (is_ident(t, i - 1, "let")
                || is_ident(t, i - 1, "mut")
                || (is_punct(t, i + 1, '=') && !matches!(punct(t.get(i + 2)), Some('=' | '>')))
                || (i >= 2
                    && is_punct(t, i - 1, '(')
                    && matches!(ident(t.get(i - 2)), Some("Some" | "Ok" | "Err"))));
        if bad_clock || bad_now {
            fail(i, MP_SAMPLE);
        } else if is_ident(t, i, "deadline") && !ok_dl.contains(&Some(i)) {
            fail(i, MP_DEADLINE);
        } else if ident(t.get(i)).is_some_and(|w| CONSTRUCTORS.contains(&w)) {
            let direct = i >= 3
                && seq(t, i - 2, &["Deadline", "::"])
                && seq(t, i + 1, &["(", "&", "now", ",", "&", "now", ","])
                && now_bind.is_some_and(|(_, r)| r <= i)
                && dl_span.is_some_and(|(s, e)| {
                    s <= i - 2
                        && i < e
                        && !(s..i - 2).any(|j| depth(t, j) == 1 && is_punct(t, j, ';'))
                })
                && matches!(punct(t.get(i - 3)), Some('=' | '{'));
            if !direct {
                fail(i, MP_CTOR);
            }
        }
    }
}

/// Shared source reads before the architecture checker removes test code.
type WorkspaceSources = BTreeMap<PathBuf, Result<Rc<census::Source>, String>>;

struct WorkspaceFiles {
    canonical_root: PathBuf,
    architecture: Vec<SourceFile>,
    unreadable: Vec<Violation>,
    sources: WorkspaceSources,
}

fn workspace_files(workspace: &Workspace) -> Result<WorkspaceFiles, Error> {
    let canonical_root = workspace
        .root
        .canonicalize()
        .map_err(Error::path_io("locate workspace root", &workspace.root))?;
    let mut found = WorkspaceFiles {
        canonical_root,
        architecture: Vec::new(),
        unreadable: Vec::new(),
        sources: BTreeMap::new(),
    };
    for member in &workspace.members {
        let canonical_dir = member
            .dir
            .canonicalize()
            .map_err(Error::path_io("locate member directory", &member.dir))?;
        if !canonical_dir.starts_with(&found.canonical_root) {
            return Err(unsupported_source(&workspace.root, &member.dir));
        }
        let skipped = Cell::new(None);
        let mut files = Vec::new();
        rust_source::files(
            &member.dir,
            &|path| {
                if path == workspace.target_dir {
                    return true;
                }
                if path.is_symlink() {
                    if path.is_dir() || path.extension().is_some_and(|extension| extension == "rs")
                    {
                        skipped.set(Some(path.to_path_buf()));
                    }
                    return true;
                }
                false
            },
            &mut files,
        )?;
        if let Some(path) = skipped.into_inner() {
            return Err(unsupported_source(&workspace.root, &path));
        }
        for file in &files {
            if let std::collections::btree_map::Entry::Vacant(entry) = found
                .sources
                .entry(canonical_dir.join(file.strip_prefix(&member.dir).unwrap_or(file)))
            {
                let canonical = file
                    .canonicalize()
                    .map_err(Error::path_io("locate source", file))?;
                if !canonical.starts_with(&found.canonical_root) {
                    return Err(unsupported_source(&workspace.root, file));
                }
                entry.insert(census::Source::read(&canonical)?.map(Rc::new));
            }
        }
        found.project_architecture(member, &canonical_dir, &workspace.root, files);
    }
    Ok(found)
}

/// The tokens the checks read from a source the workspace walk read: the
/// walk keeps strings for the census, and the checks read none, as
/// `source_file` reads a fixture. The token after each dropped string still
/// carries `after_literal`, as it does in a fixture.
fn workspace_tokens(source: &census::Source) -> Vec<Token> {
    source
        .tokens
        .iter()
        .filter(|token| !matches!(token.kind, TokenKind::Str(_)))
        .cloned()
        .collect()
}

fn unsupported_source(root: &Path, path: &Path) -> Error {
    let shown = path.strip_prefix(root).unwrap_or(path);
    Error::Rules {
        check: CHECK,
        violations: vec![format!(
            "{}: unsupported symbolic link or source outside the workspace",
            shown.display()
        )],
    }
}

impl WorkspaceFiles {
    fn project_architecture(
        &mut self,
        member: &Member,
        canonical_dir: &Path,
        workspace_root: &Path,
        files: Vec<PathBuf>,
    ) {
        let pure = deps::kind_of(&member.name) == Some(Kind::Pure);
        let lib_root = member.lib_root.as_deref();
        let lib_dir = member.lib_dir();
        let tests_dir = member.dir.join("tests");
        let benches_dir = member.dir.join("benches");
        for file in files {
            if file.starts_with(&tests_dir) || file.starts_with(&benches_dir) {
                continue;
            }
            let source = |path: &Path| {
                let relative = path.strip_prefix(&member.dir).ok()?;
                self.sources.get(&canonical_dir.join(relative))
            };
            if let (Some(dir), Some(root)) = (lib_dir, lib_root)
                && file != root
                && file
                    .ancestors()
                    .take_while(|ancestor| ancestor.starts_with(&member.dir))
                    .filter_map(|ancestor| {
                        deps::pure_source::test_module_parent(ancestor, dir, root)
                    })
                    .any(|parent| {
                        source(&parent).is_some_and(|read| {
                            read.as_ref().is_ok_and(|source| {
                                deps::pure_source::gates_every_test_module(&source.tokens)
                            })
                        })
                    })
            {
                continue;
            }
            let Some(read) = source(&file) else { continue };
            let tokens = read
                .as_ref()
                .map(|source| workspace_tokens(source))
                .map_err(Clone::clone);
            let shown = file
                .strip_prefix(workspace_root)
                .unwrap_or(&file)
                .to_path_buf();
            match file_from(
                &member.name,
                shown,
                // Only a pure crate's library is pure code.
                pure && lib_dir.is_some_and(|dir| file.starts_with(dir)),
                lib_root == Some(file.as_path()),
                lib_dir
                    .and_then(|dir| file.strip_prefix(dir).ok())
                    .map(Path::to_path_buf),
                tokens,
            ) {
                Ok(source) => self.architecture.push(source),
                Err(violation) => self.unreadable.push(violation),
            }
        }
    }
}

/// Runs `work` in a fresh temporary directory under `target_dir` and removes
/// the directory afterwards, returning any failure from `work` ahead of cleanup.
fn run_in_fresh_dir(
    target_dir: &Path,
    name: &str,
    work: impl FnOnce(&Path) -> Result<(), Error>,
) -> Result<(), Error> {
    let dir = crate::fixture::fresh_dir(target_dir, name)?;
    let result = work(&dir);
    let cleanup = crate::fixture::remove_dir(&dir);
    result?;
    cleanup
}

/// Loads `fixture` in a temporary directory for `case`, runs `run` on it, and
/// removes the directory afterwards.
#[cfg(test)]
fn run_fixture_by(
    case: &'static str,
    fixture: &crate::fixture::Fixture,
    run: fn(&Workspace) -> Result<String, Error>,
) -> Result<String, Error> {
    let dir = crate::fixture::test_dir(case).unwrap();
    let result = fixture
        .load(&dir, CHECK, case)
        .and_then(|workspace| run(&workspace));
    crate::fixture::remove_dir(&dir).unwrap();
    result
}

/// Checks this repository's workspace, or with `self_test` proves on
/// planted sources that each rule is caught.
///
/// # Errors
///
/// Returns the violations found, or why the check could not run.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    if self_test {
        self_test::run(output)?;
        self_test::mount_pause_keeps_its_deadline(output)?;
        let workspace = metadata::load(None, &[])?;
        census::self_test::run(&workspace.target_dir, output)?;
        return clock::self_test::run(&workspace.target_dir, output);
    }
    let workspace = metadata::load(None, &[])?;
    run_workspace(&workspace, output)
}

fn run_workspace(workspace: &Workspace, output: &mut impl Write) -> Result<(), Error> {
    let WorkspaceFiles {
        canonical_root,
        architecture: files,
        unreadable: mut violations,
        mut sources,
    } = workspace_files(workspace)?;
    violations.extend(renamed_dependencies(&workspace.members));
    violations.extend(check(&files, SAMPLING));
    if !violations.is_empty() {
        return Err(Error::rules(CHECK, &violations));
    }
    let inventory = census::collect(workspace, &canonical_root, &mut sources)?;
    let mut clock_violations = clock::clock_impl_violations(&inventory);
    clock_violations.extend(clock::surface_violations(
        workspace,
        &canonical_root,
        &sources,
        &inventory,
    ));
    clock_violations.extend(clock::allowance_violations(workspace, &sources, &inventory));
    if !clock_violations.is_empty() {
        return Err(Error::rules(CHECK, &clock_violations));
    }
    inventory.write(output)?;
    let pure = files.iter().filter(|file| file.pure).count();
    writeln!(
        output,
        "check-seams: {} Rust files read in {} crates ({pure} pure); no pure crate names a seam \
         outside its definition; every deadline is built from a fresh sample (sampling \
         functions: {})",
        files.len(),
        workspace.members.len(),
        SAMPLING
            .iter()
            .map(|listed| {
                let present = workspace
                    .members
                    .iter()
                    .any(|member| member.name == listed.krate);
                if present {
                    listed.path.to_owned()
                } else {
                    format!("{}, its crate not in the workspace yet", listed.path)
                }
            })
            .collect::<Vec<_>>()
            .join("; "),
    )
    .map_err(Error::io("report check-seams"))
}
