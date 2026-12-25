//! Lock-free hand-over of mouse events from the hook thread to the recognition thread.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicUsize, Ordering};
use std::thread::Thread;

/// Number of events the ring holds.
const CAPACITY: usize = 1024;

/// What happened to the right mouse button or the pointer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    /// The button was pressed and a stroke begins.
    Down,
    /// The pointer moved.
    Move,
    /// The button was released and the stroke is complete.
    Up,
    /// The stroke ended but must not trigger anything, because some of its movement is missing.
    Cancel,
}

/// One mouse event in physical screen coordinates, which may be negative.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RawEvent {
    /// What happened.
    pub phase: Phase,
    /// Horizontal position in pixels.
    pub x: i32,
    /// Vertical position in pixels.
    pub y: i32,
}

/// Whether the hook lets an event through to other applications.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// The event continues to its target.
    Pass,
    /// The event stops here.
    Swallow,
}

struct Slot {
    phase: AtomicU8,
    x: AtomicI32,
    y: AtomicI32,
}

impl Slot {
    const fn new() -> Self {
        Self {
            phase: AtomicU8::new(0),
            x: AtomicI32::new(0),
            y: AtomicI32::new(0),
        }
    }

    fn store(&self, event: RawEvent) {
        let phase = match event.phase {
            Phase::Down => 0,
            Phase::Move => 1,
            Phase::Up => 2,
            Phase::Cancel => 3,
        };
        self.phase.store(phase, Ordering::Relaxed);
        self.x.store(event.x, Ordering::Relaxed);
        self.y.store(event.y, Ordering::Relaxed);
    }

    fn load(&self) -> RawEvent {
        let phase = match self.phase.load(Ordering::Relaxed) {
            0 => Phase::Down,
            1 => Phase::Move,
            2 => Phase::Up,
            _ => Phase::Cancel,
        };
        RawEvent {
            phase,
            x: self.x.load(Ordering::Relaxed),
            y: self.y.load(Ordering::Relaxed),
        }
    }
}

/// Bounded ring between exactly one hook thread and one recognition thread.
///
/// A later hook thread may take over once the earlier one has been joined.
///
/// The hook thread calls [`offer`](Self::offer), which neither allocates nor blocks on the other
/// thread. The recognition thread alternates [`drain`](Self::drain) with [`std::thread::park`].
pub struct InputQueue {
    consumer: OnceLock<Thread>,
    slots: [Slot; CAPACITY],
    /// Index of the next event to read. Written only by the recognition thread.
    head: AtomicUsize,
    /// Index of the next slot to fill. Written only by the hook thread.
    tail: AtomicUsize,
    /// A swallowed `Down` is waiting for its `Up`. Used only by the hook thread.
    in_stroke: AtomicBool,
    /// The current stroke lost movement. Used only by the hook thread.
    damaged: AtomicBool,
}

impl Default for InputQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl InputQueue {
    /// Creates an empty queue without a consumer.
    pub const fn new() -> Self {
        Self::starting_at(0)
    }

    /// Creates an empty queue whose indices begin at `index`.
    const fn starting_at(index: usize) -> Self {
        Self {
            consumer: OnceLock::new(),
            slots: [const { Slot::new() }; CAPACITY],
            head: AtomicUsize::new(index),
            tail: AtomicUsize::new(index),
            in_stroke: AtomicBool::new(false),
            damaged: AtomicBool::new(false),
        }
    }

    /// Registers the recognition thread, which is woken after every queued event. Until then all
    /// events pass. Only the first call has an effect.
    pub fn attach(&self, consumer: Thread) {
        let _ = self.consumer.set(consumer);
    }

