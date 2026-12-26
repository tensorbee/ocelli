//! Planar study results retrieved from configured supplementary archives.
use dicom_core::{PrimitiveValue, Tag, VR};
use dicom_object::InMemDicomObject;
use ocelli_dicom::{
    BinarySeg, DicomwebSource, ExpectedInstanceIdentity, NormalizedOverlay, OverlayPart10,
    ParseLimits, parse_part10_with_limits, read_tid1500_groups, requested_instance_identity,
};
use ocelli_pixel::ImagePlane;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const RESULT_LIMIT: usize = 8 * 1024 * 1024;
const IMAGE_LIMIT: usize = 32 * 1024 * 1024;
const WORKSPACE: usize = 32 * 1024 * 1024;
pub(crate) const BODY_LIMIT: usize = RESULT_LIMIT + IMAGE_LIMIT + 1024;
const ANN_CLASS: &str = "1.2.840.10008.5.1.4.1.1.91.1";
const SLIDE_CLASS: &str = "1.2.840.10008.5.1.4.1.1.77.1.6";
const SHAPE_LIMIT: usize = 16_384;
const EDGE_LIMIT: usize = 131_072;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Header {
    boundary: String,
    image: Option<ImageHeader>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ImageHeader {
    boundary: String,
    length: usize,
    series: String,
    instance: String,
}

#[derive(Serialize)]
pub(crate) struct Shape {
    kind: &'static str,
    points: Vec<[f64; 2]>,
}

pub(crate) fn result(
    body: &[u8],
    [study, series, instance]: [&str; 3],
    kind: &str,
    slide: Option<(&std::sync::Mutex<crate::slide::Sessions>, &str)>,
) -> Option<Value> {
    let line = body
        .get(..body.len().min(1024))?
        .iter()
        .position(|byte| *byte == b'\n')?;
    let header: Header = serde_json::from_slice(body.get(..line)?).ok()?;
    let payload = body.get(line + 1..)?;
    let image_length = header.image.as_ref().map_or(0, |image| image.length);
    let (image, object) = payload.split_at_checked(image_length)?;
    let object = DicomwebSource
        .overlay_part10(object, &header.boundary, RESULT_LIMIT, WORKSPACE)
        .ok()?;
    let expected = ExpectedInstanceIdentity::try_new(study, series, instance).ok()?;
    match (kind, slide, header.image) {
        ("ann", Some((slides, nonce)), None) => {
            let parsed = parse_part10_with_limits(
                object.encoded_bytes(),
                &ParseLimits {
                    decoded_dataset_max: RESULT_LIMIT,
                },
            )
            .ok()?;
            let object = parsed.object();
            requested_instance_identity(object, &expected).ok()?;
            if object.meta().media_storage_sop_class_uid() != ANN_CLASS
                || text(object, tag(0x0008, 0x0016))?.trim() != ANN_CLASS
            {
                return None;
            }
            let referenced = ann_reference(object)?;
            let matrix = slides
                .lock()
                .ok()?
                .get(nonce)
                .ok()?
                .annotation_matrix(study, &referenced)?;
            Some(json!({ "shapes": ann_shapes(object, matrix)? }))
        }
        ("sr" | "seg", None, Some(source)) => {
            let image = DicomwebSource
                .overlay_part10(image, &source.boundary, IMAGE_LIMIT, WORKSPACE)
                .ok()?;
            project_image(
                image,
                study,
                &source,
                |plane, class, sop, frame_of_reference| {
                    if kind == "sr" {
                        let bytes = object.encoded_bytes();
                        let parsed = parse_part10_with_limits(
                            bytes,
                            &ParseLimits {
                                decoded_dataset_max: RESULT_LIMIT,
                            },
                        )
                        .ok()?;
                        requested_instance_identity(parsed.object(), &expected).ok()?;
                        let mut report = read_tid1500_groups(bytes)?;
                        report
                            .groups
                            .retain(|group| sr_targets_image(group, class, sop));
                        (!report.groups.is_empty()).then(|| json!({ "report": report }))
                    } else {
                        let NormalizedOverlay::Binary(seg) =
                            object.read_overlay_for_request(WORKSPACE, &expected).ok()?
                        else {
                            return None;
                        };
                        if seg.frame_of_reference_uid != frame_of_reference {
                            return None;
                        }
                        Some(json!({ "edges": seg_edges(&seg, plane, class, sop)? }))
                    }
                },
            )
        }
        _ => None,
    }
}

fn sr_targets_image(group: &ocelli_dicom::ContentItem, class: &str, sop: &str) -> bool {
    fn visit(item: &ocelli_dicom::ContentItem, class: &str, sop: &str, found: &mut bool) -> bool {
        if item.value_type == "IMAGE" {
            if item.sop_class.as_deref() != Some(class)
                || item.sop_instance.as_deref() != Some(sop)
                || !matches!(item.frame, None | Some(1))
            {
                return false;
            }
            *found = true;
        }
        item.children
            .iter()
            .all(|child| visit(child, class, sop, found))
    }
    let mut found = false;
    visit(group, class, sop, &mut found) && found
}

fn project_image<T>(
    object: OverlayPart10<'_>,
    study: &str,
    request: &ImageHeader,
    project: impl FnOnce(ImagePlane, &str, &str, &str) -> Option<T>,
) -> Option<T> {
    object
        .with_source(WORKSPACE, |mut source, _| {
            let [class, sop, frame_of_reference] = source.identity();
            let metadata = source.export_metadata()?;
            if metadata.frames != 1
                || metadata.study != study
                || metadata.series != request.series
                || sop != request.instance
            {
                return None;
            }
            let geometry = source.geometry(0)?;
            project(geometry.plane(), class, sop, frame_of_reference)
        })
        .ok()?
}

fn seg_edges(seg: &BinarySeg, plane: ImagePlane, class: &str, sop: &str) -> Option<Vec<[u16; 4]>> {
    let dims = plane.dimensions();
    if u32::from(seg.rows) != dims.rows() || u32::from(seg.columns) != dims.columns() {
        return None;
    }
    let mut edges = Vec::new();
    let mut matched = false;
    for frame in &seg.frames {
        let Some(derivation) = &frame.derivation else {
            continue;
        };
        let [reference] = derivation.references.as_slice() else {
            continue;
        };
        if reference.sop_instance_uid != sop
            || reference.sop_class_uid != class
            || !reference
                .frame_numbers
                .as_ref()
                .is_none_or(|frames| matches!(frames.as_slice(), [frame] if frame.get() == 1))
        {
            continue;
        }
        // An equal reference isn't permission to overlay a differently sampled mask.
        // Require the same grid and use the standing DICOM position tolerance.
        let other = frame.geometry.plane();
        if plane.orientation() != other.orientation()
            || plane.spacing() != other.spacing()
            || !plane
                .position_vector()
                .to_array()
                .into_iter()
                .zip(other.position_vector().to_array())
                .all(|(a, b)| ocelli_dicom::positions_coincide(a, b))
        {
            return None;
        }
        matched = true;
        let width = usize::from(seg.columns);
        let active = |x: u16, y: u16| {
            frame
                .labels
                .get(usize::from(y) * width + usize::from(x))
                .is_some_and(|sample| *sample != 0)
        };
        for y in 0..seg.rows {
            for x in 0..seg.columns {
                if !active(x, y) {
                    continue;
                }
                for (boundary, edge) in [
                    (y == 0 || !active(x, y.saturating_sub(1)), [x, y, x + 1, y]),
                    (
                        x + 1 == seg.columns || !active(x + 1, y),
                        [x + 1, y, x + 1, y + 1],
                    ),
                    (
                        y + 1 == seg.rows || !active(x, y + 1),
                        [x, y + 1, x + 1, y + 1],
                    ),
                    (x == 0 || !active(x.saturating_sub(1), y), [x, y, x, y + 1]),
                ] {
                    if boundary {
                        if edges.len() == EDGE_LIMIT {
                            return None;
                        }
                        edges.push(edge);
                    }
                }
            }
        }
    }
    matched.then_some(edges)
}

fn tag(group: u16, element: u16) -> Tag {
    Tag(group, element)
}

fn text(item: &InMemDicomObject, tag: Tag) -> Option<std::borrow::Cow<'_, str>> {
    item.element(tag).ok()?.to_str().ok()
}

