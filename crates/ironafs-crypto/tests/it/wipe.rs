// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wipe traces for synthetic keys and computations.

use core::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};

use ironafs_crypto::opaque_reference_hmac::{
    Computation, KEY_LEN, Key, TooLong, Wipe, WrongKeyLength, compute,
};
use ironafs_test_support::wipe::{Report, Scope, check, record};

use self::trace::{CORE, Checkpoint, Expected, Fault, Place, compare};

mod trace;

#[test]
fn production_wipe_clears_nonzero_slices_for_the_checking_wiper() {
    let scope = Scope::checking(3, ironafs_os::wipe).unwrap();
    let mut bytes = [0xa5; 66];
    for (ordinal, len) in [8, 32, 64].into_iter().enumerate() {
        bytes.fill(0xa5);
        check(&mut bytes[1..=len]);
        assert_eq!(scope.count(), Ok(ordinal + 1));
        assert!(
            bytes[1..=len].iter().all(|&byte| byte == 0),
            "wipe {ordinal}"
        );
        assert_eq!(bytes[0], 0xa5);
        assert_eq!(bytes[len + 1], 0xa5);
    }
    let report = scope.report().unwrap();
    assert_eq!(
        report
            .events
            .iter()
            .map(|event| event.length)
            .collect::<Vec<_>>(),
        [8, 32, 64]
    );
    assert_eq!(report.nonzero, []);
}

#[test]
fn production_wipe_can_be_supplied_directly_at_key_handover() {
    let mut bytes = [0x5a; KEY_LEN];
    let _key = Key::new(&mut bytes, Wipe::new(ironafs_os::wipe)).unwrap();
    assert_eq!(bytes, [0; KEY_LEN]);
}

struct Path {
    scope: Scope,
    wipe: Wipe,
    expected: Vec<Expected>,
    checkpoints: Vec<Checkpoint>,
    uncleared_q: bool,
}

impl Path {
    fn new(checker: Option<fn(&mut [u8])>, capacity: usize) -> Self {
        let (scope, wipe) = if let Some(erase) = checker {
            (Scope::checking(capacity, erase).unwrap(), Wipe::new(check))
        } else {
            (Scope::recording(capacity).unwrap(), Wipe::new(record))
        };
        Self {
            scope,
            wipe,
            expected: vec![],
            checkpoints: vec![],
            uncleared_q: false,
        }
    }

    fn at(&self) -> usize {
        self.checkpoints.len()
    }

    fn note(&mut self, at: &'static str, observed: usize) {
        self.checkpoints.push(Checkpoint {
            at,
            observed,
            due: self.expected.len(),
        });
    }

    fn checkpoint(&mut self, at: &'static str) {
        self.note(at, self.scope.count().unwrap());
    }

    fn handover(&mut self, bytes: &mut [u8]) -> Result<Key, WrongKeyLength> {
        self.checkpoint("before handover");
        let address = bytes.as_ptr().addr();
        let length = bytes.len();
        let result = Key::new(bytes, self.wipe);
        let observed = self.scope.count().unwrap();
        self.expected.push(Expected {
            place: Place::Q,
            length,
            address: Some(address),
            live: self.at()..usize::MAX,
        });
        self.note("handover return", observed);
        self.uncleared_q |= bytes.iter().any(|&byte| byte != 0);
        result
    }

    fn core(&mut self, born: usize) {
        let end = self.at() + 1;
        self.expected.extend(CORE.map(|(place, length)| Expected {
            place,
            length,
            address: None,
            live: born..end,
        }));
    }

    fn key(&mut self, born: usize) {
        self.expected.push(Expected {
            place: Place::K,
            length: KEY_LEN,
            address: None,
            live: born..self.at() + 1,
        });
    }

    #[track_caller]
    fn finish(self) {
        let (report, expected, checkpoints, uncleared_q) = self.report();
        assert_eq!(compare(&expected, &checkpoints, &report), Ok(()));
        assert!(!uncleared_q, "Q was nonzero at handover return");
    }

    fn report(self) -> (Report, Vec<Expected>, Vec<Checkpoint>, bool) {
        (
            self.scope.report().unwrap(),
            self.expected,
            self.checkpoints,
            self.uncleared_q,
        )
    }
}

fn both(capacity: usize, mut case: impl FnMut(Path)) {
    case(Path::new(None, capacity));
    case(Path::new(Some(ironafs_os::wipe), capacity));
}

#[test]
fn w01_refusal_wipes_only_the_input() {
    for length in [0, 1, 31, 33, 64, 131] {
        both(1, |mut path| {
            let mut input = vec![0xa5; length + 2];
            assert_eq!(
                path.handover(&mut input[1..=length]).unwrap_err(),
                WrongKeyLength
            );
            path.finish();
            assert_eq!((input[0], input[length + 1]), (0xa5, 0xa5));
        });
    }
}

