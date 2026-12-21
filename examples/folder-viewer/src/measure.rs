//! Lengths, angles and region statistics for one held frame.
//!
//! The arithmetic is `ocelli-geom`: `length`, `angle_at`, `cobb`,
//! `bidirectional`, `rectangle`, `ellipse`, `polygon_area`,
//! `region_bounds`, `region_contains`, `polygon_crosses_itself`,
//! `roi_statistics` and `select_calibration`. The modality value of each
//! sample is the held frame's stage 1, `ModalityTransform::apply`, read
//! through F-210's value facts, so the window never enters a statistic.
//! F-279's region window on a colour frame folds the recipe's stage 4
//! display RGB into per-pixel Rec. 709 luminance instead, through the same
//! band walk `colour_statistics` uses. This module owns the page-to-index
//! shift, the millimetre points, the units, the rounding of the text and
//! the refusals. The local rules are `.claude/plans/F-211-design.md`.
//!
//! Page marks are in image-pixel coordinates, where cell `c` covers
//! `[c, c + 1)` and has its centre at `c + 0.5`. Index space puts that
//! centre at `c`. The shift is `ImagePoint::to_index`, which takes it from
//! `ocelli_viewport::link`'s shared page-pixel functions, the one copy for
//! the whole folder viewer. PS3.3 C.7.6.2: Pixel Spacing is the adjacent row spacing, then the
//! adjacent column spacing, in mm. PS3.3 C.7.6.2.1.1 scales the column index
//! `i` by the column spacing and the row index `j` by the row spacing, so a
//! column step is `PixelSpacing[1]` and a row step is `PixelSpacing[0]`.

use ocelli_core::{Index, Pt, World, exact_f32_integer};
use ocelli_geom::{
    CalibrationRequest, CalibrationSource, GeomError, IndexBounds, LIVEWIRE_BYTE_CAP,
    LivewireWindow, RegionShape, SpacingMm, SplineType, angle_at, bidirectional, circle,
    closed_spline_ring, cobb, ellipse, height, histogram, length, livewire_costs, polygon_area,
    polygon_crosses_itself, rectangle, region_bounds, region_contains, roi_statistics,
    select_calibration,
};
use ocelli_viewport::view::f32_from_f64;

use crate::statistics::StatisticsRequest;

use crate::preview::{HeldFrame, PreviewError, decode_held, json_string, push_field};
use crate::value::{ImagePoint, stored_at, stored_integer};

/// Most samples a region's clipped bounds may hold, `4096 * 4096`. One
/// request keeps at most 128 MiB of monochrome or 384 MiB of three-channel
/// colour `f64` samples, separately from the bounded conversion scratch.
const REGION_SAMPLE_CAP: u64 = 4096 * 4096;
/// Most bounding-box samples times vertices for a freeform, `2^28`, because
/// `region_contains` is evaluated per sample and is linear in the vertices.
const FREEFORM_WORK_CAP: u64 = 1 << 28;
/// Most vertices a freeform may have.
pub const FREEFORM_POINT_CAP: usize = 4000;

/// Which measurement a request asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureShape {
    /// Two points.
    Length,
    /// Arm, vertex, arm.
    Angle,
    /// Two lines of two points each.
    Cobb,
    /// The long axis then the short axis, two points each.
    Bidirectional,
    /// Two opposite corners.
    Rectangle,
    /// Two opposite corners of the ellipse's box.
    Ellipse,
    /// Three to 4000 vertices, closed from the last to the first.
    Freeform,
    /// Two points, centre then rim, F-263 phase 1.
    Circle,
    /// Two points, the row span between them, F-263 phase 1.
    Height,
    /// Three or more control points of a closed spline, F-263 phase 1.
    Spline,
    /// Two or more anchors joined by the reference livewire cost,
    /// F-263 phase 1.
    Livewire,
}

impl MeasureShape {
    /// The shape named by an `X-Ocelli-Shape` token.
    #[must_use]
    pub fn from_token(text: &str) -> Option<Self> {
        Some(match text {
            "length" => Self::Length,
            "angle" => Self::Angle,
            "cobb" => Self::Cobb,
            "bidirectional" => Self::Bidirectional,
            "rectangle" => Self::Rectangle,
            "ellipse" => Self::Ellipse,
            "freeform" => Self::Freeform,
            "circle" => Self::Circle,
            "height" => Self::Height,
            "spline" => Self::Spline,
            "livewire" => Self::Livewire,
            _ => return None,
        })
    }

    /// The token, as the reply's `shape` field.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Length => "length",
            Self::Angle => "angle",
            Self::Cobb => "cobb",
            Self::Bidirectional => "bidirectional",
            Self::Rectangle => "rectangle",
            Self::Ellipse => "ellipse",
            Self::Freeform => "freeform",
            Self::Circle => "circle",
            Self::Height => "height",
            Self::Spline => "spline",
            Self::Livewire => "livewire",
        }
    }

    /// Whether `count` points is the count this shape takes.
    #[must_use]
    pub const fn accepts(self, count: usize) -> bool {
        match self {
            Self::Length | Self::Rectangle | Self::Ellipse | Self::Circle | Self::Height => {
                count == 2
            }
            Self::Angle => count == 3,
            Self::Cobb | Self::Bidirectional => count == 4,
            Self::Freeform => count >= 3 && count <= FREEFORM_POINT_CAP,
            // The spline takes three or more control points; its evaluated
            // ring is refused past the outline cap after the evaluation.
            Self::Spline => count >= 3 && count <= FREEFORM_POINT_CAP,
            // The livewire takes one start anchor and at least one more
            // click; the path cap is refused after the searches.
            Self::Livewire => count >= 2 && count <= FREEFORM_POINT_CAP,
        }
    }
}

/// One spacing pair as the file stores it, row then column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SpacingInput {
    /// The attribute is absent.
    Absent,
    /// The attribute is present and is not two decimals.
    Unusable,
    /// The stored numbers, nothing derived from them.
    Pair {
        /// Adjacent row spacing.
        row: f64,
        /// Adjacent column spacing.
        column: f64,
    },
}

/// One decimal as the file stores it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FactorInput {
    /// The attribute is absent or has zero length.
    Absent,
    /// The attribute is present and is not one decimal.
    Unusable,
    /// The stored number.
    Value(f64),
}

/// The spacing attributes of one frame, read by `decode_held`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CalibrationInputs {
    /// Pixel Spacing (0028,0030), from the Pixel Measures Sequence or the top level.
    pub(crate) pixel_spacing: SpacingInput,
    /// Imager Pixel Spacing (0018,1164), PS3.3 C.8.11.4.
    pub(crate) imager_spacing: SpacingInput,
    /// Estimated Radiographic Magnification Factor (0018,1114), PS3.3 C.8.7.5.
    pub(crate) magnification: FactorInput,
}

/// The spacing a request uses and how it is labelled.
///
/// The preview reply carries `source` and `mm` for the scale bar, so the
/// bar and a length read the same choice.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spacing {
    /// `pixel-spacing`, `imager-spacing`, `detector` or `uncalibrated`.
    pub(crate) source: &'static str,
    /// Millimetres per row and per column, absent when uncalibrated.
    pub(crate) mm: Option<SpacingMm>,
    /// The length unit, `mm`, `mm at the detector` or `px`.
    length_unit: &'static str,
    /// The area unit.
    area_unit: &'static str,
}

/// Choose the spacing, the F-211 calibration table.
///
/// `select_calibration` decides whenever Pixel Spacing is present, and
/// whenever Imager Pixel Spacing comes with the factor. It also decides the
/// PS3.3 10.7.1.1 case, a Pixel Spacing equal to the Imager Pixel Spacing,
/// which takes the imager path: `detector` with no factor, and refused when
/// a present factor cannot be used, as without Pixel Spacing.
/// Imager Pixel Spacing alone, with no Pixel Spacing and no factor, is this
/// example's own `detector` row, which keeps the raw pair. No spacing at all
/// is `uncalibrated`. A present source that is chosen and cannot be used
/// refuses.
///
/// F-195 takes the first present source, so the inputs are read in that
/// order and only as far as the source that is chosen. A present Pixel
/// Spacing that differs from the imager pair decides alone, and a later
/// Imager Pixel Spacing or factor that cannot be used is never read.
pub(crate) fn choose_spacing(inputs: &CalibrationInputs) -> Result<Spacing, PreviewError> {
    let pair = |input: SpacingInput| match input {
        SpacingInput::Absent => Ok(None),
        SpacingInput::Unusable => Err(PreviewError::Calibration),
        SpacingInput::Pair { row, column } => Ok(Some(SpacingMm { row, column })),
    };
    let pixel_spacing = pair(inputs.pixel_spacing)?;
    let (imager_spacing, factor) = if pixel_spacing.is_some() {
        // Only an equal imager pair can change the choice, and only then is
        // the factor read. An unparseable factor goes in as a present
        // non-finite one, which `select_calibration` refuses on the imager
        // path and never reads beside a Pixel Spacing that differs.
        let imager = match inputs.imager_spacing {
            SpacingInput::Pair { row, column } => Some(SpacingMm { row, column }),
            SpacingInput::Absent | SpacingInput::Unusable => None,
        };
        let factor = match inputs.magnification {
            FactorInput::Value(value) => Some(value),
            FactorInput::Unusable => Some(f64::NAN),
            FactorInput::Absent => None,
        };
        (imager, factor)
    } else {
        let factor = match inputs.magnification {
            FactorInput::Absent => None,
            FactorInput::Unusable => return Err(PreviewError::Calibration),
            FactorInput::Value(value) => Some(value),
        };
        (pair(inputs.imager_spacing)?, factor)
    };
    if pixel_spacing.is_none()
        && factor.is_none()
        && let Some(raw) = imager_spacing
    {
        if !raw.row.is_finite() || !raw.column.is_finite() || raw.row <= 0.0 || raw.column <= 0.0 {
            return Err(PreviewError::Calibration);
        }
        return Ok(detector(raw));
    }
    if pixel_spacing.is_none() && imager_spacing.is_none() && factor.is_none() {
        return Ok(Spacing {
            source: "uncalibrated",
            mm: None,
            length_unit: "px",
            area_unit: "px²",
        });
    }
    let chosen = select_calibration(CalibrationRequest {
        pixel_spacing,
        imager_spacing,
        estimated_radiographic_magnification_factor: factor,
        ultrasound_delta: None,
        manual: None,
    })
    .map_err(|_| PreviewError::Calibration)?;
    match chosen.source {
        CalibrationSource::PixelSpacing | CalibrationSource::ImagerSpacing => Ok(Spacing {
            source: chosen.source.name(),
            mm: Some(chosen.spacing),
            length_unit: "mm",
            area_unit: "mm²",
        }),
        CalibrationSource::Detector => Ok(detector(chosen.spacing)),
        CalibrationSource::Ultrasound | CalibrationSource::Manual => Err(PreviewError::Calibration),
    }
}

