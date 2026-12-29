// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The self-test's plants of the row clauses (ADR 0005, point 2): one
//! planted fault each, failing with its own diagnostic, and the pinned
//! list of gaps (`gaps`). The operand predicates' plants are the operand
//! check's own (#348).
//!
//! A plant in the crate's own code is made in the code and in the copy
//! alike (the row's record is rebuilt from the planted code), so the
//! comparison with the copy passes and only the clauses can catch it.
//! Faults no implemented row can carry are planted in the row 23 fixtures
//! (`tests/fixtures/os/`, never compiled) or in a row written for the case.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use super::{CHECK, Edit, apply, planted_files, replace};
use crate::Error;
use crate::os::binding::{self, Observed};
use crate::os::contract::Contract;
use crate::os::gaps;
use crate::os::inventory::{self, Block, BlockKind, Code, ExternBlock, Inventory, Row, Status};
use crate::os::operand::adoption::{
    ADOPTER, BOUND, EXTRA_GUARDED, EXTRA_REVIEWED, FORWARD, GUARD as PRODUCER_GUARD, HANDOFF,
    INDIRECT_GUARDED, INDIRECT_REVIEWED, OTHER_ADOPTER, OTHER_GUARD, PRODUCER, REVIEW_ORIGIN,
};
use crate::os::operand::array_output::{EXTRA_CALL, HELPER_BODY, INDIRECT_USE, OUTPUT_FORM};
use crate::os::operand::{LOCAL_USE, OBJECT_FORM, POINTEE_PROVENANCE, PREDICATE, VALUE_PROOF};
use crate::os::resolve::{COMPILER_FENCE as FENCE, Class, Modules};
use crate::os::scan::{self, ExternItem, SiteKind};
use crate::os::{Comparison, CrateFile, Violation, compare};
use crate::rust_source::tokens_with_strings;

/// The compiled sets of a check-os run.
type Compiled = BTreeMap<String, BTreeSet<PathBuf>>;

const LINUX_GNU: &str = "x86_64-unknown-linux-gnu";
const DARWIN: &str = "aarch64-apple-darwin";

/// A fault planted in the crate's code: the row it is a fault of, the
/// edits, and a phrase one of the row's clause problems must hold.
struct Plant {
    name: &'static str,
    row: &'static str,
    edits: &'static [Edit],
    expected: &'static str,
}

const PLANTS: &[Plant] = &[
    Plant {
        name: "a call the row names and the code lacks",
        row: "linux-udp6",
        edits: &[replace(
            "src/linux_udp6.rs",
            "unsafe { abi::bind(descriptor, address, length) }",
            "0",
        )],
        expected: "holds 0 call blocks of `bind` where the row requires 1",
    },
    Plant {
        name: "an unsafe impl of a trait or type the row does not name",
        row: "mem-wipe",
        edits: &[replace(
            "src/mem_wipe.rs",
            "fn zero(byte: &mut u8) {",
            "struct Shadow;\n\n#[expect(unsafe_code, reason = \"mem-wipe\")]\nunsafe impl Send for \
             Shadow {}\n\nfn zero(byte: &mut u8) {",
        )],
        expected: "holds an unsafe impl of `Send` for `Shadow`, which no term of the row allows",
    },
    Plant {
        name: "a block count that differs from the row's (a third prctl call)",
        row: "unix-nodump",
        edits: &[replace(
            "src/unix_nodump.rs",
            "fn dumpable() -> io::Result<i32> {",
            "fn twice() -> io::Result<i32> {\n    let option: c_int = PR_SET_DUMPABLE;\n    \
             #[expect(unsafe_code, reason = \"unix-nodump\")]\n    let status = unsafe { \
             abi::prctl(option, NOT_DUMPABLE, UNUSED, UNUSED, UNUSED) };\n    Ok(status)\n}\n\n\
             fn dumpable() -> io::Result<i32> {",
        )],
        expected: "holds 3 call blocks of `prctl` where the row requires 2",
    },
    Plant {
        name: "an adopting-block count that differs",
        row: "linux-udp6",
        edits: &[replace(
            "src/linux_udp6.rs",
            "fn restrict(",
            "fn adopt_again(descriptor: c_int) -> OwnedFd {\n    #[expect(unsafe_code, reason = \
             \"linux-udp6\")]\n    unsafe {\n        OwnedFd::from_raw_fd(descriptor)\n    }\n}\n\n\
             fn restrict(",
        )],
        expected: "holds 2 adoption blocks of `std::os::fd::OwnedFd::from_raw_fd` where the row \
                   requires 1",
    },
];

const CLOCK_SOURCE: &str = "src/linux_clock.rs";
const WIPE_SOURCE: &str = "src/mem_wipe.rs";
const WIPE_LOCAL_BYTE: &str = "wipe_writes_to_local_byte";

const SOURCE_PLANTS: &[Plant] = &[
    Plant {
        name: "clock_nonzero_local",
        row: "linux-clock",
        edits: &[replace(CLOCK_SOURCE, "tv_sec: 0,", "tv_sec: 1,")],
        expected: "failed: output operand is not an exclusive borrow of a zero-initialized local timespec",
    },
    Plant {
        name: "clock_ids_swapped",
        row: "linux-clock",
        edits: &[replace(
            CLOCK_SOURCE,
            "OsClock::Boot => CLOCK_BOOTTIME,\n        OsClock::Awake => CLOCK_MONOTONIC,",
            "OsClock::Boot => CLOCK_MONOTONIC,\n        OsClock::Awake => CLOCK_BOOTTIME,",
        )],
        expected: "failed: read must select the ABI clock id from OsClock",
    },
    Plant {
        name: "wipe_fence_before_loop",
        row: "mem-wipe",
        edits: &[replace(
            WIPE_SOURCE,
            concat!(
                "    for byte in buffer.iter_mut() {\n        zero(byte);\n    }\n",
                "    compiler_fence(Ordering::SeqCst);",
            ),
            concat!(
                "    compiler_fence(Ordering::SeqCst);\n",
                "    for byte in buffer.iter_mut() {\n        zero(byte);\n    }",
            ),
        )],
        expected: "failed: the sole SeqCst compiler fence must follow the slice loop",
    },
    Plant {
        name: WIPE_LOCAL_BYTE,
        row: "mem-wipe",
        edits: &[
            replace(
                WIPE_SOURCE,
                "let byte: *mut u8 = byte;",
                "let mut local = *byte;\n    let out: *mut u8 = &raw mut local;",
            ),
            replace(
                WIPE_SOURCE,
                "write_volatile(byte, 0)",
                "write_volatile(out, 0)",
            ),
        ],
        expected: "failed: the wipe helper must write zero directly through its exclusive byte reference",
    },
    Plant {
        name: "clock_intervening_call",
        row: "linux-clock",
        edits: &[replace(
            CLOCK_SOURCE,
            "        return Err(io::Error::last_os_error());",
            "        let _ = read_clock(clock);\n        return Err(io::Error::last_os_error());",
        )],
        expected: "failed: clock status must be checked immediately and capture errno on every nonzero result",
    },
    Plant {
        name: "clock_checks_only_negative_status",
        row: "linux-clock",
        edits: &[replace(CLOCK_SOURCE, "if status != 0", "if status < 0")],
        expected: "failed: clock status must be checked immediately and capture errno on every nonzero result",
    },
    Plant {
        name: "clock_inverted_fields",
        row: "linux-clock",
        edits: &[replace(
            CLOCK_SOURCE,
            "(time.tv_sec, time.tv_nsec)",
            "(time.tv_nsec, time.tv_sec)",
        )],
        expected: "failed: clock output must be forwarded as seconds then nanoseconds",
    },
    Plant {
        name: "clock_suppressed_read_error",
        row: "linux-clock",
        edits: &[replace(
            CLOCK_SOURCE,
            "nanos(clock, time)",
            "nanos(clock, time.or(Ok((0, 0))))",
        )],
        expected: "failed: read_clock must forward the read result to nanos",
    },
    Plant {
        name: "clock_unchecked_arithmetic",
        row: "linux-clock",
        edits: &[replace(
            "src/clock.rs",
            "whole\n        .checked_mul(NANOS_PER_SECOND)\n        .and_then(|total| total.checked_add(part))\n        .ok_or(ClockError::Overflow { clock })",
            "Ok(whole * NANOS_PER_SECOND + part)",
        )],
        expected: "failed: nanos must reject invalid fields and check arithmetic",
    },
    Plant {
        name: "clock_helper_used_by_child",
        row: "linux-clock",
        edits: &[
            replace(CLOCK_SOURCE, "mod abi;", "mod abi;\nmod extra;"),
            super::add("src/linux_clock/extra.rs", "use super::read;", &[]),
        ],
        expected: "failed: private helper has an additional or unresolved production use",
    },
    Plant {
        name: "wipe_helper_used_by_child",
        row: "mem-wipe",
        edits: &[
            replace(
                WIPE_SOURCE,
                "use core::sync::atomic::{Ordering, compiler_fence};",
                "mod extra;\nuse core::sync::atomic::{Ordering, compiler_fence};",
            ),
            super::add("src/mem_wipe/extra.rs", "use super::zero;", &[]),
        ],
        expected: "failed: private helper has an additional or unresolved production use",
    },
    Plant {
        name: "clock_macro_import",
        row: "linux-clock",
        edits: &[replace(
            "src/clock.rs",
            "use std::io;",
            "use std::io;\nstd::cfg_select! { true => { use std::result::Result::Err; } }",
        )],
        expected: "failed: nanos must reject invalid fields and check arithmetic",
    },
    Plant {
        name: "clock_local_try_from_trait",
        row: "linux-clock",
        edits: &[replace(
            "src/clock.rs",
            "use std::io;",
            "use std::io;\ntrait TryFrom<T> {}",
        )],
        expected: "failed: nanos must reject invalid fields and check arithmetic",
    },
    Plant {
        name: "clock_site_moved_to_child",
        row: "linux-clock",
        edits: &[
            super::add(
                CLOCK_SOURCE,
                "mod abi;\nmod inner;\nuse crate::clock::{ClockError, OsClock, nanos};\n\
                 pub fn read_clock(clock: OsClock) -> Result<u64, ClockError> { inner::read_clock(clock) }",
                &[],
            ),
            super::add(
                "src/linux_clock/inner.rs",
                include_str!("../../../../ironafs-os/src/linux_clock.rs"),
                &[],
            ),
            replace(
                "src/linux_clock/inner.rs",
                "use crate::clock::{ClockError, OsClock, nanos};",
                "use super::{ClockError, OsClock, nanos};",
            ),
            replace("src/linux_clock/inner.rs", "mod abi;", "use super::abi;"),
            replace(
                "src/linux_clock/inner.rs",
                "use abi::{CLOCK_BOOTTIME, CLOCK_MONOTONIC, timespec};",
                "use super::abi::{CLOCK_BOOTTIME, CLOCK_MONOTONIC, timespec};",
            ),
        ],
        expected: "failed: read_clock must be the exported linux_clock::read_clock",
    },
    Plant {
        name: "wipe_site_moved_to_child",
        row: "mem-wipe",
        edits: &[
            super::add(
                WIPE_SOURCE,
                "mod inner;\npub fn wipe(buffer: &mut [u8]) { inner::wipe(buffer); }",
                &[],
            ),
            super::add(
                "src/mem_wipe/inner.rs",
                include_str!("../../../../ironafs-os/src/mem_wipe.rs"),
                &[],
            ),
        ],
        expected: "failed: wipe must be the exported mem_wipe::wipe",
    },
];

/// Runs every clause plant; returns how many it ran.
///
/// # Errors
///
/// The first plant that did not fail with its own diagnostic.
pub(super) fn run(
    root: &Path,
    originals: &BTreeMap<PathBuf, String>,
    adr: &str,
    inventory: &Inventory,
    compiled: &Compiled,
    output: &mut impl Write,
) -> Result<usize, Error> {
    let mut ran = 0;
    let mut report = |output: &mut dyn Write, name: &str, found: &str| {
        ran += 1;
        writeln!(output, "caught: {name}: {found}").map_err(Error::io("report check-os self-test"))
    };
    for plant in PLANTS {
        let found = code_plant(plant, originals, inventory, compiled)?;
        report(output, plant.name, &found)?;
    }
    let found = other_target(originals, inventory, compiled)?;
    report(
        output,
        "a call the row allows on another target but not this one",
        &found,
    )?;
    let found = unreadable(adr, inventory)?;
    report(output, "a row text the check cannot read", &found)?;
    let found = impl_count()?;
    report(
        output,
        "an unsafe impl count that differs (its raw-dylib link passing)",
        &found,
    )?;
    let found = historical(root)?;
    report(output, "row 23 as it stood at bcd0495", &found)?;
    gap_cases(inventory, compiled)?;
    report(
        output,
        "a gap the pinned list does not hold, and a pinned entry that is no longer a gap",
        "both diagnostics",
    )?;
    Ok(ran
        + source_cases(originals, inventory, compiled, output)?
        + operand_cases(root, originals, inventory, compiled, output)?)
}

/// The clause problem of `problems` holding `expected`, or the self-test
/// failure naming the plant.
fn expect(name: &'static str, problems: &[String], expected: &str) -> Result<String, Error> {
    problems
        .iter()
        .find(|problem| problem.contains(expected))
        .cloned()
        .ok_or_else(|| {
            Error::self_test(
                CHECK,
                name,
                std::iter::once(format!("expected a problem holding: {expected}"))
                    .chain(problems.iter().cloned())
                    .collect(),
            )
        })
}

