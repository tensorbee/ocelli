//! F-124 fixtures for DICOM PS3.3 C.7.6.2.1.1 and C.7.6.16.

use dicom_core::{PrimitiveValue, Tag, VR};
use ocelli_dicom::{
    MetadataElement, MetadataSet, TemporalError, TemporalFrame, TemporalSlot,
    classic_temporal_position, enhanced_temporal_position, group_time_frames, temporal_count,
};
use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient, PixelSpacing,
};

fn attribute(
    metadata: &mut MetadataSet,
    tag: Tag,
    vr: VR,
    value: PrimitiveValue,
) -> Result<(), String> {
    metadata
        .insert(tag, MetadataElement::from_primitive(vr, &value))
        .map_err(|error| error.to_string())
}

#[test]
fn classic_and_enhanced_addresses_read_twelve_one_based_positions() -> Result<(), String> {
    let mut enhanced = MetadataSet::new();
    let mut frame_groups = Vec::new();
    attribute(
        &mut enhanced,
        Tag(0x0028, 0x0008),
        VR::IS,
        PrimitiveValue::from("12"),
    )?;
    attribute(
        &mut enhanced,
        Tag(0x0020, 0x0105),
        VR::IS,
        PrimitiveValue::from("12"),
    )?;
    for position in 1..=12_u32 {
        let mut classic = MetadataSet::new();
        attribute(
            &mut classic,
            Tag(0x0020, 0x0100),
            VR::IS,
            PrimitiveValue::from(position.to_string()),
        )?;
        attribute(
            &mut classic,
            Tag(0x0020, 0x0105),
            VR::IS,
            PrimitiveValue::from("12"),
        )?;
        assert_eq!(classic_temporal_position(&classic), Ok(Some(position)));
        assert_eq!(temporal_count(&classic), Ok(Some(12)));
        assert_eq!(enhanced_temporal_position(&classic, 0), Ok(None));
        let mut content = MetadataSet::new();
        attribute(
            &mut content,
            Tag(0x0020, 0x9128),
            VR::UL,
            PrimitiveValue::from(position),
        )?;
        let mut frame = MetadataSet::new();
        frame
            .insert(
                Tag(0x0020, 0x9111),
                MetadataElement::sequence(vec![content]),
            )
            .map_err(|error| error.to_string())?;
        frame_groups.push(frame);
    }
    enhanced
        .insert(Tag(0x5200, 0x9230), MetadataElement::sequence(frame_groups))
        .map_err(|error| error.to_string())?;
    assert_eq!(temporal_count(&enhanced), Ok(Some(12)));
    assert_eq!(classic_temporal_position(&enhanced), Ok(None));
    for frame in 0..12 {
        assert_eq!(
            enhanced_temporal_position(&enhanced, frame),
            Ok(Some(frame + 1))
        );
    }
    assert_eq!(
        enhanced_temporal_position(&enhanced, 12),
        Err(TemporalError::TemporalPositionMissing)
    );
    let mut invalid = MetadataSet::new();
    attribute(
        &mut invalid,
        Tag(0x0020, 0x0100),
        VR::IS,
        PrimitiveValue::from("0"),
    )?;
    attribute(
        &mut invalid,
        Tag(0x0020, 0x0105),
        VR::UL,
        PrimitiveValue::from(12_u32),
    )?;
    assert_eq!(
        classic_temporal_position(&invalid),
        Err(TemporalError::TemporalPositionMissing)
    );
    assert_eq!(
        temporal_count(&invalid),
        Err(TemporalError::TemporalCountDisagreement)
    );
    Ok(())
}

fn plane(x: f64, z: f64) -> Result<ImagePlane, String> {
    let position = ImagePositionPatient::new([x, 0.0, z]).map_err(|error| format!("{error:?}"))?;
    let orientation = ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
        .map_err(|error| format!("{error:?}"))?;
    let spacing = PixelSpacing::new(0.75, 0.75).map_err(|error| format!("{error:?}"))?;
    let dimensions = ImageDimensions::new(32, 40).map_err(|error| format!("{error:?}"))?;
    ImagePlane::new(position, orientation, spacing, dimensions)
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn time_groups_map_repeated_planes_to_original_display_indexes() -> Result<(), String> {
    let mut frames = Vec::new();
    for slice in (0..8_u32).rev() {
        for time in (1..=12).rev() {
            frames.push(TemporalFrame {
                position: Some(time),
                count: Some(12),
                frame_of_reference: Some("2.25.400"),
                plane: Some(plane(0.0, f64::from(slice) * 3.0)?),
            });
        }
    }
    let grouped = group_time_frames(&frames)
        .map_err(|error| error.to_string())?
        .ok_or("missing time groups")?;
    assert_eq!(grouped.time_groups.len(), 12);
    assert_eq!(grouped.inverse.len(), 96);
    for (time, indexes) in grouped.time_groups.iter().enumerate() {
        assert_eq!(indexes.len(), 8);
        for (slice, index) in indexes.iter().enumerate() {
            assert_eq!(
                usize::try_from(*index).ok(),
                Some((7 - slice) * 12 + 11 - time)
            );
            let slot = grouped
                .inverse
                .get(usize::try_from(*index).map_err(|error| error.to_string())?);
            assert_eq!(
                slot.copied(),
                Some(TemporalSlot {
                    time: u32::try_from(time).map_err(|error| error.to_string())?,
                    slice: u32::try_from(slice).map_err(|error| error.to_string())?,
                })
            );
        }
    }
    Ok(())
}

#[test]
fn incomplete_and_incompatible_timepoints_are_refused() -> Result<(), String> {
    use TemporalError as E;
    let frame = TemporalFrame {
        position: Some(1),
        count: Some(2),
        frame_of_reference: Some("2.25.400"),
        plane: Some(plane(0.0, 0.0)?),
    };
    let second = TemporalFrame {
        position: Some(2),
        ..frame
    };
    let far = TemporalFrame {
        plane: Some(plane(0.0, 3.0)?),
        ..frame
    };
    let far_second = TemporalFrame {
        position: Some(2),
        ..far
    };
    let ordinary = TemporalFrame {
        position: None,
        count: None,
        ..frame
    };
    assert_eq!(group_time_frames(&[ordinary]), Ok(None));
    assert_eq!(
        group_time_frames(&[
            frame,
            TemporalFrame {
                position: None,
                ..second
            }
        ]),
        Err(E::TemporalPositionMissing)
    );
    assert_eq!(
        group_time_frames(&[
            frame,
            TemporalFrame {
                count: Some(3),
                ..second
            }
        ]),
        Err(E::TemporalCountDisagreement)
    );
    assert_eq!(
        group_time_frames(&[frame, far, second]),
        Err(E::TemporalGap)
    );
    assert_eq!(
        group_time_frames(&[frame, far, second, second]),
        Err(E::TemporalDuplicate)
    );
    assert_eq!(
        group_time_frames(&[
            frame,
            far,
            second,
            TemporalFrame {
                plane: Some(plane(0.5, 3.0)?),
                ..far_second
            }
        ]),
        Err(E::TemporalGeometryMismatch)
    );
    assert_eq!(
        group_time_frames(&[
            frame,
            TemporalFrame {
                frame_of_reference: Some("2.25.401"),
                ..second
            }
        ]),
        Err(E::TemporalGeometryMismatch)
    );
    Ok(())
}
