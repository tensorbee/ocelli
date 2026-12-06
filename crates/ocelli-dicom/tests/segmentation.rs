//! Synthetic native BINARY SEG Part 10 controls.
use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue, Tag, VR};
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
use ocelli_dicom::{
    BinarySeg, BinarySegError, FunctionalGroupSource, parse_part10, read_binary_seg,
};

const SEG: &str = "1.2.840.10008.5.1.4.1.1.66.4";
const LABELMAP: &str = "1.2.840.10008.5.1.4.1.1.66.7";
const CT: &str = "1.2.840.10008.5.1.4.1.1.2";
const IMPLICIT_LE: &str = "1.2.840.10008.1.2";
const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";
const EXPLICIT_BE: &str = "1.2.840.10008.1.2.2";
const INSTANCE: &str = "2.25.25101";
const FRAME_OF_REFERENCE: &str = "2.25.25102";
const PIXEL_DATA: Tag = Tag(0x7fe0, 0x0010);
const PER_FRAME: Tag = Tag(0x5200, 0x9230);
const FRAMES: Tag = Tag(0x0028, 0x0008);
const REFERENCE: Tag = Tag(0x0008, 0x1160);
const ALLOWANCE: usize = 64 * 1024 * 1024;

fn require<T: std::fmt::Debug>(result: Result<T, impl std::fmt::Debug>) -> T {
    assert!(result.is_ok(), "synthetic fixture failed: {result:?}");
    let Ok(value) = result else {
        unreachable!("asserted immediately above")
    };
    value
}

fn value(object: &mut InMemDicomObject, tag: Tag, vr: VR, value: PrimitiveValue) {
    object.put(DataElement::new(tag, vr, value));
}

fn text(object: &mut InMemDicomObject, tag: Tag, vr: VR, text: &str) {
    value(object, tag, vr, PrimitiveValue::from(text));
}

fn sequence(object: &mut InMemDicomObject, tag: Tag, items: Vec<InMemDicomObject>) {
    object.put(DataElement::new(
        tag,
        VR::SQ,
        DicomValue::new_sequence(items, Length::UNDEFINED),
    ));
}

fn source(instance: &str, frames: Option<&str>) -> InMemDicomObject {
    let mut image = InMemDicomObject::new_empty();
    text(&mut image, Tag(0x0008, 0x1150), VR::UI, CT);
    text(&mut image, Tag(0x0008, 0x1155), VR::UI, instance);
    if let Some(frames) = frames {
        text(&mut image, REFERENCE, VR::IS, frames);
    }
    let mut item = InMemDicomObject::new_empty();
    sequence(&mut item, Tag(0x0008, 0x2112), vec![image]);
    item
}

fn frame(
    number: u16,
    position: &str,
    derivation: Option<Vec<InMemDicomObject>>,
) -> InMemDicomObject {
    let mut id = InMemDicomObject::new_empty();
    value(&mut id, Tag(0x0062, 0x000b), VR::US, number.into());
    let mut plane = InMemDicomObject::new_empty();
    text(&mut plane, Tag(0x0020, 0x0032), VR::DS, position);
    let mut frame = InMemDicomObject::new_empty();
    sequence(&mut frame, Tag(0x0062, 0x000a), vec![id]);
    sequence(&mut frame, Tag(0x0020, 0x9113), vec![plane]);
    if let Some(items) = derivation {
        sequence(&mut frame, Tag(0x0008, 0x9124), items);
    }
    frame
}

fn segment(number: u16, label: &str, color: Option<&[u16]>) -> InMemDicomObject {
    let mut item = InMemDicomObject::new_empty();
    value(&mut item, Tag(0x0062, 0x0004), VR::US, number.into());
    text(&mut item, Tag(0x0062, 0x0005), VR::LO, label);
    if let Some(color) = color {
        value(
            &mut item,
            Tag(0x0062, 0x000d),
            VR::US,
            PrimitiveValue::U16(color.to_vec().into()),
        );
    }
    item
}

