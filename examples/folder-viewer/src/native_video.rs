//! Platform decoder state and its retained outputs belong to one prepared
//! source. The C adapter is VideoToolbox on macOS and VA-API on Linux.
use crate::native_video_abi::{NativeVideoConfig, NativeVideoCrop, NativeVideoTime};
use crate::native_video_packet::packet_for_platform;
use crate::native_video_session::{NativeDecodeError, NativeVideoSession, NativeVideoSurface};
use crate::native_video_timeline::NativeTimeline;
use crate::video_source::SourceError;
use ocelli_codec::video::{
    SampleFormat, SampleTable, VideoCodec, platform_parameter_sets_match, platform_video_layout,
    sample_head,
};
use std::sync::{Arc, Mutex, atomic::AtomicUsize};

pub(crate) struct NativeVideo {
    config: NativeVideoConfig,
    crop: NativeVideoCrop,
    timeline: NativeTimeline,
    scale: i32,
    surface_bound: usize,
    pub(crate) charged: usize,
    state: Mutex<State>,
}

struct State {
    session: Option<NativeVideoSession>,
    start: usize,
    next: usize,
    skip_rasl: bool,
    pending: Vec<(usize, NativeVideoSurface)>,
}

/// Prime the hardware decoder before the launcher advertises readiness.
pub(crate) fn prime() -> Result<(), SourceError> {
    // The 64×64, four-frame FFmpeg synthetic fixture from generate_video.py.
    // It is independent of the playback benchmark clips and user input.
    const STREAM: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/h264_plain.mp4");
    let codec = VideoCodec::H264;
    let table = ocelli_codec::video::demux(STREAM, codec)
        .map_err(|err| SourceError::Demux(err.structure_name()))?;
    let video = NativeVideo::open(&table, STREAM, codec, 8)?.ok_or(SourceError::PlatformOutput)?;
    let mut planes = [0_u8; 64 * 64 * 3 / 2];
    video.decode(&table, STREAM, codec, 0, &mut planes, &Arc::default())
}

#[cfg(test)]
#[test]
#[ignore = "requires the platform video decoder hardware"]
fn the_independent_synthetic_clip_primes_the_decoder() -> Result<(), SourceError> {
    prime()
}

#[cfg(test)]
#[test]
#[ignore = "requires the platform video decoder hardware"]
fn a_later_cra_leading_picture_decodes_from_the_previous_cra() -> Result<(), SourceError> {
    use sha2::{Digest, Sha256};

    const STREAM: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/hevc_opengop.mp4");
    let codec = VideoCodec::H265;
    let table = ocelli_codec::video::demux(STREAM, codec)
        .map_err(|err| SourceError::Demux(err.structure_name()))?;
    let video = NativeVideo::open(&table, STREAM, codec, 8)?.ok_or(SourceError::PlatformOutput)?;
    // F-241 supplies this fixture's decode and presentation sequence.
    // Presentation 14 is RASL of the CRA at decode position 14. The
    // preceding CRA at position 8 is a valid start, H.265 8.1.3.
    let mut planes = [0_u8; 64 * 64 * 3 / 2];
    video.decode(&table, STREAM, codec, 14, &mut planes, &Arc::default())?;
    // FFmpeg raw NV12, select=eq(n,14), from the synthetic fixture.
    assert_eq!(
        format!("{:x}", Sha256::digest(planes)),
        "f299fd6a9aa4b7d5bdd98e4a8f58ce4b71dac6b526cbb8f416b168f5cf3f5a38"
    );
    Ok(())
}

