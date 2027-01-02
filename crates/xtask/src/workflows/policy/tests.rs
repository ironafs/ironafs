// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Direct checks of workflow policy and reviewed blob matching.

use super::{
    Classification, MAIN_BASE_BLOBS, MAIN_BLOB, Node, PR_BASE_BLOBS, PR_BLOBS, Role, check_content,
    check_data, reviewed_blob, yaml,
};

const PR: &str = include_str!("../../../../../.github/workflows/ci.yml");
const MAIN: &str = include_str!("../../../../../.github/workflows/ci-main.yml");

pub(in crate::workflows) fn base_pins() -> (&'static str, &'static str) {
    (PR_BASE_BLOBS[0], MAIN_BASE_BLOBS[0])
}

#[test]
fn reviewed_blob_accepts_base_only_pr_blobs_only_in_baseline_roles() {
    for &oid in PR_BASE_BLOBS {
        assert!(!PR_BLOBS.contains(&oid));
        for (role, reviewed) in [
            (Role::Prior, true),
            (Role::Base, true),
            (Role::Default, true),
            (Role::Candidate, false),
            (Role::Merge, false),
            (Role::Other, false),
        ] {
            assert_eq!(
                reviewed_blob(Classification::Pr, role, oid),
                reviewed,
                "{}",
                role.name()
            );
            assert!(!reviewed_blob(Classification::Main, role, oid));
        }
    }
}

#[test]
fn reviewed_blob_accepts_base_only_main_blobs_only_in_baseline_roles() {
    for &oid in MAIN_BASE_BLOBS {
        assert_ne!(oid, MAIN_BLOB);
        for (role, reviewed) in [
            (Role::Prior, true),
            (Role::Base, true),
            (Role::Default, true),
            (Role::Candidate, false),
            (Role::Merge, false),
            (Role::Other, false),
        ] {
            assert_eq!(
                reviewed_blob(Classification::Main, role, oid),
                reviewed,
                "{}",
                role.name()
            );
            assert!(!reviewed_blob(Classification::Pr, role, oid));
        }
    }
}

#[test]
fn reviewed_blob_refuses_an_unapproved_pr_blob_as_prior() {
    let oid = "ffffffffffffffffffffffffffffffffffffffff";
    assert!(!PR_BLOBS.contains(&oid));
    assert!(!PR_BASE_BLOBS.contains(&oid));
    assert!(!reviewed_blob(Classification::Pr, Role::Prior, oid));
}

#[test]
fn unmerged_workflows_are_refused_in_every_role() {
    use crate::workflows::{
        Workflow,
        self_test::{without_missing_mount_cases, without_namespace_scan},
    };

    let pr_before_scan = Workflow::new(
        "ci.yml".into(),
        without_namespace_scan(&without_missing_mount_cases(PR).unwrap()).unwrap(),
    )
    .unwrap();
    let main_before_scan = Workflow::new(
        "ci-main.yml".into(),
        without_namespace_scan(&without_missing_mount_cases(MAIN).unwrap()).unwrap(),
    )
    .unwrap();
    for (class, oid) in [
        (
            Classification::Pr,
            "126d6a818884ec5c72a68dca80a34b09cebda31a",
        ),
        (
            Classification::Main,
            "c808c49c33e706d01e75c99f19d6ed8cd6378a92",
        ),
        (Classification::Pr, pr_before_scan.oid.as_str()),
        (Classification::Main, main_before_scan.oid.as_str()),
        // Intermediate PR and main-push workflows.
        (
            Classification::Pr,
            "a95d534522c62fc235537fc3bec36551a3398be1",
        ),
        (
            Classification::Main,
            "9a63860e4ce75d5e0ae6446b6977555b1e458fdd",
        ),
        // Merged and intermediate PR workflows with ci-ok removed.
        (
            Classification::Pr,
            "0ea1ffbe9c254a66576f84dbc7942866e4085487",
        ),
        (
            Classification::Pr,
            "82e6b0916367253e56811eea38a5b265490fdb01",
        ),
        (
            Classification::Pr,
            "83fa7cd2cc07987c839b138b3628c25590fc8ce0",
        ),
    ] {
        for role in [
            Role::Base,
            Role::Default,
            Role::Prior,
            Role::Candidate,
            Role::Merge,
            Role::Other,
        ] {
            assert!(!reviewed_blob(class, role, oid), "{oid} as {}", role.name());
        }
    }
}

