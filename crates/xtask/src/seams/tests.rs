// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the seam checks on sources held in memory, and for the
//! self-test's planted cases.

use std::path::{Path, PathBuf};

use super::{Sampling, SourceFile, Violation, check, fixtures, renamed_dependencies, self_test};
use crate::metadata::Member;

const SAMPLING: &[Sampling] = &[Sampling {
    krate: "core-crate",
    path: "core_crate::time::deadline_after",
}];

fn core_file(source: &str) -> SourceFile {
    fixtures::core("core-crate", source).unwrap()
}

#[test]
fn function_inventory_ignores_bodyless_declarations() {
    let file = core_file("trait Clock { fn deadline_after(); } fn other() {}");
    assert!(super::definitions(&file.tokens, "deadline_after").is_empty());
}

const CONTROL: &str = "
#[expect(clippy::disallowed_methods, reason = \"the one sampling function\")]
pub fn deadline_after(clock: &dyn Clock, from: &Stamp, d: Duration) -> Result<Deadline, DeadlineError> {
    let now = clock.sample().map_err(DeadlineError::Clock)?;
    Deadline::boot_after(&now, from, d)
}
pub fn serve(clock: &dyn Clock, request: &Request, d: Duration) -> Result<Deadline, DeadlineError> {
    deadline_after(clock, &request.arrival, d)
}
";

#[test]
fn deadline_check_passes_the_control() {
    let file = core_file(CONTROL);
    assert_eq!(file.krate, "core-crate");
    assert_eq!(file.path, Path::new("src/time.rs"));
    assert!(!file.pure && !file.lib_root);
    assert_eq!(check(&[file], SAMPLING), []);
}

#[test]
fn deadline_check_refuses_the_same_sampling_function_in_another_crate() {
    let other = fixtures::core("other-crate", CONTROL).unwrap();
    let found = check(&[core_file(CONTROL), other], SAMPLING);

    assert!(
        matches!(
            found.as_slice(),
            [
                Violation::Allowance {
                    on: "another function",
                    ..
                },
                Violation::Outside {
                    name: "boot_after",
                    ..
                }
            ]
        ),
        "{found:?}"
    );
}

#[test]
fn deadline_check_refuses_a_constructor_outside_the_sampling_function() {
    let source = format!(
        "{CONTROL}\npub fn other(now: &Stamp, from: &Stamp, d: Duration) -> Result<Deadline, DeadlineError> {{ Deadline::awake_after(now, from, d) }}\n"
    );
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        matches!(
            found.as_slice(),
            [Violation::Outside {
                name: "awake_after",
                ..
            }]
        ),
        "{found:?}"
    );
}

#[test]
fn deadline_check_refuses_a_kept_now() {
    let source = CONTROL.replace(
        "Deadline::boot_after(&now, from, d)",
        "let kept = now; Deadline::boot_after(&kept, from, d)",
    );
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        found
            .iter()
            .any(|found| matches!(found, Violation::NowNotFresh { .. })),
        "{found:?}"
    );
    assert!(
        found.iter().all(|found| matches!(
            found,
            Violation::NowNotFresh { .. } | Violation::Reassigned { .. }
        )),
        "{found:?}"
    );
}

#[test]
fn deadline_check_refuses_a_fresh_from() {
    let source = CONTROL.replace("&request.arrival", "&clock.sample()?");
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        matches!(found.as_slice(), [Violation::BadFrom { .. }]),
        "{found:?}"
    );
}

#[test]
fn deadline_check_ignores_cfg_test_items() {
    let source = format!(
        "{CONTROL}\n#[cfg(test)]\nfn planted(now: &Stamp) {{ let _ = Deadline::boot_after(now, now, Duration::ZERO); }}\n"
    );
    assert_eq!(check(&[core_file(&source)], SAMPLING), []);
}

fn pure_file(krate: &str, path: &str, source: &str) -> SourceFile {
    fixtures::pure(krate, path, source).unwrap()
}

#[test]
fn pure_check_passes_definitions_and_root_reexports() {
    let files = [
        pure_file(
            "ironafs-time",
            "src/lib.rs",
            "mod seam;\npub use seam::{\n    Clock, ClockError,\n    Rng,\n};\n",
        ),
        pure_file(
            "ironafs-time",
            "src/seam.rs",
            "pub trait Clock: Send + Sync {\n    fn boot(&self) -> u64;\n}\npub trait Rng { fn fill(&self); }\n",
        ),
    ];
    let [root, seam] = &files;
    assert_eq!(root.krate, "ironafs-time");
    assert_eq!(root.path, Path::new("src/lib.rs"));
    assert_eq!(seam.krate, "ironafs-time");
    assert_eq!(seam.path, Path::new("src/seam.rs"));
    assert!(root.pure && root.lib_root);
    assert!(seam.pure && !seam.lib_root);
    assert_eq!(check(&files, SAMPLING), []);
}

#[test]
fn pure_check_refuses_a_seam_held_in_a_pure_crate() {
    let files = [pure_file(
        "ironafs-rx",
        "src/endpoint.rs",
        "pub fn tick(clock: &dyn ironafs_time::Clock) -> u64 { 0 }\n",
    )];
    let found = check(&files, SAMPLING);
    assert!(
        matches!(
            found.as_slice(),
            [Violation::SeamInPure { name: "Clock", .. }]
        ),
        "{found:?}"
    );
}

#[test]
fn pure_check_refuses_a_provided_method_on_a_seam() {
    let files = [pure_file(
        "ironafs-time",
        "src/seam.rs",
        "pub trait Clock {\n    fn boot(&self) -> u64;\n    fn twice(&self) -> u64 { self.boot() }\n}\n",
    )];
    let found = check(&files, SAMPLING);
    assert!(
        matches!(
            found.as_slice(),
            [Violation::ProvidedMethod { name: "Clock", .. }]
        ),
        "{found:?}"
    );
}

#[test]
fn self_test_catches_every_planted_case() {
    let mut output = Vec::new();
    self_test::run(&mut output).unwrap();
    let report = String::from_utf8(output).unwrap();
    assert!(report.contains("check-seams --self-test:"), "{report}");
}

#[test]
fn mount_pause_keeps_its_deadline() {
    let mut output = Vec::new();
    self_test::mount_pause_keeps_its_deadline(&mut output).unwrap();
    let report = String::from_utf8(output).unwrap();
    assert!(
        report.contains("mount_pause_keeps_its_deadline:"),
        "{report}"
    );
}

#[test]
fn pure_check_refuses_a_seam_through_an_uppercase_crate_alias() {
    let files = [pure_file(
        "ironafs-rx",
        "src/endpoint.rs",
        "use ironafs_time as Time;\npub fn tick(clock: &dyn Time::Clock) -> u64 { 0 }\n",
    )];
    let found = check(&files, SAMPLING);
    assert!(
        found
            .iter()
            .any(|found| matches!(found, Violation::SeamInPure { name: "Clock", .. })),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|found| matches!(found, Violation::HomeImport { .. })),
        "{found:?}"
    );
}

#[test]
fn pure_check_passes_a_declared_variant_and_self() {
    let files = [pure_file(
        "ironafs-time",
        "src/wait.rs",
        "pub enum DeadlineError { Clock(u8), Overflow }\n\
         impl DeadlineError {\n\
             fn failed() -> Self { Self::Clock(0) }\n\
             fn code(&self) -> u8 { match self { Self::Clock(code) => *code, Self::Overflow => 0 } }\n\
         }\n",
    )];
    assert_eq!(check(&files, SAMPLING), []);
}

#[test]
fn pure_check_passes_a_declared_variant_after_const_default_braces() {
    let files = [pure_file(
        "ironafs-time",
        "src/wait.rs",
        "pub enum E<const N: usize = { 1 }> { Clock([u8; N]) }\n\
         impl<const N: usize> E<N> {\n\
             fn failed() -> Self { Self::Clock([0; N]) }\n\
             fn len(&self) -> usize { match self { Self::Clock(bytes) => bytes.len() } }\n\
         }\n",
    )];
    assert_eq!(check(&files, SAMPLING), []);
}

#[test]
fn pure_check_refuses_a_seam_name_in_enum_const_default_braces() {
    let files = [pure_file(
        "ironafs-time",
        "src/wait.rs",
        "pub enum E<const N: usize = { Clock::SIZE }> { Other([u8; N]) }\n",
    )];
    let found = check(&files, SAMPLING);
    assert!(
        matches!(
            found.as_slice(),
            [Violation::SeamInPure {
                name: "Clock",
                line: 1,
                ..
            }]
        ),
        "{found:?}"
    );
}

#[test]
fn pure_check_refuses_a_variant_path_other_than_self_even_through_its_enum() {
    // A path is not resolved by name: only the declaration and `Self::`
    // are exempt.
    let files = [pure_file(
        "ironafs-time",
        "src/wait.rs",
        "pub enum DeadlineError { Clock(u8), Overflow }\n\
         pub fn failed() -> DeadlineError { DeadlineError::Clock(0) }\n",
    )];
    let found = check(&files, SAMPLING);
    assert!(
        matches!(
            found.as_slice(),
            [Violation::SeamInPure {
                name: "Clock",
                line: 2,
                ..
            }]
        ),
        "{found:?}"
    );
}

#[test]
fn pure_check_refuses_a_variant_path_through_an_enum_without_that_variant() {
    let files = [pure_file(
        "ironafs-rx",
        "src/endpoint.rs",
        "pub enum Time { Other }\npub fn tick(clock: &dyn Time::Clock) {}\n",
    )];
    let found = check(&files, SAMPLING);
    assert!(
        matches!(
            found.as_slice(),
            [Violation::SeamInPure { name: "Clock", .. }]
        ),
        "{found:?}"
    );
}

