//! Patient-space Surface Segmentation evidence from PS3.3 C.8.23 and C.27.

use dicom_core::header::HasLength;

use dicom_core::{DicomValue, PrimitiveValue, Tag, VR};
use dicom_object::InMemDicomObject;
use ocelli_core::{Pt, World};

use crate::parse::overlay;
use crate::{DispatchPath, ParsedDicom, is_valid_uid};

const SEGMENT_BITMAP_WORDS: usize = 1024;
const STORAGE: &str = "1.2.840.10008.5.1.4.1.1.66.5";
const SOP_CLASS: Tag = Tag(0x0008, 0x0016);
const SOP_INSTANCE: Tag = Tag(0x0008, 0x0018);
const FRAME_OF_REFERENCE: Tag = Tag(0x0020, 0x0052);
const SEGMENT_SEQUENCE: Tag = Tag(0x0062, 0x0002);
const SEGMENT_NUMBER: Tag = Tag(0x0062, 0x0004);
const GRAYSCALE: Tag = Tag(0x0062, 0x000c);
const CIELAB: Tag = Tag(0x0062, 0x000d);
const NUMBER_OF_SURFACES: Tag = Tag(0x0066, 0x0001);
const SURFACE_SEQUENCE: Tag = Tag(0x0066, 0x0002);
const SURFACE_NUMBER: Tag = Tag(0x0066, 0x0003);
const OPACITY: Tag = Tag(0x0066, 0x000c);
const PRESENTATION_TYPE: Tag = Tag(0x0066, 0x000d);
const POINTS_SEQUENCE: Tag = Tag(0x0066, 0x0011);
const PRIMITIVES_SEQUENCE: Tag = Tag(0x0066, 0x0013);
const POINT_COUNT: Tag = Tag(0x0066, 0x0015);
const POINT_COORDINATES: Tag = Tag(0x0066, 0x0016);
const STRIP_SEQUENCE: Tag = Tag(0x0066, 0x0026);
const FAN_SEQUENCE: Tag = Tag(0x0066, 0x0027);
const SURFACE_COUNT: Tag = Tag(0x0066, 0x002a);
const SURFACE_REFERENCES: Tag = Tag(0x0066, 0x002b);
const REFERENCED_SURFACE: Tag = Tag(0x0066, 0x002c);
const LONG_PRIMITIVE: Tag = Tag(0x0066, 0x0040);
const LONG_TRIANGLES: Tag = Tag(0x0066, 0x0041);

/// DICOM's presentation recommendation for a surface.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SurfacePresentation {
    Solid,
    Wireframe,
    Points,
}

/// Patient-space bounds of points used by drawable triangles.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SurfacePatientBounds {
    pub min: Pt<World>,
    pub max: Pt<World>,
}

/// One surface and its unique segment, in the instance's coordinate system.
/// Triangle indices are zero-based and stay local to this vertex vector.
#[derive(Debug, PartialEq)]
pub struct SurfaceSegMesh {
    pub number: u32,
    pub segment_number: u16,
    pub recommended_grayscale: u16,
    pub recommended_cielab: [u16; 3],
    pub opacity: f32,
    pub presentation: SurfacePresentation,
    pub vertices: Vec<Pt<World>>,
    pub triangles: Vec<[u32; 3]>,
    pub drawable_bounds: SurfacePatientBounds,
}

/// A Surface Segmentation's typed geometry and presentation evidence.
/// A standalone coordinate system has no external Frame of Reference UID.
#[derive(Debug, PartialEq)]
pub struct SurfaceSegmentation {
    pub sop_instance_uid: String,
    pub frame_of_reference_uid: Option<String>,
    pub surfaces: Vec<SurfaceSegMesh>,
    retained_bytes: usize,
}

impl SurfaceSegmentation {
    /// The retained model's charged capacities. The caller owns and prices
    /// the encoded file and the parsed object.
    #[must_use]
    pub const fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }
}

