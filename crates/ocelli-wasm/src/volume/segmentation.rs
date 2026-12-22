//! Registered labels and RT contours on the held MPR plane.

mod rt_contour;
mod surface_outline;

use std::num::NonZeroU32;

use ocelli_core::{Index, Pt, Transform, World};
use ocelli_dicom::{
    BinarySeg, BinarySegError, BinarySegRegistrationError, BinarySegSourceFrame, DicomwebSource,
    ExpectedInstanceIdentity, NormalizedOverlay, OverlayPart10, OverlayPart10Error, ParsedDicom,
    RemoteOverlayEnvelopeError, RtStructureSet, RtStructureSetError, SourceError, SurfaceSegError,
    SurfaceSegmentation, Tag, VR, is_valid_uid, positions_coincide, resolve_binary_seg_sources,
};
use ocelli_pixel::{ImagePlane, MaskDisplay, cie_lab_to_linear_srgb};
use ocelli_seg::{
    ContourPlane, LabelColourLut, LabelGrid, LabelStyle, LocalContourFrame, RegisteredLabelError,
    RegisteredLabelPlane, Rgba8, compose_registered_labels, present_labelmap,
};
use ocelli_volume::{ObliquePlane, OrthoImage, PlaneSample, Volume};

#[cfg(target_arch = "wasm32")]
pub(super) struct SolidSelection {
    mesh: SurfaceSegmentation,
    bounds: [Pt<World>; 2],
    camera: ocelli_render::SolidSurfaceCamera,
    controls: [f64; 5],
}

#[cfg(target_arch = "wasm32")]
fn fit_solid_camera(
    volume: &Volume,
    extent: [u32; 2],
    [azimuth, elevation, pan_x, pan_y, zoom]: [f64; 5],
    [min, max]: [Pt<World>; 2],
) -> Result<ocelli_render::SolidSurfaceCamera, VolumeRefusal> {
    ocelli_render::VolumeRayCamera::fit(volume, extent, azimuth, elevation, [pan_x, pan_y], zoom)
        .and_then(|camera| camera.fit_solid_surface(min, max))
        .map_err(|_| VolumeRefusal::SegSurface)
}

#[cfg(target_arch = "wasm32")]
fn stage_solid(
    viewport: u32,
    mesh: &SurfaceSegmentation,
    camera: &ocelli_render::SolidSurfaceCamera,
    mut space: Space,
) -> Result<(), VolumeRefusal> {
    let mut inputs = space.vec(mesh.surfaces.len()).map_err(volume_refusal)?;
    for surface in &mesh.surfaces {
        inputs.push(ocelli_render::SolidSurfaceMesh {
            vertices: &surface.vertices,
            triangles: &surface.triangles,
            linear_rgb: cie_lab_to_linear_srgb(surface.recommended_cielab)
                .map(|lane| lane.clamp(0.0, 1.0)),
        });
    }
    crate::canvas::volume_publish_solid_surface(viewport, camera, &inputs, space.0)?;
    Ok(())
}

pub(super) const SEGMENTATION_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SegRefusal {
    SourceIdentity,
    RequestedIdentity,
    Fractional,
    Labelmap,
    Shape,
    Budget,
    Allocation,
    Registration,
    Overlap,
    Part10,
    Colour,
    Contour,
    Surface,
}

struct Uid {
    bytes: [u8; 64],
    count: usize,
}

impl Uid {
    fn new(text: &str) -> Option<Self> {
        if !is_valid_uid(text) {
            return None;
        }
        let mut bytes = [0; 64];
        bytes
            .get_mut(..text.len())?
            .copy_from_slice(text.as_bytes());
        Some(Self {
            bytes,
            count: text.len(),
        })
    }

    fn text(&self) -> Option<&str> {
        std::str::from_utf8(self.bytes.get(..self.count)?).ok()
    }
}

/// Exact single-image source evidence from construct, in placed slice order.
pub(super) struct SourcePlane {
    class: Uid,
    instance: Uid,
    plane: ImagePlane,
    projected: f64,
}

impl SourcePlane {
    pub(super) fn read(parsed: &ParsedDicom, plane: ImagePlane, volume: &Volume) -> Option<Self> {
        let object = parsed.object();
        let class = object.get(Tag(0x0008, 0x0016))?;
        let instance = object.get(Tag(0x0008, 0x0018))?;
        if class.vr() != VR::UI || instance.vr() != VR::UI {
            return None;
        }
        let class = class.to_str().ok()?;
        let instance = instance.to_str().ok()?;
        let class = class.strip_suffix('\0').unwrap_or(&class);
        let instance = instance.strip_suffix('\0').unwrap_or(&instance);
        if class != object.meta().media_storage_sop_class_uid()
            || instance != object.meta().media_storage_sop_instance_uid()
        {
            return None;
        }
        Self::from_geometry(class, instance, plane, volume)
    }

    fn from_geometry(
        class: &str,
        instance: &str,
        plane: ImagePlane,
        volume: &Volume,
    ) -> Option<Self> {
        let [x, y, z] = plane.position_vector().to_array();
        let projected = projected(volume, Pt::new(x, y, z));
        projected.is_finite().then_some(Self {
            class: Uid::new(class)?,
            instance: Uid::new(instance)?,
            plane,
            projected,
        })
    }
}

struct AlignedPlane {
    grid: LabelGrid,
    world_to_index: Transform<World, Index>,
}

pub(super) struct AlignedSegmentation {
    grids: Vec<Option<AlignedPlane>>,
    retained_bytes: usize,
}

