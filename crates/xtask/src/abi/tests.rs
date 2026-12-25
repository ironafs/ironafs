// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the declaration reader and the C it generates.

use super::{
    CType, DataModel, Declarations, Function, OPAQUE_TAILS, OpaqueTail, Recorded, Struct, c_source,
    canonical, declarations, fact_differences, identity, object_macros, preamble,
    required_constants, scan_defines,
};
use crate::rust_source::tokens_with_strings;
use std::fmt::Write;
use std::path::Path;

fn layout_of(source: &str, name: &str) -> Result<(usize, usize), String> {
    let mut found = Declarations::default();
    declarations(&tokens_with_strings(source).unwrap(), "C", &mut found)?;
    super::layout(&CType::Named(name.to_owned()), &found, DataModel::Lp64, 0)
}

#[test]
fn layout_of_a_self_referential_struct() {
    assert_eq!(
        layout_of(
            "use core::ffi::c_int; #[repr(C)] struct node { next: *mut node, value: c_int }",
            "node",
        ),
        Ok((16, 8))
    );
}

#[test]
fn layout_bounds_a_deep_pointer_chain() {
    let source = format!(
        "#[repr(C)] struct deep {{ next: {}u8 }}",
        "*mut ".repeat(32)
    );
    assert_eq!(
        layout_of(&source, "deep"),
        Err("pointer type nests too deep".to_owned())
    );
}

#[test]
fn layout_of_a_wide_pointer_dag() {
    let mut source = "#[repr(C)] struct Node0 { value: i32 }\n".to_owned();
    for level in 1..=12 {
        writeln!(source, "#[repr(C)] struct Node{level} {{").unwrap();
        for field in 0..8 {
            writeln!(source, "    edge{field}: *mut Node{},", level - 1).unwrap();
        }
        source.push_str("}\n");
    }
    assert_eq!(layout_of(&source, "Node12"), Ok((64, 8)));
}

#[test]
fn layout_refuses_a_pointer_to_a_struct_with_a_str_tail() {
    assert_eq!(
        layout_of(
            "#[repr(C)] struct Fat { len: usize, tail: str }
             #[repr(C)] struct Holder { p: *const Fat }",
            "Holder",
        ),
        Err("`str` is neither imported from core::ffi, a primitive integer, nor a struct or type alias of the declaration files".to_owned())
    );
}

#[test]
fn layout_refuses_a_pointer_to_a_struct_with_a_slice_tail() {
    assert_eq!(
        layout_of(
            "#[repr(C)] struct Fat { len: usize, tail: [u8] }
             #[repr(C)] struct Holder { p: *const Fat }",
            "Holder",
        ),
        Err("line 1: a struct that cannot be read".to_owned())
    );
}

#[test]
fn layout_of_mutually_recursive_structs_through_pointers() {
    let source = "#[repr(C)] struct Left { right: *const Right, value: i32 }
                  #[repr(C)] struct Right { left: *mut Left }";
    assert_eq!(layout_of(source, "Left"), Ok((16, 8)));
    assert_eq!(layout_of(source, "Right"), Ok((8, 8)));

    let source = "#[repr(C)] struct Outer { inner: Inner }
                  #[repr(C)] struct Inner { outer: *const Outer }";
    assert_eq!(layout_of(source, "Outer"), Ok((8, 8)));
    assert_eq!(layout_of(source, "Inner"), Ok((8, 8)));
}

fn by_value_dag(levels: usize) -> String {
    let mut source = "#[repr(C)] struct Node0 { value: u8 }\n".to_owned();
    for level in 1..=levels {
        writeln!(source, "#[repr(C)] struct Node{level} {{").unwrap();
        for field in 0..10 {
            writeln!(source, "    edge{field}: Node{},", level - 1).unwrap();
        }
        source.push_str("}\n");
    }
    source
}

#[test]
fn layout_of_a_wide_by_value_dag() {
    assert_eq!(layout_of(&by_value_dag(7), "Node7"), Ok((10_000_000, 1)));
}

#[test]
fn layout_of_a_deeper_wide_by_value_dag() {
    assert_eq!(layout_of(&by_value_dag(8), "Node8"), Ok((100_000_000, 1)));
    assert_eq!(
        layout_of(&by_value_dag(9), "Node9"),
        Err("struct Node0 nests too deep".to_owned())
    );
}

#[test]
fn cached_layout_keeps_the_depth_bound() {
    let mut source = by_value_dag(8);
    source.push_str("#[repr(C)] struct Root { shallow: Node7, deep: Node8 }");
    assert_eq!(
        layout_of(&source, "Root"),
        Err("struct Node0 nests too deep".to_owned())
    );
}

#[test]
fn only_one_primary_diagnostic_on_the_expression_can_prove_absence() {
    use super::qualified::absent_diagnostic;
    use std::path::Path;

    let file = Path::new("probe-SCM_PIDFD.c");
    let clang = "probe-SCM_PIDFD.c:12:29: error: use of undeclared identifier 'SCM_PIDFD'";
    let gcc = "probe-SCM_PIDFD.c:12:29: error: 'SCM_PIDFD' undeclared here (not in a function)";
    for (case, diagnostic, absent) in [
        ("clang", clang.to_owned(), true),
        ("gcc", gcc.to_owned(), true),
        (
            "the qualified name appears only in the GCC suggestion",
            format!(
                "{}; did you mean 'SCM_PIDFD'?",
                gcc.replace("'SCM_PIDFD'", "'OTHER'")
            ),
            false,
        ),
        (
            "the exact GCC error with a suggested identifier",
            format!("{gcc}; did you mean 'SCM_RIGHTS'?"),
            true,
        ),
        (
            "a GCC suggestion containing more than an identifier",
            format!("{gcc}; did you mean 'SCM_RIGHTS or OTHER'?"),
            false,
        ),
        (
            "an unknown suffix following a GCC suggestion",
            format!("{gcc}; did you mean 'SCM_RIGHTS'? expected expression"),
            false,
        ),
        (
            "another token with the name in the filename",
            clang.replace("'SCM_PIDFD'", "'OTHER'"),
            false,
        ),
        (
            "a note and source echo",
            clang.replace(": error: ", ": note: ") + "\n   12 | " + clang,
            false,
        ),
        (
            "echo following an unrelated primary error",
            "probe-SCM_PIDFD.c:12:29: error: expected expression\n   12 | ".to_owned() + clang,
            false,
        ),
        (
            "an unexpected form",
            clang.replace("use of undeclared identifier", "unknown identifier"),
            false,
        ),
        (
            "a case-mismatched identifier",
            clang.replace("'SCM_PIDFD'", "'scm_pidfd'"),
            false,
        ),
        ("a wrong line", clang.replace(":12:29:", ":11:29:"), false),
        (
            "a wrong file",
            clang.replace("probe-SCM_PIDFD.c", "header.h"),
            false,
        ),
        ("a warning", clang.replace(": error:", ": warning:"), false),
        (
            "an additional primary error",
            format!("{clang}\nheader.h:2:5: error: expected expression"),
            false,
        ),
        (
            "an additional fatal error",
            format!("{clang}\ncc1: fatal error: header missing"),
            false,
        ),
        (
            "an unlocated driver error",
            format!("error: cannot open input\n{clang}"),
            false,
        ),
        (
            "a diagnostic note and source echo after the error",
            format!("{clang}\n   12 | NAME\nheader.h:1:1: note: expanded from here"),
            true,
        ),
    ] {
        assert_eq!(
            absent_diagnostic(&diagnostic, file, 12, "SCM_PIDFD"),
            absent,
            "{case}"
        );
    }
}

const CLOCK: &str = "use core::ffi::{c_char, c_int, c_long};\n\
                     #[repr(C)]\n#[derive(Debug)]\n\
                     pub(super) struct timespec {\n pub(super) tv_sec: c_long,\n tv_nsec: c_long,\n}\n\
                     pub(super) const CLOCK_BOOTTIME: c_int = 7;\n\
                     const NEGATIVE: c_int = -1;\n\
                     // SAFETY: a comment.\n\
                     #[expect(unsafe_code, reason = \"linux-clock\")]\n\
                     unsafe extern \"C\" {\n\
                     /// Doc.\n\
                     pub(super) fn clock_gettime(clockid: c_int, tp: *mut timespec) -> c_int;\n\
                     pub(super) fn syscall(number: c_long, ...) -> c_long;\n\
                     safe fn strlen(s: *const c_char) -> usize;\n\
                     fn nothing();\n}\n";

