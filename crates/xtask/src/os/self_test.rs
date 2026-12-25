// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `check-os --self-test`: plants each change ADR 0005, point 6.7, names in
//! copies of the crate's own files, held in memory, and proves the
//! comparison fails on it with what was planted, against the files each
//! target's real build read. The unplanted copies must pass. An isolated
//! package build exercises the comparison with a file outside the scan's
//! walk. The confinement rule is proved on a small tree written under the
//! target directory.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::allowlist::{CRATE_ROOT_GUARD_SPAN, Cfg, allowlist_range, guard_of};
use super::gate::{self, BUILD_SCRIPT};
use super::grammar;
use super::inventory::Inventory;
use super::pin::{self, Pinned};
use super::scan::{self, BLOCK_BODY, CFG, CORE, TARGET_ENV};
use super::{
    ALLOWLIST, Built, CHECK, CrateFile, GLIBC_IMPORT, GLIBC_ONLY, GLIBC_OR_TEST_MODULE, Violation,
    compare, crate_files, files_for, gate_violations, guard_violations, outside_violations,
    rust_files,
};
use crate::metadata::{self, Workspace};
use crate::pure::toolchain_targets;
use crate::rust_source::tokens_with_strings;
use crate::{Command, Error, fixture};

pub(super) mod clauses;

#[cfg(test)]
pub(crate) use clauses::empty_code as empty_fixture_code;
mod forms;
mod mirrors;

/// One edit of the crate's files: replace `from` by `to` in `file`, or,
/// with `from` empty, add `file` holding `to`, compiled for `compiled_on`.
/// A fixture's plants are edits too, compiled for nothing.
pub(crate) struct Edit {
    file: &'static str,
    from: &'static str,
    to: &'static str,
    compiled_on: &'static [&'static str],
}

pub(crate) const fn replace(file: &'static str, from: &'static str, to: &'static str) -> Edit {
    Edit {
        file,
        from,
        to,
        compiled_on: &[],
    }
}

/// An edit that also compiles `file` for `compiled_on`.
const fn replace_compiled(
    file: &'static str,
    from: &'static str,
    to: &'static str,
    compiled_on: &'static [&'static str],
) -> Edit {
    Edit {
        file,
        from,
        to,
        compiled_on,
    }
}

pub(crate) const fn add(
    file: &'static str,
    to: &'static str,
    compiled_on: &'static [&'static str],
) -> Edit {
    Edit {
        file,
        from: "",
        to,
        compiled_on,
    }
}

const LINUX: &[&str] = &["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"];
const EVERY: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "aarch64-pc-windows-msvc",
];

type Expect = fn(&Violation) -> bool;

struct Case {
    name: &'static str,
    edits: &'static [Edit],
    expect: &'static [Expect],
}

fn mismatch(violation: &Violation, row: &str) -> bool {
    matches!(violation, Violation::Mismatch { id, .. } if id == row)
}

fn binding(violation: &Violation, row: &str) -> bool {
    matches!(violation, Violation::Binding { id, .. } if id == row)
}

fn rule(violation: &Violation, rule: &str) -> bool {
    matches!(violation, Violation::Rule { what, .. } if *what == rule)
}

const SYSCALL: &str = "abi::syscall(number, address, length, flags, unused3, unused4, unused5)";
const WIPE_BLOCK: &str = "unsafe { core::ptr::write_volatile(byte, 0) }";
const WIPE_NAME: &str = "#[expect(unsafe_code, reason = \"mem-wipe\")]\n";
const STRAY_WIPE: &str = "fn zero(byte: *mut u8) {\n\
                          #[expect(unsafe_code, reason = \"mem-wipe\")]\n\
                          // SAFETY: planted.\n\
                          let () = unsafe { core::ptr::write_volatile(byte, 0) };\n}\n";