fn fixture() -> InMemDicomObject {
    let mut object = InMemDicomObject::new_empty();
    text(&mut object, Tag(0x0008, 0x0016), VR::UI, SEG);
    text(&mut object, Tag(0x0008, 0x0018), VR::UI, INSTANCE);
    text(&mut object, Tag(0x0020, 0x0052), VR::UI, FRAME_OF_REFERENCE);
    text(&mut object, FRAMES, VR::IS, "2");
    text(&mut object, Tag(0x0028, 0x0004), VR::CS, "MONOCHROME2");
    text(&mut object, Tag(0x0062, 0x0001), VR::CS, "BINARY");
    for (tag, word) in [
        (Tag(0x0028, 0x0002), 1u16),
        (Tag(0x0028, 0x0010), 1),
        (Tag(0x0028, 0x0011), 3),
        (Tag(0x0028, 0x0100), 1),
        (Tag(0x0028, 0x0101), 1),
        (Tag(0x0028, 0x0102), 0),
        (Tag(0x0028, 0x0103), 0),
    ] {
        value(&mut object, tag, VR::US, word.into());
    }
    let mut shared = InMemDicomObject::new_empty();
    let mut orientation = InMemDicomObject::new_empty();
    text(
        &mut orientation,
        Tag(0x0020, 0x0037),
        VR::DS,
        "1\\0\\0\\0\\1\\0",
    );
    sequence(&mut shared, Tag(0x0020, 0x9116), vec![orientation]);
    let mut measures = InMemDicomObject::new_empty();
    text(&mut measures, Tag(0x0028, 0x0030), VR::DS, "0.8\\1.6");
    sequence(&mut shared, Tag(0x0028, 0x9110), vec![measures]);
    sequence(&mut object, Tag(0x5200, 0x9229), vec![shared]);
    sequence(
        &mut object,
        PER_FRAME,
        vec![
            frame(
                2,
                "0\\0\\10",
                Some(vec![
                    source("2.25.25103", Some("7\\11")),
                    source("2.25.25104", None),
                ]),
            ),
            frame(2, "0\\0\\0", None),
        ],
    );
    sequence(
        &mut object,
        Tag(0x0062, 0x0002),
        vec![
            segment(2, "synthetic foreground", Some(&[65535, 32896, 32896])),
            segment(1, "synthetic absent", None),
        ],
    );
    set_bytes(&mut object, &[0x15, 0]);
    object
}

fn set_bytes(object: &mut InMemDicomObject, bytes: &[u8]) {
    value(
        object,
        PIXEL_DATA,
        VR::OB,
        PrimitiveValue::U8(bytes.to_vec().into()),
    );
}

fn decode(
    object: InMemDicomObject,
    class: &str,
    syntax: &str,
    budget: usize,
) -> Result<BinarySeg, BinarySegError> {
    let file = require(
        object.with_meta(
            FileMetaTableBuilder::new()
                .media_storage_sop_class_uid(class)
                .media_storage_sop_instance_uid(INSTANCE)
                .transfer_syntax(syntax),
        ),
    );
    let mut bytes = Vec::new();
    require(file.write_all(&mut bytes));
    let parsed = require(parse_part10(&bytes));
    read_binary_seg(&parsed, budget)
}

