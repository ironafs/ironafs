// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole-delivery policy validation and state selection.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt;

use super::catalogue::{SOURCES_MAX, UNKNOWN_REPORTED_MAX};
use super::diagnostic::source_failure;
use super::{
    ConfiguredCell, DirectoryFailure, Layer, Origin, PolicyKeys, PolicyOutcome, PolicyValues,
    RefusalRules, Rule, SchemaError, SchemaErrorKind, Scope, Setting, Site, SourceName, Unknowns,
};
use crate::{CellName, MAX_DEFINITIONS};

mod composition;
mod envelope;

use composition::Composition;

// The per-file summary can represent both a full named prefix and
// MAX_DEFINITIONS omitted records. The aggregate fits even at those bounds.
const _: () = assert!(
    SOURCES_MAX
        .checked_mul(UNKNOWN_REPORTED_MAX + MAX_DEFINITIONS)
        .is_some()
);

/// Policy file outcomes, in bytewise name order, as supplied by the caller.
#[derive(Debug, PartialEq, Eq)]
pub struct PolicyDelivery {
    /// Expected policy directory, also used to diagnose disappearance or overflow.
    pub directory: SourceName,
    /// A failure walking or listing the directory or one of its ancestors.
    pub failure: Option<DirectoryFailure>,
    /// File outcomes already obtained. No files and no directory failure means absence.
    pub files: Vec<PolicyFile>,
}

/// The outcome of one present policy file.
#[derive(Debug, PartialEq, Eq)]
pub enum PolicyFile {
    /// The result of checking a trusted file that was read.
    Checked(Box<PolicyKeys>),
    /// The file's bytes could not be obtained.
    Unreadable(SourceName),
    /// The file failed a trust check.
    Untrusted(SourceName),
}

/// History established by the caller before validating the delivery.
///
/// Only managed history can carry copy eligibility.
///
/// ```compile_fail,E0559
/// use ironafs_config::History;
/// let _ = History::Unmanaged { has_eligible_last_good: true };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum History {
    /// Clear flag and no eligible saved policy.
    Unmanaged,
    /// Managed or inconsistent storage history.
    Managed {
        /// Whether a verified, eligible saved policy is available.
        has_eligible_last_good: bool,
    },
}

/// Why policy is unmanaged.
#[derive(Debug, PartialEq, Eq)]
pub enum Unmanaged {
    /// No delivery and unmanaged history.
    Absent,
    /// A complete, compatible withdrawal directive.
    Directive(Origin),
}

/// Whether an unreadable delivery permits the eligible saved layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadFailure {
    /// Use the eligible saved layer and report degraded health.
    Degraded,
    /// Report failed health and withhold policy input.
    Failed,
}

/// The whole-delivery state and the information that can be used in that state.
#[derive(Debug, PartialEq, Eq)]
pub enum PolicyState {
    /// Defaults and accepted local configuration may be used.
    Unmanaged(Unmanaged),
    /// The complete layer passed all policy checks.
    Valid(PolicyLayer),
    /// At least one read failed and no incompatibility was established.
    Unreadable(Box<SchemaError>, ReadFailure),
    /// A proven incompatibility prevents policy input.
    Incompatible(Box<SchemaError>),
}

/// The history operation authorised by a policy state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryAction {
    /// Keep the existing flag and fallback eligibility.
    Keep,
    /// Apply and save the validated policy under managed history.
    Remember,
    /// Durably clear the managed flag and retire earlier copies.
    ClearAndRetire,
}

/// Which policy input the state permits for a subsequent merge.
#[derive(Debug, PartialEq, Eq)]
pub enum PolicyInput<'a> {
    /// Merge without managed policy.
    Unmanaged,
    /// Merge with the newly validated layer.
    Policy(&'a PolicyLayer),
    /// Merge with the verified eligible copy supplied by storage.
    LastGood,
}

impl PolicyState {
    /// Derives the storage action from the state.
    #[must_use]
    pub fn history_action(&self) -> HistoryAction {
        match self {
            Self::Valid(_) => HistoryAction::Remember,
            Self::Unmanaged(Unmanaged::Directive(_)) => HistoryAction::ClearAndRetire,
            Self::Unmanaged(Unmanaged::Absent) | Self::Unreadable(..) | Self::Incompatible(_) => {
                HistoryAction::Keep
            }
        }
    }

    /// Derives the permitted input without performing a merge.
    #[must_use]
    pub fn merge_input(&self) -> Option<PolicyInput<'_>> {
        match self {
            Self::Unmanaged(_) => Some(PolicyInput::Unmanaged),
            Self::Valid(layer) => Some(PolicyInput::Policy(layer)),
            Self::Unreadable(_, ReadFailure::Degraded) => Some(PolicyInput::LastGood),
            Self::Unreadable(_, ReadFailure::Failed) | Self::Incompatible(_) => None,
        }
    }
}