/// Admission refusals for the supported mesh representation.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SurfaceSegError {
    #[error("Surface Segmentation SOP identity is absent or inconsistent")]
    Identity,
    #[error("the SOP class is not Surface Segmentation Storage")]
    SopClass,
    #[error("the Surface Segmentation transfer syntax is unavailable")]
    TransferSyntax,
    #[error("invalid Surface Segmentation attribute {0}")]
    Attribute(Tag),
    #[error("invalid Surface Segmentation sequence {0}")]
    Sequence(Tag),
    #[error("the Surface Sequence does not match its declared count and numbering")]
    SurfaceNumbers,
    #[error("a surface has an absent or ambiguous segment reference")]
    SegmentReference,
    #[error("surface point coordinates do not match the declared finite OF triplets")]
    PointCoordinates,
    #[error("the surface primitive is unavailable or has an invalid index list")]
    Primitive,
    #[error("a one-based point index is outside the surface")]
    PointIndex,
    #[error("the surface has no drawable triangles")]
    EmptyGeometry,
    #[error("surface presentation is not a declared supported recommendation")]
    Presentation,
    #[error("the Surface Segmentation exceeds the available overlay workspace")]
    Budget,
    #[error("could not reserve Surface Segmentation workspace")]
    Allocation,
}

/// Whether this SOP Class UID identifies Surface Segmentation Storage.
#[must_use]
pub fn is_surface_segmentation_storage(uid: &str) -> bool {
    uid == STORAGE
}

/// Read native Surface Segmentation evidence after the common Part 10 parser.
///
/// # Errors
///
/// Refuses an inconsistent identity, shape, reference, geometry or budget.
pub fn read_surface_segmentation(
    parsed: &ParsedDicom,
    available: usize,
) -> Result<SurfaceSegmentation, SurfaceSegError> {
    let object = parsed.object();
    normalize_surface(
        &**object,
        object.meta().media_storage_sop_class_uid(),
        object.meta().media_storage_sop_instance_uid(),
        parsed.transfer_syntax().dispatch_path(),
        available,
    )
}

pub(crate) fn read_surface_overlay(
    part10: &overlay::Part10<'_>,
    available: usize,
) -> Result<SurfaceSegmentation, SurfaceSegError> {
    let envelope = part10.envelope();
    let space = available
        .checked_sub(size_of::<[u64; SEGMENT_BITMAP_WORDS]>())
        .ok_or(SurfaceSegError::Budget)?;
    normalize_surface(
        IndexedSurface {
            data: part10.data_set(),
            order: part10.byte_order(),
        },
        envelope.sop_class_uid(),
        envelope.sop_instance_uid(),
        envelope.transfer_syntax().dispatch_path(),
        space,
    )
}

fn require_native(syntax: DispatchPath) -> Result<(), SurfaceSegError> {
    match syntax {
        DispatchPath::ImplicitVrLittleEndian
        | DispatchPath::ExplicitVrLittleEndian
        | DispatchPath::ExplicitVrBigEndian => Ok(()),
        _ => Err(SurfaceSegError::TransferSyntax),
    }
}

fn normalize_surface<'a>(
    item: impl SurfaceItem<'a>,
    media_class: &str,
    media_instance: &str,
    syntax: DispatchPath,
    available: usize,
) -> Result<SurfaceSegmentation, SurfaceSegError> {
    let class = uid(item, SOP_CLASS).map_err(|_| SurfaceSegError::Identity)?;
    let instance = uid(item, SOP_INSTANCE).map_err(|_| SurfaceSegError::Identity)?;
    if class != media_class || instance != media_instance {
        return Err(SurfaceSegError::Identity);
    }
    if !is_surface_segmentation_storage(class) {
        return Err(SurfaceSegError::SopClass);
    }
    require_native(syntax)?;
    let mut space = Space(available);
    let sop_instance_uid = space.copy(instance)?;
    let frame_of_reference_uid = if item.contains(FRAME_OF_REFERENCE) {
        Some(space.copy(uid(item, FRAME_OF_REFERENCE)?)?)
    } else {
        None
    };
    let items = item.sequence(SURFACE_SEQUENCE)?;
    let count = item.one_ul(NUMBER_OF_SURFACES)?;
    if count == 0 || usize::try_from(count).ok() != Some(items.len()) {
        return Err(SurfaceSegError::SurfaceNumbers);
    }
    let mut surfaces = space.vec(items.len())?;
    for (index, item) in items.enumerate() {
        let number = item.one_ul(SURFACE_NUMBER)?;
        if usize::try_from(number).ok() != index.checked_add(1) {
            return Err(SurfaceSegError::SurfaceNumbers);
        }
        surfaces.push(read_mesh(item, number, &mut space)?);
    }
    bind_segments(item.sequence(SEGMENT_SEQUENCE)?, &mut surfaces)?;
    Ok(SurfaceSegmentation {
        sop_instance_uid,
        frame_of_reference_uid,
        surfaces,
        retained_bytes: available - space.0,
    })
}

