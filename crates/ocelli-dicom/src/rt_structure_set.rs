//! RT Structure Set ROI and patient-coordinate evidence, PS3.3 C.8.8.5 and C.8.8.6.

mod orientation;
mod ring;

use std::cmp::Ordering;

use orientation::orientation;

use dicom_core::{DicomValue, PrimitiveValue, Tag, VR};
use dicom_object::InMemDicomObject;

use crate::parse::overlay;

use crate::{DispatchPath, ParsedDicom, is_valid_uid, parse_decimal_string, positions_coincide};

const RT_STRUCTURE_SET_STORAGE: &str = "1.2.840.10008.5.1.4.1.1.481.3";
const SOP_CLASS: Tag = Tag(0x0008, 0x0016);
const SOP_INSTANCE: Tag = Tag(0x0008, 0x0018);
const STRUCTURE_SET_ROI: Tag = Tag(0x3006, 0x0020);
const ROI_NUMBER: Tag = Tag(0x3006, 0x0022);
const ROI_FRAME_OF_REFERENCE: Tag = Tag(0x3006, 0x0024);
const ROI_DISPLAY_COLOUR: Tag = Tag(0x3006, 0x002a);
const ROI_CONTOUR: Tag = Tag(0x3006, 0x0039);
const CONTOUR_SEQUENCE: Tag = Tag(0x3006, 0x0040);
const GEOMETRIC_TYPE: Tag = Tag(0x3006, 0x0042);
const POINT_COUNT: Tag = Tag(0x3006, 0x0046);
const CONTOUR_DATA: Tag = Tag(0x3006, 0x0050);
const REFERENCED_ROI: Tag = Tag(0x3006, 0x0084);

/// RT contour types admitted for planar display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtContourKind {
    Point,
    OpenPlanar,
    ClosedPlanar,
}

/// One contour in the original patient coordinate system, in millimetres.
#[derive(Debug, PartialEq)]
pub struct RtContour {
    pub kind: RtContourKind,
    pub patient_points: Vec<[f64; 3]>,
}

impl RtContour {
    /// Check that the declared contour has a usable plane. A point needs
    /// no normal. An open planar polyline may be straight. This test does
    /// not determine whether a closed polygon is simple.
    #[must_use]
    pub fn is_planar(&self) -> bool {
        self.patient_plane().is_ok()
    }

    fn patient_plane(&self) -> Result<Option<[f64; 3]>, RtStructureSetError> {
        if self.kind == RtContourKind::Point {
            return Ok(None);
        }
        let [first, second, rest @ ..] = self.patient_points.as_slice() else {
            return Err(RtStructureSetError::ContourPlane);
        };
        let direction = difference(*second, *first);
        let direction_length = dot(direction, direction).sqrt();
        if !direction_length.is_finite() || positions_coincide(direction_length, 0.0) {
            return Err(RtStructureSetError::ContourPlane);
        }
        let axis = direction.map(|component| component / direction_length);
        let mut normal = [0.0; 3];
        let mut length = 0.0;
        for &point in rest {
            let candidate = cross(axis, difference(point, *first));
            let candidate_length = dot(candidate, candidate).sqrt();
            if !candidate_length.is_finite() {
                return Err(RtStructureSetError::ContourPlane);
            }
            if candidate_length > length {
                normal = candidate;
                length = candidate_length;
            }
        }
        if positions_coincide(length, 0.0) {
            return (self.kind == RtContourKind::OpenPlanar)
                .then_some(None)
                .ok_or(RtStructureSetError::ContourPlane);
        }
        let normal = normal.map(|component| component / length);
        rest.iter()
            .all(|&point| positions_coincide(dot(normal, difference(point, *first)), 0.0))
            .then_some(Some(normal))
            .ok_or(RtStructureSetError::ContourPlane)
    }
}