/// Detector-plane spacing, not corrected for magnification.
fn detector(raw: SpacingMm) -> Spacing {
    Spacing {
        source: CalibrationSource::Detector.name(),
        mm: Some(raw),
        length_unit: "mm at the detector",
        area_unit: "mm² at the detector",
    }
}

/// Decode one frame and measure one shape on it.
///
/// This is the composition the `/measure` route runs on a frame it does not
/// hold yet: the same decode as `preview_frame`, then the same measurement
/// of the held frame.
///
/// # Errors
///
/// Returns [`PreviewError`] when the file or the frame cannot be read, the
/// spacing cannot be used, the shape is degenerate, crosses itself or is too
/// large, or a sample has no modality value. A refusal returns no number.
pub fn measure_frame(
    bytes: &[u8],
    frame: u32,
    shape: MeasureShape,
    points: &[ImagePoint],
) -> Result<String, PreviewError> {
    let mut native = Vec::new();
    let mut samples = Vec::new();
    let held = decode_held(
        bytes,
        frame,
        &mut native,
        &mut samples,
        &mut |_| {},
        &mut |_, _| Vec::new(),
    )?;
    measure_json(&held, frame, shape, points)
}

/// One measurement of one held frame, as one JSON object.
///
/// # Errors
///
/// In order: [`PreviewError::Degenerate`] for a wrong point count, the
/// held calibration refusal, then [`PreviewError::Calibration`] for a
/// present spacing that cannot be used. A line shape is then
/// [`PreviewError::Degenerate`] for a zero-length angle arm or Cobb line. A
/// region is [`PreviewError::Degenerate`] for a zero radius or no sample in
/// the image, [`PreviewError::TooLarge`] past the sample caps,
/// [`PreviewError::SelfIntersecting`] for a crossing freeform, then the held
/// value refusal, and [`PreviewError::Degenerate`] when every sample is
/// padding. [`PreviewError::Point`] when a coordinate is too large to measure.
pub(crate) fn measure_json(
    held: &HeldFrame,
    frame: u32,
    shape: MeasureShape,
    points: &[ImagePoint],
) -> Result<String, PreviewError> {
    measure_json_with_scratch(
        held,
        frame,
        shape,
        points,
        &mut crate::colour::ColourScratch::default(),
        None,
    )
}

pub(crate) fn measure_json_with_scratch(
    held: &HeldFrame,
    frame: u32,
    shape: MeasureShape,
    points: &[ImagePoint],
    scratch: &mut crate::colour::ColourScratch,
    statistics: Option<&StatisticsRequest<'_>>,
) -> Result<String, PreviewError> {
    if !shape.accepts(points.len()) {
        return Err(PreviewError::Degenerate);
    }
    let inputs = held.calibration.as_ref().map_err(|error| *error)?;
    let spacing = choose_spacing(inputs)?;
    // The half-pixel shift, once. Every later point is an index point.
    let index: Vec<Pt<Index>> = points.iter().map(|point| point.to_index()).collect();
    let mut out = String::from("{");
    push_field(&mut out, "shape", shape.token(), true);
    out.push_str(",\"frame\":");
    out.push_str(&frame.to_string());
    out.push_str(",\"calibration\":{");
    push_field(&mut out, "source", spacing.source, true);
    if let Some(mm) = spacing.mm {
        push_number(&mut out, "row_mm", mm.row);
        push_number(&mut out, "column_mm", mm.column);
    }
    out.push('}');
    match shape {
        MeasureShape::Length
        | MeasureShape::Angle
        | MeasureShape::Cobb
        | MeasureShape::Bidirectional => {
            let lines = match spacing.mm {
                Some(mm) => line_numbers(shape, &millimetres(&index, mm))?,
                None => line_numbers(shape, &index)?,
            };
            push_lines(&mut out, &lines, &spacing);
        }
        MeasureShape::Circle => {
            // P1-AC1. The radius is the world circle on the millimetre
            // points, or the index circle when the frame is uncalibrated.
            // The walk is the index-space ellipse whose radii are the
            // millimetre radius divided by the spacing per axis,
            // `rx = radius_mm / column_mm` and `ry = radius_mm / row_mm`,
            // so a world circle on the "0.5\1.0" fixture is the 3 by 6
            // index ellipse and not a pixel circle.
            let centre = index.first().copied().ok_or(PreviewError::Degenerate)?;
            let rim = index.get(1).copied().ok_or(PreviewError::Degenerate)?;
            let measured = match spacing.mm {
                Some(mm) => circle(
                    Pt::<World>::new(centre.x * mm.column, centre.y * mm.row, 0.0),
                    Pt::<World>::new(rim.x * mm.column, rim.y * mm.row, 0.0),
                )
                .map_err(geom)?,
                None => circle(centre, rim).map_err(geom)?,
            };
            let (rx, ry) = match spacing.mm {
                Some(mm) => (measured.radius / mm.column, measured.radius / mm.row),
                None => (measured.radius, measured.radius),
            };
            let region = RegionShape::Ellipse {
                center: Pt::new(centre.x, centre.y, 0.0),
                rx,
                ry,
            };
            let stats = if let Some(recipe) = crate::colour::recipe(held)? {
                RegionResult::Colour(colour_statistics(
                    held,
                    recipe,
                    &region,
                    measured.area,
                    scratch,
                )?)
            } else {
                RegionResult::Monochrome(region_statistics(
                    held,
                    &region,
                    measured.area,
                    statistics,
                )?)
            };
            // The reference's order, `CircleROITool.js` 668 to 690: the
            // radius line then the area line before the statistics.
            push_measure(
                &mut out,
                "radius",
                measured.radius,
                spacing.length_unit,
                &format!("{:.1} {}", measured.radius, spacing.length_unit),
            );
            push_measure(
                &mut out,
                "area",
                measured.area,
                spacing.area_unit,
                &format!("{:.2} {}", measured.area, spacing.area_unit),
            );
            match stats {
                RegionResult::Monochrome(stats) => push_stats(&mut out, &stats),
                RegionResult::Colour(stats) => push_colour_stats(&mut out, &stats),
            };
            // The page draws this index-space ellipse, in page pixels.
            push_draw_ellipse(&mut out, centre, rx, ry);
        }
        MeasureShape::Height => {
            // P1-AC2. The row coordinate rides the `z` slot, F-073's
            // height rule, so the value is the row span and not the
            // distance. The reference answers 0 for a vertical height on
            // an axial image, `HeightTool.js` 329 to 335; that divergence
            // is named in the plan's AC2 and divergence list.
            let rows = match spacing.mm {
                Some(mm) => height(
                    Pt::<World>::new(
                        0.0,
                        0.0,
                        index.first().copied().ok_or(PreviewError::Degenerate)?.y * mm.row,
                    ),
                    Pt::<World>::new(
                        0.0,
                        0.0,
                        index.get(1).copied().ok_or(PreviewError::Degenerate)?.y * mm.row,
                    ),
                )
                .map_err(geom)?,
                None => height(
                    Pt::<World>::new(
                        0.0,
                        0.0,
                        index.first().copied().ok_or(PreviewError::Degenerate)?.y,
                    ),
                    Pt::<World>::new(
                        0.0,
                        0.0,
                        index.get(1).copied().ok_or(PreviewError::Degenerate)?.y,
                    ),
                )
                .map_err(geom)?,
            };
            push_measure(
                &mut out,
                "height",
                rows,
                spacing.length_unit,
                &format!("{rows:.1} {}", spacing.length_unit),
            );
        }
        MeasureShape::Spline => {
            // The route refuses here: the spline's evaluated ring needs
            // the body's type token, so the spline body runs through
            // `spline_json_with_scratch`, which the route dispatches on
            // the shape before this composition.
            return Err(PreviewError::Degenerate);
        }
        MeasureShape::Livewire => {
            // The livewire body carries the window, D2, so the route
            // dispatches it to `livewire_json_with_scratch` before this
            // composition.
            return Err(PreviewError::Degenerate);
        }
        MeasureShape::Rectangle | MeasureShape::Ellipse | MeasureShape::Freeform => {
            let area = match spacing.mm {
                Some(mm) => shape_area(shape, &millimetres(&index, mm))?,
                None => shape_area(shape, &index)?,
            };
            let region = region_of(shape, &index)?;
            let stats = if let Some(recipe) = crate::colour::recipe(held)? {
                RegionResult::Colour(colour_statistics(held, recipe, &region, area, scratch)?)
            } else {
                RegionResult::Monochrome(region_statistics(held, &region, area, statistics)?)
            };
            push_measure(
                &mut out,
                "area",
                area,
                spacing.area_unit,
                &format!("{area:.2} {}", spacing.area_unit),
            );
            match stats {
                RegionResult::Monochrome(stats) => push_stats(&mut out, &stats),
                RegionResult::Colour(stats) => push_colour_stats(&mut out, &stats),
            };
        }
    }
    out.push('}');
    Ok(out)
}

/// A region window's extrema and included pixel-centre count.
///
/// Monochrome extrema are modality values with padding excluded. Colour
/// extrema are luminance over the colour recipe's display RGB, with every
/// contained centre included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegionExtent {
    /// Least included modality value or colour luminance.
    pub min: f32,
    /// Greatest included modality value or colour luminance.
    pub max: f32,
    /// Included pixel centres, excluding padding only for monochrome.
    pub count: u32,
}

/// Decode one frame and walk a region window rectangle on it.
///
/// # Errors
///
/// The refusals of `decode_held`, then those of `region_extent`.
pub fn region_extent_frame(
    bytes: &[u8],
    frame: u32,
    rect: [f64; 4],
) -> Result<RegionExtent, PreviewError> {
    let mut native = Vec::new();
    let mut samples = Vec::new();
    let held = decode_held(
        bytes,
        frame,
        &mut native,
        &mut samples,
        &mut |_| {},
        &mut |_, _| Vec::new(),
    )?;
    region_extent(&held, rect)
}

