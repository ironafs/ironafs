// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent workflow and Rust fixtures exercised through the live check.

use std::io::Write;
use std::path::Path;

use super::{CHECK, WORKFLOW, inspect};
use crate::os::pin::Pinned;
use crate::{Error, fixture};

const CI: &str = include_str!("../../tests/fixtures/ignored/ci.yml");
const CASES: &str = include_str!("../../tests/fixtures/ignored/cases.rs");
const CASES_FILE: &str = "src/cases.rs";
const HARNESS: &str = r#"
mod dump {
    pub(crate) mod harness {
        const ROLE: &str = "FIXTURE_ROLE";
        pub(crate) fn role() -> Option<String> { std::env::var(ROLE).ok() }
        pub(crate) fn command(entry: &str, role: &str) -> std::process::Command {
            let mut command = std::process::Command::new(std::env::current_exe().unwrap());
            command.args([entry, "--exact", "--ignored"]).env(ROLE, role);
            command
        }
        pub(crate) fn run(command: &mut std::process::Command) {
            command.spawn().unwrap().wait().unwrap();
        }
    }
}
"#;

struct Case {
    name: &'static str,
    source: Option<(&'static str, &'static str)>,
    workflow: Option<(&'static str, &'static str)>,
    expect: &'static [&'static str],
}

