//! Overlay and shutter fixtures.
//!
//! Overlay bits cite DICOM PS3.3 C.9.2 and PS3.5 bit packing, low bit first.
//! A 4 by 4 plane with only overlay pixel (1, 1) set is the two bytes `01 00`.
//! Shutters cite PS3.3 C.7.6.11 and C.7.6.15. No patient data.

use ocelli_dicom::{
    OverlayError, OverlayReason, OverlaySet, OverlayType, ShutterShape, has_presentation_mask,
    parse_part10, presentation_mask, read_overlays,
};
use ocelli_pixel::MaskDisplay;

#[test]
fn overlay_origin_one_sets_the_image_pixel() {
    let set = opened(OverlayCase::hit());
    let plane = only_plane(&set);
    assert_eq!(plane.overlay_type(), OverlayType::Graphics);
    assert!(plane.bit(1, 1));
    assert_eq!(plane.outside_count(), 0);
}

#[test]
fn overlay_origin_zero_puts_the_bit_outside() {
    let mut case = OverlayCase::hit();
    case.origin = (0, 0);
    let set = opened(case);
    let plane = only_plane(&set);
    assert!(!plane.bit(1, 1));
    assert_eq!(plane.outside_count(), 1);
}

#[test]
fn overlay_rectangular_edge_is_inclusive() {
    let shutter = shutter_of(OverlayCase::hit());
    assert!(shutter.hides(1, 1));
    assert!(!shutter.hides(1, 2));
}

#[test]
fn overlay_bitmap_shutter_is_not_also_graphic() {
    let mut case = OverlayCase::hit();
    case.shutter = ShutterCase::Bitmap;
    let set = opened(case);
    assert!(set.planes().is_empty());
    let shutter = shutter_of_set(&set);
    assert!(matches!(
        shutter.shapes().first(),
        Some(ShutterShape::Bitmap { group: 0x6000 })
    ));
    assert!(shutter.hides(1, 1));
    assert!(!shutter.hides(1, 2));
}

#[test]
fn overlay_absent_presentation_stays_absent() {
    assert_eq!(opened(OverlayCase::hit()).presentation_value(), None);
}

#[test]
fn overlay_presentation_zero_is_present() {
    let mut case = OverlayCase::hit();
    case.presentation = Some(0);
    assert_eq!(opened(case).presentation_value(), Some(0));
}

#[test]
fn overlay_bits_allocated_eight_is_an_error() {
    let mut case = OverlayCase::hit();
    case.allocated = 8;
    refused(case, OverlayReason::BitsAllocated);
}

#[test]
fn overlay_crossing_polygon_is_an_error() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Polygon("1\\1\\4\\1\\1\\4\\4\\4");
    refused(case, OverlayReason::Polygon);
}

#[test]
fn overlay_simple_polygon_keeps_the_interior() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Polygon("1\\1\\1\\4\\4\\4\\4\\1");
    let shutter = shutter_of(case);
    assert!(!shutter.hides(2, 2));
    assert!(!shutter.hides(1, 2));
    assert!(shutter.hides(5, 2));
}

#[test]
fn overlay_circle_on_the_radius_is_inside() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Circle("2\\2", "1");
    let shutter = shutter_of(case);
    assert!(!shutter.hides(2, 2));
    assert!(!shutter.hides(2, 3));
    assert!(shutter.hides(2, 4));
}

#[test]
fn overlay_origin_column_is_not_the_row() {
    let mut case = OverlayCase::hit();
    case.image_rows = 2;
    case.image_columns = 3;
    case.rows = 1;
    case.columns = 1;
    case.origin = (1, 2);
    case.shutter = ShutterCase::None;
    let set = opened(case);
    let plane = only_plane(&set);
    assert!(plane.bit(1, 2));
    assert!(!plane.bit(2, 1));
    assert!(!plane.bit(1, 1));
    assert_eq!(plane.outside_count(), 0);
}

#[test]
fn overlay_bit_past_the_image_stays_outside() {
    let mut case = OverlayCase::hit();
    case.image_rows = 1;
    case.image_columns = 1;
    case.rows = 1;
    case.columns = 2;
    case.data = Data::Packed(&[0x03, 0x00]);
    case.shutter = ShutterCase::None;
    let set = opened(case);
    let plane = only_plane(&set);
    assert!(plane.bit(1, 1));
    assert!(!plane.bit(1, 2));
    assert_eq!(plane.outside_count(), 1);
}

