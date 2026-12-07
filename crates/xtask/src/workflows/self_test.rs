// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passing split definitions and planted workflow refusals.

use std::io::Write;

use super::{CHECK, Classification, Destination, Inventory, Report, Role, Workflow, evaluate};
use crate::Error;

const PR: &str = include_str!("../../../../.github/workflows/ci.yml");
const MAIN: &str = include_str!("../../../../.github/workflows/ci-main.yml");
const PARKED: &str = include_str!("../../tests/fixtures/workflows/stage-a.yml");
const PARKED_MIRI: &str = include_str!("../../tests/fixtures/workflows/stage-a-miri.yml");
const MEASURE: &str = include_str!("../../tests/fixtures/workflows/cell-isolation-measure.yml");

/// A single change to the passing PR fixture and its deciding diagnostic.
struct Case {
    name: &'static str,
    before: &'static str,
    after: &'static str,
    expected: &'static str,
}

const CASES: &[Case] = &[
    Case {
        name: "second event",
        before: "on:\n",
        after: "on:\n  push:\n    branches: [main]\n",
        expected: "(1) sole pull_request trigger",
    },
    Case {
        name: "wrong base",
        before: "branches: [main]",
        after: "branches: [other]",
        expected: "(1) literal main base",
    },
    Case {
        name: "unfiltered base",
        before: "    branches: [main]\n",
        after: "",
        expected: "(1) literal main base",
    },
    Case {
        name: "filtered paths",
        before: "    branches: [main]",
        after: "    branches: [main]\n    paths: [src/**]",
        expected: "(1) path filters",
    },
    Case {
        name: "wrong activities",
        before: "opened, edited, synchronize, reopened",
        after: "opened, synchronize",
        expected: "(1) pull_request activities",
    },
    Case {
        name: "missing candidate guard",
        before: "    if: >-\n      github.event.repository.id > 0 &&\n      github.event.pull_request.head.repo.id == github.event.repository.id &&\n      github.event.pull_request.base.repo.id == github.event.repository.id\n",
        after: "",
        expected: "(1) candidate origin guard",
    },
    Case {
        name: "missing terminal origin",
        before: "          [[ -n \"$EVENT_REPO_ID\" && \"$HEAD_REPO_ID\" == \"$EVENT_REPO_ID\" && \"$BASE_REPO_ID\" == \"$EVENT_REPO_ID\" ]]\n",
        after: "",
        expected: "(1) terminal origin validation",
    },
    Case {
        name: "job-level terminal origin",
        before: "    if: always()",
        after: "    if: github.event.pull_request.head.repo.id == github.event.repository.id",
        expected: "(1) terminal must run with always()",
    },
    Case {
        name: "PR target",
        before: "  pull_request:\n",
        after: "  pull_request_target:\n",
        expected: "(2) pull_request_target",
    },
    Case {
        name: "write grant",
        before: "      contents: read",
        after: "      contents: write",
        expected: "(5) effective permissions",
    },
    Case {
        name: "extra read scope",
        before: "      contents: read",
        after: "      contents: read\n      actions: read",
        expected: "(5) effective permissions",
    },
    Case {
        name: "missing effective grant",
        before: "permissions: {}",
        after: "# unspecified permissions",
        expected: "(5) missing effective permissions",
    },
    Case {
        name: "missing persistence setting",
        before: "          persist-credentials: false\n",
        after: "",
        expected: "(6) checkout inputs",
    },
    Case {
        name: "alternate checkout token",
        before: "          persist-credentials: false",
        after: "          persist-credentials: false\n          token: stand-in",
        expected: "(6) checkout inputs",
    },
    Case {
        name: "alternate checkout ref",
        before: "ref: ${{ github.sha }}",
        after: "ref: ${{ github.event.pull_request.head.sha }}",
        expected: "(6) checkout inputs",
    },
    Case {
        name: "direct secret",
        before: "    timeout-minutes: 15",
        after: "    env:\n      VALUE: ${{ secrets.STAND_IN }}\n    timeout-minutes: 15",
        expected: "(7) secret reference",
    },
    Case {
        name: "forwarded secrets",
        before: "    timeout-minutes: 15",
        after: "    secrets: inherit\n    timeout-minutes: 15",
        expected: "(7) secret forwarding",
    },
    Case {
        name: "bracket token",
        before: "    timeout-minutes: 15",
        after: "    env:\n      VALUE: ${{ github['token'] }}\n    timeout-minutes: 15",
        expected: "(8) token or whole context",
    },
    Case {
        name: "serialized context",
        before: "    timeout-minutes: 15",
        after: "    env:\n      VALUE: ${{ toJSON(github) }}\n    timeout-minutes: 15",
        expected: "(8) token or whole context",
    },
    Case {
        name: "environment",
        before: "    timeout-minutes: 15",
        after: "    environment: named\n    timeout-minutes: 15",
        expected: "(9) job environment",
    },
    Case {
        name: "OIDC deny entry",
        before: "      contents: read",
        after: "      contents: read\n      id-token: none",
        expected: "(10) id-token permission",
    },
    Case {
        name: "pinned action with caching",
        before: "      - name: Install Rust",
        after: "      - uses: actions/example@1111111111111111111111111111111111111111\n        with:\n          cache: true\n      - name: Install Rust",
        expected: "(11) cache action or input",
    },
    Case {
        name: "artifact upload",
        before: "      - name: Install Rust",
        after: "      - uses: actions/upload-artifact@1111111111111111111111111111111111111111\n      - name: Install Rust",
        expected: "(12) artifact flow",
    },
    Case {
        name: "artifact download",
        before: "      - name: Install Rust",
        after: "      - uses: actions/download-artifact@1111111111111111111111111111111111111111\n      - name: Install Rust",
        expected: "(12) artifact flow",
    },
    Case {
        name: "unmeasured runner",
        before: "runs-on: ubuntu-24.04",
        after: "runs-on: windows-latest",
        expected: "(13) runner label",
    },
    Case {
        name: "self-hosted group",
        before: "runs-on: ubuntu-24.04",
        after: "runs-on:\n      group: self-hosted",
        expected: "(13) runner label",
    },
    Case {
        name: "unresolved runner",
        before: "runs-on: ${{ matrix.runner }}",
        after: "runs-on: ${{ matrix.missing }}",
        expected: "(13) runner label",
    },
    Case {
        name: "empty expansion",
        before: "runner: [ubuntu-24.04, ubuntu-24.04-arm]",
        after: "runner: []",
        expected: "(13) empty matrix dimension",
    },
    Case {
        name: "unknown alias",
        before: "- *install-nextest",
        after: "- *other",
        expected: "unknown alias",
    },
    Case {
        name: "redeclared anchor",
        before: "- *install-nextest",
        after: "- &install-nextest\n        name: Other\n        run: echo other",
        expected: "redeclared anchor",
    },
    Case {
        name: "forward alias",
        before: "- &install-nextest\n        name: Install cargo-nextest",
        after: "- *install-nextest\n      - name: Install cargo-nextest",
        expected: "forward or recursive alias",
    },
    Case {
        name: "recursive alias",
        before: "name: Install cargo-nextest",
        after: "name: *install-nextest",
        expected: "forward or recursive alias",
    },
    Case {
        name: "misplaced alias",
        before: "name: os-linux (",
        after: "opaque: *install-nextest\n    name: os-linux (",
        expected: "misplaced alias",
    },
    Case {
        name: "misplaced anchor",
        before: "permissions: {}",
        after: "permissions: &install-nextest {}",
        expected: "misplaced anchor",
    },
    Case {
        name: "merge key",
        before: "permissions: {}",
        after: "<<: {}",
        expected: "merge key",
    },
    Case {
        name: "tag",
        before: "permissions: {}",
        after: "permissions: !!map {}",
        expected: "yaml tag",
    },
    Case {
        name: "duplicate key",
        before: "permissions: {}",
        after: "permissions: {}\npermissions: {}",
        expected: "duplicate key",
    },
    Case {
        name: "unparsed input",
        before: "permissions: {}",
        after: "permissions: [unclosed",
        expected: "unparsed yaml",
    },
    Case {
        name: "opaque shell body",
        before: "run: cargo fmt --all --check",
        after: "run: echo unreviewed",
        expected: "unreviewed workflow definition",
    },
];

