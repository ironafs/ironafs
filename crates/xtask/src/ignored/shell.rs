// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recognises test invocations in CI's command, assignment, loop and sh -c
//! forms. The check inspects these commands without executing the workflow.

use std::collections::BTreeMap;
use std::iter::Peekable;
use std::str::Chars;

/// A bare export leaves a name present with an unproved value.
pub(super) type Env = BTreeMap<String, Option<String>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Mode {
    Ordinary,
    Only,
    All,
}

#[derive(Debug, Clone)]
pub(super) enum Filter {
    All,
    Exact(Vec<String>),
    Prefix {
        prefix: String,
        excluded: Option<String>,
    },
}

impl Filter {
    pub(super) fn matches(&self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Exact(names) => names.iter().any(|item| item == name),
            Self::Prefix { prefix, excluded } => {
                name.starts_with(prefix)
                    && excluded.as_ref().is_none_or(|item| !name.contains(item))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum Binary {
    All,
    Lib,
    Bin(String),
    Test(String),
    AllBins,
    AllTests,
}

impl Binary {
    pub(super) fn matches(&self, kind: &str, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Lib => kind == "lib",
            Self::Bin(binary) => kind == "bin" && name == binary,
            Self::Test(binary) => kind == "test" && name == binary,
            Self::AllBins => kind == "bin",
            Self::AllTests => kind == "test",
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Invocation {
    pub(super) target: Option<String>,
    pub(super) packages: Vec<String>,
    pub(super) binaries: Vec<Binary>,
    pub(super) mode: Mode,
    pub(super) filter: Filter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    End,
    And,
    Or,
    Pipe,
    Background,
}

enum Loop {
    Literal,
    Unproved,
    Conditional,
}

#[derive(Debug)]
struct Statement {
    words: Vec<String>,
    after: After,
}

pub(super) fn may_select(script: &str) -> bool {
    script.contains("nextest") || script.contains("--ignored") || script.contains("--run-ignored")
}

pub(super) fn invocations(script: &str, env: &Env) -> Result<Vec<Invocation>, String> {
    let mut found = Vec::new();
    let mut env = env.clone();
    let mut binary = None;
    let mut after = After::End;
    let mut branch = 0_usize;
    let mut loops = Vec::new();
    let mut unproved_loop = 0_usize;
    let mut live = true;
    let mut and_reachable = Some(true);
    let mut statements = statements(script)?.into_iter().peekable();
    while let Some(Statement { words, after: next }) = statements.next() {
        let previous = after;
        after = match next {
            After::Background => After::End,
            next => next,
        };
        if words.iter().any(|word| word.starts_with("<<")) {
            return Err("unsupported shell here-document".to_owned());
        }
        if !live || (previous == After::And && and_reachable == Some(false)) {
            and_reachable = Some(false);
            continue;
        }
        let reachable = previous != After::And || and_reachable == Some(true);
        and_reachable = None;
        let persist_assignments = branch == 0 && previous == After::End;
        let (args, local) = assignments(&words, &mut env, persist_assignments, &mut binary)?;
        let Some((program, rest)) = args.split_first() else {
            if persist_assignments {
                env = local;
            }
            continue;
        };
        match program.as_str() {
            "if" | "case" | "function" => {
                branch += 1;
                continue;
            }
            "while" | "until" => {
                branch += 1;
                loops.push(Loop::Conditional);
                continue;
            }
            "fi" | "esac" => {
                branch = branch.saturating_sub(1);
                continue;
            }
            "for" => {
                loops.push(if literal_loop(rest) {
                    Loop::Literal
                } else {
                    unproved_loop += 1;
                    Loop::Unproved
                });
                continue;
            }
            "done" => {
                match loops.pop() {
                    Some(Loop::Unproved) => unproved_loop -= 1,
                    Some(Loop::Conditional) => branch = branch.saturating_sub(1),
                    Some(Loop::Literal) | None => (),
                }
                continue;
            }
            "exit" | "return" if branch == 0 && previous == After::End => {
                live = false;
                continue;
            }
            "{" if branch == 0
                && unproved_loop == 0
                && previous == After::End
                && next == After::End
                && matches!(rest.first().map(String::as_str), Some("exit" | "return"))
                && statements.peek().is_some_and(|close| {
                    close.words == ["}"]
                        && matches!(close.after, After::End | After::And | After::Or)
                }) =>
            {
                live = false;
                continue;
            }
            _ => (),
        }
        // A same-line `do` can precede the first command in a literal loop.
        let args = if program == "do" { rest } else { args };
        and_reachable = reachable.then(|| supported_guard(args)).flatten();
        let selected = select(args, &local, binary.as_ref())?;
        if !selected.is_empty() {
            if !reachable
                || branch != 0
                || unproved_loop != 0
                || previous == After::Or
                || previous == After::Pipe
            {
                return Err("unsupported shell control flow for test selection".to_owned());
            }
            found.extend(selected);
        }
    }
    Ok(found)
}

/// The commands that can guard the test inside the namespace. They can
/// succeed on a prepared runner, and the job log shows whether they did.
fn supported_guard(args: &[String]) -> Option<bool> {
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["false"] => Some(false),
        ["true" | ":"] | ["ip", "link", "set", "lo", "up"] => Some(true),
        ["sysctl", "-q", "-w", value] if value.starts_with("net.ipv6.bindv6only=") => Some(true),
        _ => None,
    }
}

fn literal_loop(words: &[String]) -> bool {
    let [_, keyword, values @ ..] = words else {
        return false;
    };
    if keyword != "in" || values.is_empty() {
        return false;
    }
    values.iter().all(|value| {
        !value.contains(['*', '?', '[', '\x60'])
            && (!value.contains('$')
                || matches!(
                    value.as_str(),
                    "\"$dir/core.%p\"" | "\"|$collector $dir/core.%p\""
                ))
    })
}

fn select(
    args: &[String],
    env: &Env,
    binary: Option<&Invocation>,
) -> Result<Vec<Invocation>, String> {
    let end = args
        .iter()
        .position(|word| word.starts_with('>') || word.starts_with("2>"))
        .unwrap_or(args.len());
    let Some((first, rest)) = args.get(..end).and_then(|args| args.split_first()) else {
        return Ok(Vec::new());
    };
    if cargo_word(first) {
        if let [nextest, run, options @ ..] = rest
            && nextest == "nextest"
            && run == "run"
        {
            return Ok(vec![nextest_args(options, env)?]);
        }
        if rest
            .iter()
            .any(|word| matches!(word.as_str(), "--ignored" | "--run-ignored"))
            && rest.first().is_some_and(|word| word == "test")
        {
            return Err("unsupported cargo test invocation with ignored flags".to_owned());
        }
    }
    if let ["sudo", "env"] = [first.as_str(), rest.first().map_or("", String::as_str)] {
        return namespace(rest.get(1..).unwrap_or_default(), env);
    }
    if first == "sudo"
        && rest.first().is_some_and(|word| word == "systemd-run")
        && rest.iter().any(|word| unquote(word) == "--ignored")
    {
        return sandbox(rest.get(1..).unwrap_or_default(), binary);
    }
    if matches!(unquote(first), "$binary" | "${binary}")
        && rest.iter().any(|word| unquote(word) == "--ignored")
    {
        return libtest(rest, binary).map(|test| vec![test]);
    }
    if args
        .iter()
        .any(|word| matches!(unquote(word), "--ignored" | "--run-ignored"))
        && !matches!(first.as_str(), "echo" | "printf" | "grep" | "test" | "[[")
    {
        return Err(format!(
            "unsupported test invocation beginning with {first}"
        ));
    }
    Ok(Vec::new())
}

fn namespace(args: &[String], env: &Env) -> Result<Vec<Invocation>, String> {
    let skip = args
        .iter()
        .take_while(|word| assignment(unquote(word)).is_some())
        .count();
    let rest = args.get(skip..).unwrap_or_default();
    if let [unshare, net, dash, sh, option, script] = rest
        && [unshare.as_str(), net, dash, sh, option] == ["unshare", "--net", "--", "sh", "-c"]
        && script.starts_with('\'')
        && script.ends_with('\'')
    {
        let mut forwarded = Env::new();
        for word in args.iter().take(skip) {
            if let Some((name, value)) = assignment(unquote(word))
                && matches!(name, "TARGET" | "CARGO_BUILD_TARGET")
            {
                forwarded.insert(name.to_owned(), Some(expand(value, env)?));
            }
        }
        return invocations(unquote(script), &forwarded);
    }
    if args.iter().any(|word| may_select(word)) {
        return Err("unsupported namespace command for test selection".to_owned());
    }
    Ok(Vec::new())
}

fn cargo_word(word: &str) -> bool {
    matches!(unquote(word), "cargo" | "$HOME/.cargo/bin/cargo")
}

fn nextest_args(args: &[String], env: &Env) -> Result<Invocation, String> {
    let (mut invocation, options) = cargo_args(args, env)?;
    let mut at = 0;
    while let Some(flag) = options.get(at).map(String::as_str) {
        let value = || {
            options
                .get(at + 1)
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        let after = match flag {
            "--run-ignored" if invocation.mode == Mode::Ordinary => {
                invocation.mode = match unquote(value()?) {
                    "only" => Mode::Only,
                    "all" => Mode::All,
                    other => return Err(format!("unsupported --run-ignored mode {other}")),
                };
                2
            }
            "-E" | "--filter-expr" if matches!(invocation.filter, Filter::All) => {
                invocation.filter = filter(&expand(value()?, env)?)?;
                2
            }
            "--profile" | "--retries" | "--no-tests" => {
                let _ = value()?;
                2
            }
            "--locked" | "--offline" => 1,
            _ => return Err(format!("unsupported nextest argument {flag}")),
        };
        at += after;
    }
    if invocation.mode != Mode::Ordinary && matches!(invocation.filter, Filter::All) {
        return Err("ignored nextest invocation without a supported filter".to_owned());
    }
    Ok(invocation)
}

fn cargo_args(args: &[String], env: &Env) -> Result<(Invocation, Vec<String>), String> {
    if env
        .iter()
        .any(|(name, value)| value.is_none() && unsupported_selection_env(name))
    {
        return Err("unsupported shell export for test selection".to_owned());
    }
    let mut invocation = Invocation {
        target: None,
        packages: Vec::new(),
        binaries: Vec::new(),
        mode: Mode::Ordinary,
        filter: Filter::All,
    };
    let mut workspace = false;
    let mut other = Vec::new();
    let mut at = 0;
    while let Some(raw) = args.get(at) {
        let flag = unquote(raw);
        if flag.starts_with('>') || flag.starts_with("2>") {
            break;
        }
        // Redirections after options are outside the test's argv.
        let value = || {
            args.get(at + 1)
                .ok_or_else(|| format!("missing value for {flag}"))
                .and_then(|value| expand(value, env))
        };
        at += match flag {
            "--workspace" => {
                workspace = true;
                1
            }
            "-p" | "--package" => {
                invocation.packages.push(value()?);
                2
            }
            "--target" if invocation.target.is_none() => {
                invocation.target = Some(value()?);
                2
            }
            "--lib" => {
                invocation.binaries.push(Binary::Lib);
                1
            }
            "--bin" => {
                invocation.binaries.push(Binary::Bin(value()?));
                2
            }
            "--test" => {
                invocation.binaries.push(Binary::Test(value()?));
                2
            }
            "--bins" => {
                invocation.binaries.push(Binary::AllBins);
                1
            }
            "--tests" => {
                invocation.binaries.push(Binary::AllTests);
                1
            }
            _ => {
                other.push(raw.clone());
                1
            }
        };
    }
    if workspace != invocation.packages.is_empty() {
        return Err("test invocation must name --workspace or a package".to_owned());
    }
    if invocation.binaries.is_empty() {
        invocation.binaries.push(Binary::All);
    }
    if invocation.target.is_none() {
        invocation.target = match env.get("CARGO_BUILD_TARGET") {
            Some(Some(target)) => Some(expand(target, env)?),
            Some(None) => return Err("unsupported shell export for test selection".to_owned()),
            None => None,
        };
    }
    Ok((invocation, other))
}

fn filter(text: &str) -> Result<Filter, String> {
    let unsupported = || format!("unsupported nextest filter {text}");
    if text.starts_with("test(=") {
        let mut names = Vec::new();
        for member in text.split('|') {
            let name = member
                .trim()
                .strip_prefix("test(=")
                .and_then(|s| s.strip_suffix(')'))
                .filter(|name| test_name(name))
                .ok_or_else(unsupported)?;
            names.push(name.to_owned());
        }
        return Ok(Filter::Exact(names));
    }
    let (prefix, difference) = text
        .split_once(" - ")
        .map_or((text, None), |(prefix, rest)| (prefix, Some(rest)));
    let prefix = prefix
        .strip_prefix("test(/^")
        .and_then(|s| s.strip_suffix("/)"))
        .filter(|s| literal_pattern(s))
        .ok_or_else(unsupported)?;
    let excluded = difference
        .map(|rest| {
            rest.strip_prefix("test(/")
                .and_then(|s| s.strip_suffix("/)"))
                .filter(|s| literal_pattern(s))
                .map(str::to_owned)
                .ok_or_else(unsupported)
        })
        .transpose()?;
    Ok(Filter::Prefix {
        prefix: prefix.to_owned(),
        excluded,
    })
}

fn literal_pattern(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':' | b'-'))
}

pub(super) fn test_name(name: &str) -> bool {
    name.split("::").all(|part| {
        part.chars()
            .next()
            .is_some_and(|ch| ch.is_alphabetic() || ch == '_')
            && part.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
    })
}

/// Proves the provenance of the libtest binary selected by the sandbox
/// command: the compiler-artifact executable of the package's lib test.
fn executable(value: &str, env: &Env) -> Result<Option<Invocation>, String> {
    let Some(script) = value.strip_prefix("$(").and_then(|s| s.strip_suffix(')')) else {
        return Ok(None);
    };
    let commands = statements(script)?;
    let [cargo, python] = commands.as_slice() else {
        return Ok(None);
    };
    let Some((tool, args)) = cargo.words.split_first() else {
        return Ok(None);
    };
    let Some((subcommand, args)) = args.split_first() else {
        return Ok(None);
    };
    if !cargo_word(tool) || subcommand != "test" || cargo.after != After::Pipe {
        return Ok(None);
    }
    let (invocation, other) = cargo_args(args, env)?;
    let valid_args = other
        .iter()
        .map(String::as_str)
        .filter(|word| *word != "--locked")
        .eq(["--no-run", "--message-format", "json"]);
    let ["python3", "-c", body] = python
        .words
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap_or(["", "", ""])
    else {
        return Ok(None);
    };
    let expected = r#"import json, sys
for line in sys.stdin:
    item = json.loads(line)
    if item.get("reason") == "compiler-artifact" and item.get("executable") and item.get("profile", {}).get("test"):
        print(item["executable"])"#;
    if !valid_args
        || !matches!(invocation.binaries.as_slice(), [Binary::Lib])
        || invocation.packages.len() != 1
        || !unquote(body)
            .lines()
            .map(str::trim_end)
            .eq(expected.lines())
    {
        return Ok(None);
    }
    Ok(Some(invocation))
}

fn sandbox(args: &[String], binary: Option<&Invocation>) -> Result<Vec<Invocation>, String> {
    let mut args = args.iter();
    while let Some(argument) = args.next() {
        match unquote(argument) {
            "--quiet" | "--wait" | "--pipe" | "--collect" => (),
            "-p" if args.next().is_some_and(|word| word.contains('=')) => (),
            "$binary" | "${binary}" => {
                let rest: Vec<_> = args.cloned().collect();
                return libtest(&rest, binary).map(|test| vec![test]);
            }
            _ => break,
        }
    }
    Err("unsupported systemd-run test invocation".to_owned())
}

fn libtest(args: &[String], binary: Option<&Invocation>) -> Result<Invocation, String> {
    let Some(mut invocation) = binary.cloned() else {
        return Err("unresolved libtest executable".to_owned());
    };
    let mut args = args
        .iter()
        .map(|word| unquote(word))
        .take_while(|word| !word.starts_with('>') && !word.starts_with("2>"));
    let Some("--ignored") = args.next() else {
        return Err("unsupported libtest flags".to_owned());
    };
    let Some("--exact") = args.next() else {
        return Err("unsupported libtest flags".to_owned());
    };
    let name = args
        .next()
        .filter(|name| test_name(name))
        .ok_or("unresolved libtest exact name")?;
    if args.next().is_some() {
        return Err("unsupported libtest arguments".to_owned());
    }
    invocation.mode = Mode::Only;
    invocation.filter = Filter::Exact(vec![name.to_owned()]);
    Ok(invocation)
}

fn assignments<'a>(
    words: &'a [String],
    env: &mut Env,
    persist: bool,
    binary: &mut Option<Invocation>,
) -> Result<(&'a [String], Env), String> {
    let mut local = env.clone();
    let (export, mut args) = match words {
        [program, rest @ ..] if program == "export" => (true, rest),
        args => (false, args),
    };
    while let Some((word, rest)) = args.split_first() {
        if let Some((name, value)) = assignment(word) {
            if name == "binary" && rest.is_empty() && persist {
                *binary = executable(value, &local)?;
            }
            local.insert(name.to_owned(), Some(value.to_owned()));
        } else if export {
            if !variable_name(word) {
                return Err("unsupported shell export for test selection".to_owned());
            }
            if word == "binary" {
                *binary = None;
            }
            // A conditional export can still affect a later selection.
            if !persist {
                env.insert(word.to_owned(), None);
            }
            local.insert(word.to_owned(), None);
        } else {
            break;
        }
        args = rest;
    }
    Ok((args, local))
}

fn assignment(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once('=')?;
    variable_name(name).then_some((name, value))
}

fn variable_name(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) fn unsupported_selection_env(name: &str) -> bool {
    matches!(
        name,
        "RUSTFLAGS"
            | "CARGO_ENCODED_RUSTFLAGS"
            | "RUSTC"
            | "RUSTC_WRAPPER"
            | "NEXTEST_PROFILE"
            | "NEXTEST_FILTER_EXPR"
    )
}

fn unquote(word: &str) -> &str {
    word.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| word.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(word)
}

fn expand(word: &str, env: &Env) -> Result<String, String> {
    let unresolved = || format!("unresolved shell word {word}");
    let get = |key| {
        env.get(key)
            .and_then(Option::as_deref)
            .ok_or_else(unresolved)
    };
    if word.starts_with('\'') && word.ends_with('\'') {
        return Ok(unquote(word).to_owned());
    }
    let text = unquote(word);
    if let Some(key) = text
        .strip_prefix("${")
        .and_then(|s| s.strip_suffix("% | }"))
    {
        let command = get(key)?;
        let list = command
            .strip_prefix("$(printf 'test(=%s) | ' $")
            .and_then(|s| s.strip_suffix(')'))
            .ok_or_else(unresolved)?;
        let list = get(list)?;
        if !list.starts_with('"') || !list.ends_with('"') {
            return Err(unresolved());
        }
        let values = unquote(list).split_whitespace();
        if values.clone().any(|name| !test_name(name)) {
            return Err(unresolved());
        }
        return Ok(values
            .map(|name| format!("test(={name})"))
            .collect::<Vec<_>>()
            .join(" | "));
    }
    if let Some(key) = text.strip_prefix('$') {
        let key = key
            .strip_prefix('{')
            .and_then(|k| k.strip_suffix('}'))
            .unwrap_or(key);
        let value = unquote(get(key)?);
        if value.contains(['$', '\\', '\x60']) {
            return Err(unresolved());
        }
        return Ok(value.to_owned());
    }
    if let Some(key) = text
        .strip_prefix("test(=$")
        .and_then(|s| s.strip_suffix(')'))
    {
        let name = unquote(get(key)?);
        if !test_name(name) {
            return Err(unresolved());
        }
        return Ok(format!("test(={name})"));
    }
    if text.contains(['$', '\\', '\x60', '"', '\'']) {
        return Err(unresolved());
    }
    Ok(text.to_owned())
}

fn statements(script: &str) -> Result<Vec<Statement>, String> {
    let mut statements = Vec::new();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut chars = script.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if chars.peek() == Some(&'\n') => {
                chars.next();
            }
            '\\' => {
                word.push(ch);
                word.push(chars.next().ok_or("dangling shell escape")?);
            }
            '#' if word.is_empty() => {
                while chars.peek().is_some_and(|ch| *ch != '\n') {
                    chars.next();
                }
            }
            '"' | '\'' => {
                word.push(ch);
                quoted(ch, &mut chars, &mut word)?;
            }
            '$' if matches!(chars.peek(), Some('(' | '{')) => {
                word.push(ch);
                substitution(&mut chars, &mut word)?;
            }
            '\n' | ';' | '&' | '|' => {
                if ch == '&' && word.ends_with('>') {
                    word.push(ch);
                    continue;
                }
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                let after = match ch {
                    '&' if chars.next_if_eq(&'&').is_some() => After::And,
                    '&' => After::Background,
                    '|' if chars.next_if_eq(&'|').is_some() => After::Or,
                    '|' => After::Pipe,
                    _ => After::End,
                };
                if !words.is_empty() {
                    statements.push(Statement {
                        words: std::mem::take(&mut words),
                        after,
                    });
                }
            }
            ch if ch.is_whitespace() => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            _ => word.push(ch),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    if !words.is_empty() {
        statements.push(Statement {
            words,
            after: After::End,
        });
    }
    Ok(statements)
}

fn quoted(quote: char, chars: &mut Peekable<Chars<'_>>, word: &mut String) -> Result<(), String> {
    while let Some(ch) = chars.next() {
        if ch == quote {
            word.push(ch);
            return Ok(());
        }
        if quote == '"' {
            if ch == '\\' && chars.next_if_eq(&'\n').is_some() {
                continue;
            }
            if ch == '\\' {
                word.push(ch);
                word.push(chars.next().ok_or("dangling quoted shell escape")?);
                continue;
            }
            if ch == '$' && matches!(chars.peek(), Some('(' | '{')) {
                word.push(ch);
                substitution(chars, word)?;
                continue;
            }
        }
        word.push(ch);
    }
    Err("unclosed shell quote".to_owned())
}

fn substitution(chars: &mut Peekable<Chars<'_>>, word: &mut String) -> Result<(), String> {
    let open = chars.next().ok_or("unclosed shell substitution")?;
    let close = if open == '(' { ')' } else { '}' };
    word.push(open);
    let mut depth = 1;
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.next_if_eq(&'\n').is_some() {
            continue;
        }
        word.push(ch);
        match ch {
            '\\' => word.push(chars.next().ok_or("dangling shell substitution escape")?),
            '\'' | '"' => quoted(ch, chars, word)?,
            _ if ch == open => depth += 1,
            _ if ch == close => {
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            }
            _ => (),
        }
    }
    Err("unclosed shell substitution".to_owned())
}