#[test]
fn merge_parents_are_reviewed_only_in_their_baseline_roles() {
    use crate::workflows::{Workflow, self_test};

    for (name, class, source, main_oid, prior_oid) in [
        (
            "ci.yml",
            Classification::Pr,
            PR,
            "6d1234b917c7596f79a857f55144335ae1c0048c",
            "98b9b82fec42eeb181a74c6ab2ad644c57b8a375",
        ),
        (
            "ci-main.yml",
            Classification::Main,
            MAIN,
            "f17aa75d018b5ac1186470f8aa3e6215f44a7a22",
            "d59c9fcd8b514bbac3cba6318884ffa496edc15b",
        ),
    ] {
        let combined_parent = self_test::without_combined_case(source).unwrap();
        let routes_parent = self_test::without_route_cases(source).unwrap();
        let start_failure_parent = self_test::without_start_failure_cases(source).unwrap();
        let missing_parent = self_test::without_missing_mount_cases(source).unwrap();
        let lab_shutdown_parent = self_test::without_lab_shutdown(source).unwrap();
        let idle_callback_parent =
            self_test::without_idle_callback_rename(&lab_shutdown_parent).unwrap();
        let o_nonblock_parent = self_test::without_o_nonblock_abi(&idle_callback_parent).unwrap();
        let mount_parent = self_test::without_poll_mount(&o_nonblock_parent).unwrap();
        for (label, parent) in [
            ("combined case", &combined_parent),
            ("kept-route cases", &routes_parent),
            ("startup failure cases", &start_failure_parent),
            ("remaining mount cases", &missing_parent),
            ("lab shutdown", &lab_shutdown_parent),
            ("idle_callback", &idle_callback_parent),
            ("o_nonblock_abi", &o_nonblock_parent),
            ("poll_mount", &mount_parent),
        ] {
            let parent_oid = Workflow::new(name.into(), parent.clone()).unwrap().oid;
            assert!(
                reviewed_blob(class, Role::Base, &parent_oid),
                "{name}: {label} parent must be accepted in Base"
            );
            assert!(
                !reviewed_blob(class, Role::Candidate, &parent_oid),
                "{name}: {label} parent must be refused in Candidate"
            );
        }
        let main = self_test::without_listing_kinds(&mount_parent).unwrap();
        let prior = self_test::without_poll_read(&mount_parent).unwrap();
        assert_eq!(Workflow::new(name.into(), main).unwrap().oid, main_oid);
        assert_eq!(Workflow::new(name.into(), prior).unwrap().oid, prior_oid);
        for (role, base, previous) in [
            (Role::Base, true, false),
            (Role::Default, true, false),
            (Role::Prior, true, true),
            (Role::Candidate, false, false),
            (Role::Merge, false, false),
            (Role::Other, false, false),
        ] {
            assert_eq!(
                reviewed_blob(class, role, main_oid),
                base,
                "{name}: {} main",
                role.name()
            );
            assert_eq!(
                reviewed_blob(class, role, prior_oid),
                previous,
                "{name}: {} prior",
                role.name()
            );
        }
    }
}

#[test]
fn main_events_refuse_extra_push_filters_or_branches() {
    for options in [
        "branches: [main]\n    paths: [src]",
        "branches: [main, other]",
        "branches: [main]\n  issues: {}",
    ] {
        let changed = MAIN.replace("branches: [main]", options);
        let root = yaml::parse(&changed).unwrap();
        assert_eq!(
            super::check_main_events(&super::events(&root).unwrap()),
            Err("(2) alternate push or main-push trigger"),
            "{options}"
        );
    }
}

#[test]
fn pinned_blobs_match_current_workflows() {
    use crate::workflows::{Workflow, self_test::COMPATIBILITY};

    let pr_oid = Workflow::new("ci.yml".into(), PR.into()).unwrap().oid;
    let (pr_no_compat, _) = PR.split_once(COMPATIBILITY).unwrap();
    let pr_no_compat_oid = Workflow::new("ci.yml".into(), pr_no_compat.into())
        .unwrap()
        .oid;
    let main_oid = Workflow::new("ci-main.yml".into(), MAIN.into())
        .unwrap()
        .oid;
    assert_eq!(
        (
            pr_oid.as_str(),
            pr_no_compat_oid.as_str(),
            main_oid.as_str()
        ),
        (PR_BLOBS[0], PR_BLOBS[1], MAIN_BLOB)
    );
}