/// AC5. The visible rectangle of a coded picture with a conformance crop is
/// copied exactly, reading the driver's padded stride. The fixture is the
/// existing 56 by 56 visible, 64 by 64 coded H.264 clip. The gold is an
/// independent FFmpeg NV12 decode of the same stream, one SHA-256 per frame
/// in display order.
#[cfg(test)]
#[test]
#[ignore = "requires the platform video decoder hardware"]
fn the_cropped_visible_planes_match_ffmpeg() -> Result<(), String> {
    use sha2::{Digest, Sha256};

    const STREAM: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/h264_crop.mp4");
    let codec = VideoCodec::H264;
    let table = ocelli_codec::video::demux(STREAM, codec)
        .map_err(|err| err.structure_name().to_string())?;
    let video = NativeVideo::open(&table, STREAM, codec, 8)
        .map_err(|err| err.to_string())?
        .ok_or("the crop fixture did not admit the native producer")?;
    let visible = table.codec_config().visible_size;
    let coded = table.codec_config().coded_size;
    // The proof is the visible rectangle, not the padded coded extent. The
    // existing fixture codes 64 by 64 and crops to 56 by 56.
    if (visible.width, visible.height) != (56, 56) || (coded.width, coded.height) != (64, 64) {
        return Err(format!(
            "unexpected crop fixture: visible {}x{} coded {}x{}",
            visible.width, visible.height, coded.width, coded.height
        ));
    }
    let width = usize::try_from(visible.width).map_err(|_| "width".to_string())?;
    let height = usize::try_from(visible.height).map_err(|_| "height".to_string())?;
    let frame_bytes = width
        .checked_mul(height)
        .and_then(|bytes| bytes.checked_mul(3))
        .map(|bytes| bytes / 2)
        .ok_or("frame size")?;
    if frame_bytes != 56 * 56 * 3 / 2 {
        return Err("the proof buffer is not the visible NV12 extent".to_string());
    }
    let gold = [
        "fad2ae9f16895a854e7b42242713adb9f9f66db35bea2fff00cac06d929c0981",
        "fad2ae9f16895a854e7b42242713adb9f9f66db35bea2fff00cac06d929c0981",
        "fad2ae9f16895a854e7b42242713adb9f9f66db35bea2fff00cac06d929c0981",
        "3521854814bafb80bfee0b9aaaa4698df0427b654498f44bbd60fdd13bce13de",
    ];
    let mut planes = vec![0_u8; frame_bytes];
    for (frame, expected) in gold.iter().enumerate() {
        video
            .decode(&table, STREAM, codec, frame, &mut planes, &Arc::default())
            .map_err(|err| format!("frame {frame}: {err}"))?;
        let hash = format!("{:x}", Sha256::digest(&planes));
        if hash != *expected {
            return Err(format!("frame {frame}: {hash} != {expected}"));
        }
    }
    Ok(())
}

/// AC4. The session handle is opaque and stale-safe: a duplicate close is a
/// no-op and a submit through a closed handle is refused, never a second free.
/// This is Linux VA-API only. VideoToolbox's pointer ABI must never receive a
/// double close or a submit through a closed handle.
#[cfg(target_os = "linux")]
#[cfg(test)]
#[test]
#[ignore = "requires the Linux VA-API device and driver"]
fn a_duplicate_session_close_is_a_no_op_and_a_closed_submit_is_refused() -> Result<(), String> {
    use crate::native_video_abi::{NATIVE_VIDEO_ADAPTER, VideoBytes, VideoParameterSets};

    const STREAM: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/h264_plain.mp4");
    let codec = VideoCodec::H264;
    let table = ocelli_codec::video::demux(STREAM, codec)
        .map_err(|err| err.structure_name().to_string())?;
    let config = table.codec_config();
    let first = table.samples().first().ok_or("the fixture has no sample")?;
    let input = table
        .sample_data(STREAM, first)
        .ok_or("the first sample has no data")?;
    let sets = config
        .platform_parameter_sets(codec, input)
        .map_err(|err| err.structure_name().to_string())?;
    let native_config = NativeVideoConfig {
        codec: 1,
        chroma_depth: 8,
        full_range: 0,
        nal_length_size: match config.sample_format {
            SampleFormat::LengthPrefixed { length_size } => length_size,
            SampleFormat::StartCodes => 4,
        },
    };
    let adapter = NATIVE_VIDEO_ADAPTER
        .get()
        .ok_or("no native video adapter")?;
    let bytes: Vec<VideoBytes> = sets
        .iter()
        .map(|set| VideoBytes {
            ptr: set.as_ptr(),
            len: set.len(),
        })
        .collect();
    let opened = (adapter.open)(
        native_config,
        VideoParameterSets {
            ptr: bytes.as_ptr(),
            len: bytes.len(),
        },
    );
    if opened.status != 0 || opened.session == 0 {
        return Err(format!("open: status {}", opened.status));
    }
    // A live session keeps an invalid packet and an invalid timestamp as
    // BAD_DATA, distinct from the STALE answer for an absent session.
    let empty = (adapter.submit)(
        opened.session,
        VideoBytes {
            ptr: input.as_ptr(),
            len: 0,
        },
        NativeVideoTime { ticks: 0, scale: 1 },
    );
    if empty.status != -2 {
        return Err(format!("an empty packet returned {}", empty.status));
    }
    let zero_scale = (adapter.submit)(
        opened.session,
        VideoBytes {
            ptr: input.as_ptr(),
            len: input.len(),
        },
        NativeVideoTime { ticks: 0, scale: 0 },
    );
    if zero_scale.status != -2 {
        return Err(format!(
            "a zero timestamp scale returned {}",
            zero_scale.status
        ));
    }
    (adapter.close)(opened.session);
    (adapter.close)(opened.session);
    let refused = (adapter.submit)(
        opened.session,
        VideoBytes {
            ptr: input.as_ptr(),
            len: input.len(),
        },
        NativeVideoTime { ticks: 0, scale: 1 },
    );
    if refused.status != -6 {
        return Err(format!(
            "a closed session returned {} instead of STALE",
            refused.status
        ));
    }
    Ok(())
}