fn bind_segments<'a, T: SurfaceItem<'a>>(
    items: impl Iterator<Item = T>,
    surfaces: &mut [SurfaceSegMesh],
) -> Result<(), SurfaceSegError> {
    // Segment Number is a nonzero US. Use a fixed membership bitmap
    // rather than allocating one heap record for each used number.
    let mut seen = [0_u64; SEGMENT_BITMAP_WORDS];
    for item in items {
        let [number] = item.us(SEGMENT_NUMBER, SurfaceSegError::SegmentReference)?;
        if number == 0 {
            return Err(SurfaceSegError::SegmentReference);
        }
        let number_us = usize::from(number);
        let word = seen
            .get_mut(number_us / 64)
            .ok_or(SurfaceSegError::SegmentReference)?;
        let bit = 1_u64 << (number_us % 64);
        if *word & bit != 0 {
            return Err(SurfaceSegError::SegmentReference);
        }
        *word |= bit;
        let refs = item.sequence(SURFACE_REFERENCES)?;
        let count = item.one_ul(SURFACE_COUNT)?;
        if count == 0 || usize::try_from(count).ok() != Some(refs.len()) {
            return Err(SurfaceSegError::SegmentReference);
        }
        for reference in refs {
            let index = reference
                .one_ul(REFERENCED_SURFACE)?
                .checked_sub(1)
                .and_then(|index| usize::try_from(index).ok())
                .ok_or(SurfaceSegError::SegmentReference)?;
            let surface = surfaces
                .get_mut(index)
                .ok_or(SurfaceSegError::SegmentReference)?;
            if surface.segment_number != 0 {
                return Err(SurfaceSegError::SegmentReference);
            }
            surface.segment_number = number;
        }
    }
    if surfaces.iter().any(|surface| surface.segment_number == 0) {
        return Err(SurfaceSegError::SegmentReference);
    }
    Ok(())
}

fn read_mesh<'a>(
    item: impl SurfaceItem<'a>,
    number: u32,
    space: &mut Space,
) -> Result<SurfaceSegMesh, SurfaceSegError> {
    let [recommended_grayscale] = item.us(GRAYSCALE, SurfaceSegError::Attribute(GRAYSCALE))?;
    let recommended_cielab = item.us(CIELAB, SurfaceSegError::Attribute(CIELAB))?;
    let values = item.float_words(OPACITY, VR::FL)?;
    let opacity = values
        .get(0)
        .filter(|_| values.len() == 1)
        .ok_or(SurfaceSegError::Presentation)?;
    if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
        return Err(SurfaceSegError::Presentation);
    }
    let presentation = match item.one_text(PRESENTATION_TYPE, VR::CS)?.trim_matches(' ') {
        "SURFACE" => SurfacePresentation::Solid,
        "WIREFRAME" => SurfacePresentation::Wireframe,
        "POINTS" => SurfacePresentation::Points,
        _ => return Err(SurfaceSegError::Presentation),
    };
    let points = one_item(item, POINTS_SEQUENCE)?;
    let count = usize::try_from(points.one_ul(POINT_COUNT)?)
        .map_err(|_| SurfaceSegError::PointCoordinates)?;
    if points.contains(Tag(0x0066, 0x0022)) {
        return Err(SurfaceSegError::PointCoordinates);
    }
    let coordinates = points.float_words(POINT_COORDINATES, VR::OF)?;
    if count == 0 || count.checked_mul(3) != Some(coordinates.len()) {
        return Err(SurfaceSegError::PointCoordinates);
    }
    if (0..coordinates.len()).any(|index| !coordinates.get(index).is_some_and(f32::is_finite)) {
        return Err(SurfaceSegError::PointCoordinates);
    }
    let mut vertices = space.vec(count)?;
    for at in (0..coordinates.len()).step_by(3) {
        let point = |index| {
            coordinates
                .get(index)
                .map(f64::from)
                .ok_or(SurfaceSegError::PointCoordinates)
        };
        vertices.push(Pt::new(point(at)?, point(at + 1)?, point(at + 2)?));
    }
    let triangles = read_triangles(one_item(item, PRIMITIVES_SEQUENCE)?, &vertices, space)?;
    let drawable_bounds = bounds(&triangles, &vertices)?;
    Ok(SurfaceSegMesh {
        number,
        segment_number: 0,
        recommended_grayscale,
        recommended_cielab,
        opacity,
        presentation,
        vertices,
        triangles,
        drawable_bounds,
    })
}

