// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unit tests for the clock implementation source rules and their self-test.

use super::self_test::clean_clock_workspace;
use crate::seams::CHECK;
use crate::seams::census::self_test::census_output;

fn run_fixture(
    case: &'static str,
    fixture: &crate::fixture::Fixture,
) -> Result<String, crate::Error> {
    let dir = crate::fixture::test_dir(case).unwrap();
    let result = fixture
        .load(&dir, CHECK, case)
        .and_then(|workspace| census_output(&workspace));
    crate::fixture::remove_dir(&dir).unwrap();
    result
}

#[test]
fn clock_self_test_catches_every_planted_case() {
    let dir = crate::fixture::test_dir("seams-clock-self-test").unwrap();
    let mut output = Vec::new();
    let result = super::self_test::run(&dir, &mut output);
    crate::fixture::remove_dir(&dir).unwrap();
    result.unwrap();
    let report = String::from_utf8(output).unwrap();
    assert!(
        report.contains("clock rules controls passed and 42 planted cases failed as planted"),
        "{report}"
    );
}

#[test]
fn rule_a_does_not_treat_cfg_any_test_as_cfg_test_module() {
    let mut fixture = clean_clock_workspace();
    fixture.file(
        "ironafs-rx-lab",
        "src/lib.rs",
        Some(
            "#[cfg(any(test, all()))]\n\
             mod not_test_only {\n\
                 use ironafs_time::Clock;\n\
                 struct Sneaky;\n\
                 impl Clock for Sneaky {}\n\
             }\n",
        ),
    );
    let error = run_fixture("seams-clock-cfg-any-test", &fixture).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("ironafs-rx-lab implements Clock outside the allowed roles"),
        "{error}"
    );
}

#[test]
fn rule_c_refuses_allow_form_and_duplicate_on_listed_place() {
    let mut allow_fixture = clean_clock_workspace();
    allow_fixture.file(
        "ironafs-client",
        "src/time.rs",
        Some(
            "#[allow(clippy::disallowed_methods)]\n\
             pub fn deadline_after(clock: &dyn Clock, from: &Stamp, d: Duration) -> Result<Deadline, DeadlineError> {\n\
                 let now = clock.sample().map_err(DeadlineError::Clock)?;\n\
                 Deadline::boot_after(&now, from, d)\n\
             }\n",
        ),
    );
    let error = run_fixture("seams-clock-allow-form", &allow_fixture).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("`allow` form is not on the exact list"),
        "{error}"
    );

    let mut dup_fixture = clean_clock_workspace();
    dup_fixture.file(
        "ironafs-xdr",
        "src/encode.rs",
        Some(
            "pub trait Encode {}\n\
             pub fn encode() {}\n\
             fn write() {\n\
                 #[expect(clippy::disallowed_methods, reason = \"first\")]\n\
                 let _ = 0;\n\
                 #[expect(clippy::disallowed_methods, reason = \"second\")]\n\
                 let _ = 1;\n\
             }\n",
        ),
    );
    let error = run_fixture("seams-clock-dup-stmt", &dup_fixture).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("duplicate allowance at `fn write` (statement)"),
        "{error}"
    );
}

#[test]
fn rule_c_refuses_build_script_allowance() {
    let mut fixture = clean_clock_workspace();
    fixture.file(
        "ironafs-rx-lab",
        "build.rs",
        Some(
            "#[expect(clippy::disallowed_methods, reason = \"build script\")]\n\
             fn main() {}\n",
        ),
    );
    let error = run_fixture("seams-clock-build-script", &fixture).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("crates/ironafs-rx-lab/build.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: `fn main` (item) is not on the exact list"),
        "{error}"
    );
}