fn read(source: &str) -> Declarations {
    let mut found = Declarations::default();
    declarations(&tokens_with_strings(source).unwrap(), "C", &mut found).unwrap();
    found
}

#[test]
fn declarations_read_structs_constants_and_foreign_functions() {
    let found = read(CLOCK);
    assert_eq!(
        found.structs,
        [Struct {
            name: "timespec".into(),
            fields: vec![
                ("tv_sec".into(), CType::Named("c_long".into())),
                ("tv_nsec".into(), CType::Named("c_long".into())),
            ],
        }]
    );
    assert_eq!(
        found.constants,
        [
            ("CLOCK_BOOTTIME".into(), "7".into()),
            ("NEGATIVE".into(), "-1".into())
        ]
    );
    assert_eq!(
        found.functions,
        [
            Function {
                name: "clock_gettime".into(),
                parameters: vec![
                    CType::Named("c_int".into()),
                    CType::Pointer {
                        constant: false,
                        to: Box::new(CType::Named("timespec".into())),
                    },
                ],
                variadic: false,
                returns: Some(CType::Named("c_int".into())),
            },
            Function {
                name: "syscall".into(),
                parameters: vec![CType::Named("c_long".into())],
                variadic: true,
                returns: Some(CType::Named("c_long".into())),
            },
            Function {
                name: "strlen".into(),
                parameters: vec![CType::Pointer {
                    constant: true,
                    to: Box::new(CType::Named("c_char".into())),
                }],
                variadic: false,
                returns: Some(CType::Named("usize".into())),
            },
            Function {
                name: "nothing".into(),
                parameters: Vec::new(),
                variadic: false,
                returns: None,
            },
        ]
    );
}

/// The reader's error for `source`.
#[track_caller]
fn refused(source: &str) -> String {
    let mut found = Declarations::default();
    declarations(&tokens_with_strings(source).unwrap(), "C", &mut found).unwrap_err()
}

#[test]
fn declarations_refuse_what_c_cannot_be_compared_with() {
    for (source, phrase) in [
        (
            "struct timespec { tv_sec: c_long }",
            "line 1: a struct in a declaration file is #[repr(C)]",
        ),
        (
            "#[repr(C, packed)]\nstruct timespec { tv_sec: c_long }",
            "line 2: a struct whose repr is not exactly C",
        ),
        (
            "#[repr(C)]\n#[repr(align(16))]\nstruct timespec { tv_sec: c_long }",
            "line 3: a struct whose repr is not exactly C",
        ),
        (
            "unsafe extern \"system\" { fn close(fd: c_int) -> c_int; }",
            "line 1: an extern block whose ABI is \"system\", not \"C\"",
        ),
        (
            "unsafe extern \"C\" { #[link_name = \"other\"] fn close(fd: c_int) -> c_int; }",
            "line 1: an attribute on a foreign function",
        ),
        (
            "use core::ffi::c_long as c_int;",
            "line 1: a renaming import",
        ),
    ] {
        let error = refused(source);
        assert!(error.starts_with(phrase), "{source}: {error}");
    }
}

const CORE_SHADOW: &str = "an item, import or generic parameter named `core`, under which \
                          `core::...` in this crate could name something other than the \
                          core crate (ADR 0005, point 6.7)";

#[test]
fn declarations_report_the_core_shadowing_rule_at_the_item() {
    assert_eq!(refused("\nmod core {}"), format!("line 2: {CORE_SHADOW}"));
}

#[test]
fn compiled_source_reports_the_core_shadowing_rule_at_the_item() {
    let file = std::path::Path::new("src").join("wrapper.rs");
    assert_eq!(
        super::compiled_source_problem(&file, "\nmod core {}"),
        Some(format!("{}:2: {CORE_SHADOW}", file.display()))
    );
}

#[test]
fn c11_compiler_supplies_the_shared_standard_flag() {
    let compiler = super::c11_compiler();
    assert_eq!(compiler.get_args().collect::<Vec<_>>(), ["-std=c11"]);
}

#[test]
fn c_source_asserts_layout_member_types_constants_and_function_types() {
    let source = c_source(
        "linux-clock",
        &[],
        &["time.h".into()],
        &[],
        &read(CLOCK),
        DataModel::Lp64,
    )
    .unwrap();
    for line in [
        "#include <time.h>",
        "_Static_assert(sizeof(struct timespec) == 16, \"linux-clock: sizeof(struct timespec)\");",
        "_Static_assert(_Alignof(struct timespec) == 8, \"linux-clock: _Alignof(struct timespec)\");",
        "_Static_assert(offsetof(struct timespec, tv_nsec) == 8, \"linux-clock: offsetof(struct timespec, tv_nsec)\");",
        "_Static_assert(_Generic(&((struct timespec *)0)->tv_sec, long *: 1), \"linux-clock: type of timespec.tv_sec\");",
        "_Static_assert(CLOCK_BOOTTIME == 7, \"linux-clock: CLOCK_BOOTTIME\");",
        "_Static_assert(NEGATIVE == -1, \"linux-clock: NEGATIVE\");",
        "_Static_assert(_Generic(&clock_gettime, int (*)(int, struct timespec *): 1), \"linux-clock: type of clock_gettime\");",
        "_Static_assert(_Generic(&syscall, long (*)(long, ...): 1), \"linux-clock: type of syscall\");",
        "_Static_assert(_Generic(&strlen, size_t (*)(const char *): 1), \"linux-clock: type of strlen\");",
        "_Static_assert(_Generic(&nothing, void (*)(void): 1), \"linux-clock: type of nothing\");",
    ] {
        assert!(
            source.lines().any(|found| found == line),
            "{line}\n{source}"
        );
    }
}

#[test]
fn read_constant_keeps_unsuffixed_decimal_admission() {
    use super::read_constant;

    let read = |value| {
        let tokens = tokens_with_strings(&format!("const VALUE: i32 = {value};")).unwrap();
        read_constant(&tokens, 0).map(|((_, value), _)| value)
    };
    assert_eq!(
        [
            read("046"),
            read("-0_46"),
            read("0x2e"),
            read("46i32"),
            read("_46")
        ],
        [
            Some("46".to_owned()),
            Some("-46".to_owned()),
            None,
            None,
            None
        ]
    );
}

#[test]
fn c_source_lays_out_padding_as_repr_c_does() {
    let found = read(
        "use core::ffi::{c_char, c_int, c_void};\n\
         #[repr(C)]\nstruct padded { a: c_char, b: c_int, c: c_char, d: *mut c_void }\n",
    );
    let source = c_source("row", &[], &[], &[], &found, DataModel::Lp64).unwrap();
    for line in [
        "_Static_assert(offsetof(struct padded, b) == 4, \"row: offsetof(struct padded, b)\");",
        "_Static_assert(offsetof(struct padded, c) == 8, \"row: offsetof(struct padded, c)\");",
        "_Static_assert(offsetof(struct padded, d) == 16, \"row: offsetof(struct padded, d)\");",
        "_Static_assert(sizeof(struct padded) == 24, \"row: sizeof(struct padded)\");",
    ] {
        assert!(
            source.lines().any(|found| found == line),
            "{line}\n{source}"
        );
    }
}

#[test]
fn c_source_takes_long_as_four_bytes_on_windows() {
    let source = c_source(
        "row",
        &[],
        &[],
        &[],
        &read("use core::ffi::c_long;\n#[repr(C)]\nstruct pair { a: c_long, b: c_long }\n"),
        DataModel::Llp64,
    )
    .unwrap();
    assert!(
        source.contains("_Static_assert(sizeof(struct pair) == 8,"),
        "{source}"
    );
}

#[test]
fn c_source_resolves_type_names_by_identity_not_spelling() {
    for (source, error) in [
        (
            "#[repr(C)]\nstruct odd { a: String }\n",
            "`String` is neither imported from core::ffi, a primitive integer, nor a struct or type alias of \
             the declaration files",
        ),
        (
            "#[repr(C)]\nstruct odd { a: c_long }\n",
            "`c_long` is neither imported from core::ffi, a primitive integer, nor a struct or type alias of \
             the declaration files",
        ),
        (
            "#[repr(C)]\nstruct odd { a: libc::c_long }\n",
            "`libc::c_long`: a type path other than core::ffi, whose identity this check \
             cannot prove",
        ),
    ] {
        assert_eq!(
            c_source("row", &[], &[], &[], &read(source), DataModel::Lp64),
            Err(error.to_owned()),
            "{source}"
        );
    }
    let written_out = read("#[repr(C)]\nstruct ok { a: core::ffi::c_long }\n");
    assert!(
        c_source("row", &[], &[], &[], &written_out, DataModel::Lp64)
            .unwrap()
            .contains("_Generic(&((struct ok *)0)->a, long *: 1)")
    );
}

