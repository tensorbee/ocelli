//! Preparation of a JPEG XL source before `jxl-oxide` parses any of it.
//!
//! Every codestream whose header declares an embedded ICC profile refuses
//! with [`CodecError::UnsupportedPixelFormat`] (AC13), because Ocelli
//! implements no ICC. Every codestream whose header declares extra channels
//! refuses with the same kind, because [`crate::jpegxl::validate_header`]
//! refuses them later anyway and the pre-check refusal is what keeps the
//! decode off a header whose length grows with its own declarations. Left to
//! the dependency, a stream whose ICC entropy data does not decode is refused
//! [`CodecError::InvalidCodestream`], which reports a corrupt file rather
//! than an unavailable feature, and a stream that declares absurd encoded
//! sizes is worse: `jxl-color` 0.11.0 `icc/decode.rs` resizes its encoded ICC
//! buffer to the codestream's own `enc_size` field, up to `1 << 28` bytes,
//! before it reads the buffer, and that resize is outside `jxl-grid`'s
//! `AllocTracker`. A 26 byte codestream declaring `1 << 28` bytes measured a
//! peak resident set of 270811136 bytes on 2026-11-06 through an unguarded
//! `try_init`, and so did its 29, 46 and 56 byte variants.
//!
//! A container is stripped to its codestream before `jxl-oxide` sees any of
//! it. `jxl-oxide` 0.12.6 `aux_box.rs:72` inflates a `brob` box into an
//! unbounded `Vec` through `brotli_decompressor`, outside the `AllocTracker`
//! that the module documentation of [`crate::jpegxl`] cites as the bound, and
//! `jxl-jbr` 0.2.1 `lib.rs:59` does the same for a `jbrd` box. A container of
//! 1129 bytes whose `brob` box carries 841 bytes of Brotli naming 1 GiB of
//! zeros measured a peak resident set of 1095647232 bytes on 2026-11-06
//! through [`crate::jpegxl::JpegXlDecoder::decode`], and it decoded. So
//! [`prepare`] collects the `jxlc` payload or the `jxlp` payloads in index
//! order and hands `jxl-oxide` that codestream alone. No other box, `brob`,
//! `jbrd`, `Exif`, `xml `, `jumb` or any other, is copied or parsed. A
//! container with no codestream, two `jxlc` boxes, a `jxlc` beside `jxlp`
//! boxes, `jxlp` boxes out of order, or `jxlp` boxes without the last flag is
//! refused before the decode.
//!
//! The header is read by the dependency's own parser, in the order
//! `jxl-oxide` itself reads it, so there is no hand-written walk over the
//! header bits to desynchronise from the parser it protects. The box walk
//! above is byte aligned and fails closed. [`jxl_oxide::ImageHeader`] parses
//! the header, the same parse `try_init` runs, and it reads no ICC byte. On
//! the crafted streams above, a probe that parsed the header and then read
//! the encoded ICC size behind the flag peaked at 2260992 bytes of resident
//! set on 2026-11-06, against 270811136 for the unguarded `try_init` on the
//! same inputs. The probe here does the parse and stops at the flag.
//!
//! Allocation bounds, measured rather than asserted. The extracted
//! codestream of a container is one exact allocation of the codestream's own
//! length, at most the input length, and a bare codestream is borrowed with
//! no copy at all. The header probes allocate nothing. Each probe slices a
//! window of the codestream and each later window doubles, so the probe work
//! is linear in the header length. One constant bound sits outside
//! `AllocTracker` and outside this module's control: `jxl-image` 0.13.0
//! grows the extra channel vector and each channel name while it parses, at
//! most 4096 entries of a name of 1071 bytes, and a 540 byte header
//! declaring 4096 channels measured a 262144 byte block from it before the
//! dependency refused `num_extra too large`. That is constant bounded by the
//! format's own limits, and the refusal kinds it produces are the ones the
//! decode returns.
//!
//! The check fails closed. A header it cannot read to the ICC flag and the
//! extra channel count is refused with [`CodecError::InvalidCodestream`]
//! before any parsing, the same refusal `read_header` returns for a truncated
//! header. A container box whose declared size runs past the end of the input
//! is refused with [`CodecError::InvalidCodestream`] by the walk itself,
//! never shortened to fit, because the box size is the length of the whole
//! box (ISO/IEC 18181-2, whose box syntax comes from ISO/IEC 14496-12). The
//! only bytes that can remain after the last complete box are an incomplete
//! box header. Those bytes are not part of the codestream and are refused as
//! [`CodecError::TrailingData`] after the decode, the same rule a bare
//! codestream is under.

use std::borrow::Cow;

use jxl_bitstream::Bitstream;
use jxl_oxide::ImageHeader;
use jxl_oxide_common::Bundle;

use crate::CodecError;
use crate::jpegxl::{allocation_limit, refuse_trailing};
use crate::{FrameDesc, PixelDataVr, PixelRepresentation};
use jxl_frame::Frame;
use jxl_grid::AllocHandle;
use jxl_oxide::{AllocTracker, image::BitDepth};
use jxl_threadpool::JxlThreadPool;

/// The codestream length of the first header probe, and the factor each
/// later probe grows by. Real headers end well inside the first window.
const FIRST_PROBE_BYTES: usize = 64;

/// The two byte signature of a bare JPEG XL codestream.
const CODESTREAM_SIGNATURE: [u8; 2] = [0xff, 0x0a];

/// The twelve byte signature box of a JPEG XL container.
const CONTAINER_SIGNATURE: [u8; 12] = *b"\x00\x00\x00\x0cJXL \x0d\x0a\x87\x0a";

/// Box types carrying codestream. Every other type is skipped.
const CODESTREAM_BOX: [u8; 4] = *b"jxlc";
const PARTIAL_CODESTREAM_BOX: [u8; 4] = *b"jxlp";

/// A source reduced to what `jxl-oxide` may parse.
pub(crate) struct Prepared<'src> {
    /// The codestream alone. Borrowed from the source for a bare codestream,
    /// copied once for a container.
    codestream: Cow<'src, [u8]>,
    /// The bytes of the source after the last complete container box, with
    /// the number of source bytes before them. `None` for a bare codestream,
    /// whose trailing bytes the decode's trailing rule already sees.
    container_tail: Option<(&'src [u8], usize)>,
}

impl<'src> Prepared<'src> {
    pub(crate) fn codestream(&self) -> &[u8] {
        &self.codestream
    }

    pub(crate) fn container_tail(&self) -> Option<(&'src [u8], usize)> {
        self.container_tail
    }
}

/// Reduces a source to its codestream and refuses a header Ocelli cannot
/// decode before `jxl-oxide` parses any of it.
///
/// [`CodecError::UnsupportedPixelFormat`] when the header declares an
/// embedded ICC profile or any extra channel. [`CodecError::InvalidCodestream`]
/// when the header cannot be read to those fields, when a container box's
/// declared size runs past the end of the input, and when the container
/// breaks the extraction rules listed in the module documentation.
///
/// # Errors
///
/// Returns the refusals described above. The refusal kind can differ from the
/// one the decode alone would return for the same bytes, which is how
/// `declared_icc_refuses_unsupported_before_any_parse` detects this call's
/// removal.
pub(crate) fn prepare(src: &[u8]) -> Result<Prepared<'_>, CodecError> {
    let (codestream, container_tail) = if src.starts_with(&CODESTREAM_SIGNATURE) {
        (Cow::Borrowed(src), None)
    } else if src.starts_with(&CONTAINER_SIGNATURE) {
        let mut total = 0usize;
        let consumed = walk_container(
            src,
            |chunk| {
                total = total.saturating_add(chunk.len());
                Ok(())
            },
            |_, _| Ok(()),
        )?;
        let mut codestream = Vec::new();
        codestream
            .try_reserve_exact(total)
            .map_err(|_| CodecError::DecoderFailure)?;
        walk_container(
            src,
            |chunk| {
                codestream.extend_from_slice(chunk);
                Ok(())
            },
            |_, _| Ok(()),
        )?;
        let tail = src.get(consumed..).ok_or(CodecError::DecoderFailure)?;
        (Cow::Owned(codestream), Some((tail, consumed)))
    } else {
        return Err(CodecError::InvalidCodestream);
    };
    check_header(&codestream)?;
    Ok(Prepared {
        codestream,
        container_tail,
    })
}

