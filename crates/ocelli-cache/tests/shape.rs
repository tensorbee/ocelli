//! F-279 AC4, the decoded frame constructor's shape acceptance fixtures.
//!
//! Every row states the contract `DecodedFrame::new` must hold before a frame
//! is admitted to the decoded tier: the sample buffer is exactly the
//! description's sample count times its container bytes, the description
//! admits a frame at all, and the plane's grid is the description's grid. On
//! refusal the constructor returns `Err(ShapeRejection)`, naming the reason
//! with expected and actual, and handing the caller's buffer back, because
//! HLD section 20's rule is that a caller's buffer is not thrown away.
//!
//! Expected values are hand-computed from DICOM PS3.3 C.7.6.3 (Bits Allocated
//! is the sample container, Planar Configuration orders samples) and
//! PS3.3 C.7.6.3.1.2 (a 4:2:2 layout subsamples chroma two to one
//! horizontally and stores each pixel pair as `Y1 Y2 Cb Cr`, so a frame is
//! `Rows * Columns * 2` bytes and not `* 3`), plus the approved plan's own
//! hand math. They are derived from the specification, never from the
//! proposed implementation, HLD 27.2 R2.
//!
//! The expected length is the unpadded decoded length. The even pad is a
//! transfer-layer rule about encoded fragments, which the decoder strips
//! before the cache sees samples, per the tree's own decode contract:
//! `StoredPixelDescription::unpack` requires the destination to be exactly
//! the sample count (`stored_pixel.rs` 334 to 336) and the source to be
//! exactly the sample count times the container bytes (341 to 343), and the
//! native decoder's per-frame output is the unpadded length
//! (`native.rs` 130 to 140). No copy of PS3.5 was read, so this decision
//! cites the tree's decode contract and says so. The approved plan cites
//! these same branches at 316 to 326 and 130 to 134, their positions in the
//! plan's own base, and the line numbers have moved with the composed tree.
//!
//! The checks run description first, then byte count, then plane, N5 of the
//! approved plan. Rows that disagree in more than one respect pin that
//! order.
//!
//! This file is written before the production shape check exists. It does
//! not compile against today's infallible constructor, and a missing-symbol
//! compiler error is scaffold evidence only, not a semantic RED. After the
//! scaffold lands, the plan's two semantic mutations are the RED controls:
//! a length comparison mutated to accept `actual <= expected` dies on the
//! 8-against-16 row, and one mutated to accept `actual >= expected` dies on
//! the 10-against-9 and 24-against-16 rows. Then restore.

use ocelli_cache::{Budgeted, DecodedFrame, ShapeError, ShapeRejection};
use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient,
    PhotometricInterpretation, PixelError, PixelRepresentation, PixelSpacing, PlanarConfiguration,
    SampleLayout, StoredBits, StoredPixelDescription,
};

/// Why a fixture row stopped, named for the failure output.
enum FixtureError {
    /// A description or plane helper refused its own attributes.
    Pixel(PixelError),
    /// The constructor refused a frame a row expected to be accepted.
    Shape(ShapeError),
    /// The constructor accepted a frame a row expected to be refused.
    FrameAccepted,
}

// The test harness reads these payloads through Debug. An explicit formatter
// retains both underlying reasons without a dead-code lint allowance.
impl core::fmt::Debug for FixtureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Pixel(error) => f.debug_tuple("Pixel").field(error).finish(),
            Self::Shape(error) => f.debug_tuple("Shape").field(error).finish(),
            Self::FrameAccepted => f.write_str("FrameAccepted"),
        }
    }
}

impl From<PixelError> for FixtureError {
    fn from(error: PixelError) -> Self {
        Self::Pixel(error)
    }
}

impl From<ShapeRejection> for FixtureError {
    fn from(rejection: ShapeRejection) -> Self {
        Self::Shape(rejection.error)
    }
}

fn dims(rows: u32, columns: u32) -> Result<ImageDimensions, PixelError> {
    ImageDimensions::new(rows, columns)
}

/// A one-sample MONOCHROME2 description, unsigned, High Bit Bits Stored minus one.
fn mono(rows: u32, columns: u32, bits_allocated: u8) -> Result<StoredPixelDescription, PixelError> {
    Ok(StoredPixelDescription::new(
        dims(rows, columns)?,
        SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)?,
        StoredBits::new(
            bits_allocated,
            bits_allocated,
            bits_allocated - 1,
            PixelRepresentation::Unsigned,
        )?,
    ))
}

