//! One bounded translation refinement step on the renderer's device.

use bytemuck::{Pod, Zeroable};
use glam::{DAffine3, DVec3};
use ocelli_render::{Caps, DeviceIdentity, DeviceState, GpuContext, Tier};
use std::cmp::Ordering;
use wgpu::util::DeviceExt;

use crate::{ComputeCtx, ComputeError, Kernel, dispatch_route};

const CANDIDATES: u32 = 27;
const SCORE_BYTES: u64 = 108;
const MAX_SAMPLES: u32 = 4096;
// Every valid index must be exactly representable by the shader's f32.
const MAX_AXIS: u32 = 1 << 24;

/// An x-fastest level-zero scalar grid on the renderer device.
///
/// Its index-to-patient affine maps continuous voxel centers to LPS millimetres.
pub struct RegistrationSource {
    samples: wgpu::Buffer,
    dimensions: [u32; 3],
    index_to_patient: DAffine3,
    device: DeviceIdentity,
}

impl RegistrationSource {
    /// Reserve the source on the renderer device. Fill `samples()` before use.
    ///
    /// # Errors
    /// Refuses an unsupported device, dimensions beyond the binding limit,
    /// or a non-finite or singular affine.
    pub fn new(
        gpu: &GpuContext,
        dimensions: [u32; 3],
        index_to_patient: DAffine3,
    ) -> Result<Self, RegistrationError> {
        RegistrationRefinement::check_tier(gpu.caps())?;
        if gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost.into());
        }
        validate_affine(index_to_patient)?;
        let cap = gpu
            .device()
            .limits()
            .max_storage_buffer_binding_size
            .min(gpu.caps().max_buffer);
        if dimensions.into_iter().any(|n| n == 0 || n > MAX_AXIS) {
            return Err(RegistrationError::Layout);
        }
        let size = u64::from(product(dimensions).ok_or(RegistrationError::Layout)?) * 4;
        if size > cap {
            return Err(RegistrationError::Layout);
        }
        let samples = gpu.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("ocelli registration samples"),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            samples,
            dimensions,
            index_to_patient,
            device: gpu.device_identity(),
        })
    }

    /// The x-fastest f32 sample storage with `STORAGE` and `COPY_DST` usage.
    /// Fill both sources in comparable intensity units. Each sample used by a
    /// candidate must be finite with magnitude at most `2^55`. Keep the buffers
    /// live and their contents stable through execution of each recorded pass.
    #[must_use]
    pub fn samples(&self) -> &wgpu::Buffer {
        &self.samples
    }
}

/// One local search about a caller-supplied registration.
#[derive(Clone, Copy)]
pub struct RegistrationRequest<'a> {
    /// Reference grid whose voxel centers define the samples to compare.
    pub fixed: &'a RegistrationSource,
    /// Grid sampled trilinearly at the mapped voxel centers.
    pub moving: &'a RegistrationSource,
    /// Seed map from fixed LPS to moving LPS.
    pub fixed_to_moving_patient: DAffine3,
    /// Included lower corner of the fixed index box.
    pub start: [u32; 3],
    /// Excluded upper corner of the fixed index box. At most 4096 samples.
    pub end: [u32; 3],
    /// Positive search step on each moving LPS axis in millimetres.
    pub step_mm: [f64; 3],
}

/// Why a registration request or its result could not be used.
#[derive(Debug, thiserror::Error)]
pub enum RegistrationError {
    /// The requested device or tier cannot dispatch the pass.
    #[error(transparent)]
    Compute(#[from] ComputeError),
    /// Dimensions, region, samples, or device bindings are incompatible.
    #[error("invalid GPU registration layout")]
    Layout,
    /// The affine or step cannot be represented by the shader.
    #[error("invalid registration geometry or patient-space step")]
    Geometry,
    /// At least one pair at the seed was out of bounds or had an invalid sample.
    #[error("initial registration has no valid score over the entire region")]
    InvalidSeed,
    /// Several offsets improved the seed to the same best score.
    #[error("several registration corrections have the same best score")]
    Ambiguous,
}

/// Device-local pipeline for bounded translation refinement.
pub struct RegistrationRefinement {
    device: DeviceIdentity,
    pipeline: wgpu::ComputePipeline,
    lanes: u32,
}

impl RegistrationRefinement {
    /// Check whether a session can use refinement before allocating resources.
    ///
    /// # Errors
    /// Returns `Unavailable` when the resolved tier cannot run compute.
    pub fn check_tier(caps: &Caps) -> Result<(), ComputeError> {
        dispatch_route(caps, Tier::A, false).map(|_| ())
    }

