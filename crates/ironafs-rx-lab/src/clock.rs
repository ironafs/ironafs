// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clock seam over the operating system's clocks, for one thread that
//! polls (seams-and-scheduling.md, 5.3, points 2 and 4).

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, ClockKind, Deadline, Doubt, Stamp, Waited,
    WallTime, Watch,
};

/// The longest sleep between two looks at the watches.
const SLICE: Duration = Duration::from_millis(1);
/// The threshold of ADR 0004, C37, point 4, for a suspend or a wall jump.
const THRESHOLD: i128 = 1_000_000_000;
/// The longest that a sample may take on the boot clock. A longer one could
/// hold a suspend of that length, so it is taken again.
const MAX_SKEW: i128 = 10_000_000;
/// How often a sample is taken before it counts as an episode.
const TRIES: u32 = 3;

/// Raw reads and the sleep under them. A failed read says nothing more.
pub trait Source: Send + Sync {
    /// Nanoseconds of one monotonic clock; wall time is refused.
    fn monotonic(&self, clock: ClockKind) -> Option<u64>;
    /// Wall time.
    fn wall(&self) -> Option<WallTime>;
    /// Sleeps for about this long.
    fn sleep(&self, time: Duration);
}

/// The clocks of the running Linux system.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct OsTime;

#[cfg(target_os = "linux")]
impl Source for OsTime {
    fn monotonic(&self, clock: ClockKind) -> Option<u64> {
        let clock = match clock {
            ClockKind::Boot => ironafs_os::OsClock::Boot,
            ClockKind::Awake => ironafs_os::OsClock::Awake,
            ClockKind::Wall => return None,
        };
        ironafs_os::read_clock(clock).ok()
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "rule 7: this is the clock seam's own read of wall time"
    )]
    fn wall(&self) -> Option<WallTime> {
        match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(since) => WallTime::UNIX_EPOCH.checked_add(since),
            Err(before) => WallTime::UNIX_EPOCH.checked_sub(before.duration()),
        }
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }
}

#[derive(Clone, Copy)]
struct Sample {
    boot: BootInstant,
    awake: AwakeInstant,
    wall: WallTime,
    /// How long the sample took on the boot clock, up to [`MAX_SKEW`].
    skew: i128,
}

struct State {
    doubt: Doubt,
    episodes: u64,
    /// Reads fail, and no valid sample has come since.
    failing: bool,
    /// What a read may not fall below. A counted regression lowers it, so
    /// that it is counted once.
    boot: Option<BootInstant>,
    awake: Option<AwakeInstant>,
    last: Option<Sample>,
    /// The last sample lies on the timeline before a regression.
    broken: bool,
}

/// The clock seam with its doubt and episode counts.
pub struct SystemClock<S> {
    source: S,
    state: Mutex<State>,
}

