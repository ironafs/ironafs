// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Policy envelope form, compatibility, and completeness checks.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::catalogue::{EnvelopeForm, presence_bit, required_path};
use super::super::value::{enum_value, string};
use super::super::{Origin, RawEnvelope, SchemaError, SchemaErrorKind as Kind, Site};
use super::composition::duplicate;
use super::{LocatedSite, PolicyEnvelope, ReleaseVersion, Requirement, positioned};
use crate::{Position, Scalar, Value};

#[derive(Default)]
pub(super) struct EnvelopeAssignments {
    minimum: Option<Assignment>,
    required: Option<(Assignment, usize)>,
    mode: Option<(Assignment, &'static str)>,
}

struct Assignment {
    file: usize,
    raw: RawEnvelope,
}

pub(super) struct CheckedEnvelope {
    pub(super) managed: PolicyEnvelope,
    pub(super) directive: Option<Origin>,
}

impl EnvelopeAssignments {
    pub(super) fn insert(&mut self, file: usize, raw: RawEnvelope) -> Option<Box<SchemaError>> {
        let assignment = Assignment { file, raw };
        let previous = match assignment.raw.form {
            EnvelopeForm::VersionTriple => match &mut self.minimum {
                Some(first) => (first, &assignment),
                slot => {
                    *slot = Some(assignment);
                    return None;
                }
            },
            EnvelopeForm::DistinctPathList { max } => match &mut self.required {
                Some((first, _)) => (first, &assignment),
                slot => {
                    *slot = Some((assignment, max));
                    return None;
                }
            },
            EnvelopeForm::ExactMode(mode) => match &mut self.mode {
                Some((first, _)) => (first, &assignment),
                slot => {
                    *slot = Some((assignment, mode));
                    return None;
                }
            },
        };
        Some(duplicate(
            previous.1.raw.origin.key.clone(),
            previous.0.raw.origin.key.clone(),
            diagnostic_path(previous.1.raw.path),
        ))
    }

    pub(super) fn check(
        &self,
        client_version: &str,
        first_managed: Option<&LocatedSite>,
    ) -> Result<CheckedEnvelope, Box<SchemaError>> {
        let minimum = self.minimum.as_ref().map(Assignment::version).transpose()?;
        let required = self
            .required
            .as_ref()
            .map(|(field, max)| field.requirements(*max))
            .transpose()?;
        let mode = self
            .mode
            .as_ref()
            .map(|(field, spelling)| field.mode(spelling))
            .transpose()?;

        if let Some((field, minimum)) = minimum.as_ref()
            && release_version(client_version).is_none_or(|client| client < *minimum)
        {
            return Err(field.failure(
                Kind::NewerMinimum,
                field.raw.origin.value,
                None,
                (
                    "a minimum met by this client release",
                    "install a release meeting the minimum",
                ),
            ));
        }

        let requirements = check_known(required.as_ref())?;
        if let Some(mode) = mode {
            let directive = LocatedSite {
                file: mode.file,
                site: mode.at(mode.raw.origin.value),
            };
            if let Some(requirement) = requirements.first()
                && let Some((field, _)) = &self.required
            {
                return Err(mixed(
                    &directive,
                    &LocatedSite {
                        file: field.file,
                        site: requirement.at.clone(),
                    },
                ));
            }
            if let Some(first) = first_managed {
                return Err(mixed(&directive, first));
            }
        }

        Ok(CheckedEnvelope {
            managed: PolicyEnvelope {
                minimum: minimum.map(|(field, version)| (version, field.raw.origin.clone())),
                required_origin: required.map(|(field, _)| field.raw.origin.clone()),
                required: requirements,
            },
            directive: mode.map(|field| field.raw.origin.clone()),
        })
    }

