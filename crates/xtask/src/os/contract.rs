// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row clauses of ADR 0005, point 2: each of the five text cells after
//! a row's site id read as a list of clauses, and the requirements they set.
//!
//! A cell is one Markdown code span per clause, with exactly a comma and a
//! space between spans. A clause is a name and its ordered operands in
//! parentheses, each operand a name or path, a number, a quoted text or a
//! nested clause, separated by exactly a comma and a space. Each operator
//! has one spelling. An unknown clause, a wrong operand kind, a duplicate
//! or conflicting clause, or any text left over fails, on approved-only
//! rows too, before the row's statuses or code are looked at.
//!
//! The reader also resolves what the clauses mean for each target of point
//! 5.3: the row's target domain (applicable and withheld triples), the
//! clauses that apply on a target (`on(group, clause)` limits a clause to
//! a group), and the prerequisites (`pending`) that refuse implementation.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::ALLOWLIST;

#[cfg(test)]
mod tests;

/// The five compared text cells of a row, in table order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Column {
    Targets,
    Foreign,
    Link,
    Declarations,
    Counts,
}

/// The columns in the order of the table and of the inventory's mirror.
pub(crate) const COLUMNS: [Column; 5] = [
    Column::Targets,
    Column::Foreign,
    Column::Link,
    Column::Declarations,
    Column::Counts,
];

impl Column {
    /// The column's heading in the ADR's table.
    pub(crate) const fn heading(self) -> &'static str {
        match self {
            Self::Targets => "Targets",
            Self::Foreign => "Foreign items, calls and restrictions",
            Self::Link => "Link",
            Self::Declarations => "Declarations",
            Self::Counts => "Site counts",
        }
    }
}

/// One operand of a clause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Operand {
    /// An identifier or a path (`clock_gettime`, `core::ptr::write_volatile`,
    /// `Arc<crate::windows_dns::QueryBlock>`).
    Name(String),
    /// A nonnegative decimal number.
    Number(u64),
    /// A quoted text, without its quotes.
    Text(String),
    /// A nested clause.
    Clause(Clause),
}

/// One clause: its name and ordered operands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Clause {
    pub(crate) name: String,
    pub(crate) operands: Vec<Operand>,
}

impl Clause {
    /// The operand at `index` as a name, if it is one.
    pub(crate) fn name_at(&self, index: usize) -> Option<&str> {
        match self.operands.get(index) {
            Some(Operand::Name(name)) => Some(name),
            _ => None,
        }
    }

    /// The operand at `index` as a number, if it is one.
    pub(crate) fn number_at(&self, index: usize) -> Option<u64> {
        match self.operands.get(index) {
            Some(Operand::Number(number)) => Some(*number),
            _ => None,
        }
    }

    /// The operand at `index` as a nested clause, if it is one.
    pub(crate) fn clause_at(&self, index: usize) -> Option<&Self> {
        match self.operands.get(index) {
            Some(Operand::Clause(clause)) => Some(clause),
            _ => None,
        }
    }
}

impl std::fmt::Display for Clause {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}(", self.name)?;
        for (index, operand) in self.operands.iter().enumerate() {
            if index > 0 {
                formatter.write_str(", ")?;
            }
            match operand {
                Operand::Name(name) => formatter.write_str(name)?,
                Operand::Number(number) => write!(formatter, "{number}")?,
                Operand::Text(text) => write!(formatter, "\"{text}\"")?,
                Operand::Clause(clause) => write!(formatter, "{clause}")?,
            }
        }
        formatter.write_str(")")
    }
}

/// The target groups of point 5.3 a clause may name, and their triples.
const GROUPS: &[(&str, &[&str])] = &[
    (
        "linux_gnu",
        &["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"],
    ),
    (
        "linux_musl",
        &["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"],
    ),
    (
        "linux",
        &[
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl",
            "aarch64-unknown-linux-musl",
        ],
    ),
    ("macos", &["aarch64-apple-darwin"]),
    (
        "windows",
        &["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"],
    ),
    ("all", ALLOWLIST),
];

/// The triples of a group, or `None` if it is no group of point 5.3.
pub(crate) fn group(name: &str) -> Option<&'static [&'static str]> {
    GROUPS
        .iter()
        .find(|(group, _)| *group == name)
        .map(|(_, triples)| *triples)
}

/// Whether `target` is a Linux triple of point 5.3.
pub(crate) fn linux(target: &str) -> bool {
    group("linux").is_some_and(|triples| triples.contains(&target))
}

/// A row's clauses and what they mean per target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Contract {
    cells: [Vec<Clause>; 5],
    /// The triples the row applies to.
    applicable: BTreeSet<&'static str>,
    /// The triples the row withholds, each with the sheet that withholds it.
    withheld: BTreeMap<&'static str, String>,
}