fn read_triangles<'a>(
    item: impl SurfaceItem<'a>,
    vertices: &[Pt<World>],
    space: &mut Space,
) -> Result<Vec<[u32; 3]>, SurfaceSegError> {
    for suffix in [0x0023, 0x0024, 0x0025, 0x0029, 0x0042, 0x0043] {
        let tag = Tag(0x0066, suffix);
        if item.has_nonempty_value(tag) {
            return Err(SurfaceSegError::Primitive);
        }
    }
    for suffix in [0x0028, 0x0034] {
        let tag = Tag(0x0066, suffix);
        if item.contains(tag) && item.sequence(tag)?.len() != 0 {
            return Err(SurfaceSegError::Primitive);
        }
    }
    let list = item.index_list(LONG_TRIANGLES)?;
    let lanes = list.map_or(0, Words::len);
    if !lanes.is_multiple_of(3) {
        return Err(SurfaceSegError::Primitive);
    }
    let mut count = lanes / 3;
    for part in
        optional_sequence(item, STRIP_SEQUENCE)?.chain(optional_sequence(item, FAN_SEQUENCE)?)
    {
        let lanes = primitive_indices(part)?;
        count = count
            .checked_add(lanes.len() - 2)
            .ok_or(SurfaceSegError::Budget)?;
    }
    let mut triangles = space.vec(count)?;
    if let Some(list) = list {
        for at in (0..lanes).step_by(3) {
            push_triangle(triangle(list, at)?, vertices, &mut triangles)?;
        }
    }
    for part in optional_sequence(item, STRIP_SEQUENCE)? {
        let indices = primitive_indices(part)?;
        for at in 0..indices.len() - 2 {
            let [a, b, c] = triangle(indices, at)?;
            let lanes = if at % 2 == 0 { [a, b, c] } else { [b, a, c] };
            push_triangle(lanes, vertices, &mut triangles)?;
        }
    }
    for part in optional_sequence(item, FAN_SEQUENCE)? {
        let indices = primitive_indices(part)?;
        let centre = indices.get(0).ok_or(SurfaceSegError::Primitive)?;
        for at in 1..indices.len() - 1 {
            let a = indices.get(at).ok_or(SurfaceSegError::Primitive)?;
            let b = indices.get(at + 1).ok_or(SurfaceSegError::Primitive)?;
            push_triangle([centre, a, b], vertices, &mut triangles)?;
        }
    }
    if triangles.is_empty() {
        return Err(SurfaceSegError::EmptyGeometry);
    }
    Ok(triangles)
}

fn primitive_indices<'a, T: SurfaceItem<'a>>(item: T) -> Result<T::LongWords, SurfaceSegError> {
    if item.contains(Tag(0x0066, 0x0029)) {
        return Err(SurfaceSegError::Primitive);
    }
    item.index_list(LONG_PRIMITIVE)?
        .filter(|indices| indices.len() >= 3)
        .ok_or(SurfaceSegError::Primitive)
}

fn triangle(values: impl Words<u32>, at: usize) -> Result<[u32; 3], SurfaceSegError> {
    let index = |at| values.get(at).ok_or(SurfaceSegError::Primitive);
    Ok([index(at)?, index(at + 1)?, index(at + 2)?])
}

fn push_triangle(
    lanes: [u32; 3],
    vertices: &[Pt<World>],
    triangles: &mut Vec<[u32; 3]>,
) -> Result<(), SurfaceSegError> {
    let [a, b, c] = lanes.map(|index| index.checked_sub(1).ok_or(SurfaceSegError::PointIndex));
    let indices = [a?, b?, c?];
    let [p, q, r] = indices.map(|index| vertex(vertices, index));
    let (p, q, r) = (p?, q?, r?);
    let [ux, uy, uz] = [q.x - p.x, q.y - p.y, q.z - p.z];
    let [vx, vy, vz] = [r.x - p.x, r.y - p.y, r.z - p.z];
    // OF points are finite f32 promoted before subtracting or multiplying.
    // Exact zero area includes the degenerate joins used in a strip.
    let cross = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    if cross
        .iter()
        .any(|value| value.abs().to_bits() != 0.0_f64.to_bits())
    {
        triangles.push(indices);
    }
    Ok(())
}