/// One delivery decision with its independent ignored-path report.
#[derive(Debug, PartialEq, Eq)]
pub struct PolicyDecision {
    /// The classified state.
    pub state: PolicyState,
    /// The single bounded report, including on absence or refusal.
    pub report: Unknowns,
}

/// A release version in numeric comparison order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReleaseVersion(pub [u32; 3]);

impl fmt::Debug for ReleaseVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReleaseVersion")
            .finish_non_exhaustive()
    }
}

/// A known required path and its referring array element.
#[derive(PartialEq, Eq)]
pub struct Requirement {
    /// Exact path in the schema catalogue.
    pub path: &'static str,
    /// Location of the array element.
    pub at: Site,
}

impl fmt::Debug for Requirement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Requirement")
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

/// The checked envelope of a managed policy.
#[derive(PartialEq, Eq)]
pub struct PolicyEnvelope {
    /// Explicit minimum version and its origin, if stated.
    pub minimum: Option<(ReleaseVersion, Origin)>,
    /// Explicit list origin, including for an empty list.
    pub required_origin: Option<Origin>,
    /// Checked requirements in array order.
    pub required: Vec<Requirement>,
}

impl fmt::Debug for PolicyEnvelope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PolicyEnvelope")
            .field(
                "minimum_origin",
                &self.minimum.as_ref().map(|(_, origin)| origin),
            )
            .field("required_origin", &self.required_origin)
            .field("required", &self.required)
            .finish_non_exhaustive()
    }
}

/// The complete, validated settings of one managed policy.
///
/// Private fields keep whole-delivery validation as the construction path.
///
/// ```compile_fail,E0451
/// use ironafs_config::{PolicyEnvelope, PolicyLayer, RefusalRules};
/// fn policy_layer_cannot_be_forged(envelope: PolicyEnvelope, rules: RefusalRules) -> PolicyLayer {
///     PolicyLayer { settings: Vec::new(), cells: Vec::new(), envelope, rules }
/// }
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct PolicyLayer {
    settings: Vec<Setting>,
    cells: Vec<ConfiguredCell>,
    envelope: PolicyEnvelope,
    rules: RefusalRules,
}

impl PolicyLayer {
    /// Explicit settings in source and definition order.
    #[must_use]
    pub fn settings(&self) -> &[Setting] {
        &self.settings
    }

    /// Configured cells in first configuring order.
    #[must_use]
    pub fn cells(&self) -> &[ConfiguredCell] {
        &self.cells
    }

    /// Checked envelope and its origins.
    #[must_use]
    pub fn envelope(&self) -> &PolicyEnvelope {
        &self.envelope
    }

    /// Scoped refusals raised by policy security values.
    #[must_use]
    pub fn rules(&self) -> &RefusalRules {
        &self.rules
    }

    /// Returns a policy refusal covering this canonical cell, if any.
    #[must_use]
    pub fn is_refused(&self, cell: &CellName) -> Option<&Rule> {
        self.rules
            .iter()
            .find(|rule| rule.scope != Scope::All && rule.covers(cell))
            .or_else(|| self.rules.iter().find(|rule| rule.scope == Scope::All))
    }
}

/// Classifies a delivery from caller-supplied file outcomes and history.
///
/// File outcomes are supplied in bytewise name order. The client must have a
/// plain release version to meet a stated minimum. The returned state derives
/// the permitted merge input and history action.
///
/// ```
/// use ironafs_config::{History, PolicyDelivery, PolicyFile, PolicyState, Read,
///                      SourceName, validate_policy, validate_policy_source};
///
/// let file = validate_policy_source(Read {
///     name: SourceName::new(b"site.toml".as_slice().into()),
///     bytes: b"[policy]\nrequired = [\"discovery.enabled\"]\n[discovery]\nenabled = false\n",
/// });
/// let decision = validate_policy(PolicyDelivery {
///     directory: SourceName::new(b"policy.d".as_slice().into()),
///     failure: None,
///     files: vec![PolicyFile::Checked(file.into())],
/// }, "1.0.0", History::Unmanaged);
/// assert!(matches!(decision.state, PolicyState::Valid(_)));
/// ```
#[must_use]
pub fn validate_policy(
    delivery: PolicyDelivery,
    client_version: &str,
    history: History,
) -> PolicyDecision {
    let mut attempt = Attempt {
        report: Unknowns {
            named: Vec::new(),
            omitted: 0,
        },
        files: Vec::new(),
        invalid: None,
        unreadable: None,
    };
    let absent = delivery.failure.is_none() && delivery.files.is_empty();
    attempt.inspect(delivery, history, absent);
    let state = if absent && history == History::Unmanaged {
        PolicyState::Unmanaged(Unmanaged::Absent)
    } else if let Some(reason) = attempt.invalid {
        PolicyState::Incompatible(reason)
    } else {
        match decide_present(attempt.files, attempt.unreadable, client_version, history) {
            Ok(state) => state,
            Err(reason) => PolicyState::Incompatible(reason),
        }
    };
    PolicyDecision {
        state,
        report: attempt.report,
    }
}

