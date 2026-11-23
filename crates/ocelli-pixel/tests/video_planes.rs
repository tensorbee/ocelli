//! Tight copied-plane fixtures, WebCodecs default layout and PS3.3 C.7.6.3.1.2.

use ocelli_pixel::{
    ColorTransform, DecodedLayout, DecodedPhotometric, DisplayScale, PhotometricInterpretation,
    PixelDataEncoding, PixelError, PlanarConfiguration, Rgb, SampleLayout, VideoPlaneFormat,
    VideoPlanes, video_plane_layout, video_planes_from_copy,
};

const Y: [u8; 16] = [
    16, 89, 162, 235, 20, 40, 60, 80, 100, 120, 140, 160, 180, 200, 220, 235,
];
const CB: [u8; 4] = [10, 20, 30, 40];
const CR: [u8; 4] = [50, 60, 70, 80];

fn planar() -> Vec<u8> {
    [Y.as_slice(), CB.as_slice(), CR.as_slice()].concat()
}

fn transform(bits: u16) -> Result<ColorTransform, PixelError> {
    ColorTransform::resolve(
        SampleLayout::new(
            3,
            PhotometricInterpretation::YbrPartial420,
            Some(PlanarConfiguration::Interleaved),
        )?,
        PixelDataEncoding::Encapsulated,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    )?
    .with_sample_scale(DisplayScale::from_bits(bits)?)
}

#[test]
fn tight_layouts_have_hand_computed_ranges_and_checked_sizes() {
    let i420 = video_plane_layout(VideoPlaneFormat::I420, 4, 4)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!((i420.luma.start, i420.luma.end), (0, 16));
    assert_eq!((i420.chroma.start, i420.chroma.end), (16, 20));
    assert_eq!(i420.cr.map(|r| (r.start, r.end)), Some((20, 24)));
    assert_eq!(i420.required_bytes(), 24);
    let nv12 = video_plane_layout(VideoPlaneFormat::Nv12, 4, 4)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(
        (nv12.chroma.start, nv12.chroma.end, nv12.cr),
        (16, 24, None)
    );
    assert_eq!(nv12.required_bytes(), 24);
    let ten = video_plane_layout(VideoPlaneFormat::I420P10, 4, 4)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!((ten.luma.start, ten.luma.end), (0, 32));
    assert_eq!((ten.chroma.start, ten.chroma.end), (32, 40));
    assert_eq!(ten.cr.map(|r| (r.start, r.end)), Some((40, 48)));
    assert_eq!(ten.required_bytes(), 48);
    for format in [
        VideoPlaneFormat::I420,
        VideoPlaneFormat::Nv12,
        VideoPlaneFormat::I420P10,
    ] {
        assert_eq!(
            video_plane_layout(format, usize::MAX, 2),
            Err(PixelError::LengthOverflow)
        );
    }
    assert_eq!(
        video_plane_layout(VideoPlaneFormat::I420P10, usize::MAX / 2 + 1, 1),
        Err(PixelError::LengthOverflow)
    );
    assert_eq!(
        video_plane_layout(VideoPlaneFormat::I420, usize::MAX / 2, 2),
        Err(PixelError::LengthOverflow)
    );
}

