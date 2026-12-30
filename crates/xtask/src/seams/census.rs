// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Census of written seam implementations in Cargo targets and their modules.
//!
//! Resolves named traits along explicit paths and plain imports. Configuration
//! predicates are carried as source text. Unresolved source is reported
//! alongside the rows, without a claim about compiled target configurations.

pub(super) mod self_test;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::{CHECK, SEAMS, attribute_end, item_end, keyword};
use crate::Error;
use crate::metadata::{self, Member, Target, Workspace};
use crate::rust_source::{
    self, Token, TokenKind, angle_closing, closing, ident, is_path_sep, is_punct, line, punct,
};

#[derive(Clone, Copy)]
struct Root<'a> {
    member: &'a Member,
    target: &'a Target,
}

impl Root<'_> {
    fn library(self) -> bool {
        self.member.lib_root.as_ref() == Some(&self.target.root)
    }

    fn label(self) -> String {
        format!("{}:{}", self.target.kinds.join("+"), self.target.name)
    }
}

type ScopeId = usize;

#[derive(Default)]
struct Scope {
    root: usize,
    module: Vec<String>,
    module_parent: Option<ScopeId>,
    block_parent: Option<ScopeId>,
    block: Vec<usize>,
    cfg: Vec<String>,
    mod_cfg: Vec<String>,
    in_cfg_test_module: bool,
    globs: Vec<Vec<String>>,
    bindings: BTreeMap<String, Vec<Binding>>,
    uncertain_imports: BTreeSet<String>,
}

impl Scope {
    fn label(&self) -> String {
        let mut label = "crate".to_owned();
        for module in &self.module {
            label.push_str("::");
            label.push_str(module);
        }
        for block in &self.block {
            let _ = write!(label, "::{{line {block}}}");
        }
        label
    }
}

#[derive(Clone)]
enum Binding {
    Trait(Option<usize>),
    Module(ScopeId),
    Import(Vec<String>),
    ConditionalImport(Vec<String>),
    Other,
    Unresolved,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Site {
    file: PathBuf,
    line: usize,
}

impl Site {
    fn shown(&self) -> String {
        format!("{}:{}", display_path(&self.file), self.line)
    }
}

struct Implementation {
    scope: ScopeId,
    path: Vec<String>,
    self_type: Vec<String>,
    header: String,
    site: Site,
    cfg: Vec<String>,
}

/// How the census resolved the trait of a written `impl Trait for Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TraitResolution {
    Seam(&'static str),
    NonSeam,
    Unresolved,
}

/// One written trait implementation observed by the census.
pub(super) struct ObservedImpl {
    pub(super) krate: String,
    pub(super) library: bool,
    pub(super) target_kinds: Vec<String>,
    pub(super) module: Vec<String>,
    pub(super) in_block: bool,
    pub(super) in_cfg_test_module: bool,
    pub(super) self_type: Vec<String>,
    pub(super) header: String,
    pub(super) file: PathBuf,
    pub(super) line: usize,
    pub(super) resolution: TraitResolution,
}

/// The completed census report together with every observed trait impl and
/// every source file reached by a non-test Cargo target outside `cfg(test)`
/// modules.
pub(super) struct Inventory {
    report: Report,
    pub(super) impls: Vec<ObservedImpl>,
    pub(super) non_test_files: BTreeMap<PathBuf, PathBuf>,
}

impl Inventory {
    pub(super) fn write(&self, output: &mut impl Write) -> Result<(), Error> {
        self.report
            .write(output)
            .map_err(Error::io("report seam census"))
    }
}

pub(super) struct Source {
    chars: Vec<char>,
    pub(super) tokens: Vec<Token>,
    macro_names: BTreeSet<String>,
}

impl Source {
    pub(super) fn read(file: &Path) -> Result<Result<Self, String>, Error> {
        Ok(rust_source::read_with_source(file)?.map(|(text, tokens)| {
            let macro_names = tokens
                .windows(3)
                .filter_map(|window| {
                    (keyword(window, 0) == Some("macro_rules") && is_punct(window, 1, '!'))
                        .then(|| ident(window.get(2)))
                        .flatten()
                        .map(str::to_owned)
                })
                .collect();
            Self {
                chars: text.chars().collect(),
                tokens,
                macro_names,
            }
        }))
    }

    fn spelling(&self, start: usize, end: usize) -> String {
        let from = self
            .tokens
            .get(start)
            .map_or(self.chars.len(), |token| token.start);
        let to = self
            .tokens
            .get(end)
            .map_or(self.chars.len(), |token| token.start);
        self.chars
            .get(from..to)
            .unwrap_or_default()
            .iter()
            .collect()
    }
}

#[derive(Clone, Copy)]
struct ModuleSource<'a> {
    file: &'a Path,
    child_dir: &'a Path,
    path_dir: &'a Path,
    source: &'a Source,
    ancestors: &'a [PathBuf],
}

#[derive(Default)]
struct Report {
    declarations: BTreeMap<usize, Vec<Site>>,
    implementations: BTreeMap<usize, BTreeSet<String>>,
    unresolved: BTreeSet<(Site, String)>,
}

struct Census<'a> {
    workspace: &'a Workspace,
    canonical_root: &'a Path,
    roots: Vec<Root<'a>>,
    scopes: Vec<Scope>,
    root_scopes: Vec<ScopeId>,
    candidates: Vec<Implementation>,
    report: Report,
    linked: BTreeSet<PathBuf>,
    non_test_files: BTreeMap<PathBuf, PathBuf>,
    macros: BTreeMap<(PathBuf, String), (usize, usize)>,
    sources: &'a BTreeMap<PathBuf, Result<Source, String>>,
}

