// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the operand proofs: each restriction proved on a conforming
//! source, and each planted departure the regression plan names failing
//! for the reason it gives.

use std::path::{Path, PathBuf};

use super::super::binding::Observed;
use super::super::contract::Contract;
use super::super::inventory::adr_rows;
use super::super::resolve::Modules;
use super::super::scan::{Place as FilePlace, Scan, scan};
use super::{Program, Unit, problems};
use crate::rust_source::tokens_with_strings;

pub(super) const LINUX: &str = "x86_64-unknown-linux-gnu";

pub(super) fn adr_contract(id: &str) -> Contract {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let adr = std::fs::read_to_string(root.join("docs/adr/0005-ironafs-os.md")).unwrap();
    let row = adr_rows(&adr).into_iter().find(|row| row.id == id).unwrap();
    Contract::read(&row.columns).unwrap()
}

/// The problems the proofs find for row `id` in `files` (path, source).
pub(super) fn prove(
    contract: &Contract,
    target: &str,
    id: &str,
    files: &[(&str, &str)],
) -> Vec<String> {
    let scans: Vec<(PathBuf, String, Scan)> = files
        .iter()
        .map(|(path, source)| {
            let tokens = tokens_with_strings(source).unwrap();
            (
                PathBuf::from(path),
                (*source).to_owned(),
                scan(&tokens, FilePlace::Other),
            )
        })
        .collect();
    let program = Program {
        module: scans
            .iter()
            .map(|(path, text, scanned)| Unit {
                path,
                text,
                tokens: &scanned.tokens,
                imports: &scanned.imports,
            })
            .collect(),
        target,
    };
    let modules = Modules::new(
        scans
            .iter()
            .map(|(path, _, scanned)| (path.as_path(), &scanned.imports)),
    );
    let sites: Vec<Observed<'_>> = scans
        .iter()
        .flat_map(|(path, _, scanned)| {
            scanned
                .sites
                .iter()
                .filter(|site| site.id.as_deref() == Some(id))
                .map(move |site| Observed {
                    file: path,
                    line: site.line,
                    at: site.at,
                    kind: &site.kind,
                    imports: &scanned.imports,
                })
        })
        .collect();
    problems(contract, target, &program, &sites, &modules)
}

/// The real source of a file of `ironafs-os`.
pub(super) fn crate_file(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ironafs-os");
    std::fs::read_to_string(root.join(path)).unwrap()
}

/// The files of module `module` an x86-64 glibc build compiles, as
/// (path, source), with `plants` (file, from, to) applied.
fn module_files(module: &str, plants: &[(&str, &str, &str)]) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ironafs-os");
    let mut paths = vec![format!("src/{module}.rs")];
    let mut stack = vec![root.join("src").join(module)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            let relative = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let skipped = ["tests", "stand_in", "aarch64", "musl"]
                .iter()
                .any(|word| relative.contains(word));
            if skipped {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                paths.push(relative);
            }
        }
    }
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let mut source = crate_file(&path);
            for (file, from, to) in plants {
                if *file == path {
                    assert!(source.contains(from), "the plant changed nothing: {from}");
                    source = source.replacen(from, to, 1);
                }
            }
            (path, source)
        })
        .collect()
}

/// The proofs' problems for row `id` in module `module`, planted.
fn row(id: &str, module: &str, plants: &[(&str, &str, &str)]) -> Vec<String> {
    let files = module_files(module, plants);
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, source)| (path.as_str(), source.as_str()))
        .collect();
    prove(&adr_contract(id), LINUX, id, &borrowed)
}

#[test]
fn every_implemented_linux_row_meets_its_restrictions_unplanted() {
    for (id, module) in [
        ("linux-clock", "linux_clock"),
        ("linux-random", "linux_random"),
        ("unix-nodump", "unix_nodump"),
        ("linux-dontdump", "linux_dontdump"),
        ("linux-peercred", "linux_peercred"),
        ("linux-fdpass", "linux_fdpass"),
        ("linux-mount", "linux_mount"),
        ("linux-udp6", "linux_udp6"),
        ("linux-statvfs", "linux_statvfs"),
        ("mem-wipe", "mem_wipe"),
    ] {
        assert_eq!(row(id, module, &[]), [] as [String; 0], "{id}");
    }
}

/// Each planted departure of the regression plan: its name, the row and
/// module, the plants, and a phrase the problems must include.
type Plant = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str, &'static str)],
    &'static str,
);

