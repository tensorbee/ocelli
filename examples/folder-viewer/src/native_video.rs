//! VideoToolbox state and its retained outputs belong to one prepared source.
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
#[ignore = "requires access to macOS VideoToolbox hardware"]
fn the_independent_synthetic_clip_primes_the_decoder() -> Result<(), SourceError> {
    prime()
}

#[cfg(test)]
#[test]
#[ignore = "requires access to macOS VideoToolbox hardware"]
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