fn difference([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> [f64; 3] {
    [ax - bx, ay - by, az - bz]
}

fn cross([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> [f64; 3] {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

fn dot([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> f64 {
    ax * bx + ay * by + az * bz
}

/// A declared ROI and its separately retained contour paths.
#[derive(Debug, PartialEq)]
pub struct RtRoi {
    pub number: i32,
    pub frame_of_reference_uid: String,
    pub display_rgb: Option<[u8; 3]>,
    pub contours: Vec<RtContour>,
}

/// Admitted RT Structure Set evidence, with ROIs ordered by ROI number.
#[derive(Debug, PartialEq)]
pub struct RtStructureSet {
    pub sop_instance_uid: String,
    pub rois: Vec<RtRoi>,
    retained_bytes: usize,
}

impl RtStructureSet {
    /// Vector and string capacity charged by the reader. The source Part 10
    /// bytes and parsed DICOM object are owned and priced by the caller.
    #[must_use]
    pub const fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }
}

/// Named RT Structure Set refusals. Input values are kept out of errors.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RtStructureSetError {
    #[error("RT Structure Set SOP identity is missing or inconsistent")]
    Identity,
    #[error("the SOP class is not RT Structure Set Storage")]
    SopClass,
    #[error("the RT Structure Set transfer syntax is unavailable")]
    TransferSyntax,
    #[error("invalid RT Structure Set attribute {0}")]
    Attribute(Tag),
    #[error("invalid RT Structure Set sequence {0}")]
    Sequence(Tag),
    #[error("an RT contour has an undeclared or ambiguous ROI")]
    RoiReference,
    #[error("the RT contour geometry type is unavailable")]
    ContourType,
    #[error("the RT contour point count does not match its geometry and data")]
    PointCount,
    #[error("a closed RT contour repeats a patient vertex")]
    RepeatedVertex,
    #[error("adjacent closed RT contour edges retrace the same patient-space line")]
    AdjacentOverlap,
    #[error("a closed RT contour has a nonincident intersection or contact")]
    RingTopology,
    #[error("the RT contour does not lie on a usable patient plane")]
    ContourPlane,
    #[error("the RT Structure Set has no drawable contours")]
    Empty,
    #[error("the RT Structure Set exceeds the available overlay workspace")]
    Budget,
    #[error("could not reserve RT Structure Set workspace")]
    Allocation,
}

/// Whether this SOP class identifies RT Structure Set Storage.
#[must_use]
pub fn is_rt_structure_set_storage(uid: &str) -> bool {
    uid == RT_STRUCTURE_SET_STORAGE
}

/// Read a native Part 10 RT Structure Set after the common DICOM parser.
/// Check closed-ring topology in the original patient geometry before
/// storing a contour. Registration to the held image belongs to its
/// plane adapter.
///
/// # Errors
///
/// Returns a named identity, type, shape or workspace refusal.
pub fn read_rt_structure_set(
    parsed: &ParsedDicom,
    available: usize,
) -> Result<RtStructureSet, RtStructureSetError> {
    let object = parsed.object();
    collect(
        &**object,
        object.meta().media_storage_sop_class_uid(),
        object.meta().media_storage_sop_instance_uid(),
        parsed.transfer_syntax().dispatch_path(),
        available,
    )
}

pub(crate) fn read_rt_overlay(
    part10: &overlay::Part10<'_>,
    available: usize,
) -> Result<RtStructureSet, RtStructureSetError> {
    let envelope = part10.envelope();
    collect(
        part10.data_set(),
        envelope.sop_class_uid(),
        envelope.sop_instance_uid(),
        envelope.transfer_syntax().dispatch_path(),
        available,
    )
}

fn collect<'a>(
    object: impl ContourDataSet<'a>,
    file_class: &str,
    file_instance: &str,
    syntax: DispatchPath,
    available: usize,
) -> Result<RtStructureSet, RtStructureSetError> {
    let class = uid(object, SOP_CLASS).map_err(|_| RtStructureSetError::Identity)?;
    let instance = uid(object, SOP_INSTANCE).map_err(|_| RtStructureSetError::Identity)?;
    if class != file_class || instance != file_instance {
        return Err(RtStructureSetError::Identity);
    }
    if !is_rt_structure_set_storage(class) {
        return Err(RtStructureSetError::SopClass);
    }
    if !matches!(
        syntax,
        DispatchPath::ImplicitVrLittleEndian
            | DispatchPath::ExplicitVrLittleEndian
            | DispatchPath::ExplicitVrBigEndian
    ) {
        return Err(RtStructureSetError::TransferSyntax);
    }
    let definitions = sequence(object, STRUCTURE_SET_ROI)?;
    if !object.contains(ROI_CONTOUR) {
        return Err(RtStructureSetError::Empty);
    }
    let contours = sequence(object, ROI_CONTOUR)?;
    let mut space = Space(available);
    let sop_instance_uid = space.copy(instance)?;
    let mut rois = space.vec(definitions.len())?;
    for definition in definitions {
        rois.push(RtRoi {
            number: one_is(definition, ROI_NUMBER)?,
            frame_of_reference_uid: space.copy(uid(definition, ROI_FRAME_OF_REFERENCE)?)?,
            display_rgb: None,
            contours: Vec::new(),
        });
    }
    rois.sort_unstable_by_key(|roi| roi.number);
    for (a, b) in rois.iter().zip(rois.iter().skip(1)) {
        if a.number == b.number {
            return Err(RtStructureSetError::RoiReference);
        }
    }
    for item in contours {
        let number = one_is(item, REFERENCED_ROI)?;
        let index = rois
            .binary_search_by_key(&number, |roi| roi.number)
            .map_err(|_| RtStructureSetError::RoiReference)?;
        let roi = rois
            .get_mut(index)
            .ok_or(RtStructureSetError::RoiReference)?;
        if !roi.contours.is_empty() {
            return Err(RtStructureSetError::RoiReference);
        }
        roi.display_rgb = colour(item)?;
        let paths = sequence(item, CONTOUR_SEQUENCE)?;
        roi.contours = space.vec(paths.len())?;
        for path in paths {
            roi.contours.push(contour(path, &mut space)?);
        }
    }
    Ok(RtStructureSet {
        sop_instance_uid,
        rois,
        retained_bytes: available - space.0,
    })
}

// Both entry points use the same collector. Their text and item readers
// stay concrete, so a linked indexed caller needs no owning dispatch.
trait ContourDataSet<'a>: Copy {
    const ORIENTATION_WORKSPACE: usize;

    fn contains(self, tag: Tag) -> bool;
    fn items(self, tag: Tag) -> Option<impl ExactSizeIterator<Item = Self>>;
    fn text(
        self,
        tag: Tag,
        vr: VR,
        split_single: bool,
    ) -> Option<impl Iterator<Item = &'a str> + Clone>;
    fn contour_lanes(self) -> Option<impl Iterator<Item = &'a str> + Clone>;
}

impl<'a> ContourDataSet<'a> for &'a InMemDicomObject {
    const ORIENTATION_WORKSPACE: usize = 0;

    fn contains(self, tag: Tag) -> bool {
        self.get(tag).is_some()
    }

    fn items(self, tag: Tag) -> Option<impl ExactSizeIterator<Item = Self>> {
        let element = self.get(tag)?;
        match (element.vr(), element.value()) {
            (VR::SQ, DicomValue::Sequence(items)) => Some(items.items().iter()),
            _ => None,
        }
    }

    fn text(
        self,
        tag: Tag,
        vr: VR,
        split_single: bool,
    ) -> Option<impl Iterator<Item = &'a str> + Clone> {
        let element = self.get(tag).filter(|element| element.vr() == vr)?;
        match element.value() {
            DicomValue::Primitive(PrimitiveValue::Str(text)) if split_single => {
                Some(OwnedText::Split(text.split('\\')))
            }
            DicomValue::Primitive(PrimitiveValue::Str(text)) => {
                Some(OwnedText::One(Some(text.as_str())))
            }
            DicomValue::Primitive(PrimitiveValue::Strs(values)) => {
                Some(OwnedText::Parts(values.iter()))
            }
            _ => None,
        }
    }

    fn contour_lanes(self) -> Option<impl Iterator<Item = &'a str> + Clone> {
        let element = self.get(CONTOUR_DATA)?;
        match (element.vr(), element.value()) {
            (VR::UN, DicomValue::Primitive(PrimitiveValue::U8(bytes))) => {
                long_contour_lanes(bytes).map(OwnedText::Split)
            }
            (VR::DS, DicomValue::Primitive(PrimitiveValue::Str(text))) => {
                Some(OwnedText::Split(text.split('\\')))
            }
            (VR::DS, DicomValue::Primitive(PrimitiveValue::Strs(values))) => {
                Some(OwnedText::Parts(values.iter()))
            }
            _ => None,
        }
    }
}

