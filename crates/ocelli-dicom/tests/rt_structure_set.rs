//! Synthetic RT Structure Set controls from PS3.3 C.8.8.5 and C.8.8.6.

use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue, Tag, VR};
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
use ocelli_dicom::{RtContourKind, RtStructureSetError, parse_part10, read_rt_structure_set};

const RT: &str = "1.2.840.10008.5.1.4.1.1.481.3";
const INSTANCE: &str = "2.25.25130";
const FRAME: &str = "2.25.25131";
const SECOND_FRAME: &str = "2.25.25132";
const RECTANGLE: &str = "0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0";

fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    assert!(
        result.is_ok(),
        "synthetic RT Structure Set control: {:?}",
        result.as_ref().err()
    );
    let Ok(value) = result else {
        unreachable!("asserted above")
    };
    value
}

fn text(object: &mut InMemDicomObject, element: u16, vr: VR, value: &str) {
    object.put(DataElement::new(
        Tag(0x3006, element),
        vr,
        PrimitiveValue::from(value),
    ));
}

fn seq(object: &mut InMemDicomObject, element: u16, items: Vec<InMemDicomObject>) {
    object.put(DataElement::new(
        Tag(0x3006, element),
        VR::SQ,
        DicomValue::new_sequence(items, Length::UNDEFINED),
    ));
}

fn roi(number: &str, frame: &str) -> InMemDicomObject {
    let mut item = InMemDicomObject::new_empty();
    text(&mut item, 0x22, VR::IS, number);
    text(&mut item, 0x24, VR::UI, frame);
    item
}

fn line(
    number: &str,
    count: &str,
    kind: &str,
    points: &str,
    colour: Option<&str>,
) -> InMemDicomObject {
    let mut contour = InMemDicomObject::new_empty();
    text(&mut contour, 0x42, VR::CS, kind);
    text(&mut contour, 0x46, VR::IS, count);
    text(&mut contour, 0x50, VR::DS, points);
    let mut item = InMemDicomObject::new_empty();
    text(&mut item, 0x84, VR::IS, number);
    if let Some(colour) = colour {
        text(&mut item, 0x2a, VR::IS, colour);
    }
    seq(&mut item, 0x40, vec![contour]);
    item
}

fn part10(
    definitions: Vec<InMemDicomObject>,
    contours: Vec<InMemDicomObject>,
) -> ocelli_dicom::ParsedDicom {
    let mut object = InMemDicomObject::new_empty();
    for (tag, uid) in [(Tag(8, 0x16), RT), (Tag(8, 0x18), INSTANCE)] {
        object.put(DataElement::new(tag, VR::UI, PrimitiveValue::from(uid)));
    }
    seq(&mut object, 0x20, definitions);
    seq(&mut object, 0x39, contours);
    let file = must(
        object.with_meta(
            FileMetaTableBuilder::new()
                .transfer_syntax("1.2.840.10008.1.2.1")
                .media_storage_sop_class_uid(RT)
                .media_storage_sop_instance_uid(INSTANCE)
                .implementation_class_uid("2.25.251"),
        ),
    );
    let mut bytes = Vec::new();
    must(file.write_all(&mut bytes));
    must(parse_part10(&bytes))
}

#[test]
fn keeps_roi_frame_patient_coordinates_and_colour_even_when_sequences_are_reordered() {
    let file = part10(
        vec![roi("31", SECOND_FRAME), roi("7", FRAME)],
        vec![
            line("7", "4", "CLOSED_PLANAR", RECTANGLE, Some("255\\0\\160")),
            line("31", "1", "POINT", "1\\2\\-3", None),
        ],
    );
    let model = must(read_rt_structure_set(&file, 4096));
    assert_eq!(model.sop_instance_uid, INSTANCE);
    assert!(matches!(model.rois.as_slice(), [_, _]));
    let [first, second] = model.rois.as_slice() else {
        unreachable!("two ROI records")
    };
    assert_eq!(
        (first.number, first.frame_of_reference_uid.as_str()),
        (7, FRAME)
    );
    assert_eq!(first.display_rgb, Some([255, 0, 160]));
    assert!(matches!(first.contours.as_slice(), [_]));
    let [rectangle] = first.contours.as_slice() else {
        unreachable!("one closed ring")
    };
    assert_eq!(rectangle.kind, RtContourKind::ClosedPlanar);
    assert_eq!(
        rectangle.patient_points,
        [
            [0.0, 0.0, 0.0],
            [3.2, 0.0, 0.0],
            [3.2, 1.6, 0.0],
            [0.0, 1.6, 0.0]
        ]
    );
    assert_eq!(
        (second.number, second.frame_of_reference_uid.as_str()),
        (31, SECOND_FRAME)
    );
    assert_eq!(second.display_rgb, None);
    assert!(matches!(second.contours.as_slice(), [_]));
    let [point] = second.contours.as_slice() else {
        unreachable!("one point")
    };
    assert_eq!(point.kind, RtContourKind::Point);
    assert_eq!(point.patient_points, [[1.0, 2.0, -3.0]]);
    let bytes = model.retained_bytes();
    assert_eq!(
        read_rt_structure_set(&file, bytes - 1),
        Err(RtStructureSetError::Budget)
    );
}