/// Prepared input and reconstruction data for the bounded baseline JPEG
/// reconstruction path.
pub(crate) struct RecompressionPrepared<'src> {
    codestream: Cow<'src, [u8]>,
    pub(crate) reconstruction: &'src [u8],
    _input_charge: Option<AllocHandle>,
}

const RECOMPRESSION_INPUT_LIMIT: usize = 16 * 1024 * 1024;
const RECOMPRESSION_OUTPUT_LIMIT: usize = 8 * 1024 * 1024;
const RECOMPRESSION_GRID_LIMIT: usize = 64 * 1024 * 1024;
const RECONSTRUCTION_JPEG_LIMIT: usize = 16 * 1024 * 1024;
const RECONSTRUCTION_WORKSPACE_LIMIT: usize = 24 * 1024 * 1024;
const RECONSTRUCTION_AUXILIARY_LIMIT: usize = 8 * 1024 * 1024;
const RECONSTRUCTION_PHASE_LIMIT: usize = 128 * 1024 * 1024;

#[cfg(test)]
pub(crate) fn prepare_recompression(
    src: &[u8],
    input_limit: usize,
) -> Result<RecompressionPrepared<'_>, CodecError> {
    prepare_recompression_in(src, input_limit, None)
}

fn prepare_recompression_in<'src>(
    src: &'src [u8],
    input_limit: usize,
    tracker: Option<&AllocTracker>,
) -> Result<RecompressionPrepared<'src>, CodecError> {
    if src.len() > input_limit.min(RECOMPRESSION_INPUT_LIMIT) {
        return Err(CodecError::DecoderFailure);
    }
    if !src.starts_with(&CONTAINER_SIGNATURE) {
        return Err(CodecError::InvalidCodestream);
    }
    let mut reconstruction = None;
    let mut first = None;
    let mut total = 0usize;
    let consumed = walk_container(
        src,
        |chunk| {
            if !chunk.is_empty() {
                first.get_or_insert(chunk);
            }
            total = total
                .checked_add(chunk.len())
                .ok_or(CodecError::DecoderFailure)?;
            Ok(())
        },
        |kind, payload| match &kind {
            b"jbrd" => {
                if payload.is_empty() || reconstruction.replace(payload).is_some() {
                    return Err(CodecError::InvalidCodestream);
                }
                Ok(())
            }
            // Only container structure and image payload are admitted. In
            // particular brob, Exif, xml and unknown metadata refuse before
            // either codestream copying or a reconstruction parser runs.
            b"ftyp" | b"jxll" | b"jxlc" | b"jxlp" => Ok(()),
            _ => Err(CodecError::UnsupportedPixelFormat),
        },
    )?;
    refuse_trailing(
        src.get(consumed..).ok_or(CodecError::InvalidCodestream)?,
        consumed,
    )?;
    let reconstruction = reconstruction.ok_or(CodecError::InvalidCodestream)?;
    let first = first.ok_or(CodecError::InvalidCodestream)?;
    let mut input_charge = None;
    let codestream = if first.len() == total {
        Cow::Borrowed(first)
    } else {
        input_charge = tracker
            .map(|tracker| tracker.alloc::<u8>(total))
            .transpose()
            .map_err(|_| CodecError::DecoderFailure)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(total)
            .map_err(|_| CodecError::DecoderFailure)?;
        walk_container(
            src,
            |chunk| {
                bytes.extend_from_slice(chunk);
                Ok(())
            },
            |_, _| Ok(()),
        )?;
        Cow::Owned(bytes)
    };
    Ok(RecompressionPrepared {
        codestream,
        reconstruction,
        _input_charge: input_charge,
    })
}

struct ReconstructionBudgets {
    workspace: AllocTracker,
    grids: AllocTracker,
    input: AllocTracker,
    auxiliary: AllocTracker,
    jpeg: AllocTracker,
}

#[derive(Debug, PartialEq, Eq)]
enum ReconstructionRefusal {
    Busy,
    Decode(CodecError),
}

impl From<CodecError> for ReconstructionRefusal {
    fn from(reason: CodecError) -> Self {
        Self::Decode(reason)
    }
}

impl std::fmt::Display for ReconstructionRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Busy => formatter.write_str("no JPEG reconstruction tracker pair is available"),
            Self::Decode(reason) => reason.fmt(formatter),
        }
    }
}

impl std::error::Error for ReconstructionRefusal {}

impl ReconstructionBudgets {
    fn claim(desc: &FrameDesc, workspace: usize) -> Result<Self, ReconstructionRefusal> {
        Self::claim_phase(desc, workspace, RECONSTRUCTION_PHASE_LIMIT)
    }

    fn claim_phase(
        desc: &FrameDesc,
        workspace: usize,
        phase_limit: usize,
    ) -> Result<Self, ReconstructionRefusal> {
        let grids = allocation_limit(desc)?.min(RECOMPRESSION_GRID_LIMIT);
        let [workspace, grids, input, auxiliary, jpeg] = AllocTracker::try_reconstruction_phase(
            phase_limit.min(RECONSTRUCTION_PHASE_LIMIT),
            [
                workspace.min(RECONSTRUCTION_WORKSPACE_LIMIT),
                grids,
                RECOMPRESSION_INPUT_LIMIT,
                RECONSTRUCTION_AUXILIARY_LIMIT,
                RECONSTRUCTION_JPEG_LIMIT,
            ],
        )
        .map_err(|_| ReconstructionRefusal::Busy)?;
        Ok(Self {
            workspace,
            grids,
            input,
            auxiliary,
            jpeg,
        })
    }
}

#[cfg(test)]
fn reconstruct_jpeg(
    src: &[u8],
    desc: &FrameDesc,
    jpeg: &mut [u8],
) -> Result<usize, ReconstructionRefusal> {
    let output = write_reconstructed_jpeg(src, desc, |_| {
        let capacity = jpeg.len().min(RECONSTRUCTION_JPEG_LIMIT);
        let target = jpeg.get_mut(..capacity).ok_or(CodecError::DecoderFailure)?;
        Ok(std::io::Cursor::new(target))
    })?;
    usize::try_from(output.position())
        .map_err(|_| ReconstructionRefusal::Decode(CodecError::DecoderFailure))
}

fn decode_reconstructed_baseline(
    src: &[u8],
    desc: &FrameDesc,
    output: &mut [u8],
    jpeg_limit: usize,
) -> Result<(), ReconstructionRefusal> {
    if output.len() != desc.output_len() {
        return Err(CodecError::OutputLength {
            expected: desc.output_len(),
            actual: output.len(),
        }
        .into());
    }
    let budgets = ReconstructionBudgets::claim(desc, RECONSTRUCTION_WORKSPACE_LIMIT)?;
    decode_reconstructed_with_budgets(src, desc, output, jpeg_limit, &budgets)
}

fn decode_reconstructed_with_budgets(
    src: &[u8],
    desc: &FrameDesc,
    output: &mut [u8],
    jpeg_limit: usize,
    budgets: &ReconstructionBudgets,
) -> Result<(), ReconstructionRefusal> {
    let reconstructed = write_reconstructed_jpeg_in(src, desc, budgets, |tracker| {
        ReconstructedJpeg::with_limit(jpeg_limit, tracker)
    })?;
    Ok(crate::JpegDecoder::decode_reconstructed_baseline(
        &reconstructed.bytes,
        desc,
        output,
        64 * 1024 * 1024,
    )?)
}

