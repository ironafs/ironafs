// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compare independently valid synthetic snapshots across a status change.

use std::path::Path;

use super::{HEADER_CELL, HEADERS, ID, MAC, Pair, ROW, shared};
use crate::os::inventory::{ADR, AdrRow, adr_rows};
use crate::os::{CHECK, SITES};
use crate::{Error, finding_lines, repository};

const ADR_BLOB: &str = "8c7c89b59b98c99d35da04afc48a758ee6bcbedb";
const STAGED_BLOB: &str = "2623a8b904ffa69d3140023a925567e3087d35ff";
const IMPLEMENTED_BLOB: &str = "922a23c5353ae4880d1c81b4a8a995e057776dc3";

fn pin(root: &Path, copy: &str) -> Result<(), Error> {
    let path = format!("crates/ironafs-os/{SITES}");
    for (path, expected) in [(ADR, ADR_BLOB), (path.as_str(), copy)] {
        let actual = repository::git_text(root, &["hash-object", "--no-filters", path])?;
        if actual.trim() != expected {
            return Err(Error::self_test(
                CHECK,
                "the pinned snapshot fixture",
                vec![format!(
                    "{path}: expected blob {expected}, found {}",
                    actual.trim()
                )],
            ));
        }
    }
    Ok(())
}

fn accepted_row(pair: &Pair, root: &Path) -> Result<Result<AdrRow, Vec<String>>, Error> {
    if let Err(found) = pair.read(root)? {
        return Ok(Err(finding_lines(&found)));
    }
    Ok(adr_rows(&pair.adr).and_then(|rows| {
        rows.into_iter()
            .find(|row| row.number == "9002" && row.id == ID)
            .ok_or_else(|| vec![format!("accepted {ROW} is missing")])
    }))
}

fn compare(accepted: &AdrRow, candidate: &AdrRow) -> Vec<String> {
    let mut found = Vec::new();
    for ((field, expected), actual) in [
        "Targets",
        "Foreign items, calls and restrictions",
        "Link",
        "Declarations",
        "Site counts",
    ]
    .into_iter()
    .zip(&accepted.columns)
    .zip(&candidate.columns)
    {
        if expected != actual {
            found.push(format!(
                "accepted {ROW} {field} changed: expected {expected:?}, found {actual:?}"
            ));
        }
    }
    if let (Ok(expected), Ok(actual)) = (&accepted.headers, &candidate.headers)
        && expected != actual
    {
        found.push(format!(
            "accepted {ROW} Linux ABI headers changed: expected {expected:?}, found {actual:?}"
        ));
    }
    found
}

/// Run the checked snapshot controls and return each case for the CLI report.
pub(in crate::os) fn cases(root: &Path) -> Result<Vec<(&'static str, Vec<String>)>, Error> {
    let staged = shared(&[], true)?;
    let implemented = shared(&[MAC], true)?;
    let name = "an unchanged accepted header list across implementation";
    let accepted =
        accepted_row(&staged, root)?.map_err(|found| Error::self_test(CHECK, name, found))?;
    pin(root, STAGED_BLOB)?;
    let candidate =
        accepted_row(&implemented, root)?.map_err(|found| Error::self_test(CHECK, name, found))?;
    pin(root, IMPLEMENTED_BLOB)?;
    let found = compare(&accepted, &candidate);
    if !found.is_empty() {
        return Err(Error::self_test(CHECK, name, found));
    }
    let mut cases = vec![(name, found)];
    for (name, cell, array) in [
        (
            "coordinated header addition",
            "`a.h`, `b.h`, `c.h`",
            r#"["a.h", "b.h", "c.h"]"#,
        ),
        ("coordinated header removal", "`a.h`", r#"["a.h"]"#),
        (
            "coordinated header substitution",
            "`a.h`, `c.h`",
            r#"["a.h", "c.h"]"#,
        ),
        (
            "coordinated header case change",
            "`A.h`, `b.h`",
            r#"["A.h", "b.h"]"#,
        ),
        (
            "coordinated header reorder",
            "`b.h`, `a.h`",
            r#"["b.h", "a.h"]"#,
        ),
    ] {
        let mut pair = implemented.copy_edit(name, HEADERS, array)?;
        pair.adr = super::plant(&pair.adr, HEADER_CELL, cell, name)?;
        let changed =
            accepted_row(&pair, root)?.map_err(|found| Error::self_test(CHECK, name, found))?;
        let found = compare(&accepted, &changed);
        let expected = [format!(
            "accepted {ROW} Linux ABI headers changed: expected {HEADERS}, found {array}"
        )];
        if found != expected {
            return Err(Error::self_test(CHECK, name, found));
        }
        cases.push((name, found));
    }
    let name = "coordinated five-cell drift";
    let pair = implemented.both_edit(name, "items(c_library)", "items(libSystem)")?;
    let changed =
        accepted_row(&pair, root)?.map_err(|found| Error::self_test(CHECK, name, found))?;
    let found = compare(&accepted, &changed);
    if found
        != [format!(
            "accepted {ROW} Link changed: expected \"`items(c_library)`\", found \"`items(libSystem)`\""
        )]
    {
        return Err(Error::self_test(CHECK, name, found));
    }
    cases.push((name, found));
    let name = "missing accepted identity in a valid snapshot";
    let pair = implemented.both_edit(name, ID, "fixture-replacement")?;
    let found = match accepted_row(&pair, root)? {
        Err(found) if found == [format!("accepted {ROW} is missing")] => found,
        Err(found) => return Err(Error::self_test(CHECK, name, found)),
        Ok(_) => return Err(Error::self_test(CHECK, name, Vec::new())),
    };
    cases.push((name, found));
    let name = "ambiguous accepted identity in both inputs";
    let pair = super::duplicate_identity(&implemented, name)?;
    let expected = [
        format!("sites.json {ROW}: duplicate row number 9002"),
        format!("sites.json {ROW}: duplicate site id \"{ID}\""),
    ];
    let found = match accepted_row(&pair, root)? {
        Err(found) if found == expected => found,
        Err(found) => return Err(Error::self_test(CHECK, name, found)),
        Ok(_) => return Err(Error::self_test(CHECK, name, Vec::new())),
    };
    cases.push((name, found));
    Ok(cases)
}
