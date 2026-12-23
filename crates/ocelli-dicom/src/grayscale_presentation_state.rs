//! The single-image Grayscale Softcopy Presentation State subset, PS3.3 A.33.1.

mod write;
pub use write::{GspsWriteRequest, write_grayscale_presentation_state};

use std::borrow::Cow;

use dicom_core::VR;
use dicom_core::header::Header;
use dicom_object::mem::InMemElement;
use dicom_object::{InMemDicomObject, Tag};
use ocelli_pixel::PhotometricInterpretation;
use ocelli_pixel::lut::{
    LutChain, ModalityTransform, PresentationLutEvidence, PresentationLutShape, VoiFunction,
    VoiTransform,
};

use crate::{ParsedDicom, parse_decimal_string};

const GSPS_SOP_CLASS: &str = "1.2.840.10008.5.1.4.1.1.11.1";
const REFERENCED_IMAGE: Tag = Tag(0x0008, 0x1140);
const REFERENCED_SERIES: Tag = Tag(0x0008, 0x1115);
const STUDY_UID: Tag = Tag(0x0020, 0x000d);
const SERIES_UID: Tag = Tag(0x0020, 0x000e);
const MAX_POINTS: usize = 2048;
const MAX_GRAPHICS: usize = 256;
const MAX_TEXT_BYTES: usize = 1024;
// Leaves finite headroom for rescale of every 32-bit stored sample.
const MAX_VALUE: f32 = 1e20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PresentationStateError {
    #[error("presentation-state-syntax")]
    Syntax,
    #[error("presentation-state-sop-class")]
    SopClass,
    #[error("presentation-state-reference")]
    Reference,
    #[error("presentation-state-display-area")]
    DisplayArea,
    #[error("presentation-state-voi")]
    Voi,
    #[error("presentation-state-transform")]
    Transform,
    #[error("presentation-state-annotation")]
    Annotation,
    #[error("presentation-state-unsupported")]
    Unsupported,
}

