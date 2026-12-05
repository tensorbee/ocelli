//! F-277's frame route, `auto_window_frame`, against the whole-slice route
//! it replaces at the page.
//!
//! The reference is today's behaviour: `unpack` materialises the frame and
//! `auto_window` strides the slice. The frame route reads the strided
//! containers straight from the source bytes. Both routes stride by
//! `count.div_ceil(AUTO_WINDOW_SAMPLE_CAP)` and read the samples at indices
//! 0, stride, 2 x stride, so the counted sets are the same set and the
//! windows are equal bit for bit, f32 fields by `to_bits`.
//!
//! Expected values are hand-computed from DICOM PS3.3 C.7.6.3 (the sample
//! containers and the stride's byte offsets), C.7.5.1.1.2 (Pixel Padding
//! Value, in stored space) and C.11.1 (the modality stage), together with
//! the plan's nearest-rank rule.

use ocelli_core::Stored;

use ocelli_pixel::{
    AUTO_WINDOW_SAMPLE_CAP, AutoWindowBasis, AutoWindowError, ByteOrder, ImageDimensions,
    ModalityTransform, PhotometricInterpretation, PixelError, PixelRepresentation,
    PlanarConfiguration, SampleLayout, StoredBits, StoredPixelDescription, StoredRange,
    auto_window, auto_window_frame,
};

macro_rules! require_ok {
    ($value:expr) => {{
        let result = $value;
        assert!(result.is_ok());
        let Ok(value) = result else { return };
        value
    }};
}

/// One-row monochrome frame of `samples` stored samples in the given
/// container width, PS3.3 C.7.6.3's Attributes, with High Bit one below
/// Bits Stored and unsigned samples.
fn description(samples: usize, bits_allocated: u8) -> Result<StoredPixelDescription, PixelError> {
    let dimensions = ImageDimensions::new(u32::try_from(samples).unwrap_or(1), 1)?;
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)?;
    let bits = StoredBits::new(
        bits_allocated,
        bits_allocated,
        bits_allocated - 1,
        PixelRepresentation::Unsigned,
    )?;
    Ok(StoredPixelDescription::new(dimensions, layout, bits))
}

/// One stored sample's container bytes, PS3.3 C.7.6.3: most significant bit
/// first within the word, so little endian sends the low byte first.
fn push_container(bytes: &mut Vec<u8>, value: u32, bits_allocated: u8, order: ByteOrder) {
    let [a, b, c, d] = value.to_le_bytes();
    match (bits_allocated, order) {
        (8, _) => bytes.extend_from_slice(&[a]),
        (16, ByteOrder::LittleEndian) => bytes.extend_from_slice(&[a, b]),
        (16, ByteOrder::BigEndian) => bytes.extend_from_slice(&[b, a]),
        (32, ByteOrder::LittleEndian) => bytes.extend_from_slice(&[a, b, c, d]),
        (32, ByteOrder::BigEndian) => bytes.extend_from_slice(&[d, c, b, a]),
        _ => assert_eq!(bits_allocated % 8, 0, "the container width is a byte count"),
    }
}

fn identity() -> Result<ModalityTransform, PixelError> {
    ModalityTransform::new(None, Some(1.0), Some(0.0))
}

fn rescale(slope: f32, intercept: f32) -> Result<ModalityTransform, PixelError> {
    ModalityTransform::new(None, Some(slope), Some(intercept))
}

/// The two routes agree bit for bit on every field, f32 fields by `to_bits`.
fn assert_routes_agree(
    source: &[u8],
    description: &StoredPixelDescription,
    order: ByteOrder,
    modality: &ModalityTransform,
    padding: Option<StoredRange>,
) {
    let counted = description.sample_count();
    assert!(counted.is_ok());
    let Ok(count) = counted else { return };
    let mut whole = vec![Stored(0.0); count];
    let unpacked = description.unpack(source, order, &mut whole);
    assert_eq!(unpacked, Ok(()));
    let reference = require_ok!(auto_window(&whole, modality, padding));
    let frame = require_ok!(auto_window_frame(
        source,
        description,
        order,
        modality,
        padding
    ));
    assert_eq!(frame.center.to_bits(), reference.center.to_bits());
    assert_eq!(frame.width.to_bits(), reference.width.to_bits());
    assert_eq!(frame.low.to_bits(), reference.low.to_bits());
    assert_eq!(frame.high.to_bits(), reference.high.to_bits());
    assert_eq!(frame.counted, reference.counted);
    assert_eq!(frame.frames, reference.frames);
    assert_eq!(frame.basis, reference.basis);
}