const LISTENER: &str = "on:\n  workflow_run:\n    workflows: [CI]\n    types: [completed]\n";

const ROUTES: &[(&str, &str, &str)] = &[
    (
        "branch push",
        "on:\n  push:\n    branches: [candidate]\n",
        "(2) alternate push",
    ),
    (
        "tag push",
        "on:\n  push:\n    tags: ['*']\n",
        "(2) alternate push",
    ),
    (
        "scheduled candidate fetch",
        "on:\n  schedule:\n    - cron: '0 0 * * *'\njobs:\n  a:\n    steps:\n      - run: git fetch origin refs/heads/candidate\n",
        "(2) selectable event",
    ),
    (
        "dispatch with selectable ref",
        "on:\n  workflow_dispatch:\n    inputs:\n      ref:\n        type: string\njobs:\n  a:\n    steps:\n      - run: git fetch origin ${{ inputs.ref }}\n",
        "(2) selectable event",
    ),
    (
        "default-branch output listener",
        LISTENER,
        "(3) workflow_run listener",
    ),
    (
        "dispatch forwarder",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - run: gh workflow run other.yml\n",
        "(3) dispatch forwarding",
    ),
    (
        "independent PR output reader",
        "on: workflow_dispatch\njobs:\n  a:\n    steps:\n      - run: gh run download 123\n",
        "(4) independent run output",
    ),
];

