// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Modules and data files named by a Cargo target's Rust source.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use super::Finding;
use crate::Error;
use crate::metadata::{self, Target, Workspace};
use crate::os::grammar;
use crate::pure::FILE_MACROS;
use crate::rust_source::{
    self, DocComment, Token, TokenKind, closing, ident, identifier_like, punct, tokens_with_strings,
};

#[derive(Default)]
pub(super) struct Inventory {
    pub(super) targets: Vec<TargetWalk>,
    pub(super) sources: BTreeMap<PathBuf, Source>,
    pub(super) paths: BTreeSet<PathBuf>,
}

pub(super) struct Source {
    pub(super) text: String,
    pub(super) tokens: Vec<Token>,
}

struct Doc<'a> {
    start: usize,
    line: usize,
    text: &'a str,
    conditional: bool,
}

pub(super) fn doc_violations(source: &Source, words: &[&str]) -> Vec<Site> {
    let tokens = &source.tokens;
    let mut findings = Vec::new();
    let Ok(comments) = rust_source::doc_comments(&source.text) else {
        return vec![Site {
            line: 0,
            rule: "E9",
        }];
    };
    let mut docs = Vec::new();
    for comment in &comments {
        match comment {
            DocComment::Block { line } => findings.push(Site {
                line: *line,
                rule: "X1",
            }),
            DocComment::Line {
                line,
                start,
                inner,
                text,
            } => {
                let after = tokens.partition_point(|token| token.start < *start);
                if !inner && documents_use(tokens, after) {
                    findings.push(Site {
                        line: *line,
                        rule: "X1",
                    });
                }
                docs.push(Doc {
                    start: *start,
                    line: *line,
                    text,
                    conditional: false,
                });
            }
        }
    }
    for at in 0..tokens.len() {
        let Some(attr) = grammar::attribute(tokens, at) else {
            continue;
        };
        let mut values = Vec::new();
        attribute_values(tokens, attr.open + 1, attr.close, &mut values);
        for (index, body, conditional) in values {
            if word(body, 0) != Some("doc") {
                continue;
            }
            let line = rust_source::line(tokens, index);
            if !attr.inner && documents_use(tokens, attr.close + 1) {
                findings.push(Site { line, rule: "X1" });
            } else if body.len() == 3
                && symbol(body, 1, '=')
                && let Some(text) = literal(body.get(2))
            {
                docs.push(Doc {
                    start: tokens.get(index).map_or(0, |token| token.start),
                    line,
                    text,
                    conditional,
                });
            } else if !(body.len() == 4
                && symbol(body, 1, '(')
                && word(body, 2) == Some("hidden")
                && symbol(body, 3, ')'))
            {
                findings.push(Site { line, rule: "X1" });
            }
        }
    }
    docs.sort_by_key(|doc| doc.start);
    let mut state = DocSyntax::default();
    let mut blocks = Vec::new();
    for doc in docs {
        if doc
            .text
            .split(|ch| !identifier_like(ch))
            .any(|word| words.contains(&word))
        {
            findings.push(Site {
                line: doc.line,
                rule: "X2",
            });
        }
        let before = state;
        for (offset, text) in doc.text.lines().enumerate() {
            if read_doc_line(strip_doc_prefixes(text), &mut state, &mut blocks) {
                findings.push(Site {
                    line: doc.line + offset,
                    rule: "X3",
                });
            }
        }
        if doc.conditional {
            state.merge(before);
        }
    }
    findings.sort_by_key(|site| (site.line, site.rule));
    findings.dedup();
    findings
}

fn documents_use(tokens: &[Token], mut at: usize) -> bool {
    while let Some(attr) = grammar::attribute(tokens, at) {
        if attr.inner {
            return false;
        }
        at = attr.close + 1;
    }
    let (_, keyword) = grammar::visibility(tokens, at);
    tokens
        .get(keyword)
        .is_some_and(|token| !token.raw && ident(Some(token)) == Some("use"))
}