pub(super) fn collect(
    workspace: &Workspace,
    canonical_root: &Path,
    sources: &BTreeMap<PathBuf, Result<Source, String>>,
) -> Result<Inventory, Error> {
    let mut census = Census {
        workspace,
        canonical_root,
        roots: workspace
            .members
            .iter()
            .flat_map(|member| member.targets.iter().map(|target| Root { member, target }))
            .collect(),
        scopes: Vec::new(),
        root_scopes: Vec::new(),
        candidates: Vec::new(),
        report: Report::default(),
        linked: BTreeSet::new(),
        non_test_files: BTreeMap::new(),
        macros: BTreeMap::new(),
        sources,
    };
    for (root, target) in workspace
        .members
        .iter()
        .flat_map(|member| &member.targets)
        .enumerate()
    {
        let cfg = target
            .required_features
            .iter()
            .map(|feature| format!("required-feature({feature:?})"))
            .collect();
        let scope = census.add_scope(Scope {
            root,
            cfg,
            ..Scope::default()
        });
        census.root_scopes.push(scope);
        census.read_module(scope, &target.root, parent(&target.root), &[])?;
    }
    for (path, source) in sources {
        if !census.linked.contains(path) {
            let shown = census.shown(path);
            if let Err(error) = source {
                return Err(rule(format!(
                    "{}: not readable as Rust: {error}",
                    display_path(&shown)
                )));
            }
            census.note(
                &shown,
                1,
                "unlinked Rust source; no Cargo target module was established".to_owned(),
            );
        }
    }
    census.finish()
}

pub(super) fn display_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

fn parent(file: &Path) -> &Path {
    file.parent().unwrap_or(Path::new(""))
}