impl<'a> ContourDataSet<'a> for overlay::DataSet<'a> {
    const ORIENTATION_WORKSPACE: usize = orientation::WORKSPACE_BYTES;

    fn contains(self, tag: Tag) -> bool {
        self.get(tag).is_some()
    }

    fn items(self, tag: Tag) -> Option<impl ExactSizeIterator<Item = Self>> {
        self.get(tag)?.items()
    }

    fn text(
        self,
        tag: Tag,
        vr: VR,
        _split_single: bool,
    ) -> Option<impl Iterator<Item = &'a str> + Clone> {
        let element = self.get(tag).filter(|element| element.vr() == vr)?;
        let bytes = element.value().filter(|bytes| !bytes.is_empty())?;
        std::str::from_utf8(bytes).ok().map(|text| text.split('\\'))
    }

    fn contour_lanes(self) -> Option<impl Iterator<Item = &'a str> + Clone> {
        let element = self.get(CONTOUR_DATA)?;
        let bytes = element.value()?;
        match element.vr() {
            VR::UN => long_contour_lanes(bytes),
            VR::DS if !bytes.is_empty() => {
                std::str::from_utf8(bytes).ok().map(|text| text.split('\\'))
            }
            _ => None,
        }
    }
}

fn long_contour_lanes(bytes: &[u8]) -> Option<std::str::Split<'_, char>> {
    // PS3.3 C.8.8.6 allows Explicit VR UN for Contour Data above the
    // 16-bit DS value length. The ordered DS lanes are unchanged.
    if bytes.len() <= 65_534 {
        return None;
    }
    std::str::from_utf8(bytes).ok().map(|text| text.split('\\'))
}