#[test]
fn native_bits_cross_the_frame_boundary_with_exact_geometry_and_references() {
    let overlay = require(decode(fixture(), SEG, EXPLICIT_LE, ALLOWANCE));
    assert_eq!(overlay.sop_instance_uid, INSTANCE);
    assert_eq!(overlay.frame_of_reference_uid, FRAME_OF_REFERENCE);
    assert_eq!((overlay.rows, overlay.columns), (1, 3));
    let [first, second] = overlay.frames.as_slice() else {
        unreachable!("fixture declares two frames");
    };
    assert_eq!(first.labels, [2, 0, 2]);
    assert_eq!(second.labels, [0, 2, 0]);
    assert_eq!(first.segment_number, 2);
    assert_eq!(first.segment_source, FunctionalGroupSource::PerFrame(0));
    let [absent, present] = overlay.segments.as_slice() else {
        unreachable!("fixture declares two segments");
    };
    assert_eq!(absent.number, 1);
    assert_eq!(absent.recommended_cielab, None);
    assert_eq!(present.label, "synthetic foreground");
    assert_eq!(present.recommended_cielab, Some([65535, 32896, 32896]));
    assert_eq!(
        first
            .geometry
            .plane()
            .position_vector()
            .to_array()
            .map(f64::to_bits),
        [0.0_f64, 0.0, 10.0].map(f64::to_bits)
    );
    assert_eq!(
        second
            .geometry
            .plane()
            .position_vector()
            .to_array()
            .map(f64::to_bits),
        [0.0_f64, 0.0, 0.0].map(f64::to_bits)
    );
    let spacing = first.geometry.spacing().image_mm();
    assert_eq!(
        (spacing.row_mm().to_bits(), spacing.column_mm().to_bits()),
        (0.8_f64.to_bits(), 1.6_f64.to_bits())
    );
    assert_eq!(
        first.geometry.sources().position(),
        FunctionalGroupSource::PerFrame(0)
    );
    assert_eq!(
        first.geometry.sources().orientation(),
        FunctionalGroupSource::Shared
    );
    let Some(derived) = &first.derivation else {
        unreachable!("the first frame declares source images");
    };
    assert_eq!(derived.source, FunctionalGroupSource::PerFrame(0));
    let [multi, whole] = derived.references.as_slice() else {
        unreachable!("the first frame declares two source images");
    };
    assert_eq!(multi.sop_class_uid, CT);
    assert_eq!(multi.sop_instance_uid, "2.25.25103");
    assert_eq!(
        multi
            .frame_numbers
            .as_ref()
            .map(|values| values.iter().map(|n| n.get()).collect::<Vec<_>>()),
        Some(vec![7, 11]),
    );
    assert_eq!(whole.sop_instance_uid, "2.25.25104");
    assert_eq!(whole.frame_numbers, None);
    assert_eq!(second.derivation, None);
}

#[test]
fn native_word_carriers_preserve_lsb_order_in_both_endiannesses() {
    for syntax in [IMPLICIT_LE, EXPLICIT_LE, EXPLICIT_BE] {
        let mut object = fixture();
        value(&mut object, PIXEL_DATA, VR::OW, 0x0015u16.into());
        let overlay = require(decode(object, SEG, syntax, ALLOWANCE));
        let [first, second] = overlay.frames.as_slice() else {
            unreachable!("fixture declares two frames");
        };
        assert_eq!(first.labels, [2, 0, 2], "{syntax}");
        assert_eq!(second.labels, [0, 2, 0], "{syntax}");
    }
}

#[test]
fn rejects_nonpad_excess_and_short_payload_with_legal_unused_bits_ignored() {
    let mut short = fixture();
    value(&mut short, Tag(0x0028, 0x0011), VR::US, 9u16.into());
    assert_eq!(
        decode(short, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::PixelLength)
    );
    let mut excess = fixture();
    set_bytes(&mut excess, &[0x15, 0, 1, 0]);
    assert_eq!(
        decode(excess, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::PixelLength)
    );
    let mut unused = fixture();
    set_bytes(&mut unused, &[0xd5, 0xee, 0, 0]);
    let expected = require(decode(fixture(), SEG, EXPLICIT_LE, ALLOWANCE));
    assert_eq!(decode(unused, SEG, EXPLICIT_LE, ALLOWANCE), Ok(expected));
}