fn strip_doc_prefixes(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        if let Some(rest) = text.strip_prefix('>') {
            text = rest;
        } else if let Some(rest) = list_marker(text) {
            text = rest;
        } else {
            break;
        }
    }
    text = text.trim_end();
    if text == "#" {
        ""
    } else {
        text.strip_prefix("# ").unwrap_or(text)
    }
}

fn list_marker(text: &str) -> Option<&str> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let rest = if (1..=9).contains(&digits) {
        text.get(digits..)?.strip_prefix(['.', ')'])?
    } else {
        text.strip_prefix(['-', '+', '*'])?
    };
    (rest.is_empty() || rest.starts_with([' ', '\t'])).then_some(rest)
}

#[derive(Clone, Copy, Default)]
struct DocSyntax {
    path: bool,
    module: bool,
    semicolon: bool,
}

impl DocSyntax {
    fn merge(&mut self, other: Self) {
        self.path |= other.path;
        self.module |= other.module;
        self.semicolon |= other.semicolon;
    }
}

fn read_doc_line(text: &str, state: &mut DocSyntax, blocks: &mut Vec<DocSyntax>) -> bool {
    if blocks.is_empty()
        && (text.contains("//") || text.contains("/*"))
        && let Ok((_, spellings)) = rust_source::spelled_tokens(text)
    {
        // Drop complete comments using the source lexer's literal rules.
        // Keep checking the literal spellings, including prose in quotes.
        let mut refused = false;
        for spelling in spellings {
            refused |= read_doc_tokens(&spelling, state, None);
        }
        return refused;
    }
    // Scan incomplete syntax as prose while also carrying the syntax
    // that would survive if the comment delimiters enclose a Rust comment.
    read_doc_tokens(text, state, Some(blocks))
}

fn read_doc_tokens(
    mut text: &str,
    state: &mut DocSyntax,
    mut blocks: Option<&mut Vec<DocSyntax>>,
) -> bool {
    let mut refused = false;
    let mut line_comment = None;
    while !text.is_empty() {
        text = text.trim_start();
        if let Some(blocks) = blocks.as_deref_mut()
            && line_comment.is_none()
        {
            if let Some(rest) = text.strip_prefix("/*") {
                blocks.push(*state);
                text = rest;
                continue;
            }
            if let Some(rest) = text.strip_prefix("*/")
                && let Some(before) = blocks.pop()
            {
                state.merge(before);
                text = rest;
                continue;
            }
            if blocks.is_empty()
                && let Some(rest) = text.strip_prefix("//")
            {
                line_comment = Some(*state);
                text = rest;
                continue;
            }
        }
        let Some(first) = text.chars().next() else {
            break;
        };
        let word_text = text
            .strip_prefix("r#")
            .filter(|rest| rest.starts_with(identifier_like))
            .unwrap_or(text);
        let word_end = word_text
            .find(|ch| !identifier_like(ch))
            .unwrap_or(word_text.len());
        if word_end > 0 {
            let (word, rest) = word_text.split_at(word_end);
            refused |= FILE_MACROS.contains(&word) || state.path && word == "path";
            *state = DocSyntax {
                module: word == "mod",
                semicolon: state.module,
                path: false,
            };
            text = rest;
        } else {
            refused |= first == ';' && state.semicolon;
            *state = DocSyntax {
                path: matches!(first, '[' | '(' | ','),
                ..DocSyntax::default()
            };
            text = text.get(first.len_utf8()..).unwrap_or_default();
        }
    }
    if let Some(before) = line_comment {
        state.merge(before);
    }
    refused
}

pub(super) struct TargetWalk {
    pub(super) manifest: PathBuf,
    pub(super) name: String,
    pub(super) kinds: Vec<String>,
    pub(super) root: PathBuf,
    pub(super) files: BTreeSet<PathBuf>,
    pub(super) edges: Vec<Edge>,
    pub(super) data: Vec<Edge>,
}

