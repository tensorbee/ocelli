//! Native folder plane envelope and bounded temporary owners, F-241.
use crate::held::{FileId, InflightCharge, PageToken, SourceLease, VideoWant, VideoWantError};
use crate::preview::{ConvertedFrame, HeldFrame};
use crate::video_source::{Mpeg2Photometric, SOURCE_BYTE_CAP, SourceError};
use ocelli_pixel::{
    Rgb, VideoPlaneFormat, VideoPlanes, video_plane_layout, video_planes_from_copy,
};
use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

pub(crate) const HEADER_BYTES: usize = 48;
const PIXEL_CAP: usize = SOURCE_BYTE_CAP / size_of::<Rgb>();
pub(crate) const BODY_CAP: usize = HEADER_BYTES + PIXEL_CAP * 3;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Refusal {
    pub(crate) status: u16,
    pub(crate) code: &'static str,
    pub(crate) matrix: Option<u16>,
    /// The static name of the structure an MPEG-2 decode refused, sent as
    /// `X-Ocelli-Video-Reason`. Never a value read from the stream.
    pub(crate) reason: Option<&'static str>,
}
pub(crate) const INVALID: Refusal = Refusal {
    status: 400,
    code: "video-format",
    matrix: None,
    reason: None,
};
pub(crate) const BUSY: Refusal = Refusal {
    status: 503,
    code: "video-busy",
    matrix: None,
    reason: None,
};
const LARGE: Refusal = Refusal {
    status: 413,
    code: "video-size",
    matrix: None,
    reason: None,
};
impl From<VideoWantError> for Refusal {
    fn from(error: VideoWantError) -> Self {
        match error {
            VideoWantError::Invalid => INVALID,
            VideoWantError::Gone => Self {
                status: 410,
                code: "video-gone",
                matrix: None,
                reason: None,
            },
            VideoWantError::Stale => Self {
                status: 409,
                code: "video-stale",
                matrix: None,
                reason: None,
            },
            VideoWantError::Quota | VideoWantError::Allocation => BUSY,
        }
    }
}
impl From<SourceError> for Refusal {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::Gone => Self {
                status: 410,
                code: "video-gone",
                matrix: None,
                reason: None,
            },
            SourceError::Stale => Self {
                status: 409,
                code: "video-stale",
                matrix: None,
                reason: None,
            },
            SourceError::TooLarge => LARGE,
            SourceError::Allocation | SourceError::Cache => BUSY,
            SourceError::NotVideo => Self {
                status: 400,
                code: "video-not-video",
                matrix: None,
                reason: None,
            },
            SourceError::Instance => Self {
                status: 400,
                code: "video-instance",
                matrix: None,
                reason: None,
            },
            SourceError::Mpeg2(structure) => Self {
                status: 400,
                code: "video-mpeg2",
                matrix: None,
                reason: Some(structure),
            },
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            SourceError::PlatformOutput => Self {
                status: 422,
                code: "video-platform-output",
                matrix: None,
                reason: None,
            },
            SourceError::NativeProducer => Self {
                status: 400,
                code: "video-producer",
                matrix: None,
                reason: None,
            },
            SourceError::Colour => Self {
                status: 400,
                code: "video-colour",
                matrix: None,
                reason: None,
            },
            SourceError::Matrix(value) => Self {
                status: 400,
                code: "video-colour",
                matrix: Some(value),
                reason: None,
            },
            SourceError::BitsStored => Self {
                status: 400,
                code: "video-depth",
                matrix: None,
                reason: None,
            },
            SourceError::Demux(_) => Self {
                status: 400,
                code: "video-demux",
                matrix: None,
                reason: None,
            },
            SourceError::Metadata => Self {
                status: 400,
                code: "video-metadata",
                matrix: None,
                reason: None,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    Source,
    Stream,
    Want,
    Release,
    Frame,
}
pub(crate) struct Headers {
    pub(crate) route: Route,
    pub(crate) file: Option<FileId>,
    pub(crate) page: PageToken,
    pub(crate) slot: u32,
    pub(crate) issue: u64,
    pub(crate) want: Option<VideoWant>,
    pub(crate) length: usize,
    pub(crate) close: bool,
}
pub(crate) fn route(header: &str) -> Option<Route> {
    match header.lines().next()?.split_whitespace().nth(1)? {
        "/video-source" => Some(Route::Source),
        "/video-stream" => Some(Route::Stream),
        "/video-want" => Some(Route::Want),
        "/video-release" => Some(Route::Release),
        "/video-frame" => Some(Route::Frame),
        _ => None,
    }
}
fn field<'a>(header: &'a str, name: &str) -> Result<Option<&'a str>, Refusal> {
    let mut found = None;
    for line in header.split("\r\n").skip(1).filter(|line| !line.is_empty()) {
        let (key, value) = line.split_once(':').ok_or(INVALID)?;
        if key.eq_ignore_ascii_case(name) {
            if found.is_some() {
                return Err(INVALID);
            }
            let value = value.strip_prefix(' ').unwrap_or(value);
            if value.trim() != value || value.is_empty() {
                return Err(INVALID);
            }
            found = Some(value);
        }
    }
    Ok(found)
}
fn required<'a>(header: &'a str, name: &str) -> Result<&'a str, Refusal> {
    field(header, name)?.ok_or(INVALID)
}
fn decimal(value: &str) -> Result<u64, Refusal> {
    if value.is_empty()
        || !value.bytes().all(|byte| byte.is_ascii_digit())
        || (value.len() > 1 && value.starts_with('0'))
    {
        return Err(INVALID);
    }
    value.parse().map_err(|_| INVALID)
}
fn scalar(header: &str, name: &str) -> Result<u32, Refusal> {
    u32::try_from(decimal(required(header, name)?)?).map_err(|_| INVALID)
}
pub(crate) fn parse(header: &str) -> Result<Headers, Refusal> {
    let route = route(header).ok_or(INVALID)?;
    let mut first = header.split("\r\n").next().ok_or(INVALID)?.split(' ');
    if first.next() != Some("POST") || first.next().is_none() {
        return Err(INVALID);
    }
    let version = first.next().ok_or(INVALID)?;
    if first.next().is_some() || !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return Err(INVALID);
    }
    if field(header, "Transfer-Encoding")?.is_some() {
        return Err(INVALID);
    }
    let length =
        usize::try_from(decimal(required(header, "Content-Length")?)?).map_err(|_| LARGE)?;
    if route == Route::Frame {
        if length > BODY_CAP {
            return Err(LARGE);
        }
        if length < HEADER_BYTES || required(header, "Content-Type")? != "application/octet-stream"
        {
            return Err(INVALID);
        }
    } else if length != 0 {
        return Err(INVALID);
    }
    let page = PageToken::parse(required(header, "X-Ocelli-Page")?).ok_or(INVALID)?;
    let file = if route == Route::Release {
        None
    } else {
        Some(FileId::parse(required(header, "X-Ocelli-File")?).ok_or(INVALID)?)
    };
    let (slot, issue, want) = if matches!(route, Route::Want | Route::Release | Route::Frame) {
        let slot = scalar(header, "X-Ocelli-Video-Slot")?;
        let issue = decimal(required(header, "X-Ocelli-Video-Issue")?)?;
        if slot > 8 || issue == 0 || issue > (1_u64 << 53) - 1 {
            return Err(INVALID);
        }
        let want = if route == Route::Release {
            None
        } else {
            let sample = scalar(header, "X-Ocelli-Frame")?;
            let epoch = scalar(header, "X-Ocelli-Video-Epoch")?;
            if epoch == 0 {
                return Err(INVALID);
            }
            Some(VideoWant {
                file: file.ok_or(INVALID)?,
                page,
                slot,
                issue,
                sample,
                epoch,
            })
        };
        (slot, issue, want)
    } else {
        (0, 0, None)
    };
    let close = version != "HTTP/1.1"
        || field(header, "Connection")?.is_some_and(|value| value.eq_ignore_ascii_case("close"));
    Ok(Headers {
        route,
        file,
        page,
        slot,
        issue,
        want,
        length,
        close,
    })
}

