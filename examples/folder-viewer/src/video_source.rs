//! Native source ownership for F-241, and F-242's MPEG-2 session.
//!
//! Eligible H.264 and HEVC sources use VideoToolbox in the macOS viewer.
//! The portable route decodes in the page worker and posts the planes back.
//! The local process decodes MPEG-2 through F-242's Rust session. A local
//! session belongs to its prepared source and decodes its frames one at a time.
use std::io::{self, Write};
use std::sync::Mutex;

use dicom_core::Tag;
use ocelli_codec::video::mpeg2::output::{visible_i420, visible_luma};
use ocelli_codec::video::mpeg2::picture::Frame;
use ocelli_codec::video::mpeg2::session::Mpeg2Session;
use ocelli_codec::video::{
    CodecConfig, ColourDescription, SampleTable, VideoCodec, codec_for_transfer_syntax, demux,
};
use ocelli_dicom::{
    ParseLimits, VideoInstanceDeclarations, has_icc_profile, parse_part10_with_limits,
    prepare_parsed_video_instance,
};
use ocelli_pixel::{
    ColorTransform, DecodedLayout, DecodedPhotometric, DisplayScale, PhotometricInterpretation,
    PixelDataEncoding, PlanarConfiguration, Rgb, SampleLayout, VideoColour,
};

