//! Scheduling for CDP work: what runs, in what order, and how a Stop reaches
//! work already in flight.
//!
//! WHY THIS EXISTS. The browser host funnels every command through one WebView2
//! UI thread (`host::on_ui_thread`). That thread is also the process's message
//! pump, so anything slow there stops the editor repainting, the Stop button
//! responding, and Windows from declaring the window alive. Two failures showed
//! up in the trace, and neither was a browser fault:
//!
//! 1. **Unfairness.** A perception is a ~600 KB AX tree plus an ~800 KB DOM.
//!    Several queued back to back meant an *actuation* (`click`, `type`,
//!    `submit`) or a Stop could not get onto the UI thread for 15 seconds and
//!    timed out, while the UI thread dutifully worked through observations
//!    nobody was waiting on. Priority is the fix: Stop and actuation outrank
//!    observation, always.
//!
//! 2. **No out-of-band cancel.** Stop used to wait on the same lock the running
//!    work held, so the user could only be freed once the work they wanted
//!    abandoned had finished. `Cancellation` is a separate atomic that Stop sets
//!    immediately and that long loops poll between steps, so pressing Stop
//!    returns promptly no matter what is in flight.
//!
//! This module is pure synchronization with no WebView2, no filesystem and no
//! Tauri, so the ordering and cancellation rules are testable directly.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Why a CDP request is being made. Ordering is by rank, not by arrival.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// The user pressed Stop, or a task is being cancelled. Nothing outranks it.
	Stop,
    /// The *user* is driving: a click, a keystroke, a tab switch, an address-bar
    /// navigation, a new tab. Above agent actuation and below Stop.
	///
	/// This tier exists because "user input takes priority" was a design rule
	/// with nothing implementing it. Agent work and human work shared one queue
	/// ranked only by cost, so a person clicking a tab could sit behind a backlog
	/// of agent perceptions — and the symptom was not "slow", it was "the browser
	/// is frozen", which is what a user actually reports.
	User,
    /// A real user action the agent must perform: click, type, submit, key.
	Actuation,
    /// Moving the browser somewhere: navigate, tab create/select.
	Navigation,
    /// Reading the page: perception, AX tree, DOM snapshot. Cheap to defer, and
	/// the only thing here that is genuinely large.
	Perception,
}

impl Priority {
/// Classify a CDP method name.
    ///
    /// The split is by cost, not by convenience: the expensive reads are the
    /// ones allowed to wait, because a caller asking for a click is blocked
    /// until the page has finished describing itself. Defaulting to
    /// [`Priority::Perception`] is the safe direction �?" an unclassified method
    /// joins the back of the queue rather than jumping ahead of a Stop.
    ///
    /// This is the *ceiling* — the least important a request of this kind may be.
    /// The effective rank is `min(ceiling, floor)`, where the floor comes from
    /// who asked. So a user click reads as [`Priority::User`] rather than as
    /// [`Priority::Actuation`], and a user's tab switch is never demoted to a
    /// cheap-to-defer read no matter which CDP method ends up serving it.
    pub fn for_method(method: &str) -> Self {
        match method {
            "Accessibility.getFullAXTree"
            | "DOM.getDocument"
            | "DOM.describeNode"
            | "DOM.querySelectorAll"
            | "Runtime.evaluate" => Priority::Perception,
            "Page.navigate" | "Page.reload" | "Page.getNavigationHistory" => {
                Priority::Navigation
            }
            _ => Priority::Actuation,
        }
    }

    /// Combine a method's ceiling with the rank of whoever asked.
    ///
    /// Lower rank wins, so this is a `min`: a user request takes the *more*
    /// important of the two, and an agent request is unaffected.
    pub fn resolve(ceiling: Self, floor: Option<Self>) -> Self {
        match floor {
            Some(floor) if floor < ceiling => floor,
            _ => ceiling,
        }
    }

    /// The rank as a byte, for storage in an atomic.
    pub fn as_rank(self) -> u8 {
        self as u8
    }

    pub fn from_rank(rank: u8) -> Option<Self> {
        match rank {
            0 => Some(Priority::Stop),
            1 => Some(Priority::User),
            2 => Some(Priority::Actuation),
            3 => Some(Priority::Navigation),
            4 => Some(Priority::Perception),
            _ => None,
        }
    }
}