#[derive(Clone)]
enum OwnedText<'a> {
    One(Option<&'a str>),
    Parts(std::slice::Iter<'a, String>),
    Split(std::str::Split<'a, char>),
}

impl<'a> Iterator for OwnedText<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::One(text) => text.take(),
            Self::Parts(parts) => parts.next().map(String::as_str),
            Self::Split(parts) => parts.next(),
        }
    }
}

fn sequence<'a, T: ContourDataSet<'a>>(
    object: T,
    tag: Tag,
) -> Result<impl ExactSizeIterator<Item = T>, RtStructureSetError> {
    object
        .items(tag)
        .filter(|items| items.len() > 0)
        .ok_or(RtStructureSetError::Sequence(tag))
}

fn one_text<'a>(
    object: impl ContourDataSet<'a>,
    tag: Tag,
    vr: VR,
) -> Result<&'a str, RtStructureSetError> {
    let error = || RtStructureSetError::Attribute(tag);
    let mut values = object.text(tag, vr, false).ok_or_else(error)?;
    let first = values.next().ok_or_else(error)?;
    if values.next().is_some() {
        return Err(error());
    }
    Ok(first)
}

fn uid<'a>(object: impl ContourDataSet<'a>, tag: Tag) -> Result<&'a str, RtStructureSetError> {
    let raw = one_text(object, tag, VR::UI)?;
    let value = raw.strip_suffix('\0').unwrap_or(raw);
    is_valid_uid(value)
        .then_some(value)
        .ok_or(RtStructureSetError::Attribute(tag))
}

fn integer(value: &str, tag: Tag) -> Result<i32, RtStructureSetError> {
    if value.len() > 12 {
        return Err(RtStructureSetError::Attribute(tag));
    }
    value
        .trim_matches(' ')
        .parse()
        .map_err(|_| RtStructureSetError::Attribute(tag))
}

fn one_is<'a>(object: impl ContourDataSet<'a>, tag: Tag) -> Result<i32, RtStructureSetError> {
    integer(one_text(object, tag, VR::IS)?, tag)
}

fn colour<'a>(object: impl ContourDataSet<'a>) -> Result<Option<[u8; 3]>, RtStructureSetError> {
    let tag = ROI_DISPLAY_COLOUR;
    if !object.contains(tag) {
        return Ok(None);
    }
    let values = object
        .text(tag, VR::IS, true)
        .ok_or(RtStructureSetError::Attribute(tag))?;
    read_rgb(values).map(Some)
}

fn read_rgb<'a>(mut values: impl Iterator<Item = &'a str>) -> Result<[u8; 3], RtStructureSetError> {
    let tag = ROI_DISPLAY_COLOUR;
    let mut rgb = [0; 3];
    for lane in &mut rgb {
        let value = values.next().ok_or(RtStructureSetError::Attribute(tag))?;
        *lane =
            u8::try_from(integer(value, tag)?).map_err(|_| RtStructureSetError::Attribute(tag))?;
    }
    if values.next().is_some() {
        return Err(RtStructureSetError::Attribute(tag));
    }
    Ok(rgb)
}

