// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the two-way comparison of a row's code with its clauses: a
//! conforming source, and missing, extra, miscounted, wrong-target and
//! wrong-identity operations, each recorded nowhere but in the source.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::super::contract::Contract;
use super::super::inventory::adr_row_cells;
use super::super::resolve::{Class, Modules};
use super::super::scan::{Place, Scan, scan};
use super::{Compiled, Observed, problems};
use crate::rust_source::tokens_with_strings;

const LINUX: &str = "x86_64-unknown-linux-gnu";
const MACOS: &str = "aarch64-apple-darwin";
const WINDOWS: &str = "x86_64-pc-windows-msvc";

fn adr_contract(id: &str) -> Contract {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Contract::read(&adr_row_cells(&root, id).unwrap().unwrap()).unwrap()
}

fn read(source: &str) -> Scan {
    scan(&tokens_with_strings(source).unwrap(), Place::Other)
}

/// The problems found for row `id`'s sites in `source`, held in `file`.
fn check(contract: &Contract, target: &str, file: &str, source: &str, id: &str) -> Vec<String> {
    let file = PathBuf::from(file);
    let scanned = read(source);
    let sites: Vec<Observed<'_>> = scanned
        .sites
        .iter()
        .filter(|site| site.id.as_deref() == Some(id))
        .map(|site| Observed { file: &file, site })
        .collect();
    assert!(!sites.is_empty() || source.is_empty(), "no sites of {id}");
    let modules = Modules::new(
        target,
        [(file.as_path(), &scanned.facts, Class::Row)],
        BTreeSet::new(),
    );
    problems(contract, target, &sites, &modules)
}

const UDP6: &str = "use std::os::fd::{FromRawFd, OwnedFd};\n\
     #[expect(unsafe_code, reason = \"linux-udp6\")]\n\
     unsafe extern \"C\" {\n\
         fn socket(domain: c_int, kind: c_int, protocol: c_int) -> c_int;\n\
         fn setsockopt(fd: c_int, level: c_int, name: c_int, value: *const c_void, length: u32) -> c_int;\n\
         fn bind(fd: c_int, address: *const sockaddr, length: u32) -> c_int;\n\
     }\n\
     fn open() {\n\
         #[expect(unsafe_code, reason = \"linux-udp6\")]\n\
         let descriptor = unsafe { socket(domain, kind, protocol) };\n\
         #[expect(unsafe_code, reason = \"linux-udp6\")]\n\
         let owned = unsafe { OwnedFd::from_raw_fd(descriptor) };\n\
         #[expect(unsafe_code, reason = \"linux-udp6\")]\n\
         let status = unsafe { setsockopt(descriptor, level, option, value, length) };\n\
         #[expect(unsafe_code, reason = \"linux-udp6\")]\n\
         let bound = unsafe { bind(descriptor, address, length) };\n\
     }\n";

fn udp6(source: &str) -> Vec<String> {
    check(
        &adr_contract("linux-udp6"),
        LINUX,
        "src/linux_udp6.rs",
        source,
        "linux-udp6",
    )
}

#[track_caller]
fn planted(source: &str, from: &str, to: &str) -> String {
    let changed = source.replacen(from, to, 1);
    assert_ne!(changed, source, "the plant changed nothing: {from}");
    changed
}

#[test]
fn a_conforming_row_passes() {
    assert_eq!(udp6(UDP6), [] as [String; 0]);
}

/// Each count and identity departure planted in `UDP6`: its name, the
/// source and a phrase the problems found must include.
fn departures() -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "a required call missing",
            planted(
                UDP6,
                "#[expect(unsafe_code, reason = \"linux-udp6\")]\n\
                 let bound = unsafe { bind(descriptor, address, length) };\n",
                "",
            ),
            "holds 0 call blocks of `bind` where the row requires 1",
        ),
        (
            "a required declaration missing",
            planted(
                UDP6,
                "fn bind(fd: c_int, address: *const sockaddr, length: u32) -> c_int;\n",
                "",
            ),
            "does not declare `bind`, which the row requires here",
        ),
        (
            "an extra declaration and its call",
            planted(
                &planted(
                    UDP6,
                    "fn bind(",
                    "fn connect(fd: c_int) -> c_int;\nfn bind(",
                ),
                "let bound =",
                "#[expect(unsafe_code, reason = \"linux-udp6\")]\nlet joined = unsafe { connect(descriptor) };\nlet bound =",
            ),
            "declares `connect`, which the row does not allow here (point 7.1)",
        ),
        (
            "a call counted twice",
            planted(
                UDP6,
                "let bound =",
                "#[expect(unsafe_code, reason = \"linux-udp6\")]\n\
                 let again = unsafe { setsockopt(descriptor, level, option, value, length) };\n\
                 let bound =",
            ),
            "holds 2 call blocks of `setsockopt` where the row requires 1",
        ),
        (
            "an adoption counted twice",
            planted(
                UDP6,
                "let status =",
                "#[expect(unsafe_code, reason = \"linux-udp6\")]\n\
                 let twice = unsafe { OwnedFd::from_raw_fd(descriptor) };\n\
                 let status =",
            ),
            "holds 2 adoption blocks of `std::os::fd::OwnedFd::from_raw_fd` where the row \
             requires 1",
        ),
        (
            "an adoption into another owning type with the same method",
            planted(
                &planted(
                    UDP6,
                    "{FromRawFd, OwnedFd}",
                    "{FromRawFd, OwnedFd};\nuse std::fs::File",
                ),
                "OwnedFd::from_raw_fd(descriptor)",
                "File::from_raw_fd(descriptor)",
            ),
            "holds a block of `File::from_raw_fd`, `std::fs::File::from_raw_fd`, which is not on \
             the external-item list",
        ),
        (
            "an adoption through a name no import binds",
            planted(UDP6, "use std::os::fd::{FromRawFd, OwnedFd};\n", ""),
            "holds a block of `OwnedFd::from_raw_fd`, whose path does not resolve",
        ),
        (
            "an adoption in a file with a glob import",
            planted(
                UDP6,
                "use std::os::fd::{FromRawFd, OwnedFd};\n",
                "use std::os::fd::*;\n",
            ),
            "holds a block of `OwnedFd::from_raw_fd`, whose path does not resolve",
        ),
    ]
}

