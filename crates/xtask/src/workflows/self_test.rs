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
const MIXED: &str = include_str!("../../tests/fixtures/workflows/mixed-ci.yml");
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
        name: "ci-ok must depend only on ci-pr-ok",
        before: "needs: ci-pr-ok",
        after: "needs: [ci-pr-ok, lint]",
        expected: "(1) compatibility terminal dependency differs",
    },
    Case {
        name: "untested dependency",
        before: r#" && "$FUZZ_RESULT" == success"#,
        after: "",
        expected: "(1) terminal leaves a result untested",
    },
    Case {
        name: "two results from one job",
        before: "${{ needs.fuzz.result }}",
        after: "${{ needs.test.result }}",
        expected: "(1) terminal result binding repeats or names an unexpected job",
    },
    Case {
        name: "repeated comparison",
        before: r#""$FUZZ_RESULT" == success"#,
        after: r#""$TEST_RESULT" == success"#,
        expected: "(1) terminal comparison repeats or lacks a result binding",
    },
    Case {
        name: "failure instead of success",
        before: r#""$LINT_RESULT" == success"#,
        after: r#""$LINT_RESULT" == failure"#,
        expected: "(1) terminal requires a conjunction of success comparisons",
    },
    Case {
        name: "comparison masked by a later command",
        before: "== success ]]",
        after: "== success ]]\n          true",
        expected: "(1) terminal requires one final result check",
    },
    Case {
        name: "another form of result check",
        before: r#"[[ "$LINT_RESULT" == success &&"#,
        after: r#"test "$LINT_RESULT" = success && [["#,
        expected: "(1) terminal requires a conjunction of success comparisons",
    },
    Case {
        name: "early successful exit",
        before: "          [[ \"$LINT_RESULT\"",
        after: "          exit 0\n          [[ \"$LINT_RESULT\"",
        expected: "(1) terminal requires one final result check",
    },
    Case {
        name: "result reassigned before comparison",
        before: "          [[ \"$LINT_RESULT\"",
        after: "          LINT_RESULT=success\n          [[ \"$LINT_RESULT\"",
        expected: "(1) terminal requires one final result check",
    },
    Case {
        name: "changed result printf",
        before: "printf 'lint: ",
        after: "exit 0 || printf 'lint: ",
        expected: "(1) terminal result printf is missing or differs",
    },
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
        before: "          [[ \"$EVENT_REPO_ID\" =~ ^[1-9][0-9]*$ && \"$HEAD_REPO_ID\" == \"$EVENT_REPO_ID\" && \"$BASE_REPO_ID\" == \"$EVENT_REPO_ID\" ]]\n",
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
        name: "shallow review history",
        before: "fetch-depth: 0",
        after: "fetch-depth: 1",
        expected: "(6) checkout inputs",
    },
    Case {
        name: "full history outside the review job",
        before: "          persist-credentials: false",
        after: "          persist-credentials: false\n          fetch-depth: 0",
        expected: "(6) checkout inputs",
    },
    Case {
        name: "review of the merge commit",
        before: "github.event.pull_request.head.sha",
        after: "github.sha",
        expected: "unreviewed workflow definition",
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
        after: "ref: ${{ github.ref }}",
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
        after: "- *install-nextest\n      - &install-nextest\n        name: Install cargo-nextest",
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
        "dispatch forwarder",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - run: gh workflow run other.yml\n",
        "(3) dispatch forwarding",
    ),
    (
        "independent PR output reader",
        "on: workflow_dispatch\njobs:\n  a:\n    steps:\n      - run: gh run download 123\n",
        "(4) independent run output",
    ),
    (
        "independent REST output reader",
        "on: workflow_dispatch\njobs:\n  a:\n    steps:\n      - run: gh api repos/example/example/actions/runs\n",
        "(4) independent run output",
    ),
];

