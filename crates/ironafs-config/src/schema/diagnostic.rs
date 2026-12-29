// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Diagnostic categories, safe projections and escaping for schema validation.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use super::{Layer, Rule, Site, SourceName};
use crate::{CellName, CellNameError, Expected, Feature, Position, SyntaxError, SyntaxErrorKind};

/// A syntax refusal stripped of input values.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntaxReason {
    /// File byte cap exceeded.
    FileTooLarge,
    /// Invalid UTF-8.
    InvalidUtf8,
    /// Carriage return without a following line feed.
    BareCarriageReturn,
    /// Disallowed control character.
    ControlCharacter,
    /// Bidirectional control character.
    BidiControl,
    /// Line byte cap exceeded.
    LineTooLong,
    /// Unsupported TOML construct.
    Unsupported,
    /// Unsupported string escape.
    UnsupportedEscape,
    /// The grammar expected a different token.
    Unexpected(Expected),
    /// No closing quote.
    UnterminatedString,
    /// Decoded key byte cap exceeded.
    KeyTooLong,
    /// Decoded string byte cap exceeded.
    StringTooLong,
    /// Header depth cap exceeded.
    TooDeep,
    /// Array element cap exceeded.
    TooManyElements,
    /// Definition cap exceeded.
    TooManyDefinitions,
    /// Leading zero in an integer.
    LeadingZero,
    /// Underscore outside two integer digits.
    MisplacedUnderscore,
    /// Integer outside its signed range.
    IntegerOutOfRange,
    /// The token is not a syntax value.
    InvalidValue,
    /// Repeated table or key.
    Redefined,
    /// Header passes through an assigned key.
    NotATable,
}

/// A cell-name refusal stripped of input octets.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellReason {
    /// Empty name.
    Empty,
    /// Two trailing dots.
    TwoFinalDots,
    /// Name byte cap exceeded.
    TooLong,
    /// Empty label.
    EmptyLabel,
    /// Label byte cap exceeded.
    LabelTooLong,
    /// An underscore in a label.
    Underscore,
    /// A non-ASCII byte.
    NotAscii,
    /// A disallowed ASCII byte.
    InvalidOctet,
    /// Hyphen at either edge of a label.
    HyphenAtLabelEdge,
}

/// A source or schema refusal. Payloads identify categories, paths or sites.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemaErrorKind {
    /// Whole-file syntax refusal.
    Syntax(SyntaxReason),
    /// The caller could not obtain the bytes.
    Unreadable,
    /// The caller's trust check failed.
    Untrusted,
    /// Directory source count exceeded the cap.
    TooMany,
    /// Unknown key for the layer.
    UnknownKey,
    /// Unknown table for the layer.
    UnknownTable,
    /// Retired schema path.
    #[non_exhaustive]
    Retired {
        /// Live replacement path.
        replacement: &'static str,
    },
    /// A value was assigned where the schema defines a table.
    ExpectedTable,
    /// A header defined or passed through a known value.
    ExpectedValue,
    /// The value has a different syntax type.
    WrongType,
    /// The value or element count is outside its supported range.
    OutOfRange,
    /// The enumeration value is unsupported.
    UnsupportedEnum,
    /// The value is not a supported literal address.
    InvalidAddress,
    /// The port is outside its permitted decimal form or range.
    InvalidPort,
    /// An invalid interface name.
    InvalidInterface,
    /// Explicit namespace values await the per-name rules.
    SysnameRulesPending,
    /// An earlier list element specifies the same decoded endpoint.
    DuplicateElement,
    /// The cell constructor refused a decoded name.
    #[non_exhaustive]
    InvalidCell {
        /// Value-free refusal category.
        reason: CellReason,
        /// Decoded byte offset.
        offset: usize,
    },
    /// Two decoded spellings name one canonical cell in a source or policy delivery.
    CellAlias,
    /// A canonical key is assigned twice in one layer.
    DuplicateKey,
    /// A validator bound was exceeded.
    LimitExceeded,
    /// Managed policy disappeared.
    PolicyAbsent,
    /// A minimum is not a plain release triple.
    InvalidVersion,
    /// A minimum is newer than the client release.
    NewerMinimum,
    /// An envelope path does not have schema-path form.
    InvalidRequirementPath,
    /// A required path is unknown or cannot be required.
    UnknownRequirement,
    /// A known required path has no explicit policy witness.
    MissingRequirement,
    /// The withdrawal directive accompanies managed policy settings.
    MixedDirective,
}