fn ann_reference(object: &InMemDicomObject) -> Option<String> {
    if text(object, tag(0x006a, 0x0001))?.trim() != "2D"
        || text(object, tag(0x0048, 0x0301))?.trim() != "VOLUME"
    {
        return None;
    }
    let [image] = object.element(tag(0x0008, 0x1140)).ok()?.items()? else {
        return None;
    };
    if image.get(tag(0x0008, 0x1160)).is_some()
        || text(image, tag(0x0008, 0x1150))?.trim() != SLIDE_CLASS
    {
        return None;
    }
    Some(text(image, tag(0x0008, 0x1155))?.trim().to_owned())
}

fn ann_shapes(object: &InMemDicomObject, matrix: [u32; 2]) -> Option<Vec<Shape>> {
    let mut shapes = Vec::new();
    let mut total_points: usize = 0;
    for group in object.element(tag(0x006a, 0x0002)).ok()?.items()? {
        if text(group, tag(0x006a, 0x000d))?.trim() != "YES"
            || text(group, tag(0x006a, 0x000f)).is_some_and(|value| value.trim() != "YES")
        {
            return None;
        }
        let count = group
            .element(tag(0x006a, 0x000c))
            .ok()?
            .to_int::<usize>()
            .ok()?;
        if count == 0 || count > SHAPE_LIMIT.saturating_sub(shapes.len()) {
            return None;
        }
        let float = group.get(tag(0x0066, 0x0016));
        let double = group.get(tag(0x0066, 0x0022));
        let values: Vec<f64> = match (float, double) {
            (Some(value), None) if value.vr() == VR::OF => match value.value().primitive()? {
                PrimitiveValue::F32(values) if values.len() <= SHAPE_LIMIT * 2 => {
                    values.iter().copied().map(f64::from).collect()
                }
                _ => return None,
            },
            (None, Some(value)) if value.vr() == VR::OD => match value.value().primitive()? {
                PrimitiveValue::F64(values) if values.len() <= SHAPE_LIMIT * 2 => values.to_vec(),
                _ => return None,
            },
            _ => return None,
        };
        if !values.len().is_multiple_of(2) {
            return None;
        }
        let points = values
            .chunks_exact(2)
            .map(|tuple| {
                let &[x, y] = tuple else { return None };
                let p = [x, y];
                p.into_iter()
                    .zip(matrix)
                    .all(|(axis, limit)| (0.0..=f64::from(limit)).contains(&axis))
                    .then_some(p)
            })
            .collect::<Option<Vec<_>>>()?;
        total_points = total_points.checked_add(points.len())?;
        if total_points > SHAPE_LIMIT {
            return None;
        }
        let primitive = text(group, tag(0x0070, 0x0023))?;
        let indices = group.get(tag(0x0066, 0x0040));
        let (kind, offsets, minimum) = match primitive.trim() {
            "POINT" if indices.is_none() && points.len() == count => {
                ("point", (0..count).collect::<Vec<_>>(), 1)
            }
            "RECTANGLE" if indices.is_none() && points.len() == count * 4 => {
                ("polygon", (0..count).map(|n| n * 4).collect(), 4)
            }
            "POLYLINE" | "POLYGON" => {
                let indices = indices?;
                if indices.vr() != VR::OL {
                    return None;
                }
                let PrimitiveValue::U32(indices) = indices.value().primitive()? else {
                    return None;
                };
                if indices.len() != count || indices.first() != Some(&1) {
                    return None;
                }
                // PS3.3 C.37.1.2.1.1 indices are one-based scalar offsets.
                let offsets = indices
                    .iter()
                    .map(|n| {
                        let offset = usize::try_from(n.checked_sub(1)?).ok()?;
                        (offset % 2 == 0).then_some(offset / 2)
                    })
                    .collect::<Option<Vec<_>>>()?;
                if primitive.trim() == "POLYLINE" {
                    ("polyline", offsets, 2)
                } else {
                    ("polygon", offsets, 3)
                }
            }
            _ => return None,
        };
        for (index, start) in offsets.iter().copied().enumerate() {
            let end = offsets.get(index + 1).copied().unwrap_or(points.len());
            let vertices = points.get(start..end)?;
            if vertices.len() < minimum {
                return None;
            }
            shapes.push(Shape {
                kind,
                points: vertices.to_vec(),
            });
        }
    }
    (!shapes.is_empty()).then_some(shapes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dicom_core::DataElement;

    fn polygon(indices: &[u32]) -> InMemDicomObject {
        let group = InMemDicomObject::from_element_iter([
            DataElement::new(tag(0x006a, 0x000c), VR::UL, PrimitiveValue::from(2_u32)),
            DataElement::new(tag(0x006a, 0x000d), VR::CS, PrimitiveValue::from("YES")),
            DataElement::new(tag(0x0070, 0x0023), VR::CS, PrimitiveValue::from("POLYGON")),
            DataElement::new(
                tag(0x0066, 0x0040),
                VR::OL,
                PrimitiveValue::U32(indices.iter().copied().collect()),
            ),
            DataElement::new(
                tag(0x0066, 0x0016),
                VR::OF,
                PrimitiveValue::F32(
                    [1., 2., 3., 2., 3., 4., 7., 8., 9., 8., 9., 10.]
                        .into_iter()
                        .collect(),
                ),
            ),
        ]);
        InMemDicomObject::from_element_iter([DataElement::new(
            tag(0x006a, 0x0002),
            VR::SQ,
            dicom_core::value::DataSetSequence::from(vec![group]),
        )])
    }

    #[test]
    fn ann_polygon_indices_are_one_based_scalar_offsets() -> Result<(), &'static str> {
        // PS3.3 C.37.1.2.1.1. Three x,y pairs occupy six scalar values.
        // The second polygon begins at scalar seven, not at point seven.
        let shapes = ann_shapes(&polygon(&[1, 7]), [10, 12]).ok_or("valid polygons")?;
        let [first, second] = shapes.as_slice() else {
            return Err("two polygons required");
        };
        assert_eq!(first.kind, "polygon");
        assert_eq!(first.points, [[1., 2.], [3., 2.], [3., 4.]]);
        assert_eq!(second.points, [[7., 8.], [9., 8.], [9., 10.]]);
        assert!(ann_shapes(&polygon(&[1, 6]), [10, 12]).is_none());
        assert!(ann_shapes(&polygon(&[1, 7]), [8, 12]).is_none());
        Ok(())
    }
}