/// The region window's extent on one held frame.
///
/// `rect` is two opposite corners `x0, y0, x1, y1` in page image pixels.
/// The walk is the one [`measure_json`] uses for a rectangle: a sample is
/// inside when its centre is in the closed rectangle after the corners are
/// sorted, and the size cap applies. No spacing is read, so an image the
/// length tool refuses still has a region window. On a colour frame the
/// extremes are per-pixel luminance, the colour arm [`colour_extent`]. On a
/// monochrome frame they are the stage 1 modality values, padding left out.
///
/// # Errors
///
/// [`PreviewError::Region`] when no pixel centre is inside, or, on a
/// monochrome frame, when every one inside is padding. Otherwise the walk's
/// own refusals: [`PreviewError::TooLarge`] past the cap, the colour
/// recipe's refusal, the held value refusal, and [`PreviewError::Point`]
/// when a coordinate is too large.
pub(crate) fn region_extent(
    held: &HeldFrame,
    rect: [f64; 4],
) -> Result<RegionExtent, PreviewError> {
    let [x0, y0, x1, y1] = rect;
    let region = RegionShape::Rectangle {
        corner: ImagePoint { x: x0, y: y0 }.to_index(),
        opposite: ImagePoint { x: x1, y: y1 }.to_index(),
    };
    if let Some(recipe) = crate::colour::recipe(held)? {
        return colour_extent(held, recipe, &region);
    }
    let nothing = |error: PreviewError| match error {
        PreviewError::Degenerate => PreviewError::Region,
        other => other,
    };
    let walked = region_samples(held, &region).map_err(nothing)?;
    // `roi_statistics` owns the extremes for both callers. A window has no
    // area, and 0 is a finite one the statistic carries without reading.
    let stats = roi_statistics(&walked.samples, 0.0).map_err(|error| match error {
        GeomError::Degenerate => PreviewError::Region,
        GeomError::Frame => PreviewError::Attribute,
    })?;
    Ok(RegionExtent {
        // Each extreme is one sample widened from `f32`, so narrowing is exact.
        min: f32_from_f64(stats.min),
        max: f32_from_f64(stats.max),
        count: stats.count,
    })
}

/// The colour arm of the region window: the least and greatest per-pixel
/// luminance of the recipe's stage 4 display RGB over the rectangle.
///
/// Cornerstone 5.8.2's region tool converts every pixel of the rectangle to
/// one luminance with the Rec. 709 weights `0.2126 r + 0.7152 g +
/// 0.0722 b` and windows the luminance extremes, the behaviour of its CPU
/// load path, which the approved plan transcribes and adopts. The page
/// never holds pixels, so the values converted here are the stage 4 display
/// RGB the colour recipe maps, the same domain the D-29 colour window
/// applies. No window and no modality transform enter the fold. This is
/// the project's D-29 colour policy over the colour recipe's output, not
/// a change to PS3.3 C.11's modality, VOI and colour stage order.
///
/// The walk is the one [`colour_statistics`] uses: whole-row bands through
/// `map_band`, one containment decision per pixel centre, the pixel's
/// offset in its band `(row - first) * width + column`, the bounds and caps
/// from the same `checked_region` the monochrome arm shares. The local
/// `ColourScratch` is the allocation the approved plan declares for this
/// arm, not a render-loop allocation.
fn colour_extent(
    held: &HeldFrame,
    recipe: &crate::colour::ColourRecipe,
    region: &RegionShape<'_>,
) -> Result<RegionExtent, PreviewError> {
    let nothing = |error: PreviewError| match error {
        PreviewError::Degenerate => PreviewError::Region,
        other => other,
    };
    let bounds = checked_region(held, region).map_err(nothing)?;
    let scratch = &mut crate::colour::ColourScratch::default();
    let step = crate::colour::rows_per_band(held.width)?;
    let width = usize::try_from(held.width).map_err(|_| PreviewError::TooLarge)?;
    let mut least = f64::INFINITY;
    let mut greatest = f64::NEG_INFINITY;
    let mut count = 0_u32;
    let mut first = bounds.first_row;
    while first <= bounds.last_row {
        let rows = step.min(bounds.last_row - first + 1);
        crate::colour::map_band(held, recipe, first, rows, scratch)?;
        for row in first..first + rows {
            for column in bounds.first_column..=bounds.last_column {
                if !region_contains(region, column, row).map_err(geom)? {
                    continue;
                }
                let offset = usize::try_from(row - first)
                    .ok()
                    .and_then(|n| n.checked_mul(width))
                    .and_then(|n| n.checked_add(usize::try_from(column).ok()?))
                    .ok_or(PreviewError::Point)?;
                let rgb = scratch.rgb.get(offset).ok_or(PreviewError::Point)?;
                // The plan's N2 fold: `f64::from` of each f32 stage 4
                // channel times the f64 coefficient, running extremes in
                // f64.
                let luminance = f64::from(rgb.r) * 0.2126
                    + f64::from(rgb.g) * 0.7152
                    + f64::from(rgb.b) * 0.0722;
                least = least.min(luminance);
                greatest = greatest.max(luminance);
                count += 1;
            }
        }
        first += rows;
    }
    if count == 0 {
        return Err(PreviewError::Region);
    }
    Ok(RegionExtent {
        // An extreme of a computed sum is itself a computed sum, so no
        // exactness is claimed for the narrowing, N2.
        min: f32_from_f64(least),
        max: f32_from_f64(greatest),
        count,
    })
}

/// `{"min":..,"max":..,"count":..}`. `Display` for `f32` is the shortest
/// text that reads back as the same value, and it never uses an exponent.
pub(crate) fn region_json(extent: RegionExtent) -> String {
    format!(
        "{{\"min\":{},\"max\":{},\"count\":{}}}",
        extent.min, extent.max, extent.count
    )
}

/// Why a histogram answers no graph.
///
/// The walk's own refusal keeps its own code and sentence through
/// `error_reply`. The colour and padding refusals are the histogram's own:
/// the route parsed the form, so the route picks each sentence, and the
/// refusal type stays form-free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistogramRefusal {
    /// The walk refused. Its own code and sentence stand.
    Walk(PreviewError),
    /// A colour frame has no modality histogram. Code `histogram-colour`.
    Colour,
    /// Every sample is padding. Code `histogram`, sentence per form.
    Padding,
}

/// Which histogram a request asks for.
///
/// The form decides the reply's `shape` field and the walk's region. The
/// route parsed it, so [`HistogramRefusal::Padding`] carries none.
pub(crate) enum HistogramForm<'a> {
    /// The whole frame, the index rectangle `(0, 0)` to `(w - 1, h - 1)`.
    Image,
    /// One selected region mark, in the page's image-pixel points.
    Region(MeasureShape, &'a [ImagePoint]),
}

/// The decode both histogram compositions run, the one `measure_frame` runs.
fn decode_for_histogram(bytes: &[u8], frame: u32) -> Result<HeldFrame, HistogramRefusal> {
    let mut native = Vec::new();
    let mut samples = Vec::new();
    decode_held(
        bytes,
        frame,
        &mut native,
        &mut samples,
        &mut |_| {},
        &mut |_, _| Vec::new(),
    )
    .map_err(HistogramRefusal::Walk)
}

/// Decode one frame and return its whole-image histogram as one JSON object.
///
/// # Errors
///
/// [`HistogramRefusal::Walk`] when the file or the frame cannot be read or
/// the walk refuses, [`HistogramRefusal::Colour`] on a colour frame, and
/// [`HistogramRefusal::Padding`] when every sample of the frame is a padding
/// value.
pub fn histogram_frame(bytes: &[u8], frame: u32) -> Result<String, HistogramRefusal> {
    let held = decode_for_histogram(bytes, frame)?;
    histogram_json(&held, frame, HistogramForm::Image, None)
}

/// Decode one frame and return one region mark's histogram as one JSON
/// object.
///
/// # Errors
///
/// [`HistogramRefusal::Walk`] when the file or the frame cannot be read, the
/// shape is degenerate or crosses itself, or the walk refuses past its caps,
/// [`HistogramRefusal::Colour`] on a colour frame, and
/// [`HistogramRefusal::Padding`] when every sample of the region is a
/// padding value.
pub fn histogram_region_frame(
    bytes: &[u8],
    frame: u32,
    shape: MeasureShape,
    points: &[ImagePoint],
) -> Result<String, HistogramRefusal> {
    let held = decode_for_histogram(bytes, frame)?;
    histogram_json(&held, frame, HistogramForm::Region(shape, points), None)
}

