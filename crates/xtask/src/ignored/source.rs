// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cargo test roots and their Rust module trees, with the cfg of each test.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::metadata::{Target, Workspace};
use crate::os::allowlist::{self, Cfg, Expression};
use crate::os::pin::Pinned;
use crate::rust_source::{self, Token, TokenKind, ident, matching, punct};

use super::rules;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Identity {
    pub(super) package: String,
    pub(super) kind: String,
    pub(super) binary: String,
    pub(super) name: String,
}

impl std::fmt::Display for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}/{}:{}::{}",
            self.package, self.kind, self.binary, self.name
        )
    }
}

#[derive(Debug)]
pub(super) struct Test {
    pub(super) id: Identity,
    file: PathBuf,
    pub(super) line: usize,
    pub(super) ignored: Option<String>,
    pub(super) cfg: Vec<Expression>,
    pub(super) body: Vec<Token>,
    pub(super) module: usize,
    pub(super) default: bool,
    pub(super) required_features: Vec<String>,
}

impl Test {
    pub(super) fn location(&self, line: usize) -> String {
        let path = self
            .file
            .display()
            .to_string()
            .replace(std::path::MAIN_SEPARATOR, "/");
        format!("{path}:{line}")
    }
}

#[derive(Debug)]
pub(super) struct Module {
    pub(super) tokens: Vec<Token>,
}

#[derive(Debug, Default)]
pub(super) struct Inventory {
    pub(super) tests: Vec<Test>,
    pub(super) modules: Vec<Module>,
}

pub(super) fn inventory(workspace: &Workspace) -> Result<Inventory, Error> {
    let root = workspace
        .root
        .canonicalize()
        .map_err(Error::path_io("resolve workspace root", &workspace.root))?;
    let mut inventory = Inventory::default();
    for member in &workspace.members {
        for target in &member.targets {
            let kind = target.kinds.iter().find_map(|kind| match kind.as_str() {
                "lib" | "rlib" | "proc-macro" | "dylib" | "cdylib" | "staticlib" => Some("lib"),
                "bin" => Some("bin"),
                "test" => Some("test"),
                _ => None,
            });
            if let Some(kind) = kind {
                let mut walk = Walk {
                    workspace,
                    root: &root,
                    package: &member.name,
                    target,
                    kind,
                    inventory: &mut inventory,
                    active: BTreeSet::new(),
                };
                walk.file(&target.root, "", &[], parent(&target.root))?;
            }
        }
    }
    inventory.tests.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(inventory)
}

fn parent(path: &Path) -> &Path {
    path.parent().unwrap_or_else(|| Path::new(""))
}

struct Walk<'a> {
    workspace: &'a Workspace,
    root: &'a Path,
    package: &'a str,
    target: &'a Target,
    kind: &'a str,
    inventory: &'a mut Inventory,
    active: BTreeSet<PathBuf>,
}

