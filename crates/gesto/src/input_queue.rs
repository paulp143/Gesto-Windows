//! Lock-free hand-over of mouse events from the hook thread to the recognition thread.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicUsize, Ordering};
use std::thread::Thread;

use gesto_core::{Trigger, TriggerButton, TriggerModifiers};

use crate::modifiers::HeldModifiers;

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
    /// The button of the press. The other phases carry the button of their stroke.
    pub button: TriggerButton,
    /// The modifier keys held with the press. The other phases carry none.
    pub modifiers: TriggerModifiers,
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

/// A mouse event as the hook reports it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MouseEvent {
    /// A button went down.
    Press(TriggerButton),
    /// The pointer moved.
    Move,
    /// A button came up.
    Release(TriggerButton),
}

/// The bit of `button` in the masks of the queue.
fn bit(button: TriggerButton) -> u8 {
    1 << match button {
        TriggerButton::Left => 0,
        TriggerButton::Right => 1,
        TriggerButton::Middle => 2,
        TriggerButton::X1 => 3,
        TriggerButton::X2 => 4,
    }
}

/// The button that a bit of the masks stands for. Any other value is the right button.
fn button_of(bit: u8) -> TriggerButton {
    match bit {
        1 => TriggerButton::Left,
        4 => TriggerButton::Middle,
        8 => TriggerButton::X1,
        16 => TriggerButton::X2,
        _ => TriggerButton::Right,
    }
}

/// Whether exactly the modifier keys of the trigger are held. A trigger without modifier keys
/// accepts every press without reading the keys, and a further key, even the Windows key, lets the
/// press pass.
fn modifiers_are_held(trigger: TriggerModifiers, held: impl FnOnce() -> HeldModifiers) -> bool {
    if trigger.is_empty() {
        return true;
    }
    let held = held();
    !held.windows
        && held.control == trigger.control
        && held.shift == trigger.shift
        && held.alt == trigger.alt
}

/// The bits of the modifier keys in the masks of the queue.
fn modifier_bits(modifiers: TriggerModifiers) -> u8 {
    u8::from(modifiers.control) | u8::from(modifiers.shift) << 1 | u8::from(modifiers.alt) << 2
}

fn modifiers_of(bits: u8) -> TriggerModifiers {
    TriggerModifiers {
        control: bits & 1 != 0,
        shift: bits & 2 != 0,
        alt: bits & 4 != 0,
    }
}

struct Slot {
    phase: AtomicU8,
    button: AtomicU8,
    modifiers: AtomicU8,
    x: AtomicI32,
    y: AtomicI32,
}

impl Slot {
    const fn new() -> Self {
        Self {
            phase: AtomicU8::new(0),
            button: AtomicU8::new(0),
            modifiers: AtomicU8::new(0),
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
        self.button.store(bit(event.button), Ordering::Relaxed);
        self.modifiers
            .store(modifier_bits(event.modifiers), Ordering::Relaxed);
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
            button: button_of(self.button.load(Ordering::Relaxed)),
            modifiers: modifiers_of(self.modifiers.load(Ordering::Relaxed)),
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
    /// The buttons whose press was swallowed, as bits. Their releases are swallowed too. Used only
    /// by the hook thread.
    swallowed: AtomicU8,
    /// The button that began the open stroke, as its bit, or 0 without a stroke. Used only by the
    /// hook thread.
    owner: AtomicU8,
    /// The current stroke lost movement. Used only by the hook thread.
    damaged: AtomicBool,
    /// The bit of the button that starts strokes. Set from the settings, read by the hook thread.
    trigger: AtomicU8,
    /// The modifier keys of the trigger, as bits.
    trigger_modifiers: AtomicU8,
    /// Presses pass while this is set, because the app in front has gestures switched off. Set by
    /// the foreground watch.
    blocked: AtomicBool,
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
            swallowed: AtomicU8::new(0),
            owner: AtomicU8::new(0),
            damaged: AtomicBool::new(false),
            // The bit of the right button, the trigger until the settings say otherwise.
            trigger: AtomicU8::new(1 << 1),
            trigger_modifiers: AtomicU8::new(0),
            blocked: AtomicBool::new(false),
        }
    }