pub(super) struct Edge {
    pub(super) from: PathBuf,
    pub(super) to: PathBuf,
    pub(super) line: usize,
    pub(super) offset: usize,
}

struct Package<'a> {
    dir: &'a Path,
    manifest: &'a Path,
    targets: &'a [Target],
    declarations: &'a [metadata::Declaration],
    fuzz: bool,
}

pub(super) fn inventory(workspace: &Workspace) -> Result<(Inventory, Vec<Finding>), Error> {
    let fuzz_dir = workspace.root.join("fuzz");
    let fuzz_manifest = fuzz_dir.join("Cargo.toml");
    let mut findings = Vec::new();
    let fuzz = match checked_kind(workspace, &fuzz_manifest)? {
        FileKind::Regular => metadata::source_roots(&fuzz_manifest)?,
        FileKind::Absent => Vec::new(),
        kind => {
            let rule = if matches!(kind, FileKind::LinkOrSpelling) {
                "E6"
            } else {
                "B1"
            };
            findings.push(Finding::new(
                workspace,
                rule,
                &fuzz_manifest,
                0,
                "invalid fuzz manifest path",
            ));
            Vec::new()
        }
    };
    let manifests: Vec<_> = workspace
        .members
        .iter()
        .map(|member| member.dir.join("Cargo.toml"))
        .collect();
    let packages: Vec<_> = workspace
        .members
        .iter()
        .zip(&manifests)
        .map(|(member, manifest)| Package {
            dir: &member.dir,
            manifest,
            targets: &member.targets,
            declarations: metadata::declarations(workspace, member),
            fuzz: false,
        })
        .chain(fuzz.iter().map(|package| Package {
            dir: package.manifest.parent().unwrap_or(&fuzz_dir),
            manifest: &package.manifest,
            targets: &package.targets,
            declarations: &package.declarations,
            fuzz: true,
        }))
        .collect();
    let paths = read_trees(workspace, &fuzz_dir, &mut findings)?;
    let mut inventory = Inventory {
        paths,
        ..Inventory::default()
    };
    package_rules(workspace, &packages, &inventory.paths, &mut findings)?;
    for package in &packages {
        for target in package.targets {
            if let Some(root) = walk(
                workspace,
                package,
                target,
                &mut inventory.sources,
                &mut findings,
            )? {
                inventory.targets.push(root);
            }
        }
    }
    Ok((inventory, findings))
}

fn read_trees(
    workspace: &Workspace,
    fuzz_dir: &Path,
    findings: &mut Vec<Finding>,
) -> Result<BTreeSet<PathBuf>, Error> {
    let mut paths = BTreeSet::new();
    for member in &workspace.members {
        if matches!(
            checked_kind(workspace, &member.dir)?,
            FileKind::LinkOrSpelling
        ) {
            findings.push(Finding::new(
                workspace,
                "E6",
                &member.dir,
                0,
                "invalid package directory spelling or link",
            ));
            continue;
        }
        let (files, links) = crate::pure::package_files(&member.dir, &workspace.target_dir)?;
        paths.extend(files);
        findings.extend(
            links
                .iter()
                .map(|link| Finding::new(workspace, "E6", link, 0, "symbolic link in package")),
        );
    }
    if fuzz_dir.is_dir() && !matches!(checked_kind(workspace, fuzz_dir)?, FileKind::LinkOrSpelling)
    {
        let entries =
            fs::read_dir(fuzz_dir).map_err(Error::path_io("list fuzz directory", fuzz_dir))?;
        for entry in entries {
            let entry = entry.map_err(Error::path_io("read fuzz directory entry", fuzz_dir))?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| matches!(name, "target" | "artifacts" | "seeds"))
            {
                continue;
            }
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(Error::path_io("read file type", &path))?;
            if kind.is_symlink() {
                findings.push(Finding::new(
                    workspace,
                    "E6",
                    &path,
                    0,
                    "symbolic link in fuzz package",
                ));
            } else if kind.is_dir() {
                let (files, links) = crate::pure::package_files(&path, &workspace.target_dir)?;
                paths.extend(files);
                findings.extend(links.iter().map(|link| {
                    Finding::new(workspace, "E6", link, 0, "symbolic link in fuzz package")
                }));
            } else {
                paths.insert(path);
            }
        }
    }
    Ok(paths)
}

