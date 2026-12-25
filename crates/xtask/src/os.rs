// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `check-os`: the `unsafe` of the workspace is where ADR 0005 puts it,
//! and nowhere else.
//!
//! - **Confinement** (point 1.5). No `.rs` file outside `ironafs-os`, in
//!   any crate or anywhere else in the repository, holds an `unsafe`
//!   token, a foreign declaration or function, or a `#[link]` attribute.
//!   (The lint table's own rule is `check-deps`'.)
//! - **Inventory** (point 6.7). `crates/ironafs-os/sites.json` holds every
//!   row of the ADR's table, cell for cell (`inventory`). For each target
//!   of the allowlist (point 5.3) the crate is compiled, and the files the
//!   compiler read for it, from its dependency-info file, are that
//!   target's code. The sites in them (`scan`) must equal, row by row,
//!   what the copy records for each row implemented on that target, and
//!   hold nothing of a row only approved there or of no row. A site must
//!   sit in its row's module and in a file some target compiles.
//! - **Clauses** (point 2). Each row's cells are read as clauses
//!   (`contract`), and an implemented row's code on each target is
//!   compared with them both ways (`binding`): every declaration and site
//!   the clauses require is found, and every one found is allowed.
//! - **Targets** (point 5.3, both layers of the refusal). The target gate
//!   in the build script lists exactly point 5.3's triples, accepts each
//!   of them and refuses every other built-in target (`gate`). The crate
//!   root's guard gives, for every built-in target, the verdict derived
//!   from the list by whole cfg set (`allowlist`). Each target the guard
//!   accepts but the list does not name is refused by Cargo in the build
//!   script. Every allowlisted target the toolchain names builds; any
//!   other target the toolchain names is refused by the gate. A musl
//!   target is built, and its own build's files compared with the copy,
//!   wherever its standard library is installed in the pinned sysroot:
//!   each native musl CI lane installs it and requires that target in the
//!   report. Whether or not a musl target is built, the crate names
//!   `target_env` only in its allowlist, in the gates of a row's
//!   per-library declaration files, which hold no site, and in the crate
//!   root's glibc-only gates, which must leave out exactly the modules of the
//!   rows withheld on musl (implemented on glibc, only approved on musl,
//!   for a qualified constant musl's headers lack); the modules behind the
//!   glibc-or-test form of that gate hold no site and are no row's, and
//!   every gated import names a module behind the same gate. So a musl
//!   build compiles the glibc build's sites less the withheld rows
//!   (`scan`).
//!   `check-abi` proves each library's declarations on its own target.

mod allowlist;
mod binding;
mod contract;
mod gaps;
mod gate;
pub(crate) mod grammar;
pub(crate) mod inventory;
pub(crate) mod operand;
pub(crate) mod pin;
mod resolve;
pub(crate) mod scan;
mod self_test;
mod source_proof;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::json;
use crate::metadata::{self, Workspace};
use crate::pure::{first_error, matrix, toolchain_targets};
use crate::rust_source;
use crate::{Command, Error};
use contract::Contract;
use inventory::{Inventory, Row};
use resolve::{Class, Modules};
use scan::{Scan, SiteKind};

#[cfg(test)]
mod tests;

const CHECK: &str = "check-os";

/// The crate that may hold `unsafe` (ADR 0005, point 1.1).
pub(crate) const CRATE: &str = "ironafs-os";

/// The target-directory subdirectory of `check-os`'s Cargo runs, all with
/// the pinned compiler and no wrapper (`pin::pin_cargo`): apart from
/// `check-abi`'s builds, whose compiler Cargo selects, so no artifact,
/// build-script output or dependency-info file of those is reused here.
pub(crate) const PINNED_BUILD_DIR: &str = "xtask-check-os-pinned";

/// The copy of the ADR's table, relative to the crate's directory.
pub(crate) const SITES: &str = "sites.json";

/// The targets of ADR 0005, point 5.3: the check's reference copy of the
/// list, kept apart from the build script's gate and never read from it.
/// Review ties it to the point's text; a change to it or to the gate's
/// list without the other fails the check.
pub(crate) const ALLOWLIST: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "aarch64-pc-windows-msvc",
];

/// Each musl target and the glibc target of its architecture.
const MUSL_GNU: [(&str, &str); 2] = [
    ("x86_64-unknown-linux-musl", "x86_64-unknown-linux-gnu"),
    ("aarch64-unknown-linux-musl", "aarch64-unknown-linux-gnu"),
];

/// The text of the crate root's guard, which a build for a target whose
/// cfg set differs from every listed one's reports where the gate is not
/// run.
const ALLOWLIST_ERROR: &str = "ironafs-os builds only for the targets of ADR 0005, point 5.3";

/// Whether the check builds `target` from the toolchain file's targets:
/// every allowlisted target but musl. A musl target is built as well
/// wherever its standard library is installed in the pinned sysroot (each
/// native musl CI lane installs it and requires it in the report), and
/// its own build's files are compared with the copy like any other.
fn built_here(target: &str) -> bool {
    ALLOWLIST.contains(&target) && !target.ends_with("-musl")
}

/// For each target, the files (relative to the crate) the compiler read
/// for it.
pub(crate) type Compiled = BTreeMap<String, BTreeSet<PathBuf>>;

/// One file of the crate: its path relative to the crate's directory and
/// what it holds.
#[derive(Debug)]
pub(crate) struct CrateFile {
    pub(crate) path: PathBuf,
    pub(crate) scan: Scan,
    pub(crate) tokens: Vec<rust_source::Token>,
    line_starts: Vec<usize>,
    /// What the row grammar finds in it, reported if it is a row's file.
    pub(crate) grammar: grammar::Checked,
}

impl CrateFile {
    /// The file at `path` (relative to the crate) holding `text`, read as
    /// the check reads every file of the crate: tokens, then sites by the
    /// place its path gives it.
    pub(crate) fn read(path: PathBuf, text: &str) -> Result<Self, rust_source::LexError> {
        let tokens = rust_source::tokens_with_c_strings(text)?;
        let scan = scan::scan(&tokens, scan::place_of(&path));
        let module = top_module(&path).unwrap_or_default();
        let top = resolve::module_path(&path).as_deref() == Some(module.as_str());
        let grammar = grammar::check(&tokens, &scan.facts, !scan.sites.is_empty(), &module, top);
        let line_starts = std::iter::once(0)
            .chain(
                text.chars()
                    .enumerate()
                    .filter_map(|(at, ch)| (ch == '\n').then_some(at + 1)),
            )
            .collect();
        Ok(Self {
            path,
            scan,
            tokens,
            line_starts,
            grammar,
        })
    }

    fn location(&self, at: usize) -> String {
        self.tokens.get(at).map_or_else(
            || format!("{}:1:1", self.path.display()),
            |token| {
                let start = self
                    .line_starts
                    .get(token.line.saturating_sub(1))
                    .copied()
                    .unwrap_or(0);
                format!(
                    "{}:{}:{}",
                    self.path.display(),
                    token.line,
                    token.start.saturating_sub(start) + 1
                )
            },
        )
    }
}