#[test]
fn rule_c_refuses_manifest_dotted_hyphen_inline_and_quoted_lint_keys() {
    // Reviewer's exact example: dotted key under [workspace.lints.clippy].
    {
        let mut fixture = clean_clock_workspace();
        fixture
            .workspace_tail("\n[workspace.lints.clippy]\ndisallowed_methods.level = \"allow\"\n");
        let error = run_fixture("seams-clock-manifest-ws-dotted", &fixture).unwrap_err();
        assert!(error.to_string().contains("Cargo.toml:12:"), "{error}");
    }
    // Hyphenated lint key under [lints.clippy].
    {
        let mut fixture = clean_clock_workspace();
        fixture.lints(
            "ironafs-rx-lab",
            "\n[lints.clippy]\ndisallowed-methods = \"allow\"\n",
        );
        let error = run_fixture("seams-clock-manifest-hyphen", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/Cargo.toml:"),
            "{error}"
        );
    }
    // Inline table under [lints].
    {
        let mut fixture = clean_clock_workspace();
        fixture.lints(
            "ironafs-rx-lab",
            "\n[lints]\nclippy = { disallowed_methods = \"allow\" }\n",
        );
        let error = run_fixture("seams-clock-manifest-inline", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/Cargo.toml:"),
            "{error}"
        );
    }
    // Quoted hyphenated dotted key under [lints.clippy].
    {
        let mut fixture = clean_clock_workspace();
        fixture.lints(
            "ironafs-rx-lab",
            "\n[lints.clippy]\n\"disallowed-methods\".level = \"allow\"\n",
        );
        let error = run_fixture("seams-clock-manifest-quoted", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/Cargo.toml:"),
            "{error}"
        );
    }
    // Subtable header [workspace.lints.clippy.disallowed_methods].
    {
        let mut fixture = clean_clock_workspace();
        fixture
            .workspace_tail("\n[workspace.lints.clippy.disallowed_methods]\nlevel = \"allow\"\n");
        let error = run_fixture("seams-clock-manifest-subtable", &fixture).unwrap_err();
        assert!(error.to_string().contains("Cargo.toml:"), "{error}");
    }
    // Dotted key under [lints.rust] for warnings.
    {
        let mut fixture = clean_clock_workspace();
        fixture.lints(
            "ironafs-rx-lab",
            "\n[lints.rust]\nwarnings.level = \"allow\"\n",
        );
        let error = run_fixture("seams-clock-manifest-rust-dotted", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/Cargo.toml:"),
            "{error}"
        );
    }
}

#[test]
fn rules_b_and_c_scan_out_of_member_dir_cargo_targets() {
    // Reviewer's exact example for Rule C: [[example]] outside member dir, inside workspace.
    {
        let mut fixture = clean_clock_workspace();
        fixture.manifest_tail(
            "ironafs-rx-lab",
            "\n[[example]]\nname = \"clock_diagnostics\"\npath = \"../../examples/clock_diagnostics.rs\"\n",
        );
        fixture.root_file(
            "examples/clock_diagnostics.rs",
            "#[expect(clippy::disallowed_methods, reason = \"outside member dir\")]\n\
             fn main() { let _ = std::time::SystemTime::now(); }\n",
        );
        let error = run_fixture("seams-clock-outside-dir-example-c", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("examples/clock_diagnostics.rs:1: unlisted or forbidden clippy::disallowed_methods allowance"),
            "{error}"
        );
    }
    // Reviewer's exact example for Rule B: [[example]] outside member dir naming read_clock.
    {
        let mut fixture = clean_clock_workspace();
        fixture.depend("ironafs-rx-lab", "ironafs-os");
        fixture.manifest_tail(
            "ironafs-rx-lab",
            "\n[[example]]\nname = \"clock_diagnostics\"\npath = \"../../examples/clock_diagnostics.rs\"\n",
        );
        fixture.root_file(
            "examples/clock_diagnostics.rs",
            "fn main() { let _ = ironafs_os::read_clock(0); }\n",
        );
        let error = run_fixture("seams-clock-outside-dir-example-b", &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "examples/clock_diagnostics.rs:1: ironafs-rx-lab names `read_clock`: only ironafs-os and ironafs-clock may name ironafs_os::read_clock"
            ),
            "{error}"
        );
    }
}

#[test]
fn rule_a_catches_mixed_use_trees_with_glob() {
    // Reviewer's exact example 1: mixed use tree + module/value collision.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "mod compat { pub trait Clock {} }\n\
                 mod api { pub use {ironafs_time::Clock, crate::compat::*}; pub fn api() {} }\n\
                 use api::api;\n\
                 pub struct LabClock;\n\
                 impl api::Clock for LabClock {}\n",
            ),
        );
        let error = run_fixture("seams-clock-mixed-use-collision", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/src/lib.rs:5: ironafs-rx-lab"),
            "{error}"
        );
    }
    // Reviewer's exact example 2: mixed use tree + complementary cfg modules.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "mod compat { pub trait Clock {} }\n\
                 #[cfg(unix)]\n\
                 mod api { pub use {ironafs_time::Clock, crate::compat::*}; }\n\
                 #[cfg(not(unix))]\n\
                 mod api { pub trait Clock {} }\n\
                 pub struct LabClock;\n\
                 #[cfg(unix)]\n\
                 impl api::Clock for LabClock {}\n",
            ),
        );
        let error = run_fixture("seams-clock-mixed-use-complementary", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/src/lib.rs:8: ironafs-rx-lab"),
            "{error}"
        );
    }
}