/// AC3 and AC4. A ten-bit stream is above the Linux adapter's admitted
/// eight-bit format, so the native producer refuses it before any device
/// surface is created. This proves non-admission only. It does not assert
/// that the portable producer plays the source.
#[cfg(target_os = "linux")]
#[cfg(test)]
#[test]
fn a_ten_bit_source_is_not_admitted_by_the_linux_native_producer() -> Result<(), SourceError> {
    const STREAM: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/hevc_main10.mp4");
    let codec = VideoCodec::H265;
    let table = ocelli_codec::video::demux(STREAM, codec)
        .map_err(|err| SourceError::Demux(err.structure_name()))?;
    if NativeVideo::open(&table, STREAM, codec, 10)?.is_some() {
        return Err(SourceError::PlatformOutput);
    }
    Ok(())
}

/// AC3 through the product's own native API, not the qualification driver.
/// The fixture and gold are generated outside the source tree by
/// `tests/browser/native-video-supplemental.py`. The gold is an independent
/// FFmpeg software decode of the same encoded stream, one NV12 SHA-256 per
/// frame in display order. The test decodes every frame, then seeks backward
/// across GOP boundaries and checks the same planes again.
#[cfg(test)]
#[test]
#[ignore = "requires the platform video decoder hardware and a generated supplemental fixture"]
fn the_supplemental_nv12_planes_match_ffmpeg_and_survive_backward_seeks() -> Result<(), String> {
    use sha2::{Digest, Sha256};

    let fixture = std::env::var("OCELLI_NATIVE_VIDEO_FIXTURE")
        .map_err(|_| "set OCELLI_NATIVE_VIDEO_FIXTURE".to_string())?;
    let gold_path = std::env::var("OCELLI_NATIVE_VIDEO_GOLD")
        .map_err(|_| "set OCELLI_NATIVE_VIDEO_GOLD".to_string())?;
    let bytes = std::fs::read(&fixture).map_err(|err| format!("fixture: {err}"))?;
    let source = crate::video_source::PreparedFolderVideo::prepare_for_viewer(&bytes, true)
        .map_err(|err| err.to_string())?;
    let platform = source
        .platform()
        .ok_or("the supplemental source did not admit the native producer")?;
    let table = source.table();
    let stream = source.stream();
    let codec = source.codec().map_err(|err| err.to_string())?;
    let visible = table.codec_config().visible_size;
    let width = usize::try_from(visible.width).map_err(|_| "width".to_string())?;
    let height = usize::try_from(visible.height).map_err(|_| "height".to_string())?;
    if width < 144 || height < 144 {
        return Err("the supplemental fixture is below the HEVC driver minimum".to_string());
    }
    let frame_bytes = width
        .checked_mul(height)
        .and_then(|bytes| bytes.checked_mul(3))
        .map(|bytes| bytes / 2)
        .ok_or("frame size")?;
    let gold = std::fs::read_to_string(&gold_path).map_err(|err| format!("gold: {err}"))?;
    let gold: Vec<&str> = gold.lines().filter(|line| !line.is_empty()).collect();
    let count = table.samples().len();
    if gold.len() != count {
        return Err(format!("gold has {} hashes for {count} frames", gold.len()));
    }
    if count == 0 {
        return Err("the supplemental fixture has no samples".to_string());
    }
    let mut planes = vec![0_u8; frame_bytes];
    let counter = Arc::new(AtomicUsize::new(0));
    for (frame, expected) in gold.iter().enumerate() {
        platform
            .decode(table, stream, codec, frame, &mut planes, &counter)
            .map_err(|err| format!("frame {frame}: {err}"))?;
        let hash = format!("{:x}", Sha256::digest(&planes));
        if hash != *expected {
            return Err(format!("frame {frame}: {hash} != {expected}"));
        }
    }
    for frame in [count - 1, 0, count / 2] {
        platform
            .decode(table, stream, codec, frame, &mut planes, &counter)
            .map_err(|err| format!("seek {frame}: {err}"))?;
        let expected = gold
            .get(frame)
            .ok_or_else(|| format!("no gold for seek {frame}"))?;
        let hash = format!("{:x}", Sha256::digest(&planes));
        if hash != *expected {
            return Err(format!("seek {frame}: {hash} != {expected}"));
        }
    }
    Ok(())
}

