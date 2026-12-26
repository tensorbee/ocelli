//! Synthetic metadata fixtures, PS3.3 C.7.6.16, C.7.6.17.3, C.8.12.6 and C.8.12.14.
//! No DICOM files or patient attributes are stored in the repository.

use dicom_core::{
    DataElement, DicomValue, Length, PrimitiveValue, Tag, VR, value::PixelFragmentSequence,
};
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
use ocelli_dicom::{SlideFocalPlane, SlidePyramidError, SlideTile, discover_slide_pyramid};

const WSI: &str = "1.2.840.10008.5.1.4.1.1.77.1.6";
const LE: &str = "1.2.840.10008.1.2.1";
const IMPLICIT: &str = "1.2.840.10008.1.2";
const JPEG2000: &str = "1.2.840.10008.1.2.4.90";

fn value(object: &mut InMemDicomObject, tag: (u16, u16), vr: VR, value: impl Into<PrimitiveValue>) {
    object.put(DataElement::new(Tag(tag.0, tag.1), vr, value.into()));
}

fn seq(object: &mut InMemDicomObject, tag: (u16, u16), items: Vec<InMemDicomObject>) {
    object.put(DataElement::new(
        Tag(tag.0, tag.1),
        VR::SQ,
        DicomValue::new_sequence(items, Length::UNDEFINED),
    ));
}

fn measures(spacing: &str) -> InMemDicomObject {
    let mut item = InMemDicomObject::new_empty();
    value(&mut item, (0x0028, 0x0030), VR::DS, spacing);
    value(&mut item, (0x0018, 0x0088), VR::DS, "0.003");
    item
}

fn put_spacing(group: &mut InMemDicomObject, spacing: &str) {
    seq(group, (0x0028, 0x9110), vec![measures(spacing)]);
}

fn volume(
    instance: &str,
    matrix: [u32; 2],
    size: [u16; 2],
    spacing: &str,
    frame_count: &str,
    paths: &[&str],
) -> InMemDicomObject {
    let mut object = InMemDicomObject::new_empty();
    for (tag, uid) in [
        ((0x0008, 0x0016), WSI),
        ((0x0008, 0x0018), instance),
        ((0x0008, 0x0019), "2.25.14301"),
        ((0x0020, 0x000d), "2.25.14302"),
        ((0x0020, 0x000e), "2.25.14303"),
        ((0x0020, 0x0052), "2.25.14304"),
    ] {
        value(&mut object, tag, VR::UI, uid);
    }
    value(
        &mut object,
        (8, 8),
        VR::CS,
        "ORIGINAL\\PRIMARY\\VOLUME\\NONE",
    );
    value(&mut object, (0x28, 8), VR::IS, frame_count);
    value(&mut object, (0x28, 0x10), VR::US, size[1]);
    value(&mut object, (0x28, 0x11), VR::US, size[0]);
    value(&mut object, (0x48, 6), VR::UL, matrix[0]);
    value(&mut object, (0x48, 7), VR::UL, matrix[1]);
    value(&mut object, (0x48, 0x102), VR::DS, "1\\0\\0\\0\\1\\0");
    let mut origin = InMemDicomObject::new_empty();
    value(&mut origin, (0x40, 0x72a), VR::DS, "0.5");
    value(&mut origin, (0x40, 0x73a), VR::DS, "1.5");
    seq(&mut object, (0x48, 8), vec![origin]);
    let mut shared = InMemDicomObject::new_empty();
    put_spacing(&mut shared, spacing);
    seq(&mut object, (0x5200, 0x9229), vec![shared]);
    let optical = paths
        .iter()
        .map(|&id| {
            let mut path = InMemDicomObject::new_empty();
            value(&mut path, (0x48, 0x106), VR::SH, id);
            path
        })
        .collect();
    seq(&mut object, (0x48, 0x105), optical);
    object
}

fn full(object: &mut InMemDicomObject, planes: u32, paths: u32) {
    value(object, (0x20, 0x9311), VR::CS, "TILED_FULL");
    value(object, (0x48, 0x303), VR::UL, planes);
    value(object, (0x48, 0x302), VR::UL, paths);
}

fn part(object: &mut InMemDicomObject, number: u16, offset: u32) {
    value(object, (0x20, 0x9161), VR::UI, "2.25.14305");
    value(object, (0x20, 0x0242), VR::UI, "2.25.14306");
    value(object, (0x20, 0x9162), VR::US, number);
    value(object, (0x20, 0x9163), VR::US, 3u16);
    value(object, (0x20, 0x9228), VR::UL, offset);
}

