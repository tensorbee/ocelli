//! Synthetic PS3.3 C.8.23 and C.27 Surface Segmentation Part 10 fixtures.

use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue, Tag, VR};
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
use ocelli_dicom::{
    NormalizedOverlay, OverlayPart10, OverlayPart10Error, SurfacePresentation, SurfaceSegError,
    SurfaceSegmentation, parse_part10, read_surface_segmentation,
};

const CLASS: &str = "1.2.840.10008.5.1.4.1.1.66.5";
const INSTANCE: &str = "2.25.2516601";
const FRAME: &str = "2.25.2516602";
const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";
const EXPLICIT_BE: &str = "1.2.840.10008.1.2.2";
const IMPLICIT_LE: &str = "1.2.840.10008.1.2";
const POINT_VALUES: [f32; 12] = [0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 4.0, 4.0, 6.0, 4.0, 1.0];

fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    assert!(
        result.is_ok(),
        "synthetic Surface Segmentation: {:?}",
        result.as_ref().err()
    );
    let Ok(value) = result else {
        unreachable!("asserted above")
    };
    value
}

fn value(o: &mut InMemDicomObject, tag: Tag, vr: VR, v: PrimitiveValue) {
    o.put(DataElement::new(tag, vr, v));
}

fn seq(o: &mut InMemDicomObject, tag: Tag, items: Vec<InMemDicomObject>) {
    o.put(DataElement::new(
        tag,
        VR::SQ,
        DicomValue::new_sequence(items, Length::UNDEFINED),
    ));
}

fn segment(number: u16, refs: &[u32]) -> InMemDicomObject {
    let mut segment = InMemDicomObject::new_empty();
    value(&mut segment, Tag(0x0062, 4), VR::US, number.into());
    value(
        &mut segment,
        Tag(0x0066, 0x2a),
        VR::UL,
        u32::try_from(refs.len()).unwrap_or(0).into(),
    );
    let items = refs
        .iter()
        .map(|&number| {
            let mut item = InMemDicomObject::new_empty();
            value(&mut item, Tag(0x0066, 0x2c), VR::UL, number.into());
            item
        })
        .collect();
    seq(&mut segment, Tag(0x0066, 0x2b), items);
    segment
}

fn primitive_list(indices: &[u32]) -> InMemDicomObject {
    let mut primitives = InMemDicomObject::new_empty();
    value(
        &mut primitives,
        Tag(0x0066, 0x41),
        VR::OL,
        PrimitiveValue::U32(indices.to_vec().into()),
    );
    primitives
}

fn primitive_series(element: u16, indices: &[u32]) -> InMemDicomObject {
    let mut primitives = InMemDicomObject::new_empty();
    let mut item = InMemDicomObject::new_empty();
    value(
        &mut item,
        Tag(0x0066, 0x40),
        VR::OL,
        PrimitiveValue::U32(indices.to_vec().into()),
    );
    seq(&mut primitives, Tag(0x0066, element), vec![item]);
    primitives
}

fn surface(number: u32, points: &[f32], primitives: InMemDicomObject) -> InMemDicomObject {
    let mut surface = InMemDicomObject::new_empty();
    value(&mut surface, Tag(0x0066, 3), VR::UL, number.into());
    value(&mut surface, Tag(0x0062, 0x0c), VR::US, 40_000_u16.into());
    value(
        &mut surface,
        Tag(0x0062, 0x0d),
        VR::US,
        PrimitiveValue::U16(vec![65535, 32896, 32896].into()),
    );
    value(&mut surface, Tag(0x0066, 0x0c), VR::FL, 0.75_f32.into());
    value(
        &mut surface,
        Tag(0x0066, 0x0d),
        VR::CS,
        PrimitiveValue::from("SURFACE"),
    );
    let mut xyz = InMemDicomObject::new_empty();
    value(
        &mut xyz,
        Tag(0x0066, 0x15),
        VR::UL,
        u32::try_from(points.len() / 3).unwrap_or(0).into(),
    );
    value(
        &mut xyz,
        Tag(0x0066, 0x16),
        VR::OF,
        PrimitiveValue::F32(points.to_vec().into()),
    );
    seq(&mut surface, Tag(0x0066, 0x11), vec![xyz]);
    seq(&mut surface, Tag(0x0066, 0x13), vec![primitives]);
    surface
}