const CASES: &[Case] = &[
    Case {
        name: "a second block in a Miri stand-in",
        edits: &[replace(
            "src/linux_clock/abi/stand_in.rs",
            "    0\n}",
            "    #[expect(unsafe_code, reason = \"linux-clock: Miri stand-in\")]\n    \
             // SAFETY: planted.\n    let () = unsafe { core::ptr::write(tp, reading) };\n    0\n}",
        )],
        expect: &[|found| mismatch(found, "linux-clock: Miri stand-in")],
    },
    Case {
        name: "a block that calls a same-named function of another module",
        edits: &[replace(
            "src/linux_random.rs",
            "unsafe { abi::syscall(",
            "unsafe { self::other::syscall(",
        )],
        expect: &[
            |found| {
                matches!(found, Violation::Binding { id, what, .. }
                if id == "linux-random"
                    && what.contains("`self::other::syscall`, whose path does not resolve"))
            },
            |found| binding(found, "linux-random"),
            |found| mismatch(found, "linux-random"),
        ],
    },
    Case {
        name: "a block that calls through a renaming import",
        edits: &[
            replace(
                "src/linux_random.rs",
                "use number::SYS_getrandom;\n",
                "use number::SYS_getrandom;\nuse abi::syscall as raw;\n",
            ),
            replace(
                "src/linux_random.rs",
                "unsafe { abi::syscall(",
                "unsafe { raw(",
            ),
        ],
        expect: &[
            |found| {
                matches!(found, Violation::Binding { id, what, .. }
                if id == "linux-random" && what.contains("`raw`, whose path does not resolve"))
            },
            |found| rule(found, grammar::USE_RENAME),
            |found| binding(found, "linux-random"),
            |found| mismatch(found, "linux-random"),
        ],
    },
    Case {
        name: "a function-scoped use that shadows the site's module path",
        edits: &[replace(
            "src/linux_random.rs",
            "    let number: c_long = SYS_getrandom;\n",
            "    use self::other as abi;\n    let number: c_long = SYS_getrandom;\n",
        )],
        expect: &[|found| rule(found, grammar::USE_SCOPE)],
    },
    Case {
        name: "a variadic call with fewer arguments than recorded (three after the number)",
        edits: &[replace(
            "src/linux_random.rs",
            SYSCALL,
            "abi::syscall(number, address, length, flags)",
        )],
        expect: &[
            |found| mismatch(found, "linux-random"),
            |found| binding(found, "linux-random"),
        ],
    },
    Case {
        name: "a volatile write of a value other than zero",
        edits: &[replace(
            "src/mem_wipe.rs",
            WIPE_BLOCK,
            "unsafe { core::ptr::write_volatile(byte, 1) }",
        )],
        expect: &[
            |found| mismatch(found, "mem-wipe"),
            |found| binding(found, "mem-wipe"),
        ],
    },
    Case {
        name: "a cfg spelled as a raw identifier in a file that holds a site",
        edits: &[replace(
            "src/linux_clock/abi/foreign.rs",
            "use super::timespec;",
            "use super::timespec;\n\n#[r#cfg(target_arch = \"x86_64\")]\nconst PLANTED: u8 = 0;",
        )],
        expect: &[
            |found| rule(found, CFG),
            |found| rule(found, grammar::RAW),
            |found| rule(found, grammar::CFG_FORM),
        ],
    },
    Case {
        name: "a Miri stand-in compiled for a target",
        edits: &[replace_compiled(
            "src/linux_clock/abi/stand_in.rs",
            "static SECONDS",
            "static SECONDS",
            LINUX,
        )],
        expect: &[
            |found| rule(found, super::STAND_IN_COMPILED),
            // The wrapper's call still resolves to `foreign`: a cfg pair is
            // resolved from the target triple, never the compiled files.
            |found| mismatch(found, "linux-clock: Miri stand-in"),
            |found| rule(found, super::TEST_COMPILED),
        ],
    },
    Case {
        name: "a Miri stand-in in a file not named stand_in.rs",
        edits: &[add(
            "src/linux_clock/abi/fake.rs",
            "#[expect(unsafe_code, reason = \"linux-clock: Miri stand-in\")]\n\
             pub(super) unsafe fn clock_gettime() -> c_int { 0 }\n",
            &[],
        )],
        expect: &[
            |found| matches!(found, Violation::OutsideModule { id, .. } if id == "linux-clock: Miri stand-in"),
            |found| mismatch(found, "linux-clock: Miri stand-in"),
        ],
    },
    Case {
        name: "an unsafe fn not named as a Miri stand-in",
        edits: &[add(
            "src/linux_clock/helper.rs",
            "#[expect(unsafe_code, reason = \"linux-clock\")]\n\
             pub(super) unsafe fn helper() -> c_int { 0 }\n",
            LINUX,
        )],
        expect: &[|found| rule(found, super::scan::UNSAFE_ITEM)],
    },
    Case {
        name: "a declaration swapped for another, the block count unchanged",
        edits: &[
            replace(
                "src/linux_clock/abi/foreign.rs",
                "fn clock_gettime(",
                "fn clock_settime(",
            ),
            replace(
                "src/linux_clock.rs",
                "abi::clock_gettime(",
                "abi::clock_settime(",
            ),
        ],
        expect: &[
            |found| mismatch(found, "linux-clock"),
            |found| binding(found, "linux-clock"),
        ],
    },
    Case {
        name: "a foreign function added to an existing extern block",
        edits: &[replace(
            "src/linux_clock/abi/foreign.rs",
            "-> c_int;\n}",
            "-> c_int;\n    pub(super) fn clock_getres(clockid: c_int, res: *mut timespec) -> c_int;\n}",
        )],
        expect: &[
            |found| mismatch(found, "linux-clock"),
            |found| binding(found, "linux-clock"),
        ],
    },
    Case {
        name: "code for a row that is only approved",
        edits: &[add(
            "src/linux_rtnetlink.rs",
            "#[expect(unsafe_code, reason = \"linux-rtnetlink\")]\n\
             unsafe extern \"C\" { fn eventfd(initval: c_uint, flags: c_int) -> c_int; }\n",
            LINUX,
        )],
        expect: &[|violation| {
            matches!(
                violation,
                Violation::Mismatch { id, expected, found, .. }
                    if id == "linux-rtnetlink" && expected.is_empty() && found.len() == 1
            )
        }],
    },
    Case {
        name: "an item of an implemented row removed",
        edits: &[replace(
            "src/linux_random.rs",
            "unsafe { abi::syscall(number, address, length, flags, unused3, unused4, unused5) }",
            "-1",
        )],
        expect: &[
            |found| mismatch(found, "linux-random"),
            |found| binding(found, "linux-random"),
        ],
    },
    Case {
        name: "a second foreign call in a block, its id and the counts unchanged",
        edits: &[replace(
            "src/linux_random.rs",
            SYSCALL,
            "abi::syscall(number, address, length, flags, unused3, unused4, unused5);\n        abi::syscall(number, address, length, flags, unused3, unused4, unused5)",
        )],
        expect: &[
            |found| rule(found, BLOCK_BODY),
            |found| mismatch(found, "linux-random"),
            |found| binding(found, "linux-random"),
        ],
    },
    Case {
        name: "a raw read added to a block, its id and the counts unchanged",
        edits: &[replace(
            "src/mem_wipe.rs",
            WIPE_BLOCK,
            "unsafe { core::ptr::write_volatile(byte, *byte) }",
        )],
        expect: &[
            |found| rule(found, BLOCK_BODY),
            |found| mismatch(found, "mem-wipe"),
            |found| binding(found, "mem-wipe"),
        ],
    },
    Case {
        name: "a site with no named expectation",
        edits: &[replace("src/mem_wipe.rs", WIPE_NAME, "")],
        expect: &[
            |found| matches!(found, Violation::Unnamed { file, .. } if file == Path::new("src/mem_wipe.rs")),
            |found| mismatch(found, "mem-wipe"),
            |found| binding(found, "mem-wipe"),
        ],
    },
    Case {
        name: "a site outside its row's module",
        edits: &[add("src/stray.rs", STRAY_WIPE, EVERY)],
        expect: &[
            |found| matches!(found, Violation::OutsideModule { id, .. } if id == "mem-wipe"),
            |found| mismatch(found, "mem-wipe"),
            |found| binding(found, "mem-wipe"),
        ],
    },
    Case {
        name: "a module named core, beside a site",
        edits: &[replace(
            "src/mem_wipe.rs",
            "fn zero(byte: &mut u8) {",
            "mod core {\n    pub(super) mod ptr {\n        pub(in crate::mem_wipe) fn \
             write_volatile(byte: *mut u8, value: u8) {\n            let _ = (byte, value);\n        \
             }\n    }\n}\n\nfn zero(byte: &mut u8) {",
        )],
        expect: &[
            |found| rule(found, CORE),
            |found| rule(found, grammar::INLINE_MOD),
            |found| rule(found, grammar::RESERVED),
        ],
    },
    Case {
        name: "a site in a file no target compiles",
        edits: &[add("src/mem_wipe/stray.rs", STRAY_WIPE, &[])],
        expect: &[|found| matches!(found, Violation::NotCompiled { id, .. } if id == "mem-wipe")],
    },
    Case {
        name: "a cfg in a file that holds a site",
        edits: &[replace(
            "src/linux_clock/abi/foreign.rs",
            "use super::timespec;",
            "use super::timespec;\n\n#[cfg(target_arch = \"x86_64\")]\nconst PLANTED: u8 = 0;",
        )],
        expect: &[
            |found| rule(found, CFG),
            |found| rule(found, grammar::CFG_FORM),
        ],
    },
    Case {
        name: "a site in a C library's declaration file",
        edits: &[replace(
            "src/linux_fdpass/abi/gnu.rs",
            "impl cmsghdr {",
            "fn planted() {\n    #[expect(unsafe_code, reason = \"linux-fdpass\")]\n    \
             // SAFETY: planted.\n    let () = unsafe { core::hint::unreachable_unchecked() };\n}\n\n\
             impl cmsghdr {",
        )],
        expect: &[
            |found| rule(found, super::scan::LIBRARY_SITE),
            // The library file now holds a site, so its own cfg attributes
            // are refused too, and the glibc build's sites differ.
            |found| rule(found, CFG),
            |found| rule(found, grammar::CFG_FORM),
            |found| mismatch(found, "linux-fdpass"),
            |found| binding(found, "linux-fdpass"),
        ],
    },
    Case {
        name: "a site in a file under a C library's declaration directory",
        edits: &[add(
            "src/linux_fdpass/abi/gnu/planted.rs",
            "fn planted() {\n    #[expect(unsafe_code, reason = \"linux-fdpass\")]\n    \
             // SAFETY: planted.\n    let () = unsafe { core::hint::unreachable_unchecked() };\n}\n",
            LINUX,
        )],
        expect: &[
            |found| rule(found, super::scan::LIBRARY_SITE),
            |found| mismatch(found, "linux-fdpass"),
            |found| binding(found, "linux-fdpass"),
        ],
    },
    Case {
        name: "a target_env gate in an abi.rs on a module not named for its library",
        edits: &[replace(
            "src/linux_fdpass/abi.rs",
            "#[cfg(target_env = \"musl\")]\nmod musl;",
            "#[cfg(target_env = \"musl\")]\nmod gnu;",
        )],
        expect: &[
            |found| rule(found, TARGET_ENV),
            |found| rule(found, grammar::P1_FORM),
            |found| rule(found, grammar::DEFINED_TWICE),
        ],
    },
    Case {
        name: "target_env outside the crate root's allowlist",
        edits: &[replace(
            "src/linux_random/number.rs",
            "#[cfg(target_arch = \"aarch64\")]\nmod aarch64;",
            "#[cfg(target_arch = \"aarch64\")]\nmod aarch64;\n#[cfg(target_env = \"musl\")]\nmod musl;",
        )],
        expect: &[
            |found| rule(found, TARGET_ENV),
            |found| rule(found, grammar::P1_FORM),
        ],
    },
    Case {
        name: "a row withheld on musl left in the musl build",
        edits: &[replace(
            "src/lib.rs",
            "#[cfg(all(target_os = \"linux\", target_env = \"gnu\"))]\nmod linux_fdpass;",
            "#[cfg(target_os = \"linux\")]\nmod linux_fdpass;",
        )],
        // Its import is still gated glibc-only, now from a module that is not.
        expect: &[
            |found| rule(found, GLIBC_ONLY),
            |found| rule(found, GLIBC_IMPORT),
        ],
    },
    Case {
        name: "a row implemented on musl left out of the musl build",
        edits: &[replace(
            "src/lib.rs",
            "#[cfg(target_os = \"linux\")]\nmod linux_peercred;",
            "#[cfg(all(target_os = \"linux\", target_env = \"gnu\"))]\nmod linux_peercred;",
        )],
        expect: &[|found| rule(found, GLIBC_ONLY)],
    },
    Case {
        name: "a row's module behind the glibc-or-test gate",
        edits: &[replace(
            "src/lib.rs",
            "#[cfg(target_os = \"linux\")]\nmod linux_peercred;",
            "#[cfg(any(test, all(target_os = \"linux\", target_env = \"gnu\")))]\nmod linux_peercred;",
        )],
        expect: &[|found| rule(found, GLIBC_OR_TEST_MODULE)],
    },
    Case {
        name: "a glibc-only import from a module a musl build compiles",
        edits: &[replace(
            "src/lib.rs",
            "#[cfg(target_os = \"linux\")]\npub use linux_peercred::peer_credentials;",
            "#[cfg(all(target_os = \"linux\", target_env = \"gnu\"))]\n\
             pub use linux_peercred::peer_credentials;",
        )],
        expect: &[|found| rule(found, GLIBC_IMPORT)],
    },
    Case {
        name: "a glibc-only import from a module behind the glibc-or-test gate",
        edits: &[replace(
            "src/lib.rs",
            "#[cfg(any(test, all(target_os = \"linux\", target_env = \"gnu\")))]\n\
             pub use fdpass::FdPassError;",
            "#[cfg(all(target_os = \"linux\", target_env = \"gnu\"))]\npub use fdpass::FdPassError;",
        )],
        expect: &[|found| rule(found, GLIBC_IMPORT)],
    },
];