#[test]
fn copied_planes_preserve_offsets_endianness_and_existing_conversion() {
    let i420 = planar();
    let mut nv12 = Y.to_vec();
    for (cb, cr) in CB.into_iter().zip(CR) {
        nv12.extend([cb, cr]);
    }
    let ten: Vec<u8> = i420
        .iter()
        .flat_map(|v| (u16::from(*v) * 4).to_le_bytes())
        .collect();
    let mut words = Vec::with_capacity(40);
    let pointer = words.as_ptr();
    let capacity = words.capacity();
    let eight = transform(8).unwrap_or_else(|error| unreachable!("{error:?}"));
    let ten_transform = transform(10).unwrap_or_else(|error| unreachable!("{error:?}"));
    let mut results = [[Rgb::BLACK; 16]; 3];
    for ((format, bytes), destination) in [
        (VideoPlaneFormat::I420, &i420),
        (VideoPlaneFormat::Nv12, &nv12),
        (VideoPlaneFormat::I420P10, &ten),
    ]
    .into_iter()
    .zip(results.iter_mut())
    {
        let planes = video_planes_from_copy(&mut words, bytes, format, 4, 4)
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        match &planes {
            VideoPlanes::I420 { y, cb, cr } => {
                assert_eq!(*y, Y);
                assert_eq!(*cb, CB);
                assert_eq!(*cr, CR);
            }
            VideoPlanes::Nv12 {
                y,
                interleaved_chroma,
            } => {
                assert_eq!(*y, Y);
                assert_eq!(*interleaved_chroma, [10, 50, 20, 60, 30, 70, 40, 80]);
            }
            VideoPlanes::I420P10 { y, cb, cr } => {
                assert_eq!(y.last(), Some(&940));
                assert_eq!(*cb, [40, 80, 120, 160]);
                assert_eq!(*cr, [200, 240, 280, 320]);
            }
        }
        let transform = if format == VideoPlaneFormat::I420P10 {
            &ten_transform
        } else {
            &eight
        };
        transform
            .map_video_planes(&planes, 4, destination)
            .unwrap_or_else(|error| unreachable!("{error:?}"));
    }
    assert_eq!(words.as_ptr(), pointer);
    assert_eq!(words.capacity(), capacity);
    let [first, second, third] = results;
    for ((first, second), third) in first.into_iter().zip(second).zip(third) {
        let bits = |p: Rgb| [p.r.to_bits(), p.g.to_bits(), p.b.to_bits()];
        assert_eq!(bits(first), bits(second));
        assert_eq!(bits(first), bits(third));
    }
}

#[test]
fn eight_bit_views_do_not_touch_words_and_short_copies_preserve_workspace() {
    let mut words = vec![123, 456];
    let pointer = words.as_ptr();
    let capacity = words.capacity();
    let copy = planar();
    for format in [VideoPlaneFormat::I420, VideoPlaneFormat::Nv12] {
        let _ = video_planes_from_copy(&mut words, &copy, format, 4, 4)
            .unwrap_or_else(|error| unreachable!("{error:?}"));
        assert_eq!(words, [123, 456]);
        assert_eq!(words.as_ptr(), pointer);
        assert_eq!(words.capacity(), capacity);
    }
    for format in [
        VideoPlaneFormat::I420,
        VideoPlaneFormat::Nv12,
        VideoPlaneFormat::I420P10,
    ] {
        assert_eq!(
            video_planes_from_copy(&mut words, copy.get(..10).unwrap_or(&[]), format, 4, 4),
            Err(PixelError::SourceLength)
        );
        assert_eq!(words, [123, 456]);
    }
}

#[test]
fn trailing_empty_and_odd_copies_retain_library_validation_order() {
    let mut words = Vec::new();
    let mut copy = planar();
    copy.extend([99, 100, 101]);
    let planes = video_planes_from_copy(&mut words, &copy, VideoPlaneFormat::I420, 4, 4)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(
        planes,
        VideoPlanes::I420 {
            y: &Y,
            cb: &CB,
            cr: &CR
        }
    );
    let planes = video_planes_from_copy(&mut words, &[], VideoPlaneFormat::I420, 0, 0)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let eight = transform(8).unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(
        eight.map_video_planes(&planes, 0, &mut []),
        Err(PixelError::SubsampledChromaAlignment)
    );
    // Legacy layout floors chroma dimensions. Conversion remains the even-grid authority.
    let odd = [0; 11];
    let planes = video_planes_from_copy(&mut words, &odd, VideoPlaneFormat::I420, 3, 3)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(
        eight.map_video_planes(&planes, 3, &mut [Rgb::BLACK; 9]),
        Err(PixelError::SubsampledChromaAlignment)
    );
    // The old word path assembles all complete words, including permitted trailing data.
    let ten = [0; 51];
    let _ = video_planes_from_copy(&mut words, &ten, VideoPlaneFormat::I420P10, 4, 4)
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(words.len(), 25);
}