#[expect(
    clippy::too_many_lines,
    reason = "each package rule has its own diagnostic and evidence"
)]
fn package_rules(
    workspace: &Workspace,
    packages: &[Package<'_>],
    paths: &BTreeSet<PathBuf>,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let root_manifest = workspace.root.join("Cargo.toml");
    let fuzz_manifest = workspace.root.join("fuzz/Cargo.toml");
    let listed = |path: &Path| {
        path == root_manifest
            || path == fuzz_manifest
            || packages
                .iter()
                .any(|package| !package.fuzz && package.manifest == path)
    };
    let tracked = crate::fuzz::git_ls_files(&workspace.root, &["--cached"], Path::new("."))?;
    let tracked =
        std::str::from_utf8(&tracked).map_err(|_| Error::UnexpectedOutput("git ls-files"))?;
    let manifests: BTreeSet<_> = paths
        .iter()
        .cloned()
        .chain(
            tracked
                .split_terminator('\0')
                .map(|path| workspace.root.join(path)),
        )
        .filter(|path| path.file_name().is_some_and(|name| name == "Cargo.toml") && !listed(path))
        .collect();
    for path in manifests {
        findings.push(Finding::new(
            workspace,
            "B3",
            &path,
            0,
            "manifest outside the package list",
        ));
    }
    for package in &workspace.packages {
        let file = package
            .path
            .as_ref()
            .map_or_else(|| root_manifest.clone(), |path| path.join("Cargo.toml"));
        if package.path.is_some() && !package.member {
            findings.push(Finding::new(
                workspace,
                "B2",
                &file,
                0,
                "local package outside the workspace",
            ));
        }
        if has_kind(&package.target_kinds, "proc-macro") {
            findings.push(Finding::new(
                workspace,
                "B4",
                &file,
                0,
                "procedural macro target",
            ));
        }
        if !package.member && has_kind(&package.target_kinds, "custom-build") {
            findings.push(Finding::new(
                workspace,
                "B6",
                &file,
                0,
                "build script of a non-member package",
            ));
        }
    }
    for package in packages {
        for declaration in package.declarations {
            if package.fuzz
                && let Some(path) = &declaration.path
                && !workspace.members.iter().any(|member| member.dir == *path)
            {
                findings.push(Finding::new(
                    workspace,
                    "B2",
                    package.manifest,
                    0,
                    "fuzz path dependency outside the workspace",
                ));
            }
            if declaration.package == "ironafs-crypto" && declaration.name != declaration.package {
                findings.push(Finding::new(
                    workspace,
                    "B5",
                    package.manifest,
                    0,
                    "renamed cryptography dependency",
                ));
            }
            if declaration.kind == "build"
                && package
                    .targets
                    .iter()
                    .any(|target| has_kind(&target.kinds, "custom-build"))
            {
                findings.push(Finding::new(
                    workspace,
                    "B6",
                    package.manifest,
                    0,
                    "build script package has a build dependency",
                ));
            }
        }
        for target in package.targets {
            if package.fuzz && has_kind(&target.kinds, "proc-macro") {
                findings.push(Finding::new(
                    workspace,
                    "B4",
                    package.manifest,
                    0,
                    "procedural macro target",
                ));
            }
            if package
                .dir
                .file_name()
                .is_some_and(|name| name == "ironafs-crypto")
                && has_kind(&target.kinds, "lib")
                && target.name != "ironafs_crypto"
            {
                findings.push(Finding::new(
                    workspace,
                    "B5",
                    package.manifest,
                    0,
                    "renamed cryptography library target",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn has_kind(kinds: &[String], kind: &str) -> bool {
    kinds.iter().any(|candidate| candidate == kind)
}

fn normal(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                result.pop();
            }
            Component::CurDir => {}
            part => result.push(part.as_os_str()),
        }
    }
    result
}

enum FileKind {
    Regular,
    Absent,
    Other,
    LinkOrSpelling,
}

fn file_kind(root: &Path, path: &Path) -> io::Result<FileKind> {
    let Ok(relative) = path.strip_prefix(root) else {
        return Ok(FileKind::Other);
    };
    let mut parent = root.to_owned();
    let mut is_file = false;
    for component in relative.components() {
        let name = component.as_os_str();
        let next = parent.join(name);
        let info = match fs::symlink_metadata(&next) {
            Ok(info) => info,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(FileKind::Absent),
            Err(error) => return Err(error),
        };
        let mut spelled = false;
        for entry in fs::read_dir(&parent)? {
            if entry?.file_name() == name {
                spelled = true;
                break;
            }
        }
        if !spelled || info.file_type().is_symlink() {
            return Ok(FileKind::LinkOrSpelling);
        }
        is_file = info.is_file();
        parent = next;
    }
    Ok(if is_file {
        FileKind::Regular
    } else {
        FileKind::Other
    })
}

fn checked_kind(workspace: &Workspace, path: &Path) -> Result<FileKind, Error> {
    file_kind(&workspace.root, path).map_err(Error::path_io("inspect source path", path))
}

fn followed(workspace: &Workspace, package: &Package<'_>, path: &Path) -> bool {
    if package.fuzz {
        path.starts_with(workspace.root.join("fuzz"))
            || workspace
                .members
                .iter()
                .any(|member| path.starts_with(&member.dir))
    } else {
        path.starts_with(package.dir)
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one traversal records the files, code edges and data reads of a target"
)]
fn walk(
    workspace: &Workspace,
    package: &Package<'_>,
    target: &Target,
    sources: &mut BTreeMap<PathBuf, Source>,
    findings: &mut Vec<Finding>,
) -> Result<Option<TargetWalk>, Error> {
    let root_path = normal(&target.root);
    let kind = checked_kind(workspace, &root_path)?;
    if !root_path.starts_with(package.dir) || !matches!(kind, FileKind::Regular) {
        let rule = if matches!(kind, FileKind::LinkOrSpelling) {
            "E6"
        } else {
            "B1"
        };
        findings.push(Finding::new(
            workspace,
            rule,
            &root_path,
            0,
            "invalid Cargo target root",
        ));
        return Ok(None);
    }
    let mut result = TargetWalk {
        manifest: package.manifest.to_owned(),
        name: target.name.clone(),
        kinds: target.kinds.clone(),
        root: root_path.clone(),
        files: BTreeSet::new(),
        edges: Vec::new(),
        data: Vec::new(),
    };
    let mut pending = vec![(root_path, false)];
    let mut visited = BTreeSet::new();
    let build = has_kind(&target.kinds, "custom-build");
    while let Some((path, explicit)) = pending.pop() {
        if !visited.insert((path.clone(), explicit)) {
            continue;
        }
        result.files.insert(path.clone());
        let current = match sources.entry(path.clone()) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                let text = match fs::read_to_string(&path) {
                    Ok(text) => text,
                    Err(error) => {
                        findings.push(Finding::new(workspace, "E9", &path, 0, error.to_string()));
                        continue;
                    }
                };
                let tokens = match tokens_with_strings(&text) {
                    Ok(tokens) => tokens,
                    Err(error) => {
                        findings.push(Finding::new(workspace, "E9", &path, 0, error.to_string()));
                        continue;
                    }
                };
                entry.insert(Source { text, tokens })
            }
        };
        let scan = scan(&current.tokens, build);
        findings.extend(scan.violations.into_iter().map(|site| {
            Finding::new(
                workspace,
                site.rule,
                &path,
                site.line,
                "source form outside the approved boundary",
            )
        }));
        let Some(dir) = path.parent() else { continue };
        for (literal, line) in scan.data {
            let candidate = normal(&dir.join(literal));
            let kind = checked_kind(workspace, &candidate)?;
            if candidate.starts_with(&workspace.target_dir) || !matches!(kind, FileKind::Regular) {
                let rule = if matches!(kind, FileKind::LinkOrSpelling) {
                    "E6"
                } else {
                    "E5"
                };
                findings.push(Finding::new(
                    workspace,
                    rule,
                    &path,
                    line,
                    format!("invalid data path {literal}"),
                ));
            } else {
                result.data.push(Edge {
                    from: path.clone(),
                    to: candidate,
                    line,
                    offset: 0,
                });
            }
        }
        for module in scan.modules {
            for (candidate, explicit) in module_candidates(
                workspace,
                package,
                &path,
                &result.root,
                explicit,
                &module,
                findings,
            )? {
                if !result.edges.iter().any(|edge| {
                    edge.from == path && edge.to == candidate && edge.offset == module.offset
                }) {
                    result.edges.push(Edge {
                        from: path.clone(),
                        to: candidate.clone(),
                        line: module.line,
                        offset: module.offset,
                    });
                }
                pending.push((candidate, explicit));
            }
        }
    }
    Ok(Some(result))
}

fn module_candidates(
    workspace: &Workspace,
    package: &Package<'_>,
    file: &Path,
    root: &Path,
    reached_by_path: bool,
    module: &Module<'_>,
    findings: &mut Vec<Finding>,
) -> Result<Vec<(PathBuf, bool)>, Error> {
    let Some(dir) = file.parent() else {
        return Ok(Vec::new());
    };
    let mut candidates = Vec::new();
    for literal in &module.paths.explicit {
        let path = normal(&dir.join(literal));
        let kind = checked_kind(workspace, &path)?;
        if followed(workspace, package, &path) && matches!(kind, FileKind::Regular) {
            candidates.push((path, true));
        } else {
            let rule = if matches!(kind, FileKind::LinkOrSpelling) {
                "E6"
            } else {
                "E2"
            };
            findings.push(Finding::new(
                workspace,
                rule,
                file,
                module.line,
                format!("invalid module path {literal}"),
            ));
        }
    }
    if !module.paths.direct {
        let explicit_count = candidates.len();
        let mut dirs = BTreeSet::new();
        if file == root || reached_by_path || file.file_name().is_some_and(|name| name == "mod.rs")
        {
            dirs.insert(dir.join(&module.dirs));
        }
        if file != root
            && file.file_name().is_some_and(|name| name != "mod.rs")
            && let Some(stem) = file.file_stem()
        {
            dirs.insert(dir.join(stem).join(&module.dirs));
        }
        for dir in dirs {
            let before = candidates.len();
            for path in rust_source::module_candidates(&dir, module.name) {
                match checked_kind(workspace, &path)? {
                    FileKind::Regular if followed(workspace, package, &path) => {
                        candidates.push((path, false));
                    }
                    FileKind::Absent => {}
                    FileKind::LinkOrSpelling => findings.push(Finding::new(
                        workspace,
                        "E6",
                        file,
                        module.line,
                        "module path uses a link or different spelling",
                    )),
                    _ => findings.push(Finding::new(
                        workspace,
                        "E1",
                        file,
                        module.line,
                        "invalid default module candidate",
                    )),
                }
            }
            if candidates.len() - before > 1 {
                findings.push(Finding::new(
                    workspace,
                    "E1",
                    file,
                    module.line,
                    "two module candidates under one reading",
                ));
            }
        }
        if candidates.len() == explicit_count {
            findings.push(Finding::new(
                workspace,
                "E1",
                file,
                module.line,
                format!("no candidate for module {}", module.name),
            ));
        }
    }
    Ok(candidates)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Site {
    pub(super) line: usize,
    pub(super) rule: &'static str,
}

#[derive(Default)]
struct Scan<'a> {
    violations: Vec<Site>,
    modules: Vec<Module<'a>>,
    data: Vec<(&'a str, usize)>,
}

struct Module<'a> {
    name: &'a str,
    line: usize,
    offset: usize,
    dirs: PathBuf,
    paths: Paths<'a>,
}

#[derive(Default)]
struct Paths<'a> {
    explicit: Vec<&'a str>,
    direct: bool,
}

struct Group<'a> {
    end: usize,
    module: Option<&'a str>,
    macro_or_attr: bool,
}