fn part10_bytes(
    syntax: &str,
    surfaces: Vec<InMemDicomObject>,
    segments: Vec<InMemDicomObject>,
) -> Vec<u8> {
    let mut object = InMemDicomObject::new_empty();
    for (tag, uid) in [
        (Tag(8, 0x16), CLASS),
        (Tag(8, 0x18), INSTANCE),
        (Tag(0x20, 0x52), FRAME),
    ] {
        value(&mut object, tag, VR::UI, PrimitiveValue::from(uid));
    }
    value(
        &mut object,
        Tag(0x0066, 1),
        VR::UL,
        u32::try_from(surfaces.len()).unwrap_or(0).into(),
    );
    seq(&mut object, Tag(0x0062, 2), segments);
    seq(&mut object, Tag(0x0066, 2), surfaces);
    let file = must(
        object.with_meta(
            FileMetaTableBuilder::new()
                .transfer_syntax(syntax)
                .media_storage_sop_class_uid(CLASS)
                .media_storage_sop_instance_uid(INSTANCE)
                .implementation_class_uid("2.25.251"),
        ),
    );
    let mut bytes = Vec::new();
    must(file.write_all(&mut bytes));
    bytes
}

fn part10(
    syntax: &str,
    surfaces: Vec<InMemDicomObject>,
    segments: Vec<InMemDicomObject>,
) -> ocelli_dicom::ParsedDicom {
    must(parse_part10(&part10_bytes(syntax, surfaces, segments)))
}

#[test]
fn native_byte_order_and_three_primitive_forms_preserve_nonplanar_mesh_identity() {
    for syntax in [IMPLICIT_LE, EXPLICIT_LE, EXPLICIT_BE] {
        let bytes = part10_bytes(
            syntax,
            vec![
                surface(1, &POINT_VALUES, primitive_list(&[1, 2, 3])),
                surface(2, &POINT_VALUES, primitive_series(0x26, &[1, 2, 3, 4])),
                surface(3, &POINT_VALUES, primitive_series(0x27, &[1, 2, 3, 4])),
            ],
            vec![segment(1, &[2, 3]), segment(2, &[1])],
        );
        // Explicit Part 10 uses a 32-bit byte length and preserves the
        // dataset byte order on OF/OL. Check the delivery bytes independently.
        let (points, indices): (&[u8], &[u8]) = if syntax == EXPLICIT_BE {
            (
                &[0, 0x66, 0, 0x16, b'O', b'F', 0, 0, 0, 0, 0, 48],
                &[
                    0, 0x66, 0, 0x41, b'O', b'L', 0, 0, 0, 0, 0, 12, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0,
                    0, 3,
                ],
            )
        } else if syntax == EXPLICIT_LE {
            (
                &[0x66, 0, 0x16, 0, b'O', b'F', 0, 0, 48, 0, 0, 0],
                &[
                    0x66, 0, 0x41, 0, b'O', b'L', 0, 0, 12, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0,
                    0, 0,
                ],
            )
        } else {
            (
                &[0x66, 0, 0x16, 0, 48, 0, 0, 0],
                &[
                    0x66, 0, 0x41, 0, 12, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0,
                ],
            )
        };
        let point_data: Vec<u8> = POINT_VALUES
            .iter()
            .flat_map(|value| {
                if syntax == EXPLICIT_BE {
                    value.to_be_bytes()
                } else {
                    value.to_le_bytes()
                }
            })
            .collect();
        let points = [points, point_data.as_slice()].concat();
        assert!(bytes.windows(points.len()).any(|window| window == points));
        assert!(bytes.windows(indices.len()).any(|window| window == indices));
        let parsed = must(parse_part10(&bytes));
        let actual = must(read_surface_segmentation(&parsed, 4096));
        assert_eq!(actual.frame_of_reference_uid.as_deref(), Some(FRAME));
        assert_eq!(actual.sop_instance_uid, INSTANCE);
        let [list, strip, fan] = actual.surfaces.as_slice() else {
            unreachable!("three fixture surfaces")
        };
        assert_eq!(
            (
                list.number,
                list.segment_number,
                strip.segment_number,
                fan.segment_number
            ),
            (1, 2, 1, 1)
        );
        assert_eq!(
            list.vertices,
            [
                ocelli_core::Pt::new(0.0, 0.0, 0.0),
                ocelli_core::Pt::new(4.0, 0.0, 0.0),
                ocelli_core::Pt::new(0.0, 4.0, 4.0),
                ocelli_core::Pt::new(6.0, 4.0, 1.0),
            ]
        );
        assert_eq!(list.triangles, [[0, 1, 2]]);
        assert_eq!(
            list.drawable_bounds.max,
            ocelli_core::Pt::new(4.0, 4.0, 4.0)
        );
        assert_eq!(
            strip.drawable_bounds.max,
            ocelli_core::Pt::new(6.0, 4.0, 4.0)
        );
        assert_eq!(strip.triangles, [[0, 1, 2], [2, 1, 3]]);
        assert_eq!(fan.triangles, [[0, 1, 2], [0, 2, 3]]);
        assert_eq!(list.presentation, SurfacePresentation::Solid);
        assert_eq!(list.opacity.to_bits(), 0.75_f32.to_bits());
        assert_eq!(list.recommended_cielab, [65535, 32896, 32896]);
        let charge = actual.retained_bytes();
        assert_eq!(must(read_surface_segmentation(&parsed, charge)), actual);
        assert_eq!(
            read_surface_segmentation(&parsed, charge - 1),
            Err(SurfaceSegError::Budget)
        );
        // Six root fields, fourteen segment/link entries, and three
        // mesh subtrees with thirteen, fifteen and fifteen entries.
        compare_borrowed(&bytes, &actual, 63);
    }
}