fn frame(column: i32, row: i32, path: &str, z: &str) -> InMemDicomObject {
    let mut group = InMemDicomObject::new_empty();
    let mut position = InMemDicomObject::new_empty();
    value(&mut position, (0x48, 0x21e), VR::SL, column);
    value(&mut position, (0x48, 0x21f), VR::SL, row);
    value(
        &mut position,
        (0x40, 0x72a),
        VR::DS,
        format!("{:.3}", 0.5 + f64::from(column - 1) * 0.001),
    );
    value(
        &mut position,
        (0x40, 0x73a),
        VR::DS,
        format!("{:.3}", 1.5 + f64::from(row - 1) * 0.002),
    );
    value(&mut position, (0x40, 0x74a), VR::DS, z);
    seq(&mut group, (0x48, 0x21a), vec![position]);
    let mut optical = InMemDicomObject::new_empty();
    value(&mut optical, (0x48, 0x106), VR::SH, path);
    seq(&mut group, (0x48, 0x207), vec![optical]);
    group
}

fn bytes(object: InMemDicomObject, syntax: &str) -> Vec<u8> {
    let file = object.with_meta(
        FileMetaTableBuilder::new()
            .transfer_syntax(syntax)
            .implementation_class_uid("2.25.14300"),
    );
    assert!(
        file.is_ok(),
        "synthetic file metadata: {:?}",
        file.as_ref().err()
    );
    let Ok(file) = file else { unreachable!() };
    let mut bytes = Vec::new();
    let write = file.write_all(&mut bytes);
    assert!(
        write.is_ok(),
        "synthetic Part 10 serialization: {:?}",
        write.err()
    );
    bytes
}

type FixtureResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn discovers_nonuniform_sampling_without_using_auxiliary_images_or_compression() -> FixtureResult {
    let mut fine = volume("2.25.14310", [5, 3], [2, 2], "0.002\\0.001", "6", &["fine"]);
    full(&mut fine, 1, 1);
    let mut coarse = volume(
        "2.25.14311",
        [2, 2],
        [2, 1],
        "0.005\\0.003",
        "1",
        &["coarse"],
    );
    seq(
        &mut coarse,
        (0x5200, 0x9230),
        vec![frame(1, 2, "coarse", "0")],
    );
    // A structurally encapsulated opaque payload. Its contents are
    // intentionally not a codestream so a decoder would refuse this fixture.
    coarse.put(DataElement::new(
        Tag(0x7fe0, 0x0010),
        VR::OB,
        DicomValue::PixelSequence(PixelFragmentSequence::new_fragments(vec![vec![0u8, 1]])),
    ));
    let mut auxiliary = volume("2.25.14312", [1, 1], [1, 1], "0.5\\0.5", "1", &["preview"]);
    value(
        &mut auxiliary,
        (8, 8),
        VR::CS,
        "DERIVED\\PRIMARY\\THUMBNAIL\\RESAMPLED",
    );
    let fine = bytes(fine, IMPLICIT);
    let coarse = bytes(coarse, JPEG2000);
    let auxiliary = bytes(auxiliary, LE);
    let pyramid = discover_slide_pyramid(&[&auxiliary, &coarse, &fine])?;
    assert_eq!(pyramid.identity.pyramid_uid.as_deref(), Some("2.25.14301"));
    let [fine, coarse] = pyramid.levels.as_slice() else {
        return Err("expected two levels".into());
    };
    let fine_source = fine.instances.first().ok_or("expected fine source")?;
    let coarse_source = coarse.instances.first().ok_or("expected coarse source")?;
    assert_eq!(fine.size, [5, 3]);
    assert_eq!(
        fine.spacing_mm.map(f64::to_bits),
        [0.001_f64, 0.002].map(f64::to_bits)
    );
    assert_eq!(
        fine.origin.map(f64::to_bits),
        [0.5_f64, 1.5, 0.0].map(f64::to_bits)
    );
    assert_eq!(
        fine.downsample.map(f64::to_bits),
        [1.0_f64, 1.0].map(f64::to_bits)
    );
    assert_eq!(
        coarse.downsample.map(f64::to_bits),
        [3.0_f64, 2.5].map(f64::to_bits)
    );
    assert_eq!(fine_source.transfer_syntax_uid(), IMPLICIT);
    assert_eq!(coarse_source.transfer_syntax_uid(), JPEG2000);
    assert_eq!(coarse_source.tile(1).ok_or("sparse frame")?.origin, [0, 1]);
    assert!(matches!(
        discover_slide_pyramid(&[&auxiliary]),
        Err(SlidePyramidError::Empty)
    ));
    Ok(())
}