/// Each declaration, link and impl departure planted in `UDP6`, as
/// `departures`.
fn form_departures() -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "a declaration in another calling convention",
            planted(UDP6, "unsafe extern \"C\"", "unsafe extern \"system\""),
            "declares `socket` in an extern \"system\" block, where the row gives `C`",
        ),
        (
            "a declaration made safe",
            planted(UDP6, "fn socket(", "safe fn socket("),
            "declares `socket` safe, where the row declares it unsafe",
        ),
        (
            "a link the row does not give",
            planted(
                UDP6,
                "unsafe extern \"C\"",
                "#[link(name = \"c\")]\nunsafe extern \"C\"",
            ),
            "has an extern block linked as Some(\"name=c\"), where the row gives \
             `items(c_library)`",
        ),
        (
            "an unsafe impl the row does not count",
            format!(
                "{UDP6}#[expect(unsafe_code, reason = \"linux-udp6\")]\nunsafe impl Send for Socket {{}}\nstruct Socket;\n"
            ),
            "holds an unsafe impl of `Send` for `Socket`, which no term of the row allows here",
        ),
    ]
}

#[test]
fn each_departure_from_the_row_s_clauses_is_named() {
    for (name, source, expected) in departures().into_iter().chain(form_departures()) {
        let found = udp6(&source);
        assert!(
            found.iter().any(|problem| problem.contains(expected)),
            "{name}: {found:?}"
        );
    }
}

const NODUMP: &str = "#[expect(unsafe_code, reason = \"unix-nodump\")]\n\
     unsafe extern \"C\" {\n\
         fn setrlimit(resource: c_int, limit: *const rlimit) -> c_int;\n\
         fn prctl(option: c_int, ...) -> c_int;\n\
     }\n\
     fn f() {\n\
         #[expect(unsafe_code, reason = \"unix-nodump\")]\n\
         let a = unsafe { setrlimit(resource, pointer) };\n\
         #[expect(unsafe_code, reason = \"unix-nodump\")]\n\
         let b = unsafe { prctl(option, NOT_DUMPABLE, UNUSED, UNUSED, UNUSED) };\n\
         #[expect(unsafe_code, reason = \"unix-nodump\")]\n\
         let c = unsafe { prctl(option, UNUSED, UNUSED, UNUSED, UNUSED) };\n\
     }\n";

#[test]
fn arity_counts_a_trailing_dropped_literal() {
    let source = planted(
        NODUMP,
        "prctl(option, NOT_DUMPABLE, UNUSED, UNUSED, UNUSED)",
        "prctl(option, NOT_DUMPABLE, UNUSED, UNUSED, UNUSED, b\"x\")",
    );
    assert_eq!(
        check(
            &adr_contract("unix-nodump"),
            LINUX,
            "src/unix_nodump.rs",
            &source,
            "unix-nodump",
        ),
        ["calls `prctl` with 6 arguments where the row requires 5"]
    );
}

#[test]
fn an_item_and_its_calls_belong_only_to_the_targets_the_row_gives_them() {
    let contract = adr_contract("unix-nodump");
    let check = |target, source: &str| {
        check(
            &contract,
            target,
            "src/unix_nodump.rs",
            source,
            "unix-nodump",
        )
    };
    assert_eq!(check(LINUX, NODUMP), [] as [String; 0]);
    let found = check(MACOS, NODUMP);
    assert!(
        found
            .iter()
            .any(|problem| problem
                == "declares `prctl`, which the row does not allow here (point 7.1)"),
        "{found:?}"
    );
    assert!(
        found.iter().any(|problem| problem
            == "holds 2 call blocks of `prctl`, which the row does not count here"),
        "{found:?}"
    );
    // The two prctl roles are counted together, two calls in all.
    let one = planted(
        NODUMP,
        "#[expect(unsafe_code, reason = \"unix-nodump\")]\n\
         let c = unsafe { prctl(option, UNUSED, UNUSED, UNUSED, UNUSED) };\n",
        "",
    );
    let found = check(LINUX, &one);
    assert_eq!(
        found,
        ["holds 1 call block of `prctl` where the row requires 2"]
    );
    // Both roles take five operands, so every prctl call does.
    let short = planted(
        NODUMP,
        "prctl(option, UNUSED, UNUSED, UNUSED, UNUSED)",
        "prctl(option, UNUSED)",
    );
    assert_eq!(
        check(LINUX, &short),
        ["calls `prctl` with 2 arguments where the row requires 5"]
    );
}