fn bounds(
    triangles: &[[u32; 3]],
    vertices: &[Pt<World>],
) -> Result<SurfacePatientBounds, SurfaceSegError> {
    let first = triangles
        .first()
        .and_then(|triangle| triangle.first())
        .copied()
        .ok_or(SurfaceSegError::EmptyGeometry)?;
    let first = vertex(vertices, first)?;
    let mut min = first;
    let mut max = first;
    for &index in triangles.iter().flatten() {
        let point = vertex(vertices, index)?;
        min = Pt::new(min.x.min(point.x), min.y.min(point.y), min.z.min(point.z));
        max = Pt::new(max.x.max(point.x), max.y.max(point.y), max.z.max(point.z));
    }
    Ok(SurfacePatientBounds { min, max })
}

fn vertex(vertices: &[Pt<World>], index: u32) -> Result<Pt<World>, SurfaceSegError> {
    usize::try_from(index)
        .ok()
        .and_then(|index| vertices.get(index))
        .copied()
        .ok_or(SurfaceSegError::PointIndex)
}

// The same geometry collector accepts either concrete carrier. Exact
// numeric reads and sequence iterators remain specific to that carrier.
trait SurfaceItem<'a>: Copy {
    type LongWords: Words<u32>;
    type FloatWords: Words<f32>;

    fn contains(self, tag: Tag) -> bool;
    fn has_nonempty_value(self, tag: Tag) -> bool;
    fn sequence(self, tag: Tag) -> Result<impl ExactSizeIterator<Item = Self>, SurfaceSegError>;
    fn index_list(self, tag: Tag) -> Result<Option<Self::LongWords>, SurfaceSegError>;
    fn us<const N: usize>(
        self,
        tag: Tag,
        wrong_count: SurfaceSegError,
    ) -> Result<[u16; N], SurfaceSegError>;
    fn one_ul(self, tag: Tag) -> Result<u32, SurfaceSegError>;
    fn float_words(self, tag: Tag, vr: VR) -> Result<Self::FloatWords, SurfaceSegError>;
    fn one_text(self, tag: Tag, vr: VR) -> Result<&'a str, SurfaceSegError>;
}

impl<'a> SurfaceItem<'a> for &'a InMemDicomObject {
    type LongWords = &'a [u32];
    type FloatWords = &'a [f32];

    fn contains(self, tag: Tag) -> bool {
        self.get(tag).is_some()
    }

    fn has_nonempty_value(self, tag: Tag) -> bool {
        self.get(tag)
            .is_some_and(|element| element.length().get().unwrap_or(1) != 0)
    }

    fn sequence(self, tag: Tag) -> Result<impl ExactSizeIterator<Item = Self>, SurfaceSegError> {
        let missing = || SurfaceSegError::Sequence(tag);
        let element = self.get(tag).ok_or_else(missing)?;
        match (element.vr(), element.value()) {
            (VR::SQ, DicomValue::Sequence(items)) => Ok(items.items().iter()),
            _ => Err(missing()),
        }
    }

    fn index_list(self, tag: Tag) -> Result<Option<Self::LongWords>, SurfaceSegError> {
        if !self.contains(tag) {
            return Ok(None);
        }
        match owned_value(self, tag, VR::OL).map_err(|_| SurfaceSegError::Primitive)? {
            PrimitiveValue::U32(values) => Ok(Some(values.as_slice())),
            PrimitiveValue::Empty => Ok(None),
            _ => Err(SurfaceSegError::Primitive),
        }
    }

    fn us<const N: usize>(
        self,
        tag: Tag,
        wrong_count: SurfaceSegError,
    ) -> Result<[u16; N], SurfaceSegError> {
        match owned_value(self, tag, VR::US)? {
            PrimitiveValue::U16(values) => values.as_slice().try_into().map_err(|_| wrong_count),
            _ => Err(SurfaceSegError::Attribute(tag)),
        }
    }

    fn one_ul(self, tag: Tag) -> Result<u32, SurfaceSegError> {
        let incorrect = SurfaceSegError::Attribute(tag);
        match owned_value(self, tag, VR::UL)? {
            PrimitiveValue::U32(values) => match values.as_slice() {
                [value] => Ok(*value),
                _ => Err(incorrect),
            },
            _ => Err(incorrect),
        }
    }

    fn float_words(self, tag: Tag, vr: VR) -> Result<Self::FloatWords, SurfaceSegError> {
        match owned_value(self, tag, vr)? {
            PrimitiveValue::F32(values) => Ok(values.as_slice()),
            _ => Err(float_error(vr)),
        }
    }

    fn one_text(self, tag: Tag, vr: VR) -> Result<&'a str, SurfaceSegError> {
        let incorrect = SurfaceSegError::Attribute(tag);
        match owned_value(self, tag, vr)? {
            PrimitiveValue::Str(value) => Ok(value),
            PrimitiveValue::Strs(values) => match values.as_slice() {
                [value] => Ok(value),
                _ => Err(incorrect),
            },
            _ => Err(incorrect),
        }
    }
}