/// What the self-test runs with: the pinned compiler, the repository, its
/// target directory, the crate and every built-in target's cfg set.
pub(super) struct Context<'a> {
    pub(super) pinned: &'a Pinned,
    pub(super) root: &'a Path,
    pub(super) target_dir: &'a Path,
    pub(super) crate_dir: &'a Path,
    pub(super) cfgs: &'a BTreeMap<String, Cfg>,
}

/// Runs the clean copies, every planted case, a target whose build read no
/// site file, and the confinement cases.
///
/// # Errors
///
/// Returns the first case that did not end as planted.
pub(super) fn run(
    context: &Context<'_>,
    inventory: &Inventory,
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
    output: &mut impl Write,
) -> Result<(), Error> {
    let Context {
        root,
        target_dir,
        crate_dir,
        cfgs,
        ..
    } = *context;
    let report = |output: &mut dyn Write, line: String| {
        writeln!(output, "{line}").map_err(Error::io("report check-os self-test"))
    };
    let originals = read_crate(crate_dir)?;
    let adr_path = root.join(super::inventory::ADR);
    let adr = fs::read_to_string(&adr_path).map_err(Error::path_io("read ADR", &adr_path))?;

    let case = "the crate's own files";
    let clean = check_edited(&originals, &[], inventory, compiled)?;
    if !clean.is_empty() {
        return Err(Error::self_test_findings(CHECK, case, &clean));
    }
    report(output, format!("passed: {case}"))?;

    let (approved, refused) = inventory_cases(context, &originals, compiled, output)?;

    for case in CASES.iter().chain(forms::FORMS) {
        let found = check_edited(&originals, case.edits, inventory, compiled)?;
        let line = caught_as_planted(case, &found)?;
        report(output, line)?;
    }

    let positive = forms::positive(output)? + approved;

    paired_case(&originals, &adr, inventory, compiled)?;
    report(
        output,
        "caught: a declaration and its call changed in the code and in sites.json alike, to one \
         the ADR does not name"
            .to_owned(),
    )?;

    paired_write_case(&originals, &adr, inventory, compiled)?;
    report(
        output,
        "caught: the wipe's write changed in the code and in sites.json alike, to a same-named \
         write elsewhere"
            .to_owned(),
    )?;

    let clauses = clauses::run(root, &originals, &adr, inventory, compiled, output)?;

    let case = "a build that read only the crate root";
    let mut emptied = compiled.clone();
    for files in emptied.values_mut() {
        files.retain(|file| file == Path::new("src/lib.rs"));
    }
    let found = check_edited(&originals, &[], inventory, &emptied)?;
    let mismatch = |found: &Violation| matches!(found, Violation::Mismatch { .. });
    let not_compiled = |found: &Violation| matches!(found, Violation::NotCompiled { .. });
    let unbound = |found: &Violation| matches!(found, Violation::Binding { .. });
    let as_planted = found.iter().any(mismatch)
        && found.iter().any(not_compiled)
        && found.iter().any(unbound)
        && found
            .iter()
            .all(|found| mismatch(found) || not_compiled(found) || unbound(found));
    if !as_planted {
        return Err(Error::self_test_findings(CHECK, case, &found));
    }
    report(output, format!("caught: {case}"))?;

    musl_key_case(context, &originals, output)?;
    let musl = musl_cases(&originals, inventory, compiled, output)?;

    let lib = originals
        .get(Path::new("src/lib.rs"))
        .cloned()
        .unwrap_or_default();
    check_guard_span(&lib, CRATE_ROOT_GUARD_SPAN, "the crate root's guard")?;
    report(
        output,
        format!("passed: the crate root's guard spans tokens {CRATE_ROOT_GUARD_SPAN:?}"),
    )?;
    allowlist_case(&lib, cfgs)?;
    report(
        output,
        "caught: a crate root guard without its vendor and pointer-width predicates".to_owned(),
    )?;

    let guard = guard_of(&lib)
        .map_err(|error| Error::self_test(CHECK, "the crate root's guard", vec![error]))?;
    let (guard_clean, unlisted) = guard_violations(&guard, cfgs, ALLOWLIST);
    if !guard_clean.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "the crate root's guard, unplanted",
            &guard_clean,
        ));
    }
    target_cases(context, &originals, inventory, &unlisted, output)?;

    let cases = outside_cases(target_dir)?;
    report(
        output,
        format!(
            "check-os --self-test: the crate's own files and {positive} accepted forms passed, \
             and {} planted cases failed as planted",
            CASES.len() + forms::FORMS.len() + 5 + TARGET_CASES + musl + cases + clauses + refused
        ),
    )
}