#[test]
fn arity_on_a_declaration_fixes_each_of_its_calls() {
    let source = "#[expect(unsafe_code, reason = \"linux-random\")]\n\
         unsafe extern \"C\" { fn syscall(number: c_long, ...) -> c_long; }\n\
         fn f() {\n\
         #[expect(unsafe_code, reason = \"linux-random\")]\n\
         let n = unsafe { syscall(number, address, length, flags, unused3, unused4, unused5) };\n\
         }\n";
    let contract = adr_contract("linux-random");
    let random = |source: &str| {
        check(
            &contract,
            LINUX,
            "src/linux_random.rs",
            source,
            "linux-random",
        )
    };
    assert_eq!(random(source), [] as [String; 0]);
    let short = planted(source, ", unused3, unused4, unused5", "");
    assert_eq!(
        random(&short),
        ["calls `syscall` with 4 arguments where the row requires 7"]
    );
}

#[test]
fn the_volatile_write_is_core_s_by_its_resolved_path() {
    let source = "fn zero(byte: *mut u8) {\n\
         #[expect(unsafe_code, reason = \"mem-wipe\")]\n\
         unsafe { core::ptr::write_volatile(byte, 0) }\n}\n";
    let contract = adr_contract("mem-wipe");
    for target in [LINUX, MACOS, WINDOWS] {
        let wipe = |source: &str| check(&contract, target, "src/mem_wipe.rs", source, "mem-wipe");
        assert_eq!(wipe(source), [] as [String; 0]);
        let imported = format!("use core::ptr;\n{}", source.replace("core::ptr::", "ptr::"));
        assert_eq!(wipe(&imported), [] as [String; 0]);
        let shadow = source.replace("core::ptr::write_volatile", "shadow::write_volatile");
        let found = wipe(&shadow);
        assert_eq!(
            found,
            [
                "holds a block of `shadow::write_volatile`, whose path does not resolve: \
                 `shadow::write_volatile` is bound by nothing in the file",
                "holds 0 write blocks of `core::ptr::write_volatile` where the row requires 1",
            ]
        );
        let twice = format!(
            "{source}fn again(byte: *mut u8) {{\n#[expect(unsafe_code, reason = \"mem-wipe\")]\n\
             unsafe {{ core::ptr::write_volatile(byte, 0) }}\n}}\n"
        );
        assert_eq!(
            wipe(&twice),
            ["holds 2 write blocks of `core::ptr::write_volatile` where the row requires 1"]
        );
        let declared = format!(
            "#[expect(unsafe_code, reason = \"mem-wipe\")]\nunsafe extern \"C\" {{ fn memset(); }}\n{source}"
        );
        assert!(
            wipe(&declared)
                .iter()
                .any(|problem| problem.contains("declares `memset`, which the row does not allow")),
        );
    }
}

/// A row written for the test: a Windows DLL import with two unsafe impls
/// and a read.
fn windows_contract() -> Contract {
    Contract::read(&[
        "`targets(windows)`".to_owned(),
        "`decl(Query)`, `proof(reads)`".to_owned(),
        "`items(raw_dylib(\"Dnsapi.dll\"))`".to_owned(),
        "`items(system, unsafe)`".to_owned(),
        "`call(Query, 1)`, `read(core::ptr::read_unaligned, result, u8, reviewed(reads), 1)`, \
         `impl(core::marker::Send, crate::windows_dns::QueryBlock, 1)`, \
         `impl(core::marker::Sync, crate::windows_dns::QueryBlock, 1)`"
            .to_owned(),
    ])
    .unwrap()
}

const WINDOWS_DNS: &str = "use core::ptr;\n\
     #[expect(unsafe_code, reason = \"windows-dns\")]\n\
     #[link(name = \"Dnsapi.dll\", kind = \"raw-dylib\")]\n\
     unsafe extern \"system\" { fn Query(request: *const c_void) -> u32; }\n\
     struct QueryBlock;\n\
     #[expect(unsafe_code, reason = \"windows-dns\")]\n\
     unsafe impl Send for QueryBlock {}\n\
     #[expect(unsafe_code, reason = \"windows-dns\")]\n\
     unsafe impl Sync for QueryBlock {}\n\
     fn f() {\n\
         #[expect(unsafe_code, reason = \"windows-dns\")]\n\
         let status = unsafe { Query(request) };\n\
         #[expect(unsafe_code, reason = \"windows-dns\")]\n\
         let byte = unsafe { ptr::read_unaligned(at) };\n\
     }\n";