impl Census<'_> {
    fn add_scope(&mut self, scope: Scope) -> ScopeId {
        let index = self.scopes.len();
        self.scopes.push(scope);
        index
    }

    fn scope(&self, scope: ScopeId) -> Result<&Scope, Error> {
        self.scopes.get(scope).ok_or(Error::UnexpectedOutput(CHECK))
    }

    fn scope_mut(&mut self, scope: ScopeId) -> Result<&mut Scope, Error> {
        self.scopes
            .get_mut(scope)
            .ok_or(Error::UnexpectedOutput(CHECK))
    }

    fn shown(&self, file: &Path) -> PathBuf {
        file.strip_prefix(self.canonical_root)
            .or_else(|_| file.strip_prefix(&self.workspace.root))
            .unwrap_or(file)
            .to_path_buf()
    }

    fn read_module(
        &mut self,
        scope: ScopeId,
        file: &Path,
        directory: &Path,
        ancestors: &[PathBuf],
    ) -> Result<(), Error> {
        let canonical = file
            .canonicalize()
            .map_err(Error::path_io("locate source", file))?;
        let shown = self.shown(&canonical);
        if !canonical.starts_with(self.canonical_root) {
            self.note(
                &self.shown(file),
                1,
                "module source outside the workspace".to_owned(),
            );
            return Ok(());
        }
        if ancestors.contains(&canonical) {
            return Err(rule(format!(
                "{}: cyclic module reference",
                display_path(&shown)
            )));
        }
        self.linked.insert(canonical.clone());
        let current_scope = self.scope(scope)?;
        let current_root = self
            .roots
            .get(current_scope.root)
            .ok_or(Error::UnexpectedOutput(CHECK))?;
        let is_test_target = current_root.target.kinds.iter().all(|kind| kind == "test");
        if !is_test_target && !current_scope.in_cfg_test_module {
            self.non_test_files.insert(canonical.clone(), shown.clone());
        }
        let fallback;
        let source = if let Some(source) = self.sources.get(&canonical) {
            source
        } else {
            fallback = Source::read(&canonical)?;
            &fallback
        }
        .as_ref()
        .map_err(|error| {
            rule(format!(
                "{}: not readable as Rust: {error}",
                display_path(&shown)
            ))
        })?;
        validate_delimiters(&shown, &source.tokens)?;
        let mut ancestors = ancestors.to_vec();
        ancestors.push(canonical);
        self.walk(
            scope,
            ModuleSource {
                file: &shown,
                child_dir: directory,
                path_dir: parent(ancestors.last().map_or(file, PathBuf::as_path)),
                source,
                ancestors: &ancestors,
            },
            0..source.tokens.len(),
        )
    }

    fn walk(
        &mut self,
        scope: ScopeId,
        module: ModuleSource<'_>,
        range: std::ops::Range<usize>,
    ) -> Result<(), Error> {
        let ModuleSource { file, source, .. } = module;
        let tokens = &source.tokens;
        let mut at = range.start;
        while is_punct(tokens, at + 1, '!')
            && let Some(end) = attribute_end(tokens, at)
            && end <= range.end
        {
            self.inspect_attribute(file, tokens, at, end);
            if keyword(tokens, at + 3).is_some_and(is_cfg) {
                let cfg = one_line(source.spelling(at + 3, end - 1).trim());
                let is_test = is_cfg_test(&cfg);
                let current = self.scope_mut(scope)?;
                if is_test && current.block.is_empty() {
                    current.in_cfg_test_module = true;
                }
                current.cfg.push(cfg);
            }
            at = end;
        }
        while at < range.end {
            if let Some(end) = attribute_end(tokens, at) {
                self.inspect_attribute(file, tokens, at, end);
                at = end;
                continue;
            }
            if let Some(end) = self.opaque_macro_end(scope, module, at, range.start)? {
                at = end;
                continue;
            }
            if let Some(function) = function_keyword(tokens, at)
                && let Some(open) = item_body(tokens, function + 2)
                && let Some(end) = closing(tokens, open)
            {
                let cfg = cfg_at(&self.scope(scope)?.cfg, tokens, at);
                let inner = self.block_scope(scope, line(tokens, function), cfg)?;
                self.walk(inner, module, open + 1..end)?;
                at = end + 1;
                continue;
            }
            match keyword(tokens, at) {
                Some("mod") if ident(tokens.get(at + 1)).is_some() => {
                    at = self.module(scope, module, at)?;
                    continue;
                }
                Some("use") => {
                    // Delimiters are validated: only an item the file ends inside has no end.
                    let end = item_end(tokens, at).unwrap_or(tokens.len());
                    self.imports(scope, file, tokens, at, end)?;
                    at = end;
                    continue;
                }
                Some("trait") => self.trait_at(scope, file, tokens, at)?,
                Some("extern") if keyword(tokens, at + 1) == Some("crate") => {
                    let id = if keyword(tokens, at + 3) == Some("as") {
                        at + 4
                    } else {
                        at + 2
                    };
                    if let Some(name) = ident(tokens.get(id)) {
                        self.scope_mut(scope)?
                            .uncertain_imports
                            .insert(name.to_owned());
                    }
                    // Delimiters are validated: only an item the file ends inside has no end.
                    at = item_end(tokens, at).unwrap_or(tokens.len());
                    continue;
                }
                Some("struct" | "enum" | "union" | "type") => {
                    self.bind(scope, tokens, at, Binding::Other)?;
                }
                Some("impl") => self.implementation(scope, file, source, at)?,
                Some("const" | "static")
                    if ident(tokens.get(at + 1)).is_some()
                        && !matches!(keyword(tokens, at + 1), Some("fn" | "unsafe" | "async"))
                        && !cfg_at(&[], tokens, at).is_empty() =>
                {
                    self.note(
                        file,
                        line(tokens, at),
                        "cfg-gated initializer has unsupported source scope".to_owned(),
                    );
                    at = statement_end(tokens, at + 1, range.end);
                    continue;
                }
                _ => {}
            }
            if let Some(end) = closing(tokens, at) {
                if is_punct(tokens, at, '{') {
                    let cfg = cfg_at(&self.scope(scope)?.cfg, tokens, at);
                    let inner = self.block_scope(scope, line(tokens, at), cfg)?;
                    self.walk(inner, module, at + 1..end)?;
                } else {
                    self.walk(scope, module, at + 1..end)?;
                }
                at = end + 1;
            } else {
                at += 1;
            }
        }
        Ok(())
    }

    fn opaque_macro_end(
        &mut self,
        scope: ScopeId,
        module: ModuleSource<'_>,
        at: usize,
        start: usize,
    ) -> Result<Option<usize>, Error> {
        let ModuleSource { file, source, .. } = module;
        let tokens = &source.tokens;
        if keyword(tokens, at) == Some("macro_rules") && is_punct(tokens, at + 1, '!') {
            if let Some(name) = ident(tokens.get(at + 2)).filter(|name| expression_macro(name)) {
                self.note(
                    file,
                    line(tokens, at),
                    format!("macro definition may shadow {name}!"),
                );
            }
            // Delimiters are validated: only an item the file ends inside has no end.
            return Ok(Some(item_end(tokens, at).unwrap_or(tokens.len())));
        }
        if let Some(name) = macro_name(tokens, at)
            && let Some(end) = closing(tokens, at + 2)
        {
            let known_shadow = source.macro_names.contains(name);
            let qualified = at
                .checked_sub(1)
                .is_some_and(|previous| is_path_sep(tokens, previous));
            if !expression_macro(name)
                || qualified
                || known_shadow
                || macro_argument_may_supply_items(source, at + 3..end)
                || self.scope(scope)?.block.is_empty() && item_position(tokens, at, start)
            {
                let context = if self.scope(scope)?.block.is_empty() {
                    "item macro"
                } else {
                    "macro in a block"
                };
                let (_, occurrences) = self
                    .macros
                    .entry((file.to_path_buf(), format!("unexpanded {context} {name}!")))
                    .or_insert((line(tokens, at), 0));
                *occurrences += 1;
            }
            return Ok(Some(end + 1));
        }
        Ok(None)
    }

    fn block_scope(
        &mut self,
        scope: ScopeId,
        at: usize,
        cfg: Vec<String>,
    ) -> Result<ScopeId, Error> {
        let outer = self.scope(scope)?;
        let mut block = outer.block.clone();
        block.push(at);
        Ok(self.add_scope(Scope {
            root: outer.root,
            module: outer.module.clone(),
            module_parent: outer.module_parent,
            block_parent: Some(scope),
            block,
            cfg,
            in_cfg_test_module: outer.in_cfg_test_module,
            ..Scope::default()
        }))
    }

    fn module(
        &mut self,
        scope: ScopeId,
        context: ModuleSource<'_>,
        at: usize,
    ) -> Result<usize, Error> {
        let ModuleSource {
            file,
            child_dir: directory,
            source,
            ..
        } = context;
        let tokens = &source.tokens;
        let name = ident(tokens.get(at + 1)).unwrap_or_default();
        let outer = self.scope(scope)?;
        let mut module = outer.module.clone();
        module.push(name.to_owned());
        let child_dir = directory.join(name);
        let own_cfg = cfg_at(&[], tokens, at);
        let mod_cfg = cfg_at(&outer.cfg, tokens, at);
        let in_cfg_test_module =
            outer.in_cfg_test_module || own_cfg.iter().any(|item| is_cfg_test(item));
        let child = self.add_scope(Scope {
            root: outer.root,
            module,
            module_parent: Some(self.enclosing_module(scope)),
            block: outer.block.clone(),
            cfg: mod_cfg,
            mod_cfg: own_cfg,
            in_cfg_test_module,
            ..Scope::default()
        });
        self.bind(scope, tokens, at, Binding::Module(child))?;
        if is_punct(tokens, at + 2, '{')
            && let Some(end) = closing(tokens, at + 2)
        {
            if rust_source::attributes_before(tokens, at)
                .iter()
                .any(|attr| {
                    attr.starts_with("path=")
                        || attr.starts_with("cfg_attr(") && attr.contains("path")
                })
            {
                self.note(
                    file,
                    line(tokens, at),
                    format!("redirection of inline module {name}"),
                );
                return Ok(end + 1);
            }
            self.walk(
                child,
                ModuleSource {
                    child_dir: &child_dir,
                    path_dir: &child_dir,
                    ..context
                },
                at + 3..end,
            )?;
            return Ok(end + 1);
        }
        if !is_punct(tokens, at + 2, ';') {
            return Err(rule(format!(
                "{}:{}: malformed module declaration",
                display_path(file),
                line(tokens, at)
            )));
        }

        self.external_module(child, context, at, name, &child_dir)?;
        Ok(at + 3)
    }

    fn external_module(
        &mut self,
        scope: ScopeId,
        context: ModuleSource<'_>,
        at: usize,
        name: &str,
        child_dir: &Path,
    ) -> Result<(), Error> {
        let ModuleSource {
            file,
            child_dir: directory,
            path_dir,
            source,
            ancestors,
        } = context;
        let tokens = &source.tokens;
        let [flat, nested] = rust_source::module_candidates(directory, name);
        let attributes = rust_source::attributes_before(tokens, at);
        if attributes
            .iter()
            .any(|attribute| attribute.starts_with("cfg_attr(") && attribute.contains("path"))
        {
            self.note(
                file,
                line(tokens, at),
                format!("conditional redirection of module {name}"),
            );
            return Ok(());
        }
        if let Some(redirect) = attributes
            .iter()
            .find(|attribute| attribute.starts_with("path="))
        {
            if let Some(path) = redirect
                .strip_prefix("path=\"")
                .and_then(|path| path.strip_suffix('"'))
                && !path.contains('\\')
                && !Path::new(path).is_absolute()
            {
                let source_path = path_dir.join(path);
                let canonical = source_path
                    .canonicalize()
                    .map_err(Error::path_io("locate redirected module", &source_path))?;
                let child_dir = parent(&canonical);
                self.read_module(scope, &canonical, child_dir, ancestors)?;
            } else {
                self.note(
                    file,
                    line(tokens, at),
                    format!("unsupported redirection of module {name}"),
                );
            }
        } else {
            match (flat.try_exists(), nested.try_exists()) {
                (Ok(true), Ok(false)) => self.read_module(scope, &flat, child_dir, ancestors)?,
                (Ok(false), Ok(true)) => self.read_module(scope, &nested, child_dir, ancestors)?,
                (Ok(true), Ok(true)) => {
                    return Err(rule(format!(
                        "{}:{}: both {} and {} provide module {name}",
                        display_path(file),
                        line(tokens, at),
                        display_path(&self.shown(&flat)),
                        display_path(&self.shown(&nested))
                    )));
                }
                (Ok(false), Ok(false)) => {
                    return Err(rule(format!(
                        "{}:{}: no source for module {name}; expected {} or {}",
                        display_path(file),
                        line(tokens, at),
                        display_path(&self.shown(&flat)),
                        display_path(&self.shown(&nested))
                    )));
                }
                (Err(error), _) => return Err(Error::path_io("locate module", &flat)(error)),
                (_, Err(error)) => return Err(Error::path_io("locate module", &nested)(error)),
            }
        }
        Ok(())
    }

    fn bind(
        &mut self,
        scope: ScopeId,
        tokens: &[Token],
        at: usize,
        binding: Binding,
    ) -> Result<(), Error> {
        if let Some(name) = ident(tokens.get(at + 1)) {
            self.scope_mut(scope)?
                .bindings
                .entry(name.to_owned())
                .or_default()
                .push(binding);
        }
        Ok(())
    }

    fn imports(
        &mut self,
        scope: ScopeId,
        file: &Path,
        tokens: &[Token],
        at: usize,
        end: usize,
    ) -> Result<(), Error> {
        let tree = tokens.get(at..end).unwrap_or_default();
        let conditional = !cfg_at(&[], tokens, at).is_empty();
        for item in rust_source::use_items(tree) {
            let paths = if item.plain {
                item.paths
            } else if !conditional
                && let Some(path) = explicit_import_path(tree)
                && self.scope(scope)?.cfg.is_empty()
            {
                vec![path]
            } else {
                if !conditional && let Some(path) = self.direct_crate_alias(scope, tree) {
                    self.bind(scope, tree, 2, Binding::Import(path))?;
                    continue;
                }
                for (index, _) in tree.iter().enumerate() {
                    if keyword(tree, index) == Some("as")
                        && let Some(name) = ident(tree.get(index + 1))
                    {
                        self.scope_mut(scope)?
                            .uncertain_imports
                            .insert(name.to_owned());
                    }
                }
                if item.glob {
                    let glob_paths = glob_prefixes(tree);
                    let current = self.scope_mut(scope)?;
                    if glob_paths.is_empty() {
                        current.globs.push(Vec::new());
                    } else {
                        current.globs.extend(glob_paths);
                    }
                    self.note(
                        file,
                        line(tokens, at),
                        "glob import can change trait bindings".to_owned(),
                    );
                }
                if item.renamed {
                    self.note(
                        file,
                        line(tokens, at),
                        "renamed import requires binding evidence".to_owned(),
                    );
                }
                continue;
            };
            for path in paths {
                let Some(name) = path.last().cloned() else {
                    continue;
                };
                if expression_macro(&name) {
                    self.note(file, line(tokens, at), format!("import may shadow {name}!"));
                }
                let binding = if conditional {
                    Binding::ConditionalImport(path)
                } else {
                    Binding::Import(path)
                };
                self.scope_mut(scope)?
                    .bindings
                    .entry(name)
                    .or_default()
                    .push(binding);
            }
        }
        Ok(())
    }

    fn direct_crate_alias(&self, scope: ScopeId, tree: &[Token]) -> Option<Vec<String>> {
        let [_, source, _, alias, end] = tree else {
            return None;
        };
        let name = ident(Some(source))?;
        if keyword(tree, 2) != Some("as")
            || ident(Some(alias))? == "_"
            || punct(Some(end)) != Some(';')
        {
            return None;
        }
        let current = *self.roots.get(self.scopes.get(scope)?.root)?;
        if current.member.renamed.iter().any(|renamed| renamed == name) {
            return None;
        }
        self.dependency_library(current, name)?;
        Some(vec![name.to_owned()])
    }

    fn trait_at(
        &mut self,
        scope: ScopeId,
        file: &Path,
        tokens: &[Token],
        at: usize,
    ) -> Result<(), Error> {
        let current = self.scope(scope)?;
        let root = *self
            .roots
            .get(current.root)
            .ok_or(Error::UnexpectedOutput(CHECK))?;
        let name = ident(tokens.get(at + 1));
        let seam = SEAMS.iter().position(|(seam, home)| {
            name == Some(*seam)
                && root.member.name == *home
                && root.library()
                && current.block.is_empty()
        });
        if let Some(seam) = seam {
            self.report
                .declarations
                .entry(seam)
                .or_default()
                .push(Site {
                    file: file.to_path_buf(),
                    line: line(tokens, at),
                });
        }
        self.bind(scope, tokens, at, Binding::Trait(seam))
    }

    fn implementation(
        &mut self,
        scope: ScopeId,
        file: &Path,
        source: &Source,
        at: usize,
    ) -> Result<(), Error> {
        let tokens = &source.tokens;
        let mut next = at + 1;
        if is_punct(tokens, next, '<') {
            let Some(end) = angle_closing(tokens, next) else {
                return Ok(());
            };
            next = end + 1;
        }
        let (path, next) = trait_path(tokens, next);
        if path.is_empty() || keyword(tokens, next) != Some("for") {
            return Ok(());
        }
        let Some(end) = item_body(tokens, next + 1) else {
            self.note(
                file,
                line(tokens, at),
                "cannot establish end of trait implementation header".to_owned(),
            );
            return Ok(());
        };
        let start = at
            .checked_sub(1)
            .filter(|&previous| matches!(keyword(tokens, previous), Some("unsafe" | "default")))
            .unwrap_or(at);
        let cfg = cfg_at(&self.scope(scope)?.cfg, tokens, start);
        let self_type = self_type_tokens(tokens, next + 1, end);
        self.candidates.push(Implementation {
            scope,
            path,
            self_type,
            header: one_line(source.spelling(start, end).trim()),
            site: Site {
                file: file.to_path_buf(),
                line: line(tokens, at),
            },
            cfg,
        });
        Ok(())
    }

    fn note(&mut self, file: &Path, line: usize, detail: String) {
        self.report.unresolved.insert((
            Site {
                file: file.to_path_buf(),
                line,
            },
            detail,
        ));
    }

    fn enclosing_module(&self, mut scope: ScopeId) -> ScopeId {
        while let Some(parent) = self.scopes.get(scope).and_then(|scope| scope.block_parent) {
            scope = parent;
        }
        scope
    }

    fn inspect_attribute(&mut self, file: &Path, tokens: &[Token], at: usize, end: usize) {
        let start = at + if is_punct(tokens, at + 1, '!') { 3 } else { 2 };
        let Some(name) = ident(tokens.get(start)) else {
            return;
        };
        let inert = match name {
            "derive" => tokens
                .get(start + 1..end)
                .unwrap_or_default()
                .iter()
                .filter_map(|token| ident(Some(token)))
                .all(|derive| {
                    matches!(
                        derive,
                        "Clone"
                            | "Copy"
                            | "Debug"
                            | "Default"
                            | "Eq"
                            | "Hash"
                            | "Ord"
                            | "PartialEq"
                            | "PartialOrd"
                    )
                }),
            "allow" | "cfg" | "cold" | "default" | "deny" | "deprecated" | "doc" | "expect"
            | "forbid" | "ignore" | "inline" | "link" | "link_name" | "macro_export"
            | "must_use" | "no_std" | "non_exhaustive" | "path" | "repr" | "rustfmt" | "test"
            | "track_caller" | "warn" => true,
            _ => false,
        };
        if !inert {
            self.note(
                file,
                line(tokens, at),
                format!("unresolved attribute {name}"),
            );
        }
    }

    fn resolve_from_globs(
        &self,
        mut scope: ScopeId,
        name: &str,
        lexical: bool,
        depth: usize,
    ) -> Option<Binding> {
        let mut found: Option<Binding> = None;
        loop {
            let current = self.scopes.get(scope)?;
            for prefix in &current.globs {
                if prefix.is_empty() {
                    return Some(Binding::Unresolved);
                }
                let Binding::Module(target) =
                    self.resolve_inner(scope, prefix, true, false, depth + 1)
                else {
                    return Some(Binding::Unresolved);
                };
                if let Some(binding) = self.resolve_in_module(target, name, depth + 1) {
                    if matches!(binding, Binding::Unresolved) {
                        return Some(Binding::Unresolved);
                    }
                    if found.is_some() {
                        return Some(Binding::Unresolved);
                    }
                    found = Some(binding);
                }
            }
            if lexical && let Some(parent) = current.block_parent {
                scope = parent;
            } else {
                return found;
            }
        }
    }

    fn resolve_in_module(&self, module: ScopeId, name: &str, depth: usize) -> Option<Binding> {
        if depth > self.scopes.len() {
            return Some(Binding::Unresolved);
        }
        if self.binding(module, name, false).is_some() {
            return Some(self.resolve(module, &[name.to_owned()], false, depth + 1));
        }
        self.resolve_from_globs(module, name, false, depth + 1)
    }

    fn is_std_conditional_import(&self, scope: ScopeId, imported: &[String]) -> bool {
        let Some(first) = imported.first().map(String::as_str) else {
            return false;
        };
        if !matches!(first, "std" | "core" | "alloc") {
            return false;
        }
        let Some(current) = self
            .scopes
            .get(scope)
            .and_then(|scope| self.roots.get(scope.root))
        else {
            return false;
        };
        !current.member.renamed.iter().any(|name| name == first)
            && self.binding(scope, first, true).is_none()
    }

    fn module_value_collision(
        &self,
        name: &str,
        bindings: &[Binding],
        depth: usize,
    ) -> Option<ScopeId> {
        let mut modules = bindings.iter().filter_map(|binding| match binding {
            Binding::Module(child) => Some(*child),
            _ => None,
        });
        let child = modules.next()?;
        if modules.next().is_some() {
            return None;
        }
        let all_others_are_values = bindings.iter().all(|binding| match binding {
            Binding::Module(_) => true,
            Binding::Import(imported)
                if imported.len() >= 2 && imported.first().map(String::as_str) == Some(name) =>
            {
                let inner = imported.get(1..).unwrap_or_default();
                matches!(self.resolve(child, inner, false, depth + 1), Binding::Other)
            }
            _ => false,
        });
        all_others_are_values.then_some(child)
    }

    fn complementary_modules(&self, bindings: &[Binding]) -> Option<(ScopeId, ScopeId)> {
        let [Binding::Module(first), Binding::Module(second)] = bindings else {
            return None;
        };
        let first_cfg = &self.scopes.get(*first)?.mod_cfg;
        let second_cfg = &self.scopes.get(*second)?.mod_cfg;
        (are_complementary_cfgs(first_cfg, second_cfg)).then_some((*first, *second))
    }

    fn binding(&self, scope: ScopeId, name: &str, lexical: bool) -> Option<(ScopeId, &[Binding])> {
        let current = self.scopes.get(scope)?;
        if current.uncertain_imports.contains(name) {
            return Some((scope, &[Binding::Unresolved]));
        }
        if let Some(found) = current.bindings.get(name) {
            return Some((scope, found));
        }
        if lexical && let Some(parent) = current.block_parent {
            return self.binding(parent, name, true);
        }
        None
    }

    fn resolve(&self, scope: ScopeId, path: &[String], lexical: bool, depth: usize) -> Binding {
        self.resolve_inner(scope, path, lexical, true, depth)
    }

    fn resolve_inner(
        &self,
        scope: ScopeId,
        path: &[String],
        lexical: bool,
        allow_globs: bool,
        depth: usize,
    ) -> Binding {
        let Some((name, rest)) = path.split_first() else {
            return Binding::Other;
        };
        if depth > self.scopes.len() {
            return Binding::Unresolved;
        }
        let Some(current) = self.scopes.get(scope) else {
            return Binding::Unresolved;
        };
        let source = match name.as_str() {
            "crate" => self.root_scopes.get(current.root).copied(),
            "self" => Some(self.enclosing_module(scope)),
            "super" => current.module_parent,
            "" => return self.external(scope, rest, depth),
            _ => None,
        };
        if let Some(source) = source {
            return self.resolve(source, rest, false, depth + 1);
        }
        let result = match self.binding(scope, name, lexical) {
            Some((origin, [Binding::Import(imported)]))
                if imported == std::slice::from_ref(name) =>
            {
                // A bare import cannot supply its own source binding.
                let parent = self.scopes.get(origin).and_then(|scope| scope.block_parent);
                let source = match parent {
                    Some(parent) => self.resolve(parent, imported, true, depth + 1),
                    None => self.external(origin, imported, depth),
                };
                match source {
                    Binding::Other => Binding::Unresolved,
                    found => found,
                }
            }
            Some((origin, [Binding::Import(imported)])) => {
                self.resolve(origin, imported, true, depth + 1)
            }
            Some((origin, [Binding::ConditionalImport(imported)])) => {
                if self.is_std_conditional_import(origin, imported) {
                    Binding::Other
                } else {
                    Binding::Unresolved
                }
            }
            Some((_, [binding])) => binding.clone(),
            Some((_, bindings)) if !rest.is_empty() => {
                if let Some(child) = self.module_value_collision(name, bindings, depth) {
                    Binding::Module(child)
                } else if let Some((first, second)) = self.complementary_modules(bindings) {
                    let left = self.resolve(first, rest, false, depth + 1);
                    let right = self.resolve(second, rest, false, depth + 1);
                    return combine_complementary(left, right);
                } else {
                    Binding::Unresolved
                }
            }
            None => {
                if allow_globs
                    && let Some(from_glob) = self.resolve_from_globs(scope, name, lexical, depth)
                {
                    from_glob
                } else if lexical {
                    return self.external(scope, path, depth);
                } else {
                    Binding::Other
                }
            }
            Some(_) => Binding::Unresolved,
        };
        match (result, rest.is_empty()) {
            (Binding::Module(child), false) => self.resolve(child, rest, false, depth + 1),
            (Binding::Unresolved, _) => Binding::Unresolved,
            (found, true) => found,
            _ => Binding::Other,
        }
    }

    fn external(&self, scope: ScopeId, path: &[String], depth: usize) -> Binding {
        let Some((name, rest)) = path.split_first() else {
            return Binding::Other;
        };
        let Some(current) = self
            .scopes
            .get(scope)
            .and_then(|scope| self.roots.get(scope.root))
        else {
            return Binding::Unresolved;
        };
        if current.member.renamed.contains(name) {
            return Binding::Unresolved;
        }
        let Some(&library) = self
            .dependency_library(*current, name)
            .and_then(|root| self.root_scopes.get(root))
        else {
            return Binding::Other;
        };
        if rest.is_empty() {
            Binding::Module(library)
        } else {
            self.resolve(library, rest, false, depth + 1)
        }
    }

    fn dependency_library(&self, current: Root<'_>, name: &str) -> Option<usize> {
        self.roots.iter().copied().position(|candidate| {
            candidate.library()
                && candidate.target.name == name
                && (candidate.member.name == current.member.name && !current.library()
                    || metadata::declarations(self.workspace, current.member)
                        .iter()
                        .any(|declared| declared.package == candidate.member.name))
        })
    }

    fn finish(mut self) -> Result<Inventory, Error> {
        let macros = std::mem::take(&mut self.macros);
        for ((file, detail), (line, occurrences)) in macros {
            let detail = if occurrences > 1 {
                format!("{detail} ({occurrences} calls in this file)")
            } else {
                detail
            };
            self.note(&file, line, detail);
        }
        let mut impls = Vec::with_capacity(self.candidates.len());
        for implementation in &self.candidates {
            let scope = self.scope(implementation.scope)?;
            let root = self
                .roots
                .get(scope.root)
                .ok_or(Error::UnexpectedOutput(CHECK))?;
            let krate = root.member.name.clone();
            let library = root.library();
            let root_label = root.label();
            let target_kinds = root.target.kinds.clone();
            let module = scope.module.clone();
            let scope_label = scope.label();
            let in_block = !scope.block.is_empty();
            let in_cfg_test_module = scope.in_cfg_test_module;
            let resolved = self.resolve(implementation.scope, &implementation.path, true, 0);
            let resolution = if let Binding::Trait(Some(seam)) = resolved {
                let cfg = if implementation.cfg.is_empty() {
                    String::new()
                } else {
                    format!(" | {}", implementation.cfg.join(" && "))
                };
                let row = format!(
                    "{krate} | {root_label} | {scope_label} | {} | {}{cfg}",
                    implementation.header,
                    implementation.site.shown(),
                );
                self.report
                    .implementations
                    .entry(seam)
                    .or_default()
                    .insert(row);
                TraitResolution::Seam(SEAMS.get(seam).map_or("", |(name, _)| *name))
            } else if matches!(resolved, Binding::Unresolved)
                || matches!(resolved, Binding::Other)
                    && implementation
                        .path
                        .last()
                        .is_some_and(|name| SEAMS.iter().any(|(seam, _)| *seam == name))
            {
                self.report.unresolved.insert((
                    implementation.site.clone(),
                    format!("cannot bind trait in {}", implementation.header),
                ));
                TraitResolution::Unresolved
            } else {
                TraitResolution::NonSeam
            };
            impls.push(ObservedImpl {
                krate,
                library,
                target_kinds,
                module,
                in_block,
                in_cfg_test_module,
                self_type: implementation.self_type.clone(),
                header: implementation.header.clone(),
                file: implementation.site.file.clone(),
                line: implementation.site.line,
                resolution,
            });
        }
        for (seam, (name, home)) in SEAMS.iter().enumerate() {
            match self.report.declarations.get(&seam).map(Vec::as_slice) {
                Some([_]) => {}
                Some(sites) => {
                    return Err(rule(format!(
                        "ambiguous declaration of {home}::{name}: {}",
                        sites.iter().map(Site::shown).collect::<Vec<_>>().join(", ")
                    )));
                }
                None => {
                    return Err(rule(format!(
                        "missing declaration of {home}::{name} in its library target"
                    )));
                }
            }
        }
        Ok(Inventory {
            report: self.report,
            impls,
            non_test_files: self.non_test_files,
        })
    }
}