/// A three-sample RGB description with the given Planar Configuration.
fn rgb(
    rows: u32,
    columns: u32,
    planar: PlanarConfiguration,
) -> Result<StoredPixelDescription, PixelError> {
    Ok(StoredPixelDescription::new(
        dims(rows, columns)?,
        SampleLayout::new(3, PhotometricInterpretation::Rgb, Some(planar))?,
        StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?,
    ))
}

/// A YBR_FULL_422 description, which is stored interleaved, PS3.3 C.7.6.3.1.2.
fn ybr422(rows: u32, columns: u32) -> Result<StoredPixelDescription, PixelError> {
    Ok(StoredPixelDescription::new(
        dims(rows, columns)?,
        SampleLayout::new(
            3,
            PhotometricInterpretation::YbrFull422,
            Some(PlanarConfiguration::Interleaved),
        )?,
        StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?,
    ))
}

/// A YBR_PARTIAL_422 description, the video-range 4:2:2 space.
fn ybr_partial_422(rows: u32, columns: u32) -> Result<StoredPixelDescription, PixelError> {
    Ok(StoredPixelDescription::new(
        dims(rows, columns)?,
        SampleLayout::new(
            3,
            PhotometricInterpretation::YbrPartial422,
            Some(PlanarConfiguration::Interleaved),
        )?,
        StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?,
    ))
}

/// A YBR_PARTIAL_420 description, the PS3.5 8.2 video space with no stored
/// form. It is still a subsampled layout, so an odd Columns admits no frame.
fn ybr_partial_420(rows: u32, columns: u32) -> Result<StoredPixelDescription, PixelError> {
    Ok(StoredPixelDescription::new(
        dims(rows, columns)?,
        SampleLayout::new(
            3,
            PhotometricInterpretation::YbrPartial420,
            Some(PlanarConfiguration::Interleaved),
        )?,
        StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?,
    ))
}

fn plane_for(rows: u32, columns: u32) -> Result<ImagePlane, PixelError> {
    ImagePlane::new(
        ImagePositionPatient::new([0.0, 0.0, 0.0])?,
        ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])?,
        PixelSpacing::new(1.0, 1.0)?,
        dims(rows, columns)?,
    )
}

/// A row's constructor call must have been refused. The buffer the refusal
/// carries is asserted by the row itself.
fn rejection_of(
    outcome: Result<DecodedFrame, ShapeRejection>,
) -> Result<ShapeRejection, FixtureError> {
    match outcome {
        Ok(_) => Err(FixtureError::FrameAccepted),
        Err(rejection) => Ok(rejection),
    }
}

/// The refusal names `Length` with both literals, expected before actual.
/// Swapping the two fields, or naming only one, dies here.
fn assert_length(rejection: &ShapeRejection, expected: usize, actual: usize) {
    assert!(
        matches!(rejection.error, ShapeError::Length { expected: e, actual: a }
            if e == expected && a == actual),
        "expected Length {{ expected: {expected}, actual: {actual} }}, got {:?}",
        rejection.error
    );
}

/// The refusal names `Description` carrying the given pixel error.
fn assert_description(rejection: &ShapeRejection, expected: PixelError) {
    assert!(
        matches!(rejection.error, ShapeError::Description(error) if error == expected),
        "expected Description({expected:?}), got {:?}",
        rejection.error
    );
}

/// The refusal names `PlaneDimensions` with the description's grid first and
/// the plane's grid second.
fn assert_plane_grid(
    rejection: &ShapeRejection,
    expected: ImageDimensions,
    actual: ImageDimensions,
) {
    assert!(
        matches!(rejection.error, ShapeError::PlaneDimensions { expected: e, actual: a }
            if e == expected && a == actual),
        "expected PlaneDimensions {{ expected: {expected:?}, actual: {actual:?} }}, got {:?}",
        rejection.error
    );
}