#[test]
fn deadline_check_refuses_a_parameter_named_now() {
    let source = CONTROL
        .replace(
            "pub fn deadline_after(clock: &dyn Clock, from",
            "pub fn deadline_after(clock: &dyn Clock, now: &Stamp, from",
        )
        .replace(
            "    let now = clock.sample().map_err(DeadlineError::Clock)?;\n    Deadline::boot_after(&now, from, d)",
            "    let built = Deadline::boot_after(&now, from, d);\n    let now = clock.sample().map_err(DeadlineError::Clock)?;\n    built",
       )
        .replace("deadline_after(clock, &request.arrival, d)", "deadline_after(clock, &kept, &request.arrival, d)");
    let found = check(&[core_file(&source)], SAMPLING);
    // The constructor runs before the fresh sample is bound.
    assert!(
        found
            .iter()
            .any(|found| matches!(found, Violation::NowNotFresh { .. })),
        "{found:?}"
    );
    assert!(
        found.iter().all(|found| matches!(
            found,
            Violation::Reassigned { .. } | Violation::NowNotFresh { .. }
        )),
        "{found:?}"
    );
}

#[test]
fn deadline_check_refuses_a_shadowing_pattern_binding() {
    let source = CONTROL.replace(
        "    Deadline::boot_after(&now, from, d)",
        "    if let Some(now) = kept { return Deadline::boot_after(&now, from, d); }\n    Deadline::boot_after(&now, from, d)",
    );
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        matches!(found.as_slice(), [Violation::Reassigned { .. }, ..]),
        "{found:?}"
    );
}

#[test]
fn deadline_check_refuses_a_from_other_than_the_parameter() {
    let source = CONTROL
        .replace(
            "from: &Stamp, d: Duration)",
            "from: &Stamp, d: Duration, forged: &Stamp)",
        )
        .replace(
            "Deadline::boot_after(&now, from, d)",
            "Deadline::boot_after(&now, forged, d)",
        )
        .replace(
            "&request.arrival, d)",
            "&request.arrival, d, &request.arrival)",
        );
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        matches!(found.as_slice(), [Violation::NotFromParameter { .. }]),
        "{found:?}"
    );
}

#[test]
fn deadline_check_covers_ironafs_time_outside_the_two_definitions() {
    let definitions = "impl Deadline {\n    pub fn boot_after(now: &Stamp, from: &Stamp, d: Duration) -> Result<Self, DeadlineError> { todo() }\n    pub fn awake_after(now: &Stamp, from: &Stamp, d: Duration) -> Result<Self, DeadlineError> { todo() }\n}\n";
    let time = |source: &str| pure_file("ironafs-time", "src/wait.rs", source);
    assert_eq!(check(&[time(definitions)], SAMPLING), []);
    let helper = format!(
        "{definitions}pub fn deadline(now: &Stamp, from: &Stamp, d: Duration) -> Result<Deadline, DeadlineError> {{ Deadline::boot_after(now, from, d) }}\n"
    );
    let found = check(&[time(&helper)], SAMPLING);
    assert!(
        matches!(
            found.as_slice(),
            [Violation::Outside {
                name: "boot_after",
                ..
            }]
        ),
        "{found:?}"
    );
}

#[test]
fn seams_check_refuses_a_path_attribute() {
    let source = format!("{CONTROL}\n#[path = \"../elsewhere.rs\"]\nmod elsewhere;\n");
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        matches!(found.as_slice(), [Violation::PathAttribute { .. }]),
        "{found:?}"
    );
}

fn time_error_enum() -> SourceFile {
    fixtures::time_error_enum().unwrap()
}

#[test]
fn pure_check_refuses_a_rooted_path_through_an_enum_named_like_a_home_crate() {
    let files = [pure_file(
        "ironafs-rx",
        "src/endpoint.rs",
        "pub enum ironafs_time { Clock }\npub fn tick(clock: &dyn ::ironafs_time::Clock) {}\n",
    )];
    let found = check(&files, SAMPLING);
    assert!(
        found.iter().any(|found| matches!(
            found,
            Violation::SeamInPure {
                name: "Clock",
                line: 2,
                ..
            }
        )),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|found| matches!(found, Violation::HomeShadow { line: 1, .. })),
        "{found:?}"
    );
}

#[test]
fn pure_check_refuses_a_home_enum_path_that_is_not_imported() {
    // The name could be a renamed dependency, not the enum.
    let error = time_error_enum();
    assert_eq!(error.krate, "ironafs-time");
    assert_eq!(error.path, Path::new("src/wait.rs"));
    assert!(error.pure && !error.lib_root);
    let names: Vec<_> = error
        .tokens
        .iter()
        .filter_map(|token| crate::rust_source::ident(Some(token)))
        .collect();
    assert_eq!(
        names,
        ["pub", "enum", "DeadlineError", "Clock", "u8", "Overflow"]
    );
    let files = [
        error,
        pure_file(
            "ironafs-rx",
            "src/endpoint.rs",
            "pub fn tick(clock: &dyn DeadlineError::Clock) {}\n",
        ),
    ];
    let found = check(&files, SAMPLING);
    assert!(
        matches!(
            found.as_slice(),
            [Violation::SeamInPure {
                name: "Clock",
                line: 1,
                ..
            }]
        ),
        "{found:?}"
    );
}

#[test]
fn pure_check_refuses_a_home_enum_variant_imported_or_by_full_path() {
    let files = [
        time_error_enum(),
        pure_file(
            "ironafs-rx",
            "src/endpoint.rs",
            "use ironafs_time::{DeadlineError, Stamp};\n\
             pub fn failed() -> DeadlineError { DeadlineError::Clock(0) }\n\
             pub fn also() -> ironafs_time::DeadlineError { ironafs_time::DeadlineError::Clock(1) }\n",
        ),
    ];
    let found = check(&files, SAMPLING);
    let lines: Vec<usize> = found
        .iter()
        .map(|found| match found {
            Violation::SeamInPure {
                name: "Clock",
                line,
                ..
            } => *line,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(lines, [2, 3]);
}

fn member(name: &str, renamed: &[&str]) -> Member {
    Member {
        name: name.into(),
        id: name.into(),
        dir: PathBuf::from(format!("/w/crates/{name}")),
        lib_root: None,
        targets: Vec::new(),
        target_kinds: vec!["lib".into()],
        editions: vec!["2024".into()],
        build_script: None,
        renamed: renamed.iter().map(|name| (*name).into()).collect(),
    }
}

#[test]
fn renamed_dependency_of_a_pure_crate_is_refused_from_the_resolved_graph() {
    // Whatever the manifest's spelling (inline, quoted or dotted key, or
    // inherited from the workspace table), cargo resolves the rename.
    let found = renamed_dependencies(&[
        member("ironafs-rx", &["DeadlineError"]),
        member("xtask", &["renamed_but_not_pure"]),
        member("ironafs-cache", &[]),
    ]);
    assert_eq!(
        found,
        [Violation::RenamedDependency {
            krate: "ironafs-rx".into(),
            name: "DeadlineError".into()
        }]
    );
}

#[test]
fn seams_check_refuses_a_path_inside_cfg_attr() {
    let source = format!("{CONTROL}\n#[cfg_attr(all(), path = \"tests.rs\")]\nmod hidden;\n");
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        matches!(found.as_slice(), [Violation::PathAttribute { .. }]),
        "{found:?}"
    );
}

#[test]
fn seams_check_refuses_an_include_macro() {
    let source = format!("{CONTROL}\ninclude!(\"../generated.rs\");\n");
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        matches!(found.as_slice(), [Violation::IncludeMacro { .. }]),
        "{found:?}"
    );
}

#[test]
fn seams_check_keeps_the_include_line_after_a_test_item() {
    let source = "#[cfg(test)]\nfn excluded() { include!(\"excluded.rs\"); }\n\ninclude!(\"retained.rs\");\n";
    let found = check(&[core_file(source)], &[]);
    assert_eq!(
        found,
        [Violation::IncludeMacro {
            file: PathBuf::from("src/time.rs"),
            line: 4,
        }]
    );
    assert_eq!(
        found[0].to_string(),
        "src/time.rs:4: `include` is named: `include!` brings in source from a file the walk does not read as what it is, and a `use` can rename it"
    );
}

#[test]
fn deadline_check_locates_a_closure_and_nested_function() {
    let source = CONTROL.replace(
        "    Deadline::boot_after",
        "    let identity = |value| value;\n    fn nested() {}\n    Deadline::boot_after",
    );
    let file = PathBuf::from("src/time.rs");
    assert_eq!(
        check(&[core_file(&source)], SAMPLING),
        [
            Violation::Hides {
                file: file.clone(),
                line: 5,
                what: "a closure (or a `|`)",
            },
            Violation::Hides {
                file,
                line: 6,
                what: "a nested function",
            },
        ]
    );
}

#[test]
fn deadline_check_refuses_a_sample_from_a_parameter_that_is_not_the_clock() {
    let source = CONTROL
        .replace(
            "pub fn deadline_after(clock: &dyn Clock, from",
            "pub fn deadline_after(clock: &dyn Clock, fake: &Fake, from",
        )
        .replace("let now = clock.sample()", "let now = fake.sample()")
        .replace(
            "deadline_after(clock, &request.arrival",
            "deadline_after(clock, &fake, &request.arrival",
        );
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        found
            .iter()
            .any(|found| matches!(found, Violation::NoFreshSample { .. })),
        "{found:?}"
    );
}