/// One broken rule.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Violation {
    /// `unsafe`, a foreign item or `#[link]` outside the crate.
    Outside { file: PathBuf, line: usize },
    /// A rule of the site reader, in a file of the crate.
    Rule {
        file: PathBuf,
        line: usize,
        what: &'static str,
    },
    /// A file the token reader could not read.
    Unreadable { file: PathBuf, error: String },
    /// A site with no named expectation.
    Unnamed { file: PathBuf, line: usize },
    /// A site whose id is no row of the table.
    Unknown {
        file: PathBuf,
        line: usize,
        id: String,
    },
    /// A site outside its row's module.
    OutsideModule {
        file: PathBuf,
        line: usize,
        id: String,
        module: String,
    },
    /// A site in a file no target compiles.
    NotCompiled {
        file: PathBuf,
        line: usize,
        id: String,
    },
    /// What a target's code holds for a row differs from the copy.
    Mismatch {
        target: String,
        id: String,
        expected: Vec<String>,
        found: Vec<String>,
    },
    /// What a target's code holds for an implemented row departs from the
    /// row's clauses in the ADR's table (point 2).
    Binding {
        target: String,
        id: String,
        what: String,
    },
    /// A file the compiler read for a target that this check did not scan.
    NotScanned { target: String, file: PathBuf },
    /// The gaps found depart from the pinned list (`gaps`).
    Gap(String),
    /// The copy departs from the ADR or from its own rules.
    Inventory(String),
    /// A target was not built as the allowlist requires.
    Target { target: String, what: String },
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outside { file, line } => {
                write!(formatter, "{}:{line}: {}", file.display(), scan::OUTSIDE)
            }
            Self::Rule { file, line, what } => {
                write!(formatter, "{}:{line}: {what}", file.display())
            }
            Self::Unreadable { file, error } => write!(
                formatter,
                "{}: not readable as Rust source ({error}), so its sites cannot be counted",
                file.display()
            ),
            Self::Unnamed { file, line } => write!(
                formatter,
                "{}:{line}: a site with no #[expect(unsafe_code, reason = \"<site id>\")] on its \
                 statement or item (ADR 0005, point 6.1)",
                file.display()
            ),
            Self::Unknown { file, line, id } => write!(
                formatter,
                "{}:{line}: site id `{id}` is no row of ADR 0005's table (point 2)",
                file.display()
            ),
            Self::OutsideModule {
                file,
                line,
                id,
                module,
            } => write!(
                formatter,
                "{}:{line}: a `{id}` site outside its module `{module}`, as sites.json records it",
                file.display()
            ),
            Self::NotCompiled { file, line, id } => write!(
                formatter,
                "{}:{line}: a `{id}` site in a file no allowlisted target compiles, so no \
                 target's count sees it",
                file.display()
            ),
            Self::Mismatch {
                target,
                id,
                expected,
                found,
            } => write!(
                formatter,
                "{target}: `{id}` holds [{}] where sites.json records [{}] (ADR 0005, point 6.7)",
                found.join(", "),
                expected.join(", ")
            ),
            Self::Binding { target, id, what } => {
                write!(formatter, "{target}: `{id}` {what} (ADR 0005, point 2)")
            }
            Self::NotScanned { target, file } => write!(
                formatter,
                "{target}: the compiler read {}, which this check did not scan, so its sites \
                 went uncounted",
                file.display()
            ),
            Self::Inventory(problem) | Self::Gap(problem) => write!(formatter, "{problem}"),
            Self::Target { target, what } => write!(formatter, "{target}: {what}"),
        }
    }
}

/// What a row holds, one entry per site, sorted: an extern block with its
/// link and functions, a block with its operation, an impl.
fn describe(kind: &SiteKind) -> String {
    match kind {
        SiteKind::Extern { abi, link, items } => {
            let mut names: Vec<String> = items
                .iter()
                .map(|item| {
                    let safety = if item.safe { "safe fn" } else { "fn" };
                    format!("{safety} {}", item.name)
                })
                .collect();
            names.sort();
            format!(
                "extern \"{abi}\" block (link {}): {}",
                link.as_deref().unwrap_or("none"),
                names.join(" ")
            )
        }
        SiteKind::Block {
            operation,
            arguments,
        } => format!("block: {operation}({})", arguments.join(", ")),
        SiteKind::Impl {
            trait_path,
            self_type,
        } => format!("impl {trait_path} for {self_type}"),
        SiteKind::StandInFn => "Miri stand-in function".to_owned(),
    }
}

/// What the copy records for a row: empty when it is not implemented on the
/// target.
fn expected_for(row: &Row, target: &str) -> Vec<String> {
    let Some(code) = row.code.as_ref().filter(|_| row.implemented_on(target)) else {
        return Vec::new();
    };
    let mut kinds: Vec<SiteKind> = code
        .extern_blocks
        .iter()
        .map(|block| SiteKind::Extern {
            abi: block.abi.clone(),
            link: block.link.clone(),
            items: block.items.clone(),
        })
        .collect();
    kinds.extend(code.blocks.iter().map(|block| SiteKind::Block {
        operation: block.operation.clone(),
        arguments: block.arguments.clone(),
    }));
    kinds.extend(
        code.impls
            .iter()
            .map(|(trait_path, self_type)| SiteKind::Impl {
                trait_path: trait_path.clone(),
                self_type: self_type.clone(),
            }),
    );
    let mut described: Vec<String> = kinds.iter().map(describe).collect();
    described.sort();
    described
}

/// Whether `file` (relative to the crate) is in `module`: `src/<module>.rs`
/// or under `src/<module>/`.
pub(crate) fn in_module(file: &Path, module: &str) -> bool {
    file == Path::new("src").join(format!("{module}.rs")) || in_module_directory(file, module)
}

/// Whether `file` (relative to the crate) is under `src/<module>/`, the
/// scope of the row's ABI declarations.
pub(crate) fn in_module_directory(file: &Path, module: &str) -> bool {
    file.starts_with(Path::new("src").join(module))
}

/// The module a file of the crate sits in at the crate root's level:
/// `src/<m>.rs` and every file under `src/<m>/` are in `<m>`.
pub(crate) fn top_module(file: &Path) -> Option<String> {
    let inside = file.strip_prefix("src").ok()?;
    let first = inside.components().next()?.as_os_str().to_str()?;
    Some(first.strip_suffix(".rs").unwrap_or(first).to_owned())
}

/// The crate's files outside a row that its root gates as test-only or
/// Miri-only: never compiled for an allowlisted target's library.
const TEST_OR_MIRI_ONLY: &[&str] = &[
    "src/descriptors.rs",
    "src/dump/harness.rs",
    "src/stand_in_errno.rs",
];

/// Whether `file` is a test file (a `tests.rs` or a file under a `tests`
/// directory), a Miri stand-in (`stand_in.rs`) or a test-only or
/// Miri-only file of the crate root (`TEST_OR_MIRI_ONLY`): never a row's
/// file, and never compiled for an allowlisted target's library.
fn test_or_stand_in(file: &Path) -> bool {
    file.file_name()
        .is_some_and(|name| name == "tests.rs" || name == "stand_in.rs")
        || file.components().any(|part| part.as_os_str() == "tests")
        || TEST_OR_MIRI_ONLY.iter().any(|only| file == Path::new(only))
}

/// The module of each row of the table: its recorded one, or for a row
/// with no code its id with `-` read as `_`; with whether it has code.
pub(crate) fn row_modules(inventory: &Inventory) -> BTreeMap<String, bool> {
    inventory
        .rows
        .iter()
        .map(|row| match &row.code {
            Some(code) => (code.module.clone(), true),
            None => (row.id.replace('-', "_"), false),
        })
        .fold(BTreeMap::new(), |mut modules, (module, coded)| {
            *modules.entry(module).or_default() |= coded;
            modules
        })
}

/// What a target's rows are bound against: the target, the crate's files,
/// those it compiles, and their modules.
struct Bound<'a> {
    target: &'a str,
    files: &'a [CrateFile],
    read: &'a BTreeSet<PathBuf>,
    modules: &'a Modules<'a>,
    admitted: bool,
    evidence: &'a binding::CurrentEvidence,
}

