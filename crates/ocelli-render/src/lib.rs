//! wgpu device, render graph, WGSL shaders, backend tiers.
//!
//! Targets: wasm32 yes, native yes. See `docs/hld/03-architecture-and-crates.md`.
//!
//! F-001 creates the crate. F-008 gives it the device-ownership contract.
//! F-004 resolves the tier, **F-037 (E6.1, S11) creates the long-lived device
//! and makes device loss an observable state**, and **F-038 (E6.2, S12) adds
//! the render graph and frame scheduler in `graph`**. **F-040 (E6.4, S13)
//! uploads stored samples** into an `R32Float` texture created at
//! registration. `set_voi` does not upload that texture again.
//! **F-044 (E6.8, S13) uploads a colour LUT** as an `Rgba8Unorm` texture of
//! height 1, created when a preset or a palette is selected. `set_voi` does
//! not upload that texture either. `lut_uploads` counts the colour upload.
//! `uploads` stays the stored-sample counter.
//! **F-043 (E6.7, S14) uploads each ready brick** as a 3D texture at the
//! brick's own sample format and true extent. `set_voi` does not upload
//! those textures. `brick_uploads` counts them.
//! **F-057 (E8.7, S19) calls that upload** for each ready brick whose bytes
//! changed. An incomplete brick has no texture.
//! **F-060 (E9.2, S21) indexes a 256-entry opacity uniform** from the display
//! value. The default table is the constant `0.5` F-059 locked. `set_opacity`
//! writes that uniform and does not upload a brick.
//! **F-061 (E9.3, S21) shades that colour in the fragment shader.** The
//! default weights are ambient 1 and diffuse 0, so the F-060 colour stays.
//! `set_shade` writes a 16-byte uniform and does not upload a brick.
//! **F-062 (E9.4, S21) clips that ray to at most six patient planes.** The
//! default list is empty, so the unlit integral stays until
//! `set_clip_planes`. That call writes a 256-byte uniform and does not
//! upload a brick.
//! **F-063 (E10.1, S22) uploads a labelmap** as an `Rgba8Unorm` overlay.
//! The bytes come from `ocelli-seg`. The copy shader does not run the image
//! VOI. `set_voi` still returns `PassHasNoUniform` for that pass.
//! **F-039 (E6.3, S13) attaches a surface** from the same `wgpu::Instance`
//! the adapter was opened on, and sizes the backing store with
//! [`extent::device_extent`].
//!
//! The device lifecycle is split the same way tier resolution is. `caps` holds
//! the two decisions, [`caps::opens_a_device`] and [`caps::recovers_from`],
//! both total matches testable with no adapter. `probe` holds the
//! `request_device` call and [`probe::ResolvedAdapter`]. `gpu` holds the device
//! once it exists, its loss state and its rebuild.
//!
//! **`voi` is the fourth module and the crate's first shader**, added by F-041
//! (E6.5, S11). It holds HLD section 18.4's uniform, [`voi::VoiParams`], and the
//! WGSL that reads it, [`voi::VOI_WGSL`]. The division section 18 draws is that
//! `ocelli-pixel` owns the LUT values and this crate owns the layout. **The
//! WGSL does evaluate the three window formulas**, because section 18.4's
//! uniform hands a shader `center`, `width` and `fn_kind` and a shader given
//! those has to evaluate something. What it does not do is make a LUT
//! DECISION: it is handed no input from which it could re-select a window,
//! recompute inversion or apply a sequence. The Rust in `voi` computes nothing
//! at all and only reads a resolved chain. The WGSL carries no entry
//! point and is composed by its consumer, which is F-038's render graph and
//! the shader tests beside it.
//!
//! Tier resolution is split across two modules on purpose. `caps` decides and
//! touches no GPU, `probe` touches the GPU and decides nothing. Everything
//! that can be WRONG about a tier is in `caps`, which needs no adapter to
//! test.
//!
//! **This crate is the only one permitted to create a `wgpu::Device`.** HLD
//! section 31: "ocelli-compute never creates a wgpu::Device; it borrows the
//! one ocelli-render owns. Two devices cannot share textures, which would
//! defeat the entire point." `ci/check-device-ownership.sh` asserts it.
//!
//! **This crate is not `no_std`**, unlike the other core crates, because wgpu
//! needs `std`. That is part of deviation D-10 and it is recorded there rather
//! than left as an unexplained absence.

#![doc(test(attr(forbid(unsafe_code))))]

pub mod attestation;
pub mod brick_upload;
pub mod caps;
pub mod clip;
pub mod colour;
mod contour;
pub mod cpu;
pub mod extent;
pub mod filter;
pub mod fusion;
pub mod gpu;
pub mod graph;
pub mod interpolation;
mod labelmap;
pub mod opacity;
pub mod ortho;
pub mod probe;
pub mod progressive;
mod ray_camera;
pub mod shade;
pub mod slab;
mod solid_surface;
mod solid_surface_gpu;
mod surface;
pub mod tier_b;
pub mod voi;
mod volume_surface;

