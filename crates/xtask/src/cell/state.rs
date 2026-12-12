// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cell run's private directory, the record of every engine object the
//! run creates, and teardown from that record alone.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::runtime::{Ran, Run, Step, require_success};
use super::{Failure, finish};
use crate::files::{self, Disk, Staging};

#[cfg(test)]
mod tests;

/// One run's directory, `<target>/xtask-cell/<id>/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunDir {
    pub(crate) root: PathBuf,
    pub(crate) id: String,
}

/// An engine object a run creates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Object {
    Container(String),
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "TODO(#47): bring-up makes the cell's network")
    )]
    Network(String),
    /// An image the run makes under its own run-specific name.
    Image(String),
    /// A base image's exact reference that the engine did not hold before
    /// the run pulled it.
    Pulled(String),
    /// A base image's digest reference recorded, as `image`, by a run that
    /// did not record whether it was already there. Teardown keeps it.
    OwnerUnknown(String),
}

/// Declares [`Kind`] from one list: each kind of object the state file
/// records and the word that starts its line. [`Kind::ALL`] and
/// [`Kind::word`] are both made from the list, so neither can leave a kind
/// out, and the exhaustive matches on [`Kind`] in [`Object::parse`] and
/// [`Kind::pass`] make loading and teardown name every kind.
macro_rules! kinds {
    ($($(#[$doc:meta])* $kind:ident => $word:literal,)+) => {
        /// A kind of object in the state file.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Kind {
            $($(#[$doc])* $kind,)+
        }

        impl Kind {
            /// Every kind, in the order declared.
            const ALL: &[Self] = &[$(Self::$kind,)+];

            /// The word that starts the kind's lines in the state file.
            const fn word(self) -> &'static str {
                match self {
                    $(Self::$kind => $word,)+
                }
            }
        }
    };
}

kinds! {
    Container => "container",
    Network => "network",
    /// An image the run made, or a base image whose owner is unknown: a
    /// line naming a digest reference is the second.
    Image => "image",
    /// A base image the run pulled.
    Pulled => "pulled",
}

impl Kind {
    /// The kind whose lines start with `word`.
    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|kind| kind.word() == word)
    }

    /// Teardown's pass for the kind: containers, then networks, then
    /// images, so nothing is removed while something made from it remains.
    const fn pass(self) -> usize {
        match self {
            Self::Container => 0,
            Self::Network => 1,
            Self::Image | Self::Pulled => 2,
        }
    }
}

/// The objects a run has recorded, in the order recorded, and the
/// filesystem steps that write its state file.
#[derive(Clone, Debug)]
pub(crate) struct State<S = Disk> {
    objects: Vec<Object>,
    staging: S,
}

impl Default for State {
    fn default() -> Self {
        Self::with_staging(Disk)
    }
}

/// Two records are equal when they name the same objects in the same
/// order, however each writes its state file.
impl<S, T> PartialEq<State<T>> for State<S> {
    fn eq(&self, other: &State<T>) -> bool {
        self.objects == other.objects
    }
}

/// The directory under the target directory that holds every run.
const RUNS: &str = "xtask-cell";

/// The file under [`RUNS`] naming the last run created.
const LATEST: &str = "latest";

/// The file in a run directory recording its objects.
const STATE_FILE: &str = "state.txt";

/// The directory in a run directory holding its keys.
pub(crate) const KEYS: &str = "keys";

/// Only one optional terminal LF belongs to the engine's response.
pub(super) fn absence_message(ran: &Ran) -> Option<&str> {
    if ran.success || ran.code != Some(1) {
        return None;
    }
    let stderr = std::str::from_utf8(&ran.stderr).ok()?;
    Some(stderr.strip_suffix('\n').unwrap_or(stderr))
}

/// Unlike the cold probe, acquisition and removal require empty stdout.
fn named_absence_message(ran: &Ran) -> Option<&str> {
    absence_message(ran).filter(|_| ran.stdout.is_empty())
}

const DOCKER_ABSENCE: [&str; 2] = [
    "Error response from daemon: No such image",
    "Error: No such image",
];

fn named_image_absences(reference: &str) -> impl Iterator<Item = String> {
    let familiar = familiar_reference(reference);
    DOCKER_ABSENCE.into_iter().flat_map(move |prefix| {
        [reference, familiar]
            .into_iter()
            .map(move |name| format!("{prefix}: {name}"))
    })
}

/// Acquisition and removal accept the same named Docker and Podman
/// responses. These spellings are assumptions pending measurement.
pub(super) fn image_absent(ran: &Ran, reference: &str) -> bool {
    named_absence_message(ran).is_some_and(|message| {
        named_image_absences(reference).any(|spelling| spelling == message)
            || message == format!("Error: {reference}: image not known")
    })
}

