// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compare the sources and records as the implemented target set changes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::{CHECK, plant};
use crate::os::inventory::fixtures::{
    DARWIN_NODUMP, DARWIN_NODUMP_ABI, ID, LINUX, MAC, Pair, darwin_nodump, live_row, shared,
};
use crate::os::inventory::{Inventory, Status};
use crate::os::{Compiled, CrateFile, Violation, compare};
use crate::{Error, finding_lines};

#[cfg(test)]
mod tests;

const SHARED: &str = include_str!("../../../tests/fixtures/os-inventory/shared.rs.in");
const SHARED_PATH: &str = "src/fixture_shared.rs";
const NODUMP_PATH: &str = "src/unix_nodump.rs";
const NODUMP_ABI_PATH: &str = "src/unix_nodump/abi.rs";
const SHARED_ON_APPROVED: &str = "aarch64-apple-darwin: `fixture-shared` holds [block: fixture_call(), extern \"C\" block (link none): fn fixture_call] where sites.json records [] (ADR 0005, point 6.7)";

fn checked(root: &Path, pair: &Pair, name: &'static str) -> Result<Inventory, Error> {
    pair.read(root)?
        .map_err(|found| Error::self_test_findings(CHECK, name, &found))
}

fn scan(path: &str, source: &str, name: &'static str) -> Result<CrateFile, Error> {
    CrateFile::read(PathBuf::from(path), source)
        .map_err(|error| Error::self_test(CHECK, name, vec![error.to_string()]))
}

fn hold(name: &'static str, found: &[Violation], expected: &[&str]) -> Result<(), Error> {
    if finding_lines(found) == expected {
        Ok(())
    } else {
        Err(Error::self_test_findings(CHECK, name, found))
    }
}

fn compiled(targets: &[&str], files: &[CrateFile]) -> Compiled {
    LINUX
        .iter()
        .copied()
        .chain([MAC])
        .map(|target| {
            let read = if targets.contains(&target) {
                files.iter().map(|file| file.path.clone()).collect()
            } else {
                BTreeSet::new()
            };
            (target.to_owned(), read)
        })
        .collect()
}

/// Each step checks the full source set and the one mirror for its status set.
fn transition(
    root: &Path,
    name: &'static str,
    targets: &[&str],
    headers: bool,
) -> Result<(), Error> {
    let inventory = checked(root, &shared(targets, headers)?, name)?;
    let [row] = inventory.rows.as_slice() else {
        return Err(Error::self_test(
            CHECK,
            name,
            vec!["expected one fixture row".to_owned()],
        ));
    };
    let header_names: &[&str] = if headers { &["a.h", "b.h"] } else { &[] };
    let expected_status: BTreeMap<_, _> = LINUX
        .iter()
        .copied()
        .chain([MAC])
        .map(|target| {
            let status = if targets.contains(&target) {
                Status::Implemented
            } else {
                Status::Approved
            };
            (target.to_owned(), status)
        })
        .collect();
    let (staged, code) = if targets.is_empty() {
        (headers.then_some(header_names), None)
    } else {
        (None, Some(header_names))
    };
    let actual_staged = row
        .approved_headers
        .as_ref()
        .map(|list| list.iter().map(String::as_str).collect::<Vec<_>>());
    let actual_code = row
        .code
        .as_ref()
        .map(|code| code.headers.iter().map(String::as_str).collect::<Vec<_>>());
    if row.id != ID
        || row.status != expected_status
        || actual_staged.as_deref() != staged
        || actual_code.as_deref() != code
    {
        return Err(Error::self_test(CHECK, name, vec![format!("{row:?}")]));
    }
    let mut files = Vec::new();
    if !targets.is_empty() {
        files.push(scan(SHARED_PATH, SHARED, name)?);
    }
    hold(
        name,
        &compare(&inventory, &files, &compiled(targets, &files)).violations,
        &[],
    )
}

fn approved_side(root: &Path, name: &'static str, implemented: &[&str]) -> Result<(), Error> {
    let inventory = checked(root, &shared(implemented, true)?, name)?;
    let files = [scan(SHARED_PATH, SHARED, name)?];
    let targets = [implemented, &[MAC]].concat();
    hold(
        name,
        &compare(&inventory, &files, &compiled(&targets, &files)).violations,
        &[SHARED_ON_APPROVED],
    )
}