/// The departures of each row implemented on the context's target from its
/// clauses.
fn row_bindings(
    inventory: &Inventory,
    contracts: &BTreeMap<&str, Result<Contract, Vec<String>>>,
    observed: &BTreeMap<&str, Vec<binding::Observed<'_>>>,
    context: &Bound<'_>,
    records: &mut Vec<operand::Record>,
) -> Vec<Violation> {
    let target = context.target;
    let mut violations = Vec::new();
    for row in inventory
        .rows
        .iter()
        .filter(|row| row.implemented_on(target))
    {
        let sites = observed.get(row.id.as_str()).map_or(&[][..], Vec::as_slice);
        let what = match contracts.get(row.id.as_str()) {
            Some(Ok(contract)) => clause_problems(row, contract, sites, context, records),
            Some(Err(problems)) => problems
                .iter()
                .map(|problem| format!("has clauses this check cannot read: {problem}"))
                .collect(),
            None => vec!["has no clauses this check can find".to_owned()],
        };
        violations.extend(what.into_iter().map(|what| Violation::Binding {
            target: target.to_owned(),
            id: row.id.clone(),
            what,
        }));
    }
    violations
}

/// The modules of the rows with no code, which no path may enter.
fn closed_modules(row_modules: &BTreeMap<String, bool>) -> BTreeSet<String> {
    row_modules
        .iter()
        .filter(|(_, coded)| !**coded)
        .map(|(module, _)| module.clone())
        .collect()
}

/// The row module `file` is a row's own file of, under the grammar: a
/// file of a row with code, not a test or a stand-in.
pub(crate) fn row_file(file: &Path, modules: &BTreeMap<String, bool>) -> Option<String> {
    let module = top_module(file)?;
    (modules.get(&module) == Some(&true) && !test_or_stand_in(file)).then_some(module)
}

/// The names and paths the grammar leaves to resolution, resolved on a
/// target: a pattern's constant or constructor, an imported name in a
/// pattern, an impl's trait.
pub(crate) fn name_ref_problem(
    modules: &Modules<'_>,
    file: &Path,
    name: &grammar::NameRef,
) -> Option<&'static str> {
    use grammar::{Def, Shape, Want};
    use resolve::{Listed, Target};
    let resolved = modules.resolve(&name.path, file);
    let shape = resolved
        .as_ref()
        .ok()
        .and_then(|resolved| match &resolved.target {
            Target::Item { def, .. } => match def {
                Def::Const => Some(Shape::Unit),
                Def::Struct(shape) => Some(*shape),
                _ => None,
            },
            Target::Variant(shape) => Some(*shape),
            Target::External => match resolve::listed(&resolved.path) {
                Some(Listed::Variant(shape)) => Some(shape),
                _ => None,
            },
            Target::Module(_) | Target::Primitive => None,
        });
    match name.want {
        Want::Trait => {
            let listed = resolved
                .ok()
                .filter(|resolved| resolved.target == Target::External)
                .and_then(|resolved| resolve::listed(&resolved.path));
            (listed != Some(Listed::ImplTrait)).then_some(grammar::IMPL_TRAIT)
        }
        Want::Constant => (shape != Some(Shape::Unit)).then_some(grammar::PATTERN_KIND),
        Want::Constructor => (shape != Some(Shape::Tuple)).then_some(grammar::PATTERN_KIND),
        Want::Imported => {
            let refused_kind = shape == Some(grammar::Shape::Tuple)
                || matches!(
                    &resolved,
                    Ok(resolve::Resolved {
                        target: Target::Item {
                            def: Def::Static | Def::ExternStatic,
                            ..
                        },
                        ..
                    })
                );
            if shape == Some(Shape::Unit) {
                None
            } else if refused_kind {
                Some(grammar::PATTERN_KIND)
            } else {
                Some(grammar::BINDING_SHADOWS)
            }
        }
    }
}

/// The files `target` compiles, each a row's own file or a shared one,
/// for resolution.
fn target_modules<'a>(
    target: &str,
    files: &'a [CrateFile],
    read: &BTreeSet<PathBuf>,
    row_modules: &BTreeMap<String, bool>,
    closed: &BTreeSet<String>,
) -> Modules<'a> {
    Modules::new(
        target,
        files
            .iter()
            .filter(|file| read.contains(&file.path))
            .map(|file| {
                let class = if row_file(&file.path, row_modules).is_some() {
                    Class::Row
                } else {
                    Class::Shared
                };
                (file.path.as_path(), &file.scan.facts, class)
            }),
        closed.clone(),
    )
}

/// The rules the names a target's row files leave to resolution break
/// there (`name_ref_problem`), each with its file and line.
fn name_rules(
    modules: &Modules<'_>,
    files: &[CrateFile],
    read: &BTreeSet<PathBuf>,
    row_modules: &BTreeMap<String, bool>,
) -> Vec<(PathBuf, usize, &'static str)> {
    let mut found = Vec::new();
    for file in files
        .iter()
        .filter(|file| read.contains(&file.path) && row_file(&file.path, row_modules).is_some())
    {
        for name in &file.grammar.refs {
            if let Some(what) = name_ref_problem(modules, &file.path, name) {
                found.push((file.path.clone(), name.line, what));
            }
        }
    }
    found
}

/// Violations and established operand proofs from one comparison.
#[derive(Debug, Default)]
pub(crate) struct Comparison {
    pub(crate) violations: Vec<Violation>,
    pub(crate) records: Vec<operand::Record>,
}

/// Compares the crate's files with the copy, for each target in
/// `compiled`, which maps a target to the files (relative to the crate)
/// the compiler read for it.
pub(crate) fn compare(
    inventory: &Inventory,
    files: &[CrateFile],
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
) -> Comparison {
    compare_with_evidence(inventory, files, compiled, &binding::CurrentEvidence::new())
}

