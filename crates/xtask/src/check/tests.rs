// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for aggregate ordering, optional tools and supervised licence outcomes.

use std::cell::RefCell;
use std::ffi::OsStr;
use std::io::{self, Write};

use super::{
    LicenceAction,
    LicenceAction::{CargoDenyLockedOfflineCheck, ReuseLint},
    LicenceFailure, LicenceOutcome, LicencePort, LicenceRefusal, LicenceResponse, Mode,
    NoSupervisor, ReplyError, check_reuse_result, lists_deny, report_skipped, run_a6_licences,
    run_with,
};
use crate::Error;

struct TestPort<Request, Finish> {
    request: Request,
    finish: Finish,
}

impl<Request, Finish> LicencePort for TestPort<Request, Finish>
where
    Request: FnMut(LicenceAction) -> Result<LicenceResponse, ReplyError>,
    Finish: FnMut() -> Result<(), ReplyError>,
{
    fn request(&mut self, action: LicenceAction) -> Result<LicenceResponse, ReplyError> {
        (self.request)(action)
    }

    fn finish(&mut self) -> Result<(), ReplyError> {
        (self.finish)()
    }
}

fn request_only(
    request: impl FnMut(LicenceAction) -> Result<LicenceResponse, ReplyError>,
) -> impl LicencePort {
    TestPort {
        request,
        finish: || panic!("an unsuccessful aggregate must not finish the licence session"),
    }
}

#[derive(Default)]
struct Transcript(RefCell<Vec<u8>>);

impl Write for &Transcript {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn workflow_step(mode: &crate::workflows::Mode) -> &'static str {
    use crate::workflows::Mode::{Admit, Inspect, SelfTest};

    match mode {
        Inspect => "workflow inspection",
        SelfTest => "workflow self-test",
        Admit(_) => panic!("the aggregate selected workflow admission"),
    }
}

#[test]
fn a6_aggregate_refuses_skipped_licence_checks() {
    for skipped in [ReuseLint, CargoDenyLockedOfflineCheck] {
        let mut port = request_only(|action| {
            let outcome = if action == skipped {
                LicenceOutcome::NotRun
            } else {
                LicenceOutcome::Completed(Some(0))
            };
            Ok(LicenceResponse { action, outcome })
        });
        let mut output = Vec::new();
        let result = run_with(
            Mode::A6(&mut port),
            &mut output,
            |_, _| Ok(()),
            |_| Ok(()),
            |output| {
                check_reuse_result(Err(io::ErrorKind::NotFound.into()), || false, output)?;
                report_skipped("cargo-deny", output)
            },
        );
        assert!(
            matches!(result, Err(Error::A6 { action: Some(action), failure: LicenceFailure::NotRun }) if action == skipped),
            "expected a refusal for skipped {skipped:?}, got {result:?}",
        );
        assert_eq!(output, [] as [u8; 0]);
    }
}

#[test]
fn a6_aggregate_requests_each_exact_licence_action_in_order() {
    let mut requests = Vec::new();
    let transcript = Transcript::default();
    let mut port = TestPort {
        request: |action| {
            requests.push(action);
            writeln!(&transcript, "{action}").unwrap();
            Ok(completed(action))
        },
        finish: || {
            writeln!(&transcript, "finish").unwrap();
            Ok(())
        },
    };
    run_with(
        Mode::A6(&mut port),
        &mut &transcript,
        |mode, output| {
            writeln!(output, "{}", workflow_step(mode)).unwrap();
            Ok(())
        },
        |output| {
            writeln!(output, "remaining checks").unwrap();
            Ok(())
        },
        |_| panic!("a6 entered the optional licence path"),
    )
    .unwrap();

    assert_eq!(requests, [ReuseLint, CargoDenyLockedOfflineCheck]);
    assert_eq!(
        transcript.0.into_inner(),
        b"workflow inspection\nworkflow self-test\nremaining checks\n\
          reuse lint\ncargo deny --locked --offline check\nfinish\ncheck --a6: passed\n"
    );
}

