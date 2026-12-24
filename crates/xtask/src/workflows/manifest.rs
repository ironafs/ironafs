// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Destination evidence consumed by workflow admission.

use std::collections::BTreeMap;
use std::path::Path;

use super::{
    Destination, Inventory, LOCAL_ACTION_FILES, MAX_FILES, Role, Workflow, is_oid, read_text,
    refusal,
};
use crate::{
    Error,
    json::{self, Value},
};

#[cfg(test)]
mod tests;

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_OTHER_REFS: usize = 16;
const ZERO: &str = "0000000000000000000000000000000000000000";
pub(super) const MAIN: &str = "refs/heads/main";

/// Reads the JSON document supplied by the trusted publisher to
/// `check-workflows --manifest <file>`. Version 1 has these exact members:
///
/// - `version` is 1 and `repo` is "ironafs/ironafs".
/// - `ref` is the actual outgoing branch ref. `prior`, `head`, `base`
///   and `tree` are lowercase SHA-1 object IDs. `prior` alone can be all
///   zeroes, for creation. `tree` is the outgoing head's tree.
/// - `glm_bearing` is a Boolean. `pr` is a positive PR number or null.
/// - `candidate`, `base_workflows` and `default_workflows` are snapshots.
///   `prior_workflows` is null for creation and otherwise a snapshot of
///   the prior branch tip. `merge` is a snapshot for a PR-capable branch,
///   or null for a landed main push or the branch-only measurement.
/// - Each snapshot is an object with `ref`, `commit`, `tree` and `files`.
///   `files` is the complete mapping of workflow basenames to objects
///   with `oid` and exact UTF-8 `text` from regular Git blobs. An absent
///   workflow directory is represented by an empty mapping.
///   An optional `actions` object maps repository-relative paths ending in
///   `action.yml`, `action.yaml` or `Dockerfile` to the object IDs of regular
///   files in the same tree. These identities are used only for diagnostics.
///   Every local action is refused, including one with a supplied identity.
/// - `other` is an array of snapshots of any additional relevant refs.
///   The merge snapshot uses `refs/pull/<pr>/merge` for an existing PR,
///   or the candidate ref for a prospective PR with no number yet.
///
/// The publisher vouches for complete inventories of the named objects,
/// exact commit/tree relationships, regular-file modes, settings, and
/// provenance. This reader validates schema, role bindings, and each
/// supplied blob's identity. Proof of source and freshness comes from
/// the publisher's seal and read-backs.
///
/// # Errors
///
/// Returns a refusal for missing, inconsistent, over-limit or misidentified
/// input, or the underlying file I/O failure.
pub(super) fn read(path: &Path) -> Result<(Destination, Vec<Inventory>), Error> {
    let contents = read_text(path, MAX_BYTES)?;
    parse(&contents)
}

fn parse(contents: &str) -> Result<(Destination, Vec<Inventory>), Error> {
    let document = json::parse(contents)
        .map_err(|error| refusal(format!("invalid destination JSON: {error}")))?;
    let input = Object::new(
        &document,
        &[
            "version",
            "repo",
            "ref",
            "prior",
            "head",
            "base",
            "tree",
            "glm_bearing",
            "pr",
            "candidate",
            "prior_workflows",
            "merge",
            "base_workflows",
            "default_workflows",
            "other",
        ],
    )?;
    if input.get("version")? != &Value::Number("1".to_owned())
        || input.text("repo")? != "ironafs/ironafs"
    {
        return Err(refusal(
            "unsupported destination manifest version or repository",
        ));
    }
    let destination = destination(&input)?;
    let snapshots = snapshots(&input, &destination)?;
    let inventories = snapshots
        .into_iter()
        .map(|(role, snapshot)| snapshot.load(role))
        .collect::<Result<_, _>>()?;
    Ok((destination, inventories))
}

fn destination(input: &Object<'_>) -> Result<Destination, Error> {
    let reference = input.reference("ref")?;
    if !reference.starts_with("refs/heads/") {
        return Err(refusal("destination must be a literal branch ref"));
    }
    let head = input.oid("head", false)?;
    let base = input.oid("base", false)?;
    let tree = input.oid("tree", false)?;
    let Value::Bool(glm) = input.get("glm_bearing")? else {
        return Err(refusal("destination provenance must be a Boolean"));
    };
    let pr = match input.get("pr")? {
        Value::Null => None,
        Value::Number(number) => Some(
            number
                .parse::<u64>()
                .ok()
                .filter(|number| *number > 0)
                .ok_or_else(|| refusal("invalid destination PR number"))?,
        ),
        _ => return Err(refusal("invalid destination PR number")),
    };
    Ok(Destination {
        reference: reference.to_owned(),
        head: head.to_owned(),
        base: base.to_owned(),
        tree: tree.to_owned(),
        glm: *glm,
        pr,
    })
}

