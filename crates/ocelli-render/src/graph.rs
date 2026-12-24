//! HLD section 22's render graph and frame scheduler, F-038.
//!
//! The graph registers viewports, tracks dirt per viewport, compiles every
//! pipeline it will use at creation, encodes each dirty viewport once per
//! frame into one command encoder, and submits that encoder exactly once.
//!
//! **F-039 acquires a surface per viewport that has one.** `tick` still
//! submits once. A viewport with a surface draws into
//! `Surface::get_current_texture`, and `present` runs after that submit, not
//! per viewport. A viewport with no surface keeps the caller-supplied view
//! from F-038. F-040 uploads stored samples with `write_texture` into an
//! `R32Float` texture created at registration. F-042 keeps that format when
//! the adapter can sample it, and on tier B may store `Rg32Float` or
//! `Rgba32Float` so `textureLoad` still returns the stored `f32`. F-044
//! uploads a colour LUT into a separate `Rgba8Unorm` texture of height 1.
//! F-043 uploads each ready brick as its own 3D texture at the brick's true
//! extent. `set_voi` does not upload that texture either. `brick_uploads`
//! counts the brick upload. F-057 calls that upload for each ready brick
//! whose bytes changed. An incomplete brick has no texture. F-060 replaces
//! the ray's constant opacity with a 256-entry uniform. `set_opacity` writes
//! that uniform and does not upload a brick. F-061 multiplies the ray colour
//! by a fragment shade. The default weights are unlit, so the F-060 colour
//! stays until `set_shade`. That call writes a 16-byte uniform and does not
//! upload a brick. F-062 clips that ray to at most six patient planes. The
//! default list is empty, so the unlit integral stays until
//! `set_clip_planes`. That call writes a 256-byte uniform and does not
//! upload a brick. F-063 uploads a composite labelmap from `ocelli-seg`
//! presenter bytes. The copy shader does not run the image VOI and does not
//! recompute the outline. F-067 compiles labelmap edge projection for the
//! segmentation overlay on that same copy shader and uploads outline
//! without fill. Slab, volume and stack leave that blend uncompiled. F-045 writes
//! the sixteen camera floats at group 0 binding 2. `set_view` does not
//! write the VOI uniform. The oracle still has no Ocelli frame to judge.
//! Decision D7 stays open.

use std::collections::BTreeMap;

use ocelli_cache::{
    AtlasFormat, Brick, BrickKey, BrickSample, Residency, ResidencyConfig, VolumeId,
};
use ocelli_core::Stored;
use ocelli_pixel::LutChain;
use ocelli_volume::{OrthoImage, PlaneSample, SlabImage, Volume};
use wgpu::util::DeviceExt;

use crate::brick_upload::{
    AtlasBank, BrickUploadError, atlas_format, brick_bytes_match, brick_format, brick_plan,
    create_indirection, indirection_extent, indirection_offset, indirection_texels,
    write_indirection,
};
use crate::caps::Tier;
use crate::clip::{CLIP_UNIFORM_BYTES, ClipList, PatientFrame};
use crate::colour::{ColourLut, ColourParams, RAY_COLOUR_BYTES, VolumeRayColour};
use crate::fusion::{
    self, FusionError, FusionGpu, FusionPresentation, FusionRequest, FusionSurfacePass,
    FusionViewportError, FusionViewportStamp, FusionViewportTarget,
};
use crate::gpu::{GpuContext, Recovered, SurfaceError, first_render_attachment};
use crate::interpolation::Interpolation;
pub use crate::labelmap::LabelmapDrawError;
use crate::opacity::{OpacityPreset, OpacityTable};
use crate::ortho::{self, Background, OrthoError, PlaneStamp};
use crate::probe::ResolvedAdapter;
use crate::progressive::{self, ProgressError, ProgressReport};
use crate::ray_camera::{RayCameraUniform, RayGeometry, VolumeRayCamera};
use crate::shade::{ShadeWeights, spacing_mm_ok};
use crate::slab::{self, SlabError};
use crate::voi::{
    MODALITY_FOLD, ModalityRoute, RouteError, StoredRoute, VOI_WGSL, VoiParams, VoiParamsError,
    check_container, fill_modality_table,
};
use crate::volume_surface::VolumeSurface;
use crate::{
    SolidSurfaceCamera, SolidSurfaceDepth, SolidSurfaceError, SolidSurfaceMesh,
    SolidSurfacePipeline, SolidSurfaceRow,
};

/// HLD section 22 listed stack, volume raycast and segmentation overlay.
/// F-054 adds the thick slab.
pub enum Pass {
    /// A stack viewport, windowed through section 18.4's uniform.
    Stack(StackPass),
    /// A volume raycast viewport.
    VolumeRaycast(VolumePass),
    /// A thick slab. The blend selects one of the four compiled pipelines.
    Slab(SlabPass),
    /// A segmentation overlay, scheduled after its stack pass.
    SegOverlay(SegPass),
    /// An opaque patient-space surface on its own 3D image target.
    SolidSurface,
}

impl Pass {
    /// Which pass kind this is. Section 22 named three. The slab is the fourth.
    pub fn kind(&self) -> PassKind {
        match self {
            Self::Stack(_) => PassKind::Stack,
            Self::VolumeRaycast(_) => PassKind::VolumeRaycast,
            Self::Slab(_) => PassKind::Slab,
            Self::SegOverlay(_) => PassKind::SegOverlay,
            Self::SolidSurface => PassKind::SolidSurface,
        }
    }

    /// The blend mode this pass schedules under.
    pub fn blend(&self) -> BlendMode {
        match self {
            Self::Stack(pass) => pass.blend,
            Self::VolumeRaycast(pass) => pass.blend,
            Self::Slab(pass) => pass.blend,
            Self::SegOverlay(pass) => pass.blend,
            Self::SolidSurface => BlendMode::Composite,
        }
    }
}

/// The stack pass payload. Scheduling data only, no pixel data and no LUT
/// decision: `voi` is the resolved uniform F-041 defined.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StackPass {
    /// Section 18.4's uniform for this viewport.
    pub voi: VoiParams,
    /// The blend mode the pipeline is keyed by.
    pub blend: BlendMode,
}

/// Which volume axis a ray walks. The pixel axes are the other two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RayAxis {
    /// Walk x. The image is y then z.
    Column,
    /// Walk y. The image is x then z.
    Row,
    /// Walk z. The image is x then y.
    Slice,
}

impl RayAxis {
    /// Uniform code. 0 is x, 1 is y, 2 is z. The shader matches these numbers.
    pub const fn code(self) -> u32 {
        match self {
            Self::Column => 0,
            Self::Row => 1,
            Self::Slice => 2,
        }
    }

    fn length(self, dims: [u32; 3]) -> u32 {
        match self {
            Self::Column => dims[0],
            Self::Row => dims[1],
            Self::Slice => dims[2],
        }
    }
}

/// The volume raycast payload.
///
/// `voi` is the same section 18.4 uniform the stack pass carries. `axis` and
/// `from_far` choose the ray. The shader body exists only for composite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumePass {
    /// The blend mode the pipeline is keyed by.
    pub blend: BlendMode,
    /// Section 18.4's uniform for this viewport.
    pub voi: VoiParams,
    /// The volume axis the ray walks.
    pub axis: RayAxis,
    /// When set, the far voxel is the first sample.
    pub from_far: bool,
}

/// The thick-slab payload.
///
/// `blend` selects the compiled slab pipeline. `voi` is the same section
/// 18.4 uniform the stack pass carries. The shader reduces stored samples
/// and calls that uniform once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlabPass {
    /// The blend mode the pipeline is keyed by.
    pub blend: BlendMode,
    /// Section 18.4's uniform for this viewport.
    pub voi: VoiParams,
}

/// The identity of the slab one draw requested and one `show_slab` staged,
/// what [`RenderGraph::held_slab`] reads back after the tick, in the
/// pattern F-203's ruling D2 gave `show_ortho` and `held_plane`. The
/// fields are private, so no caller can build an answer the graph never
/// stored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlabTag {
    /// The plane request the slab slices, the caller identity `show_slab`
    /// stored with the staged textures.
    plane: PlaneStamp,
    /// The span the staged samples cover in millimetres, the first and
    /// last sampled index steps' distance, the inclusive half window's
    /// inverse.
    thickness_mm: f32,
    /// The blend the staged slab draws with.
    blend: BlendMode,
    /// The staged value texture's width.
    width: u32,
    /// The staged value texture's height.
    height: u32,
    /// The staged value texture's sample count.
    sample_count: u32,
}

impl SlabTag {
    /// The plane request the slab slices.
    #[must_use]
    pub fn plane(self) -> PlaneStamp {
        self.plane
    }

    /// The span the staged samples cover, in millimetres.
    #[must_use]
    pub fn thickness_mm(self) -> f32 {
        self.thickness_mm
    }

    /// The blend the staged slab draws with.
    #[must_use]
    pub fn blend(self) -> BlendMode {
        self.blend
    }

    /// The staged value texture's width.
    #[must_use]
    pub fn width(self) -> u32 {
        self.width
    }

    /// The staged value texture's height.
    #[must_use]
    pub fn height(self) -> u32 {
        self.height
    }

    /// The staged value texture's sample count.
    #[must_use]
    pub fn sample_count(self) -> u32 {
        self.sample_count
    }
}

/// The segmentation overlay payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegPass {
    /// The blend mode the pipeline is keyed by.
    pub blend: BlendMode,
}

/// The five blend modes the parity surface counts.
///
/// The slab pass compiles composite, MIP, MinIP and average. The volume ray
/// and the stack pass compile composite only. Labelmap edge projection
/// compiles for the segmentation overlay only, on the same copy shader as
/// composite. Slab, volume and stack have no edge body. A lookup for an
/// uncompiled key reports unavailable rather than substituting composite,
/// which is deviation D-07's honesty rule applied to a blend mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendMode {
    /// The ordinary composite.
    Composite,
    /// Maximum intensity projection. Compiled for the slab pass only.
    /// The volume ray has no MIP body.
    Mip,
    /// Minimum intensity projection. Compiled for the slab pass only.
    MinIp,
    /// Average intensity projection. Compiled for the slab pass only.
    Average,
    /// Labelmap edge projection.
    ///
    /// The overlay compiles this key on the existing labelmap copy shader.
    /// Slab, volume and stack do not.
    LabelmapEdgeProjection,
}

/// Section 22's pass kinds, as a cache-key field.
///
/// `Slab` is the thick-slab key. It is not a volume ray and it is not a
/// stack. The HLD listed three kinds and did not say those were the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PassKind {
    /// The stack pass.
    Stack,
    /// The volume raycast pass.
    VolumeRaycast,
    /// The thick-slab pass.
    Slab,
    /// The segmentation overlay pass.
    SegOverlay,
    /// The opaque indexed 3D surface pass.
    SolidSurface,
}

/// A viewport identity. An index would transpose silently at a call site and
/// dirty the wrong viewport, which is a wrong frame with no error, and this
/// newtype removes that case in the same way `probe`'s `Edge` and `Passes` do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewportId(pub u32);

/// Section 22's pipeline cache key, transcribed into a type: pass kind, blend
/// mode and tier. The tier field is the variant axis. F-042 does not add a
/// field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PipelineKey {
    /// The pass kind.
    pub pass: PassKind,
    /// The blend mode.
    pub blend: BlendMode,
    /// The resolved tier the pipeline was compiled for.
    pub tier: Tier,
}

/// Which shader shape a key is being asked for.
///
/// The fragment shape is the stack composite body. Compute and storage are
/// tier A shapes. On tier B they are not compiled, and a lookup does not
/// return the fragment pipeline in their place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PipelineFamily {
    /// Vertex and fragment. Legal on tier A and tier B.
    Fragment,
    /// A compute entry point. Not compiled on tier B.
    Compute,
    /// A storage-buffer pipeline. Not compiled on tier B.
    Storage,
}

/// One viewport's dirt, five flags named from section 22 word for word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dirty {
    /// The camera moved.
    pub camera: bool,
    /// The window or level changed.
    pub voi: bool,
    /// The slice changed.
    pub slice: bool,
    /// The segmentation changed.
    pub segmentation: bool,
    /// The data changed.
    pub data: bool,
}

impl Dirty {
    /// Fully dirty, which is how a viewport starts at registration.
    pub fn full() -> Self {
        Self {
            camera: true,
            voi: true,
            slice: true,
            segmentation: true,
            data: true,
        }
    }

    /// Whether any source has marked this viewport.
    pub fn any(self) -> bool {
        self.camera || self.voi || self.slice || self.segmentation || self.data
    }

    /// Clear every flag. Called only after a successful encode.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// What one tick did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    /// One encoder was submitted, covering this many viewports and passes.
    Submitted {
        /// Dirty viewports encoded into the submission.
        viewports: u32,
        /// Passes encoded into the submission.
        passes: u32,
    },
    /// Nothing was submitted. Either nothing was dirty, or every dirty
    /// surface viewport failed to yield a texture and its dirt stays.
    Noop,
    /// The device is lost. No dirt was consumed.
    DeviceLost,
    /// A viewport could not be encoded: its pass has no compiled pipeline,
    /// a binding it needs is missing, or it is a stored row whose texture
    /// has no upload yet. Its dirt is retained.
    Unavailable {
        /// The first viewport that could not be encoded.
        viewport: ViewportId,
    },
}

/// Why the graph refused a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GraphError {
    /// Registration beyond the capacity fixed at creation.
    #[error("viewport registration beyond the capacity fixed at graph creation")]
    CapacityExhausted,
    /// A viewport id this graph never issued.
    #[error("viewport id was never registered with this graph")]
    UnknownViewport,
    /// `set_representation` was called on a stack, a slab or a volume.
    #[error("this viewport is not a segmentation overlay")]
    NotOverlay,
    /// A shown orthographic plane, matching overlay extent or byte-blend target is missing.
    #[error("the overlay does not match a held orthographic plane and supported blend target")]
    OrthoOverlayUnavailable,
    /// A VOI chain with no section 18.4 uniform.
    #[error("{0}")]
    Voi(#[from] VoiParamsError),
    /// Graph creation on tier C, which holds no device and reports unavailable.
    #[error("the render graph is unavailable on tier C, which holds no device")]
    TierCUnavailable,
    /// The requested stack sample mode is not offered on this tier.
    #[error("this interpolation mode is not available on this tier")]
    InterpolationUnavailable,
    /// The stored texture is an orthographic plane. Linear would sample it again.
    #[error("orthographic presentation refuses a second interpolant")]
    SecondInterpolant,
    /// A VOI dirty mark offered through `mark_dirty`.
    #[error(
        "VOI dirt is set only by set_voi, so a window change cannot schedule a frame without writing its uniform bytes"
    )]
    VoiViaMarkDirty,
    /// A uniform write offered for a pass with no uniform.
    #[error("this pass has no section 18.4 uniform to write")]
    PassHasNoUniform,
    /// A viewport registered but not yet rebound after a device rebuild.
    #[error("this viewport is registered but has no GPU objects on this device, rebind it first")]
    ViewportNotRebound,
    /// `rebind` was called on a viewport that owns a stored-sample texture.
    #[error("this viewport owns a stored-sample texture, rebind it with rebind_stored")]
    StoredNeedsRebind,
    /// `Rgba8Unorm` cannot be sampled and copied, the table has no texels,
    /// or the table is wider than the device `max_texture_dimension_2d`.
    #[error("the colour LUT texture cannot be sampled and copied")]
    ColourUnavailable,
    /// A device pixel ratio that is not finite and strictly positive, or that
    /// narrows to a non-positive `f32`.
    #[error(
        "the device pixel ratio must be finite, strictly positive and narrow to a positive f32"
    )]
    DevicePixelRatio,
    /// The ready brick count does not fit the sampled-texture limit.
    ///
    /// One sampled binding is the residency texture. Room for bricks is
    /// that limit minus one. A limit of zero, a ready count of zero, or a
    /// ready count above that room is refused. A count above the compiled
    /// brick slots is the same error and creates no texture. The ray does
    /// not draw a subset of the bricks the caller passed.
    #[error("the ready brick count does not fit the sampled-texture limit")]
    SampledTextureLimit,
    /// F-122. The byte budget cannot admit the mandatory visible set.
    ///
    /// The previous binding, every accepted row and the held image stay. The
    /// caller retries after queue-safe retirement or at a coarser level. It
    /// never draws a subset of the mandatory set.
    #[error("the GPU residency budget cannot admit the mandatory visible set")]
    ResourcePressure,
    /// F-122. The level's indirection grid is larger than the device 3D limit.
    ///
    /// One texel per brick maps logical coordinates to atlas cells. A grid
    /// past `max_texture_dimension_3d` is refused by name before allocation.
    #[error("the level indirection grid is larger than the device 3D texture limit")]
    IndirectionLimit,
    /// The ray has no brick, the flags do not match the axis, or its format
    /// or geometry cannot be drawn.
    #[error("the volume ray has no matching integer bricks and geometry")]
    RayUnavailable,
    /// The camera does not fit the bound volume and current device extent.
    #[error("the volume ray camera does not fit the bound volume and target")]
    RayCameraUnavailable,
    /// More than six clip planes.
    #[error("a volume ray accepts at most six clip planes")]
    ClipCount,
    /// A clip component is NaN or infinite, or it does not narrow to a finite f32.
    #[error("a clip plane component is not finite")]
    ClipNotFinite,
    /// The normal length is zero in f64, or its f32 image has length zero.
    #[error("a clip plane normal has length zero")]
    ClipZeroNormal,
    /// A `Tabled` route declaration this pass or container cannot serve.
    ///
    /// A range outside the accepted 16-bit union, a `Tabled` declaration on
    /// a slab pass, whose samples the graph stages itself pre-applied, and
    /// a `Tabled` declaration on a segmentation overlay, which composes no
    /// VOI text, all land here. `PreApplied` is legal on every pass.
    #[error("the declared container route is refused for this pass")]
    RouteInvalid,
    /// `move_surface` was offered a `from` that holds no attached surface.
    ///
    /// A unit variant rather than a wrapper of [`SurfaceError`], because
    /// this error derives `Copy` and `SurfaceError` does not, its
    /// `Create` variant holding a `String`. It is the graph's own name for
    /// the condition `reconfigure_surface` refuses with
    /// [`SurfaceError::NotAttached`].
    #[error("this viewport has no attached surface to move")]
    SurfaceNotAttached,
    /// `move_surface` was offered a `to` that already holds a surface, so
    /// a second surface would bind to one canvas.
    #[error("this viewport already holds an attached surface")]
    SurfaceAlreadyBound,
    /// The viewport does not own a compatible opaque surface target.
    #[error("the solid surface does not match this viewport's target")]
    SolidSurfaceUnavailable,
    /// The staged mesh or its camera was refused.
    #[error("{0}")]
    SolidSurface(#[from] SolidSurfaceError),
}

/// Preferred stored-sample format. The constant stays `R32Float`.
///
/// `selected_stored_format` accepts this format on every tier when it has
/// `TEXTURE_BINDING` and `COPY_DST`. Tier A reports
/// [`UploadError::FormatUnavailable`] when it does not. Tier B may then use
/// `Rg32Float` and, only if that also lacks those usages, `Rgba32Float`.
/// `Rgba8Unorm` is not a candidate. A folded modality table follows the
/// selection where an adapter is available, and falls back to this
/// constant in `register` and `rebind`, which receive no adapter.
pub const STORED_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// Colour table format. Height 1. Not a stored-sample candidate.
const COLOUR_LUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Column-major identity. Registration writes this, so a viewport that never
/// calls `set_view` samples the fragment coordinate unchanged.
const IDENTITY_CAMERA: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// CSS camera plus the device-to-CSS scale the fragment shader divides by.
///
/// `scale.x` is the device pixel ratio. `scale.y` is the interpolation mode,
/// `0` nearest and `1` linear. The remaining lanes are padding so the
/// uniform stays a multiple of 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DeviceCamera {
    css: [f32; 16],
    scale: [f32; 4],
}

fn device_camera(css: [f32; 16], dpr: f64, mode: Interpolation) -> DeviceCamera {
    DeviceCamera {
        css,
        scale: [
            ocelli_viewport::view::f32_from_f64(dpr),
            mode.lane(),
            0.0,
            0.0,
        ],
    }
}

/// The 20 floats uploaded for one camera. Index 16 is the device pixel ratio.
#[must_use]
pub fn device_camera_words(css: [f32; 16], dpr: f64) -> [f32; 20] {
    let uploaded = device_camera(css, dpr, Interpolation::Nearest);
    let mut words = [0.0_f32; 20];
    words[..16].copy_from_slice(&uploaded.css);
    words[16..].copy_from_slice(&uploaded.scale);
    words
}

/// Extent of the `R32Float` texture created for one viewport's stored samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Upload {
    width: u32,
    height: u32,
}

impl Upload {
    /// Decide an `R32Float` upload from adapter format features.
    ///
    /// `features` is what `get_texture_format_features` returned for
    /// [`STORED_FORMAT`]. `TEXTURE_BINDING` or `COPY_DST` absent is
    /// [`UploadError::FormatUnavailable`]. No other format is selected.
    /// `max_texture_dimension_2d` is the device limit. An axis longer than
    /// that limit is [`UploadError::ExtentUnavailable`]. An axis equal to it
    /// is accepted.
    pub fn stored(
        features: wgpu::TextureFormatFeatures,
        width: u32,
        height: u32,
        max_texture_dimension_2d: u32,
    ) -> Result<Self, UploadError> {
        let upload = Self::from_extent(width, height, max_texture_dimension_2d)?;
        if !binding_available(features) {
            return Err(UploadError::FormatUnavailable);
        }
        Ok(upload)
    }

    /// Choose a stored-sample format that `textureLoad` returns as `f32`.
    ///
    /// `features` is `[R32Float, Rg32Float, Rgba32Float]`, in that order.
    /// `R32Float` wins on every tier when it can be sampled and written.
    /// Tier B may use the next float format when `R32Float` cannot. Tier A
    /// does not substitute. `Rgba8Unorm` is not a candidate, because
    /// normalising the samples would be a different number.
    pub fn preserving_format(
        tier: Tier,
        features: [wgpu::TextureFormatFeatures; 3],
    ) -> Result<wgpu::TextureFormat, UploadError> {
        let formats = [
            wgpu::TextureFormat::R32Float,
            wgpu::TextureFormat::Rg32Float,
            wgpu::TextureFormat::Rgba32Float,
        ];
        for (index, format) in formats.into_iter().enumerate() {
            let Some(feature) = features.get(index) else {
                continue;
            };
            if !binding_available(*feature) {
                continue;
            }
            if format == wgpu::TextureFormat::R32Float || tier == Tier::B {
                return Ok(format);
            }
        }
        Err(UploadError::FormatUnavailable)
    }

    fn from_extent(
        width: u32,
        height: u32,
        max_texture_dimension_2d: u32,
    ) -> Result<Self, UploadError> {
        if width == 0 || height == 0 {
            return Err(UploadError::EmptyExtent);
        }
        if width > max_texture_dimension_2d || height > max_texture_dimension_2d {
            return Err(UploadError::ExtentUnavailable);
        }
        if width.checked_mul(4).is_none() {
            return Err(UploadError::ExtentOverflow);
        }
        let width_us = usize::try_from(width).map_err(|_| UploadError::ExtentOverflow)?;
        let height_us = usize::try_from(height).map_err(|_| UploadError::ExtentOverflow)?;
        if width_us.checked_mul(height_us).is_none() {
            return Err(UploadError::ExtentOverflow);
        }
        Ok(Self { width, height })
    }

    /// Width in texels.
    pub const fn width(self) -> u32 {
        self.width
    }

    /// Height in texels.
    pub const fn height(self) -> u32 {
        self.height
    }

    /// Whether `samples` is exactly one stored value per texel.
    ///
    /// A refusal means nothing is uploaded. The check does not write.
    pub fn accepts(self, samples: &[f32]) -> Result<(), UploadError> {
        let width = usize::try_from(self.width).map_err(|_| UploadError::ExtentOverflow)?;
        let height = usize::try_from(self.height).map_err(|_| UploadError::ExtentOverflow)?;
        let expected = width
            .checked_mul(height)
            .ok_or(UploadError::ExtentOverflow)?;
        if samples.len() == expected {
            Ok(())
        } else {
            Err(UploadError::WrongLength)
        }
    }
}

fn binding_available(features: wgpu::TextureFormatFeatures) -> bool {
    let needed = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    features.allowed_usages.contains(needed)
}

/// Channels a preserving format stores, with the sample in `.r`.
///
/// `R16Float` is not here. It is not the stored `f32` after `textureLoad`.
pub(crate) fn stored_float_channels(format: wgpu::TextureFormat) -> Option<u32> {
    match format {
        wgpu::TextureFormat::R32Float => Some(1),
        wgpu::TextureFormat::Rg32Float => Some(2),
        wgpu::TextureFormat::Rgba32Float => Some(4),
        _ => None,
    }
}

/// One container value as the exact `f32` the shader indexes with.
///
/// The accepted union keeps every value inside `u16` or `i16`, so the
/// conversion is exact. `std` has no `From<i32>` for `f32` and a direct
/// `as` is a denied truncation cast.
pub(crate) fn container_value(value: i64) -> Result<f32, UploadError> {
    let value = i32::try_from(value).map_err(|_| UploadError::SampleOutsideTable)?;
    Ok(if value >= 0 {
        f32::from(u16::try_from(value).map_err(|_| UploadError::SampleOutsideTable)?)
    } else {
        f32::from(i16::try_from(value).map_err(|_| UploadError::SampleOutsideTable)?)
    })
}

/// Stage 1 on the CPU, through `ocelli_pixel::modality`, for one upload.
///
/// One `Vec` of `samples.len()`, 4 bytes per sample, freed at the end of the
/// call. The same class as the padded wide-format path, and not a frame
/// allocation.
fn pre_apply(samples: &[f32], slope: f32, intercept: f32) -> Vec<f32> {
    samples
        .iter()
        .map(|sample| ocelli_pixel::modality(Stored(*sample), slope, intercept).0)
        .collect()
}

fn stored_bytes_per_row(width: u32, format: wgpu::TextureFormat) -> Result<u32, UploadError> {
    let channels = stored_float_channels(format).ok_or(UploadError::FormatUnavailable)?;
    let bytes_per_texel = channels.checked_mul(4).ok_or(UploadError::ExtentOverflow)?;
    width
        .checked_mul(bytes_per_texel)
        .ok_or(UploadError::ExtentOverflow)
}

/// The first preserving format this adapter can sample, in F-040's order.
fn selected_stored_format(
    adapter: &wgpu::Adapter,
    tier: Tier,
) -> Result<wgpu::TextureFormat, UploadError> {
    let features = [
        adapter.get_texture_format_features(wgpu::TextureFormat::R32Float),
        adapter.get_texture_format_features(wgpu::TextureFormat::Rg32Float),
        adapter.get_texture_format_features(wgpu::TextureFormat::Rgba32Float),
    ];
    Upload::preserving_format(tier, features)
}

/// Why a stored-sample upload did not write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UploadError {
    /// No sampled float format keeps the stored value as `f32`.
    #[error(
        "no float format can be sampled and copied while textureLoad still returns the stored value"
    )]
    FormatUnavailable,
    /// `samples.len()` is not `width * height`. Nothing was written.
    #[error("stored sample length is not width times height, so nothing was uploaded")]
    WrongLength,
    /// A viewport id this graph never issued.
    #[error("viewport id was never registered with this graph")]
    UnknownViewport,
    /// The viewport was registered with a caller-supplied source view.
    #[error("this viewport has no stored-sample texture")]
    NotStored,
    /// GPU objects were dropped and have not been recreated.
    #[error("this viewport is registered but has no GPU objects on this device, rebind it first")]
    NotRebound,
    /// Width or height is zero, so there is no texture to create.
    #[error("a stored texture extent is empty")]
    EmptyExtent,
    /// An axis is longer than the device `max_texture_dimension_2d`.
    ///
    /// The texture is not created.
    #[error("a stored texture axis is longer than the device texture limit")]
    ExtentUnavailable,
    /// Width times height does not fit in the copy dimensions.
    #[error("a stored texture extent does not fit the copy")]
    ExtentOverflow,
    /// Registration beyond the capacity fixed at creation.
    #[error("viewport registration beyond the capacity fixed at graph creation")]
    CapacityExhausted,
    /// A `Tabled` route declaration this pass or container cannot serve.
    /// The same rejection [`GraphError::RouteInvalid`] names, mapped into
    /// this error type because `register_stored` returns it.
    #[error("the declared container route is refused for this pass")]
    RouteInvalid,
    /// An all-integral upload with a sample outside the declared container
    /// range. Nothing was written.
    #[error("an integral sample lies outside the declared container range")]
    SampleOutsideTable,
}

/// The camera snippet both fragment modules include.
///
/// `DeviceCamera` is HLD section 17.4's column-major canvas-to-image matrix
/// plus the scale lane, `x` the device pixel ratio and `y` the interpolation
/// mode. `device_to_image` divides the device fragment by the ratio once and
/// multiplies the css position by the matrix. `tier_b_fragment_module()`
/// and `slab_module()` both include this text, so the fit arithmetic exists
/// once rather than once per pass. Group 0 binding 4 is the camera uniform.
/// The graph's uniform layout binds 0 to 4, and the slab's binds 0, 1, 2 and 4.
pub(crate) const CAMERA_WGSL: &str = r"
struct DeviceCamera {
    css: mat4x4<f32>,
    scale: vec4<f32>,
}
@group(0) @binding(4) var<uniform> camera : DeviceCamera;

fn device_to_image(at : vec4<f32>) -> vec4<f32> {
    let scale = camera.scale.x;
    let css_x = select(at.x, at.x / scale, scale > 0.0);
    let css_y = select(at.y, at.y / scale, scale > 0.0);
    return camera.css * vec4<f32>(css_x, css_y, 0.0, 1.0);
}
";

const ORTHO_OVERLAY_WGSL: &str = r"
@group(1) @binding(0) var overlay : texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index : u32) -> @builtin(position) vec4<f32> {
    let u = f32((index << 1u) & 2u);
    let v = f32(index & 2u);
    return vec4<f32>(u * 2.0 - 1.0, v * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) at : vec4<f32>) -> @location(0) vec4<f32> {
    let mapped = device_to_image(at);
    let dims = textureDimensions(overlay);
    if (mapped.x < 0.0 || mapped.y < 0.0 || mapped.x >= f32(dims.x) || mapped.y >= f32(dims.y)) {
        discard;
    }
    return textureLoad(overlay, vec2<i32>(mapped.xy), 0);
}
";

/// The fragment entry appended to `VOI_WGSL` at module build.
///
/// Group 0 binding 0 is section 18.4's and stays reserved by `voi.wgsl`.
/// Group 0 bindings 1 and 2 are the route uniform and the folded modality
/// table, also reserved by `voi.wgsl`. Group 0 binding 3 is the colour-table
/// address. Group 0 binding 4 is the column-major camera matrix, declared by
/// the `CAMERA_WGSL` snippet `tier_b_fragment_module()` concatenates ahead of
/// this text. Group 1
/// binding 0 is the caller's stored-value texture. Group 1 binding 1 is the
/// `Rgba8Unorm` colour table. Group 1 binding 2 is the `R8Unorm` presence
/// mask, one byte per texel, `255` present and `0` absent, which F-203's
/// background rule applies after the LUT. All three textures are read with
/// `textureLoad`. No sampler state decides anything and no compute or storage
/// buffer appears.
///
/// `colour.mode` 2 indexes the table by the stored sample and does not call
/// `lut_chain`. `colour.mode` 1 calls `lut_chain` and indexes by that display
/// value. Grey LINEAR and LINEAR_EXACT with output range 0 to 255 and
/// `colour.pad` 1 read the same 1024 ramp as `reference_ramp_index`. SIGMOID
/// stays on `table_index`. Mode 0 is the greyscale normalisation, and it
/// still emits the unclamped display value.
///
/// Linear reads the four stored texels, runs `lut_chain` on each, and blends
/// those display values with the same weights as `blend_display`. Palette
/// linear blends the four table colours. It does not blend stored indices.
///
/// F-315. Every colour this module draws from a window or a table leaves
/// through `unorm8_store`, so an 8-bit unorm target stores each channel
/// half up, `floor(code + 0.5)`, rather than by the driver's choice at a tie.
/// The fixed black of a rejected or absent texel is exact and is written
/// as is. The composite pipeline supplies [`unorm8_constant`].
const GRAPH_WGSL: &str = r"
struct ColourParams {
    mode : u32,
    origin : i32,
    last : u32,
    pad : u32,
};

@group(0) @binding(3) var<uniform> colour : ColourParams;
@group(1) @binding(0) var stored_tex : texture_2d<f32>;
@group(1) @binding(1) var colour_lut : texture_2d<f32>;
@group(1) @binding(2) var presence_tex : texture_2d<f32>;

fn round_half_even_byte(value : f32) -> f32 {
    if ((value - value) != 0.0 || !(value > 0.0)) {
        return 0.0;
    }
    if (value >= 255.0) {
        return 255.0;
    }
    let base = floor(value);
    let fraction = value - base;
    if (fraction > 0.5) {
        return base + 1.0;
    }
    if (fraction < 0.5) {
        return base;
    }
    let half = base * 0.5;
    if (floor(half) == half) {
        return base;
    }
    return base + 1.0;
}

// Same byte as `reference_ramp_index` in colour.rs. `inverted` is voi.invert.
fn reference_ramp_byte(display : f32, inverted : bool) -> i32 {
    if ((display - display) != 0.0) {
        return 0;
    }
    var rising = display;
    if (inverted) {
        rising = 255.0 - display;
    }
    if ((rising - rising) != 0.0 || !(rising > 0.0)) {
        if (inverted) {
            return 255;
        }
        return 0;
    }
    if (rising >= 255.0) {
        if (inverted) {
            return 0;
        }
        return 255;
    }
    let width = 1024.0;
    let edge = 0.5 / width;
    var coord = rising / 255.0;
    if (coord < edge) {
        coord = edge;
    } else if (coord > 1.0 - edge) {
        coord = 1.0 - edge;
    }
    let bin = floor(coord * width) / 1023.0;
    var sample = bin;
    if (inverted) {
        sample = 1.0 - bin;
    }
    return i32(round_half_even_byte(sample * 255.0));
}

fn present_display(display : f32) -> vec4<f32> {
    if (colour.mode == 1u) {
        let linear = voi.fn_kind == 0u || voi.fn_kind == 1u;
        let unit_range = voi.ymin == 0.0 && voi.ymax == 255.0;
        let ramp = colour.pad == 1u && linear && unit_range;
        let index = select(
            table_index(display, colour.last),
            reference_ramp_byte(display, voi.invert != 0u),
            ramp
        );
        let texel = textureLoad(colour_lut, vec2<i32>(index, 0), 0);
        return unorm8_store(unorm8_table(texel.rgb), texel.a);
    }
    let unit = unorm8_window(display, voi.ymin, voi.ymax);
    return unorm8_store(vec3<f32>(unit, unit, unit), 1.0);
}

// One palette colour, rgb in the carried domain of `unorm8.wgsl` and alpha a
// unit value, so the linear branch blends codes and stores the blend once.
fn palette_at(at : vec2<i32>) -> vec4<f32> {
    let stored = textureLoad(stored_tex, at, 0).r;
    let index = table_index(stored - f32(colour.origin), colour.last);
    let texel = textureLoad(colour_lut, vec2<i32>(index, 0), 0);
    return vec4<f32>(unorm8_table(texel.rgb), texel.a);
}

@vertex
fn vs_main(@builtin(vertex_index) index : u32) -> @builtin(position) vec4<f32> {
    let u = f32((index << 1u) & 2u);
    let v = f32(index & 2u);
    return vec4<f32>(u * 2.0 - 1.0, v * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) at : vec4<f32>) -> @location(0) vec4<f32> {
    let mapped = device_to_image(at);
    let dims = textureDimensions(stored_tex);
    // A negative coordinate has to be rejected before `i32` truncation.
    // Truncation toward zero would otherwise select texel 0.
    if (mapped.x < 0.0 || mapped.y < 0.0 || mapped.x >= f32(dims.x) || mapped.y >= f32(dims.y)) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let lane = camera.scale.y;
    if (lane != 0.0 && lane != 1.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let mode = u32(camera.scale.y);
    if (mode == 1u) {
        // Image space stores the corner. The blend origin is the texel centre.
        let sx = mapped.x - 0.5;
        let sy = mapped.y - 0.5;
        if (sx < 0.0 || sy < 0.0) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        let x0 = floor(sx);
        let y0 = floor(sy);
        let tx = sx - x0;
        let ty = sy - y0;
        let need_x = tx != 0.0;
        let need_y = ty != 0.0;
        if ((need_x && x0 + 1.0 >= f32(dims.x)) || (need_y && y0 + 1.0 >= f32(dims.y))) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        // No masked plane reaches the linear branches: `show_ortho` refuses
        // a linear stack mode before the plane is read, so the bilinear
        // blend never mixes placeholder neighbours into a present edge
        // pixel, and the presence mask is not consulted here.
        if (colour.mode == 2u) {
            let c00 = palette_at(vec2<i32>(i32(x0), i32(y0)));
            var c10 = vec4<f32>(0.0, 0.0, 0.0, 0.0);
            var c01 = vec4<f32>(0.0, 0.0, 0.0, 0.0);
            var c11 = vec4<f32>(0.0, 0.0, 0.0, 0.0);
            if (need_x) {
                c10 = palette_at(vec2<i32>(i32(x0 + 1.0), i32(y0)));
            }
            if (need_y) {
                c01 = palette_at(vec2<i32>(i32(x0), i32(y0 + 1.0)));
            }
            if (need_x && need_y) {
                c11 = palette_at(vec2<i32>(i32(x0 + 1.0), i32(y0 + 1.0)));
            }
            let blended = (1.0 - tx) * (1.0 - ty) * c00 + tx * (1.0 - ty) * c10 + (1.0 - tx) * ty * c01 + tx * ty * c11;
            return unorm8_store(blended.rgb, blended.a);
        }
        let p00 = lut_chain(textureLoad(stored_tex, vec2<i32>(i32(x0), i32(y0)), 0).r);
        var p10 = 0.0;
        var p01 = 0.0;
        var p11 = 0.0;
        if (need_x) {
            p10 = lut_chain(textureLoad(stored_tex, vec2<i32>(i32(x0 + 1.0), i32(y0)), 0).r);
        }
        if (need_y) {
            p01 = lut_chain(textureLoad(stored_tex, vec2<i32>(i32(x0), i32(y0 + 1.0)), 0).r);
        }
        if (need_x && need_y) {
            p11 = lut_chain(textureLoad(stored_tex, vec2<i32>(i32(x0 + 1.0), i32(y0 + 1.0)), 0).r);
        }
        let display = (1.0 - tx) * (1.0 - ty) * p00 + tx * (1.0 - ty) * p10 + (1.0 - tx) * ty * p01 + tx * ty * p11;
        return present_display(display);
    }
    let texel = vec2<i32>(i32(mapped.x), i32(mapped.y));
    let stored = textureLoad(stored_tex, texel, 0).r;
    var shown = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (colour.mode == 2u) {
        let entry = palette_at(texel);
        shown = unorm8_store(entry.rgb, entry.a);
    } else {
        // `present_display` normalises into the colour target, or indexes a
        // preset. A LINEAR body outside `[ymin, ymax]` stays outside it.
        shown = present_display(lut_chain(stored));
    }
    // F-203. The presence mask applies after the LUT, so an absent texel
    // draws display byte 0 under any window and under invert.
    if (textureLoad(presence_tex, texel, 0).r < 0.5) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return shown;
}
";

/// Same address as `display_index` in `colour.rs`. The value is not modified.
///
/// A non-finite value uses texel 0. Values at or below 0 use texel 0.
/// Values at or above `last` use texel `last`. Anything between uses the
/// nearest integer, ties up. `i32` truncates toward zero, so the half is added
/// before the conversion.
pub(crate) const TABLE_INDEX_WGSL: &str = r"
fn table_index(value : f32, last : u32) -> i32 {
    if ((value - value) != 0.0) {
        return 0;
    }
    if (!(value > 0.0)) {
        return 0;
    }
    let last_f = f32(last);
    if (value >= last_f) {
        return i32(last);
    }
    let rounded = value + 0.5;
    if (rounded >= last_f) {
        return i32(last);
    }
    return i32(rounded);
}
";

/// F-315's 8-bit unorm store, `shaders/unorm8.wgsl`.
///
/// `unorm8_store` rounds each channel half up, `floor(255 * unit + 0.5)`,
/// the rule of `display_index`, when the pipeline constant `unorm8_target`
/// is true, and returns the colour unchanged otherwise. The fusion, slab,
/// volume ray and solid surface modules include it. Every pipeline built from
/// one of them supplies [`unorm8_constant`].
pub const UNORM8_WGSL: &str = include_str!("../shaders/unorm8.wgsl");

/// Whether a colour target stores 8-bit unorm channels, which is when the
/// shader quantises. A float target keeps the `f32` value.
#[must_use]
pub fn unorm8_target(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
    )
}

/// The pipeline constant `unorm8_target` for a colour target.
#[must_use]
pub fn unorm8_constant(format: wgpu::TextureFormat) -> (&'static str, f64) {
    ("unorm8_target", f64::from(u8::from(unorm8_target(format))))
}

/// The fragment module tier B compiles, and the module tier A compiles too.
///
/// `VOI_WGSL` is included unchanged. The three window functions are not
/// re-typed here. The entry point samples a float texture with `textureLoad`
/// and has no compute entry and no storage buffer.
pub fn tier_b_fragment_module() -> String {
    format!("{VOI_WGSL}{TABLE_INDEX_WGSL}{CAMERA_WGSL}{UNORM8_WGSL}{GRAPH_WGSL}")
}

/// The volume ray module. `VOI_WGSL` and `table_index` are included once, then the ray entry.
const RAYCAST_WGSL: &str = include_str!("../shaders/raycast.wgsl");

/// Fragment module for the composite volume ray on tier A and tier B.
///
/// F-122. One atlas texture per sample format and one indirection texture
/// replace the per-slot brick bindings. The residency texture and the folded
/// modality table are the other two sampled bindings. The window functions
/// stay the F-041 text. The ray entry has no compute and no storage buffer.
pub fn volume_ray_module() -> String {
    ray_module_for(false)
}

fn ray_module_for(signed: bool) -> String {
    let element = if signed { "i32" } else { "u32" };
    format!("{VOI_WGSL}{TABLE_INDEX_WGSL}{UNORM8_WGSL}{RAYCAST_WGSL}")
        .replace("__ATLAS_ELEMENT__", element)
}

const _: () = assert!(std::mem::size_of::<RayHeader>() == 96);

/// Sampled bindings the atlas ray path composes: the atlas, the indirection
/// table, the residency row and the folded modality table. A device below
/// four refuses the ray by name.
pub const RAY_SAMPLED_BINDINGS: u32 = 4;

/// True extent of one brick clipped to `dims`. `None` when the brick starts
/// outside the volume.
fn clipped_axis(dim: u32, brick: u32, edge: u32) -> Option<u32> {
    let origin = brick.checked_mul(edge)?;
    if origin >= dim {
        return None;
    }
    Some((dim - origin).min(edge))
}

fn clipped_brick(dims: [u32; 3], coord: [u32; 3], edge: u32) -> Option<[u32; 3]> {
    Some([
        clipped_axis(dims[0], coord[0], edge)?,
        clipped_axis(dims[1], coord[1], edge)?,
        clipped_axis(dims[2], coord[2], edge)?,
    ])
}

/// Brick textures that fit beside the residency texture and the table.
///
/// The ray's fragment stage samples one atlas, one indirection table, the
/// residency texture and the folded modality table, four bindings in total.
/// The bind-group limit has to hold the atlas, the indirection and the
/// residency row in group 1, three bindings. A smaller ready set is not
/// substituted when the device cannot bind them.
fn ray_bindings_fit(limits: &wgpu::Limits) -> bool {
    limits.max_sampled_textures_per_shader_stage >= RAY_SAMPLED_BINDINGS
        && limits.max_bindings_per_bind_group >= 3
}

fn clip_error(error: crate::clip::ClipError) -> GraphError {
    match error {
        crate::clip::ClipError::Count => GraphError::ClipCount,
        crate::clip::ClipError::NotFinite => GraphError::ClipNotFinite,
        crate::clip::ClipError::ZeroNormal => GraphError::ClipZeroNormal,
    }
}

/// Whether a volume ray may be bound on `tier`.
///
/// Tier C returns [`GraphError::TierCUnavailable`] and produces no image.
/// A sampled-texture limit below [`RAY_SAMPLED_BINDINGS`], a bind-group limit
/// below three, or a ready count of zero returns
/// [`GraphError::SampledTextureLimit`]. Nothing is drawn in either case. A
/// ready set larger than the former direct slots is admitted when the atlas
/// and the device limits admit it, which is AC6's intended change.
///
/// # Errors
///
/// [`GraphError::TierCUnavailable`] or [`GraphError::SampledTextureLimit`].
pub fn volume_ray_admission(
    tier: Tier,
    ready_bricks: u32,
    sampled_limit: u32,
) -> Result<(), GraphError> {
    if tier == Tier::Cpu {
        return Err(GraphError::TierCUnavailable);
    }
    if sampled_limit < RAY_SAMPLED_BINDINGS || ready_bricks == 0 {
        return Err(GraphError::SampledTextureLimit);
    }
    Ok(())
}

/// Sampled textures the adapter allows in one shader stage.
pub fn sampled_texture_limit(adapter: &ResolvedAdapter) -> u32 {
    adapter
        .wgpu_adapter()
        .limits()
        .max_sampled_textures_per_shader_stage
}

/// Colour table bytes remembered across a device rebuild.
///
/// Restoring the texture does not increment `lut_uploads`. That counter
/// counts a selection.
#[derive(Clone)]
struct HeldColour {
    params: ColourParams,
    bytes: Vec<u8>,
}

/// How the bytes now in a viewport's stored texture are to be read.
///
/// This is not the declaration. The declaration is the [`StoredRoute`] fixed
/// at registration. The effective route starts there and follows the bytes:
/// a pre-applied upload to a declared-`Tabled` viewport flips it, and an
/// integral upload flips it back. The shader's route uniform carries this
/// route's flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EffectiveRoute {
    /// Raw whole-integer samples the folded table serves.
    Tabled,
    /// Modality values a pre-applied upload staged.
    PreApplied,
}

/// What a viewport's stored texture currently holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContentKind {
    /// Raw whole-integer samples inside the declared container.
    RawIntegral,
    /// Raw samples that are not all whole integers. Only a palette colour
    /// mode keeps these, because its branches never reach stage 1.
    RawFractional,
    /// Modality values staged with a recorded rescale pair.
    PreApplied,
}

/// One registered viewport's decision state.
struct SlotState {
    dirty: Dirty,
    pass: Pass,
    /// Which representation a segmentation overlay shows. Other passes keep
    /// the labelmap discriminant and the setter refuses them.
    representation: ocelli_seg::Representation,
    /// Extent of the owned stored texture, remembered across a device rebuild.
    stored: Option<Upload>,
    /// The preserving format chosen for that texture. Absent when the
    /// viewport has no owned stored texture.
    stored_format: Option<wgpu::TextureFormat>,
    /// The route declared at registration. Fixed for the slot's life.
    route: StoredRoute,
    /// How the bytes now in the texture are to be read. Starts at the
    /// declaration and flips with the content.
    effective: EffectiveRoute,
    /// What the texture currently holds.
    content: ContentKind,
    /// Whether staged content was computed with a rescale the pass no
    /// longer records. Only stack and caller-view content carries this
    /// flag. A slab's staleness is derived from its stamp instead.
    content_stale: bool,
    /// The format the folded table was created with. Absent on a
    /// pre-applied route, which binds the 1x1 stand-in.
    table_format: Option<wgpu::TextureFormat>,
    /// The colour table selected for this viewport. Absent until a selection.
    colour: Option<HeldColour>,
    /// Column-major CSS camera. Identity until `set_view`.
    camera: [f32; 16],
    /// The volume ray controls retained across a ray binding rebuild.
    ray_appearance: RayAppearance,
    /// Patient frame copied by a successful `bind_volume_ray`.
    frame: PatientFrame,
    /// Device pixels per CSS pixel uploaded beside the CSS camera.
    dpr: f64,
    /// Stack sample mode uploaded in `camera.scale.y`. Nearest until set.
    interpolation: Interpolation,
    /// The stored texture is a host orthographic plane. A stack upload clears it.
    orthographic: bool,
    /// The identity of the plane the stored texture holds, what
    /// `show_ortho` uploaded beside the texture, D2's lead ruling after
    /// slice D review pass 9. It clears wherever the upload does,
    /// registration, `rebind_stored` and `install_recovered` among them,
    /// D2's pass 10 ruling, so the accessor never names a plane the
    /// texture does not hold. A stack upload clears it, a stack texture is
    /// no plane, and a refused upload leaves the previous identity
    /// standing, because this is written after the texture write.
    held_plane: Option<PlaneStamp>,
    /// The identity of the slab the slot's binding staged, what
    /// `show_slab` stored beside it, in the pattern `held_plane` set. It
    /// clears wherever the slab binding does, registration, `rebind`,
    /// `rebind_stored` and `install_recovered` among them, so the
    /// accessor never names a slab the slot does not hold. An equal
    /// request and a same-pixels blend change store nothing and leave it
    /// standing, with the blend kept in step.
    held_slab: Option<SlabTag>,
    /// Whether the owned stored texture holds an upload. Registration and
    /// `rebind_stored` create the texture zero-initialised, so a stored row
    /// with no upload holds no plane yet, and the tick does not schedule it
    /// for the LUT pass, the S4 lead ruling after slice C2b review pass 3:
    /// an undrawn cell's target is left untouched, never the neutral
    /// window painted over the zero texture. A caller-view row owns
    /// no stored texture, so `stored` being `None` keeps it ready.
    stored_uploaded: bool,
    /// Whether a surface is bound through [`RenderGraph::bind_surface`]. The
    /// viewport draws into the texture it acquires, which no other viewport
    /// renders into, so the grouping excludes it from its registered view
    /// and its staleness decides only its acquired texture.
    surface_bound: bool,
}

/// The stored-sample texture one viewport owns.
///
/// The format is `R32Float` when the adapter can sample it. On tier B a
/// wider float format is used only when that is the format that still
/// returns the stored `f32` from `textureLoad`. `Rgba8Unorm` is never stored
/// here.
struct StoredTexture {
    texture: wgpu::Texture,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
}

/// The shared route rejection, one check for both registrations.
///
/// A `Tabled` declaration is refused on a slab pass, whose samples the
/// graph stages itself pre-applied, and on a segmentation overlay, which
/// composes no VOI text. Everything else goes to the container check, so a
/// range outside the accepted union is refused with the same error.
/// `PreApplied` is legal on every pass.
fn route_decision(pass: &Pass, route: StoredRoute) -> Result<(), RouteError> {
    if matches!(route, StoredRoute::PreApplied) {
        return Ok(());
    }
    match pass {
        Pass::Slab(_) | Pass::SegOverlay(_) | Pass::SolidSurface => {
            Err(RouteError::PassRefusesTable)
        }
        Pass::Stack(_) | Pass::VolumeRaycast(_) => check_container(route),
    }
}

/// The content half of a colour selection, one check for every caller.
///
/// A palette is indexed by the stored sample, so it is refused wherever the
/// bytes are or will be modality values: on a declared-`PreApplied`
/// viewport before any upload, and on staged pre-applied content. A
/// non-palette table is indexed by the display value, so it is refused on
/// raw fractional content, which has no correct stage 1 path in the shader.
/// The device refusal keeps the previous binding either way.
fn colour_decision(
    palette: bool,
    declared_pre_applied: bool,
    content: ContentKind,
) -> Result<(), GraphError> {
    if palette && (declared_pre_applied || content == ContentKind::PreApplied) {
        // The palette would index modality values as raw.
        return Err(GraphError::ColourUnavailable);
    }
    if !palette && content == ContentKind::RawFractional {
        // Raw fractional samples have no correct stage 1 path here.
        return Err(GraphError::ColourUnavailable);
    }
    Ok(())
}

/// Whether a volume ray's derived container agrees with the declaration.
///
/// The declaration is the source of truth for the table. The bricks' own
/// format must agree with it, and neither silently overrides the other.
fn ray_route_agrees(declared: StoredRoute, format: wgpu::TextureFormat) -> bool {
    let derived = match format {
        wgpu::TextureFormat::R8Uint => StoredRoute::Tabled {
            first: 0,
            count: 256,
        },
        wgpu::TextureFormat::R16Uint => StoredRoute::Tabled {
            first: 0,
            count: 65_536,
        },
        wgpu::TextureFormat::R16Sint => StoredRoute::Tabled {
            first: -32_768,
            count: 65_536,
        },
        _ => return false,
    };
    derived == declared
}

/// Height of the folded table for a container of `count` values.
///
/// `count.div_ceil(256)`, so a count that is not a multiple of the fold is
/// accepted and its last row is padded. A truncating `count / 256` would
/// leave the last row's values addressable only out of bounds, which WGSL
/// resolves to zero or a neighbouring texel, quietly.
fn modality_table_height(count: u32) -> u32 {
    count.div_ceil(MODALITY_FOLD)
}

/// Height of the folded table a route declares, or `None` when the route
/// declares no container.
fn modality_table_height_of(route: StoredRoute) -> Option<u32> {
    match route {
        StoredRoute::Tabled { count, .. } => Some(modality_table_height(count)),
        StoredRoute::PreApplied => None,
    }
}

/// A GPU-written mask with the acquired stack positions resolved before drawing.
pub struct OrthoVolumeOverlay {
    layers: Box<[wgpu::BindGroup]>,
    stack_layers: Box<[Option<u32>]>,
    extent: [u32; 2],
}

impl OrthoVolumeOverlay {
    fn binding(&self, stamp: PlaneStamp, extent: [u32; 2]) -> Option<&wgpu::BindGroup> {
        if self.extent != extent || stamp.mode() != 0 {
            return None;
        }
        // The graph's acquired stamps come from the volume worker's checked
        // integer stack positions.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the stack position must round trip and address the prepared map"
        )]
        let stack = stamp.index() as u32;
        if f64::from(stack).to_bits() != stamp.index().to_bits() {
            return None;
        }
        let layer = self.stack_layers.get(stack as usize).copied().flatten()?;
        self.layers.get(layer as usize)
    }
}

/// One registered viewport's GPU resources, created at registration.
struct GpuSlot {
    target: wgpu::TextureView,
    /// The stored-sample view bound at group 1. Rebuilt when either texture
    /// object changes. Caller-owned views have no texture beside this one.
    source: wgpu::TextureView,
    /// The presence mask at group 1 binding 2, one `R8Unorm` byte per texel,
    /// `255` present and `0` absent, covering the stored texture's extent.
    /// A caller-owned view has no stored texture, so its stand-in covers the
    /// extent of the texture the view is of, and is all-present.
    mask: wgpu::Texture,
    mask_view: wgpu::TextureView,
    /// Whether `mask` currently holds the all-present mask. A stack upload
    /// with no mask of its own skips the rewrite while this is true.
    mask_all_present: bool,
    uniform: wgpu::Buffer,
    /// The 16-byte route uniform at group 0 binding 1.
    route_uniform: wgpu::Buffer,
    /// The folded modality table at group 0 binding 2. A 1x1 stand-in when
    /// the effective route is pre-applied, which nothing reads.
    modality_table: wgpu::Texture,
    modality_table_view: wgpu::TextureView,
    /// The float format the table was created with.
    table_format: wgpu::TextureFormat,
    colour_uniform: wgpu::Buffer,
    camera: wgpu::Buffer,
    colour_texture: wgpu::Texture,
    bind_uniform: wgpu::BindGroup,
    bind_source: wgpu::BindGroup,
    stored: Option<StoredTexture>,
    /// Brick view, residency and ray uniforms. Absent until [`RenderGraph::bind_volume_ray`].
    ray: Option<VolumeRayBinding>,
    /// F-122. The residency row width fixed at the first bind. It survives a
    /// dropped binding, as an atlas growth does, so a later coarse-to-finer
    /// rebind keeps the room the first bind reserved.
    ray_capacity: Option<u32>,
    /// Speculative cells this row still expects to use.
    ray_prefetch: Vec<BrickKey>,
    /// Pins for the formerly presented timepoint until the candidate draws or rolls back.
    ray_time_hold: Vec<BrickKey>,
    /// Slab value texture, mask and bind groups. Absent until [`RenderGraph::show_slab`].
    slab: Option<SlabBinding>,
    /// The optional RGBA overlay for the exact held orthographic plane.
    ortho_overlay: Option<(PlaneStamp, wgpu::BindGroup)>,
    ortho_volume_overlay: Option<OrthoVolumeOverlay>,
    /// Presented labelmap. Absent until [`RenderGraph::show_labelmap`].
    labelmap: Option<crate::labelmap::LabelmapBinding>,
    solid_surface: Option<SolidSurfaceRow>,
}

/// Slab bind groups for one viewport. Created at `show_slab`, not inside a tick.
///
/// The groups own the texture views, and those views own the textures.
struct SlabBinding {
    bind_uniform: wgpu::BindGroup,
    bind_source: wgpu::BindGroup,
    stamp: SlabStamp,
}

/// Identity of the last accepted slab. Equal args do not allocate again.
#[derive(Clone, PartialEq, Eq)]
struct SlabStamp {
    width: u32,
    height: u32,
    sample_count: u32,
    step_bits: u64,
    index_bits: [u64; 3],
    samples: Vec<SlabSampleStamp>,
    blend: BlendMode,
    /// The rescale pair the staged values were computed with, as bits. A
    /// rescale change makes a same-image re-stage compare unequal, which is
    /// what lets a `show_slab` after `set_voi` recover.
    staged: (u32, u32),
}

impl SlabStamp {
    fn same_pixels(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.sample_count == other.sample_count
            && self.step_bits == other.step_bits
            && self.index_bits == other.index_bits
            && self.samples == other.samples
            && self.staged == other.staged
    }
}

#[derive(Clone, PartialEq, Eq)]
enum SlabSampleStamp {
    Present(u32),
    Absent,
}

/// The host bytes one `SlabSampleStamp` entry costs, the per-sample
/// term of the graph's held slab stamps and of `commit_slab`'s clone.
/// The volume worker's byte rule reads this size, never a stand-in for
/// the private enum, F-253 slice 3a's ruling S1. The compile-time assert
/// names the constant, so the value is the type's own size and a change
/// to the enum breaks here against the constant the byte rule reads,
/// ruling N1. The widening cast is lossless, `usize` to `u64`.
pub const SLAB_STAMP_SAMPLE_BYTES: u64 = 8;
const _: () = assert!(std::mem::size_of::<SlabSampleStamp>() as u64 == SLAB_STAMP_SAMPLE_BYTES);

/// One ready brick already uploaded for a volume ray.
///
/// F-121. The key is owned, so the worker can refill one preallocated
/// descriptor vector across ray requests instead of allocating per bind.
#[derive(Clone, Copy)]
pub struct VolumeBrick {
    /// The key `upload_brick` stored.
    pub key: BrickKey,
    /// Brick coordinate, x then y then z.
    pub coord: [u32; 3],
}

/// What [`RenderGraph::bind_volume_ray`] uploads for one viewport.
///
/// `bricks` is the set this call binds. The function does not compare that
/// slice with `Volume::ready_bricks`. A shorter slice is bound as given
/// when it fits the sampled-texture room and the compiled slot count.
pub struct VolumeRaySource<'a> {
    /// The zero-based timepoint encoded by every selected brick.
    pub time: u32,
    /// The bricks to bind, in any order. The length is the ready count.
    pub bricks: &'a [VolumeBrick],
    /// Brick edge in voxels. Eight-bit volumes use 128.
    pub edge: u32,
    /// Voxel dimensions, x then y then z.
    pub dims: [u32; 3],
    /// One flag per step of the view axis. `1` is resident.
    pub flags: &'a [u32],
    /// Sampled textures the shader stage may bind, residency included.
    pub sampled_limit: u32,
    /// Millimetres per voxel, x then y then z. Each axis must be finite and
    /// greater than zero. The central difference divides by this spacing.
    pub spacing_mm: [f32; 3],
    /// Patient millimetres of the centre of voxel `(0, 0, 0)`. Each component
    /// must be finite and narrow to a finite `f32`.
    pub origin_mm: [f64; 3],
    /// Direction columns, the same order as `Volume::direction.col`. Column 0
    /// scales with `spacing_mm[0]` and the x index.
    pub direction: [[f64; 3]; 3],
    /// F-121. The opacity reference step in patient millimetres, HLD
    /// section 30.1's `ds_ref`. The worker supplies level 0's minimum
    /// spacing so a coarser level's longer segments keep the same composite
    /// opacity. Must be finite and greater than zero.
    pub opacity_reference_step_mm: f32,
    /// F-121. Residency texels to reserve on the first bind beyond this
    /// source's own `max(dims)`. A worker that can later draw a finer level
    /// supplies level 0's longest axis, so a coarse first bind leaves room
    /// for that level. The graph reserves
    /// `max(residency_capacity, max(dims))`, capped at the device
    /// `max_texture_dimension_2d`, and refuses a later request above that
    /// capacity before any upload. Zero keeps the single-level rule.
    pub residency_capacity: u32,
    /// F-122. The camera-forward depth band position in `[0, 1]`, or `None`
    /// for the full volume. One third of the projected volume depth is the
    /// band width. The graph computes the same clipped interval the worker
    /// used for brick selection.
    pub depth_mm: Option<f64>,
}

/// Complete appearance retained when a ray's GPU binding is replaced.
#[derive(Clone, Copy)]
struct RayAppearance {
    opacity: OpacityTable,
    colour: VolumeRayColour,
    shade: ShadeWeights,
    clip: ClipList,
}

impl Default for RayAppearance {
    fn default() -> Self {
        Self {
            opacity: OpacityTable::preset(OpacityPreset::Flat),
            colour: VolumeRayColour::Grayscale,
            shade: ShadeWeights::unlit(),
            clip: ClipList::empty(),
        }
    }
}

/// Ray resources for one volume viewport. Created at bind, not inside a tick.
struct VolumeRayBinding {
    capacity: u32,
    residency: wgpu::Texture,
    /// F-122. One texel per brick of the level grid, mapping a brick
    /// coordinate to an atlas cell plus one. Kept beside the bind group so
    /// the row owns the texture it samples.
    indirection: wgpu::Texture,
    indirection_upload: Vec<u32>,
    residency_upload: Vec<u32>,
    params: wgpu::Buffer,
    camera: wgpu::Buffer,
    camera_state: Option<VolumeRayCamera>,
    geometry: RayGeometry,
    signed: bool,
    /// F-122. The atlas bank this binding samples, so an atlas growth can
    /// retarget the binding's source group to the new texture.
    format: AtlasFormat,
    /// F-122. The accepted Depth position, so a camera change recomputes the
    /// same band without another bind.
    depth: Option<f64>,
    /// F-122. The header last written, for the depth-band rewrite.
    header: RayHeader,
    /// F-122. The row whose indirection bytes this binding charges.
    row: u32,
    /// 1024 bytes. Created at bind. `set_opacity` writes it and does not
    /// replace it.
    opacity: wgpu::Buffer,
    colour: wgpu::Buffer,
    /// 16 bytes. Created at bind. `set_shade` writes it and does not
    /// replace it.
    shade: wgpu::Buffer,
    /// 256 bytes. Created at bind. `set_clip_planes` writes it and does not
    /// replace it.
    clip: wgpu::Buffer,
    bind_uniform: wgpu::BindGroup,
    bind_source: wgpu::BindGroup,
    /// Bricks whose cells this binding samples. A later upload of a resident
    /// key writes the same cell and marks the row data-dirty. A format change
    /// drops the binding.
    keys: Vec<BrickKey>,
}

/// Fixed prefix of the ray uniform. Field order matches `raycast.wgsl`.
///
/// F-122. There is no per-slot coordinate array. The atlas cell grid, the
/// indirection extent, the camera-forward depth band and the header are the
/// whole uniform, 96 bytes.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RayHeader {
    axis: u32,
    from_far: u32,
    dim_x: u32,
    dim_y: u32,
    dim_z: u32,
    steps: u32,
    kind: u32,
    edge: u32,
    atlas_cells_x: u32,
    atlas_cells_y: u32,
    ind_x: u32,
    ind_y: u32,
    ind_z: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
    /// Millimetres between columns. These are the sampled level's spacing
    /// and drive the gradient differentials. They are not shade weights.
    spacing_x: f32,
    /// Millimetres between rows.
    spacing_y: f32,
    /// Millimetres between slices.
    spacing_z: f32,
    /// F-121. The level-zero minimum spacing in millimetres, HLD section
    /// 30.1's `ds_ref`. The composite divides a segment's physical length
    /// by this, never by the sampled level's own spacing.
    opacity_reference_step_mm: f32,
    /// F-122. The camera-forward band on the ray parameter, in patient
    /// millimetres. A full-volume view writes the whole traversal.
    depth_near_mm: f32,
    depth_far_mm: f32,
    _pad3: f32,
    _pad4: f32,
}

/// What an accepted upload writes, decided before anything is written.
enum UploadContent<'a> {
    /// The caller's raw samples. `kind` records whether every sample was
    /// a whole integer, because a palette colour mode keeps fractional
    /// raw content that no other route can serve. `flip_back` rewrites
    /// the route uniform to flag 1 and the VOI uniform to the recorded
    /// pair, because the folded table serves again.
    Raw {
        samples: &'a [f32],
        kind: ContentKind,
        flip_back: bool,
        first: i32,
    },
    /// Modality values staged on the CPU with the recorded rescale.
    /// `flip` rewrites the route uniform to flag 0 and the VOI uniform
    /// to identity, because the texture now holds modality values.
    PreApplied { staged: Vec<f32>, flip: bool },
}

/// The pure registration and dirty registry, sized at creation.
struct Registry {
    states: Vec<Option<SlotState>>,
}

impl Registry {
    fn new(capacity: usize) -> Self {
        let mut states = Vec::new();
        states.resize_with(capacity, || None);
        Self { states }
    }

    fn register(&mut self, pass: Pass, route: StoredRoute) -> Result<ViewportId, GraphError> {
        let effective = match route {
            StoredRoute::Tabled { .. } => EffectiveRoute::Tabled,
            StoredRoute::PreApplied => EffectiveRoute::PreApplied,
        };
        let content = match route {
            StoredRoute::Tabled { .. } => ContentKind::RawIntegral,
            StoredRoute::PreApplied => ContentKind::PreApplied,
        };
        for (index, slot) in self.states.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(SlotState {
                    dirty: Dirty::full(),
                    pass,
                    representation: ocelli_seg::Representation::Labelmap,
                    stored: None,
                    stored_format: None,
                    route,
                    effective,
                    content,
                    content_stale: false,
                    table_format: None,
                    colour: None,
                    camera: IDENTITY_CAMERA,
                    dpr: 1.0,
                    interpolation: Interpolation::Nearest,
                    orthographic: false,
                    held_plane: None,
                    held_slab: None,
                    stored_uploaded: false,
                    surface_bound: false,
                    ray_appearance: RayAppearance::default(),
                    frame: PatientFrame::identity(),
                });
                return Ok(ViewportId(
                    u32::try_from(index).map_err(|_| GraphError::CapacityExhausted)?,
                ));
            }
        }
        Err(GraphError::CapacityExhausted)
    }

    fn bound_surfaces_are_clean(&self) -> bool {
        self.states
            .iter()
            .flatten()
            .all(|state| !state.surface_bound || !state.dirty.any())
    }

    fn state_mut(&mut self, id: ViewportId) -> Option<&mut SlotState> {
        self.states
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_mut)
    }

    fn remove(&mut self, id: ViewportId) -> bool {
        match self
            .states
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
        {
            Some(slot) => slot.take().is_some(),
            None => false,
        }
    }
}

/// Layouts and pipelines `compile` builds together.
struct CompiledGraph {
    #[cfg(not(target_arch = "wasm32"))]
    stack_pipeline_sha256: String,
    uniform_layout: wgpu::BindGroupLayout,
    source_layout: wgpu::BindGroupLayout,
    volume_uniform_layout: wgpu::BindGroupLayout,
    slab_uniform_layout: wgpu::BindGroupLayout,
    slab_source_layout: wgpu::BindGroupLayout,
    ortho_overlay_pipeline: Option<wgpu::RenderPipeline>,
    labelmap_layout: wgpu::BindGroupLayout,
    keys: Vec<CompiledKey>,
    pipelines: Vec<wgpu::RenderPipeline>,
}

struct RayPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl RayPipeline {
    fn compile(
        device: &wgpu::Device,
        uniforms: &wgpu::BindGroupLayout,
        color: wgpu::TextureFormat,
        signed: bool,
    ) -> Self {
        let sample_type = if signed {
            wgpu::TextureSampleType::Sint
        } else {
            wgpu::TextureSampleType::Uint
        };
        let texture_binding = |binding, view_dimension, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let entries = [
            texture_binding(0, wgpu::TextureViewDimension::D3, sample_type),
            texture_binding(
                1,
                wgpu::TextureViewDimension::D3,
                wgpu::TextureSampleType::Uint,
            ),
            texture_binding(
                2,
                wgpu::TextureViewDimension::D2,
                wgpu::TextureSampleType::Uint,
            ),
        ];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocelli volume ray source"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ocelli volume ray"),
            bind_group_layouts: &[Some(uniforms), Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ocelli volume ray"),
            source: wgpu::ShaderSource::Wgsl(ray_module_for(signed).into()),
        });
        let pipeline = fragment_pipeline(
            device,
            &pipeline_layout,
            &module,
            color,
            "ocelli volume ray composite",
            &[unorm8_constant(color)],
            None,
        );
        Self { layout, pipeline }
    }
}

#[derive(Debug)]
struct FragmentSettings<'a> {
    vertex: &'static str,
    fragment: &'static str,
    constants: &'a [(&'a str, f64)],
    vertex_buffers: &'static [Option<wgpu::VertexBufferLayout<'static>>],
    zero_initialize_workgroup_memory: bool,
    primitive: wgpu::PrimitiveState,
    depth_stencil: Option<wgpu::DepthStencilState>,
    multisample: wgpu::MultisampleState,
    target: wgpu::ColorTargetState,
    multiview_mask: Option<std::num::NonZeroU32>,
}

impl<'a> FragmentSettings<'a> {
    fn new(
        format: wgpu::TextureFormat,
        constants: &'a [(&'a str, f64)],
        blend: Option<wgpu::BlendState>,
    ) -> Self {
        Self {
            vertex: "vs_main",
            fragment: "fs_main",
            constants,
            vertex_buffers: &[],
            zero_initialize_workgroup_memory: true,
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            target: wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            },
            multiview_mask: None,
        }
    }

    fn compile(
        self,
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
        label: &str,
    ) -> wgpu::RenderPipeline {
        let stage = wgpu::PipelineCompilationOptions {
            constants: self.constants,
            zero_initialize_workgroup_memory: self.zero_initialize_workgroup_memory,
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(self.vertex),
                compilation_options: stage.clone(),
                buffers: self.vertex_buffers,
            },
            primitive: self.primitive,
            depth_stencil: self.depth_stencil,
            multisample: self.multisample,
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(self.fragment),
                compilation_options: stage,
                targets: &[Some(self.target)],
            }),
            multiview_mask: self.multiview_mask,
            cache: None,
        })
    }
}

fn fragment_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    label: &str,
    constants: &[(&str, f64)],
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    FragmentSettings::new(format, constants, blend).compile(device, layout, module, label)
}

const fn graph_uniform_binding(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

const fn graph_float_binding(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

const STACK_UNIFORM_BINDINGS: [wgpu::BindGroupLayoutEntry; 5] = [
    graph_uniform_binding(0),
    graph_uniform_binding(1),
    graph_float_binding(2),
    graph_uniform_binding(3),
    graph_uniform_binding(4),
];

const STACK_SOURCE_BINDINGS: [wgpu::BindGroupLayoutEntry; 3] = [
    graph_float_binding(0),
    graph_float_binding(1),
    graph_float_binding(2),
];

const STACK_IMMEDIATE_SIZE: u32 = 0;
#[cfg(not(target_arch = "wasm32"))]
const STACK_PIPELINE_WGPU_VERSION: &str = "30.0.1";

const STACK_BLEND: Option<wgpu::BlendState> = None;

#[cfg(not(target_arch = "wasm32"))]
fn stack_pipeline_sha256(
    wgsl: &str,
    settings: &FragmentSettings<'_>,
    bindings: [&[wgpu::BindGroupLayoutEntry]; 2],
    immediate_size: u32,
) -> String {
    use sha2::{Digest, Sha256};

    // This format pins wgpu's descriptor vocabulary to the workspace version.
    // Device handles, labels and cache state are intentionally absent.
    let descriptor = format!(
        "wgpu={STACK_PIPELINE_WGPU_VERSION}\nsettings={settings:?}\n\
         immediate_size={immediate_size}\nbindings={bindings:?}\n"
    );
    let mut hash = Sha256::new();
    hash.update(b"ocelli-stack-fragment-v1\0");
    for input in [descriptor.as_bytes(), wgsl.as_bytes()] {
        hash.update(u64::try_from(input.len()).unwrap_or(u64::MAX).to_le_bytes());
        hash.update(input);
    }
    format!("{:x}", hash.finalize())
}

/// One compiled pipeline: section 22's key plus the shader family.
///
/// The family is not a new key field. It is how a compute request is kept
/// from matching the fragment body that shares the pass, blend and tier.
struct CompiledKey {
    key: PipelineKey,
    family: PipelineFamily,
}

/// Find a compiled pipeline by its full key, tier included, and its family.
///
/// A free function over the key list so the lookup rule is testable with no
/// adapter. Dropping `tier` from the comparison returns another tier's
/// pipeline, and dropping `family` returns the fragment pipeline for a
/// compute request. The unit tests beside this function go red on either.
fn pipeline_index(
    keys: &[CompiledKey],
    key: &PipelineKey,
    family: PipelineFamily,
) -> Option<usize> {
    keys.iter()
        .position(|held| held.key == *key && held.family == family)
}

/// A surface bound to one viewport. The colour attachment is acquired from
/// it inside `tick` and is not stored on [`GpuSlot`].
struct AttachedSurface {
    surface: wgpu::Surface<'static>,
    width: u32,
    height: u32,
}

/// The render graph: registered viewports, their dirt, and the pipelines
/// compiled at creation.
pub struct RenderGraph {
    #[cfg(not(target_arch = "wasm32"))]
    stack_pipeline_sha256: String,
    registry: Registry,
    gpu: Vec<Option<GpuSlot>>,
    /// Parallel to `gpu`. `None` keeps F-038's caller-supplied colour view.
    surfaces: Vec<Option<AttachedSurface>>,
    volume_surface: Option<VolumeSurface>,
    /// Surface textures acquired for this frame, presented after the submit.
    /// Capacity is fixed at creation so a tick does not grow it.
    frame_textures: Vec<Option<wgpu::SurfaceTexture>>,
    /// Which viewports began a render pass on the frame now encoding.
    /// Capacity is fixed at creation so a tick does not grow it. The
    /// shared-target stale rule reads it to find the first pass encoded
    /// into a target, which is the pass that clears it.
    frame_passes: Vec<bool>,
    keys: Vec<CompiledKey>,
    pipelines: Vec<wgpu::RenderPipeline>,
    uniform_layout: wgpu::BindGroupLayout,
    source_layout: wgpu::BindGroupLayout,
    volume_uniform_layout: wgpu::BindGroupLayout,
    /// F-122. The volume-only ray pipelines, compiled on the first bind.
    /// The render worker never binds a volume ray, so the shipping render
    /// module does not link the ray shader text or compile it at startup.
    ray_sources: Option<[RayPipeline; 2]>,
    slab_uniform_layout: wgpu::BindGroupLayout,
    slab_source_layout: wgpu::BindGroupLayout,
    ortho_overlay_pipeline: Option<wgpu::RenderPipeline>,
    labelmap_layout: wgpu::BindGroupLayout,
    solid_surface: Option<SolidSurfacePipeline>,
    /// F-122. The byte budget for atlas cells, indirection and reserves.
    ray_budget: usize,
    /// F-122. The one admission, pin and retirement map for atlas cells.
    residency: Residency,
    /// F-122. One 3D atlas per sample format, created on first use.
    atlas_banks: BTreeMap<AtlasFormat, AtlasBank>,
    /// F-122. The true extent of each resident brick, for growth replay.
    brick_extents: BTreeMap<BrickKey, [u32; 3]>,
    /// F-122. Reused scratch for the keys of one volume. The settle and
    /// release paths clear and refill it instead of collecting a new Vec.
    volume_keys: Vec<BrickKey>,
    /// F-122. A generation stamp for atlas content and stale prefetch.
    atlas_generation: u64,
    format: wgpu::TextureFormat,
    tier: Tier,
    submissions: u64,
    /// Successful `upload_stored` calls. `set_voi` does not touch this.
    uploads: u64,
    /// Successful `select_colour_lut` calls. `set_voi` does not touch this.
    lut_uploads: u64,
    /// Folded-table content writes driven by `set_voi`. A registration, an
    /// upload and a device-loss rebuild do not increment it.
    modality_uploads: u64,
    /// Successful slab stagings, one per `show_slab` that staged textures.
    /// An equal request and a same-pixels blend change stage nothing and
    /// do not increment it, and neither do `set_slab_blend` and `set_voi`.
    /// `uploads` does not count slabs, so this is the only observable a
    /// no-restage claim on a slab row can assert on.
    slab_stagings: u64,
    /// Bytes last accepted for each brick. Cleared with the atlases.
    /// A missing key is not a texture of zeros.
    brick_stamps: BTreeMap<BrickKey, Vec<u8>>,
    /// Released replay stamps kept for reuse by the next brick miss. The
    /// worker cuts into one of these buffers and the upload moves it into
    /// `brick_stamps`, so a miss does not allocate a second copy.
    stamp_pool: Vec<Vec<u8>>,
    /// Successful brick uploads. A refusal and a device-loss restore do not
    /// increment it.
    brick_uploads: u64,
    /// Fusion resources, compiled when the fusion view is bound.
    ///
    /// This is not a [`Pass`]. A viewport with no fusion binding keeps its
    /// stack pipeline. The tick encodes this view in the same encoder.
    fusion: Option<FusionGpu>,
    fusion_surface: Option<FusionSurfacePass>,
    fusion_revision: u64,
    /// Viewport indices whose `surface_bound` flag a grouping fixture
    /// placed without an attached surface. The tick's grouping assert
    /// exempts exactly these, because the fixture seam is the plan's own
    /// sanction and any other flag without an object is a violated
    /// invariant. A handover moves the exemption from `from` to `to`,
    /// because after the move it is `to` that is bound with no object.
    #[cfg(test)]
    test_surface_exemptions: Vec<usize>,
}

/// Blend compiled for the stack and the volume ray.
/// The slab pass also compiles MIP, MinIP and average.
const COMPILED_BLEND: BlendMode = BlendMode::Composite;

/// F-122. The product default GPU ray residency budget, HLD section 8's
/// 256 MiB. A focused fixture instantiates a smaller one through
/// [`RenderGraph::new_with_budget`].
pub const DEFAULT_RAY_RESIDENCY_BYTES: usize = 268_435_456;

impl RenderGraph {
    /// Whether this story compiles a fragment pipeline for a key.
    ///
    /// Composite stack, composite volume and the segmentation overlay each
    /// have a body. The overlay compiles composite and labelmap edge
    /// projection on the same copy shader. The slab pass compiles composite,
    /// MIP, MinIP and average. Volume MIP, stack MIP, and labelmap edge on
    /// slab, volume or stack stay uncompiled. A compute or storage request
    /// is [`RenderGraph::pipeline_family_compiled`], which is false on tier B
    /// and is not this predicate.
    pub fn pipeline_compiled(key: &PipelineKey) -> bool {
        match key.pass {
            PassKind::Stack | PassKind::VolumeRaycast => key.blend == COMPILED_BLEND,
            PassKind::SegOverlay => {
                key.blend == COMPILED_BLEND || key.blend == BlendMode::LabelmapEdgeProjection
            }
            PassKind::Slab => slab::slab_blend_code(key.blend).is_some(),
            PassKind::SolidSurface => key.tier != Tier::Cpu && key.blend == COMPILED_BLEND,
        }
    }

    /// Whether `family` has a compiled body for `key`.
    ///
    /// Fragment is a compiled stack body, a compiled volume ray, a compiled
    /// overlay copy (composite or labelmap edge), or one of the four slab
    /// bodies. Compute and storage have no body in this story,
    /// on either GPU tier.
    /// On tier B that refusal is the section 7 rule: the fragment pipeline
    /// is not returned in their place.
    pub fn pipeline_family_compiled(key: &PipelineKey, family: PipelineFamily) -> bool {
        match family {
            PipelineFamily::Fragment => Self::pipeline_compiled(key),
            PipelineFamily::Compute | PipelineFamily::Storage => false,
        }
    }

    /// The frame outcome of asking for `family` on `key` when no viewport
    /// has been encoded yet.
    ///
    /// A compute or storage family is [`FrameOutcome::Unavailable`]. It is
    /// not a submitted frame that bound the fragment pipeline. `tick` uses
    /// the same family check before it binds anything.
    pub fn request_outcome(
        key: &PipelineKey,
        family: PipelineFamily,
        viewport: ViewportId,
    ) -> FrameOutcome {
        if Self::pipeline_family_compiled(key, family) {
            FrameOutcome::Noop
        } else {
            FrameOutcome::Unavailable { viewport }
        }
    }

    /// How many frame submissions this graph has issued.
    ///
    /// One per submitted tick, across all viewports. This is the observable
    /// half of section 22's one-submit rule: a tick that submitted per
    /// viewport would count its viewports instead of one.
    pub fn submissions(&self) -> u64 {
        self.submissions
    }

    /// How many stored-sample uploads have been written.
    ///
    /// One per successful [`RenderGraph::upload_stored`]. [`RenderGraph::set_voi`]
    /// does not increment it, which is the observable half of "a window change
    /// is thirty-two bytes, not a texture upload".
    pub fn uploads(&self) -> u64 {
        self.uploads
    }

    /// How many colour LUT uploads have been written.
    ///
    /// One per successful [`RenderGraph::select_colour_lut`].
    /// [`RenderGraph::set_voi`] does not increment it, and neither does a
    /// restore after device loss.
    pub fn lut_uploads(&self) -> u64 {
        self.lut_uploads
    }

    /// How many folded-table content writes `set_voi` has driven.
    ///
    /// One per rescale change on a declared-`Tabled` viewport, whatever the
    /// effective route is, because rule D3 rebuilds the table so a flip-back
    /// reads the recorded pair's values. A window-only change, a
    /// registration, an upload and a device-loss rebuild do not increment
    /// it.
    pub fn modality_uploads(&self) -> u64 {
        self.modality_uploads
    }

    /// How many slab stagings have been written.
    ///
    /// One per successful [`RenderGraph::show_slab`] that staged textures.
    /// An equal request and a same-pixels blend change stage nothing and do
    /// not increment it, and neither do [`RenderGraph::set_slab_blend`] and
    /// [`RenderGraph::set_voi`], which is the observable half of the
    /// acceptance rule that a blend or window change on a slab row is a
    /// mark, never a recompute or a restage. [`RenderGraph::uploads`] does
    /// not count slabs, so this is the only observable a no-restage claim
    /// on a slab row can assert on.
    pub fn slab_stagings(&self) -> u64 {
        self.slab_stagings
    }

    /// How many brick uploads have been written.
    ///
    /// One per successful [`RenderGraph::upload_brick`]. A refusal, a window
    /// change and a device-loss restore do not increment it.
    pub fn brick_uploads(&self) -> u64 {
        self.brick_uploads
    }

    /// Dirt flags for a registered viewport.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    pub fn dirty(&self, id: ViewportId) -> Result<Dirty, GraphError> {
        self.slot_state(id).map(|state| state.dirty)
    }

    /// A capture replay can submit only when it owns a settled surface
    /// and an ordinary tick would leave the other surfaces untouched.
    #[must_use]
    pub fn can_replay_volume_capture(&self, id: ViewportId) -> bool {
        self.slot_state(id).is_ok_and(|state| state.surface_bound)
            && self.registry.bound_surfaces_are_clean()
            && self.fusion.as_ref().is_none_or(|view| !view.needs_encode())
    }

    /// The sixteen camera floats last stored for this viewport.
    ///
    /// Registration stores the identity. [`RenderGraph::set_view`] replaces
    /// them. The shader reads the same bytes from group 0 binding 2.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    pub fn camera(&self, id: ViewportId) -> Result<[f32; 16], GraphError> {
        self.slot_state(id).map(|state| state.camera)
    }

    /// The VOI uniform a stack viewport will draw with.
    ///
    /// The rescale follows the viewport's effective route: the recorded
    /// pair while the folded table serves raw integral content, identity
    /// once the texture holds modality values, because the shader's stage 1
    /// then returns its input and a surviving rescale would apply stage 1
    /// twice.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    /// [`GraphError::PassHasNoUniform`] for a pass with no VOI uniform.
    pub fn voi_params(&self, id: ViewportId) -> Result<VoiParams, GraphError> {
        let state = self.slot_state(id)?;
        if !matches!(
            state.pass,
            Pass::Stack(_) | Pass::VolumeRaycast(_) | Pass::Slab(_)
        ) {
            return Err(GraphError::PassHasNoUniform);
        }
        let voi = voi_of(&state.pass);
        Ok(match state.effective {
            EffectiveRoute::PreApplied => voi.with_identity_rescale(),
            EffectiveRoute::Tabled => voi,
        })
    }

    fn slot_state(&self, id: ViewportId) -> Result<&SlotState, GraphError> {
        self.registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .ok_or(GraphError::UnknownViewport)
    }

    /// The atlas texture holding `key`, when a cell is committed.
    ///
    /// F-122. Every resident brick shares its format's atlas. The returned
    /// texture's extent is the atlas, not the brick; [`Self::brick_extent`]
    /// is the brick's true extent.
    pub fn brick_texture(&self, key: &BrickKey) -> Option<&wgpu::Texture> {
        let format = self.residency.cell_format(key)?;
        self.atlas_banks.get(&format).map(|bank| &bank.texture)
    }

    /// The true extent of `key`, which is the extent that was uploaded.
    pub fn brick_extent(&self, key: &BrickKey) -> Option<[u32; 3]> {
        self.brick_extents.get(key).copied()
    }

    /// The atlas cell origin and extent of `key` inside its format bank.
    pub fn brick_atlas_cell(&self, key: &BrickKey) -> Option<([u32; 3], [u32; 3])> {
        let format = self.residency.cell_format(key)?;
        let index = self.residency.cell_index(key)?;
        let bank = self.atlas_banks.get(&format)?;
        Some((bank.cell_origin(index), *self.brick_extents.get(key)?))
    }

    /// The admitted atlas cell capacity for one sample format and level grid.
    ///
    /// This is the budget and device bound the worker uses for its scratch
    /// and binding plan. It configures the bank if it is not yet present, so
    /// a first ray knows the capacity before any upload. The indirection a
    /// row will own for `dims` and `edge` is deducted without being charged,
    /// so an upload admitted at this capacity always leaves room for the
    /// table.
    #[must_use]
    pub fn volume_ray_cell_capacity(
        &mut self,
        ctx: &GpuContext,
        sample: BrickSample,
        dims: [u32; 3],
        edge: u32,
    ) -> u32 {
        let format = AtlasFormat::of_sample(sample);
        let max_dim = ctx.device().limits().max_texture_dimension_3d;
        if self.residency.configure_bank(format, max_dim).is_err() {
            return 0;
        }
        let Some(grid) = indirection_extent(dims, edge) else {
            return 0;
        };
        self.residency
            .max_cells_less(format, indirection_bytes(grid))
    }

    /// The GPU ray residency budget in bytes.
    #[must_use]
    pub fn ray_residency_budget(&self) -> usize {
        self.ray_budget
    }

    /// The current pressure reading of the ray residency budget.
    pub fn ray_residency_pressure(&self) -> ocelli_cache::Pressure {
        self.residency.pressure()
    }

    /// The observable residency counters for a focused receipt.
    pub fn ray_residency_stats(&self) -> ocelli_cache::ResidencyStats {
        self.residency.stats()
    }

    /// A released replay-stamp buffer for the next brick miss, empty when the
    /// pool has none. The worker cuts into it and the upload moves it into
    /// `brick_stamps`, so a miss allocates only when the pool is empty.
    pub fn take_stamp_buffer(&mut self) -> Vec<u8> {
        self.stamp_pool.pop().unwrap_or_default()
    }

    /// Return a buffer the worker took but did not upload, so a refused cut
    /// or a refused upload does not lose the pool's capacity.
    pub fn recycle_stamp_buffer(&mut self, samples: Vec<u8>) {
        self.recycle_stamp(samples);
    }

    fn recycle_stamp(&mut self, samples: Vec<u8>) {
        const POOL_BUFFERS: usize = 8;
        if self.stamp_pool.len() < POOL_BUFFERS {
            self.stamp_pool.push(samples);
        }
    }

    fn remove_stamp(&mut self, key: &BrickKey) {
        self.forget_ray_prefetch(key);
        if let Some(samples) = self.brick_stamps.remove(key) {
            self.recycle_stamp(samples);
        }
    }

    fn forget_ray_prefetch(&mut self, key: &BrickKey) {
        for slot in self.gpu.iter_mut().flatten() {
            slot.ray_prefetch.retain(|candidate| candidate != key);
        }
    }

    /// Register this row's interest in a resident speculative cell.
    /// Returns whether the cell is already resident, even if mandatory.
    pub fn reuse_ray_prefetch(&mut self, row: ViewportId, key: &BrickKey) -> bool {
        let index = usize::try_from(row.0).unwrap_or(usize::MAX);
        if self.residency.is_speculative(key)
            && let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut)
            && !slot.ray_prefetch.contains(key)
        {
            slot.ray_prefetch.push(*key);
        }
        self.residency.is_resident(key)
    }

    /// The atlas format of a resident cell, or `None` when `key` is absent.
    pub fn residency_format(&self, key: &BrickKey) -> Option<AtlasFormat> {
        self.residency.cell_format(key)
    }

    /// Pin one resident candidate for the whole admission. A key that is not
    /// resident yet returns false and is pinned after its own upload.
    pub fn pin_ray_key(&mut self, key: &BrickKey) -> bool {
        self.residency.pin(key)
    }

    /// Release one admission pin.
    pub fn unpin_ray_key(&mut self, key: &BrickKey) {
        self.residency.unpin(key);
    }

    /// Record the accepted bind's reuse and promote the speculative cells it
    /// samples. Called once after `bind_volume_ray` succeeds.
    pub fn note_ray_bind(&mut self, keys: &[BrickKey], hits: u64, misses: u64) {
        for key in keys {
            if self.residency.is_speculative(key) {
                self.forget_ray_prefetch(key);
            }
        }
        self.residency.note_bind(keys, hits, misses);
    }

    /// How many brick cells `volume` holds, bound by a row or retained.
    pub fn volume_brick_textures(&self, volume: VolumeId) -> usize {
        self.residency.volume_resident(volume)
    }

    /// Release a retired source's unbound bricks, including an upload
    /// whose candidate binding refused. Other rows keep their ready keys.
    pub fn release_unused_volume_ray_bricks(&mut self, volume: VolumeId) {
        self.release_unused_ray_bricks(volume, None);
    }

    /// Release unbound cells of a discarded temporal member.
    pub fn release_unused_volume_time_bricks(&mut self, volume: VolumeId, time: u32) {
        for slot in self.gpu.iter_mut().flatten() {
            slot.ray_prefetch
                .retain(|key| key.volume != volume || key.time != time);
        }
        self.release_unused_ray_bricks(volume, Some(time));
    }

    fn release_unused_ray_bricks(&mut self, volume: VolumeId, time: Option<u32>) {
        let mut keys = core::mem::take(&mut self.volume_keys);
        self.residency.keys_of_volume_into(volume, &mut keys);
        for &key in &keys {
            if time.is_some_and(|time| key.time != time)
                || self.key_is_bound(&key)
                || self.key_is_prefetched(&key)
            {
                continue;
            }
            if self.residency.release(&key) {
                self.remove_stamp(&key);
                self.brick_extents.remove(&key);
            }
        }
        self.volume_keys = keys;
    }

    /// Whether any bound ray row holds `key`.
    fn key_is_bound(&self, key: &BrickKey) -> bool {
        self.gpu
            .iter()
            .flatten()
            .filter_map(|slot| slot.ray.as_ref())
            .any(|ray| ray.keys.contains(key))
    }

    fn key_is_prefetched(&self, key: &BrickKey) -> bool {
        self.gpu
            .iter()
            .flatten()
            .any(|slot| slot.ray_prefetch.contains(key))
    }

    /// Evict one unpinned cell of `format` that no row binds, reclaiming
    /// only the one slot a mandatory admission needs. Speculative cells
    /// sort first, then least-recently-used, then `BrickKey`.
    fn evict_one_unbound(&mut self, format: AtlasFormat) -> bool {
        let Some(victim) = self.residency.lru_unpinned_one(format) else {
            return false;
        };
        if self.key_is_bound(&victim) || !self.residency.evict(&victim) {
            return false;
        }
        self.remove_stamp(&victim);
        self.brick_extents.remove(&victim);
        true
    }

    /// Release a row's speculative demand after queue safety. Retain cells
    /// another row still expects to use, and reuse the row's key buffer.
    pub fn release_ray_prefetch(&mut self, row: ViewportId) -> usize {
        self.release_ray_prefetch_except(row, None)
    }

    /// Keep a ready temporal group while the row switches to it.
    pub fn release_ray_prefetch_except(
        &mut self,
        row: ViewportId,
        keep: Option<(VolumeId, u32)>,
    ) -> usize {
        let index = usize::try_from(row.0).unwrap_or(usize::MAX);
        let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) else {
            return 0;
        };
        if slot.ray_prefetch.is_empty() {
            return 0;
        }
        let mut keys = core::mem::take(&mut slot.ray_prefetch);
        let mut released = 0;
        keys.retain(|key| {
            if keep == Some((key.volume, key.time)) {
                return true;
            }
            if self.residency.is_speculative(key)
                && !self.key_is_prefetched(key)
                && self.residency.pinned(key) == 0
                && self.residency.release(key)
            {
                self.remove_stamp(key);
                self.brick_extents.remove(key);
                released += 1;
            }
            false
        });
        if let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) {
            slot.ray_prefetch = keys;
        }
        if released != 0 {
            self.residency.settle();
        }
        released
    }

    /// F-120 and F-122. Settle `volume`'s cells after a ray frame.
    ///
    /// Cells no row binds are released when no row binds the volume at all.
    /// Otherwise they stay while their bank has a free cell, so a camera
    /// change that returns to a seen region uploads nothing again. A bank
    /// with no free cell evicts the least-recently-used unbound cells, in
    /// `BrickKey` order on a use tie, until one slot is free. Retirement
    /// becomes reusable only here, after the frame's queue safety.
    /// Returns how many cells were released or evicted.
    pub fn settle_volume_ray_bricks(&mut self, volume: VolumeId) -> usize {
        let held = self.residency.volume_resident(volume);
        let bound = self
            .gpu
            .iter()
            .flatten()
            .filter_map(|slot| slot.ray.as_ref())
            .any(|ray| ray.keys.iter().any(|key| key.volume == volume));
        if !bound {
            self.release_unused_volume_ray_bricks(volume);
            self.residency.settle();
            return held.saturating_sub(self.residency.volume_resident(volume));
        }
        // A retiring cell is already out of `committed`, so settle will
        // make it reusable. Reclaim exactly one cell only when the bank is
        // full with no pending retirement. The former loop read
        // `free_slots`, which subtracts retiring, so each eviction lowered
        // it again and the loop emptied every unpinned cell.
        for format in AtlasFormat::ALL {
            if !self.residency.volume_has_format(volume, format)
                || self.residency.reusable_slots(format) > 0
            {
                continue;
            }
            self.evict_one_unbound(format);
        }
        self.residency.settle();
        held.saturating_sub(self.residency.volume_resident(volume))
    }

    /// The colour format the pipelines were compiled for.
    ///
    /// A surface whose first renderable format differs from this is refused
    /// rather than drawn with the wrong attachment format.
    pub fn color_format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Create a graph over a live context, compiling its pipelines before it
    /// returns, and register them for device-loss recovery.
    ///
    /// # Errors
    ///
    /// [`GraphError::TierCUnavailable`] when the context reports tier C,
    /// which holds no device under deviation D-07 and so has no graph.
    pub fn new(
        ctx: &mut GpuContext,
        capacity: usize,
        format: wgpu::TextureFormat,
    ) -> Result<Self, GraphError> {
        Self::new_with_budget(ctx, capacity, format, DEFAULT_RAY_RESIDENCY_BYTES)
    }

    /// Create a graph with an explicit GPU ray residency budget.
    ///
    /// The budget is the own-resource ceiling for atlas cells, indirection
    /// tables and the staging and retiring reserves. A focused fixture uses a
    /// smaller number. The product default is
    /// [`DEFAULT_RAY_RESIDENCY_BYTES`].
    ///
    /// # Errors
    ///
    /// [`GraphError::TierCUnavailable`] when the context reports tier C.
    pub fn new_with_budget(
        ctx: &mut GpuContext,
        capacity: usize,
        format: wgpu::TextureFormat,
        budget: usize,
    ) -> Result<Self, GraphError> {
        let tier = ctx.caps().tier;
        if tier == Tier::Cpu {
            return Err(GraphError::TierCUnavailable);
        }
        let compiled = Self::compile(ctx, tier, format);
        let restored = u32::try_from(compiled.pipelines.len()).unwrap_or(0) + 1;
        ctx.register_graph_resources(restored);
        let mut gpu = Vec::new();
        gpu.resize_with(capacity, || None);
        let mut surfaces = Vec::new();
        surfaces.resize_with(capacity, || None);
        let mut frame_textures = Vec::new();
        frame_textures.resize_with(capacity, || None);
        let mut frame_passes = Vec::new();
        frame_passes.resize_with(capacity, || false);
        Ok(Self {
            registry: Registry::new(capacity),
            gpu,
            surfaces,
            volume_surface: None,
            frame_textures,
            frame_passes,
            keys: compiled.keys,
            pipelines: compiled.pipelines,
            #[cfg(not(target_arch = "wasm32"))]
            stack_pipeline_sha256: compiled.stack_pipeline_sha256,
            uniform_layout: compiled.uniform_layout,
            source_layout: compiled.source_layout,
            volume_uniform_layout: compiled.volume_uniform_layout,
            ray_sources: None,
            slab_uniform_layout: compiled.slab_uniform_layout,
            slab_source_layout: compiled.slab_source_layout,
            ortho_overlay_pipeline: compiled.ortho_overlay_pipeline,
            labelmap_layout: compiled.labelmap_layout,
            solid_surface: None,
            ray_budget: budget,
            residency: Residency::new(ResidencyConfig::new(budget)),
            atlas_banks: BTreeMap::new(),
            brick_extents: BTreeMap::new(),
            volume_keys: Vec::with_capacity(16),
            atlas_generation: 1,
            format,
            tier,
            submissions: 0,
            uploads: 0,
            lut_uploads: 0,
            modality_uploads: 0,
            slab_stagings: 0,
            brick_stamps: BTreeMap::new(),
            stamp_pool: Vec::new(),
            brick_uploads: 0,
            fusion: None,
            fusion_surface: None,
            fusion_revision: 0,
            #[cfg(test)]
            test_surface_exemptions: Vec::new(),
        })
    }

    /// Create a volume graph with its opaque surface pipeline installed.
    /// Ordinary stack graphs continue to use [`Self::new`].
    ///
    /// # Errors
    /// Refuses tier C, which has no GPU surface renderer.
    pub fn new_with_solid_surfaces(
        ctx: &mut GpuContext,
        capacity: usize,
        format: wgpu::TextureFormat,
    ) -> Result<Self, GraphError> {
        let mut graph = Self::new(ctx, capacity, format)?;
        graph.install_solid_surface_pipeline(ctx);
        let restored = u32::try_from(graph.pipelines.len()).unwrap_or(0) + 1;
        ctx.register_graph_resources(restored);
        Ok(graph)
    }

    fn install_solid_surface_pipeline(&mut self, ctx: &GpuContext) {
        let pipeline = SolidSurfacePipeline::new(ctx.device(), self.format);
        self.keys.push(CompiledKey {
            key: PipelineKey {
                pass: PassKind::SolidSurface,
                blend: COMPILED_BLEND,
                tier: self.tier,
            },
            family: PipelineFamily::Fragment,
        });
        self.pipelines.push(pipeline.fragment_pipeline());
        self.solid_surface = Some(pipeline);
    }

    fn compile(ctx: &GpuContext, tier: Tier, format: wgpu::TextureFormat) -> CompiledGraph {
        let device = ctx.device();
        // Tier B's compiled module is this fragment text. Tier A compiles the
        // same text. A compute module is not built for either tier.
        let source = tier_b_fragment_module();
        // The stack keeps the VOI uniform at binding 0 and the route uniform
        // and folded table at bindings 1 and 2, which `voi.wgsl` reserves.
        // Colour moves to binding 3 and the camera to binding 4. The ray
        // keeps the VOI uniform at binding 0, the route at 1, its table at
        // 2, ray params at binding 3, the 256-entry opacity table at
        // binding 4, the shade weights at binding 5 and the clip planes at
        // binding 6, then the orthographic ray grid at binding 7.
        //
        // `textureLoad` has no sampler. A non-filterable float binding accepts
        // the stored float formats and `Rgba8Unorm`.
        let stack_bindings: [&[_]; 2] = [&STACK_UNIFORM_BINDINGS, &STACK_SOURCE_BINDINGS];
        let stack_immediate_size = STACK_IMMEDIATE_SIZE;
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocelli graph uniform"),
            entries: stack_bindings[0],
        });
        let volume_uniform_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ocelli volume ray uniform"),
                entries: &[
                    graph_uniform_binding(0),
                    graph_uniform_binding(1),
                    graph_float_binding(2),
                    graph_uniform_binding(3),
                    graph_uniform_binding(4),
                    graph_uniform_binding(5),
                    graph_uniform_binding(6),
                    graph_uniform_binding(7),
                    graph_uniform_binding(8),
                ],
            });
        let source_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocelli graph source"),
            entries: stack_bindings[1],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ocelli render graph"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&source_layout)],
            immediate_size: stack_immediate_size,
        });
        let stack_key = CompiledKey {
            key: PipelineKey {
                pass: PassKind::Stack,
                blend: COMPILED_BLEND,
                tier,
            },
            family: PipelineFamily::Fragment,
        };
        let constants = [unorm8_constant(format)];
        let stack_settings = FragmentSettings::new(format, &constants, STACK_BLEND);
        #[cfg(not(target_arch = "wasm32"))]
        let stack_pipeline_sha256 = stack_pipeline_sha256(
            &source,
            &stack_settings,
            stack_bindings,
            stack_immediate_size,
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ocelli render graph"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline =
            stack_settings.compile(device, &layout, &module, "ocelli render graph composite");
        let slab_source = slab::slab_module();
        let slab_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ocelli slab"),
            source: wgpu::ShaderSource::Wgsl(slab_source.into()),
        });
        let slab_uniform_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ocelli slab uniform"),
                // Binding 4 is the slot's camera buffer, the same uniform the
                // stack pass reads, so the slab fragment maps its position
                // through the fitted view. There is no binding 3, because the
                // slab module carries no colour table.
                entries: &[
                    graph_uniform_binding(0),
                    graph_uniform_binding(1),
                    graph_float_binding(2),
                    graph_uniform_binding(4),
                ],
            });
        let slab_value = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D3,
                multisampled: false,
            },
            count: None,
        };
        let slab_source_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ocelli slab source"),
                entries: &[slab_value, graph_float_binding(1)],
            });
        let slab_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ocelli slab"),
            bind_group_layouts: &[Some(&slab_uniform_layout), Some(&slab_source_layout)],
            immediate_size: 0,
        });
        let mut keys = vec![stack_key];
        let mut pipelines = vec![pipeline];
        for (key, code) in slab::slab_compile_list(tier) {
            let label = match key.blend {
                BlendMode::Composite => "ocelli slab composite",
                BlendMode::Mip => "ocelli slab mip",
                BlendMode::MinIp => "ocelli slab minip",
                BlendMode::Average => "ocelli slab average",
                BlendMode::LabelmapEdgeProjection => "ocelli slab labelmap",
            };
            let constants = [("slab_blend", f64::from(code)), unorm8_constant(format)];
            keys.push(CompiledKey {
                key,
                family: PipelineFamily::Fragment,
            });
            pipelines.push(fragment_pipeline(
                device,
                &slab_layout,
                &slab_module,
                format,
                label,
                &constants,
                None,
            ));
        }
        let labelmap_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocelli labelmap"),
            entries: &[graph_float_binding(0)],
        });
        let labelmap_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ocelli labelmap"),
                bind_group_layouts: &[Some(&labelmap_layout)],
                immediate_size: 0,
            });
        let labelmap_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ocelli labelmap"),
            source: wgpu::ShaderSource::Wgsl(crate::labelmap::LABELMAP_WGSL.into()),
        });
        keys.push(CompiledKey {
            key: PipelineKey {
                pass: PassKind::SegOverlay,
                blend: COMPILED_BLEND,
                tier,
            },
            family: PipelineFamily::Fragment,
        });
        pipelines.push(fragment_pipeline(
            device,
            &labelmap_pipeline_layout,
            &labelmap_module,
            format,
            "ocelli labelmap composite",
            &[],
            None,
        ));
        // The edge key is a second pipeline on the same copy shader.
        // The presented bytes are already outline-only. Slab, volume and
        // stack do not receive this key, so they cannot alias composite.
        keys.push(CompiledKey {
            key: PipelineKey {
                pass: PassKind::SegOverlay,
                blend: BlendMode::LabelmapEdgeProjection,
                tier,
            },
            family: PipelineFamily::Fragment,
        });
        pipelines.push(fragment_pipeline(
            device,
            &labelmap_pipeline_layout,
            &labelmap_module,
            format,
            "ocelli labelmap edge",
            &[],
            None,
        ));
        let ortho_overlay_pipeline = if matches!(
            format,
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
        ) {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ocelli orthographic overlay"),
                bind_group_layouts: &[Some(&uniform_layout), Some(&labelmap_layout)],
                immediate_size: 0,
            });
            let source = [CAMERA_WGSL, ORTHO_OVERLAY_WGSL].concat();
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("ocelli orthographic overlay"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            Some(fragment_pipeline(
                device,
                &layout,
                &shader,
                format,
                "ocelli orthographic overlay",
                &[],
                Some(wgpu::BlendState::ALPHA_BLENDING),
            ))
        } else {
            None
        };
        CompiledGraph {
            #[cfg(not(target_arch = "wasm32"))]
            stack_pipeline_sha256,
            uniform_layout,
            source_layout,
            volume_uniform_layout,
            slab_uniform_layout,
            slab_source_layout,
            ortho_overlay_pipeline,
            labelmap_layout,
            keys,
            pipelines,
        }
    }

    /// Identity of the requested stack fragment compile for this graph's
    /// target format, with the WGSL and descriptor framed together.
    ///
    /// The descriptor identifies compile inputs. Adapter translation,
    /// presentation state and output pixels are separate evidence. The
    /// native oracle records this ID beside its offscreen readback.
    #[must_use]
    #[cfg(not(target_arch = "wasm32"))]
    pub fn stack_pipeline_sha256(&self) -> &str {
        &self.stack_pipeline_sha256
    }

    fn pipeline(&self, key: &PipelineKey, family: PipelineFamily) -> Option<&wgpu::RenderPipeline> {
        pipeline_index(&self.keys, key, family).and_then(|index| self.pipelines.get(index))
    }

    /// F-122. Compile the volume-only ray pipelines on the first bind.
    ///
    /// The render worker never binds a volume ray. Compiling these in
    /// [`Self::compile`] would link the ray shader text and its Naga module
    /// into the shipping render module for a pass it cannot reach. The
    /// volume worker's first bind pays the compile once, and every later
    /// bind reuses the cached pair.
    fn ensure_ray_pipelines(&mut self, ctx: &GpuContext) {
        if self.ray_sources.is_some() {
            return;
        }
        let compiled = [false, true].map(|signed| {
            RayPipeline::compile(
                ctx.device(),
                &self.volume_uniform_layout,
                self.format,
                signed,
            )
        });
        self.keys.push(CompiledKey {
            key: PipelineKey {
                pass: PassKind::VolumeRaycast,
                blend: COMPILED_BLEND,
                tier: self.tier,
            },
            family: PipelineFamily::Fragment,
        });
        self.pipelines.push(compiled[0].pipeline.clone());
        self.ray_sources = Some(compiled);
    }

    /// Register a viewport rendering `pass` into `target` from `source`.
    ///
    /// Its uniform buffer and bind groups are created here, at registration,
    /// and never inside a frame. It starts fully dirty. The `route`
    /// declaration is checked here: a `Tabled` declaration on a pass that
    /// stages its own samples or composes no VOI text, or a container
    /// outside the accepted union, is refused and nothing is registered.
    ///
    /// # Errors
    ///
    /// [`GraphError::CapacityExhausted`] beyond the capacity fixed at
    /// creation, changing no existing slot. [`GraphError::RouteInvalid`]
    /// for a refused route declaration.
    pub fn register(
        &mut self,
        ctx: &GpuContext,
        target: wgpu::TextureView,
        source: wgpu::TextureView,
        pass: Pass,
        route: StoredRoute,
    ) -> Result<ViewportId, GraphError> {
        if matches!(pass, Pass::SolidSurface) {
            if self.solid_surface.is_none() {
                return Err(GraphError::SolidSurfaceUnavailable);
            }
            if self.registry.states.iter().all(Option::is_some) {
                return Err(GraphError::CapacityExhausted);
            }
        }
        route_decision(&pass, route).map_err(|_| GraphError::RouteInvalid)?;
        let voi = voi_of(&pass);
        // The slot is created before the registry is occupied, so a failed
        // creation leaves no half state: no id is issued and no state exists.
        let slot = self
            .create_gpu_slot(
                ctx,
                target,
                source,
                (voi, IDENTITY_CAMERA, 1.0, Interpolation::Nearest),
                None,
                None,
                route,
                // No adapter is available to a caller-view registration, so
                // the table uses the preferred stored format.
                STORED_FORMAT,
                matches!(pass, Pass::VolumeRaycast(_)),
            )
            .map_err(|_| GraphError::RouteInvalid)?;
        let id = self.registry.register(pass, route)?;
        if let Some(held) = self
            .gpu
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
        {
            *held = Some(slot);
        }
        Ok(id)
    }

    /// Register `pass` into `target` and create its stored-sample texture.
    ///
    /// The texture is created here, at registration.
    /// `selected_stored_format` asks the adapter for `R32Float`, then
    /// `Rg32Float`, then `Rgba32Float`. `R32Float` is used on every tier when
    /// it can be sampled and written. Tier B may use the next float format
    /// when `R32Float` cannot, because `textureLoad` still returns the stored
    /// value as `f32`. Tier A does not substitute. `Rgba8Unorm` is never
    /// chosen. The slot starts fully dirty. Nothing is copied yet, so
    /// [`RenderGraph::uploads`] stays put. The `route` declaration is checked
    /// before anything is created.
    ///
    /// # Errors
    ///
    /// [`UploadError::FormatUnavailable`] when the format cannot be sampled
    /// and written. [`UploadError::EmptyExtent`] when an axis is zero.
    /// [`UploadError::ExtentUnavailable`] when an axis is longer than the
    /// device `max_texture_dimension_2d`. [`UploadError::ExtentOverflow`]
    /// when the extent does not fit the copy. [`UploadError::RouteInvalid`]
    /// for a refused route declaration. Nothing is registered in those
    /// cases. [`UploadError::CapacityExhausted`] beyond the capacity fixed at
    /// creation, changing no existing slot.
    // The route is the plan's final parameter and the rest are the existing
    // registration shape, so the width is the API, not an accident.
    #[allow(clippy::too_many_arguments)]
    pub fn register_stored(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        target: wgpu::TextureView,
        width: u32,
        height: u32,
        pass: Pass,
        route: StoredRoute,
    ) -> Result<ViewportId, UploadError> {
        if matches!(pass, Pass::SolidSurface) {
            return Err(UploadError::RouteInvalid);
        }
        route_decision(&pass, route).map_err(|_| UploadError::RouteInvalid)?;
        let format = selected_stored_format(adapter.wgpu_adapter(), self.tier)?;
        let upload = Upload::from_extent(
            width,
            height,
            ctx.device().limits().max_texture_dimension_2d,
        )?;
        let voi = voi_of(&pass);
        let texture = create_stored_texture(ctx.device(), upload, format);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let stored = StoredTexture {
            texture,
            width: upload.width(),
            height: upload.height(),
            format,
        };
        // The slot is created before the registry is occupied, so a failed
        // creation leaves no half state: no id is issued and no state exists.
        let slot = self
            .create_gpu_slot(
                ctx,
                target,
                view,
                (voi, IDENTITY_CAMERA, 1.0, Interpolation::Nearest),
                Some(stored),
                None,
                route,
                // The table, real or stand-in, uses the format the
                // adapter's own selection chose.
                format,
                matches!(pass, Pass::VolumeRaycast(_)),
            )
            .map_err(|_| UploadError::RouteInvalid)?;
        let id = self
            .registry
            .register(pass, route)
            .map_err(|_| UploadError::CapacityExhausted)?;
        if let Some(state) = self.registry.state_mut(id) {
            state.stored = Some(upload);
            state.stored_format = Some(format);
            // The texture was created here and nothing is copied yet, so
            // the row holds no upload, S4's ruling, and no plane: the
            // identity clears with the upload, D2's pass 10 ruling.
            state.stored_uploaded = false;
            state.held_plane = None;
            state.held_slab = None;
            if matches!(route, StoredRoute::Tabled { .. }) {
                state.table_format = Some(format);
            }
        }
        if let Some(held) = self
            .gpu
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
        {
            *held = Some(slot);
        }
        Ok(id)
    }

    // The arguments are the recorded state a slot is built from, the same
    // values the registry keeps, so a rebuild after device loss can supply
    // them again without reading live state.
    #[allow(clippy::too_many_arguments)]
    fn create_gpu_slot(
        &self,
        ctx: &GpuContext,
        target: wgpu::TextureView,
        source: wgpu::TextureView,
        uniforms: (VoiParams, [f32; 16], f64, Interpolation),
        stored: Option<StoredTexture>,
        colour: Option<HeldColour>,
        route: StoredRoute,
        table_format: wgpu::TextureFormat,
        is_ray: bool,
    ) -> Result<GpuSlot, RouteError> {
        let (voi, camera, dpr, mode) = uniforms;
        let effective = match route {
            StoredRoute::Tabled { .. } => EffectiveRoute::Tabled,
            StoredRoute::PreApplied => EffectiveRoute::PreApplied,
        };
        // The uniform a pre-applied viewport draws with carries identity,
        // because its texture already holds modality values. A surviving
        // rescale would apply stage 1 twice.
        let written = match effective {
            EffectiveRoute::PreApplied => voi.with_identity_rescale(),
            EffectiveRoute::Tabled => voi,
        };
        let uploaded = device_camera(camera, dpr, mode);
        let device = ctx.device();
        // A table wider than this device is not a texture. Selection already
        // refused it. Restore keeps the unbound path rather than creating one.
        let colour = colour.filter(|held| {
            colour_width(&held.bytes, device.limits().max_texture_dimension_2d).is_some()
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli graph voi"),
            contents: bytemuck::bytes_of(&written),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let (route_uniform, modality_table) =
            create_route_state(device, ctx.queue(), route, voi, table_format)?;
        let modality_table_view =
            modality_table.create_view(&wgpu::TextureViewDescriptor::default());
        let params = colour
            .as_ref()
            .map(|held| held.params)
            .unwrap_or(ColourParams::NONE);
        let colour_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli graph colour"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli graph camera"),
            contents: bytemuck::bytes_of(&uploaded),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let colour_texture = colour_texture_for(device, ctx.queue(), colour.as_ref());
        let colour_view = colour_texture.create_view(&wgpu::TextureViewDescriptor::default());
        // The presence mask covers the stored texture's extent. A
        // caller-owned view has no stored texture, so its stand-in covers
        // the extent of the texture the view is of, and is all-present.
        let (mask_width, mask_height) = match &stored {
            Some(stored) => (stored.width, stored.height),
            None => (source.texture().width(), source.texture().height()),
        };
        let mask = create_presence_mask(device, ctx.queue(), mask_width, mask_height)
            // The extent was just accepted by `create_texture`, so the only
            // failure is the row-padding arithmetic, which an accepted
            // extent cannot overflow. `RouteError` has no variant for a mask
            // extent, so this one is a stand-in that every caller erases
            // into its own route error.
            .map_err(|_| RouteError::RangeOutside)?;
        let mask_view = mask.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_uniform = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ocelli graph voi"),
            layout: &self.uniform_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: route_uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&modality_table_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: colour_uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: camera_buffer.as_entire_binding(),
                },
            ],
        });
        let bind_source = self.bind_source_group(device, &source, &colour_view, &mask_view);
        Ok(GpuSlot {
            target,
            source,
            mask,
            mask_view,
            // `create_presence_mask` writes the all-present mask.
            mask_all_present: true,
            uniform,
            route_uniform,
            modality_table,
            modality_table_view,
            table_format,
            colour_uniform,
            camera: camera_buffer,
            colour_texture,
            bind_uniform,
            bind_source,
            stored,
            ray: None,
            ray_capacity: None,
            ray_time_hold: Vec::new(),
            // A row can never hold more speculative keys than the graph can
            // admit cells in its smallest format.
            ray_prefetch: if is_ray {
                Vec::with_capacity(self.ray_budget / AtlasFormat::U16.cell_bytes())
            } else {
                Vec::new()
            },
            slab: None,
            ortho_overlay: None,
            ortho_volume_overlay: None,
            labelmap: None,
            solid_surface: None,
        })
    }

    fn bind_source_group(
        &self,
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        colour: &wgpu::TextureView,
        mask: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ocelli graph source"),
            layout: &self.source_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(colour),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(mask),
                },
            ],
        })
    }

    /// Release a viewport, clearing its slot for re-registration.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued, or
    /// one already released.
    pub fn remove(&mut self, id: ViewportId) -> Result<(), GraphError> {
        if !self.registry.remove(id) {
            return Err(GraphError::UnknownViewport);
        }
        self.clear_fusion_viewport(id);
        self.release_ray_prefetch(id);
        self.finish_volume_time_transition(id);
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if let Some(volume_surface) = &mut self.volume_surface {
            volume_surface.remove_row(id);
        }
        // The frame texture borrows the surface, so it goes first.
        if let Some(held) = self.frame_textures.get_mut(index) {
            *held = None;
        }
        if let Some(held) = self.surfaces.get_mut(index) {
            *held = None;
        }
        if let Some(slot) = self.gpu.get_mut(index) {
            if let Some(ray) = slot.as_ref().and_then(|slot| slot.ray.as_ref()) {
                let keys = ray.keys.clone();
                let row = ray.row;
                for key in &keys {
                    self.residency.unpin(key);
                }
                self.residency.release_indirection(row);
            }
            *slot = None;
        }
        Ok(())
    }

    /// Bind `surface` to a registered viewport.
    ///
    /// `tick` acquires that surface's current texture as the colour attachment
    /// and presents it after the frame's single submit. The view is not stored
    /// on the slot and is not installed through [`RenderGraph::rebind`]: a
    /// surface texture is only valid until it is presented, and `rebind` on a
    /// viewport that owns stored samples returns
    /// [`GraphError::StoredNeedsRebind`] before it would keep a view. A
    /// viewport with no surface keeps the caller-supplied view from F-038.
    /// This does not increment [`RenderGraph::uploads`].
    ///
    /// The caller configures `surface` before this, at `extent`. `tick` calls
    /// `get_current_texture`, which panics on a surface that was never
    /// configured.
    ///
    /// A bound viewport draws into the texture it acquires, so the graph
    /// groups it with no other viewport: no viewport sharing its registered
    /// view is marked or held back by its staleness, and its staleness
    /// decides only whether it draws. The first pass into the acquired
    /// texture clears it, because an acquired texture's contents are
    /// undefined.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    pub fn bind_surface(
        &mut self,
        id: ViewportId,
        surface: wgpu::Surface<'static>,
        extent: (u32, u32),
    ) -> Result<(), GraphError> {
        if self.volume_surface.is_some() {
            return Err(GraphError::SurfaceAlreadyBound);
        }
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if self
            .registry
            .states
            .get(index)
            .and_then(Option::as_ref)
            .is_none()
        {
            return Err(GraphError::UnknownViewport);
        }
        if let Some(held) = self.frame_textures.get_mut(index) {
            *held = None;
        }
        let Some(slot) = self.surfaces.get_mut(index) else {
            return Err(GraphError::UnknownViewport);
        };
        *slot = Some(AttachedSurface {
            surface,
            width: extent.0,
            height: extent.1,
        });
        if let Some(state) = self.registry.state_mut(id) {
            state.dirty.camera = true;
            state.surface_bound = true;
        }
        Ok(())
    }

    /// Bind the private WebGL2 surface, previously configured at 1 by 1.
    ///
    /// # Errors
    ///
    /// A surface is already bound to this graph.
    pub fn bind_volume_surface(
        &mut self,
        ctx: &GpuContext,
        surface: wgpu::Surface<'static>,
    ) -> Result<(), GraphError> {
        if self.volume_surface.is_some() || self.surfaces.iter().any(Option::is_some) {
            return Err(GraphError::SurfaceAlreadyBound);
        }
        self.volume_surface = Some(VolumeSurface::new(
            ctx,
            surface,
            self.format,
            self.surfaces.len(),
        ));
        Ok(())
    }

    /// Attach or resize one cell on the shared WebGL2 surface. A reattach
    /// returns its presentation to the plane row.
    ///
    /// # Errors
    ///
    /// A missing row or surface, or an extent the shared surface cannot hold.
    pub fn configure_volume_cell(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        cell: usize,
        row: ViewportId,
        extent: (u32, u32),
    ) -> Result<(), SurfaceError> {
        let state = self
            .registry
            .state_mut(row)
            .ok_or(SurfaceError::NotAttached)?;
        let surface = self
            .volume_surface
            .as_mut()
            .ok_or(SurfaceError::NotAttached)?;
        let old_row = surface.row(cell);
        surface.update(ctx, adapter, cell, row, extent)?;
        state.surface_bound = true;
        state.dirty.camera = true;
        if let Some(old_row) = old_row.filter(|old| *old != row)
            && let Some(old) = self.registry.state_mut(old_row)
        {
            old.surface_bound = false;
        }
        Ok(())
    }

    /// Rectangle drawn by a cell in the most recent submitted shared frame.
    /// Read this in the worker's presentation task after a successful tick.
    #[must_use]
    pub fn volume_cell_frame(&self, cell: usize) -> Option<[u32; 4]> {
        let rect = self
            .volume_surface
            .as_ref()?
            .rect(cell, &self.frame_passes)?;
        Some([rect.x, rect.y, rect.width, rect.height])
    }

    /// Keep submitted shared-surface rows eligible to draw when copying the
    /// private frame to the visible canvases failed. A repeated camera must
    /// publish that frame before it can report success.
    pub fn retry_volume_publication(&mut self) {
        if self.volume_surface.is_none() {
            return;
        }
        for (state, &drew) in self.registry.states.iter_mut().zip(&self.frame_passes) {
            if let Some(state) = state.as_mut().filter(|state| drew && state.surface_bound) {
                state.dirty.camera = true;
            }
        }
    }

    /// Reconfigure a bound surface to `extent` and drop its previous texture.
    ///
    /// The held frame texture is dropped before `configure`, because wgpu
    /// panics when a surface texture from this surface is still alive.
    /// [`RenderGraph::rebind`] and [`RenderGraph::rebind_stored`] are not
    /// called, so a stored-sample texture stays where it is and
    /// [`RenderGraph::uploads`] does not change. The next tick draws the new
    /// extent because the camera flag is set here.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::NotAttached`] when this viewport has no surface.
    /// [`SurfaceError::FormatDiffers`] when the format the surface would use
    /// is not the format the graph was compiled for, in which case the
    /// previous configuration is left in place. The other [`SurfaceError`]
    /// variants are those [`GpuContext::configure_viewport`] returns.
    pub fn reconfigure_surface(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        extent: (u32, u32),
    ) -> Result<(), SurfaceError> {
        if let Some(surface) = &self.volume_surface {
            let cell = surface.cell_index(id).ok_or(SurfaceError::NotAttached)?;
            return self.configure_volume_cell(ctx, adapter, cell, id, extent);
        }
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if let Some(held) = self.frame_textures.get_mut(index) {
            *held = None;
        }
        let attached = self
            .surfaces
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(SurfaceError::NotAttached)?;
        let capabilities = attached.surface.get_capabilities(adapter.wgpu_adapter());
        let format = first_render_attachment(&capabilities.formats, |format| {
            adapter
                .wgpu_adapter()
                .get_texture_format_features(format)
                .allowed_usages
        })
        .ok_or(SurfaceError::NoRenderAttachment)?;
        if format != self.format {
            return Err(SurfaceError::FormatDiffers);
        }
        ctx.configure_viewport(&attached.surface, adapter, extent)?;
        if let Some(Some(attached)) = self.surfaces.get_mut(index) {
            attached.width = extent.0;
            attached.height = extent.1;
        }
        if let Some(state) = self.registry.state_mut(id) {
            state.dirty.camera = true;
        }
        Ok(())
    }

    /// Move a viewport's one bound surface to another viewport.
    ///
    /// Each cell of an MPR layout holds one canvas, and F-253 gives each
    /// cell a second render row, so the cell's one surface moves between
    /// its plane row and its slab row. This drops `from`'s held frame
    /// texture, moves the attached surface, sets both rows'
    /// `surface_bound` and marks `to` camera dirty, with no upload and no
    /// reconfigure. The flag, frame texture and dirt transition is one
    /// private helper over the registry, `surface_handover_state`, so an
    /// in-crate row can drive the same transition through the fixture seam
    /// `place_surface_bound_for_fixture`, which a native test needs because
    /// it cannot hold a surface.
    ///
    /// The bound state the handover reads is the registry flag
    /// `bind_surface` writes beside the object it stores, and the graph's
    /// own transitions keep the two together, so the refusals read the
    /// flag.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for a `from` or a `to` this graph
    /// never issued. [`GraphError::SurfaceNotAttached`] for a `from` with
    /// no attached surface. [`GraphError::SurfaceAlreadyBound`] for a `to`
    /// that already holds a surface, so a second surface is never bound to
    /// one canvas. Each refusal changes nothing.
    pub fn move_surface(&mut self, from: ViewportId, to: ViewportId) -> Result<(), GraphError> {
        let from_index = usize::try_from(from.0).unwrap_or(usize::MAX);
        let to_index = usize::try_from(to.0).unwrap_or(usize::MAX);
        let bound = |index: usize| {
            self.registry
                .states
                .get(index)
                .and_then(Option::as_ref)
                .map(|state| state.surface_bound)
        };
        let (Some(from_bound), Some(to_bound)) = (bound(from_index), bound(to_index)) else {
            return Err(GraphError::UnknownViewport);
        };
        if !from_bound {
            return Err(GraphError::SurfaceNotAttached);
        }
        if to_bound {
            return Err(GraphError::SurfaceAlreadyBound);
        }
        if let Some(volume_surface) = &mut self.volume_surface {
            volume_surface.move_row(from, to);
        }
        let moved = self.surfaces.get_mut(from_index).and_then(Option::take);
        if let Some(slot) = self.surfaces.get_mut(to_index) {
            *slot = moved;
        }
        self.surface_handover_state(from_index, to_index);
        Ok(())
    }

    /// The registry half of [`RenderGraph::move_surface`]: the flag, frame
    /// texture and dirt transition, over the registry alone.
    ///
    /// [`RenderGraph::move_surface`] calls this beside the attached
    /// surface's move. An in-crate row drives the same transition through
    /// the fixture seam, which is why the registry state alone is one
    /// helper and the object move is not part of it.
    fn surface_handover_state(&mut self, from_index: usize, to_index: usize) {
        // The frame texture borrows the surface, so it goes first, and a
        // texture acquired from `from` is not valid for `to`'s next frame.
        if let Some(held) = self.frame_textures.get_mut(from_index) {
            *held = None;
        }
        if let Some(Some(state)) = self.registry.states.get_mut(from_index) {
            state.surface_bound = false;
        }
        if let Some(Some(state)) = self.registry.states.get_mut(to_index) {
            state.surface_bound = true;
            state.dirty.camera = true;
        }
        self.transfer_fixture_exemption(from_index, to_index);
    }

    /// The fixture exemption follows the move: a seam-placed `from` was the
    /// sanctioned flag without an object, and after the handover it is `to`
    /// that is bound with no object, so the grouping assert exempts `to`
    /// and stops exempting `from`, whose flag and object agree again. An
    /// index the seam never placed transfers nothing.
    #[cfg(test)]
    fn transfer_fixture_exemption(&mut self, from_index: usize, to_index: usize) {
        if self.test_surface_exemptions.contains(&from_index) {
            self.test_surface_exemptions
                .retain(|index| *index != from_index);
            self.test_surface_exemptions.push(to_index);
        }
    }

    /// No fixture seam exists outside a test build, so nothing transfers.
    #[cfg(not(test))]
    fn transfer_fixture_exemption(&mut self, _from_index: usize, _to_index: usize) {}

    /// Rebind a viewport's GPU objects after a device rebuild.
    ///
    /// `install_recovered` drops every per-viewport object the dead device
    /// owned. The caller re-supplies the target and source views on the new
    /// device, and this recreates the uniform buffer and bind groups from
    /// the pass the registry still holds. The fresh view is by contract
    /// content staged with the recorded chain, so the effective route is
    /// reset to the declaration, the content-stale flag is reset and the
    /// slot is marked fully dirty: the tick skips a slot with no dirty
    /// bits, and a stale frame already cleared them.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an unregistered id.
    /// [`GraphError::StoredNeedsRebind`] when the viewport owns a stored
    /// texture, which [`RenderGraph::rebind_stored`] recreates.
    pub fn rebind(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        target: wgpu::TextureView,
        source: wgpu::TextureView,
    ) -> Result<(), GraphError> {
        let (voi, camera, dpr, interpolation, colour, route, is_ray) = {
            let state = self
                .registry
                .states
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref)
                .ok_or(GraphError::UnknownViewport)?;
            if state.stored.is_some() {
                return Err(GraphError::StoredNeedsRebind);
            }
            (
                voi_of(&state.pass),
                state.camera,
                state.dpr,
                state.interpolation,
                state.colour.clone(),
                state.route,
                matches!(state.pass, Pass::VolumeRaycast(_)),
            )
        };
        if let Some(state) = self.registry.state_mut(id) {
            state.effective = match route {
                StoredRoute::Tabled { .. } => EffectiveRoute::Tabled,
                StoredRoute::PreApplied => EffectiveRoute::PreApplied,
            };
            state.content = match route {
                StoredRoute::Tabled { .. } => ContentKind::RawIntegral,
                StoredRoute::PreApplied => ContentKind::PreApplied,
            };
            state.content_stale = false;
            state.dirty = Dirty::full();
            // The slot below is recreated, so any slab binding it staged
            // was dropped with the old one: the accessor never names a
            // slab the slot does not hold.
            state.held_slab = None;
        }
        let slot = self
            .create_gpu_slot(
                ctx,
                target,
                source,
                (voi, camera, dpr, interpolation),
                None,
                colour,
                route,
                // No adapter is available to a caller-view rebind, so the
                // table uses the preferred stored format.
                STORED_FORMAT,
                is_ray,
            )
            .map_err(|_| GraphError::RouteInvalid)?;
        if let Some(held) = self
            .gpu
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
        {
            *held = Some(slot);
        }
        Ok(())
    }

    /// Recreate the stored texture after a device rebuild.
    ///
    /// `install_recovered` dropped the texture with the rest of the slot. This
    /// creates it again at the extent registration recorded and does not
    /// increment [`RenderGraph::uploads`] or [`RenderGraph::lut_uploads`].
    /// A colour table the registry still holds is written again here. The
    /// caller then uploads samples. The route state is restored from the
    /// registry, the effective route resets to the declaration, the content
    /// and stale flags clear, the table rebuilds from the pass's rescale,
    /// and the slot is marked fully dirty.
    ///
    /// # Errors
    ///
    /// [`UploadError::UnknownViewport`] for an id this graph never issued.
    /// [`UploadError::NotStored`] when the viewport has no owned texture.
    /// [`UploadError::FormatUnavailable`] when the format chosen at
    /// registration can no longer be sampled or written, in which case the
    /// slot stays empty. The check is that remembered format, not a fresh
    /// search. [`UploadError::ExtentUnavailable`] when a recorded axis is
    /// longer than this device's `max_texture_dimension_2d`. The texture is
    /// not created and the slot stays empty.
    pub fn rebind_stored(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        target: wgpu::TextureView,
    ) -> Result<(), UploadError> {
        let (upload, voi, camera, dpr, interpolation, format, colour, route, table_format, is_ray) = {
            let state = self
                .registry
                .states
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref)
                .ok_or(UploadError::UnknownViewport)?;
            let upload = state.stored.ok_or(UploadError::NotStored)?;
            let format = state.stored_format.ok_or(UploadError::FormatUnavailable)?;
            (
                upload,
                voi_of(&state.pass),
                state.camera,
                state.dpr,
                state.interpolation,
                format,
                state.colour.clone(),
                state.route,
                state.table_format,
                matches!(state.pass, Pass::VolumeRaycast(_)),
            )
        };
        let features = adapter.wgpu_adapter().get_texture_format_features(format);
        if !binding_available(features) {
            return Err(UploadError::FormatUnavailable);
        }
        let upload = Upload::from_extent(
            upload.width(),
            upload.height(),
            ctx.device().limits().max_texture_dimension_2d,
        )?;
        let texture = create_stored_texture(ctx.device(), upload, format);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let stored = StoredTexture {
            texture,
            width: upload.width(),
            height: upload.height(),
            format,
        };
        if let Some(state) = self.registry.state_mut(id) {
            state.effective = match route {
                StoredRoute::Tabled { .. } => EffectiveRoute::Tabled,
                StoredRoute::PreApplied => EffectiveRoute::PreApplied,
            };
            state.content = match route {
                StoredRoute::Tabled { .. } => ContentKind::RawIntegral,
                StoredRoute::PreApplied => ContentKind::PreApplied,
            };
            state.content_stale = false;
            state.dirty = Dirty::full();
            // The texture was recreated zero-initialised, so the row holds
            // no upload again, S4's ruling: the caller uploads before the
            // tick schedules the row. The plane identity clears with the
            // upload, D2's pass 10 ruling: the accessor never names a
            // plane the zeroed texture does not hold. The slot was
            // recreated too, so no slab identity survives it.
            state.stored_uploaded = false;
            state.held_plane = None;
            state.held_slab = None;
        }
        let slot = self
            .create_gpu_slot(
                ctx,
                target,
                view,
                (voi, camera, dpr, interpolation),
                Some(stored),
                colour,
                route,
                // The remembered table format for a tabled route, and the
                // remembered stored format for a pre-applied one, whose
                // stand-in follows the same selection.
                table_format.unwrap_or(format),
                is_ray,
            )
            .map_err(|_| UploadError::RouteInvalid)?;
        if let Some(held) = self
            .gpu
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
        {
            *held = Some(slot);
        }
        Ok(())
    }

    /// Mark sources dirty on a registered viewport.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    pub fn mark_dirty(&mut self, id: ViewportId, dirty: Dirty) -> Result<(), GraphError> {
        if dirty.voi {
            return Err(GraphError::VoiViaMarkDirty);
        }
        let state = self
            .registry
            .state_mut(id)
            .ok_or(GraphError::UnknownViewport)?;
        state.dirty.camera |= dirty.camera;
        state.dirty.slice |= dirty.slice;
        state.dirty.segmentation |= dirty.segmentation;
        state.dirty.data |= dirty.data;
        Ok(())
    }

    /// Write a resolved chain's thirty-two uniform bytes and mark VOI dirty.
    ///
    /// This is the only route that sets the VOI flag, so a window change
    /// cannot update bytes without scheduling the frame that shows it.
    /// It does not increment [`RenderGraph::uploads`],
    /// [`RenderGraph::lut_uploads`] or [`RenderGraph::brick_uploads`], and
    /// it does not write the stored texture, the colour table or a brick.
    /// A rescale change on a declared-`Tabled` viewport rebuilds the folded
    /// table in place once and increments [`RenderGraph::modality_uploads`],
    /// whatever the effective route is, because the table must hold the
    /// recorded pair's values when an integral upload flips back to it.
    /// When the content is currently pre-applied that rebuild marks it
    /// stale: its staged bytes were computed with the old pair, and the
    /// written VOI uniform carries identity until a pre-apply or a rebind
    /// replaces them. On a declared-`PreApplied` viewport a rescale change
    /// records the chain and marks the content stale, because the raw
    /// samples are gone and the next pre-apply reads the recorded pair.
    /// The uniform's rescale follows the effective route: the real pair
    /// while the table serves, identity while the texture holds modality
    /// values. The stale content feeds the frame's shared-target rule: on
    /// every tick that reaches the frame's encode while the staleness
    /// lasts, the graph marks every viewport rendering into the same target
    /// dirty, the first pass encoded into the target clears it, and the
    /// stale viewport's own pass draws nothing.
    ///
    /// Validation runs state first and the chain last, so the answer names
    /// the first thing that is wrong in the order a caller can act on it.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    /// [`GraphError::PassHasNoUniform`] for a registered pass with no
    /// uniform. [`GraphError::ViewportNotRebound`] for a stack viewport
    /// whose GPU objects a rebuild has not yet recreated. [`GraphError::Voi`]
    /// when the chain is driven by a LUT Sequence and has no section 18.4
    /// uniform, in which case no substituted values are written.
    pub fn set_voi(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        chain: &LutChain,
    ) -> Result<(), GraphError> {
        let has_uniform = {
            let state = self
                .registry
                .states
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref)
                .ok_or(GraphError::UnknownViewport)?;
            matches!(
                state.pass,
                Pass::Stack(_) | Pass::VolumeRaycast(_) | Pass::Slab(_)
            )
        };
        if !has_uniform {
            return Err(GraphError::PassHasNoUniform);
        }
        // Rebound before the chain is read, so an unrebound viewport does
        // not report a chain it was never going to write.
        if self
            .gpu
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .is_none()
        {
            return Err(GraphError::ViewportNotRebound);
        }
        let params = VoiParams::from_chain(chain)?;
        let (declared, effective, content, old_pair) = {
            let state = self
                .registry
                .states
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref)
                .ok_or(GraphError::UnknownViewport)?;
            let voi = voi_of(&state.pass);
            (
                state.route,
                state.effective,
                state.content,
                (voi.slope, voi.intercept),
            )
        };
        // As bits, like the slab stamp's staged pair and the fusion stamp's:
        // `0.0` and `-0.0` are equal values and different recorded pairs.
        let rescale_changed = (old_pair.0.to_bits(), old_pair.1.to_bits())
            != (params.slope.to_bits(), params.intercept.to_bits());
        let written = match effective {
            EffectiveRoute::PreApplied => params.with_identity_rescale(),
            EffectiveRoute::Tabled => params,
        };
        // The table is refilled before the uniform is written, so a failed
        // refill leaves the old uniform over the old table, one consistent
        // old frame, instead of new uniform bytes over old table entries.
        if matches!(declared, StoredRoute::Tabled { .. }) && rescale_changed {
            let slot = self
                .gpu
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref)
                .ok_or(GraphError::ViewportNotRebound)?;
            let table_format = slot.table_format;
            self.refill_modality_table(
                ctx,
                id,
                slot,
                params.slope,
                params.intercept,
                table_format,
            )?;
            self.modality_uploads += 1;
        }
        let slot = self
            .gpu
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        ctx.queue()
            .write_buffer(&slot.uniform, 0, bytemuck::bytes_of(&written));
        if let Some(state) = self.registry.state_mut(id) {
            match &mut state.pass {
                Pass::Stack(stack) => stack.voi = params,
                Pass::VolumeRaycast(volume) => volume.voi = params,
                Pass::Slab(slab) => slab.voi = params,
                Pass::SegOverlay(_) | Pass::SolidSurface => {}
            }
            state.dirty.voi = true;
        }
        if content == ContentKind::PreApplied && rescale_changed {
            // The raw samples are gone and the texture holds modality values
            // computed with the old pair. Refusing here would pin the old
            // rescale forever, because the recorded chain is the only thing
            // the next pre-apply reads. A slab carries no stored flag: its
            // staleness is derived from its stamp's staged pair.
            if let Some(state) = self.registry.state_mut(id)
                && !matches!(state.pass, Pass::Slab(_))
            {
                state.content_stale = true;
            }
        }
        Ok(())
    }

    /// Rewrite the folded table's content in place with a new rescale pair.
    ///
    /// One `write_texture` into the same texture. The extent never changes
    /// after registration, because the container range is fixed, so no bind
    /// group is rebuilt and nothing is allocated in the frame loop.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued,
    /// or [`GraphError::RouteInvalid`] when the recorded route no longer
    /// fills, which cannot happen after the registration check.
    fn refill_modality_table(
        &self,
        ctx: &GpuContext,
        id: ViewportId,
        slot: &GpuSlot,
        slope: f32,
        intercept: f32,
        table_format: wgpu::TextureFormat,
    ) -> Result<(), GraphError> {
        let state = self
            .registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .ok_or(GraphError::UnknownViewport)?;
        let height = modality_table_height_of(state.route).ok_or(GraphError::RouteInvalid)?;
        let entries = usize::try_from(
            MODALITY_FOLD
                .checked_mul(height)
                .ok_or(GraphError::RouteInvalid)?,
        )
        .map_err(|_| GraphError::RouteInvalid)?;
        let mut data = vec![0.0_f32; entries];
        fill_modality_table(state.route, slope, intercept, &mut data)
            .map_err(|_| GraphError::RouteInvalid)?;
        let upload = Upload::from_extent(
            MODALITY_FOLD,
            height,
            ctx.device().limits().max_texture_dimension_2d,
        )
        .map_err(|_| GraphError::RouteInvalid)?;
        write_stored_samples(
            ctx.queue(),
            &slot.modality_table,
            upload,
            table_format,
            &data,
        )
        .map_err(|_| GraphError::RouteInvalid)
    }

    /// Write the CSS camera and the device pixel ratio, and mark the camera dirty.
    ///
    /// The CSS bytes stay HLD section 17.4's `camera` field, column-major.
    /// The fragment shader divides the device fragment by `dpr` once before
    /// multiplying by that matrix. A slab viewport is admitted beside a
    /// stack, because the slab fragment maps its position through the same
    /// camera, and a slab always uploads the nearest lane, because the slab
    /// fragment indexes texels nearest only. This does not write the VOI
    /// uniform, the colour uniform, the stored texture or a brick, and it
    /// does not increment [`RenderGraph::uploads`], [`RenderGraph::lut_uploads`]
    /// or [`RenderGraph::brick_uploads`].
    ///
    /// Validation follows [`RenderGraph::set_voi`]: an unknown id, then a
    /// pass with no stack or slab uniform, then a viewport whose GPU objects
    /// have not been recreated.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    /// [`GraphError::PassHasNoUniform`] for a registered pass that is neither
    /// a stack nor a slab. [`GraphError::ViewportNotRebound`] when a rebuild
    /// has not yet recreated the slot. [`GraphError::DevicePixelRatio`] when
    /// `dpr` is not finite, not strictly positive, or does not narrow to a
    /// positive `f32`.
    pub fn set_view(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        camera: [f32; 16],
        dpr: f64,
    ) -> Result<(), GraphError> {
        let (takes_camera, interpolation) = {
            let state = self
                .registry
                .states
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref)
                .ok_or(GraphError::UnknownViewport)?;
            let takes_camera = matches!(state.pass, Pass::Stack(_) | Pass::Slab(_));
            (takes_camera, state.interpolation)
        };
        if !takes_camera {
            return Err(GraphError::PassHasNoUniform);
        }
        if self
            .gpu
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .is_none()
        {
            return Err(GraphError::ViewportNotRebound);
        }
        if !crate::extent::usable_ratio(dpr) {
            return Err(GraphError::DevicePixelRatio);
        }
        let slot = self
            .gpu
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        // A slab needs no nearest override here, because its state
        // interpolation is already nearest and can only stay that way: the
        // slab pipelines are `textureLoad` fragments with no linear lane, and
        // `set_stack_interpolation` refuses every pass but a stack.
        let uploaded = device_camera(camera, dpr, interpolation);
        ctx.queue()
            .write_buffer(&slot.camera, 0, bytemuck::bytes_of(&uploaded));
        if let Some(state) = self.registry.state_mut(id) {
            state.camera = camera;
            state.dpr = dpr;
            state.dirty.camera = true;
        }
        Ok(())
    }

    /// Write the stack sample mode into the spare camera lane.
    ///
    /// `0` stays nearest. `1` selects linear. The call rewrites the camera
    /// uniform and marks the camera dirty. It does not allocate a texture.
    /// A stored orthographic plane refuses linear, leaves the mode at
    /// nearest and does not write the lane. The next stack upload clears
    /// that record.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    /// [`GraphError::PassHasNoUniform`] for a pass that is not a stack.
    /// [`GraphError::ViewportNotRebound`] when the slot has no GPU objects.
    /// [`GraphError::SecondInterpolant`] when the stored texture is an
    /// orthographic plane and `mode` is linear.
    pub fn set_stack_interpolation(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        mode: Interpolation,
    ) -> Result<(), GraphError> {
        let (camera, dpr, is_stack, orthographic) = {
            let state = self
                .registry
                .states
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref)
                .ok_or(GraphError::UnknownViewport)?;
            (
                state.camera,
                state.dpr,
                matches!(state.pass, Pass::Stack(_)),
                state.orthographic,
            )
        };
        if !is_stack {
            return Err(GraphError::PassHasNoUniform);
        }
        if !crate::interpolation::available(mode, self.tier) {
            return Err(GraphError::InterpolationUnavailable);
        }
        if mode == Interpolation::Linear && orthographic {
            return Err(GraphError::SecondInterpolant);
        }
        let slot = self
            .gpu
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        let uploaded = device_camera(camera, dpr, mode);
        ctx.queue()
            .write_buffer(&slot.camera, 0, bytemuck::bytes_of(&uploaded));
        if let Some(state) = self.registry.state_mut(id) {
            state.interpolation = mode;
            state.dirty.camera = true;
        }
        Ok(())
    }

    /// Upload a colour table into an `Rgba8Unorm` texture of height 1.
    ///
    /// The texture is created here, at selection, and filled once with
    /// `write_texture`. [`RenderGraph::set_voi`] does not write it again and
    /// does not increment [`RenderGraph::lut_uploads`]. This call increments
    /// that counter by one. [`RenderGraph::uploads`] stays put. `Dirty.data`
    /// is set so a clean viewport redraws. The VOI flag is not set here.
    ///
    /// A preset is indexed by the display value `lut_chain` already produced.
    /// A palette is indexed by the stored sample. The bytes are the table
    /// [`ColourLut`] already baked, so the shader does not walk the descriptor.
    ///
    /// A palette is refused on a declared-`PreApplied` viewport before any
    /// upload, because every upload that viewport accepts will stage
    /// modality values and the palette would index them as raw, and on
    /// staged pre-applied content for the same reason. A non-palette table
    /// is refused on raw fractional content, which has no correct stage 1
    /// path in the shader. Each refusal preserves the previous binding.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    /// [`GraphError::ViewportNotRebound`] when a rebuild has not yet
    /// recreated the slot. [`GraphError::ColourUnavailable`] when
    /// `Rgba8Unorm` cannot be sampled and copied, the table has no texels,
    /// or the table is wider than the device `max_texture_dimension_2d`, or
    /// for one of the content refusals above. Nothing is counted in that
    /// case. The texture is not created.
    pub fn select_colour_lut(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        lut: &ColourLut,
    ) -> Result<(), GraphError> {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        let (declared_pre_applied, content) = {
            let state = self
                .registry
                .states
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(GraphError::UnknownViewport)?;
            (
                matches!(state.route, StoredRoute::PreApplied),
                state.content,
            )
        };
        let rebound = self.gpu.get(index).and_then(Option::as_ref).is_some();
        if !rebound {
            return Err(GraphError::ViewportNotRebound);
        }
        let palette = lut.mode() == 2;
        colour_decision(palette, declared_pre_applied, content)?;
        let features = adapter
            .wgpu_adapter()
            .get_texture_format_features(COLOUR_LUT_FORMAT);
        if !binding_available(features) {
            return Err(GraphError::ColourUnavailable);
        }
        let bytes = lut.texture_bytes();
        let Some(width) = colour_width(bytes, ctx.device().limits().max_texture_dimension_2d)
        else {
            return Err(GraphError::ColourUnavailable);
        };
        let params = ColourParams::from_lut(lut);
        let texture = create_colour_texture(ctx.device(), width);
        write_colour_lut(ctx.queue(), &texture, bytes, width);
        let colour_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_source = {
            let slot = self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(GraphError::ViewportNotRebound)?;
            self.bind_source_group(ctx.device(), &slot.source, &colour_view, &slot.mask_view)
        };
        let slot = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(GraphError::ViewportNotRebound)?;
        ctx.queue()
            .write_buffer(&slot.colour_uniform, 0, bytemuck::bytes_of(&params));
        slot.bind_source = bind_source;
        slot.colour_texture = texture;
        self.lut_uploads += 1;
        if let Some(state) = self.registry.state_mut(id) {
            state.colour = Some(HeldColour {
                params,
                bytes: bytes.to_vec(),
            });
            state.dirty.data = true;
        }
        Ok(())
    }

    /// Copy stored samples into the viewport's texture with `queue.write_texture`.
    ///
    /// `samples` are stored values, one per texel, not windowed values. The
    /// length must be `width * height`. A wrong length returns before the copy
    /// and before [`RenderGraph::uploads`] changes. A matching extent reuses
    /// the texture. A different extent replaces it at this call, after asking
    /// the adapter for the format registration remembered. Two cases name the
    /// allocation: the `R32Float` copy of raw samples uses
    /// `bytemuck::cast_slice` on the caller slice and allocates no buffer,
    /// while a pre-applied upload or a wider float format stages a scratch
    /// `Vec` at this call and frees it before returning, which is an upload
    /// and not a frame.
    /// `uploads` increments by one and `Dirty.data` is set. Samples are not
    /// clamped.
    ///
    /// # Errors
    ///
    /// [`UploadError::UnknownViewport`] for an id this graph never issued.
    /// [`UploadError::NotStored`] when the viewport has no owned texture.
    /// [`UploadError::WrongLength`] when `samples` does not cover the extent,
    /// or the presence mask is not one byte per texel, in which case nothing
    /// is written. [`UploadError::NotRebound`] when a rebuild has not yet
    /// recreated the slot. [`UploadError::FormatUnavailable`] when a new
    /// extent cannot be sampled, in which case the old texture stays.
    /// [`UploadError::ExtentUnavailable`] when an axis is longer than the
    /// device `max_texture_dimension_2d`. [`UploadError::SampleOutsideTable`]
    /// when an all-integral upload has a sample outside the declared
    /// container range. The old texture stays and `uploads` does not change.
    pub fn upload_stored(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        width: u32,
        height: u32,
        samples: &[f32],
    ) -> Result<(), UploadError> {
        // A non-orthographic stack upload carries no mask of its own. It
        // binds the all-present one, so nothing it draws is refused. A
        // stack upload names no plane either, so it clears the slot's held
        // plane identity: a stack texture is no plane, D2's lead ruling
        // after slice D review pass 9.
        self.upload_stored_present(ctx, adapter, id, width, height, samples, None, None)?;
        Ok(())
    }

    /// [`RenderGraph::upload_stored`] with the plane's own presence mask.
    ///
    /// `Some(mask)` is one `u8` per texel, `255` present and `0` absent, and
    /// rides the same upload as the samples. `None` rewrites the all-present
    /// mask only when the slot's mask is not already all-present. `token` is
    /// the plane's identity, what `show_ortho` names and the slot stores
    /// beside the texture through `apply_upload_decision`, D2's lead ruling
    /// after slice D review pass 9. A stack upload passes `None` and clears
    /// the identity, so the accessor never names a plane the texture does
    /// not hold.
    // The shape is the upload path's own, with the mask the one addition, so
    // the width and the height stay the API rather than a bundle.
    #[allow(clippy::too_many_arguments)]
    fn upload_stored_present(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        width: u32,
        height: u32,
        samples: &[f32],
        mask: Option<&[u8]>,
        token: Option<PlaneStamp>,
    ) -> Result<(), UploadError> {
        let current = self.remembered(id)?;
        let format = self.remembered_format(id)?;
        let upload = Upload::from_extent(
            width,
            height,
            ctx.device().limits().max_texture_dimension_2d,
        )?;
        upload.accepts(samples)?;
        if let Some(mask) = mask
            && mask.len() != samples.len()
        {
            return Err(UploadError::WrongLength);
        }
        stored_bytes_per_row(upload.width(), format)?;
        let slot_present = self
            .gpu
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .is_some();
        if !slot_present {
            return Err(UploadError::NotRebound);
        }
        // The content decision reads the state before anything is written,
        // so a refusal below leaves the old texture and the old content.
        let decision = self.route_upload_decision(id, samples)?;
        if current.width() != upload.width() || current.height() != upload.height() {
            let features = adapter.wgpu_adapter().get_texture_format_features(format);
            if !binding_available(features) {
                return Err(UploadError::FormatUnavailable);
            }
            self.replace_stored(ctx, id, upload, format)?;
        }
        let to_write: &[f32] = match &decision {
            UploadContent::Raw { samples, .. } => samples,
            UploadContent::PreApplied { staged, .. } => staged,
        };
        self.write_slot(ctx, id, upload, to_write, mask)?;
        self.uploads += 1;
        if let Some(state) = self.registry.state_mut(id) {
            state.stored = Some(upload);
            state.dirty.data = true;
            // The copy is queued, so the row now holds an upload and the
            // tick schedules it, S4's ruling.
            state.stored_uploaded = true;
            // A stack upload replaces a host reslice. `show_ortho` sets this
            // again after its own upload returns.
            state.orthographic = false;
        }
        self.apply_upload_decision(ctx, id, &decision, token)?;
        // A fresh base upload must stage its own mask, even when two
        // sources happen to use the same plane request.
        self.release_ortho_overlay(id);
        Ok(())
    }

    /// Decide what an accepted upload writes and which flags it moves.
    ///
    /// A declared-`Tabled` viewport writes raw while every sample is a whole
    /// integer inside the declared container, and refuses
    /// [`UploadError::SampleOutsideTable`] without writing when one is
    /// outside. Any fractional sample pre-applies stage 1 on the CPU with
    /// the pass's recorded rescale, unless the viewport's colour mode is 2,
    /// whose palette indexes the raw sample and whose branches never reach
    /// stage 1. A declared-`PreApplied` viewport always pre-applies. The
    /// flip-back rewrites the route uniform and the VOI uniform so the table
    /// serves again, which is why rule D3 rebuilt it on the rescale change.
    fn route_upload_decision<'a>(
        &self,
        id: ViewportId,
        samples: &'a [f32],
    ) -> Result<UploadContent<'a>, UploadError> {
        let state = self
            .registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .ok_or(UploadError::UnknownViewport)?;
        let voi = voi_of(&state.pass);
        let colour_mode_2 = state
            .colour
            .as_ref()
            .map(|held| held.params.mode == 2)
            .unwrap_or(false);
        match state.route {
            StoredRoute::Tabled { first, count } => {
                let all_integral = samples.iter().all(|sample| sample.fract() == 0.0);
                if all_integral {
                    let span = i64::from(count) - 1;
                    let last = i64::from(first)
                        .checked_add(span)
                        .ok_or(UploadError::SampleOutsideTable)?;
                    // The bounds go through the 16-bit types, exact for
                    // every value the accepted union covers.
                    let low = container_value(i64::from(first))?;
                    let high = container_value(last)?;
                    if samples.iter().any(|sample| *sample < low || *sample > high) {
                        return Err(UploadError::SampleOutsideTable);
                    }
                    let flip_back = state.effective == EffectiveRoute::PreApplied;
                    return Ok(UploadContent::Raw {
                        samples,
                        kind: ContentKind::RawIntegral,
                        flip_back,
                        first,
                    });
                }
                if colour_mode_2 {
                    return Ok(UploadContent::Raw {
                        samples,
                        kind: ContentKind::RawFractional,
                        flip_back: false,
                        first,
                    });
                }
                Ok(UploadContent::PreApplied {
                    staged: pre_apply(samples, voi.slope, voi.intercept),
                    flip: state.effective == EffectiveRoute::Tabled,
                })
            }
            StoredRoute::PreApplied => Ok(UploadContent::PreApplied {
                staged: pre_apply(samples, voi.slope, voi.intercept),
                flip: false,
            }),
        }
    }

    /// Write the bytes a decision named and move the flags and uniforms it
    /// implies. Runs after the texture write, so a refusal above changed
    /// nothing. `token` is the plane's identity the upload stores beside the
    /// texture, D2's lead ruling after slice D review pass 9, and `None`
    /// clears it, a stack upload's own.
    fn apply_upload_decision(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        decision: &UploadContent<'_>,
        token: Option<PlaneStamp>,
    ) -> Result<(), UploadError> {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        let voi = {
            let state = self
                .registry
                .states
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(UploadError::UnknownViewport)?;
            voi_of(&state.pass)
        };
        let slot = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(UploadError::NotRebound)?;
        match decision {
            UploadContent::Raw {
                flip_back, first, ..
            } => {
                if *flip_back {
                    ctx.queue().write_buffer(
                        &slot.route_uniform,
                        0,
                        bytemuck::bytes_of(&ModalityRoute {
                            tabled: 1,
                            first: *first,
                            fold: MODALITY_FOLD,
                            pad: 0,
                        }),
                    );
                    ctx.queue()
                        .write_buffer(&slot.uniform, 0, bytemuck::bytes_of(&voi));
                }
            }
            UploadContent::PreApplied { flip, .. } => {
                if *flip {
                    ctx.queue().write_buffer(
                        &slot.route_uniform,
                        0,
                        bytemuck::bytes_of(&ModalityRoute {
                            tabled: 0,
                            first: 0,
                            fold: MODALITY_FOLD,
                            pad: 0,
                        }),
                    );
                    ctx.queue().write_buffer(
                        &slot.uniform,
                        0,
                        bytemuck::bytes_of(&voi.with_identity_rescale()),
                    );
                }
            }
        }
        if let Some(state) = self.registry.state_mut(id) {
            // The identity lands here, after the texture write, so a
            // refused upload above leaves the previous plane's identity
            // standing, D2's pass 9 ruling.
            state.held_plane = token;
            match decision {
                UploadContent::Raw {
                    kind, flip_back, ..
                } => {
                    state.content = *kind;
                    state.content_stale = false;
                    if *flip_back {
                        state.effective = EffectiveRoute::Tabled;
                    }
                }
                UploadContent::PreApplied { flip, .. } => {
                    state.content = ContentKind::PreApplied;
                    state.content_stale = false;
                    if *flip {
                        state.effective = EffectiveRoute::PreApplied;
                    }
                }
            }
        }
        Ok(())
    }

    fn remembered(&self, id: ViewportId) -> Result<Upload, UploadError> {
        match self
            .registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
        {
            None => Err(UploadError::UnknownViewport),
            Some(state) => state.stored.ok_or(UploadError::NotStored),
        }
    }

    fn remembered_format(&self, id: ViewportId) -> Result<wgpu::TextureFormat, UploadError> {
        match self
            .registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
        {
            None => Err(UploadError::UnknownViewport),
            Some(state) if state.stored.is_none() => Err(UploadError::NotStored),
            Some(state) => state.stored_format.ok_or(UploadError::FormatUnavailable),
        }
    }

    fn replace_stored(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        upload: Upload,
        format: wgpu::TextureFormat,
    ) -> Result<(), UploadError> {
        let texture = create_stored_texture(ctx.device(), upload, format);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mask =
            create_presence_mask(ctx.device(), ctx.queue(), upload.width(), upload.height())?;
        let mask_view = mask.create_view(&wgpu::TextureViewDescriptor::default());
        let colour_view = {
            let slot = self
                .gpu
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref)
                .ok_or(UploadError::NotRebound)?;
            slot.colour_texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let bind_source = self.bind_source_group(ctx.device(), &view, &colour_view, &mask_view);
        let slot = self
            .gpu
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_mut)
            .ok_or(UploadError::NotRebound)?;
        slot.source = view;
        slot.mask = mask;
        slot.mask_view = mask_view;
        // `create_presence_mask` wrote the all-present mask.
        slot.mask_all_present = true;
        slot.bind_source = bind_source;
        slot.stored = Some(StoredTexture {
            texture,
            width: upload.width(),
            height: upload.height(),
            format,
        });
        Ok(())
    }

    fn write_slot(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        upload: Upload,
        samples: &[f32],
        mask: Option<&[u8]>,
    ) -> Result<(), UploadError> {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        {
            let slot = self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(UploadError::NotRebound)?;
            let stored = slot.stored.as_ref().ok_or(UploadError::NotStored)?;
            if stored.width != upload.width() || stored.height != upload.height() {
                return Err(UploadError::WrongLength);
            }
            write_stored_samples(ctx.queue(), &stored.texture, upload, stored.format, samples)?;
        }
        let slot = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(UploadError::NotRebound)?;
        // The presence mask rides the same upload, beside the stored texture
        // at group 1 binding 2. A stack upload with no mask of its own
        // rewrites the all-present mask only when the slot's mask is not
        // already all-present, which a masked plane before it made false.
        match mask {
            Some(mask) => {
                write_presence_mask(
                    ctx.queue(),
                    &slot.mask,
                    upload.width(),
                    upload.height(),
                    Some(mask),
                )?;
                slot.mask_all_present = mask.iter().all(|byte| *byte == 255);
            }
            None => {
                if !slot.mask_all_present {
                    write_presence_mask(
                        ctx.queue(),
                        &slot.mask,
                        upload.width(),
                        upload.height(),
                        None,
                    )?;
                    slot.mask_all_present = true;
                }
            }
        }
        Ok(())
    }

    /// Copy one brick into its format atlas at its true extent.
    ///
    /// The bytes are the volume's container bytes. They are not windowed.
    /// The format is [`brick_format`] for `brick.sample`, and features are
    /// read for that format only. The brick is admitted under the graph's
    /// byte budget and gets a padded atlas cell. A second upload of `key`
    /// replaces the cell and increments [`RenderGraph::brick_uploads`]
    /// again. On refusal the brick is returned and the counter stays put, so
    /// a tier C caller can keep the host buffer.
    ///
    /// # Errors
    ///
    /// [`BrickUploadError`], with the brick returned alongside it. Nothing
    /// is created in that case.
    pub fn upload_brick(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        key: BrickKey,
        brick: Brick,
    ) -> Result<(), (Brick, BrickUploadError)> {
        self.upload_brick_with(ctx, adapter, key, brick, false)
    }

    /// Upload one brick as speculative prefetch rather than mandatory demand.
    ///
    /// Speculation never grows a bank, so it can only use cells the budget
    /// has already admitted. A refusal is ordinary pressure and the caller
    /// ignores it: the mandatory image is already complete.
    ///
    /// # Errors
    ///
    /// The same refusals as [`RenderGraph::upload_brick`].
    pub fn upload_speculative_brick(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        key: BrickKey,
        brick: Brick,
    ) -> Result<(), (Brick, BrickUploadError)> {
        self.upload_brick_with(ctx, adapter, key, brick, true)
    }

    fn upload_brick_with(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        key: BrickKey,
        brick: Brick,
        speculative: bool,
    ) -> Result<(), (Brick, BrickUploadError)> {
        let sample = brick.sample;
        let format = AtlasFormat::of_sample(sample);
        let wgpu_format = brick_format(sample);
        let features = adapter
            .wgpu_adapter()
            .get_texture_format_features(wgpu_format);
        let caps = ctx.caps();
        let plan = match brick_plan(caps.tier, caps.max_tex_3d, wgpu_format, features, &brick) {
            Ok(plan) => plan,
            Err(error) => return Err((brick, error)),
        };
        if let Err(error) = brick_bytes_match(&brick) {
            return Err((brick, error));
        }
        let max_dim = ctx.device().limits().max_texture_dimension_3d;
        if self.residency.configure_bank(format, max_dim).is_err() {
            return Err((brick, BrickUploadError::Residency));
        }
        // A resident key keeps its cell index and takes the new bytes in
        // place, so a bound row reads them without another bind. Only a miss
        // admits a fresh cell.
        if let Some(index) = self.residency.replace(&key, format, speculative) {
            if !speculative {
                self.forget_ray_prefetch(&key);
            }
            let extent = plan.extent();
            let bytes_per_row = plan.bytes_per_row();
            let Some(bank) = self.atlas_banks.get(&format) else {
                return Err((brick, BrickUploadError::Residency));
            };
            bank.write(ctx.queue(), index, extent, bytes_per_row, &brick.samples);
            self.brick_extents.insert(key, extent);
            if let Some(old) = self.brick_stamps.insert(key, brick.samples) {
                self.recycle_stamp(old);
            }
            self.brick_uploads = self.brick_uploads.saturating_add(1);
            // The cell index did not change, so a bound row keeps sampling it.
            // Mark the row data-dirty so the next tick redraws the new bytes
            // without another bind.
            self.mark_ray_key_dirty(key);
            return Ok(());
        }
        if self.residency.is_resident(&key) {
            // The format changed for the same key. Drop any bound row, retire
            // the old cell, and admit a fresh one below.
            self.drop_ray_bound_to(key);
            let _ = self.residency.release(&key);
            self.forget_ray_prefetch(&key);
        }
        let trial = match self.residency.begin(
            format,
            core::slice::from_ref(&key),
            self.atlas_generation,
            speculative,
        ) {
            Ok(trial) => trial,
            Err(_) if !speculative => {
                // Mandatory demand may displace stale unbound capacity. The
                // bank can be full with no free slot and no room to grow, so
                // evict one unpinned cell, settle the queue-safe slot, and
                // retry the same admission once. Speculation never displaces.
                if !self.evict_one_unbound(format) {
                    return Err((brick, BrickUploadError::Residency));
                }
                self.residency.settle();
                match self.residency.begin(
                    format,
                    core::slice::from_ref(&key),
                    self.atlas_generation,
                    false,
                ) {
                    Ok(trial) => trial,
                    Err(_) => return Err((brick, BrickUploadError::Residency)),
                }
            }
            Err(_) => return Err((brick, BrickUploadError::Residency)),
        };
        let grown = trial.grown.is_some();
        // One key is admitted, so its cell index is read before the commit
        // consumes the trial. No upload vector clone and no pin vector clone
        // are needed on this path.
        let upload_index = trial
            .upload
            .iter()
            .find_map(|(upload_key, index)| (*upload_key == key).then_some(*index));
        self.residency.commit(trial);
        // The single-key admission pinned exactly `key` and the commit kept
        // that pin. An upload is not a row, so the pin goes here.
        self.residency.unpin(&key);
        if grown {
            self.rebuild_atlas(ctx, format);
        }
        let extent = plan.extent();
        let bytes_per_row = plan.bytes_per_row();
        if let (Some(index), Some(bank)) = (upload_index, self.atlas_banks.get(&format)) {
            bank.write(ctx.queue(), index, extent, bytes_per_row, &brick.samples);
        }
        self.brick_extents.insert(key, extent);
        // The cut buffer becomes the replay stamp, so the upload neither
        // clones nor allocates a second copy.
        if let Some(old) = self.brick_stamps.insert(key, brick.samples) {
            self.recycle_stamp(old);
        }
        self.brick_uploads = self.brick_uploads.saturating_add(1);
        // The cell now holds different bytes. A ray bound to this key must
        // rebind through the new indirection entry.
        self.drop_ray_bound_to(key);
        Ok(())
    }

    /// Recreate one format's atlas at the current committed cell grid,
    /// replay every resident brick from its stamp, and retarget every ray
    /// bound to that format at the new texture.
    fn rebuild_atlas(&mut self, ctx: &GpuContext, format: AtlasFormat) {
        let cells = self.residency.cells(format);
        let bank = AtlasBank::create(ctx.device(), format, cells);
        self.atlas_banks.insert(format, bank);
        self.replay_atlas(ctx, format);
        self.retarget_atlas_rays(ctx, format);
    }

    /// Write every committed cell of `format` into its atlas from the stored
    /// stamp.
    fn replay_atlas(&mut self, ctx: &GpuContext, format: AtlasFormat) {
        let Some(bank) = self.atlas_banks.get(&format) else {
            return;
        };
        let keys: Vec<BrickKey> = self
            .residency
            .resident_keys()
            .into_iter()
            .filter(|key| self.residency.cell_format(key) == Some(format))
            .collect();
        let bytes_per_voxel = format.bytes_per_voxel();
        for key in keys {
            let Some(index) = self.residency.cell_index(&key) else {
                continue;
            };
            let (Some(extent), Some(samples)) = (
                self.brick_extents.get(&key).copied(),
                self.brick_stamps.get(&key),
            ) else {
                continue;
            };
            let Some(bytes_per_row) = extent[0].checked_mul(bytes_per_voxel) else {
                continue;
            };
            bank.write(ctx.queue(), index, extent, bytes_per_row, samples);
        }
    }

    /// Drop every ray sampling any resident key of `format`, and mark those
    /// viewports data-dirty.
    /// Point every binding that samples `format` at the rebuilt atlas.
    ///
    /// The cells, their indices and every indirection entry are unchanged by
    /// growth, so a bound row keeps sampling the same bricks. Only the atlas
    /// texture object and its cell grid in the params header change.
    fn retarget_atlas_rays(&mut self, ctx: &GpuContext, format: AtlasFormat) {
        let Some(bank) = self.atlas_banks.get(&format) else {
            return;
        };
        let atlas_view = bank.texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("ocelli brick atlas"),
            dimension: Some(wgpu::TextureViewDimension::D3),
            ..Default::default()
        });
        let [cells_x, cells_y, _] = bank.cells;
        let device = ctx.device();
        let queue = ctx.queue();
        let RenderGraph {
            gpu,
            ray_sources,
            registry,
            ..
        } = self;
        let Some([unsigned_source, signed_source]) = ray_sources.as_ref() else {
            return;
        };
        for index in 0..gpu.len() {
            let Some(slot) = gpu.get_mut(index).and_then(Option::as_mut) else {
                continue;
            };
            let Some(binding) = slot.ray.as_mut() else {
                continue;
            };
            if binding.format != format {
                continue;
            }
            let indirection_view = binding
                .indirection
                .create_view(&wgpu::TextureViewDescriptor {
                    label: Some("ocelli ray indirection"),
                    format: Some(wgpu::TextureFormat::R32Uint),
                    dimension: Some(wgpu::TextureViewDimension::D3),
                    ..Default::default()
                });
            let residency_view = binding.residency.create_view(&wgpu::TextureViewDescriptor {
                label: Some("ocelli ray residency"),
                format: Some(wgpu::TextureFormat::R32Uint),
                dimension: Some(wgpu::TextureViewDimension::D2),
                ..Default::default()
            });
            let layout = if binding.signed {
                &signed_source.layout
            } else {
                &unsigned_source.layout
            };
            binding.bind_source = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ocelli volume ray source"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&atlas_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&indirection_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&residency_view),
                    },
                ],
            });
            binding.header.atlas_cells_x = cells_x;
            binding.header.atlas_cells_y = cells_y;
            queue.write_buffer(&binding.params, 0, bytemuck::bytes_of(&binding.header));
            let id = ViewportId(u32::try_from(index).unwrap_or(u32::MAX));
            if let Some(state) = registry.state_mut(id) {
                state.dirty.data = true;
            }
        }
    }

    /// Mark every ray that samples `key` data-dirty without dropping it.
    ///
    /// F-122. A re-upload of a resident key writes the same atlas cell, so a
    /// bound row needs no rebind and only a redraw of the new bytes.
    fn mark_ray_key_dirty(&mut self, key: BrickKey) {
        for index in 0..self.gpu.len() {
            let holds = self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .and_then(|slot| slot.ray.as_ref())
                .is_some_and(|ray| ray.keys.contains(&key));
            if !holds {
                continue;
            }
            let id = ViewportId(u32::try_from(index).unwrap_or(u32::MAX));
            if let Some(state) = self.registry.state_mut(id) {
                state.dirty.data = true;
            }
        }
    }

    /// Drop every ray that samples `key`, and mark that viewport data-dirty.
    ///
    /// `bind_volume_ray` is what builds views of the atlas cell now stored
    /// for the key. Until that call, the viewport cannot encode, so `tick`
    /// reports it unavailable and keeps the dirt.
    fn drop_ray_bound_to(&mut self, key: BrickKey) {
        for index in 0..self.gpu.len() {
            let holds = self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .and_then(|slot| slot.ray.as_ref())
                .is_some_and(|ray| ray.keys.contains(&key));
            if !holds {
                continue;
            }
            if let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) {
                let keys = slot
                    .ray
                    .as_ref()
                    .map(|ray| ray.keys.clone())
                    .unwrap_or_default();
                for bound in &keys {
                    self.residency.unpin(bound);
                }
                slot.ray = None;
            }
            let id = ViewportId(u32::try_from(index).unwrap_or(u32::MAX));
            if let Some(state) = self.registry.state_mut(id) {
                state.dirty.data = true;
            }
        }
    }

    /// Check that a volume-ray bind fits the residency row before a caller
    /// uploads any brick.
    ///
    /// The first bind fixes the row at `max(requested, residency_capacity)`
    /// capped at the device `max_texture_dimension_2d`. A later bind reuses
    /// that capacity. F-121's worker calls this before its upload loop so an
    /// over-capacity level refuses without a texture upload.
    ///
    /// # Errors
    ///
    /// [`GraphError::ViewportNotRebound`] when the viewport has no GPU slot,
    /// and [`GraphError::CapacityExhausted`] when `requested` or `steps`
    /// exceeds the fixed capacity.
    pub fn volume_ray_capacity_fits(
        &self,
        ctx: &GpuContext,
        id: ViewportId,
        requested: u32,
        steps: u32,
        residency_capacity: u32,
    ) -> Result<(), GraphError> {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        let slot = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        let device_max = ctx.device().limits().max_texture_dimension_2d;
        let capacity = slot
            .ray
            .as_ref()
            .map(|existing| existing.capacity)
            .or(slot.ray_capacity)
            .unwrap_or_else(|| requested.max(residency_capacity).min(device_max));
        if requested > capacity || steps > capacity {
            return Err(GraphError::CapacityExhausted);
        }
        Ok(())
    }

    /// Bind the bricks in `source` and a residency row for a volume viewport.
    ///
    /// F-122. Every ready brick must already hold an atlas cell of one sample
    /// format. The binding creates one `R32Uint` indirection texture of one
    /// texel per brick of the level grid, maps each ready coordinate to its
    /// atlas cell plus one, and samples the format atlas at binding 0. A
    /// zero entry is an absent brick. The residency texture is `R32Uint`, one
    /// texel per step of the view axis. Its width is fixed at the first bind
    /// from `max(dims, residency_capacity)`.
    ///
    /// The previous binding stays pinned until the new one is complete. A
    /// refusal keeps it and leaves its pins alone. The graph charges the
    /// row's indirection bytes against the same budget before creating the
    /// texture.
    ///
    /// # Errors
    ///
    /// [`GraphError::TierCUnavailable`], [`GraphError::SampledTextureLimit`],
    /// [`GraphError::UnknownViewport`], [`GraphError::ViewportNotRebound`],
    /// [`GraphError::RayUnavailable`], [`GraphError::CapacityExhausted`],
    /// [`GraphError::IndirectionLimit`] when the grid is past the device 3D
    /// limit, and [`GraphError::ResourcePressure`] when a ready brick is not
    /// resident or the indirection cannot be charged.
    pub fn bind_volume_ray(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        source: VolumeRaySource<'_>,
    ) -> Result<(), GraphError> {
        let VolumeRaySource {
            bricks,
            time,
            edge,
            dims,
            flags,
            sampled_limit,
            spacing_mm,
            origin_mm,
            direction,
            opacity_reference_step_mm,
            residency_capacity,
            depth_mm,
        } = source;
        let ready_bricks = u32::try_from(bricks.len()).map_err(|_| GraphError::RayUnavailable)?;
        volume_ray_admission(self.tier, ready_bricks, sampled_limit)?;
        if !ray_bindings_fit(&ctx.device().limits()) {
            return Err(GraphError::SampledTextureLimit);
        }
        // F-122. The volume worker's first bind compiles the ray pipelines.
        // The render worker never reaches this call.
        self.ensure_ray_pipelines(ctx);
        if !opacity_reference_step_mm.is_finite() || opacity_reference_step_mm <= 0.0 {
            return Err(GraphError::RayUnavailable);
        }
        if let Some(depth) = depth_mm
            && (!depth.is_finite() || !(0.0..=1.0).contains(&depth))
        {
            return Err(GraphError::RayUnavailable);
        }
        if !spacing_mm_ok(spacing_mm)
            || dims.contains(&0)
            || dims
                .into_iter()
                .try_fold(0i32, |sum, dim| sum.checked_add(i32::try_from(dim).ok()?))
                .is_none()
        {
            return Err(GraphError::RayUnavailable);
        }
        let Some(frame) = PatientFrame::try_new(origin_mm, direction) else {
            return Err(GraphError::RayUnavailable);
        };
        let (axis, from_far, appearance, declared) = {
            let state = self.slot_state(id)?;
            match &state.pass {
                Pass::VolumeRaycast(volume) => (
                    volume.axis,
                    volume.from_far,
                    state.ray_appearance,
                    state.route,
                ),
                _ => return Err(GraphError::RayUnavailable),
            }
        };
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if self.gpu.get(index).and_then(Option::as_ref).is_none() {
            return Err(GraphError::ViewportNotRebound);
        }
        let steps = u32::try_from(flags.len()).map_err(|_| GraphError::RayUnavailable)?;
        if steps == 0 || steps != axis.length(dims) {
            return Err(GraphError::RayUnavailable);
        }
        let requested = dims[0].max(dims[1]).max(dims[2]);
        if steps > requested {
            return Err(GraphError::RayUnavailable);
        }
        let device_max_2d = ctx.device().limits().max_texture_dimension_2d;
        let capacity = {
            let slot = self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(GraphError::ViewportNotRebound)?;
            slot.ray
                .as_ref()
                .map(|existing| existing.capacity)
                .or(slot.ray_capacity)
                .unwrap_or_else(|| requested.max(residency_capacity).min(device_max_2d))
        };
        if requested > capacity || steps > capacity {
            return Err(GraphError::CapacityExhausted);
        }
        if edge == 0 {
            return Err(GraphError::RayUnavailable);
        }
        let mut format = None;
        for (position, ready) in bricks.iter().enumerate() {
            if ready.key.time != time {
                return Err(GraphError::RayUnavailable);
            }
            for earlier in bricks.iter().take(position) {
                if earlier.coord == ready.coord {
                    return Err(GraphError::RayUnavailable);
                }
            }
            let Some(cell_format) = self.residency.cell_format(&ready.key) else {
                return Err(GraphError::ResourcePressure);
            };
            if format.is_some_and(|held| held != cell_format) {
                return Err(GraphError::RayUnavailable);
            }
            format = Some(cell_format);
            let Some(extent) = self.brick_extent(&ready.key) else {
                return Err(GraphError::RayUnavailable);
            };
            let Some(need) = clipped_brick(dims, ready.coord, edge) else {
                return Err(GraphError::RayUnavailable);
            };
            if extent[0] < need[0] || extent[1] < need[1] || extent[2] < need[2] {
                return Err(GraphError::RayUnavailable);
            }
        }
        let format = format.ok_or(GraphError::RayUnavailable)?;
        let wgpu_format = atlas_format(format);
        if !ray_route_agrees(declared, wgpu_format) {
            return Err(GraphError::RayUnavailable);
        }
        let Some(bank) = self.atlas_banks.get(&format) else {
            return Err(GraphError::ResourcePressure);
        };
        let signed = wgpu_format == wgpu::TextureFormat::R16Sint;
        let Some(sources) = self.ray_sources.as_ref() else {
            return Err(GraphError::RayUnavailable);
        };
        let [unsigned_source, signed_source] = sources;
        let pipeline = if signed {
            signed_source
        } else {
            unsigned_source
        };
        let geometry = RayGeometry {
            dims,
            spacing_mm,
            origin_mm,
            direction,
        };
        let needed = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let residency_features = adapter
            .wgpu_adapter()
            .get_texture_format_features(wgpu::TextureFormat::R32Uint);
        if !residency_features.allowed_usages.contains(needed) {
            return Err(GraphError::RayUnavailable);
        }
        if !residency_row_fits(capacity, device_max_2d) {
            return Err(GraphError::RayUnavailable);
        }
        let Some(grid) = indirection_extent(dims, edge) else {
            return Err(GraphError::RayUnavailable);
        };
        let max_3d = ctx.device().limits().max_texture_dimension_3d;
        if grid.iter().any(|axis| *axis > max_3d) {
            return Err(GraphError::IndirectionLimit);
        }
        let held_ray = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|slot| slot.ray.as_ref());
        let time_switch = held_ray
            .and_then(|held| held.keys.first())
            .zip(bricks.first())
            .is_some_and(|(held, next)| held.volume == next.key.volume && held.time != time);
        let same_table = held_ray.is_some_and(|held| {
            let size = held.indirection.size();
            [size.width, size.height, size.depth_or_array_layers] == grid && held.format == format
        });
        if time_switch && same_table {
            let target = self.ray_target(
                id,
                self.gpu
                    .get(index)
                    .and_then(Option::as_ref)
                    .ok_or(GraphError::ViewportNotRebound)?,
            );
            let slot = self
                .gpu
                .get_mut(index)
                .and_then(Option::as_mut)
                .ok_or(GraphError::ViewportNotRebound)?;
            let held = slot.ray.as_mut().ok_or(GraphError::ViewportNotRebound)?;
            let camera = held
                .camera_state
                .and_then(|camera| camera.uniform(geometry, target));
            write_ray_indirection(
                &self.residency,
                ctx.queue(),
                &held.indirection,
                grid,
                &mut held.indirection_upload,
                bricks,
            );
            write_ray_flags(
                ctx.queue(),
                &held.residency,
                &mut held.residency_upload,
                flags,
            );
            let (near, far) = depth_band_for(held.camera_state, depth_mm);
            held.header.axis = axis.code();
            held.header.from_far = u32::from(from_far);
            held.header.dim_x = dims[0];
            held.header.dim_y = dims[1];
            held.header.dim_z = dims[2];
            held.header.steps = steps;
            held.header.edge = edge;
            [
                held.header.spacing_x,
                held.header.spacing_y,
                held.header.spacing_z,
            ] = spacing_mm;
            held.header.opacity_reference_step_mm = opacity_reference_step_mm;
            held.header.depth_near_mm = near;
            held.header.depth_far_mm = far;
            held.geometry = geometry;
            held.depth = depth_mm;
            ctx.queue()
                .write_buffer(&held.params, 0, bytemuck::bytes_of(&held.header));
            if let Some(camera) = camera {
                ctx.queue()
                    .write_buffer(&held.camera, 0, bytemuck::bytes_of(&camera));
            }
            ctx.queue()
                .write_buffer(&held.clip, 0, &appearance.clip.uniform_bytes(&frame));
            if slot.ray_time_hold.is_empty() {
                core::mem::swap(&mut slot.ray_time_hold, &mut held.keys);
            } else {
                for key in held.keys.drain(..) {
                    self.residency.unpin(&key);
                }
            }
            for brick in bricks {
                self.residency.pin(&brick.key);
                held.keys.push(brick.key);
            }
            if let Some(state) = self.registry.state_mut(id) {
                state.frame = frame;
                state.dirty.data = true;
            }
            return Ok(());
        }
        let row_bytes = indirection_bytes(grid);
        let row = id.0;
        if self.residency.charge_indirection(row, row_bytes).is_err() {
            return Err(GraphError::ResourcePressure);
        }
        let device = ctx.device();
        let queue = ctx.queue();
        let (indirection, indirection_view) = create_indirection(device, grid);
        let atlas_view = bank.texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("ocelli brick atlas"),
            dimension: Some(wgpu::TextureViewDimension::D3),
            ..Default::default()
        });
        let texel_count = usize::try_from(capacity).map_err(|_| GraphError::RayUnavailable)?;
        let mut residency_upload = vec![0; texel_count];
        let residency = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ocelli ray residency"),
            size: wgpu::Extent3d {
                width: capacity,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Uint,
            usage: needed,
            view_formats: &[],
        });
        write_ray_flags(queue, &residency, &mut residency_upload, flags);
        let residency_view = residency.create_view(&wgpu::TextureViewDescriptor {
            label: Some("ocelli ray residency"),
            format: Some(wgpu::TextureFormat::R32Uint),
            dimension: Some(wgpu::TextureViewDimension::D2),
            ..Default::default()
        });
        let retained_camera = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|slot| slot.ray.as_ref())
            .and_then(|ray| ray.camera_state);
        let (depth_near_mm, depth_far_mm) = depth_band_for(retained_camera, depth_mm);
        let [cells_x, cells_y, _] = bank.cells;
        let header = RayHeader {
            axis: axis.code(),
            from_far: u32::from(from_far),
            dim_x: dims[0],
            dim_y: dims[1],
            dim_z: dims[2],
            steps,
            kind: 0,
            edge,
            atlas_cells_x: cells_x,
            atlas_cells_y: cells_y,
            ind_x: grid[0],
            ind_y: grid[1],
            ind_z: grid[2],
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
            spacing_x: spacing_mm[0],
            spacing_y: spacing_mm[1],
            spacing_z: spacing_mm[2],
            opacity_reference_step_mm,
            depth_near_mm,
            depth_far_mm,
            _pad3: 0.0,
            _pad4: 0.0,
        };
        let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli ray params"),
            contents: bytemuck::bytes_of(&header),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let slot = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        let target = self.ray_target(id, slot);
        let retained = slot
            .ray
            .as_ref()
            .and_then(|bound| bound.camera_state)
            .and_then(|camera| {
                camera
                    .uniform(geometry, target)
                    .map(|uniform| (camera, uniform))
            });
        let camera_uniform: RayCameraUniform =
            retained.map_or_else(bytemuck::Zeroable::zeroed, |(_, uniform)| uniform);
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli ray camera"),
            contents: bytemuck::bytes_of(&camera_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let opacity_bytes = appearance.opacity.uniform_bytes();
        let opacity_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli ray opacity"),
            contents: &opacity_bytes,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shade_bytes = appearance.shade.uniform_bytes();
        let shade_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli ray shade"),
            contents: &shade_bytes,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let clip_bytes = appearance.clip.uniform_bytes(&frame);
        let clip_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli ray clip"),
            contents: &clip_bytes,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let colour_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli ray colour"),
            contents: appearance
                .colour
                .uniform_bytes()
                .map_err(|_| GraphError::ColourUnavailable)?,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_uniform = {
            let slot = self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(GraphError::ViewportNotRebound)?;
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ocelli volume ray uniform"),
                layout: &self.volume_uniform_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: slot.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: slot.route_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&slot.modality_table_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: params_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: opacity_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: shade_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: clip_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: camera_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: colour_buffer.as_entire_binding(),
                    },
                ],
            })
        };
        let bind_source = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ocelli volume ray source"),
            layout: &pipeline.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&indirection_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&residency_view),
                },
            ],
        });
        let key_capacity = usize::try_from(self.residency.max_cells(format))
            .unwrap_or(0)
            .max(bricks.len());
        let mut keys = Vec::with_capacity(key_capacity);
        keys.extend(bricks.iter().map(|ready| ready.key));
        let mut binding = VolumeRayBinding {
            capacity,
            residency,
            indirection,
            indirection_upload: indirection_texels(grid),
            residency_upload,
            params: params_buffer,
            camera: camera_buffer,
            camera_state: retained.map(|(camera, _)| camera),
            geometry,
            signed,
            format,
            depth: depth_mm,
            header,
            row,
            opacity: opacity_buffer,
            colour: colour_buffer,
            shade: shade_buffer,
            clip: clip_buffer,
            bind_uniform,
            bind_source,
            keys,
        };
        let uniform_bytes = u64::try_from(core::mem::size_of::<RayHeader>()).unwrap_or(u64::MAX);
        if binding.residency.size().width != binding.capacity
            || binding.params.size() != uniform_bytes
            || binding.opacity.size() != 1024
            || binding.colour.size() != u64::try_from(RAY_COLOUR_BYTES).unwrap_or(u64::MAX)
            || binding.shade.size() != 16
            || binding.clip.size() != u64::try_from(CLIP_UNIFORM_BYTES).unwrap_or(u64::MAX)
        {
            self.residency.release_indirection(row);
            return Err(GraphError::RayUnavailable);
        }
        // Pin the new keys before the previous binding lets go of its own.
        let mut pinned = Vec::with_capacity(binding.keys.len());
        for key in &binding.keys {
            if !self.residency.pin(key) {
                for held in pinned {
                    self.residency.unpin(&held);
                }
                self.residency.release_indirection(row);
                return Err(GraphError::ResourcePressure);
            }
            pinned.push(*key);
        }
        let slot = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(GraphError::ViewportNotRebound)?;
        write_ray_indirection(
            &self.residency,
            queue,
            &binding.indirection,
            grid,
            &mut binding.indirection_upload,
            bricks,
        );
        if slot.ray_time_hold.is_empty() {
            slot.ray_time_hold.reserve(key_capacity);
        }
        if let Some(previous) = slot.ray.replace(binding) {
            if time_switch && slot.ray_time_hold.is_empty() {
                slot.ray_time_hold = previous.keys;
            } else {
                for key in &previous.keys {
                    self.residency.unpin(key);
                }
            }
        }
        slot.ray_capacity = Some(capacity);
        if let Some(state) = self.registry.state_mut(id) {
            state.frame = frame;
            state.dirty.data = true;
        }
        Ok(())
    }

    /// Release the previous temporal binding's pins after candidate presentation or rollback.
    pub fn finish_volume_time_transition(&mut self, id: ViewportId) {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) {
            for key in slot.ray_time_hold.drain(..) {
                self.residency.unpin(&key);
            }
        }
    }

    fn ray_target(&self, id: ViewportId, slot: &GpuSlot) -> [u32; 2] {
        let shared = self
            .volume_surface
            .as_ref()
            .and_then(|surface| surface.color(id));
        let attached = self
            .surfaces
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref);
        if let Some(shared) = shared {
            let size = shared.texture().size();
            return [size.width, size.height];
        }
        if let Some(attached) = attached {
            return [attached.width, attached.height];
        }
        let size = slot.target.texture().size();
        [size.width, size.height]
    }

    /// Validate and stage a 3D mesh beside this row's accepted mesh.
    /// `available` excludes other resource owners. The row's current
    /// retained bytes are charged here until candidate admission succeeds.
    ///
    /// # Errors
    /// Refuses unsupported tiers, incompatible targets, invalid geometry,
    /// and a candidate that cannot fit alongside the previous row.
    pub fn show_solid_surface(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        camera: &SolidSurfaceCamera,
        meshes: &[SolidSurfaceMesh<'_>],
        available: usize,
    ) -> Result<(), GraphError> {
        let index = self.solid_surface_target(id, camera.extent)?;
        let slot = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(GraphError::ViewportNotRebound)?;
        let previous = slot
            .solid_surface
            .as_ref()
            .map_or(0, SolidSurfaceRow::retained_bytes);
        let available = available
            .checked_sub(previous)
            .ok_or(SolidSurfaceError::Budget)?;
        let pipeline = self
            .solid_surface
            .as_ref()
            .ok_or(GraphError::SolidSurfaceUnavailable)?;
        let prepared = pipeline.stage(ctx.device(), camera, meshes, available)?;
        slot.solid_surface = Some(prepared);
        if let Some(state) = self.registry.state_mut(id) {
            state.dirty.data = true;
        }
        Ok(())
    }

    /// Update this row's camera uniform for the next graph submission.
    ///
    /// # Errors
    /// Refuses a missing surface or a camera that needs a different resize
    /// or patient pivot.
    pub fn set_solid_surface_camera(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        camera: &SolidSurfaceCamera,
    ) -> Result<(), GraphError> {
        let index = self.solid_surface_target(id, camera.extent)?;
        let row = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|slot| slot.solid_surface.as_ref())
            .ok_or(GraphError::SolidSurfaceUnavailable)?;
        row.set_camera(ctx.queue(), camera)?;
        if let Some(state) = self.registry.state_mut(id) {
            state.dirty.camera = true;
        }
        Ok(())
    }

    /// Prepare a depth attachment before moving a live surface to its new size.
    ///
    /// # Errors
    /// Refuses the device extent or a depth allocation beyond the remaining budget.
    pub fn prepare_solid_surface_depth(
        ctx: &GpuContext,
        extent: [u32; 2],
        available: usize,
    ) -> Result<SolidSurfaceDepth, GraphError> {
        SolidSurfaceDepth::prepare(ctx.device(), extent, available).map_err(Into::into)
    }

    /// Install the prepared depth while retaining the previous depth for rollback.
    ///
    /// # Errors
    /// Refuses an unbound row or an attachment that does not fit its new camera.
    pub fn replace_solid_surface_depth(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        depth: SolidSurfaceDepth,
        camera: &SolidSurfaceCamera,
    ) -> Result<SolidSurfaceDepth, GraphError> {
        let index = self.solid_surface_target(id, camera.extent)?;
        let row = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .and_then(|slot| slot.solid_surface.as_mut())
            .ok_or(GraphError::SolidSurfaceUnavailable)?;
        let old = row.replace_depth(depth, ctx.queue(), camera)?;
        if let Some(state) = self.registry.state_mut(id) {
            state.dirty.camera = true;
        }
        Ok(old)
    }

    /// Logical mesh bytes retained by this viewport on the live device.
    #[must_use]
    pub fn solid_surface_bytes(&self, id: ViewportId) -> Option<usize> {
        self.gpu
            .get(usize::try_from(id.0).ok()?)
            .and_then(Option::as_ref)?
            .solid_surface
            .as_ref()
            .map(SolidSurfaceRow::retained_bytes)
    }

    /// Stage a volume surface before registering its placeholder row.
    /// This lets an invalid or over-budget mesh refuse before any
    /// placeholder initialization writes enter the queue.
    ///
    /// # Errors
    /// Refuses a missing row or pipeline, an incompatible extent, a full
    /// graph, or any mesh or allocation refusal from the solid provider.
    pub fn prepare_volume_solid(
        &self,
        ctx: &GpuContext,
        prior: ViewportId,
        camera: &SolidSurfaceCamera,
        meshes: &[SolidSurfaceMesh<'_>],
        available: usize,
    ) -> Result<SolidSurfaceRow, GraphError> {
        if self.registry.states.iter().all(Option::is_some) {
            return Err(GraphError::CapacityExhausted);
        }
        let slot = self
            .gpu
            .get(usize::try_from(prior.0).map_err(|_| GraphError::UnknownViewport)?)
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        if self.ray_target(prior, slot) != camera.extent {
            return Err(GraphError::SolidSurfaceUnavailable);
        }
        self.solid_surface
            .as_ref()
            .ok_or(GraphError::SolidSurfaceUnavailable)?
            .stage(ctx.device(), camera, meshes, available)
            .map_err(Into::into)
    }

    /// Put a prepared volume surface in a fresh row, before moving the target
    /// from the row against which the surface was prepared.
    ///
    /// # Errors
    /// Refuses a missing slot, a non-solid pass, or an already staged solid.
    pub fn install_volume_solid(
        &mut self,
        id: ViewportId,
        prepared: SolidSurfaceRow,
    ) -> Result<(), GraphError> {
        if self.slot_state(id)?.pass.kind() != PassKind::SolidSurface {
            return Err(GraphError::SolidSurfaceUnavailable);
        }
        let slot = self
            .gpu
            .get_mut(usize::try_from(id.0).map_err(|_| GraphError::UnknownViewport)?)
            .and_then(Option::as_mut)
            .ok_or(GraphError::ViewportNotRebound)?;
        if slot.solid_surface.is_some() {
            return Err(GraphError::SolidSurfaceUnavailable);
        }
        slot.solid_surface = Some(prepared);
        Ok(())
    }

    /// Logical device resources and queued initial upload staging for the
    /// volume solid row's two unit placeholders and generic graph slot.
    /// Includes a conservative aligned staging row for each texture write.
    #[must_use]
    pub fn solid_surface_placeholder_cost(&self) -> Option<(usize, usize)> {
        let target = usize::try_from(self.format.block_copy_size(None)?).ok()?;
        let uniforms = size_of::<VoiParams>()
            + size_of::<ModalityRoute>()
            + size_of::<ColourParams>()
            + size_of::<DeviceCamera>();
        // R32Float source, R32Float modality, RGBA8 colour, and R8 mask.
        let retained = target.checked_add(uniforms + 4 + 4 + 4 + 1)?;
        let copy_row = usize::try_from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT).ok()?;
        Some((retained, uniforms.checked_add(copy_row.checked_mul(2)?)?))
    }

    /// Solid mesh device bytes and their possible mapped upload copies.
    /// CPU draw descriptors are excluded when a row is removed.
    #[must_use]
    pub fn solid_surface_queue_bytes(&self, id: ViewportId) -> Option<(usize, usize)> {
        self.gpu
            .get(usize::try_from(id.0).ok()?)?
            .as_ref()?
            .solid_surface
            .as_ref()
            .map(SolidSurfaceRow::queue_bytes)
    }

    /// Uniform bytes written by one camera change of this solid.
    #[must_use]
    pub fn solid_surface_camera_upload_bytes(&self, id: ViewportId) -> Option<usize> {
        self.gpu
            .get(usize::try_from(id.0).ok()?)?
            .as_ref()?
            .solid_surface
            .as_ref()?
            .camera_upload_bytes()
    }

    /// Count present solid rows from the graph, including a row which has yet
    /// to receive its mesh. The canvas owns every unit placeholder in this
    /// graph. A provisional row still occupies its bytes if rollback refuses.
    #[must_use]
    pub fn volume_solid_active_bytes(&self) -> Option<usize> {
        let (placeholder, _) = self.solid_surface_placeholder_cost()?;
        self.registry
            .states
            .iter()
            .enumerate()
            .filter(|(_, state)| {
                state
                    .as_ref()
                    .is_some_and(|state| state.pass.kind() == PassKind::SolidSurface)
            })
            .try_fold(0_usize, |total, (index, _)| {
                // Recovery keeps a registration until reattach removes
                // it. The dead device's GPU slot is already gone.
                let Some(slot) = self.gpu.get(index).and_then(Option::as_ref) else {
                    return Some(total);
                };
                let mesh = slot
                    .solid_surface
                    .as_ref()
                    .map_or(0, SolidSurfaceRow::retained_bytes);
                total.checked_add(placeholder)?.checked_add(mesh)
            })
    }

    fn solid_surface_target(&self, id: ViewportId, extent: [u32; 2]) -> Result<usize, GraphError> {
        if self.tier == Tier::Cpu {
            return Err(GraphError::TierCUnavailable);
        }
        let state = self.slot_state(id)?;
        let index = usize::try_from(id.0).map_err(|_| GraphError::UnknownViewport)?;
        let slot = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        if state.pass.kind() != PassKind::SolidSurface
            || self.ray_target(id, slot) != extent
            || (!state.surface_bound
                && slots_on_texture(&self.registry, &self.gpu, slot.target.texture())
                    .any(|other| other != index))
        {
            return Err(GraphError::SolidSurfaceUnavailable);
        }
        Ok(index)
    }

    /// Set the fitted orthographic ray grid for a bound volume.
    ///
    /// A valid repeat skips the write and leaves the row clean. An accepted
    /// change writes only the fixed camera uniform and dirties that row.
    ///
    /// # Errors
    ///
    /// Returns a named refusal for an unknown viewport, a missing ray,
    /// or a camera that cannot represent the bound geometry and extent.
    pub fn set_volume_ray_camera(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        camera: VolumeRayCamera,
    ) -> Result<(), GraphError> {
        let state = self.slot_state(id)?;
        if !matches!(state.pass, Pass::VolumeRaycast(_)) {
            return Err(GraphError::RayUnavailable);
        }
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        let slot = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        let target = self.ray_target(id, slot);
        let ray = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .and_then(|slot| slot.ray.as_mut())
            .ok_or(GraphError::RayUnavailable)?;
        let uniform = camera
            .uniform(ray.geometry, target)
            .ok_or(GraphError::RayCameraUnavailable)?;
        let camera_changed = ray.camera_state != Some(camera);
        if camera_changed {
            ctx.queue()
                .write_buffer(&ray.camera, 0, bytemuck::bytes_of(&uniform));
            ray.camera_state = Some(camera);
        }
        // F-122. The depth band follows the camera, so a camera change with an
        // accepted Depth position rewrites the same interval the worker
        // selected with. A full-volume view keeps the wide band.
        let (near, far) = depth_band_for(Some(camera), ray.depth);
        let band_changed = ray.header.depth_near_mm.to_bits() != near.to_bits()
            || ray.header.depth_far_mm.to_bits() != far.to_bits();
        if band_changed {
            ray.header.depth_near_mm = near;
            ray.header.depth_far_mm = far;
            ctx.queue()
                .write_buffer(&ray.params, 0, bytemuck::bytes_of(&ray.header));
        }
        if (camera_changed || band_changed)
            && let Some(state) = self.registry.state_mut(id)
        {
            state.dirty.camera = true;
        }
        Ok(())
    }

    /// Orthographic camera retained by the current ray binding, if present.
    #[must_use]
    pub fn held_volume_ray_camera(&self, id: ViewportId) -> Option<VolumeRayCamera> {
        let index = usize::try_from(id.0).ok()?;
        self.gpu.get(index)?.as_ref()?.ray.as_ref()?.camera_state
    }

    /// Is the ray's configured surface already presenting the requested
    /// extent? A failed copy keeps its row dirty even when the camera and
    /// dimensions match.
    #[must_use]
    pub fn volume_ray_surface_settled(&self, id: ViewportId, extent: [u32; 2]) -> bool {
        self.volume_ray_surface_matches(id, extent)
            && self.slot_state(id).is_ok_and(|state| !state.dirty.any())
    }

    /// Check the ray camera and configured surface extent before a write.
    /// A dirty row can still own the target and be eligible for a retry.
    #[must_use]
    pub fn volume_ray_surface_matches(&self, id: ViewportId, extent: [u32; 2]) -> bool {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        self.slot_state(id).is_ok_and(|state| state.surface_bound)
            && self
                .held_volume_ray_camera(id)
                .is_some_and(|camera| camera.extent == extent)
            && self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .is_some_and(|slot| self.ray_target(id, slot) == extent)
    }

    /// Test a ray camera against a prospective target before resizing the
    /// surface. This leaves both the current binding and its camera alone.
    #[must_use]
    pub fn volume_ray_camera_fits(
        &self,
        id: ViewportId,
        camera: &VolumeRayCamera,
        target: [u32; 2],
    ) -> bool {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        self.gpu
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|slot| slot.ray.as_ref())
            .is_some_and(|ray| camera.uniform(ray.geometry, target).is_some())
    }

    /// Select display colour for a bound volume ray. An equal selection is
    /// idle. A change writes only the preallocated colour uniform.
    ///
    /// # Errors
    /// [`GraphError::TierCUnavailable`] on tier C, or the viewport, binding
    /// or preset refusal before writing any bytes.
    pub fn set_volume_ray_colour(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        colour: VolumeRayColour,
    ) -> Result<(), GraphError> {
        self.update_ray_appearance(ctx, id, |next| {
            next.colour = colour;
            Ok(())
        })
    }

    /// Write the opacity uniform for a bound volume ray.
    ///
    /// The buffer was created by [`RenderGraph::bind_volume_ray`]. This call
    /// replaces its bytes and does not create a second buffer. It does not
    /// increment [`RenderGraph::brick_uploads`], [`RenderGraph::uploads`] or
    /// [`RenderGraph::lut_uploads`], and it does not write a brick texture.
    /// The same bytes are a no-op, so a repeated call does not mark the
    /// viewport dirty again.
    ///
    /// Tier C returns [`GraphError::TierCUnavailable`] before a sample is
    /// read and before the uniform is written. A table this method refuses
    /// is refused by [`crate::opacity::OpacityTable::from_entries`] before
    /// the call, so the previous uniform stays.
    ///
    /// # Errors
    ///
    /// [`GraphError::TierCUnavailable`] on tier C.
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    /// [`GraphError::PassHasNoUniform`] for a pass that is not a volume ray.
    /// [`GraphError::ViewportNotRebound`] when a rebuild has not yet
    /// recreated the slot. [`GraphError::RayUnavailable`] when the ray has
    /// not been bound, in which case nothing is written.
    pub fn set_opacity(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        table: &OpacityTable,
    ) -> Result<(), GraphError> {
        self.update_ray_appearance(ctx, id, |next| {
            next.opacity = *table;
            Ok(())
        })
    }

    /// Write the shade uniform for a bound volume ray.
    ///
    /// The buffer was created by [`RenderGraph::bind_volume_ray`]. This call
    /// replaces its bytes and does not create a second buffer. It does not
    /// increment [`RenderGraph::brick_uploads`], [`RenderGraph::uploads`] or
    /// [`RenderGraph::lut_uploads`], and it does not write a brick texture.
    /// The same bytes are a no-op, so a repeated call does not mark the
    /// viewport dirty again.
    ///
    /// Tier C returns [`GraphError::TierCUnavailable`] before a sample is
    /// read and before the uniform is written. A pair this method would
    /// refuse is refused by [`crate::shade::ShadeWeights::from_weights`]
    /// before the call, so the previous uniform stays. A call before the
    /// ray is bound returns [`GraphError::RayUnavailable`] and does not
    /// store the weights, so the later bind stays unlit.
    ///
    /// # Errors
    ///
    /// [`GraphError::TierCUnavailable`] on tier C.
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    /// [`GraphError::PassHasNoUniform`] for a pass that is not a volume ray.
    /// [`GraphError::ViewportNotRebound`] when a rebuild has not yet
    /// recreated the slot. [`GraphError::RayUnavailable`] when the ray has
    /// not been bound, in which case nothing is written.
    pub fn set_shade(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        weights: &ShadeWeights,
    ) -> Result<(), GraphError> {
        self.update_ray_appearance(ctx, id, |next| {
            next.shade = *weights;
            Ok(())
        })
    }

    /// Write the clip uniform for a bound volume ray.
    ///
    /// The buffer was created by [`RenderGraph::bind_volume_ray`]. This call
    /// replaces its bytes and does not create a second buffer. It does not
    /// increment [`RenderGraph::brick_uploads`], [`RenderGraph::uploads`] or
    /// [`RenderGraph::lut_uploads`], and it does not write a brick texture.
    /// The same bytes are a no-op, so a repeated call does not mark the
    /// viewport dirty again. A call before the ray is bound returns
    /// [`GraphError::RayUnavailable`] and does not store the planes, so the
    /// later bind stays empty.
    ///
    /// Tier C returns [`GraphError::TierCUnavailable`] before a sample is
    /// read and before the uniform is written. More than six planes, a
    /// non-finite component, or a zero-length normal leaves the previous list
    /// unchanged and does not write the uniform.
    ///
    /// # Errors
    ///
    /// [`GraphError::TierCUnavailable`] on tier C.
    /// [`GraphError::UnknownViewport`] for an id this graph never issued.
    /// [`GraphError::PassHasNoUniform`] for a pass that is not a volume ray.
    /// [`GraphError::ViewportNotRebound`] when a rebuild has not yet
    /// recreated the slot. [`GraphError::RayUnavailable`] when the ray has
    /// not been bound. [`GraphError::ClipCount`], [`GraphError::ClipNotFinite`]
    /// and [`GraphError::ClipZeroNormal`] when the list itself is refused.
    pub fn set_clip_planes(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        planes: &[crate::clip::ClipPlane],
    ) -> Result<(), GraphError> {
        self.update_ray_appearance(ctx, id, |next| {
            next.clip = ClipList::from_planes(planes).map_err(clip_error)?;
            Ok(())
        })
    }

    /// Update the complete appearance of one bound volume ray. All values
    /// are admitted before any write. Equal settings do not dirty the row.
    ///
    /// # Errors
    /// The same viewport, binding, tier, colour and clip refusals as the
    /// individual setters. A refusal leaves every previous uniform held.
    pub fn set_volume_ray_appearance(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        opacity: &OpacityTable,
        colour: VolumeRayColour,
        shade: &ShadeWeights,
        planes: &[crate::clip::ClipPlane],
    ) -> Result<(), GraphError> {
        self.update_ray_appearance(ctx, id, |next| {
            *next = RayAppearance {
                opacity: *opacity,
                colour,
                shade: *shade,
                clip: ClipList::from_planes(planes).map_err(clip_error)?,
            };
            Ok(())
        })
    }

    fn update_ray_appearance(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        edit: impl FnOnce(&mut RayAppearance) -> Result<(), GraphError>,
    ) -> Result<(), GraphError> {
        if self.tier == Tier::Cpu {
            return Err(GraphError::TierCUnavailable);
        }
        let state = self.slot_state(id)?;
        if !matches!(state.pass, Pass::VolumeRaycast(_)) {
            return Err(GraphError::PassHasNoUniform);
        }
        let slot = self
            .gpu
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        let ray = slot.ray.as_ref().ok_or(GraphError::RayUnavailable)?;
        let previous = state.ray_appearance;
        let mut next = previous;
        edit(&mut next)?;
        let opacity_changed = !previous.opacity.same(&next.opacity);
        let shade_changed = !previous.shade.same(&next.shade);
        let clip_changed = !previous.clip.same(&next.clip);
        let colour = (previous.colour != next.colour)
            .then(|| next.colour.uniform_bytes())
            .transpose()
            .map_err(|_| GraphError::ColourUnavailable)?;
        if !opacity_changed && !shade_changed && !clip_changed && colour.is_none() {
            return Ok(());
        }
        let queue = ctx.queue();
        if opacity_changed {
            queue.write_buffer(&ray.opacity, 0, &next.opacity.uniform_bytes());
        }
        if shade_changed {
            queue.write_buffer(&ray.shade, 0, &next.shade.uniform_bytes());
        }
        if clip_changed {
            queue.write_buffer(&ray.clip, 0, &next.clip.uniform_bytes(&state.frame));
        }
        if let Some(bytes) = colour {
            queue.write_buffer(&ray.colour, 0, bytes);
        }
        if let Some(state) = self.registry.state_mut(id) {
            state.ray_appearance = next;
            state.dirty.data = true;
        }
        Ok(())
    }

    /// Upload each ready level-0 brick whose bytes changed.
    ///
    /// `adapter` is the one [`RenderGraph::upload_brick`] already requires.
    /// This graph does not store a second one. Tier C is refused by
    /// [`progressive::sync_ready_bricks`] before a cut and before a stamp
    /// write. A brick `ready_bricks` omits is not uploaded and is not filled
    /// with zeros. Recovery drops brick textures and their stamps, and the
    /// next sync uploads ready bricks again. An upload that replaces a
    /// resident key a volume ray is bound to keeps the cell index and the
    /// binding, and marks the viewport data-dirty for the next tick. A format
    /// change drops that ray, and the next tick is unavailable until
    /// [`RenderGraph::bind_volume_ray`] builds views of the new cell.
    ///
    /// # Errors
    ///
    /// [`ProgressError`]. Bricks uploaded before a later refusal stay
    /// resident, and their stamps stay. The refused brick is not stamped.
    pub fn sync_volume(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        volume_id: VolumeId,
        volume: &Volume,
    ) -> Result<ProgressReport, ProgressError> {
        let mut stamps = std::mem::take(&mut self.brick_stamps);
        let outcome = progressive::sync_ready_bricks(
            self.tier,
            &mut stamps,
            volume_id,
            volume,
            |key, brick| match self.upload_brick(ctx, adapter, key, brick) {
                Ok(()) => Ok(()),
                Err((brick, source)) => Err(ProgressError::Upload {
                    brick: Some(brick),
                    source,
                }),
            },
        );
        self.brick_stamps = stamps;
        outcome
    }

    fn stack_interpolation(&self, id: ViewportId) -> Option<Interpolation> {
        self.registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .map(|state| state.interpolation)
    }

    /// Upload one orthographic plane through the stack texture.
    ///
    /// `image` is the host reslice. This method does not sample the volume.
    /// Tier C is refused by [`ortho::present_plane`] before a sample is read.
    /// A linear stack mode returns [`OrthoError::SecondInterpolant`] before
    /// the image is read and does not change the selected mode. A successful
    /// upload records that the stored texture is an orthographic plane.
    /// [`RenderGraph::set_stack_interpolation`] then refuses linear until the
    /// next stack upload. Under [`Background::Refuse`] an absent sample is
    /// [`OrthoError::PlaneIncomplete`] and `upload_stored` is not called, so
    /// `uploads` and the previous texture stay. Under [`Background::Mask`]
    /// the absent texels are uploaded with the viewport route's placeholder
    /// value, see `ortho::absent_placeholder`, and a presence mask beside
    /// the texture, in the same upload, and the plane shader draws display
    /// byte 0 there after the LUT. `stamp` is the plane's identity, stored
    /// beside the texture on success, D2's lead ruling after slice D review
    /// pass 9, so the draw report reads the graph's `held_plane` accessor
    /// and never the request. A skipped `show_ortho` stores nothing and
    /// leaves the previous identity standing, and `None` names no plane,
    /// which the accessor answers as `None`.
    ///
    /// # Errors
    ///
    /// [`OrthoError`].
    pub fn show_ortho(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        image: &OrthoImage,
        background: Background,
        stamp: Option<PlaneStamp>,
    ) -> Result<(), OrthoError> {
        if self.stack_interpolation(id) == Some(Interpolation::Linear) {
            return Err(OrthoError::SecondInterpolant);
        }
        let tier = self.tier;
        // The placeholder must sit inside the declared route's accepted
        // range, so the plane reads the route this viewport registered. A
        // viewport this graph never issued keeps the constant placeholder
        // and the upload below refuses with `UnknownViewport`.
        let route = self
            .registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .map(|state| state.route)
            .unwrap_or(StoredRoute::PreApplied);
        ortho::present_plane(tier, image, background, route, |samples, mask| {
            self.upload_stored_present(
                ctx,
                adapter,
                id,
                image.width,
                image.height,
                samples,
                Some(mask),
                stamp,
            )
        })?;
        if let Some(state) = self.registry.state_mut(id) {
            state.orthographic = true;
        }
        Ok(())
    }

    /// Draw a level-0 plane computed on this device. The producer records
    /// sample and presence copies but leaves submission to the graph.
    ///
    /// Returns `None` when the producer or stored format cannot serve this
    /// plane. An unpresented candidate leaves the last upload and camera in
    /// place, including when other viewports draw in the same tick.
    ///
    /// # Errors
    ///
    /// Refuses an invalid viewport, extent or camera.
    pub fn draw_resliced_ortho(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        extent: [u32; 2],
        view: ([f32; 16], f64),
        stamp: PlaneStamp,
        produce: impl FnOnce(
            &Self,
            &wgpu::Texture,
            &wgpu::Texture,
            [f32; 2],
        ) -> Option<wgpu::CommandBuffer>,
    ) -> Result<Option<FrameOutcome>, GraphError> {
        let state = self.slot_state(id)?;
        if self.tier != Tier::A
            || !matches!(state.pass, Pass::Stack(_))
            || state.route != StoredRoute::PreApplied
            || state.interpolation != Interpolation::Nearest
            || state.stored_format != Some(wgpu::TextureFormat::R32Float)
        {
            return Ok(None);
        }
        let [width, height] = extent;
        let Ok(upload) = Upload::from_extent(
            width,
            height,
            ctx.device().limits().max_texture_dimension_2d,
        ) else {
            return Ok(None);
        };
        let index = usize::try_from(id.0).map_err(|_| GraphError::UnknownViewport)?;
        let slot = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(GraphError::ViewportNotRebound)?;
        let format = wgpu::TextureFormat::R32Float;
        let fitting = state.stored == Some(upload);
        let values = if let Some(held) = slot.stored.as_ref().filter(|_| fitting) {
            held.texture.clone()
        } else {
            create_stored_texture(ctx.device(), upload, format)
        };
        let presence = if fitting {
            slot.mask.clone()
        } else {
            new_presence_mask(ctx.device(), width, height)
        };
        let voi = voi_of(&state.pass);
        let Some(commands) = produce(self, &values, &presence, [voi.slope, voi.intercept]) else {
            return Ok(None);
        };
        let previous = (
            state.stored,
            state.stored_uploaded,
            state.orthographic,
            state.held_plane,
            state.content,
            state.content_stale,
            state.camera,
            state.dpr,
            state.dirty,
        );
        self.set_view(ctx, id, view.0, view.1)?;
        let next_binding = if fitting {
            None
        } else {
            let slot = self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(GraphError::ViewportNotRebound)?;
            let source = values.create_view(&wgpu::TextureViewDescriptor::default());
            let mask = presence.create_view(&wgpu::TextureViewDescriptor::default());
            let colour = slot
                .colour_texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            let bound = self.bind_source_group(ctx.device(), &source, &colour, &mask);
            Some((source, mask, bound))
        };
        let Some(state) = self.registry.state_mut(id) else {
            return Err(GraphError::UnknownViewport);
        };
        let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) else {
            return Err(GraphError::ViewportNotRebound);
        };
        let previous_overlay = slot.ortho_overlay.take();
        let all_present = slot.mask_all_present;
        let previous_binding = next_binding.map(|(source, mask, bound)| {
            (
                std::mem::replace(&mut slot.source, source),
                std::mem::replace(&mut slot.mask_view, mask),
                std::mem::replace(&mut slot.mask, presence),
                std::mem::replace(&mut slot.bind_source, bound),
                slot.stored.replace(StoredTexture {
                    texture: values,
                    width,
                    height,
                    format,
                }),
            )
        });
        slot.mask_all_present = false;
        state.stored = Some(upload);
        state.stored_uploaded = true;
        state.orthographic = true;
        state.held_plane = Some(stamp);
        state.content = ContentKind::PreApplied;
        state.content_stale = false;
        state.dirty.data = true;

        let outcome = self.tick_with_reslice(ctx, Some((index, commands)));
        if matches!(outcome, FrameOutcome::Submitted { .. })
            && self.frame_passes.get(index) == Some(&true)
        {
            return Ok(Some(outcome));
        }

        self.set_view(ctx, id, previous.6, previous.7)?;
        if let Some(state) = self.registry.state_mut(id) {
            (
                state.stored,
                state.stored_uploaded,
                state.orthographic,
                state.held_plane,
                state.content,
                state.content_stale,
                state.camera,
                state.dpr,
                state.dirty,
            ) = previous;
        }
        if let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) {
            slot.ortho_overlay = previous_overlay;
            slot.mask_all_present = all_present;
            if let Some(binding) = previous_binding {
                (
                    slot.source,
                    slot.mask_view,
                    slot.mask,
                    slot.bind_source,
                    slot.stored,
                ) = binding;
            }
        }
        Ok(Some(outcome))
    }

    /// Redraw the exact held orthographic plane and blend a prepared RGBA mask
    /// through its current fitted camera. Supplying no mask clears the layer.
    ///
    /// The previous overlay binding is restored if this viewport did not
    /// draw. The mask stays attached to this plane for window and camera draws.
    ///
    /// # Errors
    ///
    /// The plane, target or mask extent could not be bound.
    pub fn draw_ortho_overlay(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        stamp: PlaneStamp,
        bytes: Option<&[u8]>,
    ) -> Result<FrameOutcome, GraphError> {
        let state = self.slot_state(id)?;
        if !state.orthographic || state.held_plane != Some(stamp) {
            return Err(GraphError::OrthoOverlayUnavailable);
        }
        let extent = state.stored.ok_or(GraphError::OrthoOverlayUnavailable)?;
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if viewport_is_stale(&self.registry, &self.gpu, index) {
            return Err(GraphError::OrthoOverlayUnavailable);
        }
        let slot = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(GraphError::ViewportNotRebound)?;
        let binding = if let Some(bytes) = bytes {
            let row = extent
                .width()
                .checked_mul(4)
                .ok_or(GraphError::OrthoOverlayUnavailable)?;
            if u64::from(row) * u64::from(extent.height()) != bytes.len() as u64
                || self.ortho_overlay_pipeline.is_none()
            {
                return Err(GraphError::OrthoOverlayUnavailable);
            }
            let device = ctx.device();
            let size = wgpu::Extent3d {
                width: extent.width(),
                height: extent.height(),
                depth_or_array_layers: 1,
            };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ocelli orthographic overlay"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            ctx.queue().write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
                size,
            );
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ocelli orthographic overlay"),
                layout: &self.labelmap_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            });
            Some((stamp, bind))
        } else {
            None
        };
        let previous = std::mem::replace(&mut slot.ortho_overlay, binding);
        if let Some(state) = self.registry.state_mut(id) {
            state.dirty.segmentation = true;
        }
        let outcome = self.tick(ctx);
        if (!matches!(outcome, FrameOutcome::Submitted { .. })
            || !self.frame_passes.get(index).copied().unwrap_or(false))
            && let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut)
        {
            slot.ortho_overlay = previous;
        }
        Ok(outcome)
    }

    /// Prepare per-slice bindings through the orthographic overlay layout.
    ///
    /// # Errors
    ///
    /// The target is unavailable or the texture is incompatible.
    pub fn prepare_ortho_volume_overlay(
        &self,
        ctx: &GpuContext,
        texture: &wgpu::Texture,
        stack_layers: Box<[Option<u32>]>,
    ) -> Result<OrthoVolumeOverlay, GraphError> {
        let size = texture.size();
        if self.ortho_overlay_pipeline.is_none()
            || texture.format() != wgpu::TextureFormat::Rgba8Unorm
            || texture.dimension() != wgpu::TextureDimension::D2
            || texture.sample_count() != 1
            || !texture
                .usage()
                .contains(wgpu::TextureUsages::TEXTURE_BINDING)
            || stack_layers
                .iter()
                .flatten()
                .any(|&layer| layer >= size.depth_or_array_layers)
        {
            return Err(GraphError::OrthoOverlayUnavailable);
        }
        let device = ctx.device();
        let layers = (0..size.depth_or_array_layers)
            .map(|layer| {
                let view = texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                });
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ocelli prompt labelmap slice"),
                    layout: &self.labelmap_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    }],
                })
            })
            .collect();
        Ok(OrthoVolumeOverlay {
            layers,
            stack_layers,
            extent: [size.width, size.height],
        })
    }

    /// Atomically present a prepared volume overlay on the held acquired plane.
    ///
    /// # Errors
    ///
    /// The addressed plane or target stopped being available or failed to draw.
    pub fn present_ortho_volume_overlay(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        stamp: PlaneStamp,
        overlay: OrthoVolumeOverlay,
    ) -> Result<(), GraphError> {
        let state = self.slot_state(id)?;
        let extent = state.stored.ok_or(GraphError::OrthoOverlayUnavailable)?;
        if !state.orthographic
            || state.held_slab.is_some()
            || state.held_plane != Some(stamp)
            || overlay
                .binding(stamp, [extent.width(), extent.height()])
                .is_none()
        {
            return Err(GraphError::OrthoOverlayUnavailable);
        }
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if viewport_is_stale(&self.registry, &self.gpu, index) {
            return Err(GraphError::OrthoOverlayUnavailable);
        }
        let slot = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(GraphError::ViewportNotRebound)?;
        let previous = slot.ortho_volume_overlay.replace(overlay);
        if let Some(state) = self.registry.state_mut(id) {
            state.dirty.segmentation = true;
        }
        let outcome = self.tick(ctx);
        if matches!(outcome, FrameOutcome::Submitted { .. })
            && self.frame_passes.get(index).copied().unwrap_or(false)
        {
            return Ok(());
        }
        if let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) {
            slot.ortho_volume_overlay = previous;
        }
        Err(GraphError::OrthoOverlayUnavailable)
    }

    /// Drop a volume mask when the cell releases or changes source.
    pub fn release_ortho_volume_overlay(&mut self, id: ViewportId) {
        if let Some(slot) = self
            .gpu
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_mut)
        {
            slot.ortho_volume_overlay = None;
        }
    }

    /// Drop the optional mask when its volume cell releases the plane.
    pub fn release_ortho_overlay(&mut self, id: ViewportId) {
        if let Some(slot) = self
            .gpu
            .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_mut)
        {
            slot.ortho_overlay = None;
        }
    }

    /// The identity of the plane the stored texture last uploaded, what
    /// `show_ortho` stored beside it, D2's lead ruling after slice D review
    /// pass 9. The draw report reads this back after the tick, so the report
    /// names what the graph holds and never the request. `None` before the
    /// first ortho upload, after a stack upload replaced the plane, and
    /// wherever the stored texture was created or recreated zero-initialised
    /// or dropped, registration, `rebind_stored` and `install_recovered`
    /// among them, D2's pass 10 ruling, and when the upload's caller could
    /// not name the plane.
    pub fn held_plane(&self, id: ViewportId) -> Option<PlaneStamp> {
        self.registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .and_then(|state| state.held_plane)
    }

    /// Make a rejected orthographic upload ineligible for later frames.
    pub fn discard_ortho_upload(&mut self, id: ViewportId, stamp: PlaneStamp) {
        if let Some(state) = self.registry.state_mut(id)
            && state.held_plane == Some(stamp)
        {
            state.stored_uploaded = false;
            state.held_plane = None;
        }
    }

    /// Upload one host slab and select its compiled blend.
    ///
    /// Tier C is refused by [`slab::present_slab`] before a sample is read.
    /// An uncompiled blend, including labelmap edge, returns
    /// [`SlabError::BlendUnavailable`] and does not bind composite. A
    /// dimension above [`crate::caps::Caps::max_tex_3d`] returns
    /// [`SlabError::ExtentUnavailable`]. The tick encodes this viewport only
    /// after a successful upload. `uploads` does not change, and neither
    /// does [`RenderGraph::slab_stagings`] on the branches that stage
    /// nothing.
    ///
    /// Equal samples, step, index step, count, size and blend re-stage
    /// nothing: no new texture, and the data mark only, so a frame a stale
    /// clear wiped draws again. A blend change keeps the textures and marks
    /// data dirty. A failed upload drops the staged textures and keeps the
    /// last binding.
    ///
    /// `stamp` is the slab's identity, the plane request the slab slices,
    /// stored beside the binding on a full stage, D2's lead ruling in the
    /// pattern `show_ortho` and `held_plane` set. An equal request and a
    /// same-pixels blend change store nothing, keep the held blend in step,
    /// and rewrite the held plane when the request names one, because the
    /// pixels on screen are what that request asked for: slice 3a reads the
    /// drawn still index from it. A request that names none leaves the held
    /// identity standing, and `None` names no slab, which a full stage
    /// carrying it answers as `None` through [`RenderGraph::held_slab`].
    ///
    /// # Errors
    ///
    /// [`SlabError`].
    pub fn show_slab(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        image: &SlabImage,
        blend: BlendMode,
        stamp: Option<PlaneStamp>,
    ) -> Result<(), SlabError> {
        let max_tex_3d = ctx.caps().max_tex_3d;
        let viewport_is_slab = match self.slot_state(id) {
            Ok(state) => matches!(state.pass, Pass::Slab(_)),
            Err(_) => {
                return slab::present_slab(self.tier, true, blend, image, max_tex_3d, |_| {
                    Err(UploadError::UnknownViewport)
                });
            }
        };
        slab::present_slab(
            self.tier,
            viewport_is_slab,
            blend,
            image,
            max_tex_3d,
            |image| self.commit_slab(ctx, adapter, id, image, blend, stamp),
        )
    }

    fn commit_slab(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        id: ViewportId,
        image: &SlabImage,
        blend: BlendMode,
        stamp: Option<PlaneStamp>,
    ) -> Result<(), UploadError> {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if self.gpu.get(index).and_then(Option::as_ref).is_none() {
            return Err(UploadError::NotRebound);
        }
        // The incoming stamp is computed from the pass's current pair, so a
        // rescale change makes a same-image re-stage compare unequal and
        // re-stage with the new pair instead of returning early.
        let staged = {
            let state = self
                .registry
                .states
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(UploadError::UnknownViewport)?;
            let voi = voi_of(&state.pass);
            (voi.slope, voi.intercept)
        };
        let incoming = slab_stamp(image, blend, staged)?;
        let held = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|slot| slot.slab.as_ref())
            .map(|binding| binding.stamp.clone());
        if let Some(held) = held {
            if held == incoming {
                // Equal content re-stages nothing, but it marks data dirty so
                // a frame that a stale clear wiped draws again.
                self.mark_slab_blend(id, blend);
                // The pixels on screen are what this request asked for, so
                // an equal request that names a different plane rewrites
                // the held identity's plane: the drawn still index is read
                // from it. A request that names none leaves the identity
                // standing, and an identity a `None` stage cleared stays
                // cleared.
                if let Some(plane) = stamp
                    && let Some(state) = self.registry.state_mut(id)
                    && let Some(tag) = state.held_slab.as_mut()
                {
                    tag.plane = plane;
                }
                return Ok(());
            }
            if held.same_pixels(&incoming) {
                if let Some(binding) = self
                    .gpu
                    .get_mut(index)
                    .and_then(Option::as_mut)
                    .and_then(|slot| slot.slab.as_mut())
                {
                    binding.stamp.blend = blend;
                }
                // The same pixels re-staged nothing, but the blend moved, so
                // the held identity's blend stays in step with the stamp, and
                // a request that names a different plane rewrites the held
                // plane for the same reason the equal branch gives. The
                // plane request is not otherwise rewritten: a skipped stage
                // stores nothing and a request that names none leaves the
                // identity standing.
                if let Some(state) = self.registry.state_mut(id)
                    && let Some(tag) = state.held_slab.as_mut()
                {
                    tag.blend = blend;
                    if let Some(plane) = stamp {
                        tag.plane = plane;
                    }
                }
                self.mark_slab_blend(id, blend);
                return Ok(());
            }
        }
        let format = selected_stored_format(adapter.wgpu_adapter(), self.tier)?;
        let staged_binding = {
            let slot = self
                .gpu
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(UploadError::NotRebound)?;
            stage_slab(
                ctx,
                &self.slab_uniform_layout,
                &self.slab_source_layout,
                &slot.uniform,
                &slot.route_uniform,
                &slot.modality_table_view,
                &slot.camera,
                image,
                staged,
                format,
                incoming,
            )?
        };
        if let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) {
            slot.slab = Some(staged_binding);
        }
        // The stage succeeded, and the equal and same-pixels branches above
        // returned without reaching this, so the counter names exactly the
        // stagings that wrote textures.
        self.slab_stagings += 1;
        let thickness_mm = Self::slab_thickness_mm(image);
        if let Some(state) = self.registry.state_mut(id) {
            state.held_slab = stamp.map(|plane| SlabTag {
                plane,
                thickness_mm,
                blend,
                width: image.width,
                height: image.height,
                sample_count: image.sample_count,
            });
        }
        self.mark_slab_blend(id, blend);
        Ok(())
    }

    fn mark_slab_blend(&mut self, id: ViewportId, blend: BlendMode) {
        if let Some(state) = self.registry.state_mut(id) {
            if let Pass::Slab(pass) = &mut state.pass {
                pass.blend = blend;
            }
            state.dirty.data = true;
        }
    }

    /// Change the blend a slab row draws with, without staging anything.
    ///
    /// This replaces a host recompute on a blend change: the staged
    /// textures stay, the pass draws its compiled blend body over them, and
    /// the frame is a mark, so [`RenderGraph::slab_stagings`] does not
    /// move. The held identity's blend stays in step with the stamp.
    ///
    /// Tier C is refused by [`SlabError::TierCUnavailable`]. An uncompiled
    /// blend, and a known row that holds no slab binding to re-blend,
    /// return [`SlabError::BlendUnavailable`]. An id this graph never
    /// issued refuses [`SlabError::Upload`] with
    /// [`UploadError::UnknownViewport`], as [`RenderGraph::show_slab`]
    /// refuses it, so the refusal a caller records names the cause. Each
    /// refusal changes nothing.
    ///
    /// # Errors
    ///
    /// [`SlabError`].
    pub fn set_slab_blend(&mut self, id: ViewportId, blend: BlendMode) -> Result<(), SlabError> {
        if self.tier == Tier::Cpu {
            return Err(SlabError::TierCUnavailable);
        }
        if slab::slab_blend_code(blend).is_none() {
            return Err(SlabError::BlendUnavailable);
        }
        if self.slot_state(id).is_err() {
            // An id this graph never issued is `show_slab`'s unknown
            // viewport, not a blend question: the precedent distinguishes
            // the two, and `BlendUnavailable`'s own doc does not describe
            // an unknown id.
            return Err(SlabError::Upload(UploadError::UnknownViewport));
        }
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        let holds_slab = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|slot| slot.slab.as_ref())
            .is_some();
        if !holds_slab {
            // A known row with no slab binding has no slab blend to change.
            return Err(SlabError::BlendUnavailable);
        }
        if let Some(binding) = self
            .gpu
            .get_mut(index)
            .and_then(Option::as_mut)
            .and_then(|slot| slot.slab.as_mut())
        {
            binding.stamp.blend = blend;
        }
        if let Some(state) = self.registry.state_mut(id)
            && let Some(tag) = state.held_slab.as_mut()
        {
            tag.blend = blend;
        }
        self.mark_slab_blend(id, blend);
        Ok(())
    }

    /// The identity of the slab the slot's binding last staged, what
    /// `show_slab` stored beside it, in the pattern `held_plane` set. The
    /// draw report reads this back after the tick, so the report names what
    /// the graph holds and never the request a skipped stage left
    /// unanswered. `None` before the first staged slab, after a rebind or a
    /// device-loss rebuild dropped the binding, and for a stage whose
    /// caller named no slab.
    pub fn held_slab(&self, id: ViewportId) -> Option<SlabTag> {
        self.registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .and_then(|state| state.held_slab)
    }

    /// The span one staged slab's samples cover, in millimetres.
    ///
    /// The inclusive half window admits every integer `t` with
    /// `abs(t * step_mm) <= thickness_mm / 2`, so the first and the last of
    /// `sample_count` consecutive index steps sit
    /// `(sample_count - 1) * step_mm` apart, which for the odd counts that
    /// window returns is `2 * steps * step_mm`, the span
    /// `ocelli-volume`'s `Volume::slab_thickness_for` names (PS3.3
    /// C.7.6.2). Narrowed to the `f32` the tag carries.
    fn slab_thickness_mm(image: &SlabImage) -> f32 {
        let steps = image.sample_count.saturating_sub(1);
        ocelli_viewport::view::f32_from_f64(f64::from(steps) * image.step_mm)
    }

    /// The representation a composite overlay is showing.
    ///
    /// A new overlay is [`ocelli_seg::Representation::Labelmap`].
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] when the id was never registered.
    /// [`GraphError::NotOverlay`] for a stack, a slab or a volume.
    pub fn representation(&self, id: ViewportId) -> Result<ocelli_seg::Representation, GraphError> {
        let state = self.slot_state(id)?;
        match &state.pass {
            Pass::SegOverlay(_) => Ok(state.representation),
            _ => Err(GraphError::NotOverlay),
        }
    }

    /// Choose which representation the next matching show uploads.
    ///
    /// The same value keeps the overlay texture and does not mark dirt.
    /// A different value drops that texture and marks segmentation dirt.
    /// This call does not upload.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownViewport`] when the id was never registered.
    /// [`GraphError::NotOverlay`] for a stack, a slab or a volume.
    /// Those viewports are left unchanged.
    pub fn set_representation(
        &mut self,
        id: ViewportId,
        representation: ocelli_seg::Representation,
    ) -> Result<(), GraphError> {
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        let changed = {
            let state = self
                .registry
                .state_mut(id)
                .ok_or(GraphError::UnknownViewport)?;
            if !matches!(&state.pass, Pass::SegOverlay(_)) {
                return Err(GraphError::NotOverlay);
            }
            if state.representation == representation {
                false
            } else {
                state.representation = representation;
                state.dirty.segmentation = true;
                true
            }
        };
        if changed && let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) {
            slot.labelmap = None;
        }
        Ok(())
    }

    /// Upload one presented labelmap onto a composite segmentation viewport.
    ///
    /// Tier C is refused before the grid is read. A viewport that is not a
    /// `SegOverlay` is refused before the presenter runs. Composite uses the
    /// caller style. Labelmap edge projection forces outline without fill,
    /// so a fill request does not alias composite. A stack viewport does not
    /// gain an overlay. A presenter error uploads nothing.
    ///
    /// Equal bytes do not allocate a texture and do not mark dirt. A new
    /// image replaces the binding only after the texture exists, then sets
    /// segmentation and data dirt. The tick copies those bytes. It does not
    /// recompute the outline. `uploads` does not change.
    ///
    /// # Errors
    ///
    /// [`LabelmapDrawError`].
    pub fn show_labelmap(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        grid: &ocelli_seg::LabelGrid,
        lut: &ocelli_seg::LabelColourLut,
        style: ocelli_seg::LabelStyle,
    ) -> Result<(), LabelmapDrawError> {
        if self.tier == Tier::Cpu {
            return Err(LabelmapDrawError::TierCUnavailable);
        }
        let (blend, representation) = match self.slot_state(id) {
            Ok(state) => match &state.pass {
                Pass::SegOverlay(pass) => (pass.blend, state.representation),
                _ => return Err(LabelmapDrawError::NotOverlay),
            },
            Err(_) => return Err(LabelmapDrawError::UnknownViewport),
        };
        let edge = blend == BlendMode::LabelmapEdgeProjection;
        if blend != BlendMode::Composite && !edge {
            return Err(LabelmapDrawError::BlendUnavailable);
        }
        if representation != ocelli_seg::Representation::Labelmap {
            return Err(LabelmapDrawError::RepresentationMismatch);
        }
        let drawn = if edge {
            ocelli_seg::LabelStyle {
                fill: false,
                outline: true,
            }
        } else {
            style
        };
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if self.gpu.get(index).and_then(Option::as_ref).is_none() {
            return Err(LabelmapDrawError::NotRebound);
        }
        if !drawn.fill && !drawn.outline {
            let mut unused = [];
            return ocelli_seg::present_labelmap(grid, lut, drawn, &mut unused)
                .map_err(LabelmapDrawError::Present);
        }
        let width_us = usize::try_from(grid.width).map_err(|_| LabelmapDrawError::Extent)?;
        let height_us = usize::try_from(grid.height).map_err(|_| LabelmapDrawError::Extent)?;
        let pixels = width_us
            .checked_mul(height_us)
            .ok_or(LabelmapDrawError::Extent)?;
        let byte_len = pixels.checked_mul(4).ok_or(LabelmapDrawError::Extent)?;
        let mut bytes = vec![0_u8; byte_len];
        ocelli_seg::present_labelmap(grid, lut, drawn, &mut bytes)
            .map_err(LabelmapDrawError::Present)?;
        self.store_overlay(ctx, id, index, grid.width, grid.height, bytes)
    }

    /// Upload one presented contour onto a composite segmentation viewport.
    ///
    /// Tier C is refused before the points are read. The copy shader is the
    /// labelmap shader. It does not stroke and it does not fill.
    ///
    /// # Errors
    ///
    /// [`crate::contour::ContourDrawError`].
    pub fn show_contour(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        contour: &ocelli_seg::Contour,
        frame: &ocelli_seg::PlaneFrame,
        lut: &ocelli_seg::LabelColourLut,
        view: crate::contour::ContourView,
    ) -> Result<(), crate::contour::ContourDrawError> {
        if self.tier == Tier::Cpu {
            return Err(crate::contour::ContourDrawError::TierCUnavailable);
        }
        let (blend, representation) = match self.slot_state(id) {
            Ok(state) => match &state.pass {
                Pass::SegOverlay(pass) => (pass.blend, state.representation),
                _ => return Err(crate::contour::ContourDrawError::NotOverlay),
            },
            Err(_) => return Err(crate::contour::ContourDrawError::UnknownViewport),
        };
        if blend != BlendMode::Composite {
            return Err(crate::contour::ContourDrawError::BlendUnavailable);
        }
        if representation != ocelli_seg::Representation::Contour {
            return Err(crate::contour::ContourDrawError::RepresentationMismatch);
        }
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if self.gpu.get(index).and_then(Option::as_ref).is_none() {
            return Err(crate::contour::ContourDrawError::NotRebound);
        }
        let width_us =
            usize::try_from(view.width).map_err(|_| crate::contour::ContourDrawError::Extent)?;
        let height_us =
            usize::try_from(view.height).map_err(|_| crate::contour::ContourDrawError::Extent)?;
        let pixels = width_us
            .checked_mul(height_us)
            .ok_or(crate::contour::ContourDrawError::Extent)?;
        let byte_len = pixels
            .checked_mul(4)
            .ok_or(crate::contour::ContourDrawError::Extent)?;
        let mut bytes = vec![0_u8; byte_len];
        ocelli_seg::present_contour(contour, frame, lut, view.width, view.height, &mut bytes)
            .map_err(crate::contour::ContourDrawError::Present)?;
        self.store_overlay(ctx, id, index, view.width, view.height, bytes)
            .map_err(crate::contour::ContourDrawError::from_labelmap)
    }

    /// Upload one presented surface onto a composite segmentation viewport.
    ///
    /// Tier C is refused before the mesh is read. The copy shader is the
    /// labelmap shader. It does not test triangle coverage.
    ///
    /// # Errors
    ///
    /// [`crate::surface::SurfaceDrawError`].
    pub fn show_surface(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        mesh: &ocelli_seg::SurfaceMesh,
        frame: &ocelli_seg::PlaneFrame,
        lut: &ocelli_seg::LabelColourLut,
        view: crate::surface::SurfaceView,
    ) -> Result<(), crate::surface::SurfaceDrawError> {
        if self.tier == Tier::Cpu {
            return Err(crate::surface::SurfaceDrawError::TierCUnavailable);
        }
        let (blend, representation) = match self.slot_state(id) {
            Ok(state) => match &state.pass {
                Pass::SegOverlay(pass) => (pass.blend, state.representation),
                _ => return Err(crate::surface::SurfaceDrawError::NotOverlay),
            },
            Err(_) => return Err(crate::surface::SurfaceDrawError::UnknownViewport),
        };
        if blend != BlendMode::Composite {
            return Err(crate::surface::SurfaceDrawError::BlendUnavailable);
        }
        if representation != ocelli_seg::Representation::Surface {
            return Err(crate::surface::SurfaceDrawError::RepresentationMismatch);
        }
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        if self.gpu.get(index).and_then(Option::as_ref).is_none() {
            return Err(crate::surface::SurfaceDrawError::NotRebound);
        }
        let width_us =
            usize::try_from(view.width).map_err(|_| crate::surface::SurfaceDrawError::Extent)?;
        let height_us =
            usize::try_from(view.height).map_err(|_| crate::surface::SurfaceDrawError::Extent)?;
        let pixels = width_us
            .checked_mul(height_us)
            .ok_or(crate::surface::SurfaceDrawError::Extent)?;
        let byte_len = pixels
            .checked_mul(4)
            .ok_or(crate::surface::SurfaceDrawError::Extent)?;
        let mut bytes = vec![0_u8; byte_len];
        ocelli_seg::present_surface(mesh, frame, lut, view.width, view.height, &mut bytes)
            .map_err(crate::surface::SurfaceDrawError::Present)?;
        self.store_overlay(ctx, id, index, view.width, view.height, bytes)
            .map_err(crate::surface::SurfaceDrawError::from_labelmap)
    }

    fn store_overlay(
        &mut self,
        ctx: &GpuContext,
        id: ViewportId,
        index: usize,
        width: u32,
        height: u32,
        bytes: Vec<u8>,
    ) -> Result<(), LabelmapDrawError> {
        let same = self
            .gpu
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|slot| slot.labelmap.as_ref())
            .is_some_and(|held| held.same_bytes(width, height, &bytes));
        if same {
            return Ok(());
        }
        let staged = crate::labelmap::stage(&self.labelmap_layout, ctx, width, height, bytes)?;
        let Some(slot) = self.gpu.get_mut(index).and_then(Option::as_mut) else {
            return Err(LabelmapDrawError::NotRebound);
        };
        slot.labelmap = Some(staged);
        if let Some(state) = self.registry.state_mut(id) {
            state.dirty.segmentation = true;
            state.dirty.data = true;
        }
        Ok(())
    }

    /// Reinstall the resources a recovery rebuilt, marking every viewport
    /// fully dirty because every GPU object the old device owned is gone.
    pub fn install_recovered(&mut self, ctx: &GpuContext, recovered: &Recovered) {
        // `recovered.graph` reports what the rebuild counted, and a graph
        // that registered nothing there still cannot keep this graph's
        // per-viewport objects, which belonged to the dead device all the
        // same. There is no silent return: installing always drops them.
        // `recovered.caps` is the tier `open` copied from the same adapter.
        // Recovery does not resolve a tier.
        self.tier = recovered.caps.tier;
        let compiled = Self::compile(ctx, self.tier, self.format);
        self.uniform_layout = compiled.uniform_layout;
        self.source_layout = compiled.source_layout;
        self.volume_uniform_layout = compiled.volume_uniform_layout;
        self.ray_sources = None;
        self.slab_uniform_layout = compiled.slab_uniform_layout;
        self.slab_source_layout = compiled.slab_source_layout;
        self.labelmap_layout = compiled.labelmap_layout;
        self.ortho_overlay_pipeline = compiled.ortho_overlay_pipeline;
        self.keys = compiled.keys;
        self.pipelines = compiled.pipelines;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.stack_pipeline_sha256 = compiled.stack_pipeline_sha256;
        }
        if self.solid_surface.is_some() {
            self.install_solid_surface_pipeline(ctx);
        }
        // Every per-viewport object was created on the dead device: the
        // uniform buffers, both bind groups, the stored-sample texture, the
        // colour table texture, the labelmap texture and the caller's views
        // as bound. The representation choice stays with the pass. The next
        // matching show after `rebind` uploads the overlay again.
        // They are dropped here, not carried into a pass on the new device.
        // The registry keeps each pass, its last uniform values, the camera
        // floats, the stored extent, the colour table bytes and the opacity
        // table. The caller re-supplies a
        // caller-owned source through `rebind`, or recreates an owned texture
        // through `rebind_stored`. Either restore writes the colour bytes
        // again and does not increment `lut_uploads`. The next
        // `bind_volume_ray` writes the remembered opacity table, the
        // remembered shade weights and the remembered clip planes into new
        // uniforms and does not increment `brick_uploads`. The next bind
        // also replaces the patient frame from the source it is given.
        // Surfaces were configured on the dead device. The frame texture is
        // dropped before the surface it came from. The shell still holds the
        // canvases and supplies them again through `bind_surface`.
        // A viewport with no rebound slot reports unavailable in the tick
        // and keeps its dirt.
        // Brick textures were created on the dead device. They are dropped
        // here and `brick_uploads` is not incremented. The stamps of those
        // bytes are dropped with them, so the next `sync_volume` uploads
        // ready bricks again. The caller supplies the bricks through
        // `upload_brick`.
        for slot in self.gpu.iter_mut() {
            *slot = None;
        }
        self.fusion = None;
        self.fusion_surface = None;
        self.volume_surface = None;
        self.brick_stamps.clear();
        self.stamp_pool.clear();
        self.brick_extents.clear();
        self.atlas_banks.clear();
        self.residency.clear();
        for held in &mut self.frame_textures {
            *held = None;
        }
        for held in &mut self.surfaces {
            *held = None;
        }
        for state in self.registry.states.iter_mut().flatten() {
            state.dirty = Dirty::full();
            // The surfaces were dropped with the dead device and the shell
            // re-binds them, so the bound state clears with them.
            state.surface_bound = false;
            // The stored textures were dropped with the dead device too, so
            // a stored row holds no upload until its rebind and the caller's
            // next upload, S4's ruling. The plane identity clears with them,
            // D2's pass 10 ruling: the accessor never names a plane a
            // dropped texture did not keep.
            state.stored_uploaded = false;
            state.held_plane = None;
            // The slab bindings belonged to the dead device with the rest
            // of the per-viewport objects, so no row holds an identity
            // for a binding that no longer exists.
            state.held_slab = None;
        }
    }

    /// Place `SlotState::surface_bound` for a grouping fixture.
    ///
    /// The fixtures hold no bound object, because a native surface needs a
    /// window handle the harness cannot fabricate, and the plan sanctions
    /// placing the flag through the registry. The tick's grouping assert
    /// reads both directions, so a flag without an object is a violation
    /// everywhere except this sanctioned seam: the helper records the index
    /// so the assert exempts exactly the fixture placements.
    #[cfg(test)]
    fn place_surface_bound_for_fixture(&mut self, index: usize) {
        if let Some(Some(state)) = self.registry.states.get_mut(index) {
            state.surface_bound = true;
        }
        self.test_surface_exemptions.push(index);
    }

    /// Whether `index` is a sanctioned fixture placement of the bound flag.
    #[cfg(test)]
    fn surface_flag_exempt(&self, index: usize) -> bool {
        self.test_surface_exemptions.contains(&index)
    }

    /// No fixture seam exists outside a test build, so nothing is exempt.
    #[cfg(not(test))]
    fn surface_flag_exempt(&self, _index: usize) -> bool {
        false
    }

    /// One frame tick, driven by the caller's requestAnimationFrame.
    ///
    /// Reads the device state once, encodes each dirty viewport once in
    /// registration order into one encoder, and submits exactly once. Dirt
    /// clears only after a successful encode. A viewport that cannot be
    /// encoded, because its pass has no compiled pipeline, a binding it
    /// needs is missing, or it is a stored row with no upload yet, keeps
    /// its dirt and is reported unavailable.
    ///
    /// A viewport with a surface draws into `get_current_texture` for this
    /// tick. `present` runs after the single submit, once per acquired
    /// texture, not per viewport inside the encoder. A surface that does not
    /// yield a texture keeps its dirt and is not drawn into the caller-supplied
    /// view. A viewport with no surface keeps that view.
    pub fn tick(&mut self, ctx: &GpuContext) -> FrameOutcome {
        self.tick_with_reslice(ctx, None)
    }

    fn tick_with_reslice(
        &mut self,
        ctx: &GpuContext,
        reslice: Option<(usize, wgpu::CommandBuffer)>,
    ) -> FrameOutcome {
        if matches!(ctx.state(), crate::gpu::DeviceState::Lost(_)) {
            self.discard_frame_textures();
            return FrameOutcome::DeviceLost;
        }
        // The acquisition and the colour attachment read the attached
        // surface and the grouping reads the bound flag, so the two must
        // agree in both directions: an attached surface is marked bound,
        // and a marked bound viewport has an attached surface.
        // `bind_surface` writes both together, the dead-device rebuild
        // clears both together, and `move_surface` moves both together.
        // The surface grouping fixture is the one sanctioned placement of
        // the flag without an object, and its index is in the exemption
        // set the placement helper records and the handover transfers.
        debug_assert!(
            self.surfaces.iter().enumerate().all(|(index, attached)| {
                let bound = self
                    .registry
                    .states
                    .get(index)
                    .and_then(Option::as_ref)
                    .is_some_and(|state| state.surface_bound);
                let shared = self.volume_surface.as_ref().is_some_and(|surface| {
                    surface
                        .color(ViewportId(u32::try_from(index).unwrap_or(u32::MAX)))
                        .is_some()
                });
                ((attached.is_some() || shared) == bound) || self.surface_flag_exempt(index)
            }),
            "surface grouping: an attached surface must be marked bound and a marked bound viewport must have an attached surface"
        );
        let fusion_row = self
            .fusion_surface
            .as_ref()
            .and_then(|pass| usize::try_from(pass.target.viewport.0).ok());
        let fusion_due = self.fusion.as_ref().is_some_and(FusionGpu::needs_encode);
        let fusion_copy = fusion_row.filter(|&index| {
            self.fusion_surface.as_ref().is_some_and(|pass| {
                self.fusion_surface_extent(pass.target.viewport) == Some(pass.target.extent)
                    && (fusion_due
                        || pass.drawn != Some(pass.stamp)
                        || self
                            .registry
                            .states
                            .get(index)
                            .and_then(Option::as_ref)
                            .is_some_and(|state| state.dirty.any()))
            })
        });
        let mut first_unavailable: Option<ViewportId> = None;
        let mut any_encodable = false;
        for (index, state) in self.registry.states.iter().enumerate() {
            if fusion_row == Some(index) {
                continue;
            }
            let Some(state) = state else { continue };
            if !state.dirty.any() || (self.volume_surface.is_some() && !state.surface_bound) {
                continue;
            }
            let key = PipelineKey {
                pass: state.pass.kind(),
                blend: state.pass.blend(),
                tier: self.tier,
            };
            let slot = self.gpu.get(index).and_then(Option::as_ref);
            let rebound = slot.is_some();
            let ready = gpu_binding_ready(state.pass.kind(), state, slot);
            if self.pipeline(&key, PipelineFamily::Fragment).is_some() && rebound && ready {
                any_encodable = true;
            } else if first_unavailable.is_none() {
                first_unavailable = Some(ViewportId(u32::try_from(index).unwrap_or(u32::MAX)));
            }
        }
        let detached_fusion_due = fusion_row.is_none() && fusion_due;
        if !any_encodable && fusion_copy.is_none() && !detached_fusion_due {
            // No encoder is created for a frame that cannot encode, so
            // nothing unfinished is dropped.
            return match first_unavailable {
                Some(viewport) => FrameOutcome::Unavailable { viewport },
                None => FrameOutcome::Noop,
            };
        }
        let shared_frame = match self.volume_surface.as_ref() {
            Some(surface) => match surface.acquire() {
                Some(texture) => Some(texture),
                None => return FrameOutcome::Noop,
            },
            None => None,
        };
        if self.volume_surface.is_none() {
            self.mark_shared_targets();
            self.acquire_dirty_surfaces(fusion_row, fusion_copy);
        }
        self.encode_frame(ctx, first_unavailable, shared_frame, fusion_copy, reslice)
    }

    fn discard_frame_textures(&mut self) {
        for held in &mut self.frame_textures {
            *held = None;
        }
    }

    /// Mark every viewport rendering into a recompositing target dirty for
    /// this frame.
    ///
    /// The story row's rule: dirt on one layer of a shared render target
    /// reaches every layer. For every texture that more than one grouped
    /// viewport renders into, every grouped viewport rendering into it is
    /// marked when any grouped viewport on the texture is stale, or is
    /// dirty and encodable. The frame then redraws every layer of the
    /// texture in index order, and the load op's grouped branch makes the
    /// first pass encoded into it clear while every later pass loads, so a
    /// fresh slab is never wiped by a base layer that clears beneath it.
    /// Dirt alone on a viewport that cannot encode triggers no mark, so a
    /// never-ready co-viewport cannot re-mark its clean neighbours on
    /// frames that cannot use it. Staleness remains a separate trigger: a
    /// stale viewport on the texture marks the target whether or not that
    /// viewport can itself encode, the existing unavailable Mip-stack case
    /// the stale branch already serves.
    ///
    /// A surface-bound viewport is skipped both ways. It draws into the
    /// texture it acquires, which no other viewport renders into, so its
    /// dirt marks no co-target, and no co-target's state marks it.
    ///
    /// This runs after the frame is known to encode and before the surface
    /// textures are acquired. A tick that returns before the encode marks
    /// nothing. The single pass is correct because a mark written during
    /// the pass only lands on slots of the same texture, and a texture
    /// with no initial dirt or staleness never gains one.
    fn mark_shared_targets(&mut self) {
        let tier = self.tier;
        let RenderGraph {
            registry,
            gpu,
            pipelines,
            keys,
            ..
        } = self;
        for index in 0..gpu.len() {
            if gpu.get(index).and_then(Option::as_ref).is_none() {
                continue;
            }
            let bound = registry
                .states
                .get(index)
                .and_then(Option::as_ref)
                .is_some_and(|state| state.surface_bound);
            if bound {
                continue;
            }
            let recomposites = target_is_stale(registry, gpu, index)
                || target_has_encodable_dirt(registry, gpu, pipelines, keys, tier, index);
            if !recomposites {
                continue;
            }
            if let Some(state) = registry.states.get_mut(index).and_then(Option::as_mut) {
                state.dirty.data = true;
            }
        }
    }

    /// Acquire a current texture for each dirty surface viewport that can encode.
    ///
    /// Success and Suboptimal are both drawable. Every other status drops the
    /// result, which discards it, and leaves the slot empty so the encode
    /// skips that viewport without clearing its dirt.
    fn acquire_dirty_surfaces(&mut self, fusion_row: Option<usize>, fusion_copy: Option<usize>) {
        self.discard_frame_textures();
        let tier = self.tier;
        let RenderGraph {
            registry,
            gpu,
            surfaces,
            frame_textures,
            pipelines,
            keys,
            ..
        } = self;
        for index in 0..registry.states.len() {
            let acquire = if fusion_row == Some(index) {
                fusion_copy == Some(index)
            } else {
                viewport_encodable(registry, gpu, pipelines, keys, tier, index)
            };
            if !acquire {
                continue;
            }
            let Some(attached) = surfaces.get(index).and_then(Option::as_ref) else {
                continue;
            };
            let texture = match attached.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(texture)
                | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
                _ => continue,
            };
            if let Some(slot) = frame_textures.get_mut(index) {
                *slot = Some(texture);
            }
        }
    }

    fn encode_frame(
        &mut self,
        ctx: &GpuContext,
        first_unavailable: Option<ViewportId>,
        shared_frame: Option<wgpu::SurfaceTexture>,
        fusion_copy: Option<usize>,
        reslice: Option<(usize, wgpu::CommandBuffer)>,
    ) -> FrameOutcome {
        let tier = self.tier;
        let RenderGraph {
            registry,
            gpu,
            surfaces,
            frame_textures,
            frame_passes,
            volume_surface,
            pipelines,
            ray_sources,
            ortho_overlay_pipeline,
            solid_surface,
            keys,
            submissions,
            fusion,
            fusion_surface,
            ..
        } = self;
        let fusion_row = fusion_surface
            .as_ref()
            .and_then(|pass| usize::try_from(pass.target.viewport.0).ok());
        let mut encoder = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ocelli render graph frame"),
            });
        frame_passes.fill(false);
        let mut encoded: u32 = 0;
        for index in 0..registry.states.len() {
            if fusion_row == Some(index) {
                continue;
            }
            let (key, state) = {
                let Some(state) = registry.states.get(index).and_then(Option::as_ref) else {
                    continue;
                };
                if !state.dirty.any() || (volume_surface.is_some() && !state.surface_bound) {
                    continue;
                }
                let key = PipelineKey {
                    pass: state.pass.kind(),
                    blend: state.pass.blend(),
                    tier,
                };
                (key, state)
            };
            let Some(pipeline) = pipeline_index(keys, &key, PipelineFamily::Fragment)
                .and_then(|found| pipelines.get(found))
            else {
                continue;
            };
            let Some(slot) = gpu.get(index).and_then(Option::as_ref) else {
                continue;
            };
            if !gpu_binding_ready(key.pass, state, Some(slot)) {
                continue;
            }
            // A stale viewport draws nothing: its staged bytes were computed
            // with a rescale the pass no longer records. A slab's staleness
            // is derived from its stamp's staged pair, never stored, so it
            // cannot outlive a return to the staged pair. The pass still
            // begins, and the load op below decides what it reads. The load
            // op's rule is `frame_load_op`'s, which documents it once.
            let stale = viewport_is_stale(registry, gpu, index);
            let bound = registry
                .states
                .get(index)
                .and_then(Option::as_ref)
                .is_some_and(|state| state.surface_bound);
            // The grouping answers belong to the registered texture. A bound
            // viewport draws into the texture it acquires, which no other
            // viewport renders into, so the grouping answers nothing for it
            // and the bound branch of the load op decides alone. A grouped
            // target recomposites on every encoding frame: the first pass
            // encoded into it clears and every later pass loads, whether or
            // not any viewport on it is stale, so a fresh layer is never
            // wiped by a base layer that clears beneath it.
            let load = if bound {
                frame_load_op(true, false, false)
            } else {
                let texture = slot.target.texture();
                let stale_target = target_is_stale(registry, gpu, index);
                let grouped = slots_on_texture(registry, gpu, texture).count() > 1;
                let first_into_target = {
                    !slots_on_texture(registry, gpu, texture)
                        .take_while(|other| *other < index)
                        .any(|other| frame_passes.get(other).copied().unwrap_or(false))
                };
                frame_load_op(false, stale_target || grouped, first_into_target)
            };
            let has_surface = surfaces.get(index).and_then(Option::as_ref).is_some();
            let surface_view = frame_textures
                .get(index)
                .and_then(Option::as_ref)
                .map(|held| {
                    held.texture
                        .create_view(&wgpu::TextureViewDescriptor::default())
                });
            if has_surface && surface_view.is_none() {
                continue;
            }
            let caller = &slot.target;
            let shared_view = volume_surface.as_ref().and_then(|surface| {
                surface.color(ViewportId(u32::try_from(index).unwrap_or(u32::MAX)))
            });
            let view = shared_view.or(surface_view.as_ref()).unwrap_or(caller);
            if key.pass == PassKind::SolidSurface {
                let (Some(pipeline), Some(row)) =
                    (solid_surface.as_ref(), slot.solid_surface.as_ref())
                else {
                    continue;
                };
                let size = view.texture().size();
                if row.extent() != [size.width, size.height]
                    || (!bound
                        && slots_on_texture(registry, gpu, slot.target.texture())
                            .any(|other| other != index))
                {
                    continue;
                }
                pipeline.encode(&mut encoder, view, row);
                if let Some(begun) = frame_passes.get_mut(index) {
                    *begun = true;
                }
            } else {
                if let Some(begun) = frame_passes.get_mut(index) {
                    *begun = true;
                }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ocelli render graph pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                if !stale {
                    let ray = slot
                        .ray
                        .as_ref()
                        .filter(|_| key.pass == PassKind::VolumeRaycast);
                    let pipeline = if ray.is_some_and(|bound| bound.signed) {
                        ray_sources
                            .as_ref()
                            .map_or(pipeline, |[_, signed]| &signed.pipeline)
                    } else {
                        pipeline
                    };
                    pass.set_pipeline(pipeline);
                    if let Some(ray) = ray {
                        pass.set_bind_group(0, &ray.bind_uniform, &[]);
                        pass.set_bind_group(1, &ray.bind_source, &[]);
                    } else if let Some(slab) =
                        slot.slab.as_ref().filter(|_| key.pass == PassKind::Slab)
                    {
                        pass.set_bind_group(0, &slab.bind_uniform, &[]);
                        pass.set_bind_group(1, &slab.bind_source, &[]);
                    } else if let Some(label) = slot
                        .labelmap
                        .as_ref()
                        .filter(|_| key.pass == PassKind::SegOverlay)
                    {
                        pass.set_bind_group(0, &label.bind, &[]);
                    } else if key.pass != PassKind::SegOverlay {
                        pass.set_bind_group(0, &slot.bind_uniform, &[]);
                        pass.set_bind_group(1, &slot.bind_source, &[]);
                    }
                    pass.draw(0..3, 0..1);
                    if let Some(pipeline) = ortho_overlay_pipeline.as_ref()
                        && state.orthographic
                        && let Some(stamp) = state.held_plane
                    {
                        let ordinary = slot
                            .ortho_overlay
                            .as_ref()
                            .filter(|(held, _)| *held == stamp)
                            .map(|(_, bind)| bind);
                        let prompted = slot
                            .ortho_volume_overlay
                            .as_ref()
                            .filter(|_| state.held_slab.is_none())
                            .and_then(|overlay| {
                                let extent = state.stored?;
                                overlay.binding(stamp, [extent.width(), extent.height()])
                            });
                        for bind in [ordinary, prompted].into_iter().flatten() {
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, &slot.bind_uniform, &[]);
                            pass.set_bind_group(1, bind, &[]);
                            pass.draw(0..3, 0..1);
                        }
                    }
                }
            }
            encoded += 1;
            if let Some(state) = registry.states.get_mut(index).and_then(Option::as_mut) {
                state.dirty.clear();
            }
        }
        let mut fusion_passes = 0_u32;
        let mut drawn_fusion = false;
        if let Some(view) = fusion.as_mut() {
            if let Some(copy) = fusion_surface.as_ref() {
                if let Some(index) = fusion_copy {
                    let attached =
                        frame_textures
                            .get(index)
                            .and_then(Option::as_ref)
                            .map(|frame| {
                                frame
                                    .texture
                                    .create_view(&wgpu::TextureViewDescriptor::default())
                            });
                    let shared = volume_surface
                        .as_ref()
                        .and_then(|surface| surface.color(copy.target.viewport));
                    if let Some(target) = shared.or(attached.as_ref()).filter(|target| {
                        let size = target.texture().size();
                        [size.width, size.height] == copy.target.extent
                    }) {
                        if view.needs_encode() {
                            fusion_passes = view.encode(&mut encoder);
                        }
                        copy.encode(&mut encoder, target);
                        if let Some(drew) = frame_passes.get_mut(index) {
                            *drew = true;
                        }
                        if let Some(state) = registry.states.get_mut(index).and_then(Option::as_mut)
                        {
                            state.dirty.clear();
                        }
                        drawn_fusion = true;
                        encoded += 1;
                    }
                }
            } else if view.needs_encode() {
                fusion_passes = view.encode(&mut encoder);
            }
        }
        if encoded == 0 && fusion_passes == 0 {
            for held in frame_textures.iter_mut() {
                *held = None;
            }
            return match first_unavailable {
                Some(viewport) => FrameOutcome::Unavailable { viewport },
                None => FrameOutcome::Noop,
            };
        }
        let composition_passes = if let (Some(surface), Some(texture)) =
            (volume_surface.as_ref(), shared_frame.as_ref())
        {
            surface.compose(&mut encoder, texture, frame_passes);
            1
        } else {
            0
        };
        let prepare = reslice
            .filter(|(index, _)| frame_passes.get(*index) == Some(&true))
            .map(|(_, command)| command);
        ctx.queue()
            .submit(prepare.into_iter().chain(std::iter::once(encoder.finish())));
        if let Some(texture) = shared_frame {
            ctx.queue().present(texture);
        }
        *submissions += 1;
        for held in frame_textures.iter_mut() {
            if let Some(texture) = held.take() {
                ctx.queue().present(texture);
            }
        }
        if drawn_fusion && let Some(copy) = fusion_surface.as_mut() {
            copy.drawn = Some(copy.stamp);
        }
        FrameOutcome::Submitted {
            viewports: encoded,
            passes: encoded
                .saturating_add(fusion_passes)
                .saturating_add(composition_passes),
        }
    }

    /// Bind a fusion view, or refuse before any sample upload.
    ///
    /// `adapter` is the session adapter. The sample planes use the same
    /// preserving float format as a slab upload. A device that cannot bind
    /// that format, or cannot bind `Rgba16Float` as a render target and a
    /// sampled texture, returns [`FusionError::Unavailable`] and does not
    /// build a CPU image.
    ///
    /// Tier C, a UID mismatch, an empty UID, an opacity outside 0 to 1, a
    /// chain with no uniform, a colormap that is not 256 entries, and a plane
    /// that cannot be sampled all return before the published texture changes.
    /// The shader is compiled here, when the view is created, not inside
    /// [`RenderGraph::tick`]. The tick encodes the view in the existing
    /// encoder and still submits once. This does not add a [`Pass`].
    ///
    /// # Errors
    ///
    /// [`FusionError`]. A device loss is [`FusionError::Unavailable`], not a
    /// frame-of-reference mismatch.
    pub fn show_fusion(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        request: &FusionRequest<'_>,
    ) -> Result<(), FusionError> {
        if self.fusion_surface.is_some() {
            return Err(FusionError::Unavailable);
        }
        self.stage_fusion(ctx, adapter, request, None)
            .map_err(|error| match error {
                FusionViewportError::Fusion(error) => error,
                _ => FusionError::Unavailable,
            })
    }

    /// Stage fusion for a cell that already owns a configured GPU surface.
    ///
    /// The copy runs in the same submission as the two fusion passes. A
    /// failed acquisition leaves the stamp pending and the old pixels held.
    /// The source ids identify two immutable resident lifetimes in back,
    /// then front order. Replace an id whenever that volume changes.
    /// `budget_bytes` is the worker's available allowance after accounting
    /// for its resident sources.
    ///
    /// # Errors
    ///
    /// Returns [`FusionViewportError`] for a conflicting cell, absent surface, invalid
    /// extent or fusion input that the existing provider cannot stage.
    pub fn show_fusion_viewport(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        target: FusionViewportTarget,
        source_ids: [u64; 2],
        request: &FusionRequest<'_>,
        budget_bytes: u64,
    ) -> Result<FusionViewportStamp, FusionViewportError> {
        if self.tier == Tier::Cpu {
            return Err(FusionError::TierCUnavailable.into());
        }
        if self
            .fusion_surface
            .as_ref()
            .is_some_and(|held| held.target.viewport != target.viewport)
        {
            return Err(FusionViewportError::InUse);
        }
        if self.fusion_surface_extent(target.viewport) != Some(target.extent) {
            return Err(FusionViewportError::Surface);
        }
        let rect = target.fitted_rect(request.plane)?;
        let held_stamp = self.fusion.as_ref().map(FusionGpu::stamp);
        let replaces_texture = self
            .fusion
            .as_ref()
            .is_none_or(|held| !held.matches_extent(request.plane));
        self.stage_fusion(ctx, adapter, request, Some((source_ids, budget_bytes)))?;
        let view = self.fusion.as_ref().ok_or(FusionError::Unavailable)?;
        if let Some(held) = self.fusion_surface.as_ref()
            && held.target == target
            && held_stamp == Some(view.stamp())
        {
            return Ok(held.stamp);
        }
        self.fusion_revision = self.fusion_revision.wrapping_add(1);
        let stamp = FusionViewportStamp(self.fusion_revision);
        if let Some(held) = self.fusion_surface.as_mut() {
            if replaces_texture {
                held.replace_source(ctx, view.output());
            }
            held.target = target;
            held.stamp = stamp;
            held.rect = rect;
        } else {
            self.fusion_surface = Some(FusionSurfacePass::new(
                ctx,
                self.format,
                target,
                stamp,
                rect,
                view.output(),
            ));
        }
        Ok(stamp)
    }

    /// The fitted rectangle for the exact graph presentation stamp.
    ///
    /// The WebGL2 worker also confirms its private surface copy before
    /// publishing a reply. A failed copy dirties the row for another tick.
    #[must_use]
    pub fn presented_fusion_rect(&self, stamp: FusionViewportStamp) -> Option<[f32; 4]> {
        self.presented_fusion_facts(stamp).map(|facts| facts.rect)
    }

    /// The rectangle and source absence counts for the exact presented grid.
    ///
    /// The WebGL2 caller confirms its private surface copy before reporting
    /// these facts outside the graph.
    #[must_use]
    pub fn presented_fusion_facts(&self, stamp: FusionViewportStamp) -> Option<FusionPresentation> {
        let pass = self.fusion_surface.as_ref()?;
        if pass.stamp != stamp
            || pass.drawn != Some(stamp)
            || self.fusion_surface_extent(pass.target.viewport) != Some(pass.target.extent)
            || self.slot_state(pass.target.viewport).ok()?.dirty.any()
        {
            return None;
        }
        Some(FusionPresentation {
            rect: pass.rect,
            absent: self.fusion.as_ref()?.absent(),
        })
    }

    /// Release the fusion binding if this row owns it.
    pub fn clear_fusion_viewport(&mut self, viewport: ViewportId) {
        if self
            .fusion_surface
            .as_ref()
            .is_some_and(|pass| pass.target.viewport == viewport)
        {
            self.fusion_surface = None;
            self.fusion = None;
            if let Some(state) = self.registry.state_mut(viewport) {
                state.dirty.camera = true;
            }
        }
    }

    fn fusion_surface_extent(&self, viewport: ViewportId) -> Option<[u32; 2]> {
        if !self.slot_state(viewport).ok()?.surface_bound {
            return None;
        }
        if let Some(surface) = self.volume_surface.as_ref() {
            let size = surface.color(viewport)?.texture().size();
            return Some([size.width, size.height]);
        }
        let index = usize::try_from(viewport.0).ok()?;
        let surface = self.surfaces.get(index)?.as_ref()?;
        Some([surface.width, surface.height])
    }

    fn stage_fusion(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        request: &FusionRequest<'_>,
        viewport: Option<([u64; 2], u64)>,
    ) -> Result<(), FusionViewportError> {
        if matches!(ctx.state(), crate::gpu::DeviceState::Lost(_)) {
            return Err(FusionError::Unavailable.into());
        }
        let view = self.fusion.as_ref();
        let dirty = view.map_or_else(Dirty::full, FusionGpu::dirty);
        let stamp = view.map(FusionGpu::stamp);
        let uid = view.and_then(FusionGpu::uid);
        let sources = viewport.map(|(ids, _)| ids);
        let next = match fusion::decide(self.tier, request, dirty, stamp.as_ref(), uid, sources) {
            fusion::Decision::Refuse(error) => return Err(error.into()),
            fusion::Decision::Idle => None,
            fusion::Decision::Encode(stamp) => Some(stamp),
        };
        if let Some((_, limit)) = viewport {
            let max = ctx.device().limits().max_texture_dimension_2d;
            if !fusion::plane_fits_limit(request.plane.width, request.plane.height, max) {
                return Err(FusionError::Unavailable.into());
            }
            let required = fusion::viewport_bytes(
                adapter,
                self.tier,
                view,
                self.format,
                request.plane,
                next.as_deref(),
            )?;
            fusion::admit_viewport_bytes(required, limit)?;
        }
        if let Some(stamp) = next {
            fusion::stage(
                ctx,
                adapter,
                self.tier,
                &mut self.fusion,
                self.format,
                request,
                *stamp,
            )?;
        }
        Ok(())
    }

    /// How many times a fusion bind uploaded volume samples.
    ///
    /// An opacity-only change leaves this where it was.
    pub fn fusion_sample_uploads(&self) -> u64 {
        self.fusion
            .as_ref()
            .map(|view| view.sample_uploads())
            .unwrap_or(0)
    }
}

fn viewport_encodable(
    registry: &Registry,
    gpu: &[Option<GpuSlot>],
    pipelines: &[wgpu::RenderPipeline],
    keys: &[CompiledKey],
    tier: Tier,
    index: usize,
) -> bool {
    let Some(state) = registry.states.get(index).and_then(Option::as_ref) else {
        return false;
    };
    if !state.dirty.any() {
        return false;
    }
    let key = PipelineKey {
        pass: state.pass.kind(),
        blend: state.pass.blend(),
        tier,
    };
    let compiled = pipeline_index(keys, &key, PipelineFamily::Fragment)
        .and_then(|found| pipelines.get(found))
        .is_some();
    let slot = gpu.get(index).and_then(Option::as_ref);
    let rebound = slot.is_some();
    let ready = gpu_binding_ready(key.pass, state, slot);
    compiled && rebound && ready
}

/// Whether this viewport's pass is ready to encode.
///
/// A volume ray needs its brick binding, a slab its value texture and a
/// segmentation overlay its labelmap. A stack pass is ready when the row
/// holds no owned stored texture, the caller-view rows, or when the owned
/// texture holds an upload, S4's lead ruling after slice C2b review pass 3:
/// a stored row with no upload holds no plane, and the tick never draws the
/// neutral window over a zero texture, so the row is not scheduled for the
/// LUT pass and its target is left untouched until a plane is stored.
fn gpu_binding_ready(kind: PassKind, state: &SlotState, slot: Option<&GpuSlot>) -> bool {
    match kind {
        PassKind::VolumeRaycast => slot.and_then(|slot| slot.ray.as_ref()).is_some(),
        PassKind::Slab => slot.and_then(|slot| slot.slab.as_ref()).is_some(),
        PassKind::SegOverlay => slot.and_then(|slot| slot.labelmap.as_ref()).is_some(),
        PassKind::SolidSurface => slot.and_then(|slot| slot.solid_surface.as_ref()).is_some(),
        PassKind::Stack => state.stored.is_none() || state.stored_uploaded,
    }
}

/// Whether this viewport's content is stale on the frame now encoding.
///
/// A stack's or a caller view's staleness is the stored flag, which a
/// rescale change sets when the texture holds modality values computed
/// with an old pair. A slab's staleness is derived, never stored: its
/// stamp's staged pair against the pass's recorded pair. A volume ray is
/// never stale.
fn viewport_is_stale(registry: &Registry, gpu: &[Option<GpuSlot>], index: usize) -> bool {
    let Some(state) = registry.states.get(index).and_then(Option::as_ref) else {
        return false;
    };
    match state.pass.kind() {
        PassKind::Slab => {
            let recorded = voi_of(&state.pass);
            let staged = gpu
                .get(index)
                .and_then(Option::as_ref)
                .and_then(|slot| slot.slab.as_ref())
                .map(|binding| binding.stamp.staged);
            match staged {
                Some(staged) => staged != (recorded.slope.to_bits(), recorded.intercept.to_bits()),
                None => false,
            }
        }
        PassKind::VolumeRaycast | PassKind::SolidSurface => false,
        _ => state.content_stale,
    }
}

/// The slot indices whose target renders into `texture`.
///
/// Two views of one texture are different view objects, so the comparison
/// goes through the texture each view names, which wgpu compares by
/// resource identity. A slot with a bound surface is never returned: it
/// draws into the texture it acquires, which no other slot renders into,
/// so it groups with no other viewport.
fn slots_on_texture<'a>(
    registry: &'a Registry,
    gpu: &'a [Option<GpuSlot>],
    texture: &'a wgpu::Texture,
) -> impl Iterator<Item = usize> + 'a {
    gpu.iter().enumerate().filter_map(move |(index, held)| {
        let slot = held.as_ref()?;
        if registry
            .states
            .get(index)
            .and_then(Option::as_ref)
            .is_some_and(|state| state.surface_bound)
        {
            return None;
        }
        (slot.target.texture() == texture).then_some(index)
    })
}

/// Whether any viewport that renders into `texture` through a registered
/// view is stale on the frame now encoding. A surface-bound viewport is
/// never returned by the grouping, so neither its staleness nor a share of
/// its registered view reaches this answer.
fn target_is_stale(registry: &Registry, gpu: &[Option<GpuSlot>], index: usize) -> bool {
    let Some(slot) = gpu.get(index).and_then(Option::as_ref) else {
        return false;
    };
    let texture = slot.target.texture();
    slots_on_texture(registry, gpu, texture).any(|other| viewport_is_stale(registry, gpu, other))
}

/// Whether any viewport that renders into `texture` through a registered
/// view is dirty and encodable on the frame now encoding. A surface-bound
/// viewport is never returned by the grouping, so its dirt reaches no
/// co-target. `viewport_encodable` requires the viewport's own dirt, so
/// this is the encodable-dirt route of the marking rule: dirt that the
/// frame can actually draw marks the co-viewports, dirt it cannot draw
/// marks nothing.
fn target_has_encodable_dirt(
    registry: &Registry,
    gpu: &[Option<GpuSlot>],
    pipelines: &[wgpu::RenderPipeline],
    keys: &[CompiledKey],
    tier: Tier,
    index: usize,
) -> bool {
    let Some(slot) = gpu.get(index).and_then(Option::as_ref) else {
        return false;
    };
    let texture = slot.target.texture();
    slots_on_texture(registry, gpu, texture)
        .any(|other| viewport_encodable(registry, gpu, pipelines, keys, tier, other))
}

/// The load op for one frame pass, from the decisions the frame computed.
///
/// A bound viewport draws into the surface texture it acquired this frame.
/// The acquired texture's contents are undefined, and no other viewport
/// renders into it, so the bound viewport's pass is the first pass into its
/// target and clears, whatever the pass's staleness or kind. The bound
/// branch reads neither grouping answer, so the caller passes two false
/// placeholders for it. A later pass into an acquired texture in the same
/// frame may load what the first pass drew, but none can arise today,
/// because the grouping excludes a bound viewport in both directions.
///
/// For an unbound viewport the two grouping answers decide. When the target
/// holds a stale viewport this frame, or the target is grouped, the first
/// pass encoded into it clears and every later pass loads, so the fresh
/// viewports recomposite beneath the stale one and a slab still composites
/// over a stack beneath it. A target with no stale viewport and no grouping
/// clears, whatever the pass kind: the lead ruling after the slice 2a
/// review pass 1 removes the slab's load, because a slab whose camera pans
/// would otherwise leave the previous frame's grey in the pixels its
/// footprint left, and a sole slab is always the first pass into its own
/// target.
fn frame_load_op(
    bound: bool,
    stale_target: bool,
    first_into_target: bool,
) -> wgpu::LoadOp<wgpu::Color> {
    if bound {
        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
    } else if stale_target && !first_into_target {
        wgpu::LoadOp::Load
    } else {
        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
    }
}

fn voi_of(pass: &Pass) -> VoiParams {
    match pass {
        Pass::Stack(stack) => stack.voi,
        Pass::VolumeRaycast(volume) => volume.voi,
        Pass::Slab(slab) => slab.voi,
        Pass::SegOverlay(_) | Pass::SolidSurface => VoiParams {
            center: 0.0,
            width: 1.0,
            slope: 1.0,
            intercept: 0.0,
            ymin: 0.0,
            ymax: 255.0,
            fn_kind: 0,
            invert: 0,
        },
    }
}

fn slab_stamp(
    image: &SlabImage,
    blend: BlendMode,
    staged: (f32, f32),
) -> Result<SlabStamp, UploadError> {
    let width = usize::try_from(image.width).map_err(|_| UploadError::ExtentOverflow)?;
    let height = usize::try_from(image.height).map_err(|_| UploadError::ExtentOverflow)?;
    let count = usize::try_from(image.sample_count).map_err(|_| UploadError::ExtentOverflow)?;
    let pixels = width
        .checked_mul(height)
        .ok_or(UploadError::ExtentOverflow)?;
    let expected = pixels
        .checked_mul(count)
        .ok_or(UploadError::ExtentOverflow)?;
    if image.samples.len() != expected {
        return Err(UploadError::WrongLength);
    }
    let mut samples = Vec::with_capacity(expected);
    for sample in &image.samples {
        samples.push(match *sample {
            PlaneSample::Present(value) => SlabSampleStamp::Present(value.to_bits()),
            PlaneSample::Absent => SlabSampleStamp::Absent,
        });
    }
    let [step_i, step_j, step_k] = image.index_step;
    Ok(SlabStamp {
        width: image.width,
        height: image.height,
        sample_count: image.sample_count,
        step_bits: image.step_mm.to_bits(),
        index_bits: [step_i.to_bits(), step_j.to_bits(), step_k.to_bits()],
        samples,
        blend,
        staged: (staged.0.to_bits(), staged.1.to_bits()),
    })
}

/// The slab image with stage 1 applied to every present sample.
///
/// Absent samples are skipped and their columns stay at the zero fill, which
/// keeps the staging comment's absent-column sentence true. One clone per
/// staging, which is an upload and not a frame.
fn pre_apply_slab(image: &SlabImage, slope: f32, intercept: f32) -> SlabImage {
    let mut applied = image.clone();
    for sample in &mut applied.samples {
        if let PlaneSample::Present(value) = sample {
            *value = ocelli_pixel::modality(Stored(*value), slope, intercept).0;
        }
    }
    applied
}

// The slot's own uniform, route uniform and table view are passed in
// beside the layouts, because the slot is borrowed immutably here and the
// staging reads them.
#[allow(clippy::too_many_arguments)]
fn stage_slab(
    ctx: &GpuContext,
    uniform_layout: &wgpu::BindGroupLayout,
    source_layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    route_uniform: &wgpu::Buffer,
    modality_table_view: &wgpu::TextureView,
    camera: &wgpu::Buffer,
    image: &SlabImage,
    staged: (f32, f32),
    format: wgpu::TextureFormat,
    stamp: SlabStamp,
) -> Result<SlabBinding, UploadError> {
    let channels = stored_float_channels(format).ok_or(UploadError::FormatUnavailable)?;
    let texel = channels.checked_mul(4).ok_or(UploadError::ExtentOverflow)?;
    let device = ctx.device();
    // The slab's samples are interpolated, so stage 1 is applied on the CPU
    // with the pass's recorded rescale and the texture holds modality values.
    // Absent samples are skipped and their columns stay at the zero fill.
    let applied = pre_apply_slab(image, staged.0, staged.1);
    let values = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli slab values"),
        size: wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: image.sample_count,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mask = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli slab mask"),
        size: wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let row_bytes = aligned_row_bytes(
        image
            .width
            .checked_mul(texel)
            .ok_or(UploadError::ExtentOverflow)?,
    )
    .ok_or(UploadError::ExtentOverflow)?;
    let mask_bytes = slab_mask_bytes(image, channels, row_bytes)?;
    // One copy of the whole volume. A 1 by 1 write rounds that single texel
    // up to 256 bytes inside the queue, so a wide slab must not upload a
    // column at a time. An absent column stays the zero fill. The mask is 0
    // there, and the shader discards that pixel before it loads a value.
    let value_bytes = slab_value_bytes(&applied, channels, row_bytes)?;
    ctx.queue().write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &mask,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &mask_bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row_bytes),
            rows_per_image: Some(image.height),
        },
        wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue().write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &values,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &value_bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row_bytes),
            rows_per_image: Some(image.height),
        },
        wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: image.sample_count,
        },
    );
    let values_view = values.create_view(&wgpu::TextureViewDescriptor::default());
    let mask_view = mask.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_uniform = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ocelli slab voi"),
        layout: uniform_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: route_uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(modality_table_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: camera.as_entire_binding(),
            },
        ],
    });
    let bind_source = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ocelli slab source"),
        layout: source_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&values_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&mask_view),
            },
        ],
    });
    Ok(SlabBinding {
        bind_uniform,
        bind_source,
        stamp,
    })
}

fn column_samples(image: &SlabImage, x: u32, y: u32) -> Result<&[PlaneSample], UploadError> {
    let width = usize::try_from(image.width).map_err(|_| UploadError::ExtentOverflow)?;
    let count = usize::try_from(image.sample_count).map_err(|_| UploadError::ExtentOverflow)?;
    let column = usize::try_from(x).map_err(|_| UploadError::ExtentOverflow)?;
    let row = usize::try_from(y).map_err(|_| UploadError::ExtentOverflow)?;
    let pixel = row
        .checked_mul(width)
        .and_then(|start| start.checked_add(column))
        .ok_or(UploadError::ExtentOverflow)?;
    let start = pixel
        .checked_mul(count)
        .ok_or(UploadError::ExtentOverflow)?;
    let end = start
        .checked_add(count)
        .ok_or(UploadError::ExtentOverflow)?;
    image
        .samples
        .get(start..end)
        .ok_or(UploadError::WrongLength)
}

fn column_present(samples: &[PlaneSample]) -> bool {
    samples
        .iter()
        .all(|sample| matches!(sample, PlaneSample::Present(_)))
}

fn slab_mask_bytes(
    image: &SlabImage,
    channels: u32,
    row_bytes: u32,
) -> Result<Vec<u8>, UploadError> {
    let height = usize::try_from(image.height).map_err(|_| UploadError::ExtentOverflow)?;
    let row = usize::try_from(row_bytes).map_err(|_| UploadError::ExtentOverflow)?;
    let len = height.checked_mul(row).ok_or(UploadError::ExtentOverflow)?;
    let mut bytes = vec![0_u8; len];
    let texel = usize::try_from(channels.checked_mul(4).ok_or(UploadError::ExtentOverflow)?)
        .map_err(|_| UploadError::ExtentOverflow)?;
    let mut y = 0_u32;
    while y < image.height {
        let mut x = 0_u32;
        while x < image.width {
            if column_present(column_samples(image, x, y)?) {
                let x_us = usize::try_from(x).map_err(|_| UploadError::ExtentOverflow)?;
                let y_us = usize::try_from(y).map_err(|_| UploadError::ExtentOverflow)?;
                let offset = y_us
                    .checked_mul(row)
                    .and_then(|start| start.checked_add(x_us.checked_mul(texel)?))
                    .ok_or(UploadError::ExtentOverflow)?;
                write_float_lanes(&mut bytes, offset, channels, 1.0)?;
            }
            x = x.checked_add(1).ok_or(UploadError::ExtentOverflow)?;
        }
        y = y.checked_add(1).ok_or(UploadError::ExtentOverflow)?;
    }
    Ok(bytes)
}

fn slab_value_bytes(
    image: &SlabImage,
    channels: u32,
    row_bytes: u32,
) -> Result<Vec<u8>, UploadError> {
    let height = usize::try_from(image.height).map_err(|_| UploadError::ExtentOverflow)?;
    let depth = usize::try_from(image.sample_count).map_err(|_| UploadError::ExtentOverflow)?;
    let row = usize::try_from(row_bytes).map_err(|_| UploadError::ExtentOverflow)?;
    let texel = usize::try_from(channels.checked_mul(4).ok_or(UploadError::ExtentOverflow)?)
        .map_err(|_| UploadError::ExtentOverflow)?;
    let plane = row.checked_mul(height).ok_or(UploadError::ExtentOverflow)?;
    let len = plane
        .checked_mul(depth)
        .ok_or(UploadError::ExtentOverflow)?;
    let mut bytes = vec![0_u8; len];
    let mut y = 0_u32;
    while y < image.height {
        let mut x = 0_u32;
        while x < image.width {
            let samples = column_samples(image, x, y)?;
            if column_present(samples) {
                let x_us = usize::try_from(x).map_err(|_| UploadError::ExtentOverflow)?;
                let y_us = usize::try_from(y).map_err(|_| UploadError::ExtentOverflow)?;
                let across = x_us.checked_mul(texel).ok_or(UploadError::ExtentOverflow)?;
                let row_at = y_us
                    .checked_mul(row)
                    .and_then(|start| start.checked_add(across))
                    .ok_or(UploadError::ExtentOverflow)?;
                for (z, sample) in samples.iter().copied().enumerate() {
                    let PlaneSample::Present(value) = sample else {
                        return Err(UploadError::WrongLength);
                    };
                    let offset = z
                        .checked_mul(plane)
                        .and_then(|start| start.checked_add(row_at))
                        .ok_or(UploadError::ExtentOverflow)?;
                    write_float_lanes(&mut bytes, offset, channels, value)?;
                }
            }
            x = x.checked_add(1).ok_or(UploadError::ExtentOverflow)?;
        }
        y = y.checked_add(1).ok_or(UploadError::ExtentOverflow)?;
    }
    Ok(bytes)
}

fn write_float_lanes(
    bytes: &mut [u8],
    offset: usize,
    channels: u32,
    value: f32,
) -> Result<(), UploadError> {
    let count = usize::try_from(channels).map_err(|_| UploadError::ExtentOverflow)?;
    for lane in 0..count {
        let lane_offset = lane.checked_mul(4).ok_or(UploadError::ExtentOverflow)?;
        let start = offset
            .checked_add(lane_offset)
            .ok_or(UploadError::ExtentOverflow)?;
        let end = start.checked_add(4).ok_or(UploadError::ExtentOverflow)?;
        let Some(slot) = bytes.get_mut(start..end) else {
            return Err(UploadError::ExtentOverflow);
        };
        let encoded = if lane == 0 {
            value.to_le_bytes()
        } else {
            0.0_f32.to_le_bytes()
        };
        slot.copy_from_slice(&encoded);
    }
    Ok(())
}

pub(crate) fn aligned_row_bytes(unpadded: u32) -> Option<u32> {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let room = unpadded.checked_add(align - 1)?;
    Some(room / align * align)
}

fn residency_row_fits(capacity: u32, max_texture_dimension_2d: u32) -> bool {
    capacity <= max_texture_dimension_2d
}

/// Bytes one row's indirection texture charges: one `R32Uint` texel per brick.
fn indirection_bytes(extent: [u32; 3]) -> usize {
    let count = usize::try_from(extent[0])
        .ok()
        .and_then(|x| {
            usize::try_from(extent[1])
                .ok()
                .and_then(|y| x.checked_mul(y))
        })
        .and_then(|xy| {
            usize::try_from(extent[2])
                .ok()
                .and_then(|z| xy.checked_mul(z))
        })
        .unwrap_or(0);
    count.saturating_mul(4)
}

/// The shader depth band for a camera and an accepted Depth position. A full
/// volume is `[0, f32::MAX]`, which clips nothing.
fn write_ray_flags(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    upload: &mut [u32],
    flags: &[u32],
) {
    let Some((used, unused)) = upload.split_at_mut_checked(flags.len()) else {
        return;
    };
    used.copy_from_slice(flags);
    unused.fill(0);
    let size = texture.size();
    queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(upload),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width.saturating_mul(4)),
            rows_per_image: Some(1),
        },
        size,
    );
}

fn write_ray_indirection(
    residency: &Residency,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    grid: [u32; 3],
    upload: &mut [u32],
    bricks: &[VolumeBrick],
) {
    upload.fill(0);
    for brick in bricks {
        if let Some(cell) = residency.cell_index(&brick.key)
            && let Some(offset) = indirection_offset(grid, brick.coord)
            && let Some(texel) = upload.get_mut(offset)
        {
            *texel = cell.saturating_add(1);
        }
    }
    write_indirection(queue, texture, grid, upload);
}

fn depth_band_for(camera: Option<VolumeRayCamera>, depth: Option<f64>) -> (f32, f32) {
    match (camera, depth) {
        (Some(camera), Some(depth)) => {
            camera
                .depth_band(depth)
                .map_or((0.0, f32::MAX), |(near, far)| {
                    (
                        ocelli_viewport::view::f32_from_f64(near),
                        ocelli_viewport::view::f32_from_f64(far),
                    )
                })
        }
        _ => (0.0, f32::MAX),
    }
}

fn colour_texel_count(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    u32::try_from(bytes.len() / 4).ok()
}

/// Texel width of a colour table that this device can create.
///
/// `max_texture_dimension_2d` is [`wgpu::Limits::max_texture_dimension_2d`]
/// from [`wgpu::Device::limits`]. A wider table is refused before
/// `create_texture`. A width equal to the limit still fits.
fn colour_width(bytes: &[u8], max_texture_dimension_2d: u32) -> Option<u32> {
    let width = colour_texel_count(bytes)?;
    if width > max_texture_dimension_2d {
        return None;
    }
    Some(width)
}

fn create_colour_texture(device: &wgpu::Device, width: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli colour lut"),
        size: wgpu::Extent3d {
            width,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOUR_LUT_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write_colour_lut(queue: &wgpu::Queue, texture: &wgpu::Texture, bytes: &[u8], width: u32) {
    let Some(row) = width.checked_mul(4) else {
        return;
    };
    if usize::try_from(row).ok() != Some(bytes.len()) {
        return;
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
}

/// A selected table, or a 1x1 placeholder so group 1 binding 1 exists.
///
/// The placeholder is mode 0 and is not sampled. Creating it does not
/// increment `lut_uploads`.
fn colour_texture_for(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    held: Option<&HeldColour>,
) -> wgpu::Texture {
    let limit = device.limits().max_texture_dimension_2d;
    if let Some((held, width)) =
        held.and_then(|held| colour_width(&held.bytes, limit).map(|width| (held, width)))
    {
        let texture = create_colour_texture(device, width);
        write_colour_lut(queue, &texture, &held.bytes, width);
        return texture;
    }
    let texture = create_colour_texture(device, 1);
    write_colour_lut(queue, &texture, &[0, 0, 0, 255], 1);
    texture
}

/// The route uniform and the folded table one viewport binds at group 0.
///
/// A `Tabled` route creates the `256 x count.div_ceil(256)` table and fills
/// it with `ocelli_pixel::modality`'s own outputs for the pass's own
/// rescale, through `write_stored_samples`, which pads the `.r` channel on
/// a wide format. A `PreApplied` route binds a 1x1 stand-in, which nothing
/// reads, and a flag-0 route uniform. The route is a runtime uniform and
/// not a module shape, so the HLD 22 pipeline cache key gains nothing.
///
/// # Errors
///
/// [`RouteError`] when the container is illegal, the extent does not fit,
/// or the write is refused.
fn create_route_state(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    route: StoredRoute,
    voi: VoiParams,
    table_format: wgpu::TextureFormat,
) -> Result<(wgpu::Buffer, wgpu::Texture), RouteError> {
    let flag = match route {
        StoredRoute::Tabled { first, count: _ } => (1_u32, first),
        StoredRoute::PreApplied => (0_u32, 0_i32),
    };
    let extent = match route {
        StoredRoute::Tabled { count, .. } => {
            let height = modality_table_height(count);
            wgpu::Extent3d {
                width: MODALITY_FOLD,
                height,
                depth_or_array_layers: 1,
            }
        }
        StoredRoute::PreApplied => wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli modality table"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: table_format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    if let StoredRoute::Tabled { .. } = route {
        let entries = usize::try_from(
            MODALITY_FOLD
                .checked_mul(extent.height)
                .ok_or(RouteError::RangeOutside)?,
        )
        .map_err(|_| RouteError::RangeOutside)?;
        let mut data = vec![0.0_f32; entries];
        fill_modality_table(route, voi.slope, voi.intercept, &mut data)?;
        let upload = Upload::from_extent(
            extent.width,
            extent.height,
            device.limits().max_texture_dimension_2d,
        )
        .map_err(|_| RouteError::RangeOutside)?;
        write_stored_samples(queue, &texture, upload, table_format, &data)
            .map_err(|_| RouteError::BufferShort)?;
    }
    let route_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("ocelli modality route"),
        contents: bytemuck::bytes_of(&ModalityRoute {
            tabled: flag.0,
            first: flag.1,
            fold: MODALITY_FOLD,
            pad: 0,
        }),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    Ok((route_uniform, texture))
}

fn create_stored_texture(
    device: &wgpu::Device,
    upload: Upload,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli stored samples"),
        size: wgpu::Extent3d {
            width: upload.width(),
            height: upload.height(),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// One presence-mask texel per stored texel, `R8Unorm`.
///
/// F-203. The mask is created all-present, so a stack upload that carries no
/// mask of its own still binds one that refuses nothing.
fn create_presence_mask(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
) -> Result<wgpu::Texture, UploadError> {
    let texture = new_presence_mask(device, width, height);
    write_presence_mask(queue, &texture, width, height, None)?;
    Ok(texture)
}

fn new_presence_mask(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli presence mask"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Write the presence mask beside a stored texture, in the same upload.
///
/// `mask` is one `u8` per texel, `255` present and `0` absent. `None` is the
/// all-present mask a non-orthographic stack upload binds. The rows are
/// padded to the 256-byte copy alignment, which the stored-sample write
/// handles the same way.
///
/// # Errors
///
/// [`UploadError::WrongLength`] when `mask` is not one byte per texel.
/// [`UploadError::ExtentOverflow`] when the extent does not fit the copy.
fn write_presence_mask(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
    mask: Option<&[u8]>,
) -> Result<(), UploadError> {
    let columns = usize::try_from(width).map_err(|_| UploadError::ExtentOverflow)?;
    let rows = usize::try_from(height).map_err(|_| UploadError::ExtentOverflow)?;
    let pixels = columns
        .checked_mul(rows)
        .ok_or(UploadError::ExtentOverflow)?;
    if let Some(mask) = mask
        && mask.len() != pixels
    {
        return Err(UploadError::WrongLength);
    }
    let bytes_per_row = columns
        .checked_add(255)
        .map(|padded| padded / 256 * 256)
        .ok_or(UploadError::ExtentOverflow)?;
    let bytes_per_row = u32::try_from(bytes_per_row).map_err(|_| UploadError::ExtentOverflow)?;
    let copy = wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d::ZERO,
        aspect: wgpu::TextureAspect::All,
    };
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(bytes_per_row),
        rows_per_image: Some(height),
    };
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    match mask {
        // The padding bytes are never sampled, so the all-present fill can
        // run through them without a second buffer.
        None => {
            let padded = vec![
                255_u8;
                usize::try_from(bytes_per_row)
                    .unwrap_or(0)
                    .saturating_mul(rows)
            ];
            queue.write_texture(copy, &padded, layout, extent);
        }
        Some(mask) if usize::try_from(bytes_per_row) == Ok(columns) => {
            queue.write_texture(copy, mask, layout, extent);
        }
        Some(mask) => {
            let row_bytes = usize::try_from(bytes_per_row).unwrap_or(0);
            let mut padded = vec![0_u8; row_bytes.saturating_mul(rows)];
            for row in 0..rows {
                let source = row.saturating_mul(columns);
                let target = row.saturating_mul(row_bytes);
                let Some(source_row) = mask.get(source..source.saturating_add(columns)) else {
                    return Err(UploadError::ExtentOverflow);
                };
                let Some(target_row) = padded.get_mut(target..target.saturating_add(columns))
                else {
                    return Err(UploadError::ExtentOverflow);
                };
                target_row.copy_from_slice(source_row);
            }
            queue.write_texture(copy, &padded, layout, extent);
        }
    }
    Ok(())
}

fn write_stored_samples(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    upload: Upload,
    format: wgpu::TextureFormat,
    samples: &[f32],
) -> Result<(), UploadError> {
    let bytes_per_row = stored_bytes_per_row(upload.width(), format)?;
    let channels = stored_float_channels(format).ok_or(UploadError::FormatUnavailable)?;
    let copy = wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d::ZERO,
        aspect: wgpu::TextureAspect::All,
    };
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(bytes_per_row),
        rows_per_image: Some(upload.height()),
    };
    let extent = wgpu::Extent3d {
        width: upload.width(),
        height: upload.height(),
        depth_or_array_layers: 1,
    };
    if channels == 1 {
        queue.write_texture(copy, bytemuck::cast_slice(samples), layout, extent);
        return Ok(());
    }
    let channel_count = usize::try_from(channels).map_err(|_| UploadError::ExtentOverflow)?;
    let padded_len = samples
        .len()
        .checked_mul(channel_count)
        .ok_or(UploadError::ExtentOverflow)?;
    let mut padded = Vec::new();
    padded.resize(padded_len, 0.0);
    for (index, sample) in samples.iter().copied().enumerate() {
        let Some(slot) = index.checked_mul(channel_count) else {
            return Err(UploadError::ExtentOverflow);
        };
        let Some(cell) = padded.get_mut(slot) else {
            return Err(UploadError::ExtentOverflow);
        };
        *cell = sample;
    }
    queue.write_texture(copy, bytemuck::cast_slice(&padded), layout, extent);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn stack_pipeline_identity_binds_compile_inputs() {
        use super::{
            FragmentSettings, STACK_BLEND, stack_pipeline_sha256, tier_b_fragment_module,
            unorm8_constant,
        };
        use wgpu::TextureFormat::{Bgra8Unorm, Rgba8Unorm};

        let bindings: [&[_]; 2] = [
            &super::STACK_UNIFORM_BINDINGS,
            &super::STACK_SOURCE_BINDINGS,
        ];
        let digest = |shader: &str, settings: &FragmentSettings<'_>| {
            stack_pipeline_sha256(shader, settings, bindings, super::STACK_IMMEDIATE_SIZE)
        };
        let shader = tier_b_fragment_module();
        let constants = [unorm8_constant(Rgba8Unorm)];
        let mut settings = FragmentSettings::new(Rgba8Unorm, &constants, STACK_BLEND);
        let canonical = digest(&shader, &settings);
        assert_eq!(canonical.len(), 64);
        assert_eq!(canonical, digest(&tier_b_fragment_module(), &settings));
        let changed_format = FragmentSettings::new(Bgra8Unorm, &constants, STACK_BLEND);
        assert_ne!(canonical, digest(&shader, &changed_format));
        settings.target.write_mask = wgpu::ColorWrites::RED;
        assert_ne!(canonical, digest(&shader, &settings));
        settings.target.write_mask = wgpu::ColorWrites::ALL;
        assert_ne!(
            canonical,
            digest(&(shader + "\n// changed input"), &settings)
        );
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn stack_pipeline_identity_names_the_workspace_wgpu_pin() {
        let workspace = include_str!("../../../Cargo.toml");
        let pin = format!(
            "wgpu = {{ version = \"={}\"",
            super::STACK_PIPELINE_WGPU_VERSION
        );
        assert!(workspace.lines().any(|line| line.starts_with(&pin)));
    }

    #[test]
    fn both_raycast_shaders_validate_the_packed_colour_uniform() -> Result<(), String> {
        use wgpu::naga::{TypeInner, front::wgsl, valid};

        for signed in [false, true] {
            let source = super::ray_module_for(signed);
            let shader = wgsl::parse_str(&source).map_err(|error| error.emit_to_string(&source))?;
            valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
                .validate(&shader)
                .map_err(|error| error.to_string())?;
            let uniform = shader.global_variables.iter().find_map(|(_, variable)| {
                variable
                    .binding
                    .as_ref()
                    .filter(|binding| binding.group == 0 && binding.binding == 8)
                    .map(|_| &shader.types[variable.ty].inner)
            });
            let Some(TypeInner::Struct { members, span }) = uniform else {
                return Err("ray colour uniform is missing".to_owned());
            };
            assert_eq!(usize::try_from(*span).ok(), Some(super::RAY_COLOUR_BYTES));
            assert_eq!(
                members
                    .iter()
                    .map(|member| member.offset)
                    .collect::<Vec<_>>(),
                [0, 16]
            );
        }
        Ok(())
    }

    use super::{
        CompiledKey, Dirty, Registry, SlotState, aligned_row_bytes, gpu_binding_ready,
        pipeline_index, slab_mask_bytes, slab_value_bytes,
    };
    use crate::caps::Tier;
    use crate::graph::{
        BlendMode, FrameOutcome, Pass, PassKind, PipelineFamily, PipelineKey, RayAxis, RenderGraph,
        StackPass, Upload, UploadError, ViewportId, VolumePass,
    };
    use crate::voi::StoredRoute;
    use crate::voi::VoiParams;
    use ocelli_volume::{PlaneSample, SlabImage};

    fn slab_of(width: u32, height: u32, depth: u32, absent_at: (u32, u32)) -> SlabImage {
        let mut samples = Vec::new();
        let mut y = 0_u32;
        while y < height {
            let mut x = 0_u32;
            while x < width {
                let mut z = 0_u32;
                while z < depth {
                    if (x, y) == absent_at {
                        samples.push(PlaneSample::Absent);
                    } else {
                        let Ok(x_byte) = u8::try_from(x) else {
                            unreachable!("the fixture column fits in a byte");
                        };
                        let Ok(y_byte) = u8::try_from(y) else {
                            unreachable!("the fixture row fits in a byte");
                        };
                        let Ok(z_byte) = u8::try_from(z) else {
                            unreachable!("the fixture depth fits in a byte");
                        };
                        let value =
                            f32::from(x_byte) + f32::from(y_byte) * 64.0 + f32::from(z_byte) * 0.5;
                        samples.push(PlaneSample::Present(value));
                    }
                    z = z.saturating_add(1);
                }
                x = x.saturating_add(1);
            }
            y = y.saturating_add(1);
        }
        SlabImage {
            width,
            height,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: depth,
            samples,
        }
    }

    fn f32_at(bytes: &[u8], offset: usize) -> Option<f32> {
        let end = offset.checked_add(4)?;
        let chunk = bytes.get(offset..end)?;
        let Ok(array) = <[u8; 4]>::try_from(chunk) else {
            return None;
        };
        Some(f32::from_le_bytes(array))
    }

    #[test]
    fn a_residency_row_past_the_device_limit_does_not_fit() {
        assert!(super::residency_row_fits(8, 8));
        assert!(!super::residency_row_fits(9, 8));
    }

    #[test]
    fn a_colour_table_wider_than_the_device_limit_is_refused() {
        let two = [0_u8, 0, 0, 255, 1, 1, 1, 255];
        assert_eq!(super::colour_width(&two, 2), Some(2));
        assert_eq!(super::colour_width(&two, 1), None);
        assert_eq!(super::colour_width(&[], 8), None);
        assert_eq!(super::colour_width(&[0, 0, 0], 8), None);
    }

    #[test]
    fn a_slab_volume_is_one_aligned_upload() {
        let width = 64_u32;
        let height = 2_u32;
        let depth = 3_u32;
        let image = slab_of(width, height, depth, (1, 0));
        let Some(row) = aligned_row_bytes(width * 4) else {
            unreachable!("64 texels of 4 bytes is one aligned row");
        };
        assert_eq!(row, 256);
        let Ok(values) = slab_value_bytes(&image, 1, row) else {
            unreachable!("the fixture extent fits");
        };
        let row_us = usize::try_from(row).unwrap_or(0);
        let height_us = usize::try_from(height).unwrap_or(0);
        let depth_us = usize::try_from(depth).unwrap_or(0);
        let plane = row_us.saturating_mul(height_us);
        assert_eq!(values.len(), plane.saturating_mul(depth_us));
        assert_eq!(values.len(), 1536);
        let present = f32_at(&values, row_us + 3 * 4);
        assert_eq!(present, Some(3.0 + 64.0));
        let deep = f32_at(&values, plane.saturating_mul(2) + row_us + 3 * 4);
        assert_eq!(deep, Some(3.0 + 64.0 + 1.0));
        assert_eq!(f32_at(&values, 4), Some(0.0));
        assert_eq!(f32_at(&values, plane + 4), Some(0.0));
        assert_eq!(f32_at(&values, plane.saturating_mul(2) + 4), Some(0.0));
        let Ok(mask) = slab_mask_bytes(&image, 1, row) else {
            unreachable!("the fixture extent fits");
        };
        assert_eq!(mask.len(), plane);
        assert_eq!(f32_at(&mask, 0), Some(1.0));
        assert_eq!(f32_at(&mask, 4), Some(0.0));
        assert_eq!(f32_at(&mask, row_us + 4), Some(1.0));
        let narrow = slab_of(2, 1, 2, (u32::MAX, u32::MAX));
        let Some(narrow_row) = aligned_row_bytes(16) else {
            unreachable!("two rg texels still round up to the copy alignment");
        };
        assert_eq!(narrow_row, 256);
        let Ok(narrow_values) = slab_value_bytes(&narrow, 2, narrow_row) else {
            unreachable!("the narrow fixture fits");
        };
        assert_eq!(narrow_values.len(), 512);
        assert_eq!(f32_at(&narrow_values, 8), Some(1.0));
        assert_eq!(f32_at(&narrow_values, 12), Some(0.0));
        assert_eq!(f32_at(&narrow_values, 264), Some(1.5));
        let mixed = SlabImage {
            width: 1,
            height: 1,
            step_mm: 1.0,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 2,
            samples: vec![PlaneSample::Present(9.0), PlaneSample::Absent],
        };
        let Ok(mixed_values) = slab_value_bytes(&mixed, 1, 256) else {
            unreachable!("one texel fits");
        };
        let Ok(mixed_mask) = slab_mask_bytes(&mixed, 1, 256) else {
            unreachable!("one texel fits");
        };
        assert_eq!(f32_at(&mixed_values, 0), Some(0.0));
        assert_eq!(f32_at(&mixed_values, 256), Some(0.0));
        assert_eq!(f32_at(&mixed_mask, 0), Some(0.0));
    }

    fn any_volume() -> VolumePass {
        VolumePass {
            blend: BlendMode::Composite,
            voi: crate::voi::VoiParams {
                center: 0.0,
                width: 1.0,
                slope: 1.0,
                intercept: 0.0,
                ymin: 0.0,
                ymax: 255.0,
                fn_kind: 1,
                invert: 0,
            },
            axis: RayAxis::Slice,
            from_far: false,
        }
    }

    fn sampleable() -> wgpu::TextureFormatFeatures {
        wgpu::TextureFormatFeatures {
            allowed_usages: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            flags: wgpu::TextureFormatFeatureFlags::empty(),
        }
    }

    fn unsampleable() -> wgpu::TextureFormatFeatures {
        wgpu::TextureFormatFeatures {
            allowed_usages: wgpu::TextureUsages::COPY_SRC,
            flags: wgpu::TextureFormatFeatureFlags::empty(),
        }
    }

    #[test]
    fn pipeline_lookup_never_returns_another_tiers_pipeline() {
        let keys = [CompiledKey {
            key: PipelineKey {
                pass: PassKind::Stack,
                blend: BlendMode::Composite,
                tier: Tier::A,
            },
            family: PipelineFamily::Fragment,
        }];
        assert_eq!(
            pipeline_index(
                &keys,
                &PipelineKey {
                    pass: PassKind::Stack,
                    blend: BlendMode::Composite,
                    tier: Tier::A,
                },
                PipelineFamily::Fragment,
            ),
            Some(0)
        );
        assert_eq!(
            pipeline_index(
                &keys,
                &PipelineKey {
                    pass: PassKind::Stack,
                    blend: BlendMode::Composite,
                    tier: Tier::B,
                },
                PipelineFamily::Fragment,
            ),
            None
        );
    }

    /// A compute or storage request is not the fragment pipeline.
    ///
    /// Section 7: tier B is fragment shaders only. The lookup keeps the
    /// family, so index 0 is not returned for either of the other two.
    #[test]
    fn a_compute_or_storage_key_is_not_the_fragment_pipeline() {
        let key = PipelineKey {
            pass: PassKind::Stack,
            blend: BlendMode::Composite,
            tier: Tier::B,
        };
        let keys = [CompiledKey {
            key,
            family: PipelineFamily::Fragment,
        }];
        assert_eq!(
            pipeline_index(&keys, &key, PipelineFamily::Fragment),
            Some(0)
        );
        assert_eq!(pipeline_index(&keys, &key, PipelineFamily::Compute), None);
        assert_eq!(pipeline_index(&keys, &key, PipelineFamily::Storage), None);
        assert!(RenderGraph::pipeline_compiled(&key));
        assert!(RenderGraph::pipeline_family_compiled(
            &key,
            PipelineFamily::Fragment
        ));
        assert!(!RenderGraph::pipeline_family_compiled(
            &key,
            PipelineFamily::Compute
        ));
        assert!(!RenderGraph::pipeline_family_compiled(
            &key,
            PipelineFamily::Storage
        ));
        let viewport = ViewportId(3);
        assert_eq!(
            RenderGraph::request_outcome(&key, PipelineFamily::Compute, viewport),
            FrameOutcome::Unavailable { viewport }
        );
        assert_eq!(
            RenderGraph::request_outcome(&key, PipelineFamily::Storage, viewport),
            FrameOutcome::Unavailable { viewport }
        );
        assert!(!matches!(
            RenderGraph::request_outcome(&key, PipelineFamily::Fragment, viewport),
            FrameOutcome::Unavailable { .. }
        ));
    }

    /// S4, the lead ruling after slice C2b review pass 3: a bound row that
    /// holds no plane is never drawn through the LUT pass, so it never
    /// paints the neutral window over a zero texture, and its target is
    /// left untouched. The decision the tick's scheduling
    /// runs is `gpu_binding_ready`, a pure function of the registry state
    /// and the slot, so the host pins it: a caller-view row, which owns no
    /// stored texture, stays ready, and a stored row is not ready until an
    /// upload lands, at registration, at `rebind_stored` and after
    /// `install_recovered`.
    #[test]
    fn a_stored_row_with_no_upload_is_not_scheduled_for_the_lut_pass() {
        let mut registry = Registry::new(2);
        let registered = registry.register(
            Pass::Stack(StackPass {
                voi: VoiParams {
                    center: 0.0,
                    width: 1.0,
                    slope: 1.0,
                    intercept: 0.0,
                    ymin: 0.0,
                    ymax: 255.0,
                    fn_kind: 0,
                    invert: 0,
                },
                blend: BlendMode::Composite,
            }),
            StoredRoute::PreApplied,
        );
        assert!(registered.is_ok());
        let Ok(id) = registered else {
            return;
        };
        let index = usize::try_from(id.0).unwrap_or(usize::MAX);
        // A caller-view row owns no stored texture and stays ready.
        let caller_ready = registry
            .states
            .get(index)
            .and_then(Option::as_ref)
            .map(|state| gpu_binding_ready(PassKind::Stack, state, None));
        assert_eq!(
            caller_ready,
            Some(true),
            "a caller-view row with no stored texture is ready"
        );
        // Registration gives the row a zero-initialised stored texture and
        // no upload: not ready.
        let upload = Upload::from_extent(2, 2, 8192)
            .unwrap_or_else(|_| unreachable!("a 2 by 2 extent is inside the texture bound"));
        if let Some(Some(state)) = registry.states.get_mut(index) {
            state.stored = Some(upload);
        }
        let planeless_ready = registry
            .states
            .get(index)
            .and_then(Option::as_ref)
            .map(|state| gpu_binding_ready(PassKind::Stack, state, None));
        assert_eq!(
            planeless_ready,
            Some(false),
            "a stored row with no upload is not scheduled for the LUT pass"
        );
        // The upload lands and the row is ready again.
        if let Some(Some(state)) = registry.states.get_mut(index) {
            state.stored_uploaded = true;
        }
        let uploaded_ready = registry
            .states
            .get(index)
            .and_then(Option::as_ref)
            .map(|state| gpu_binding_ready(PassKind::Stack, state, None));
        assert_eq!(
            uploaded_ready,
            Some(true),
            "a stored row with an upload is scheduled for the LUT pass"
        );
    }

    /// The load op clears the first pass into an acquired surface texture.
    ///
    /// The lead amendment after implementation review passes 4 and 5: the
    /// first pass to draw into a freshly acquired surface texture in a
    /// frame clears it, because an acquired texture's contents are
    /// undefined. A bound viewport's pass is that first pass, so neither
    /// its staleness nor its kind can turn the clear into a load. This
    /// unit test pins `frame_load_op`'s own branch rows. The first two
    /// bound rows pass the exact arguments the encode path passes, two
    /// false placeholders for grouping answers it never computed. The
    /// third bound row passes a staleness the encode path never supplies
    /// for a bound viewport, pinning the branch against it. The call site
    /// that passes those arguments is pinned on the device by
    /// `a_surface_bound_slab_groups_with_nothing_and_clears_when_stale`,
    /// whose all-absent frame dies if the encode site passes grouping
    /// answers instead of the bound flag. The unbound rows are the
    /// shared-target rule of the pass 2 amendment and the lead ruling
    /// after the slice 2a review pass 1: a grouped target clears for its
    /// first pass and loads for every later one, and an ungrouped unstale
    /// target clears for every pass kind, the slab's former load included,
    /// so a pan never leaves stale grey outside the drawn footprint. The
    /// pass kind is no longer an argument, because no branch reads it.
    #[test]
    fn the_load_op_clears_the_first_pass_into_an_acquired_texture() {
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let load = wgpu::LoadOp::Load;
        assert_eq!(super::frame_load_op(true, false, false), clear);
        assert_eq!(super::frame_load_op(true, true, false), clear);
        assert_eq!(super::frame_load_op(false, true, true), clear);
        assert_eq!(super::frame_load_op(false, true, false), load);
        assert_eq!(super::frame_load_op(false, false, true), clear);
        assert_eq!(super::frame_load_op(false, false, false), clear);
    }

    /// PS3.3 values stay `f32` after `textureLoad`. `Rgba8Unorm` is not a
    /// candidate. Tier A does not substitute when `R32Float` cannot be sampled.
    #[test]
    fn preserving_format_keeps_r32_and_refuses_a_tier_a_substitute() {
        let features = [sampleable(), sampleable(), sampleable()];
        assert_eq!(
            Upload::preserving_format(Tier::A, features),
            Ok(wgpu::TextureFormat::R32Float)
        );
        assert_eq!(
            Upload::preserving_format(Tier::B, features),
            Ok(wgpu::TextureFormat::R32Float)
        );
        let missing = [unsampleable(), sampleable(), sampleable()];
        assert_eq!(
            Upload::preserving_format(Tier::A, missing),
            Err(UploadError::FormatUnavailable)
        );
        assert_eq!(
            Upload::preserving_format(Tier::B, missing),
            Ok(wgpu::TextureFormat::Rg32Float)
        );
        let rgba_only = [unsampleable(), unsampleable(), sampleable()];
        assert_eq!(
            Upload::preserving_format(Tier::B, rgba_only),
            Ok(wgpu::TextureFormat::Rgba32Float)
        );
        let none = [unsampleable(), unsampleable(), unsampleable()];
        assert_eq!(
            Upload::preserving_format(Tier::B, none),
            Err(UploadError::FormatUnavailable)
        );
        let chosen = Upload::preserving_format(Tier::B, missing);
        assert!(chosen.is_ok());
        assert_ne!(chosen.ok(), Some(wgpu::TextureFormat::Rgba8Unorm));
    }

    #[test]
    fn a_dirty_bound_peer_blocks_replay_without_consuming_its_dirt() -> Result<(), super::GraphError>
    {
        let mut registry = Registry::new(3);
        let held = registry.register(Pass::VolumeRaycast(any_volume()), StoredRoute::PreApplied)?;
        let peer = registry.register(Pass::VolumeRaycast(any_volume()), StoredRoute::PreApplied)?;
        let _inactive =
            registry.register(Pass::VolumeRaycast(any_volume()), StoredRoute::PreApplied)?;
        let held_state = registry
            .state_mut(held)
            .ok_or(super::GraphError::UnknownViewport)?;
        held_state.surface_bound = true;
        held_state.dirty.clear();
        let peer_state = registry
            .state_mut(peer)
            .ok_or(super::GraphError::UnknownViewport)?;
        peer_state.surface_bound = true;

        assert!(!registry.bound_surfaces_are_clean());
        let peer_state = registry
            .state_mut(peer)
            .ok_or(super::GraphError::UnknownViewport)?;
        assert!(peer_state.dirty.any());
        peer_state.dirty.clear();
        assert!(registry.bound_surfaces_are_clean());
        Ok(())
    }

    #[test]
    fn removal_clears_the_slot_and_reregistration_reuses_it_fully_dirty() {
        let mut registry = Registry::new(1);
        let first = registry.register(Pass::VolumeRaycast(any_volume()), StoredRoute::PreApplied);
        assert!(first.is_ok());
        if let Ok(id) = first {
            assert!(registry.remove(id));
            assert!(!registry.remove(id));
        }
        let again = registry.register(Pass::VolumeRaycast(any_volume()), StoredRoute::PreApplied);
        assert!(matches!(again, Ok(id) if id.0 == 0));
        if let Ok(id) = again {
            let state = registry
                .states
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref);
            assert!(matches!(state, Some(SlotState { dirty, .. }) if *dirty == Dirty::full()));
        }
    }

    #[test]
    fn registry_refuses_beyond_capacity_and_starts_fully_dirty() {
        let mut registry = Registry::new(1);
        let first = registry.register(Pass::VolumeRaycast(any_volume()), StoredRoute::PreApplied);
        assert!(first.is_ok());
        let second = registry.register(Pass::VolumeRaycast(any_volume()), StoredRoute::PreApplied);
        assert!(second.is_err());
        if let Ok(id) = first {
            let state = registry
                .states
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .and_then(Option::as_ref);
            assert!(matches!(state, Some(SlotState { dirty, .. }) if *dirty == Dirty::full()));
        }
    }
}

#[cfg(test)]
mod route_tests {
    use super::{
        ContentKind, EffectiveRoute, Registry, RouteError, SlabPass, StackPass, StoredRoute,
        modality_table_height, route_decision,
    };
    use crate::graph::{BlendMode, Pass, SegPass};

    /// **AC9's shared decision, floor-runnable.**
    ///
    /// A `Tabled` declaration on a slab pass is refused, because the graph
    /// stages the slab's samples itself pre-applied. On a segmentation
    /// overlay it is refused, because that pass composes no VOI text. A
    /// container outside the accepted union is refused through the same
    /// check, `count` 0 included, because `div_ceil(0)` would otherwise
    /// reach `create_texture` as a zero extent. `PreApplied` is legal on
    /// every pass.
    #[test]
    fn the_route_decision_refuses_slab_and_overlay_and_the_bad_ranges() {
        let stack = Pass::Stack(StackPass {
            voi: crate::voi::VoiParams {
                center: 0.0,
                width: 1.0,
                slope: 1.0,
                intercept: 0.0,
                ymin: 0.0,
                ymax: 255.0,
                fn_kind: 1,
                invert: 0,
            },
            blend: BlendMode::Composite,
        });
        let slab = Pass::Slab(SlabPass {
            blend: BlendMode::Average,
            voi: crate::voi::VoiParams {
                center: 0.0,
                width: 1.0,
                slope: 1.0,
                intercept: 0.0,
                ymin: 0.0,
                ymax: 255.0,
                fn_kind: 1,
                invert: 0,
            },
        });
        let overlay = Pass::SegOverlay(SegPass {
            blend: BlendMode::Composite,
        });
        let tabled_16 = StoredRoute::Tabled {
            first: 0,
            count: 65_536,
        };
        assert_eq!(
            route_decision(&slab, tabled_16),
            Err(RouteError::PassRefusesTable),
            "a slab's samples are staged pre-applied by the graph itself"
        );
        assert_eq!(
            route_decision(&overlay, tabled_16),
            Err(RouteError::PassRefusesTable),
            "an overlay composes no VOI text"
        );
        assert_eq!(
            route_decision(&stack, StoredRoute::Tabled { first: 0, count: 0 }),
            Err(RouteError::RangeOutside),
            "count 0 would reach create_texture as a zero extent"
        );
        assert!(route_decision(&stack, tabled_16).is_ok());
        assert!(route_decision(&slab, StoredRoute::PreApplied).is_ok());
        assert!(route_decision(&overlay, StoredRoute::PreApplied).is_ok());
    }

    /// **AC15 and AC16's height arithmetic.**
    ///
    /// A count that is not a multiple of the fold pads its last row:
    /// 4095 values fill 16 rows of 256, and the last row's final texel is
    /// padding no validated index reaches. A count below the fold is one
    /// row, not zero, or `create_texture` would refuse the extent.
    #[test]
    fn the_fold_height_pads_a_non_multiple_and_keeps_small_containers() {
        assert_eq!(modality_table_height(4_095), 16);
        assert_eq!(modality_table_height(16), 1);
        assert_eq!(modality_table_height(256), 1);
        assert_eq!(modality_table_height(65_536), 256);
        assert_eq!(modality_table_height(1), 1);
    }

    /// The starting state a registration records comes from the declaration.
    ///
    /// A `Tabled` route starts table-served over raw integral content and a
    /// `PreApplied` route starts pre-applied. Red under a mutation that
    /// flips either mapping, which is the starting point every flip and
    /// flip-back row builds on.
    #[test]
    fn the_declared_route_maps_to_its_starting_state() {
        let stack = Pass::Stack(StackPass {
            voi: crate::voi::VoiParams {
                center: 0.0,
                width: 1.0,
                slope: 1.0,
                intercept: 0.0,
                ymin: 0.0,
                ymax: 255.0,
                fn_kind: 1,
                invert: 0,
            },
            blend: BlendMode::Composite,
        });
        let mut registry = Registry::new(2);
        let tabled = match registry.register(
            stack,
            StoredRoute::Tabled {
                first: 0,
                count: 256,
            },
        ) {
            Ok(id) => id,
            Err(_) => unreachable!("the tabled registration fits"),
        };
        let tabled_state = registry
            .states
            .get(usize::try_from(tabled.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .unwrap_or_else(|| unreachable!("the tabled viewport is registered"));
        assert_eq!(
            tabled_state.effective,
            EffectiveRoute::Tabled,
            "a declared-Tabled viewport starts on the table"
        );
        assert_eq!(
            tabled_state.content,
            ContentKind::RawIntegral,
            "a declared-Tabled viewport starts raw integral"
        );
        let pre = registry
            .register(
                Pass::Stack(StackPass {
                    voi: crate::voi::VoiParams {
                        center: 0.0,
                        width: 1.0,
                        slope: 1.0,
                        intercept: 0.0,
                        ymin: 0.0,
                        ymax: 255.0,
                        fn_kind: 1,
                        invert: 0,
                    },
                    blend: BlendMode::Composite,
                }),
                StoredRoute::PreApplied,
            )
            .unwrap_or_else(|_| unreachable!("the pre-applied registration fits"));
        let pre_state = registry
            .states
            .get(usize::try_from(pre.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .unwrap_or_else(|| unreachable!("the pre-applied viewport is registered"));
        assert_eq!(
            pre_state.effective,
            EffectiveRoute::PreApplied,
            "a declared-PreApplied viewport starts pre-applied"
        );
        assert_eq!(
            pre_state.content,
            ContentKind::PreApplied,
            "a declared-PreApplied viewport starts with pre-applied content"
        );
    }

    /// **AC9's colour refusals, floor-runnable.**
    ///
    /// A palette is refused wherever the bytes are or will be modality
    /// values, before any upload and on staged content, and a non-palette
    /// table is refused on raw fractional content. Red under a mutation
    /// that drops either refusal arm, which is the guard
    /// `select_colour_lut` runs before any byte is written.
    #[test]
    fn the_colour_refusals_keep_their_error_shape() {
        use super::colour_decision;
        // A palette on a declared-PreApplied viewport, before any upload.
        assert_eq!(
            colour_decision(true, true, ContentKind::PreApplied),
            Err(super::GraphError::ColourUnavailable),
            "the palette would index the modality values every upload stages"
        );
        // A palette on staged pre-applied content.
        assert_eq!(
            colour_decision(true, false, ContentKind::PreApplied),
            Err(super::GraphError::ColourUnavailable),
            "the palette would index modality values as raw"
        );
        // A non-palette on raw fractional content, which only a palette
        // colour mode keeps.
        assert_eq!(
            colour_decision(false, false, ContentKind::RawFractional),
            Err(super::GraphError::ColourUnavailable),
            "raw fractional samples have no correct stage 1 path in the shader"
        );
        // The positive controls: a palette on raw integral content, and a
        // non-palette on pre-applied or raw integral content.
        assert_eq!(
            colour_decision(true, false, ContentKind::RawIntegral),
            Ok(())
        );
        assert_eq!(
            colour_decision(false, true, ContentKind::RawIntegral),
            Ok(())
        );
        assert_eq!(
            colour_decision(false, false, ContentKind::PreApplied),
            Ok(())
        );
    }
}

/// The surface grouping fixture, on a real adapter.
///
/// `bind_surface` cannot run here. A native `wgpu::Surface` is created from
/// a `SurfaceTarget`, and the safe native variants hold a
/// `Box<dyn WindowHandle>` whose macOS handle value is a live `NSView`
/// pointer, which needs an Objective-C runtime dependency the plan does not
/// name, and fabricating the pointer is undefined behaviour behind
/// `SurfaceTargetUnsafe`, which is `unsafe`. The fixture therefore places
/// the one decision state the grouping reads, `SlotState::surface_bound`,
/// through the graph's own registry, and holds no bound object. That is the
/// narrowest real seam that exercises the state on the real frame path.
/// `bind_surface` also writes the attached surface itself, which decides
/// the acquisition and the colour attachment, and this fixture does not
/// exercise that choice. With the state present and no object, the
/// viewport's pass falls back to its registered view, which is the encode
/// the reviewed failure describes for the viewport that goes first.
#[cfg(test)]
mod surface_grouping_tests {
    use crate::caps::TierRequest;
    use crate::gpu::GpuContext;
    use crate::graph::{
        BlendMode, FrameOutcome, Pass, RenderGraph, SlabPass, StackPass, ViewportId,
    };
    use crate::voi::VoiParams;
    use ocelli_pixel::{
        LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence,
        VoiFunction, VoiTransform,
    };
    use ocelli_volume::{PlaneSample, SlabImage};

    fn from_bits(bits: u32) -> f32 {
        f32::from_bits(bits)
    }

    /// The F-227 rescale pairs and windows, pinned as bits, as the sibling
    /// fixtures in `tests/slab.rs` pin them.
    fn pair_chain(slope: u32, intercept: u32, center: u32, width: u32) -> LutChain {
        let modality =
            ModalityTransform::new(None, Some(from_bits(slope)), Some(from_bits(intercept)));
        let voi = VoiTransform::new(
            None,
            &[from_bits(center)],
            &[from_bits(width)],
            0,
            VoiFunction::LinearExact,
            0.0,
            255.0,
        );
        assert!(modality.is_ok() && voi.is_ok());
        let (Ok(modality), Ok(voi)) = (modality, voi) else {
            unreachable!("asserted immediately above")
        };
        let built = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        );
        assert!(built.is_ok());
        match built {
            Ok(chain) => chain,
            Err(_) => unreachable!("asserted immediately above"),
        }
    }

    fn params(chain: &LutChain) -> VoiParams {
        match VoiParams::from_chain(chain) {
            Ok(voi) => voi,
            Err(_) => unreachable!("the fixture chain expresses a uniform"),
        }
    }

    fn float_source(device: &wgpu::Device, queue: &wgpu::Queue, value: f32) -> wgpu::TextureView {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("surface grouping source"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bytes = [value];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&bytes),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }

    fn read_target(context: &GpuContext, target: &wgpu::Texture) -> [f32; 4] {
        let device = context.device();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("surface grouping readback"),
            size: 256,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("surface grouping readback"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(1),
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        context.queue().submit(std::iter::once(encoder.finish()));
        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        let _ = device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        let _ = receiver.recv();
        let Ok(data) = slice.get_mapped_range() else {
            return [0.0; 4];
        };
        let Some(row) = data
            .get(0..16)
            .and_then(|slice| <[u8; 16]>::try_from(slice).ok())
        else {
            return [0.0; 4];
        };
        let mut pixels = [0.0_f32; 4];
        for (index, word) in pixels.iter_mut().enumerate() {
            let Some(chunk) = row
                .get(index * 4..index * 4 + 4)
                .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
            else {
                continue;
            };
            *word = f32::from_le_bytes(chunk);
        }
        pixels
    }

    fn within_two_ulp(got: f32, expected: f32) -> bool {
        if got.to_bits() == expected.to_bits() {
            return true;
        }
        if got.is_sign_negative() != expected.is_sign_negative() {
            return false;
        }
        got.to_bits().abs_diff(expected.to_bits()) <= 2
    }

    /// **The reviewed failure: a surface-bound viewport must group with no
    /// other viewport on its registered target.**
    ///
    /// Two stack viewports are registered on two views of one 1x1 texture
    /// T, and the first carries the decision state `bind_surface` writes.
    /// PS3.3 C.11.1 pins the pair-A rescale as bits, slope `0x3571C0F8` and
    /// intercept `0x44E7C2FC`, applied as multiply then add, so the stored
    /// viewport's uploaded 2372.5 stages `0x44E7C30E`
    /// (1854.095458984375). PS3.3 C.11.2.1.3.2, LINEAR_EXACT centre
    /// `0x44E7C333` width `0x3C23D70A` output 0 to 255, displays it
    /// 12.32666015625, normalized over 255 to 0.04833984375. The bound
    /// viewport's own caller view is `PreApplied`, so its 1x1 texel value
    /// 2371.5 is read as a modality value and staged with nothing. The
    /// first frame draws both, the registration order putting the stored
    /// viewport last, so T holds its 0.04833984375 composite.
    ///
    /// `set_voi` with pair B (`0x3D47EF8C`, `0xC52D91AC`, window centre
    /// `0xC5265588` width 2.0) makes the stored viewport stale. A
    /// window-only `set_voi` with the bound viewport's own pair A marks
    /// it dirty, not stale, in the same tick as the rescale change, which
    /// is the production pan. Its pass encodes first, so the
    /// first-into-target decision must not read it: a grouping that keeps
    /// the bound viewport makes the stale pass load the 1.0 the bound
    /// viewport just drew instead of clearing to `0.0, 0.0, 0.0, 1.0` on
    /// `Rgba32Float`. The fresh upload then re-pre-applies with the
    /// recorded pair, staged `0xC52654C0`, displayed 133.7255859375,
    /// normalized 0.5244140625. A rescale change back to pair A with the
    /// bound viewport clean marks no co-target: the bound viewport does
    /// not encode. The bound viewport's own rescale change marks no
    /// co-target either, so only its clear-only pass encodes.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_surface_bound_viewport_groups_with_nothing_on_its_registered_target() {
        let start = std::time::Instant::now();
        let mut clock = move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let Some(adapter) =
            pollster::block_on(crate::probe::resolve_adapter(TierRequest::Auto, &mut clock))
        else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let opened = pollster::block_on(adapter.open());
        assert!(opened.is_ok(), "an adapter resolved and no device opened");
        let Ok(mut context) = opened else { return };

        let built = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };

        // One texture T, two views: the reviewed shared registered target.
        let texture = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("surface grouping target"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let bound_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let stale_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let pair_a = pair_chain(0x3571_C0F8, 0x44E7_C2FC, 0x44E7_C333, 0x3C23_D70A);
        let pair_b = pair_chain(0x3D47_EF8C, 0xC52D_91AC, 0xC526_5588, 0x4000_0000);

        let registered = graph.register(
            &context,
            bound_view,
            float_source(context.device(), context.queue(), 2371.5),
            Pass::Stack(StackPass {
                voi: params(&pair_a),
                blend: BlendMode::Composite,
            }),
            crate::voi::StoredRoute::PreApplied,
        );
        assert!(registered.is_ok());
        let Ok(bound) = registered else { return };
        assert_eq!(bound, ViewportId(0));
        // The state `bind_surface` writes for a bound viewport. No bound
        // object can exist in this harness, so the pass falls back to the
        // registered view. The helper records the index in the exemption
        // set the tick's grouping assert reads.
        graph.place_surface_bound_for_fixture(usize::try_from(bound.0).unwrap_or(usize::MAX));

        let stored = graph.register_stored(
            &context,
            &adapter,
            stale_view,
            1,
            1,
            Pass::Stack(StackPass {
                voi: params(&pair_a),
                blend: BlendMode::Composite,
            }),
            crate::voi::StoredRoute::PreApplied,
        );
        assert!(stored.is_ok());
        let Ok(stored) = stored else { return };
        assert_eq!(stored, ViewportId(1));
        assert!(
            graph
                .upload_stored(&context, &adapter, stored, 1, 1, &[2372.5])
                .is_ok()
        );

        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 2,
                passes: 2
            }
        );
        let composited = read_target(&context, &texture);
        assert!(
            within_two_ulp(composited[0], 0.048_339_844_f32),
            "the first frame is not the stored viewport's composite: {got}",
            got = composited[0]
        );

        // A window-only `set_voi` with the viewport's own pair A marks the
        // bound viewport dirty, not stale, which is the production pan: a
        // pan and a co-target's rescale change in one tick. Its pass
        // encodes first, so the first-into-target decision must not read
        // it. Under the unfiltered grouping the stale pass would load the
        // 1.0 the bound viewport just drew instead of clearing.
        assert!(graph.set_voi(&context, bound, &pair_a).is_ok());
        // The rescale change makes the stored viewport stale. The bound
        // viewport draws into the texture it acquires, so it is in no
        // grouping: it is not marked, and the stale viewport's pass is
        // the first into T among the grouped viewports, which clears.
        assert!(graph.set_voi(&context, stored, &pair_b).is_ok());
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 2,
                passes: 2
            }
        );
        let cleared = read_target(&context, &texture);
        assert_eq!(
            cleared[0].to_bits(),
            0.0_f32.to_bits(),
            "the shared target did not clear: {got}",
            got = cleared[0]
        );
        assert_eq!(cleared[1].to_bits(), 0.0_f32.to_bits());
        assert_eq!(cleared[2].to_bits(), 0.0_f32.to_bits());
        assert_eq!(cleared[3].to_bits(), 1.0_f32.to_bits());

        // The fresh upload re-pre-applies with the recorded pair and the
        // stored viewport draws its new composite into T.
        assert!(
            graph
                .upload_stored(&context, &adapter, stored, 1, 1, &[2372.5])
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let fresh = read_target(&context, &texture);
        assert!(
            within_two_ulp(fresh[0], 0.524_414_06_f32),
            "the stored viewport did not draw its fresh composite: {got}",
            got = fresh[0]
        );

        // A rescale change back to pair A with the bound viewport clean
        // again. The stale co-target must not mark it: the bound viewport
        // does not encode, so the frame is the stale viewport alone.
        assert!(graph.set_voi(&context, stored, &pair_a).is_ok());
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let restaled = read_target(&context, &texture);
        assert_eq!(
            restaled[0].to_bits(),
            0.0_f32.to_bits(),
            "the restaled target did not clear: {got}",
            got = restaled[0]
        );

        // The recovery upload, so the last frame's target holds no stale
        // viewport. The recorded pair is pair A, so the staged value is
        // `0x44E7C30E` again and the readback is its 0.04833984375.
        assert!(
            graph
                .upload_stored(&context, &adapter, stored, 1, 1, &[2372.5])
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let recovered = read_target(&context, &texture);
        assert!(
            within_two_ulp(recovered[0], 0.048_339_844_f32),
            "the recovered composite is not the pair-A display: {got}",
            got = recovered[0]
        );

        // The bound viewport's own rescale change marks no co-target: only
        // its clear-only pass encodes, and the stored viewport does not.
        assert!(graph.set_voi(&context, bound, &pair_b).is_ok());
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        // Its stale pass is the first and only pass on its target this
        // frame, so the readback is the clear colour, not the loaded
        // composite from the frame before it.
        let rebound_target = read_target(&context, &texture);
        assert_eq!(
            rebound_target[0].to_bits(),
            0.0_f32.to_bits(),
            "the bound viewport's clear-only pass did not clear its target: {got}",
            got = rebound_target[0]
        );
    }

    /// **The same rule for a surface-bound slab, whose staleness is derived.**
    ///
    /// A slab viewport carries the decision state and a stack viewport
    /// shares its registered view. The slab stages pair A's mean of 2371.5
    /// and 2372.5, the shader-order mean `0x44E7C30E`, which pair A's
    /// window displays 12.32666015625, the red channel 0.04833984375, as
    /// AC10 pins. The first frame draws both, the registration order
    /// putting the stack last, so T holds 0.04833984375.
    ///
    /// The pan and the rescale change in one tick: the slab's pass encodes
    /// first and the stale stack's pass must clear, not load what the slab
    /// drew, which is the unfiltered-grouping kill on the slab path. After
    /// the recovery, an all-absent re-stage of the bound slab runs while
    /// the target still holds the stack's fresh composite: the mask
    /// discards every fragment, so the pass writes nothing and the
    /// readback is whatever the load op left. A call site that passed
    /// grouping answers instead of the bound flag, or a bound branch that
    /// loads for a slab, leaves the fresh composite standing there, which
    /// is the mutant that frame kills. The pair-B frame after it pins that
    /// the rescale change encodes a pass: a rescale change that failed to
    /// mark the slab dirty would report no pass at all. A
    /// forced-false staleness is not killed in this fixture, because the
    /// absent mask discards whatever its re-enabled draw writes, so that
    /// mutant dies in `the_stale_slab_clears_and_recovers_on_a_restage`,
    /// whose slab has present pixels. The stack does not encode at the
    /// pair-B frame, so the slab's staleness marks no co-target.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_surface_bound_slab_groups_with_nothing_and_clears_when_stale() {
        let start = std::time::Instant::now();
        let mut clock = move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let Some(adapter) =
            pollster::block_on(crate::probe::resolve_adapter(TierRequest::Auto, &mut clock))
        else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let opened = pollster::block_on(adapter.open());
        assert!(opened.is_ok(), "an adapter resolved and no device opened");
        let Ok(mut context) = opened else { return };

        let built = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };

        // One texture T, two views: the shared registered target.
        let texture = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("surface grouping slab target"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let bound_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let stale_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let pair_a = pair_chain(0x3571_C0F8, 0x44E7_C2FC, 0x44E7_C333, 0x3C23_D70A);
        let pair_b = pair_chain(0x3D47_EF8C, 0xC52D_91AC, 0xC526_5588, 0x4000_0000);

        let registered = graph.register(
            &context,
            bound_view,
            // A slab pass reads its staged value texture, so this source is
            // never sampled.
            float_source(context.device(), context.queue(), 0.0),
            Pass::Slab(SlabPass {
                blend: BlendMode::Average,
                voi: params(&pair_a),
            }),
            crate::voi::StoredRoute::PreApplied,
        );
        assert!(registered.is_ok());
        let Ok(bound) = registered else { return };
        assert_eq!(bound, ViewportId(0));
        // The state `bind_surface` writes for a bound viewport. No bound
        // object can exist in this harness, so the pass falls back to the
        // registered view. The helper records the index in the exemption
        // set the tick's grouping assert reads.
        graph.place_surface_bound_for_fixture(usize::try_from(bound.0).unwrap_or(usize::MAX));

        let stored = graph.register_stored(
            &context,
            &adapter,
            stale_view,
            1,
            1,
            Pass::Stack(StackPass {
                voi: params(&pair_a),
                blend: BlendMode::Composite,
            }),
            crate::voi::StoredRoute::PreApplied,
        );
        assert!(stored.is_ok());
        let Ok(stored) = stored else { return };
        assert_eq!(stored, ViewportId(1));
        assert!(
            graph
                .upload_stored(&context, &adapter, stored, 1, 1, &[2372.5])
                .is_ok()
        );

        let image = SlabImage {
            width: 1,
            height: 1,
            step_mm: 2.5,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 2,
            samples: vec![PlaneSample::Present(2371.5), PlaneSample::Present(2372.5)],
        };
        assert!(
            graph
                .show_slab(&context, &adapter, bound, &image, BlendMode::Average, None)
                .is_ok()
        );

        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 2,
                passes: 2
            }
        );
        let composited = read_target(&context, &texture);
        assert!(
            within_two_ulp(composited[0], 0.048_339_844_f32),
            "the first frame is not the stack's composite: {got}",
            got = composited[0]
        );

        // The pan and the rescale change in one tick: the slab draws its
        // composite first and the stale stack's pass clears over it.
        assert!(graph.set_voi(&context, bound, &pair_a).is_ok());
        assert!(graph.set_voi(&context, stored, &pair_b).is_ok());
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 2,
                passes: 2
            }
        );
        let cleared = read_target(&context, &texture);
        assert_eq!(
            cleared[0].to_bits(),
            0.0_f32.to_bits(),
            "the shared target did not clear: {got}",
            got = cleared[0]
        );

        // The fresh upload re-pre-applies and the stack draws its new
        // composite into T.
        assert!(
            graph
                .upload_stored(&context, &adapter, stored, 1, 1, &[2372.5])
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let fresh = read_target(&context, &texture);
        assert!(
            within_two_ulp(fresh[0], 0.524_414_06_f32),
            "the stack did not draw its fresh composite: {got}",
            got = fresh[0]
        );

        // The acquired-surface clear is pinned at the call site, not only
        // in `frame_load_op`'s own rows, and this frame runs while T still
        // holds the fresh composite. No sample is present, so the mask is
        // all zeros and every fragment discards before any value load:
        // the pass writes nothing, and the readback is whatever the load
        // op left. A call site that passed grouping answers instead of the
        // bound flag would load here, because the re-staged slab is fresh,
        // and so would a bound branch that loads for a slab. Either way
        // the readback is the fresh composite above and not the clear
        // colour, which is the mutant this frame kills.
        let absent = SlabImage {
            width: 1,
            height: 1,
            step_mm: 2.5,
            index_step: [0.0, 0.0, 1.0],
            sample_count: 2,
            samples: vec![PlaneSample::Absent, PlaneSample::Absent],
        };
        assert!(
            graph
                .show_slab(&context, &adapter, bound, &absent, BlendMode::Average, None)
                .is_ok()
        );
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let absent_read = read_target(&context, &texture);
        assert_eq!(
            absent_read[0].to_bits(),
            0.0_f32.to_bits(),
            "the fresh bound slab with no present sample did not clear its target: {got}",
            got = absent_read[0]
        );

        // Pair B on the slab: the staged pair is still pair A, so the
        // derived staleness holds and the clear-only pass is the first and
        // only pass on its target this frame. The outcome pins the encode:
        // a rescale change that failed to mark the slab dirty would report
        // no pass at all. A forced-false staleness survives this frame,
        // because the absent mask above discards whatever its re-enabled
        // draw writes, and dies in
        // `the_stale_slab_clears_and_recovers_on_a_restage`, whose slab
        // has present pixels. A load mutant dies on the all-absent frame
        // above and the test ends there, so this frame adds no load
        // coverage.
        assert!(graph.set_voi(&context, bound, &pair_b).is_ok());
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
        let restaled = read_target(&context, &texture);
        assert_eq!(
            restaled[0].to_bits(),
            0.0_f32.to_bits(),
            "the stale bound slab did not clear its target: {got}",
            got = restaled[0]
        );
    }

    /// The grouping assert's reverse direction, driven through the real
    /// tick.
    ///
    /// A mutant detach path that clears the attached surface and leaves
    /// the flag ends in exactly the state this test places: a bound flag
    /// with no object, outside the fixture exemption, because the
    /// placement helper is the only sanctioned writer and this test does
    /// not call it. The real tick must refuse that state, and does so in
    /// a debug build, where the assert exists. The panic is caught rather
    /// than expected with `#[should_panic]`, because a machine that
    /// resolves tier C has no device to drive the tick with and must
    /// report that it did not apply instead of failing.
    #[test]
    #[cfg(debug_assertions)]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_tick_refuses_a_bound_flag_placed_outside_the_fixture_seam() {
        let start = std::time::Instant::now();
        let mut clock = move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let Some(adapter) =
            pollster::block_on(crate::probe::resolve_adapter(TierRequest::Auto, &mut clock))
        else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let opened = pollster::block_on(adapter.open());
        assert!(opened.is_ok(), "an adapter resolved and no device opened");
        let Ok(mut context) = opened else { return };

        let built = RenderGraph::new(&mut context, 1, wgpu::TextureFormat::Rgba32Float);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };

        // A renderable target, so the only panic this state can produce is
        // the grouping assert and not a validation error from the pass
        // falling back to a view that cannot be rendered into.
        let target = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("surface grouping assert target"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let pair_a = pair_chain(0x3571_C0F8, 0x44E7_C2FC, 0x44E7_C333, 0x3C23_D70A);
        let registered = graph.register(
            &context,
            target.create_view(&wgpu::TextureViewDescriptor::default()),
            float_source(context.device(), context.queue(), 0.0),
            Pass::Stack(StackPass {
                voi: params(&pair_a),
                blend: BlendMode::Composite,
            }),
            crate::voi::StoredRoute::PreApplied,
        );
        assert!(registered.is_ok());
        let Ok(registered) = registered else { return };

        // The state a buggy detach leaves: the surface gone, the flag
        // standing, and no exemption recorded, because the placement
        // helper was not called.
        if let Some(Some(state)) = graph
            .registry
            .states
            .get_mut(usize::try_from(registered.0).unwrap_or(usize::MAX))
        {
            state.surface_bound = true;
        }

        let drove = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.tick(&context)));
        assert!(
            drove.is_err(),
            "the tick accepted a bound flag with no attached surface outside the fixture exemption"
        );
    }
}

/// The surface handover rows, beside the grouping rows they share the seam
/// with.
///
/// [`RenderGraph::move_surface`] moves the cell's one bound surface
/// between its plane row and its slab row. A native test cannot hold a
/// `wgpu::Surface`, for the reason `surface_grouping_tests`' module note
/// records, so these rows drive the registry seam that fixture
/// established: `place_surface_bound_for_fixture` places the one decision
/// state the handover reads, and the graph holds no bound object. The
/// transition clears `from`'s flag, sets `to`'s, marks `to` camera dirty
/// and moves no counter. Each refusal changes nothing.
///
/// The frame-texture half of the transition is not natively observable,
/// and no row claims it: `frame_textures` holds a `wgpu::SurfaceTexture`,
/// which a native test cannot fabricate, and every tick presents or drops
/// each one before it returns, so between two public calls the slot is
/// always `None` and the drop is a guard on an impossible state, the same
/// guard `remove` and the dead-device rebuild carry. The assert reads flag
/// and object, and a tick after a seam-driven move is safe because the
/// handover transfers the fixture exemption to `to`, the row the seam left
/// bound with no object.
#[cfg(test)]
mod surface_handover_tests {
    use crate::caps::TierRequest;
    use crate::gpu::GpuContext;
    use crate::graph::{
        BlendMode, FrameOutcome, GraphError, Pass, RenderGraph, StackPass, ViewportId,
    };
    use crate::voi::VoiParams;
    use ocelli_pixel::{
        LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence,
        VoiFunction, VoiTransform,
    };

    /// The identity chain the handover rows register with. The handover
    /// reads no pixel, so the chain is the exact identity pair the slab
    /// fixtures in `tests/slab.rs` use as their neutral chain.
    fn chain() -> LutChain {
        let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
        let voi = VoiTransform::new(
            None,
            &[127.5],
            &[255.0],
            0,
            VoiFunction::LinearExact,
            0.0,
            255.0,
        );
        assert!(modality.is_ok() && voi.is_ok());
        let (Ok(modality), Ok(voi)) = (modality, voi) else {
            unreachable!("asserted immediately above")
        };
        let built = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        );
        assert!(built.is_ok());
        match built {
            Ok(chain) => chain,
            Err(_) => unreachable!("asserted immediately above"),
        }
    }

    fn params() -> VoiParams {
        match VoiParams::from_chain(&chain()) {
            Ok(voi) => voi,
            Err(_) => unreachable!("the fixture chain expresses a uniform"),
        }
    }

    /// A 1 by 1 renderable target on its own texture, so two handover rows
    /// share no target and no staleness crosses between them.
    fn handover_target(device: &wgpu::Device, label: &'static str) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    }

    /// A zero-filled 1 by 1 R32Float source. The handover reads no texel,
    /// so the source holds no written value.
    fn handover_source(device: &wgpu::Device) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("surface handover source"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    }

    fn register_stack(
        graph: &mut RenderGraph,
        context: &GpuContext,
        label: &'static str,
    ) -> ViewportId {
        match graph.register(
            context,
            handover_target(context.device(), label),
            handover_source(context.device()),
            Pass::Stack(StackPass {
                voi: params(),
                blend: BlendMode::Composite,
            }),
            crate::voi::StoredRoute::PreApplied,
        ) {
            Ok(id) => id,
            Err(_) => unreachable!("the handover viewport fits"),
        }
    }

    fn bound_flag(graph: &RenderGraph, id: ViewportId) -> bool {
        graph
            .registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .is_some_and(|state| state.surface_bound)
    }

    fn camera_dirty(graph: &RenderGraph, id: ViewportId) -> bool {
        graph
            .registry
            .states
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .and_then(Option::as_ref)
            .is_some_and(|state| state.dirty.camera)
    }

    /// **AC15, the transition.** The handover clears `from`'s bound flag,
    /// sets `to`'s, marks `to` camera dirty and leaves `from`'s camera
    /// alone, and neither counter moves: the move uploads nothing and
    /// stages nothing. One clean frame first, so the dirt the row reads is
    /// the dirt the handover wrote. A tick after the move submits the one
    /// row the handover left dirty, which the grouping assert reads
    /// through the exemption the handover transferred, so the row pins the
    /// transfer, and the frame observes the camera mark the move wrote.
    /// The transition's frame-texture drop is not natively observable, for
    /// the reason the module note records: between two public calls the
    /// slot is always `None`, so the row asserts the flags, the dirt and
    /// the counters, which are the observable effects.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn the_surface_handover_moves_the_bound_state_and_marks_the_target_camera() {
        let start = std::time::Instant::now();
        let mut clock = move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let Some(adapter) =
            pollster::block_on(crate::probe::resolve_adapter(TierRequest::Auto, &mut clock))
        else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let opened = pollster::block_on(adapter.open());
        assert!(opened.is_ok(), "an adapter resolved and no device opened");
        let Ok(mut context) = opened else { return };

        let built = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };

        let plane_row = register_stack(&mut graph, &context, "surface handover plane target");
        let slab_row = register_stack(&mut graph, &context, "surface handover slab target");
        assert_eq!(plane_row, ViewportId(0));
        assert_eq!(slab_row, ViewportId(1));

        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 2,
                passes: 2
            }
        );
        assert!(!camera_dirty(&graph, plane_row));
        assert!(!camera_dirty(&graph, slab_row));

        // The seam: the plane row is bound, and the harness holds no
        // object for it. The helper records the index in the exemption set
        // the tick's grouping assert reads.
        graph.place_surface_bound_for_fixture(usize::try_from(plane_row.0).unwrap_or(usize::MAX));

        let uploads_before = graph.uploads();
        let stagings_before = graph.slab_stagings();
        assert_eq!(graph.move_surface(plane_row, slab_row), Ok(()));

        assert!(!bound_flag(&graph, plane_row), "from's flag did not clear");
        assert!(bound_flag(&graph, slab_row), "to's flag did not stand");
        assert!(
            !camera_dirty(&graph, plane_row),
            "the handover marked from's camera"
        );
        assert!(
            camera_dirty(&graph, slab_row),
            "the handover did not mark to's camera"
        );
        assert_eq!(graph.uploads(), uploads_before);
        assert_eq!(graph.slab_stagings(), stagings_before);

        // The tick after the seam-driven move: the grouping assert reads
        // the exemption the handover transferred to `to`, so a handover
        // that left the exemption on `from` dies here before the frame
        // encodes. The frame submits the one row the move left dirty,
        // which also observes the camera mark through a real encode.
        assert_eq!(
            graph.tick(&context),
            FrameOutcome::Submitted {
                viewports: 1,
                passes: 1
            }
        );
    }

    /// **AC15, the not-attached refusal.** A registered `from` with no
    /// attached surface refuses [`GraphError::SurfaceNotAttached`] and
    /// changes nothing.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_move_from_a_row_with_no_surface_refuses_and_changes_nothing() {
        let start = std::time::Instant::now();
        let mut clock = move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let Some(adapter) =
            pollster::block_on(crate::probe::resolve_adapter(TierRequest::Auto, &mut clock))
        else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let opened = pollster::block_on(adapter.open());
        assert!(opened.is_ok(), "an adapter resolved and no device opened");
        let Ok(mut context) = opened else { return };

        let built = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };

        let from = register_stack(&mut graph, &context, "surface handover unbound target");
        let to = register_stack(&mut graph, &context, "surface handover refusal target");
        assert!(!bound_flag(&graph, from));
        let uploads_before = graph.uploads();
        let stagings_before = graph.slab_stagings();
        let from_camera_before = camera_dirty(&graph, from);
        let to_camera_before = camera_dirty(&graph, to);

        assert_eq!(
            graph.move_surface(from, to),
            Err(GraphError::SurfaceNotAttached)
        );

        assert!(!bound_flag(&graph, from));
        assert!(!bound_flag(&graph, to));
        assert_eq!(camera_dirty(&graph, from), from_camera_before);
        assert_eq!(camera_dirty(&graph, to), to_camera_before);
        assert_eq!(graph.uploads(), uploads_before);
        assert_eq!(graph.slab_stagings(), stagings_before);
    }

    /// **AC15, the unknown refusal.** A `from` or a `to` the graph never
    /// issued refuses the existing [`GraphError::UnknownViewport`] and
    /// changes nothing.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_move_with_an_unknown_row_refuses_and_changes_nothing() {
        let start = std::time::Instant::now();
        let mut clock = move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let Some(adapter) =
            pollster::block_on(crate::probe::resolve_adapter(TierRequest::Auto, &mut clock))
        else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let opened = pollster::block_on(adapter.open());
        assert!(opened.is_ok(), "an adapter resolved and no device opened");
        let Ok(mut context) = opened else { return };

        let built = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };

        let bound = register_stack(&mut graph, &context, "surface handover bound target");
        graph.place_surface_bound_for_fixture(usize::try_from(bound.0).unwrap_or(usize::MAX));
        let ghost = ViewportId(7);
        let uploads_before = graph.uploads();
        let stagings_before = graph.slab_stagings();
        let camera_before = camera_dirty(&graph, bound);

        assert_eq!(
            graph.move_surface(bound, ghost),
            Err(GraphError::UnknownViewport)
        );
        assert_eq!(
            graph.move_surface(ghost, bound),
            Err(GraphError::UnknownViewport)
        );

        assert!(bound_flag(&graph, bound), "the refusal moved the flag");
        assert_eq!(camera_dirty(&graph, bound), camera_before);
        assert_eq!(graph.uploads(), uploads_before);
        assert_eq!(graph.slab_stagings(), stagings_before);
    }

    /// **AC15, the already-bound refusal.** A `to` that already holds a
    /// surface refuses [`GraphError::SurfaceAlreadyBound`], so a second
    /// surface is never bound to one canvas, and the refusal changes
    /// nothing.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn a_move_to_a_row_that_already_holds_a_surface_refuses_and_changes_nothing() {
        let start = std::time::Instant::now();
        let mut clock = move || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let Some(adapter) =
            pollster::block_on(crate::probe::resolve_adapter(TierRequest::Auto, &mut clock))
        else {
            println!("this machine resolved tier C, so there is no device");
            return;
        };
        let opened = pollster::block_on(adapter.open());
        assert!(opened.is_ok(), "an adapter resolved and no device opened");
        let Ok(mut context) = opened else { return };

        let built = RenderGraph::new(&mut context, 2, wgpu::TextureFormat::Rgba32Float);
        assert!(built.is_ok());
        let Ok(mut graph) = built else { return };

        let from = register_stack(&mut graph, &context, "surface handover bound from");
        let to = register_stack(&mut graph, &context, "surface handover bound to");
        graph.place_surface_bound_for_fixture(usize::try_from(from.0).unwrap_or(usize::MAX));
        graph.place_surface_bound_for_fixture(usize::try_from(to.0).unwrap_or(usize::MAX));
        let uploads_before = graph.uploads();
        let stagings_before = graph.slab_stagings();
        let from_camera_before = camera_dirty(&graph, from);
        let to_camera_before = camera_dirty(&graph, to);

        assert_eq!(
            graph.move_surface(from, to),
            Err(GraphError::SurfaceAlreadyBound)
        );

        assert!(bound_flag(&graph, from), "the refusal cleared from's flag");
        assert!(bound_flag(&graph, to), "the refusal moved to's flag");
        assert_eq!(camera_dirty(&graph, from), from_camera_before);
        assert_eq!(camera_dirty(&graph, to), to_camera_before);
        assert_eq!(graph.uploads(), uploads_before);
        assert_eq!(graph.slab_stagings(), stagings_before);
    }
}
