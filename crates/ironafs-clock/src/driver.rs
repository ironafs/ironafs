// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clock seam over the operating system's clocks, for one thread that
//! polls (seams-and-scheduling.md, 5.3, points 2 and 4).

#[cfg(target_os = "linux")]
use std::fmt;
use std::{
    ops::ControlFlow,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, ClockKind, Deadline, Doubt, Stamp, Waited,
    WallTime, Watch,
};

#[cfg(test)]
mod tests;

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
trait Source: Send + Sync {
    /// Nanoseconds of one monotonic clock; wall time is refused.
    fn monotonic(&self, clock: ClockKind) -> Option<u64>;
    /// Wall time.
    fn wall(&self) -> Option<WallTime>;
    /// Sleeps for about this long.
    fn sleep(&self, time: Duration);
}

/// The clocks of the running Linux system.
#[cfg(target_os = "linux")]
struct OsTime;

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
        crate::pause(time);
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

#[derive(Clone, Copy)]
struct State {
    doubt: Doubt,
    episodes: u64,
    /// Reads fail, and no valid sample has come since.
    failing: bool,
    /// A doubt or episode counter overflowed; every later read fails.
    overflowed: bool,
    /// What a read may not fall below. A counted regression lowers it, so
    /// that it is counted once.
    boot: Option<BootInstant>,
    awake: Option<AwakeInstant>,
    last: Option<Sample>,
    /// The last sample lies on the timeline before a regression.
    broken: bool,
}

/// The clock seam with its doubt and episode counts over a private source.
struct Driver<S> {
    source: S,
    state: Mutex<State>,
}