impl Contract {
    /// Reads a row's five text cells.
    ///
    /// # Errors
    ///
    /// Returns every problem found, each naming its column and clause.
    pub(crate) fn read(cells: &[String; 5]) -> Result<Self, Vec<String>> {
        let mut problems = Vec::new();
        let mut parsed: [Vec<Clause>; 5] = Default::default();
        for ((column, cell), slot) in COLUMNS.iter().zip(cells).zip(&mut parsed) {
            match read_cell(cell) {
                Ok(clauses) => {
                    for clause in &clauses {
                        if let Err(why) = check_top(*column, clause) {
                            problems.push(format!("{}: `{clause}`: {why}", column.heading()));
                        }
                    }
                    for (index, clause) in clauses.iter().enumerate() {
                        if clauses.get(..index).unwrap_or_default().contains(clause) {
                            problems
                                .push(format!("{}: `{clause}` is given twice", column.heading()));
                        }
                    }
                    *slot = clauses;
                }
                Err(why) => problems.push(format!("{}: {why}", column.heading())),
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let mut contract = Self {
            cells: parsed,
            applicable: BTreeSet::new(),
            withheld: BTreeMap::new(),
        };
        contract.resolve_targets(&mut problems);
        if problems.is_empty() {
            contract.check_meaning(&mut problems);
        }
        if problems.is_empty() {
            Ok(contract)
        } else {
            Err(problems)
        }
    }

    /// The clauses of `column`, as written.
    pub(crate) fn cell(&self, column: Column) -> &[Clause] {
        let index = COLUMNS
            .iter()
            .position(|other| *other == column)
            .unwrap_or_default();
        self.cells.get(index).map_or(&[], Vec::as_slice)
    }

    /// The triples the row applies to or withholds.
    pub(crate) fn domain(&self) -> BTreeSet<&'static str> {
        self.applicable
            .iter()
            .chain(self.withheld.keys())
            .copied()
            .collect()
    }

    /// The sheet that withholds the row on `target`, if it is withheld.
    pub(crate) fn withheld_by(&self, target: &str) -> Option<&str> {
        self.withheld.get(target).map(String::as_str)
    }

    /// The clauses of `column` that apply on `target`: those written plainly
    /// and those under an `on` whose group holds the target, unwrapped.
    pub(crate) fn on(&self, column: Column, target: &str) -> Vec<&Clause> {
        self.cell(column)
            .iter()
            .filter_map(|clause| {
                if clause.name == "on" {
                    let holds = clause
                        .name_at(0)
                        .and_then(group)
                        .is_some_and(|triples| triples.contains(&target));
                    holds.then(|| clause.clause_at(1)).flatten()
                } else {
                    Some(clause)
                }
            })
            .collect()
    }

    /// The prerequisites that refuse implementation on `target`.
    pub(crate) fn pending(&self, target: &str) -> Vec<&str> {
        COLUMNS
            .iter()
            .flat_map(|column| self.on(*column, target))
            .filter(|clause| clause.name == "pending")
            .filter_map(|clause| clause.name_at(0))
            .collect()
    }

    /// The foreign items the row declares on `target`.
    pub(crate) fn declarations(&self, target: &str) -> Vec<&str> {
        self.on(Column::Foreign, target)
            .into_iter()
            .filter(|clause| clause.name == "decl")
            .filter_map(|clause| clause.name_at(0))
            .collect()
    }

    /// Whether the row declares a foreign item on some Linux triple of its
    /// domain: only such a row may name Linux ABI headers.
    pub(crate) fn declares_on_linux(&self) -> bool {
        self.domain()
            .into_iter()
            .filter(|target| linux(target))
            .any(|target| !self.declarations(target).is_empty())
    }

    /// Expands `targets` and `withheld` into the row's domain.
    fn resolve_targets(&mut self, problems: &mut Vec<String>) {
        let heading = Column::Targets.heading();
        let mut targets = 0;
        for clause in self.cell(Column::Targets).to_vec() {
            let (into_withheld, groups) = match clause.name.as_str() {
                "targets" => {
                    targets += 1;
                    (None, clause.operands.clone())
                }
                "withheld" => (
                    clause.name_at(1).map(str::to_owned),
                    clause.operands.get(..1).unwrap_or_default().to_vec(),
                ),
                _ => continue,
            };
            for operand in &groups {
                let Operand::Name(name) = operand else {
                    continue;
                };
                for triple in group(name).unwrap_or_default() {
                    let fresh =
                        !self.applicable.contains(triple) && !self.withheld.contains_key(triple);
                    if !fresh {
                        problems.push(format!(
                            "{heading}: `{clause}` names {triple} a second time"
                        ));
                    } else if let Some(sheet) = &into_withheld {
                        self.withheld.insert(triple, sheet.clone());
                    } else {
                        self.applicable.insert(triple);
                    }
                }
            }
        }
        if targets != 1 {
            problems.push(format!(
                "{heading}: a row has exactly one `targets` clause, found {targets}"
            ));
        }
    }

    /// The checks that read more than one clause: conflicts between
    /// clauses, and names one clause uses that another must define.
    fn check_meaning(&self, problems: &mut Vec<String>) {
        let domain = self.domain();
        // `on` names a group inside the row's domain.
        for column in COLUMNS {
            for clause in self.cell(column) {
                if clause.name != "on" {
                    continue;
                }
                let inside = clause
                    .name_at(0)
                    .and_then(group)
                    .is_some_and(|triples| triples.iter().all(|triple| domain.contains(triple)));
                if !inside {
                    problems.push(format!(
                        "{}: `{clause}` names a group outside the row's targets",
                        column.heading()
                    ));
                }
            }
        }
        // Declarations, roles and counts are read per target: one item
        // declared, or one operation counted, on two targets through
        // separate `on` clauses is no duplicate.
        let mut found = BTreeSet::new();
        for target in &domain {
            let decls = self.declarations(target);
            let mut seen = BTreeSet::new();
            for name in &decls {
                if !seen.insert(*name) {
                    found.insert(format!(
                        "{}: `{name}` is declared twice",
                        Column::Foreign.heading()
                    ));
                }
            }
            self.check_roles(target, &decls, &mut found);
        }
        problems.extend(found);
        for target in &domain {
            self.check_target(target, problems);
        }
        self.check_references(problems);
    }

    /// Link and declaration clauses for one target: exactly one link origin
    /// or prerequisite, and exactly one declaration default, for a row that
    /// declares foreign items there; `none()` for one that declares none.
    fn check_target(&self, target: &str, problems: &mut Vec<String>) {
        let declares = !self.declarations(target).is_empty();
        let link = self.on(Column::Link, target);
        let links = link
            .iter()
            .filter(|clause| matches!(clause.name.as_str(), "items" | "pending"))
            .count();
        let link_none = link.iter().any(|clause| clause.name == "none");
        let expected_link = if declares {
            links == 1 && !link_none
        } else {
            link.len() == 1 && link_none
        };
        if !expected_link {
            problems.push(format!(
                "{}: on {target}, a row {} gives {}",
                Column::Link.heading(),
                if declares {
                    "that declares foreign items"
                } else {
                    "that declares none"
                },
                if declares {
                    "exactly one `items` or `pending` clause"
                } else {
                    "only `none()`"
                }
            ));
        }
        let declaration_clauses = self.on(Column::Declarations, target);
        let defaults = declaration_clauses
            .iter()
            .filter(|clause| matches!(clause.name.as_str(), "items" | "unsafe_items"))
            .count();
        let declarations_none = declaration_clauses
            .iter()
            .any(|clause| clause.name == "none");
        let expected_declaration_clauses = if declares {
            defaults == 1 && !declarations_none
        } else {
            declaration_clauses.len() == 1 && declarations_none
        };
        if !expected_declaration_clauses {
            problems.push(format!(
                "{}: on {target}, a row {} gives {}",
                Column::Declarations.heading(),
                if declares {
                    "that declares foreign items"
                } else {
                    "that declares none"
                },
                if declares {
                    "exactly one `items` or `unsafe_items` clause"
                } else {
                    "only `none()`"
                }
            ));
        }
        let items = declaration_clauses
            .iter()
            .any(|clause| clause.name == "items");
        for clause in declaration_clauses
            .iter()
            .filter(|clause| clause.name == "safe")
        {
            if items {
                problems.push(format!(
                    "{}: `{clause}` refines `unsafe_items`, which this row does not give on \
                     {target}",
                    Column::Declarations.heading()
                ));
            }
        }
        self.check_counts_on(target, problems);
    }

    /// The Site counts cell on one target: some term, `none()` alone, no
    /// write or impl counted twice, and calls only of items declared there.
    fn check_counts_on(&self, target: &str, problems: &mut Vec<String>) {
        let counts = self.on(Column::Counts, target);
        if counts.is_empty() {
            problems.push(format!(
                "{}: on {target}, the row gives no Site counts, not even `none()`",
                Column::Counts.heading()
            ));
        }
        let mut counted = BTreeSet::new();
        for clause in counts
            .iter()
            .filter(|clause| matches!(clause.name.as_str(), "write" | "impl"))
        {
            let identity = (
                clause.name.as_str(),
                clause.name_at(0),
                (clause.name == "impl").then(|| clause.name_at(1)).flatten(),
            );
            if !counted.insert(identity) {
                problems.push(format!(
                    "{}: on {target}, `{clause}` counts `{}` twice",
                    Column::Counts.heading(),
                    clause.name_at(0).unwrap_or_default()
                ));
            }
        }
        if counts.iter().any(|clause| clause.name == "none") && counts.len() > 1 {
            problems.push(format!(
                "{}: on {target}, `none()` stands alone",
                Column::Counts.heading()
            ));
        }
        for clause in counts.iter().filter(|clause| clause.name == "call") {
            let declared_here = clause
                .name_at(0)
                .is_some_and(|name| self.declarations(target).contains(&name));
            if !declared_here {
                problems.push(format!(
                    "{}: `{clause}` calls an item the row does not declare on {target}",
                    Column::Counts.heading()
                ));
            }
        }
    }

    /// The roles of the Site counts cell: each named once, and an operation
    /// either counted by roles or counted as a whole, never both.
    fn check_roles(&self, target: &str, decls: &[&str], problems: &mut BTreeSet<String>) {
        let heading = Column::Counts.heading();
        let mut roles = BTreeSet::new();
        let mut whole = BTreeSet::new();
        let mut by_role = BTreeSet::new();
        let mut identities = BTreeSet::new();
        for clause in self.on(Column::Counts, target) {
            let (role, operation) = match clause.name.as_str() {
                "call" if clause.operands.len() == 3 => (clause.name_at(1), clause.name_at(0)),
                "call" => (None, clause.name_at(0)),
                "read" | "adopt" => (clause.name_at(1), clause.name_at(0)),
                _ => continue,
            };
            if let Some(role) = role
                && (decls.contains(&role) || !roles.insert(role))
            {
                problems.insert(format!(
                    "{heading}: `{clause}` names role `{role}`, which the row already names"
                ));
            }
            if clause.name == "call" {
                let set = if role.is_some() {
                    &mut by_role
                } else {
                    &mut whole
                };
                set.insert(operation);
                if !identities.insert((operation, role)) {
                    problems.insert(format!(
                        "{heading}: `{clause}` counts `{}` twice",
                        operation.unwrap_or_default()
                    ));
                }
            }
        }
        for operation in whole.intersection(&by_role) {
            problems.insert(format!(
                "{heading}: `{}` is counted both whole and by role",
                operation.unwrap_or_default()
            ));
        }
    }

    /// The Site counts terms, through `on`.
    fn all_terms(&self) -> Vec<&Clause> {
        self.cell(Column::Counts)
            .iter()
            .map(|clause| {
                if clause.name == "on" {
                    clause.clause_at(1).unwrap_or(clause)
                } else {
                    clause
                }
            })
            .collect()
    }

    /// The names a restriction, a safe call, an origin or a declaration
    /// refinement uses: each defined by another clause of the row on every
    /// target where the clause applies, so a clause scoped to a target
    /// that does not define what it names fails.
    fn check_references(&self, problems: &mut Vec<String>) {
        let mut found = BTreeSet::new();
        for target in self.domain() {
            self.check_references_on(target, &mut found);
        }
        problems.extend(found);
        self.check_adoption_owners(problems);
        self.check_restriction_conflicts(problems);
    }

    /// `check_references` on one target.
    fn check_references_on(&self, target: &str, found: &mut BTreeSet<String>) {
        let decls = self.declarations(target);
        let foreign = self.on(Column::Foreign, target);
        let terms = self.on(Column::Counts, target);
        let named = |name: &str| -> Vec<&str> {
            foreign
                .iter()
                .filter(|clause| clause.name == name)
                .filter_map(|clause| clause.name_at(0))
                .collect()
        };
        let proofs = named("proof");
        let callbacks = named("callback");
        let safe_calls = named("safe_call");
        let roles: BTreeSet<&str> = terms
            .iter()
            .filter_map(|clause| match clause.name.as_str() {
                "call" if clause.operands.len() == 3 => clause.name_at(1),
                "read" | "adopt" => clause.name_at(1),
                _ => None,
            })
            .collect();
        let writes: Vec<&str> = terms
            .iter()
            .filter(|clause| clause.name == "write")
            .filter_map(|clause| clause.name_at(0))
            .collect();
        let heading = Column::Foreign.heading();
        let operations = |name: &str| {
            decls.contains(&name)
                || roles.contains(name)
                || safe_calls.contains(&name)
                || writes.contains(&name)
        };
        for clause in &foreign {
            match clause.name.as_str() {
                "arg" | "pointee" | "arity" | "operand_type" => {
                    if !clause.name_at(0).is_some_and(operations) {
                        found.insert(format!(
                            "{heading}: on {target}, `{clause}` restricts an operation the row \
                             neither declares, counts by role, calls safely nor writes with there"
                        ));
                    }
                }
                "safe_call" => {
                    let Some(name) = clause.name_at(0) else {
                        continue;
                    };
                    if !name.contains("::") && !decls.contains(&name) {
                        found.insert(format!(
                            "{heading}: on {target}, `{clause}` names an item the row does not \
                             declare there"
                        ));
                    } else if !name.contains("::") && !self.declared_safe_on(target, name) {
                        found.insert(format!(
                            "{heading}: on {target}, `{clause}` calls an item the row does not \
                             declare safe"
                        ));
                    }
                }
                _ => {}
            }
        }
        for clause in self.on(Column::Declarations, target) {
            if clause.name == "safe" && !clause.name_at(0).is_some_and(|name| decls.contains(&name))
            {
                found.insert(format!(
                    "{}: on {target}, `{clause}` names an item the row does not declare there",
                    Column::Declarations.heading()
                ));
            }
        }
        self.check_origins_on(target, &decls, &proofs, &callbacks, found);
    }

    /// Each read and adoption origin on one target names what the row
    /// defines there; a `from_read` never names its own term's role.
    fn check_origins_on(
        &self,
        target: &str,
        decls: &[&str],
        proofs: &[&str],
        callbacks: &[&str],
        found: &mut BTreeSet<String>,
    ) {
        let terms = self.on(Column::Counts, target);
        let reads: Vec<&str> = terms
            .iter()
            .filter(|clause| clause.name == "read")
            .filter_map(|clause| clause.name_at(1))
            .collect();
        for term in &terms {
            if !matches!(term.name.as_str(), "read" | "adopt") {
                continue;
            }
            let own_role = term.name_at(1);
            for origin in term.clause_at(3).map_or_else(Vec::new, origins) {
                let fine = match origin.name.as_str() {
                    "reviewed" => origin.name_at(0).is_some_and(|name| proofs.contains(&name)),
                    "callback_param" => origin
                        .name_at(0)
                        .is_some_and(|name| callbacks.contains(&name)),
                    "guarded_return" | "successful_out" => {
                        origin.name_at(0).is_some_and(|name| decls.contains(&name))
                    }
                    // Another read's role: never the term's own.
                    "from_read" => origin
                        .name_at(0)
                        .is_some_and(|name| reads.contains(&name) && Some(name) != own_role),
                    "from_return" => true,
                    _ => false,
                };
                if !fine {
                    found.insert(format!(
                        "{}: on {target}, `{term}`'s origin `{origin}` names nothing the row \
                         defines there",
                        Column::Counts.heading()
                    ));
                }
            }
        }
    }

    /// Each `adopt` term's owning type is the type its method belongs to.
    fn check_adoption_owners(&self, problems: &mut Vec<String>) {
        for term in self.all_terms() {
            if term.name != "adopt" {
                continue;
            }
            let (Some(method), Some(owner)) = (term.name_at(0), term.name_at(2)) else {
                continue;
            };
            let owner_base = owner.split('<').next().unwrap_or_default();
            let method_type = method.rsplit_once("::").map_or("", |(path, _)| path);
            let same = if owner_base.contains("::") {
                owner_base == method_type
            } else {
                method_type.rsplit("::").next() == Some(owner_base)
            };
            if !same {
                problems.push(format!(
                    "{}: `{term}` adopts into `{owner}` with a method of `{method_type}`",
                    Column::Counts.heading()
                ));
            }
        }
    }

    /// Whether the row's declarations on `target` make `name` safe.
    fn declared_safe_on(&self, target: &str, name: &str) -> bool {
        let declared = self.on(Column::Declarations, target);
        declared
            .iter()
            .any(|clause| clause.name == "safe" && clause.name_at(0) == Some(name))
            || declared
                .iter()
                .any(|clause| clause.name == "items" && clause.name_at(1) == Some("safe"))
    }

    /// On each target: a clause given twice (through `on` too), two exact
    /// predicates on one operand, an operand bounded twice from one side,
    /// bounds that leave no value, an exact number outside its bounds, two
    /// arities for one operation, two refinements of one declaration.
    fn check_restriction_conflicts(&self, problems: &mut Vec<String>) {
        let heading = Column::Foreign.heading();
        let mut found = BTreeSet::new();
        for target in self.domain() {
            for column in COLUMNS {
                let clauses = self.on(column, target);
                for (index, clause) in clauses.iter().enumerate() {
                    if clauses.get(..index).unwrap_or_default().contains(clause) {
                        found.insert(format!(
                            "{}: on {target}, `{clause}` is given twice",
                            column.heading()
                        ));
                    }
                }
            }
            let mut exact: BTreeMap<(&str, u64), &Clause> = BTreeMap::new();
            let mut lower: BTreeMap<(&str, u64), u64> = BTreeMap::new();
            let mut upper: BTreeMap<(&str, u64), u64> = BTreeMap::new();
            let mut arities: BTreeMap<&str, u64> = BTreeMap::new();
            for clause in self.on(Column::Foreign, target) {
                if clause.name == "arity" {
                    if let Some(operation) = clause.name_at(0)
                        && arities
                            .insert(operation, clause.number_at(1).unwrap_or_default())
                            .is_some()
                    {
                        found.insert(format!(
                            "{heading}: on {target}, the row gives `{operation}` an arity twice"
                        ));
                    }
                    continue;
                }
                if clause.name != "arg" {
                    continue;
                }
                let (Some(operation), Some(index), Some(predicate)) =
                    (clause.name_at(0), clause.number_at(1), clause.clause_at(2))
                else {
                    continue;
                };
                let key = (operation, index);
                let (bounds, side) = match predicate.name.as_str() {
                    "at_least" => (&mut lower, "below"),
                    "at_most" => (&mut upper, "above"),
                    _ => {
                        if let Some(earlier) = exact.insert(key, clause)
                            && earlier != clause
                        {
                            found.insert(format!(
                                "{heading}: `{clause}` conflicts with `{earlier}` on {target}"
                            ));
                        }
                        continue;
                    }
                };
                if bounds
                    .insert(key, predicate.number_at(0).unwrap_or_default())
                    .is_some()
                {
                    found.insert(format!(
                        "{heading}: on {target}, the row bounds operand {index} of `{operation}` \
                         from {side} twice"
                    ));
                }
            }
            found.extend(bound_problems(target, &exact, &lower, &upper));
            let mut refined = BTreeSet::new();
            for clause in self.on(Column::Declarations, target) {
                if clause.name == "safe"
                    && let Some(name) = clause.name_at(0)
                    && !refined.insert(name)
                {
                    found.insert(format!(
                        "{}: on {target}, the row refines `{name}` twice",
                        Column::Declarations.heading()
                    ));
                }
            }
        }
        problems.extend(found);
    }
}

/// The origins an origin clause stands for: `all_origins` expanded.
pub(crate) fn origins(origin: &Clause) -> Vec<&Clause> {
    if origin.name == "all_origins" {
        origin
            .operands
            .iter()
            .filter_map(|operand| match operand {
                Operand::Clause(clause) => Some(clause),
                _ => None,
            })
            .collect()
    } else {
        vec![origin]
    }
}

/// Reads a cell into its clauses: one code span per clause, with exactly a
/// comma and a space between spans.
fn read_cell(cell: &str) -> Result<Vec<Clause>, String> {
    let mut clauses = Vec::new();
    let mut rest = cell;
    loop {
        let inner = rest
            .strip_prefix('`')
            .ok_or_else(|| format!("expected a code span, found {rest:?}"))?;
        let (span, after) = inner
            .split_once('`')
            .ok_or_else(|| format!("an unclosed code span in {rest:?}"))?;
        clauses.push(read_clause(span).map_err(|why| format!("`{span}`: {why}"))?);
        if after.is_empty() {
            return Ok(clauses);
        }
        rest = after
            .strip_prefix(", ")
            .ok_or_else(|| format!("text left over after `{span}`: {after:?}"))?;
    }
}

/// Bounds on one operand that leave no value, an exact number outside its
/// bounds, and bounds beside an exact predicate this check cannot evaluate
/// against them, on `target`.
fn bound_problems(
    target: &str,
    exact: &BTreeMap<(&str, u64), &Clause>,
    lower: &BTreeMap<(&str, u64), u64>,
    upper: &BTreeMap<(&str, u64), u64>,
) -> Vec<String> {
    let heading = Column::Foreign.heading();
    let mut found = Vec::new();
    let keys: BTreeSet<&(&str, u64)> = lower.keys().chain(upper.keys()).collect();
    for key in keys {
        let low = lower.get(key).copied().unwrap_or(0);
        let high = upper.get(key).copied().unwrap_or(u64::MAX);
        let exact_number = exact
            .get(key)
            .and_then(|clause| clause.clause_at(2))
            .filter(|predicate| predicate.name == "eq")
            .and_then(|predicate| predicate.number_at(0));
        // An exact predicate other than `eq(number)` beside bounds
        // is one this check cannot evaluate against them.
        if exact.contains_key(key) && exact_number.is_none() {
            found.push(format!(
                "{heading}: the bounds on operand {} of `{}` meet an exact predicate \
                 this check cannot evaluate against them on {target}",
                key.1, key.0
            ));
        }
        let empty = high < low || exact_number.is_some_and(|n| n < low || n > high);
        if empty {
            found.push(format!(
                "{heading}: the bounds on operand {} of `{}` leave no value on {target}",
                key.1, key.0
            ));
        }
    }
    found
}

/// Reads one clause, the whole of a code span.
fn read_clause(span: &str) -> Result<Clause, String> {
    let mut reader = Reader {
        rest: span,
        depth: 0,
    };
    let operand = reader.operand()?;
    if !reader.rest.is_empty() {
        return Err(format!("text left over: {:?}", reader.rest));
    }
    match operand {
        Operand::Clause(clause) => Ok(clause),
        _ => Err("not a clause".to_owned()),
    }
}

/// A reader over the text of one clause.
struct Reader<'a> {
    rest: &'a str,
    /// How deep the operands and paths being read are nested.
    depth: usize,
}