/// The clause problems of `row`, or a failure if anything else departs.
fn clause_problems(
    name: &'static str,
    row: &str,
    found: Vec<Violation>,
) -> Result<Vec<String>, Error> {
    let mut problems = Vec::new();
    let mut other = Vec::new();
    for violation in found {
        match violation {
            Violation::Binding { id, what, .. } if id == row => problems.push(what),
            other_violation => other.push(other_violation.to_string()),
        }
    }
    if other.is_empty() {
        Ok(problems)
    } else {
        Err(Error::self_test(CHECK, name, other))
    }
}

/// The record of `row` rebuilt from the sites `files` hold for it.
pub(crate) fn record_of(row: &str, code: &Code, files: &[CrateFile]) -> Code {
    let mut extern_blocks = Vec::new();
    let mut blocks = Vec::new();
    let mut impls = Vec::new();
    let sites = files
        .iter()
        .flat_map(|file| &file.scan.sites)
        .filter(|site| site.id.as_deref() == Some(row));
    for site in sites {
        match &site.kind {
            SiteKind::Extern { abi, link, items } => extern_blocks.push(ExternBlock {
                abi: abi.clone(),
                link: link.clone(),
                items: items
                    .iter()
                    .map(|item| ExternItem {
                        name: item.name.clone(),
                        safe: item.safe,
                    })
                    .collect(),
            }),
            SiteKind::Block {
                operation,
                arguments,
            } => blocks.push(Block {
                kind: BlockKind::of(operation),
                operation: operation.clone(),
                arguments: arguments.clone(),
            }),
            SiteKind::Impl {
                trait_path,
                self_type,
            } => impls.push((trait_path.clone(), self_type.clone())),
            SiteKind::StandInFn => {}
        }
    }
    Code {
        extern_blocks,
        blocks,
        impls,
        ..code.clone()
    }
}

/// `inventory` with `row`'s record rebuilt from `files`.
fn recorded(inventory: &Inventory, row: &str, files: &[CrateFile]) -> Inventory {
    let mut changed = inventory.clone();
    for entry in changed.rows.iter_mut().filter(|entry| entry.id == row) {
        if let Some(code) = &entry.code {
            entry.code = Some(record_of(row, code, files));
        }
    }
    changed
}

fn code_plant(
    plant: &Plant,
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &Compiled,
) -> Result<String, Error> {
    let (files, compiled) = planted_files(originals, plant.edits, compiled)?;
    let changed = recorded(inventory, plant.row, &files);
    let problems = clause_problems(
        plant.name,
        plant.row,
        compare(&changed, &files, &compiled).violations,
    )?;
    expect(plant.name, &problems, plant.expected)
}

/// `unix-nodump` implemented on macOS, with its Linux code compiled
/// there: `prctl`, which the row allows only on Linux, fails.
fn other_target(
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &Compiled,
) -> Result<String, Error> {
    const NAME: &str = "a call the row allows on another target but not this one";
    let (files, mut compiled) = planted_files(originals, &[], compiled)?;
    let module: Vec<PathBuf> = files
        .iter()
        .map(|file| file.path.clone())
        .filter(|path| {
            crate::os::in_module(path, "unix_nodump")
                && !path.to_string_lossy().contains("stand_in")
                && !path.to_string_lossy().contains("tests")
        })
        .collect();
    compiled
        .entry(DARWIN.to_owned())
        .or_default()
        .extend(module);
    let mut changed = inventory.clone();
    for row in changed
        .rows
        .iter_mut()
        .filter(|row| row.id == "unix-nodump")
    {
        row.status.insert(DARWIN.to_owned(), Status::Implemented);
    }
    let found: Vec<Violation> = compare(&changed, &files, &compiled).violations;
    // Every violation is this row's on Darwin: nothing else is changed.
    let elsewhere: Vec<String> = found
        .iter()
        .filter(
            |violation| !matches!(violation, Violation::Binding { target, id, .. } if target == DARWIN && id == "unix-nodump"),
        )
        .map(ToString::to_string)
        .collect();
    if !elsewhere.is_empty() {
        return Err(Error::self_test(CHECK, NAME, elsewhere));
    }
    let problems = clause_problems(NAME, "unix-nodump", found)?;
    expect(
        NAME,
        &problems,
        "declares `prctl`, which the row does not allow here",
    )?;
    expect(
        NAME,
        &problems,
        "holds 2 call blocks of `prctl`, which the row does not count here",
    )
}

fn source_cases(
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &Compiled,
    output: &mut impl Write,
) -> Result<usize, Error> {
    let (clean_files, clean_built) = planted_files(originals, &[], compiled)?;
    let clean = compare(inventory, &clean_files, &clean_built).violations;
    if !clean.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "source predicates, unplanted",
            &clean,
        ));
    }
    writeln!(
        output,
        "passed: source predicates, unplanted, without review"
    )
    .map_err(Error::io("report check-os source cases"))?;
    let mut failures = Vec::new();
    for plant in SOURCE_PLANTS {
        let row = inventory
            .rows
            .iter()
            .find(|row| row.id == plant.row)
            .ok_or_else(|| {
                Error::self_test(
                    CHECK,
                    plant.name,
                    vec![format!("missing row {}", plant.row)],
                )
            })?;
        let (files, mut built) = planted_files(originals, plant.edits, compiled)?;
        // The row copy records the spelling of the write operands.
        let fixture_inventory =
            (plant.name == WIPE_LOCAL_BYTE).then(|| recorded(inventory, plant.row, &files));
        let inventory = fixture_inventory.as_ref().unwrap_or(inventory);
        for (target, paths) in &mut built {
            if row.implemented_on(target) {
                paths.extend(
                    plant
                        .edits
                        .iter()
                        .filter(|edit| {
                            edit.from.is_empty() && !originals.contains_key(Path::new(edit.file))
                        })
                        .map(|edit| PathBuf::from(edit.file)),
                );
            }
        }
        let predicate = if plant.row == "linux-clock" {
            "clock_private_site"
        } else {
            "wipe_exclusive_slice_and_order"
        };
        let expected: Vec<_> = built
            .keys()
            .filter(|target| row.implemented_on(target))
            .map(|target| Violation::Binding {
                target: target.clone(),
                id: plant.row.to_owned(),
                what: format!("source_proof({predicate}) {}", plant.expected),
            })
            .collect();
        let evidence = row
            .status
            .keys()
            .filter(|target| row.implemented_on(target))
            .map(|target| (plant.row.to_owned(), target.clone(), predicate.to_owned()))
            .collect();
        for (label, comparison) in [
            ("without review", compare(inventory, &files, &built)),
            (
                "with passing fixture review",
                crate::os::compare_with_evidence(inventory, &files, &built, &evidence),
            ),
        ] {
            let found = comparison.violations;
            let matching = if found == expected {
                found.first()
            } else {
                None
            };
            let name = format!("{} ({label})", plant.name);
            report_plant(
                &name,
                plant.expected,
                matching,
                &found,
                output,
                &mut failures,
            )?;
        }
    }
    unestablished(&clean_files, inventory, &clean_built, output, &mut failures)?;
    if !failures.is_empty() {
        return Err(Error::self_test(CHECK, "source predicate cases", failures));
    }
    Ok(SOURCE_PLANTS.len() + 1)
}

/// An unsupported operand on a source-proved row must be refused by binding.
fn unestablished(
    files: &[CrateFile],
    inventory: &Inventory,
    compiled: &Compiled,
    output: &mut impl Write,
    failures: &mut Vec<String>,
) -> Result<(), Error> {
    const NAME: &str = "clock_no_output_operand_checker";
    const REASON: &str = "has no operand checker for `arg(clock_gettime, 1, non_null())`";
    let mut changed = inventory.clone();
    let row = changed
        .rows
        .iter_mut()
        .find(|row| row.id == "linux-clock")
        .ok_or_else(|| Error::self_test(CHECK, NAME, vec!["missing row linux-clock".to_owned()]))?;
    row.columns[1].push_str(", `arg(clock_gettime, 1, non_null())`");
    let expected: Vec<_> = compiled
        .keys()
        .filter(|target| row.implemented_on(target))
        .map(|target| Violation::Binding {
            target: target.clone(),
            id: row.id.clone(),
            what: REASON.to_owned(),
        })
        .collect();
    let found = compare(&changed, files, compiled).violations;
    let matching = if found == expected {
        found.first()
    } else {
        None
    };
    report_plant(NAME, REASON, matching, &found, output, failures)
}

/// A row text the check cannot read, in the ADR and the copy alike.
fn unreadable(adr: &str, inventory: &Inventory) -> Result<String, Error> {
    const NAME: &str = "a row text the check cannot read";
    const FROM: &str = "| `items(C, safe)` | `none()` | `none` |";
    const TO: &str = "| `items(C, safe)` | `calls(clock_gettime_nsec_np, 1)` | `none` |";
    // Only `darwin-clock`'s line changes, in the ADR as in the copy.
    let mut changed_adr = String::new();
    let mut planted = 0;
    for line in adr.split_inclusive('\n') {
        if line.contains("| `darwin-clock` |") && line.contains(FROM) {
            changed_adr.push_str(&line.replacen(FROM, TO, 1));
            planted += 1;
        } else {
            changed_adr.push_str(line);
        }
    }
    if planted != 1 {
        return Err(Error::self_test(
            CHECK,
            NAME,
            vec![format!("not in darwin-clock's row of the ADR: {FROM}")],
        ));
    }
    let mut changed = inventory.clone();
    for row in changed
        .rows
        .iter_mut()
        .filter(|row| row.id == "darwin-clock")
    {
        if let Some(cell) = row.columns.get_mut(4) {
            "`calls(clock_gettime_nsec_np, 1)`".clone_into(cell);
        }
    }
    let problems = inventory::problems(&changed, &changed_adr);
    // The copy and the ADR change alike, so the unreadable clause is the
    // only problem.
    let other: Vec<String> = problems
        .iter()
        .filter(|problem| !problem.contains("`calls` is no clause of the Site counts column"))
        .cloned()
        .collect();
    if !other.is_empty() {
        return Err(Error::self_test(CHECK, NAME, other));
    }
    expect(
        NAME,
        &problems,
        "`calls` is no clause of the Site counts column",
    )
}

/// A row written for the case with two `unsafe impl`s of one identity
/// where its count is one: no implemented row carries `impl` terms. Its
/// raw-dylib link, against the row's `raw_dylib` origin, must pass.
fn impl_count() -> Result<String, Error> {
    const NAME: &str = "an unsafe impl count that differs";
    const SOURCE: &str = "#[expect(unsafe_code, reason = \"windows-dns\")]\n\
         #[link(name = \"Dnsapi.dll\", kind = \"raw-dylib\")]\n\
         unsafe extern \"system\" { fn Query(request: *const c_void) -> u32; }\n\
         #[expect(unsafe_code, reason = \"windows-dns\")]\nunsafe impl Send for QueryBlock {}\n\
         #[expect(unsafe_code, reason = \"windows-dns\")]\nunsafe impl Send for QueryBlock {}\n\
         fn f() {\n#[expect(unsafe_code, reason = \"windows-dns\")]\n\
         let status = unsafe { Query(request) };\n}\nstruct QueryBlock;\n";
    let contract = Contract::read(&[
        "`targets(windows)`".to_owned(),
        "`decl(Query)`".to_owned(),
        "`items(raw_dylib(\"Dnsapi.dll\"))`".to_owned(),
        "`items(system, unsafe)`".to_owned(),
        "`call(Query, 1)`, `impl(core::marker::Send, crate::windows_dns::QueryBlock, 1)`"
            .to_owned(),
    ])
    .map_err(|problems| Error::self_test(CHECK, NAME, problems))?;
    let tokens = tokens_with_strings(SOURCE)
        .map_err(|error| Error::self_test(CHECK, NAME, vec![error.to_string()]))?;
    let scanned = scan::scan(&tokens, scan::Place::Other);
    let file = Path::new("src/windows_dns.rs");
    let sites: Vec<Observed<'_>> = scanned
        .sites
        .iter()
        .map(|site| Observed { file, site })
        .collect();
    let modules = Modules::new(
        "x86_64-pc-windows-msvc",
        [(file, &scanned.facts, Class::Row)],
        BTreeSet::new(),
    );
    let problems = binding::problems(&contract, "x86_64-pc-windows-msvc", &sites, &modules);
    // Its `#[link(name = "..", kind = "raw-dylib")]` is the form the row's
    // `raw_dylib` origin needs: the grammar and the link binding pass it.
    let grammar = crate::os::grammar::check(&tokens, &scanned.facts, true, "windows_dns", true);
    let link_faults: Vec<String> = grammar
        .problems
        .iter()
        .map(|problem| problem.what.to_owned())
        .chain(
            problems
                .iter()
                .filter(|problem| problem.contains("linked as"))
                .cloned(),
        )
        .collect();
    if !link_faults.is_empty() {
        return Err(Error::self_test(
            CHECK,
            "a raw-dylib link against a raw_dylib origin",
            link_faults,
        ));
    }
    expect(
        NAME,
        &problems,
        "holds 2 unsafe impls of `core::marker::Send for crate::windows_dns::QueryBlock` where \
         the row requires 1",
    )
}

/// The settled row 23 fixture's files: (fixture file, crate path).
pub(crate) const SETTLED: &[(&str, &str)] = &[
    ("lib.rs.txt", "src/lib.rs"),
    ("linux_rtnetlink.rs.txt", "src/linux_rtnetlink.rs"),
    ("abi.rs.txt", "src/linux_rtnetlink/abi.rs"),
];

