// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! On-disk controls and planted breaks for the three clock implementation
//! source rules (Rules A, B and C in docs/specs/seams-and-scheduling.md,
//! "Clock implementation checks").

use std::io::Write;
use std::path::Path;

use crate::Error;
use crate::fixture::Fixture;
use crate::seams::census::self_test::census_output;
use crate::seams::{CHECK, run_in_fresh_dir};

struct Plant {
    id: &'static str,
    name: &'static str,
    apply: fn(&mut Fixture) -> Result<(), String>,
    expect: &'static str,
}

fn edit_driver(fixture: &mut Fixture, edits: &[(&str, &str)]) -> Result<(), String> {
    let mut source = DRIVER_BASE.to_owned();
    for (from, to) in edits {
        source = crate::fixture::replace_one(&source, from, to)
            .map_err(|count| format!("`{from}` occurred {count} times in DRIVER_BASE, not once"))?;
    }
    fixture.file("ironafs-clock", "src/driver.rs", Some(&source));
    Ok(())
}

pub(super) const DRIVER_BASE: &str = "use ironafs_time::Clock;\n\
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

/// A valid workspace containing all allowed `Clock` roles, the `ironafs-os`
/// binding tests, all seven starting-list `clippy::disallowed_methods` entries,
/// a test target and `cfg(test)` module allowance control, ordinary defaults,
/// and existing module/value collision and complementary `cfg` module patterns.
pub(super) fn clean_clock_workspace() -> Fixture {
    let mut fixture = Fixture::default();
    add_seam_homes_and_driver(&mut fixture);
    add_clock_roles(&mut fixture);
    add_supporting_crates(&mut fixture);
    fixture
}

fn add_seam_homes_and_driver(fixture: &mut Fixture) {
    for (krate, module, exports, declarations) in [
        (
            "ironafs-time",
            "seam",
            "{Clock, Rng}",
            "pub trait Clock {}\npub trait Rng {}\n",
        ),
        ("ironafs-rx", "rpc", "Rpc", "pub trait Rpc {}\n"),
        ("ironafs-cache", "disk", "Disk", "pub trait Disk {}\n"),
    ] {
        fixture.add_crate(krate, &[]);
        fixture.file(
            krate,
            "src/lib.rs",
            Some(&format!("mod {module};\npub use {module}::{exports};\n")),
        );
        fixture.file(krate, &format!("src/{module}.rs"), Some(declarations));
    }

    // `ironafs-os` with raw `read_clock` and binding tests (unit + integration).
    fixture.add_crate("ironafs-os", &[]);
    fixture.file(
        "ironafs-os",
        "src/lib.rs",
        Some(
            "mod linux_clock;\n\
             pub use linux_clock::read_clock;\n\
             #[cfg(test)]\n\
             mod tests {\n\
                 use crate::read_clock;\n\
                 #[test]\n\
                 fn binding_reads_raw_clock() { let _ = read_clock(0); }\n\
             }\n",
        ),
    );
    fixture.file(
        "ironafs-os",
        "src/linux_clock.rs",
        Some("pub fn read_clock(_clock: u8) -> u64 { 0 }\n"),
    );
    fixture.file(
        "ironafs-os",
        "tests/binding.rs",
        Some("#[test]\nfn binding_it_reads_raw_clock() { let _ = ironafs_os::read_clock(0); }\n"),
    );

    // `ironafs-clock` with exact C37.8 surface and sole wall-read allowance.
    fixture.add_crate("ironafs-clock", &["ironafs-time", "ironafs-os"]);
    fixture.file(
        "ironafs-clock",
        "src/lib.rs",
        Some(
            "mod driver;\n\
             pub use driver::SystemClock;\n\
             pub fn pause(_duration: std::time::Duration) {}\n",
        ),
    );
    fixture.file("ironafs-clock", "src/driver.rs", Some(DRIVER_BASE));
}