#[test]
fn classify_refuses_changed_mount_test_steps() {
    use crate::workflows::{
        Workflow,
        self_test::{
            IDLE_CALLBACK_CASE, LAB_SHUTDOWN_CASES, LISTING_KIND_CASES, MOUNT_POLL_DEVICE_TEST,
            MOUNT_POLL_MIRI_TESTS, MOUNT_POLL_NATIVE_TESTS, MOUNT_POLL_SITE, O_NONBLOCK_ABI_STEP,
            POLL_MIRI_TESTS, POLL_NATIVE_TESTS, POLL_SITE, SMALL_READ_CASE, START_FAILURE_CASES,
            inventory,
        },
    };

    let inventory = inventory(Role::Candidate, &[]).unwrap();
    let sources = std::slice::from_ref(&inventory);
    for (name, source, class) in [
        ("ci.yml", PR, Classification::Pr),
        ("ci-main.yml", MAIN, Classification::Main),
    ] {
        let file = Workflow::new(name.into(), source.into()).unwrap();
        assert_eq!(super::classify(&file, &inventory, None, sources), Ok(class));

        for (approved, refused) in [
            (
                "run_fuse_mount_test show_a_listing",
                "run_fuse_mount_test show_a_listing_changed",
            ),
            (
                r#""$fixture/lab-tests" --ignored --exact"#,
                r#""$fixture/lab-tests" --exact"#,
            ),
            (
                SMALL_READ_CASE,
                "\n            acceptance::small_reads_fetch_each_content_octet_once_changed\n",
            ),
            (SMALL_READ_CASE, "\n"),
            (LISTING_KIND_CASES, "\n"),
            (POLL_SITE, ""),
            (POLL_NATIVE_TESTS, ""),
            (POLL_MIRI_TESTS, ""),
            (MOUNT_POLL_SITE, ""),
            (MOUNT_POLL_NATIVE_TESTS, ""),
            (MOUNT_POLL_MIRI_TESTS, ""),
            (MOUNT_POLL_DEVICE_TEST, ""),
            (O_NONBLOCK_ABI_STEP, ""),
            (IDLE_CALLBACK_CASE, "\n"),
            (LAB_SHUTDOWN_CASES, ""),
            (START_FAILURE_CASES, ""),
            (crate::workflows::self_test::ROUTE_CASES, ""),
            (crate::workflows::self_test::ROUTE_BUILD, ""),
            (crate::workflows::self_test::ROUTE_INSTALL, ""),
            (crate::workflows::self_test::COMBINED_CASE, ""),
            (crate::workflows::self_test::COMBINED_BUILD, ""),
            (crate::workflows::self_test::COMBINED_INSTALL, ""),
            (crate::workflows::self_test::MISSING_MOUNT_CASES, ""),
            (crate::workflows::self_test::QUIET_MINUTE_LOOP, ""),
        ] {
            let changed = source.replacen(approved, refused, 1);
            assert_ne!(changed, source);
            let file = Workflow::new(name.into(), changed).unwrap();
            assert_eq!(
                super::classify(&file, &inventory, None, sources),
                Err("unreviewed workflow definition: shell, action, data flow or syntax differs from the approved blob".into()),
                "{name}: {refused}"
            );
        }
    }
}

#[test]
fn terminal_step_refuses_overrides_that_skip_or_mask_the_check() {
    let marker = "      - name: Require lint,";
    for field in ["continue-on-error: true", "if: false", "shell: echo {0}"] {
        let changed = MAIN.replace(
            marker,
            &format!("      - {field}\n        name: Require lint,"),
        );
        assert_ne!(changed, MAIN);
        let root = yaml::parse(&changed).unwrap();
        assert_eq!(
            check_content(
                &root,
                Classification::Main,
                root.get("jobs").and_then(Node::map).unwrap()
            ),
            Err("(1) terminal validation step has unexpected fields"),
            "{field}"
        );
    }
}

