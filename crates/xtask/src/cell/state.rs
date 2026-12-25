// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cell run's private directory and, for `cell pin`, the record of every
//! engine object the run creates, and teardown from that record alone.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::runtime::{Run, Step, clean_up_share, require_success};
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
        expect(dead_code, reason = "TODO(#47): `cell down` reads a recorded network")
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
        /// A kind of engine object, as the state file records it.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(super) enum Kind {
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

    /// The step that removes the object of this kind that the engine knows
    /// as `target`; a container's anonymous volumes go too if `volumes`.
    pub(super) fn removal(self, target: &str, volumes: bool) -> Step {
        match self {
            Self::Container if volumes => Step::new("remove container", ["rm", "-f", "-v", target]),
            Self::Container => Step::new("remove container", ["rm", "-f", target]),
            Self::Network => Step::new("remove network", ["network", "rm", target]),
            Self::Image | Self::Pulled => Step::new("remove image", ["rmi", target]),
        }
    }
}

/// Removes `objects`, given in the order made, with `remove`: containers,
/// then networks, then images, each kind in the reverse of that order.
/// Every removal is tried, whatever failed before it, each in its share of
/// the clean-up's time limit ([`clean_up_share`]). Returns each object not
/// removed, with its failure, in the order tried.
pub(super) fn remove_each<'a, R: Run, T>(
    run: &mut R,
    objects: &'a [T],
    kind: impl Fn(&T) -> Kind,
    remove: impl Fn(&mut R, &T) -> Result<(), Failure>,
) -> Vec<(&'a T, Failure)> {
    let mut order: Vec<&T> = objects.iter().rev().collect();
    // A stable sort, so each pass keeps the reverse of the order made.
    order.sort_by_key(|object| kind(object).pass());
    let share = clean_up_share(order.len());
    order
        .into_iter()
        .filter_map(|object| {
            run.allow(share);
            remove(run, object).err().map(|failure| (object, failure))
        })
        .collect()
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

/// The file under [`RUNS`] naming the last run marked
/// ([`RunDir::mark_latest`]).
const LATEST: &str = "latest";

/// The file in a run directory recording its objects.
const STATE_FILE: &str = "state.txt";

/// The directory in a run directory holding its keys.
pub(crate) const KEYS: &str = "keys";

/// Markers in a failed image step's error output that say the engine has
/// no such image. Docker and Podman word it differently. Ubuntu's Docker
/// 29.1.3 answered with one of them: `image inspect` (test cell
/// specification, section 13, T8) and `rmi` of a name (step 263). For any
/// other version or package of Docker, and for Podman, they are assumed
/// from the engines' usual messages. A failure without them is never read
/// as absent.
const NO_SUCH_IMAGE: &[&str] = &["no such image", "image not known"];

/// Whether `stderr` from a failed image step says the engine has no such
/// image.
pub(crate) fn image_absent(stderr: &[u8]) -> bool {
    has_marker(stderr, NO_SUCH_IMAGE)
}

fn has_marker(stderr: &[u8], markers: &[&str]) -> bool {
    let text = String::from_utf8_lossy(stderr).to_lowercase();
    markers.iter().any(|marker| text.contains(marker))
}

/// How many ids [`RunDir::create_new`] tries for one process.
const ID_ATTEMPTS: u32 = 1000;

impl RunDir {
    /// Creates the run directory for `id`, private to its owner on Unix.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::RunDirInUse`] if it already exists, and
    /// [`Failure::Io`] if it cannot be created.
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
        Ok(Self { root, id })
    }

    /// Marks this the latest run, for a command whose run directory can
    /// outlive it.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Io`] if the marker cannot be written; the run
    /// directory is then removed again.
    pub(crate) fn mark_latest(&self) -> Result<(), Failure> {
        let latest = self.root.with_file_name(LATEST);
        if let Err(failure) = write_replacing(&Disk, &latest, &self.id, "mark the latest cell run")
        {
            return finish(Err(failure), remove_dir(&self.root));
        }
        Ok(())
    }

    /// Creates a run directory with a new id, `<pid>-<n>` (the pid in
    /// hexadecimal), taking the first `n` whose directory does not exist.
    /// An id is not secret, and it is unique on this target directory only
    /// while earlier runs' directories remain. That is enough for
    /// `cell pin`, which names its objects by it: they outlive its directory
    /// only if teardown failed, and then the directory stays. `cell smoke`
    /// names its objects by a random id of its own, and tries to remove its
    /// directory in every case.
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

    /// The last run marked, if its directory still exists.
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
        let unread = Failure::io("read the latest cell run", &marker);
        let Some(id) = files::read_if_exists(&marker, unread)? else {
            return Ok(None);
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
        (!matches!(self, Self::OwnerUnknown(_))).then(|| self.kind().removal(self.name(), false))
    }

    /// Whether `stderr` from a failed removal says the object is already
    /// gone. Docker and Podman word it differently.
    fn already_gone(&self, stderr: &[u8]) -> bool {
        match self {
            Self::Container(_) => has_marker(stderr, &["no such container"]),
            Self::Network(_) => has_marker(stderr, &["no such network", "network not found"]),
            Self::Image(_) | Self::Pulled(_) | Self::OwnerUnknown(_) => image_absent(stderr),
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
        if !ran.success && self.already_gone(&ran.stderr) {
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
        let unread = Failure::io("read the cell state file", &path);
        let Some(text) = files::read_if_exists(&path, unread)? else {
            return Ok(Self::with_staging(staging));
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

/// Removes a run's objects ([`remove_each`]). An object already gone counts
/// as removed. An image whose owner is unknown is never removed: it is
/// reported, and stays recorded.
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
    let (mut remaining, mut failures): (Vec<Object>, Vec<Failure>) =
        remove_each(run, &state.objects, Object::kind, |run, object| {
            object.remove(run)
        })
        .into_iter()
        .map(|(object, failure)| (object.clone(), failure))
        .unzip();
    if failures.is_empty() {
        failures.extend(remove_dir(&dir.root).err());
    } else {
        remaining.reverse();
        let remaining = State {
            objects: remaining,
            staging: state.staging.clone(),
        };
        if let Err(failure) = remaining.save(dir) {
            failures.push(failure);
        }
        failures.extend(remove_dir(&dir.root.join(KEYS)).err());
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
fn private_dir_builder() -> fs::DirBuilder {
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

/// Removes `dir`, a run directory or its keys; one that is missing counts
/// as removed.
///
/// # Errors
///
/// Returns [`Failure::Io`] if it exists and cannot be removed.
pub(super) fn remove_dir(dir: &Path) -> Result<(), Failure> {
    files::remove_dir(dir, Failure::io("remove the run directory", dir))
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
