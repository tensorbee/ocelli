//! Surface Segmentation strokes in the committed orthographic patient plane.

use ocelli_dicom::SurfaceSegmentation;
use ocelli_pixel::{MaskDisplay, cie_lab_to_linear_srgb};
use ocelli_seg::{Rgba8, SurfaceCutError, cut_surface_plane, stroke_surface_cut};
use ocelli_volume::{ObliquePlane, OrthoImage};

use super::{SegRefusal, Space, composite_strokes, held_stroke_frame, local_contour_point};

pub(super) fn overlay(
    surface: &SurfaceSegmentation,
    frame_of_reference: &str,
    plane: &ObliquePlane,
    image: &OrthoImage,
    available: usize,
) -> Result<Vec<u8>, SegRefusal> {
    if surface.frame_of_reference_uid.as_deref() != Some(frame_of_reference) {
        return Err(SegRefusal::SourceIdentity);
    }
    let frame = held_stroke_frame(plane);
    let bytes = image
        .samples
        .len()
        .checked_mul(4)
        .ok_or(SegRefusal::Budget)?;
    let mut space = Space(available);
    let mut output = space.vec(bytes)?;
    let mut stroke = space.vec(bytes)?;
    output.resize(bytes, 0);
    stroke.resize(bytes, 0);
    for mesh in &surface.surfaces {
        let mut per_mesh = Space(space.0);
        let mut vertices = per_mesh.vec(mesh.vertices.len())?;
        for &point in &mesh.vertices {
            vertices.push(local_contour_point(plane, point).map_err(|_| SegRefusal::Surface)?);
        }
        // The held plane projection already snapped the common geometry
        // tolerance to signed distance zero.
        let segments =
            cut_surface_plane(&vertices, &mesh.triangles, 0.0, per_mesh.0).map_err(|error| {
                match error {
                    SurfaceCutError::Budget => SegRefusal::Budget,
                    SurfaceCutError::Allocation => SegRefusal::Allocation,
                    _ => SegRefusal::Surface,
                }
            })?;
        let [r, g, b] = ocelli_render::mask_display_bytes(MaskDisplay::LinearRgb(
            cie_lab_to_linear_srgb(mesh.recommended_cielab),
        ));
        let a = ocelli_render::byte_from_channel(mesh.opacity * 255.0);
        stroke_surface_cut(
            &segments,
            &frame,
            Rgba8 { r, g, b, a },
            [image.width, image.height],
            &mut stroke,
        )
        .map_err(|_| SegRefusal::Surface)?;
        composite_strokes(&mut output, &stroke, image)?;
    }
    Ok(output)
}