/// Report the exact findings from the inventory and transition fixtures.
fn inventory_cases(
    context: &Context<'_>,
    originals: &BTreeMap<PathBuf, String>,
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
    output: &mut impl Write,
) -> Result<(usize, usize), Error> {
    fixture::with_fresh_dir(context.target_dir, "check-os-inventory", |root| {
        let mut approved = 0;
        let mut refused = 0;
        for case in super::inventory::fixtures::cases(context.root)? {
            case.check(root)?;
            if case.expected.is_empty() {
                approved += 1;
                writeln!(output, "passed: {}", case.name)
                    .map_err(Error::io("report check-os self-test"))?;
            } else {
                refused += 1;
                report_caught(output, case.name, &case.expected.join("\n  "))?;
            }
        }
        let snapshots = super::inventory::fixtures::snapshot::cases(root)?;
        let transitions = mirrors::cases(context.root, root, originals, compiled)?;
        for (name, found) in snapshots.into_iter().chain(transitions) {
            if found.is_empty() {
                approved += 1;
                writeln!(output, "passed: {name}")
                    .map_err(Error::io("report check-os self-test"))?;
            } else {
                refused += 1;
                report_caught(output, name, &found.join("\n  "))?;
            }
        }
        Ok((approved, refused))
    })
}

/// The report line of a planted `case` that `found` exactly what it
/// expects, or the failure naming it.
fn caught_as_planted(case: &Case, found: &[Violation]) -> Result<String, Error> {
    let caught = case.expect.iter().all(|expect| found.iter().any(expect))
        && found
            .iter()
            .all(|violation| case.expect.iter().any(|expect| expect(violation)));
    match found.first() {
        Some(first) if caught => Ok(format!("caught: {}: {first}", case.name)),
        _ => Err(Error::self_test_findings(CHECK, case.name, found)),
    }
}

/// For each musl target the check built (its standard library installed,
/// as in each native musl CI lane), a site planted for that target alone:
/// the comparison of that target's own build with the copy must catch it,
/// with nothing but that target's mismatch and binding problems of the
/// row.
/// The input is synthetic: the planted file is added to the file list that
/// target's real build produced, not compiled by a build of its own.
/// Returns how many it planted.
fn musl_cases(
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
    output: &mut impl Write,
) -> Result<usize, Error> {
    const CASE: &str =
        "a site planted for a musl target alone (synthetic input: added to its build's file list)";
    let mut planted = 0;
    for target in compiled.keys().filter(|target| target.ends_with("-musl")) {
        let mut only = compiled.clone();
        if let Some(files) = only.get_mut(target) {
            files.insert(PathBuf::from("src/mem_wipe/stray.rs"));
        }
        let mut texts = originals.clone();
        texts.insert(
            PathBuf::from("src/mem_wipe/stray.rs"),
            STRAY_WIPE.to_owned(),
        );
        let found = check_edited(&texts, &[], inventory, &only)?;
        let caught = !found.is_empty()
            && found.iter().all(|violation| {
                matches!(violation, Violation::Mismatch { target: found, id, .. }
                    | Violation::Binding { target: found, id, .. }
                    if found == target && id == "mem-wipe")
            });
        if !caught {
            return Err(Error::self_test_findings(CHECK, CASE, &found));
        }
        writeln!(output, "caught: {CASE}: {target}")
            .map_err(Error::io("report check-os self-test"))?;
        planted += 1;
    }
    Ok(planted)
}

/// A cfg key that tells musl from glibc.
fn musl_key_case(
    context: &Context<'_>,
    originals: &BTreeMap<PathBuf, String>,
    output: &mut impl Write,
) -> Result<(), Error> {
    let keys = super::allowlist::musl_keys(context.pinned, context.root)?;
    let lib = originals
        .get(Path::new("src/lib.rs"))
        .cloned()
        .unwrap_or_default();
    let planted = format!("{lib}\n#[cfg(target_feature = \"crt-static\")]\nmod musl_only;\n");
    let found = super::musl_key_uses(Path::new("src/lib.rs"), &planted, &keys);
    if found.len() != 1
        || !matches!(found.first(), Some(Violation::Rule { what, .. }) if *what == super::MUSL_KEY)
    {
        return Err(Error::self_test_findings(
            CHECK,
            "a module gated on crt-static, which only musl targets set",
            &found,
        ));
    }
    if !super::musl_key_uses(Path::new("src/lib.rs"), &lib, &keys).is_empty() {
        return Err(Error::self_test(
            CHECK,
            "the crate root, unplanted, naming a musl key",
            Vec::new(),
        ));
    }
    writeln!(
        output,
        "caught: a module gated on crt-static, which only musl targets set"
    )
    .map_err(Error::io("report check-os self-test"))
}

/// The wipe's write changed in the code and in `sites.json` alike to a
/// same-named write elsewhere (`shadow::write_volatile`, the last segment
/// kept), so the two agree: only the binding of the write block to the
/// row's `write(core::ptr::write_volatile, 1)` refuses it.
fn paired_write_case(
    originals: &BTreeMap<PathBuf, String>,
    adr: &str,
    inventory: &Inventory,
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
) -> Result<(), Error> {
    const CASE: &str = "the wipe's write changed in the code and in sites.json alike";
    const SUBSTITUTE: &str = "shadow::write_volatile";
    let edits = [replace(
        "src/mem_wipe.rs",
        WIPE_BLOCK,
        "unsafe { shadow::write_volatile(byte, 0) }",
    )];
    let mut changed = inventory.clone();
    for row in changed.rows.iter_mut().filter(|row| row.id == "mem-wipe") {
        if let Some(code) = row.code.as_mut() {
            for block in &mut code.blocks {
                SUBSTITUTE.clone_into(&mut block.operation);
            }
        }
    }
    let found = check_edited(originals, &edits, &changed, compiled)?;
    // The copy's own rule binds a write block to `core`'s volatile write
    // too; nothing else of the copy departs.
    let problems = super::inventory::problems(&changed, adr);
    if problems.iter().any(|problem| !problem.contains(SUBSTITUTE)) {
        return Err(Error::self_test(CHECK, CASE, problems));
    }
    let caught = bound_only(&found, "mem-wipe", SUBSTITUTE, "core::ptr::write_volatile");
    if caught {
        Ok(())
    } else {
        Err(Error::self_test_findings(CHECK, CASE, &found))
    }
}

/// Whether every violation in `found` is a binding of row `id` to its
/// clauses naming the planted `added` or the required `missing`, and both
/// are named: the code and the copy agree, so only the binding catches it,
/// both ways.
fn bound_only(found: &[Violation], id: &str, added: &str, missing: &str) -> bool {
    let binding = |violation: &Violation, name: &str| {
        matches!(violation, Violation::Binding { id: row, what, .. }
            if row == id && what.contains(name))
    };
    found
        .iter()
        .all(|violation| binding(violation, added) || binding(violation, missing))
        && found.iter().any(|violation| binding(violation, added))
        && found.iter().any(|violation| binding(violation, missing))
}

