// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Typed validation of local configuration and whole policy deliveries.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;
use core::net::{IpAddr, SocketAddr};

use crate::{CellName, Position, Value};

mod catalogue;
mod diagnostic;
mod policy;
mod reader;
#[cfg(test)]
mod tests;
mod value;

pub use catalogue::{default_value, is_known, is_restart};
pub use diagnostic::{
    CellReason, SchemaError, SchemaErrorKind, SyntaxReason, render_cell_refusal, render_path,
};
pub use policy::{
    History, HistoryAction, PolicyDecision, PolicyDelivery, PolicyEnvelope, PolicyFile,
    PolicyInput, PolicyLayer, PolicyState, ReadFailure, ReleaseVersion, Requirement, Unmanaged,
    validate_policy,
};
pub use reader::{validate_local, validate_policy_source};

/// An owned source identity. Sites share the caller's immutable bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct SourceName(Arc<[u8]>);

impl SourceName {
    /// Wraps a byte-backed label supplied by the caller.
    #[must_use]
    pub fn new(bytes: Arc<[u8]>) -> Self {
        Self(bytes)
    }

    /// Returns the original label, which can contain non-UTF-8 bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Display for SourceName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        diagnostic::write_quoted(self.as_bytes(), formatter)
    }
}

impl fmt::Debug for SourceName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

/// The caller's bytes from one trusted, successfully read source.
#[derive(Clone, PartialEq, Eq)]
pub struct Read<'a> {
    /// Identity of the source.
    pub name: SourceName,
    /// Entire read, borrowed for the duration of validation.
    pub bytes: &'a [u8],
}

impl fmt::Debug for Read<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Read")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The outcome of discovering and reading one present local file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileOutcome<'a> {
    /// Successfully read from a trusted file.
    Read(Read<'a>),
    /// Failed to obtain the bytes.
    Unreadable(SourceName),
    /// Failed a trust check.
    Untrusted(SourceName),
}

/// A drop-in or policy directory failure, including an ancestor on the same walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DirectoryFailure {
    /// Failed to walk or list the directory.
    Unreadable(SourceName),
    /// Failed a trust check.
    Untrusted(SourceName),
    /// The listing exceeded the source count bound.
    TooMany(SourceName),
}

/// Local outcomes in the order established by the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalOutcomes<'a> {
    /// Main file outcome, if present.
    pub main: Option<FileOutcome<'a>>,
    /// Drop-in directory identity, if available.
    pub directory: Option<SourceName>,
    /// Directory failure preceding any obtained drop-ins.
    pub failure: Option<DirectoryFailure>,
    /// Drop-in outcomes already obtained, in bytewise name order.
    pub drop_ins: &'a [FileOutcome<'a>],
}

/// The layer whose source supplied a site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Local configuration.
    Local,
    /// Managed policy.
    Policy,
}

/// A positioned token in a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// Layer of the source.
    pub layer: Layer,
    /// Source identity.
    pub source: SourceName,
    /// Line and column.
    pub position: Position,
}

/// The origin of an explicit assignment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    /// Source and position of the key.
    pub key: Site,
    /// Position of the value in the same source.
    pub value: Position,
}

/// A cell configured by a source, including a cell with an empty header.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfiguredCell {
    /// Canonical name.
    pub name: CellName,
    /// Decoded spelling of the first configuring header.
    pub spelling: String,
    /// Site of the first configuring header.
    pub first: Site,
    /// Later configuring spellings and sites, in source order.
    pub additional: Vec<(String, Site)>,
}

/// An explicit validated value and its origin.
#[derive(Debug, PartialEq, Eq)]
pub struct Setting {
    path: &'static str,
    /// Canonical cell for a cell-scoped key.
    pub cell: Option<CellName>,
    /// Type-checked value.
    pub value: KnownValue,
    /// Sites of the assignment.
    pub origin: Origin,
}

impl Setting {
    /// The exact schema path, with a wildcard for a cell segment.
    #[must_use]
    pub fn path(&self) -> &'static str {
        self.path
    }
}