impl<S: Source> SystemClock<S> {
    /// Starts with no doubt and no earlier sample.
    #[must_use]
    pub fn new(source: S) -> Self {
        Self {
            source,
            state: Mutex::new(State {
                doubt: Doubt { boot: 0, awake: 0 },
                episodes: 0,
                failing: false,
                boot: None,
                awake: None,
                last: None,
                broken: false,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // No step below leaves the counts half changed, so a panic of another
        // holder does not spoil them.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read_boot(&self, state: &mut State) -> Result<BootInstant, ClockError> {
        let Some(nanos) = self.source.monotonic(ClockKind::Boot) else {
            return Err(state.fail(ClockKind::Boot));
        };
        let now = BootInstant::from_nanos(nanos);
        if state.boot.is_some_and(|floor| now < floor) {
            state.regressed();
            state.boot = Some(now);
        }
        Ok(now)
    }

    fn read_awake(&self, state: &mut State) -> Result<AwakeInstant, ClockError> {
        let Some(nanos) = self.source.monotonic(ClockKind::Awake) else {
            return Err(state.fail(ClockKind::Awake));
        };
        let now = AwakeInstant::from_nanos(nanos);
        if state.awake.is_some_and(|floor| now < floor) {
            state.regressed();
            state.awake = Some(now);
        }
        Ok(now)
    }

    fn read_wall(&self, state: &mut State) -> Result<WallTime, ClockError> {
        self.source
            .wall()
            .ok_or_else(|| state.fail(ClockKind::Wall))
    }

    /// The time left, or the outcome that ends the wait.
    fn look(
        &self,
        signal: &dyn Watch,
        deadline: &Deadline,
        cancel: &dyn Watch,
    ) -> Result<Duration, Waited> {
        if cancel.is_set() {
            return Err(Waited::Cancelled);
        }
        let raised = signal.is_set();
        let mut state = self.state();
        let (left, doubt) = if let Some(at) = deadline.boot_at() {
            let now = self.read_boot(&mut state);
            (now.map(|now| at.remaining(now)), state.doubt.boot)
        } else if let Some(at) = deadline.awake_at() {
            let now = self.read_awake(&mut state);
            (now.map(|now| at.remaining(now)), state.doubt.awake)
        } else {
            return Err(Waited::ClockFailed);
        };
        match left {
            Err(_) => Err(Waited::ClockFailed),
            Ok(_) if doubt > deadline.latched_doubt() => Err(Waited::ClockFailed),
            Ok(left) if left.is_zero() => Err(Waited::DeadlinePassed),
            Ok(_) if raised => Err(Waited::Signalled),
            Ok(left) => Ok(left),
        }
    }
}

impl State {
    fn fail(&mut self, clock: ClockKind) -> ClockError {
        self.doubt.boot = self.doubt.boot.saturating_add(1);
        self.doubt.awake = self.doubt.awake.saturating_add(1);
        if !self.failing {
            self.failing = true;
            self.episode();
        }
        ClockError::new(clock)
    }

    fn regressed(&mut self) {
        self.doubt.boot = self.doubt.boot.saturating_add(1);
        self.broken = true;
        self.episode();
    }

    fn episode(&mut self) {
        self.episodes = self.episodes.saturating_add(1);
    }

    fn accept(&mut self, now: Sample) {
        if let Some(last) = self.last
            && !self.broken
        {
            let boot = signed(now.boot.as_nanos()) - signed(last.boot.as_nanos());
            let awake = signed(now.awake.as_nanos()) - signed(last.awake.as_nanos());
            let wall = wall_nanos(now.wall) - wall_nanos(last.wall);
            // The three clocks are read one after the other, so they can
            // differ by the time that the two samples took.
            let limit = THRESHOLD + now.skew + last.skew;
            if boot - awake > limit {
                self.episode();
            }
            if (wall - boot).abs() > limit {
                self.episode();
            }
        }
        self.last = Some(now);
        self.boot = Some(now.boot);
        self.awake = Some(now.awake);
        self.broken = false;
        self.failing = false;
    }
}

fn signed(nanos: u64) -> i128 {
    i128::from(nanos)
}

fn wall_nanos(wall: WallTime) -> i128 {
    i128::from(wall.seconds()) * 1_000_000_000 + i128::from(wall.subsec_nanos())
}

impl<S: Source> Clock for SystemClock<S> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.read_boot(&mut self.state())
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.read_awake(&mut self.state())
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.read_wall(&mut self.state())
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        let mut state = self.state();
        let mut tries = 0;
        let (boot, awake, wall, skew) = loop {
            let first = self.read_boot(&mut state)?;
            // The second boot read may not fall below the first one either.
            state.boot = Some(first);
            let awake = self.read_awake(&mut state)?;
            state.awake = Some(awake);
            let wall = self.read_wall(&mut state)?;
            let boot = self.read_boot(&mut state)?;
            state.boot = Some(boot);
            let skew = (signed(boot.as_nanos()) - signed(first.as_nanos())).max(0);
            tries += 1;
            if skew <= MAX_SKEW {
                break (boot, awake, wall, skew);
            }
            if tries == TRIES {
                // Nothing shows that no suspend fell into it.
                state.episode();
                break (boot, awake, wall, MAX_SKEW);
            }
        };
        state.accept(Sample {
            boot,
            awake,
            wall,
            skew,
        });
        Ok(Stamp {
            boot,
            awake,
            wall,
            doubt: state.doubt,
            episodes: state.episodes,
        })
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        loop {
            match self.look(signal, deadline, cancel) {
                Err(outcome) => return outcome,
                Ok(left) => self.source.sleep(left.min(SLICE)),
            }
        }
    }
}

impl<S> std::fmt::Debug for SystemClock<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemClock").finish_non_exhaustive()
    }
}
