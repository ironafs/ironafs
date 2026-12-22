// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What one cell run creates on the engine, and its removal (test cell
//! specification, section 6). The run's random id is in every name and
//! label it gives. An object is removed by the engine's own id for it, or,
//! if creating it was cut short, by its name once its label shows this
//! run's id: a name alone never allows a removal.
//!
//! The steps cited are those of
//! `docs/reviews/evidence/269/cell-bring-up.txt`, recorded with Docker
//! 29.1.3.

use std::fmt;
use std::io::Read;
use std::path::Path;

use super::Failure;
use super::definition::Digest;
use super::runtime::{Run, Step, clean_up_share, require_success, run_step};
use crate::json::{self, Value};

#[cfg(test)]
pub(super) mod tests;

/// The label every object carries; its value is the run's id.
const LABEL: &str = "org.ironafs.cell.run";

/// A run's id: 128 random bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RunId([u8; 16]);

impl RunId {
    /// Draws an id from the system's random source.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Io`] if the source cannot be read.
    pub(crate) fn random() -> Result<Self, Failure> {
        let source = Path::new("/dev/urandom");
        std::fs::File::open(source)
            .and_then(Self::draw)
            .map_err(Failure::io("draw the run's id", source))
    }

    /// Reads an id's 128 bits from `source`.
    fn draw(mut source: impl Read) -> std::io::Result<Self> {
        let mut bits = [0; 16];
        source.read_exact(&mut bits)?;
        Ok(Self(bits))
    }
}

/// 32 lowercase hexadecimal digits.
impl fmt::Display for RunId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:032x}", u128::from_be_bytes(self.0))
    }
}

/// A kind of object, in the order removed: nothing goes while something
/// made from it remains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Container,
    Network,
    Image,
}

impl Kind {
    /// The step that removes the object with the engine's id `id` (steps
    /// 49, 118 and 260).
    fn removal(self, id: &str) -> Step {
        match self {
            Self::Container => Step::new("remove container", ["rm", "-f", "-v", id]),
            Self::Network => Step::new("remove network", ["network", "rm", id]),
            Self::Image => Step::new("remove image", ["rmi", id]),
        }
    }
}

/// One object the run began to create.
#[derive(Debug)]
struct Object {
    kind: Kind,
    /// Its name; an image has none.
    name: Option<String>,
    /// The engine's id for it, once the engine returned one.
    id: Option<String>,
}

/// The run's id and everything it began to create, in order.
#[derive(Debug)]
pub(crate) struct Owned {
    run_id: RunId,
    objects: Vec<Object>,
}

impl Owned {
    pub(crate) const fn new(run_id: RunId) -> Self {
        Self {
            run_id,
            objects: Vec::new(),
        }
    }

    /// Starts a container for `role` from `image`, with `options` before
    /// the image, and returns its id (step 51). Its main process ends by
    /// itself after 30 minutes. Nothing is pulled.
    ///
    /// # Errors
    ///
    /// Returns the failed step, or [`Failure::UnexpectedOutput`] for an
    /// answer that is not one id.
    pub(crate) fn container(
        &mut self,
        run: &mut impl Run,
        step: &'static str,
        role: &str,
        options: &[&str],
        image: &str,
    ) -> Result<String, Failure> {
        let (name, label) = (self.name(role), self.label());
        let mut create = Step::new(
            step,
            [
                "run",
                "-d",
                "--pull=never",
                "--name",
                &name,
                "--label",
                &label,
            ],
        );
        create.args.extend(options.iter().map(Into::into));
        create.args.extend([image, "sleep", "1800"].map(Into::into));
        self.create(run, Kind::Container, Some(name), &create)
    }

    /// Creates the run's private network, with no route out, and returns
    /// its id (step 50).
    ///
    /// # Errors
    ///
    /// As [`Owned::container`].
    pub(crate) fn network(&mut self, run: &mut impl Run) -> Result<String, Failure> {
        let (name, label) = (self.name("net"), self.label());
        let create = Step::new(
            "create network",
            ["network", "create", "--internal", "--label", &label, &name],
        );
        self.create(run, Kind::Network, Some(name), &create)
    }

    /// Commits `container` to an image with no name, and returns the image
    /// id, taken from the commit's own output (step 42), once the image
    /// with that id shows this run's label (step 43).
    ///
    /// # Errors
    ///
    /// As [`Owned::container`], and [`Failure::NotOwned`] if the image has
    /// another id or label.
    pub(crate) fn commit(
        &mut self,
        run: &mut impl Run,
        container: &str,
    ) -> Result<String, Failure> {
        let change = format!("LABEL {}", self.label());
        let commit = Step::new("commit image", ["commit", "--change", &change, container]);
        let id = self.create(run, Kind::Image, None, &commit)?;
        let inspect = Step::new(
            "image's label",
            ["image", "inspect", "-f", "{{json .}}", &id],
        );
        let shown = run_step(run, &inspect)?;
        if self.labelled(Kind::Image, &inspect, &shown)?.as_deref() == Some(&id) {
            Ok(id)
        } else {
            Err(Failure::NotOwned(id))
        }
    }

