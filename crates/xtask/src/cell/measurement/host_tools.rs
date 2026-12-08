// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Host-only hash and HTTP tool execution with bounded output.

use std::process::Stdio;

use crate::Command;

use super::*;

const TOOL_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";
const KNOWN_BYTES: &[u8] = b"abc";
pub(super) const KNOWN_DIGEST: &str =
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

pub(super) fn system_tool(name: &str) -> Option<PathBuf> {
    std::env::split_paths(TOOL_PATH)
        .map(|dir| dir.join(name))
        .filter_map(|path| fs::canonicalize(path).ok())
        .find(|path| path.is_file())
}

pub(super) fn scrubbed(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .env("PATH", TOOL_PATH)
        .env("LC_ALL", "C");
    command
}

pub(super) fn bounded_output(
    command: &mut Command,
    input: Option<&[u8]>,
    limit: usize,
) -> Result<(Option<i32>, Vec<u8>), &'static str> {
    let capture = capture_output(command, input, limit)?;
    if capture.capped {
        Err("malformed")
    } else {
        Ok((capture.code, capture.bytes))
    }
}

pub(super) struct OutputCapture {
    pub(super) bytes: Vec<u8>,
    pub(super) code: Option<i32>,
    pub(super) capped: bool,
}

pub(super) fn capture_output(
    command: &mut Command,
    input: Option<&[u8]>,
    limit: usize,
) -> Result<OutputCapture, &'static str> {
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "missing")?;

    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let mut bytes = Vec::new();
    let (written, read) = std::thread::scope(|scope| {
        let writer = scope.spawn(|| match (stdin, input) {
            (Some(mut pipe), Some(input)) => pipe.write_all(input),
            _ => Ok(()),
        });
        let wanted = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
        let read = stdout.map_or(Ok(0), |pipe| pipe.take(wanted).read_to_end(&mut bytes));
        if read.is_err() || bytes.len() > limit {
            let _ = child.kill();
        }
        (writer.join(), read)
    });
    let status = child.wait().map_err(|_| "missing")?;
    read.map_err(|_| "missing")?;
    let capped = bytes.len() > limit;
    if !capped {
        written.map_err(|_| "missing")?.map_err(|_| "missing")?;
    }
    Ok(OutputCapture {
        bytes,
        code: status.code(),
        capped,
    })
}

pub(super) struct HostHash {
    tool: PathBuf,
    name: &'static str,
    args: &'static [&'static str],
    env: PathBuf,
}

/// Lets the existing stdin-digest parser consume the output from an absolute
/// host executable. The container-shaped arguments carry no host authority.
struct HostHashRun<'a> {
    command: &'a mut Command,
    error: Option<&'static str>,
}

impl Run for HostHashRun<'_> {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        match bounded_output(self.command, step.stdin.as_deref(), 128) {
            Ok((code, stdout)) => Ok(Ran {
                success: code == Some(0),
                code,
                stdout,
                stderr: Vec::new(),
            }),
            Err(error) => {
                self.error = Some(error);
                Err(missing(step.name))
            }
        }
    }
}

impl HostHash {
    pub(super) fn resolve() -> Option<Self> {
        let (name, tool, args): (_, _, &[_]) = if let Some(tool) = system_tool("sha256sum") {
            ("sha256sum", tool, &[])
        } else if std::env::consts::OS == "macos" {
            ("shasum", system_tool("shasum")?, &["-a", "256"])
        } else {
            return None;
        };
        Some(Self {
            tool,
            name,
            args,
            env: system_tool("env")?,
        })
    }

    fn scrubber(&self) -> Command {
        let mut command = scrubbed(&self.env);
        command
            .args(["-i", "LC_ALL=C"])
            .arg(format!("PATH={TOOL_PATH}"));
        command
    }

