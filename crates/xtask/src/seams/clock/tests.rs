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
    crate::seams::run_fixture_by(case, fixture, census_output)
}

const RULE_PLANTS: [(&str, usize); 3] = [("rule-a-", 22), ("rule-b-", 11), ("rule-c-", 18)];

fn run_rule_self_test(case: &'static str, prefix: &str, run_controls: bool) {
    const TOTAL: usize = RULE_PLANTS[0].1 + RULE_PLANTS[1].1 + RULE_PLANTS[2].1;
    assert_eq!(TOTAL, 51);
    let expected = RULE_PLANTS
        .iter()
        .find_map(|&(rule, count)| (rule == prefix).then_some(count))
        .unwrap();
    let unknown: Vec<&str> = super::self_test::plant_ids()
        .filter(|id| !RULE_PLANTS.iter().any(|(rule, _)| id.starts_with(rule)))
        .collect();
    assert!(
        unknown.is_empty(),
        "clock plants with unknown rule id: {unknown:?}"
    );
    assert_eq!(super::self_test::plant_ids().count(), TOTAL);

    let dir = crate::fixture::test_dir(case).unwrap();
    let mut output = Vec::new();
    let result = super::self_test::run_in(&dir, run_controls, Some(prefix), &mut output);
    crate::fixture::remove_dir(&dir).unwrap();
    let ran = result.unwrap();
    let report = String::from_utf8(output).unwrap();
    assert_eq!(ran, expected, "{report}");
    assert_eq!(
        report.contains("passed: clock source rules controls"),
        run_controls,
        "{report}"
    );
}

#[test]
fn clock_self_test_rule_a_catches_every_planted_case() {
    run_rule_self_test("seams-clock-self-test-rule-a", "rule-a-", false);
}

#[test]
fn clock_self_test_rule_b_catches_every_planted_case() {
    run_rule_self_test("seams-clock-self-test-rule-b", "rule-b-", true);
}

#[test]
fn clock_self_test_rule_c_catches_every_planted_case() {
    run_rule_self_test("seams-clock-self-test-rule-c", "rule-c-", false);
}

#[test]
fn rule_a_edge_cases() {
    for (case, source, expected) in [
        (
            "seams-clock-cfg-any-test",
            "#[cfg(any(test, all()))]\n\
             mod not_test_only {\n\
                 use ironafs_time::Clock;\n\
                 struct Sneaky;\n\
                 impl Clock for Sneaky {}\n\
             }\n",
            "crates/ironafs-rx-lab/src/lib.rs:5: ironafs-rx-lab implements Clock outside the allowed roles",
        ),
        (
            "seams-clock-glob-restricted-mod",
            "mod helpers {\n\
                 pub(super) mod ironafs_time { pub trait Clock {} }\n\
                 pub fn helper() {}\n\
             }\n\
             use helpers::*;\n\
             pub struct LabClock;\n\
             impl ironafs_time::Clock for LabClock {}\n",
            "crates/ironafs-rx-lab/src/lib.rs:7: ironafs-rx-lab has an impl whose trait the census cannot resolve to a non-Clock trait",
        ),
        (
            "seams-clock-glob-private-reexport",
            "mod secret { pub mod ironafs_time { pub trait Clock {} } }\n\
             mod helpers { use crate::secret::*; }\n\
             use helpers::*;\n\
             pub struct LabClock;\n\
             impl ironafs_time::Clock for LabClock {}\n",
            "crates/ironafs-rx-lab/src/lib.rs:5: ironafs-rx-lab implements Clock outside the allowed roles",
        ),
        (
            "seams-clock-cfg-static-init",
            "pub struct LabClock;\n\
             #[cfg(target_os = \"linux\")]\n\
             static INIT: () = { impl ironafs_time::Clock for LabClock {} };\n",
            "crates/ironafs-rx-lab/src/lib.rs:3: ironafs-rx-lab implements Clock outside the allowed roles",
        ),
        (
            "seams-clock-fn-sig-const-block",
            "pub struct LabClock;\n\
             pub fn sneaky() -> [u8; { impl ironafs_time::Clock for LabClock {} 0 }] { [] }\n",
            "crates/ironafs-rx-lab/src/lib.rs:2: ironafs-rx-lab implements Clock outside the allowed roles",
        ),
        (
            "seams-clock-cfg-import-shadows-enclosing-std",
            "mod compat { pub trait Debug {} }\n\
             use std::fmt::Debug;\n\
             pub fn f() {\n\
                 #[cfg(unix)]\n\
                 use crate::compat::Debug;\n\
                 struct Local;\n\
                 impl Debug for Local {}\n\
             }\n",
            "crates/ironafs-rx-lab/src/lib.rs:7: ironafs-rx-lab has an impl whose trait the census cannot resolve to a non-Clock trait",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file("ironafs-rx-lab", "src/lib.rs", Some(source));
        let error = run_fixture(case, &fixture).unwrap_err();
        assert!(error.to_string().contains(expected), "{case}: {error}");
    }
}

#[test]
fn rule_b_refuses_extra_trait_impls_aliases_and_cfg_derive_on_system_clock() {
    let base = "use ironafs_time::Clock;\n\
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

    for (case, addition, expected) in [
        (
            "seams-clock-sysclock-from-unit",
            "impl From<()> for SystemClock { fn from(_: ()) -> Self { Self::polling() } }\n",
            "crates/ironafs-clock/src/driver.rs:13: ironafs-clock exposes `trait impl",
        ),
        (
            "seams-clock-sysclock-from-self",
            "impl From<SystemClock> for u64 { fn from(_: SystemClock) -> u64 { 0 } }\n",
            "crates/ironafs-clock/src/driver.rs:13: ironafs-clock exposes `trait impl",
        ),
        (
            "seams-clock-sysclock-deref",
            "impl std::ops::Deref for SystemClock { type Target = (); fn deref(&self) -> &() { &() } }\n",
            "crates/ironafs-clock/src/driver.rs:13: ironafs-clock exposes `trait impl",
        ),
        (
            "seams-clock-sysclock-as-ref",
            "impl AsRef<()> for SystemClock { fn as_ref(&self) -> &() { &() } }\n",
            "crates/ironafs-clock/src/driver.rs:13: ironafs-clock exposes `trait impl",
        ),
        (
            "seams-clock-sysclock-type-alias",
            "type Alias = SystemClock;\n",
            "crates/ironafs-clock/src/driver.rs:13: ironafs-clock exposes `type alias of SystemClock`",
        ),
        (
            "seams-clock-sysclock-use-alias",
            "use self::SystemClock as ClockAlias;\n",
            "crates/ironafs-clock/src/driver.rs:13: ironafs-clock exposes `renamed import of SystemClock`",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-clock",
            "src/driver.rs",
            Some(&format!("{base}{addition}")),
        );
        let error = run_fixture(case, &fixture).unwrap_err();
        assert!(error.to_string().contains(expected), "{case}: {error}");
    }

    let mut cfg_derive = clean_clock_workspace();
    cfg_derive.file(
        "ironafs-clock",
        "src/driver.rs",
        Some(&base.replace(
            "pub struct SystemClock;\n",
            "#[cfg_attr(all(), derive(Clone))]\npub struct SystemClock;\n",
        )),
    );
    let error = run_fixture("seams-clock-sysclock-cfg-derive", &cfg_derive).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("crates/ironafs-clock/src/driver.rs:9: ironafs-clock exposes"),
        "{error}"
    );
}