/// A refusal of a source or a whole configuration layer.
#[derive(PartialEq, Eq)]
pub struct SchemaError {
    pub(super) kind: SchemaErrorKind,
    pub(super) layer: Layer,
    pub(super) source: SourceName,
    pub(super) position: Option<Position>,
    pub(super) related: Option<Site>,
    pub(super) path: Option<Vec<String>>,
    pub(super) expected: &'static str,
    pub(super) hint: &'static str,
    pub(super) suggestions: Vec<&'static str>,
}

impl SchemaError {
    /// Why the source was refused.
    #[must_use]
    pub fn kind(&self) -> &SchemaErrorKind {
        &self.kind
    }

    /// Which layer supplied the source.
    #[must_use]
    pub fn layer(&self) -> Layer {
        self.layer
    }

    /// Identity of the source.
    #[must_use]
    pub fn source_name(&self) -> &SourceName {
        &self.source
    }

    /// Token position, when applicable.
    #[must_use]
    pub fn position(&self) -> Option<Position> {
        self.position
    }

    /// Earlier site involved in the refusal, when applicable.
    #[must_use]
    pub fn related(&self) -> Option<&Site> {
        self.related.as_ref()
    }

    /// Decoded key or table path, when available.
    #[must_use]
    pub fn path(&self) -> Option<&[String]> {
        self.path.as_deref()
    }

    /// What the schema expects.
    #[must_use]
    pub fn expected(&self) -> &'static str {
        self.expected
    }

    /// A corrective hint.
    #[must_use]
    pub fn hint(&self) -> &'static str {
        self.hint
    }

    /// Suggested live local paths in ranked order.
    #[must_use]
    pub fn suggestions(&self) -> &[&'static str] {
        &self.suggestions
    }
}

impl fmt::Debug for SchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SchemaError")
            .field("kind", &self.kind)
            .field("layer", &self.layer)
            .field("source", &self.source)
            .field("position", &self.position)
            .field("related", &self.related)
            .field("path", &self.path.as_deref().map(EscapedPath))
            .field("expected", &self.expected)
            .field("hint", &self.hint)
            .field("suggestions", &self.suggestions)
            .finish()
    }
}

pub(super) struct EscapedPath<'a>(pub(super) &'a [String]);

impl fmt::Debug for EscapedPath<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        render_path(self.0, formatter)
    }
}

impl fmt::Display for SchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.source)?;
        if let Some(position) = self.position {
            write!(
                formatter,
                " at line {}, column {}",
                position.line, position.column
            )?;
        }
        formatter.write_str(": ")?;
        match (self.layer, self.kind) {
            (Layer::Policy, SchemaErrorKind::TooMany) => {
                formatter.write_str("too many policy sources: ")?;
            }
            (Layer::Policy, SchemaErrorKind::Untrusted) => {
                formatter.write_str("untrusted policy source: ")?;
            }
            _ => {}
        }
        if let Some(path) = &self.path {
            render_path(path, formatter)?;
            formatter.write_str(": ")?;
        }
        write!(formatter, "expected {}, {}", self.expected, self.hint)?;
        if let Some(related) = &self.related {
            write!(
                formatter,
                " (earlier occurrence in {} at line {}, column {})",
                related.source, related.position.line, related.position.column
            )?;
        }
        if let SchemaErrorKind::Retired { replacement } = self.kind {
            write!(formatter, " (replacement: {replacement})")?;
        }
        if !self.suggestions.is_empty() {
            formatter.write_str(" (try ")?;
            for (index, suggestion) in self.suggestions.iter().enumerate() {
                if index != 0 {
                    formatter.write_str(", ")?;
                }
                formatter.write_str(suggestion)?;
            }
            formatter.write_str(")")?;
        }
        Ok(())
    }
}

impl core::error::Error for SchemaError {}