fn inventory(role: Role, files: &[(&str, &str)]) -> Result<Inventory, Error> {
    Ok(Inventory {
        role,
        reference: "refs/heads/main".into(),
        tree: String::new(),
        commit: String::new(),
        files: files
            .iter()
            .map(|(name, text)| Workflow::new((*name).into(), (*text).into()))
            .collect::<Result<_, _>>()?,
    })
}

const SPLIT: [(&str, &str); 2] = [("ci.yml", PR), ("ci-main.yml", MAIN)];

fn inspect(files: &[(&str, &str)]) -> Result<Report, Error> {
    Ok(evaluate(None, &[inventory(Role::Candidate, files)?]))
}

fn admitted(
    destination: &Destination,
    candidate: &[(&str, &str)],
    other: &[(&str, &str)],
) -> Result<Report, Error> {
    let [pr, main] = SPLIT;
    let mut candidate = inventory(Role::Candidate, candidate)?;
    candidate.reference.clone_from(&destination.reference);
    candidate.tree.clone_from(&destination.tree);
    let mut sources = vec![
        candidate,
        inventory(Role::Base, &[pr, main])?,
        inventory(Role::Default, &[pr, main])?,
    ];
    if destination.pr.is_some() {
        let mut merge = sources
            .first()
            .cloned()
            .ok_or_else(|| Error::self_test(CHECK, "prospective merge fixture", Vec::new()))?;
        merge.role = Role::Merge;
        sources.push(merge);
    }
    if !other.is_empty() {
        let mut other = inventory(Role::Other, other)?;
        other.reference = "refs/heads/other".into();
        sources.push(other);
    }
    Ok(evaluate(Some(destination), &sources))
}

fn check(
    output: &mut impl Write,
    name: &'static str,
    report: &Report,
    expected: Option<&str>,
    class: Classification,
) -> Result<(), Error> {
    let deciding = match expected {
        Some(reason) => report.violations.iter().find(|line| line.contains(reason)),
        None => None,
    };
    let passed = expected.map_or(report.violations.is_empty(), |_| deciding.is_some())
        && report.classes.contains(&class);
    if !passed {
        return Err(Error::self_test(CHECK, name, report.lines()));
    }
    let line = deciding.map_or_else(
        || format!("passed: {name}"),
        |why| format!("caught: {name}: {why}"),
    );
    writeln!(output, "{line}").map_err(Error::io("report check-workflows self-test"))
}