#[test]
fn a_grayscale_frame_of_exact_length_is_accepted_and_keeps_its_bytes() -> Result<(), FixtureError> {
    // 3 rows x 3 columns = 9 pixels, Samples per Pixel 1 for MONOCHROME2
    // (PS3.3 C.7.6.3.1), an 8-bit Bits Allocated is a 1-byte container
    // (PS3.3 C.7.6.3): 9 x 1 x 1 = 9 bytes.
    let description = mono(3, 3, 8)?;
    let contents: Vec<u8> = Vec::from([9_u8, 8, 7, 6, 5, 4, 3, 2, 1]);
    let frame = DecodedFrame::new(description, plane_for(3, 3)?, contents.clone())?;
    assert_eq!(
        frame.samples(),
        contents.as_slice(),
        "the admitted frame keeps the caller's bytes"
    );
    assert_eq!(frame.description(), description);
    assert_eq!(frame.plane().dimensions(), dims(3, 3)?);
    // The budget charges the buffer the caller passed, section 20, so the
    // admitted frame's byte count is the buffer's own length.
    assert_eq!(frame.bytes(), 9);

    // 4 rows x 3 columns = 12 pixels x 1 sample x 2 bytes = 24 bytes, the
    // tilt route's shape.
    let frame = DecodedFrame::new(mono(4, 3, 16)?, plane_for(4, 3)?, vec![0_u8; 24])?;
    assert_eq!(frame.bytes(), 24);

    // 2 rows x 2 columns = 4 pixels x 1 sample x 4 bytes = 16 bytes, the
    // 32-bit container.
    let frame = DecodedFrame::new(mono(2, 2, 32)?, plane_for(2, 2)?, vec![0_u8; 16])?;
    assert_eq!(frame.bytes(), 16);
    Ok(())
}

#[test]
fn a_short_or_long_grayscale_buffer_is_refused_with_both_lengths_named() -> Result<(), FixtureError>
{
    let description = mono(3, 3, 8)?;
    // 10 bytes against the description's 9, the first own-101 legacy
    // diagnostic input. The legacy constructor admitted this frame and
    // surfaced the disagreement later at `unpack`'s SourceLength, after the
    // frame was resident and budget-charged.
    let contents: Vec<u8> = Vec::from([0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(3, 3)?,
        contents.clone(),
    ))?;
    assert_length(&rejection, 9, 10);
    assert_eq!(
        rejection.samples.as_slice(),
        contents.as_slice(),
        "the caller's buffer comes back unmodified"
    );

    // 8 bytes is one byte short. The comparison is exact, so this row dies
    // on a comparison mutated to accept actual <= expected.
    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(3, 3)?,
        vec![0_u8; 8],
    ))?;
    assert_length(&rejection, 9, 8);
    Ok(())
}

#[test]
fn a_refusal_returns_the_callers_own_buffer_not_a_copy() -> Result<(), FixtureError> {
    // HLD section20 requires the original allocation back for every reason.
    // A nonempty buffer makes pointer and capacity preservation observable
    // for Length, Description and PlaneDimensions separately.
    for (name, description, plane, error) in [
        (
            "length",
            mono(3, 3, 8)?,
            plane_for(3, 3)?,
            ShapeError::Length {
                expected: 9,
                actual: 10,
            },
        ),
        (
            "description",
            ybr422(2, 3)?,
            plane_for(2, 3)?,
            ShapeError::Description(PixelError::SubsampledChromaAlignment),
        ),
        (
            "plane",
            mono(2, 5, 8)?,
            plane_for(1, 10)?,
            ShapeError::PlaneDimensions {
                expected: dims(2, 5)?,
                actual: dims(1, 10)?,
            },
        ),
    ] {
        let contents = [0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        let mut original = Vec::with_capacity(16);
        original.extend_from_slice(&contents);
        let pointer = original.as_ptr();
        let capacity = original.capacity();
        let length = original.len();
        let rejection = rejection_of(DecodedFrame::new(description, plane, original))?;
        assert_eq!(rejection.error, error, "{name} refusal");
        assert!(
            std::ptr::eq(rejection.samples.as_ptr(), pointer),
            "{name} returned a different allocation"
        );
        assert_eq!(rejection.samples.capacity(), capacity, "{name} capacity");
        assert_eq!(rejection.samples.len(), length, "{name} length");
        assert_eq!(rejection.samples.as_slice(), contents, "{name} bytes");
    }
    Ok(())
}

#[test]
fn the_tilt_shape_refuses_a_buffer_one_container_off() -> Result<(), FixtureError> {
    // The 4 by 3 sixteen-bit tilt shape is 24 bytes, accepted above, so 23
    // and 25 refuse. The pair pins the exact comparison at the two-byte
    // container.
    let description = mono(4, 3, 16)?;
    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(4, 3)?,
        vec![0_u8; 23],
    ))?;
    assert_length(&rejection, 24, 23);
    assert_eq!(rejection.samples.len(), 23);

    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(4, 3)?,
        vec![0_u8; 25],
    ))?;
    assert_length(&rejection, 24, 25);
    assert_eq!(rejection.samples.len(), 25);
    Ok(())
}