/// Cold inspection also permits the two unnamed Docker responses.
#[cfg(test)]
pub(super) fn cold_absences(reference: &str) -> impl Iterator<Item = String> {
    named_image_absences(reference).chain(DOCKER_ABSENCE.map(str::to_owned))
}

fn familiar_reference(reference: &str) -> &str {
    let Some(name) = reference.strip_prefix("docker.io/") else {
        return reference;
    };
    let repository = name
        .split_once('@')
        .map_or(name, |(repository, _)| repository);
    let Some((namespace, path)) = repository.split_once('/') else {
        return reference;
    };
    if namespace.is_empty() || registry_like(namespace) || path.split('/').any(str::is_empty) {
        return reference;
    }
    name.strip_prefix("library/")
        .filter(|_| !path.contains('/'))
        .unwrap_or(name)
}

pub(super) fn registry_like(name: &str) -> bool {
    name.contains(['.', ':']) || name == "localhost"
}

/// How many ids [`RunDir::create_new`] tries for one process.
const ID_ATTEMPTS: u32 = 1000;

impl RunDir {
    /// Creates the run directory for `id`, private to its owner on Unix,
    /// and marks it the latest run.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::RunDirInUse`] if it already exists, and
    /// [`Failure::Io`] if it or the latest-run marker cannot be written; a
    /// directory created before the marker failed is removed again.
    pub(crate) fn create(target_dir: &Path, id: String) -> Result<Self, Failure> {
        let runs = target_dir.join(RUNS);
        fs::create_dir_all(&runs).map_err(Failure::io("create the cell runs directory", &runs))?;
        let root = runs.join(&id);
        match private_dir_builder().create(&root) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(Failure::RunDirInUse(root));
            }
            result => result.map_err(Failure::io("create the run directory", &root))?,
        }
        let latest = runs.join(LATEST);
        if let Err(failure) = write_replacing(&Disk, &latest, &id, "mark the latest cell run") {
            let removed = files::remove_dir(&root, Failure::io("remove the run directory", &root));
            return finish(Err(failure), removed);
        }
        Ok(Self { root, id })
    }

    /// Creates a run directory with a new id, `<pid>-<n>` (the pid in
    /// hexadecimal), taking the first `n` whose directory does not exist.
    /// An id is not secret, and it is unique on this target directory only
    /// while earlier runs' directories remain: a run's objects outlive its
    /// directory only if teardown failed, and then the directory stays.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::RunDirInUse`] if every id tried is taken, and
    /// [`Failure::Io`] as [`RunDir::create`] does.
    pub(crate) fn create_new(target_dir: &Path, pid: u32) -> Result<Self, Failure> {
        let mut last = None;
        for attempt in 0..ID_ATTEMPTS {
            match Self::create(target_dir, format!("{pid:x}-{attempt}")) {
                Err(Failure::RunDirInUse(root)) => last = Some(root),
                result => return result,
            }
        }
        Err(Failure::RunDirInUse(
            last.unwrap_or_else(|| target_dir.join(RUNS)),
        ))
    }

    /// The last run created, if its directory still exists.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Io`] if the latest-run marker cannot be read or
    /// names no valid id.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "TODO(#47): `cell down` tears down the latest run")
    )]
    pub(crate) fn latest(target_dir: &Path) -> Result<Option<Self>, Failure> {
        let runs = target_dir.join(RUNS);
        let marker = runs.join(LATEST);
        let id = match fs::read_to_string(&marker) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result.map_err(Failure::io("read the latest cell run", &marker))?,
        };
        let valid = !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !valid {
            return Err(Failure::Io {
                operation: "read the latest cell run",
                path: marker,
                error: "not a run id".to_owned(),
            });
        }
        let root = runs.join(&id);
        Ok(root.is_dir().then_some(Self { root, id }))
    }

    fn state_file(&self) -> PathBuf {
        self.root.join(STATE_FILE)
    }
}

impl Object {
    /// The object's kind, which names it in the state file.
    const fn kind(&self) -> Kind {
        match self {
            Self::Container(_) => Kind::Container,
            Self::Network(_) => Kind::Network,
            Self::Image(_) | Self::OwnerUnknown(_) => Kind::Image,
            Self::Pulled(_) => Kind::Pulled,
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Container(name)
            | Self::Network(name)
            | Self::Image(name)
            | Self::Pulled(name)
            | Self::OwnerUnknown(name) => name,
        }
    }