/// AC3, the percentile pattern. Every 97th sample is stored zero and every
/// 89th is the padding value 5, both left out, PS3.3 C.7.5.1.1.2, and the
/// rest spread 1 to 4096, so the basis is the percentile pair.
fn percentile_stored(index: usize) -> u32 {
    if index.is_multiple_of(97) {
        0
    } else if index.is_multiple_of(89) {
        5
    } else {
        let index = u32::try_from(index).unwrap_or(0);
        (index * 37 + 11) % 4096 + 1
    }
}

#[test]
fn frame_route_matches_the_whole_slice_route_bit_for_bit() {
    let sizes = [
        1,
        2,
        999,
        AUTO_WINDOW_SAMPLE_CAP - 1,
        AUTO_WINDOW_SAMPLE_CAP,
        AUTO_WINDOW_SAMPLE_CAP + 1,
        1_500_000,
        3_000_000,
    ];
    for samples in sizes {
        for bits_allocated in [8_u8, 16, 32] {
            for order in [ByteOrder::LittleEndian, ByteOrder::BigEndian] {
                let description = require_ok!(description(samples, bits_allocated));
                let mut source = Vec::new();
                for index in 0..samples {
                    let mask = if bits_allocated == 32 {
                        u32::MAX
                    } else {
                        (1_u32 << bits_allocated) - 1
                    };
                    let value = percentile_stored(index) & mask;
                    push_container(&mut source, value, bits_allocated, order);
                }
                let padding = StoredRange {
                    low: Stored(5.0),
                    high: Stored(5.0),
                };
                let modality = require_ok!(identity());
                assert_routes_agree(&source, &description, order, &modality, Some(padding));
                // The same frame without the padding range and without the
                // rescale, the other side of the exclusion and modality
                // matrix.
                assert_routes_agree(&source, &description, order, &modality, None);
                let rescale = require_ok!(rescale(2.0, -10.0));
                assert_routes_agree(&source, &description, order, &rescale, Some(padding));
                assert_routes_agree(&source, &description, order, &rescale, None);
                if samples == 999 {
                    let window = require_ok!(auto_window_frame(
                        &source,
                        &description,
                        order,
                        &modality,
                        Some(padding)
                    ));
                    assert_eq!(window.basis, AutoWindowBasis::Percentile);
                }
            }
        }
    }
}

/// AC3, the constant basis at the cap boundary. Every sample is 100, so the
/// percentiles are equal and the basis is `Constant`, centre 100, width 1.
#[test]
fn frame_route_constant_basis_matches_the_whole_slice_route() {
    for samples in [1, 999, AUTO_WINDOW_SAMPLE_CAP + 1] {
        let description = require_ok!(description(samples, 16));
        let mut source = Vec::new();
        for _ in 0..samples {
            push_container(&mut source, 100, 16, ByteOrder::LittleEndian);
        }
        let modality = require_ok!(identity());
        assert_routes_agree(
            &source,
            &description,
            ByteOrder::LittleEndian,
            &modality,
            None,
        );
        let window = require_ok!(auto_window_frame(
            &source,
            &description,
            ByteOrder::LittleEndian,
            &modality,
            None
        ));
        assert_eq!(window.basis, AutoWindowBasis::Constant);
        assert_eq!(window.center.to_bits(), 100.0_f32.to_bits());
        assert_eq!(window.width.to_bits(), 1.0_f32.to_bits());
    }
}

/// AC3, the background basis. Every sample is left out, stored zeros alone
/// and the padding range alone, so the window maps the largest left-out
/// modality value to the output minimum.
#[test]
fn frame_route_background_basis_matches_the_whole_slice_route() {
    let padding = StoredRange {
        low: Stored(5.0),
        high: Stored(5.0),
    };
    for samples in [5, AUTO_WINDOW_SAMPLE_CAP + 1] {
        // All stored zeros, no padding declared.
        let description = require_ok!(description(samples, 16));
        let mut zeros = Vec::new();
        for _ in 0..samples {
            push_container(&mut zeros, 0, 16, ByteOrder::LittleEndian);
        }
        let modality = require_ok!(identity());
        assert_routes_agree(
            &zeros,
            &description,
            ByteOrder::LittleEndian,
            &modality,
            None,
        );
        let window = require_ok!(auto_window_frame(
            &zeros,
            &description,
            ByteOrder::LittleEndian,
            &modality,
            None
        ));
        assert_eq!(window.basis, AutoWindowBasis::Background);

        // All padding, the range declared.
        let mut pads = Vec::new();
        for _ in 0..samples {
            push_container(&mut pads, 5, 16, ByteOrder::LittleEndian);
        }
        assert_routes_agree(
            &pads,
            &description,
            ByteOrder::LittleEndian,
            &modality,
            Some(padding),
        );
        let window = require_ok!(auto_window_frame(
            &pads,
            &description,
            ByteOrder::LittleEndian,
            &modality,
            Some(padding)
        ));
        assert_eq!(window.basis, AutoWindowBasis::Background);
    }
}