/// The historical row 23 fixture's files.
pub(crate) const HISTORICAL: &[(&str, &str)] = &[
    ("linux_rtnetlink.rs.txt", "src/linux_rtnetlink.rs"),
    ("abi.rs.txt", "src/linux_rtnetlink/abi.rs"),
    ("abi/foreign.rs.txt", "src/linux_rtnetlink/abi/foreign.rs"),
    ("abi/gnu.rs.txt", "src/linux_rtnetlink/abi/gnu.rs"),
];

/// A fixture's files under `tests/fixtures/os/<dir>`, at the crate paths
/// they stand for, `plants` applied through the crate plants' own loop
/// (`apply`: a plant whose text is not in its file, or whose file is none
/// of the fixture's, fails), scanned.
pub(crate) fn fixture(
    root: &Path,
    dir: &str,
    files: &[(&str, &str)],
    plants: &[Edit],
) -> Result<Vec<CrateFile>, Error> {
    let mut texts = BTreeMap::new();
    for (name, path) in files {
        let source = root
            .join("crates/xtask/tests/fixtures/os")
            .join(dir)
            .join(name);
        let text = std::fs::read_to_string(&source)
            .map_err(Error::path_io("read check-os fixture", &source))?;
        texts.insert(PathBuf::from(path), text);
    }
    // Every plant names one of the fixture's files, an added one too: a
    // plant naming none would plant nothing the case reads.
    for plant in plants {
        if !files.iter().any(|(_, path)| *path == plant.file) {
            return Err(Error::self_test(
                CHECK,
                "a fixture plant",
                vec![format!("names no file of the fixture: {}", plant.file)],
            ));
        }
    }
    apply(&mut texts, plants)?;
    let mut found = Vec::new();
    for (path, text) in texts {
        found.push(CrateFile::read(path, &text).map_err(|error| {
            Error::self_test(CHECK, "reading a fixture", vec![error.to_string()])
        })?);
    }
    Ok(found)
}

/// Row 23's five cells as the ADR at `root` writes them.
pub(crate) fn adr_cells(root: &Path) -> Result<[String; 5], Error> {
    inventory::adr_row_cells(root, "linux-rtnetlink")?
        .ok_or_else(|| Error::self_test(CHECK, "row 23", vec!["not in the ADR".to_owned()]))
}

/// The fixture contract: the ADR's row 23 with the notify group set
/// settled (no `pending`; the bound socket's groups zero or the exact
/// union).
pub(crate) fn settled_cells(root: &Path) -> Result<[String; 5], Error> {
    const PENDING: &str = ", `pending(netlink_group_set)`";
    const BIND: &str = "`pointee(bind, 1, fields(nl_family, AF_NETLINK))`";
    let [targets, foreign, link, declared, counts] = adr_cells(root)?;
    // Both anchors must be in the row: a reworded row would otherwise
    // leave the fixture contract unsettled without a word.
    if !targets.contains(PENDING) || !foreign.contains(BIND) {
        return Err(Error::self_test(
            CHECK,
            "row 23's settled contract",
            vec![format!("the row no longer holds `{PENDING}` and `{BIND}`")],
        ));
    }
    Ok([
        targets.replacen(PENDING, "", 1),
        foreign.replacen(
            BIND,
            "`pointee(bind, 1, fields(nl_family, AF_NETLINK, nl_groups, one_of(0, bits(RTMGRP_LINK, \
             RTMGRP_IPV4_IFADDR))))`",
            1,
        ),
        link,
        declared,
        counts,
    ])
}

/// The clause problems the comparison finds for row 23 implemented on
/// Linux, under `cells`, with a record of exactly the fixture's sites.
fn compare_row23(cells: [String; 5], files: &[CrateFile]) -> Comparison {
    let mut empty = empty_code("linux_rtnetlink");
    // The historical fixture also uses the same clause contract. Its
    // missing declarations and counts are checked independently.
    empty.constants = [
        "AF_NETLINK",
        "SOCK_RAW",
        "SOCK_CLOEXEC",
        "NETLINK_ROUTE",
        "MSG_DONTWAIT",
        "MSG_TRUNC",
        "EFD_CLOEXEC",
        "EFD_NONBLOCK",
        "POLLIN",
        "RTMGRP_LINK",
        "RTMGRP_IPV4_IFADDR",
    ]
    .map(str::to_owned)
    .to_vec();
    empty.structs = ["sockaddr", "sockaddr_nl", "msghdr", "pollfd"]
        .map(str::to_owned)
        .to_vec();
    empty.aliases = ["socklen_t", "nfds_t"].map(str::to_owned).to_vec();
    let inventory = Inventory {
        rows: vec![Row {
            number: "23".to_owned(),
            id: "linux-rtnetlink".to_owned(),
            columns: cells,
            status: BTreeMap::from([(LINUX_GNU.to_owned(), Status::Implemented)]),
            approved_headers: None,
            code: Some(record_of("linux-rtnetlink", &empty, files)),
        }],
    };
    let read: BTreeSet<PathBuf> = files.iter().map(|file| file.path.clone()).collect();
    compare(
        &inventory,
        files,
        &BTreeMap::from([(LINUX_GNU.to_owned(), read)]),
    )
}

fn row23_problems(compared: Comparison) -> Result<Vec<String>, Error> {
    let found = compared.violations;
    // A fixture's grammar faults are its problems too, as `file:line:
    // rule`; anything else departs from what the case plants.
    let (rules, found): (Vec<Violation>, Vec<Violation>) = found
        .into_iter()
        .partition(|violation| matches!(violation, Violation::Rule { .. }));
    let mut problems = clause_problems("row 23", "linux-rtnetlink", found)?;
    problems.extend(rules.iter().map(ToString::to_string));
    // Keep the historical fixture focused on its declaration and count faults.
    Ok(problems
        .into_iter()
        .filter(|problem| !problem.contains("which no ABI assertion of the row proves here"))
        .collect())
}

/// A code record of `module` that records nothing yet: what `record_of`
/// fills from a fixture's sites.
pub(crate) fn empty_code(module: &str) -> Code {
    Code {
        module: module.to_owned(),
        headers: Vec::new(),
        defines: Vec::new(),
        expressions: Vec::new(),
        qualified: Vec::new(),
        extern_blocks: Vec::new(),
        blocks: Vec::new(),
        impls: Vec::new(),
        structs: Vec::new(),
        constants: Vec::new(),
        aliases: Vec::new(),
        stand_in: None,
    }
}

/// What row 23 as it stood at `bcd0495` must fail with under the amended
/// row: both missing calls and their counts. Its two missing
/// `MSG_DONTWAIT` flags are operand predicates, the operand check's (#348).
pub(crate) const HISTORICAL_MISSES: &[&str] = &[
    "does not declare `eventfd`, which the row requires here",
    "does not declare `poll`, which the row requires here",
    "holds 0 call blocks of `eventfd` where the row requires 1",
    "holds 0 call blocks of `poll` where the row requires 1",
];

/// The settled fixture's clause problems with `plants`.
pub(crate) fn settled(root: &Path, plants: &[Edit]) -> Result<Vec<String>, Error> {
    let files = fixture(root, "rtnetlink-settled", SETTLED, plants)?;
    row23_problems(compare_row23(settled_cells(root)?, &files))
}

/// Row 23 as it stood at `bcd0495`, held to the amended row, fails naming
/// the two missing calls and their counts.
pub(crate) fn historical(root: &Path) -> Result<String, Error> {
    const NAME: &str = "row 23 as it stood at bcd0495";
    let files = fixture(root, "rtnetlink-bcd0495", HISTORICAL, &[])?;
    let problems = row23_problems(compare_row23(adr_cells(root)?, &files))?;
    let clean = settled(root, &[])?;
    if !clean.is_empty() {
        return Err(Error::self_test(
            CHECK,
            "the settled row 23 fixture, unplanted",
            clean,
        ));
    }
    for expected in HISTORICAL_MISSES {
        expect(NAME, &problems, expected)?;
    }
    Ok("missing eventfd and poll, and their call counts".to_owned())
}

/// The pinned list of gaps against the gaps this tree's copy has: it
/// passes as committed; without its first entry the gap fails as unpinned;
/// with an entry that is no gap the entry fails as stale.
fn gap_cases(
    inventory: &Inventory,
    compiled: &BTreeMap<String, BTreeSet<PathBuf>>,
) -> Result<(), Error> {
    const CASE: &str = "the pinned list of gaps";
    let found = crate::os::unchecked(inventory, compiled);
    let built: BTreeSet<&str> = compiled.keys().map(String::as_str).collect();
    let clean = gaps::problems(&found, gaps::PINNED, &built);
    if !clean.is_empty() {
        return Err(Error::self_test(CHECK, CASE, clean));
    }
    let without_first = gaps::PINNED.get(1..).unwrap_or_default();
    let unpinned = gaps::problems(&found, without_first, &built);
    let caught = !unpinned.is_empty()
        && unpinned
            .iter()
            .all(|problem| problem.contains("which the pinned list of gaps does not hold"));
    if !caught {
        return Err(Error::self_test(
            CHECK,
            "a gap the pinned list does not hold",
            unpinned,
        ));
    }
    let mut stale = gaps::PINNED.to_vec();
    stale.push(gaps::Gap {
        row: "linux-clock",
        clause: "proof(already_established)",
        reason: binding::EVIDENCE,
        group: "all",
    });
    let stale_found = gaps::problems(&found, &stale, &built);
    let caught = !stale_found.is_empty()
        && stale_found.iter().all(|problem| {
            problem.contains("`proof(already_established)`") && problem.contains("no longer a gap")
        });
    if !caught {
        return Err(Error::self_test(
            CHECK,
            "a pinned entry that is no longer a gap",
            stale_found,
        ));
    }
    Ok(())
}

const SOCKET_SOURCE: &str = "src/linux_udp6.rs";
const DUMP_SOURCE: &str = "src/linux_dontdump.rs";
const DOMAIN: &str = "    let domain: c_int = AF_INET6;";
const GUARD: &str = "    if length != BLOCK {\n        return Err(io::Error::other(\n            \"a dont-dump range other than one 64 KiB block\",\n        ));\n    }";
const MADVISE: &str = "    let status = unsafe { abi::madvise(address, length, advice) };";