impl PresentationStateError {
    /// The preview route uses these value-free names for refusal.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Syntax => "presentation-state-syntax",
            Self::SopClass => "presentation-state-sop-class",
            Self::Reference => "presentation-state-reference",
            Self::DisplayArea => "presentation-state-display-area",
            Self::Voi => "presentation-state-voi",
            Self::Transform => "presentation-state-transform",
            Self::Annotation => "presentation-state-annotation",
            Self::Unsupported => "presentation-state-unsupported",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ImageReference {
    class: String,
    instance: String,
    frame: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GrayscalePresentationState {
    study: String,
    series: String,
    reference: ImageReference,
    area: PresentationArea,
    pixel_aspect_ratio: Option<[i32; 2]>,
    chain: LutChain,
    graphics: Vec<PresentationGraphic>,
}

/// The actual selected source for a presentation-state application.
#[derive(Clone, Copy)]
pub struct PresentationTarget<'a> {
    pub study: &'a str,
    pub series: &'a str,
    pub class: &'a str,
    pub instance: &'a str,
    /// A zero-based source frame from the preview route.
    pub frame: u32,
    pub frames: u32,
    pub columns: u16,
    pub rows: u16,
    pub photometric: PhotometricInterpretation,
}

/// Inclusive DICOM corners are resolved to zero-based raster coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresentationArea {
    pub column: u16,
    pub row: u16,
    pub columns: u16,
    pub rows: u16,
    /// Vertical (row) step followed by horizontal (column) step.
    pub spacing: [f64; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub enum PresentationGraphic {
    Point([f32; 2]),
    Polyline(Vec<[f32; 2]>),
    Text {
        anchor: [f32; 2],
        anchor_visible: bool,
        text: String,
    },
}

impl PresentationGraphic {
    fn points(&self) -> &[[f32; 2]] {
        match self {
            Self::Point(point) | Self::Text { anchor: point, .. } => std::slice::from_ref(point),
            Self::Polyline(points) => points,
        }
    }
}

impl GrayscalePresentationState {
    /// Resolve the declared source against actual selected frame metadata.
    pub fn select(
        &self,
        target: PresentationTarget<'_>,
    ) -> Result<PresentationArea, PresentationStateError> {
        use PresentationStateError as Error;

        if self.study != target.study
            || self.series != target.series
            || self.reference.class != target.class
            || self.reference.instance != target.instance
            || target.frame >= target.frames
            || !matches!(
                target.photometric,
                PhotometricInterpretation::Monochrome1 | PhotometricInterpretation::Monochrome2
            )
            || self.reference.frame.map_or(target.frames != 1, |frame| {
                target.frame.checked_add(1) != Some(frame)
            })
        {
            return Err(Error::Reference);
        }
        let area = self.area;
        if area
            .column
            .checked_add(area.columns)
            .is_none_or(|end| end > target.columns)
            || area
                .row
                .checked_add(area.rows)
                .is_none_or(|end| end > target.rows)
        {
            return Err(Error::DisplayArea);
        }
        for point in self.graphics.iter().flat_map(PresentationGraphic::points) {
            let [column, row] = *point;
            if column > f32::from(target.columns) || row > f32::from(target.rows) {
                return Err(Error::Annotation);
            }
        }
        Ok(area)
    }

    /// Exact vertical:horizontal ratio for export as Image Pixel Aspect Ratio.
    /// A positive display spacing pair can exceed the representable IS range.
    pub const fn pixel_aspect_ratio(&self) -> Option<[i32; 2]> {
        self.pixel_aspect_ratio
    }

    /// The presentation state's complete GSPS transform, including its polarity.
    pub const fn chain(&self) -> &LutChain {
        &self.chain
    }

    /// Plain image-coordinate graphics in declared layer order.
    pub fn graphics(&self) -> &[PresentationGraphic] {
        &self.graphics
    }
}

type Error = PresentationStateError;
type Object = InMemDicomObject;

fn element(object: &Object, tag: Tag) -> Option<&InMemElement> {
    object.element_opt(tag).ok().flatten()
}

fn items(object: &Object, tag: Tag) -> Option<&[Object]> {
    let item = element(object, tag)?;
    (item.vr() == VR::SQ).then_some(())?;
    item.items()
}

fn single(object: &Object, tag: Tag, reason: Error) -> Result<&Object, Error> {
    match items(object, tag) {
        Some([item]) => Ok(item),
        _ => Err(reason),
    }
}

fn text(object: &Object, tag: Tag, vr: VR) -> Option<Cow<'_, str>> {
    let value = element(object, tag)?;
    (value.vr() == vr && value.value().multiplicity() == 1).then_some(())?;
    value.to_str().ok()
}

fn uid(object: &Object, tag: Tag) -> Option<String> {
    let value = text(object, tag, VR::UI)?;
    let value = value.trim_end_matches('\0');
    if value.is_empty()
        || value.len() > 64
        || value.split('.').any(|component| {
            component.is_empty()
                || (component.len() > 1 && component.starts_with('0'))
                || !component.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        return None;
    }
    Some(value.to_owned())
}

fn int(object: &Object, tag: Tag, vr: VR) -> Option<i32> {
    let packed = element(object, tag)?;
    (packed.vr() == vr && packed.value().multiplicity() == 1).then_some(())?;
    packed.to_int().ok()
}

fn ds(object: &Object, tag: Tag) -> Option<f32> {
    let raw = text(object, tag, VR::DS)?;
    parse_decimal_string(raw.as_ref())?;
    let parsed = raw.trim().parse::<f32>().ok()?;
    (parsed.abs() <= MAX_VALUE).then_some(parsed)
}

fn reference(object: &Object) -> Result<ImageReference, Error> {
    let item = single(object, REFERENCED_IMAGE, Error::Reference)?;
    let frame_tag = Tag(0x0008, 0x1160);
    let frame = if element(item, frame_tag).is_some() {
        let frame = int(item, frame_tag, VR::IS)
            .and_then(|value| u32::try_from(value).ok())
            .filter(|value| *value != 0)
            .ok_or(Error::Reference)?;
        Some(frame)
    } else {
        None
    };
    Ok(ImageReference {
        class: uid(item, Tag(0x0008, 0x1150)).ok_or(Error::Reference)?,
        instance: uid(item, Tag(0x0008, 0x1155)).ok_or(Error::Reference)?,
        frame,
    })
}

/// Nested module applicability must describe the same single source.
fn applicable(object: &Object, primary: &ImageReference) -> Result<(), Error> {
    if element(object, REFERENCED_IMAGE).is_none() {
        return Ok(());
    }
    let candidate = reference(object)?;
    if candidate.class != primary.class
        || candidate.instance != primary.instance
        || candidate
            .frame
            .is_some_and(|frame| frame != primary.frame.unwrap_or(1))
    {
        return Err(Error::Reference);
    }
    Ok(())
}

fn corner(object: &Object, tag: Tag) -> Option<[u16; 2]> {
    let value = element(object, tag)?;
    (value.vr() == VR::SL && value.value().multiplicity() == 2).then_some(())?;
    let values = value.to_multi_int::<u16>().ok()?;
    let [column, row] = <[u16; 2]>::try_from(values).ok()?;
    (column != 0 && row != 0).then_some([column, row])
}

fn aspect(object: &Object, tag: Tag, vr: VR) -> Option<[f64; 2]> {
    let value = element(object, tag)?;
    (value.vr() == vr && value.value().multiplicity() == 2).then_some(())?;
    let values = match vr {
        VR::DS => value.to_multi_float64().ok()?,
        VR::IS => value
            .to_multi_int::<i32>()
            .ok()?
            .into_iter()
            .map(f64::from)
            .collect(),
        _ => return None,
    };
    let [row, column] = <[f64; 2]>::try_from(values).ok()?;
    (row > 0.0
        && column > 0.0
        && row.is_finite()
        && column.is_finite()
        && (row / column).is_finite()
        && (column / row).is_finite())
    .then_some([row, column])
}

// Preserve the accepted decimal evidence before floating point normalization.
// A DICOM DS has at most 16 bytes, so an unrepresentably large power of ten
// cannot be canceled by the other component's coefficient.
fn decimal_term(text: &str) -> Option<(u128, i32)> {
    let text = text.trim();
    if text.len() > 16 {
        return None;
    }
    let (mantissa, scale) = match text.split_once(['e', 'E']) {
        Some((mantissa, scale)) => (mantissa, scale.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let mantissa = mantissa.strip_prefix('+').unwrap_or(mantissa);
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut coefficient = 0_u128;
    for digit in whole.bytes().chain(fraction.bytes()) {
        if !digit.is_ascii_digit() {
            return None;
        }
        coefficient = coefficient * 10 + u128::from(digit - b'0');
    }
    let scale = scale.checked_sub(i32::try_from(fraction.len()).ok()?)?;
    (coefficient > 0).then_some((coefficient, scale))
}

fn capture_ratio(value: &InMemElement) -> Option<[i32; 2]> {
    let terms = value.to_multi_str().ok()?;
    let [row, column] = terms.as_ref() else {
        return None;
    };
    presentation_pixel_aspect_ratio([row, column])
}

/// Reduce two positive DICOM decimal spacings to an exact vertical and
/// horizontal pixel aspect ratio within the signed 32-bit IS bounds.
pub fn presentation_pixel_aspect_ratio([row, column]: [&str; 2]) -> Option<[i32; 2]> {
    let (mut row, row_scale) = decimal_term(row)?;
    let (mut column, column_scale) = decimal_term(column)?;
    let exponent = row_scale.abs_diff(column_scale);
    let multiplier = 10_u128.checked_pow(exponent)?;
    if row_scale >= column_scale {
        row = row.checked_mul(multiplier)?;
    } else {
        column = column.checked_mul(multiplier)?;
    }
    let (mut gcd, mut next) = (row, column);
    while next != 0 {
        (gcd, next) = (next, gcd % next);
    }
    Some([
        i32::try_from(row / gcd).ok()?,
        i32::try_from(column / gcd).ok()?,
    ])
}

fn area(
    object: &Object,
    primary: &ImageReference,
) -> Result<(PresentationArea, Option<[i32; 2]>), Error> {
    let item = single(object, Tag(0x0070, 0x005a), Error::DisplayArea)?;
    applicable(item, primary)?;
    let origin = Tag(0x0048, 0x0301);
    if text(item, Tag(0x0070, 0x0100), VR::CS).as_deref() != Some("SCALE TO FIT")
        || (element(item, origin).is_some()
            && text(item, origin, VR::CS).as_deref() != Some("FRAME"))
        || element(item, Tag(0x0070, 0x0103)).is_some()
    {
        return Err(Error::DisplayArea);
    }
    let [left, top] = corner(item, Tag(0x0070, 0x0052)).ok_or(Error::DisplayArea)?;
    let [right, bottom] = corner(item, Tag(0x0070, 0x0053)).ok_or(Error::DisplayArea)?;
    let columns = right.checked_sub(left).ok_or(Error::DisplayArea)? + 1;
    let rows = bottom.checked_sub(top).ok_or(Error::DisplayArea)? + 1;
    let spacing_tag = Tag(0x0070, 0x0101);
    let ratio_tag = Tag(0x0070, 0x0102);
    let spacing = if element(item, spacing_tag).is_some() {
        let spacing = aspect(item, spacing_tag, VR::DS).ok_or(Error::DisplayArea)?;
        if element(item, ratio_tag).is_some() {
            let [row, column] = aspect(item, ratio_tag, VR::IS).ok_or(Error::DisplayArea)?;
            let [dy, dx] = spacing;
            let left = dy / dx;
            let right = row / column;
            if (left - right).abs() > f64::EPSILON * left.max(right) * 4.0 {
                return Err(Error::DisplayArea);
            }
        }
        spacing
    } else {
        aspect(item, ratio_tag, VR::IS).ok_or(Error::DisplayArea)?
    };
    let [row_mm, column_mm] = spacing;
    let least = row_mm.min(column_mm);
    if !(f64::from(columns) * (column_mm / least)).is_finite()
        || !(f64::from(rows) * (row_mm / least)).is_finite()
    {
        return Err(Error::DisplayArea);
    }
    let selected_aspect = element(item, spacing_tag).or_else(|| element(item, ratio_tag));
    Ok((
        PresentationArea {
            column: left - 1,
            row: top - 1,
            columns,
            rows,
            spacing,
        },
        selected_aspect.and_then(capture_ratio),
    ))
}

fn lut(object: &Object, primary: &ImageReference) -> Result<LutChain, Error> {
    let slope_tag = Tag(0x0028, 0x1053);
    let intercept_tag = Tag(0x0028, 0x1052);
    let (slope, intercept) =
        if element(object, slope_tag).is_none() && element(object, intercept_tag).is_none() {
            (1.0, 0.0)
        } else {
            (
                ds(object, slope_tag)
                    .filter(|value| value.abs() > 0.0)
                    .ok_or(Error::Transform)?,
                ds(object, intercept_tag).ok_or(Error::Transform)?,
            )
        };
    let modality =
        ModalityTransform::new(None, Some(slope), Some(intercept)).map_err(|_| Error::Transform)?;
    let softcopy_voi = single(object, Tag(0x0028, 0x3110), Error::Voi)?;
    applicable(softcopy_voi, primary)?;
    if element(softcopy_voi, Tag(0x0028, 0x3010)).is_some() {
        return Err(Error::Unsupported);
    }
    let function_tag = Tag(0x0028, 0x1056);
    let function = match text(softcopy_voi, function_tag, VR::CS).as_deref() {
        Some("LINEAR") => VoiFunction::Linear,
        None if element(softcopy_voi, function_tag).is_none() => VoiFunction::Linear,
        Some("LINEAR_EXACT") => VoiFunction::LinearExact,
        Some("SIGMOID") => VoiFunction::Sigmoid,
        _ => return Err(Error::Voi),
    };
    let center = ds(softcopy_voi, Tag(0x0028, 0x1050)).ok_or(Error::Voi)?;
    let width = ds(softcopy_voi, Tag(0x0028, 0x1051)).ok_or(Error::Voi)?;
    let voi = VoiTransform::new(None, &[center], &[width], 0, function, 0.0, 255.0)
        .map_err(|_| Error::Voi)?;
    let shape = match text(object, Tag(0x2050, 0x0020), VR::CS).as_deref() {
        Some("IDENTITY") => PresentationLutShape::Identity,
        Some("INVERSE") => PresentationLutShape::Inverse,
        _ => return Err(Error::Transform),
    };
    // Explicit PS3.3 C.11.6 polarity decides on its own. Source rescale, VOI
    // and the source's MONOCHROME1 fallback do not enter this chain.
    LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Shape(shape),
    )
    .map_err(|_| Error::Transform)
}

fn only_tags(object: &Object, allowed: &[Tag]) -> bool {
    object
        .iter()
        .all(|element| allowed.contains(&element.tag()))
}

fn points(object: &Object, tag: Tag, count: usize) -> Result<Vec<[f32; 2]>, Error> {
    let data = element(object, tag).ok_or(Error::Annotation)?;
    if data.vr() != VR::FL || usize::try_from(data.value().multiplicity()).ok() != Some(count * 2) {
        return Err(Error::Annotation);
    }
    let lanes = data.to_multi_float32().map_err(|_| Error::Annotation)?;
    let mut points = Vec::with_capacity(count);
    for lane in lanes.chunks_exact(2) {
        let [column, row] = lane else {
            return Err(Error::Annotation);
        };
        if !(0.0..=f32::from(u16::MAX)).contains(column)
            || !(0.0..=f32::from(u16::MAX)).contains(row)
        {
            return Err(Error::Annotation);
        }
        points.push([*column, *row]);
    }
    Ok(points)
}

fn graphic(object: &Object) -> Result<PresentationGraphic, Error> {
    if !only_tags(
        object,
        &[
            Tag(0x0070, 0x0005),
            Tag(0x0070, 0x0020),
            Tag(0x0070, 0x0021),
            Tag(0x0070, 0x0022),
            Tag(0x0070, 0x0023),
            Tag(0x0070, 0x0024),
        ],
    ) || text(object, Tag(0x0070, 0x0005), VR::CS).as_deref() != Some("PIXEL")
        || int(object, Tag(0x0070, 0x0020), VR::US) != Some(2)
    {
        return Err(Error::Annotation);
    }
    let count = int(object, Tag(0x0070, 0x0021), VR::US)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|count| (1..=MAX_POINTS).contains(count))
        .ok_or(Error::Annotation)?;
    let fill = Tag(0x0070, 0x0024);
    if element(object, fill).is_some() && text(object, fill, VR::CS).as_deref() != Some("N") {
        return Err(Error::Annotation);
    }
    let data = points(object, Tag(0x0070, 0x0022), count)?;
    match (
        text(object, Tag(0x0070, 0x0023), VR::CS).as_deref(),
        data.as_slice(),
    ) {
        (Some("POINT"), [point]) => Ok(PresentationGraphic::Point(*point)),
        (Some("POLYLINE"), [_, _, ..]) => Ok(PresentationGraphic::Polyline(data)),
        _ => Err(Error::Annotation),
    }
}

fn annotation_text(object: &Object, unicode: bool) -> Result<PresentationGraphic, Error> {
    if !only_tags(
        object,
        &[
            Tag(0x0070, 0x0004),
            Tag(0x0070, 0x0006),
            Tag(0x0070, 0x0014),
            Tag(0x0070, 0x0015),
        ],
    ) || text(object, Tag(0x0070, 0x0004), VR::CS).as_deref() != Some("PIXEL")
    {
        return Err(Error::Annotation);
    }
    let anchor = points(object, Tag(0x0070, 0x0014), 1)?
        .into_iter()
        .next()
        .ok_or(Error::Annotation)?;
    let anchor_visible = match text(object, Tag(0x0070, 0x0015), VR::CS).as_deref() {
        Some("Y") => true,
        Some("N") => false,
        _ => return Err(Error::Annotation),
    };
    let value = text(object, Tag(0x0070, 0x0006), VR::ST).ok_or(Error::Annotation)?;
    if value.is_empty()
        || value.len() > MAX_TEXT_BYTES
        || (!unicode && !value.is_ascii())
        || value.contains(char::REPLACEMENT_CHARACTER)
        || value
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\r' | '\n'))
    {
        return Err(Error::Annotation);
    }
    Ok(PresentationGraphic::Text {
        anchor,
        anchor_visible,
        text: value.into_owned(),
    })
}

fn graphic_items(object: &Object, tag: Tag) -> Result<&[Object], Error> {
    if element(object, tag).is_none() {
        return Ok(&[]);
    }
    items(object, tag)
        .filter(|values| !values.is_empty() && values.len() <= MAX_GRAPHICS)
        .ok_or(Error::Annotation)
}

fn annotations(
    object: &Object,
    primary: &ImageReference,
    unicode: bool,
) -> Result<Vec<PresentationGraphic>, Error> {
    let layer_tag = Tag(0x0070, 0x0002);
    let layers = graphic_items(object, Tag(0x0070, 0x0060))?;
    let groups = graphic_items(object, Tag(0x0070, 0x0001))?;
    let mut layer_orders = Vec::with_capacity(layers.len());
    for layer in layers {
        if !only_tags(
            layer,
            &[layer_tag, Tag(0x0070, 0x0062), Tag(0x0070, 0x0068)],
        ) {
            return Err(Error::Annotation);
        }
        let name = text(layer, layer_tag, VR::CS)
            .filter(|name| !name.is_empty() && name.len() <= 16)
            .ok_or(Error::Annotation)?;
        let order = int(layer, Tag(0x0070, 0x0062), VR::IS).ok_or(Error::Annotation)?;
        if layer_orders.iter().any(|(other, _)| *other == name) {
            return Err(Error::Annotation);
        }
        layer_orders.push((name, order));
    }
    let mut ordered = Vec::new();
    for group in groups {
        applicable(group, primary)?;
        if !only_tags(
            group,
            &[
                REFERENCED_IMAGE,
                layer_tag,
                Tag(0x0070, 0x0008),
                Tag(0x0070, 0x0009),
            ],
        ) {
            return Err(Error::Annotation);
        }
        let name = text(group, layer_tag, VR::CS).ok_or(Error::Annotation)?;
        let (_, order) = layer_orders
            .iter()
            .find(|(layer, _)| *layer == name)
            .ok_or(Error::Annotation)?;
        let texts = graphic_items(group, Tag(0x0070, 0x0008))?;
        let graphics = graphic_items(group, Tag(0x0070, 0x0009))?;
        let count = texts.len() + graphics.len();
        if count == 0 || count > MAX_GRAPHICS - ordered.len() {
            return Err(Error::Annotation);
        }
        for primitive in graphics {
            ordered.push((*order, graphic(primitive)?));
        }
        for primitive in texts {
            ordered.push((*order, annotation_text(primitive, unicode)?));
        }
    }
    ordered.sort_by_key(|(order, _)| *order);
    Ok(ordered.into_iter().map(|(_, graphic)| graphic).collect())
}

fn excludes_unsupported(object: &Object) -> Result<bool, Error> {
    let unsupported = object.iter().any(|value| {
        matches!(
            value.tag(),
            Tag(0x0018, 0x1600..=0x1624)
                | Tag(0x0028, 0x3000 | 0x3010 | 0x6100..=0x619f)
                | Tag(0x0070, 0x0234)
                | Tag(0x2050, 0x0010)
                | Tag(0x5000..=0x50ff | 0x6000..=0x60ff, _)
                | Tag(0x7fe0, _)
        )
    });
    let rotation = Tag(0x0070, 0x0042);
    let flip = Tag(0x0070, 0x0041);
    if unsupported
        || (element(object, rotation).is_some() && int(object, rotation, VR::US) != Some(0))
        || (element(object, flip).is_some() && text(object, flip, VR::CS).as_deref() != Some("N"))
    {
        return Err(Error::Unsupported);
    }
    let charset = Tag(0x0008, 0x0005);
    match text(object, charset, VR::CS).as_deref() {
        Some("ISO_IR 192") => Ok(true),
        Some("ISO_IR 6") => Ok(false),
        None if element(object, charset).is_none() => Ok(false),
        _ => Err(Error::Unsupported),
    }
}

/// Read the supported subset from an already size-bounded Explicit or Implicit VR LE Part 10.
pub fn read_grayscale_presentation_state(
    parsed: &ParsedDicom,
) -> Result<GrayscalePresentationState, PresentationStateError> {
    if !matches!(
        parsed.transfer_syntax().uid(),
        "1.2.840.10008.1.2" | "1.2.840.10008.1.2.1"
    ) {
        return Err(Error::Syntax);
    }
    let object = parsed.object();
    if uid(object, Tag(0x0008, 0x0016)).as_deref() != Some(GSPS_SOP_CLASS)
        || object
            .meta()
            .media_storage_sop_class_uid()
            .trim_end_matches('\0')
            != GSPS_SOP_CLASS
    {
        return Err(Error::SopClass);
    }
    let state_instance = uid(object, Tag(0x0008, 0x0018)).ok_or(Error::SopClass)?;
    if state_instance
        != object
            .meta()
            .media_storage_sop_instance_uid()
            .trim_end_matches('\0')
    {
        return Err(Error::SopClass);
    }
    if parsed.tags_out_of_order() {
        return Err(Error::Unsupported);
    }
    let unicode = excludes_unsupported(object)?;
    let study = uid(object, STUDY_UID).ok_or(Error::Reference)?;
    let series_item = single(object, REFERENCED_SERIES, Error::Reference)?;
    let series = uid(series_item, SERIES_UID).ok_or(Error::Reference)?;
    let reference = reference(series_item)?;
    let (area, pixel_aspect_ratio) = area(object, &reference)?;
    let chain = lut(object, &reference)?;
    let graphics = annotations(object, &reference, unicode)?;
    Ok(GrayscalePresentationState {
        study,
        series,
        reference,
        area,
        pixel_aspect_ratio,
        chain,
        graphics,
    })
}