#[test]
fn overlay_one_bit_ow_is_packed_low_bit_first() {
    let mut case = OverlayCase::hit();
    case.image_rows = 2;
    case.image_columns = 2;
    case.rows = 2;
    case.columns = 2;
    case.allocated = 1;
    case.data = Data::Word(0x0002);
    case.shutter = ShutterCase::None;
    let set = opened(case);
    let plane = only_plane(&set);
    assert!(plane.bit(1, 2));
    assert!(!plane.bit(1, 1));
    assert!(!plane.bit(2, 1));
}

#[test]
fn overlay_bitmap_ow_follows_the_low_bit() {
    let mut case = OverlayCase::hit();
    case.image_rows = 1;
    case.image_columns = 1;
    case.rows = 1;
    case.columns = 1;
    case.allocated = 1;
    case.data = Data::Word(1);
    case.shutter = ShutterCase::Bitmap;
    let set = opened(case);
    assert!(set.planes().is_empty());
    let shutter = shutter_of_set(&set);
    assert!(shutter.hides(1, 1));
    assert!(shutter.hides(1, 2));
}

#[test]
fn overlay_circle_centre_is_row_then_column() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Circle("1\\3", "1");
    let shutter = shutter_of(case);
    assert!(!shutter.hides(1, 3));
    assert!(!shutter.hides(1, 4));
    assert!(shutter.hides(1, 5));
    assert!(shutter.hides(3, 3));
}

#[test]
fn overlay_asymmetric_polygon_keeps_one_side() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Polygon("1\\1\\1\\4\\3\\1");
    let shutter = shutter_of(case);
    assert!(!shutter.hides(2, 2));
    assert!(shutter.hides(2, 3));
    assert!(!shutter.hides(1, 2));
    assert!(!shutter.hides(1, 4));
    assert!(shutter.hides(4, 1));
}

#[test]
fn overlay_zero_length_edge_is_an_error() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Polygon("1\\1\\1\\1\\3\\3");
    refused(case, OverlayReason::Polygon);
}

#[test]
fn overlay_folded_adjacent_edge_is_an_error() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Polygon("1\\1\\1\\4\\1\\2");
    refused(case, OverlayReason::Polygon);
}

#[test]
fn overlay_second_frame_uses_its_own_bits() {
    let mut case = OverlayCase::hit();
    case.image_rows = 1;
    case.image_columns = 2;
    case.rows = 1;
    case.columns = 2;
    case.data = Data::Packed(&[0x04, 0x00]);
    case.shutter = ShutterCase::None;
    case.overlay_frames = Some(2);
    case.number_of_frames = Some(2);
    let parsed = parsed(case);
    let first = read_overlays(&parsed, 0);
    let second = read_overlays(&parsed, 1);
    assert!(first.is_ok());
    assert!(second.is_ok());
    let Ok(first) = first else {
        unreachable!("read");
    };
    let Ok(second) = second else {
        unreachable!("read");
    };
    assert!(!only_plane(&first).bit(1, 1));
    assert!(!only_plane(&first).bit(1, 2));
    assert!(only_plane(&second).bit(1, 1));
    assert!(!only_plane(&second).bit(1, 2));
}

#[test]
fn overlay_frame_before_the_overlay_origin_is_empty() {
    let mut case = OverlayCase::hit();
    case.image_rows = 1;
    case.image_columns = 1;
    case.rows = 1;
    case.columns = 1;
    case.shutter = ShutterCase::None;
    case.frame_origin = Some(2);
    case.number_of_frames = Some(2);
    let parsed = parsed(case);
    let first = read_overlays(&parsed, 0);
    let second = read_overlays(&parsed, 1);
    assert!(first.is_ok());
    assert!(second.is_ok());
    let Ok(first) = first else {
        unreachable!("read");
    };
    let Ok(second) = second else {
        unreachable!("read");
    };
    assert!(first.planes().is_empty());
    assert!(only_plane(&second).bit(1, 1));
}

#[test]
fn overlay_sparse_group_continues() {
    let mut case = OverlayCase::hit();
    case.group = 0x6002;
    case.shutter = ShutterCase::None;
    assert_eq!(only_plane(&opened(case)).group(), 0x6002);
}

#[test]
fn overlay_frame_past_the_end_is_an_error() {
    expect_reason(
        read_overlays(&parsed(OverlayCase::hit()), 1),
        OverlayReason::FrameOutOfRange,
    );
}