/// One histogram of one held frame, as one JSON object.
///
/// The order is the design plan's: the colour check first, through
/// [`crate::colour::recipe`], then the walk, then the padding decision on
/// `samples.is_empty()`, then [`histogram`] into a 256-slot buffer, then the
/// serialization. The image form walks the index rectangle `(0, 0)` to
/// `(w - 1, h - 1)`, built directly in index space with no half-pixel shift,
/// so the padding rule, the caps and the colour refusal are the walk's own
/// and exist once. The region form applies the half-pixel shift through
/// [`ImagePoint::to_index`] exactly as `/measure` does, so the histogram and
/// the statistics share one shape rule and one sample rule.
///
/// # Errors
///
/// [`HistogramRefusal::Walk`] for the walk's own refusals, including the
/// zero-radius ellipse the library refuses through `radii()`,
/// [`HistogramRefusal::Colour`] on a colour frame, and
/// [`HistogramRefusal::Padding`] when every sample of the frame or the
/// region is a padding value.
pub(crate) fn histogram_json(
    held: &HeldFrame,
    frame: u32,
    form: HistogramForm<'_>,
    statistics: Option<&StatisticsRequest<'_>>,
) -> Result<String, HistogramRefusal> {
    // A colour frame has no modality-value domain: D-23 and D-29 record that
    // a three-sample frame never enters stages 1 to 3 because PS3.3 C.11's
    // chain does not apply to it, so the histogram refuses with its own code,
    // independent of `region_extent`'s refusal.
    if crate::colour::recipe(held)
        .map_err(HistogramRefusal::Walk)?
        .is_some()
    {
        return Err(HistogramRefusal::Colour);
    }
    let index: Vec<Pt<Index>>;
    let region = match &form {
        HistogramForm::Image => RegionShape::Rectangle {
            corner: Pt::new(0.0, 0.0, 0.0),
            opposite: Pt::new(
                f64::from(held.width.saturating_sub(1)),
                f64::from(held.height.saturating_sub(1)),
                0.0,
            ),
        },
        HistogramForm::Region(shape, points) => {
            if !shape.accepts(points.len()) {
                return Err(HistogramRefusal::Walk(PreviewError::Degenerate));
            }
            index = points.iter().map(|point| point.to_index()).collect();
            region_of(*shape, &index).map_err(HistogramRefusal::Walk)?
        }
    };
    let walked = region_samples(held, &region).map_err(HistogramRefusal::Walk)?;
    if walked.samples.is_empty() {
        return Err(HistogramRefusal::Padding);
    }
    let mut counts = [0_u32; 256];
    let range = match statistics.and_then(|request| request.frequencies(&walked.samples)) {
        Some(frequencies) => {
            if let Some(request) = statistics {
                request.used_gpu();
            }
            frequencies.histogram(&mut counts)
        }
        None => histogram(&walked.samples, &mut counts)
            .map_err(|error| HistogramRefusal::Walk(geom(error)))?,
    };
    let facts = held
        .value
        .as_ref()
        .map_err(|error| HistogramRefusal::Walk(*error))?;
    let shape_word = match &form {
        HistogramForm::Image => "image",
        HistogramForm::Region(shape, _) => shape.token(),
    };
    let count = u32::try_from(walked.samples.len()).unwrap_or(u32::MAX);
    // Each extreme is one sample widened from `f32`, so narrowing is exact.
    let min = f32_from_f64(range.min);
    let max = f32_from_f64(range.max);
    let mut text = format!(
        "{}, min {min}, max {max}, bin {}, {count} values",
        facts.unit(),
        range.width
    );
    if walked.padding_excluded != 0 {
        text.push_str(&format!(", {} padding excluded", walked.padding_excluded));
    }
    let mut out = String::from("{");
    push_field(&mut out, "shape", shape_word, true);
    out.push_str(",\"frame\":");
    out.push_str(&frame.to_string());
    out.push_str(",\"bins\":256,\"counts\":[");
    for (at, value) in counts.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        out.push_str(&value.to_string());
    }
    out.push_str("],\"min\":");
    out.push_str(&min.to_string());
    out.push_str(",\"max\":");
    out.push_str(&max.to_string());
    out.push_str(",\"width\":");
    out.push_str(&range.width.to_string());
    push_field(&mut out, "unit", facts.unit(), false);
    out.push_str(",\"count\":");
    out.push_str(&count.to_string());
    out.push_str(",\"padding_excluded\":");
    out.push_str(&walked.padding_excluded.to_string());
    out.push_str(",\"text\":");
    json_string(&mut out, &text);
    out.push('}');
    Ok(out)
}

/// Plane-local millimetre points, `(c * column_mm, r * row_mm, 0)`.
///
/// This is not LPS. By PS3.3 C.7.6.2.1.1, for orthonormal row and column
/// directions, the plane scaled this way is a rigid motion away from LPS,
/// so a distance, an angle or an area between these points is the patient one.
fn millimetres(index: &[Pt<Index>], mm: SpacingMm) -> Vec<Pt<World>> {
    index
        .iter()
        .map(|point| Pt::new(point.x * mm.column, point.y * mm.row, 0.0))
        .collect()
}

/// The numbers of a line shape, in the units of `S`.
enum LineNumbers {
    /// One length.
    Length(f64),
    /// One angle in radians.
    Angle(f64),
    /// The longer and the shorter of two lengths.
    Bidirectional { length: f64, width: f64 },
}

fn line_numbers<S>(shape: MeasureShape, points: &[Pt<S>]) -> Result<LineNumbers, PreviewError> {
    let at = |index: usize| points.get(index).copied().ok_or(PreviewError::Degenerate);
    Ok(match shape {
        MeasureShape::Length => LineNumbers::Length(length(points).map_err(geom)?),
        MeasureShape::Angle => LineNumbers::Angle(angle_at(at(0)?, at(1)?, at(2)?).map_err(geom)?),
        MeasureShape::Cobb => {
            LineNumbers::Angle(cobb(at(0)?, at(1)?, at(2)?, at(3)?).map_err(geom)?)
        }
        MeasureShape::Bidirectional => {
            let pair = bidirectional(at(0)?, at(1)?, at(2)?, at(3)?).map_err(geom)?;
            LineNumbers::Bidirectional {
                length: pair.length,
                width: pair.width,
            }
        }
        MeasureShape::Rectangle | MeasureShape::Ellipse | MeasureShape::Freeform => {
            return Err(PreviewError::Degenerate);
        }
        // The four F-263 phase 1 shapes answer no line number. Circle,
        // spline and livewire are regions; the height rides its own arm.
        MeasureShape::Circle
        | MeasureShape::Height
        | MeasureShape::Spline
        | MeasureShape::Livewire => {
            return Err(PreviewError::Degenerate);
        }
    })
}

fn push_lines(out: &mut String, lines: &LineNumbers, spacing: &Spacing) {
    let unit = spacing.length_unit;
    match *lines {
        LineNumbers::Length(value) => {
            push_measure(out, "length", value, unit, &format!("{value:.1} {unit}"));
        }
        LineNumbers::Angle(radians) => {
            let degrees = radians.to_degrees();
            let text = if spacing.mm.is_some() {
                format!("{degrees:.1}°")
            } else {
                format!("{degrees:.1}°, square pixels assumed")
            };
            push_measure(out, "angle", degrees, "°", &text);
        }
        LineNumbers::Bidirectional { length, width } => {
            push_measure(out, "length", length, unit, &format!("{length:.1} {unit}"));
            push_measure(out, "width", width, unit, &format!("{width:.1} {unit}"));
        }
    }
}

/// The area of the drawn shape, from the `ocelli-geom` area of that shape.
fn shape_area<S>(shape: MeasureShape, points: &[Pt<S>]) -> Result<f64, PreviewError> {
    let at = |index: usize| points.get(index).copied().ok_or(PreviewError::Degenerate);
    match shape {
        MeasureShape::Rectangle => Ok(rectangle(at(0)?, at(1)?).map_err(geom)?.area),
        MeasureShape::Ellipse => {
            let (a, b) = (at(0)?, at(1)?);
            ellipse((b.x - a.x) / 2.0, (b.y - a.y) / 2.0).map_err(geom)
        }
        MeasureShape::Freeform => polygon_area(points).map_err(geom),
        MeasureShape::Length
        | MeasureShape::Angle
        | MeasureShape::Cobb
        | MeasureShape::Bidirectional => Err(PreviewError::Degenerate),
        // The circle's area is `PI * r^2` on the world radius, the
        // spline's and livewire's the evaluated ring's shoelace, each
        // answered in its own arm before this helper.
        MeasureShape::Circle
        | MeasureShape::Height
        | MeasureShape::Spline
        | MeasureShape::Livewire => Err(PreviewError::Degenerate),
    }
}

/// The inclusion shape on index points.
fn region_of(shape: MeasureShape, index: &[Pt<Index>]) -> Result<RegionShape<'_>, PreviewError> {
    let at = |at: usize| index.get(at).copied().ok_or(PreviewError::Degenerate);
    match shape {
        MeasureShape::Rectangle => Ok(RegionShape::Rectangle {
            corner: at(0)?,
            opposite: at(1)?,
        }),
        MeasureShape::Ellipse => {
            let (a, b) = (at(0)?, at(1)?);
            Ok(RegionShape::Ellipse {
                center: Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, 0.0),
                rx: (b.x - a.x) / 2.0,
                ry: (b.y - a.y) / 2.0,
            })
        }
        MeasureShape::Freeform => Ok(RegionShape::Polygon { points: index }),
        MeasureShape::Length
        | MeasureShape::Angle
        | MeasureShape::Cobb
        | MeasureShape::Bidirectional => Err(PreviewError::Degenerate),
        // The circle builds its index-space ellipse in its own arm, and
        // the spline and livewire walk their evaluated rings there.
        // None of them joins the histogram's region form, N9.
        MeasureShape::Circle
        | MeasureShape::Height
        | MeasureShape::Spline
        | MeasureShape::Livewire => Err(PreviewError::Degenerate),
    }
}

/// The F-075 summary of a region's non-padding modality values.
struct RegionStats {
    count: u32,
    padding_excluded: u32,
    unit: String,
    mean: f64,
    sd: f64,
    min: f32,
    max: f32,
}

/// The contained non-padding modality values of one region, and how many
/// padding samples were left out.
struct RegionSamples {
    samples: Vec<f64>,
    padding_excluded: u32,
}

/// Walk the clipped bounds once, keep each contained non-padding sample.
///
/// PS3.3 C.7.5.1.1.2: a padding sample is compared in stored space and is
/// not a modality value, so it is excluded and counted. PS3.3 C.11.1: each
/// kept sample is `ModalityTransform::apply` of the stored value, the held
/// frame's stage 1, widened from `f32` to `f64` without loss. Both the
/// region statistics and the region window read their samples here.
fn region_samples(
    held: &HeldFrame,
    region: &RegionShape<'_>,
) -> Result<RegionSamples, PreviewError> {
    let bounds = checked_region(held, region)?;
    let box_samples = u64::from(bounds.last_column - bounds.first_column + 1)
        * u64::from(bounds.last_row - bounds.first_row + 1);
    let facts = held.value.as_ref().map_err(|error| *error)?;
    let capacity = usize::try_from(box_samples).map_err(|_| PreviewError::TooLarge)?;
    let mut samples: Vec<f64> = Vec::with_capacity(capacity);
    let mut padding_excluded = 0_u32;
    for row in bounds.first_row..=bounds.last_row {
        for column in bounds.first_column..=bounds.last_column {
            if !region_contains(region, column, row).map_err(geom)? {
                continue;
            }
            let stored = stored_at(held, column, row)?;
            if let Some(range) = facts.padding()
                && range.contains(stored_integer(stored)?)
            {
                padding_excluded = padding_excluded.saturating_add(1);
                continue;
            }
            let value = facts.modality.apply(stored).0;
            if !value.is_finite() {
                return Err(PreviewError::Attribute);
            }
            samples.push(f64::from(value));
        }
    }
    Ok(RegionSamples {
        samples,
        padding_excluded,
    })
}