const PLANTS: &[Case] = &[
    Case {
        name: "stale union member and unselected test",
        source: Some(("fn marker_b()", "fn new_marker()")),
        workflow: None,
        expect: &[
            "unresolved exact selector cases::marker_b",
            "unselected ignored test sample/lib:sample::cases::new_marker",
        ],
    },
    Case {
        name: "filter matches nothing",
        source: None,
        workflow: Some(("test(/^fs::/)", "test(/^missing::/)")),
        expect: &[
            "filter matches no eligible tests",
            "unselected ignored test sample/test:it::fs::size",
        ],
    },
    Case {
        name: "exclusion removes the only candidate",
        source: None,
        workflow: Some((
            "test(/^cases::ports::/) - test(/sandbox/)",
            "test(/^cases::ports::local_only/) - test(/local_only/)",
        )),
        expect: &[
            "filter matches no eligible tests",
            "unselected ignored test sample/lib:sample::cases::ports::local_only",
        ],
    },
    Case {
        name: "always-false matrix guard",
        source: None,
        workflow: Some((
            "!contains(matrix.withheld, 'single')",
            "matrix.target == 'aarch64-unknown-linux-gnu'",
        )),
        expect: &["unselected ignored test sample/lib:sample::cases::single"],
    },
    Case {
        name: "wrong-target matrix guard",
        source: None,
        workflow: Some((
            "!contains(matrix.withheld, 'single')",
            "matrix.withheld == 'single'",
        )),
        expect: &[
            "unresolved exact selector cases::single",
            "unselected ignored test sample/lib:sample::cases::single",
        ],
    },
    Case {
        name: "unsupported selection",
        source: None,
        workflow: Some(("test(/^fs::/)", "test(/f.::/)")),
        expect: &["unsupported nextest filter"],
    },
    Case {
        name: "unsupported conditional ignore",
        source: Some(("#[ignore]\n#[test]", "#[cfg_attr(test, ignore)]\n#[test]")),
        workflow: None,
        expect: &["unsupported conditional test attribute"],
    },
    Case {
        name: "child reason without the fixed form",
        source: Some(("run only as a child of cases::parent", "a child role")),
        workflow: None,
        expect: &["unselected ignored test sample/lib:sample::cases::child"],
    },
    Case {
        name: "missing child parent",
        source: Some((
            "run only as a child of cases::parent",
            "run only as a child of cases::absent",
        )),
        workflow: None,
        expect: &["missing child parent cases::absent"],
    },
    Case {
        name: "unselected child parent",
        source: Some(("#[test]\nfn parent()", "#[test]\n#[ignore]\nfn parent()")),
        workflow: None,
        expect: &["no selected parent for sample/lib:sample::cases::child"],
    },
    Case {
        name: "feature-gated child parent",
        source: Some((
            "#[test]\nfn parent()",
            "#[cfg(feature = \"std\")]\n#[test]\nfn parent()",
        )),
        workflow: None,
        expect: &["sample/lib:sample::cases::parent: unresolved test cfg or required features"],
    },
    Case {
        name: "missing module input",
        source: Some(("", "")),
        workflow: None,
        expect: &["read source file", "src/cases.rs"],
    },
    Case {
        name: "empty inventory and selections",
        source: Some((CASES, "")),
        workflow: Some((
            CI,
            "on: [push]\njobs:\n  empty:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: cargo nextest run --workspace\n",
        )),
        expect: &["zero ignored tests", "zero selecting steps"],
    },
    Case {
        name: "child launch removed",
        source: Some(("run(&mut command(ENTRY, \"launch\"));", "")),
        workflow: None,
        expect: &["no matching launch for sample/lib:sample::cases::child"],
    },
    Case {
        name: "child role retargeted",
        source: Some(("command(ENTRY, \"launch\")", "command(ENTRY, \"missing\")")),
        workflow: None,
        expect: &["no matching launch for sample/lib:sample::cases::child"],
    },
    Case {
        name: "child role only in a match guard",
        source: Some(("\"launch\" => {}", "_ if role != \"launch\" => {}")),
        workflow: None,
        expect: &["no matching launch for sample/lib:sample::cases::child"],
    },
    Case {
        name: "stale union member with complete coverage",
        source: None,
        workflow: Some((
            "cases::marker_a\n",
            "cases::marker_a\n          cases::ghost\n",
        )),
        expect: &["unresolved exact selector cases::ghost"],
    },
    Case {
        name: "missing workflow input",
        source: None,
        workflow: Some(("", "")),
        expect: &["read CI workflow", ".github/workflows/ci.yml"],
    },
    Case {
        name: "same exact name in a second wrong-package invocation",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"\n          cargo nextest run -p wrong --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
        )),
        expect: &["unresolved exact selector cases::single"],
    },
    Case {
        name: "command behind a false shell guard",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "false && cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
        )),
        expect: &["unselected ignored test sample/lib:sample::cases::single"],
    },
    Case {
        name: "literal loop inside a shell conditional",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "if false; then\n            for x in 1 2; do :; done\n            cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"\n          fi",
        )),
        expect: &["unsupported shell control flow for test selection"],
    },
    Case {
        name: "literal loop inside an unproved loop",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "for outer in $(printf ''); do\n            for x in 1 2; do :; done\n            cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"\n          done",
        )),
        expect: &["unsupported shell control flow for test selection"],
    },
    Case {
        name: "command after a brace group exits",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "{ exit 1; }\n          cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
        )),
        expect: &["unselected ignored test sample/lib:sample::cases::single"],
    },
    Case {
        name: "unsupported matrix condition",
        source: None,
        workflow: Some((
            "!contains(matrix.withheld, 'single')",
            "startsWith(matrix.target, 'x86_64')",
        )),
        expect: &["unsupported workflow condition"],
    },
    Case {
        name: "child launch behind a dead branch",
        source: Some((
            "run(&mut command(ENTRY, \"launch\"));",
            "let mut child_command = command(ENTRY, \"launch\"); if false { run(&mut child_command); }",
        )),
        workflow: None,
        expect: &["no matching launch for sample/lib:sample::cases::child"],
    },
    Case {
        name: "selector printed by a here-document",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "cat <<'EOF'\n          cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"\n          EOF",
        )),
        expect: &["unsupported shell here-document"],
    },
    Case {
        name: "unresolved shell guard",
        source: None,
        workflow: Some((
            "test=cases::single\n          cargo ",
            "test=cases::single\n          test 1 -eq 0 && cargo ",
        )),
        expect: &["unsupported shell control flow for test selection"],
    },
    Case {
        name: "command-local build target",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "CARGO_BUILD_TARGET=x86_64-unknown-linux-musl cargo nextest run -p sample --run-ignored only -E \"test(=$test)\"",
        )),
        expect: &[
            "unresolved exact selector cases::single",
            "unselected ignored test sample/lib:sample::cases::single",
        ],
    },
    Case {
        name: "exported build target",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "export CARGO_BUILD_TARGET=x86_64-unknown-linux-musl\n          cargo nextest run -p sample --run-ignored only -E \"test(=$test)\"",
        )),
        expect: &[
            "unresolved exact selector cases::single",
            "unselected ignored test sample/lib:sample::cases::single",
        ],
    },
    Case {
        name: "bare export of a selector variable",
        source: None,
        workflow: Some((
            "test=cases::single\n          cargo ",
            "test=cases::single\n          export test\n          cargo ",
        )),
        expect: &["unresolved shell word \"test(=$test)\""],
    },
    Case {
        name: "bare export of the implicit build target",
        source: None,
        workflow: Some((
            "cargo nextest run -p sample --target \"$TARGET\" --run-ignored only -E \"test(=$test)\"",
            "true && export CARGO_BUILD_TARGET\n          cargo nextest run -p sample --run-ignored only -E \"test(=$test)\"",
        )),
        expect: &["unsupported shell export for test selection"],
    },
    Case {
        name: "comment and wrong test binary",
        source: None,
        workflow: Some(("--test it --target", "--lib --target")),
        expect: &[
            "filter matches no eligible tests",
            "unselected ignored test sample/test:it::fs::size",
        ],
    },
];