#[test]
fn overlay_per_frame_group_is_unsupported() {
    let bytes = per_frame_overlay();
    assert!(bytes.is_ok());
    let Ok(bytes) = bytes else {
        unreachable!("fixture");
    };
    let parsed = parse_part10(&bytes);
    assert!(parsed.is_ok());
    let Ok(parsed) = parsed else {
        unreachable!("parse");
    };
    expect_reason(
        read_overlays(&parsed, 0),
        OverlayReason::FrameOverlayUnsupported,
    );
}

#[test]
fn overlay_sixteen_bit_position_selects_one_bit() {
    let mut low = OverlayCase::word();
    low.bit_position = 0;
    assert!(only_plane(&opened(low)).bit(1, 1));

    let mut high = OverlayCase::word();
    high.bit_position = 1;
    assert!(!only_plane(&opened(high)).bit(1, 1));
}

#[test]
fn overlay_second_read_matches() {
    let parsed = parsed(OverlayCase::hit());
    let first = read_overlays(&parsed, 0);
    let second = read_overlays(&parsed, 0);
    assert!(first.is_ok());
    assert!(second.is_ok());
    let Ok(first) = first else {
        unreachable!("read");
    };
    let Ok(second) = second else {
        unreachable!("read");
    };
    assert_eq!(first, second);
}

/// AC10, the D5 repair, PS3.3 C.9.2.1.4. Number of Frames in Overlay
/// `(60xx,0015)` and Image Frame Origin `(60xx,0051)` are both absent, so
/// the overlay is not a Multi-frame Overlay and "the overlay shall be
/// applied to all Frames in the image". The plane answers on frame 1 of 2
/// with plane index 0, where the current tree's `plane_index` drops it.
#[test]
fn overlay_top_level_applies_to_every_frame() {
    let mut case = OverlayCase::hit();
    case.image_rows = 1;
    case.image_columns = 2;
    case.rows = 1;
    case.columns = 2;
    case.data = Data::Packed(&[0x01, 0x00]);
    case.shutter = ShutterCase::None;
    case.number_of_frames = Some(2);
    let parsed = parsed(case);
    let second = read_overlays(&parsed, 1);
    assert!(second.is_ok());
    let Ok(second) = second else {
        unreachable!("read");
    };
    // Overlay pixel (1,1) is set, origin 1\1 maps it to image (1,1).
    assert!(only_plane(&second).bit(1, 1));
    assert!(!only_plane(&second).bit(1, 2));
}

/// AC1's builder half, PS3.3 C.9.2. Overlay Rows 2, Columns 2, origin
/// `1\1`, Overlay Data `0x01 0x00`, so overlay pixel (1,1) is set and maps
/// to image (1,1) by `image = overlay + origin - 1`. The 0-based reading of
/// `1\1` would light image (2,2), pixel index 5, and the assertion at
/// index 5 kills it.
#[test]
fn the_mask_builder_lights_the_origin_hit() {
    let mut case = OverlayCase::hit();
    case.shutter = ShutterCase::None;
    let set = opened(case);
    let mask = presentation_mask(&set, MaskDisplay::PValue(255), false)
        .unwrap_or_else(|_| unreachable!("a 16 pixel mask builds"));
    // Pixel index 0 is image (1,1), 4 by 4 row major.
    assert_eq!(mask.display_value(0), Some(MaskDisplay::PValue(255)));
    assert_eq!(mask.display_value(5), None);
    assert!(!mask.hides(0));
    assert!(mask.is_overlay_set(0));
    assert_eq!(mask.overlay_set_bits(), 1);
    assert_eq!(mask.heap_bytes(), 2);
}

/// AC2's builder half, PS3.3 C.9.2's origin note. Origin `0\0` puts the
/// set bit one row above and one column left of the image, so no image
/// pixel is masked, `outside_count` is 1, and nothing wraps into the image.
#[test]
fn the_mask_builder_keeps_an_outside_origin_outside() {
    let mut case = OverlayCase::hit();
    case.origin = (0, 0);
    case.shutter = ShutterCase::None;
    let set = opened(case);
    assert_eq!(only_plane(&set).outside_count(), 1);
    let mask = presentation_mask(&set, MaskDisplay::PValue(255), false)
        .unwrap_or_else(|_| unreachable!("a 16 pixel mask builds"));
    for pixel in 0..16_u32 {
        assert_eq!(mask.display_value(pixel), None, "pixel {pixel}");
    }
    assert_eq!(mask.overlay_set_bits(), 0);
}