#[test]
fn pure_check_passes_the_real_production_rng() {
    // The production `Rng` of 5.2, point 3, as `ironafs-crypto` writes it.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap();
    let files = [
        pure_file(
            "ironafs-crypto",
            "src/lib.rs",
            &read("ironafs-crypto/src/lib.rs"),
        ),
        pure_file(
            "ironafs-crypto",
            "src/random.rs",
            &read("ironafs-crypto/src/random.rs"),
        ),
    ];
    assert_eq!(check(&files, SAMPLING), []);
}

#[test]
fn workspace_check_reports_exact_written_implementations() {
    let dir = crate::fixture::test_dir("seam-census-self-test").unwrap();
    let mut output = Vec::new();
    let result = super::census::self_test::run(&dir, &mut output);
    crate::fixture::remove_dir(&dir).unwrap();
    result.unwrap();
}

use super::census::self_test::{
    census_fixture, census_output, census_report_only, implementation_rows,
};

#[test]
fn census_resolves_direct_crate_imports() {
    let output = census_with_library(
        "seam-census-crate-imports",
        "pub mod aliased {\n\
         use ironafs_time as timing;\n\
         pub struct Aliased;\n\
         impl timing::Clock for Aliased {}\n\
         }\n\
         pub mod bare {\n\
         use ironafs_time;\n\
         pub struct Bare;\n\
         impl ironafs_time::Clock for Bare {}\n\
         }\n",
    );
    assert_eq!(
        implementation_rows(&output),
        [
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::aliased | impl timing::Clock for Aliased | crates/ironafs-test-support/src/lib.rs:4",
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::bare | impl ironafs_time::Clock for Bare | crates/ironafs-test-support/src/lib.rs:9",
            "check-seams: implementation ironafs-time::Clock | ironafs-time | test:double | crate | impl Clock for Double | crates/ironafs-time/tests/double.rs:3",
        ],
        "{output}"
    );
    assert!(output.contains("check-seams: written-source census resolved"));
}

#[test]
fn census_resolves_bare_crate_import_in_a_block() {
    let output = census_with_library(
        "seam-census-block-crate-import",
        "pub fn local() {\n\
         use ironafs_time;\n\
         struct Local;\n\
         impl ironafs_time::Clock for Local {}\n\
         }\n",
    );
    assert!(
        implementation_rows(&output).contains(
            &"check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::{line 1} | impl ironafs_time::Clock for Local | crates/ironafs-test-support/src/lib.rs:4"
        ),
        "{output}"
    );
    assert!(output.contains("check-seams: written-source census resolved"));
}

#[test]
fn census_resolves_direct_explicit_crate_import() {
    let output = census_with_library_by(
        "seam-census-explicit-crate-import",
        "pub mod direct {\n\
         mod ironafs_time { pub trait Clock {} }\n\
         use ::ironafs_time::Clock;\n\
         pub struct Direct;\n\
         impl Clock for Direct {}\n\
         }\n\
         pub mod grouped {\n\
         use ::ironafs_time::{Clock};\n\
         pub struct Grouped;\n\
         impl Clock for Grouped {}\n\
         }\n\
         pub mod renamed {\n\
         use ::ironafs_time::Clock as Timing;\n\
         pub struct Renamed;\n\
         impl Timing for Renamed {}\n\
         }\n\
         pub mod conditional {\n\
         #[cfg(all())] use ::ironafs_time::Clock;\n\
         pub struct Conditional;\n\
         impl Clock for Conditional {}\n\
         }\n\
         #[cfg(all())] pub mod inherited {\n\
         use ::ironafs_time::Clock;\n\
         pub struct Inherited;\n\
         impl Clock for Inherited {}\n\
         }\n",
        census_report_only,
    );
    assert_eq!(
        implementation_rows(&output),
        [
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::direct | impl Clock for Direct | crates/ironafs-test-support/src/lib.rs:5",
            "check-seams: implementation ironafs-time::Clock | ironafs-time | test:double | crate | impl Clock for Double | crates/ironafs-time/tests/double.rs:3",
        ],
        "{output}"
    );
    for implementation in [
        "Clock for Grouped",
        "Timing for Renamed",
        "Clock for Conditional",
        "Clock for Inherited",
    ] {
        assert!(
            output.contains(&format!("cannot bind trait in impl {implementation}")),
            "{output}"
        );
    }
    assert!(output.contains("check-seams: written-source census incomplete"));
}

#[test]
fn census_distinguishes_written_rows_from_unresolved_source() {
    let dir = crate::fixture::test_dir("seam-census-scopes").unwrap();
    let result = (|| -> Result<_, crate::Error> {
        let mut fixture = census_fixture();
        fixture.file(
            "ironafs-test-support",
            "src/lib.rs",
            Some(
                "#[cfg(test)] mod unit;\n\
                 mod inline { #![cfg(test)]\n\
                 struct Wrap<T>(T);\n\
                 impl<T> ::ironafs_time::Clock for Wrap<T> where T: Copy {}\n\
                 }\n\
                 mod local {\n\
                 trait Clock {}\n\
                 struct Wrong;\n\
                 impl Clock for Wrong {}\n\
                 impl Wrong {}\n\
                 }\n\
                 /// impl Clock for Documented {}\n\
                 const TEXT: &str = \"impl Clock for StringOnly {}\";\n\
                 macro_rules! make { ($seam:path, $name:ident) => {\n\
                 struct $name; impl $seam for $name {}\n\
                 }; }\n\
                 use ironafs_time::Clock as Timing;\n\
                 make!(Timing, Made);\n\
                 struct Renamed; impl Timing for Renamed {}\n\
                 #[cfg(test)] fn block() { if !(false) {} }\n\
                 mod helper { macro_rules! custom { ($seam:path, $name:ident) => { struct $name; impl $seam for $name {} }; } pub(crate) use custom as assert; }\n\
                 fn custom() { helper::assert!(Timing, Generated); }\n",
            ),
        );
        fixture.file(
            "ironafs-test-support",
            "src/unit.rs",
            Some("use ironafs_time::Clock;\nstruct Unit;\nimpl Clock for Unit {}\n"),
        );
        fixture.file(
            "ironafs-test-support",
            "src/orphan.rs",
            Some("use ironafs_time::Clock;\nstruct Orphan;\nimpl Clock for Orphan {}\n"),
        );
        fixture.file(
            "ironafs-test-support",
            "tests/root.rs",
            Some("#[path = \"support/actual.rs\"] mod redirected;\n"),
        );
        fixture.file(
            "ironafs-test-support",
            "tests/support/actual.rs",
            Some("struct Redirect;\nimpl ironafs_time::Clock for Redirect {}\n"),
        );
        let workspace = fixture.load(&dir, super::CHECK, "written and unresolved source")?;
        census_report_only(&workspace)
    })();
    crate::fixture::remove_dir(&dir).unwrap();
    let output = result.unwrap();
    assert_eq!(
        implementation_rows(&output),
        [
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::inline | impl<T> ::ironafs_time::Clock for Wrap<T> where T: Copy | crates/ironafs-test-support/src/lib.rs:4 | cfg(test)",
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::unit | impl Clock for Unit | crates/ironafs-test-support/src/unit.rs:3 | cfg(test)",
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | test:root | crate::redirected | impl ironafs_time::Clock for Redirect | crates/ironafs-test-support/tests/support/actual.rs:2",
            "check-seams: implementation ironafs-time::Clock | ironafs-time | test:double | crate | impl Clock for Double | crates/ironafs-time/tests/double.rs:3",
        ]
    );
    assert!(output.contains("check-seams: written-source census incomplete"));
    assert!(output.contains("crates/ironafs-test-support/src/orphan.rs:1 | unlinked"));
    assert!(
        output.contains("crates/ironafs-test-support/src/lib.rs:18 | unexpanded item macro make!")
    );
    assert!(output.contains(
        "crates/ironafs-test-support/src/lib.rs:19 | cannot bind trait in impl Timing for Renamed"
    ));
    assert!(!output.contains("if!"));
    assert!(output.contains(
        "crates/ironafs-test-support/src/lib.rs:22 | unexpanded macro in a block assert!"
    ));
}

#[test]
fn census_keeps_cfg_on_qualified_functions() {
    let output = census_with_library(
        "seam-census-qualified-functions",
        "#[cfg(all())]\n\
         pub(crate) const unsafe extern \"C\" fn combined() {\n\
         struct Combined;\n\
         impl ironafs_time::Clock for Combined {}\n\
         }\n\
         #[cfg_attr(test, allow(dead_code))]\n\
         pub async fn asynchronous() {\n\
         struct Async;\n\
         impl ironafs_time::Clock for Async {}\n\
         }\n\
         #[cfg(all())]\n\
         extern fn implicit_abi() {\n\
         struct Implicit;\n\
         impl ironafs_time::Clock for Implicit {}\n\
         }\n",
    );
    assert_eq!(
        implementation_rows(&output)
            .into_iter()
            .filter(|row| row.contains(" | ironafs-test-support | "))
            .collect::<Vec<_>>(),
        [
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::{line 12} | impl ironafs_time::Clock for Implicit | crates/ironafs-test-support/src/lib.rs:14 | cfg(all())",
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::{line 2} | impl ironafs_time::Clock for Combined | crates/ironafs-test-support/src/lib.rs:4 | cfg(all())",
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::{line 7} | impl ironafs_time::Clock for Async | crates/ironafs-test-support/src/lib.rs:9 | cfg_attr(test,allow(dead_code))",
        ],
        "{output}"
    );
    assert!(
        output.contains("crates/ironafs-test-support/src/lib.rs:6 | unresolved attribute cfg_attr")
    );
}