const RLIMIT: &str = "use core::ffi::c_int;\n\
                      pub(super) type rlim_t = u64;\n\
                      #[repr(C)]\n\
                      pub(super) struct rlimit {\n pub(super) rlim_cur: rlim_t,\n pub(super) rlim_max: rlim_t,\n}\n\
                      pub(super) const RLIMIT_CORE: c_int = 4;\n\
                      unsafe extern \"C\" {\n\
                      pub(super) fn setrlimit(resource: c_int, rlim: *const rlimit) -> c_int;\n}\n";

#[test]
fn declarations_read_a_type_alias_of_a_scalar() {
    let found = read(RLIMIT);
    assert_eq!(
        found.aliases,
        [("rlim_t".to_owned(), CType::Named("u64".into()))]
    );
    assert_eq!(
        found.structs,
        [Struct {
            name: "rlimit".into(),
            fields: vec![
                ("rlim_cur".into(), CType::Named("rlim_t".into())),
                ("rlim_max".into(), CType::Named("rlim_t".into())),
            ],
        }]
    );
}

#[test]
fn declarations_refuse_an_alias_of_anything_but_a_scalar() {
    for source in [
        "type handle = *mut c_void;",
        "type stamp = timespec;",
        "type pair = (u8, u8);",
    ] {
        assert_eq!(
            refused(source),
            "line 1: a type alias that is not `NAME = <C scalar>;`",
            "{source}"
        );
    }
}

#[test]
fn c_source_reads_an_alias_of_a_core_ffi_type_by_its_identity() {
    let unsigned = c_source(
        "row",
        &[],
        &[],
        &[],
        &read("type rlim_t = core::ffi::c_ulong;"),
        DataModel::Lp64,
    )
    .unwrap();
    assert!(
        unsigned
            .lines()
            .any(|line| line == "_Static_assert((rlim_t)-1 > 0, \"row: rlim_t is unsigned\");"),
        "{unsigned}"
    );
    let not_imported = c_source(
        "row",
        &[],
        &[],
        &[],
        &read("type rlim_t = c_ulong;"),
        DataModel::Lp64,
    );
    assert_eq!(
        not_imported.unwrap_err(),
        "`c_ulong` is neither imported from core::ffi, a primitive integer, nor a struct or type \
         alias of the declaration files"
    );
}

#[test]
fn c_source_names_an_alias_by_its_c_typedef_and_asserts_its_size_alignment_and_sign() {
    let source = c_source(
        "unix-nodump",
        &[],
        &["sys/resource.h".into()],
        &[],
        &read(RLIMIT),
        DataModel::Lp64,
    )
    .unwrap();
    for line in [
        "_Static_assert(sizeof(rlim_t) == 8, \"unix-nodump: sizeof(rlim_t)\");",
        "_Static_assert(_Alignof(rlim_t) == 8, \"unix-nodump: _Alignof(rlim_t)\");",
        "_Static_assert((rlim_t)-1 > 0, \"unix-nodump: rlim_t is unsigned\");",
        "_Static_assert(sizeof(struct rlimit) == 16, \"unix-nodump: sizeof(struct rlimit)\");",
        "_Static_assert(_Generic(&((struct rlimit *)0)->rlim_max, rlim_t *: 1), \"unix-nodump: type of rlimit.rlim_max\");",
        "_Static_assert(_Generic(&setrlimit, int (*)(int, const struct rlimit *): 1), \"unix-nodump: type of setrlimit\");",
    ] {
        assert!(
            source.lines().any(|found| found == line),
            "{line}\n{source}"
        );
    }
}

#[test]
fn c_source_asserts_a_signed_alias_is_signed() {
    let source = c_source(
        "row",
        &[],
        &[],
        &[],
        &read("type ssize_t = isize;"),
        DataModel::Lp64,
    )
    .unwrap();
    assert!(
        source
            .lines()
            .any(|line| line == "_Static_assert((ssize_t)-1 < 0, \"row: ssize_t is signed\");"),
        "{source}"
    );
}

#[test]
fn c_source_asks_for_the_posix_prototypes_not_the_gnu_ones() {
    // Under _GNU_SOURCE glibc declares setrlimit's resource as an enum,
    // whose compatible type is not `int`; POSIX and musl declare `int`.
    let source = c_source(
        "row",
        &[],
        &[],
        &[],
        &Declarations::default(),
        DataModel::Lp64,
    )
    .unwrap();
    assert!(source.contains("#define _DEFAULT_SOURCE 1\n"), "{source}");
    assert!(!source.contains("_GNU_SOURCE"), "{source}");
}

#[test]
fn c_source_defines_a_row_s_feature_macros_before_any_include() {
    // glibc and musl declare `struct ucred` only under _GNU_SOURCE.
    let source = c_source(
        "linux-peercred",
        &["_GNU_SOURCE".to_owned()],
        &["sys/socket.h".to_owned()],
        &[],
        &Declarations::default(),
        DataModel::Lp64,
    )
    .unwrap();
    let define = source.find("#define _GNU_SOURCE 1\n").expect(&source);
    assert!(define < source.find("#include").unwrap(), "{source}");
}

#[test]
fn c_source_asserts_a_constant_named_by_an_expression_against_that_expression() {
    // CMSG_LEN and CMSG_SPACE are macros: a constant can only be compared
    // with what the macro gives, by the expression sites.json maps it to.
    let source = c_source(
        "linux-fdpass",
        &[],
        &["sys/socket.h".to_owned()],
        &[(
            "CMSG_LEN_ONE".to_owned(),
            "CMSG_LEN(sizeof(int))".to_owned(),
        )],
        &read("const CMSG_LEN_ONE: usize = 20;\nconst SOL_SOCKET: c_int = 1;"),
        DataModel::Lp64,
    )
    .unwrap();
    for line in [
        "_Static_assert((CMSG_LEN(sizeof(int))) == 20, \"linux-fdpass: CMSG_LEN_ONE\");",
        "_Static_assert(SOL_SOCKET == 1, \"linux-fdpass: SOL_SOCKET\");",
    ] {
        assert!(
            source.lines().any(|found| found == line),
            "{line}\n{source}"
        );
    }
}

#[test]
fn c_source_refuses_an_expression_for_no_constant() {
    let error = c_source(
        "row",
        &[],
        &[],
        &[("MISSING".to_owned(), "sizeof(int)".to_owned())],
        &read("const PRESENT: c_int = 1;"),
        DataModel::Lp64,
    )
    .unwrap_err();
    assert_eq!(
        error,
        "sites.json maps `MISSING` to a C expression, but the declarations hold no such constant"
    );
}

#[test]
fn declarations_refuse_a_type_alias_named_as_a_scalar() {
    for source in ["type c_long = u32;", "type u32 = u64;", "type c_void = u8;"] {
        assert_eq!(
            refused(source),
            "line 1: a type alias named as a scalar, under which a name would not mean what it \
             says",
            "{source}"
        );
    }
}

#[test]
fn canonical_resolves_each_file_by_its_own_imports() {
    let none = |name: &str| Err(format!("`{name}` unbound"));
    let row_s = |name: &str| {
        if name == "s" {
            Ok(())
        } else {
            Err(format!("`{name}` unbound"))
        }
    };
    let importing = read("use core::ffi::c_long;\nconst A: c_long = 1;\n");
    assert!(canonical(&importing, &none).is_ok());
    let using = read("#[repr(C)]\nstruct s { a: c_long }\n");
    assert_eq!(
        canonical(&using, &row_s).map(|found| found.structs.len()),
        Err("`c_long` unbound".to_owned())
    );
    let mut imported = read("use core::ffi::c_long;\n#[repr(C)]\nstruct s { a: c_long }\n");
    imported = canonical(&imported, &row_s).unwrap();
    assert_eq!(
        imported.structs.first().map(|item| item.fields.clone()),
        Some(vec![("a".into(), CType::Named("core::ffi::c_long".into()))])
    );
}