fn compare_borrowed(bytes: &[u8], expected: &SurfaceSegmentation, descriptors: usize) {
    // Each descriptor holds a Tag, a VR and three u32 positions, with
    // alignment padding. The 65,536 possible Segment Numbers occupy 8 KiB.
    const DESCRIPTOR_BYTES: usize = 20;
    const SEGMENT_BITMAP_BYTES: usize = 8192;
    let read = |available| must(OverlayPart10::new(bytes)).read_overlay(available);
    let peak = descriptors * DESCRIPTOR_BYTES + SEGMENT_BITMAP_BYTES + expected.retained_bytes();
    let NormalizedOverlay::Surface(model) = must(read(peak)) else {
        unreachable!("Surface fixture did not produce a mesh");
    };
    assert_eq!(&model, expected);
    assert!(matches!(
        read(peak - 1),
        Err(OverlayPart10Error::Surface(SurfaceSegError::Budget)),
    ));
}

#[test]
fn a_long_triangle_can_reference_point_65537() {
    let mut coordinates = Vec::new();
    for i in 0_u16..=u16::MAX {
        coordinates.extend([f32::from(i), 0.0, 0.0]);
    }
    coordinates.extend([0.0, 4.0, 4.0]);
    let bytes = part10_bytes(
        EXPLICIT_LE,
        vec![surface(1, &coordinates, primitive_list(&[1, 3, 65_537]))],
        vec![segment(1, &[1])],
    );
    let file = must(parse_part10(&bytes));
    let mesh = must(read_surface_segmentation(&file, 2 * 1024 * 1024));
    // Six root fields, six entries for the segment and its link, and
    // thirteen for the mesh and its triangle list.
    compare_borrowed(&bytes, &mesh, 25);
    let [one] = mesh.surfaces.as_slice() else {
        unreachable!("one surface")
    };
    assert_eq!(one.triangles, [[0, 2, 65_536]]);
    assert_eq!(one.drawable_bounds.max, ocelli_core::Pt::new(2.0, 4.0, 4.0));
}

#[test]
fn refuses_wrong_geometry_and_ambiguous_surface_ownership() {
    for (indices, expected) in [
        (&[1, 0, 3][..], SurfaceSegError::PointIndex),
        (&[1, 5, 3][..], SurfaceSegError::PointIndex),
        (&[1, 2][..], SurfaceSegError::Primitive),
        (&[1, 1, 2][..], SurfaceSegError::EmptyGeometry),
    ] {
        let file = part10(
            EXPLICIT_LE,
            vec![surface(1, &POINT_VALUES, primitive_list(indices))],
            vec![segment(1, &[1])],
        );
        assert_eq!(read_surface_segmentation(&file, 4096), Err(expected));
    }
    let file = part10(
        EXPLICIT_LE,
        vec![surface(1, &POINT_VALUES, primitive_list(&[1, 2, 3]))],
        vec![segment(1, &[1]), segment(2, &[1])],
    );
    assert_eq!(
        read_surface_segmentation(&file, 4096),
        Err(SurfaceSegError::SegmentReference)
    );
    let mut not_finite = POINT_VALUES;
    if let Some(coord) = not_finite.get_mut(8) {
        *coord = f32::INFINITY;
    }
    let file = part10(
        EXPLICIT_LE,
        vec![surface(1, &not_finite, primitive_list(&[1, 2, 3]))],
        vec![segment(1, &[1])],
    );
    assert_eq!(
        read_surface_segmentation(&file, 4096),
        Err(SurfaceSegError::PointCoordinates)
    );
}