fn checked_region(held: &HeldFrame, region: &RegionShape<'_>) -> Result<IndexBounds, PreviewError> {
    let Some(bounds) = region_bounds(region, held.width, held.height).map_err(geom)? else {
        return Err(PreviewError::Degenerate);
    };
    let columns = u64::from(bounds.last_column - bounds.first_column) + 1;
    let rows = u64::from(bounds.last_row - bounds.first_row) + 1;
    let box_samples = columns.saturating_mul(rows);
    if box_samples > REGION_SAMPLE_CAP {
        return Err(PreviewError::TooLarge);
    }
    if let RegionShape::Polygon { points } = region {
        let vertices = u64::try_from(points.len()).map_err(|_| PreviewError::TooLarge)?;
        if box_samples.saturating_mul(vertices) > FREEFORM_WORK_CAP {
            return Err(PreviewError::TooLarge);
        }
        // The shoelace area and the even-odd samples disagree on a ring
        // that crosses itself, so it is refused before any sample is read.
        if polygon_crosses_itself(points).map_err(geom)? {
            return Err(PreviewError::SelfIntersecting);
        }
    }
    Ok(bounds)
}

enum RegionResult {
    Monochrome(RegionStats),
    Colour([RegionStats; 3]),
}

fn colour_statistics(
    held: &HeldFrame,
    recipe: &crate::colour::ColourRecipe,
    region: &RegionShape<'_>,
    area: f64,
    scratch: &mut crate::colour::ColourScratch,
) -> Result<[RegionStats; 3], PreviewError> {
    let bounds = checked_region(held, region)?;
    let capacity = usize::try_from(
        u64::from(bounds.last_column - bounds.first_column + 1)
            * u64::from(bounds.last_row - bounds.first_row + 1),
    )
    .map_err(|_| PreviewError::TooLarge)?;
    let mut values: [Vec<f64>; 3] = std::array::from_fn(|_| Vec::new());
    for channel in &mut values {
        channel
            .try_reserve_exact(capacity)
            .map_err(|_| PreviewError::TooLarge)?;
    }
    let step = crate::colour::rows_per_band(held.width)?;
    let mut first = bounds.first_row;
    while first <= bounds.last_row {
        let rows = step.min(bounds.last_row - first + 1);
        crate::colour::map_band(held, recipe, first, rows, scratch)?;
        for row in first..first + rows {
            for column in bounds.first_column..=bounds.last_column {
                // One containment decision supplies all three channel vectors.
                if !region_contains(region, column, row).map_err(geom)? {
                    continue;
                }
                let offset = usize::try_from(row - first)
                    .ok()
                    .and_then(|n| n.checked_mul(usize::try_from(held.width).ok()?))
                    .and_then(|n| n.checked_add(usize::try_from(column).ok()?))
                    .ok_or(PreviewError::Point)?;
                let rgb = scratch.rgb.get(offset).ok_or(PreviewError::Point)?;
                for (channel, value) in values.iter_mut().zip([rgb.r, rgb.g, rgb.b]) {
                    if !value.is_finite() {
                        return Err(PreviewError::Attribute);
                    }
                    channel.push(f64::from(value));
                }
            }
        }
        first += rows;
    }
    let channel = |values: &[f64]| -> Result<RegionStats, PreviewError> {
        let stats = roi_statistics(values, area).map_err(|error| match error {
            GeomError::Degenerate => PreviewError::Degenerate,
            GeomError::Frame => PreviewError::Attribute,
        })?;
        Ok(RegionStats {
            count: stats.count,
            padding_excluded: 0,
            unit: "RGB".to_owned(),
            mean: stats.mean,
            sd: stats.sd,
            min: f32_from_f64(stats.min),
            max: f32_from_f64(stats.max),
        })
    };
    Ok([
        channel(&values[0])?,
        channel(&values[1])?,
        channel(&values[2])?,
    ])
}

fn push_colour_stats(out: &mut String, channels: &[RegionStats; 3]) {
    out.push_str(&format!(
        ",\"stats\":{{\"count\":{},\"padding_excluded\":0,\"unit\":\"RGB\",\"channels\":{{",
        channels[0].count
    ));
    let mut text = Vec::with_capacity(3);
    for (at, (name, stats)) in ["r", "g", "b"].into_iter().zip(channels).enumerate() {
        if at > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "\"{name}\":{{\"count\":{},\"mean\":{},\"sd\":{},\"min\":{},\"max\":{}}}",
            stats.count, stats.mean, stats.sd, stats.min, stats.max
        ));
        text.push(format!(
            "{} mean {:.1}, SD {:.1}, min {}, max {}",
            name.to_ascii_uppercase(),
            stats.mean,
            stats.sd,
            stats.min,
            stats.max
        ));
    }
    out.push_str("},\"text\":");
    json_string(out, &text.join(", "));
    out.push('}');
}

/// The F-075 statistics of [`region_samples`].
fn region_statistics(
    held: &HeldFrame,
    region: &RegionShape<'_>,
    area: f64,
    statistics: Option<&StatisticsRequest<'_>>,
) -> Result<RegionStats, PreviewError> {
    let walked = region_samples(held, region)?;
    let facts = held.value.as_ref().map_err(|error| *error)?;
    let accelerated = statistics
        .filter(|_| area.is_finite())
        .and_then(|service| service.frequencies(&walked.samples))
        .and_then(|frequencies| frequencies.roi(area));
    let stats = match accelerated {
        Some(stats) => {
            if let Some(request) = statistics {
                request.used_gpu();
            }
            stats
        }
        None => roi_statistics(&walked.samples, area).map_err(|error| match error {
            GeomError::Degenerate => PreviewError::Degenerate,
            GeomError::Frame => PreviewError::Attribute,
        })?,
    };
    Ok(RegionStats {
        count: stats.count,
        padding_excluded: walked.padding_excluded,
        unit: facts.unit().to_owned(),
        mean: stats.mean,
        sd: stats.sd,
        // Each extreme is one sample widened from `f32`, so narrowing is exact.
        min: f32_from_f64(stats.min),
        max: f32_from_f64(stats.max),
    })
}

fn push_stats(out: &mut String, stats: &RegionStats) {
    let unit = stats.unit.as_str();
    out.push_str(",\"stats\":{\"count\":");
    out.push_str(&stats.count.to_string());
    out.push_str(",\"padding_excluded\":");
    out.push_str(&stats.padding_excluded.to_string());
    push_field(out, "unit", unit, false);
    push_number(out, "mean", stats.mean);
    push_number(out, "sd", stats.sd);
    // Rust's `Display` for `f32` is the shortest text that reads back as
    // the same value, and it never uses an exponent.
    out.push_str(",\"min\":");
    out.push_str(&stats.min.to_string());
    out.push_str(",\"max\":");
    out.push_str(&stats.max.to_string());
    let text = format!(
        "mean {mean:.1} {unit}, SD {sd:.1} {unit}, min {min} {unit}, max {max} {unit}",
        mean = stats.mean,
        sd = stats.sd,
        min = stats.min,
        max = stats.max,
    );
    out.push_str(",\"text\":");
    json_string(out, &text);
    out.push('}');
}

/// `,"name":{"value":..,"unit":..,"text":..}`.
fn push_measure(out: &mut String, name: &str, value: f64, unit: &str, text: &str) {
    out.push_str(",\"");
    out.push_str(name);
    out.push_str("\":{\"value\":");
    out.push_str(&value.to_string());
    push_field(out, "unit", unit, false);
    push_field(out, "text", text, false);
    out.push('}');
}

/// `,"name":value` for a finite `f64`. `Display` never uses an exponent.
fn push_number(out: &mut String, name: &str, value: f64) {
    out.push_str(",\"");
    out.push_str(name);
    out.push_str("\":");
    out.push_str(&value.to_string());
}

/// The pixel cell a page point falls on, the `/value` convention: the
/// floor, with the trailing edge on the last cell, `value.rs` 394 to 407.
fn page_cell(coordinate: f64, extent: u32) -> Option<u32> {
    if !coordinate.is_finite() || coordinate < 0.0 || coordinate > f64::from(extent) {
        return None;
    }
    // The floor is a whole number no larger than `extent`, which is at
    // most 65535, so widening to `f32` is exact.
    let whole = exact_f32_integer(f32_from_f64(coordinate.floor())).ok()?;
    if whole.negative {
        return None;
    }
    let index = u32::try_from(whole.magnitude).ok()?;
    if index == extent {
        return extent.checked_sub(1);
    }
    Some(index)
}

/// `,"draw":{"kind":"ellipse","cx":..,"cy":..,"rx":..,"ry":..}` in page
/// pixels, the index-space ellipse shifted out by the half pixel the
/// page's image coordinates carry, `ImagePoint::from_index`.
fn push_draw_ellipse(out: &mut String, centre: Pt<Index>, rx: f64, ry: f64) {
    let page = crate::value::ImagePoint::from_index(centre);
    out.push_str(",\"draw\":{\"kind\":\"ellipse\",\"cx\":");
    out.push_str(&page.x.to_string());
    out.push_str(",\"cy\":");
    out.push_str(&page.y.to_string());
    push_number(out, "rx", rx);
    push_number(out, "ry", ry);
    out.push('}');
}

/// `,"ring":[x0,y0,x1,y1,...]` in page pixels, the flat point array the
/// page draws and saves.
fn push_ring(out: &mut String, name: &str, ring: &[Pt<Index>]) {
    out.push_str(",\"");
    out.push_str(name);
    out.push_str("\":[");
    for (at, point) in ring.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        let page = crate::value::ImagePoint::from_index(*point);
        out.push_str(&page.x.to_string());
        out.push(',');
        out.push_str(&page.y.to_string());
    }
    out.push(']');
}

/// The spline type a request body's first token names, the page's picker
/// values. `cardinal` is scale 0.5, the reference default, and
/// `cardinal:<number>` sets the scale.
fn spline_kind(token: &str) -> Option<SplineType> {
    if token == "catmullrom" {
        return Some(SplineType::CatmullRom);
    }
    if token == "linear" {
        return Some(SplineType::Linear);
    }
    if token == "bspline" {
        return Some(SplineType::BSpline);
    }
    if token == "cardinal" {
        return Some(SplineType::Cardinal(0.5));
    }
    let scale = token.strip_prefix("cardinal:")?;
    let value = scale
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())?;
    Some(SplineType::Cardinal(value))
}

/// The tokens of one point list body, finite `x,y` pairs separated by one
/// space, the same grammar `parse_measure_points` reads.
fn parse_point_tokens<'a>(tokens: impl Iterator<Item = &'a str>) -> Option<Vec<ImagePoint>> {
    let mut points = Vec::new();
    for token in tokens {
        if points.len() == FREEFORM_POINT_CAP {
            return None;
        }
        let (x, y) = token.split_once(',')?;
        let x = x.parse::<f64>().ok().filter(|value| value.is_finite())?;
        let y = y.parse::<f64>().ok().filter(|value| value.is_finite())?;
        points.push(ImagePoint { x, y });
    }
    Some(points)
}