#[test]
fn rule_a_enforces_visibility_in_glob_resolution() {
    // Reviewer's exact example: private nested module is not imported by glob.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "mod helpers {\n\
                     mod ironafs_time { pub trait Clock {} }\n\
                     pub fn helper() {}\n\
                 }\n\
                 use helpers::*;\n\
                 pub struct LabClock;\n\
                 impl ironafs_time::Clock for LabClock {}\n",
            ),
        );
        let error = run_fixture("seams-clock-glob-private-mod", &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "crates/ironafs-rx-lab/src/lib.rs:7: ironafs-rx-lab implements Clock outside the allowed roles"
            ),
            "{error}"
        );
    }
    // Restricted visibility (`pub(crate)`) in glob target is unestablished -> unresolved.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "mod helpers {\n\
                     pub(crate) mod ironafs_time { pub trait Clock {} }\n\
                     pub fn helper() {}\n\
                 }\n\
                 use helpers::*;\n\
                 pub struct LabClock;\n\
                 impl ironafs_time::Clock for LabClock {}\n",
            ),
        );
        let error = run_fixture("seams-clock-glob-restricted-mod", &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "crates/ironafs-rx-lab/src/lib.rs:7: ironafs-rx-lab has an impl whose trait the census cannot resolve to a non-Clock trait"
            ),
            "{error}"
        );
    }
    // Private glob inside helper module does not re-export items outward.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "mod secret { pub mod ironafs_time { pub trait Clock {} } }\n\
                 mod helpers { use crate::secret::*; }\n\
                 use helpers::*;\n\
                 pub struct LabClock;\n\
                 impl ironafs_time::Clock for LabClock {}\n",
            ),
        );
        let error = run_fixture("seams-clock-glob-private-reexport", &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "crates/ironafs-rx-lab/src/lib.rs:5: ironafs-rx-lab implements Clock outside the allowed roles"
            ),
            "{error}"
        );
    }
}

#[test]
fn rule_a_catches_impls_in_previously_skipped_scopes() {
    // Reviewer's exact example: cfg-gated const initializer.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "pub struct LabClock;\n\
                 #[cfg(target_os = \"linux\")]\n\
                 const _: () = {\n\
                     impl ironafs_time::Clock for LabClock {}\n\
                 };\n",
            ),
        );
        let error = run_fixture("seams-clock-cfg-const-init", &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "crates/ironafs-rx-lab/src/lib.rs:4: ironafs-rx-lab implements Clock outside the allowed roles"
            ),
            "{error}"
        );
    }
    // cfg-gated static initializer.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "pub struct LabClock;\n\
                 #[cfg(target_os = \"linux\")]\n\
                 static INIT: () = {\n\
                     impl ironafs_time::Clock for LabClock {}\n\
                 };\n",
            ),
        );
        let error = run_fixture("seams-clock-cfg-static-init", &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "crates/ironafs-rx-lab/src/lib.rs:4: ironafs-rx-lab implements Clock outside the allowed roles"
            ),
            "{error}"
        );
    }
    // Const block inside a function signature (array length in return type).
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "pub struct LabClock;\n\
                 pub fn sneaky() -> [u8; { impl ironafs_time::Clock for LabClock {} 0 }] { [] }\n",
            ),
        );
        let error = run_fixture("seams-clock-fn-sig-const-block", &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "crates/ironafs-rx-lab/src/lib.rs:2: ironafs-rx-lab implements Clock outside the allowed roles"
            ),
            "{error}"
        );
    }
    // Expression macro argument containing a block with a written impl.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "pub struct LabClock;\n\
                 pub fn sneaky() { let _ = vec![{ impl ironafs_time::Clock for LabClock {} 0 }]; }\n",
            ),
        );
        let error = run_fixture("seams-clock-expr-macro-impl", &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "crates/ironafs-rx-lab/src/lib.rs:2: ironafs-rx-lab implements Clock outside the allowed roles"
            ),
            "{error}"
        );
    }
}