    /// Makes the button of `trigger` the one that starts strokes. Presses of other buttons always
    /// pass. A stroke that is open keeps its button until its release.
    pub fn set_trigger(&self, trigger: Trigger) {
        self.trigger.store(bit(trigger.button()), Ordering::Relaxed);
        self.trigger_modifiers
            .store(modifier_bits(trigger.modifiers()), Ordering::Relaxed);
    }

    /// Whether presses pass because the app in front is excluded.
    pub fn is_blocked(&self) -> bool {
        self.blocked.load(Ordering::Relaxed)
    }

    /// Lets every press pass while `blocked` is set. A stroke that is open still ends with its
    /// release, so a pair of press and release stays together. Only the hook thread may call this.
    pub fn set_blocked(&self, blocked: bool) {
        self.blocked.store(blocked, Ordering::Relaxed);
    }

    /// Registers the recognition thread, which is woken after every queued event. Until then all
    /// events pass. Only the first call has an effect.
    pub fn attach(&self, consumer: Thread) {
        let _ = self.consumer.set(consumer);
    }

    /// Decides about a mouse event and queues it if it belongs to a stroke. Only the hook thread
    /// may call this.
    ///
    /// Movement always passes. A press is swallowed and begins a stroke if the ring has room for it
    /// and for the release. Each press sets or clears the bit of its button, also when it passes,
    /// so that a lost release cannot leave a stale bit behind. A release is swallowed when its
    /// press was, and it ends the stroke only if its button began it. A stroke that lost movement
    /// ends as [`Phase::Cancel`], so it can never trigger a wrong action.
    ///
    /// `held` tells which modifier keys are down. It is called only for a press of the trigger
    /// button, and only if the trigger has modifier keys.
    pub fn offer(
        &self,
        event: MouseEvent,
        x: i32,
        y: i32,
        held: impl FnOnce() -> HeldModifiers,
    ) -> Verdict {
        let Some(consumer) = self.consumer.get() else {
            return Verdict::Pass;
        };
        match event {
            MouseEvent::Press(button) => self.press(consumer, button, x, y, held),
            MouseEvent::Move => {
                if self.owner.load(Ordering::Relaxed) != 0 {
                    if self.has_spare_slot() {
                        self.push(
                            consumer,
                            RawEvent {
                                phase: Phase::Move,
                                button: button_of(self.owner.load(Ordering::Relaxed)),
                                modifiers: TriggerModifiers::default(),
                                x,
                                y,
                            },
                        );
                    } else {
                        self.damage();
                    }
                }
                Verdict::Pass
            }
            MouseEvent::Release(button) => self.release(consumer, button, x, y),
        }
    }

    /// Marks the open stroke as one that lost movement, so that it ends as [`Phase::Cancel`].
    pub fn damage(&self) {
        self.damaged.store(true, Ordering::Relaxed);
    }

    fn press(
        &self,
        consumer: &Thread,
        button: TriggerButton,
        x: i32,
        y: i32,
        held: impl FnOnce() -> HeldModifiers,
    ) -> Verdict {
        let bit = bit(button);
        let modifiers = modifiers_of(self.trigger_modifiers.load(Ordering::Relaxed));
        let fits = bit == self.trigger.load(Ordering::Relaxed)
            && self.has_spare_slot()
            && !self.blocked.load(Ordering::Relaxed)
            && modifiers_are_held(modifiers, held);
        if !fits {
            // The press passes. A stroke that this button still owns lost its release, so it ends as
            // cancelled, which also removes its trail. With a full ring there is no room for that,
            // and the stroke is dropped, as it was before.
            self.swallowed.fetch_and(!bit, Ordering::Relaxed);
            if self.owner.load(Ordering::Relaxed) == bit {
                self.owner.store(0, Ordering::Relaxed);
                if self.has_spare_slot() {
                    self.push(
                        consumer,
                        RawEvent {
                            phase: Phase::Cancel,
                            button,
                            modifiers: TriggerModifiers::default(),
                            x,
                            y,
                        },
                    );
                }
            }
            return Verdict::Pass;
        }
        self.swallowed.fetch_or(bit, Ordering::Relaxed);
        self.owner.store(bit, Ordering::Relaxed);
        self.damaged.store(false, Ordering::Relaxed);
        self.push(
            consumer,
            RawEvent {
                phase: Phase::Down,
                button,
                modifiers,
                x,
                y,
            },
        );
        Verdict::Swallow
    }