/// How deep a clause's operands and paths may nest.
const DEPTH: usize = 32;

impl Reader<'_> {
    fn eat(&mut self, text: &str) -> bool {
        match self.rest.strip_prefix(text) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> String {
        let end = self
            .rest
            .char_indices()
            .find(|(_, character)| !keep(*character))
            .map_or(self.rest.len(), |(at, _)| at);
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest;
        taken.to_owned()
    }

    fn identifier(&mut self) -> Result<String, String> {
        let first = self.rest.chars().next();
        if !first.is_some_and(|first| first.is_ascii_alphabetic() || first == '_') {
            return Err(format!("expected a name at {:?}", self.rest));
        }
        Ok(self.take_while(|character| character.is_ascii_alphanumeric() || character == '_'))
    }

    /// A path: identifiers joined by `::`, optionally ending in one generic
    /// argument that is itself a path.
    fn path(&mut self) -> Result<String, String> {
        self.nested(Self::path_inner)
    }

    fn operand(&mut self) -> Result<Operand, String> {
        self.nested(Self::operand_inner)
    }

    /// Runs `read` one level deeper, refusing past `DEPTH`.
    fn nested<T>(&mut self, read: fn(&mut Self) -> Result<T, String>) -> Result<T, String> {
        if self.depth >= DEPTH {
            return Err(format!("a clause nested more than {DEPTH} deep"));
        }
        self.depth += 1;
        let found = read(self);
        self.depth -= 1;
        found
    }

    fn path_inner(&mut self) -> Result<String, String> {
        let mut path = self.identifier()?;
        while self.eat("::") {
            path.push_str("::");
            path.push_str(&self.identifier()?);
        }
        if self.eat("<") {
            let inner = self.path()?;
            if !self.eat(">") {
                return Err(format!("an unclosed `<` in {path}<{inner}"));
            }
            let _ = write!(path, "<{inner}>");
        }
        Ok(path)
    }

    fn operand_inner(&mut self) -> Result<Operand, String> {
        let Some(first) = self.rest.chars().next() else {
            return Err("an operand is missing".to_owned());
        };
        if first == '"' {
            self.eat("\"");
            let text = self.take_while(|character| character != '"');
            if !self.eat("\"") {
                return Err("an unclosed text".to_owned());
            }
            return Ok(Operand::Text(text));
        }
        if first.is_ascii_digit() {
            let digits = self.take_while(|character| character.is_ascii_digit());
            if digits.len() > 1 && digits.starts_with('0') {
                return Err(format!("the number {digits} has a leading zero"));
            }
            return digits
                .parse()
                .map(Operand::Number)
                .map_err(|_| format!("the number {digits} is too large"));
        }
        let path = self.path()?;
        if !self.eat("(") {
            return Ok(Operand::Name(path));
        }
        if path.contains("::") || path.contains('<') {
            return Err(format!("a clause name is one identifier, found {path}"));
        }
        let mut operands = Vec::new();
        if !self.eat(")") {
            loop {
                operands.push(self.operand()?);
                if self.eat(")") {
                    break;
                }
                if !self.eat(", ") {
                    return Err(format!(
                        "expected `, ` or `)` after an operand of {path}, at {:?}",
                        self.rest
                    ));
                }
            }
        }
        Ok(Operand::Clause(Clause {
            name: path,
            operands,
        }))
    }
}

