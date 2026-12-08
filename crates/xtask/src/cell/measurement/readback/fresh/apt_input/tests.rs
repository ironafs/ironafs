// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn include_scanner_requires_a_bounded_number_of_directives() {
    use std::fmt::Write;
    let mut input = String::new();
    for index in 0..256 {
        writeln!(input, "#include \"/etc/apt/item{index}\";").unwrap();
    }
    assert_eq!(includes(&input).unwrap().len(), 256);
    input.push_str("#include \"/etc/apt/excess\";\n");
    assert_eq!(includes(&input), Err(UNSAFE));
}

#[test]
fn apt_grammar_accepts_scalar_lists_comments_and_clear() {
    let config = concat!(
        "// site-wide setting\n",
        "Acquire::Languages \"none\"; // reviewed\n",
        "DPkg::Post-Invoke {\n",
        "    \"echo safe\";\n",
        "};\n",
        "#clear Acquire::Retries;\n",
        "#include \"/etc/apt/config-file\";\n",
    );
    assert_eq!(includes(config).unwrap(), ["etc/apt/config-file"]);
}