fn snapshots<'a>(
    input: &Object<'a>,
    dest: &Destination,
) -> Result<Vec<(Role, Snapshot<'a>)>, Error> {
    let reference = dest.reference.as_str();
    let prior = input.oid("prior", true)?;
    let pr = dest.pr;
    let branch_only = matches!(reference, MAIN | super::policy::MEASUREMENT_REF);
    if branch_only && pr.is_some() {
        return Err(refusal("branch-only destination cannot name a PR"));
    }
    let candidate = Snapshot::parse(input.get("candidate")?)?;
    candidate.bind(reference, Some(&dest.head), Some(&dest.tree))?;
    let base_workflows = Snapshot::parse(input.get("base_workflows")?)?;
    base_workflows.bind(MAIN, Some(&dest.base), None)?;
    let default = Snapshot::parse(input.get("default_workflows")?)?;
    default.bind(MAIN, None, None)?;
    let mut snapshots = vec![
        (Role::Candidate, candidate),
        (Role::Base, base_workflows),
        (Role::Default, default),
    ];

    match (prior, input.get("prior_workflows")?) {
        (ZERO, Value::Null) => {}
        (ZERO, _) | (_, Value::Null) => {
            return Err(refusal("inconsistent prior workflow inventory"));
        }
        (_, value) => {
            let prior_workflows = Snapshot::parse(value)?;
            prior_workflows.bind(reference, Some(prior), None)?;
            snapshots.push((Role::Prior, prior_workflows));
        }
    }
    match (branch_only, input.get("merge")?) {
        (true, Value::Null) => {}
        (true, _) => {
            return Err(refusal(
                "branch-only destination cannot have a PR merge inventory",
            ));
        }
        (false, Value::Null) => return Err(refusal("missing prospective PR merge inventory")),
        (false, value) => {
            let merge_ref = pr.map_or_else(
                || reference.to_owned(),
                |number| format!("refs/pull/{number}/merge"),
            );
            let merge = Snapshot::parse(value)?;
            merge.bind(&merge_ref, None, None)?;
            snapshots.push((Role::Merge, merge));
        }
    }
    let other = input
        .get("other")?
        .as_array()
        .filter(|items| items.len() <= MAX_OTHER_REFS)
        .ok_or_else(|| refusal("other workflow inventories must be a bounded array"))?;
    for value in other {
        let snapshot = Snapshot::parse(value)?;
        if snapshots
            .iter()
            .any(|(_, known)| known.reference == snapshot.reference)
        {
            return Err(refusal("duplicate ref in other workflow inventories"));
        }
        snapshots.push((Role::Other, snapshot));
    }
    // Repeated immutable object identities must agree even when the
    // publisher names them in more than one role.
    for (index, (_, snapshot)) in snapshots.iter().enumerate() {
        for (_, prior) in snapshots.iter().take(index) {
            if (prior.commit == snapshot.commit && prior.tree != snapshot.tree)
                || (prior.tree == snapshot.tree && !prior.same_files(snapshot))
            {
                return Err(refusal("conflicting inventories for one immutable object"));
            }
        }
    }
    Ok(snapshots)
}

struct Snapshot<'a> {
    reference: &'a str,
    commit: &'a str,
    tree: &'a str,
    files: Object<'a>,
    actions: BTreeMap<&'a str, &'a str>,
}

impl<'a> Snapshot<'a> {
    fn parse(value: &'a Value) -> Result<Self, Error> {
        let keys: &[&str] = if value.get("actions").is_some() {
            &["ref", "commit", "tree", "files", "actions"]
        } else {
            &["ref", "commit", "tree", "files"]
        };
        let object = Object::new(value, keys)?;
        let files = Object::members(object.get("files")?)?;
        if files.0.len() > MAX_FILES {
            return Err(refusal("workflow inventory exceeds the file limit"));
        }
        Ok(Self {
            reference: object.reference("ref")?,
            commit: object.oid("commit", false)?,
            tree: object.oid("tree", false)?,
            files,
            actions: action_files(value.get("actions"))?,
        })
    }

    fn bind(&self, reference: &str, commit: Option<&str>, tree: Option<&str>) -> Result<(), Error> {
        if self.reference != reference
            || commit.is_some_and(|commit| self.commit != commit)
            || tree.is_some_and(|tree| self.tree != tree)
        {
            return Err(refusal(
                "workflow inventory does not match its destination identity",
            ));
        }
        Ok(())
    }