fn contour<'a, T: ContourDataSet<'a>>(
    object: T,
    space: &mut Space,
) -> Result<RtContour, RtStructureSetError> {
    let count = usize::try_from(one_is(object, POINT_COUNT)?)
        .map_err(|_| RtStructureSetError::PointCount)?;
    let kind = match one_text(object, GEOMETRIC_TYPE, VR::CS)?.trim_matches(' ') {
        "POINT" if count == 1 => RtContourKind::Point,
        "OPEN_PLANAR" if count >= 2 => RtContourKind::OpenPlanar,
        "CLOSED_PLANAR" if count >= 3 => RtContourKind::ClosedPlanar,
        "POINT" | "OPEN_PLANAR" | "CLOSED_PLANAR" => return Err(RtStructureSetError::PointCount),
        _ => return Err(RtStructureSetError::ContourType),
    };
    let values = object
        .contour_lanes()
        .ok_or(RtStructureSetError::Attribute(CONTOUR_DATA))?;
    let patient_points = points(values, count, space)?;
    let contour = RtContour {
        kind,
        patient_points,
    };
    if kind == RtContourKind::ClosedPlanar {
        let normal = contour
            .patient_plane()
            .and_then(|normal| normal.ok_or(RtStructureSetError::ContourPlane));
        let scratch = space
            .0
            .checked_sub(T::ORIENTATION_WORKSPACE)
            .ok_or(RtStructureSetError::Budget)?;
        ring::check_ring(&contour.patient_points, normal, scratch)?;
    }
    Ok(contour)
}

fn check_adjacent_overlap(points: &[[f64; 3]]) -> Result<(), RtStructureSetError> {
    let ring = points.iter().cycle();
    for ((before, joint), after) in points.iter().zip(ring.clone().skip(1)).zip(ring.skip(2)) {
        if retraces_edge(*before, *joint, *after) {
            return Err(RtStructureSetError::AdjacentOverlap);
        }
    }
    Ok(())
}

fn retraces_edge(before: [f64; 3], joint: [f64; 3], after: [f64; 3]) -> bool {
    let same_side = before
        .iter()
        .zip(joint)
        .zip(after)
        .any(|((before, joint), after)| {
            matches!(
                (before.partial_cmp(&joint), after.partial_cmp(&joint)),
                (Some(Ordering::Less), Some(Ordering::Less))
                    | (Some(Ordering::Greater), Some(Ordering::Greater))
            )
        });
    if !same_side {
        return false;
    }
    let [ax, ay, az] = before;
    let [bx, by, bz] = joint;
    let [cx, cy, cz] = after;
    // Collinearity in all three coordinate projections is collinearity
    // in patient coordinates. One strict same-side axis proves overlap.
    orientation([ax, ay], [bx, by], [cx, cy]) == Ordering::Equal
        && orientation([ax, az], [bx, bz], [cx, cz]) == Ordering::Equal
        && orientation([ay, az], [by, bz], [cy, cz]) == Ordering::Equal
}

fn points<'a>(
    mut values: impl Iterator<Item = &'a str> + Clone,
    count: usize,
    space: &mut Space,
) -> Result<Vec<[f64; 3]>, RtStructureSetError> {
    if count.checked_mul(3) != Some(values.clone().count()) {
        return Err(RtStructureSetError::PointCount);
    }
    let mut out = space.vec(count)?;
    for _ in 0..count {
        let mut point = [0.0; 3];
        for lane in &mut point {
            *lane = values
                .next()
                .and_then(parse_decimal_string)
                .ok_or(RtStructureSetError::Attribute(CONTOUR_DATA))?;
        }
        out.push(point);
    }
    Ok(out)
}

struct Space(usize);

impl Space {
    fn items<T>(&mut self, count: usize) -> Result<(), RtStructureSetError> {
        let bytes = count
            .checked_mul(size_of::<T>())
            .ok_or(RtStructureSetError::Budget)?;
        self.0 = self
            .0
            .checked_sub(bytes)
            .ok_or(RtStructureSetError::Budget)?;
        Ok(())
    }