#[test]
fn w02_key_handover_and_drop() {
    both(2, |mut path| {
        let mut input = [0x5a; KEY_LEN + 2];
        let born = path.at();
        let key = path.handover(&mut input[1..=KEY_LEN]).unwrap();
        let moved = Some(key);
        drop(moved);
        path.key(born);
        path.checkpoint("key drop");
        path.finish();
        assert_eq!((input[0], input[KEY_LEN + 1]), (0x5a, 0x5a));
    });
}

#[test]
fn w03_one_shot_retires_the_computation() {
    for len in [0, 55, 56, 63, 64, 65] {
        both(11, |mut path| {
            let mut input = [0x5a; KEY_LEN];
            let key_born = path.at();
            let key = path.handover(&mut input).unwrap();
            let core_born = path.at();
            let _reference = compute(&key, &vec![0x5b; len]).unwrap();
            path.core(core_born);
            path.checkpoint("compute return");
            drop(key);
            path.key(key_born);
            path.checkpoint("key drop");
            path.finish();
        });
    }
}

#[test]
fn w04_streaming_retires_the_computation() {
    for len in [0, 55, 56, 63, 64, 65] {
        both(11, |mut path| {
            let mut input = [0x5a; KEY_LEN];
            let key_born = path.at();
            let key = path.handover(&mut input).unwrap();
            let core_born = path.at();
            let stream = Computation::new(&key).unwrap();
            path.checkpoint("start return");
            let mut moved = stream;
            if len != 0 {
                moved.update(&[]).unwrap();
                path.checkpoint("empty update");
                for chunk in vec![0x5b; len].chunks(19) {
                    moved.update(chunk).unwrap();
                    path.checkpoint("split update");
                }
            }
            let _reference = moved.finish().unwrap();
            path.core(core_born);
            path.checkpoint("finish return");
            drop(key);
            path.key(key_born);
            path.checkpoint("key drop");
            path.finish();
        });
    }
}

#[test]
fn w05_abandonment_wipes_an_unused_or_partial_stream() {
    for partial in [false, true] {
        both(11, |mut path| {
            let mut input = [0x61; KEY_LEN];
            let key_born = path.at();
            let key = path.handover(&mut input).unwrap();
            let core_born = path.at();
            let mut stream = Computation::new(&key).unwrap();
            path.checkpoint("start return");
            if partial {
                stream.update(b"partial block").unwrap();
                path.checkpoint("update return");
            }
            drop(stream);
            path.core(core_born);
            path.checkpoint("stream drop");
            drop(key);
            path.key(key_born);
            path.checkpoint("key drop");
            path.finish();
        });
    }
}

#[derive(Debug, PartialEq, Eq)]
struct SourceError;

fn read_chunk() -> Result<&'static [u8], SourceError> {
    Err(SourceError)
}

fn interrupted(path: &mut Path, input: &mut [u8]) -> Result<(), SourceError> {
    let key = path.handover(input).unwrap();
    let mut stream = Computation::new(&key).unwrap();
    path.checkpoint("start return");
    stream.update(b"first chunk").unwrap();
    path.checkpoint("update return");
    let chunk = read_chunk()?;
    stream.update(chunk).unwrap();
    Ok(())
}

#[test]
fn w06_source_error_drops_both_owners() {
    both(11, |mut path| {
        let mut input = [0x62; KEY_LEN];
        let key_born = path.at();
        // The pre-handover and return checkpoints precede stream construction.
        let core_born = key_born + 2;
        assert_eq!(interrupted(&mut path, &mut input), Err(SourceError));
        path.core(core_born);
        path.key(key_born);
        path.checkpoint("source error");
        path.finish();
    });
}

struct Marker;

struct PanickingBytes<'a> {
    scope: &'a Scope,
    at: &'a Cell<Option<usize>>,
}

impl AsRef<[u8]> for PanickingBytes<'_> {
    fn as_ref(&self) -> &[u8] {
        self.at.set(Some(self.scope.count().unwrap()));
        panic_any(Marker);
    }
}

#[test]
fn w07_unwind_inside_update_drops_both_owners() {
    both(11, |mut path| {
        let mut input = [0x63; KEY_LEN];
        let marker = Cell::new(None);
        let key_born = path.at();
        let mut core_born = None;
        let result = catch_unwind(AssertUnwindSafe(|| {
            let key = path.handover(&mut input).unwrap();
            core_born = Some(path.at());
            let mut stream = Computation::new(&key).unwrap();
            path.checkpoint("start return");
            stream.update(b"first chunk").unwrap();
            path.checkpoint("before panicking update");
            let _ = stream.update(&PanickingBytes {
                scope: &path.scope,
                at: &marker,
            });
        }));
        assert!(result.unwrap_err().is::<Marker>());
        path.note("marker in update", marker.get().unwrap());
        path.core(core_born.unwrap());
        path.key(key_born);
        path.checkpoint("update catch");
        path.finish();
    });
}

fn propagate_refusal(
    path: &mut Path,
    mut stream: Computation,
    finish: bool,
    refuse: fn() -> Result<(), TooLong>,
) -> Result<(), TooLong> {
    stream.update(b"accepted prefix")?;
    path.checkpoint("accepted prefix");
    if finish {
        let _reference = stream.finish()?;
    }
    refuse()?;
    Ok(())
}