pub(crate) fn compare_with_evidence(
    inventory: &Inventory,
    files: &[CrateFile],
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
    evidence: &binding::CurrentEvidence,
) -> Comparison {
    let mut violations = Vec::new();
    let mut records = Vec::new();
    let row_modules = row_modules(inventory);
    let closed = closed_modules(&row_modules);
    violations.extend(file_violations(inventory, files, compiled, &row_modules));
    let scanned: BTreeSet<&PathBuf> = files.iter().map(|file| &file.path).collect();
    // The table governs the binding; the copy's cells are held equal to
    // it. A row whose cells do not read fails here too wherever it is
    // implemented, so the comparison never passes a row it cannot read.
    let contracts: BTreeMap<&str, Result<Contract, Vec<String>>> = inventory
        .rows
        .iter()
        .map(|row| (row.id.as_str(), Contract::read(&row.columns)))
        .collect();
    let mut resolved_rules: BTreeSet<(PathBuf, usize, &'static str)> = BTreeSet::new();
    for (target, read) in compiled {
        for path in read.iter().filter(|path| !scanned.contains(path)) {
            violations.push(Violation::NotScanned {
                target: target.clone(),
                file: path.clone(),
            });
        }
        let modules = target_modules(target, files, read, &row_modules, &closed);
        let names = name_rules(&modules, files, read, &row_modules);
        let admitted = names.is_empty()
            && files
                .iter()
                .filter(|file| read.contains(&file.path))
                .all(|file| {
                    file.scan.problems.is_empty()
                        && (row_file(&file.path, &row_modules).is_none()
                            || file.grammar.problems.is_empty())
                });
        resolved_rules.extend(names);
        // A test file or a stand-in is never compiled into a target's
        // library; one that is would be read as neither a row's file nor
        // a shared one.
        resolved_rules.extend(
            read.iter()
                .filter(|path| test_or_stand_in(path))
                .map(|path| (path.clone(), 0, TEST_COMPILED)),
        );
        let mut found: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut observed: BTreeMap<&str, Vec<binding::Observed<'_>>> = BTreeMap::new();
        for file in files.iter().filter(|file| read.contains(&file.path)) {
            for site in &file.scan.sites {
                if let Some(id) = &site.id {
                    // A stand-in is never compiled for a target; if it were,
                    // its sites count, under its own name, and mismatch.
                    found.entry(id).or_default().push(describe(&site.kind));
                    observed.entry(id).or_default().push(binding::Observed {
                        file: &file.path,
                        site,
                    });
                }
            }
        }
        let context = Bound {
            target,
            files,
            read,
            modules: &modules,
            admitted,
            evidence,
        };
        violations.extend(row_bindings(
            inventory,
            &contracts,
            &observed,
            &context,
            &mut records,
        ));
        violations.extend(
            found
                .iter()
                .filter(|(id, _)| id.ends_with(scan::STAND_IN))
                .map(|(id, held)| Violation::Mismatch {
                    target: target.clone(),
                    id: (*id).to_owned(),
                    expected: Vec::new(),
                    found: held.clone(),
                }),
        );
        for row in &inventory.rows {
            let expected = expected_for(row, target);
            let mut held = found.remove(row.id.as_str()).unwrap_or_default();
            held.sort();
            if held != expected {
                violations.push(Violation::Mismatch {
                    target: target.clone(),
                    id: row.id.clone(),
                    expected,
                    found: held,
                });
            }
        }
    }
    violations.extend(
        resolved_rules
            .into_iter()
            .map(|(file, line, what)| Violation::Rule { file, line, what }),
    );
    Comparison {
        violations,
        records,
    }
}

fn file_violations(
    inventory: &Inventory,
    files: &[CrateFile],
    compiled: &Compiled,
    row_modules: &BTreeMap<String, bool>,
) -> Vec<Violation> {
    let mut violations = Vec::new();
    for file in files {
        // A row's own file is held to the grammar too.
        let grammar = row_file(&file.path, row_modules).map(|_| &file.grammar.problems);
        violations.extend(
            file.scan
                .problems
                .iter()
                .chain(grammar.into_iter().flatten())
                .map(|problem| Violation::Rule {
                    file: file.path.clone(),
                    line: problem.line,
                    what: problem.what,
                }),
        );
        let compiled_somewhere = compiled.values().any(|set| set.contains(&file.path));
        violations.extend(site_violations(inventory, file, compiled_somewhere));
    }
    violations.extend(stand_in_mismatches(inventory, files));
    violations.extend(glibc_only_mismatch(inventory, files));
    violations
}

/// How an implemented row's code on `target` departs from its clauses:
/// the site comparison, callbacks, ABI facts, safe calls and source proofs.
fn clause_problems(
    row: &Row,
    contract: &Contract,
    sites: &[binding::Observed<'_>],
    context: &Bound<'_>,
    records: &mut Vec<operand::Record>,
) -> Vec<String> {
    let Bound {
        target,
        files,
        read,
        modules,
        admitted,
        evidence,
    } = *context;
    let files: Vec<&CrateFile> = files
        .iter()
        .filter(|file| read.contains(&file.path))
        .collect();
    let compiled: Vec<binding::Compiled<'_>> = files
        .iter()
        .map(|file| binding::Compiled {
            path: file.path.as_path(),
            scan: &file.scan,
            row: modules.class_of(&file.path) == Some(Class::Row),
        })
        .collect();
    let reader = row
        .code
        .as_ref()
        .filter(|_| admitted)
        .map(|code| operand::Reader::new(&row.id, target, code, &files, modules));
    let record_start = records.len();
    let mut what = binding::checked(
        contract,
        target,
        sites,
        modules,
        reader.as_ref().map(|reader| {
            (
                reader,
                &mut *records,
                binding::Reviewed {
                    row,
                    current: evidence,
                },
            )
        }),
    );
    what.extend(binding::callback_problems(contract, target));
    what.extend(binding::origin_problems(contract, target));
    what.extend(binding::safe_call_problems(
        contract,
        target,
        &compiled,
        modules,
        sites,
        reader.as_ref().map(|reader| (reader, &mut *records)),
    ));
    let Some(code) = &row.code else {
        what.push("is implemented here, but its code is not recorded".to_owned());
        return what;
    };
    what.extend(binding::fact_problems(contract, target, code, modules));
    if what.is_empty()
        && let Some(reader) = reader.as_ref()
        && files.len() == read.len()
        && files.iter().all(|file| !test_or_stand_in(&file.path))
    {
        what.extend(source_proof::problems(
            contract,
            target,
            reader,
            sites,
            records.get(record_start..).unwrap_or_default(),
        ));
    }
    what
}

/// The clauses of the implemented rows this check does not yet establish,
/// by row, clause and reason, with the targets each holds on: reported
/// beside a passing result as gaps, never as held (`binding::unchecked`).
pub(crate) fn unchecked(inventory: &Inventory, compiled: &Compiled) -> gaps::Found {
    unchecked_with_evidence(inventory, compiled, &binding::CurrentEvidence::new())
}

fn unchecked_with_evidence(
    inventory: &Inventory,
    compiled: &Compiled,
    evidence: &binding::CurrentEvidence,
) -> gaps::Found {
    let mut gaps = gaps::Found::new();
    for row in &inventory.rows {
        // A row whose clauses do not read has no gaps to list: the
        // comparison fails it on every target it is implemented on.
        let Ok(contract) = Contract::read(&row.columns) else {
            continue;
        };
        let reviewed = binding::Reviewed {
            row,
            current: evidence,
        };
        for target in compiled.keys().filter(|target| row.implemented_on(target)) {
            for (clause, reason) in binding::unchecked(&contract, target, Some(&reviewed)) {
                gaps.entry((row.id.clone(), clause, reason))
                    .or_default()
                    .push(target.clone());
            }
        }
    }
    gaps
}

/// Why the crate root's glibc-only gates differ from the copy.
pub(crate) const GLIBC_ONLY: &str = "the crate root's glibc-only gates (`#[cfg(all(target_os = \
                                     \"linux\", target_env = \"gnu\"))] mod ...;`) must gate \
                                     exactly the modules of the rows sites.json implements on \
                                     glibc and only approves on musl, so a musl build holds \
                                     what the copy says (ADR 0005, sheet 14)";

/// Why a module behind the crate root's glibc-or-test gate is refused.
pub(crate) const GLIBC_OR_TEST_MODULE: &str = "a module behind the crate root's glibc-or-test \
                                               gate (`#[cfg(any(test, all(target_os = \
                                               \"linux\", target_env = \"gnu\")))] mod ...;`) \
                                               holds no site and is no row's module, since a \
                                               musl build leaves it out whatever the copy says \
                                               (ADR 0005, sheet 14)";

/// Why a gated import of the crate root is refused.
pub(crate) const GLIBC_IMPORT: &str = "a glibc-gated import of the crate root (`pub use \
                                       NAME::...;`) names a module behind the same gate, so \
                                       a musl build hides no public item of a module it \
                                       compiles (ADR 0005, sheet 14)";

/// The crate root's glibc-only gated modules, against the modules of the
/// rows the copy implements on glibc and only approves on musl; its
/// glibc-or-test modules, against the files that hold sites and the rows'
/// modules; and its gated imports, against the gates of the modules they
/// name. These are checked from the source on every run, so they hold for
/// a musl build whether or not this run builds one: the comparison of a
/// musl build's own files with the copy runs only for each musl target
/// whose standard library is installed in the pinned sysroot.
fn glibc_only_mismatch(inventory: &Inventory, files: &[CrateFile]) -> Vec<Violation> {
    let root = Path::new("src").join("lib.rs");
    let root_scans: Vec<&Scan> = files
        .iter()
        .filter(|file| file.path == root)
        .map(|file| &file.scan)
        .collect();
    let mut violations = Vec::new();
    let rule = |line, what| Violation::Rule {
        file: root.clone(),
        line,
        what,
    };
    for (module, line) in root_scans.iter().flat_map(|scan| &scan.glibc_or_test) {
        let holds_site = files
            .iter()
            .any(|file| in_module(&file.path, module) && !file.scan.sites.is_empty());
        let row_module = inventory
            .rows
            .iter()
            .filter_map(|row| row.code.as_ref())
            .any(|code| code.module == *module);
        if holds_site || row_module {
            violations.push(rule(*line, GLIBC_OR_TEST_MODULE));
        }
    }
    for import in root_scans.iter().flat_map(|scan| &scan.glibc_imports) {
        let gated_alike = root_scans.iter().any(|scan| {
            if import.or_test {
                scan.glibc_or_test
                    .iter()
                    .any(|(module, _)| *module == import.module)
            } else {
                scan.glibc_only.contains(&import.module)
            }
        });
        if !gated_alike {
            violations.push(rule(import.line, GLIBC_IMPORT));
        }
    }
    let mut gated: Vec<&str> = root_scans
        .iter()
        .flat_map(|scan| scan.glibc_only.iter().map(String::as_str))
        .collect();
    gated.sort_unstable();
    let mut withheld: Vec<&str> = inventory
        .rows
        .iter()
        .filter(|row| inventory::withheld_on_musl(row))
        .filter_map(|row| row.code.as_ref().map(|code| code.module.as_str()))
        .collect();
    withheld.sort_unstable();
    if gated != withheld {
        violations.push(rule(0, GLIBC_ONLY));
    }
    violations
}

/// The rules each site of one file must meet on its own: a name, a known
/// row (or a stand-in's), its row's module, and a file some target
/// compiles.
fn site_violations(
    inventory: &Inventory,
    file: &CrateFile,
    compiled_somewhere: bool,
) -> Vec<Violation> {
    let mut violations = Vec::new();
    let row_of = |id: &str| inventory.rows.iter().find(|row| row.id == id);
    for site in &file.scan.sites {
        let line = site.line;
        let Some(id) = &site.id else {
            violations.push(Violation::Unnamed {
                file: file.path.clone(),
                line,
            });
            continue;
        };
        if let Some(base) = id.strip_suffix(scan::STAND_IN) {
            violations.extend(stand_in_violations(
                inventory,
                file,
                line,
                base,
                compiled_somewhere,
            ));
            continue;
        }
        if site.kind == SiteKind::StandInFn {
            violations.push(Violation::Rule {
                file: file.path.clone(),
                line,
                what: scan::UNSAFE_ITEM,
            });
        }
        let Some(row) = row_of(id) else {
            violations.push(Violation::Unknown {
                file: file.path.clone(),
                line,
                id: id.clone(),
            });
            continue;
        };
        if let Some(code) = &row.code
            && !in_module(&file.path, &code.module)
        {
            violations.push(Violation::OutsideModule {
                file: file.path.clone(),
                line,
                id: id.clone(),
                module: code.module.clone(),
            });
        }
        if !compiled_somewhere {
            violations.push(Violation::NotCompiled {
                file: file.path.clone(),
                line,
                id: id.clone(),
            });
        }
    }
    violations
}

/// Each row's Miri stand-ins against what the copy records for them: the
/// number of stand-in functions and each block's call and arguments.
fn stand_in_mismatches(inventory: &Inventory, files: &[CrateFile]) -> Vec<Violation> {
    let mut violations = Vec::new();
    for row in &inventory.rows {
        let id = format!("{}{}", row.id, scan::STAND_IN);
        let mut held: Vec<String> = files
            .iter()
            .flat_map(|file| &file.scan.sites)
            .filter(|site| site.id.as_deref() == Some(id.as_str()))
            .map(|site| describe(&site.kind))
            .collect();
        held.sort();
        let mut expected: Vec<String> = row
            .code
            .as_ref()
            .and_then(|code| code.stand_in.as_ref())
            .map_or_else(Vec::new, |stand_in| {
                let mut kinds: Vec<SiteKind> = stand_in
                    .blocks
                    .iter()
                    .map(|(operation, arguments)| SiteKind::Block {
                        operation: operation.clone(),
                        arguments: arguments.clone(),
                    })
                    .collect();
                kinds.extend((0..stand_in.functions).map(|_| SiteKind::StandInFn));
                kinds.iter().map(describe).collect()
            });
        expected.sort();
        if held != expected {
            violations.push(Violation::Mismatch {
                target: "cfg(miri)".to_owned(),
                id,
                expected,
                found: held,
            });
        }
    }
    violations
}

/// The rules for a Miri stand-in's site (ADR 0005, point 6.5): it stands
/// in for a row implemented somewhere, sits in that row's module in a file
/// named `stand_in.rs`, and is compiled for no target (only under Miri).
fn stand_in_violations(
    inventory: &Inventory,
    file: &CrateFile,
    line: usize,
    base: &str,
    compiled_somewhere: bool,
) -> Vec<Violation> {
    let id = format!("{base}{}", scan::STAND_IN);
    let module = inventory
        .rows
        .iter()
        .find(|row| row.id == base)
        .and_then(|row| row.code.as_ref())
        .map(|code| code.module.clone());
    let Some(module) = module else {
        return vec![Violation::Unknown {
            file: file.path.clone(),
            line,
            id,
        }];
    };
    let named = file
        .path
        .file_name()
        .is_some_and(|name| name == "stand_in.rs");
    let mut found = Vec::new();
    if !named || !in_module(&file.path, &module) {
        found.push(Violation::OutsideModule {
            file: file.path.clone(),
            line,
            id: id.clone(),
            module: format!("{module}, in a file named stand_in.rs"),
        });
    }
    if compiled_somewhere {
        found.push(Violation::Rule {
            file: file.path.clone(),
            line,
            what: STAND_IN_COMPILED,
        });
    }
    found
}

/// Why a stand-in compiled for a target is refused.
pub(crate) const TEST_COMPILED: &str = "a test file (`tests.rs`, or a file under `tests/`), a \
                                         Miri stand-in (`stand_in.rs`) or a test-only or \
                                         Miri-only file of the crate root is compiled into an \
                                         allowlisted target's library";

const STAND_IN_COMPILED: &str = "a Miri stand-in is compiled for an allowlisted target: it must be \
                                 built only under cfg(miri), in place of the foreign function";

/// Every `.rs` file under `dir`, skipping build output, hidden directories
/// and anything `skip` accepts.
fn rust_files(dir: &Path, skip: &dyn Fn(&Path) -> bool) -> Result<Vec<PathBuf>, Error> {
    let mut found = Vec::new();
    let excluded = |path: &Path| {
        skip(path)
            || path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name == "target" || (name.starts_with('.') && path.is_dir()))
    };
    rust_source::files(dir, &excluded, &mut found)?;
    Ok(found)
}

/// The confinement rule over every `.rs` file of the repository outside
/// the crate's directory.
fn outside_violations(
    root: &Path,
    crate_dir: &Path,
    violations: &mut Vec<Violation>,
    unread: &mut Vec<String>,
) {
    let files = Error::or_unread(rust_files(root, &|path| path == crate_dir), unread);
    for file in files.into_iter().flatten() {
        let shown = file.strip_prefix(root).unwrap_or(&file).to_path_buf();
        let text = fs::read_to_string(&file).map_err(Error::path_io("read source file", &file));
        let Some(text) = Error::or_unread(text, unread) else {
            continue;
        };
        match rust_source::tokens_with_strings(&text) {
            Ok(tokens) => {
                violations.extend(scan::outside_crate(&tokens).into_iter().map(|problem| {
                    Violation::Outside {
                        file: shown.clone(),
                        line: problem.line,
                    }
                }));
            }
            Err(error) => violations.push(Violation::Unreadable {
                file: shown,
                error: error.to_string(),
            }),
        }
    }
}

/// Reads and scans the crate's files; a file that is not Rust source is a
/// violation.
pub(crate) fn crate_files(
    crate_dir: &Path,
    violations: &mut Vec<Violation>,
    unread: &mut Vec<String>,
) -> Vec<CrateFile> {
    let mut files = Vec::new();
    let found = crate::pure::package_files(crate_dir, &crate_dir.join("target"));
    let (all, links) = Error::or_unread(found, unread).unwrap_or_default();
    for link in links {
        violations.push(Violation::Rule {
            file: link.strip_prefix(crate_dir).unwrap_or(&link).to_path_buf(),
            line: 0,
            what: SYMLINK,
        });
    }
    for file in all
        .into_iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "rs"))
    {
        let path = file.strip_prefix(crate_dir).unwrap_or(&file).to_path_buf();
        let text = fs::read_to_string(&file).map_err(Error::path_io("read source file", &file));
        let Some(text) = Error::or_unread(text, unread) else {
            continue;
        };
        match CrateFile::read(path.clone(), &text) {
            Ok(file) => files.push(file),
            Err(error) => violations.push(Violation::Unreadable {
                file: path,
                error: error.to_string(),
            }),
        }
    }
    files
}