#[test]
fn refuses_undeclared_and_repeated_roi_associations_and_wrong_count_or_type() {
    for (definitions, contours, expected) in [
        (
            vec![roi("7", FRAME)],
            vec![line("8", "4", "CLOSED_PLANAR", RECTANGLE, None)],
            RtStructureSetError::RoiReference,
        ),
        (
            vec![roi("7", FRAME), roi("7", SECOND_FRAME)],
            vec![line("7", "4", "CLOSED_PLANAR", RECTANGLE, None)],
            RtStructureSetError::RoiReference,
        ),
        (
            vec![roi("7", FRAME)],
            vec![line("7", "5", "CLOSED_PLANAR", RECTANGLE, None)],
            RtStructureSetError::PointCount,
        ),
        (
            vec![roi("7", FRAME)],
            vec![line("7", "4", "CLOSEDPLANAR_XOR", RECTANGLE, None)],
            RtStructureSetError::ContourType,
        ),
    ] {
        assert_eq!(
            read_rt_structure_set(&part10(definitions, contours), 4096),
            Err(expected)
        );
    }
}

#[test]
fn closed_rings_require_distinct_vertices_without_reordering_them() {
    let ring = |count, points| {
        part10(
            vec![roi("7", FRAME)],
            vec![line("7", count, "CLOSED_PLANAR", points, None)],
        )
    };
    let distinct = ring("5", "0\\0\\0\\1.6\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0");
    let model = must(read_rt_structure_set(&distinct, 4096));
    let [roi] = model.rois.as_slice() else {
        unreachable!("one ROI")
    };
    let [path] = roi.contours.as_slice() else {
        unreachable!("one ring")
    };
    assert_eq!(
        path.patient_points,
        [
            [0.0, 0.0, 0.0],
            [1.6, 0.0, 0.0],
            [3.2, 0.0, 0.0],
            [3.2, 1.6, 0.0],
            [0.0, 1.6, 0.0]
        ]
    );
    let mut limits = model.retained_bytes()..4096;
    let peak = limits.find(|space| read_rt_structure_set(&distinct, *space).is_ok());
    let Some(peak) = peak else {
        unreachable!("the ring was admitted above")
    };
    assert!(peak > model.retained_bytes() + 5 * size_of::<&[f64; 3]>());
    assert_eq!(must(read_rt_structure_set(&distinct, peak)), model);
    assert_eq!(
        read_rt_structure_set(&distinct, peak - 1),
        Err(RtStructureSetError::Budget)
    );
    for points in [
        "0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0\\-0\\0\\0",
        "0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\3.2\\0\\0\\0\\1.6\\0",
        "0\\0\\0\\-0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0",
    ] {
        assert_eq!(
            read_rt_structure_set(&ring("5", points), 4096),
            Err(RtStructureSetError::RepeatedVertex)
        );
    }
    let nonplanar_identical_xy = ring(
        "5",
        "0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\3.2\\1.6\\1\\0\\1.6\\0",
    );
    assert_eq!(
        read_rt_structure_set(&nonplanar_identical_xy, 4096),
        Err(RtStructureSetError::ContourPlane)
    );
}

#[test]
fn closed_rings_refuse_reversal_at_adjacent_edges_including_the_seam() {
    let read_ring = |points| {
        let file = part10(
            vec![roi("7", FRAME)],
            vec![line("7", "5", "CLOSED_PLANAR", points, None)],
        );
        read_rt_structure_set(&file, 4096)
    };
    for points in [
        "0\\0\\0\\3\\0\\0\\1\\0\\0\\3\\2\\0\\0\\2\\0",
        "0\\0\\0\\0\\3\\0\\0\\1\\0\\2\\3\\0\\2\\0\\0",
        "0\\0\\0\\0\\0\\3\\0\\0\\1\\2\\0\\3\\2\\0\\0",
        "3\\0\\0\\1\\0\\0\\3\\2\\0\\0\\2\\0\\0\\0\\0",
        "0\\0\\0\\3\\3\\3\\1\\1\\1\\3\\5\\3\\0\\2\\0",
    ] {
        assert_eq!(read_ring(points), Err(RtStructureSetError::AdjacentOverlap));
    }
    // The angled edge turns back across x but leaves the previous segment.
    // The other polygon has a straight continuing edge along patient z.
    for points in [
        "0\\0\\0\\3\\0\\0\\1\\.001\\0\\3\\2\\0\\0\\2\\0",
        "0\\0\\0\\0\\0\\1\\0\\0\\3\\2\\0\\3\\2\\0\\0",
        "0\\0\\0\\3\\3\\3\\1\\1.001\\1\\3\\5\\3\\0\\2\\0",
    ] {
        must(read_ring(points));
    }
}

#[test]
fn closed_ring_rejects_nonincident_crossing_and_contact_on_an_oblique_plane() {
    let read_ring = |count, points| {
        let file = part10(
            vec![roi("7", FRAME)],
            vec![line("7", count, "CLOSED_PLANAR", points, None)],
        );
        read_rt_structure_set(&file, 4096)
    };
    // These coordinates all lie on x=z. Distinct nonadjacent vertices
    // can cross or touch even when every local pair turns normally.
    for (count, points) in [
        ("4", "0\\0\\0\\3\\3\\3\\0\\3\\0\\3\\0\\3"),
        ("5", "0\\0\\0\\4\\0\\4\\4\\4\\4\\2\\0\\2\\0\\4\\0"),
        ("6", "0\\0\\0\\0\\4\\0\\4\\4\\4\\0\\3\\0\\0\\1\\0\\4\\0\\4"),
    ] {
        assert_eq!(
            read_ring(count, points),
            Err(RtStructureSetError::RingTopology)
        );
    }
    // The inward point is close to the bottom edge and strictly above it.
    // An exact vertical side and matching event coordinates stay valid.
    must(read_ring(
        "5",
        "0\\0\\0\\4\\0\\4\\4\\4\\4\\2\\.00000000001\\2\\0\\4\\0",
    ));
}