impl AlignedSegmentation {
    /// The stored grids, plus an exact logical retained charge. Every source
    /// position has one slot, and a source with no mask owns no pixel buffer.
    pub(super) fn prepare(
        seg: &BinarySeg,
        frame_of_reference: &str,
        sources: &[SourcePlane],
        allowance: usize,
    ) -> Result<Self, SegRefusal> {
        let mut space = Space(allowance);
        space.take(size_of::<Self>())?;
        let mut descriptors = space.vec(sources.len())?;
        for source in sources {
            descriptors.push(BinarySegSourceFrame {
                sop_class_uid: source.class.text().ok_or(SegRefusal::SourceIdentity)?,
                sop_instance_uid: source.instance.text().ok_or(SegRefusal::SourceIdentity)?,
                frame_number: NonZeroU32::MIN,
                frame_of_reference_uid: frame_of_reference,
                plane: source.plane,
            });
        }
        let mapping =
            resolve_binary_seg_sources(seg, &descriptors, space.0).map_err(map_registration)?;
        space.items::<usize>(mapping.capacity())?;
        let mut layers = space.vec(mapping.len())?;
        let mut grids = space.vec(sources.len())?;
        for (source_index, source) in sources.iter().enumerate() {
            layers.clear();
            for (frame, &matched_source) in seg.frames.iter().zip(&mapping) {
                if matched_source == source_index {
                    layers.push(RegisteredLabelPlane {
                        width: u32::from(seg.columns),
                        height: u32::from(seg.rows),
                        indices: &frame.labels,
                        world_to_index: frame.geometry.index_to_world().inverse(),
                    });
                }
            }
            let dims = source.plane.dimensions();
            let grid = compose_registered_labels(
                dims.columns(),
                dims.rows(),
                source.plane.index_to_world(),
                &layers,
                space.0,
            )
            .map_err(map_compose)?;
            let plane = grid
                .map(|grid| {
                    space.items::<u16>(grid.indices.capacity())?;
                    Ok(AlignedPlane {
                        grid,
                        world_to_index: source.plane.index_to_world().inverse(),
                    })
                })
                .transpose()?;
            grids.push(plane);
        }
        space.refund_items::<RegisteredLabelPlane<'_>>(layers.capacity())?;
        space.refund_items::<usize>(mapping.capacity())?;
        space.refund_items::<BinarySegSourceFrame<'_>>(descriptors.capacity())?;
        Ok(Self {
            grids,
            retained_bytes: allowance - space.0,
        })
    }