/// AC5's builder half, PS3.3 C.7.6.15. The bitmap group `6000` is the
/// shutter and is not also a graphic plane, so the mask's overlay count is
/// the real plane's one bit at (2,2). The shutter value `0x0000` wins at
/// (1,1) and the overlay's own display draws at (2,2).
#[test]
fn the_mask_builder_keeps_the_bitmap_group_out_of_the_planes() {
    let mut case = OverlayCase::hit();
    case.shutter = ShutterCase::Bitmap;
    case.presentation = Some(0);
    case.second_plane = Some(SecondPlane {
        group: 0x6002,
        rows: 4,
        columns: 4,
        origin: (1, 1),
        // Bit 5 is overlay pixel row 2, column 2, image (2,2) at origin 1\1.
        data: &[0x20, 0x00],
    });
    let set = opened(case);
    assert_eq!(set.planes().len(), 1);
    assert_eq!(set.presentation_value(), Some(0));
    let mask = presentation_mask(&set, MaskDisplay::PValue(255), false)
        .unwrap_or_else(|_| unreachable!("a 16 pixel mask builds"));
    // (1,1) is pixel index 0, hidden by the bitmap shutter at value 0.
    assert_eq!(mask.display_value(0), Some(MaskDisplay::PValue(0)));
    assert!(mask.hides(0));
    // (2,2) is pixel index 5, the one overlay bit.
    assert_eq!(mask.display_value(5), Some(MaskDisplay::PValue(255)));
    assert!(!mask.hides(5));
    assert_eq!(mask.overlay_set_bits(), 1);
}

/// AC9's builder half, PS3.3 C.9.2's data order and the reader's contiguous
/// per-plane bit offset. Number of Frames in Overlay 2, no `(60xx,0051)`,
/// each plane 1 by 2, data `0x09, 0x01`. Plane 0 spans bits 0 to 1, so
/// frame 0 sets (1,1) at bit 0. Plane 1 spans bits 2 to 3, so frame 1 sets
/// (1,2) at bit 3. A byte-padded offset that starts plane 1 at bit 8 would
/// light frame 1 at (1,1) from byte 1's bit 0, and the assertion at frame
/// 1's pixel index 0 kills it.
#[test]
fn the_mask_builder_packs_contiguous_plane_bits() {
    let mut case = OverlayCase::hit();
    case.image_rows = 1;
    case.image_columns = 2;
    case.rows = 1;
    case.columns = 2;
    case.data = Data::Packed(&[0x09, 0x01]);
    case.shutter = ShutterCase::None;
    case.overlay_frames = Some(2);
    case.number_of_frames = Some(2);
    let parsed = parsed(case);
    let first = read_overlays(&parsed, 0);
    let second = read_overlays(&parsed, 1);
    assert!(first.is_ok() && second.is_ok());
    let Ok(first) = first else {
        unreachable!("read");
    };
    let Ok(second) = second else {
        unreachable!("read");
    };
    let mask0 = presentation_mask(&first, MaskDisplay::PValue(255), false)
        .unwrap_or_else(|_| unreachable!("a 2 pixel mask builds"));
    let mask1 = presentation_mask(&second, MaskDisplay::PValue(255), false)
        .unwrap_or_else(|_| unreachable!("a 2 pixel mask builds"));
    // Frame 0 draws 255, 128 and frame 1 draws 128, 255.
    assert_eq!(mask0.display_value(0), Some(MaskDisplay::PValue(255)));
    assert_eq!(mask0.display_value(1), None);
    assert_eq!(mask1.display_value(0), None);
    assert_eq!(mask1.display_value(1), Some(MaskDisplay::PValue(255)));
}

/// The `(0018,1624)` triplet reads raw as US VM 3, PS3.3 C.7.6.11 and
/// C.10.7.1.1. A present triplet that is not exactly three values refuses
/// with `Shutter`, so a malformed colour value names a refusal instead of
/// drawing one.
#[test]
fn the_shutter_colour_triplet_reads_raw() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Rectangle;
    case.presentation_color = Some(vec![0x8000, 0x8080, 0x8080]);
    assert_eq!(
        opened(case).presentation_color(),
        Some([0x8000, 0x8080, 0x8080])
    );
}

#[test]
fn a_malformed_shutter_colour_triplet_refuses() {
    let mut case = OverlayCase::plain();
    case.shutter = ShutterCase::Rectangle;
    case.presentation_color = Some(vec![0x8000, 0x8080]);
    refused(case, OverlayReason::Shutter);
}