/// A change made to the code and to `sites.json` alike, so the two agree:
/// `clock_settime` declared and called in place of `clock_gettime`. Only
/// the binding of the code to the ADR's own row can catch it.
fn paired_case(
    originals: &BTreeMap<PathBuf, String>,
    adr: &str,
    inventory: &Inventory,
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
) -> Result<(), Error> {
    const CASE: &str = "a declaration changed in the code and in sites.json alike";
    let edits = [
        replace(
            "src/linux_clock/abi/foreign.rs",
            "fn clock_gettime(",
            "fn clock_settime(",
        ),
        replace(
            "src/linux_clock/abi.rs",
            "use foreign::clock_gettime;",
            "use foreign::clock_settime;",
        ),
        replace(
            "src/linux_clock/abi.rs",
            "use stand_in::clock_gettime;",
            "use stand_in::clock_settime;",
        ),
        replace(
            "src/linux_clock.rs",
            "abi::clock_gettime(",
            "abi::clock_settime(",
        ),
    ];
    let mut changed = inventory.clone();
    for row in changed
        .rows
        .iter_mut()
        .filter(|row| row.id == "linux-clock")
    {
        if let Some(code) = row.code.as_mut() {
            for item in code
                .extern_blocks
                .iter_mut()
                .flat_map(|block| &mut block.items)
            {
                "clock_settime".clone_into(&mut item.name);
            }
            for block in &mut code.blocks {
                "abi::clock_settime".clone_into(&mut block.operation);
            }
        }
    }
    let found = check_edited(originals, &edits, &changed, compiled)?;
    let problems = super::inventory::problems(&changed, adr);
    if !problems.is_empty() {
        return Err(Error::self_test(CHECK, CASE, problems));
    }
    if bound_only(&found, "linux-clock", "clock_settime", "clock_gettime") {
        Ok(())
    } else {
        Err(Error::self_test_findings(CHECK, CASE, &found))
    }
}

/// The crate root's guard with its vendor, pointer-width, endian and ABI
/// predicates removed must accept targets outside the allowlist whose cfg
/// sets differ from every allowlisted one (32-bit, big-endian, other
/// vendors), which `check-os` refuses.
fn allowlist_case(lib: &str, cfgs: &BTreeMap<String, Cfg>) -> Result<(), Error> {
    const CASE: &str = "a crate root guard without its vendor and pointer-width predicates";
    let mut weakened = lib.to_owned();
    for predicate in [
        "target_pointer_width = \"64\",",
        "target_endian = \"little\",",
        "target_vendor = \"unknown\",",
        "target_vendor = \"pc\",",
    ] {
        weakened = weakened.replace(predicate, "");
    }
    if weakened == lib {
        return Err(Error::self_test(
            CHECK,
            CASE,
            vec!["the crate root has none of the predicates to remove".to_owned()],
        ));
    }
    let span = CRATE_ROOT_GUARD_SPAN;
    // Each of the four removed predicates takes four tokens.
    check_guard_span(&weakened, span.start..span.end - 16, CASE)?;
    let found = guard_found(&weakened, cfgs, CASE)?;
    let caught = ["x86_64-unikraft-linux-musl", "x86_64-win7-windows-msvc"]
        .iter()
        .all(|target| found.iter().any(|violation| names(violation, target)));
    if caught {
        Ok(())
    } else {
        Err(Error::self_test_findings(CHECK, CASE, &found))
    }
}

/// Checks the token span from `#` through `]` against the fixture's marked range.
/// The expected range tracks the live crate root's guard and accounts for
/// any planted edit.
fn check_guard_span(
    lib: &str,
    expected: std::ops::Range<usize>,
    case: &'static str,
) -> Result<(), Error> {
    let failure = |found: String| Error::self_test(CHECK, case, vec![found]);
    let tokens = tokens_with_strings(lib).map_err(|error| failure(error.to_string()))?;
    let found = allowlist_range(&tokens);
    if found.as_ref() == Some(&expected) {
        Ok(())
    } else {
        Err(failure(format!(
            "guard spans {found:?}, expected {expected:?}"
        )))
    }
}

/// The guard violations of crate root `lib` on `cfgs`.
fn guard_found(
    lib: &str,
    cfgs: &BTreeMap<String, Cfg>,
    case: &'static str,
) -> Result<Vec<Violation>, Error> {
    let guard = guard_of(lib).map_err(|error| Error::self_test(CHECK, case, vec![error]))?;
    Ok(guard_violations(&guard, cfgs, ALLOWLIST).0)
}

fn names(violation: &Violation, name: &str) -> bool {
    matches!(violation, Violation::Target { target, .. } if target == name)
}

/// The listed triple a planted gate drops or refuses.
const DROPPED: &str = "aarch64-pc-windows-msvc";

/// The test by which the gate accepts a target, as the build script
/// writes it.
const ACCEPTS: &str = "TARGETS.contains(&target.as_str())";

/// What the check found, as the gate's two checks report it: the list
/// against the reference copy, or the gate's verdicts when run.
#[derive(Clone, Copy)]
enum Kind {
    /// A list problem naming the triple.
    List,
    /// A verdict on the triple (or the special value of that name).
    Verdict,
}

/// Whether `violation` is of `kind` and about `name`.
fn about(violation: &Violation, kind: Kind, name: &str) -> bool {
    match (kind, violation) {
        (Kind::List, Violation::Target { target, what }) => {
            target == GATE && what.starts_with(&format!("{name}: "))
        }
        (Kind::Verdict, Violation::Target { target, .. }) => target == name,
        _ => false,
    }
}

/// The target name of a violation about the gate as a whole.
const GATE: &str = "the build script's gate";

/// A planted copy of the build script, by its edits (each `from`, there
/// once, replaced by `to`), and what the check must find: violations of
/// one kind only, about one name, or every listed triple.
struct GateCase {
    name: &'static str,
    edits: &'static [(&'static str, &'static str)],
    kind: Kind,
    /// The name every violation is about; `None` for every listed triple,
    /// each with at least one violation.
    about: Option<&'static str>,
}

const GATE_CASES: &[GateCase] = &[
    GateCase {
        name: "a gate list missing one listed triple, while its code still accepts it",
        edits: &[
            ("[&str; 7]", "[&str; 6]"),
            ("    \"aarch64-pc-windows-msvc\",\n", ""),
            (
                ACCEPTS,
                "(TARGETS.contains(&target.as_str()) || target == \"aarch64-pc-windows-msvc\")",
            ),
        ],
        kind: Kind::List,
        about: Some(DROPPED),
    },
    GateCase {
        name: "a gate that refuses one listed triple, while its list still names it",
        edits: &[(
            ACCEPTS,
            "TARGETS.contains(&target.as_str()) && target != \"aarch64-pc-windows-msvc\"",
        )],
        kind: Kind::Verdict,
        about: Some(DROPPED),
    },
    GateCase {
        name: "a gate that prints the target unescaped",
        edits: &[("format!(\"{target:?}\")", "target")],
        kind: Kind::Verdict,
        about: Some(LINE_BREAK),
    },
    GateCase {
        name: "a gate whose rerun rule names more than the build script",
        edits: &[(
            "    println!(\"cargo::rerun-if-changed=build.rs\");\n",
            "    println!(\"cargo::rerun-if-changed=build.rs\");\n    \
             println!(\"cargo::rerun-if-changed=src\");\n",
        )],
        kind: Kind::Verdict,
        about: None,
    },
];

/// The verdict check's name for its line-break value.
const LINE_BREAK: &str = "a TARGET holding a line break";