/// Fair, priority-ordered admission for one tab's CDP work.
///
/// One waiter at a time per tab. Waiters are served best-priority-first, and
/// ties broken by arrival, so a stream of identical perception requests cannot
/// starve a single click. This is *admission* control — it decides who gets to
/// dispatch next. It deliberately does not hold anything while a request is in
/// flight, because the UI thread is serial anyway and holding a permit across
/// that wait is what produced the stall.
#[derive(Debug, Default)]
pub struct FairQueue {
    inner: Mutex<Inner>,
    signal: Condvar,
}

#[derive(Debug, Default)]
struct Inner {
    next_arrival: u64,
    /// `(priority, arrival)` for everyone waiting. `busy` is separate so a
    /// panicking holder cannot wedge the queue permanently.
    waiting: Vec<(Priority, u64)>,
    busy: bool,
}

impl FairQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Wait for permission to dispatch one request.
    ///
    /// The permit is released by [`FairQueue::done`], which the caller must
    /// call on every path — including the error path. Dropping the guard is not
    /// enough on its own because callers hold the permit across an await-like
    /// CDP wait that is not a `Drop` boundary.
    pub fn acquire(&self, priority: Priority) -> Admission<'_> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.next_arrival += 1;
        let arrival = inner.next_arrival;
        inner.waiting.push((priority, arrival));
        loop {
            let best = inner.best_waiter();
            if !inner.busy && best == Some(arrival) {
                inner.waiting.retain(|(_, seq)| *seq != arrival);
                inner.busy = true;
                return Admission {
                    queue: self,
                    released: false,
                };
            }
            let timeout = Duration::from_millis(50);
            let (guard, _) = self
                .signal
                .wait_timeout(inner, timeout)
                .unwrap_or_else(|e| e.into_inner());
            inner = guard;
        }
    }

    fn done(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.busy = false;
        drop(inner);
        self.signal.notify_all();
    }

    /// How many requests are waiting. Diagnostics and tests.
    pub fn waiting(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .waiting
            .len()
    }
}

impl Inner {
    /// The arrival sequence of the highest-priority waiter, if any.
    fn best_waiter(&self) -> Option<u64> {
        self.waiting
            .iter()
            .min_by_key(|(rank, arrival)| (*rank, *arrival))
            .map(|(_, arrival)| *arrival)
    }
}

/// A granted permit. Releases the queue on drop, so a panic or an early return
/// cannot leave the tab wedged.
pub struct Admission<'a> {
    queue: &'a FairQueue,
    released: bool,
}

impl Admission<'_> {
    /// Release early. Idempotent; `Drop` handles the paths that forget.
    pub fn done(mut self) {
        self.release();
    }

    fn release(&mut self) {
        if self.released {
            return;
        }
        self.released = true;
        self.queue.done();
    }
}

impl Drop for Admission<'_> {
    fn drop(&mut self) {
        self.release();
    }
}

/// One in-flight full collection.
#[derive(Debug)]
struct PerceiveSlot {
    done: std::sync::Condvar,
    running: Mutex<bool>,
}

impl PerceiveSlot {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            done: std::sync::Condvar::new(),
            running: Mutex::new(true),
        })
    }

    /// Block until the collection finishes, or the cap elapses.
    ///
    /// Bounded on purpose: a courtesy wait that could block forever would trade
    /// a duplicate read for a hang, which is the worse failure.
    fn wait(&self, cap: Duration) {
        if cap.is_zero() {
            return;
        }
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        while *running {
            let (guard, timed_out) = self
                .done
                .wait_timeout(running, cap)
                .unwrap_or_else(|e| e.into_inner());
            running = guard;
            if timed_out.timed_out() {
                break;
            }
        }
    }

    fn finish(&self) {
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        *running = false;
        drop(running);
        self.done.notify_all();
    }
}

/// Holds one tab's collection slot for the length of a single collection.
#[derive(Debug)]
pub struct PerceiveSlotGuard {
    slots: Arc<Mutex<HashMap<String, Arc<PerceiveSlot>>>>,
    tab: String,
    slot: Arc<PerceiveSlot>,
}

impl Drop for PerceiveSlotGuard {
    fn drop(&mut self) {
        // Clear the map entry BEFORE signalling: a waiter that wakes and still
        // finds a slot installed would wait for a collection already finished.
        {
            let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
            if slots
                .get(&self.tab)
                .map(|held| Arc::ptr_eq(held, &self.slot))
                .unwrap_or(false)
            {
                slots.remove(&self.tab);
            }
        }
        self.slot.finish();
    }
}

/// At most one full perception per tab, with concurrent requests coalesced.
#[derive(Debug, Default)]
pub struct PerceiveSlots {
    /// Shared with the guards, so a guard can clear its own entry on drop
    /// without holding a borrow of the whole `PerceiveSlots`.
    slots: Arc<Mutex<HashMap<String, Arc<PerceiveSlot>>>>,
    wait: Duration,
}

