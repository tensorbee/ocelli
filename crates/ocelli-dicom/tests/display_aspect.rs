//! Literal display evidence controls, PS3.3 10.7.1.3 and C.7.6.16.
//! These are metadata policy fixtures, not full CIOD conformance fixtures.
use dicom_core::{PrimitiveValue, Tag, VR};
use ocelli_dicom::{
    DisplayAspectSource, DisplayAspectStatus, FramePresentationError, FunctionalGroupSource,
    MetadataElement, MetadataSet, MultiframeMetadata, frame_display_aspect,
};

const PIXEL: Tag = Tag(0x0028, 0x0030);
const IMAGER: Tag = Tag(0x0018, 0x1164);
const MEASURES: Tag = Tag(0x0028, 0x9110);

fn fixture(rows: u16, columns: u16) -> MetadataSet {
    let mut set = MetadataSet::new();
    for (tag, value) in [(Tag(0x0028, 0x0010), rows), (Tag(0x0028, 0x0011), columns)] {
        assert!(
            set.insert(
                tag,
                MetadataElement::from_primitive(VR::US, &PrimitiveValue::U16(vec![value].into()))
            )
            .is_ok()
        );
    }
    set
}
fn spacing(vr: VR, values: &[&str]) -> MetadataElement {
    MetadataElement::from_primitive(
        vr,
        &PrimitiveValue::Strs(
            values
                .iter()
                .map(|v| (*v).to_owned())
                .collect::<Vec<_>>()
                .into(),
        ),
    )
}
fn measures(element: MetadataElement) -> MetadataElement {
    let mut attributes = MetadataSet::new();
    assert!(attributes.insert(PIXEL, element).is_ok());
    MetadataElement::sequence(vec![attributes])
}

#[test]
fn per_frame_shared_top_level_and_duplicate_provenance() -> Result<(), FramePresentationError> {
    let mut set = fixture(4, 4);
    assert!(set.insert(PIXEL, spacing(VR::DS, &["9", "9"])).is_ok());
    let mut shared = MetadataSet::new();
    assert!(
        shared
            .insert(MEASURES, measures(spacing(VR::DS, &["3", "1"])))
            .is_ok()
    );
    assert!(
        set.insert(Tag(0x5200, 0x9229), MetadataElement::sequence(vec![shared]))
            .is_ok()
    );
    assert!(
        set.insert(Tag(0x0028, 0x0008), spacing(VR::IS, &["2"]))
            .is_ok()
    );
    let mut first = MetadataSet::new();
    assert!(
        first
            .insert(MEASURES, measures(spacing(VR::DS, &["2", "1"])))
            .is_ok()
    );
    assert!(
        set.insert(
            Tag(0x5200, 0x9230),
            MetadataElement::sequence(vec![first, MetadataSet::new()])
        )
        .is_ok()
    );
    let multi = MultiframeMetadata::new(&set)?;
    let first = frame_display_aspect(&multi, 0)?;
    assert_eq!((first.row_step, first.column_step), (2.0, 1.0));
    assert_eq!(
        first.source,
        DisplayAspectSource::PixelSpacing(FunctionalGroupSource::PerFrame(0))
    );
    assert!(first.duplicates.contains(FunctionalGroupSource::Shared));
    assert!(first.duplicates.contains(FunctionalGroupSource::TopLevel));
    let second = frame_display_aspect(&multi, 1)?;
    assert_eq!((second.row_step, second.column_step), (3.0, 1.0));
    assert_eq!(
        second.source,
        DisplayAspectSource::PixelSpacing(FunctionalGroupSource::Shared)
    );
    assert!(second.duplicates.contains(FunctionalGroupSource::TopLevel));
    Ok(())
}

#[test]
fn bad_present_pixel_never_falls_through_and_keeps_legacy_inputs_distinct()
-> Result<(), FramePresentationError> {
    for (vr, values) in [
        (VR::DS, vec!["1", "", "2"]),
        (VR::LO, vec!["1", "2"]),
        (VR::DS, vec!["NaN", "1"]),
        (VR::DS, vec!["-1", "1"]),
        (VR::DS, vec!["0", "1"]),
        (VR::DS, vec!["1"]),
        (VR::DS, vec!["", "2"]),
    ] {
        let mut set = fixture(4, 4);
        assert!(set.insert(PIXEL, spacing(vr, &values)).is_ok());
        assert!(set.insert(IMAGER, spacing(VR::DS, &["2", "1"])).is_ok());
        let multi = MultiframeMetadata::new(&set)?;
        let result = frame_display_aspect(&multi, 0)?;
        assert_eq!(result.status, DisplayAspectStatus::Unavailable);
        assert_eq!((result.row_step, result.column_step), (1.0, 1.0));
        assert_eq!(
            result.source,
            DisplayAspectSource::PixelSpacing(FunctionalGroupSource::TopLevel)
        );
    }
    // A present malformed per-frame override also blocks valid shared evidence.
    let mut set = fixture(4, 4);
    assert!(set.insert(PIXEL, spacing(VR::DS, &["2", "1"])).is_ok());
    let mut first = MetadataSet::new();
    assert!(
        first
            .insert(MEASURES, measures(spacing(VR::DS, &["bad", "1"])))
            .is_ok()
    );
    assert!(
        set.insert(Tag(0x5200, 0x9230), MetadataElement::sequence(vec![first]))
            .is_ok()
    );
    let result = frame_display_aspect(&MultiframeMetadata::new(&set)?, 0)?;
    assert_eq!(result.status, DisplayAspectStatus::Unavailable);
    assert_eq!(
        result.source,
        DisplayAspectSource::PixelSpacing(FunctionalGroupSource::PerFrame(0))
    );
    Ok(())
}