#[test]
fn rule_c_allowance_edge_cases() {
    // `allow` form on a listed sampling function.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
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
        let error = run_fixture("seams-clock-allow-form", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-client/src/time.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: `allow` form is not on the exact list"),
            "{error}"
        );
    }
    // Duplicate statement allowance on a listed place.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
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
        let error = run_fixture("seams-clock-dup-stmt", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-xdr/src/encode.rs:6: unlisted or forbidden clippy::disallowed_methods allowance: duplicate allowance at `fn write` (statement)"),
            "{error}"
        );
    }
    // Build script allowance.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "build.rs",
            Some("#[expect(clippy::disallowed_methods, reason = \"build\")]\nfn main() {}\n"),
        );
        let error = run_fixture("seams-clock-build-script", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/build.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: `fn main` (item) is not on the exact list"),
            "{error}"
        );
    }
    // Empty `cfg_attr` predicate before a lifting allowance.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "#[cfg_attr(, allow(clippy::disallowed_methods), doc = \"x\")]\n\
                 pub fn helper() {}\n",
            ),
        );
        let error = run_fixture("seams-clock-empty-cfg-attr-pred", &fixture).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("crates/ironafs-rx-lab/src/lib.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: via cfg_attr, unreadable cfg_attr naming a lifting lint"),
            "{error}"
        );
    }
}

