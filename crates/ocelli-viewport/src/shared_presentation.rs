//! Replica state for linked stack presentation. The caller owns source
//! admission, transport and the choice of when a frame has actually painted.

use alloc::string::{String, ToString};

use ocelli_pixel::{VoiFunction, VoiTransform};
use serde::{Deserialize, Serialize};

const MAX_RECORD_BYTES: usize = 4096;
pub(crate) const MAX_CLOCK: u64 = (1 << 53) - 1;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
struct Version {
    clock: u64,
    actor: String,
}

impl Version {
    fn valid(&self) -> bool {
        self.clock <= MAX_CLOCK && valid_actor(&self.actor)
    }
}

pub(crate) fn valid_actor(actor: &str) -> bool {
    actor.len() == 36
        && actor.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                matches!(byte, b'0'..=b'9' | b'a'..=b'f')
            }
        })
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Register<T> {
    version: Version,
    value: T,
}

impl<T> Register<T> {
    fn new(version: &Version, value: T) -> Self {
        Self {
            version: version.clone(),
            value,
        }
    }

    fn merge(&mut self, other: Self) -> bool {
        if other.version <= self.version {
            return false;
        }
        *self = other;
        true
    }
}

impl<T: PartialEq> Register<T> {
    fn conflicts(&self, other: &Self) -> bool {
        self.version == other.version && self.value != other.value
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    file: u32,
    frame: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
enum WindowFunction {
    #[serde(rename = "LINEAR")]
    Linear,
    #[serde(rename = "LINEAR_EXACT")]
    LinearExact,
    #[serde(rename = "SIGMOID")]
    Sigmoid,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Window {
    center: f32,
    width: f32,
    #[serde(rename = "fn")]
    function: WindowFunction,
}

impl Window {
    fn valid(self) -> bool {
        let function = match self.function {
            WindowFunction::Linear => VoiFunction::Linear,
            WindowFunction::LinearExact => VoiFunction::LinearExact,
            WindowFunction::Sigmoid => VoiFunction::Sigmoid,
        };
        VoiTransform::new(None, &[self.center], &[self.width], 0, function, 0.0, 255.0).is_ok()
    }
}

/// The accepted version of the selected frame. Its window and polarity also
/// supply defaults when the independent registers name another series.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Presentation {
    file: u32,
    frame: u32,
    series: Frame,
    center: f32,
    width: f32,
    #[serde(rename = "fn")]
    function: WindowFunction,
    invert: bool,
}

impl Presentation {
    fn window(self) -> Window {
        Window {
            center: self.center,
            width: self.width,
            function: self.function,
        }
    }

    fn from_record(record: &str) -> Option<Self> {
        let value: Self = decode(record)?;
        value.window().valid().then_some(value)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Scoped<T> {
    series: Frame,
    value: T,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct State {
    selection: Register<Presentation>,
    window: Register<Scoped<Window>>,
    invert: Register<Scoped<bool>>,
}

#[derive(Serialize)]
struct Admission {
    selection: Frame,
    series: Frame,
    window_series: Frame,
    invert_series: Frame,
}

impl State {
    fn from_record(record: &str) -> Option<Self> {
        let value: Self = decode(record)?;
        (value.selection.version.valid()
            && value.window.version.valid()
            && value.invert.version.valid()
            && value.selection.value.window().valid()
            && value.window.value.value.valid())
        .then_some(value)
    }

    fn clock(&self) -> u64 {
        self.selection
            .version
            .clock
            .max(self.window.version.clock)
            .max(self.invert.version.clock)
    }

    fn presentation(&self) -> Presentation {
        let mut value = self.selection.value;
        if value.series == self.window.value.series {
            let window = self.window.value.value;
            value.center = window.center;
            value.width = window.width;
            value.function = window.function;
        }
        if value.series == self.invert.value.series {
            value.invert = self.invert.value.value;
        }
        value
    }
}

fn decode<T: serde::de::DeserializeOwned>(record: &str) -> Option<T> {
    if record.len() > MAX_RECORD_BYTES {
        return None;
    }
    serde_json::from_str(record).ok()
}

/// Mergeable per-viewport presentation. This type has no transport or
/// rendering dependency. The caller supplies only admitted source ordinals.
#[derive(Debug)]
pub struct SharedPresentation {
    actor: String,
    state: State,
}

impl SharedPresentation {
    /// Inspect a validated teammate record without changing the replica.
    /// The caller uses these ordinals to check the admitted source.
    #[must_use]
    pub fn admission(record: &str) -> Option<String> {
        let state = State::from_record(record)?;
        let selected = state.selection.value;
        serde_json::to_string(&Admission {
            selection: Frame {
                file: selected.file,
                frame: selected.frame,
            },
            series: selected.series,
            window_series: state.window.value.series,
            invert_series: state.invert.value.series,
        })
        .ok()
    }

    /// Seed a room from its first observed presentation and canonical actor UUID.
    #[must_use]
    pub fn seed(actor: &str, record: &str) -> Option<Self> {
        if !valid_actor(actor) {
            return None;
        }
        let value = Presentation::from_record(record)?;
        let version = Version {
            clock: 0,
            actor: actor.to_string(),
        };
        Some(Self {
            actor: actor.to_string(),
            state: State {
                selection: Register::new(&version, value),
                window: Register::new(
                    &version,
                    Scoped {
                        series: value.series,
                        value: value.window(),
                    },
                ),
                invert: Register::new(
                    &version,
                    Scoped {
                        series: value.series,
                        value: value.invert,
                    },
                ),
            },
        })
    }

    /// Join from the current versioned state with a new canonical actor UUID.
    #[must_use]
    pub fn restore(actor: &str, record: &str) -> Option<Self> {
        if !valid_actor(actor) {
            return None;
        }
        Some(Self {
            actor: actor.to_string(),
            state: State::from_record(record)?,
        })
    }

    /// Serialize the versioned register state for merging by another replica.
    #[must_use]
    pub fn state(&self) -> Option<String> {
        serde_json::to_string(&self.state).ok()
    }

    /// Serialize the composed presentation for the currently selected frame.
    #[must_use]
    pub fn presentation(&self) -> Option<String> {
        serde_json::to_string(&self.state.presentation()).ok()
    }

    /// Merge a complete validated record. Refused, duplicate and older inputs
    /// leave the replica unchanged and return false.
    pub fn merge(&mut self, record: &str) -> bool {
        let Some(other) = State::from_record(record) else {
            return false;
        };
        if self.state.selection.conflicts(&other.selection)
            || self.state.window.conflicts(&other.window)
            || self.state.invert.conflicts(&other.invert)
        {
            return false;
        }
        let selection = self.state.selection.merge(other.selection);
        let window = self.state.window.merge(other.window);
        let invert = self.state.invert.merge(other.invert);
        selection || window || invert
    }

    /// Assign versions only to groups changed between two accepted local
    /// paints. A series change seeds all groups from that series atomically.
    pub fn publish(&mut self, previous: &str, next: &str) -> bool {
        let (Some(previous), Some(next)) = (
            Presentation::from_record(previous),
            Presentation::from_record(next),
        ) else {
            return false;
        };
        let series = previous.series != next.series;
        let selection = series || previous.file != next.file || previous.frame != next.frame;
        let window = series || previous.window() != next.window();
        let invert = series || previous.invert != next.invert;
        let clock = self.state.clock() + 1;
        if !(selection || window || invert) || clock > MAX_CLOCK {
            return false;
        }
        let version = Version {
            clock,
            actor: self.actor.clone(),
        };
        if selection {
            self.state.selection = Register::new(&version, next);
        }
        if window {
            self.state.window = Register::new(
                &version,
                Scoped {
                    series: next.series,
                    value: next.window(),
                },
            );
        }
        if invert {
            self.state.invert = Register::new(
                &version,
                Scoped {
                    series: next.series,
                    value: next.invert,
                },
            );
        }
        true
    }
}