#[cfg(test)]
fn write_reconstructed_jpeg<W: std::io::Write>(
    src: &[u8],
    desc: &FrameDesc,
    writer: impl FnOnce(&AllocTracker) -> Result<W, CodecError>,
) -> Result<W, ReconstructionRefusal> {
    let budgets = ReconstructionBudgets::claim(desc, RECONSTRUCTION_WORKSPACE_LIMIT)?;
    write_reconstructed_jpeg_in(src, desc, &budgets, writer)
}

fn write_reconstructed_jpeg_in<W: std::io::Write>(
    src: &[u8],
    desc: &FrameDesc,
    budgets: &ReconstructionBudgets,
    writer: impl FnOnce(&AllocTracker) -> Result<W, CodecError>,
) -> Result<W, ReconstructionRefusal> {
    let prepared = prepare_recompression_in(src, RECOMPRESSION_INPUT_LIMIT, Some(&budgets.input))?;
    let mut writer = writer(&budgets.jpeg)?;
    prepared.reconstruct_into(desc, &mut writer, budgets, RECONSTRUCTION_WORKSPACE_LIMIT)?;
    Ok(writer)
}

struct ReconstructedJpeg {
    bytes: Vec<u8>,
    limit: usize,
    _jpeg_charge: AllocHandle,
}

impl ReconstructedJpeg {
    fn with_limit(limit: usize, tracker: &AllocTracker) -> Result<Self, CodecError> {
        let limit = limit.min(RECONSTRUCTION_JPEG_LIMIT);
        let jpeg_charge = tracker
            .alloc::<u8>(limit)
            .map_err(|_| CodecError::DecoderFailure)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(limit)
            .map_err(|_| CodecError::DecoderFailure)?;
        Ok(Self {
            bytes,
            limit,
            _jpeg_charge: jpeg_charge,
        })
    }
}

impl std::io::Write for ReconstructedJpeg {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.limit - self.bytes.len() {
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl RecompressionPrepared<'_> {
    /// Witness the reconstruction phase with private storage.
    /// The prepared input, frame and reconstruction owners drop before the
    /// bytes leave it.
    fn reconstruct_into(
        self,
        desc: &FrameDesc,
        writer: &mut impl std::io::Write,
        budgets: &ReconstructionBudgets,
        workspace_limit: usize,
    ) -> Result<(), CodecError> {
        let pool = JxlThreadPool::none();
        let frame = self.load_frame(desc, RECOMPRESSION_INPUT_LIMIT, budgets, &pool)?;
        let data = jxl_jbr::JpegBitstreamData::parse_complete_with_budgets(
            self.reconstruction,
            RECONSTRUCTION_AUXILIARY_LIMIT,
            workspace_limit,
            &budgets.workspace,
            &budgets.auxiliary,
        )
        .map_err(reconstruction_error)?;
        data.write_baseline(&frame, &pool, writer)
            .map_err(reconstruction_error)
    }