#[test]
fn terminal_refuses_incomplete_or_ambiguous_coverage_before_pin_matching() {
    for (before, after, reason) in [
        (
            "needs: [lint, test,",
            "needs: [test, test,",
            "(1) terminal needs must cover every candidate job exactly once",
        ),
        (
            "${{ needs.test.result }}",
            "${{ needs.test.result }}suffix",
            "(1) terminal requires literal needs result bindings",
        ),
        (
            "          TEST_RESULT: ${{ needs.test.result }}\n",
            "",
            "(1) terminal is missing a result binding",
        ),
        (
            "TEST_RESULT:",
            "TEST_RESULT:\n          EXTRA:",
            "(1) terminal requires literal needs result bindings",
        ),
        (
            "== success &&",
            "== success ||",
            "(1) terminal requires a conjunction of success comparisons",
        ),
        (
            "== success ]]",
            "== success ]] || true",
            "(1) terminal requires a conjunction of success comparisons",
        ),
        (
            "          [[ \"$LINT_RESULT\"",
            "          true\n          [[ \"$LINT_RESULT\"",
            "(1) terminal requires one final result check",
        ),
        (
            "printf 'lint:",
            "printf -v LINT_RESULT 'lint:",
            "(1) terminal result printf is missing or differs",
        ),
        (
            "TEST_RESULT",
            "TEST-RESULT",
            "(1) terminal requires literal needs result bindings",
        ),
    ] {
        let changed = MAIN.replace(before, after);
        assert_ne!(changed, MAIN);
        let root = yaml::parse(&changed).unwrap();
        let found = check_content(
            &root,
            Classification::Main,
            root.get("jobs").and_then(Node::map).unwrap(),
        );
        assert_eq!(found, Err(reason), "{after:?}");
    }
}

#[test]
fn review_data_refuses_implicit_and_whole_context_expressions() {
    for (source, reason) in [
        ("if: secrets.STAND_IN != ''\n", "(7) secret reference"),
        ("if: github.token != ''\n", "(8) token or whole context"),
        ("value: ${{ secrets }}\n", "(7) secret reference"),
        ("value: ${{ github }}\n", "(8) token or whole context"),
        (
            "value: ${{ format('{0}', github) }}\n",
            "(8) token or whole context",
        ),
        (
            "value: ${{ format('{0}', secrets) }}\n",
            "(7) secret reference",
        ),
    ] {
        assert_eq!(
            check_data(&yaml::parse(source).unwrap()),
            Err(reason),
            "{source}"
        );
    }
}

#[test]
fn review_compatibility_job_validates_dependency_and_is_pr_only() {
    let pr = PR.replacen("needs: ci-pr-ok", "needs: lint", 1);
    let root = yaml::parse(&pr).unwrap();
    assert_eq!(
        check_content(
            &root,
            Classification::Pr,
            root.get("jobs").and_then(Node::map).unwrap()
        ),
        Err("(1) compatibility terminal dependency differs")
    );
    let (_, compatibility) = PR.split_once("  ci-ok:\n").unwrap();
    let root = yaml::parse(&format!("{MAIN}\n  ci-ok:\n{compatibility}")).unwrap();
    assert_eq!(
        check_content(
            &root,
            Classification::Main,
            root.get("jobs").and_then(Node::map).unwrap()
        ),
        Err("(1) compatibility terminal is PR-only")
    );
}

#[test]
fn review_normalization_refuses_unsupported_line_breaks() {
    use super::normalized_trigger;
    let text = "on:\n# comment\rcontinued\npermissions: {}\n";
    assert_eq!(
        normalized_trigger(text, Classification::Pr, Some(0..1)),
        None
    );
}

#[test]
fn review_compatibility_job_refuses_a_checkout_and_changes_to_validation() {
    for changed in [
        PR.replacen(
            "name: Require PR CI success",
            "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
            1,
        ),
        PR.replacen("needs.ci-pr-ok.result", "needs.lint.result", 1),
        PR.replacen("test \"$PR_RESULT\" = success", "true", 1),
    ] {
        assert_ne!(changed, PR);
        let root = yaml::parse(&changed).unwrap();
        assert_eq!(
            check_content(
                &root,
                Classification::Pr,
                root.get("jobs").and_then(Node::map).unwrap()
            ),
            Err("(1) compatibility terminal validation differs"),
        );
    }
}

#[test]
fn minor_local_action_without_inventory_metadata_is_refused_as_absent() {
    use crate::workflows::{Workflow, self_test::inventory};

    let changed = PR.replacen(super::CHECKOUT, "./.github/actions/example", 1);
    assert_ne!(changed, PR);
    let file = Workflow::new("ci.yml".into(), changed).unwrap();
    let inventory = inventory(Role::Candidate, &[]).unwrap();
    assert_eq!(
        super::classify(&file, &inventory, None, std::slice::from_ref(&inventory)),
        Err(
            "(3) local action \"./.github/actions/example\" is absent from the supplied inventory"
                .into()
        ),
    );
}
