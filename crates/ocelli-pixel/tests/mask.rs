//! The presentation mask's public fixtures, F-247.
//!
//! The wire form is the decode-to-render leg of HLD section 24, little
//! endian, and it never reaches the main thread. Every hand-computed value
//! here is derived from the plan's transcribed sections, PS3.3 C.9.2,
//! C.7.6.11 and C.7.6.15, never from the implementation.

use ocelli_pixel::{MaskDisplay, MaskError, PresentationMask};

/// Overwrite one wire byte the fixture just encoded, asserting the header
/// carries it. Tests never index, per the workspace lint table.
fn poke(wire: &mut [u8], at: usize, value: u8) {
    assert!(wire.get(at).is_some(), "the encoded wire has no byte {at}");
    if let Some(slot) = wire.get_mut(at) {
        *slot = value;
    }
}

/// Two by two, overlay bit at pixel 0 only, shutter bit at pixel 3 only.
/// PS3.3 C.9.2's data order packs low bit first, row major.
fn two_by_two() -> PresentationMask {
    PresentationMask::new(
        2,
        2,
        Some(vec![0b0001].into_boxed_slice()),
        Some(vec![0b1000].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0x8000)),
    )
    .unwrap_or_else(|_| unreachable!("a four pixel mask builds"))
}

/// The AC21 shutter, one hidden texel at `0xFFFF`, PS3.3 C.7.6.11.
fn one_by_one_hidden() -> PresentationMask {
    PresentationMask::new(
        1,
        1,
        None,
        Some(vec![0b0001].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0xFFFF)),
    )
    .unwrap_or_else(|_| unreachable!("a one pixel mask builds"))
}

/// A header-only mask: columns, rows, no bits, C.7.6.11's undefined case.
fn header_only() -> PresentationMask {
    PresentationMask::new(3, 5, None, None, MaskDisplay::PValue(255), None)
        .unwrap_or_else(|_| unreachable!("a flat mask builds"))
}

/// Property, F-247. The wire codec round-trips every field for masks of
/// zero, one and several planes.
#[test]
fn the_wire_round_trips_zero_one_and_several_planes() {
    for mask in [header_only(), one_by_one_hidden(), two_by_two()] {
        let mut wire = Vec::new();
        mask.encode(&mut wire);
        let decoded =
            PresentationMask::decode(&wire).unwrap_or_else(|_| unreachable!("the wire decodes"));
        assert_eq!(decoded, mask);
        for pixel in 0..30_u32 {
            assert_eq!(decoded.display_value(pixel), mask.display_value(pixel));
            assert_eq!(decoded.is_overlay_set(pixel), mask.is_overlay_set(pixel));
            assert_eq!(decoded.hides(pixel), mask.hides(pixel));
        }
        assert_eq!(decoded.overlay_set_bits(), mask.overlay_set_bits());
        assert_eq!(decoded.heap_bytes(), mask.heap_bytes());
    }
}

/// The wire header is 44 bytes, then `ceil(pixels / 8)` per present plane.
#[test]
fn the_wire_header_is_forty_four_bytes() {
    let mut wire = Vec::new();
    header_only().encode(&mut wire);
    assert_eq!(wire.len(), 44);
    let mut wire = Vec::new();
    one_by_one_hidden().encode(&mut wire);
    assert_eq!(wire.len(), 45);
    let mut wire = Vec::new();
    two_by_two().encode(&mut wire);
    assert_eq!(wire.len(), 46);
}

/// `display_value` agrees with the reader's `hides` and the overlay bits on
/// the same pixels, and the shutter value wins where both are set.
#[test]
fn display_value_agrees_with_hides_and_the_overlay_bits() {
    // Two by two with both bits set at pixel 0: overlay 0b0001, shutter
    // 0b0011. PS3.3 C.7.6.11's combination rule shows the least image, so
    // the shutter display answers at pixel 0 and pixel 1.
    let mask = PresentationMask::new(
        2,
        2,
        Some(vec![0b0001].into_boxed_slice()),
        Some(vec![0b0011].into_boxed_slice()),
        MaskDisplay::PValue(255),
        Some(MaskDisplay::PValue(0x8000)),
    )
    .unwrap_or_else(|_| unreachable!("a four pixel mask builds"));
    for pixel in 0..4_u32 {
        let expected = if mask.hides(pixel) {
            mask.shutter_display()
        } else if mask.is_overlay_set(pixel) {
            Some(mask.overlay_display())
        } else {
            None
        };
        assert_eq!(mask.display_value(pixel), expected, "pixel {pixel}");
    }
    assert_eq!(mask.display_value(0), Some(MaskDisplay::PValue(0x8000)));
    assert_eq!(mask.display_value(1), Some(MaskDisplay::PValue(0x8000)));
    assert_eq!(mask.display_value(2), None);
}

/// The AC21 shutter's raw value rides as `0xFFFF`, PS3.3 C.7.6.11: the
/// units are P-Values from `0000H` black to `FFFFH` white. The consumer
/// owns the scale into the 8-bit byte.
#[test]
fn the_ac21_shutter_carries_its_raw_p_value() {
    let mask = one_by_one_hidden();
    assert_eq!(mask.display_value(0), Some(MaskDisplay::PValue(0xFFFF)));
    assert!(mask.hides(0));
    assert!(mask.shutter_display().is_some());
    assert!(!mask.is_empty());
    assert_eq!(mask.heap_bytes(), 1);
}

/// A decoded shutter slot exists exactly when its bits do, so the
/// undefined case never rides the wire. Forging the flags to name a
/// shutter without bits is a length refusal, and an all-zero shutter slot
/// decodes as the raw P-value 0, not as an absent display.
#[test]
fn the_wire_never_carries_a_shutter_without_its_bits() {
    let mut wire = Vec::new();
    header_only().encode(&mut wire);
    // Flags at byte 8, bit 1 names a shutter whose bits are absent.
    poke(&mut wire, 8, 0b10);
    assert_eq!(PresentationMask::decode(&wire), Err(MaskError::Length));
    // The one-pixel hidden mask's shutter slot is bytes 28 to 43. Kind 0
    // with raw `0xFFFF` decodes as the P-value it is.
    let mut wire = Vec::new();
    one_by_one_hidden().encode(&mut wire);
    let decoded =
        PresentationMask::decode(&wire).unwrap_or_else(|_| unreachable!("the wire decodes"));
    assert_eq!(decoded.shutter_display(), Some(MaskDisplay::PValue(0xFFFF)));
}