#[test]
fn locates_dense_sop_frames_across_a_missing_concatenation_part() -> FixtureResult {
    let mut a = volume(
        "2.25.14320",
        [5, 3],
        [2, 2],
        "0.002\\0.001",
        "6",
        &["zeta", "alpha"],
    );
    let mut b = volume(
        "2.25.14322",
        [5, 3],
        [2, 2],
        "0.002\\0.001",
        "12",
        &["zeta", "alpha"],
    );
    full(&mut a, 2, 2);
    full(&mut b, 2, 2);
    part(&mut a, 1, 0);
    part(&mut b, 3, 12);
    let a = bytes(a, LE);
    let b = bytes(b, LE);
    let pyramid = discover_slide_pyramid(&[&b, &a])?;
    let layer = pyramid.levels.first().ok_or("expected discovered record")?;
    let [first, last] = layer.instances.as_slice() else {
        return Err("expected two supplied concatenation parts".into());
    };
    assert_eq!(first.instance_uid(), "2.25.14320");
    assert_eq!(first.matrix_source_uid(), "2.25.14306");
    assert_eq!(first.tile(4).ok_or("next row")?.origin, [0, 2]);
    assert_eq!(
        first.tile(6),
        Some(SlideTile {
            origin: [4, 2],
            size: [1, 1],
            optical_path: "zeta",
            focal_plane: SlideFocalPlane::Ordinal(0),
        })
    );
    assert_eq!(last.instance_uid(), "2.25.14322");
    assert_eq!(last.matrix_source_uid(), "2.25.14306");
    assert_eq!(
        last.tile(1),
        Some(SlideTile {
            origin: [0, 0],
            size: [2, 2],
            optical_path: "alpha",
            focal_plane: SlideFocalPlane::Ordinal(0),
        })
    );
    assert_eq!(
        last.tile(7).ok_or("next focal plane")?.focal_plane,
        SlideFocalPlane::Ordinal(1)
    );
    assert_eq!(
        layer
            .instances
            .iter()
            .map(|item| item.frame_count())
            .sum::<u32>(),
        18
    );
    assert!(first.tile(7).is_none());
    assert!(last.tile(0).is_none());
    assert!(last.tile(13).is_none());
    Ok(())
}

#[test]
fn sparse_frame_addresses_keep_input_order_paths_and_focal_positions() -> FixtureResult {
    let mut a = volume(
        "2.25.14330",
        [5, 5],
        [2, 2],
        "0.002\\0.001",
        "3",
        &["A", "B"],
    );
    value(&mut a, (0x20, 0x9311), VR::CS, "TILED_SPARSE");
    seq(
        &mut a,
        (0x5200, 0x9230),
        vec![
            frame(5, 5, "B", "-7.5"),
            frame(1, 1, "A", "0.0000005"),
            frame(1, 1, "A", "0"),
        ],
    );
    let mut b = volume("2.25.14331", [5, 5], [3, 1], "0.002\\0.001", "1", &["B"]);
    seq(&mut b, (0x5200, 0x9230), vec![frame(1, 1, "B", "0")]);
    let a = bytes(a, LE);
    let b = bytes(b, LE);
    let result = discover_slide_pyramid(&[&b, &a])?;
    let layer = result.levels.first().ok_or("expected discovered record")?;
    let a = layer
        .instances
        .first()
        .ok_or("expected discovered record")?;
    assert_eq!(a.visible_frames([0, 0, 1, 1], "A", 0.0, 0.0, 2)?, [3]);
    assert_eq!(
        a.visible_frames([0, 0, 1, 1], "A", 0.000_000_5, 0.0, 2)?,
        [2]
    );
    let b = layer.instances.get(1).ok_or("expected discovered record")?;
    assert_eq!(
        a.tile(1),
        Some(SlideTile {
            origin: [4, 4],
            size: [1, 1],
            optical_path: "B",
            focal_plane: SlideFocalPlane::Micrometers(-7.5),
        })
    );
    assert_eq!(
        a.tile(2).ok_or("second encoded frame")?.focal_plane,
        SlideFocalPlane::Micrometers(0.000_000_5)
    );
    assert_eq!(
        a.tile(3).ok_or("third encoded frame")?.focal_plane,
        SlideFocalPlane::Micrometers(0.0)
    );
    assert_eq!(b.tile(1).ok_or("different optical path")?.size, [3, 1]);
    let origins: Vec<_> = [a.tile(1), a.tile(2), a.tile(3), b.tile(1)]
        .into_iter()
        .flatten()
        .map(|tile| tile.origin)
        .collect();
    assert!(
        !origins.contains(&[2, 0]),
        "a missing tile has no invented frame"
    );
    Ok(())
}

