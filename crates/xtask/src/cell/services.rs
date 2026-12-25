// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cell's containers and servers (test cell specification, section 4,
//! steps 7 and 8): a private network with no route out, a database, a file
//! and a client container on it from the run's own image, their cell
//! settings, and the servers, the databases' before the file servers. No
//! server has a key: they run in their no-authorization mode, and every
//! container on the network is taken for an administrator.
//!
//! The steps cited are those of
//! `docs/reviews/evidence/269/cell-bring-up.txt`, recorded with Docker
//! 29.1.3.

use std::net::Ipv4Addr;

use super::Failure;
use super::owned::Owned;
use super::runtime::{Run, Step, checked_output, one_line};

#[cfg(test)]
mod tests;

/// The roles of the containers that run servers.
pub(crate) const DATABASE: &str = "db";
pub(crate) const FILE: &str = "fs";

/// The most bytes read of one answer from a container.
const ANSWER_LIMIT: usize = 64 << 10;

/// Replaces the packaged cell settings, `sh <script> <cell> <database
/// address>`: the cell's name, and the database server as the only one of
/// the only cell listed, for the client programs and for the servers
/// (steps 60 to 62).
pub(super) const NAME_CELL: &str = r#"set -eu
mkdir -p /etc/openafs/server
for dir in /etc/openafs /etc/openafs/server; do
    rm -f -- "$dir/ThisCell" "$dir/CellServDB"
    printf '%s\n' "$1" > "$dir/ThisCell"
    printf '>%s\n%s #db\n' "$1" "$2" > "$dir/CellServDB"
done
"#;

/// Makes the partition the fileserver serves, which is no file system of
/// its own (step 70).
pub(super) const PARTITION: &str = "mkdir -p /vicepa && touch /vicepa/AlwaysAttach";

/// Runs the program `$0`, the `bosserver`, with its output in a file
/// (steps 71 and 80).
pub(super) const BOSSERVER: &str = r#"exec "$0" -noauth -nofork >/tmp/bosserver.console 2>&1"#;

/// Prints the one address a container has on its networks. A container on
/// two would show both as one word, which is no address.
const ADDRESS_FORMAT: &str = "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}";

/// The run's three containers, by the engine's ids, and the addresses the
/// answers are compared with.
#[derive(Debug)]
pub(crate) struct Cell {
    /// The cell's name.
    pub(crate) name: String,
    pub(crate) database: String,
    pub(crate) database_address: Ipv4Addr,
    pub(crate) file: String,
    pub(crate) file_address: Ipv4Addr,
    /// The file container's own name, alone and as the private network's
    /// name service gives it (step 91).
    pub(crate) file_names: [String; 2],
    pub(crate) client: String,
}

/// The step `name`: `command` in `container`, where `timeout` signals it to
/// end after 20 seconds and kills it if it still runs 5 seconds later. That
/// limit is beside the run's own, which ends only the engine client.
pub(crate) fn within<const N: usize>(
    name: &'static str,
    container: &str,
    command: [&str; N],
) -> Step {
    let mut step = Step {
        limit: ANSWER_LIMIT,
        ..Step::new(name, ["exec", container, "timeout", "-k", "5", "20"])
    };
    step.args.extend(command.map(Into::into));
    step
}

/// Runs `step`, which must succeed and print nothing.
///
/// # Errors
///
/// As [`checked_output`], and [`Failure::UnexpectedOutput`] for any output.
pub(crate) fn silent(run: &mut impl Run, step: &Step) -> Result<(), Failure> {
    if checked_output(run, step)?.is_empty() {
        Ok(())
    } else {
        Err(Failure::UnexpectedOutput {
            step: step.name,
            line: 1,
        })
    }
}

/// Reads the address of `container` with the step `step`.
///
/// # Errors
///
/// As [`one_line`], and [`Failure::UnexpectedOutput`] for anything
/// but one IPv4 address: an empty one never becomes an expected value.
fn address(run: &mut impl Run, step: &'static str, container: &str) -> Result<Ipv4Addr, Failure> {
    let inspect = Step {
        limit: ANSWER_LIMIT,
        ..Step::new(step, ["inspect", "-f", ADDRESS_FORMAT, container])
    };
    one_line(run, &inspect)?
        .parse()
        .map_err(|_| Failure::UnexpectedOutput { step, line: 1 })
}