#[test]
fn imager_absence_par_and_singleton_zero_have_explicit_unit_dispositions()
-> Result<(), FramePresentationError> {
    let mut set = fixture(4, 4);
    let absent = frame_display_aspect(&MultiframeMetadata::new(&set)?, 0)?;
    assert_eq!(absent.status, DisplayAspectStatus::AssumedSquare);
    assert_eq!((absent.row_step, absent.column_step), (1.0, 1.0));
    assert!(
        set.insert(Tag(0x0028, 0x0034), spacing(VR::IS, &["2", "1"]))
            .is_ok()
    );
    assert_eq!(
        frame_display_aspect(&MultiframeMetadata::new(&set)?, 0)?,
        absent
    );
    assert!(set.insert(IMAGER, spacing(VR::DS, &["2", "1"])).is_ok());
    let detector = frame_display_aspect(&MultiframeMetadata::new(&set)?, 0)?;
    assert_eq!(detector.source, DisplayAspectSource::ImagerPixelSpacing);
    assert_eq!(detector.status, DisplayAspectStatus::Usable);
    assert_eq!((detector.row_step, detector.column_step), (2.0, 1.0));
    for (rows, columns, pair, expected) in [
        (1, 4, ["0", "2"], DisplayAspectStatus::SingletonUnavailable),
        (4, 1, ["2", "0"], DisplayAspectStatus::SingletonUnavailable),
        (1, 1, ["0", "0"], DisplayAspectStatus::SingletonUnavailable),
        (4, 1, ["0", "2"], DisplayAspectStatus::Unavailable),
    ] {
        let mut set = fixture(rows, columns);
        assert!(set.insert(PIXEL, spacing(VR::DS, &pair)).is_ok());
        let result = frame_display_aspect(&MultiframeMetadata::new(&set)?, 0)?;
        assert_eq!(result.status, expected);
        assert_eq!((result.row_step, result.column_step), (1.0, 1.0));
    }
    let set = fixture(4, 4);
    assert_eq!(
        frame_display_aspect(&MultiframeMetadata::new(&set)?, 1),
        Err(FramePresentationError::Attribute)
    );
    Ok(())
}

#[test]
fn top_level_and_bad_imager_and_structural_group_refusal_are_separate()
-> Result<(), FramePresentationError> {
    let mut top = fixture(4, 4);
    assert!(top.insert(PIXEL, spacing(VR::DS, &["1", "2"])).is_ok());
    let result = frame_display_aspect(&MultiframeMetadata::new(&top)?, 0)?;
    assert_eq!((result.row_step, result.column_step), (1.0, 2.0));
    assert_eq!(
        result.source,
        DisplayAspectSource::PixelSpacing(FunctionalGroupSource::TopLevel)
    );
    for element in [spacing(VR::DS, &["bad", "1"]), spacing(VR::LO, &["2", "1"])] {
        let mut set = fixture(4, 4);
        assert!(set.insert(IMAGER, element).is_ok());
        let result = frame_display_aspect(&MultiframeMetadata::new(&set)?, 0)?;
        assert_eq!(result.source, DisplayAspectSource::ImagerPixelSpacing);
        assert_eq!(result.status, DisplayAspectStatus::Unavailable);
        assert_eq!((result.row_step, result.column_step), (1.0, 1.0));
    }
    let mut set = fixture(4, 4);
    let mut shared = MetadataSet::new();
    // A present non-sequence group is a structural refusal, not square metadata.
    assert!(
        shared
            .insert(MEASURES, spacing(VR::DS, &["2", "1"]))
            .is_ok()
    );
    assert!(
        set.insert(Tag(0x5200, 0x9229), MetadataElement::sequence(vec![shared]))
            .is_ok()
    );
    assert_eq!(
        frame_display_aspect(&MultiframeMetadata::new(&set)?, 0),
        Err(FramePresentationError::Attribute)
    );
    Ok(())
}