    fn release(&self, consumer: &Thread, button: TriggerButton, x: i32, y: i32) -> Verdict {
        let bit = bit(button);
        let was_swallowed = self.swallowed.load(Ordering::Relaxed) & bit != 0;
        self.swallowed.fetch_and(!bit, Ordering::Relaxed);
        if self.owner.load(Ordering::Relaxed) == bit {
            self.owner.store(0, Ordering::Relaxed);
            let phase = if self.damaged.load(Ordering::Relaxed) {
                Phase::Cancel
            } else {
                Phase::Up
            };
            // Always fits: `Down` and `Move` leave one slot free.
            self.push(
                consumer,
                RawEvent {
                    phase,
                    button,
                    modifiers: TriggerModifiers::default(),
                    x,
                    y,
                },
            );
            return Verdict::Swallow;
        }
        if was_swallowed {
            Verdict::Swallow
        } else {
            Verdict::Pass
        }
    }

    /// Ends an open stroke so that it triggers nothing, and forgets every swallowed press. Only
    /// the hook thread may call this.
    pub fn abort(&self) {
        self.swallowed.store(0, Ordering::Relaxed);
        let owner = self.owner.swap(0, Ordering::Relaxed);
        if let Some(consumer) = self.consumer.get()
            && owner != 0
        {
            // The slot that was kept for the release is free, because the stroke has not ended.
            // The position of a cancelled stroke does not matter.
            self.push(
                consumer,
                RawEvent {
                    phase: Phase::Cancel,
                    button: button_of(owner),
                    modifiers: TriggerModifiers::default(),
                    x: 0,
                    y: 0,
                },
            );
        }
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
        self.used() <= CAPACITY - 2
    }