/// Why a symbolic link in the crate is refused.
const SYMLINK: &str = "a symbolic link in ironafs-os: the compiler could read through it source \
                       this check does not scan";

/// Builds the crate's library for each target the toolchain names and
/// returns, for each allowlisted target built here, the files the compiler
/// read (relative to the crate), with the violations: an allowlisted
/// target missing from the toolchain, a build that failed or read nothing,
/// and a build for another target that the gate did not refuse in the
/// build script.
pub(crate) fn compiled_files(
    pinned: &pin::Pinned,
    workspace: &Workspace,
    crate_dir: &Path,
    build_dir: &Path,
    violations: &mut Vec<Violation>,
    unread: &mut Vec<String>,
) -> Result<Compiled, Error> {
    let toolchain_path = workspace.root.join("rust-toolchain.toml");
    let toolchain = fs::read_to_string(&toolchain_path)
        .map_err(Error::path_io("read toolchain file", &toolchain_path))?;
    let targets = toolchain_targets(&toolchain)?;
    violations.extend(
        ALLOWLIST
            .iter()
            .filter(|target| built_here(target) && !targets.iter().any(|found| found == *target))
            .map(|target| Violation::Target {
                target: (*target).to_owned(),
                what: "is in ADR 0005's allowlist but not in rust-toolchain.toml, so its sites \
                   are not counted"
                    .to_owned(),
            }),
    );
    let mut compiled = BTreeMap::new();
    let manifest = crate_dir.join("Cargo.toml");
    let member = crate_member(workspace)?;
    let build = |target: &str| {
        files_for(Some(pinned), workspace, crate_dir, build_dir, target)
            .map_err(|error| format!("{target}: {error}"))
    };
    for target in &targets {
        if !ALLOWLIST.contains(&target.as_str()) {
            let run = gate::cargo_run(
                pinned,
                &workspace.root,
                &manifest,
                &member.id,
                true,
                target,
                build_dir,
            )
            .map_err(|error| format!("{target}: {error}"));
            if let Some(run) = Error::or_unread(run, unread)
                && let Some(problem) = gate::cargo_problem(&run, target)
            {
                violations.push(Violation::Target {
                    target: target.clone(),
                    what: format!("is outside ADR 0005's allowlist, but {problem}"),
                });
            }
            continue;
        }
        match Error::or_unread(build(target), unread) {
            Some(Built::Files(files)) if built_here(target) => {
                compiled.insert(target.clone(), files);
            }
            Some(Built::Refused(error)) if built_here(target) => {
                violations.push(Violation::Target {
                    target: target.clone(),
                    what: error,
                });
            }
            _ => {}
        }
    }
    for target in ALLOWLIST
        .iter()
        .filter(|target| target.ends_with("-musl") && pinned.has_target(target))
    {
        match Error::or_unread(build(target), unread) {
            Some(Built::Files(files)) => {
                compiled.insert((*target).to_owned(), files);
            }
            Some(Built::Refused(error)) => violations.push(Violation::Target {
                target: (*target).to_owned(),
                what: error,
            }),
            None => {}
        }
    }
    Ok(compiled)
}