impl Walk<'_> {
    fn file(
        &mut self,
        path: &Path,
        prefix: &str,
        cfg: &[Expression],
        module_dir: &Path,
    ) -> Result<(), Error> {
        let key = path
            .canonicalize()
            .map_err(Error::path_io("read source file", path))?;
        if !key.starts_with(self.root) || !self.active.insert(key.clone()) {
            return Err(rules(vec![format!(
                "{}: source module escapes or recurs in the workspace",
                path.display()
            )]));
        }
        let (_, tokens) = rust_source::read_with_source(path)?
            .map_err(|problem| rules(vec![format!("{}: {problem}", path.display())]))?;
        let result = self.module(&tokens, path, prefix, cfg, module_dir);
        self.active.remove(&key);
        result
    }

    fn module(
        &mut self,
        tokens: &[Token],
        path: &Path,
        prefix: &str,
        inherited: &[Expression],
        module_dir: &Path,
    ) -> Result<(), Error> {
        let module = self.inventory.modules.len();
        self.inventory.modules.push(Module {
            tokens: tokens.to_vec(),
        });
        let mut scope = inherited.to_vec();
        let mut attrs = Attrs::default();
        let mut at = 0;
        while let Some(token) = tokens.get(at) {
            let location = || format!("{}:{}", path.display(), token.line);
            let error = |problem: &str| rules(vec![format!("{}: {problem}", location())]);
            let word = ident(Some(token));
            if punct(Some(token)) == Some('#') {
                let inner = punct(tokens.get(at + 1)) == Some('!');
                let open = at + 1 + usize::from(inner);
                if let Some(close) = matching(tokens, open, '[', ']') {
                    let attr = tokens.get(open + 1..close).unwrap_or_default();
                    attrs.read(attr).map_err(|problem| error(&problem))?;
                    if inner {
                        scope.append(&mut attrs.cfg);
                        if attrs.test || attrs.ignored.is_some() || attrs.path.is_some() {
                            return Err(error("unsupported inner test attribute"));
                        }
                    }
                    at = close + 1;
                    continue;
                }
            }
            if let Some("mod" | "fn") = word
                && let Some(name) = ident(tokens.get(at + 1))
            {
                let qualified = if prefix.is_empty() {
                    name.to_owned()
                } else {
                    format!("{prefix}::{name}")
                };
                let mut cfg = scope.clone();
                cfg.append(&mut attrs.cfg);
                attrs.cfg = cfg;
                if word == Some("mod") {
                    if attrs.test || attrs.ignored.is_some() {
                        return Err(error("unsupported test attribute on a module"));
                    }
                    at = self.submodule(tokens, at + 2, path, &qualified, module_dir, &attrs)?;
                } else if attrs.test || attrs.ignored.is_some() {
                    if !attrs.test || attrs.path.is_some() {
                        return Err(error("unsupported test attribute on a function"));
                    }
                    let (body, next) = function_body(tokens, at + 2)
                        .ok_or_else(|| error("cannot resolve the test body"))?;
                    if hidden_ignore(body) {
                        return Err(error("unsupported ignored test in a nested item"));
                    }
                    self.test(module, path, (qualified, token.line), body, attrs);
                    at = next;
                } else {
                    at += 2;
                }
                attrs = Attrs::default();
                continue;
            }
            // Visibility and qualifiers can precede a test's item keyword.
            if matches!(
                word,
                Some("pub" | "async" | "unsafe" | "const" | "extern" | "default")
            ) && punct(tokens.get(at + 1)) != Some(';')
            {
                at += if word == Some("pub") {
                    matching(tokens, at + 1, '(', ')').map_or(1, |close| close + 1 - at)
                } else {
                    1
                };
                continue;
            }
            if attrs.ignored.is_some() || attrs.test || attrs.path.is_some() {
                return Err(error("unsupported test or module attribute placement"));
            }
            attrs = Attrs::default();
            if word == Some("include") && punct(tokens.get(at + 1)) == Some('!') {
                return Err(error("unsupported include! in test inventory"));
            }
            if let Some((opening, closing)) = match punct(Some(token)) {
                Some('{') => Some(('{', '}')),
                Some('(') => Some(('(', ')')),
                Some('[') => Some(('[', ']')),
                _ => None,
            } {
                let close = matching(tokens, at, opening, closing)
                    .ok_or_else(|| error("unbalanced Rust source"))?;
                let block = tokens.get(at + 1..close).unwrap_or_default();
                if hidden_ignore(block) {
                    return Err(error("unsupported ignored test in a nested item or macro"));
                }
                at = close + 1;
            } else {
                at += 1;
            }
        }
        Ok(())
    }

    fn test(
        &mut self,
        module: usize,
        path: &Path,
        (name, line): (String, usize),
        body: &[Token],
        attrs: Attrs,
    ) {
        self.inventory.tests.push(Test {
            id: Identity {
                package: self.package.to_owned(),
                kind: self.kind.to_owned(),
                binary: self.target.name.clone(),
                name,
            },
            file: path
                .strip_prefix(&self.workspace.root)
                .unwrap_or(path)
                .to_path_buf(),
            line,
            ignored: attrs.ignored,
            cfg: attrs.cfg,
            body: body.to_vec(),
            module,
            default: self.target.test,
            required_features: self.target.required_features.clone(),
        });
    }

    fn submodule(
        &mut self,
        tokens: &[Token],
        at: usize,
        file: &Path,
        qualified: &str,
        module_dir: &Path,
        attrs: &Attrs,
    ) -> Result<usize, Error> {
        let name = qualified.rsplit("::").next().unwrap_or(qualified);
        match punct(tokens.get(at)) {
            Some('{') if attrs.path.is_none() => {
                let close = matching(tokens, at, '{', '}')
                    .ok_or_else(|| rules(vec![format!("unclosed module {qualified}")]))?;
                self.module(
                    tokens.get(at + 1..close).unwrap_or_default(),
                    file,
                    qualified,
                    &attrs.cfg,
                    &module_dir.join(name),
                )?;
                Ok(close + 1)
            }
            Some(';') => {
                let (path, dir) = if let Some(relative) = &attrs.path {
                    let path = parent(file).join(relative);
                    let dir = parent(&path).to_path_buf();
                    (path, dir)
                } else {
                    let dir = module_dir.join(name);
                    let sibling = module_dir.join(format!("{name}.rs"));
                    let nested = dir.join("mod.rs");
                    if sibling.is_file() && nested.is_file() {
                        return Err(rules(vec![format!(
                            "ambiguous source files for {qualified}"
                        )]));
                    }
                    (if nested.is_file() { nested } else { sibling }, dir)
                };
                self.file(&path, qualified, &attrs.cfg, &dir)?;
                Ok(at + 1)
            }
            _ => Err(rules(vec![format!(
                "unsupported module {qualified} in {}",
                file.display()
            )])),
        }
    }
}