impl Report {
    fn write(&self, output: &mut impl Write) -> std::io::Result<()> {
        let status = if self.unresolved.is_empty() {
            "resolved"
        } else {
            "incomplete"
        };
        writeln!(output, "check-seams: written-source census {status}")?;
        for (seam, (name, home)) in SEAMS.iter().enumerate() {
            for site in self.declarations.get(&seam).into_iter().flatten() {
                writeln!(
                    output,
                    "check-seams: declaration {home}::{name} | {}",
                    site.shown()
                )?;
            }
            if let Some(rows) = self.implementations.get(&seam) {
                for row in rows {
                    writeln!(output, "check-seams: implementation {home}::{name} | {row}")?;
                }
            } else {
                writeln!(
                    output,
                    "check-seams: zero identified written implementations of {home}::{name}"
                )?;
            }
        }
        for (site, detail) in &self.unresolved {
            writeln!(
                output,
                "check-seams: unresolved {} | {detail}",
                site.shown()
            )?;
        }
        Ok(())
    }
}

fn combine_complementary(left: Binding, right: Binding) -> Binding {
    match (left, right) {
        (Binding::Trait(Some(seam)), _) | (_, Binding::Trait(Some(seam))) => {
            Binding::Trait(Some(seam))
        }
        (Binding::Trait(None), Binding::Trait(None) | Binding::Other)
        | (Binding::Other, Binding::Trait(None)) => Binding::Trait(None),
        (Binding::Other, Binding::Other) => Binding::Other,
        _ => Binding::Unresolved,
    }
}

