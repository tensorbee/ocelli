//! F-047 stack scroll.
//!
//! Stored order is the order of the `FrameKey` list. Image position is not
//! an argument, so this file cannot sort by it. Prefetch radius is one.
//! A miss returns no samples. `scroll_by` clamps.
//!
//! F-279 makes the constructor checked, so the fixture grid is one row by
//! three columns and every frame's three sample bytes agree with it.

use ocelli_cache::{
    ContentId, DecodedFrame, FrameKey, FrameSource, ImageCache, SeriesId, ShapeError,
    ShapeRejection,
};
use ocelli_pixel::{
    ImageDimensions, ImageOrientationPatient, ImagePlane, ImagePositionPatient,
    PhotometricInterpretation, PixelError, PixelRepresentation, PixelSpacing, SampleLayout,
    StoredBits, StoredPixelDescription,
};
use ocelli_viewport::scroll::{ScrollError, StackSequence};

fn key(instance: u32) -> FrameKey {
    FrameKey::new(SeriesId(1), instance, 0)
}

/// Why a fixture frame or its attributes were refused, named for the failure
/// output.
enum FixtureError {
    /// A description, layout or plane helper refused its own attributes.
    Pixel(PixelError),
    /// The constructor refused the assembled frame.
    Shape(ShapeError),
}

// The test harness reads these payloads through Debug. An explicit formatter
// retains both underlying reasons without a dead-code lint allowance.
impl core::fmt::Debug for FixtureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Pixel(error) => f.debug_tuple("Pixel").field(error).finish(),
            Self::Shape(error) => f.debug_tuple("Shape").field(error).finish(),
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

fn description() -> Result<StoredPixelDescription, PixelError> {
    // F-279: the constructor refuses a disagreeing buffer, so the grid is
    // one row by three columns, three bytes at an 8-bit container, which is
    // the length every fixture's samples carry. The scroll semantics under
    // test do not read the grid's shape.
    let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None)?;
    let bits = StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned)?;
    Ok(StoredPixelDescription::new(
        ImageDimensions::new(1, 3)?,
        layout,
        bits,
    ))
}

fn plane() -> Result<ImagePlane, PixelError> {
    ImagePlane::new(
        ImagePositionPatient::new([0.0, 0.0, 0.0])?,
        ImageOrientationPatient::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])?,
        PixelSpacing::new(1.0, 1.0)?,
        ImageDimensions::new(1, 3)?,
    )
}

fn frame(samples: Vec<u8>) -> Result<DecodedFrame, FixtureError> {
    Ok(DecodedFrame::new(description()?, plane()?, samples)?)
}

/// The content id of `encoded` under one SOP Instance UID and transfer
/// syntax, the same fields `source` presents.
fn content(encoded: &[u8]) -> ContentId {
    ContentId::of(b"2.25.13", b"1.2.840.10008.1.2.1", encoded)
}

/// What a caller that decoded `encoded` presents to the lookup, with the
/// description and plane `frame` builds.
fn source(encoded: &[u8]) -> Result<FrameSource, PixelError> {
    Ok(FrameSource {
        content: content(encoded),
        description: description()?,
        plane: plane()?,
    })
}

#[test]
fn stored_order_is_not_sorted_by_key() {
    // Instance numbers 2, 0, 1 would sort as 0, 1, 2. Scroll follows the
    // list. A position sort of z = 1, 2, 0 would be a different order, and
    // this type has no position to read.
    let keys = [key(2), key(0), key(1)];
    let mut sequence = StackSequence::new(&keys);
    assert_eq!(sequence.index(), Some(0));
    assert_eq!(sequence.displayed_key(), Some(key(2)));
    sequence.scroll_by(1);
    assert_eq!(sequence.index(), Some(1));
    assert_eq!(sequence.displayed_key(), Some(key(0)));
    sequence.scroll_by(1);
    assert_eq!(sequence.index(), Some(2));
    assert_eq!(sequence.displayed_key(), Some(key(1)));
}