/// The parsed spline request body: the type token, then the control points.
#[derive(Debug, Clone, PartialEq)]
pub struct SplineBody {
    /// The closed ring's spline family.
    pub kind: SplineType,
    /// Three or more control points, in placement order.
    pub points: Vec<ImagePoint>,
}

/// Parse a spline request body, `<type> x,y x,y ...`.
///
/// # Errors
///
/// `None` when the body is empty, not ASCII, names no spline type, or
/// carries no usable point list.
#[must_use]
pub fn parse_spline_body(body: &[u8]) -> Option<SplineBody> {
    if body.is_empty() || !body.is_ascii() {
        return None;
    }
    let text = std::str::from_utf8(body).ok()?;
    let mut tokens = text.split(' ');
    let kind = spline_kind(tokens.next()?)?;
    let points = parse_point_tokens(tokens)?;
    if points.len() < 3 {
        return None;
    }
    Some(SplineBody { kind, points })
}

/// Decode one frame and measure one closed spline ring on it.
///
/// The public composition the fixtures use, the same decode
/// [`measure_frame`] runs and the spline body's own measurement.
///
/// # Errors
///
/// The refusals of the decode, then `spline_json_with_scratch`'s.
pub fn spline_frame(bytes: &[u8], frame: u32, body: &SplineBody) -> Result<String, PreviewError> {
    let mut native = Vec::new();
    let mut samples = Vec::new();
    let held = decode_held(
        bytes,
        frame,
        &mut native,
        &mut samples,
        &mut |_| {},
        &mut |_, _| Vec::new(),
    )?;
    spline_json_with_scratch(
        &held,
        frame,
        body.kind,
        &body.points,
        &mut crate::colour::ColourScratch::default(),
        None,
    )
}

/// One closed spline ring's measurement, as one JSON object.
///
/// The ring is the closed evaluation `closed_spline_ring` answers in
/// `ocelli-geom`: the padded control ring, 21 chords per curve segment,
/// the Linear ring the control polygon itself. The page draws exactly the
/// returned ring and does no spline arithmetic. The area and statistics
/// come from the ring as a polygon, in the millimetre plane when the
/// spacing is calibrated. A ring past the outline cap is refused, and a
/// ring that crosses itself is refused the freeform way.
///
/// # Errors
///
/// [`PreviewError::Degenerate`] for a wrong control point count or a
/// refusal from the evaluation, [`PreviewError::TooLarge`] past the
/// outline cap, the walk's own refusals, then the statistics'.
pub(crate) fn spline_json_with_scratch(
    held: &HeldFrame,
    frame: u32,
    kind: SplineType,
    points: &[ImagePoint],
    scratch: &mut crate::colour::ColourScratch,
    statistics: Option<&StatisticsRequest<'_>>,
) -> Result<String, PreviewError> {
    if !MeasureShape::Spline.accepts(points.len()) {
        return Err(PreviewError::Degenerate);
    }
    let inputs = held.calibration.as_ref().map_err(|error| *error)?;
    let spacing = choose_spacing(inputs)?;
    let index: Vec<Pt<Index>> = points.iter().map(|point| point.to_index()).collect();
    let ring = closed_spline_ring(&index, kind).map_err(geom)?;
    if ring.len() > FREEFORM_POINT_CAP {
        return Err(PreviewError::TooLarge);
    }
    let area = match spacing.mm {
        Some(mm) => polygon_area(&millimetres(&ring, mm)).map_err(geom)?,
        None => polygon_area(&ring).map_err(geom)?,
    };
    let region = RegionShape::Polygon { points: &ring };
    let stats = if let Some(recipe) = crate::colour::recipe(held)? {
        RegionResult::Colour(colour_statistics(held, recipe, &region, area, scratch)?)
    } else {
        RegionResult::Monochrome(region_statistics(held, &region, area, statistics)?)
    };
    let mut out = String::from("{");
    push_field(&mut out, "shape", MeasureShape::Spline.token(), true);
    out.push_str(",\"frame\":");
    out.push_str(&frame.to_string());
    out.push_str(",\"calibration\":{");
    push_field(&mut out, "source", spacing.source, true);
    if let Some(mm) = spacing.mm {
        push_number(&mut out, "row_mm", mm.row);
        push_number(&mut out, "column_mm", mm.column);
    }
    out.push('}');
    push_measure(
        &mut out,
        "area",
        area,
        spacing.area_unit,
        &format!("{area:.2} {}", spacing.area_unit),
    );
    match stats {
        RegionResult::Monochrome(stats) => push_stats(&mut out, &stats),
        RegionResult::Colour(stats) => push_colour_stats(&mut out, &stats),
    };
    push_ring(&mut out, "ring", &ring);
    out.push('}');
    Ok(out)
}

/// The window function a livewire request body names, D2. The pinned
/// `toLowHighRange` answers LINEAR and SAMPLED_SIGMOID from
/// `c - 0.5 -+ (w - 1)/2` and LINEAR_EXACT from `c -+ w/2`, and throws
/// for SIGMOID, so the route refuses SIGMOID before any search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LivewireFunction {
    /// The file's or the viewport's LINEAR window.
    Linear,
    /// The viewport's LINEAR_EXACT window.
    LinearExact,
    /// The viewport's SAMPLED_SIGMOID window.
    SampledSigmoid,
    /// The viewport's SIGMOID window, refused by name.
    Sigmoid,
}

/// The parsed livewire request body, D2: the viewport's window centre,
/// width and function, the mode, and the anchor points.
#[derive(Debug, Clone, PartialEq)]
pub struct LivewireBody {
    /// The window centre the viewport shows.
    pub centre: f64,
    /// The window width the viewport shows.
    pub width: f64,
    /// The window function the viewport shows.
    pub function: LivewireFunction,
    /// `true` when the last point is the unsnapped pointer of one
    /// batched preview request per animation frame, S9.
    pub preview: bool,
    /// The start anchor, then one point per click, then the pointer in
    /// preview mode.
    pub points: Vec<ImagePoint>,
}

/// Parse a livewire request body,
/// `<centre>,<width>,<FUNCTION> <mode> x,y x,y ...`.
///
/// # Errors
///
/// `None` when the body is empty, not ASCII, names no function or mode,
/// or carries fewer than two points.
#[must_use]
pub fn parse_livewire_body(body: &[u8]) -> Option<LivewireBody> {
    if body.is_empty() || !body.is_ascii() {
        return None;
    }
    let text = std::str::from_utf8(body).ok()?;
    let mut tokens = text.split(' ');
    let spec = tokens.next()?;
    let mut parts = spec.split(',');
    let centre = parts
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())?;
    let width = parts
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())?;
    let function = match parts.next()? {
        "LINEAR" => LivewireFunction::Linear,
        "LINEAR_EXACT" => LivewireFunction::LinearExact,
        "SAMPLED_SIGMOID" => LivewireFunction::SampledSigmoid,
        "SIGMOID" => LivewireFunction::Sigmoid,
        _ => return None,
    };
    if parts.next().is_some() {
        return None;
    }
    let preview = match tokens.next()? {
        "preview" => true,
        "path" => false,
        _ => return None,
    };
    let points = parse_point_tokens(tokens)?;
    if points.len() < 2 {
        return None;
    }
    Some(LivewireBody {
        centre,
        width,
        function,
        preview,
        points,
    })
}

/// Why a livewire request answers no measurement, in this route's own
/// vocabulary. The named sentences ride the reply body, the way
/// `error_reply` carries a `PreviewError`'s Display text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LivewireRefusal {
    /// The pinned `toLowHighRange` throws for SIGMOID, so the request is
    /// refused by name before any search, P1-AC17.
    Sigmoid,
    /// The window centre and width give no usable bounds.
    Width,
    /// The padded window is past the 128 MiB cap, refused before any
    /// allocation, D3 and the wrong-implementation column of P1-AC14.
    WindowCap,
    /// The path is past the outline cap, N12, the outline sentence.
    Outline,
    /// The shared preview refusals, carried in the wrapped error's own
    /// vocabulary, so the route's sentence set stays closed.
    Preview(PreviewError),
}

impl From<PreviewError> for LivewireRefusal {
    /// The route's `?` arms carry the shared preview refusals through
    /// the wrapped variant.
    fn from(error: PreviewError) -> Self {
        Self::Preview(error)
    }
}

impl LivewireRefusal {
    /// The stable token for the page.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Sigmoid => "livewire-sigmoid",
            Self::Width => "livewire-window",
            Self::WindowCap => "livewire-window-cap",
            // The route's own point-count code, so the page's outline
            // sentence mapping extends to the livewire, N12.
            Self::Outline => "points",
            // The wrapped error's own token, the shared vocabulary.
            Self::Preview(error) => error.code(),
        }
    }

    /// The sentence a person reads. The wrapped preview error's sentence
    /// is its Display, so no arm is a placeholder, N1.
    #[must_use]
    pub fn sentence(self) -> String {
        match self {
            Self::Sigmoid => {
                "The livewire window function SIGMOID has no window range, so the request is refused before any search. Choose LINEAR, LINEAR_EXACT or SAMPLED_SIGMOID."
                    .to_owned()
            }
            Self::Width => {
                "The livewire window centre and width give no usable range, so the request is refused."
                    .to_owned()
            }
            Self::WindowCap => {
                "This livewire window is larger than the 128 MiB one search keeps, so it is not searched."
                    .to_owned()
            }
            Self::Outline => {
                "This outline has more than 4000 points, so it is not measured."
                    .to_owned()
            }
            // The wrapped error's own sentence, its Display text.
            Self::Preview(error) => error.to_string(),
        }
    }
}

/// The VOI bounds the request's window gives through the HLD 18.2 rules,
/// D2. LINEAR and SAMPLED_SIGMOID take `c - 0.5 -+ (w - 1)/2`, which
/// needs `w >= 1`, and LINEAR_EXACT takes `c -+ w/2`, which needs
/// `w > 0`. Normalising with `c -+ w/2` under LINEAR is the rejected
/// wrong implementation of P1-AC15: it moves the upper bound one unit.
fn voi_bounds(body: &LivewireBody) -> Result<(f64, f64), LivewireRefusal> {
    match body.function {
        LivewireFunction::Sigmoid => Err(LivewireRefusal::Sigmoid),
        LivewireFunction::Linear | LivewireFunction::SampledSigmoid => {
            if body.width < 1.0 {
                return Err(LivewireRefusal::Width);
            }
            let shifted = body.centre - 0.5;
            let half = (body.width - 1.0) / 2.0;
            Ok((shifted - half, shifted + half))
        }
        LivewireFunction::LinearExact => {
            if body.width <= 0.0 {
                return Err(LivewireRefusal::Width);
            }
            Ok((
                body.centre - body.width / 2.0,
                body.centre + body.width / 2.0,
            ))
        }
    }
}