/// What one build of the crate's library showed.
pub(crate) enum Built {
    /// It built, and the compiler read these files (relative to the crate).
    Files(BTreeSet<PathBuf>),
    /// It failed, or read a file this check does not scan: why, with the
    /// compiler's first error.
    Refused(String),
}

/// Builds the crate's library for `target` and reads which of the crate's
/// files the compiler read, from its dependency-info file. A build that
/// does not list the crate's root among them shows nothing. `check-os`
/// gives the pinned compiler (and no wrapper); `check-abi`, which keeps its
/// own toolchain rules, gives none.
///
/// # Errors
///
/// Returns an error if cargo cannot be started, the crate's directory
/// cannot be resolved, or a build that succeeded does not show what the
/// compiler read.
pub(crate) fn files_for(
    pinned: Option<&pin::Pinned>,
    workspace: &Workspace,
    crate_dir: &Path,
    build_dir: &Path,
    target: &str,
) -> Result<Built, Error> {
    let crate_dir = fs::canonicalize(crate_dir).map_err(Error::path_io("resolve", crate_dir))?;
    let mut command = Command::new("cargo");
    command
        .current_dir(&workspace.root)
        .args(["check", "--locked", "--lib", "--quiet", "--package", CRATE])
        .args(["--message-format", "json-render-diagnostics", "--target"])
        .arg(target);
    if let Some(pinned) = pinned {
        pin::pinned_build(&mut command, pinned, build_dir)?;
    } else {
        command.arg("--target-dir").arg(build_dir);
        for name in crate::pure::CLEARED_ENVIRONMENT {
            command.env_remove(name);
        }
    }
    let output = command.output().map_err(Error::io("cargo check"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let error = stderr
            .lines()
            .find(|line| line.contains(ALLOWLIST_ERROR))
            .map_or_else(|| first_error(&output.stderr), str::to_owned);
        return Ok(Built::Refused(format!("the crate did not build: {error}")));
    }
    let messages = String::from_utf8_lossy(&output.stdout);
    let built = messages
        .lines()
        .filter_map(|line| json::parse(line).ok())
        .find_map(|message| {
            matrix::built(&message, workspace, build_dir)
                .filter(|built| built.triple.name == CRATE && built.triple.target == target)
        })
        .ok_or(Error::UnexpectedOutput("cargo check of ironafs-os"))?;
    let dep_info = fs::read_to_string(&built.dep_info).map_err(Error::path_io(
        "read dependency information",
        &built.dep_info,
    ))?;
    let mut files = BTreeSet::new();
    for file in &matrix::files_read(&dep_info, &workspace.root) {
        let inside = fs::canonicalize(file)
            .ok()
            .and_then(|file| file.strip_prefix(&crate_dir).ok().map(Path::to_path_buf))
            .filter(|file| file.extension().is_some_and(|extension| extension == "rs"));
        match inside {
            Some(file) => {
                files.insert(file);
            }
            None => {
                return Ok(Built::Refused(format!(
                    "the compiler read {}, which is not one of the crate's own .rs files, so \
                     this check did not scan it",
                    file.display()
                )));
            }
        }
    }
    if files.contains(&Path::new("src").join("lib.rs")) {
        Ok(Built::Files(files))
    } else {
        // Nothing shows which files the compiler read.
        Err(Error::UnexpectedOutput(
            "rustc: its dependency information lacks the root of ironafs-os",
        ))
    }
}

/// Reads the copy and the ADR and returns them, or the copy's problems.
pub(crate) fn read_inventory(
    root: &Path,
    crate_dir: &Path,
) -> Result<Result<Inventory, Vec<Violation>>, Error> {
    let sites_path = crate_dir.join(SITES);
    let sites =
        fs::read_to_string(&sites_path).map_err(Error::path_io("read site list", &sites_path))?;
    let adr_path = root.join(inventory::ADR);
    let adr = fs::read_to_string(&adr_path).map_err(Error::path_io("read ADR", &adr_path))?;
    let violations = |problems: Vec<_>| problems.into_iter().map(Violation::Inventory).collect();
    let inventory = match inventory::parse(&sites) {
        Ok(inventory) => inventory,
        Err(problems) => return Ok(Err(violations(problems))),
    };
    let problems = inventory::problems(&inventory, &adr);
    if problems.is_empty() {
        Ok(Ok(inventory))
    } else {
        Ok(Err(violations(problems)))
    }
}

/// The crate root's guard, evaluated on every built-in target's cfg set
/// (`cfgs`), must give the verdict derived from `reference`: a target
/// passes exactly when its whole cfg set equals a listed target's. Returns
/// the disagreements, in either direction, and a listed target the
/// compiler does not know, with the targets the guard accepts that the
/// list does not name.
pub(crate) fn guard_violations(
    guard: &allowlist::Expression,
    cfgs: &BTreeMap<String, allowlist::Cfg>,
    reference: &[&str],
) -> (Vec<Violation>, Vec<String>) {
    let mut violations: Vec<Violation> = reference
        .iter()
        .filter(|target| !cfgs.contains_key(**target))
        .map(|target| Violation::Target {
            target: (*target).to_owned(),
            what: "is in ADR 0005's allowlist, but the pinned compiler does not know it".to_owned(),
        })
        .collect();
    let listed: Vec<&allowlist::Cfg> = reference
        .iter()
        .filter_map(|target| cfgs.get(*target))
        .collect();
    let mut unlisted = Vec::new();
    for (target, cfg) in cfgs {
        let expected = listed.contains(&cfg);
        let accepted = allowlist::accepts(guard, cfg);
        if accepted && !reference.contains(&target.as_str()) {
            unlisted.push(target.clone());
        }
        let what = match (expected, accepted) {
            (true, false) => {
                "its cfg set equals a target of ADR 0005's allowlist, but the crate \
                              root's guard refuses it"
            }
            (false, true) => {
                "its cfg set differs from every target of ADR 0005's allowlist, but \
                              the crate root's guard accepts it"
            }
            _ => continue,
        };
        violations.push(Violation::Target {
            target: target.clone(),
            what: what.to_owned(),
        });
    }
    (violations, unlisted)
}

/// Why the build script Cargo registers for the crate (`registered`, from
/// Cargo's metadata) is not the gate this check proves, if it is not: it
/// must be `build.rs` in the crate's directory, by that very path, and a
/// regular file, not a symbolic link. Checked before the script is compiled or run, alone or
/// by Cargo.
pub(crate) fn build_script_problem(
    registered: Option<&Path>,
    crate_dir: &Path,
) -> Result<Option<String>, Error> {
    let expected = crate_dir.join(gate::BUILD_SCRIPT);
    let Some(registered) = registered else {
        return Ok(Some(
            "Cargo registers no build script for the crate".to_owned(),
        ));
    };
    match fs::symlink_metadata(&expected) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => {
            return Ok(Some(format!(
                "{} is not a regular file (a symbolic link or other): the gate must be the \
                 crate's own file",
                expected.display()
            )));
        }
        Err(error) => return Err(Error::path_io("read the build script", &expected)(error)),
    }
    // The path Cargo registers, as it registers it: another name for the
    // same file (a link, or `..` in the path) is not the crate's own
    // `build.rs`.
    Ok((registered != expected).then(|| {
        format!(
            "Cargo registers {} as the crate's build script, not {}",
            registered.display(),
            expected.display()
        )
    }))
}