#[test]
fn census_resolves_super_from_a_module_in_nested_blocks() {
    let output = census_with_library(
        "seam-census-local-module",
        "mod outer {\n\
         use ironafs_time::Clock;\n\
         fn define() {\n\
         {\n\
         mod local {\n\
         struct Local;\n\
         impl super::Clock for Local {}\n\
         }\n\
         }\n\
         }\n\
         }\n",
    );
    assert!(
        implementation_rows(&output).contains(
            &"check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate::outer::local::{line 3}::{line 4} | impl super::Clock for Local | crates/ironafs-test-support/src/lib.rs:7"
        ),
        "{output}"
    );
}

fn census_with_library(case: &'static str, source: &str) -> String {
    census_with_library_by(case, source, census_output)
}

fn census_with_library_by(
    case: &'static str,
    source: &str,
    run: fn(&crate::metadata::Workspace) -> Result<String, crate::Error>,
) -> String {
    let mut fixture = census_fixture();
    fixture.file("ironafs-test-support", "src/lib.rs", Some(source));
    super::run_fixture_by(case, &fixture, run).unwrap()
}

#[test]
fn census_reports_malformed_needed_source_without_a_partial_inventory() {
    let dir = crate::fixture::test_dir("seam-census-inputs").unwrap();
    let result = (|| -> Result<_, crate::Error> {
        let mut fixture = census_fixture();
        fixture.file(
            "ironafs-test-support",
            "tests/another.rs",
            Some("mod sibling;\n"),
        );
        fixture.file(
            "ironafs-test-support",
            "tests/sibling.rs",
            Some("struct Good;\n"),
        );
        let workspace = fixture.load(&dir, super::CHECK, "malformed source")?;
        let file = workspace
            .root
            .join("crates/ironafs-test-support/tests/sibling.rs");
        let original = census_output(&workspace)?;
        std::fs::write(&file, [0xff]).unwrap();
        let mut output = Vec::new();
        let invalid = super::run_workspace(&workspace, &mut output).unwrap_err();
        assert!(
            invalid
                .to_string()
                .contains("tests/sibling.rs: not readable as Rust: not UTF-8")
        );
        assert_eq!(output, [] as [u8; 0]);

        std::fs::write(&file, "fn wrong() { let broken = (1]; }\n").unwrap();
        let unbalanced = census_output(&workspace).unwrap_err();
        assert!(
            unbalanced
                .to_string()
                .contains("tests/sibling.rs:1: mismatched delimiter")
        );

        std::fs::remove_file(&file).unwrap();
        let absent = census_output(&workspace).unwrap_err();
        assert!(absent.to_string().contains("tests/sibling.rs"));
        crate::fixture::write_file(&file, "struct Good;\n")?;
        assert_eq!(census_output(&workspace)?, original);
        Ok(())
    })();
    crate::fixture::remove_dir(&dir).unwrap();
    result.unwrap();
}

#[test]
fn census_keeps_an_impl_with_a_braced_match_in_its_generics() {
    let output = census_with_library(
        "seam-census-braced-match",
        "pub struct S<const N: usize, T>(T);\n\
         impl ironafs_time::Clock for S<{ match 0 { _ => 1 } }, u8> {}\n",
    );
    assert_eq!(
        implementation_rows(&output)
            .into_iter()
            .filter(|row| row.contains(" | ironafs-test-support | "))
            .collect::<Vec<_>>(),
        [
            "check-seams: implementation ironafs-time::Clock | ironafs-test-support | lib:ironafs_test_support | crate | impl ironafs_time::Clock for S<{ match 0 { _ => 1 } }, u8> | crates/ironafs-test-support/src/lib.rs:2"
        ],
        "{output}"
    );
}

#[test]
fn closing_gives_fixed_endpoints_on_the_forms_seams_reads() {
    let source = "f(a, g(b, [c, {d, e}]), h) { m!(x); [y] }";
    let tokens = crate::rust_source::tokens(source).unwrap();
    // Each opener and the index of its closer, written out.
    let found: Vec<(usize, Option<usize>)> = (0..tokens.len())
        .filter(|at| {
            matches!(
                crate::rust_source::punct(tokens.get(*at)),
                Some('(' | '[' | '{')
            )
        })
        .map(|at| (at, crate::rust_source::closing(&tokens, at)))
        .collect();
    assert_eq!(
        found,
        [
            (1, Some(20)),
            (5, Some(17)),
            (8, Some(16)),
            (11, Some(15)),
            (21, Some(31)),
            (24, Some(26)),
            (28, Some(30)),
        ]
    );
    // An unclosed opener, and crossed delimiters, have no closer.
    let unclosed = crate::rust_source::tokens("( ( unclosed").unwrap();
    assert_eq!(crate::rust_source::closing(&unclosed, 0), None);
    let crossed = crate::rust_source::tokens("f( [ ) ]").unwrap();
    assert_eq!(crate::rust_source::closing(&crossed, 1), None);
}

#[test]
fn test_items_keep_their_recorded_result_for_each_gate_form() {
    let kept = |source: &str| -> String {
        super::without_test_items(crate::rust_source::tokens(source).unwrap())
            .iter()
            .map(spelt)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let keep = "fn keep ( ) { }";
    for (source, expected) in [
        ("#[cfg(test)] mod tests;\nfn keep() {}", keep.to_owned()),
        ("#![cfg(test)]\nfn keep() {}", String::new()),
        ("#[r#cfg(test)] mod tests;\nfn keep() {}", keep.to_owned()),
        ("#[cfg(r#test)] mod tests;\nfn keep() {}", keep.to_owned()),
        (
            "#[cfg(any(test))] mod tests;\nfn keep() {}",
            format!("# [ cfg ( any ( test ) ) ] mod tests ; {keep}"),
        ),
        (
            "#[cfg(any(test, feature = \"x\"))] mod tests;\nfn keep() {}",
            format!("# [ cfg ( any ( test , feature = ) ) ] mod tests ; {keep}"),
        ),
        (
            "mod m { #![cfg(test)] fn gone() {} }\nfn keep() {}",
            format!("mod m {{ # ! [ cfg ( test ) ] fn gone ( ) {{ }} }} {keep}"),
        ),
        ("#[cfg(test)] pub mod tests;\nfn keep() {}", keep.to_owned()),
        (
            "#[allow(x)] #[cfg(test)] mod tests;\nfn keep() {}",
            format!("# [ allow ( x ) ] {keep}"),
        ),
        (
            "#[cfg(test)] #[allow(x)] mod tests;\nfn keep() {}",
            keep.to_owned(),
        ),
        ("#![cfg(test)] mod tests;\nfn keep() {}", String::new()),
        ("#[cfg(test)] mod tests {}\nfn keep() {}", keep.to_owned()),
    ] {
        assert_eq!(kept(source), expected, "{source}");
    }
}

// The lists of a sampling function and its calls (#170). Each helper
// gives a list's items written out, or why it cannot be split.

/// A token written out.
fn spelt(token: &crate::rust_source::Token) -> String {
    use crate::rust_source::TokenKind;
    match &token.kind {
        TokenKind::Ident(word) => word.clone(),
        TokenKind::PathSep => "::".to_owned(),
        TokenKind::Punct(c) => c.to_string(),
        TokenKind::Str(text) => format!("{text:?}"),
        TokenKind::CStr(text) => format!("c{text:?}"),
        TokenKind::Lifetime => "'_".to_owned(),
    }
}

/// The items of the first parenthesized list of `tokens`.
fn split_first(
    tokens: &[crate::rust_source::Token],
    list: super::List,
) -> Result<Vec<String>, &'static str> {
    let open = tokens
        .iter()
        .position(|token| crate::rust_source::punct(Some(token)) == Some('('))
        .unwrap();
    let close = crate::rust_source::closing(tokens, open).unwrap();
    super::split_list(tokens, open, close, list).map(|items| {
        items
            .iter()
            .map(|item| {
                let (start, end) = item.range;
                tokens[start..end]
                    .iter()
                    .map(spelt)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    })
}

fn params(source: &str) -> Result<Vec<String>, &'static str> {
    split_first(
        &crate::rust_source::tokens(&format!("fn f({source})")).unwrap(),
        super::List::Parameters,
    )
}

fn args(source: &str) -> Result<Vec<String>, &'static str> {
    split_first(
        &crate::rust_source::tokens(&format!("f({source})")).unwrap(),
        super::List::Arguments,
    )
}

/// The items written out, as the expected side of a split.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the expected side of a split, compared with its result"
)]
fn items(written: &[&str]) -> Result<Vec<String>, &'static str> {
    Ok(written.iter().map(|item| (*item).to_owned()).collect())
}

#[test]
fn split_list_crosses_a_nested_group_through_closing_with_exact_ranges() {
    let tokens = crate::rust_source::tokens("f(a, g(b, [c, {d, e}]), h)").unwrap();
    let close = crate::rust_source::closing(&tokens, 1).unwrap();
    assert_eq!(close, 20);
    let ranges: Vec<(usize, usize)> = super::split_list(&tokens, 1, close, super::List::Arguments)
        .unwrap()
        .iter()
        .map(|item| item.range)
        .collect();
    assert_eq!(ranges, [(2, 3), (4, 18), (19, 20)]);
}

#[test]
fn split_list_keeps_an_arrow_in_a_parameter_type() {
    assert_eq!(
        params("clock: &dyn Clock, p: Pair<fn() -> u32, u32>, from: &Stamp, d: Duration"),
        items(&[
            "clock : & dyn Clock",
            "p : Pair < fn ( ) - > u32 , u32 >",
            "from : & Stamp",
            "d : Duration"
        ])
    );
}