pub(super) fn inventory(role: Role, files: &[(&str, &str)]) -> Result<Inventory, Error> {
    Ok(Inventory {
        role,
        reference: String::new(),
        tree: String::new(),
        commit: String::new(),
        local_actions: std::collections::BTreeSet::new(),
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

const ARCHIVE_BASE: &str = "8fdff00d4b964079f8175af836ad687e420cc401";
const ARCHIVE_BASE_TREE: &str = "9e6312afeedaf0f95260a45eded98f178ab15f68";
const STAND_IN_BASE: &str = "2222222222222222222222222222222222222222";

fn admission_inventories(
    destination: &Destination,
    files: &[(&str, &str)],
) -> Result<Vec<Inventory>, Error> {
    let mut candidate = inventory(Role::Candidate, files)?;
    candidate.reference.clone_from(&destination.reference);
    candidate.tree.clone_from(&destination.tree);
    candidate.commit.clone_from(&destination.head);
    let archived_base = [("ci.yml", MIXED)];
    let (base_files, base_tree) = if destination.base == ARCHIVE_BASE {
        (&archived_base[..], ARCHIVE_BASE_TREE)
    } else {
        (&SPLIT[..], "3333333333333333333333333333333333333333")
    };
    let mut base = inventory(Role::Base, base_files)?;
    base.reference = "refs/heads/main".into();
    base.commit.clone_from(&destination.base);
    base.tree = base_tree.into();
    let mut default = base.clone();
    default.role = Role::Default;
    let merge = destination.pr.map(|number| {
        let mut merge = candidate.clone();
        merge.role = Role::Merge;
        merge.reference = format!("refs/pull/{number}/merge");
        merge.commit = "4444444444444444444444444444444444444444".into();
        merge
    });
    let mut sources = vec![candidate, base, default];
    sources.extend(merge);
    Ok(sources)
}

fn admitted(destination: &Destination, files: &[(&str, &str)]) -> Result<Report, Error> {
    Ok(evaluate(
        Some(destination),
        &admission_inventories(destination, files)?,
    ))
}

fn replace(name: &'static str, source: &str, before: &str, after: &str) -> Result<String, Error> {
    let changed = source.replacen(before, after, 1);
    if changed == source {
        return Err(Error::self_test(
            CHECK,
            name,
            vec!["fixture replacement did not change the input".into()],
        ));
    }
    Ok(changed)
}

fn expect(name: &'static str, report: &Report, condition: bool) -> Result<(), Error> {
    if condition {
        Ok(())
    } else {
        Err(Error::self_test(CHECK, name, report.lines()))
    }
}

fn outcome(report: &Report, file: &str, classification: Classification) -> bool {
    let expected = format!("{file}: {}", classification.name());
    report.outcomes.iter().any(|line| line.ends_with(&expected))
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
    let equivalent = replace(
        "equivalent literal PR trigger",
        PR,
        "    types: [opened, edited, synchronize, reopened]\n    branches: [main]",
        "    branches:\n      - main\n    types: [reopened, edited, opened, synchronize]",
    )?;
    check(
        output,
        "equivalent literal PR trigger",
        &inspect(&[("ci.yml", &equivalent), main])?,
        None,
        Classification::Pr,
    )?;
    check_terminals(output)?;
    for case in CASES {
        let changed = replace(case.name, PR, case.before, case.after)?;
        check(
            output,
            case.name,
            &inspect(&[("ci.yml", &changed), main])?,
            Some(case.expected),
            Classification::Refused,
        )?;
    }
    for (name, (file, definition), sibling) in [
        ("unreviewed PR dump-test comment", pr, main),
        ("unreviewed main-push dump-test comment", main, pr),
    ] {
        let changed = replace(
            name,
            definition,
            "# The dumpable attribute after an exec under another uid (an",
            "# The observed dumpable attribute after an exec under another uid (an",
        )?;
        let reason = format!(
            "{file}: unreviewed workflow definition: shell, action, data flow or syntax differs from the approved blob"
        );
        check(
            output,
            name,
            &inspect(&[(file, &changed), sibling])?,
            Some(&reason),
            Classification::Refused,
        )?;
    }
    check_mount_case_pins(output, pr, main)?;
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

fn check_terminals(output: &mut impl Write) -> Result<(), Error> {
    let [pr, _] = SPLIT;
    let missing = "added job missing from needs";
    let mut changed = replace(
        missing,
        MAIN,
        "  ci-main-ok:\n",
        "  extra:\n    runs-on: ubuntu-24.04\n    steps:\n      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1\n        with:\n          persist-credentials: false\n          ref: ${{ github.sha }}\n  ci-main-ok:\n",
    )?;
    check(
        output,
        missing,
        &inspect(&[pr, ("ci-main.yml", &changed)])?,
        Some("(1) terminal needs must cover every candidate job exactly once"),
        Classification::Refused,
    )?;
    let name = "added job with complete terminal coverage";
    for (before, after) in [
        (", fuzz]", ", fuzz, extra]"),
        (
            "          LINT_RESULT:",
            "          ADDED: ${{ needs.extra.result }}\n          LINT_RESULT:",
        ),
        ("== success ]]", "== success && \"$ADDED\" == success ]]"),
    ] {
        changed = replace(name, &changed, before, after)?;
    }
    let root = super::yaml::parse(&changed)
        .map_err(|error| Error::self_test(CHECK, name, vec![error.to_string()]))?;
    let jobs = root
        .get("jobs")
        .and_then(super::yaml::Node::map)
        .ok_or_else(|| Error::self_test(CHECK, name, Vec::new()))?;
    super::policy::check_content(&root, Classification::Main, jobs)
        .map_err(|reason| Error::self_test(CHECK, name, vec![reason.into()]))?;
    writeln!(output, "passed: {name}").map_err(Error::io("report check-workflows self-test"))?;
    check(
        output,
        "complete coverage still needs a reviewed pin",
        &inspect(&[pr, ("ci-main.yml", &changed)])?,
        Some("unreviewed workflow definition"),
        Classification::Refused,
    )
}

/// Where the compatibility job starts in the PR workflow.
pub(super) const COMPATIBILITY: &str = "\n  # Remove this compatibility job";
const STAND_IN: &str = "1111111111111111111111111111111111111111";
pub(super) const LISTING_KIND_CASES: &str = r"
            acceptance::f80_nested_kernel_commands_get_kinds_within_call_bounds
            acceptance::f87_kernel_listing_continues_after_one_lost_kind_request
";

/// Removes the listing-kind cases to recover the socket-wait parent.
pub(super) fn without_listing_kinds(source: &str) -> Result<String, Error> {
    replace(
        "approved base without listing-kind kernel cases",
        source,
        LISTING_KIND_CASES,
        "\n",
    )
}

#[cfg(test)]
pub(super) const SMALL_READ_CASE: &str =
    "\n            acceptance::small_reads_fetch_each_content_octet_once\n";
pub(super) const POLL_SITE: &str = " linux-poll-read";
pub(super) const POLL_NATIVE_TESTS: &str = "\n        linux_poll_read::tests::kernel::a_quiet_udp_socket_times_out\n        linux_poll_read::tests::kernel::a_waiting_datagram_reports_readable_without_consuming_it\n        linux_poll_read::tests::kernel::an_empty_datagram_reports_readable_without_consuming_it\n        linux_poll_read::tests::kernel::a_datagram_arriving_between_empty_receive_and_wait_is_still_read_whole\n        linux_poll_read::tests::kernel::a_pending_udp_error_is_classified_kept_and_survived";
pub(super) const POLL_MIRI_TESTS: &str = "\n              linux_poll_read::tests::a_quiet_descriptor_times_out \\\n              linux_poll_read::tests::stand_in::wrapper_passes_exact_borrowed_descriptor_and_one_ms_timeout \\\n              linux_poll_read::tests::stand_in::readable_and_mixed_pollin_return_readable \\\n              linux_poll_read::tests::stand_in::interrupted_returns_without_retrying \\\n              linux_poll_read::tests::stand_in::error_flags_without_pollin_return_socket_error \\\n              linux_poll_read::tests::stand_in::failed_and_unexpected_results_surface_with_details \\";

pub(super) const MOUNT_POLL_SITE: &str = " linux-poll-mount";
pub(super) const MOUNT_POLL_NATIVE_TESTS: &str = "\n        linux_poll_mount::tests::kernel::closed_stop_reports_hangup\n        linux_poll_mount::tests::kernel::native_wrapper_refuses_out_of_range_intervals\n        linux_poll_mount::tests::kernel::quiet_wait_times_out_with_and_without_network\n        linux_poll_mount::tests::kernel::wakes_for_each_role_and_all_ready";
pub(super) const MOUNT_POLL_MIRI_TESTS: &str = "\n              linux_poll_mount::tests::stand_in::wrapper_passes_matching_descriptors_and_routes_results \\\n              linux_poll_mount::tests::stand_in::invalid_waits_are_refused_before_poll \\\n              linux_poll_mount::tests::stand_in::interruption_uses_errno_once_and_never_retries \\\n              linux_poll_mount::tests::stand_in::only_minus_one_reads_errno \\\n              linux_poll_mount::tests::stand_in::timeout_reports_whether_the_network_descriptor_was_supplied \\\n              linux_poll_mount::tests::stand_in::a_nonzero_excluded_mask_is_refused_through_the_wrapper \\";

pub(super) const MOUNT_POLL_DEVICE_TEST: &str = "\n          run_mount_test poll_mount_wakes_for_real_device_requests \\\n            setpriv --bounding-set=-all,+sys_admin,+dac_override,+setuid,+setgid,+setpcap \\\n            --no-new-privs --inh-caps=-all --ambient-caps=-all --";

pub(super) const ROUTE_CASES: &str = r"
            lab::cold_and_repeat_listing_count_calls_through_both_programs
            lab_shutdown::kept_routes_outside_unmount_succeeds_and_signal_fails
            withdrawal::kept_routes_serve_the_request_after_a_withdrawn_device_read";
pub(super) const ROUTE_BUILD: &str = r#"          routes_program=$(cargo build --offline -j 3 -p ironafs-rx-lab --bin ironafs-rx-mount-routes --target "$TARGET" --locked --message-format json \
            | python3 -c 'import json, sys
          for line in sys.stdin:
              item = json.loads(line)
              if item.get("reason") == "compiler-artifact" and item.get("target", {}).get("name") == "ironafs-rx-mount-routes" and item.get("executable"):
                  print(item["executable"])')
          test -x "$routes_program"
"#;
pub(super) const ROUTE_INSTALL: &str = r#"            install -m 0755 "$routes_program" "$fixture/ironafs-rx-mount-routes"
"#;

pub(super) const COMBINED_CASE: &str = "
            lab_shutdown::combined_outside_unmount_succeeds_and_signal_fails";
pub(super) const COMBINED_BUILD: &str = r#"          combined_program=$(cargo build --offline -j 3 -p ironafs-rx-lab --bin ironafs-rx-mount-combined --target "$TARGET" --locked --message-format json \
            | python3 -c 'import json, sys
          for line in sys.stdin:
              item = json.loads(line)
              if item.get("reason") == "compiler-artifact" and item.get("target", {}).get("name") == "ironafs-rx-mount-combined" and item.get("executable"):
                  print(item["executable"])')
          test -x "$combined_program"
"#;
pub(super) const COMBINED_INSTALL: &str = r#"            install -m 0755 "$combined_program" "$fixture/ironafs-rx-mount-combined"
"#;

fn check_mount_case_pins(
    output: &mut impl Write,
    pr: (&str, &str),
    main: (&str, &str),
) -> Result<(), Error> {
    for ((file, definition), sibling) in [(pr, main), (main, pr)] {
        for (name, prior) in [
            (
                "combined case and executable",
                without_combined_case(definition)?,
            ),
            (
                "kept-route cases and executable",
                without_route_cases(definition)?,
            ),
        ] {
            check(
                output,
                name,
                &inspect(&[(file, &prior), sibling])?,
                Some("unreviewed workflow definition"),
                Classification::Refused,
            )?;
        }
    }
    Ok(())
}

/// Recovers the workflow before the combined case.
pub(super) fn without_combined_case(source: &str) -> Result<String, Error> {
    let source = replace("combined shutdown case", source, COMBINED_CASE, "")?;
    let source = replace("combined executable build", &source, COMBINED_BUILD, "")?;
    replace("combined fixture executable", &source, COMBINED_INSTALL, "")
}

/// Recovers the previously pinned workflows before the kept-route cases.
pub(super) fn without_route_cases(source: &str) -> Result<String, Error> {
    let source = replace(
        "kept-route cases",
        &without_combined_case(source)?,
        ROUTE_CASES,
        "",
    )?;
    let source = replace("kept-route build", &source, ROUTE_BUILD, "")?;
    replace("kept-route fixture executable", &source, ROUTE_INSTALL, "")
}

pub(super) const START_FAILURE_CASES: &str = "
            lab_shutdown::mount_lab_descriptor_limits_refuse_start_before_service
            lab_shutdown::mount_lab_root_refusal_after_location_fails_and_detaches";

/// Recovers the workflow before the startup failure cases.
pub(super) fn without_start_failure_cases(source: &str) -> Result<String, Error> {
    replace(
        "lab mount startup failure cases",
        &without_route_cases(source)?,
        START_FAILURE_CASES,
        "",
    )
}

pub(super) const MISSING_MOUNT_CASES: &str = "
            withdrawal::withdrawn_ready_request_returns_driver_to_idle_before_next_request
            idle::mount_lab_quiet_minute_stays_within_idle_budget
            lab_shutdown::mount_lab_watcher_failure_serves_nothing
            lab_shutdown::mount_lab_clean_unmount_reaps_child_and_detaches";

pub(super) const QUIET_MINUTE_LOOP: &str = r#"          for case in "${cases[@]}"; do
            if [ "$case" = idle::mount_lab_quiet_minute_stays_within_idle_budget ] &&
              { [ "$TARGET" != x86_64-unknown-linux-gnu ] || [ "${{ matrix.runner }}" != ubuntu-24.04 ]; }; then
              continue
            fi
            run_lab_mount_test "$case"
          done"#;

/// Recovers the workflow before the remaining mount measurements.
pub(super) fn without_missing_mount_cases(source: &str) -> Result<String, Error> {
    let source = replace(
        "remaining mount cases",
        &without_start_failure_cases(source)?,
        MISSING_MOUNT_CASES,
        "",
    )?;
    replace(
        "quiet minute lane",
        &source,
        QUIET_MINUTE_LOOP,
        r#"          for case in "${cases[@]}"; do run_lab_mount_test "$case"; done"#,
    )
}

pub(super) const LAB_SHUTDOWN_CASES: &str = "
            lab_shutdown::mount_lab_sigterm_is_a_failed_run_and_detaches
            lab_shutdown::mount_lab_rejected_device_write_fails_after_outside_unmount
            lab_shutdown::mount_lab_mark_ends_idle_child_and_detaches
            lab_shutdown::mount_lab_mark_ends_child_after_idle_answer_and_detaches
            lab_shutdown::mount_lab_parent_death_ends_idle_child_and_releases_namespace
            lab_shutdown::mount_lab_parent_death_ends_child_after_idle_answer_and_releases_namespace";

/// Recovers the workflow before the namespace scan needed extra permission.
pub(super) fn without_namespace_scan(source: &str) -> Result<String, Error> {
    let source = replace(
        "namespace scan capability selection",
        source,
        r#" namespace_cap=
            case "$1" in
              cutoff::parent_death_*|lab::killed_socket_parent_*|lab_shutdown::mount_lab_parent_death_*)
                # Reading an unprivileged child's mount namespace link requires this capability.
                namespace_cap=,+sys_ptrace ;;
            esac"#,
        "",
    )?;
    replace(
        "namespace scan capability argument",
        &source,
        r#""$namespace_cap""#,
        "",
    )
}

/// Recovers the workflow before the Lab shutdown cases and namespace scan.
pub(super) fn without_lab_shutdown(source: &str) -> Result<String, Error> {
    replace(
        "lab mount shutdown cases",
        &without_namespace_scan(&without_missing_mount_cases(source)?)?,
        LAB_SHUTDOWN_CASES,
        "",
    )
}

pub(super) const IDLE_CALLBACK_CASE: &str =
    "\n            lab::mount_lab_answers_a_fileserver_call_while_idle\n";

/// Restores the idle callback test name used by the prior workflow.
pub(super) fn without_idle_callback_rename(source: &str) -> Result<String, Error> {
    replace(
        "lab mount idle callback test name",
        source,
        IDLE_CALLBACK_CASE,
        "\n            lab::mount_lab_lists_stats_reads_without_answering_an_idle_call\n",
    )
}

pub(super) const O_NONBLOCK_ABI_STEP: &str = "\n      - name: Prove the lab mount's O_NONBLOCK matches the target's fcntl header\n        env:\n          CC: ${{ matrix.cc || 'cc' }}\n        run: |\n          test=mount::linux::tests::o_nonblock_matches_target_fcntl_header\n          status=0\n          cargo nextest run -p ironafs-rx-lab --lib --target \"$TARGET\" --profile ci --retries 0 --no-tests fail --locked -E \"test(=$test)\" > o-nonblock-abi.log 2>&1 || status=$?\n          cat o-nonblock-abi.log\n          test \"$status\" -eq 0\n          grep -Eq \"PASS .* ironafs-rx-lab $test\\$\" o-nonblock-abi.log";

/// Removes the lab-mount `O_NONBLOCK` header-proof step to recover its parent.
pub(super) fn without_o_nonblock_abi(source: &str) -> Result<String, Error> {
    replace(
        "lab mount O_NONBLOCK header proof step",
        source,
        O_NONBLOCK_ABI_STEP,
        "",
    )
}

/// Removes the mount poll test and ABI entries to recover its parent.
pub(super) fn without_poll_mount(source: &str) -> Result<String, Error> {
    let source = replace("mount poll device test", source, MOUNT_POLL_DEVICE_TEST, "")?;
    without_poll_entries(
        &source,
        MOUNT_POLL_SITE,
        MOUNT_POLL_NATIVE_TESTS,
        MOUNT_POLL_MIRI_TESTS,
    )
}

/// Removes the socket poll test and ABI entries to recover its parent.
pub(super) fn without_poll_read(source: &str) -> Result<String, Error> {
    without_poll_entries(source, POLL_SITE, POLL_NATIVE_TESTS, POLL_MIRI_TESTS)
}

fn without_poll_entries(
    source: &str,
    site: &str,
    native: &str,
    miri: &str,
) -> Result<String, Error> {
    let first_site = replace("first Linux poll ABI site", source, site, "")?;
    let sites = replace("second Linux poll ABI site", &first_site, site, "")?;
    let first_native = replace("first Linux poll native test list", &sites, native, "")?;
    let native = replace(
        "second Linux poll native test list",
        &first_native,
        native,
        "",
    )?;
    replace("Linux poll Miri test list", &native, miri, "")
}

/// Recovers the pinned workflow preceding the later test list changes.
pub(super) fn approved_base(source: &str) -> Result<String, Error> {
    let parent = without_idle_callback_rename(&without_lab_shutdown(source)?)?;
    without_poll_read(&without_listing_kinds(&without_poll_mount(
        &without_o_nonblock_abi(&parent)?,
    )?)?)
}

/// Approved base workflows pass in base and default inventories and are refused as candidates.
fn check_approved_bases(output: &mut impl Write, dest: &Destination) -> Result<(), Error> {
    let [pr, main] = SPLIT;
    let base = approved_base(PR)?;
    let base_main = approved_base(MAIN)?;
    let base_main = ("ci-main.yml", base_main.as_str());
    let (base_without_ci_ok, _) = base
        .split_once(COMPATIBILITY)
        .ok_or_else(|| Error::self_test(CHECK, "approved PR base without ci-ok", Vec::new()))?;
    for (contents, name, reason, class, refusal) in [
        (
            base.as_str(),
            "pinned PR base in the baseline inventories",
            None,
            Classification::Pr,
            "approved PR base as a candidate",
        ),
        (
            base_without_ci_ok,
            "modified PR base in the baseline inventories",
            Some("base refs/heads/main:ci.yml: unreviewed workflow definition"),
            Classification::Refused,
            "modified PR base as a candidate",
        ),
    ] {
        let mut sources = admission_inventories(dest, &SPLIT)?;
        for source in &mut sources {
            if matches!(source.role, Role::Base | Role::Default) {
                source.files = inventory(source.role, &[("ci.yml", contents), base_main])?.files;
            }
        }
        check(output, name, &evaluate(Some(dest), &sources), reason, class)?;
        check(
            output,
            refusal,
            &inspect(&[("ci.yml", contents), main])?,
            Some("ci.yml: unreviewed workflow definition"),
            Classification::Refused,
        )?;
    }
    check(
        output,
        "approved main-push base as a candidate",
        &inspect(&[pr, base_main])?,
        Some("ci-main.yml: unreviewed workflow definition"),
        Classification::Refused,
    )?;
    Ok(())
}

fn check_admission(output: &mut impl Write) -> Result<(), Error> {
    let [pr, main] = SPLIT;
    let dest = Destination {
        reference: "refs/heads/candidate".into(),
        head: STAND_IN.into(),
        base: STAND_IN_BASE.into(),
        tree: STAND_IN.into(),
        glm: true,
        pr: Some(1),
    };
    check(
        output,
        "admitted PR candidate",
        &admitted(&dest, &SPLIT)?,
        None,
        Classification::Pr,
    )?;
    let wrong_main = replace(
        "main checkout ref",
        MAIN,
        "ref: ${{ github.sha }}",
        "ref: ${{ github.ref }}",
    )?;
    check(
        output,
        "main push checkout must be the landed SHA",
        &inspect(&[pr, ("ci-main.yml", &wrong_main)])?,
        Some("(6) checkout inputs"),
        Classification::Refused,
    )?;
    check_cross_ref(output, &dest)?;
    check_approved_bases(output, &dest)?;
    let (before, rest) = PR
        .split_once("      - name: Require the consistency pass")
        .ok_or_else(|| Error::self_test(CHECK, "review step", Vec::new()))?;
    let (_, after) = rest
        .split_once("\n  fuzz:")
        .ok_or_else(|| Error::self_test(CHECK, "review step boundary", Vec::new()))?;
    let without_review =
        format!("{before}\n  fuzz:{after}").replace("          fetch-depth: 0\n", "");
    check(
        output,
        "candidate without the review job",
        &inspect(&[("ci.yml", &without_review), main])?,
        Some("unreviewed workflow definition"),
        Classification::Refused,
    )?;
    // Validate the second exact PR pin by removing just the compatibility job.
    let (production, _) = PR
        .split_once(COMPATIBILITY)
        .ok_or_else(|| Error::self_test(CHECK, "PR without compatibility job", Vec::new()))?;
    check(
        output,
        "PR without compatibility job",
        &inspect(&[("ci.yml", production), main])?,
        None,
        Classification::Pr,
    )?;
    Ok(())
}

fn check_cross_ref(output: &mut impl Write, dest: &Destination) -> Result<(), Error> {
    for (role, name, diagnostic) in [
        (
            Role::Default,
            "default-branch output listener",
            "default refs/heads/main:listener.yml: (3) workflow_run listener",
        ),
        (
            Role::Base,
            "base-branch output listener",
            "base refs/heads/main:listener.yml: (3) workflow_run listener",
        ),
        (
            Role::Merge,
            "prospective merge output listener",
            "prospective merge refs/pull/1/merge:listener.yml: (3) workflow_run listener",
        ),
        (
            Role::Other,
            "route crossing refs",
            "other refs/heads/other:listener.yml: (3) workflow_run listener",
        ),
    ] {
        let mut sources = admission_inventories(dest, &SPLIT)?;
        let listener = Workflow::new("listener.yml".into(), LISTENER.into())?;
        if role == Role::Other {
            sources.push(Inventory {
                role,
                reference: "refs/heads/other".into(),
                commit: "5555555555555555555555555555555555555555".into(),
                tree: "6666666666666666666666666666666666666666".into(),
                files: vec![listener],
                local_actions: std::collections::BTreeSet::new(),
            });
        } else {
            let source = sources
                .iter_mut()
                .find(|source| source.role == role)
                .ok_or_else(|| Error::self_test(CHECK, name, Vec::new()))?;
            source.files.push(listener);
            source.tree = "7777777777777777777777777777777777777777".into();
            if role == Role::Default {
                source.commit = "8888888888888888888888888888888888888888".into();
            } else if role == Role::Base {
                // Keep the base identity bound, and give the clean default its own identity.
                let default = sources
                    .iter_mut()
                    .find(|source| source.role == Role::Default)
                    .ok_or_else(|| Error::self_test(CHECK, name, Vec::new()))?;
                default.commit = "8888888888888888888888888888888888888888".into();
            }
        }
        check(
            output,
            name,
            &evaluate(Some(dest), &sources),
            Some(diagnostic),
            Classification::Refused,
        )?;
    }
    Ok(())
}

fn check_parked(output: &mut impl Write) -> Result<(), Error> {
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
        let dest = Destination {
            reference: reference.into(),
            head: head.into(),
            base: ARCHIVE_BASE.into(),
            tree: tree.into(),
            glm: false,
            pr: Some(pr),
        };
        check_parked_case(output, &dest, name, contents)?;
    }
    Ok(())
}

fn check_parked_case(
    output: &mut impl Write,
    dest: &Destination,
    file: &str,
    contents: &str,
) -> Result<(), Error> {
    let [ci, main] = SPLIT;
    let archive = [("ci.yml", MIXED), (file, contents)];
    let report = admitted(dest, &archive)?;
    check(
        output,
        "parked tree with mixed-trigger CI",
        &report,
        Some("(1) sole pull_request trigger"),
        Classification::Parked,
    )?;
    expect(
        "archive refuses PR classification",
        &report,
        report.classes.contains(&Classification::Refused)
            && !report.classes.contains(&Classification::Pr)
            && outcome(&report, file, Classification::Parked),
    )?;
    let report = inspect(&[ci, main, (file, contents)])?;
    check(
        output,
        "inspect parked definition without destination",
        &report,
        None,
        Classification::RecognizedParked,
    )?;
    expect(
        "parked inspection has no admission classification",
        &report,
        outcome(&report, file, Classification::RecognizedParked)
            && !report.classes.contains(&Classification::Parked),
    )?;
    let changed = replace(
        "reachable parked variant",
        contents,
        "types: [reopened]",
        "types: [opened, reopened]",
    )?;
    check(
        output,
        "reachable parked variant",
        &admitted(dest, &[("ci.yml", MIXED), (file, &changed)])?,
        Some("changed measurement blob"),
        Classification::Refused,
    )?;
    check(
        output,
        "renamed parked blob",
        &admitted(dest, &[("ci.yml", MIXED), ("copy.yml", contents)])?,
        Some("measurement blob at an unapproved path"),
        Classification::Refused,
    )?;
    for (name, changed) in [
        (
            "parked blob on wrong tree",
            Destination {
                tree: STAND_IN.into(),
                ..dest.clone()
            },
        ),
        (
            "parked blob on wrong ref",
            Destination {
                reference: "refs/heads/other".into(),
                ..dest.clone()
            },
        ),
        (
            "parked blob without PR",
            Destination {
                pr: None,
                ..dest.clone()
            },
        ),
        (
            "parked blob on wrong PR",
            Destination {
                pr: Some(1),
                ..dest.clone()
            },
        ),
    ] {
        check(
            output,
            name,
            &admitted(&changed, &archive)?,
            Some("parked workflow destination mismatch"),
            Classification::Refused,
        )?;
    }
    check_parked_cross_ref(output, dest, file, contents)
}

fn check_parked_cross_ref(
    output: &mut impl Write,
    dest: &Destination,
    file: &str,
    contents: &str,
) -> Result<(), Error> {
    let glm = Destination {
        reference: "refs/heads/candidate".into(),
        glm: true,
        pr: Some(1),
        ..dest.clone()
    };
    let archive = [("ci.yml", MIXED), (file, contents)];
    let glm_on_parked = Destination {
        glm: true,
        ..dest.clone()
    };
    let report = admitted(&glm_on_parked, &archive)?;
    check(
        output,
        "parked GLM-bearing tree",
        &report,
        Some("measurement route with GLM-bearing provenance"),
        Classification::Refused,
    )?;
    expect(
        "parked GLM-bearing tree has no parked classification",
        &report,
        !report.classes.contains(&Classification::Parked),
    )?;
    check(
        output,
        "parked blob on GLM PR candidate",
        &admitted(&glm, &archive)?,
        Some("measurement route with GLM-bearing provenance"),
        Classification::Refused,
    )?;
    let stand_in = Destination {
        head: STAND_IN.into(),
        base: STAND_IN_BASE.into(),
        tree: STAND_IN.into(),
        ..glm
    };
    let mut sources = admission_inventories(&stand_in, &SPLIT)?;
    let mut listener = inventory(Role::Other, &archive)?;
    listener.reference.clone_from(&dest.reference);
    listener.commit.clone_from(&dest.head);
    listener.tree.clone_from(&dest.tree);
    sources.push(listener);
    check(
        output,
        "GLM PR inventory reaching a parked definition",
        &evaluate(Some(&stand_in), &sources),
        Some("measurement route with GLM-bearing provenance"),
        Classification::Refused,
    )?;
    let changed = replace(
        "PR-run listener at parked path",
        contents,
        "  pull_request:\n    branches: [main]\n    types: [reopened]",
        "  workflow_run:\n    workflows: [CI]\n    types: [completed]",
    )?;
    let mut listener = inventory(Role::Other, &[("ci.yml", MIXED), (file, &changed)])?;
    listener.reference.clone_from(&dest.reference);
    listener.commit = "5555555555555555555555555555555555555555".into();
    listener.tree = "6666666666666666666666666666666666666666".into();
    sources.pop();
    sources.push(listener);
    check(
        output,
        "parked path cannot listen for GLM PR output",
        &evaluate(Some(&stand_in), &sources),
        Some("changed measurement blob"),
        Classification::Refused,
    )
}

fn check_measurement(output: &mut impl Write) -> Result<(), Error> {
    let [pr, main] = SPLIT;
    let dest = Destination {
        reference: super::policy::MEASUREMENT_REF.into(),
        head: "572907fed7de1c62a929b0ee7d072619eb71a97a".into(),
        base: STAND_IN_BASE.into(),
        tree: "fa0ab284d4a6d3381a09863c842a43a053c02016".into(),
        glm: false,
        pr: None,
    };
    let measurement = ("cell-isolation-measure.yml", MEASURE);
    let archive = [("ci.yml", MIXED), measurement];
    let report = admitted(&dest, &archive)?;
    check(
        output,
        "exact clean archived branch measurement",
        &report,
        None,
        Classification::Measurement,
    )?;
    expect(
        "archived mixed CI has no push route",
        &report,
        report
            .outcomes
            .iter()
            .any(|line| line.ends_with("ci.yml: mixed CI, no route from this destination"))
            && outcome(&report, measurement.0, Classification::Measurement),
    )?;
    check_measurement_prior(output, &dest, &archive)?;
    let measure = [pr, main, measurement];
    let report = inspect(&measure)?;
    check(
        output,
        "inspect exact branch measurement",
        &report,
        None,
        Classification::RecognizedMeasurement,
    )?;
    expect(
        "branch inspection has no admission classification",
        &report,
        outcome(
            &report,
            measurement.0,
            Classification::RecognizedMeasurement,
        ) && !report.classes.contains(&Classification::Measurement),
    )?;
    check(
        output,
        "inspect archived mixed CI",
        &inspect(&archive)?,
        Some("(1) sole pull_request trigger"),
        Classification::RecognizedMeasurement,
    )?;
    check(
        output,
        "renamed branch measurement",
        &admitted(&dest, &[pr, main, ("copy.yml", MEASURE)])?,
        Some("measurement blob at an unapproved path"),
        Classification::Refused,
    )?;
    let changed = replace(
        "changed measurement guard",
        MEASURE,
        "github.ref ==",
        "github.ref !=",
    )?;
    check(
        output,
        "changed measurement guard",
        &admitted(&dest, &[pr, main, (measurement.0, &changed)])?,
        Some("changed measurement blob"),
        Classification::Refused,
    )?;
    check_measurement_destinations(output, &dest, &measure)?;
    check_measurement_archive_negatives(output, &dest, &archive)?;
    Ok(())
}

fn check_measurement_prior(
    output: &mut impl Write,
    dest: &Destination,
    archive: &[(&str, &str); 2],
) -> Result<(), Error> {
    let mut sources = admission_inventories(dest, archive)?;
    let mut prior = inventory(Role::Prior, archive)?;
    prior.reference.clone_from(&dest.reference);
    prior.commit = STAND_IN.into();
    prior.tree.clone_from(&dest.tree);
    sources.push(prior.clone());

    let accepted = |report: &Report, role: &str| {
        let location = format!("{role} {}", super::policy::MEASUREMENT_REF);
        report.outcomes.contains(&format!(
            "{location}:ci.yml: mixed CI, no route from this destination"
        )) && report.outcomes.contains(&format!(
            "{location}:cell-isolation-measure.yml: {}",
            Classification::Measurement.name()
        ))
    };
    let name = "archived branch measurement at the prior tip";
    let report = evaluate(Some(dest), &sources);
    check(output, name, &report, None, Classification::Measurement)?;
    expect(
        name,
        &report,
        accepted(&report, "prior") && accepted(&report, "candidate"),
    )?;

    for (name, changed, location) in [
        (
            "prior measurement on another ref",
            Inventory {
                reference: "refs/heads/other".into(),
                ..prior.clone()
            },
            "prior refs/heads/other".to_owned(),
        ),
        (
            "measurement under the other role",
            Inventory {
                role: Role::Other,
                ..prior
            },
            format!("other {}", super::policy::MEASUREMENT_REF),
        ),
    ] {
        sources.pop();
        sources.push(changed);
        let report = evaluate(Some(dest), &sources);
        let mixed = format!("{location}:ci.yml: (1) sole pull_request trigger required");
        let measurement = format!(
            "{location}:cell-isolation-measure.yml: branch measurement destination mismatch"
        );
        check(output, name, &report, Some(&mixed), Classification::Refused)?;
        expect(
            name,
            &report,
            report.violations == [mixed, measurement]
                && !report
                    .outcomes
                    .iter()
                    .any(|line| line.starts_with("prior ") || line.starts_with("other "))
                && accepted(&report, "candidate"),
        )?;
    }
    Ok(())
}

fn check_measurement_destinations(
    output: &mut impl Write,
    dest: &Destination,
    measure: &[(&str, &str)],
) -> Result<(), Error> {
    for (name, changed, reason) in [
        (
            "branch measurement on clean main",
            Destination {
                reference: "refs/heads/main".into(),
                ..dest.clone()
            },
            "branch measurement destination mismatch",
        ),
        (
            "branch measurement with a PR",
            Destination {
                pr: Some(1),
                ..dest.clone()
            },
            "branch measurement destination mismatch",
        ),
        (
            "branch measurement on GLM PR",
            Destination {
                reference: "refs/heads/candidate".into(),
                pr: Some(1),
                glm: true,
                ..dest.clone()
            },
            "measurement route with GLM-bearing provenance",
        ),
        (
            "GLM-bearing branch measurement",
            Destination {
                glm: true,
                ..dest.clone()
            },
            "measurement route with GLM-bearing provenance",
        ),
    ] {
        check(
            output,
            name,
            &admitted(&changed, measure)?,
            Some(reason),
            Classification::Refused,
        )?;
    }
    check(
        output,
        "GLM push to measurement ref without workflow",
        &admitted(
            &Destination {
                glm: true,
                ..dest.clone()
            },
            &SPLIT,
        )?,
        Some("GLM-bearing push to the measurement ref"),
        Classification::Refused,
    )
}

fn check_measurement_archive_negatives(
    output: &mut impl Write,
    dest: &Destination,
    archive: &[(&str, &str); 2],
) -> Result<(), Error> {
    let [mixed, measurement] = *archive;
    let changed_ci = replace("modified mixed CI", MIXED, "name: CI", "name: Changed CI")?;
    for (name, changed, files) in [
        (
            "archived pair on another branch",
            Destination {
                reference: "refs/heads/other".into(),
                ..dest.clone()
            },
            archive.as_slice(),
        ),
        (
            "archived pair with a PR",
            Destination {
                pr: Some(1),
                ..dest.clone()
            },
            archive.as_slice(),
        ),
        (
            "archived pair with GLM provenance",
            Destination {
                glm: true,
                ..dest.clone()
            },
            archive.as_slice(),
        ),
        (
            "archived pair with a third workflow",
            dest.clone(),
            &[mixed, measurement, SPLIT[1]],
        ),
        (
            "archived pair with modified CI",
            dest.clone(),
            &[("ci.yml", &changed_ci), measurement],
        ),
    ] {
        let report = admitted(&changed, files)?;
        check(
            output,
            name,
            &report,
            Some("(1) sole pull_request trigger"),
            Classification::Refused,
        )?;
        expect(
            name,
            &report,
            !report
                .outcomes
                .iter()
                .any(|line| line.contains("mixed CI, no route from this destination")),
        )?;
    }
    Ok(())
}