// The object slice adds the design's intervening_mutation plant after an object's raw borrow.
const OPERAND_PLANTS: &[Plant] = &[
    Plant {
        name: "operand_outside_shapes",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let domain: c_int = core::convert::identity(AF_INET6);",
        )],
        expected: crate::os::operand::VALUE_PROOF,
    },
    Plant {
        name: "local_rebound",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let domain: c_int = AF_INET6;\n    let domain: c_int = 2;",
        )],
        expected: crate::os::operand::LOCAL_REBOUND,
    },
    Plant {
        name: "local_pattern_shadow",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let domain: c_int = AF_INET6;\n    if let Some(domain) = Some(2) { _ = domain; }",
        )],
        expected: crate::os::operand::LOCAL_REBOUND,
    },
    Plant {
        name: "constant_local_shadow",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let mut AF_INET6: c_int = 2;\n    let domain: c_int = AF_INET6;",
        )],
        expected: crate::os::grammar::BINDING_SHADOWS,
    },
    Plant {
        name: "constant_pattern_shadow",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let domain: c_int = AF_INET6;\n    if let Some(mut AF_INET6) = Some(2) { _ = AF_INET6; }",
        )],
        expected: crate::os::grammar::BINDING_SHADOWS,
    },
    Plant {
        name: "call_operand_mutates",
        row: "linux-peercred",
        edits: &[replace(
            "src/linux_peercred.rs",
            "    // shares no state with other threads. The declaration is in `abi`,\n    // proved by the ABI check.\n    let status = unsafe { abi::getsockopt(descriptor, level, option, value, size) };",
            "    // shares no state with other threads. The declaration is in `abi`,\n    // proved by the ABI check.\n    let status = unsafe { abi::getsockopt(descriptor, { *size = 1; level }, option, value, size) };",
        )],
        expected: scan::BLOCK_BODY,
    },
    Plant {
        name: "scalar_intervening_mutation",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let mut domain: c_int = AF_INET6;\n    domain = 2;",
        )],
        expected: crate::os::operand::LOCAL_DECLARATION,
    },
    Plant {
        name: "guard_after_call",
        row: "linux-dontdump",
        edits: &[
            replace(DUMP_SOURCE, GUARD, ""),
            replace(
                DUMP_SOURCE,
                MADVISE,
                "    let status = unsafe { abi::madvise(address, length, advice) };\n    if length != BLOCK { return Err(io::Error::other(\"length\")); }",
            ),
        ],
        expected: crate::os::operand::VALUE_PROOF,
    },
    Plant {
        name: "guard_in_loop",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            GUARD,
            "    while memory.is_empty() { if length != BLOCK { return Err(io::Error::other(\"length\")); } break; }",
        )],
        expected: crate::os::operand::LOCAL_USE,
    },
    Plant {
        name: "guard_in_closure",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            GUARD,
            "    core::hint::black_box(|| { if length != BLOCK { return Err(io::Error::other(\"length\")); } Ok(()) });",
        )],
        expected: crate::os::operand::LOCAL_USE,
    },
    Plant {
        name: "guard_in_inner_block",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            GUARD,
            "    if memory.is_empty() { if length != BLOCK { return Err(io::Error::other(\"length\")); } }",
        )],
        expected: crate::os::operand::LOCAL_USE,
    },
    Plant {
        name: "guard_then_rebind",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            "    let advice: c_int = MADV_DONTDUMP;",
            "    let length: usize = 0;\n    let advice: c_int = MADV_DONTDUMP;",
        )],
        expected: crate::os::operand::LOCAL_REBOUND,
    },
    Plant {
        name: "caller_supplied_scalar",
        row: "linux-udp6",
        edits: &[
            replace(
                SOCKET_SOURCE,
                "fn open() -> io::Result<OwnedFd> {\n    let domain: c_int = AF_INET6;",
                "fn open(domain: c_int) -> io::Result<OwnedFd> {",
            ),
            replace(
                SOCKET_SOURCE,
                "let socket = open().map_err",
                "let socket = open(2).map_err",
            ),
        ],
        expected: crate::os::operand::VALUE_PROOF,
    },
    Plant {
        name: "archive_conditional_return",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            GUARD,
            "    if length != BLOCK { if memory.is_empty() { return Err(io::Error::other(\"length\")); } }",
        )],
        expected: crate::os::operand::LOCAL_USE,
    },
    Plant {
        name: "archive_else_refusal",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            GUARD,
            "    if memory.is_empty() {} else if length != BLOCK { return Err(io::Error::other(\"length\")); }",
        )],
        expected: crate::os::operand::LOCAL_USE,
    },
    Plant {
        name: "archive_negated_disjunction",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            GUARD,
            "    if !(memory.is_empty() || length != BLOCK) { return Err(io::Error::other(\"length\")); }",
        )],
        expected: crate::os::operand::LOCAL_USE,
    },
    Plant {
        name: "archive_nested_disjunction",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            GUARD,
            "    if !memory.is_empty() && (memory.is_empty() || length != BLOCK) { return Err(io::Error::other(\"length\")); }",
        )],
        expected: crate::os::operand::LOCAL_USE,
    },
    Plant {
        name: "archive_late_bound_shadow",
        row: "linux-dontdump",
        edits: &[replace(
            DUMP_SOURCE,
            GUARD,
            "    let limit: usize = 1_000_000;\n    if length > limit { return Err(io::Error::other(\"length\")); }\n    let limit: usize = BLOCK;",
        )],
        expected: crate::os::operand::LOCAL_USE,
    },
    Plant {
        name: "archive_compound_assignment",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let mut domain: c_int = AF_INET6;\n    domain |= 0x400;",
        )],
        expected: crate::os::operand::LOCAL_DECLARATION,
    },
    Plant {
        name: "archive_delayed_assignment",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let domain: c_int;\n    domain = 2;",
        )],
        expected: crate::os::operand::LOCAL_DECLARATION,
    },
    Plant {
        name: "archive_if_let_decoy",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            DOMAIN,
            "    let domain: c_int = 2;\n    if let Some([domain, _]) = Some([AF_INET6, 0]) { _ = domain; }",
        )],
        expected: crate::os::operand::LOCAL_REBOUND,
    },
    Plant {
        name: "archive_other_size_of",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "const NAME_LENGTH: socklen_t = SOCKADDR_IN6_SIZE;",
            "const NAME_LENGTH: socklen_t = core::mem::size_of::<sockaddr_in6>() as socklen_t;",
        )],
        expected: crate::os::operand::VALUE_PROOF,
    },
    Plant {
        name: "archive_decoy_in_unsafe",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "unsafe { abi::socket(domain, kind, protocol) }",
            "unsafe { (domain, kind, protocol); abi::socket(domain, kind, protocol) }",
        )],
        expected: scan::BLOCK_BODY,
    },
    Plant {
        name: "volatile_nonzero",
        row: "mem-wipe",
        edits: &[replace(
            "src/mem_wipe.rs",
            "write_volatile(byte, 0)",
            "write_volatile(byte, 1)",
        )],
        expected: crate::os::operand::PREDICATE,
    },
    Plant {
        name: "bits_missing_flag",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "SOCK_DGRAM | SOCK_CLOEXEC",
            "SOCK_DGRAM",
        )],
        expected: crate::os::operand::PREDICATE,
    },
];

const OBJECT_SOURCE: &str = "src/operand_fixture.rs";
const OBJECT: &str = "    let mut value = object { first: 0, second: 0 };";
const LENGTH: &str = "    let mut length: u32 = 8;";
const SIZE_BORROW: &str = "    let size: *mut u32 = &raw mut length;";

/// The object fixture uses one operation-wide contract even though row 13's
/// production predicates are assigned to two different roles.
const OBJECT_PLANTS: &[(&str, &[Edit], usize, &str)] = &[
    (
        "archive_post_borrow_mutation",
        &[replace(
            OBJECT_SOURCE,
            SIZE_BORROW,
            "    let size: *mut u32 = &raw mut length;\n    length = 1;",
        )],
        2,
        LOCAL_USE,
    ),
    (
        "caller_supplied_value",
        &[
            replace(
                OBJECT_SOURCE,
                "fn local_struct_cast_and_size() -> c_int {",
                "fn local_struct_cast_and_size(length: &mut u32) -> c_int {",
            ),
            replace(OBJECT_SOURCE, LENGTH, ""),
            replace(
                OBJECT_SOURCE,
                SIZE_BORROW,
                "    let size: *mut u32 = length;",
            ),
        ],
        2,
        VALUE_PROOF,
    ),
    (
        "opaque_pointer_provenance",
        &[replace(
            OBJECT_SOURCE,
            "    let pointer: *mut c_void = (&raw mut value).cast();",
            "    let pointer: *mut c_void = core::convert::identity((&raw mut value).cast());",
        )],
        1,
        POINTEE_PROVENANCE,
    ),
    (
        "helper_supplied_value",
        &[replace(
            OBJECT_SOURCE,
            OBJECT,
            "    let mut value = make_object();",
        )],
        1,
        OBJECT_FORM,
    ),
    (
        "field_write_through_pointer",
        &[replace(
            OBJECT_SOURCE,
            SIZE_BORROW,
            "    let size: *mut u32 = &raw mut length;\n    unsafe { (*pointer.cast::<object>()).first = 1; }",
        )],
        1,
        scan::BLOCK_BODY,
    ),
    (
        "field_write_by_other_function",
        &[replace(
            OBJECT_SOURCE,
            SIZE_BORROW,
            "    let size: *mut u32 = &raw mut length;\n    change(&mut value);",
        )],
        1,
        LOCAL_USE,
    ),
    (
        "wrong_object_size",
        &[replace(
            OBJECT_SOURCE,
            LENGTH,
            "    let mut length: u32 = 4;",
        )],
        2,
        PREDICATE,
    ),
];

const POINTER_PLANTS: &[(&str, &str, &[Edit], &str, &str)] = &[
    (
        "intervening_mutation",
        "linux-udp6",
        &[
            replace(
                SOCKET_SOURCE,
                "let address: *const sockaddr = (&raw const socket_name).cast();",
                "let address: *const sockaddr = (&raw const socket_name).cast();\n    socket_name.sin6_scope_id = 1;",
            ),
            replace(
                SOCKET_SOURCE,
                "let socket_name = sockaddr_in6",
                "let mut socket_name = sockaddr_in6",
            ),
        ],
        "call bind occurrence 1, operand 1,",
        LOCAL_USE,
    ),
    (
        "wrong_pointee_type",
        "linux-udp6",
        &[replace(
            SOCKET_SOURCE,
            "let on: c_int = ON;",
            "let on: i32 = 1;",
        )],
        "call setsockopt occurrence 1, operand 3,",
        PREDICATE,
    ),
    (
        "wrong_field_value",
        "linux-udp6",
        &[replace(
            SOCKET_SOURCE,
            "sin6_scope_id: 0,",
            "sin6_scope_id: 1,",
        )],
        "call bind occurrence 1, operand 1,",
        PREDICATE,
    ),
    (
        "wrong_c_string",
        "linux-mount",
        &[replace(
            "src/linux_mount.rs",
            "c\"fuse\".as_ptr()",
            "c\"fuse3\".as_ptr()",
        )],
        "call mount occurrence 1, operand 2,",
        PREDICATE,
    ),
    (
        "null_pointee_type",
        "linux-statvfs",
        &[replace(
            "src/linux_statvfs.rs",
            "let buffer: *mut statvfs = figures;",
            "let buffer: *mut statvfs = core::ptr::null_mut();",
        )],
        "call fstatvfs occurrence 1, operand 1,",
        POINTEE_PROVENANCE,
    ),
    (
        "widened_poll_interest",
        "linux-poll-read",
        &[replace(
            "src/linux_poll_read.rs",
            "events: POLLIN,",
            "events: POLLIN | POLLERR,",
        )],
        "call poll occurrence 1, operand 0,",
        VALUE_PROOF,
    ),
    (
        "preset_mount_poll_excluded_output",
        "linux-poll-mount",
        &[replace(
            "src/linux_poll_mount.rs",
            "fd: network_change.map_or(-1, |fd| fd.as_raw_fd()),\n            events: POLLIN,\n            revents: 0,",
            "fd: network_change.map_or(-1, |fd| fd.as_raw_fd()),\n            events: POLLIN,\n            revents: 1,",
        )],
        "call poll occurrence 1, operand 0,",
        PREDICATE,
    ),
    (
        "poll_array_longer_than_its_clause",
        "linux-poll-mount",
        &[replace(
            "src/linux_poll_mount.rs",
            "    let mut entries = [\n",
            "    let mut entries = [\n        pollfd { fd: device.as_raw_fd(), events: POLLIN, revents: 0 },\n",
        )],
        "call poll occurrence 1, operand 0,",
        PREDICATE,
    ),
    (
        "poll_array_shorter_than_its_clause",
        "linux-poll-mount",
        &[replace(
            "src/linux_poll_mount.rs",
            "        pollfd {\n            fd: network_change.map_or(-1, |fd| fd.as_raw_fd()),\n            events: POLLIN,\n            revents: 0,\n        },\n",
            "",
        )],
        "call poll occurrence 1, operand 0,",
        PREDICATE,
    ),
    (
        "poll_array_empty",
        "linux-poll-mount",
        &[replace(
            "src/linux_poll_mount.rs",
            "    let mut entries = [\n        pollfd {\n            fd: device.as_raw_fd(),\n            events: POLLIN,\n            revents: 0,\n        },\n        pollfd {\n            fd: udp.as_raw_fd(),\n            events: POLLIN,\n            revents: 0,\n        },\n        pollfd {\n            fd: stop.as_raw_fd(),\n            events: POLLIN,\n            revents: 0,\n        },\n        pollfd {\n            fd: network_change.map_or(-1, |fd| fd.as_raw_fd()),\n            events: POLLIN,\n            revents: 0,\n        },\n    ];\n",
            "    let mut entries = [];\n",
        )],
        "call poll occurrence 1, operand 0,",
        OBJECT_FORM,
    ),
    (
        "poll_array_entry_has_wrong_type",
        "linux-poll-mount",
        &[
            replace(
                "src/linux_poll_mount.rs",
                "use abi::{POLLERR, POLLHUP, POLLIN, POLLNVAL, nfds_t, pollfd};",
                "use abi::{POLLERR, POLLHUP, POLLIN, POLLNVAL, nfds_t, other_pollfd, pollfd};",
            ),
            replace(
                "src/linux_poll_mount.rs",
                "        pollfd {\n            fd: device.as_raw_fd(),\n            events: POLLIN,\n            revents: 0,\n        },\n",
                "        other_pollfd {\n            fd: device.as_raw_fd(),\n            events: POLLIN,\n            revents: 0,\n        },\n",
            ),
            replace(
                "src/linux_poll_mount/abi.rs",
                "pub(super) const POLLIN:",
                "#[repr(C)]\npub(super) struct other_pollfd {\n    pub(super) fd: c_int,\n    pub(super) events: c_short,\n    pub(super) revents: c_short,\n}\n\npub(super) const POLLIN:",
            ),
        ],
        "call poll occurrence 1, operand 0,",
        OBJECT_FORM,
    ),
];

fn object_cases(
    root: &Path,
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &Compiled,
    output: &mut impl Write,
    failures: &mut Vec<String>,
) -> Result<usize, Error> {
    for &(name, edits, operand, reason) in OBJECT_PLANTS {
        let found = scalar_fixture(root, edits)?.violations;
        let subject = format!("call inspect occurrence 1, operand {operand},");
        let matching = found.iter().find(|problem| match problem {
            Violation::Rule { file, what, .. } => {
                file == Path::new(OBJECT_SOURCE) && *what == reason
            }
            Violation::Binding { id, target, what } => {
                id == "operand-fixture"
                    && target == LINUX_GNU
                    && what.contains(&subject)
                    && has_operand_location(what, OBJECT_SOURCE, reason)
            }
            _ => false,
        });
        report_plant(name, reason, matching, &found, output, failures)?;
    }
    for &(name, row, edits, subject, reason) in POINTER_PLANTS {
        let (files, built) = planted_files(originals, edits, compiled)?;
        let changed = recorded(inventory, row, &files);
        let found = compare(&changed, &files, &built).violations;
        let matching = target_diagnostic(
            row,
            subject,
            edits.first().map_or("", |edit| edit.file),
            reason,
            inventory,
            &built,
            &found,
        );
        report_plant(name, reason, matching, &found, output, failures)?;
    }
    Ok(OBJECT_PLANTS.len() + POINTER_PLANTS.len())
}