impl<S: Source> Driver<S> {
    /// Starts with no doubt and no earlier sample.
    fn new(source: S) -> Self {
        Self {
            source,
            state: Mutex::new(State {
                doubt: Doubt { boot: 0, awake: 0 },
                episodes: 0,
                failing: false,
                overflowed: false,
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

    fn read_monotonic(
        &self,
        state: &mut State,
        kind: ClockKind,
        floor: fn(&State) -> Option<u64>,
        set_floor: fn(&mut State, u64),
    ) -> Result<u64, ClockError> {
        if state.overflowed {
            return Err(ClockError::new(kind));
        }
        let Some(nanos) = self.source.monotonic(kind) else {
            return Err(state.fail(kind));
        };
        if floor(state).is_some_and(|floor| nanos < floor) {
            if !state.regressed() {
                return Err(ClockError::new(kind));
            }
            set_floor(state, nanos);
        }
        Ok(nanos)
    }

    fn read_boot(&self, state: &mut State) -> Result<BootInstant, ClockError> {
        self.read_monotonic(
            state,
            ClockKind::Boot,
            |state| state.boot.map(BootInstant::as_nanos),
            |state, nanos| state.boot = Some(BootInstant::from_nanos(nanos)),
        )
        .map(BootInstant::from_nanos)
    }

    fn read_awake(&self, state: &mut State) -> Result<AwakeInstant, ClockError> {
        self.read_monotonic(
            state,
            ClockKind::Awake,
            |state| state.awake.map(AwakeInstant::as_nanos),
            |state, nanos| state.awake = Some(AwakeInstant::from_nanos(nanos)),
        )
        .map(AwakeInstant::from_nanos)
    }

    fn read_wall(&self, state: &mut State) -> Result<WallTime, ClockError> {
        if state.overflowed {
            return Err(ClockError::new(ClockKind::Wall));
        }
        self.source
            .wall()
            .ok_or_else(|| state.fail(ClockKind::Wall))
    }

    fn sample_into(&self, state: &mut State) -> Result<Stamp, ClockError> {
        let mut tries = 0;
        let (boot, awake, wall, skew) = loop {
            let first = self.read_boot(state)?;
            // The second boot read may not fall below the first one either.
            state.boot = Some(first);
            let awake = self.read_awake(state)?;
            state.awake = Some(awake);
            let wall = self.read_wall(state)?;
            let boot = self.read_boot(state)?;
            state.boot = Some(boot);
            let skew = (signed(boot.as_nanos()) - signed(first.as_nanos())).max(0);
            tries += 1;
            if skew <= MAX_SKEW {
                break (boot, awake, wall, skew);
            }
            if tries == TRIES {
                // Nothing shows that no suspend fell into it.
                if !state.episode() {
                    return Err(ClockError::new(ClockKind::Boot));
                }
                break (boot, awake, wall, MAX_SKEW);
            }
        };
        state.accept(Sample {
            boot,
            awake,
            wall,
            skew,
        })?;
        Ok(Stamp {
            boot,
            awake,
            wall,
            doubt: state.doubt,
            episodes: state.episodes,
        })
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
        let sample = self.sample().map_err(|_| Waited::ClockFailed)?;
        match deadline.evaluate_wait(&sample, raised) {
            ControlFlow::Break(outcome) => Err(outcome),
            ControlFlow::Continue(left) => Ok(left),
        }
    }
}

impl State {
    fn fail(&mut self, clock: ClockKind) -> ClockError {
        let Some(boot) = self.doubt.boot.checked_add(1) else {
            self.overflowed = true;
            return ClockError::new(clock);
        };
        let Some(awake) = self.doubt.awake.checked_add(1) else {
            self.overflowed = true;
            return ClockError::new(clock);
        };
        let episodes = if self.failing {
            self.episodes
        } else {
            let Some(next) = self.episodes.checked_add(1) else {
                self.overflowed = true;
                return ClockError::new(clock);
            };
            next
        };
        self.doubt.boot = boot;
        self.doubt.awake = awake;
        self.episodes = episodes;
        self.failing = true;
        ClockError::new(clock)
    }

    fn regressed(&mut self) -> bool {
        let (Some(boot), Some(episodes)) =
            (self.doubt.boot.checked_add(1), self.episodes.checked_add(1))
        else {
            self.overflowed = true;
            return false;
        };
        self.doubt.boot = boot;
        self.episodes = episodes;
        self.broken = true;
        true
    }

    fn episode(&mut self) -> bool {
        let Some(episodes) = self.episodes.checked_add(1) else {
            self.overflowed = true;
            return false;
        };
        self.episodes = episodes;
        true
    }

    fn accept(&mut self, now: Sample) -> Result<(), ClockError> {
        if let Some(last) = self.last
            && !self.broken
        {
            let boot = signed(now.boot.as_nanos()) - signed(last.boot.as_nanos());
            let awake = signed(now.awake.as_nanos()) - signed(last.awake.as_nanos());
            let wall = wall_nanos(now.wall) - wall_nanos(last.wall);
            // The three clocks are read one after the other, so they can
            // differ by the time that the two samples took.
            let limit = THRESHOLD + now.skew + last.skew;
            if boot - awake > limit && !self.episode() {
                return Err(ClockError::new(ClockKind::Boot));
            }
            if (wall - boot).abs() > limit && !self.episode() {
                return Err(ClockError::new(ClockKind::Wall));
            }
        }
        self.last = Some(now);
        self.boot = Some(now.boot);
        self.awake = Some(now.awake);
        self.broken = false;
        self.failing = false;
        Ok(())
    }
}

fn signed(nanos: u64) -> i128 {
    i128::from(nanos)
}

fn wall_nanos(wall: WallTime) -> i128 {
    i128::from(wall.seconds()) * 1_000_000_000 + i128::from(wall.subsec_nanos())
}

impl<S: Source> Clock for Driver<S> {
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
        if state.overflowed {
            return Err(ClockError::new(ClockKind::Boot));
        }
        let mut next = *state;
        match self.sample_into(&mut next) {
            Ok(stamp) => {
                *state = next;
                Ok(stamp)
            }
            Err(error) => {
                if next.overflowed {
                    state.overflowed = true;
                } else {
                    *state = next;
                }
                Err(error)
            }
        }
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

/// The production [`Clock`] over the host's monotonic clocks and wall time
/// (ADR 0004, C37, point 8).
///
/// Each instance owns its sample history, failure episode state and doubt
/// counts. A [`Stamp`] or [`Deadline`] is judged only on the instance that
/// produced it.
#[cfg(target_os = "linux")]
pub struct SystemClock {
    inner: Driver<OsTime>,
}

#[cfg(target_os = "linux")]
impl SystemClock {
    /// Starts a polling clock with no doubt and no earlier sample.
    ///
    /// Takes no sample and cannot fail; the composing program must obtain a
    /// valid sample to start (ADR 0004, C37, points 5 and 8).
    #[must_use]
    pub fn polling() -> Self {
        Self {
            inner: Driver::new(OsTime),
        }
    }
}

#[cfg(target_os = "linux")]
impl Clock for SystemClock {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.inner.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.inner.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.inner.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        self.inner.sample()
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.inner.wait(signal, deadline, cancel)
    }
}

#[cfg(target_os = "linux")]
impl fmt::Debug for SystemClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SystemClock").finish_non_exhaustive()
    }
}
