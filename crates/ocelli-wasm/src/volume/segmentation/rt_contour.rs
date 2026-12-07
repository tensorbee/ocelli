//! RT contours drawn in the actual held orthographic plane.

use ocelli_core::Pt;
use ocelli_dicom::{RtContour, RtContourKind, RtStructureSet};
use ocelli_seg::{
    ContourError, ContourGeometricType, LabelColourLut, LocalContour, Rgba8, cut_rt_contour,
    present_contour,
};
use ocelli_volume::{ObliquePlane, OrthoImage};

use super::{SegRefusal, Space, composite_strokes, held_stroke_frame, local_contour_point};

pub(super) fn overlay(
    structure: &RtStructureSet,
    frame_of_reference: &str,
    plane: &ObliquePlane,
    image: &OrthoImage,
    available: usize,
) -> Result<Vec<u8>, SegRefusal> {
    let mut rois = structure
        .rois
        .iter()
        .filter(|roi| roi.frame_of_reference_uid == frame_of_reference && !roi.contours.is_empty())
        .peekable();
    if rois.peek().is_none() {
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
    // The shared contour presenter keeps its own pending transaction.
    space.take(bytes)?;
    output.resize(bytes, 0);
    stroke.resize(bytes, 0);
    for roi in rois {
        let [r, g, b] = roi.display_rgb.ok_or(SegRefusal::Colour)?;
        let mut per_roi = Space(space.0);
        let mut colours = per_roi.vec(1)?;
        colours.push(Rgba8 { r, g, b, a: 255 });
        let lut = LabelColourLut::from_segment_one(colours);
        for path in &roi.contours {
            let Some(path) = in_plane(path, plane, per_roi.0)? else {
                continue;
            };
            match present_contour(&path, &frame, &lut, image.width, image.height, &mut stroke) {
                Ok(()) => {}
                Err(ContourError::Empty) => continue,
                Err(_) => return Err(SegRefusal::Contour),
            }
            composite_strokes(&mut output, &stroke, image)?;
        }
    }
    Ok(output)
}

fn in_plane(
    path: &RtContour,
    held: &ObliquePlane,
    available: usize,
) -> Result<Option<LocalContour>, SegRefusal> {
    if !path.is_planar() {
        return Err(SegRefusal::Contour);
    }
    let count = path.patient_points.len();
    let mut space = Space(available);
    let mut points = space.vec(count)?;
    for &[x, y, z] in &path.patient_points {
        points.push(local_contour_point(held, Pt::new(x, y, z))?);
    }
    let kind = match path.kind {
        RtContourKind::Point => ContourGeometricType::Point,
        RtContourKind::OpenPlanar => ContourGeometricType::OpenPlanar,
        RtContourKind::ClosedPlanar => ContourGeometricType::ClosedPlanar,
    };
    let local = LocalContour {
        segment: 1,
        kind,
        points,
    };
    cut_rt_contour(local, space.0).map_err(|error| match error {
        ContourError::Budget => SegRefusal::Budget,
        _ => SegRefusal::Contour,
    })
}