fn report_plant(
    name: &str,
    reason: &str,
    matching: Option<&Violation>,
    found: &[Violation],
    output: &mut impl Write,
    failures: &mut Vec<String>,
) -> Result<(), Error> {
    let message = match matching {
        Some(problem) => format!("caught: {name}: {problem}"),
        None if found.is_empty() => {
            failures.push(format!("{name}: expected {reason}"));
            format!("admitted: {name}")
        }
        None => {
            failures.push(format!("{name}: {found:?}"));
            format!("unexpected: {name}: {found:?}")
        }
    };
    writeln!(output, "{message}").map_err(Error::io("report check-os operand cases"))
}

const ROLE_FIXTURE: &[(&str, &str)] = &[
    ("lib.rs.txt", "src/lib.rs"),
    ("roles.rs.txt", "src/roles.rs"),
];

fn role_fixture(root: &Path, edits: &[Edit], second: &str) -> Result<Comparison, Error> {
    let files = fixture(root, "roles", ROLE_FIXTURE, edits)?;
    let inventory = Inventory {
        rows: vec![Row {
            number: "1".to_owned(),
            id: "roles".to_owned(),
            columns: [
                "`targets(linux)`".to_owned(),
                format!("`decl(choose)`, `arg(left, 0, one_of(1, 2))`, `arg(right, 0, {second})`"),
                "`items(c_library)`".to_owned(),
                "`items(C, unsafe)`".to_owned(),
                "`call(choose, left, 1)`, `call(choose, right, 1)`".to_owned(),
            ],
            status: BTreeMap::from([(LINUX_GNU.to_owned(), Status::Implemented)]),
            approved_headers: None,
            code: Some(record_of("roles", &empty_code("roles"), &files)),
        }],
    };
    let read = ROLE_FIXTURE
        .iter()
        .map(|(_, path)| PathBuf::from(path))
        .collect();
    Ok(compare(
        &inventory,
        &files,
        &BTreeMap::from([(LINUX_GNU.to_owned(), read)]),
    ))
}

fn role_cases(
    root: &Path,
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &Compiled,
    output: &mut impl Write,
    failures: &mut Vec<String>,
) -> Result<usize, Error> {
    let clean = role_fixture(root, &[], "one_of(2, 3)")?;
    if !clean.violations.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "roles, unplanted",
            &clean.violations,
        ));
    }
    writeln!(output, "passed: distinct roles, unplanted")
        .map_err(Error::io("report check-os role cases"))?;
    let role_plants = [
        ("no_role_matches", "choose(4_i32)", "meets no role"),
        (
            "distinct_roles_overlap",
            "choose(2_i32)",
            "meets multiple distinct roles",
        ),
        (
            "role_second_occurrence",
            "choose(3_i32)",
            "assigned 2 occurrences",
        ),
    ];
    for (name, replacement, reason) in role_plants {
        let found = role_fixture(
            root,
            &[replace("src/roles.rs", "choose(1_i32)", replacement)],
            "one_of(2, 3)",
        )?
        .violations;
        let matching = found.iter().find(|problem| {
            matches!(problem,
            Violation::Binding { id, target, what } if id == "roles" && target == LINUX_GNU
                && what.contains(reason) && what.contains("src/roles.rs:"))
        });
        report_plant(name, reason, matching, &found, output, failures)?;
    }
    let ambiguous = role_fixture(root, &[
        replace("src/roles.rs", "fn first() -> i32 {", "fn first(input: i32) -> i32 {\n    let value: i32 = input;\n    if value < 1 || value > 2 { return 0; }"),
        replace("src/roles.rs", "choose(1_i32)", "choose(value)"),
    ], "one_of(2, 3)")?.violations;
    let reason = "role uniqueness unproved";
    let matching = ambiguous.iter().find(|problem| matches!(problem,
        Violation::Binding { id, target, what } if id == "roles" && target == LINUX_GNU
            && what.contains(reason) && what.contains("src/roles.rs:") && what.contains("left holds")));
    report_plant(
        "role_uniqueness_unproved",
        reason,
        matching,
        &ambiguous,
        output,
        failures,
    )?;
    for plant in ORIGIN_PLANTS {
        let (files, built) = planted_files(originals, plant.edits, compiled)?;
        let mut changed = recorded(inventory, plant.row, &files);
        if plant.expected == OTHER_ADOPTER
            && let Some(row) = changed.rows.iter_mut().find(|row| row.id == plant.row)
        {
            // Both adoption blocks count toward the same role.
            row.columns[4] = row.columns[4].replace(
                "guarded_return(socket, at_least(0)), 1)",
                "guarded_return(socket, at_least(0)), 2)",
            );
        }
        let found = compare(&changed, &files, &built).violations;
        let matching = found.iter().find(|problem| {
            matches!(problem,
            Violation::Binding { id, target, what } if id == plant.row && target == LINUX_GNU
                && (plant.expected != OTHER_ADOPTER || what.contains("meets no role: udp_socket:"))
                && plant.edits.first().is_some_and(|edit| has_operand_location(what, edit.file, plant.expected)))
        });
        report_plant(
            plant.name,
            plant.expected,
            matching,
            &found,
            output,
            failures,
        )?;
    }
    Ok(role_plants.len() + ORIGIN_PLANTS.len() + 1 + reviewed_plants(root, output, failures)?)
}

fn reviewed_plants(
    root: &Path,
    output: &mut impl Write,
    failures: &mut Vec<String>,
) -> Result<usize, Error> {
    let plants = [
        (
            "fdpass_adopter_second_call_with_synthetic_evidence",
            &[replace(
                FDPASS_SOURCE,
                FDPASS_HANDOFF,
                "    let _ = adopt(0_i32);\n    accept(&RULES, received, adopt)",
            )][..],
            REVIEW_TERM,
            FDPASS_SOURCE,
            EXTRA_REVIEWED,
        ),
        (
            "reviewed_adopter_missing_handoff",
            &[replace(
                FDPASS_SOURCE,
                FDPASS_HANDOFF,
                "    adopt(received)",
            )][..],
            REVIEW_TERM,
            FDPASS_SOURCE,
            HANDOFF,
        ),
        (
            "reviewed_adopter_misplaced_evidence",
            &[][..],
            REVIEW_AT_OTHER,
            FDPASS_SOURCE,
            REVIEW_ORIGIN,
        ),
        (
            "reviewed_adopter_renaming_import",
            &[replace(
                "src/fdpass.rs",
                "fn unrelated()",
                "use crate::linux_fdpass::{\n    adopt as alias,\n};\n\nfn unrelated()",
            )][..],
            REVIEW_TERM,
            "src/fdpass.rs",
            INDIRECT_REVIEWED,
        ),
    ];
    for (name, edits, term, file, reason) in plants {
        let (compared, _) = reviewed_fixture(root, edits, term, true, false)?;
        let matching = compared.violations.iter().find(|problem| {
            matches!(problem,
            Violation::Binding { id, target, what } if id == "linux-fdpass" && target == LINUX_GNU
                && has_operand_location(what, file, reason))
        });
        report_plant(
            name,
            reason,
            matching,
            &compared.violations,
            output,
            failures,
        )?;
    }
    Ok(plants.len())
}

const UDP_ADOPT: &str = "Ok(adopt(descriptor))";
const FDPASS_SOURCE: &str = "src/linux_fdpass.rs";
const FDPASS_HANDOFF: &str = "    accept(&RULES, received, adopt)";

const ORIGIN_PLANTS: &[Plant] = &[
    Plant {
        name: "adopter_with_setup",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "fn adopt(descriptor: c_int) -> OwnedFd {",
            "fn adopt(descriptor: c_int) -> OwnedFd {\n    let unused = 0_i32;",
        )],
        expected: ADOPTER,
    },
    Plant {
        name: "guarded_return_typed_producer_binding",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "let descriptor = unsafe { abi::socket",
            "let descriptor: c_int = unsafe { abi::socket",
        )],
        expected: PRODUCER,
    },
    Plant {
        name: "guarded_return_intervening_statement",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "    if descriptor < 0 {",
            "    let unused = 0_i32;\n    if descriptor < 0 {",
        )],
        expected: PRODUCER_GUARD,
    },
    Plant {
        name: "guarded_return_different_adopter",
        row: "linux-udp6",
        edits: &[
            replace(SOCKET_SOURCE, UDP_ADOPT, "Ok(adopt_other(descriptor))"),
            replace(
                SOCKET_SOURCE,
                "fn restrict(",
                "fn adopt_other(descriptor: c_int) -> OwnedFd {\n    #[expect(unsafe_code, reason = \"linux-udp6\")]\n    unsafe { OwnedFd::from_raw_fd(descriptor) }\n}\n\nfn restrict(",
            ),
        ],
        expected: OTHER_ADOPTER,
    },
    Plant {
        name: "helper_second_call",
        row: "linux-udp6",
        edits: &[replace(
            "src/linux_udp6/abi.rs",
            "use core::ffi::{c_char, c_int};",
            "use core::ffi::{c_char, c_int};\n\nfn second(descriptor: c_int) { let _ = super::adopt(descriptor); }",
        )],
        expected: EXTRA_GUARDED,
    },
    Plant {
        name: "helper_function_pointer",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "    let socket = open().map_err(|error| socket_error(RULES, error))?;",
            "    let other = adopt;\n    let socket = open().map_err(|error| socket_error(RULES, error))?;",
        )],
        expected: INDIRECT_GUARDED,
    },
    Plant {
        name: "guarded_return_wrong_origin",
        row: "linux-udp6",
        edits: &[replace(SOCKET_SOURCE, UDP_ADOPT, "Ok(adopt(0_i32))")],
        expected: FORWARD,
    },
    Plant {
        name: "guarded_return_weak_guard",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "if descriptor < 0 {",
            "if descriptor < -1 {",
        )],
        expected: BOUND,
    },
    Plant {
        name: "guarded_return_different_guard",
        row: "linux-udp6",
        edits: &[replace(
            SOCKET_SOURCE,
            "if descriptor < 0 {",
            "if protocol < 0 {",
        )],
        expected: OTHER_GUARD,
    },
    Plant {
        name: "fdpass_adopter_second_call",
        row: "linux-fdpass",
        edits: &[replace(
            FDPASS_SOURCE,
            FDPASS_HANDOFF,
            "    let _ = adopt(0_i32);\n    accept(&RULES, received, adopt)",
        )],
        expected: EXTRA_REVIEWED,
    },
];

const REVIEW_FIXTURE: &[(&str, &str)] = &[
    ("lib.rs.txt", "src/lib.rs"),
    ("fdpass.rs.txt", "src/fdpass.rs"),
    ("linux_fdpass.rs.txt", FDPASS_SOURCE),
];
const REVIEW_OBLIGATION: &str = "fdpass_message_and_adoption";
const ADOPT_OPERATION: &str = "adopt std::os::fd::OwnedFd::from_raw_fd";
const REVIEW_TERM: &str = "adopt(std::os::fd::OwnedFd::from_raw_fd, received_fd, std::os::fd::OwnedFd, reviewed(fdpass_message_and_adoption), 1)";
const REVIEW_AT_OTHER: &str = "adopt(std::os::fd::OwnedFd::from_raw_fd, received_fd, std::os::fd::OwnedFd, reviewed(fdpass_message_and_adoption, at(crate::fdpass::unrelated)), 1)";

fn reviewed_fixture(
    root: &Path,
    edits: &[Edit],
    term: &str,
    current: bool,
    both_targets: bool,
) -> Result<(Comparison, gaps::Found), Error> {
    let files = fixture(root, "reviewed-adopter", REVIEW_FIXTURE, edits)?;
    let mut status = BTreeMap::from([(LINUX_GNU.to_owned(), Status::Implemented)]);
    if both_targets {
        status.insert("aarch64-unknown-linux-gnu".to_owned(), Status::Implemented);
    }
    let inventory = Inventory {
        rows: vec![Row {
            number: "14".to_owned(),
            id: "linux-fdpass".to_owned(),
            columns: [
                "`targets(linux_gnu)`".to_owned(),
                format!("`proof({REVIEW_OBLIGATION})`"),
                "`none()`".to_owned(),
                "`none()`".to_owned(),
                format!("`{term}`"),
            ],
            status,
            approved_headers: None,
            code: Some(record_of(
                "linux-fdpass",
                &empty_code("linux_fdpass"),
                &files,
            )),
        }],
    };
    let read = REVIEW_FIXTURE
        .iter()
        .map(|(_, path)| PathBuf::from(path))
        .collect();
    let evidence = current
        .then(|| {
            (
                "linux-fdpass".to_owned(),
                LINUX_GNU.to_owned(),
                REVIEW_OBLIGATION.to_owned(),
            )
        })
        .into_iter()
        .collect();
    let compiled = BTreeMap::from([(LINUX_GNU.to_owned(), read)]);
    Ok((
        crate::os::compare_with_evidence(&inventory, &files, &compiled, &evidence),
        crate::os::unchecked_with_evidence(&inventory, &compiled, &evidence),
    ))
}

