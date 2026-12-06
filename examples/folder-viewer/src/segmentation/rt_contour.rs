//! Native RT Structure Set outlines on an acquired image's patient plane.

use ocelli_core::Pt;
use ocelli_dicom::{FrameGeometry, RtContour, RtContourKind, RtStructureSet};
use ocelli_seg::{
    ContourError, ContourGeometricType, LabelColourLut, LocalContour, Rgba8, cut_rt_contour,
    present_contour,
};

use super::{Budget, NativeSegError, plane::AcquiredContourPlane, surface::merge_stroke};

pub(super) fn outline(
    structure: &RtStructureSet,
    frame_of_reference: &str,
    geometry: FrameGeometry,
    space: &mut Budget,
) -> Result<Option<Vec<u8>>, NativeSegError> {
    let mut rois = structure
        .rois
        .iter()
        .filter(|roi| roi.frame_of_reference_uid == frame_of_reference && !roi.contours.is_empty())
        .peekable();
    if rois.peek().is_none() {
        return Ok(None);
    }
    let plane = AcquiredContourPlane::new(geometry);
    let [width, height] = plane.extent;
    let bytes = plane.rgba_bytes()?;
    let mut output = space.vec(bytes)?;
    let mut stroke = space.vec(bytes)?;
    output.resize(bytes, 0);
    stroke.resize(bytes, 0);
    // The standing contour raster keeps its own atomic pending buffer.
    space.take(bytes)?;
    for roi in rois {
        let mut roi_space = Budget(space.0);
        let [r, g, b] = roi.display_rgb.ok_or(NativeSegError::Colour)?;
        let mut colours = roi_space.vec(1)?;
        colours.push(Rgba8 { r, g, b, a: 255 });
        let lut = LabelColourLut::from_segment_one(colours);
        for path in &roi.contours {
            let Some(path) = cut(path, &plane, roi_space.0)? else {
                continue;
            };
            match present_contour(&path, &plane.frame, &lut, width, height, &mut stroke) {
                Ok(()) => merge_stroke(&mut output, &stroke)?,
                Err(ContourError::Empty) => {}
                Err(_) => return Err(NativeSegError::Contour),
            }
        }
    }
    Ok(Some(output).filter(|rgba| rgba.chunks_exact(4).any(|pixel| pixel.last() != Some(&0))))
}

fn cut(
    path: &RtContour,
    plane: &AcquiredContourPlane,
    available: usize,
) -> Result<Option<LocalContour>, NativeSegError> {
    if !path.is_planar() {
        return Err(NativeSegError::Contour);
    }
    let count = path.patient_points.len();
    let mut space = Budget(available);
    let kind = match path.kind {
        RtContourKind::Point => ContourGeometricType::Point,
        RtContourKind::OpenPlanar => ContourGeometricType::OpenPlanar,
        RtContourKind::ClosedPlanar => ContourGeometricType::ClosedPlanar,
    };
    let mut points = space.vec(count)?;
    for &[x, y, z] in &path.patient_points {
        points.push(plane.project(Pt::new(x, y, z)));
    }
    let local = LocalContour {
        segment: 1,
        kind,
        points,
    };
    cut_rt_contour(local, space.0).map_err(|error| match error {
        ContourError::Budget => NativeSegError::Budget,
        _ => NativeSegError::Contour,
    })
}