    /// Load one controlled frame without opening the general-purpose JPEG XL
    /// raster reader.
    fn load_frame(
        &self,
        desc: &FrameDesc,
        input_copy_limit: usize,
        budgets: &ReconstructionBudgets,
        pool: &JxlThreadPool,
    ) -> Result<Frame<ImageHeader>, CodecError> {
        let photometric = (desc.samples_per_pixel(), desc.photometric_interpretation());
        if desc.bits_allocated() != 8
            || desc.bits_stored() != 8
            || desc.pixel_representation() != PixelRepresentation::Unsigned
            || desc.pixel_data_vr() != PixelDataVr::Ob
            || !matches!(
                photometric,
                (1, "MONOCHROME2") | (3, "YBR_FULL_422" | "XYB" | "RGB")
            )
        {
            return Err(CodecError::UnsupportedPixelFormat);
        }
        if desc.output_len() > RECOMPRESSION_OUTPUT_LIMIT {
            return Err(CodecError::DecoderFailure);
        }
        let assembled = match &self.codestream {
            Cow::Borrowed(_) => 0,
            Cow::Owned(bytes) => bytes.capacity(),
        };
        let remaining_copies = input_copy_limit
            .min(RECOMPRESSION_INPUT_LIMIT)
            .checked_sub(assembled)
            .ok_or(CodecError::DecoderFailure)?;

        let dimensions = [desc.columns(), desc.rows()];
        let mut bitstream = Bitstream::new(&self.codestream);
        let header = ImageHeader::parse_for_reconstruction(&mut bitstream, dimensions)
            .map_err(|_| CodecError::InvalidCodestream)?;
        // The reconstruction provider expects stored JPEG sample geometry.
        if header.metadata.xyb_encoded {
            return Err(CodecError::UnsupportedPixelFormat);
        }
        if !matches!(
            header.metadata.bit_depth,
            BitDepth::IntegerSample { bits_per_sample: 8 }
        ) || header.metadata.grayscale() != (desc.samples_per_pixel() == 1)
        {
            return Err(CodecError::FrameMismatch);
        }
        let mut frame = Frame::parse_for_reconstruction(
            &mut bitstream,
            header,
            &budgets.grids,
            pool.clone(),
            dimensions,
            &budgets.workspace,
        )
        .map_err(reconstruction_frame_error)?;

        let frame_bytes = frame.toc().total_byte_size();
        if frame_bytes > remaining_copies {
            return Err(CodecError::DecoderFailure);
        }
        let bits = bitstream.num_read_bits();
        if !bits.is_multiple_of(8) {
            return Err(CodecError::InvalidCodestream);
        }
        let start = bits / 8;
        let end = start
            .checked_add(frame_bytes)
            .ok_or(CodecError::DecoderFailure)?;
        let frame_input = self
            .codestream
            .get(start..end)
            .ok_or(CodecError::InvalidCodestream)?;
        let tail = self
            .codestream
            .get(end..)
            .ok_or(CodecError::InvalidCodestream)?;
        refuse_trailing(tail, end)?;
        // Group payload backing debits the grid tracker. The combined copy
        // check above also constrains it, with no second phase-account debit.
        if !frame
            .feed_bytes(frame_input)
            .map_err(reconstruction_frame_error)?
            .is_empty()
            || !frame.is_loading_done()
        {
            return Err(CodecError::InvalidCodestream);
        }
        Ok(frame)
    }
}

fn reconstruction_frame_error(error: jxl_frame::Error) -> CodecError {
    reconstruction_error(jxl_jbr::Error::from(error))
}

fn reconstruction_error(error: jxl_jbr::Error) -> CodecError {
    match error {
        jxl_jbr::Error::LimitExceeded | jxl_jbr::Error::ReconstructionWrite(_) => {
            CodecError::DecoderFailure
        }
        jxl_jbr::Error::UnsupportedJpegProfile => CodecError::UnsupportedPixelFormat,
        _ => CodecError::InvalidCodestream,
    }
}

/// Collects the codestream chunks of a container and validates its structure.
///
/// Returns the number of source bytes the walk consumed, which is the input
/// length unless the input ends inside a box header. The sink receives each
/// codestream chunk in order. Every allocation the caller makes from the
/// chunks is bounded by the input length, because each chunk is a slice of
/// the input and the chunks never overlap.
fn walk_container<'a>(
    src: &'a [u8],
    mut sink: impl FnMut(&'a [u8]) -> Result<(), CodecError>,
    mut inspect: impl FnMut([u8; 4], &'a [u8]) -> Result<(), CodecError>,
) -> Result<usize, CodecError> {
    let mut pos = CONTAINER_SIGNATURE.len();
    let mut seen_codestream_box = false;
    let mut seen_partial_box = false;
    let mut partial_finished = false;
    let mut next_partial_index = 0u32;
    let mut any_codestream = false;
    while pos < src.len() {
        let rest = src.get(pos..).ok_or(CodecError::DecoderFailure)?;
        let Some(head) = rest.get(..8) else {
            // Not enough input for a box header. The dependency holds the
            // same bytes and waits for more, and there is no more, so the
            // remainder is the container tail.
            break;
        };
        // Copied and destructured rather than indexed, because the workspace
        // runs clippy with -D warnings and indexing_slicing is a warning.
        let head: [u8; 8] = head.try_into().map_err(|_| CodecError::DecoderFailure)?;
        let [s0, s1, s2, s3, t0, t1, t2, t3] = head;
        let declared_size = u32::from_be_bytes([s0, s1, s2, s3]);
        let box_type = [t0, t1, t2, t3];
        let (header_len, declared): (usize, Option<u64>) = if declared_size == 1 {
            // Extended size: the type is followed by a 64 bit size covering
            // the whole box.
            let Some(xl) = rest.get(8..16) else {
                break;
            };
            let xl: [u8; 8] = xl.try_into().map_err(|_| CodecError::DecoderFailure)?;
            let whole = u64::from_be_bytes(xl);
            let payload = whole.checked_sub(16).ok_or(CodecError::InvalidCodestream)?;
            (16, Some(payload))
        } else if declared_size == 0 {
            // The box runs to the end of the input.
            (8, None)
        } else {
            let payload = u64::from(declared_size)
                .checked_sub(8)
                .ok_or(CodecError::InvalidCodestream)?;
            (8, Some(payload))
        };
        let available = rest.len() - header_len;
        let payload_len = match declared {
            None => available,
            // The size is the length of the whole box, so a declared payload
            // past the input is a truncated or malformed box. It is refused
            // rather than shortened to fit, and a 64 bit size that no
            // address space could hold is refused the same way.
            Some(n) => {
                let n = usize::try_from(n).map_err(|_| CodecError::InvalidCodestream)?;
                if n > available {
                    return Err(CodecError::InvalidCodestream);
                }
                n
            }
        };
        let payload = rest
            .get(header_len..header_len + payload_len)
            .ok_or(CodecError::DecoderFailure)?;
        inspect(box_type, payload)?;
        match box_type {
            CODESTREAM_BOX => {
                if seen_codestream_box {
                    // Two jxlc boxes.
                    return Err(CodecError::InvalidCodestream);
                }
                if seen_partial_box {
                    // A jxlc beside jxlp boxes.
                    return Err(CodecError::InvalidCodestream);
                }
                seen_codestream_box = true;
                any_codestream = true;
                sink(payload)?;
            }
            PARTIAL_CODESTREAM_BOX => {
                if seen_codestream_box {
                    // A jxlp beside a jxlc box.
                    return Err(CodecError::InvalidCodestream);
                }
                if partial_finished {
                    // A jxlp after the final one.
                    return Err(CodecError::InvalidCodestream);
                }
                let (index_bytes, chunk) = payload.split_at_checked(4).ok_or(
                    // Too short to carry its index.
                    CodecError::InvalidCodestream,
                )?;
                let index_bytes: [u8; 4] = index_bytes
                    .try_into()
                    .map_err(|_| CodecError::DecoderFailure)?;
                let raw = u32::from_be_bytes(index_bytes);
                let is_last = raw & 0x8000_0000 != 0;
                let index = raw & 0x7FFF_FFFF;
                if index != next_partial_index {
                    // Out of order.
                    return Err(CodecError::InvalidCodestream);
                }
                next_partial_index = next_partial_index
                    .checked_add(1)
                    .ok_or(CodecError::DecoderFailure)?;
                if is_last {
                    partial_finished = true;
                }
                seen_partial_box = true;
                any_codestream = true;
                sink(chunk)?;
            }
            // brob, jbrd, Exif, xml , jumb, ftyp, jxll and every unknown
            // type are skipped whole. None of their bytes are copied and
            // none reach the sink.
            _ => {}
        }
        pos += header_len + payload_len;
    }
    if !any_codestream {
        // A container with no codestream.
        return Err(CodecError::InvalidCodestream);
    }
    if seen_partial_box && !partial_finished {
        // jxlp boxes without the last flag.
        return Err(CodecError::InvalidCodestream);
    }
    Ok(pos)
}

/// Why a header probe did not reach the fields the refusal needs.
enum Probe {
    /// The header parsed with no ICC profile and no extra channel.
    Clear,
    /// The header parsed and declares one of the two.
    Refuse,
    /// The input ended inside the header, and more codestream may complete it.
    NeedMoreHeader,
    /// The header is definitively invalid, whatever follows it.
    UnreadableHeader,
}

/// Refuses a header that declares an ICC profile or extra channels.
///
/// Each probe doubles the window it reads, so the total probe work is linear
/// in the header length. A parse over a window that ends inside the header is
/// [`Probe::NeedMoreHeader`], because a parse error in a prefix is always an
/// input shortage: the parser reads forward only, so a defect in the bits it
/// did read is reported whatever follows. When the window covers the whole
/// codestream and the header is still incomplete, the input is exhausted and
/// the refusal is [`CodecError::InvalidCodestream`].
fn check_header(codestream: &[u8]) -> Result<(), CodecError> {
    let mut window = FIRST_PROBE_BYTES;
    loop {
        match probe(codestream, window) {
            Probe::Clear => return Ok(()),
            Probe::Refuse => return Err(CodecError::UnsupportedPixelFormat),
            Probe::NeedMoreHeader => {
                if window >= codestream.len() {
                    return Err(CodecError::InvalidCodestream);
                }
                window = window.saturating_mul(2);
            }
            Probe::UnreadableHeader => return Err(CodecError::InvalidCodestream),
        }
    }
}

/// Parses a header over the first `limit` bytes of the codestream.
fn probe(codestream: &[u8], limit: usize) -> Probe {
    let window = limit.min(codestream.len());
    let Some(prefix) = codestream.get(..window) else {
        return Probe::NeedMoreHeader;
    };
    let mut bitstream = Bitstream::new(prefix);
    let header = match <ImageHeader as Bundle<()>>::parse(&mut bitstream, ()) {
        Ok(header) => header,
        Err(error) => {
            return if error.unexpected_eof() {
                Probe::NeedMoreHeader
            } else {
                Probe::UnreadableHeader
            };
        }
    };
    if header.metadata.colour_encoding.want_icc() || !header.metadata.ec_info.is_empty() {
        Probe::Refuse
    } else {
        Probe::Clear
    }
}

pub(crate) struct JpegXlRecompressionDecoder;

impl JpegXlRecompressionDecoder {
    pub(crate) fn decode_with_status(
        &self,
        source: &[u8],
        desc: &FrameDesc,
        output: &mut [u8],
    ) -> Result<(), crate::DecodeRefusal> {
        decode_reconstructed_baseline(source, desc, output, RECONSTRUCTION_JPEG_LIMIT).map_err(
            |reason| match reason {
                ReconstructionRefusal::Busy => crate::DecodeRefusal::ReconstructionBusy,
                ReconstructionRefusal::Decode(error) => crate::DecodeRefusal::Codec(error),
            },
        )
    }
}

impl crate::Decoder for JpegXlRecompressionDecoder {
    fn transfer_syntaxes(&self) -> &'static [&'static str] {
        &["1.2.840.10008.1.2.4.111"]
    }

    fn decode_photometric_interpretation(
        &self,
        desc: &FrameDesc,
    ) -> crate::DecodePhotometricInterpretation {
        if desc.samples_per_pixel() == 3 {
            crate::DecodePhotometricInterpretation::Rgb
        } else {
            crate::DecodePhotometricInterpretation::Preserved
        }
    }

    fn decode_sample_layout(&self, _desc: &FrameDesc) -> crate::DecodeSampleLayout {
        crate::DecodeSampleLayout::Interleaved
    }

    fn decode(&self, source: &[u8], desc: &FrameDesc, output: &mut [u8]) -> Result<(), CodecError> {
        self.decode_with_status(source, desc, output)
            .map_err(|refusal| match refusal {
                crate::DecodeRefusal::ReconstructionBusy => CodecError::DecoderFailure,
                crate::DecodeRefusal::Codec(error) => error,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AllocTracker, JxlThreadPool, ReconstructionBudgets, ReconstructionRefusal, prepare,
    };
    use crate::{CodecError, FrameDesc, FrameDescInput, PixelDataVr, PixelRepresentation};

    use std::sync::{Mutex, MutexGuard, PoisonError};

    static RECONSTRUCTION_FIXTURES: Mutex<()> = Mutex::new(());

    // These fixtures share the process-wide reconstruction tracker slots.
    fn lock_reconstruction_fixtures() -> MutexGuard<'static, ()> {
        RECONSTRUCTION_FIXTURES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    // A fixture-specific bound below the product workspace. The exact
    // overlap can vary with the target's descriptor layout.
    const BASELINE_FRAME_WORKSPACE: usize = 4 * 1024 * 1024;
    // The single-group fixture retains a TOC entry and the matching group
    // descriptor, which includes its input buffer and optional grid charge.
    fn baseline_descriptor_workspace(desc: &FrameDesc) -> Result<usize, ReconstructionRefusal> {
        let tracker = ReconstructionBudgets::claim(desc, 0)?;
        let grid_charge = Some(
            tracker
                .grids
                .alloc::<u8>(0)
                .map_err(|_| CodecError::DecoderFailure)?,
        );
        Ok(2 * size_of::<jxl_frame::data::TocGroup>()
            + size_of::<Vec<u8>>()
            + size_of_val(&grid_charge))
    }

    #[test]
    #[ignore = "claims the process-local slots and runs in its own selected test process"]
    fn busy_reconstruction_keeps_private_output_and_allows_retry()
    -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        let descriptor = baseline_descriptor()?;
        let mut held = Vec::with_capacity(8);
        for _ in 0..8 {
            held.push(ReconstructionBudgets::claim(&descriptor, 1)?);
        }
        let mut jpeg = [0xa5; include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg").len()];
        assert_eq!(
            super::reconstruct_jpeg(source, &descriptor, &mut jpeg),
            Err(ReconstructionRefusal::Busy)
        );
        assert!(jpeg.iter().all(|&byte| byte == 0xa5));
        drop(held.pop());
        assert_eq!(
            super::reconstruct_jpeg(source, &descriptor, &mut jpeg)?,
            original.len()
        );
        assert_eq!(&jpeg, original);
        Ok(())
    }

    #[test]
    #[ignore = "claims all process-local slots and runs in its own selected test process"]
    fn registry_reconstruction_busy_is_typed_and_retry_is_exact()
    -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        use crate::{
            Capability, DecodeRefusal, Registry, register_jpeg_decoders, register_jpegxl_decoders,
        };

        let syntax = "1.2.840.10008.1.2.4.111";
        let baseline = "1.2.840.10008.1.2.4.50";
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        let descriptor = baseline_descriptor()?;
        let mut registry = Registry::new();
        register_jpeg_decoders(&mut registry)?;
        let mut actual = vec![0xa5; descriptor.output_len()];
        let mut expected = vec![0; descriptor.output_len()];
        assert_eq!(registry.capability(syntax), Capability::KnownUnavailable);
        assert_eq!(
            registry.decode_with_status(syntax, source, &descriptor, &mut actual),
            Err(DecodeRefusal::Codec(CodecError::KnownUnavailable))
        );

        register_jpegxl_decoders(&mut registry)?;
        assert_eq!(registry.capability(syntax), Capability::Available);
        assert_eq!(
            registry.decode_photometric_interpretation(syntax, &descriptor)?,
            crate::DecodePhotometricInterpretation::Rgb
        );
        let mut held = Vec::with_capacity(8);
        for _ in 0..8 {
            held.push(ReconstructionBudgets::claim(&descriptor, 1)?);
        }
        assert_eq!(
            registry.decode_with_status(syntax, source, &descriptor, &mut actual),
            Err(DecodeRefusal::ReconstructionBusy)
        );
        assert_eq!(
            registry.decode(syntax, source, &descriptor, &mut actual),
            Err(CodecError::DecoderFailure)
        );
        assert!(actual.iter().all(|&byte| byte == 0xa5));
        registry.decode(baseline, original, &descriptor, &mut expected)?;
        assert!(
            expected
                .windows(2)
                .any(|pair| matches!(pair, [left, right] if left != right))
        );

        drop(held.pop());
        registry.decode_with_status(syntax, source, &descriptor, &mut actual)?;
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn valid_reconstruction_obeys_one_live_phase_budget_and_releases_each_owner()
    -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        use super::{
            RECONSTRUCTION_JPEG_LIMIT, RECONSTRUCTION_PHASE_LIMIT, RECONSTRUCTION_WORKSPACE_LIMIT,
            ReconstructedJpeg, decode_reconstructed_with_budgets, write_reconstructed_jpeg_in,
        };
        use crate::{Decoder, JpegDecoder};

        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        let descriptor = baseline_descriptor()?;
        let claim = |cap| {
            ReconstructionBudgets::claim_phase(&descriptor, RECONSTRUCTION_WORKSPACE_LIMIT, cap)
        };
        let write = |budgets: &ReconstructionBudgets| {
            write_reconstructed_jpeg_in(source, &descriptor, budgets, |tracker| {
                ReconstructedJpeg::with_limit(RECONSTRUCTION_JPEG_LIMIT, tracker)
            })
        };

        let mut low = RECONSTRUCTION_JPEG_LIMIT;
        let mut high = RECONSTRUCTION_PHASE_LIMIT;
        assert_eq!(write(&claim(high)?)?.bytes, original);
        while low < high {
            let middle = low + (high - low) / 2;
            match write(&claim(middle)?) {
                Ok(_) => high = middle,
                Err(ReconstructionRefusal::Decode(CodecError::DecoderFailure)) => low = middle + 1,
                Err(error) => return Err(error.into()),
            }
        }
        let exact = low;
        assert!(exact > RECONSTRUCTION_JPEG_LIMIT);
        assert!(exact < RECONSTRUCTION_WORKSPACE_LIMIT);

        let short = claim(exact - 1)?;
        let mut actual = vec![0xa5; descriptor.output_len()];
        assert_eq!(
            decode_reconstructed_with_budgets(
                source,
                &descriptor,
                &mut actual,
                RECONSTRUCTION_JPEG_LIMIT,
                &short,
            ),
            Err(ReconstructionRefusal::Decode(CodecError::DecoderFailure)),
        );
        assert!(actual.iter().all(|&byte| byte == 0xa5));
        // The smaller phase fits wholly within this component's independent
        // limit. Holding that charge verifies every failed owner refunded.
        let refunded = short.workspace.alloc::<u8>(exact - 1)?;
        assert!(short.auxiliary.alloc::<u8>(1).is_err());
        drop((refunded, short));

        let budgets = claim(exact)?;
        let jpeg = write(&budgets)?;
        assert_eq!(jpeg.bytes, original);
        assert!(budgets.jpeg.alloc::<u8>(1).is_err());
        // Only the complete JPEG is still live at the phase boundary.
        let room = budgets
            .workspace
            .alloc::<u8>(exact - RECONSTRUCTION_JPEG_LIMIT)?;
        assert!(budgets.auxiliary.alloc::<u8>(1).is_err());
        drop((room, jpeg));

        let mut expected = vec![0; descriptor.output_len()];
        JpegDecoder::baseline().decode(original, &descriptor, &mut expected)?;
        decode_reconstructed_with_budgets(
            source,
            &descriptor,
            &mut actual,
            RECONSTRUCTION_JPEG_LIMIT,
            &budgets,
        )?;
        assert_eq!(actual, expected);
        let refunded = budgets.workspace.alloc::<u8>(exact)?;
        assert!(budgets.auxiliary.alloc::<u8>(1).is_err());
        drop(refunded);
        eprintln!("valid RGB shared reconstruction phase capacity: {exact} bytes");
        Ok(())
    }

    #[test]
    fn complete_auxiliary_obeys_its_component_inside_the_shared_phase()
    -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        use super::{
            RECOMPRESSION_INPUT_LIMIT, RECONSTRUCTION_AUXILIARY_LIMIT,
            RECONSTRUCTION_WORKSPACE_LIMIT, prepare_recompression_in,
        };
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let descriptor = baseline_descriptor()?;
        let budgets = ReconstructionBudgets::claim(&descriptor, RECONSTRUCTION_WORKSPACE_LIMIT)?;
        let prepared =
            prepare_recompression_in(source, RECOMPRESSION_INPUT_LIMIT, Some(&budgets.input))?;
        let _frame = prepared.load_frame(
            &descriptor,
            RECOMPRESSION_INPUT_LIMIT,
            &budgets,
            &JxlThreadPool::none(),
        )?;
        let parse = || {
            jxl_jbr::JpegBitstreamData::parse_complete_with_budgets(
                prepared.reconstruction,
                RECONSTRUCTION_AUXILIARY_LIMIT,
                RECONSTRUCTION_WORKSPACE_LIMIT,
                &budgets.workspace,
                &budgets.auxiliary,
            )
        };

        budgets
            .auxiliary
            .shrink_limit(RECONSTRUCTION_AUXILIARY_LIMIT - 17)?;
        assert!(matches!(parse(), Err(jxl_jbr::Error::LimitExceeded)));
        assert!(budgets.auxiliary.alloc::<u8>(17).is_ok());
        budgets.auxiliary.expand_limit(1);
        let admitted = parse()?;
        assert!(budgets.auxiliary.alloc::<u8>(1).is_err());
        drop(admitted);
        assert!(budgets.auxiliary.alloc::<u8>(18).is_ok());
        Ok(())
    }

    #[test]
    fn bounded_reconstruction_then_baseline_matches_the_original()
    -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        use crate::{Decoder, JpegDecoder};

        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        let descriptor = baseline_descriptor()?;
        let mut expected = vec![0; descriptor.output_len()];
        JpegDecoder::baseline().decode(original, &descriptor, &mut expected)?;

        let mut jpeg = [0; include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg").len()];
        let mut output = vec![0xa5; descriptor.output_len()];
        let decode = |jpeg: &mut [u8], output: &mut [u8], baseline_workspace| {
            let size = super::reconstruct_jpeg(source, &descriptor, jpeg)?;
            let restored = jpeg.get(..size).ok_or(CodecError::DecoderFailure)?;
            assert_eq!(restored, original);
            JpegDecoder::decode_reconstructed_baseline(
                restored,
                &descriptor,
                output,
                baseline_workspace,
            )
            .map_err(ReconstructionRefusal::from)
        };
        let (_, short_jpeg) = jpeg.split_first_mut().ok_or("missing JPEG scratch")?;
        assert_eq!(
            decode(short_jpeg, &mut output, 64 * 1024 * 1024),
            Err(ReconstructionRefusal::Decode(CodecError::DecoderFailure)),
        );
        assert!(output.iter().all(|&sample| sample == 0xa5));
        assert_eq!(
            decode(&mut jpeg, &mut output, 1),
            Err(ReconstructionRefusal::Decode(CodecError::DecoderFailure))
        );
        assert!(output.iter().all(|&sample| sample == 0xa5));
        decode(&mut jpeg, &mut output, 64 * 1024 * 1024)?;
        assert_eq!(output, expected);

        let mut refused = 1;
        let mut accepted = 64 * 1024 * 1024;
        while accepted - refused > 1 {
            let limit = refused + (accepted - refused) / 2;
            output.fill(0xa5);
            match JpegDecoder::decode_reconstructed_baseline(&jpeg, &descriptor, &mut output, limit)
            {
                Ok(()) => {
                    assert_eq!(output, expected);
                    accepted = limit;
                }
                Err(CodecError::DecoderFailure) => {
                    assert!(output.iter().all(|&sample| sample == 0xa5));
                    refused = limit;
                }
                Err(error) => return Err(error.into()),
            }
        }
        eprintln!("Baseline JPEG decoder workspace: {accepted} bytes");
        Ok(())
    }

    #[test]
    fn owning_reconstruction_writer_has_no_growth_and_refuses_before_baseline()
    -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        use crate::{Decoder, JpegDecoder};

        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        let descriptor = baseline_descriptor()?;
        let mut output = vec![0xa5; descriptor.output_len()];
        assert_eq!(
            super::decode_reconstructed_baseline(
                source,
                &descriptor,
                &mut output,
                original.len() - 1
            ),
            Err(ReconstructionRefusal::Decode(CodecError::DecoderFailure))
        );
        assert!(output.iter().all(|&sample| sample == 0xa5));
        let restored = super::write_reconstructed_jpeg(source, &descriptor, |tracker| {
            super::ReconstructedJpeg::with_limit(original.len(), tracker)
        })?;
        assert_eq!(restored.bytes.capacity(), original.len());
        assert_eq!(&restored.bytes, original);
        let mut expected = vec![0; descriptor.output_len()];
        JpegDecoder::baseline().decode(original, &descriptor, &mut expected)?;
        super::decode_reconstructed_baseline(source, &descriptor, &mut output, 16 * 1024 * 1024)?;
        assert_eq!(output, expected);
        Ok(())
    }