fn are_complementary_cfgs(first: &[String], second: &[String]) -> bool {
    let ([a], [b]) = (first, second) else {
        return false;
    };
    let compact =
        |text: &str| -> String { text.chars().filter(|next| !next.is_whitespace()).collect() };
    let (a, b) = (compact(a), compact(b));
    let negates = |inner: &str, outer: &str| -> bool {
        let Some(predicate) = inner.strip_prefix("cfg(").and_then(|s| s.strip_suffix(')')) else {
            return false;
        };
        outer == format!("cfg(not({predicate}))")
    };
    negates(&a, &b) || negates(&b, &a)
}

fn glob_prefixes(tree: &[Token]) -> Vec<Vec<String>> {
    let mut prefixes = Vec::new();
    for item in rust_source::use_items(tree) {
        for path in item.paths {
            if let Some((last, rest)) = path.split_last()
                && last == "*"
                && !rest.is_empty()
            {
                prefixes.push(rest.to_vec());
            }
        }
    }
    prefixes
}

fn is_cfg_test(attribute: &str) -> bool {
    let compact: String = attribute
        .chars()
        .filter(|next| !next.is_whitespace())
        .collect();
    compact == "cfg(test)"
}

fn self_type_tokens(tokens: &[Token], start: usize, end: usize) -> Vec<String> {
    let mut result = Vec::new();
    let mut at = start;
    while at < end {
        if keyword(tokens, at) == Some("where") {
            break;
        }
        match tokens.get(at).map(|token| &token.kind) {
            Some(TokenKind::Ident(word)) => result.push(word.clone()),
            Some(TokenKind::PathSep) => result.push("::".to_owned()),
            Some(TokenKind::Punct(ch)) => result.push(ch.to_string()),
            Some(TokenKind::Lifetime) => result.push("'_".to_owned()),
            Some(TokenKind::Str(_) | TokenKind::CStr(_)) | None => {}
        }
        at += 1;
    }
    result
}