    /// Removes everything the run began to create: containers, then
    /// networks, then images, each kind in the reverse of the order made.
    /// Every removal is tried, whatever failed before it, each in its
    /// share of the clean-up's time limit ([`clean_up_share`]).
    ///
    /// # Errors
    ///
    /// Returns [`Failure::CleanUp`] listing every failure.
    pub(crate) fn remove(&self, run: &mut impl Run) -> Result<(), Failure> {
        let mut order: Vec<&Object> = self.objects.iter().rev().collect();
        order.sort_by_key(|object| object.kind);
        let share = clean_up_share(order.len());
        let mut failures = Vec::new();
        for object in order {
            run.allow(share);
            if let Err(failure) = self.remove_one(run, object) {
                failures.push(failure);
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(Failure::CleanUp(failures))
        }
    }

    /// Removes `object` by the engine's id for it, and requires the engine
    /// to know that id no more.
    fn remove_one(&self, run: &mut impl Run, object: &Object) -> Result<(), Failure> {
        let id = match (&object.id, &object.name) {
            (Some(id), _) => id.clone(),
            (None, None) => return Err(Failure::ImageLost),
            (None, Some(name)) => match self.find(run, object.kind, name)? {
                Some(id) => id,
                None => return Ok(()),
            },
        };
        run_step(run, &object.kind.removal(&id))?;
        let gone = Step::new("look for removed id", ["inspect", "-f", "{{.Id}}", &id]);
        let ran = run.run(&gone)?;
        if absent(&ran.stderr, &id) && !ran.success {
            return Ok(());
        }
        require_success(&gone, &ran)?;
        Err(Failure::NotRemoved(id))
    }

    /// The id of the object called `name`, whose creation returned none,
    /// if the engine has one and it carries this run's label.
    fn find(&self, run: &mut impl Run, kind: Kind, name: &str) -> Result<Option<String>, Failure> {
        let step = Step::new("look for name", ["inspect", "-f", "{{json .}}", name]);
        let ran = run.run(&step)?;
        if !ran.success && absent(&ran.stderr, name) {
            return Ok(None);
        }
        require_success(&step, &ran)?;
        let shown = String::from_utf8_lossy(&ran.stdout);
        self.labelled(kind, &step, &shown)?
            .map(Some)
            .ok_or_else(|| Failure::NotOwned(name.to_owned()))
    }

    /// The id in `shown`, the engine's JSON for an object of `kind`,
    /// printed by `step`, if its label holds this run's id.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::UnexpectedOutput`] for text that is not JSON or
    /// shows no well-formed id.
    fn labelled(&self, kind: Kind, step: &Step, shown: &str) -> Result<Option<String>, Failure> {
        let unexpected = || Failure::UnexpectedOutput {
            step: step.name,
            line: 1,
        };
        let object = json::parse(shown).map_err(|_| unexpected())?;
        let id = object
            .get("Id")
            .and_then(Value::as_str)
            .and_then(|id| engine_id(kind, id))
            .ok_or_else(unexpected)?;
        let labels = match kind {
            Kind::Network => object.get("Labels"),
            Kind::Container | Kind::Image => {
                object.get("Config").and_then(|config| config.get("Labels"))
            }
        };
        let label = labels
            .and_then(|labels| labels.get(LABEL))
            .and_then(Value::as_str);
        Ok((label == Some(&self.run_id.to_string())).then(|| id.to_owned()))
    }

    /// Runs `step`, which creates an object and prints its id alone. The
    /// object is listed before the step runs, its id once the engine
    /// returned it.
    fn create(
        &mut self,
        run: &mut impl Run,
        kind: Kind,
        name: Option<String>,
        step: &Step,
    ) -> Result<String, Failure> {
        self.objects.push(Object {
            kind,
            name,
            id: None,
        });
        let text = run_step(run, step)?;
        let id = engine_id(kind, text.strip_suffix('\n').unwrap_or(&text)).ok_or(
            Failure::UnexpectedOutput {
                step: step.name,
                line: 1,
            },
        )?;
        if let Some(object) = self.objects.last_mut() {
            object.id = Some(id.to_owned());
        }
        Ok(id.to_owned())
    }

    fn name(&self, role: &str) -> String {
        format!("ironafs-cell-{}-{role}", self.run_id)
    }

    fn label(&self) -> String {
        format!("{LABEL}={}", self.run_id)
    }
}

/// `text` if it is an engine id for `kind`: 64 lowercase hexadecimal
/// digits, after `sha256:` for an image.
fn engine_id(kind: Kind, text: &str) -> Option<&str> {
    let digits = match kind {
        Kind::Image => text.strip_prefix("sha256:")?,
        Kind::Container | Kind::Network => text,
    };
    Digest::parse_hex(digits).map(|_| text)
}

/// Whether a failed `inspect` of `asked` says, in `stderr`, that the
/// engine has no such object (step 258, a name). The same words for an id
/// are not measured; any others fail the clean-up.
fn absent(stderr: &[u8], asked: &str) -> bool {
    String::from_utf8_lossy(stderr)
        .to_lowercase()
        .trim_end()
        .ends_with(&format!("no such object: {asked}"))
}