    #[test]
    fn frame_jbr_header_and_group_data_share_one_workspace()
    -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let _fixture = lock_reconstruction_fixtures();
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        let prepared = super::prepare_recompression(source, source.len())?;
        let descriptor = baseline_descriptor()?;
        let pool = JxlThreadPool::none();
        let run = |cap| -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
            let budgets = ReconstructionBudgets::claim(&descriptor, cap)?;
            let frame = prepared.load_frame(
                &descriptor,
                super::RECOMPRESSION_INPUT_LIMIT,
                &budgets,
                &pool,
            )?;
            let global = frame
                .try_parse_lf_global::<i16>()
                .ok_or("missing low-frequency global data")?
                .map_err(jxl_jbr::Error::from)?;
            assert_eq!(
                global
                    .gmodular
                    .ma_config()
                    .map(|config| config.num_tree_nodes()),
                Some(5)
            );
            drop(global);
            let data = jxl_jbr::JpegBitstreamData::parse_complete_with_workspace(
                prepared.reconstruction,
                18,
                cap,
                &budgets.workspace,
            )?;
            let mut restored = [0; include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg").len()];
            let mut output = std::io::Cursor::new(restored.as_mut_slice());
            data.reconstruct(&frame, &[], &[], &[], &pool)?
                .write(&mut output)?;
            assert_eq!(output.position(), original.len() as u64);
            assert_eq!(&restored, original);
            drop(data);
            drop(frame);
            budgets.workspace.shrink_limit(cap)?;
            Ok(())
        };

