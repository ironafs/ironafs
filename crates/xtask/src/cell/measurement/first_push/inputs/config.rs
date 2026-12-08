// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use super::{Field, Value, array, fields, identity, member, path, safe_text, string};

/// The typed image configuration projection. Root and empty volumes are
/// checked during conversion, so they have no separate stored value.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::cell::measurement) struct Config {
    entrypoint: Vec<String>,
    cmd: Vec<String>,
    env: Vec<String>,
    working_dir: String,
}

impl Config {
    pub(super) fn expected(value: &Value) -> Field<Self> {
        fields(
            value,
            &["entrypoint", "cmd", "env", "user", "working_dir", "volumes"],
        )?;
        if string(value, "user")? != "0" || member(value, "volumes")?.as_array() != Some(&[]) {
            return Err("config root or volumes");
        }
        Self::project(
            arguments(member(value, "entrypoint")?, 0, 32)?,
            member(value, "cmd")?,
            member(value, "env")?,
            member(value, "working_dir")?
                .as_str()
                .ok_or("config working directory")?,
        )
    }

    pub(in crate::cell::measurement) fn observed(value: &Value) -> Field<Self> {
        identity::object(value)?;
        match value.get("User") {
            None => (),
            Some(Value::String(user)) if matches!(user.as_str(), "" | "0") => (),
            _ => return Err("config root or volumes"),
        }
        match value.get("Volumes") {
            None | Some(Value::Null) => (),
            Some(Value::Object(volumes)) if volumes.is_empty() => (),
            _ => return Err("config root or volumes"),
        }
        let entrypoint = match value.get("Entrypoint") {
            None | Some(Value::Null) => Vec::new(),
            Some(value) => arguments(value, 0, 32)?,
        };
        Self::project(
            entrypoint,
            member(value, "Cmd")?,
            member(value, "Env")?,
            match value.get("WorkingDir") {
                None => "",
                Some(value) => value.as_str().ok_or("config working directory")?,
            },
        )
    }

    pub(in crate::cell::measurement) fn acquisition_path(&self) -> Field<&str> {
        match self.env.as_slice() {
            [path] => path.strip_prefix("PATH=").ok_or("acquisition environment"),
            _ => Err("acquisition environment"),
        }
    }

    fn project(
        entrypoint: Vec<String>,
        cmd: &Value,
        env: &Value,
        working_dir: &str,
    ) -> Field<Self> {
        let mut names = BTreeSet::new();
        let env = arguments(env, 0, 64)?;
        for entry in &env {
            let (name, _) = entry.split_once('=').ok_or("config environment")?;
            if !name
                .as_bytes()
                .first()
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || !names.insert(name)
            {
                return Err("config environment");
            }
        }
        if !matches!(working_dir, "" | "/")
            && (working_dir.len() > 4096
                || working_dir
                    .strip_prefix('/')
                    .and_then(|s| path(s).ok())
                    .is_none())
        {
            return Err("config working directory");
        }
        Ok(Self {
            entrypoint,
            cmd: arguments(cmd, 1, 32)?,
            env,
            working_dir: working_dir.to_owned(),
        })
    }
}

fn arguments(value: &Value, min: usize, max: usize) -> Field<Vec<String>> {
    array(value, min, max, "config vector")?
        .iter()
        .map(|value| {
            value
                .as_str()
                .filter(|s| safe_text(s, 0, 1024))
                .map(str::to_owned)
                .ok_or("config string")
        })
        .collect()
}