#[test]
fn refuses_bad_coordinates_spacing_and_duplicate_tile_origins() {
    let base = volume("2.25.14340", [6, 5], [2, 2], "0.002\\0.001", "2", &["A"]);
    let discover = |frames| {
        let mut object = base.clone();
        seq(&mut object, (0x5200, 0x9230), frames);
        discover_slide_pyramid(&[&bytes(object, LE)])
    };
    assert!(matches!(
        discover(vec![frame(0, 1, "A", "0"), frame(3, 1, "A", "0")]),
        Err(SlidePyramidError::Attribute(Tag(0x48, 0x21e)))
    ));
    assert!(matches!(
        discover(vec![frame(1, 1, "A", "0"), frame(1, 1, "A", "-0")]),
        Err(SlidePyramidError::TileAddresses)
    ));
    assert!(matches!(
        discover(vec![frame(1, 1, "B", "0"), frame(3, 1, "A", "0")]),
        Err(SlidePyramidError::Attribute(Tag(0x48, 0x106)))
    ));
    let mut bad_spacing = frame(1, 1, "A", "0");
    put_spacing(&mut bad_spacing, "0.003\\0.003");
    assert!(matches!(
        discover(vec![bad_spacing, frame(3, 1, "A", "0")]),
        Err(SlidePyramidError::Attribute(Tag(0x28, 0x9110)))
    ));
    assert!(matches!(
        discover(vec![frame(1, 1, "A", "0"), frame(4, 1, "A", "0")]),
        Err(SlidePyramidError::TileAddresses)
    ));
    let mut no_shared = base.clone();
    no_shared.remove_element(Tag(0x5200, 0x9229));
    let mut f1 = frame(1, 1, "A", "0");
    let mut f2 = frame(3, 1, "A", "0");
    put_spacing(&mut f1, "0.002\\0.001");
    put_spacing(&mut f2, "0.002\\0.001");
    seq(&mut no_shared, (0x5200, 0x9230), vec![f1, f2]);
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(no_shared, LE)]),
        Err(SlidePyramidError::Attribute(Tag(0x28, 0x9110)))
    ));
    assert!(discover(vec![frame(1, 1, "A", "0"), frame(3, 1, "A", "0")]).is_ok());
}

#[test]
fn refuses_wrong_pyramid_duplicate_sop_and_conflicting_dense_frames() {
    let mut a = volume("2.25.14350", [3, 1], [1, 1], "0.002\\0.001", "1", &["A"]);
    let mut b = volume("2.25.14351", [3, 1], [1, 1], "0.002\\0.001", "1", &["A"]);
    full(&mut a, 1, 1);
    full(&mut b, 1, 1);
    part(&mut a, 1, 0);
    part(&mut b, 2, 1);
    let a = bytes(a, LE);
    let mut unrelated = b.clone();
    value(&mut unrelated, (8, 0x19), VR::UI, "2.25.14399");
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(unrelated, LE)]),
        Err(SlidePyramidError::Identity)
    ));
    assert!(matches!(
        discover_slide_pyramid(&[&a, &a]),
        Err(SlidePyramidError::Identity)
    ));

    let mut missing_source = b.clone();
    missing_source.remove_element(Tag(0x20, 0x0242));
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(missing_source, LE)]),
        Err(SlidePyramidError::Attribute(Tag(0x20, 0x0242)))
    ));
    let mut wrong_source = b.clone();
    value(&mut wrong_source, (0x20, 0x0242), VR::UI, "2.25.14398");
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(wrong_source, LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));
    seq(&mut b, (0x5200, 0x9230), vec![frame(1, 1, "A", "0")]);
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(b.clone(), LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));
    seq(&mut b, (0x5200, 0x9230), vec![frame(2, 1, "A", "0")]);
    let good = bytes(b.clone(), LE);
    assert!(discover_slide_pyramid(&[&a, &good]).is_ok());

    // A second ordinal cannot point back into the first instance's interval.
    let mut overlapping = volume("2.25.14352", [3, 1], [1, 1], "0.002\\0.001", "2", &["A"]);
    full(&mut overlapping, 1, 1);
    part(&mut overlapping, 1, 0);
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(overlapping, LE), &good]),
        Err(SlidePyramidError::TileAddresses)
    ));
}