/// The reference's `createInstanceFromRawPixelData` normalisation against
/// the request's window bounds, D2. The zero-span threshold is evaluated
/// before the division, with the lower bound included, P1-AC15: at
/// centre 40 and width 1 the modality values 39, 39.5 and 40 answer 0,
/// 0 and 1.
fn normalise_grey(value: f64, lower: f64, upper: f64) -> f64 {
    if upper.total_cmp(&lower).is_eq() {
        if value <= lower { 0.0 } else { 1.0 }
    } else {
        let share = (value - lower) / (upper - lower);
        // The reference's own clamp((pixel - lower) / (upper - lower),
        // 0, 1), plan 540 and 1359. f64::clamp preserves the exact
        // arithmetic the fixtures pin: the body parse filters the
        // centre and width to finite values and `grey_at` refuses a
        // non-finite modality value, so share is finite here, and for
        // a finite share clamp and the max-min chain answer the same
        // value, 0.0 below the range and 1.0 above, including a -0.0
        // share, which neither form moves. Even a hypothetical NaN
        // share answers NaN from both, the chain by falling through
        // both comparisons and clamp by its contract, and the bounds
        // are the constants 0.0 and 1.0, so the panic case cannot
        // arise. P1-AC15's 239 to 1 and 240 to a clamp is unchanged.
        share.clamp(0.0, 1.0)
    }
}

/// The VOI-normalised grey of one frame pixel.
fn grey_at(
    held: &HeldFrame,
    facts: &crate::value::ValueFacts,
    lower: f64,
    upper: f64,
    column: u32,
    row: u32,
) -> Result<f64, PreviewError> {
    let stored = stored_at(held, column, row)?;
    let value = f64::from(facts.modality.apply(stored).0);
    if !value.is_finite() {
        return Err(PreviewError::Attribute);
    }
    Ok(normalise_grey(value, lower, upper))
}

/// The frame's maximum gradient magnitude, one streaming pass, S2.
///
/// The reference's `_computeGradient` walks the whole frame grey, so
/// `gmax` is the frame's maximum and not the window's. The reference's
/// magnitude at a cell is `hypot(g(x + 1, y) - g(x, y), g(x, y) -
/// g(x, y + 1))`, D1, and its arrays hold it for x < W - 1 and y < H - 1:
/// the right edge arm repeats the backward difference its left
/// neighbour's forward difference holds, the bottom edge arm repeats the
/// row above's, and the stored copies at 179 and 182 to 184 hold those
/// same values, so the edge cells add no new maximum. The route streams
/// the frame row by row with two rows of grey held and evaluates exactly
/// that pairing: the next row is held, not the previous one, and `dy` is
/// `g(x, r) - g(x, r + 1)`. Every pixel counts, padding included,
/// because the reference's scissors read raw pixel data and know no
/// padding rule.
fn frame_gmax(held: &HeldFrame, lower: f64, upper: f64) -> Result<f64, PreviewError> {
    if held.width < 2 || held.height < 2 {
        return Err(PreviewError::Degenerate);
    }
    let facts = held.value.as_ref().map_err(|error| *error)?;
    let width_us = usize::try_from(u64::from(held.width)).map_err(|_| PreviewError::TooLarge)?;
    let mut current = vec![0.0_f64; width_us];
    let mut next = vec![0.0_f64; width_us];
    let mut gmax = 0.0_f64;
    let load = |row: u32, slot: &mut [f64]| -> Result<(), PreviewError> {
        for (column, cell) in slot.iter_mut().enumerate() {
            let column = u32::try_from(column).map_err(|_| PreviewError::TooLarge)?;
            *cell = grey_at(held, facts, lower, upper, column, row)?;
        }
        Ok(())
    };
    load(0, &mut current)?;
    for row in 0_u32..held.height - 1 {
        load(row + 1, &mut next)?;
        for (at, &value) in current.iter().enumerate() {
            let Some(&after) = current.get(at + 1) else {
                continue;
            };
            let Some(&below) = next.get(at) else {
                continue;
            };
            let dx = after - value;
            let dy = value - below;
            let magnitude = (dx * dx + dy * dy).sqrt();
            if magnitude > gmax {
                gmax = magnitude;
            }
        }
        core::mem::swap(&mut current, &mut next);
    }
    if gmax.is_finite() {
        Ok(gmax)
    } else {
        Err(PreviewError::Attribute)
    }
}

/// The pixels of padding the search window grows on every side, D3's
/// 32 columns and rows.
const LIVEWIRE_PAD: u32 = 32;

/// The padded search window of one segment's two anchor cells: the
/// bounding box grown by [`LIVEWIRE_PAD`] on every side and clamped to
/// the frame. The window sits inside the frame, so every search cell is
/// a real frame pixel and the apron reads real grey, S2.
fn segment_window(held: &HeldFrame, start: (u32, u32), goal: (u32, u32)) -> (u32, u32, u32, u32) {
    let min_x = start.0.min(goal.0);
    let max_x = start.0.max(goal.0);
    let min_y = start.1.min(goal.1);
    let max_y = start.1.max(goal.1);
    let x0 = min_x.saturating_sub(LIVEWIRE_PAD);
    let y0 = min_y.saturating_sub(LIVEWIRE_PAD);
    let x1 = max_x.saturating_add(LIVEWIRE_PAD).min(held.width - 1);
    let y1 = max_y.saturating_add(LIVEWIRE_PAD).min(held.height - 1);
    (x0, y0, x1 - x0 + 1, y1 - y0 + 1)
}

/// The D3 cap, the same formula the geom crate checks, evaluated here
/// first so the refusal names the window before any allocation.
fn window_over_cap(width: u32, height: u32) -> bool {
    let cells = u64::from(width) * u64::from(height);
    let Some(search) = cells.checked_mul(62) else {
        return true;
    };
    let Some(padded) = (u64::from(width) + 4).checked_mul(u64::from(height) + 4) else {
        return true;
    };
    let Some(total) = padded
        .checked_sub(cells)
        .and_then(|apron| apron.checked_mul(8))
        .and_then(|apron| search.checked_add(apron))
    else {
        return true;
    };
    total > LIVEWIRE_BYTE_CAP
}

/// The apron-inclusive grey buffer of one window, `(w + 4) * (h + 4)`
/// values row-major. The cells outside the frame carry 0 and are never
/// read, because the frame-edge rules keep every kernel and difference
/// read inside the frame.
fn window_grey(
    held: &HeldFrame,
    facts: &crate::value::ValueFacts,
    lower: f64,
    upper: f64,
    window: (u32, u32, u32, u32),
) -> Result<Vec<f64>, PreviewError> {
    let (x0, y0, width, height) = window;
    let stride = usize::try_from(u64::from(width) + 4).map_err(|_| PreviewError::TooLarge)?;
    let rows = usize::try_from(u64::from(height) + 4).map_err(|_| PreviewError::TooLarge)?;
    let total = stride.checked_mul(rows).ok_or(PreviewError::TooLarge)?;
    let mut grey = vec![0.0_f64; total];
    for local_y in 0_u32..height + 4 {
        for local_x in 0_u32..width + 4 {
            let Some(frame_x) = (x0 + local_x).checked_sub(2) else {
                continue;
            };
            let Some(frame_y) = (y0 + local_y).checked_sub(2) else {
                continue;
            };
            if frame_x >= held.width || frame_y >= held.height {
                continue;
            }
            let value = grey_at(held, facts, lower, upper, frame_x, frame_y)?;
            let index = usize::try_from(u64::from(local_y))
                .ok()
                .and_then(|row| row.checked_mul(stride))
                .and_then(|row| row.checked_add(usize::try_from(u64::from(local_x)).ok()?))
                .ok_or(PreviewError::TooLarge)?;
            if let Some(slot) = grey.get_mut(index) {
                *slot = value;
            } else {
                return Err(PreviewError::TooLarge);
            }
        }
    }
    Ok(grey)
}

/// Decode one frame and run one livewire request on it.
///
/// The public composition the fixtures use, the same decode
/// [`measure_frame`] runs and the livewire body's own measurement.
///
/// # Errors
///
/// The refusals of the decode, then `livewire_json_with_scratch`'s.
pub fn livewire_frame(
    bytes: &[u8],
    frame: u32,
    body: &LivewireBody,
) -> Result<String, LivewireRefusal> {
    let mut native = Vec::new();
    let mut samples = Vec::new();
    let held = decode_held(
        bytes,
        frame,
        &mut native,
        &mut samples,
        &mut |_| {},
        &mut |_, _| Vec::new(),
    )
    .map_err(LivewireRefusal::Preview)?;
    livewire_json_with_scratch(
        &held,
        frame,
        body,
        &mut crate::colour::ColourScratch::default(),
        None,
    )
}