/// Each impl, read and link departure planted in `WINDOWS_DNS`: its name,
/// the source and a phrase the problems must include.
fn identity_departures() -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "an impl for another type",
            planted(
                WINDOWS_DNS,
                "unsafe impl Sync for QueryBlock",
                "unsafe impl Sync for Other",
            ),
            "holds an unsafe impl of `Sync` for `Other`",
        ),
        (
            "an impl of another trait",
            planted(
                WINDOWS_DNS,
                "unsafe impl Sync for QueryBlock",
                "unsafe impl Unpin for QueryBlock",
            ),
            "holds 0 unsafe impls of `core::marker::Sync for crate::windows_dns::QueryBlock` \
             where the row requires 1",
        ),
        (
            "an impl removed",
            planted(
                WINDOWS_DNS,
                "#[expect(unsafe_code, reason = \"windows-dns\")]\nunsafe impl Sync for QueryBlock {}\n",
                "",
            ),
            "holds 0 unsafe impls of `core::marker::Sync for crate::windows_dns::QueryBlock`",
        ),
        (
            "a read of another primitive",
            planted(WINDOWS_DNS, "ptr::read_unaligned(at)", "ptr::read(at)"),
            "holds 0 read blocks of `core::ptr::read_unaligned` where the row requires 1",
        ),
        (
            "another library",
            planted(WINDOWS_DNS, "name = \"Dnsapi.dll\"", "name = \"Other.dll\""),
            "where the row gives `items(raw_dylib(\"Dnsapi.dll\"))`",
        ),
        (
            "another link kind",
            planted(WINDOWS_DNS, "kind = \"raw-dylib\"", "kind = \"dylib\""),
            "where the row gives `items(raw_dylib(\"Dnsapi.dll\"))`",
        ),
        (
            "the required link missing",
            planted(
                WINDOWS_DNS,
                "#[link(name = \"Dnsapi.dll\", kind = \"raw-dylib\")]\n",
                "",
            ),
            "has an extern block linked as None, where the row gives \
             `items(raw_dylib(\"Dnsapi.dll\"))`",
        ),
        (
            "an impl of a prelude trait an import binds again",
            planted(
                WINDOWS_DNS,
                "use core::ptr;\n",
                "use core::ptr;\nuse crate::other::Send;\n",
            ),
            "holds an unsafe impl of `Send` for `QueryBlock`, whose trait `Send` does not resolve",
        ),
        (
            "a second read",
            planted(
                WINDOWS_DNS,
                "let byte = unsafe { ptr::read_unaligned(at) };\n",
                "let byte = unsafe { ptr::read_unaligned(at) };\n\
                 #[expect(unsafe_code, reason = \"windows-dns\")]\n\
                 let other = unsafe { ptr::read_unaligned(next) };\n",
            ),
            "holds 2 read blocks of `core::ptr::read_unaligned` where the row requires 1",
        ),
        (
            "a second impl of one identity",
            planted(
                WINDOWS_DNS,
                "unsafe impl Sync for QueryBlock {}\n",
                "unsafe impl Sync for QueryBlock {}\n\
                 #[expect(unsafe_code, reason = \"windows-dns\")]\n\
                 unsafe impl Sync for QueryBlock {}\n",
            ),
            "holds 2 unsafe impls of `core::marker::Sync for crate::windows_dns::QueryBlock` \
             where the row requires 1",
        ),
    ]
}