pub(super) fn run(output: &mut impl Write) -> Result<(), Error> {
    let [pr, main] = SPLIT;
    let baseline = inspect(&SPLIT)?;
    for (name, class) in [
        ("the split PR workflow", Classification::Pr),
        ("the split main-push workflow", Classification::Main),
    ] {
        check(output, name, &baseline, None, class)?;
    }
    let equivalent = PR.replacen(
        "    branches: [main]\n    types: [opened, edited, synchronize, reopened]",
        "    types: [reopened, edited, opened, synchronize]\n    branches:\n      - main",
        1,
    );
    check(
        output,
        "equivalent literal PR trigger",
        &inspect(&[("ci.yml", &equivalent), main])?,
        None,
        Classification::Pr,
    )?;
    for case in CASES {
        if !PR.contains(case.before) {
            return Err(Error::self_test(
                CHECK,
                case.name,
                vec!["fixture replacement is absent".into()],
            ));
        }
        let changed = PR.replacen(case.before, case.after, 1);
        check(
            output,
            case.name,
            &inspect(&[("ci.yml", &changed), main])?,
            Some(case.expected),
            Classification::Refused,
        )?;
    }
    for (name, route, expected) in ROUTES {
        check(
            output,
            name,
            &inspect(&[pr, main, ("other.yml", route)])?,
            Some(expected),
            Classification::Refused,
        )?;
    }
    for (name, source, reason) in [
        ("empty workflow", "", "empty workflow"),
        (
            "unknown top-level input",
            "---\nany: thing\n",
            "unparsed yaml",
        ),
    ] {
        check(
            output,
            name,
            &inspect(&[("ci.yml", source), main])?,
            Some(reason),
            Classification::Refused,
        )?;
    }
    check_admission(output)?;
    check_parked(output)?;
    check_measurement(output)?;
    writeln!(output, "{CHECK} --self-test: the split workflows and all planted cases matched their expected outcomes")
        .map_err(Error::io("report check-workflows self-test"))
}

const STAND_IN: &str = "1111111111111111111111111111111111111111";

fn check_admission(output: &mut impl Write) -> Result<(), Error> {
    let [pr, _] = SPLIT;
    let dest = Destination {
        reference: "refs/heads/candidate".into(),
        head: STAND_IN.into(),
        base: STAND_IN.into(),
        tree: STAND_IN.into(),
        glm: true,
        pr: Some(1),
    };
    check(
        output,
        "admitted PR candidate",
        &admitted(&dest, &SPLIT, &[])?,
        None,
        Classification::Pr,
    )?;
    let wrong_main = MAIN.replacen("ref: ${{ github.sha }}", "ref: ${{ github.ref }}", 1);
    check(
        output,
        "main push checkout must be the landed SHA",
        &inspect(&[pr, ("ci-main.yml", &wrong_main)])?,
        Some("(6) checkout inputs"),
        Classification::Refused,
    )?;
    check(
        output,
        "route crossing refs",
        &admitted(&dest, &SPLIT, &[("listener.yml", LISTENER)])?,
        Some("refs/heads/other:listener.yml: (3) workflow_run listener"),
        Classification::Refused,
    )?;

    Ok(())
}