/// AC4 on the qualified adapter: a malformed submission is refused by name,
/// the refused session is retired, and a fresh session decodes a valid sample.
#[cfg(test)]
#[test]
#[ignore = "requires the platform video decoder hardware"]
fn a_refused_submission_retires_the_session_and_a_fresh_session_decodes() -> Result<(), String> {
    const STREAM: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/h264_plain.mp4");
    let codec = VideoCodec::H264;
    let table = ocelli_codec::video::demux(STREAM, codec)
        .map_err(|err| err.structure_name().to_string())?;
    let config = table.codec_config();
    let first = table.samples().first().ok_or("the fixture has no sample")?;
    let input = table
        .sample_data(STREAM, first)
        .ok_or("the first sample has no data")?;
    let sets = config
        .platform_parameter_sets(codec, input)
        .map_err(|err| err.structure_name().to_string())?;
    let native_config = NativeVideoConfig {
        codec: 1,
        chroma_depth: 8,
        full_range: 0,
        nal_length_size: match config.sample_format {
            SampleFormat::LengthPrefixed { length_size } => length_size,
            SampleFormat::StartCodes => 4,
        },
    };
    let mut refused =
        NativeVideoSession::open(native_config, &sets).map_err(|err| format!("open: {err:?}"))?;
    // A length-prefixed slice header with no slice data. The parser refuses
    // it before the device sees a picture.
    let malformed = [0_u8, 0, 0, 1, 0x65];
    let error = match refused.submit(
        &malformed,
        NativeVideoTime { ticks: 0, scale: 1 },
        Arc::default(),
    ) {
        Err(error) => error,
        Ok(_) => return Err("a truncated slice was admitted".to_string()),
    };
    if !matches!(
        error,
        NativeDecodeError::Invalid | NativeDecodeError::SubmitBusy
    ) {
        return Err(format!("unexpected refusal: {error:?}"));
    }
    drop(refused);
    let mut fresh = NativeVideoSession::open(native_config, &sets)
        .map_err(|err| format!("retry open: {err:?}"))?;
    let surface = fresh
        .submit(
            input,
            NativeVideoTime { ticks: 0, scale: 1 },
            Arc::default(),
        )
        .map_err(|err| format!("retry submit: {err:?}"))?;
    if surface.allocated() == 0 {
        return Err("the retry surface was not charged".to_string());
    }
    Ok(())
}

