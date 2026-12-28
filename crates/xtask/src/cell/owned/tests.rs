// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the names, labels and ids of what a run creates, and for
//! removing exactly that.

use std::ffi::OsString;

use super::{Owned, RunId};
use crate::cell::Failure;
use crate::cell::runtime::tests::{FakeRun, args, failed, ok, os};
use crate::cell::runtime::{CLEAN_UP_LIMIT, Ran, Step};

/// The test run's id, as names and labels show it.
pub(in crate::cell) const RUN: &str = "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a";

/// Engine ids, as the engine prints them.
pub(in crate::cell) const BUILDER: &str =
    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub(in crate::cell) const NETWORK: &str =
    "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
pub(in crate::cell) const CHECK: &str =
    "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
pub(in crate::cell) const IMAGE: &str =
    "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";

/// What a look for a container by its name asks for: its id and our label.
pub(in crate::cell) const LOOK: &str = r#"{{.Id}} {{index .Config.Labels "org.ironafs.cell.run"}}"#;

/// The id whose 128 bits are `bits`.
pub(in crate::cell) const fn run_id(bits: u128) -> RunId {
    RunId(bits.to_be_bytes())
}

/// A record of the test run with nothing created yet.
pub(in crate::cell) fn owned() -> Owned {
    Owned::new(RunId([0x5a; 16]))
}

/// The engine's answer to a creation that returned `id`.
pub(in crate::cell) fn created(id: &str) -> Ran {
    ok(format!("{id}\n").as_bytes())
}

/// The name the test run gives its object for `role`.
pub(in crate::cell) fn name(role: &str) -> String {
    format!("ironafs-cell-{RUN}-{role}")
}

/// The arguments that remove the container `id` with its volumes.
pub(in crate::cell) fn rm_with_volumes(id: &str) -> Vec<OsString> {
    os(&["rm", "-f", "-v", id])
}

/// The engine's answer to a look by name that finds `id` labelled `run`.
pub(in crate::cell) fn labelled(id: &str, run: &str) -> Ran {
    created(&format!("{id} {run}"))
}