#[test]
fn declarations_read_imports_of_the_shipped_shapes_with_their_gates() {
    let found = read(
        "use core::{ffi::c_int};\nuse std::io;\nuse super::{iovec, socklen_t};\n\
         #[cfg(target_env = \"gnu\")]\npub(super) use gnu::{cmsghdr, msghdr};\n\
         #[cfg(target_arch = \"x86_64\")]\npub(super) use x86_64::SYS_getrandom;\n\
         #[cfg(not(miri))]\npub(super) use foreign::recvmsg;\n\
         #[cfg(miri)]\npub(super) use stand_in::recvmsg;\n",
    );
    assert_eq!(found.ffi_names, ["c_int".to_owned()]);
    let gates: Vec<(String, super::Gate)> = found
        .imports
        .iter()
        .map(|import| (import.path.join("::"), import.gate.clone()))
        .collect();
    assert_eq!(
        gates,
        [
            ("core::ffi::c_int".to_owned(), super::Gate::Always),
            ("std::io".to_owned(), super::Gate::Always),
            ("super::iovec".to_owned(), super::Gate::Always),
            ("super::socklen_t".to_owned(), super::Gate::Always),
            ("gnu::cmsghdr".to_owned(), super::Gate::Env("gnu".into())),
            ("gnu::msghdr".to_owned(), super::Gate::Env("gnu".into())),
            (
                "x86_64::SYS_getrandom".to_owned(),
                super::Gate::Arch("x86_64".into())
            ),
            ("foreign::recvmsg".to_owned(), super::Gate::Miri(false)),
            ("stand_in::recvmsg".to_owned(), super::Gate::Miri(true)),
        ]
    );
    let env = super::Gate::Env("musl".into());
    assert!(env.in_effect("aarch64-unknown-linux-musl"));
    assert!(!env.in_effect("aarch64-unknown-linux-gnu"));
    assert!(super::Gate::Arch("x86_64".into()).in_effect("x86_64-unknown-linux-musl"));
    assert!(!super::Gate::Miri(true).in_effect("x86_64-unknown-linux-gnu"));
}

#[test]
fn declarations_refuse_imports_whose_binding_is_not_established_structurally() {
    for (source, says) in [
        ("use super::*;\n", "a glob import"),
        ("use super::{a, b\n", "cannot read"),
        ("fn f() { use super::msghdr; }\n", "not at file scope"),
        (
            "mod inner {\n    pub(super) use super::msghdr;\n}\n",
            "an inline module",
        ),
        ("use crate::elsewhere::msghdr;\n", "a path (crate::"),
        ("use self::inner::msghdr;\n", "a path (crate::"),
        ("use gnu::msghdr;\n", "a path (crate::"),
        (
            "#[cfg(unix)]\nuse super::msghdr;\n",
            "an import under #[cfg(unix)]",
        ),
        (
            "#[cfg(target_env = \"gnu\")]\npub(super) use musl::msghdr;\n",
            "an import under #[cfg(target_env=\"gnu\")]",
        ),
        (
            "#[cfg(target_env = \"gnu\")]\n#[allow(unused)]\npub(super) use gnu::msghdr;\n",
            "attributes this check does not read",
        ),
    ] {
        let error = refused(source);
        assert!(error.contains(says), "{source}: {error}");
    }
}

/// A row `row` whose declaration files are `files` (a path under
/// `src/row/`, text), all read by the compiler unless listed in `unread`:
/// what `row_declarations` makes of them.
fn row_of(
    name: &str,
    files: &[(&str, &str)],
    unread: &[&str],
    target: &str,
) -> Result<Declarations, String> {
    let root = crate::fixture::test_dir(&format!("abi-row-{name}")).unwrap();
    let mut read = std::collections::BTreeSet::new();
    for (path, text) in files {
        let file = std::path::Path::new("src").join("row").join(path);
        std::fs::create_dir_all(root.join(&file).parent().unwrap()).unwrap();
        std::fs::write(root.join(&file), text).unwrap();
        if !unread.contains(path) {
            read.insert(file);
        }
    }
    let found = super::read_row_declarations(&root, "row", &read, target).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    found
}

/// The row's own `msghdr`, declared in each C library's file and
/// re-exported by `abi.rs` under that library's cfg, as the shipped rows
/// write it.
const ABI: &str = "use core::ffi::c_int;\n\
                   #[cfg(target_env = \"gnu\")]\npub(super) use gnu::msghdr;\n\
                   #[cfg(target_env = \"musl\")]\npub(super) use musl::msghdr;\n";
const GNU: &str = "use core::ffi::c_int;\n#[repr(C)]\npub(crate) struct msghdr { a: c_int }\n";
const FOREIGN: &str = "use core::ffi::c_int;\nuse super::msghdr;\n\
                       unsafe extern \"C\" {\n    fn recvmsg(m: *mut msghdr) -> c_int;\n}\n";
const GLIBC: &str = "aarch64-unknown-linux-gnu";
const MUSL: &str = "aarch64-unknown-linux-musl";

/// The diagnostic prefix for `file` under `src/row/`, built as
/// `row_declarations` builds it.
fn at_file(file: &str) -> String {
    let path = std::path::Path::new("src").join("row").join(file);
    format!("{}: ", path.display())
}

#[test]
fn row_file_domains_select_declarations_and_identifiers_by_identity() {
    let root = crate::fixture::test_dir("abi-row-domains").unwrap();
    let mut read = std::collections::BTreeSet::new();
    for (path, source) in [
        ("src/row/abi.rs", "const DECLARED: u8 = 1;"),
        ("src/row.rs", "const WRAPPER: u8 = 2;"),
        ("src/row_extra/abi.rs", "const DISTRACTOR: u8 = 3;"),
    ] {
        let file = std::path::PathBuf::from(path);
        crate::fixture::write_file(&root.join(&file), source).unwrap();
        read.insert(file);
    }
    let declarations = super::read_row_declarations(&root, "row", &read, GLIBC);
    let identifiers = super::row_identifiers(&root, "row", &read);
    crate::fixture::remove_dir(&root).unwrap();

    let declared: Vec<_> = declarations
        .unwrap()
        .unwrap()
        .constants
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        (declared, identifiers.unwrap().unwrap()),
        (
            vec!["DECLARED".to_owned()],
            ["1", "2", "DECLARED", "WRAPPER", "const", "u8"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
        )
    );
}

#[test]
fn row_declarations_follow_each_import_to_the_row_s_own_declaration() {
    for (target, unread) in [(GLIBC, "abi/musl.rs"), (MUSL, "abi/gnu.rs")] {
        let found = row_of(
            "clean",
            &[
                ("abi.rs", ABI),
                ("abi/gnu.rs", GNU),
                ("abi/musl.rs", GNU),
                ("abi/foreign.rs", FOREIGN),
            ],
            &[unread],
            target,
        )
        .unwrap();
        assert_eq!(found.functions.len(), 1, "{target}");
        assert_eq!(found.structs.len(), 1, "{target}");
    }
}

#[test]
fn row_declarations_decide_which_re_export_is_in_effect_from_the_target() {
    // Only the musl re-export, on a glibc target, with musl's file
    // compiled: the re-export is not in effect, so the name is unbound,
    // though its destination file was read.
    let musl_only = "use core::ffi::c_int;\n\
                     #[cfg(target_env = \"musl\")]\npub(super) use musl::msghdr;\n";
    let error = row_of(
        "inactive",
        &[
            ("abi.rs", musl_only),
            ("abi/musl.rs", GNU),
            ("abi/foreign.rs", FOREIGN),
        ],
        &[],
        GLIBC,
    )
    .unwrap_err();
    let prefix = at_file("abi/foreign.rs");
    assert!(error.starts_with(&prefix), "{error}");
    assert!(error.contains("`msghdr` is neither imported"), "{error}");
    // In effect, but its file was not read: refused, not skipped.
    let error = row_of(
        "unread",
        &[
            ("abi.rs", ABI),
            ("abi/gnu.rs", GNU),
            ("abi/foreign.rs", FOREIGN),
        ],
        &["abi/gnu.rs"],
        GLIBC,
    )
    .unwrap_err();
    assert!(
        error.contains("outside the row's declaration files"),
        "{error}"
    );
}

#[test]
fn row_declarations_refuse_a_same_named_type_imported_from_elsewhere() {
    // The row's msghdr is still declared, but the foreign function's file
    // takes its msghdr from another module, or from none.
    for (name, import, says) in [
        ("crate", "use crate::elsewhere::msghdr;", "a path (crate::"),
        (
            "std",
            "use std::ffi::msghdr;",
            "`msghdr` is imported from std::ffi::msghdr",
        ),
        ("unimported", "", "`msghdr` is neither imported"),
        (
            "twice",
            "use super::msghdr;\nuse super::{msghdr};",
            "more than one import",
        ),
    ] {
        let foreign = format!(
            "use core::ffi::c_int;\n{import}\n\
             unsafe extern \"C\" {{\n    fn recvmsg(m: *mut msghdr) -> c_int;\n}}\n"
        );
        let error = row_of(
            name,
            &[
                ("abi.rs", ABI),
                ("abi/gnu.rs", GNU),
                ("abi/musl.rs", GNU),
                ("abi/foreign.rs", &foreign),
            ],
            &["abi/musl.rs"],
            GLIBC,
        )
        .unwrap_err();
        assert!(
            error.starts_with(&at_file("abi/foreign.rs")),
            "{name}: {error}"
        );
        assert!(error.contains(says), "{name}: {error}");
    }
}