#[test]
fn split_list_keeps_a_const_generic_block_in_a_parameter_type() {
    assert_eq!(
        params("clock: &dyn Clock, a: Arr<{ N > 1 }, u8>, from: &Stamp"),
        items(&[
            "clock : & dyn Clock",
            "a : Arr < { N > 1 } , u8 >",
            "from : & Stamp"
        ])
    );
}

#[test]
fn split_list_reads_comparisons_as_operators() {
    assert_eq!(
        args("clock, a < b, c > e, &request.arrival, d"),
        items(&["clock", "a < b", "c > e", "& request . arrival", "d"])
    );
}

#[test]
fn split_list_reads_shifts_and_their_assignments_as_operators() {
    assert_eq!(
        args("clock, a << b, &request.arrival, d"),
        items(&["clock", "a < < b", "& request . arrival", "d"])
    );
    assert_eq!(
        args("clock, a <<= b, &request.arrival, d"),
        items(&["clock", "a < < = b", "& request . arrival", "d"])
    );
    assert_eq!(
        args("clock, a >> b, a >>= b, &request.arrival, d"),
        items(&["clock", "a > > b", "a > > = b", "& request . arrival", "d"])
    );
    assert_eq!(
        args("clock, a <= b, a >= b, &request.arrival, d"),
        items(&["clock", "a < = b", "a > = b", "& request . arrival", "d"])
    );
}

#[test]
fn split_list_reads_a_comparison_with_a_qualified_path() {
    assert_eq!(
        args("clock, a < <Pair<A, B> as X>::C, &request.arrival, d"),
        items(&[
            "clock",
            "a < < Pair < A , B > as X > :: C",
            "& request . arrival",
            "d"
        ])
    );
}

#[test]
fn split_list_keeps_a_turbofish_with_an_arrow_and_a_comma() {
    assert_eq!(
        args("clock, make::<fn() -> u32, u8>(), &request.arrival, d"),
        items(&[
            "clock",
            "make :: < fn ( ) - > u32 , u8 > ( )",
            "& request . arrival",
            "d"
        ])
    );
}

#[test]
fn split_list_keeps_balanced_turbofishes() {
    assert_eq!(
        args("clock, x.collect::<HashMap<K, V>>(), Vec::<u8>::with_capacity(n), &request.arrival"),
        items(&[
            "clock",
            "x . collect :: < HashMap < K , V > > ( )",
            "Vec :: < u8 > :: with_capacity ( n )",
            "& request . arrival"
        ])
    );
}

#[test]
fn split_list_keeps_a_qualified_path() {
    assert_eq!(
        args("clock, <Pair<A, B> as Trait>::value(), &request.arrival, d"),
        items(&[
            "clock",
            "< Pair < A , B > as Trait > :: value ( )",
            "& request . arrival",
            "d"
        ])
    );
}

#[test]
fn split_list_keeps_a_closure_s_parameters() {
    assert_eq!(
        args("clock, |a, b| a + b, &request.arrival, d"),
        items(&["clock", "| a , b | a + b", "& request . arrival", "d"])
    );
    assert_eq!(
        args("clock, move |a, b| a + b, &request.arrival, d"),
        items(&["clock", "move | a , b | a + b", "& request . arrival", "d"])
    );
}

#[test]
fn split_list_keeps_a_closure_with_a_generic_return_type() {
    assert_eq!(
        args("clock, |a, b| -> Pair<A, B> { Pair(a, b) }, &request.arrival, d"),
        items(&[
            "clock",
            "| a , b | - > Pair < A , B > { Pair ( a , b ) }",
            "& request . arrival",
            "d"
        ])
    );
}

#[test]
fn split_list_reads_operators_after_a_dropped_literal() {
    assert_eq!(
        args("clock, 'a' < c, e > 'b', &request.arrival, d"),
        items(&["clock", "< c", "e >", "& request . arrival", "d"])
    );
    assert_eq!(
        args("clock, b'a' | x, y | z, &request.arrival, d"),
        items(&["clock", "| x", "y | z", "& request . arrival", "d"])
    );
}

/// A source read as the workspace walk reads it: strings kept by the
/// reader, then dropped by `workspace_tokens`.
fn workspace_read(case: &'static str, source: &str) -> Vec<crate::rust_source::Token> {
    let dir = crate::fixture::test_dir(case).unwrap();
    let file = dir.join("lib.rs");
    std::fs::write(&file, source).unwrap();
    let read = super::census::Source::read(&file).unwrap().unwrap();
    crate::fixture::remove_dir(&dir).unwrap();
    super::workspace_tokens(&read)
}

#[test]
fn split_list_reads_string_comparisons_through_both_readers() {
    for (case, source, expected) in [
        (
            "seams-string-compare",
            "f(clock, \"a\" < c, &request.arrival, d)",
            items(&["clock", "< c", "& request . arrival", "d"]),
        ),
        (
            "seams-string-or",
            "f(clock, \"a\" | x, y | z, &request.arrival, d)",
            items(&["clock", "| x", "y | z", "& request . arrival", "d"]),
        ),
    ] {
        let fixture = crate::rust_source::tokens(source).unwrap();
        assert_eq!(
            split_first(&fixture, super::List::Arguments),
            expected,
            "{source}, as a fixture is read"
        );
        let walked = workspace_read(case, source);
        assert_eq!(
            split_first(&walked, super::List::Arguments),
            expected,
            "{source}, as the workspace walk reads it"
        );
    }
}

#[test]
fn split_list_reads_a_logical_or_as_an_operator() {
    assert_eq!(
        args("clock, a || b, &request.arrival, d"),
        items(&["clock", "a | | b", "& request . arrival", "d"])
    );
}

#[test]
fn split_list_reads_bars_apart_as_an_operator_and_a_closure() {
    // `a | (|b, c| d)`: the two bars do not touch, so they are not `||`.
    // One argument for rustc --edition 2024.
    assert_eq!(
        args("clock, a | |b, c| d, &request.arrival, d"),
        items(&["clock", "a | | b , c | d", "& request . arrival", "d"])
    );
    // `a | "s" | b` then `c | d`: the bar after a literal is an operator.
    // Two arguments for rustc --edition 2024.
    assert_eq!(
        args("clock, a | \"s\" | b, c | d, &request.arrival, d"),
        items(&["clock", "a | | b", "c | d", "& request . arrival", "d"])
    );
}

#[test]
fn split_list_reads_an_empty_closure() {
    assert_eq!(
        args("clock, || x, &request.arrival, d"),
        items(&["clock", "| | x", "& request . arrival", "d"])
    );
}

#[test]
fn split_list_reads_runs_of_bars_by_maximal_munch() {
    // `a || (|b, c| d)`: one argument.
    assert_eq!(
        args("clock, a ||| b, c | d, &request.arrival, d"),
        items(&["clock", "a | | | b , c | d", "& request . arrival", "d"])
    );
    // `a || (|| b)`.
    assert_eq!(
        args("clock, a |||| b, &request.arrival, d"),
        items(&["clock", "a | | | | b", "& request . arrival", "d"])
    );
    // `|| (|x, y| z)`.
    assert_eq!(
        args("clock, ||| x, y| z, &request.arrival, d"),
        items(&["clock", "| | | x , y | z", "& request . arrival", "d"])
    );
}

#[test]
fn split_list_reads_runs_of_angles_by_maximal_munch() {
    // `a << (<T as X<A, B>>::C)`.
    assert_eq!(
        args("clock, a <<<T as X<A, B>>::C, &request.arrival, d"),
        items(&[
            "clock",
            "a < < < T as X < A , B > > :: C",
            "& request . arrival",
            "d"
        ])
    );
    assert_eq!(
        args("clock, a << <T as X>::C, &request.arrival, d"),
        items(&["clock", "a < < < T as X > :: C", "& request . arrival", "d"])
    );
}

#[test]
fn split_list_keeps_groups_and_parameter_shapes() {
    assert_eq!(
        args(
            "clock, m!(a, b), match x { A => 1, _ => 2 }, [a, b], S { a, b }, (a, b), \
             &request.arrival"
        ),
        items(&[
            "clock",
            "m ! ( a , b )",
            "match x { A = > 1 , _ = > 2 }",
            "[ a , b ]",
            "S { a , b }",
            "( a , b )",
            "& request . arrival"
        ])
    );
    assert_eq!(
        args("clock, if a < b { c } else { e }, &request.arrival, d"),
        items(&[
            "clock",
            "if a < b { c } else { e }",
            "& request . arrival",
            "d"
        ])
    );
    // An empty item keeps its position; a trailing one is not an item.
    assert_eq!(args("\"x\", from,"), items(&["", "from"]));
    assert_eq!(
        params(
            "self: Box<Self>, mut m: M, (a, b): (A, B), Wrapper::<u8>(w): Wrapper<u8>, \
             f: &dyn for<'a> Fn(&'a u8) -> Vec<u8>, g: impl Fn(u8) -> Vec<u8>, from: &Stamp"
        ),
        items(&[
            "self : Box < Self >",
            "mut m : M",
            "( a , b ) : ( A , B )",
            "Wrapper :: < u8 > ( w ) : Wrapper < u8 >",
            "f : & dyn for < '_ > Fn ( & '_ u8 ) - > Vec < u8 >",
            "g : impl Fn ( u8 ) - > Vec < u8 >",
            "from : & Stamp"
        ])
    );
}

