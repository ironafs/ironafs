// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The self-test's plants of the row clauses (ADR 0005, point 2): one
//! planted fault each, failing with its own diagnostic, for #180's
//! acceptance criteria 2 and 3, and the pinned list of gaps (`gaps`).
//!
//! A plant in the crate's own code is made in the code and in the copy
//! alike (the row's record is rebuilt from the planted code), so the
//! comparison with the copy passes and only the clauses can catch it.
//! Faults no implemented row can carry are planted in the row 23 fixtures
//! (`tests/fixtures/os/`, never compiled) or in a row written for the case.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use super::{CHECK, Edit, planted_files, replace};
use crate::Error;
use crate::os::binding::{self, Observed};
use crate::os::contract::Contract;
use crate::os::gaps;
use crate::os::inventory::{self, Block, BlockKind, Code, ExternBlock, Inventory, Row, Status};
use crate::os::resolve::Modules;
use crate::os::scan::{self, ExternItem, SiteKind};
use crate::os::{CrateFile, Violation, compare};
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
            "#[expect(unsafe_code, reason = \"mem-wipe\")]\nunsafe impl Send for Shadow {}\n\n\
             fn zero(byte: &mut u8) {",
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
        expected: "holds 2 adoption blocks of `core::os::fd::OwnedFd::from_raw_fd` where the row \
                   requires 1",
    },
    Plant {
        name: "a call passing a flag the row excludes",
        row: "linux-fdpass",
        edits: &[replace(
            "src/linux_fdpass.rs",
            "const SEND_FLAGS: c_int = MSG_NOSIGNAL;",
            "const SEND_FLAGS: c_int = MSG_NOSIGNAL | MSG_CMSG_CLOEXEC;",
        )],
        expected: "does not meet `arg(sendmsg, 2, eq(MSG_NOSIGNAL))`",
    },
    Plant {
        name: "a restricted argument whose value the check cannot establish (a parameter passed \
               through)",
        row: "linux-clock",
        edits: &[replace(
            "src/linux_clock.rs",
            "fn clock_id(clock: OsClock)",
            "pub fn read_any(id: core::ffi::c_int) -> io::Result<(i64, i64)> {\n    read(id)\n}\n\n\
             fn clock_id(clock: OsClock)",
        )],
        expected: "is public, so its callers are unknown",
    },
];

/// A restriction no proof establishes: added to a row's cell in the copy
/// (the comparison reads the copy's cells, held equal to the ADR).
const UNESTABLISHED: (&str, &str, &str) = (
    "linux-clock",
    "`source_proof(clock_private_site)`",
    "`source_proof(clock_private_site)`, `arg(clock_gettime, 1, non_null())`",
);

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
    let found = unestablished(originals, inventory, compiled)?;
    report(
        output,
        "a restriction neither checked nor bound to evidence",
        &found,
    )?;
    let found = unreadable(adr, inventory)?;
    report(output, "a row text the check cannot read", &found)?;
    let found = impl_count()?;
    report(output, "an unsafe impl count that differs", &found)?;
    for (name, plants, expected) in SETTLED_PLANTS {
        let problems = settled(root, plants)?;
        let found = expect(name, &problems, expected)?;
        report(output, name, &found)?;
    }
    let found = historical(root)?;
    report(output, "row 23 as it stood at bcd0495", &found)?;
    gap_cases(inventory, compiled)?;
    report(
        output,
        "a gap the pinned list does not hold, and a pinned entry that is no longer a gap",
        "both diagnostics",
    )?;
    Ok(ran)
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
    let problems = clause_problems(plant.name, plant.row, compare(&changed, &files, &compiled))?;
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
    let found: Vec<Violation> = compare(&changed, &files, &compiled);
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