/// AC8's builder half, C.7.6.11's colour display. On a colour frame
/// `(0018,1624)` resolves first through the C.10.7.1.1 decode, otherwise
/// `(0018,1622)` rides raw for the consumer to replicate. On a monochrome
/// frame `(0018,1622)` alone resolves.
#[test]
fn the_builder_resolves_the_colour_display() {
    let mut colour = OverlayCase::hit();
    colour.presentation = Some(0x8000);
    let set = opened(colour);
    let without_triplet = presentation_mask(&set, MaskDisplay::PValue(255), true)
        .unwrap_or_else(|_| unreachable!("a 16 pixel mask builds"));
    assert_eq!(
        without_triplet.shutter_display(),
        Some(MaskDisplay::PValue(0x8000))
    );

    let mut with_triplet = OverlayCase::hit();
    with_triplet.presentation = Some(0x8000);
    with_triplet.presentation_color = Some(vec![0x8000, 0x8080, 0x8080]);
    let set = opened(with_triplet);
    let mask = presentation_mask(&set, MaskDisplay::PValue(255), true)
        .unwrap_or_else(|_| unreachable!("a 16 pixel mask builds"));
    let Some(MaskDisplay::LinearRgb(channels)) = mask.shutter_display() else {
        unreachable!("the colour triplet decodes to linear channels");
    };
    // C.10.7.1.1: L* = 50.00076, a* = b* = 0. The plan's AC8 arithmetic
    // through the landed D50 matrix prints 0.184176, 0.184191, 0.184273.
    assert!((channels[0] - 0.184_176).abs() < 1e-3, "{}", channels[0]);
    assert!((channels[1] - 0.184_191).abs() < 1e-3, "{}", channels[1]);
    assert!((channels[2] - 0.184_273).abs() < 1e-3, "{}", channels[2]);

    // A monochrome frame never consults the colour triplet.
    let mut mono = OverlayCase::hit();
    mono.presentation = Some(0x8000);
    mono.presentation_color = Some(vec![0x0000, 0x8080, 0x8080]);
    let set = opened(mono);
    let mask = presentation_mask(&set, MaskDisplay::PValue(255), false)
        .unwrap_or_else(|_| unreachable!("a 16 pixel mask builds"));
    assert_eq!(mask.shutter_display(), Some(MaskDisplay::PValue(0x8000)));
}

/// A shutter with neither display value resolves to `None`, C.7.6.11's
/// undefined case. The mask hides nothing and the builder sends no shutter
/// bits at all, while an overlay still draws.
#[test]
fn an_absent_shutter_value_hides_nothing() {
    let mut case = OverlayCase::hit();
    case.second_plane = Some(SecondPlane {
        group: 0x6002,
        rows: 4,
        columns: 4,
        origin: (1, 1),
        data: &[0x20, 0x00],
    });
    let set = opened(case);
    let mask = presentation_mask(&set, MaskDisplay::PValue(255), false)
        .unwrap_or_else(|_| unreachable!("a 16 pixel mask builds"));
    assert_eq!(mask.shutter_display(), None);
    assert!(!mask.hides(0));
    assert_eq!(mask.display_value(5), Some(MaskDisplay::PValue(255)));
}

/// The probe, F-247. A bare object carries nothing, and each of the three
/// shapes names itself: a top-level overlay group, the shutter shape, and
/// an overlay group inside the requested frame's functional-groups item.
#[test]
fn the_probe_sees_each_shape() {
    assert!(!has_presentation_mask(&bare_object(), 0));

    let overlay = OverlayCase::hit();
    assert!(has_presentation_mask(&parsed(overlay), 0));

    let mut shutter = OverlayCase::plain();
    shutter.shutter = ShutterCase::Rectangle;
    assert!(has_presentation_mask(&parsed(shutter), 0));

    let bytes = per_frame_overlay();
    let Ok(bytes) = bytes else {
        unreachable!("fixture");
    };
    let parsed = parse_part10(&bytes);
    assert!(parsed.is_ok());
    let Ok(parsed) = parsed else {
        unreachable!("parse");
    };
    assert!(has_presentation_mask(&parsed, 0));
}

#[test]
fn the_probe_ignores_unrelated_functional_groups() {
    let bytes = per_frame_item(Vec::new());
    let Ok(bytes) = bytes else {
        unreachable!("fixture");
    };
    let parsed = parse_part10(&bytes);
    assert!(parsed.is_ok());
    let Ok(parsed) = parsed else {
        unreachable!("parse");
    };
    assert!(!has_presentation_mask(&parsed, 0));
}