/// AC3b, one hand-computed window over the cap.
///
/// 1,048,577 stored samples, all `Stored(100.0)`, identity modality, no
/// padding, 16-bit little endian. The stride is
/// 1,048,577.div_ceil(2^20) = 2, so the reads are indices 0, 2, 4 up to and
/// including 1,048,576, which is 1,048,577.div_ceil(2) = 524,289 counted
/// values. The percentiles are equal, so the basis is `Constant`, centre
/// 100, width 1, low = high = 100. The counted figure discriminates a
/// stride of 1, which reads 1,048,577, a stride of 3, which reads 349,526,
/// and an offset of 1, which reads 524,288.
#[test]
fn frame_route_over_the_cap_matches_the_hand_computed_window() {
    let samples: usize = 1_048_577;
    assert_eq!(samples.div_ceil(AUTO_WINDOW_SAMPLE_CAP), 2, "the stride");
    assert_eq!(samples.div_ceil(2), 524_289, "the counted values");
    let description = require_ok!(description(samples, 16));
    let mut source = Vec::new();
    for _ in 0..samples {
        push_container(&mut source, 100, 16, ByteOrder::LittleEndian);
    }
    let modality = require_ok!(identity());
    let window = require_ok!(auto_window_frame(
        &source,
        &description,
        ByteOrder::LittleEndian,
        &modality,
        None
    ));
    assert_eq!(window.counted, 524_289);
    assert_eq!(window.frames, 1);
    assert_eq!(window.basis, AutoWindowBasis::Constant);
    assert_eq!(window.center.to_bits(), 100.0_f32.to_bits());
    assert_eq!(window.width.to_bits(), 1.0_f32.to_bits());
    assert_eq!(window.low.to_bits(), 100.0_f32.to_bits());
    assert_eq!(window.high.to_bits(), 100.0_f32.to_bits());
}

/// AC6, the frame route's refusals. A source that is not the one described
/// frame, a failing sample count, and the checked byte multiplication
/// refusing the 2^31 by 2^31 32-bit frame before any read and without any
/// huge allocation.
#[test]
fn frame_route_refuses_a_source_that_is_not_one_described_frame() {
    let description = require_ok!(description(4, 16));
    let modality = require_ok!(identity());
    // Four 16-bit samples need eight bytes. Seven and nine both refuse.
    assert_eq!(
        auto_window_frame(
            &[0; 7],
            &description,
            ByteOrder::LittleEndian,
            &modality,
            None
        ),
        Err(AutoWindowError::FrameRead)
    );
    assert_eq!(
        auto_window_frame(
            &[0; 9],
            &description,
            ByteOrder::LittleEndian,
            &modality,
            None
        ),
        Err(AutoWindowError::FrameRead)
    );

    // The 2^31 by 2^31 frame in a 32-bit container describes 2^62 samples,
    // and 2^62 times 4 bytes overflows usize, so the checked byte
    // multiplication refuses before any read. The empty source is never
    // inspected and nothing frame-sized is ever allocated.
    let wide = require_ok!(wide_description());
    assert_eq!(
        auto_window_frame(&[], &wide, ByteOrder::LittleEndian, &modality, None),
        Err(AutoWindowError::FrameRead)
    );

    // A description whose sample count fails, PS3.3 C.7.6.3's 4:2:2 rule
    // refusing an odd Columns, maps to `FrameRead` at the library. The
    // viewer keeps its own check and answers `Attribute`.
    let odd_chroma = require_ok!(odd_chroma_description());
    assert_eq!(
        auto_window_frame(&[], &odd_chroma, ByteOrder::LittleEndian, &modality, None),
        Err(AutoWindowError::FrameRead)
    );
}

/// The 2^31 by 2^31 frame of the AC6 refusal, 32-bit containers.
fn wide_description() -> Result<StoredPixelDescription, PixelError> {
    let dimensions = ImageDimensions::new(2_147_483_648, 2_147_483_648)?;
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)?;
    let bits = StoredBits::new(32, 32, 31, PixelRepresentation::Unsigned)?;
    Ok(StoredPixelDescription::new(dimensions, layout, bits))
}

/// A YbrFull422 layout over an odd Columns, whose sample count refuses,
/// PS3.3 C.7.6.3's 4:2:2 chroma alignment.
fn odd_chroma_description() -> Result<StoredPixelDescription, PixelError> {
    let dimensions = ImageDimensions::new(2, 3)?;
    let layout = SampleLayout::new(
        3,
        PhotometricInterpretation::YbrFull422,
        Some(PlanarConfiguration::Interleaved),
    )?;
    let bits = StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?;
    Ok(StoredPixelDescription::new(dimensions, layout, bits))
}