#[test]
fn a6_aggregate_stops_before_the_port_on_workflow_or_check_failure() {
    for failed in [
        "workflow inspection",
        "workflow self-test",
        "remaining checks",
    ] {
        let check = |step| {
            if step == failed {
                Err(Error::UnexpectedOutput(step))
            } else {
                Ok(())
            }
        };
        let mut output = Vec::new();
        let error = run_with(
            Mode::A6(&mut request_only(|_| {
                panic!("licence requested after an earlier failure")
            })),
            &mut output,
            |mode, _| check(workflow_step(mode)),
            |_| check("remaining checks"),
            |_| panic!("a6 entered the optional licence path"),
        )
        .unwrap_err();
        assert!(matches!(error, Error::UnexpectedOutput(step) if step == failed));
        assert_eq!(output, [] as [u8; 0]);
    }
}

#[test]
fn a6_aggregate_refuses_trailing_responses_at_finish() {
    let mut output = Vec::new();
    let mut actions = [ReuseLint, CargoDenyLockedOfflineCheck].into_iter();
    let mut port = TestPort {
        request: |action| {
            assert_eq!(Some(action), actions.next());
            Ok(completed(action))
        },
        finish: || Err(ReplyError::DuplicateResponse),
    };
    let error = run_a6_licences(&mut port, &mut output).unwrap_err();
    assert!(actions.next().is_none());
    assert_eq!(
        error.to_string(),
        "check --a6: finish supervisor session: duplicate supervisor response"
    );
    assert_a6_failure(
        error,
        None,
        &LicenceFailure::Reply(ReplyError::DuplicateResponse),
    );
    assert_eq!(output, [] as [u8; 0]);
}

#[test]
fn a6_aggregate_refuses_tool_and_advisory_failures() {
    use LicenceFailure as Failure;
    use LicenceOutcome as Outcome;
    use LicenceRefusal::{ExpiredAdvisoryData as Expired, MissingAdvisoryData as Missing, Policy};

    let deny = CargoDenyLockedOfflineCheck;
    for (failed, outcome, expected) in [
        (ReuseLint, Outcome::ToolMissing, Failure::ToolMissing),
        (deny, Outcome::ToolMissing, Failure::ToolMissing),
        (deny, Outcome::Refused(Missing), Failure::Refused(Missing)),
        (deny, Outcome::Refused(Expired), Failure::Refused(Expired)),
        (
            ReuseLint,
            Outcome::Refused(Policy),
            Failure::Refused(Policy),
        ),
        (
            deny,
            Outcome::Completed(Some(7)),
            Failure::NonzeroExit(Some(7)),
        ),
        (
            ReuseLint,
            Outcome::Completed(None),
            Failure::NonzeroExit(None),
        ),
    ] {
        let mut output = Vec::new();
        let mut replies = (failed == deny)
            .then(|| Ok(completed(ReuseLint)))
            .into_iter()
            .chain([Ok(LicenceResponse {
                action: failed,
                outcome,
            })]);
        let error = run_a6_licences(&mut request_only(|_| replies.next().unwrap()), &mut output)
            .unwrap_err();
        assert_a6_failure(error, Some(failed), &expected);
        assert!(replies.next().is_none());
        assert_eq!(output, [] as [u8; 0]);
    }
}

#[test]
fn a6_aggregate_refuses_missing_duplicate_reordered_and_failed_responses() {
    use LicenceFailure::{ReorderedResponse, Reply};
    use ReplyError::{DuplicateResponse, MissingResponse, TransportFailure};

    let deny = CargoDenyLockedOfflineCheck;
    for (reuse_passed, response, expected) in [
        (false, Err(MissingResponse), Reply(MissingResponse)),
        (true, Err(MissingResponse), Reply(MissingResponse)),
        (true, Err(DuplicateResponse), Reply(DuplicateResponse)),
        (true, Ok(completed(ReuseLint)), Reply(DuplicateResponse)),
        (false, Ok(completed(deny)), ReorderedResponse(deny)),
        (false, Err(TransportFailure), Reply(TransportFailure)),
    ] {
        let mut output = Vec::new();
        let mut replies = reuse_passed
            .then(|| Ok(completed(ReuseLint)))
            .into_iter()
            .chain([response]);
        let error = run_a6_licences(&mut request_only(|_| replies.next().unwrap()), &mut output)
            .unwrap_err();
        let action = if reuse_passed { deny } else { ReuseLint };
        assert_a6_failure(error, Some(action), &expected);
        assert!(replies.next().is_none());
        assert_eq!(output, [] as [u8; 0]);
    }
}