#[test]
fn counts_large_implicit_layouts_without_dense_expansion() -> FixtureResult {
    let mut huge = volume(
        "2.25.14360",
        [45_000, 30_000],
        [1, 1],
        "0.002\\0.001",
        "1350000000",
        &["A"],
    );
    full(&mut huge, 1, 1);
    let result = discover_slide_pyramid(&[&bytes(huge, LE)])?;
    let instance = result
        .levels
        .first()
        .ok_or("expected discovered record")?
        .instances
        .first()
        .ok_or("expected discovered record")?;
    let last = instance.tile(1_350_000_000).ok_or("last frame")?;
    assert_eq!(last.origin, [44_999, 29_999]);
    assert_eq!(
        instance.visible_frames([44_998, 29_998, 45_000, 30_000], "A", 0.0, 0.0, 4)?,
        [1_349_954_999, 1_349_955_000, 1_349_999_999, 1_350_000_000]
    );
    assert!(matches!(
        instance.visible_frames([0, 0, 45_000, 30_000], "A", 0.0, 0.0, 4),
        Err(SlidePyramidError::Budget)
    ));
    let sparse = volume(
        "2.25.14361",
        [45_000, 30_000],
        [1, 1],
        "0.002\\0.001",
        "1048577",
        &["A"],
    );
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(sparse, LE)]),
        Err(SlidePyramidError::Budget)
    ));
    let mut overflow = volume(
        "2.25.14362",
        [u32::MAX, u32::MAX],
        [1, 1],
        "0.002\\0.001",
        "1",
        &["A"],
    );
    full(&mut overflow, 2, 1);
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(overflow, LE)]),
        Err(SlidePyramidError::Budget)
    ));
    Ok(())
}

#[test]
fn full_layout_validates_physical_evidence_and_required_declarations() {
    let mut source = volume("2.25.14370", [2, 1], [1, 1], "0.002\\0.001", "4", &["A"]);
    full(&mut source, 2, 1);
    let mut no_optical_total = source.clone();
    no_optical_total.remove_element(Tag(0x48, 0x302));
    assert_eq!(
        discover_slide_pyramid(&[&bytes(no_optical_total, LE)]).err(),
        Some(SlidePyramidError::Attribute(Tag(0x48, 0x302)))
    );
    let mut no_z_step = source.clone();
    let mut group = InMemDicomObject::new_empty();
    let mut pixel_measures = InMemDicomObject::new_empty();
    value(&mut pixel_measures, (0x28, 0x30), VR::DS, "0.002\\0.001");
    seq(&mut group, (0x28, 0x9110), vec![pixel_measures]);
    seq(&mut no_z_step, (0x5200, 0x9229), vec![group]);
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(no_z_step, LE)]),
        Err(SlidePyramidError::Attribute(Tag(0x18, 0x88)))
    ));
    let frames = |upper_z: &str| {
        vec![
            frame(1, 1, "A", "0"),
            frame(2, 1, "A", "0"),
            frame(1, 1, "A", "3"),
            frame(2, 1, "A", upper_z),
        ]
    };
    seq(&mut source, (0x5200, 0x9230), frames("0"));
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(source.clone(), LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));

    let mut wrong_x = InMemDicomObject::new_empty();
    let mut position = InMemDicomObject::new_empty();
    value(&mut position, (0x48, 0x21e), VR::SL, 2_i32);
    value(&mut position, (0x48, 0x21f), VR::SL, 1_i32);
    value(&mut position, (0x40, 0x72a), VR::DS, "0.5");
    value(&mut position, (0x40, 0x73a), VR::DS, "1.5");
    value(&mut position, (0x40, 0x74a), VR::DS, "3");
    seq(&mut wrong_x, (0x48, 0x21a), vec![position]);
    let mut incorrect = frames("3");
    incorrect.pop();
    incorrect.push(wrong_x);
    seq(&mut source, (0x5200, 0x9230), incorrect);
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(source.clone(), LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));
    // Four frames by native PS3.3 order: x=0.500 and x=0.501 mm
    // at Z=0 and then Z=3 micrometers, one path.
    seq(&mut source, (0x5200, 0x9230), frames("3"));
    assert!(discover_slide_pyramid(&[&bytes(source, LE)]).is_ok());
}