    pub(super) fn check_presence(
        &self,
        envelope: &PolicyEnvelope,
        presence: u32,
    ) -> Result<(), Box<SchemaError>> {
        if let Some((field, _)) = &self.required {
            for requirement in &envelope.required {
                if presence_bit(requirement.path).is_none_or(|bit| presence & bit == 0) {
                    return Err(field.failure(
                        Kind::MissingRequirement,
                        requirement.at.position,
                        None,
                        (
                            "an explicit policy value for the required key",
                            "set the required key in policy",
                        ),
                    ));
                }
            }
        }
        Ok(())
    }
}

type RequiredElements<'a> = (&'a Assignment, Vec<(&'a str, Position)>);

fn check_known(
    required: Option<&RequiredElements<'_>>,
) -> Result<Vec<Requirement>, Box<SchemaError>> {
    let Some((field, elements)) = required else {
        return Ok(Vec::new());
    };
    elements
        .iter()
        .map(|&(path, position)| {
            let path = required_path(path).ok_or_else(|| {
                field.failure(
                    Kind::UnknownRequirement,
                    position,
                    None,
                    (
                        "a known non-envelope schema path",
                        "check the required key against this client's schema",
                    ),
                )
            })?;
            Ok(Requirement {
                path,
                at: field.at(position),
            })
        })
        .collect()
}

impl Assignment {
    fn version(&self) -> Result<(&Self, ReleaseVersion), Box<SchemaError>> {
        let text = string(self.raw.raw())
            .ok_or_else(|| self.form_failure(Kind::WrongType, self.raw.origin.value, None))?;
        let version = release_version(text)
            .ok_or_else(|| self.form_failure(Kind::InvalidVersion, self.raw.origin.value, None))?;
        Ok((self, version))
    }

    fn requirements(&self, max: usize) -> Result<RequiredElements<'_>, Box<SchemaError>> {
        let value_position = self.raw.origin.value;
        let Value::Array(elements) = self.raw.raw() else {
            return Err(self.form_failure(Kind::WrongType, value_position, None));
        };
        if elements.len() > max {
            return Err(self.form_failure(Kind::OutOfRange, value_position, None));
        }
        let mut seen = BTreeMap::new();
        let mut paths = Vec::new();
        for element in elements {
            let position = element.position;
            let Scalar::String(path) = &element.value else {
                return Err(self.form_failure(Kind::WrongType, value_position, None));
            };
            if !schema_path(path) {
                return Err(self.form_failure(Kind::InvalidRequirementPath, position, None));
            }
            if let Some(first) = seen.insert(path, position) {
                return Err(self.form_failure(
                    Kind::DuplicateElement,
                    position,
                    Some(self.at(first)),
                ));
            }
            paths.push((path.as_str(), position));
        }
        Ok((self, paths))
    }

    fn mode(&self, spelling: &str) -> Result<&Self, Box<SchemaError>> {
        enum_value(self.raw.raw(), &[(spelling, ())])
            .map_err(|kind| self.form_failure(kind, self.raw.origin.value, None))?;
        Ok(self)
    }

    fn at(&self, position: Position) -> Site {
        Site {
            position,
            ..self.raw.origin.key.clone()
        }
    }

    fn form_failure(
        &self,
        kind: Kind,
        position: Position,
        related: Option<Site>,
    ) -> Box<SchemaError> {
        self.failure(kind, position, related, self.raw.form.expectation())
    }

    fn failure(
        &self,
        kind: Kind,
        position: Position,
        related: Option<Site>,
        guidance: (&'static str, &'static str),
    ) -> Box<SchemaError> {
        positioned(
            self.at(position),
            kind,
            related,
            Some(diagnostic_path(self.raw.path)),
            guidance,
        )
    }
}

fn mixed(directive: &LocatedSite, other: &LocatedSite) -> Box<SchemaError> {
    let (earlier, later, path) = if directive.order() < other.order() {
        (directive, other, None)
    } else {
        (other, directive, Some(diagnostic_path("policy.mode")))
    };
    positioned(
        later.site.clone(),
        Kind::MixedDirective,
        Some(earlier.site.clone()),
        path,
        (
            "a withdrawal directive without managed assignments or configured cells",
            "deliver the directive alone",
        ),
    )
}

fn diagnostic_path(path: &'static str) -> Vec<String> {
    path.split('.').map(String::from).collect()
}

fn release_version(text: &str) -> Option<ReleaseVersion> {
    // Three u32 decimal components and two separators.
    if text.len() > 32 {
        return None;
    }
    let mut parts = text.split('.');
    let mut component = || {
        let part = parts.next()?;
        if part.is_empty()
            || (part.starts_with('0') && part.len() != 1)
            || !part.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        part.parse::<u32>().ok()
    };
    let triple = ReleaseVersion([component()?, component()?, component()?]);
    parts.next().is_none().then_some(triple)
}

fn schema_path(path: &str) -> bool {
    let mut segments = path.split('.').peekable();
    let cell_path = segments.next_if_eq(&"cells").is_some();
    if cell_path && segments.next_if_eq(&"*").is_none() && segments.peek().is_some() {
        return false;
    }
    segments.all(|segment| {
        segment == "*" || (!segment.is_empty() && segment.chars().all(crate::syntax::is_bare))
    })
}