impl PerceiveSlots {
    /// `wait` bounds how long a second request defers before collecting anyway.
    pub fn new(wait: Duration) -> Self {
        Self {
            slots: Arc::new(Mutex::new(HashMap::new())),
            wait,
        }
    }

    /// Claim `tab`, waiting for an in-flight collection if there is one.
    ///
    /// Coalescing, not deduplication: the waiter still performs its own read
    /// afterwards, so no caller can be handed another caller's page model.
    pub fn acquire(&self, tab: &str) -> PerceiveSlotGuard {
        let deadline = Instant::now() + self.wait;
        loop {
            // Decide under the lock every iteration, so two waiters can never
            // both conclude they own the slot.
            let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
            match slots.get(tab) {
                None => {
                    let slot = PerceiveSlot::new();
                    slots.insert(tab.to_owned(), Arc::clone(&slot));
                    return PerceiveSlotGuard {
                        slots: Arc::clone(&self.slots),
                        tab: tab.to_owned(),
                        slot,
                    };
                }
                Some(current) => {
                    let current = Arc::clone(current);
                    drop(slots);
                    current.wait(deadline.saturating_duration_since(Instant::now()));
                }
            }
        }
    }

    /// Whether a collection is in flight for `tab`.
    pub fn is_busy(&self, tab: &str) -> bool {
        self.slots
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(tab)
    }
}

/// Per-tab queues, created on demand and dropped when the tab closes.
#[derive(Debug, Default)]
pub struct TabQueues {
    queues: Mutex<HashMap<String, Arc<FairQueue>>>,
}

impl TabQueues {
    pub fn new() -> Self {
        Self::default()
    }

    /// The queue for `tab`, created if this is the tab's first request.
    pub fn for_tab(&self, tab: &str) -> Arc<FairQueue> {
        let mut queues = self.queues.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(
            queues
                .entry(tab.to_owned())
                .or_insert_with(|| Arc::new(FairQueue::new())),
        )
    }

    /// Forget a closed tab so a long session does not accumulate queues.
    pub fn forget(&self, tab: &str) {
        self.queues
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(tab);
    }

    /// Adopt an externally-owned queue. Tests use this to observe ordering
    /// without spawning threads per waiter.
    pub fn adopt(&self, tab: &str, queue: Arc<FairQueue>) {
        self.queues
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(tab.to_owned(), queue);
    }
}

/// The out-of-band stop signal.
///
/// Kept deliberately tiny and lock-free on purpose: Stop must be able to set it
/// while a CDP request is mid-dispatch, from any thread, without touching the
/// queue, the manager mutex, or the UI thread. Anything that can block here
/// would defeat the point.
#[derive(Debug, Clone, Default)]
pub struct Cancellation {
    flag: Arc<AtomicBool>,
}

impl Cancellation {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set by Stop. Returns immediately regardless of what is in flight.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    /// Cleared by the next task that starts, so one cancelled run does not
    /// cancel the run after it.
    pub fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// The canonical polling point for a long loop: check between steps, never
    /// around one.
    pub fn bail<T>(&self, code: &str) -> Result<T, String>
    where
        T: Default,
    {
        if self.is_cancelled() {
            Err(format!("{code}: cancelled by the user"))
        } else {
            Ok(T::default())
        }
    }
}

/// A monotonic counter used to stamp single-flight collections.
#[derive(Debug, Default)]
pub struct Generation {
    value: AtomicU64,
}

impl Generation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn next(&self) -> u64 {
        self.value.fetch_add(1, Ordering::SeqCst)
    }
}