#[expect(
    clippy::too_many_lines,
    reason = "the exhaustive projection keeps syntax categories and value-free guidance together"
)]
pub(super) fn syntax_error(layer: Layer, source: SourceName, error: SyntaxError) -> SchemaError {
    use SyntaxReason as Reason;
    let (reason, expected, hint, first) = match error.kind() {
        SyntaxErrorKind::FileTooLarge => (
            Reason::FileTooLarge,
            "a file of at most 262144 bytes",
            "reduce the file size",
            None,
        ),
        SyntaxErrorKind::InvalidUtf8 => (
            Reason::InvalidUtf8,
            "valid UTF-8",
            "save the file as UTF-8",
            None,
        ),
        SyntaxErrorKind::BareCarriageReturn => (
            Reason::BareCarriageReturn,
            "a line feed or carriage-return line feed",
            "use a line feed or carriage-return line feed",
            None,
        ),
        SyntaxErrorKind::ControlCharacter(_) => (
            Reason::ControlCharacter,
            "a permitted character",
            "remove the control character",
            None,
        ),
        SyntaxErrorKind::BidiControl(_) => (
            Reason::BidiControl,
            "a character without bidirectional formatting",
            "remove the formatting control",
            None,
        ),
        SyntaxErrorKind::LineTooLong => (
            Reason::LineTooLong,
            "a line of at most 4096 bytes",
            "shorten the line",
            None,
        ),
        SyntaxErrorKind::Unsupported(feature) => {
            let reason = if matches!(feature, Feature::Escape(_)) {
                Reason::UnsupportedEscape
            } else {
                Reason::Unsupported
            };
            (reason, feature_expectation(feature), feature.hint(), None)
        }
        SyntaxErrorKind::Unexpected { expected, .. } => (
            Reason::Unexpected(expected),
            expected.description(),
            "check the configuration syntax",
            None,
        ),
        SyntaxErrorKind::UnterminatedString => (
            Reason::UnterminatedString,
            "a closing double quote",
            "end the string on the same line",
            None,
        ),
        SyntaxErrorKind::KeyTooLong => (
            Reason::KeyTooLong,
            "a key of at most 255 decoded bytes",
            "shorten the key",
            None,
        ),
        SyntaxErrorKind::StringTooLong => (
            Reason::StringTooLong,
            "a string of at most 1024 decoded bytes",
            "shorten the string",
            None,
        ),
        SyntaxErrorKind::TooDeep => (
            Reason::TooDeep,
            "a header of at most eight segments",
            "shorten the table path",
            None,
        ),
        SyntaxErrorKind::TooManyElements => (
            Reason::TooManyElements,
            "an array of at most 256 elements",
            "remove array elements",
            None,
        ),
        SyntaxErrorKind::TooManyDefinitions => (
            Reason::TooManyDefinitions,
            "at most 4096 definitions per file",
            "remove definitions or use separate files",
            None,
        ),
        SyntaxErrorKind::LeadingZero => (
            Reason::LeadingZero,
            "a decimal integer without a leading zero",
            "remove leading zeros",
            None,
        ),
        SyntaxErrorKind::MisplacedUnderscore => (
            Reason::MisplacedUnderscore,
            "underscores only between decimal digits",
            "remove the misplaced underscore",
            None,
        ),
        SyntaxErrorKind::IntegerOutOfRange => (
            Reason::IntegerOutOfRange,
            "a signed 64-bit integer",
            "use a smaller magnitude",
            None,
        ),
        SyntaxErrorKind::InvalidValue => (
            Reason::InvalidValue,
            "a string, integer, boolean or array",
            "use a supported value",
            None,
        ),
        SyntaxErrorKind::Redefined { first } => (
            Reason::Redefined,
            "one definition of the path",
            "remove the repeated definition",
            Some(first),
        ),
        SyntaxErrorKind::NotATable { first } => (
            Reason::NotATable,
            "a table along the header path",
            "use a path that does not hold a value",
            Some(first),
        ),
    };
    SchemaError {
        kind: SchemaErrorKind::Syntax(reason),
        layer,
        position: error.position(),
        related: first.map(|position| Site {
            layer,
            source: source.clone(),
            position,
        }),
        source,
        path: None,
        expected,
        hint,
        suggestions: Vec::new(),
    }
}