#[test]
fn names_refusals_for_types_frame_evidence_and_budget() {
    for (kind, error) in [
        ("FRACTIONAL", BinarySegError::Fractional),
        ("LABELMAP", BinarySegError::Labelmap),
        ("UNKNOWN", BinarySegError::SegmentationType),
    ] {
        let mut object = fixture();
        text(&mut object, Tag(0x0062, 0x0001), VR::CS, kind);
        assert_eq!(decode(object, SEG, EXPLICIT_LE, ALLOWANCE), Err(error));
    }
    let mut labelmap = fixture();
    text(&mut labelmap, Tag(0x0008, 0x0016), VR::UI, LABELMAP);
    assert_eq!(
        decode(labelmap, LABELMAP, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::Labelmap)
    );

    let mut absent_count = fixture();
    absent_count.remove_element(FRAMES);
    assert_eq!(
        decode(absent_count, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::Attribute(FRAMES))
    );
    let mut bad_count = fixture();
    text(&mut bad_count, FRAMES, VR::IS, "1");
    assert_eq!(
        decode(bad_count, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::Sequence(PER_FRAME))
    );

    let mut dangling = fixture();
    sequence(
        &mut dangling,
        PER_FRAME,
        vec![frame(3, "0\\0\\10", None), frame(2, "0\\0\\0", None)],
    );
    assert_eq!(
        decode(dangling, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::SegmentReference(0))
    );

    let mut bad_geometry = fixture();
    sequence(
        &mut bad_geometry,
        PER_FRAME,
        vec![frame(2, "0\\0", None), frame(2, "0\\0\\0", None)],
    );
    assert!(matches!(
        decode(bad_geometry, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::Geometry { frame: 0, .. })
    ));
    let mut bad_reference = fixture();
    sequence(
        &mut bad_reference,
        PER_FRAME,
        vec![
            frame(2, "0\\0\\10", Some(vec![source("2.25.25103", Some("0"))])),
            frame(2, "0\\0\\0", None),
        ],
    );
    assert_eq!(
        decode(bad_reference, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::Attribute(REFERENCE))
    );
    assert_eq!(
        decode(fixture(), SEG, EXPLICIT_LE, 1),
        Err(BinarySegError::Budget)
    );
}

#[test]
fn malformed_segment_records_refuse_and_empty_derivation_stays_present() {
    let segment_sequence = Tag(0x0062, 0x0002);
    let mut duplicate = fixture();
    sequence(
        &mut duplicate,
        segment_sequence,
        vec![segment(1, "first", None), segment(1, "duplicate", None)],
    );
    assert_eq!(
        decode(duplicate, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::SegmentNumbers)
    );
    let mut wrong_color = fixture();
    sequence(
        &mut wrong_color,
        segment_sequence,
        vec![
            segment(1, "first", None),
            segment(2, "second", Some(&[65535, 32896])),
        ],
    );
    assert_eq!(
        decode(wrong_color, SEG, EXPLICIT_LE, ALLOWANCE),
        Err(BinarySegError::Attribute(Tag(0x0062, 0x000d)))
    );

    let mut empty = fixture();
    sequence(
        &mut empty,
        PER_FRAME,
        vec![
            frame(2, "0\\0\\10", Some(vec![])),
            frame(2, "0\\0\\0", None),
        ],
    );
    let overlay = require(decode(empty, SEG, EXPLICIT_LE, ALLOWANCE));
    let [first, second] = overlay.frames.as_slice() else {
        unreachable!("fixture declares two frames");
    };
    let Some(derived) = &first.derivation else {
        unreachable!("derivation is present but empty in the first frame");
    };
    assert_eq!(derived.source, FunctionalGroupSource::PerFrame(0));
    assert!(derived.references.is_empty());
    assert_eq!(second.derivation, None);
}

fn source_geometry(
    position: &str,
    orientation: &str,
    spacing: &str,
    rows: u16,
    columns: u16,
) -> ocelli_dicom::FrameGeometry {
    use ocelli_dicom::{FrameGeometry, MetadataElement, MetadataSet, MultiframeMetadata};
    let mut metadata = MetadataSet::new();
    for (tag, vr, primitive) in [
        (
            Tag(0x0020, 0x0032),
            VR::DS,
            PrimitiveValue::Strs(position.split('\\').map(str::to_owned).collect()),
        ),
        (
            Tag(0x0020, 0x0037),
            VR::DS,
            PrimitiveValue::Strs(orientation.split('\\').map(str::to_owned).collect()),
        ),
        (
            Tag(0x0028, 0x0030),
            VR::DS,
            PrimitiveValue::Strs(spacing.split('\\').map(str::to_owned).collect()),
        ),
        (Tag(0x0028, 0x0010), VR::US, rows.into()),
        (Tag(0x0028, 0x0011), VR::US, columns.into()),
    ] {
        require(metadata.insert(tag, MetadataElement::from_primitive(vr, &primitive)));
    }
    require(FrameGeometry::derive(
        &require(MultiframeMetadata::new(&metadata)),
        0,
    ))
}