type Check = Result<(), String>;

/// Checks one top-level clause of `column` against the grammar.
fn check_top(column: Column, clause: &Clause) -> Check {
    if clause.name == "on" && column != Column::Targets {
        shape(clause, 2)?;
        group_operand(clause, 0)?;
        let inner = clause
            .clause_at(1)
            .ok_or("`on` takes a group and a clause")?;
        if inner.name == "on" {
            return Err("an `on` holds no other `on`".to_owned());
        }
        return check_clause(column, inner);
    }
    check_clause(column, clause)
}

/// Checks one clause of `column`, without `on`.
fn check_clause(column: Column, clause: &Clause) -> Check {
    match (column, clause.name.as_str()) {
        (Column::Targets, "targets") => {
            if clause.operands.is_empty() {
                return Err("`targets` names at least one group".to_owned());
            }
            (0..clause.operands.len()).try_for_each(|index| group_operand(clause, index))
        }
        (Column::Targets, "withheld") => {
            shape(clause, 2)?;
            group_operand(clause, 0)?;
            identifier(clause, 1)
        }
        (Column::Targets | Column::Link | Column::Counts, "pending")
        | (Column::Targets, "consumer_scope")
        | (Column::Foreign, "source_proof" | "proof") => {
            shape(clause, 1)?;
            identifier(clause, 0)
        }
        (Column::Foreign, _) => check_foreign(clause),
        (Column::Link, "items") => {
            shape(clause, 1)?;
            link_origin(clause.operands.first())
        }
        (Column::Link | Column::Declarations | Column::Counts, "none") => shape(clause, 0),
        (Column::Declarations, "items") => {
            shape(clause, 2)?;
            word(clause, 0, &["C", "system"])?;
            word(clause, 1, &["safe", "unsafe"])
        }
        (Column::Declarations, "unsafe_items") => {
            shape(clause, 1)?;
            word(clause, 0, &["C", "system"])
        }
        (Column::Declarations, "safe") => {
            shape(clause, 2)?;
            identifier(clause, 0)?;
            word(clause, 1, &["C", "system"])
        }
        (Column::Counts, _) => check_count(clause),
        _ => Err(format!(
            "`{}` is no clause of the {} column",
            clause.name,
            column.heading()
        )),
    }
}