/// A supported cell protocol identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    /// AFS protocol version 3.
    Afs3,
}

/// Where a cell's discovery queries go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsScope {
    /// The host resolver.
    Host,
    /// Explicitly scoped DNS servers.
    Servers,
}

/// Network address families selected by configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Families {
    /// IPv4 and IPv6.
    Dual,
    /// IPv4 alone.
    Ipv4,
    /// IPv6 alone.
    Ipv6,
}

/// A reserved security setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecurityKey {
    /// Minimum security class.
    MinClass,
    /// Minimum protection level.
    MinLevel,
    /// Legacy fileserver behavior.
    LegacyFileservers,
    /// Anonymous access.
    Anonymous,
    /// Learned security state.
    Learned,
    /// `RxGK` behavior.
    Rxgk,
    /// Machine-wide FIPS behavior.
    Fips,
}

/// The decoded text of a reserved security assignment.
#[derive(Clone, PartialEq, Eq)]
pub struct SecurityText(String);

impl SecurityText {
    /// Borrows the text for use with a successful validation result.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecurityText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SecurityText")
            .finish_non_exhaustive()
    }
}

/// The typed representation of a schema setting or default.
#[derive(Clone, PartialEq, Eq)]
pub enum KnownValue {
    /// The configured home cell.
    HomeCell(CellName),
    /// Protocol identifier.
    Protocol(Protocol),
    /// Cell database endpoints in configured order.
    CellServers(Vec<SocketAddr>),
    /// Per-cell discovery switch.
    CellDiscovery(bool),
    /// DNS scope.
    DnsScope(DnsScope),
    /// Cell DNS endpoints in configured order.
    DnsServers(Vec<SocketAddr>),
    /// DNS interface name.
    DnsInterface(String),
    /// Selected address families.
    Families(Families),
    /// Machine discovery switch.
    DiscoveryEnabled(bool),
    /// Confirmed flat DNS list in configured order.
    FlatListConfirmed(Vec<IpAddr>),
    /// Discovery DNS endpoints in configured order.
    DiscoveryServers(Vec<SocketAddr>),
    /// Cache size in bytes.
    CacheSizeMax(u64),
    /// The default list supplied by the target's namespace rules.
    SysnameTargetDefault,
    /// Reserved security text.
    Security(SecurityKey, SecurityText),
}

impl fmt::Debug for KnownValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("KnownValue").finish_non_exhaustive()
    }
}

/// The cells a refusal rule covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every cell, including cells discovered later.
    All,
    /// One canonical cell.
    Cell(CellName),
}

/// Evidence of a reserved security value and its refusal scope.
#[derive(Debug, PartialEq, Eq)]
pub struct Rule {
    /// Security key that raised the rule.
    pub key: SecurityKey,
    /// Scope of the refusal.
    pub scope: Scope,
    /// Site of the value.
    pub value: Site,
}

impl Rule {
    /// Tests whether this rule applies to the supplied canonical cell.
    #[must_use]
    pub fn covers(&self, cell: &CellName) -> bool {
        self.scope == Scope::All || matches!(&self.scope, Scope::Cell(name) if name == cell)
    }
}

/// A collection of scoped refusals in source and definition order.
#[derive(Debug, PartialEq, Eq)]
pub struct RefusalRules(Vec<Rule>);

impl RefusalRules {
    /// Visits the rules in order.
    pub fn iter(&self) -> impl Iterator<Item = &Rule> {
        self.0.iter()
    }
}