fn role_keys(root: &Path, output: &mut impl Write) -> Result<(), Error> {
    let same = role_fixture(
        root,
        &[replace("src/roles.rs", "choose(3_i32)", "choose(2_i32)")],
        "one_of(2, 1)",
    )?;
    let prefix = |function| format!("roles|{LINUX_GNU}|roles::{function}|call choose|1");
    let wanted = BTreeSet::from([
        format!("{}|-|-", prefix("first")),
        format!("{}|0|arg(left, 0, one_of(1, 2))", prefix("first")),
        format!("{}|role(left)|call(choose, left, 1)", prefix("first")),
        format!("{}|-|-", prefix("second")),
        format!("{}|0|arg(right, 0, one_of(2, 1))", prefix("second")),
        format!("{}|role(right)|call(choose, right, 1)", prefix("second")),
    ]);
    if !same.violations.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "identical_predicates_share_count",
            &same.violations,
        ));
    }
    expect_proof_keys("identical_predicates_share_count", &same.records, &wanted)?;
    let adopted = format!("linux-fdpass|{LINUX_GNU}|linux_fdpass::adopt|{ADOPT_OPERATION}|1");
    for (case, current, both_targets) in [
        ("reviewed_adopter_handoff", true, false),
        ("reviewed_adopter_awaits_evidence", false, false),
        ("reviewed_adopter_requires_whole_group", true, true),
    ] {
        let (compared, gaps) = reviewed_fixture(root, &[], REVIEW_TERM, current, both_targets)?;
        let has_operand_gap = gaps.contains_key(&(
            "linux-fdpass".to_owned(),
            format!("role(received_fd) in {REVIEW_TERM}"),
            binding::OPERAND,
        ));
        if has_operand_gap == (current && !both_targets) {
            return Err(Error::self_test(
                CHECK,
                case,
                vec![format!("wrong role gap: {gaps:?}")],
            ));
        }
        if !compared.violations.is_empty() {
            return Err(Error::self_test_findings(CHECK, case, &compared.violations));
        }
        let mut wanted = BTreeSet::from([format!("{adopted}|-|-")]);
        if current && !both_targets {
            wanted.insert(format!("{adopted}|role(received_fd)|{REVIEW_TERM}"));
        }
        expect_proof_keys(case, &compared.records, &wanted)?;
        writeln!(output, "passed: {case}").map_err(Error::io("report check-os role cases"))?;
    }
    writeln!(output, "passed: identical_predicates_share_count")
        .map_err(Error::io("report check-os role cases"))
}

fn operand_cases(
    root: &Path,
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &Compiled,
    output: &mut impl Write,
) -> Result<usize, Error> {
    operand_positives(root, output)?;
    let (files, compiled) = planted_files(originals, &[], compiled)?;
    let clean = compare(inventory, &files, &compiled);
    if !clean.violations.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "operand cases, unplanted",
            &clean.violations,
        ));
    }
    production_operand_keys(&clean.records, &compiled)?;
    writeln!(
        output,
        "passed: {} production operand proof keys",
        clean.records.len()
    )
    .map_err(Error::io("report check-os operand cases"))?;
    if compiled.contains_key(LINUX_GNU) {
        writeln!(output, "passed: single_guarded_adoption")
            .map_err(Error::io("report check-os role cases"))?;
    }
    for name in [
        "local_integer_borrow",
        "reference_const_and_mut_type",
        "literal_c_string",
    ] {
        writeln!(output, "passed: {name}").map_err(Error::io("report check-os operand cases"))?;
    }
    settled_operand_keys(root)?;
    writeln!(
        output,
        "passed: settled_row23_all_operands; distinct_guarded_origin_roles"
    )
    .map_err(Error::io("report check-os operand cases"))?;

    let mut failures = Vec::new();
    for plant in OPERAND_PLANTS {
        let (files, built) = planted_files(originals, plant.edits, &compiled)?;
        let changed = recorded(inventory, plant.row, &files);
        let found = compare(&changed, &files, &built).violations;
        let matching = operand_diagnostic(plant, inventory, &built, &found);
        report_plant(
            plant.name,
            plant.expected,
            matching,
            &found,
            output,
            &mut failures,
        )?;
    }
    for (name, from, to, subject) in [
        (
            "row23_send_missing_dontwait",
            "const SEND_FLAGS: c_int = MSG_DONTWAIT;",
            "const SEND_FLAGS: c_int = 0;",
            "call sendto occurrence 1, operand 3, `arg(sendto, 3, eq(MSG_DONTWAIT))`",
        ),
        (
            "row23_receive_missing_dontwait",
            "const RECEIVE_FLAGS: c_int = MSG_DONTWAIT;",
            "const RECEIVE_FLAGS: c_int = 0;",
            "call recvmsg occurrence 1, operand 2, `arg(recvmsg, 2, eq(MSG_DONTWAIT))`",
        ),
    ] {
        let problems = settled(root, &[replace("src/linux_rtnetlink.rs", from, to)])?;
        let matching = problems.iter().find(|problem| {
            problem.contains(subject)
                && has_operand_location(
                    problem,
                    "src/linux_rtnetlink.rs",
                    crate::os::operand::PREDICATE,
                )
        });
        let message = match matching {
            Some(problem) => format!("caught: {name}: {problem}"),
            None if problems.is_empty() => {
                failures.push(format!("{name}: expected a flag mismatch at {subject}"));
                format!("admitted: {name}")
            }
            None => {
                failures.push(format!("{name}: {problems:?}"));
                format!("unexpected: {name}: {problems:?}")
            }
        };
        writeln!(output, "{message}").map_err(Error::io("report check-os operand cases"))?;
    }
    let objects = object_cases(root, originals, inventory, &compiled, output, &mut failures)?;
    let boundaries = boundary_cases(root, originals, inventory, &compiled, output, &mut failures)?;
    let roles = role_cases(root, originals, inventory, &compiled, output, &mut failures)?;
    if failures.is_empty() {
        role_keys(root, output)?;
        boundary_keys(root, output)?;
        Ok(OPERAND_PLANTS.len() + 2 + objects + boundaries + roles)
    } else {
        Err(Error::self_test(CHECK, "operand plants", failures))
    }
}

const RANDOM_SOURCE: &str = "src/linux_random.rs";
const HELPER_CALL: &str = "= arguments(piece) else {";
const HELPER_TAIL: &str = "    Some([address, length, FLAGS, 0, 0, 0])";
const FENCE_ARG: &str =
    "arg(core::sync::atomic::compiler_fence, 0, eq(core::sync::atomic::Ordering::SeqCst))";

const ARRAY_PLANTS: &[(&str, Edit, &str, &str)] = &[
    (
        "array_helper_second_call",
        replace(
            RANDOM_SOURCE,
            "    let Some([address",
            "    let _ = arguments(piece);\n    let Some([address",
        ),
        "call syscall occurrence 1",
        EXTRA_CALL,
    ),
    (
        "array_helper_cross_file_call",
        replace(
            "src/linux_random/number.rs",
            "pub(super) use x86_64::SYS_getrandom;",
            "pub(super) use x86_64::SYS_getrandom;\n\nfn other(piece: &mut [u8]) {\n    let _ = super::arguments(piece);\n}",
        ),
        "call syscall occurrence 1",
        EXTRA_CALL,
    ),
    (
        "array_helper_function_value",
        replace(
            RANDOM_SOURCE,
            "    let Some([address",
            "    let _helper = arguments;\n    let Some([address",
        ),
        "call syscall occurrence 1",
        INDIRECT_USE,
    ),
    (
        "archive_helper_early_some",
        replace(
            RANDOM_SOURCE,
            HELPER_TAIL,
            "    if piece.is_empty() { return Some([address, length, 1, 0, 0, 0]); }\n    Some([address, length, FLAGS, 0, 0, 0])",
        ),
        "call syscall occurrence 1",
        HELPER_BODY,
    ),
    (
        "archive_helper_trailing_method",
        replace(
            RANDOM_SOURCE,
            HELPER_CALL,
            "= arguments(piece).or(Some([0, 0, 1, 0, 0, 0])) else {",
        ),
        "call syscall occurrence 1",
        OUTPUT_FORM,
    ),
    (
        "array_helper_lower_bound",
        replace(RANDOM_SOURCE, "if length < 0 ||", "if length < -1 ||"),
        "operand 2, `arg(syscall, 2, at_least(0))`",
        PREDICATE,
    ),
    (
        "array_helper_upper_bound",
        replace(
            RANDOM_SOURCE,
            "const MAX_LENGTH: c_long = 256;",
            "const MAX_LENGTH: c_long = 257;",
        ),
        "operand 2, `arg(syscall, 2, at_most(256))`",
        PREDICATE,
    ),
    (
        "array_helper_nonzero_flags",
        replace(
            RANDOM_SOURCE,
            "const FLAGS: c_long = 0;",
            "const FLAGS: c_long = 1;",
        ),
        "operand 3, `arg(syscall, 3, eq(0))`",
        PREDICATE,
    ),
];

const SAFE_FIXTURE: &[(&str, &str)] = &[
    ("lib.rs.txt", "src/lib.rs"),
    ("fence.rs.txt", "src/fence.rs"),
    ("other.rs.txt", "src/other.rs"),
];
const OTHER_FENCE: &str = "core::sync::atomic::compiler_fence(Ordering::SeqCst);";

fn safe_fixture(root: &Path, edits: &[Edit]) -> Result<Comparison, Error> {
    let files = fixture(root, "safe-calls", SAFE_FIXTURE, edits)?;
    let row = |module: &str, foreign: String| Row {
        number: if module == "fence" { "1" } else { "2" }.to_owned(),
        id: module.to_owned(),
        columns: [
            "`targets(linux)`".to_owned(),
            foreign,
            "`none()`".to_owned(),
            "`none()`".to_owned(),
            "`none()`".to_owned(),
        ],
        status: BTreeMap::from([(LINUX_GNU.to_owned(), Status::Implemented)]),
        approved_headers: None,
        code: Some(record_of(module, &empty_code(module), &files)),
    };
    let inventory = Inventory {
        rows: vec![
            row("fence", format!("`safe_call({FENCE})`, `{FENCE_ARG}`")),
            row("other", "`source_proof(other_file)`".to_owned()),
        ],
    };
    let read = SAFE_FIXTURE
        .iter()
        .map(|(_, path)| PathBuf::from(path))
        .collect();
    Ok(compare(
        &inventory,
        &files,
        &BTreeMap::from([(LINUX_GNU.to_owned(), read)]),
    ))
}

fn boundary_cases(
    root: &Path,
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &Compiled,
    output: &mut impl Write,
    failures: &mut Vec<String>,
) -> Result<usize, Error> {
    for (name, edit, subject, reason) in ARRAY_PLANTS {
        let (files, built) = planted_files(originals, std::slice::from_ref(edit), compiled)?;
        let changed = recorded(inventory, "linux-random", &files);
        let found = compare(&changed, &files, &built).violations;
        let matching = target_diagnostic(
            "linux-random",
            subject,
            edit.file,
            reason,
            inventory,
            &built,
            &found,
        );
        report_plant(name, reason, matching, &found, output, failures)?;
    }
    let clean = safe_fixture(root, &[])?;
    if !clean.violations.is_empty() {
        return Err(Error::self_test_findings(
            CHECK,
            "safe call fixture, unplanted",
            &clean.violations,
        ));
    }
    for (name, replacement, reason) in [
        (
            "safe_call_second_file",
            "core::sync::atomic::compiler_fence(Ordering::Relaxed);",
            PREDICATE,
        ),
        (
            "archive_safe_match_first_arm",
            "core::sync::atomic::compiler_fence(match true { true => Ordering::SeqCst, false => Ordering::Relaxed });",
            crate::os::operand::OPERAND_FORM,
        ),
        (
            "archive_safe_cast",
            "core::sync::atomic::compiler_fence(Ordering::SeqCst as Ordering);",
            crate::os::operand::OPERAND_FORM,
        ),
        (
            "safe_call_nested_statement",
            "if true { core::sync::atomic::compiler_fence(Ordering::SeqCst); }",
            crate::os::operand::CALL_FORM,
        ),
    ] {
        let found =
            safe_fixture(root, &[replace("src/other.rs", OTHER_FENCE, replacement)])?.violations;
        let matching = found.iter().find(|problem| matches!(problem,
            Violation::Binding { id, target, what }
            if id == "fence" && target == LINUX_GNU
                && what.contains(&format!("other::second, safe_call {FENCE} occurrence 1"))
                && (reason == crate::os::operand::CALL_FORM || what.contains(&format!("operand 0, `{FENCE_ARG}`")))
                && has_operand_location(what, "src/other.rs", reason)));
        report_plant(name, reason, matching, &found, output, failures)?;
    }
    Ok(ARRAY_PLANTS.len() + 4)
}

fn boundary_keys(root: &Path, output: &mut impl Write) -> Result<(), Error> {
    for (name, edits, other_calls) in [
        ("standalone_safe_call_all_files", vec![], 1),
        (
            "two_safe_calls_one_line",
            vec![replace(
                "src/other.rs",
                OTHER_FENCE,
                "core::sync::atomic::compiler_fence(Ordering::SeqCst); core::sync::atomic::compiler_fence(Ordering::SeqCst);",
            )],
            2,
        ),
    ] {
        let compared = safe_fixture(root, &edits)?;
        if !compared.violations.is_empty() {
            return Err(Error::self_test_findings(CHECK, name, &compared.violations));
        }
        let mut wanted = BTreeSet::new();
        for (function, calls) in [("fence::first", 1), ("other::second", other_calls)] {
            for ordinal in 1..=calls {
                let key = format!("fence|{LINUX_GNU}|{function}|safe_call {FENCE}|{ordinal}");
                wanted.extend([format!("{key}|-|-"), format!("{key}|0|{FENCE_ARG}")]);
            }
        }
        expect_proof_keys(name, &compared.records, &wanted)?;
        writeln!(output, "passed: {name}").map_err(Error::io("report check-os operand cases"))?;
    }
    writeln!(output, "passed: closed_array_output")
        .map_err(Error::io("report check-os operand cases"))
}