    /// Decides about an event and queues it if it belongs to a stroke. Only the hook thread may
    /// call this.
    ///
    /// Movement always passes. A click passes completely if the ring is too full for it. A stroke
    /// that lost movement ends as [`Phase::Cancel`], so it can never trigger a wrong action. An
    /// offered [`Phase::Cancel`] marks the current stroke the same way.
    pub fn offer(&self, event: RawEvent) -> Verdict {
        let Some(consumer) = self.consumer.get() else {
            return Verdict::Pass;
        };
        match event.phase {
            Phase::Down => {
                let accepted = self.has_spare_slot();
                self.in_stroke.store(accepted, Ordering::Relaxed);
                if !accepted {
                    return Verdict::Pass;
                }
                self.damaged.store(false, Ordering::Relaxed);
                self.push(consumer, event);
                Verdict::Swallow
            }
            Phase::Move => {
                if self.in_stroke.load(Ordering::Relaxed) {
                    if self.has_spare_slot() {
                        self.push(consumer, event);
                    } else {
                        self.damaged.store(true, Ordering::Relaxed);
                    }
                }
                Verdict::Pass
            }
            Phase::Up => {
                if !self.in_stroke.load(Ordering::Relaxed) {
                    return Verdict::Pass;
                }
                self.in_stroke.store(false, Ordering::Relaxed);
                let phase = if self.damaged.load(Ordering::Relaxed) {
                    Phase::Cancel
                } else {
                    Phase::Up
                };
                // Always fits: `Down` and `Move` leave one slot free.
                self.push(consumer, RawEvent { phase, ..event });
                Verdict::Swallow
            }
            Phase::Cancel => {
                self.damaged.store(true, Ordering::Relaxed);
                Verdict::Pass
            }
        }
    }

    /// Ends an open stroke so that it triggers nothing. Only the hook thread may call this.
    pub fn abort(&self) {
        // The position of a cancelled stroke does not matter.
        let at = |phase| RawEvent { phase, x: 0, y: 0 };
        self.offer(at(Phase::Cancel));
        // Queues nothing without an open stroke, and otherwise always fits.
        self.offer(at(Phase::Up));
    }

    /// Hands all queued events to `handle` in order. Only the recognition thread may call this.
    pub fn drain(&self, mut handle: impl FnMut(RawEvent)) {
        let mut head = self.head.load(Ordering::Relaxed);
        while head != self.tail.load(Ordering::Acquire) {
            let event = self.slots[head % CAPACITY].load();
            head = head.wrapping_add(1);
            self.head.store(head, Ordering::Release);
            handle(event);
        }
    }