/// The Foreign items, calls and restrictions column.
fn check_foreign(clause: &Clause) -> Check {
    match clause.name.as_str() {
        "decl" => {
            if !matches!(clause.operands.len(), 1 | 2) {
                return Err("`decl` takes a name and an optional C signature".to_owned());
            }
            identifier(clause, 0)?;
            if clause.operands.len() == 2 {
                text(clause, 1)?;
            }
            Ok(())
        }
        "callback" => {
            shape(clause, 2)?;
            path(clause, 0)?;
            word(clause, 1, &["C", "system"])
        }
        "safe_call" => {
            shape(clause, 1)?;
            path(clause, 0)
        }
        "arg" => {
            shape(clause, 3)?;
            path(clause, 0)?;
            number(clause, 1)?;
            argument_predicate(clause.operands.get(2))
        }
        "pointee" => {
            shape(clause, 3)?;
            path(clause, 0)?;
            selector(clause)?;
            pointee_predicate(clause.operands.get(2))
        }
        "arity" => {
            shape(clause, 2)?;
            path(clause, 0)?;
            number(clause, 1)
        }
        "operand_type" => {
            shape(clause, 3)?;
            path(clause, 0)?;
            selector(clause)?;
            path(clause, 2)
        }
        "abi_names" => {
            if clause.operands.is_empty() {
                return Err("`abi_names` names at least one constant".to_owned());
            }
            (0..clause.operands.len()).try_for_each(|index| identifier(clause, index))
        }
        "qualified_abi_name" => {
            shape(clause, 2)?;
            identifier(clause, 0)?;
            identifier(clause, 1)
        }
        other => Err(format!(
            "`{other}` is no clause of the {} column",
            Column::Foreign.heading()
        )),
    }
}