fn only_plane(set: &OverlaySet) -> &ocelli_dicom::OverlayPlane {
    assert_eq!(set.planes().len(), 1);
    let Some(plane) = set.planes().first() else {
        unreachable!("the length check passed");
    };
    plane
}

fn expect_reason(result: Result<OverlaySet, OverlayError>, reason: OverlayReason) {
    match result {
        Err(error) => assert_eq!(error.reason(), reason),
        Ok(_) => unreachable!("the fixture is refused"),
    }
}

fn parsed(case: OverlayCase) -> ocelli_dicom::ParsedDicom {
    let bytes = object(case);
    assert!(bytes.is_ok());
    let Ok(bytes) = bytes else {
        unreachable!("fixture");
    };
    let parsed = parse_part10(&bytes);
    assert!(parsed.is_ok());
    let Ok(parsed) = parsed else {
        unreachable!("parse");
    };
    parsed
}

/// A bare image object, the probe's negative shape: no `60xx` group, no
/// shutter shape, no functional groups. `OverlayCase::plain()` keeps its
/// overlay group, which the probe must count, so the bare shape is built
/// by hand from the same element helpers.
fn bare_object() -> ocelli_dicom::ParsedDicom {
    let mut data = Vec::new();
    let Ok(sop_class) = ui_element((0x0008, 0x0016), "1.2.840.10008.5.1.4.1.1.2") else {
        unreachable!("fixture");
    };
    data.extend(sop_class);
    let Ok(sop_instance) = ui_element((0x0008, 0x0018), "2.25.42") else {
        unreachable!("fixture");
    };
    data.extend(sop_instance);
    let Ok(rows) = short_le((0x0028, 0x0010), *b"US", &4_u16.to_le_bytes()) else {
        unreachable!("fixture");
    };
    data.extend(rows);
    let Ok(columns) = short_le((0x0028, 0x0011), *b"US", &4_u16.to_le_bytes()) else {
        unreachable!("fixture");
    };
    data.extend(columns);
    let bytes = part10(data);
    assert!(bytes.is_ok());
    let Ok(bytes) = bytes else {
        unreachable!("fixture");
    };
    let parsed = parse_part10(&bytes);
    assert!(parsed.is_ok());
    let Ok(parsed) = parsed else {
        unreachable!("parse");
    };
    parsed
}

fn opened(case: OverlayCase) -> OverlaySet {
    let set = read_overlays(&parsed(case), 0);
    assert!(set.is_ok());
    let Ok(set) = set else {
        unreachable!("read");
    };
    set
}

fn shutter_of(case: OverlayCase) -> ocelli_dicom::Shutter {
    let set = opened(case);
    shutter_of_set(&set).clone()
}

fn shutter_of_set(set: &OverlaySet) -> &ocelli_dicom::Shutter {
    assert!(set.shutter().is_some());
    let Some(shutter) = set.shutter() else {
        unreachable!("shutter");
    };
    shutter
}

fn refused(case: OverlayCase, reason: OverlayReason) {
    expect_reason(read_overlays(&parsed(case), 0), reason);
}

struct OverlayCase {
    group: u16,
    image_rows: u16,
    image_columns: u16,
    rows: u16,
    columns: u16,
    origin: (i16, i16),
    allocated: u16,
    bit_position: u16,
    data: Data,
    shutter: ShutterCase,
    presentation: Option<u16>,
    presentation_color: Option<Vec<u16>>,
    overlay_frames: Option<u32>,
    frame_origin: Option<u16>,
    number_of_frames: Option<u32>,
    /// A second top-level overlay group, for the AC5 builder fixture's real
    /// graphic plane beside a bitmap shutter group.
    second_plane: Option<SecondPlane>,
}

/// A second overlay group's own elements.
struct SecondPlane {
    group: u16,
    rows: u16,
    columns: u16,
    origin: (i16, i16),
    data: &'static [u8],
}

enum Data {
    Packed(&'static [u8]),
    Word(u16),
}

enum ShutterCase {
    None,
    Rectangle,
    Bitmap,
    Circle(&'static str, &'static str),
    Polygon(&'static str),
}

impl OverlayCase {
    fn hit() -> Self {
        Self {
            group: 0x6000,
            image_rows: 4,
            image_columns: 4,
            rows: 4,
            columns: 4,
            origin: (1, 1),
            allocated: 1,
            bit_position: 0,
            data: Data::Packed(&[0x01, 0x00]),
            shutter: ShutterCase::Rectangle,
            presentation: None,
            presentation_color: None,
            overlay_frames: None,
            frame_origin: None,
            number_of_frames: None,
            second_plane: None,
        }
    }