fn decide_present(
    files: Vec<PolicyValues>,
    unreadable: Option<Box<SchemaError>>,
    client_version: &str,
    history: History,
) -> Result<PolicyState, Box<SchemaError>> {
    let composition = Composition::new(files)?;
    let envelope = composition
        .envelope
        .check(client_version, composition.first_managed.as_ref())?;
    if let Some(reason) = unreadable {
        let availability = match history {
            History::Managed {
                has_eligible_last_good: true,
            } => ReadFailure::Degraded,
            _ => ReadFailure::Failed,
        };
        return Ok(PolicyState::Unreadable(reason, availability));
    }
    if let Some(origin) = envelope.directive {
        return Ok(PolicyState::Unmanaged(Unmanaged::Directive(origin)));
    }
    composition
        .envelope
        .check_presence(&envelope.managed, composition.presence)?;
    Ok(PolicyState::Valid(PolicyLayer {
        settings: composition.settings,
        cells: composition.cells,
        envelope: envelope.managed,
        rules: composition.rules,
    }))
}

struct Attempt {
    report: Unknowns,
    files: Vec<PolicyValues>,
    invalid: Option<Box<SchemaError>>,
    unreadable: Option<Box<SchemaError>>,
}

impl Attempt {
    fn inspect(&mut self, delivery: PolicyDelivery, history: History, absent: bool) {
        use SchemaErrorKind as Kind;
        match delivery.failure {
            Some(DirectoryFailure::Untrusted(source)) => self.failure(Kind::Untrusted, source),
            Some(DirectoryFailure::TooMany(source)) => self.failure(Kind::TooMany, source),
            _ if delivery.files.len() > SOURCES_MAX => {
                self.failure(Kind::TooMany, delivery.directory);
            }
            Some(DirectoryFailure::Unreadable(source)) => self.failure(Kind::Unreadable, source),
            None if absent && history != History::Unmanaged => {
                self.failure(Kind::PolicyAbsent, delivery.directory);
            }
            None => {}
        }
        for file in delivery.files.into_iter().take(SOURCES_MAX) {
            match file {
                PolicyFile::Checked(keys) => {
                    let PolicyKeys {
                        source,
                        unknowns,
                        outcome,
                    } = *keys;
                    if self.report.append_file(unknowns).is_none() {
                        self.failure(Kind::LimitExceeded, source);
                    }
                    match outcome {
                        PolicyOutcome::Accepted(values) if self.invalid.is_none() => {
                            self.files.push(values);
                        }
                        PolicyOutcome::Refused { failure, .. } if self.invalid.is_none() => {
                            self.invalid = Some(Box::new(failure));
                        }
                        _ => {}
                    }
                }
                PolicyFile::Unreadable(source) => self.failure(Kind::Unreadable, source),
                PolicyFile::Untrusted(source) => self.failure(Kind::Untrusted, source),
            }
        }
    }

    fn failure(&mut self, kind: SchemaErrorKind, source: SourceName) {
        let slot = match kind {
            SchemaErrorKind::Unreadable | SchemaErrorKind::PolicyAbsent => &mut self.unreadable,
            _ => &mut self.invalid,
        };
        if slot.is_none() {
            *slot = Some(Box::new(source_failure(Layer::Policy, kind, source)));
        }
    }
}

impl Unknowns {
    fn append_file(&mut self, file: Self) -> Option<()> {
        let remaining = UNKNOWN_REPORTED_MAX.checked_sub(self.named.len())?;
        let taken = remaining.min(file.named.len());
        let dropped = file.named.len().checked_sub(taken)?;
        self.omitted = self
            .omitted
            .checked_add(file.omitted)?
            .checked_add(dropped)?;
        self.named.extend(file.named.into_iter().take(taken));
        Some(())
    }
}

struct LocatedSite {
    file: usize,
    site: Site,
}

impl LocatedSite {
    fn order(&self) -> (usize, crate::Position) {
        (self.file, self.site.position)
    }
}

fn positioned(
    site: Site,
    kind: SchemaErrorKind,
    related: Option<Site>,
    path: Option<Vec<alloc::string::String>>,
    (expected, hint): (&'static str, &'static str),
) -> Box<SchemaError> {
    Box::new(SchemaError {
        kind,
        layer: site.layer,
        source: site.source,
        position: Some(site.position),
        related,
        path,
        expected,
        hint,
        suggestions: Vec::new(),
    })
}