/// Creates the private network and the three containers on it, all from
/// `image`, the id the install returned, and replaces the packaged cell
/// settings in each with those of the cell `name` (steps 50 to 62). No port
/// is published and no privilege added.
///
/// # Errors
///
/// Returns the first failed step or malformed answer.
pub(crate) fn start_containers(
    run: &mut impl Run,
    owned: &mut Owned,
    name: &str,
    image: &str,
) -> Result<Cell, Failure> {
    let network = owned.network(run)?;
    let on_network = ["--network", &network];
    let database = owned.container(
        run,
        "start database container",
        DATABASE,
        &on_network,
        image,
    )?;
    let file = owned.container(run, "start file container", FILE, &on_network, image)?;
    let client = owned.container(run, "start client container", "client", &on_network, image)?;
    let database_address = address(run, "database container's address", &database)?;
    let file_address = address(run, "file container's address", &file)?;
    for (step, container) in [
        ("name the cell in the database container", &database),
        ("name the cell in the file container", &file),
        ("name the cell in the client container", &client),
    ] {
        let script = [
            "sh",
            "-c",
            NAME_CELL,
            "sh",
            name,
            &database_address.to_string(),
        ];
        silent(run, &within(step, container, script))?;
    }
    let file_name = owned.name(FILE);
    Ok(Cell {
        name: name.to_owned(),
        database,
        database_address,
        file,
        file_address,
        file_names: [format!("{file_name}.{}", owned.name("net")), file_name],
        client,
    })
}

/// Starts `bosserver` in `container` with the step `step`. It stays in the
/// foreground of a detached call, so the call returns at once.
fn start_bosserver(run: &mut impl Run, step: &'static str, container: &str) -> Result<(), Failure> {
    let start = [
        "exec",
        "-d",
        container,
        "sh",
        "-c",
        BOSSERVER,
        "/usr/sbin/bosserver",
    ];
    silent(run, &Step::new(step, start))
}

/// Has the `bosserver` in `container`, at `address`, create and start the
/// instance `instance` of the type `kind`, which runs `programs`, with the
/// step `step` (steps 72, 73 and 81).
fn create_instance(
    run: &mut impl Run,
    step: &'static str,
    cell: &Cell,
    (container, address): (&str, Ipv4Addr),
    [instance, kind]: [&str; 2],
    programs: &[&str],
) -> Result<(), Failure> {
    let address = address.to_string();
    let create = ["/usr/bin/bos", "create", "-server", &address];
    let mut create = within(step, container, create);
    let instance = ["-instance", instance, "-type", kind, "-cmd"];
    let options = ["-cell", &cell.name, "-noauth"];
    let rest = [&instance[..], programs, &options].concat();
    create.args.extend(rest.into_iter().map(Into::into));
    silent(run, &create)
}

/// Starts the database servers (steps 71 to 73). They are not ready when
/// this returns ([`databases_ready`](super::probe::databases_ready)).
///
/// # Errors
///
/// Returns the first step that failed or printed anything.
pub(crate) fn start_databases(run: &mut impl Run, cell: &Cell) -> Result<(), Failure> {
    start_bosserver(run, "start the databases' bosserver", &cell.database)?;
    for (step, instance, program) in [
        ("create ptserver", "ptserver", "/usr/lib/openafs/ptserver"),
        ("create vlserver", "vlserver", "/usr/lib/openafs/vlserver"),
    ] {
        create_instance(
            run,
            step,
            cell,
            (&cell.database, cell.database_address),
            [instance, "simple"],
            &[program],
        )?;
    }
    Ok(())
}

/// Starts the file servers (steps 70, 80 and 81), once the databases are
/// ready: a fileserver registers its address as it starts.
///
/// # Errors
///
/// As [`start_databases`].
pub(crate) fn start_file_servers(run: &mut impl Run, cell: &Cell) -> Result<(), Failure> {
    let partition = ["sh", "-c", PARTITION];
    silent(run, &within("prepare partition", &cell.file, partition))?;
    start_bosserver(run, "start the file servers' bosserver", &cell.file)?;
    create_instance(
        run,
        "create fileserver",
        cell,
        (&cell.file, cell.file_address),
        ["fs", "fs"],
        &[
            "/usr/lib/openafs/fileserver",
            "/usr/lib/openafs/volserver",
            "/usr/lib/openafs/salvager",
        ],
    )
}