        let descriptors = baseline_descriptor_workspace(&descriptor)?;
        let short = ReconstructionBudgets::claim(&descriptor, descriptors - 1)?;
        assert!(matches!(
            prepared.load_frame(&descriptor, super::RECOMPRESSION_INPUT_LIMIT, &short, &pool),
            Err(CodecError::DecoderFailure)
        ));
        drop(short);
        let budgets = ReconstructionBudgets::claim(&descriptor, descriptors)?;
        let frame = prepared.load_frame(
            &descriptor,
            super::RECOMPRESSION_INPUT_LIMIT,
            &budgets,
            &pool,
        )?;
        let result = frame
            .try_parse_lf_global::<i16>()
            .ok_or("missing low-frequency global data")?
            .map_err(jxl_jbr::Error::from);
        assert!(matches!(result, Err(jxl_jbr::Error::LimitExceeded)));
        drop(frame);
        budgets.workspace.shrink_limit(descriptors)?;
        drop(budgets);

        let tracker = AllocTracker::with_limit(BASELINE_FRAME_WORKSPACE);
        let data = jxl_jbr::JpegBitstreamData::parse_complete_with_workspace(
            prepared.reconstruction,
            18,
            BASELINE_FRAME_WORKSPACE,
            &tracker,
        )?;
        assert!(tracker.alloc::<u8>(BASELINE_FRAME_WORKSPACE).is_err());
        drop(data);
        tracker.shrink_limit(BASELINE_FRAME_WORKSPACE)?;