/// The explicit settings of a successfully validated local configuration.
///
/// ```
/// use ironafs_config::{LocalOutcomes, validate_local};
///
/// let layer = validate_local(LocalOutcomes {
///     main: None, directory: None, failure: None, drop_ins: &[],
/// })?;
/// assert!(layer.settings().is_empty());
/// # Ok::<(), ironafs_config::LocalRefusal>(())
/// ```
///
/// Private construction keeps validation as the entry point.
///
/// ```compile_fail,E0451
/// use ironafs_config::{LocalLayer, RefusalRules};
/// fn local_layer_cannot_be_forged(rules: RefusalRules) -> LocalLayer {
///     LocalLayer { settings: Vec::new(), cells: Vec::new(), rules }
/// }
/// ```
///
/// ```compile_fail,E0308
/// use ironafs_config::{LocalLayer, LocalRefusal};
/// fn local_layer_cannot_be_forged(refusal: LocalRefusal) -> LocalLayer { refusal }
/// ```
///
/// ```compile_fail,E0061
/// use ironafs_config::{FileOutcome, SourceName};
/// fn failed_read(source: SourceName) { let _ = FileOutcome::Unreadable(source, b"bytes"); }
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct LocalLayer {
    settings: Vec<Setting>,
    cells: Vec<ConfiguredCell>,
    rules: RefusalRules,
}

impl LocalLayer {
    /// Explicit settings in source order.
    #[must_use]
    pub fn settings(&self) -> &[Setting] {
        &self.settings
    }

    /// Configured cells in the order first configured.
    #[must_use]
    pub fn cells(&self) -> &[ConfiguredCell] {
        &self.cells
    }

    /// Scoped refusals raised by reserved values.
    #[must_use]
    pub fn rules(&self) -> &RefusalRules {
        &self.rules
    }
}

/// The first local failure and all protective rules established by parsed files.
#[derive(Debug, PartialEq, Eq)]
pub struct LocalRefusal {
    first: Box<SchemaError>,
    rules: RefusalRules,
}

impl LocalRefusal {
    /// The first refusal in source and schema definition order.
    #[must_use]
    pub fn first(&self) -> &SchemaError {
        &self.first
    }

    /// Scoped refusals from all parsed sources in the bounded prefix.
    #[must_use]
    pub fn rules(&self) -> &RefusalRules {
        &self.rules
    }
}

impl fmt::Display for LocalRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.first(), formatter)
    }
}

impl core::error::Error for LocalRefusal {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        Some(self.first())
    }
}

/// A field of the stable policy envelope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeKey {
    /// Minimum required client version.
    MinClientVersion,
    /// Required schema paths.
    Required,
    /// Policy mode directive.
    Mode,
}

/// An envelope assignment's identity and origin, available on source success.
///
/// ```compile_fail,E0616
/// use ironafs_config::RawEnvelope;
/// fn raw_field(envelope: &RawEnvelope) { let _ = &envelope.raw; }
/// ```
///
/// ```compile_fail,E0624
/// use ironafs_config::RawEnvelope;
/// fn raw_borrow(envelope: &RawEnvelope) { let _ = envelope.raw(); }
/// ```
#[derive(PartialEq, Eq)]
pub struct RawEnvelope {
    /// Envelope field.
    pub field: EnvelopeKey,
    raw: Value,
    path: &'static str,
    form: catalogue::EnvelopeForm,
    /// Key and value sites.
    pub origin: Origin,
}

impl RawEnvelope {
    /// Borrows the decoded syntax value for whole-policy validation.
    pub(crate) fn raw(&self) -> &Value {
        &self.raw
    }
}

impl fmt::Debug for RawEnvelope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RawEnvelope")
            .field("field", &self.field)
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

/// Whether an ignored path is an unknown key, an unknown table, or retired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IgnoredKind {
    /// Unknown key assignment.
    UnknownKey,
    /// Root of an unknown table subtree.
    UnknownTable,
    /// A retired key assignment.
    Retired,
}

/// One ignored path and its first defining site.
#[derive(PartialEq, Eq)]
pub struct Ignored {
    /// Decoded path segments.
    pub path: Vec<String>,
    /// Site of the key or the header first creating the table.
    pub at: Site,
    /// How the path was classified.
    pub kind: IgnoredKind,
}

impl fmt::Debug for Ignored {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Ignored")
            .field("path", &diagnostic::EscapedPath(&self.path))
            .field("at", &self.at)
            .field("kind", &self.kind)
            .finish()
    }
}