    /// Build the pipeline using the renderer's existing device.
    ///
    /// # Errors
    /// Refuses unsupported capabilities, limits or a lost device.
    pub fn new(gpu: &GpuContext) -> Result<Self, RegistrationError> {
        Self::check_tier(gpu.caps())?;
        if gpu.state() != DeviceState::Live {
            return Err(ComputeError::DeviceLost.into());
        }
        let device = gpu.device();
        let limits = device.limits();
        let lanes = CANDIDATES
            .min(limits.max_compute_workgroup_size_x)
            .min(limits.max_compute_invocations_per_workgroup);
        if lanes == 0
            || CANDIDATES.div_ceil(lanes) > limits.max_compute_workgroups_per_dimension
            || limits.max_storage_buffers_per_shader_stage < 3
            || limits.max_uniform_buffers_per_shader_stage == 0
            || limits.max_uniform_buffer_binding_size
                < u64::try_from(size_of::<Params>()).unwrap_or(u64::MAX)
            || limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
                < SCORE_BYTES
        {
            return Err(RegistrationError::Layout);
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ocelli registration refinement"),
            source: wgpu::ShaderSource::Wgsl(include_str!("registration.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("ocelli registration refinement"),
            layout: None,
            module: &module,
            entry_point: Some("score_candidates"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("lanes", f64::from(lanes))],
                ..Default::default()
            },
            cache: None,
        });
        Ok(Self {
            device: gpu.device_identity(),
            pipeline,
            lanes,
        })
    }

    /// Prepare independent parameters, bindings and score storage for one request.
    ///
    /// # Errors
    /// Refuses an invalid sampling region, geometry, source buffer, or device.
    pub async fn prepare(
        &self,
        gpu: &GpuContext,
        request: RegistrationRequest<'_>,
    ) -> Result<PreparedRegistration, RegistrationError> {
        check_device(&self.device, gpu)?;
        let device = gpu.device();
        check_device(&request.fixed.device, gpu)?;
        check_device(&request.moving.device, gpu)?;
        let params = Params::new(request)?;
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocelli registration parameters"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let scores = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ocelli registration candidate scores"),
            size: SCORE_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        // A caller may explicitly destroy exposed storage before preparation.
        // Map binding validation to the layout refusal.
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ocelli registration request"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: request.fixed.samples.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: request.moving.samples.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: scores.as_entire_binding(),
                },
            ],
        });
        if validation.pop().await.is_some() {
            return Err(RegistrationError::Layout);
        }
        check_device(&self.device, gpu)?;
        Ok(PreparedRegistration {
            device: self.device.clone(),
            pipeline: self.pipeline.clone(),
            bindings,
            scores,
            lanes: self.lanes,
            step_mm: request.step_mm,
        })
    }
}

/// A prepared request and its device-resident scores.
pub struct PreparedRegistration {
    device: DeviceIdentity,
    pipeline: wgpu::ComputePipeline,
    bindings: wgpu::BindGroup,
    scores: wgpu::Buffer,
    lanes: u32,
    step_mm: [f64; 3],
}

impl PreparedRegistration {
    /// Encode the pass into the caller's encoder. The caller owns submission.
    ///
    /// # Errors
    /// Refuses a lost or different device or an unsupported workgroup.
    pub fn encode(&self, ctx: &mut ComputeCtx<'_>) -> Result<(), ComputeError> {
        check_device(&self.device, ctx.gpu())?;
        ctx.dispatch(&RegistrationPass {
            pipeline: &self.pipeline,
            bindings: &self.bindings,
            lanes: self.lanes,
        })
    }