    fn vec<T>(&mut self, count: usize) -> Result<Vec<T>, RtStructureSetError> {
        self.items::<T>(count)?;
        let mut out = Vec::new();
        out.try_reserve_exact(count)
            .map_err(|_| RtStructureSetError::Allocation)?;
        self.items::<T>(out.capacity() - count)?;
        Ok(out)
    }

    fn copy(&mut self, text: &str) -> Result<String, RtStructureSetError> {
        self.items::<u8>(text.len())?;
        let mut out = String::new();
        out.try_reserve_exact(text.len())
            .map_err(|_| RtStructureSetError::Allocation)?;
        self.items::<u8>(out.capacity() - text.len())?;
        out.push_str(text);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use dicom_core::{DataElement, Length};
    use dicom_object::FileMetaTableBuilder;

    use super::*;
    use crate::{NormalizedOverlay, OverlayPart10, OverlayPart10Error, parse_part10};

    const INSTANCE: &str = "2.25.25130";
    const FIRST_FRAME: &str = "2.25.25131";
    const SECOND_FRAME: &str = "2.25.25132";
    const WORKSPACE: usize = 1_000_000;
    const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";

    fn put_text(object: &mut InMemDicomObject, tag: Tag, vr: VR, text: &str) {
        object.put(DataElement::new(tag, vr, PrimitiveValue::from(text)));
    }

    fn put_items(object: &mut InMemDicomObject, tag: Tag, items: Vec<InMemDicomObject>) {
        object.put(DataElement::new(
            tag,
            VR::SQ,
            DicomValue::new_sequence(items, Length::UNDEFINED),
        ));
    }

    fn definition(number: &str, frame: &str) -> InMemDicomObject {
        let mut item = InMemDicomObject::new_empty();
        put_text(&mut item, ROI_NUMBER, VR::IS, number);
        put_text(&mut item, ROI_FRAME_OF_REFERENCE, VR::UI, frame);
        put_text(&mut item, Tag(0x3006, 0x0026), VR::LO, "Synthetic ROI");
        item
    }

    fn path(kind: &str, count: &str, vr: VR, data: PrimitiveValue) -> InMemDicomObject {
        let mut path = InMemDicomObject::new_empty();
        put_text(&mut path, GEOMETRIC_TYPE, VR::CS, kind);
        put_text(&mut path, POINT_COUNT, VR::IS, count);
        path.put(DataElement::new(CONTOUR_DATA, vr, data));
        path
    }

    fn contour_item(number: &str, paths: Vec<InMemDicomObject>) -> InMemDicomObject {
        let mut item = InMemDicomObject::new_empty();
        put_text(&mut item, REFERENCED_ROI, VR::IS, number);
        put_text(&mut item, ROI_DISPLAY_COLOUR, VR::IS, "255\\0\\160");
        put_items(&mut item, CONTOUR_SEQUENCE, paths);
        item
    }

    fn fixture(
        syntax: &str,
        contours: Vec<InMemDicomObject>,
    ) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut object = InMemDicomObject::new_empty();
        put_text(&mut object, SOP_CLASS, VR::UI, RT_STRUCTURE_SET_STORAGE);
        put_text(&mut object, SOP_INSTANCE, VR::UI, INSTANCE);
        put_items(
            &mut object,
            STRUCTURE_SET_ROI,
            vec![definition("31", SECOND_FRAME), definition("7", FIRST_FRAME)],
        );
        put_items(&mut object, ROI_CONTOUR, contours);
        let file = object.with_meta(
            FileMetaTableBuilder::new()
                .transfer_syntax(syntax)
                .media_storage_sop_class_uid(RT_STRUCTURE_SET_STORAGE)
                .media_storage_sop_instance_uid(INSTANCE)
                .implementation_class_uid("2.25.251"),
        )?;
        let mut bytes = Vec::new();
        file.write_all(&mut bytes)?;
        Ok(bytes)
    }

    fn compare_readers(bytes: &[u8]) -> Result<RtStructureSet, Box<dyn std::error::Error>> {
        let parsed = parse_part10(bytes)?;
        let indexed = overlay::Envelope::read(bytes)?
            .index(WORKSPACE)
            .map_err(|error| format!("shared RT index: {error:?}"))?;
        let available = WORKSPACE - indexed.retained_bytes();
        let ordinary = read_rt_structure_set(&parsed, available)?;
        let shared = read_rt_overlay(&indexed, available)?;
        assert_eq!(shared, ordinary);
        Ok(shared)
    }