/// The bounded ignored-path evidence from one policy file or a whole delivery.
#[derive(Debug, PartialEq, Eq)]
pub struct Unknowns {
    named: Vec<Ignored>,
    omitted: usize,
}

impl Unknowns {
    /// The first ignored paths, in definition order.
    #[must_use]
    pub fn named(&self) -> &[Ignored] {
        &self.named
    }

    /// Exact number of further ignored paths.
    #[must_use]
    pub fn omitted(&self) -> usize {
        self.omitted
    }
}

/// The per-source validation result and value-free evidence for policy.
///
/// ```
/// use ironafs_config::{EnvelopeKey, Read, SourceName, validate_policy_source};
///
/// let keys = validate_policy_source(Read {
///     name: SourceName::new(b"site.toml".as_slice().into()),
///     bytes: b"[policy]\nmode = true\n",
/// });
/// let values = keys.values().unwrap();
/// assert_eq!(values.envelope().first().map(|item| item.field), Some(EnvelopeKey::Mode));
/// ```
///
/// ```compile_fail,E0599
/// use ironafs_config::PolicyKeys;
/// fn failed_policy_hides_envelope(keys: &PolicyKeys) { let _ = keys.envelope(); }
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct PolicyKeys {
    source: SourceName,
    unknowns: Unknowns,
    outcome: PolicyOutcome,
}

#[derive(Debug, PartialEq, Eq)]
enum PolicyOutcome {
    Accepted(PolicyValues),
    Refused {
        failure: SchemaError,
        rules: RefusalRules,
    },
}

impl PolicyKeys {
    /// Identity of this file.
    #[must_use]
    pub fn source(&self) -> &SourceName {
        &self.source
    }

    /// The first syntax or schema failure, if this file failed.
    #[must_use]
    pub fn first_failure(&self) -> Option<&SchemaError> {
        self.values().err()
    }

    /// Ignored-path evidence from this file, including on schema refusal.
    #[must_use]
    pub fn unknowns(&self) -> &Unknowns {
        &self.unknowns
    }

    /// The explicit values of a successfully validated file.
    ///
    /// # Errors
    ///
    /// Returns the file's first failure on syntax or schema refusal.
    pub fn values(&self) -> Result<&PolicyValues, &SchemaError> {
        match &self.outcome {
            PolicyOutcome::Accepted(values) => Ok(values),
            PolicyOutcome::Refused { failure, .. } => Err(failure),
        }
    }

    /// Value-free rules raised by a parsed file.
    #[must_use]
    pub fn rules(&self) -> &RefusalRules {
        match &self.outcome {
            PolicyOutcome::Accepted(values) => values.rules(),
            PolicyOutcome::Refused { rules, .. } => rules,
        }
    }
}

/// Explicit assignments and configured cells from a successful source check.
#[derive(Debug, PartialEq, Eq)]
pub struct PolicyValues {
    settings: Vec<Setting>,
    presence: u32,
    cells: Vec<ConfiguredCell>,
    rules: RefusalRules,
    envelope: Vec<RawEnvelope>,
}

impl PolicyValues {
    /// Type-checked settings in definition order.
    #[must_use]
    pub fn settings(&self) -> &[Setting] {
        &self.settings
    }

    /// Configured cells in definition order.
    #[must_use]
    pub fn cells(&self) -> &[ConfiguredCell] {
        &self.cells
    }

    /// Scoped refusals raised by reserved values.
    #[must_use]
    pub fn rules(&self) -> &RefusalRules {
        &self.rules
    }

    /// Envelope field identities and their origins in definition order.
    #[must_use]
    pub fn envelope(&self) -> &[RawEnvelope] {
        &self.envelope
    }
}

/// Tests explicit presence on a complete checked managed delivery.
///
/// Pass exactly one successful projection per file from the same complete,
/// checked delivery. For a cell path, one configured cell with the setting
/// suffices.
#[must_use]
pub fn has_value(policy: &[&PolicyValues], path: &str) -> bool {
    catalogue::presence_bit(path)
        .is_some_and(|bit| policy.iter().any(|values| values.presence & bit != 0))
}