    /// The 27 f32 squared-error sums, valid after the encoded pass executes.
    ///
    /// Candidates run from -1 to +1 step along each axis, with x fastest.
    /// Invalid candidates contain positive infinity. The seed is at index 13.
    #[must_use]
    pub fn scores(&self) -> &wgpu::Buffer {
        &self.scores
    }

    /// Select a translation from this request's completed scores in moving
    /// LPS millimetres. Add it after the seed transform.
    ///
    /// # Errors
    /// Refuses an invalid seed score or multiple equally good improvements.
    pub fn select(&self, scores: &[f32; 27]) -> Result<[f64; 3], RegistrationError> {
        select_correction(self.step_mm, scores)
    }
}

struct RegistrationPass<'a> {
    pipeline: &'a wgpu::ComputePipeline,
    bindings: &'a wgpu::BindGroup,
    lanes: u32,
}

impl Kernel for RegistrationPass<'_> {
    fn tier(&self) -> Tier {
        Tier::A
    }

    fn workgroup(&self, caps: &Caps) -> [u32; 3] {
        [if caps.compute { self.lanes } else { 0 }, 1, 1]
    }

    fn dispatch(&self, ctx: &mut ComputeCtx<'_>) -> Result<(), ComputeError> {
        let mut pass = ctx.encoder().begin_compute_pass(&Default::default());
        pass.set_pipeline(self.pipeline);
        pass.set_bind_group(0, self.bindings, &[]);
        pass.dispatch_workgroups(CANDIDATES.div_ceil(self.lanes), 1, 1);
        Ok(())
    }
}

fn check_device(device: &DeviceIdentity, gpu: &GpuContext) -> Result<(), ComputeError> {
    if !device.belongs_to(gpu) {
        return Err(ComputeError::DeviceMismatch);
    }
    if gpu.state() != DeviceState::Live {
        return Err(ComputeError::DeviceLost);
    }
    Ok(())
}

fn validate_affine(affine: DAffine3) -> Result<(), RegistrationError> {
    if !affine.is_finite() || !affine.inverse().is_finite() {
        return Err(RegistrationError::Geometry);
    }
    Ok(())
}

fn product(dims: [u32; 3]) -> Option<u32> {
    dims.into_iter().try_fold(1, u32::checked_mul)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    fixed: [u32; 4],
    moving: [u32; 4],
    start: [u32; 4],
    extent: [u32; 4],
    fixed_axes: [[f32; 4]; 3],
    candidates: [[f32; 4]; 27],
}

impl Params {
    fn new(request: RegistrationRequest<'_>) -> Result<Self, RegistrationError> {
        let [x, y, z] = request.start;
        let [ex, ey, ez] = request.end;
        if request
            .end
            .into_iter()
            .zip(request.start)
            .zip(request.fixed.dimensions)
            .any(|((end, start), dim)| end <= start || end > dim)
        {
            return Err(RegistrationError::Layout);
        }
        let extent = [ex - x, ey - y, ez - z];
        let count = product(extent)
            .filter(|&n| n <= MAX_SAMPLES)
            .ok_or(RegistrationError::Layout)?;
        validate_affine(request.fixed_to_moving_patient)?;
        if request
            .step_mm
            .into_iter()
            .any(|step| !step.is_finite() || step <= 0.)
        {
            return Err(RegistrationError::Geometry);
        }
        let patient_to_moving = request.moving.index_to_patient.inverse();
        let fixed_to_moving =
            patient_to_moving * request.fixed_to_moving_patient * request.fixed.index_to_patient;
        validate_affine(fixed_to_moving)?;
        let first =
            fixed_to_moving.transform_point3(DVec3::new(f64::from(x), f64::from(y), f64::from(z)));
        let [nx, ny, nz] = extent.map(|n| f64::from(n - 1));
        let [ax, ay, az] = fixed_to_moving
            .matrix3
            .to_cols_array_2d()
            .map(DVec3::from_array);
        let corners = [nx * ax, ny * ay, nz * az];
        let lower = corners
            .into_iter()
            .map(|v| v.min(DVec3::ZERO))
            .sum::<DVec3>();
        let upper = corners
            .into_iter()
            .map(|v| v.max(DVec3::ZERO))
            .sum::<DVec3>();
        let last = DVec3::from_array(request.moving.dimensions.map(|n| f64::from(n - 1)));
        let candidates = std::array::from_fn(|index| {
            let adjustment = patient_to_moving
                .transform_vector3(DVec3::from_array(candidate_offset(index, request.step_mm)));
            let start = first + adjustment;
            // The extrema on an affine box occur at corners. Decide full
            // support in f64 before narrowing any sampling coordinates.
            if (start + lower).cmpge(DVec3::ZERO).all() && (start + upper).cmple(last).all() {
                start.as_vec3().extend(1.).to_array()
            } else {
                [0.; 4]
            }
        });
        let fixed_axes = [(nx, ax), (ny, ay), (nz, az)].map(|(length, axis)| {
            if length > 0. {
                axis.as_vec3().extend(0.).to_array()
            } else {
                [0.; 4]
            }
        });
        if !first.is_finite()
            || !lower.is_finite()
            || !upper.is_finite()
            || fixed_axes
                .into_iter()
                .flatten()
                .any(|component| !component.is_finite())
        {
            return Err(RegistrationError::Geometry);
        }
        let [fx, fy, fz] = request.fixed.dimensions;
        let [mx, my, mz] = request.moving.dimensions;
        Ok(Self {
            fixed: [fx, fy, fz, count],
            moving: [mx, my, mz, 0],
            start: [x, y, z, 0],
            extent: [ex - x, ey - y, ez - z, 0],
            fixed_axes,
            candidates,
        })
    }
}