const EXPECTED: &[&str] = &[
    "sample/lib:sample::cases::child crates/sample/src/cases.rs:43 -> child of cases::parent at crates/sample/src/cases.rs:38 (role launch) via tests / Ordinary suite [x86_64-unknown-linux-gnu]",
    "sample/lib:sample::cases::marker_a crates/sample/src/cases.rs:12 -> tests / Marker union [x86_64-unknown-linux-gnu]",
    "sample/lib:sample::cases::marker_b crates/sample/src/cases.rs:15 -> tests / Marker union [x86_64-unknown-linux-gnu]",
    "sample/lib:sample::cases::ports::local_only crates/sample/src/cases.rs:33 -> matrix / Difference [x86_64-unknown-linux-gnu, x86_64-unknown-linux-musl]",
    "sample/lib:sample::cases::ports::sandbox_case crates/sample/src/cases.rs:30 -> matrix / Sandbox [x86_64-unknown-linux-gnu, x86_64-unknown-linux-musl]",
    "sample/lib:sample::cases::privileged_a crates/sample/src/cases.rs:18 -> tests / Privileged union [x86_64-unknown-linux-gnu]",
    "sample/lib:sample::cases::privileged_b crates/sample/src/cases.rs:21 -> tests / Privileged union [x86_64-unknown-linux-gnu]",
    "sample/lib:sample::cases::single crates/sample/src/cases.rs:25 -> matrix / Single [x86_64-unknown-linux-gnu]",
    "sample/test:it::fs::size crates/sample/tests/it/fs.rs:2 -> matrix / Prefix [x86_64-unknown-linux-gnu, x86_64-unknown-linux-musl]",
    "check-ignored: 9 ignored tests covered by 6 selecting steps and 1 child role",
];

fn plant(input: &str, edit: Option<(&str, &str)>) -> String {
    edit.map_or_else(
        || input.to_owned(),
        |(old, new)| input.replacen(old, new, 1),
    )
}

fn fixture(case: Option<&Case>) -> fixture::Fixture {
    let mut fixture = fixture::Fixture::default();
    fixture.add_crate("sample", &[]);
    fixture.manifest_tail(
        "sample",
        "[features]\nstd = []\n\n[[bin]]\nname = \"gated\"\npath = \"src/bin/gated/main.rs\"\nrequired-features = [\"std\"]\n",
    );
    fixture.file(
        "sample",
        "src/bin/gated/main.rs",
        Some("fn main() {}\n#[test] fn requires_std() {}\n"),
    );
    fixture.file(
        "sample",
        "src/lib.rs",
        Some(&format!(
            "#[cfg(all(test, target_os = \"linux\", not(miri)))]\nmod cases;\n{HARNESS}\n#[cfg(feature = \"std\")]\n#[test] fn feature_gated() {{}}\n"
        )),
    );
    let edit = case.and_then(|case| case.source);
    if edit != Some(("", "")) {
        fixture.file("sample", CASES_FILE, Some(&plant(CASES, edit)));
    }
    let integration = if edit == Some((CASES, "")) {
        ""
    } else {
        "mod fs;"
    };
    fixture.file("sample", "tests/it/main.rs", Some(integration));
    fixture.file(
        "sample",
        "tests/it/fs.rs",
        Some("#[ignore]\n#[test] fn size() {}\n"),
    );
    let workflow = case.and_then(|case| case.workflow);
    if workflow != Some(("", "")) {
        fixture.root_file(WORKFLOW, &plant(CI, workflow));
    }
    fixture
}

fn verify(dir: &Path, compiler: &Pinned, output: &mut impl Write) -> Result<(), Error> {
    let mut failures = Vec::new();
    let clean = fixture(None).load(&dir.join("clean"), CHECK, "clean fixture")?;
    let found = inspect(&clean, compiler)?;
    if found != EXPECTED {
        failures.push(format!("clean fixture mappings differ: {found:?}"));
    }
    for (index, case) in PLANTS.iter().enumerate() {
        let workspace = fixture(Some(case)).load(&dir.join(index.to_string()), CHECK, case.name)?;
        let result = inspect(&workspace, compiler);
        let (rejected, diagnostic) = match result {
            Ok(lines) => (false, format!("accepted: {lines:?}")),
            Err(Error::Rules { violations, .. }) => (true, violations.join("\n")),
            Err(error) => (
                true,
                error.to_string().replace(std::path::MAIN_SEPARATOR, "/"),
            ),
        };
        if rejected
            && case
                .expect
                .iter()
                .all(|expected| diagnostic.contains(expected))
        {
            writeln!(output, "caught: {}", case.name)
                .map_err(Error::io("report planted ignore"))?;
        } else {
            failures.push(format!(
                "{} expected {:?}; found {diagnostic}",
                case.name, case.expect
            ));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(Error::SelfTest {
            check: CHECK,
            case: "ignored-test fixtures",
            found: failures,
        })
    }
}

pub(super) fn run(
    target_dir: &Path,
    compiler: &Pinned,
    output: &mut impl Write,
) -> Result<(), Error> {
    let dir = fixture::fresh_dir(target_dir, CHECK)?;
    let result = verify(&dir, compiler, output);
    let cleanup = fixture::remove_dir(&dir);
    result.and(cleanup)
}