#[test]
fn rule_c_manifest_spellings() {
    // Member manifest spellings: hyphen, inline table, quoted dotted, rust dotted, escaped header.
    for (case, lints, expected_line) in [
        (
            "seams-clock-manifest-hyphen",
            "\n[lints.clippy]\ndisallowed-methods = \"allow\"\n",
            12,
        ),
        (
            "seams-clock-manifest-inline",
            "\n[lints]\nclippy = { disallowed_methods = \"allow\" }\n",
            12,
        ),
        (
            "seams-clock-manifest-quoted",
            "\n[lints.clippy]\n\"disallowed-methods\".level = \"allow\"\n",
            12,
        ),
        (
            "seams-clock-manifest-rust-dotted",
            "\n[lints.rust]\nwarnings.level = \"allow\"\n",
            12,
        ),
        (
            "seams-clock-manifest-escaped-header",
            "\n[\"\\u006cints\".clippy]\ndisallowed_methods = \"allow\"\n",
            11,
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.lints("ironafs-rx-lab", lints);
        let error = run_fixture(case, &fixture).unwrap_err();
        assert!(
            error.to_string().contains(&format!(
                "crates/ironafs-rx-lab/Cargo.toml:{expected_line}:"
            )),
            "{case}: {error}"
        );
    }
    // Workspace manifest subtable header and dotted key under `[workspace]`.
    {
        let mut fixture = clean_clock_workspace();
        fixture
            .workspace_tail("\n[workspace.lints.clippy.disallowed_methods]\nlevel = \"allow\"\n");
        let error = run_fixture("seams-clock-manifest-subtable", &fixture).unwrap_err();
        assert!(error.to_string().contains("Cargo.toml:11:"), "{error}");
    }
    {
        let dir = crate::fixture::test_dir("seams-clock-manifest-ws-under-ws").unwrap();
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
}

#[test]
fn target_outside_workspace_is_refused() {
    let dir = crate::fixture::test_dir("seams-clock-outside-ws").unwrap();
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
fn passing_controls_for_ordinary_code() {
    // Finding 2: `pub(crate)` re-export via glob inside the same target crate.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-sim",
            "src/lib.rs",
            Some(
                "mod scenario;\n\
                 mod prelude { pub(crate) use ironafs_time::Clock; }\n\
                 use prelude::*;\n\
                 pub struct SimClock;\n\
                 impl Clock for SimClock {}\n",
            ),
        );
        run_fixture("seams-clock-control-pub-crate-glob", &fixture).unwrap();
    }
    // Finding 3: single cfg-gated module with matching non-Clock impl.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(
                "#[cfg(unix)]\n\
                 mod platform { pub trait Hook {} }\n\
                 struct Local;\n\
                 #[cfg(unix)]\n\
                 impl platform::Hook for Local {}\n",
            ),
        );
        run_fixture("seams-clock-control-single-cfg-mod", &fixture).unwrap();
    }
    // Finding 4: `self::SystemClock` in `ironafs-clock/src/driver.rs`, and `self::`/`crate::` re-export.
    for (case, reexport) in [
        (
            "seams-clock-control-self-driver",
            "pub use self::driver::SystemClock;",
        ),
        (
            "seams-clock-control-crate-driver",
            "pub use crate::driver::SystemClock;",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-clock",
            "src/lib.rs",
            Some(&format!(
                "mod driver;\n{reexport}\npub fn pause(_duration: std::time::Duration) {{}}\n"
            )),
        );
        fixture.file(
            "ironafs-clock",
            "src/driver.rs",
            Some(
                "use std::fmt;\n\
                 use ironafs_time::Clock;\n\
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
                 impl Clock for SystemClock {}\n\
                 impl fmt::Debug for self::SystemClock {\n\
                     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {\n\
                         f.debug_struct(\"SystemClock\").finish_non_exhaustive()\n\
                     }\n\
                 }\n\
                 type SharedClock = std::sync::Arc<SystemClock>;\n\
                 struct Holder { _clock: SharedClock }\n",
            ),
        );
        run_fixture(case, &fixture).unwrap();
    }
    // Finding 5: non-lifting and lifting lints with underscored TOML integer priority, plus escaped target cfg header.
    {
        let mut fixture = clean_clock_workspace();
        fixture.workspace_tail(
            "\n[workspace.lints.clippy]\n\
             pedantic = { level = \"warn\", priority = -1_0 }\n\
             style = { level = \"warn\", priority = -1_0 }\n",
        );
        fixture.manifest_tail(
            "ironafs-rx-lab",
            "\n[target.\"cfg(target_os = \\\"linux\\\")\".dependencies]\n",
        );
        run_fixture("seams-clock-control-manifest-ordinary", &fixture).unwrap();
    }
    // Finding 6: `stringify!` holding item-shaped tokens does not walk modules.
    {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some("const EXAMPLE: &str = stringify!(mod platform;);\n"),
        );
        run_fixture("seams-clock-control-stringify-mod", &fixture).unwrap();
    }
}

#[test]
fn system_clock_inherent_impl_headers_pass() {
    for (case, header) in [
        (
            "seams-clock-control-turbofish-impl",
            "impl SystemClock::<> {",
        ),
        (
            "seams-clock-control-where-hrtb-impl",
            "impl SystemClock where for<'a> &'a SystemClock: Sized {",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-clock",
            "src/driver.rs",
            Some(&super::self_test::DRIVER_BASE.replacen("impl SystemClock {", header, 1)),
        );
        run_fixture(case, &fixture).unwrap();
    }
}

#[test]
fn cfg_attr_controls_without_path_payload_pass() {
    // `cfg_attr` whose payload is not `path = ...` does not redirect the module.
    for (case, attr) in [
        (
            "seams-clock-control-cfg-attr-doc-paths",
            "#[cfg_attr(target_os = \"linux\", doc = \"Uses fixture paths\")]",
        ),
        (
            "seams-clock-control-cfg-attr-doc-path-eq",
            "#[cfg_attr(target_os = \"linux\", doc = \"path = \\\"x.rs\\\"\")]",
        ),
        (
            "seams-clock-control-cfg-attr-longer-ident",
            "#[cfg_attr(target_os = \"linux\", my_path = \"x.rs\")]",
        ),
        (
            "seams-clock-control-cfg-attr-nested-doc",
            "#[cfg_attr(target_os = \"linux\", cfg_attr(all(), doc = \"Uses fixture paths\"))]",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file(
            "ironafs-rx-lab",
            "src/lib.rs",
            Some(&format!("{attr}\nmod platform;\n")),
        );
        fixture.file(
            "ironafs-rx-lab",
            "src/platform.rs",
            Some("pub fn ok() {}\n"),
        );
        run_fixture(case, &fixture).unwrap();
    }
    // `path = ...` in the `cfg_attr` predicate (before the first top-level comma)
    // is not a payload attribute and does not trigger `external_module` redirection.
    {
        let mut fixture = clean_clock_workspace();
        fixture.manifest_tail(
            "ironafs-rx-lab",
            "\n[[example]]\nname = \"clock_diagnostics\"\npath = \"../../examples/clock_diagnostics.rs\"\n",
        );
        fixture.root_file(
            "examples/clock_diagnostics.rs",
            "#[cfg_attr(path = \"x\", doc = \"ok\")]\nmod platform;\nfn main() {}\n",
        );
        fixture.root_file("examples/platform.rs", "pub fn ok() {}\n");
        run_fixture("seams-clock-control-cfg-attr-pred-path", &fixture).unwrap();
    }
}

#[test]
fn conditional_module_redirection_refuses_compact_and_multi_payload_path() {
    for (case, attr) in [
        (
            "seams-clock-cfg-attr-path-no-spaces",
            "#[cfg_attr(target_os = \"linux\", path=\"clock_linux.rs\")]",
        ),
        (
            "seams-clock-cfg-attr-path-second-payload",
            "#[cfg_attr(target_os = \"linux\", doc = \"ok\", path = \"clock_linux.rs\")]",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.manifest_tail(
            "ironafs-rx-lab",
            "\n[[example]]\nname = \"clock_diagnostics\"\npath = \"../../examples/clock_diagnostics.rs\"\n",
        );
        fixture.root_file(
            "examples/clock_diagnostics.rs",
            &format!("{attr}\nmod platform;\nfn main() {{}}\n"),
        );
        fixture.root_file("examples/platform.rs", "pub fn ok() {}\n");
        fixture.root_file("examples/clock_linux.rs", "pub fn ok() {}\n");
        let error = run_fixture(case, &fixture).unwrap_err();
        assert!(
            error.to_string().contains(
                "examples/clock_diagnostics.rs:2: conditional or unsupported redirection of module `platform`"
            ),
            "{case}: {error}"
        );
    }
}

#[test]
fn cfg_import_and_super_glob_controls_pass() {
    let mut failures = Vec::new();
    for (case, source) in [
        (
            "seams-clock-control-cfg-import-device",
            "#[cfg(target_os = \"linux\")]\n\
             use ironafs_fuse::driver::Device;\n\
             pub struct D;\n\
             #[cfg(target_os = \"linux\")]\n\
             impl Device for D {}\n",
        ),
        (
            "seams-clock-control-cfg-import-crate-hook",
            "mod hook { pub trait Hook {} }\n\
             #[cfg(unix)]\n\
             use crate::hook::Hook;\n\
             pub struct Local;\n\
             #[cfg(unix)]\n\
             impl Hook for Local {}\n",
        ),
        (
            "seams-clock-control-super-glob-drop",
            "pub struct S;\n\
             mod inner {\n\
                 use super::*;\n\
                 pub struct D(S);\n\
                 impl Drop for D { fn drop(&mut self) {} }\n\
             }\n",
        ),
        (
            "seams-clock-control-cfg-import-std-io-glob",
            "#[cfg(unix)]\n\
             use std::io;\n\
             #[cfg(unix)]\n\
             use io::prelude::*;\n\
             pub struct Reader;\n\
             #[cfg(unix)]\n\
             impl io::Read for Reader {}\n",
        ),
    ] {
        let mut fixture = clean_clock_workspace();
        fixture.file("ironafs-rx-lab", "src/lib.rs", Some(source));
        if let Err(error) = run_fixture(case, &fixture) {
            failures.push(format!("{case}: {error}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
