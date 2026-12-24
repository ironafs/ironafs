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
use super::runtime::{Ran, Run, Step, require_success, run_step};
use super::state::{Kind, remove_each};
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
            .map_err(Failure::io("draw random bits", source))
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

/// One object the run began to create.
#[derive(Debug)]
pub(crate) struct Object {
    kind: Kind,
    /// Its name; an image has none.
    name: Option<String>,
    /// The engine's id for it, once the engine returned one; none for an
    /// image that the engine then showed under another id or label.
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
    /// another id or label: its id is then forgotten, so it is not removed.
    /// After a look at the image that fails, or whose answer cannot be read,
    /// the id stays, so the image is removed by it.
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
        if self.labelled(&inspect, &shown)?.as_ref() == Some(&id) {
            return Ok(id);
        }
        if let Some(image) = self.objects.last_mut() {
            image.id = None;
        }
        Err(Failure::NotOwned(id))
    }

    /// Removes everything the run began to create ([`remove_each`]).
    ///
    /// # Errors
    ///
    /// Returns [`Failure::CleanUp`] listing every failure.
    pub(crate) fn remove(&self, run: &mut impl Run) -> Result<(), Failure> {
        let failures: Vec<Failure> = remove_each(
            run,
            &self.objects,
            |object| object.kind,
            |run, object| self.remove_one(run, object),
        )
        .into_iter()
        .map(|(_, failure)| failure)
        .collect();
        if failures.is_empty() {
            Ok(())
        } else {
            Err(Failure::CleanUp(failures))
        }
    }

    /// Removes `object` by the engine's id for it (steps 49, 118 and 260),
    /// and requires the engine to know that id no more (test cell
    /// specification, section 13, Q7).
    fn remove_one(&self, run: &mut impl Run, object: &Object) -> Result<(), Failure> {
        let Some(id) = self.id_of(run, object)? else {
            return Ok(());
        };
        run_step(run, &object.kind.removal(&id, true))?;
        let gone = Step::new("look for removed id", ["inspect", "-f", "{{.Id}}", &id]);
        match look(run, &gone, object.kind, &id)? {
            None => Ok(()),
            Some(_) => Err(Failure::NotRemoved(id)),
        }
    }

    /// The engine's id for `object`: the one its creation returned, or the
    /// one found by its name ([`Owned::find`]), if the engine has it.
    ///
    /// # Errors
    ///
    /// As [`Owned::find`], and [`Failure::ImageLost`] for an image without
    /// an id, which has no name to find it by.
    pub(crate) fn id_of(
        &self,
        run: &mut impl Run,
        object: &Object,
    ) -> Result<Option<String>, Failure> {
        match (&object.id, &object.name) {
            (Some(id), _) => Ok(Some(id.clone())),
            (None, None) => Err(Failure::ImageLost),
            (None, Some(name)) => self.find(run, object.kind, name),
        }
    }

    /// The id of the object called `name`, whose creation returned none,
    /// if the engine has one and it carries this run's label. The engine is
    /// asked for these two alone, since the object may be another's and what
    /// it answers is printed.
    ///
    /// # Errors
    ///
    /// Returns the failed look, [`Failure::UnexpectedOutput`] for an answer
    /// without a well-formed id, and [`Failure::NotOwned`] for an object
    /// with another label.
    fn find(&self, run: &mut impl Run, kind: Kind, name: &str) -> Result<Option<String>, Failure> {
        let labels = match kind {
            Kind::Network => ".Labels",
            Kind::Container | Kind::Image | Kind::Pulled => ".Config.Labels",
        };
        let format = format!("{{{{.Id}}}} {{{{index {labels} \"{LABEL}\"}}}}");
        let step = Step::new("look for name", ["inspect", "-f", &format, name]);
        let Some(ran) = look(run, &step, kind, name)? else {
            return Ok(None);
        };
        let shown = String::from_utf8_lossy(&ran.stdout);
        let (id, label) = shown
            .strip_suffix('\n')
            .and_then(|line| line.split_once(' '))
            .unzip();
        self.id_if_ours(&step, kind, id, label)?.map_or_else(
            || Err(Failure::NotOwned(name.to_owned())),
            |id| Ok(Some(id)),
        )
    }

    /// `id`, shown by `step` for an object of `kind`, if the label shown
    /// with it holds this run's id.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::UnexpectedOutput`] for an id that is absent or not
    /// well-formed, whatever the label.
    fn id_if_ours(
        &self,
        step: &Step,
        kind: Kind,
        id: Option<&str>,
        label: Option<&str>,
    ) -> Result<Option<String>, Failure> {
        let id = id
            .and_then(|id| engine_id(kind, id))
            .ok_or(Failure::UnexpectedOutput {
                step: step.name,
                line: 1,
            })?;
        Ok((label == Some(&self.run_id.to_string())).then(|| id.to_owned()))
    }

    /// The id in `shown`, the engine's JSON for an image, printed by
    /// `step`, if its label holds this run's id.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::UnexpectedOutput`] for text that is not JSON or
    /// shows no well-formed id.
    fn labelled(&self, step: &Step, shown: &str) -> Result<Option<String>, Failure> {
        let object = json::parse(shown).ok();
        let id = object
            .as_ref()
            .and_then(|object| object.get("Id"))
            .and_then(Value::as_str);
        let label = object
            .as_ref()
            .and_then(|object| object.get("Config"))
            .and_then(|config| config.get("Labels"))
            .and_then(|labels| labels.get(LABEL))
            .and_then(Value::as_str);
        self.id_if_ours(step, Kind::Image, id, label)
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

    /// Every container the run began to create, in order, each after its
    /// role ([`Owned::id_of`] gives its id).
    pub(crate) fn containers(&self) -> impl Iterator<Item = (&str, &Object)> {
        let prefix = self.name("");
        self.objects
            .iter()
            .filter(|object| object.kind == Kind::Container)
            .filter_map(move |object| {
                let role = object.name.as_deref()?.strip_prefix(&prefix)?;
                Some((role, object))
            })
    }

    /// The name of the run's object for `role`.
    pub(crate) fn name(&self, role: &str) -> String {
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
        Kind::Image | Kind::Pulled => text.strip_prefix("sha256:")?,
        Kind::Container | Kind::Network => text,
    };
    Digest::parse_hex(digits).map(|_| text)
}

/// Runs `step`, an `inspect` of `asked`, an object of `kind`, and returns
/// what it printed, or `None` if it failed and its error output ends by
/// saying that the engine has no such object as `asked` (step 258 for a
/// name; test cell specification, section 13, Q7, for an id) or, of an
/// image, no such image, in Docker's words or in Podman's. Neither wording
/// for "no such image" is measured for this command. Any others, or the same
/// about another object, are a failure.
///
/// # Errors
///
/// Returns the failed step.
fn look(run: &mut impl Run, step: &Step, kind: Kind, asked: &str) -> Result<Option<Ran>, Failure> {
    let ran = run.run(step)?;
    let stderr = String::from_utf8_lossy(&ran.stderr).to_lowercase();
    let says = |words: String| stderr.trim_end().ends_with(&words);
    let no_object = says(format!("no such object: {asked}"));
    let no_image = matches!(kind, Kind::Image | Kind::Pulled)
        && (says(format!("no such image: {asked}")) || says(format!("{asked}: image not known")));
    if !ran.success && (no_object || no_image) {
        return Ok(None);
    }
    require_success(step, &ran)?;
    Ok(Some(ran))
}