#[test]
fn unsafe_impls_reads_and_links_are_bound_by_their_identity() {
    let contract = windows_contract();
    let dns = |source: &str| {
        check(
            &contract,
            WINDOWS,
            "src/windows_dns.rs",
            source,
            "windows-dns",
        )
    };
    assert_eq!(dns(WINDOWS_DNS), [] as [String; 0]);
    let cases = identity_departures();
    for (name, source, expected) in cases {
        let found = dns(&source);
        assert!(
            found.iter().any(|problem| problem.contains(expected)),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn module_paths_follow_the_crate_s_file_layout() {
    use super::module_path;
    assert_eq!(module_path(Path::new("src/lib.rs")).as_deref(), Some(""));
    assert_eq!(
        module_path(Path::new("src/linux_udp6/abi.rs")).as_deref(),
        Some("linux_udp6::abi")
    );
    assert_eq!(module_path(Path::new("src/../x.rs")), None);
}

fn recorded_code(id: &str) -> super::Code {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("crates/ironafs-os/sites.json")).unwrap();
    super::super::inventory::parse(&text)
        .unwrap()
        .rows
        .into_iter()
        .find(|row| row.id == id)
        .and_then(|row| row.code)
        .unwrap()
}

#[test]
fn named_constants_and_types_need_the_record_s_abi_facts() {
    use super::fact_problems;
    let udp6 = adr_contract("linux-udp6");
    let code = recorded_code("linux-udp6");
    assert_eq!(
        fact_problems(&udp6, LINUX, &code, &Modules::default()),
        [] as [String; 0]
    );
    let mut dropped = code.clone();
    dropped.constants.retain(|name| name != "IPV6_V6ONLY");
    dropped.structs.retain(|name| name != "sockaddr_in6");
    assert_eq!(
        fact_problems(&udp6, LINUX, &dropped, &Modules::default()),
        [
            "names the C constant `IPV6_V6ONLY` in `arg(setsockopt, 2, eq(IPV6_V6ONLY))`, which \
             no ABI assertion of the row proves here (point 5)",
            "names the C type `sockaddr_in6` in `pointee(bind, 1, type(sockaddr_in6))`, which no \
             ABI assertion of the row proves here (point 5)",
            "names the C type `sockaddr_in6` in `arg(bind, 2, eq(size_of(sockaddr_in6)))`, which \
             no ABI assertion of the row proves here (point 5)",
        ]
    );
    let fdpass = adr_contract("linux-fdpass");
    let mut code = recorded_code("linux-fdpass");
    assert_eq!(
        fact_problems(&fdpass, LINUX, &code, &Modules::default()),
        [] as [String; 0]
    );
    code.qualified.clear();
    code.constants.retain(|name| name != "MSG_CTRUNC");
    let found = fact_problems(&fdpass, LINUX, &code, &Modules::default());
    assert!(
        found.iter().any(|problem| problem.starts_with(
            "names `SCM_PIDFD` in `qualified_abi_name(SCM_PIDFD, sheet14)`, which the record \
             does not qualify"
        )),
        "{found:?}"
    );
    assert!(
        found.iter().any(|problem| problem.starts_with(
            "names the C constant `MSG_CTRUNC` in `abi_names(SOL_SOCKET, SCM_RIGHTS, MSG_CTRUNC)`"
        )),
        "{found:?}"
    );
}

const WIPE: &str = "use core::sync::atomic::{Ordering, compiler_fence};\n\
     pub fn wipe(buffer: &mut [u8]) {\n\
         for byte in buffer.iter_mut() { zero(byte); }\n\
         compiler_fence(Ordering::SeqCst);\n\
     }\n";

#[test]
fn a_safe_call_is_called_and_never_escapes() {
    use super::safe_call_problems;
    let contract = adr_contract("mem-wipe");
    let check = |source: &str| {
        let scanned = read(source);
        let file = Path::new("src/mem_wipe.rs");
        let modules = Modules::new(LINUX, [(file, &scanned.facts, Class::Row)], BTreeSet::new());
        safe_call_problems(
            &contract,
            MACOS,
            &[Compiled {
                path: file,
                scan: &scanned,
                row: true,
            }],
            &modules,
            &[],
        )
    };
    assert_eq!(check(WIPE), [] as [String; 0]);
    assert_eq!(
        check(&planted(WIPE, "compiler_fence(Ordering::SeqCst);", "")),
        ["never calls `core::sync::atomic::compiler_fence`, which \
             `safe_call(core::sync::atomic::compiler_fence)` requires here"]
    );
    let escaped = planted(
        WIPE,
        "compiler_fence(Ordering::SeqCst);",
        "let fence = compiler_fence;\nfence(Ordering::SeqCst);",
    );
    assert_eq!(
        check(&escaped),
        [
            "names `core::sync::atomic::compiler_fence` without calling it directly, at \
             src/mem_wipe.rs:4, so `safe_call(core::sync::atomic::compiler_fence)` cannot hold \
             for that use",
            "never calls `core::sync::atomic::compiler_fence`, which \
             `safe_call(core::sync::atomic::compiler_fence)` requires here",
        ]
    );
    // A same-named function of another path is not the fence.
    let shadow = planted(
        WIPE,
        "use core::sync::atomic::{Ordering, compiler_fence};",
        "use core::sync::atomic::Ordering;\nuse crate::fences::compiler_fence;",
    );
    // A same-named function of another path is not the fence, and a path
    // that does not resolve fails.
    assert_eq!(
        check(&shadow),
        [
            "names `compiler_fence` at src/mem_wipe.rs:5, whose path does not resolve \
             (`compiler_fence` names a module this target does not compile), so \
             `safe_call(core::sync::atomic::compiler_fence)` cannot hold for that use",
            "never calls `core::sync::atomic::compiler_fence`, which \
             `safe_call(core::sync::atomic::compiler_fence)` requires here",
        ]
    );
}

#[test]
fn a_safe_call_s_name_in_a_shared_file_fails() {
    use super::safe_call_problems;
    let contract = adr_contract("mem-wipe");
    let wipe = read(WIPE);
    let shared = read("fn f() {\n    let fence = 1;\n    r#compiler_fence();\n}\n");
    let wipe_file = Path::new("src/mem_wipe.rs");
    let shared_file = Path::new("src/random.rs");
    let modules = Modules::new(
        LINUX,
        [
            (wipe_file, &wipe.facts, Class::Row),
            (shared_file, &shared.facts, Class::Shared),
        ],
        BTreeSet::new(),
    );
    let found = safe_call_problems(
        &contract,
        MACOS,
        &[
            Compiled {
                path: wipe_file,
                scan: &wipe,
                row: true,
            },
            Compiled {
                path: shared_file,
                scan: &shared,
                row: false,
            },
        ],
        &modules,
        &[],
    );
    assert_eq!(
        found,
        [
            "names `compiler_fence` at src/random.rs:3, a shared file, whose uses this check \
          cannot resolve, so `safe_call(core::sync::atomic::compiler_fence)` cannot hold there"
        ]
    );
}

#[test]
fn a_declared_safe_item_is_not_called_by_its_own_declaration() {
    use super::safe_call_problems;
    let contract = adr_contract("darwin-clock");
    let check = |source: &str| {
        let file = Path::new("src/darwin_clock.rs");
        let scanned = read(source);
        let sites: Vec<Observed<'_>> = scanned
            .sites
            .iter()
            .map(|site| Observed { file, site })
            .collect();
        let modules = Modules::new(LINUX, [(file, &scanned.facts, Class::Row)], BTreeSet::new());
        safe_call_problems(
            &contract,
            MACOS,
            &[Compiled {
                path: file,
                scan: &scanned,
                row: true,
            }],
            &modules,
            &sites,
        )
    };
    let declared = "#[expect(unsafe_code, reason = \"darwin-clock\")]\n\
         unsafe extern \"C\" { safe fn clock_gettime_nsec_np(id: c_uint) -> u64; }\n";
    assert_eq!(
        check(declared),
        [
            "never calls `clock_gettime_nsec_np`, which `safe_call(clock_gettime_nsec_np)` \
          requires here"
        ]
    );
    let called =
        format!("{declared}fn now() -> u64 {{ clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }}\n");
    assert_eq!(check(&called), [] as [String; 0]);
    // A same-named function of another module is no call of the item;
    // its path does not resolve, so it fails too.
    let elsewhere =
        format!("{declared}fn now() -> u64 {{ other::clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }}\n");
    assert_eq!(
        check(&elsewhere),
        [
            "names `other::clock_gettime_nsec_np` at src/darwin_clock.rs:3, whose path does not \
             resolve (`other::clock_gettime_nsec_np` is bound by nothing in the file), so \
             `safe_call(clock_gettime_nsec_np)` cannot hold for that use",
            "never calls `clock_gettime_nsec_np`, which `safe_call(clock_gettime_nsec_np)` \
          requires here"
        ]
    );
}

#[test]
fn a_callback_fails_until_the_reader_can_find_one() {
    let contract = Contract::read(&[
        "`targets(windows)`".to_owned(),
        "`decl(Query)`, `callback(crate::windows_dns::complete, system)`".to_owned(),
        "`items(raw_dylib(\"Dnsapi.dll\"))`".to_owned(),
        "`items(system, unsafe)`".to_owned(),
        "`call(Query, 1)`".to_owned(),
    ])
    .unwrap();
    assert_eq!(
        super::callback_problems(&contract, WINDOWS),
        [
            "names `callback(crate::windows_dns::complete, system)`, which this check cannot \
             establish: the site reader refuses foreign-callable function definitions"
        ]
    );
}

#[test]
fn unchecked_lists_each_clause_not_yet_established_with_its_reason() {
    use super::{EVIDENCE, OPERAND, SOURCE_RULE, unchecked};
    let gaps = unchecked("linux-udp6", &adr_contract("linux-udp6"), LINUX);
    for expected in [
        ("proof(udp6_bound_and_owned)", EVIDENCE),
        (
            "role(udp_socket) in adopt(std::os::fd::OwnedFd::from_raw_fd, udp_socket, \
             std::os::fd::OwnedFd, guarded_return(socket, at_least(0)), 1)",
            OPERAND,
        ),
        (
            "guarded_return(socket, at_least(0)) in adopt(std::os::fd::OwnedFd::from_raw_fd, \
             udp_socket, std::os::fd::OwnedFd, guarded_return(socket, at_least(0)), 1)",
            OPERAND,
        ),
    ] {
        assert!(
            gaps.contains(&(expected.0.to_owned(), expected.1)),
            "{expected:?}: {gaps:?}"
        );
    }
    assert_eq!(gaps.len(), 3, "{gaps:?}");
    let fdpass = unchecked("linux-fdpass", &adr_contract("linux-fdpass"), LINUX);
    assert!(fdpass.iter().any(|(clause, reason)| {
        clause.starts_with("reviewed(fdpass_message_and_adoption) in adopt(") && *reason == EVIDENCE
    }));
    let peercred = unchecked("linux-peercred", &adr_contract("linux-peercred"), LINUX);
    for clause in [
        "pointee(peer_credentials, 3, type(ucred))",
        "pointee(peer_credentials, 4, eq(size_of(ucred)))",
        "pointee(stream_type, 3, type(core::ffi::c_int))",
        "pointee(stream_type, 4, eq(size_of(core::ffi::c_int)))",
    ] {
        assert!(
            peercred.contains(&(clause.to_owned(), OPERAND)),
            "{peercred:?}"
        );
    }
    let clock = unchecked("linux-clock", &adr_contract("linux-clock"), LINUX);
    assert_eq!(
        clock,
        [("source_proof(clock_private_site)".to_owned(), SOURCE_RULE),]
    );
    // Other origins are refused, never listed.
    let caller = unchecked(
        "windows-pipe-caller",
        &adr_contract("windows-pipe-caller"),
        WINDOWS,
    );
    assert!(
        !caller
            .iter()
            .any(|(clause, _)| clause.starts_with("successful_out")),
        "{caller:?}"
    );
    let server = unchecked(
        "windows-pipe-server",
        &adr_contract("windows-pipe-server"),
        WINDOWS,
    );
    assert!(server.contains(&(
        "consumer_scope(server_check_in_token_senders)".to_owned(),
        EVIDENCE
    )));
}

/// A Windows row written for the test with every origin form, as `rows`
/// with an implemented target would carry them.
fn origins_contract() -> Contract {
    Contract::read(&[
        "`targets(windows)`".to_owned(),
        "`decl(Open)`, `decl(Query)`, `callback(crate::m::done, system)`, `proof(reads)`".to_owned(),
        "`items(raw_dylib(\"K.dll\"))`".to_owned(),
        "`items(system, unsafe)`".to_owned(),
        "`call(Open, 1)`, `call(Query, 1)`, \
         `read(core::ptr::read_unaligned, value, u8, guarded_return(Query, non_null()), 1)`, \
         `read(core::ptr::read_unaligned, checked, u8, reviewed(reads), 1)`, \
         `adopt(std::os::windows::io::OwnedHandle::from_raw_handle, token, std::os::windows::io::OwnedHandle, successful_out(Open, 2), 1)`, \
         `adopt(std::os::windows::io::OwnedHandle::from_raw_handle, linked, std::os::windows::io::OwnedHandle, from_read(value), 1)`, \
         `adopt(std::sync::Arc::from_raw, context, Arc<crate::m::Block>, all_origins(callback_param(crate::m::done, 0), from_return(std::sync::Arc::into_raw)), 1)`"
            .to_owned(),
    ])
    .unwrap()
}

#[test]
fn origins_this_check_cannot_establish_fail_on_an_implemented_row() {
    let found = super::origin_problems(&origins_contract(), WINDOWS);
    for expected in [
        "names the origin `guarded_return(Query, non_null())` of the read `read(core::ptr::read_unaligned, value,",
        "names the origin `successful_out(Open, 2)` of the adoption",
        "names the origin `from_read(value)` of the adoption",
        "names the origin `callback_param(crate::m::done, 0)` of the adoption",
        "names the origin `from_return(std::sync::Arc::into_raw)` of the adoption",
    ] {
        assert!(
            found.iter().any(|problem| problem.starts_with(expected)),
            "{expected}: {found:#?}"
        );
    }
    // `reviewed` is evidence, listed as a gap, not refused here.
    assert!(
        !found
            .iter()
            .any(|problem| problem.contains("reviewed(reads)")),
        "{found:#?}"
    );
    assert_eq!(found.len(), 5, "{found:#?}");
}

#[test]
fn a_declaration_the_row_makes_safe_must_be_declared_safe() {
    let contract = adr_contract("darwin-clock");
    let source = "#[expect(unsafe_code, reason = \"darwin-clock\")]\n\
         unsafe extern \"C\" { safe fn clock_gettime_nsec_np(id: c_uint) -> u64; }\n";
    let clock = |source: &str| {
        check(
            &contract,
            MACOS,
            "src/darwin_clock.rs",
            source,
            "darwin-clock",
        )
    };
    assert_eq!(clock(source), [] as [String; 0]);
    assert_eq!(
        clock(&planted(source, "safe fn", "fn")),
        ["declares `clock_gettime_nsec_np` unsafe, where the row declares it safe"]
    );
}

#[test]
fn a_safe_call_use_off_the_list_fails() {
    use super::safe_call_problems;
    let contract = adr_contract("mem-wipe");
    for source in [
        "use core::sync::atomic::{Ordering, compiler_fence};\nfn f() {\n    \
         compiler_fence(Ordering::SeqCst);\n    std::sync::atomic::compiler_fence(Ordering::SeqCst);\n}\n",
        "use core::sync::atomic::Ordering;\nuse std::sync::atomic;\nfn f() {\n    \
         core::sync::atomic::compiler_fence(Ordering::SeqCst);\n    \
         atomic::compiler_fence(Ordering::SeqCst);\n}\n",
    ] {
        let scanned = read(source);
        let file = Path::new("src/mem_wipe.rs");
        let modules = Modules::new(LINUX, [(file, &scanned.facts, Class::Row)], BTreeSet::new());
        let found = safe_call_problems(
            &contract,
            LINUX,
            &[Compiled {
                path: file,
                scan: &scanned,
                row: true,
            }],
            &modules,
            &[],
        );
        assert!(
            found.iter().any(|problem| problem.contains(
                "`std::sync::atomic::compiler_fence`, which is not on the external-item list"
            )),
            "{source}: {found:?}"
        );
    }
}

/// A Windows row written for a test, its Foreign and Site counts cells
/// given.
fn windows_row(foreign: &str, counts: &str) -> Result<Contract, Vec<String>> {
    Contract::read(&[
        "`targets(windows)`".to_owned(),
        foreign.to_owned(),
        "`items(raw_dylib(\"Dnsapi.dll\"))`".to_owned(),
        "`items(system, unsafe)`".to_owned(),
        counts.to_owned(),
    ])
}

#[test]
fn abi_types_take_c_names_only() {
    use super::fact_problems;
    for kind in ["abi_type(u8)", "abi_integer(i32)"] {
        let contract = windows_row(
            "`decl(Query)`, `proof(reads)`",
            &format!(
                "`call(Query, 1)`, `read(core::ptr::read_unaligned, result, {kind}, \
                 reviewed(reads), 1)`"
            ),
        )
        .unwrap();
        let found = fact_problems(
            &contract,
            WINDOWS,
            &recorded_code("linux-clock"),
            &Modules::default(),
        );
        assert!(
            found
                .iter()
                .any(|problem| problem.contains("a Rust primitive, where only a C name is read")),
            "{kind}: {found:?}"
        );
    }
}

#[test]
fn a_crate_type_that_is_no_row_struct_fails() {
    use super::fact_problems;
    let contract = windows_row(
        "`decl(Query)`, `pointee(Query, 0, type(crate::windows_dns::Nowhere))`",
        "`call(Query, 1)`",
    )
    .unwrap();
    let found = fact_problems(
        &contract,
        WINDOWS,
        &recorded_code("linux-clock"),
        &Modules::default(),
    );
    assert!(
        found.iter().any(|problem| problem.contains(
            "names the type `crate::windows_dns::Nowhere` in `pointee(Query, 0, \
             type(crate::windows_dns::Nowhere))`, which is no struct, union or alias of a row's \
             own file here"
        )),
        "{found:?}"
    );
}

#[test]
fn counts_that_overflow_fail() {
    let contract = windows_row(
        "`decl(Query)`, `arg(first, 0, eq(0))`, `arg(second, 0, eq(0))`",
        "`call(Query, first, 18446744073709551615)`, `call(Query, second, 1)`",
    )
    .unwrap();
    let found = problems(&contract, WINDOWS, &[], &Modules::default());
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("whose counts overflow")),
        "{found:?}"
    );
}