/// Actual Vec allocation and its charge move and drop together. Used for byte,
/// ten-bit word and RGB storage, never merely as a forwarding wrapper.
pub(crate) struct OwnedBuffer<T> {
    pub(crate) value: Vec<T>,
    pub(crate) charge: InflightCharge,
}
impl<T> OwnedBuffer<T> {
    pub(crate) fn new(count: usize, counter: Arc<AtomicUsize>) -> Result<Self, Refusal> {
        let mut value = Vec::new();
        value.try_reserve_exact(count).map_err(|_| BUSY)?;
        let bytes = value.capacity().checked_mul(size_of::<T>()).ok_or(LARGE)?;
        let charge = InflightCharge::new(counter, bytes).map_err(|_| BUSY)?;
        Ok(Self { value, charge })
    }
}
impl Write for OwnedBuffer<u8> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self
            .value
            .len()
            .checked_add(bytes.len())
            .is_none_or(|len| len > SOURCE_BYTE_CAP)
        {
            return Err(io::Error::other("video reply limit"));
        }
        self.value
            .try_reserve_exact(bytes.len())
            .map_err(|_| io::Error::other("video reply allocation"))?;
        self.charge
            .resize(self.value.capacity())
            .map_err(|_| io::Error::other("video reply charge"))?;
        if self.value.capacity() > SOURCE_BYTE_CAP {
            return Err(io::Error::other("video reply capacity"));
        }
        self.value.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Envelope {
    pub(crate) format: VideoPlaneFormat,
    pub(crate) columns: usize,
    pub(crate) rows: usize,
    pub(crate) payload: usize,
}
fn word(bytes: &[u8; HEADER_BYTES], offset: usize) -> Result<u32, Refusal> {
    let raw: [u8; 4] = bytes
        .get(offset..offset + 4)
        .ok_or(INVALID)?
        .try_into()
        .map_err(|_| INVALID)?;
    Ok(u32::from_le_bytes(raw))
}
pub(crate) fn envelope(
    bytes: &[u8; HEADER_BYTES],
    headers: &Headers,
    source: &SourceLease,
) -> Result<Envelope, Refusal> {
    let want = headers.want.ok_or(INVALID)?;
    let issue = u64::from_le_bytes(
        bytes
            .get(8..16)
            .ok_or(INVALID)?
            .try_into()
            .map_err(|_| INVALID)?,
    );
    if word(bytes, 0)? != 0x3146564f
        || word(bytes, 4)? != 1
        || word(bytes, 44)? != 0
        || issue != want.issue
        || word(bytes, 16)? != want.slot
        || word(bytes, 20)? != want.sample
        || word(bytes, 40)? != want.epoch
    {
        return Err(INVALID);
    }
    let format = match word(bytes, 24)? {
        1 => VideoPlaneFormat::I420,
        2 => VideoPlaneFormat::Nv12,
        3 => VideoPlaneFormat::I420P10,
        _ => return Err(INVALID),
    };
    let width = word(bytes, 28)?;
    let height = word(bytes, 32)?;
    let visible = source.table().codec_config().visible_size;
    let columns = usize::try_from(width).map_err(|_| LARGE)?;
    let rows = usize::try_from(height).map_err(|_| LARGE)?;
    if width == 0
        || height == 0
        || width % 2 != 0
        || height % 2 != 0
        || columns > crate::colour::BAND_PIXELS
        || width != visible.width
        || height != visible.height
        || source.bits_stored()
            != if format == VideoPlaneFormat::I420P10 {
                10
            } else {
                8
            }
    {
        return Err(INVALID);
    }
    let pixels = columns.checked_mul(rows).ok_or(LARGE)?;
    if pixels > PIXEL_CAP || pixels > crate::preview::MAX_PIXELS as usize {
        return Err(LARGE);
    }
    let layout = video_plane_layout(format, columns, rows).map_err(|_| INVALID)?;
    let payload = usize::try_from(word(bytes, 36)?).map_err(|_| LARGE)?;
    if payload != layout.required_bytes()
        || headers.length != HEADER_BYTES.checked_add(payload).ok_or(LARGE)?
    {
        return Err(INVALID);
    }
    Ok(Envelope {
        format,
        columns,
        rows,
        payload,
    })
}