fn owned_value(
    object: &InMemDicomObject,
    tag: Tag,
    vr: VR,
) -> Result<&PrimitiveValue, SurfaceSegError> {
    let missing = || SurfaceSegError::Attribute(tag);
    let element = object.get(tag).ok_or_else(missing)?;
    match element.value() {
        DicomValue::Primitive(value) if element.vr() == vr => Ok(value),
        _ => Err(missing()),
    }
}

#[derive(Clone, Copy)]
struct IndexedSurface<'a> {
    data: overlay::DataSet<'a>,
    order: overlay::ByteOrder,
}

impl<'a> IndexedSurface<'a> {
    fn value(self, tag: Tag, vr: VR) -> Result<&'a [u8], SurfaceSegError> {
        self.data
            .get(tag)
            .filter(|element| element.vr() == vr)
            .and_then(overlay::Element::value)
            .ok_or(SurfaceSegError::Attribute(tag))
    }
}

impl<'a> SurfaceItem<'a> for IndexedSurface<'a> {
    type LongWords = EncodedWords<'a>;
    type FloatWords = EncodedWords<'a>;

    fn contains(self, tag: Tag) -> bool {
        self.data.get(tag).is_some()
    }

    fn has_nonempty_value(self, tag: Tag) -> bool {
        self.data
            .get(tag)
            .is_some_and(|element| element.declared_length() != Some(0))
    }

    fn sequence(self, tag: Tag) -> Result<impl ExactSizeIterator<Item = Self>, SurfaceSegError> {
        let items = self
            .data
            .get(tag)
            .and_then(overlay::Element::items)
            .ok_or(SurfaceSegError::Sequence(tag))?;
        Ok(items.map(move |data| Self { data, ..self }))
    }

    fn index_list(self, tag: Tag) -> Result<Option<Self::LongWords>, SurfaceSegError> {
        if !self.contains(tag) {
            return Ok(None);
        }
        let bytes = self
            .value(tag, VR::OL)
            .map_err(|_| SurfaceSegError::Primitive)?;
        if bytes.is_empty() {
            return Ok(None);
        }
        if !bytes.len().is_multiple_of(size_of::<u32>()) {
            return Err(SurfaceSegError::Primitive);
        }
        Ok(Some(EncodedWords {
            bytes,
            order: self.order,
        }))
    }

    fn us<const N: usize>(
        self,
        tag: Tag,
        wrong_count: SurfaceSegError,
    ) -> Result<[u16; N], SurfaceSegError> {
        let bytes = self.value(tag, VR::US)?;
        if bytes.len() != N * size_of::<u16>() {
            return Err(wrong_count);
        }
        let mut values = [0; N];
        for (value, word) in values.iter_mut().zip(bytes.chunks_exact(size_of::<u16>())) {
            *value = self
                .order
                .u16(word)
                .ok_or(SurfaceSegError::Attribute(tag))?;
        }
        Ok(values)
    }

    fn one_ul(self, tag: Tag) -> Result<u32, SurfaceSegError> {
        self.order
            .u32(self.value(tag, VR::UL)?)
            .ok_or(SurfaceSegError::Attribute(tag))
    }

    fn float_words(self, tag: Tag, vr: VR) -> Result<Self::FloatWords, SurfaceSegError> {
        let bytes = self.value(tag, vr)?;
        if !bytes.len().is_multiple_of(size_of::<f32>()) {
            return Err(float_error(vr));
        }
        Ok(EncodedWords {
            bytes,
            order: self.order,
        })
    }

    fn one_text(self, tag: Tag, vr: VR) -> Result<&'a str, SurfaceSegError> {
        let bytes = self.value(tag, vr)?;
        let incorrect = SurfaceSegError::Attribute(tag);
        if bytes.contains(&b'\\') {
            return Err(incorrect);
        }
        std::str::from_utf8(bytes).map_err(|_| incorrect)
    }
}

