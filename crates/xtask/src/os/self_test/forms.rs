// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The self-test's plants of the closed grammar of a row's own files: one
//! refusal each, planted in a row's file (or, for the shared-file scan, in
//! a shared one), failing with its own diagnostic.

use super::{Case, EVERY, LINUX, add, mismatch, replace, replace_compiled, rule};
use crate::os::grammar::{
    ATTRIBUTE, BINDING_SHADOWS, CFG_ATTR, CFG_FORM, CLOSURE_FORM, CLOSURE_POSITION, CLOSURE_TYPED,
    DEFINED_TWICE, DERIVE, EXTERN_VIS, GENERIC_SHADOWS, IMPL_TRAIT, IMPORTED_AND_DEFINED,
    INLINE_MOD, INNER_ITEM, LINK_FORM, MACRO, MATCH_GUARD, P1_FORM, P1_NAMES, PATTERN_ALT,
    PATTERN_FORM, PATTERN_KIND, RAW, RESERVED, TRAIT_ITEM, USE_GLOB, USE_NESTED, USE_RENAME,
    USE_SCOPE, USE_SELF,
};
use crate::os::scan::{BLOCK_BODY, HIDDEN};
use crate::os::{TEST_COMPILED, Violation};

/// Where a plant adds an item to `mem_wipe.rs`: before its site function.
const MEM_ITEM: &str = "/// The site's one block: a volatile write of zero to one byte.\n";
/// Where a plant adds a statement to `wipe`: before its fence.
const MEM_STATEMENT: &str = "    compiler_fence(Ordering::SeqCst);\n}";
/// Where a plant adds a statement to `getrandom`.
const RANDOM_STATEMENT: &str = "    let number: c_long = SYS_getrandom;\n";
/// Where a plant adds an item to `linux_udp6/abi.rs`, a row's file with
/// no site.
const UDP6_ABI_ITEM: &str = "/// `AF_INET6`: the IPv6 address family.\n";

const MEM: &str = "src/mem_wipe.rs";
const RANDOM: &str = "src/linux_random.rs";
const NUMBER: &str = "src/linux_random/number.rs";
const UDP6: &str = "src/linux_udp6.rs";
const UDP6_ABI: &str = "src/linux_udp6/abi.rs";

/// A statement planted in `wipe`.
const fn in_wipe(statement: &'static str) -> super::Edit {
    replace(MEM, MEM_STATEMENT, statement)
}

/// An item planted in `mem_wipe.rs`.
const fn in_mem(item: &'static str) -> super::Edit {
    replace(MEM, MEM_ITEM, item)
}

/// An item planted in `linux_udp6/abi.rs`.
const fn in_udp6_abi(item: &'static str) -> super::Edit {
    replace(UDP6_ABI, UDP6_ABI_ITEM, item)
}

fn binding_holding(violation: &Violation, row: &str, fragment: &str) -> bool {
    matches!(violation, Violation::Binding { id, what, .. } if id == row && what.contains(fragment))
}

