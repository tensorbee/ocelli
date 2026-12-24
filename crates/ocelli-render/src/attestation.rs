//! On-demand pre-display attestation of a settled monochrome stack frame.

use ocelli_core::Stored;
use ocelli_pixel::PresentationTransform;
use ocelli_viewport::{commands::StackViewport, snapshot::SnapshotError};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::cpu::{CpuRaster, RasterError, RasterGrid, RasterQuality, pixel_count};
use crate::interpolation::Interpolation;

/// The stable F-015 digest contract for a shaped, identified RGBA8 render.
pub const RGBA8_HASH_ALGORITHM: &str = "sha256-rgba8-v1";

const CPU_STACK_PIPELINE: &[u8] =
    b"ocelli-cpu-mono-v1\nrgba8\nnearest\nsettled\nno-mask\nno-filter\n";

/// Hash an already validated, tightly packed RGBA8 frame under the F-015
/// view contract. The caller supplies the kind and identifier namespace.
#[must_use]
pub fn rgba8_view_sha256(kind: &str, id: &str, extent: [u32; 2], rgba: &[u8]) -> String {
    let [width, height] = extent;
    let mut hash = Sha256::new();
    hash.update(RGBA8_HASH_ALGORITHM.as_bytes());
    hash.update([0]);
    for field in [
        kind.as_bytes(),
        id.as_bytes(),
        &width.to_le_bytes(),
        &height.to_le_bytes(),
        b"RGBA8",
        rgba,
    ] {
        let length = u64::try_from(field.len()).unwrap_or(u64::MAX);
        hash.update(length.to_le_bytes());
        hash.update(field);
    }
    format!("{:x}", hash.finalize())
}

/// The decoded monochrome frame and its identity as resolved by the Rust caller.
#[derive(Clone, Copy)]
pub struct StackAttestationSource<'a> {
    /// Series Instance UID of the frame.
    pub series_uid: &'a str,
    /// SOP Instance UID of the frame.
    pub instance_uid: &'a str,
    /// Zero-based frame index within the instance.
    pub frame_index: u32,
    /// Row-major stored samples for this frame.
    pub stored: &'a [Stored],
}

/// Versioned description of the same render that produced the RGBA8 output.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderAttestation {
    /// Attestation record schema version.
    pub version: u8,
    /// Series Instance UID passed for the rendered source.
    pub series_uid: String,
    /// SOP Instance UID passed for the rendered source.
    pub instance_uid: String,
    /// Zero-based frame index passed for the rendered source.
    pub frame_index: u32,
    /// Exact UTF-8 viewport snapshot that supplied the camera and presentation.
    pub presentation_state: String,
    /// Version of the compiled renderer crate.
    pub engine_version: &'static str,
    /// SHA-256 of the selected CPU pipeline descriptor.
    pub pipeline_sha256: String,
    /// Versioned output digest algorithm.
    pub output_algorithm: &'static str,
    /// SHA-256 output identity under the declared digest algorithm.
    pub output_sha256: String,
    /// Width and height of the hashed buffer in device pixels.
    pub extent: [u32; 2],
    /// Device pixels per CSS pixel used for the raster.
    pub device_pixel_ratio: f64,
}

/// The completed pre-display frame and its record, owned by one result.
#[derive(Debug)]
pub struct AttestedStackFrame {
    rgba: Vec<u8>,
    attestation: RenderAttestation,
}

impl AttestedStackFrame {
    /// The exact tightly packed pre-display RGBA8 buffer.
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// Metadata for the buffer returned by [`Self::rgba`].
    #[must_use]
    pub const fn attestation(&self) -> &RenderAttestation {
        &self.attestation
    }
}