    fn used(&self) -> usize {
        let tail = self.tail.load(Ordering::Relaxed);
        tail.wrapping_sub(self.head.load(Ordering::Acquire))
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

    /// No modifier key is held.
    fn no_keys() -> HeldModifiers {
        HeldModifiers::default()
    }

    fn event_of(phase: Phase, button: TriggerButton, x: i32, y: i32) -> RawEvent {
        RawEvent {
            phase,
            button,
            modifiers: TriggerModifiers::default(),
            x,
            y,
        }
    }

    fn event(phase: Phase, x: i32, y: i32) -> RawEvent {
        RawEvent {
            phase,
            button: TriggerButton::Right,
            modifiers: TriggerModifiers::default(),
            x,
            y,
        }
    }

    /// Offers the event that a [`RawEvent`] phase stands for, with the right button.
    fn offer(queue: &InputQueue, phase: Phase, x: i32, y: i32) -> Verdict {
        match phase {
            Phase::Down => queue.offer(MouseEvent::Press(TriggerButton::Right), x, y, no_keys),
            Phase::Move => queue.offer(MouseEvent::Move, x, y, no_keys),
            Phase::Up => queue.offer(MouseEvent::Release(TriggerButton::Right), x, y, no_keys),
            Phase::Cancel => {
                queue.damage();
                Verdict::Pass
            }
        }
    }

    fn offer_event(queue: &InputQueue, event: RawEvent) -> Verdict {
        offer(queue, event.phase, event.x, event.y)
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

        assert_eq!(offer_event(&queue, down), Verdict::Swallow);
        assert_eq!(offer_event(&queue, up), Verdict::Swallow);

        assert_eq!(drained(&queue), [down, up]);
        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn everything_passes_without_a_consumer() {
        let queue = InputQueue::new();

        for phase in [Phase::Down, Phase::Move, Phase::Up] {
            assert_eq!(offer(&queue, phase, 1, 2), Verdict::Pass);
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

        assert_eq!(offer(&queue, Phase::Move, -1, 0), Verdict::Pass);
        assert_eq!(
            stroke.map(|event| offer_event(&queue, event)),
            [
                Verdict::Swallow,
                Verdict::Pass,
                Verdict::Pass,
                Verdict::Swallow
            ]
        );
        assert_eq!(offer(&queue, Phase::Move, 4, 0), Verdict::Pass);

        assert_eq!(drained(&queue), stroke);
    }

    #[test]
    fn up_without_down_passes() {
        let queue = attached_queue();

        assert_eq!(offer(&queue, Phase::Up, 0, 0), Verdict::Pass);

        assert_eq!(drained(&queue), []);
    }

    /// Queues `Down`, then `count` movements.
    fn offer_open_stroke(queue: &InputQueue, count: i32) {
        assert_eq!(offer(queue, Phase::Down, 0, 0), Verdict::Swallow);
        for x in 1..=count {
            assert_eq!(offer(queue, Phase::Move, x, 0), Verdict::Pass);
        }
    }

    #[test]
    fn click_passes_completely_when_only_one_slot_is_free() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1021);
        assert_eq!(offer(&queue, Phase::Up, 0, 0), Verdict::Swallow);

        assert_eq!(offer(&queue, Phase::Down, 7, 7), Verdict::Pass);
        assert_eq!(offer(&queue, Phase::Up, 7, 7), Verdict::Pass);

        let events = drained(&queue);
        assert_eq!(events.len(), 1023);
        assert_eq!(events.last(), Some(&event(Phase::Up, 0, 0)));
        assert_eq!(offer(&queue, Phase::Down, 8, 8), Verdict::Swallow);
    }

    #[test]
    fn click_is_accepted_when_two_slots_are_free() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1020);
        assert_eq!(offer(&queue, Phase::Up, 0, 0), Verdict::Swallow);

        assert_eq!(offer(&queue, Phase::Down, 7, 7), Verdict::Swallow);
        assert_eq!(offer(&queue, Phase::Up, 7, 7), Verdict::Swallow);