#[test]
fn split_list_refuses_each_unsplittable_form() {
    let cast = Err("a cast whose type may hold generic arguments");
    let unplaced = Err("a `<` the reader cannot place");
    assert_eq!(args("clock, x as Alias<A, B>, &request.arrival"), cast);
    // A turbofish after a cast is still a turbofish.
    assert_eq!(
        args("clock, x as u8 + f::<u8>(), &request.arrival"),
        items(&["clock", "x as u8 + f :: < u8 > ( )", "& request . arrival"])
    );
    // Every `for` is refused, a closure's binder included.
    assert_eq!(
        args("clock, for<'a> |x: &'a u8| x, &request.arrival"),
        Err("a pattern (after `let` or `for`) in an argument, whose `|` the reader cannot place")
    );
    assert_eq!(args("clock, <a, b>::c, &request.arrival"), unplaced);
    assert_eq!(
        params("clock: &dyn Clock, p: A<B, from: &Stamp"),
        Err("an angle bracket that is not closed inside the list")
    );
    assert_eq!(
        params("clock: &dyn Clock, p: A>, from: &Stamp"),
        Err("a `>` that closes nothing")
    );
    assert_eq!(
        args("clock, |a, b a, &request.arrival"),
        Err("a closure whose parameters do not close")
    );
    assert_eq!(
        args("clock, |a| -> u8 a, &request.arrival"),
        Err("a closure return type without its block")
    );
    assert_eq!(
        args("clock, a -> b, &request.arrival"),
        Err("an arrow outside a closure's return type")
    );
    assert_eq!(
        params("clock: &dyn Clock, S<T> { a }: S<T>, from: &Stamp"),
        Err("a `<` in a parameter's pattern")
    );
}

/// A sampling function with `parameters`, called once with `arguments` on
/// line 7; its own `(` is on line 2.
fn sampling(parameters: &str, arguments: &str) -> String {
    format!(
        "#[expect(clippy::disallowed_methods, reason = \"the one sampling function\")]\n\
         pub fn deadline_after({parameters}) -> Result<Deadline, DeadlineError> {{\n\
         \x20   let now = clock.sample().map_err(DeadlineError::Clock)?;\n\
         \x20   Deadline::boot_after(&now, from, d)\n\
         }}\n\
         pub fn serve(clock: &dyn Clock, request: &Request, d: Duration) -> \
         Result<Deadline, DeadlineError> {{\n\
         \x20   deadline_after({arguments})\n\
         }}\n"
    )
}

fn deadline_check(parameters: &str, arguments: &str) -> Vec<Violation> {
    check(&[core_file(&sampling(parameters, arguments))], SAMPLING)
}

const FOUR: &str = "clock: &dyn Clock, x: X, from: &Stamp, d: Duration";
const FIVE: &str = "clock: &dyn Clock, x: X, y: Y, from: &Stamp, d: Duration";

/// Each supported form: the sampling function's parameters, and a call
/// whose `from` is right, ending `&request.arrival, d`.
const SUPPORTED: &[(&str, &str)] = &[
    (
        "clock: &dyn Clock, p: Pair<fn() -> u32, u32>, from: &Stamp, d: Duration",
        "clock, pair, &request.arrival, d",
    ),
    (
        "clock: &dyn Clock, a: Arr<{ N > 1 }, u8>, from: &Stamp, d: Duration",
        "clock, arr, &request.arrival, d",
    ),
    (FIVE, "clock, a < b, c > e, &request.arrival, d"),
    (FOUR, "clock, a << b, &request.arrival, d"),
    (FOUR, "clock, a <<= b, &request.arrival, d"),
    (FOUR, "clock, a < <Pair<A, B> as X>::C, &request.arrival, d"),
    (
        FOUR,
        "clock, make::<fn() -> u32, u8>(), &request.arrival, d",
    ),
    (
        FOUR,
        "clock, x.collect::<HashMap<K, V>>(), &request.arrival, d",
    ),
    (
        FOUR,
        "clock, <Pair<A, B> as Trait>::value(), &request.arrival, d",
    ),
    (FOUR, "clock, |a, b| a + b, &request.arrival, d"),
    (
        FOUR,
        "clock, |a, b| -> Pair<A, B> { Pair(a, b) }, &request.arrival, d",
    ),
    (FIVE, "clock, 'a' < c, e > 'b', &request.arrival, d"),
    (FIVE, "clock, b'a' | x, y | z, &request.arrival, d"),
    (FOUR, "clock, a || b, &request.arrival, d"),
    (FOUR, "clock, || x, &request.arrival, d"),
    (FIVE, "clock, a || b, |c| c, &request.arrival, d"),
    (FOUR, "clock, a ||| b, c | d, &request.arrival, d"),
    (FOUR, "clock, a |||| b, &request.arrival, d"),
    (FOUR, "clock, a <<<T as X<A, B>>::C, &request.arrival, d"),
    (FOUR, "clock, a | |b, c| d, &request.arrival, d"),
    (FIVE, "clock, a | \"s\" | b, c | d, &request.arrival, d"),
    (FOUR, "clock, |a| - \"x\" > \"y\", &request.arrival, d"),
];

#[test]
fn deadline_check_passes_each_supported_list_form() {
    for (parameters, arguments) in SUPPORTED {
        assert_eq!(deadline_check(parameters, arguments), [], "{arguments}");
    }
}

/// A `BadFrom` on the call's line.
fn bad_from_on_the_call() -> Vec<Violation> {
    vec![Violation::BadFrom {
        file: PathBuf::from("src/time.rs"),
        line: 7,
    }]
}

#[test]
fn deadline_check_refuses_bare_names_and_expressions_in_place_of_a_recorded_stamp() {
    for from in [
        "&arrival",
        "first_sent.as_ref()?",
        "&request.arrival()",
        "reply.first_sent.as_ref().unwrap_or(&fallback)",
        "reply.first_sent.as_ref().ok_or(E)",
        "reply.first_sent.as_ref()?.other",
        "reply.first_sent.as_ref().ok_or(E)?.other",
    ] {
        assert_eq!(
            deadline_check(FOUR, &format!("clock, x, {from}, d")),
            bad_from_on_the_call(),
            "{from}"
        );
    }
}

#[test]
fn deadline_check_finds_a_misplaced_from_behind_each_supported_list_form() {
    for (parameters, arguments) in SUPPORTED {
        // `&bad` where `from` stands, the recorded arrival after it.
        let misplaced = arguments.replace("&request.arrival, d", "&bad, &request.arrival");
        assert_eq!(
            deadline_check(parameters, &misplaced),
            bad_from_on_the_call(),
            "{misplaced}"
        );
    }
}

#[test]
fn deadline_check_finds_a_misplaced_from_behind_a_run() {
    // The compiler's argument 3 is `&bad`: `a ||| b, c | d` is one argument.
    assert_eq!(
        deadline_check(FIVE, "clock, a ||| b, c | d, &request.arrival, &bad, d"),
        bad_from_on_the_call()
    );
    // The recorded arrival stands before `&bad`, so a split that adds an
    // argument puts it in `from`'s place and the call passes; a split that
    // removes one is caught by `SUPPORTED`.
    assert_eq!(
        deadline_check(FIVE, "clock, a |||| b, &request.arrival, &bad, d"),
        bad_from_on_the_call()
    );
    assert_eq!(
        deadline_check(
            FIVE,
            "clock, a <<<T as X<A, B>>::C, &request.arrival, &bad, d"
        ),
        bad_from_on_the_call()
    );
    // Two bars apart are an operator and a closure's `|`, not `||`.
    assert_eq!(
        deadline_check(FIVE, "clock, a | |b, c| d, &request.arrival, &bad, d"),
        bad_from_on_the_call()
    );
}

/// Whether `found` is exactly one refusal of a list, on `line`, for
/// `reason`.
fn only_unsplit(found: &[Violation], line: usize, reason: &str) -> bool {
    matches!(
        found,
        [Violation::UnsplitList { line: at, reason: why, .. }] if *at == line && *why == reason
    )
}

const PARAMETER_ATTRIBUTE: &str =
    "an attribute on a parameter, which could remove it in a configuration the check does not read";
const ARGUMENT_ATTRIBUTE: &str = "an attribute on an argument at or before `from`";
const BINDING: &str = "a parameter whose pattern is not one of the forms the reader reads as a \
                       binding (it assumes an identifier pattern is a binding)";
const OPEN_CALL: &str = "a call whose parentheses do not close";
const PATTERN: &str =
    "a pattern (after `let` or `for`) in an argument, whose `|` the reader cannot place";