    /// Whether an event fits and still leaves one slot free, which is reserved for the `Up`.
    fn has_spare_slot(&self) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        let used = tail.wrapping_sub(self.head.load(Ordering::Acquire));
        used <= CAPACITY - 2
    }

    /// Queues the event and wakes the recognition thread. The caller has checked that it fits.
    fn push(&self, consumer: &Thread, event: RawEvent) {
        let tail = self.tail.load(Ordering::Relaxed);
        self.slots[tail % CAPACITY].store(event);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        consumer.unpark();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    /// Far longer than any healthy wake-up takes, so only a lost one reaches it.
    const WAKE_TIMEOUT: Duration = Duration::from_secs(20);

    fn event(phase: Phase, x: i32, y: i32) -> RawEvent {
        RawEvent { phase, x, y }
    }

    fn attached_queue() -> InputQueue {
        let queue = InputQueue::new();
        queue.attach(thread::current());
        queue
    }

    fn drained(queue: &InputQueue) -> Vec<RawEvent> {
        let mut events = Vec::new();
        queue.drain(|event| events.push(event));
        events
    }

    #[test]
    fn click_is_swallowed_and_delivered_in_order() {
        let queue = attached_queue();
        let down = event(Phase::Down, -1920, 40);
        let up = event(Phase::Up, i32::MIN, i32::MAX);

        assert_eq!(queue.offer(down), Verdict::Swallow);
        assert_eq!(queue.offer(up), Verdict::Swallow);

        assert_eq!(drained(&queue), [down, up]);
        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn everything_passes_without_a_consumer() {
        let queue = InputQueue::new();

        for phase in [Phase::Down, Phase::Move, Phase::Up] {
            assert_eq!(queue.offer(event(phase, 1, 2)), Verdict::Pass);
        }

        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn movement_always_passes_but_is_queued_only_during_a_stroke() {
        let queue = attached_queue();
        let stroke = [
            event(Phase::Down, 0, 0),
            event(Phase::Move, 1, 0),
            event(Phase::Move, 2, 0),
            event(Phase::Up, 3, 0),
        ];

        assert_eq!(queue.offer(event(Phase::Move, -1, 0)), Verdict::Pass);
        assert_eq!(
            stroke.map(|event| queue.offer(event)),
            [
                Verdict::Swallow,
                Verdict::Pass,
                Verdict::Pass,
                Verdict::Swallow
            ]
        );
        assert_eq!(queue.offer(event(Phase::Move, 4, 0)), Verdict::Pass);

        assert_eq!(drained(&queue), stroke);
    }

    #[test]
    fn up_without_down_passes() {
        let queue = attached_queue();

        assert_eq!(queue.offer(event(Phase::Up, 0, 0)), Verdict::Pass);

        assert_eq!(drained(&queue), []);
    }

    /// Queues `Down`, then `count` movements.
    fn offer_open_stroke(queue: &InputQueue, count: i32) {
        assert_eq!(queue.offer(event(Phase::Down, 0, 0)), Verdict::Swallow);
        for x in 1..=count {
            assert_eq!(queue.offer(event(Phase::Move, x, 0)), Verdict::Pass);
        }
    }

    #[test]
    fn click_passes_completely_when_only_one_slot_is_free() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1021);
        assert_eq!(queue.offer(event(Phase::Up, 0, 0)), Verdict::Swallow);

        assert_eq!(queue.offer(event(Phase::Down, 7, 7)), Verdict::Pass);
        assert_eq!(queue.offer(event(Phase::Up, 7, 7)), Verdict::Pass);

        let events = drained(&queue);
        assert_eq!(events.len(), 1023);
        assert_eq!(events.last(), Some(&event(Phase::Up, 0, 0)));
        assert_eq!(queue.offer(event(Phase::Down, 8, 8)), Verdict::Swallow);
    }

    #[test]
    fn click_is_accepted_when_two_slots_are_free() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1020);
        assert_eq!(queue.offer(event(Phase::Up, 0, 0)), Verdict::Swallow);

        assert_eq!(queue.offer(event(Phase::Down, 7, 7)), Verdict::Swallow);
        assert_eq!(queue.offer(event(Phase::Up, 7, 7)), Verdict::Swallow);

        assert_eq!(drained(&queue).len(), 1024);
    }

    #[test]
    fn up_passes_after_a_second_down_was_refused() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1022);

        assert_eq!(queue.offer(event(Phase::Down, 7, 7)), Verdict::Pass);
        assert_eq!(queue.offer(event(Phase::Up, 7, 7)), Verdict::Pass);

        let events = drained(&queue);
        assert_eq!(events.len(), 1023);
        assert_eq!(events.last(), Some(&event(Phase::Move, 1022, 0)));
    }

    #[test]
    fn stroke_that_fills_the_ring_exactly_is_delivered_as_up() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1022);

        assert_eq!(queue.offer(event(Phase::Up, 5, 6)), Verdict::Swallow);

        let events = drained(&queue);
        assert_eq!(events.len(), 1024);
        assert_eq!(events.last(), Some(&event(Phase::Up, 5, 6)));
    }

    #[test]
    fn stroke_with_lost_movement_is_delivered_as_cancel() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1023);

        assert_eq!(queue.offer(event(Phase::Up, 5, 6)), Verdict::Swallow);

        let events = drained(&queue);
        assert_eq!(events.len(), 1024);
        assert_eq!(events[1022], event(Phase::Move, 1022, 0));
        assert_eq!(events[1023], event(Phase::Cancel, 5, 6));
    }

    #[test]
    fn stroke_stays_damaged_when_the_ring_drains_before_the_up() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1023);
        drained(&queue);

        assert_eq!(queue.offer(event(Phase::Move, 9, 9)), Verdict::Pass);
        assert_eq!(queue.offer(event(Phase::Up, 5, 6)), Verdict::Swallow);

        assert_eq!(drained(&queue).last(), Some(&event(Phase::Cancel, 5, 6)));
    }

    #[test]
    fn click_after_a_damaged_stroke_without_up_is_delivered_normally() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1023);
        drained(&queue);
        let click = [event(Phase::Down, 7, 7), event(Phase::Up, 7, 7)];

        assert_eq!(
            click.map(|event| queue.offer(event)),
            [Verdict::Swallow, Verdict::Swallow]
        );

        assert_eq!(drained(&queue), click);
    }

    #[test]
    fn offered_cancel_turns_the_stroke_into_a_cancelled_one() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 0);

        assert_eq!(queue.offer(event(Phase::Cancel, 1, 1)), Verdict::Pass);
        assert_eq!(queue.offer(event(Phase::Up, 2, 2)), Verdict::Swallow);

        assert_eq!(
            drained(&queue),
            [event(Phase::Down, 0, 0), event(Phase::Cancel, 2, 2)]
        );
    }

    #[test]
    fn abort_ends_an_open_stroke_as_cancel() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 0);

        queue.abort();

        assert_eq!(
            drained(&queue),
            [event(Phase::Down, 0, 0), event(Phase::Cancel, 0, 0)]
        );
    }

    #[test]
    fn release_after_an_abort_passes_and_the_next_stroke_is_complete() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 0);
        queue.abort();
        drained(&queue);

        assert_eq!(queue.offer(event(Phase::Up, 1, 1)), Verdict::Pass);
        let next = [event(Phase::Down, 2, 2), event(Phase::Up, 3, 3)];
        assert_eq!(next.map(|event| queue.offer(event)), [Verdict::Swallow; 2]);

        assert_eq!(drained(&queue), next);
    }

    #[test]
    fn abort_without_a_stroke_queues_nothing() {
        let queue = attached_queue();

        queue.abort();

        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn abort_without_a_consumer_queues_nothing() {
        let queue = InputQueue::new();

        queue.abort();

        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn abort_of_a_stroke_that_fills_the_ring_is_delivered_as_cancel() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1022);

        queue.abort();

        let events = drained(&queue);
        assert_eq!(events.len(), 1024);
        assert_eq!(events.last(), Some(&event(Phase::Cancel, 0, 0)));
    }

    #[test]
    fn second_down_without_up_is_queued() {
        let queue = attached_queue();
        let events = [
            event(Phase::Down, 1, 1),
            event(Phase::Down, 2, 2),
            event(Phase::Up, 3, 3),
        ];

        assert_eq!(
            events.map(|event| queue.offer(event)),
            [Verdict::Swallow; 3]
        );

        assert_eq!(drained(&queue), events);
    }

    #[test]
    fn order_and_capacity_survive_the_index_overflow() {
        let queue = InputQueue::starting_at(usize::MAX - 1);
        queue.attach(thread::current());
        offer_open_stroke(&queue, 1023);

        assert_eq!(queue.offer(event(Phase::Up, 5, 6)), Verdict::Swallow);

        let events = drained(&queue);
        assert_eq!(events.len(), 1024);
        assert!(events[1..1023].iter().map(|event| event.x).eq(1..=1022));
        assert_eq!(events[1023], event(Phase::Cancel, 5, 6));
    }

    #[test]
    fn only_the_first_attached_consumer_is_woken() {
        let queue = attached_queue();
        let other = thread::spawn(|| {});
        queue.attach(other.thread().clone());

        queue.offer(event(Phase::Down, 0, 0));

        let start = Instant::now();
        thread::park_timeout(WAKE_TIMEOUT);
        assert!(start.elapsed() < WAKE_TIMEOUT, "the wake-up was lost");
    }

    #[test]
    fn two_threads_keep_order_and_lose_no_wake_up() {
        const STROKES: usize = 25_000;
        const EVENTS_PER_STROKE: usize = 4;
        /// The producer regularly lets the consumer go idle, so that it has to be woken again.
        const STROKES_PER_BURST: usize = 10;

        let queue = Arc::new(InputQueue::new());
        let received = Arc::new(AtomicUsize::new(0));
        let consumer = thread::spawn({
            let queue = Arc::clone(&queue);
            let received = Arc::clone(&received);
            move || {
                let mut events = Vec::with_capacity(STROKES * EVENTS_PER_STROKE);
                while events.len() < STROKES * EVENTS_PER_STROKE {
                    queue.drain(|event| events.push(event));
                    received.store(events.len(), Ordering::Release);
                    thread::park();
                }
                events
            }
        });
        queue.attach(consumer.thread().clone());

        let mut offered = 0;
        for stroke in 0..STROKES {
            for phase in [Phase::Down, Phase::Move, Phase::Move, Phase::Up] {
                queue.offer(event(phase, offered as i32, -(offered as i32)));
                offered += 1;
            }
            if (stroke + 1) % STROKES_PER_BURST == 0 {
                let start = Instant::now();
                while received.load(Ordering::Acquire) < offered {
                    assert!(start.elapsed() < WAKE_TIMEOUT, "a wake-up was lost");
                    thread::yield_now();
                }
            }
        }
        // The consumer parks once more after the last event.
        consumer.thread().unpark();

        let events = consumer.join().expect("the consumer does not panic");
        assert_eq!(events.len(), 100_000);
        for (index, received) in events.into_iter().enumerate() {
            let phase = match index % EVENTS_PER_STROKE {
                0 => Phase::Down,
                1 | 2 => Phase::Move,
                _ => Phase::Up,
            };
            assert_eq!(received, event(phase, index as i32, -(index as i32)));
        }
    }

    #[test]
    fn full_ring_never_loses_the_end_of_a_stroke() {
        const STROKES: i32 = 500;
        /// More than the ring holds, so a consumer that falls behind loses movement.
        const MOVES: i32 = 2_000;

        let queue = Arc::new(InputQueue::new());
        let is_done = Arc::new(AtomicBool::new(false));
        let consumer = thread::spawn({
            let queue = Arc::clone(&queue);
            let is_done = Arc::clone(&is_done);
            move || {
                let mut events = Vec::new();
                loop {
                    let was_done = is_done.load(Ordering::Acquire);
                    queue.drain(|event| events.push(event));
                    if was_done {
                        return events;
                    }
                    thread::park();
                }
            }
        });
        queue.attach(consumer.thread().clone());

        let mut accepted = Vec::new();
        for stroke in 0..STROKES {
            let is_accepted = queue.offer(event(Phase::Down, stroke, 0)) == Verdict::Swallow;
            for step in 1..=MOVES {
                queue.offer(event(Phase::Move, stroke, step));
            }
            let verdict = queue.offer(event(Phase::Up, stroke, MOVES + 1));
            assert_eq!(verdict == Verdict::Swallow, is_accepted);
            if is_accepted {
                accepted.push(stroke);
            }
        }
        is_done.store(true, Ordering::Release);
        consumer.thread().unpark();
        let mut events = consumer
            .join()
            .expect("the consumer does not panic")
            .into_iter();

        for stroke in accepted {
            let down = events.next().expect("an accepted stroke arrives");
            assert_eq!(down, event(Phase::Down, stroke, 0));
            let mut moves = 0;
            let end = loop {
                let next = events.next().expect("every stroke ends");
                assert_eq!(next.x, stroke);
                if next.phase != Phase::Move {
                    break next;
                }
                moves += 1;
            };
            let expected = if moves == MOVES {
                Phase::Up
            } else {
                Phase::Cancel
            };
            assert_eq!(end.phase, expected, "stroke {stroke} with {moves} moves");
        }
        assert_eq!(events.next(), None);
    }
}