/// Point 5.3's check of both layers of the refusal, before anything is
/// built: the gate's list and verdicts (`gate`), the guard's verdict on
/// every built-in target, and Cargo's refusal, in the build script, of
/// each target the guard accepts but the list does not name. Returns the
/// violations and those targets.
fn target_violations(
    pinned: &pin::Pinned,
    workspace: &Workspace,
    build_dir: &Path,
    cfgs: &BTreeMap<String, allowlist::Cfg>,
    violations: &mut Vec<Violation>,
    unread: &mut Vec<String>,
) -> Result<Vec<String>, Error> {
    let root = &workspace.root;
    let member = crate_member(workspace)?;
    let crate_dir = &member.dir;
    let targets: Vec<String> = cfgs.keys().cloned().collect();
    // The standalone gate goes to a directory of this process's own.
    let gate_dir = build_dir.join(format!("gate-{}", std::process::id()));
    let gate = gate_violations(
        pinned,
        root,
        &crate_dir.join(gate::BUILD_SCRIPT),
        &gate_dir,
        &targets,
        violations,
    );
    Error::or_unread(gate.and(crate::fixture::remove_dir(&gate_dir)), unread);
    let lib = crate_dir.join("src").join("lib.rs");
    let text = fs::read_to_string(&lib).map_err(Error::path_io("read crate root", &lib))?;
    let guard = match allowlist::guard_of(&text) {
        Ok(guard) => guard,
        Err(error) => {
            violations.push(Violation::Target {
                target: "every target".to_owned(),
                what: format!("the crate root's guard cannot be evaluated: {error}"),
            });
            return Ok(Vec::new());
        }
    };
    let (found, unlisted) = guard_violations(&guard, cfgs, ALLOWLIST);
    violations.extend(found);
    let manifest = crate_dir.join("Cargo.toml");
    for target in &unlisted {
        let run = gate::cargo_run(pinned, root, &manifest, &member.id, true, target, build_dir)
            .map_err(|error| format!("{target}: {error}"));
        if let Some(run) = Error::or_unread(run, unread)
            && let Some(problem) = gate::cargo_problem(&run, target)
        {
            violations.push(Violation::Target {
                target: target.clone(),
                what: format!(
                    "the crate root's guard accepts it and the list does not name it: {problem}"
                ),
            });
        }
    }
    Ok(unlisted)
}

/// The gate's list against the reference copy, and its verdicts, from its
/// own code (`script`) compiled alone with the pinned compiler into
/// `out_dir`, on each of `targets` and the special values.
pub(crate) fn gate_violations(
    pinned: &pin::Pinned,
    root: &Path,
    script: &Path,
    out_dir: &Path,
    targets: &[String],
    violations: &mut Vec<Violation>,
) -> Result<(), Error> {
    let gate_error = |what: String| Violation::Target {
        target: "the build script's gate".to_owned(),
        what,
    };
    let text =
        fs::read_to_string(script).map_err(Error::path_io("read the build script", script))?;
    match gate::listed(&text) {
        Ok(listed) => violations.extend(
            gate::list_problems(&listed, ALLOWLIST)
                .into_iter()
                .map(gate_error),
        ),
        Err(error) => violations.push(gate_error(error)),
    }
    let gate = match gate::Gate::compile(pinned, root, script, out_dir)? {
        Ok(gate) => gate,
        Err(error) => {
            violations.push(gate_error(error));
            return Ok(());
        }
    };
    violations.extend(
        gate::verdict_problems(&gate, ALLOWLIST, targets)?
            .into_iter()
            .map(|(target, what)| Violation::Target { target, what }),
    );
    Ok(())
}

/// Why naming a key that tells musl from glibc is refused.
pub(crate) const MUSL_KEY: &str = "names a cfg key whose value differs between the musl and glibc \
                                   targets (outside the crate root's allowlist), so a musl build \
                                   could compile other code than the glibc build whose status \
                                   it shares in sites.json";