#[test]
fn source_identity_and_projected_geometry_are_independent() {
    use ocelli_dicom::{
        BinarySegRegistrationError as Refusal, BinarySegSourceFrame, resolve_binary_seg_sources,
    };
    let mut object = fixture();
    let mut shared = InMemDicomObject::new_empty();
    let mut orientation = InMemDicomObject::new_empty();
    // Oblique normal (sqrt(0.5), 0, sqrt(0.5)); position changes only
    // patient x so an erroneous patient-z comparison always agrees.
    let oblique = "0\\1\\0\\-0.7071067811865\\0\\0.7071067811865";
    text(&mut orientation, Tag(0x0020, 0x0037), VR::DS, oblique);
    sequence(&mut shared, Tag(0x0020, 0x9116), vec![orientation]);
    let mut measures = InMemDicomObject::new_empty();
    text(&mut measures, Tag(0x0028, 0x0030), VR::DS, "0.8\\1.6");
    sequence(&mut shared, Tag(0x0028, 0x9110), vec![measures]);
    sequence(&mut object, Tag(0x5200, 0x9229), vec![shared]);
    sequence(
        &mut object,
        PER_FRAME,
        vec![
            frame(2, "10\\0\\0", Some(vec![source("2.25.25103", Some("7"))])),
            frame(2, "0\\0\\0", Some(vec![source("2.25.25103", None)])),
        ],
    );
    let overlay = require(decode(object, SEG, EXPLICIT_LE, ALLOWANCE));
    let mut sources = Vec::new();
    for (position, number) in [("0\\0\\0", 11), ("10\\0\\0", 7), ("20\\0\\0", 12)] {
        let Some(frame_number) = std::num::NonZeroU32::new(number) else {
            unreachable!("synthetic source frames are one-based");
        };
        sources.push(BinarySegSourceFrame {
            sop_class_uid: CT,
            sop_instance_uid: "2.25.25103",
            frame_number,
            frame_of_reference_uid: FRAME_OF_REFERENCE,
            plane: source_geometry(position, oblique, "0.8\\1.6", 1, 3).plane(),
        });
    }
    let budget = 2 * size_of::<usize>();
    assert_eq!(
        resolve_binary_seg_sources(&overlay, &sources, budget),
        Ok(vec![1, 0])
    );
    assert_eq!(
        resolve_binary_seg_sources(&overlay, &sources, budget - 1),
        Err(Refusal::Budget)
    );

    // The wrong plane has the same patient z and could falsely match an
    // unnumbered sibling if the explicit frame identity were ignored.
    sources.swap(0, 1);
    if let [wrong, right, _] = sources.as_mut_slice() {
        std::mem::swap(&mut wrong.frame_number, &mut right.frame_number);
    }
    assert_eq!(
        resolve_binary_seg_sources(&overlay, &sources, budget),
        Err(Refusal::GeometryConflict(0))
    );
    if let [wrong, right, _] = sources.as_mut_slice() {
        std::mem::swap(&mut wrong.frame_number, &mut right.frame_number);
        wrong.frame_of_reference_uid = "2.25.25109";
    }
    assert_eq!(
        resolve_binary_seg_sources(&overlay, &sources, budget),
        Err(Refusal::FrameOfReference(0))
    );
    if let [wrong, _, _] = sources.as_mut_slice() {
        wrong.frame_of_reference_uid = FRAME_OF_REFERENCE;
        wrong.sop_class_uid = "1.2.840.10008.5.1.4.1.1.4";
    }
    assert_eq!(
        resolve_binary_seg_sources(&overlay, &sources, budget),
        Err(Refusal::SourceReference(0))
    );

    if let [explicit, sibling, extra] = sources.as_mut_slice() {
        explicit.sop_class_uid = CT;
        extra.plane = sibling.plane;
    }
    assert_eq!(
        resolve_binary_seg_sources(&overlay, &sources, budget),
        Err(Refusal::AmbiguousSource(1))
    );
    if let [_, _, extra] = sources.as_mut_slice() {
        extra.sop_instance_uid = "";
    }
    assert_eq!(
        resolve_binary_seg_sources(&overlay, &sources, budget),
        Err(Refusal::InvalidSourceIdentity(2))
    );
}