/// One livewire request over one held frame, as one JSON object.
///
/// The path is the concatenation of the per segment searches, each over
/// the padded window of its two anchors, each click snapped through the
/// reference `findMinNearby` formula against the settled field of the
/// search from its segment's start anchor, and the preview pointer never
/// snapped. Closing adds no searched segment: the completed path's ring
/// closes from the last point to the first, the straight closing chord,
/// P1-AC16. The completed path is measured like a freeform. A path past
/// the outline cap is refused, N12.
///
/// # Errors
///
/// [`LivewireRefusal::Sigmoid`] before any search, [`LivewireRefusal::Width`]
/// for an unusable window, [`LivewireRefusal::WindowCap`] before any
/// allocation, [`LivewireRefusal::Outline`] past the cap, and the shared
/// preview refusals through [`LivewireRefusal::Preview`].
pub(crate) fn livewire_json_with_scratch(
    held: &HeldFrame,
    frame: u32,
    body: &LivewireBody,
    scratch: &mut crate::colour::ColourScratch,
    statistics: Option<&StatisticsRequest<'_>>,
) -> Result<String, LivewireRefusal> {
    // P1-AC17. The pinned `toLowHighRange` throws for SIGMOID, so the
    // request refuses here, before any search, and a valid LINEAR retry
    // succeeds.
    let (lower, upper) = voi_bounds(body)?;
    if crate::colour::recipe(held)
        .map_err(LivewireRefusal::Preview)?
        .is_some()
    {
        return Err(LivewireRefusal::Preview(PreviewError::ColourNotApplicable));
    }
    let facts = held
        .value
        .as_ref()
        .map_err(|error| LivewireRefusal::Preview(*error))?;
    let gmax = frame_gmax(held, lower, upper).map_err(LivewireRefusal::Preview)?;
    let mut cells = Vec::with_capacity(body.points.len());
    for point in &body.points {
        let column =
            page_cell(point.x, held.width).ok_or(LivewireRefusal::Preview(PreviewError::Point))?;
        let row =
            page_cell(point.y, held.height).ok_or(LivewireRefusal::Preview(PreviewError::Point))?;
        cells.push((column, row));
    }
    let first = cells
        .first()
        .copied()
        .ok_or(LivewireRefusal::Preview(PreviewError::Degenerate))?;
    let mut anchors: Vec<(u32, u32)> = vec![first];
    let mut path: Vec<(u32, u32)> = Vec::new();
    for (at, goal) in cells.iter().enumerate().skip(1) {
        let is_pointer = body.preview && at + 1 == cells.len();
        let start = anchors
            .last()
            .copied()
            .ok_or(LivewireRefusal::Preview(PreviewError::Degenerate))?;
        let window @ (_, _, width, height) = segment_window(held, start, *goal);
        if window_over_cap(width, height) {
            return Err(LivewireRefusal::WindowCap);
        }
        let grey =
            window_grey(held, facts, lower, upper, window).map_err(LivewireRefusal::Preview)?;
        let (x0, y0, _, _) = window;
        let local = |cell: (u32, u32)| -> Result<Pt<Index>, PreviewError> {
            Ok(Pt::new(
                f64::from(cell.0.checked_sub(x0).ok_or(PreviewError::Point)?),
                f64::from(cell.1.checked_sub(y0).ok_or(PreviewError::Point)?),
                0.0,
            ))
        };
        let bounds = LivewireWindow {
            width,
            height,
            origin_x: x0,
            origin_y: y0,
            frame_width: held.width,
            frame_height: held.height,
            gmax,
        };
        let field = livewire_costs(&grey, &bounds, local(start)?)
            // S1: the cap was checked at the window above, so no
            // remaining error is the cap. A non-finite grey is the
            // frame, an out-of-range start the degenerate one, and the
            // shared mapping rides the same `geom` helper the other
            // callers use.
            .map_err(|error| LivewireRefusal::Preview(geom(error)))?;
        let end = if is_pointer {
            *goal
        } else {
            // The click snaps through findMinNearby at the reference's
            // tool delta 1, against the settled whole-window field.
            let snapped = field
                .snap(local(*goal)?, 1)
                .map_err(|_| LivewireRefusal::Preview(PreviewError::Degenerate))?;
            let snapped_x = u32::try_from(
                exact_f32_integer(f32_from_f64(snapped.x))
                    .map_err(|_| LivewireRefusal::Preview(PreviewError::Degenerate))?
                    .magnitude,
            )
            .map_err(|_| LivewireRefusal::Preview(PreviewError::Degenerate))?;
            let snapped_y = u32::try_from(
                exact_f32_integer(f32_from_f64(snapped.y))
                    .map_err(|_| LivewireRefusal::Preview(PreviewError::Degenerate))?
                    .magnitude,
            )
            .map_err(|_| LivewireRefusal::Preview(PreviewError::Degenerate))?;
            (x0 + snapped_x, y0 + snapped_y)
        };
        let mut segment = segment_path_cells(&field, x0, y0, end)?;
        // One concatenation: each segment's first cell is the previous
        // segment's last, so it is not repeated.
        segment.drain(..path.len().min(1));
        path.append(&mut segment);
        // The preview pointer is not an anchor: the confirmed set is the
        // snapped clicks only, so the page's next request starts where
        // this one ended.
        if !is_pointer {
            anchors.push(end);
        }
    }
    if path.len() > FREEFORM_POINT_CAP {
        return Err(LivewireRefusal::Outline);
    }
    let mut out = String::from("{");
    push_field(&mut out, "shape", MeasureShape::Livewire.token(), true);
    out.push_str(",\"frame\":");
    out.push_str(&frame.to_string());
    out.push_str(",\"calibration\":{");
    let inputs = held
        .calibration
        .as_ref()
        .map_err(|error| LivewireRefusal::Preview(*error))?;
    let spacing = choose_spacing(inputs).map_err(LivewireRefusal::Preview)?;
    push_field(&mut out, "source", spacing.source, true);
    if let Some(mm) = spacing.mm {
        push_number(&mut out, "row_mm", mm.row);
        push_number(&mut out, "column_mm", mm.column);
    }
    out.push('}');
    // The reply names its own normalisation bounds, the assertion medium
    // P1-AC15 reads the two bounds through, and the frame's maximum
    // gradient magnitude, which the D1 fixtures pin against the
    // reference's own value.
    out.push_str(",\"window\":{\"lower\":");
    out.push_str(&lower.to_string());
    out.push_str(",\"upper\":");
    out.push_str(&upper.to_string());
    out.push_str(",\"gmax\":");
    out.push_str(&gmax.to_string());
    out.push('}');
    if !body.preview {
        // The completed path is measured like a freeform: the shoelace
        // area on the millimetre plane when the spacing is calibrated,
        // then the region statistics of the closed ring.
        if path.len() < 3 {
            return Err(LivewireRefusal::Preview(PreviewError::Degenerate));
        }
        let ring: Vec<Pt<Index>> = path
            .iter()
            .map(|cell| Pt::new(f64::from(cell.0), f64::from(cell.1), 0.0))
            .collect();
        let area = match spacing.mm {
            Some(mm) => polygon_area(&millimetres(&ring, mm)).map_err(geom)?,
            None => polygon_area(&ring).map_err(geom)?,
        };
        let region = RegionShape::Polygon { points: &ring };
        let stats =
            if let Some(recipe) = crate::colour::recipe(held).map_err(LivewireRefusal::Preview)? {
                RegionResult::Colour(
                    colour_statistics(held, recipe, &region, area, scratch)
                        .map_err(LivewireRefusal::Preview)?,
                )
            } else {
                RegionResult::Monochrome(region_statistics(held, &region, area, statistics)?)
            };
        push_measure(
            &mut out,
            "area",
            area,
            spacing.area_unit,
            &format!("{area:.2} {}", spacing.area_unit),
        );
        match stats {
            RegionResult::Monochrome(stats) => push_stats(&mut out, &stats),
            RegionResult::Colour(stats) => push_colour_stats(&mut out, &stats),
        };
    }
    // The rings ride the page pixels `push_ring` writes, the cell centre
    // shifted out by the half pixel.
    let index_ring: Vec<Pt<Index>> = path
        .iter()
        .map(|cell| Pt::new(f64::from(cell.0), f64::from(cell.1), 0.0))
        .collect();
    push_ring(&mut out, "points", &index_ring);
    let anchor_ring: Vec<Pt<Index>> = anchors
        .iter()
        .map(|cell| Pt::new(f64::from(cell.0), f64::from(cell.1), 0.0))
        .collect();
    push_ring(&mut out, "anchors", &anchor_ring);
    out.push('}');
    Ok(out)
}

/// The searched cells of one settled field's path to `end`, in frame
/// cells.
fn segment_path_cells(
    field: &ocelli_geom::LivewireField,
    x0: u32,
    y0: u32,
    end: (u32, u32),
) -> Result<Vec<(u32, u32)>, LivewireRefusal> {
    // The searched cells are frame cells, so the goal point is
    // `Pt<Index>`, the index-space type every other cell ring in this
    // file carries, which also fixes `path_to`'s generic `Pt<_>`.
    let local_end = Pt::<Index>::new(
        f64::from(
            end.0
                .checked_sub(x0)
                .ok_or(LivewireRefusal::Preview(PreviewError::Point))?,
        ),
        f64::from(
            end.1
                .checked_sub(y0)
                .ok_or(LivewireRefusal::Preview(PreviewError::Point))?,
        ),
        0.0,
    );
    let path = field
        .path_to(local_end)
        .map_err(|_| LivewireRefusal::Preview(PreviewError::Degenerate))?;
    let cell = |value: f64| -> Result<u32, LivewireRefusal> {
        let whole = exact_f32_integer(f32_from_f64(value))
            .map_err(|_| LivewireRefusal::Preview(PreviewError::Point))?;
        if whole.negative {
            return Err(LivewireRefusal::Preview(PreviewError::Point));
        }
        u32::try_from(whole.magnitude).map_err(|_| LivewireRefusal::Preview(PreviewError::Point))
    };
    path.iter()
        .map(|point| {
            Ok((
                x0.checked_add(cell(point.x)?)
                    .ok_or(LivewireRefusal::Preview(PreviewError::Point))?,
                y0.checked_add(cell(point.y)?)
                    .ok_or(LivewireRefusal::Preview(PreviewError::Point))?,
            ))
        })
        .collect()
}

/// A geometry refusal on the histogram's walk.
///
/// `Degenerate` is an empty sample set, refused by `region_samples` first.
/// `Frame` is a non-finite sample or width, a value fault, so it maps to
/// `Attribute` the way `region_statistics` maps it, not to `Point`: the
/// route's points parsed finite, and `region_samples` already refuses a
/// non-finite sample as `Attribute` before `histogram` runs, so the arm is
/// not expected to be reached, and if it were it would not be the point.
fn geom(error: GeomError) -> PreviewError {
    match error {
        GeomError::Degenerate => PreviewError::Degenerate,
        GeomError::Frame => PreviewError::Attribute,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F-211 review pass 4, D1. A Decimal String never parses to a
    /// non-finite number, so the detector row's finiteness check is driven
    /// here with the inputs directly. An infinite half of an Imager Pixel
    /// Spacing alone is not a distance and refuses.
    #[test]
    fn a_non_finite_imager_pair_alone_refuses() {
        for (row, column) in [(f64::INFINITY, 0.2), (0.2, f64::INFINITY)] {
            let inputs = CalibrationInputs {
                pixel_spacing: SpacingInput::Absent,
                imager_spacing: SpacingInput::Pair { row, column },
                magnification: FactorInput::Absent,
            };
            assert!(
                matches!(choose_spacing(&inputs), Err(PreviewError::Calibration)),
                "row {row} column {column}"
            );
        }
    }
}
