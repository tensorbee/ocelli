//! Patient-plane registration of the frames of a native BINARY segmentation.

use std::num::NonZeroU32;

use ocelli_pixel::ImagePlane;

use crate::{BinarySeg, BinarySegFrame, frame_geometry};

/// One frame in the source display stack, carrying independently derived
/// identity and geometry. Its frame number is one-based even for single-frame
/// instances.
pub struct BinarySegSourceFrame<'a> {
    pub sop_class_uid: &'a str,
    pub sop_instance_uid: &'a str,
    pub frame_number: NonZeroU32,
    pub frame_of_reference_uid: &'a str,
    pub plane: ImagePlane,
}

/// Registration errors carry the SEG storage index where available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum BinarySegRegistrationError {
    #[error("SEG registration exceeds the available workspace")]
    Budget,
    #[error("could not reserve SEG registration workspace")]
    Allocation,
    #[error("source frame {0} has an invalid SOP or Frame of Reference identity")]
    InvalidSourceIdentity(usize),
    #[error("SEG frame {0} has no matching source reference")]
    SourceReference(usize),
    #[error("SEG frame {0} has no compatible Frame of Reference")]
    FrameOfReference(usize),
    #[error("SEG frame {0} has no coincident face-on source plane")]
    GeometryConflict(usize),
    #[error("SEG frame {0} resolves to more than one source frame")]
    AmbiguousSource(usize),
}

/// Resolve every mask in SEG storage order to an index in the held source
/// stack. A source frame with no mask has no entry in the result.
///
/// An explicit frame number is matched before geometry and a conflicting
/// exact match refuses. An unnumbered reference can select a plane only
/// within its named SOP. When derivation has no references, require unique
/// coincident geometry in the same Frame of Reference. Supplemental source
/// items from outside the held stack can coexist with a valid source.
///
/// # Errors
/// Refuses budget exhaustion, incompatible identity or geometry, and
/// ambiguous source selection. A refusal returns no partial mapping.
pub fn resolve_binary_seg_sources(
    overlay: &BinarySeg,
    sources: &[BinarySegSourceFrame<'_>],
    available_bytes: usize,
) -> Result<Vec<usize>, BinarySegRegistrationError> {
    let count = overlay.frames.len();
    if count
        .checked_mul(size_of::<usize>())
        .is_none_or(|bytes| bytes > available_bytes)
    {
        return Err(BinarySegRegistrationError::Budget);
    }
    for (source_index, source) in sources.iter().enumerate() {
        if ![
            source.sop_class_uid,
            source.sop_instance_uid,
            source.frame_of_reference_uid,
        ]
        .into_iter()
        .all(crate::is_valid_uid)
        {
            return Err(BinarySegRegistrationError::InvalidSourceIdentity(
                source_index,
            ));
        }
    }

    let mut indices = Vec::new();
    indices
        .try_reserve_exact(count)
        .map_err(|_| BinarySegRegistrationError::Allocation)?;

    for (frame_index, frame) in overlay.frames.iter().enumerate() {
        indices.push(resolve_frame(
            frame,
            frame_index,
            &overlay.frame_of_reference_uid,
            sources,
        )?);
    }
    Ok(indices)
}

fn resolve_frame(
    frame: &BinarySegFrame,
    frame_index: usize,
    frame_of_reference: &str,
    sources: &[BinarySegSourceFrame<'_>],
) -> Result<usize, BinarySegRegistrationError> {
    use BinarySegRegistrationError::{
        AmbiguousSource, FrameOfReference, GeometryConflict, SourceReference,
    };
    let references = frame
        .derivation
        .as_ref()
        .map_or(&[][..], |derivation| derivation.references.as_slice());
    let mut selected = None;
    let mut named = false;
    let mut compatible_reference_system = false;

    for (source_index, source) in sources.iter().enumerate() {
        let mut exact = false;
        let mut eligible = references.is_empty();
        for reference in references {
            if reference.sop_instance_uid != source.sop_instance_uid
                || reference.sop_class_uid != source.sop_class_uid
            {
                continue;
            }
            match &reference.frame_numbers {
                Some(numbers) if numbers.contains(&source.frame_number) => {
                    exact = true;
                    eligible = true;
                }
                None => eligible = true,
                Some(_) => {}
            }
        }
        if !eligible {
            continue;
        }
        named = true;
        if frame_of_reference != source.frame_of_reference_uid {
            if exact {
                return Err(FrameOfReference(frame_index));
            }
            continue;
        }
        compatible_reference_system = true;
        if !coincident(frame.geometry.plane(), source.plane) {
            if exact {
                return Err(GeometryConflict(frame_index));
            }
            continue;
        }
        if selected.replace(source_index).is_some() {
            return Err(AmbiguousSource(frame_index));
        }
    }

    selected.ok_or(if !named {
        SourceReference(frame_index)
    } else if !compatible_reference_system {
        FrameOfReference(frame_index)
    } else {
        GeometryConflict(frame_index)
    })
}

fn coincident(mask: ImagePlane, source: ImagePlane) -> bool {
    let mask_normal = mask.slice_normal();
    let source_normal = source.slice_normal();
    // A reoriented in-plane grid can reverse its normal. Tilt is checked
    // independently of the displacement of the two origins.
    (frame_geometry::cosines_agree(mask_normal, source_normal)
        || frame_geometry::cosines_agree(mask_normal, -source_normal))
        && frame_geometry::positions_coincide(
            (mask.position_vector() - source.position_vector()).dot(source_normal),
            0.0,
        )
}