fn nodump_linux(
    originals: &BTreeMap<PathBuf, String>,
    live_compiled: &Compiled,
    inventory: &Inventory,
    name: &'static str,
) -> Result<(), Error> {
    let files: Vec<_> = originals
        .iter()
        .filter(|(path, _)| crate::os::in_module(path, "unix_nodump"))
        .map(|(path, source)| scan(&path.to_string_lossy(), source, name))
        .collect::<Result<_, _>>()?;
    let read: BTreeSet<_> = files.iter().map(|file| file.path.clone()).collect();
    let selections = live_compiled
        .iter()
        .map(|(target, paths)| (target.clone(), paths.intersection(&read).cloned().collect()))
        .collect();
    hold(
        name,
        &compare(inventory, &files, &selections).violations,
        &[],
    )
}

fn nodump_mac(
    inventory: &Inventory,
    source: &str,
    abi: &str,
    name: &'static str,
    expected: &[&str],
) -> Result<(), Error> {
    let files = [
        scan(NODUMP_PATH, source, name)?,
        scan(NODUMP_ABI_PATH, abi, name)?,
    ];
    hold(
        name,
        &compare(inventory, &files, &compiled(&[MAC], &files)).violations,
        expected,
    )
}

fn site_name(target: &str, why: &str) -> String {
    format!("{target}: `unix-nodump` {why} (ADR 0005, point 2)")
}

fn nodump_switches(
    live: &Path,
    root: &Path,
    originals: &BTreeMap<PathBuf, String>,
    live_compiled: &Compiled,
) -> Result<Vec<(&'static str, Vec<String>)>, Error> {
    let linux_pair = live_row(live, "11", "unix-nodump")?;
    let mac_pair = darwin_nodump(live)?;
    let linux = checked(root, &linux_pair, "Linux-only row 11")?;
    let mac = checked(root, &mac_pair, "macOS-only row 11")?;
    let ([linux_row], [mac_row]) = (linux.rows.as_slice(), mac.rows.as_slice()) else {
        return Err(Error::UnexpectedOutput("row 11 fixture identities"));
    };
    let (Some(linux_code), Some(mac_code)) = (&linux_row.code, &mac_row.code) else {
        return Err(Error::UnexpectedOutput("row 11 fixture code"));
    };
    if linux_row.columns != mac_row.columns
        || linux_code.headers != ["sys/resource.h", "sys/prctl.h"]
        || linux_code.headers != mac_code.headers
        || linux_row.approved_headers.is_some()
        || mac_row.approved_headers.is_some()
        || !LINUX
            .iter()
            .all(|target| linux_row.implemented_on(target) && !mac_row.implemented_on(target))
        || linux_row.implemented_on(MAC)
        || !mac_row.implemented_on(MAC)
    {
        return Err(Error::UnexpectedOutput("row 11 fixture transition"));
    }
    let mut reports = Vec::new();
    for (name, is_linux) in [
        ("row 11 Linux-only source and record", true),
        ("row 11 switches to macOS-only source and record", false),
        ("row 11 switches back to Linux-only source and record", true),
    ] {
        if is_linux {
            nodump_linux(originals, live_compiled, &linux, name)?;
        } else {
            nodump_mac(&mac, DARWIN_NODUMP, DARWIN_NODUMP_ABI, name, &[])?;
        }
        reports.push((name, Vec::new()));
    }
    reports.extend(nodump_faults(root, &mac_pair, &mac)?);
    Ok(reports)
}