/// A `non_null` restriction on an integer operand: no proof establishes it,
/// and it is no evidence clause, so it fails rather than passing unseen.
fn unestablished(
    originals: &BTreeMap<PathBuf, String>,
    inventory: &Inventory,
    compiled: &Compiled,
) -> Result<String, Error> {
    const NAME: &str = "a restriction neither checked nor bound to evidence";
    let (row, from, to) = UNESTABLISHED;
    let (files, compiled) = planted_files(originals, &[], compiled)?;
    let mut changed = inventory.clone();
    for entry in changed.rows.iter_mut().filter(|entry| entry.id == row) {
        if let Some(cell) = entry.columns.get_mut(1) {
            *cell = cell.replacen(from, to, 1);
        }
    }
    let problems = clause_problems(NAME, row, compare(&changed, &files, &compiled))?;
    expect(
        NAME,
        &problems,
        "`non_null` is a predicate this proof does not establish",
    )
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
/// where its count is one: no implemented row carries `impl` terms.
fn impl_count() -> Result<String, Error> {
    const NAME: &str = "an unsafe impl count that differs";
    const SOURCE: &str = "#[expect(unsafe_code, reason = \"windows-dns\")]\n\
         #[link(name = \"Dnsapi.dll\", kind = \"raw-dylib\")]\n\
         unsafe extern \"system\" { fn Query(request: *const c_void) -> u32; }\n\
         #[expect(unsafe_code, reason = \"windows-dns\")]\nunsafe impl Send for QueryBlock {}\n\
         #[expect(unsafe_code, reason = \"windows-dns\")]\nunsafe impl Send for QueryBlock {}\n\
         fn f() {\n#[expect(unsafe_code, reason = \"windows-dns\")]\n\
         let status = unsafe { Query(request) };\n}\n";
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
        .map(|site| Observed {
            file,
            line: site.line,
            at: site.at,
            kind: &site.kind,
            imports: &scanned.imports,
        })
        .collect();
    let modules = Modules::new([(file, &scanned.imports)]);
    let problems = binding::problems(&contract, "x86_64-pc-windows-msvc", &sites, &modules);
    expect(
        NAME,
        &problems,
        "holds 2 unsafe impls of `core::marker::Send for crate::windows_dns::QueryBlock` where \
         the row requires 1",
    )
}

/// One planted source change in a fixture: file, from, to.
pub(crate) type FixturePlant = (&'static str, &'static str, &'static str);

/// The settled row 23 fixture's files: (fixture file, crate path).
pub(crate) const SETTLED: &[(&str, &str)] = &[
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

/// The settled fixture's plants of criterion 2: name, plants, phrase.
const SETTLED_PLANTS: &[(&str, &[FixturePlant], &str)] = &[
    (
        "a value outside a range the row states (a poll timeout of -1)",
        &[(
            "src/linux_rtnetlink.rs",
            "    let timeout: c_int = WAIT_MS;",
            "    let timeout: c_int = -1;",
        )],
        "does not meet `arg(poll, 2, at_least(0))`",
    ),
    (
        "an entry count outside the row's (three pollfd entries)",
        &[(
            "src/linux_rtnetlink.rs",
            "    ];\n    let pointer",
            "        pollfd {\n            fd: wake,\n            events: POLLIN,\n            \
             revents: 0,\n        },\n    ];\n    let pointer",
        )],
        "holds 3 entries, not 2",
    ),
    (
        "a literal the row fixes replaced by another (eventfd with an initial value of 1)",
        &[(
            "src/linux_rtnetlink.rs",
            "    let initial: c_uint = 0;",
            "    let initial: c_uint = 1;",
        )],
        "does not meet `arg(eventfd, 0, eq(0))`",
    ),
];

/// A fixture's files under `tests/fixtures/os/<dir>`, at the crate paths
/// they stand for, `plants` applied, scanned.
pub(crate) fn fixture(
    root: &Path,
    dir: &str,
    files: &[(&str, &str)],
    plants: &[FixturePlant],
) -> Result<Vec<CrateFile>, Error> {
    // Every plant names one of the fixture's files: one naming none
    // would plant nothing and leave its case passing for another reason.
    for (file, from, _) in plants {
        if !files.iter().any(|(_, path)| path == file) {
            return Err(Error::self_test(
                CHECK,
                "a fixture plant",
                vec![format!("names no file of the fixture: {file}: {from}")],
            ));
        }
    }
    let mut found = Vec::new();
    for (name, path) in files {
        let source = root
            .join("crates/xtask/tests/fixtures/os")
            .join(dir)
            .join(name);
        let mut text = std::fs::read_to_string(&source)
            .map_err(Error::path_io("read check-os fixture", &source))?;
        for (file, from, to) in plants {
            if file == path {
                if !text.contains(from) {
                    return Err(Error::self_test(
                        CHECK,
                        "a fixture plant",
                        vec![format!("not in {path}: {from}")],
                    ));
                }
                text = text.replacen(from, to, 1);
            }
        }
        found.push(CrateFile::read(PathBuf::from(path), text).map_err(|error| {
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
pub(crate) fn row23_problems(
    cells: [String; 5],
    files: &[CrateFile],
) -> Result<Vec<String>, Error> {
    let empty = empty_code("linux_rtnetlink");
    let inventory = Inventory {
        rows: vec![Row {
            number: "23".to_owned(),
            id: "linux-rtnetlink".to_owned(),
            columns: cells,
            status: BTreeMap::from([(LINUX_GNU.to_owned(), Status::Implemented)]),
            code: Some(record_of("linux-rtnetlink", &empty, files)),
        }],
    };
    let read: BTreeSet<PathBuf> = files.iter().map(|file| file.path.clone()).collect();
    let found = compare(
        &inventory,
        files,
        &BTreeMap::from([(LINUX_GNU.to_owned(), read)]),
    );
    let problems = clause_problems("row 23", "linux-rtnetlink", found)?;
    // The fixture's record names no C facts; the ABI check is not the case.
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
/// row: both missing calls, their counts, and both `MSG_DONTWAIT` flags.
pub(crate) const HISTORICAL_MISSES: &[&str] = &[
    "does not declare `eventfd`, which the row requires here",
    "does not declare `poll`, which the row requires here",
    "holds 0 call blocks of `eventfd` where the row requires 1",
    "holds 0 call blocks of `poll` where the row requires 1",
    "does not meet `arg(sendto, 3, eq(MSG_DONTWAIT))`",
    "does not meet `arg(recvmsg, 2, eq(MSG_DONTWAIT))`",
];

/// The settled fixture's clause problems with `plants`.
pub(crate) fn settled(root: &Path, plants: &[FixturePlant]) -> Result<Vec<String>, Error> {
    let files = fixture(root, "rtnetlink-settled", SETTLED, plants)?;
    row23_problems(settled_cells(root)?, &files)
}

/// Criterion 3: row 23 as it stood at `bcd0495`, held to the amended row,
/// fails naming the two missing calls, the count and both flags.
pub(crate) fn historical(root: &Path) -> Result<String, Error> {
    const NAME: &str = "row 23 as it stood at bcd0495";
    let files = fixture(root, "rtnetlink-bcd0495", HISTORICAL, &[])?;
    let problems = row23_problems(adr_cells(root)?, &files)?;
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
    Ok("missing eventfd and poll, their call counts, and both MSG_DONTWAIT flags".to_owned())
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