#[cfg(test)]
pub(super) fn source_violations(tokens: &[Token], build: bool) -> Vec<Site> {
    scan(tokens, build).violations
}

fn word(tokens: &[Token], at: usize) -> Option<&str> {
    ident(tokens.get(at))
}

fn symbol(tokens: &[Token], at: usize, delimiter: char) -> bool {
    punct(tokens.get(at)) == Some(delimiter)
}

fn path_separator(tokens: &[Token], at: usize) -> bool {
    tokens
        .get(at)
        .is_some_and(|token| token.kind == TokenKind::PathSep)
}

pub(super) fn macro_group(tokens: &[Token], open: usize) -> bool {
    let Some(prev) = open.checked_sub(1) else {
        return false;
    };
    (symbol(tokens, prev, '!')
        && prev
            .checked_sub(1)
            .and_then(|at| word(tokens, at))
            .is_some())
        || open >= 3
            && word(tokens, open - 3) == Some("macro_rules")
            && symbol(tokens, open - 2, '!')
}

fn literal(token: Option<&Token>) -> Option<&str> {
    if let TokenKind::Str(text) = &token?.kind
        && !text.contains('\\')
    {
        Some(text)
    } else {
        None
    }
}

pub(super) fn attribute_values<'a>(
    tokens: &'a [Token],
    start: usize,
    end: usize,
    values: &mut Vec<(usize, &'a [Token], bool)>,
) {
    let mut pending = vec![(start, end, false)];
    while let Some((start, end, nested)) = pending.pop() {
        let Some(body) = tokens.get(start..end) else {
            continue;
        };
        if word(body, 0) == Some("cfg_attr")
            && symbol(body, 1, '(')
            && closing(body, 1) == end.checked_sub(start + 1)
        {
            let args = grammar::split(tokens, start + 2, end - 1);
            pending.extend(
                args.into_iter()
                    .skip(1)
                    .rev()
                    .map(|(from, to)| (from, to, true)),
            );
        } else {
            values.push((start, body, nested));
        }
    }
}