    #[test]
    fn indexed_native_contours_keep_roi_associations_and_patient_vertices()
    -> Result<(), Box<dyn std::error::Error>> {
        let rectangle = r"0\0\0\3.2\0\0\3.2\1.6\0\0\1.6\0";
        let point = r"1\2\-3";
        for syntax in ["1.2.840.10008.1.2", EXPLICIT_LE, "1.2.840.10008.1.2.2"] {
            let bytes = fixture(
                syntax,
                vec![
                    contour_item(
                        "7",
                        vec![path("CLOSED_PLANAR", "4", VR::DS, rectangle.into())],
                    ),
                    contour_item("31", vec![path("POINT", "1", VR::DS, point.into())]),
                ],
            )?;
            let model = compare_readers(&bytes)?;
            let [ring, point] = model.rois.as_slice() else {
                return Err("expected two synthetic ROIs".into());
            };
            assert_eq!(
                (ring.number, ring.frame_of_reference_uid.as_str()),
                (7, FIRST_FRAME)
            );
            assert_eq!(ring.display_rgb, Some([255, 0, 160]));
            let ring = ring.contours.first().ok_or("expected a ring contour")?;
            assert_eq!(ring.kind, RtContourKind::ClosedPlanar);
            assert_eq!(
                ring.patient_points
                    .get(2)
                    .map(|point| point.map(f64::to_bits)),
                Some([3.2_f64, 1.6, 0.0].map(f64::to_bits))
            );
            assert_eq!(
                (point.number, point.frame_of_reference_uid.as_str()),
                (31, SECOND_FRAME)
            );
            let point = point.contours.first().ok_or("expected a point contour")?;
            assert_eq!(point.kind, RtContourKind::Point);
            assert_eq!(
                point
                    .patient_points
                    .first()
                    .map(|point| point.map(f64::to_bits)),
                Some([1.0_f64, 2.0, -3.0].map(f64::to_bits))
            );
        }
        Ok(())
    }

    #[test]
    fn indexed_long_explicit_un_contour_keeps_ordered_decimal_lanes()
    -> Result<(), Box<dyn std::error::Error>> {
        let count = 1_900;
        let mut text = String::new();
        for index in 0..count {
            if index > 0 {
                text.push('\\');
            }
            write!(text, r"{index:05}.125\-20.000000\0.000000000000")?;
        }
        if !text.len().is_multiple_of(2) {
            text.push(' ');
        }
        assert!(text.len() > 65_534);
        let bytes = fixture(
            EXPLICIT_LE,
            vec![contour_item(
                "7",
                vec![path(
                    "OPEN_PLANAR",
                    &count.to_string(),
                    VR::UN,
                    PrimitiveValue::U8(text.into_bytes().into()),
                )],
            )],
        )?;
        let model = compare_readers(&bytes)?;
        // Four root entries, two four-entry definitions, and one
        // eight-entry contour item. The 1,900-point model dominates the
        // traversal-only phase. Each index entry occupies twenty bytes.
        let peak = model.retained_bytes() + 20 * 20;
        assert_eq!(
            OverlayPart10::new(&bytes)?.read_overlay(peak)?,
            NormalizedOverlay::RtStructureSet(read_rt_structure_set(
                &parse_part10(&bytes)?,
                WORKSPACE
            )?),
        );
        assert!(matches!(
            OverlayPart10::new(&bytes)?.read_overlay(peak - 1),
            Err(OverlayPart10Error::RtStructureSet(
                RtStructureSetError::Budget
            )),
        ));
        let contour = model
            .rois
            .first()
            .and_then(|roi| roi.contours.first())
            .ok_or("expected an open contour")?;
        assert_eq!(contour.kind, RtContourKind::OpenPlanar);
        assert_eq!(contour.patient_points.len(), count);
        assert_eq!(
            contour
                .patient_points
                .first()
                .copied()
                .map(|point| point.map(f64::to_bits)),
            Some([0.125_f64, -20.0, 0.0].map(f64::to_bits))
        );
        assert_eq!(
            contour
                .patient_points
                .last()
                .copied()
                .map(|point| point.map(f64::to_bits)),
            Some([1899.125_f64, -20.0, 0.0].map(f64::to_bits))
        );
        Ok(())
    }
}