    fn plain() -> Self {
        Self {
            shutter: ShutterCase::None,
            data: Data::Packed(&[0x00, 0x00]),
            ..Self::hit()
        }
    }

    fn word() -> Self {
        Self {
            image_rows: 1,
            image_columns: 1,
            rows: 1,
            columns: 1,
            allocated: 16,
            data: Data::Word(1),
            shutter: ShutterCase::None,
            ..Self::hit()
        }
    }
}

fn object(case: OverlayCase) -> Result<Vec<u8>, &'static str> {
    let mut data = Vec::new();
    data.extend(ui_element((0x0008, 0x0016), "1.2.840.10008.5.1.4.1.1.2")?);
    data.extend(ui_element((0x0008, 0x0018), "2.25.40")?);
    if let Some(frames) = case.number_of_frames {
        data.extend(text_element((0x0028, 0x0008), *b"IS", &frames.to_string())?);
    }
    data.extend(short_le(
        (0x0028, 0x0010),
        *b"US",
        &case.image_rows.to_le_bytes(),
    )?);
    data.extend(short_le(
        (0x0028, 0x0011),
        *b"US",
        &case.image_columns.to_le_bytes(),
    )?);
    let group = case.group;
    data.extend(short_le((group, 0x0010), *b"US", &case.rows.to_le_bytes())?);
    data.extend(short_le(
        (group, 0x0011),
        *b"US",
        &case.columns.to_le_bytes(),
    )?);
    if let Some(frames) = case.overlay_frames {
        data.extend(text_element((group, 0x0015), *b"IS", &frames.to_string())?);
    }
    data.extend(text_element((group, 0x0040), *b"CS", "G")?);
    let mut origin = Vec::new();
    origin.extend_from_slice(&case.origin.0.to_le_bytes());
    origin.extend_from_slice(&case.origin.1.to_le_bytes());
    data.extend(short_le((group, 0x0050), *b"SS", &origin)?);
    if let Some(origin_frame) = case.frame_origin {
        data.extend(short_le(
            (group, 0x0051),
            *b"US",
            &origin_frame.to_le_bytes(),
        )?);
    }
    data.extend(short_le(
        (group, 0x0100),
        *b"US",
        &case.allocated.to_le_bytes(),
    )?);
    data.extend(short_le(
        (group, 0x0102),
        *b"US",
        &case.bit_position.to_le_bytes(),
    )?);
    match case.data {
        Data::Packed(bytes) => data.extend(long_le((group, 0x3000), *b"OB", bytes)?),
        Data::Word(word) => data.extend(long_le((group, 0x3000), *b"OW", &word.to_le_bytes())?),
    }
    if let Some(second) = case.second_plane {
        let group = second.group;
        data.extend(short_le(
            (group, 0x0010),
            *b"US",
            &second.rows.to_le_bytes(),
        )?);
        data.extend(short_le(
            (group, 0x0011),
            *b"US",
            &second.columns.to_le_bytes(),
        )?);
        data.extend(text_element((group, 0x0040), *b"CS", "G")?);
        let mut origin = Vec::new();
        origin.extend_from_slice(&second.origin.0.to_le_bytes());
        origin.extend_from_slice(&second.origin.1.to_le_bytes());
        data.extend(short_le((group, 0x0050), *b"SS", &origin)?);
        data.extend(short_le((group, 0x0100), *b"US", &1_u16.to_le_bytes())?);
        data.extend(short_le((group, 0x0102), *b"US", &0_u16.to_le_bytes())?);
        data.extend(long_le((group, 0x3000), *b"OB", second.data)?);
    }
    match case.shutter {
        ShutterCase::None => {}
        ShutterCase::Rectangle => {
            data.extend(text_element((0x0018, 0x1600), *b"CS", "RECTANGULAR")?);
            data.extend(text_element((0x0018, 0x1602), *b"IS", "2")?);
            data.extend(text_element((0x0018, 0x1604), *b"IS", "4")?);
            data.extend(text_element((0x0018, 0x1606), *b"IS", "1")?);
            data.extend(text_element((0x0018, 0x1608), *b"IS", "4")?);
        }
        ShutterCase::Bitmap => {
            data.extend(text_element((0x0018, 0x1600), *b"CS", "BITMAP")?);
            data.extend(short_le((0x0018, 0x1623), *b"US", &group.to_le_bytes())?);
        }
        ShutterCase::Circle(center, radius) => {
            data.extend(text_element((0x0018, 0x1600), *b"CS", "CIRCULAR")?);
            data.extend(text_element((0x0018, 0x1610), *b"IS", center)?);
            data.extend(text_element((0x0018, 0x1612), *b"IS", radius)?);
        }
        ShutterCase::Polygon(vertices) => {
            data.extend(text_element((0x0018, 0x1600), *b"CS", "POLYGONAL")?);
            data.extend(text_element((0x0018, 0x1620), *b"IS", vertices)?);
        }
    }
    if let Some(value) = case.presentation {
        data.extend(short_le((0x0018, 0x1622), *b"US", &value.to_le_bytes())?);
    }
    if let Some(colour) = case.presentation_color {
        let mut words = Vec::new();
        for value in colour {
            words.extend_from_slice(&value.to_le_bytes());
        }
        data.extend(short_le((0x0018, 0x1624), *b"US", &words)?);
    }
    part10(data)
}

fn per_frame_overlay() -> Result<Vec<u8>, &'static str> {
    let mut item = Vec::new();
    item.extend(long_le((0x6000, 0x3000), *b"OB", &[0x01, 0x00])?);
    per_frame_item(item)
}