/// Every use, in the crate's files, of a cfg key that tells musl from
/// glibc, other than `target_env` (the site reader's own rule) and the
/// crate root's allowlist.
pub(crate) fn musl_key_violations(
    crate_dir: &Path,
    keys: &BTreeSet<String>,
    violations: &mut Vec<Violation>,
    unread: &mut Vec<String>,
) {
    let found = crate::pure::package_files(crate_dir, &crate_dir.join("target"));
    let (files, _) = Error::or_unread(found, unread).unwrap_or_default();
    for file in files
        .iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "rs"))
    {
        let path = file.strip_prefix(crate_dir).unwrap_or(file).to_path_buf();
        let text = fs::read_to_string(file).map_err(Error::path_io("read source file", file));
        let Some(text) = Error::or_unread(text, unread) else {
            continue;
        };
        violations.extend(musl_key_uses(&path, &text, keys));
    }
}

/// The uses of `keys` in one file's text.
pub(crate) fn musl_key_uses(path: &Path, text: &str, keys: &BTreeSet<String>) -> Vec<Violation> {
    let Ok(tokens) = rust_source::tokens_with_strings(text) else {
        return Vec::new();
    };
    let allowlist = if path == Path::new("src/lib.rs") {
        allowlist::allowlist_range(&tokens)
    } else {
        None
    };
    tokens
        .iter()
        .enumerate()
        .filter(|(index, token)| {
            rust_source::ident(Some(token))
                .is_some_and(|word| word != "target_env" && keys.contains(word))
                && !allowlist
                    .as_ref()
                    .is_some_and(|range| range.contains(index))
        })
        .map(|(_, token)| Violation::Rule {
            file: path.to_path_buf(),
            line: token.line,
            what: MUSL_KEY,
        })
        .collect()
}

/// The crate's directory in the workspace.
pub(crate) fn crate_dir(workspace: &Workspace) -> Result<PathBuf, Error> {
    crate_member(workspace).map(|member| member.dir.clone())
}

/// The crate's member entry in the workspace's metadata.
pub(crate) fn crate_member(workspace: &Workspace) -> Result<&metadata::Member, Error> {
    workspace
        .members
        .iter()
        .find(|member| member.name == CRATE)
        .ok_or(Error::UnexpectedOutput(
            "cargo metadata: ironafs-os is not a member",
        ))
}

/// Checks this repository, or with `self_test` proves on planted changes
/// to the crate's own files that each rule is caught.
///
/// # Errors
///
/// Returns the violations found, or [`Error::Unverified`] if the check
/// could not run.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    let mut violations = Vec::new();
    let mut unread = Vec::new();
    check_workspace(self_test, &mut violations, &mut unread, output)
        .or_else(|error| Error::cut_short(CHECK, &violations, unread, error))
}

/// As [`run`]. An error may leave behind what was found, and what could not
/// be read, before it, which it does not repeat. The scans that need no
/// compiler come first.
fn check_workspace(
    self_test: bool,
    violations: &mut Vec<Violation>,
    unread: &mut Vec<String>,
    output: &mut impl Write,
) -> Result<(), Error> {
    let workspace = metadata::load(None, &[])?;
    let member = crate_member(&workspace)?;
    let crate_dir = &member.dir;
    let (mut files, mut outside) = (Vec::new(), 0);
    if !self_test {
        outside_violations(&workspace.root, crate_dir, violations, unread);
        outside = unread.len();
        files = crate_files(crate_dir, violations, unread);
    }
    let registered = member.build_script.as_deref();
    // Nothing below compiles or runs the script before it is known to be
    // the crate's own `build.rs`, and the compiler before it is the pin.
    if let Some(problem) = build_script_problem(registered, crate_dir)? {
        return Err(Error::rules(
            CHECK,
            &[Violation::Target {
                target: "the build script's gate".to_owned(),
                what: problem,
            }],
        ));
    }
    let pinned = match pin::resolve(&workspace.root)? {
        Ok(pinned) => pinned,
        Err(problem) => {
            return Err(Error::rules(
                CHECK,
                &[Violation::Target {
                    target: "every target".to_owned(),
                    what: problem,
                }],
            ));
        }
    };
    let build_dir = workspace.target_dir.join(PINNED_BUILD_DIR);
    let cfgs = allowlist::target_cfgs(&pinned, &workspace.root)?;
    let unlisted = target_violations(&pinned, &workspace, &build_dir, &cfgs, violations, unread);
    let unlisted = Error::or_unread(unlisted, unread).unwrap_or_default();
    let compiled = compiled_files(
        &pinned, &workspace, crate_dir, &build_dir, violations, unread,
    );
    let compiled = Error::or_unread(compiled, unread).unwrap_or_default();
    if !self_test
        && let Some(keys) = Error::or_unread(allowlist::musl_keys(&pinned, &workspace.root), unread)
    {
        musl_key_violations(crate_dir, &keys, violations, unread);
    }
    let inventory = match read_inventory(&workspace.root, crate_dir)? {
        Ok(inventory) => inventory,
        Err(problems) => return Err(Error::rules(CHECK, &problems)),
    };
    if self_test {
        Error::verdict(CHECK, &std::mem::take(violations), &std::mem::take(unread))?;
        return self_test::run(
            &self_test::Context {
                pinned: &pinned,
                root: &workspace.root,
                target_dir: &workspace.target_dir,
                crate_dir,
                cfgs: &cfgs,
            },
            &inventory,
            &compiled,
            output,
        );
    }
    // The comparison would take what is missing here for a mismatch.
    if unread.len() > outside {
        return Error::verdict(CHECK, &std::mem::take(violations), &std::mem::take(unread));
    }
    let evidence = binding::CurrentEvidence::new();
    let compared = compare_with_evidence(&inventory, &files, &compiled, &evidence);
    violations.extend(compared.violations);
    let gaps = unchecked_with_evidence(&inventory, &compiled, &evidence);
    let built: BTreeSet<&str> = compiled.keys().map(String::as_str).collect();
    violations.extend(
        gaps::problems(&gaps, gaps::PINNED, &built)
            .into_iter()
            .map(Violation::Gap),
    );
    Error::verdict(CHECK, &std::mem::take(violations), &std::mem::take(unread))?;
    let sites: usize = files.iter().map(|file| file.scan.sites.len()).sum();
    let implemented: Vec<&str> = inventory
        .rows
        .iter()
        .filter(|row| row.code.is_some())
        .map(|row| row.id.as_str())
        .collect();
    writeln!(
        output,
        "check-os: no unsafe outside {CRATE}; {} rows in sites.json match ADR 0005's table; \
         {sites} sites in {} files match the implemented rows ({}) on {}; the build script's gate \
         lists, accepts and refuses as ADR 0005 point 5.3 says; the crate root's guard gives the \
         list's verdict on every built-in target; Cargo refuses in the build script each target \
         whose cfg set equals a listed one's: {}",
        inventory.rows.len(),
        files.len(),
        implemented.join(", "),
        compiled.keys().cloned().collect::<Vec<_>>().join(", "),
        unlisted.join(", ")
    )
    .map_err(Error::io("report check-os"))?;
    report_gaps(&gaps, output)?;
    report_records(&compared.records, output)
}

fn report_records(records: &[operand::Record], output: &mut impl Write) -> Result<(), Error> {
    for record in records {
        writeln!(output, "check-os operand: {record}")
            .map_err(Error::io("report check-os operand proof"))?;
    }
    Ok(())
}

/// Writes the gaps `unchecked` found: what the check has not established,
/// so a passing run says what it does not prove.
fn report_gaps(gaps: &gaps::Found, output: &mut impl Write) -> Result<(), Error> {
    if gaps.is_empty() {
        return Ok(());
    }
    writeln!(
        output,
        "check-os: {} clauses of implemented rows are NOT yet checked (#343, #348), not held; each \
         is on the pinned list (os::gaps):",
        gaps.len()
    )
    .map_err(Error::io("report check-os"))?;
    for ((id, clause, reason), targets) in gaps {
        writeln!(
            output,
            "  {id}: `{clause}`: {reason}, on {}",
            targets.join(", ")
        )
        .map_err(Error::io("report check-os"))?;
    }
    Ok(())
}