#[test]
fn a_role_s_arity_binds_a_safe_call_s_direct_calls() {
    use super::safe_call_problems;
    let contract = Contract::read(&[
        "`targets(macos)`".to_owned(),
        "`decl(clock_gettime_nsec_np)`, `safe_call(clock_gettime_nsec_np)`, `arity(now, 1)`"
            .to_owned(),
        "`items(libSystem)`".to_owned(),
        "`items(C, safe)`".to_owned(),
        "`call(clock_gettime_nsec_np, now, 1)`".to_owned(),
    ])
    .unwrap();
    let file = Path::new("src/darwin_clock.rs");
    let source = "#[expect(unsafe_code, reason = \"darwin-clock\")]\n\
         unsafe extern \"C\" { safe fn clock_gettime_nsec_np(id: c_uint) -> u64; }\n\
         fn now() -> u64 { clock_gettime_nsec_np(CLOCK_UPTIME_RAW, 2) }\n";
    let scanned = read(source);
    let sites: Vec<Observed<'_>> = scanned
        .sites
        .iter()
        .map(|site| Observed { file, site })
        .collect();
    let modules = Modules::new(MACOS, [(file, &scanned.facts, Class::Row)], BTreeSet::new());
    let found = safe_call_problems(
        &contract,
        MACOS,
        &[Compiled {
            path: file,
            scan: &scanned,
            row: true,
        }],
        &modules,
        &sites,
    );
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("with 2 arguments where the row requires 1")),
        "{found:?}"
    );
}