fn cfg_at(inherited: &[String], tokens: &[Token], at: usize) -> Vec<String> {
    let mut cfg = inherited.to_vec();
    cfg.extend(
        rust_source::attributes_before(tokens, at)
            .into_iter()
            .filter(|attribute| {
                attribute.starts_with("cfg(") || attribute.starts_with("cfg_attr(")
            }),
    );
    cfg
}

fn rule(detail: String) -> Error {
    Error::rule(CHECK, detail)
}

fn one_line(text: &str) -> String {
    text.replace(['\n', '\r', '\t'], " ")
}

fn explicit_import_path(item: &[Token]) -> Option<Vec<String>> {
    let (terminator, tokens) = item.get(1..)?.split_last()?;
    let (segments, remainder) = tokens.as_chunks::<2>();
    if segments.len() < 2 || !remainder.is_empty() || punct(Some(terminator)) != Some(';') {
        return None;
    }
    // An empty first segment makes resolution start at the dependency.
    let mut path = vec![String::new()];
    for [separator, name] in segments {
        if !matches!(separator.kind, TokenKind::PathSep) {
            return None;
        }
        path.push(ident(Some(name))?.to_owned());
    }
    Some(path)
}

fn trait_path(tokens: &[Token], mut at: usize) -> (Vec<String>, usize) {
    let mut result = Vec::new();
    if is_path_sep(tokens, at) {
        result.push(String::new());
        at += 1;
    }
    while let Some(name) = ident(tokens.get(at)) {
        result.push(name.to_owned());
        at += 1;
        if !is_path_sep(tokens, at) {
            break;
        }
        at += 1;
    }
    if is_punct(tokens, at, '<')
        && let Some(end) = angle_closing(tokens, at)
    {
        at = end + 1;
    }
    (result, at)
}