#[test]
fn interleaved_rgb_counts_three_bytes_per_pixel() -> Result<(), FixtureError> {
    // Planar Configuration 0, RGBRGB order (PS3.3 C.7.6.3, (0028,0006)).
    // 2 rows x 2 columns = 4 pixels x 3 samples x 1 byte = 12 bytes.
    let description = rgb(2, 2, PlanarConfiguration::Interleaved)?;
    let contents: Vec<u8> = Vec::from([0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    let frame = DecodedFrame::new(description, plane_for(2, 2)?, contents.clone())?;
    assert_eq!(frame.samples(), contents.as_slice());

    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(2, 2)?,
        vec![0_u8; 11],
    ))?;
    assert_length(&rejection, 12, 11);
    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(2, 2)?,
        vec![0_u8; 13],
    ))?;
    assert_length(&rejection, 12, 13);
    Ok(())
}

#[test]
fn planar_rgb_counts_the_same_samples_as_interleaved() -> Result<(), FixtureError> {
    // Planar Configuration 1 orders the samples RRR then GGG then BBB
    // (PS3.3 C.7.6.3, (0028,0006)). It changes sample order, not sample
    // count: 4 pixels x 3 samples x 1 byte = 12 bytes here too. A reader
    // that treats value 1 as one sample per pixel computes 4 and is refused.
    let description = rgb(2, 2, PlanarConfiguration::Planar)?;
    let frame = DecodedFrame::new(description, plane_for(2, 2)?, vec![0_u8; 12])?;
    assert_eq!(frame.bytes(), 12);

    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(2, 2)?,
        vec![0_u8; 4],
    ))?;
    assert_length(&rejection, 12, 4);
    Ok(())
}

#[test]
fn a_422_layout_counts_two_stored_samples_per_pixel() -> Result<(), FixtureError> {
    // YBR_FULL_422 subsamples chroma two to one horizontally and stores each
    // pixel pair as Y1 Y2 Cb Cr (PS3.3 C.7.6.3.1.2), so a frame is
    // Rows x Columns x 2 bytes, while Samples per Pixel stays 3 on the wire.
    // 2 rows x 4 columns = 8 pixels x 2 stored samples x 1 byte = 16 bytes.
    let description = ybr422(2, 4)?;
    let contents: Vec<u8> = Vec::from([0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let frame = DecodedFrame::new(description, plane_for(2, 4)?, contents.clone())?;
    assert_eq!(frame.samples(), contents.as_slice());

    // The Samples per Pixel miscount: 8 pixels x 3 = 24 bytes. This row dies
    // on a comparison mutated to accept actual >= expected.
    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(2, 4)?,
        vec![0_u8; 24],
    ))?;
    assert_length(&rejection, 16, 24);

    // The one-byte-per-pixel miscount: 8 pixels x 1 = 8 bytes. This row dies
    // on a comparison mutated to accept actual <= expected.
    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(2, 4)?,
        vec![0_u8; 8],
    ))?;
    assert_length(&rejection, 16, 8);

    // The video-range 4:2:2 space follows the same stored-pair rule:
    // 2 rows x 2 columns = 4 pixels x 2 stored samples x 1 byte = 8 bytes.
    let description = ybr_partial_422(2, 2)?;
    let frame = DecodedFrame::new(description, plane_for(2, 2)?, vec![0_u8; 8])?;
    assert_eq!(frame.bytes(), 8);
    Ok(())
}