/// Whether `found` is what `case` planted.
fn as_planted(case: &GateCase, found: &[Violation]) -> bool {
    match case.about {
        // The unescaped gate also prints every refused triple unquoted;
        // the line break must be among what is found, and only verdicts.
        Some(LINE_BREAK) => {
            found
                .iter()
                .any(|violation| about(violation, case.kind, LINE_BREAK))
                && found.iter().all(|violation| !about_list(violation))
        }
        Some(name) => {
            !found.is_empty()
                && found
                    .iter()
                    .all(|violation| about(violation, case.kind, name))
        }
        None => {
            ALLOWLIST.iter().all(|target| {
                found
                    .iter()
                    .any(|violation| about(violation, case.kind, target))
            }) && found.iter().all(|violation| !about_list(violation))
        }
    }
}

fn about_list(violation: &Violation) -> bool {
    matches!(violation, Violation::Target { target, .. } if target == GATE)
}

/// How many cases `target_cases` plants.
const TARGET_CASES: usize = GATE_CASES.len() + 5;

/// What the build and target cases are planted in and checked against.
struct Planting<'a> {
    context: &'a Context<'a>,
    /// This process's own fixture directory, emptied first.
    scratch: PathBuf,
    originals: &'a BTreeMap<PathBuf, String>,
    targets: Vec<String>,
    script: String,
    lib: String,
}

impl Planting<'_> {
    /// What the gate's check finds in `planted`, a build script written
    /// under the fixture directory for `case`.
    fn gate_found(&self, case: &str, planted: &str) -> Result<Vec<Violation>, Error> {
        let dir = self.scratch.join(case.replace(' ', "-"));
        let script = dir.join(BUILD_SCRIPT);
        fixture::write_file(&script, planted)?;
        let mut found = Vec::new();
        gate_violations(
            self.context.pinned,
            self.context.root,
            &script,
            &dir.join("gate"),
            &self.targets,
            &mut found,
        )?;
        Ok(found)
    }
}

/// Point 5.3's negative tests, each run through the check's own functions
/// on a planted copy of the build script or the crate root, each planting
/// one change: a gate whose code accepts one cfg-equal extra triple (its
/// verdict; also built through Cargo) and one whose list names it (the list
/// check); a gate list missing one listed triple; a gate that refuses one
/// listed triple; and a guard widened by one target. With a gate that prints
/// the target unescaped, one that names more than itself in its rerun rule,
/// and a crate-level attribute that removes the guard, which the compiler
/// confirms. An isolated build also gives the comparison a real file the
/// production walk skips.
fn target_cases(
    context: &Context<'_>,
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    unlisted: &[String],
    output: &mut impl Write,
) -> Result<(), Error> {
    let text = |path: &str| originals.get(Path::new(path)).cloned().unwrap_or_default();
    let planting = Planting {
        context,
        scratch: fixture::fresh_dir(context.target_dir, "check-os-targets")?,
        originals,
        targets: context.cfgs.keys().cloned().collect(),
        script: text(BUILD_SCRIPT),
        lib: text("src/lib.rs"),
    };
    let result = unscanned_case(&planting, inventory, output)
        .and_then(|()| planted_cases(&planting, unlisted, output));
    fixture::remove_dir(&planting.scratch)?;
    result
}

/// Cargo sees the module imported from the directory `crate_files` skips.
/// The comparison must catch both the import and the omitted source file.
fn unscanned_case(
    planting: &Planting<'_>,
    inventory: &Inventory,
    output: &mut impl Write,
) -> Result<(), Error> {
    const CLEAN: &str = "the compiled-file fixture without the plant";
    const CASE: &str = "a compiled file this check did not scan";
    const TARGET: &str = "aarch64-unknown-linux-gnu";
    const FILE: &str = "target/unscanned.rs";

    let mut sources = planting.originals.clone();
    sources.insert(
        PathBuf::from(FILE),
        include_str!("../../tests/fixtures/os/unscanned.rs").to_owned(),
    );
    let lib = planting.lib.trim_end();
    sources.insert(
        PathBuf::from("src/lib.rs"),
        format!("{lib}\n\n#[path = \"../{FILE}\"]\npub mod unscanned;\n"),
    );
    let expected = [
        Violation::Rule {
            file: PathBuf::from("src/lib.rs"),
            line: lib.lines().count() + 2,
            what: scan::HIDDEN,
        },
        Violation::NotScanned {
            target: TARGET.to_owned(),
            file: PathBuf::from(FILE),
        },
    ];

    for (name, case, sources, expected) in [
        ("unscanned-clean", CLEAN, planting.originals, &[][..]),
        ("unscanned-planted", CASE, &sources, expected.as_slice()),
    ] {
        let pinned = planting.context.pinned;
        let dir = planting.scratch.join(name);
        let workspace = write_package(pinned, &dir, sources, &planting.script)?;
        let read = package_inputs(pinned, &workspace, TARGET, case)?;
        let has_plant = !expected.is_empty();
        let names_plant = read.contains(Path::new(FILE));
        if names_plant != has_plant {
            return Err(Error::self_test(
                CHECK,
                case,
                vec![format!(
                    "Cargo built {TARGET}; dep-info membership of {FILE} was {names_plant}, \
                     expected {has_plant}"
                )],
            ));
        }

        let mut found = Vec::new();
        let mut unread = Vec::new();
        let scanned = crate_files(&workspace.root, &mut found, &mut unread);
        Error::verdict::<Violation, _>(CHECK, &[], &unread)?;
        let compiled = BTreeMap::from([(TARGET.to_owned(), read)]);
        found.extend(compare(inventory, &scanned, &compiled).violations);
        if found != expected {
            return Err(Error::self_test_findings(CHECK, case, &found));
        }
        if has_plant {
            let violations: Vec<_> = found.iter().map(ToString::to_string).collect();
            report_caught(
                output,
                case,
                &format!(
                    "Cargo built {TARGET}; dep-info names {FILE}; exactly {} violations:\n  {}",
                    found.len(),
                    violations.join("\n  ")
                ),
            )?;
        } else {
            writeln!(output, "passed: {case} (Cargo built {TARGET})")
                .map_err(Error::io("report check-os self-test"))?;
        }
    }
    Ok(())
}

/// Builds the fixture's library into its own target directory and reads
/// the matching Cargo artifact's dep-info through the production reader.
fn package_inputs(
    pinned: &Pinned,
    workspace: &Workspace,
    target: &str,
    case: &'static str,
) -> Result<BTreeSet<PathBuf>, Error> {
    let dir = &workspace.root;
    match files_for(Some(pinned), workspace, dir, &dir.join("target"), target)? {
        Built::Files(files) => Ok(files),
        Built::Refused(error) => Err(Error::self_test(
            CHECK,
            case,
            vec![format!("{target}: {error}")],
        )),
    }
}

/// The cases of `target_cases`, in `planting`'s fixture directory.
fn planted_cases(
    planting: &Planting<'_>,
    unlisted: &[String],
    output: &mut impl Write,
) -> Result<(), Error> {
    let clean = planting.gate_found("the build script", &planting.script)?;
    if !clean.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "the build script, unplanted",
            &clean,
        ));
    }
    extra_cases(planting, unlisted, output)?;
    for case in GATE_CASES {
        let mut planted = planting.script.clone();
        for (from, to) in case.edits {
            planted = plant(&planted, from, to, case.name)?;
        }
        let found = planting.gate_found(case.name, &planted)?;
        if !as_planted(case, &found) {
            return Err(Error::self_test_findings(CHECK, case.name, &found));
        }
        report_caught(output, case.name, &first(&found))?;
    }
    widened_case(planting, output)?;
    crate_attribute_case(planting, output)
}