#[test]
fn a_crate_type_resolves_to_a_row_file_s_struct_or_fails_with_why() {
    use super::fact_problems;
    let lib = read("mod windows_dns;\n");
    let dns = read("pub(crate) struct QueryBlock {}\n");
    let modules = Modules::new(
        WINDOWS,
        [
            (Path::new("src/lib.rs"), &lib.facts, Class::Shared),
            (Path::new("src/windows_dns.rs"), &dns.facts, Class::Row),
        ],
        BTreeSet::new(),
    );
    let fits = windows_row(
        "`decl(Query)`, `pointee(Query, 0, type(crate::windows_dns::QueryBlock))`",
        "`call(Query, 1)`",
    )
    .unwrap();
    let found = fact_problems(&fits, WINDOWS, &recorded_code("linux-clock"), &modules);
    assert!(
        !found
            .iter()
            .any(|problem| problem.contains("crate::windows_dns")),
        "{found:?}"
    );
    let missing = windows_row(
        "`decl(Query)`, `pointee(Query, 0, type(crate::windows_dns::Nowhere))`",
        "`call(Query, 1)`",
    )
    .unwrap();
    let found = fact_problems(&missing, WINDOWS, &recorded_code("linux-clock"), &modules);
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("(`crate::windows_dns::Nowhere` names no item there)")),
        "{found:?}"
    );
}

