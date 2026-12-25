// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exercise the same file selection and external tools as the hosted lint.

use std::io::{self, Write};
use std::path::Path;

use super::{CHECK, DIRECTORY, invoke};
use crate::{Error, fixture};

pub(super) const CLEAN: &str = "on: push\njobs:\n  probe:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: echo \"$GITHUB_SHA\"\n";

pub(super) fn run(
    root: &Path,
    actionlint: &Path,
    shellcheck: &Path,
    config: &Path,
    output: &mut impl Write,
) -> Result<(), Error> {
    let dir = root.join(DIRECTORY);
    let first = dir.join("first.yml");
    let second = dir.join("second.yaml");
    fixture::write_file(&first, CLEAN)?;
    fixture::write_file(&second, CLEAN)?;
    let lint = |tool: &Path| invoke(root, actionlint, tool, config, &mut Vec::new());
    let report = |error| Error::io("report workflow lint self-test")(error);
    lint(shellcheck)?;
    writeln!(output, "passed: clean workflows").map_err(report)?;
    for (file, body, diagnostic, kind) in [
        (&first, "$GITHUB_SHA", "SC2086:", "[shellcheck]"),
        (
            &second,
            "\"${{ needs.absent.result }}\"",
            "property \"absent\" is not defined",
            "[expression]",
        ),
    ] {
        fixture::write_file(file, &CLEAN.replace("\"$GITHUB_SHA\"", body))?;
        let result = lint(shellcheck);
        fixture::write_file(file, CLEAN)?;
        if !matches!(&result, Err(Error::Rules { check: CHECK, violations })
            if matches!(violations.as_slice(), [line] if line.contains(diagnostic) && line.ends_with(kind)))
        {
            return Err(Error::self_test(
                CHECK,
                diagnostic,
                vec![format!("{result:?}")],
            ));
        }
        writeln!(output, "caught: {kind} {diagnostic}").map_err(report)?;
    }
    let missing = lint(&root.join("missing-shellcheck"));
    if !matches!(&missing, Err(Error::Io { operation: "run shellcheck --version", source }) if source.kind() == io::ErrorKind::NotFound)
    {
        return Err(Error::self_test(
            CHECK,
            "missing ShellCheck",
            vec![format!("{missing:?}")],
        ));
    }
    writeln!(output, "caught: missing ShellCheck executable").map_err(report)
}