#[test]
fn an_odd_column_count_on_a_subsampled_layout_admits_no_frame() -> Result<(), FixtureError> {
    // A 4:2:2 chroma pair cannot be split across an odd column
    // (PS3.3 C.7.6.3.1.2), so the description admits no frame at all and no
    // buffer length exists to compare. The legacy constructor admitted this
    // frame, the third own-101 diagnostic input.
    let rejection = rejection_of(DecodedFrame::new(
        ybr422(2, 3)?,
        plane_for(2, 3)?,
        vec![0_u8; 12],
    ))?;
    assert_description(&rejection, PixelError::SubsampledChromaAlignment);
    assert_eq!(
        rejection.samples.len(),
        12,
        "the caller's buffer comes back unmodified"
    );

    // The plan's row: 4 rows x 3 columns, 12 pixels, odd Columns.
    let rejection = rejection_of(DecodedFrame::new(
        ybr422(4, 3)?,
        plane_for(4, 3)?,
        vec![0_u8; 12],
    ))?;
    assert_description(&rejection, PixelError::SubsampledChromaAlignment);

    // The 4:2:0 video space is a subsampled layout too. 18 is the count a
    // Samples per Pixel reader would compute, 2 x 3 x 3, and it is never
    // compared, because the description refuses first.
    let rejection = rejection_of(DecodedFrame::new(
        ybr_partial_420(2, 3)?,
        plane_for(2, 3)?,
        vec![0_u8; 18],
    ))?;
    assert_description(&rejection, PixelError::SubsampledChromaAlignment);

    // N5's order: the description check runs before the length comparison
    // and the plane comparison, so a refusing description is reported even
    // when the length and the plane disagree too.
    let rejection = rejection_of(DecodedFrame::new(
        ybr422(2, 3)?,
        plane_for(3, 3)?,
        vec![0_u8; 7],
    ))?;
    assert_description(&rejection, PixelError::SubsampledChromaAlignment);
    Ok(())
}

#[test]
fn a_sample_count_above_usize_is_refused_before_the_buffer_is_read() -> Result<(), FixtureError> {
    // Rows and Columns of 4,294,967,295 each, one sample per pixel, a 32-bit
    // Bits Allocated. On a 64-bit host the grid is (2^32 - 1)^2 =
    // 18,446,744,065,119,617,025 samples, which fits u64, and the
    // constructor's own multiply by the 4-byte container gives
    // 73,786,976,260,478,468,100 bytes, which is above
    // u64::MAX = 18,446,744,073,709,551,615. On wasm32 usize is 32 bits and
    // rows times columns already exceeds u32::MAX, so `sample_count` refuses
    // there first. Both word widths refuse with the description error, AC4
    // SM5, and no buffer of either size is ever allocated.
    let rejection = rejection_of(DecodedFrame::new(
        mono(u32::MAX, u32::MAX, 32)?,
        plane_for(u32::MAX, u32::MAX)?,
        Vec::new(),
    ))?;
    assert_description(&rejection, PixelError::LengthOverflow);
    assert_eq!(
        rejection.samples.len(),
        0,
        "the caller's empty buffer comes back empty"
    );
    Ok(())
}

#[test]
fn a_plane_of_other_dimensions_is_refused_with_both_grids() -> Result<(), FixtureError> {
    // 2 rows x 2 columns x 1 sample x 1 byte = 4 bytes, so the buffer agrees
    // with the description and only the plane check can fire, N5.
    let description = mono(2, 2, 8)?;
    let contents: Vec<u8> = Vec::from([3_u8, 1, 4, 1]);
    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(3, 3)?,
        contents.clone(),
    ))?;
    assert_plane_grid(&rejection, dims(2, 2)?, dims(3, 3)?);
    assert_eq!(
        rejection.samples.as_slice(),
        contents.as_slice(),
        "the caller's buffer comes back unmodified"
    );

    // The legacy diagnostic's own input: a 3 by 3 description over a 2 by 4
    // plane with the description's 9 bytes. The legacy constructor admitted
    // it, the second own-101 diagnostic input.
    let rejection = rejection_of(DecodedFrame::new(
        mono(3, 3, 8)?,
        plane_for(2, 4)?,
        vec![0_u8; 9],
    ))?;
    assert_plane_grid(&rejection, dims(3, 3)?, dims(2, 4)?);

    // N5's order: the length comparison runs before the plane comparison, so
    // a disagreeing length is reported even when the plane disagrees too.
    let rejection = rejection_of(DecodedFrame::new(
        description,
        plane_for(3, 3)?,
        vec![0_u8; 5],
    ))?;
    assert_length(&rejection, 4, 5);
    Ok(())
}