trait Words<T>: Copy {
    fn len(self) -> usize;
    fn get(self, index: usize) -> Option<T>;
}

impl<T: Copy> Words<T> for &[T] {
    fn len(self) -> usize {
        <[T]>::len(self)
    }

    fn get(self, index: usize) -> Option<T> {
        <[T]>::get(self, index).copied()
    }
}

#[derive(Clone, Copy)]
struct EncodedWords<'a> {
    bytes: &'a [u8],
    order: overlay::ByteOrder,
}

impl Words<u32> for EncodedWords<'_> {
    fn len(self) -> usize {
        self.bytes.len() / size_of::<u32>()
    }

    fn get(self, index: usize) -> Option<u32> {
        let start = index.checked_mul(size_of::<u32>())?;
        self.order.u32(
            self.bytes
                .get(start..start.checked_add(size_of::<u32>())?)?,
        )
    }
}

impl Words<f32> for EncodedWords<'_> {
    fn len(self) -> usize {
        <Self as Words<u32>>::len(self)
    }

    fn get(self, index: usize) -> Option<f32> {
        <Self as Words<u32>>::get(self, index).map(f32::from_bits)
    }
}

fn float_error(vr: VR) -> SurfaceSegError {
    if vr == VR::FL {
        SurfaceSegError::Presentation
    } else {
        SurfaceSegError::PointCoordinates
    }
}

fn optional_sequence<'a, T: SurfaceItem<'a>>(
    item: T,
    tag: Tag,
) -> Result<impl Iterator<Item = T>, SurfaceSegError> {
    Ok(item
        .contains(tag)
        .then(|| item.sequence(tag))
        .transpose()?
        .into_iter()
        .flatten())
}

fn one_item<'a, T: SurfaceItem<'a>>(item: T, tag: Tag) -> Result<T, SurfaceSegError> {
    let mut items = item.sequence(tag)?;
    if items.len() != 1 {
        return Err(SurfaceSegError::Sequence(tag));
    }
    items.next().ok_or(SurfaceSegError::Sequence(tag))
}

fn uid<'a>(object: impl SurfaceItem<'a>, tag: Tag) -> Result<&'a str, SurfaceSegError> {
    let raw = object.one_text(tag, VR::UI)?;
    let value = raw.strip_suffix('\0').unwrap_or(raw);
    is_valid_uid(value)
        .then_some(value)
        .ok_or(SurfaceSegError::Attribute(tag))
}

struct Space(usize);

impl Space {
    fn items<T>(&mut self, count: usize) -> Result<(), SurfaceSegError> {
        let bytes = count
            .checked_mul(size_of::<T>())
            .ok_or(SurfaceSegError::Budget)?;
        self.0 = self.0.checked_sub(bytes).ok_or(SurfaceSegError::Budget)?;
        Ok(())
    }

    fn vec<T>(&mut self, count: usize) -> Result<Vec<T>, SurfaceSegError> {
        self.items::<T>(count)?;
        let mut out = Vec::new();
        out.try_reserve_exact(count)
            .map_err(|_| SurfaceSegError::Allocation)?;
        self.items::<T>(out.capacity() - count)?;
        Ok(out)
    }

    fn copy(&mut self, text: &str) -> Result<String, SurfaceSegError> {
        self.items::<u8>(text.len())?;
        let mut out = String::new();
        out.try_reserve_exact(text.len())
            .map_err(|_| SurfaceSegError::Allocation)?;
        self.items::<u8>(out.capacity() - text.len())?;
        out.push_str(text);
        Ok(out)
    }
}