    fn digest(command: &mut Command, bytes: &[u8]) -> Result<Digest, &'static str> {
        let mut run = HostHashRun {
            command,
            error: None,
        };
        measure_bytes(&mut run, "host sha256sum", "host", bytes).map_err(|failure| {
            run.error.unwrap_or(match failure {
                Failure::UnexpectedOutput { .. } => "malformed",
                _ => "missing",
            })
        })
    }

    pub(super) fn hash(&self, bytes: &[u8]) -> Result<Digest, &'static str> {
        Self::digest(self.scrubber().arg(&self.tool).args(self.args), bytes)
    }

    pub(super) fn inherited_control(&self, scratch: &Path) -> Result<Digest, &'static str> {
        let shadow = scratch.join("hash-control");
        state::private_dir_builder()
            .create(&shadow)
            .map_err(|_| "missing")?;
        let result = (|| {
            // Copy an executable which always fails so a PATH lookup through
            // the planted directory cannot return the known digest.
            let false_tool = system_tool("false").ok_or("missing")?;
            let planted = shadow.join(self.name);
            fs::copy(false_tool, &planted).map_err(|_| "missing")?;
            let path = std::env::join_paths(
                std::iter::once(shadow.clone()).chain(std::env::split_paths(TOOL_PATH)),
            )
            .map_err(|_| "missing")?;

            let shell = system_tool("sh").ok_or("missing")?;
            let found = bounded_output(
                scrubbed(&shell).env("PATH", &path).args([
                    "-c",
                    "command -v \"$1\"",
                    "sh",
                    self.name,
                ]),
                None,
                4096,
            )?;
            if found.0 != Some(0)
                || std::str::from_utf8(&found.1)
                    .ok()
                    .and_then(|s| s.strip_suffix('\n'))
                    .map(Path::new)
                    != Some(planted.as_path())
            {
                return Err("malformed");
            }
            Self::digest(
                self.scrubber()
                    .env("PATH", path)
                    .env("PERL5LIB", &shadow)
                    .env("PERL5OPT", "-MIronafsHashControl")
                    .arg(shell)
                    .args([
                        "-c",
                        r#"test "$PATH" = "$1" && test "$LC_ALL" = C &&
                           test -z "${PERL5LIB+x}${PERL5OPT+x}" && shift && exec "$@""#,
                        "sh",
                    ])
                    .arg(TOOL_PATH)
                    .arg(&self.tool)
                    .args(self.args),
                KNOWN_BYTES,
            )
        })();
        fs::remove_dir_all(&shadow).map_err(|_| "missing")?;
        result
    }

    pub(super) fn measure(output: &mut Evidence, scratch: &Path) -> Result<Option<Self>, Failure> {
        let tool = Self::resolve();
        let path = tool
            .as_ref()
            .map_or_else(|| "missing".into(), |tool| tool.tool.to_string_lossy());
        output.note("host_sha256_path", path)?;
        if let Some(tool) = &tool {
            hash_controls(
                output,
                |bytes| tool.hash(bytes),
                || tool.inherited_control(scratch),
            )?;
        } else {
            hash_controls(output, |_| Err("missing"), || Err("missing"))?;
        }
        Ok(tool)
    }
}

/// Records the same three controls used by the advisory measurement and
/// gives the checked path a result it can require before reading inputs.
pub(super) fn hash_controls(
    output: &mut Evidence,
    hash: impl Fn(&[u8]) -> identity::Field<Digest>,
    inherited: impl FnOnce() -> identity::Field<Digest>,
) -> Result<Observation, Failure> {
    let expected = Digest::parse_hex(KNOWN_DIGEST);
    let controls = [
        ("host_sha256_known_bytes", hash(KNOWN_BYTES), true),
        ("host_sha256_changed_byte", hash(b"abd"), false),
        ("host_sha256_inherited_environment", inherited(), true),
    ];
    let mut result = Observation::Pass;
    for (key, actual, equal) in controls {
        let observed = match actual {
            Ok(digest) if (Some(digest) == expected) == equal => Observation::Pass,
            Ok(_) | Err("malformed") => Observation::Reject,
            Err(_) => Observation::Missing,
        };
        output.note(
            key,
            if observed == Observation::Pass {
                "pass"
            } else {
                "fail"
            },
        )?;
        match observed {
            Observation::Reject => result = Observation::Reject,
            Observation::Missing if result == Observation::Pass => result = Observation::Missing,
            _ => (),
        }
    }
    Ok(result)
}
