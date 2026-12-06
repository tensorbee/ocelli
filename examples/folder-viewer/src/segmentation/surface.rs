//! Native acquired outlines cut from the same physical Surface meshes as MPR.

use ocelli_core::Pt;
use ocelli_dicom::{FrameGeometry, SurfaceSegmentation, positions_coincide};
use ocelli_pixel::{MaskDisplay, cie_lab_to_linear_srgb};
use ocelli_seg::{Rgba8, SurfaceCutError, cut_surface_plane, stroke_surface_cut};

use super::{Budget, NativeSegError, plane::AcquiredContourPlane};

pub(super) fn outline(
    surface: &SurfaceSegmentation,
    geometry: FrameGeometry,
    space: &mut Budget,
) -> Result<Option<Vec<u8>>, NativeSegError> {
    let plane = AcquiredContourPlane::new(geometry);
    let bytes = plane.rgba_bytes()?;
    let mut output = None::<Vec<u8>>;
    let mut scratch = None::<Vec<u8>>;
    for mesh in &surface.surfaces {
        let bounds = mesh.drawable_bounds;
        let mut entirely_above = true;
        let mut entirely_below = true;
        for x in [bounds.min.x, bounds.max.x] {
            for y in [bounds.min.y, bounds.max.y] {
                for z in [bounds.min.z, bounds.max.z] {
                    let distance = plane.world_to_index.apply(Pt::new(x, y, z)).z;
                    if !distance.is_finite() {
                        return Err(NativeSegError::Surface);
                    }
                    let coincident = positions_coincide(distance, 0.0);
                    entirely_above &= !coincident && distance > 0.0;
                    entirely_below &= !coincident && distance < 0.0;
                }
            }
        }
        if entirely_above || entirely_below {
            continue;
        }
        // Charge persistent raster storage before running the cutter.
        // Later meshes share these same buffers.
        let stroke = match scratch {
            Some(ref mut scratch) => scratch,
            None => {
                let mut raster = space.vec(bytes)?;
                raster.resize(bytes, 0);
                scratch.insert(raster)
            }
        };
        let out = match output {
            Some(ref mut output) => output,
            None => {
                let mut raster = space.vec(bytes)?;
                raster.resize(bytes, 0);
                output.insert(raster)
            }
        };
        let mut per_mesh = Budget(space.0);
        let mut vertices = per_mesh.vec(mesh.vertices.len())?;
        for &point in &mesh.vertices {
            vertices.push(plane.project(point));
        }
        let segments =
            cut_surface_plane(&vertices, &mesh.triangles, 0.0, per_mesh.0).map_err(|error| {
                match error {
                    SurfaceCutError::Budget => NativeSegError::Budget,
                    SurfaceCutError::Allocation => NativeSegError::Allocation,
                    _ => NativeSegError::Surface,
                }
            })?;
        let [r, g, b] = ocelli_render::mask_display_bytes(MaskDisplay::LinearRgb(
            cie_lab_to_linear_srgb(mesh.recommended_cielab),
        ));
        let a = ocelli_render::byte_from_channel(mesh.opacity * 255.0);
        stroke_surface_cut(
            &segments,
            &plane.frame,
            Rgba8 { r, g, b, a },
            plane.extent,
            stroke,
        )
        .map_err(|_| NativeSegError::Surface)?;
        merge_stroke(out, stroke)?;
    }
    Ok(output.filter(|output| output.chunks_exact(4).any(|pixel| pixel.last() != Some(&0))))
}

pub(super) fn merge_stroke(output: &mut [u8], stroke: &[u8]) -> Result<(), NativeSegError> {
    for (destination, source) in output.chunks_exact_mut(4).zip(stroke.chunks_exact(4)) {
        if source.last() == Some(&0) {
            continue;
        }
        if destination.last().is_some_and(|&alpha| alpha != 0) && destination != source {
            return Err(NativeSegError::Composition);
        }
        destination.copy_from_slice(source);
    }
    Ok(())
}