fn report_caught(output: &mut impl Write, case: &str, found: &str) -> Result<(), Error> {
    writeln!(output, "caught: {case}: {found}").map_err(Error::io("report check-os self-test"))
}

/// Two gates for the first of `unlisted`, a target whose cfg set equals a
/// listed one's, each planting one change. One accepts it in its code,
/// its list unchanged: only the verdict check catches it, and Cargo, given
/// a package holding that script, must show it ran the script to success
/// for that target (its `build-script-executed` report), and
/// `cargo_problem` must refuse the result, whether the build then failed
/// or not. The other names it in its list while its code still refuses
/// it: only the list check catches it.
fn extra_cases(
    planting: &Planting<'_>,
    unlisted: &[String],
    output: &mut impl Write,
) -> Result<(), Error> {
    const ACCEPTED: &str = "a gate whose code accepts one cfg-equal extra triple";
    const LISTED: &str = "a gate list naming one cfg-equal extra triple, while its code refuses it";
    let extra = unlisted.first().ok_or(Error::self_test(
        CHECK,
        ACCEPTED,
        vec!["no target has the cfg set of a listed one to plant".to_owned()],
    ))?;

    let accepting = plant(
        &planting.script,
        ACCEPTS,
        &format!("({ACCEPTS} || target == \"{extra}\")"),
        ACCEPTED,
    )?;
    let found = planting.gate_found(ACCEPTED, &accepting)?;
    if found.is_empty()
        || !found
            .iter()
            .all(|violation| about(violation, Kind::Verdict, extra))
    {
        return Err(Error::self_test_findings(CHECK, ACCEPTED, &found));
    }
    let package = planting.scratch.join("package");
    let planted = write_package(
        planting.context.pinned,
        &package,
        planting.originals,
        &accepting,
    )?;
    let manifest = package.join("Cargo.toml");
    let run = gate::cargo_run(
        planting.context.pinned,
        planting.context.root,
        &manifest,
        &super::crate_member(&planted)?.id,
        false,
        extra,
        &package.join("target"),
    )?;
    // Whatever Cargo's exit status (a target whose standard library is
    // installed may build), the planted script must have run to success
    // for it, and the check must refuse the result.
    let problem = gate::cargo_problem(&run, extra);
    let Some(problem) = problem.filter(|_| run.script_accepted) else {
        return Err(Error::self_test(
            CHECK,
            ACCEPTED,
            vec![format!(
                "Cargo did not report the planted script run to success for {extra}, or the \
                 check accepted the result: {}",
                crate::pure::first_error(run.stderr.as_bytes())
            )],
        ));
    };
    report_caught(
        output,
        ACCEPTED,
        &format!("{}; through Cargo ({extra}): {problem}", first(&found)),
    )?;

    let listed = plant(
        &planting.script,
        "const TARGETS: [&str; 7] = [",
        &format!("const TARGETS: [&str; 8] = [\n    \"{extra}\","),
        LISTED,
    )?;
    let listed = plant(
        &listed,
        ACCEPTS,
        &format!("{ACCEPTS} && target != \"{extra}\""),
        LISTED,
    )?;
    let found = planting.gate_found(LISTED, &listed)?;
    if found.is_empty()
        || !found
            .iter()
            .all(|violation| about(violation, Kind::List, extra))
    {
        return Err(Error::self_test_findings(CHECK, LISTED, &found));
    }
    report_caught(output, LISTED, &first(&found))
}

/// The crate root's guard widened by one target, `x86_64-unknown-freebsd`:
/// the guard's verdict disagrees with the list's on that target alone.
fn widened_case(planting: &Planting<'_>, output: &mut impl Write) -> Result<(), Error> {
    const CASE: &str = "a guard widened by one target";
    let planted = plant(
        &planting.lib,
        "        all(\n            target_os = \"macos\",",
        "        all(target_os = \"freebsd\", target_arch = \"x86_64\"),\n        all(\n            \
         target_os = \"macos\",",
        CASE,
    )?;
    let span = CRATE_ROOT_GUARD_SPAN;
    // The extra target clause adds eleven tokens.
    check_guard_span(&planted, span.start..span.end + 11, CASE)?;
    let found = guard_found(&planted, planting.context.cfgs, CASE)?;
    if !matches!(found.as_slice(), [violation] if names(violation, "x86_64-unknown-freebsd")) {
        return Err(Error::self_test_findings(CHECK, CASE, &found));
    }
    report_caught(output, CASE, &first(&found))
}

/// A crate-level attribute that removes the crate, and the guard with it,
/// on every target. The guard reader refuses it; the pinned compiler
/// confirms the attribute matters: the crate root up to its guard, built
/// for a toolchain target outside the list, fails with the guard's error
/// as written and builds once the attribute is planted.
fn crate_attribute_case(planting: &Planting<'_>, output: &mut impl Write) -> Result<(), Error> {
    const CASE: &str = "a crate-level attribute that removes the crate and its guard";
    const ATTRIBUTE: &str = "#![cfg_attr(not(target_pointer_width = \"128\"), cfg(any()))]\n";
    const ATTRIBUTE_TOKENS: usize = 20;
    let fail = |found: String| Error::self_test(CHECK, CASE, vec![found]);
    let guard_at = planting
        .lib
        .find("#[cfg(not(all(")
        .ok_or_else(|| fail("the crate root has no guard to plant before".to_owned()))?;
    let planted = format!(
        "{}{ATTRIBUTE}{}",
        planting.lib.get(..guard_at).unwrap_or_default(),
        planting.lib.get(guard_at..).unwrap_or_default()
    );
    let span = CRATE_ROOT_GUARD_SPAN;
    check_guard_span(
        &planted,
        span.start + ATTRIBUTE_TOKENS..span.end + ATTRIBUTE_TOKENS,
        CASE,
    )?;
    let Err(refused) = guard_of(&planted) else {
        return Err(fail(
            "the guard reader accepted the planted root".to_owned(),
        ));
    };
    let toolchain = fs::read_to_string(planting.context.root.join("rust-toolchain.toml"))
        .map_err(Error::path_io("read toolchain file", planting.context.root))?;
    let target = toolchain_targets(&toolchain)?
        .into_iter()
        .find(|target| !ALLOWLIST.contains(&target.as_str()))
        .ok_or_else(|| fail("rust-toolchain.toml names no target outside the list".to_owned()))?;
    let clean = compile_probe(planting, "probe-clean", &planting.lib, &target)?;
    let suppressed = compile_probe(planting, "probe-planted", &planted, &target)?;
    match (clean, suppressed) {
        (Err(error), Ok(())) if error.contains(super::ALLOWLIST_ERROR) => report_caught(
            output,
            CASE,
            &format!(
                "{refused}; the compiler, for {target}, refuses the root as written and builds \
                 it with the attribute"
            ),
        ),
        (clean, suppressed) => Err(fail(format!(
            "the compiler for {target}: as written {clean:?}, with the attribute {suppressed:?}"
        ))),
    }
}