pub(crate) struct ConvertedUpload {
    pub(crate) source: SourceLease,
    pub(crate) frame: HeldFrame,
    pub(crate) charge: InflightCharge,
}
/// Caller owns one of the existing two decode permits for this entire call.
pub(crate) fn convert(
    source: SourceLease,
    want: VideoWant,
    envelope: Envelope,
    payload: OwnedBuffer<u8>,
    counter: Arc<AtomicUsize>,
) -> Result<ConvertedUpload, Refusal> {
    #[cfg(test)]
    let image_decodes_before = crate::preview::decode_ticks();
    let mut words = OwnedBuffer::<u16>::new(
        if envelope.format == VideoPlaneFormat::I420P10 {
            envelope.payload / 2
        } else {
            0
        },
        Arc::clone(&counter),
    )?;
    let planes = video_planes_from_copy(
        &mut words.value,
        &payload.value,
        envelope.format,
        envelope.columns,
        envelope.rows,
    )
    .map_err(|_| INVALID)?;
    let rgb = convert_planes(
        &source,
        &planes,
        envelope.columns,
        envelope.rows,
        Arc::clone(&counter),
    )?;
    let converted = hold_converted(source, want, envelope.columns, envelope.rows, rgb, counter)?;
    #[cfg(test)]
    assert_eq!(
        crate::preview::decode_ticks(),
        image_decodes_before,
        "plane conversion entered the native image decoder on its actual conversion thread"
    );
    Ok(converted)
}