pub(super) fn source_failure(
    layer: Layer,
    kind: SchemaErrorKind,
    source: SourceName,
) -> SchemaError {
    let (expected, hint) = match (layer, kind) {
        (_, SchemaErrorKind::Unreadable) => {
            ("a readable source", "check that the source can be read")
        }
        (_, SchemaErrorKind::Untrusted) => (
            "a trusted source",
            "check source ownership, permissions and file type",
        ),
        (Layer::Policy, SchemaErrorKind::PolicyAbsent) => (
            "the previously managed policy",
            "restore the policy at the expected directory",
        ),
        (Layer::Policy, SchemaErrorKind::LimitExceeded) => (
            "a report within the policy bounds",
            "reduce the number of policy definitions",
        ),
        (Layer::Policy, _) => ("at most 64 policy files", "remove excess policy files"),
        (Layer::Local, _) => ("at most 64 drop-ins", "remove excess drop-ins"),
    };
    SchemaError {
        kind,
        layer,
        source,
        position: None,
        related: None,
        path: None,
        expected,
        hint,
        suggestions: Vec::new(),
    }
}

pub(super) fn feature_expectation(feature: Feature) -> &'static str {
    match feature {
        Feature::ByteOrderMark => "valid UTF-8 without a byte order mark",
        Feature::LiteralString | Feature::MultiLineString => "a single-line double-quoted string",
        Feature::InlineTable | Feature::ArrayOfTables => "an ordinary table header",
        Feature::DottedKey => "one key segment",
        Feature::Float | Feature::NonDecimalInteger | Feature::PlusSign => "a decimal integer",
        Feature::DateTime => "a quoted date or time",
        Feature::Escape(_) => "a permitted string escape",
        Feature::MixedArray => "elements of one syntax type",
        Feature::NestedArray => "scalar array elements",
        Feature::EmptyKey => "a nonempty key",
    }
}

pub(super) fn cell_kind(error: CellNameError) -> SchemaErrorKind {
    let (reason, offset) = match error {
        CellNameError::Empty { offset } => (CellReason::Empty, offset),
        CellNameError::TwoFinalDots { offset } => (CellReason::TwoFinalDots, offset),
        CellNameError::TooLong { offset } => (CellReason::TooLong, offset),
        CellNameError::EmptyLabel { offset } => (CellReason::EmptyLabel, offset),
        CellNameError::LabelTooLong { offset } => (CellReason::LabelTooLong, offset),
        CellNameError::Underscore { offset } => (CellReason::Underscore, offset),
        CellNameError::NotAscii { offset } => (CellReason::NotAscii, offset),
        CellNameError::InvalidOctet { offset, .. } => (CellReason::InvalidOctet, offset),
        CellNameError::HyphenAtLabelEdge { offset } => (CellReason::HyphenAtLabelEdge, offset),
    };
    SchemaErrorKind::InvalidCell { reason, offset }
}

pub(super) fn write_quoted(bytes: &[u8], out: &mut impl fmt::Write) -> fmt::Result {
    out.write_char('"')?;
    for &byte in bytes {
        match byte {
            b'"' | b'\\' => {
                out.write_char('\\')?;
                out.write_char(char::from(byte))?;
            }
            b' '..=b'~' => out.write_char(char::from(byte))?,
            _ => write!(out, "\\x{byte:02x}")?,
        }
    }
    out.write_char('"')
}

/// Writes a decoded path with escaped segments.
///
/// # Errors
///
/// Returns the writer's first formatting error.
pub fn render_path(path: &[String], out: &mut impl fmt::Write) -> fmt::Result {
    for (index, segment) in path.iter().enumerate() {
        if index != 0 {
            out.write_char('.')?;
        }
        if !segment.is_empty() && segment.chars().all(crate::syntax::is_bare) {
            out.write_str(segment)?;
        } else {
            write_quoted(segment.as_bytes(), out)?;
        }
    }
    Ok(())
}

/// Writes a cell refusal without exposing the security value.
///
/// # Errors
///
/// Returns the writer's first formatting error.
pub fn render_cell_refusal(cell: &CellName, rule: &Rule, out: &mut impl fmt::Write) -> fmt::Result {
    let key =
        super::catalogue::security_path(rule.key, matches!(&rule.scope, super::Scope::Cell(_)))
            .unwrap_or("security key");
    write!(
        out,
        "cell {cell} refused by {key} in {} at line {}, column {}: expected a supported security setting, review the configured security floor",
        rule.value.source, rule.value.position.line, rule.value.position.column
    )
}