fn add_clock_roles(fixture: &mut Fixture) {
    // `ironafs-sim` with allowed `Clock` impl and listed sampling allowance.
    fixture.add_crate("ironafs-sim", &["ironafs-time"]);
    fixture.file(
        "ironafs-sim",
        "src/lib.rs",
        Some(
            "mod scenario;\n\
             use ironafs_time::Clock;\n\
             pub struct SimClock;\n\
             impl Clock for SimClock {}\n",
        ),
    );
    fixture.file(
        "ironafs-sim",
        "src/scenario.rs",
        Some(
            "#[expect(clippy::disallowed_methods, reason = \"sampling\")]\n\
             fn scripted_deadline(clock: &dyn Clock, from: &Stamp, d: Duration) -> Result<Deadline, DeadlineError> {\n\
                 let now = clock.sample().map_err(DeadlineError::Clock)?;\n\
                 Deadline::boot_after(&now, from, d)\n\
             }\n",
        ),
    );

    // `ironafs-test-support` with allowed `Clock` impl and listed property allowance.
    fixture.add_crate("ironafs-test-support", &["ironafs-time"]);
    fixture.file("ironafs-test-support", "src/lib.rs", Some("mod property;\nuse ironafs_time::Clock;\npub struct SeededClock;\nimpl Clock for SeededClock {}\n"));
    fixture.file(
        "ironafs-test-support",
        "src/property.rs",
        Some(
            "pub struct Property;\n\
             impl Property {\n\
                 #[expect(clippy::disallowed_methods, reason = \"shrink timer\")]\n\
                 pub(crate) fn run_seeded(&self) {}\n\
             }\n",
        ),
    );

    // `ironafs-client` with exact `DeadlineClock` forwarding adapter and listed sampling allowance.
    fixture.add_crate("ironafs-client", &["ironafs-time"]);
    fixture.file(
        "ironafs-client",
        "src/lib.rs",
        Some("mod owner;\nmod time;\n"),
    );
    fixture.file(
        "ironafs-client",
        "src/time.rs",
        Some(
            "#[expect(clippy::disallowed_methods, reason = \"sampling\")]\n\
             pub fn deadline_after(clock: &dyn Clock, from: &Stamp, d: Duration) -> Result<Deadline, DeadlineError> {\n\
                 let now = clock.sample().map_err(DeadlineError::Clock)?;\n\
                 Deadline::boot_after(&now, from, d)\n\
             }\n",
        ),
    );
    fixture.file(
        "ironafs-client",
        "src/owner.rs",
        Some("mod idle_wait;\nmod send_limit;\n"),
    );
    fixture.file(
        "ironafs-client",
        "src/owner/idle_wait.rs",
        Some(&crate::seams::mount_pause::control_source()),
    );
    fixture.file(
        "ironafs-client",
        "src/owner/send_limit.rs",
        Some(
            "use ironafs_time::Clock;\n\
             struct DeadlineClock<'a>(&'a dyn Clock);\n\
             impl Clock for DeadlineClock<'_> {}\n",
        ),
    );
}

fn add_supporting_crates(fixture: &mut Fixture) {
    // `ironafs-xdr` with both listed statement allowances and module/value collision.
    fixture.add_crate("ironafs-xdr", &[]);
    fixture.file(
        "ironafs-xdr",
        "src/lib.rs",
        Some(
            "mod decode;\n\
             mod encode;\n\
             pub use decode::{Decode, decode};\n\
             pub use encode::{Encode, encode};\n",
        ),
    );
    fixture.file(
        "ironafs-xdr",
        "src/decode.rs",
        Some(
            "mod ledger;\n\
             pub trait Decode {}\n\
             pub fn decode() {}\n",
        ),
    );
    fixture.file(
        "ironafs-xdr",
        "src/decode/ledger.rs",
        Some(
            "pub(crate) struct Ledger<'h>(&'h ());\n\
             impl<'h> Ledger<'h> {\n\
                 pub(crate) fn reserve(&mut self) {\n\
                     #[expect(clippy::disallowed_methods, reason = \"decoder reservation\")]\n\
                     let _ = 0;\n\
                 }\n\
             }\n",
        ),
    );
    fixture.file(
        "ironafs-xdr",
        "src/encode.rs",
        Some(
            "pub trait Encode {}\n\
             pub fn encode() {}\n\
             fn write() {\n\
                 #[expect(clippy::disallowed_methods, reason = \"encoder reservation\")]\n\
                 let _ = 0;\n\
             }\n",
        ),
    );

    // `ironafs-fuse` with complementary `cfg` module declarations for non-seam impl resolution.
    fixture.add_crate("ironafs-fuse", &[]);
    fixture.file(
        "ironafs-fuse",
        "src/lib.rs",
        Some(
            "#[cfg(not(feature = \"direct\"))]\n\
             pub mod driver {}\n\
             #[cfg(feature = \"direct\")]\n\
             pub mod driver;\n",
        ),
    );
    fixture.file(
        "ironafs-fuse",
        "src/driver.rs",
        Some("pub trait Device {}\n"),
    );

    // `ironafs-rx-lab` with test-target and `cfg(test)` module controls (both Clock impl and allowance),
    // plus non-seam impls resolving through module/value collision and complementary `cfg` modules.
    fixture.add_crate(
        "ironafs-rx-lab",
        &["ironafs-time", "ironafs-xdr", "ironafs-fuse"],
    );
    fixture.manifest_tail("ironafs-rx-lab", "\n[features]\ndefault = []\n");
    fixture.file(
        "ironafs-rx-lab",
        "src/lib.rs",
        Some(
            "use ironafs_fuse::driver::Device;\n\
             use ironafs_xdr::Decode;\n\
             #[derive(Default)]\n\
             pub struct LabDevice;\n\
             pub fn device() -> LabDevice { Default::default() }\n\
             impl Device for LabDevice {}\n\
             impl Decode for LabDevice {}\n\
             #[cfg(test)]\n\
             mod tests {\n\
                 use ironafs_time::Clock;\n\
                 struct UnitClock;\n\
                 impl Clock for UnitClock {}\n\
                 #[expect(clippy::disallowed_methods, reason = \"cfg(test) module control\")]\n\
                 fn helper() {}\n\
             }\n",
        ),
    );
    fixture.file(
        "ironafs-rx-lab",
        "tests/it.rs",
        Some(
            "use ironafs_time::Clock;\n\
             struct TestClock;\n\
             impl Clock for TestClock {}\n\
             #[expect(clippy::disallowed_methods, reason = \"test target control\")]\n\
             fn helper() {}\n",
        ),
    );
}