/// The one YBR_PARTIAL_420 conversion of a video frame, through the
/// source's own transform. The posted planes of the page's worker and the
/// planes this process decodes from MPEG-2 both come here.
fn convert_planes(
    source: &SourceLease,
    planes: &VideoPlanes<'_>,
    columns: usize,
    rows: usize,
    counter: Arc<AtomicUsize>,
) -> Result<OwnedBuffer<Rgb>, Refusal> {
    let pixels = columns.checked_mul(rows).ok_or(LARGE)?;
    let mut rgb = OwnedBuffer::<Rgb>::new(pixels, counter)?;
    rgb.value.resize(pixels, Rgb::BLACK);
    source
        .transform()
        .map_video_planes(planes, columns, &mut rgb.value)
        .map_err(|_| INVALID)?;
    Ok(rgb)
}

/// The converted frame moved into its held owner with its metadata.
fn hold_converted(
    source: SourceLease,
    want: VideoWant,
    columns: usize,
    rows: usize,
    rgb: OwnedBuffer<Rgb>,
    counter: Arc<AtomicUsize>,
) -> Result<ConvertedUpload, Refusal> {
    let (facts, calibration) = source.frame_metadata(want.sample);
    let metadata_charge = InflightCharge::new(
        Arc::clone(&counter),
        facts
            .as_ref()
            .map_or(0, crate::preview::FrameFacts::heap_bytes),
    )
    .map_err(|_| BUSY)?;
    let frame = HeldFrame::converted(ConvertedFrame {
        index: want.sample,
        frames: u32::try_from(source.table().samples().len()).map_err(|_| LARGE)?,
        width: u32::try_from(columns).map_err(|_| LARGE)?,
        height: u32::try_from(rows).map_err(|_| LARGE)?,
        rgb: rgb.value,
        source_icc: source.source_icc(),
        facts,
        calibration,
    })
    .map_err(|_| INVALID)?;
    let charge = InflightCharge::new(counter, frame.charged_bytes()).map_err(|_| BUSY)?;
    drop(metadata_charge);
    drop(rgb.charge);
    Ok(ConvertedUpload {
        source,
        frame,
        charge,
    })
}

/// Decode one frame of an MPEG-2 source in this process, F-242 plan item 1,
/// and move it into its held owner: converted once from YBR_PARTIAL_420, or
/// for MONOCHROME2 the Y plane as stored values, plan item 5.
///
/// Caller owns one of the existing two decode permits for this entire call.
pub(crate) fn decode_native(
    source: SourceLease,
    want: VideoWant,
    counter: Arc<AtomicUsize>,
) -> Result<ConvertedUpload, Refusal> {
    #[cfg(test)]
    let image_decodes_before = crate::preview::decode_ticks();

    let visible = source.table().codec_config().visible_size;
    let columns = usize::try_from(visible.width).map_err(|_| LARGE)?;
    let rows = usize::try_from(visible.height).map_err(|_| LARGE)?;
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if let Some(native) = source.platform() {
        let format = if source.bits_stored() == 10 {
            VideoPlaneFormat::I420P10
        } else {
            VideoPlaneFormat::Nv12
        };
        let payload = video_plane_layout(format, columns, rows)
            .map_err(|_| INVALID)?
            .required_bytes();
        let mut planes = OwnedBuffer::new(payload, Arc::clone(&counter))?;
        planes.value.resize(payload, 0);
        native.decode(
            source.table(),
            source.stream(),
            source.codec()?,
            usize::try_from(want.sample).map_err(|_| LARGE)?,
            &mut planes.value,
            &counter,
        )?;
        return convert(
            source,
            want,
            Envelope {
                format,
                columns,
                rows,
                payload,
            },
            planes,
            counter,
        );
    }
    let native = source.mpeg2().ok_or(INVALID)?;
    let frames = u32::try_from(source.table().samples().len()).map_err(|_| LARGE)?;
    let converted = match native.photometric() {
        Mpeg2Photometric::YbrPartial420 => {
            let rgb = native.decode(want.sample, visible.width, visible.height, |bytes| {
                let mut words = Vec::new();
                let planes = video_planes_from_copy(
                    &mut words,
                    bytes,
                    VideoPlaneFormat::I420,
                    columns,
                    rows,
                )
                .map_err(|_| INVALID)?;
                convert_planes(&source, &planes, columns, rows, Arc::clone(&counter))
            })?;
            hold_converted(source, want, columns, rows, rgb, counter)?
        }
        Mpeg2Photometric::Monochrome2 => {
            let luma = native.decode(want.sample, visible.width, visible.height, |bytes| {
                let mut luma = OwnedBuffer::<u8>::new(bytes.len(), Arc::clone(&counter))?;
                luma.value.extend_from_slice(bytes);
                Ok::<_, Refusal>(luma)
            })?;
            let frame = crate::preview::held_from_video_luma(
                source.metadata_part10(),
                want.sample,
                frames,
                visible.width,
                visible.height,
                luma.value,
            )
            .map_err(|_| INVALID)?;
            let charge = InflightCharge::new(counter, frame.charged_bytes()).map_err(|_| BUSY)?;
            drop(luma.charge);
            ConvertedUpload {
                source,
                frame,
                charge,
            }
        }
    };
    #[cfg(test)]
    assert_eq!(
        crate::preview::decode_ticks(),
        image_decodes_before,
        "the MPEG-2 decode entered the native image decoder"
    );
    Ok(converted)
}