#[test]
fn w08_synthetic_refusals_exercise_the_retirement_paths() {
    for finish in [false, true] {
        both(11, |mut path| {
            let mut input = [0x64; KEY_LEN];
            let key_born = path.at();
            let key = path.handover(&mut input).unwrap();
            let core_born = path.at();
            let stream = Computation::new(&key).unwrap();
            path.checkpoint("start return");
            assert_eq!(
                propagate_refusal(&mut path, stream, finish, || Err(TooLong)),
                Err(TooLong)
            );
            path.core(core_born);
            path.checkpoint("refusal return");
            drop(key);
            path.key(key_born);
            path.checkpoint("key drop");
            path.finish();
        });
    }
}

#[test]
fn w09_unwind_after_handover_observes_return_before_marker() {
    for accepted in [false, true] {
        both(if accepted { 2 } else { 1 }, |mut path| {
            let mut input = vec![0x65; if accepted { KEY_LEN } else { KEY_LEN - 1 }];
            let born = path.at();
            let mut returned = None;
            let result = catch_unwind(AssertUnwindSafe(|| {
                let key = path.handover(&mut input);
                returned = Some(key.as_ref().map(|_| ()).map_err(|&error| error));
                path.checkpoint("handover marker");
                panic_any(Marker);
            }));
            assert!(result.unwrap_err().is::<Marker>());
            assert_eq!(
                returned,
                Some(if accepted {
                    Ok(())
                } else {
                    Err(WrongKeyLength)
                })
            );
            if accepted {
                path.key(born);
            }
            path.checkpoint("handover catch");
            path.finish();
        });
    }
}

#[test]
fn w10_interleaved_streams_outlive_the_key_and_retire_in_reverse_order() {
    both(20, |mut path| {
        let mut input = [0x66; KEY_LEN];
        let key_born = path.at();
        let key = path.handover(&mut input).unwrap();
        let a_born = path.at();
        let mut a = Computation::new(&key).unwrap();
        path.checkpoint("first start");
        let b_born = path.at();
        let mut b = Computation::new(&key).unwrap();
        path.checkpoint("second start");
        a.update(b"a").unwrap();
        path.checkpoint("first update");
        b.update(b"b").unwrap();
        path.checkpoint("second update");
        a.update(b"c").unwrap();
        path.checkpoint("interleaved update");
        drop(key);
        path.key(key_born);
        path.checkpoint("key dropped first");
        let _b = b.finish().unwrap();
        path.core(b_born);
        path.checkpoint("second finish");
        let _a = a.finish().unwrap();
        path.core(a_born);
        path.checkpoint("first finish");
        path.finish();
    });
}

#[test]
fn w11_two_keys_and_successive_one_shot_calls_have_independent_lifetimes() {
    both(40, |mut path| {
        let mut one = [0x67; KEY_LEN];
        let mut two = [0x68; KEY_LEN];
        let one_born = path.at();
        let key_a = path.handover(&mut one).unwrap();
        let two_born = path.at();
        let key_b = path.handover(&mut two).unwrap();

        let a_born = path.at();
        let a = Computation::new(&key_a).unwrap();
        path.checkpoint("first start");
        let b_born = path.at();
        let b = Computation::new(&key_b).unwrap();
        path.checkpoint("second start");
        for key in [&key_a, &key_b] {
            let born = path.at();
            let _answer = compute(key, b"one shot").unwrap();
            path.core(born);
            path.checkpoint("one-shot return");
        }
        let _first = a.finish().unwrap();
        path.core(a_born);
        path.checkpoint("first finish");
        let _second = b.finish().unwrap();
        path.core(b_born);
        path.checkpoint("second finish");
        drop(key_b);
        path.key(two_born);
        path.checkpoint("second key drop");
        drop(key_a);
        path.key(one_born);
        path.checkpoint("first key drop");
        path.finish();
    });
}

#[test]
fn w13_no_op_eraser_flags_each_nonzero_slice() {
    let mut path = Path::new(Some(|_| {}), 11);
    let mut input = [0x69; KEY_LEN];
    let key_born = path.at();
    let key = path.handover(&mut input).unwrap();
    let core_born = path.at();
    let stream = Computation::new(&key).unwrap();
    path.checkpoint("start return");
    drop(stream);
    path.core(core_born);
    path.checkpoint("stream drop");
    drop(key);
    path.key(key_born);
    path.checkpoint("key drop");
    let (mut report, expected, checkpoints, uncleared_q) = path.report();
    assert!(uncleared_q);
    assert_eq!(report.nonzero, [0, 4, 7, 10]);
    assert_eq!(
        compare(&expected, &checkpoints, &report),
        Err(Fault::Nonzero(0))
    );
    report.nonzero.clear();
    assert_eq!(compare(&expected, &checkpoints, &report), Ok(()));
}