const PLANTS: &[Plant] = &[
    // Rule A plants.
    Plant {
        id: "rule-a-direct",
        name: "Rule A: misplaced Clock impl (direct)",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some("use ironafs_time::Clock;\nstruct Bad;\nimpl Clock for Bad {}\n"),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:3: outside-role implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-crate-alias",
        name: "Rule A: misplaced Clock impl (crate alias)",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some("use ironafs_time as timing;\nstruct Bad;\nimpl timing::Clock for Bad {}\n"),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:3: outside-role implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-trait-rename",
        name: "Rule A: misplaced Clock impl (trait rename)",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some("use ironafs_time::Clock as Timing;\nstruct Bad;\nimpl Timing for Bad {}\n"),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:3: outside-role has an impl whose trait the census cannot resolve to a non-Clock trait",
    },
    Plant {
        id: "rule-a-glob",
        name: "Rule A: misplaced Clock impl (glob import)",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some("use ironafs_time::*;\nstruct Bad;\nimpl Clock for Bad {}\n"),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:3: outside-role implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-glob-renamed",
        name: "Rule A: misplaced Clock impl (glob over renamed re-export)",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "mod inner { pub use ironafs_time::Clock as Hidden; }\n\
                     use inner::*;\n\
                     struct Bad;\n\
                     impl Hidden for Bad {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:4: outside-role has an impl whose trait the census cannot resolve to a non-Clock trait",
    },
    Plant {
        id: "rule-a-cfg-import",
        name: "Rule A: misplaced Clock impl (cfg-gated import)",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "#[cfg(all())]\nuse ironafs_time::Clock;\nstruct Bad;\nimpl Clock for Bad {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:4: outside-role has an impl whose trait the census cannot resolve to a non-Clock trait",
    },
    Plant {
        id: "rule-a-lab-lib",
        name: "Rule A: second Clock provider in ironafs-rx-lab library",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some(
                    "use ironafs_time::Clock;\npub struct LabClock;\nimpl Clock for LabClock {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:3: ironafs-rx-lab implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-lab-bin",
        name: "Rule A: Clock provider in ironafs-rx-lab binary",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/bin/tool.rs",
                Some("use ironafs_time::Clock;\nstruct BinClock;\nimpl Clock for BinClock {}\nfn main() {}\n"),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/bin/tool.rs:3: ironafs-rx-lab implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-deadline-clock-second-type",
        name: "Rule A: second Clock type in ironafs_client::owner::send_limit",
        apply: |f| {
            f.file(
                "ironafs-client",
                "src/owner/send_limit.rs",
                Some(
                    "use ironafs_time::Clock;\n\
                     struct DeadlineClock<'a>(&'a dyn Clock);\n\
                     impl Clock for DeadlineClock<'_> {}\n\
                     struct Second;\n\
                     impl Clock for Second {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-client/src/owner/send_limit.rs:5: ironafs-client implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-deadline-clock-wrong-module",
        name: "Rule A: DeadlineClock in wrong module of ironafs-client",
        apply: |f| {
            f.file(
                "ironafs-client",
                "src/lib.rs",
                Some("mod owner;\nmod time;\nmod other;\n"),
            );
            f.file(
                "ironafs-client",
                "src/other.rs",
                Some("use ironafs_time::Clock;\nstruct DeadlineClock;\nimpl Clock for DeadlineClock {}\n"),
            );
            Ok(())
        },
        expect: "crates/ironafs-client/src/other.rs:3: ironafs-client implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-unresolved-trait",
        name: "Rule A: impl whose trait cannot be resolved to a non-Clock trait",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some("use std::fmt::Debug as Mystery;\nstruct Bad;\nimpl Mystery for Bad {}\n"),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:3: outside-role has an impl whose trait the census cannot resolve to a non-Clock trait",
    },
    Plant {
        id: "rule-a-complementary-cfg-clock",
        name: "Rule A: complementary cfg module hiding Clock in one branch",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "#[cfg(feature = \"a\")]\n\
                     mod choose { pub use ironafs_time::Clock; }\n\
                     #[cfg(not(feature = \"a\"))]\n\
                     mod choose { pub trait Clock {} }\n\
                     struct Bad;\n\
                     impl choose::Clock for Bad {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:6: outside-role implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-mixed-use-collision",
        name: "Rule A: mixed use tree with explicit Clock and glob under module/value collision",
        apply: |f| {
            f.file(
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
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:5: ironafs-rx-lab implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-mixed-use-complementary",
        name: "Rule A: mixed use tree with explicit Clock and glob under complementary cfg modules",
        apply: |f| {
            f.file(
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
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:8: ironafs-rx-lab implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-glob-private-mod",
        name: "Rule A: glob import over module containing private ironafs_time module",
        apply: |f| {
            f.file(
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
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:7: ironafs-rx-lab implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-cfg-const-init",
        name: "Rule A: Clock impl inside cfg-gated const initializer",
        apply: |f| {
            f.file(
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
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:4: ironafs-rx-lab implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-cfg-import-time-crate",
        name: "Rule A: misplaced Clock impl (cfg-gated import of ironafs_time)",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "#[cfg(target_os = \"linux\")]\n\
                     use ironafs_time;\n\
                     struct Bad;\n\
                     impl ironafs_time::Clock for Bad {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:4: outside-role has an impl whose trait the census cannot resolve to a non-Clock trait",
    },
    Plant {
        id: "rule-a-cfg-import-clock-module",
        name: "Rule A: misplaced Clock impl through cfg-gated module import",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "mod bridge { pub use ironafs_time::Clock; }\n\
                     mod inner {\n\
                         #[cfg(target_os = \"linux\")]\n\
                         use crate::bridge;\n\
                         struct Bad;\n\
                         impl bridge::Clock for Bad {}\n\
                     }\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:6: outside-role implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-super-glob-clock",
        name: "Rule A: misplaced Clock impl via super::* glob",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "use ironafs_time::Clock;\n\
                     mod inner {\n\
                         use super::*;\n\
                         struct Bad;\n\
                         impl Clock for Bad {}\n\
                     }\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:5: outside-role implements Clock outside the allowed roles",
    },
    Plant {
        id: "rule-a-two-cfg-imports-one-clock",
        name: "Rule A: two cfg-gated imports of one name where one is Clock",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "mod fake { pub trait Clock {} }\n\
                     #[cfg(target_os = \"linux\")]\n\
                     use ironafs_time::Clock;\n\
                     #[cfg(not(target_os = \"linux\"))]\n\
                     use fake::Clock;\n\
                     struct Bad;\n\
                     impl Clock for Bad {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:7: outside-role has an impl whose trait the census cannot resolve to a non-Clock trait",
    },
    Plant {
        id: "rule-a-cfg-import-shadows-external-crate",
        name: "Rule A: cfg-gated import shadowing external ironafs_time crate",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "#[cfg(not(target_os = \"linux\"))]\n\
                     mod compat {\n\
                         pub(crate) mod ironafs_time {\n\
                             pub(crate) trait Clock {}\n\
                         }\n\
                     }\n\
                     #[cfg(not(target_os = \"linux\"))]\n\
                     use crate::compat::ironafs_time;\n\
                     pub struct LocalClock;\n\
                     impl ironafs_time::Clock for LocalClock {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:10: outside-role has an impl whose trait the census cannot resolve to a non-Clock trait",
    },
    Plant {
        id: "rule-a-cfg-import-shadows-glob",
        name: "Rule A: cfg-gated import shadowing glob import of Clock",
        apply: |f| {
            f.add_crate("outside-role", &["ironafs-time"]);
            f.file(
                "outside-role",
                "src/lib.rs",
                Some(
                    "mod compat { pub trait Clock {} }\n\
                     use ironafs_time::*;\n\
                     #[cfg(not(target_os = \"linux\"))]\n\
                     use crate::compat::Clock;\n\
                     pub struct LocalClock;\n\
                     impl Clock for LocalClock {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/outside-role/src/lib.rs:6: outside-role has an impl whose trait the census cannot resolve to a non-Clock trait",
    },
    // Rule B plants.
    Plant {
        id: "rule-b-outside-test",
        name: "Rule B: raw read_clock in outside test target",
        apply: |f| {
            f.depend("ironafs-rx-lab", "ironafs-os");
            f.file(
                "ironafs-rx-lab",
                "tests/raw.rs",
                Some("#[test]\nfn raw() { let _ = ironafs_os::read_clock(0); }\n"),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/tests/raw.rs:2: ironafs-rx-lab names `read_clock`: only ironafs-os and ironafs-clock may name ironafs_os::read_clock",
    },
    Plant {
        id: "rule-b-reexport-outside",
        name: "Rule B: raw read_clock through outside re-export",
        apply: |f| {
            f.add_crate("helper", &["ironafs-os"]);
            f.file(
                "helper",
                "src/lib.rs",
                Some("pub use ironafs_os::read_clock as raw_boot;\n"),
            );
            f.depend("ironafs-rx-lab", "helper");
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some("pub fn read() -> u64 { helper::raw_boot(0) }\n"),
            );
            Ok(())
        },
        expect: "crates/helper/src/lib.rs:1: helper names `read_clock`: only ironafs-os and ironafs-clock may name ironafs_os::read_clock",
    },
    Plant {
        id: "rule-b-reexport-driver",
        name: "Rule B: driver re-export of ironafs_os::read_clock",
        apply: |f| {
            f.file(
                "ironafs-clock",
                "src/lib.rs",
                Some(
                    "mod driver;\n\
                     pub use driver::SystemClock;\n\
                     pub use ironafs_os::read_clock;\n\
                     pub fn pause(_duration: std::time::Duration) {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-clock/src/lib.rs:3: ironafs-clock re-exports from ironafs-os",
    },
    Plant {
        id: "rule-b-wrapper",
        name: "Rule B: raw read_clock through outside wrapper",
        apply: |f| {
            f.add_crate("helper", &["ironafs-os"]);
            f.file(
                "helper",
                "src/lib.rs",
                Some("pub fn raw_boot() -> u64 { ironafs_os::read_clock(0) }\n"),
            );
            f.depend("ironafs-rx-lab", "helper");
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some("pub fn read() -> u64 { helper::raw_boot() }\n"),
            );
            Ok(())
        },
        expect: "crates/helper/src/lib.rs:1: helper names `read_clock`: only ironafs-os and ironafs-clock may name ironafs_os::read_clock",
    },
    Plant {
        id: "rule-b-driver-glob-os",
        name: "Rule B: pub use ironafs_os::* in ironafs-clock",
        apply: |f| {
            f.file(
                "ironafs-clock",
                "src/lib.rs",
                Some(
                    "mod driver;\n\
                     pub use driver::SystemClock;\n\
                     pub use ironafs_os::*;\n\
                     pub fn pause(_duration: std::time::Duration) {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-clock/src/lib.rs:3: ironafs-clock re-exports from ironafs-os",
    },
    Plant {
        id: "rule-b-extra-public-helper",
        name: "Rule B: extra public helper in ironafs-clock",
        apply: |f| {
            f.file(
                "ironafs-clock",
                "src/lib.rs",
                Some(
                    "mod driver;\n\
                     pub use driver::SystemClock;\n\
                     pub fn pause(_duration: std::time::Duration) {}\n\
                     pub fn extra_helper() {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-clock/src/lib.rs:4: ironafs-clock exposes `pub fn extra_helper` beyond the C37.8 public surface",
    },
    Plant {
        id: "rule-b-public-raw-read-lab-caller",
        name: "Rule B: public raw read in ironafs-clock with lab caller",
        apply: |f| {
            f.file(
                "ironafs-clock",
                "src/lib.rs",
                Some(
                    "mod driver;\n\
                     pub use driver::SystemClock;\n\
                     pub fn pause(_duration: std::time::Duration) {}\n\
                     pub fn raw_boot() -> u64 { ironafs_os::read_clock(0) }\n",
                ),
            );
            f.depend("ironafs-rx-lab", "ironafs-clock");
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some("pub fn read() -> u64 { ironafs_clock::raw_boot() }\n"),
            );
            Ok(())
        },
        expect: "crates/ironafs-clock/src/lib.rs:4: ironafs-clock exposes `pub fn raw_boot` beyond the C37.8 public surface",
    },
    Plant {
        id: "rule-b-outside-dir-example",
        name: "Rule B: raw read_clock in example target outside member directory",
        apply: |f| {
            f.depend("ironafs-rx-lab", "ironafs-os");
            f.manifest_tail(
                "ironafs-rx-lab",
                "\n[[example]]\nname = \"clock_diagnostics\"\npath = \"../../examples/clock_diagnostics.rs\"\n",
            );
            f.root_file(
                "examples/clock_diagnostics.rs",
                "fn main() { let _ = ironafs_os::read_clock(0); }\n",
            );
            Ok(())
        },
        expect: "examples/clock_diagnostics.rs:1: ironafs-rx-lab names `read_clock`: only ironafs-os and ironafs-clock may name ironafs_os::read_clock",
    },
    Plant {
        id: "rule-b-outside-dir-test-cond-redirect",
        name: "Rule B: conditional module redirection in out-of-member integration test",
        apply: |f| {
            f.depend("ironafs-rx-lab", "ironafs-os");
            f.manifest_tail(
                "ironafs-rx-lab",
                "\n[[test]]\nname = \"clock\"\npath = \"../../integration-tests/clock.rs\"\n",
            );
            f.root_file(
                "integration-tests/clock.rs",
                "#[cfg_attr(target_os = \"linux\", path = \"clock_linux.rs\")]\n\
                 mod platform;\n\
                 #[test]\n\
                 fn probe() { platform::check(); }\n",
            );
            f.root_file("integration-tests/platform.rs", "pub fn check() {}\n");
            f.root_file(
                "integration-tests/clock_linux.rs",
                "pub fn check() { let _ = ironafs_os::read_clock(0); }\n",
            );
            Ok(())
        },
        expect: "integration-tests/clock.rs:2: conditional or unsupported redirection of module `platform`",
    },
    Plant {
        id: "rule-b-system-clock-default",
        name: "Rule B: extra Default trait impl on SystemClock",
        apply: |f| {
            let source = format!(
                "{DRIVER_BASE}#[cfg(target_os = \"linux\")]\n\
                 impl Default for SystemClock {{ fn default() -> Self {{ Self::polling() }} }}\n"
            );
            f.file("ironafs-clock", "src/driver.rs", Some(&source));
            Ok(())
        },
        expect: "crates/ironafs-clock/src/driver.rs:14: ironafs-clock exposes `trait impl `impl Default for SystemClock`",
    },
    Plant {
        id: "rule-b-system-clock-derive",
        name: "Rule B: derive attribute on SystemClock",
        apply: |f| {
            edit_driver(
                f,
                &[(
                    "pub struct SystemClock;\n",
                    "#[derive(Default)]\npub struct SystemClock;\n",
                )],
            )
        },
        expect: "crates/ironafs-clock/src/driver.rs:9: ironafs-clock exposes `derive attribute `#[derive(Default)]` on SystemClock`",
    },
    // Rule C plants.
    Plant {
        id: "rule-c-new",
        name: "Rule C: new unlisted disallowed_methods allowance",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some(
                    "#[expect(clippy::disallowed_methods, reason = \"new\")]\n\
                     pub fn read_wall() {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: `fn read_wall` (item) is not on the exact list",
    },
    Plant {
        id: "rule-c-moved",
        name: "Rule C: moved disallowed_methods allowance",
        apply: |f| {
            edit_driver(
                f,
                &[
                    (
                        "fn wall(&self) -> u64; }",
                        "fn monotonic(&self) -> u64; fn wall(&self) -> u64; }",
                    ),
                    (
                        "reason = \"wall read\")]\nfn wall",
                        "reason = \"moved\")]\nfn monotonic(&self) -> u64 { 0 }\nfn wall",
                    ),
                ],
            )
        },
        expect: "crates/ironafs-clock/src/driver.rs:5: unlisted or forbidden clippy::disallowed_methods allowance: `impl Source for OsTime::fn monotonic` (item) is not on the exact list",
    },
    Plant {
        id: "rule-c-widened-impl",
        name: "Rule C: allowance widened from method to impl",
        apply: |f| {
            edit_driver(
                f,
                &[(
                    "impl Source for OsTime {\n#[expect(clippy::disallowed_methods, reason = \"wall read\")]\n",
                    "#[expect(clippy::disallowed_methods, reason = \"widened\")]\nimpl Source for OsTime {\n",
                )],
            )
        },
        expect: "crates/ironafs-clock/src/driver.rs:4: unlisted or forbidden clippy::disallowed_methods allowance: widened scope (on an impl block)",
    },
    Plant {
        id: "rule-c-widened-module",
        name: "Rule C: allowance widened to module inner attribute",
        apply: |f| {
            edit_driver(
                f,
                &[
                    (
                        "#[expect(clippy::disallowed_methods, reason = \"wall read\")]\n",
                        "",
                    ),
                    (
                        "use ironafs_time::Clock;\n",
                        "#![expect(clippy::disallowed_methods, reason = \"module\")]\nuse ironafs_time::Clock;\n",
                    ),
                ],
            )
        },
        expect: "crates/ironafs-clock/src/driver.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: widened scope (inner attribute covers the whole module or block)",
    },
    Plant {
        id: "rule-c-widened-stmt-to-fn",
        name: "Rule C: statement allowance widened to whole function",
        apply: |f| {
            f.file(
                "ironafs-xdr",
                "src/encode.rs",
                Some(
                    "pub trait Encode {}\n\
                     pub fn encode() {}\n\
                     #[expect(clippy::disallowed_methods, reason = \"widened\")]\n\
                     fn write() {\n\
                         let _ = 0;\n\
                     }\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-xdr/src/encode.rs:3: unlisted or forbidden clippy::disallowed_methods allowance: `fn write` (item) is not on the exact list",
    },
    Plant {
        id: "rule-c-group-style",
        name: "Rule C: group allowance clippy::style",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some("#[allow(clippy::style)]\npub fn helper() {}\n"),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: lint group `clippy::style` can lift disallowed_methods",
    },
    Plant {
        id: "rule-c-group-default",
        name: "Rule C: direct and cfg_attr allowances for clippy::default",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some(
                    "#[allow(clippy::default)]\npub fn direct() {}\n\
                     #[cfg_attr(all(), allow(clippy::default))]\npub fn conditional() {}\n",
                ),
            );
            Ok(())
        },
        expect: concat!(
            "crates/ironafs-rx-lab/src/lib.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: lint group `clippy::default` can lift disallowed_methods\n",
            "  crates/ironafs-rx-lab/src/lib.rs:3: unlisted or forbidden clippy::disallowed_methods allowance: via cfg_attr, lint group `clippy::default` can lift disallowed_methods",
        ),
    },
    Plant {
        id: "rule-c-group-default-manifest",
        name: "Rule C: manifest default = allow in both lint tables",
        apply: |f| {
            f.lints("ironafs-rx-lab", "\n[lints.clippy]\ndefault = \"allow\"\n");
            f.workspace_tail("\n[workspace.lints.clippy]\ndefault = \"allow\"\n");
            Ok(())
        },
        expect: concat!(
            "Cargo.toml:12: unlisted or forbidden clippy::disallowed_methods allowance: lint table `[workspace.lints.clippy]` sets `default` in a lifting or unknown form\n",
            "  crates/ironafs-rx-lab/Cargo.toml:12: unlisted or forbidden clippy::disallowed_methods allowance: lint table `[lints.clippy]` sets `default` in a lifting or unknown form",
        ),
    },
    Plant {
        id: "rule-c-group-all",
        name: "Rule C: group allowance clippy::all",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some("#[expect(clippy::all)]\npub fn helper() {}\n"),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: lint group `clippy::all` can lift disallowed_methods",
    },
    Plant {
        id: "rule-c-group-warnings",
        name: "Rule C: warnings allowance",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some("#[allow(warnings)]\npub fn helper() {}\n"),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: lint group `warnings` can lift disallowed_methods",
    },
    Plant {
        id: "rule-c-table-clippy",
        name: "Rule C: manifest lint table disallowed_methods = allow",
        apply: |f| {
            f.lints(
                "ironafs-rx-lab",
                "\n[lints.clippy]\ndisallowed_methods = \"allow\"\n",
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/Cargo.toml:12: unlisted or forbidden clippy::disallowed_methods allowance: lint table `[lints.clippy]` sets `disallowed_methods`",
    },
    Plant {
        id: "rule-c-table-rust-warnings",
        name: "Rule C: manifest lint table warnings = allow",
        apply: |f| {
            f.lints("ironafs-rx-lab", "\n[lints.rust]\nwarnings = \"allow\"\n");
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/Cargo.toml:12: unlisted or forbidden clippy::disallowed_methods allowance: lint table `[lints.rust]` sets `warnings`",
    },
    Plant {
        id: "rule-c-manifest-ws-dotted",
        name: "Rule C: workspace manifest dotted key disallowed_methods.level = allow",
        apply: |f| {
            f.workspace_tail("\n[workspace.lints.clippy]\ndisallowed_methods.level = \"allow\"\n");
            Ok(())
        },
        expect: "Cargo.toml:12: unlisted or forbidden clippy::disallowed_methods allowance: unsupported dotted or subtable lint key `disallowed_methods.level` under `[workspace.lints.clippy]`",
    },
    Plant {
        id: "rule-c-outside-dir-example",
        name: "Rule C: allowance in example target outside member directory",
        apply: |f| {
            f.manifest_tail(
                "ironafs-rx-lab",
                "\n[[example]]\nname = \"clock_diagnostics\"\npath = \"../../examples/clock_diagnostics.rs\"\n",
            );
            f.root_file(
                "examples/clock_diagnostics.rs",
                "#[expect(clippy::disallowed_methods, reason = \"outside member dir\")]\n\
                 fn main() { let _ = std::time::SystemTime::now(); }\n",
            );
            Ok(())
        },
        expect: "examples/clock_diagnostics.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: `fn main` (item) is not on the exact list",
    },
    Plant {
        id: "rule-c-outside-dir-cond-redirect",
        name: "Rule C: conditional module redirection in out-of-member example target",
        apply: |f| {
            f.manifest_tail(
                "ironafs-rx-lab",
                "\n[[example]]\nname = \"clock_diagnostics\"\npath = \"../../examples/clock_diagnostics.rs\"\n",
            );
            f.root_file(
                "examples/clock_diagnostics.rs",
                "#[cfg_attr(target_os = \"linux\", path = \"clock_linux.rs\")]\n\
                 mod platform;\n\
                 fn main() {}\n",
            );
            f.root_file("examples/platform.rs", "pub fn wall() {}\n");
            f.root_file(
                "examples/clock_linux.rs",
                "#[expect(clippy::disallowed_methods, reason = \"hidden\")]\n\
                 pub fn wall() { let _ = std::time::SystemTime::now(); }\n",
            );
            Ok(())
        },
        expect: "examples/clock_diagnostics.rs:2: conditional or unsupported redirection of module `platform`",
    },
    Plant {
        id: "rule-c-nested-cfg-attr-redirect",
        name: "Rule C: nested cfg_attr module redirection",
        apply: |f| {
            f.manifest_tail(
                "ironafs-rx-lab",
                "\n[[example]]\nname = \"clock_diagnostics\"\npath = \"../../examples/clock_diagnostics.rs\"\n",
            );
            f.root_file(
                "examples/clock_diagnostics.rs",
                "#[cfg_attr(target_os = \"linux\", cfg_attr(all(), path = \"clock_linux.rs\"))]\n\
                 mod platform;\n\
                 fn main() {}\n",
            );
            f.root_file("examples/platform.rs", "pub fn wall() {}\n");
            f.root_file("examples/clock_linux.rs", "pub fn wall() {}\n");
            Ok(())
        },
        expect: "examples/clock_diagnostics.rs:2: conditional or unsupported redirection of module `platform`",
    },
    Plant {
        id: "rule-c-cfg-attr",
        name: "Rule C: cfg_attr allowance",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some(
                    "#[cfg_attr(all(), allow(clippy::disallowed_methods))]\n\
                     pub fn helper() {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: allowance inside `cfg_attr` is not on the exact list",
    },
    Plant {
        id: "rule-c-unknown-place-macro",
        name: "Rule C: unknown-place allowance inside macro",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some(
                    "macro_rules! wrap { ($($t:tt)*) => { $($t)* }; }\n\
                     wrap!(#[expect(clippy::disallowed_methods)] pub fn helper() {});\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:2: unlisted or forbidden clippy::disallowed_methods allowance: unknown place (inside a macro invocation)",
    },
    Plant {
        id: "rule-c-unknown-place-const",
        name: "Rule C: unknown-place allowance on const item",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "src/lib.rs",
                Some("#[expect(clippy::disallowed_methods)]\nconst X: u8 = 0;\n"),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/src/lib.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: unknown place (not on a function or statement in a known place)",
    },
    Plant {
        id: "rule-c-bench",
        name: "Rule C: allowance in benchmark target",
        apply: |f| {
            f.file(
                "ironafs-rx-lab",
                "benches/timing.rs",
                Some(
                    "#[expect(clippy::disallowed_methods, reason = \"bench\")]\n\
                     fn main() {}\n",
                ),
            );
            Ok(())
        },
        expect: "crates/ironafs-rx-lab/benches/timing.rs:1: unlisted or forbidden clippy::disallowed_methods allowance: `fn main` (item) is not on the exact list",
    },
];

/// Runs the passing controls and every planted case for Rules A, B and C.
///
/// # Errors
///
/// Returns the first control or plant that did not end as expected.
pub(in crate::seams) fn run(target_dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    run_in_fresh_dir(target_dir, "check-seams-clock", |dir| {
        let ran = run_in(dir, true, None, output)?;
        writeln!(
            output,
            "check-seams --self-test: clock rules controls passed and {ran} planted cases failed as planted"
        )
        .map_err(Error::io("report clock seam self-test"))
    })
}

/// Returns every planted case id in order so tests can check rule coverage.
#[cfg(test)]
pub(super) fn plant_ids() -> impl Iterator<Item = &'static str> {
    PLANTS.iter().map(|plant| plant.id)
}

/// Runs the passing controls when `run_controls` is set and the planted cases
/// whose id starts with `id_prefix` (or all planted cases when `None`),
/// returning how many planted cases ran.
pub(super) fn run_in(
    dir: &Path,
    run_controls: bool,
    id_prefix: Option<&str>,
    output: &mut impl Write,
) -> Result<usize, Error> {
    let clean = clean_clock_workspace();
    if run_controls {
        let control_case = "clock source rules controls (allowed roles, binding tests, starting list, test target, cfg(test) module)";
        let workspace = clean.load(&dir.join("control"), CHECK, control_case)?;
        census_output(&workspace)?;
        writeln!(output, "passed: {control_case}")
            .map_err(Error::io("report clock seam self-test"))?;
    }

    let mut ran = 0;
    for plant in PLANTS {
        if id_prefix.is_some_and(|prefix| !plant.id.starts_with(prefix)) {
            continue;
        }
        let mut fixture = clean.clone();
        (plant.apply)(&mut fixture)
            .map_err(|why| Error::self_test(CHECK, plant.name, vec![why]))?;
        let workspace = fixture.load(&dir.join(plant.id), CHECK, plant.name)?;
        match census_output(&workspace) {
            Err(error) if error.to_string().contains(plant.expect) => {
                let first = error
                    .to_string()
                    .lines()
                    .nth(1)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                writeln!(output, "caught: {}: {first}", plant.name)
                    .map_err(Error::io("report clock seam self-test"))?;
            }
            Err(error) => {
                return Err(Error::self_test(
                    CHECK,
                    plant.name,
                    vec![format!("expected `{}`, got `{error}`", plant.expect)],
                ));
            }
            Ok(text) => {
                return Err(Error::self_test(
                    CHECK,
                    plant.name,
                    vec![format!(
                        "expected failure `{}` but passed: {text}",
                        plant.expect
                    )],
                ));
            }
        }
        ran += 1;
    }

    Ok(ran)
}