    /// Reads a state file line's object. An `image` line naming a digest
    /// reference was written for a base image before the run recorded
    /// whether it pulled it, so its owner is unknown; one naming a tag is
    /// an image the run made.
    fn parse(line: &str) -> Option<Self> {
        let (word, name) = line.split_once(' ')?;
        let name = name.to_owned();
        Some(match Kind::from_word(word)? {
            Kind::Container => Self::Container(name),
            Kind::Network => Self::Network(name),
            Kind::Image if name.contains("@sha256:") => Self::OwnerUnknown(name),
            Kind::Image => Self::Image(name),
            Kind::Pulled => Self::Pulled(name),
        })
    }

    /// The engine step that removes the object; none for an image whose
    /// owner is unknown.
    fn removal(&self) -> Option<Step> {
        Some(match self {
            Self::Container(name) => Step::new("remove container", ["rm", "-f", name]),
            Self::Network(name) => Step::new("remove network", ["network", "rm", name]),
            Self::Image(name) | Self::Pulled(name) => Step::new("remove image", ["rmi", name]),
            Self::OwnerUnknown(_) => return None,
        })
    }

    /// A failed removal releases the journal row only for the recorded
    /// object. These engine spellings are assumptions pending measurement.
    fn already_gone(&self, ran: &Ran) -> bool {
        match self {
            Self::Container(name) => named_absence_message(ran).is_some_and(|message| {
                message == format!("Error response from daemon: No such container: {name}")
                    || message == format!("Error: No such container: {name}")
                    || message == format!(
                        r#"Error: no container with name or ID "{name}" found: no such container"#
                    )
            }),
            Self::Network(name) => named_absence_message(ran).is_some_and(|message| {
                message
                    == format!(
                        "Error: unable to find network with name or ID {name}: network not found"
                    )
            }),
            Self::Image(name) | Self::Pulled(name) => image_absent(ran, name),
            Self::OwnerUnknown(_) => false,
        }
    }

    /// Removes the object.
    ///
    /// # Errors
    ///
    /// Returns the failed removal, or [`Failure::OwnerUnknown`] for an
    /// image whose owner is unknown, which is not removed.
    fn remove(&self, run: &mut impl Run) -> Result<(), Failure> {
        let Some(step) = self.removal() else {
            return Err(Failure::OwnerUnknown(self.name().to_owned()));
        };
        let ran = run.run(&step)?;
        if self.already_gone(&ran) {
            Ok(())
        } else {
            require_success(&step, &ran)
        }
    }
}

impl<S: Staging> State<S> {
    /// An empty record whose state file is written through `staging`.
    pub(crate) const fn with_staging(staging: S) -> Self {
        Self {
            objects: Vec::new(),
            staging,
        }
    }

    /// Appends `object` and publishes the state file naming it. Call it
    /// before the object is created, so an interruption leaves nothing
    /// unrecorded.
    ///
    /// Published means the state file was replaced. On Unix a later
    /// [`State::load`] on this host, by the same account, reads it. On
    /// Windows that holds only if the access list the file inherits from
    /// the run directory lets its owner read it, which nothing establishes
    /// or checks ([`files::Staging::make_readable`]). The file is not
    /// synced to stable storage, so a crash of the host can
    /// lose a record; that errs safe, since a lost record leaks an object
    /// and never makes teardown remove one that was not recorded. The
    /// result follows the rename's report ([`Staging::rename`]), which is
    /// exact on the local filesystems the target directory is expected on;
    /// a filesystem that can report a failed rename that took effect is
    /// not supported.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Io`] if the state file was not replaced: the
    /// saved file, what [`State::load`] reads from it, and this record are
    /// then as they were, and the object must not be created. `Ok` means
    /// the replaced file names it, and, with the limits above, that a
    /// later load reads it.
    pub(crate) fn record(&mut self, dir: &RunDir, object: Object) -> Result<(), Failure> {
        self.objects.push(object);
        let saved = self.save(dir);
        if saved.is_err() {
            self.objects.pop();
        }
        saved
    }

    fn save(&self, dir: &RunDir) -> Result<(), Failure> {
        let text = self.objects.iter().fold(String::new(), |text, object| {
            text + object.kind().word() + " " + object.name() + "\n"
        });
        write_replacing(
            &self.staging,
            &dir.state_file(),
            &text,
            "write the cell state file",
        )
    }