/// The existing video bulk/input ceiling, without depending on the wasm boundary.
pub(crate) const SOURCE_BYTE_CAP: usize = 64 * 1024 * 1024;
const CONVERTED_PIXEL_CAP: usize = SOURCE_BYTE_CAP / size_of::<Rgb>();

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum SourceError {
    #[error("the video source is no longer held")]
    Gone,
    #[error("the video source was replaced while preparation ran")]
    Stale,
    #[error("the video source exceeds its supported size")]
    TooLarge,
    #[error("the video source allocation was refused")]
    Allocation,
    #[error("the cache cannot admit this video source")]
    Cache,
    #[error("the held object does not use a video transfer syntax")]
    NotVideo,
    #[error("the held object is not a supported video instance")]
    Instance,
    /// The MPEG-2 session refused the stream or the frame, named by the
    /// structure it refused and never by a value read from the stream.
    #[error("the MPEG-2 decoder refused the {0}")]
    Mpeg2(&'static str),
    /// The source is decoded by this process, so its stream is not served.
    #[error("the video source is decoded by the local process")]
    NativeProducer,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[error("the platform video decoder refused the output")]
    PlatformOutput,
    #[error("the video sample table was refused: {0}")]
    Demux(&'static str),
    #[error("the video colour declaration is unsupported")]
    Colour,
    #[error("matrix_coefficients {0} is unsupported")]
    Matrix(u16),
    #[error("the video sample depth is unsupported")]
    BitsStored,
    #[error("the video metadata could not be retained without pixel data")]
    Metadata,
}

/// One extracted encoded stream, its authoritative table and metadata-only bytes.
/// Fields stay private so a lease cannot leak an uncharged Arc or mutable owner.
pub(crate) struct PreparedFolderVideo {
    stream: Vec<u8>,
    table: SampleTable,
    uid: &'static str,
    bits_stored: u16,
    declarations: VideoInstanceDeclarations,
    source_icc: bool,
    metadata: Vec<u8>,
    /// The original parse found tags out of order or repeated. The metadata
    /// Part 10 is rewritten in tag order, so its own parse cannot say so.
    tags_out_of_order: bool,
    transform: ColorTransform,
    /// The MPEG-2 session, for a source this process decodes.
    mpeg2: Option<Mpeg2Native>,
    /// The colour the MPEG-2 rule chose once at prepare: the stream's own
    /// description, or none for the PS3.3 default the stream's silence
    /// gives. The facts path reads this stored value.
    mpeg2_colour: Option<ColourDescription>,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    platform: Option<crate::native_video::NativeVideo>,
    charged: usize,
}

/// Whether the decoded Y plane is the frame, plan item 5, or the three
/// planes are converted from YBR_PARTIAL_420.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mpeg2Photometric {
    YbrPartial420,
    Monochrome2,
}

/// One open MPEG-2 session and what its frames are decoded into.
pub(crate) struct Mpeg2Native {
    state: Mutex<Mpeg2State>,
    photometric: Mpeg2Photometric,
    /// The bytes the session and its frames may hold, charged with the
    /// source. The session's retained heap, five coded frames and the
    /// visible planes.
    bound: usize,
}

struct Mpeg2State {
    session: Mpeg2Session,
    /// The last frame the session wrote. A refused decode leaves it as it
    /// was, so it is always the last good frame.
    frame: Frame,
    /// The visible picture as tight I420, reused across frames.
    planes: Vec<u8>,
}

impl PreparedFolderVideo {
    #[cfg(test)]
    pub(crate) fn prepare(input: &[u8]) -> Result<Self, SourceError> {
        Self::prepare_for_viewer(input, false)
    }

    pub(crate) fn prepare_for_viewer(
        input: &[u8],
        native_platform: bool,
    ) -> Result<Self, SourceError> {
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let _ = native_platform;
        if input.len() > SOURCE_BYTE_CAP {
            return Err(SourceError::TooLarge);
        }
        let parsed = parse_part10_with_limits(
            input,
            &ParseLimits {
                decoded_dataset_max: SOURCE_BYTE_CAP,
            },
        )
        .map_err(|_| SourceError::Instance)?;
        // The shared codec registry classifies the transfer syntax before
        // validating video declarations. A malformed genuine video remains
        // a video refusal and must never authorize ordinary-image fallback.
        let codec = codec_for_transfer_syntax(parsed.transfer_syntax().uid())
            .ok_or(SourceError::NotVideo)?;
        let prepared = prepare_parsed_video_instance(&parsed).map_err(|_| SourceError::Instance)?;
        let uid = prepared.transfer_syntax_uid();
        let bits_stored = prepared.bits_stored();
        let declarations = prepared.declarations();
        let mut stream = prepared.into_stream();
        if stream.capacity() > SOURCE_BYTE_CAP {
            return Err(SourceError::TooLarge);
        }
        let table =
            demux(&stream, codec).map_err(|error| SourceError::Demux(error.structure_name()))?;
        let config = table.codec_config();
        let width =
            usize::try_from(config.visible_size.width).map_err(|_| SourceError::TooLarge)?;
        let height =
            usize::try_from(config.visible_size.height).map_err(|_| SourceError::TooLarge)?;
        let pixels = width.checked_mul(height).ok_or(SourceError::TooLarge)?;
        if width == 0
            || height == 0
            || width > crate::colour::BAND_PIXELS
            || pixels > CONVERTED_PIXEL_CAP
            || pixels
                > usize::try_from(crate::preview::MAX_PIXELS).map_err(|_| SourceError::TooLarge)?
            || table.samples().is_empty()
            || u32::try_from(table.samples().len()).is_err()
        {
            return Err(SourceError::TooLarge);
        }
        // ocelli-dicom admits one sample per pixel for a video object only
        // as MONOCHROME2 under an MPEG-2 syntax, PS3.5 8.2.5 and 8.2.6, so
        // that pair is exactly a MONOCHROME2 MPEG-2 file.
        let photometric = if codec == VideoCodec::Mpeg2 && declarations.samples_per_pixel == 1 {
            Mpeg2Photometric::Monochrome2
        } else {
            Mpeg2Photometric::YbrPartial420
        };
        // F-241's 4:2:0 conversion halves the visible size, so a colour
        // MPEG-2 file of an odd size is refused here, when it opens, rather
        // than on every frame. A MONOCHROME2 file draws its Y plane alone,
        // which any size 6.3.3 allows fills.
        if codec == VideoCodec::Mpeg2
            && photometric == Mpeg2Photometric::YbrPartial420
            && (!width.is_multiple_of(2) || !height.is_multiple_of(2))
        {
            return Err(SourceError::Mpeg2(
                "odd visible width or height, which the 4:2:0 conversion cannot halve",
            ));
        }
        let layout = SampleLayout::new(
            3,
            PhotometricInterpretation::YbrPartial420,
            Some(PlanarConfiguration::Interleaved),
        )
        .map_err(|_| SourceError::Colour)?;
        // MPEG-2's colour is the stream's alone, the lead's ruling D1, and a
        // MONOCHROME2 frame meets no matrix, so the stream's
        // matrix_coefficients cannot refuse it. The rule runs once per
        // source, here, and its choice is stored for the facts, which
        // never run it again.
        let mpeg2_colour = if codec == VideoCodec::Mpeg2 {
            mpeg2_stream_colour(config)?
        } else {
            None
        };
        let colour = if codec == VideoCodec::Mpeg2 {
            match photometric {
                Mpeg2Photometric::Monochrome2 => None,
                Mpeg2Photometric::YbrPartial420 => mpeg2_colour.map(|colour| VideoColour {
                    matrix_coefficients: colour.matrix_coefficients,
                    full_range: colour.full_range,
                }),
            }
        } else {
            config.colour.map(|colour| VideoColour {
                matrix_coefficients: colour.matrix_coefficients,
                full_range: colour.full_range,
            })
        };
        let transform = ColorTransform::resolve(
            layout,
            PixelDataEncoding::Encapsulated,
            DecodedPhotometric::Preserved,
            DecodedLayout::Preserved,
            None,
        )
        .map_err(|_| SourceError::Colour)?
        .with_video_colour(colour)
        .map_err(|error| match error {
            ocelli_pixel::PixelError::UnsupportedMatrixCoefficients(value) => {
                SourceError::Matrix(value)
            }
            _ => SourceError::Colour,
        })?
        .with_sample_scale(
            DisplayScale::from_bits(bits_stored).map_err(|_| SourceError::BitsStored)?,
        )
        .map_err(|_| SourceError::BitsStored)?;
        let mpeg2 = if codec == VideoCodec::Mpeg2 {
            let native = Mpeg2Native::open(&table, &stream, photometric, width, height)?;
            // The session holds its own copy, so the stream is held once.
            stream = Vec::new();
            Some(native)
        } else {
            None
        };
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let platform = if native_platform {
            crate::native_video::NativeVideo::open(&table, &stream, codec, bits_stored)?
        } else {
            None
        };
        let metadata_set =
            ocelli_dicom::project_metadata(&parsed).map_err(|_| SourceError::Metadata)?;
        let source_icc = has_icc_profile(&metadata_set);
        drop(metadata_set);
        let tags_out_of_order = parsed.tags_out_of_order();
        let mut object = parsed.into_object();
        for tag in [
            Tag(0x7fe0, 0x0010),
            Tag(0x7fe0, 0x0008),
            Tag(0x7fe0, 0x0009),
        ] {
            object.remove_element(tag);
        }
        let mut writer = BoundedMetadata {
            bytes: Vec::new(),
            cap: SOURCE_BYTE_CAP,
            refused: None,
        };
        if object.write_all(&mut writer).is_err() {
            return Err(writer.refused.unwrap_or(SourceError::Metadata));
        }
        drop(object);
        let metadata = writer.bytes;
        let mut source = Self {
            stream,
            table,
            uid,
            bits_stored,
            declarations,
            source_icc,
            metadata,
            tags_out_of_order,
            transform,
            mpeg2,
            mpeg2_colour,
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            platform,
            charged: 0,
        };
        source.charged = size_of::<Self>()
            .checked_add(source.stream.capacity())
            .and_then(|n| n.checked_add(source.metadata.capacity()))
            .and_then(|n| {
                source
                    .table
                    .heap_bytes()
                    .and_then(|table| n.checked_add(table))
            })
            .and_then(|n| n.checked_add(source.transform.heap_bytes()))
            .and_then(|n| n.checked_add(source.mpeg2.as_ref().map_or(0, |native| native.bound)))
            .ok_or(SourceError::TooLarge)?;
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if let Some(platform) = &source.platform {
            source.charged = source
                .charged
                .checked_add(platform.charged)
                .ok_or(SourceError::TooLarge)?;
        }
        Ok(source)
    }

    pub(crate) fn decodes_locally(&self) -> bool {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if self.platform.is_some() {
            return true;
        }
        self.mpeg2.is_some()
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub(crate) fn platform(&self) -> Option<&crate::native_video::NativeVideo> {
        self.platform.as_ref()
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub(crate) fn codec(&self) -> Result<VideoCodec, SourceError> {
        codec_for_transfer_syntax(self.uid).ok_or(SourceError::NotVideo)
    }

    /// The MPEG-2 session, when this process decodes the source.
    pub(crate) fn mpeg2(&self) -> Option<&Mpeg2Native> {
        self.mpeg2.as_ref()
    }

    /// The colour facts an MPEG-2 source carries, the choice the rule made
    /// once at prepare: the stream's own description, or none for the
    /// PS3.3 default the stream's silence gives. The facts path reads this
    /// stored value and never runs the rule again.
    pub(crate) fn mpeg2_facts_colour(&self) -> Option<ColourDescription> {
        self.mpeg2_colour
    }

    pub(crate) fn charged_bytes(&self) -> usize {
        self.charged
    }

    pub(crate) fn stream(&self) -> &[u8] {
        &self.stream
    }
    pub(crate) fn table(&self) -> &SampleTable {
        &self.table
    }
    pub(crate) fn uid(&self) -> &'static str {
        self.uid
    }
    pub(crate) fn bits_stored(&self) -> u16 {
        self.bits_stored
    }
    pub(crate) fn declarations(&self) -> VideoInstanceDeclarations {
        self.declarations
    }
    pub(crate) fn source_icc(&self) -> bool {
        self.source_icc
    }
    pub(crate) fn transform(&self) -> &ColorTransform {
        &self.transform
    }

    /// Original metadata-only Part10, never an encoded-file or pixel export.
    pub(crate) fn metadata_part10(&self) -> &[u8] {
        &self.metadata
    }

    /// The original stream's tags were out of order or repeated, which
    /// [`Self::metadata_part10`] no longer shows because it is rewritten in
    /// tag order.
    pub(crate) fn tags_out_of_order(&self) -> bool {
        self.tags_out_of_order
    }

    pub(crate) fn frame_metadata(&self, index: u32) -> crate::preview::VideoFrameMetadata {
        if usize::try_from(index)
            .ok()
            .is_none_or(|index| index >= self.table.samples().len())
        {
            return (
                Err(crate::preview::PreviewError::Frame),
                Err(crate::preview::PreviewError::Frame),
            );
        }
        crate::preview::video_frame_metadata(&self.metadata, index)
    }
}

impl Mpeg2Native {
    fn open(
        table: &SampleTable,
        stream: &[u8],
        photometric: Mpeg2Photometric,
        width: usize,
        height: usize,
    ) -> Result<Self, SourceError> {
        let session = Mpeg2Session::open(table, stream)
            .map_err(|error| SourceError::Mpeg2(error.structure_name()))?;
        // The session reports the heap its tables retain once it is open:
        // its copy of the samples, its per-sample coded frame, picture and
        // display records, and each sequence header's matrices.
        let retained = session.retained_bytes();
        // Its decoded frames are not in that report. They are the two
        // references of 7.6.2, the held first field, the output frame and
        // the picture being decoded, each 1.5 bytes per coded sample in
        // 4:2:0, and the visible planes add 1.5 bytes per visible sample.
        let coded = table.codec_config().coded_size;
        let coded = usize::try_from(coded.width)
            .ok()
            .zip(usize::try_from(coded.height).ok())
            .and_then(|(w, h)| w.checked_mul(h))
            .ok_or(SourceError::TooLarge)?;
        let frame_bytes = coded.checked_add(coded / 2).ok_or(SourceError::TooLarge)?;
        let visible = width.checked_mul(height).ok_or(SourceError::TooLarge)?;
        let bound = mpeg2_bound(retained, frame_bytes, visible).ok_or(SourceError::TooLarge)?;
        Ok(Self {
            state: Mutex::new(Mpeg2State {
                session,
                frame: Frame {
                    width: 0,
                    height: 0,
                    y: Vec::new(),
                    cb: Vec::new(),
                    cr: Vec::new(),
                },
                planes: Vec::new(),
            }),
            photometric,
            bound,
        })
    }

    pub(crate) fn photometric(&self) -> Mpeg2Photometric {
        self.photometric
    }

    /// The session's own report of the heap its tables retain, for the
    /// tests that pin the charge to it.
    #[cfg(test)]
    pub(crate) fn retained_bytes(&self) -> usize {
        self.state
            .lock()
            .map_or(0, |state| state.session.retained_bytes())
    }

    /// Decodes sample `sample` and hands `take` its visible picture,
    /// `width` by `height`: the tight I420 planes for YBR_PARTIAL_420, or
    /// the Y plane alone for MONOCHROME2. A second caller waits for the
    /// first, because the session keeps the frames it decoded, and `take`
    /// runs under the same wait so the borrowed bytes never escape it.
    ///
    /// # Errors
    ///
    /// [`SourceError::Mpeg2`] naming the structure the session or the crop
    /// refused, and `take`'s own refusal. A refusal leaves the session's
    /// last good frame in place.
    pub(crate) fn decode<R, E: From<SourceError>>(
        &self,
        sample: u32,
        width: u32,
        height: u32,
        take: impl FnOnce(&[u8]) -> Result<R, E>,
    ) -> Result<R, E> {
        let sample = usize::try_from(sample).map_err(|_| SourceError::Mpeg2("sample index"))?;
        // A panic inside an earlier decode leaves the session's state
        // unknown, so the lock stays poisoned and every later request for
        // this source is refused by this name until the source is evicted.
        let mut state = self
            .state
            .lock()
            .map_err(|_| SourceError::Mpeg2(POISONED))?;
        let Mpeg2State {
            session,
            frame,
            planes,
        } = &mut *state;
        session
            .decode_to(sample, frame)
            .map_err(|error| SourceError::Mpeg2(error.structure_name()))?;
        match self.photometric {
            Mpeg2Photometric::YbrPartial420 => visible_i420(frame, width, height, planes),
            Mpeg2Photometric::Monochrome2 => visible_luma(frame, width, height, planes),
        }
        .map_err(|error| SourceError::Mpeg2(error.structure_name()))?;
        take(planes)
    }
}

/// The refusal of a source whose session an earlier decode panicked inside.
const POISONED: &str = "MPEG-2 session after a decode that panicked";

/// The bytes an MPEG-2 source may hold, lead ruling S5: the session's own
/// report of the heap its tables retain, `retained`, read from
/// [`Mpeg2Session::retained_bytes`] after `open` succeeds, and the decoded
/// frames charged separately. The frame term is separate because the
/// session's report does not count the decoded reference frames its state
/// holds: the two references of 7.6.2, the held first field, the frame
/// being decoded and the output frame, each 1.5 bytes per coded sample in
/// 4:2:0, plus the visible planes at 1.5 bytes per visible sample. The
/// session's copy of the samples, its per-sample records and its matrices
/// are all inside `retained`, so no layout of the private records is
/// copied here, and a sample packed with picture start codes, whose
/// records past one coded frame the session drops, cannot grow the charge.
fn mpeg2_bound(retained: usize, frame_bytes: usize, visible: usize) -> Option<usize> {
    frame_bytes
        .checked_mul(5)?
        .checked_add(visible)?
        .checked_add(visible / 2)?
        .checked_add(retained)
}

/// The colour an MPEG-2 file is converted with, `mpeg2::colour`'s rule
/// wrapped in this crate's refusal. The rule lives in `ocelli-codec`,
/// beside `container_colour`: the folder viewer calls that one copy, and
/// the wasm target calls it rather than a second copy. It runs once
/// per source, at prepare, and its choice is stored on the source for the
/// facts.
fn mpeg2_stream_colour(config: &CodecConfig) -> Result<Option<ColourDescription>, SourceError> {
    ocelli_codec::video::mpeg2::colour::stream_colour(config.colour, config.container_colour)
        .map_err(SourceError::Mpeg2)
}

/// Fail before each growth and reject allocator excess capacity before publication.
struct BoundedMetadata {
    bytes: Vec<u8>,
    cap: usize,
    refused: Option<SourceError>,
}
impl Write for BoundedMetadata {
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        let len = self.bytes.len().checked_add(input.len());
        if len.is_none_or(|len| len > self.cap) {
            self.refused = Some(SourceError::TooLarge);
            return Err(io::Error::other("video metadata exceeds its bound"));
        }
        if self.bytes.try_reserve_exact(input.len()).is_err() {
            self.refused = Some(SourceError::Allocation);
            return Err(io::Error::other("video metadata allocation refused"));
        }
        if self.bytes.capacity() > self.cap {
            self.refused = Some(SourceError::TooLarge);
            return Err(io::Error::other(
                "video metadata capacity exceeds its bound",
            ));
        }
        self.bytes.extend_from_slice(input);
        Ok(input.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Runtime-only Part10 fixture around the committed synthetic identity clips.
#[cfg(test)]
pub(crate) fn synthetic_video_instance(
    stream: &[u8],
    uid: &str,
    frames: u32,
) -> Result<Vec<u8>, String> {
    video_instance(stream, uid, frames, false, false)
}

/// [`synthetic_video_instance`] with its data set elements written in
/// ascending tag order, as PS3.5 7.1 requires, so its parse is not flagged
/// out of order. The existing helper's bytes are unchanged.
#[cfg(test)]
pub(crate) fn ordered_video_instance(
    stream: &[u8],
    uid: &str,
    frames: u32,
) -> Result<Vec<u8>, String> {
    video_instance(stream, uid, frames, true, false)
}

/// The same fixture, as a single component MONOCHROME2 object when
/// `monochrome` is set, PS3.5 8.2.5's other photometric for MPEG-2.
#[cfg(test)]
pub(crate) fn synthetic_video_instance_as(
    stream: &[u8],
    uid: &str,
    frames: u32,
    monochrome: bool,
) -> Result<Vec<u8>, String> {
    video_instance(stream, uid, frames, false, monochrome)
}

#[cfg(test)]
fn video_instance(
    stream: &[u8],
    uid: &str,
    frames: u32,
    ordered: bool,
    monochrome: bool,
) -> Result<Vec<u8>, String> {
    fn element(tag: (u16, u16), vr: &[u8; 2], value: &[u8], long: bool) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        out.extend(tag.0.to_le_bytes());
        out.extend(tag.1.to_le_bytes());
        out.extend(vr);
        if long {
            out.extend([0, 0]);
            out.extend(
                u32::try_from(value.len())
                    .map_err(|_| "fixture length")?
                    .to_le_bytes(),
            );
        } else {
            out.extend(
                u16::try_from(value.len())
                    .map_err(|_| "fixture length")?
                    .to_le_bytes(),
            );
        }
        out.extend(value);
        Ok(out)
    }
    fn text(text: &str, pad: u8) -> Vec<u8> {
        let mut out = text.as_bytes().to_vec();
        if !out.len().is_multiple_of(2) {
            out.push(pad);
        }
        out
    }
    let sop = "1.2.840.10008.5.1.4.1.1.7";
    let mut meta = element((2, 1), b"OB", &[0, 1], true)?;
    for (tag, value) in [
        ((2, 2), sop),
        ((2, 3), "2.25.241001"),
        ((2, 0x10), uid),
        ((2, 0x12), "2.25.241"),
    ] {
        meta.extend(element(tag, b"UI", &text(value, 0), false)?);
    }
    let mut out = vec![0; 128];
    out.extend(b"DICM");
    out.extend(element(
        (2, 0),
        b"UL",
        &u32::try_from(meta.len())
            .map_err(|_| "meta length")?
            .to_le_bytes(),
        false,
    )?);
    out.extend(meta);
    out.extend(element((8, 0x16), b"UI", &text(sop, 0), false)?);
    out.extend(element((8, 0x18), b"UI", &text("2.25.241001", 0), false)?);
    let image_us = |tags: &[(u16, u16)], out: &mut Vec<u8>| -> Result<(), String> {
        for (tag, value) in [
            ((0x28, 2), if monochrome { 1_u16 } else { 3 }),
            ((0x28, 6), 0),
            ((0x28, 0x10), 64),
            ((0x28, 0x11), 64),
            ((0x28, 0x100), 8),
            ((0x28, 0x101), 8),
            ((0x28, 0x102), 7),
            ((0x28, 0x103), 0),
        ] {
            if monochrome && tag == (0x28, 6) {
                continue;
            }
            if tags.contains(&tag) {
                out.extend(element(tag, b"US", &value.to_le_bytes(), false)?);
            }
        }
        Ok(())
    };
    let photometric: &[u8] = if monochrome {
        b"MONOCHROME2 "
    } else {
        b"YBR_PARTIAL_420 "
    };
    let photometric = element((0x28, 4), b"CS", photometric, false)?;
    let frame_count = element((0x28, 8), b"IS", &text(&frames.to_string(), b' '), false)?;
    let spacing = element((0x28, 0x30), b"DS", b"2\\3 ", false)?;
    let size = [(0x28, 0x10), (0x28, 0x11)];
    let depth = [(0x28, 0x100), (0x28, 0x101), (0x28, 0x102), (0x28, 0x103)];
    if ordered {
        image_us(&[(0x28, 2)], &mut out)?;
        out.extend(photometric);
        image_us(&[(0x28, 6)], &mut out)?;
        out.extend(frame_count);
        image_us(&size, &mut out)?;
        out.extend(spacing);
        image_us(&depth, &mut out)?;
    } else {
        image_us(&[(0x28, 2), (0x28, 6)], &mut out)?;
        image_us(&size, &mut out)?;
        image_us(&depth, &mut out)?;
        out.extend(photometric);
        out.extend(frame_count);
        out.extend(spacing);
    }
    out.extend(element((0x28, 0x2000), b"OB", &[0, 0, 0, 0], true)?);
    out.extend(element(
        (0x7fe0, 3),
        b"UV",
        &u64::try_from(stream.len())
            .map_err(|_| "stream length")?
            .to_le_bytes(),
        true,
    )?);
    out.extend([0xe0, 0x7f, 0x10, 0]);
    out.extend(b"OB");
    out.extend([0, 0]);
    out.extend(u32::MAX.to_le_bytes());
    out.extend([0xfe, 0xff, 0, 0xe0]);
    out.extend(0_u32.to_le_bytes());
    let mut payload = stream.to_vec();
    if !payload.len().is_multiple_of(2) {
        payload.push(0);
    }
    out.extend([0xfe, 0xff, 0, 0xe0]);
    out.extend(
        u32::try_from(payload.len())
            .map_err(|_| "fragment length")?
            .to_le_bytes(),
    );
    out.extend(payload);
    out.extend([0xfe, 0xff, 0xdd, 0xe0]);
    out.extend(0_u32.to_le_bytes());
    out.shrink_to_fit();
    Ok(out)
}

/// Byte patches of F-241's committed MPEG-2 clip, `mpeg2_gop4`, for the
/// colour and size rulings of F-242's review pass 1. Each patch keeps every
/// length, so every container still parses.
#[cfg(test)]
pub(crate) mod mpeg2_fixtures {
    pub(crate) const M2V: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.m2v");
    pub(crate) const MP4: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.mp4");
    /// The committed 56 by 56 clip, coded 64 by 64: 6.3.3's mb_width rounds
    /// the visible size up to whole macroblocks, so its coded size differs
    /// from its visible one.
    pub(crate) const CROP: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_crop.m2v");

    /// The start of every sequence_display_extension, Table 6-2's
    /// identifier 0010 after an extension_start_code.
    fn display_extensions(bytes: &[u8]) -> Vec<usize> {
        bytes
            .windows(5)
            .enumerate()
            .filter(|(_, code)| {
                code.get(..4) == Some(&[0, 0, 1, 0xB5][..])
                    && code.get(4).is_some_and(|b| b >> 4 == 0b0010)
            })
            .map(|(at, _)| at)
            .collect()
    }

    /// The stream with no colour description: each display extension's
    /// start code becomes Table 6-1's user_data_start_code, 0xB2, whose
    /// bytes a decoder skips, so the length is unchanged.
    pub(crate) fn without_display_extension(bytes: &[u8]) -> Vec<u8> {
        let mut out = bytes.to_vec();
        for at in display_extensions(bytes) {
            if let Some(code) = out.get_mut(at + 3) {
                *code = 0xB2;
            }
        }
        out
    }

    /// The stream with matrix_coefficients `matrix` in every display
    /// extension. 6.2.2.4: after the identifier, video_format and the
    /// colour_description flag fill one byte, then colour_primaries,
    /// transfer_characteristics and matrix_coefficients one byte each.
    pub(crate) fn with_display_matrix(bytes: &[u8], matrix: u8) -> Vec<u8> {
        let mut out = bytes.to_vec();
        for at in display_extensions(bytes) {
            if let Some(byte) = out.get_mut(at + 7) {
                *byte = matrix;
            }
        }
        out
    }

    /// The MP4 with its `colr` box's nclx matrix and full range bit set:
    /// after the box header come the type, then colour_primaries,
    /// transfer_characteristics and matrix_coefficients as 16 bits each,
    /// then the full range flag in the top bit of the next byte.
    pub(crate) fn with_colr(bytes: &[u8], matrix: u16, full_range: bool) -> Vec<u8> {
        let mut out = bytes.to_vec();
        if let Some(at) = bytes.windows(8).position(|tag| tag == b"colrnclx") {
            if let Some(field) = out.get_mut(at + 12..at + 14) {
                field.copy_from_slice(&matrix.to_be_bytes());
            }
            if let Some(flag) = out.get_mut(at + 14) {
                *flag = if full_range {
                    *flag | 0x80
                } else {
                    *flag & 0x7F
                };
            }
        }
        out
    }

    /// The stream with a visible size of `width` by `height` in every
    /// sequence header, 6.2.2.1's two 12 bit size values after its start
    /// code. 63 keeps 6.3.3's mb_width (63 + 15) / 16 = 4, so the coded
    /// frame and every decoded sample are those of the 64 by 64 clip.
    pub(crate) fn with_size(bytes: &[u8], width: u16, height: u16) -> Vec<u8> {
        let mut out = bytes.to_vec();
        let packed = [
            u8::try_from(width >> 4).unwrap_or(0),
            u8::try_from((width & 0xF) << 4 | height >> 8).unwrap_or(0),
            u8::try_from(height & 0xFF).unwrap_or(0),
        ];
        let headers: Vec<usize> = bytes
            .windows(4)
            .enumerate()
            .filter(|(_, code)| *code == [0, 0, 1, 0xB3])
            .map(|(at, _)| at)
            .collect();
        for at in headers {
            if let Some(field) = out.get_mut(at + 4..at + 7) {
                field.copy_from_slice(&packed);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const H264: &str = "1.2.840.10008.1.2.4.102";
    const HEVC: &str = "1.2.840.10008.1.2.4.107";
    pub(crate) const MP4: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/identity/identity.mp4");
    const H265: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/identity/identity.h265");
    const TS: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/identity/identity.m2t");

    /// PS3.5 7.1 orders a data set by tag. The existing fixture writes
    /// (0028,0004) after (0028,0103), so its parse is flagged, and the
    /// ordered variant is not. Preparation records the original flag, while
    /// the rewritten metadata Part 10 parses in order either way.
    #[test]
    fn preparation_records_the_original_out_of_order_flag() -> Result<(), String> {
        for (file, flagged) in [
            (synthetic_video_instance(MP4, H264, 2)?, true),
            (ordered_video_instance(MP4, H264, 2)?, false),
        ] {
            let parsed = ocelli_dicom::parse_part10(&file).map_err(|e| format!("{e:?}"))?;
            assert_eq!(parsed.tags_out_of_order(), flagged);
            let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
            assert_eq!(source.tags_out_of_order(), flagged);
            let metadata = ocelli_dicom::parse_part10(source.metadata_part10())
                .map_err(|e| format!("{e:?}"))?;
            assert!(!metadata.tags_out_of_order());
        }
        Ok(())
    }

    #[test]
    fn native_preparation_retains_exact_stream_and_serializes_pixel_free_metadata()
    -> Result<(), String> {
        for (bytes, uid) in [(MP4, H264), (H265, HEVC)] {
            let file = synthetic_video_instance(bytes, uid, 2)?;
            let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
            assert_eq!(source.stream(), bytes);
            assert_eq!(source.uid(), uid);
            assert_eq!(source.bits_stored(), 8);
            assert_eq!(source.transform().sample_scale().shift(), 0);
            assert!(source.source_icc());
            assert_eq!(source.declarations().number_of_frames, 2);
            assert!(
                source.table().samples().len() > 2,
                "table must not be shortened to declared count"
            );
            let metadata =
                ocelli_dicom::parse_part10(&source.metadata).map_err(|e| format!("{e:?}"))?;
            assert_eq!(metadata.transfer_syntax().uid(), uid);
            for tag in [
                Tag(0x7fe0, 0x0010),
                Tag(0x7fe0, 0x0008),
                Tag(0x7fe0, 0x0009),
            ] {
                assert!(
                    metadata.object().element(tag).is_err(),
                    "pixel payload survived stripping"
                );
            }
            let (facts, calibration) = source.frame_metadata(0);
            let facts = facts.map_err(|e| format!("{e:?}"))?;
            assert_eq!(facts.row_spacing.as_deref(), Some("2"));
            assert_eq!(facts.column_spacing.as_deref(), Some("3"));
            assert!(calibration.is_ok());
            let (beyond, calibration) = source.frame_metadata(2);
            let beyond = beyond.map_err(|e| format!("{e:?}"))?;
            assert!(beyond.row_spacing.is_none());
            assert!(beyond.column_spacing.is_none());
            assert!(beyond.edge_left.is_empty());
            assert_eq!(calibration, Err(crate::preview::PreviewError::Frame));
            assert_eq!(
                source.frame_metadata(u32::MAX).0,
                Err(crate::preview::PreviewError::Frame)
            );
            let expected = size_of::<PreparedFolderVideo>()
                + source.stream.capacity()
                + source.metadata.capacity()
                + source.table.heap_bytes().ok_or("table charge overflow")?
                + source.transform.heap_bytes();
            assert_eq!(source.charged_bytes(), expected);
            assert!(source.metadata.len() < file.len());
        }
        Ok(())
    }

    #[test]
    fn transport_stream_charge_and_sample_ranges_keep_reassembled_owner() -> Result<(), String> {
        let file = synthetic_video_instance(TS, H264, 60)?;
        let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
        assert_eq!(source.stream(), TS);
        assert_eq!(
            source.table.container(),
            ocelli_codec::video::VideoContainer::MpegTs
        );
        let sample = source.table.samples().first().ok_or("no sample")?;
        let actual = source
            .table
            .sample_data(source.stream(), sample)
            .ok_or("missing sample bytes")?;
        assert_ne!(
            Some(actual),
            source.stream().get(sample.range.clone()),
            "TS ranges belong to reassembled bytes"
        );
        assert!(actual.starts_with(&[0, 0, 0, 1]) || actual.starts_with(&[0, 0, 1]));
        assert!(
            source.table.heap_bytes().ok_or("heap overflow")?
                > std::mem::size_of_val(source.table.samples())
        );
        Ok(())
    }

    #[test]
    fn bounded_metadata_writer_refuses_growth_and_buffered_flush() -> Result<(), String> {
        let mut writer = BoundedMetadata {
            bytes: Vec::new(),
            cap: 8,
            refused: None,
        };
        writer.write_all(b"abc").map_err(|e| e.to_string())?;
        assert!(writer.write_all(b"123456").is_err());
        assert_eq!(writer.bytes, b"abc");
        assert_eq!(writer.refused, Some(SourceError::TooLarge));
        let file = synthetic_video_instance(MP4, H264, 60)?;
        let parsed = ocelli_dicom::parse_part10(&file).map_err(|e| format!("{e:?}"))?;
        let mut object = parsed.into_object();
        object.remove_element(Tag(0x7fe0, 0x0010));
        let mut short = BoundedMetadata {
            bytes: Vec::new(),
            cap: 16,
            refused: None,
        };
        assert!(object.write_all(&mut short).is_err());
        assert_eq!(short.refused, Some(SourceError::TooLarge));
        assert!(short.bytes.len() <= 16);
        assert!(short.bytes.capacity() <= 16);
        Ok(())
    }

    #[test]
    fn malformed_source_and_mpeg2_refuse_with_static_names() -> Result<(), String> {
        assert!(matches!(
            PreparedFolderVideo::prepare(b"not an object"),
            Err(SourceError::Instance)
        ));
        let file = synthetic_video_instance(b"not a container ", H264, 60)?;
        assert!(matches!(
            PreparedFolderVideo::prepare(&file),
            Err(SourceError::Demux(_))
        ));
        // F-242 replaced the blanket MPEG-2 refusal by playback, so bytes in
        // no container reach the demuxer and are refused there by name.
        let file = synthetic_video_instance(b"not MPEG2 ", MPEG2_MP_ML, 60)?;
        assert!(matches!(
            PreparedFolderVideo::prepare(&file),
            Err(SourceError::Demux(_))
        ));
        assert_eq!(
            SourceError::Mpeg2("MPEG-2 session").to_string(),
            "the MPEG-2 decoder refused the MPEG-2 session"
        );
        Ok(())
    }

    const MPEG2_MP_ML: &str = "1.2.840.10008.1.2.4.100";
    /// F-241's twelve frame MPEG-2 clip, 64 by 64, in every container F-242
    /// reads: MP4, MPEG-TS, an elementary stream, a program stream and a
    /// bare PES, each carrying the same coded pictures.
    const MPEG2_CONTAINERS: [&[u8]; 5] = [
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.m2v"),
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.mp4"),
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.m2t"),
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.mpg"),
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.pes"),
    ];

    /// Every frame's visible picture as `decode` hands it out, requested in
    /// `order`, keyed by sample index.
    fn mpeg2_frames(source: &PreparedFolderVideo, order: &[u32]) -> Result<Vec<Vec<u8>>, String> {
        let native = source.mpeg2().ok_or("no MPEG-2 session")?;
        let visible = source.table().codec_config().visible_size;
        let mut frames = vec![Vec::new(); source.table().samples().len()];
        for &sample in order {
            let bytes = native
                .decode(sample, visible.width, visible.height, |bytes| {
                    Ok::<_, SourceError>(bytes.to_vec())
                })
                .map_err(|e| format!("sample {sample}: {e}"))?;
            *frames
                .get_mut(usize::try_from(sample).map_err(|_| "sample")?)
                .ok_or("sample index")? = bytes;
        }
        Ok(frames)
    }

    /// F-242 Approach step 7 and the plan's state table: an MPEG-2 source is
    /// decoded in this process, its stream is held once, by the session,
    /// and the frame for sample n is the same whatever order the samples
    /// are asked for in and whichever container carried the stream. AC7's
    /// frame codes are step 8's, on the identity clips.
    #[test]
    fn mpeg2_decodes_here_once_held_in_any_order_and_container() -> Result<(), String> {
        let forward: Vec<u32> = (0..12).collect();
        let shuffled = [7, 0, 11, 3, 3, 9, 1, 10, 4, 8, 2, 6, 5, 0];
        let mut reference: Option<Vec<Vec<u8>>> = None;
        for stream in MPEG2_CONTAINERS {
            let file = synthetic_video_instance(stream, MPEG2_MP_ML, 12)?;
            let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
            assert!(source.stream().is_empty(), "the stream is held twice");
            let native = source.mpeg2().ok_or("no MPEG-2 session")?;
            assert_eq!(native.photometric(), Mpeg2Photometric::YbrPartial420);
            assert_eq!(source.table().samples().len(), 12);
            assert!(source.charged_bytes() >= native.bound);
            let in_order = mpeg2_frames(&source, &forward)?;
            // A fresh session, so no frame of the first pass is reused.
            let again = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
            let out_of_order = mpeg2_frames(&again, &shuffled)?;
            assert_eq!(in_order, out_of_order, "request order changed a frame");
            // 64 by 64 visible, tight I420: 4,096 + 2 * 1,024 bytes.
            assert!(in_order.iter().all(|frame| frame.len() == 6_144));
            assert!(out_of_order.iter().all(|frame| frame.len() == 6_144));
            assert_ne!(
                in_order.first(),
                in_order.get(5),
                "the clip's frames are not distinct"
            );
            match &reference {
                None => reference = Some(in_order),
                Some(first) => assert_eq!(first, &in_order, "the container changed a frame"),
            }
        }
        Ok(())
    }

    /// AC10 at open: a sequence extension declaring 4:2:2, Table 6-5's
    /// chroma_format 10, is refused by the session by its structure name
    /// before any frame is allocated, and the name carries no stream value.
    #[test]
    fn a_four_two_two_sequence_is_refused_by_name_at_open() -> Result<(), String> {
        let mut stream = MPEG2_CONTAINERS[0].to_vec();
        let extension = stream
            .windows(5)
            .position(|bytes| {
                bytes.get(..4) == Some(&[0, 0, 1, 0xB5][..])
                    && bytes.get(4).is_some_and(|b| b >> 4 == 0b0001)
            })
            .ok_or("sequence extension")?;
        // 6.2.2.3: after the identifier and the eight profile and level bits
        // come progressive_sequence and the two chroma_format bits, bits 2
        // and 1 of the extension's second byte.
        let byte = stream.get_mut(extension + 5).ok_or("extension byte")?;
        *byte = (*byte & !0b0000_0110) | 0b0000_0100;
        let file = synthetic_video_instance(&stream, MPEG2_MP_ML, 12)?;
        match PreparedFolderVideo::prepare(&file) {
            Err(SourceError::Mpeg2(name)) => {
                assert_eq!(
                    SourceError::Mpeg2(name).to_string(),
                    format!("the MPEG-2 decoder refused the {name}")
                );
            }
            other => return Err(format!("4:2:2 gave {:?}", other.err())),
        }
        Ok(())
    }

    /// Plan item 5: a MONOCHROME2 file of the same clip gives each frame's
    /// Y plane as its stored values, byte for byte the YBR_PARTIAL_420
    /// file's Y plane, with no range expansion and no matrix.
    #[test]
    fn a_monochrome2_mpeg2_frame_is_the_stored_y_plane() -> Result<(), String> {
        let stream = MPEG2_CONTAINERS[0];
        let colour =
            PreparedFolderVideo::prepare(&synthetic_video_instance(stream, MPEG2_MP_ML, 12)?)
                .map_err(|e| format!("{e:?}"))?;
        let mono = PreparedFolderVideo::prepare(&synthetic_video_instance_as(
            stream,
            MPEG2_MP_ML,
            12,
            true,
        )?)
        .map_err(|e| format!("{e:?}"))?;
        assert_eq!(
            mono.mpeg2().map(Mpeg2Native::photometric),
            Some(Mpeg2Photometric::Monochrome2)
        );
        let order: Vec<u32> = (0..12).rev().collect();
        let colour = mpeg2_frames(&colour, &order)?;
        let luma = mpeg2_frames(&mono, &order)?;
        for (sample, (colour, luma)) in colour.iter().zip(&luma).enumerate() {
            assert_eq!(luma.len(), 4_096, "sample {sample}");
            assert_eq!(
                colour.get(..4_096),
                Some(luma.as_slice()),
                "sample {sample}"
            );
        }
        Ok(())
    }

    const CONTRADICTS: &str = "container colour box that contradicts the MPEG-2 stream";

    /// Lead ruling D1 on review pass 1: MPEG-2's colour is the stream's
    /// alone. A `colr` box that agrees, or none, plays. A box with the full
    /// range flag, or a matrix other than the stream's own, or other than
    /// BT.601 when the stream has none, is refused by name at prepare, for
    /// a colour and a MONOCHROME2 file alike, because the file declares two
    /// colours. Matrix 2 claims nothing.
    #[test]
    fn mpeg2_colour_comes_from_the_stream_alone() -> Result<(), String> {
        use mpeg2_fixtures::{MP4, with_colr, with_display_matrix, without_display_extension};
        let bare = without_display_extension(MP4);
        let cases: [(&str, Vec<u8>, bool); 8] = [
            (
                "the committed clip, colr 6 over stream 6",
                MP4.to_vec(),
                true,
            ),
            ("colr 6 over no description", bare.clone(), true),
            (
                "colr 2 over no description",
                with_colr(&bare, 2, false),
                true,
            ),
            (
                "colr 5 over stream 6, one matrix",
                with_colr(MP4, 5, false),
                true,
            ),
            (
                "full range over no description",
                with_colr(&bare, 6, true),
                false,
            ),
            (
                "colr 1 over no description",
                with_colr(&bare, 1, false),
                false,
            ),
            ("full range over stream 6", with_colr(MP4, 6, true), false),
            ("colr 1 over stream 6", with_colr(MP4, 1, false), false),
        ];
        for (name, stream, plays) in cases {
            for monochrome in [false, true] {
                let file = synthetic_video_instance_as(&stream, MPEG2_MP_ML, 12, monochrome)?;
                match PreparedFolderVideo::prepare(&file) {
                    Ok(source) => {
                        assert!(plays, "{name} played, monochrome {monochrome}");
                        assert!(source.mpeg2().is_some());
                    }
                    Err(SourceError::Mpeg2(refused)) => {
                        assert!(!plays, "{name} was refused, monochrome {monochrome}");
                        assert_eq!(refused, CONTRADICTS, "{name}");
                    }
                    Err(other) => return Err(format!("{name}: {other:?}")),
                }
            }
        }
        // The stream's own matrix 1 with an agreeing box plays.
        let bt709 = with_colr(&with_display_matrix(MP4, 1), 1, false);
        let file = synthetic_video_instance(&bt709, MPEG2_MP_ML, 12)?;
        assert!(PreparedFolderVideo::prepare(&file).is_ok());
        Ok(())
    }

    /// Lead ruling S4. 6.3.3 allows an odd size. A colour file of an odd
    /// size is refused when it opens, because F-241's 4:2:0 conversion
    /// cannot halve it, at all three shapes: 63 by 63, 64 by 63 and 63 by
    /// 64, so an odd width or an odd height alone refuses. A MONOCHROME2
    /// file of one plays, its Y plane alone: the 63 by 63 visible picture
    /// is the top left of the 64 by 64 clip's Y, because the coded frame is
    /// unchanged.
    #[test]
    fn an_odd_mpeg2_size_refuses_colour_at_open_and_plays_monochrome2() -> Result<(), String> {
        use mpeg2_fixtures::{M2V, with_size};
        for (width, height) in [(63_u16, 63), (64, 63), (63, 64)] {
            let odd = with_size(M2V, width, height);
            match PreparedFolderVideo::prepare(&synthetic_video_instance(&odd, MPEG2_MP_ML, 12)?) {
                Err(SourceError::Mpeg2(name)) => {
                    assert!(
                        name.starts_with("odd visible"),
                        "{width} by {height}: {name}"
                    )
                }
                other => {
                    return Err(format!(
                        "an odd colour file of {width} by {height} gave {:?}",
                        other.err()
                    ));
                }
            }
        }
        let odd = with_size(M2V, 63, 63);
        let mono = PreparedFolderVideo::prepare(&synthetic_video_instance_as(
            &odd,
            MPEG2_MP_ML,
            12,
            true,
        )?)
        .map_err(|e| format!("{e:?}"))?;
        let visible = mono.table().codec_config().visible_size;
        assert_eq!((visible.width, visible.height), (63, 63));
        let colour = PreparedFolderVideo::prepare(&synthetic_video_instance(M2V, MPEG2_MP_ML, 12)?)
            .map_err(|e| format!("{e:?}"))?;
        let full = mpeg2_frames(&colour, &[4])?;
        let luma = mpeg2_frames(&mono, &[4])?;
        let full = full.get(4).ok_or("frame")?;
        let luma = luma.get(4).ok_or("frame")?;
        assert_eq!(luma.len(), 63 * 63);
        for row in 0..63 {
            assert_eq!(
                luma.get(row * 63..row * 63 + 63),
                full.get(row * 64..row * 64 + 63),
                "row {row}"
            );
        }
        Ok(())
    }

    /// Lead ruling S5: the charge is the session's own report of the heap
    /// its tables retain plus the decoded frames, for two committed clips.
    /// The twelve-sample 64 by 64 clip codes five coded frames of
    /// 64 * 64 * 1.5 = 6,144 bytes each, 30,720 in all, and its visible
    /// picture is another 6,144. The 56 by 56 crop clip codes the same
    /// 64 by 64 frames, so its five coded frames are also 30,720, but
    /// its visible picture is 56 * 56 * 1.5 = 4,704: the frame term
    /// reads the coded size, not the visible one. No layout of the
    /// session's private records is copied here, so the report is the
    /// only account of the tables.
    #[test]
    fn the_mpeg2_memory_charge_is_the_session_plus_the_frame_term() -> Result<(), String> {
        for (stream, frames, frame_term) in [
            (mpeg2_fixtures::M2V, 12_u32, 5 * 6_144 + 6_144),
            (mpeg2_fixtures::CROP, 4_u32, 5 * 6_144 + 4_704),
        ] {
            let file = synthetic_video_instance(stream, MPEG2_MP_ML, frames)?;
            let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
            let native = source.mpeg2().ok_or("no session")?;
            assert_eq!(
                native.bound,
                native.retained_bytes() + frame_term,
                "the charge moved off the session's real heap"
            );
            assert!(source.charged_bytes() >= native.bound);
        }
        Ok(())
    }

    /// The codec's exact-heap idea, on fixtures built locally: the
    /// committed clip's MP4 with sample 1 rewritten, in place and to its
    /// own length, as copies of one eight byte picture header, so sample 1
    /// alone is packed with picture start codes, and the same MP4 with
    /// eight bytes of sample 1's slice data overwritten by that header, so
    /// sample 1 holds exactly two picture start codes, the cap of one
    /// coded frame, and nothing about it is truncated. The session drops
    /// the packed sample's records past one coded frame, so the charge
    /// stays its real heap, and the sample is refused by the cap's own
    /// fault when it is decoded.
    #[test]
    fn an_mpeg2_sample_packed_with_picture_start_codes_is_charged_at_its_real_heap()
    -> Result<(), String> {
        let clean_source = PreparedFolderVideo::prepare(&synthetic_video_instance(
            mpeg2_fixtures::MP4,
            MPEG2_MP_ML,
            12,
        )?)
        .map_err(|e| format!("{e:?}"))?;
        let clean = clean_source.mpeg2().ok_or("no session")?;
        let packed_bytes = mp4_with_one_sample_packed_with_picture_headers()?;
        let file = synthetic_video_instance(&packed_bytes, MPEG2_MP_ML, 12)?;
        let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
        let native = source.mpeg2().ok_or("no session")?;
        let at_cap_bytes = mp4_with_eight_bytes_of_sample_one_at_the_picture_cap()?;
        let at_cap_source = PreparedFolderVideo::prepare(&synthetic_video_instance(
            &at_cap_bytes,
            MPEG2_MP_ML,
            12,
        )?)
        .map_err(|e| format!("{e:?}"))?;
        let at_cap = at_cap_source.mpeg2().ok_or("no session")?;
        let frame_term = 5 * 6_144 + 6_144;
        assert_eq!(
            native.bound,
            native.retained_bytes() + frame_term,
            "the packed sample grew the charge past the real heap"
        );
        // The cap keeps the packed sample's records past one coded frame
        // out of the session's report, so the packed file's charge is
        // exactly the charge of the file whose sample 1 sits at the cap,
        // two picture start codes with nothing truncated, and above the
        // clean file's, whose sample 1 is one picture. A session that
        // dropped the cap, or raised it past two, would retain records the
        // capped session drops and drift off the at-cap reading.
        assert_eq!(
            native.retained_bytes(),
            at_cap.retained_bytes(),
            "the packed sample's charge is not the charge of a sample at the cap"
        );
        assert!(
            at_cap.retained_bytes() > clean.retained_bytes(),
            "the sample at the cap retains none of its second picture"
        );
        let too_many = ocelli_codec::video::VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a sample with more pictures than one frame",
        };
        // Sample 0, the clean I-frame before the packed sample, decodes,
        // and sample 1 is refused. A session opened on the packed bytes
        // over the codec's public surface refuses sample 1 with the
        // picture cap's own fault, and this source refuses it under that
        // fault's structure, so the cap's reason is pinned here and not
        // only in the codec's own tests.
        let table =
            demux(&packed_bytes, VideoCodec::Mpeg2).map_err(|error| format!("{error:?}"))?;
        let mut direct =
            Mpeg2Session::open(&table, &packed_bytes).map_err(|error| format!("{error:?}"))?;
        let mut out = Frame {
            width: 0,
            height: 0,
            y: Vec::new(),
            cb: Vec::new(),
            cr: Vec::new(),
        };
        direct
            .decode_to(0, &mut out)
            .map_err(|error| format!("direct sample 0: {error:?}"))?;
        assert_eq!(
            direct.decode_to(1, &mut out).err(),
            Some(too_many),
            "the packed sample's own session no longer refuses by the picture cap"
        );
        // The at-cap fixture sets no fault: its sample 1 keeps exactly two
        // picture start codes, one coded frame's cap, so a session opened
        // on it does not refuse sample 1 with the cap's own fault. A
        // session whose cap trips one picture early would refuse it here.
        let at_cap_table =
            demux(&at_cap_bytes, VideoCodec::Mpeg2).map_err(|error| format!("{error:?}"))?;
        let mut at_cap_direct = Mpeg2Session::open(&at_cap_table, &at_cap_bytes)
            .map_err(|error| format!("{error:?}"))?;
        assert_ne!(
            at_cap_direct.decode_to(1, &mut out).err(),
            Some(too_many),
            "sample 1 at the cap was refused with the cap's fault"
        );
        native
            .decode(0, 64, 64, |_| Ok::<_, SourceError>(()))
            .map_err(|error| format!("sample 0: {error:?}"))?;
        assert_eq!(
            native.decode(1, 64, 64, |_| Ok::<_, SourceError>(())),
            Err(SourceError::Mpeg2(too_many.structure_name())),
            "sample 1 was not refused under the picture cap's fault"
        );
        Ok(())
    }

    /// A big endian u32 at `at` in `bytes`, for the two sample-table boxes
    /// the crafted MP4 reads.
    fn be32(bytes: &[u8], at: usize, what: &str) -> Result<u32, String> {
        let four = bytes.get(at..at + 4).ok_or_else(|| format!("no {what}"))?;
        let mut value = 0_u32;
        for byte in four {
            value = (value << 8) | u32::from(*byte);
        }
        Ok(value)
    }

    /// The eight byte picture header the rewritten fixtures fill with:
    /// Table 6-1's picture_start_code, then temporal_reference 0,
    /// picture_coding_type 001, vbv_delay 0xFFFF and extra_bit_picture 0,
    /// the codec's exact-heap test's crafted piece.
    const PICTURE_HEADER: [u8; 8] = [0x00_u8, 0x00, 0x01, 0x00, 0x00, 0x0F, 0xFF, 0xF8];

    /// Sample 1's span in the committed MP4, its start offset and length.
    /// The first stsz holds the sample count after version and flags and
    /// the default size, then one size a sample, and the first stco the
    /// one chunk's offset after version and flags and the entry count.
    /// stco's chunk offset is a file offset, QuickTime's "Chunk offset
    /// atom": the samples fill the mdat payload from it one after
    /// another, so sample 1 starts at the chunk offset plus sample 0's
    /// length, and the rewrites below cover exactly its bytes.
    fn sample_one_span(mp4: &[u8]) -> Result<(usize, usize), String> {
        let find = |bytes: &[u8], name: &[u8; 4], what: &str| -> Result<usize, String> {
            bytes
                .windows(4)
                .position(|code| code == name)
                .map(|at| at + 4)
                .ok_or_else(|| format!("no {what} box"))
        };
        let stsz = find(mp4, b"stsz", "sample size")?;
        let count = usize::try_from(be32(mp4, stsz + 8, "the sample count")?)
            .map_err(|_| "the sample count")?;
        if count < 2 {
            return Err("the clip holds fewer than two samples".into());
        }
        let stco = find(mp4, b"stco", "chunk offset")?;
        let chunk = usize::try_from(be32(mp4, stco + 8, "the chunk offset")?)
            .map_err(|_| "the chunk offset")?;
        let first = usize::try_from(be32(mp4, stsz + 12, "sample 0's size")?)
            .map_err(|_| "sample 0's size")?;
        let second = chunk
            .checked_add(first)
            .ok_or("the second sample's offset")?;
        let length = usize::try_from(be32(mp4, stsz + 12 + 4, "sample 1's size")?)
            .map_err(|_| "sample 1's size")?;
        Ok((second, length))
    }

    /// The committed MP4 with sample 1 rewritten, in place and to its own
    /// length, as copies of PICTURE_HEADER: every box and length is
    /// unchanged, so the sample table still slices the same ranges and
    /// only the sample's bytes are packed with picture start codes.
    fn mp4_with_one_sample_packed_with_picture_headers() -> Result<Vec<u8>, String> {
        let mut mp4 = mpeg2_fixtures::MP4.to_vec();
        let (second, length) = sample_one_span(&mp4)?;
        let packed: Vec<u8> = PICTURE_HEADER
            .iter()
            .copied()
            .cycle()
            .take(length)
            .collect();
        let target = mp4
            .get_mut(second..second.checked_add(length).ok_or("the sample's end")?)
            .ok_or("the second sample sits past the mdat")?;
        target.copy_from_slice(&packed);
        Ok(mp4)
    }

    /// The committed MP4 with eight bytes of sample 1's slice data
    /// overwritten by PICTURE_HEADER, 400 bytes into the sample, well
    /// past its own first picture header: sample 1 keeps its picture
    /// start code and gains one more, exactly two, one coded frame's cap,
    /// so nothing is truncated and no fault is set.
    fn mp4_with_eight_bytes_of_sample_one_at_the_picture_cap() -> Result<Vec<u8>, String> {
        let mut mp4 = mpeg2_fixtures::MP4.to_vec();
        let (second, length) = sample_one_span(&mp4)?;
        let at = second.checked_add(400).ok_or("the rewrite's offset")?;
        let end = at
            .checked_add(PICTURE_HEADER.len())
            .ok_or("the rewrite's end")?;
        if end > second.checked_add(length).ok_or("the sample's end")? {
            return Err("the rewrite runs past the sample".into());
        }
        let target = mp4
            .get_mut(at..end)
            .ok_or("the rewrite sits past the mdat")?;
        target.copy_from_slice(&PICTURE_HEADER);
        Ok(mp4)
    }

    /// Nit 2: a panic inside a decode poisons the source's lock, and every
    /// later request is then refused by one name rather than decoding
    /// against a session left half way. The unwind is raised with
    /// `resume_unwind`, the closure's own failure, with no panic hook and no
    /// `unsafe`.
    #[test]
    fn a_panicked_decode_refuses_the_source_by_name_afterwards() -> Result<(), String> {
        let file = synthetic_video_instance(mpeg2_fixtures::M2V, MPEG2_MP_ML, 12)?;
        let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
        let native = source.mpeg2().ok_or("no session")?;
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            native.decode(0, 64, 64, |_| -> Result<(), SourceError> {
                std::panic::resume_unwind(Box::new("a decode that panicked"))
            })
        }));
        assert!(unwound.is_err(), "the closure did not unwind");
        for sample in [0, 5] {
            let refused = native.decode(sample, 64, 64, |_| Ok::<_, SourceError>(()));
            assert_eq!(refused, Err(SourceError::Mpeg2(POISONED)));
        }
        Ok(())
    }

    /// The MONOCHROME2 held frame keeps the stored values it is given, PS3.3
    /// C.11's monochrome chain starts from them, and studio-range black
    /// stays 16 rather than being expanded to 0.
    #[test]
    fn the_monochrome2_held_frame_keeps_stored_values() -> Result<(), String> {
        let file = synthetic_video_instance_as(MPEG2_CONTAINERS[0], MPEG2_MP_ML, 12, true)?;
        let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
        let mut luma = vec![16_u8; 64 * 64];
        if let Some(last) = luma.last_mut() {
            *last = 235;
        }
        let held = crate::preview::held_from_video_luma(
            source.metadata_part10(),
            3,
            12,
            64,
            64,
            luma.clone(),
        )
        .map_err(|e| format!("{e:?}"))?;
        assert_eq!(held.channels(), 1);
        assert!(matches!(
            held.recipe,
            Ok(crate::preview::Recipe::Monochrome(_))
        ));
        assert_eq!(held.packed().map_err(|e| format!("{e:?}"))?.samples, luma);
        assert!(held.validate_owner().is_ok());
        assert!(
            crate::preview::held_from_video_luma(source.metadata_part10(), 12, 12, 64, 64, luma)
                .is_err(),
            "a sample past the table was held"
        );
        Ok(())
    }
    #[test]
    fn stream_sample_beyond_declared_count_previews_with_existing_empty_facts() -> Result<(), String>
    {
        let file = synthetic_video_instance(MP4, H264, 2)?;
        let source = PreparedFolderVideo::prepare(&file).map_err(|e| format!("{e:?}"))?;
        let (facts, calibration) = source.frame_metadata(2);
        assert!(
            facts
                .as_ref()
                .is_ok_and(|facts| facts.row_spacing.is_none())
        );
        assert_eq!(calibration, Err(crate::preview::PreviewError::Frame));
        let frames = u32::try_from(source.table().samples().len()).map_err(|_| "frame count")?;
        let frame = crate::preview::HeldFrame::converted(crate::preview::ConvertedFrame {
            index: 2,
            frames,
            width: 64,
            height: 64,
            rgb: vec![
                Rgb {
                    r: 10.0,
                    g: 20.0,
                    b: 300.0
                };
                64 * 64
            ],
            source_icc: source.source_icc(),
            facts,
            calibration,
        })
        .map_err(|e| format!("{e:?}"))?;
        let preview = crate::preview::render_held(
            &frame,
            crate::preview::FrameRequest {
                frame: 2,
                ..crate::preview::FrameRequest::default()
            },
            &mut Vec::new(),
            &mut crate::colour::ColourScratch::default(),
            &mut Vec::new(),
        )
        .map_err(|e| format!("{e:?}"))?;
        assert_eq!(preview.frame, 2);
        assert_eq!(preview.frames, frames);
        assert_eq!(preview.grey.get(..3), Some([10, 20, 255].as_slice()));
        assert!(preview.facts.row_spacing.is_none());
        assert!(preview.calibration_mm.is_none());
        let value =
            crate::value::value_json(&frame, 2, &[crate::value::ImagePoint { x: 0.5, y: 0.5 }])
                .map_err(|e| format!("{e:?}"))?;
        assert!(value.contains("[10,20,300]"));
        Ok(())
    }
}