const PLANTS: &[Plant] = &[
    (
        "incorrect constant resolution: a same-named local in scope",
        "linux-udp6",
        "linux_udp6",
        &[(
            "src/linux_udp6.rs",
            "    let domain: c_int = AF_INET6;",
            "    let AF_INET6: c_int = 2;\n    let domain: c_int = AF_INET6;",
        )],
        "does not meet `arg(socket, 0, eq(AF_INET6))`",
    ),
    (
        "an excluded extra flag",
        "linux-udp6",
        "linux_udp6",
        &[(
            "src/linux_udp6.rs",
            "const KIND: c_int = SOCK_DGRAM | SOCK_CLOEXEC;",
            "const KIND: c_int = SOCK_DGRAM | SOCK_CLOEXEC | 2048;",
        )],
        "does not meet `arg(socket, 1, bits(SOCK_DGRAM, SOCK_CLOEXEC))`",
    ),
    (
        "a lost cast bound",
        "linux-udp6",
        "linux_udp6",
        &[(
            "src/linux_udp6.rs",
            "    let kind: c_int = KIND;",
            "    let kind: c_int = (KIND as u16) as c_int;",
        )],
        "a cast to `u16` that does not keep the value",
    ),
    (
        "a wrong field value",
        "linux-udp6",
        "linux_udp6",
        &[(
            "src/linux_udp6.rs",
            "        sin6_scope_id: 0,",
            "        sin6_scope_id: 1,",
        )],
        "field `sin6_scope_id`",
    ),
    (
        "a wrong guarded producer",
        "linux-udp6",
        "linux_udp6",
        &[(
            "src/linux_udp6.rs",
            "    Ok(adopt(descriptor))",
            "    let other: c_int = 3;\n    Ok(adopt(other))",
        )],
        "that `guarded_return(socket, at_least(0))` does not allow",
    ),
    (
        "a producer's refusal too weak",
        "linux-udp6",
        "linux_udp6",
        &[(
            "src/linux_udp6.rs",
            "    if descriptor < 0 {",
            "    if descriptor < -5 {",
        )],
        "the bound could not be established",
    ),
    (
        "an unknown range: the length refusal removed",
        "linux-random",
        "linux_random",
        &[(
            "src/linux_random.rs",
            "    if length < 0 || length > MAX_LENGTH {",
            "    if length < 0 {",
        )],
        "does not meet `arg(syscall, 2, at_most(256))`",
    ),
    (
        "outside the range: a wider refusal",
        "linux-random",
        "linux_random",
        &[(
            "src/linux_random.rs",
            "length > MAX_LENGTH {",
            "length > 4096 {",
        )],
        "does not meet `arg(syscall, 2, at_most(256))`",
    ),
    (
        "a negative length admitted",
        "linux-random",
        "linux_random",
        &[(
            "src/linux_random.rs",
            "if length < 0 || length",
            "if length < -1 || length",
        )],
        "does not meet `arg(syscall, 2, at_least(0))`",
    ),
    (
        "a same-width type that is not the declared one",
        "linux-random",
        "linux_random",
        &[(
            "src/linux_random.rs",
            "    let number: c_long = SYS_getrandom;",
            "    let number: i64 = SYS_getrandom;",
        )],
        "does not meet `operand_type(syscall, every, core::ffi::c_long)`",
    ),
    (
        "a block length other than 64 KiB",
        "linux-dontdump",
        "linux_dontdump",
        &[(
            "src/linux_dontdump.rs",
            "    if length != BLOCK {",
            "    if length != 4096 {",
        )],
        "does not meet `arg(madvise, 1, eq(65536))`",
    ),
    (
        "a role served twice: SO_PEERCRED in the type read",
        "linux-peercred",
        "linux_peercred",
        &[(
            "src/linux_peercred.rs",
            "    let option: c_int = SO_TYPE;",
            "    let option: c_int = SO_PEERCRED;",
        )],
        "serving role `stream_type`",
    ),
    (
        "a wrong pointee type",
        "linux-peercred",
        "linux_peercred",
        &[(
            "src/linux_peercred.rs",
            "    let mut kind: c_int = 0;",
            "    let mut kind: u64 = 0;",
        )],
        "does not meet `pointee(stream_type, 3, type(core::ffi::c_int))`",
    ),
    (
        "a wrong initial length",
        "linux-peercred",
        "linux_peercred",
        &[(
            "src/linux_peercred.rs",
            "const INT_LENGTH: socklen_t = 4;",
            "const INT_LENGTH: socklen_t = 8;",
        )],
        "does not meet `pointee(stream_type, 4, eq(size_of(core::ffi::c_int)))`",
    ),
    (
        "a role's opcode swapped",
        "unix-nodump",
        "unix_nodump",
        &[(
            "src/unix_nodump.rs",
            "    let option: c_int = PR_SET_DUMPABLE;",
            "    let option: c_int = PR_GET_DUMPABLE;",
        )],
        "serving role `set_dumpable`",
    ),
    (
        "a nonzero limit field",
        "unix-nodump",
        "unix_nodump",
        &[(
            "src/unix_nodump.rs",
            "        rlim_cur: 0,",
            "        rlim_cur: 1,",
        )],
        "field `rlim_cur`",
    ),
    (
        "another filesystem type",
        "linux-mount",
        "linux_mount",
        &[(
            "src/linux_mount.rs",
            "c\"fuse\".as_ptr()",
            "c\"fuseblk\".as_ptr()",
        )],
        "not c\"fuse\"",
    ),
    (
        "a clock id outside the pair",
        "linux-clock",
        "linux_clock",
        &[(
            "src/linux_clock.rs",
            "        OsClock::Awake => CLOCK_MONOTONIC,",
            "        OsClock::Awake => 0,",
        )],
        "outside the alternatives",
    ),
    (
        "a restricted safe call with another ordering",
        "mem-wipe",
        "mem_wipe",
        &[(
            "src/mem_wipe.rs",
            "compiler_fence(Ordering::SeqCst);",
            "compiler_fence(Ordering::Relaxed);",
        )],
        "does not meet `arg(core::sync::atomic::compiler_fence, 0, eq(core::sync::atomic::Ordering::SeqCst))`",
    ),
    (
        "a volatile write of one",
        "mem-wipe",
        "mem_wipe",
        &[(
            "src/mem_wipe.rs",
            "write_volatile(byte, 0)",
            "write_volatile(byte, 1)",
        )],
        "does not meet `arg(core::ptr::write_volatile, 1, eq(0))`",
    ),
];

#[test]
fn each_planted_departure_fails_for_its_reason() {
    for (name, id, module, plants, expected) in PLANTS {
        let found = row(id, module, plants);
        assert!(
            found.iter().any(|problem| problem.contains(expected)),
            "{name}: {found:?}"
        );
    }
}