/// A refusal before an attested frame could be returned.
#[derive(Debug, thiserror::Error)]
pub enum AttestationError {
    /// A required source UID was empty.
    #[error("attested frame requires both series and instance identity")]
    SourceIdentity,
    /// The viewport uses the converted-video pipeline.
    #[error("stack attestation requires a monochrome stack viewport")]
    UnsupportedSource,
    /// The snapshot's presentation declaration would rebuild a different chain.
    #[error("presentation declaration disagrees with the resolved LUT chain")]
    InconsistentPresentation,
    /// Viewport presentation snapshot encoding failed.
    #[error("presentation snapshot refused: {0:?}")]
    Snapshot(SnapshotError),
    /// The record could not be assembled using the encoded state.
    #[error("attestation record encoding refused")]
    Record,
    /// The existing CPU raster rejected the request.
    #[error(transparent)]
    Raster(#[from] RasterError),
    /// The buffer could not be allocated for this output.
    #[error("attested frame output allocation refused")]
    Allocation,
    /// The raster returned without completing the requested output.
    #[error("the attested raster did not write a complete frame")]
    Unwritten,
}

/// Draw and attest one monochrome stack frame on a fresh CPU raster.
///
/// The caller supplies the stored samples and their source identity together.
/// The settled raster and presentation snapshot both read the same viewport.
///
/// # Errors
/// Returns [`AttestationError`] if the input, snapshot or completed draw is
/// unavailable. In that case the call returns no pixels or partial record.
pub fn render_attested_stack(
    viewport: &StackViewport,
    source: StackAttestationSource<'_>,
    device_pixel_ratio: f64,
) -> Result<AttestedStackFrame, AttestationError> {
    if source.series_uid.is_empty() || source.instance_uid.is_empty() {
        return Err(AttestationError::SourceIdentity);
    }
    if viewport.is_video() {
        return Err(AttestationError::UnsupportedSource);
    }
    let presentation = viewport.presentation();
    let chain = presentation.chain();
    let (ymin, ymax) = chain.voi().output_range();
    // Restore derives this stage from the declaration, while drawing uses
    // the resolved chain. Require both to describe the same polarity.
    let snapshot_shape = PresentationTransform::new(
        presentation.evidence(),
        presentation.photometric(),
        ymin,
        ymax,
    )
    .map_err(|_| AttestationError::InconsistentPresentation)?;
    if snapshot_shape.inverts() != chain.inverts() {
        return Err(AttestationError::InconsistentPresentation);
    }
    let source_extent = [viewport.columns(), viewport.rows()];
    CpuRaster::accept_mono_source(source.stored, source_extent)?;
    let snapshot = viewport.snapshot().map_err(AttestationError::Snapshot)?;
    let presentation_state = String::from_utf8(snapshot).map_err(|_| AttestationError::Record)?;
    let id = serde_json::to_string(&(source.series_uid, source.instance_uid, source.frame_index))
        .map_err(|_| AttestationError::Record)?;

    let mut raster = CpuRaster::open(
        viewport.css_width(),
        viewport.css_height(),
        device_pixel_ratio,
    )?;
    raster.set_filter(0)?;
    raster.set_interpolation(Interpolation::Nearest.mode())?;
    raster.set_mask(None);

    let extent = raster.device();
    let byte_len = pixel_count(extent)?
        .checked_mul(4)
        .ok_or(RasterError::Extent)?;
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(byte_len)
        .map_err(|_| AttestationError::Allocation)?;
    rgba.resize(byte_len, 0);

    let completed = raster.raster_into(
        viewport.view(),
        presentation,
        source.stored,
        RasterGrid {
            source: source_extent,
            target: extent,
        },
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut rgba,
    )?;
    if !completed.wrote || completed.refining || completed.extent != extent {
        return Err(AttestationError::Unwritten);
    }

    let attestation = RenderAttestation {
        version: 1,
        series_uid: source.series_uid.to_owned(),
        instance_uid: source.instance_uid.to_owned(),
        frame_index: source.frame_index,
        presentation_state,
        engine_version: env!("CARGO_PKG_VERSION"),
        pipeline_sha256: format!("{:x}", Sha256::digest(CPU_STACK_PIPELINE)),
        output_algorithm: RGBA8_HASH_ALGORITHM,
        output_sha256: rgba8_view_sha256("stack", &id, extent, &rgba),
        extent,
        device_pixel_ratio,
    };
    Ok(AttestedStackFrame { rgba, attestation })
}