    pub(super) const fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    /// Sample the exact plane grid. Missing reslice samples and points beyond
    /// either terminal source cell remain transparent.
    pub(super) fn sample_plane(
        &self,
        volume: &Volume,
        sources: &[SourcePlane],
        plane: &ObliquePlane,
        image: &OrthoImage,
        available: usize,
    ) -> Result<LabelGrid, SegRefusal> {
        if sources.len() != self.grids.len()
            || !valid_spatial_order(sources)
            || plane.columns != image.width
            || plane.rows != image.height
            || plane.columns == 0
            || plane.rows == 0
        {
            return Err(SegRefusal::Shape);
        }
        let pixels = usize::try_from(plane.columns)
            .ok()
            .and_then(|width| {
                usize::try_from(plane.rows)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .ok_or(SegRefusal::Budget)?;
        if image.samples.len() != pixels {
            return Err(SegRefusal::Shape);
        }
        let mut space = Space(available);
        let mut indices = space.vec(pixels)?;
        let mut samples = image.samples.iter();
        for row in 0..plane.rows {
            for column in 0..plane.columns {
                let label = if matches!(samples.next(), Some(PlaneSample::Present(_))) {
                    self.sample_point(volume, sources, plane.pixel_world(column, row))?
                } else {
                    0
                };
                indices.push(label);
            }
        }
        Ok(LabelGrid {
            width: plane.columns,
            height: plane.rows,
            indices,
        })
    }

    fn sample_point(
        &self,
        volume: &Volume,
        sources: &[SourcePlane],
        patient: Pt<World>,
    ) -> Result<u16, SegRefusal> {
        let Some(index) = nearest_source(sources, projected(volume, patient), volume.spacing[2])
        else {
            return Ok(0);
        };
        let grid = self.grids.get(index).ok_or(SegRefusal::Shape)?;
        let Some(grid) = grid else {
            return Ok(0);
        };
        RegisteredLabelPlane {
            width: grid.grid.width,
            height: grid.grid.height,
            indices: &grid.grid.indices,
            world_to_index: grid.world_to_index,
        }
        .sample_patient(patient)
        .map_err(map_compose)
    }
}

fn valid_spatial_order(sources: &[SourcePlane]) -> bool {
    !sources.is_empty()
        && sources
            .windows(2)
            .all(|pair| matches!(pair, [left, right] if left.projected < right.projected))
}

fn projected(volume: &Volume, point: Pt<World>) -> f64 {
    let [x, y, z] = volume.direction.col(2).to_array();
    (point.x - volume.origin.x) * x
        + (point.y - volume.origin.y) * y
        + (point.z - volume.origin.z) * z
}

fn nearest_source(sources: &[SourcePlane], point: f64, spacing: f64) -> Option<usize> {
    if !point.is_finite() || !spacing.is_finite() || spacing <= 0.0 {
        return None;
    }
    let first = sources.first()?.projected;
    let last = sources.last()?.projected;
    let before = sources
        .get(1)
        .map_or(spacing, |second| second.projected - first);
    let after = sources
        .len()
        .checked_sub(2)
        .and_then(|index| sources.get(index))
        .map_or(spacing, |prior| last - prior.projected);
    if point < first - before * 0.5 || point >= last + after * 0.5 {
        return None;
    }
    let right = sources.partition_point(|source| source.projected <= point);
    let Some(left) = right.checked_sub(1) else {
        return Some(0);
    };
    let Some(successor) = sources.get(right) else {
        return Some(left);
    };
    let predecessor = sources.get(left)?;
    Some(
        if point - predecessor.projected >= successor.projected - point {
            right
        } else {
            left
        },
    )
}

fn map_compose(error: RegisteredLabelError) -> SegRefusal {
    match error {
        RegisteredLabelError::Budget => SegRefusal::Budget,
        RegisteredLabelError::Allocation => SegRefusal::Allocation,
        RegisteredLabelError::ConflictingLabels => SegRefusal::Overlap,
        _ => SegRefusal::Shape,
    }
}

fn map_registration(error: BinarySegRegistrationError) -> SegRefusal {
    match error {
        BinarySegRegistrationError::Budget => SegRefusal::Budget,
        BinarySegRegistrationError::Allocation => SegRefusal::Allocation,
        _ => SegRefusal::Registration,
    }
}

struct Space(usize);

impl Space {
    fn take(&mut self, bytes: usize) -> Result<(), SegRefusal> {
        self.0 = self.0.checked_sub(bytes).ok_or(SegRefusal::Budget)?;
        Ok(())
    }

    fn items<T>(&mut self, count: usize) -> Result<(), SegRefusal> {
        self.take(
            count
                .checked_mul(size_of::<T>())
                .ok_or(SegRefusal::Budget)?,
        )
    }

    fn refund_items<T>(&mut self, count: usize) -> Result<(), SegRefusal> {
        let bytes = count
            .checked_mul(size_of::<T>())
            .ok_or(SegRefusal::Budget)?;
        self.0 = self.0.checked_add(bytes).ok_or(SegRefusal::Budget)?;
        Ok(())
    }

    fn vec<T>(&mut self, count: usize) -> Result<Vec<T>, SegRefusal> {
        self.items::<T>(count)?;
        let mut values = Vec::new();
        values
            .try_reserve_exact(count)
            .map_err(|_| SegRefusal::Allocation)?;
        self.items::<T>(values.capacity() - count)?;
        Ok(values)
    }
}

pub(super) fn source_storage(count: usize) -> Option<Vec<SourcePlane>> {
    Space(SEGMENTATION_BYTES).vec(count).ok()
}

pub(super) enum OverlaySelection {
    Binary(BinaryOverlay),
    RtContours(RtStructureSet),
    Surface(SurfaceSegmentation),
}

pub(super) struct BinaryOverlay {
    aligned: AlignedSegmentation,
    lut: LabelColourLut,
    style: LabelStyle,
    retained: usize,
}

fn overlay_refusal(error: OverlayPart10Error) -> SegRefusal {
    match error {
        OverlayPart10Error::RequestedIdentity => SegRefusal::RequestedIdentity,
        OverlayPart10Error::Binary(BinarySegError::Fractional) => SegRefusal::Fractional,
        OverlayPart10Error::Binary(BinarySegError::Labelmap) => SegRefusal::Labelmap,
        OverlayPart10Error::Budget
        | OverlayPart10Error::Binary(BinarySegError::Budget)
        | OverlayPart10Error::Surface(SurfaceSegError::Budget)
        | OverlayPart10Error::RtStructureSet(RtStructureSetError::Budget) => SegRefusal::Budget,
        OverlayPart10Error::Allocation
        | OverlayPart10Error::Binary(BinarySegError::Allocation)
        | OverlayPart10Error::Surface(SurfaceSegError::Allocation)
        | OverlayPart10Error::RtStructureSet(RtStructureSetError::Allocation) => {
            SegRefusal::Allocation
        }
        OverlayPart10Error::Surface(SurfaceSegError::Identity | SurfaceSegError::SopClass) => {
            SegRefusal::Part10
        }
        OverlayPart10Error::Surface(_) => SegRefusal::Surface,
        OverlayPart10Error::RtStructureSet(
            RtStructureSetError::ContourType
            | RtStructureSetError::PointCount
            | RtStructureSetError::RepeatedVertex
            | RtStructureSetError::AdjacentOverlap
            | RtStructureSetError::RingTopology
            | RtStructureSetError::ContourPlane,
        ) => SegRefusal::Contour,
        _ => SegRefusal::Part10,
    }
}

impl OverlaySelection {
    fn from_part10(
        part10: OverlayPart10<'_>,
        expected: Option<&ExpectedInstanceIdentity>,
        frame_of_reference: &str,
        sources: Option<&[SourcePlane]>,
        style: LabelStyle,
        available: usize,
    ) -> Result<Self, SegRefusal> {
        if part10.is_contour() && !style.outline {
            return Err(SegRefusal::Shape);
        }
        let normalized = match expected {
            Some(expected) => part10.read_overlay_for_request(available, expected),
            None => part10.read_overlay(available),
        };
        let seg = match normalized.map_err(overlay_refusal)? {
            NormalizedOverlay::Binary(seg) => seg,
            NormalizedOverlay::Surface(surface) => return Ok(Self::Surface(surface)),
            NormalizedOverlay::RtStructureSet(rt) => return Ok(Self::RtContours(rt)),
        };

        let sources = sources.ok_or(SegRefusal::SourceIdentity)?;
        // The index retired. The normalized frames now live beside
        // the persistent aligned mask allocation and temporary registration.
        let mut staging = Space(available);
        let normalized = normalized_bytes(&seg)?;
        staging.take(normalized)?;
        staging.take(size_of::<BinaryOverlay>() - size_of::<AlignedSegmentation>())?;
        let lut = build_colours(&seg, &mut staging)?;
        let widths = staging.0;
        let aligned = AlignedSegmentation::prepare(&seg, frame_of_reference, sources, widths)?;
        let retained = available
            .checked_sub(widths)
            .and_then(|retained| retained.checked_sub(normalized))
            .and_then(|retained| retained.checked_add(aligned.retained_bytes()))
            .ok_or(SegRefusal::Budget)?;
        Ok(Self::Binary(BinaryOverlay {
            aligned,
            lut,
            style,
            retained,
        }))
    }

    pub(super) const fn retained_bytes(&self) -> usize {
        match self {
            Self::Binary(grid) => grid.retained,
            Self::RtContours(structure) => structure.retained_bytes(),
            Self::Surface(surface) => surface.retained_bytes(),
        }
    }

    fn overlay_for(
        &self,
        residency: &super::Residency,
        plane: &ObliquePlane,
        image: &OrthoImage,
        available: usize,
    ) -> Result<Vec<u8>, SegRefusal> {
        match self {
            Self::Binary(grid) => grid.overlay_for(
                &residency.volume,
                residency
                    .seg_sources
                    .as_deref()
                    .ok_or(SegRefusal::SourceIdentity)?,
                plane,
                image,
                available,
            ),
            Self::RtContours(structure) => rt_contour::overlay(
                structure,
                &residency.frame_of_reference.0,
                plane,
                image,
                available,
            ),
            Self::Surface(surface) => surface_outline::overlay(
                surface,
                &residency.frame_of_reference.0,
                plane,
                image,
                available,
            ),
        }
    }
}

fn held_stroke_frame(plane: &ObliquePlane) -> LocalContourFrame {
    LocalContourFrame {
        origin: Pt::new(0.0, 0.0, 0.0),
        spacing_x_mm: plane.column_mm,
        spacing_y_mm: plane.row_mm,
    }
}

fn local_contour_point(
    plane: &ObliquePlane,
    point: Pt<World>,
) -> Result<Pt<ContourPlane>, SegRefusal> {
    let local = plane.locate(point).ok_or(SegRefusal::Contour)?;
    let distance = if positions_coincide(local.distance_mm, 0.0) {
        0.0
    } else {
        local.distance_mm
    };
    Ok(Pt::new(
        local.column * plane.column_mm,
        local.row * plane.row_mm,
        distance,
    ))
}

fn composite_strokes(
    output: &mut [u8],
    stroke: &[u8],
    image: &OrthoImage,
) -> Result<(), SegRefusal> {
    for ((pixel, source), sample) in output
        .chunks_exact_mut(4)
        .zip(stroke.chunks_exact(4))
        .zip(image.samples.iter())
    {
        let Some(&alpha) = source.last() else {
            return Err(SegRefusal::Shape);
        };
        if alpha == 0 || matches!(sample, PlaneSample::Absent) {
            continue;
        }
        if pixel.last().is_some_and(|&old| old != 0) && pixel != source {
            return Err(SegRefusal::Overlap);
        }
        pixel.copy_from_slice(source);
    }
    Ok(())
}

impl BinaryOverlay {
    fn overlay_for(
        &self,
        volume: &Volume,
        sources: &[SourcePlane],
        plane: &ObliquePlane,
        image: &OrthoImage,
        available: usize,
    ) -> Result<Vec<u8>, SegRefusal> {
        let mut space = Space(available);
        let grid = self
            .aligned
            .sample_plane(volume, sources, plane, image, space.0)?;
        space.items::<u16>(grid.indices.capacity())?;
        let bytes = grid
            .indices
            .len()
            .checked_mul(4)
            .ok_or(SegRefusal::Budget)?;
        // The shared presenter keeps a second transaction buffer until success.
        space.take(bytes)?;
        let mut overlay = space.vec(bytes)?;
        overlay.resize(bytes, 0);
        present_labelmap(&grid, &self.lut, self.style, &mut overlay)
            .map_err(|_| SegRefusal::Shape)?;
        Ok(overlay)
    }
}

fn build_colours(seg: &BinarySeg, space: &mut Space) -> Result<LabelColourLut, SegRefusal> {
    const TRANSPARENT: Rgba8 = Rgba8 {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    for frame in &seg.frames {
        // A missing recommendation is permissible for an omitted segment,
        // but the overlay must never render that foreground with invented RGB.
        let used = frame.labels.iter().any(|&label| label != 0);
        if used
            && seg
                .segments
                .get(
                    usize::from(frame.segment_number)
                        .checked_sub(1)
                        .ok_or(SegRefusal::Shape)?,
                )
                .is_none_or(|segment| segment.recommended_cielab.is_none())
        {
            return Err(SegRefusal::Colour);
        }
    }
    let mut colours = space.vec(seg.segments.len())?;
    colours.extend(seg.segments.iter().map(|segment| {
        segment.recommended_cielab.map_or(TRANSPARENT, |lab| {
            let [r, g, b] = ocelli_render::mask_display_bytes(MaskDisplay::LinearRgb(
                cie_lab_to_linear_srgb(lab),
            ));
            Rgba8 { r, g, b, a: 128 }
        })
    }));
    Ok(LabelColourLut::from_segment_one(colours))
}

fn normalized_bytes(seg: &BinarySeg) -> Result<usize, SegRefusal> {
    let mut space = Space(usize::MAX);
    space.take(size_of::<BinarySeg>())?;
    space.take(seg.sop_instance_uid.capacity())?;
    space.take(seg.frame_of_reference_uid.capacity())?;
    space.items::<ocelli_dicom::BinarySegSegment>(seg.segments.capacity())?;
    space.items::<ocelli_dicom::BinarySegFrame>(seg.frames.capacity())?;
    for segment in &seg.segments {
        space.take(segment.label.capacity())?;
    }
    for frame in &seg.frames {
        space.items::<u16>(frame.labels.capacity())?;
        if let Some(derivation) = &frame.derivation {
            space.items::<ocelli_dicom::BinarySegReference>(derivation.references.capacity())?;
            for reference in &derivation.references {
                space.take(reference.sop_class_uid.capacity())?;
                space.take(reference.sop_instance_uid.capacity())?;
                if let Some(numbers) = &reference.frame_numbers {
                    space.items::<NonZeroU32>(numbers.capacity())?;
                }
            }
        }
    }
    Ok(usize::MAX - space.0)
}

use super::{VolumeRefusal, VolumeWorker, present_cpu_slot, with_worker};

pub(super) fn volume_refusal(error: SegRefusal) -> VolumeRefusal {
    match error {
        SegRefusal::Shape => VolumeRefusal::SegMode,
        SegRefusal::RequestedIdentity => VolumeRefusal::RemoteIdentity,
        SegRefusal::Fractional => VolumeRefusal::SegFractional,
        SegRefusal::Labelmap => VolumeRefusal::SegLabelmap,
        SegRefusal::SourceIdentity | SegRefusal::Registration => VolumeRefusal::SegSource,
        SegRefusal::Budget | SegRefusal::Allocation => VolumeRefusal::SegBudget,
        SegRefusal::Overlap => VolumeRefusal::SegOverlap,
        SegRefusal::Part10 => VolumeRefusal::SegPart10,
        SegRefusal::Colour => VolumeRefusal::SegColour,
        SegRefusal::Contour => VolumeRefusal::SegContour,
        SegRefusal::Surface => VolumeRefusal::SegSurface,
    }
}

struct RemoteSegRequest<'a> {
    boundary: &'a str,
    expected: ExpectedInstanceIdentity,
}

impl<'a> RemoteSegRequest<'a> {
    fn parse(descriptor: &'a str) -> Result<Self, VolumeRefusal> {
        let mut parts = descriptor.split('\n');
        let (Some(boundary), Some(study), Some(series), Some(instance), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(VolumeRefusal::RemoteIdentity);
        };
        let expected = ExpectedInstanceIdentity::try_new(study, series, instance)
            .map_err(|_| VolumeRefusal::RemoteIdentity)?;
        Ok(Self { boundary, expected })
    }
}

impl VolumeWorker {
    fn seg_target(
        &self,
        viewport: u32,
        handle: u32,
        expected_revision: u32,
        solid: bool,
    ) -> Result<(usize, usize), VolumeRefusal> {
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        if solid && (cell.cpu.is_some() || cfg!(not(target_arch = "wasm32"))) {
            return Err(VolumeRefusal::TierCUnavailable);
        }
        let id = u64::from(handle);
        if cell.residency != id || handle == 0 {
            return Err(VolumeRefusal::WrongResidency);
        }
        if cell.seg_revision != expected_revision {
            return Err(VolumeRefusal::SegRevision);
        }
        if cell.held.is_none()
            || cell.slab.is_some()
            || matches!(cell.request, Some(super::PlaneRequest::AcquiredSpatial(_)))
        {
            return Err(VolumeRefusal::SegMode);
        }
        #[cfg(target_arch = "wasm32")]
        if cell.ray.is_some() {
            return Err(VolumeRefusal::SegMode);
        }
        let residency_index = self
            .residencies
            .iter()
            .position(|entry| entry.id == id)
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let residency = self
            .residencies
            .get(residency_index)
            .ok_or(VolumeRefusal::UnknownResidency)?;
        if !residency.holds.contains(&viewport) {
            return Err(if solid {
                VolumeRefusal::UnknownResidency
            } else {
                VolumeRefusal::WrongResidency
            });
        }
        Ok((index, residency_index))
    }

    pub(super) fn seg_allocation_space(
        &self,
        viewport: u32,
        handle: u32,
        expected_revision: u32,
        style: u32,
    ) -> Result<usize, VolumeRefusal> {
        if !(1..=4).contains(&style) {
            return Err(VolumeRefusal::SegMode);
        }
        self.seg_target(viewport, handle, expected_revision, style == 4)?;
        self.seg_space()
    }

    pub(super) fn seg_space(&self) -> Result<usize, VolumeRefusal> {
        let mut space = Space(SEGMENTATION_BYTES);
        #[cfg(target_arch = "wasm32")]
        space
            .take(crate::canvas::volume_solid_gpu_bytes()?)
            .map_err(volume_refusal)?;
        for residency in &self.residencies {
            if let Some(sources) = &residency.seg_sources {
                space
                    .items::<SourcePlane>(sources.capacity())
                    .map_err(volume_refusal)?;
            }
        }
        for cell in self.cells.iter().filter_map(Option::as_ref) {
            #[cfg(target_arch = "wasm32")]
            if let Some(solid) = &cell.solid {
                space
                    .take(solid.mesh.retained_bytes())
                    .map_err(volume_refusal)?;
            }
            if let Some(selection) = &cell.seg_selection {
                space
                    .take(selection.retained_bytes())
                    .map_err(volume_refusal)?;
            }
            if let Some(rgba) = cell.held.as_ref().and_then(|plane| plane.seg_rgba.as_ref()) {
                space.take(rgba.capacity()).map_err(volume_refusal)?;
                if cell.cpu.is_none() {
                    space.take(rgba.len()).map_err(volume_refusal)?;
                }
            }
        }
        Ok(space.0)
    }

    pub(super) fn seg_plane(
        &self,
        cell: &super::Cell,
        residency: &super::Residency,
        geometry: &ObliquePlane,
        image: &OrthoImage,
    ) -> Result<Option<Vec<u8>>, VolumeRefusal> {
        let Some(selection) = &cell.seg_selection else {
            return Ok(None);
        };
        let mut space = Space(self.seg_space()?);
        reserve_gpu_image(&mut space, cell.cpu.is_none(), image)?;
        selection
            .overlay_for(residency, geometry, image, space.0)
            .map(Some)
            .map_err(volume_refusal)
    }

    #[cfg(target_arch = "wasm32")]
    fn select_solid_surface(
        &mut self,
        handle: u32,
        viewport: u32,
        expected_revision: u32,
        bytes: &[u8],
        capacity: usize,
    ) -> Result<u32, VolumeRefusal> {
        let (index, residency_index) =
            self.seg_target(viewport, handle, expected_revision, true)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        let residency = self
            .residencies
            .get(residency_index)
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let revision = expected_revision
            .checked_add(1)
            .ok_or(VolumeRefusal::SegRevision)?;
        let mut space = Space(self.seg_space()?);
        space.take(capacity).map_err(volume_refusal)?;
        let part10 = OverlayPart10::new(bytes).map_err(|_| VolumeRefusal::SegPart10)?;
        let selection = OverlaySelection::from_part10(
            part10,
            None,
            &residency.frame_of_reference.0,
            residency.seg_sources.as_deref(),
            LabelStyle {
                fill: false,
                outline: true,
            },
            space.0,
        )
        .map_err(volume_refusal)?;
        let OverlaySelection::Surface(structure) = selection else {
            return Err(VolumeRefusal::SegSurface);
        };
        if structure.frame_of_reference_uid.as_deref()
            != Some(residency.frame_of_reference.0.as_str())
        {
            return Err(VolumeRefusal::SegSource);
        }
        space
            .take(structure.retained_bytes())
            .map_err(volume_refusal)?;
        let meshes = &structure.surfaces;
        let Some(first) = meshes.first() else {
            return Err(VolumeRefusal::SegSurface);
        };
        let mut min = first.drawable_bounds.min;
        let mut max = first.drawable_bounds.max;
        for mesh in meshes {
            if mesh.presentation != ocelli_dicom::SurfacePresentation::Solid {
                return Err(VolumeRefusal::SegSurface);
            }
            let bounds = mesh.drawable_bounds;
            min = Pt::new(
                min.x.min(bounds.min.x),
                min.y.min(bounds.min.y),
                min.z.min(bounds.min.z),
            );
            max = Pt::new(
                max.x.max(bounds.max.x),
                max.y.max(bounds.max.y),
                max.z.max(bounds.max.z),
            );
        }
        let (width, height) =
            ocelli_render::device_extent(cell.css_width, cell.css_height, cell.dpr)
                .map_err(|_| VolumeRefusal::SegSurface)?;
        let controls = [0.0, 0.0, 0.0, 0.0, 1.0];
        let bounds = [min, max];
        let camera = fit_solid_camera(&residency.volume, [width, height], controls, bounds)?;
        stage_solid(viewport, &structure, &camera, space)?;
        let current = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(VolumeRefusal::NoCell)?;
        current.solid = Some(SolidSelection {
            mesh: structure,
            bounds,
            camera,
            controls,
        });
        current.drawn = None;
        current.seg_selection = None;
        current.seg_revision = revision;
        Ok(revision)
    }

    /// Re-publish the accepted surfaces against the rebuilt bounds and
    /// resources. The driver has already published the orthographic
    /// fallback for each cell, so a refusal can retire the solid alone.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn reshow_solids(&mut self) {
        for index in 0..self.cells.len() {
            let Some(cell) = self.cells.get(index).and_then(Option::as_ref) else {
                continue;
            };
            let Some(scene) = &cell.solid else {
                continue;
            };
            let viewport = cell.viewport;
            let residency = cell.residency;
            let staged = self.seg_space().and_then(|available| {
                if !self
                    .residencies
                    .iter()
                    .any(|entry| entry.id == residency && entry.holds.contains(&viewport))
                {
                    return Err(VolumeRefusal::WrongResidency);
                }
                stage_solid(viewport, &scene.mesh, &scene.camera, Space(available))
            });
            let Some(cell) = self.cells.get_mut(index).and_then(Option::as_mut) else {
                continue;
            };
            match staged {
                Ok(()) => cell.drawn = None,
                Err(refusal) => {
                    cell.solid = None;
                    self.push_refused(viewport, refusal, residency);
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn move_solid_camera(
        &mut self,
        handle: u32,
        viewport: u32,
        expected_revision: u32,
        controls: [f64; 5],
    ) -> Result<(), VolumeRefusal> {
        if super::glue::device_lost() {
            return Err(VolumeRefusal::DeviceLost);
        }
        let available = self.seg_space()?;
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(VolumeRefusal::NoCell)?;
        if cell.residency != u64::from(handle) || handle == 0 {
            return Err(VolumeRefusal::WrongResidency);
        }
        if cell.seg_revision != expected_revision {
            return Err(VolumeRefusal::SegRevision);
        }
        let scene = cell.solid.as_mut().ok_or(VolumeRefusal::SegMode)?;
        let residency = self
            .residencies
            .iter()
            .find(|entry| entry.id == cell.residency && entry.holds.contains(&viewport))
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let camera = fit_solid_camera(
            &residency.volume,
            scene.camera.extent,
            controls,
            scene.bounds,
        )?;
        crate::canvas::volume_move_solid_camera(viewport, &camera, &scene.camera, available)?;
        scene.camera = camera;
        scene.controls = controls;
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn resize_solid(
        &mut self,
        viewport: u32,
        handle: u32,
        expected_revision: u32,
        canvas: &web_sys::OffscreenCanvas,
        [width, height, dpr]: [f64; 3],
    ) -> Result<(), VolumeRefusal> {
        if super::glue::device_lost() {
            return Err(VolumeRefusal::DeviceLost);
        }
        let available = self.seg_space()?;
        let index = self.cell_index(viewport)?;
        let cell = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(VolumeRefusal::NoCell)?;
        if cell.residency != u64::from(handle) || handle == 0 {
            return Err(VolumeRefusal::WrongResidency);
        }
        if cell.seg_revision != expected_revision {
            return Err(VolumeRefusal::SegRevision);
        }
        let scene = cell.solid.as_mut().ok_or(VolumeRefusal::SegMode)?;
        let residency = self
            .residencies
            .iter()
            .find(|entry| entry.id == cell.residency && entry.holds.contains(&viewport))
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let (x, y) = ocelli_render::device_extent(width, height, dpr)
            .map_err(|_| VolumeRefusal::SegSurface)?;
        let camera = fit_solid_camera(&residency.volume, [x, y], scene.controls, scene.bounds)?;
        crate::canvas::volume_resize_solid(viewport, canvas, &camera, &scene.camera, available)?;
        scene.camera = camera;
        cell.css_width = width;
        cell.css_height = height;
        cell.dpr = dpr;
        Ok(())
    }

    fn change_segmentation(
        &mut self,
        handle: u32,
        viewport: u32,
        expected_revision: u32,
        candidate: Option<(&[u8], usize, LabelStyle)>,
        remote: Option<&RemoteSegRequest<'_>>,
    ) -> Result<u32, VolumeRefusal> {
        let (index, residency_index) =
            self.seg_target(viewport, handle, expected_revision, false)?;
        let cell = self
            .cells
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(VolumeRefusal::NoCell)?;
        let residency = self
            .residencies
            .get(residency_index)
            .ok_or(VolumeRefusal::UnknownResidency)?;
        let plane = cell.held.as_ref().ok_or(VolumeRefusal::SegMode)?;
        let mut space = Space(self.seg_space()?);
        let (replacement, rgba) = if let Some((bytes, capacity, style)) = candidate {
            if !style.fill && !style.outline {
                return Err(VolumeRefusal::SegMode);
            }
            space.take(capacity).map_err(volume_refusal)?;
            let part10 = match remote {
                Some(remote) => DicomwebSource
                    .overlay_part10(bytes, remote.boundary, capacity, space.0)
                    .map_err(|error| match error {
                        RemoteOverlayEnvelopeError::Framing(SourceError::SizeLimit) => {
                            VolumeRefusal::SegBudget
                        }
                        _ => VolumeRefusal::SegPart10,
                    })?,
                None => OverlayPart10::new(bytes).map_err(|_| VolumeRefusal::SegPart10)?,
            };
            let replacement = OverlaySelection::from_part10(
                part10,
                remote.map(|request| &request.expected),
                &residency.frame_of_reference.0,
                residency.seg_sources.as_deref(),
                style,
                space.0,
            )
            .map_err(volume_refusal)?;
            space
                .take(replacement.retained_bytes())
                .map_err(volume_refusal)?;
            let sampled = if plane.gpu_resliced {
                let pixels = usize::try_from(plane.image.width)
                    .ok()
                    .zip(usize::try_from(plane.image.height).ok())
                    .and_then(|(width, height)| width.checked_mul(height))
                    .ok_or(VolumeRefusal::SegBudget)?;
                space
                    .items::<ocelli_volume::PlaneSample>(pixels)
                    .map_err(volume_refusal)?;
                let request = cell.request.ok_or(VolumeRefusal::SegMode)?;
                let (_, image, _) = super::resolve_plane(&residency.volume, cell.base, request)?;
                Some(image)
            } else {
                None
            };
            let image = sampled.as_ref().unwrap_or(&plane.image);
            reserve_gpu_image(&mut space, cell.cpu.is_none(), image)?;
            let overlay = replacement
                .overlay_for(residency, &plane.geometry, image, space.0)
                .map_err(volume_refusal)?;
            (Some(replacement), Some(overlay))
        } else {
            (None, None)
        };
        let revision = expected_revision
            .checked_add(1)
            .ok_or(VolumeRefusal::SegRevision)?;
        let cell = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(VolumeRefusal::NoCell)?;
        let plane = cell.held.as_mut().ok_or(VolumeRefusal::SegMode)?;
        if let Some(slot) = cell.cpu.as_mut() {
            let previous = std::mem::replace(&mut plane.seg_rgba, rgba);
            let result = present_cpu_slot(
                slot,
                cell.css_width,
                cell.css_height,
                cell.window.as_ref(),
                &residency.modality,
                residency.photometric,
                plane,
            );
            #[cfg(target_arch = "wasm32")]
            let result = result.and_then(|()| super::glue::blit(viewport, &slot.bytes));
            if let Err(error) = result {
                plane.seg_rgba = previous;
                return Err(error);
            }
        } else {
            #[cfg(target_arch = "wasm32")]
            {
                use ocelli_render::FrameOutcome;

                if cell.solid.is_some() {
                    crate::canvas::volume_move_surface_to(
                        viewport,
                        crate::surface_state::SurfaceRow::Plane,
                    )?;
                }
                let presented = crate::canvas::with_volume_graph(viewport, |graph, ctx, _, id| {
                    let outcome = graph
                        .draw_ortho_overlay(ctx, id, plane.stamp, rgba.as_deref())
                        .map_err(super::graph_refusal)?;
                    if outcome == FrameOutcome::DeviceLost {
                        return Err(VolumeRefusal::DeviceLost);
                    }
                    if !super::tick_presented(graph, id, outcome) {
                        return Err(VolumeRefusal::SegMode);
                    }
                    Ok(())
                });
                if let Err(error) = presented {
                    if let Some(scene) = &cell.solid {
                        let _ = crate::canvas::volume_move_surface_to(
                            viewport,
                            crate::surface_state::SurfaceRow::Solid,
                        );
                        let _ = crate::canvas::volume_move_solid_camera(
                            viewport,
                            &scene.camera,
                            &scene.camera,
                            space.0,
                        );
                    }
                    return Err(error);
                }
                if cell.solid.take().is_some() {
                    let _ = crate::canvas::volume_release_solid_row(viewport);
                    cell.drawn = Some(plane.stamp);
                }
                plane.seg_rgba = rgba;
            }
            #[cfg(not(target_arch = "wasm32"))]
            return Err(VolumeRefusal::SegMode);
        }
        cell.seg_selection = replacement;
        cell.seg_revision = revision;
        Ok(revision)
    }
}

fn reserve_gpu_image(
    space: &mut Space,
    gpu: bool,
    image: &OrthoImage,
) -> Result<(), VolumeRefusal> {
    if gpu {
        space
            .items::<[u8; 4]>(image.samples.len())
            .map_err(volume_refusal)?;
    }
    Ok(())
}

/// Local MPR construct that retains exact source identities for a subsequent
/// BINARY SEG selection. The ordinary construct remains the no-overlay path.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn volume_construct_seg_sources(series: u32, viewport: u32) -> u32 {
    with_worker(|worker| worker.construct_or_refuse(series, viewport, true)).unwrap_or(0)
}

struct SegCommand {
    viewport: u32,
    handle: u32,
    revision: u32,
    ticket: u32,
    len: u32,
    style: u32,
}

impl SegCommand {
    fn apply(self, worker: &mut VolumeWorker, remote: Option<&RemoteSegRequest<'_>>) -> u32 {
        let Self {
            viewport,
            handle,
            revision,
            ticket,
            len,
            style,
        } = self;
        let result = if remote.is_none() && style == 0 && ticket == 0 && len == 0 {
            worker.change_segmentation(handle, viewport, revision, None, None)
        } else if style == 0 || style > 4 || (remote.is_some() && style == 4) {
            Err(VolumeRefusal::SegMode)
        } else if worker.bulk.as_ref().is_some_and(|bulk| {
            ticket != 0
                && bulk.ticket == ticket
                && bulk.matches_segmentation(viewport, handle, revision, style)
                && usize::try_from(len).ok() == Some(bulk.bytes.len())
        }) {
            let Some(bulk) = worker.bulk.take() else {
                return 0;
            };
            if style == 4 {
                #[cfg(target_arch = "wasm32")]
                {
                    worker.select_solid_surface(
                        handle,
                        viewport,
                        revision,
                        &bulk.bytes,
                        bulk.bytes.capacity(),
                    )
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    Err(VolumeRefusal::TierCUnavailable)
                }
            } else {
                let style = LabelStyle {
                    fill: style & 1 != 0,
                    outline: style & 2 != 0,
                };
                worker.change_segmentation(
                    handle,
                    viewport,
                    revision,
                    Some((&bulk.bytes, bulk.bytes.capacity(), style)),
                    remote,
                )
            }
        } else {
            Err(VolumeRefusal::SegPart10)
        };
        match result {
            Ok(revision) => {
                worker.record_refusal(None, None);
                revision
            }
            Err(refusal) => {
                worker.record_refusal(Some(refusal), None);
                0
            }
        }
    }
}

/// Replace or clear the segmentation on the held orthographic plane.
/// The result names the accepted revision, or zero with the worker refusal.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn volume_change_segmentation(
    viewport: u32,
    handle: u32,
    expected_revision: u32,
    ticket: u32,
    len: u32,
    style: u32,
) -> u32 {
    let command = SegCommand {
        viewport,
        handle,
        revision: expected_revision,
        ticket,
        len,
        style,
    };
    with_worker(|worker| command.apply(worker, None)).unwrap_or(0)
}

/// Apply a requested WADO-RS overlay to the held orthographic plane.
/// The descriptor is the boundary followed by Study, Series and SOP Instance
/// UIDs, separated by newlines. The bulk ticket owns the whole response.
/// A refusal leaves the previous revision and its physical publication live.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn volume_change_remote_segmentation(
    viewport: u32,
    handle: u32,
    expected_revision: u32,
    ticket: u32,
    len: u32,
    style: u32,
    descriptor: &str,
) -> u32 {
    let command = SegCommand {
        viewport,
        handle,
        revision: expected_revision,
        ticket,
        len,
        style,
    };
    with_worker(|worker| match RemoteSegRequest::parse(descriptor) {
        Ok(remote) => command.apply(worker, Some(&remote)),
        Err(refusal) => {
            worker.record_refusal(Some(refusal), None);
            0
        }
    })
    .unwrap_or(0)
}

/// Apply a camera to the exact accepted solid selection. The selection
/// revision is unchanged by camera movement.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn volume_move_solid_surface(
    viewport: u32,
    handle: u32,
    expected_revision: u32,
    controls: &js_sys::Float64Array,
) -> bool {
    with_worker(|worker| {
        let outcome = if controls.length() == 5 {
            let mut lanes = [0.0; 5];
            controls.copy_to(&mut lanes);
            worker.move_solid_camera(handle, viewport, expected_revision, lanes)
        } else {
            Err(VolumeRefusal::SegMode)
        };
        let accepted = outcome.is_ok();
        worker.record_refusal(outcome.err(), None);
        accepted
    })
    .unwrap_or(false)
}

/// Resize the exact live 3D publication while keeping the selection revision.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn volume_resize_solid_surface(
    viewport: u32,
    handle: u32,
    expected_revision: u32,
    canvas: &web_sys::OffscreenCanvas,
    width: f64,
    height: f64,
    dpr: f64,
) -> bool {
    with_worker(|worker| {
        let outcome = worker.resize_solid(
            viewport,
            handle,
            expected_revision,
            canvas,
            [width, height, dpr],
        );
        let accepted = outcome.is_ok();
        worker.record_refusal(outcome.err(), None);
        accepted
    })
    .unwrap_or(false)
}

/// Report the physical scale of the current committed surface for pointer pans.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn volume_solid_surface_scale(viewport: u32, handle: u32, revision: u32) -> f64 {
    with_worker(|worker| {
        let index = worker.cell_index(viewport).ok()?;
        let cell = worker.cells.get(index)?.as_ref()?;
        if cell.residency != u64::from(handle) || cell.seg_revision != revision {
            return None;
        }
        let camera = &cell.solid.as_ref()?.camera;
        let [[x, y, z, _], ..] = camera.clip_rows;
        let [width, _] = camera.extent;
        Some(2.0 / (f64::from(x).hypot(f64::from(y)).hypot(f64::from(z)) * f64::from(width)))
    })
    .flatten()
    .unwrap_or(0.0)
}
