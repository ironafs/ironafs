// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built Linux process and both model servers in one network namespace.

use std::{
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    process::{Child, Command, Stdio},
    time::Duration,
};

use ironafs_proto::{fs, vl};

use super::model::{Model, NAMES, Reply, VOLUME};

/// Kills and reaps the program if a server assertion or receive fails.
struct Program(Option<Child>);

impl Drop for Program {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[track_caller]
fn serve(socket: &UdpSocket, local: SocketAddr, model: &mut Model, through: usize) {
    let mut bytes = [0; 2048];
    while model.calls < through {
        let (len, source) = socket.recv_from(&mut bytes).unwrap();
        assert_eq!(source, local);
        for reply in model.receive(socket.local_addr().unwrap().port(), &bytes[..len]) {
            assert_eq!(socket.send_to(&reply, source).unwrap(), reply.len());
        }
    }
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "rule 7: ignored venue test runs the program against its real clock and random source"
)]
#[ignore = "requires an isolated Linux network namespace with loopback up and UDP ports 7000, 7001 and 7003 available"]
fn process_lists_on_one_socket_and_reports_success_failures_and_closed_stdout() {
    let local = Ipv4Addr::LOCALHOST;
    let vl_ip = Ipv4Addr::new(127, 0, 0, 2);
    let fs_ip = Ipv4Addr::new(127, 0, 0, 3);
    for (outcome, closed, stdout, stderr, status) in [
        (
            Reply::Directory,
            false,
            NAMES,
            b"suspect=1 hints=0 refused=0\n".as_slice(),
            0,
        ),
        (
            Reply::Missing,
            false,
            b"",
            b"failed: call aborted (vl.get_entry_by_name, outcome)\nsuspect=0 hints=0 refused=0\n"
                .as_slice(),
            1,
        ),
        (
            Reply::Directory,
            true,
            b"",
            b"failed: writing the listing failed: Broken pipe (os error 32)\nsuspect=1 hints=0 refused=0\n"
                .as_slice(),
            1,
        ),
    ] {
        let location = UdpSocket::bind((vl_ip, vl::PORT)).unwrap();
        let file = UdpSocket::bind((fs_ip, fs::PORT)).unwrap();
        for socket in [&location, &file] {
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_ironafs-rx-list"));
        command.args([
            local.to_string(),
            "test.invalid".to_owned(),
            VOLUME.to_owned(),
            vl_ip.to_string(),
            fs_ip.to_string(),
        ]);
        command.stdin(Stdio::null()).stderr(Stdio::piped());
        if closed {
            let (read, write) = io::pipe().unwrap();
            drop(read);
            command.stdout(write);
        } else {
            command.stdout(Stdio::piped());
        }
        let mut child = Program(Some(command.spawn().unwrap()));
        let mut model = Model::new(fs_ip, outcome);
        let client = SocketAddr::from((local, 7001));
        if outcome == Reply::Missing {
            serve(&location, client, &mut model, 1);
        } else {
            serve(&location, client, &mut model, 2);
            serve(&file, client, &mut model, 5);
            assert_eq!(model.answers, 2);
        }
        let output = child.0.take().unwrap().wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(status));
        assert_eq!(output.stdout, stdout);
        assert_eq!(output.stderr, stderr);
        // Rebinding gives direct evidence of process-owned socket teardown.
        let _rebound = UdpSocket::bind(client).unwrap();
    }
}