pub use ray_camera::{VolumeRayCamera, VolumeRayCameraError};
pub use solid_surface::{SOLID_SURFACE_WGSL, SolidSurfaceCamera};
pub use solid_surface_gpu::{
    SolidSurfaceDepth, SolidSurfaceError, SolidSurfaceMesh, SolidSurfacePipeline, SolidSurfaceRow,
};

pub use brick_upload::{BrickPlan, BrickUploadError, brick_bytes_match, brick_format, brick_plan};
pub use caps::{
    AdapterFacts, Caps, DecidedBy, FailedAdapter, FillRate, FillRateBands, OverrideOutcome,
    ProbeOutcome, Resolution, SimdSupport, SoftwareVerdict, Tier, TierEvidence, TierRequest,
    TierSignals, candidate_order, classify, compute_available, opens_a_device, recovers_from,
};
pub use clip::ClipPlane;
pub use colour::{
    ColourLut, ColourLutError, IccProfilePresence, PresetId, colour_lut_for, display_index,
    mask_display_bytes,
};
pub use contour::{ContourDrawError, ContourView};
// F-247. `CpuRaster::set_mask` takes the mask type, so the session that
// names the mask's own type reaches it through this crate's surface, the
// one edge the render-worker feature already declares.
pub use cpu::{
    CpuRaster, MonoSource, RasterColor, RasterError, RasterGrid, RasterQuality, RasterResult,
    byte_from_channel, colour_bytes_into, converted_rgb_bytes_into,
    stored_colour_is_a_display_byte, texel_of,
};
pub use extent::{ExtentError, css_from_device, device_extent};
pub use fusion::{
    FusionError, FusionLedger, FusionRequest, colour_after_voi, composite, composite_sample,
    fusion_module,
};
pub use gpu::{
    DeviceError, DeviceIdentity, DeviceLoss, DeviceState, GpuContext, GraphResources, Recovered,
    SharedEncoder, SurfaceError,
};
pub use graph::{
    BlendMode, DEFAULT_RAY_RESIDENCY_BYTES, Dirty, FrameOutcome, GraphError, LabelmapDrawError,
    OrthoVolumeOverlay, Pass, PassKind, PipelineFamily, PipelineKey, RAY_SAMPLED_BINDINGS, RayAxis,
    RenderGraph, STORED_FORMAT, SegPass, SlabPass, SlabTag, StackPass, UNORM8_WGSL, Upload,
    UploadError, ViewportId, VolumeBrick, VolumePass, VolumeRaySource, device_camera_words,
    sampled_texture_limit, tier_b_fragment_module, unorm8_constant, unorm8_target,
    volume_ray_admission, volume_ray_module,
};
pub use interpolation::{
    Interpolation, InterpolationError, TierSample, available, available_when, blend_display,
    blend_on_tier, blend_points, write_sample,
};
pub use ocelli_pixel::PresentationMask;
pub use opacity::{OpacityError, OpacityPreset, OpacityTable};
pub use ortho::{
    Background, OrthoError, PlaneStamp, blend_cpu_plane_overlay, copy_plane_stored,
    present_cpu_plane, present_plane,
};
#[cfg(not(target_arch = "wasm32"))]
pub use probe::resolve_native_gl;
pub use probe::{
    Edge, Passes, ResolvedAdapter, WebGlOpened, WebGlProbe, resolve, resolve_adapter, resolve_webgl,
};
pub use progressive::{ProgressError, ProgressReport, sync_ready_bricks};
pub use shade::{ShadeError, ShadeWeights};
pub use slab::{
    SlabError, fragment_keys_for, present_slab, slab_blend_code, slab_compile_list, slab_module,
};
pub use surface::{SurfaceDrawError, SurfaceView};
pub use tier_b::{
    Section183Error, Section183Pixels, StageOnePairs, read_section_18_3, read_stage_one_pairs,
    stored_format_name,
};
pub use voi::{
    MODALITY_FOLD, ModalityRoute, RouteError, StoredRoute, VOI_WGSL, VoiParams, VoiParamsError,
    fill_modality_table,
};

/// The crate's own name. The scaffold test asserts it matches Cargo's, which
/// is the one mistake a copy-pasted crate skeleton actually makes.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    #[test]
    fn scaffold_declares_its_own_name() {
        assert_eq!(super::CRATE_NAME, env!("CARGO_PKG_NAME"));
        assert!(super::CRATE_NAME.starts_with("ocelli"));
    }
}
