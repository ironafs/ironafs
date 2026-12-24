// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the cell's servers are asked, and the answers they must give (test
//! cell specification, section 5, from "Databases ready" to "Right
//! answers"). Every question is asked from the client container. A server
//! that answers with exit status 0 has not passed yet: what it said is
//! read too, and a volume listing has to name the volume drawn for this run.
//!
//! The steps cited are those of
//! `docs/reviews/evidence/269/cell-bring-up.txt`, recorded with Docker
//! 29.1.3. That record does not keep blanks at line ends, so the readers
//! ignore them.

use std::net::Ipv4Addr;

use super::definition::is_word;
use super::owned::RunId;
use super::runtime::{Run, Step, checked, checked_output};
use super::services::{Cell, silent, within};
use super::{Failure, is_plain};

#[cfg(test)]
pub(super) mod tests;

/// The lines of an answer, without the blanks at their ends; none for an
/// answer that does not end with a line end, which is cut short.
fn lines(text: &str) -> Option<Vec<&str>> {
    let whole = text.strip_suffix('\n')?;
    Some(
        whole
            .split('\n')
            .map(|line| line.trim_end_matches([' ', '\t']))
            .collect(),
    )
}

/// Whether `text` is the version answer of the server at `address` and
/// `port` (steps 74 and 75): its version is not compared, but not empty.
fn is_version(text: &str, address: Ipv4Addr, port: &str) -> bool {
    match lines(text).as_deref() {
        Some([asked, version]) => {
            *asked == format!("Trying {address} (port {port}):")
                && version
                    .strip_prefix("AFS version:")
                    .is_some_and(|version| is_word(version.trim_start(), is_plain))
        }
        _ => false,
    }
}

/// Whether `text` is the answer of the coordinator at `address` once it is
/// the sync site with recovery state 1f (steps 76 to 79): each said once,
/// in that order. The first alone is said too early (step 76).
fn is_sync_site(text: &str, address: Ipv4Addr) -> bool {
    let Some(lines) = lines(text) else {
        return false;
    };
    let only = |start: &str| {
        let mut found = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.starts_with(start));
        found.next().filter(|_| found.next().is_none())
    };
    let host = format!("Host's addresses are: {address}");
    match (only("I am "), only("Recovery state")) {
        (Some((site_at, site)), Some((state_at, state))) => {
            lines.first().is_some_and(|line| *line == host)
                && (*site == "I am sync site" || site.starts_with("I am sync site "))
                && *state == "Recovery state 1f"
                && site_at < state_at
        }
        _ => false,
    }
}

/// Whether `text` says that a volume was made on the fileserver at `address`
/// (step 90). The answer gives the volume's number, not its name.
fn is_created(text: &str, address: Ipv4Addr) -> bool {
    match lines(text).as_deref() {
        Some([line]) => line
            .strip_prefix("Volume ")
            .and_then(|line| line.split_once(' '))
            .is_some_and(|(id, rest)| {
                id.parse::<u32>().is_ok()
                    && rest == format!("created on partition /vicepa of {address}")
            }),
        _ => false,
    }
}

/// Whether `text` is the database's answer for `volume` (step 91): it
/// starts with the volume's line, the only one, and has one site line,
/// under that volume's, which names the cell's fileserver, by its address
/// or its container's name. The other lines are not compared.
fn is_in_database(text: &str, volume: &str, cell: &Cell) -> bool {
    let Some(lines) = lines(text) else {
        return false;
    };
    let starting = |word: &str| -> Vec<&str> {
        let starts = |line: &&str| line.split_whitespace().next() == Some(word);
        lines.iter().copied().filter(starts).collect()
    };
    let named = lines.first().and_then(|line| line.split(' ').next()) == Some(volume);
    // The lines under the volume's own, blank ones among them: the next
    // that is not indented starts something else, such as another volume.
    let mut own = lines
        .iter()
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' '));
    let [site] = starting("server")[..] else {
        return false;
    };
    let under = own.any(|line| *line == site);
    let site: Vec<&str> = site.split_whitespace().collect();
    let ours = match site.as_slice() {
        ["server", server, "partition", "/vicepa", "RW", "Site"] => {
            *server == cell.file_address.to_string()
                || cell.file_names.iter().any(|name| name == server)
        }
        _ => false,
    };
    named && under && ours && starting(volume).len() == 1
}

/// Whether `text` is the answer of the fileserver at `address` that holds
/// `volume`, on line, and no other volume (step 92).
fn is_on_fileserver(text: &str, volume: &str, address: Ipv4Addr) -> bool {
    let Some(lines) = lines(text) else {
        return false;
    };
    let [head, row, "", totals, ""] = lines.as_slice() else {
        return false;
    };
    let row: Vec<&str> = row.split_whitespace().collect();
    let number = |text: &str| text.parse::<u32>().is_ok();
    *head == format!("Total number of volumes on server {address} partition /vicepa: 1")
        && matches!(row.as_slice(), [name, id, "RW", size, "K", "On-line"]
            if *name == volume && number(id) && number(size))
        && *totals == "Total volumes onLine 1 ; Total volumes offLine 0 ; Total busy 0"
}

/// Asks `step` again and again until `ready` takes its answer, with two
/// seconds between, slept in the client container by the step `pause`. A
/// question that fails is asked again too: the run's time limit ends this,
/// or an answer `ready` refuses.
///
/// # Errors
///
/// Returns [`Failure::Deadline`] once the run's time is over, what `ready`
/// refused, and a client container that cannot sleep any more.
fn wait(
    run: &mut impl Run,
    cell: &Cell,
    step: &Step,
    pause: &'static str,
    ready: impl Fn(&str) -> Result<bool, Failure>,
) -> Result<(), Failure> {
    let pause = within(pause, &cell.client, ["sleep", "2"]);
    loop {
        let ran = run.run(step)?;
        if ran.success && ready(&checked(step, ran)?)? {
            return Ok(());
        }
        silent(run, &pause)?;
    }
}