fn attributing_module(tokens: &[Token], mut after: usize) -> Option<usize> {
    while let Some(attr) = grammar::attribute(tokens, after) {
        if attr.inner {
            return None;
        }
        after = attr.close + 1;
    }
    let (_, keyword) = grammar::visibility(tokens, after);
    (word(tokens, keyword) == Some("mod")
        && grammar::plain_name(tokens.get(keyword + 1)).is_some()
        && symbol(tokens, keyword + 2, ';'))
    .then_some(keyword)
}

fn check_attribute<'a>(
    tokens: &'a [Token],
    attr: grammar::Attr,
    top: bool,
    paths: &mut BTreeMap<usize, Paths<'a>>,
    violations: &mut Vec<Site>,
) {
    let mut values = Vec::new();
    attribute_values(tokens, attr.open + 1, attr.close, &mut values);
    for (at, body, nested) in values {
        let line = crate::rust_source::line(tokens, at);
        match word(body, 0) {
            Some("feature") => violations.push(Site { line, rule: "E8" }),
            Some("path") => {
                let path = (body.len() == 3 && symbol(body, 1, '='))
                    .then(|| literal(body.get(2)))
                    .flatten();
                let module = (top && !attr.inner)
                    .then(|| attributing_module(tokens, attr.close + 1))
                    .flatten();
                if let (Some(module), Some(path)) = (module, path) {
                    let entry = paths.entry(module).or_default();
                    entry.explicit.push(path);
                    entry.direct |= !nested;
                } else {
                    violations.push(Site { line, rule: "E2" });
                }
            }
            _ => {}
        }
    }
}