    fn same_files(&self, other: &Self) -> bool {
        self.actions == other.actions
            && self.files.0.len() == other.files.0.len()
            && self.files.0.iter().all(|(name, left)| {
                other
                    .files
                    .0
                    .iter()
                    .find(|(key, _)| key == name)
                    .is_some_and(|(_, right)| {
                        ["oid", "text"]
                            .iter()
                            .all(|key| left.get(key) == right.get(key))
                    })
            })
    }

    fn load(self, role: Role) -> Result<Inventory, Error> {
        let files = self
            .files
            .0
            .iter()
            .map(|(name, value)| {
                let blob = Object::new(value, &["oid", "text"])?;
                let file = Workflow::new(name.clone(), blob.text("text")?.to_owned())?;
                if file.oid != blob.oid("oid", false)? {
                    return Err(refusal("workflow blob bytes do not match their object ID"));
                }
                Ok(file)
            })
            .collect::<Result<_, _>>()?;
        Ok(Inventory {
            role,
            reference: self.reference.to_owned(),
            tree: self.tree.to_owned(),
            commit: self.commit.to_owned(),
            files,
            local_actions: self.actions.into_keys().map(str::to_owned).collect(),
        })
    }
}

fn action_files(value: Option<&Value>) -> Result<BTreeMap<&str, &str>, Error> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let paths = Object::members(value)?.0;
    if paths.len() > MAX_FILES {
        return Err(refusal("local action inventory exceeds the file limit"));
    }
    paths
        .iter()
        .map(|(path, oid)| {
            if path.len() > 256
                || path.split('/').any(|part| {
                    matches!(part, "" | "." | "..")
                        || !part.bytes().all(|byte| {
                            byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_')
                        })
                })
                || path
                    .rsplit('/')
                    .next()
                    .is_none_or(|name| !LOCAL_ACTION_FILES.contains(&name))
            {
                return Err(refusal("invalid local action inventory path"));
            }
            let oid = oid
                .as_str()
                .filter(|oid| is_oid(oid) && *oid != ZERO)
                .ok_or_else(|| refusal("invalid local action blob identity"))?;
            Ok((path.as_str(), oid))
        })
        .collect()
}

struct Object<'a>(&'a [(String, Value)]);

impl<'a> Object<'a> {
    fn members(value: &'a Value) -> Result<Self, Error> {
        let Value::Object(members) = value else {
            return Err(refusal("expected destination manifest object"));
        };
        let mut names = std::collections::BTreeSet::new();
        if members.iter().any(|(key, _)| !names.insert(key)) {
            return Err(refusal("duplicate destination manifest key"));
        }
        Ok(Self(members))
    }

    fn new(value: &'a Value, keys: &[&str]) -> Result<Self, Error> {
        let object = Self::members(value)?;
        if object.0.len() != keys.len()
            || object
                .0
                .iter()
                .any(|(key, _)| !keys.contains(&key.as_str()))
        {
            return Err(refusal(
                "unexpected or missing destination manifest members",
            ));
        }
        Ok(object)
    }

    fn get(&self, key: &'static str) -> Result<&'a Value, Error> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
            .ok_or_else(|| refusal(format!("missing destination manifest member {key}")))
    }

    fn text(&self, key: &'static str) -> Result<&'a str, Error> {
        self.get(key)?
            .as_str()
            .ok_or_else(|| refusal(format!("expected destination string for {key}")))
    }

    fn oid(&self, key: &'static str, allow_zero: bool) -> Result<&'a str, Error> {
        let value = self.text(key)?;
        if !is_oid(value) || (!allow_zero && value == ZERO) {
            return Err(refusal(format!("invalid destination object ID for {key}")));
        }
        Ok(value)
    }

    fn reference(&self, key: &'static str) -> Result<&'a str, Error> {
        let value = self.text(key)?;
        let remainder = ["refs/heads/", "refs/tags/", "refs/pull/"]
            .iter()
            .find_map(|prefix| value.strip_prefix(prefix));
        if value.len() > 256
            || value.contains("..")
            || remainder.is_none_or(|rest| {
                rest.split('/').any(|part| {
                    part.is_empty()
                        || part.starts_with('.')
                        || part.ends_with('.')
                        || Path::new(part)
                            .extension()
                            .is_some_and(|extension| extension.eq_ignore_ascii_case("lock"))
                        || !part.bytes().all(|byte| {
                            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
                        })
                })
            })
        {
            return Err(refusal(format!(
                "invalid literal destination ref for {key}"
            )));
        }
        Ok(value)
    }
}