fn check_parked(output: &mut impl Write) -> Result<(), Error> {
    let [ci, main] = SPLIT;
    for (name, contents, reference, pr, head, tree) in [
        (
            "stage-a.yml",
            PARKED,
            "refs/heads/measure/282-stage-a",
            308,
            "b2aa6c523d6b237ed6cbcb2b4c90044181519482",
            "7d568f0bfe380cc692cf9531623b172b62ebe65e",
        ),
        (
            "stage-a-miri.yml",
            PARKED_MIRI,
            "refs/heads/measure/282-stage-a-miri",
            311,
            "20540b84758bf550f2563dcee081c67d7f2d5e56",
            "db3188c8cf1764740f8e1b10d1383fc5c3ba3145",
        ),
    ] {
        let mut dest = Destination {
            reference: reference.into(),
            head: head.into(),
            base: "8fdff00d4b964079f8175af836ad687e420cc401".into(),
            tree: tree.into(),
            glm: false,
            pr: Some(pr),
        };
        let parked = [ci, main, (name, contents)];
        check(
            output,
            "parked definition with compliant CI (synthetic inventory)",
            &admitted(&dest, &parked, &[])?,
            None,
            Classification::Parked,
        )?;
        let mixed = PR.replacen("on:\n", "on:\n  push:\n    branches: [main]\n", 1);
        check(
            output,
            "parked tree with mixed-trigger CI",
            &admitted(&dest, &[("ci.yml", &mixed), (name, contents)], &[])?,
            Some("(1) sole pull_request trigger"),
            Classification::Parked,
        )?;
        check(
            output,
            "parked tree without destination facts",
            &inspect(&parked)?,
            Some("parked workflow requires destination evidence"),
            Classification::Refused,
        )?;
        let changed = format!("{contents}\n# changed\n");
        check(
            output,
            "reachable parked variant",
            &admitted(&dest, &[ci, main, (name, &changed)], &[])?,
            Some("changed measurement blob"),
            Classification::Refused,
        )?;
        check(
            output,
            "renamed parked blob",
            &admitted(&dest, &[ci, main, ("copy.yml", contents)], &[])?,
            Some("measurement blob at an unapproved path"),
            Classification::Refused,
        )?;
        let mut wrong_tree = dest.clone();
        wrong_tree.tree = STAND_IN.into();
        check(
            output,
            "parked blob on wrong tree",
            &admitted(&wrong_tree, &parked, &[])?,
            Some("parked workflow destination mismatch"),
            Classification::Refused,
        )?;
        dest.glm = true;
        check(
            output,
            "parked GLM-bearing tree",
            &admitted(&dest, &parked, &[])?,
            Some("measurement route with GLM-bearing provenance"),
            Classification::Refused,
        )?;
    }

    Ok(())
}

fn check_measurement(output: &mut impl Write) -> Result<(), Error> {
    let [pr, main] = SPLIT;
    let mut dest = Destination {
        reference: "refs/heads/m2a-269-cell-trust".into(),
        head: STAND_IN.into(),
        base: STAND_IN.into(),
        tree: STAND_IN.into(),
        glm: false,
        pr: None,
    };
    let measure = [pr, main, ("cell-isolation-measure.yml", MEASURE)];
    check(
        output,
        "exact clean branch measurement",
        &admitted(&dest, &measure, &[])?,
        None,
        Classification::Measurement,
    )?;
    check(
        output,
        "inspect exact branch measurement",
        &inspect(&measure)?,
        None,
        Classification::Measurement,
    )?;
    check(
        output,
        "renamed branch measurement",
        &admitted(&dest, &[pr, main, ("copy.yml", MEASURE)], &[])?,
        Some("measurement blob at an unapproved path"),
        Classification::Refused,
    )?;
    let changed = MEASURE.replacen("github.ref ==", "github.ref !=", 1);
    check(
        output,
        "changed measurement guard",
        &admitted(
            &dest,
            &[pr, main, ("cell-isolation-measure.yml", &changed)],
            &[],
        )?,
        Some("changed measurement blob"),
        Classification::Refused,
    )?;
    dest.glm = true;
    check(
        output,
        "GLM-bearing branch measurement",
        &admitted(&dest, &measure, &[])?,
        Some("measurement route with GLM-bearing provenance"),
        Classification::Refused,
    )?;
    check(
        output,
        "GLM push to measurement ref without workflow",
        &admitted(&dest, &SPLIT, &[])?,
        Some("GLM-bearing push to the measurement ref"),
        Classification::Refused,
    )?;
    Ok(())
}