#[test]
fn deadline_check_refuses_each_unsplittable_list_before_reading_from() {
    // Parameters: refused on the definition's line, and nothing read from
    // them: no `NoFrom` (each list is also tried without a `from`), and no
    // call checked (each call is also tried with `&bad` as its `from`).
    for (parameters, reason) in [
        (
            "clock: &dyn Clock, #[cfg(feature = \"x\")] extra: u8, from: &Stamp, d: Duration",
            PARAMETER_ATTRIBUTE,
        ),
        (
            "clock: &dyn Clock, #[cfg_attr(feature = \"x\", cfg(any()))] extra: u8, \
             from: &Stamp, d: Duration",
            PARAMETER_ATTRIBUTE,
        ),
        (
            "clock: &dyn Clock, #[r#cfg(x)] extra: u8, from: &Stamp, d: Duration",
            PARAMETER_ATTRIBUTE,
        ),
        (
            "clock: &dyn Clock, #[allow(unused)] extra: u8, from: &Stamp, d: Duration",
            PARAMETER_ATTRIBUTE,
        ),
        (
            "clock: &dyn Clock, extra: u8, from: &Stamp, #[cfg(x)] d: Duration",
            PARAMETER_ATTRIBUTE,
        ),
        // Not Rust (an attribute cannot stand on a type), refused as well:
        // an attribute anywhere at the parameter's own level.
        (
            "clock: &dyn Clock, extra: #[allow(x)] u8, from: &Stamp, d: Duration",
            PARAMETER_ATTRIBUTE,
        ),
        (
            "clock: &dyn Clock, extra: u8, #[allow(x)] from: &Stamp, d: Duration",
            PARAMETER_ATTRIBUTE,
        ),
        (
            "clock: &dyn Clock, p: A<B, from: &Stamp, d: Duration",
            "an angle bracket that is not closed inside the list",
        ),
        (
            "clock: &dyn Clock, S<T> { a }: S<T>, from: &Stamp, d: Duration",
            "a `<` in a parameter's pattern",
        ),
    ] {
        let without_from = parameters.replace("from: &Stamp, ", "");
        for (parameters, arguments) in [
            (parameters, "clock, extra, &request.arrival, d"),
            (parameters, "clock, extra, &bad, d"),
            (without_from.as_str(), "clock, extra, &bad"),
        ] {
            let found = deadline_check(parameters, arguments);
            assert!(
                only_unsplit(&found, 2, reason),
                "{parameters} / {arguments}: {found:?}"
            );
        }
    }
    // Arguments: refused on the call's line, before `from` is read (each
    // is also tried with `&bad` as its `from`, which would be reported if
    // it were read).
    for (arguments, reason) in [
        (
            "clock, #[cfg(feature = \"x\")] e, &request.arrival, d",
            ARGUMENT_ATTRIBUTE,
        ),
        (
            "clock, #[cfg_attr(feature = \"x\", cfg(any()))] e, &request.arrival, d",
            ARGUMENT_ATTRIBUTE,
        ),
        (
            "clock, e, #[allow(x)] &request.arrival, d",
            ARGUMENT_ATTRIBUTE,
        ),
        // An attribute inside an argument, not at its start.
        (
            "clock, x + #[allow(x)] y, &request.arrival, d",
            ARGUMENT_ATTRIBUTE,
        ),
        (
            "clock, x as Alias<A, B>, &request.arrival, d",
            "a cast whose type may hold generic arguments",
        ),
        (
            "clock, <a, b>::c, &request.arrival, d",
            "a `<` the reader cannot place",
        ),
        (
            "clock, a -> b, &request.arrival, d",
            "an arrow outside a closure's return type",
        ),
        (
            "clock, |a, b a, &request.arrival, d",
            "a closure whose parameters do not close",
        ),
    ] {
        for arguments in [
            arguments.to_owned(),
            arguments.replace("&request.arrival", "&bad"),
        ] {
            let found = deadline_check(FOUR, &arguments);
            assert!(only_unsplit(&found, 7, reason), "{arguments}: {found:?}");
        }
    }
    // An attribute after `from` cannot move it.
    assert_eq!(
        deadline_check(FOUR, "clock, e, &request.arrival, #[allow(x)] d"),
        []
    );
}

#[test]
fn split_list_marks_only_own_level_attributes() {
    let marks = |source: &str, list| -> Vec<bool> {
        let tokens = crate::rust_source::tokens(source).unwrap();
        let open = tokens
            .iter()
            .position(|token| crate::rust_source::punct(Some(token)) == Some('('))
            .unwrap();
        let close = crate::rust_source::closing(&tokens, open).unwrap();
        super::split_list(&tokens, open, close, list)
            .unwrap()
            .iter()
            .map(|item| item.attributed)
            .collect()
    };
    assert_eq!(
        marks(
            "fn f(x: m!(#[allow(x)] u8), y: u8)",
            super::List::Parameters
        ),
        [false, false]
    );
    assert_eq!(
        marks(
            "fn f(#[allow(x)] x: u8, x: #[allow(x)] u8)",
            super::List::Parameters
        ),
        [true, true]
    );
    assert_eq!(
        marks("f(m!(#[allow(x)] e), #[cfg(x)] e)", super::List::Arguments),
        [false, true]
    );
    // A macro's attribute is no parameter's: the definition passes.
    assert_eq!(
        deadline_check(
            "clock: &dyn Clock, x: m!(#[allow(x)] u8), from: &Stamp, d: Duration",
            "clock, x, &request.arrival, d"
        ),
        []
    );
}

#[test]
fn split_list_refuses_an_argument_holding_a_pattern() {
    // A `let` or `for` opens a pattern, where a `|` separates alternatives
    // and cannot be told from a closure's bar by the tokens (`2.. | 0`).
    // All accepted by rustc --edition 2024.
    let pattern =
        Err("a pattern (after `let` or `for`) in an argument, whose `|` the reader cannot place");
    for source in [
        "clock, if let 2.. | 0 = n { a } else { b }, 5, &request.arrival",
        "clock, if let | Some(_) = o { a } else { b }, |y| y, &request.arrival",
        "clock, if t && let Some(_) = o { a } else { b }, &request.arrival",
        "clock, while let Some(_) = o {}, &request.arrival",
        "clock, for | _ in r {}, |y| y, &request.arrival",
        "clock, |x| if let 1 | 2 = x { a } else { b }, &request.arrival",
    ] {
        assert_eq!(args(source), pattern, "{source}");
    }
    // A `match`'s arms stand inside its braces, skipped whole: no pattern
    // at the argument's own level.
    assert_eq!(
        args("clock, match n { 2.. | 0 => a, _ => b }, &request.arrival"),
        items(&[
            "clock",
            "match n { 2 . . | 0 = > a , _ = > b }",
            "& request . arrival"
        ])
    );
}

#[test]
fn deadline_check_refuses_a_pattern_before_from() {
    // Three arguments for rustc; the old reader merged two through the
    // `|` after `2..`.
    for arguments in [
        "clock, if let 2.. | 0 = n { a } else { b }, 5, if let 2.. | 0 = n { c } else { e }, &request.arrival",
        "clock, if let 2.. | 0 = n { a } else { b }, 5, if let 2.. | 0 = n { c } else { e }, &bad",
    ] {
        let found = deadline_check(
            "clock: &dyn Clock, x: X, y: Y, z: Z, from: &Stamp",
            arguments,
        );
        assert!(only_unsplit(&found, 7, PATTERN), "{arguments}: {found:?}");
    }
}

#[test]
fn deadline_check_keeps_a_test_item_it_cannot_end_visible() {
    // The test item's delimiters cross, so its end cannot be established:
    // it is kept as non-test code, and the item after it is still read.
    let source = format!(
        "{}#[cfg(test)]\nmod t {{ fn f() {{ let x = ( [ ) ]; }} }}\n\
         pub fn other(now: &Stamp, d: Duration) -> Result<Deadline, DeadlineError> {{ \
         Deadline::awake_after(now, now, d) }}\n",
        sampling(FOUR, "clock, x, &request.arrival, d")
    );
    let found = check(&[core_file(&source)], SAMPLING);
    assert!(
        found
            .iter()
            .any(|violation| matches!(violation, Violation::Outside { line: 11, .. })),
        "{found:?}"
    );
}

#[test]
fn deadline_check_reads_a_parameter_s_binding_from_its_pattern() {
    // `(): from` binds nothing; its type is named `from` (a unit alias,
    // accepted by rustc --edition 2024). The binding `from` is the later
    // parameter.
    let parameters = "clock: &dyn Clock, (): from, from: &Stamp, d: Duration";
    assert_eq!(
        deadline_check(parameters, "clock, (), &request.arrival, d"),
        []
    );
    assert_eq!(
        deadline_check(parameters, "clock, (), &bad, &request.arrival"),
        bad_from_on_the_call()
    );
    // A pattern whose bindings the reader cannot establish is refused.
    for parameters in [
        "clock: &dyn Clock, (a, from): (A, B), d: Duration",
        "clock: &dyn Clock, Wrapper(from): Wrapper, d: Duration",
        "clock: &dyn Clock, S { from }: S, d: Duration",
    ] {
        let found = deadline_check(parameters, "clock, pair, d");
        assert!(only_unsplit(&found, 2, BINDING), "{parameters}: {found:?}");
    }
}

#[test]
fn split_list_reads_unreadable_lists_in_linear_work() {
    // Many short lists whose angle bracket never closes inside them: each
    // is refused after reading no further than its own end.
    let source = "f(p: A<B); ".repeat(400);
    let tokens = crate::rust_source::tokens(&source).unwrap();
    let before = crate::rust_source::steps();
    let mut refused = 0;
    // Every token of every list, its parentheses included: the least the
    // matchers must visit, so a counter that stopped counting fails too.
    let mut listed = 0;
    for open in
        (0..tokens.len()).filter(|at| crate::rust_source::punct(tokens.get(*at)) == Some('('))
    {
        let close = crate::rust_source::closing(&tokens, open).unwrap();
        listed += close - open + 1;
        if super::split_list(&tokens, open, close, super::List::Parameters).is_err() {
            refused += 1;
        }
    }
    let steps = crate::rust_source::steps() - before;
    assert_eq!(refused, 400);
    assert!(
        listed <= steps && steps <= 4 * tokens.len(),
        "{steps} steps over {} tokens, {listed} in the lists",
        tokens.len()
    );
}