/// The decoder pool and the one readback image are live backing before a
/// single frame is requested. A low-reorder stream makes the old
/// `surface_bound * (pending + 1)` charge one surface while the Linux shim
/// has already allocated the pool and readback. The admitted charge must
/// reconcile to the session's own total bound plus the timeline's heap.
#[cfg(test)]
#[test]
#[ignore = "requires the platform video decoder hardware"]
fn a_low_reorder_source_charges_the_decoder_pool_and_readback_once() -> Result<(), String> {
    const STREAM: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/h264_flag1.mp4");
    let codec = VideoCodec::H264;
    let table = ocelli_codec::video::demux(STREAM, codec)
        .map_err(|err| err.structure_name().to_string())?;
    let config = table.codec_config();
    let pending = usize::try_from(config.reorder_frames.unwrap_or(0))
        .map_err(|_| "the fixture reorder count does not fit".to_string())?;
    if pending != 0 {
        return Err(format!("the fixture is not low-reorder: {pending}"));
    }
    let video = NativeVideo::open(&table, STREAM, codec, 8)
        .map_err(|err| err.to_string())?
        .ok_or("the low-reorder fixture did not admit the native producer")?;
    let first = table.samples().first().ok_or("the fixture has no sample")?;
    let input = table
        .sample_data(STREAM, first)
        .ok_or("the first sample has no data")?;
    let sets = config
        .platform_parameter_sets(codec, input)
        .map_err(|err| err.structure_name().to_string())?;
    let native_config = NativeVideoConfig {
        codec: 1,
        chroma_depth: 8,
        full_range: 0,
        nal_length_size: match config.sample_format {
            SampleFormat::LengthPrefixed { length_size } => length_size,
            SampleFormat::StartCodes => 4,
        },
    };
    let session =
        NativeVideoSession::open(native_config, &sets).map_err(|err| format!("open: {err:?}"))?;
    let total = session.surface_bound();
    let expected = total
        .checked_add(video.timeline.heap_bytes())
        .and_then(|bytes| {
            bytes.checked_add(pending.checked_mul(size_of::<(usize, NativeVideoSurface)>())?)
        })
        .ok_or("charge overflow")?;
    if video.charged != expected {
        return Err(format!(
            "admitted charge {} does not reconcile to the pool and readback {expected}",
            video.charged
        ));
    }
    if total <= 4096 {
        return Err("the pool and readback bound is not larger than one page".to_string());
    }
    Ok(())
}

impl From<NativeDecodeError> for SourceError {
    fn from(value: NativeDecodeError) -> Self {
        match value {
            NativeDecodeError::Busy | NativeDecodeError::SubmitBusy => Self::Cache,
            NativeDecodeError::Unavailable | NativeDecodeError::Invalid => Self::PlatformOutput,
        }
    }
}