/// One enhanced object whose requested frame's functional-groups item
/// carries exactly `item_elements`.
fn per_frame_item(item_elements: Vec<u8>) -> Result<Vec<u8>, &'static str> {
    let mut data = Vec::new();
    data.extend(ui_element((0x0008, 0x0016), "1.2.840.10008.5.1.4.1.1.2")?);
    data.extend(ui_element((0x0008, 0x0018), "2.25.41")?);
    data.extend(short_le((0x0028, 0x0010), *b"US", &4_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0011), *b"US", &4_u16.to_le_bytes())?);
    data.extend(sequence((0x5200, 0x9230), &[item_elements])?);
    part10(data)
}

fn ui_element(tag: (u16, u16), text: &str) -> Result<Vec<u8>, &'static str> {
    short_le(tag, *b"UI", &ui(text.as_bytes()))
}

fn text_element(tag: (u16, u16), vr: [u8; 2], text: &str) -> Result<Vec<u8>, &'static str> {
    short_le(tag, vr, &text_pad(text))
}

fn sequence(tag: (u16, u16), items: &[Vec<u8>]) -> Result<Vec<u8>, &'static str> {
    let mut payload = Vec::new();
    for item in items {
        payload.extend(item_bytes(item)?);
    }
    long_le(tag, *b"SQ", &payload)
}

fn item_bytes(data: &[u8]) -> Result<Vec<u8>, &'static str> {
    let length = u32::try_from(data.len()).map_err(|_| "item length")?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xFFFE_u16.to_le_bytes());
    bytes.extend_from_slice(&0xE000_u16.to_le_bytes());
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(data);
    Ok(bytes)
}

fn part10(data: Vec<u8>) -> Result<Vec<u8>, &'static str> {
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta()?);
    bytes.extend(data);
    Ok(bytes)
}

fn file_meta() -> Result<Vec<u8>, &'static str> {
    let mut body = Vec::new();
    body.extend(long_le((0x0002, 0x0001), *b"OB", &[0, 1])?);
    body.extend(ui_element((0x0002, 0x0002), "1.2.840.10008.5.1.4.1.1.2")?);
    body.extend(ui_element((0x0002, 0x0003), "2.25.1")?);
    body.extend(ui_element((0x0002, 0x0010), "1.2.840.10008.1.2.1")?);
    body.extend(ui_element((0x0002, 0x0012), "2.25.2")?);
    let length = u32::try_from(body.len()).map_err(|_| "meta length")?;
    let mut meta = short_le((0x0002, 0x0000), *b"UL", &length.to_le_bytes())?;
    meta.extend(body);
    Ok(meta)
}

fn ui(text: &[u8]) -> Vec<u8> {
    let mut value = text.to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(0);
    }
    value
}

fn text_pad(text: &str) -> Vec<u8> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(b' ');
    }
    value
}

fn short_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, &'static str> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element");
    }
    let length = u16::try_from(value.len()).map_err(|_| "element length")?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn long_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, &'static str> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element");
    }
    let length = u32::try_from(value.len()).map_err(|_| "element length")?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}