        assert_eq!(drained(&queue).len(), 1024);
    }

    #[test]
    fn up_passes_after_a_second_down_was_refused() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1022);

        assert_eq!(offer(&queue, Phase::Down, 7, 7), Verdict::Pass);
        assert_eq!(offer(&queue, Phase::Up, 7, 7), Verdict::Pass);

        let events = drained(&queue);
        assert_eq!(events.len(), 1023);
        assert_eq!(events.last(), Some(&event(Phase::Move, 1022, 0)));
    }

    #[test]
    fn stroke_that_fills_the_ring_exactly_is_delivered_as_up() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1022);

        assert_eq!(offer(&queue, Phase::Up, 5, 6), Verdict::Swallow);

        let events = drained(&queue);
        assert_eq!(events.len(), 1024);
        assert_eq!(events.last(), Some(&event(Phase::Up, 5, 6)));
    }

    #[test]
    fn stroke_with_lost_movement_is_delivered_as_cancel() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1023);

        assert_eq!(offer(&queue, Phase::Up, 5, 6), Verdict::Swallow);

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

        assert_eq!(offer(&queue, Phase::Move, 9, 9), Verdict::Pass);
        assert_eq!(offer(&queue, Phase::Up, 5, 6), Verdict::Swallow);

        assert_eq!(drained(&queue).last(), Some(&event(Phase::Cancel, 5, 6)));
    }

    #[test]
    fn click_after_a_damaged_stroke_without_up_is_delivered_normally() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1023);
        drained(&queue);
        let click = [event(Phase::Down, 7, 7), event(Phase::Up, 7, 7)];

        assert_eq!(
            click.map(|event| offer_event(&queue, event)),
            [Verdict::Swallow, Verdict::Swallow]
        );

        assert_eq!(drained(&queue), click);
    }

    #[test]
    fn offered_cancel_turns_the_stroke_into_a_cancelled_one() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 0);

        assert_eq!(offer(&queue, Phase::Cancel, 1, 1), Verdict::Pass);
        assert_eq!(offer(&queue, Phase::Up, 2, 2), Verdict::Swallow);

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

        assert_eq!(offer(&queue, Phase::Up, 1, 1), Verdict::Pass);
        let next = [event(Phase::Down, 2, 2), event(Phase::Up, 3, 3)];
        assert_eq!(
            next.map(|event| offer_event(&queue, event)),
            [Verdict::Swallow; 2]
        );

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
            events.map(|event| offer_event(&queue, event)),
            [Verdict::Swallow; 3]
        );

        assert_eq!(drained(&queue), events);
    }

    #[test]
    fn order_and_capacity_survive_the_index_overflow() {
        let queue = InputQueue::starting_at(usize::MAX - 1);
        queue.attach(thread::current());
        offer_open_stroke(&queue, 1023);

        assert_eq!(offer(&queue, Phase::Up, 5, 6), Verdict::Swallow);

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

        offer(&queue, Phase::Down, 0, 0);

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
                offer(&queue, phase, offered as i32, -(offered as i32));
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
            let is_accepted = offer(&queue, Phase::Down, stroke, 0) == Verdict::Swallow;
            for step in 1..=MOVES {
                offer(&queue, Phase::Move, stroke, step);
            }
            let verdict = offer(&queue, Phase::Up, stroke, MOVES + 1);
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

    fn press(queue: &InputQueue, button: TriggerButton) -> Verdict {
        queue.offer(MouseEvent::Press(button), 0, 0, no_keys)
    }

    fn release(queue: &InputQueue, button: TriggerButton) -> Verdict {
        queue.offer(MouseEvent::Release(button), 0, 0, no_keys)
    }

    #[test]
    fn release_without_a_swallowed_press_passes() {
        let queue = attached_queue();

        assert_eq!(release(&queue, TriggerButton::Middle), Verdict::Pass);
        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn overlapping_buttons_keep_each_press_and_release_together() {
        let queue = attached_queue();
        queue.set_trigger(Trigger::new(TriggerButton::Middle, Default::default()).unwrap());

        assert_eq!(press(&queue, TriggerButton::Middle), Verdict::Swallow);
        // The right button is not the trigger, so its press and release pass untouched.
        assert_eq!(press(&queue, TriggerButton::Right), Verdict::Pass);
        assert_eq!(release(&queue, TriggerButton::Right), Verdict::Pass);
        assert_eq!(release(&queue, TriggerButton::Middle), Verdict::Swallow);

        assert_eq!(
            drained(&queue),
            [
                event_of(Phase::Down, TriggerButton::Middle, 0, 0),
                event_of(Phase::Up, TriggerButton::Middle, 0, 0),
            ]
        );
    }

    #[test]
    fn lost_release_is_followed_by_a_press_that_works_again() {
        let queue = attached_queue();
        queue.set_trigger(Trigger::new(TriggerButton::Middle, Default::default()).unwrap());
        press(&queue, TriggerButton::Middle);

        // The release of the first press never arrives.
        assert_eq!(press(&queue, TriggerButton::Middle), Verdict::Swallow);
        assert_eq!(release(&queue, TriggerButton::Middle), Verdict::Swallow);

        assert_eq!(
            drained(&queue),
            [
                event_of(Phase::Down, TriggerButton::Middle, 0, 0),
                event_of(Phase::Down, TriggerButton::Middle, 0, 0),
                event_of(Phase::Up, TriggerButton::Middle, 0, 0),
            ]
        );
    }

    #[test]
    fn press_that_passes_leaves_no_bit_behind_for_its_release() {
        let queue = attached_queue();
        offer_open_stroke(&queue, 1022);

        assert_eq!(press(&queue, TriggerButton::Middle), Verdict::Pass);
        assert_eq!(release(&queue, TriggerButton::Middle), Verdict::Pass);
    }

    #[test]
    fn abort_forgets_every_swallowed_press_and_the_next_pair_is_swallowed_again() {
        let queue = attached_queue();
        queue.set_trigger(Trigger::new(TriggerButton::Middle, Default::default()).unwrap());
        press(&queue, TriggerButton::Middle);
        press(&queue, TriggerButton::Right);

        queue.abort();

        assert_eq!(release(&queue, TriggerButton::Middle), Verdict::Pass);
        assert_eq!(release(&queue, TriggerButton::Right), Verdict::Pass);
        assert_eq!(press(&queue, TriggerButton::Middle), Verdict::Swallow);
        assert_eq!(release(&queue, TriggerButton::Middle), Verdict::Swallow);
        assert_eq!(
            drained(&queue),
            [
                event_of(Phase::Down, TriggerButton::Middle, 0, 0),
                event_of(Phase::Cancel, TriggerButton::Middle, 0, 0),
                event_of(Phase::Down, TriggerButton::Middle, 0, 0),
                event_of(Phase::Up, TriggerButton::Middle, 0, 0),
            ]
        );
    }

    #[test]
    fn the_button_of_a_press_survives_the_ring() {
        let queue = attached_queue();
        queue.set_trigger(Trigger::new(TriggerButton::Middle, Default::default()).unwrap());
        press(&queue, TriggerButton::Middle);
        queue.offer(MouseEvent::Move, 3, 4, no_keys);
        release(&queue, TriggerButton::Middle);

        assert_eq!(
            drained(&queue),
            [
                event_of(Phase::Down, TriggerButton::Middle, 0, 0),
                event_of(Phase::Move, TriggerButton::Middle, 3, 4),
                event_of(Phase::Up, TriggerButton::Middle, 0, 0),
            ]
        );
    }

    #[test]
    fn other_buttons_pass_while_the_trigger_is_the_right_button() {
        let queue = attached_queue();

        assert_eq!(press(&queue, TriggerButton::Left), Verdict::Pass);
        assert_eq!(release(&queue, TriggerButton::Left), Verdict::Pass);
        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn changed_trigger_keeps_an_open_stroke_with_its_old_button() {
        let queue = attached_queue();
        queue.set_trigger(Trigger::new(TriggerButton::Middle, Default::default()).unwrap());
        assert_eq!(press(&queue, TriggerButton::Middle), Verdict::Swallow);

        queue.set_trigger(Trigger::default());

        assert_eq!(release(&queue, TriggerButton::Middle), Verdict::Swallow);
        assert_eq!(press(&queue, TriggerButton::Middle), Verdict::Pass);
        assert_eq!(press(&queue, TriggerButton::Right), Verdict::Swallow);
        assert_eq!(
            drained(&queue),
            [
                event_of(Phase::Down, TriggerButton::Middle, 0, 0),
                event_of(Phase::Up, TriggerButton::Middle, 0, 0),
                event_of(Phase::Down, TriggerButton::Right, 0, 0),
            ]
        );
    }

    fn held(control: bool, shift: bool, alt: bool, windows: bool) -> HeldModifiers {
        HeldModifiers {
            control,
            shift,
            alt,
            windows,
            ..HeldModifiers::default()
        }
    }

    fn alt_trigger(queue: &InputQueue) {
        let alt = TriggerModifiers {
            control: false,
            shift: false,
            alt: true,
        };
        queue.set_trigger(Trigger::new(TriggerButton::Left, alt).unwrap());
    }

    #[test]
    fn trigger_with_alt_needs_exactly_alt_to_be_held() {
        let queue = attached_queue();
        alt_trigger(&queue);

        assert_eq!(
            queue.offer(MouseEvent::Press(TriggerButton::Left), 0, 0, || held(
                false, false, true, false
            )),
            Verdict::Swallow
        );
        assert_eq!(
            queue.offer(MouseEvent::Press(TriggerButton::Left), 0, 0, || held(
                false, false, false, false
            )),
            Verdict::Pass
        );
        assert_eq!(
            queue.offer(MouseEvent::Press(TriggerButton::Left), 0, 0, || held(
                false, true, true, false
            )),
            Verdict::Pass
        );
        assert_eq!(
            queue.offer(MouseEvent::Press(TriggerButton::Left), 0, 0, || held(
                false, false, true, true
            )),
            Verdict::Pass
        );
    }

    #[test]
    fn the_press_carries_the_trigger_modifiers_and_its_release_still_pairs() {
        let queue = attached_queue();
        alt_trigger(&queue);
        queue.offer(MouseEvent::Press(TriggerButton::Left), 0, 0, || {
            held(false, false, true, false)
        });
        queue.offer(MouseEvent::Release(TriggerButton::Left), 0, 0, no_keys);

        let events = drained(&queue);
        assert_eq!(events.len(), 2);
        assert!(events[0].modifiers.alt);
        assert_eq!(events[1].modifiers, TriggerModifiers::default());
    }

    #[test]
    fn a_trigger_without_modifier_keys_does_not_read_them() {
        let queue = attached_queue();
        queue.set_trigger(Trigger::default());

        let verdict = queue.offer(MouseEvent::Press(TriggerButton::Right), 0, 0, || {
            panic!("the keys are read only for a trigger with modifier keys")
        });

        assert_eq!(verdict, Verdict::Swallow);
    }

    #[test]
    fn a_release_without_a_swallowed_press_passes_even_with_a_modifier_trigger() {
        let queue = attached_queue();
        alt_trigger(&queue);

        assert_eq!(release(&queue, TriggerButton::Left), Verdict::Pass);
    }

    #[test]
    fn blocked_presses_pass_and_their_release_too() {
        let queue = attached_queue();
        queue.set_blocked(true);

        assert_eq!(press(&queue, TriggerButton::Right), Verdict::Pass);
        assert_eq!(release(&queue, TriggerButton::Right), Verdict::Pass);
        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn unblocking_swallows_presses_again() {
        let queue = attached_queue();
        queue.set_blocked(true);
        press(&queue, TriggerButton::Right);
        queue.set_blocked(false);

        assert_eq!(press(&queue, TriggerButton::Right), Verdict::Swallow);
        assert_eq!(release(&queue, TriggerButton::Right), Verdict::Swallow);
    }

    #[test]
    fn blocking_mid_stroke_keeps_the_pair_together() {
        let queue = attached_queue();
        press(&queue, TriggerButton::Right);

        queue.set_blocked(true);

        assert_eq!(release(&queue, TriggerButton::Right), Verdict::Swallow);
        assert_eq!(
            drained(&queue),
            [event(Phase::Down, 0, 0), event(Phase::Up, 0, 0)]
        );
    }

    #[test]
    fn a_blocked_press_passes_even_when_its_earlier_release_was_lost() {
        let queue = attached_queue();
        press(&queue, TriggerButton::Right);
        queue.set_blocked(true);

        assert_eq!(press(&queue, TriggerButton::Right), Verdict::Pass);
        assert_eq!(release(&queue, TriggerButton::Right), Verdict::Pass);
        assert_eq!(
            drained(&queue),
            [event(Phase::Down, 0, 0), event(Phase::Cancel, 0, 0)]
        );
    }
}
