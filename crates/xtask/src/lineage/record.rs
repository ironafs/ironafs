// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded reader for the versioned controller transition record.

use crate::{
    hex::hex_bytes,
    json::{self, Role, Value},
    oid::Oid,
    patch_text::{Operation, valid_path, valid_task},
    tree_delta::{DeltaEntry, Mode},
};

const PARENTS: usize = 16;
const CHANGES: usize = 512;

/// Identifies a specific state in one task. Transition zero is the baseline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pointer {
    pub(crate) task: String,
    pub(crate) transition: u64,
    pub(crate) tree: Oid,
}

/// Controller-supplied policy and deployed checker SHA-256 pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pins {
    pub(crate) policy: [u8; 32],
    pub(crate) checker: [u8; 32],
}

/// Author identity and serving evidence from the controller's intake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Author {
    pub(crate) id: String,
    pub(crate) served_model: Option<String>,
    pub(crate) glm: bool,
}

/// The two deciding results that can support acceptance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Green,
    ExpectedRed,
}

/// The persisted transition claim. Parsing does not establish provenance.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) result: Pointer,
    pub(crate) parents: Vec<Pointer>,
    pub(crate) patch: [u8; 32],
    pub(crate) changes: Vec<DeltaEntry>,
    pub(crate) author: Author,
    pub(crate) receipt: [u8; 32],
    pub(crate) outcome: Outcome,
    pub(crate) pins: Pins,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Json(json::ParseError),
    Field(&'static str),
    Baseline,
    Task,
    Journal,
    Closed,
    Predecessor,
    Parents,
    Policy,
    Checker,
    Applied,
    Author,
    Evidence,
}

impl Record {
    /// Parses one complete record, with exact keys and no duplicate members.
    ///
    /// # Errors
    ///
    /// Refuses malformed, nonconforming and oversized records.
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, Refusal> {
        let value = json::parse_limited(bytes, Role::Lineage).map_err(Refusal::Json)?;
        let pins = Pins {
            policy: digest(&value, "policy")?,
            checker: digest(&value, "checker")?,
        };
        exact(
            &value,
            &[
                "version", "result", "parents", "patch", "changes", "author", "receipt", "outcome",
                "policy", "checker",
            ],
            "record",
        )?;
        if !matches!(value.get("version"), Some(Value::Number(v)) if v == "1") {
            return Err(Refusal::Field("version"));
        }
        let result = pointer(field(&value, "result")?)?;
        let parents = array(&value, "parents", PARENTS)?
            .iter()
            .map(pointer)
            .collect::<Result<Vec<_>, _>>()?;
        let first = parents.first().ok_or(Refusal::Field("parents"))?;
        if first.task != result.task || first.transition.checked_add(1) != Some(result.transition) {
            return Err(Refusal::Field("transition"));
        }
        for (index, parent) in parents.iter().enumerate() {
            if parents
                .iter()
                .take(index)
                .any(|prior| prior.task == parent.task)
            {
                return Err(Refusal::Field("parents"));
            }
        }
        let changes = array(&value, "changes", CHANGES)?
            .iter()
            .map(change)
            .collect::<Result<Vec<_>, _>>()?;
        if !changes.is_sorted_by(|a, b| a.path < b.path) {
            return Err(Refusal::Field("changes order"));
        }
        Ok(Self {
            result,
            parents,
            changes,
            pins,
            patch: digest(&value, "patch")?,
            author: author(field(&value, "author")?)?,
            receipt: digest(&value, "receipt")?,
            outcome: match text(&value, "outcome")? {
                "green" => Outcome::Green,
                "expected-red" => Outcome::ExpectedRed,
                _ => return Err(Refusal::Field("outcome")),
            },
        })
    }
}

fn exact(value: &Value, keys: &[&str], name: &'static str) -> Result<(), Refusal> {
    if json::unique_members(value).is_ok_and(|members| json::exact_keys(&members, keys)) {
        Ok(())
    } else {
        Err(Refusal::Field(name))
    }
}

fn field<'a>(value: &'a Value, name: &'static str) -> Result<&'a Value, Refusal> {
    value.get(name).ok_or(Refusal::Field(name))
}

fn text<'a>(value: &'a Value, name: &'static str) -> Result<&'a str, Refusal> {
    field(value, name)?.as_str().ok_or(Refusal::Field(name))
}

fn array<'a>(value: &'a Value, name: &'static str, cap: usize) -> Result<&'a [Value], Refusal> {
    field(value, name)?
        .as_array()
        .filter(|items| items.len() <= cap)
        .ok_or(Refusal::Field(name))
}

fn digest(value: &Value, name: &'static str) -> Result<[u8; 32], Refusal> {
    hex_bytes(text(value, name)?)
        .filter(|digest| *digest != [0; 32])
        .ok_or(Refusal::Field(name))
}

fn oid(value: &Value, name: &'static str) -> Result<Oid, Refusal> {
    Oid::new(text(value, name)?).ok_or(Refusal::Field(name))
}

fn pointer(value: &Value) -> Result<Pointer, Refusal> {
    exact(value, &["task", "transition", "tree"], "pointer")?;
    let task = text(value, "task")?;
    if !valid_task(task) {
        return Err(Refusal::Field("task"));
    }
    let Value::Number(transition) = field(value, "transition")? else {
        return Err(Refusal::Field("transition"));
    };
    let transition = transition
        .parse::<u64>()
        .ok()
        .filter(|_| transition.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(Refusal::Field("transition"))?;
    Ok(Pointer {
        task: task.to_owned(),
        transition,
        tree: oid(value, "tree")?,
    })
}

fn author(value: &Value) -> Result<Author, Refusal> {
    exact(value, &["id", "lane", "served_model"], "author")?;
    let glm = match text(value, "lane")? {
        "glm" => true,
        "other" => false,
        _ => return Err(Refusal::Field("lane")),
    };
    let served_model = match field(value, "served_model")? {
        Value::Null if !glm => None,
        _ => Some(identity(value, "served_model")?),
    };
    Ok(Author {
        id: identity(value, "id")?,
        served_model,
        glm,
    })
}

fn identity(value: &Value, name: &'static str) -> Result<String, Refusal> {
    let text = text(value, name)?;
    if !(1..=128).contains(&text.len())
        || !text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-:/+@".contains(&b))
    {
        return Err(Refusal::Field(name));
    }
    Ok(text.to_owned())
}

fn change(value: &Value) -> Result<DeltaEntry, Refusal> {
    exact(value, &["path", "old", "new"], "change")?;
    let path = text(value, "path")?;
    if !valid_path(path) {
        return Err(Refusal::Field("path"));
    }
    let old = side(field(value, "old")?)?;
    let new = side(field(value, "new")?)?;
    if old == new {
        return Err(Refusal::Field("unchanged path"));
    }
    let op = match (&old, &new) {
        (None, _) => Operation::Add,
        (_, None) => Operation::Delete,
        _ => Operation::Modify,
    };
    Ok(DeltaEntry {
        path: path.to_owned(),
        op,
        old,
        new,
    })
}

fn side(value: &Value) -> Result<Option<(Mode, Oid)>, Refusal> {
    if value == &Value::Null {
        return Ok(None);
    }
    exact(value, &["mode", "blob"], "side")?;
    let mode = match text(value, "mode")? {
        "100644" => Mode::Regular,
        "100755" => Mode::Executable,
        _ => return Err(Refusal::Field("mode")),
    };
    Ok(Some((mode, oid(value, "blob")?)))
}