/// The Site counts column.
fn check_count(clause: &Clause) -> Check {
    match clause.name.as_str() {
        "call" => {
            if !matches!(clause.operands.len(), 2 | 3) {
                return Err("`call` takes an item, an optional role and a count".to_owned());
            }
            identifier(clause, 0)?;
            if clause.operands.len() == 3 {
                identifier(clause, 1)?;
            }
            count(clause, clause.operands.len() - 1)
        }
        "read" => {
            shape(clause, 5)?;
            path(clause, 0)?;
            identifier(clause, 1)?;
            match clause.operands.get(2) {
                Some(Operand::Name(_)) => {}
                Some(Operand::Clause(kind))
                    if matches!(kind.name.as_str(), "abi_type" | "abi_integer") =>
                {
                    shape(kind, 1)?;
                    identifier(kind, 0)?;
                }
                _ => {
                    return Err(
                        "a read's type is a path, `abi_type(name)` or `abi_integer(name)`"
                            .to_owned(),
                    );
                }
            }
            origin(clause.operands.get(3))?;
            count(clause, 4)
        }
        "adopt" => {
            shape(clause, 5)?;
            path(clause, 0)?;
            identifier(clause, 1)?;
            path(clause, 2)?;
            origin(clause.operands.get(3))?;
            count(clause, 4)
        }
        "write" => {
            shape(clause, 2)?;
            path(clause, 0)?;
            count(clause, 1)
        }
        "impl" => {
            shape(clause, 3)?;
            path(clause, 0)?;
            path(clause, 1)?;
            count(clause, 2)
        }
        other => Err(format!(
            "`{other}` is no clause of the {} column",
            Column::Counts.heading()
        )),
    }
}