fn file_macro<'a>(
    tokens: &'a [Token],
    at: usize,
    name: &str,
    attribute: bool,
) -> Result<&'a str, &'static str> {
    if name == "include" && symbol(tokens, at + 1, '!') {
        return Err("E3");
    }
    if name == "include"
        || at
            .checked_sub(1)
            .is_some_and(|prev| path_separator(tokens, prev))
        || !symbol(tokens, at + 1, '!')
        || closing(tokens, at + 2) != Some(at + 4)
    {
        return Err("E4");
    }
    let literal = literal(tokens.get(at + 3)).ok_or("E4")?;
    if attribute { Err("E5") } else { Ok(literal) }
}

fn build_word(tokens: &[Token], at: usize) -> bool {
    match word(tokens, at) {
        Some("extern") => word(tokens, at + 1) != Some("crate"),
        Some("std") => {
            path_separator(tokens, at + 1)
                && match word(tokens, at + 2) {
                    Some("env" | "ffi") => true,
                    Some("process") => {
                        path_separator(tokens, at + 3) && word(tokens, at + 4) == Some("ExitCode")
                    }
                    _ => false,
                }
        }
        _ => true,
    }
}

fn scan(tokens: &[Token], build: bool) -> Scan<'_> {
    let mut found = Scan::default();
    let mut groups: Vec<Group<'_>> = Vec::new();
    let mut path_attrs = BTreeMap::new();
    let mut inline = BTreeMap::new();
    let mut attr_groups = BTreeMap::new();
    for (at, token) in tokens.iter().enumerate() {
        if groups.last().is_some_and(|group| group.end == at) {
            groups.pop();
            continue;
        }
        if build
            && !build_word(tokens, at)
            && !found.violations.iter().any(|site| site.rule == "B6")
        {
            found.violations.push(Site {
                line: token.line,
                rule: "B6",
            });
        }
        if let Some(attr) = grammar::attribute(tokens, at) {
            check_attribute(
                tokens,
                attr,
                groups.is_empty(),
                &mut path_attrs,
                &mut found.violations,
            );
            attr_groups.insert(attr.open, attr.close);
        }
        if matches!(punct(Some(token)), Some('(' | '[' | '{')) {
            if let Some(end) = closing(tokens, at) {
                groups.push(Group {
                    end,
                    module: inline.remove(&at),
                    macro_or_attr: macro_group(tokens, at) || attr_groups.contains_key(&at),
                });
            } else {
                found.violations.push(Site {
                    line: token.line,
                    rule: "E9",
                });
                break;
            }
        }
        let Some(name) = ident(Some(token)) else {
            continue;
        };
        if FILE_MACROS.contains(&name) {
            let in_attr = groups
                .iter()
                .any(|group| attr_groups.values().any(|&end| end == group.end));
            match file_macro(tokens, at, name, in_attr) {
                Ok(file) => found.data.push((file, token.line)),
                Err(rule) => found.violations.push(Site {
                    line: token.line,
                    rule,
                }),
            }
        } else if name == "mod" && !token.raw {
            if symbol(tokens, at + 1, '$') {
                found.violations.push(Site {
                    line: token.line,
                    rule: "E4",
                });
            } else if let Some(module) = grammar::plain_name(tokens.get(at + 1)) {
                if symbol(tokens, at + 2, ';') {
                    if groups.iter().any(|group| group.macro_or_attr) {
                        found.violations.push(Site {
                            line: token.line,
                            rule: "E4",
                        });
                    } else {
                        found.modules.push(Module {
                            name: module,
                            line: token.line,
                            offset: token.start,
                            dirs: groups.iter().filter_map(|group| group.module).collect(),
                            paths: path_attrs.remove(&at).unwrap_or_default(),
                        });
                    }
                } else if symbol(tokens, at + 2, '{') {
                    inline.insert(at + 2, module);
                }
            }
        }
    }
    found
}