pub(crate) fn tuple(want: VideoWant) -> serde_json::Value {
    serde_json::json!({ "file": want.file.header_value(), "page": want.page.header_value(),
        "slot": want.slot, "issue": want.issue, "sample": want.sample, "epoch": want.epoch })
}

pub(crate) fn source_json(
    source: &SourceLease,
    file: FileId,
    page: PageToken,
    counter: Arc<AtomicUsize>,
) -> Result<OwnedBuffer<u8>, Refusal> {
    let table = source.table();
    let config = table.codec_config();
    let declarations = source.declarations();
    // Review pass 2's smell: an MPEG-2 source's facts name the colour's
    // true source, the stream or the PS3.3 default its silence gives, never
    // the container box, so the rule's stored choice is sent and the merged
    // config.colour is not. The choice was made once at prepare, so the
    // rule never runs again here and no refusal can turn into the default.
    let facts_colour = if source.mpeg2().is_some() {
        source.mpeg2_facts_colour()
    } else {
        config.colour
    };
    let colour = facts_colour.map(|value| serde_json::json!({ "matrixCoefficients": value.matrix_coefficients,
        "colourPrimaries": value.colour_primaries, "transferCharacteristics": value.transfer_characteristics,
        "fullRange": value.full_range, "codePointSource": format!("{:?}", value.code_point_source),
        "rangeSource": format!("{:?}", value.range_source) }));
    let mut output = OwnedBuffer::new(0, counter)?;
    let head = serde_json::json!({ "file": file.header_value(), "page": page.header_value(),
        "samples": table.samples().len(), "timescale": table.timescale().map(std::num::NonZeroU32::get),
        "codedSize": { "width": config.coded_size.width, "height": config.coded_size.height },
        "visibleSize": { "width": config.visible_size.width, "height": config.visible_size.height },
        "container": format!("{:?}", table.container()), "codec": config.codec_string,
        "audio": config.has_audio, "interlaced": config.interlaced, "colour": colour,
        "sourceIcc": source.source_icc(), "bitsStored": source.bits_stored(),
        "producer": if source.decodes_locally() { "native" } else { "webcodecs" },
        "photometric": match source.mpeg2().map(crate::video_source::Mpeg2Native::photometric) {
            Some(Mpeg2Photometric::Monochrome2) => "MONOCHROME2",
            _ => "YBR_PARTIAL_420",
        },
        "diagnostics": { "declaredFrames": declarations.number_of_frames,
            "declaredRows": declarations.rows, "declaredColumns": declarations.columns,
            "frameCountDisagrees": u64::from(declarations.number_of_frames) != table.samples().len() as u64,
            "dimensionsDisagree": u32::from(declarations.rows) != config.visible_size.height
                || u32::from(declarations.columns) != config.visible_size.width } });
    serde_json::to_writer(&mut output, &head).map_err(|_| BUSY)?;
    if output.value.pop() != Some(b'}') {
        return Err(INVALID);
    }
    output.write_all(b",\"pts\":[").map_err(|_| BUSY)?;
    for (index, sample) in table.samples().iter().enumerate() {
        if index > 0 {
            output.write_all(b",").map_err(|_| BUSY)?;
        }
        write!(output, "\"{}\"", sample.pts).map_err(|_| BUSY)?;
    }
    output.write_all(b"]}").map_err(|_| BUSY)?;
    Ok(output)
}