#[test]
fn fact_differences_name_each_recorded_fact_not_declared_and_each_declared_not_recorded() {
    let found = read("use core::ffi::c_int;\nconst EINTR: c_int = 4;\ntype rlim_t = u64;\n");
    let structs = ["timespec".to_owned()];
    let constants = ["EINTR".to_owned(), "SYS_getrandom".to_owned()];
    let recorded = |aliases| Recorded {
        structs: &structs,
        constants: &constants,
        aliases,
    };
    let rlim = ["rlim_t".to_owned()];
    assert_eq!(
        fact_differences(recorded(&rlim), &found),
        (vec!["timespec".into(), "SYS_getrandom".into()], Vec::new())
    );
    // An alias declared but not recorded, and one recorded but not
    // declared.
    assert_eq!(
        fact_differences(recorded(&[]), &found),
        (
            vec!["timespec".into(), "SYS_getrandom".into()],
            vec!["rlim_t".into()]
        )
    );
    let socklen = ["rlim_t".to_owned(), "socklen_t".to_owned()];
    assert_eq!(
        fact_differences(recorded(&socklen), &found).0,
        ["timespec", "SYS_getrandom", "socklen_t"]
    );
}

#[test]
fn identity_names_the_architecture_and_c_library_of_the_target() {
    let musl = identity("aarch64-unknown-linux-musl");
    assert!(musl.contains("#if !defined(__aarch64__)"), "{musl}");
    assert!(
        musl.contains("#if defined(__GLIBC__) || !defined(__DEFINED_ssize_t)"),
        "{musl}"
    );
    let gnu = identity("x86_64-unknown-linux-gnu");
    assert!(gnu.contains("#if !defined(__x86_64__)"), "{gnu}");
    assert!(gnu.contains("#if !defined(__GLIBC__)"), "{gnu}");
}

#[test]
fn constants_are_emitted_as_normalized_decimal_values() {
    let found = read(
        "const LEADING: c_int = 046;\nconst SPLIT: c_int = 0_1_0;\nconst NEG: c_int = -007;\n",
    );
    assert_eq!(
        found.constants,
        [
            ("LEADING".to_owned(), "46".to_owned()),
            ("SPLIT".to_owned(), "10".to_owned()),
            ("NEG".to_owned(), "-7".to_owned()),
        ]
    );
}

#[test]
fn object_macros_reads_the_preprocessor_s_definitions() {
    let dump = "#define EINTR 4\n#define _GNU_SOURCE 1\n#define FD_SET(fd, set) x\n\
                #define __x86_64__ 1\n";
    let found = object_macros(dump);
    assert!(found.contains("EINTR") && found.contains("__x86_64__"));
    assert!(!found.contains("FD_SET"));
}

#[test]
fn required_constants_are_the_c_macros_the_row_s_code_names() {
    let macros =
        object_macros("#define EINTR 4\n#define EPERM 1\n#define unix 1\n#define errno x\n");
    // EINTR is used by the code and is a C macro; FLAGS is used but is no
    // C macro; unix and errno have no upper-case letter, so a Rust `cfg`
    // word or a variable is never taken for one.
    let used = ["EINTR", "FLAGS", "unix", "errno", "c_int"];
    assert_eq!(required_constants(used.iter().copied(), &macros), ["EINTR"]);
}

#[test]
fn the_macro_scan_reads_every_definition_the_assertions_read_and_gnu_s() {
    let headers = ["time.h".to_owned()];
    for defines in [vec![], vec!["_GNU_SOURCE".to_owned()]] {
        let start = preamble("linux-clock", &defines, &headers, DataModel::Lp64);
        assert!(start.contains("#define _DEFAULT_SOURCE 1\n"));
        let source = c_source(
            "linux-clock",
            &defines,
            &headers,
            &[],
            &read(CLOCK),
            DataModel::Lp64,
        )
        .unwrap();
        assert!(source.starts_with(&start));
        // The scan's preamble holds every line of the assertions' and
        // defines `_GNU_SOURCE` once, so the macros the assertions see are
        // among those the scan sees.
        let scanned = preamble(
            "linux-clock",
            &scan_defines(&defines),
            &headers,
            DataModel::Lp64,
        );
        assert!(
            start
                .lines()
                .all(|line| scanned.lines().any(|seen| seen == line)),
            "{scanned}"
        );
        assert_eq!(
            scanned
                .lines()
                .filter(|line| *line == "#define _GNU_SOURCE 1")
                .count(),
            1,
            "{scanned}"
        );
    }
}

/// A crate directory holding `src/<module>.rs` with `text`, the files the
/// compiler read for the row, and the directory for the generated C.
fn row_files(
    name: &str,
    module: &str,
    text: &str,
) -> (
    std::path::PathBuf,
    std::collections::BTreeSet<std::path::PathBuf>,
) {
    let root = crate::fixture::test_dir(&format!("abi-{name}")).unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    let file = std::path::Path::new("src").join(format!("{module}.rs"));
    std::fs::write(root.join(&file), text).unwrap();
    (root, [file].into_iter().collect())
}