/// An operand plant must find the intended diagnostic on every target
/// that builds the row. The two Part A reasons are source rules.
fn operand_diagnostic<'a>(
    plant: &Plant,
    inventory: &Inventory,
    built: &Compiled,
    violations: &'a [Violation],
) -> Option<&'a Violation> {
    let file = plant.edits.first()?.file;
    if matches!(
        plant.expected,
        crate::os::grammar::BINDING_SHADOWS | scan::BLOCK_BODY
    ) {
        return violations.iter().find(|problem| matches!(problem,
            Violation::Rule { file: path, what, .. } if path == Path::new(file) && *what == plant.expected));
    }
    let operation = match (plant.row, plant.name) {
        ("linux-dontdump", _) => "call madvise occurrence 1, operand 1,",
        ("linux-udp6", "archive_other_size_of") => "call bind occurrence 1, operand 2,",
        ("linux-udp6", "bits_missing_flag") => "call socket occurrence 1, operand 1,",
        ("linux-udp6", _) => "call socket occurrence 1, operand 0,",
        ("mem-wipe", _) => "write core::ptr::write_volatile occurrence 1, operand 1,",
        _ => return None,
    };
    target_diagnostic(
        plant.row,
        operation,
        file,
        plant.expected,
        inventory,
        built,
        violations,
    )
}

fn target_diagnostic<'a>(
    row: &str,
    subject: &str,
    file: &str,
    reason: &str,
    inventory: &Inventory,
    built: &Compiled,
    violations: &'a [Violation],
) -> Option<&'a Violation> {
    let row = inventory.rows.iter().find(|entry| entry.id == row)?;
    let mut targets: BTreeSet<_> = built
        .keys()
        .filter(|target| row.implemented_on(target))
        .collect();
    let mut first = None;
    for problem in violations {
        let Violation::Binding { id, target, what } = problem else {
            return None;
        };
        if id != &row.id
            || !what.contains(subject)
            || !has_operand_location(what, file, reason)
            || !targets.remove(target)
        {
            return None;
        }
        first.get_or_insert(problem);
    }
    targets.is_empty().then_some(first).flatten()
}

fn has_operand_location(what: &str, file: &str, reason: &str) -> bool {
    what.rsplit_once(" at ").is_some_and(|(_, location)| {
        location
            .strip_prefix(file)
            .and_then(|location| location.strip_prefix(':'))
            .and_then(|location| location.split_once(": "))
            .is_some_and(|(position, why)| {
                why == reason
                    && position.split_once(':').is_some_and(|(line, column)| {
                        line.parse::<usize>().is_ok_and(|line| line > 0)
                            && column.parse::<usize>().is_ok_and(|column| column > 0)
                    })
            })
    })
}

const OPERAND_FIXTURE: &[(&str, &str)] = &[
    ("lib.rs.txt", "src/lib.rs"),
    ("operand_fixture.rs.txt", "src/operand_fixture.rs"),
    ("abi.rs.txt", "src/operand_fixture/abi.rs"),
];

fn scalar_fixture(root: &Path, edits: &[Edit]) -> Result<crate::os::Comparison, Error> {
    let files = fixture(root, "operand-scalars", OPERAND_FIXTURE, edits)?;
    let mut code = empty_code("operand_fixture");
    code.constants.push("TARGET_VALUE".to_owned());
    code.structs.push("object".to_owned());
    let inventory = Inventory {
        rows: vec![Row {
            number: "1".to_owned(),
            id: "operand-fixture".to_owned(),
            columns: [
                "`targets(linux)`",
                "`decl(atoms)`, `decl(aliased)`, `decl(bounded)`, `decl(choices)`, `decl(inspect)`, \
                 `arg(atoms, 0, eq(core::sync::atomic::Ordering::SeqCst))`, \
                 `arg(atoms, 1, eq(10))`, `arg(aliased, 0, eq(TARGET_VALUE))`, \
                 `operand_type(aliased, every, core::ffi::c_long)`, \
                 `arg(bounded, 0, at_least(0))`, `arg(bounded, 0, at_most(256))`, \
                 `arg(bounded, 1, eq(12))`, `operand_type(bounded, after(0), core::ffi::c_int)`, \
                 `arg(choices, 0, one_of(1, 3))`, \
                 `pointee(inspect, 1, type(object))`, `pointee(inspect, 2, eq(size_of(object)))`",
                "`items(c_library)`",
                "`items(C, unsafe)`",
                "`call(atoms, 1)`, `call(aliased, 1)`, `call(bounded, 1)`, `call(choices, 1)`, `call(inspect, 1)`",
            ]
            .map(str::to_owned),
            status: BTreeMap::from([(LINUX_GNU.to_owned(), Status::Implemented)]),
            approved_headers: None,
            code: Some(record_of("operand-fixture", &code, &files)),
        }],
    };
    let read = OPERAND_FIXTURE
        .iter()
        .map(|(_, path)| PathBuf::from(path))
        .collect();
    Ok(compare(
        &inventory,
        &files,
        &BTreeMap::from([(LINUX_GNU.to_owned(), read)]),
    ))
}

fn operand_positives(root: &Path, output: &mut impl Write) -> Result<(), Error> {
    const CASE: &str = "operand fixture proof records";
    let compared = scalar_fixture(root, &[])?;
    if !compared.violations.is_empty() {
        return Err(Error::self_test_findings(CHECK, CASE, &compared.violations));
    }
    let expected = [
        (
            "integer_and_variant",
            "call atoms",
            &[
                (0, "arg(atoms, 0, eq(core::sync::atomic::Ordering::SeqCst))"),
                (1, "arg(atoms, 1, eq(10))"),
            ][..],
        ),
        (
            "target_constant_and_alias",
            "call aliased",
            &[
                (0, "arg(aliased, 0, eq(TARGET_VALUE))"),
                (0, "operand_type(aliased, every, core::ffi::c_long)"),
            ][..],
        ),
        (
            "local_scalar_and_refusal",
            "call bounded",
            &[
                (0, "arg(bounded, 0, at_least(0))"),
                (0, "arg(bounded, 0, at_most(256))"),
                (1, "arg(bounded, 1, eq(12))"),
                (1, "operand_type(bounded, after(0), core::ffi::c_int)"),
            ][..],
        ),
        (
            "exhaustive_enum_value_set",
            "call choices",
            &[(0, "arg(choices, 0, one_of(1, 3))")][..],
        ),
        (
            "local_struct_cast_and_size",
            "call inspect",
            &[
                (1, "pointee(inspect, 1, type(object))"),
                (2, "pointee(inspect, 2, eq(size_of(object)))"),
            ][..],
        ),
    ];
    let mut wanted = BTreeSet::new();
    for (function, operation, clauses) in expected {
        let prefix =
            format!("operand-fixture|{LINUX_GNU}|operand_fixture::{function}|{operation}|1");
        wanted.insert(format!("{prefix}|-|-"));
        wanted.extend(
            clauses
                .iter()
                .map(|(index, clause)| format!("{prefix}|{index}|{clause}")),
        );
    }
    expect_proof_keys(CASE, &compared.records, &wanted)?;
    for (name, _, _) in expected {
        writeln!(output, "passed: {name}").map_err(Error::io("report check-os operand cases"))?;
    }
    Ok(())
}

/// The settled fixture checks every local operand proof.
fn settled_operand_keys(root: &Path) -> Result<(), Error> {
    const CASE: &str = "settled row 23 operand proof records";
    let files = fixture(root, "rtnetlink-settled", SETTLED, &[])?;
    let compared = compare_row23(settled_cells(root)?, &files);
    let expected = [
        (
            "open",
            "socket",
            &[
                "0|arg(socket, 0, eq(AF_NETLINK))",
                "1|arg(socket, 1, bits(SOCK_RAW, SOCK_CLOEXEC))",
                "2|arg(socket, 2, eq(NETLINK_ROUTE))",
            ][..],
        ),
        (
            "bind_to",
            "bind",
            &[
                "1|pointee(bind, 1, type(sockaddr_nl))",
                "1|pointee(bind, 1, fields(nl_family, AF_NETLINK, nl_groups, one_of(0, bits(RTMGRP_LINK, RTMGRP_IPV4_IFADDR))))",
                "2|arg(bind, 2, eq(size_of(sockaddr_nl)))",
            ][..],
        ),
        (
            "send_to",
            "sendto",
            &[
                "3|arg(sendto, 3, eq(MSG_DONTWAIT))",
                "4|pointee(sendto, 4, type(sockaddr_nl))",
                "4|pointee(sendto, 4, fields(nl_family, AF_NETLINK, nl_pid, 0, nl_groups, 0))",
                "5|arg(sendto, 5, eq(size_of(sockaddr_nl)))",
            ][..],
        ),
        (
            "receive_message",
            "recvmsg",
            &[
                "1|pointee(recvmsg, 1, type(msghdr))",
                "2|arg(recvmsg, 2, eq(MSG_DONTWAIT))",
            ][..],
        ),
        (
            "wake_socket",
            "eventfd",
            &[
                "0|arg(eventfd, 0, eq(0))",
                "1|arg(eventfd, 1, bits(EFD_CLOEXEC, EFD_NONBLOCK))",
            ][..],
        ),
        (
            "wait",
            "poll",
            &[
                "0|pointee(poll, 0, length(2))",
                "0|pointee(poll, 0, every_field(events, eq(POLLIN)))",
                "1|arg(poll, 1, eq(2))",
                "2|arg(poll, 2, at_least(0))",
            ][..],
        ),
    ];
    let mut wanted = BTreeSet::new();
    for (function, operation, clauses) in expected {
        let prefix =
            format!("linux-rtnetlink|{LINUX_GNU}|linux_rtnetlink::{function}|call {operation}|1");
        wanted.insert(format!("{prefix}|-|-"));
        wanted.extend(clauses.iter().map(|clause| format!("{prefix}|{clause}")));
    }
    let adopt = format!("linux-rtnetlink|{LINUX_GNU}|linux_rtnetlink::adopt|{ADOPT_OPERATION}|1");
    let term = "adopt(std::os::fd::OwnedFd::from_raw_fd, route_or_wake_fd, std::os::fd::OwnedFd, all_origins(guarded_return(socket, at_least(0)), guarded_return(eventfd, at_least(0))), 1)";
    wanted.insert(format!("{adopt}|-|-"));
    for subject in [
        "role(route_or_wake_fd)",
        "guarded_return(socket, at_least(0))",
        "guarded_return(eventfd, at_least(0))",
    ] {
        wanted.insert(format!("{adopt}|{subject}|{term}"));
    }
    if !compared.violations.is_empty() {
        return Err(Error::self_test_findings(CHECK, CASE, &compared.violations));
    }
    expect_proof_keys(CASE, &compared.records, &wanted)?;
    distinct_guarded_roles(root, wanted, term)
}

fn distinct_guarded_roles(
    root: &Path,
    mut wanted: BTreeSet<String>,
    original: &str,
) -> Result<(), Error> {
    const CASE: &str = "distinct_guarded_origin_roles";
    let files = fixture(
        root,
        "rtnetlink-settled",
        SETTLED,
        &[
            replace(
                "src/linux_rtnetlink.rs",
                "    Ok(adopt(descriptor))\n}\n\nfn adopt",
                "    Ok(adopt_wake(descriptor))\n}\n\nfn adopt",
            ),
            replace(
                "src/linux_rtnetlink.rs",
                "fn bind_to(",
                "fn adopt_wake(descriptor: c_int) -> OwnedFd {\n    #[expect(unsafe_code, reason = \"linux-rtnetlink\")]\n    unsafe { OwnedFd::from_raw_fd(descriptor) }\n}\n\nfn bind_to(",
            ),
        ],
    )?;
    let [targets, foreign, link, declaration, counts] = settled_cells(root)?;
    let mut terms = Vec::new();
    wanted.retain(|key| !key.contains("|adopt std::"));
    for (role, producer, function) in [
        ("route_fd", "socket", "adopt"),
        ("wake_fd", "eventfd", "adopt_wake"),
    ] {
        let origin = format!("guarded_return({producer}, at_least(0))");
        let term = format!(
            "adopt(std::os::fd::OwnedFd::from_raw_fd, {role}, std::os::fd::OwnedFd, {origin}, 1)"
        );
        let prefix =
            format!("linux-rtnetlink|{LINUX_GNU}|linux_rtnetlink::{function}|{ADOPT_OPERATION}|1");
        wanted.insert(format!("{prefix}|-|-"));
        wanted.insert(format!("{prefix}|role({role})|{term}"));
        wanted.insert(format!("{prefix}|{origin}|{term}"));
        terms.push(term);
    }
    let replacement = terms.join("`, `");
    let compared = compare_row23(
        [
            targets,
            foreign,
            link,
            declaration,
            counts.replace(original, &replacement),
        ],
        &files,
    );
    if !compared.violations.is_empty() {
        return Err(Error::self_test_findings(CHECK, CASE, &compared.violations));
    }
    expect_proof_keys(CASE, &compared.records, &wanted)
}