#[test]
fn a_crate_type_through_each_resolver_refusal_fails_with_why() {
    use super::fact_problems;
    let lib = read("mod windows_dns;\nmod random;\nmod descriptors;\n");
    let random = read("use std::io;\n");
    let dns = read("pub(crate) const LIMIT: u8 = 1;\n");
    let modules = Modules::new(
        WINDOWS,
        [
            (Path::new("src/lib.rs"), &lib.facts, Class::Shared),
            (Path::new("src/random.rs"), &random.facts, Class::Shared),
            (Path::new("src/windows_dns.rs"), &dns.facts, Class::Row),
        ],
        BTreeSet::new(),
    );
    for (path, why) in [
        (
            "crate::descriptors::Count",
            "names a module this target does not compile",
        ),
        (
            "crate::random::io::Error",
            "follows an import of a shared module",
        ),
        (
            "crate::windows_dns::LIMIT::Inner",
            "enters an item other than an enum",
        ),
    ] {
        let contract = windows_row(
            &format!("`decl(Query)`, `pointee(Query, 0, type({path}))`"),
            "`call(Query, 1)`",
        )
        .unwrap();
        let found = fact_problems(&contract, WINDOWS, &recorded_code("linux-clock"), &modules);
        assert!(
            found.iter().any(|problem| problem.contains(path)
                && problem.contains("which is no struct, union or alias")
                && problem.contains(why)),
            "{path}: {found:?}"
        );
    }
}
