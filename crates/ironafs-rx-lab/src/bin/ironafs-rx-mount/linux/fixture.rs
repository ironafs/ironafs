// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Witnesses and holds for the timed model mount in kernel tests.

use std::{
    convert::Infallible,
    ffi::OsStr,
    fs::{self, File},
    io,
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

use ironafs_fuse::{Opcode, driver::Device, init::Negotiated};
use ironafs_rx_lab::{
    model::{ENDPOINTS, ModelLink, ModelPressure, Models},
    mount::{
        RunMode, RunTimes,
        linux::{ChildIds, ProcessLimit, serve_timed_models, start_timed_child},
    },
};

#[expect(
    clippy::disallowed_types,
    reason = "rule 7: the kernel fixture verifies descriptor inheritance through exec"
)]
type Command = std::process::Command;

pub(super) fn serve(
    ids: ChildIds,
    [start, mark, end]: [&OsStr; 3],
    signals: &Path,
    action: &OsStr,
) -> io::Result<Infallible> {
    let mut action = action.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let early;
    let mark = if let Some(case @ ("silent" | "drain")) = action.strip_prefix("early-") {
        // Keep time to reach the held read and leave two seconds for ordinary detach.
        action = case;
        early = mark
            .to_str()
            .and_then(|word| word.parse::<u64>().ok())
            .and_then(|mark| mark.checked_sub(2_000_000_000))
            .ok_or(io::ErrorKind::InvalidInput)?
            .to_string();
        OsStr::new(&early)
    } else {
        mark
    };
    let (device, limit) =
        start_timed_child(ids, RunMode::Models, RunTimes::parse(start, mark, end)?)?;
    fs::write(
        signals.join("mark"),
        limit.mark().instant().as_nanos().to_string(),
    )?;
    fs::write(
        signals.join("end"),
        limit.end().instant().as_nanos().to_string(),
    )?;
    fs::write(signals.join("child-pid"), std::process::id().to_string())?;
    if action == "startup" {
        hold(signals)?;
    }
    let mut models = Models::new()?;
    if action == "silent-start" {
        models.set_silent(ENDPOINTS.first().copied());
    }
    if action == "helper" {
        let helper = Command::new("/usr/bin/sleep")
            .arg("20")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        fs::write(signals.join("helper-pid"), helper.id().to_string())?;
    }
    let mut link = ModelLink::new(models);
    let reading = Arc::new(AtomicBool::new(false));
    let pressure = match action {
        "silent" => Some(ModelPressure::SilentFile),
        "drain" => Some(ModelPressure::FullDrain {
            witness: Some(signals.join("held")),
        }),
        _ => None,
    };
    if let Some(pressure) = pressure {
        link = link.with_read_pressure(pressure, Arc::clone(&reading));
    }
    serve_timed_models(
        FixtureDevice {
            device,
            signals,
            action,
            opcode: AtomicU32::new(0),
            reading,
            limit: &limit,
        },
        ids,
        link,
        &limit,
    )
}

fn hold(signals: &Path) -> io::Result<()> {
    fs::write(signals.join("held"), b"")?;
    // Only process exit releases this operation, even on a spurious wakeup.
    loop {
        std::thread::park();
    }
}

struct FixtureDevice<'a> {
    device: File,
    signals: &'a Path,
    action: &'a str,
    opcode: AtomicU32,
    reading: Arc<AtomicBool>,
    limit: &'a ProcessLimit,
}

impl Device for FixtureDevice<'_> {
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.device.receive(buffer)?;
        let opcode = buffer
            .get(..read)
            .and_then(|frame| frame.get(4..8))
            .and_then(|bytes| bytes.try_into().ok())
            .map_or(0, u32::from_le_bytes);
        self.opcode.store(opcode, Ordering::Relaxed);
        if read > 0 && self.action == "destroy" {
            fs::write(self.signals.join("last-opcode"), opcode.to_string())?;
        }
        if opcode == Opcode::Read as u32 && matches!(self.action, "silent" | "drain") {
            self.reading.store(true, Ordering::Relaxed);
            if self.action == "silent" {
                fs::write(self.signals.join("held"), b"")?;
            }
        }
        Ok(read)
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        let opcode = Opcode::from_u32(self.opcode.load(Ordering::Relaxed));
        let held = match self.action {
            "init" => opcode == Some(Opcode::Init),
            "destroy" => opcode == Some(Opcode::Destroy),
            "release" => opcode == Some(Opcode::Release),
            "reply" | "direct" | "killed" => {
                matches!(opcode, Some(Opcode::Getattr | Opcode::Statx))
            }
            "refusal" => reply
                .get(4..8)
                .and_then(|bytes| bytes.try_into().ok())
                .is_some_and(|bytes| i32::from_le_bytes(bytes) < 0),
            _ => false,
        };
        if held {
            if self.action == "direct" {
                fs::write(self.signals.join("held"), b"")?;
                loop {
                    self.limit.check();
                    ironafs_clock::pause(Duration::from_millis(1));
                }
            }
            hold(self.signals)?;
        }
        self.device.send(reply)
    }

    fn protocol_settled(&self, _: Negotiated) {
        let _ = fs::write(self.signals.join("mounted"), b"");
    }
}