/// The engine's JSON for the container or image `id` labelled with `run`.
pub(in crate::cell) fn config_json(id: &str, run: &str) -> Ran {
    ok(
        format!(r#"{{"Id":"{id}","Config":{{"Labels":{{"org.ironafs.cell.run":"{run}"}}}}}}"#)
            .as_bytes(),
    )
}

/// The engine's answer that it has no object `asked`, as measured (step 258;
/// test cell specification, section 13, Q7): an empty line, and the words
/// as error output.
fn no_such_object(asked: &str) -> Ran {
    Ran {
        stdout: b"\n".to_vec(),
        ..failed(1, format!("error: no such object: {asked}\n").as_bytes())
    }
}

/// Answers a look at `step`'s last argument: the engine has no such object.
pub(in crate::cell) fn absent(step: &Step) -> Ran {
    no_such_object(step.args.last().unwrap().to_str().unwrap())
}

/// An engine on which the run made a builder, a network, an image from the
/// builder and a container from the image, and which forgets what it
/// removes.
#[track_caller]
fn four_made() -> (FakeRun, Owned) {
    let mut run = FakeRun::strict();
    run.script("start builder", created(BUILDER));
    run.script("create network", created(NETWORK));
    run.script("commit image", created(IMAGE));
    run.script("image's label", config_json(IMAGE, RUN));
    run.script("start check", created(CHECK));
    run.respond("look for removed id", absent);
    let mut owned = owned();
    let builder = owned
        .container(&mut run, "start builder", "builder", &["-e", "A=b"], "base")
        .unwrap();
    assert_eq!(builder, BUILDER);
    assert_eq!(owned.network(&mut run), Ok(NETWORK.to_owned()));
    assert_eq!(owned.commit(&mut run, &builder), Ok(IMAGE.to_owned()));
    assert_eq!(
        owned.container(&mut run, "start check", "check", &[], IMAGE),
        Ok(CHECK.to_owned())
    );
    (run, owned)
}

/// What [`four_made`] returns, on an engine that also removes all four
/// objects without an error.
#[track_caller]
fn four_made_and_removable() -> (FakeRun, Owned) {
    let (mut run, owned) = four_made();
    run.script_ok(&["remove container"; 2]);
    run.script_ok(&["remove network", "remove image"]);
    (run, owned)
}

#[test]
fn run_id_is_128_bits_of_its_source() {
    let bits: Vec<u8> = (0..16).collect();

    assert_eq!(
        RunId::draw(&*bits).unwrap().to_string(),
        "000102030405060708090a0b0c0d0e0f"
    );
    assert_eq!(
        RunId::draw(&bits[..15]).unwrap_err().kind(),
        std::io::ErrorKind::UnexpectedEof
    );
}

#[test]
fn random_run_ids_differ_and_need_the_system_source() {
    if cfg!(unix) {
        assert_ne!(RunId::random().unwrap(), RunId::random().unwrap());
    } else {
        assert!(matches!(RunId::random(), Err(Failure::Io { .. })));
    }
}

/// The label every object of the run carries.
fn label() -> String {
    format!("org.ironafs.cell.run={RUN}")
}

/// The arguments that start the run's container for `role` from `image`,
/// with `options`.
pub(in crate::cell) fn start(role: &str, options: &[&str], image: &str) -> Vec<OsString> {
    let (name, label) = (name(role), label());
    let run = [
        "run",
        "-d",
        "--pull=never",
        "--name",
        &name,
        "--label",
        &label,
    ];
    os(&[&run, options, &[image, "sleep", "1800"]].concat())
}

#[test]
fn created_objects_carry_the_run_id_and_are_never_pulled() {
    let (run, _) = four_made();
    let label = label();

    assert_eq!(
        run.step("start builder").args,
        start("builder", &["-e", "A=b"], "base")
    );
    assert_eq!(
        run.step("create network").args,
        os(&[
            "network",
            "create",
            "--internal",
            "--label",
            &label,
            &name("net")
        ])
    );
    assert_eq!(
        run.step("commit image").args,
        os(&["commit", "--change", &format!("LABEL {label}"), BUILDER])
    );
    assert_eq!(
        run.step("image's label").args,
        os(&["image", "inspect", "-f", "{{json .}}", IMAGE])
    );
}

#[test]
fn creation_answers_other_than_one_id_are_refused() {
    let upper = BUILDER.to_uppercase();
    let two = format!("{BUILDER}\n{BUILDER}");
    for answer in [
        "",
        BUILDER.strip_prefix('b').unwrap(),
        &upper,
        &two,
        IMAGE,
        "WARNING: x",
    ] {
        let mut run = FakeRun::strict();
        run.script("start builder", created(answer));

        assert_eq!(
            owned().container(&mut run, "start builder", "builder", &[], "base"),
            Err(Failure::UnexpectedOutput {
                step: "start builder",
                line: 1
            }),
            "{answer}"
        );
    }
    let mut run = FakeRun::strict();
    run.script("commit image", created(BUILDER));
    assert_eq!(
        owned().commit(&mut run, BUILDER),
        Err(Failure::UnexpectedOutput {
            step: "commit image",
            line: 1
        })
    );
}

#[test]
fn commit_refuses_an_image_without_this_runs_label_or_under_another_id() {
    let other = IMAGE.replace('d', "0");
    for shown in [
        config_json(IMAGE, "00000000000000000000000000000000"),
        config_json(IMAGE, ""),
        config_json(&other, RUN),
        ok(format!(r#"{{"Id":"{IMAGE}","Config":{{"Labels":null}}}}"#).as_bytes()),
    ] {
        let mut run = FakeRun::strict();
        run.script("commit image", created(IMAGE));
        run.script("image's label", shown);

        let mut owned = owned();
        assert_eq!(
            owned.commit(&mut run, BUILDER),
            Err(Failure::NotOwned(IMAGE.to_owned()))
        );
        // It is not shown to be the run's, so it is reported, not removed.
        assert_eq!(
            owned.remove(&mut run),
            Err(Failure::CleanUp(vec![Failure::ImageLost]))
        );
        assert_eq!(run.removals(), Vec::<Vec<OsString>>::new());
    }
    // True of another label and of another id.
    assert_eq!(
        Failure::NotOwned("db".to_owned()).to_string(),
        "db is not shown to be this run's by its id and label, so it was not used or removed"
    );
}

#[test]
fn commit_whose_image_inspection_fails_or_is_unreadable_keeps_the_id_for_the_removal() {
    let step = "image's label";
    let unreadable = |run: &mut FakeRun| {
        run.script(step, ok(b"not json\n"));
        Failure::UnexpectedOutput { step, line: 1 }
    };
    let cut_short = |run: &mut FakeRun| {
        run.stall(step);
        Failure::Deadline(step)
    };
    let refused = |run: &mut FakeRun| run.script_failure(step, "cannot connect");
    let cases: [&dyn Fn(&mut FakeRun) -> Failure; 3] = [&cut_short, &refused, &unreadable];
    for spoil in cases {
        let mut run = FakeRun::strict();
        run.script("commit image", created(IMAGE));
        let expected = spoil(&mut run);
        run.script_ok(&["remove image"]);
        run.respond("look for removed id", absent);

        let mut owned = owned();
        assert_eq!(owned.commit(&mut run, BUILDER), Err(expected));
        assert_eq!(owned.remove(&mut run), Ok(()));
        assert_eq!(run.removals(), [os(&["rmi", IMAGE])]);
    }
}

#[test]
fn remove_takes_each_object_by_its_id_and_asks_for_it_again() {
    let (mut run, owned) = four_made_and_removable();

    assert_eq!(owned.remove(&mut run), Ok(()));

    let look = |id| os(&["inspect", "-f", "{{.Id}}", id]);
    assert_eq!(
        args(&run.steps[5..]),
        [
            rm_with_volumes(CHECK),
            look(CHECK),
            rm_with_volumes(BUILDER),
            look(BUILDER),
            os(&["network", "rm", NETWORK]),
            look(NETWORK),
            os(&["rmi", IMAGE]),
            look(IMAGE),
        ]
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn remove_takes_the_engines_words_for_a_missing_image_for_an_image_only() {
    let words = |step: &Step| {
        let asked = step.args.last().unwrap().to_str().unwrap();
        failed(1, format!("Error: No such image: {asked}\n").as_bytes())
    };
    let (mut run, owned) = four_made_and_removable();
    run.respond("look for removed id", words);

    let still_asked = |id: &str| Failure::Step {
        name: "look for removed id",
        code: Some(1),
        detail: format!("Error: No such image: {id}"),
    };
    assert_eq!(
        owned.remove(&mut run),
        Err(Failure::CleanUp(vec![
            still_asked(CHECK),
            still_asked(BUILDER),
            still_asked(NETWORK),
        ]))
    );
}

/// Removes the four objects [`four_made`] made, on an engine that answers
/// the look for the removed image with exit code 1 and `words`, and knows
/// none of the others.
#[track_caller]
fn remove_when_the_look_for_the_image_says(words: &str) -> Result<(), Failure> {
    let (mut run, owned) = four_made_and_removable();
    for id in [CHECK, BUILDER, NETWORK] {
        run.script("look for removed id", no_such_object(id));
    }
    run.script("look for removed id", failed(1, words.as_bytes()));

    let removed = owned.remove(&mut run);

    assert_eq!(run.steps.last().unwrap().args.last().unwrap(), IMAGE);
    assert_eq!(run.unused(), Vec::<&str>::new());
    removed
}

#[test]
fn remove_takes_either_engines_words_about_the_removed_image() {
    for words in [
        format!("Error: No such image: {IMAGE}\n"),
        format!("Error: {IMAGE}: image not known\n"),
    ] {
        assert_eq!(remove_when_the_look_for_the_image_says(&words), Ok(()));
    }
}

#[test]
fn remove_is_not_confirmed_by_words_about_another_image_or_before_another_error() {
    let other = format!("sha256:{}", "0".repeat(64));
    for words in [
        format!("Error: no such object: {other}"),
        format!("Error: no such object: {IMAGE}\nError: the engine stopped"),
        format!("Error: No such image: {other}"),
        format!("Error: {other}: image not known"),
        format!("Error: No such image: {IMAGE}\nError: the engine stopped"),
        format!("Error: {IMAGE}: image not known\nError: the engine stopped"),
    ] {
        assert_eq!(
            remove_when_the_look_for_the_image_says(&words),
            Err(Failure::CleanUp(vec![Failure::Step {
                name: "look for removed id",
                code: Some(1),
                detail: words.clone(),
            }])),
            "{words}"
        );
    }
}

#[test]
fn remove_reports_every_failure_and_still_tries_the_rest() {
    let (mut run, owned) = four_made();
    // The first container's removal hangs and the second's fails; the
    // network's says it worked, but the engine still knows the network.
    run.stall("remove container");
    run.script("remove container", failed(1, b"device busy\n"));
    run.script_ok(&["remove network", "remove image"]);
    run.script("look for removed id", created(NETWORK));

    assert_eq!(
        owned.remove(&mut run),
        Err(Failure::CleanUp(vec![
            Failure::Deadline("remove container"),
            Failure::Step {
                name: "remove container",
                code: Some(1),
                detail: "device busy".to_owned(),
            },
            Failure::NotRemoved(NETWORK.to_owned()),
        ]))
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
    let share = CLEAN_UP_LIMIT / 4;
    assert_eq!(run.limits, [(5, share), (6, share), (7, share), (9, share)]);
}

/// Has the creation of a container and of a network cut short, and
/// answers the look for each by its name with `shown`.
#[track_caller]
fn cut_short(shown: impl Fn(&str) -> Ran) -> (FakeRun, Result<(), Failure>) {
    let mut run = FakeRun::strict();
    run.stall("start builder");
    run.stall("create network");
    run.respond("look for removed id", absent);
    let mut owned = owned();
    assert_eq!(
        owned.container(&mut run, "start builder", "builder", &[], "base"),
        Err(Failure::Deadline("start builder"))
    );
    assert_eq!(
        owned.network(&mut run),
        Err(Failure::Deadline("create network"))
    );
    for role in ["builder", "net"] {
        run.script("look for name", shown(role));
    }
    run.script_ok(&["remove container", "remove network"]);
    let removed = owned.remove(&mut run);
    let looks = run.steps.iter().filter(|step| step.name == "look for name");
    // Nothing else of an object that may be another's is asked for.
    let network = r#"{{.Id}} {{index .Labels "org.ironafs.cell.run"}}"#;
    assert_eq!(
        args(looks),
        [
            os(&["inspect", "-f", LOOK, &name("builder")]),
            os(&["inspect", "-f", network, &name("net")]),
        ]
    );
    (run, removed)
}

/// The engine's id for the builder or the network, by its `role`.
fn id_for(role: &str) -> &'static str {
    if role == "net" { NETWORK } else { BUILDER }
}

#[test]
fn remove_finds_an_object_without_an_id_by_its_name_and_label() {
    let (run, removed) = cut_short(|role| labelled(id_for(role), RUN));

    assert_eq!(removed, Ok(()));
    assert_eq!(
        run.removals(),
        [rm_with_volumes(BUILDER), os(&["network", "rm", NETWORK])]
    );
}

#[test]
fn remove_keeps_and_reports_our_name_under_another_label() {
    // Another run's label, none as Docker shows it, an empty one, and ours
    // with more after it.
    let more = format!("{RUN} ");
    let other = "00000000000000000000000000000000";
    for label in [other, "<no value>", "", &more] {
        let (run, removed) = cut_short(|role| labelled(id_for(role), label));

        let kept = |role| Failure::NotOwned(name(role));
        assert_eq!(
            removed,
            Err(Failure::CleanUp(vec![kept("builder"), kept("net")]))
        );
        assert_eq!(run.removals(), Vec::<Vec<OsString>>::new());
    }
}

#[test]
fn remove_reports_a_look_that_shows_no_id() {
    for shown in [RUN.to_owned(), format!(" {RUN}"), format!("0 {RUN}")] {
        let (run, removed) = cut_short(|_| created(&shown));

        let unread = || Failure::UnexpectedOutput {
            step: "look for name",
            line: 1,
        };
        assert_eq!(removed, Err(Failure::CleanUp(vec![unread(), unread()])));
        assert_eq!(run.removals(), Vec::<Vec<OsString>>::new());
    }
}

#[test]
fn remove_passes_a_creation_that_left_nothing() {
    let (run, removed) = cut_short(|role| no_such_object(&name(role)));

    assert_eq!(removed, Ok(()));
    assert_eq!(run.removals(), Vec::<Vec<OsString>>::new());
}

#[test]
fn remove_reports_an_image_whose_commit_was_cut_short() {
    let mut run = FakeRun::strict();
    run.stall("commit image");
    let mut owned = owned();
    assert_eq!(
        owned.commit(&mut run, BUILDER),
        Err(Failure::Deadline("commit image"))
    );

    assert_eq!(
        owned.remove(&mut run),
        Err(Failure::CleanUp(vec![Failure::ImageLost]))
    );
}