#[test]
fn sparse_concatenation_requires_one_tile_grid() {
    let mut a = volume("2.25.14380", [5, 5], [2, 2], "0.002\\0.001", "1", &["A"]);
    let mut b = volume("2.25.14381", [5, 5], [2, 2], "0.002\\0.001", "1", &["A"]);
    part(&mut a, 1, 0);
    part(&mut b, 2, 1);
    seq(&mut a, (0x5200, 0x9230), vec![frame(1, 1, "A", "0")]);
    seq(&mut b, (0x5200, 0x9230), vec![frame(3, 1, "A", "0")]);
    let a = bytes(a, LE);
    assert_eq!(
        discover_slide_pyramid(&[&a, &bytes(b.clone(), LE)]).err(),
        None
    );

    let mut wrong_total = b.clone();
    wrong_total.remove_element(Tag(0x20, 0x9163));
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(wrong_total, LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));

    let mut alternative = b.clone();
    part(&mut alternative, 1, 0);
    value(&mut alternative, (0x20, 0x9161), VR::UI, "2.25.14390");
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(alternative, LE)]),
        Err(SlidePyramidError::Identity)
    ));

    let mut standalone = b.clone();
    for tag in [
        Tag(0x20, 0x9161),
        Tag(0x20, 0x9162),
        Tag(0x20, 0x9163),
        Tag(0x20, 0x9228),
        Tag(0x20, 0x0242),
    ] {
        standalone.remove_element(tag);
    }
    value(&mut standalone, (8, 0x18), VR::UI, "2.25.14306");
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(standalone, LE)]),
        Err(SlidePyramidError::Identity)
    ));

    let mut shifted = b.clone();
    seq(&mut shifted, (0x5200, 0x9230), vec![frame(4, 1, "A", "0")]);
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(shifted, LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));

    value(&mut b, (0x28, 0x11), VR::US, 1_u16);
    assert!(matches!(
        discover_slide_pyramid(&[&a, &bytes(b, LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));
}

#[test]
fn full_concatenations_without_a_piece_count_must_allow_a_feasible_tail() {
    let initial = |id, columns, ordinal, offset| {
        let mut object = volume(id, [columns, 1], [1, 1], "0.002\\0.001", "1", &["A"]);
        full(&mut object, 1, 1);
        part(&mut object, ordinal, offset);
        object.remove_element(Tag(0x20, 0x9163));
        bytes(object, LE)
    };
    assert!(matches!(
        discover_slide_pyramid(&[&initial("2.25.14391", 1, 1, 0)]),
        Err(SlidePyramidError::TileAddresses)
    ));
    assert!(matches!(
        discover_slide_pyramid(&[&initial("2.25.14392", 65_536, u16::MAX, 65_534)]),
        Err(SlidePyramidError::TileAddresses)
    ));
    let mut unreachable_tail = volume(
        "2.25.14395",
        [u32::MAX, 2],
        [1, 1],
        "0.002\\0.001",
        "1",
        &["A"],
    );
    full(&mut unreachable_tail, 1, 1);
    part(&mut unreachable_tail, 1, 0);
    unreachable_tail.remove_element(Tag(0x20, 0x9163));
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(unreachable_tail, LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));
    assert!(discover_slide_pyramid(&[&initial("2.25.14393", 2, 1, 0)]).is_ok());
    assert!(discover_slide_pyramid(&[&initial("2.25.14394", 65_535, u16::MAX, 65_534)]).is_ok());
}

#[test]
fn sparse_concatenation_cannot_require_an_unrepresentable_tail_offset() {
    let mut piece = volume("2.25.14396", [3, 3], [1, 1], "0.002\\0.001", "1", &["A"]);
    part(&mut piece, 4, u32::MAX);
    value(&mut piece, (0x20, 0x9163), VR::US, 5_u16);
    seq(&mut piece, (0x5200, 0x9230), vec![frame(1, 1, "A", "0")]);
    assert!(matches!(
        discover_slide_pyramid(&[&bytes(piece.clone(), LE)]),
        Err(SlidePyramidError::TileAddresses)
    ));

    // Piece 5 can start at exactly UL::MAX provided piece 4 ends before it.
    value(&mut piece, (0x20, 0x9228), VR::UL, u32::MAX - 1);
    assert!(discover_slide_pyramid(&[&bytes(piece, LE)]).is_ok());
}