fn is_cfg(attribute: &str) -> bool {
    matches!(attribute, "cfg" | "cfg_attr")
}

/// Standard macros that occur in expression positions or produce no
/// trait implementations. This pass does not resolve macro hygiene.
fn expression_macro(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "cfg"
            | "compile_error"
            | "concat"
            | "dbg"
            | "debug_assert"
            | "debug_assert_eq"
            | "debug_assert_ne"
            | "eprint"
            | "eprintln"
            | "env"
            | "file"
            | "format"
            | "format_args"
            | "include_bytes"
            | "include_str"
            | "line"
            | "matches"
            | "module_path"
            | "option_env"
            | "panic"
            | "print"
            | "println"
            | "stringify"
            | "todo"
            | "unimplemented"
            | "unreachable"
            | "vec"
            | "write"
            | "writeln"
    )
}

fn validate_delimiters(file: &Path, tokens: &[Token]) -> Result<(), Error> {
    let mut stack = Vec::new();
    for token in tokens {
        match punct(Some(token)) {
            Some('(') => stack.push((')', token.line)),
            Some('[') => stack.push((']', token.line)),
            Some('{') => stack.push(('}', token.line)),
            Some(close @ (')' | ']' | '}'))
                if stack.pop().is_none_or(|(expected, _)| expected != close) =>
            {
                return Err(rule(format!(
                    "{}:{}: mismatched delimiter {close}",
                    display_path(file),
                    token.line
                )));
            }
            _ => {}
        }
    }
    if let Some((expected, at)) = stack.pop() {
        return Err(rule(format!(
            "{}:{at}: missing closing delimiter {expected}",
            display_path(file)
        )));
    }
    Ok(())
}