#[test]
fn acquired_registration_resamples_rectangular_grid_and_replacement_is_atomic() {
    use ocelli_dicom::{BinarySegSourceFrame, resolve_binary_seg_sources};
    use ocelli_seg::{RegisteredLabelError, RegisteredLabelPlane, compose_registered_labels};
    let mut object = fixture();
    text(&mut object, FRAMES, VR::IS, "1");
    value(&mut object, Tag(0x0028, 0x0010), VR::US, 2u16.into());
    let mut shared = InMemDicomObject::new_empty();
    let mut orientation = InMemDicomObject::new_empty();
    text(
        &mut orientation,
        Tag(0x0020, 0x0037),
        VR::DS,
        "1\\0\\0\\0\\1\\0",
    );
    sequence(&mut shared, Tag(0x0020, 0x9116), vec![orientation]);
    let mut measures = InMemDicomObject::new_empty();
    text(&mut measures, Tag(0x0028, 0x0030), VR::DS, "1.6\\0.8");
    sequence(&mut shared, Tag(0x0028, 0x9110), vec![measures]);
    sequence(&mut object, Tag(0x5200, 0x9229), vec![shared]);
    sequence(&mut object, PER_FRAME, vec![frame(1, "0.8\\0.4\\0", None)]);
    // SEG column 1 is set on both rows. The target's first row intersects
    // at normalized row -0.25, inside the first SEG pixel cell.
    set_bytes(&mut object, &[0x12, 0x00]);
    let overlay = require(decode(object, SEG, EXPLICIT_LE, ALLOWANCE));
    let Some(first_frame) = std::num::NonZeroU32::new(1) else {
        unreachable!("one is a valid source frame number");
    };
    let target = source_geometry("0\\0\\0", "1\\0\\0\\0\\1\\0", "0.8\\1.6", 2, 4);
    let omitted = source_geometry("0\\0\\5", "1\\0\\0\\0\\1\\0", "0.8\\1.6", 2, 4);
    let sources = [(target, "2.25.25103"), (omitted, "2.25.25104")].map(|(geometry, uid)| {
        BinarySegSourceFrame {
            sop_class_uid: CT,
            sop_instance_uid: uid,
            frame_number: first_frame,
            frame_of_reference_uid: FRAME_OF_REFERENCE,
            plane: geometry.plane(),
        }
    });
    assert_eq!(
        resolve_binary_seg_sources(&overlay, &sources, 64),
        Ok(vec![0])
    );
    let [frame] = overlay.frames.as_slice() else {
        unreachable!("fixture declares one mask");
    };
    let mask = RegisteredLabelPlane {
        width: u32::from(overlay.columns),
        height: u32::from(overlay.rows),
        indices: &frame.labels,
        world_to_index: frame.geometry.index_to_world().inverse(),
    };
    let duplicate = RegisteredLabelPlane { ..mask };
    let conflicting = RegisteredLabelPlane {
        indices: &[0, 2, 0, 0, 2, 0],
        ..mask
    };
    let planes = [mask, duplicate];
    let mut held = require(compose_registered_labels(
        4,
        2,
        target.index_to_world(),
        &planes,
        16,
    ));
    let expected = held.clone();
    assert_eq!(
        held.as_ref().map(|grid| grid.indices.as_slice()),
        Some(&[0, 1, 0, 0, 0, 1, 0, 0][..])
    );
    assert_eq!(
        compose_registered_labels(4, 2, target.index_to_world(), &planes, 15),
        Err(RegisteredLabelError::Budget)
    );
    assert_eq!(
        compose_registered_labels(4, 2, omitted.index_to_world(), &[], 0),
        Ok(None)
    );
    let [mask, _] = planes;
    let candidate =
        compose_registered_labels(4, 2, target.index_to_world(), &[mask, conflicting], 16);
    assert_eq!(candidate, Err(RegisteredLabelError::ConflictingLabels));
    if let Ok(candidate) = candidate {
        held = candidate;
    }
    assert_eq!(held, expected);
}