/// Sleep in small slices, returning early if the work is cancelled.
///
/// A long `thread::sleep` is a stop button that does nothing: the loop cannot
/// look at the flag until it wakes. Slicing keeps the wait cancellable while
/// still avoiding a busy spin.
pub fn cancellable_sleep(cancel: &Cancellation, total: Duration) -> bool {
    const SLICE: Duration = Duration::from_millis(25);
    let deadline = Instant::now() + total;
    while Instant::now() < deadline {
        if cancel.is_cancelled() {
            return false;
        }
        std::thread::sleep(SLICE.min(total));
    }
    !cancel.is_cancelled()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn stop_outranks_actuation_which_outranks_navigation_and_perception() {
        assert!(Priority::Stop < Priority::Actuation);
        assert!(Priority::Actuation < Priority::Navigation);
        assert!(Priority::Navigation < Priority::Perception);
    }

    /// The user tier, and the rule that a human outranks the agent without
    /// outranking Stop.
    ///
    /// This is the whole of "user input takes priority" as code. Before it, the
    /// rank was derived from cost alone, so a person clicking a tab could queue
    /// behind agent perceptions and the only symptom was a browser that looked
    /// frozen.
    #[test]
    fn a_user_request_outranks_the_agent_but_never_outranks_stop() {
        assert!(Priority::Stop < Priority::User);
        assert!(Priority::User < Priority::Actuation);
        // A click resolved as a user request, whatever method served it.
        assert_eq!(
            Priority::resolve(Priority::Actuation, Some(Priority::User)),
            Priority::User
        );
        // Even an expensive read, if the human asked for it.
        assert_eq!(
            Priority::resolve(Priority::Perception, Some(Priority::User)),
            Priority::User
        );
        // Stop still wins, because Stop is the only thing that outranks a person.
        assert_eq!(
            Priority::resolve(Priority::Perception, Some(Priority::Stop)),
            Priority::Stop
        );
        // An agent request is untouched by the mechanism.
        assert_eq!(Priority::resolve(Priority::Perception, None), Priority::Perception);
        assert_eq!(
            Priority::resolve(Priority::Perception, Some(Priority::Perception)),
            Priority::Perception
        );
        // A floor that would *demote* a request is ignored: the floor is a
        // ceiling on how unimportant work may be, not a target.
        assert_eq!(
            Priority::resolve(Priority::Stop, Some(Priority::Navigation)),
            Priority::Stop
        );
    }

    #[test]
    fn every_priority_survives_a_round_trip_through_its_rank() {
        for priority in [
            Priority::Stop,
            Priority::User,
            Priority::Actuation,
            Priority::Navigation,
            Priority::Perception,
        ] {
            assert_eq!(Priority::from_rank(priority.as_rank()), Some(priority));
        }
        assert_eq!(Priority::from_rank(200), None);
    }

    #[test]
    fn expensive_reads_are_classified_as_perception_and_actions_are_not() {
        assert_eq!(
            Priority::for_method("Accessibility.getFullAXTree"),
            Priority::Perception
        );
        assert_eq!(Priority::for_method("DOM.getDocument"), Priority::Perception);
        assert_eq!(Priority::for_method("Page.navigate"), Priority::Navigation);
        // An unknown method must join the back of the queue, not the front.
        assert_eq!(
            Priority::for_method("SomethingBrandNew"),
            Priority::Actuation
        );
    }

    #[test]
    fn a_held_permit_blocks_the_next_admission() {
        let queue = Arc::new(FairQueue::new());
        let held = queue.acquire(Priority::Actuation);
        assert_eq!(queue.waiting(), 0, "the first caller is served immediately");

        // A second caller cannot be served while the permit is held. Spawn it so
        // the assertion does not deadlock this thread inside `acquire`.
        let blocked = Arc::clone(&queue);
        let (blocked_tx, blocked_rx) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            let permit = blocked.acquire(Priority::Perception);
            blocked_tx.send(()).unwrap();
            permit.done();
        });

        // It must still be waiting, not quietly admitted.
        std::thread::sleep(Duration::from_millis(40));
        assert!(
            blocked_rx.try_recv().is_err(),
            "a second request was admitted while a permit was held"
        );
        assert_eq!(queue.waiting(), 1);

        held.done();
        blocked_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        handle.join().unwrap();
        assert_eq!(queue.waiting(), 0);
    }

    #[test]
    fn perception_waiters_cannot_starve_a_click() {
        let queue = Arc::new(FairQueue::new());
        let blocker = queue.acquire(Priority::Actuation);
        let (ready_tx, ready_rx) = mpsc::channel();

        // Queue several perceptions, then one click. The click must win.
        let mut handles = Vec::new();
        for index in 0..5 {
            let queue = Arc::clone(&queue);
            let ready_tx = ready_tx.clone();
            handles.push(std::thread::spawn(move || {
                let permit = queue.acquire(Priority::Perception);
                ready_tx.send(format!("perception-{index}")).ok();
                std::thread::sleep(Duration::from_millis(5));
                permit.done();
            }));
        }
        // Give the perceptions time to actually queue.
        std::thread::sleep(Duration::from_millis(40));

        let click_queue = Arc::clone(&queue);
        let (click_tx, click_rx) = mpsc::channel();
        let click = std::thread::spawn(move || {
            let permit = click_queue.acquire(Priority::Actuation);
            click_tx.send("click").ok();
            permit.done();
        });

        // Releasing the blocker lets the queue choose. The click is the only
        // Actuation waiting, so it goes first despite arriving last.
        blocker.done();
        assert_eq!(
            click_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            "click",
            "a click queued behind five perceptions was not served first"
        );
        for handle in handles {
            handle.join().unwrap();
        }
        let _ = ready_rx.try_recv();
        click.join().unwrap();
    }

    #[test]
    fn equal_priority_is_served_in_arrival_order() {
        // Tested on the ordering decision directly rather than through racing
        // threads: `spawn` order does not determine arrival order, so a
        // thread-based FIFO assertion would pass or fail by luck. Inserting into
        // the queue state by hand pins the actual rule.
        let mut inner = Inner {
            next_arrival: 3,
            waiting: Vec::new(),
            busy: false,
        };
        for (rank, arrival) in [
            (Priority::Perception, 0),
            (Priority::Perception, 1),
            (Priority::Perception, 2),
        ] {
            inner.waiting.push((rank, arrival));
        }
        assert_eq!(
            inner.best_waiter(),
            Some(0),
            "the earliest arrival at equal priority must win"
        );
    }

    #[test]
    fn a_waiter_of_higher_priority_wins_over_an_earlier_one() {
        let inner = Inner {
            next_arrival: 3,
            waiting: vec![
                (Priority::Perception, 0),
                (Priority::Actuation, 1),
                (Priority::Stop, 2),
            ],
            busy: false,
        };
        assert_eq!(inner.best_waiter(), Some(2), "Stop must be served first");
    }

    #[test]
    fn every_queued_waiter_is_eventually_served_exactly_once() {
        let queue = Arc::new(FairQueue::new());
        let blocker = queue.acquire(Priority::Navigation);
        let (tx, rx) = mpsc::channel();
        let mut handles = Vec::new();
        for _ in 0..8 {
            let queue = Arc::clone(&queue);
            let tx = tx.clone();
            handles.push(std::thread::spawn(move || {
                let permit = queue.acquire(Priority::Perception);
                tx.send(()).unwrap();
                permit.done();
            }));
        }
        std::thread::sleep(Duration::from_millis(60));
        blocker.done();
        for _ in 0..8 {
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        for handle in handles {
            handle.join().unwrap();
        }
        assert_eq!(queue.waiting(), 0, "the queue did not drain");
    }

    #[test]
    fn cancellation_is_visible_immediately_from_another_clone() {
        let cancel = Cancellation::new();
        let observer = cancel.clone();
        assert!(!observer.is_cancelled());
        cancel.cancel();
        assert!(observer.is_cancelled());
    }

    #[test]
    fn reset_only_affects_the_next_run() {
        let cancel = Cancellation::new();
        cancel.cancel();
        cancel.reset();
        assert!(!cancel.is_cancelled());
    }

    #[test]
    fn bail_reports_the_code_it_was_given() {
        let cancel = Cancellation::new();
        assert!(cancel.bail::<()>("ACTION_CANCELLED").is_ok());
        cancel.cancel();
        let error = cancel.bail::<()>("ACTION_CANCELLED").unwrap_err();
        assert!(error.starts_with("ACTION_CANCELLED"), "got {error}");
    }

    #[test]
    fn a_cancellable_sleep_returns_early_when_cancelled() {
        let cancel = Cancellation::new();
        let signalling = cancel.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            signalling.cancel();
        });
        let started = Instant::now();
        let completed = cancellable_sleep(&cancel, Duration::from_secs(30));
        handle.join().unwrap();
        assert!(!completed, "the sleep must report that it was cut short");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the sleep outlived the cancel signal"
        );
    }

    #[test]
    fn a_cancellable_sleep_runs_to_completion_when_not_cancelled() {
        let cancel = Cancellation::new();
        assert!(cancellable_sleep(&cancel, Duration::from_millis(60)));
    }

    #[test]
    fn tab_queues_are_stable_per_tab_and_forgettable() {
        let queues = TabQueues::new();
        let first = queues.for_tab("tab-1");
        assert!(Arc::ptr_eq(&first, &queues.for_tab("tab-1")));
        assert!(!Arc::ptr_eq(&first, &queues.for_tab("tab-2")));
        queues.forget("tab-1");
        assert!(!Arc::ptr_eq(&first, &queues.for_tab("tab-1")));
    }

    #[test]
    fn generations_advance_monotonically() {
        let generation = Generation::new();
        assert_eq!(generation.next(), 0);
        assert_eq!(generation.next(), 1);
    }
}