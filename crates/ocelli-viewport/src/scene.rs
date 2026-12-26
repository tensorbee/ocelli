//! Structural ownership for a bounded viewport grid.
//!
//! Renderers retain their own frame, camera, and cancellation state. A
//! placement revision identifies which source may present in a slot.

use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

const MAX_SIDE: u8 = 3;

/// A source and its coordinate convention. A UID is scoped by the variant.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Source {
    /// DICOM patient LPS when spatial metadata is available.
    Stack { id: String, frame: Option<String> },
    /// DICOM patient LPS.
    Volume { id: String, frame: Option<String> },
    /// DICOM slide X and Y in mm, Z in micrometres.
    Pyramid { id: String, frame: Option<String> },
}

impl Source {
    fn valid(&self) -> bool {
        let (id, frame) = match self {
            Self::Stack { id, frame }
            | Self::Volume { id, frame }
            | Self::Pyramid { id, frame } => (id, frame.as_deref()),
        };
        !id.is_empty()
            && id.len() <= 256
            && frame.is_none_or(|uid| {
                !uid.is_empty()
                    && uid.len() <= 64
                    && uid.split('.').all(|part| {
                        !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
                    })
            })
    }
}

/// The admitted source of a row-major grid slot.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub cell: u8,
    pub revision: u32,
    pub source: Source,
}

/// A layout snapshot. Focus is resolved within its visible cells.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub columns: u8,
    pub rows: u8,
    pub focus: u8,
    pub revision: u32,
    pub placements: Vec<Placement>,
}

impl Scene {
    fn valid(&self) -> bool {
        let count = self.columns.saturating_mul(self.rows);
        (1..=MAX_SIDE).contains(&self.columns)
            && (1..=MAX_SIDE).contains(&self.rows)
            && self.focus < count
            && self.placements.len() <= usize::from(count)
            && self.placements.iter().enumerate().all(|(index, slot)| {
                slot.cell < count
                    && slot.revision > 0
                    && slot.revision <= self.revision
                    && slot.source.valid()
                    && self.placements.iter().take(index).all(|earlier| {
                        earlier.cell != slot.cell && earlier.revision != slot.revision
                    })
            })
    }
}

/// A requested structural change. Source slots are indexed in row-major order.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub columns: u8,
    pub rows: u8,
    pub focus: u8,
    pub sources: Vec<Option<Source>>,
}

/// The requested layout or prior placement identities were refused.
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidLayout;

impl Layout {
    pub fn admit(self, previous: Option<&Scene>) -> Result<Scene, InvalidLayout> {
        let count = usize::from(self.columns) * usize::from(self.rows);
        if !(1..=MAX_SIDE).contains(&self.columns)
            || !(1..=MAX_SIDE).contains(&self.rows)
            || self.sources.len() != count
            || usize::from(self.focus) >= count
            || previous.is_some_and(|scene| !scene.valid())
            || self.sources.iter().flatten().any(|source| !source.valid())
        {
            return Err(InvalidLayout);
        }
        let mut revision = previous.map_or(0, |scene| scene.revision);
        let mut placements = Vec::new();
        for (cell, source) in (0_u8..).zip(self.sources) {
            let Some(source) = source else { continue };
            let retained = previous.and_then(|scene| {
                scene
                    .placements
                    .iter()
                    .find(|slot| slot.cell == cell && slot.source == source)
            });
            let placement = if let Some(slot) = retained {
                slot.clone()
            } else {
                revision = revision.checked_add(1).ok_or(InvalidLayout)?;
                Placement {
                    cell,
                    revision,
                    source,
                }
            };
            placements.push(placement);
        }
        Ok(Scene {
            columns: self.columns,
            rows: self.rows,
            focus: self.focus,
            revision,
            placements,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn retains_current_slot_and_convention_but_revises_moved_or_reopened_source()
    -> Result<(), InvalidLayout> {
        let uid = Some(String::from("2.25.147"));
        let volume = Source::Volume {
            id: "local".into(),
            frame: uid.clone(),
        };
        let slide = Source::Pyramid {
            id: "session".into(),
            frame: uid,
        };
        let request = |sources| Layout {
            columns: 3,
            rows: 1,
            focus: 0,
            sources,
        };
        let initial = request(vec![Some(volume.clone()), Some(slide.clone()), None]).admit(None)?;
        let [initial_volume, initial_slide] = initial.placements.as_slice() else {
            return Err(InvalidLayout);
        };
        assert_eq!(initial_volume.source, volume);
        assert_eq!(initial_slide.source, slide);
        assert_ne!(initial_volume.source, initial_slide.source);

        let moved =
            request(vec![Some(volume.clone()), None, Some(slide.clone())]).admit(Some(&initial))?;
        let [moved_volume, moved_slide] = moved.placements.as_slice() else {
            return Err(InvalidLayout);
        };
        assert_eq!(moved_volume, initial_volume);
        assert!(moved_slide.revision > initial_slide.revision);

        let removed = request(vec![Some(volume.clone()), None, None]).admit(Some(&moved))?;
        let reopened = request(vec![Some(volume), None, Some(slide)]).admit(Some(&removed))?;
        let [_, reopened_slide] = reopened.placements.as_slice() else {
            return Err(InvalidLayout);
        };
        assert!(reopened_slide.revision > moved_slide.revision);
        Ok(())
    }

    #[test]
    fn admits_unknown_frames_and_refuses_a_hidden_focus_or_invalid_slide_frame()
    -> Result<(), InvalidLayout> {
        let stack = Source::Stack {
            id: "local".into(),
            frame: None,
        };
        let request = |focus, source| Layout {
            columns: 1,
            rows: 1,
            focus,
            sources: vec![Some(source)],
        };
        let scene = request(0, stack.clone()).admit(None)?;
        assert_eq!(
            scene.placements.first().map(|slot| &slot.source),
            Some(&stack)
        );
        assert_eq!(request(1, stack).admit(Some(&scene)), Err(InvalidLayout));

        let unknown_slide = Source::Pyramid {
            id: "session".into(),
            frame: None,
        };
        let with_slide = request(0, unknown_slide.clone()).admit(Some(&scene))?;
        assert_eq!(
            with_slide.placements.first().map(|slot| &slot.source),
            Some(&unknown_slide)
        );

        let invalid = Source::Pyramid {
            id: "session".into(),
            frame: Some(String::new()),
        };
        assert_eq!(request(0, invalid).admit(Some(&scene)), Err(InvalidLayout));
        Ok(())
    }
}