/// Compiles the crate root `lib` up to the end of its guard, alone, for
/// `target` with the pinned compiler; `Err` holds the compiler's errors.
fn compile_probe(
    planting: &Planting<'_>,
    name: &str,
    lib: &str,
    target: &str,
) -> Result<Result<(), String>, Error> {
    const END: &str = "compile_error!(";
    let end = lib
        .find(END)
        .and_then(|start| lib.get(start..)?.find(");").map(|close| start + close + 2))
        .ok_or(Error::self_test(
            CHECK,
            "a crate-level attribute that removes the crate and its guard",
            vec!["the crate root has no compile_error! call".to_owned()],
        ))?;
    let dir = planting.scratch.join(name);
    let source = dir.join("lib.rs");
    fixture::write_file(
        &source,
        &format!("{}\n", lib.get(..end).unwrap_or_default()),
    )?;
    let output = Command::new(&planting.context.pinned.rustc)
        .current_dir(planting.context.root)
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .args(["--crate-name", "probe", "--target", target, "--out-dir"])
        .arg(&dir)
        .arg(&source)
        .output()
        .map_err(Error::io("run rustc on a crate root probe"))?;
    if output.status.success() {
        Ok(Ok(()))
    } else {
        Ok(Err(String::from_utf8_lossy(&output.stderr).into_owned()))
    }
}

/// `text` with its one `from` replaced by `to`.
pub(super) fn plant(text: &str, from: &str, to: &str, case: &'static str) -> Result<String, Error> {
    fixture::replace_one(text, from, to).map_err(|_| {
        Error::self_test(
            CHECK,
            case,
            vec![format!("the text to replace is not there once: {from:?}")],
        )
    })
}

fn first(found: &[Violation]) -> String {
    found.first().map_or_else(String::new, ToString::to_string)
}

/// Writes an isolated `ironafs-os` package with these sources and build
/// script, and reads its Cargo metadata with the pinned compiler.
fn write_package(
    pinned: &Pinned,
    dir: &Path,
    originals: &BTreeMap<PathBuf, String>,
    script: &str,
) -> Result<Workspace, Error> {
    for (path, text) in originals {
        fixture::write_file(&dir.join(path), text)?;
    }
    fixture::write_file(&dir.join(BUILD_SCRIPT), script)?;
    let manifest = dir.join("Cargo.toml");
    fixture::write_file(
        &manifest,
        "[package]\nname = \"ironafs-os\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\
         build = \"build.rs\"\npublish = false\n\n[workspace]\n",
    )?;
    metadata::load_in(Some(&manifest), &[], |command| {
        pin::pin_cargo(command, pinned);
    })
}

/// The crate's `.rs` files, relative to its directory, with their text.
fn read_crate(crate_dir: &Path) -> Result<BTreeMap<PathBuf, String>, Error> {
    let mut files = BTreeMap::new();
    for file in rust_files(crate_dir, &|_| false)? {
        let text = fs::read_to_string(&file).map_err(Error::path_io("read source file", &file))?;
        files.insert(
            file.strip_prefix(crate_dir).unwrap_or(&file).to_path_buf(),
            text,
        );
    }
    Ok(files)
}

/// Applies `edits` to copies of `originals` and runs the comparison. An
/// edit whose text is not found is a failure of the self-test itself: the
/// case would plant nothing.
fn check_edited(
    originals: &BTreeMap<PathBuf, String>,
    edits: &[Edit],
    inventory: &Inventory,
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
) -> Result<Vec<Violation>, Error> {
    let (files, compiled) = planted_files(originals, edits, compiled)?;
    Ok(compare(inventory, &files, &compiled).violations)
}

/// Applies `edits` to `texts`: each replaces its one `from` in its file, or
/// adds its file. An edit whose text is not found fails: it would plant
/// nothing.
pub(crate) fn apply(texts: &mut BTreeMap<PathBuf, String>, edits: &[Edit]) -> Result<(), Error> {
    for edit in edits {
        let path = PathBuf::from(edit.file);
        if edit.from.is_empty() {
            texts.insert(path, edit.to.to_owned());
            continue;
        }
        let planted = texts
            .get(&path)
            .and_then(|text| fixture::replace_one(text, edit.from, edit.to).ok())
            .ok_or(Error::self_test(
                CHECK,
                edit.file,
                vec![format!(
                    "the text to plant over is not in the file once: {}",
                    edit.from
                )],
            ))?;
        texts.insert(path, planted);
    }
    Ok(())
}

/// The crate's files with `edits` planted, scanned, and the compiled sets
/// with the files the edits compile.
fn planted_files(
    originals: &BTreeMap<PathBuf, String>,
    edits: &[Edit],
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
) -> Result<(Vec<CrateFile>, super::Compiled), Error> {
    let mut texts = originals.clone();
    let mut compiled = compiled.clone();
    for edit in edits {
        for target in edit.compiled_on {
            if let Some(files) = compiled.get_mut(*target) {
                files.insert(PathBuf::from(edit.file));
            }
        }
    }
    apply(&mut texts, edits)?;
    let mut files = Vec::new();
    for (path, text) in texts {
        files.push(CrateFile::read(path, &text).map_err(|error| {
            Error::self_test(CHECK, "reading a planted file", vec![error.to_string()])
        })?);
    }
    Ok((files, compiled))
}

/// Writes a small tree, `ironafs-os` and another crate, and proves the
/// confinement rule finds `unsafe`, a foreign declaration and `#[link]` in
/// the other crate and nothing in the crate allowed to hold them, nor in a
/// string or a comment. Returns the number of cases.
fn outside_cases(target_dir: &Path) -> Result<usize, Error> {
    fixture::with_fresh_dir(target_dir, CHECK, outside_in)
}

/// What the confinement rule finds under `dir`, all of which it must read.
fn outside_found(dir: &Path, os_dir: &Path) -> Result<Vec<Violation>, Error> {
    let mut found = Vec::new();
    let mut unread = Vec::new();
    outside_violations(dir, os_dir, &mut found, &mut unread);
    Error::verdict::<Violation, _>(CHECK, &[], &unread)?;
    Ok(found)
}

fn outside_in(dir: &Path) -> Result<usize, Error> {
    let os_dir = dir.join("crates/ironafs-os");
    fixture::write_file(
        &os_dir.join("src/lib.rs"),
        "fn f() { unsafe { g() } }\n#[link(name = \"c\")]\nunsafe extern \"C\" { fn g(); }\n",
    )?;
    fixture::write_file(
        &dir.join("crates/other/src/lib.rs"),
        "//! Says unsafe only here.\nconst S: &str = \"unsafe extern\";\nextern crate alloc;\n",
    )?;
    let clean = outside_found(dir, &os_dir)?;
    if !clean.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "confinement: the clean tree",
            &clean,
        ));
    }
    let planted = [
        (
            "an unsafe block outside the crate",
            "fn f() { unsafe { g() } }\n",
        ),
        (
            "a foreign declaration outside the crate",
            "unsafe extern \"C\" { fn g(); }\n",
        ),
        (
            "a #[link] outside the crate",
            "#[link(name = \"c\")]\nfn f() {}\n",
        ),
        (
            "an unsafe impl in a test file outside the crate",
            "unsafe impl Send for S {}\n",
        ),
    ];
    for (name, source) in planted {
        let file = dir.join("crates/other/tests/planted.rs");
        fixture::write_file(&file, source)?;
        let found = outside_found(dir, &os_dir)?;
        let all_planted = !found.is_empty()
            && found.iter().all(|violation| {
                matches!(violation, Violation::Outside { file, .. }
                    if file == Path::new("crates/other/tests/planted.rs"))
            });
        if !all_planted {
            return Err(Error::self_test_findings(CHECK, name, &found));
        }
    }
    Ok(planted.len() + 1)
}
