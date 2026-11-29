// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pinned archive as the only apt source of a builder container: the
//! sources text is generated, never configured, and apt's update must
//! verify the snapshot's signature against the image's archive keyring.

use super::Failure;
use super::definition::{Arch, Definition, DefinitionError};
use super::runtime::{Ran, Run, Step, require_success, run_step};
use super::state::{Object, RunDir, State, image_absent};

#[cfg(test)]
mod tests;

/// The archive keyring the pinned image ships, which apt checks the
/// snapshot's signed `InRelease` against.
const KEYRING: &str = "/usr/share/keyrings/debian-archive-keyring.gpg";

/// Writes the apt source from standard input, removes the image's own
/// sources, and stops packages from starting services while they install.
const WRITE_SOURCES: &str = "set -eu
cat > /etc/apt/sources.list.d/cell.sources
rm -f /etc/apt/sources.list.d/debian.sources /etc/apt/sources.list
printf '#!/bin/sh\\nexit 101\\n' > /usr/sbin/policy-rc.d
chmod 0755 /usr/sbin/policy-rc.d
";

/// apt output that means a source was not verified, or was accepted with a
/// weaker check. Any warning is refused.
const UNVERIFIED: &[&str] = &[
    "NO_PUBKEY",
    "EXPKEYSIG",
    "BADSIG",
    "is not signed",
    "GPG error",
    "W: ",
];

/// The name of the archive update step.
const UPDATE: &str = "apt-get update";

/// Whether the engine held the base image's exact reference before the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Presence {
    /// It was there: the run reuses it and never removes it.
    Present,
    /// The engine said it has no such image: the run pulls it and owns it.
    Absent,
}

/// Asks the engine whether it holds `image`, the exact repository and
/// platform digest reference, and checks that a held image is for
/// `platform`. An engine that says it has no such image is the only answer
/// taken as absent; any other failure is reported, and the run takes no
/// ownership of the image.
///
/// # Errors
///
/// Returns [`Failure::Step`] if the engine's answer is neither,
/// [`Failure::WrongPlatform`] for a held image of another platform, and
/// [`Failure::UnexpectedOutput`] for an answer that is not one line.
fn base_presence(run: &mut impl Run, image: &str, platform: &str) -> Result<Presence, Failure> {
    let step = Step::new(
        "inspect base image",
        [
            "image",
            "inspect",
            "--format",
            "{{.Os}}/{{.Architecture}}",
            image,
        ],
    );
    let ran = run.run(&step)?;
    if !ran.success && image_absent(&ran.stderr) {
        return Ok(Presence::Absent);
    }
    require_success(&step, &ran)?;
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let mut lines = stdout.lines();
    let (Some(found), None) = (lines.next(), lines.next()) else {
        return Err(Failure::UnexpectedOutput {
            step: step.name,
            line: 1,
        });
    };
    if found == platform {
        Ok(Presence::Present)
    } else {
        Err(Failure::WrongPlatform {
            image: image.to_owned(),
            wanted: platform.to_owned(),
            found: found.to_owned(),
        })
    }
}

/// The single deb822 source for the pinned snapshot, checked against the
/// image's archive keyring. It carries no option that weakens the check.
pub(crate) fn sources(def: &Definition) -> String {
    format!(
        "Types: deb\nURIs: {}\nSuites: {}\nComponents: {}\nSigned-By: {KEYRING}\n",
        def.snapshot.url(),
        def.snapshot.suite,
        def.snapshot.component
    )
}

/// Refuses an archive update that failed, or whose output reports an
/// unverified source or any warning, even with a zero exit status.
///
/// # Errors
///
/// Returns [`Failure::Step`] for a failed update and
/// [`Failure::ArchiveNotVerified`] naming the first such line.
pub(crate) fn check_apt_update(ran: &Ran) -> Result<(), Failure> {
    require_success(&Step::new(UPDATE, []), ran)?;
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    match stdout
        .lines()
        .chain(stderr.lines())
        .find(|line| UNVERIFIED.iter().any(|marker| line.contains(marker)))
    {
        Some(line) => Err(Failure::ArchiveNotVerified(line.to_owned())),
        None => Ok(()),
    }
}

/// Starts a builder container from the pinned platform image, with the
/// snapshot as its only apt source, and updates and checks the archive.
///
/// The run owns the base image only if the engine said it had no such
/// image: then the image is recorded as pulled before the pull, so
/// teardown removes it even after a pull that failed or was interrupted. A
/// base image the engine already held for the pinned platform is reused,
/// never pulled or recorded, so teardown leaves it. The container, named
/// `container`, is recorded before it is created.
///
/// # Errors
///
/// Returns [`Failure::Definition`] if `arch` has no platform pin, before
/// any step runs; the probe's failure, with nothing recorded or pulled, if
/// the engine cannot say whether it holds the image; and the first failed
/// step or check otherwise.
pub(crate) fn prepare(
    run: &mut impl Run,
    def: &Definition,
    arch: Arch,
    dir: &RunDir,
    state: &mut State,
    container: &str,
) -> Result<(), Failure> {
    let digest = def
        .image
        .platforms
        .iter()
        .find(|(pinned, _)| *pinned == arch)
        .map(|(_, digest)| *digest)
        .ok_or_else(|| {
            Failure::Definition(vec![DefinitionError::MissingArch {
                arch: arch.debian(),
            }])
        })?;
    let image = format!("{}@sha256:{digest}", def.image.repository);
    let platform = format!("linux/{}", arch.debian());
    if base_presence(run, &image, &platform)? == Presence::Absent {
        state.record(dir, Object::Pulled(image.clone()))?;
        run_step(
            run,
            &Step::new("pull image", ["pull", "--platform", &platform, &image]),
        )?;
    }
    state.record(dir, Object::Container(container.to_owned()))?;
    run_step(
        run,
        &Step::new(
            "start builder",
            [
                "run",
                "-d",
                "--name",
                container,
                "--platform",
                &platform,
                "-e",
                "DEBIAN_FRONTEND=noninteractive",
                &image,
                "sleep",
                "infinity",
            ],
        ),
    )?;
    run_step(
        run,
        &Step {
            stdin: Some(sources(def).into_bytes()),
            ..Step::new(
                "write sources",
                ["exec", "-i", container, "sh", "-c", WRITE_SOURCES],
            )
        },
    )?;
    let ran = run.run(&Step::new(UPDATE, ["exec", container, "apt-get", "update"]))?;
    check_apt_update(&ran)
}