    /// Reads a run's state file, as [`State::load`] does, into a record
    /// whose later writes go through `staging`.
    ///
    /// # Errors
    ///
    /// As [`State::load`].
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "TODO(#47): `cell down` tears down the latest run")
    )]
    pub(crate) fn load_with(dir: &RunDir, staging: S) -> Result<Self, Failure> {
        let path = dir.state_file();
        let text = match fs::read_to_string(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self::with_staging(staging));
            }
            result => result.map_err(Failure::io("read the cell state file", &path))?,
        };
        let objects = text
            .lines()
            .enumerate()
            .map(|(index, line)| {
                Object::parse(line).ok_or_else(|| Failure::Io {
                    operation: "read the cell state file",
                    path: path.clone(),
                    error: format!("line {} names no container, network or image", index + 1),
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { objects, staging })
    }
}

impl State {
    /// Reads a run's state file; a missing one records nothing.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Io`] if the file cannot be read or holds a line
    /// that names no object. How a line is read is [`Object::parse`]'s.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "TODO(#47): `cell down` tears down the latest run")
    )]
    pub(crate) fn load(dir: &RunDir) -> Result<Self, Failure> {
        Self::load_with(dir, Disk)
    }
}

/// Removes a run's objects: containers, then networks, then images, each
/// kind in the reverse of the order recorded. An object already gone counts
/// as removed. Every removal is tried, whatever failed before it. An image
/// whose owner is unknown is never removed: it is reported, and stays
/// recorded.
///
/// If everything was removed, the run directory goes too, keys included.
/// Otherwise the keys are removed, the state file is rewritten to record
/// only what remains, so a later teardown can try again, and every
/// failure is reported.
///
/// # Errors
///
/// Returns [`Failure::Teardown`] listing every failure.
pub(crate) fn teardown<S: Staging + Clone>(
    run: &mut impl Run,
    dir: &RunDir,
    state: &State<S>,
) -> Result<(), Failure> {
    let mut failures = Vec::new();
    let mut remaining = Vec::new();
    let mut order: Vec<&Object> = state.objects.iter().rev().collect();
    // A stable sort, so each pass keeps the reverse of the order recorded.
    order.sort_by_key(|object| object.kind().pass());
    for object in order {
        if let Err(failure) = object.remove(run) {
            failures.push(failure);
            remaining.push(object.clone());
        }
    }
    if failures.is_empty() {
        remove_dir(&dir.root, &mut failures);
    } else {
        remaining.reverse();
        let remaining = State {
            objects: remaining,
            staging: state.staging.clone(),
        };
        if let Err(failure) = remaining.save(dir) {
            failures.push(failure);
        }
        remove_dir(&dir.root.join(KEYS), &mut failures);
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(Failure::Teardown(failures))
    }
}

/// What [`down`] does with a recorded image whose owner is unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "TODO(#47): `cell down` takes the operator's word for it"
    )
)]
pub(crate) enum Unknown {
    /// Keep it recorded and report it, so the run directory stays.
    Keep,
    /// The operator has dealt with it, by removing it by hand or by
    /// deciding to keep it: its record is dropped, the image is still never
    /// named to the engine, and the run directory can go.
    Forget,
}

/// Tears down the latest run, if one remains.
///
/// # Errors
///
/// Returns a failure if the run cannot be found, read or torn down.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "TODO(#47): `cell down` tears down the latest run")
)]
pub(crate) fn down(
    run: &mut impl Run,
    target_dir: &Path,
    unknown: Unknown,
) -> Result<Option<String>, Failure> {
    let Some(dir) = RunDir::latest(target_dir)? else {
        return Ok(None);
    };
    let mut state = State::load(&dir)?;
    if unknown == Unknown::Forget {
        state
            .objects
            .retain(|object| !matches!(object, Object::OwnerUnknown(_)));
    }
    teardown(run, &dir, &state)?;
    Ok(Some(dir.id))
}

/// A directory builder that makes directories private to their owner on
/// Unix. On Windows a new directory inherits its parent's access list.
pub(super) fn private_dir_builder() -> fs::DirBuilder {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;

        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        builder
    }
    #[cfg(not(unix))]
    {
        fs::DirBuilder::new()
    }
}

/// Removes a run directory or its keys, adding any failure to `failures`.
fn remove_dir(dir: &Path, failures: &mut Vec<Failure>) {
    if let Err(failure) = files::remove_dir(dir, Failure::io("remove the run directory", dir)) {
        failures.push(failure);
    }
}

/// Writes `contents` to `path` through `staging`, a staged file and a
/// rename ([`files::replace_staged`]), so a reader sees the old contents or
/// the new, never a partial file. An error means the rename did not take
/// effect, on the local filesystems the target directory is expected on;
/// nothing is synced to stable storage, and readability is established on
/// Unix only ([`State::record`]).
fn write_replacing(
    staging: &impl Staging,
    path: &Path,
    contents: &str,
    operation: &'static str,
) -> Result<(), Failure> {
    files::replace_staged(staging, path, contents.as_bytes(), |_, path, error| {
        Failure::io(operation, path)(error)
    })
}
