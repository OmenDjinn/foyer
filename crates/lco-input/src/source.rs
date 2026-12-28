//! The seam between SDL and the pure logic: [`RawEvent`] (what a device layer reports),
//! the [`PadSource`] trait, and a scriptable [`FakePadSource`] for tests without devices.

use std::collections::VecDeque;
use std::time::Duration;

/// Buttons the app cares about, named by position (SDL style: South is A / cross).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Btn {
    /// D-pad up.
    DPadUp,
    /// D-pad down.
    DPadDown,
    /// D-pad left.
    DPadLeft,
    /// D-pad right.
    DPadRight,
    /// A / cross.
    South,
    /// B / circle.
    East,
    /// X / square.
    West,
    /// Y / triangle.
    North,
    /// Start / menu button.
    Start,
    /// Select / Back / View button (SDL "back").
    Select,
    /// Left shoulder.
    LeftShoulder,
    /// Right shoulder.
    RightShoulder,
    /// Guide / Home.
    Guide,
    /// Left stick click (L3).
    LeftStick,
    /// Right stick click (R3).
    RightStick,
}

impl Btn {
    /// Every button, in a fixed order (the order of the `Buttons` event's list).
    pub const ALL: [Btn; 15] = [
        Btn::DPadUp,
        Btn::DPadDown,
        Btn::DPadLeft,
        Btn::DPadRight,
        Btn::South,
        Btn::East,
        Btn::West,
        Btn::North,
        Btn::Start,
        Btn::Select,
        Btn::LeftShoulder,
        Btn::RightShoulder,
        Btn::Guide,
        Btn::LeftStick,
        Btn::RightStick,
    ];
}

/// Axes the app cares about. Only the left stick drives navigation; the triggers become
/// Home / End presses and the right stick is passed on as an analog value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ax {
    /// Left stick X, right-positive.
    LeftX,
    /// Left stick Y, DOWN-positive (as SDL reports it).
    LeftY,
    /// Right stick X, right-positive (analog, not navigation).
    RightX,
    /// Right stick Y, DOWN-positive.
    RightY,
    /// Left trigger, 0.0 (released) to 1.0 (fully pressed).
    LeftTrigger,
    /// Right trigger, 0.0 to 1.0.
    RightTrigger,
}

/// A device-level event, independent of SDL.
#[derive(Debug, Clone, PartialEq)]
pub enum RawEvent {
    /// A pad appeared (also sent for pads already attached at start).
    Added {
        /// Instance id, unique while the pad is attached.
        id: u32,
        /// Device name.
        name: String,
        /// USB vendor id, 0 if unknown.
        vid: u16,
        /// USB product id, 0 if unknown.
        pid: u16,
        /// Device node path, when known (used to de-duplicate).
        path: Option<String>,
        /// Real controller type name as SDL reports it (`Standard`, `PS5`, ...).
        type_name: String,
    },
    /// A pad went away.
    Removed {
        /// Instance id.
        id: u32,
    },
    /// A button changed.
    Button {
        /// Instance id.
        id: u32,
        /// Which button.
        button: Btn,
        /// Pressed (`true`) or released.
        down: bool,
    },
    /// An axis moved; `value` is normalised to -1.0..=1.0.
    Axis {
        /// Instance id.
        id: u32,
        /// Which axis.
        axis: Ax,
        /// Position.
        value: f32,
    },
}

/// Something that produces [`RawEvent`]s. The SDL implementation lives in `reader`.
pub trait PadSource {
    /// Wait up to `timeout` for the next event. `None` means nothing arrived in time
    /// (the caller then checks its stop flag and calls again).
    fn next_event(&mut self, timeout: Duration) -> Option<RawEvent>;
}

/// A source fed from a queue, for tests. When the queue is empty it returns `None`
/// immediately and counts the call in [`FakePadSource::idle_polls`].
#[derive(Debug, Default)]
pub struct FakePadSource {
    queue: VecDeque<RawEvent>,
    /// How many times `next_event` found the queue empty.
    pub idle_polls: usize,
    /// The shortest timeout any `next_event` call asked for (`None` before the first call).
    pub shortest_wait: Option<Duration>,
}

impl FakePadSource {
    /// Empty source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue an event.
    pub fn push(&mut self, ev: RawEvent) -> &mut Self {
        self.queue.push_back(ev);
        self
    }

    /// Queue an `Added` event for a pad with typical fields.
    pub fn add_pad(
        &mut self,
        id: u32,
        name: &str,
        vid: u16,
        pid: u16,
        type_name: &str,
    ) -> &mut Self {
        self.push(RawEvent::Added {
            id,
            name: name.to_string(),
            vid,
            pid,
            path: Some(format!("/dev/input/fake{id}")),
            type_name: type_name.to_string(),
        })
    }

    /// Queue a button press followed by its release.
    pub fn tap(&mut self, id: u32, button: Btn) -> &mut Self {
        self.push(RawEvent::Button {
            id,
            button,
            down: true,
        });
        self.push(RawEvent::Button {
            id,
            button,
            down: false,
        })
    }

    /// Events still queued.
    pub fn remaining(&self) -> usize {
        self.queue.len()
    }
}

impl PadSource for FakePadSource {
    fn next_event(&mut self, timeout: Duration) -> Option<RawEvent> {
        self.shortest_wait = Some(self.shortest_wait.map_or(timeout, |w| w.min(timeout)));
        let ev = self.queue.pop_front();
        if ev.is_none() {
            self.idle_polls += 1;
        }
        ev
    }
}