/// The slice's operation and clause keys, with target groups expanded on
/// each lane. The group comes first, then row, function, operation,
/// ordinal, operand index and clause.
const PRODUCTION_OPERANDS: &str = "\
linux|unix-nodump|unix_nodump::set_not_dumpable|call prctl|1|-|-
linux|unix-nodump|unix_nodump::set_not_dumpable|call prctl|1|0|arg(set_dumpable, 0, eq(PR_SET_DUMPABLE))
linux|unix-nodump|unix_nodump::set_not_dumpable|call prctl|1|1|arg(set_dumpable, 1, eq(0))
linux|unix-nodump|unix_nodump::set_not_dumpable|call prctl|1|1|operand_type(set_dumpable, after(0), core::ffi::c_ulong)
linux|unix-nodump|unix_nodump::set_not_dumpable|call prctl|1|2|operand_type(set_dumpable, after(0), core::ffi::c_ulong)
linux|unix-nodump|unix_nodump::set_not_dumpable|call prctl|1|3|operand_type(set_dumpable, after(0), core::ffi::c_ulong)
linux|unix-nodump|unix_nodump::set_not_dumpable|call prctl|1|4|operand_type(set_dumpable, after(0), core::ffi::c_ulong)
linux|unix-nodump|unix_nodump::set_not_dumpable|call prctl|1|role(set_dumpable)|call(prctl, set_dumpable, 1)
linux|unix-nodump|unix_nodump::dumpable|call prctl|1|-|-
linux|unix-nodump|unix_nodump::dumpable|call prctl|1|0|arg(get_dumpable, 0, eq(PR_GET_DUMPABLE))
linux|unix-nodump|unix_nodump::dumpable|call prctl|1|1|operand_type(get_dumpable, after(0), core::ffi::c_ulong)
linux|unix-nodump|unix_nodump::dumpable|call prctl|1|2|operand_type(get_dumpable, after(0), core::ffi::c_ulong)
linux|unix-nodump|unix_nodump::dumpable|call prctl|1|3|operand_type(get_dumpable, after(0), core::ffi::c_ulong)
linux|unix-nodump|unix_nodump::dumpable|call prctl|1|4|operand_type(get_dumpable, after(0), core::ffi::c_ulong)
linux|unix-nodump|unix_nodump::dumpable|call prctl|1|role(get_dumpable)|call(prctl, get_dumpable, 1)
linux|linux-peercred|linux_peercred::stream_type|call getsockopt|1|-|-
linux|linux-peercred|linux_peercred::stream_type|call getsockopt|1|1|arg(stream_type, 1, eq(SOL_SOCKET))
linux|linux-peercred|linux_peercred::stream_type|call getsockopt|1|2|arg(stream_type, 2, eq(SO_TYPE))
linux|linux-peercred|linux_peercred::stream_type|call getsockopt|1|3|pointee(stream_type, 3, type(core::ffi::c_int))
linux|linux-peercred|linux_peercred::stream_type|call getsockopt|1|4|pointee(stream_type, 4, eq(size_of(core::ffi::c_int)))
linux|linux-peercred|linux_peercred::stream_type|call getsockopt|1|role(stream_type)|call(getsockopt, stream_type, 1)
linux|linux-peercred|linux_peercred::read|call getsockopt|1|-|-
linux|linux-peercred|linux_peercred::read|call getsockopt|1|1|arg(peer_credentials, 1, eq(SOL_SOCKET))
linux|linux-peercred|linux_peercred::read|call getsockopt|1|2|arg(peer_credentials, 2, eq(SO_PEERCRED))
linux|linux-peercred|linux_peercred::read|call getsockopt|1|3|pointee(peer_credentials, 3, type(ucred))
linux|linux-peercred|linux_peercred::read|call getsockopt|1|4|pointee(peer_credentials, 4, eq(size_of(ucred)))
linux|linux-peercred|linux_peercred::read|call getsockopt|1|role(peer_credentials)|call(getsockopt, peer_credentials, 1)
linux_gnu|linux-fdpass|linux_fdpass::adopt|adopt std::os::fd::OwnedFd::from_raw_fd|1|-|-
linux|linux-udp6|linux_udp6::adopt|adopt std::os::fd::OwnedFd::from_raw_fd|1|-|-
linux|linux-udp6|linux_udp6::adopt|adopt std::os::fd::OwnedFd::from_raw_fd|1|role(udp_socket)|adopt(std::os::fd::OwnedFd::from_raw_fd, udp_socket, std::os::fd::OwnedFd, guarded_return(socket, at_least(0)), 1)
linux|linux-udp6|linux_udp6::adopt|adopt std::os::fd::OwnedFd::from_raw_fd|1|guarded_return(socket, at_least(0))|adopt(std::os::fd::OwnedFd::from_raw_fd, udp_socket, std::os::fd::OwnedFd, guarded_return(socket, at_least(0)), 1)
linux|linux-clock|linux_clock::read|call clock_gettime|1|-|-
linux|linux-clock|linux_clock::read|call clock_gettime|1|0|arg(clock_gettime, 0, one_of(CLOCK_BOOTTIME, CLOCK_MONOTONIC))
linux|linux-dontdump|linux_dontdump::dont_dump|call madvise|1|-|-
linux|linux-dontdump|linux_dontdump::dont_dump|call madvise|1|1|arg(madvise, 1, eq(65536))
linux|linux-dontdump|linux_dontdump::dont_dump|call madvise|1|2|arg(madvise, 2, eq(MADV_DONTDUMP))
linux_gnu|linux-fdpass|linux_fdpass::receive_message|call recvmsg|1|-|-
linux_gnu|linux-fdpass|linux_fdpass::receive_message|call recvmsg|1|2|arg(recvmsg, 2, eq(MSG_CMSG_CLOEXEC))
linux_gnu|linux-fdpass|linux_fdpass::receive_message|call recvmsg|1|1|pointee(recvmsg, 1, type(msghdr))
linux_gnu|linux-fdpass|linux_fdpass::send_message|call sendmsg|1|-|-
linux_gnu|linux-fdpass|linux_fdpass::send_message|call sendmsg|1|2|arg(sendmsg, 2, eq(MSG_NOSIGNAL))
linux_gnu|linux-fdpass|linux_fdpass::send_message|call sendmsg|1|1|pointee(sendmsg, 1, type(msghdr))
linux|linux-mount|linux_mount::mount|call mount|1|-|-
linux|linux-mount|linux_mount::mount|call mount|1|3|arg(mount, 3, bits(MS_NOSUID, MS_NODEV))
linux|linux-mount|linux_mount::mount|call mount|1|2|pointee(mount, 2, c_string(\"fuse\"))
linux|linux-poll-mount|linux_poll_mount::poll_fds|call poll|1|-|-
linux|linux-poll-mount|linux_poll_mount::poll_fds|call poll|1|1|arg(poll, 1, one_of(3, 4))
linux|linux-poll-mount|linux_poll_mount::poll_fds|call poll|1|2|arg(poll, 2, at_least(1))
linux|linux-poll-mount|linux_poll_mount::poll_fds|call poll|1|2|arg(poll, 2, at_most(250))
linux|linux-poll-mount|linux_poll_mount::poll_fds|call poll|1|0|pointee(poll, 0, length(4))
linux|linux-poll-mount|linux_poll_mount::poll_fds|call poll|1|0|pointee(poll, 0, every_field(events, eq(POLLIN)))
linux|linux-poll-mount|linux_poll_mount::poll_fds|call poll|1|0|pointee(poll, 0, every_field(revents, eq(0)))
linux|linux-poll-read|linux_poll_read::poll_fd|call poll|1|-|-
linux|linux-poll-read|linux_poll_read::poll_fd|call poll|1|1|arg(poll, 1, eq(1))
linux|linux-poll-read|linux_poll_read::poll_fd|call poll|1|2|arg(poll, 2, eq(1))
linux|linux-poll-read|linux_poll_read::poll_fd|call poll|1|0|pointee(poll, 0, type(pollfd))
linux|linux-poll-read|linux_poll_read::poll_fd|call poll|1|0|pointee(poll, 0, fields(events, POLLIN, revents, 0))
linux|linux-random|linux_random::getrandom|call syscall|1|-|-
linux|linux-random|linux_random::getrandom|call syscall|1|0|arg(syscall, 0, eq(SYS_getrandom))
linux|linux-random|linux_random::getrandom|call syscall|1|2|arg(syscall, 2, at_least(0))
linux|linux-random|linux_random::getrandom|call syscall|1|2|arg(syscall, 2, at_most(256))
linux|linux-random|linux_random::getrandom|call syscall|1|3|arg(syscall, 3, eq(0))
linux|linux-random|linux_random::getrandom|call syscall|1|0|operand_type(syscall, every, core::ffi::c_long)
linux|linux-random|linux_random::getrandom|call syscall|1|1|operand_type(syscall, every, core::ffi::c_long)
linux|linux-random|linux_random::getrandom|call syscall|1|2|operand_type(syscall, every, core::ffi::c_long)
linux|linux-random|linux_random::getrandom|call syscall|1|3|operand_type(syscall, every, core::ffi::c_long)
linux|linux-random|linux_random::getrandom|call syscall|1|4|operand_type(syscall, every, core::ffi::c_long)
linux|linux-random|linux_random::getrandom|call syscall|1|5|operand_type(syscall, every, core::ffi::c_long)
linux|linux-random|linux_random::getrandom|call syscall|1|6|operand_type(syscall, every, core::ffi::c_long)
linux|linux-statvfs|linux_statvfs::query|call fstatvfs|1|-|-
linux|linux-statvfs|linux_statvfs::query|call fstatvfs|1|1|pointee(fstatvfs, 1, type(statvfs))
linux|linux-udp6|linux_udp6::bind_to|call bind|1|-|-
linux|linux-udp6|linux_udp6::bind_to|call bind|1|2|arg(bind, 2, eq(size_of(sockaddr_in6)))
linux|linux-udp6|linux_udp6::bind_to|call bind|1|1|pointee(bind, 1, type(sockaddr_in6))
linux|linux-udp6|linux_udp6::bind_to|call bind|1|1|pointee(bind, 1, fields(sin6_family, AF_INET6, sin6_scope_id, 0))
linux|linux-udp6|linux_udp6::open|call socket|1|-|-
linux|linux-udp6|linux_udp6::open|call socket|1|0|arg(socket, 0, eq(AF_INET6))
linux|linux-udp6|linux_udp6::open|call socket|1|1|arg(socket, 1, bits(SOCK_DGRAM, SOCK_CLOEXEC))
linux|linux-udp6|linux_udp6::open|call socket|1|2|arg(socket, 2, eq(0))
linux|linux-udp6|linux_udp6::restrict|call setsockopt|1|-|-
linux|linux-udp6|linux_udp6::restrict|call setsockopt|1|1|arg(setsockopt, 1, eq(IPPROTO_IPV6))
linux|linux-udp6|linux_udp6::restrict|call setsockopt|1|2|arg(setsockopt, 2, eq(IPV6_V6ONLY))
linux|linux-udp6|linux_udp6::restrict|call setsockopt|1|4|arg(setsockopt, 4, eq(size_of(core::ffi::c_int)))
linux|linux-udp6|linux_udp6::restrict|call setsockopt|1|3|pointee(setsockopt, 3, eq(1))
linux|linux-udp6|linux_udp6::restrict|call setsockopt|1|3|pointee(setsockopt, 3, type(core::ffi::c_int))
all|mem-wipe|mem_wipe::zero|write core::ptr::write_volatile|1|-|-
all|mem-wipe|mem_wipe::zero|write core::ptr::write_volatile|1|1|arg(core::ptr::write_volatile, 1, eq(0))
all|mem-wipe|mem_wipe::zero|write core::ptr::write_volatile|1|1|operand_type(core::ptr::write_volatile, 1, u8)
all|mem-wipe|mem_wipe::wipe|safe_call core::sync::atomic::compiler_fence|1|-|-
all|mem-wipe|mem_wipe::wipe|safe_call core::sync::atomic::compiler_fence|1|0|arg(core::sync::atomic::compiler_fence, 0, eq(core::sync::atomic::Ordering::SeqCst))
linux|unix-nodump|unix_nodump::zero_core_limit|call setrlimit|1|-|-
linux|unix-nodump|unix_nodump::zero_core_limit|call setrlimit|1|0|arg(setrlimit, 0, eq(RLIMIT_CORE))
linux|unix-nodump|unix_nodump::zero_core_limit|call setrlimit|1|1|pointee(setrlimit, 1, fields(rlim_cur, 0, rlim_max, 0))";

fn production_operand_keys(
    records: &[crate::os::operand::Record],
    compiled: &Compiled,
) -> Result<(), Error> {
    const CASE: &str = "production operand proof records";
    let mut wanted = BTreeSet::new();
    for entry in PRODUCTION_OPERANDS.lines() {
        let Some((group, rest)) = entry.split_once('|') else {
            return Err(Error::self_test(
                CHECK,
                CASE,
                vec![format!("invalid entry {entry}")],
            ));
        };
        let Some((row, subject)) = rest.split_once('|') else {
            return Err(Error::self_test(
                CHECK,
                CASE,
                vec![format!("invalid entry {entry}")],
            ));
        };
        let targets = crate::os::contract::group(group).ok_or_else(|| {
            Error::self_test(CHECK, CASE, vec![format!("unknown target group {group}")])
        })?;
        for &target in targets
            .iter()
            .filter(|target| compiled.contains_key(**target))
        {
            wanted.insert(format!("{row}|{target}|{subject}"));
        }
    }
    expect_proof_keys(CASE, records, &wanted)
}

fn expect_proof_keys(
    case: &'static str,
    records: &[crate::os::operand::Record],
    wanted: &BTreeSet<String>,
) -> Result<(), Error> {
    let mut held = BTreeSet::new();
    for record in records {
        if !held.insert(record.key()) {
            return Err(Error::self_test(
                CHECK,
                case,
                vec![format!("duplicate record {record}")],
            ));
        }
    }
    if *wanted != held {
        return Err(Error::self_test(
            CHECK,
            case,
            wanted
                .difference(&held)
                .map(|key| format!("missing {key}"))
                .chain(
                    held.difference(wanted)
                        .map(|key| format!("unexpected {key}")),
                )
                .collect(),
        ));
    }
    Ok(())
}
