use super::*;

// ---------------------------------------------------------------------------
// Idle waker
// ---------------------------------------------------------------------------

/// Generation-based event used to park idle preview workers.
///
/// Workers snapshot `generation()`, check their run condition, then call
/// `wait_for_change(last)`. A `notify()` that lands between the check and
/// the wait bumps the generation first, so the wait returns immediately
/// instead of sleeping through the event (no lost wakeups). Spurious wakeups
/// are harmless: every waiter re-checks its own run condition in a loop.
///
/// One shared instance parks the playback clock and the render worker while
/// there is nothing to do (preview disabled or transport paused). It is
/// deliberately NOT signaled by `FrameScheduler::publish` — the 8 ms clock
/// cadence must not become an 8 ms render cadence; the render worker keeps
/// its own sequence-FPS deadline while playing.
pub struct PreviewWaker {
    generation: Mutex<u64>,
    cvar: Condvar,
}

impl PreviewWaker {
    pub fn new() -> Self {
        Self {
            generation: Mutex::new(0),
            cvar: Condvar::new(),
        }
    }

    /// Signal a state transition (play / pause / stop / seek / step /
    /// preview-configure). Wakes all parked workers; they re-check their run
    /// conditions and either proceed or park again.
    pub fn notify(&self) {
        // ONE lock acquisition for the whole read-modify-write.
        //
        // The previous form took TWO separate locks: a read that computed
        // `next`, then a write that stored it. Two concurrent notifies could
        // therefore read the SAME generation and write the SAME next value,
        // so the counter advanced by 1 instead of 2. A worker that had
        // snapshotted the intermediate generation and was parked on it
        // would never see the counter move again — a LOST WAKEUP, which is
        // the same failure shape as N38: a worker that parks and never
        // wakes, with no log to say why.
        //
        // A single guard is not reentrant, because it is only ever taken
        // once here: the increment happens under the lock and the guard is
        // dropped before `notify_all` (which must not be called while
        // holding it).
        let mut generation = self.generation.lock();
        *generation = (*generation).wrapping_add(1);
        drop(generation);
        self.cvar.notify_all();
    }

    /// The current generation. Snapshot this BEFORE checking the run
    /// condition, then pass it to `wait_for_change`.
    pub fn generation(&self) -> u64 {
        *self.generation.lock()
    }

    /// Block until `notify()` has been called since `last` was snapshotted.
    /// Returns immediately if the generation already moved (notify landed
    /// between the caller's check and this wait).
    pub fn wait_for_change(&self, last: u64) {
        let mut generation = self.generation.lock();
        while *generation == last {
            self.cvar.wait(&mut generation);
        }
    }

    /// Like [`PreviewWaker::wait_for_change`], but gives up after `timeout`
    /// and returns `false`. A notify that lands first still returns `true`
    /// immediately (the same no-lost-wakeup guarantee).
    ///
    /// The snapshot rebuilder needs a deadline, not just an edge: an
    /// incomplete snapshot is retried only when [`SNAPSHOT_RETRY_INTERVAL`]
    /// elapses, and no notify ever arrives for that deadline — a pure
    /// `wait_for_change` would park straight through it and the retry would
    /// never happen.
    pub fn wait_for_change_timeout(&self, last: u64, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut generation = self.generation.lock();
        while *generation == last {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            // `wait_for` re-acquires the same guard in place; it only
            // reports whether the deadline elapsed, so the loop re-checks
            // the generation itself (spurious/early wakes just recompute
            // the remaining time).
            self.cvar.wait_for(&mut generation, deadline - now);
        }
        true
    }
}

impl Default for PreviewWaker {
    fn default() -> Self {
        Self::new()
    }
}