#[test]
fn prefetch_radius_is_one() {
    let keys = [key(10), key(20), key(30)];
    let mut sequence = StackSequence::new(&keys);
    assert_eq!(sequence.displayed_key(), Some(key(10)));
    assert_eq!(sequence.prefetch_keys(), [None, Some(key(20))]);
    sequence.scroll_by(1);
    assert_eq!(sequence.displayed_key(), Some(key(20)));
    assert_eq!(sequence.prefetch_keys(), [Some(key(10)), Some(key(30))]);
    sequence.scroll_by(1);
    assert_eq!(sequence.displayed_key(), Some(key(30)));
    assert_eq!(sequence.prefetch_keys(), [Some(key(20)), None]);
}

#[test]
fn a_miss_returns_no_neighbour_bytes() -> Result<(), FixtureError> {
    let keys = [key(10), key(20), key(30)];
    let mut sequence = StackSequence::new(&keys);
    sequence.scroll_by(1);
    let mut cache = ImageCache::new(64);
    let admitted = cache.insert(keys[0], content(b"first instance"), frame(vec![1, 2, 3])?);
    assert!(admitted.is_empty());
    let admitted = cache.insert(keys[2], content(b"third instance"), frame(vec![4, 5, 6])?);
    assert!(admitted.is_empty());
    let samples = sequence.samples_for_upload(&mut cache, &source(b"second instance")?);
    assert!(matches!(samples, Err(ScrollError::NotResident)));
    Ok(())
}

#[test]
fn a_resident_frame_returns_its_own_samples() -> Result<(), FixtureError> {
    let keys = [key(10), key(20), key(30)];
    let mut sequence = StackSequence::new(&keys);
    sequence.scroll_by(1);
    let mut cache = ImageCache::new(64);
    let admitted = cache.insert(keys[1], content(b"second instance"), frame(vec![7, 8, 9])?);
    assert!(admitted.is_empty());
    let samples = sequence.samples_for_upload(&mut cache, &source(b"second instance")?);
    assert!(samples.is_ok());
    match samples {
        Ok(bytes) => assert_eq!(bytes, &[7, 8, 9]),
        Err(_) => unreachable!("asserted immediately above"),
    }
    Ok(())
}

#[test]
fn a_stale_source_is_refused_and_a_matching_one_is_served() -> Result<(), FixtureError> {
    // F-224: the scroll lookup presents the source the displayed frame was
    // decoded from. A frame from other bytes is refused with `Stale` and
    // never serves its samples, which rejects mapping `Stale` to a hit.
    let keys = [key(10), key(20), key(30)];
    let mut sequence = StackSequence::new(&keys);
    sequence.scroll_by(1);
    let mut cache = ImageCache::new(64);
    let admitted = cache.insert(keys[1], content(b"second instance"), frame(vec![7, 8, 9])?);
    assert!(admitted.is_empty());

    let samples = sequence.samples_for_upload(&mut cache, &source(b"second instance")?);
    assert_eq!(samples, Ok(&[7_u8, 8, 9][..]));

    let stale = sequence.samples_for_upload(&mut cache, &source(b"re-encoded bytes")?);
    assert_eq!(stale, Err(ScrollError::Stale));
    Ok(())
}

#[test]
fn scroll_by_clamps_and_an_empty_sequence_is_empty() -> Result<(), FixtureError> {
    let keys = [key(10), key(20), key(30)];
    let mut sequence = StackSequence::new(&keys);
    sequence.scroll_by(-1);
    assert_eq!(sequence.index(), Some(0));
    sequence.scroll_by(5);
    assert_eq!(sequence.index(), Some(2));
    sequence.scroll_by(1);
    assert_eq!(sequence.index(), Some(2));
    sequence.scroll_by(-10);
    assert_eq!(sequence.index(), Some(0));
    assert_eq!(sequence.displayed_key(), Some(key(10)));

    let empty = StackSequence::new(&[]);
    assert_eq!(empty.index(), None);
    assert_eq!(empty.displayed_key(), None);
    assert_eq!(empty.prefetch_keys(), [None, None]);
    let mut cache = ImageCache::new(64);
    assert!(matches!(
        empty.samples_for_upload(&mut cache, &source(b"second instance")?),
        Err(ScrollError::Empty)
    ));
    let mut empty = empty;
    empty.scroll_by(3);
    assert!(matches!(
        empty.samples_for_upload(&mut cache, &source(b"second instance")?),
        Err(ScrollError::Empty)
    ));
    Ok(())
}