fn nodump_faults(
    root: &Path,
    mac_pair: &Pair,
    mac: &Inventory,
) -> Result<Vec<(&'static str, Vec<String>)>, Error> {
    let mut reports = Vec::new();
    let name = "row 11 has a declaration from its approved Linux side";
    let declared = plant(
        DARWIN_NODUMP_ABI,
        "    pub(super) fn setrlimit(",
        "    pub(super) fn prctl(option: c_int, ...) -> c_int;\n    pub(super) fn setrlimit(",
        name,
    )?;
    let mut plant_pair = mac_pair.clone();
    plant_pair.copy = plant(
        &plant_pair.copy,
        r#""name": "setrlimit", "safe": false}]"#,
        r#""name": "setrlimit", "safe": false}, {"name": "prctl", "safe": false}]"#,
        name,
    )?;
    let with_declaration = checked(root, &plant_pair, name)?;
    let expected = site_name(
        MAC,
        "declares `prctl`, which the row does not allow here (point 7.1)",
    );
    nodump_mac(
        &with_declaration,
        DARWIN_NODUMP,
        &declared,
        name,
        &[&expected],
    )?;
    reports.push((name, vec![expected.clone()]));

    let name = "row 11 has stale Linux calls on macOS";
    let calls = "\nfn set_not_dumpable() -> c_int {\n    #[expect(unsafe_code, reason = \"unix-nodump\")]\n    let status = unsafe { abi::prctl(4, 0u64, 0u64, 0u64, 0u64) };\n    status\n}\nfn dumpable() -> c_int {\n    #[expect(unsafe_code, reason = \"unix-nodump\")]\n    let status = unsafe { abi::prctl(3, 0u64, 0u64, 0u64, 0u64) };\n    status\n}\n";
    plant_pair.copy = plant(
        &plant_pair.copy,
        r#""arguments": ["resource", "pointer"]}]"#,
        r#""arguments": ["resource", "pointer"]}, {"kind": "call", "operation": "abi::prctl", "arguments": ["4", "0u64", "0u64", "0u64", "0u64"]}, {"kind": "call", "operation": "abi::prctl", "arguments": ["3", "0u64", "0u64", "0u64", "0u64"]}]"#,
        name,
    )?;
    let with_calls = checked(root, &plant_pair, name)?;
    let stale = site_name(
        MAC,
        "holds 2 call blocks of `prctl`, which the row does not count here",
    );
    nodump_mac(
        &with_calls,
        &format!("{DARWIN_NODUMP}{calls}"),
        &declared,
        name,
        &[&expected, &stale],
    )?;
    reports.push((name, vec![expected, stale]));

    let name = "row 11 has the wrong macOS link origin";
    let source = plant(
        DARWIN_NODUMP_ABI,
        "unsafe extern",
        "#[link(name = \"foreign\")]\nunsafe extern",
        name,
    )?;
    let mut wrong_link = mac_pair.clone();
    wrong_link.copy = plant(
        &wrong_link.copy,
        "\"link\": null",
        "\"link\": \"name=foreign\"",
        name,
    )?;
    let linked = checked(root, &wrong_link, name)?;
    let expected = site_name(
        MAC,
        "has an extern block linked as Some(\"name=foreign\"), where the row gives `items(libSystem)`",
    );
    nodump_mac(&linked, DARWIN_NODUMP, &source, name, &[&expected])?;
    reports.push((name, vec![expected]));

    let name = "row 11 declaration compiled on an approved Linux target";
    let files = [scan(NODUMP_ABI_PATH, DARWIN_NODUMP_ABI, name)?];
    let expected = "aarch64-unknown-linux-gnu: `unix-nodump` holds [extern \"C\" block (link none): fn setrlimit] where sites.json records [] (ADR 0005, point 6.7)";
    let index = "aarch64-unknown-linux-gnu".to_owned();
    let approved_only = BTreeMap::from([(index, BTreeSet::from([PathBuf::from(NODUMP_ABI_PATH)]))]);
    hold(
        name,
        &compare(mac, &files, &approved_only).violations,
        &[expected],
    )?;
    reports.push((name, vec![expected.to_owned()]));
    Ok(reports)
}

/// Run the shared-site transitions and the row 11 switches for the CLI and tests.
pub(super) fn cases(
    live: &Path,
    root: &Path,
    originals: &BTreeMap<PathBuf, String>,
    live_compiled: &Compiled,
) -> Result<Vec<(&'static str, Vec<String>)>, Error> {
    let all = [LINUX, &[MAC]].concat();
    let mut reports = Vec::new();
    for (name, targets, headers) in [
        ("shared site starts wholly approved", &[][..], true),
        ("shared site implements Linux first", LINUX, true),
        ("shared site gains macOS with Linux", all.as_slice(), true),
        ("shared site falls back to macOS only", &[MAC], true),
        ("shared site returns to wholly approved", &[], true),
        ("shared site implements macOS first", &[MAC], true),
        ("shared site gains Linux with macOS", all.as_slice(), true),
        ("shared site falls back to Linux only", LINUX, true),
        ("shared site entirely reverts", &[], true),
        ("none starts wholly approved", &[], false),
        ("none implements macOS", &[MAC], false),
        ("none returns to wholly approved", &[], false),
    ] {
        transition(root, name, targets, headers)?;
        reports.push((name, Vec::new()));
    }
    for (name, targets) in [
        (
            "shared site lingering after loss of the last implementation",
            &[][..],
        ),
        (
            "shared site on the approved side of a partial implementation",
            LINUX,
        ),
    ] {
        approved_side(root, name, targets)?;
        reports.push((name, vec![SHARED_ON_APPROVED.to_owned()]));
    }
    reports.extend(nodump_switches(live, root, originals, live_compiled)?);
    Ok(reports)
}