#[test]
fn rule_b_refuses_extra_trait_impls_and_derives_on_system_clock() {
    let base_driver = "use ironafs_time::Clock;\n\
        trait Source { fn wall(&self) -> u64; }\n\
        struct OsTime;\n\
        impl Source for OsTime {\n\
            #[expect(clippy::disallowed_methods, reason = \"wall read\")]\n\
            fn wall(&self) -> u64 { 0 }\n\
        }\n\
        pub struct SystemClock;\n\
        impl SystemClock {\n\
            pub fn polling() -> Self { let _ = ironafs_os::read_clock(0); Self }\n\
        }\n\
        impl Clock for SystemClock {}\n";

    // Reviewer's exact example: Linux-gated `impl Default for SystemClock`.
    for (case, addition, expected_line) in [
        (
            "seams-clock-sysclock-default",
            "#[cfg(target_os = \"linux\")]\nimpl Default for SystemClock { fn default() -> Self { Self::polling() } }\n",
            14,
        ),
        (
            "seams-clock-sysclock-from-unit",
            "impl From<()> for SystemClock { fn from(_: ()) -> Self { Self::polling() } }\n",
            13,
        ),
        (
            "seams-clock-sysclock-from-self",
            "impl From<SystemClock> for u64 { fn from(_: SystemClock) -> u64 { 0 } }\n",
            13,
        ),
        (
            "seams-clock-sysclock-deref",
            "impl std::ops::Deref for SystemClock { type Target = (); fn deref(&self) -> &() { &() } }\n",
            13,
        ),
        (
            "seams-clock-sysclock-as-ref",
            "impl AsRef<()> for SystemClock { fn as_ref(&self) -> &() { &() } }\n",
            13,
        ),
        (
            "seams-clock-sysclock-alias-default",
            "type Alias = SystemClock;\nimpl Default for Alias { fn default() -> Self { Self::polling() } }\n",
            14,
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-clock",
            "src/driver.rs",
            Some(&format!("{base_driver}{addition}")),
        );
        let error = run_fixture(case, &fixture).unwrap_err();
        assert!(
            error.to_string().contains(&format!(
                "crates/ironafs-clock/src/driver.rs:{expected_line}: ironafs-clock exposes"
            )),
            "{case}: {error}"
        );
    }

    // Derive on SystemClock (direct and via cfg_attr).
    for (case, attr) in [
        ("seams-clock-sysclock-derive", "#[derive(Default)]\n"),
        (
            "seams-clock-sysclock-cfg-derive",
            "#[cfg_attr(all(), derive(Clone))]\n",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        let driver = base_driver.replace(
            "pub struct SystemClock;\n",
            &format!("{attr}pub struct SystemClock;\n"),
        );
        fixture.file("ironafs-clock", "src/driver.rs", Some(&driver));
        let error = run_fixture(case, &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-clock/src/driver.rs:9: ironafs-clock exposes"),
            "{case}: {error}"
        );
    }
}

#[test]
fn rule_b_accepts_self_and_crate_driver_reexport_spelling() {
    for (case, reexport) in [
        (
            "seams-clock-self-driver-reexport",
            "pub use self::driver::SystemClock;",
        ),
        (
            "seams-clock-crate-driver-reexport",
            "pub use crate::driver::SystemClock;",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-clock",
            "src/lib.rs",
            Some(&format!(
                "mod driver;\n\
                 {reexport}\n\
                 pub fn pause(_duration: std::time::Duration) {{}}\n"
            )),
        );
        run_fixture(case, &fixture).unwrap();
    }
}

#[test]
fn self_attack_rule_a_conditional_shadow_cannot_hide_clock_impl() {
    // Attack A1a: #[cfg(any())] mod ironafs_time shadows the external crate at
    // parse time while disappearing at compile time.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "#[cfg(any())]\n\
                 mod ironafs_time { pub trait Clock {} }\n\
                 pub struct LabClock;\n\
                 impl ironafs_time::Clock for LabClock {}\n",
            ),
        );
        let error = run_fixture("seams-clock-attack-cfg-mod-shadow", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/src/lib.rs:4: ironafs-rx-lab has an impl whose trait the census cannot resolve to a non-Clock trait"),
            "{error}"
        );
    }
    // Attack A1b: #[cfg(any())] trait Clock shadows a glob import of ironafs_time::*.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "use ironafs_time::*;\n\
                 #[cfg(any())]\n\
                 trait Clock {}\n\
                 pub struct LabClock;\n\
                 impl Clock for LabClock {}\n",
            ),
        );
        let error = run_fixture("seams-clock-attack-cfg-trait-shadow", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/src/lib.rs:5: ironafs-rx-lab has an impl whose trait the census cannot resolve to a non-Clock trait"),
            "{error}"
        );
    }
}