/// A row's code with these `headers` and `defines`, and no recorded facts.
#[cfg(target_os = "linux")]
fn row_code(module: &str, headers: &[&str], defines: &[&str]) -> crate::os::inventory::Code {
    crate::os::inventory::Code {
        module: module.to_owned(),
        headers: headers.iter().map(|header| (*header).to_owned()).collect(),
        defines: defines.iter().map(|define| (*define).to_owned()).collect(),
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

/// A row whose code names `O_PATH`, which glibc's `<fcntl.h>` defines only
/// under `_GNU_SOURCE`, and declares nothing: the fact is missing whether or
/// not the row opts in to `_GNU_SOURCE` itself.
#[cfg(target_os = "linux")]
#[test]
fn fact_problem_finds_a_gnu_only_macro_the_code_names_with_or_without_the_row_s_opt_in() {
    let (root, compiled) = row_files("gnu-macro", "row", "const PATH: c_int = O_PATH;\n");
    for defines in [&[][..], &["_GNU_SOURCE"][..]] {
        let code = row_code("row", &["fcntl.h"], defines);
        let found = super::fact_problem(
            "row",
            &code,
            &Declarations::default(),
            &root,
            &compiled,
            "aarch64-unknown-linux-gnu",
            &root,
        )
        .unwrap();
        assert!(
            found.as_deref().is_some_and(
                |problem| problem.starts_with("the row's code names O_PATH, a C macro")
            ),
            "{defines:?}: {found:?}"
        );
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// `CLOCK_BOOTTIME`, which glibc's `<time.h>` defines under
/// `_DEFAULT_SOURCE`: the scan requires it of a row that names it, and the
/// assertions' preamble, without `_GNU_SOURCE`, compiles the assertion of
/// its value.
#[cfg(target_os = "linux")]
#[test]
fn clock_boottime_is_a_required_fact_and_asserted_under_the_default_source() {
    let (root, compiled) = row_files("boottime", "clock", "const BOOT: c_int = CLOCK_BOOTTIME;\n");
    let code = row_code("clock", &["time.h"], &[]);
    let found = super::fact_problem(
        "clock",
        &code,
        &Declarations::default(),
        &root,
        &compiled,
        "aarch64-unknown-linux-gnu",
        &root,
    )
    .unwrap();
    assert!(
        found.as_deref().is_some_and(
            |problem| problem.starts_with("the row's code names CLOCK_BOOTTIME, a C macro")
        ),
        "{found:?}"
    );
    let declared = read("use core::ffi::c_int;\nconst CLOCK_BOOTTIME: c_int = 7;\n");
    let source = c_source(
        "clock",
        &[],
        &["time.h".to_owned()],
        &[],
        &declared,
        DataModel::Lp64,
    )
    .unwrap();
    assert!(!source.contains("_GNU_SOURCE"), "{source}");
    assert_eq!(
        super::compile(&source, &root.join("boottime.c")).unwrap(),
        Ok(())
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn c_source_asserts_an_array_member_by_its_element_type_and_count() {
    let found = read(
        "use core::ffi::{c_char, c_ushort};\n\
         #[repr(C)]\nstruct in6_addr { s6_addr32: [u32; 4] }\n\
         #[repr(C)]\nstruct sockaddr { sa_family: c_ushort, sa_data: [c_char; 14] }\n\
         #[repr(C)]\nstruct holder { family: c_ushort, address: in6_addr }\n",
    );
    let source = c_source("row", &[], &[], &[], &found, DataModel::Lp64).unwrap();
    for line in [
        "_Static_assert(sizeof(struct in6_addr) == 16, \"row: sizeof(struct in6_addr)\");",
        "_Static_assert(_Alignof(struct in6_addr) == 4, \"row: _Alignof(struct in6_addr)\");",
        "_Static_assert(_Generic(&((struct in6_addr *)0)->s6_addr32, uint32_t (*)[4]: 1), \"row: type of in6_addr.s6_addr32\");",
        "_Static_assert(sizeof(struct sockaddr) == 16, \"row: sizeof(struct sockaddr)\");",
        "_Static_assert(offsetof(struct sockaddr, sa_data) == 2, \"row: offsetof(struct sockaddr, sa_data)\");",
        "_Static_assert(_Generic(&((struct sockaddr *)0)->sa_data, char (*)[14]: 1), \"row: type of sockaddr.sa_data\");",
        "_Static_assert(offsetof(struct holder, address) == 4, \"row: offsetof(struct holder, address)\");",
        "_Static_assert(sizeof(struct holder) == 20, \"row: sizeof(struct holder)\");",
    ] {
        assert!(
            source.lines().any(|found| found == line),
            "{line}\n{source}"
        );
    }
}

/// The tail every case below approves: `s`'s `_opaque`, two `c_int`s
/// after `a`.
const TAIL: OpaqueTail = OpaqueTail {
    row: "row",
    structure: "s",
    field: "_opaque",
    after: "a",
    element: "c_int",
    count: 2,
};

/// The declarations of `source`, with `tails` the opaque tails xtask's
/// allowlist approves for its row.
fn read_with_opaque(source: &str, tails: &[OpaqueTail]) -> Declarations {
    let mut found = read(source);
    found.opaque = tails.to_vec();
    found
}

#[test]
fn c_source_binds_an_opaque_tail_by_where_the_c_member_before_it_ends_and_its_length() {
    let tail = OpaqueTail {
        structure: "statvfs",
        field: "_opaque_tail",
        after: "f_namemax",
        count: 6,
        ..TAIL
    };
    let found = read_with_opaque(
        "use core::ffi::{c_int, c_ulong};\n\
         #[repr(C)]\nstruct statvfs { f_bsize: c_ulong, f_namemax: c_ulong, _opaque_tail: [c_int; 6] }\n",
        &[tail],
    );
    let source = c_source("row", &[], &[], &[], &found, DataModel::Lp64).unwrap();
    for line in [
        "_Static_assert(sizeof(struct statvfs) == 40, \"row: sizeof(struct statvfs)\");",
        "_Static_assert(offsetof(struct statvfs, f_namemax) == 8, \"row: offsetof(struct statvfs, f_namemax)\");",
        "_Static_assert(offsetof(struct statvfs, f_namemax) + sizeof(((struct statvfs *)0)->f_namemax) == 16, \"row: the start of statvfs's opaque tail\");",
        "_Static_assert(sizeof(struct statvfs) - 16 == 24, \"row: the length of statvfs's opaque tail\");",
    ] {
        assert!(
            source.lines().any(|found| found == line),
            "{line}\n{source}"
        );
    }
    assert!(!source.contains("_opaque_tail"), "{source}");
}

#[test]
fn c_source_refuses_an_opaque_field_the_allowlist_does_not_approve_as_written() {
    let approved = "use core::ffi::{c_int, c_ulong};\n#[repr(C)]\nstruct s { b: c_ulong, a: c_ulong, _opaque: [c_int; 2] }\n";
    for (source, tails, error) in [
        (
            // A live member renamed opaque, which the allowlist does not name.
            approved,
            &[][..],
            "struct s: `_opaque` is opaque, but xtask's allowlist of opaque tails does not approve it",
        ),
        (
            // The member before the tail removed and the tail grown over it:
            // size, alignment and the other offsets unchanged.
            "use core::ffi::{c_int, c_ulong};\n#[repr(C)]\nstruct s { b: c_ulong, _opaque: [c_int; 4] }\n",
            &[TAIL][..],
            "struct s: the opaque tail `_opaque` is the last field, after `a`, and 2 of c_int, as xtask's allowlist approves it",
        ),
        (
            "use core::ffi::{c_int, c_ulong};\n#[repr(C)]\nstruct s { b: c_ulong, a: c_ulong, _opaque: [c_int; 3] }\n",
            &[TAIL][..],
            "struct s: the opaque tail `_opaque` is the last field, after `a`, and 2 of c_int, as xtask's allowlist approves it",
        ),
        (
            "use core::ffi::{c_uint, c_ulong};\n#[repr(C)]\nstruct s { b: c_ulong, a: c_ulong, _opaque: [c_uint; 2] }\n",
            &[TAIL][..],
            "struct s: the opaque tail `_opaque` is the last field, after `a`, and 2 of c_int, as xtask's allowlist approves it",
        ),
        (
            "use core::ffi::{c_int, c_ulong};\n#[repr(C)]\nstruct s { _opaque: [c_int; 2], a: c_ulong }\n",
            &[TAIL][..],
            "struct s: the opaque tail `_opaque` is the last field, after `a`, and 2 of c_int, as xtask's allowlist approves it",
        ),
        (
            // A struct whose every member is opaque checks no member.
            "use core::ffi::c_int;\n#[repr(C)]\nstruct s { _opaque: [c_int; 2] }\n",
            &[TAIL][..],
            "struct s: every member is opaque, so no member would be checked",
        ),
        (
            approved,
            &[
                TAIL,
                OpaqueTail {
                    structure: "t",
                    ..TAIL
                },
            ][..],
            "xtask's allowlist approves the opaque tail `t._opaque`, which the declarations do not hold",
        ),
    ] {
        assert_eq!(
            c_source(
                "row",
                &[],
                &[],
                &[],
                &read_with_opaque(source, tails),
                DataModel::Lp64
            )
            .unwrap_err(),
            error
        );
    }
}

#[test]
fn the_allowlist_approves_only_statvfs_s_tail_after_f_namemax() {
    assert_eq!(
        OPAQUE_TAILS,
        [OpaqueTail {
            row: "linux-statvfs",
            structure: "statvfs",
            field: "_opaque_tail",
            after: "f_namemax",
            element: "c_int",
            count: 6,
        }]
    );
}

#[test]
fn declarations_refuse_an_opaque_field_others_can_reach() {
    assert_eq!(
        refused(
            "use core::ffi::c_int;\n#[repr(C)]\nstruct s { a: c_int, pub(super) _opaque: [c_int; 2] }\n"
        ),
        "line 3: an opaque field is private, so no code outside its struct's module reads it"
    );
}

#[test]
fn c_source_refuses_an_array_parameter_and_a_zero_length_array() {
    let parameter = read(
        "use core::ffi::c_int;\n\
         unsafe extern \"C\" { fn f(a: [c_int; 2]) -> c_int; }\n",
    );
    assert_eq!(
        c_source("row", &[], &[], &[], &parameter, DataModel::Lp64).unwrap_err(),
        "an array is a struct member only, never a parameter or return type"
    );
    let empty = read("use core::ffi::c_int;\n#[repr(C)]\nstruct s { a: c_int, b: [c_int; 0] }\n");
    assert_eq!(
        c_source("row", &[], &[], &[], &empty, DataModel::Lp64).unwrap_err(),
        "an array of no elements, which C11 does not allow"
    );
}

fn checked_inventory() -> crate::os::inventory::Inventory {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    crate::os::read_inventory(&root, &root.join("crates/ironafs-os"))
        .unwrap()
        .unwrap()
}

#[test]
fn invalid_inventory_writes_no_abi_or_build_input() {
    let root = crate::fixture::test_dir("abi-invalid-inventory").unwrap();
    let mut fixture = crate::fixture::Fixture::default();
    fixture.add_crate("ironafs-os", &[]);
    let manifest = fixture.write(&root).unwrap();
    let workspace_root = manifest.parent().unwrap();
    let target = "aarch64-unknown-linux-gnu";
    let mut tested = 0;
    let live = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (index, case) in crate::os::inventory::fixtures::cases(&live)
        .unwrap()
        .into_iter()
        .enumerate()
    {
        if case.expected.is_empty() {
            continue;
        }
        tested += 1;
        case.pair.write(workspace_root).unwrap();
        let workspace = crate::metadata::load(Some(&manifest), &[]).unwrap();
        let proof = root.join(format!("proof-{index}"));
        std::fs::create_dir(&proof).unwrap();
        let mut output = Vec::new();
        let result = super::check_target(
            &workspace,
            target,
            super::Mode::Complete,
            &proof,
            &mut output,
        );
        let crate::Error::Rules { check, violations } = result.unwrap_err() else {
            panic!("{}: expected a rule refusal", case.name);
        };
        assert_eq!(check, super::CHECK, "{}", case.name);
        assert_eq!(violations, case.expected, "{}", case.name);
        assert!(output.is_empty(), "{}", case.name);
        assert_eq!(
            std::fs::read_dir(&proof).unwrap().count(),
            0,
            "{}",
            case.name
        );
        assert!(
            !workspace.target_dir.join(super::BUILD_DIR).exists(),
            "{}",
            case.name
        );
    }
    assert!(tested > 0);
    crate::fixture::remove_dir(&root).unwrap();
}

#[test]
fn wholly_approved_fdpass_supplies_no_selection_or_qualified_probe() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = crate::fixture::test_dir("abi-staged-fdpass").unwrap();
    let mut fixture = crate::fixture::Fixture::default();
    fixture.add_crate("ironafs-os", &[]);
    let manifest = fixture.write(&root).unwrap();
    let workspace = crate::metadata::load(Some(&manifest), &[]).unwrap();
    let pair = crate::os::inventory::fixtures::staged_fdpass(&source).unwrap();
    pair.write(&workspace.root).unwrap();
    let inventory =
        super::read_inventory(&workspace, &workspace.root.join("crates/ironafs-os")).unwrap();
    let row = inventory.rows.first().unwrap();
    assert_eq!(row.id, "linux-fdpass");
    assert_eq!(
        row.approved_headers.as_deref().unwrap(),
        ["sys/socket.h", "sys/uio.h"]
    );
    assert!(row.columns[0].contains("`withheld(linux_musl, sheet14)`"));
    assert!(row.columns[1].contains("`qualified_abi_name(SCM_PIDFD, sheet14)`"));
    assert!(row.code.is_none());
    assert!(!super::withheld_on_musl(row));
    for target in crate::os::ALLOWLIST {
        assert_eq!(super::rows_to_prove(&inventory, target), [] as [&str; 0]);
    }
    let target = "aarch64-unknown-linux-musl";
    let proof = root.join("proof");
    std::fs::create_dir(&proof).unwrap();
    let mut output = Vec::new();
    let error = super::check_target(
        &workspace,
        target,
        super::Mode::Complete,
        &proof,
        &mut output,
    )
    .unwrap_err();
    let crate::Error::Unverified { check, reasons } = error else {
        panic!("expected that an empty selection proves nothing");
    };
    assert_eq!(check, super::CHECK);
    assert_eq!(
        reasons,
        [format!(
            "no row with a foreign item is implemented on {target}, so this run proves nothing"
        )]
    );
    assert_eq!(
        super::prove_withheld(row, target, &proof).unwrap(),
        super::Proof::Failed("linux-fdpass: no C headers recorded for the withheld row".to_owned(),)
    );
    assert_eq!(output, [] as [u8; 0]);
    assert_eq!(std::fs::read_dir(&proof).unwrap().count(), 0);
    assert!(!workspace.target_dir.join(super::BUILD_DIR).exists());
    crate::fixture::remove_dir(&root).unwrap();
}

#[test]
fn linux_random_and_fdpass_preambles_keep_their_checked_c_inputs() {
    let inventory = checked_inventory();
    let fdpass = inventory
        .rows
        .iter()
        .find(|row| row.id == "linux-fdpass")
        .unwrap();
    let code = fdpass.code.as_ref().unwrap();
    assert_eq!(code.qualified, ["SCM_PIDFD"]);
    assert!(super::withheld_on_musl(fdpass));
    let baseline = super::qualified::baseline(
        fdpass,
        code,
        "aarch64-unknown-linux-musl",
        super::Mode::Complete,
    )
    .unwrap();
    assert!(baseline.starts_with(concat!(
        "/* Generated by `cargo xtask check-abi` for ironafs-os site linux-fdpass; never linked. */\n",
        "#define _GNU_SOURCE 1\n#define _DEFAULT_SOURCE 1\n#define _DARWIN_C_SOURCE 1\n",
        "#include <stddef.h>\n#include <stdint.h>\n#include <sys/types.h>\n",
        "#include <sys/socket.h>\n#include <sys/uio.h>\n",
    )));
    let random = inventory
        .rows
        .iter()
        .find(|row| row.id == "linux-random")
        .unwrap();
    let code = random.code.as_ref().unwrap();
    let target = "aarch64-unknown-linux-gnu";
    let model = DataModel::of(target);
    let assertions = super::preamble(&random.id, &code.defines, code.headers_for(target), model);
    let macros = super::preamble(
        &random.id,
        &super::scan_defines(&code.defines),
        code.headers_for(target),
        model,
    );
    assert_eq!(c_directives(&assertions), RANDOM_DIRECTIVES);
    assert_eq!(
        c_directives(&macros),
        [&["#define _GNU_SOURCE 1"][..], RANDOM_DIRECTIVES].concat()
    );
}

const RANDOM_DIRECTIVES: &[&str] = &[
    "#define _DEFAULT_SOURCE 1",
    "#define _DARWIN_C_SOURCE 1",
    "#include <stddef.h>",
    "#include <stdint.h>",
    "#include <sys/types.h>",
    "#include <errno.h>",
    "#include <unistd.h>",
    "#include <sys/syscall.h>",
];

fn c_directives(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| line.starts_with("#define ") || line.starts_with("#include "))
        .collect()
}

#[test]
fn darwin_nodump_reports_stale_linux_facts_and_accepts_its_platform_record() {
    use crate::os::inventory::fixtures::{DARWIN_NODUMP, DARWIN_NODUMP_ABI, darwin_nodump};
    let live = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (root, mut files) = row_files("darwin-nodump", "unix_nodump", DARWIN_NODUMP);
    let abi = std::path::PathBuf::from("src/unix_nodump/abi.rs");
    crate::fixture::write_file(&root.join(&abi), DARWIN_NODUMP_ABI).unwrap();
    files.insert(abi);
    darwin_nodump(&live).unwrap().write(&root).unwrap();
    let inventory = crate::os::read_inventory(&root, &root.join("crates/ironafs-os"))
        .unwrap()
        .unwrap();
    let row = inventory.rows.first().unwrap();
    let target = "aarch64-apple-darwin";
    let code = row.code.as_ref().unwrap();
    let found = super::read_row_declarations(&root, &code.module, &files, target)
        .unwrap()
        .unwrap();
    assert_eq!(
        super::fact_differences(super::Recorded::from(code), &found),
        (Vec::new(), Vec::new())
    );
    let mut stale = code.clone();
    stale
        .constants
        .extend(["PR_GET_DUMPABLE".to_owned(), "PR_SET_DUMPABLE".to_owned()]);
    assert_eq!(
        super::fact_differences(super::Recorded::from(&stale), &found),
        (
            vec!["PR_GET_DUMPABLE".to_owned(), "PR_SET_DUMPABLE".to_owned()],
            Vec::new(),
        )
    );
    crate::fixture::remove_dir(&root).unwrap();
}

fn include_names(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter_map(|line| line.strip_prefix("#include <")?.strip_suffix('>'))
        .collect()
}

#[test]
fn a_shared_rows_linux_headers_stay_out_of_a_darwin_input() {
    let inventory = checked_inventory();
    let row = inventory
        .rows
        .iter()
        .find(|row| row.id == "unix-nodump")
        .unwrap();
    let code = row.code.as_ref().unwrap();
    let darwin = "aarch64-apple-darwin";
    assert!(!row.implemented_on(darwin));
    for target in crate::os::ALLOWLIST {
        let expected: &[&str] = if target.contains("-linux-") {
            &["sys/resource.h", "sys/prctl.h"]
        } else {
            &[]
        };
        assert_eq!(code.headers_for(target), expected, "{target}");
    }
    assert_eq!(
        include_names(
            &super::qualified::baseline(row, code, darwin, super::Mode::Complete).unwrap()
        ),
        ["stddef.h", "stdint.h", "sys/types.h"]
    );

    // A future Darwin setrlimit proof would supply its own approved header.
    let darwin_headers = ["sys/resource.h".to_owned()];
    let source = c_source(
        &row.id,
        &[],
        &darwin_headers,
        &[],
        &Declarations::default(),
        DataModel::of(darwin),
    )
    .unwrap();
    assert_eq!(
        include_names(&source),
        ["stddef.h", "stdint.h", "sys/types.h", "sys/resource.h"]
    );
    let windows = "x86_64-pc-windows-msvc";
    let source = super::preamble(
        &row.id,
        &code.defines,
        &["windows.h".to_owned()],
        DataModel::of(windows),
    );
    assert_eq!(
        include_names(&source),
        ["stddef.h", "stdint.h", "windows.h"]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn checked_row_headers_reach_the_macro_scan_and_c_assertions_in_order() {
    let inventory = checked_inventory();
    let row = inventory
        .rows
        .iter()
        .find(|row| row.id == "linux-random")
        .unwrap();
    let code = row.code.as_ref().unwrap();
    let target = super::host_target().unwrap();
    let (root, _) = row_files("checked-random-headers", &code.module, "");
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ironafs-os");
    let arch = target.split('-').next().unwrap();
    let files = [
        "src/linux_random.rs".into(),
        "src/linux_random/abi.rs".into(),
        "src/linux_random/abi/foreign.rs".into(),
        "src/linux_random/number.rs".into(),
        format!("src/linux_random/number/{arch}.rs").into(),
    ]
    .into_iter()
    .collect();
    let declarations = super::read_row_declarations(&crate_dir, &code.module, &files, &target)
        .unwrap()
        .unwrap();
    assert_eq!(
        super::fact_problem(
            &row.id,
            code,
            &declarations,
            &crate_dir,
            &files,
            &target,
            &root
        )
        .unwrap(),
        None
    );
    let proof = super::prove_declarations(
        row,
        code,
        declarations,
        &target,
        super::Mode::Complete,
        &root,
    )
    .unwrap();
    assert!(matches!(proof, super::Proof::Proved(_)), "{proof:?}");

    let expected = [
        "stddef.h",
        "stdint.h",
        "sys/types.h",
        "errno.h",
        "unistd.h",
        "sys/syscall.h",
    ];
    let scanned = std::fs::read_to_string(root.join("linux-random-macros.c")).unwrap();
    let asserted = std::fs::read_to_string(root.join("linux-random.c")).unwrap();
    assert_eq!(include_names(&scanned), expected);
    assert_eq!(include_names(&asserted), expected);
    assert_eq!(
        c_directives(&scanned),
        [&["#define _GNU_SOURCE 1"][..], RANDOM_DIRECTIVES].concat()
    );
    assert_eq!(c_directives(&asserted), RANDOM_DIRECTIVES);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(all(target_os = "linux", target_env = "musl"))]
#[test]
fn checked_row_headers_reach_the_native_musl_absence_probe_in_order() {
    let inventory = checked_inventory();
    let row = inventory
        .rows
        .iter()
        .find(|row| row.id == "linux-fdpass")
        .unwrap();
    let target = super::host_target().unwrap();
    let (root, _) = row_files("checked-fdpass-headers", "fdpass", "");
    let proof = super::prove_withheld(row, &target, &root).unwrap();
    assert!(matches!(proof, super::Proof::Withheld(_)), "{proof:?}");
    let expected = [
        "stddef.h",
        "stdint.h",
        "sys/types.h",
        "sys/socket.h",
        "sys/uio.h",
    ];
    for name in [
        "linux-fdpass-headers.c",
        "linux-fdpass-SCM_PIDFD.c",
        "linux-fdpass-SCM_PIDFD-macro.c",
    ] {
        let source = std::fs::read_to_string(root.join(name)).unwrap();
        assert_eq!(include_names(&source), expected);
        assert_eq!(
            c_directives(&source),
            [
                "#define _GNU_SOURCE 1",
                "#define _DEFAULT_SOURCE 1",
                "#define _DARWIN_C_SOURCE 1",
                "#include <stddef.h>",
                "#include <stdint.h>",
                "#include <sys/types.h>",
                "#include <sys/socket.h>",
                "#include <sys/uio.h>",
            ]
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn skip_visibility_steps_over_a_restricted_visibility() {
    let read = |source: &str| crate::rust_source::tokens(source).unwrap();
    // `pub(in crate::a) x`: past the `)`, at `x`.
    let tokens = read("pub(in crate::a) x");
    assert_eq!(super::skip_visibility(&tokens, 0), 7);
    assert_eq!(super::skip_visibility(&read("pub x"), 0), 1);
    assert_eq!(super::skip_visibility(&read("x"), 0), 0);
    // An unclosed visibility runs to the end.
    let unclosed = read("pub(crate x");
    assert_eq!(super::skip_visibility(&unclosed, 0), unclosed.len());
}

#[test]
fn skip_visibility_steps_over_nested_and_crossed_groups_with_the_shared_matcher() {
    let read = |source: &str| crate::rust_source::tokens(source).unwrap();
    // A nested group: past the outer `)`, at `x`, not at the inner `)`.
    assert_eq!(super::skip_visibility(&read("pub(in (crate)) x"), 0), 7);
    // Crossed delimiters close nothing: the scan runs to the end, as an
    // unclosed visibility does.
    let crossed = read("pub([)] x");
    assert_eq!(super::skip_visibility(&crossed, 0), crossed.len());
}

#[test]
fn read_functions_steps_over_an_attribute_holding_a_bracketed_group() {
    let read = |source: &str| crate::rust_source::tokens(source).unwrap();
    let mut found = Declarations::default();
    super::read_functions(&read("#[doc = stringify!([x])] fn f(a: u8);"), &mut found).unwrap();
    assert_eq!(
        found
            .functions
            .iter()
            .map(|function| function.name.as_str())
            .collect::<Vec<_>>(),
        ["f"]
    );
    // An attribute whose brackets never close is not read.
    let mut unclosed = Declarations::default();
    assert_eq!(
        super::read_functions(&read("#[doc = 1 fn f(a: u8);"), &mut unclosed),
        None
    );
}

#[test]
fn read_functions_reads_a_return_arrow_only_when_its_characters_touch() {
    let read = |source: &str| crate::rust_source::tokens(source).unwrap();
    let mut touching = Declarations::default();
    super::read_functions(&read("fn f() -> u8;"), &mut touching).unwrap();
    assert!(
        touching
            .functions
            .iter()
            .all(|function| function.returns.is_some())
    );
    assert_eq!(touching.functions.len(), 1);
    // `- >` is a minus and a greater-than, not an arrow.
    let mut spaced = Declarations::default();
    assert_eq!(
        super::read_functions(&read("fn f() - > u8;"), &mut spaced),
        None
    );
}

#[test]
fn check_target_verifies_nothing_on_a_target_outside_the_allowlist_or_without_rows() {
    let workspace = crate::metadata::load(None, &[]).unwrap();
    // Windows has no row with a foreign item yet (the self-test's own note).
    for (target, says) in [
        (
            "wasm32-unknown-unknown",
            "wasm32-unknown-unknown is not a target of ADR 0005, point 5.3",
        ),
        (
            "x86_64-pc-windows-msvc",
            "no row with a foreign item is implemented on x86_64-pc-windows-msvc",
        ),
    ] {
        let error = super::check_target(
            &workspace,
            target,
            super::Mode::Complete,
            Path::new("unused"),
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(
            matches!(&error, crate::Error::Unverified { reasons, .. }
                if matches!(reasons.as_slice(), [only] if only.starts_with(says))),
            "{target}: {error:?}"
        );
        assert_eq!(error.exit_code(), 2, "{target}");
    }
}

#[cfg(unix)]
#[test]
fn answer_refuses_a_c_compiler_that_did_not_finish() {
    let shell = |script: &str| {
        let mut command = crate::fuzz::command_in(Path::new("sh"), Path::new("."));
        command.args(["-c", script]);
        command
    };
    for status in [0, 1] {
        let output = super::answer(&mut shell(&format!("exit {status}"))).unwrap();
        assert_eq!(output.status.code(), Some(status));
    }
    for script in ["exit 4", "kill -9 $$"] {
        let error = super::answer(&mut shell(script)).unwrap_err();
        assert!(matches!(error, crate::Error::Failed { .. }), "{error:?}");
    }
}