#[test]
fn a6_aggregate_without_a_supervisor_fails_closed() {
    let mut output = Vec::new();
    let error = run_with(
        Mode::A6(&mut NoSupervisor),
        &mut output,
        |_, _| Ok(()),
        |_| Ok(()),
        |_| panic!("a6 fell back to optional licences"),
    )
    .unwrap_err();
    assert_eq!(error.exit_code(), 1);
    assert_eq!(
        error.to_string(),
        "check --a6: reuse lint: supervisor unavailable"
    );
    assert_a6_failure(
        error,
        Some(ReuseLint),
        &LicenceFailure::Reply(ReplyError::SupervisorUnavailable),
    );
    assert_eq!(output, [] as [u8; 0]);
}

fn completed(action: LicenceAction) -> LicenceResponse {
    LicenceResponse {
        action,
        outcome: LicenceOutcome::Completed(Some(0)),
    }
}

#[track_caller]
fn assert_a6_failure(
    error: Error,
    expected_action: Option<LicenceAction>,
    expected_failure: &LicenceFailure,
) {
    let Error::A6 { action, failure } = error else {
        panic!("expected an a6 refusal, got {error:?}");
    };
    assert_eq!(action, expected_action);
    assert_eq!(&failure, expected_failure);
}

#[test]
fn ordinary_aggregate_preserves_workflow_order_and_optional_skips() {
    let mut output = Vec::new();
    run_with(
        Mode::Local,
        &mut output,
        |mode, output| {
            writeln!(output, "{}", workflow_step(mode)).unwrap();
            Ok(())
        },
        |output| {
            output.extend_from_slice(b"remaining checks\n");
            Ok(())
        },
        |output| {
            check_reuse_result(Err(io::ErrorKind::NotFound.into()), || false, output)?;
            report_skipped("cargo-deny", output)
        },
    )
    .unwrap();

    assert_eq!(
        output,
        b"workflow inspection\nworkflow self-test\nremaining checks\n\
          skipped reuse (not installed)\nskipped cargo-deny (not installed)\n"
    );
}

#[test]
fn check_reports_failure_when_reuse_cannot_start() {
    for (kind, in_path) in [
        (io::ErrorKind::PermissionDenied, false),
        (io::ErrorKind::NotFound, true),
    ] {
        let mut output = Vec::new();
        let Err(Error::Io { operation, source }) =
            check_reuse_result(Err(kind.into()), || in_path, &mut output)
        else {
            panic!("expected a reuse start error");
        };

        assert_eq!(operation, "run reuse lint");
        assert_eq!(source.kind(), kind);
        assert_eq!(output, [] as [u8; 0]);
    }
}

#[test]
fn check_detects_deny_as_an_exact_cargo_command() {
    assert!(lists_deny(b"Installed Commands:\n    check   Check a package\n    deny\n").unwrap());
    assert!(
        !lists_deny(b"Installed Commands:\n    check   Check a package\n    deny-all\n").unwrap()
    );
    assert!(matches!(
        lists_deny(b"Installed Commands:\n"),
        Err(Error::UnexpectedOutput("cargo --list"))
    ));
}

#[test]
fn check_lints_without_a_clippy_configuration_override() {
    // The variable would replace the configuration check-bans proves.
    let command = crate::bans::workspace_clippy(std::path::Path::new("clippy-driver"));
    let removed = command
        .get_envs()
        .any(|(name, value)| name == OsStr::new(crate::bans::CONF_DIR) && value.is_none());
    assert!(
        removed,
        "{CONF_DIR} is not removed",
        CONF_DIR = crate::bans::CONF_DIR
    );
}