#[derive(Default)]
struct Attrs {
    cfg: Vec<Expression>,
    test: bool,
    ignored: Option<String>,
    path: Option<String>,
}

impl Attrs {
    fn read(&mut self, tokens: &[Token]) -> Result<(), String> {
        match ident(tokens.first()) {
            Some("cfg") => {
                let (cfg, after) = allowlist::read(tokens, 0)?;
                if after != tokens.len() {
                    return Err("unsupported cfg attribute".to_owned());
                }
                self.cfg.push(cfg);
            }
            Some("cfg_attr")
                if tokens.iter().skip(1).any(|token| {
                    matches!(ident(Some(token)), Some("ignore" | "test" | "cfg" | "path"))
                }) =>
            {
                // The first predicate can itself be `test`; only the
                // attributes after the first top-level comma are relevant.
                let (_, after) = allowlist::read(tokens, 2)?;
                if tokens.iter().skip(after + 1).any(|token| {
                    matches!(ident(Some(token)), Some("ignore" | "test" | "cfg" | "path"))
                }) {
                    return Err("unsupported conditional test attribute".to_owned());
                }
            }
            Some("test") if tokens.len() == 1 => self.test = true,
            Some("ignore") if self.ignored.is_none() => {
                self.ignored = Some(if tokens.len() == 1 {
                    String::new()
                } else {
                    attr_string(tokens)
                        .ok_or("unsupported ignore attribute")?
                        .to_owned()
                });
            }
            Some("path") if self.path.is_none() => {
                let value = attr_string(tokens)
                    .filter(|value| !value.contains('\\'))
                    .ok_or("unsupported path attribute")?;
                self.path = Some(value.to_owned());
            }
            Some("test" | "ignore" | "path") => return Err("unsupported test attribute".to_owned()),
            _ => (),
        }
        Ok(())
    }
}

fn attr_string(tokens: &[Token]) -> Option<&str> {
    (tokens.len() == 3 && punct(tokens.get(1)) == Some('='))
        .then(|| literal(tokens.get(2)))
        .flatten()
}

pub(super) fn literal(token: Option<&Token>) -> Option<&str> {
    match token.map(|token| &token.kind) {
        Some(TokenKind::Str(text)) => Some(text),
        _ => None,
    }
}

fn hidden_ignore(tokens: &[Token]) -> bool {
    tokens.iter().enumerate().any(|(at, token)| {
        punct(Some(token)) == Some('#')
            && matching(tokens, at + 1, '[', ']').is_some_and(|close| {
                let attr = tokens.get(at + 2..close).unwrap_or_default();
                ident(attr.first()) == Some("ignore")
                    || (ident(attr.first()) == Some("cfg_attr")
                        && attr
                            .iter()
                            .any(|token| ident(Some(token)) == Some("ignore")))
            })
    })
}

pub(super) fn function_body(tokens: &[Token], mut at: usize) -> Option<(&[Token], usize)> {
    while let Some(token) = tokens.get(at) {
        match punct(Some(token)) {
            Some('(') => at = matching(tokens, at, '(', ')')? + 1,
            Some('[') => at = matching(tokens, at, '[', ']')? + 1,
            Some('{') => {
                let close = matching(tokens, at, '{', '}')?;
                return Some((tokens.get(at + 1..close)?, close + 1));
            }
            Some(';') => return None,
            _ => at += 1,
        }
    }
    None
}

/// The compiler's target properties, independent of the check's host OS.
pub(super) fn target_cfg(compiler: &Pinned, root: &Path, triple: &str) -> Result<Cfg, Error> {
    let mut cfg = allowlist::parse_cfg(&allowlist::print_cfg(compiler, root, triple)?);
    if !cfg.iter().any(|(name, _)| name == "target_os") {
        return Err(Error::UnexpectedOutput("rustc --print cfg"));
    }
    cfg.insert(("test".to_owned(), None));
    Ok(cfg)
}