impl NativeVideo {
    pub(crate) fn open(
        table: &SampleTable,
        stream: &[u8],
        codec: VideoCodec,
        bits: u16,
    ) -> Result<Option<Self>, SourceError> {
        let config = table.codec_config();
        let codec_id = match codec {
            VideoCodec::H264 => 1,
            VideoCodec::H265 => 2,
            VideoCodec::Mpeg2 => return Ok(None),
        };
        if config.interlaced || !matches!(bits, 8 | 10) {
            return Ok(None);
        }
        let timeline = NativeTimeline::new(
            table.samples().iter().map(|sample| sample.decode_index),
            usize::try_from(config.reorder_frames.unwrap_or(0))
                .map_err(|_| SourceError::TooLarge)?,
        )?;
        let first = timeline.presentation(0).ok_or(NativeDecodeError::Invalid)?;
        let mut state = State {
            session: None,
            start: 0,
            next: 0,
            skip_rasl: false,
            pending: Vec::new(),
        };
        let sample = table
            .samples()
            .get(first)
            .ok_or(NativeDecodeError::Invalid)?;
        if !sample.starts_decode {
            return Ok(None);
        }
        let input = table
            .sample_data(stream, sample)
            .ok_or(NativeDecodeError::Invalid)?;
        let sets = config
            .platform_parameter_sets(codec, input)
            .map_err(|err| SourceError::Demux(err.structure_name()))?;
        if sets.is_empty() {
            return Ok(None);
        }
        let Some(layout) = platform_video_layout(codec, &sets)
            .map_err(|err| SourceError::Demux(err.structure_name()))?
        else {
            return Ok(None);
        };
        if layout.visible != config.visible_size
            || layout.depth != u32::from(bits)
            || !layout.visible.width.is_multiple_of(2)
            || !layout.visible.height.is_multiple_of(2)
        {
            return Ok(None);
        }
        // A single format description can cover repeated parameter sets.
        // Keep streams with a changing description on the portable producer
        // from the beginning, before any native frame is published.
        for sample in table.samples() {
            let input = table
                .sample_data(stream, sample)
                .ok_or(NativeDecodeError::Invalid)?;
            if !platform_parameter_sets_match(codec, config.sample_format, input, &sets) {
                return Ok(None);
            }
        }
        let crop = NativeVideoCrop {
            left: usize::try_from(layout.left).map_err(|_| SourceError::TooLarge)?,
            top: usize::try_from(layout.top).map_err(|_| SourceError::TooLarge)?,
            width: usize::try_from(layout.visible.width).map_err(|_| SourceError::TooLarge)?,
            height: usize::try_from(layout.visible.height).map_err(|_| SourceError::TooLarge)?,
            coded_width: usize::try_from(layout.coded.width).map_err(|_| SourceError::TooLarge)?,
            coded_height: usize::try_from(layout.coded.height)
                .map_err(|_| SourceError::TooLarge)?,
        };
        let scale = match table.timescale() {
            Some(scale) => i32::try_from(scale.get()).map_err(|_| NativeDecodeError::Invalid)?,
            None => 1,
        };
        let native_config = NativeVideoConfig {
            codec: codec_id,
            chroma_depth: u8::try_from(bits).map_err(|_| SourceError::BitsStored)?,
            full_range: u8::from(config.colour.is_some_and(|colour| colour.full_range)),
            nal_length_size: match config.sample_format {
                SampleFormat::LengthPrefixed { length_size } => length_size,
                SampleFormat::StartCodes => 4,
            },
        };
        let session = match NativeVideoSession::open(native_config, &sets) {
            Ok(session) => session,
            Err(NativeDecodeError::Unavailable) => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        state.skip_rasl =
            sample_head(input, codec, config.sample_format).cra || sample.no_rasl_output;
        let surface_bound = session.surface_bound();
        let pending = timeline.pending_surfaces();
        // Linux reports every live backing byte once: the decoder pool and
        // the one readback image. The pending surfaces are references into
        // that pool, so they are not charged again. macOS reports one
        // surface's pixel buffer, and the queue plus the next submission
        // are separate allocations.
        #[cfg(target_os = "linux")]
        let surface_bytes = surface_bound;
        #[cfg(target_os = "macos")]
        let surface_bytes = surface_bound
            .checked_mul(pending + 1)
            .ok_or(SourceError::TooLarge)?;
        // The admitted source funds its whole queue and the next submission.
        // A second check at submission accounts for a retained lease even
        // if the cache retires the file concurrently.
        let charged = surface_bytes
            .checked_add(timeline.heap_bytes())
            .and_then(|n| {
                n.checked_add(pending.checked_mul(size_of::<(usize, NativeVideoSurface)>())?)
            })
            .ok_or(SourceError::TooLarge)?;
        state
            .pending
            .try_reserve_exact(pending)
            .map_err(|_| NativeDecodeError::Busy)?;
        state.session = Some(session);
        Ok(Some(Self {
            config: native_config,
            crop,
            timeline,
            scale,
            surface_bound,
            charged,
            state: Mutex::new(state),
        }))
    }

    pub(crate) fn decode(
        &self,
        table: &SampleTable,
        stream: &[u8],
        codec: VideoCodec,
        target: usize,
        bytes: &mut [u8],
        counter: &Arc<AtomicUsize>,
    ) -> Result<(), SourceError> {
        let mut state = self.state.lock().map_err(|_| NativeDecodeError::Invalid)?;
        let result = self
            .decode_frame(&mut state, table, stream, codec, target, counter)
            .and_then(|surface| surface.copy_crop(self.crop, bytes));
        if matches!(
            result,
            Err(NativeDecodeError::Invalid
                | NativeDecodeError::Unavailable
                | NativeDecodeError::SubmitBusy)
        ) {
            state.pending.clear();
            state.session = None;
        }
        result.map_err(SourceError::from)
    }

    fn decode_frame(
        &self,
        state: &mut State,
        table: &SampleTable,
        stream: &[u8],
        codec: VideoCodec,
        target: usize,
        counter: &Arc<AtomicUsize>,
    ) -> Result<NativeVideoSurface, NativeDecodeError> {
        let config = table.codec_config();
        let samples = table.samples();
        let wanted = samples.get(target).ok_or(NativeDecodeError::Invalid)?;
        let sample_at = |decode| {
            let presentation = self
                .timeline
                .presentation(decode)
                .ok_or(NativeDecodeError::Invalid)?;
            let sample = samples
                .get(presentation)
                .ok_or(NativeDecodeError::Invalid)?;
            let input = table
                .sample_data(stream, sample)
                .ok_or(NativeDecodeError::Invalid)?;
            Ok::<_, NativeDecodeError>((presentation, sample, input))
        };
        let time = |ticks| NativeVideoTime {
            ticks,
            scale: self.scale,
        };

        state
            .pending
            .retain(|(presentation, _)| *presentation >= target);
        if let Some(index) = state
            .pending
            .iter()
            .position(|(presentation, _)| *presentation == target)
        {
            return Ok(state.pending.swap_remove(index).1);
        }
        let wanted_input = table
            .sample_data(stream, wanted)
            .ok_or(NativeDecodeError::Invalid)?;
        let target_rasl = sample_head(wanted_input, codec, config.sample_format).rasl_leading;
        let mut start = self
            .timeline
            .start_point(samples, wanted.decode_index)
            .ok_or(NativeDecodeError::Invalid)?;
        if target_rasl {
            let (_, associated, input) = sample_at(start)?;
            let head = sample_head(input, codec, config.sample_format);
            if !head.cra || associated.no_rasl_output {
                return Err(NativeDecodeError::Invalid);
            }
            // H.265 8.1.3. The RASL picture belongs to the CRA
            // we just found. A previous IDR's flag applies to its own
            // leading pictures, so it remains an eligible seek start.
            start = start
                .checked_sub(1)
                .and_then(|before| self.timeline.start_point(samples, before))
                .ok_or(NativeDecodeError::Invalid)?;
        }
        let (_, first, input) = sample_at(start)?;
        let skip_rasl = first.no_rasl_output || sample_head(input, codec, config.sample_format).cra;
        if state.session.is_none()
            || wanted.decode_index < state.next
            || start > state.next
            || (target_rasl && state.skip_rasl && state.start > start)
        {
            state.pending.clear();
            // Each AVC seek start is an IDR with the admitted parameter sets.
            // It retires pictures from the preceding decode sequence.
            if codec != VideoCodec::H264 || state.session.is_none() {
                state.session = None;
                let sets = config
                    .platform_parameter_sets(codec, input)
                    .map_err(|_| NativeDecodeError::Invalid)?;
                let session = NativeVideoSession::open(self.config, &sets)?;
                if session.surface_bound() > self.surface_bound {
                    return Err(NativeDecodeError::Invalid);
                }
                state.session = Some(session);
            }
            state.start = start;
            state.next = start;
            state.skip_rasl = skip_rasl;
        }
        let session = state.session.as_mut().ok_or(NativeDecodeError::Invalid)?;
        while state.next <= wanted.decode_index {
            let (presentation, sample, input) = sample_at(state.next)?;
            if codec == VideoCodec::H265 {
                let head = sample_head(input, codec, config.sample_format);
                if state.next != state.start && sample.starts_decode {
                    state.skip_rasl = sample.no_rasl_output;
                }
                if state.skip_rasl && head.rasl_leading {
                    if presentation == target {
                        return Err(NativeDecodeError::Invalid);
                    }
                    state.next += 1;
                    continue;
                }
            }
            if presentation > target && state.pending.len() >= self.timeline.pending_surfaces() {
                return Err(NativeDecodeError::Busy);
            }
            let packet = packet_for_platform(input, config.sample_format)?;
            let surface = session.submit(packet.as_ref(), time(sample.pts), Arc::clone(counter))?;
            state.next += 1;
            if !surface.matches_time(time(sample.pts)) {
                return Err(NativeDecodeError::Invalid);
            }
            if presentation == target {
                return Ok(surface);
            }
            if presentation > target {
                state.pending.push((presentation, surface));
            }
        }
        Err(NativeDecodeError::Invalid)
    }
}