#[test]
fn self_attack_target_outside_workspace_is_refused() {
    let dir = crate::fixture::test_dir("seams-clock-attack-outside-ws").unwrap();
    let outside = dir.join("escaped.rs");
    crate::fixture::write_file(
        &outside,
        "fn main() { let _ = ironafs_os::read_clock(0); }\n",
    )
    .unwrap();
    let mut fixture = clean_clock_workspace();
    fixture.depend("ironafs-rx-lab", "ironafs-os");
    fixture.manifest_tail(
        "ironafs-rx-lab",
        "\n[[example]]\nname = \"escaped\"\npath = \"../../../escaped.rs\"\n",
    );
    let result = fixture
        .load(&dir, CHECK, "target outside workspace")
        .and_then(|workspace| census_output(&workspace));
    crate::fixture::remove_dir(&dir).unwrap();
    let error = result.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("module or target source outside the workspace"),
        "{error}"
    );
}

#[test]
fn self_attack_rule_b_refuses_no_mangle_and_export_name_in_clock_driver() {
    for (case, attr) in [
        ("seams-clock-attack-no-mangle", "#[unsafe(no_mangle)]\n"),
        (
            "seams-clock-attack-export-name",
            "#[unsafe(export_name = \"raw_boot\")]\n",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-clock",
            "src/lib.rs",
            Some(&format!(
                "mod driver;\n\
                 pub use driver::SystemClock;\n\
                 pub fn pause(_duration: std::time::Duration) {{}}\n\
                 {attr}extern \"C\" fn hidden() -> u64 {{ ironafs_os::read_clock(0) }}\n"
            )),
        );
        let error = run_fixture(case, &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-clock/src/lib.rs:4: ironafs-clock exposes"),
            "{case}: {error}"
        );
    }
}

#[test]
fn self_attack_rule_c_manifest_edge_cases() {
    // Escaped table header `["\u006cints".clippy]` fails closed.
    {
        let mut fixture = clean_clock_workspace();
        fixture.lints(
            "ironafs-rx-lab",
            "\n[\"\\u006cints\".clippy]\ndisallowed_methods = \"allow\"\n",
        );
        let error = run_fixture("seams-clock-attack-escaped-header", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/Cargo.toml:11:"),
            "{error}"
        );
    }
    // Dotted key directly under `[workspace]` fails closed.
    {
        let dir = crate::fixture::test_dir("seams-clock-attack-ws-dotted-under-ws").unwrap();
        let fixture = clean_clock_workspace();
        let manifest_path = fixture.write(&dir).unwrap();
        let original = std::fs::read_to_string(&manifest_path).unwrap();
        let mutated = original.replacen(
            "members = [\"crates/*\"]\n",
            "members = [\"crates/*\"]\nlints.clippy.disallowed_methods = \"allow\"\n",
            1,
        );
        std::fs::write(&manifest_path, mutated).unwrap();
        let workspace = crate::metadata::load(Some(&manifest_path), &[]).unwrap();
        let result = census_output(&workspace);
        crate::fixture::remove_dir(&dir).unwrap();
        let error = result.unwrap_err();
        assert!(error.to_string().contains("Cargo.toml:4:"), "{error}");
    }
    // Passing control: escaped quotes inside a non-lint `[target."cfg(...)".dependencies]` header.
    {
        let mut fixture = clean_clock_workspace();
        fixture.manifest_tail(
            "ironafs-rx-lab",
            "\n[target.\"cfg(target_os = \\\"linux\\\")\".dependencies]\n",
        );
        run_fixture("seams-clock-control-target-cfg-header", &fixture).unwrap();
    }
}