/// An operand origin of a read or an adoption.
fn origin(operand: Option<&Operand>) -> Check {
    let Some(Operand::Clause(clause)) = operand else {
        return Err("an origin is a clause".to_owned());
    };
    match clause.name.as_str() {
        "reviewed" => {
            if !matches!(clause.operands.len(), 1 | 2) {
                return Err("`reviewed` takes a proof and an optional `at(function)`".to_owned());
            }
            identifier(clause, 0)?;
            if let Some(at) = clause.operands.get(1) {
                let Operand::Clause(at) = at else {
                    return Err("`reviewed`'s second operand is `at(function)`".to_owned());
                };
                if at.name != "at" {
                    return Err("`reviewed`'s second operand is `at(function)`".to_owned());
                }
                shape(at, 1)?;
                path(at, 0)?;
            }
            Ok(())
        }
        "callback_param" | "successful_out" => {
            shape(clause, 2)?;
            path(clause, 0)?;
            number(clause, 1)
        }
        "guarded_return" => {
            shape(clause, 2)?;
            identifier(clause, 0)?;
            argument_predicate(clause.operands.get(1))
        }
        "from_read" => {
            shape(clause, 1)?;
            identifier(clause, 0)
        }
        "from_return" => {
            shape(clause, 1)?;
            path(clause, 0)
        }
        "all_origins" => {
            if clause.operands.len() < 2 {
                return Err("`all_origins` names at least two origins".to_owned());
            }
            clause.operands.iter().try_for_each(|operand| {
                if matches!(operand, Operand::Clause(inner) if inner.name == "all_origins") {
                    return Err("`all_origins` holds no other `all_origins`".to_owned());
                }
                origin(Some(operand))
            })
        }
        other => Err(format!("`{other}` is no origin")),
    }
}

/// A link origin of the Link column.
fn link_origin(operand: Option<&Operand>) -> Check {
    match operand {
        Some(Operand::Name(name)) if matches!(name.as_str(), "c_library" | "libSystem") => Ok(()),
        Some(Operand::Clause(clause)) => match clause.name.as_str() {
            "raw_dylib" | "framework" => {
                shape(clause, 1)?;
                text(clause, 0)
            }
            "static_shim" => {
                shape(clause, 2)?;
                text(clause, 0)?;
                word(clause, 1, &["libSystem"])
            }
            other => Err(format!("`{other}` is no link origin")),
        },
        _ => Err(
            "a link origin is `c_library`, `libSystem`, `raw_dylib`, `framework` or \
             `static_shim`"
                .to_owned(),
        ),
    }
}