#[test]
fn deadline_check_refuses_a_call_whose_parentheses_do_not_close() {
    let source = "#[expect(clippy::disallowed_methods, reason = \"the one sampling function\")]\n\
                  pub fn deadline_after(clock: &dyn Clock, x: X, from: &Stamp, d: Duration) -> \
                  Result<Deadline, DeadlineError> {\n\
                  \x20   let now = clock.sample().map_err(DeadlineError::Clock)?;\n\
                  \x20   Deadline::boot_after(&now, from, d)\n\
                  }\n\
                  pub fn serve(clock: &dyn Clock, request: &Request, d: Duration) {\n\
                  \x20   deadline_after(clock, x, &request.arrival, d\n";
    let found = check(&[core_file(source)], SAMPLING);
    assert!(only_unsplit(&found, 7, OPEN_CALL), "{found:?}");
    // Crossed delimiters in a call close nothing either.
    let found = deadline_check(FOUR, "clock, [x), &request.arrival, d]");
    assert!(only_unsplit(&found, 7, OPEN_CALL), "{found:?}");
}

#[test]
fn deadline_check_fails_a_sampling_function_whose_parameters_do_not_close() {
    // No definition is read from a parameter list that does not close or
    // whose delimiters cross: the listed sampling function is missing, and
    // its calls are checked against no `from` position. The check fails,
    // though not with a refusal naming the list.
    let missing = || {
        vec![
            Violation::Missing {
                path: "core_crate::time::deadline_after",
            },
            Violation::Allowance {
                file: PathBuf::from("src/time.rs"),
                line: 1,
                on: "another function",
            },
            Violation::Outside {
                file: PathBuf::from("src/time.rs"),
                line: 4,
                name: "boot_after",
            },
            Violation::BadFrom {
                file: PathBuf::from("src/time.rs"),
                line: 7,
            },
        ]
    };
    assert_eq!(
        deadline_check(
            "clock: &dyn Clock, [x), from: &Stamp, d: Duration]",
            "clock, x, &request.arrival, d"
        ),
        missing()
    );
    let unclosed = sampling(FOUR, "clock, x, &request.arrival, d").replacen(
        "d: Duration) ->",
        "d: Duration ->",
        1,
    );
    assert_eq!(check(&[core_file(&unclosed)], SAMPLING), missing());
}

#[test]
fn deadline_check_reads_from_by_position_past_an_unnamed_parameter() {
    // `(): ()` binds no name and still takes a position (EXECUTED with
    // rustc --edition 2024).
    let parameters = "clock: &dyn Clock, (): (), from: &Stamp, d: Duration";
    assert_eq!(
        deadline_check(parameters, "clock, (), &request.arrival, d"),
        []
    );
    assert_eq!(
        deadline_check(parameters, "clock, (), &bad, &request.arrival"),
        bad_from_on_the_call()
    );
}

#[test]
fn split_list_keeps_a_final_literal_argument_and_a_spaced_comparison() {
    assert_eq!(args("from, \"x\""), items(&["from", ""]));
    assert_eq!(args("\"x\""), items(&[""]));
    assert_eq!(args("from, x,"), items(&["from", "x"]));
    // `b = "a" > "b"` is an assignment of a comparison, not an arrow.
    assert_eq!(
        args("clock, b = \"a\" > \"b\", &request.arrival"),
        items(&["clock", "b = >", "& request . arrival"])
    );
    // After a closure's parameters, `- "x" >` is a negation and a
    // comparison in its body, not a return type's arrow. One argument for
    // rustc --edition 2024.
    assert_eq!(
        args("clock, |a| - \"x\" > \"y\", &request.arrival"),
        items(&["clock", "| a | - >", "& request . arrival"])
    );
}

#[test]
fn split_list_skips_attributes_on_a_closure_s_parameters() {
    // Accepted by rustc --edition 2024: the attribute is the closure's
    // parameter's, inside one argument, and moves no argument.
    let source = "f(clock, |#[allow(unused_variables)] a, b| b, &request.arrival, d)";
    let tokens = crate::rust_source::tokens(source).unwrap();
    let close = crate::rust_source::closing(&tokens, 1).unwrap();
    let found = super::split_list(&tokens, 1, close, super::List::Arguments).unwrap();
    assert_eq!(found.len(), 4);
    assert!(found.iter().all(|item| !item.attributed));
}

#[test]
fn deadline_check_refuses_every_for_in_an_argument() {
    // `for <() as Bound>::START.. | 0 in [0u8] {}` is a loop whose pattern
    // starts with `<`, then a closure: three arguments for rustc --edition
    // 2024, which the reader merged through the pattern's `|`.
    for arguments in [
        "clock, for <() as Bound>::START.. | 0 in r {}, |y| y, &request.arrival, d",
        "clock, for <() as Bound>::START.. | 0 in r {}, |y| y, &bad, &request.arrival",
        // A closure binder is refused too: a `for` is not told apart.
        "clock, for<'a> |x: &'a u8| x, y, &request.arrival, d",
    ] {
        let found = deadline_check(FIVE, arguments);
        assert!(only_unsplit(&found, 7, PATTERN), "{arguments}: {found:?}");
    }
}

#[test]
fn test_items_whose_end_is_not_established_keep_the_rest_in_linear_work() {
    // Many nested test items whose braces never close: the first item
    // whose end cannot be established keeps everything from it on, read
    // once.
    let source = "fn keep() {}\n".to_owned() + &"#[cfg(test)] mod a { ".repeat(300);
    let tokens = crate::rust_source::tokens(&source).unwrap();
    let total = tokens.len();
    // The first test item's `{`: the walk for its end reads from there to
    // the end of the file at least once.
    let first_brace = tokens
        .iter()
        .enumerate()
        .skip(6)
        .find(|(_, token)| crate::rust_source::punct(Some(token)) == Some('{'))
        .map(|(at, _)| at)
        .unwrap();
    let before = crate::rust_source::steps();
    let kept = super::without_test_items(tokens);
    let steps = crate::rust_source::steps() - before;
    assert_eq!(kept.len(), total);
    assert!(
        total - first_brace <= steps && steps <= 4 * total,
        "{steps} steps over {total} tokens"
    );
    // An item that runs to the end of the file without its terminator has
    // no established end either: it is kept.
    let unterminated = crate::rust_source::tokens("#[cfg(test)] fn f()").unwrap();
    assert_eq!(
        super::without_test_items(unterminated.clone()),
        unterminated
    );
}

#[test]
fn mount_pause_ignores_comments_and_layout() {
    let source = super::mount_pause::control_source()
        .replace(
            "let sample = clock.sample();",
            "// note\n    let  sample\n = clock.sample();",
        )
        .replace("Turn,", "/* variant */ Turn,")
        .replace("self.stop_work();", "// done\n    self.stop_work();");
    let files = fixtures::client_pause(CONTROL, Ok(source)).map(Result::unwrap);
    assert_eq!(check(&files, super::SAMPLING), []);
}

#[test]
fn mount_pause_refuses_edge_cases() {
    use super::mount_pause::{
        CALL, PAUSE_OUTCOME, PIECE_CALL, PIECE_FUNCTION, PIECE_OUTCOME, Reason,
    };

    let base = super::mount_pause::control_source();
    let check_wait = |idle_wait: String, extra: Option<(&str, &str)>| {
        let mut files =
            Vec::from(fixtures::client_pause(CONTROL, Ok(idle_wait)).map(Result::unwrap));
        if let Some((path, text)) = extra {
            files.push(fixtures::core_at("ironafs-client", path, text).unwrap());
        }
        check(&files, super::SAMPLING)
    };
    for (mutated, want) in [
        (
            base.replacen("fn short_pause(", "pub(crate) fn short_pause(", 1),
            Reason::Differs(PIECE_FUNCTION),
        ),
        (
            base.replacen("enum PauseOutcome", "pub enum PauseOutcome", 1),
            Reason::Differs(PIECE_OUTCOME),
        ),
        (base.replacen(PAUSE_OUTCOME, "", 1), Reason::MissingOutcome),
        (
            base.replacen(
                PAUSE_OUTCOME,
                &format!("{PAUSE_OUTCOME}\n{PAUSE_OUTCOME}"),
                1,
            ),
            Reason::DuplicateOutcome,
        ),
        (
            base.replacen(CALL, &format!("run! {{\n{CALL}\n}}"), 1),
            Reason::Differs(PIECE_CALL),
        ),
        (
            base.replacen(CALL, &format!("fn nested(&self) {{\n{CALL}\n}}"), 1),
            Reason::Differs(PIECE_CALL),
        ),
        (
            base.replacen(CALL, &format!("{CALL} else {{ self.fault(); }}"), 1),
            Reason::Differs(PIECE_CALL),
        ),
    ] {
        let found = check_wait(mutated, None);
        assert!(
            matches!(found.as_slice(), [Violation::MountPause { reason, .. }] if *reason == want),
            "{want:?}: {found:?}"
        );
    }
    let other = check_wait(
        base.clone(),
        Some(("src/other.rs", "fn sneak() { let _ = short_pause; }\n")),
    );
    assert!(
        matches!(other.as_slice(), [Violation::MountPause { file, line: 1, reason: Reason::ExtraUse }] if file == Path::new("src/other.rs")),
        "{other:?}"
    );
    let duplicate_call = check_wait(base.replacen(CALL, &format!("{CALL}\n{CALL}"), 1), None);
    assert!(
        matches!(
            duplicate_call.as_slice(),
            [Violation::MountPause {
                reason: Reason::ExtraUse,
                ..
            }]
        ),
        "{duplicate_call:?}"
    );
    for header in [
        "impl<D: Datagram> Owner::<'_, D> {",
        "impl<D: Datagram> Owner<'_, D> where for<'a> &'a D: Sized {",
    ] {
        let legal = check_wait(
            base.replacen("impl<D: Datagram> Owner<'_, D> {", header, 1),
            None,
        );
        assert_eq!(legal, [], "{header}");
    }
}