pub(super) const FORMS: &[Case] = &[
    Case {
        name: "a Miri-only or test-only top-level file compiled into a target's library",
        edits: &[
            replace_compiled(
                "src/descriptors.rs",
                "pub(crate) fn open_descriptors() -> usize {",
                "pub(crate) fn open_descriptors() -> usize {",
                LINUX,
            ),
            replace_compiled(
                "src/stand_in_errno.rs",
                "use core::ffi::c_int;",
                "use core::ffi::c_int;",
                LINUX,
            ),
            replace_compiled("src/dump/harness.rs", "use std::fs;", "use std::fs;", LINUX),
        ],
        expect: &[|found| rule(found, TEST_COMPILED)],
    },
    Case {
        name: "a test file compiled into a target's library",
        edits: &[replace_compiled(
            "src/mem_wipe/tests.rs",
            "use super::wipe;",
            "use super::wipe;",
            LINUX,
        )],
        expect: &[|found| rule(found, TEST_COMPILED)],
    },
    // The import grammar.
    Case {
        name: "a glob import in a row's file",
        edits: &[replace(
            RANDOM,
            "use number::SYS_getrandom;",
            "use number::*;",
        )],
        expect: &[|found| rule(found, USE_GLOB)],
    },
    Case {
        name: "a renaming import in a row's file",
        edits: &[replace(
            RANDOM,
            "use number::SYS_getrandom;",
            "use number::SYS_getrandom as getrandom_number;",
        )],
        expect: &[|found| rule(found, USE_RENAME)],
    },
    Case {
        name: "a nested import group in a row's file",
        edits: &[replace(
            RANDOM,
            "use abi::{EINTR, ENOSYS, EPERM};",
            "use abi::{EINTR, {ENOSYS, EPERM}};",
        )],
        expect: &[|found| rule(found, USE_NESTED)],
    },
    Case {
        name: "self in an import group in a row's file",
        edits: &[replace(
            RANDOM,
            "use abi::{EINTR, ENOSYS, EPERM};",
            "use abi::{self, EINTR, ENOSYS, EPERM};",
        )],
        expect: &[|found| rule(found, USE_SELF)],
    },
    Case {
        name: "a use in a function of a row's file",
        edits: &[in_wipe(
            "    use core::ptr::write_volatile;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, USE_SCOPE)],
    },
    Case {
        name: "a use in an impl of a row's file",
        edits: &[replace(
            "src/linux_fdpass/abi/gnu.rs",
            "impl cmsghdr {",
            "impl cmsghdr {\n    use core::ffi::c_int;\n",
        )],
        expect: &[|found| rule(found, USE_SCOPE)],
    },
    Case {
        name: "a use in an inline module of a row's file",
        edits: &[in_mem(
            "mod inner {\n    use core::ptr;\n}\n\n/// The site's one block: a volatile write of zero \
             to one byte.\n",
        )],
        expect: &[
            |found| rule(found, INLINE_MOD),
            |found| rule(found, USE_SCOPE),
        ],
    },
    Case {
        name: "an inline module in a row's file",
        edits: &[in_mem(
            "mod inner {}\n\n/// The site's one block: a volatile write of zero to one byte.\n",
        )],
        expect: &[|found| rule(found, INLINE_MOD)],
    },
    // The cfg pairs.
    Case {
        name: "a cfg pair's predicate changed",
        edits: &[
            replace(
                NUMBER,
                "#[cfg(target_arch = \"x86_64\")]\nmod x86_64;",
                "#[cfg(target_arch = \"riscv64\")]\nmod x86_64;",
            ),
            replace(
                NUMBER,
                "#[cfg(target_arch = \"x86_64\")]\npub(super) use x86_64::SYS_getrandom;",
                "#[cfg(target_arch = \"riscv64\")]\npub(super) use x86_64::SYS_getrandom;",
            ),
        ],
        expect: &[|found| rule(found, P1_FORM)],
    },
    Case {
        name: "a cfg pair whose imports bind different names",
        edits: &[replace(
            NUMBER,
            "pub(super) use x86_64::SYS_getrandom;",
            "pub(super) use x86_64::{SYS_getrandom, SYS_other};",
        )],
        expect: &[|found| rule(found, P1_NAMES)],
    },
    Case {
        name: "a lone cfg-gated use in a row's file",
        edits: &[replace(
            "src/linux_random/abi.rs",
            "use core::ffi::c_int;\n",
            "use core::ffi::c_int;\n#[cfg(miri)]\nuse core::ffi::c_long;\n",
        )],
        expect: &[|found| rule(found, P1_FORM)],
    },
    // cfg and cfg_attr.
    Case {
        name: "a cfg on a statement",
        edits: &[in_udp6_abi(
            "fn planted() {\n    #[cfg(miri)]\n    let one = 1;\n}\n\n/// `AF_INET6`: the IPv6 \
             address family.\n",
        )],
        expect: &[|found| rule(found, CFG_FORM)],
    },
    Case {
        name: "a cfg on a bound check",
        edits: &[in_udp6_abi(
            "fn planted(length: u8) -> u8 {\n    #[cfg(not(miri))]\n    if length > 1 {\n        \
             return 0;\n    }\n    length\n}\n\n/// `AF_INET6`: the IPv6 address family.\n",
        )],
        expect: &[|found| rule(found, CFG_FORM)],
    },
    Case {
        name: "a cfg_attr on a field",
        edits: &[replace(
            UDP6_ABI,
            "pub(super) struct sockaddr {\n    pub(super) sa_family",
            "pub(super) struct sockaddr {\n    #[cfg_attr(not(miri), expect(dead_code, reason = \
             \"planted\"))]\n    pub(super) sa_family",
        )],
        expect: &[|found| rule(found, CFG_FORM)],
    },
    Case {
        name: "an inner cfg attribute",
        edits: &[replace(
            UDP6_ABI,
            "use core::ffi::{c_char, c_int};",
            "#![cfg(not(miri))]\n\nuse core::ffi::{c_char, c_int};",
        )],
        expect: &[|found| rule(found, CFG_FORM)],
    },
    Case {
        name: "a cfg_attr whose payload is not expect(dead_code)",
        edits: &[replace(
            UDP6_ABI,
            "#[derive(Debug)]\npub(super) struct sockaddr {",
            "#[derive(Debug)]\n#[cfg_attr(not(miri), allow(dead_code))]\npub(super) struct sockaddr {",
        )],
        expect: &[|found| rule(found, CFG_ATTR)],
    },
    // Other forms.
    Case {
        name: "a raw identifier on a call",
        edits: &[replace(MEM, "        zero(byte);", "        r#zero(byte);")],
        expect: &[|found| rule(found, RAW)],
    },
    Case {
        name: "a qualified include! in an expression",
        edits: &[in_wipe(
            "    let _ = core::include!(\"planted.rs\");\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, HIDDEN), |found| rule(found, MACRO)],
    },
    Case {
        name: "thread_local! in a row's file",
        edits: &[in_mem(
            "thread_local! {\n    static PLANTED: u8 = 0;\n}\n\n/// The site's one block: a \
             volatile write of zero to one byte.\n",
        )],
        expect: &[|found| rule(found, MACRO)],
    },
    Case {
        name: "a trait item in a row's file",
        edits: &[in_mem(
            "trait Planted {}\n\n/// The site's one block: a volatile write of zero to one \
             byte.\n",
        )],
        expect: &[|found| rule(found, TRAIT_ITEM)],
    },
    Case {
        name: "an impl of a trait outside the list",
        edits: &[replace(
            UDP6,
            "/// A new IPv6 datagram socket",
            "impl FakeTrait for OwnedFd {}\n\n/// A new IPv6 datagram socket",
        )],
        expect: &[|found| rule(found, IMPL_TRAIT)],
    },
    // Resolution of a site's operation.
    Case {
        name: "an operation whose first segment nothing binds",
        edits: &[replace(
            RANDOM,
            "unsafe { abi::syscall(",
            "unsafe { other::syscall(",
        )],
        expect: &[
            |found| binding_holding(found, "linux-random", "is bound by nothing in the file"),
            |found| binding_holding(found, "linux-random", "holds 0 call blocks of `syscall`"),
            |found| mismatch(found, "linux-random"),
        ],
    },
    Case {
        name: "an operation through a shared file's import",
        edits: &[replace(
            MEM,
            "unsafe { core::ptr::write_volatile(byte, 0) }",
            "unsafe { crate::random::io::write_volatile(byte, 0) }",
        )],
        expect: &[
            |found| binding_holding(found, "mem-wipe", "follows an import of a shared module"),
            |found| binding_holding(found, "mem-wipe", "holds 0 write blocks"),
            |found| mismatch(found, "mem-wipe"),
        ],
    },
    Case {
        name: "an operation in a module the target does not compile",
        edits: &[replace(
            MEM,
            "unsafe { core::ptr::write_volatile(byte, 0) }",
            "unsafe { crate::descriptors::write_volatile(byte, 0) }",
        )],
        expect: &[
            |found| binding_holding(found, "mem-wipe", "a module this target does not compile"),
            |found| binding_holding(found, "mem-wipe", "holds 0 write blocks"),
            |found| mismatch(found, "mem-wipe"),
        ],
    },
    Case {
        name: "an operation through a type, `<T>::f`",
        edits: &[replace(
            MEM,
            "unsafe { core::ptr::write_volatile(byte, 0) }",
            "unsafe { <u8>::write_volatile(byte, 0) }",
        )],
        expect: &[
            |found| rule(found, BLOCK_BODY),
            |found| mismatch(found, "mem-wipe"),
            |found| {
                binding_holding(
                    found,
                    "mem-wipe",
                    "holds 0 write blocks of `core::ptr::write_volatile` where the row requires 1",
                )
            },
        ],
    },
    Case {
        name: "a safe call through a trait, `<T as Tr>::f`",
        edits: &[replace(
            MEM,
            "    compiler_fence(Ordering::SeqCst);",
            "    <u8 as Fence>::compiler_fence(Ordering::SeqCst);",
        )],
        expect: &[
            |found| binding_holding(found, "mem-wipe", "a qualified path"),
            |found| binding_holding(found, "mem-wipe", "never calls"),
        ],
    },
    Case {
        name: "OwnedFd::from_raw_fd without FromRawFd imported",
        edits: &[replace(
            UDP6,
            "use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};",
            "use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};",
        )],
        expect: &[
            |found| binding_holding(found, "linux-udp6", "without its trait imported"),
            |found| binding_holding(found, "linux-udp6", "holds 0 adoption blocks"),
        ],
    },
    Case {
        name: "an operation that is a std item off the list",
        edits: &[replace(
            MEM,
            "unsafe { core::ptr::write_volatile(byte, 0) }",
            "unsafe { core::ptr::write_unaligned(byte, 0) }",
        )],
        expect: &[
            |found| binding_holding(found, "mem-wipe", "not on the external-item list"),
            |found| binding_holding(found, "mem-wipe", "holds 0 write blocks"),
            |found| mismatch(found, "mem-wipe"),
        ],
    },
    // The name rules.
    Case {
        name: "a parameter that shadows an import",
        edits: &[in_mem(
            "fn planted(compiler_fence: u8) {}\n\n/// The site's one block: a volatile write of \
             zero to one byte.\n",
        )],
        expect: &[
            |found| rule(found, BINDING_SHADOWS),
            |found| binding_holding(found, "mem-wipe", "without calling it directly"),
        ],
    },
    Case {
        name: "a generic parameter that shadows Ordering",
        edits: &[in_mem(
            "fn planted<Ordering>() {}\n\n/// The site's one block: a volatile write of zero to \
             one byte.\n",
        )],
        expect: &[|found| rule(found, GENERIC_SHADOWS)],
    },
    Case {
        name: "`let NAME @ _` over a constant",
        edits: &[replace(
            RANDOM,
            RANDOM_STATEMENT,
            "    let FLAGS @ _ = 0;\n    let number: c_long = SYS_getrandom;\n",
        )],
        expect: &[|found| rule(found, PATTERN_FORM)],
    },
    Case {
        name: "an upper-case parameter that shadows a function of the file",
        edits: &[in_mem(
            "fn Planted() {}\n\nfn planted(Planted: u8) {}\n\n/// The site's one block: a \
             volatile write of zero to one byte.\n",
        )],
        expect: &[|found| rule(found, BINDING_SHADOWS)],
    },
    Case {
        name: "`type u8 = u64;` in a row's file",
        edits: &[in_mem(
            "type u8 = u64;\n\n/// The site's one block: a volatile write of zero to one byte.\n",
        )],
        expect: &[|found| rule(found, RESERVED)],
    },
    Case {
        name: "`type Option<T> = T;` in a row's file",
        edits: &[in_mem(
            "type Option<T> = T;\n\n/// The site's one block: a volatile write of zero to one \
             byte.\n",
        )],
        expect: &[|found| rule(found, RESERVED)],
    },
    Case {
        name: "a closure parameter that shadows an import",
        edits: &[in_wipe(
            "    let _ = Some(0).map(|compiler_fence| compiler_fence);\n    \
             compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[
            |found| rule(found, BINDING_SHADOWS),
            |found| binding_holding(found, "mem-wipe", "without calling it directly"),
        ],
    },
    Case {
        name: "a pattern name that shadows a function of the file",
        edits: &[in_wipe(
            "    let zero = 0;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, BINDING_SHADOWS)],
    },
    Case {
        name: "a pattern name that names a static",
        edits: &[
            in_mem(
                "static PLANTED: u8 = 0;\n\n/// The site's one block: a volatile write of zero to \
                 one byte.\n",
            ),
            in_wipe("    let PLANTED = 0;\n    compiler_fence(Ordering::SeqCst);\n}"),
        ],
        expect: &[|found| rule(found, PATTERN_KIND)],
    },
    // Items, attributes and extern items.
    Case {
        name: "an inner fn compiler_fence in a function body",
        edits: &[in_wipe(
            "    fn compiler_fence() {}\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, INNER_ITEM)],
    },
    Case {
        name: "an inner `type c_long = i32;`",
        edits: &[in_wipe(
            "    type c_long = i32;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, INNER_ITEM)],
    },
    Case {
        name: "#[no_mangle] on an item of a row's file",
        edits: &[replace(
            MEM,
            "#[inline]\nfn zero(",
            "#[inline]\n#[no_mangle]\nfn zero(",
        )],
        expect: &[|found| rule(found, ATTRIBUTE)],
    },
    Case {
        name: "#[derive(Foo)] on an item of a row's file",
        edits: &[in_mem(
            "#[derive(Foo)]\nstruct Planted;\n\n/// The site's one block: a volatile write of zero \
             to one byte.\n",
        )],
        expect: &[|found| rule(found, DERIVE)],
    },
    Case {
        name: "an extern item declared pub(crate)",
        edits: &[replace(
            "src/linux_clock/abi/foreign.rs",
            "pub(in crate::linux_clock) fn clock_gettime(",
            "pub(crate) fn clock_gettime(",
        )],
        expect: &[|found| rule(found, EXTERN_VIS)],
    },
    Case {
        name: "impl Drop for a type, Drop imported from a shared file",
        edits: &[
            replace(
                "src/random.rs",
                "#[cfg(test)]\nmod tests;",
                "#[cfg(test)]\nmod tests;\n\npub(crate) trait Drop {}",
            ),
            replace(
                MEM,
                "use core::sync::atomic::{Ordering, compiler_fence};",
                "use core::sync::atomic::{Ordering, compiler_fence};\nuse crate::random::Drop;",
            ),
            in_mem(
                "struct Planted;\n\nimpl Drop for Planted {}\n\n/// The site's one block: a \
                 volatile write of zero to one byte.\n",
            ),
        ],
        expect: &[
            |found| rule(found, IMPL_TRAIT),
            |found| rule(found, RESERVED),
        ],
    },
    Case {
        name: "a braced struct beside an extern fn of the same name",
        edits: &[replace(
            "src/linux_random/abi/foreign.rs",
            "#[expect(unsafe_code, reason = \"linux-random\")]\nunsafe extern",
            "pub(super) struct syscall {}\n\n#[expect(unsafe_code, reason = \"linux-random\")]\n\
             unsafe extern",
        )],
        expect: &[
            |found| rule(found, DEFINED_TWICE),
            |found| binding_holding(found, "linux-random", "defined twice"),
            |found| binding_holding(found, "linux-random", "holds 0 call blocks of `syscall`"),
        ],
    },
    // Closures.
    Case {
        name: "a closure after `[`",
        edits: &[in_wipe(
            "    let _ = [|value| value][0](0);\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_POSITION)],
    },
    Case {
        name: "a closure after `=>`",
        edits: &[in_wipe(
            "    let _ = match 0 { _ => |value| value };\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_POSITION)],
    },
    Case {
        name: "a closure after `:` in a struct literal",
        edits: &[in_wipe(
            "    let _ = Holder { field: |value| value };\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_POSITION)],
    },
    Case {
        name: "a closure after `&`",
        edits: &[in_wipe(
            "    let _ = &|value| value;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_POSITION)],
    },
    Case {
        name: "a closure after an attribute",
        edits: &[in_wipe(
            "    let _ = #[expect(unused)] |value| value;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_POSITION)],
    },
    Case {
        name: "an or after a block",
        edits: &[in_wipe(
            "    let _ = { 0 } | 1;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_POSITION)],
    },
    Case {
        name: "a closure in a tuple",
        edits: &[in_wipe(
            "    let _ = (|value| value, 1);\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_POSITION)],
    },
    Case {
        name: "an async closure as a call's argument",
        edits: &[in_wipe(
            "    let _ = Some(0).map(async |value| value);\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_FORM)],
    },
    Case {
        name: "a move closure as a call's argument",
        edits: &[in_wipe(
            "    let _ = Some(0).map(move |value| value);\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_FORM)],
    },
    Case {
        name: "a leading `|` in a match arm",
        edits: &[replace(
            RANDOM,
            "        Some(EINTR) => Piece::Interrupted,",
            "        | Some(EINTR) => Piece::Interrupted,",
        )],
        expect: &[|found| rule(found, PATTERN_ALT)],
    },
    Case {
        name: "a match arm's name that resolves to a static",
        edits: &[
            in_mem(
                "static PLANTED: u8 = 0;\n\n/// The site's one block: a volatile write of zero to \
                 one byte.\n",
            ),
            in_wipe(
                "    match 0 {\n        PLANTED => {}\n        _ => {}\n    }\n    \
                 compiler_fence(Ordering::SeqCst);\n}",
            ),
        ],
        expect: &[|found| rule(found, PATTERN_KIND)],
    },
    Case {
        name: "#[link(kind = \"dylib\")] on an extern block",
        edits: &[replace(
            "src/linux_clock/abi/foreign.rs",
            "#[expect(unsafe_code, reason = \"linux-clock\")]\nunsafe extern",
            "#[link(name = \"x\", kind = \"dylib\")]\n#[expect(unsafe_code, reason = \
             \"linux-clock\")]\nunsafe extern",
        )],
        expect: &[
            |found| rule(found, LINK_FORM),
            |found| mismatch(found, "linux-clock"),
            |found| binding_holding(found, "linux-clock", "linked as"),
        ],
    },
    Case {
        name: "#[link(modifiers = ..)] on an extern block",
        edits: &[replace(
            "src/linux_clock/abi/foreign.rs",
            "#[expect(unsafe_code, reason = \"linux-clock\")]\nunsafe extern",
            "#[link(name = \"x\", modifiers = \"+verbatim\")]\n#[expect(unsafe_code, reason = \
             \"linux-clock\")]\nunsafe extern",
        )],
        expect: &[
            |found| rule(found, LINK_FORM),
            |found| mismatch(found, "linux-clock"),
            |found| binding_holding(found, "linux-clock", "linked as"),
        ],
    },
    // The closed pattern and closure grammars.
    Case {
        name: "a struct pattern",
        edits: &[in_wipe(
            "    let Holder { field: prctl } = holder;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, PATTERN_FORM)],
    },
    Case {
        name: "a `ref` pattern",
        edits: &[in_wipe(
            "    let ref planted = 0;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, PATTERN_FORM)],
    },
    Case {
        name: "an `@` pattern",
        edits: &[in_wipe(
            "    let planted @ _ = 0;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, PATTERN_FORM)],
    },
    Case {
        name: "`let mut` over a constant",
        edits: &[replace(
            RANDOM,
            RANDOM_STATEMENT,
            "    let mut EINTR = 4;\n    let number: c_long = SYS_getrandom;\n",
        )],
        expect: &[|found| rule(found, BINDING_SHADOWS)],
    },
    Case {
        name: "a rest pattern",
        edits: &[in_wipe(
            "    let [planted, ..] = [0, 1];\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, PATTERN_FORM)],
    },
    Case {
        name: "a range pattern",
        edits: &[in_wipe(
            "    match 0 {\n        0..=1 => {}\n        _ => {}\n    }\n    \
             compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, PATTERN_FORM)],
    },
    Case {
        name: "a reference pattern",
        edits: &[in_wipe(
            "    let &planted = &0;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, PATTERN_FORM)],
    },
    Case {
        name: "an alternation at a match arm's top level",
        edits: &[in_wipe(
            "    match 0 {\n        0 | 1 => {}\n        _ => {}\n    }\n    \
             compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, PATTERN_ALT)],
    },
    Case {
        name: "a match guard",
        edits: &[in_wipe(
            "    match 0 {\n        planted if planted > 0 => {}\n        _ => {}\n    }\n    \
             compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, MATCH_GUARD)],
    },
    Case {
        name: "a typed closure parameter",
        edits: &[in_wipe(
            "    let _ = Some(0).map(|value: u8| value);\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, CLOSURE_TYPED)],
    },
    Case {
        name: "a closure's second parameter that shadows an import",
        edits: &[in_wipe(
            "    let _ = Some(0).map(|value, compiler_fence| value);\n    \
             compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[
            |found| rule(found, BINDING_SHADOWS),
            |found| binding_holding(found, "mem-wipe", "without calling it directly"),
        ],
    },
    Case {
        name: "a bare name that resolves to a tuple variant (`let Ok = 3;`)",
        edits: &[in_wipe(
            "    let Ok = 3;\n    compiler_fence(Ordering::SeqCst);\n}",
        )],
        expect: &[|found| rule(found, PATTERN_KIND)],
    },
    Case {
        name: "a name the file imports and defines in another namespace",
        edits: &[in_mem(
            "fn Ordering() {}\n\n/// The site's one block: a volatile write of zero to one \
             byte.\n",
        )],
        expect: &[|found| rule(found, IMPORTED_AND_DEFINED)],
    },
    Case {
        name: "a shared file's module that names compiler_fence",
        edits: &[
            replace(
                "src/random.rs",
                "#[cfg(test)]\nmod tests;",
                "#[cfg(test)]\nmod tests;\n\nmod sub;",
            ),
            add(
                "src/random/sub.rs",
                "fn planted() {\n    compiler_fence(core::sync::atomic::Ordering::SeqCst);\n}\n",
                EVERY,
            ),
        ],
        expect: &[|found| binding_holding(found, "mem-wipe", "src/random/sub.rs")],
    },
    // The safe-call scan of shared files.
    Case {
        name: "a shared file that names compiler_fence without calling it",
        edits: &[replace(
            "src/random.rs",
            "#[cfg(test)]\nmod tests;",
            "#[cfg(test)]\nmod tests;\n\nfn planted() {\n    let fence = compiler_fence;\n}",
        )],
        expect: &[|found| binding_holding(found, "mem-wipe", "src/random.rs")],
    },
];

/// Forms the grammar must accept, each a small set of row files (path and
/// source): every file passes the grammar, and every name it leaves to
/// resolution resolves as it needs on a Linux target.
const POSITIVE: &[(&str, &[(&str, &str)])] = &[
    (
        "constant patterns against an R file's constants",
        &[
            (
                "src/linux_random.rs",
                "mod abi;\n\nuse abi::{EINTR, ENOSYS, EPERM};\n\nfn classify(code: Option<i32>) \
                 -> u8 {\n    match code {\n        Some(EINTR) => 1,\n        Some(ENOSYS | EPERM) \
                 => 2,\n        _ => 0,\n    }\n}\n",
            ),
            (
                "src/linux_random/abi.rs",
                "pub(super) const EINTR: i32 = 4;\npub(super) const EPERM: i32 = 1;\n\
                 pub(super) const ENOSYS: i32 = 38;\n",
            ),
        ],
    ),
    (
        "a cfg pair of two imports binding one name",
        &[
            (
                "src/linux_random.rs",
                "mod number;\n\nuse number::SYS_getrandom;\n\nfn number_of() -> i64 {\n    \
                 SYS_getrandom\n}\n",
            ),
            (
                "src/linux_random/number.rs",
                "#[cfg(target_arch = \"aarch64\")]\nmod aarch64;\n#[cfg(target_arch = \"x86_64\")]\n\
                 mod x86_64;\n\n#[cfg(target_arch = \"aarch64\")]\npub(super) use \
                 aarch64::SYS_getrandom;\n#[cfg(target_arch = \"x86_64\")]\npub(super) use \
                 x86_64::SYS_getrandom;\n",
            ),
            (
                "src/linux_random/number/x86_64.rs",
                "pub(in crate::linux_random) const SYS_getrandom: i64 = 318;\n",
            ),
            (
                "src/linux_random/number/aarch64.rs",
                "pub(in crate::linux_random) const SYS_getrandom: i64 = 278;\n",
            ),
        ],
    ),
    (
        "closures as call arguments, and the pattern forms",
        &[(
            "src/linux_udp6.rs",
            "fn forms(values: &[u8; 4], pieces: Option<[u8; 3]>) -> Option<u8> {\n    let \
             Some([first, second, third]) = pieces else {\n        return None;\n    };\n    let \
             (quads, _) = values.split_at(2);\n    let () = ();\n    for (word, quad) in \
             quads.iter().zip(values) {\n        let _ = (word, quad);\n    }\n    let mapped = \
             Some(first).map(|_| second).ok_or_else(|| third).map_err(|error| error);\n    \
             mapped.ok()\n}\n",
        )],
    ),
];

/// Runs the positive cases through the whole comparison, each file a
/// row's own file compiled for a Linux target (its row recorded with code,
/// only approved, so its clauses ask nothing of it); returns how many.
pub(super) fn positive(output: &mut impl std::io::Write) -> Result<usize, crate::Error> {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;

    use crate::os::inventory::{Inventory, Row};
    use crate::os::{CrateFile, compare};
    for (name, sources) in POSITIVE {
        let fail = |found: Vec<String>| crate::Error::self_test(super::CHECK, name, found);
        let files: Vec<CrateFile> = sources
            .iter()
            .map(|(path, source)| CrateFile::read(PathBuf::from(path), source))
            .collect::<Result<_, _>>()
            .map_err(|error| fail(vec![error.to_string()]))?;
        let modules: BTreeSet<String> = files
            .iter()
            .filter_map(|file| crate::os::top_module(&file.path))
            .collect();
        let inventory = Inventory {
            rows: modules
                .iter()
                .map(|module| Row {
                    number: "0".to_owned(),
                    id: module.replace('_', "-"),
                    columns: Default::default(),
                    status: BTreeMap::new(),
                    code: Some(super::clauses::empty_code(module)),
                })
                .collect(),
        };
        let read: BTreeSet<PathBuf> = files.iter().map(|file| file.path.clone()).collect();
        let compiled = BTreeMap::from([("x86_64-unknown-linux-gnu".to_owned(), read)]);
        let found: Vec<String> = compare(&inventory, &files, &compiled)
            .violations
            .iter()
            .map(ToString::to_string)
            .collect();
        if !found.is_empty() {
            return Err(fail(found));
        }
        writeln!(output, "passed: {name}")
            .map_err(crate::Error::io("report check-os self-test"))?;
    }
    Ok(POSITIVE.len())
}