        run(BASELINE_FRAME_WORKSPACE)?;
        let (mut short, mut enough) = (descriptors, BASELINE_FRAME_WORKSPACE);
        while enough - short > 1 {
            let middle = short + (enough - short) / 2;
            match run(middle) {
                Ok(()) => enough = middle,
                Err(error) if insufficient_workspace(error.as_ref()) => short = middle,
                Err(error) => return Err(error),
            }
        }
        run(enough)?;
        let Err(error) = run(enough - 1) else {
            return Err("accepted a workspace one byte below the fixture boundary".into());
        };
        assert!(insufficient_workspace(error.as_ref()));
        eprintln!("Baseline frame, JBR header, group and scan workspace: {enough} bytes");
        Ok(())
    }

    fn insufficient_workspace(error: &(dyn std::error::Error + 'static)) -> bool {
        matches!(
            error.downcast_ref::<jxl_jbr::Error>(),
            Some(jxl_jbr::Error::LimitExceeded)
        )
    }

    #[test]
    fn reconstruction_frame_loading_retains_the_typed_budget_refusal() -> Result<(), &'static str> {
        let nested = jxl_frame::Error::Bitstream(jxl_bitstream::Error::Io(
            std::io::ErrorKind::OutOfMemory.into(),
        ));
        let grid_budget = AllocTracker::with_limit(0)
            .alloc::<u8>(1)
            .err()
            .ok_or("zero-byte tracker accepted an allocation")?;
        assert_eq!(
            super::reconstruction_frame_error(jxl_frame::Error::Buffer(grid_budget)),
            CodecError::DecoderFailure
        );
        assert_eq!(
            super::reconstruction_frame_error(nested),
            CodecError::DecoderFailure
        );
        assert_eq!(
            super::reconstruction_frame_error(jxl_frame::Error::InvalidTocPermutation),
            CodecError::InvalidCodestream
        );
        Ok(())
    }

    fn baseline_descriptor() -> Result<FrameDesc, crate::FrameDescError> {
        FrameDesc::new(FrameDescInput {
            rows: 64,
            columns: 96,
            samples_per_pixel: 3,
            bits_allocated: 8,
            bits_stored: 8,
            high_bit: 7,
            pixel_representation: PixelRepresentation::Unsigned,
            photometric_interpretation: "RGB".to_owned(),
            pixel_data_vr: PixelDataVr::Ob,
        })
    }

    fn monochrome_descriptor(rows: u16, columns: u16) -> Result<FrameDesc, crate::FrameDescError> {
        FrameDesc::new(FrameDescInput {
            rows,
            columns,
            samples_per_pixel: 1,
            bits_allocated: 8,
            bits_stored: 8,
            high_bit: 7,
            pixel_representation: PixelRepresentation::Unsigned,
            photometric_interpretation: "MONOCHROME2".to_owned(),
            pixel_data_vr: PixelDataVr::Ob,
        })
    }

    #[test]
    fn monochrome_reconstruction_matches_multigroup_original()
    -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        use crate::{Decoder, JpegDecoder};

        let source = include_bytes!("../tests/fixtures/synthetic-multigroup.jxl");
        let original = include_bytes!("../tests/fixtures/synthetic-multigroup.jpg");
        let descriptor = monochrome_descriptor(288, 512)?;
        let mut jpeg = vec![0xa5; original.len()];
        assert_eq!(
            super::reconstruct_jpeg(source, &descriptor, &mut jpeg)?,
            original.len()
        );
        assert_eq!(jpeg.as_slice(), original);

        let mut expected = vec![0; descriptor.output_len()];
        JpegDecoder::baseline().decode(original, &descriptor, &mut expected)?;
        let mut samples = vec![0xa5; descriptor.output_len()];
        super::decode_reconstructed_baseline(source, &descriptor, &mut samples, original.len())?;
        assert_eq!(samples, expected);
        Ok(())
    }

    #[test]
    fn valid_progressive_reconstruction_refuses_without_writing()
    -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        // generate_jpegxl_recompression.py independently recovers all
        // original SOF2 JPEG bytes with libjxl before pinning this pair.
        let source = include_bytes!("../tests/fixtures/synthetic-progressive.jxl");
        let original = include_bytes!("../tests/fixtures/synthetic-progressive.jpg");
        let descriptor = monochrome_descriptor(24, 32)?;
        let mut jpeg = vec![0xa5; original.len()];
        let mut samples = vec![0xa5; descriptor.output_len()];
        let refusal = Err(ReconstructionRefusal::Decode(
            CodecError::UnsupportedPixelFormat,
        ));
        assert_eq!(
            super::reconstruct_jpeg(source, &descriptor, &mut jpeg),
            refusal
        );
        assert_eq!(
            super::decode_reconstructed_baseline(source, &descriptor, &mut samples, original.len()),
            Err(ReconstructionRefusal::Decode(
                CodecError::UnsupportedPixelFormat
            ))
        );
        assert!(jpeg.iter().all(|&byte| byte == 0xa5));
        assert!(samples.iter().all(|&sample| sample == 0xa5));
        Ok(())
    }

    #[test]
    fn recompression_collects_one_payload_without_metadata() -> Result<(), CodecError> {
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let prepared = super::prepare_recompression(source, source.len())?;
        assert_eq!(prepared.reconstruction.len(), 85);
        assert!(prepared.codestream.starts_with(&[0xff, 0x0a]));
        assert_eq!(prepared.codestream.len(), 525);
        assert!(matches!(prepared.codestream, std::borrow::Cow::Owned(_)));
        assert!(matches!(
            super::prepare_recompression(source, source.len() - 1),
            Err(CodecError::DecoderFailure)
        ));
        Ok(())
    }

    #[test]
    fn recompression_borrows_a_contiguous_codestream() -> Result<(), Box<dyn std::error::Error>> {
        let _fixture = lock_reconstruction_fixtures();
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = super::prepare_recompression(source, source.len())?;
        let mut contiguous = source.get(..32).ok_or("signature and file type")?.to_vec();
        for (kind, bytes) in [
            (*b"jbrd", original.reconstruction),
            (*b"jxlc", original.codestream.as_ref()),
        ] {
            contiguous.extend_from_slice(&u32::try_from(8 + bytes.len())?.to_be_bytes());
            contiguous.extend_from_slice(&kind);
            contiguous.extend_from_slice(bytes);
        }
        let prepared = super::prepare_recompression(&contiguous, contiguous.len())?;
        assert!(matches!(prepared.codestream, std::borrow::Cow::Borrowed(_)));
        let descriptor = baseline_descriptor()?;
        let budgets =
            ReconstructionBudgets::claim(&descriptor, baseline_descriptor_workspace(&descriptor)?)?;
        let frame = prepared.load_frame(&descriptor, 513, &budgets, &JxlThreadPool::none())?;
        assert_eq!(frame.toc().total_byte_size(), 513);
        Ok(())
    }

    #[test]
    fn reconstruction_data_limit_precedes_brotli_output() -> Result<(), Box<dyn std::error::Error>>
    {
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let prepared = super::prepare_recompression(source, source.len())?;
        // The original JPEG has a 16-byte APP0 segment plus its type byte,
        // and a fill byte immediately before the EOI marker.
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        assert_eq!(&original[..6], &[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10]);
        assert!(original.ends_with(&[0xff, 0xff, 0xd9]));
        let exact = 18;
        let mut parsed =
            jxl_jbr::JpegBitstreamData::try_parse_with_data_limit(prepared.reconstruction, exact)?
                .ok_or("incomplete reconstruction header")?;
        parsed.finalize()?;
        assert!(matches!(
            jxl_jbr::JpegBitstreamData::try_parse_with_data_limit(
                prepared.reconstruction,
                exact - 1
            ),
            Err(jxl_jbr::Error::LimitExceeded)
        ));
        Ok(())
    }

    #[test]
    fn bounded_brotli_reconstruction_requires_complete_input_and_exact_workspace()
    -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let _fixture = lock_reconstruction_fixtures();
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        let prepared = super::prepare_recompression(source, source.len())?;
        let payload = prepared.reconstruction;
        let data_cap = 18;
        let maximum = 1024 * 1024;
        let parse = |bytes, workspace| {
            jxl_jbr::JpegBitstreamData::parse_complete(bytes, data_cap, workspace)
        };
        parse(payload, maximum)?;

        // The carried workspace includes typed Brotli state and allocations,
        // which may differ in size by target. Check both sides of the exact
        // limit on this target using the complete reconstruction payload.
        let (mut short, mut enough) = (0, maximum);
        while enough - short > 1 {
            let middle = short + (enough - short) / 2;
            match parse(payload, middle) {
                Ok(_) => enough = middle,
                Err(jxl_jbr::Error::LimitExceeded) => short = middle,
                Err(error) => return Err(error.into()),
            }
        }
        assert!(matches!(
            parse(payload, enough - 1),
            Err(jxl_jbr::Error::LimitExceeded)
        ));
        assert!(matches!(
            jxl_jbr::JpegBitstreamData::parse_complete(payload, data_cap - 1, maximum),
            Err(jxl_jbr::Error::LimitExceeded)
        ));
        let (_, truncated) = payload.split_last().ok_or("empty reconstruction fixture")?;
        assert!(parse(truncated, maximum).is_err());
        let mut trailing = payload.to_vec();
        trailing.push(0);
        assert!(parse(&trailing, maximum).is_err());

        let mut data = parse(payload, enough)?;
        data.finalize()?;
        let pool = JxlThreadPool::none();
        let descriptor = baseline_descriptor()?;
        let budgets = ReconstructionBudgets::claim(&descriptor, BASELINE_FRAME_WORKSPACE)?;
        let frame = prepared.load_frame(
            &descriptor,
            super::RECOMPRESSION_INPUT_LIMIT,
            &budgets,
            &pool,
        )?;
        let mut restored = Vec::new();
        data.reconstruct(&frame, &[], &[], &[], &pool)?
            .write(&mut restored)?;
        assert_eq!(restored, original);
        Ok(())
    }

    #[test]
    fn valid_reconstruction_uses_tracked_grids_and_bounded_group_workspace()
    -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let _fixture = lock_reconstruction_fixtures();
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        let original = include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg");
        let prepared = super::prepare_recompression(source, source.len())?;
        let workspace = 24 * 1024 * 1024;
        // The two codestream boxes contribute 525 owned bytes. The tracked
        // frame copies the 513-byte group payload and keeps both owners live.
        let frame_payload = 513;
        let input_copy_limit = 525 + frame_payload;
        let data = jxl_jbr::JpegBitstreamData::parse_complete(
            prepared.reconstruction,
            18,
            workspace - BASELINE_FRAME_WORKSPACE,
        )?;

        let descriptor = baseline_descriptor()?;
        let frame_workspace = baseline_descriptor_workspace(&descriptor)?;
        let pool = JxlThreadPool::none();
        let budgets = ReconstructionBudgets::claim(&descriptor, frame_workspace)?;
        assert!(matches!(
            prepared.load_frame(&descriptor, input_copy_limit - 1, &budgets, &pool),
            Err(CodecError::DecoderFailure)
        ));
        let frame = prepared.load_frame(&descriptor, input_copy_limit, &budgets, &pool)?;
        assert_eq!(frame.toc().total_byte_size(), frame_payload);
        let reservation = jxl_jbr::JpegBitstreamData::group_workspace_reservation(&frame)?;
        assert!(reservation > 0 && reservation < workspace);
        budgets
            .workspace
            .expand_limit(BASELINE_FRAME_WORKSPACE - frame_workspace);

        struct CheckedJpeg {
            bytes: Vec<u8>,
            limit: usize,
            largest_write: usize,
        }

        impl std::io::Write for CheckedJpeg {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                let end = self
                    .bytes
                    .len()
                    .checked_add(bytes.len())
                    .ok_or_else(|| std::io::Error::other("JPEG length overflow"))?;
                if end > self.limit {
                    return Err(std::io::Error::other("JPEG exceeds the original length"));
                }
                self.bytes.extend_from_slice(bytes);
                self.largest_write = self.largest_write.max(bytes.len());
                Ok(bytes.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let mut restored = CheckedJpeg {
            bytes: Vec::new(),
            limit: original.len(),
            largest_write: 0,
        };
        restored.bytes.try_reserve_exact(original.len())?;
        data.reconstruct(&frame, &[], &[], &[], &pool)?
            .write(&mut restored)?;
        assert_eq!(restored.bytes, original);
        assert!((1..=4096).contains(&restored.largest_write));
        eprintln!("JPEG XL group reservation: {reservation} bytes");
        eprintln!(
            "JPEG XL largest write on the fixture: {} bytes",
            restored.largest_write
        );
        Ok(())
    }

    #[test]
    fn recompression_refuses_ambiguous_or_external_metadata() -> Result<(), CodecError> {
        let source = include_bytes!("../tests/fixtures/jpegxl_recompression.jxl");
        for kind in [*b"jbrd", *b"brob", *b"Exif", *b"xml ", *b"jumb"] {
            let mut changed = source.to_vec();
            changed.extend_from_slice(&8u32.to_be_bytes());
            changed.extend_from_slice(&kind);
            assert!(super::prepare_recompression(&changed, changed.len()).is_err());
        }
        let bare = include_bytes!("../tests/fixtures/jpegxl_lossless_rgb8.jxl");
        assert!(super::prepare_recompression(bare, bare.len()).is_err());
        Ok(())
    }

    #[test]
    fn unreadable_input_refuses_before_parse() {
        // Fails closed. The empty input and a non JPEG XL signature are
        // refused rather than passed to the dependency, which would reach the
        // same refusal after feeding the bytes one at a time.
        assert!(matches!(prepare(b""), Err(CodecError::InvalidCodestream)));
        assert!(matches!(
            prepare(b"not a jxl stream at all"),
            Err(CodecError::InvalidCodestream)
        ));
    }

    #[test]
    fn container_signature_needs_a_codestream() {
        // The signature box alone is a container with no codestream.
        let src = *b"\x00\x00\x00\x0cJXL \x0d\x0a\x87\x0a";
        assert!(matches!(prepare(&src), Err(CodecError::InvalidCodestream)));
    }
}