/// A predicate on an argument's value.
fn argument_predicate(operand: Option<&Operand>) -> Check {
    let Some(Operand::Clause(clause)) = operand else {
        return Err("a restriction's predicate is a clause".to_owned());
    };
    match clause.name.as_str() {
        "eq" | "ne" => {
            shape(clause, 1)?;
            value(clause.operands.first())
        }
        "one_of" => alternatives(clause),
        "at_least" | "at_most" => {
            shape(clause, 1)?;
            number(clause, 0)
        }
        "bits" => bits(clause),
        "null" | "non_null" => shape(clause, 0),
        other => Err(format!("`{other}` is no predicate on an argument")),
    }
}

/// The indices an operand restriction selects.
fn selector(clause: &Clause) -> Check {
    match clause.operands.get(1) {
        Some(Operand::Number(_)) => Ok(()),
        Some(Operand::Name(name)) if name == "every" => Ok(()),
        Some(Operand::Clause(after)) if after.name == "after" => {
            shape(after, 1)?;
            number(after, 0)
        }
        _ => Err("the selector is an index, `every` or `after(index)`".to_owned()),
    }
}

/// A predicate on the object an argument points to.
fn pointee_predicate(operand: Option<&Operand>) -> Check {
    let Some(Operand::Clause(clause)) = operand else {
        return Err("a pointee predicate is a clause".to_owned());
    };
    match clause.name.as_str() {
        "length" => {
            shape(clause, 1)?;
            number(clause, 0)
        }
        "type" => {
            shape(clause, 1)?;
            path(clause, 0)
        }
        "eq" => {
            shape(clause, 1)?;
            value(clause.operands.first())
        }
        "c_string" => {
            shape(clause, 1)?;
            text(clause, 0)
        }
        "every_field" => {
            shape(clause, 2)?;
            identifier(clause, 0)?;
            argument_predicate(clause.operands.get(1))
        }
        "fields" => {
            if clause.operands.is_empty() || clause.operands.len() % 2 != 0 {
                return Err("`fields` takes field and value pairs".to_owned());
            }
            let mut seen = BTreeSet::new();
            for pair in clause.operands.chunks(2) {
                let [field, field_value] = pair else {
                    return Err("`fields` takes field and value pairs".to_owned());
                };
                let Operand::Name(field) = field else {
                    return Err("a field is a name".to_owned());
                };
                if field.contains("::") || field.contains('<') || !seen.insert(field) {
                    return Err(format!(
                        "the field {field} is not one plain name given once"
                    ));
                }
                match field_value {
                    Operand::Clause(inner) if inner.name == "one_of" => alternatives(inner)?,
                    other => scalar(Some(other))?,
                }
            }
            Ok(())
        }
        other => Err(format!("`{other}` is no predicate on a pointee")),
    }
}

/// `one_of`: bare exact values or exact `bits` unions, at least two.
fn alternatives(clause: &Clause) -> Check {
    if clause.operands.len() < 2 {
        return Err("`one_of` names at least two alternatives".to_owned());
    }
    clause.operands.iter().try_for_each(|member| match member {
        Operand::Clause(inner) if inner.name == "bits" => bits(inner),
        other => scalar(Some(other)),
    })
}

/// `bits`: the exact union of at least one named constant.
fn bits(clause: &Clause) -> Check {
    if clause.operands.is_empty() {
        return Err("`bits` names at least one constant".to_owned());
    }
    (0..clause.operands.len()).try_for_each(|index| identifier(clause, index))
}

/// A bare scalar: a number or a constant's name or path.
fn scalar(operand: Option<&Operand>) -> Check {
    match operand {
        Some(Operand::Number(_) | Operand::Name(_)) => Ok(()),
        _ => Err("expected a bare number or constant".to_owned()),
    }
}

/// The value of `eq` or `ne`: a scalar or `size_of(type)`.
fn value(operand: Option<&Operand>) -> Check {
    match operand {
        Some(Operand::Clause(clause)) if clause.name == "size_of" => {
            shape(clause, 1)?;
            path(clause, 0)
        }
        other => scalar(other),
    }
}

fn shape(clause: &Clause, operands: usize) -> Check {
    if clause.operands.len() == operands {
        Ok(())
    } else {
        Err(format!(
            "`{}` takes {operands} operands, found {}",
            clause.name,
            clause.operands.len()
        ))
    }
}

fn path(clause: &Clause, index: usize) -> Check {
    clause
        .name_at(index)
        .map(|_| ())
        .ok_or_else(|| format!("operand {index} of `{}` is a name or path", clause.name))
}

fn identifier(clause: &Clause, index: usize) -> Check {
    match clause.name_at(index) {
        Some(name) if !name.contains("::") && !name.contains('<') => Ok(()),
        _ => Err(format!(
            "operand {index} of `{}` is one plain name",
            clause.name
        )),
    }
}

fn group_operand(clause: &Clause, index: usize) -> Check {
    match clause.name_at(index) {
        Some(name) if group(name).is_some() => Ok(()),
        _ => Err(format!(
            "operand {index} of `{}` is a target group of point 5.3 ({})",
            clause.name,
            GROUPS
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn word(clause: &Clause, index: usize, allowed: &[&str]) -> Check {
    match clause.name_at(index) {
        Some(name) if allowed.contains(&name) => Ok(()),
        _ => Err(format!(
            "operand {index} of `{}` is one of {}",
            clause.name,
            allowed.join(", ")
        )),
    }
}

fn number(clause: &Clause, index: usize) -> Check {
    clause
        .number_at(index)
        .map(|_| ())
        .ok_or_else(|| format!("operand {index} of `{}` is a number", clause.name))
}

fn count(clause: &Clause, index: usize) -> Check {
    match clause.number_at(index) {
        Some(count) if count > 0 => Ok(()),
        _ => Err(format!(
            "operand {index} of `{}` is a count of at least one",
            clause.name
        )),
    }
}

fn text(clause: &Clause, index: usize) -> Check {
    match clause.operands.get(index) {
        Some(Operand::Text(_)) => Ok(()),
        _ => Err(format!(
            "operand {index} of `{}` is a quoted text",
            clause.name
        )),
    }
}