/// Waits until each of the `servers` at `address` answers with its version
/// (step 74), one after another: the step that asks it, the step that
/// pauses, and its port.
///
/// # Errors
///
/// As [`wait`], and [`Failure::WrongAnswer`] for an answer without one.
fn wait_for_versions(
    run: &mut impl Run,
    cell: &Cell,
    address: Ipv4Addr,
    servers: [(&'static str, &'static str, &str); 2],
) -> Result<(), Failure> {
    for (step, pause, port) in servers {
        let ask = ["/usr/bin/rxdebug", &address.to_string(), port, "-version"];
        wait(run, cell, &within(step, &cell.client, ask), pause, |text| {
            if is_version(text, address, port) {
                Ok(true)
            } else {
                Err(Failure::WrongAnswer(step))
            }
        })?;
    }
    Ok(())
}

/// Waits until both database servers answer with a version and both their
/// coordinators can write (steps 74 to 79).
///
/// # Errors
///
/// As [`wait_for_versions`].
pub(crate) fn databases_ready(run: &mut impl Run, cell: &Cell) -> Result<(), Failure> {
    let address = cell.database_address;
    let servers = [
        ("version of ptserver", "wait for ptserver", "7002"),
        ("version of vlserver", "wait for vlserver", "7003"),
    ];
    wait_for_versions(run, cell, address, servers)?;
    for (step, pause, port) in [
        (
            "ptserver's coordinator",
            "wait for ptserver's coordinator",
            "7002",
        ),
        (
            "vlserver's coordinator",
            "wait for vlserver's coordinator",
            "7003",
        ),
    ] {
        let ask = within(
            step,
            &cell.client,
            ["/usr/bin/udebug", &address.to_string(), port],
        );
        wait(run, cell, &ask, pause, |text| {
            Ok(is_sync_site(text, address))
        })?;
    }
    Ok(())
}

/// The step `name`: the `vos` command `command` about the cell, asked with
/// no key and with addresses shown as numbers.
fn vos<const N: usize>(name: &'static str, cell: &Cell, command: [&str; N]) -> Step {
    let mut step = within(name, &cell.client, ["/usr/bin/vos"]);
    step.args.extend(command.map(Into::into));
    let options = ["-cell", &cell.name, "-noauth", "-noresolve"];
    step.args.extend(options.map(Into::into));
    step
}

/// Waits until both file servers answer with a version and the database
/// lists exactly the cell's fileserver (steps 86, 87 and 89). An empty list
/// is asked for again: it is what the database prints, with exit status 0,
/// for a fileserver that has not registered.
///
/// # Errors
///
/// As [`wait_for_versions`], and [`Failure::WrongAnswer`] for any other
/// list.
pub(crate) fn file_servers_ready(run: &mut impl Run, cell: &Cell) -> Result<(), Failure> {
    let address = cell.file_address;
    let servers = [
        ("version of fileserver", "wait for fileserver", "7000"),
        ("version of volserver", "wait for volserver", "7005"),
    ];
    wait_for_versions(run, cell, address, servers)?;
    let step = "fileserver's registration";
    let ask = vos(step, cell, ["listaddrs"]);
    wait(
        run,
        cell,
        &ask,
        "wait for the registration",
        |text| match lines(text).as_deref() {
            None if text.is_empty() => Ok(false),
            Some([listed]) if *listed == address.to_string() => Ok(true),
            _ => Err(Failure::WrongAnswer(step)),
        },
    )
}

/// A volume's name drawn at random: the first 64 of `drawn`'s bits, so the
/// name is as long as the one measured (step 90).
pub(crate) fn volume_name(drawn: RunId) -> String {
    format!("t.{:.16}", drawn.to_string())
}

/// Makes the volume `made`, requires the database and the fileserver to
/// list it, and requires the database to report `absent`, which was never
/// made, as absent (steps 90 to 93).
///
/// # Errors
///
/// Returns [`Failure::WrongAnswer`] for the first answer that is not the
/// one this run must get, and the failed step otherwise.
pub(crate) fn right_answers(
    run: &mut impl Run,
    cell: &Cell,
    made: &str,
    absent: &str,
) -> Result<(), Failure> {
    let address = cell.file_address;
    let mut expect = |step: Step, right: &dyn Fn(&str) -> bool| {
        if right(&checked_output(run, &step)?) {
            Ok(())
        } else {
            Err(Failure::WrongAnswer(step.name))
        }
    };
    expect(
        vos(
            "create volume",
            cell,
            ["create", &address.to_string(), "a", made],
        ),
        &|text| is_created(text, address),
    )?;
    expect(
        vos("database's answer for the volume", cell, ["examine", made]),
        &|text| is_in_database(text, made, cell),
    )?;
    expect(
        vos(
            "fileserver's answer for the volume",
            cell,
            ["listvol", &address.to_string(), "a"],
        ),
        &|text| is_on_fileserver(text, made, address),
    )?;
    let step = vos("a volume never made", cell, ["examine", absent]);
    let ran = run.run(&step)?;
    let said = String::from_utf8_lossy(&ran.stderr);
    if ran.code == Some(255)
        && ran.stdout.is_empty()
        && lines(&said).as_deref() == Some(&["VLDB: no such entry"])
    {
        Ok(())
    } else {
        Err(Failure::WrongAnswer(step.name))
    }
}