fn item_body(tokens: &[Token], at: usize) -> Option<usize> {
    rust_source::type_stop(tokens, at, tokens.len(), &['{'])
}

fn function_keyword(tokens: &[Token], mut at: usize) -> Option<usize> {
    for qualifier in ["const", "async", "unsafe"] {
        if keyword(tokens, at) == Some(qualifier) {
            at += 1;
        }
    }
    if keyword(tokens, at) == Some("extern") {
        at += 1;
        if matches!(
            tokens.get(at).map(|token| &token.kind),
            Some(TokenKind::Str(_))
        ) {
            at += 1;
        }
    }
    (keyword(tokens, at) == Some("fn") && ident(tokens.get(at + 1)).is_some()).then_some(at)
}

fn macro_name(tokens: &[Token], at: usize) -> Option<&str> {
    if !is_punct(tokens, at + 1, '!')
        || matches!(
            keyword(tokens, at),
            Some(
                "if" | "while"
                    | "match"
                    | "return"
                    | "else"
                    | "loop"
                    | "for"
                    | "let"
                    | "break"
                    | "continue"
            )
        )
    {
        return None;
    }
    ident(tokens.get(at))
}

fn item_position(tokens: &[Token], at: usize, start: usize) -> bool {
    at == start
        || at
            .checked_sub(1)
            .is_some_and(|previous| matches!(punct(tokens.get(previous)), Some(';' | '}' | ']')))
}

/// Macro arguments are token trees. They can contain item-shaped tokens
/// or another macro that expands to items, so any such evidence belongs
/// to the call's unresolved disposition.
fn macro_argument_may_supply_items(source: &Source, range: std::ops::Range<usize>) -> bool {
    range.into_iter().any(|at| {
        matches!(keyword(&source.tokens, at), Some("impl" | "mod"))
            || macro_name(&source.tokens, at)
                .is_some_and(|name| !expression_macro(name) || source.macro_names.contains(name))
    })
}

fn statement_end(tokens: &[Token], mut at: usize, end: usize) -> usize {
    while at < end {
        if is_punct(tokens, at, ';') {
            return at + 1;
        }
        at = closing(tokens, at).unwrap_or(at) + 1;
    }
    end
}