fn candidate_offset(index: usize, [sx, sy, sz]: [f64; 3]) -> [f64; 3] {
    let step = |axis, length: f64| match axis {
        0 => -length,
        1 => 0.,
        _ => length,
    };
    [
        step(index % 3, sx),
        step(index / 3 % 3, sy),
        step(index / 9, sz),
    ]
}

fn select_correction(step_mm: [f64; 3], scores: &[f32; 27]) -> Result<[f64; 3], RegistrationError> {
    let seed = scores[13];
    if !seed.is_finite() || seed < 0. {
        return Err(RegistrationError::InvalidSeed);
    }
    let mut best = seed;
    let mut winner = None;
    let mut tied = false;
    for (index, &score) in scores
        .iter()
        .enumerate()
        .filter(|(_, score)| score.is_finite() && **score >= 0.)
    {
        match score.partial_cmp(&best) {
            Some(Ordering::Less) => {
                best = score;
                winner = Some(index);
                tied = false;
            }
            Some(Ordering::Equal) if winner.is_some() => tied = true,
            _ => {}
        }
    }
    if tied {
        return Err(RegistrationError::Ambiguous);
    }
    let Some(index) = winner else {
        return Ok([0.; 3]);
    };
    Ok(candidate_offset(index, step_mm))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_route_refuses_without_compute() {
        for (tier, compute) in [(Tier::B, true), (Tier::Cpu, false), (Tier::A, false)] {
            let caps = Caps {
                tier,
                compute,
                max_buffer: 0,
                max_tex_3d: 0,
            };
            assert!(matches!(
                RegistrationRefinement::check_tier(&caps),
                Err(ComputeError::Unavailable { required: Tier::A, resolved }) if resolved == tier
            ));
        }
        assert!(
            RegistrationRefinement::check_tier(&Caps {
                tier: Tier::A,
                compute: true,
                max_buffer: 1024,
                max_tex_3d: 1,
            })
            .is_ok()
        );
    }

    #[test]
    fn only_a_unique_improvement_can_move_the_seed() -> Result<(), RegistrationError> {
        let step = [1., 2., 4.];
        let mut scores = [5.; 27];
        assert_eq!(select_correction(step, &scores)?.map(f64::to_bits), [0; 3]);
        scores[0] = 1.;
        scores[26] = 1.;
        assert!(matches!(
            select_correction(step, &scores),
            Err(RegistrationError::Ambiguous)
        ));
        scores[26] = 0.;
        assert_eq!(
            select_correction(step, &scores)?.map(f64::to_bits),
            step.map(f64::to_bits)
        );
        scores[13] = f32::INFINITY;
        assert!(matches!(
            select_correction(step, &scores),
            Err(RegistrationError::InvalidSeed)
        ));
        Ok(())
    }
}
